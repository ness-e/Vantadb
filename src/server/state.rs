// ponytail: server state deserialization invariant; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! Shared types and DTOs for the HTTP server (REVIEW-10 split).
//!
//! Holds request/response shapes, the [`ServerState`] struct, the host-seam
//! traits [`ConversationTrigger`] / [`BackgroundService`], the [`ServerHooks`]
//! bootstrap injection bag, [`AuthState`] / [`AuthIdentity`] /
//! [`AuthRateLimiter`] (auth-side state) and the request-id extractor.
//! Everything that is *data* lives here; everything that *runs* (handlers,
//! middleware, telemetry, TLS, bootstrap) lives in [`super::routing`].

use crate::audit::{AuditEvent, AuditLogger};
use crate::circuit_breaker::CircuitBreaker;
use crate::config::RbacConfig;
use crate::connection_pool::ConnectionPool;
use crate::entity::{EntityRepository, EntityStore};
use crate::node::FieldValue;
use crate::rbac::{Permission, Rbac};
use crate::sdk::Embedded;
use crate::storage::StorageEngine;
use axum::http::HeaderMap;
use lru::LruCache;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

/// Timeout for interactive API routes: a stuck handler must not hold the
/// connection indefinitely (DoS protection). 30s comfortably covers normal
/// query/search/list operations while bounding a hung request.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Generous timeout for long-running bulk/maintenance routes (import, export,
/// rebuild-index) that legitimately take longer than interactive requests.
/// Still capped so a truly wedged operation can't hold a worker forever.
pub const LONG_REQUEST_TIMEOUT: Duration = Duration::from_secs(600);

/// JSON body for a query endpoint request.
#[derive(Debug, Serialize, Deserialize)]
pub struct QueryRequest {
    /// The VantaQL query string to execute.
    pub query: String,
}

/// Response envelope for the query endpoint.
#[derive(Serialize, Deserialize)]
pub struct QueryResponse {
    /// Whether the request succeeded.
    pub success: bool,
    /// Human-readable result message.
    pub data: String,
    /// Single node ID returned by write or stale-context results.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<u128>,
    /// Collection of nodes returned by read results.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nodes: Option<Vec<NodeDTO>>,
}

/// Data-transfer object for a UnifiedNode returned over HTTP.
#[derive(Serialize, Deserialize)]
pub struct NodeDTO {
    /// Unique node identifier.
    pub id: u128,
    /// Semantic cluster the node belongs to.
    pub semantic_cluster: u32,
    /// Relational key-value payload.
    pub relational: std::collections::BTreeMap<String, FieldValue>,
    /// Access / hit count tracked by the storage engine.
    pub hits: u32,
    /// Internal confidence score for staleness detection.
    pub confidence_score: f32,
}

impl From<&crate::node::UnifiedNode> for NodeDTO {
    fn from(n: &crate::node::UnifiedNode) -> Self {
        Self {
            id: n.id,
            semantic_cluster: n.semantic_cluster,
            relational: n.relational.clone(),
            hits: n.hits,
            confidence_score: n.confidence_score,
        }
    }
}

/// Best-effort post-save hook for `POST /api/v2/conversations` (MEM-55).
///
/// Fired once per successful save, right before the HTTP response is built.
/// The core cannot depend on the memory pipeline (Cargo forbids the cycle:
/// `vanta-memory → vantadb`), so hosts wire their own implementation into
/// [`ServerState`]. Errors are logged and swallowed by the route handler —
/// extraction failures must never fail the HTTP response (P4).
pub trait ConversationTrigger: Send + Sync {
    /// Called with the persisted thread id and the raw message.
    fn trigger(
        &self,
        thread_id: u128,
        role: &str,
        content: &str,
    ) -> std::result::Result<(), String>;
}

/// Host-provided code-indexing pipeline for `POST /api/v2/code/index` (R11).
///
/// The core cannot depend on `vantadb-code`/`vantadb-mcp` (Cargo forbids the
/// cycle: both depend on this crate), so the binary injects the real indexer
/// through [`ServerHooks::code_index`]. Receives the shared database handle,
/// the target namespace, the root directory and the optional `max_files` cap
/// (the implementation applies its own default and hard cap), and returns the
/// serialized index report as JSON.
pub type CodeIndexFn =
    fn(&Embedded, &str, &std::path::Path, Option<usize>) -> crate::error::Result<serde_json::Value>;

