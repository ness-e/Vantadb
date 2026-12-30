//! Stdio server loop and JSON-RPC request dispatch.

use crate::config::McpConfig;
use crate::error::McpError;
use crate::handlers::initialize::*;
use crate::handlers::prompts::*;
use crate::handlers::resources::*;
use crate::handlers::tools::*;
use crate::metrics::{ActiveRequestGuard, McpMetrics};
use crate::protocol::{RpcRequest, RpcResponse};
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tracing::{debug, error, info, warn};
use vantadb::executor::Executor;
use vantadb::storage::StorageEngine;

// ── MCP-35 discovery file + writer HTTP ────────────────────────────────────

/// Discovery file written by the writer instance — `{storage_path}/.vanta.server.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerInfo {
    /// OS PID of the writer process.
    pub pid: u32,
    /// HTTP port bound on 127.0.0.1 (ephemeral, OS-assigned).
    pub http_port: u16,
    /// Unix millis when the writer started (diagnostic).
    pub started_at: u64,
    /// Crate version (CARGO_PKG_VERSION) for mismatch diagnostics.
    pub version: String,
}

/// Guard that removes `.vanta.server.json` on Drop iff it still describes
/// *this* listener (`pid` **and** `http_port` match).
/// Holds the fs2 exclusive lock indirectly via the StorageEngine's `_lock_file`.
pub struct WriterGuard {
    path: PathBuf,
    pid: u32,
    http_port: u16,
}

impl Drop for WriterGuard {
    fn drop(&mut self) {
        // Best-effort: only delete if the file still belongs to us. The port is
        // checked as well as the pid: a guard from a previous listener of the
        // same process would otherwise delete the file its successor just
        // wrote (MCP-48 promotion restarts a dead listener in-process).
        if let Ok(content) = std::fs::read_to_string(&self.path) {
            if let Ok(info) = serde_json::from_str::<ServerInfo>(&content) {
                if info.pid == self.pid && info.http_port == self.http_port {
                    let _ = std::fs::remove_file(&self.path);
                    info!(pid = self.pid, path = %self.path.display(), "cleaned discovery file on Drop");
                } else {
                    debug!(
                        self_pid = self.pid,
                        file_pid = info.pid,
                        "skip Drop cleanup: discovery file belongs to another writer"
                    );
                }
            }
        }
    }
}

/// Path to the discovery file for a given storage path.
pub fn discovery_path(storage_path: &str) -> PathBuf {
    Path::new(storage_path).join(".vanta.server.json")
}

/// Write `.vanta.server.json` atomically (temp file + rename) and return its guard.
/// Caller must already hold the fs2 exclusive lock (i.e. StorageEngine is open).
///
/// Atomicity is load-bearing for MCP-48: a concurrent reader must never see a
/// truncated file (it would look like "no writer" while the writer is alive).
fn write_discovery_file(storage_path: &str, http_port: u16) -> std::io::Result<WriterGuard> {
    let pid = std::process::id();
    let started_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let info = ServerInfo {
        pid,
        http_port,
        started_at,
        version: env!("CARGO_PKG_VERSION").to_string(),
    };
    let path = discovery_path(storage_path);
    // Same directory ⇒ the rename is atomic on every platform we ship.
    let tmp = path.with_file_name(".vanta.server.json.tmp");
    // ServerInfo is a plain Serialize struct (strings/ints) — serialization cannot fail.
    #[allow(clippy::expect_used)]
    let json = serde_json::to_string_pretty(&info).expect("ServerInfo serializes");
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&tmp)?;
    use std::io::Write;
    let written = file
        .write_all(json.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp, &path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(WriterGuard {
        path,
        pid,
        http_port,
    })
}

/// MCP-35 generic proxy endpoint: `POST /api/v2/mcp/proxy` forwards any MCP method
/// that needs storage (tools/call, resources/read, etc.) to writer's storage.
/// Loopback-only, but if VANTADB_API_KEY is set the proxy must send `Authorization: Bearer <key>`
/// and we validate it here for parity with `validate_auth_config` / auth_middleware.
async fn mcp_proxy_handler(
    axum::extract::State(state): axum::extract::State<Arc<vantadb::server::state::ServerState>>,
    headers: axum::http::HeaderMap,
    axum::Json(payload): axum::Json<Value>,
) -> axum::response::Response {
    // Parity auth: if writer has api_key, require Bearer match (also accept alt_api_key)
    if let Some(expected) = state.api_key.as_ref().or(state.alt_api_key.as_ref()) {
        let auth = headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok());
        let expected_bearer = format!("Bearer {}", expected);
        let alt_bearer = state.alt_api_key.as_ref().map(|k| format!("Bearer {}", k));
        let ok = auth.is_some_and(|a| a == expected_bearer || alt_bearer.as_deref() == Some(a));
        if !ok {
            // ERR-MCP-01: -32005 vanta_unauthorized per ERROR_HANDLING.md §6.2
            // (-32001 is vanta_busy; the previous hand-rolled code collided).
            // No data.code: auth rejection is not a Error::code() output.
            let body = json!({"success": false, "error": {"code": -32005, "message": "Unauthorized: missing or invalid Bearer token for writer proxy", "data": {"retriable": false}}});
            return (axum::http::StatusCode::UNAUTHORIZED, axum::Json(body)).into_response();
        }
    }
    let method = payload
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("tools/call");
    let params = payload.get("params").cloned();
    let storage = state.storage.clone();
    let cfg = McpConfig::from_storage(&storage);
    // Spawn blocking for tool/resource handlers that need storage
    let result = match method {
        "tools/call" => {
            // params is { name, arguments } for tools/call
            let tool_params = params.clone();
            tokio::task::spawn_blocking(move || {
                let executor = Executor::new(&storage);
                handle_tools_call(&tool_params, &executor, &storage, &cfg)
            })
            .await
        }
        "resources/read" => {
            let res_params = params.clone();
            let cfg2 = cfg.clone();
            tokio::task::spawn_blocking(move || handle_resources_read(&res_params, &storage, &cfg2))
                .await
        }
        _ => {
            let body = json!({"success": false, "error": {"code": -32601, "message": format!("proxy: method not supported: {}", method)}});
            return axum::Json(body).into_response();
        }
    };
    match result {
        Ok(Ok(v)) => axum::Json(json!({"success": true, "data": v})).into_response(),
        Ok(Err(e)) => axum::Json(json!({"success": false, "error": e})).into_response(),
        Err(e) => axum::Json(json!({"success": false, "error": {"code": -32603, "message": format!("proxy panic: {}", e)}})).into_response(),
    }
}

/// Host-side code-indexing pipeline for the core HTTP route (R11).
///
/// Cargo forbids the `vantadb` → `vantadb-code` edge (this crate depends on
/// `vantadb`), so `vantadb-server` injects this function through
/// `ServerHooks::code_index` and `POST /api/v2/code/index`
/// (`src/server/router.rs`) dispatches to it. Shares the pipeline with the
/// MCP `code_index` tool; the core handler owns the untrusted-input checks
/// (empty/NUL/`..`/not-a-directory) before this runs, and `vantadb-code`
/// applies its own `max_files` default and hard cap.
pub fn index_code_http(
    db: &vantadb::sdk::Embedded,
    namespace: &str,
    root: &Path,
    max_files: Option<usize>,
) -> vantadb::error::Result<Value> {
    let max_files = max_files
        .unwrap_or(vantadb_code::DEFAULT_MAX_FILES)
        .clamp(1, vantadb_code::MAX_MAX_FILES);
    let report = vantadb_code::index_repo(db, namespace, root, max_files).map_err(|e| match e {
        vantadb_code::IndexError::Path(msg) => vantadb::error::Error::InvalidInput(msg),
        vantadb_code::IndexError::Engine(err) => err,
    })?;
    serde_json::to_value(report).map_err(|e| vantadb::error::Error::Serialization(Box::new(e)))
}

