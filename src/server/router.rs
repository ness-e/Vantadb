// ponytail: HTTP routing/path invariant; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! HTTP router building, CORS, and dashboard mounting.
//!
//! REVIEW-10: extracted from `routing.rs` — pure router construction without
//! middleware or handler logic. This module owns the route topology:
//! public endpoints, protected endpoints, long-running endpoints, CORS, and
//! the optional SPA dashboard.

use crate::audit::AuditEvent;
use crate::sdk::{
    AccessQuery, Action, Embedded, GrantInput, ShareAssetInput, Subject, TeamMemberInput, TeamRole,
    Visibility,
};
use crate::server::errors::{bad_request_response, problem_response};
use crate::server::state::{
    audit_auth, sharing_admin_allowed, AuthIdentity, AuthState, CodeIndexFn, ServerState,
    SharingAccessRequest, SharingAssetRequest, SharingGrantRequest, SharingMemberRequest,
    SharingMemberRevokeRequest, LONG_REQUEST_TIMEOUT, REQUEST_TIMEOUT,
};
use axum::{
    extract::{DefaultBodyLimit, FromRequestParts, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Extension, Json, Router,
};
use std::sync::Arc;
use tower_governor::{
    governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor, GovernorError,
    GovernorLayer,
};
use tower_http::cors::CorsLayer;
use tracing;

/// Rate limiter period: one request every `60_000 / rpm` ms, floor 1ms.
fn rate_limit_period_ms(rpm: u32) -> u64 {
    (60_000u64 / rpm as u64).max(1)
}

/// Rate limiter burst size for the given rpm.
///
/// REST-01: without an API key the server is in local dev mode and the web
/// console fires bursts of ~12 requests (grid + inspector + sidebar) — allow
/// the full rpm as burst so the UI never 429s. With an API key configured,
/// stay conservative (`rpm/10`, the AUD-021 fail-closed posture) so a remote
/// client cannot exhaust the limiter with an instant burst.
fn rate_limit_burst(rpm: u32, auth_active: bool) -> u32 {
    if auth_active {
        (rpm / 10).max(1)
    } else {
        rpm.max(1)
    }
}

/// Build the response for a rate-limit rejection (REST-01).
///
/// Same JSON `{success:false, error}` shape as the rest of the API surface.
/// tower_governor already computes the wait time and populates `retry-after`
/// / `x-ratelimit-after` on [`GovernorError::TooManyRequests`]; those headers
/// are forwarded verbatim so clients know when to retry.
fn rate_limit_error_response(err: GovernorError) -> Response {
    let (status, headers, message) = match err {
        GovernorError::TooManyRequests { wait_time, headers } => {
            #[cfg(feature = "prometheus")]
            if let Some(c) = crate::metrics::RATE_LIMITED_REQUESTS_TOTAL.as_ref() {
                c.inc();
            }
            (
                axum::http::StatusCode::TOO_MANY_REQUESTS,
                headers.unwrap_or_default(),
                format!("Rate limit exceeded; retry after {wait_time}s"),
            )
        }
        GovernorError::UnableToExtractKey => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            HeaderMap::new(),
            "Unable to extract rate limit key".to_string(),
        ),
        GovernorError::Other { code, msg, headers } => (
            code,
            headers.unwrap_or_default(),
            msg.unwrap_or_else(|| "Other Error".to_string()),
        ),
    };

    let mut response = (
        status,
        Json(serde_json::json!({ "success": false, "error": message })),
    )
        .into_response();
    *response.headers_mut() = headers;
    response
}

/// Build a [`tower_http::cors::CorsLayer`] allowing the given origins.
///
/// Returns `None` (no CORS middleware) when no valid origin is configured.
/// Invalid/blank origins are skipped and the rest kept.
fn cors_layer(allowed_origins: &[String]) -> Option<CorsLayer> {
    let origins: Vec<HeaderValue> = allowed_origins
        .iter()
        // Blank origins would pass HeaderValue::from_str("") in http 1.x and
        // silently enable a CORS layer with an empty Allow-Origin (FIND-54).
        .filter(|origin| !origin.is_empty())
        .filter_map(|origin| match HeaderValue::from_str(origin.as_str()) {
            Ok(v) => Some(v),
            Err(e) => {
                tracing::warn!("Invalid CORS origin {:?} — ignoring: {e}", origin);
                None
            }
        })
        .collect();
    if origins.is_empty() {
        return None;
    }
    Some(
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]),
    )
}

/// Build the axum Router with public and protected routes, rate-limiting, and middleware.
///
/// No CORS is configured (see [`app_with_cors`] to allow specific origins).
pub fn app(state: Arc<ServerState>, rpm: u32) -> Router {
    app_with_cors(state, rpm, &[])
}

/// Build the axum Router as in [`app`], optionally enabling CORS for the given
/// allowed origins.
///
/// An empty `allowed_origins` slice attaches **no** CORS middleware — the
/// server sends no `Access-Control-Allow-Origin` header. Only when origins are
/// provided is a [`tower_http::cors::CorsLayer`] mounted as the outermost
/// layer (so preflight `OPTIONS` are answered before auth).
pub fn app_with_cors(state: Arc<ServerState>, rpm: u32, allowed_origins: &[String]) -> Router {
    app_with_extra(state, rpm, allowed_origins, None)
}

