//! Storage backend abstraction layer.
//!
//! Defines the `StorageBackend` trait and supporting types that decouple
//! `StorageEngine` from any specific persistent KV store (RocksDB, Fjall, etc.).
//!
//! ## Design notes
//!
//! - `scan()` returns a materialized `Vec<(Vec<u8>, Vec<u8>)>` instead of an
//!   iterator. This avoids `dyn Trait` lifetime complexity and is acceptable
//!   because `scan` is only used in `recover_archived_nodes`, which collects
//!   all entries anyway. It is not intended as a hot-path abstraction.
//!
//! - Snapshot (`Snapshotable`) and manual compaction (`Compactable`) are
//!   optional roles: only backends with native support implement them.
//!   The rest surface `None` via `as_snapshotable`/`as_compactable` plus
//!   `supports_* == false` in `capabilities()` — non-support is declared
//!   in the type, and `compact()` returns `Result<bool>` instead of a
//!   silent no-op.
//!
//! - This trait is **crate-internal** (`pub(crate)`). It is not part of the
//!   public API surface and should not be implemented outside this crate.

use crate::error::Result;
use std::path::Path;

// ─── Partition Vocabulary ───────────────────────────────────

/// Logical partitions that replace stringly-typed column family names.
///
/// Every KV operation targets exactly one partition. The backend
/// implementation decides how to map these to physical storage
/// (e.g. RocksDB column families, separate BTreeMaps, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackendPartition {
    /// Primary metadata store (node metadata, relational fields).
    Default,
    /// Auditable tombstone archive for conflict resolution losers.
    TombstoneStorage,
    /// Compressed semantic summaries (data compression output).
    CompressedArchive,
    /// Lightweight tombstone markers for `is_deleted` checks.
    Tombstones,
    /// Derived namespace/key index for persistent memory APIs.
    NamespaceIndex,
    /// Derived metadata equality index for persistent memory filters.
    PayloadIndex,
    /// Derived inverted index for persistent memory payload tokens.
    TextIndex,
    /// Derived inverted index for sparse vector term weights.
    SparseIndex,
    /// Internal metadata used for derived-state health markers.
    InternalMetadata,
    /// Version-history snapshots for persistent memory records (VS-CORE-07).
    /// Key: `ns_len(u32 LE) ‖ ns ‖ key_len(u32 LE) ‖ key ‖ version(u64 BE)`.
    Versions,
}

impl BackendPartition {
    /// Every partition, in declaration order.
    ///
    /// Only the at-rest encryption wiring needs the full list; the trait
    /// method that uses it is feature-gated with it.
    #[cfg(feature = "encryption")]
    #[cfg_attr(not(any(feature = "fjall", feature = "rocksdb")), allow(dead_code))]
    pub(crate) const ALL: [BackendPartition; 10] = [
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

    /// The stable name of this partition.
    ///
    /// It is a **public identifier**, not a secret: the backend keys stay in
    /// cleartext (the text index needs prefix scans per namespace), so the
    /// name travels in the clear. It is also the RocksDB column family name.
    #[cfg(any(feature = "encryption", feature = "rocksdb"))]
    #[cfg_attr(not(any(feature = "fjall", feature = "rocksdb")), allow(dead_code))]
    pub(crate) fn partition_name(&self) -> &'static str {
        match self {
            BackendPartition::Default => "default",
            BackendPartition::TombstoneStorage => "tombstone_storage",
            BackendPartition::CompressedArchive => "compressed_archive",
            BackendPartition::Tombstones => "tombstones",
            BackendPartition::NamespaceIndex => "namespace_index",
            BackendPartition::PayloadIndex => "payload_index",
            BackendPartition::TextIndex => "text_index",
            BackendPartition::SparseIndex => "sparse_index",
            BackendPartition::InternalMetadata => "internal_metadata",
            BackendPartition::Versions => "versions",
        }
    }

    /// Returns the RocksDB column family name for this partition.
    /// Used only by `RocksDbBackend` internally.
    #[cfg(feature = "rocksdb")]
    pub(crate) fn cf_name(&self) -> &'static str {
        self.partition_name()
    }
}

// ─── Batch Write Operations ─────────────────────────────────

/// A single write operation within an atomic batch.
#[derive(Clone)]
pub(crate) enum BackendWriteOp {
    /// Insert or update a key-value pair.
    Put {
        /// Target partition.
        partition: BackendPartition,
        /// Key bytes.
        key: Vec<u8>,
        /// Value bytes.
        value: Vec<u8>,
    },
    /// Delete a key.
    Delete {
        /// Target partition.
        partition: BackendPartition,
        /// Key bytes.
        key: Vec<u8>,
    },
}

// ─── Backend Capabilities ───────────────────────────────────

/// Indicates which KV backend is being used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum BackendKind {
    /// RocksDB storage backend.
    RocksDb,
    /// Fjall storage backend (default).
    #[default]
    Fjall,
    /// In-memory storage backend (no persistence).
    InMemory,
}

