//! Storage engine: persistent vector store, WAL, HNSW index coordination.
//!
//! [`StorageEngine`] is the central persistence façade—it owns the backend
//! (in-memory, Fjall, or RocksDB), manages column-family partitions, and
//! drives node archival / recovery.

mod cache;
pub(crate) mod coordinators;
mod delete;
// FIND-591: `pub(crate)` so `storage::archive` reaches the shared,
// alignment-agnostic vector decoders (`decode_vector_by_kind` et al.).
pub(crate) mod get;
mod init;
pub(crate) mod insert;
mod maintenance;
mod ops;
mod partition;
pub(crate) mod probe;
mod snapshot;
mod stats;
mod txn;

pub use self::coordinators::IndexReader;
// FIND-655: crate-internal facades (mutating methods bypass `insert_lock` by
// design) — not re-exported at the crate-public boundary.
pub(crate) use self::coordinators::{IndexCoordinator, VectorStoreService, WalCoordinator};
#[cfg(feature = "encryption")]
use self::snapshot::is_pending_restore_tmp;
use self::snapshot::restore_requires_fs2;

#[cfg(test)]
#[allow(unused_imports)]
use self::snapshot::{
    backend_currents_match, backend_entry_is_dir, is_backend_entry, is_restore_staging,
    mirror_backend_to, mirror_data_dir, mirror_rocksdb_checkpoint, SnapshotBackendKind,
};

#[cfg(test)]
mod tests;

use std::fs::File as StdFile;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use arc_swap::ArcSwap;
use parking_lot::{FairMutex, FairMutexGuard, RwLock};
use web_time::Instant;

pub use crate::backend::BackendPartition;
use crate::backend::StorageBackend;
use crate::config::Config;
use crate::error::Result;
pub use crate::index_port::FreshHnswReport;
use crate::index_port::IndexPort;
pub(crate) use crate::lsm::SegmentRegistry;
use crate::node::{FilterBitset, LabelIntern, UnifiedNode, VectorRepresentations};
use crate::storage::vfile::File;

// ─── Constants ──────────────────────────────────────────────────

/// Whether the caller already holds `insert_lock` (D2: replaces `lock_held` /
/// `acquire: bool` flags in `consolidate_node_inner`, `evict_cold_nodes_inner`,
/// `apply_delete_inner`). The lock is non-reentrant: re-acquiring it times out
/// after `insert_lock_timeout_ms`, so lock-holding callers use `AssumeHeld`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LockPolicy {
    /// Acquire `insert_lock` for the critical section.
    Acquire,
    /// Caller already holds `insert_lock`; do not re-acquire.
    AssumeHeld,
}

/// Tombstone flag — single source of truth is `crate::node::NodeFlags::TOMBSTONE`
/// (F3X-H2: identical value `0x8`; index-side uses migrate straight to the kernel).
pub(crate) const FLAG_TOMBSTONE: u32 = crate::node::NodeFlags::TOMBSTONE;
pub(crate) const STORAGE_ALIGNMENT: u64 = 64;
pub(crate) const MIB: u64 = 1024 * 1024;
pub(crate) const GIB: u64 = 1024 * 1024 * 1024;

// ─── Backend Kind ──────────────────────────────────────────

/// Selects which KV backend `StorageEngine` uses.
pub use crate::backend::BackendKind;

/// Options passed to [`StorageEngine::batch_insert_with_opts`](crate::storage::StorageEngine::batch_insert_with_opts).
pub use self::ops::{BatchInsertOptions, InsertMode};

/// Memory usage statistics for a `StorageEngine` instance.
#[derive(Debug, Clone, Copy)]
pub struct MemoryStats {
    /// Estimated logical memory footprint in bytes.
    pub logical_bytes: u64,
    /// Approximate resident set size (pages actually in RAM), if available.
    pub physical_rss: Option<u64>,
    /// Number of nodes currently indexed in the HNSW graph.
    pub node_count: u64,
    /// Number of entries in the volatile hot-node cache.
    pub cache_entries: usize,
    /// Total nodes evicted since startup.
    pub eviction_count: u64,
    /// Total bytes freed by eviction since startup.
    pub eviction_bytes: u64,
    /// Configured memory limit in bytes, or 0 if unlimited.
    pub memory_limit: u64,
    /// Number of SQ8-quantized nodes currently in the index.
    pub quantized_nodes: u64,
}

impl MemoryStats {
    /// Returns the physical RSS if available, otherwise falls back to logical estimate.
    #[inline]
    pub fn effective_bytes(&self) -> u64 {
        self.physical_rss.unwrap_or(self.logical_bytes)
    }

    /// Returns the ratio of effective usage to the memory limit (0.0–1.0).
    /// Returns 0.0 if the limit is 0 (unlimited).
    #[inline]
    pub fn pressure_ratio(&self) -> f64 {
        if self.memory_limit == 0 {
            return 0.0;
        }
        self.effective_bytes() as f64 / self.memory_limit as f64
    }
}

/// Why eviction was triggered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EvictionReason {
    /// High watermark exceeded.
    Watermark,
    /// OOM condition detected.
    Oom,
    /// Periodic maintenance cycle.
    #[default]
    Periodic,
    /// Manual trigger from the CLI or API.
    Manual,
}

