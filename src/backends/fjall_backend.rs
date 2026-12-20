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

use std::path::{Path, PathBuf};

use crate::backend::{BackendPartition, BackendWriteOp, Compactable, Scannable, StorageBackend};
use crate::config::Config;
use crate::error::{Error, Result};
use fjall::{Database, Keyspace, KeyspaceCreateOptions, PersistMode};
use parking_lot::{MappedRwLockReadGuard, RwLock, RwLockReadGuard};
use tracing::info;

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
                    .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?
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
    fn reopen(path: &Path) -> std::result::Result<Self, fjall::Error> {
        let db = Database::builder(path).open()?;
        Self::open_keyspaces(db).map_err(|e| fjall::Error::Io(std::io::Error::other(e.to_string())))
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
                    .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;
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
    pub(crate) fn open(path: &str, config: &Config) -> Result<Self> {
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
            other => Error::Io(std::io::Error::other(other.to_string())),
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

    /// Steps 6–8 of `compact()`: move the live handles out, drop them, swap
    /// the Fjall-owned files on disk, reopen and write the handles back.
    ///
    /// Runs under the exclusive write lock (`slot` is borrowed from it). On
    /// `Err` the [`SwapGuard`] has already restored the slot; on unwind
    /// `compact()` repairs it after catching the panic.
    fn swap_and_reopen(&self, slot: &mut Option<FjallInner>, tmp_path: &Path) -> Result<()> {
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
        let tmp_entries: Vec<std::ffi::OsString> = std::fs::read_dir(tmp_path)
            .map_err(|e| Error::Io(std::io::Error::other(format!("compact: read tmp dir: {e}"))))?
            .filter_map(|e| e.ok().map(|e| e.file_name()))
            .collect();

        // Remove stale Fjall entries from self.path (those that the fresh
        // compact database also has, so we know they're Fjall-owned).
        for entry_name in &tmp_entries {
            let old_entry = self.path.join(entry_name);
            if !old_entry.exists() {
                continue;
            }
            let r = if old_entry.is_dir() {
                std::fs::remove_dir_all(&old_entry)
            } else {
                std::fs::remove_file(&old_entry)
            };
            if let Err(e) = r {
                return Err(Error::Io(std::io::Error::other(format!(
                    "compact: remove old entry {:?}: {e}",
                    entry_name
                ))));
            }
        }

        // Move compacted entries from tmp_path into self.path.
        for entry_name in &tmp_entries {
            let src = tmp_path.join(entry_name);
            let dst = self.path.join(entry_name);
            if let Err(e) = std::fs::rename(&src, &dst) {
                return Err(Error::Io(std::io::Error::other(format!(
                    "compact: move entry {:?}: {e}",
                    entry_name
                ))));
            }
        }

        // Clean up the (now-empty) temp directory.
        let _ = std::fs::remove_dir_all(tmp_path);

        // Open final handles at the canonical path and write them back.
        let final_inner = FjallInner::reopen(&self.path).map_err(|e| {
            Error::Io(std::io::Error::other(format!(
                "compact: reopen final db: {e}"
            )))
        })?;
        swap.commit(final_inner);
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
            .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))
    }

    fn get(&self, partition: BackendPartition, key: &[u8]) -> Result<Option<Vec<u8>>> {
        self.read_inner()
            .keyspace(partition)
            .get(key)
            .map(|opt| opt.map(|slice| slice.to_vec()))
            .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))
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
                Err(e) => Some(Err(Error::Io(std::io::Error::other(e.to_string())))),
            })
            .collect()
    }

    fn delete(&self, partition: BackendPartition, key: &[u8]) -> Result<()> {
        self.ensure_writable("delete")?;
        self.read_inner()
            .keyspace(partition)
            .remove(key)
            .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))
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
            .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))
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
            .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))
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
                .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;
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
            let kv = item
                .into_inner()
                .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;
            result.push((kv.0.to_vec(), kv.1.to_vec()));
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
                    results.push(Err(Error::Io(std::io::Error::other(e.to_string()))));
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
/// 4. Open a brand-new `Database` at `.<db>_fjall_compaction_tmp_<pid>` (sibling
///    of the data dir, per database — FIND-826).
/// 5. Write all live KV pairs to the new `Database`, flush, then drop it.
/// 6. Drop the old `Database` handle (releases all file locks — critical on Windows).
/// 7. Delete old data directory, rename temp dir into its place.
/// 8. Reopen `Database` at the original path and update `inner`.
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
                .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;
            inner.collect_live_pairs()?
        };
        tracing::info!(
            live_kv_pairs = live_pairs.len(),
            "compact(Fjall): collected live pairs; starting atomic keyspace rewrite"
        );

        // ── 4. Compute temporary path ─────────────────────────────────────────
        // FIND-826 D1: the temp directory must be **per database**, not per
        // process. Keyed by pid alone, every database opened under the same
        // parent (`%TEMP%/a`, `%TEMP%/b` — or N databases in one process, as
        // the test harness does) wrote into the *same*
        // `.fjall_compaction_tmp_<pid>`, so concurrent compactions raced each
        // other: "remove stale tmp: Acceso denegado (os error 5)",
        // "directorio no está vacío (os error 145)", "open tmp db: NotFound".
        // `compact_wal` downgraded those to a `warn!`, and the purge receipt
        // was signed with the payload still in `0.jnl` — measured: 10/13 at
        // 12 threads, including the FIND-343 canary. Naming it after the data
        // directory keeps it a sibling (Windows rename needs that) while making
        // it unique; the stale-tmp cleanup below stays safe because no other
        // database ever points at this path.
        let tmp_path: PathBuf = {
            let parent = self
                .path
                .parent()
                .ok_or_else(|| {
                    Error::Io(std::io::Error::other(
                        "FjallBackend::compact: data path has no parent directory",
                    ))
                })?
                .to_path_buf();
            let db_name = self
                .path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            parent.join(format!(
                ".{db_name}.fjall_compaction_tmp_{}",
                std::process::id()
            ))
        };

        // Remove stale temp dir if present (e.g. previous failed compaction).
        if tmp_path.exists() {
            std::fs::remove_dir_all(&tmp_path).map_err(|e| {
                Error::Io(std::io::Error::other(format!(
                    "compact: remove stale tmp: {e}"
                )))
            })?;
        }

        // ── 5. Write live data to new Database and flush it ───────────────────
        // All handles to tmp_path are dropped at the end of this block.
        {
            let tmp_db = Database::builder(&tmp_path).open().map_err(|e| {
                Error::Io(std::io::Error::other(format!("compact: open tmp db: {e}")))
            })?;

            let tmp_inner = FjallInner::open_keyspaces(tmp_db)?;

            for (partition, key, value) in &live_pairs {
                tmp_inner
                    .keyspace(*partition)
                    .insert(key, value)
                    .map_err(|e| {
                        Error::Io(std::io::Error::other(format!(
                            "compact: insert to tmp: {e}"
                        )))
                    })?;
            }

            tmp_inner.db.persist(PersistMode::SyncAll).map_err(|e| {
                Error::Io(std::io::Error::other(format!("compact: flush tmp db: {e}")))
            })?;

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
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.swap_and_reopen(&mut guard, &tmp_path)
        }));

        match outcome {
            Ok(result) => result?,
            Err(payload) => {
                // The thread is no longer panicking here, so this reopen is
                // healthy (unlike one from inside the unwind). The slot is
                // empty only if the panic hit after the handles were moved out.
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
        let prefixed: Result<Vec<(Vec<u8>, Vec<u8>)>> = b
            .scan_prefix_iter(BackendPartition::Default, b"k")
            .and_then(|iter| iter.collect());
        fail::cfg("fjall_scan_after_iter", "off").expect("disarm fjall_scan_after_iter");

        assert_eq!(scanned.expect("scan must succeed").len(), 2);
        assert_eq!(prefixed.expect("prefix scan must succeed").len(), 2);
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
}