impl BackendKind {
    /// Canonical display name (matches `backend_label` in server handlers).
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            BackendKind::Fjall => "fjall",
            BackendKind::RocksDb => "rocksdb",
            BackendKind::InMemory => "in-memory",
        }
    }

    /// Parse a backend name from config/env. Accepts `"memory"` (legacy
    /// `VANTADB_BACKEND` value) as an alias of `"in-memory"`.
    /// Returns `None` for unrecognized names (caller falls back + warns).
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "rocksdb" => Some(BackendKind::RocksDb),
            "fjall" => Some(BackendKind::Fjall),
            "memory" | "in-memory" => Some(BackendKind::InMemory),
            _ => None,
        }
    }
}

/// Introspection of a backend's supported features.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendCapabilities {
    /// Whether the backend supports consistent snapshots.
    pub supports_checkpoint: bool,
    /// Whether the backend supports manual compaction.
    pub supports_manual_compaction: bool,
    /// Which backend implementation is in use.
    pub kind: BackendKind,
}

// ─── Backend Role Traits (ISP) ──────────────────────────────────
//
// BND-02 (`docs/dev/architecture/BOUNDARIES.md`): clients depend on these
// narrow roles, never on the full `StorageBackend` for new code.
// All roles are `pub(crate)` — sealed by visibility (C-SEALED needs no
// extra machinery inside the crate): no ADR, semver MENOR.

/// Scan/read role: full and prefix iteration over a partition.
///
/// Implemented by every backend. `StorageBackend` extends it, so existing
/// `&dyn StorageBackend` callers keep compiling unchanged.
pub(crate) trait Scannable: Send + Sync {
    /// Return all key-value pairs in the given partition in ascending byte order.
    ///
    /// Returns a materialized `Vec` to avoid iterator lifetime issues
    /// behind `dyn Trait`. Not intended for hot-path use; callers that need
    /// bounded memory should prefer [`scan_page`](Scannable::scan_page).
    fn scan(&self, partition: BackendPartition) -> Result<Vec<(Vec<u8>, Vec<u8>)>>;

    /// Return at most `limit` live key-value pairs in `partition`, strictly
    /// after `after_key` in ascending lexicographical byte order (keyset cursor).
    ///
    /// A `limit` of `0` returns an empty `Vec`. Implementations should open a
    /// fresh snapshot per call instead of retaining an iterator across calls,
    /// so concurrent deletes or compaction keyspace swaps cannot invalidate a
    /// cursor.
    ///
    /// The default implementation delegates to [`scan`](Scannable::scan),
    /// drops keys `<= after_key`, and takes at most `limit` entries: correct
    /// for small backends and test doubles, and no cheaper than `scan`.
    /// Production disk backends (e.g. `FjallBackend`) override this with a
    /// bounded range scan.
    fn scan_page(
        &self,
        partition: BackendPartition,
        after_key: Option<&[u8]>,
        limit: usize,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let iter = self.scan(partition)?.into_iter();
        Ok(match after_key {
            Some(cursor) => iter
                .filter(|(k, _)| k.as_slice() > cursor)
                .take(limit)
                .collect(),
            None => iter.take(limit).collect(),
        })
    }

    /// Return key-value pairs whose keys start with `prefix`.
    ///
    /// This is intended for derived indexes and should avoid materializing
    /// unrelated entries from the same partition.
    fn scan_prefix_iter<'a>(
        &'a self,
        partition: BackendPartition,
        prefix: &'a [u8],
    ) -> Result<Box<dyn Iterator<Item = Result<(Vec<u8>, Vec<u8>)>> + 'a>>;

    /// Return the **keys** of the given partition, without materializing or
    /// validating their values (FIND-515).
    ///
    /// The trait's other two methods answer with `(key, value)` pairs, so a
    /// consumer that only needs the keys — a count, an index rebuild, an id
    /// listing — pays for every value anyway. On a backend whose values are
    /// AEAD envelopes (`EncryptedBackend`, `backends::kv_crypto.rs`) that is
    /// one decryption per entry; here it is one key per entry.
    ///
    /// The default implementation delegates to [`scan`](Scannable::scan) and
    /// drops the values: correct everywhere, and no cheaper than before.
    /// Backends (and decorators that pay per value) override it when the
    /// saving is real.
    fn scan_keys(&self, partition: BackendPartition) -> Result<Vec<Vec<u8>>> {
        Ok(self
            .scan(partition)?
            .into_iter()
            .map(|(key, _value)| key)
            .collect())
    }

    /// Materialized version of [`scan_prefix_iter`](Scannable::scan_prefix_iter).
    ///
    /// The default implementation collects from the streaming iterator.
    /// Backends may override if a more efficient materialization exists.
    // Reason: trait default method retained for backend implementors and materialized prefix scans.
    #[allow(dead_code)]
    fn scan_prefix(
        &self,
        partition: BackendPartition,
        prefix: &[u8],
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        self.scan_prefix_iter(partition, prefix)?
            .collect::<Result<Vec<_>>>()
    }
}

/// Point-in-time snapshot role: consistent checkpoint to a filesystem path.
///
/// Implemented ONLY by backends with a native snapshot API (RocksDB).
/// Backends without one do NOT implement this role (ISP/LSP): they report
/// `None` from [`StorageBackend::as_snapshotable`] and
/// `supports_checkpoint == false` from `capabilities()`. The engine
/// boundary converts that into the same honest `backend_error` as before —
/// non-support is declared in the type, not discovered at runtime.
pub(crate) trait Snapshotable: Send + Sync {
    /// Create a consistent snapshot at the given filesystem path.
    fn checkpoint(&self, path: &Path) -> Result<()>;
}

