//! Fjall-backed implementation of `StorageBackend`.
//!
//! This adapter maps the `StorageBackend` trait onto `fjall` v3.1.x.
//!
//! ## Fjall API model (v3.1.4)
//!
//! - **`fjall::Database`**: Top-level container. Owns the journal and all
//!   keyspaces. One per engine path. Equivalent to a RocksDB `DB` instance.
//! - **`fjall::Keyspace`**: A named LSM-tree within the Database. Each
//!   `BackendPartition` maps 1:1 to a Keyspace using the same string names
//!   as the RocksDB column families.
//! - **`fjall::OwnedWriteBatch`** (aliased as `WriteBatch`): Atomic batch
//!   that can span multiple Keyspaces. Equivalent to RocksDB `WriteBatch`.
//! - **`fjall::PersistMode`**: Controls durability on `Database::persist()`.
//!   `SyncAll` = fsync(data + metadata), strongest guarantee.
//!
//! ## Limitations vs RocksDB
//!
//! - **No physical read-only open** (FIND-648, upstream-blocked): fjall 3.1.12
//!   has no read-only mode (fjall#313; 0 occurrences of `read_only` in its
//!   source), so `config.read_only` is a *logical* barrier here (see
//!   [`FjallBackend`]). A reader-by-copy was evaluated and rejected: without a
//!   snapshot API the copy can tear, and its cost is unbounded. Physical
//!   read-only is served by the RocksDB backend.
//! - **No checkpoint**: Fjall does not expose a point-in-time snapshot-to-disk
//!   API, so it does NOT implement the `Snapshotable` role
//!   (`as_snapshotable() == None`, `supports_checkpoint == false`).
//! - **Compaction via keyspace rewrite**: Fjall manages LSM compaction
//!   internally but its WAL/journal (`0.jnl`) retains all key-value history
//!   (including tombstoned entries) until Fjall's own GC runs. For physical
//!   erasure (FIND-343 / EGO-16), `FjallBackend` implements `Compactable`
//!   via an **atomic keyspace rewrite**: it copies only live key-value pairs
//!   to a fresh `Database` at a temp path, drops all file handles (required
//!   on Windows), replaces the data directory, and reopens — producing a
//!   journal that contains no trace of previously deleted data.
//!
//! ## Thread safety
//!
//! All mutable state (the `Database` handle and all `Keyspace` handles) lives
//! inside a `parking_lot::RwLock<Option<FjallInner>>`. Normal read-path
//! operations take a read lock; `compact()` takes an exclusive write lock,
//! performs the full rewrite, and replaces `inner` with the fresh handles
//! before releasing. The slot is `None` only inside that write-locked swap, and
//! [`SwapGuard`] restores it on every exit path (panic included) so a reader
//! can never observe it empty.

use std::ffi::OsString;
use std::ops::Bound;
use std::path::{Path, PathBuf};

use crate::backend::{BackendPartition, BackendWriteOp, Compactable, Scannable, StorageBackend};
use crate::config::Config;
use crate::error::{ChainedError, Error, Result};
use crate::utils::fs::{sync_parent_dir, write_atomic_unique};
use fjall::{Database, Keyspace, KeyspaceCreateOptions, PersistMode};
use parking_lot::{MappedRwLockReadGuard, RwLock, RwLockReadGuard};
use tracing::info;

// ─── Error & durability helpers ──────────────────────────────────────────────

/// Wrap a backend or filesystem error while preserving its `.source()` chain.
#[inline]
fn backend_err(
    ctx: impl std::fmt::Display,
    source: impl std::error::Error + Send + Sync + 'static,
) -> Error {
    Error::Backend(ChainedError::with_source(ctx, source))
}

/// fsync a directory so preceding renames/removals become durable on POSIX.
///
/// Reuses [`sync_parent_dir`] via a synthetic child path (same convention as
/// `storage::engine`): on POSIX it opens `dir` and calls `sync_all()`; on
/// Windows it is a documented no-op because opening a directory as a `File`
/// fails with `PermissionDenied` and NTFS does not rely on directory fsync.
#[inline]
fn sync_dir(dir: &Path) -> std::io::Result<()> {
    sync_parent_dir(&dir.join(".sync"))
}

/// Read every entry name inside `dir` in deterministic order without silently
/// dropping per-entry `io::Error`s.
fn read_dir_names(dir: &Path, ctx: &str) -> Result<Vec<OsString>> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(|e| backend_err(ctx, e))? {
        let entry = entry.map_err(|e| backend_err(format!("{ctx} entry"), e))?;
        names.push(entry.file_name());
    }
    names.sort();
    Ok(names)
}

/// Tracks how far `swap_and_reopen` has progressed on disk so `compact()` can
/// roll back a half-completed swap after catching a panic (outside the unwind,
/// where `FjallInner::reopen` is safe from fjall's poison guard).
#[derive(Default)]
struct SwapProgress {
    moved_to_backup: Vec<OsString>,
    installed_from_tmp: Vec<OsString>,
    /// Set once every compacted entry is in `data_path` and only post-Phase-2
    /// `sync_dir` failed. In that state `data_path` holds the complete new DB
    /// (not yet fsync'd on POSIX), and `backup_path` is intentionally kept on
    /// disk rather than rolled back.
    phase2_unsynced: bool,
    /// Set once `swap.commit(final_inner)` has succeeded.
    committed: bool,
}

/// Best-effort rollback of a failed surgical swap.
///
/// Moves newly installed entries back to `tmp_path` and restores backed-up
/// original entries from `backup_path` into `data_path`, then syncs
/// `data_path` (POSIX). Returns `true` iff every touched entry was restored
/// without error (so callers know whether `tmp_path` is safe to delete).
fn rollback_swap(
    data_path: &Path,
    tmp_path: &Path,
    backup_path: &Path,
    moved_to_backup: &[OsString],
    installed_from_tmp: &[OsString],
) -> bool {
    let mut all_restored = true;
    for entry_name in installed_from_tmp.iter().rev() {
        let src = data_path.join(entry_name);
        let dst = tmp_path.join(entry_name);
        if src.exists() {
            if let Err(e) = std::fs::rename(&src, &dst) {
                all_restored = false;
                tracing::error!(
                    entry = ?entry_name,
                    error = %e,
                    "compact(Fjall): rollback failed to move compacted entry back to tmp"
                );
            }
        }
    }
    for entry_name in moved_to_backup.iter().rev() {
        if is_swap_state_artifact(entry_name) {
            continue;
        }
        let src = backup_path.join(entry_name);
        let dst = data_path.join(entry_name);
        if src.exists() {
            if let Err(e) = std::fs::rename(&src, &dst) {
                all_restored = false;
                tracing::error!(
                    entry = ?entry_name,
                    error = %e,
                    "compact(Fjall): rollback failed to restore original entry from backup"
                );
            }
        }
    }
    if let Err(e) = sync_dir(data_path) {
        tracing::error!(
            error = %e,
            "compact(Fjall): rollback failed to sync data directory"
        );
    }
    all_restored
}

const SWAP_STATE_FILE: &str = ".vanta_swap_state";
const SWAP_STATE_IN_PROGRESS: &str = "in_progress";
const SWAP_STATE_COMMITTED: &str = "committed";
const SWAP_STATE_PHASE2_UNSYNCED: &str = "phase2_unsynced";

/// Persist the durable swap phase marker inside `backup_path` atomically.
fn write_swap_state(backup_path: &Path, state: &str) -> Result<()> {
    let marker_path = backup_path.join(SWAP_STATE_FILE);
    write_atomic_unique(&marker_path, state.as_bytes())
        .map_err(|e| backend_err(format!("compact: write swap state '{state}'"), e))
}

/// True for the swap state marker itself or an interrupted atomic-write temp
/// file belonging to that marker inside `backup_path`.
#[inline]
fn is_swap_state_artifact(name: &std::ffi::OsStr) -> bool {
    let s = name.to_string_lossy();
    s == SWAP_STATE_FILE || (s.starts_with(SWAP_STATE_FILE) && s.ends_with(".tmp"))
}

/// True if `path` exists as a directory entry (does not follow symlinks).
#[inline]
fn path_exists_no_follow(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// True if `path` itself (without following symlinks) is a directory.
#[inline]
fn is_real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// Remove the swap state marker (and any leftover `.vanta_swap_state.*.tmp`
/// temp files) inside `backup_path` so `remove_dir(backup_path)` succeeds.
fn remove_swap_state_artifacts(backup_path: &Path) {
    let Ok(names) = read_dir_names(backup_path, "compact: list swap state artifacts") else {
        return;
    };
    for name in names {
        if is_swap_state_artifact(&name) {
            if let Err(e) = std::fs::remove_file(backup_path.join(&name)) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!(
                        path = %backup_path.join(&name).display(),
                        error = %e,
                        "compact(Fjall): failed to remove swap state artifact"
                    );
                }
            }
        }
    }
}

/// Roll back a failed or panicked swap, remove the emptied `backup_path`
/// (preserving it with a warning if any restore failed), and remove `tmp_path`
/// when all original entries were safely restored.
fn rollback_and_cleanup(
    data_path: &Path,
    tmp_path: &Path,
    backup_path: &Path,
    progress: &SwapProgress,
) {
    let all_restored = rollback_swap(
        data_path,
        tmp_path,
        backup_path,
        &progress.moved_to_backup,
        &progress.installed_from_tmp,
    );
    if all_restored {
        remove_swap_state_artifacts(backup_path);
    }
    if let Err(rm_err) = std::fs::remove_dir(backup_path) {
        if rm_err.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(
                path = %backup_path.display(),
                error = %rm_err,
                "compact(Fjall): could not remove backup directory after rollback"
            );
        }
    }
    if all_restored && path_exists_no_follow(tmp_path) {
        cleanup_compaction_dir(tmp_path, "tmp (after rollback)");
    } else if !all_restored && path_exists_no_follow(tmp_path) {
        tracing::warn!(
            path = %tmp_path.display(),
            "compact(Fjall): rollback was incomplete; preserving tmp directory for recovery"
        );
    }
}

/// Normalize an empty `Path::parent()` (`""` for relative single-segment paths
/// like `"db"`) to `Path::new(".")` so filesystem calls succeed.
#[inline]
fn normalize_parent(parent: &Path) -> &Path {
    if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    }
}

/// Remove a file, symlink, or directory without following symlinks.
/// Returns `Ok(())` when `path` does not exist.
fn remove_path_if_exists(path: &Path, ctx: &str) -> Result<()> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(backend_err(ctx, e)),
    };
    let res = if meta.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    res.map_err(|e| backend_err(ctx, e))
}

