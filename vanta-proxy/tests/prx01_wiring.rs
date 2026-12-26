// PRX-01 wiring tests: advance trigger (header + route), classifier routing,
// real mem-command pipeline, upstream degraded tracker. E2E against the real
// router with an in-memory engine + mocked upstream.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::HashMap;

use axum::response::IntoResponse;
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{json, Value};
use vantadb::entity::{EntityStore, EntityWrite};
use vantadb::node::FieldValue;

const USER_KEY: &str = "sk-test";
const USER_ID: &str = "usr-test";
const USER_KEY_B: &str = "sk-test-b";
const USER_ID_B: &str = "usr-test-b";

fn seeded_engine() -> std::sync::Arc<vantadb::storage::StorageEngine> {
    let config = vantadb::config::Config {
        backend_kind: vantadb::storage::BackendKind::InMemory,
        read_only: false,
        ..vantadb::config::Config::default()
    };
    let engine = vantadb::storage::StorageEngine::open_with_config(":memory:", Some(config))
        .expect("engine");
    for (id, key) in [(USER_ID, USER_KEY), (USER_ID_B, USER_KEY_B)] {
        let mut fields: HashMap<String, FieldValue> = HashMap::new();
        fields.insert("user_key".into(), FieldValue::String(key.to_string()));
        EntityStore::new(&engine)
            .set(EntityWrite {
                namespace: "default",
                collection: "user",
                id,
                fields,
            })
            .expect("seed user");
    }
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
    std::sync::Arc::new(engine)
}

fn state_for(upstream_url: &str) -> vanta_proxy::server::AppState {
    state_for_with_limit(
        upstream_url,
        vanta_proxy::config::ServerConfig::default().rate_limit_per_minute,
    )
}

fn state_for_with_limit(
    upstream_url: &str,
    rate_limit_per_minute: u32,
) -> vanta_proxy::server::AppState {
    let cfg = vanta_proxy::config::ProxyConfig {
        report: Default::default(),
        cost: Default::default(),
        server: vanta_proxy::config::ServerConfig {
            rate_limit_per_minute,
            ..vanta_proxy::config::ServerConfig::default()
        },
        upstream: vanta_proxy::config::UpstreamConfig {
            url: upstream_url.to_string(),
            api_key: String::new(),
            forward_timeout_secs: 600,
            models: Vec::new(),
            retry_post_on_429: false,
        },
        upstreams: Vec::new(),
        auth: vanta_proxy::config::AuthConfig::default(),
        mem_command: vanta_proxy::config::MemCommandConfig::default(),
        writeback: vanta_proxy::config::WritebackConfig::default(),
        cache: Default::default(),
        routing: Default::default(),
        redact: Default::default(),
        context: Default::default(),
        guardrails: Default::default(),
        translate: Default::default(),
        injection: Default::default(),
        envelope: Default::default(),
    };
    vanta_proxy::server::AppState::from_engine(cfg, seeded_engine()).unwrap()
}

async fn spawn(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}

struct TestEnv {
    proxy_url: String,
}

async fn setup() -> TestEnv {
    let upstream = Router::new().route(
        "/v1/messages",
        post(|body: bytes::Bytes| async move {
            let _ = body;
            Json(json!({ "id": "msg-1", "content": [] }))
        }),
    );
    let upstream_url = spawn(upstream).await;
    let proxy_url = spawn(vanta_proxy::server::router(state_for(&upstream_url))).await;
    TestEnv { proxy_url }
}

fn client() -> reqwest::Client {
    reqwest::Client::new()
}

// ── S2: classifier routing ─────────────────────────────────────────────

async fn post_messages_with_key(
    env: &TestEnv,
    user_key: &str,
    session: &str,
    body: Value,
) -> reqwest::Response {
    client()
        .post(format!("{}/agent/space/v1/messages", env.proxy_url))
        .header("content-type", "application/json")
        .header("x-vanta-user-key", user_key)
        .header("x-vanta-session", session)
        .json(&body)
        .send()
        .await
        .unwrap()
}

async fn post_messages(env: &TestEnv, session: &str, body: Value) -> reqwest::Response {
    post_messages_with_key(env, USER_KEY, session, body).await
}

fn turns_for(state: &vanta_proxy::server::AppState, session: &str) -> Vec<String> {
    vanta_proxy::capture::list_turns(&state.memory)
        .into_iter()
        .filter(|r| r.payload.contains(session))
        .map(|r| r.payload)
        .collect()
}

