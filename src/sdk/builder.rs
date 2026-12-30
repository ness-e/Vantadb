use crate::agentic::thread::{CreateThread, ThreadStore};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::graphrag::pipeline::{GraphRagPipeline, GraphRagResult};
use crate::index::set_prefetch_mode;
use crate::storage::StorageEngine;
use parking_lot::{Mutex, RwLock};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tracing;

/// Stable embedded database handle used by SDKs and bindings.
#[derive(Clone)]
pub struct Embedded {
    engine: Arc<RwLock<Option<Arc<StorageEngine>>>>,
    pub(crate) config: Config,
    audit: Option<Arc<crate::audit::AuditLogger>>,
    /// Serializes `supersede()`'s read-modify-write (REVIEW-13): the engine's
    /// `insert_lock` only covers the individual write, not the SDK-level
    /// read + idempotency check, so two concurrent supersedes could both pass
    /// the guard and double-mark the record. Shared across clones via `Arc` —
    /// and, since FIND-661, across `Embedded` wrappers over the same engine:
    /// the `Arc` is the engine-owned `sdk_supersede_lock`.
    /// ponytail: global supersede lock - rare admin op; per-namespace striping
    /// if contention ever matters.
    pub(crate) supersede_lock: Arc<Mutex<()>>,
    /// Serializes `merge_record()`'s read-decide-write (MEMG-05), same
    /// rationale as `supersede_lock` (REVIEW-13): the engine's `insert_lock`
    /// only covers the individual insert, not the SDK-level read + decision,
    /// so two concurrent merges could both decide against the same `existing`
    /// and persist the loser (arrival-order nondeterminism). Shared across
    /// clones via `Arc` — and, since FIND-661, across `Embedded` wrappers
    /// over the same engine (`sdk_merge_lock`).
    /// ponytail: global merge lock - merges are a sync/import path, not a hot
    /// path; per-key striped locks only if merge throughput ever matters.
    pub(crate) merge_lock: Arc<Mutex<()>>,
    /// Serializes the record write/delete read-modify-write against every
    /// other writer and against purge (DUR-03 r3): `put_one`,
    /// `put_record_exact`, `put_batch_inner`, `delete_inner` and the purge
    /// paths (`purge_expired` sweeper, purge-on-write) all take the **write**
    /// guard across resolve + insert/delete + index replacement, so no two
    /// writers can apply the same generation's text-index decrement twice
    /// (a second decrement would drive the term df negative).
    /// `resolve_existing_for_write` keeps a read guard for decision-only
    /// callers (`merge_record_inner`). Shared across clones via `Arc` — and,
    /// since FIND-651 (breach 2), across `Embedded` wrappers over the same
    /// engine: the `Arc` is the engine-owned `sdk_purge_lock`, so a second
    /// `from_engine` handle cannot run a concurrent purge on the same data.
    /// ponytail: global write serialization per handle - correctness first
    /// (DUR-03 r3); per-key striped locks only if write throughput demands it.
    pub(crate) purge_lock: Arc<RwLock<()>>,
    /// Serializes the thread message read-modify-write (FIND-599): the
    /// engine's `insert_lock` only covers the individual write, not the read +
    /// append, so two concurrent `send_message` calls read the same message
    /// list and the second insert drops the first message. Shared across
    /// clones via `Arc` (same rationale as `merge_lock`) — and, since
    /// FIND-661, across `Embedded` wrappers over the same engine
    /// (`sdk_thread_message_lock`).
    /// ponytail: one lock per area (messages / thread index) - thread writes
    /// are not a hot path; striped locks only if contention ever matters.
    pub(crate) thread_message_lock: Arc<Mutex<()>>,
    /// Serializes the thread-index read-modify-write (FIND-600): the index is
    /// a single JSON blob in `InternalMetadata`, so two concurrent
    /// `create_thread` calls read the same id list and the second save drops
    /// the first thread id (the thread then disappears from `list_threads`
    /// and the purge never reaches it). Shared across clones via `Arc` — and,
    /// since FIND-661, across `Embedded` wrappers over the same engine
    /// (`sdk_thread_index_lock`).
    pub(crate) thread_index_lock: Arc<Mutex<()>>,
    /// Serializes skill optimistic lock check and commit (FIND-605): prevents
    /// TOCTOU races between concurrent `update`/`patch` calls with the same
    /// `expected_version`. Shared across clones via `Arc` — and, since
    /// FIND-661, across `Embedded` wrappers over the same engine
    /// (`sdk_skill_write_lock`).
    pub(crate) skill_write_lock: Arc<Mutex<()>>,
    /// FastGate deduplication filter instance shared across clones — and,
    /// since FIND-661, across `Embedded` wrappers over the same engine: the
    /// `Arc` is the engine-owned `sdk_dedup_filter` (dedup marks describe
    /// the engine's data, so a per-wrapper filter let duplicates written
    /// through a second handle evade detection).
    /// `with_dedup_filter` still overrides per handle.
    pub(crate) dedup_filter: Arc<crate::utils::duplicate_prevention::DuplicatePreventionFilter>,
}

