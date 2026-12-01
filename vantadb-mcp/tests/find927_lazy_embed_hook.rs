//! FIND-927/FIND-928 — the gate that must not come back.
//!
//! `memory_recall` used to build the embedding provider **before** the recall
//! could look at its pool: one construction per request even when no record
//! carried a usable vector (measured in the running server: 2.7 s per recall on
//! a binary without the process-warm ONNX state, 0.2 ms with it). The recall's
//! own guard (`vector_arm_state`) prevented the *call*, never the *build*.
//!
//! The observable that pins the fix is the server's own counter — the same one
//! `capabilities` exposes (`embedding.recall_hook.provider_resolves`), so the
//! test reads the public surface instead of reaching into the statics:
//!
//! | pool | resolves per recall | why |
//! |---|---|---|
//! | no usable vector | **0** | the guard never calls the hook |
//! | usable vector | **1** | exactly the construction the vector arm needs |
//!
//! Both sides are asserted: a gate "fixed" by never embedding fails the second
//! one. The two tests are `#[serial]` because the counters are process-global
//! and this test binary runs its tests in one process (FIND-910).
//!
//! ponytail: no model needed - with the real ONNX model absent the provider
//! resolves to a synthetic one, which still counts as a resolve; the counter is
//! what this test is about, not the vector's provenance.
//!
//! FIND-927 (seguimiento, 2026-12-01): this file is gated on a provider feature because
//! the contract it pins **requires one**. Without `embed-local` /
//! `remote-inference` there is no provider to build, so `query_embed_hook()`
//! returns `None` and the "with a usable vector" case legitimately builds
//! **zero** times - the test failed in the `downstream` gate (`left: 0,
//! right: 1`) for exactly that reason, after passing only in the lane that ran
//! it with the feature. A test that passes only in the configuration it was
//! run in is the class this repo keeps finding; the fix is to declare the
//! configuration, not to weaken the assert. CI runs it in
//! `Tests (embeddings features)` on the `embed-local` leg.
#![cfg(any(feature = "embed-local", feature = "remote-inference"))]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use serde_json::{json, Value};
use serial_test::serial;
use std::sync::Arc;
use vantadb::storage::StorageEngine;
use vantadb_mcp::*;

fn setup(name: &str) -> (tempfile::TempDir, Arc<StorageEngine>) {
    let dir = tempfile::Builder::new()
        .prefix(name)
        .tempdir()
        .expect("tempdir");
    let storage = Arc::new(
        StorageEngine::open(dir.path().to_str().expect("utf8 path")).expect("open storage"),
    );
    vantadb::Embedded::from_engine(storage.clone())
        .ensure_indexes_current()
        .expect("startup index ensure");
    (dir, storage)
}

fn call(storage: &Arc<StorageEngine>, name: &str, arguments: Value) -> Value {
    let executor = vantadb::executor::Executor::new(storage);
    let params = Some(json!({"name": name, "arguments": arguments}));
    handle_tools_call(&params, &executor, storage, &McpConfig::default()).expect("tool call")
}

fn body(storage: &Arc<StorageEngine>, name: &str, arguments: Value) -> Value {
    let res = call(storage, name, arguments);
    serde_json::from_str(res["content"][0]["text"].as_str().expect("text content"))
        .expect("json body")
}

/// The server's own counter, read through the tool that exposes it.
fn provider_resolves(storage: &Arc<StorageEngine>) -> u64 {
    body(storage, "capabilities", json!({}))["embedding"]["recall_hook"]["provider_resolves"]
        .as_u64()
        .expect("capabilities must expose embedding.recall_hook.provider_resolves")
}

fn put_l1(storage: &Arc<StorageEngine>, key: &str, content: &str, vector: Option<Vec<f32>>) {
    let payload = json!({
        "id": key,
        "content": content,
        "type": "Episodic",
        "priority": 50,
        "scene_name": "",
        "created_at": "2026-12-01T00:00:00Z",
        "updated_at": "2026-12-01T00:00:00Z",
        "session_key": "mcp",
        "agent_id": "default",
    });
    let mut input = vantadb::sdk::MemoryInput::new("l1/mcp", key, payload.to_string());
    if let Some(v) = vector {
        input = input.with_vector(v);
    }
    vantadb::Embedded::from_engine(storage.clone())
        .put(input)
        .expect("seed L1 record");
}

/// A pool that cannot rank by cosine must not construct the provider at all.
#[test]
#[serial]
fn vectorless_pool_builds_no_provider() {
    let (_dir, storage) = setup("find927-vectorless");
    put_l1(&storage, "no-vec-1", "el despliegue usa postgres", None);

    let before = provider_resolves(&storage);
    for _ in 0..3 {
        let out = body(
            &storage,
            "memory_recall",
            json!({"query": "despliegue postgres", "top_k": 5}),
        );
        assert_eq!(
            out["effective_mode"], "keyword",
            "a vectorless pool must report the honest keyword mode"
        );
    }
    let after = provider_resolves(&storage);
    assert_eq!(
        after - before,
        0,
        "3 recalls over a pool with no usable vector must build the provider 0 times \
         (was 1 per request: the eager gate in `query_embed_hook`)"
    );
}

/// The other side: a usable vector still reaches the provider — exactly once.
#[test]
#[serial]
fn vector_pool_builds_exactly_one_provider() {
    let (_dir, storage) = setup("find927-vectors");
    // A flat 384-dim vector is `rankable` (non-empty, non-zero): the arm is
    // Available, so the hook runs and the provider is built. Whether the cosine
    // clears the similarity floor is a ranking question, not this gate's.
    put_l1(
        &storage,
        "vec-1",
        "el despliegue usa postgres",
        Some(vec![0.25f32; 384]),
    );

    let before = provider_resolves(&storage);
    let _ = body(
        &storage,
        "memory_recall",
        json!({"query": "despliegue postgres", "top_k": 5}),
    );
    let after = provider_resolves(&storage);
    assert_eq!(
        after - before,
        1,
        "a pool with a usable vector must build the provider exactly once — not zero \
         (the arm would be dead) and not two (the eager gate is back)"
    );
}