/// A started background service owned by the server for its lifetime (WIRE-14).
///
/// Hosts (e.g. `vantadb-server`) start their service — typically a loop
/// mirroring [`crate::gc::MemoryTtlSweeper`] (watch channel + join handle) —
/// and hand it over through [`ServerHooks::background_services`]. The server
/// keeps it alive for the whole run and calls [`shutdown`](Self::shutdown)
/// once the HTTP loop returns, so no service task outlives `run` and none
/// races the shutdown flush.
///
/// Dropping a service without calling `shutdown` must stop it best-effort
/// (the `MemoryTtlSweeper` convention: signal, then abort).
///
/// Object-safe by construction: `shutdown` returns a boxed future so
/// `Box<dyn BackgroundService>` works without `async_trait`.
pub trait BackgroundService: Send {
    /// Gracefully stop the service and join its task. Called once on the
    /// graceful path, after the HTTP server loop returns; on early-exit error
    /// paths the service is dropped instead (best-effort stop via `Drop`).
    fn shutdown(self: Box<Self>)
        -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>;
}

/// Host-injection seam for the server bootstrap (WIRE-14, ADR-0054 T1).
///
/// Passed to [`crate::server::bootstrap::run_with_hooks`]. The defaults keep
/// the pre-WIRE-14 behavior exactly: no conversation trigger, no background
/// services, no deferred wiring — `run(config)` is
/// `run_with_hooks(config, ServerHooks::default())`.
///
/// WIRE-16 adds [`on_storage_ready`](Self::on_storage_ready) for hosts that
/// need the server's database handle (single writer) to build their own
/// trigger/services once storage is open.
#[derive(Default)]
pub struct ServerHooks {
    /// Optional post-save hook for `POST /api/v2/conversations` (MEM-55).
    /// `None` keeps the route purely a thread store.
    pub conversation_trigger: Option<Arc<dyn ConversationTrigger>>,
    /// Background services started by the host and joined by the server after
    /// the HTTP loop returns, in registration order. The built-in TTL sweeper
    /// is joined after these when enabled.
    pub background_services: Vec<Box<dyn BackgroundService>>,
    /// Deferred host wiring (WIRE-16): called once by the bootstrap after the
    /// server opens storage (and ensures its indexes), before `ServerState` is
    /// built. Receives a clone of the server's [`Embedded`] handle so the host
    /// can attach a [`ConversationTrigger`] and background services that need
    /// the database — single writer: the server owns the process's one open
    /// (a second `StorageEngine::open_with_config` on the same path fails with
    /// `DatabaseBusy`), and a second `Embedded` handle would split the audit
    /// log and the purge/supersede locks. `None` (default) keeps the
    /// pre-WIRE-16 behavior exactly.
    pub on_storage_ready: Option<Box<dyn FnOnce(&mut ServerHooks, Embedded) + Send>>,
    /// Host-injected code-indexing pipeline for `POST /api/v2/code/index`
    /// (R11). `None` (default) keeps the route registered but answering
    /// `503` — the core crate cannot link `vantadb-code` itself (cycle).
    pub code_index: Option<CodeIndexFn>,
}

/// Shared application state injected into every route handler.
pub struct ServerState {
    /// The underlying storage engine.
    pub storage: Arc<StorageEngine>,
    /// Embedded SDK handle sharing the storage engine — source of operations
    /// for the `/api/v2` record endpoints. Shared (not per-request) so the
    /// audit logger has a single file handle with its own mutex; per-request
    /// handles would interleave appends to the audit JSONL.
    pub db: Embedded,
    /// Circuit breaker for fast-failing when the backend is failing.
    pub circuit_breaker: Arc<CircuitBreaker>,
    /// Connection pool bounding concurrent query execution.
    pub pool: Arc<ConnectionPool>,
    /// Optional primary bearer token for API authentication.
    pub api_key: Option<Arc<str>>,
    /// Alternative API key for zero-downtime rotation (SRV-04).
    pub alt_api_key: Option<Arc<str>>,
    /// HS256 secret for JWT Bearer authentication (SRV-06, ADR-039).
    /// `None` (default) disables JWT auth; the middleware then only
    /// accepts `api_key`/`alt_api_key`.
    pub jwt_secret: Option<Arc<str>>,
    /// RBAC token-to-role mapping configuration.
    pub rbac_config: RbacConfig,
    /// Reverse-proxy IPs whose `X-Forwarded-For` header is honored for client
    /// IP resolution. Empty = ignore the header (ConnectInfo is authoritative).
    pub trusted_proxies: Vec<std::net::IpAddr>,
    /// Dev-only override (`--allow-insecure`, FIND-1044): when no API key or
    /// JWT secret is configured, [`crate::server::middleware::auth_middleware`]
    /// rejects every protected request with 401 unless this is set. With it
    /// set, the server keeps serving unauthenticated (dev mode) and logs a
    /// warning once. Mirrors [`crate::config::Config::allow_insecure`].
    pub allow_insecure: bool,
    /// Optional post-save hook for `POST /api/v2/conversations` (MEM-55). `None`
    /// keeps the route purely a thread store (pre-MEM-55 behavior).
    pub conversation_trigger: Option<Arc<dyn ConversationTrigger>>,
    /// Client activity tracker driving automated self-healing maintenance.
    pub activity_tracker: Arc<crate::server::self_healing::ActivityTracker>,
}