/// Manual-compaction role with a typed outcome.
///
/// Returns `Ok(true)` when compaction actually ran. Implemented ONLY where
/// compaction is real (RocksDB); elsewhere `None` from
/// [`StorageBackend::as_compactable`]. Replaces the old silent no-op
/// `fn compact(&self)` (LSP lie: indistinguishable from success).
pub(crate) trait Compactable: Send + Sync {
    /// Request manual compaction. Returns whether compaction ran.
    fn compact(&self) -> Result<bool>;
}

// ─── Backend Trait ──────────────────────────────────────────

/// Abstraction over the persistent KV store used by `StorageEngine`.
///
/// Core KV operations (put/get/delete/batch/flush) plus the [`Scannable`]
/// role live here directly. Snapshot and compaction live behind the
/// optional [`Snapshotable`]/[`Compactable`] roles (see above): callers go
/// through `as_snapshotable`/`as_compactable` and handle `None` with the
/// same honest error/skip as before. No semantic change.
///
/// This trait is crate-internal and should not be exposed publicly.
pub(crate) trait StorageBackend: Scannable + Send + Sync {
    /// Write a key-value pair to the given partition.
    fn put(&self, partition: BackendPartition, key: &[u8], value: &[u8]) -> Result<()>;

    /// Read a value by key from the given partition.
    fn get(&self, partition: BackendPartition, key: &[u8]) -> Result<Option<Vec<u8>>>;

    /// Retrieve multiple values by their keys in a single batch operation.
    ///
    /// Returns a `Vec` of `(key, value)` pairs for every key that was found.
    /// Keys that do not exist are silently omitted from the result.
    ///
    /// The default implementation calls `get()` for each key sequentially.
    /// Backends with native multi-get support should override this for
    /// better performance.
    fn get_many(
        &self,
        partition: BackendPartition,
        keys: &[&[u8]],
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        keys.iter()
            .filter_map(|k| match self.get(partition, k) {
                Ok(Some(val)) => Some(Ok((k.to_vec(), val))),
                Ok(None) => None,
                Err(e) => Some(Err(e)),
            })
            .collect()
    }

    /// Delete a key from the given partition.
    fn delete(&self, partition: BackendPartition, key: &[u8]) -> Result<()>;

    /// Execute a batch of write operations atomically (where supported).
    fn write_batch(&self, ops: Vec<BackendWriteOp>) -> Result<()>;

    /// Flush all pending writes to durable storage.
    /// Default implementation is a no-op for backends without persistence.
    fn flush(&self) -> Result<()> {
        Ok(())
    }

    /// Introspect the capabilities of this backend instance.
    fn capabilities(&self) -> BackendCapabilities;

    /// Whether the backend holds **no data at all** (in any partition).
    ///
    /// Used by the at-rest encryption wiring to tell a brand-new database
    /// (which may be encrypted from its first byte) from an existing
    /// plaintext one (which is never migrated implicitly — ADR-0057 D7).
    ///
    /// The default implementation scans every partition; backends with a
    /// cheap emptiness check override it.
    #[cfg(feature = "encryption")]
    #[cfg_attr(not(any(feature = "fjall", feature = "rocksdb")), allow(dead_code))]
    fn is_empty(&self) -> Result<bool> {
        for partition in BackendPartition::ALL {
            if !self.scan(partition)?.is_empty() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Access the snapshot role, if supported by this backend.
    ///
    /// Default is `None` (role not implemented). Only backends with a
    /// native snapshot API override this.
    fn as_snapshotable(&self) -> Option<&dyn Snapshotable> {
        None
    }

    /// Access the manual-compaction role, if supported by this backend.
    ///
    /// Default is `None` (role not implemented). Only backends with real
    /// compaction override this.
    fn as_compactable(&self) -> Option<&dyn Compactable> {
        None
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    // ── BackendPartition ──

    #[test]
    fn test_backend_partition_variants() {
        assert_ne!(BackendPartition::Default, BackendPartition::Tombstones);
        assert_eq!(BackendPartition::Default, BackendPartition::Default);
    }

    #[test]
    fn test_backend_partition_count() {
        // All 8 partition variants must exist
        let all = [
            BackendPartition::Default,
            BackendPartition::TombstoneStorage,
            BackendPartition::CompressedArchive,
            BackendPartition::Tombstones,
            BackendPartition::NamespaceIndex,
            BackendPartition::PayloadIndex,
            BackendPartition::TextIndex,
            BackendPartition::InternalMetadata,
        ];
        assert_eq!(all.len(), 8);
        // Each variant is distinct
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                assert_ne!(all[i], all[j], "variant {:?} == {:?}", all[i], all[j]);
            }
        }
    }

    #[test]
    fn test_backend_partition_clone_copy() {
        let p = BackendPartition::TextIndex;
        let cloned = p;
        assert_eq!(p, cloned);
    }

    #[test]
    fn test_backend_partition_hash() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut h1 = DefaultHasher::new();
        BackendPartition::Default.hash(&mut h1);
        let mut h2 = DefaultHasher::new();
        BackendPartition::Tombstones.hash(&mut h2);
        assert_ne!(h1.finish(), h2.finish());
    }

