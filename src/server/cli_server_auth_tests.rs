//! Dedicated 3-layer auth tests (D19, MEM-05).
//!
//! Pattern AAA: arrange → act → assert. Same in-memory engine setup as
//! `src/entity/tests.rs`; seeds `user` entities through `EntityStore` the way
//! a producer would, then asserts the L1 (Bearer) / L2 (service-id) / L3
//! (user-key) chain end-to-end over real HTTP plus unit tests for identity
//! resolution.

use crate::audit::AuditLogger;
use crate::circuit_breaker::CircuitBreaker;
use crate::config::{Config, RbacConfig};
use crate::connection_pool::ConnectionPool;
use crate::entity::EntityStore;
use crate::entity::EntityWrite;
use crate::node::FieldValue;
use crate::rbac::Rbac;
use crate::sdk::Embedded;
use crate::server::middleware::resolve_identity;
use crate::server::router::app;
use crate::server::state::{
    resolve_user_key, AuthIdentity, AuthState, ServerState, AUTH_ENTITY_NS, SERVICE_ID_HEADER,
    USER_KEY_HEADER,
};
use crate::storage::{BackendKind, StorageEngine};
use axum::http::{header, StatusCode};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

fn fields(pairs: &[(&str, &str)]) -> HashMap<String, FieldValue> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), FieldValue::String(v.to_string())))
        .collect()
}

fn in_memory_storage(audit_log_path: Option<std::path::PathBuf>) -> Arc<StorageEngine> {
    let config = Config {
        backend_kind: BackendKind::InMemory,
        audit_log_path,
        ..Default::default()
    };
    Arc::new(StorageEngine::open_with_config(":memory:", Some(config)).expect("open engine"))
}

fn seed_user(store: &EntityStore<'_>, user_id: &str, user_key: &str, user_type: &str) {
    store
        .set(EntityWrite {
            namespace: "default",
            collection: "user",
            id: user_id,
            fields: fields(&[
                ("user_key", user_key),
                ("user_type", user_type),
                ("status", "active"),
            ]),
        })
        .expect("seed user");
}

fn auth_state(
    api_key: Option<String>,
    storage: Option<Arc<StorageEngine>>,
    audit: Option<Arc<AuditLogger>>,
) -> AuthState {
    AuthState::new(
        api_key,
        None,  // alt_api_key
        None,  // jwt_secret
        false, // allow_insecure (irrelevant to resolve_identity)
        RbacConfig::default(),
        Arc::new(Rbac::new()),
        &[],
        storage,
        audit,
    )
}

fn get_request(path: &str, headers: &[(&str, &str)]) -> axum::extract::Request {
    let mut builder = axum::http::Request::builder()
        .method("GET")
        .uri(path)
        .header(header::AUTHORIZATION, "Bearer sk-test");
    for (k, v) in headers {
        builder = builder.header(*k, *v);
    }
    builder
        .body(axum::body::Body::empty())
        .expect("build request")
}

// ── Unit: resolve_user_key (L3 resolution core) ──

#[test]
fn resolve_user_key_finds_user_by_key() {
    let storage = in_memory_storage(None);
    let store = EntityStore::new(storage.as_ref());
    seed_user(&store, "usr-1", "uk-abc", "user");

    let (user_id, is_admin) = resolve_user_key(&store, AUTH_ENTITY_NS, "uk-abc")
        .expect("resolve")
        .expect("found");
    assert_eq!(user_id, "usr-1");
    assert!(!is_admin);
}

#[test]
fn resolve_user_key_detects_system_admin() {
    let storage = in_memory_storage(None);
    let store = EntityStore::new(storage.as_ref());
    seed_user(&store, "usr-9", "uk-admin", "system_admin");

    let (_, is_admin) = resolve_user_key(&store, AUTH_ENTITY_NS, "uk-admin")
        .expect("resolve")
        .expect("found");
    assert!(is_admin);
}