/// Spawn a minimal HTTP listener on 127.0.0.1:0 for the writer.
/// Returns the guard (keeps file alive) and bound port.
/// The listener serves `GET /api/v2/health` (mirrors health_v2) plus
/// the full `app_with_cors` router for proxy parity (1:1 tools via HTTP).
pub async fn spawn_writer_http(storage: Arc<StorageEngine>) -> std::io::Result<(WriterGuard, u16)> {
    // Derive the base storage path from data_dir (authoritative) — config.storage_path
    // is the default value and does not reflect the `path` argument passed to
    // `StorageEngine::open(path)` when config is None (see init.rs). `data_dir`
    // is `base_path.join("data")`, so parent is the base.
    let storage_path = if storage.data_dir().as_os_str().is_empty() {
        storage.config().storage_path.clone()
    } else {
        storage
            .data_dir()
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| storage.config().storage_path.clone())
    };
    // In-memory backend or read-only never needs a discovery file/HTTP.
    if storage.config().read_only || storage_path.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            "read-only or in-memory: no http needed",
        ));
    }
    if matches!(
        storage.config().backend_kind,
        vantadb::BackendKind::InMemory
    ) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            "in-memory backend: no http needed",
        ));
    }
    // Bind ephemeral loopback port BEFORE writing file (lock order: fs2 → TcpListener → file write)
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let guard = write_discovery_file(&storage_path, port)?;
    // Build full axum router for proxy parity (all /api/v2/*)
    let config = storage.config().clone();
    let api_key: Option<std::sync::Arc<str>> = config.api_key.as_deref().map(std::sync::Arc::from);
    let alt_api_key: Option<std::sync::Arc<str>> =
        config.alt_api_key.as_deref().map(std::sync::Arc::from);
    let circuit_breaker = std::sync::Arc::new(vantadb::circuit_breaker::CircuitBreaker::new(
        config.circuit_breaker_failure_threshold,
        Duration::from_secs(config.circuit_breaker_open_timeout_secs),
    ));
    let pool = std::sync::Arc::new(vantadb::connection_pool::ConnectionPool::new(
        config.max_connections,
        Duration::from_millis(config.pool_acquire_timeout_ms),
    ));
    let state = std::sync::Arc::new(vantadb::server::state::ServerState {
        storage: storage.clone(),
        db: vantadb::sdk::Embedded::from_engine(storage.clone()),
        circuit_breaker,
        pool,
        api_key,
        alt_api_key,
        jwt_secret: config.jwt_secret.as_deref().map(std::sync::Arc::from),
        rbac_config: config.rbac_config.clone(),
        trusted_proxies: config.trusted_proxies.clone(),
        // FIND-1044: this writer listener is loopback-only (ephemeral port,
        // reachable solely through the discovery file) and the MCP server
        // itself already serves unauthenticated when no key is configured
        // (`server.rs` parity check). Keep that posture explicitly instead of
        // inheriting the core server's fail-closed default, which would break
        // default MCP usage; a configured key still enforces Bearer auth.
        allow_insecure: config.allow_insecure
            || (config.api_key.is_none() && config.jwt_secret.is_none()),
        conversation_trigger: None,
        activity_tracker: std::sync::Arc::new(vantadb::server::ActivityTracker::new()),
    });
    // Ensure indexes current for health probe to succeed (same as bootstrap)
    if !config.read_only {
        let db = state.db.clone();
        let _ = tokio::task::spawn_blocking(move || db.ensure_indexes_current()).await;
    }
    let base_router = vantadb::server::router::app_with_extra(
        state.clone(),
        config.rate_limit_rpm,
        &config.allowed_origins,
        Some(index_code_http),
    );
    let base_router =
        vantadb::server::router::mount_dashboard(base_router, config.dashboard_dir.as_deref());
    // MCP-35 proxy endpoint for 1:1 tools parity (writer side)
    let proxy_router = axum::Router::new()
        .route("/api/v2/mcp/proxy", axum::routing::post(mcp_proxy_handler))
        .with_state(state.clone());
    let router = base_router.merge(proxy_router);
    // Spawn serve task — holds listener, does not block caller
    tokio::spawn(async move {
        if let Err(e) = axum::serve(
            listener,
            router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        {
            warn!(error = %e, "writer http listener terminated");
        }
    });
    info!(pid = guard.pid, port, path = %guard.path.display(), "VantaDB writer active");
    // SIGTERM / Ctrl-C cleanup: remove file only if it still describes this
    // listener (guard's Drop already does; this is extra for the signal path).
    let sig_path = guard.path.clone();
    let sig_pid = guard.pid;
    let sig_port = guard.http_port;
    tokio::spawn(async move {
        #[cfg(unix)]
        {
            let mut sigterm =
                match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
                    Ok(s) => s,
                    Err(_) => return,
                };
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {},
                _ = sigterm.recv() => {},
            }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
        // Best-effort cleanup on signal — guard's Drop is primary
        if let Ok(content) = std::fs::read_to_string(&sig_path) {
            if let Ok(info) = serde_json::from_str::<ServerInfo>(&content) {
                if info.pid == sig_pid && info.http_port == sig_port {
                    let _ = std::fs::remove_file(&sig_path);
                    info!(
                        pid = sig_pid,
                        port = sig_port,
                        "cleaned discovery file on signal"
                    );
                }
            }
        }
    });
    Ok((guard, port))
}

// ── Cancellation registry (MCP-05 / PRD-03) ────────────────────────────────

/// Thread-safe registry for cancelled JSON-RPC request IDs (MCP-05 / PRD-03).
#[derive(Debug, Clone, Default)]
pub struct CancellationRegistry {
    cancelled: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
}

impl CancellationRegistry {
    /// Create a new empty cancellation registry.
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(std::sync::Mutex::new(std::collections::HashSet::new())),
        }
    }

    /// Mark a request ID as cancelled.
    pub fn cancel(&self, request_id: &str) {
        if let Ok(mut set) = self.cancelled.lock() {
            set.insert(request_id.to_string());
        }
    }

    /// Check whether a request ID has been marked as cancelled.
    pub fn is_cancelled(&self, request_id: &str) -> bool {
        if let Ok(set) = self.cancelled.lock() {
            set.contains(request_id)
        } else {
            false
        }
    }

    /// Remove a request ID from the registry.
    pub fn remove(&self, request_id: &str) {
        if let Ok(mut set) = self.cancelled.lock() {
            set.remove(request_id);
        }
    }

    /// Number of active cancellations.
    pub fn len(&self) -> usize {
        self.cancelled.lock().map(|s| s.len()).unwrap_or(0)
    }

    /// Check if registry is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

// ── Stdio server (main entry point) ───────────────────────────────────────

