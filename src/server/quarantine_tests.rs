//! FIND-188 — quarantine review loop end-to-end over the real axum router.
//!
//! The row said the quarantine ops were "not exposed in HTTP/MCP/CLI". Measured
//! per operation: the T1 write flag (`POST /records` deserializes `MemoryInput`)
//! and the T3 search view (`POST /search` deserializes `MemorySearchRequest`)
//! already crossed the wire; the four missing pieces were T1d/T2/T4 (the way
//! OUT of quarantine) and the T1c import flag. This test pins the HTTP half:
//!
//! 1. a quarantined write is invisible to `/list` by default and visible with
//!    `?include_quarantined=true`;
//! 2. `POST /records/{ns}/{key}/quarantine {op:promote}` clears the state
//!    without bumping `version` (state ≠ content, T2);
//! 3. `{op:apply}` re-quarantines with the caller reason (T1d);
//! 4. `{op:reject}` deletes (T4) and an unknown op is a 400, not a silent no-op;
//! 5. `POST /import {quarantine:true}` marks the batch `unreviewed_import` (T1c).

// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::circuit_breaker::CircuitBreaker;
use crate::config::Config;
use crate::connection_pool::ConnectionPool;
use crate::sdk::Embedded;
use crate::server::router::app;
use crate::server::state::ServerState;
use crate::storage::StorageEngine;
use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode},
};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

struct Ctx {
    _temp_dir: tempfile::TempDir,
    state: Arc<ServerState>,
}

fn ctx() -> Ctx {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().to_str().unwrap();
    let config = Config {
        storage_path: path.to_string(),
        ..Default::default()
    };
    let storage = Arc::new(StorageEngine::open_with_config(path, Some(config)).expect("open"));
    let db = Embedded::from_engine(storage.clone());
    db.ensure_indexes_current().expect("ensure indexes");
    let state = Arc::new(ServerState {
        storage,
        db,
        circuit_breaker: Arc::new(CircuitBreaker::new(5, Duration::from_secs(30))),
        pool: Arc::new(ConnectionPool::new(4, Duration::from_millis(500))),
        api_key: None,
        alt_api_key: None,
        jwt_secret: None,
        rbac_config: Default::default(),
        trusted_proxies: vec![],
        allow_insecure: true,
        conversation_trigger: None,
        activity_tracker: Arc::new(crate::server::self_healing::ActivityTracker::new()),
    });
    Ctx {
        _temp_dir: dir,
        state,
    }
}

fn add_addr(req: Request<Body>) -> Request<Body> {
    let (mut parts, body) = req.into_parts();
    parts
        .extensions
        .insert(ConnectInfo::<SocketAddr>(SocketAddr::from((
            [127, 0, 0, 1],
            54321,
        ))));
    Request::from_parts(parts, body)
}

