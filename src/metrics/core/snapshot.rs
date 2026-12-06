//! Metric snapshot types for runtime introspection.

use serde::Serialize;

/// Per-subsystem memory breakdown snapshot.
///
/// These values are **observational**, not accounting-grade. RSS and virtual
/// memory are OS-reported values for the current process, sampled through the
/// host's **native API first** (`GetProcessMemoryInfo` on Windows,
/// `task_info` on macOS, `/proc/self` on Linux — see
/// `core::_get_rss_virt`); `sysinfo::Process` is only the fallback when the
/// native call fails. HNSW node count and cache entries are logical counters
/// maintained by the engine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct MemoryBreakdownSnapshot {
    /// Process resident set size in bytes (OS-reported).
    pub process_rss_bytes: u64,
    /// Process virtual memory in bytes (OS-reported).
    pub process_virtual_bytes: u64,
    /// Number of nodes in the HNSW index.
    pub hnsw_nodes_count: u64,
    /// Estimated logical footprint of HNSW node/vector/edge allocations.
    pub hnsw_logical_bytes: u64,
    /// OS-reported resident bytes for mmap-backed files when available.
    pub mmap_resident_bytes: Option<u64>,
    /// Number of entries in the volatile hot-node cache.
    pub volatile_cache_entries: u64,
    /// Maximum capacity in bytes for the volatile cache.
    pub volatile_cache_cap_bytes: u64,
    /// Number of bytes allocated by jemalloc.
    pub jemalloc_allocated_bytes: Option<u64>,
    /// Number of bytes in active pages allocated by jemalloc.
    pub jemalloc_active_bytes: Option<u64>,
    /// Number of bytes dedicated to jemalloc metadata.
    pub jemalloc_metadata_bytes: Option<u64>,
    /// Number of bytes in resident pages allocated by jemalloc.
    pub jemalloc_resident_bytes: Option<u64>,
    /// Number of bytes mapped by jemalloc.
    pub jemalloc_mapped_bytes: Option<u64>,
    /// Number of bytes in retained pages by jemalloc.
    pub jemalloc_retained_bytes: Option<u64>,
}

