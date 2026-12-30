#![cfg_attr(target_arch = "wasm32", no_main)]
#![warn(missing_docs)]
// ERR-CORE-02: keep clippy deny on prod code; tests may `unwrap`/`expect`
// freely (same pattern as the root crate's `src/lib.rs`).
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! WASM bindings for the VantaDB embedded vector database.
//!
//! This crate provides JavaScript-accessible types and functions via `wasm_bindgen`,
//! exposing VantaDB's core operations (put, get, delete, search, graph traversal, etc.)
//! to WebAssembly targets. It also includes an optional OPFS persistence layer and
//! a SIMD-accelerated cosine distance helper.
//!
//! ## Panic policy (FIND-1140)
//!
//! On `wasm32-unknown-unknown`, Rust panics do **not** unwind (default panic strategy
//! traps via the WASM `unreachable` instruction; `std::panic::catch_unwind` cannot
//! recover a panicked call). Therefore:
//!
//! - Expected failures MUST cross the FFI boundary as `Err(JsValue)` via `to_js_err`
//!   (production code avoids `panic!`, `unwrap()`, `expect()`, and `unreachable!`).
//! - An unexpected panic logs its message and stack via
//!   `console_error_panic_hook::set_once()` (installed in `init()`) and then traps,
//!   surfacing in JavaScript as a catchable `WebAssembly.RuntimeError`.
//! - Because no Rust destructors run on a trap, callers MUST treat the WASM instance
//!   as poisoned after catching a `RuntimeError` and recreate it rather than continuing
//!   to invoke methods on the existing `Client`.
//! - See `docs/user/operations/OBSERVABILITY.md` §6 for the full boundary matrix and
//!   the fuzzing evaluation decision.

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Global counter of NaN/Inf→0.0 sanitizations applied to outgoing WASM data.
///
/// WSM-12 (research-vantadb-wasm-20260825 H-15): Float32Array / JSON cannot
/// represent NaN or Infinity, so the WASM glue coerces them silently. This
/// counter makes the silent data alteration observable via
/// `operational_metrics().nan_sanitization_count`. Accumulated (not reset) so
/// the value reflects the lifetime of the WASM instance.
static NAN_SANITIZATION_COUNT: AtomicU64 = AtomicU64::new(0);

/// Increment the sanitization counter by `n` (typically 1, but vector coercion
/// passes the count of replaced elements in a single call).
#[inline]
fn record_nan_sanitization(n: u64) {
    NAN_SANITIZATION_COUNT.fetch_add(n, Ordering::Relaxed);
}

/// Global counter of metadata serializations that silently failed and were
/// dropped from the outgoing JS record.
///
/// WSM-11 (research-vantadb-wasm-20260825 H-14): `memory_record_to_js`
/// used `if let Ok(meta) = serde_wasm_bindgen::to_value(&rec.metadata)` —
/// on serialization failure the record was returned **without** metadata and
/// without any signal, a silent data-loss path. This counter makes the loss
/// observable via `operational_metrics().metadata_drop_count`. Accumulated
/// (not reset) so the value reflects the lifetime of the WASM instance.
static METADATA_DROP_COUNT: AtomicU64 = AtomicU64::new(0);

/// Increment the metadata-drop counter by `n` (always 1 per dropped record).
#[inline]
fn record_metadata_drop(n: u64) {
    METADATA_DROP_COUNT.fetch_add(n, Ordering::Relaxed);
}
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};
use vantadb::config::Config;
use vantadb::graph::TraversalDirection;
// EGO-15: `max_degree_per_node` / `min_edge_weight` are core pipeline settings.
use vantadb::graphrag::pipeline::GraphRagPipeline;
use vantadb::sdk::*;
use vantadb::{BackendKind, Error, SparseVector, MAX_BATCH_SIZE, MAX_F32_VEC_LEN, MAX_K};
// Durability gate + ERR-022 clamp policy: shared std-only leaf (WIRE-07).
use vantadb_ffi_core::{OpGate, OpGuard, VantaErrorCode};
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
mod web_sys {
    pub mod console {
        use wasm_bindgen::prelude::*;
        #[wasm_bindgen]
        extern "C" {
            #[wasm_bindgen(js_namespace = console, js_name = warn)]
            pub fn warn_1(s: &JsValue);
        }
    }
}

/// Clamp `top_k`/`k` to [`MAX_K`], warning via `console.warn` when the caller
/// requested more than the cap so silent truncation is observable (ERR-022).
fn clamp_top_k_warn(requested: usize) -> usize {
    let (effective, was_clamped) = vantadb_ffi_core::clamp_top_k(requested, MAX_K);
    if was_clamped {
        #[cfg(target_arch = "wasm32")]
        {
            let msg =
                format!("top_k={requested} exceeds MAX_K={MAX_K}; clamping to {MAX_K} (ERR-022)");
            web_sys::console::warn_1(&JsValue::from_str(&msg));
        }
    }
    effective
}

mod opfs;
/// OPFS file handle abstraction wrapping a JS `FileSystemFileHandle`.
pub use opfs::OpfsFile;
/// OPFS-based storage for persisting VantaDB state in the browser.
pub use opfs::OpfsStorage;
/// Quota-exceeded error wrapper carrying optional [`QuotaInfo`].
pub use opfs::QuotaExceededError;
/// Storage usage and quota snapshot returned by `navigator.storage.estimate()`.
pub use opfs::QuotaInfo;
/// Result status returned by `navigator.storage.persist()` / `persisted()`.
pub use opfs::StoragePersistStatus;

/// Request persistent (eviction-resistant) origin storage via
/// `navigator.storage.persist()`.
///
/// Resolves to `"granted"`, `"denied"`, or `"unsupported"` (never panics when
/// `navigator.storage` or `persist()` is unavailable, e.g. Node.js or older
/// Safari).
#[wasm_bindgen]
pub async fn request_storage_persist() -> Result<String, JsValue> {
    Ok(OpfsStorage::request_persist().await?.as_str().to_string())
}

/// Query whether origin storage is currently persistent via
/// `navigator.storage.persisted()`.
///
/// Resolves to `"granted"`, `"denied"`, or `"unsupported"` (never panics when
/// `navigator.storage` or `persisted()` is unavailable).
#[wasm_bindgen]
pub async fn is_storage_persisted() -> Result<String, JsValue> {
    Ok(OpfsStorage::is_persisted().await?.as_str().to_string())
}

mod idb;
/// IndexedDB-based storage for browsers without OPFS support.
pub use idb::IdbStorage;

/// Web Worker bridge for offloading OPFS I/O to a dedicated thread.
///
/// Provides `OpfsWorkerProxy` for main-thread communication with a
/// background worker that handles all `opfs::OpfsStorage` operations.
#[cfg(feature = "opfs")]
pub mod worker;

// FFI guards (`MAX_F32_VEC_LEN`, `MAX_BATCH_SIZE`, `MAX_K`) now live in core
// (`vantadb::config`) — single source of truth across transports (WSM-09).

/// Minimal WASM-friendly config that maps to Config
#[derive(Deserialize)]
#[serde(default)]
struct WasmConfig {
    storage_path: String,
    read_only: bool,
    rss_threshold: f64,
    memory_limit: Option<u64>,
}

impl Default for WasmConfig {
    fn default() -> Self {
        Self {
            storage_path: "vantadb_data".to_string(),
            read_only: false,
            rss_threshold: 0.80,
            memory_limit: None,
        }
    }
}

fn build_config(wasm: WasmConfig) -> Config {
    Config {
        storage_path: wasm.storage_path,
        read_only: wasm.read_only,
        rss_threshold: wasm.rss_threshold,
        memory_limit: wasm.memory_limit,
        backend_kind: BackendKind::InMemory,
        ..Config::default()
    }
}

/// Serializable wrapper for core `MemoryInput` (WASM serde shape)
#[derive(Serialize, Deserialize)]
struct WasmMemoryInput {
    namespace: String,
    key: String,
    payload: String,
    #[serde(default)]
    metadata: MemoryMetadata,
    #[serde(skip_serializing_if = "Option::is_none")]
    vector: Option<Vec<f32>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_sparse_vector"
    )]
    sparse_vector: Option<SparseVector>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ttl_ms: Option<u64>,
}

/// serde adapter for `sparse_vector`: plain JS objects always carry string
/// keys, and serde-wasm-bindgen — unlike serde_json — does not coerce them to
/// the core's `BTreeMap<u32, f32>`. Accept numeric-string keys so the
/// documented `Record<number, number>` SDK shape round-trips.
fn deserialize_sparse_vector<'de, D>(deserializer: D) -> Result<Option<SparseVector>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error as _;
    let raw: Option<std::collections::BTreeMap<String, f32>> =
        serde::Deserialize::deserialize(deserializer)?;
    let Some(raw) = raw else { return Ok(None) };
    let mut map = std::collections::BTreeMap::new();
    for (k, v) in raw {
        let id = k
            .parse::<u32>()
            .map_err(|_| D::Error::custom(format!("sparse_vector key '{k}' is not a u32")))?;
        map.insert(id, v);
    }
    Ok(Some(SparseVector(map)))
}

/// Search request
#[derive(Serialize, Deserialize)]
struct SearchRequest {
    namespace: String,
    query_vector: Vec<f32>,
    /// Optional sparse query vector (dimension id → weight). Same wire shape
    /// as `put`'s `sparse_vector`: plain JS objects carry string keys, which
    /// [`deserialize_sparse_vector`] parses back to `u32`. When present the
    /// core runs the sparse leg and fuses it with the dense/text legs (RRF); a
    /// sparse-only request (empty `query_vector`, no text query) returns
    /// sparse dot-product hits. Omitted = no sparse leg, so the pre-S3-A7
    /// behavior (dense + text only) is unchanged.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_sparse_vector"
    )]
    query_sparse: Option<SparseVector>,
    #[serde(default)]
    filters: MemoryMetadata,
    /// Hide superseded records from results.
    #[serde(default)]
    exclude_superseded: bool,
    /// Opt-in confidence filter (SCH-04, ADR-046 §D2): keep only hits whose
    /// record `confidence` is `>= min_confidence` (finite, in [0, 1] — core
    /// validates). `null`/omitted = no filter (default).
    #[serde(default)]
    min_confidence: Option<f32>,
    /// Valid-time point (SCH-07, ADR-046 §D3): keep only records whose
    /// validity window contains this unix-ms instant. `null`/omitted = no
    /// temporal filter (default unchanged).
    #[serde(default)]
    as_of_ms: Option<u64>,
    /// Valid-time window overlap (SCH-07): half-open `[from_ms, to_ms)`;
    /// `from_ms < to_ms` is validated at the core boundary.
    #[serde(default)]
    valid_window: Option<ValidWindow>,
    /// Include quarantined records (SCH-07, ADR-046 §D5). Default `false`:
    /// quarantined content is excluded from search/list/retrieval.
    #[serde(default)]
    include_quarantined: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    text_query: Option<String>,
    #[serde(default = "default_top_k")]
    top_k: usize,
    #[serde(default = "default_distance")]
    distance_metric: String,
    #[serde(default)]
    explain: bool,
}

fn default_top_k() -> usize {
    10
}
fn default_distance() -> String {
    "Cosine".to_string()
}

/// Parse `distance_metric` case-insensitively, matching `vantadb/native`
/// (FIND-1160): accepts `"cosine"` or `"euclidean"` and rejects unknown values.
fn parse_distance_metric(metric: &str) -> Result<vantadb::DistanceMetric, Error> {
    if metric.eq_ignore_ascii_case("euclidean") {
        Ok(vantadb::DistanceMetric::Euclidean)
    } else if metric.eq_ignore_ascii_case("cosine") {
        Ok(vantadb::DistanceMetric::Cosine)
    } else {
        Err(Error::InvalidInput(format!(
            "`distance_metric` must be \"Cosine\" or \"Euclidean\", got \"{metric}\""
        )))
    }
}

impl SearchRequest {
    /// Map the JS request onto the core `MemorySearchRequest`.
    ///
    /// Single source of truth for the three builders (`search`,
    /// `explain_memory_search`, `search_multi`): they used to duplicate the
    /// distance-metric match and the whole struct literal, and all three
    /// dropped `query_sparse` on the floor (S3-A7) even though the core runs
    /// the sparse leg. `force_explain` is set by `explain_memory_search`.
    fn into_memory_search_request(self, force_explain: bool) -> Result<MemorySearchRequest, Error> {
        let distance = parse_distance_metric(&self.distance_metric)?;
        Ok(MemorySearchRequest {
            namespace: self.namespace,
            query_vector: self.query_vector,
            query_sparse: self.query_sparse,
            #[allow(deprecated)]
            filters: self.filters,
            text_query: self.text_query,
            top_k: clamp_top_k_warn(self.top_k),
            distance_metric: distance,
            explain: force_explain || self.explain,
            exclude_superseded: self.exclude_superseded,
            // SCH-04: opt-in confidence filter (ADR-046 §D2).
            min_confidence: self.min_confidence,
            // SCH-07: temporal + quarantine query params (ADR-046 §D3/§D5).
            as_of_ms: self.as_of_ms,
            valid_window: self.valid_window,
            include_quarantined: self.include_quarantined,
            search_profile: None,
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
        })
    }
}

/// List/pagination options deserialized from JS.
#[derive(Serialize, Deserialize)]
struct ListOptions {
    #[serde(default)]
    filters: MemoryMetadata,
    #[serde(default = "default_limit")]
    limit: usize,
    #[serde(default, deserialize_with = "deserialize_cursor")]
    cursor: Option<usize>,
    /// Hide superseded records from the listing (consistency with `search`).
    #[serde(default)]
    exclude_superseded: bool,
    /// Valid-time point (SCH-07, ADR-046 §D3). `null`/omitted = no filter.
    #[serde(default)]
    as_of_ms: Option<u64>,
    /// Valid-time window overlap (SCH-07): half-open `[from_ms, to_ms)`.
    #[serde(default)]
    valid_window: Option<ValidWindow>,
    /// Include quarantined records (SCH-07, ADR-046 §D5). Default `false`.
    #[serde(default)]
    include_quarantined: bool,
    /// Opt-in confidence filter (SCH-07, ADR-046 §D2).
    #[serde(default)]
    min_confidence: Option<f32>,
}

fn default_limit() -> usize {
    100
}

/// Deserialize a pagination cursor from JS.
///
/// Policy string-u64: cursors travel as decimal strings so values beyond
/// 2^53 are never lossy through f64. Plain numbers are still accepted for
/// backward compatibility with older callers.
fn deserialize_cursor<'de, D>(deserializer: D) -> Result<Option<usize>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde_json::Value as Json;
    match Option::<Json>::deserialize(deserializer)? {
        None | Some(Json::Null) => Ok(None),
        Some(Json::String(s)) => s
            .parse::<usize>()
            .map(Some)
            .map_err(|e| serde::de::Error::custom(format!("invalid cursor '{s}': {e}"))),
        Some(Json::Number(n)) => n
            .as_u64()
            .and_then(|u| usize::try_from(u).ok())
            .map(Some)
            .ok_or_else(|| serde::de::Error::custom("cursor value out of range")),
        Some(other) => Err(serde::de::Error::custom(format!(
            "cursor must be a decimal string or number, got {other}"
        ))),
    }
}

/// Serialize a page cursor for JS as a decimal string (policy string-u64:
/// avoids f64 precision loss above 2^53). `None` becomes `null`.
fn next_cursor_to_js(cursor: Option<u64>) -> JsValue {
    match cursor {
        Some(c) => JsValue::from_str(&c.to_string()),
        None => JsValue::NULL,
    }
}

// ── JS‑facing record types (u64 → String for JS Number safety) ──────────

#[derive(Serialize)]
struct JsNodeRecord {
    id: String,
    fields: Fields,
    vector: Option<Vec<f32>>,
    vector_dimensions: usize,
    edges: Vec<EdgeRecord>,
    confidence_score: f32,
    importance: f32,
    hits: u32,
    last_accessed: String,
    epoch: u32,
    tier: StorageTier,
    is_alive: bool,
}

impl From<NodeRecord> for JsNodeRecord {
    fn from(n: NodeRecord) -> Self {
        JsNodeRecord {
            id: n.id.to_string(),
            fields: n.fields,
            vector: n.vector,
            vector_dimensions: n.vector_dimensions,
            edges: n.edges,
            confidence_score: n.confidence_score,
            importance: n.importance,
            hits: n.hits,
            last_accessed: n.last_accessed.to_string(),
            epoch: n.epoch,
            tier: n.tier,
            is_alive: n.is_alive,
        }
    }
}