/// Recover (or warn about, when `read_only`) orphaned compaction backup
/// directories `.{db_name}.fjall_compaction_bak_*` left beside `db_path` by a
/// hard crash or power loss during `compact()`'s two-phase surgical swap.
///
/// Safety invariants (durable `.vanta_swap_state` marker):
/// - When `read_only` is `true`, **never** mutates disk (preserves the
///   FIND-632 logical read-only barrier); only emits `tracing::warn!` with the
///   observed marker state (if readable).
/// - When `read_only` is `false`:
///   - Multiple orphaned backups fail closed (`Err`) because generation
///     ordering cannot be proven from PID strings.
///   - `"committed"`: the swap already committed and only cleanup failed;
///     **never** modifies `db_path` — discards stale `backup_path` and its
///     matching `tmp_path` sibling.
///   - `"in_progress"`: the swap crashed mid-flight before commit; restores
///     only backup entries excluding `.vanta_swap_state` (and any atomic-write
///     temp artifact), removes colliding partial entries, never touches
///     `data/`, `.vanta.lock`, or other `StorageEngine`-owned entries, fsyncs
///     `db_path` (POSIX), removes the backup and matching `tmp_path` sibling.
///     If any restore step fails, returns `Err` without deleting `backup_path`.
///   - `"phase2_unsynced"`, missing, unreadable, or any unknown value: fails
///     closed (`Err`) because automatic rollback cannot prove no
///     post-compaction writes occurred (preventing silent data loss or
///     FIND-343 resurrection of deleted data).
fn recover_orphaned_compaction_backups(db_path: &Path, read_only: bool) -> Result<()> {
    let Some(db_name_os) = db_path.file_name() else {
        return Ok(());
    };
    let db_name = db_name_os.to_string_lossy();
    if db_name.is_empty() || db_name == "." || db_name == ".." {
        return Ok(());
    }
    let Some(raw_parent) = db_path.parent() else {
        return Ok(());
    };
    let parent = normalize_parent(raw_parent);
    if !parent.is_dir() {
        return Ok(());
    }

    let prefix = format!(".{db_name}.fjall_compaction_bak_");
    let parent_names = match read_dir_names(parent, "open: inspect parent dir for orphaned backups")
    {
        Ok(names) => names,
        Err(e) => {
            tracing::warn!(
                path = %parent.display(),
                error = %e,
                "open(Fjall): could not inspect parent directory for orphaned compaction backups"
            );
            return Ok(());
        }
    };

    let mut backups: Vec<(PathBuf, String)> = Vec::new();
    for name in parent_names {
        let name_str = name.to_string_lossy();
        if let Some(pid_suffix) = name_str.strip_prefix(&prefix) {
            let candidate = parent.join(&name);
            if is_real_dir(&candidate) {
                backups.push((candidate, pid_suffix.to_string()));
            }
        }
    }

    if backups.is_empty() {
        return Ok(());
    }

    if read_only {
        for (backup_path, _) in backups {
            let marker_path = backup_path.join(SWAP_STATE_FILE);
            let swap_state = match std::fs::read_to_string(&marker_path) {
                Ok(raw) => raw.trim().to_string(),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => "<missing>".to_string(),
                Err(e) => format!("<unreadable: {e}>"),
            };
            tracing::warn!(
                path = %backup_path.display(),
                swap_state = %swap_state,
                "open(Fjall): orphaned compaction backup detected on read_only open (not modified)"
            );
        }
        return Ok(());
    }

    if backups.len() > 1 {
        let listed = backups
            .iter()
            .map(|(p, _)| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Error::backend_error(format!(
            "open(Fjall): multiple orphaned compaction backups detected for '{}': [{listed}]; \
             refusing automatic recovery because generation ordering cannot be proven. \
             Inspect and remove stale backups manually.",
            db_path.display()
        )));
    }

    let Some((backup_path, pid_suffix)) = backups.into_iter().next() else {
        return Ok(());
    };
    let marker_path = backup_path.join(SWAP_STATE_FILE);
    let raw_state = std::fs::read_to_string(&marker_path).map_err(|e| {
        backend_err(
            format!(
                "open(Fjall): refusing automatic rollback of orphaned compaction backup '{}' \
                 because swap state marker '{}' is missing or unreadable (cannot prove no \
                 post-compaction writes occurred); inspect and remove it manually",
                backup_path.display(),
                marker_path.display()
            ),
            e,
        )
    })?;

    let tmp_path = parent.join(format!(".{db_name}.fjall_compaction_tmp_{pid_suffix}"));

    match raw_state.trim() {
        SWAP_STATE_COMMITTED => {
            cleanup_compaction_dir(&backup_path, "committed backup (after open)");
            let tmp_cleaned = if path_exists_no_follow(&tmp_path) {
                cleanup_compaction_dir(&tmp_path, "tmp (after committed backup cleanup)");
                !path_exists_no_follow(&tmp_path)
            } else {
                false
            };
            if let Err(e) = sync_dir(parent) {
                tracing::warn!(
                    path = %parent.display(),
                    error = %e,
                    "open(Fjall): failed to sync parent directory after discarding committed backup"
                );
            }
            tracing::warn!(
                backup = %backup_path.display(),
                tmp_cleaned,
                "open(Fjall): discarded stale committed compaction backup without modifying live database"
            );
            Ok(())
        }
        SWAP_STATE_IN_PROGRESS => {
            let entries = read_dir_names(&backup_path, "open: read orphaned backup dir")?;
            let restore_entries: Vec<OsString> = entries
                .into_iter()
                .filter(|name| !is_swap_state_artifact(name))
                .collect();

            if !restore_entries.is_empty() {
                if !path_exists_no_follow(db_path) {
                    std::fs::create_dir_all(db_path)
                        .map_err(|e| backend_err("open: create db dir for backup recovery", e))?;
                }

                for entry_name in &restore_entries {
                    let src = backup_path.join(entry_name);
                    let dst = db_path.join(entry_name);
                    remove_path_if_exists(
                        &dst,
                        &format!("open: remove partial entry {entry_name:?} before backup restore"),
                    )?;
                    std::fs::rename(&src, &dst).map_err(|e| {
                        backend_err(format!("open: restore backup entry {entry_name:?}"), e)
                    })?;
                }

                sync_dir(db_path)
                    .map_err(|e| backend_err("open: sync db dir after backup recovery", e))?;
            }

            remove_swap_state_artifacts(&backup_path);

            if let Err(e) = std::fs::remove_dir(&backup_path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    tracing::warn!(
                        path = %backup_path.display(),
                        error = %e,
                        "open(Fjall): failed to remove emptied compaction backup directory after recovery"
                    );
                }
            }

            let tmp_cleaned = if path_exists_no_follow(&tmp_path) {
                cleanup_compaction_dir(&tmp_path, "tmp (after open recovery)");
                !path_exists_no_follow(&tmp_path)
            } else {
                false
            };

            if let Err(e) = sync_dir(parent) {
                tracing::warn!(
                    path = %parent.display(),
                    error = %e,
                    "open(Fjall): failed to sync parent directory after backup recovery"
                );
            }

            tracing::warn!(
                backup = %backup_path.display(),
                restored_entries = restore_entries.len(),
                tmp_cleaned,
                "open(Fjall): recovered orphaned compaction backup after power loss"
            );
            Ok(())
        }
        other => Err(Error::backend_error(format!(
            "open(Fjall): refusing automatic rollback of orphaned compaction backup '{}' \
             with swap state '{}' (cannot prove no post-compaction writes occurred); \
             inspect the database and backup directory and remove the backup manually",
            backup_path.display(),
            other
        ))),
    }
}

/// Warn about leftover sibling backup directories from other PIDs without
/// deleting them (another live process may still own them).
fn warn_other_pid_backups(parent: &Path, db_name: &str, own_backup: &Path) {
    let parent = normalize_parent(parent);
    let prefix = format!(".{db_name}.fjall_compaction_bak_");
    let entries = match std::fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(e) => {
            tracing::warn!(
                path = %parent.display(),
                error = %e,
                "compact(Fjall): could not inspect parent directory for leftover backups"
            );
            return;
        }
    };
    for entry_res in entries {
        let entry = match entry_res {
            Ok(entry) => entry,
            Err(e) => {
                tracing::warn!(
                    path = %parent.display(),
                    error = %e,
                    "compact(Fjall): failed to read parent directory entry while checking backups"
                );
                continue;
            }
        };
        let path = entry.path();
        if path == own_backup {
            continue;
        }
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            tracing::warn!(
                path = %path.display(),
                "compact(Fjall): leftover compaction backup from another PID detected (not removed automatically)"
            );
        }
    }
}

/// Remove a staging or backup directory after a committed swap, logging any
/// error instead of failing an already-committed compaction.
fn cleanup_compaction_dir(dir: &Path, label: &str) {
    if let Err(e) = std::fs::remove_dir_all(dir) {
        tracing::warn!(
            path = %dir.display(),
            error = %e,
            "compact(Fjall): failed to remove {label} directory after commit"
        );
    }
}

// ─── Inner state ──────────────────────────────────────────────────────────────

/// All mutable Fjall handles owned by `FjallBackend`.
///
/// Bundled together so they can be atomically replaced during compaction
/// (`compact()` takes `RwLock::write()`, swaps the struct, and releases).
struct FjallInner {
    db: Database,
    default: Keyspace,
    tombstone_storage: Keyspace,
    compressed_archive: Keyspace,
    tombstones: Keyspace,
    namespace_index: Keyspace,
    payload_index: Keyspace,
    text_index: Keyspace,
    sparse_index: Keyspace,
    internal_metadata: Keyspace,
    versions: Keyspace,
}

impl FjallInner {
    /// Open (or create) all keyspaces in `db`. Takes ownership of `db`.
    fn open_keyspaces(db: Database) -> Result<Self> {
        macro_rules! ks {
            ($db:expr, $name:expr) => {
                $db.keyspace($name, KeyspaceCreateOptions::default)
                    .map_err(|e| backend_err(format!("open keyspace '{}'", $name), e))?
            };
        }

        let default = ks!(db, "default");
        let tombstone_storage = ks!(db, "tombstone_storage");
        let compressed_archive = ks!(db, "compressed_archive");
        let tombstones = ks!(db, "tombstones");
        let namespace_index = ks!(db, "namespace_index");
        let payload_index = ks!(db, "payload_index");
        let text_index = ks!(db, "text_index");
        let sparse_index = ks!(db, "sparse_index");
        let internal_metadata = ks!(db, "internal_metadata");
        let versions = ks!(db, "versions");

        Ok(FjallInner {
            db,
            default,
            tombstone_storage,
            compressed_archive,
            tombstones,
            namespace_index,
            payload_index,
            text_index,
            sparse_index,
            internal_metadata,
            versions,
        })
    }

    /// Reopen the database at `path` and all its keyspaces.
    ///
    /// Used by `compact()` to install the post-rewrite handles and by
    /// [`SwapGuard`] to repair the lock slot if the swap unwinds.
    fn reopen(path: &Path) -> Result<Self> {
        let db = Database::builder(path)
            .open()
            .map_err(|e| backend_err("reopen database", e))?;
        Self::open_keyspaces(db)
    }

    /// Resolve a `BackendPartition` to the corresponding `Keyspace` handle.
    fn keyspace(&self, partition: BackendPartition) -> &Keyspace {
        match partition {
            BackendPartition::Default => &self.default,
            BackendPartition::TombstoneStorage => &self.tombstone_storage,
            BackendPartition::CompressedArchive => &self.compressed_archive,
            BackendPartition::Tombstones => &self.tombstones,
            BackendPartition::NamespaceIndex => &self.namespace_index,
            BackendPartition::PayloadIndex => &self.payload_index,
            BackendPartition::TextIndex => &self.text_index,
            BackendPartition::SparseIndex => &self.sparse_index,
            BackendPartition::InternalMetadata => &self.internal_metadata,
            BackendPartition::Versions => &self.versions,
        }
    }

    /// Collect all live (non-tombstoned) KV pairs for every partition.
    fn collect_live_pairs(&self) -> Result<Vec<(BackendPartition, Vec<u8>, Vec<u8>)>> {
        let all_partitions = [
            BackendPartition::Default,
            BackendPartition::TombstoneStorage,
            BackendPartition::CompressedArchive,
            BackendPartition::Tombstones,
            BackendPartition::NamespaceIndex,
            BackendPartition::PayloadIndex,
            BackendPartition::TextIndex,
            BackendPartition::SparseIndex,
            BackendPartition::InternalMetadata,
            BackendPartition::Versions,
        ];

        let mut pairs: Vec<(BackendPartition, Vec<u8>, Vec<u8>)> = Vec::new();
        for partition in all_partitions {
            let ks = self.keyspace(partition);
            for item in ks.iter() {
                let kv = item
                    .into_inner()
                    .map_err(|e| backend_err("collect live pair", e))?;
                pairs.push((partition, kv.0.to_vec(), kv.1.to_vec()));
            }
        }
        Ok(pairs)
    }
}

