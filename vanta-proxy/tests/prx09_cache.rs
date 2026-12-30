// ponytail: blanket allow — unwraps with documented invariants; same pattern as
// pipeline.rs (neighboring test file).
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! PRX-09 slice 1: exact response cache. RED first — `vanta_proxy::cache`
//! does not exist yet, so this suite fails to compile (correct RED reason).

use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

use axum::http::HeaderMap;
use axum::routing::post;
use axum::{Json, Router};
use bytes::Bytes;
use serde_json::{json, Value};
use vanta_proxy::cache::{is_cacheable_request, CacheScope, ExactCache};
use vanta_proxy::config::{CacheConfig, ProxyConfig};
use vanta_proxy::inject::{inject_into, Protocol};
use vantadb::entity::{EntityStore, EntityWrite};
use vantadb::node::FieldValue;
use vantadb::sdk::{Embedded, MemoryInput, MemoryMetadata};
use vantadb::storage::StorageEngine;

const USER_KEY: &str = "sk-cache-test";
const USER_ID: &str = "usr-cache-test";
const USER_KEY_B: &str = "sk-cache-test-b";
const USER_ID_B: &str = "usr-cache-test-b";

/// Upstream mock: counts hits and records every body received.
struct Upstream {
    hits: Arc<AtomicUsize>,
    bodies: Arc<Mutex<Vec<Vec<u8>>>>,
}

async fn spawn(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("http://{addr}")
}

fn seeded_engine() -> Arc<StorageEngine> {
    let config = vantadb::config::Config {
        backend_kind: vantadb::storage::BackendKind::InMemory,
        read_only: false,
        ..vantadb::config::Config::default()
    };
    let engine = StorageEngine::open_with_config(":memory:", Some(config)).expect("engine");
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
    Arc::new(engine)
}