/// Report returned by eviction operations.
#[derive(Debug, Clone, Copy)]
pub struct EvictionReport {
    /// Number of nodes successfully evicted from the volatile cache.
    pub evicted: usize,
    /// Number of candidate nodes scanned during eviction.
    pub scanned: usize,
    /// Why the eviction was triggered.
    pub reason: EvictionReason,
}

/// Report returned by quantization maintenance (PERF-09).
#[derive(Debug, Clone, Copy, Default)]
pub struct QuantizationMaintenanceReport {
    /// Number of nodes scanned for quantization decisions.
    pub scanned: u64,
    /// Number of nodes quantized from f32 → SQ8.
    pub quantized: u64,
    /// Number of nodes promoted from SQ8 → f32.
    pub promoted: u64,
}

/// An operation buffered inside an uncommitted transaction.
/// Written to WAL + stores atomically at commit time.
/// Defined in [`txn::TxnManager`]'s module (C2S3, SRP); re-exported here so
/// existing `crate::storage::engine::BufferedWrite` paths keep resolving.
pub(crate) use self::txn::{BufferProbe, BufferedWrite, TxnManager};

/// A read snapshot capturing a consistent view of committed data.
///
/// Created via [`StorageEngine::begin_snapshot`]. All reads using this
/// snapshot see only data committed at or before `txn_id`.
#[derive(Debug, Clone, Copy)]
pub struct Snapshot {
    /// The transaction ID at which this snapshot was taken.
    pub txn_id: u64,
}

/// A filesystem-level snapshot that copies mutable files and may link immutable
/// files on Unix (or copies everything on Windows).
///
/// Unlike the MVCC `Snapshot`, this is a point-in-time copy of all data files
/// in the storage directory — hard links (O(1)) for the immutable bulk on
/// Unix, copies for files the engine keeps writing to (WAL shards, HNSW
/// image) so post-snapshot writes cannot mutate the snapshot; O(n) on Windows
/// via fallback copy.
#[derive(Debug, Clone)]
pub struct FsSnapshot {
    /// Path to the snapshot directory.
    pub path: PathBuf,
    /// When the snapshot was created.
    pub created_at: Instant,
}

/// A pending HNSW mutation awaiting batch flush.
#[derive(Clone)]
pub(crate) struct PendingHnswOp {
    pub id: u128,
    pub bitset: FilterBitset,
    pub vector: VectorRepresentations,
    pub storage_offset: u64,
    pub is_delete: bool,
}

/// Default batch size for HNSW micro-batching.
pub(crate) const HNSW_BATCH_SIZE: usize = 64;

/// Pipeline mode for the segment optimizer: chooses which maintenance
/// operations to run in [`StorageEngine::run_pipeline`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PipelineMode {
    /// Full pipeline: Vacuum → FreshHNSW → CompactL0 → CompactL1 → CompactL2 → Merge → Reindex.
    #[default]
    Full,
    /// Only purge tombstones from the HNSW index.
    VacuumOnly,
    /// Only compact fragmented segments via layout BFS.
    MergeOnly,
    /// Only rebuild the HNSW vector index from scratch.
    IndexOnly,
    /// Only repair orphan links in the HNSW graph.
    FreshHnswOnly,
    /// Pipeline: Vacuum → Compact all levels → FreshHNSW → Merge → Reindex.
    CompactOnly,
    /// Pipeline: Vacuum → CompactL0 only → FreshHNSW → Merge → Reindex.
    CompactL0Only,
}

/// Report from a single vacuum pass.
#[derive(Debug, Clone, Copy, Default)]
pub struct VacuumReport {
    /// Number of HNSW nodes scanned.
    pub scanned_nodes: u64,
    /// Number of tombstoned nodes removed from the HNSW index.
    pub removed_nodes: u64,
    /// Estimated bytes reclaimed by removing tombstoned nodes.
    pub reclaimed_bytes: u64,
    /// Duration of the vacuum pass in milliseconds.
    pub duration_ms: u64,
    /// Whether the pass completed successfully.
    pub success: bool,
}

/// Report from a single merge (compaction) pass.
#[derive(Debug, Clone, Copy, Default)]
pub struct MergeReport {
    /// Number of segments before compaction (always 1 for single File).
    pub segments_before: u64,
    /// Number of segments after compaction (always 1 for single File).
    pub segments_after: u64,
    /// Estimated bytes saved by compaction.
    pub saved_bytes: u64,
    /// Duration of the merge pass in milliseconds.
    pub duration_ms: u64,
    /// Whether the pass completed successfully.
    pub success: bool,
}

/// Report from a single LSM level compaction pass.
#[derive(Debug, Clone, Copy, Default)]
pub struct LsmReport {
    /// Which level was compacted (0 = L0 hot, 1 = L1 warm, 2 = L2 cold, 3 = L3 archive).
    pub level: u8,
    /// Number of nodes promoted to the next level.
    pub nodes_promoted: u64,
    /// Bytes freed from the source level.
    pub reclaimed_bytes: u64,
    /// Duration of the compaction pass in milliseconds.
    pub duration_ms: u64,
    /// Whether the pass completed successfully.
    pub success: bool,
}