    #[cfg(feature = "rocksdb")]
    #[test]
    fn test_backend_partition_cf_names() {
        assert_eq!(BackendPartition::Default.cf_name(), "default");
        assert_eq!(
            BackendPartition::TombstoneStorage.cf_name(),
            "tombstone_storage"
        );
        assert_eq!(
            BackendPartition::CompressedArchive.cf_name(),
            "compressed_archive"
        );
        assert_eq!(BackendPartition::Tombstones.cf_name(), "tombstones");
        assert_eq!(
            BackendPartition::NamespaceIndex.cf_name(),
            "namespace_index"
        );
        assert_eq!(BackendPartition::PayloadIndex.cf_name(), "payload_index");
        assert_eq!(BackendPartition::TextIndex.cf_name(), "text_index");
        assert_eq!(
            BackendPartition::InternalMetadata.cf_name(),
            "internal_metadata"
        );
    }

    #[cfg(feature = "rocksdb")]
    #[test]
    fn test_backend_partition_all_unique() {
        let names: std::collections::HashSet<&str> = [
            BackendPartition::Default,
            BackendPartition::TombstoneStorage,
            BackendPartition::CompressedArchive,
            BackendPartition::Tombstones,
            BackendPartition::NamespaceIndex,
            BackendPartition::PayloadIndex,
            BackendPartition::TextIndex,
            BackendPartition::InternalMetadata,
        ]
        .iter()
        .map(|p| p.cf_name())
        .collect();
        assert_eq!(names.len(), 8);
    }

    // ── BackendKind ──

    #[test]
    fn test_backend_kind_default() {
        assert_eq!(BackendKind::default(), BackendKind::Fjall);
    }

    #[test]
    fn test_backend_kind_variants() {
        assert_ne!(BackendKind::RocksDb, BackendKind::Fjall);
        assert_ne!(BackendKind::InMemory, BackendKind::RocksDb);
    }

    #[test]
    fn test_backend_kind_all_variants() {
        // All three variants are distinct
        let kinds = [
            BackendKind::RocksDb,
            BackendKind::Fjall,
            BackendKind::InMemory,
        ];
        for i in 0..kinds.len() {
            for j in i + 1..kinds.len() {
                assert_ne!(kinds[i], kinds[j]);
            }
        }
    }

    #[test]
    fn test_backend_kind_debug() {
        let r = format!("{:?}", BackendKind::RocksDb);
        assert!(r.contains("RocksDb"));
        let f = format!("{:?}", BackendKind::Fjall);
        assert!(f.contains("Fjall"));
        let m = format!("{:?}", BackendKind::InMemory);
        assert!(m.contains("InMemory"));
    }

    // ── BackendKind names (C2S2 registry) ──

    #[test]
    fn test_backend_kind_as_str_matches_handler_labels() {
        // Same labels as `backend_label` in src/server/handlers.rs:212-216.
        assert_eq!(BackendKind::Fjall.as_str(), "fjall");
        assert_eq!(BackendKind::RocksDb.as_str(), "rocksdb");
        assert_eq!(BackendKind::InMemory.as_str(), "in-memory");
    }

    #[test]
    fn test_backend_kind_from_name_roundtrip() {
        assert_eq!(
            BackendKind::from_name("rocksdb"),
            Some(BackendKind::RocksDb)
        );
        assert_eq!(BackendKind::from_name("fjall"), Some(BackendKind::Fjall));
        assert_eq!(
            BackendKind::from_name("memory"),
            Some(BackendKind::InMemory)
        );
        assert_eq!(
            BackendKind::from_name("in-memory"),
            Some(BackendKind::InMemory)
        );
        assert_eq!(BackendKind::from_name("bogus"), None);
        // as_str output always parses back (registry key stability).
        for kind in [
            BackendKind::RocksDb,
            BackendKind::Fjall,
            BackendKind::InMemory,
        ] {
            assert_eq!(BackendKind::from_name(kind.as_str()), Some(kind));
        }
    }

    // ── BackendCapabilities ──

    #[test]
    fn test_backend_capabilities_defaults() {
        let caps = BackendCapabilities {
            supports_checkpoint: false,
            supports_manual_compaction: false,
            kind: BackendKind::InMemory,
        };
        assert!(!caps.supports_checkpoint);
        assert!(!caps.supports_manual_compaction);
        assert_eq!(caps.kind, BackendKind::InMemory);
    }

    #[test]
    fn test_backend_capabilities_rocksdb() {
        let caps = BackendCapabilities {
            supports_checkpoint: true,
            supports_manual_compaction: true,
            kind: BackendKind::RocksDb,
        };
        assert!(caps.supports_checkpoint);
        assert!(caps.supports_manual_compaction);
    }