/// Build the axum Router with an optional host-injected code indexer (R11).
///
/// `code_index` backs `POST /api/v2/code/index`: the core crate cannot depend
/// on `vantadb-code`/`vantadb-mcp` (Cargo forbids the cycle), so the binary
/// supplies the pipeline through [`crate::server::state::ServerHooks`]. The
/// route is registered regardless (documented in `openapi.yaml`) and answers
/// `503` when the host injected nothing. It sits in the authenticated
/// long-running group: same auth/RBAC middleware, extended timeout and rate
/// limit as the built-in bulk/maintenance routes.
pub fn app_with_extra(
    state: Arc<ServerState>,
    rpm: u32,
    allowed_origins: &[String],
    code_index: Option<CodeIndexFn>,
) -> Router {
    use crate::rbac::{Permission, Rbac};

    let rbac = Arc::new(Rbac::new());
    rbac.add_role("admin", vec![Permission::Admin]);
    rbac.add_role("reader", vec![Permission::Read]);
    rbac.add_role("writer", vec![Permission::Read, Permission::Write]);
    // MEMG-04: operator-declared namespace-scoped roles (tenant isolation).
    // Registered in addition to the built-ins; a config entry that collides
    // with a built-in name is ignored (no silent privilege change).
    for (name, role_cfg) in &state.rbac_config.roles {
        if matches!(name.as_str(), "admin" | "reader" | "writer") {
            tracing::warn!(
                role = %name,
                "rbac.roles entry shadows a built-in role — ignored"
            );
            continue;
        }
        let mut permissions: Vec<Permission> = role_cfg
            .namespace_read
            .iter()
            .map(|ns| Permission::NamespaceRead(ns.clone()))
            .collect();
        permissions.extend(
            role_cfg
                .namespace_write
                .iter()
                .map(|ns| Permission::NamespaceWrite(ns.clone())),
        );
        // FIND-301: explicit delete grants; roles without them keep deleting
        // through NamespaceWrite (compatibility fallback in
        // `Rbac::can_access_namespace`).
        permissions.extend(
            role_cfg
                .namespace_delete
                .iter()
                .map(|ns| Permission::NamespaceDelete(ns.clone())),
        );
        rbac.add_role(name, permissions);
    }
    let auth_state = AuthState::new(
        state.api_key.as_ref().map(|k| k.to_string()),
        state.alt_api_key.as_ref().map(|k| k.to_string()),
        state.jwt_secret.as_ref().map(|k| k.to_string()),
        state.allow_insecure,
        state.rbac_config.clone(),
        rbac,
        &state.trusted_proxies,
        Some(state.storage.clone()),
        state.db.audit_logger(),
    );

    let public = Router::new()
        .route("/health", get(super::handlers::health_check))
        .route("/_admin/config", get(super::handlers::admin_config));

    // Interactive routes: cap at REQUEST_TIMEOUT so a stuck handler can't hold
    // the connection indefinitely (DoS protection).
    //
    // FIND-305: sharing management routes are merged BEFORE the auth layer so
    // they sit behind the same authentication (their own admin gate runs as a
    // route_layer inside it).
    let sharing = Router::new()
        .route("/api/v2/sharing/assets", post(sharing_share_asset))
        .route("/api/v2/sharing/members", post(sharing_add_member))
        .route(
            "/api/v2/sharing/members/revoke",
            post(sharing_revoke_member),
        )
        .route("/api/v2/sharing/grants", post(sharing_grant))
        .route("/api/v2/sharing/grants/revoke", post(sharing_revoke))
        .route("/api/v2/sharing/access", post(sharing_check_access))
        .route_layer(middleware::from_fn(sharing_admin_middleware));

    let protected = Router::new()
        .route("/api/v2/query", post(super::handlers::execute_query))
        .route("/api/v2/health", get(super::handlers::health_v2))
        .route(
            "/api/v2/records",
            post(super::handlers::records_put).delete(super::handlers::records_delete_by_filter),
        )
        .route(
            "/api/v2/records/batch",
            post(super::handlers::records_put_batch),
        )
        .route(
            "/api/v2/records/merge",
            post(super::handlers::records_merge),
        )
        .route(
            "/api/v2/records/{ns}/{key}",
            get(super::handlers::records_get).delete(super::handlers::records_delete),
        )
        .route(
            "/api/v2/records/{ns}/{key}/versions",
            get(super::handlers::records_versions),
        )
        .route(
            "/api/v2/records/{ns}/{key}/quarantine",
            post(super::handlers::records_quarantine),
        )
        .route("/api/v2/list", get(super::handlers::records_list))
        .route("/api/v2/search", post(super::handlers::records_search))
        .route(
            "/api/v2/autocomplete",
            get(super::handlers::iql_autocomplete),
        )
        .route("/api/v2/audit", get(super::handlers::audit_events))
        .route("/api/v2/graph/bfs", post(super::handlers::graph_bfs))
        .route("/api/v2/graph/dfs", post(super::handlers::graph_dfs))
        .route("/api/v2/graph/degree", post(super::handlers::graph_degree))
        .route(
            "/api/v2/graph/centrality",
            post(super::handlers::graph_centrality),
        )
        .route(
            "/api/v2/graph/pagerank",
            post(super::handlers::graph_pagerank),
        )
        .route("/api/v2/graph/v2/bfs", post(super::handlers::graph_v2_bfs))
        .route("/api/v2/graph/v2/dfs", post(super::handlers::graph_v2_dfs))
        .route(
            "/api/v2/graph/v2/degree",
            post(super::handlers::graph_v2_degree),
        )
        .route(
            "/api/v2/maintenance/expired-records",
            delete(super::handlers::maintenance_purge),
        )
        .route(
            "/api/v2/maintenance/compactions",
            post(super::handlers::maintenance_compact),
        )
        .route(
            "/api/v2/maintenance/flushes",
            post(super::handlers::maintenance_flush),
        )
        .route(
            "/api/v2/threads",
            get(super::handlers::threads_list).post(super::handlers::threads_create),
        )
        .route(
            "/api/v2/threads/{id}/messages",
            post(super::handlers::threads_send_message),
        )
        .route(
            "/api/v2/threads/{id}",
            get(super::handlers::threads_get).delete(super::handlers::threads_delete),
        )
        .route(
            "/api/v2/conversations",
            post(super::handlers::conversation_add),
        )
        .route(
            "/api/v2/skills",
            get(super::handlers::skill_listing).post(super::handlers::skill_create),
        )
        .route(
            "/api/v2/skills/{skill_id}",
            put(super::handlers::skill_update)
                .patch(super::handlers::skill_patch)
                .delete(super::handlers::skill_delete),
        )
        .route("/api/v2/snapshots", get(super::handlers::snapshots_list))
        .route(
            "/api/v2/snapshots/{name}",
            post(super::handlers::snapshots_create),
        )
        .route("/metrics", get(super::handlers::metrics_endpoint))
        .route("/api/v2/metrics", get(super::handlers::metrics_v2))
        .merge(sharing)
        // FIND-305: per-asset sharing gate for `User` identities (no-op for
        // `Transport`/`Service`, which carry no principal). Inside the auth
        // layer so `AuthIdentity` is already resolved.
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            record_access_middleware,
        ))
        .layer(middleware::from_fn(super::middleware::auth_middleware))
        .layer(tower_http::timeout::TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ));

    // Long-running bulk/maintenance routes: a generous ceiling (rather than the
    // interactive timeout above) so legitimate large imports/exports/index
    // rebuilds aren't killed mid-flight. Still bounded against a wedged op.
    let long_running = Router::new()
        .route("/api/v2/export", post(super::handlers::export_v2))
        .route("/api/v2/import", post(super::handlers::import_v2))
        .route(
            "/api/v2/maintenance/index-rebuilds",
            post(super::handlers::maintenance_rebuild_index),
        )
        // R11: MCP-backed code indexing. The pipeline is injected by the host
        // (`ServerHooks::code_index`); the route topology stays here so the
        // OpenAPI parity gate covers it.
        .route("/api/v2/code/index", post(super::handlers::code_index))
        .layer(middleware::from_fn(super::middleware::auth_middleware))
        .layer(tower_http::timeout::TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            LONG_REQUEST_TIMEOUT,
        ));

    let protected = protected.merge(long_running);

    let protected = if rpm > 0 {
        let period_ms = rate_limit_period_ms(rpm);
        // REST-01: full burst without auth (local web console), conservative
        // burst with auth (AUD-021 fail-closed posture).
        let burst_size =
            rate_limit_burst(rpm, state.api_key.is_some() || state.jwt_secret.is_some());

        // AUD-021: fail-closed. Should the governor config ever fail to build,
        // refuse to start rather than serving requests without a rate limit.
        // (The previous fall branch left `protected` unthrottled — fail-open.)
        // INVARIANT (B2b, cat. (b)): `rpm > 0` implies `burst_size >= 1` and
        // `period_ms >= 1` (see `rate_limit_burst` + guards above), so
        // `finish()` is infallible; the `expect` is an intentional fail-closed
        // startup assert, and this fn returns `Router` (no `Result` to `?` into).
        let gc = GovernorConfigBuilder::default()
            .per_millisecond(period_ms)
            .burst_size(burst_size)
            .key_extractor(SmartIpKeyExtractor)
            .finish()
            .expect("governor config must build: period_ms and burst_size are >= 1 for rpm > 0");
        protected.layer(GovernorLayer::new(gc).error_handler(rate_limit_error_response))
    } else {
        protected
    };

    let router = Router::new().merge(public).merge(protected);

    // CORS goes outermost so preflight OPTIONS are answered before auth.
    let router = match cors_layer(allowed_origins) {
        Some(cors) => router.layer(cors),
        None => router,
    };

    router
        .layer(DefaultBodyLimit::max(1_000_000))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            super::middleware::circuit_breaker_middleware,
        ))
        .layer(middleware::from_fn(
            super::middleware::request_metrics_middleware,
        ))
        .layer(Extension(auth_state))
        // R11: always present (None included) so the code-index handler's
        // `Extension<Option<CodeIndexFn>>` extractor never fails.
        .layer(Extension(code_index))
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .with_state(state)
}