/// Run the MCP server over stdin/stdout (JSON-RPC 2.0).
///
/// Supports graceful shutdown via SIGINT/Ctrl-C.  All blocking operations
/// are dispatched through a tokio blocking pool with a concurrency semaphore
/// and an optional per-request timeout.
pub async fn run_stdio_server(storage: Arc<StorageEngine>) {
    let config = McpConfig::from_storage(&storage);

    // MCP-01: a raw StorageEngine (as the server binary opens) skips the
    // `Embedded::open_with_config` index reconciliation, so
    // text_query / hybrid / text-filter searches fail on fresh DBs with
    // "text_index not found: bm25". Ensure index state at startup:
    // idempotent — no-op when counts match, rebuilds only when state is
    // missing/stale (existing DBs), writes fresh empty state for new DBs.
    if !storage.config().read_only {
        let embedded = vantadb::Embedded::from_engine(storage.clone());
        if let Err(e) = embedded.ensure_indexes_current() {
            error!(
                error = %e,
                "Failed to ensure index state at startup; text search may be unavailable"
            );
        }
    }

    // MCP-35 Step1: writer discovery file + ephemeral HTTP (127.0.0.1:0)
    // Order: fs2 lock already held via StorageEngine → TcpListener → file write
    // Guard lives for the whole server lifetime (Drop cleans pid==self).
    let _writer_guard: Option<WriterGuard> = if !storage.config().read_only
        && !storage.config().storage_path.is_empty()
        && !matches!(
            storage.config().backend_kind,
            vantadb::BackendKind::InMemory
        ) {
        match spawn_writer_http(storage.clone()).await {
            Ok((g, port)) => {
                info!(
                    pid = g.pid,
                    port, "VantaDB writer http ready (.vanta.server.json)"
                );
                Some(g)
            }
            Err(e) => {
                debug!(error = %e, "writer http not started (in-memory or bind failed)");
                None
            }
        }
    } else {
        None
    };

    let semaphore = Arc::new(tokio::sync::Semaphore::new(config.max_concurrency));
    let metrics = Arc::new(McpMetrics::default());
    let cancellations = Arc::new(CancellationRegistry::new());
    let running = Arc::new(AtomicBool::new(true));

    // Graceful shutdown on SIGINT / Ctrl-C.
    let sig_running = running.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            info!("Received SIGINT, initiating graceful shutdown");
            sig_running.store(false, Ordering::SeqCst);
        }
    });

    // Periodic metrics logging (every 30 s) — makes active_requests observable at runtime.
    let metrics_logger = metrics.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        loop {
            interval.tick().await;
            info!(
                active = metrics_logger.active_requests.load(Ordering::Relaxed),
                total = metrics_logger.requests_total.load(Ordering::Relaxed),
                errors = metrics_logger.errors_total.load(Ordering::Relaxed),
                "MCP server metrics",
            );
        }
    });

    info!(
        max_concurrency = config.max_concurrency,
        request_timeout_ms = config.request_timeout.as_millis(),
        "MCP stdio server started"
    );

    serve_lines(
        &storage,
        &config,
        &semaphore,
        &metrics,
        &cancellations,
        &running,
        tokio::io::stdin(),
        tokio::io::stdout(),
    )
    .await;

    // MCP-43: stop the memory scheduler here, not in the caller — `_writer_guard`
    // above drops on return, and advertising "no writer" while a pass is still
    // running (and could enqueue more work) is exactly the shutdown ordering
    // this task must not leave open. Idempotent: a caller that already stopped
    // it (or never started one) gets a no-op.
    crate::memory_scheduler::stop().await;

    info!(
        total = metrics.requests_total.load(Ordering::Relaxed),
        errors = metrics.errors_total.load(Ordering::Relaxed),
        "MCP stdio server shut down"
    );
}

/// Upper bound for a single newline-delimited JSON-RPC frame (16 MiB).
/// Above the 10 MiB inline transfer payload cap (`MAX_TRANSFER_BYTES`) to leave
/// headroom for JSON escaping and envelope metadata, while preventing a peer
/// from OOMing the server with a giant line lacking `\n`.
const MAX_JSONRPC_LINE_BYTES: usize = 16 * 1024 * 1024;

/// Result of reading one bounded newline-delimited JSON-RPC frame.
enum BoundedLine {
    /// Complete line (trailing `\n` and optional `\r` stripped).
    Line(String),
    /// Line exceeded `max_bytes`; remaining bytes up to `\n`/EOF were drained.
    TooLong,
    /// Clean EOF with no pending bytes.
    Eof,
}

/// Read one `\n`-delimited UTF-8 line without buffering more than `max_bytes`.
///
/// When a line exceeds `max_bytes`, the buffer is dropped immediately and the
/// rest of the line is drained up to `\n` (or EOF) so subsequent valid frames
/// on the same stream remain readable.
async fn read_bounded_line<R: AsyncBufReadExt + Unpin>(
    reader: &mut R,
    max_bytes: usize,
) -> std::io::Result<BoundedLine> {
    let mut buf = Vec::new();
    let mut total = 0usize;
    let mut exceeded = false;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            return if total == 0 {
                Ok(BoundedLine::Eof)
            } else if exceeded {
                Ok(BoundedLine::TooLong)
            } else {
                if buf.ends_with(b"\r") {
                    buf.pop();
                }
                match String::from_utf8(buf) {
                    Ok(s) => Ok(BoundedLine::Line(s)),
                    Err(e) => Err(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
                }
            };
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            let new_total = total.saturating_add(pos);
            if !exceeded {
                if new_total > max_bytes {
                    exceeded = true;
                    buf.clear();
                } else {
                    buf.extend_from_slice(&available[..pos]);
                }
            }
            reader.consume(pos + 1);
            if exceeded {
                return Ok(BoundedLine::TooLong);
            }
            if buf.ends_with(b"\r") {
                buf.pop();
            }
            return match String::from_utf8(buf) {
                Ok(s) => Ok(BoundedLine::Line(s)),
                Err(e) => Err(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
            };
        }
        let len = available.len();
        total = total.saturating_add(len);
        if !exceeded {
            if total > max_bytes {
                exceeded = true;
                buf.clear();
            } else {
                buf.extend_from_slice(available);
            }
        }
        reader.consume(len);
    }
}

/// Read newline-delimited JSON-RPC messages from `reader`, dispatching each
/// one and writing its response to `writer`.
///
/// Split out of [`run_stdio_server`] (which owns real stdin/stdout) so tests
/// can drive the raw wire format through in-memory duplex pipes.
async fn serve_lines<R, W>(
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
    semaphore: &Arc<tokio::sync::Semaphore>,
    metrics: &Arc<McpMetrics>,
    cancellations: &Arc<CancellationRegistry>,
    running: &AtomicBool,
    reader: R,
    writer: W,
) where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    serve_lines_with_limit(
        storage,
        config,
        semaphore,
        metrics,
        cancellations,
        running,
        reader,
        writer,
        MAX_JSONRPC_LINE_BYTES,
    )
    .await;
}