fn state_for(upstream_url: &str) -> vanta_proxy::server::AppState {
    let cfg = ProxyConfig {
        report: Default::default(),
        cost: Default::default(),
        server: Default::default(),
        upstream: vanta_proxy::config::UpstreamConfig {
            url: upstream_url.to_string(),
            api_key: String::new(),
            forward_timeout_secs: 600,
            models: Vec::new(),
            retry_post_on_429: false,
        },
        upstreams: Vec::new(),
        auth: Default::default(),
        mem_command: Default::default(),
        writeback: Default::default(),
        cache: CacheConfig {
            enabled: true,
            max_entries: 128,
            // API-05 X5: a positive TTL is required for the cache to be
            // active (0 = no TTL configured → disabled).
            ttl_secs: 3600,
            ..Default::default()
        },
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

fn seed_memory(db: &Embedded, session_key: &str) {
    use vanta_memory::core::abstractions::PersonaMode;
    use vanta_memory::core::persona::persona_generator::{
        persona_namespace, PersonaRecord, PERSONA_KEY,
    };
    use vanta_memory::core::scene::scene_index::upsert_scene;

    let record = PersonaRecord {
        content: "# Cache Profile\nPrefers verbose answers.".into(),
        mode: PersonaMode::First,
        generated_at_ms: 0,
        generated_at: "2026-09-09T00:00:00+00:00".into(),
        scene_versions: None,
        source_episode_ids: Vec::new(),
        source_scene_names: Vec::new(),
    };
    db.put(MemoryInput {
        namespace: persona_namespace(session_key),
        key: PERSONA_KEY.into(),
        payload: serde_json::to_string(&record).expect("persona json"),
        metadata: MemoryMetadata::new(),
        vector: None,
        sparse_vector: None,
        ttl_ms: None,
        ..Default::default()
    })
    .expect("seed persona");
    upsert_scene(db, session_key, "cache-runbook", "deploys", "how to deploy").expect("seed scene");
}

struct TestEnv {
    proxy_url: String,
    upstream: Upstream,
    memory: Embedded,
}

async fn setup() -> TestEnv {
    let hits = Arc::new(AtomicUsize::new(0));
    let bodies = Arc::new(Mutex::new(Vec::new()));
    let h = hits.clone();
    let b = bodies.clone();
    let upstream = Router::new().route(
        "/v1/chat/completions",
        post(move |_headers: HeaderMap, body: Bytes| {
            let h = h.clone();
            let b = b.clone();
            async move {
                h.fetch_add(1, Ordering::SeqCst);
                b.lock().unwrap().push(body.to_vec());
                Json(json!({ "id": "chatcmpl-cache-1", "choices": [] }))
            }
        }),
    );
    let upstream_url = spawn(upstream).await;
    let state = state_for(&upstream_url);
    let memory = state.memory.as_ref().clone();
    let proxy_url = spawn(vanta_proxy::server::router(state)).await;
    TestEnv {
        proxy_url,
        upstream: Upstream { hits, bodies },
        memory,
    }
}

async fn post_chat_as(
    env: &TestEnv,
    user_key: &str,
    space_id: &str,
    session: &str,
    body: Value,
) -> Vec<u8> {
    let resp = reqwest::Client::new()
        .post(format!(
            "{}/agent/{space_id}/v1/chat/completions",
            env.proxy_url
        ))
        .header("content-type", "application/json")
        .header("x-vanta-user-key", user_key)
        .header("x-conversation-id", session)
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    resp.bytes().await.unwrap().to_vec()
}

async fn post_chat(env: &TestEnv, session: &str, body: Value) -> Vec<u8> {
    post_chat_as(env, USER_KEY, "space", session, body).await
}

/// PRX-09 contrato: mismo request exacto → 1 solo hit upstream,
/// ambas respuestas byte-a-byte idénticas.
#[tokio::test]
async fn exact_hit_byte_identical_upstream_once() {
    let env = setup().await;
    let payload = json!({ "model": "m", "messages": [{ "role": "user", "content": "hello" }] });

    let first = post_chat(&env, "sess-cache-hit", payload.clone()).await;
    let second = post_chat(&env, "sess-cache-hit", payload).await;

    assert_eq!(first, second, "cache hit must be byte-identical");
    assert_eq!(
        env.upstream.hits.load(Ordering::SeqCst),
        1,
        "second identical request must not reach upstream"
    );
}

/// PRX-09 + PRX-04 combinado: cambiar la memoria invalida la entrada
/// (la clave incluye el body inyectado) sin romper el prefijo estable.
#[tokio::test]
async fn memory_change_invalidates_without_breaking_prefix() {
    let env = setup().await;
    let payload = json!({ "model": "m", "messages": [{ "role": "user", "content": "hi" }] });

    let _ = post_chat(&env, "sess-inv", payload.clone()).await;
    let _ = post_chat(&env, "sess-inv", payload.clone()).await;
    assert_eq!(env.upstream.hits.load(Ordering::SeqCst), 1);

    // Memory appears → injected body changes → same raw request misses.
    seed_memory(&env.memory, "sess-inv");
    let _ = post_chat(&env, "sess-inv", payload.clone()).await;
    assert_eq!(env.upstream.hits.load(Ordering::SeqCst), 2);

    let (first_sys, second_sys) = {
        let bodies = env.upstream.bodies.lock().unwrap();
        assert_eq!(bodies.len(), 2);
        let first: Value = serde_json::from_slice(&bodies[0]).unwrap();
        let second: Value = serde_json::from_slice(&bodies[1]).unwrap();
        let sys = |v: &Value| {
            v["messages"][0]["content"]
                .as_str()
                .unwrap_or("")
                .to_string()
        };
        (sys(&first), sys(&second))
    };
    assert!(
        !first_sys.contains("<vanta-memory>"),
        "first upstream body has no memory block"
    );
    assert!(
        second_sys.contains("<vanta-memory>"),
        "after seeding, upstream body carries the stable prefix"
    );

    // Fourth identical request hits the NEW key — upstream stays at 2.
    let _ = post_chat(&env, "sess-inv", payload).await;
    assert_eq!(env.upstream.hits.load(Ordering::SeqCst), 2);
}

/// PRX-09 slice 2: prompt semánticamente igual (distintos bytes) → 1 solo
/// hit upstream, respuestas byte-idénticas, sin regresión del exact-hit.
fn state_for_semantic(upstream_url: &str) -> vanta_proxy::server::AppState {
    let cfg = ProxyConfig {
        report: Default::default(),
        cost: Default::default(),
        server: Default::default(),
        upstream: vanta_proxy::config::UpstreamConfig {
            url: upstream_url.to_string(),
            api_key: String::new(),
            forward_timeout_secs: 600,
            models: Vec::new(),
            retry_post_on_429: false,
        },
        upstreams: Vec::new(),
        auth: Default::default(),
        mem_command: Default::default(),
        writeback: Default::default(),
        cache: CacheConfig {
            enabled: true,
            max_entries: 128,
            // API-05 X5: positive TTL so the cache/semantic path is active.
            ttl_secs: 3600,
            semantic_enabled: true,
            similarity_threshold: 0.9,
        },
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

#[tokio::test]
async fn semantic_hit_replays_without_second_upstream_hit() {
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    let upstream = Router::new().route(
        "/v1/chat/completions",
        post(move |_headers: HeaderMap, _body: Bytes| {
            let h = h.clone();
            async move {
                h.fetch_add(1, Ordering::SeqCst);
                Json(json!({ "id": "chatcmpl-sem-1", "choices": [] }))
            }
        }),
    );
    let upstream_url = spawn(upstream).await;
    let state = state_for_semantic(&upstream_url);
    let proxy_url = spawn(vanta_proxy::server::router(state)).await;
    let env = TestEnv {
        proxy_url,
        upstream: Upstream {
            hits,
            bodies: Arc::new(Mutex::new(Vec::new())),
        },
        memory: {
            let config = vantadb::config::Config {
                backend_kind: vantadb::storage::BackendKind::InMemory,
                ..Default::default()
            };
            vantadb::storage::StorageEngine::open_with_config(":memory:", Some(config))
                .map(|engine| Embedded::from_engine(engine.into()))
                .expect("in-memory engine")
        },
    };

    let first_body = json!({ "model": "m", "messages": [{ "role": "user", "content": "What is the capital of France?" }] });
    let near_body = json!({ "model": "m", "messages": [{ "role": "user", "content": "what is the capital of france" }] });

    let first = post_chat(&env, "sess-sem", first_body).await;
    let second = post_chat(&env, "sess-sem", near_body).await;

    assert_eq!(first, second, "semantic hit must be byte-identical");
    assert_eq!(
        env.upstream.hits.load(Ordering::SeqCst),
        1,
        "near-duplicate prompt must not reach upstream twice"
    );
}
#[test]
fn cache_key_stable_under_reinjection() {
    let raw = Bytes::from_static(
        br#"{"model":"m","messages":[{"role":"system","content":"S"},{"role":"user","content":"u"}]}"#,
    );
    let once = inject_into(&raw, Protocol::OpenAI, "BLOCK")
        .expect("ok")
        .expect("first injection modifies");
    let twice = inject_into(&Bytes::from(once.clone()), Protocol::OpenAI, "BLOCK").expect("ok");
    let stable = twice.unwrap_or_else(|| once.clone());
    assert_eq!(once, stable, "PRX-04: re-inject byte-stable");

    let mut cache = ExactCache::new(CacheConfig {
        enabled: true,
        max_entries: 8,
        // API-05 X5: positive TTL so the store/hit path below is active.
        ttl_secs: 3600,
        ..Default::default()
    });
    assert!(is_cacheable_request(&once));
    assert!(!is_cacheable_request(b"not-json"));
    let scope = CacheScope {
        user_id: Some(USER_ID),
        space_id: "space",
        upstream: "http://upstream",
    };
    cache.store(
        scope,
        "openai",
        "/v1/chat/completions",
        &stable,
        vanta_proxy::cache::CachedEntry {
            status: 200,
            content_type: "application/json".to_string(),
            body: b"{}".to_vec(),
        },
    );
    let hit = cache
        .lookup(scope, "openai", "/v1/chat/completions", &once)
        .expect("same post-inject bytes hit");
    assert_eq!(hit.body, b"{}".to_vec());
    assert!(cache
        .lookup(scope, "openai", "/v1/chat/completions", &raw)
        .is_none());
}

/// FIND-1145: dos identidades autenticadas distintas enviando exactamente el
/// mismo body, path, protocol, space_id y session obtienen 0 cache hits
/// cross-tenant (exact), mientras que la misma identidad conserva el hit.
#[tokio::test]
async fn cross_tenant_exact_cache_never_leaks() {
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    let upstream = Router::new().route(
        "/v1/chat/completions",
        post(move |_headers: HeaderMap, _body: Bytes| {
            let h = h.clone();
            async move {
                let n = h.fetch_add(1, Ordering::SeqCst) + 1;
                Json(json!({ "id": format!("chatcmpl-tenant-{n}"), "choices": [] }))
            }
        }),
    );
    let upstream_url = spawn(upstream).await;
    let state = state_for(&upstream_url);
    let memory = state.memory.as_ref().clone();
    let proxy_url = spawn(vanta_proxy::server::router(state)).await;
    let env = TestEnv {
        proxy_url,
        upstream: Upstream {
            hits,
            bodies: Arc::new(Mutex::new(Vec::new())),
        },
        memory,
    };

    let payload = json!({ "model": "m", "messages": [{ "role": "user", "content": "shared" }] });
    let resp_a1 = post_chat_as(&env, USER_KEY, "space", "sess-shared", payload.clone()).await;
    let resp_b1 = post_chat_as(&env, USER_KEY_B, "space", "sess-shared", payload.clone()).await;
    let resp_a2 = post_chat_as(&env, USER_KEY, "space", "sess-shared", payload).await;

    assert_eq!(
        env.upstream.hits.load(Ordering::SeqCst),
        2,
        "distinct tenants must never share exact cache entries"
    );
    assert_ne!(resp_a1, resp_b1, "tenant B must receive its own response");
    assert_eq!(resp_a1, resp_a2, "same tenant must hit its own entry");
}

/// FIND-1145: con similitud activa, dos identidades distintas enviando el
/// mismo/near-duplicate prompt en el mismo space/sesión obtienen 0 hits
/// cross-tenant, mientras que la misma identidad sí hitea semánticamente.
#[tokio::test]
async fn cross_tenant_semantic_cache_never_leaks() {
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    let upstream = Router::new().route(
        "/v1/chat/completions",
        post(move |_headers: HeaderMap, _body: Bytes| {
            let h = h.clone();
            async move {
                let n = h.fetch_add(1, Ordering::SeqCst) + 1;
                Json(json!({ "id": format!("chatcmpl-sem-tenant-{n}"), "choices": [] }))
            }
        }),
    );
    let upstream_url = spawn(upstream).await;
    let state = state_for_semantic(&upstream_url);
    let memory = state.memory.as_ref().clone();
    let proxy_url = spawn(vanta_proxy::server::router(state)).await;
    let env = TestEnv {
        proxy_url,
        upstream: Upstream {
            hits,
            bodies: Arc::new(Mutex::new(Vec::new())),
        },
        memory,
    };

    let first_body = json!({ "model": "m", "messages": [{ "role": "user", "content": "What is the capital of France?" }] });
    let near_body = json!({ "model": "m", "messages": [{ "role": "user", "content": "what is the capital of france" }] });

    let resp_a1 = post_chat_as(&env, USER_KEY, "space", "sess-sem-x", first_body).await;
    let resp_b1 = post_chat_as(&env, USER_KEY_B, "space", "sess-sem-x", near_body.clone()).await;
    let resp_a2 = post_chat_as(&env, USER_KEY, "space", "sess-sem-x", near_body).await;

    assert_eq!(
        env.upstream.hits.load(Ordering::SeqCst),
        2,
        "distinct tenants must never share semantic cache entries"
    );
    assert_ne!(resp_a1, resp_b1, "tenant B must receive its own response");
    assert_eq!(resp_a1, resp_a2, "same tenant must still hit semantically");
}

/// FIND-1145: el mismo usuario en dos `space_id` distintos no comparte cache.
#[tokio::test]
async fn cross_space_cache_never_leaks_same_user() {
    let env = setup().await;
    let payload = json!({ "model": "m", "messages": [{ "role": "user", "content": "hello" }] });

    let _ = post_chat_as(&env, USER_KEY, "space-1", "sess-space", payload.clone()).await;
    let _ = post_chat_as(&env, USER_KEY, "space-2", "sess-space", payload.clone()).await;
    let _ = post_chat_as(&env, USER_KEY, "space-1", "sess-space", payload).await;

    assert_eq!(
        env.upstream.hits.load(Ordering::SeqCst),
        2,
        "distinct spaces must isolate cache entries for the same user"
    );
}

/// PRX-09-wiring: `semantic_enabled` en config cablea el embedder en la
/// construcción del cache (offline-safe: `from_env` no toca red hasta el
/// primer `embed`, y todo fallo degrada a léxico).
#[test]
fn wiring_attaches_embedder_when_semantic_enabled() {
    // Nota: URL dummy — `from_engine` solo construye el cliente, sin I/O.
    let state = state_for_semantic("http://127.0.0.1:9");
    let guard = state.cache.lock().expect("cache lock");
    assert!(
        guard.has_embedder(),
        "semantic_enabled must attach the Ollama embed hook"
    );
}

/// PRX-09-wiring + doubt-driven default-off: sin `semantic_enabled` el
/// comportamiento NO cambia — sin embedder, solo exacto/léxico.
#[test]
fn wiring_no_embedder_by_default() {
    let state = state_for("http://127.0.0.1:9");
    let guard = state.cache.lock().expect("cache lock");
    assert!(
        !guard.has_embedder(),
        "default config must not attach any embed hook"
    );
}