/// Report from a complete [`PipelineMode`] run.
#[derive(Debug, Clone, Default)]
pub struct PipelineReport {
    /// Vacuum report, if that phase was executed.
    pub vacuum: Option<VacuumReport>,
    /// Merge report, if that phase was executed.
    pub merge: Option<MergeReport>,
    /// LSM compaction reports, one per compacted level.
    pub lsm: Option<Vec<LsmReport>>,
    /// Index rebuild report, if that phase was executed.
    pub index: Option<IndexRebuildReport>,
    /// FreshHNSW report, if that phase was executed.
    pub fresh_hnsw: Option<FreshHnswReport>,
    /// Total wall-clock duration of the pipeline.
    pub total_duration_ms: u64,
    /// Whether all executed phases succeeded.
    pub success: bool,
}

/// Configuration for the segment optimizer pipeline.
///
/// Controls automatic vacuum, merge, and reindex behaviour.
#[derive(Debug, Clone, Copy)]
pub struct SegmentOptimizerConfig {
    /// Master switch for the optimizer (default: true).
    pub enabled: bool,
    /// Tombstone fraction (as a percentage) that triggers vacuum (default: 15.0).
    pub vacuum_threshold_pct: f32,
    /// How often to auto-run the pipeline in seconds (default: 3600).
    pub auto_run_interval_secs: u64,
    /// Maximum wall-clock duration for one pipeline run (default: 300).
    pub max_pipeline_duration_secs: u64,
    /// Per-level LSM tree compaction and sizing configuration.
    pub lsm: crate::lsm::LsmConfig,
}

impl Default for SegmentOptimizerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            vacuum_threshold_pct: 15.0,
            auto_run_interval_secs: 3600,
            max_pipeline_duration_secs: 300,
            lsm: crate::lsm::LsmConfig::default(),
        }
    }
}

/// Report returned by explicit ANN index rebuild operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexRebuildReport {
    /// Total number of nodes scanned during rebuild.
    pub scanned_nodes: u64,
    /// Number of nodes with valid vectors added to the new index.
    pub indexed_vectors: u64,
    /// Number of tombstone (deleted) nodes skipped.
    pub skipped_tombstones: u64,
    /// Total rebuild duration in milliseconds.
    pub duration_ms: u64,
    /// File path where the rebuilt index was persisted.
    pub index_path: PathBuf,
    /// Whether the rebuild completed successfully.
    pub success: bool,
}

/// Persistence state: the on-disk artefacts and their live handles.
///
/// Extracted from `StorageEngine` (FIND-1057, Phase 1) so the persistence
/// lifecycle is one cohesive sub-struct instead of four fields mixed with
/// locks, indexes and runtime governors. Field visibility stays
/// `pub(crate)`: intra-crate access is direct (zero-cost), the public
/// surface keeps its accessor methods on [`StorageEngine`].
pub(crate) struct PersistenceState {
    /// Path to the data directory.
    ///
    /// FIND-656: `pub(crate)` — was `pub`; external readers use
    /// [`StorageEngine::data_dir`].
    pub(crate) data_dir: PathBuf,
    /// Vector store files for persistent node vector data — one per LSM level.
    /// Index 0 = L0 (hot), 1 = L1 (warm), 2 = L2 (cold).
    /// All new writes go to index 0. Reads use unpack_offset() to select the correct file.
    ///
    /// FIND-655: `pub(crate)` — a `write()` guard on these files bypasses
    /// `insert_lock` while `create_snapshot` mirrors `data_dir`. External
    /// readers use [`StorageEngine::vector_store_read`]; mutation only from
    /// engine code inside the write barrier.
    pub(crate) vector_store: Vec<RwLock<File>>,
    /// Multi-level LSM segment registry tracking level metadata.
    // Reason: accessed by compaction and LSM tiering routines; kept on engine struct for lifecycle ownership.
    #[allow(dead_code)]
    pub(crate) segment_registry: SegmentRegistry,
    /// Sharded write-ahead log for crash durability with reduced mutex contention.
    pub(crate) wal: Option<std::sync::Arc<crate::wal_sharded::ShardedWal>>,
    /// Active filesystem snapshot pins blocking online WAL segment purge (FIND-1176).
    pub(crate) active_snapshot_pins: Arc<AtomicUsize>,
}

/// RAII pin preventing online WAL segment purge while a snapshot is active (FIND-1176).
pub(crate) struct WalSnapshotPin(Arc<AtomicUsize>);

impl Drop for WalSnapshotPin {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Release);
    }
}

impl StorageEngine {
    /// Acquire a pin preventing rotated WAL segments from being purged until
    /// the returned guard is dropped (FIND-1176).
    pub(crate) fn pin_wal_for_snapshot(&self) -> WalSnapshotPin {
        self.persistence
            .active_snapshot_pins
            .fetch_add(1, Ordering::AcqRel);
        WalSnapshotPin(Arc::clone(&self.persistence.active_snapshot_pins))
    }
}