/// Like [`serve_lines`] with an explicit per-line byte limit (test seam).
#[allow(clippy::too_many_arguments)]
async fn serve_lines_with_limit<R, W>(
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
    semaphore: &Arc<tokio::sync::Semaphore>,
    metrics: &Arc<McpMetrics>,
    cancellations: &Arc<CancellationRegistry>,
    running: &AtomicBool,
    reader: R,
    writer: W,
    max_line_bytes: usize,
) where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let mut reader = BufReader::new(reader);
    // MOD-08: requests are dispatched to background tasks so the reader loop
    // keeps draining stdin while one is in flight (no backpressure on a burst
    // of pipelined requests). Every response write is serialized through this
    // single lock so concurrent tasks never interleave bytes on stdout.
    let stdout = Arc::new(tokio::sync::Mutex::new(writer));
    // Track in-flight responses so shutdown drains them before returning (MOD-09).
    let mut inflight = tokio::task::JoinSet::new();

    loop {
        let line = match read_bounded_line(&mut reader, max_line_bytes).await {
            Ok(BoundedLine::Line(l)) => l,
            Ok(BoundedLine::TooLong) => {
                metrics.requests_total.fetch_add(1, Ordering::Relaxed);
                metrics.errors_total.fetch_add(1, Ordering::Relaxed);
                warn!(max_line_bytes, "JSON-RPC request line exceeded size limit");
                write_json(
                    &mut *stdout.lock().await,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": Value::Null,
                        "error": McpError::invalid_request(format!(
                            "Request line exceeds maximum allowed size of {max_line_bytes} bytes"
                        )).to_json()
                    }),
                )
                .await;
                continue;
            }
            Ok(BoundedLine::Eof) => break,
            Err(e) => {
                error!(error = %e, "stdin read error");
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }

        metrics.requests_total.fetch_add(1, Ordering::Relaxed);

        let req: RpcRequest = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                metrics.errors_total.fetch_add(1, Ordering::Relaxed);
                warn!(error = %e, input_len = line.len(), "Failed to parse JSON-RPC");
                write_json(
                    &mut *stdout.lock().await,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": Value::Null,
                        "error": McpError::parse_error(e.to_string()).to_json()
                    }),
                )
                .await;
                continue;
            }
        };

        // MOD-07: absent `id` ⇒ notification (JSON-RPC 2.0 §4.1). Answering
        // one is forbidden and used to surface as a spurious -32700 that
        // broke strict MCP clients' handshake. For `notifications/cancelled`,
        // record the cancellation in CancellationRegistry (MCP-05 / PRD-03).
        let Some(req_id) = &req.id else {
            if req.method == "notifications/cancelled" {
                if let Some(params) = req.params.as_ref() {
                    let req_id_str = params.get("requestId").map(|v| match v {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        _ => v.to_string(),
                    });
                    let reason = params.get("reason").and_then(|v| v.as_str());
                    if let Some(id_str) = req_id_str {
                        debug!(request_id = %id_str, ?reason, "Request cancelled via notifications/cancelled");
                        cancellations.cancel(&id_str);
                    }
                }
            } else {
                debug!(
                    method = %req.method,
                    "JSON-RPC notification received (no response emitted)"
                );
            }
            continue;
        };
        let req_id = req_id.clone();

        if req.jsonrpc != "2.0" {
            metrics.errors_total.fetch_add(1, Ordering::Relaxed);
            warn!(jsonrpc = %req.jsonrpc, "Invalid JSON-RPC version, expected 2.0");
            write_json(
                &mut *stdout.lock().await,
                &json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "error": McpError::invalid_request(format!(
                        "Invalid JSON-RPC version: {}, expected 2.0", req.jsonrpc
                    )).to_json()
                }),
            )
            .await;
            continue;
        }

        // MOD-08: dispatch in the background so a slow `tools/call`/
        // `resources/read` never blocks reading the next line. Responses are
        // matched by JSON-RPC id, so out-of-order completion is fine.
        let (storage, config, semaphore, metrics, cancellations_clone) = (
            storage.clone(),
            config.clone(),
            semaphore.clone(),
            metrics.clone(),
            cancellations.clone(),
        );
        let stdout = stdout.clone();
        inflight.spawn(async move {
            let res = dispatch_request(
                &req,
                &storage,
                &config,
                &semaphore,
                &metrics,
                &cancellations_clone,
            )
            .await;
            let (result, error) = match res {
                Ok(val) => (Some(val), None),
                Err(err) => (None, Some(err)),
            };
            let response = RpcResponse {
                jsonrpc: "2.0".to_string(),
                id: req_id,
                result,
                error,
            };
            match serde_json::to_string(&response) {
                Ok(out) => {
                    let mut guard = stdout.lock().await;
                    if let Err(e) = guard.write_all(out.as_bytes()).await {
                        error!(error = %e, "Failed to write response to stdout");
                    } else if let Err(e) = guard.write_all(b"\n").await {
                        error!(error = %e, "Failed to write newline to stdout");
                    } else if let Err(e) = guard.flush().await {
                        error!(error = %e, "Failed to flush stdout");
                    }
                }
                Err(e) => {
                    error!(error = %e, "Failed to serialize JSON-RPC response body");
                }
            }
        });

        // MOD-09: once shutdown is signaled, stop reading new requests but keep
        // draining the in-flight responses (below) before returning — the
        // request currently being processed is never dropped.
        if !running.load(Ordering::SeqCst) {
            info!("Shutdown flag set, draining in-flight responses");
            break;
        }
    }

    // MOD-09: wait for every in-flight response to be written before exiting.
    // FIND-446 / A13: a task that panicked outside the inline guard must not
    // vanish silently — surface the JoinError and count it as an error.
    while let Some(joined) = inflight.join_next().await {
        if let Err(e) = joined {
            metrics.errors_total.fetch_add(1, Ordering::Relaxed);
            error!(error = %e, "in-flight MCP request task failed; no response was written");
        }
    }
}

/// Write a JSON value to `stdout`, logging I/O errors instead of swallowing them.
pub(crate) async fn write_json<W: tokio::io::AsyncWrite + Unpin>(stdout: &mut W, value: &Value) {
    match serde_json::to_string(value) {
        Ok(out) => {
            if let Err(e) = stdout.write_all(out.as_bytes()).await {
                error!(error = %e, "write_json: failed to write to stdout");
            } else if let Err(e) = stdout.write_all(b"\n").await {
                error!(error = %e, "write_json: failed to write newline to stdout");
            } else if let Err(e) = stdout.flush().await {
                error!(error = %e, "write_json: failed to flush stdout");
            }
        }
        Err(e) => {
            error!(error = %e, "write_json: serialization failed");
        }
    }
}

// ── Panic containment seam (FIND-446 / A13) ───────────────────────────────

/// One-shot panic injector for the A13 regression test, scoped to the thread
/// that armed it: this crate's lib tests share one process, so an unscoped
/// injector could be consumed by a parallel test's `tools/list`.
#[cfg(test)]
static PANIC_ONCE: std::sync::Mutex<Option<(std::thread::ThreadId, &'static str)>> =
    std::sync::Mutex::new(None);

/// Arm one injected panic for the next dispatch of `method` on this thread.
#[cfg(test)]
fn arm_test_panic(method: &'static str) {
    let mut armed = PANIC_ONCE.lock().unwrap_or_else(|p| p.into_inner());
    *armed = Some((std::thread::current().id(), method));
}

/// Consume an armed injection when it matches `method` on this thread.
#[cfg(test)]
fn test_panic_point(method: &str) {
    let hit = {
        let mut armed = PANIC_ONCE.lock().unwrap_or_else(|p| p.into_inner());
        match *armed {
            Some((thread, armed_method))
                if thread == std::thread::current().id() && armed_method == method =>
            {
                *armed = None;
                true
            }
            _ => false,
        }
    };
    if hit {
        panic!("injected test panic in {method}");
    }
}

/// No-op in production builds: the panic seam exists only for tests.
#[cfg(not(test))]
#[inline]
fn test_panic_point(_method: &str) {}

/// Run a synchronous handler, turning a panic into a JSON-RPC internal error
/// (-32603) instead of letting it unwind the request task (FIND-446 / A13).
///
/// Without this a panicking inline handler kills its spawned task in the
/// `JoinSet`: the drain discards the `JoinError`, no response is ever written
/// and the client waits forever for that request id. `AssertUnwindSafe` is
/// deliberate: a panic aborts the request, and the only state it can leave
/// inconsistent is per-request locals dropped with the response; the shared
/// state touched here (semaphore permits, metrics atomics, the cancellation
/// registry) is guarded and panic-safe via `Drop`/atomics.
fn catch_panic<T>(f: impl FnOnce() -> Result<T, Value>) -> Result<T, Value> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(out) => out,
        Err(payload) => {
            let msg = panic_message(&*payload);
            error!(panic = %msg, "MCP handler panicked; answering JSON-RPC internal error");
            Err(McpError::internal_error(format!("Handler panicked: {msg}")).to_json())
        }
    }
}

/// Best-effort text of a panic payload (`&str` or `String`, the two shapes
/// `panic!` produces).
fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic payload".to_string()
    }
}