/// Mount the Vanta Studio dashboard at `/dashboard`.
///
/// With `dir`, serves static files via [`tower_http::services::ServeDir`] with
/// an SPA fallback: routes **without** a file extension (deep links) get
/// `index.html`, while real asset misses still 404. Without `dir`, `/dashboard`
/// returns a 404 with a hint telling the user to pass `--dashboard-dir` (WEB-03).
///
/// Mounted here (after `app_with_cors`) on purpose: it stays **outside** the
/// auth middleware, so `/dashboard` is public on loopback (D12) even when
/// `require_auth` guards `/api/v2/*`.
pub fn mount_dashboard(router: Router, dir: Option<&std::path::Path>) -> Router {
    match dir {
        Some(dir) => {
            let index = dir.join("index.html");
            let fallback = tower::service_fn(move |req: axum::http::Request<axum::body::Body>| {
                let index = index.clone();
                async move {
                    // Asset miss (path has an extension) is a real 404 — never
                    // swallow it with index.html (SPA fallback is for deep links).
                    if std::path::Path::new(req.uri().path()).extension().is_some() {
                        return Ok::<_, std::convert::Infallible>(
                            (axum::http::StatusCode::NOT_FOUND, "Not found").into_response(),
                        );
                    }
                    let body = match tokio::fs::read(&index).await {
                        Ok(bytes) => ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], bytes)
                            .into_response(),
                        Err(_) => (
                            axum::http::StatusCode::NOT_FOUND,
                            format!("index.html not found in dashboard dir: {}", index.display()),
                        )
                            .into_response(),
                    };
                    Ok::<_, std::convert::Infallible>(body)
                }
            });
            router.nest_service(
                "/dashboard",
                tower_http::services::ServeDir::new(dir).fallback(fallback),
            )
        }
        None => router
            .route("/dashboard", get(super::handlers::dashboard_disabled))
            .route(
                "/dashboard/{*path}",
                get(super::handlers::dashboard_disabled),
            ),
    }
}

// ── FIND-305: sharing management surface + per-asset access gate ───────────
//
// Zone note: the management handlers and the per-asset gate live here (route
// topology owner) instead of `handlers.rs` / `middleware.rs`, which belong to
// other lanes of the same wave. They reuse `run_db_op`, `problem_response` and
// the auth extensions without editing those files.

/// Max bytes buffered to inspect a body for record-level access: the router's
/// `DefaultBodyLimit` (1 MB) plus headroom, so a body the handler accepts is
/// never rejected by this gate (same bound as the namespace gate).
const RECORD_BODY_READ_LIMIT: usize = 1_100_000;

/// Max bytes buffered to post-filter a search **response**. Responses are our
/// own output (trusted) but can be large: a page of `top_k` records with
/// payloads up to the 1 MB write limit. 64 MB covers realistic pages; past it
/// the request fails closed with a 500 instead of leaking unfiltered hits
/// (upgrade path: streaming filter).
const SEARCH_RESPONSE_READ_LIMIT: usize = 64 * 1024 * 1024;

/// Parse the wire `visibility` string into the SDK enum.
fn parse_visibility(value: &str) -> Option<Visibility> {
    match value {
        "private" => Some(Visibility::Private),
        "team" => Some(Visibility::Team),
        "restricted" => Some(Visibility::Restricted),
        "agent" => Some(Visibility::Agent),
        "task" => Some(Visibility::Task),
        _ => None,
    }
}

/// Parse the wire `role` string into the SDK enum.
fn parse_team_role(value: &str) -> Option<TeamRole> {
    match value {
        "admin" => Some(TeamRole::Admin),
        "member" => Some(TeamRole::Member),
        "reviewer" => Some(TeamRole::Reviewer),
        _ => None,
    }
}

/// Parse the wire `action` string into the SDK enum.
fn parse_action(value: &str) -> Option<Action> {
    match value {
        "read" => Some(Action::Read),
        "write" => Some(Action::Write),
        "assign" => Some(Action::Assign),
        "share" => Some(Action::Share),
        "use" => Some(Action::Use),
        _ => None,
    }
}

/// Parse the wire subject pair into the SDK enum.
fn parse_subject(subject_type: &str, subject_id: &str) -> Option<Subject> {
    match subject_type {
        "user" => Some(Subject::User(subject_id.to_string())),
        "team_role" => parse_team_role(subject_id).map(Subject::TeamRole),
        "agent" => Some(Subject::Agent(subject_id.to_string())),
        _ => None,
    }
}

/// `POST /api/v2/sharing/assets` — share (or update) an asset's metadata.
pub async fn sharing_share_asset(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<SharingAssetRequest>,
) -> Response {
    let Some(visibility) = parse_visibility(&req.visibility) else {
        return bad_request_response(format!("unknown visibility '{}'", req.visibility));
    };
    let (namespace, asset_id, owner, team) =
        (req.namespace, req.asset_id, req.owner_user_id, req.team_id);
    match super::handlers::run_db_op(&state, move |db| {
        db.share_asset(ShareAssetInput {
            namespace: &namespace,
            asset_id: &asset_id,
            owner_user_id: &owner,
            team_id: &team,
            visibility,
        })
    })
    .await
    {
        Ok(entity) => Json(entity).into_response(),
        Err(resp) => resp,
    }
}