/// Secondary indexes kept in sync with the KV backend.
///
/// Extracted from `StorageEngine` (FIND-1057, Phase 2): the HNSW handle and its
/// pending mutation batch, the scalar/edge indexes, the edge-label interner and
/// the blind-tag key are one cohesive index sub-struct. Lock discipline is
/// unchanged: `insert_lock` (still on the engine) serializes mutations, and the
/// documented global order names these fields as members of its inner set
/// (`.opencode/rules/concurrency-async.md` R-8).
pub(crate) struct SecondaryIndexes {
    /// Thread-safe HNSW index behind the cycle-breaking handle (F3X: ADR-042).
    /// Boxed because `Arc` requires `Sized` for arc-swap's `RefCnt`.
    ///
    /// FIND-655: `pub(crate)`, not `pub` — a public field let any downstream
    /// crate `load()` the live `dyn IndexPort` and call graph mutators
    /// (`add_node`/`remove_node`/`set_entry_point`/`repair_orphan_links`)
    /// without `insert_lock`, mutating the index while `create_snapshot`
    /// mirrors `vector_index.bin` (the FIND-651 quiesce barrier). External
    /// readers go through [`StorageEngine::vec_index`], which returns the
    /// read-only [`IndexReader`] facade; every mutating path stays behind
    /// engine wrappers (`insert`/`delete`/`vacuum`/`fresh_hnsw`) that hold
    /// `insert_lock`.
    pub(crate) hnsw: ArcSwap<Box<dyn IndexPort>>,
    /// Pending HNSW mutations awaiting batch flush under a single
    /// `insert_lock` acquisition (Rayon micro-batching, P1).
    pub(crate) pending_hnsw_batch: parking_lot::Mutex<Vec<PendingHnswOp>>,
    /// Global edge index for referential integrity.
    ///
    /// Tracks every directed edge `(source → target)` so that cascade delete
    /// (PERF-07) can find incoming edges when a node is removed.
    pub(crate) edge_index: Option<std::sync::Arc<crate::edge_index::EdgeIndex>>,
    /// Secondary scalar indexes.
    ///
    /// `field → value → [node_id]` hash map that turns
    /// `filter_field` from a full table scan
    /// into an O(1) lookup (PERF-08).
    pub(crate) scalar_index: Option<std::sync::Arc<crate::scalar_index::ScalarIndex>>,
    /// Bidirectional edge label interner: String ↔ u32.
    /// Reduces per-edge label overhead from ~24-32 bytes to 4 bytes.
    pub(crate) label_intern: parking_lot::Mutex<LabelIntern>,
    /// The key of the index blind tags (`FIND-829`), resolved once at the open.
    ///
    /// It is a **correctness input**, not a tunable: a keyless tag written into
    /// a keyed index makes the record silently unreachable (the `R1` failure of
    /// `FIND-830`). Passed by reference everywhere, never cloned into a global.
    pub(crate) tag_key: crate::text_index::TagKey,
}

/// Runtime adaptive governors (memory eviction and SQ8/f32 quantization).
///
/// Extracted from `StorageEngine` (FIND-1153, following FIND-1057) so the two
/// non-lock runtime governors live in one cohesive `pub(crate)` sub-struct with
/// zero external blast radius and zero change to lock fields or lock order
/// (`.opencode/rules/concurrency-async.md` R-8).
pub(crate) struct GovernorsState {
    /// Memory governor for adaptive eviction
    pub(crate) memory_governor: Option<std::sync::Arc<crate::memory_governor::MemoryGovernor>>,
    /// Quantization governor for auto-transition f32 ↔ SQ8 (PERF-09)
    pub(crate) quantization_governor: std::sync::Arc<crate::vector::governor::QuantizationGovernor>,
}

/// Scoped read-lock wrapper over a vector-store segment implementing
/// [`VectorStoreAccess`](crate::index_port::VectorStoreAccess) (FIND-1179).
///
/// Acquired via [`StorageEngine::vector_store_access`]; lets HNSW search
/// take the segment's read guard per candidate batch rather than across the
/// entire graph traversal, reducing writer starvation without copying mmap
/// vectors (`FIND-598`).
pub struct LockedVectorStore<'a>(pub(crate) &'a RwLock<File>);

impl crate::index_port::VectorStoreAccess for LockedVectorStore<'_> {
    #[inline]
    fn with_store(&self, f: &mut dyn FnMut(&dyn crate::index_port::VectorStoreRef)) {
        let guard = self.0.read();
        f(&*guard);
    }
}