/// Point-in-time snapshot of all operational metrics counters and latencies.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct OperationalMetricsSnapshot {
    /// Engine startup duration in milliseconds.
    pub startup_ms: u64,
    /// WAL replay duration in milliseconds.
    pub wal_replay_ms: u64,
    /// Number of records replayed from the WAL during startup.
    pub wal_records_replayed: u64,
    /// ANN index rebuild duration in milliseconds.
    pub ann_rebuild_ms: u64,
    /// Number of nodes scanned during the last ANN rebuild.
    pub ann_rebuild_scanned_nodes: u64,
    /// Derived (namespace/payload) index rebuild duration in milliseconds.
    pub derived_rebuild_ms: u64,
    /// Times the derived (namespace/payload) partition was re-materialized from
    /// the row set (`FIND-920`). A counter, not a timestamp: rewriting the state
    /// record alone does not bump it.
    pub derived_index_rebuilds: u64,
    /// Text index rebuild duration in milliseconds.
    pub text_index_rebuild_ms: u64,
    /// Times the text partition's postings were re-materialized from the row set
    /// (`FIND-920`). A counter, not a timestamp: rewriting the state record
    /// alone does not bump it.
    pub text_index_rebuilds: u64,
    /// Times the sparse partition was re-materialized from the row set
    /// (`FIND-920`). A counter, not a timestamp: rewriting the state record
    /// alone does not bump it.
    pub sparse_index_rebuilds: u64,
    /// Total text index postings written.
    pub text_postings_written: u64,
    /// Total text index repairs triggered.
    pub text_index_repairs: u64,
    /// Total BM25 lexical queries executed.
    pub text_lexical_queries: u64,
    /// Highest BM25 lexical query duration observed, in whole milliseconds
    /// (high-water mark, not a sum — `fetch_max`, `FIND-209`). `0` means **no
    /// query reached 1 ms**: the high-water mark is flattened to an integer, so
    /// a real 0.4 ms query also leaves `0` here. It does not mean "nothing was
    /// timed" — the histogram keeps the fractional part.
    pub text_lexical_query_ms: u64,
    /// Total BM25 candidates scored across all queries.
    pub text_candidates_scored: u64,
    /// Total text index consistency audits performed.
    pub text_consistency_audits: u64,
    /// Total text index consistency audits that detected drift.
    pub text_consistency_audit_failures: u64,
    /// Scored-postings cache probes that found a usable list (`FIND-121`/`FIND-668`).
    ///
    /// Hit-rate is `hits / (hits + misses)`: the only number that says whether
    /// the cache pays for itself under the active workload.
    pub text_postings_cache_hits: u64,
    /// Scored-postings cache probes that found nothing usable — either absent or
    /// stamped with a superseded generation (a write invalidates every list).
    pub text_postings_cache_misses: u64,
    /// Times a committed text-index write bumped the generation, invalidating
    /// every cached posting list (`FIND-121`).
    pub text_postings_cache_invalidations: u64,
    /// Highest hybrid query duration observed, in whole milliseconds
    /// (high-water mark, not a sum — `fetch_max`, `FIND-209`). `0` means **no
    /// query reached 1 ms**: the high-water mark is flattened to an integer, so
    /// a real 0.4 ms query also leaves `0` here. It does not mean "nothing was
    /// timed" — the histogram keeps the fractional part.
    pub hybrid_query_ms: u64,
    /// Total unique candidates fused across all hybrid queries.
    pub hybrid_candidates_fused: u64,
    /// Total queries planned as hybrid (text+vector).
    pub planner_hybrid_queries: u64,
    /// Total queries planned as text-only.
    pub planner_text_only_queries: u64,
    /// Total queries planned as vector-only.
    pub planner_vector_only_queries: u64,
    /// Total memory searches routed to the flat index backend (OLD-21).
    pub index_routing_flat: u64,
    /// Total memory searches routed to the IVF backend (OLD-21).
    pub index_routing_ivf: u64,
    /// Total memory searches routed to the HNSW backend (or DiskANN/SCANN) (OLD-21).
    pub index_routing_hnsw: u64,
    /// Total records exported.
    pub records_exported: u64,
    /// Total records imported.
    pub records_imported: u64,
    /// Total import errors encountered.
    pub import_errors: u64,
    /// Total derived index prefix scans performed.
    pub derived_prefix_scans: u64,
    /// Total fallbacks to full scan when derived index was absent.
    pub derived_full_scan_fallbacks: u64,
    /// Total nodes evicted from hot cache to cold tier.
    pub evictions_total: u64,
    /// Total nodes scanned across all eviction cycles.
    pub eviction_scanned_total: u64,
    /// Total eviction cycles executed.
    pub eviction_cycles_total: u64,
    /// Total bytes freed by eviction.
    pub eviction_bytes_total: u64,
    /// Total nodes quantized from f32 → SQ8.
    pub quantized_nodes_total: u64,
    /// Total nodes promoted from SQ8 → f32.
    pub promoted_nodes_total: u64,
    /// Current number of SQ8-quantized nodes.
    pub current_quantized_nodes: u64,
    /// L1 extraction latency in milliseconds (last observed; Vanta memory engine metric-tracking-l1).
    pub l1_extraction_latency_ms: u64,
    /// L1 dedup latency in milliseconds (last observed).
    pub l1_dedup_latency_ms: u64,
    /// L2 extraction latency in milliseconds (last observed; Vanta memory engine metric-tracking-l2).
    pub l2_extraction_latency_ms: u64,
    /// L2 LLM call duration in milliseconds (last observed).
    pub l2_llm_duration_ms: u64,
    /// L3 generation latency in milliseconds (last observed; Vanta memory engine metric-tracking-l3).
    pub l3_generation_latency_ms: u64,
    /// Persona context length (in tokens/entries) before L3 update.
    pub persona_length_before: u64,
    /// Persona context length (in tokens/entries) after L3 update.
    pub persona_length_after: u64,
    /// Persona drift ratio scaled by 10_000 (basis points; 10_000 == 1.0 == 100% drift).
    pub persona_drift_ratio: u64,
    /// Total recall (hybrid) queries that produced at least one hit.
    pub recall_hit_count: u64,
    /// Best recall hit score scaled by 10_000 (basis points; 10_000 == 1.0).
    pub recall_top_score: u64,
    /// Recall query latency in milliseconds (last observed; Vanta memory engine metric-tracking-recall).
    pub recall_latency_ms: u64,
    /// Recall strategy code used by the last query: 0=skipped, 1=keyword, 2=embedding, 3=hybrid.
    pub recall_strategy: u64,
    /// Offload (memory compaction) latency in milliseconds (last observed).
    pub offload_latency_ms: u64,
    /// Total filtered vector queries executed (TEC-04).
    pub total_filtered_vector_queries: u64,
    /// Total brute-force fallback queries executed when ANN yielded no matches (TEC-04).
    pub brute_fallback_queries: u64,
    /// Warm ids the co-access warmer handed to the read path (`FIND-939`).
    ///
    /// The denominator of `cache_warmer_prefetch_hits`: each attempt is one
    /// `get()` materialization the warmer caused. A hit count with no
    /// denominator cannot say whether the warmer pays — only that it landed.
    pub cache_warmer_prefetch_attempts: u64,
    /// Warm ids the read path materialized and inserted into the volatile cache
    /// because the co-access warmer suggested them (`FIND-939`).
    ///
    /// A placement, not a re-read. `hits == attempts` is FIND-935's finding read
    /// off production numbers: the warmer moves the work (+66.8% p50 with it on)
    /// rather than removing it.
    pub cache_warmer_prefetch_hits: u64,
    /// Per-subsystem memory breakdown at snapshot time.
    pub memory: MemoryBreakdownSnapshot,
}