/// Per-IP rate limiter for authentication failures.
pub struct AuthRateLimiter {
    /// Per-IP map of (failure count, first-failure instant). LRU evicts oldest.
    failures: Mutex<LruCache<String, (u32, Instant)>>,
    /// Maximum failed attempts before rate-limiting kicks in.
    max_attempts: u32,
    /// Time window in seconds.
    window_secs: u64,
}

impl AuthRateLimiter {
    /// Create a new rate limiter with the given attempt cap and window.
    pub fn new(max_attempts: u32, window_secs: u64) -> Self {
        Self {
            // INVARIANT (B2b, cat. (b)): `1000` is a const non-zero literal —
            // infallible by construction (kept inline: no `Result` to `?` into).
            failures: Mutex::new(LruCache::new(std::num::NonZero::new(1000).unwrap())),
            max_attempts,
            window_secs,
        }
    }

    /// Returns `true` if the given IP has exceeded the allowed failure rate.
    pub fn is_rate_limited(&self, ip: &str) -> bool {
        let mut failures = self.failures.lock();
        let now = Instant::now();
        if let Some((count, first)) = failures.get(ip) {
            if now.duration_since(*first).as_secs() > self.window_secs {
                failures.pop(ip);
                return false;
            }
            *count >= self.max_attempts
        } else {
            false
        }
    }

    /// Record an authentication failure for the given IP.
    pub fn record_failure(&self, ip: &str) {
        let mut failures = self.failures.lock();
        let now = Instant::now();
        let (count, first) = failures.get(ip).map(|&(c, f)| (c, f)).unwrap_or((0, now));
        if now.duration_since(first).as_secs() > self.window_secs {
            failures.put(ip.to_string(), (1, now));
        } else {
            failures.put(ip.to_string(), (count + 1, first));
        }
    }

    /// Clear the failure count for the given IP.
    pub fn reset(&self, ip: &str) {
        self.failures.lock().pop(ip);
    }
}

/// Authentication and authorization state shared via middleware extensions.
#[derive(Clone)]
pub struct AuthState {
    /// Optional primary bearer token for API key validation.
    pub api_key: Option<Arc<str>>,
    /// Alternative API key for zero-downtime rotation (SRV-04).
    /// When set, both `api_key` and `alt_api_key` are accepted.
    pub alt_api_key: Option<Arc<str>>,
    /// HS256 secret for JWT Bearer authentication (SRV-06, ADR-039).
    /// `None` disables the JWT fallback in [`crate::server::middleware::auth_middleware`].
    pub jwt_secret: Option<Arc<str>>,
    /// Dev-only override (FIND-1044): when both [`api_key`](Self::api_key) and
    /// [`jwt_secret`](Self::jwt_secret) are `None`, the middleware serves
    /// unauthenticated requests only if this is set; otherwise it fails closed
    /// with 401. Comes from [`crate::config::Config::allow_insecure`].
    pub allow_insecure: bool,
    pub(crate) token_role_map: HashMap<String, String>,
    pub(crate) rbac: Arc<Rbac>,
    pub(crate) rate_limiter: Arc<AuthRateLimiter>,
    /// Reverse-proxy IPs whose `X-Forwarded-For` header is honored for client IP
    /// resolution. Empty = the header is ignored.
    pub(crate) trusted_proxies: Vec<std::net::IpAddr>,
    /// Storage engine for L3 user-key → user entity resolution (entity_*).
    pub(crate) storage: Option<Arc<StorageEngine>>,
    /// Audit logger for auth events (`auth_l1`/`auth_l2`/`auth_l3`).
    pub(crate) audit: Option<Arc<AuditLogger>>,
}

impl AuthState {
    pub(crate) fn new(
        api_key: Option<String>,
        alt_api_key: Option<String>,
        jwt_secret: Option<String>,
        allow_insecure: bool,
        rbac_config: RbacConfig,
        rbac: Arc<Rbac>,
        trusted_proxies: &[std::net::IpAddr],
        storage: Option<Arc<StorageEngine>>,
        audit: Option<Arc<AuditLogger>>,
    ) -> Self {
        Self {
            api_key: api_key.map(|k| Arc::from(k.as_str())),
            alt_api_key: alt_api_key.map(|k| Arc::from(k.as_str())),
            jwt_secret: jwt_secret.map(|k| Arc::from(k.as_str())),
            allow_insecure,
            token_role_map: rbac_config.token_role_map,
            rbac,
            rate_limiter: Arc::new(AuthRateLimiter::new(5, 60)),
            trusted_proxies: trusted_proxies.to_vec(),
            storage,
            audit,
        }
    }
}