impl std::fmt::Debug for Embedded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let is_open = self.engine.read().is_some();
        f.debug_struct("Embedded")
            .field("config", &self.config)
            .field("is_open", &is_open)
            .finish()
    }
}

impl Embedded {
    /// Wrap an existing engine handle in an Embedded instance.
    /// Copies the engine's config for use as the embedded config.
    #[tracing::instrument(skip(engine))]
    pub fn from_engine(engine: Arc<StorageEngine>) -> Self {
        let config = engine.config.clone();
        // FIND-651 (breach 2) / FIND-661: share the engine-owned SDK locks
        // so every `Embedded` wrapper over this engine serializes its
        // read-modify-writes against the others — fresh locks per wrapper
        // let two handles purge (DUR-03 r3), supersede, merge, thread-write
        // and skill-write the same data concurrently.
        let purge_lock = engine.sdk_purge_lock.clone();
        let supersede_lock = engine.sdk_supersede_lock.clone();
        let merge_lock = engine.sdk_merge_lock.clone();
        let thread_message_lock = engine.sdk_thread_message_lock.clone();
        let thread_index_lock = engine.sdk_thread_index_lock.clone();
        let skill_write_lock = engine.sdk_skill_write_lock.clone();
        let dedup_filter = engine.sdk_dedup_filter.clone();
        Self {
            engine: Arc::new(RwLock::new(Some(engine))),
            audit: init_audit(&config),
            config,
            supersede_lock,
            merge_lock,
            purge_lock,
            thread_message_lock,
            thread_index_lock,
            skill_write_lock,
            dedup_filter,
        }
    }