#[derive(Serialize)]
struct JsOperationalMetrics {
    startup_ms: String,
    wal_replay_ms: String,
    wal_records_replayed: String,
    ann_rebuild_ms: String,
    ann_rebuild_scanned_nodes: String,
    derived_rebuild_ms: String,
    text_index_rebuild_ms: String,
    text_postings_written: String,
    text_index_repairs: String,
    text_lexical_queries: String,
    text_lexical_query_ms: String,
    text_candidates_scored: String,
    text_consistency_audits: String,
    text_consistency_audit_failures: String,
    hybrid_query_ms: String,
    hybrid_candidates_fused: String,
    planner_hybrid_queries: String,
    planner_text_only_queries: String,
    planner_vector_only_queries: String,
    records_exported: String,
    records_imported: String,
    import_errors: String,
    derived_prefix_scans: String,
    derived_full_scan_fallbacks: String,
    process_rss_bytes: String,
    process_virtual_bytes: String,
    hnsw_nodes_count: String,
    hnsw_logical_bytes: String,
    mmap_resident_bytes: Option<String>,
    volatile_cache_entries: String,
    volatile_cache_cap_bytes: String,
    jemalloc_allocated_bytes: Option<String>,
    jemalloc_active_bytes: Option<String>,
    jemalloc_metadata_bytes: Option<String>,
    jemalloc_resident_bytes: Option<String>,
    jemalloc_mapped_bytes: Option<String>,
    jemalloc_retained_bytes: Option<String>,
    /// Cumulative count of NaN/Inf→0.0 sanitizations applied to outgoing
    /// vector/explanation payloads (WSM-12). Non-zero is a signal that
    /// upstream data (embeddings, scores) contains non-finite floats.
    nan_sanitization_count: String,
    /// Cumulative count of metadata fields that failed WASM serialization and
    /// were dropped from outgoing records (WSM-11). Non-zero means the
    /// metadata contained a value the JSON-compatible serializer couldn't
    /// represent (e.g. unsupported map key type, non-finite float). The record
    /// is still returned (sans metadata) to preserve backward compat — this
    /// counter exists so the silent data loss is observable.
    metadata_drop_count: String,
}

impl From<OperationalMetrics> for JsOperationalMetrics {
    fn from(m: OperationalMetrics) -> Self {
        JsOperationalMetrics {
            startup_ms: m.startup_ms.to_string(),
            wal_replay_ms: m.wal_replay_ms.to_string(),
            wal_records_replayed: m.wal_records_replayed.to_string(),
            ann_rebuild_ms: m.ann_rebuild_ms.to_string(),
            ann_rebuild_scanned_nodes: m.ann_rebuild_scanned_nodes.to_string(),
            derived_rebuild_ms: m.derived_rebuild_ms.to_string(),
            text_index_rebuild_ms: m.text_index_rebuild_ms.to_string(),
            text_postings_written: m.text_postings_written.to_string(),
            text_index_repairs: m.text_index_repairs.to_string(),
            text_lexical_queries: m.text_lexical_queries.to_string(),
            text_lexical_query_ms: m.text_lexical_query_ms.to_string(),
            text_candidates_scored: m.text_candidates_scored.to_string(),
            text_consistency_audits: m.text_consistency_audits.to_string(),
            text_consistency_audit_failures: m.text_consistency_audit_failures.to_string(),
            hybrid_query_ms: m.hybrid_query_ms.to_string(),
            hybrid_candidates_fused: m.hybrid_candidates_fused.to_string(),
            planner_hybrid_queries: m.planner_hybrid_queries.to_string(),
            planner_text_only_queries: m.planner_text_only_queries.to_string(),
            planner_vector_only_queries: m.planner_vector_only_queries.to_string(),
            records_exported: m.records_exported.to_string(),
            records_imported: m.records_imported.to_string(),
            import_errors: m.import_errors.to_string(),
            derived_prefix_scans: m.derived_prefix_scans.to_string(),
            derived_full_scan_fallbacks: m.derived_full_scan_fallbacks.to_string(),
            process_rss_bytes: m.process_rss_bytes.to_string(),
            process_virtual_bytes: m.process_virtual_bytes.to_string(),
            hnsw_nodes_count: m.hnsw_nodes_count.to_string(),
            hnsw_logical_bytes: m.hnsw_logical_bytes.to_string(),
            mmap_resident_bytes: m.mmap_resident_bytes.map(|v| v.to_string()),
            volatile_cache_entries: m.volatile_cache_entries.to_string(),
            volatile_cache_cap_bytes: m.volatile_cache_cap_bytes.to_string(),
            jemalloc_allocated_bytes: m.jemalloc_allocated_bytes.map(|v| v.to_string()),
            jemalloc_active_bytes: m.jemalloc_active_bytes.map(|v| v.to_string()),
            jemalloc_metadata_bytes: m.jemalloc_metadata_bytes.map(|v| v.to_string()),
            jemalloc_resident_bytes: m.jemalloc_resident_bytes.map(|v| v.to_string()),
            jemalloc_mapped_bytes: m.jemalloc_mapped_bytes.map(|v| v.to_string()),
            jemalloc_retained_bytes: m.jemalloc_retained_bytes.map(|v| v.to_string()),
            // WSM-12: pull from WASM-local counter (not core snapshot).
            nan_sanitization_count: NAN_SANITIZATION_COUNT.load(Ordering::Relaxed).to_string(),
            // WSM-11: pull from WASM-local counter (not core snapshot).
            metadata_drop_count: METADATA_DROP_COUNT.load(Ordering::Relaxed).to_string(),
        }
    }
}

/// The main database client handle exposed to JavaScript via `wasm_bindgen`.
#[wasm_bindgen]
pub struct Client {
    inner: Embedded,
    opfs: Option<OpfsStorage>,
    /// Whether this handle has a durable persistence backend attached (OPFS,
    /// IDB, or worker). `inner.capabilities().persistence` is hardcoded true
    /// in the core SDK (Fjall default), so the WASM layer overrides it with
    /// this faithful flag — fixes WSM-01 where OPFS failure silently fell
    /// back to in-memory while `capabilities().persistence` still claimed true.
    persistence: bool,
    op_gate: OpGate,
    #[cfg(feature = "opfs")]
    worker: Option<worker::OpfsWorkerProxy>,
    /// PERF-08 differential-persist cache (see `PersistCache`). Holds the last
    /// persiated snapshot so `save`/`save_idb` re-serialize only what changed.
    persist_cache: Mutex<PersistCache>,
    /// WSM-03: Tracks whether there are unsaved changes since the last persist.
    /// Set to `true` by mutation methods (`put`, `put_batch`, `delete`, etc.),
    /// reset to `false` after a successful `save`/`save_idb`.
    dirty: AtomicBool,
    /// WSM-03: Whether auto-save is enabled. When `true`, the JS glue will
    /// call `try_auto_save()` on `visibilitychange`/`pagehide` events.
    auto_save_enabled: AtomicBool,
}

/// PERF-08 differential-persist cache.
///
/// Keeps the last-persisted snapshot as `(namespace, key) -> (version,
/// serialized_json)`. On `save`/`save_idb` only records whose `version`
/// changed (or that were deleted) since the last persist are (re)serialized;
/// every other record reuses its previously-serialized JSON string. This turns
/// the old O(N) full-dataset `serde_json::to_vec` on every persist into
/// O(changes) serialization and skips the file write entirely when nothing
/// changed — eliminating the multi-second event-loop block on >100MB datasets.
///
/// `dirty`/`deleted` are fed by the mutation entry points (`put`, `delete`,
/// ...). `invalid` is set by bulk operations whose changed keys are not
/// individually known (import/bulk/reindex/purge) and forces a one-time full
/// rebuild of the cache on the next persist.
struct PersistCache {
    /// (namespace, key) -> (record version at last persist, serialized JSON of that record)
    records: HashMap<(String, String), (u64, String)>,
    /// Keys touched since the last persist (need re-serialize / re-fetch).
    dirty: HashSet<(String, String)>,
    /// Keys deleted since the last persist.
    deleted: HashSet<(String, String)>,
    /// Cache must be rebuilt from a full `collect_all_deduped` (bulk op happened).
    invalid: bool,
}

impl PersistCache {
    fn new() -> Self {
        Self {
            records: HashMap::new(),
            dirty: HashSet::new(),
            deleted: HashSet::new(),
            invalid: false,
        }
    }
}

/// Enter the gate for an engine operation, or fail with a descriptive error
/// if the database is closing.
fn enter(gate: &OpGate) -> Result<OpGuard, JsValue> {
    gate.try_enter().ok_or_else(|| {
        let msg = "[ERR_CODE:ERR_CLOSED] database is closing";
        let err = js_sys::Error::new(msg);
        let _ = js_sys::Reflect::set(&err, &"code".into(), &JsValue::from_str("ERR_CLOSED"));
        let _ = js_sys::Reflect::set(
            &err,
            &"vanta_code".into(),
            &JsValue::from_f64(VantaErrorCode::Closed.as_u32() as f64),
        );
        let _ = js_sys::Reflect::set(&err, &"message".into(), &JsValue::from_str(msg));
        JsValue::from(err)
    })
}

/// Emit `console.warn(msg)` when a console exists (best-effort, never throws).
fn console_warn(msg: &str) {
    let global = js_sys::global();
    let console = js_sys::Reflect::get(&global, &"console".into()).ok();
    let warn = console
        .as_ref()
        .and_then(|c| js_sys::Reflect::get(c, &"warn".into()).ok());
    if let Some(w) = warn.and_then(|w| w.dyn_into::<js_sys::Function>().ok()) {
        let _ = w.call1(&JsValue::undefined(), &JsValue::from_str(msg));
    }
}

#[inline]
fn validate_vector_finitude(v: &[f32]) -> Result<(), Error> {
    for f in v {
        if !f.is_finite() {
            return Err(Error::InvalidInput(
                "vector elements must be finite numbers (no NaN or Infinity)".into(),
            ));
        }
    }
    Ok(())
}

const MAX_RECORDS: usize = 1_000_000;

#[wasm_bindgen]
impl Client {
    /// Create a new Client instance from an optional WASM config object.
    #[wasm_bindgen(constructor)]
    pub fn new(config_val: Option<JsValue>) -> Result<Client, JsValue> {
        init();
        let wasm_cfg = match config_val {
            Some(val) => from_js::<WasmConfig>(val)?,
            None => WasmConfig::default(),
        };
        let config = build_config(wasm_cfg);
        let inner = Embedded::open_with_config(config).map_err(to_js_err)?;
        Ok(Client {
            inner,
            opfs: None,
            persistence: false,
            op_gate: OpGate::new(),
            persist_cache: Mutex::new(PersistCache::new()),
            #[cfg(feature = "opfs")]
            worker: None,
            dirty: AtomicBool::new(false),
            auto_save_enabled: AtomicBool::new(false),
        })
    }

    /// Open a Client at the given storage path.
    pub fn open(path: JsValue) -> Result<Client, JsValue> {
        let path = js_string_arg(path, "path")?;
        init();
        let wasm_cfg = WasmConfig {
            storage_path: path,
            ..WasmConfig::default()
        };
        let config = build_config(wasm_cfg);
        let inner = Embedded::open_with_config(config).map_err(to_js_err)?;
        Ok(Client {
            inner,
            opfs: None,
            persistence: false,
            op_gate: OpGate::new(),
            persist_cache: Mutex::new(PersistCache::new()),
            #[cfg(feature = "opfs")]
            worker: None,
            dirty: AtomicBool::new(false),
            auto_save_enabled: AtomicBool::new(false),
        })
    }

    /// Open a Client with OPFS-based persistent storage in the browser.
    ///
    /// WSM-01: this no longer swallows `OpfsStorage::open` errors (previous
    /// `ok` fallback removed). If OPFS is unavailable (e.g.
    /// `navigator.storage.getDirectory` rejects),
    /// the call now rejects with a descriptive `JsValue` so the caller never
    /// gets a silent in-memory DB under the illusion of persistence (capabilities
    /// would otherwise still claim `persistence:true`).
    pub async fn connect_persistent(path: JsValue) -> Result<Client, JsValue> {
        let path = js_string_arg(path, "path")?;
        init();
        let opfs = OpfsStorage::open(&path).await.map_err(|e| {
            let detail = js_sys::Error::from(e)
                .message()
                .as_string()
                .unwrap_or_else(|| "unknown OPFS error".to_string());
            JsValue::from(js_sys::Error::new(&format!(
                "OPFS unavailable for '{path}': {detail} — use Client.connect_idb for IndexedDB fallback"
            )))
        })?;
        let wasm_cfg = WasmConfig {
            storage_path: path,
            ..WasmConfig::default()
        };
        let config = build_config(wasm_cfg);
        let inner = Embedded::open_with_config(config).map_err(to_js_err)?;
        let db = Client {
            inner,
            opfs: Some(opfs),
            persistence: true,
            op_gate: OpGate::new(),
            persist_cache: Mutex::new(PersistCache::new()),
            #[cfg(feature = "opfs")]
            worker: None,
            dirty: AtomicBool::new(false),
            auto_save_enabled: AtomicBool::new(false),
        };
        db.load().await?;
        Ok(db)
    }

    /// Open a Client with IndexedDB-based persistent storage (fallback when OPFS is unavailable).
    pub async fn connect_idb(path: JsValue) -> Result<Client, JsValue> {
        let path = js_string_arg(path, "path")?;
        init();
        let wasm_cfg = WasmConfig {
            storage_path: path,
            ..WasmConfig::default()
        };
        let config = build_config(wasm_cfg);
        let inner = Embedded::open_with_config(config).map_err(to_js_err)?;
        let db = Client {
            inner,
            opfs: None,
            persistence: true,
            op_gate: OpGate::new(),
            persist_cache: Mutex::new(PersistCache::new()),
            #[cfg(feature = "opfs")]
            worker: None,
            dirty: AtomicBool::new(false),
            auto_save_enabled: AtomicBool::new(false),
        };
        db.load_idb().await?;
        Ok(db)
    }

    /// Open a Client with OPFS persistence via a dedicated Web Worker.
    ///
    /// **Optional capability:** this method only exists when the package is
    /// built with the `opfs` feature (`wasm-pack build --features opfs`).
    ///
    /// The `spawnOpfsWorker` helper is automatically registered on
    /// `globalThis` when `opfs_bridge.js` is loaded (glue side-effect,
    /// DuckDB-WASM pattern), so callers can just do:
    ///
    /// ```js
    /// import "vantadb/wasm/opfs_bridge.js";
    /// const db = await Client.connect_worker("my-db");
    /// ```
    ///
    /// For backwards compatibility, manual injection still works:
    ///
    /// ```js
    /// import { spawnOpfsWorker } from "vantadb/wasm/src/opfs_bridge.js";
    /// globalThis.spawnOpfsWorker = spawnOpfsWorker;
    /// ```
    #[cfg(feature = "opfs")]
    pub async fn connect_worker(path: JsValue) -> Result<Client, JsValue> {
        let path = js_string_arg(path, "path")?;
        init();
        let worker_proxy = {
            let global = js_sys::global();
            let spawn_fn =
                js_sys::Reflect::get(&global, &"spawnOpfsWorker".into()).map_err(|_| {
                    JsValue::from_str("spawnOpfsWorker not available — import opfs_bridge.js")
                })?;
            let worker = spawn_fn
                .dyn_into::<js_sys::Function>()
                .map_err(|_| JsValue::from_str("spawnOpfsWorker is not a function"))?
                .call0(&global)?;
            let proxy = worker::OpfsWorkerProxy::new(worker);
            proxy.init(&path).await?;
            proxy
        };
        let wasm_cfg = WasmConfig {
            storage_path: path,
            ..WasmConfig::default()
        };
        let config = build_config(wasm_cfg);
        let inner = Embedded::open_with_config(config).map_err(to_js_err)?;
        let db = Client {
            inner,
            opfs: None,
            persistence: true,
            op_gate: OpGate::new(),
            persist_cache: Mutex::new(PersistCache::new()),
            worker: Some(worker_proxy),
            dirty: AtomicBool::new(false),
            auto_save_enabled: AtomicBool::new(false),
        };
        // Load from worker-backed storage
        let data = db.worker_read("db_state.json".into()).await?;
        if let Some(d) = data {
            let records: Vec<MemoryRecord> = serde_json::from_slice(&d)
                .map_err(|e| JsValue::from(js_sys::Error::new(&e.to_string())))?;
            db.populate_cache_from_records(&records);
            if !records.is_empty() {
                db.inner.import_records(records, false).map_err(to_js_err)?;
            }
        }
        // CORE-02: restore the graph store alongside the memory records.
        if let Some(graph) = db.worker_read("graph_state.json".into()).await? {
            db.restore_graph_payload(&graph)?;
        }
        Ok(db)
    }

    /// Read a file from the worker-backed OPFS storage.
    ///
    /// **Optional capability:** only available when built with the `opfs`
    /// feature and the instance was opened via `connect_worker`.
    #[cfg(feature = "opfs")]
    pub async fn worker_read(&self, path: JsValue) -> Result<Option<Vec<u8>>, JsValue> {
        let path = js_string_arg(path, "path")?;
        match &self.worker {
            Some(w) => w.read(&path).await,
            None => Err(JsValue::from_str("worker not initialized")),
        }
    }

    /// Write a file through the worker-backed OPFS storage.
    ///
    /// **Optional capability:** only available when built with the `opfs`
    /// feature and the instance was opened via `connect_worker`.
    #[cfg(feature = "opfs")]
    pub async fn worker_write(&self, path: JsValue, data: Vec<u8>) -> Result<(), JsValue> {
        let path = js_string_arg(path, "path")?;
        match &self.worker {
            Some(w) => w.write(&path, &data).await,
            None => Err(JsValue::from_str("worker not initialized")),
        }
    }