/// Identity resolved by the 3-layer auth middleware (MEM-05).
///
/// Inserted into request extensions for downstream handlers so they can
/// authorize against the resolved principal (e.g. with `PermissionChecker`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthIdentity {
    /// Bare valid Bearer token — transport-level identity (L1 only).
    Transport,
    /// L2: valid Bearer + a *registered* `x-vanta-service-id` — service
    /// credential (admin-level, Vanta memory engine `Bearer + n` semantics).
    ///
    /// Reserved (FIND-1044): no service registry exists today, so
    /// `resolve_identity` never yields this variant; a declared service id
    /// is rejected with 401 instead of being trusted. Restore it when a
    /// registry is configured.
    Service { service_id: String },
    /// L3: valid Bearer + `x-vanta-user-key` resolved against the `user`
    /// entity collection — the caller is a known user.
    User {
        user_id: String,
        is_system_admin: bool,
    },
}

/// Namespace holding auth entities (`user` collection) for L3 resolution.
/// ponytail: single fixed namespace; make configurable when multi-namespace
/// servers appear.
pub const AUTH_ENTITY_NS: &str = "default";

/// L3 header carrying the caller's user key (Vanta memory engine `x-tdai-user-key` port).
pub(crate) const USER_KEY_HEADER: &str = "x-vanta-user-key";

/// L2 header carrying the service/instance id (Vanta memory engine `x-tdai-service-id` port).
pub(crate) const SERVICE_ID_HEADER: &str = "x-vanta-service-id";

/// Request tracing headers, first match wins (SRV-02).
pub(crate) const REQUEST_ID_HEADERS: [&str; 3] = ["x-request-id", "x-tracing-id", "traceparent"];
/// Max length of a captured request id; longer values are truncated (SRV-02).
pub(crate) const REQUEST_ID_MAX_LEN: usize = 256;

/// Request tracing id captured by the metrics middleware and exposed to
/// handlers through axum extensions (SRV-02). Extractor-safe: absent headers
/// yield `RequestId(None)`.
#[derive(Clone, Debug, Default)]
pub struct RequestId(pub Option<String>);

impl<S: Send + Sync> axum::extract::FromRequestParts<S> for RequestId {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> std::result::Result<Self, Self::Rejection> {
        Ok(parts
            .extensions
            .get::<RequestId>()
            .cloned()
            .unwrap_or_default())
    }
}

/// Record an auth audit event, never failing the request on write errors.
pub(crate) fn audit_auth(auth: &AuthState, event: AuditEvent) {
    if let Some(logger) = &auth.audit {
        if let Err(e) = logger.record(&event) {
            tracing::warn!(op = %event.op, error = %e, "auth audit record failed");
        }
    }
}

/// Resolve a user-key to `(user_id, is_system_admin)` by scanning the `user`
/// entity collection (MEM-03) and comparing `fields.user_key` in constant time.
///
/// ponytail: linear scan over all users; add a user_key→user_id index when
/// the user collection grows past ~1k entries.
pub(crate) fn resolve_user_key(
    store: &dyn EntityRepository,
    namespace: &str,
    user_key: &str,
) -> crate::error::Result<Option<(String, bool)>> {
    let page = store.list(namespace, "user", 10_000, 0)?;
    let key_bytes = user_key.as_bytes();
    for entity in page.items {
        let Some(FieldValue::String(candidate)) = entity.fields.get("user_key") else {
            continue;
        };
        if candidate.as_bytes().ct_eq(key_bytes).into() {
            let is_system_admin = matches!(
                entity.fields.get("user_type"),
                Some(FieldValue::String(t)) if t == "system_admin"
            );
            return Ok(Some((entity.id, is_system_admin)));
        }
    }
    Ok(None)
}

/// Simple URL decode for query params (no external dep).
pub(crate) fn simple_url_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '%' => {
                let hex: String = chars.by_ref().take(2).collect();
                if hex.len() == 2 {
                    if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                        out.push(byte as char);
                        continue;
                    }
                }
                out.push('%');
                out.push_str(&hex);
            }
            '+' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