/// Central storage facade coordinating the KV backend, HNSW index, vector store, and WAL.
pub struct StorageEngine {
    /// Abstract KV backend. No RocksDB types leak through this field.
    pub(crate) backend: Arc<dyn StorageBackend>,
    /// Engine configuration including backend kind, memory limits, and sync mode.
    ///
    /// FIND-656: `pub(crate)` — was `pub`; external readers use
    /// [`Self::config`]/[`Self::config_mut`].
    pub(crate) config: Config,
    /// If true, all mutating operations must be rejected.
    ///
    /// FIND-656: `pub(crate)` — was `pub`; external readers use
    /// [`Self::is_read_only`].
    pub(crate) read_only: bool,
    /// Serializes insert/refresh operations to avoid bidirectional
    /// neighbor update races. Searches acquire hnsw.read() freely.
    ///
    /// FIND-651: this is also THE quiesce barrier — `create_snapshot` holds it
    /// across its whole data+backend mirror, so every path that mutates a
    /// mirrored file must run under it. Lock order (outermost → innermost):
    /// `insert_lock` → {`pending_hnsw_batch`, `vector_store[i]` write,
    /// WAL shard locks, backend-internal locks, `cache.volatile`,
    /// scalar/edge index internals}. `label_intern` → `insert_lock`
    /// (`intern_label` persists under `label_intern`; nothing acquires
    /// `label_intern` while holding `insert_lock`). Leaf locks
    /// (`cardinality_stats`, scalar/edge index, `volatile`) are sometimes
    /// taken inside `insert_lock` sections but are never held while acquiring
    /// `insert_lock` — that is the invariant that keeps the order acyclic.
    pub(crate) insert_lock: FairMutex<()>,
    /// SDK-layer write/purge serialization lock (DUR-03 r3), owned by the
    /// engine so every `Embedded` wrapper over this handle shares it.
    ///
    /// FIND-651 (breach 2): `Embedded::from_engine` previously built a fresh
    /// `purge_lock` per wrapper, so two `Embedded` handles over the same
    /// engine — e.g. the server's `state.db` plus any second wrapper — ran
    /// concurrent `purge_expired` / purge-on-write read-modify-writes on the
    /// same underlying data (double text-index df decrement). Sharing this
    /// `Arc` makes the lock per-engine, not per-handle.
    ///
    /// Leaf lock: taken only by SDK code (`sdk::api::memory`); engine paths
    /// never acquire it, so it cannot enter the `insert_lock` order cycle.
    pub(crate) sdk_purge_lock: Arc<RwLock<()>>,
    /// SDK-layer `supersede` read-modify-write serialization (REVIEW-13),
    /// owned by the engine so every `Embedded` wrapper over this handle
    /// shares it (FIND-661 — same cross-wrapper race class as FIND-651
    /// breach 2): a per-wrapper lock let two handles supersede the same
    /// record concurrently and double-mark it.
    ///
    /// Leaf lock: taken only by SDK code (`sdk::api::memory`); engine paths
    /// never acquire it, so it cannot enter the `insert_lock` order cycle.
    pub(crate) sdk_supersede_lock: Arc<parking_lot::Mutex<()>>,
    /// SDK-layer `merge_record` read-decide-write serialization (MEMG-05),
    /// engine-owned so every `Embedded` wrapper over this handle shares it
    /// (FIND-661). Leaf lock: only SDK code acquires it — outside the
    /// `insert_lock` order.
    pub(crate) sdk_merge_lock: Arc<parking_lot::Mutex<()>>,
    /// SDK-layer thread message read-modify-write serialization (FIND-599),
    /// engine-owned so every `Embedded` wrapper AND every
    /// [`crate::agentic::thread::ThreadStore`] over this handle shares it
    /// (FIND-661). Leaf lock: only store/SDK code acquires it — outside the
    /// `insert_lock` order.
    pub(crate) sdk_thread_message_lock: Arc<parking_lot::Mutex<()>>,
    /// SDK-layer thread-index read-modify-write serialization (FIND-600),
    /// engine-owned so every `Embedded` wrapper AND every
    /// [`crate::agentic::thread::ThreadStore`] over this handle shares it
    /// (FIND-661). Leaf lock: only store/SDK code acquires it — outside the
    /// `insert_lock` order.
    pub(crate) sdk_thread_index_lock: Arc<parking_lot::Mutex<()>>,
    /// SDK-layer skill optimistic-lock check+commit serialization
    /// (FIND-605), engine-owned so every `Embedded` wrapper AND every
    /// [`crate::skills::SkillStore`] over this handle shares it (FIND-661):
    /// a per-store lock let `SkillStore::new(engine)` (the MCP path) race
    /// an `Embedded`-built store on the same `(owner, name)` head.
    /// Leaf lock: only store/SDK code acquires it — outside the
    /// `insert_lock` order.
    pub(crate) sdk_skill_write_lock: Arc<parking_lot::Mutex<()>>,
    /// SDK-layer FastGate dedup state, engine-owned so every `Embedded`
    /// wrapper over this handle shares it (FIND-661). The filter dedups
    /// **data** (record ids / content hashes), not handles: two wrappers
    /// with independent filters let a duplicate written through the second
    /// handle evade detection. Sharing is semantically safe — marks are
    /// monotone and the false-positive rate is bounded by distinct items,
    /// which live in the engine either way. `Embedded::with_dedup_filter`
    /// still overrides per handle.
    pub(crate) sdk_dedup_filter: Arc<crate::utils::duplicate_prevention::DuplicatePreventionFilter>,
    /// Cache layer: volatile hot-node map, BM25 text caches,
    /// cardinality stats and predictive warmer (C2S3b, SRP).
    /// Pure state lives in [`cache::CacheLayer`]; the engine only
    /// orchestrates around it. Call sites use `self.cache.*`.
    pub(crate) cache: cache::CacheLayer,
    /// Monotonic timestamp (ms since epoch) of the last query activity.
    pub last_query_timestamp: AtomicU64,
    /// Transaction bookkeeping: id counter, active set, write buffers.
    /// Pure state lives in [`TxnManager`]; the engine only orchestrates
    /// WAL + store application around it (C2S3, SRP).
    pub(crate) txn: TxnManager,
    /// Flag signalling emergency maintenance (e.g. cache pressure).
    pub emergency_maintenance_trigger: AtomicBool,
    /// Persistence state: data directory, vector-store segments, LSM segment
    /// registry and the sharded WAL (FIND-1057, Phase 1).
    pub(crate) persistence: PersistenceState,
    /// Secondary indexes: HNSW handle + pending batch, scalar/edge indexes,
    /// label interner and the blind-tag key (FIND-1057, Phase 2).
    pub(crate) indexes: SecondaryIndexes,
    /// Adaptive runtime governors: memory eviction and quantization (FIND-1153).
    pub(crate) governors: GovernorsState,
    /// File handle for multi-process isolation lock
    pub(crate) _lock_file: Option<StdFile>,
    /// Ref-counted process crypto registration guard (FIND-635): purges
    /// `PROCESS_KEYS` and `DETECTED_MODES` when the last engine handle for
    /// this storage root closes/drops.
    #[cfg(feature = "encryption")]
    pub(crate) _crypto_guard: Option<crate::crypto::ProcessCryptoGuard>,
}