// ─── FjallBackend ─────────────────────────────────────────────────────────────

/// Fjall-backed implementation of `StorageBackend`.
///
/// Owns a `fjall::Database` and nine `Keyspace` handles corresponding to
/// the `BackendPartition` variants. Created through `FjallBackend::open`.
///
/// All mutable state is guarded by a `parking_lot::RwLock` so that
/// `compact()` can safely replace the inner `Database` and `Keyspace`
/// handles in-place without exposing a data race.
pub(crate) struct FjallBackend {
    /// Path to the data directory (kept for reopening after compaction).
    path: PathBuf,
    /// FIND-632 / ADR-0001 (logical read-only barrier): when the engine is
    /// opened with `config.read_only`, every mutating `StorageBackend` call
    /// (`put`, `delete`, `write_batch`, `flush`, `compact`) is rejected with a
    /// typed error. Fjall exposes no physical read-only open (fjall#313): it
    /// always takes an exclusive `.lock` and replays/persists its journal, so
    /// the barrier here is *logical* — the engine's metadata, registry and
    /// data are never written, while Fjall's own open-time metadata (the
    /// allowlist pinned by `fjall_read_only_open_never_mutates_files`) may
    /// still change on disk. FIND-648 resolved the physical-open question as
    /// upstream-blocked: a reader-by-copy was rejected (no snapshot API →
    /// torn copy; unbounded copy cost), so this logical barrier is the
    /// shipped contract until fjall#313 lands.
    read_only: bool,
    /// Guarded handles. Every read-path operation takes `RwLock::read()`.
    /// `compact()` takes `RwLock::write()` for the full atomic rewrite.
    ///
    /// The slot is `None` only while `compact()` holds the write lock with the
    /// swap in flight (the old handles must be dropped before the directory
    /// rename). Readers cannot observe it (the write lock excludes them) and
    /// [`SwapGuard`] restores it on every exit path, panic included.
    inner: RwLock<Option<FjallInner>>,
}

impl FjallBackend {
    /// Open a Fjall database at `path`.
    ///
    /// Creates the database directory if it does not exist.
    /// Opens (or creates) one keyspace per `BackendPartition` using the
    /// same names as the RocksDB column families for semantic continuity.
    ///
    /// When `config.read_only` is set the open still succeeds (Fjall has no
    /// physical read-only mode) but the backend enforces a logical barrier:
    /// no `StorageBackend` mutation is performed afterwards. Two failure
    /// modes are mapped to typed errors (see [`Self::map_open_error`]).
    ///
    /// # Concurrency precondition
    ///
    /// Callers must hold the exclusive `.vanta.lock` (guaranteed by
    /// `StorageEngine::open`) before invoking `FjallBackend::open`: during
    /// `compact()`, `swap_and_reopen` drops Fjall's own handle lock before
    /// moving files, so an unlocked concurrent `FjallBackend::open` could race
    /// orphaned compaction backup recovery against a live swap.
    pub(crate) fn open(path: &str, config: &Config) -> Result<Self> {
        recover_orphaned_compaction_backups(Path::new(path), config.read_only)?;

        let db = Database::builder(path)
            .open()
            .map_err(|e| Self::map_open_error(e, path, config.read_only))?;

        let inner = FjallInner::open_keyspaces(db)?;

        info!("Fjall database opened at '{}'", path);

        Ok(Self {
            path: PathBuf::from(path),
            read_only: config.read_only,
            inner: RwLock::new(Some(inner)),
        })
    }

    /// Map a `fjall::Error` from `Database::open` to a typed `Error`.
    ///
    /// - `Locked` → [`Error::DatabaseBusy`]: another handle or process holds
    ///   the exclusive `.lock` (fjall-3.1.12 `src/locked_file.rs:55-77` —
    ///   `try_acquire` retries 3×100ms then returns `Error::Locked`).
    /// - `Io(PermissionDenied | ReadOnlyFilesystem)` on a `read_only` open →
    ///   [`Error::Io`] with an actionable message: Fjall writes its lock and
    ///   journal even on read-only opens (fjall-3.1.12 `src/db.rs:585` opens
    ///   `.lock` with `write(true)`; `src/db.rs:599` persists the journal
    ///   with `SyncAll`), so it cannot run on a non-writable filesystem.
    ///   Physical read-only requires the RocksDB backend.
    fn map_open_error(error: fjall::Error, path: &str, read_only: bool) -> Error {
        match error {
            fjall::Error::Locked => Error::DatabaseBusy(format!(
                "the Fjall backend at '{path}' is already locked by another handle or \
                 process: Fjall takes an exclusive `.lock` file lock on every open — \
                 read_only opens included (fjall-3.1.12 src/locked_file.rs:55-77). \
                 Close the other handle/process and retry."
            )),
            fjall::Error::Io(inner)
                if read_only
                    && matches!(
                        inner.kind(),
                        std::io::ErrorKind::PermissionDenied
                            | std::io::ErrorKind::ReadOnlyFilesystem
                    ) =>
            {
                Error::Io(std::io::Error::new(
                    inner.kind(),
                    format!(
                        "the Fjall backend cannot open '{path}' on a non-writable \
                         filesystem: Fjall needs write access for its `.lock` file and \
                         journal recovery even on a read_only open (fjall-3.1.12 \
                         src/db.rs:585 opens `.lock` with write(true); src/db.rs:599 \
                         persists the journal with SyncAll). A physical read-only open \
                         requires the RocksDB backend (backend_kind = \"rocksdb\"). \
                         Cause: {inner}"
                    ),
                ))
            }
            other => backend_err(format!("open Fjall database at '{path}'"), other),
        }
    }