/// Extract namespace from request for namespace-scoped RBAC (SRV-05).
/// Checks path params (/{ns}/{key}) and query params (?namespace=).
pub(crate) fn extract_namespace(path: &str, query: Option<&str>) -> Option<String> {
    // 1. Path params: /api/v2/records/{ns}/{key}, /api/v2/records/{ns}/{key}/versions
    // Pattern: /api/v2/records/{ns}/ or /api/v2/records/{ns}/
    // MEMG-04: the segment is percent-decoded before the RBAC compare —
    // namespaces may contain `/` (`agent%2Fmain`), and the grant side stores
    // the decoded form.
    if let Some(rest) = path.strip_prefix("/api/v2/records/") {
        if let Some(ns_end) = rest.find('/') {
            return Some(simple_url_decode(&rest[..ns_end]));
        } else if !rest.is_empty() && !matches!(rest, "batch" | "merge") {
            // /api/v2/records/{ns} (no trailing slash); `batch`/`merge` are
            // collection-level actions whose namespace (if any) travels in
            // the body, never a namespace named after the action.
            return Some(simple_url_decode(rest));
        }
    }
    // 2. Query param: ?namespace= or ?ns=
    if let Some(query) = query {
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                if k == "namespace" || k == "ns" {
                    return Some(simple_url_decode(v));
                }
            }
        }
    }
    None
}

/// MEMG-04: POST surfaces whose namespace(s) travel in the JSON **body** —
/// the pre-MEMG-04 blind spot (`extract_namespace` only sees path/query, so
/// these routes silently fell back to the coarse global check). Body
/// inspection runs only for role-bearing credentials, and only here.
pub(crate) fn is_body_namespace_route(path: &str, method: &str) -> bool {
    method == "POST"
        && matches!(
            path,
            "/api/v2/records"
                | "/api/v2/records/batch"
                | "/api/v2/records/merge"
                | "/api/v2/search"
                | "/api/v2/export"
                | "/api/v2/import"
        )
}

/// MEMG-04: namespaces declared by a body on [`is_body_namespace_route`].
///
/// Route-aware and intentionally precise — only the route's own namespace
/// field(s) are read, never a deep walk (a nested `metadata.namespace` must
/// not create a false denial):
/// - `/records`, `/search`, `/export`: top-level `namespace`;
/// - `/records/batch`: `namespace` of every array item;
/// - `/import`: `namespace` of every item of the `records` array.
///
/// Blank namespaces are ignored (the read surfaces treat them as
/// "all namespaces"; the caller's coarse fallback handles them fail-closed).
/// Duplicates are removed, first occurrence wins.
pub(crate) fn body_namespaces_for_route(path: &str, value: &serde_json::Value) -> Vec<String> {
    fn namespace_of(value: &serde_json::Value) -> Option<&str> {
        value
            .get("namespace")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|ns| !ns.is_empty())
    }

    fn push_unique(out: &mut Vec<String>, ns: &str) {
        if !out.iter().any(|existing| existing == ns) {
            out.push(ns.to_string());
        }
    }

    let mut out: Vec<String> = Vec::new();
    match path {
        "/api/v2/records" | "/api/v2/records/merge" | "/api/v2/search" | "/api/v2/export" => {
            if let Some(ns) = namespace_of(value) {
                push_unique(&mut out, ns);
            }
        }
        "/api/v2/records/batch" => {
            if let Some(items) = value.as_array() {
                for item in items {
                    if let Some(ns) = namespace_of(item) {
                        push_unique(&mut out, ns);
                    }
                }
            }
        }
        "/api/v2/import" => {
            if let Some(items) = value.get("records").and_then(serde_json::Value::as_array) {
                for item in items {
                    if let Some(ns) = namespace_of(item) {
                        push_unique(&mut out, ns);
                    }
                }
            }
        }
        _ => {}
    }
    out
}

/// First non-empty match of the request tracing headers, truncated to
/// [`REQUEST_ID_MAX_LEN`] chars (SRV-02).
pub(crate) fn extract_request_id(headers: &HeaderMap) -> Option<String> {
    for name in REQUEST_ID_HEADERS {
        if let Some(value) = headers.get(name).and_then(|v| v.to_str().ok()) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.chars().take(REQUEST_ID_MAX_LEN).collect());
            }
        }
    }
    None
}

/// Resolve a user-key to `(user_id, is_system_admin)` already defined above
/// is `resolve_user_key`. `client_ip` and `resolve_identity` are also
/// exposed here so `middleware` can import them from `state` (REVIEW-10
/// split expectation).
/// Resolve the real client IP used for rate limiting and logging.
///
/// `X-Forwarded-For` is only honored when the request's peer is one of
/// `trusted_proxies` (i.e. it actually arrived via a configured reverse proxy
/// that sets the header). Otherwise the direct TCP socket address
/// ([`ConnectInfo`](axum::extract::ConnectInfo)) is returned — so a client cannot spoof its recorded IP by
/// setting `X-Forwarded-For` itself.
pub fn client_ip(req: &axum::extract::Request, trusted_proxies: &[std::net::IpAddr]) -> String {
    let peer = req
        .extensions()
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|ci| ci.0);

    if let Some(peer) = peer {
        if trusted_proxies.contains(&peer.ip()) {
            if let Some(forwarded) = req.headers().get("x-forwarded-for") {
                if let Ok(ip_str) = forwarded.to_str() {
                    for part in ip_str.split(',') {
                        let trimmed = part.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        if let Ok(ip) = trimmed.parse::<std::net::IpAddr>() {
                            return ip.to_string();
                        }
                    }
                }
            }
        }
        return peer.ip().to_string();
    }

    "unknown".to_string()
}