    /// Open a VantaDB database at the given path with default configuration.
    ///
    /// # Examples
    ///
    /// Opens a persistent database in a temporary directory. The directory is
    /// owned by a `TempDir`, so it is removed when the example ends — even if an
    /// assertion panics (FIND-750). The `#`-prefixed lines are hidden from the
    /// rendered docs.
    ///
    /// ```rust
    /// use vantadb::Embedded;
    /// # let tmp = tempfile::tempdir().expect("tempdir");
    /// let path = tmp.path().join("db");
    /// let db = Embedded::open(&path).expect("open database");
    /// db.close().expect("close database");
    /// ```
    #[tracing::instrument(skip(path), err)]
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let config = Config {
            storage_path: path.as_ref().to_string_lossy().into_owned(),
            ..Default::default()
        };
        Self::open_with_config(config)
    }

    /// Open a VantaDB database at the given path in read-only mode (EGO-09).
    ///
    /// Equivalent to `open_with_config` with `read_only: true`. Write
    /// operations on the handle are rejected (`check_read_only`); the
    /// engine underneath takes a **shared** OS lock instead of the
    /// exclusive writer lock, so any number of read-only handles can
    /// coexist — but a live exclusive **writer still blocks** the open
    /// (`Error::DatabaseBusy`), and an uninitialized path fails with
    /// `Error::NotFound` (read-only opens never create schema or lock
    /// files). The Fjall backend itself has no read-only mode (it opens
    /// read-write and holds its own lock), so a reader alongside a writer
    /// on the same directory is NOT supported at the backend level.
    ///
    /// # Shared read-write pattern
    ///
    /// For one writer + many readers on the same directory, run a single
    /// long-lived writer process (daemon) that owns the directory and
    /// expose reads/writes to sidecars over a local socket or stdio/JSONL
    /// (the pattern Ego uses for its `vantadb-py` sidecar) instead of
    /// opening the directory twice.
    ///
    /// # Examples
    ///
    /// ```rust,no_run
    /// use vantadb::Embedded;
    ///
    /// let db = Embedded::open_readonly("/var/lib/vantadb").expect("open read-only");
    /// assert!(db.get("docs", "greeting").expect("read").is_some());
    /// db.close().expect("close database");
    /// ```
    #[tracing::instrument(skip(path), err)]
    pub fn open_readonly(path: impl AsRef<Path>) -> Result<Self> {
        let config = Config {
            storage_path: path.as_ref().to_string_lossy().into_owned(),
            read_only: true,
            ..Default::default()
        };
        Self::open_with_config(config)
    }

    /// Open a VantaDB database with a fully custom configuration.
    ///
    /// # Examples
    ///
    /// Opens an in-memory database by setting `BackendKind::InMemory` as the
    /// backend and `":memory:"` as the storage path:
    ///
    /// ```rust
    /// use vantadb::config::Config;
    /// use vantadb::{BackendKind, Embedded};
    ///
    /// let config = Config {
    ///     storage_path: ":memory:".into(),
    ///     backend_kind: BackendKind::InMemory,
    ///     ..Default::default()
    /// };
    /// let db = Embedded::open_with_config(config).expect("open database");
    /// db.close().expect("close database");
    /// ```
    #[tracing::instrument(skip(config), err)]
    pub fn open_with_config(config: Config) -> Result<Self> {
        let final_config = config.clone();
        set_prefetch_mode(config.prefetch_mode);

        let engine = StorageEngine::open_with_config(
            &final_config.storage_path,
            Some(final_config.clone()),
        )?;
        // FIND-220 (option B): the local diagnostics snapshot is written at
        // startup, into the database's own data dir — never the process CWD —
        // rotating the previous one to `.1`. Skipped for in-memory engines
        // (empty data dir), read-only opens (a write against a read-only
        // database) and `diagnostics_autowrite = false`. A failed write is
        // logged by the helper and never fails the open.
        if final_config.diagnostics_autowrite && !engine.is_read_only() {
            let data_dir = engine.data_dir();
            if !data_dir.as_os_str().is_empty() {
                crate::metrics::autowrite_startup_snapshot(data_dir);
            }
        }
        // FIND-651 (breach 2) / FIND-661: same engine-owned SDK locks as
        // `from_engine` — any later `Embedded::from_engine(db.engine_handle()?)`
        // wrapper then shares these exact `Arc`s instead of getting
        // independent ones.
        let purge_lock = engine.sdk_purge_lock.clone();
        let supersede_lock = engine.sdk_supersede_lock.clone();
        let merge_lock = engine.sdk_merge_lock.clone();
        let thread_message_lock = engine.sdk_thread_message_lock.clone();
        let thread_index_lock = engine.sdk_thread_index_lock.clone();
        let skill_write_lock = engine.sdk_skill_write_lock.clone();
        let dedup_filter = engine.sdk_dedup_filter.clone();
        let embedded = Self {
            engine: Arc::new(RwLock::new(Some(Arc::new(engine)))),
            audit: init_audit(&final_config),
            config: final_config,
            supersede_lock,
            merge_lock,
            purge_lock,
            thread_message_lock,
            thread_index_lock,
            skill_write_lock,
            dedup_filter,
        };
        if !embedded.config.read_only {
            embedded.ensure_indexes_current()?;
        }
        Ok(embedded)
    }

    /// Returns the underlying storage engine handle for testing and low-level engine operations.
    #[doc(hidden)]
    pub fn engine_handle(&self) -> Result<Arc<StorageEngine>> {
        self.engine.read().clone().ok_or(Error::NotInitialized)
    }

    /// Record an audit event if an audit log is configured; no-op otherwise.
    /// Audit failures are logged and never fail the business operation.
    pub(crate) fn audit(&self, event: crate::audit::AuditEvent) {
        if let Some(logger) = &self.audit {
            if let Err(e) = logger.record(&event) {
                tracing::warn!(op = %event.op, error = %e, "audit record failed");
            }
        }
    }

    /// Pre-commit admission journal (proof-of-write §6.3): append the event, or
    /// fail the write when audit is required and the sink is unavailable.
    ///
    /// `audit = best_effort` (and the `strict = false` valve) degrade an append
    /// failure to a warning instead: a declared degraded mode, never silent.
    pub(crate) fn audit_commit(&self, event: crate::audit::AuditEvent) -> Result<()> {
        let governance = &self.config.memory_governance;
        let fail_closed =
            governance.strict && governance.audit == crate::config::MemoryGovernanceAudit::Required;
        let reject = |detail: String| Error::AdmissionRejected {
            code: crate::admission::RejectionCode::GovernanceUnavailable,
            field: None,
            detail,
        };
        match &self.audit {
            Some(logger) => match logger.record(&event) {
                Ok(()) => Ok(()),
                Err(e) => {
                    tracing::warn!(op = %event.op, error = %e, "audit record failed");
                    if fail_closed {
                        Err(reject(format!("audit sink failed: {e}")))
                    } else {
                        Ok(())
                    }
                }
            },
            None if fail_closed => Err(reject("no audit sink configured".to_string())),
            None => Ok(()),
        }
    }

    /// Whether the audit sink can accept appends right now — the
    /// `audit_available` input of the admission policy. A sink that failed to
    /// open stays unavailable without failing the database open (§6.5).
    pub(crate) fn audit_available(&self) -> bool {
        self.audit
            .as_ref()
            .is_some_and(|logger| logger.is_available())
    }

    /// The file backing the audit sink (`None` for the `:memory:` process
    /// sink), for tests and diagnostics.
    #[cfg(test)]
    pub(crate) fn audit_path(&self) -> Option<std::path::PathBuf> {
        self.audit
            .as_ref()
            .and_then(|logger| logger.path().map(Path::to_path_buf))
    }

    /// The configured audit logger, if any. Lets sibling modules (e.g. the
    /// CLI server middleware) record auth events without owning the DB handle.
    #[cfg(feature = "server")]
    pub(crate) fn audit_logger(&self) -> Option<Arc<crate::audit::AuditLogger>> {
        self.audit.clone()
    }

    /// Create an empty handle (no engine) for tests.
    /// Produces `NotInitialized` errors on any engine-dependent operation.
    #[doc(hidden)]
    pub fn test_empty(config: Config) -> Self {
        Self {
            engine: Arc::new(RwLock::new(None)),
            // A test handle owns no database directory: an in-memory sink
            // keeps the admission gate available without touching the disk.
            audit: Some(Arc::new(crate::audit::AuditLogger::in_memory())),
            config,
            // No engine → no shared data to serialize; fresh locks and a
            // fresh dedup filter are correct and INTENTIONALLY per-handle
            // (engine-dependent ops fail `NotInitialized` before reaching
            // them — there is no `sdk_*` state to clone).
            supersede_lock: Arc::new(Mutex::new(())),
            merge_lock: Arc::new(Mutex::new(())),
            purge_lock: Arc::new(RwLock::new(())),
            thread_message_lock: Arc::new(Mutex::new(())),
            thread_index_lock: Arc::new(Mutex::new(())),
            skill_write_lock: Arc::new(Mutex::new(())),
            dedup_filter: Arc::new(
                crate::utils::duplicate_prevention::DuplicatePreventionFilter::default(),
            ),
        }
    }

    /// Run the GraphRAG pipeline: seed → expand → retrieve → generate context.
    ///
    /// Uses the default pipeline configuration (seed_k=10, hops=2, max=100, top_k=20).
    /// For custom settings, construct [`GraphRagPipeline`] directly.
    pub fn graphrag_search(
        &self,
        namespace: &str,
        query: Option<&str>,
        query_vector: Option<&[f32]>,
    ) -> Result<GraphRagResult> {
        let pipeline = GraphRagPipeline::new();
        pipeline.search(self, namespace, query, query_vector)
    }

    /// Run the GraphRAG pipeline with a custom pipeline configuration.
    pub fn graphrag_search_with_pipeline(
        &self,
        namespace: &str,
        query: Option<&str>,
        query_vector: Option<&[f32]>,
        pipeline: &GraphRagPipeline,
    ) -> Result<GraphRagResult> {
        pipeline.search(self, namespace, query, query_vector)
    }

    /// Builds a [`SkillStore`](crate::skills::SkillStore) that shares this handle's skill write lock (FIND-605).
    pub fn skill_store<'e>(&self, engine: &'e StorageEngine) -> crate::skills::SkillStore<'e> {
        crate::skills::SkillStore::with_shared_lock(engine, self.skill_write_lock.clone())
    }

    /// Override the deduplication filter (useful for tests or custom sizing).
    pub fn with_dedup_filter(
        mut self,
        filter: Arc<crate::utils::duplicate_prevention::DuplicatePreventionFilter>,
    ) -> Self {
        self.dedup_filter = filter;
        self
    }

    /// Access the active deduplication filter.
    pub fn dedup_filter(
        &self,
    ) -> Arc<crate::utils::duplicate_prevention::DuplicatePreventionFilter> {
        Arc::clone(&self.dedup_filter)
    }

    // ── Agentic Threads ──

    /// Builds a [`ThreadStore`] that shares this handle's thread locks.
    ///
    /// The SDK builds one store per call, so a store's own locks would not
    /// serialize anything: sharing them makes concurrent callers (the MCP
    /// server serves requests in parallel) serialize their read-modify-write
    /// instead of losing updates (FIND-599/FIND-600).
    fn thread_store<'e>(&self, engine: &'e StorageEngine) -> ThreadStore<'e> {
        ThreadStore::with_shared_locks(
            engine,
            self.thread_message_lock.clone(),
            self.thread_index_lock.clone(),
        )
    }

    /// Create a new conversation thread.
    ///
    /// Returns the thread's numeric ID. Pass `ttl_secs` for a TTL window of
    /// that many seconds of **inactivity** — each `send_message` re-arms it —
    /// which is evaluated by [`Self::purge_expired_threads`]: there is no
    /// background expiry (FIND-800).
    pub fn create_thread(&self, title: &str, ttl_secs: Option<u64>) -> Result<u128> {
        let engine = self.engine_handle()?;
        let store = self.thread_store(&engine);
        store.create(
            CreateThread {
                title,
                metadata: HashMap::new(),
                ttl_secs,
            },
            None,
        )
    }

    /// Append a message to a thread.
    pub fn send_message(&self, thread_id: u128, role: &str, content: &str) -> Result<()> {
        let engine = self.engine_handle()?;
        let store = self.thread_store(&engine);
        store.send_message(thread_id, role, content, HashMap::new(), None)
    }

    /// Retrieve a thread by its ID.
    pub fn get_thread(&self, thread_id: u128) -> Result<Option<crate::agentic::MessageThread>> {
        let engine = self.engine_handle()?;
        let store = self.thread_store(&engine);
        store.get(thread_id)
    }

    /// List threads with pagination.
    pub fn list_threads(
        &self,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<crate::agentic::MessageThread>> {
        let engine = self.engine_handle()?;
        let store = self.thread_store(&engine);
        store.list(limit, offset)
    }

    /// Delete a thread by its ID.
    pub fn delete_thread(&self, thread_id: u128) -> Result<()> {
        let engine = self.engine_handle()?;
        let store = self.thread_store(&engine);
        store.delete(thread_id)
    }

    /// Purge threads whose TTL has expired.
    ///
    /// Returns the number of threads removed.
    pub fn purge_expired_threads(&self) -> Result<usize> {
        let engine = self.engine_handle()?;
        let store = self.thread_store(&engine);
        store.purge_expired_threads()
    }

    /// Recover archived (shadow-archived) nodes that belonged to a summary node.
    ///
    /// Scans the TombstoneStorage partition for nodes with a `belonged_to`
    /// edge targeting `summary_id`, re-activates them, and inserts them
    /// back into the active store.
    #[tracing::instrument(skip(self), err)]
    pub fn recover_archived_nodes(&self, summary_id: u128) -> Result<Vec<crate::sdk::NodeRecord>> {
        let engine = self.engine_handle()?;
        let nodes = engine.recover_archived_nodes(summary_id)?;
        Ok(nodes
            .into_iter()
            .map(|n| engine.node_to_record(n))
            .collect())
    }

    /// Flush and close the embedded engine handle.
    #[tracing::instrument(skip(self), err)]
    pub fn close(&self) -> Result<()> {
        if let Err(e) = self.flush() {
            tracing::warn!("flush failed: {e}");
        }
        let mut guard = self.engine.write();
        *guard = None;
        Ok(())
    }

    // ── Filesystem Snapshots ──

    /// Create a filesystem snapshot via hard links for immutable files and copies
    /// for mutable files (Unix), or copies on Windows.
    ///
    /// Data and backend files are captured under `<data_dir>/snapshots/<name>`.
    /// RocksDB uses a native checkpoint before its files are copied.
    /// The capture holds the engine's write quiesce lock across the whole
    /// mirror (FIND-651): concurrent writers block up to
    /// `insert_lock_timeout_ms` and then fail with a retriable
    /// [`crate::error::Error::Timeout`]; the snapshot always observes a file
    /// set frozen at a commit boundary.
    pub fn create_snapshot(&self, name: &str) -> Result<crate::storage::FsSnapshot> {
        let engine = self.engine_handle()?;
        engine.create_snapshot(name)
    }

    /// List all existing snapshot names.
    pub fn list_snapshots(&self) -> Result<Vec<String>> {
        let engine = self.engine_handle()?;
        engine.list_snapshots()
    }

    /// Restore the database directory from a physical snapshot (MCP-34b).
    ///
    /// Static associated function: the restore swaps `<storage_path>/data`
    /// on disk, which requires that NO engine holds the database open —
    /// hence it does not take `&self`. Expected flow:
    ///
    /// ```ignore
    /// db.close()?;                                        // release fs2 lock + handles
    /// let db = Embedded::restore_from(config.clone(), "snap-1")?;  // swap + reopen
    /// ```
    ///
    /// Validates `name` as a plain identifier (anti path-traversal), fails
    /// with `NotFound` if the snapshot does not exist, stages the live data
    /// directory aside with rollback-on-failure, copies the snapshot contents
    /// back, and reopens a fresh engine over the restored directory (indexes
    /// rebuild from storage on open). Complete snapshots must match
    /// `config.backend_kind`; restore does not migrate backends. See
    /// [`StorageEngine::snapshot_restore`] for the full safety contract.
    pub fn restore_from(config: Config, name: &str) -> Result<Self> {
        StorageEngine::snapshot_restore_for_backend(
            Path::new(&config.storage_path),
            name,
            config.backend_kind,
        )?;
        Self::open_with_config(config)
    }

    /// Restore and reopen, reporting whether the snapshot included backend state.
    pub fn restore_from_with_backend(config: Config, name: &str) -> Result<(Self, bool)> {
        let (_, backend_restored) = StorageEngine::snapshot_restore_for_backend(
            Path::new(&config.storage_path),
            name,
            config.backend_kind,
        )?;
        Ok((Self::open_with_config(config)?, backend_restored))
    }
}