    /// Read guard over the live handles.
    ///
    /// `inner` is `None` only while `compact()` holds the write lock with the
    /// swap in flight; the write lock excludes readers, so the `unreachable!`
    /// can only fire if a future change lets the slot escape un-restored. That
    /// is exactly the invariant [`SwapGuard`] exists to keep, and it is
    /// checked here instead of silently reading uninitialized memory.
    fn read_inner(&self) -> MappedRwLockReadGuard<'_, FjallInner> {
        RwLockReadGuard::map(self.inner.read(), |slot| match slot {
            Some(inner) => inner,
            None => unreachable!(
                "FjallInner must be restored before the write lock is released (SwapGuard)"
            ),
        })
    }

    fn eval_after_iter_failpoint(&self) {
        #[cfg(feature = "failpoints")]
        let _ = fail::eval("fjall_scan_after_iter", |_| {
            // Test-only probe (FIND-1056): runs at the exact point between
            // snapshot creation and materialization. If the read guard were
            // still held, `try_write` would fail and the probe would panic.
            assert!(
                self.inner.try_write().is_some(),
                "FIND-1056: scan must release the backend RwLock before materializing"
            );
        });
    }

    /// Owned fjall iterator over `partition` (all keys, or keys `>= prefix`),
    /// created under the backend read guard and usable after it is released.
    ///
    /// The `Iter` owns its snapshot nonce and every internal handle it reads
    /// from (fjall-3.1.12 `src/iter.rs:15-25`), so materializing outside the
    /// guard reads the same point-in-time snapshot the old under-lock loop
    /// read (`src/keyspace/mod.rs:426-430` opens the nonce at iterator
    /// creation). Holding `RwLock::read` for the whole copy stalls every
    /// writer, and once `compact()` queues its write guard `parking_lot` parks
    /// every new reader behind it too: a `SELECT *` would freeze the backend
    /// for its duration.
    fn snapshot_iter(&self, partition: BackendPartition, prefix: Option<&[u8]>) -> fjall::Iter {
        let iter = {
            let guard = self.read_inner();
            let ks = guard.keyspace(partition);
            match prefix {
                Some(prefix) => ks.range(prefix..),
                None => ks.iter(),
            }
        };
        self.eval_after_iter_failpoint();
        iter
    }

    /// Owned fjall range iterator strictly after `after_key` (or from the
    /// start when `None`), created under the backend read guard and released
    /// before the caller iterates so writers and `compact()` are not blocked
    /// (FIND-1056 / FIND-1152).
    fn snapshot_page_iter(
        &self,
        partition: BackendPartition,
        after_key: Option<&[u8]>,
    ) -> fjall::Iter {
        let iter = {
            let guard = self.read_inner();
            let ks = guard.keyspace(partition);
            match after_key {
                Some(cursor) => ks.range::<&[u8], _>((Bound::Excluded(cursor), Bound::Unbounded)),
                None => ks.iter(),
            }
        };
        self.eval_after_iter_failpoint();
        iter
    }

    /// FIND-632 / ADR-0001: reject every mutating call on a `read_only` open
    /// with a typed error — never silently write, never panic.
    ///
    /// Same `Validation { field: "read_only" }` contract as
    /// `StorageEngine::guard_write_allowed` (`storage/engine/stats.rs:16`),
    /// so callers observe one uniform error shape at both barriers.
    #[inline]
    fn ensure_writable(&self, op: &str) -> Result<()> {
        if self.read_only {
            return Err(Error::Validation {
                field: "read_only".into(),
                reason: format!(
                    "the Fjall backend at '{}' was opened read_only; `{op}` rejected \
                     (ADR-0001 logical barrier — Fjall has no physical read-only mode, \
                     see fjall#313)",
                    self.path.display()
                ),
            });
        }
        Ok(())
    }

    /// Compute a sibling directory path for compaction staging or backup.
    ///
    /// Keeping it next to `self.path` guarantees the same filesystem/volume so
    /// `std::fs::rename` is atomic on POSIX and Windows, and naming it after
    /// the database avoids races across concurrent databases (FIND-826).
    fn sibling_compaction_dir(&self, suffix: &str) -> Result<PathBuf> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| {
                Error::backend_error("FjallBackend::compact: data path has no parent directory")
            })?
            .to_path_buf();
        let db_name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        Ok(parent.join(format!(
            ".{db_name}.fjall_compaction_{suffix}_{}",
            std::process::id()
        )))
    }

    /// Steps 6–8 of `compact()`: move the live handles out, drop them, swap
    /// the Fjall-owned files on disk using a non-destructive backup directory
    /// with rollback on any error, fsync directory entries on POSIX, reopen
    /// and write the handles back.
    ///
    /// Runs under the exclusive write lock (`slot` is borrowed from it). On
    /// `Err` before post-Phase-2 `sync_dir`, `rollback_and_cleanup` restores
    /// the original entries and cleans up `backup_path`/`tmp_path` before
    /// [`SwapGuard`] reopens `self.path`. If post-Phase-2 `sync_dir` fails on
    /// POSIX, `self.path` holds the complete (unsynced) compacted DB,
    /// `backup_path` is intentionally preserved on disk, `progress.phase2_unsynced`
    /// is set, and `SwapGuard` reopens `self.path` while `compact()` returns
    /// `Err` so callers do not treat the swap as durable. On unwind,
    /// `compact()` reads `progress` and runs `rollback_and_cleanup` (unless
    /// `committed` or `phase2_unsynced`) before calling `FjallInner::reopen`.
    ///
    /// Note on power-loss atomicity: because `self.path` mixes Fjall-owned
    /// entries with `StorageEngine`-owned entries (`data/`, `.vanta.lock`),
    /// swapping cannot be a single directory rename without a storage layout
    /// migration. Moving old entries into `backup_path` (instead of deleting
    /// them up front) plus POSIX `sync_dir` makes in-process failures and
    /// panics reversible and leaves `backup_path` on disk for recovery after a
    /// hard crash.
    fn swap_and_reopen(
        &self,
        slot: &mut Option<FjallInner>,
        tmp_path: &Path,
        backup_path: &Path,
        progress: &mut SwapProgress,
    ) -> Result<()> {
        let Some(old_inner) = slot.take() else {
            unreachable!("live Fjall handles under the write lock");
        };

        // Armed before the old handles are dropped: an error return below is
        // repaired by its `Drop`; a panic is repaired by `compact()` after the
        // unwind (reopening while panicking yields a fjall-poisoned database).
        let swap = SwapGuard::new(slot, &self.path);

        // Releases every file lock on self.path before the rename below.
        drop(old_inner);

        #[cfg(feature = "failpoints")]
        fail::fail_point!("fjall_compact_after_read");

        // Surgical filesystem swap — only touch Fjall-owned entries.
        //
        // Rather than hard-coding Fjall's internal filenames (which differ
        // across minor versions: v3.1.x puts *.jnl directly in root while
        // older versions used a journals/ subdirectory), we discover the
        // Fjall-owned entries by reading the compacted tmp database's root.
        // Every entry that exists in tmp_path was created by Fjall and must
        // replace the corresponding stale entry in self.path.
        // Entries owned by StorageEngine (data/, .vanta.lock, etc.) live
        // only in self.path and are NEVER touched by this loop.
        let tmp_entries = read_dir_names(tmp_path, "compact: read tmp dir")?;

        if let Err(e) = std::fs::create_dir(backup_path) {
            rollback_and_cleanup(&self.path, tmp_path, backup_path, progress);
            return Err(backend_err("compact: create backup dir", e));
        }

        // Durable phase marker written BEFORE Phase 1 moves any entry so open-
        // time recovery can distinguish an interrupted swap ("in_progress")
        // from a committed swap whose cleanup failed ("committed") or an
        // unsynced Phase 2 ("phase2_unsynced").
        if let Err(e) = write_swap_state(backup_path, SWAP_STATE_IN_PROGRESS) {
            rollback_and_cleanup(&self.path, tmp_path, backup_path, progress);
            return Err(e);
        }

        // Phase 1: move stale Fjall entries into `backup_path` (reversible).
        for entry_name in &tmp_entries {
            let old_entry = self.path.join(entry_name);
            if !old_entry.exists() {
                continue;
            }
            let backup_entry = backup_path.join(entry_name);
            if let Err(e) = std::fs::rename(&old_entry, &backup_entry) {
                rollback_and_cleanup(&self.path, tmp_path, backup_path, progress);
                return Err(backend_err(
                    format!("compact: backup old entry {entry_name:?}"),
                    e,
                ));
            }
            progress.moved_to_backup.push(entry_name.clone());
        }

        // Persist phase-1 directory mutations before installing new entries.
        if let Err(e) = sync_dir(backup_path).and_then(|()| sync_dir(&self.path)) {
            rollback_and_cleanup(&self.path, tmp_path, backup_path, progress);
            return Err(backend_err("compact: sync backup/data dirs", e));
        }

        // Phase 2: move compacted entries from `tmp_path` into `self.path`.
        for entry_name in &tmp_entries {
            let src = tmp_path.join(entry_name);
            let dst = self.path.join(entry_name);
            if let Err(e) = std::fs::rename(&src, &dst) {
                rollback_and_cleanup(&self.path, tmp_path, backup_path, progress);
                return Err(backend_err(
                    format!("compact: move entry {entry_name:?}"),
                    e,
                ));
            }
            progress.installed_from_tmp.push(entry_name.clone());

            #[cfg(feature = "failpoints")]
            {
                let mut injected: Option<std::io::Error> = None;
                let _ = fail::eval("fjall_compact_mid_swap", |_| {
                    injected = Some(std::io::Error::other("injected mid-swap failure"));
                });
                if let Some(e) = injected {
                    rollback_and_cleanup(&self.path, tmp_path, backup_path, progress);
                    return Err(backend_err("compact: mid-swap failpoint", e));
                }
            }
        }

        // Durability barrier: persist all new entries in `self.path` on POSIX
        // before removing the backup directory. If syncing fails, `self.path`
        // already holds the complete new DB; keep `backup_path` on disk, mark
        // `phase2_unsynced` so unwind recovery will not roll it back blindly,
        // and return `Err` so callers do not treat the swap as durable
        // (matches `utils::fs::write_atomic`). `SwapGuard::drop` then reopens
        // `self.path`.
        if let Err(e) = sync_dir(&self.path) {
            progress.phase2_unsynced = true;
            if let Err(state_err) = write_swap_state(backup_path, SWAP_STATE_PHASE2_UNSYNCED) {
                tracing::warn!(
                    path = %backup_path.display(),
                    error = %state_err,
                    "compact(Fjall): failed to persist phase2_unsynced swap state marker"
                );
            }
            tracing::warn!(
                path = %backup_path.display(),
                error = %e,
                "compact(Fjall): data dir sync failed after Phase 2; keeping backup directory and returning error"
            );
            return Err(backend_err("compact: sync data dir after swap", e));
        }

        // Open final handles at the canonical path; on failure roll back so
        // `SwapGuard` reopens the intact original database instead of aborting.
        let final_inner = match FjallInner::reopen(&self.path) {
            Ok(inner) => inner,
            Err(e) => {
                rollback_and_cleanup(&self.path, tmp_path, backup_path, progress);
                return Err(backend_err("compact: reopen final db", e));
            }
        };
        swap.commit(final_inner);
        progress.committed = true;

        // Mark the backup as committed BEFORE deleting it so that if cleanup
        // fails or the process crashes before removal completes, the next open
        // discards the stale backup instead of rolling back committed data.
        let marker_ok = match write_swap_state(backup_path, SWAP_STATE_COMMITTED) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!(
                    path = %backup_path.display(),
                    error = %e,
                    "compact(Fjall): failed to mark backup as committed before cleanup"
                );
                false
            }
        };

        // Post-commit cleanup: log errors without failing the committed swap.
        cleanup_compaction_dir(backup_path, "backup");
        if !marker_ok && path_exists_no_follow(backup_path) {
            tracing::error!(
                path = %backup_path.display(),
                "compact(Fjall): committed backup could neither be marked committed nor removed; \
                 remove it manually before next restart"
            );
        }
        cleanup_compaction_dir(tmp_path, "tmp");
        if let Some(parent) = self.path.parent() {
            let parent = normalize_parent(parent);
            if let Err(e) = sync_dir(parent) {
                tracing::warn!(
                    path = %parent.display(),
                    error = %e,
                    "compact(Fjall): failed to sync parent directory after cleanup"
                );
            }
        }
        Ok(())
    }
}

// ─── StorageBackend ───────────────────────────────────────────────────────────

impl StorageBackend for FjallBackend {
    fn put(&self, partition: BackendPartition, key: &[u8], value: &[u8]) -> Result<()> {
        self.ensure_writable("put")?;
        self.read_inner()
            .keyspace(partition)
            .insert(key, value)
            .map_err(|e| backend_err("put", e))
    }

    fn get(&self, partition: BackendPartition, key: &[u8]) -> Result<Option<Vec<u8>>> {
        // FIND-1150: `slice.to_vec()` is required by the current
        // `StorageBackend::get` trait signature (`Result<Option<Vec<u8>>>` in
        // `src/backend.rs`). Avoiding this copy requires changing the trait
        // contract (tracked in Wave 2 / FIND-1152), not this backend alone.
        self.read_inner()
            .keyspace(partition)
            .get(key)
            .map(|opt| opt.map(|slice| slice.to_vec()))
            .map_err(|e| backend_err("get", e))
    }

    fn get_many(
        &self,
        partition: BackendPartition,
        keys: &[&[u8]],
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        let guard = self.read_inner();
        let ks = guard.keyspace(partition);
        keys.iter()
            .filter_map(|k| match ks.get(k) {
                Ok(Some(val)) => Some(Ok((k.to_vec(), val.to_vec()))),
                Ok(None) => None,
                Err(e) => Some(Err(backend_err("get_many", e))),
            })
            .collect()
    }

    fn delete(&self, partition: BackendPartition, key: &[u8]) -> Result<()> {
        self.ensure_writable("delete")?;
        self.read_inner()
            .keyspace(partition)
            .remove(key)
            .map_err(|e| backend_err("delete", e))
    }

    fn write_batch(&self, ops: Vec<BackendWriteOp>) -> Result<()> {
        self.ensure_writable("write_batch")?;
        // OwnedWriteBatch (type-aliased as WriteBatch) provides native atomic
        // writes across multiple Keyspaces within the same Database.
        // All operations are committed atomically via the shared journal.
        let guard = self.read_inner();
        let mut batch = guard.db.batch();
        for op in ops {
            match op {
                BackendWriteOp::Put {
                    partition,
                    key,
                    value,
                } => {
                    batch.insert(guard.keyspace(partition), key, value);
                }
                BackendWriteOp::Delete { partition, key } => {
                    batch.remove(guard.keyspace(partition), key);
                }
            }
        }
        batch
            .commit()
            .map_err(|e| backend_err("write_batch commit", e))
    }

    /// Flush pending writes to durable storage.
    ///
    /// Uses `PersistMode::SyncAll` which calls `fsync` on both data and
    /// metadata, providing the strongest durability guarantee Fjall offers.
    ///
    /// Per Fjall docs: "Persisting only affects durability, NOT consistency.
    /// Even without flushing data is crash-safe." The journal architecture
    /// provides crash consistency regardless; this call ensures data survives
    /// power loss.
    fn flush(&self) -> Result<()> {
        self.ensure_writable("flush")?;
        self.read_inner()
            .db
            .persist(PersistMode::SyncAll)
            .map_err(|e| backend_err("flush", e))
    }

    fn capabilities(&self) -> crate::backend::BackendCapabilities {
        crate::backend::BackendCapabilities {
            supports_checkpoint: false,
            // FIND-343: physical erasure via atomic keyspace rewrite.
            supports_manual_compaction: true,
            kind: crate::backend::BackendKind::Fjall,
        }
    }

