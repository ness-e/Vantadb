//! HTTP middleware: auth, rate limiting, circuit breaker, request metrics.
//!
//! REVIEW-10: extracted from `routing.rs` — all middleware that wraps the
//! request/response cycle. Handlers live in `handlers.rs`.

use crate::audit::AuditEvent;
use crate::metrics;
use crate::rbac::{AccessMode, Permission};
use crate::server::state::{
    audit_auth, body_namespaces_for_route, client_ip as state_client_ip, extract_namespace,
    extract_request_id, is_body_namespace_route, resolve_identity as state_resolve_identity,
    AuthIdentity, AuthState, RequestId,
};
use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use std::sync::Arc;
use std::time::Instant;
use subtle::ConstantTimeEq;
use tracing::Instrument;

/// Re-export the state-level client_ip for internal use.
pub fn client_ip(req: &Request, trusted_proxies: &[std::net::IpAddr]) -> String {
    state_client_ip(req, trusted_proxies)
}

/// Re-export the state-level resolve_identity for internal use.
pub fn resolve_identity(
    req: &Request,
    auth: &AuthState,
) -> std::result::Result<AuthIdentity, (StatusCode, &'static str)> {
    state_resolve_identity(req, auth)
}

/// Axum middleware that validates Bearer tokens and enforces RBAC permissions.
///
/// Returns 401 instead of panicking if `AuthState` is missing from request
/// extensions (invariant violated — e.g. router misconfigured).
pub async fn auth_middleware(mut req: Request, next: Next) -> Response {
    // Health endpoint is always public
    if req.uri().path() == "/health" {
        return next.run(req).await;
    }

    let auth = match req.extensions().get::<AuthState>() {
        Some(a) => a.clone(),
        None => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "success": false,
                    "error": "Unauthorized: authentication state not available",
                })),
            )
                .into_response();
        }
    };

    // SRV-02: correlate audit auth events with the caller's tracing id.
    let request_id = req
        .extensions()
        .get::<RequestId>()
        .and_then(|r| r.0.clone());

    // FIND-1044: with neither an API key nor a JWT secret the server cannot
    // authenticate anyone, so it fails closed (401) by default. The explicit
    // dev override (`--allow-insecure`) keeps the old open behavior and
    // surfaces it ONCE, not per request.
    // FIND-346: If jwt_secret IS configured, enforce Bearer auth even when api_key is None.
    // FIND-304: token_role_map entries are credentials too (N>2 provisioning),
    // so a non-empty map also counts as "auth configured".
    if auth.api_key.is_none() && auth.jwt_secret.is_none() && auth.token_role_map.is_empty() {
        if !auth.allow_insecure {
            audit_auth(
                &auth,
                AuditEvent::auth(
                    "l1",
                    "auth",
                    "N/A",
                    "err",
                    Some("auth_not_configured".into()),
                )
                .with_request_id_opt(request_id.clone()),
            );
            return (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "success": false,
                    "error": "Unauthorized: no API key or JWT secret configured",
                    "hint": "Set VANTADB_API_KEY (or VANTADB_JWT_SECRET, or VANTADB_RBAC_FILE), or pass --allow-insecure for local development."
                })),
            )
                .into_response();
        }
        static INSECURE_WARNED: std::sync::Once = std::sync::Once::new();
        INSECURE_WARNED.call_once(|| {
            tracing::warn!(
                "no API key or JWT secret configured and --allow-insecure is set; \
                 serving unauthenticated requests (dev mode)"
            );
        });
        return next.run(req).await;
    }

    // Extract client IP for rate limiting (respects X-Forwarded-For)
    let client_ip = client_ip(&req, &auth.trusted_proxies);

    // Check rate limiting before processing auth
    if auth.rate_limiter.is_rate_limited(&client_ip) {
        audit_auth(
            &auth,
            AuditEvent::auth("l1", "auth", "N/A", "err", Some("rate_limited".into()))
                .with_request_id_opt(request_id.clone()),
        );
        #[cfg(feature = "prometheus")]
        if let Some(c) = crate::metrics::RATE_LIMITED_REQUESTS_TOTAL.as_ref() {
            c.inc();
        }
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({
                "success": false,
                "error": "Too many authentication failures. Try again later.",
            })),
        )
            .into_response();
    }

    let token = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    // SRV-04: accept either primary or alt API key for zero-downtime rotation.
    // FIND-304: `token_role_map` keys are additional credentials (N>2), not
    // only role assignments. Every candidate is compared in constant time and
    // no comparison short-circuits (`|=` over `bool::from(ct_eq)`), so which
    // source matched is not observable by timing; a token in none of them
    // fails closed into the generic 401 below (same body for every reason).
    let key_ok = match token {
        Some(token) => {
            let token_bytes = token.as_bytes();
            let candidates = auth
                .api_key
                .as_deref()
                .into_iter()
                .chain(auth.alt_api_key.as_deref())
                .chain(auth.token_role_map.keys().map(String::as_str));
            let mut matched = false;
            for candidate in candidates {
                matched |= bool::from(candidate.as_bytes().ct_eq(token_bytes));
            }
            matched
        }
        None => false,
    };

    // SRV-06: HS256 JWT fallback (ADR-039) — offline verification, only when a
    // secret is configured. A valid JWT grants the same L1 transport identity
    // as a valid API key; failures fall through to the generic 401 below
    // (no api-key-vs-JWT oracle, same body and hint).
    let jwt_ok = match (token, auth.jwt_secret.as_deref()) {
        (Some(t), Some(secret)) => super::jwt::verify_jwt(t, secret).is_ok(),
        _ => false,
    };
    let authorized = key_ok || jwt_ok;

    if !authorized {
        auth.rate_limiter.record_failure(&client_ip);
        let reason = if token.is_some() {
            "invalid_token"
        } else {
            "missing_token"
        };
        audit_auth(
            &auth,
            AuditEvent::auth("l1", "auth", "N/A", "err", Some(reason.into()))
                .with_request_id_opt(request_id.clone()),
        );
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "success": false,
                "error": "Unauthorized",
                "hint": "Provide a valid Bearer token in the Authorization header."
            })),
        )
            .into_response();
    }

    // L1 passed → resolve L2/L3 identity (MEM-05). Resolution is
    // deny-by-default: any failure fails closed with 401 and never leaks
    // internal state.
    let identity = match resolve_identity(&req, &auth) {
        Ok(identity) => identity,
        Err((status, reason)) => {
            // L2 failures (service id) audit under `l2`; L3 (user key) under `l3`.
            let level = if reason == "unregistered_service_id" {
                "l2"
            } else {
                "l3"
            };
            audit_auth(
                &auth,
                AuditEvent::auth(level, "auth", "N/A", "err", Some(reason.into()))
                    .with_request_id_opt(request_id.clone()),
            );
            let hint = match reason {
                "invalid_user_key" => "Provide a valid x-vanta-user-key header.",
                "unregistered_service_id" => {
                    "x-vanta-service-id is not accepted: no service registry is configured."
                }
                _ => "Provide valid credentials.",
            };
            return (
                status,
                Json(serde_json::json!({
                    "success": false,
                    "error": "Unauthorized",
                    "hint": hint
                })),
            )
                .into_response();
        }
    };

    // Coarse transport RBAC applies only to bare Bearer (L1) identities —
    // service (L2) and user (L3) identities authorize downstream via their
    // resolved principal (PermissionChecker).
    // MEMG-04: clone the mapped role out first — the body read below needs
    // `&mut req`, which the borrowed `token` would otherwise block.
    let transport_role: Option<String> = if identity == AuthIdentity::Transport {
        token.and_then(|t| auth.token_role_map.get(t)).cloned()
    } else {
        None
    };
    if let Some(role) = transport_role.as_deref() {
        // `admin` bypasses namespace scoping by definition
        // (`Permission::Admin` short-circuits `can_access_namespace`) — skip
        // extraction and the body read.
        if !auth.rbac.has_permission(role, &Permission::Admin) {
            // SRV-05: namespace-scoped RBAC for record/search/list endpoints
            // (namespace in path or query).
            let path = req.uri().path().to_string();
            let query = req.uri().query().map(str::to_string);
            let is_scoped_route = path.starts_with("/api/v2/records")
                || path.starts_with("/api/v2/search")
                || path.starts_with("/api/v2/list");
            let mut namespaces: Vec<String> = if is_scoped_route {
                extract_namespace(&path, query.as_deref())
                    .into_iter()
                    .collect()
            } else {
                Vec::new()
            };
            // MEMG-04: surfaces whose namespace travels in the JSON body
            // (records put/batch, search, export, import). Body-declared
            // namespaces join the check as a union — a matching `?namespace=`
            // must never mask a foreign namespace in the body.
            //
            // Fail closed on empty declarations: when the body declares no
            // namespace (blank/missing field, empty body, all-namespaces
            // export, path import), the handler may treat the operation as
            // "all namespaces" (e.g. `search_all`) — so the coarse GLOBAL
            // permission is additionally required, on top of any path/query
            // namespace check. A scoped credential cannot ride `?namespace=own`
            // while the empty body escalates the operation to all namespaces;
            // global roles keep their coarse semantics.
            let mut require_coarse = false;
            if is_body_namespace_route(&path, req.method().as_str()) {
                match read_body_json(&mut req).await {
                    Ok(Some(value)) => {
                        let body_namespaces = body_namespaces_for_route(&path, &value);
                        if body_namespaces.is_empty() {
                            require_coarse = true;
                        } else {
                            for ns in body_namespaces {
                                if !namespaces.contains(&ns) {
                                    namespaces.push(ns);
                                }
                            }
                        }
                    }
                    Ok(None) => require_coarse = true,
                    Err(resp) => return resp,
                }
            }
            // `POST /api/v2/search` is a read operation (no mutation): map it
            // to `AccessMode::Read` so a least-privilege scoped role with
            // only `namespace_read` can search its own namespace. DELETE has
            // its own mode (FIND-301): `NamespaceDelete(ns)` when the role
            // declares it, else the pre-existing `NamespaceWrite(ns)` fallback
            // (a role that never declared delete keeps working unchanged).
            let is_search_post =
                req.method() == axum::http::Method::POST && path == "/api/v2/search";
            let mode = if is_search_post {
                AccessMode::Read
            } else {
                match req.method().as_str() {
                    "DELETE" => AccessMode::Delete,
                    "POST" | "PUT" | "PATCH" => AccessMode::Write,
                    _ => AccessMode::Read,
                }
            };
            // Coarse (global) permission class: delete stays write-class so
            // the built-in `writer` role keeps its global semantics (no
            // privilege widening); the per-action split happens at the
            // namespace level inside `can_access_namespace`.
            let is_write = matches!(mode, AccessMode::Write | AccessMode::Delete);
            // MEMG-10: the *request* action label for the audit; `scope` names
            // which check ran and `enforced` the mode it ran with.
            let action = if is_search_post {
                "read"
            } else {
                match req.method().as_str() {
                    "DELETE" => "delete",
                    "POST" | "PUT" | "PATCH" => "write",
                    _ => "read",
                }
            };
            let enforced = match mode {
                AccessMode::Delete => "delete",
                AccessMode::Write => "write",
                AccessMode::Read => "read",
            };
            let coarse_ok = {
                let permission = if is_write {
                    Permission::Write
                } else {
                    Permission::Read
                };
                auth.rbac.has_permission(role, &permission)
            };
            // Fail closed on the first namespace the role cannot access.
            let denied_ns: Option<&str> = namespaces
                .iter()
                .find(|ns| !auth.rbac.can_access_namespace(role, ns, mode))
                .map(String::as_str);
            // MEMG-04: an empty body declaration on a body-declared route
            // may make the handler operate across ALL namespaces — the coarse
            // global permission is required too, and when that is what denied
            // the request it is audited under `scope=global`.
            let denied_by_coarse = require_coarse && !coarse_ok;
            let (permitted, scope) = if namespaces.is_empty() {
                // No namespace anywhere: coarse check only (non-scoped
                // routes, or an ambiguous body).
                (coarse_ok, "global")
            } else if denied_ns.is_none() && denied_by_coarse {
                (false, "global")
            } else {
                (denied_ns.is_none(), "namespace")
            };
            if !permitted {
                auth.rate_limiter.reset(&client_ip);
                // MGR-04/MEMG-10: RBAC denials were silent — audit them
                // (metadata only: role + namespace + action; never the token).
                audit_auth(
                    &auth,
                    AuditEvent::auth(
                        "rbac",
                        denied_ns.unwrap_or("N/A"),
                        role,
                        "denied",
                        Some(format!("action={action};enforced={enforced};scope={scope}")),
                    )
                    .with_request_id_opt(request_id.clone()),
                );
                return (
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({
                        "success": false,
                        "error": "Forbidden: insufficient permissions for this operation",
                    })),
                )
                    .into_response();
            }
        }
    }
    auth.rate_limiter.reset(&client_ip);

    // Audit identity-establishing outcomes (L2/L3). Bare L1 successes are the
    // transport baseline and are not recorded — avoids flooding the log with
    // one `auth_l1 ok` per request.
    match &identity {
        AuthIdentity::Service { service_id } => {
            audit_auth(
                &auth,
                AuditEvent::auth("l2", "auth", service_id, "ok", None)
                    .with_request_id_opt(request_id.clone()),
            );
        }
        AuthIdentity::User {
            user_id,
            is_system_admin,
        } => {
            audit_auth(
                &auth,
                AuditEvent::auth(
                    "l3",
                    "auth",
                    user_id,
                    "ok",
                    Some(format!("is_system_admin={is_system_admin}")),
                )
                .with_request_id_opt(request_id),
            );
        }
        AuthIdentity::Transport => {}
    }

    req.extensions_mut().insert(identity);
    next.run(req).await
}

