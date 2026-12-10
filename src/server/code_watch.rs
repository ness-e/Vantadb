//! Live code-index watcher (FIND-1073, MGR-22 §3.3 layer 2).
//!
//! Layer 1 (`FIND-1088`) reports freshness on demand by stat; the git hook
//! syncs once per HEAD. This layer closes the loop: a filesystem watcher with
//! debounce that triggers the same incremental sync after edits settle.
//!
//! It lives in the HTTP server bootstrap ([`super::bootstrap`]) and never in
//! the stdio MCP server: that server must keep its event loop free (spec §4
//! decision 4). The watcher only *triggers*; the index pass is already
//! incremental by content hash (`vantadb_code::index_repo`), so a burst of
//! events costs one walk and only the changed files are rewritten.
//!
//! `notify` is this repo's optional dependency behind the `hot-reload`
//! feature (the config watcher already uses it), so this whole module is
//! compiled only with that feature: a build without it keeps the server
//! exactly as it was. The debounce and path filter are pure logic and are
//! tested in the same feature build.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

/// Directories whose events never trigger a sync: build outputs, VCS and
/// package stores.
///
/// ponytail: a copy of the indexer's denylist essentials (`DENY_DIRS` in
/// `vantadb-code` is private and the core cannot depend on it). A missed entry
/// costs one extra incremental walk, never correctness; share the list through
/// a crate if a third consumer appears.
const IGNORED_DIRS: [&str; 14] = [
    "target",
    "node_modules",
    ".git",
    "dist",
    "build",
    ".next",
    "__pycache__",
    ".venv",
    "venv",
    "site-packages",
    ".tox",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
];

/// Entry point of the server bootstrap: start the watcher from the environment.
pub(crate) use live::start_from_env;

/// Coalesces a burst of filesystem events into one trigger.
///
/// [`record`](Self::record) restarts the quiet window; [`take_ready`](Self::take_ready)
/// drains the pending set only once the window elapsed since the *last* event,
/// so a long edit session produces no trigger until the writer pauses.
#[derive(Debug)]
pub(crate) struct Debounce {
    window: Duration,
    pending: BTreeSet<PathBuf>,
    last_event: Option<Instant>,
}

impl Debounce {
    /// Create a debounce with the given quiet window.
    pub(crate) fn new(window: Duration) -> Self {
        Self {
            window,
            pending: BTreeSet::new(),
            last_event: None,
        }
    }

    /// Add paths to the pending burst and restart the quiet window.
    pub(crate) fn record(&mut self, paths: impl IntoIterator<Item = PathBuf>, now: Instant) {
        self.pending.extend(paths);
        self.last_event = Some(now);
    }

    /// When the pending burst becomes ready, if anything is pending.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.last_event.map(|at| at + self.window)
    }

    /// Drain the burst if the quiet window elapsed: sorted, deduplicated.
    pub(crate) fn take_ready(&mut self, now: Instant) -> Option<Vec<PathBuf>> {
        let deadline = self.deadline()?;
        if now < deadline {
            return None;
        }
        self.last_event = None;
        Some(std::mem::take(&mut self.pending).into_iter().collect())
    }
}

/// Whether a filesystem event on `path` may trigger a code-index sync.
///
/// `path` must be inside the watched `root`; `excluded` holds the paths this
/// process writes itself (storage, audit log), whose events would otherwise
/// re-trigger the sync forever. The denylist check runs on the part *below*
/// the root, so a root that happens to live under e.g. `build/` still works.
pub(crate) fn should_trigger(path: &Path, root: &Path, excluded: &[PathBuf]) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    if excluded.iter().any(|excluded| path_within(path, excluded)) {
        return false;
    }
    !relative.components().any(|component| match component {
        Component::Normal(name) => name.to_str().is_some_and(|name| {
            IGNORED_DIRS
                .iter()
                .any(|dir| name.eq_ignore_ascii_case(dir))
        }),
        _ => false,
    })
}