async fn request(
    router: &mut axum::Router,
    method: &str,
    uri: &str,
    body: Option<String>,
) -> (StatusCode, String) {
    let mut builder = Request::builder().uri(uri).method(method);
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    let req = builder
        .body(body.map_or_else(Body::empty, Body::from))
        .unwrap();
    let response = router.oneshot(add_addr(req)).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

/// Keys returned by `GET /api/v2/list` for the given namespace.
async fn listed_keys(router: &mut axum::Router, include_quarantined: bool) -> Vec<String> {
    let uri = format!(
        "/api/v2/list?namespace=find188&limit=50&include_quarantined={include_quarantined}"
    );
    let (status, body) = request(router, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK, "list failed: {body}");
    let page: serde_json::Value = serde_json::from_str(&body).expect("list page");
    page["records"]
        .as_array()
        .map(|rs| {
            rs.iter()
                .filter_map(|r| r["key"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn quarantine_ops_close_the_review_loop_over_http() {
    let ctx = ctx();
    let mut router = app(ctx.state.clone(), 0);

    // T1: a quarantined write is hidden from the default list.
    let (status, body) = request(
        &mut router,
        "POST",
        "/api/v2/records",
        Some(
            serde_json::json!({
                "namespace": "find188", "key": "untrusted", "payload": "alpha",
                "metadata": {}, "vector": null, "ttl_ms": null,
                "quarantine": true,
            })
            .to_string(),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "put failed: {body}");
    assert!(
        listed_keys(&mut router, false).await.is_empty(),
        "quarantined record must be hidden by default"
    );
    assert_eq!(
        listed_keys(&mut router, true).await,
        vec!["untrusted".to_string()],
        "include_quarantined=true enumerates the review queue"
    );

    // T2: promote clears the state and leaves `version` untouched.
    let (status, before) = request(
        &mut router,
        "GET",
        "/api/v2/records/find188/untrusted",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "get failed: {before}");
    let version_before: serde_json::Value =
        serde_json::from_str::<serde_json::Value>(&before).expect("record")["version"].clone();

    let (status, body) = request(
        &mut router,
        "POST",
        "/api/v2/records/find188/untrusted/quarantine",
        Some(serde_json::json!({"op": "promote"}).to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "promote failed: {body}");
    let state: serde_json::Value = serde_json::from_str(&body).expect("promote body");
    assert_eq!(state["op"], "promote");
    assert_eq!(state["quarantined_at_ms"], serde_json::Value::Null);
    assert_eq!(
        state["version"], version_before,
        "T2 is a state change, not a content change"
    );
    assert_eq!(
        listed_keys(&mut router, false).await,
        vec!["untrusted".to_string()],
        "promoted record is visible again"
    );

    // T1d: apply re-quarantines with the caller reason + the D5d deadline.
    let (status, body) = request(
        &mut router,
        "POST",
        "/api/v2/records/find188/untrusted/quarantine",
        Some(serde_json::json!({"op": "apply", "reason": "policy_match"}).to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "apply failed: {body}");
    let state: serde_json::Value = serde_json::from_str(&body).expect("apply body");
    let at = state["quarantined_at_ms"]
        .as_u64()
        .expect("apply sets the timestamp");
    assert_eq!(state["quarantine_reason"], "policy_match");
    assert_eq!(state["quarantined_by"], "system:quarantine_apply");
    assert_eq!(
        state["quarantine_review_due_ms"].as_u64(),
        Some(at + 30 * 24 * 60 * 60 * 1000),
        "D5d default review deadline is 30 days"
    );
    assert!(listed_keys(&mut router, false).await.is_empty());

    // T4: reject deletes; the record is gone from `get`.
    let (status, body) = request(
        &mut router,
        "POST",
        "/api/v2/records/find188/untrusted/quarantine",
        Some(serde_json::json!({"op": "reject"}).to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "reject failed: {body}");
    let state: serde_json::Value = serde_json::from_str(&body).expect("reject body");
    assert_eq!(state["rejected"], true);
    let (status, _) = request(
        &mut router,
        "GET",
        "/api/v2/records/find188/untrusted",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "rejected record is gone");

    // Boundary: an unknown op is a 400, not a silent no-op.
    let (status, body) = request(
        &mut router,
        "POST",
        "/api/v2/records/find188/whatever/quarantine",
        Some(serde_json::json!({"op": "escalate"}).to_string()),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "unknown op rejected: {body}"
    );

    // T1c: the import flag marks the batch unreviewed_import.
    let node_id = crate::sdk::memory_node_id("find188", "imported");
    let record = serde_json::json!({
        "namespace": "find188",
        "key": "imported",
        "payload": "beta",
        "metadata": {},
        "vector": null,
        "created_at_ms": 1000,
        "updated_at_ms": 1000,
        "version": 1,
        "node_id": node_id.to_string(),
    });
    let (status, body) = request(
        &mut router,
        "POST",
        "/api/v2/import",
        Some(serde_json::json!({"records": [record], "quarantine": true}).to_string()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "import failed: {body}");
    let report: serde_json::Value = serde_json::from_str(&body).expect("import report");
    assert_eq!(
        report["quarantined"], 1,
        "T1c counts the quarantined records"
    );
    assert_eq!(
        listed_keys(&mut router, false).await,
        Vec::<String>::new(),
        "imported record is hidden by default"
    );
    assert_eq!(
        listed_keys(&mut router, true).await,
        vec!["imported".to_string()]
    );

    // Boundary (review R1): `format: "bulk"` is a raw engine-path ingest with
    // no per-record validation, so it CANNOT honour the quarantine flag —
    // accepting it would return 200 while the untrusted records stay active.
    // Fail closed, like an invalid `op`.
    let (status, body) = request(
        &mut router,
        "POST",
        "/api/v2/import",
        Some(
            serde_json::json!({"path": "dump.vdbdump", "format": "bulk", "quarantine": true})
                .to_string(),
        ),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "bulk + quarantine must fail closed, not silently ignore the flag: {body}"
    );
    assert!(
        body.contains("format=\\\"bulk\\\""),
        "the error names the unsupported combination: {body}"
    );
}