/// Max bytes buffered to inspect a body for namespace extraction. Matches the
/// router's `DefaultBodyLimit` (1 MB) plus headroom, so a body the handler
/// would accept is never rejected by this gate.
const BODY_NAMESPACE_READ_LIMIT: usize = 1_100_000;

/// MEMG-04: read the request body (bounded) as JSON and **restore** the body
/// so downstream handlers still receive it.
///
/// `Ok(None)` = empty body. `Err(response)` = the gate itself rejects the
/// request (oversized → 413; malformed JSON → 400) — only role-bearing
/// credentials on body-namespace routes reach this function.
async fn read_body_json(
    req: &mut Request,
) -> std::result::Result<Option<serde_json::Value>, Response> {
    let placeholder = Request::new(axum::body::Body::empty());
    let (parts, body) = std::mem::replace(req, placeholder).into_parts();
    let bytes = match axum::body::to_bytes(body, BODY_NAMESPACE_READ_LIMIT).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return Err((
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(serde_json::json!({
                    "success": false,
                    "error": "request body too large to enforce namespace scoping",
                })),
            )
                .into_response())
        }
    };
    let value = if bytes.is_empty() {
        None
    } else {
        match serde_json::from_slice::<serde_json::Value>(&bytes) {
            Ok(value) => Some(value),
            Err(_) => {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({
                        "success": false,
                        "error": "invalid JSON body on a namespace-scoped route",
                    })),
                )
                    .into_response())
            }
        }
    };
    *req = Request::from_parts(parts, axum::body::Body::from(bytes));
    Ok(value)
}