    /// Delete a file through the worker-backed OPFS storage.
    ///
    /// **Optional capability:** only available when built with the `opfs`
    /// feature and the instance was opened via `connect_worker`.
    #[cfg(feature = "opfs")]
    pub async fn worker_delete(&self, path: JsValue) -> Result<(), JsValue> {
        let path = js_string_arg(path, "path")?;
        match &self.worker {
            Some(w) => w.delete(&path).await,
            None => Err(JsValue::from_str("worker not initialized")),
        }
    }

    /// Collect all in-memory records deduplicated by (namespace, key).
    ///
    /// Dedup uses `node_id` (a u128 `XxHash3_128` over `namespace\0key`, see
    /// `vantadb::sdk::serialization::memory_node_id`) instead of allocating two
    /// Strings per record — identical semantics, zero per-record allocation.
    fn collect_all_deduped(&self) -> Result<Vec<MemoryRecord>, JsValue> {
        let _g = enter(&self.op_gate)?;
        let mut seen: HashSet<u128> = HashSet::new();
        let mut state: Vec<MemoryRecord> = Vec::new();
        let namespaces: Vec<String> = self.inner.list_namespaces().map_err(to_js_err)?;
        for ns in &namespaces {
            let mut cursor: Option<usize> = None;
            loop {
                let opts = MemoryListOptions {
                    #[allow(deprecated)]
                    filters: MemoryMetadata::new(),
                    filter_ops: None,
                    limit: 10_000,
                    cursor,
                    exclude_superseded: false,
                    // SCH-03 temporal params: not exposed here (SCH-07).
                    as_of_ms: None,
                    valid_window: None,
                    include_quarantined: false,
                    min_confidence: None,
                };
                let page = self.inner.list(ns, opts).map_err(to_js_err)?;
                for record in page.records {
                    if seen.insert(record.node_id) {
                        if state.len() >= MAX_RECORDS {
                            return Err(JsValue::from_str("too many records to export"));
                        }
                        state.push(record);
                    }
                }
                cursor = page.next_cursor;
                if cursor.is_none() {
                    break;
                }
            }
        }
        Ok(state)
    }

    // ── PERF-08 differential-persist helpers ──────────────────────────────

    /// Mark a single record key as changed since the last persist.
    fn mark_dirty(&self, namespace: &str, key: &str) {
        let mut cache = self
            .persist_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        cache.dirty.insert((namespace.to_string(), key.to_string()));
        // WSM-03: Track that there are unsaved changes for auto-save
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// Mark a single record key as deleted since the last persist.
    fn mark_deleted(&self, namespace: &str, key: &str) {
        let mut cache = self
            .persist_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let k = (namespace.to_string(), key.to_string());
        cache.dirty.remove(&k);
        cache.deleted.insert(k);
        // WSM-03: Track that there are unsaved changes for auto-save
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// Mark the cache stale because an unknown set of keys changed (bulk ops).
    fn mark_invalid(&self) {
        let mut cache = self
            .persist_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        cache.invalid = true;
        // WSM-03: Track that there are unsaved changes for auto-save
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// Seed the cache from a freshly-loaded snapshot so the next `save` is a
    /// no-op unless a mutation occurs (avoids a redundant full re-serialize).
    fn populate_cache_from_records(&self, records: &[MemoryRecord]) {
        let mut cache = self
            .persist_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        cache.records.clear();
        cache.dirty.clear();
        cache.deleted.clear();
        cache.invalid = false;
        for rec in records {
            let key = (rec.namespace.clone(), rec.key.clone());
            match serde_json::to_string(rec) {
                Ok(s) => {
                    cache.records.insert(key, (rec.version, s));
                }
                Err(_) => {
                    // Serialization failure is unrecoverable here; force a full
                    // rebuild on the next persist instead of silently dropping.
                    cache.invalid = true;
                    break;
                }
            }
        }
    }

    /// Build the serialized `db_state.json` payload using the differential
    /// persist cache. Returns `None` when nothing changed since the last
    /// successful persist, so the caller can skip the (potentially large) file
    /// write entirely.
    ///
    /// Only records whose `version` changed (or that were deleted) since the
    /// last persist are (re)serialized; every other record reuses its cached
    /// JSON string. Output is a valid `Vec<MemoryRecord>` JSON array,
    /// byte-for-byte loadable by `load`/`load_idb`.
    fn persist_payload(&self) -> Result<Option<Vec<u8>>, JsValue> {
        let mut cache = self
            .persist_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);

        if cache.dirty.is_empty() && cache.deleted.is_empty() && !cache.invalid {
            return Ok(None);
        }

        if cache.invalid {
            // Bulk op changed an unknown key set — rebuild cache from a full
            // collect once, then fall through to emit the full snapshot.
            cache.records.clear();
            cache.dirty.clear();
            cache.deleted.clear();
            let current = self.collect_all_deduped()?;
            for rec in current {
                let key = (rec.namespace.clone(), rec.key.clone());
                let s = serde_json::to_string(&rec)
                    .map_err(|e| JsValue::from(js_sys::Error::new(&e.to_string())))?;
                cache.records.insert(key, (rec.version, s));
            }
            cache.invalid = false;
        } else {
            // Apply deletions.
            let deleted: Vec<(String, String)> = cache.deleted.drain().collect();
            for k in deleted {
                cache.records.remove(&k);
            }
            // Re-serialize only the dirty records (fetch current version).
            let dirty: Vec<(String, String)> = cache.dirty.drain().collect();
            for (ns, key) in dirty {
                match self.inner.get(&ns, &key).map_err(to_js_err)? {
                    Some(rec) => {
                        let s = serde_json::to_string(&rec)
                            .map_err(|e| JsValue::from(js_sys::Error::new(&e.to_string())))?;
                        cache.records.insert((ns, key), (rec.version, s));
                    }
                    None => {
                        cache.records.remove(&(ns, key));
                    }
                }
            }
        }

        // Reconstruct a valid JSON array from cached serialized record strings.
        let mut out = String::with_capacity(cache.records.len().saturating_mul(64) + 2);
        out.push('[');
        let mut first = true;
        for (_k, (_v, s)) in cache.records.iter() {
            if !first {
                out.push(',');
            }
            out.push_str(s);
            first = false;
        }
        out.push(']');
        Ok(Some(out.into_bytes()))
    }

    /// Build the serialized `graph_state.json` payload (CORE-02): every live
    /// non-memory-record node with labels/edges resolved, so the graph store
    /// survives an OPFS/IDB reopen. Unlike `persist_payload` this is a full
    /// rewrite each save — ponytail: differential graph persist only if saves
    /// ever show up in a profile.
    fn graph_payload(&self) -> Result<Vec<u8>, JsValue> {
        let nodes = self.inner.collect_graph_nodes().map_err(to_js_err)?;
        serde_json::to_vec(&nodes).map_err(|e| JsValue::from(js_sys::Error::new(&e.to_string())))
    }

    /// Restore graph nodes from a `graph_state.json` payload (CORE-02).
    fn restore_graph_payload(&self, data: &[u8]) -> Result<(), JsValue> {
        let nodes: Vec<NodeRecord> = serde_json::from_slice(data)
            .map_err(|e| JsValue::from(js_sys::Error::new(&e.to_string())))?;
        if !nodes.is_empty() {
            self.inner.restore_graph_nodes(nodes).map_err(to_js_err)?;
        }
        Ok(())
    }

    /// Persist in-memory records to OPFS storage using differential writes.
    ///
    /// Only records changed since the last successful `save` are serialized;
    /// if nothing changed the file write is skipped entirely (PERF-08).
    pub async fn save(&self) -> Result<(), JsValue> {
        let _g = enter(&self.op_gate)?;
        let opfs = match &self.opfs {
            Some(o) => o,
            None => return Ok(()),
        };
        if let Some(data) = self.persist_payload()? {
            if let Err(e) = opfs.write_file("db_state.json", &data).await {
                // Write failed: force a full rebuild+rewrite on the next
                // save instead of silently skipping (dirty was already
                // drained by persist_payload).
                self.mark_invalid();
                return Err(e);
            }
        }
        // CORE-02: graph nodes live outside the memory-record snapshot —
        // always rewrite so deletions are reflected (small file, standalone
        // scale).
        let graph = self.graph_payload()?;
        opfs.write_file("graph_state.json", &graph).await?;
        // WSM-03: Clear dirty flag on successful persist
        self.dirty.store(false, Ordering::Relaxed);
        Ok(())
    }

    /// Persist in-memory records to IndexedDB storage using differential writes.
    ///
    /// Only records changed since the last successful `save_idb` are
    /// serialized; if nothing changed the file write is skipped (PERF-08).
    pub async fn save_idb(&self) -> Result<(), JsValue> {
        let _g = enter(&self.op_gate)?;
        if let Some(data) = self.persist_payload()? {
            if let Err(e) = IdbStorage::write_file("db_state.json", &data).await {
                self.mark_invalid();
                return Err(e);
            }
        }
        // CORE-02: see save() — graph snapshot rides alongside db_state.json.
        let graph = self.graph_payload()?;
        IdbStorage::write_file("graph_state.json", &graph).await?;
        // WSM-03: Clear dirty flag on successful persist
        self.dirty.store(false, Ordering::Relaxed);
        Ok(())
    }

    // ── WSM-03 Auto-save methods ────────────────────────────────────────────

    /// Enable auto-save on visibilitychange/pagehide events.
    ///
    /// When enabled, the JavaScript glue code (opfs_bridge.js) will call
    /// `try_auto_save()` when the document becomes hidden or is about to unload.
    /// This is opt-in — call this method after creating a persistent connection
    /// (`connect_persistent`, `connect_idb`, or `connect_worker`) to activate it.
    ///
    /// # Example (JavaScript)
    /// ```js
    /// import { registerAutoSave } from "vantadb/wasm/src/opfs_bridge.js";
    /// const db = await Client.connect_persistent("my-db");
    /// db.enable_auto_save();
    /// registerAutoSave(db);
    /// ```
    #[wasm_bindgen]
    pub fn enable_auto_save(&self) {
        self.auto_save_enabled.store(true, Ordering::Relaxed);
    }

    /// Disable auto-save.
    ///
    /// After calling this, the JS glue will no longer attempt auto-save on
    /// visibilitychange/pagehide events.
    #[wasm_bindgen]
    pub fn disable_auto_save(&self) {
        self.auto_save_enabled.store(false, Ordering::Relaxed);
    }

    /// Check if auto-save is currently enabled.
    #[wasm_bindgen]
    pub fn is_auto_save_enabled(&self) -> bool {
        self.auto_save_enabled.load(Ordering::Relaxed)
    }

    /// Attempt an auto-save if there are unsaved changes and auto-save is enabled.
    ///
    /// This method is intended to be called from JavaScript (via the
    /// `registerAutoSave` glue) on `visibilitychange` (with debounce) and
    /// `pagehide` events. It performs a differential persist (same as `save`/
    /// `save_idb`) but only if the `dirty` flag is set and auto-save is enabled.
    ///
    /// Returns `true` if a save was attempted, `false` if skipped (no changes or
    /// auto-save disabled).
    #[wasm_bindgen]
    pub async fn try_auto_save(&self) -> Result<bool, JsValue> {
        // Check if auto-save is enabled and there are unsaved changes
        if !self.auto_save_enabled.load(Ordering::Relaxed) {
            return Ok(false);
        }
        if !self.dirty.load(Ordering::Relaxed) {
            return Ok(false);
        }

        // Try OPFS first, then IDB
        if self.opfs.is_some() {
            self.save().await?;
        } else {
            self.save_idb().await?;
        }
        Ok(true)
    }

    /// Restore all records from IndexedDB storage into memory.
    pub async fn load_idb(&self) -> Result<(), JsValue> {
        let _g = enter(&self.op_gate)?;
        let data = match IdbStorage::read_file("db_state.json").await? {
            Some(d) => d,
            None => return Ok(()),
        };
        let records: Vec<MemoryRecord> = serde_json::from_slice(&data)
            .map_err(|e| JsValue::from(js_sys::Error::new(&e.to_string())))?;
        self.populate_cache_from_records(&records);
        if !records.is_empty() {
            self.inner
                .import_records(records, false)
                .map_err(to_js_err)?;
        }
        // CORE-02: restore the graph store if a snapshot exists (older
        // snapshots without graph_state.json restore nothing here).
        if let Some(graph) = IdbStorage::read_file("graph_state.json").await? {
            self.restore_graph_payload(&graph)?;
        }
        Ok(())
    }

    /// Delete persisted state from IndexedDB.
    pub async fn delete_idb(&self) -> Result<(), JsValue> {
        IdbStorage::delete_file("db_state.json").await?;
        IdbStorage::delete_file("graph_state.json").await
    }

    /// Restore all records from OPFS storage into memory.
    pub async fn load(&self) -> Result<(), JsValue> {
        let _g = enter(&self.op_gate)?;
        let opfs = match &self.opfs {
            Some(o) => o,
            None => return Ok(()),
        };
        let data = match opfs.read_file("db_state.json").await? {
            Some(d) => d,
            None => return Ok(()),
        };
        let records: Vec<MemoryRecord> = serde_json::from_slice(&data)
            .map_err(|e| JsValue::from(js_sys::Error::new(&e.to_string())))?;
        self.populate_cache_from_records(&records);
        if !records.is_empty() {
            self.inner
                .import_records(records, false)
                .map_err(to_js_err)?;
        }
        // CORE-02: restore the graph store if a snapshot exists (older
        // snapshots without graph_state.json restore nothing here).
        if let Some(graph) = opfs.read_file("graph_state.json").await? {
            self.restore_graph_payload(&graph)?;
        }
        Ok(())
    }

    /// Close the database and release underlying engine resources.
    /// After close, the Client handle should not be used for further operations.
    /// This does NOT free the JS wrapper object — callers should drop references
    /// after close to allow WASM GC to reclaim the wrapper.
    pub fn close(&self) -> Result<(), JsValue> {
        // Durability barrier: reject new ops and wait for in-flight ones to
        // finish BEFORE the engine is closed (see OpGate docs).
        self.op_gate.drain();
        self.inner.close().map_err(to_js_err)
    }

    /// Asynchronously close the database, flushing any pending state to OPFS / IndexedDB
    /// and draining in-flight operations before releasing the engine.
    #[wasm_bindgen(js_name = closeAsync)]
    pub async fn close_async(&self) -> Result<(), JsValue> {
        // Drain any pending flush / persist to OPFS / IndexedDB
        if self.opfs.is_some() {
            let _ = self.save().await;
        } else if self.persistence {
            let _ = self.save_idb().await;
        }
        self.op_gate.drain();
        let _ = self.inner.flush();
        self.inner.close().map_err(to_js_err)
    }

    /// Return the capabilities object describing supported features.
    ///
    /// WSM-01: the core SDK always reports `persistence:true` (Fjall default),
    /// but the WASM persistence lives in OPFS/IDB/worker at this layer. This
    /// override makes `capabilities().persistence` faithful to the actual
    /// backend attached at construction time (`new`/`open` → false,
    /// `connect_persistent`/`connect_idb`/`connect_worker` → true).
    pub fn capabilities(&self) -> Result<JsValue, JsValue> {
        let mut caps = self.inner.capabilities();
        caps.persistence = self.persistence;
        to_js(&caps)
    }

    /// Insert or update a single memory record from a JS object.
    pub fn put(&self, input: JsValue) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let input: WasmMemoryInput = from_js(input)?;
        if let Some(ref v) = input.vector {
            if v.len() > MAX_F32_VEC_LEN {
                return Err(to_js_err(Error::InvalidInput(format!(
                    "vector length {} exceeds max {}",
                    v.len(),
                    MAX_F32_VEC_LEN
                ))));
            }
            validate_vector_finitude(v).map_err(to_js_err)?;
        }
        let vanta_input = vantadb::MemoryInput {
            namespace: input.namespace.clone(),
            key: input.key.clone(),
            payload: input.payload,
            metadata: input.metadata,
            vector: input.vector,
            sparse_vector: input.sparse_vector,
            ttl_ms: input.ttl_ms,
            ..Default::default()
        };
        let record = self.inner.put(vanta_input).map_err(to_js_err)?;
        self.mark_dirty(&input.namespace, &input.key);
        Ok(memory_record_to_js(record))
    }

    /// Insert or update multiple memory records from a JS array.
    pub fn put_batch(&self, inputs: JsValue) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let inputs: Vec<WasmMemoryInput> = from_js(inputs)?;
        if inputs.len() > MAX_BATCH_SIZE {
            return Err(to_js_err(Error::InvalidInput(format!(
                "batch size {} exceeds max {}",
                inputs.len(),
                MAX_BATCH_SIZE
            ))));
        }
        for input in &inputs {
            if let Some(ref v) = input.vector {
                if v.len() > MAX_F32_VEC_LEN {
                    return Err(to_js_err(Error::InvalidInput(format!(
                        "vector length {} exceeds max {}",
                        v.len(),
                        MAX_F32_VEC_LEN
                    ))));
                }
                validate_vector_finitude(v).map_err(to_js_err)?;
            }
        }
        for input in &inputs {
            self.mark_dirty(&input.namespace, &input.key);
        }
        let vanta_inputs: Vec<vantadb::MemoryInput> = inputs
            .into_iter()
            .map(|i| vantadb::MemoryInput {
                namespace: i.namespace,
                key: i.key,
                payload: i.payload,
                metadata: i.metadata,
                vector: i.vector,
                sparse_vector: i.sparse_vector,
                ttl_ms: i.ttl_ms,
                ..Default::default()
            })
            .collect();
        let records = self.inner.put_batch(vanta_inputs).map_err(to_js_err)?;
        let arr = js_sys::Array::new();
        for rec in records {
            arr.push(&memory_record_to_js(rec));
        }
        Ok(arr.into())
    }