#[test]
fn resolve_user_key_missing_or_wrong_returns_none() {
    let storage = in_memory_storage(None);
    let store = EntityStore::new(storage.as_ref());
    seed_user(&store, "usr-1", "uk-abc", "user");

    assert!(resolve_user_key(&store, AUTH_ENTITY_NS, "uk-xyz")
        .expect("resolve")
        .is_none());
    assert!(
        resolve_user_key(&store, AUTH_ENTITY_NS, "uk-ABC")
            .expect("resolve")
            .is_none(),
        "user_key match must be case-sensitive"
    );
}

// ── Unit: resolve_identity (L2/L3 header resolution) ──

#[test]
fn resolve_identity_l3_user_key_wins() {
    let storage = in_memory_storage(None);
    let store = EntityStore::new(storage.as_ref());
    seed_user(&store, "usr-7", "uk-7", "user");
    let auth = auth_state(Some("sk-test".into()), Some(storage), None);

    let identity = resolve_identity(
        &get_request(
            "/api/v2/health",
            &[(USER_KEY_HEADER, "uk-7"), (SERVICE_ID_HEADER, "svc-1")],
        ),
        &auth,
    )
    .expect("resolve");
    assert_eq!(
        identity,
        AuthIdentity::User {
            user_id: "usr-7".into(),
            is_system_admin: false
        }
    );
}

#[test]
fn resolve_identity_unregistered_service_id_fails_closed() {
    // FIND-1044: no service registry exists, so a declared service id must
    // never mint an identity (anyone with the shared Bearer could impersonate
    // any service). It fails closed exactly like an unknown user key.
    let auth = auth_state(Some("sk-test".into()), None, None);
    let err = resolve_identity(
        &get_request("/api/v2/health", &[(SERVICE_ID_HEADER, "svc-1")]),
        &auth,
    )
    .unwrap_err();
    assert_eq!(err.0, StatusCode::UNAUTHORIZED);
    assert_eq!(err.1, "unregistered_service_id");
}

#[test]
fn resolve_identity_transport_when_no_headers() {
    let auth = auth_state(Some("sk-test".into()), None, None);
    let identity = resolve_identity(&get_request("/api/v2/health", &[]), &auth).expect("resolve");
    assert_eq!(identity, AuthIdentity::Transport);
}

#[test]
fn resolve_identity_l3_unknown_key_fails_closed() {
    let storage = in_memory_storage(None);
    let store = EntityStore::new(storage.as_ref());
    seed_user(&store, "usr-1", "uk-abc", "user");
    let auth = auth_state(Some("sk-test".into()), Some(storage), None);

    let err = resolve_identity(
        &get_request("/api/v2/health", &[(USER_KEY_HEADER, "uk-nope")]),
        &auth,
    )
    .unwrap_err();
    assert_eq!(err.0, StatusCode::UNAUTHORIZED);
    assert_eq!(err.1, "invalid_user_key");
}

#[test]
fn resolve_identity_l3_without_storage_fails_closed() {
    let auth = auth_state(Some("sk-test".into()), None, None);
    let err = resolve_identity(
        &get_request("/api/v2/health", &[(USER_KEY_HEADER, "uk-abc")]),
        &auth,
    )
    .unwrap_err();
    assert_eq!(err.0, StatusCode::UNAUTHORIZED);
}

// ── Integration: 3-layer auth over HTTP ──

/// Spawn the full app on an ephemeral port; returns its address.
async fn spawn(state: Arc<ServerState>) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(
            listener,
            app(state, 0).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    addr
}

async fn http_get(addr: SocketAddr, path: &str, headers: &[(&str, &str)]) -> (u16, String) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let mut request = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\n");
    for (k, v) in headers {
        request.push_str(&format!("{k}: {v}\r\n"));
    }
    request.push_str("Connection: close\r\n\r\n");

    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();

    let status = response
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (status, response)
}