/// Open the audit sink for the governed memory surface (proof-of-write §6.2):
///
/// 1. `config.audit_log_path` when configured (any backend);
/// 2. otherwise `<storage_path>/audit.jsonl` for file-backed databases;
/// 3. for `:memory:` backends, a process-lifetime in-memory sink that is
///    declared **non-durable** and creates no files.
///
/// A failed open never blocks `Embedded::open` (§6.5): the failure is stored in
/// the logger, so reads keep working while required writes fail closed with
/// `GovernanceUnavailable`.
///
/// File-backed sinks are shared per canonical path (FIND-1034): every wrapper
/// over the same engine (or any handle on the same audit file) uses ONE
/// logger, so the Merkle chain has a single head instead of one head per
/// wrapper interleaving into the same file.
fn init_audit(config: &Config) -> Option<Arc<crate::audit::AuditLogger>> {
    let path = match &config.audit_log_path {
        Some(path) => path.clone(),
        None if config.backend_kind == crate::backend::BackendKind::InMemory => {
            return Some(Arc::new(crate::audit::AuditLogger::in_memory()));
        }
        None => std::path::PathBuf::from(&config.storage_path).join("audit.jsonl"),
    };
    match crate::audit::AuditLogger::shared_with_rotation(
        &path,
        config.audit_max_bytes,
        config.audit_max_files,
    ) {
        Ok(logger) => Some(logger),
        Err(e) => {
            tracing::warn!(
                path = %path.display(),
                error = %e,
                "audit sink unavailable: memory writes fail closed while audit is required"
            );
            Some(Arc::new(crate::audit::AuditLogger::unavailable(
                &path,
                e.to_string(),
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_empty_embedded() -> Embedded {
        Embedded::test_empty(Config::default())
    }

    // ── Debug ──

    #[test]
    fn test_debug_impl_closed() {
        let e = make_empty_embedded();
        let d = format!("{:?}", e);
        assert!(d.contains("Embedded"), "got: {d}");
        assert!(d.contains("is_open"), "got: {d}");
        assert!(d.contains("false"), "got: {d}");
    }

    #[test]
    fn test_debug_impl_contains_config() {
        let e = make_empty_embedded();
        let d = format!("{:?}", e);
        assert!(d.contains("config"), "got: {d}");
    }

    // ── engine_handle ──

    #[test]
    fn test_engine_handle_none_errors() {
        let e = make_empty_embedded();
        let result = e.engine_handle();
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(err.to_string().contains("initialized"), "got: {err}");
    }

    // ── close ──

    #[test]
    fn test_close_on_empty_ok() {
        let e = make_empty_embedded();
        // close on an already-None engine should not panic
        assert!(e.close().is_ok());
    }

    #[test]
    fn test_close_then_engine_handle_fails() {
        let e = make_empty_embedded();
        let _ = e.close();
        let result = e.engine_handle();
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(err.to_string().contains("initialized"), "got: {err}");
    }

    // ── Config defaults used by builder ──

    #[test]
    fn test_default_config_values() {
        let cfg = Config::default();
        assert!(!cfg.read_only);
        assert_eq!(cfg.port, 8080);
        assert_eq!(cfg.host, "127.0.0.1");
    }

    // ── recover_archived_nodes ──

    #[test]
    fn test_recover_archived_nodes_empty() {
        let dir = tempfile::tempdir().unwrap();
        let embedded = Embedded::open(dir.path()).unwrap();
        let result = embedded.recover_archived_nodes(42);
        assert!(
            result.is_ok(),
            "recover_archived_nodes should succeed on empty DB"
        );
        let nodes = result.unwrap();
        assert!(nodes.is_empty(), "no archived nodes to recover");
    }

    #[test]
    fn test_recover_archived_nodes_with_data() {
        let dir = tempfile::tempdir().unwrap();
        let embedded = Embedded::open(dir.path()).unwrap();
        let engine = embedded.engine_handle().unwrap();

        // Insert an archived node directly into TombstoneStorage
        let belonged_to_id = engine.intern_label("belonged_to");
        let mut archived = crate::node::UnifiedNode::new(100);
        archived.edges.push(crate::node::Edge {
            target: 1,
            label_id: belonged_to_id,
            weight: 1.0,
            reverse: false,
            created_at_ms: 1,
            ..Default::default()
        });
        let data = postcard::to_allocvec(&archived)
            .map_err(|e| format!("serialization: {e}"))
            .unwrap();
        engine
            .put_to_partition(
                crate::storage::BackendPartition::TombstoneStorage,
                b"archived_100",
                &data,
            )
            .expect("put archived node");

        // Recover via the SDK method
        let nodes = embedded.recover_archived_nodes(1).unwrap();
        assert_eq!(nodes.len(), 1, "should recover 1 node");
        assert_eq!(nodes[0].id, 100, "recovered node id should match");
    }

    #[test]
    fn test_from_engine_shares_purge_lock_across_wrappers() {
        let dir = tempfile::tempdir().unwrap();
        let db = Embedded::open(dir.path()).unwrap();
        let engine = db.engine_handle().unwrap();

        let w1 = Embedded::from_engine(engine.clone());
        let w2 = Embedded::from_engine(engine);

        assert!(
            Arc::ptr_eq(&db.purge_lock, &w1.purge_lock),
            "Embedded::from_engine must share purge_lock with original Embedded handle"
        );
        assert!(
            Arc::ptr_eq(&w1.purge_lock, &w2.purge_lock),
            "multiple Embedded::from_engine wrappers on the same StorageEngine must share purge_lock"
        );

        let guard = w1.purge_lock.write();
        assert!(
            w2.purge_lock.try_write().is_none(),
            "sibling wrapper must contend on the same purge_lock"
        );
        drop(guard);
    }

    #[test]
    fn test_from_engine_shares_sdk_locks_across_wrappers() {
        let dir = tempfile::tempdir().unwrap();
        let db = Embedded::open(dir.path()).unwrap();
        let engine = db.engine_handle().unwrap();

        let w1 = Embedded::from_engine(engine.clone());
        let w2 = Embedded::from_engine(engine);

        assert!(Arc::ptr_eq(&db.supersede_lock, &w1.supersede_lock));
        assert!(Arc::ptr_eq(&w1.supersede_lock, &w2.supersede_lock));
        assert!(Arc::ptr_eq(&db.merge_lock, &w1.merge_lock));
        assert!(Arc::ptr_eq(&w1.merge_lock, &w2.merge_lock));
        assert!(Arc::ptr_eq(
            &w1.thread_message_lock,
            &w2.thread_message_lock
        ));
        assert!(Arc::ptr_eq(&w1.thread_index_lock, &w2.thread_index_lock));
        assert!(Arc::ptr_eq(&w1.skill_write_lock, &w2.skill_write_lock));
        assert!(Arc::ptr_eq(&w1.dedup_filter, &w2.dedup_filter));

        let g1 = w1.supersede_lock.lock();
        assert!(
            w2.supersede_lock.try_lock().is_none(),
            "sibling wrapper must contend on shared supersede_lock (FIND-661)"
        );
        drop(g1);

        let g2 = w1.merge_lock.lock();
        assert!(
            w2.merge_lock.try_lock().is_none(),
            "sibling wrapper must contend on shared merge_lock (FIND-661)"
        );
        drop(g2);
    }

    // ── shared audit logger (FIND-1034) ──

    fn audit_event(key: &str) -> crate::audit::AuditEvent {
        crate::audit::AuditEvent::new("put", "ns", key, "ok", None)
    }

    /// Events already in the file before a test writes (the opener may have
    /// journaled during `open`; assertions must be relative, not absolute).
    fn audit_events_on_disk(path: &Path) -> usize {
        crate::audit::verify_merkle_trail(path)
            .map(|report| report.events_verified)
            .unwrap_or(0)
    }

    /// FIND-1034: every `Embedded` wrapper over the same engine shares ONE
    /// audit logger. A per-wrapper logger keeps its own Merkle head, so two
    /// writers interleave entries whose `prev_entry_hash` chains diverge.
    #[test]
    fn test_audit_from_engine_shares_logger_across_wrappers() {
        let dir = tempfile::tempdir().unwrap();
        let db = Embedded::open(dir.path()).unwrap();
        let engine = db.engine_handle().unwrap();

        let w1 = Embedded::from_engine(engine.clone());
        let w2 = Embedded::from_engine(engine);

        let opener = db.audit.as_ref().expect("file-backed audit logger");
        let first = w1.audit.as_ref().expect("file-backed audit logger");
        let second = w2.audit.as_ref().expect("file-backed audit logger");
        assert!(
            Arc::ptr_eq(opener, first),
            "from_engine must share the audit logger with the handle that opened the file"
        );
        assert!(
            Arc::ptr_eq(first, second),
            "two wrappers over one engine must share ONE audit logger (FIND-1034)"
        );
    }

    /// FIND-1034 acceptance: writes interleaved through two wrappers must keep
    /// a single verifiable Merkle chain. Pre-fix each wrapper chained from its
    /// own head, so the second writer broke `prev_entry_hash`.
    #[test]
    fn test_audit_chain_verifies_with_interleaved_wrappers() {
        let dir = tempfile::tempdir().unwrap();
        let db = Embedded::open(dir.path()).unwrap();
        let path = db.audit_path().expect("file-backed audit sink");
        let before = audit_events_on_disk(&path);
        let engine = db.engine_handle().unwrap();

        let w1 = Embedded::from_engine(engine.clone());
        let w2 = Embedded::from_engine(engine);

        for i in 0..10 {
            w1.audit_commit(audit_event(&format!("w1_{i}")))
                .expect("audit commit through w1");
            w2.audit_commit(audit_event(&format!("w2_{i}")))
                .expect("audit commit through w2");
        }

        let report =
            crate::audit::verify_merkle_trail(&path).expect("interleaved Merkle chain must verify");
        assert_eq!(
            report.events_verified,
            before + 20,
            "every interleaved event must be chained exactly once"
        );
    }

    /// FIND-1034: the single logger serializes real concurrent writers (the
    /// per-logger sink + head mutexes), so the chain stays valid under races.
    #[test]
    fn test_audit_chain_verifies_under_concurrent_wrappers() {
        let dir = tempfile::tempdir().unwrap();
        let db = Embedded::open(dir.path()).unwrap();
        let path = db.audit_path().expect("file-backed audit sink");
        let before = audit_events_on_disk(&path);
        let engine = db.engine_handle().unwrap();

        let writers: Vec<_> = (0..2)
            .map(|t| {
                let wrapper = Embedded::from_engine(engine.clone());
                std::thread::spawn(move || {
                    for i in 0..25 {
                        wrapper
                            .audit_commit(audit_event(&format!("t{t}_{i}")))
                            .expect("concurrent audit commit");
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().expect("writer thread must not panic");
        }

        let report =
            crate::audit::verify_merkle_trail(&path).expect("concurrent Merkle chain must verify");
        assert_eq!(report.events_verified, before + 50);
    }

    /// FIND-1034: the registry holds only `Weak` handles, so the chain must
    /// survive a full close/reopen cycle: the new logger recovers the head
    /// from the file (`read_last_entry_hash`) instead of restarting at genesis.
    #[test]
    fn test_audit_chain_continues_after_all_handles_drop() {
        let dir = tempfile::tempdir().unwrap();
        {
            let db = Embedded::open(dir.path()).unwrap();
            db.audit_commit(audit_event("a")).expect("first commit");
        }

        let db = Embedded::open(dir.path()).unwrap();
        let path = db.audit_path().expect("file-backed audit sink");
        // `open` may journal events of its own: assert relative to the file.
        let before = audit_events_on_disk(&path);
        db.audit_commit(audit_event("b"))
            .expect("commit after reopen");

        let report =
            crate::audit::verify_merkle_trail(&path).expect("chain must continue across reopen");
        assert_eq!(report.events_verified, before + 1);
    }

    /// FIND-1034: T7 semantics are preserved across wrappers — a sink that
    /// cannot be opened is unavailable for every handle and required writes
    /// fail closed (`GovernanceUnavailable`), never silently succeed.
    #[test]
    fn test_audit_broken_sink_stays_fail_closed_across_wrappers() {
        let dir = tempfile::tempdir().unwrap();
        let audit_path = dir.path().join("audit.jsonl");
        // A directory where the audit file goes: `OpenOptions` fails
        // deterministically on every platform, without permission bits.
        std::fs::create_dir(&audit_path).unwrap();
        let config = Config {
            storage_path: dir.path().join("db").to_string_lossy().into_owned(),
            audit_log_path: Some(audit_path),
            ..Config::default()
        };
        let db = Embedded::open_with_config(config).expect("a broken sink never fails open");
        let engine = db.engine_handle().unwrap();
        let w1 = Embedded::from_engine(engine.clone());
        let w2 = Embedded::from_engine(engine);

        for (name, handle) in [("db", &db), ("w1", &w1), ("w2", &w2)] {
            assert!(
                !handle.audit_available(),
                "{name}: the broken sink must be unavailable"
            );
            let err = handle
                .audit_commit(audit_event("k"))
                .expect_err("required audit with a broken sink must fail closed");
            assert!(
                matches!(
                    err,
                    Error::AdmissionRejected {
                        code: crate::admission::RejectionCode::GovernanceUnavailable,
                        ..
                    }
                ),
                "{name}: expected GovernanceUnavailable, got {err:?}"
            );
        }
    }
}
