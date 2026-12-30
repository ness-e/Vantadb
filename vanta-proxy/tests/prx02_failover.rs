// PRX-02 failover + FIND-1165 retry-safety tests:
// - Idempotent methods (e.g. GET) retry on 429/5xx with jittered backoff; last
//   attempt surfaces verbatim.
// - Non-idempotent methods (POST) do NOT retry on HTTP 429/5xx (avoiding
//   duplicate side effects/billing), but DO retry on pre-send connect errors.
// E2E against the real router / Forwarder with an in-memory engine + mocks.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::http::{HeaderMap, Method};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use vantadb::entity::{EntityStore, EntityWrite};
use vantadb::node::FieldValue;

use vanta_proxy::config::{
    AuthConfig, MemCommandConfig, ProxyConfig, ServerConfig, UpstreamConfig,
};
use vanta_proxy::forward::Forwarder;
use vanta_proxy::server;

const USER_KEY: &str = "sk-test";
const USER_ID: &str = "usr-test";

fn seeded_engine() -> Arc<vantadb::storage::StorageEngine> {
    let config = vantadb::config::Config {
        backend_kind: vantadb::storage::BackendKind::InMemory,
        read_only: false,
        ..vantadb::config::Config::default()
    };
    let engine = vantadb::storage::StorageEngine::open_with_config(":memory:", Some(config))
        .expect("engine");
    let mut fields: HashMap<String, FieldValue> = HashMap::new();
    fields.insert("user_key".into(), FieldValue::String(USER_KEY.to_string()));
    EntityStore::new(&engine)
        .set(EntityWrite {
            namespace: "default",
            collection: "user",
            id: USER_ID,
            fields,
        })
        .expect("seed user");
    for (collection, id) in [("team", "team-1"), ("agent", "agent-1"), ("task", "task-1")] {
        EntityStore::new(&engine)
            .set(EntityWrite {
                namespace: "default",
                collection,
                id,
                fields: HashMap::new(),
            })
            .expect("seed entity");
    }
    Arc::new(engine)
}

fn one(url: &str) -> UpstreamConfig {
    UpstreamConfig {
        url: url.to_string(),
        api_key: String::new(),
        forward_timeout_secs: 600,
        models: Vec::new(),
        retry_post_on_429: false,
    }
}

fn state_for_failover(a: &str, b: &str) -> server::AppState {
    let cfg = ProxyConfig {
        server: ServerConfig::default(),
        upstream: one(a),
        upstreams: vec![one(a), one(b)],
        auth: AuthConfig::default(),
        mem_command: MemCommandConfig::default(),
        writeback: vanta_proxy::config::WritebackConfig::default(),
        cache: Default::default(),
        report: Default::default(),
        cost: Default::default(),
        routing: Default::default(),
        redact: Default::default(),
        context: Default::default(),
        guardrails: Default::default(),
        translate: Default::default(),
        injection: Default::default(),
        envelope: Default::default(),
    };
    server::AppState::from_engine(cfg, seeded_engine()).unwrap()
}

async fn spawn(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}

fn plain_message() -> Value {
    json!({
        "model": "m",
        "max_tokens": 8,
        "messages": [{ "role": "user", "content": "hello" }]
    })
}

async fn post_messages(proxy_url: &str, body: Value) -> reqwest::Response {
    reqwest::Client::new()
        .post(format!("{proxy_url}/agent/space/v1/messages"))
        .header("content-type", "application/json")
        .header("x-vanta-user-key", USER_KEY)
        .header("x-vanta-session", "s-failover")
        .json(&body)
        .send()
        .await
        .unwrap()
}

/// Scripted mock: always answers `status` with `marker` JSON, counting hits.
fn mock(status: u16, marker: &'static str, hits: Arc<AtomicUsize>) -> Router {
    Router::new().route(
        "/v1/messages",
        post(move |body: bytes::Bytes| async move {
            let _ = body;
            hits.fetch_add(1, Ordering::SeqCst);
            (
                axum::http::StatusCode::from_u16(status).unwrap(),
                Json(json!({ "from": marker })),
            )
        }),
    )
}

/// Scripted GET mock: always answers `status` with `marker` JSON, counting hits.
fn mock_get(status: u16, marker: &'static str, hits: Arc<AtomicUsize>) -> Router {
    Router::new().route(
        "/v1/models",
        get(move || async move {
            hits.fetch_add(1, Ordering::SeqCst);
            (
                axum::http::StatusCode::from_u16(status).unwrap(),
                Json(json!({ "from": marker })),
            )
        }),
    )
}

#[tokio::test]
async fn failover_post_429_does_not_retry() {
    let a_hits = Arc::new(AtomicUsize::new(0));
    let b_hits = Arc::new(AtomicUsize::new(0));
    let a = spawn(mock(429, "a", a_hits.clone())).await;
    let b = spawn(mock(200, "b", b_hits.clone())).await;
    let proxy = spawn(server::router(state_for_failover(&a, &b))).await;

    let resp = post_messages(&proxy, plain_message()).await;

    assert_eq!(resp.status().as_u16(), 429);
    assert_eq!(resp.json::<Value>().await.unwrap(), json!({ "from": "a" }));
    assert_eq!(a_hits.load(Ordering::SeqCst), 1, "primary tried once");
    assert_eq!(
        b_hits.load(Ordering::SeqCst),
        0,
        "non-idempotent POST must not retry on 429"
    );
}