fn server_state(storage: Arc<StorageEngine>, api_key: Option<&str>) -> Arc<ServerState> {
    // Dev default for the pre-FIND-1044 tests: no credentials means the
    // middleware's explicit dev override is on. Fail-closed cases go through
    // `server_state_with_auth(..., allow_insecure: false)`.
    server_state_with_auth(storage, api_key, None, true)
}

fn server_state_with_auth(
    storage: Arc<StorageEngine>,
    api_key: Option<&str>,
    jwt_secret: Option<&str>,
    allow_insecure: bool,
) -> Arc<ServerState> {
    let db = Embedded::from_engine(storage.clone());
    Arc::new(ServerState {
        storage,
        db,
        circuit_breaker: Arc::new(CircuitBreaker::new(5, Duration::from_secs(30))),
        pool: Arc::new(ConnectionPool::new(4, Duration::from_millis(100))),
        api_key: api_key.map(Arc::from),
        alt_api_key: None,
        jwt_secret: jwt_secret.map(Arc::from),
        rbac_config: RbacConfig::default(),
        trusted_proxies: Vec::new(),
        allow_insecure,
        conversation_trigger: None,
        activity_tracker: Arc::new(crate::server::self_healing::ActivityTracker::new()),
    })
}

fn server_state_with_alt_rbac(
    storage: Arc<StorageEngine>,
    api_key: Option<&str>,
    alt_api_key: Option<&str>,
    rbac_config: RbacConfig,
) -> Arc<ServerState> {
    let db = Embedded::from_engine(storage.clone());
    Arc::new(ServerState {
        storage,
        db,
        circuit_breaker: Arc::new(CircuitBreaker::new(5, Duration::from_secs(30))),
        pool: Arc::new(ConnectionPool::new(4, Duration::from_millis(100))),
        api_key: api_key.map(Arc::from),
        alt_api_key: alt_api_key.map(Arc::from),
        jwt_secret: None,
        rbac_config,
        trusted_proxies: Vec::new(),
        allow_insecure: true,
        conversation_trigger: None,
        activity_tracker: Arc::new(crate::server::self_healing::ActivityTracker::new()),
    })
}

#[tokio::test]
async fn auth_l1_accepts_valid_token() {
    let state = server_state(in_memory_storage(None), Some("sk-test"));
    let addr = spawn(state).await;
    let (status, _) = http_get(
        addr,
        "/api/v2/health",
        &[(header::AUTHORIZATION.as_str(), "Bearer sk-test")],
    )
    .await;
    assert_eq!(status, 200, "valid Bearer must reach the protected route");
}

#[tokio::test]
async fn auth_l1_rejects_missing_token() {
    let state = server_state(in_memory_storage(None), Some("sk-test"));
    let addr = spawn(state).await;
    let (status, body) = http_get(addr, "/api/v2/health", &[]).await;
    assert_eq!(status, 401, "missing Bearer must be rejected: {body}");
}

#[tokio::test]
async fn auth_l1_rejects_wrong_token() {
    let state = server_state(in_memory_storage(None), Some("sk-test"));
    let addr = spawn(state).await;
    let (status, body) = http_get(
        addr,
        "/api/v2/health",
        &[(header::AUTHORIZATION.as_str(), "Bearer nope")],
    )
    .await;
    assert_eq!(status, 401, "wrong Bearer must be rejected: {body}");
}

// ── FIND-1044: credential matrix and fail-closed default ──

/// No `api_key` and no `jwt_secret`: nothing can authenticate, so the
/// middleware must fail closed (401) instead of serving the request.
#[tokio::test]
async fn auth_no_credentials_fails_closed_with_401() {
    let state = server_state_with_auth(in_memory_storage(None), None, None, false);
    let addr = spawn(state).await;

    let (status, body) = http_get(addr, "/api/v2/health", &[]).await;
    assert_eq!(status, 401, "no credentials must be rejected: {body}");

    // A Bearer the server cannot validate must not pass either.
    let (status, body) = http_get(
        addr,
        "/api/v2/health",
        &[(header::AUTHORIZATION.as_str(), "Bearer anything")],
    )
    .await;
    assert_eq!(status, 401, "unverifiable Bearer must be rejected: {body}");
}