#[tokio::test]
async fn sidequery_with_session_skips_capture_but_main_captures() {
    let upstream = Router::new().route(
        "/v1/messages",
        post(|body: bytes::Bytes| async move {
            let _ = body;
            Json(json!({ "id": "msg-1", "content": [] }))
        }),
    );
    let upstream_url = spawn(upstream).await;
    let state = state_for(&upstream_url);
    let probe = state.clone();
    let proxy_url = spawn(vanta_proxy::server::router(state)).await;
    let env = TestEnv { proxy_url };

    // Main turn WITH session → full pipeline → turn captured.
    let mut marked = json!({"role": "user", "content": [{"type": "text", "text": "real work"}]});
    marked["content"][0]["cache_control"] = json!({"type": "ephemeral"});
    let resp = post_messages(
        &env,
        "sess-main-1",
        json!({"model": "claude-x", "messages": [marked]}),
    )
    .await;
    assert_eq!(resp.status(), 200);

    // Sidequery WITH session → verbatim bypass → nothing captured.
    let resp = post_messages(
        &env,
        "sess-side-1",
        json!({
            "model": "claude-x",
            "messages": [{"role": "user", "content": "title this"}],
            "thinking": {"type": "disabled"},
        }),
    )
    .await;
    assert_eq!(resp.status(), 200);

    // Poll until the main turn lands (async fire-and-forget write path).
    let mut main_landed = false;
    for _ in 0..100 {
        if !turns_for(&probe, "sess-main-1").is_empty() {
            main_landed = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(main_landed, "main turn must be captured");
    assert!(
        turns_for(&probe, "sess-side-1").is_empty(),
        "sidequery must bypass capture"
    );
}

// ── S1: advance trigger ────────────────────────────────────────────────

#[tokio::test]
async fn session_advance_route_moves_team_to_agent() {
    let env = setup().await;
    let resp = client()
        .post(format!("{}/sessions/advance", env.proxy_url))
        .header("x-vanta-user-key", USER_KEY)
        .header("x-vanta-session", "sess-route-1")
        .json(&json!({ "target": "agent", "entity_id": "agent-1" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["stage"], "agent");
}

#[tokio::test]
async fn session_advance_route_rejects_unknown_entity() {
    let env = setup().await;
    let resp = client()
        .post(format!("{}/sessions/advance", env.proxy_url))
        .header("x-vanta-user-key", USER_KEY)
        .header("x-vanta-session", "sess-route-2")
        .json(&json!({ "target": "agent", "entity_id": "agent-missing" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 400);
}

#[tokio::test]
async fn session_advance_route_requires_auth_and_key_and_target() {
    let env = setup().await;
    // No user key → 401.
    let resp = client()
        .post(format!("{}/sessions/advance", env.proxy_url))
        .header("x-vanta-session", "sess-route-3")
        .json(&json!({ "target": "agent", "entity_id": "agent-1" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 401);
    // No session key → 400.
    let resp = client()
        .post(format!("{}/sessions/advance", env.proxy_url))
        .header("x-vanta-user-key", USER_KEY)
        .json(&json!({ "target": "agent", "entity_id": "agent-1" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 400);
    // Bad target → 400.
    let resp = client()
        .post(format!("{}/sessions/advance", env.proxy_url))
        .header("x-vanta-user-key", USER_KEY)
        .header("x-vanta-session", "sess-route-3")
        .json(&json!({ "target": "bogus", "entity_id": "agent-1" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 400);
}

// S4: degraded tracker — 3×upstream 503 → degraded, 5×200 → recover.

use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

async fn snapshot_degraded(proxy_url: &str) -> bool {
    client()
        .get(format!("{proxy_url}/snapshot"))
        .header("x-vanta-user-key", USER_KEY)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap()["rate_limit"]["degraded"]
        .as_bool()
        .unwrap()
}

#[tokio::test]
async fn upstream_503_trips_degraded_and_200s_recover() {
    // Upstream serves 503 for the first 3 forwards, 200 after that.
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_up = calls.clone();
    let upstream = Router::new().route(
        "/v1/messages",
        post(move || {
            let calls_up = calls_up.clone();
            async move {
                let n = calls_up.fetch_add(1, Ordering::SeqCst);
                if n < 3 {
                    axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response()
                } else {
                    Json(json!({ "id": "msg-1", "content": [] })).into_response()
                }
            }
        }),
    );
    let upstream_url = spawn(upstream).await;
    let proxy_url = spawn(vanta_proxy::server::router(state_for(&upstream_url))).await;
    let env = TestEnv { proxy_url };

    let body = || {
        json!({
            "model": "claude-x",
            "messages": [{"role": "user", "content": "health probe"}],
        })
    };
    for _ in 0..3 {
        let resp = post_messages(&env, "sess-deg-1", body()).await;
        assert_eq!(resp.status(), 503);
    }
    assert!(
        snapshot_degraded(&env.proxy_url).await,
        "3×upstream 503 must flip degraded"
    );

    for _ in 0..5 {
        let resp = post_messages(&env, "sess-deg-1", body()).await;
        assert_eq!(resp.status(), 200);
    }
    assert!(
        !snapshot_degraded(&env.proxy_url).await,
        "5×éxito must recover out of degraded"
    );
}

#[tokio::test]
async fn upstream_429_does_not_trip_degraded_or_disable_limiter() {
    // FIND-1146: upstream 429 must NEVER flip degraded or allow-all.
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_up = calls.clone();
    let upstream = Router::new().route(
        "/v1/messages",
        post(move || {
            let calls_up = calls_up.clone();
            async move {
                calls_up.fetch_add(1, Ordering::SeqCst);
                (
                    axum::http::StatusCode::TOO_MANY_REQUESTS,
                    Json(json!({ "error": { "type": "upstream_rate_limit" } })),
                )
                    .into_response()
            }
        }),
    );
    let upstream_url = spawn(upstream).await;
    let proxy_url = spawn(vanta_proxy::server::router(state_for_with_limit(
        &upstream_url,
        3,
    )))
    .await;
    let env = TestEnv { proxy_url };

    let body = || {
        json!({
            "model": "claude-x",
            "messages": [{"role": "user", "content": "rate probe"}],
        })
    };
    for _ in 0..3 {
        let resp = post_messages(&env, "sess-429-1", body()).await;
        assert_eq!(resp.status(), 429);
        let payload: Value = resp.json().await.unwrap();
        assert_eq!(payload["error"]["type"], "upstream_rate_limit");
    }
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert!(
        !snapshot_degraded(&env.proxy_url).await,
        "3×upstream 429 must NOT flip degraded"
    );

    // 4th request must be rejected by the proxy's own limiter, never forwarded.
    let resp = post_messages(&env, "sess-429-1", body()).await;
    assert_eq!(resp.status(), 429);
    assert_eq!(resp.headers()["x-ratelimit-limit"], "3");
    let payload: Value = resp.json().await.unwrap();
    assert_eq!(payload["error"]["type"], "rate_limit_error");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        3,
        "limiter must stay enforced after 3×upstream 429"
    );
}

#[tokio::test]
async fn distinct_authenticated_users_get_separate_rate_limit_buckets() {
    // FIND-1146: exhausting user A on (space, model) must NOT throttle user B.
    let upstream = Router::new().route(
        "/v1/messages",
        post(|| async { Json(json!({ "id": "msg-1", "content": [] })) }),
    );
    let upstream_url = spawn(upstream).await;
    let proxy_url = spawn(vanta_proxy::server::router(state_for_with_limit(
        &upstream_url,
        2,
    )))
    .await;
    let env = TestEnv { proxy_url };

    let body = || {
        json!({
            "model": "claude-x",
            "messages": [{"role": "user", "content": "quota isolation"}],
        })
    };
    for _ in 0..2 {
        let resp = post_messages_with_key(&env, USER_KEY, "sess-iso-a", body()).await;
        assert_eq!(resp.status(), 200);
    }
    let blocked_a = post_messages_with_key(&env, USER_KEY, "sess-iso-a", body()).await;
    assert_eq!(blocked_a.status(), 429);
    let blocked_a_body: Value = blocked_a.json().await.unwrap();
    assert_eq!(blocked_a_body["error"]["type"], "rate_limit_error");

    for _ in 0..2 {
        let resp = post_messages_with_key(&env, USER_KEY_B, "sess-iso-b", body()).await;
        assert_eq!(
            resp.status(),
            200,
            "user B must have an independent bucket from user A"
        );
    }
    let blocked_b = post_messages_with_key(&env, USER_KEY_B, "sess-iso-b", body()).await;
    assert_eq!(blocked_b.status(), 429);
}
