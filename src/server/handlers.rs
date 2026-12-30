//! HTTP handlers: health, CRUD, search, graph, maintenance, threads, conversation, skills, snapshots, import/export.
//!
//! REVIEW-10: extracted from `routing.rs` — all request handlers that execute
//! SDK operations under `run_db_op` (pool + spawn_blocking).

use crate::audit::AuditEvent;
use crate::config::MAX_K;
use crate::error::Result;
use crate::metrics;
use crate::sdk::{
    Embedded, MemoryFilter, MemoryInput, MemoryListOptions, MemoryRecord, MemorySearchHit,
    MemorySearchRequest, NamespaceStatsMap, OperationalMetrics,
};
use crate::server::conversation::{
    ServerConversationPorts, StartConversationCommand, StartConversationUseCase,
};
use crate::server::errors::{
    bad_request_response, not_found_response, panic_error_response, pool_error_response,
    problem_response, query_error_response, response, thread_not_found_response,
};
use crate::server::list_records::{ListRecordsCommand, ListRecordsUseCase, ServerListPorts};
use crate::server::pagination::{decode_cursor, encode_cursor, list_skills_page, page_meta};
use crate::server::state::{
    CodeIndexFn, NodeDTO, QueryRequest, QueryResponse, RequestId, ServerState,
};
use crate::AbstentionReason;
use crate::Error;
use axum::{
    extract::{Extension, Path as AxumPath, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Instant;
#[tracing::instrument]
pub async fn health_check() -> Json<QueryResponse> {
    Json(QueryResponse {
        success: true,
        data: "OK".to_string(),
        node_id: None,
        nodes: None,
    })
}

#[tracing::instrument]
pub async fn metrics_endpoint() -> impl IntoResponse {
    let metrics_text = metrics::export_metrics_text();
    match Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "text/plain; version=0.0.4")
        .body(metrics_text)
    {
        Ok(resp) => resp.into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to build metrics response: {e}"),
        )
            .into_response(),
    }
}

/// JSON wire shape for `GET /api/v2/metrics` (REST-02): the operational
/// snapshot (same `OperationalMetrics` shape the desktop `vanta_metrics`
/// wrapper consumes) plus per-namespace collection counts for the
/// Índices/salud surface (FEAT-02). Both fields reuse existing SDK types.
#[derive(Serialize)]
struct MetricsV2Response {
    metrics: OperationalMetrics,
    namespaces: NamespaceStatsMap,
}

/// `GET /api/v2/metrics` — engine metrics as JSON for the web console.
///
/// Runs under the connection pool like every `/api/v2` console op and inherits
/// the same auth, rate-limit and CORS layers as the other protected routes.
#[tracing::instrument(skip(state))]
pub async fn metrics_v2(State(state): State<Arc<ServerState>>) -> Response {
    match run_db_op(&state, move |db| {
        Ok(MetricsV2Response {
            metrics: db.operational_metrics(),
            namespaces: db.namespace_stats(None)?,
        })
    })
    .await
    {
        Ok(resp) => Json(resp).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn execute_query(
    State(state): State<Arc<ServerState>>,
    Json(payload): Json<QueryRequest>,
) -> Response {
    use crate::executor::{ExecutionResult, Executor};

    let _permit = match state.pool.acquire().await {
        Ok(p) => p,
        Err(e) => return pool_error_response(e),
    };

    let storage = state.storage.clone();
    let query = payload.query.clone();

    let join_res = tokio::task::spawn_blocking(move || {
        let executor = Executor::new(&storage);
        executor.execute_hybrid(&query)
    })
    .await;
    // FIND-1047: the QUERY_LATENCY sample is recorded once inside
    // `Executor::execute_hybrid` (the funnel shared with MCP/embedded SDK);
    // recording it here too would double-count every HTTP query.

    let execution_result = match join_res {
        Ok(r) => r,
        Err(e) => return panic_error_response(&e),
    };

    match execution_result {
        Ok(ExecutionResult::Read(nodes)) => {
            let dtos: Vec<NodeDTO> = nodes.iter().map(NodeDTO::from).collect();
            Json(QueryResponse {
                success: true,
                data: format!("Read {} nodes.", nodes.len()),
                node_id: None,
                nodes: Some(dtos),
            })
            .into_response()
        }
        Ok(ExecutionResult::Write {
            affected_nodes,
            message,
            node_id,
            ..
        }) => Json(QueryResponse {
            success: true,
            data: format!("Mutated {} nodes: {}", affected_nodes, message),
            node_id,
            nodes: None,
        })
        .into_response(),
        Ok(ExecutionResult::StaleContext(summary_id)) => Json(QueryResponse {
            success: true,
            data: format!(
                "STALE_CONTEXT: Confidence Score critical. Rehydration available for summary {}",
                summary_id
            ),
            node_id: Some(summary_id),
            nodes: None,
        })
        .into_response(),
        Err(e) => query_error_response(&e),
    }
}

// ─── /api/v2 console surface (WEB-01) ───────────────────────────────────────
//
// Endpoints map 1:1 to the embedded SDK (`Embedded`) so the wire format
// is the SDK's own serde. Errors are RFC 9457 problems
// (`application/problem+json`, see `crate::server::errors`) with the status
// from `status`; the auth middleware and circuit breaker still emit their own
// legacy JSON envelope. All engine work runs under a pool permit in
// `spawn_blocking` (never on the Tokio runtime, R-2 server-mcp).

/// Run a blocking SDK operation under a connection-pool permit.
///
/// Pool, panic, and `Error` failures become HTTP responses; success
/// returns the raw SDK value for the handler to serialize.
pub(crate) async fn run_db_op<T>(
    state: &ServerState,
    op: impl FnOnce(&Embedded) -> Result<T> + Send + 'static,
) -> std::result::Result<T, Response>
where
    T: Send + 'static,
{
    let _permit = state.pool.acquire().await.map_err(pool_error_response)?;
    let db = state.db.clone();
    match tokio::task::spawn_blocking(move || op(&db)).await {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) => Err(response(&e)),
        Err(e) => Err(panic_error_response(&e)),
    }
}

/// Health report shape for `GET /api/v2/health` (mirrors the desktop
/// `HealthReport` wire contract).
#[derive(Serialize)]
struct HealthReportV2 {
    status: &'static str,
    backend: String,
    latency_ms: u64,
    checked_at_ms: u64,
    message: Option<String>,
}

/// Human label for the configured storage backend.
fn backend_label(kind: &crate::backend::BackendKind) -> &'static str {
    match kind {
        crate::backend::BackendKind::Fjall => "fjall",
        crate::backend::BackendKind::RocksDb => "rocksdb",
        crate::backend::BackendKind::InMemory => "in-memory",
    }
}

#[tracing::instrument(skip(state))]
pub async fn health_v2(State(state): State<Arc<ServerState>>) -> Response {
    let start = Instant::now();
    let db = state.db.clone();
    let result = tokio::task::spawn_blocking(move || db.list_namespaces()).await;
    let latency_ms = start.elapsed().as_millis() as u64;
    let checked_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let (status, message) = match result {
        Ok(Ok(_)) => ("healthy", None),
        Ok(Err(e)) => ("degraded", Some(e.to_string())),
        Err(e) => ("degraded", Some(format!("execution task panicked: {e}"))),
    };
    Json(HealthReportV2 {
        status,
        backend: backend_label(&state.db.config.backend_kind).to_string(),
        latency_ms,
        checked_at_ms,
        message,
    })
    .into_response()
}

/// `POST /api/v2/records` — upsert one memory record.
///
/// `MemoryInput.expected_version` (FIND-685) enables optimistic-concurrency
/// control: the body only commits when the stored record version matches
/// (`0` = must not exist yet); a mismatch returns `409 Conflict` with
/// `{success:false, error, code}` and leaves the record untouched.
#[tracing::instrument(skip(state))]
pub async fn records_put(
    State(state): State<Arc<ServerState>>,
    Json(input): Json<MemoryInput>,
) -> Response {
    match run_db_op(&state, move |db| db.put(input)).await {
        Ok(record) => (StatusCode::CREATED, Json(record)).into_response(),
        Err(resp) => resp,
    }
}

/// `POST /api/v2/records/merge` — multi-writer merge (MEMG-05, ADR-0055).
///
/// The body is a complete `MemoryRecord` (the shape `GET /records/{ns}/{key}`
/// returns) carrying the **writer's** `updated_at_ms`; [`Embedded::merge_record`]
/// owns the policy (explicit LWW over `(updated_at_ms, content bytes)` with
/// conflict detection), re-derives store-local bookkeeping and commits durably
/// before returning. The response is the non-silent [`crate::sdk::MergeResult`]
/// (`inserted` | `updated` | `stale_rejected` | `already_current` + `conflict`).
#[tracing::instrument(skip(state))]
pub async fn records_merge(
    State(state): State<Arc<ServerState>>,
    Json(record): Json<MemoryRecord>,
) -> Response {
    match run_db_op(&state, move |db| db.merge_record(record)).await {
        Ok(result) => Json(result).into_response(),
        Err(resp) => resp,
    }
}