/// Resolve the auth identity from headers: L3 (user-key) wins over L2
/// (service-id); neither present → bare transport identity.
///
/// L2 is registry-gated (FIND-1044): with no service registry configured, a
/// declared `x-vanta-service-id` is rejected (`unregistered_service_id`) and
/// never yields [`AuthIdentity::Service`].
///
/// Any resolution failure yields 401 (fail closed — internal state is never
/// leaked to the caller).
pub(crate) fn resolve_identity(
    req: &axum::extract::Request,
    auth: &AuthState,
) -> std::result::Result<AuthIdentity, (axum::http::StatusCode, &'static str)> {
    let user_key = req
        .headers()
        .get(USER_KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(user_key) = user_key {
        let Some(storage) = &auth.storage else {
            return Err((axum::http::StatusCode::UNAUTHORIZED, "invalid_user_key"));
        };
        let store = EntityStore::new(storage.as_ref());
        return match resolve_user_key(&store, AUTH_ENTITY_NS, user_key) {
            Ok(Some((user_id, is_system_admin))) => Ok(AuthIdentity::User {
                user_id,
                is_system_admin,
            }),
            Ok(None) | Err(_) => Err((axum::http::StatusCode::UNAUTHORIZED, "invalid_user_key")),
        };
    }

    let service_id = req
        .headers()
        .get(SERVICE_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if service_id.is_some() {
        // FIND-1044: a service id is only meaningful against a registry, and
        // none is configured today. Never mint an identity from the header
        // alone (anyone holding the shared Bearer could impersonate any
        // service): fail closed exactly like an unknown user key. A future
        // registry restores L2 here.
        return Err((
            axum::http::StatusCode::UNAUTHORIZED,
            "unregistered_service_id",
        ));
    }

    Ok(AuthIdentity::Transport)
}

// ── FIND-305: sharing management DTOs + admin gate ─────────────────────────
//
// The management endpoints live in `router.rs` (route topology owner); the
// wire shapes live here with the rest of the server DTOs. The SDK command
// objects (`ShareAssetInput`, …) borrow `&str`, so the server needs its own
// owned JSON bodies; the handlers translate them (and validate enums at the
// boundary, never in the core).

/// JSON body of `POST /api/v2/sharing/assets` (share or update an asset's
/// sharing metadata; the record itself is untouched).
#[derive(Debug, Clone, Deserialize)]
pub struct SharingAssetRequest {
    /// Namespace (org/project scope) holding the asset.
    pub namespace: String,
    /// Asset id — the shared memory record key.
    pub asset_id: String,
    /// Owner principal; the owner always short-circuits the checker chain.
    pub owner_user_id: String,
    /// Team the asset belongs to (membership is checked against it).
    pub team_id: String,
    /// Asset visibility: `private` | `team` | `restricted` | `agent` | `task`.
    pub visibility: String,
}

/// JSON body of `POST /api/v2/sharing/members` (add or re-activate a team
/// membership).
#[derive(Debug, Clone, Deserialize)]
pub struct SharingMemberRequest {
    /// Namespace holding the membership.
    pub namespace: String,
    /// Team id.
    pub team_id: String,
    /// User id.
    pub user_id: String,
    /// Role granted by the membership: `admin` | `member` | `reviewer`.
    pub role: String,
}

/// JSON body of `POST /api/v2/sharing/members/revoke`.
#[derive(Debug, Clone, Deserialize)]
pub struct SharingMemberRevokeRequest {
    /// Namespace holding the membership.
    pub namespace: String,
    /// Team id.
    pub team_id: String,
    /// User id.
    pub user_id: String,
}

/// JSON body of `POST /api/v2/sharing/grants` and
/// `POST /api/v2/sharing/grants/revoke`.
#[derive(Debug, Clone, Deserialize)]
pub struct SharingGrantRequest {
    /// Namespace holding the ACL.
    pub namespace: String,
    /// Asset id the grant applies to.
    pub asset_id: String,
    /// Subject kind: `user` | `team_role` | `agent`.
    pub subject_type: String,
    /// Subject id (user id, role name or agent id).
    pub subject_id: String,
    /// Action: `read` | `write` | `assign` | `share` | `use`.
    pub action: String,
}

/// JSON body of `POST /api/v2/sharing/access` (evaluate the checker chain).
#[derive(Debug, Clone, Deserialize)]
pub struct SharingAccessRequest {
    /// Namespace holding the asset.
    pub namespace: String,
    /// Principal user id (membership is resolved for it).
    pub user_id: String,
    /// Asset id.
    pub asset_id: String,
    /// Action: `read` | `write` | `assign` | `share` | `use`.
    pub action: String,
    /// Optional agent id — only consulted for `agent` ACL subjects.
    #[serde(default)]
    pub agent_id: Option<String>,
}

/// Whether the request principal may manage sharing (`/api/v2/sharing/*`).
///
/// Reuses the existing RBAC instead of inventing a second gate:
/// - `User` (L3) → `is_system_admin` (the resolved principal's admin bit);
/// - `Transport` (bare Bearer) → the `token_role_map` role must hold
///   `Permission::Admin` (the same lookup `auth_middleware` performs);
/// - the documented **dev-insecure** mode (no API key, no JWT secret, **no
///   token role map** and `--allow-insecure` — exactly the fully
///   credential-less condition under which `auth_middleware` serves the
///   request unauthenticated) keeps the local console usable; in that mode the
///   middleware returns before inserting an identity, so `None` is accepted
///   only under the same condition;
/// - `Service` (L2) is denied: it is registry-gated and reserved (FIND-1044).
pub(crate) fn sharing_admin_allowed(
    identity: Option<&AuthIdentity>,
    auth: &AuthState,
    bearer: Option<&str>,
) -> bool {
    let dev_insecure = auth.api_key.is_none()
        && auth.jwt_secret.is_none()
        && auth.token_role_map.is_empty()
        && auth.allow_insecure;
    match identity {
        Some(AuthIdentity::User {
            is_system_admin, ..
        }) => *is_system_admin,
        Some(AuthIdentity::Transport) => {
            dev_insecure
                || bearer
                    .and_then(|token| auth.token_role_map.get(token))
                    .is_some_and(|role| auth.rbac.has_permission(role, &Permission::Admin))
        }
        None => dev_insecure,
        _ => false,
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;

    #[test]
    fn body_namespaces_single_surfaces_read_top_level() {
        let value = serde_json::json!({"namespace": "alpha", "key": "k"});
        for path in [
            "/api/v2/records",
            "/api/v2/records/merge",
            "/api/v2/search",
            "/api/v2/export",
        ] {
            assert_eq!(
                body_namespaces_for_route(path, &value),
                vec!["alpha".to_string()],
                "{path}"
            );
        }
    }

    #[test]
    fn body_namespaces_batch_reads_every_item_once() {
        let value = serde_json::json!([
            {"namespace": "beta"},
            {"namespace": "alpha"},
            {"namespace": "beta"},
        ]);
        assert_eq!(
            body_namespaces_for_route("/api/v2/records/batch", &value),
            vec!["beta".to_string(), "alpha".to_string()]
        );
    }

    #[test]
    fn body_namespaces_import_reads_records_array() {
        let value = serde_json::json!({
            "records": [{"namespace": "alpha"}, {"namespace": "alpha"}],
        });
        assert_eq!(
            body_namespaces_for_route("/api/v2/import", &value),
            vec!["alpha".to_string()]
        );
    }

    #[test]
    fn body_namespaces_blank_or_absent_yields_empty() {
        for path in ["/api/v2/records", "/api/v2/search", "/api/v2/export"] {
            assert!(
                body_namespaces_for_route(path, &serde_json::json!({"namespace": "   "}))
                    .is_empty()
            );
            assert!(body_namespaces_for_route(path, &serde_json::json!({})).is_empty());
        }
        // export-all / import-by-path declare no namespace → coarse fallback.
        assert!(body_namespaces_for_route(
            "/api/v2/export",
            &serde_json::json!({"path": "/x.jsonl"})
        )
        .is_empty());
        assert!(body_namespaces_for_route(
            "/api/v2/import",
            &serde_json::json!({"path": "x.jsonl"})
        )
        .is_empty());
    }

    #[test]
    fn body_namespaces_nested_metadata_is_not_read() {
        let value = serde_json::json!({
            "namespace": "alpha",
            "metadata": {"namespace": "beta"},
        });
        assert_eq!(
            body_namespaces_for_route("/api/v2/records", &value),
            vec!["alpha".to_string()]
        );
    }

    /// FIND-303: the merge action must never be read as a namespace named
    /// "merge" (that would let a scoped role for `merge` pass the path check
    /// while the real body namespace goes unchecked).
    #[test]
    fn extract_namespace_ignores_collection_actions() {
        assert_eq!(extract_namespace("/api/v2/records/merge", None), None);
        assert_eq!(extract_namespace("/api/v2/records/batch", None), None);
        assert_eq!(
            extract_namespace("/api/v2/records/agent%2Fmain", None),
            Some("agent/main".to_string())
        );
        assert_eq!(
            extract_namespace("/api/v2/records/alpha/k1", None),
            Some("alpha".to_string())
        );
    }

    #[test]
    fn body_namespaces_non_body_routes_yield_empty() {
        let value = serde_json::json!({"namespace": "alpha"});
        assert!(body_namespaces_for_route("/api/v2/threads", &value).is_empty());
        assert!(body_namespaces_for_route("/api/v2/records/alpha/k", &value).is_empty());
    }

    #[test]
    fn body_route_predicate_matches_only_declared_post_surfaces() {
        for path in [
            "/api/v2/records",
            "/api/v2/records/batch",
            "/api/v2/records/merge",
            "/api/v2/search",
            "/api/v2/export",
            "/api/v2/import",
        ] {
            assert!(is_body_namespace_route(path, "POST"), "{path}");
            assert!(!is_body_namespace_route(path, "GET"), "{path}");
        }
        assert!(!is_body_namespace_route("/api/v2/threads", "POST"));
        assert!(!is_body_namespace_route("/api/v2/conversations", "POST"));
        assert!(!is_body_namespace_route("/api/v2/records/alpha/k1", "POST"));
    }

    // ── FIND-305: admin gate for the sharing management surface ──

    /// Auth state with an optional Bearer→role mapping; `admin` and `reader`
    /// are registered exactly like `router::app_with_extra` registers them.
    fn auth_state(api_key: Option<&str>, allow_insecure: bool, role: Option<&str>) -> AuthState {
        use crate::rbac::{Permission, Rbac};

        let mut token_role_map = HashMap::new();
        if let Some(role) = role {
            token_role_map.insert("tok".to_string(), role.to_string());
        }
        let rbac = Arc::new(Rbac::new());
        rbac.add_role("admin", vec![Permission::Admin]);
        rbac.add_role("reader", vec![Permission::Read]);
        AuthState::new(
            api_key.map(str::to_string),
            None,
            None,
            allow_insecure,
            RbacConfig {
                token_role_map,
                ..RbacConfig::default()
            },
            rbac,
            &[],
            None,
            None,
        )
    }

    fn user(is_system_admin: bool) -> AuthIdentity {
        AuthIdentity::User {
            user_id: "usr-1".into(),
            is_system_admin,
        }
    }

    #[test]
    fn sharing_admin_grants_system_admin_user_and_denies_plain_user() {
        let auth = auth_state(Some("sk"), false, None);
        assert!(sharing_admin_allowed(Some(&user(true)), &auth, Some("tok")));
        assert!(!sharing_admin_allowed(
            Some(&user(false)),
            &auth,
            Some("tok")
        ));
    }

    #[test]
    fn sharing_admin_grants_transport_only_with_the_admin_rbac_role() {
        let admin = auth_state(Some("sk"), false, Some("admin"));
        assert!(sharing_admin_allowed(
            Some(&AuthIdentity::Transport),
            &admin,
            Some("tok")
        ));
        let reader = auth_state(Some("sk"), false, Some("reader"));
        assert!(!sharing_admin_allowed(
            Some(&AuthIdentity::Transport),
            &reader,
            Some("tok")
        ));
        // Unknown Bearer → no role → denied.
        assert!(!sharing_admin_allowed(
            Some(&AuthIdentity::Transport),
            &admin,
            Some("other")
        ));
    }

    #[test]
    fn sharing_admin_follows_the_documented_dev_insecure_mode_only() {
        // No credentials + allow_insecure: auth_middleware serves the request
        // unauthenticated (identity is absent) and the gate stays usable.
        let dev = auth_state(None, true, None);
        assert!(sharing_admin_allowed(None, &dev, None));
        assert!(sharing_admin_allowed(
            Some(&AuthIdentity::Transport),
            &dev,
            None
        ));
        // Credentials configured: a bare Transport without a role is denied.
        let strict = auth_state(Some("sk"), true, None);
        assert!(!sharing_admin_allowed(
            Some(&AuthIdentity::Transport),
            &strict,
            Some("tok")
        ));
        // No identity and no dev mode (should not happen behind the auth
        // middleware) fails closed.
        assert!(!sharing_admin_allowed(None, &strict, None));
        // A role map means the server still authenticates: dev-insecure does
        // not apply (the gate must never be laxer than auth_middleware).
        let dev_with_roles = auth_state(None, true, Some("writer"));
        assert!(!sharing_admin_allowed(None, &dev_with_roles, Some("tok")));
        assert!(!sharing_admin_allowed(
            Some(&AuthIdentity::Transport),
            &dev_with_roles,
            Some("tok")
        ));
    }

    #[test]
    fn sharing_admin_denies_service_identity() {
        let auth = auth_state(Some("sk"), false, Some("admin"));
        let service = AuthIdentity::Service {
            service_id: "svc-1".into(),
        };
        assert!(!sharing_admin_allowed(Some(&service), &auth, Some("tok")));
    }
}
