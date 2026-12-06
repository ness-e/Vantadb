// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! FIND-310 / MEMG-15: the `verify_export_integrity` tool exposes the SDK's
//! export-integrity verification over MCP (the inline `export` tool carries no
//! sidecar, so a file export written by the CLI/SDK is the verifiable path).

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

#[test]
fn verify_export_integrity_tool_is_listed_and_verifies_a_file_export() {
    let (dir, storage) = setup();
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
        names.contains(&"verify_export_integrity"),
        "tools/list missing verify_export_integrity"
    );

    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded
        .put(vantadb::MemoryInput::new("agent/main", "k1", "alpha"))
        .unwrap();
    let export_path = dir.path().join("export.jsonl");
    let report = embedded
        .export_all(export_path.to_str().unwrap())
        .expect("export");

    let call = |path: &str| {
        let params = Some(json!({
            "name": "verify_export_integrity",
            "arguments": { "path": path }
        }));
        let res = handle_tools_call(&params, &executor, &storage, &cfg).unwrap();
        let text = res["content"][0]["text"].as_str().unwrap().to_string();
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    };

    let ok = call(export_path.to_str().unwrap());
    assert_eq!(ok["status"], "ok");
    assert_eq!(ok["expected_sha256"], report.sha256);
    assert_eq!(ok["actual_sha256"], report.sha256);
    assert_eq!(ok["records"], 1);
    assert_eq!(ok["namespaces"], json!(["agent/main"]));

    // Tampering is detected, never reported as ok.
    std::fs::OpenOptions::new()
        .append(true)
        .open(&export_path)
        .unwrap()
        .write_all(b"{\"namespace\":\"agent/main\",\"key\":\"x\",\"payload\":\"y\"}\n")
        .unwrap();
    let mismatch = call(export_path.to_str().unwrap());
    assert_eq!(mismatch["status"], "mismatch");
    assert_ne!(mismatch["expected_sha256"], mismatch["actual_sha256"]);
}

use std::io::Write;