    #[test]
    fn test_backend_capabilities_fjall() {
        let caps = BackendCapabilities {
            supports_checkpoint: true,
            supports_manual_compaction: false,
            kind: BackendKind::Fjall,
        };
        assert!(caps.supports_checkpoint);
        assert!(!caps.supports_manual_compaction);
        assert_eq!(caps.kind, BackendKind::Fjall);
    }

    #[test]
    fn test_backend_capabilities_in_memory_full() {
        let caps = BackendCapabilities {
            supports_checkpoint: false,
            supports_manual_compaction: false,
            kind: BackendKind::InMemory,
        };
        assert_eq!(caps.kind, BackendKind::InMemory);
        assert!(!caps.supports_checkpoint && !caps.supports_manual_compaction);
    }

    #[test]
    fn test_backend_capabilities_debug() {
        let caps = BackendCapabilities {
            supports_checkpoint: true,
            supports_manual_compaction: false,
            kind: BackendKind::Fjall,
        };
        let dbg = format!("{:?}", caps);
        assert!(
            dbg.contains("BackendCapabilities"),
            "debug shows struct name"
        );
        assert!(dbg.contains("Fjall"), "debug shows kind");
    }

    #[test]
    fn test_backend_capabilities_partial_eq() {
        let a = BackendCapabilities {
            supports_checkpoint: true,
            supports_manual_compaction: false,
            kind: BackendKind::RocksDb,
        };
        let b = BackendCapabilities {
            supports_checkpoint: true,
            supports_manual_compaction: false,
            kind: BackendKind::RocksDb,
        };
        let c = BackendCapabilities {
            supports_checkpoint: false,
            supports_manual_compaction: false,
            kind: BackendKind::InMemory,
        };
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    // ── BackendWriteOp ──

    #[test]
    fn test_backend_write_op_put() {
        let op = BackendWriteOp::Put {
            partition: BackendPartition::Default,
            key: b"k".to_vec(),
            value: b"v".to_vec(),
        };
        match op {
            BackendWriteOp::Put {
                partition,
                key,
                value,
            } => {
                assert_eq!(partition, BackendPartition::Default);
                assert_eq!(key, b"k");
                assert_eq!(value, b"v");
            }
            _ => panic!("expected Put"),
        }
    }

    #[test]
    fn test_backend_write_op_delete() {
        let op = BackendWriteOp::Delete {
            partition: BackendPartition::Tombstones,
            key: b"del".to_vec(),
        };
        match op {
            BackendWriteOp::Delete { partition, key } => {
                assert_eq!(partition, BackendPartition::Tombstones);
                assert_eq!(key, b"del");
            }
            _ => panic!("expected Delete"),
        }
    }

    #[test]
    fn test_backend_write_op_edge_cases() {
        // Empty key/value
        let put_empty = BackendWriteOp::Put {
            partition: BackendPartition::Default,
            key: b"".to_vec(),
            value: b"".to_vec(),
        };
        match put_empty {
            BackendWriteOp::Put { key, value, .. } => {
                assert!(key.is_empty());
                assert!(value.is_empty());
            }
            _ => panic!("expected Put"),
        }
        // Large value
        let large_val = vec![0xABu8; 1024 * 64];
        let put_large = BackendWriteOp::Put {
            partition: BackendPartition::CompressedArchive,
            key: b"big".to_vec(),
            value: large_val.clone(),
        };
        match put_large {
            BackendWriteOp::Put { value, .. } => assert_eq!(value.len(), 1024 * 64),
            _ => panic!("expected Put"),
        }
    }

    #[test]
    fn test_backend_write_op_clone() {
        let op = BackendWriteOp::Put {
            partition: BackendPartition::TextIndex,
            key: b"k".to_vec(),
            value: b"v".to_vec(),
        };
        let cloned = op.clone();
        match (&op, &cloned) {
            (
                BackendWriteOp::Put {
                    partition: p1,
                    key: k1,
                    value: v1,
                },
                BackendWriteOp::Put {
                    partition: p2,
                    key: k2,
                    value: v2,
                },
            ) => {
                assert_eq!(p1, p2);
                assert_eq!(k1, k2);
                assert_eq!(v1, v2);
            }
            _ => panic!("both should be Put"),
        }
    }

    // ── StorageBackend trait (via InMemoryBackend) ──

    #[test]
    fn test_backend_trait_default_flush() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();
        // flush() returns Ok(()) by default — no panic
        assert!(backend.flush().is_ok());
    }