/// The explicit dev override keeps the server usable locally.
#[tokio::test]
async fn auth_no_credentials_with_insecure_flag_serves() {
    let state = server_state_with_auth(in_memory_storage(None), None, None, true);
    let addr = spawn(state).await;
    let (status, body) = http_get(addr, "/api/v2/health", &[]).await;
    assert_eq!(status, 200, "dev-insecure must serve: {body}");
}

/// `/health` is liveness: it stays public even when auth is fail-closed.
#[tokio::test]
async fn auth_health_stays_public_when_fail_closed() {
    let state = server_state_with_auth(in_memory_storage(None), None, None, false);
    let addr = spawn(state).await;
    let (status, _) = http_get(addr, "/health", &[]).await;
    assert_eq!(status, 200, "/health must never require credentials");
}

/// JWT configured alone (no API key) still enforces Bearer auth (FIND-346).
#[tokio::test]
async fn auth_jwt_only_enforces_bearer() {
    let state = server_state_with_auth(in_memory_storage(None), None, Some(SRV06_SECRET), false);
    let addr = spawn(state).await;

    let token = mint_srv06_jwt("svc-jwt", 3600, SRV06_SECRET);
    let (status, body) = http_get(
        addr,
        "/api/v2/health",
        &[(header::AUTHORIZATION.as_str(), &format!("Bearer {token}"))],
    )
    .await;
    assert_eq!(status, 200, "valid JWT alone must pass: {body}");

    let (status, body) = http_get(addr, "/api/v2/health", &[]).await;
    assert_eq!(status, 401, "missing Bearer must be rejected: {body}");

    let (status, body) = http_get(
        addr,
        "/api/v2/health",
        &[(header::AUTHORIZATION.as_str(), "Bearer sk-not-configured")],
    )
    .await;
    assert_eq!(
        status, 401,
        "an API-key-shaped Bearer is not accepted when no api_key is configured: {body}"
    );
}

/// Both credentials configured: either one authorizes.
#[tokio::test]
async fn auth_api_key_and_jwt_accept_either_credential() {
    let state = server_state_with_auth(
        in_memory_storage(None),
        Some("sk-test"),
        Some(SRV06_SECRET),
        false,
    );
    let addr = spawn(state).await;
    let token = mint_srv06_jwt("svc-jwt", 3600, SRV06_SECRET);

    for bearer in ["sk-test".to_string(), token] {
        let (status, body) = http_get(
            addr,
            "/api/v2/health",
            &[(header::AUTHORIZATION.as_str(), &format!("Bearer {bearer}"))],
        )
        .await;
        assert_eq!(status, 200, "either credential must pass: {body}");
    }

    let (status, body) = http_get(
        addr,
        "/api/v2/health",
        &[(header::AUTHORIZATION.as_str(), "Bearer wrong")],
    )
    .await;
    assert_eq!(status, 401, "an unknown Bearer must be rejected: {body}");
}

#[tokio::test]
async fn auth_l2_service_id_is_rejected_without_registry() {
    // FIND-1044: `Service` identity requires a configured registry; with none,
    // the header is rejected (401) instead of being trusted. Updated from
    // `auth_l2_service_id_grants_admin`, which pinned the vulnerable behavior.
    let state = server_state(in_memory_storage(None), Some("sk-test"));
    let addr = spawn(state).await;
    let (status, body) = http_get(
        addr,
        "/api/v2/health",
        &[
            (header::AUTHORIZATION.as_str(), "Bearer sk-test"),
            (SERVICE_ID_HEADER, "svc-1"),
        ],
    )
    .await;
    assert_eq!(
        status, 401,
        "Bearer + unregistered service-id must be rejected: {body}"
    );
}