/// Resolve a bounded-cardinality `route` label for Prometheus HTTP metrics.
///
/// Prefers Axum's [`axum::extract::MatchedPath`] route template (e.g.
/// `/api/v2/records/{ns}/{key}`) so dynamic path parameters never explode time
/// series cardinality. Falls back to `"<unmatched>"` for 404/unmatched paths.
fn metric_route_label(req: &Request) -> std::borrow::Cow<'static, str> {
    req.extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|mp| std::borrow::Cow::Owned(mp.as_str().to_owned()))
        .unwrap_or(std::borrow::Cow::Borrowed("<unmatched>"))
}

/// Axum middleware that records HTTP request duration and status metrics.
///
/// Uses [`axum::extract::MatchedPath`] for the Prometheus `route` label
/// (`"<unmatched>"` when absent) to prevent unbounded label cardinality.
/// Migration note (FIND-1168): dashboards/alerts that matched expanded raw
/// paths must switch to route templates.
///
/// Also captures the caller's tracing id (SRV-02): the first match of
/// `x-request-id` / `x-tracing-id` / `traceparent` is exposed to handlers via
/// request extensions (for audit correlation) and recorded on the request span.
pub async fn request_metrics_middleware(mut req: Request, next: Next) -> Response {
    let start = Instant::now();
    let method = req.method().to_string();
    let route = metric_route_label(&req);
    let request_id = extract_request_id(req.headers());
    if let Some(id) = &request_id {
        req.extensions_mut().insert(RequestId(Some(id.clone())));
    }
    let span = tracing::info_span!("http_request", request_id = tracing::field::Empty);
    if let Some(id) = &request_id {
        span.record("request_id", id.as_str());
    }
    let res = next.run(req).instrument(span).await;
    let status = res.status();
    metrics::record_http_request(&method, route.as_ref(), status.as_u16(), start);
    res
}