/// `POST /api/v2/records/batch` — upsert several memory records atomically.
///
/// Each element may carry `expected_version` (FIND-685); any version conflict
/// in the batch aborts the whole batch before any write (all-or-nothing) and
/// returns `409 Conflict`.
#[tracing::instrument(skip(state))]
pub async fn records_put_batch(
    State(state): State<Arc<ServerState>>,
    Json(inputs): Json<Vec<MemoryInput>>,
) -> Response {
    match run_db_op(&state, move |db| db.put_batch(inputs)).await {
        Ok(records) => (StatusCode::CREATED, Json(records)).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn records_get(
    State(state): State<Arc<ServerState>>,
    AxumPath((ns, key)): AxumPath<(String, String)>,
) -> Response {
    let key_label = key.clone();
    match run_db_op(&state, move |db| db.get(&ns, &key)).await {
        Ok(Some(record)) => Json(record).into_response(),
        Ok(None) => not_found_response(&key_label),
        Err(resp) => resp,
    }
}

/// Body of `POST /api/v2/records/{ns}/{key}/quarantine` (FIND-188).
#[derive(Deserialize, Debug)]
pub struct QuarantineOpRequest {
    /// `apply` (T1d: quarantine now) | `promote` (T2: back to active) |
    /// `reject` (T4: delete — destructive, the call is the confirmation).
    op: String,
    /// Stable reason code for `op=apply` (`explicit_write` |
    /// `unreviewed_import` | `derived_promotion` | `policy_match`; default
    /// `explicit_write`). Validated by the core; ignored by promote/reject.
    reason: Option<String>,
}

/// `POST /api/v2/records/{ns}/{key}/quarantine` (FIND-188, ADR-046 §D5).
///
/// The way OUT of quarantine over HTTP. `POST /records` already accepts the T1
/// write flag and `POST /search` the T3 `include_quarantined` view, so without
/// these three ops a client could create and see quarantined content but never
/// resolve it — and a quarantined record is excluded from the default
/// search/list/recall paths and never purged by TTL, i.e. retained forever.
/// (The point-read `GET /records/{ns}/{key}` still returns it with its state
/// visible; ADR-0046 §D5.) Thin wrapper over the SDK ops: the state machine,
/// the reason-code validation and the review deadline stay in the core.
#[tracing::instrument(skip(state))]
pub async fn records_quarantine(
    State(state): State<Arc<ServerState>>,
    AxumPath((ns, key)): AxumPath<(String, String)>,
    Json(req): Json<QuarantineOpRequest>,
) -> Response {
    // FIND-188: `op` is matched verbatim and case-sensitively — the MCP tool
    // does the same, and both surfaces document `apply|promote|reject`. Owned
    // because the DB closure must be `'static`.
    let op = req.op.trim().to_string();
    if !matches!(op.as_str(), "apply" | "promote" | "reject") {
        return bad_request_response(format!(
            "invalid op '{}' — supported: apply, promote, reject",
            req.op
        ));
    }
    let reason = req.reason;
    match run_db_op(&state, move |db| -> Result<serde_json::Value> {
        let value = match op.as_str() {
            "apply" => {
                let record = db.quarantine_apply(&ns, &key, reason.as_deref())?;
                quarantine_state_json(&record, "apply")
            }
            "promote" => {
                let record = db.quarantine_promote(&ns, &key)?;
                quarantine_state_json(&record, "promote")
            }
            _ => {
                let rejected = db.quarantine_reject(&ns, &key)?;
                serde_json::json!({
                    "namespace": ns,
                    "key": key,
                    "op": "reject",
                    "rejected": rejected,
                })
            }
        };
        Ok(value)
    })
    .await
    {
        Ok(value) => Json(value).into_response(),
        Err(resp) => resp,
    }
}

/// Wire shape of the `apply`/`promote` replies of the quarantine endpoint
/// (FIND-188). Kept field-for-field with the MCP `memory_quarantine` payload
/// **today** — that is a convention, not a tested invariant: nothing forces the
/// two to move together, so a new field must be added in both places
/// (`src/server/handlers.rs` here and the `state` closure in
/// `vantadb-mcp/src/handlers/tools.rs`). Unifying them behind one accessor on
/// `MemoryRecord` is the declared follow-up.
fn quarantine_state_json(record: &MemoryRecord, op: &str) -> serde_json::Value {
    serde_json::json!({
        "namespace": record.namespace,
        "key": record.key,
        "op": op,
        "quarantined_at_ms": record.quarantined_at_ms,
        "quarantine_reason": record.quarantine_reason,
        "quarantined_by": record.quarantined_by,
        "quarantine_review_due_ms": record.quarantine_review_due_ms,
        "version": record.version,
    })
}

/// Query params for `GET /api/v2/records/{ns}/{key}/versions`.
///
/// **No `limit`/`cursor`, and that is a decision, not a gap** (FIND-158 /
/// API-03). The response is the *retained* history of a single key, and that
/// history has a ceiling configured server-side: `version_history_limit`
/// (default 32, FIFO-evicted on every write — see
/// `src/sdk/version_history.rs::evict_overflow`). It is unbounded only when an
/// operator explicitly disables the cap (`VANTADB_VERSION_HISTORY_LIMIT=0`).
/// Adopting the `src/server/pagination.rs` scheme here would change the wire
/// from an array to a page object and break every current consumer (including
/// the MCP HTTP fallback) to guard a configuration the operator opted into.
/// `?version=N` remains the point-read. Revisit if a deployment with the cap
/// disabled shows histories large enough to matter.
#[derive(Deserialize, Debug)]
pub struct RecordsVersionsParams {
    /// When present, returns only that version instead of the full list.
    version: Option<u64>,
}

#[tracing::instrument(skip(state))]
pub async fn records_versions(
    State(state): State<Arc<ServerState>>,
    AxumPath((ns, key)): AxumPath<(String, String)>,
    Query(params): Query<RecordsVersionsParams>,
) -> Response {
    match params.version {
        Some(version) => {
            let key_label = key.clone();
            match run_db_op(&state, move |db| db.get_version(&ns, &key, version)).await {
                Ok(Some(record)) => Json(record).into_response(),
                Ok(None) => problem_response(
                    StatusCode::NOT_FOUND,
                    format!("version {version} not found for key {key_label}"),
                ),
                Err(resp) => resp,
            }
        }
        None => match run_db_op(&state, move |db| db.versions(&ns, &key)).await {
            Ok(records) => Json(records).into_response(),
            Err(resp) => resp,
        },
    }
}

#[tracing::instrument(skip(state))]
pub async fn records_delete(
    State(state): State<Arc<ServerState>>,
    AxumPath((ns, key)): AxumPath<(String, String)>,
) -> Response {
    let key_label = key.clone();
    match run_db_op(&state, move |db| db.delete(&ns, &key)).await {
        Ok(true) => Json(serde_json::json!({ "deleted": true })).into_response(),
        Ok(false) => not_found_response(&key_label),
        Err(resp) => resp,
    }
}

/// Query params for `DELETE /api/v2/records?namespace=&filter=`.
#[derive(Deserialize, Debug)]
pub struct DeleteByFilterParams {
    namespace: String,
    /// JSON array of `MemoryFilterItem` (e.g.
    /// `[{"field":"kind","op":"Eq","value":{"String":"note"}}]`).
    filter: String,
}

#[tracing::instrument(skip(state))]
pub async fn records_delete_by_filter(
    State(state): State<Arc<ServerState>>,
    Query(params): Query<DeleteByFilterParams>,
) -> Response {
    let filter: MemoryFilter = match serde_json::from_str(&params.filter) {
        Ok(f) => f,
        Err(e) => {
            return bad_request_response(format!("invalid filter JSON: {e}"));
        }
    };
    let ns = params.namespace;
    match run_db_op(&state, move |db| db.delete_by_filter(&ns, filter)).await {
        Ok(deleted) => Json(serde_json::json!({ "deleted": deleted })).into_response(),
        Err(resp) => resp,
    }
}

/// Clamp `limit`/`top_k` a [`MAX_K`], avisando cuando se pide más para que el
/// recorte sea observable (ERR-022). Mismo patrón que `clamp_top_k` en Python
/// (`vantadb-python/src/lib.rs`) — D5c: frontera HTTP sin cotas = DoS
/// (un `limit`/`top_k` gigante materializa rankings gigantes en memoria).
fn clamp_limit(requested: usize) -> usize {
    if requested > MAX_K {
        tracing::warn!("limit={requested} exceeds MAX_K={MAX_K}; clamping to {MAX_K} (ERR-022)");
    }
    requested.min(MAX_K)
}

/// Cursor inválido (no es un token de `next_cursor`) → 400 uniforme.
fn bad_cursor_response(message: &str) -> Response {
    bad_request_response(message)
}

/// Query params for `GET /api/v2/list`.
#[derive(Deserialize, Debug)]
pub struct ListParams {
    // Option: la consola web lista sin namespace → default a "default" (igual
    // que el bridge nativo). Un campo String requerido 400ea en axum antes del handler.
    namespace: Option<String>,
    limit: Option<usize>,
    /// Opaque cursor from a previous page's `next_cursor`.
    cursor: Option<String>,
    /// JSON array of `MemoryFilterItem`.
    filter_ops: Option<String>,
    /// FIND-188 (ADR-046 §D5): opt in to the quarantine view. Default false —
    /// quarantined records are excluded from list, and `list` is the only
    /// enumeration path (search needs a query), so without this the review
    /// queue could not be discovered over HTTP.
    include_quarantined: Option<bool>,
}

#[tracing::instrument(skip(state))]
pub async fn records_list(
    State(state): State<Arc<ServerState>>,
    Query(params): Query<ListParams>,
) -> Response {
    // Sin namespace → agregar TODOS los namespaces (orden estable: nombre asc).
    // Antes defaulteaba a "default" y el grid/paleta de la consola mostraba
    // "Sin registros" con datos presentes en otros namespaces.
    let all_namespaces = params
        .namespace
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .is_none();
    let filter_ops = match params.filter_ops.as_deref() {
        None => None,
        Some(raw) => match serde_json::from_str::<MemoryFilter>(raw) {
            Ok(f) => Some(f),
            Err(e) => {
                return bad_request_response(format!("invalid filter_ops JSON: {e}"));
            }
        },
    };
    let limit = clamp_limit(params.limit.unwrap_or(100)).max(1);
    let cursor = match params.cursor.as_deref() {
        Some(raw) => match decode_cursor(raw) {
            Ok(position) => Some(position),
            Err(e) => return bad_cursor_response(&e),
        },
        None => None,
    };
    // Humble object (D1c): wire parsing stays here; fan-out + merge +
    // pagination lives in `ListRecordsUseCase` (patrón B1).
    // FIND-24: cross-namespace pagination walks namespaces in stable name
    // order; `next_cursor` is the cumulative position within the merged window
    // and remains backward-compatible with single-namespace clients.
    /// Fan-out response: same shape as the single-namespace page plus an
    /// additive signal listing namespaces whose listing is still paginating
    /// (they may hold more records than this response contains).
    #[derive(Serialize)]
    struct AllNamespacesListPage {
        records: Vec<MemoryRecord>,
        next_cursor: Option<String>,
        has_more: bool,
        /// Namespaces still paginating during the fan-out (their
        /// per-ns `MemoryListPage.next_cursor` was `Some`).
        truncated_namespaces: Vec<String>,
    }

    /// Single-namespace page: cursor + `has_more` (REST-06).
    #[derive(Serialize)]
    struct ListPageV2 {
        records: Vec<MemoryRecord>,
        next_cursor: Option<String>,
        has_more: bool,
    }

    let namespace = params
        .namespace
        .clone()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());
    let base = cursor.unwrap_or(0);
    let cmd = ListRecordsCommand {
        namespace,
        filter_ops,
        // One extra record tells us whether a next page exists (exact
        // `has_more`); the response trims back to `limit` below.
        limit: limit.saturating_add(1),
        cursor,
        include_quarantined: params.include_quarantined.unwrap_or(false),
    };
    match run_db_op(&state, move |db| {
        ListRecordsUseCase::execute(&ServerListPorts { db }, cmd)
    })
    .await
    {
        Ok(mut out) => {
            let (has_more, next_cursor) = page_meta(out.records.len(), limit, base);
            out.records.truncate(limit);
            if all_namespaces {
                Json(AllNamespacesListPage {
                    records: out.records,
                    next_cursor,
                    has_more,
                    truncated_namespaces: out.truncated_namespaces,
                })
                .into_response()
            } else {
                Json(ListPageV2 {
                    records: out.records,
                    next_cursor,
                    has_more,
                })
                .into_response()
            }
        }
        Err(resp) => resp,
    }
}

/// JSON body for `POST /api/v2/search`: the SDK search request plus optional
/// cursor pagination (REST-06). `cursor`/`limit` are server-only — the core
/// `search()` is a top_k window without its own cursor, so the wire paginates
/// by an opaque position over the same score-ranked result set.
#[derive(Debug, Deserialize)]
pub struct SearchPageRequest {
    #[serde(flatten)]
    request: MemorySearchRequest,
    /// Opaque cursor from a previous page's `next_cursor`.
    #[serde(default)]
    cursor: Option<String>,
    /// Page size; defaults to `top_k`.
    #[serde(default)]
    limit: Option<usize>,
}

/// Page-shaped search response so the web console paginates search the same
/// way it paginates list (REST-04/REST-06).
///
/// SCH-07: single-namespace searches are page-shaped (`Embedded::search_page`)
/// and carry the selective-abstention signal (ADR-046 §D2): `abstained=true`
/// plus the stable `abstention_reason` code when the configured
/// `confidence_threshold` filtered every candidate (`no_candidates_above_threshold`)
/// or the default quarantine gate removed them all (`all_quarantined`).
/// All-namespaces searches merge per-namespace rankings (`search_all`) and have
/// no page object in the SDK, so the signal is N/A there (always `false`/`null`).
#[derive(Serialize)]
struct SearchPageV2 {
    records: Vec<MemorySearchHit>,
    next_cursor: Option<String>,
    has_more: bool,
    /// Explicit abstention signal; `false` unless a threshold is configured.
    abstained: bool,
    /// Stable reason code, `null` unless `abstained`.
    abstention_reason: Option<AbstentionReason>,
}

#[tracing::instrument(skip(state))]
pub async fn records_search(
    State(state): State<Arc<ServerState>>,
    Json(page_request): Json<SearchPageRequest>,
) -> Response {
    // La Topbar de la consola web busca sin namespace → search_all (todos los
    // namespaces, merge por score). Antes defaulteaba a "default" y la búsqueda
    // global ignoraba silenciosamente todo lo ingerido en otros namespaces.
    let mut request = page_request.request;
    let all_namespaces = request.namespace.trim().is_empty();
    // Paginación por cursor (REST-06): el core `search()` es una ventana top_k
    // sin cursor propio, así que el server traduce la posición opaca del cursor
    // → top_k (posición + página + 1) y recorta. Los resultados se ordenan por
    // score, así que la posición sobre el mismo ranking es estable entre páginas.
    let page_size = clamp_limit(page_request.limit.unwrap_or(request.top_k.max(1))).max(1);
    let position = match page_request.cursor.as_deref() {
        Some(raw) => match decode_cursor(raw) {
            Ok(position) => position,
            Err(e) => return bad_cursor_response(&e),
        },
        None => 0,
    };
    request.top_k = clamp_limit(position.saturating_add(page_size).saturating_add(1));
    let paged = run_db_op(&state, move |db| {
        if all_namespaces {
            // Multi-namespace merges (`search_all`) have no page object in the
            // SDK: the abstention signal is declared N/A on this path
            // (documented in `docs/api/openapi.yaml` / `HTTP_API.md`).
            let hits = db.search_all(request)?;
            Ok((hits, false, None))
        } else {
            // Page-shaped path: carries the selective-abstention signal
            // (ADR-046 §D2, SCH-07) instead of dropping it at the array edge.
            let page = db.search_page(request)?;
            Ok((page.hits, page.abstained, page.abstention_reason))
        }
    })
    .await;
    match paged {
        Ok((hits, abstained, abstention_reason)) => {
            let start = position.min(hits.len());
            let end = (start + page_size).min(hits.len());
            let records = hits[start..end].to_vec();
            let has_more = end < hits.len();
            let next_cursor = has_more.then(|| encode_cursor(end));
            Json(SearchPageV2 {
                records,
                next_cursor,
                has_more,
                abstained,
                abstention_reason,
            })
            .into_response()
        }
        Err(resp) => resp,
    }
}

/// Query params for `GET /api/v2/autocomplete`.
#[derive(Deserialize, Debug)]
pub struct AutocompleteParams {
    prefix: Option<String>,
}

#[tracing::instrument]
pub async fn iql_autocomplete(Query(params): Query<AutocompleteParams>) -> Json<Vec<String>> {
    let prefix = params.prefix.unwrap_or_default();
    Json(crate::parser::autocomplete_prefix(&prefix))
}

/// Query params for `GET /api/v2/audit`.
#[derive(Deserialize, Debug)]
pub struct AuditParams {
    namespace: Option<String>,
    op: Option<String>,
    outcome: Option<String>,
    limit: Option<usize>,
    /// Opaque cursor from a previous page's `next_cursor`.
    cursor: Option<String>,
}

/// Default page size when the caller omits `limit` (mirrors the desktop).
const AUDIT_DEFAULT_LIMIT: usize = 100;

/// A page of audit events ordered newest-first (mirrors the desktop `AuditPage`).
#[derive(Serialize)]
struct AuditPageV2 {
    events: Vec<AuditEvent>,
    next_cursor: Option<String>,
    has_more: bool,
}

/// Resolve the audit log path from the embedded config.
///
/// `None` means audit is not configured — the endpoint reports 404 rather than
/// inventing a path that would never be written (mirrors the desktop, which
/// errors with "audit log no configurado").
fn audit_log_path(state: &ServerState) -> Option<std::path::PathBuf> {
    state.db.config.audit_log_path.clone()
}

/// Read the audit JSONL at `path`, apply filters, and paginate newest-first.
///
/// `position` is where the page starts inside the *filtered* newest-first list;
/// `next_cursor` is `Some(end)` when older events remain, `None` otherwise.
///
/// ponytail: whole-file read (fine for console-sized audit logs); a tail read
/// from a byte position is the upgrade if the log grows large.
fn read_audit_page(
    path: &std::path::Path,
    namespace: Option<&str>,
    op: Option<&str>,
    outcome: Option<&str>,
    limit: usize,
    position: Option<usize>,
) -> std::io::Result<AuditPageV2> {
    let content = std::fs::read_to_string(path)?;
    let mut matched: Vec<AuditEvent> = content
        .lines()
        .filter_map(|line| serde_json::from_str::<AuditEvent>(line).ok())
        .filter(|e| namespace.is_none_or(|n| e.namespace == n))
        .filter(|e| op.is_none_or(|o| e.op == o))
        .filter(|e| outcome.is_none_or(|o| e.outcome == o))
        .collect();
    matched.reverse();
    let start = position.unwrap_or(0).min(matched.len());
    let end = (start + limit).min(matched.len());
    let events = matched[start..end].to_vec();
    let has_more = end < matched.len();
    let next_cursor = has_more.then(|| encode_cursor(end));
    Ok(AuditPageV2 {
        events,
        next_cursor,
        has_more,
    })
}

#[tracing::instrument(skip(state))]
pub async fn audit_events(
    State(state): State<Arc<ServerState>>,
    Query(params): Query<AuditParams>,
) -> Response {
    let Some(path) = audit_log_path(&state) else {
        return problem_response(StatusCode::NOT_FOUND, "audit log no configurado");
    };
    let namespace = params.namespace;
    let op = params.op;
    let outcome = params.outcome;
    let limit = clamp_limit(params.limit.unwrap_or(AUDIT_DEFAULT_LIMIT)).max(1);
    let position = match params.cursor.as_deref() {
        Some(raw) => match decode_cursor(raw) {
            Ok(position) => Some(position),
            Err(e) => return bad_cursor_response(&e),
        },
        None => None,
    };

    let join = tokio::task::spawn_blocking(move || {
        read_audit_page(
            &path,
            namespace.as_deref(),
            op.as_deref(),
            outcome.as_deref(),
            limit,
            position,
        )
    })
    .await;

    match join {
        Ok(Ok(page)) => Json(page).into_response(),
        // The io detail stays server-side (log_error) and the client gets the
        // sanitized 5xx problem with its canonical code (FIND-55).
        Ok(Err(e)) => response(&Error::Io(e)),
        Err(e) => panic_error_response(&e),
    }
}

/// 404 hint returned when no `--dashboard-dir` is configured (WEB-03).
pub async fn dashboard_disabled() -> Response {
    (
        StatusCode::NOT_FOUND,
        "Dashboard not enabled. Start the server with --dashboard-dir <path> to serve the Vanta Studio console at /dashboard.",
    )
        .into_response()
}

// ─── /api/v2 extended SDK surface (WEB-02) ─────────────────────────────────
//
// Second slice of the console API: export/import, graph traversal + GDS,
// maintenance, threads, and snapshots. Same rules as WEB-01: the wire format
// is the SDK's own serde, errors are RFC 9457 problems
// (`application/problem+json`) with the HTTP status from `status`, and all
// engine work runs under a pool permit in `spawn_blocking` via `run_db_op`.

/// Body for `POST /api/v2/export`.
#[derive(Deserialize, Debug)]
pub struct ExportRequest {
    /// Target path for the export file (JSONL).
    path: String,
    /// When present, exports only this namespace; otherwise exports all.
    namespace: Option<String>,
    /// Optional AND-combined filter applied to the exported records.
    filter: Option<MemoryFilter>,
}

/// Body for `POST /api/v2/import`.
#[derive(Deserialize, Debug)]
pub struct ImportRequest {
    /// Inline records to import (export wire format). Mutually exclusive with `path`.
    records: Option<Vec<MemoryRecord>>,
    /// Path to a JSONL export (default) or a `.vdbdump` bulk file (`format: "bulk"`).
    path: Option<String>,
    /// File format when `path` is set: `"jsonl"` (default) or `"bulk"`.
    format: Option<String>,
    /// FIND-188 (ADR-046 §D5, T1c): mark every imported record that does not
    /// already carry quarantine state as `unreviewed_import`. Records imported
    /// with their own state keep it verbatim (roundtrip fidelity). Rejected
    /// with `400` on `format: "bulk"` (raw engine-path ingest with no per-record
    /// validation) — an unhonoured trust control must not return 200. Default
    /// false.
    quarantine: Option<bool>,
}

/// FIND-347: Enforce that HTTP `/api/v2/export` and `/api/v2/import` never read
/// or write arbitrary absolute host paths when `export_base_dir` is not explicitly
/// configured. Relative paths remain subject to `prevent_path_traversal` (`..`
/// rejected), and when `export_base_dir` IS configured `resolve_export_path`
/// enforces containment inside that base directory.
fn validate_http_export_import_path(db: &crate::sdk::Embedded, raw_path: &str) -> Result<()> {
    crate::storage::ops::prevent_path_traversal(raw_path)?;
    if db.config.export_base_dir.is_none() && std::path::Path::new(raw_path).is_absolute() {
        return Err(Error::Validation {
            field: "path".into(),
            reason: format!(
                "Absolute path '{raw_path}' is not allowed over HTTP when export_base_dir is not configured"
            ),
        });
    }
    Ok(())
}

#[tracing::instrument(skip(state))]
pub async fn export_v2(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<ExportRequest>,
) -> Response {
    let namespace = req.namespace.clone();
    let filter = req.filter.clone();
    match run_db_op(&state, move |db| {
        validate_http_export_import_path(db, &req.path)?;
        match namespace.as_deref() {
            Some(ns) => db.export_namespace(&req.path, ns, filter),
            None => db.export_all(&req.path),
        }
    })
    .await
    {
        Ok(report) => Json(report).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn import_v2(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<ImportRequest>,
) -> Response {
    // FIND-188 (ADR-046 §D5, T1c): import-level quarantine flag. Fail closed on
    // the one path that cannot honour it — `bulk` is a raw engine-path ingest
    // with no per-record validation (MCP-25), so accepting the flag there would
    // return 200 while the untrusted records stay ACTIVE: a silent no-op on a
    // trust control. Same posture as an invalid quarantine op (400), not a
    // prose-only caveat.
    let quarantine = req.quarantine.unwrap_or(false);
    if quarantine && req.format.as_deref() == Some("bulk") {
        return bad_request_response(
            "quarantine is not supported for format=\"bulk\" \
             (raw engine-path ingest, no per-record validation); use format=\"jsonl\"",
        );
    }
    let records = req.records.clone();
    let path = req.path.clone();
    let format = req.format.clone();
    // The three import ops return two report types (ImportReport vs
    // BulkImportReport); normalize to a JSON value to keep one response path.
    match run_db_op(&state, move |db| -> Result<serde_json::Value> {
        let value = if let Some(records) = records {
            serde_json::to_value(db.import_records(records, quarantine)?)
                .map_err(Error::serialization)?
        } else if let Some(path) = path {
            validate_http_export_import_path(db, &path)?;
            if format.as_deref() == Some("bulk") {
                serde_json::to_value(db.bulk_import_file(&path)?).map_err(Error::serialization)?
            } else {
                serde_json::to_value(db.import_file(&path, quarantine)?)
                    .map_err(Error::serialization)?
            }
        } else {
            return Err(Error::InvalidInput(
                "import requires `records` or `path`".into(),
            ));
        };
        Ok(value)
    })
    .await
    {
        Ok(report) => Json(report).into_response(),
        Err(resp) => resp,
    }
}

/// Direction wire enum — `TraversalDirection` (src/graph.rs) is not serde.
#[derive(Deserialize, Debug, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum GraphDirection {
    Forward,
    Reverse,
    Both,
}

impl From<GraphDirection> for crate::graph::TraversalDirection {
    fn from(d: GraphDirection) -> Self {
        match d {
            GraphDirection::Forward => crate::graph::TraversalDirection::Forward,
            GraphDirection::Reverse => crate::graph::TraversalDirection::Reverse,
            GraphDirection::Both => crate::graph::TraversalDirection::Both,
        }
    }
}

/// Body for `POST /api/v2/graph/bfs` and `/dfs`.
#[derive(Deserialize, Debug)]
pub struct GraphTraversalRequest {
    /// Node ids to start from.
    roots: Vec<u128>,
    /// Maximum hop depth from the roots.
    max_depth: usize,
    /// Edge direction: `"forward"` (default), `"reverse"`, or `"both"`.
    direction: Option<GraphDirection>,
}

/// Body for `POST /api/v2/graph/degree` and `/centrality`.
#[derive(Deserialize, Debug)]
pub struct GraphRootsRequest {
    /// Node ids to score.
    roots: Vec<u128>,
}

fn default_pagerank_iterations() -> usize {
    100
}
fn default_pagerank_damping() -> f64 {
    0.85
}
fn default_pagerank_tolerance() -> f64 {
    1e-6
}

/// Body for `POST /api/v2/graph/pagerank`.
#[derive(Deserialize, Debug)]
pub struct GraphPageRankRequest {
    /// Node ids to score.
    roots: Vec<u128>,
    #[serde(default = "default_pagerank_iterations")]
    max_iterations: usize,
    #[serde(default = "default_pagerank_damping")]
    damping: f64,
    #[serde(default = "default_pagerank_tolerance")]
    tolerance: f64,
}

#[tracing::instrument(skip(state))]
pub async fn graph_bfs(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<GraphTraversalRequest>,
) -> Response {
    let roots = req.roots.clone();
    let max_depth = req.max_depth;
    let direction = req.direction.unwrap_or(GraphDirection::Forward).into();
    match run_db_op(&state, move |db| db.graph_bfs(&roots, max_depth, direction)).await {
        Ok(ids) => Json(ids).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn graph_dfs(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<GraphTraversalRequest>,
) -> Response {
    let roots = req.roots.clone();
    let max_depth = req.max_depth;
    let direction = req.direction.unwrap_or(GraphDirection::Forward).into();
    match run_db_op(&state, move |db| db.graph_dfs(&roots, max_depth, direction)).await {
        Ok(ids) => Json(ids).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn graph_degree(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<GraphRootsRequest>,
) -> Response {
    let roots = req.roots.clone();
    match run_db_op(&state, move |db| db.graph_degree_centrality(&roots)).await {
        Ok(scores) => Json(scores).into_response(),
        Err(resp) => resp,
    }
}

/// The GDS module exposes a single centrality op (`degree_centrality`), so
/// `/graph/centrality` maps to the same SDK call as `/graph/degree`.
#[tracing::instrument(skip(state))]
pub async fn graph_centrality(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<GraphRootsRequest>,
) -> Response {
    let roots = req.roots.clone();
    match run_db_op(&state, move |db| db.graph_degree_centrality(&roots)).await {
        Ok(scores) => Json(scores).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn graph_pagerank(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<GraphPageRankRequest>,
) -> Response {
    let roots = req.roots.clone();
    let max_iterations = req.max_iterations;
    let damping = req.damping;
    let tolerance = req.tolerance;
    match run_db_op(&state, move |db| {
        db.graph_page_rank(&roots, max_iterations, damping, tolerance)
    })
    .await
    {
        Ok(scores) => Json(scores).into_response(),
        Err(resp) => resp,
    }
}

// --- Graph v2 (REST-03): desktop-DTO wire with u128-safe string ids --------

/// Wire node — mirror of the desktop `VantaGraphNodeInfo`
/// (desktop/src-tauri/src/connections/types.rs).
#[derive(Serialize, Debug)]
struct GraphNodeDTO {
    /// Numeric node id, serialized as a string (u128 on the core side).
    id: String,
    /// Display label (content/text/__vanta_payload field, id fallback).
    label: String,
    /// Grouping key for coloring (namespace or node type), when known.
    group: Option<String>,
    /// In+out degree centrality (0 when not computed).
    degree: u64,
}

/// Wire edge — mirror of the desktop `VantaGraphEdgeInfo`.
#[derive(Serialize, Debug)]
struct GraphEdgeDTO {
    /// Source node id (string — u128 on the core side).
    source: String,
    /// Target node id (string — u128 on the core side).
    target: String,
    /// Edge label, when the backend exposes one.
    label: Option<String>,
    /// Edge weight, when the backend exposes one.
    weight: Option<f32>,
}

/// Wire traversal result — mirror of the desktop `VantaGraphTraversalResult`.
#[derive(Serialize, Debug, Default)]
struct GraphTraversalDTO {
    nodes: Vec<GraphNodeDTO>,
    edges: Vec<GraphEdgeDTO>,
}

/// Body for `POST /api/v2/graph/v2/bfs` and `/dfs`. Roots are decimal strings
/// so ids above u64::MAX survive the JSON wire (the legacy `/api/v2/graph/*`
/// endpoints take bare u128 numbers, which the browser cannot parse).
#[derive(Deserialize, Debug)]
pub struct GraphV2TraversalRequest {
    /// Node ids to start from (decimal u128 strings).
    roots: Vec<String>,
    /// Maximum hop depth from the roots.
    max_depth: usize,
    /// Edge direction: `"forward"` (default), `"reverse"`, or `"both"`.
    direction: Option<GraphDirection>,
    /// Cap on the returned node count (default 50).
    limit: Option<usize>,
}

/// Body for `POST /api/v2/graph/v2/degree`.
#[derive(Deserialize, Debug)]
pub struct GraphV2DegreeRequest {
    /// Namespace whose records are scored.
    namespace: String,
    /// Cap on the returned node count (default 50).
    limit: Option<usize>,
}

/// Parse a wire node-id string into the core's u128 id (native.rs
/// `parse_node_id`).
fn parse_node_id_str(id: &str) -> Result<u128> {
    id.parse::<u128>().map_err(|_| {
        Error::InvalidInput(format!(
            "invalid node id '{id}': expected a decimal u128 string"
        ))
    })
}

/// Label/group extraction mirror of native.rs `node_record_to_graph_node`.
fn node_record_to_graph_dto(n: &crate::sdk::NodeRecord) -> GraphNodeDTO {
    let label = ["__vanta_payload", "text", "content"]
        .into_iter()
        .find_map(|k| match n.fields.get(k) {
            Some(crate::sdk::Value::String(s)) => Some(s.clone()),
            _ => None,
        })
        .unwrap_or_else(|| n.id.to_string());
    let group = match n.fields.get("type") {
        Some(crate::sdk::Value::String(s)) => Some(s.clone()),
        _ => None,
    };
    GraphNodeDTO {
        id: n.id.to_string(),
        label,
        group,
        degree: 0,
    }
}

/// Build the wire traversal result from visited node ids, mirror of native.rs
/// `graph_traversal_result`: capped at `cap` nodes; each node's outgoing edges
/// become the edge list (source = node, target = edge target).
fn graph_traversal_dto(db: &Embedded, ids: &[u128], cap: usize) -> Result<GraphTraversalDTO> {
    let mut result = GraphTraversalDTO::default();
    for id in ids.iter().take(cap) {
        if let Some(node) = db.get_node(*id)? {
            result.nodes.push(node_record_to_graph_dto(&node));
            for edge in &node.edges {
                result.edges.push(GraphEdgeDTO {
                    source: id.to_string(),
                    target: edge.target.to_string(),
                    label: Some(edge.label.clone()),
                    weight: Some(edge.weight),
                });
            }
        }
    }
    Ok(result)
}

/// POST `/api/v2/graph/v2/bfs` — desktop `VantaGraphTraversalResult` wire with
/// u128-safe string ids (REST-03).
#[tracing::instrument(skip(state))]
pub async fn graph_v2_bfs(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<GraphV2TraversalRequest>,
) -> Response {
    let roots = match req
        .roots
        .iter()
        .map(|r| parse_node_id_str(r))
        .collect::<Result<Vec<u128>>>()
    {
        Ok(roots) => roots,
        Err(e) => return response(&e),
    };
    let max_depth = req.max_depth;
    let direction = req.direction.unwrap_or(GraphDirection::Forward).into();
    let cap = req.limit.unwrap_or(50);
    match run_db_op(&state, move |db| {
        let ids = db.graph_bfs(&roots, max_depth, direction)?;
        graph_traversal_dto(db, &ids, cap)
    })
    .await
    {
        Ok(dto) => Json(dto).into_response(),
        Err(resp) => resp,
    }
}

/// POST `/api/v2/graph/v2/dfs` — desktop `VantaGraphTraversalResult` wire with
/// u128-safe string ids (REST-03).
#[tracing::instrument(skip(state))]
pub async fn graph_v2_dfs(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<GraphV2TraversalRequest>,
) -> Response {
    let roots = match req
        .roots
        .iter()
        .map(|r| parse_node_id_str(r))
        .collect::<Result<Vec<u128>>>()
    {
        Ok(roots) => roots,
        Err(e) => return response(&e),
    };
    let max_depth = req.max_depth;
    let direction = req.direction.unwrap_or(GraphDirection::Forward).into();
    let cap = req.limit.unwrap_or(50);
    match run_db_op(&state, move |db| {
        let ids = db.graph_dfs(&roots, max_depth, direction)?;
        graph_traversal_dto(db, &ids, cap)
    })
    .await
    {
        Ok(dto) => Json(dto).into_response(),
        Err(resp) => resp,
    }
}

/// POST `/api/v2/graph/v2/degree` — desktop `VantaGraphNodeInfo[]` wire with
/// u128-safe string ids (REST-03). Mirrors native.rs `graph_degree`; an
/// empty/unknown namespace resolves to an empty array, not an error (GRAFO-01).
#[tracing::instrument(skip(state))]
pub async fn graph_v2_degree(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<GraphV2DegreeRequest>,
) -> Response {
    let ns = req.namespace;
    let cap = req.limit.unwrap_or(50);
    match run_db_op(&state, move |db| {
        let options = MemoryListOptions {
            limit: cap,
            cursor: None,
            ..Default::default()
        };
        let page = db.list(&ns, options)?;
        if page.records.is_empty() {
            return Ok(Vec::new());
        }
        let node_ids: Vec<u128> = page.records.iter().map(|r| r.node_id).collect();
        let degrees = db.graph_degree_centrality(&node_ids)?;
        Ok(page
            .records
            .into_iter()
            .map(|r| GraphNodeDTO {
                id: r.node_id.to_string(),
                label: r.payload.clone(),
                group: Some(ns.clone()),
                degree: degrees
                    .get(&r.node_id)
                    .map(|(in_d, out_d)| (*in_d + *out_d) as u64)
                    .unwrap_or(0),
            })
            .collect())
    })
    .await
    {
        Ok(nodes) => Json(nodes).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn maintenance_purge(State(state): State<Arc<ServerState>>) -> Response {
    match run_db_op(&state, move |db| db.purge_expired()).await {
        Ok(purged) => Json(serde_json::json!({ "purged": purged })).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn maintenance_compact(State(state): State<Arc<ServerState>>) -> Response {
    match run_db_op(&state, move |db| db.compact_layout()).await {
        Ok(freed_bytes) => Json(serde_json::json!({ "freed_bytes": freed_bytes })).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn maintenance_flush(State(state): State<Arc<ServerState>>) -> Response {
    match run_db_op(&state, move |db| db.flush()).await {
        Ok(()) => Json(serde_json::json!({ "flushed": true })).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn maintenance_rebuild_index(State(state): State<Arc<ServerState>>) -> Response {
    match run_db_op(&state, move |db| db.rebuild_index()).await {
        Ok(report) => Json(report).into_response(),
        Err(resp) => resp,
    }
}

/// Body of `POST /api/v2/code/index` (R11).
#[derive(Deserialize, Debug)]
pub struct CodeIndexRequest {
    /// Target memory namespace (a dedicated index namespace is recommended).
    pub namespace: String,
    /// Root directory to scan (source files only; denylisted dirs skipped).
    pub path: String,
    /// Max files to index this run. Omitted/out of range → the indexer's own
    /// default (200) and hard cap (2000) apply, so those constants live in
    /// one crate (`vantadb-code`) instead of being duplicated here.
    pub max_files: Option<usize>,
}

/// `POST /api/v2/code/index` (R11): index a source tree into a memory
/// namespace and return the pass report.
///
/// The pipeline is host-injected ([`CodeIndexFn`]) because the core crate
/// cannot depend on `vantadb-code`/`vantadb-mcp` (Cargo forbids the cycle);
/// `vantadb-server` supplies the real implementation through
/// [`crate::server::state::ServerHooks::code_index`]. Without it the route
/// answers `503` — never a silent no-op.
///
/// `path` arrives from the network and is treated as untrusted: it goes
/// through the shared core guard [`crate::storage::validate_index_root`] (the
/// same one the MCP `code_index`/`code_watch` handlers use), which rejects
/// empty paths, NUL bytes, `..` components and non-directories. The route
/// inherits the same auth/RBAC/rate-limit layers as the rest of `/api/v2/*`
/// and runs in the long-running timeout group.
#[tracing::instrument(skip(state))]
pub async fn code_index(
    State(state): State<Arc<ServerState>>,
    Extension(code_index): Extension<Option<CodeIndexFn>>,
    Json(req): Json<CodeIndexRequest>,
) -> Response {
    let Some(index) = code_index else {
        return problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "code indexing is not available on this server",
        );
    };
    let namespace = req.namespace.trim().to_string();
    if namespace.is_empty() || namespace.contains('\0') {
        return bad_request_response("'namespace' must be non-empty and free of NUL bytes");
    }
    let path = req.path;
    let max_files = req.max_files;
    match run_db_op(&state, move |db| {
        // Trust boundary: one shared guard for the HTTP and MCP surfaces
        // (`vantadb::storage::validate_index_root`) instead of per-surface copies.
        let root = crate::storage::validate_index_root(&path)?;
        index(db, &namespace, &root, max_files)
    })
    .await
    {
        Ok(report) => Json(report).into_response(),
        Err(resp) => resp,
    }
}

/// Query params for `GET /api/v2/threads`.
#[derive(Deserialize, Debug)]
pub struct ThreadsListParams {
    /// Maximum number of threads to return.
    #[serde(default = "default_threads_limit")]
    limit: usize,
    /// Opaque cursor from a previous page's `next_cursor`.
    cursor: Option<String>,
}

fn default_threads_limit() -> usize {
    100
}

/// Page-shaped thread listing (REST-06): cursor + `has_more`.
#[derive(Serialize)]
struct ThreadsPageV2 {
    threads: Vec<ThreadDTO>,
    next_cursor: Option<String>,
    has_more: bool,
}

/// Body for `POST /api/v2/threads`.
#[derive(Deserialize, Debug)]
pub struct ThreadCreateRequest {
    /// Human-readable thread title.
    title: String,
    /// Optional time-to-live in seconds for the thread.
    ttl_secs: Option<u64>,
}

/// Body for `POST /api/v2/threads/{id}` (send a message).
#[derive(Deserialize, Debug)]
pub struct ThreadMessageRequest {
    /// Message role (`user`, `assistant`, ...).
    role: String,
    /// Message content.
    content: String,
}

/// Wire view of a thread — `MessageThread.thread_id` is a bare `u128` that
/// serde cannot emit as a JSON number (out of u64 range), so it travels as a
/// string, consistent with `u128_serde` elsewhere in the SDK wire format.
#[derive(Serialize)]
struct ThreadDTO {
    thread_id: String,
    title: String,
    messages: Vec<crate::agentic::Message>,
    created_at: u64,
    updated_at: u64,
    metadata: std::collections::HashMap<String, String>,
}

impl From<crate::agentic::MessageThread> for ThreadDTO {
    fn from(t: crate::agentic::MessageThread) -> Self {
        Self {
            thread_id: t.thread_id.to_string(),
            title: t.title,
            messages: t.messages,
            created_at: t.created_at,
            updated_at: t.updated_at,
            metadata: t.metadata,
        }
    }
}

#[tracing::instrument(skip(state))]
pub async fn threads_list(
    State(state): State<Arc<ServerState>>,
    Query(params): Query<ThreadsListParams>,
) -> Response {
    let limit = clamp_limit(params.limit).max(1);
    let skip = match params.cursor.as_deref() {
        Some(raw) => match decode_cursor(raw) {
            Ok(position) => position,
            Err(e) => return bad_cursor_response(&e),
        },
        None => 0,
    };
    // Fetch one extra thread to learn whether a next page exists, then trim.
    match run_db_op(&state, move |db| {
        db.list_threads(limit.saturating_add(1), skip)
    })
    .await
    {
        Ok(mut threads) => {
            let (has_more, next_cursor) = page_meta(threads.len(), limit, skip);
            threads.truncate(limit);
            let dtos: Vec<ThreadDTO> = threads.into_iter().map(ThreadDTO::from).collect();
            Json(ThreadsPageV2 {
                threads: dtos,
                next_cursor,
                has_more,
            })
            .into_response()
        }
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn threads_create(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<ThreadCreateRequest>,
) -> Response {
    let title = req.title.clone();
    let ttl_secs = req.ttl_secs;
    match run_db_op(&state, move |db| db.create_thread(&title, ttl_secs)).await {
        Ok(thread_id) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "thread_id": thread_id.to_string() })),
        )
            .into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn threads_get(
    State(state): State<Arc<ServerState>>,
    AxumPath(thread_id): AxumPath<u128>,
) -> Response {
    match run_db_op(&state, move |db| db.get_thread(thread_id)).await {
        Ok(Some(thread)) => Json(ThreadDTO::from(thread)).into_response(),
        Ok(None) => thread_not_found_response(thread_id),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn threads_send_message(
    State(state): State<Arc<ServerState>>,
    AxumPath(thread_id): AxumPath<u128>,
    Json(req): Json<ThreadMessageRequest>,
) -> Response {
    let role = req.role.clone();
    let content = req.content.clone();
    match run_db_op(&state, move |db| {
        db.send_message(thread_id, &role, &content)
    })
    .await
    {
        Ok(()) => Json(serde_json::json!({ "sent": true })).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn threads_delete(
    State(state): State<Arc<ServerState>>,
    AxumPath(thread_id): AxumPath<u128>,
) -> Response {
    match run_db_op(&state, move |db| db.delete_thread(thread_id)).await {
        Ok(()) => Json(serde_json::json!({ "deleted": true })).into_response(),
        Err(resp) => resp,
    }
}

/// Body for `POST /api/v2/conversations` (F3 data plane): record one message in a
/// conversation. When `thread_id` is absent, a new thread is created first —
/// the agent does not need to pre-create a thread to accumulate context.
#[derive(Deserialize, Debug)]
pub struct ConversationAddRequest {
    /// Existing thread id (u128 as decimal string). When absent, a thread is
    /// created with `title` (defaults to `"conversation"`) and `ttl_secs`.
    thread_id: Option<String>,
    /// Human-readable thread title, used only when creating a new thread.
    title: Option<String>,
    /// Message role (`user`, `assistant`, ...).
    role: String,
    /// Message content.
    content: String,
    /// Optional time-to-live in seconds for a newly created thread.
    ttl_secs: Option<u64>,
}

#[tracing::instrument(skip(state))]
pub async fn conversation_add(
    State(state): State<Arc<ServerState>>,
    request_id: RequestId,
    Json(req): Json<ConversationAddRequest>,
) -> Response {
    let thread_id = match req.thread_id.as_deref() {
        Some(raw) => match raw.parse::<u128>() {
            Ok(id) => Some(id),
            Err(_) => {
                return bad_request_response(format!("invalid thread_id: {raw:?}"));
            }
        },
        None => None,
    };
    // Humble object (B1): wire parsing stays here; the create → send →
    // audit → trigger orchestration lives in `StartConversationUseCase`.
    // `trigger` is cloned (Arc) so the 'static db closure can own it.
    let cmd = StartConversationCommand {
        thread_id,
        title: req.title.clone(),
        ttl_secs: req.ttl_secs,
        role: req.role.clone(),
        content: req.content.clone(),
        // SRV-02: carry the caller's tracing id into the audit event.
        request_id: request_id.0.clone(),
    };
    let trigger = state.conversation_trigger.clone();

    match run_db_op(&state, move |db| {
        StartConversationUseCase::execute(&ServerConversationPorts { db, trigger }, cmd)
    })
    .await
    {
        Ok(id) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "success": true, "thread_id": id.to_string() })),
        )
            .into_response(),
        Err(resp) => resp,
    }
}

/// Query params for `GET /api/v2/skills` (F3 data plane): head rows of the
/// skill store with optional filters — enough for prompt-injection use cases.
#[derive(Deserialize, Debug)]
pub struct SkillListingParams {
    /// Only list skills owned by this agent.
    owner_agent: Option<String>,
    /// Only list skills whose name starts with this prefix.
    name_prefix: Option<String>,
    /// Maximum number of items to return (default 50, capped at 200).
    limit: Option<usize>,
    /// Opaque cursor from a previous page's `next_cursor`.
    cursor: Option<String>,
}

/// Lean wire view of a skill head row — skill metadata without the content
/// body (the listing is for prompt injection, not for dumping full skills).
#[derive(Serialize)]
struct SkillListingItem {
    skill_id: String,
    version: u64,
    name: String,
    owner_agent: String,
    description: String,
}

#[tracing::instrument(skip(state))]
pub async fn skill_listing(
    State(state): State<Arc<ServerState>>,
    Query(params): Query<SkillListingParams>,
) -> Response {
    let owner_agent = params.owner_agent;
    let name_prefix = params.name_prefix;
    let limit = params.limit.unwrap_or(50).clamp(1, 200);
    let skip = match params.cursor.as_deref() {
        Some(raw) => match decode_cursor(raw) {
            Ok(position) => position,
            Err(e) => return bad_cursor_response(&e),
        },
        None => 0,
    };
    match run_db_op(&state, move |db| {
        let engine = db.engine_handle()?;
        let store = crate::skills::SkillStore::new(&engine);
        list_skills_page(&store, owner_agent, name_prefix, limit, skip)
    })
    .await
    {
        Ok(page) => {
            let returned = page.items.len();
            let total = page.total;
            let has_more = skip.saturating_add(returned) < total;
            let next_cursor = has_more.then(|| encode_cursor(skip.saturating_add(returned)));
            let items: Vec<SkillListingItem> = page
                .items
                .into_iter()
                .map(|r| SkillListingItem {
                    skill_id: r.skill_id,
                    version: r.version,
                    name: r.name,
                    owner_agent: r.owner_agent,
                    description: r.description,
                })
                .collect();
            Json(serde_json::json!({
                "items": items,
                "total": total,
                "next_cursor": next_cursor,
                "has_more": has_more,
            }))
            .into_response()
        }
        Err(resp) => resp,
    }
}

/// Query params for the mutating skill endpoints (PUT/PATCH/DELETE).
///
/// `expected_version` is the optimistic lock (MEM-06 pattern): a stale value
/// surfaces as 409 via `Error::ExecutionConflict`. `owner_agent` is
/// checked against the head's owner — a mismatch returns the SAME 404 as a
/// missing skill (no existence oracle for other agents' skills).
#[derive(Deserialize, Debug)]
pub struct SkillMutationParams {
    owner_agent: String,
    expected_version: u64,
}

/// Resolve a skill head enforcing ownership. Missing skill and foreign-owned
/// skill are indistinguishable on the wire (both `NotFound` → 404).
fn require_owned_head(
    store: &crate::skills::SkillStore<'_>,
    skill_id: &str,
    owner_agent: &str,
) -> crate::error::Result<crate::sdk::SkillRecord> {
    match store.get_head(skill_id)? {
        Some(head) if head.owner_agent == owner_agent => Ok(head),
        _ => Err(Error::NotFound {
            kind: "skill".into(),
            id: skill_id.into(),
        }),
    }
}

/// `POST /api/v2/skills` — create a skill (version 1). Idempotent when the
/// same `(owner_agent, name)` + content already exists (`idempotent: true`).
#[tracing::instrument(skip(state))]
pub async fn skill_create(
    State(state): State<Arc<ServerState>>,
    Json(input): Json<crate::sdk::SkillCreateInput>,
) -> Response {
    match run_db_op(&state, move |db| {
        let engine = db.engine_handle()?;
        crate::skills::SkillStore::new(&engine).create(input)
    })
    .await
    {
        Ok(result) => (StatusCode::CREATED, Json(result)).into_response(),
        Err(resp) => resp,
    }
}

/// `PUT /api/v2/skills/{skill_id}?owner_agent=…&expected_version=…` — full
/// update of description+content, appending a new version.
#[tracing::instrument(skip(state))]
pub async fn skill_update(
    State(state): State<Arc<ServerState>>,
    AxumPath(skill_id): AxumPath<String>,
    Query(params): Query<SkillMutationParams>,
    Json(input): Json<crate::sdk::SkillUpdateInput>,
) -> Response {
    match run_db_op(&state, move |db| {
        let engine = db.engine_handle()?;
        let store = crate::skills::SkillStore::new(&engine);
        require_owned_head(&store, &skill_id, &params.owner_agent)?;
        store.update(&skill_id, params.expected_version, input)
    })
    .await
    {
        Ok(result) => Json(result).into_response(),
        Err(resp) => resp,
    }
}

/// `PATCH /api/v2/skills/{skill_id}?owner_agent=…&expected_version=…` —
/// partial update; only provided fields change.
#[tracing::instrument(skip(state))]
pub async fn skill_patch(
    State(state): State<Arc<ServerState>>,
    AxumPath(skill_id): AxumPath<String>,
    Query(params): Query<SkillMutationParams>,
    Json(input): Json<crate::sdk::SkillPatchInput>,
) -> Response {
    match run_db_op(&state, move |db| {
        let engine = db.engine_handle()?;
        let store = crate::skills::SkillStore::new(&engine);
        require_owned_head(&store, &skill_id, &params.owner_agent)?;
        store.patch(&skill_id, params.expected_version, input)
    })
    .await
    {
        Ok(result) => Json(result).into_response(),
        Err(resp) => resp,
    }
}

/// `DELETE /api/v2/skills/{skill_id}?owner_agent=…&expected_version=…` —
/// removes every version plus the head index row.
#[tracing::instrument(skip(state))]
pub async fn skill_delete(
    State(state): State<Arc<ServerState>>,
    AxumPath(skill_id): AxumPath<String>,
    Query(params): Query<SkillMutationParams>,
) -> Response {
    match run_db_op(&state, move |db| {
        let engine = db.engine_handle()?;
        let store = crate::skills::SkillStore::new(&engine);
        require_owned_head(&store, &skill_id, &params.owner_agent)?;
        store.delete(&skill_id, params.expected_version)
    })
    .await
    {
        Ok(deleted) => Json(serde_json::json!({ "deleted": deleted })).into_response(),
        Err(resp) => resp,
    }
}

#[tracing::instrument(skip(state))]
pub async fn snapshots_list(State(state): State<Arc<ServerState>>) -> Response {
    match run_db_op(&state, move |db| db.list_snapshots()).await {
        Ok(names) => Json(names).into_response(),
        Err(resp) => resp,
    }
}

/// `FsSnapshot` (storage/engine) is not serializable (`created_at` is a
/// monotonic `Instant`), so the wire shape carries name + path only.
#[tracing::instrument(skip(state))]
pub async fn snapshots_create(
    State(state): State<Arc<ServerState>>,
    AxumPath(name): AxumPath<String>,
) -> Response {
    let name_label = name.clone();
    match run_db_op(&state, move |db| db.create_snapshot(&name)).await {
        Ok(snapshot) => (
            StatusCode::CREATED,
            Json(serde_json::json!({
                "name": name_label,
                "path": snapshot.path.to_string_lossy(),
            })),
        )
            .into_response(),
        Err(resp) => resp,
    }
}

/// Wire shape for `GET /_admin/config` (MCP-05).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct AdminConfigResponse {
    pub version: String,
    pub mcp_profile: String,
    pub read_only: bool,
    pub protocol_version: String,
}

/// `GET /_admin/config` — runtime metadata, version, active profile, and read-only status.
#[tracing::instrument(skip(state))]
pub async fn admin_config(State(state): State<Arc<ServerState>>) -> Json<AdminConfigResponse> {
    let mcp_profile = std::env::var("VANTADB_MCP_PROFILE").unwrap_or_else(|_| "brain".to_string());
    Json(AdminConfigResponse {
        version: env!("CARGO_PKG_VERSION").to_string(),
        mcp_profile,
        read_only: state.storage.read_only,
        protocol_version: "2025-06-18".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_limit_to_max_k() {
        assert_eq!(clamp_limit(100), 100);
        assert_eq!(clamp_limit(MAX_K), MAX_K);
        assert_eq!(clamp_limit(MAX_K + 1), MAX_K);
        assert_eq!(clamp_limit(usize::MAX), MAX_K);
    }

    #[test]
    fn clamps_search_page_to_max_k() {
        // D5c: page_size y top_k derivado nunca superan MAX_K (DoS).
        let page_size = clamp_limit(1_000_000);
        let top_k = clamp_limit(500usize.saturating_add(page_size).saturating_add(1));
        assert_eq!(page_size, MAX_K);
        assert_eq!(top_k, MAX_K);
    }

    #[tokio::test]
    async fn admin_config_returns_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let storage =
            Arc::new(crate::storage::StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let db = crate::sdk::Embedded::from_engine(storage.clone());
        let circuit_breaker = Arc::new(crate::circuit_breaker::CircuitBreaker::new(
            5,
            std::time::Duration::from_secs(30),
        ));
        let pool = Arc::new(crate::connection_pool::ConnectionPool::new(
            10,
            std::time::Duration::from_secs(5),
        ));
        let state = Arc::new(ServerState {
            storage: storage.clone(),
            db,
            circuit_breaker,
            pool,
            api_key: None,
            alt_api_key: None,
            jwt_secret: None,
            rbac_config: crate::config::RbacConfig::default(),
            trusted_proxies: Vec::new(),
            allow_insecure: true,
            conversation_trigger: None,
            activity_tracker: Arc::new(crate::server::self_healing::ActivityTracker::new()),
        });
        let Json(res) = admin_config(State(state)).await;
        assert_eq!(res.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(res.protocol_version, "2025-06-18");
        assert!(!res.read_only);
    }

    /// FIND-1082: the HTTP surface returns the shared validator's message for
    /// an invalid index root — identical to what the MCP surface renders.
    #[tokio::test]
    async fn code_index_path_errors_are_the_shared_validator_message() {
        let dir = tempfile::tempdir().unwrap();
        let storage =
            Arc::new(crate::storage::StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let db = crate::sdk::Embedded::from_engine(storage.clone());
        let circuit_breaker = Arc::new(crate::circuit_breaker::CircuitBreaker::new(
            5,
            std::time::Duration::from_secs(30),
        ));
        let pool = Arc::new(crate::connection_pool::ConnectionPool::new(
            10,
            std::time::Duration::from_secs(5),
        ));
        let state = Arc::new(ServerState {
            storage: storage.clone(),
            db,
            circuit_breaker,
            pool,
            api_key: None,
            alt_api_key: None,
            jwt_secret: None,
            rbac_config: crate::config::RbacConfig::default(),
            trusted_proxies: Vec::new(),
            allow_insecure: true,
            conversation_trigger: None,
            activity_tracker: Arc::new(crate::server::self_healing::ActivityTracker::new()),
        });
        fn never_indexes(
            _db: &Embedded,
            _namespace: &str,
            _root: &std::path::Path,
            _max_files: Option<usize>,
        ) -> Result<serde_json::Value> {
            panic!("the indexer must not run when the path is invalid")
        }

        let file = dir.path().join("plain.txt");
        std::fs::write(&file, "not a dir").unwrap();
        let missing = dir.path().join("definitely-not-there");
        for bad in [
            "../escape".to_string(),
            String::new(),
            file.to_string_lossy().into_owned(),
            missing.to_string_lossy().into_owned(),
        ] {
            let req = CodeIndexRequest {
                namespace: "ns".into(),
                path: bad.clone(),
                max_files: None,
            };
            let resp = code_index(
                State(state.clone()),
                Extension(Some(never_indexes as CodeIndexFn)),
                Json(req),
            )
            .await;
            assert_eq!(resp.status(), StatusCode::BAD_REQUEST, "input {bad:?}");
            let body: serde_json::Value = serde_json::from_slice(
                &axum::body::to_bytes(resp.into_body(), 4096).await.unwrap(),
            )
            .unwrap();
            let expected = crate::storage::validate_index_root(&bad).unwrap_err();
            assert_eq!(body["detail"], expected.to_string(), "input {bad:?}");
        }
    }

    // ── FIND-685: HTTP CAS (expected_version → 409 Conflict) ─────────────

    #[tokio::test]
    async fn f685_records_put_expected_version_conflict_is_409_and_leaves_record() {
        let dir = tempfile::tempdir().unwrap();
        let storage =
            Arc::new(crate::storage::StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let db = Embedded::from_engine(storage.clone());
        db.put(MemoryInput::new("cas", "k", "v1")).unwrap();
        let state = Arc::new(ServerState {
            storage: storage.clone(),
            db: db.clone(),
            circuit_breaker: Arc::new(crate::circuit_breaker::CircuitBreaker::new(
                5,
                std::time::Duration::from_secs(30),
            )),
            pool: Arc::new(crate::connection_pool::ConnectionPool::new(
                10,
                std::time::Duration::from_secs(5),
            )),
            api_key: None,
            alt_api_key: None,
            jwt_secret: None,
            rbac_config: crate::config::RbacConfig::default(),
            trusted_proxies: Vec::new(),
            allow_insecure: true,
            conversation_trigger: None,
            activity_tracker: Arc::new(crate::server::self_healing::ActivityTracker::new()),
        });

        // Stale expected_version → 409 with the canonical error code.
        let resp = records_put(
            State(state.clone()),
            Json(MemoryInput {
                expected_version: Some(9),
                ..MemoryInput::new("cas", "k", "v2")
            }),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::CONFLICT);
        let body: serde_json::Value =
            serde_json::from_slice(&axum::body::to_bytes(resp.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(body["status"], 409);
        assert_eq!(body["code"], serde_json::json!("VANTADB_VALIDATION_ERROR"));
        assert!(
            body["detail"]
                .as_str()
                .unwrap()
                .contains("Execution conflict"),
            "body: {body}"
        );
        let rec = db.get("cas", "k").unwrap().unwrap();
        assert_eq!(rec.payload, "v1");
        assert_eq!(rec.version, 1);

        // Matching expected_version commits (201).
        let ok = records_put(
            State(state.clone()),
            Json(MemoryInput {
                expected_version: Some(1),
                ..MemoryInput::new("cas", "k", "v2")
            }),
        )
        .await;
        assert_eq!(ok.status(), StatusCode::CREATED);
        let rec = db.get("cas", "k").unwrap().unwrap();
        assert_eq!(rec.payload, "v2");
        assert_eq!(rec.version, 2);
    }

    #[tokio::test]
    async fn f685_records_put_batch_cas_conflict_is_409_all_or_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let storage =
            Arc::new(crate::storage::StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let db = Embedded::from_engine(storage.clone());
        db.put(MemoryInput::new("cas", "existing", "v1")).unwrap();
        let state = Arc::new(ServerState {
            storage: storage.clone(),
            db: db.clone(),
            circuit_breaker: Arc::new(crate::circuit_breaker::CircuitBreaker::new(
                5,
                std::time::Duration::from_secs(30),
            )),
            pool: Arc::new(crate::connection_pool::ConnectionPool::new(
                10,
                std::time::Duration::from_secs(5),
            )),
            api_key: None,
            alt_api_key: None,
            jwt_secret: None,
            rbac_config: crate::config::RbacConfig::default(),
            trusted_proxies: Vec::new(),
            allow_insecure: true,
            conversation_trigger: None,
            activity_tracker: Arc::new(crate::server::self_healing::ActivityTracker::new()),
        });

        let resp = records_put_batch(
            State(state.clone()),
            Json(vec![
                MemoryInput {
                    expected_version: Some(0),
                    ..MemoryInput::new("cas", "fresh", "new")
                },
                MemoryInput {
                    expected_version: Some(7),
                    ..MemoryInput::new("cas", "existing", "stale")
                },
            ]),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::CONFLICT);
        let body: serde_json::Value =
            serde_json::from_slice(&axum::body::to_bytes(resp.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(body["status"], 409);
        assert_eq!(body["code"], serde_json::json!("VANTADB_VALIDATION_ERROR"));
        assert!(
            db.get("cas", "fresh").unwrap().is_none(),
            "an earlier batch item must not commit when a later one conflicts"
        );
        assert_eq!(db.get("cas", "existing").unwrap().unwrap().payload, "v1");
    }

    // ── FIND-303: HTTP merge endpoint (MEMG-05, ADR-0055) ────────────────

    /// Minimal server state for handler-level tests (same shape as the
    /// FIND-685 tests above, over a real tempdir storage).
    fn merge_state() -> (tempfile::TempDir, Arc<ServerState>) {
        let dir = tempfile::tempdir().unwrap();
        let storage =
            Arc::new(crate::storage::StorageEngine::open(dir.path().to_str().unwrap()).unwrap());
        let db = Embedded::from_engine(storage.clone());
        let state = Arc::new(ServerState {
            storage,
            db,
            circuit_breaker: Arc::new(crate::circuit_breaker::CircuitBreaker::new(
                5,
                std::time::Duration::from_secs(30),
            )),
            pool: Arc::new(crate::connection_pool::ConnectionPool::new(
                10,
                std::time::Duration::from_secs(5),
            )),
            api_key: None,
            alt_api_key: None,
            jwt_secret: None,
            rbac_config: crate::config::RbacConfig::default(),
            trusted_proxies: Vec::new(),
            allow_insecure: true,
            conversation_trigger: None,
            activity_tracker: Arc::new(crate::server::self_healing::ActivityTracker::new()),
        });
        (dir, state)
    }

    /// One writer's version of the shared record, as a sync transport carries it.
    fn writer_record(payload: &str, updated_at_ms: u64) -> MemoryRecord {
        MemoryRecord {
            namespace: "sync/writers".into(),
            key: "shared".into(),
            payload: payload.into(),
            updated_at_ms,
            version: 1,
            ..Default::default()
        }
    }

    /// POST one record through the merge handler; returns the `MergeResult` JSON.
    async fn merge_once(state: &Arc<ServerState>, record: MemoryRecord) -> serde_json::Value {
        let resp = records_merge(State(state.clone()), Json(record)).await;
        assert_eq!(resp.status(), StatusCode::OK);
        serde_json::from_slice(&axum::body::to_bytes(resp.into_body(), 4096).await.unwrap())
            .unwrap()
    }

    #[tokio::test]
    async fn records_merge_converges_across_arrival_orders() {
        let (_dir_a, state_a) = merge_state();
        let (_dir_b, state_b) = merge_state();
        let write_set = [("one", 100u64), ("two", 200), ("three", 300)];

        for (payload, ts) in write_set {
            merge_once(&state_a, writer_record(payload, ts)).await;
        }
        for (payload, ts) in write_set.iter().rev() {
            merge_once(&state_b, writer_record(payload, *ts)).await;
        }

        let a = state_a.db.get("sync/writers", "shared").unwrap().unwrap();
        let b = state_b.db.get("sync/writers", "shared").unwrap().unwrap();
        assert_eq!(
            (a.payload.as_str(), a.updated_at_ms),
            (b.payload.as_str(), b.updated_at_ms),
            "any arrival order of the same write set must converge"
        );
        assert_eq!((a.payload.as_str(), a.updated_at_ms), ("three", 300));
    }

    #[tokio::test]
    async fn records_merge_flags_equal_time_conflict_in_both_orders() {
        let (_dir_ab, state_ab) = merge_state();
        let (_dir_ba, state_ba) = merge_state();

        merge_once(&state_ab, writer_record("alpha", 100)).await;
        let last_ab = merge_once(&state_ab, writer_record("beta", 100)).await;
        merge_once(&state_ba, writer_record("beta", 100)).await;
        let last_ba = merge_once(&state_ba, writer_record("alpha", 100)).await;

        assert_eq!(last_ab["conflict"], true, "a->b must flag the conflict");
        assert_eq!(last_ba["conflict"], true, "b->a must flag the conflict");
        let ab = state_ab.db.get("sync/writers", "shared").unwrap().unwrap();
        let ba = state_ba.db.get("sync/writers", "shared").unwrap().unwrap();
        assert_eq!(
            (ab.payload.as_str(), ab.updated_at_ms),
            (ba.payload.as_str(), ba.updated_at_ms),
            "the equal-time tie-break must declare the same winner in both orders"
        );
    }

    #[tokio::test]
    async fn records_merge_rejects_stale_without_silence() {
        let (_dir, state) = merge_state();
        let seed = merge_once(&state, writer_record("newer", 200)).await;
        assert_eq!(seed["outcome"], "inserted");
        let stale = merge_once(&state, writer_record("older", 100)).await;
        assert_eq!(stale["outcome"], "stale_rejected");
        assert_eq!(stale["conflict"], false);
        assert_eq!(stale["winner_updated_at_ms"], 200);
        let stored = state.db.get("sync/writers", "shared").unwrap().unwrap();
        assert_eq!(stored.payload, "newer", "a stale merge must not overwrite");
    }
}