    /// Retrieve a single record by namespace and key.
    pub fn get(&self, namespace: JsValue, key: JsValue) -> Result<JsValue, JsValue> {
        let namespace = js_string_arg(namespace, "namespace")?;
        let key = js_string_arg(key, "key")?;
        let _g = enter(&self.op_gate)?;
        let record: Option<MemoryRecord> = self.inner.get(&namespace, &key).map_err(to_js_err)?;
        match record {
            Some(rec) => Ok(memory_record_to_js(rec)),
            None => Ok(JsValue::null()),
        }
    }

    /// Delete a single record by namespace and key. Returns whether a record was deleted.
    pub fn delete(&self, namespace: JsValue, key: JsValue) -> Result<bool, JsValue> {
        let namespace = js_string_arg(namespace, "namespace")?;
        let key = js_string_arg(key, "key")?;
        let _g = enter(&self.op_gate)?;
        let deleted = self.inner.delete(&namespace, &key).map_err(to_js_err)?;
        if deleted {
            self.mark_deleted(&namespace, &key);
        }
        Ok(deleted)
    }

    /// Unified memory forgetting API (TEC-03).
    ///
    /// Supports:
    /// - `"soft"` (default): marks the record's validity window as invalid (`invalid_at_ms = now`). Returns `true` if modified, `false` if not found.
    /// - `"hard"`: physical deletion. Returns `true` if deleted, `false` if not found.
    /// - `"certified"`: deletion with cryptographic purge certificate. Returns `PurgeCertificate`.
    pub fn forget(
        &self,
        namespace: JsValue,
        key: JsValue,
        mode: JsValue,
    ) -> Result<JsValue, JsValue> {
        let namespace = js_string_arg(namespace, "namespace")?;
        let key = js_string_arg(key, "key")?;
        let mode = js_optional_string_arg(mode, "mode")?;
        let _g = enter(&self.op_gate)?;
        let forget_mode = match mode
            .as_deref()
            .unwrap_or("soft")
            .to_ascii_lowercase()
            .as_str()
        {
            "soft" => vantadb::ForgetMode::Soft,
            "hard" => vantadb::ForgetMode::Hard,
            "certified" => vantadb::ForgetMode::Certified,
            other => {
                return Err(to_js_err(Error::InvalidInput(format!(
                    "unknown forget mode '{other}', expected 'soft', 'hard', or 'certified'"
                ))))
            }
        };

        match forget_mode {
            vantadb::ForgetMode::Certified => {
                let cert = self
                    .inner
                    .delete_certified(&namespace, &key)
                    .map_err(to_js_err)?;
                if cert.status != "not_found" {
                    self.mark_deleted(&namespace, &key);
                }
                let js_val = cert
                    .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
                    .map_err(|e| js_sys::Error::new(&e.to_string()))?;
                Ok(js_val)
            }
            _ => {
                let report = self
                    .inner
                    .forget(
                        &namespace,
                        vantadb::ForgetTarget::Key(key.clone()),
                        forget_mode,
                    )
                    .map_err(to_js_err)?;
                let modified = report.forgotten_count > 0;
                if modified {
                    if forget_mode == vantadb::ForgetMode::Soft {
                        self.mark_dirty(&namespace, &key);
                    } else {
                        self.mark_deleted(&namespace, &key);
                    }
                }
                Ok(JsValue::from_bool(modified))
            }
        }
    }