/// Fast-fail requests while the circuit breaker is open.
///
/// When the breaker allows the request, records success/failure from the
/// resulting status code (>=500 trips the breaker). Returns `503` with a
/// `Retry-After` header while open.
pub async fn circuit_breaker_middleware(
    State(state): State<Arc<crate::server::state::ServerState>>,
    req: Request,
    next: Next,
) -> Response {
    if !state.circuit_breaker.allow_request() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [(
                header::RETRY_AFTER,
                state.circuit_breaker.retry_after_secs().to_string(),
            )],
            Json(serde_json::json!({
                "success": false,
                "error": "Service temporarily unavailable: circuit breaker open",
            })),
        )
            .into_response();
    }

    state.activity_tracker.record_activity();
    let res = next.run(req).await;
    if res.status().is_server_error() {
        state.circuit_breaker.record_failure();
    } else {
        state.circuit_breaker.record_success();
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_ip_ignores_xff_without_trusted_proxy() {
        // No trusted proxy configured → a forged header must be ignored and the
        // real socket address returned. This is the AUDREP-11 regression guard:
        // a direct client cannot spoof its recorded IP.
        let peer: std::net::SocketAddr = "198.51.100.5:4444".parse().unwrap();
        let req = Request::builder()
            .header("x-forwarded-for", "203.0.113.99")
            .extension(axum::extract::ConnectInfo(peer))
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(client_ip(&req, &[]), "198.51.100.5");
    }

    #[test]
    fn client_ip_uses_xff_from_trusted_proxy() {
        // Peer is a configured proxy → the X-Forwarded-For value is used.
        let proxy: std::net::SocketAddr = "10.0.0.5:4444".parse().unwrap();
        let req = Request::builder()
            .header("x-forwarded-for", "203.0.113.99")
            .extension(axum::extract::ConnectInfo(proxy))
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(
            client_ip(&req, &["10.0.0.5".parse().unwrap()]),
            "203.0.113.99"
        );
    }

    #[test]
    fn client_ip_uses_first_valid_ip_in_xff() {
        let proxy: std::net::SocketAddr = "10.0.0.5:4444".parse().unwrap();
        let req = Request::builder()
            .header("x-forwarded-for", "203.0.113.1, 198.51.100.7")
            .extension(axum::extract::ConnectInfo(proxy))
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(
            client_ip(&req, &["10.0.0.5".parse().unwrap()]),
            "203.0.113.1"
        );
    }

    #[test]
    fn client_ip_ignores_xff_from_untrusted_peer_with_proxy_list() {
        // The list of trusted proxies is non-empty, but this request's peer is
        // NOT one of them, so X-Forwarded-For must still be ignored.
        let direct: std::net::SocketAddr = "198.51.100.9:5555".parse().unwrap();
        let req = Request::builder()
            .header("x-forwarded-for", "203.0.113.99")
            .extension(axum::extract::ConnectInfo(direct))
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(
            client_ip(&req, &["10.0.0.5".parse().unwrap()]),
            "198.51.100.9"
        );
    }

    #[test]
    fn client_ip_simple_remote_addr_no_xff() {
        // Untrusted: x-forwarded-for ignored, socket addr returned.
        let peer: std::net::SocketAddr = "198.51.100.5:4444".parse().unwrap();
        let req = Request::builder()
            .header("x-forwarded-for", "203.0.113.99")
            .extension(axum::extract::ConnectInfo(peer))
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(client_ip(&req, &[]), "198.51.100.5");
    }

    #[test]
    fn metric_route_label_falls_back_to_unmatched_without_matched_path() {
        let req = Request::builder()
            .uri("/api/v2/records/ns-1/secret-key-999")
            .body(axum::body::Body::empty())
            .unwrap();
        assert_eq!(metric_route_label(&req), "<unmatched>");
    }

    #[cfg(feature = "prometheus")]
    #[tokio::test]
    async fn request_metrics_middleware_uses_matched_path_template() {
        use axum::{routing::get, Router};
        use tower::ServiceExt;

        let app = Router::new()
            .route("/test-f1168/items/{id}", get(|| async { StatusCode::OK }))
            .layer(axum::middleware::from_fn(request_metrics_middleware));

        let req = Request::builder()
            .uri("/test-f1168/items/secret-id-f1168")
            .body(axum::body::Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let counter = crate::metrics::HTTP_REQUESTS_TOTAL
            .as_ref()
            .expect("HTTP_REQUESTS_TOTAL registered");
        assert!(
            counter
                .with_label_values(&["GET", "/test-f1168/items/{id}", "200"])
                .get()
                >= 1,
            "expected template route label /test-f1168/items/{{id}}"
        );
        let exported = crate::metrics::export_metrics_text();
        assert!(
            !exported.contains("/test-f1168/items/secret-id-f1168"),
            "raw expanded path must not leak into Prometheus labels"
        );
    }

    #[cfg(feature = "prometheus")]
    #[tokio::test]
    async fn request_metrics_middleware_bounds_unmatched_paths() {
        use axum::{routing::get, Router};
        use tower::ServiceExt;

        let counter = crate::metrics::HTTP_REQUESTS_TOTAL
            .as_ref()
            .expect("HTTP_REQUESTS_TOTAL registered");
        let before = counter
            .with_label_values(&["GET", "<unmatched>", "404"])
            .get();

        let app = Router::new()
            .route("/test-f1168/only", get(|| async { StatusCode::OK }))
            .layer(axum::middleware::from_fn(request_metrics_middleware));

        let req = Request::builder()
            .uri("/test-f1168/missing/random-token-404")
            .body(axum::body::Body::empty())
            .unwrap();
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);

        let after = counter
            .with_label_values(&["GET", "<unmatched>", "404"])
            .get();
        assert!(
            after > before,
            "unmatched 404 request must increment (GET, <unmatched>, 404) counter (before={before}, after={after})"
        );
        let exported = crate::metrics::export_metrics_text();
        assert!(
            !exported.contains("/test-f1168/missing/random-token-404"),
            "unmatched raw path must not leak into Prometheus labels"
        );
    }
}