/// `POST /api/v2/sharing/members` — add (or re-activate) a team membership.
pub async fn sharing_add_member(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<SharingMemberRequest>,
) -> Response {
    let Some(role) = parse_team_role(&req.role) else {
        return bad_request_response(format!("unknown role '{}'", req.role));
    };
    let (namespace, team_id, user_id) = (req.namespace, req.team_id, req.user_id);
    match super::handlers::run_db_op(&state, move |db| {
        db.add_team_member(TeamMemberInput {
            namespace: &namespace,
            team_id: &team_id,
            user_id: &user_id,
            role,
        })
    })
    .await
    {
        Ok(entity) => Json(entity).into_response(),
        Err(resp) => resp,
    }
}

/// `POST /api/v2/sharing/members/revoke` — revoke a team membership.
pub async fn sharing_revoke_member(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<SharingMemberRevokeRequest>,
) -> Response {
    let (namespace, team_id, user_id) = (req.namespace, req.team_id, req.user_id);
    match super::handlers::run_db_op(&state, move |db| {
        db.revoke_team_member(&namespace, &team_id, &user_id)
    })
    .await
    {
        Ok(removed) => Json(serde_json::json!({ "revoked": removed })).into_response(),
        Err(resp) => resp,
    }
}

/// `POST /api/v2/sharing/grants` — grant an action on an asset to a subject.
pub async fn sharing_grant(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<SharingGrantRequest>,
) -> Response {
    let Some(subject) = parse_subject(&req.subject_type, &req.subject_id) else {
        return bad_request_response(format!(
            "unknown subject '{}:{}'",
            req.subject_type, req.subject_id
        ));
    };
    let Some(action) = parse_action(&req.action) else {
        return bad_request_response(format!("unknown action '{}'", req.action));
    };
    let (namespace, asset_id) = (req.namespace, req.asset_id);
    match super::handlers::run_db_op(&state, move |db| {
        db.grant_access(GrantInput {
            namespace: &namespace,
            asset_id: &asset_id,
            subject,
            action,
        })
    })
    .await
    {
        Ok(entity) => Json(entity).into_response(),
        Err(resp) => resp,
    }
}

/// `POST /api/v2/sharing/grants/revoke` — revoke a grant (future access only).
pub async fn sharing_revoke(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<SharingGrantRequest>,
) -> Response {
    let Some(subject) = parse_subject(&req.subject_type, &req.subject_id) else {
        return bad_request_response(format!(
            "unknown subject '{}:{}'",
            req.subject_type, req.subject_id
        ));
    };
    let Some(action) = parse_action(&req.action) else {
        return bad_request_response(format!("unknown action '{}'", req.action));
    };
    let (namespace, asset_id) = (req.namespace, req.asset_id);
    match super::handlers::run_db_op(&state, move |db| {
        db.revoke_access(GrantInput {
            namespace: &namespace,
            asset_id: &asset_id,
            subject,
            action,
        })
    })
    .await
    {
        Ok(removed) => Json(serde_json::json!({ "revoked": removed })).into_response(),
        Err(resp) => resp,
    }
}

/// `POST /api/v2/sharing/access` — evaluate the checker chain for one
/// principal/asset/action and return the decision as data.
pub async fn sharing_check_access(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<SharingAccessRequest>,
) -> Response {
    let Some(action) = parse_action(&req.action) else {
        return bad_request_response(format!("unknown action '{}'", req.action));
    };
    let (namespace, user_id, asset_id, agent_id) =
        (req.namespace, req.user_id, req.asset_id, req.agent_id);
    match super::handlers::run_db_op(&state, move |db| {
        db.check_access(AccessQuery {
            namespace: &namespace,
            user_id: &user_id,
            asset_id: &asset_id,
            action,
            agent_id: agent_id.as_deref(),
        })
    })
    .await
    {
        Ok(decision) => Json(serde_json::json!({
            "allowed": decision.allowed,
            "reason": decision.reason,
        }))
        .into_response(),
        Err(resp) => resp,
    }
}

/// Admin gate for `/api/v2/sharing/*`: the management surface is only
/// reachable with an admin principal ([`sharing_admin_allowed`]). Denials are
/// audited (metadata only) and answered with a generic 403.
async fn sharing_admin_middleware(req: Request, next: Next) -> Response {
    let auth = req.extensions().get::<AuthState>().cloned();
    let identity = req.extensions().get::<AuthIdentity>().cloned();
    let bearer = bearer_token(&req);
    let allowed = auth
        .as_ref()
        .is_some_and(|auth| sharing_admin_allowed(identity.as_ref(), auth, bearer.as_deref()));
    if !allowed {
        if let Some(auth) = &auth {
            audit_auth(
                auth,
                AuditEvent::auth(
                    "sharing",
                    "sharing",
                    "manage",
                    "denied",
                    Some("admin_required".into()),
                ),
            );
        }
        return problem_response(
            StatusCode::FORBIDDEN,
            "Forbidden: sharing management requires an admin principal",
        );
    }
    next.run(req).await
}

/// Bearer token of the request, if any (never logged).
fn bearer_token(req: &Request) -> Option<String> {
    req.headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_string)
}

/// Per-record sharing gate for the record read/write/search surfaces
/// (FIND-305).
///
/// Policy (documented; ADR pending):
/// - only `AuthIdentity::User` is gated: `Transport`/`Service` carry no
///   principal and keep the pre-existing HTTP contract (the RBAC namespace
///   gate still applies to them, unchanged);
/// - a system admin bypasses, mirroring `Permission::Admin` in the RBAC;
/// - `GET /api/v2/records/{ns}/{key}` evaluates `Read`;
///   `POST /api/v2/records{,/batch,/merge}` evaluates `Write` on every body
///   target (all-or-nothing, no partial write); `POST /api/v2/search`
///   post-filters each hit by `Read` (cursor positions keep referring to the
///   unfiltered ranking);
/// - an explicit deny on an available asset → generic 403 (no existence
///   oracle); `asset_not_available` and unshareable ids pass
///   ([`crate::sdk::PermDecision::permits_bulk_read`]).
///
/// Other record routes (`/versions`, `/quarantine`, delete) are not gated in
/// this slice (declared scope).
async fn record_access_middleware(
    State(state): State<Arc<ServerState>>,
    mut req: Request,
    next: Next,
) -> Response {
    let identity = req.extensions().get::<AuthIdentity>().cloned();
    let Some(AuthIdentity::User {
        user_id,
        is_system_admin,
    }) = identity
    else {
        return next.run(req).await;
    };
    if is_system_admin {
        return next.run(req).await;
    }
    let path = req.uri().path().to_string();
    let method = req.method().clone();
    let auth = req.extensions().get::<AuthState>().cloned();

    // GET/HEAD /api/v2/records/{ns}/{key} → Read (HEAD is axum's auto
    // companion of the GET route; it must not become a status oracle).
    if method == Method::GET || method == Method::HEAD {
        if let Some((ns, key)) = record_path_target(&mut req, &state).await {
            return match asset_gate(&state, &ns, &user_id, &key, Action::Read).await {
                Ok(None) => next.run(req).await,
                Ok(Some(reason)) => {
                    audit_asset_denial(auth.as_ref(), &ns, &user_id, &key, "read", &reason);
                    forbidden_asset()
                }
                Err(resp) => resp,
            };
        }
    }

    // POST /api/v2/records{,/batch,/merge} → Write on every body target. The
    // body is buffered and restored so the handler still receives it. Batch
    // and merge are the same write path as a single put: leaving them open
    // would be a bypass of this gate, not a smaller scope.
    if method == Method::POST
        && matches!(
            path.as_str(),
            "/api/v2/records" | "/api/v2/records/batch" | "/api/v2/records/merge"
        )
    {
        if let Ok(Some(body)) = buffer_json_body(&mut req).await {
            for (ns, key) in write_targets(&path, &body) {
                match asset_gate(&state, &ns, &user_id, &key, Action::Write).await {
                    Ok(None) => {}
                    Ok(Some(reason)) => {
                        audit_asset_denial(auth.as_ref(), &ns, &user_id, &key, "write", &reason);
                        return forbidden_asset();
                    }
                    Err(resp) => return resp,
                }
            }
        }
        // Invalid/absent fields: the handler owns the 400/422.
        return next.run(req).await;
    }

    // POST /api/v2/search → post-filter the page by Read.
    if method == Method::POST && path == "/api/v2/search" {
        let res = next.run(req).await;
        return filter_search_page(&state, &user_id, auth.as_ref(), res).await;
    }

    next.run(req).await
}