    /// Return all namespaces as a JS array of strings.
    pub fn list_namespaces(&self) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let nss = self.inner.list_namespaces().map_err(to_js_err)?;
        to_js(&nss)
    }

    /// List records in a namespace with optional filters, limit, and cursor pagination.
    pub fn list(&self, namespace: JsValue, options: JsValue) -> Result<JsValue, JsValue> {
        let namespace = js_string_arg(namespace, "namespace")?;
        let _g = enter(&self.op_gate)?;
        let opts: ListOptions = from_js(options)?;
        let vanta_opts = MemoryListOptions {
            #[allow(deprecated)]
            filters: opts.filters,
            filter_ops: None,
            limit: opts.limit,
            cursor: opts.cursor,
            exclude_superseded: opts.exclude_superseded,
            // SCH-07: temporal + quarantine + confidence params (ADR-046
            // §D2/§D3/§D5) — same wire names as the SDK.
            as_of_ms: opts.as_of_ms,
            valid_window: opts.valid_window,
            include_quarantined: opts.include_quarantined,
            min_confidence: opts.min_confidence,
        };
        let page = self.inner.list(&namespace, vanta_opts).map_err(to_js_err)?;
        let obj = js_sys::Object::new();
        let arr = js_sys::Array::new();
        for rec in page.records {
            arr.push(&memory_record_to_js(rec));
        }
        js_sys::Reflect::set(&obj, &"records".into(), &arr).ok();
        if let Some(cursor) = page.next_cursor {
            let _ = js_sys::Reflect::set(
                &obj,
                &"next_cursor".into(),
                &next_cursor_to_js(Some(cursor as u64)),
            );
        }
        Ok(obj.into())
    }

    /// Serialize a `MemorySearchHit` into a JS object.
    /// Sanitizes NaN/Infinity in explanation scores to avoid JSON serialization errors.
    fn search_hit_to_js(hit: MemorySearchHit) -> JsValue {
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(&obj, &"record".into(), &memory_record_to_js(hit.record)).ok();
        js_sys::Reflect::set(&obj, &"score".into(), &(hit.score as f64).into()).ok();
        if let Some(ref explanation) = hit.explanation {
            let mut sanitized = explanation.clone();
            if sanitized.score.is_nan() || sanitized.score.is_infinite() {
                sanitized.score = 0.0;
                record_nan_sanitization(1);
            }
            for term in &mut sanitized.bm25_terms {
                if term.contribution.is_nan() || term.contribution.is_infinite() {
                    term.contribution = 0.0;
                    record_nan_sanitization(1);
                }
            }
            if let Ok(expl_js) = serde_wasm_bindgen::to_value(&sanitized) {
                js_sys::Reflect::set(&obj, &"explanation".into(), &expl_js).ok();
            }
        }
        obj.into()
    }

    /// Search memory records by vector similarity with optional filters and text query.
    pub fn search(&self, request: JsValue) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let req: SearchRequest = from_js(request)?;
        if req.query_vector.len() > MAX_F32_VEC_LEN {
            return Err(to_js_err(Error::InvalidInput(format!(
                "query vector length {} exceeds max {}",
                req.query_vector.len(),
                MAX_F32_VEC_LEN
            ))));
        }
        validate_vector_finitude(&req.query_vector).map_err(to_js_err)?;
        let vanta_req = req.into_memory_search_request(false).map_err(to_js_err)?;
        let hits = self.inner.search(vanta_req).map_err(to_js_err)?;
        let arr = js_sys::Array::new();
        for hit in hits {
            arr.push(&Self::search_hit_to_js(hit));
        }
        Ok(arr.into())
    }

    /// Run the GraphRAG pipeline: seed → expand → retrieve → generate context.
    ///
    /// Returns the canonical wire object shared with the Python/TS/Node
    /// bindings: `{nodes: [{id, content, score, hop_distance}], edges:
    /// [{source, target, label}], context_text, stats}`. u128 ids travel as
    /// decimal strings (API-01). At least one of `query` / `query_vector`
    /// should be provided; both may be combined (hybrid seeds).
    ///
    /// `max_degree_per_node` (EGO-15) caps the edges followed out of each
    /// visited node — omitted ⇒ the core default (128), `0` ⇒ seeds only.
    /// `min_edge_weight` skips edges below that weight — omitted ⇒ no filter.
    /// Both carry the same name and meaning as `GraphRagPipeline`'s setters;
    /// passing neither is byte-identical to the pre-EGO-15 call.
    pub fn graphrag_search(
        &self,
        namespace: JsValue,
        query: JsValue,
        query_vector: JsValue,
        max_degree_per_node: Option<usize>,
        min_edge_weight: Option<f32>,
    ) -> Result<JsValue, JsValue> {
        let namespace = js_string_arg(namespace, "namespace")?;
        let query = js_optional_string_arg(query, "query")?;
        let query_vector = js_optional_f32_array_arg(query_vector, "query_vector")?;
        let _g = enter(&self.op_gate)?;
        if let Some(v) = &query_vector {
            if v.len() > MAX_F32_VEC_LEN {
                return Err(to_js_err(Error::InvalidInput(format!(
                    "query vector length {} exceeds max {}",
                    v.len(),
                    MAX_F32_VEC_LEN
                ))));
            }
            validate_vector_finitude(v).map_err(to_js_err)?;
        }
        // EGO-15: opt-in knobs. With neither passed the branch below is the
        // pre-EGO-15 call (default pipeline).
        let pipeline = (max_degree_per_node.is_some() || min_edge_weight.is_some()).then(|| {
            let pipeline = GraphRagPipeline::new();
            let pipeline = match max_degree_per_node {
                Some(max_degree_per_node) => pipeline.with_max_degree_per_node(max_degree_per_node),
                None => pipeline,
            };
            pipeline.with_min_edge_weight(min_edge_weight)
        });
        let result = match pipeline {
            Some(pipeline) => self.inner.graphrag_search_with_pipeline(
                &namespace,
                query.as_deref(),
                query_vector.as_deref(),
                &pipeline,
            ),
            None => {
                self.inner
                    .graphrag_search(&namespace, query.as_deref(), query_vector.as_deref())
            }
        }
        .map_err(to_js_err)?;
        serde_wasm_bindgen::to_value(&result)
            .map_err(|e| JsValue::from_str(&format!("graphrag_search serialization error: {e}")))
    }

    /// Search nodes by raw vector without namespace scoping.
    ///
    /// Returns one `{node_id, distance}` entry per result (u128 ids as decimal strings).
    /// The `distance` field is a **lower-is-better** raw L2 / cosine distance, mirroring
    /// `SearchHit.distance` in the Rust core. See `docs/api/WASM_API.md` for the
    /// full score-vs-distance convention across the 3 transports (WSM-10).
    pub fn search_vector(&self, vector: Vec<f32>, top_k: usize) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        if vector.len() > MAX_F32_VEC_LEN {
            return Err(to_js_err(Error::InvalidInput(format!(
                "vector length {} exceeds max {}",
                vector.len(),
                MAX_F32_VEC_LEN
            ))));
        }
        validate_vector_finitude(&vector).map_err(to_js_err)?;
        let hits = self
            .inner
            .search_vector(&vector, clamp_top_k_warn(top_k))
            .map_err(to_js_err)?;
        let arr = js_sys::Array::new();
        for hit in hits {
            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"node_id".into(), &hit.node_id.to_string().into()).ok();
            js_sys::Reflect::set(&obj, &"distance".into(), &(hit.distance as f64).into()).ok();
            arr.push(&obj);
        }
        Ok(arr.into())
    }

    /// Run a search with explanation metadata for debugging scoring.
    pub fn explain_memory_search(&self, request: JsValue) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let req: SearchRequest = from_js(request)?;
        if req.query_vector.len() > MAX_F32_VEC_LEN {
            return Err(to_js_err(Error::InvalidInput(format!(
                "query vector length {} exceeds max {}",
                req.query_vector.len(),
                MAX_F32_VEC_LEN
            ))));
        }
        validate_vector_finitude(&req.query_vector).map_err(to_js_err)?;
        let vanta_req = req.into_memory_search_request(true).map_err(to_js_err)?;
        let explanation = self
            .inner
            .explain_memory_search(vanta_req)
            .map_err(to_js_err)?;
        to_js(&explanation)
    }

    /// Export all records in a namespace to a JSON file at the given path.
    pub fn export_namespace(&self, path: JsValue, namespace: JsValue) -> Result<JsValue, JsValue> {
        let path = js_string_arg(path, "path")?;
        let namespace = js_string_arg(namespace, "namespace")?;
        let _g = enter(&self.op_gate)?;
        let report = self
            .inner
            .export_namespace(&path, &namespace, None)
            .map_err(to_js_err)?;
        to_js(&report)
    }

    /// Export records in a namespace matching an AND-combined metadata filter
    /// (list of `{field, op, value}` items) to a JSON file at the given path.
    pub fn export_namespace_filtered(
        &self,
        path: JsValue,
        namespace: JsValue,
        filter: JsValue,
    ) -> Result<JsValue, JsValue> {
        let path = js_string_arg(path, "path")?;
        let namespace = js_string_arg(namespace, "namespace")?;
        let filter: Vec<MemoryFilterItem> = from_js(filter)?;
        let _g = enter(&self.op_gate)?;
        let report = self
            .inner
            .export_namespace(&path, &namespace, Some(filter))
            .map_err(to_js_err)?;
        to_js(&report)
    }

    /// Delete all records in a namespace matching an AND-combined metadata
    /// filter (list of `{field, op, value}` items). Returns the number of
    /// deleted records.
    ///
    /// The core rejects an empty filter to prevent accidental full-namespace
    /// deletion — that error propagates to the caller unchanged.
    pub fn delete_by_filter(&self, namespace: JsValue, filter: JsValue) -> Result<u64, JsValue> {
        let namespace = js_string_arg(namespace, "namespace")?;
        let _g = enter(&self.op_gate)?;
        let filter: Vec<MemoryFilterItem> = from_js(filter)?;
        let deleted = self
            .inner
            .delete_by_filter(&namespace, filter)
            .map_err(to_js_err)?;
        self.mark_invalid();
        Ok(deleted)
    }

    /// Count records in a namespace, optionally matching an AND-combined
    /// metadata filter (list of `{field, op, value}` items). Pass an empty
    /// filter array / `null` to count every record in the namespace.
    pub fn count(&self, namespace: JsValue, filter: JsValue) -> Result<u64, JsValue> {
        let namespace = js_string_arg(namespace, "namespace")?;
        let _g = enter(&self.op_gate)?;
        let filter: Vec<MemoryFilterItem> = from_js(filter)?;
        let filter_opt = if filter.is_empty() {
            None
        } else {
            Some(filter)
        };
        self.inner.count(&namespace, filter_opt).map_err(to_js_err)
    }

    /// Mark an existing record as superseded by another existing record.
    ///
    /// See `src/sdk/api.rs::supersede` for full semantics. Returns
    /// `Err` if either key is missing, `old_key == new_key`, or the old
    /// record is already superseded.
    pub fn supersede(
        &self,
        namespace: JsValue,
        old_key: JsValue,
        new_key: JsValue,
    ) -> Result<(), JsValue> {
        let namespace = js_string_arg(namespace, "namespace")?;
        let old_key = js_string_arg(old_key, "old_key")?;
        let new_key = js_string_arg(new_key, "new_key")?;
        let _g = enter(&self.op_gate)?;
        self.inner
            .supersede(&namespace, &old_key, &new_key)
            .map_err(to_js_err)?;
        self.mark_invalid();
        Ok(())
    }

    /// Search namespace-scoped memory records by vector similarity from an
    /// existing key, without supplying a query vector. The source record
    /// itself is excluded from the results.
    pub fn similar_to_key(
        &self,
        namespace: JsValue,
        key: JsValue,
        top_k: usize,
    ) -> Result<JsValue, JsValue> {
        let namespace = js_string_arg(namespace, "namespace")?;
        let key = js_string_arg(key, "key")?;
        let _g = enter(&self.op_gate)?;
        let hits = self
            .inner
            .similar_to_key(&namespace, &key, clamp_top_k_warn(top_k))
            .map_err(to_js_err)?;
        let arr = js_sys::Array::new();
        for hit in hits {
            arr.push(&Self::search_hit_to_js(hit));
        }
        Ok(arr.into())
    }

    /// Search across multiple namespaces in a single call. Results from
    /// each namespace are merged and sorted by descending score, capped
    /// at `request.top_k` globally.
    ///
    /// Accepts the same `SearchRequest` shape as `search()`; the
    /// `namespace` field on the request is ignored — pass `namespaces`
    /// instead.
    pub fn search_multi(&self, namespaces: JsValue, request: JsValue) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let ns_vec: Vec<String> = from_js(namespaces)?;
        let req: SearchRequest = from_js(request)?;
        if req.query_vector.len() > MAX_F32_VEC_LEN {
            return Err(to_js_err(Error::InvalidInput(format!(
                "query vector length {} exceeds max {}",
                req.query_vector.len(),
                MAX_F32_VEC_LEN
            ))));
        }
        validate_vector_finitude(&req.query_vector).map_err(to_js_err)?;
        let mut vanta_req = req.into_memory_search_request(false).map_err(to_js_err)?;
        // search_multi scopes by the `namespaces` argument, not the request field.
        vanta_req.namespace.clear();
        let ns_refs: Vec<&str> = ns_vec.iter().map(String::as_str).collect();
        let hits = self
            .inner
            .search_multi(&ns_refs, vanta_req)
            .map_err(to_js_err)?;
        let arr = js_sys::Array::new();
        for hit in hits {
            arr.push(&Self::search_hit_to_js(hit));
        }
        Ok(arr.into())
    }

    /// Export all records across all namespaces to the given path.
    pub fn export_all(&self, path: JsValue) -> Result<JsValue, JsValue> {
        let path = js_string_arg(path, "path")?;
        let _g = enter(&self.op_gate)?;
        let report = self.inner.export_all(&path).map_err(to_js_err)?;
        to_js(&report)
    }

    /// Import records from a JS array of memory record objects.
    pub fn import_records(&self, records: JsValue) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let records: Vec<MemoryRecord> = from_js(records)?;
        if records.len() > MAX_BATCH_SIZE {
            return Err(to_js_err(Error::InvalidInput(format!(
                "record batch size {} exceeds max {}",
                records.len(),
                MAX_BATCH_SIZE
            ))));
        }
        let report = self
            .inner
            .import_records(records, false)
            .map_err(to_js_err)?;
        self.mark_invalid();
        to_js(&report)
    }

    /// Import records from a JSON file at the given path.
    pub fn import_file(&self, path: JsValue) -> Result<JsValue, JsValue> {
        let path = js_string_arg(path, "path")?;
        let _g = enter(&self.op_gate)?;
        let report = self.inner.import_file(&path, false).map_err(to_js_err)?;
        self.mark_invalid();
        to_js(&report)
    }

    /// Bulk-import records from a binary .vdbdump file.
    /// Returns a report object with total_records, batches_committed, duration_ms.
    pub fn bulk_import(&self, path: JsValue) -> Result<JsValue, JsValue> {
        let path = js_string_arg(path, "path")?;
        let _g = enter(&self.op_gate)?;
        let report = self.inner.bulk_import_file(&path).map_err(to_js_err)?;
        self.mark_invalid();
        to_js(&report)
    }

    /// Bulk-import records from binary bytes (.vdbdump format).
    /// Accepts a Uint8Array and returns a report object.
    pub fn bulk_import_bytes(&self, data: &[u8]) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let mut cursor = std::io::Cursor::new(data);
        let report = self
            .inner
            .bulk_import_stream(&mut cursor)
            .map_err(to_js_err)?;
        self.mark_invalid();
        to_js(&report)
    }

    /// Rebuild the HNSW index and return a rebuild report.
    pub fn rebuild_index(&self) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let report = self.inner.rebuild_index().map_err(to_js_err)?;
        to_js(&report)
    }

    /// Paginated HNSW rebuild from text records.
    ///
    /// Iterates through memory records in batches (max 1000) using the
    /// cursor-based list() API to prevent OOM on large namespaces.
    pub fn reindex_hnsw_from_text(
        &self,
        namespace: JsValue,
        page_size: Option<usize>,
    ) -> Result<JsValue, JsValue> {
        let namespace = js_string_arg(namespace, "namespace")?;
        let _g = enter(&self.op_gate)?;
        let report = self
            .inner
            .reindex_hnsw_from_text(&namespace, page_size)
            .map_err(to_js_err)?;
        self.mark_invalid();
        to_js(&report)
    }

    /// Compact the storage layout and return the number of freed bytes.
    pub fn compact_layout(&self) -> Result<u64, JsValue> {
        let _g = enter(&self.op_gate)?;
        self.inner.compact_layout().map_err(to_js_err)
    }

    /// Run a text index consistency audit for an optional namespace.
    pub fn audit_text_index(&self, namespace: JsValue) -> Result<JsValue, JsValue> {
        let namespace = js_optional_string_arg(namespace, "namespace")?;
        let _g = enter(&self.op_gate)?;
        let report = self
            .inner
            .audit_text_index(namespace.as_deref())
            .map_err(to_js_err)?;
        to_js(&report)
    }

    /// Run a deep text index consistency audit for an optional namespace.
    pub fn audit_text_index_deep(&self, namespace: JsValue) -> Result<JsValue, JsValue> {
        let namespace = js_optional_string_arg(namespace, "namespace")?;
        let _g = enter(&self.op_gate)?;
        let report = self
            .inner
            .audit_text_index_deep(namespace.as_deref())
            .map_err(to_js_err)?;
        to_js(&report)
    }

    /// Repair the text index and return a repair report.
    pub fn repair_text_index(&self) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let report = self.inner.repair_text_index().map_err(to_js_err)?;
        to_js(&report)
    }

    /// Flush engine-internal buffers.
    ///
    /// NOTE (H-05): this is NOT a durability guarantee in the browser — the
    /// engine backend here may be purely in-memory. Persisted state only
    /// becomes durable after an explicit `save()` / `save_idb()` call.
    /// Emits a console warning when no persistent backend is attached.
    pub fn flush(&self) -> Result<(), JsValue> {
        let _g = enter(&self.op_gate)?;
        if self.opfs.is_none() {
            console_warn(
                "Client.flush(): engine buffers flushed, but this is not a durability \
                 guarantee in the browser — call save() / save_idb() to persist.",
            );
        }
        self.inner.flush().map_err(to_js_err)
    }

    /// Compact the write-ahead log.
    pub fn compact_wal(&self) -> Result<(), JsValue> {
        let _g = enter(&self.op_gate)?;
        self.inner.compact_wal().map_err(to_js_err)
    }

    /// Purge expired records and return the number actually removed (a record
    /// re-written between the expiry scan and the delete is deferred to a later
    /// sweep, so the count can be lower than the number of expired candidates).
    pub fn purge_expired(&self) -> Result<u64, JsValue> {
        let _g = enter(&self.op_gate)?;
        let removed = self.inner.purge_expired().map_err(to_js_err)?;
        if removed > 0 {
            self.mark_invalid();
        }
        Ok(removed)
    }

    /// Return operational metrics as a JS object with stringified large numbers.
    pub fn operational_metrics(&self) -> Result<JsValue, JsValue> {
        let _g = enter(&self.op_gate)?;
        let metrics = self.inner.operational_metrics();
        let js: JsOperationalMetrics = metrics.into();
        to_js(&js)
    }

    /// Execute a raw DSL query string and return the result.
    pub fn query(&self, query: JsValue) -> Result<JsValue, JsValue> {
        let query = js_string_arg(query, "query")?;
        let _g = enter(&self.op_gate)?;
        let result = self.inner.query(&query).map_err(to_js_err)?;
        to_js(&result)
    }

    /// Parse an IQL statement into its canonical AST JSON, without executing it.
    ///
    /// Same projection the Rust core produces (`docs/api/IQL.md` §AST JSON,
    /// pinned by `src/parser/mod.rs::tests::test_ast_json_projection_shape`).
    /// The JS object is built by parsing the core's own JSON text, so the
    /// *shape* matches exactly — enum tagging (`{"Query": {...}}`), tuple
    /// variants as arrays and the additive `null` fields — with no hand-written
    /// projection here.
    ///
    /// **Ids are exact:** the six `u128` id fields (`node_id`, `source_id`,
    /// `target_id`, `thread_id`) serialize as decimal strings (ADR-0062), so
    /// they survive `JSON.parse` bit-exact — keep them as strings.
    ///
    /// **`Int` literals are not:** a JSON *number* becomes an IEEE-754 double,
    /// so `Int` values above 2^53 lose precision (`AstJson` in
    /// `vantadb_wasm.d.ts`).
    ///
    /// Pure: never touches the engine, so it works on a closed client.
    pub fn parse(&self, query: JsValue) -> Result<JsValue, JsValue> {
        let query = js_string_arg(query, "query")?;
        // FIND-722: the core owns the parse-error formatter, so this surface
        // reports the same positioned `Error::IqlParse` as `query()`.
        let statement = vantadb::executor::parse_iql(query.trim_start()).map_err(to_js_err)?;
        let json = serde_json::to_string(&statement).map_err(|e| {
            to_js_err(Error::InvalidInput(format!(
                "AST JSON serialization failed: {e}"
            )))
        })?;
        js_sys::JSON::parse(&json)
    }

    /// Insert a graph node with optional content, vector, and fields.
    pub fn insert_node(
        &self,
        id: JsValue,
        content: JsValue,
        vector: JsValue,
        fields: JsValue,
    ) -> Result<(), JsValue> {
        let id = js_string_arg(id, "id")?;
        let content = js_optional_string_arg(content, "content")?;
        let vector = js_optional_f32_array_arg(vector, "vector")?;
        if let Some(ref v) = vector {
            if v.len() > MAX_F32_VEC_LEN {
                return Err(to_js_err(Error::InvalidInput(format!(
                    "vector length {} exceeds max {}",
                    v.len(),
                    MAX_F32_VEC_LEN
                ))));
            }
            validate_vector_finitude(v).map_err(to_js_err)?;
        }
        let fields: Fields = if fields.is_undefined() || fields.is_null() {
            Fields::new()
        } else {
            from_js(fields)?
        };
        let input = NodeInput {
            id: parse_node_id(&id)?,
            content,
            vector,
            fields,
        };
        let _g = enter(&self.op_gate)?;
        self.inner.insert_node(input).map_err(to_js_err)
    }

    /// Retrieve a graph node by its numeric ID (decimal string).
    pub fn get_node(&self, id: JsValue) -> Result<JsValue, JsValue> {
        let id = js_string_arg(id, "id")?;
        let _g = enter(&self.op_gate)?;
        let node: Option<NodeRecord> = self
            .inner
            .get_node(parse_node_id(&id)?)
            .map_err(to_js_err)?;
        let js: Option<JsNodeRecord> = node.map(Into::into);
        to_js(&js)
    }

    /// Delete a graph node by ID with an associated reason string.
    pub fn delete_node(&self, id: JsValue, reason: JsValue) -> Result<(), JsValue> {
        let id = js_string_arg(id, "id")?;
        let reason = js_string_arg(reason, "reason")?;
        let _g = enter(&self.op_gate)?;
        self.inner
            .delete_node(parse_node_id(&id)?, &reason)
            .map_err(to_js_err)
    }

    /// Add a directed edge between two graph nodes with an optional weight
    /// and creation timestamp (Unix ms).
    pub fn add_edge(
        &self,
        source_id: JsValue,
        target_id: JsValue,
        label: JsValue,
        weight: Option<f32>,
        created_at_ms: Option<u64>,
    ) -> Result<(), JsValue> {
        let source_id = js_string_arg(source_id, "source_id")?;
        let target_id = js_string_arg(target_id, "target_id")?;
        let label = js_string_arg(label, "label")?;
        let _g = enter(&self.op_gate)?;
        self.inner
            .add_edge(
                parse_node_id(&source_id)?,
                parse_node_id(&target_id)?,
                &label,
                weight,
                created_at_ms,
            )
            .map_err(to_js_err)
    }

    /// Remove all edges between two graph nodes with the given label
    /// (both directions).
    pub fn remove_edge(
        &self,
        source_id: JsValue,
        target_id: JsValue,
        label: JsValue,
    ) -> Result<(), JsValue> {
        let source_id = js_string_arg(source_id, "source_id")?;
        let target_id = js_string_arg(target_id, "target_id")?;
        let label = js_string_arg(label, "label")?;
        let _g = enter(&self.op_gate)?;
        self.inner
            .remove_edge(
                parse_node_id(&source_id)?,
                parse_node_id(&target_id)?,
                &label,
            )
            .map_err(to_js_err)?;
        self.mark_invalid();
        Ok(())
    }

    /// Recover nodes shadow-archived by a summary node (wiki summary
    /// lifecycle): scans the tombstone partition for nodes with a
    /// `belonged_to` edge targeting `summary_id`, re-activates them, and
    /// returns the recovered records (empty array when none match).
    pub fn recover_archived_nodes(&self, summary_id: JsValue) -> Result<JsValue, JsValue> {
        let summary_id = js_string_arg(summary_id, "summary_id")?;
        let _g = enter(&self.op_gate)?;
        let records = self
            .inner
            .recover_archived_nodes(parse_node_id(&summary_id)?)
            .map_err(to_js_err)?;
        let js: Vec<JsNodeRecord> = records.into_iter().map(Into::into).collect();
        self.mark_invalid();
        to_js(&js)
    }

    /// Perform a breadth-first traversal from the given root node IDs.
    pub fn graph_bfs(
        &self,
        roots: JsValue,
        max_depth: usize,
        direction: JsValue,
    ) -> Result<JsValue, JsValue> {
        let roots = js_string_array_arg(roots, "roots")?;
        let dir = parse_direction(&js_string_arg(direction, "direction")?)?;
        let roots: Vec<u128> = roots
            .into_iter()
            .map(|r| parse_node_id(&r))
            .collect::<Result<Vec<u128>, JsValue>>()?;
        let _g = enter(&self.op_gate)?;
        let result = self
            .inner
            .graph_bfs(&roots, max_depth, dir)
            .map_err(to_js_err)?;
        to_js(&result)
    }

    /// Perform a depth-first traversal from the given root node IDs.
    pub fn graph_dfs(
        &self,
        roots: JsValue,
        max_depth: usize,
        direction: JsValue,
    ) -> Result<JsValue, JsValue> {
        let roots = js_string_array_arg(roots, "roots")?;
        let dir = parse_direction(&js_string_arg(direction, "direction")?)?;
        let roots: Vec<u128> = roots
            .into_iter()
            .map(|r| parse_node_id(&r))
            .collect::<Result<Vec<u128>, JsValue>>()?;
        let _g = enter(&self.op_gate)?;
        let result = self
            .inner
            .graph_dfs(&roots, max_depth, dir)
            .map_err(to_js_err)?;
        to_js(&result)
    }

    /// Compute a topological sort order starting from the given root node IDs.
    pub fn graph_topological_sort(&self, roots: JsValue) -> Result<JsValue, JsValue> {
        let roots = js_string_array_arg(roots, "roots")?;
        let roots: Vec<u128> = roots
            .into_iter()
            .map(|r| parse_node_id(&r))
            .collect::<Result<Vec<u128>, JsValue>>()?;
        let _g = enter(&self.op_gate)?;
        let result = self
            .inner
            .graph_topological_sort(&roots)
            .map_err(to_js_err)?;
        to_js(&result)
    }

    /// Return whether the subgraph reachable from the given roots forms a DAG.
    pub fn graph_is_dag(&self, roots: JsValue) -> Result<bool, JsValue> {
        let roots = js_string_array_arg(roots, "roots")?;
        let roots: Vec<u128> = roots
            .into_iter()
            .map(|r| parse_node_id(&r))
            .collect::<Result<Vec<u128>, JsValue>>()?;
        let _g = enter(&self.op_gate)?;
        self.inner.graph_is_dag(&roots).map_err(to_js_err)
    }

    /// Breadth-first traversal with optional edge label/time filtering
    /// (GRAFO-01).
    ///
    /// `filter` is `{labels?: number[], time_range?: [number, number]}` —
    /// only edges whose label id is in `labels` (and, when given, created
    /// inside the inclusive `time_range` window) are followed. `null`/
    /// `undefined` disables both filters. Delegates to the core
    /// `graph_bfs_filtered`; returns visited node ids in BFS order.
    pub fn graph_filtered_traversal(
        &self,
        roots: JsValue,
        max_depth: usize,
        direction: JsValue,
        filter: JsValue,
    ) -> Result<JsValue, JsValue> {
        let roots = js_string_array_arg(roots, "roots")?;
        let dir = parse_direction(&js_string_arg(direction, "direction")?)?;
        let roots: Vec<u128> = roots
            .into_iter()
            .map(|r| parse_node_id(&r))
            .collect::<Result<Vec<u128>, JsValue>>()?;
        let filter: Option<GraphTraversalFilter> = if filter.is_null() || filter.is_undefined() {
            None
        } else {
            Some(from_js(filter)?)
        };
        let (labels, time_range) = filter.map(|f| (f.labels, f.time_range)).unwrap_or_default();
        let _g = enter(&self.op_gate)?;
        let result = self
            .inner
            .graph_bfs_filtered(&roots, max_depth, dir, &labels, time_range)
            .map_err(to_js_err)?;
        to_js(&result)
    }

    /// Degree centrality (in/out counts) for the subgraph reachable from the
    /// given root node IDs (GRAFO-01). Returns an array of
    /// `{id, in_degree, out_degree}` entries (u128 ids as strings).
    pub fn graph_degree(&self, roots: JsValue) -> Result<JsValue, JsValue> {
        let roots = js_string_array_arg(roots, "roots")?;
        let roots: Vec<u128> = roots
            .into_iter()
            .map(|r| parse_node_id(&r))
            .collect::<Result<Vec<u128>, JsValue>>()?;
        let _g = enter(&self.op_gate)?;
        let degrees = self
            .inner
            .graph_degree_centrality(&roots)
            .map_err(to_js_err)?;
        let entries: Vec<GraphDegreeEntry> = degrees
            .into_iter()
            .map(|(id, (in_degree, out_degree))| GraphDegreeEntry {
                id: id.to_string(),
                in_degree,
                out_degree,
            })
            .collect();
        to_js(&entries)
    }

    /// Generate a text snippet with optional highlighting for a given query.
    pub fn generate_snippet(
        &self,
        payload: JsValue,
        text_query: JsValue,
        with_highlighting: bool,
    ) -> Option<String> {
        // Best-effort API (`Option`, not `Result`): a bad argument is a
        // "no snippet", never a trap.
        let payload = js_string_arg(payload, "payload").ok()?;
        let text_query = js_string_arg(text_query, "text_query").ok()?;
        let _g = enter(&self.op_gate).ok()?;
        self.inner
            .generate_snippet(&payload, &text_query, with_highlighting)
    }
}

