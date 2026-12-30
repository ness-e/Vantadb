// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! VER-01 / FIND-266: the `wal_verify` tool exposes the SDK's WAL hash-chain
//! verification over MCP. The certificate (`memory_verify_certificate`) cites
//! `chain.verify_command` but does not re-verify the chain; this tool is the
//! missing half, with the same verdict as `vanta-cli verify` because both call
//! the same core walk (`wal_sharded::verify_shards`).

use serde_json::json;
use std::sync::Arc;
use tempfile::tempdir;
use vantadb::storage::StorageEngine;
use vantadb_mcp::*;

fn setup() -> (tempfile::TempDir, Arc<StorageEngine>) {
    let dir = tempdir().unwrap();
    let storage = StorageEngine::open(dir.path().to_str().unwrap()).unwrap();
    (dir, Arc::new(storage))
}

fn call_wal_verify(
    executor: &vantadb::executor::Executor<'_>,
    storage: &Arc<StorageEngine>,
    cfg: &McpConfig,
) -> serde_json::Value {
    let params = Some(json!({"name": "wal_verify", "arguments": {}}));
    let res = handle_tools_call(&params, executor, storage, cfg).unwrap();
    let text = res["content"][0]["text"].as_str().unwrap().to_string();
    serde_json::from_str::<serde_json::Value>(&text).unwrap()
}

/// Remove the first chained frame of a v3 WAL shard, keeping its header. The
/// next frame's `prev_hash` then points at a frame that is no longer on disk:
/// chain evidence of manipulation, not frame damage.
fn remove_first_frame(path: &std::path::Path) {
    const WAL_HEADER: usize = 20;
    const CHAIN_EXTRA: usize = 64; // prev_hash ‖ record_hash
    let bytes = std::fs::read(path).unwrap();
    let len = u32::from_le_bytes(bytes[WAL_HEADER..WAL_HEADER + 4].try_into().unwrap()) as usize;
    let end = WAL_HEADER + 4 + len + 4 + CHAIN_EXTRA;
    let mut out = Vec::with_capacity(bytes.len() - (end - WAL_HEADER));
    out.extend_from_slice(&bytes[..WAL_HEADER]);
    out.extend_from_slice(&bytes[end..]);
    std::fs::write(path, out).unwrap();
}

#[test]
fn wal_verify_tool_is_listed_and_verifies_a_clean_chain() {
    let (_dir, storage) = setup();
    let executor = vantadb::executor::Executor::new(&storage);
    let cfg = McpConfig {
        profile: McpProfile::Full,
        ..McpConfig::default()
    };

    let list = handle_tools_list(&cfg).unwrap();
    let names: Vec<&str> = list["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"wal_verify"),
        "tools/list missing wal_verify"
    );

    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded
        .put(vantadb::MemoryInput::new("agent/main", "k1", "alpha"))
        .unwrap();
    // compact_wal syncs the WAL shards (rotate keeps the history in place);
    // `flush()` alone does not touch the WAL buffer.
    storage.compact_wal().unwrap();

    let report = call_wal_verify(&executor, &storage, &cfg);
    assert_eq!(report["ok"], true, "clean chain must be ok: {report}");
    assert_eq!(report["shard_counts_coherent"], true);
    let shards = report["shards"].as_array().unwrap();
    assert!(!shards.is_empty(), "a persisted DB has WAL shards");
    let records: u64 = shards.iter().map(|s| s["records"].as_u64().unwrap()).sum();
    assert!(
        records > 0,
        "the synced WAL has records to verify: {report}"
    );
    for shard in shards {
        assert_eq!(shard["status"], "verified", "shard: {shard}");
        assert_eq!(shard["ok"], true);
    }
    assert!(
        !report["limits"].as_array().unwrap().is_empty(),
        "limits are declared, never silent"
    );
}

#[test]
fn wal_verify_detects_a_tampered_shard() {
    let (dir, storage) = setup();
    let executor = vantadb::executor::Executor::new(&storage);
    let cfg = McpConfig {
        profile: McpProfile::Full,
        ..McpConfig::default()
    };

    // 8 writes round-robin over the 4 default shards → every shard holds at
    // least two frames, so removing one leaves a verifiable successor.
    let embedded = vantadb::Embedded::from_engine(storage.clone());
    for i in 0..8 {
        embedded
            .put(vantadb::MemoryInput::new(
                "agent/main",
                format!("k{i}"),
                format!("payload {i}"),
            ))
            .unwrap();
    }
    // compact_wal syncs the WAL shards (rotate keeps the history in place);
    // `flush()` alone does not touch the WAL buffer.
    storage.compact_wal().unwrap();

    let shard0 = dir.path().join("data").join("vanta.shard0.wal");
    assert!(shard0.exists(), "default layout is 4 shards: {shard0:?}");
    remove_first_frame(&shard0);

    let report = call_wal_verify(&executor, &storage, &cfg);
    assert_eq!(report["ok"], false, "a broken chain is never ok: {report}");
    let shards = report["shards"].as_array().unwrap();
    let tampered: Vec<&serde_json::Value> = shards
        .iter()
        .filter(|s| s["status"] == "tampered")
        .collect();
    assert_eq!(
        tampered.len(),
        1,
        "only the edited shard is tampered: {report}"
    );
    assert_eq!(
        tampered[0]["offset"], 20,
        "offending frame is the header's successor"
    );
    assert_eq!(
        tampered[0]["record"], 1,
        "the first on-disk frame is the offending one (its prev link points at the removed frame)"
    );
    assert!(
        tampered[0]["reason"]
            .as_str()
            .unwrap()
            .contains("link broken"),
        "reason must survive: {report}"
    );
    // The other shards stay verified: the verdict is per shard, not
    // all-or-nothing.
    assert_eq!(
        shards.iter().filter(|s| s["status"] == "verified").count(),
        shards.len() - 1
    );
}