/// `(ns, key)` of `GET /api/v2/records/{ns}/{key}` exactly as the handler's
/// `Path` extractor will see them, or `None` for any other records path.
///
/// Uses axum's own extractor instead of re-decoding the URI: a second decoder
/// is a second source of truth (`simple_url_decode` is a *query-param* decoder
/// — it maps `+` to space and decodes Latin-1 bytes, while `Path` leaves `+`
/// untouched and decodes UTF-8), and any divergence would check a different
/// asset than the one served (P2-01 finding).
async fn record_path_target(
    req: &mut Request,
    state: &Arc<ServerState>,
) -> Option<(String, String)> {
    let rest = req.uri().path().strip_prefix("/api/v2/records/")?;
    // Collection actions (`batch`, `merge`) and sub-resources (`.../versions`,
    // `.../quarantine`) carry a different segment count.
    if rest.split('/').count() != 2 {
        return None;
    }
    let placeholder = Request::new(axum::body::Body::empty());
    let (mut parts, body) = std::mem::replace(req, placeholder).into_parts();
    let extracted =
        axum::extract::Path::<(String, String)>::from_request_parts(&mut parts, state).await;
    *req = Request::from_parts(parts, body);
    extracted.ok().map(|axum::extract::Path(target)| target)
}

/// One record's checker verdict, off the async runtime.
///
/// `Ok(None)` = keep (allowed, unshared or unshareable id) ·
/// `Ok(Some(reason))` = explicit deny on an available asset ·
/// `Err(response)` = infrastructure error, mapped like any handler error.
async fn asset_gate(
    state: &ServerState,
    ns: &str,
    user_id: &str,
    asset_id: &str,
    action: Action,
) -> Result<Option<String>, Response> {
    // R-2 (server-mcp): engine work runs under a pool permit in
    // `spawn_blocking`. The permit is released before the handler runs, so the
    // handler's own acquire cannot deadlock against this one.
    let _permit = match state.pool.acquire().await {
        Ok(permit) => permit,
        Err(e) => return Err(crate::server::errors::pool_error_response(e)),
    };
    let db = state.db.clone();
    let (ns, user_id, asset_id) = (ns.to_string(), user_id.to_string(), asset_id.to_string());
    match tokio::task::spawn_blocking(move || record_verdict(&db, &ns, &user_id, &asset_id, action))
        .await
    {
        Ok(Ok(verdict)) => Ok(verdict),
        Ok(Err(e)) => Err(crate::server::errors::response(&e)),
        Err(join) => Err(crate::server::errors::panic_error_response(&join)),
    }
}

/// Sync checker call for one record:
/// `Ok(None)` = keep · `Ok(Some(reason))` = explicit deny · `Err` = infra.
fn record_verdict(
    db: &Embedded,
    ns: &str,
    user_id: &str,
    asset_id: &str,
    action: Action,
) -> crate::error::Result<Option<String>> {
    match db.check_access(AccessQuery {
        namespace: ns,
        user_id,
        asset_id,
        action,
        agent_id: None,
    }) {
        Ok(decision) if decision.permits_bulk_read() => Ok(None),
        Ok(decision) => Ok(Some(decision.reason)),
        // Unshareable id (charset boundary, v1): "not shared", never a deny.
        Err(crate::Error::Validation { .. }) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Post-filter a search page so a `User` caller never receives a record the
/// sharing checker denies. One blocking hop evaluates the whole page.
async fn filter_search_page(
    state: &ServerState,
    user_id: &str,
    auth: Option<&AuthState>,
    res: Response,
) -> Response {
    if !res.status().is_success() {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, SEARCH_RESPONSE_READ_LIMIT).await else {
        return problem_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "search response could not be read",
        );
    };
    let Ok(mut value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return Response::from_parts(parts, axum::body::Body::from(bytes));
    };
    let Some(records) = value
        .get_mut("records")
        .and_then(serde_json::Value::as_array_mut)
    else {
        return Response::from_parts(parts, axum::body::Body::from(bytes));
    };
    // Targets aligned positionally with `records`; `None` = not a record hit
    // (kept: the gate must not reshape a response it does not understand).
    let targets: Vec<Option<(String, String)>> = records
        .iter()
        .map(|hit| {
            let rec = hit.get("record")?;
            Some((
                rec.get("namespace")?.as_str()?.to_string(),
                rec.get("key")?.as_str()?.to_string(),
            ))
        })
        .collect();
    let db = state.db.clone();
    let user = user_id.to_string();
    let checker_user = user.clone();
    // R-2 (server-mcp): the whole-page check is engine work — bound it with a
    // pool permit like the handlers do (this runs after the handler released
    // its own, so it cannot deadlock).
    let _permit = match state.pool.acquire().await {
        Ok(permit) => permit,
        Err(e) => return crate::server::errors::pool_error_response(e),
    };
    let Ok(verdicts) = tokio::task::spawn_blocking(move || {
        targets
            .into_iter()
            .map(|target| match target {
                Some((ns, key)) => {
                    let verdict = record_verdict(&db, &ns, &checker_user, &key, Action::Read);
                    Some((ns, key, verdict))
                }
                None => None,
            })
            .collect::<Vec<_>>()
    })
    .await
    else {
        return problem_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "sharing check failed to run",
        );
    };
    let mut kept = Vec::with_capacity(records.len());
    for (hit, verdict) in std::mem::take(records).into_iter().zip(verdicts) {
        let Some((ns, key, verdict)) = verdict else {
            kept.push(hit);
            continue;
        };
        match verdict {
            Ok(None) => kept.push(hit),
            Ok(Some(reason)) => {
                audit_asset_denial(auth, &ns, &user, &key, "search", &reason);
            }
            // Infra error: drop the hit (never leak on an unevaluated ACL).
            Err(e) => tracing::warn!(
                namespace = %ns,
                key = %key,
                error = %e,
                "search hit dropped: sharing check failed"
            ),
        }
    }
    *records = kept;

    let Ok(new_bytes) = serde_json::to_vec(&value) else {
        return Response::from_parts(parts, axum::body::Body::from(bytes));
    };
    parts.headers.remove(header::CONTENT_LENGTH);
    if let Ok(len) = HeaderValue::from_str(&new_bytes.len().to_string()) {
        parts.headers.insert(header::CONTENT_LENGTH, len);
    }
    Response::from_parts(parts, axum::body::Body::from(new_bytes))
}