static TRACING_INIT: AtomicBool = AtomicBool::new(false);

/// Console log level for the WASM tracing subscriber (FIND-238).
///
/// The core emits a `debug!` line for every env-var read during config
/// construction (`src/config.rs`), which flooded the console on
/// `Client.create()` while the subscriber ran with its builder default
/// (`TRACE`). Default is now `WARN`; set
/// `globalThis.VANTADB_LOG = "trace" | "debug" | "info" | "warn" | "error"`
/// **before the first client is created** to change it — the WASM analog of
/// the core's `RUST_LOG` gate (`src/console.rs`).
#[cfg(feature = "tracing-wasm")]
fn console_log_level() -> tracing::Level {
    js_sys::Reflect::get(&js_sys::global(), &"VANTADB_LOG".into())
        .ok()
        .and_then(|v| v.as_string())
        .and_then(|s| s.parse().ok())
        .unwrap_or(tracing::Level::WARN)
}

/// One-time process initialization: installs the panic hook and (when
/// `tracing-wasm` is enabled) the console tracing subscriber.
///
/// **Panic hook caveat (FIND-1140):** `console_error_panic_hook::set_once()`
/// calls `std::panic::set_hook` unconditionally on its first run, replacing any
/// previously installed hook (including `wasm-bindgen-test`'s own capture hook
/// for `#[should_panic(expected = "...")]`). It only logs diagnostics to
/// `console.error` before the WASM `unreachable` trap; it does **not** catch or
/// recover from panics.
fn init() {
    if !TRACING_INIT.swap(true, Ordering::Relaxed) {
        console_error_panic_hook::set_once();
        #[cfg(feature = "tracing-wasm")]
        tracing_wasm::set_as_global_default_with_config(
            tracing_wasm::WASMLayerConfigBuilder::new()
                .set_max_level(console_log_level())
                .build(),
        );
    }
}

/// Optional label/time filter for filtered graph traversal (GRAFO-01).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct GraphTraversalFilter {
    /// Only follow edges whose label id is in this set. Empty = no label filter.
    labels: Vec<u32>,
    /// Inclusive (from_ms, to_ms) window on edge creation time. Absent = no filter.
    time_range: Option<(u64, u64)>,
}

/// One degree-centrality entry (GRAFO-01). u128 ids don't serialize as JSON
/// object keys in serde_wasm_bindgen, so the map becomes an array of entries.
#[derive(Debug, Clone, Serialize)]
struct GraphDegreeEntry {
    id: String,
    in_degree: usize,
    out_degree: usize,
}

/// Canonical mapping from core `Error` to `VantaErrorCode`.
///
/// Ensures `Error::Serialization` is mapped to `VantaErrorCode::Serialization`
/// and NEVER to `Corrupt`. Also classifies quota exceeded errors as `QuotaExceeded`.
pub fn from_engine_error(err: &Error) -> VantaErrorCode {
    match err {
        Error::Serialization(_) => VantaErrorCode::Serialization,
        Error::DimensionMismatch { .. } => VantaErrorCode::DimensionMismatch,
        Error::NodeNotFound(_) | Error::NotFound { .. } => VantaErrorCode::NotFound,
        Error::Io(_) | Error::Wal(_) => VantaErrorCode::Io,
        Error::DatabaseBusy(_) => VantaErrorCode::TransactionConflict,
        Error::WALVersionMismatch { .. }
        | Error::IncompatibleFormat { .. }
        | Error::Schema(_)
        | Error::Restore(_)
        | Error::Backup(_) => VantaErrorCode::Corrupt,
        Error::InvalidInput(_)
        | Error::Validation { .. }
        | Error::Iql(_)
        | Error::IqlParse { .. } => VantaErrorCode::InvalidInput,
        _ => {
            let msg = err.to_string().to_ascii_lowercase();
            if msg.contains("quota exceeded") || msg.contains("quota_exceeded") {
                VantaErrorCode::QuotaExceeded
            } else if msg.contains("serialization") {
                VantaErrorCode::Serialization
            } else if msg.contains("dimension mismatch") {
                VantaErrorCode::DimensionMismatch
            } else if msg.contains("not found") {
                VantaErrorCode::NotFound
            } else if msg.contains("closed") || msg.contains("closing") {
                VantaErrorCode::Closed
            } else if msg.contains("corrupt") {
                VantaErrorCode::Corrupt
            } else {
                VantaErrorCode::from_code(err.code())
            }
        }
    }
}

/// Map an `Error` to a JS error carrying the structured canonical `[ERR_CODE:<code>]`
/// prefix and `.code` property.
fn to_js_err(e: Error) -> JsValue {
    let message = e.to_string();
    let vanta_code = from_engine_error(&e);
    let code_str = vanta_code.as_str();
    let formatted = format!("[ERR_CODE:{code_str}] {message}");
    let err = js_sys::Error::new(&formatted);
    let _ = js_sys::Reflect::set(&err, &"code".into(), &JsValue::from_str(code_str));
    let _ = js_sys::Reflect::set(
        &err,
        &"vanta_code".into(),
        &JsValue::from_f64(vanta_code.as_u32() as f64),
    );
    let _ = js_sys::Reflect::set(&err, &"raw_code".into(), &JsValue::from_str(e.code()));
    // FIND-722: an IQL parse error also carries its position as structured
    // fields (`line`/`col`, both 1-based) so TS callers never parse the message.
    if let Error::IqlParse { line, col, .. } = &e {
        let _ = js_sys::Reflect::set(&err, &"line".into(), &JsValue::from_f64(*line as f64));
        let _ = js_sys::Reflect::set(&err, &"col".into(), &JsValue::from_f64(*col as f64));
    }
    let _ = js_sys::Reflect::set(&err, &"message".into(), &JsValue::from_str(&formatted));
    err.into()
}

// ── CORE-02: graph-store persistence roundtrip (wasm-bindgen layer) ─────
//
// Contract: insert edge → IQL FROM returns it, across the same save/restore
// boundary the standalone Studio uses. Runs under `wasm-pack test --node`
// (no OPFS/IDB needed — the payload helpers are exercised directly).

#[cfg(all(test, target_arch = "wasm32"))]
mod core02_graph_persist_tests {
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    /// Nodes created via IQL (typed), edges via the binding graph API.
    fn seed_graph(db: &Client) {
        db.query(r#"INSERT NODE#1 TYPE Person {}"#.into())
            .expect("insert#1");
        db.query(r#"INSERT NODE#2 TYPE Person {}"#.into())
            .expect("insert#2");
        db.add_edge("1".into(), "2".into(), "knows".into(), Some(0.75), None)
            .expect("add_edge");
    }

    /// Read result helper: `{"Read": [nodeRecord...]}`.
    fn read_nodes(result: JsValue) -> Vec<(String, Vec<EdgeRecord>)> {
        let arr = js_sys::Reflect::get(&result, &"Read".into()).expect("Read variant");
        let arr = js_sys::Array::from(&arr);
        let mut out = Vec::new();
        for i in 0..arr.length() {
            let rec = arr.get(i);
            let id = js_sys::Reflect::get(&rec, &"id".into())
                .unwrap()
                .as_string()
                .unwrap();
            // Edges come through as plain JS objects; pull label/target back.
            let edges_js = js_sys::Reflect::get(&rec, &"edges".into()).unwrap();
            let edges_arr = js_sys::Array::from(&edges_js);
            let mut edges = Vec::new();
            for j in 0..edges_arr.length() {
                let e = edges_arr.get(j);
                edges.push(EdgeRecord {
                    target: js_sys::Reflect::get(&e, &"target".into())
                        .unwrap()
                        .as_string()
                        .unwrap()
                        .parse()
                        .unwrap(),
                    label: js_sys::Reflect::get(&e, &"label".into())
                        .unwrap()
                        .as_string()
                        .unwrap(),
                    weight: js_sys::Reflect::get(&e, &"weight".into())
                        .unwrap()
                        .as_f64()
                        .unwrap() as f32,
                    reverse: js_sys::Reflect::get(&e, &"reverse".into())
                        .unwrap()
                        .as_bool()
                        .unwrap_or(false),
                    created_at_ms: 0,
                    ..Default::default()
                });
            }
            out.push((id, edges));
        }
        out
    }

    #[wasm_bindgen_test]
    fn graph_roundtrip_through_snapshot_payload() {
        let db = Client::new(None).expect("db");
        seed_graph(&db);

        // In-session: IQL FROM sees the edge (MCP-29 scan path).
        let nodes = read_nodes(db.query("SELECT * FROM Person".into()).expect("query"));
        assert_eq!(nodes.len(), 2, "both persons visible in-session");
        let (_, alice_edges) = nodes.iter().find(|(id, _)| id == "1").expect("alice");
        assert!(
            alice_edges
                .iter()
                .any(|e| e.label == "knows" && e.target == 2),
            "edge visible to IQL in-session"
        );

        // Persistence boundary: snapshot → fresh engine → restore.
        let payload = db.graph_payload().expect("graph_payload");
        let db2 = Client::new(None).expect("db2");
        db2.restore_graph_payload(&payload).expect("restore");

        let nodes2 = read_nodes(db2.query("SELECT * FROM Person".into()).expect("query2"));
        assert_eq!(nodes2.len(), 2, "graph store must survive the snapshot");
        let (_, restored_edges) = nodes2.iter().find(|(id, _)| id == "1").expect("alice2");
        let edge = restored_edges
            .iter()
            .find(|e| e.label == "knows")
            .expect("edge survives restore");
        assert_eq!(edge.target, 2);
        assert!((edge.weight - 0.75).abs() < f32::EPSILON);
        assert!(!edge.reverse);

        // Directional traversal intact after restore (reverse flag preserved).
        let bfs = db2
            .graph_bfs(
                js_sys::Array::of1(&JsValue::from_str("1")).into(),
                1,
                JsValue::from_str("Forward"),
            )
            .expect("bfs");
        let visited = js_sys::Array::from(&bfs);
        assert!(
            visited.length() >= 2,
            "traversal reaches bob after restore, got {}",
            visited.length()
        );
    }
}

// ── H-08: cursor policy tests (string-u64) ─────────────────────────────
//
// Contract: cursors cross the JS boundary as decimal strings, never f64,
// so values beyond 2^53 keep their exact digits. Runs under
// `wasm-pack test --node` (pure JS-value plumbing, no OPFS needed).
#[cfg(all(test, target_arch = "wasm32"))]
mod cursor_policy_tests {
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen_test]
    fn next_cursor_serializes_as_decimal_string() {
        // 2^53 + 1 is not representable as f64 — the string must carry it.
        let big: u64 = (1u64 << 53) + 1;
        let v = next_cursor_to_js(Some(big));
        assert!(v.is_string(), "next_cursor must be a JS string");
        assert_eq!(
            v.as_string().as_deref(),
            Some("9007199254740993"),
            "exact digits must survive the boundary"
        );
    }

    #[wasm_bindgen_test]
    fn next_cursor_none_is_null() {
        let v = next_cursor_to_js(None);
        assert!(v.is_null());
    }

    #[wasm_bindgen_test]
    fn list_options_accepts_decimal_string_cursor() {
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(&obj, &"cursor".into(), &JsValue::from_str("12345")).unwrap();
        let opts: ListOptions = from_js(obj.into()).expect("string cursor parses");
        assert_eq!(opts.cursor, Some(12345));
    }

    #[wasm_bindgen_test]
    fn list_options_accepts_numeric_cursor_back_compat() {
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(&obj, &"cursor".into(), &JsValue::from_f64(7.0)).unwrap();
        let opts: ListOptions = from_js(obj.into()).expect("legacy numeric cursor parses");
        assert_eq!(opts.cursor, Some(7));
    }

    #[wasm_bindgen_test]
    fn list_options_rejects_garbage_cursor() {
        let obj = js_sys::Object::new();
        js_sys::Reflect::set(&obj, &"cursor".into(), &JsValue::from_str("not-a-number")).unwrap();
        assert!(from_js::<ListOptions>(obj.into()).is_err());
    }

    #[wasm_bindgen_test]
    fn flush_smoke_without_persistent_backend() {
        // H-05: flush stays callable with no OPFS attached; it must warn
        // (console side-effect not asserted here) and still return Ok.
        let db = Client::new(None).expect("db");
        db.flush().expect("flush without persistent backend");
    }
}

// ── WSM-01: OPFS silent-fallback elimination + capabilities.persistence fiel ──
//
// Contract: `rg -n "\.ok\(\)" vantadb/wasm/src/lib.rs` around
// `OpfsStorage::open` is 0 after fix; `connect_persistent` rejects when
// `navigator.storage.getDirectory` fails (no silent in-memory fallback);
// `capabilities().persistence` is faithful (new/open → false,
// connect_persistent/connect_idb/connect_worker → true).
#[cfg(all(test, target_arch = "wasm32"))]
mod wsm01_persistence_tests {
    use super::*;
    use js_sys::Reflect;
    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen_test]
    async fn connect_persistent_opfs_failure_propagates() {
        let global = js_sys::global();
        let navigator = match Reflect::get(&global, &"navigator".into()) {
            Ok(v) if !v.is_undefined() => v,
            _ => return, // no navigator → skip (not a browser)
        };
        let storage = match Reflect::get(&navigator, &"storage".into()) {
            Ok(v) if !v.is_undefined() => v,
            _ => return, // no storage → skip, OpfsStorage::open already fails
        };
        let orig = Reflect::get(&storage, &"getDirectory".into()).unwrap_or(JsValue::UNDEFINED);
        // Stub getDirectory to reject — simulates OPFS unavailable / permission
        // denied / private mode.
        let stub = js_sys::Function::new_no_args(
            "return Promise.reject(new TypeError('OPFS blocked for WSM-01 test'));",
        );
        Reflect::set(&storage, &"getDirectory".into(), &stub).expect("set stub");
        let result = Client::connect_persistent("wsm01_fail_test".into()).await;
        // Restore before asserting so later tests are not poisoned.
        if orig.is_undefined() {
            let _ = Reflect::set(&storage, &"getDirectory".into(), &JsValue::UNDEFINED);
        } else {
            let _ = Reflect::set(&storage, &"getDirectory".into(), &orig);
        }
        assert!(
            result.is_err(),
            "connect_persistent must reject when OPFS getDirectory fails (no silent in-memory fallback)"
        );
        let err = result.err().expect("err");
        let msg = js_sys::Error::from(err)
            .message()
            .as_string()
            .unwrap_or_default();
        assert!(
            msg.contains("OPFS unavailable")
                || msg.contains("OPFS blocked")
                || msg.contains("getDirectory"),
            "error must be descriptive about OPFS failure, got: {msg}"
        );
    }

    #[wasm_bindgen_test]
    fn capabilities_persistence_fidelity_in_memory() {
        let db = Client::new(None).expect("new");
        let caps_js = db.capabilities().expect("capabilities");
        let caps: serde_json::Value =
            serde_wasm_bindgen::from_value(caps_js).expect("deserialize caps");
        assert_eq!(
            caps["persistence"],
            serde_json::Value::Bool(false),
            "Client::new in-memory must report persistence:false, got {caps}"
        );
        let db2 = Client::open("wsm01_open_test".into()).expect("open");
        let caps2_js = db2.capabilities().expect("caps2");
        let caps2: serde_json::Value =
            serde_wasm_bindgen::from_value(caps2_js).expect("deserialize caps2");
        assert_eq!(
            caps2["persistence"],
            serde_json::Value::Bool(false),
            "Client::open in-memory must report persistence:false, got {caps2}"
        );
    }

    #[wasm_bindgen_test]
    async fn capabilities_persistence_fidelity_idb() {
        if !IdbStorage::is_available() {
            return;
        }
        let db = Client::connect_idb("wsm01_idb_caps".into())
            .await
            .expect("connect_idb");
        let caps_js = db.capabilities().expect("caps");
        let caps: serde_json::Value =
            serde_wasm_bindgen::from_value(caps_js).expect("deserialize caps");
        assert_eq!(
            caps["persistence"],
            serde_json::Value::Bool(true),
            "Client::connect_idb must report persistence:true, got {caps}"
        );
        // Cleanup to avoid leaking state across tests.
        let _ = db.delete_idb().await;
    }

    #[wasm_bindgen_test]
    async fn connect_persistent_success_reports_persistence_true() {
        // Only runs when OPFS is actually available in this browser/Node env.
        if !OpfsStorage::is_available() {
            return;
        }
        // Probe OPFS availability without stubbing — try to open a scratch dir.
        let probe = OpfsStorage::open("wsm01_probe").await;
        let _ = probe; // we only care that we don't poison global state
                       // If probe succeeded, the real connect should also succeed and report true.
                       // Use a fresh path to avoid probe leftovers.
        let path = "wsm01_persist_true_probe";
        let db = match Client::connect_persistent(path.into()).await {
            Ok(d) => d,
            Err(_) => return, // OPFS present but failed for this path — skip
        };
        let caps_js = db.capabilities().expect("caps");
        let caps: serde_json::Value =
            serde_wasm_bindgen::from_value(caps_js).expect("deserialize caps");
        assert_eq!(
            caps["persistence"],
            serde_json::Value::Bool(true),
            "Client::connect_persistent success must report persistence:true, got {caps}"
        );
        // Cleanup OPFS file if any was created (load wrote nothing, but delete dir entry)
        // Best-effort: delete the test dir files via raw OpfsStorage if possible.
        if let Ok(s) = OpfsStorage::open(path).await {
            let _ = s.delete_file("db_state.json").await;
            let _ = s.delete_file("graph_state.json").await;
        }
    }
}