// ─── Internal helpers used across sub-modules ──────────────────

impl StorageEngine {
    /// Return the IndexCoordinator facade for HNSW index and pending batch operations.
    ///
    /// FIND-655: `pub(crate)` — the coordinator exposes mutating methods
    /// (`add_node`/`remove_node`/`set_entry_point`/`load_index`) that bypass
    /// `insert_lock` by design; callers run inside engine lock sections.
    #[inline]
    pub(crate) fn index_coordinator(&self) -> IndexCoordinator<'_> {
        IndexCoordinator::new(&self.indexes.hnsw, &self.indexes.pending_hnsw_batch)
    }

    /// The engine's resolved configuration (read-only view).
    ///
    /// FIND-656: replaces the `pub config` field — the field is now
    /// `pub(crate)` so the surface is a deliberate accessor.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The key of the index blind tags (`FIND-829`) — `Unkeyed` for a plaintext
    /// database, `Blind` when the backend is encrypted.
    #[inline]
    pub(crate) fn tag_key(&self) -> &crate::text_index::TagKey {
        &self.indexes.tag_key
    }

    /// Mutable access to the engine's configuration.
    ///
    /// FIND-656: preserves the mutation capability the `pub config` field
    /// gave (tests/tools flip flags like `read_only` post-open — the SDK
    /// re-reads `engine.config` when cloning `Embedded` handles, so the
    /// flip gates subsequent operations).
    pub fn config_mut(&mut self) -> &mut Config {
        &mut self.config
    }

    /// Path to the data directory (`<storage_path>/data`; empty for pure
    /// in-memory engines).
    ///
    /// FIND-656: replaces the `pub data_dir` field.
    #[inline]
    pub fn data_dir(&self) -> &std::path::Path {
        &self.persistence.data_dir
    }

    /// Whether the engine was opened read-only (EGO-09).
    ///
    /// FIND-656: replaces the `pub read_only` field. Effective flag: the
    /// open-time physical flag OR `config_mut().read_only` flipped post-open
    /// (tests/tools toggle it — config_mut is the documented channel).
    pub fn is_read_only(&self) -> bool {
        self.read_only || self.config.read_only
    }

    /// Read-only access to a vector store file for external consumers
    /// (diagnostics, tests, benches). FIND-655: exposes only `read()` —
    /// The mutation bypass is closed by non-escape, not visibility:
    /// `vfile::File::file` (the raw `StdFile` handle, which
    /// `Write for &StdFile`/`set_len` could mutate without `insert_lock`)
    /// is `pub(crate)`, and only read-guards ever leave the engine, so no
    /// `&mut File` can reach `write_header`/`grow_to`/`mmap_bytes_mut`
    /// from outside the crate.
    ///
    /// ```compile_fail
    /// use std::io::Write;
    /// use vantadb::storage::StorageEngine;
    ///
    /// let engine = StorageEngine::open_with_config(":memory:", None).unwrap();
    /// let guard = engine.vector_store_read(0);
    /// if let Some(mut f) = guard.file.as_ref() {
    ///     let _ = f.write_all(b"bypass");
    /// }
    /// ```
    #[inline]
    pub fn vector_store_read(&self, level: usize) -> parking_lot::RwLockReadGuard<'_, File> {
        self.persistence
            .vector_store
            .get(level)
            .unwrap_or_else(|| {
                panic!(
                    "vector_store_read: level {level} out of range                      ({} segments)",
                    self.persistence.vector_store.len()
                )
            })
            .read()
    }

    /// Return a scoped [`LockedVectorStore`] handle for `level` so HNSW search
    /// acquires the segment's read guard per candidate batch instead of across
    /// the entire traversal (FIND-1179).
    #[inline]
    pub fn vector_store_access(&self, level: usize) -> LockedVectorStore<'_> {
        let lock = self.persistence.vector_store.get(level).unwrap_or_else(|| {
            panic!(
                "vector_store_access: level {level} out of range ({} segments)",
                self.persistence.vector_store.len()
            )
        });
        LockedVectorStore(lock)
    }

    /// Return the VectorStoreService facade for multi-level vector store and segment registry.
    ///
    /// FIND-655: `pub(crate)` — the service exposes `vstore0()` write guards
    /// plus `write_node_l0`/`set_tombstone_at_packed_offset`, all of which
    /// bypass `insert_lock` during snapshot mirroring.
    #[inline]
    pub(crate) fn vector_store_service(&self) -> VectorStoreService<'_> {
        VectorStoreService::new(
            &self.persistence.vector_store,
            &self.persistence.segment_registry,
        )
    }

    /// Return the WalCoordinator facade for write-ahead log operations.
    ///
    /// FIND-655: `pub(crate)` — `append`/`batch_append`/`rotate_all` mutate
    /// the WAL mirrored under `insert_lock`, desyncing `checkpoint_seq`.
    #[inline]
    pub(crate) fn wal_coordinator(&self) -> WalCoordinator<'_> {
        WalCoordinator::new(self.persistence.wal.as_ref())
    }

    /// Replay a single write operation during WAL recovery.
    /// Writes to L0 (always) and packs the segment_id into the offset.
    fn replay_write_node(
        vector_store: &[RwLock<File>],
        hnsw: &dyn IndexPort,
        backend: &dyn StorageBackend,
        node_id: u128,
        node: &UnifiedNode,
    ) -> Result<()> {
        use crate::backend::BackendPartition;
        use crate::storage::ops::NodeMetadata;

        let (_local_off, packed) = VectorStoreService::write_node_l0_slice(vector_store, node)?;
        hnsw.add_node(node_id, node.bitset.clone(), node.vector.clone(), packed)?;
        let key = node.id.to_le_bytes();
        let metadata = NodeMetadata {
            relational: node.relational.clone(),
            edges: node.edges.clone(),
            created_by_txn: 0, // recovery is pre-MVCC
            deleted_by_txn: None,
        };
        let metadata_val =
            postcard::to_allocvec(&metadata).map_err(crate::error::Error::serialization)?;
        backend.put(BackendPartition::Default, &key, &metadata_val)?;
        Ok(())
    }
}

