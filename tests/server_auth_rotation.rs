// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! SRV-04 — Zero-downtime API key rotation (integration test).
//!
//! Validates the contract that two `Bearer` tokens (the primary and the
//! alternative API key) are accepted simultaneously while both are configured,
//! and that after promoting `alt_api_key` to `api_key` the old token is
//! rejected. Pattern from Qdrant v1.17 `alt_api_key`.
//!
//! AAA: arrange an in-memory `ServerState` with the relevant `api_key` /
//! `alt_api_key` combination, act by issuing an HTTP GET against
//! `/api/v2/health` with a Bearer header, assert the status code matches
//! expectation.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use vantadb::circuit_breaker::CircuitBreaker;
use vantadb::cli_server::{app, ServerState};
use vantadb::config::{Config, RbacConfig};
use vantadb::connection_pool::ConnectionPool;
use vantadb::sdk::Embedded;
use vantadb::storage::{BackendKind, StorageEngine};

const OLD_KEY: &str = "sk-old-primary-aaaaaaaa";
const NEW_KEY: &str = "sk-new-primary-bbbbbbbb";
/// FIND-304: a credential that is neither `api_key` nor `alt_api_key` — it
/// only exists in `token_role_map`.
const THIRD_KEY: &str = "sk-third-credential-cccc";

fn in_memory_storage() -> Arc<StorageEngine> {
    let config = Config {
        backend_kind: BackendKind::InMemory,
        ..Default::default()
    };
    Arc::new(StorageEngine::open_with_config(":memory:", Some(config)).expect("open engine"))
}

fn server_state(
    storage: Arc<StorageEngine>,
    api_key: Option<&str>,
    alt_api_key: Option<&str>,
    rbac: RbacConfig,
) -> Arc<ServerState> {
    let db = Embedded::from_engine(storage.clone());
    Arc::new(ServerState {
        storage,
        db,
        circuit_breaker: Arc::new(CircuitBreaker::new(100, Duration::from_secs(30))),
        pool: Arc::new(ConnectionPool::new(4, Duration::from_millis(100))),
        api_key: api_key.map(Arc::from),
        alt_api_key: alt_api_key.map(Arc::from),
        jwt_secret: None,
        rbac_config: rbac,
        trusted_proxies: Vec::new(),
        allow_insecure: true,
        conversation_trigger: None,
        activity_tracker: Arc::new(vantadb::cli_server::ActivityTracker::new()),
    })
}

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

async fn http_get(addr: SocketAddr, path: &str, bearer: &str) -> u16 {
    http_get_with_body(addr, path, bearer).await.0
}

/// Same request as [`http_get`], returning `(status, body)` so a test can
/// compare the full 401 response (no oracle between rejection reasons).
async fn http_get_with_body(addr: SocketAddr, path: &str, bearer: &str) -> (u16, String) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {bearer}\r\nConnection: close\r\n\r\n"
    );
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    let status = response
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let body = response
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or_default()
        .to_string();
    (status, body)
}

#[tokio::test]
async fn rotation_old_and_new_active_simultaneously() {
    // Rotation window: both keys configured → both Bearers must reach the
    // protected route. This is the heart of zero-downtime key rotation.
    let state = server_state(
        in_memory_storage(),
        Some(OLD_KEY),
        Some(NEW_KEY),
        RbacConfig::default(),
    );
    let addr = spawn(state).await;

    let s_old = http_get(addr, "/api/v2/health", OLD_KEY).await;
    let s_new = http_get(addr, "/api/v2/health", NEW_KEY).await;

    assert_eq!(
        s_old, 200,
        "primary (old) key must still pass while alt is set"
    );
    assert_eq!(
        s_new, 200,
        "alt (new) key must pass during the rotation window"
    );
}

#[tokio::test]
async fn rotation_promote_alt_to_primary_revokes_old() {
    // After rotation: alt_api_key is removed, only api_key (new value) configured
    // → old token must be rejected with 401, new token must pass.
    let state = server_state(
        in_memory_storage(),
        Some(NEW_KEY),
        None,
        RbacConfig::default(),
    );
    let addr = spawn(state).await;

    let s_old = http_get(addr, "/api/v2/health", OLD_KEY).await;
    let s_new = http_get(addr, "/api/v2/health", NEW_KEY).await;

    assert_eq!(
        s_old, 401,
        "old key must be rejected after rotation completes"
    );
    assert_eq!(
        s_new, 200,
        "new (now-primary) key must pass after promotion"
    );
}

/// FIND-304: `token_role_map` is a source of credentials, not only of roles.
/// A third Bearer (neither `api_key` nor `alt_api_key`) authenticates at L1
/// and its mapped role (`reader`, global `Permission::Read`) authorizes the
/// protected health route.
#[tokio::test]
async fn rotation_third_credential_from_token_role_map_authenticates() {
    let mut token_role_map = HashMap::new();
    token_role_map.insert(THIRD_KEY.to_string(), "reader".to_string());
    let state = server_state(
        in_memory_storage(),
        Some(OLD_KEY),
        None,
        RbacConfig {
            token_role_map,
            roles: HashMap::new(),
        },
    );
    let addr = spawn(state).await;

    let s = http_get(addr, "/api/v2/health", THIRD_KEY).await;
    assert_eq!(
        s, 200,
        "a token declared only in token_role_map must authenticate like a primary/alt key"
    );
}

/// FIND-304 (fail-closed, FIND-1044): a token that is neither primary/alt nor
/// in the map gets the same generic 401 as a near-miss of a configured one —
/// the response must not be an oracle for which check failed.
#[tokio::test]
async fn rotation_unconfigured_token_stays_generic_401() {
    let mut token_role_map = HashMap::new();
    token_role_map.insert(THIRD_KEY.to_string(), "reader".to_string());
    let state = server_state(
        in_memory_storage(),
        Some(OLD_KEY),
        None,
        RbacConfig {
            token_role_map,
            roles: HashMap::new(),
        },
    );
    let addr = spawn(state).await;

    let unknown = http_get_with_body(addr, "/api/v2/health", "sk-not-configured-zzzz").await;
    let near_miss = http_get_with_body(addr, "/api/v2/health", "sk-third-credential-cccX").await;

    assert_eq!(unknown.0, 401, "unknown token must be rejected");
    assert_eq!(near_miss.0, 401, "near-miss token must be rejected");
    assert_eq!(
        unknown.1, near_miss.1,
        "both rejections must share the same generic body (no oracle)"
    );
    assert!(
        !unknown.1.contains(THIRD_KEY),
        "the response must never echo a configured credential"
    );
}

/// FIND-304: a non-empty `token_role_map` counts as configured auth, so the
/// FIND-1044 `--allow-insecure` shortcut does NOT apply: with no
/// `api_key`/`jwt_secret` but a mapped credential, an invalid Bearer is still
/// rejected (fail closed), while the mapped one authenticates.
#[tokio::test]
async fn rotation_token_role_map_disables_insecure_shortcut() {
    let mut token_role_map = HashMap::new();
    token_role_map.insert(THIRD_KEY.to_string(), "reader".to_string());
    let state = server_state(
        in_memory_storage(),
        None,
        None,
        RbacConfig {
            token_role_map,
            roles: HashMap::new(),
        },
    );
    let addr = spawn(state).await;

    assert_eq!(
        http_get(addr, "/api/v2/health", THIRD_KEY).await,
        200,
        "a mapped credential must authenticate on its own"
    );
    assert_eq!(
        http_get(addr, "/api/v2/health", "sk-wrong-token").await,
        401,
        "an invalid Bearer must be rejected even with allow_insecure once a credential exists"
    );
}