/// FIND-1020: the `worker_*` routes validate `path` **before** touching the
/// worker (or the gate), so a non-string is a catchable `TypeError` naming the
/// argument instead of a wasm-bindgen trap. These four methods only exist when
/// the `opfs` feature is compiled in, hence the extra `cfg`.
#[cfg(all(test, target_arch = "wasm32", feature = "opfs"))]
mod find1020_worker_arg_tests {
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    fn message_of(err: JsValue) -> String {
        js_sys::Error::from(err)
            .message()
            .as_string()
            .unwrap_or_default()
    }

    #[wasm_bindgen_test]
    async fn worker_routes_reject_a_non_string_path() {
        let db = Client::new(None).expect("client");
        let err = db
            .worker_read(JsValue::from_f64(5.0))
            .await
            .expect_err("worker_read must reject a number");
        assert!(
            message_of(err).contains("path must be a string"),
            "worker_read must name the argument"
        );
        let err = db
            .worker_write(JsValue::from_f64(5.0), Vec::new())
            .await
            .expect_err("worker_write must reject a number");
        assert!(
            message_of(err).contains("path must be a string"),
            "worker_write must name the argument"
        );
        let err = db
            .worker_delete(JsValue::from_f64(5.0))
            .await
            .expect_err("worker_delete must reject a number");
        assert!(
            message_of(err).contains("path must be a string"),
            "worker_delete must name the argument"
        );
    }

    #[wasm_bindgen_test]
    async fn connect_worker_rejects_a_non_string_path() {
        // Validation runs before the `spawnOpfsWorker` lookup, so this rejects
        // with the type error even with no bridge registered.
        let err = Client::connect_worker(JsValue::from_f64(5.0))
            .await
            .err()
            .expect("connect_worker must reject a number");
        assert!(
            message_of(err).contains("path must be a string"),
            "connect_worker must name the argument"
        );
    }
}

/// Decode an `Option<Vec<f32>>` argument (a `Float32Array` or a plain
/// `number[]`; `null`/`undefined` mean absent), rejecting anything else with a
/// `TypeError` naming the argument (FIND-1020).
///
/// `Option<Vec<f32>>` used to be **silently dropped** for a non-array: the glue
/// read a length of 0 and the engine stored/ran with no vector at all
/// (`insert_node(1, null, 5)` → `vector_dimensions: 0`, measured 2026-12-06), so
/// a wrong argument looked like a valid one.
fn js_optional_f32_array_arg(value: JsValue, arg: &str) -> Result<Option<Vec<f32>>, JsValue> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    if !js_sys::Array::is_array(&value) && !value.is_instance_of::<js_sys::Float32Array>() {
        return Err(js_sys::TypeError::new(&format!(
            "{arg} must be a Float32Array or a number[] (got {})",
            typeof_name(&value)
        ))
        .into());
    }
    Ok(Some(js_sys::Float32Array::from(value).to_vec()))
}

/// Parse a traversal direction string (FIND-1020: `direction` used to be a
/// `&str` parameter, so it trapped before this match could run).
fn parse_direction(direction: &str) -> Result<TraversalDirection, JsValue> {
    match direction {
        "Forward" => Ok(TraversalDirection::Forward),
        "Reverse" => Ok(TraversalDirection::Reverse),
        "Both" => Ok(TraversalDirection::Both),
        _ => Err(JsValue::from_str(&format!(
            "invalid direction '{direction}': expected 'Forward', 'Reverse', or 'Both'"
        ))),
    }
}

/// Parse a graph node id from a JS string.
///
/// Node ids are u128 in the core SDK; JS Numbers lose precision above 2^53 and
/// cannot represent ids above 2^64, so the WASM API takes ids as decimal
/// strings (strings in, strings out — matches ERR-025 MCP and ERR-023 Python).
fn parse_node_id(id: &str) -> Result<u128, JsValue> {
    id.parse::<u128>().map_err(|_| {
        to_js_err(Error::InvalidInput(format!(
            "invalid node id '{id}': expected a decimal u128 string"
        )))
    })
}

fn memory_record_to_js(rec: MemoryRecord) -> JsValue {
    let obj = js_sys::Object::new();
    js_sys::Reflect::set(&obj, &"namespace".into(), &rec.namespace.into()).ok();
    js_sys::Reflect::set(&obj, &"key".into(), &rec.key.into()).ok();
    js_sys::Reflect::set(&obj, &"payload".into(), &rec.payload.into()).ok();
    js_sys::Reflect::set(
        &obj,
        &"created_at_ms".into(),
        &rec.created_at_ms.to_string().into(),
    )
    .ok();
    js_sys::Reflect::set(
        &obj,
        &"updated_at_ms".into(),
        &rec.updated_at_ms.to_string().into(),
    )
    .ok();
    js_sys::Reflect::set(&obj, &"version".into(), &rec.version.to_string().into()).ok();
    js_sys::Reflect::set(&obj, &"node_id".into(), &rec.node_id.to_string().into()).ok();
    if let Some(ref vector) = rec.vector {
        // PERF-08 / P2-7: sanitize NaN/Inf → 0.0 (JSON/JS cannot represent
        // NaN or Infinity as f32), then bulk-copy into a Float32Array instead
        // of letting serde_wasm_bindgen build a JS number[] element-by-element
        // (one `Array::new()` + one push per f32). This is the hot path hit on
        // every search/list/put record.
        //
        // This is a COPY, not a view (FIND-549): `Float32Array::new_with_length`
        // allocates a fresh ArrayBuffer and `copy_from` memcpys into it. A real
        // view (`Float32Array::view`, unsafe) would alias the wasm heap and
        // dangle on the next memory growth, so it is not an option for a value
        // that outlives this call.
        //
        // WSM-12: count replaced elements in a single fetch_add to keep the
        // hot path branch-light. NaN/Inf from upstream embeddings is the bug
        // signal we want to surface via `operational_metrics()`.
        let mut sanitized_hits: u64 = 0;
        let sanitized: Vec<f32> = vector
            .iter()
            .map(|x| {
                if x.is_nan() || x.is_infinite() {
                    sanitized_hits += 1;
                    0.0
                } else {
                    *x
                }
            })
            .collect();
        if sanitized_hits > 0 {
            record_nan_sanitization(sanitized_hits);
        }
        let arr = js_sys::Float32Array::new_with_length(sanitized.len() as u32);
        arr.copy_from(&sanitized);
        js_sys::Reflect::set(&obj, &"vector".into(), &arr).ok();
    }
    if let Some(expires_at) = rec.expires_at_ms {
        js_sys::Reflect::set(
            &obj,
            &"expires_at_ms".into(),
            &expires_at.to_string().into(),
        )
        .ok();
    }
    // SCH-04 (ADR-046 §D2): confidence fields — class as the serde wire name
    // ("Asserted"/"Derived"), score as f64, optional last-validated timestamp
    // as a decimal string (policy string-u64, same as `expires_at_ms`), and
    // the parent keys (`[]` for asserted).
    js_sys::Reflect::set(
        &obj,
        &"confidence_class".into(),
        &rec.confidence_class.as_wire_str().into(),
    )
    .ok();
    js_sys::Reflect::set(&obj, &"confidence".into(), &(rec.confidence as f64).into()).ok();
    if let Some(validated_at) = rec.last_validated_at_ms {
        js_sys::Reflect::set(
            &obj,
            &"last_validated_at_ms".into(),
            &validated_at.to_string().into(),
        )
        .ok();
    }
    let derived_from = js_sys::Array::new();
    for parent in &rec.derived_from {
        derived_from.push(&parent.as_str().into());
    }
    js_sys::Reflect::set(&obj, &"derived_from".into(), &derived_from).ok();
    // SCH-07 (ADR-046 §D2/§D3/§D5): bitemporal + quarantine fields. u64s
    // travel as decimal strings (policy string-u64, same as `expires_at_ms`);
    // optional fields are omitted when `None` (same convention).
    js_sys::Reflect::set(
        &obj,
        &"valid_at_ms".into(),
        &rec.valid_at_ms.to_string().into(),
    )
    .ok();
    if let Some(invalid_at) = rec.invalid_at_ms {
        js_sys::Reflect::set(
            &obj,
            &"invalid_at_ms".into(),
            &invalid_at.to_string().into(),
        )
        .ok();
    }
    if let Some(quarantined_at) = rec.quarantined_at_ms {
        js_sys::Reflect::set(
            &obj,
            &"quarantined_at_ms".into(),
            &quarantined_at.to_string().into(),
        )
        .ok();
    }
    if let Some(reason) = &rec.quarantine_reason {
        js_sys::Reflect::set(&obj, &"quarantine_reason".into(), &reason.as_str().into()).ok();
    }
    if let Some(by) = &rec.quarantined_by {
        js_sys::Reflect::set(&obj, &"quarantined_by".into(), &by.as_str().into()).ok();
    }
    if let Some(due) = rec.quarantine_review_due_ms {
        js_sys::Reflect::set(
            &obj,
            &"quarantine_review_due_ms".into(),
            &due.to_string().into(),
        )
        .ok();
    }
    // FIND-482: emit superseded_by and superseded_at_ms (ADR-028)
    if let Some(by) = &rec.superseded_by {
        js_sys::Reflect::set(&obj, &"superseded_by".into(), &by.as_str().into()).ok();
    }
    if let Some(at) = rec.superseded_at_ms {
        js_sys::Reflect::set(&obj, &"superseded_at_ms".into(), &at.to_string().into()).ok();
    }
    // FIND-532: use Serializer::json_compatible() for plain JS object parity with Node
    if let Ok(meta) = rec
        .metadata
        .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
    {
        js_sys::Reflect::set(&obj, &"metadata".into(), &meta).ok();
    } else {
        // WSM-11: silent metadata error (serialization failure) was a
        // data-loss path. Bump the counter so JS callers can detect it via
        // operational_metrics(). Keeping the `metadata` field absent preserves
        // backward compat with existing TS glue that expects optional metadata.
        record_metadata_drop(1);
    }
    JsValue::from(&obj)
}

fn from_js<T: serde::de::DeserializeOwned>(val: JsValue) -> Result<T, JsValue> {
    serde_wasm_bindgen::from_value(val).map_err(|e| js_sys::Error::new(&e.to_string()).into())
}

/// Coerce a JS argument to a Rust `String`, rejecting non-strings with a JS
/// `TypeError` (FIND-243).
///
/// `&str` parameters are decoded by the wasm-bindgen glue (`passStringToWasm0`)
/// *before* any Rust code runs: a non-string argument is read as a pointer +
/// `undefined` length, so the glue traps with `memory access out of bounds`
/// instead of reporting a type error. Taking `JsValue` and validating here
/// turns that memory corruption into a normal, catchable `TypeError` while the
/// hand-written `.d.ts` (`src/vantadb_wasm.d.ts`) keeps the `string` type.
fn js_string_arg(value: JsValue, arg: &str) -> Result<String, JsValue> {
    if let Some(s) = value.as_string() {
        return Ok(s);
    }
    // Reject everything else with a precise error. Note: a boxed `String`
    // (`new String("x")`, a lint-level mistake in TS) is refused too — the old
    // `&str` glue happened to accept it, but it is not a `string`, and
    // detecting it would mean Reflect-walking `String.prototype` on every
    // rejected argument. Documented + tested as intentional (FIND-243).
    // ponytail: an `&str` param borrowed the JS string (zero alloc); this path
    // allocates one Rust `String` per arg. Acceptable — it buys a correct
    // error instead of a trap.
    let got = typeof_name(&value);
    Err(js_sys::TypeError::new(&format!(
        "{arg} must be a string (got {got}); wasm-bindgen decodes string arguments in the glue \
         before any Rust code runs, so a non-string never reaches a guard inside the function \
         (FIND-243, FIND-1020)"
    ))
    .into())
}

/// `typeof` of a JS value as a `String`, for error messages.
fn typeof_name(value: &JsValue) -> String {
    value
        .js_typeof()
        .as_string()
        .unwrap_or_else(|| "unknown".to_string())
}

/// Coerce an **optional** JS argument to `Option<String>` (FIND-1020).
///
/// `undefined`/`null` mean "absent"; anything else must be a string. A
/// `namespace: Option<String>` parameter would trap exactly like `&str`: the
/// glue decodes the string before Rust runs (`audit_text_index(5)` →
/// `memory access out of bounds`, measured 2026-12-06).
fn js_optional_string_arg(value: JsValue, arg: &str) -> Result<Option<String>, JsValue> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    js_string_arg(value, arg).map(Some)
}

/// Decode a `string[]` argument (graph roots), rejecting a non-array or a
/// non-string element with a `TypeError` naming the argument and the index
/// (FIND-1020).
///
/// `Vec<String>` is **worse than a trap**: for a non-array the glue reads a
/// length of 0 and the function runs over an empty root set, so
/// `graph_degree(5)` answered over the whole graph instead of failing
/// (measured 2026-12-06). A wrong answer is not a diagnosis.
fn js_string_array_arg(value: JsValue, arg: &str) -> Result<Vec<String>, JsValue> {
    if !js_sys::Array::is_array(&value) {
        return Err(js_sys::TypeError::new(&format!(
            "{arg} must be an array of strings (got {})",
            typeof_name(&value)
        ))
        .into());
    }
    let arr = js_sys::Array::from(&value);
    let mut out = Vec::with_capacity(arr.length() as usize);
    for (i, item) in arr.iter().enumerate() {
        match item.as_string() {
            Some(s) => out.push(s),
            None => {
                return Err(js_sys::TypeError::new(&format!(
                    "{arg}[{i}] must be a string (got {})",
                    typeof_name(&item)
                ))
                .into())
            }
        }
    }
    Ok(out)
}