    /// Whether the store holds no data at all.
    ///
    /// Cheap: every keyspace answers "is it empty?" without materialising
    /// its entries. Used by the at-rest encryption wiring to tell a
    /// brand-new database from an existing plaintext one.
    #[cfg(feature = "encryption")]
    fn is_empty(&self) -> Result<bool> {
        let guard = self.read_inner();
        for keyspace in [
            &guard.default,
            &guard.tombstone_storage,
            &guard.compressed_archive,
            &guard.tombstones,
            &guard.namespace_index,
            &guard.payload_index,
            &guard.text_index,
            &guard.sparse_index,
            &guard.internal_metadata,
            &guard.versions,
        ] {
            let empty = keyspace
                .is_empty()
                .map_err(|e| backend_err("is_empty", e))?;
            if !empty {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Expose the `Compactable` role.
    ///
    /// `FjallBackend` implements physical erasure via atomic keyspace rewrite
    /// (FIND-343): see [`FjallBackend`] module-level docs and
    /// [`Compactable::compact`] below.
    fn as_compactable(&self) -> Option<&dyn Compactable> {
        Some(self)
    }
}

// ─── Scannable ────────────────────────────────────────────────────────────────

/// Fjall serves the scan role. The snapshot role is NOT implemented
/// (Fjall exposes no point-in-time snapshot API): callers see
/// `as_snapshotable() == None` + `capabilities().supports_checkpoint == false`.
impl Scannable for FjallBackend {
    fn scan(&self, partition: BackendPartition) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        let mut result = Vec::new();
        for item in self.snapshot_iter(partition, None) {
            let kv = item.into_inner().map_err(|e| backend_err("scan", e))?;
            result.push((kv.0.to_vec(), kv.1.to_vec()));
        }
        Ok(result)
    }

    fn scan_page(
        &self,
        partition: BackendPartition,
        after_key: Option<&[u8]>,
        limit: usize,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut result = Vec::with_capacity(limit.min(1024));
        for item in self.snapshot_page_iter(partition, after_key) {
            let kv = item.into_inner().map_err(|e| backend_err("scan_page", e))?;
            result.push((kv.0.to_vec(), kv.1.to_vec()));
            if result.len() == limit {
                break;
            }
        }
        Ok(result)
    }

    fn scan_prefix_iter<'a>(
        &'a self,
        partition: BackendPartition,
        prefix: &'a [u8],
    ) -> Result<Box<dyn Iterator<Item = Result<(Vec<u8>, Vec<u8>)>> + 'a>> {
        // Eagerly collect all matching KV pairs, then return an infallible
        // iterator over the owned Vec. The fjall iterator is created under
        // the backend read guard and materialized after it is released
        // (`snapshot_iter`) — semantics are unchanged: the fjall iterator
        // pins the snapshot at creation, exactly as before.
        //
        // Why eager and not the lazy fjall iterator: `Iter` is not part of
        // the `Scannable` contract (no `Send` guarantee) and returning it
        // would change what callers observe (work done at call time, errors
        // surfaced later). `scan_prefix` callers iterate fully in the same
        // logical step, so materializing here is equivalent and keeps the
        // deployed concrete type (an owned `Vec` iterator).
        let mut results: Vec<Result<(Vec<u8>, Vec<u8>)>> = Vec::new();
        for item in self.snapshot_iter(partition, Some(prefix)) {
            let (key, value) = match item.into_inner() {
                Ok(kv) => kv,
                Err(e) => {
                    results.push(Err(backend_err("scan_prefix_iter", e)));
                    break;
                }
            };
            if !key.starts_with(prefix) {
                break;
            }
            results.push(Ok((key.to_vec(), value.to_vec())));
        }
        Ok(Box::new(results.into_iter()))
    }
}

// ─── Swap guard (FIND-1054) ───────────────────────────────────────────────────

/// RAII repair for the `compact()` slot swap.
///
/// `compact()` takes the live [`FjallInner`] out of the lock slot (dropping it
/// releases every file handle, which Windows requires before the directory
/// rename) and writes the reopened handles back afterwards. `parking_lot`
/// locks do not poison, so an unwinding panic in that window would otherwise
/// leave the slot empty forever: the next reader would panic and the handles
/// would never come back. This guard owns the window: while armed, its `Drop`
/// reopens the database at `path` and writes it back; if the reopen fails the
/// process aborts (an empty slot is not recoverable, and aborting is the
/// documented ceiling inherited from the previous `restore_or_panic!`).
///
/// On a panic the guard deliberately does *not* reopen: fjall poisons any
/// database opened in a panicking thread (`PoisonDart::drop` checks
/// `thread::panicking()` in fjall-3.1.10 `src/poison.rs`), which would restore
/// a handle that refuses every write. `compact()` catches the unwind, repairs
/// the slot once the thread is no longer panicking, and resumes the panic.
struct SwapGuard<'a> {
    slot: &'a mut Option<FjallInner>,
    path: &'a Path,
    armed: bool,
}

impl<'a> SwapGuard<'a> {
    /// Arm the guard for `slot` (which must already be empty) at `path`.
    fn new(slot: &'a mut Option<FjallInner>, path: &'a Path) -> Self {
        Self {
            slot,
            path,
            armed: true,
        }
    }

    /// Write the final handles back and disarm.
    fn commit(mut self, inner: FjallInner) {
        *self.slot = Some(inner);
        self.armed = false;
    }
}

impl Drop for SwapGuard<'_> {
    fn drop(&mut self) {
        // A panic is repaired by `compact()` after `catch_unwind` returns:
        // reopening here would hand back a database poisoned by fjall itself.
        if !self.armed || std::thread::panicking() {
            return;
        }
        match FjallInner::reopen(self.path) {
            Ok(recovered) => *self.slot = Some(recovered),
            // DoS accepted: the slot cannot be repaired, and aborting is
            // preferable to leaving the backend permanently unusable.
            Err(_) => std::process::abort(),
        }
    }
}

// ─── Compactable (FIND-343: physical erasure) ─────────────────────────────────

/// Physical erasure via **atomic keyspace rewrite**.
///
/// # Why this is necessary
///
/// Fjall's `0.jnl` journal is pre-allocated to 64 MiB and is only rotated /
/// purged when Fjall's own GC decides to (based on `max_journaling_size_in_bytes`,
/// default 512 MiB, AND all memtables flushed to SST). VantaDB has no way to
/// force-rotate the journal via Fjall's public API. After a `delete()` followed
/// by `flush()` + WAL rotation, the payload bytes still reside in `0.jnl`.
///
/// # Strategy
///
/// 1. Acquire exclusive write lock — no reads or writes proceed during compaction.
/// 2. Flush current state to durable storage (`SyncAll`).
/// 3. Collect all live (non-tombstoned) KV pairs from every partition.
/// 4. Open a brand-new `Database` at `.<db>.fjall_compaction_tmp_<pid>` (sibling
///    of the data dir, per database — FIND-826).
/// 5. Write all live KV pairs to the new `Database`, flush, then drop it.
/// 6. Drop the old `Database` handle (releases all file locks — critical on Windows).
/// 7. Two-phase surgical swap (preserving `StorageEngine`-owned entries):
///    move stale Fjall entries into `.<db>.fjall_compaction_bak_<pid>`, sync
///    directories on POSIX, move compacted entries from `tmp` into `self.path`,
///    and sync `self.path` on POSIX. Any error (prior to post-Phase-2 sync) or
///    panic rolls back from `backup` before reopening.
/// 8. Reopen `Database` at the original path **before** removing `backup`/`tmp`,
///    commit the handles, and clean up staging/backup directories (logging any
///    cleanup error without failing the committed swap).
///
/// # Windows constraints
///
/// On Windows, `std::fs::rename` fails with `os error 5` (Access Denied) if
/// **any** process has an open handle to a file inside the source or target
/// directory. Steps 5 and 6 ensure all Fjall file handles are closed before
/// the filesystem operations.
impl Compactable for FjallBackend {
    fn compact(&self) -> Result<bool> {
        // FIND-632 / ADR-0001: compaction rewrites the whole data directory —
        // it is a mutating operation and is rejected on a read_only open.
        self.ensure_writable("compact")?;
        // ── 1. Acquire exclusive write lock ──────────────────────────────────
        let mut guard = self.inner.write();

        // ── 2–3. Flush current state to SST segments, collect live KV pairs ──
        // The slot is only taken at step 6, so these steps borrow the live
        // handles through the write guard.
        let live_pairs = {
            let inner = match guard.as_ref() {
                Some(inner) => inner,
                None => unreachable!("live Fjall handles under the write lock"),
            };
            inner
                .db
                .persist(PersistMode::SyncAll)
                .map_err(|e| backend_err("compact: persist source db", e))?;
            inner.collect_live_pairs()?
        };
        tracing::info!(
            live_kv_pairs = live_pairs.len(),
            "compact(Fjall): collected live pairs; starting atomic keyspace rewrite"
        );

        // ── 4. Compute temporary and backup paths ─────────────────────────────
        // FIND-826 D1: sibling directories must be **per database**, not per
        // process. Keyed by pid alone, every database opened under the same
        // parent wrote into the *same* `.fjall_compaction_tmp_<pid>` and raced
        // each other.
        let tmp_path = self.sibling_compaction_dir("tmp")?;
        let backup_path = self.sibling_compaction_dir("bak")?;

        // Remove stale temp/backup dirs if present (e.g. previous failed compaction).
        if tmp_path.exists() {
            std::fs::remove_dir_all(&tmp_path)
                .map_err(|e| backend_err("compact: remove stale tmp", e))?;
        }
        if backup_path.exists() {
            tracing::warn!(
                path = %backup_path.display(),
                "compact(Fjall): removing leftover backup directory from a previous attempt of this PID"
            );
            std::fs::remove_dir_all(&backup_path)
                .map_err(|e| backend_err("compact: remove stale backup", e))?;
        }
        if let Some(parent) = self.path.parent() {
            let db_name = self
                .path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            warn_other_pid_backups(parent, &db_name, &backup_path);
        }

        // ── 5. Write live data to new Database and flush it ───────────────────
        // All handles to tmp_path are dropped at the end of this block.
        {
            let tmp_db = Database::builder(&tmp_path)
                .open()
                .map_err(|e| backend_err("compact: open tmp db", e))?;

            let tmp_inner = FjallInner::open_keyspaces(tmp_db)?;

            for (partition, key, value) in &live_pairs {
                tmp_inner
                    .keyspace(*partition)
                    .insert(key, value)
                    .map_err(|e| backend_err("compact: insert to tmp", e))?;
            }

            tmp_inner
                .db
                .persist(PersistMode::SyncAll)
                .map_err(|e| backend_err("compact: flush tmp db", e))?;

            // tmp_inner (db + all keyspace handles) dropped here →
            // ALL file locks on tmp_path are released.
        }

        tracing::info!("compact(Fjall): temp database written and closed");

        // ── 6–8. Atomic swap under the write lock (Windows-safe) ─────────────
        //
        // Windows constraint: rename(src, dst) returns os error 5 (Access
        // Denied) if any process has open handles inside src OR dst.
        //
        // We need to:
        //   (a) close all handles on self.path  (old FjallInner)
        //   (b) close all handles on tmp_path   (done: step 5 closed them)
        //   (c) rename tmp_path → self.path
        //   (d) open new handles at self.path   (final FjallInner)
        //
        // (a) is done by taking the slot and dropping the handles; (d) writes
        // the reopened handles back. The write lock is held throughout, so no
        // reader observes the empty slot, and the slot is `Option` (never
        // uninitialized memory): an unwinding panic cannot leave a value to be
        // dropped twice.
        let mut progress = SwapProgress::default();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.swap_and_reopen(&mut guard, &tmp_path, &backup_path, &mut progress)
        }));

        match outcome {
            Ok(result) => result?,
            Err(payload) => {
                // The thread is no longer panicking here, so rollback and
                // reopen are safe (unlike running reopen inside the unwind,
                // which triggers fjall's poison guard).
                if !progress.committed && !progress.phase2_unsynced {
                    rollback_and_cleanup(&self.path, &tmp_path, &backup_path, &progress);
                }
                if guard.is_none() {
                    match FjallInner::reopen(&self.path) {
                        Ok(recovered) => *guard = Some(recovered),
                        Err(_) => std::process::abort(),
                    }
                }
                std::panic::resume_unwind(payload);
            }
        }

        tracing::info!(
            live_kv_pairs = live_pairs.len(),
            "compact(Fjall): atomic keyspace rewrite complete — journal purged"
        );

        Ok(true)
    }
}