/// Read the request body as JSON and **restore** it for the handler.
///
/// `Ok(Some(value))` = parsed body · `Ok(None)` = empty or non-JSON body (the
/// handler owns the rejection) · `Err(response)` = oversized body.
async fn buffer_json_body(req: &mut Request) -> Result<Option<serde_json::Value>, Response> {
    let placeholder = Request::new(axum::body::Body::empty());
    let (parts, body) = std::mem::replace(req, placeholder).into_parts();
    let Ok(bytes) = axum::body::to_bytes(body, RECORD_BODY_READ_LIMIT).await else {
        return Err(problem_response(
            StatusCode::PAYLOAD_TOO_LARGE,
            "request body too large to enforce sharing access",
        ));
    };
    let value = serde_json::from_slice(&bytes).ok();
    *req = Request::from_parts(parts, axum::body::Body::from(bytes));
    Ok(value)
}

/// First non-blank string field of a JSON object, **untrimmed**.
///
/// Entity keys are raw: a padded namespace is a legal key, so trimming here
/// would check a different asset than the handler reads/writes. Blank values
/// yield `None` (the handler rejects them).
fn json_str(value: &serde_json::Value, field: &str) -> Option<String> {
    value
        .get(field)
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

/// `(namespace, key)` write targets of a body: the record itself for
/// `/records` and `/records/merge`, every item for `/records/batch`. Items
/// missing either field are left to the handler's own validation.
fn write_targets(path: &str, body: &serde_json::Value) -> Vec<(String, String)> {
    let items: Vec<&serde_json::Value> = if path == "/api/v2/records/batch" {
        body.as_array()
            .map(|items| items.iter().collect())
            .unwrap_or_default()
    } else {
        vec![body]
    };
    items
        .into_iter()
        .filter_map(|item| Some((json_str(item, "namespace")?, json_str(item, "key")?)))
        .collect()
}

/// Generic 403 for a denied record: the checker reason goes to the audit log
/// only, never to the caller (no existence oracle).
fn forbidden_asset() -> Response {
    problem_response(
        StatusCode::FORBIDDEN,
        "Forbidden: insufficient sharing permissions for this record",
    )
}

/// Audit a sharing denial (metadata only: namespace, record key, principal,
/// action, checker reason; never a token or payload).
fn audit_asset_denial(
    auth: Option<&AuthState>,
    ns: &str,
    user_id: &str,
    key: &str,
    action: &str,
    reason: &str,
) {
    let Some(auth) = auth else {
        return;
    };
    audit_auth(
        auth,
        AuditEvent::auth(
            "sharing",
            ns,
            key,
            "denied",
            Some(format!("user={user_id};action={action};reason={reason}")),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, RbacConfig};
    use crate::entity::{EntityStore, EntityWrite};
    use crate::node::FieldValue;
    use crate::sdk::{
        Embedded, MemoryInput, ShareAssetInput, TeamMemberInput, TeamRole, Visibility,
    };
    use crate::server::state::{AUTH_ENTITY_NS, USER_KEY_HEADER};
    use crate::storage::{BackendKind, StorageEngine};
    use axum::body::Body;
    use std::collections::HashMap;
    use std::time::Duration;
    use tower::ServiceExt;

    #[test]
    fn rate_limit_period_ms_is_sane() {
        assert_eq!(rate_limit_period_ms(1), 60_000);
        assert_eq!(rate_limit_period_ms(60), 1_000);
        assert_eq!(rate_limit_period_ms(60_000), 1);
        assert_eq!(rate_limit_period_ms(100_000), 1); // floor
    }

    #[test]
    fn rate_limit_burst_dev_mode_full() {
        // No auth → full rpm as burst
        assert_eq!(rate_limit_burst(100, false), 100);
        assert_eq!(rate_limit_burst(10, false), 10);
        assert_eq!(rate_limit_burst(1, false), 1);
    }

    #[test]
    fn rate_limit_burst_auth_mode_conservative() {
        // With auth → rpm/10, floor 1
        assert_eq!(rate_limit_burst(100, true), 10);
        assert_eq!(rate_limit_burst(50, true), 5);
        assert_eq!(rate_limit_burst(9, true), 1); // floor
        assert_eq!(rate_limit_burst(1, true), 1);
    }

    #[test]
    fn cors_layer_none_when_empty() {
        assert!(cors_layer(&[]).is_none());
        assert!(cors_layer(&["".to_string()]).is_none());
    }

    #[test]
    fn cors_layer_blank_origin_mixed_with_valid_keeps_layer() {
        // Sibling of cors_layer_none_when_empty (FIND-54): blanks are dropped
        // before building headers, but a valid origin alongside still enables CORS.
        let layer = cors_layer(&["".to_string(), "http://localhost:3000".to_string()]);
        assert!(layer.is_some());
    }

    #[test]
    fn cors_layer_some_when_valid() {
        let layer = cors_layer(&["http://localhost:3000".to_string()]);
        assert!(layer.is_some());
    }

    #[test]
    fn cors_layer_skips_invalid_origin() {
        let layer = cors_layer(&["not-a-url".to_string(), "http://valid.com".to_string()]);
        assert!(layer.is_some());
    }

    // ── FIND-305: sharing surface over the real router ──

    fn test_storage() -> Arc<StorageEngine> {
        let config = Config {
            backend_kind: BackendKind::InMemory,
            ..Config::default()
        };
        Arc::new(StorageEngine::open_with_config(":memory:", Some(config)).expect("open engine"))
    }

    /// Server state mirroring the production constructor (same shape the
    /// integration tests build): in-memory storage, optional Bearer, optional
    /// Bearer→role map for the RBAC gate.
    fn test_state(
        storage: Arc<StorageEngine>,
        api_key: Option<&str>,
        token_role_map: &[(&str, &str)],
    ) -> Arc<ServerState> {
        let db = Embedded::from_engine(storage.clone());
        Arc::new(ServerState {
            storage,
            db,
            circuit_breaker: Arc::new(crate::circuit_breaker::CircuitBreaker::new(
                100,
                Duration::from_secs(30),
            )),
            pool: Arc::new(crate::connection_pool::ConnectionPool::new(
                4,
                Duration::from_millis(100),
            )),
            api_key: api_key.map(Arc::from),
            alt_api_key: None,
            jwt_secret: None,
            rbac_config: RbacConfig {
                token_role_map: token_role_map
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect::<HashMap<_, _>>(),
                ..RbacConfig::default()
            },
            trusted_proxies: Vec::new(),
            allow_insecure: true,
            conversation_trigger: None,
            activity_tracker: Arc::new(crate::server::self_healing::ActivityTracker::new()),
        })
    }

    /// Seed a `user` entity so the L3 header resolves (same shape a producer
    /// writes; `user_type` decides the system-admin bit).
    fn seed_user(storage: &StorageEngine, user_id: &str, user_key: &str, user_type: &str) {
        let fields = [
            ("user_key", user_key),
            ("user_type", user_type),
            ("status", "active"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), FieldValue::String(v.to_string())))
        .collect();
        EntityStore::new(storage)
            .set(EntityWrite {
                namespace: AUTH_ENTITY_NS,
                collection: "user",
                id: user_id,
                fields,
            })
            .expect("seed user");
    }

    async fn send(
        router: Router,
        request: axum::http::Request<Body>,
    ) -> (StatusCode, serde_json::Value) {
        let res = router.oneshot(request).await.expect("router is infallible");
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), 2_000_000)
            .await
            .expect("body");
        let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, json)
    }

    fn get_req(path: &str, headers: &[(&str, &str)]) -> axum::http::Request<Body> {
        let mut builder = axum::http::Request::builder().method("GET").uri(path);
        for (k, v) in headers {
            builder = builder.header(*k, *v);
        }
        builder.body(Body::empty()).expect("request")
    }

    fn post_req(path: &str, headers: &[(&str, &str)], body: &str) -> axum::http::Request<Body> {
        let mut builder = axum::http::Request::builder()
            .method("POST")
            .uri(path)
            .header(header::CONTENT_TYPE, "application/json");
        for (k, v) in headers {
            builder = builder.header(*k, *v);
        }
        builder.body(Body::from(body.to_string())).expect("request")
    }

    const SHARE_BODY: &str = r#"{"namespace":"acme","asset_id":"doc-1","owner_user_id":"usr-a","team_id":"core","visibility":"team"}"#;

    #[tokio::test]
    async fn sharing_management_is_admin_gated() {
        let body = SHARE_BODY;
        // `writer` passes the coarse RBAC write check but not the admin gate.
        let writer = app(
            test_state(test_storage(), Some("sk-test"), &[("sk-test", "writer")]),
            0,
        );
        let (status, _) = send(
            writer,
            post_req(
                "/api/v2/sharing/assets",
                &[("authorization", "Bearer sk-test")],
                body,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        // `admin` role (Permission::Admin) is the management-plane gate.
        let admin = app(
            test_state(test_storage(), Some("sk-test"), &[("sk-test", "admin")]),
            0,
        );
        let (status, json) = send(
            admin,
            post_req(
                "/api/v2/sharing/assets",
                &[("authorization", "Bearer sk-test")],
                body,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{json}");
        assert_eq!(json["id"], "doc-1");
    }

    #[tokio::test]
    async fn sharing_management_works_in_dev_insecure_mode() {
        // No credentials + allow_insecure: the auth middleware serves the
        // request unauthenticated and the gate keeps the local console usable.
        let router = app(test_state(test_storage(), None, &[]), 0);
        let (status, json) =
            send(router, post_req("/api/v2/sharing/assets", &[], SHARE_BODY)).await;
        assert_eq!(status, StatusCode::OK, "{json}");
        assert_eq!(json["id"], "doc-1");
    }

    #[tokio::test]
    async fn sharing_access_endpoint_returns_the_checker_decision() {
        let state = test_state(test_storage(), None, &[]);
        state
            .db
            .share_asset(ShareAssetInput {
                namespace: "acme",
                asset_id: "doc-1",
                owner_user_id: "usr-a",
                team_id: "core",
                visibility: Visibility::Team,
            })
            .expect("share");
        state
            .db
            .add_team_member(TeamMemberInput {
                namespace: "acme",
                team_id: "core",
                user_id: "usr-b",
                role: TeamRole::Member,
            })
            .expect("member");
        let router = app(state, 0);

        let (status, json) = send(
            router,
            post_req(
                "/api/v2/sharing/access",
                &[],
                r#"{"namespace":"acme","user_id":"usr-b","asset_id":"doc-1","action":"read"}"#,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["allowed"], true);
        assert_eq!(json["reason"], "role_default:member");
    }

    /// Share `asset` inside `ns` (the SDK op the endpoint wraps).
    fn share(db: &Embedded, ns: &str, asset: &str, owner: &str, visibility: Visibility) {
        db.share_asset(ShareAssetInput {
            namespace: ns,
            asset_id: asset,
            owner_user_id: owner,
            team_id: "core",
            visibility,
        })
        .expect("share");
    }

    /// Storage seeded with a regular user (`uk-abc` → `usr-1`) and a system
    /// admin (`uk-admin` → `usr-admin`).
    fn storage_with_users() -> Arc<StorageEngine> {
        let storage = test_storage();
        seed_user(&storage, "usr-1", "uk-abc", "user");
        seed_user(&storage, "usr-admin", "uk-admin", "system_admin");
        storage
    }

    fn user_headers() -> [(&'static str, &'static str); 2] {
        [
            ("authorization", "Bearer sk-test"),
            (USER_KEY_HEADER, "uk-abc"),
        ]
    }

    #[tokio::test]
    async fn record_get_is_gated_for_user_identities() {
        let state = test_state(storage_with_users(), Some("sk-test"), &[]);
        let db = state.db.clone();
        db.put(MemoryInput::new("team", "granted", "hello"))
            .expect("put");
        db.put(MemoryInput::new("team", "denied", "hello"))
            .expect("put");
        db.put(MemoryInput::new("team", "unshared", "hello"))
            .expect("put");
        share(&db, "team", "granted", "usr-1", Visibility::Team);
        share(&db, "team", "denied", "usr-2", Visibility::Private);
        let router = app(state, 0);

        // Owner → allow.
        let (status, _) = send(
            router.clone(),
            get_req("/api/v2/records/team/granted", &user_headers()),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        // Shared but denied → 403 (the gate, not a 404 oracle).
        let (status, _) = send(
            router.clone(),
            get_req("/api/v2/records/team/denied", &user_headers()),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        // Never shared → asset_not_available is "not shared", record stays readable.
        let (status, _) = send(
            router.clone(),
            get_req("/api/v2/records/team/unshared", &user_headers()),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        // Transport (no principal) keeps the pre-existing contract.
        let (status, _) = send(
            router.clone(),
            get_req(
                "/api/v2/records/team/denied",
                &[("authorization", "Bearer sk-test")],
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        // System admin bypasses the asset gate.
        let (status, _) = send(
            router,
            get_req(
                "/api/v2/records/team/denied",
                &[
                    ("authorization", "Bearer sk-test"),
                    (USER_KEY_HEADER, "uk-admin"),
                ],
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    /// The gate must decode the path exactly like the handler's `Path`
    /// extractor: `+` is literal in a path (not a space) and non-ASCII arrives
    /// percent-encoded as UTF-8. A second decoder with different semantics
    /// would check one asset and serve another (P2-01 finding).
    #[tokio::test]
    async fn record_get_gate_decodes_like_the_handler() {
        let state = test_state(storage_with_users(), Some("sk-test"), &[]);
        let db = state.db.clone();
        for key in ["a+b", "café"] {
            db.put(MemoryInput::new("team", key, "hello")).expect("put");
            share(&db, "team", key, "usr-2", Visibility::Private);
        }
        let router = app(state, 0);

        for path in ["/api/v2/records/team/a+b", "/api/v2/records/team/caf%C3%A9"] {
            let (status, _) = send(router.clone(), get_req(path, &user_headers())).await;
            assert_eq!(
                status,
                StatusCode::FORBIDDEN,
                "{path}: the gate must check the same key the handler serves"
            );
        }
    }

    #[tokio::test]
    async fn record_put_is_gated_for_user_identities() {
        let state = test_state(storage_with_users(), Some("sk-test"), &[]);
        let db = state.db.clone();
        share(&db, "team", "locked", "usr-2", Visibility::Restricted);
        let router = app(state, 0);

        // Existing asset, no grant → 403 and nothing written.
        let (status, _) = send(
            router.clone(),
            post_req(
                "/api/v2/records",
                &user_headers(),
                r#"{"namespace":"team","key":"locked","payload":"x","metadata":{},"vector":null,"ttl_ms":null}"#,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            db.get("team", "locked").expect("get").map(|r| r.payload),
            None,
            "a denied write must not reach the store"
        );

        // Unshared key → the put goes through (body restored intact).
        let (status, _) = send(
            router.clone(),
            post_req(
                "/api/v2/records",
                &user_headers(),
                r#"{"namespace":"team","key":"free","payload":"x","metadata":{},"vector":null,"ttl_ms":null}"#,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);

        // The batch write path is gated too (same write, no bypass): one
        // denied target denies the whole batch before anything is written.
        let (status, _) = send(
            router,
            post_req(
                "/api/v2/records/batch",
                &user_headers(),
                r#"[{"namespace":"team","key":"free2","payload":"x","metadata":{},"vector":null,"ttl_ms":null},{"namespace":"team","key":"locked","payload":"x","metadata":{},"vector":null,"ttl_ms":null}]"#,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            db.get("team", "free2").expect("get").map(|r| r.payload),
            None,
            "all-or-nothing: the allowed sibling must not be written either"
        );
    }

    #[tokio::test]
    async fn record_search_post_filters_denied_hits() {
        let state = test_state(storage_with_users(), Some("sk-test"), &[]);
        let db = state.db.clone();
        db.put(MemoryInput {
            vector: Some(vec![1.0, 0.0]),
            ..MemoryInput::new("team", "visible", "hello world")
        })
        .expect("put");
        db.put(MemoryInput {
            vector: Some(vec![1.0, 0.0]),
            ..MemoryInput::new("team", "hidden", "hello world")
        })
        .expect("put");
        share(&db, "team", "hidden", "usr-2", Visibility::Private);
        let router = app(state, 0);
        let body = r#"{"namespace":"team","query_vector":[1.0,0.0],"filters":{},"text_query":null,"top_k":10,"distance_metric":"Cosine","explain":false}"#;

        let (status, json) = send(
            router.clone(),
            post_req("/api/v2/search", &user_headers(), body),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{json}");
        let keys: Vec<&str> = json["records"]
            .as_array()
            .map(|hits| {
                hits.iter()
                    .filter_map(|h| h["record"]["key"].as_str())
                    .collect()
            })
            .unwrap_or_default();
        assert!(keys.contains(&"visible"), "{keys:?}");
        assert!(
            !keys.contains(&"hidden"),
            "denied hit must be filtered out: {keys:?}"
        );

        // Transport keeps the unfiltered page.
        let (_, json) = send(
            router,
            post_req(
                "/api/v2/search",
                &[("authorization", "Bearer sk-test")],
                body,
            ),
        )
        .await;
        let keys: Vec<&str> = json["records"]
            .as_array()
            .map(|hits| {
                hits.iter()
                    .filter_map(|h| h["record"]["key"].as_str())
                    .collect()
            })
            .unwrap_or_default();
        assert!(
            keys.contains(&"visible") && keys.contains(&"hidden"),
            "{keys:?}"
        );
    }

    #[test]
    fn write_targets_reads_single_batch_and_merge_bodies() {
        let single = serde_json::json!({"namespace":"a","key":"k"});
        assert_eq!(
            write_targets("/api/v2/records", &single),
            vec![("a".to_string(), "k".to_string())]
        );
        let batch = serde_json::json!([
            {"namespace":"a","key":"k1"},
            {"namespace":"b","key":"k2"},
            {"namespace":"c"},
        ]);
        assert_eq!(
            write_targets("/api/v2/records/batch", &batch),
            vec![
                ("a".to_string(), "k1".to_string()),
                ("b".to_string(), "k2".to_string())
            ],
            "items missing a target are left to the handler"
        );
        assert_eq!(
            write_targets("/api/v2/records/merge", &single),
            vec![("a".to_string(), "k".to_string())]
        );
        // Raw values, never trimmed: a padded namespace is a legal entity key
        // and the gate must check exactly what the handler uses.
        let padded = serde_json::json!({"namespace":" team ","key":"k"});
        assert_eq!(
            write_targets("/api/v2/records", &padded),
            vec![(" team ".to_string(), "k".to_string())]
        );
        assert!(write_targets(
            "/api/v2/records",
            &serde_json::json!({"namespace":"  ","key":"k"})
        )
        .is_empty());
    }

    #[test]
    fn sharing_parsers_reject_unknown_wire_values() {
        assert_eq!(parse_visibility("team"), Some(Visibility::Team));
        assert_eq!(parse_visibility("nope"), None);
        assert_eq!(parse_team_role("reviewer"), Some(TeamRole::Reviewer));
        assert_eq!(parse_team_role("owner"), None);
        assert_eq!(parse_action("read"), Some(Action::Read));
        assert_eq!(parse_action("destroy"), None);
        assert_eq!(
            parse_subject("user", "usr-1"),
            Some(Subject::User("usr-1".into()))
        );
        assert_eq!(
            parse_subject("team_role", "admin"),
            Some(Subject::TeamRole(TeamRole::Admin))
        );
        assert_eq!(parse_subject("team_role", "owner"), None);
        assert_eq!(
            parse_subject("agent", "agt-9"),
            Some(Subject::Agent("agt-9".into()))
        );
        assert_eq!(parse_subject("robot", "r2"), None);
    }
}