#[tokio::test]
async fn auth_l3_user_key_accepts_known_user() {
    let storage = in_memory_storage(None);
    seed_user(
        &EntityStore::new(storage.as_ref()),
        "usr-1",
        "uk-abc",
        "user",
    );
    let state = server_state(storage, Some("sk-test"));
    let addr = spawn(state).await;
    let (status, body) = http_get(
        addr,
        "/api/v2/health",
        &[
            (header::AUTHORIZATION.as_str(), "Bearer sk-test"),
            (USER_KEY_HEADER, "uk-abc"),
        ],
    )
    .await;
    assert_eq!(status, 200, "Bearer + known user-key must pass: {body}");
}

#[tokio::test]
async fn auth_l3_user_key_rejects_unknown_user() {
    let storage = in_memory_storage(None);
    seed_user(
        &EntityStore::new(storage.as_ref()),
        "usr-1",
        "uk-abc",
        "user",
    );
    let state = server_state(storage, Some("sk-test"));
    let addr = spawn(state).await;
    let (status, body) = http_get(
        addr,
        "/api/v2/health",
        &[
            (header::AUTHORIZATION.as_str(), "Bearer sk-test"),
            (USER_KEY_HEADER, "uk-nope"),
        ],
    )
    .await;
    assert_eq!(status, 401, "unknown user-key must be rejected: {body}");
}

#[tokio::test]
async fn auth_l3_precedes_service_id() {
    let storage = in_memory_storage(None);
    seed_user(
        &EntityStore::new(storage.as_ref()),
        "usr-1",
        "uk-abc",
        "user",
    );
    let state = server_state(storage, Some("sk-test"));
    let addr = spawn(state).await;
    let (status, body) = http_get(
        addr,
        "/api/v2/health",
        &[
            (header::AUTHORIZATION.as_str(), "Bearer sk-test"),
            (USER_KEY_HEADER, "uk-nope"),
            (SERVICE_ID_HEADER, "svc-1"),
        ],
    )
    .await;
    assert_eq!(
        status, 401,
        "user-key resolution must win over service-id (fail closed): {body}"
    );
}