/// Whether `path` is `prefix` or lives below it.
///
/// Windows paths are case-insensitive at the filesystem level while Rust's
/// [`Path::starts_with`] is not: a casing difference between the configured
/// storage path and the event path would defeat the self-trigger exclusion
/// and turn the watcher into a re-index loop. Fold case on Windows only.
fn path_within(path: &Path, prefix: &Path) -> bool {
    #[cfg(windows)]
    {
        let fold = |path: &Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
        let path = fold(path);
        let prefix = fold(prefix);
        path == prefix || path.starts_with(&format!("{prefix}\\"))
    }
    #[cfg(not(windows))]
    {
        path.starts_with(prefix)
    }
}

/// Live watcher plumbing: OS events ([`notify`]) → debounce → index trigger.
///
/// Lives under the `hot-reload` feature gate of the module: that is where
/// this repo's `notify` dependency is declared (`Cargo.toml`).
mod live {
    use super::{should_trigger, Debounce};
    use crate::config::Config;
    use crate::sdk::Embedded;
    use crate::server::state::{BackgroundService, CodeIndexFn};
    use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};
    use tokio::sync::{mpsc, watch};

    /// Walk cap of a background sync: mirrors the indexer's hard cap
    /// (`MAX_MAX_FILES` in `vantadb-code`, which the core cannot depend on).
    /// The host implementation clamps it to its own cap, so an indexer that
    /// lowers its limit stays safe. Same value the git hook's
    /// `code_watch {sync:true}` uses, so the watcher reconciles the whole tree
    /// instead of the interactive default (200).
    const BACKGROUND_INDEX_MAX_FILES: usize = 2000;

    /// Default quiet window of the debounce.
    const DEFAULT_DEBOUNCE_MS: u64 = 500;
    /// Floor and ceiling of `VANTADB_CODE_WATCH_DEBOUNCE_MS`.
    const MIN_DEBOUNCE_MS: u64 = 50;
    const MAX_DEBOUNCE_MS: u64 = 60_000;

    /// Runtime settings of the code watcher, resolved from `VANTADB_CODE_*`.
    ///
    /// | Variable | Meaning | Default |
    /// |---|---|---|
    /// | `VANTADB_CODE_WATCH` | `1`/`0` force on/off | on when a root is resolvable |
    /// | `VANTADB_CODE_WATCH_ROOT` | tree to watch | git toplevel of cwd, else cwd |
    /// | `VANTADB_CODE_NAMESPACE` | index namespace (same as the git hook) | `code` |
    /// | `VANTADB_CODE_WATCH_DEBOUNCE_MS` | quiet window | `500` |
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct CodeWatchOptions {
        /// Tree watched and indexed.
        pub(crate) root: PathBuf,
        /// Namespace the incremental index writes to.
        pub(crate) namespace: String,
        /// Quiet window before a burst triggers one sync.
        pub(crate) debounce: Duration,
    }

    impl CodeWatchOptions {
        /// Resolve the settings from the environment, `None` when disabled.
        ///
        /// Auto policy: with no explicit switch the watcher runs only when a
        /// git work tree is found (or a root is configured) — a server started
        /// in an arbitrary directory never indexes it behind the operator's
        /// back. Invalid values warn and fall back to the default (R-5), never
        /// panic.
        pub(crate) fn from_env() -> Option<Self> {
            let cwd = std::env::current_dir().ok()?;
            let git_root = git_toplevel(&cwd);
            let configured_root = std::env::var_os("VANTADB_CODE_WATCH_ROOT")
                .map(PathBuf::from)
                .filter(|path| !path.as_os_str().is_empty());
            let enabled = env_switch("VANTADB_CODE_WATCH")
                .unwrap_or(configured_root.is_some() || git_root.is_some());
            if !enabled {
                return None;
            }
            let root = configured_root.or(git_root).unwrap_or(cwd);
            if !root.is_dir() {
                tracing::warn!(
                    root = %root.display(),
                    "code watcher: root is not a directory — not starting"
                );
                return None;
            }
            let namespace: String = std::env::var("VANTADB_CODE_NAMESPACE")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "code".to_string());
            if namespace.contains('\0') {
                tracing::warn!("code watcher: namespace contains NUL — not starting");
                return None;
            }
            let debounce_ms = parse_env_or("VANTADB_CODE_WATCH_DEBOUNCE_MS", DEFAULT_DEBOUNCE_MS)
                .clamp(MIN_DEBOUNCE_MS, MAX_DEBOUNCE_MS);
            Some(Self {
                root: absolute_path(&root),
                namespace,
                debounce: Duration::from_millis(debounce_ms),
            })
        }
    }

    /// Nearest ancestor of `start` holding a `.git` entry (worktree or clone).
    fn git_toplevel(start: &Path) -> Option<PathBuf> {
        start
            .ancestors()
            .find(|dir| dir.join(".git").exists())
            .map(Path::to_path_buf)
    }

    /// Absolute form of `path` without requiring it to exist: event paths are
    /// absolute, so both sides of the filter comparison must share that shape.
    fn absolute_path(path: &Path) -> PathBuf {
        std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
    }

    /// Explicit on/off switch; `None` when unset or unrecognized (warned).
    fn env_switch(key: &str) -> Option<bool> {
        let value = std::env::var(key).ok()?;
        match value.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "on" | "yes" => Some(true),
            "0" | "false" | "off" | "no" => Some(false),
            _ => {
                tracing::warn!(key, value = %value, "code watcher: unrecognized boolean — using default");
                None
            }
        }
    }

    /// Parse `key` or fall back to `default`, warning on an invalid value (R-5).
    fn parse_env_or<T: std::str::FromStr>(key: &str, default: T) -> T {
        match std::env::var(key) {
            Ok(value) => match value.trim().parse::<T>() {
                Ok(parsed) => parsed,
                Err(_) => {
                    tracing::warn!(key, value = %value, "code watcher: invalid value — using default");
                    default
                }
            },
            Err(_) => default,
        }
    }

    /// Capacity of the event queue. A storm coalesces (events are dropped when
    /// full) instead of growing without bound: the debounce would merge them
    /// into the same trigger anyway.
    const EVENT_QUEUE: usize = 1024;

    /// Handle for the live code-index watcher background service.
    pub(crate) struct CodeWatcher {
        stop: watch::Sender<bool>,
        handle: Option<tokio::task::JoinHandle<()>>,
    }

    impl CodeWatcher {
        /// Signal the loop to stop and join it (bounded by the current index
        /// pass finishing: the pass is not cancellable mid-write).
        async fn shutdown(mut self) {
            let _ = self.stop.send(true);
            if let Some(handle) = self.handle.take() {
                let _ = handle.await;
            }
        }
    }

    impl BackgroundService for CodeWatcher {
        fn shutdown(
            self: Box<Self>,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
            Box::pin(async move { CodeWatcher::shutdown(*self).await })
        }
    }

    impl Drop for CodeWatcher {
        fn drop(&mut self) {
            let _ = self.stop.send(true);
            if let Some(handle) = self.handle.take() {
                handle.abort();
            }
        }
    }

    /// Start the watcher from the environment; `Ok(None)` when disabled.
    pub(crate) fn start_from_env(
        config: &Config,
        db: &Embedded,
        index: CodeIndexFn,
    ) -> std::io::Result<Option<CodeWatcher>> {
        let Some(options) = CodeWatchOptions::from_env() else {
            return Ok(None);
        };
        spawn_code_watcher(options, excluded_paths(config), index, db.clone()).map(Some)
    }

    /// Paths this process writes itself: events there must never re-trigger a
    /// sync (the storage engine's own files and the audit log).
    fn excluded_paths(config: &Config) -> Vec<PathBuf> {
        std::iter::once(PathBuf::from(&config.storage_path))
            .chain(config.audit_log_path.clone())
            .map(|path| absolute_path(&path))
            .collect()
    }

    /// Spawn the OS watcher and the debounced trigger loop.
    pub(crate) fn spawn_code_watcher(
        options: CodeWatchOptions,
        excluded: Vec<PathBuf>,
        index: CodeIndexFn,
        db: Embedded,
    ) -> std::io::Result<CodeWatcher> {
        let (events_tx, events_rx) = mpsc::channel::<Vec<PathBuf>>(EVENT_QUEUE);
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                let event = match event {
                    Ok(event) => event,
                    Err(error) => {
                        tracing::debug!(%error, "code watcher: filesystem event error");
                        return; // the OS layer retries; nothing to trigger
                    }
                };
                // Reads are not changes: a sync reading the tree must not feed itself.
                if matches!(event.kind, EventKind::Access(_)) {
                    return;
                }
                let _ = events_tx.try_send(event.paths);
            })
            .map_err(notify_to_io)?;
        watcher
            .watch(&options.root, RecursiveMode::Recursive)
            .map_err(notify_to_io)?;

        let (stop_tx, stop_rx) = watch::channel(false);
        let handle = tokio::spawn(watch_loop(
            events_rx, stop_rx, options, excluded, index, db, watcher,
        ));
        Ok(CodeWatcher {
            stop: stop_tx,
            handle: Some(handle),
        })
    }

    fn notify_to_io(error: notify::Error) -> std::io::Error {
        std::io::Error::other(error)
    }

    /// Consume events until stop: coalesce, then run the incremental index in
    /// a blocking thread (never on the Tokio event loop).
    async fn watch_loop(
        mut events: mpsc::Receiver<Vec<PathBuf>>,
        mut stop: watch::Receiver<bool>,
        options: CodeWatchOptions,
        excluded: Vec<PathBuf>,
        index: CodeIndexFn,
        db: Embedded,
        // Owned for the task's lifetime: dropping it stops the OS watcher.
        _watcher: RecommendedWatcher,
    ) {
        let mut debounce = Debounce::new(options.debounce);
        // `interval` panics on a zero period; the env floor is 50 ms but the
        // options are constructible in tests, so clamp here too.
        let period = options.debounce.max(Duration::from_millis(1));
        let mut ticker = tokio::time::interval(period);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = stop.changed() => break,
                received = events.recv() => match received {
                    Some(paths) => {
                        let changed: Vec<PathBuf> = paths
                            .into_iter()
                            .filter(|path| should_trigger(path, &options.root, &excluded))
                            .collect();
                        if !changed.is_empty() {
                            debounce.record(changed, Instant::now());
                        }
                    }
                    None => break,
                },
                _ = ticker.tick() => {
                    if let Some(paths) = debounce.take_ready(Instant::now()) {
                        run_index(&options, &db, index, paths.len()).await;
                    }
                }
            }
        }
    }

    /// One incremental index pass on a blocking thread.
    async fn run_index(
        options: &CodeWatchOptions,
        db: &Embedded,
        index: CodeIndexFn,
        changed_paths: usize,
    ) {
        let db = db.clone();
        let root = options.root.clone();
        let namespace = options.namespace.clone();
        let started = Instant::now();
        let joined = tokio::task::spawn_blocking(move || {
            index(&db, &namespace, &root, Some(BACKGROUND_INDEX_MAX_FILES))
        })
        .await;
        match joined {
            Ok(Ok(_report)) => tracing::debug!(
                root = %options.root.display(),
                changed_paths,
                elapsed_ms = started.elapsed().as_millis(),
                "code watcher: incremental sync finished"
            ),
            Ok(Err(error)) => tracing::warn!(
                root = %options.root.display(),
                %error,
                "code watcher: incremental sync failed"
            ),
            Err(error) => tracing::error!(%error, "code watcher: sync task join failed"),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::config::Config;
        use crate::server::state::BackgroundService;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Mutex;

        /// Index fn of the first test: counts triggers and captures the args.
        static TRIGGERS: AtomicUsize = AtomicUsize::new(0);
        static LAST_ARGS: Mutex<Option<(String, PathBuf, Option<usize>)>> = Mutex::new(None);

        fn recording_index(
            _db: &Embedded,
            namespace: &str,
            root: &Path,
            max_files: Option<usize>,
        ) -> crate::error::Result<serde_json::Value> {
            TRIGGERS.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut last) = LAST_ARGS.lock() {
                *last = Some((namespace.to_string(), root.to_path_buf(), max_files));
            }
            Ok(serde_json::json!({ "indexed_files": 1 }))
        }

        /// Index fn of the second test: only counts (separate counter so the
        /// two tests can run in parallel).
        static TRIGGERS_AFTER_STOP: AtomicUsize = AtomicUsize::new(0);

        fn counting_index(
            _db: &Embedded,
            _namespace: &str,
            _root: &Path,
            _max_files: Option<usize>,
        ) -> crate::error::Result<serde_json::Value> {
            TRIGGERS_AFTER_STOP.fetch_add(1, Ordering::SeqCst);
            Ok(serde_json::json!({}))
        }

        fn open_db() -> Embedded {
            Embedded::open_with_config(Config::in_memory()).expect("open in-memory db")
        }

        fn options(root: &Path) -> CodeWatchOptions {
            CodeWatchOptions {
                root: root.to_path_buf(),
                namespace: "code-watch-live".to_string(),
                debounce: Duration::from_millis(250),
            }
        }

        /// Poll a condition with a deadline (event-driven wait, never a bare sleep
        /// as the only synchronization).
        async fn wait_for(condition: impl Fn() -> bool) -> bool {
            let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
            while tokio::time::Instant::now() < deadline {
                if condition() {
                    return true;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            condition()
        }

        /// Acceptance (FIND-1073): writing a file makes the watcher trigger the
        /// injected index once, with the configured root/namespace, after the
        /// debounce window; the burst coalesces instead of firing per event.
        #[tokio::test]
        async fn watcher_triggers_one_debounced_index_for_written_files() {
            // Arrange
            TRIGGERS.store(0, Ordering::SeqCst);
            let dir = tempfile::tempdir().expect("tempdir");
            let db = open_db();
            let watcher = spawn_code_watcher(options(dir.path()), Vec::new(), recording_index, db)
                .expect("watcher starts");

            // Act: a burst of writes inside one window.
            for name in ["a.rs", "b.rs", "c.rs"] {
                std::fs::write(dir.path().join(name), "pub fn f() -> u32 { 1 }\n")
                    .expect("write source file");
            }

            // Assert: exactly one debounced trigger, carrying the host args.
            assert!(
                wait_for(|| TRIGGERS.load(Ordering::SeqCst) >= 1).await,
                "watcher must trigger the index after a file write"
            );
            tokio::time::sleep(Duration::from_millis(600)).await; // two windows
            assert_eq!(
                TRIGGERS.load(Ordering::SeqCst),
                1,
                "a burst must coalesce into ONE sync, not one per event"
            );
            let args = LAST_ARGS
                .lock()
                .expect("args")
                .clone()
                .expect("index was called with args");
            assert_eq!(args.0, "code-watch-live");
            assert_eq!(args.1, dir.path());
            assert_eq!(args.2, Some(BACKGROUND_INDEX_MAX_FILES));

            Box::new(watcher).shutdown().await;
        }

        /// Acceptance (FIND-1073): `shutdown` joins the loop cleanly and no
        /// trigger fires afterwards.
        #[tokio::test]
        async fn watcher_stops_cleanly_after_shutdown() {
            // Arrange
            TRIGGERS_AFTER_STOP.store(0, Ordering::SeqCst);
            let dir = tempfile::tempdir().expect("tempdir");
            let db = open_db();
            let watcher = spawn_code_watcher(options(dir.path()), Vec::new(), counting_index, db)
                .expect("watcher starts");
            std::fs::write(dir.path().join("first.rs"), "pub fn a() {}\n").expect("write");
            assert!(
                wait_for(|| TRIGGERS_AFTER_STOP.load(Ordering::SeqCst) >= 1).await,
                "watcher must trigger before the stop"
            );

            // Act: graceful stop (joins the task; a hung join would time out here).
            tokio::time::timeout(Duration::from_secs(10), Box::new(watcher).shutdown())
                .await
                .expect("shutdown must join the loop");

            // Assert: later writes never reach the index.
            let after_stop = TRIGGERS_AFTER_STOP.load(Ordering::SeqCst);
            std::fs::write(dir.path().join("second.rs"), "pub fn b() {}\n").expect("write");
            tokio::time::sleep(Duration::from_millis(600)).await;
            assert_eq!(
                TRIGGERS_AFTER_STOP.load(Ordering::SeqCst),
                after_stop,
                "no trigger may run after shutdown"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    // ── Debounce: pure logic, no filesystem ───────────────────────────────

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    /// A burst of events inside the window is ONE trigger with every path.
    #[test]
    fn debounce_coalesces_a_burst_into_one_trigger() {
        let t0 = Instant::now();
        let window = Duration::from_millis(100);
        let mut debounce = Debounce::new(window);

        debounce.record(paths(&["a.rs"]), t0);
        debounce.record(paths(&["b.rs"]), t0 + Duration::from_millis(30));
        debounce.record(paths(&["a.rs", "c.rs"]), t0 + Duration::from_millis(60));

        assert_eq!(
            debounce.take_ready(t0 + Duration::from_millis(150)),
            None,
            "less than a full window after the LAST event: still settling"
        );
        assert_eq!(
            debounce.take_ready(t0 + Duration::from_millis(160)),
            Some(paths(&["a.rs", "b.rs", "c.rs"])),
            "one trigger, deduplicated, sorted"
        );
        assert_eq!(
            debounce.take_ready(t0 + Duration::from_millis(300)),
            None,
            "the burst is drained: no second trigger"
        );
    }

    /// The quiet window restarts with every event (no trigger mid-edit).
    #[test]
    fn debounce_waits_for_the_quiet_window() {
        let t0 = Instant::now();
        let window = Duration::from_millis(100);
        let mut debounce = Debounce::new(window);

        debounce.record(paths(&["a.rs"]), t0);
        debounce.record(paths(&["a.rs"]), t0 + Duration::from_millis(80));

        assert_eq!(
            debounce.take_ready(t0 + Duration::from_millis(120)),
            None,
            "the second event pushed the deadline"
        );
        assert_eq!(
            debounce.take_ready(t0 + Duration::from_millis(181)),
            Some(paths(&["a.rs"]))
        );
    }

    /// An empty debounce never fires (no events, no work).
    #[test]
    fn debounce_is_idle_without_events() {
        let mut debounce = Debounce::new(Duration::from_millis(10));
        assert_eq!(debounce.take_ready(Instant::now()), None);
        assert!(debounce.deadline().is_none());
    }

    // ── Path filter: what may trigger a sync ─────────────────────────────

    fn root() -> PathBuf {
        std::env::temp_dir().join("vantadb-code-watch-filter")
    }

    #[test]
    fn filter_accepts_source_files_under_the_root() {
        let root = root();
        assert!(should_trigger(&root.join("src").join("lib.rs"), &root, &[]));
        assert!(should_trigger(&root.join("README.md"), &root, &[]));
        assert!(
            !should_trigger(&root.parent().unwrap().join("elsewhere.rs"), &root, &[]),
            "outside the watched root"
        );
    }

    #[test]
    fn filter_ignores_storage_audit_and_build_dirs() {
        let root = root();
        let excluded = vec![root.join("data"), root.join("audit.jsonl")];
        assert!(
            !should_trigger(&root.join("data").join("wal.bin"), &root, &excluded),
            "own storage writes must never re-trigger the watcher"
        );
        assert!(
            !should_trigger(&root.join("audit.jsonl"), &root, &excluded),
            "own audit log must never re-trigger the watcher"
        );
        for ignored in ["target", ".git", "node_modules", "dist"] {
            assert!(
                !should_trigger(&root.join(ignored).join("x.rs"), &root, &excluded),
                "{ignored} is build/VCS noise"
            );
        }
        assert!(should_trigger(
            &root.join("src").join("main.rs"),
            &root,
            &excluded
        ));
    }

    /// Windows paths are case-insensitive at the filesystem level: the
    /// self-trigger exclusion must fold case too, or a casing difference
    /// between the storage path and an event path becomes a re-index loop.
    #[cfg(windows)]
    #[test]
    fn filter_excludes_storage_case_insensitively_on_windows() {
        let root = PathBuf::from(r"C:\Repo");
        let excluded = vec![PathBuf::from(r"c:\repo\data")];
        assert!(
            !should_trigger(&PathBuf::from(r"C:\Repo\data\wal.bin"), &root, &excluded),
            "same directory, different casing"
        );
        assert!(should_trigger(
            &PathBuf::from(r"C:\Repo\src\main.rs"),
            &root,
            &excluded
        ));
    }
}