/// Route a parsed JSON-RPC request, enforcing concurrency limits, timeouts and
/// instrumentation.
pub(crate) async fn dispatch_request(
    req: &RpcRequest,
    storage: &Arc<StorageEngine>,
    config: &McpConfig,
    semaphore: &Arc<tokio::sync::Semaphore>,
    metrics: &Arc<McpMetrics>,
    cancellations: &CancellationRegistry,
) -> Result<Value, Value> {
    let _active = ActiveRequestGuard::new(&metrics.active_requests);
    let start = Instant::now();

    let result = match req.method.as_str() {
        "initialize" => catch_panic(|| handle_initialize(req.params.as_ref(), config)),
        "tools/list" => catch_panic(|| {
            test_panic_point(&req.method);
            handle_tools_list(config)
        }),
        "tools/call" => {
            if let Some(ref id) = req.id {
                let id_str = match id {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    _ => id.to_string(),
                };
                if cancellations.is_cancelled(&id_str) {
                    debug!(request_id = %id_str, "Skipping cancelled tools/call");
                    return Err(McpError::internal_error("Request cancelled").to_json());
                }
            }
            let sem = semaphore.clone();
            let storage_ctx = storage.clone();
            let params_ctx = req.params.clone();
            let cfg = config.clone();

            let _permit = sem
                .acquire_owned()
                .await
                .map_err(|_| McpError::internal_error("Semaphore closed").to_json())?;

            // MOD-11 (H5): the timeout drops the CLIENT response, but tokio
            // cannot cancel a `spawn_blocking` task mid-flight — the engine
            // work keeps running on the blocking pool and holds its semaphore
            // permit until it finishes. Cooperative cancellation would require
            // threading a CancellationToken through every handler (invasive,
            // regression risk), so this is a documented limitation: N hung
            // operations can saturate the pool. Acceptable for the local
            // stdio single-user server (see SKILL.md § Security).
            let method_name = req.method.clone();
            let timeout_ms = config.request_timeout.as_millis();
            tokio::time::timeout(
                config.request_timeout,
                tokio::task::spawn_blocking(move || {
                    let _p = _permit;
                    let executor = Executor::new(&storage_ctx);
                    handle_tools_call(&params_ctx, &executor, &storage_ctx, &cfg)
                }),
            )
            .await
            .map_err(|_| {
                warn!(
                    method = %method_name,
                    timeout_ms,
                    "MOD-11 H5: MCP request timed out; in-flight spawn_blocking work cannot be cancelled and retains its permit until completion"
                );
                McpError::internal_error("Request timed out").to_json()
            })?
            .map_err(|e| McpError::internal_error(format!("Task panicked: {}", e)).to_json())?
        }
        "resources/list" => catch_panic(handle_resources_list),
        "resources/read" => {
            let sem = semaphore.clone();
            let storage_ctx = storage.clone();
            let params_ctx = req.params.clone();
            let config_ctx = config.clone();

            let _permit = sem
                .acquire_owned()
                .await
                .map_err(|_| McpError::internal_error("Semaphore closed").to_json())?;

            // Same documented timeout limitation as tools/call above (MOD-11 H5).
            let method_name = req.method.clone();
            let timeout_ms = config.request_timeout.as_millis();
            tokio::time::timeout(
                config.request_timeout,
                tokio::task::spawn_blocking(move || {
                    let _p = _permit;
                    handle_resources_read(&params_ctx, &storage_ctx, &config_ctx)
                }),
            )
            .await
            .map_err(|_| {
                warn!(
                    method = %method_name,
                    timeout_ms,
                    "MOD-11 H5: MCP resource read timed out; in-flight spawn_blocking work cannot be cancelled and retains its permit until completion"
                );
                McpError::internal_error("Request timed out").to_json()
            })?
            .map_err(|e| McpError::internal_error(format!("Task panicked: {}", e)).to_json())?
        }
        "prompts/list" => catch_panic(handle_prompts_list),
        "prompts/get" => catch_panic(|| handle_prompts_get(req.params.as_ref())),
        "notifications/cancelled" => {
            if let Some(params) = req.params.as_ref() {
                let req_id_str = params.get("requestId").map(|v| match v {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    _ => v.to_string(),
                });
                let reason = params.get("reason").and_then(|v| v.as_str());
                if let Some(id_str) = req_id_str {
                    debug!(request_id = %id_str, ?reason, "Request cancelled via notifications/cancelled request");
                    cancellations.cancel(&id_str);
                }
            }
            Ok(json!({}))
        }
        _ => {
            metrics.errors_total.fetch_add(1, Ordering::Relaxed);
            McpError::method_not_found(format!("Method not found: {}", req.method)).into_err()
        }
    };

    let elapsed = start.elapsed();

    // `active_requests` is decremented exclusively by `ActiveRequestGuard`'s
    // Drop (see above), which runs on *every* exit path including `?`
    // early-returns and panic unwinding. No manual fetch_sub here — pairing
    // one with the guard would double-decrement the happy path and drift the
    // gauge negative by one per request.
    match &result {
        Ok(_) => debug!(elapsed_ms = elapsed.as_millis(), method = %req.method, "OK"),
        Err(_) => {
            metrics.errors_total.fetch_add(1, Ordering::Relaxed);
            warn!(elapsed_ms = elapsed.as_millis(), method = %req.method, "Error");
        }
    }

    result
}

// ── MCP-35 proxy dispatch (second instance) ────────────────────────────────

/// Dispatch via HTTP proxy (second N instance without lock).
/// The writer behind `proxy` is re-elected on transport failure (MCP-48), so a
/// dead writer no longer costs the session its tools. Local methods
/// (initialize, tools/list) are answered without HTTP for latency.
pub(crate) async fn dispatch_request_proxy(
    req: &RpcRequest,
    proxy: &crate::proxy::WriterProxy,
    config: &McpConfig,
    semaphore: &Arc<tokio::sync::Semaphore>,
    metrics: &Arc<McpMetrics>,
    cancellations: &CancellationRegistry,
) -> Result<Value, Value> {
    let _active = ActiveRequestGuard::new(&metrics.active_requests);
    let start = Instant::now();
    let result: Result<Value, Value> = match req.method.as_str() {
        "initialize" => catch_panic(|| handle_initialize(req.params.as_ref(), config)),
        "tools/list" => catch_panic(|| handle_tools_list(config)),
        "tools/call" => {
            if let Some(ref id) = req.id {
                let id_str = match id {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    _ => id.to_string(),
                };
                if cancellations.is_cancelled(&id_str) {
                    debug!(request_id = %id_str, "Skipping cancelled tools/call (proxy)");
                    return Err(McpError::internal_error("Request cancelled").to_json());
                }
            }
            let _permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| McpError::internal_error("Semaphore closed").to_json())?;
            // Proxy path never takes fs2 lock — reqwest only, 60s timeout on writer side
            proxy.call("tools/call", &req.params).await
        }
        "resources/list" => catch_panic(handle_resources_list),
        "resources/read" => {
            let _permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| McpError::internal_error("Semaphore closed").to_json())?;
            proxy.call("resources/read", &req.params).await
        }
        "prompts/list" => catch_panic(handle_prompts_list),
        "prompts/get" => catch_panic(|| handle_prompts_get(req.params.as_ref())),
        "notifications/cancelled" => {
            if let Some(params) = req.params.as_ref() {
                let req_id_str = params.get("requestId").map(|v| match v {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    _ => v.to_string(),
                });
                let reason = params.get("reason").and_then(|v| v.as_str());
                if let Some(id_str) = req_id_str {
                    debug!(request_id = %id_str, ?reason, "Request cancelled via notifications/cancelled (proxy)");
                    cancellations.cancel(&id_str);
                }
            }
            Ok(json!({}))
        }
        _ => {
            metrics.errors_total.fetch_add(1, Ordering::Relaxed);
            McpError::method_not_found(format!("Method not found: {}", req.method)).into_err()
        }
    };
    // Same metrics logging as dispatch_request
    match &result {
        Ok(_) => {
            debug!(elapsed_ms = start.elapsed().as_millis(), method = %req.method, "OK (proxy)")
        }
        Err(_) => {
            metrics.errors_total.fetch_add(1, Ordering::Relaxed);
            warn!(elapsed_ms = start.elapsed().as_millis(), method = %req.method, "Error (proxy)");
        }
    }
    result
}