// ─── Unit tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use crate::backend::BackendWriteOp;
    use crate::config::Config;
    use std::path::Path;
    use tempfile::tempdir;

    fn open_fjall() -> (FjallBackend, tempfile::TempDir) {
        let dir = tempdir().unwrap();
        let config = Config::default();
        let backend = FjallBackend::open(dir.path().to_str().unwrap(), &config).unwrap();
        (backend, dir)
    }

    #[test]
    fn test_fjall_open() {
        let (_b, _dir) = open_fjall();
    }

    #[test]
    fn test_fjall_put_get_default() {
        let (b, _dir) = open_fjall();
        b.put(BackendPartition::Default, b"k1", b"v1").unwrap();
        let val = b
            .get(BackendPartition::Default, b"k1")
            .unwrap()
            .expect("k1");
        assert_eq!(val, b"v1");
    }

    #[test]
    fn test_fjall_get_missing() {
        let (b, _dir) = open_fjall();
        assert!(b
            .get(BackendPartition::Default, b"missing")
            .unwrap()
            .is_none());
    }

    #[test]
    fn test_fjall_put_get_multi_partition() {
        let (b, _dir) = open_fjall();
        b.put(BackendPartition::Default, b"d", b"default").unwrap();
        b.put(BackendPartition::Tombstones, b"t", b"tomb").unwrap();
        b.put(BackendPartition::TextIndex, b"x", b"text").unwrap();
        assert_eq!(
            b.get(BackendPartition::Default, b"d").unwrap().unwrap(),
            b"default"
        );
        assert_eq!(
            b.get(BackendPartition::Tombstones, b"t").unwrap().unwrap(),
            b"tomb"
        );
        assert_eq!(
            b.get(BackendPartition::TextIndex, b"x").unwrap().unwrap(),
            b"text"
        );
    }

    #[test]
    fn test_fjall_delete() {
        let (b, _dir) = open_fjall();
        b.put(BackendPartition::Default, b"k", b"v").unwrap();
        b.delete(BackendPartition::Default, b"k").unwrap();
        assert!(b.get(BackendPartition::Default, b"k").unwrap().is_none());
    }

    #[test]
    fn test_fjall_delete_missing() {
        let (b, _dir) = open_fjall();
        // Deleting a missing key should not error
        b.delete(BackendPartition::Default, b"missing").unwrap();
    }

    #[test]
    fn test_fjall_write_batch() {
        let (b, _dir) = open_fjall();
        b.put(BackendPartition::Default, b"del", b"val").unwrap();

        let ops = vec![
            BackendWriteOp::Put {
                partition: BackendPartition::Default,
                key: b"a".to_vec(),
                value: b"1".to_vec(),
            },
            BackendWriteOp::Put {
                partition: BackendPartition::NamespaceIndex,
                key: b"b".to_vec(),
                value: b"2".to_vec(),
            },
            BackendWriteOp::Delete {
                partition: BackendPartition::Default,
                key: b"del".to_vec(),
            },
        ];
        b.write_batch(ops).unwrap();

        assert_eq!(
            b.get(BackendPartition::Default, b"a").unwrap().unwrap(),
            b"1"
        );
        assert_eq!(
            b.get(BackendPartition::NamespaceIndex, b"b")
                .unwrap()
                .unwrap(),
            b"2"
        );
        assert!(b.get(BackendPartition::Default, b"del").unwrap().is_none());
    }

    /// FIND-1056: materializing outside the lock means `compact()` can run
    /// while a scan snapshot is alive. Pin that this is safe on this platform:
    /// the swap's remove/rename succeeds while the iterator still holds
    /// segment handles (std files are opened with FILE_SHARE_DELETE on
    /// Windows), the surviving iterator keeps serving its snapshot, and the
    /// backend stays usable on the reopened handles.
    #[test]
    fn test_fjall_compact_runs_while_scan_snapshot_alive() {
        let (b, _dir) = open_fjall();
        let expected: Vec<String> = (0..100).map(|i| format!("k{i:03}")).collect();
        for key in &expected {
            b.put(BackendPartition::Default, key.as_bytes(), b"v")
                .unwrap();
        }

        let mut iter = b.snapshot_iter(BackendPartition::Default, None);
        let first = iter
            .next()
            .expect("one item")
            .into_inner()
            .expect("readable");
        assert_eq!(first.0.as_ref(), expected[0].as_bytes());

        // The backend write lock is free while the snapshot iterator is alive.
        assert!(
            b.inner.try_write().is_some(),
            "the backend RwLock must be released while a snapshot is alive"
        );
        // And compact completes despite the live iterator holding handles.
        assert!(
            b.as_compactable()
                .unwrap()
                .compact()
                .expect("compact must succeed"),
            "compact() must report a completed rewrite"
        );

        // The pre-swap iterator keeps serving its snapshot, every key included.
        let rest: Vec<Vec<u8>> = iter
            .map(|item| item.into_inner().expect("readable").0.to_vec())
            .collect();
        assert_eq!(rest.len(), expected.len() - 1);

        // And the backend is usable on the reopened handles.
        assert_eq!(
            b.get(BackendPartition::Default, expected[0].as_bytes())
                .unwrap()
                .as_deref(),
            Some(b"v" as &[u8])
        );
    }

    /// FIND-1056: a scan must not hold the backend `RwLock` while it copies
    /// rows out of fjall. The failpoint probe runs at the exact point between
    /// snapshot creation and materialization and tries to take the write lock:
    /// it succeeds only if the read guard is already gone. Deterministic — no
    /// timing, no large dataset.
    #[cfg(feature = "failpoints")]
    #[test]
    fn test_fjall_scan_releases_lock_before_materializing() {
        let (b, _dir) = open_fjall();
        b.put(BackendPartition::Default, b"k1", b"v1").unwrap();
        b.put(BackendPartition::Default, b"k2", b"v2").unwrap();

        fail::cfg("fjall_scan_after_iter", "return").expect("arm fjall_scan_after_iter");
        let scanned = b.scan(BackendPartition::Default);
        let paged = b.scan_page(BackendPartition::Default, None, 2);
        let paged_after = b.scan_page(BackendPartition::Default, Some(b"k1"), 2);
        let prefixed: Result<Vec<(Vec<u8>, Vec<u8>)>> = b
            .scan_prefix_iter(BackendPartition::Default, b"k")
            .and_then(|iter| iter.collect());
        fail::cfg("fjall_scan_after_iter", "off").expect("disarm fjall_scan_after_iter");

        assert_eq!(scanned.expect("scan must succeed").len(), 2);
        assert_eq!(paged.expect("scan_page must succeed").len(), 2);
        assert_eq!(
            paged_after
                .expect("scan_page with cursor must succeed")
                .len(),
            1
        );
        assert_eq!(prefixed.expect("prefix scan must succeed").len(), 2);
    }

    #[test]
    fn test_fjall_scan_page_cursor_progression() {
        let (b, _dir) = open_fjall();
        for i in 0..7u8 {
            let k = format!("k{i:02}");
            let v = format!("v{i:02}");
            b.put(BackendPartition::Default, k.as_bytes(), v.as_bytes())
                .unwrap();
        }
        assert!(b
            .scan_page(BackendPartition::Default, None, 0)
            .unwrap()
            .is_empty());

        let mut page_sizes = Vec::new();
        let mut collected = Vec::new();
        let mut cursor: Option<Vec<u8>> = None;
        loop {
            let page = b
                .scan_page(BackendPartition::Default, cursor.as_deref(), 3)
                .unwrap();
            assert!(
                page.len() <= 3,
                "page exceeded limit: got {} entries",
                page.len()
            );
            page_sizes.push(page.len());
            if page.is_empty() {
                break;
            }
            if let Some(prev) = cursor.as_deref() {
                assert!(
                    page[0].0.as_slice() > prev,
                    "after_key must be strictly excluded"
                );
            }
            cursor = page.last().map(|(k, _)| k.clone());
            collected.extend(page);
        }

        assert_eq!(page_sizes, vec![3, 3, 1, 0]);
        let expected: Vec<(Vec<u8>, Vec<u8>)> = (0..7u8)
            .map(|i| {
                (
                    format!("k{i:02}").into_bytes(),
                    format!("v{i:02}").into_bytes(),
                )
            })
            .collect();
        assert_eq!(collected, expected);
    }

    #[test]
    fn test_fjall_scan_page_tolerates_delete_and_compact_between_pages() {
        let (b, _dir) = open_fjall();
        for i in 0..6u8 {
            let k = format!("k{i:02}");
            b.put(BackendPartition::Default, k.as_bytes(), k.as_bytes())
                .unwrap();
        }

        let page1 = b.scan_page(BackendPartition::Default, None, 2).unwrap();
        let cursor1 = page1.last().unwrap().0.clone();
        assert_eq!(
            page1.iter().map(|(k, _)| k.as_slice()).collect::<Vec<_>>(),
            vec![b"k00".as_slice(), b"k01".as_slice()]
        );

        // Delete prior key, exact cursor key, and a future key between pages.
        b.delete(BackendPartition::Default, b"k00").unwrap();
        b.delete(BackendPartition::Default, b"k01").unwrap();
        b.delete(BackendPartition::Default, b"k03").unwrap();

        let page2 = b
            .scan_page(BackendPartition::Default, Some(&cursor1), 2)
            .unwrap();
        let cursor2 = page2.last().unwrap().0.clone();
        assert_eq!(
            page2.iter().map(|(k, _)| k.as_slice()).collect::<Vec<_>>(),
            vec![b"k02".as_slice(), b"k04".as_slice()]
        );

        // Compact swaps the underlying keyspaces; next page must open a fresh snapshot.
        b.flush().unwrap();
        assert!(b.as_compactable().unwrap().compact().unwrap());

        let page3 = b
            .scan_page(BackendPartition::Default, Some(&cursor2), 2)
            .unwrap();
        assert_eq!(
            page3.iter().map(|(k, _)| k.as_slice()).collect::<Vec<_>>(),
            vec![b"k05".as_slice()]
        );

        let page4 = b
            .scan_page(BackendPartition::Default, Some(&page3[0].0), 2)
            .unwrap();
        assert!(page4.is_empty());
    }

    #[test]
    fn test_fjall_scan() {
        let (b, _dir) = open_fjall();
        b.put(BackendPartition::Default, b"k1", b"v1").unwrap();
        b.put(BackendPartition::Default, b"k2", b"v2").unwrap();
        let entries = b.scan(BackendPartition::Default).unwrap();
        assert_eq!(entries.len(), 2);
    }

    #[test]
    fn test_fjall_scan_empty_partition() {
        let (b, _dir) = open_fjall();
        assert!(b
            .scan(BackendPartition::CompressedArchive)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn test_fjall_scan_prefix() {
        let (b, _dir) = open_fjall();
        b.put(BackendPartition::PayloadIndex, b"abc", b"1").unwrap();
        b.put(BackendPartition::PayloadIndex, b"abd", b"2").unwrap();
        b.put(BackendPartition::PayloadIndex, b"zzz", b"3").unwrap();
        let entries = b
            .scan_prefix(BackendPartition::PayloadIndex, b"ab")
            .unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].0, b"abc");
        assert_eq!(entries[1].0, b"abd");
    }

    #[test]
    fn test_fjall_scan_prefix_no_match() {
        let (b, _dir) = open_fjall();
        b.put(BackendPartition::Default, b"abc", b"1").unwrap();
        assert!(b
            .scan_prefix(BackendPartition::Default, b"zz")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn test_fjall_flush() {
        let (b, _dir) = open_fjall();
        b.put(BackendPartition::Default, b"k", b"v").unwrap();
        b.flush().unwrap();
        // After flush the value should still be there
        assert_eq!(
            b.get(BackendPartition::Default, b"k").unwrap().unwrap(),
            b"v"
        );
    }

    #[test]
    fn test_fjall_snapshot_role_absent() {
        let (b, _dir) = open_fjall();
        // Fjall does NOT implement Snapshotable (no native snapshot API):
        // non-support is declared in the type, not discovered at runtime.
        assert!(b.as_snapshotable().is_none());
        assert!(!b.capabilities().supports_checkpoint);
    }

    #[test]
    fn test_fjall_compact_role_present() {
        let (b, _dir) = open_fjall();
        // FIND-343: FjallBackend now implements Compactable via keyspace rewrite.
        assert!(b.as_compactable().is_some());
        assert!(b.capabilities().supports_manual_compaction);
    }

    #[test]
    fn test_fjall_capabilities() {
        let (b, _dir) = open_fjall();
        let caps = b.capabilities();
        assert!(!caps.supports_checkpoint);
        assert!(caps.supports_manual_compaction);
        assert_eq!(caps.kind, crate::backend::BackendKind::Fjall);
    }

    /// FIND-343: verify that compact() physically purges deleted data from
    /// the Fjall journal. After put → delete → compact, the marker bytes
    /// must not appear in any file under the data directory.
    #[test]
    fn test_fjall_compact_purges_deleted_bytes() {
        const MARKER: &[u8] = b"FIND343-COMPACT-PURGE-MARKER-deadbeef";

        let dir = tempdir().unwrap();
        let config = Config::default();
        let path = dir.path().to_str().unwrap();
        let backend = FjallBackend::open(path, &config).unwrap();

        // Write a value containing the marker, then delete it.
        backend
            .put(BackendPartition::Default, b"probe_key", MARKER)
            .unwrap();
        backend
            .delete(BackendPartition::Default, b"probe_key")
            .unwrap();
        backend.flush().unwrap();

        // Compact: atomic keyspace rewrite should eliminate the marker from disk.
        let ran = backend
            .as_compactable()
            .unwrap()
            .compact()
            .expect("compact must succeed");
        assert!(ran, "compact() must return true");

        // Verify the marker is absent from every byte of every file.
        fn scan_for_marker(root: &Path, needle: &[u8]) -> Vec<String> {
            let mut hits = Vec::new();
            let Ok(entries) = std::fs::read_dir(root) else {
                return hits;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    hits.extend(scan_for_marker(&p, needle));
                } else if let Ok(bytes) = std::fs::read(&p) {
                    if bytes.windows(needle.len()).any(|w| w == needle) {
                        hits.push(p.to_string_lossy().into_owned());
                    }
                }
            }
            hits
        }

        let hits = scan_for_marker(dir.path(), MARKER);
        assert!(
            hits.is_empty(),
            "compact() failed to purge marker from disk: {hits:?}"
        );

        // Live data written after the delete must survive compaction.
        backend
            .put(BackendPartition::Default, b"survivor", b"live_value")
            .unwrap();
        let compactable = backend.as_compactable().unwrap();
        compactable.compact().expect("second compact must succeed");
        let val = backend.get(BackendPartition::Default, b"survivor").unwrap();
        assert_eq!(val.as_deref(), Some(b"live_value" as &[u8]));
    }

    /// FIND-1054: a panic in the middle of the `compact()` swap must leave the
    /// backend usable. Before the fix the slot was left uninitialized behind a
    /// `parking_lot` lock that does not poison: the next read or the backend's
    /// drop was a double free (UB). The failpoint fires exactly between "old
    /// handles moved out and dropped" and "new handles written back".
    #[cfg(feature = "failpoints")]
    #[test]
    fn test_fjall_compact_panic_restores_slot() {
        let dir = tempdir().unwrap();
        let config = Config::default();
        let backend = FjallBackend::open(dir.path().to_str().unwrap(), &config).unwrap();
        backend
            .put(BackendPartition::Default, b"before", b"1")
            .unwrap();

        fail::cfg("fjall_compact_after_read", "1*panic").expect("arm fjall_compact_after_read");
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            backend.as_compactable().unwrap().compact()
        }));
        fail::cfg("fjall_compact_after_read", "off").expect("disarm fjall_compact_after_read");
        assert!(
            panicked.is_err(),
            "the failpoint panic must unwind out of compact()"
        );

        // The slot must be valid again: read, write, flush and a full second
        // compact go through the same lock, and the final drop must not
        // double-free.
        assert_eq!(
            backend
                .get(BackendPartition::Default, b"before")
                .unwrap()
                .as_deref(),
            Some(b"1" as &[u8])
        );
        backend
            .put(BackendPartition::Default, b"after", b"2")
            .unwrap();
        backend.flush().unwrap();
        assert!(
            backend
                .as_compactable()
                .unwrap()
                .compact()
                .expect("second compact must succeed"),
            "compact() must return true"
        );
        assert_eq!(
            backend
                .get(BackendPartition::Default, b"after")
                .unwrap()
                .as_deref(),
            Some(b"2" as &[u8])
        );
    }

    /// FIND-1150: backend and filesystem errors must preserve their `.source()`
    /// chain via `Error::Backend(ChainedError::with_source(...))` while keeping
    /// the canonical `VANTADB_IO_ERROR` wire code.
    ///
    /// Note: `Error::Backend(ChainedError)` in `src/error.rs` does not carry
    /// `#[source]` (outside FIND-1150's exclusive zone), so tests inspect the
    /// wrapped `ChainedError::source()` directly.
    #[test]
    fn test_fjall_error_preserves_source_chain() {
        use std::error::Error as StdError;

        let dir = tempdir().unwrap();
        let missing = dir.path().join("does-not-exist");

        let read_err = read_dir_names(&missing, "compact: read tmp dir")
            .expect_err("reading missing dir must fail");
        assert_eq!(read_err.code(), "VANTADB_IO_ERROR");
        let Error::Backend(ref chained) = read_err else {
            panic!("expected Error::Backend, got: {read_err}");
        };
        assert!(
            chained.source().is_some(),
            "ChainedError must retain the underlying io::Error source"
        );

        let mapped = FjallBackend::map_open_error(
            fjall::Error::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "corrupt manifest",
            )),
            "db_path",
            false,
        );
        assert_eq!(mapped.code(), "VANTADB_IO_ERROR");
        let Error::Backend(ref chained) = mapped else {
            panic!("expected Error::Backend, got: {mapped}");
        };
        assert!(
            chained
                .source()
                .is_some_and(|inner| inner.to_string().contains("corrupt manifest")),
            "map_open_error must preserve the fjall::Error source chain"
        );
    }

    /// FIND-1150: a failure midway through `swap_and_reopen` (after old entries
    /// are moved to backup and at least one compacted entry is installed) must
    /// roll back cleanly, preserve live data and engine-owned sibling entries,
    /// surface `Error::Backend` with `.source()`, and allow subsequent writes
    /// and compaction to succeed.
    #[cfg(feature = "failpoints")]
    #[test]
    fn test_fjall_compact_mid_swap_rollback_preserves_data() {
        use std::error::Error as StdError;

        let dir = tempdir().unwrap();
        // Keep the DB inside a child dir so sibling tmp/backup dirs stay inside
        // `TempDir` and are cleaned up automatically by RAII.
        let db_path = dir.path().join("db");
        std::fs::create_dir(&db_path).unwrap();
        let sentinel_path = db_path.join(".vanta.lock");
        std::fs::write(&sentinel_path, b"engine-owned").unwrap();

        let config = Config::default();
        let backend = FjallBackend::open(db_path.to_str().unwrap(), &config).unwrap();
        let tmp_path = backend.sibling_compaction_dir("tmp").unwrap();
        let backup_path = backend.sibling_compaction_dir("bak").unwrap();
        backend
            .put(BackendPartition::Default, b"before_1", b"alpha")
            .unwrap();
        backend
            .put(BackendPartition::Default, b"before_2", b"beta")
            .unwrap();
        backend.flush().unwrap();

        fail::cfg("fjall_compact_mid_swap", "1*return").expect("arm fjall_compact_mid_swap");
        let res = backend.as_compactable().unwrap().compact();
        fail::cfg("fjall_compact_mid_swap", "off").expect("disarm fjall_compact_mid_swap");

        let err = res.expect_err("mid-swap failpoint must return an error");
        let Error::Backend(ref chained) = err else {
            panic!("expected Error::Backend, got: {err}");
        };
        assert!(
            chained.source().is_some(),
            "mid-swap ChainedError must retain its underlying source"
        );
        assert!(
            !backup_path.exists(),
            "backup directory must be cleaned up immediately after rollback: {}",
            backup_path.display()
        );
        assert!(
            !tmp_path.exists(),
            "tmp directory must be cleaned up immediately after rollback: {}",
            tmp_path.display()
        );

        // Engine-owned files and all live data must survive intact.
        assert_eq!(std::fs::read(&sentinel_path).unwrap(), b"engine-owned");
        assert_eq!(
            backend
                .get(BackendPartition::Default, b"before_1")
                .unwrap()
                .as_deref(),
            Some(b"alpha" as &[u8])
        );
        assert_eq!(
            backend
                .get(BackendPartition::Default, b"before_2")
                .unwrap()
                .as_deref(),
            Some(b"beta" as &[u8])
        );

        // Subsequent mutations and compaction must succeed cleanly.
        backend
            .put(BackendPartition::Default, b"after", b"gamma")
            .unwrap();
        backend.flush().unwrap();
        assert!(backend
            .as_compactable()
            .unwrap()
            .compact()
            .expect("second compact must succeed"));
        assert_eq!(
            backend
                .get(BackendPartition::Default, b"after")
                .unwrap()
                .as_deref(),
            Some(b"gamma" as &[u8])
        );

        assert!(
            !backup_path.exists(),
            "backup directory must be cleaned up after commit: {}",
            backup_path.display()
        );
        assert!(
            !tmp_path.exists(),
            "tmp directory must be cleaned up after commit: {}",
            tmp_path.display()
        );
    }

    /// FIND-1150: a panic midway through `swap_and_reopen` (after Phase 1 and
    /// after installing at least one compacted entry in Phase 2) must roll back
    /// before `FjallInner::reopen` runs in `catch_unwind`, leaving live data
    /// and engine-owned files intact with no leftover tmp/backup directories.
    #[cfg(feature = "failpoints")]
    #[test]
    fn test_fjall_compact_mid_swap_panic_rolls_back_before_reopen() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("db");
        std::fs::create_dir(&db_path).unwrap();
        let sentinel_path = db_path.join(".vanta.lock");
        std::fs::write(&sentinel_path, b"engine-owned").unwrap();

        let config = Config::default();
        let backend = FjallBackend::open(db_path.to_str().unwrap(), &config).unwrap();
        let tmp_path = backend.sibling_compaction_dir("tmp").unwrap();
        let backup_path = backend.sibling_compaction_dir("bak").unwrap();
        backend
            .put(BackendPartition::Default, b"k1", b"v1")
            .unwrap();
        backend
            .put(BackendPartition::Default, b"k2", b"v2")
            .unwrap();
        backend.flush().unwrap();

        fail::cfg("fjall_compact_mid_swap", "1*panic").expect("arm fjall_compact_mid_swap");
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            backend.as_compactable().unwrap().compact()
        }));
        fail::cfg("fjall_compact_mid_swap", "off").expect("disarm fjall_compact_mid_swap");

        assert!(
            panicked.is_err(),
            "the mid-swap failpoint panic must unwind out of compact()"
        );
        assert!(
            !backup_path.exists(),
            "backup directory must be cleaned up after panic rollback: {}",
            backup_path.display()
        );
        assert!(
            !tmp_path.exists(),
            "tmp directory must be cleaned up after panic rollback: {}",
            tmp_path.display()
        );
        assert_eq!(std::fs::read(&sentinel_path).unwrap(), b"engine-owned");
        assert_eq!(
            backend
                .get(BackendPartition::Default, b"k1")
                .unwrap()
                .as_deref(),
            Some(b"v1" as &[u8])
        );
        assert_eq!(
            backend
                .get(BackendPartition::Default, b"k2")
                .unwrap()
                .as_deref(),
            Some(b"v2" as &[u8])
        );
    }

    /// Simulates a hard crash / power loss mid-Phase-2 of `compact()`:
    /// Fjall entries are parked in `.db.fjall_compaction_bak_99999`, a partial
    /// colliding entry sits in `db/`, and `.db.fjall_compaction_tmp_99999`
    /// remains alongside it. Reopening writable must restore all backup
    /// entries, preserve `StorageEngine`-owned files (`data/`, `.vanta.lock`),
    /// and clean up both orphaned sibling directories.
    #[test]
    fn test_fjall_open_recovers_orphaned_compaction_backup_after_power_loss() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("db");
        let config = Config::default();

        {
            let backend = FjallBackend::open(db_path.to_str().unwrap(), &config).unwrap();
            backend
                .put(BackendPartition::Default, b"k1", b"v1")
                .unwrap();
            backend
                .put(BackendPartition::Default, b"k2", b"v2")
                .unwrap();
            backend.flush().unwrap();
        }

        // Engine-owned entries that must never be touched by recovery.
        let lock_path = db_path.join(".vanta.lock");
        std::fs::write(&lock_path, b"engine-lock").unwrap();
        let data_dir = db_path.join("data");
        std::fs::create_dir(&data_dir).unwrap();
        let meta_path = data_dir.join("meta.bin");
        std::fs::write(&meta_path, b"engine-meta").unwrap();

        let backup_path = dir.path().join(".db.fjall_compaction_bak_99999");
        let tmp_path = dir.path().join(".db.fjall_compaction_tmp_99999");
        std::fs::create_dir(&backup_path).unwrap();
        write_swap_state(&backup_path, SWAP_STATE_IN_PROGRESS).unwrap();
        std::fs::write(
            backup_path.join(format!("{SWAP_STATE_FILE}.123.tmp")),
            b"stray-marker-tmp",
        )
        .unwrap();
        std::fs::create_dir(&tmp_path).unwrap();
        std::fs::write(tmp_path.join("partial.tmp"), b"incomplete").unwrap();

        // Move every Fjall entry out of `db/` into the orphaned backup dir.
        let mut moved = Vec::new();
        for entry in std::fs::read_dir(&db_path).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name();
            if name == ".vanta.lock" || name == "data" {
                continue;
            }
            std::fs::rename(entry.path(), backup_path.join(&name)).unwrap();
            moved.push(name);
        }
        assert!(
            !moved.is_empty(),
            "expected at least one Fjall entry to move into backup"
        );

        // Place a partial/corrupt entry in `db/` colliding with the first moved entry.
        let first = &moved[0];
        let partial_path = db_path.join(first);
        if backup_path.join(first).is_dir() {
            std::fs::create_dir(&partial_path).unwrap();
            std::fs::write(partial_path.join("corrupt"), b"garbage").unwrap();
        } else {
            std::fs::write(&partial_path, b"corrupt-partial").unwrap();
        }

        let reopened = FjallBackend::open(db_path.to_str().unwrap(), &config)
            .expect("writable open must recover orphaned compaction backup");

        assert_eq!(
            reopened
                .get(BackendPartition::Default, b"k1")
                .unwrap()
                .as_deref(),
            Some(b"v1" as &[u8])
        );
        assert_eq!(
            reopened
                .get(BackendPartition::Default, b"k2")
                .unwrap()
                .as_deref(),
            Some(b"v2" as &[u8])
        );
        assert_eq!(std::fs::read(&lock_path).unwrap(), b"engine-lock");
        assert_eq!(std::fs::read(&meta_path).unwrap(), b"engine-meta");
        assert!(
            !db_path.join(SWAP_STATE_FILE).exists(),
            "swap state marker must never be restored into db_path"
        );
        assert!(
            !db_path.join(format!("{SWAP_STATE_FILE}.123.tmp")).exists(),
            "swap state temp artifact must never be restored into db_path"
        );
        assert!(
            !backup_path.exists(),
            "orphaned backup directory must be removed after recovery"
        );
        assert!(
            !tmp_path.exists(),
            "orphaned tmp directory must be removed after recovery"
        );
    }

    /// Preserves post-compaction writes and physical deletions (FIND-343) when
    /// a stale backup marked `"committed"` remains on disk after cleanup failed.
    #[test]
    fn test_fjall_open_discards_committed_backup_without_overwriting_live_data() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("db");
        let config = Config::default();

        {
            let backend = FjallBackend::open(db_path.to_str().unwrap(), &config).unwrap();
            backend
                .put(BackendPartition::Default, b"k1", b"v1_old")
                .unwrap();
            backend
                .put(BackendPartition::Default, b"erased", b"secret")
                .unwrap();
            backend.flush().unwrap();

            // Simulate committed compaction + post-compaction mutation + deletion.
            backend
                .delete(BackendPartition::Default, b"erased")
                .unwrap();
            backend
                .put(BackendPartition::Default, b"k1", b"v2_new")
                .unwrap();
            backend
                .put(BackendPartition::Default, b"k_post", b"after_compact")
                .unwrap();
            backend.flush().unwrap();
        }

        let backup_path = dir.path().join(".db.fjall_compaction_bak_99997");
        let tmp_path = dir.path().join(".db.fjall_compaction_tmp_99997");
        std::fs::create_dir(&backup_path).unwrap();
        write_swap_state(&backup_path, SWAP_STATE_COMMITTED).unwrap();
        std::fs::write(backup_path.join("stale.jnl"), b"pre-compaction-secret").unwrap();
        std::fs::create_dir(&tmp_path).unwrap();
        std::fs::write(tmp_path.join("old.tmp"), b"stale-tmp").unwrap();

        let reopened = FjallBackend::open(db_path.to_str().unwrap(), &config)
            .expect("open must discard committed backup without rolling back live db");

        assert_eq!(
            reopened
                .get(BackendPartition::Default, b"k1")
                .unwrap()
                .as_deref(),
            Some(b"v2_new" as &[u8])
        );
        assert_eq!(
            reopened
                .get(BackendPartition::Default, b"k_post")
                .unwrap()
                .as_deref(),
            Some(b"after_compact" as &[u8])
        );
        assert!(
            reopened
                .get(BackendPartition::Default, b"erased")
                .unwrap()
                .is_none(),
            "deleted key must stay deleted (no FIND-343 resurrection)"
        );
        assert!(
            !backup_path.exists(),
            "committed backup directory must be discarded"
        );
        assert!(
            !tmp_path.exists(),
            "tmp sibling directory for committed backup must be cleaned up"
        );
    }

    /// Multiple orphaned compaction backups cannot be ordered safely by PID
    /// string, so writable open must fail closed without touching any backup.
    #[test]
    fn test_fjall_open_fails_closed_on_multiple_backups() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("db");
        let config = Config::default();

        {
            let backend = FjallBackend::open(db_path.to_str().unwrap(), &config).unwrap();
            backend
                .put(BackendPartition::Default, b"k1", b"v1")
                .unwrap();
            backend.flush().unwrap();
        }

        let bak1 = dir.path().join(".db.fjall_compaction_bak_10001");
        let bak2 = dir.path().join(".db.fjall_compaction_bak_10002");
        std::fs::create_dir(&bak1).unwrap();
        std::fs::create_dir(&bak2).unwrap();
        write_swap_state(&bak1, SWAP_STATE_IN_PROGRESS).unwrap();
        write_swap_state(&bak2, SWAP_STATE_IN_PROGRESS).unwrap();

        let err = match FjallBackend::open(db_path.to_str().unwrap(), &config) {
            Ok(_) => panic!("open must fail closed when multiple orphaned backups exist"),
            Err(err) => err,
        };
        assert!(
            err.to_string()
                .contains("multiple orphaned compaction backups"),
            "unexpected error message: {err}"
        );
        assert!(bak1.exists(), "bak1 must remain untouched on fail-closed");
        assert!(bak2.exists(), "bak2 must remain untouched on fail-closed");
    }

    /// Missing, `"phase2_unsynced"`, or unrecognized swap state markers cannot
    /// prove no post-compaction writes occurred, so writable open must fail
    /// closed without deleting the backup or modifying `db_path`.
    #[test]
    fn test_fjall_open_fails_closed_on_unknown_swap_state() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("db");
        let config = Config::default();

        {
            let backend = FjallBackend::open(db_path.to_str().unwrap(), &config).unwrap();
            backend
                .put(BackendPartition::Default, b"k1", b"v1")
                .unwrap();
            backend.flush().unwrap();
        }

        let backup_path = dir.path().join(".db.fjall_compaction_bak_99996");
        std::fs::create_dir(&backup_path).unwrap();
        let sentinel = backup_path.join("stale.jnl");
        std::fs::write(&sentinel, b"keep-me").unwrap();

        // Case 1: missing `.vanta_swap_state` marker.
        assert!(
            FjallBackend::open(db_path.to_str().unwrap(), &config).is_err(),
            "missing swap state marker must fail closed"
        );
        assert!(backup_path.exists());
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"keep-me");

        // Case 2: `phase2_unsynced`.
        write_swap_state(&backup_path, SWAP_STATE_PHASE2_UNSYNCED).unwrap();
        assert!(
            FjallBackend::open(db_path.to_str().unwrap(), &config).is_err(),
            "phase2_unsynced swap state must fail closed"
        );
        assert!(backup_path.exists());
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"keep-me");

        // Case 3: unrecognized state value.
        write_swap_state(&backup_path, "unknown_future_state").unwrap();
        assert!(
            FjallBackend::open(db_path.to_str().unwrap(), &config).is_err(),
            "unknown swap state must fail closed"
        );
        assert!(backup_path.exists());
        assert_eq!(std::fs::read(&sentinel).unwrap(), b"keep-me");
    }

    /// Preserves the FIND-632 logical read-only barrier: opening with
    /// `config.read_only = true` must leave orphaned compaction backup
    /// directories completely untouched.
    #[test]
    fn test_fjall_open_read_only_does_not_mutate_orphaned_backup() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("db");

        {
            let backend =
                FjallBackend::open(db_path.to_str().unwrap(), &Config::default()).unwrap();
            backend
                .put(BackendPartition::Default, b"k1", b"v1")
                .unwrap();
            backend.flush().unwrap();
        }

        let backup_path = dir.path().join(".db.fjall_compaction_bak_99998");
        std::fs::create_dir(&backup_path).unwrap();
        let sentinel = backup_path.join("stale.jnl");
        std::fs::write(&sentinel, b"backup-sentinel").unwrap();

        let ro_config = Config {
            read_only: true,
            ..Config::default()
        };
        let reopened = FjallBackend::open(db_path.to_str().unwrap(), &ro_config)
            .expect("read_only open must succeed without mutating orphaned backup");

        assert_eq!(
            reopened
                .get(BackendPartition::Default, b"k1")
                .unwrap()
                .as_deref(),
            Some(b"v1" as &[u8])
        );
        assert!(
            backup_path.exists(),
            "read_only open must not remove orphaned backup directory"
        );
        assert_eq!(
            std::fs::read(&sentinel).unwrap(),
            b"backup-sentinel",
            "read_only open must not modify orphaned backup contents"
        );
    }
}