    #[test]
    fn test_role_compactable_absent_on_in_memory() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();
        // InMemory does NOT implement the Compactable role (ISP/LSP):
        // non-support is declared in the type (None + capabilities),
        // not via a silent no-op.
        assert!(backend.as_compactable().is_none());
        assert!(!backend.capabilities().supports_manual_compaction);
    }

    #[test]
    fn test_role_snapshotable_absent_on_in_memory() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();
        // InMemory does NOT implement the Snapshotable role: non-support
        // is declared in the type instead of a runtime-only discovery.
        assert!(backend.as_snapshotable().is_none());
        assert!(!backend.capabilities().supports_checkpoint);
    }

    #[test]
    fn test_role_scannable_served_through_narrow_trait() {
        use crate::backends::in_memory::InMemoryBackend;
        // BND-02: clients can depend on the narrow role instead of the
        // full trait. Unsized coercion proves `InMemoryBackend: Scannable`.
        fn read_via_role(backend: &dyn Scannable) -> usize {
            backend.scan(BackendPartition::Default).unwrap().len()
        }
        let backend = InMemoryBackend::new();
        backend.put(BackendPartition::Default, b"k", b"v").unwrap();
        assert_eq!(read_via_role(&backend), 1);
    }

    #[test]
    fn test_backend_trait_capabilities_in_memory() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();
        let caps = backend.capabilities();
        assert!(!caps.supports_checkpoint);
        assert!(!caps.supports_manual_compaction);
        assert_eq!(caps.kind, BackendKind::InMemory);
    }

    #[test]
    fn test_backend_trait_get_many_edge_cases() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();

        // Empty keys list
        let result = backend.get_many(BackendPartition::Default, &[]).unwrap();
        assert!(result.is_empty(), "empty keys should return empty result");

        // Seed data
        backend.put(BackendPartition::Default, b"a", b"1").unwrap();
        backend.put(BackendPartition::Default, b"b", b"2").unwrap();

        // Mixed found and missing
        let result = backend
            .get_many(BackendPartition::Default, &[b"a", b"missing", b"b"])
            .unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(&result[0].1, b"1");
        assert_eq!(&result[1].1, b"2");
    }

    #[test]
    fn test_backend_trait_scans() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();

        // Scan empty partition
        let empty = backend.scan(BackendPartition::PayloadIndex).unwrap();
        assert!(empty.is_empty());

        // Scan with data
        backend
            .put(BackendPartition::Default, b"alpha", b"1")
            .unwrap();
        backend
            .put(BackendPartition::Default, b"beta", b"2")
            .unwrap();
        backend
            .put(BackendPartition::Default, b"gamma", b"3")
            .unwrap();
        let all = backend.scan(BackendPartition::Default).unwrap();
        assert_eq!(all.len(), 3);

        // scan_prefix on non-empty
        let prefixed = backend
            .scan_prefix(BackendPartition::Default, b"alpha")
            .unwrap();
        assert_eq!(prefixed.len(), 1);
    }

    #[test]
    fn test_backend_trait_write_batch_rollback_appearance() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();

        // Write batch: put multiple, delete one
        backend
            .put(BackendPartition::Default, b"survivor", b"val")
            .unwrap();
        let ops = vec![
            BackendWriteOp::Put {
                partition: BackendPartition::Default,
                key: b"keep".to_vec(),
                value: b"me".to_vec(),
            },
            BackendWriteOp::Delete {
                partition: BackendPartition::Default,
                key: b"survivor".to_vec(),
            },
        ];
        backend.write_batch(ops).unwrap();

        assert!(backend
            .get(BackendPartition::Default, b"keep")
            .unwrap()
            .is_some());
        assert!(backend
            .get(BackendPartition::Default, b"survivor")
            .unwrap()
            .is_none());
    }

    #[test]
    fn test_backend_trait_write_batch_empty() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();
        assert!(backend.write_batch(vec![]).is_ok());
    }

    // ── BackendCapabilities: all combos ──

    #[test]
    fn test_backend_capabilities_all_checkpoint_compaction_combos() {
        // All 4 boolean combos × 3 BackendKinds = 12 combos, spot-check key ones
        let all_false = BackendCapabilities {
            supports_checkpoint: false,
            supports_manual_compaction: false,
            kind: BackendKind::InMemory,
        };
        let all_true = BackendCapabilities {
            supports_checkpoint: true,
            supports_manual_compaction: true,
            kind: BackendKind::RocksDb,
        };
        let checkpoint_only = BackendCapabilities {
            supports_checkpoint: true,
            supports_manual_compaction: false,
            kind: BackendKind::Fjall,
        };
        let compaction_only = BackendCapabilities {
            supports_checkpoint: false,
            supports_manual_compaction: true,
            kind: BackendKind::RocksDb,
        };
        assert!(!all_false.supports_checkpoint);
        assert!(!all_false.supports_manual_compaction);
        assert!(all_true.supports_checkpoint);
        assert!(all_true.supports_manual_compaction);
        assert!(checkpoint_only.supports_checkpoint);
        assert!(!checkpoint_only.supports_manual_compaction);
        assert!(!compaction_only.supports_checkpoint);
        assert!(compaction_only.supports_manual_compaction);
    }

    #[test]
    fn test_backend_capabilities_clone_and_copy() {
        let a = BackendCapabilities {
            supports_checkpoint: true,
            supports_manual_compaction: false,
            kind: BackendKind::Fjall,
        };
        let b = a; // Copy, not move
        assert_eq!(a, b); // Both still usable
        let c = a;
        assert_eq!(a, c);
    }

    #[test]
    fn test_backend_capabilities_kind_combinations() {
        for &kind in &[
            BackendKind::RocksDb,
            BackendKind::Fjall,
            BackendKind::InMemory,
        ] {
            let caps = BackendCapabilities {
                supports_checkpoint: true,
                supports_manual_compaction: false,
                kind,
            };
            assert_eq!(caps.kind, kind);
        }
    }

    // ── BackendPartition Debug ──

    #[test]
    fn test_backend_partition_debug() {
        let d = format!("{:?}", BackendPartition::Default);
        assert_eq!(d, "Default");
        let ts = format!("{:?}", BackendPartition::TombstoneStorage);
        assert_eq!(ts, "TombstoneStorage");
    }

    // ── BackendKind: clone, copy ──

    #[test]
    fn test_backend_kind_clone_copy() {
        let a = BackendKind::RocksDb;
        let b = a;
        assert_eq!(a, b);
        assert_eq!(a.clone(), BackendKind::RocksDb);
    }

    // ── BackendWriteOp: Debug format ──

    #[test]
    fn test_backend_write_op_debug() {
        // BackendWriteOp only derives Clone, not Debug, so we can't test Debug format.
        // Verify display-related behavior via manual match.
        let op = BackendWriteOp::Put {
            partition: BackendPartition::Default,
            key: b"k".to_vec(),
            value: b"v".to_vec(),
        };
        match op {
            BackendWriteOp::Put {
                partition, ref key, ..
            } => {
                assert_eq!(partition, BackendPartition::Default);
                assert_eq!(key, b"k");
            }
            _ => panic!("expected Put"),
        }
    }

    // ── Default trait implementation tests via wrapper ──
    //
    // Create a minimal backend that delegates to InMemoryBackend but
    // does NOT override get_many() or scan_prefix(), so we exercise
    // the trait defaults.

    struct DefaultGetManyWrapper {
        inner: crate::backends::in_memory::InMemoryBackend,
    }

    impl DefaultGetManyWrapper {
        fn new() -> Self {
            Self {
                inner: crate::backends::in_memory::InMemoryBackend::new(),
            }
        }
    }

    impl Scannable for DefaultGetManyWrapper {
        fn scan(&self, partition: BackendPartition) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
            self.inner.scan(partition)
        }
        fn scan_prefix_iter<'a>(
            &'a self,
            partition: BackendPartition,
            prefix: &'a [u8],
        ) -> Result<Box<dyn Iterator<Item = Result<(Vec<u8>, Vec<u8>)>> + 'a>> {
            self.inner.scan_prefix_iter(partition, prefix)
        }
    }

    impl StorageBackend for DefaultGetManyWrapper {
        fn put(&self, partition: BackendPartition, key: &[u8], value: &[u8]) -> Result<()> {
            self.inner.put(partition, key, value)
        }
        fn get(&self, partition: BackendPartition, key: &[u8]) -> Result<Option<Vec<u8>>> {
            self.inner.get(partition, key)
        }
        fn delete(&self, partition: BackendPartition, key: &[u8]) -> Result<()> {
            self.inner.delete(partition, key)
        }
        fn write_batch(&self, ops: Vec<BackendWriteOp>) -> Result<()> {
            self.inner.write_batch(ops)
        }
        fn capabilities(&self) -> BackendCapabilities {
            self.inner.capabilities()
        }
        // Intentionally NOT overriding get_many() — testing the trait default
        // Intentionally NOT overriding scan_prefix() — testing the role default
    }

    #[test]
    fn test_default_get_many_empty_keys() {
        let backend = DefaultGetManyWrapper::new();
        let result = backend.get_many(BackendPartition::Default, &[]).unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn test_default_get_many_with_data() {
        let backend = DefaultGetManyWrapper::new();
        backend.put(BackendPartition::Default, b"x", b"1").unwrap();
        backend.put(BackendPartition::Default, b"y", b"2").unwrap();
        // Default get_many: iterates calling get() for each key
        let result = backend
            .get_many(BackendPartition::Default, &[b"x", b"missing", b"y"])
            .unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(&result[0].1, b"1");
        assert_eq!(&result[1].1, b"2");
    }

    #[test]
    fn test_default_get_many_partition_empty() {
        let backend = DefaultGetManyWrapper::new();
        // Partition that has no entries
        let result = backend
            .get_many(BackendPartition::PayloadIndex, &[b"a"])
            .unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn test_default_scan_page_cursor_progression_and_limits() {
        let backend = DefaultGetManyWrapper::new();
        for k in [b"a", b"b", b"c", b"d", b"e"] {
            backend.put(BackendPartition::Default, k, k).unwrap();
        }
        assert!(backend
            .scan_page(BackendPartition::Default, None, 0)
            .unwrap()
            .is_empty());

        let mut seen = Vec::new();
        let mut cursor: Option<Vec<u8>> = None;
        loop {
            let page = backend
                .scan_page(BackendPartition::Default, cursor.as_deref(), 2)
                .unwrap();
            assert!(page.len() <= 2);
            if page.is_empty() {
                break;
            }
            cursor = page.last().map(|(k, _)| k.clone());
            seen.extend(page.into_iter().map(|(k, _)| k));
        }
        assert_eq!(seen, vec![b"a", b"b", b"c", b"d", b"e"]);
    }

    #[test]
    fn test_default_scan_page_handles_delete_between_pages() {
        let backend = DefaultGetManyWrapper::new();
        for k in [b"k1", b"k2", b"k3", b"k4"] {
            backend.put(BackendPartition::Default, k, k).unwrap();
        }
        let page1 = backend
            .scan_page(BackendPartition::Default, None, 2)
            .unwrap();
        let cursor = page1.last().unwrap().0.clone();
        assert_eq!(cursor, b"k2");

        backend.delete(BackendPartition::Default, b"k2").unwrap();
        let page2 = backend
            .scan_page(BackendPartition::Default, Some(&cursor), 2)
            .unwrap();
        let keys: Vec<Vec<u8>> = page2.into_iter().map(|(k, _)| k).collect();
        assert_eq!(keys, vec![b"k3".to_vec(), b"k4".to_vec()]);
    }

    // ── Default scan_prefix via wrapper ──

    #[test]
    fn test_default_scan_prefix_basic() {
        let backend = DefaultGetManyWrapper::new();
        backend
            .put(BackendPartition::Default, b"alpha_x", b"1")
            .unwrap();
        backend
            .put(BackendPartition::Default, b"alpha_y", b"2")
            .unwrap();
        backend
            .put(BackendPartition::Default, b"beta_z", b"3")
            .unwrap();

        let prefix_results = backend
            .scan_prefix(BackendPartition::Default, b"alpha")
            .unwrap();
        assert_eq!(prefix_results.len(), 2);
        assert_eq!(&prefix_results[0].1, b"1");
    }

    #[test]
    fn test_default_scan_prefix_empty_partition() {
        let backend = DefaultGetManyWrapper::new();
        let result = backend
            .scan_prefix(BackendPartition::TextIndex, b"x")
            .unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn test_default_scan_prefix_no_match() {
        let backend = DefaultGetManyWrapper::new();
        backend
            .put(BackendPartition::Default, b"aaa", b"v")
            .unwrap();
        let result = backend
            .scan_prefix(BackendPartition::Default, b"bbb")
            .unwrap();
        assert!(result.is_empty());
    }

    // ── Trait edge cases ──

    #[test]
    fn test_trait_delete_nonexistent_key() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();
        // Deleting a non-existent key should succeed
        assert!(backend
            .delete(BackendPartition::Default, b"nonexistent")
            .is_ok());
    }

    #[test]
    fn test_trait_partition_isolation() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();

        backend
            .put(BackendPartition::Default, b"shared", b"default_val")
            .unwrap();
        backend
            .put(BackendPartition::PayloadIndex, b"shared", b"payload_val")
            .unwrap();

        // Same key in different partitions should return different values
        let from_default = backend
            .get(BackendPartition::Default, b"shared")
            .unwrap()
            .unwrap();
        let from_payload = backend
            .get(BackendPartition::PayloadIndex, b"shared")
            .unwrap()
            .unwrap();
        assert_eq!(from_default, b"default_val");
        assert_eq!(from_payload, b"payload_val");
    }

    #[test]
    fn test_trait_put_get_roundtrip_all_partitions() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();

        let partitions = [
            BackendPartition::Default,
            BackendPartition::TombstoneStorage,
            BackendPartition::CompressedArchive,
            BackendPartition::Tombstones,
            BackendPartition::NamespaceIndex,
            BackendPartition::PayloadIndex,
            BackendPartition::TextIndex,
            BackendPartition::InternalMetadata,
        ];

        for (i, part) in partitions.iter().enumerate() {
            let key = format!("k{i}");
            let val = format!("v{i}");
            backend.put(*part, key.as_bytes(), val.as_bytes()).unwrap();
            let got = backend.get(*part, key.as_bytes()).unwrap().unwrap();
            assert_eq!(got, val.as_bytes(), "round-trip failed for {part:?}");
        }
    }

    #[test]
    fn test_trait_get_many_duplicate_keys() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();
        backend
            .put(BackendPartition::Default, b"dup", b"val")
            .unwrap();

        // Requesting same key twice returns it twice
        let result = backend
            .get_many(BackendPartition::Default, &[b"dup", b"dup"])
            .unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(&result[0].1, b"val");
        assert_eq!(&result[1].1, b"val");
    }

    #[test]
    fn test_trait_scan_prefix_on_wrapper() {
        // Explicitly test scan_prefix on DefaultGetManyWrapper which does NOT
        // override scan_prefix, exercising the trait default body.
        let backend = DefaultGetManyWrapper::new();
        backend
            .put(BackendPartition::Default, b"prefix_key", b"v")
            .unwrap();
        let result = backend
            .scan_prefix(BackendPartition::Default, b"prefix")
            .unwrap();
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_write_batch_all_partitions() {
        use crate::backends::in_memory::InMemoryBackend;
        let backend = InMemoryBackend::new();

        let mut ops = Vec::new();
        for part in &[
            BackendPartition::Default,
            BackendPartition::Tombstones,
            BackendPartition::TextIndex,
        ] {
            ops.push(BackendWriteOp::Put {
                partition: *part,
                key: b"k".to_vec(),
                value: b"v".to_vec(),
            });
        }
        backend.write_batch(ops).unwrap();

        assert_eq!(
            backend
                .get(BackendPartition::Default, b"k")
                .unwrap()
                .unwrap(),
            b"v"
        );
        assert_eq!(
            backend
                .get(BackendPartition::Tombstones, b"k")
                .unwrap()
                .unwrap(),
            b"v"
        );
    }
}