#[tokio::test]
async fn auth_events_recorded_in_audit_log() {
    // FIND-750: the audit file lives inside a `TempDir` so the log disappears even
    // when an assertion panics. The guard is the first local → it drops last, and
    // the log is read below while it is still alive.
    let tmp = tempfile::tempdir().expect("tempdir");
    let audit_path = tmp.path().join("audit.jsonl");

    let storage = in_memory_storage(Some(audit_path.clone()));
    seed_user(
        &EntityStore::new(storage.as_ref()),
        "usr-1",
        "uk-abc",
        "user",
    );
    let state = server_state(storage, Some("sk-test"));
    let addr = spawn(state).await;

    // 1) L1 failure → auth_l1 err invalid_token
    let (status, _) = http_get(
        addr,
        "/api/v2/health",
        &[(header::AUTHORIZATION.as_str(), "Bearer nope")],
    )
    .await;
    assert_eq!(status, 401);

    // 2) L3 success → auth_l3 ok with user id
    let (status, _) = http_get(
        addr,
        "/api/v2/health",
        &[
            (header::AUTHORIZATION.as_str(), "Bearer sk-test"),
            (USER_KEY_HEADER, "uk-abc"),
        ],
    )
    .await;
    assert_eq!(status, 200);

    let log = std::fs::read_to_string(&audit_path).expect("audit log written");
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 2, "expected 2 auth events, got: {log}");
    assert!(
        log.contains(r#""op":"auth_l1""#) && log.contains(r#""outcome":"err""#),
        "auth_l1 failure event expected: {log}"
    );
    assert!(
        log.contains(r#""op":"auth_l3""#)
            && log.contains(r#""outcome":"ok""#)
            && log.contains("usr-1"),
        "auth_l3 success event expected: {log}"
    );
    assert!(
        !log.contains("sk-test") && !log.contains("uk-abc"),
        "secrets must never appear in the audit log: {log}"
    );
}

// ── SRV-04: token_role_map applies to BOTH primary AND alt_api_key ──

const SRV04_PRIMARY: &str = "sk-srv04-primary-aaaa";
const SRV04_ALT: &str = "sk-srv04-alt-key-bbbb";

#[tokio::test]
async fn auth_l1_alt_key_with_rbac_token_role_mapping_passes() {
    // The `token_role_map` is matched against the Bearer presented by the
    // client, NOT against the server-side configured key. Map ONLY the alt
    // key to the pre-registered "reader" role. The auth middleware must
    // accept the alt Bearer (proving alt_api_key is wired) and the
    // token_role_map lookup must run.
    use std::collections::HashMap;
    let mut map = HashMap::new();
    map.insert(SRV04_ALT.to_string(), "reader".to_string());
    let rbac = RbacConfig {
        token_role_map: map,
        ..Default::default()
    };

    let state = server_state_with_alt_rbac(
        in_memory_storage(None),
        Some(SRV04_PRIMARY),
        Some(SRV04_ALT),
        rbac,
    );
    let addr = spawn(state).await;

    // Primary Bearer: matches api_key. No role entry for primary in the
    // map → transport RBAC skips the role check → 200.
    let (s_primary, _) = http_get(
        addr,
        "/api/v2/health",
        &[(
            header::AUTHORIZATION.as_str(),
            &format!("Bearer {SRV04_PRIMARY}"),
        )],
    )
    .await;
    assert_eq!(
        s_primary, 200,
        "primary Bearer must pass L1 with no token_role_map entry"
    );

    // Alt Bearer: matches alt_api_key. token_role_map entry maps to
    // "reader" which is pre-registered with Permission::Read. The
    // /api/v2/health endpoint is NOT a record endpoint, so RBAC falls
    // through to has_permission("reader", &Permission::Read) → true → 200.
    // The 200 (instead of 401) proves alt_api_key is wired; if it were
    // ignored, the alt Bearer would 401 like the test with no key match.
    let (s_alt, _) = http_get(
        addr,
        "/api/v2/health",
        &[(
            header::AUTHORIZATION.as_str(),
            &format!("Bearer {SRV04_ALT}"),
        )],
    )
    .await;
    assert_eq!(
        s_alt, 200,
        "alt Bearer with token_role_map=reader must pass (proves alt_api_key is wired AND map is consulted)"
    );
}

#[tokio::test]
async fn auth_l1_alt_key_unknown_role_in_map_denied() {
    // The flip side: map the alt key to a role name that is NOT
    // pre-registered. has_permission returns false → 403.
    use std::collections::HashMap;
    let mut map = HashMap::new();
    map.insert(
        SRV04_ALT.to_string(),
        "nonexistent_role_in_rbac_registry".to_string(),
    );
    let rbac = RbacConfig {
        token_role_map: map,
        ..Default::default()
    };

    let state = server_state_with_alt_rbac(
        in_memory_storage(None),
        Some(SRV04_PRIMARY),
        Some(SRV04_ALT),
        rbac,
    );
    let addr = spawn(state).await;

    // Alt Bearer with a non-existent role on a record endpoint
    // (RBAC path is taken) → 403.
    let (s_alt, _) = http_get(
        addr,
        "/api/v2/records",
        &[(
            header::AUTHORIZATION.as_str(),
            &format!("Bearer {SRV04_ALT}"),
        )],
    )
    .await;
    assert_eq!(
        s_alt, 403,
        "alt Bearer with unknown role must 403 on a record endpoint"
    );
}

#[tokio::test]
async fn auth_l1_alt_key_unknown_role_falls_through_to_transport() {
    // The other side: a bare L1 transport (no role) reaches the route.
    // Set BOTH keys but only register a role for the primary; alt Bearer
    // has no role entry so the transport-RBAC path is skipped → 200.
    use std::collections::HashMap;
    let mut map = HashMap::new();
    map.insert(SRV04_PRIMARY.to_string(), "admin".to_string());
    let rbac = RbacConfig {
        token_role_map: map,
        ..Default::default()
    };

    let state = server_state_with_alt_rbac(
        in_memory_storage(None),
        Some(SRV04_PRIMARY),
        Some(SRV04_ALT),
        rbac,
    );
    let addr = spawn(state).await;

    // Alt Bearer: matches alt_api_key, no role entry → bare transport → 200.
    let (s_alt, _) = http_get(
        addr,
        "/api/v2/health",
        &[(
            header::AUTHORIZATION.as_str(),
            &format!("Bearer {SRV04_ALT}"),
        )],
    )
    .await;
    assert_eq!(
        s_alt, 200,
        "alt Bearer with no token_role_map entry must fall through to bare transport"
    );
}

// ── SRV-06: HS256 JWT fallback over HTTP (ADR-039) ──

const SRV06_SECRET: &str = "srv06-test-secret-with-32-bytes!!!!";
const SRV06_OTHER_SECRET: &str = "srv06-other-secret-with-32-bytes!!!";

fn mint_srv06_jwt(sub: &str, exp_offset_secs: i64, secret: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs() as i64;
    let claims = crate::server::jwt::Claims {
        sub: sub.to_string(),
        exp: (now + exp_offset_secs).max(0) as u64,
        iat: Some(now.max(0) as u64),
    };
    crate::server::jwt::encode_hs256(&claims, secret)
}

fn server_state_with_jwt(
    storage: Arc<StorageEngine>,
    api_key: Option<&str>,
    jwt_secret: Option<&str>,
) -> Arc<ServerState> {
    // Credentials are always configured in these tests; strict mode keeps the
    // fixture honest about the production default.
    server_state_with_auth(storage, api_key, jwt_secret, false)
}

#[tokio::test]
async fn auth_jwt_accepts_valid_token() {
    let state = server_state_with_jwt(in_memory_storage(None), Some("sk-test"), Some(SRV06_SECRET));
    let addr = spawn(state).await;
    let token = mint_srv06_jwt("svc-jwt", 3600, SRV06_SECRET);
    let (status, _) = http_get(
        addr,
        "/api/v2/health",
        &[(header::AUTHORIZATION.as_str(), &format!("Bearer {token}"))],
    )
    .await;
    assert_eq!(status, 200, "valid JWT must reach the protected route");
}

#[tokio::test]
async fn auth_jwt_rejects_foreign_secret_and_expired() {
    let state = server_state_with_jwt(in_memory_storage(None), Some("sk-test"), Some(SRV06_SECRET));
    let addr = spawn(state).await;
    for token in [
        mint_srv06_jwt("svc-jwt", 3600, SRV06_OTHER_SECRET),
        mint_srv06_jwt("svc-jwt", -60, SRV06_SECRET),
    ] {
        let (status, body) = http_get(
            addr,
            "/api/v2/health",
            &[(header::AUTHORIZATION.as_str(), &format!("Bearer {token}"))],
        )
        .await;
        assert_eq!(status, 401, "bad JWT must 401, body: {body}");
        assert!(
            body.contains("\"error\":\"Unauthorized\""),
            "JWT failure must use the generic 401 body (no oracle), got: {body}"
        );
    }
}

#[tokio::test]
async fn auth_jwt_disabled_without_secret() {
    // No secret configured: a well-formed JWT for any secret is just an
    // unknown Bearer → 401, and the api_key path still works.
    let state = server_state_with_jwt(in_memory_storage(None), Some("sk-test"), None);
    let addr = spawn(state).await;
    let token = mint_srv06_jwt("svc-jwt", 3600, SRV06_SECRET);
    let (s_jwt, _) = http_get(
        addr,
        "/api/v2/health",
        &[(header::AUTHORIZATION.as_str(), &format!("Bearer {token}"))],
    )
    .await;
    assert_eq!(s_jwt, 401, "JWT without configured secret must 401");
    let (s_key, _) = http_get(
        addr,
        "/api/v2/health",
        &[(header::AUTHORIZATION.as_str(), "Bearer sk-test")],
    )
    .await;
    assert_eq!(s_key, 200, "api_key path intact without JWT secret");
}