// ─── Label Interning ───────────────────────────────────────

/// InternalMetadata key for the persisted edge label interner (NOT-01 / FIND-609).
pub const LABEL_INTERN_KEY: &[u8] = b"__vanta_label_intern";

impl StorageEngine {
    /// Intern a label string, returning a stable u32 ID.
    /// Creates a new entry if the label hasn't been seen before.
    /// Persists updated state to `BackendPartition::InternalMetadata` (NOT-01 / FIND-609).
    pub fn intern_label(&self, label: &str) -> u32 {
        let mut intern = self.indexes.label_intern.lock();
        let prev_len = intern.len();
        let id = intern.intern(label);
        if intern.len() > prev_len && !self.is_read_only() {
            if let Ok(bytes) = intern.to_bytes() {
                if let Err(e) = self.put_to_partition(
                    crate::backend::BackendPartition::InternalMetadata,
                    LABEL_INTERN_KEY,
                    &bytes,
                ) {
                    tracing::warn!(error = %e, "failed to persist label intern state");
                }
            }
        }
        id
    }

    /// Resolve a label_id back to its string, if known.
    pub fn resolve_label(&self, id: u32) -> Option<String> {
        self.indexes
            .label_intern
            .lock()
            .resolve(id)
            .map(|s| s.to_string())
    }

    /// Resolve a batch of label ids in a **single** `label_intern`
    /// acquisition (GR-02 / FIND-607), returning a `id → label` snapshot
    /// for the ids that resolve.
    ///
    /// Unknown ids are omitted: databases written before NOT-01 persisted
    /// the interner can hold edges whose label ids no longer resolve —
    /// that is degraded data, not an I/O error, so callers decide whether
    /// to skip or degrade.
    ///
    /// Regla 8: `label_intern` sits outside the `insert_lock` order
    /// (`intern_label` persists under it); callers MUST NOT hold
    /// `insert_lock`, `label_intern`, or any storage/index guard when
    /// calling this — take the snapshot before/after those sections.
    pub(crate) fn resolve_labels(
        &self,
        ids: &std::collections::HashSet<u32>,
    ) -> std::collections::HashMap<u32, String> {
        let intern = self.indexes.label_intern.lock();
        ids.iter()
            .filter_map(|&id| intern.resolve(id).map(|s| (id, s.to_string())))
            .collect()
    }

    /// Convert a `UnifiedNode` to an SDK `NodeRecord`, resolving edge labels.
    pub fn node_to_record(&self, node: crate::node::UnifiedNode) -> crate::sdk::NodeRecord {
        crate::sdk::serialization::graph_types::unified_to_record(
            node,
            &self.indexes.label_intern.lock(),
        )
    }
}

// ─── VecIndex accessor ─────────────────────────────────────

impl StorageEngine {
    /// Return a read-only view of the live vector index (FIND-655).
    ///
    /// The returned [`IndexReader`] pins the current index snapshot (same
    /// lease semantics as an `arc_swap::Guard`) and exposes only the read
    /// surface of [`IndexPort`], so callers invoke trait methods without
    /// binding to the concrete index type (F3X: ADR-042) and can never
    /// bypass the `insert_lock` quiesce barrier (FIND-651) with a mutating
    /// call. Crate-internal mutation paths use `self.indexes.hnsw` directly under
    /// the lock.
    #[inline]
    pub fn vec_index(&self) -> IndexReader {
        IndexReader::new(self.indexes.hnsw.load())
    }
}

// ─── Scalar index (MOD-04: TTL purge candidates) ───────────

impl StorageEngine {
    /// Look up node IDs whose integer value for `field` is `<= max`.
    ///
    /// Selects TTL-expired candidates (`expires_at_ms <= now`) from the
    /// maintained scalar index so `purge_expired` avoids a full O(N) scan.
    /// Falls back to an empty set if the index is not present.
    pub(crate) fn scalar_lookup_int_le(&self, field: &str, max: i64) -> Vec<u128> {
        match &self.indexes.scalar_index {
            Some(si) => si.lookup_int_le(field, max),
            None => Vec::new(),
        }
    }