#[tokio::test]
async fn failover_post_500_does_not_retry() {
    let a_hits = Arc::new(AtomicUsize::new(0));
    let b_hits = Arc::new(AtomicUsize::new(0));
    let a = spawn(mock(500, "a", a_hits.clone())).await;
    let b = spawn(mock(200, "b", b_hits.clone())).await;
    let proxy = spawn(server::router(state_for_failover(&a, &b))).await;

    let resp = post_messages(&proxy, plain_message()).await;

    assert_eq!(resp.status().as_u16(), 500);
    assert_eq!(a_hits.load(Ordering::SeqCst), 1, "primary tried once");
    assert_eq!(
        b_hits.load(Ordering::SeqCst),
        0,
        "non-idempotent POST must not retry on 5xx"
    );
}

#[tokio::test]
async fn failover_post_connect_error_serves_from_secondary() {
    // Bind and immediately drop a loopback listener so connection is refused
    // pre-send (`is_connect() == true`), which is safe to retry for POST.
    let dead_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dead_addr = dead_listener.local_addr().unwrap();
    drop(dead_listener);
    let dead = format!("http://{dead_addr}");

    let b_hits = Arc::new(AtomicUsize::new(0));
    let b = spawn(mock(200, "b", b_hits.clone())).await;
    let proxy = spawn(server::router(state_for_failover(&dead, &b))).await;

    let resp = post_messages(&proxy, plain_message()).await;
    assert_eq!(resp.status().as_u16(), 200);
    assert_eq!(resp.json::<Value>().await.unwrap(), json!({ "from": "b" }));
    assert_eq!(b_hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn failover_get_429_primary_serves_from_secondary() {
    let a_hits = Arc::new(AtomicUsize::new(0));
    let b_hits = Arc::new(AtomicUsize::new(0));
    let a = spawn(mock_get(429, "a", a_hits.clone())).await;
    let b = spawn(mock_get(200, "b", b_hits.clone())).await;
    let upstreams = vec![one(&a), one(&b)];
    let forwarder = Forwarder::new(&upstreams[0]).unwrap();

    let started = Instant::now();
    let resp = forwarder
        .forward_with_failover(
            &upstreams,
            Method::GET,
            "/v1/models",
            &HeaderMap::new(),
            bytes::Bytes::new(),
        )
        .await
        .unwrap();
    let elapsed = started.elapsed();

    assert_eq!(resp.status().as_u16(), 200);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes).unwrap(),
        json!({ "from": "b" })
    );
    assert_eq!(a_hits.load(Ordering::SeqCst), 1, "primary tried once");
    assert_eq!(b_hits.load(Ordering::SeqCst), 1, "secondary served");
    assert!(
        elapsed >= Duration::from_millis(50),
        "jittered backoff must delay the retry, took {elapsed:?}"
    );
}

#[tokio::test]
async fn failover_get_500_primary_serves_from_secondary() {
    let b_hits = Arc::new(AtomicUsize::new(0));
    let a = spawn(mock_get(500, "a", Arc::new(AtomicUsize::new(0)))).await;
    let b = spawn(mock_get(200, "b", b_hits.clone())).await;
    let upstreams = vec![one(&a), one(&b)];
    let forwarder = Forwarder::new(&upstreams[0]).unwrap();

    let resp = forwarder
        .forward_with_failover(
            &upstreams,
            Method::GET,
            "/v1/models",
            &HeaderMap::new(),
            bytes::Bytes::new(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let bytes = axum::body::to_bytes(resp.into_body(), 1024).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes).unwrap(),
        json!({ "from": "b" })
    );
    assert_eq!(b_hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn failover_get_all_down_surfaces_last_status_verbatim() {
    let a = spawn(mock_get(429, "a", Arc::new(AtomicUsize::new(0)))).await;
    let b = spawn(mock_get(503, "b", Arc::new(AtomicUsize::new(0)))).await;
    let upstreams = vec![one(&a), one(&b)];
    let forwarder = Forwarder::new(&upstreams[0]).unwrap();

    let resp = forwarder
        .forward_with_failover(
            &upstreams,
            Method::GET,
            "/v1/models",
            &HeaderMap::new(),
            bytes::Bytes::new(),
        )
        .await
        .unwrap();
    // Last attempt (B=503) passes through — real upstream signal, no synthetic error.
    assert_eq!(resp.status().as_u16(), 503);
}

#[tokio::test]
async fn failover_client_error_does_not_retry() {
    // 400 is a client error: served from the primary, secondary untouched.
    let b_hits = Arc::new(AtomicUsize::new(0));
    let a = spawn(mock(400, "a", Arc::new(AtomicUsize::new(0)))).await;
    let b = spawn(mock(200, "b", b_hits.clone())).await;
    let proxy = spawn(server::router(state_for_failover(&a, &b))).await;

    let resp = post_messages(&proxy, plain_message()).await;
    assert_eq!(resp.status().as_u16(), 400);
    assert_eq!(b_hits.load(Ordering::SeqCst), 0, "no failover on 4xx");
}