/// Proxy variant of `serve_lines` — uses `dispatch_request_proxy` (HTTP) instead of local storage.
async fn serve_lines_proxy<R, W>(
    proxy: &Arc<crate::proxy::WriterProxy>,
    config: &McpConfig,
    semaphore: &Arc<tokio::sync::Semaphore>,
    metrics: &Arc<McpMetrics>,
    cancellations: &Arc<CancellationRegistry>,
    running: &AtomicBool,
    reader: R,
    writer: W,
) where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let mut reader = BufReader::new(reader);
    let stdout = Arc::new(tokio::sync::Mutex::new(writer));
    let mut inflight = tokio::task::JoinSet::new();
    loop {
        let line = match read_bounded_line(&mut reader, MAX_JSONRPC_LINE_BYTES).await {
            Ok(BoundedLine::Line(l)) => l,
            Ok(BoundedLine::TooLong) => {
                metrics.requests_total.fetch_add(1, Ordering::Relaxed);
                metrics.errors_total.fetch_add(1, Ordering::Relaxed);
                warn!(
                    max_line_bytes = MAX_JSONRPC_LINE_BYTES,
                    "JSON-RPC request line exceeded size limit (proxy)"
                );
                write_json(
                    &mut *stdout.lock().await,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": Value::Null,
                        "error": McpError::invalid_request(format!(
                            "Request line exceeds maximum allowed size of {MAX_JSONRPC_LINE_BYTES} bytes"
                        )).to_json()
                    }),
                )
                .await;
                continue;
            }
            Ok(BoundedLine::Eof) => break,
            Err(e) => {
                error!(error = %e, "stdin read error (proxy)");
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        metrics.requests_total.fetch_add(1, Ordering::Relaxed);
        let req: RpcRequest = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                metrics.errors_total.fetch_add(1, Ordering::Relaxed);
                warn!(error = %e, input_len = line.len(), "Failed to parse JSON-RPC (proxy)");
                write_json(&mut *stdout.lock().await, &json!({"jsonrpc":"2.0","id": Value::Null,"error": McpError::parse_error(e.to_string()).to_json()})).await;
                continue;
            }
        };
        let Some(req_id) = &req.id else {
            if req.method == "notifications/cancelled" {
                if let Some(params) = req.params.as_ref() {
                    let req_id_str = params.get("requestId").map(|v| match v {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        _ => v.to_string(),
                    });
                    let reason = params.get("reason").and_then(|v| v.as_str());
                    if let Some(id_str) = req_id_str {
                        debug!(request_id = %id_str, ?reason, "Request cancelled via notifications/cancelled (proxy)");
                        cancellations.cancel(&id_str);
                    }
                }
            } else {
                debug!(method = %req.method, "notification (proxy)");
            }
            continue;
        };
        let req_id = req_id.clone();
        if req.jsonrpc != "2.0" {
            metrics.errors_total.fetch_add(1, Ordering::Relaxed);
            warn!(jsonrpc = %req.jsonrpc, "Invalid JSON-RPC version (proxy)");
            write_json(&mut *stdout.lock().await, &json!({"jsonrpc":"2.0","id": req_id,"error": McpError::invalid_request(format!("Invalid JSON-RPC version: {}", req.jsonrpc)).to_json()})).await;
            continue;
        }
        let (proxy, config, semaphore, metrics, cancellations_clone) = (
            proxy.clone(),
            config.clone(),
            semaphore.clone(),
            metrics.clone(),
            cancellations.clone(),
        );
        let stdout = stdout.clone();
        inflight.spawn(async move {
            let res = dispatch_request_proxy(
                &req,
                &proxy,
                &config,
                &semaphore,
                &metrics,
                &cancellations_clone,
            )
            .await;
            let (result, error) = match res {
                Ok(val) => (Some(val), None),
                Err(err) => (None, Some(err)),
            };
            let response = RpcResponse {
                jsonrpc: "2.0".to_string(),
                id: req_id,
                result,
                error,
            };
            if let Ok(out) = serde_json::to_string(&response) {
                let mut guard = stdout.lock().await;
                let _ = guard.write_all(out.as_bytes()).await;
                let _ = guard.write_all(b"\n").await;
                let _ = guard.flush().await;
            }
        });
        if !running.load(Ordering::SeqCst) {
            info!("Shutdown flag set (proxy)");
            break;
        }
    }
    // FIND-446 / A13: same JoinError surfacing as the local loop.
    while let Some(joined) = inflight.join_next().await {
        if let Err(e) = joined {
            metrics.errors_total.fetch_add(1, Ordering::Relaxed);
            error!(error = %e, "in-flight MCP proxy request task failed; no response was written");
        }
    }
}

/// Run proxy stdio server (DatabaseBusy fallback) with MCP-48 re-election:
/// when the writer dies, the next call re-elects (reconnect or promote)
/// instead of leaving the session without tools until a restart.
pub async fn run_proxy_stdio_server(proxy: Arc<crate::proxy::WriterProxy>, config: McpConfig) {
    let semaphore = Arc::new(tokio::sync::Semaphore::new(config.max_concurrency));
    let metrics = Arc::new(McpMetrics::default());
    let cancellations = Arc::new(CancellationRegistry::new());
    let running = Arc::new(AtomicBool::new(true));
    let sig_running = running.clone();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            sig_running.store(false, Ordering::SeqCst);
        }
    });
    // MCP-48: role + re-election counters are part of the observable state —
    // the whole bug was that a dead writer left no trace beyond failing calls.
    let obs = proxy.clone();
    let obs_metrics = metrics.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        loop {
            interval.tick().await;
            // Bound values before the macro: `tracing::Value` is not `Send`,
            // and awaiting inside the macro would make the task non-Send.
            let role = obs.role().await;
            let writer = obs.base_url().await;
            info!(
                role,
                writer = ?writer,
                reconnects = obs.reconnects(),
                resolve_failures = obs.resolve_failures(),
                active = obs_metrics.active_requests.load(Ordering::Relaxed),
                total = obs_metrics.requests_total.load(Ordering::Relaxed),
                errors = obs_metrics.errors_total.load(Ordering::Relaxed),
                "MCP proxy metrics",
            );
        }
    });
    info!(
        writer = ?proxy.base_url().await,
        scheduler_running = false,
        reason = "proxy mode: the writer owns the capture queue",
        "MCP proxy stdio server started"
    );
    serve_lines_proxy(
        &proxy,
        &config,
        &semaphore,
        &metrics,
        &cancellations,
        &running,
        tokio::io::stdin(),
        tokio::io::stdout(),
    )
    .await;
    info!(
        reconnects = proxy.reconnects(),
        resolve_failures = proxy.resolve_failures(),
        "MCP proxy server shut down"
    );
    // If we promoted ourselves, this process owns the storage now.
    proxy.flush_if_promoted().await;
}