    /// Rebuild the scalar index from backend metadata (relational fields).
    ///
    /// Called at open/reopen and by `rebuild_index` — the index is otherwise
    /// only maintained incrementally on writes (insert/delete/vacuum), so a
    /// reopen would start with an empty index and TTL purge would miss every
    /// pre-existing expired record.
    pub(crate) fn rebuild_scalar_index(&self) -> Result<()> {
        use crate::backend::BackendPartition;
        use crate::storage::ops::{deserialize_node_payload, NodeMetadata};

        let Some(si) = &self.indexes.scalar_index else {
            return Ok(());
        };
        let entries = self.backend.scan(BackendPartition::Default)?;
        for (key, value) in entries {
            let Ok(key_arr) = <[u8; 16]>::try_from(key.as_slice()) else {
                continue;
            };
            let id = u128::from_le_bytes(key_arr);
            let Ok(metadata) = deserialize_node_payload::<NodeMetadata>(&value, "node metadata")
            else {
                continue;
            };
            for (field, fv) in &metadata.relational {
                si.insert(field, fv, id);
            }
        }
        Ok(())
    }
}

impl StorageEngine {
    /// Acquire `insert_lock` with the configured timeout (ERR-010 pattern).
    ///
    /// Native: `try_lock_for` so a contended lock fails with `Timeout` after
    /// `insert_lock_timeout_ms`. wasm32-unknown-unknown: `try_lock_for` panics
    /// (parking_lot's `to_deadline` internally computes a
    /// `std::time::Instant::now()`, unsupported on that target) — and on this
    /// single-threaded platform a timed wait could never make progress anyway:
    /// only this thread could release the lock, so a held lock means
    /// re-entrance. A plain `try_lock` is therefore both panic-free and
    /// strictly more correct there, mapping failure to the same `Timeout`.
    #[inline]
    pub(crate) fn acquire_insert_lock(&self, operation: &str) -> Result<FairMutexGuard<'_, ()>> {
        #[cfg(not(target_arch = "wasm32"))]
        let guard = self
            .insert_lock
            .try_lock_for(std::time::Duration::from_millis(
                self.config.insert_lock_timeout_ms,
            ));
        #[cfg(target_arch = "wasm32")]
        let guard = self.insert_lock.try_lock();
        guard.ok_or_else(|| crate::error::Error::Timeout {
            operation: operation.into(),
            duration_ms: self.config.insert_lock_timeout_ms,
        })
    }

    /// Whether a transaction is currently active on this engine.
    ///
    /// WIRE-06: the group-commit ingestion path must fall back to the
    /// per-record `insert()` inside a transaction — `insert()` buffers writes
    /// into the transaction write set (ERR-013) while `batch_insert_with_opts`
    /// applies directly, which would break transaction isolation.
    #[cfg(feature = "async-ingestion")]
    #[inline]
    pub(crate) fn has_active_transaction(&self) -> bool {
        self.txn.has_active()
    }
}

impl Drop for StorageEngine {
    /// Purge process crypto tables (when the last handle for this root drops)
    /// before releasing the file lock so a waiting opener cannot observe stale
    /// entries.
    fn drop(&mut self) {
        #[cfg(feature = "encryption")]
        {
            drop(self._crypto_guard.take());
        }
        #[cfg(feature = "fs2")]
        {
            if let Some(file) = &self._lock_file {
                let _ = fs2::FileExt::unlock(file);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod find_656_tests {
    use super::*;
    use crate::backend::BackendKind;
    use crate::config::Config;

    #[test]
    fn test_config_mut_read_only_stays_consistent() {
        // Case A: opened RW, flipped to read_only via config_mut().
        let mut engine = StorageEngine::open_with_config(
            ":memory:",
            Some(Config {
                backend_kind: BackendKind::InMemory,
                read_only: false,
                ..Config::default()
            }),
        )
        .expect("open writable in-memory engine");

        engine.config_mut().read_only = true;
        assert!(
            engine.is_read_only(),
            "is_read_only() must reflect config_mut().read_only = true"
        );
        assert!(
            engine.ensure_writable().is_err(),
            "ensure_writable() must reject writes after config_mut().read_only = true"
        );
        let _ = engine.intern_label("should_not_persist_ro");
        assert!(
            engine
                .get_from_partition(BackendPartition::InternalMetadata, LABEL_INTERN_KEY)
                .expect("read InternalMetadata")
                .is_none(),
            "intern_label() must not persist under config_mut().read_only = true"
        );

        // Case B: opened RO, attempt to clear read_only via config_mut().
        let mut ro_engine = StorageEngine::open_with_config(
            ":memory:",
            Some(Config {
                backend_kind: BackendKind::InMemory,
                read_only: true,
                ..Config::default()
            }),
        )
        .expect("open read-only in-memory engine");

        ro_engine.config_mut().read_only = false;
        assert!(
            ro_engine.is_read_only(),
            "engine opened read_only must remain read-only even if config_mut().read_only = false"
        );
        assert!(
            ro_engine.ensure_writable().is_err(),
            "ensure_writable() must reject writes on engine opened read_only"
        );
    }
}