fn to_js<T: serde::Serialize>(val: &T) -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(val).map_err(|e| js_sys::Error::new(&e.to_string()).into())
}
// ponytail: P2-7 RESUELTO por PERF-08 — memory_record_to_js emite `vector` como
// Float32Array con un memcpy (js_sys::Float32Array + copy_from) en vez de
// serde_wasm_bindgen::to_value(&Vec<f32>), que arma un `Array::new()` + un push
// por elemento en el hot path de search/list/put. Mismo shape.
// NO es zero-copy (FIND-549): el ArrayBuffer es nuevo en cada record. Lo que
// cuesta por vector es un `Vec<f32>` saneado + el Float32Array + 1 memcpy; un
// `Float32Array::view` sobre el heap wasm quedaría colgando en el próximo
// memory.grow, así que ese techo es el definitivo mientras el valor sobreviva
// al call.
// Input zero-copy (from_js) queda pendiente: requiere tocar el parseo de
// MemoryInput/NodeInput (fuera del scope de PERF-08).

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_bindgen_test::*;

    // Tests use #[wasm_bindgen_test] which supports both sync and async
    // functions. Async tests run inside the browser's microtask queue;
    // wasm-bindgen-test handles the executor. These tests require a
    // browser environment — run with `wasm-pack test --chrome`.

    fn create_db() -> Client {
        Client::new(None).expect("failed to create Client")
    }

    /// Serialize a serde value into a JS value with the JSON-compatible
    /// serializer (plain objects). serde-wasm-bindgen 0.6's default serializer
    /// turns maps into ES2015 `Map` instances, which `from_value` cannot read
    /// as struct fields ("missing field ..." errors).
    fn json_to_js<T: serde::Serialize>(value: &T) -> JsValue {
        serde::Serialize::serialize(value, &serde_wasm_bindgen::Serializer::json_compatible())
            .expect("json to js value")
    }

    #[wasm_bindgen_test]
    fn test_put_and_get() {
        let db = create_db();
        let input = json_to_js(&serde_json::json!({
            "namespace": "test",
            "key": "hello",
            "payload": "world"
        }));
        db.put(input).unwrap();
        let got = db.get("test".into(), "hello".into()).unwrap();
        assert!(!got.is_null());
    }

    // ── Basic CRUD Operations ──

    #[wasm_bindgen_test]
    fn test_get_nonexistent() {
        let db = create_db();
        let got = db.get("nosuch".into(), "nonexistent".into()).unwrap();
        assert!(got.is_null());
    }

    #[wasm_bindgen_test]
    fn test_delete_record() {
        let db = create_db();
        let input = json_to_js(&serde_json::json!({
            "namespace": "test",
            "key": "todelete",
            "payload": "bye"
        }));
        db.put(input).unwrap();
        let deleted = db.delete("test".into(), "todelete".into()).unwrap();
        assert!(deleted);
        let got = db.get("test".into(), "todelete".into()).unwrap();
        assert!(got.is_null());
    }

    #[wasm_bindgen_test]
    fn test_delete_nonexistent() {
        let db = create_db();
        let deleted = db.delete("test".into(), "ghost".into()).unwrap();
        assert!(!deleted);
    }

    #[wasm_bindgen_test]
    fn test_delete_by_filter_counts() {
        let db = create_db();
        for i in 0..3 {
            let input = json_to_js(&serde_json::json!({
                "namespace": "filterdel",
                "key": format!("hot_{i}"),
                "payload": "x",
                "metadata": { "tier": { "String": "hot" } }
            }));
            db.put(input).unwrap();
        }
        let keep = json_to_js(&serde_json::json!({
            "namespace": "filterdel",
            "key": "keep",
            "payload": "x",
            "metadata": { "tier": { "String": "cold" } }
        }));
        db.put(keep).unwrap();

        let filter = json_to_js(&serde_json::json!([
            { "field": "tier", "op": "Eq", "value": { "String": "hot" } }
        ]));
        let deleted = db.delete_by_filter("filterdel".into(), filter).unwrap();
        assert_eq!(deleted, 3);
        // Non-matching record survives.
        assert!(!db.get("filterdel".into(), "keep".into()).unwrap().is_null());
    }

    #[wasm_bindgen_test]
    fn test_delete_by_filter_empty_rejected() {
        let db = create_db();
        let empty = json_to_js(&serde_json::json!([]));
        let err = db.delete_by_filter("filterdel".into(), empty).unwrap_err();
        let msg = err
            .as_string()
            .or_else(|| js_sys::Error::from(err).message().as_string())
            .unwrap_or_default();
        assert!(
            msg.contains("requires at least one filter item"),
            "unexpected error: {msg}"
        );
    }

    #[wasm_bindgen_test]
    fn test_empty_vector_put() {
        let db = create_db();
        let input = json_to_js(&serde_json::json!({
            "namespace": "test",
            "key": "empty_vec",
            "payload": "no vector",
            "vector": []
        }));
        let record = db.put(input).unwrap();
        assert!(!record.is_null());
        let got = db.get("test".into(), "empty_vec".into()).unwrap();
        assert!(!got.is_null());
    }

    #[wasm_bindgen_test]
    fn test_put_and_get_with_vector() {
        let db = create_db();
        let input = json_to_js(&serde_json::json!({
            "namespace": "test",
            "key": "vec_key",
            "payload": "vector data",
            "vector": [0.1, 0.2, 0.3, 0.4]
        }));
        db.put(input).unwrap();
        let got = db.get("test".into(), "vec_key".into()).unwrap();
        assert!(!got.is_null());
    }

    #[wasm_bindgen_test]
    fn test_large_metadata() {
        let db = create_db();
        let mut meta = serde_json::Map::new();
        for i in 0..100 {
            meta.insert(
                format!("key_{}", i),
                serde_json::json!({ "String": format!("value_{}", i) }),
            );
        }
        let input_val = serde_json::json!({
            "namespace": "test",
            "key": "large_meta",
            "payload": "big metadata payload",
            "metadata": meta
        });
        let input = json_to_js(&input_val);
        db.put(input).unwrap();
        let got = db.get("test".into(), "large_meta".into()).unwrap();
        assert!(!got.is_null());
    }

    #[wasm_bindgen_test]
    fn test_put_batch_empty() {
        let db = create_db();
        let items: Vec<serde_json::Value> = vec![];
        let batch = json_to_js(&items);
        let records = db.put_batch(batch).unwrap();
        assert!(records.is_array());
    }

    #[wasm_bindgen_test]
    fn test_put_batch_multiple() {
        let db = create_db();
        let items: Vec<serde_json::Value> = (0..10)
            .map(|i| {
                serde_json::json!({
                    "namespace": "batch",
                    "key": format!("item_{}", i),
                    "payload": format!("batch item {}", i),
                    "vector": [i as f32 * 0.1, 0.2, 0.3, 0.4]
                })
            })
            .collect();
        let batch = json_to_js(&items);
        db.put_batch(batch).unwrap();
        for i in 0..10 {
            let got = db
                .get("batch".into(), format!("item_{}", i).into())
                .unwrap();
            assert!(!got.is_null());
        }
    }

    // ── Batch & Concurrent Operations ──

    #[wasm_bindgen_test]
    fn test_concurrent_put_get() {
        let db = create_db();
        for i in 0..20 {
            let input = json_to_js(&serde_json::json!({
                "namespace": "concurrent",
                "key": format!("key_{}", i),
                "payload": format!("data {}", i),
                "vector": [i as f32 * 0.05, 0.1, 0.2, 0.3]
            }));
            db.put(input).unwrap();
            let got = db
                .get("concurrent".into(), format!("key_{}", i).into())
                .unwrap();
            assert!(!got.is_null());
        }
    }

    // ── Capabilities & Maintenance ──

    #[wasm_bindgen_test]
    fn test_capabilities() {
        let db = create_db();
        let caps = db.capabilities().unwrap();
        assert!(!caps.is_null());
    }

    #[wasm_bindgen_test]
    fn test_list_namespaces() {
        let db = create_db();
        let nss = db.list_namespaces().unwrap();
        assert!(nss.is_array());
    }

    #[wasm_bindgen_test]
    fn test_search_without_results() {
        let db = create_db();
        let input = json_to_js(&serde_json::json!({
            "namespace": "test",
            "key": "only_text",
            "payload": "some text content for text-only search"
        }));
        db.put(input).unwrap();
        let req = json_to_js(&serde_json::json!({
            "namespace": "test",
            "query_vector": [0.1, 0.2, 0.3, 0.4],
            "top_k": 5
        }));
        let hits = db.search(req).unwrap();
        assert!(hits.is_array() || hits.is_null());
    }

    #[wasm_bindgen_test]
    fn test_flush_and_compact() {
        let db = create_db();
        db.flush().unwrap();
        db.compact_wal().unwrap();
        let freed = db.compact_layout().unwrap();
        assert_eq!(freed, 0);
    }

    // ── WSM-11: metadata drop counter ──

    #[test]
    fn test_validate_vector_finitude() {
        assert!(validate_vector_finitude(&[0.1, 0.2, 0.3]).is_ok());
        assert!(validate_vector_finitude(&[0.0, -100.5, 999.0]).is_ok());
        assert!(validate_vector_finitude(&[f32::NAN]).is_err());
        assert!(validate_vector_finitude(&[1.0, f32::INFINITY]).is_err());
        assert!(validate_vector_finitude(&[f32::NEG_INFINITY, 0.0]).is_err());
    }

    #[test]
    fn test_metadata_drop_counter_accumulates() {
        let baseline = METADATA_DROP_COUNT.load(Ordering::Relaxed);
        record_metadata_drop(1);
        record_metadata_drop(1);
        record_metadata_drop(1);
        let after = METADATA_DROP_COUNT.load(Ordering::Relaxed);
        assert_eq!(after, baseline + 3);
        // Counter is never reset (except by WASM instance lifetime); verify
        // monotonic accumulation rather than the exact value.
        assert!(after >= baseline + 3);
    }

    #[test]
    fn test_record_metadata_drop_zero_is_noop() {
        let before = METADATA_DROP_COUNT.load(Ordering::Relaxed);
        record_metadata_drop(0);
        assert_eq!(METADATA_DROP_COUNT.load(Ordering::Relaxed), before);
    }

    // ── WSM-12: NaN/Inf sanitization counter ──

    #[test]
    fn test_nan_sanitization_counter_accumulates() {
        // The counter is process-wide; capture the baseline so the assertion
        // doesn't flake when other tests in the same process bump it.
        let baseline = NAN_SANITIZATION_COUNT.load(Ordering::Relaxed);
        record_nan_sanitization(1);
        record_nan_sanitization(4);
        let after = NAN_SANITIZATION_COUNT.load(Ordering::Relaxed);
        assert_eq!(after, baseline + 5);
        // Counter is never reset (except by WASM instance lifetime); verify
        // monotonic accumulation rather than the exact value.
        assert!(after >= baseline + 5);
    }

    #[test]
    fn test_record_nan_sanitization_zero_is_noop() {
        let before = NAN_SANITIZATION_COUNT.load(Ordering::Relaxed);
        record_nan_sanitization(0);
        assert_eq!(NAN_SANITIZATION_COUNT.load(Ordering::Relaxed), before);
    }

    // ── ERR-024: u128 node id round-trip ──

    #[test]
    fn test_parse_node_id_accepts_u128_strings() {
        // Node ids are u128 in the core SDK. 2^64 is one past the old u64
        // ceiling and cannot be represented by a JS Number (max safe 2^53).
        // The helper converts to u128 exactly, then core maps it (js_sys error
        // path is browser-only, exercised by the wasm_bindgen_test below).
        let big: u128 = "18446744073709551616".parse().unwrap(); // 2^64
        assert_eq!(parse_node_id("18446744073709551616").unwrap(), big);
        assert_eq!(parse_node_id("0").unwrap(), 0);
        // Reject non-numeric, negative, and overflow inputs (> u128::MAX)
        assert!("not-a-number".parse::<u128>().is_err());
        assert!("-1".parse::<u128>().is_err());
        assert!("340282366920938463463374607431768211456"
            .parse::<u128>()
            .is_err()); // 2^128
    }

    #[wasm_bindgen_test]
    fn test_insert_get_node_u128_roundtrip() {
        // ERR-024: nodes with ids > 2^64 were previously truncated to u64 and
        // inaccessible via WASM. String ids must round-trip exactly.
        let db = create_db();
        let big_id = "18446744073709551616"; // 2^64
        db.insert_node(
            big_id.into(),
            "big id node".into(),
            JsValue::UNDEFINED,
            JsValue::UNDEFINED,
        )
        .expect("insert node with u128 id");
        let got = db.get_node(big_id.into()).expect("get node by string id");
        let val: serde_json::Value =
            serde_wasm_bindgen::from_value(got).expect("deserialize node record");
        assert_eq!(
            val["id"],
            serde_json::Value::String(big_id.to_string()),
            "node id must round-trip exactly (old u64 binding would clamp to 0)"
        );
    }

    #[wasm_bindgen_test]
    fn test_collect_all_deduped_no_duplicates() {
        // AUD-043: dedup by (namespace, key) must never emit duplicate pairs.
        // Re-putting the same key overwrites the store copy, so the invariant
        // to prove is: the deduped collection has exactly the unique records
        // and no (namespace, key) pair appears twice.
        let db = create_db();
        for (ns, key) in [("ns_a", "k1"), ("ns_a", "k2"), ("ns_b", "k1")] {
            let input = json_to_js(&serde_json::json!({
                "namespace": ns,
                "key": key,
                "payload": "p"
            }));
            db.put(input).unwrap();
        }
        // Overwrite an existing key — must not create a second record.
        let dup = json_to_js(&serde_json::json!({
            "namespace": "ns_a",
            "key": "k1",
            "payload": "overwritten"
        }));
        db.put(dup).unwrap();

        let records = db.collect_all_deduped().unwrap();
        let mut seen = HashSet::new();
        for rec in &records {
            assert!(
                seen.insert((rec.namespace.clone(), rec.key.clone())),
                "duplicate (namespace, key) in collect_all_deduped output: {} {}",
                rec.namespace,
                rec.key
            );
        }
        assert_eq!(
            records.len(),
            3,
            "expected 3 unique records, got {}",
            records.len()
        );
    }

    // ── S3-A7: sparse query is forwarded, not dropped ──

    /// The JS request accepts `query_sparse` with string keys (the same
    /// `Record<number, number>` shape as `put`'s `sparse_vector`) and the
    /// mapped core request carries it. Before S3-A7 all three builders
    /// hardcoded an empty sparse leg.
    #[test]
    fn search_request_forwards_query_sparse() {
        let req: SearchRequest = serde_json::from_value(serde_json::json!({
            "namespace": "ns",
            "query_vector": [],
            "query_sparse": { "1": 1.0, "2": 0.5 },
            "top_k": 5
        }))
        .expect("request deserializes");
        let mapped = req
            .into_memory_search_request(false)
            .expect("valid request");
        let sparse = mapped.query_sparse.expect("query_sparse must be forwarded");
        assert_eq!(sparse.0.get(&1), Some(&1.0));
        assert_eq!(sparse.0.get(&2), Some(&0.5));
    }

    /// Sparse-only request end-to-end through the core engine: the score is
    /// the sparse dot product (Σ query weight × posting weight per dimension),
    /// so it pins both the wiring and the ranking value.
    #[test]
    fn sparse_query_pins_dot_product_score() {
        let db = Embedded::open_with_config(Config {
            backend_kind: BackendKind::InMemory,
            ..Config::default()
        })
        .expect("in-memory engine opens");
        let mut input = MemoryInput::new("sparse", "doc", "hello world");
        input.sparse_vector = Some(SparseVector(std::collections::BTreeMap::from([
            (1u32, 2.0f32),
            (2u32, 1.0f32),
        ])));
        db.put(input).expect("put with sparse vector");

        let req: SearchRequest = serde_json::from_value(serde_json::json!({
            "namespace": "sparse",
            "query_vector": [],
            "query_sparse": { "1": 1.0, "2": 0.5 },
            "top_k": 5
        }))
        .expect("request deserializes");
        let hits = db
            .search(
                req.into_memory_search_request(false)
                    .expect("valid request"),
            )
            .expect("sparse search");
        assert_eq!(hits.len(), 1, "the sparse leg must return the record");
        assert_eq!(hits[0].score, 2.5, "1.0*2.0 + 0.5*1.0");
    }

    // ── FIND-1163 (FIND-1160 follow-up): distance_metric parity ──

    #[test]
    fn search_request_distance_metric_case_insensitive_and_rejects_unknown() {
        let make = |metric: Option<&str>| {
            let mut val = serde_json::json!({
                "namespace": "ns",
                "query_vector": [],
                "top_k": 5
            });
            if let Some(m) = metric {
                val["distance_metric"] = serde_json::json!(m);
            }
            let req: SearchRequest = serde_json::from_value(val).expect("request deserializes");
            req.into_memory_search_request(false)
                .map(|r| r.distance_metric)
        };
        assert_eq!(
            make(None).expect("default"),
            vantadb::DistanceMetric::Cosine
        );
        assert_eq!(
            make(Some("cosine")).expect("cosine"),
            vantadb::DistanceMetric::Cosine
        );
        assert_eq!(
            make(Some("COSINE")).expect("COSINE"),
            vantadb::DistanceMetric::Cosine
        );
        assert_eq!(
            make(Some("Euclidean")).expect("Euclidean"),
            vantadb::DistanceMetric::Euclidean
        );
        assert_eq!(
            make(Some("euclidean")).expect("euclidean"),
            vantadb::DistanceMetric::Euclidean
        );
        assert_eq!(
            make(Some("EUCLIDEAN")).expect("EUCLIDEAN"),
            vantadb::DistanceMetric::Euclidean
        );
        assert!(make(Some("manhattan")).is_err());
        assert!(make(Some("")).is_err());
    }
}

// ── FIND-1163: wasm_bindgen storage persist exports (runs under --node) ──
#[cfg(all(test, target_arch = "wasm32"))]
mod find1163_persist_binding_tests {
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen_test]
    async fn storage_persist_bindings_return_unsupported_without_storage_api() {
        // Under Node.js there is no `navigator.storage.persist()`/`persisted()`;
        // both exports must resolve cleanly without panicking.
        let persist = request_storage_persist().await.expect("persist binding ok");
        let persisted = is_storage_persisted().await.expect("persisted binding ok");
        assert!(
            matches!(persist.as_str(), "granted" | "denied" | "unsupported"),
            "unexpected persist status: {persist}"
        );
        assert!(
            matches!(persisted.as_str(), "granted" | "denied" | "unsupported"),
            "unexpected persisted status: {persisted}"
        );
    }
}

// ── API-01: u128 wire — `QueryResult::Write.node_id` (2^53 + 1) ─────────
//
// Contract: an INSERT with an id above 2^53 must come back as a decimal
// string, never an f64-rounded number (silent precision loss). Runs under
// `wasm-pack test --node`.
#[cfg(all(test, target_arch = "wasm32"))]
mod api01_wire_u128_tests {
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen_test]
    fn query_write_node_id_above_2_53_is_decimal_string() {
        let db = Client::new(None).expect("db");
        let result = db
            .query("INSERT NODE#9007199254740993 TYPE Person {}".into())
            .expect("INSERT with u128 id");

        let write = js_sys::Reflect::get(&result, &"Write".into()).expect("Write variant");
        let node_id = js_sys::Reflect::get(&write, &"node_id".into()).expect("node_id field");
        // Representation depends on the serializer at the boundary:
        // — `u128_serde` (current source): decimal string
        // — legacy default u128 serialization: bigint (still exact)
        // An f64/number would be silent precision loss and must never appear.
        if let Some(as_str) = node_id.as_string() {
            assert_eq!(
                as_str, "9007199254740993",
                "f64 would round 9007199254740993 -> 9007199254740992"
            );
            assert_eq!(
                as_str.parse::<u128>().expect("u128 parse"),
                9007199254740993u128
            );
        } else if let Ok(as_bigint) = node_id.clone().dyn_into::<js_sys::BigInt>() {
            let as_decimal = as_bigint.to_string(10).expect("bigint to decimal string");
            assert_eq!(String::from(as_decimal), "9007199254740993");
        } else {
            panic!("node_id must be a decimal string or bigint, got {node_id:?}");
        }
    }
}