/// MCP-35 Step3: try to open writer, fallback to proxy on DatabaseBusy, stale cleanup + retry once.
/// Called by the binary's MCP entry point (main.rs) instead of raw `StorageEngine::open`.
pub async fn run_stdio_server_auto(
    storage_path: &str,
    vanta_config: Option<vantadb::config::Config>,
) -> Result<(), vantadb::Error> {
    let cfg = vanta_config.unwrap_or_default();
    // Clone cfg with correct storage_path (priority to explicit param)
    let mut cfg_with_path = cfg.clone();
    if !storage_path.is_empty() {
        cfg_with_path.storage_path = storage_path.to_string();
    }
    let path = cfg_with_path.storage_path.clone();
    // MCP-43: a read-only writer never feeds memory (no capture, no queue).
    let read_only = cfg_with_path.read_only;
    match vantadb::storage::StorageEngine::open_with_config(&path, Some(cfg_with_path.clone())) {
        Ok(storage) => {
            let storage = Arc::new(storage);
            // MCP-43: this process owns the DB, so it owns the thread capture
            // queue (ADR-0054) — drain it instead of letting captured turns
            // pile up unconsolidated (MCP-44 enqueues, nobody consumed).
            if !read_only {
                crate::memory_scheduler::start(&storage);
            }
            run_stdio_server(storage.clone()).await;
            // The scheduler was stopped inside `run_stdio_server`, before its
            // discovery guard dropped — so nothing can run a pass over the
            // engine we are about to flush.
            tracing::info!("MCP server exited, flushing storage (auto)...");
            if let Err(e) = storage.flush() {
                tracing::error!("Flush failed: {}", e);
            } else {
                tracing::info!("Storage flushed");
            }
            Ok(())
        }
        Err(vantadb::Error::DatabaseBusy(msg)) => {
            tracing::warn!(msg = %msg, "DatabaseBusy — trying proxy fallback");
            // MCP-43: proxy mode starts NO scheduler — the queue belongs to the
            // remote writer and this process cannot drain it. Say it, don't
            // leave it silent (`capabilities` is forwarded, so the client reads
            // the writer's own, truthful, `scheduler_running`).
            tracing::info!(
                scheduler_running = false,
                backfill = "skipped (proxy)",
                reason = "proxy mode: the writer owns the capture queue",
                "MCP scheduler not started"
            );
            let api_key = cfg_with_path
                .api_key
                .clone()
                .or_else(|| std::env::var("VANTADB_API_KEY").ok());
            // Try proxy (500ms health + PID alive). MCP-48: the handle carries
            // the promote config so a later writer death can re-elect this
            // process into the writer role instead of failing forever.
            if let Some(proxy) = crate::proxy::WriterProxy::connect(
                &path,
                api_key.clone(),
                Some(cfg_with_path.clone()),
            )
            .await
            {
                // Proxy mode — no lock, HTTP only
                let mcp_cfg = McpConfig {
                    max_concurrency: cfg_with_path.max_blocking_threads,
                    ..Default::default()
                };
                run_proxy_stdio_server(std::sync::Arc::new(proxy), mcp_cfg).await;
                Ok(())
            } else {
                // Stale: cleanup + retry once (Step3)
                crate::proxy::cleanup_stale(&path);
                match vantadb::storage::StorageEngine::open_with_config(&path, Some(cfg_with_path))
                {
                    Ok(storage) => {
                        let storage = Arc::new(storage);
                        // MCP-43: stale-retry writer path — same ownership rule.
                        if !read_only {
                            crate::memory_scheduler::start(&storage);
                        }
                        run_stdio_server(storage.clone()).await;
                        // Stopped inside `run_stdio_server` (same ordering as
                        // the primary writer path).
                        tracing::info!("MCP server exited after stale retry, flushing...");
                        if let Err(e) = storage.flush() {
                            tracing::error!("Flush failed: {}", e);
                        } else {
                            tracing::info!("Storage flushed");
                        }
                        Ok(())
                    }
                    Err(e @ vantadb::Error::DatabaseBusy(_)) => {
                        // Final error with hint pid/port if file still exists
                        let hint = std::fs::read_to_string(discovery_path(&path))
                            .ok()
                            .and_then(|c| serde_json::from_str::<ServerInfo>(&c).ok())
                            .map(|info| {
                                format!(
                                    " another writer still active pid={} port={}",
                                    info.pid, info.http_port
                                )
                            })
                            .unwrap_or_default();
                        Err(vantadb::Error::DatabaseBusy(format!("{};{}", e, hint)))
                    }
                    Err(e) => Err(e),
                }
            }
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MCP-48 N1: a guard from a superseded listener of the same process must
    /// not delete the discovery file its successor just wrote (same pid,
    /// different port). Without the port in the identity, restarting the
    /// writer HTTP in-process left the promoted writer unadvertised forever.
    #[test]
    fn writer_guard_drop_respects_port() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_str().unwrap();
        let disc = discovery_path(path);

        let old_guard = write_discovery_file(path, 1234).expect("write discovery");
        assert_eq!(
            serde_json::from_str::<ServerInfo>(&std::fs::read_to_string(&disc).unwrap())
                .unwrap()
                .http_port,
            1234
        );
        // Successor listener rewrites the file on a new port.
        let newer = ServerInfo {
            pid: std::process::id(),
            http_port: 4321,
            started_at: 1,
            version: "test".into(),
        };
        std::fs::write(&disc, serde_json::to_string(&newer).unwrap()).unwrap();

        drop(old_guard);
        assert!(
            disc.exists(),
            "a superseded guard must not delete the live winner's file"
        );

        // A guard that does match still cleans up.
        let current = write_discovery_file(path, 4321).expect("write discovery");
        drop(current);
        assert!(!disc.exists(), "matching guard must clean up");
    }

    /// Drive [`serve_lines`] with in-memory duplex pipes: write `input`,
    /// signal EOF, and return everything the server wrote back.
    async fn serve_lines_capture(input: &str) -> String {
        serve_lines_capture_with(input, AtomicBool::new(true)).await
    }

    /// Like [`serve_lines_capture`] but with an explicit `running` flag, so
    /// tests can exercise the shutdown path (MOD-09).
    async fn serve_lines_capture_with(input: &str, running: AtomicBool) -> String {
        let cancellations = Arc::new(CancellationRegistry::new());
        serve_lines_capture_with_cancellations(input, running, cancellations).await
    }

    /// Drive [`serve_lines`] with a specific [`CancellationRegistry`].
    async fn serve_lines_capture_with_cancellations(
        input: &str,
        running: AtomicBool,
        cancellations: Arc<CancellationRegistry>,
    ) -> String {
        let dir = tempfile::tempdir().expect("tempdir");
        let storage = Arc::new(
            StorageEngine::open(dir.path().to_str().expect("utf8 temp path"))
                .expect("open storage"),
        );
        let config = McpConfig::from_storage(&storage);
        let semaphore = Arc::new(tokio::sync::Semaphore::new(config.max_concurrency));
        let metrics = Arc::new(McpMetrics::default());

        let (mut client_write, server_in) = tokio::io::duplex(1024 * 1024);
        let (server_out, mut client_read) = tokio::io::duplex(1024 * 1024);

        // Queue the whole input into the duplex buffer and signal EOF BEFORE
        // driving the server inline. No `tokio::spawn` here: the loop under
        // test is driven directly so its spawned background tasks run on the
        // same runtime and are drained before `serve_lines` returns.
        client_write
            .write_all(input.as_bytes())
            .await
            .expect("write input");
        client_write.shutdown().await.expect("shutdown input");
        drop(client_write); // EOF → the server loop breaks

        serve_lines(
            &storage,
            &config,
            &semaphore,
            &metrics,
            &cancellations,
            &running,
            server_in,
            server_out,
        )
        .await;

        use tokio::io::AsyncReadExt;
        let mut out = Vec::new();
        client_read
            .read_to_end(&mut out)
            .await
            .expect("read server output");
        String::from_utf8(out).expect("utf8 server output")
    }

    /// FIND-446 / A13: a panicking inline handler must answer a JSON-RPC
    /// internal error (-32603) instead of dropping the request task. Before
    /// the guard, the panic unwound the spawned task, the drain discarded the
    /// `JoinError` and the client waited forever for a response that never came.
    #[tokio::test]
    async fn panicking_tools_list_answers_internal_error() {
        arm_test_panic("tools/list");
        let out =
            serve_lines_capture("{\"jsonrpc\":\"2.0\",\"id\":11,\"method\":\"tools/list\"}\n")
                .await;
        let v: serde_json::Value = serde_json::from_str(out.trim())
            .unwrap_or_else(|e| panic!("panic must yield a JSON-RPC response, got {out:?}: {e}"));
        assert_eq!(v["id"], 11, "got: {out}");
        assert_eq!(v["error"]["code"], -32603, "got: {out}");
        assert_eq!(
            v["error"]["data"]["code"], "VANTADB_INTERNAL_ERROR",
            "got: {out}"
        );
        assert!(v["result"].is_null(), "got: {out}");
    }

    /// MOD-07 regression: a JSON-RPC notification carries no `id` and the
    /// server MUST NOT answer it (JSON-RPC 2.0 §4.1). These used to fail
    /// deserialization and come back as a spurious -32700 parse error,
    /// breaking strict MCP clients' handshake (`notifications/initialized`
    /// is mandatory per the MCP lifecycle spec).
    #[tokio::test]
    async fn notification_without_id_is_not_answered() {
        for method in [
            "notifications/initialized",
            "notifications/cancelled",
            "notifications/some_unknown_notification",
        ] {
            let line = format!("{{\"jsonrpc\":\"2.0\",\"method\":\"{method}\"}}\n");
            let out = serve_lines_capture(&line).await;
            assert!(
                out.is_empty(),
                "{method} must not produce any response, got: {out}"
            );
        }
    }

    /// Control: requests WITH an id are still answered normally.
    #[tokio::test]
    async fn request_with_id_still_answered() {
        let out =
            serve_lines_capture("{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/list\"}\n").await;
        let v: serde_json::Value =
            serde_json::from_str(out.trim()).expect("response should be JSON");
        assert_eq!(v["id"], 7);
        assert!(v["result"]["tools"].is_array(), "got: {out}");
        assert!(v["error"].is_null(), "got: {out}");
    }

    /// Control: malformed JSON still yields a -32700 parse error with null id.
    #[tokio::test]
    async fn malformed_json_still_parse_error() {
        let out = serve_lines_capture("{not json}\n").await;
        assert!(out.contains("-32700"), "expected -32700, got: {out}");
    }

    /// JSON-RPC allows `"id": null`; explicit null is still a request and
    /// must be answered (only an ABSENT id makes it a notification).
    #[tokio::test]
    async fn explicit_null_id_is_a_request_not_a_notification() {
        let out =
            serve_lines_capture("{\"jsonrpc\":\"2.0\",\"id\":null,\"method\":\"tools/list\"}\n")
                .await;
        let v: serde_json::Value =
            serde_json::from_str(out.trim()).expect("response should be JSON");
        assert!(v["id"].is_null(), "got: {out}");
        assert!(v["result"]["tools"].is_array(), "got: {out}");
    }

    /// MOD-09 regression: when shutdown is signaled while a request is in
    /// flight, the in-flight response must still be written before the loop
    /// returns. The old loop `break`-ed right after building the response,
    /// discarding it.
    #[tokio::test]
    async fn in_flight_response_written_on_shutdown() {
        let out = serve_lines_capture_with(
            "{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/list\"}\n",
            AtomicBool::new(false),
        )
        .await;
        let v: serde_json::Value =
            serde_json::from_str(out.trim()).expect("response should be JSON");
        assert_eq!(
            v["id"], 9,
            "in-flight response must be written on shutdown, got: {out}"
        );
        assert!(v["result"]["tools"].is_array(), "got: {out}");
    }

    /// MCP-36: protocol negotiation — 2025-06-18 is the latest stable.
    #[tokio::test]
    async fn initialize_negotiates_2025_06_18() {
        let out = serve_lines_capture(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{\"name\":\"test\",\"version\":\"1.0\"}}}\n",
        )
        .await;
        let v: serde_json::Value =
            serde_json::from_str(out.trim()).expect("response should be JSON");
        assert_eq!(v["result"]["protocolVersion"], "2025-06-18", "got: {out}");
    }

    #[tokio::test]
    async fn initialize_echoes_2024_11_05_for_old_clients() {
        let out = serve_lines_capture(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{},\"clientInfo\":{\"name\":\"test\",\"version\":\"1.0\"}}}\n",
        )
        .await;
        let v: serde_json::Value =
            serde_json::from_str(out.trim()).expect("response should be JSON");
        assert_eq!(v["result"]["protocolVersion"], "2024-11-05", "got: {out}");
    }

    /// MOD-08 regression: pipelined requests must all be answered even though
    /// the loop now dispatches them to background tasks — none may be dropped.
    #[tokio::test]
    async fn pipelined_requests_all_answered() {
        let input = [
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"resources/list\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"prompts/list\"}\n",
        ]
        .concat();
        let out = serve_lines_capture(&input).await;
        let mut ids: Vec<i64> = out
            .lines()
            .map(|l| {
                serde_json::from_str::<serde_json::Value>(l)
                    .expect("line should be JSON")
                    .get("id")
                    .and_then(serde_json::Value::as_i64)
                    .expect("id should be a number")
            })
            .collect();
        ids.sort_unstable();
        assert_eq!(
            ids,
            vec![1, 2, 3],
            "all pipelined requests must be answered: {out}"
        );
    }

    /// MCP-05 / PRD-03: notifications/cancelled must be recorded in CancellationRegistry
    /// and produce no response when sent as a notification (no id).
    #[tokio::test]
    async fn notifications_cancelled_records_in_cancellation_registry() {
        let registry = Arc::new(CancellationRegistry::new());
        let input = "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/cancelled\",\"params\":{\"requestId\":\"task-42\",\"reason\":\"user abort\"}}\n";
        let out =
            serve_lines_capture_with_cancellations(input, AtomicBool::new(true), registry.clone())
                .await;
        assert!(
            out.is_empty(),
            "notification must not produce a response, got: {out}"
        );
        assert!(
            registry.is_cancelled("task-42"),
            "task-42 must be marked as cancelled in registry"
        );
    }

    /// MCP-05 / PRD-03: notifications/cancelled must NOT produce Method Not Found (-32601)
    /// even if sent as a request with an explicit id.
    #[tokio::test]
    async fn notifications_cancelled_as_request_does_not_fail_with_method_not_found() {
        let registry = Arc::new(CancellationRegistry::new());
        let input = "{\"jsonrpc\":\"2.0\",\"id\":99,\"method\":\"notifications/cancelled\",\"params\":{\"requestId\":\"task-99\"}}\n";
        let out =
            serve_lines_capture_with_cancellations(input, AtomicBool::new(true), registry.clone())
                .await;
        let v: serde_json::Value = serde_json::from_str(out.trim()).expect("valid JSON response");
        assert_eq!(v["id"], 99);
        assert!(
            v["error"].is_null(),
            "must not return method not found or other error: {out}"
        );
        assert!(registry.is_cancelled("task-99"));
    }

    /// Drive [`serve_lines_with_limit`] with a small frame cap for OOM-guard tests.
    async fn serve_lines_capture_limited(input: &str, max_line_bytes: usize) -> String {
        let dir = tempfile::tempdir().expect("tempdir");
        let storage = Arc::new(
            StorageEngine::open(dir.path().to_str().expect("utf8 temp path"))
                .expect("open storage"),
        );
        let config = McpConfig::from_storage(&storage);
        let semaphore = Arc::new(tokio::sync::Semaphore::new(config.max_concurrency));
        let metrics = Arc::new(McpMetrics::default());
        let cancellations = Arc::new(CancellationRegistry::new());
        let running = AtomicBool::new(true);

        let (mut client_write, server_in) = tokio::io::duplex(64 * 1024);
        let (server_out, mut client_read) = tokio::io::duplex(64 * 1024);

        client_write
            .write_all(input.as_bytes())
            .await
            .expect("write input");
        client_write.shutdown().await.expect("shutdown input");
        drop(client_write);

        serve_lines_with_limit(
            &storage,
            &config,
            &semaphore,
            &metrics,
            &cancellations,
            &running,
            server_in,
            server_out,
            max_line_bytes,
        )
        .await;

        use tokio::io::AsyncReadExt;
        let mut out = Vec::new();
        client_read
            .read_to_end(&mut out)
            .await
            .expect("read server output");
        String::from_utf8(out).expect("utf8 server output")
    }

    /// FIND-1164 (b): an oversized line emits -32600 invalid_request and drains
    /// cleanly so subsequent valid requests on the same stream still succeed.
    #[tokio::test]
    async fn oversized_line_returns_invalid_request_and_recovers() {
        let oversized = format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\",\"pad\":\"{}\"}}\n",
            "x".repeat(256)
        );
        let valid = "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"resources/list\"}\n";
        let out = serve_lines_capture_limited(&format!("{oversized}{valid}"), 128).await;
        let lines: Vec<Value> = out
            .lines()
            .map(|l| serde_json::from_str(l).expect("valid JSON response"))
            .collect();
        assert_eq!(lines.len(), 2, "expected error + valid reply, got: {out}");
        assert!(lines[0]["id"].is_null());
        assert_eq!(lines[0]["error"]["code"], -32600, "got: {out}");
        assert_eq!(
            lines[0]["error"]["data"]["code"], "VANTADB_INVALID_ARGUMENT",
            "got: {out}"
        );
        assert_eq!(lines[1]["id"], 2, "stream must recover after oversize");
        assert!(lines[1]["result"]["resources"].is_array());
    }

    /// FIND-1164 (b): an oversized frame without trailing newline still returns -32600.
    #[tokio::test]
    async fn oversized_line_without_newline_returns_invalid_request() {
        let oversized = "a".repeat(200);
        let out = serve_lines_capture_limited(&oversized, 128).await;
        let v: Value = serde_json::from_str(out.trim()).expect("valid JSON response");
        assert!(v["id"].is_null());
        assert_eq!(v["error"]["code"], -32600, "got: {out}");
    }

    /// FIND-1164 (b): a frame whose payload equals `max_line_bytes` is accepted.
    #[tokio::test]
    async fn line_at_exact_limit_succeeds() {
        let frame = "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"resources/list\"}";
        let out = serve_lines_capture_limited(&format!("{frame}\n"), frame.len()).await;
        let v: Value = serde_json::from_str(out.trim()).expect("valid JSON response");
        assert_eq!(v["id"], 3, "got: {out}");
        assert!(v["result"]["resources"].is_array());
    }
}
