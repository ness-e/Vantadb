// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
use serde_json::{json, Value};
use std::sync::Arc;
use std::thread;
use tempfile::tempdir;
use vantadb::executor::Executor;
use vantadb::storage::StorageEngine;
use vantadb_mcp::*;

/// API-04: legacy alias names — dispatch-only redirects, never listed in
/// `tools/list`. Kept as constants so the alias literal lives in one place
/// (the contract grep for `"name": "<legacy>"` tool definitions stays clean).
const LEGACY_SEARCH_ALIAS: &str = "search_memory";
const LEGACY_COLLECTION_ALIAS: &str = "collection_list";

/// Most tests in this file exercise the whole surface; pin `full` explicitly
/// (the production default is now `brain` — the profile matrix and the
/// agent-surface smoke live in `test_mcp_tool_profiles` /
/// `test_mcp_agent_default_surface`).
fn default_config() -> vantadb_mcp::McpConfig {
    vantadb_mcp::McpConfig {
        profile: vantadb_mcp::McpProfile::Full,
        ..vantadb_mcp::McpConfig::default()
    }
}

fn setup_storage() -> (tempfile::TempDir, Arc<StorageEngine>) {
    let dir = tempdir().unwrap();
    let db_path = dir.path().to_str().unwrap();
    let storage = StorageEngine::open(db_path).expect("Failed to open StorageEngine");
    (dir, Arc::new(storage))
}

#[test]
fn test_mcp_initialize() {
    // Default (no params) → LATEST 2025-06-18
    let res = handle_initialize(None, &default_config());
    assert!(res.is_ok(), "handle_initialize should succeed");
    let val = res.unwrap();
    assert_eq!(val["protocolVersion"], "2025-06-18");
    assert_eq!(
        val["serverInfo"]["name"],
        vantadb::metadata::MCP_SERVER_INFO_NAME
    );
    assert!(
        val["capabilities"]["tools"].is_object(),
        "capabilities.tools should be an object"
    );
    assert!(
        val["capabilities"]["resources"].is_object(),
        "capabilities.resources should be an object"
    );
    assert!(
        val["capabilities"]["prompts"].is_object(),
        "capabilities.prompts should be an object"
    );
    // FIND-103: recall-first instructions are part of the initialize contract.
    let instructions = val["instructions"]
        .as_str()
        .expect("initialize must carry an `instructions` string (MCP 2025-06-18)");
    assert!(
        !instructions.is_empty(),
        "initialize `instructions` must be non-empty"
    );
    assert!(
        instructions.contains("memory_recall"),
        "initialize `instructions` must state the recall-first policy: {instructions}"
    );
}

#[test]
fn test_mcp_initialize_negotiation() {
    // Client asks 2024-11-05 → echo 2024-11-05 (backward compat)
    let res_old = handle_initialize(
        Some(&json!({"protocolVersion": "2024-11-05"})),
        &default_config(),
    )
    .unwrap();
    assert_eq!(res_old["protocolVersion"], "2024-11-05");

    // Client asks 2025-06-18 → echo 2025-06-18
    let res_new = handle_initialize(
        Some(&json!({"protocolVersion": "2025-06-18"})),
        &default_config(),
    )
    .unwrap();
    assert_eq!(res_new["protocolVersion"], "2025-06-18");

    // Unknown version → fall forward to latest
    let res_unknown = handle_initialize(
        Some(&json!({"protocolVersion": "2099-01-01"})),
        &default_config(),
    )
    .unwrap();
    assert_eq!(res_unknown["protocolVersion"], "2025-06-18");

    // Missing field → latest
    let res_missing = handle_initialize(Some(&json!({})), &default_config()).unwrap();
    assert_eq!(res_missing["protocolVersion"], "2025-06-18");

    // Non-string protocolVersion → latest (no panic)
    let res_bad =
        handle_initialize(Some(&json!({"protocolVersion": 123})), &default_config()).unwrap();
    assert_eq!(res_bad["protocolVersion"], "2025-06-18");
}

#[test]
fn test_mcp_resources_list() {
    let res = handle_resources_list();
    assert!(res.is_ok(), "handle_resources_list should succeed");
    let val = res.unwrap();
    let resources = val["resources"]
        .as_array()
        .expect("Expected resources array");

    let uris: Vec<&str> = resources
        .iter()
        .map(|r| r["uri"].as_str().unwrap())
        .collect();

    assert!(
        uris.contains(&"metrics://"),
        "resources should include metrics:// URI"
    );
    assert!(
        uris.contains(&"schema://"),
        "resources should include schema:// URI"
    );
}

#[test]
fn test_mcp_resources_read() {
    let (_dir, storage) = setup_storage();
    let cfg = default_config();

    // Test metrics://
    let res_metrics = handle_resources_read(&Some(json!({"uri": "metrics://"})), &storage, &cfg);
    assert!(res_metrics.is_ok(), "reading metrics:// should succeed");
    let val_metrics = res_metrics.unwrap();
    assert_eq!(val_metrics["contents"][0]["uri"], "metrics://");
    assert_eq!(val_metrics["contents"][0]["mimeType"], "application/json");
    let text = val_metrics["contents"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("hnsw_nodes_count"),
        "metrics response should contain hnsw_nodes_count"
    );

    // Test invalid URI
    let res_invalid = handle_resources_read(&Some(json!({"uri": "invalid://"})), &storage, &cfg);
    assert!(
        res_invalid.is_err(),
        "reading invalid URI should return an error"
    );
}

#[test]
fn test_mcp_resources_read_schema() {
    let (_dir, storage) = setup_storage();
    let cfg = default_config();

    let res = handle_resources_read(&Some(json!({"uri": "schema://"})), &storage, &cfg);
    assert!(res.is_ok(), "reading schema:// should succeed");
    let val = res.unwrap();
    assert_eq!(val["contents"][0]["uri"], "schema://");
    assert_eq!(val["contents"][0]["mimeType"], "application/json");
    let text = val["contents"][0]["text"].as_str().unwrap();
    let schema: Value = serde_json::from_str(text).expect("schema payload should be valid JSON");

    // vector_index block: HNSW config + format version
    let vector_index = &schema["vector_index"];
    assert_eq!(vector_index["type"], "HNSW");
    assert_eq!(
        vector_index["format_version"],
        vantadb::VECTOR_INDEX_VERSION,
        "schema should report the compiled vector index format version"
    );
    let config = &vector_index["config"];
    assert!(
        config["m"].is_u64() && config["m"].as_u64().unwrap() > 0,
        "HNSW config should expose m"
    );
    assert!(
        config["ef_construction"].is_u64(),
        "HNSW config should expose ef_construction"
    );
    assert!(
        config["ef_search"].is_u64(),
        "HNSW config should expose ef_search"
    );
    assert!(
        config["distance_metric"].is_string(),
        "HNSW config should expose distance_metric"
    );

    // text_index block: schema version + tokenizer
    let text_index = &schema["text_index"];
    assert!(
        text_index["schema_version"].is_u64(),
        "schema should expose text index schema version"
    );
    assert!(
        text_index["tokenizer"]["name"].is_string(),
        "schema should expose tokenizer name"
    );
    assert!(
        text_index["tokenizer"]["version"].is_u64(),
        "schema should expose tokenizer version"
    );
}

#[test]
fn test_mcp_resources_read_operating_manual() {
    let (_dir, storage) = setup_storage();
    let cfg = default_config();

    let res = handle_resources_read(
        &Some(json!({"uri": "vanta://brain/operating-manual"})),
        &storage,
        &cfg,
    );
    assert!(
        res.is_ok(),
        "reading vanta://brain/operating-manual should succeed"
    );
    let val = res.unwrap();
    assert_eq!(val["contents"][0]["uri"], "vanta://brain/operating-manual");
    assert_eq!(val["contents"][0]["mimeType"], "text/markdown");
    let text = val["contents"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("16 compact cognitive tools"),
        "manual must reference 16 compact cognitive tools"
    );
    assert!(
        text.contains("query_iql"),
        "manual must reference query_iql"
    );
    assert!(
        text.contains("bugfix_record"),
        "manual must reference bugfix_record"
    );
    assert!(
        text.contains("bugfix_query"),
        "manual must reference bugfix_query"
    );
    assert!(
        text.contains("memory_dream"),
        "manual must reference memory_dream"
    );
}

#[test]
fn test_mcp_prompts_list() {
    let res = handle_prompts_list();
    assert!(res.is_ok(), "handle_prompts_list should succeed");
    let val = res.unwrap();
    let prompts = val["prompts"].as_array().expect("Expected prompts array");

    let names: Vec<&str> = prompts
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();

    assert!(
        names.contains(&"recall_search"),
        "prompts should include recall_search (API-04 canonical name)"
    );
    assert!(
        !names.contains(&"search_memory"),
        "no prompt may shadow a tool name (API-04)"
    );
    assert!(
        names.contains(&"analyze_namespace"),
        "prompts should include analyze_namespace"
    );
    assert!(
        names.contains(&"summarize_context"),
        "prompts should include summarize_context"
    );
    assert!(
        names.contains(&"query_builder"),
        "prompts should include query_builder"
    );
}

#[test]
fn test_mcp_prompts_get() {
    // search_memory prompt
    let res_search = handle_prompts_get(Some(&json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "agent_mem",
            "query": "learning rust"
        }
    })));
    assert!(
        res_search.is_ok(),
        "handle_prompts_get for search_memory should succeed"
    );
    let val_search = res_search.unwrap();
    let msg = val_search["messages"][0]["content"]["text"]
        .as_str()
        .unwrap();
    assert!(
        msg.contains("agent_mem"),
        "search_memory prompt should include namespace 'agent_mem'"
    );
    assert!(
        msg.contains("learning rust"),
        "search_memory prompt should include query 'learning rust'"
    );
    // FIND-103: recall-first workflow is part of the prompt contract.
    assert!(
        msg.contains("memory_recall"),
        "search_memory prompt must state the recall-first workflow: {msg}"
    );
    assert!(
        msg.contains("created_at_ms"),
        "search_memory prompt must document the honest temporal path: {msg}"
    );

    // analyze_namespace prompt
    let res_analyze = handle_prompts_get(Some(&json!({
        "name": "analyze_namespace",
        "arguments": {
            "namespace": "billing"
        }
    })));
    assert!(
        res_analyze.is_ok(),
        "handle_prompts_get for analyze_namespace should succeed"
    );
    let val_analyze = res_analyze.unwrap();
    let msg_analyze = val_analyze["messages"][0]["content"]["text"]
        .as_str()
        .unwrap();
    assert!(
        msg_analyze.contains("billing"),
        "analyze_namespace prompt should include namespace 'billing'"
    );

    // summarize_context prompt
    let res_sum = handle_prompts_get(Some(&json!({
        "name": "summarize_context",
        "arguments": {
            "namespace": "chat",
            "limit": 5
        }
    })));
    assert!(
        res_sum.is_ok(),
        "handle_prompts_get for summarize_context should succeed"
    );
    let val_sum = res_sum.unwrap();
    let msg_sum = val_sum["messages"][0]["content"]["text"].as_str().unwrap();
    assert!(
        msg_sum.contains("chat"),
        "summarize_context prompt should include namespace 'chat'"
    );
    assert!(
        msg_sum.contains("5"),
        "summarize_context prompt should include limit 5"
    );

    // query_builder prompt
    let res_qb = handle_prompts_get(Some(&json!({
        "name": "query_builder",
        "arguments": {
            "operation": "SELECT",
            "target": "nodes",
            "conditions": "tier = 'Cold'"
        }
    })));
    assert!(
        res_qb.is_ok(),
        "handle_prompts_get for query_builder should succeed"
    );
    let val_qb = res_qb.unwrap();
    let msg_qb = val_qb["messages"][0]["content"]["text"].as_str().unwrap();
    assert!(
        msg_qb.contains("SELECT"),
        "query_builder prompt should include operation SELECT"
    );
    assert!(
        msg_qb.contains("nodes"),
        "query_builder prompt should include target nodes"
    );
    assert!(
        msg_qb.contains("tier = 'Cold'"),
        "query_builder prompt should include conditions"
    );
}

#[test]
fn test_mcp_tools_list() {
    let res = handle_tools_list(&default_config());
    assert!(res.is_ok(), "handle_tools_list should succeed");
    let val = res.unwrap();
    let tools = val["tools"].as_array().expect("Expected tools array");

    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();

    assert!(
        names.contains(&"memory_put"),
        "tools should include memory_put"
    );
    assert!(
        names.contains(&"memory_get"),
        "tools should include memory_get"
    );
    assert!(
        names.contains(&"memory_delete"),
        "tools should include memory_delete"
    );
    assert!(
        names.contains(&"memory_list"),
        "tools should include memory_list"
    );
    assert!(
        names.contains(&"memory_list_namespaces"),
        "tools should include memory_list_namespaces"
    );
    assert!(
        names.contains(&"query_iql"),
        "tools should include query_iql"
    );
    assert!(
        names.contains(&"search_semantic"),
        "tools should include search_semantic"
    );
    // API-04: canonical `memory_search` is listed; the legacy alias is
    // dispatch-only (not listed).
    assert!(
        !names.contains(&"search_memory"),
        "search_memory must not be listed (legacy alias, API-04)"
    );
    assert!(
        names.contains(&"memory_search"),
        "tools should include memory_search (MEM-59 canonical name)"
    );
    assert!(
        names.contains(&"memory_recall"),
        "tools should include memory_recall (MEM-59)"
    );
    assert!(
        names.contains(&"get_node_neighbors"),
        "tools should include get_node_neighbors"
    );
    assert!(
        names.contains(&"inject_context"),
        "tools should include inject_context"
    );
    assert!(
        names.contains(&"read_axioms"),
        "tools should include read_axioms"
    );
    assert!(
        names.contains(&"write_axiom"),
        "tools should include write_axiom"
    );
    assert!(
        names.contains(&"delete_axiom"),
        "tools should include delete_axiom"
    );
    for maintenance in ["purge_expired", "compact_wal", "flush", "compact_layout"] {
        assert!(
            names.contains(&maintenance),
            "tools should include {maintenance}"
        );
    }
}

#[test]
fn test_mcp_axiom_write_delete_round_trip_and_iron_intact() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    // Helper to parse the text content of a tool result as a JSON value.
    fn text_of(res: Result<Value, Value>) -> Value {
        let val = res.expect("tool call should succeed");
        let text = val["content"][0]["text"].as_str().expect("text content");
        serde_json::from_str(text).expect("parse JSON")
    }

    // Baseline: the 4 Iron Axioms, ids 1-4.
    let read = Some(json!({"name": "read_axioms", "arguments": {}}));
    let base = text_of(handle_tools_call(&read, &executor, &storage, &cfg));
    let base_arr = base.as_array().unwrap();
    assert_eq!(base_arr.len(), 4, "baseline has 4 Iron Axioms");
    assert_eq!(base_arr[0]["id"], 1);
    assert_eq!(base_arr[0]["name"], "Topological Axiom");

    // write_axiom — upsert a new agent axiom.
    let write = Some(json!({
        "name": "write_axiom",
        "arguments": {
            "name": "NoMutation",
            "description": "Memory records must not be mutated in place."
        }
    }));
    let written = text_of(handle_tools_call(&write, &executor, &storage, &cfg));
    assert_eq!(written["name"], "NoMutation");
    assert_eq!(
        written["description"],
        "Memory records must not be mutated in place."
    );
    let new_id = written["id"].as_u64().expect("numeric id");
    assert!(
        new_id > 4,
        "agent axiom id ({new_id}) is above the Iron Axioms (1-4)"
    );

    // read_axioms now includes the agent axiom AND the Iron Axioms intact.
    let after = text_of(handle_tools_call(&read, &executor, &storage, &cfg));
    let arr = after.as_array().unwrap();
    assert_eq!(arr.len(), 5);
    let ids: Vec<u64> = arr.iter().filter_map(|a| a["id"].as_u64()).collect();
    for iron in 1..=4u64 {
        assert!(ids.contains(&iron), "Iron Axiom id {iron} is intact");
    }
    assert!(arr.iter().any(|a| a["name"] == "NoMutation"));

    // delete_axiom — removes only the agent axiom.
    let del = Some(json!({"name": "delete_axiom", "arguments": {"name": "NoMutation"}}));
    let deleted = text_of(handle_tools_call(&del, &executor, &storage, &cfg));
    assert_eq!(deleted["deleted"], true);

    // Back to baseline: only the 4 Iron Axioms remain.
    let final_v = text_of(handle_tools_call(&read, &executor, &storage, &cfg));
    assert_eq!(final_v.as_array().unwrap().len(), 4);

    // Deleting an unknown axiom reports deleted:false without error.
    let del_missing = Some(json!({"name": "delete_axiom", "arguments": {"name": "DoesNotExist"}}));
    let missing = text_of(handle_tools_call(&del_missing, &executor, &storage, &cfg));
    assert_eq!(missing["deleted"], false);
}

#[test]
fn test_mcp_axiom_write_validation_errors() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    // Empty name → JSON-RPC Err (invalid_params).
    let bad_name =
        Some(json!({"name": "write_axiom", "arguments": {"name": "", "description": "x"}}));
    let res = handle_tools_call(&bad_name, &executor, &storage, &cfg);
    assert!(res.is_err(), "empty axiom name should be rejected");

    // Empty/whitespace-only description → JSON-RPC Err.
    let bad_desc =
        Some(json!({"name": "write_axiom", "arguments": {"name": "A", "description": "   "}}));
    let res = handle_tools_call(&bad_desc, &executor, &storage, &cfg);
    assert!(
        res.is_err(),
        "whitespace-only description should be rejected"
    );
}

#[test]
fn test_mcp_tool_flow_crud() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // 1. memory_put
    let put_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "test_ns",
            "key": "user_status",
            "payload": "User is currently active and coding in Rust",
            "metadata": {
                "priority": 1,
                "verified": true
            }
        }
    }));

    let put_res = handle_tools_call(&put_params, &executor, &storage, &default_config());
    assert!(put_res.is_ok(), "memory_put tool call should succeed");
    let put_val = put_res.unwrap();
    assert!(
        put_val["isError"].is_null(),
        "memory_put should not indicate an error"
    );
    let put_text = put_val["content"][0]["text"].as_str().unwrap();
    assert!(
        put_text.contains("user_status"),
        "memory_put response should contain key 'user_status'"
    );
    assert!(
        put_text.contains("test_ns"),
        "memory_put response should contain namespace 'test_ns'"
    );

    // 2. memory_get
    let get_params = Some(json!({
        "name": "memory_get",
        "arguments": {
            "namespace": "test_ns",
            "key": "user_status"
        }
    }));
    let get_res = handle_tools_call(&get_params, &executor, &storage, &default_config());
    assert!(get_res.is_ok(), "memory_get tool call should succeed");
    let get_val = get_res.unwrap();
    assert!(
        get_val["isError"].is_null(),
        "memory_get should not indicate an error"
    );
    let get_text = get_val["content"][0]["text"].as_str().unwrap();
    assert!(
        get_text.contains("active and coding in Rust"),
        "memory_get response should contain stored payload"
    );

    // 3. memory_list
    let list_params = Some(json!({
        "name": "memory_list",
        "arguments": {
            "namespace": "test_ns"
        }
    }));
    let list_res = handle_tools_call(&list_params, &executor, &storage, &default_config());
    assert!(list_res.is_ok(), "memory_list tool call should succeed");
    let list_val = list_res.unwrap();
    assert!(
        list_val["isError"].is_null(),
        "memory_list should not indicate an error"
    );
    let list_text = list_val["content"][0]["text"].as_str().unwrap();
    assert!(
        list_text.contains("user_status"),
        "memory_list response should contain key 'user_status'"
    );

    // 4. memory_list_namespaces
    let ns_params = Some(json!({
        "name": "memory_list_namespaces",
        "arguments": {}
    }));
    let ns_res = handle_tools_call(&ns_params, &executor, &storage, &default_config());
    assert!(
        ns_res.is_ok(),
        "memory_list_namespaces tool call should succeed"
    );
    let ns_val = ns_res.unwrap();
    assert!(
        ns_val["isError"].is_null(),
        "memory_list_namespaces should not indicate an error"
    );
    let ns_text = ns_val["content"][0]["text"].as_str().unwrap();
    assert!(
        ns_text.contains("test_ns"),
        "memory_list_namespaces response should include 'test_ns'"
    );

    // 5. memory_delete
    let del_params = Some(json!({
        "name": "memory_delete",
        "arguments": {
            "namespace": "test_ns",
            "key": "user_status"
        }
    }));
    let del_res = handle_tools_call(&del_params, &executor, &storage, &default_config());
    assert!(del_res.is_ok(), "memory_delete tool call should succeed");
    let del_val = del_res.unwrap();
    assert!(
        del_val["isError"].is_null(),
        "memory_delete should not indicate an error"
    );
    let del_text = del_val["content"][0]["text"].as_str().unwrap();
    assert!(
        del_text.contains("\"deleted\":true"),
        "memory_delete response should indicate deleted:true"
    );

    // 6. Verify get after delete
    let get_res_after = handle_tools_call(&get_params, &executor, &storage, &default_config());
    assert!(
        get_res_after.is_ok(),
        "memory_get after delete should still return a response"
    );
    let get_val_after = get_res_after.unwrap();
    assert_eq!(get_val_after["isError"], true);
}

/// VER-02: `memory_delete {attest:true}` returns the purge certificate
/// (per-surface inventory + integrity hash + VER-01 chain reference).
#[test]
fn test_memory_delete_attest_emits_purge_certificate() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let put = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "cert_ns",
            "key": "cert_key",
            "payload": "certified delete target",
            "metadata": { "stage": 3 }
        }
    }));
    let put_res = handle_tools_call(&put, &executor, &storage, &default_config());
    assert!(put_res.is_ok(), "memory_put should succeed");
    assert!(put_res.unwrap()["isError"].is_null());

    let del = Some(json!({
        "name": "memory_delete",
        "arguments": { "namespace": "cert_ns", "key": "cert_key", "attest": true }
    }));
    let del_res =
        handle_tools_call(&del, &executor, &storage, &default_config()).expect("tool call");
    assert!(
        del_res["isError"].is_null(),
        "attested delete must not error: {del_res}"
    );
    let text = del_res["content"][0]["text"].as_str().unwrap();
    let payload: Value = serde_json::from_str(text).expect("delete response is JSON");

    assert_eq!(payload["deleted"], json!(true));
    let cert = &payload["certificate"];
    assert_eq!(cert["schema_version"], json!(1));
    assert_eq!(cert["status"], json!("purged"));
    assert_eq!(
        cert["integrity"]["sha256"].as_str().unwrap().len(),
        64,
        "certificate must carry the hex SHA-256 integrity hash"
    );
    assert!(
        cert["surfaces"]
            .as_array()
            .unwrap()
            .iter()
            .all(|surface| surface["residues"] == json!(0)),
        "all surfaces must report 0 residues: {cert}"
    );
    assert_eq!(cert["chain"]["chained"], json!(true));
    assert_eq!(cert["chain"]["format_version"], json!(3));
}

/// VER-10: `memory_put {attest:true}` returns a write receipt that verifies
/// through the SDK (the MCP response is the JSON document; verification is
/// the same `Embedded::verify_write_receipt` the Rust API exposes).
#[test]
fn test_memory_put_attest_emits_verifiable_write_receipt() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let put = Some(json!({
        "name": "memory_put",
        "arguments": { "namespace": "wr_ns", "key": "wr_key", "payload": "attest me", "attest": true }
    }));
    let res = handle_tools_call(&put, &executor, &storage, &default_config()).expect("tool call");
    assert!(
        res["isError"].is_null(),
        "attested put must not error: {res}"
    );
    let payload: Value =
        serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).expect("put JSON");
    assert_eq!(payload["namespace"], json!("wr_ns"));
    assert_eq!(payload["key"], json!("wr_key"));
    let receipt = &payload["receipt"];
    assert_eq!(receipt["schema_version"], json!(1));
    assert_eq!(receipt["status"], json!("recorded"));
    assert_eq!(
        receipt["integrity"]["sha256"].as_str().unwrap().len(),
        64,
        "receipt must carry the hex SHA-256 integrity hash"
    );

    let db = vantadb::Embedded::from_engine(storage.clone());
    let json = serde_json::to_string(receipt).expect("serialize receipt");
    let verification = db
        .verify_write_receipt(&json)
        .expect("MCP-emitted receipt must verify against the live record");
    assert_eq!(verification.content, "match");

    // Tampered → integrity failure (the receipt is not a blind echo).
    let mut tampered = receipt.clone();
    tampered["version"] = json!(99);
    let err = db
        .verify_write_receipt(&tampered.to_string())
        .expect_err("tampered receipt must NOT verify");
    assert!(
        err.to_string().contains("integrity"),
        "error must name the integrity failure, got: {err}"
    );
}

/// VER-10 batch: `memory_put_batch {attest:true}` returns one receipt per
/// record (parallel `receipts`), each verifiable; a re-put invalidates it.
#[test]
fn test_memory_put_batch_attest_emits_one_receipt_per_record() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let put = Some(json!({
        "name": "memory_put_batch",
        "arguments": {
            "attest": true,
            "inputs": [
                { "namespace": "wrb_ns", "key": "k1", "payload": "one" },
                { "namespace": "wrb_ns", "key": "k2", "payload": "two" }
            ]
        }
    }));
    let res = handle_tools_call(&put, &executor, &storage, &default_config()).expect("tool call");
    assert!(
        res["isError"].is_null(),
        "attested batch must not error: {res}"
    );
    let payload: Value =
        serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).expect("batch JSON");
    let records = payload["records"].as_array().expect("records");
    let receipts = payload["receipts"].as_array().expect("receipts");
    assert_eq!(records.len(), 2, "records shape is preserved");
    assert_eq!(receipts.len(), 2, "one receipt per record");

    let db = vantadb::Embedded::from_engine(storage.clone());
    for receipt in receipts {
        let json = serde_json::to_string(receipt).expect("serialize");
        let verification = db
            .verify_write_receipt(&json)
            .expect("batch receipt must verify");
        assert_eq!(verification.content, "match");
    }

    // A re-put of the first key invalidates its receipt (point-in-time).
    let reput = Some(json!({
        "name": "memory_put",
        "arguments": { "namespace": "wrb_ns", "key": "k1", "payload": "changed" }
    }));
    handle_tools_call(&reput, &executor, &storage, &default_config()).expect("re-put");
    let err = db
        .verify_write_receipt(&serde_json::to_string(&receipts[0]).expect("serialize"))
        .expect_err("stale receipt must NOT verify after re-put");
    assert!(
        err.to_string().contains("content"),
        "error must name the content mismatch, got: {err}"
    );
}

/// DIST-16: `memory_verify_certificate` closes the VER-02 loop opened by
/// `memory_delete {attest:true}` — verifies the certificate against the live
/// database with a typed result. Parity contract: the tool must reproduce
/// byte-for-byte the SDK verdict (`Embedded::verify_purge_certificate`, the
/// same function the CLI `certificate verify` calls, crud.rs:572) for the same
/// certificate, and accept the `{deleted, certificate}` envelope exactly like
/// the CLI does (crud.rs:561-570).
#[test]
fn test_mcp_memory_verify_certificate_valid_typed_and_parity() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Arrange: put + attested delete → VER-02 certificate (emit path).
    let put = Some(json!({
        "name": "memory_put",
        "arguments": { "namespace": "vcert_ns", "key": "vcert_key", "payload": "verify me" }
    }));
    let put_res = handle_tools_call(&put, &executor, &storage, &default_config()).unwrap();
    assert!(put_res["isError"].is_null(), "put failed: {put_res}");

    let del = Some(json!({
        "name": "memory_delete",
        "arguments": { "namespace": "vcert_ns", "key": "vcert_key", "attest": true }
    }));
    let del_res = handle_tools_call(&del, &executor, &storage, &default_config()).unwrap();
    assert!(
        del_res["isError"].is_null(),
        "attested delete failed: {del_res}"
    );
    let del_payload: Value =
        serde_json::from_str(del_res["content"][0]["text"].as_str().unwrap()).unwrap();
    let cert = del_payload["certificate"].clone();

    // SDK reference verdict — the same core function the CLI verifies with.
    let sdk = vantadb::Embedded::from_engine(storage.clone());
    let expected = sdk
        .verify_purge_certificate(&cert.to_string())
        .expect("SDK verifies the fresh certificate");

    // Act 1: certificate as a JSON object → typed structuredContent.
    let verify = Some(json!({
        "name": "memory_verify_certificate",
        "arguments": { "certificate": cert.clone() }
    }));
    let res =
        handle_tools_call(&verify, &executor, &storage, &default_config()).expect("tool call");
    assert!(
        res["isError"].is_null(),
        "valid certificate must not error: {res}"
    );
    let sc = &res["structuredContent"];
    assert_eq!(sc["valid"], json!(true), "typed valid flag: {sc}");
    assert_eq!(
        sc["verification"],
        serde_json::to_value(&expected).unwrap(),
        "MCP verdict must equal the SDK/CLI verdict for the same certificate"
    );

    // Act 2: the `{deleted, certificate}` envelope round-trips (CLI parity).
    let envelope_verify = Some(json!({
        "name": "memory_verify_certificate",
        "arguments": { "certificate": del_payload.clone() }
    }));
    let env_res = handle_tools_call(&envelope_verify, &executor, &storage, &default_config())
        .expect("tool call");
    assert!(
        env_res["isError"].is_null(),
        "envelope must verify: {env_res}"
    );
    assert_eq!(
        env_res["structuredContent"]["verification"],
        sc["verification"]
    );

    // Act 3: certificate as a JSON string.
    let string_verify = Some(json!({
        "name": "memory_verify_certificate",
        "arguments": { "certificate": cert.to_string() }
    }));
    let str_res = handle_tools_call(&string_verify, &executor, &storage, &default_config())
        .expect("tool call");
    assert!(
        str_res["isError"].is_null(),
        "string certificate must verify: {str_res}"
    );
    assert_eq!(
        str_res["structuredContent"]["verification"],
        sc["verification"]
    );

    // Act 4: the attested-delete response text (the envelope serialized as a
    // string) round-trips like the CLI reading the same content from a file
    // (crud.rs:563-570) — the string branch unwraps it too.
    let envelope_str_verify = Some(json!({
        "name": "memory_verify_certificate",
        "arguments": { "certificate": del_res["content"][0]["text"].clone() }
    }));
    let env_str_res =
        handle_tools_call(&envelope_str_verify, &executor, &storage, &default_config())
            .expect("tool call");
    assert!(
        env_str_res["isError"].is_null(),
        "string envelope must verify (CLI parity): {env_str_res}"
    );
    assert_eq!(
        env_str_res["structuredContent"]["verification"],
        sc["verification"]
    );
}

/// DIST-16: invalid certificates fail with the typed ERR-MCP-01 envelope —
/// never a free-form string. Tampered → VANTADB_VALIDATION_ERROR (-32009);
/// malformed JSON → the core's Serialization code (VANTADB_CORRUPT, error.rs
/// :386-389); missing argument → JSON-RPC invalid_params (-32602).
#[test]
fn test_mcp_memory_verify_certificate_rejects_tampered_and_garbage() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let put = Some(json!({
        "name": "memory_put",
        "arguments": { "namespace": "vcert_ns2", "key": "k2", "payload": "tamper target" }
    }));
    handle_tools_call(&put, &executor, &storage, &default_config()).unwrap();
    let del = Some(json!({
        "name": "memory_delete",
        "arguments": { "namespace": "vcert_ns2", "key": "k2", "attest": true }
    }));
    let del_res = handle_tools_call(&del, &executor, &storage, &default_config()).unwrap();
    let del_payload: Value =
        serde_json::from_str(del_res["content"][0]["text"].as_str().unwrap()).unwrap();
    let mut cert = del_payload["certificate"].clone();

    // Tamper: edit a field without recomputing the integrity hash.
    cert["namespace"] = json!("other_ns");
    let verify = Some(json!({
        "name": "memory_verify_certificate",
        "arguments": { "certificate": cert }
    }));
    let res =
        handle_tools_call(&verify, &executor, &storage, &default_config()).expect("tool call");
    assert_eq!(
        res["isError"],
        json!(true),
        "tampered certificate must be isError: {res}"
    );
    let err: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap())
        .expect("error content is the typed JSON envelope");
    assert_eq!(
        err["data"]["code"],
        json!("VANTADB_VALIDATION_ERROR"),
        "typed envelope code: {err}"
    );
    assert_eq!(err["code"], json!(-32009), "JSON-RPC code mapping: {err}");

    // Garbage: not even JSON → typed core error, not a string.
    let garbage = Some(json!({
        "name": "memory_verify_certificate",
        "arguments": { "certificate": "{not json" }
    }));
    let gres =
        handle_tools_call(&garbage, &executor, &storage, &default_config()).expect("tool call");
    assert_eq!(
        gres["isError"],
        json!(true),
        "garbage must be isError: {gres}"
    );
    let gerr: Value =
        serde_json::from_str(gres["content"][0]["text"].as_str().unwrap()).expect("typed envelope");
    assert_eq!(
        gerr["data"]["code"],
        json!("VANTADB_CORRUPT"),
        "malformed JSON maps through the core's Serialization code: {gerr}"
    );

    // Missing argument → JSON-RPC invalid_params, before any engine work.
    let missing = Some(json!({
        "name": "memory_verify_certificate",
        "arguments": {}
    }));
    let merr = handle_tools_call(&missing, &executor, &storage, &default_config())
        .expect_err("missing certificate is invalid params");
    assert_eq!(merr["code"], json!(-32602), "missing arg: {merr}");
}

#[test]
fn test_mcp_tool_query_iql() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Execute an INSERT via IQL syntax
    let iql_write = Some(json!({
        "name": "query_iql",
        "arguments": {
            "query": "INSERT NODE#999 TYPE TestNode { tier: \"Cold\" }"
        }
    }));
    let write_res = handle_tools_call(&iql_write, &executor, &storage, &default_config());
    assert!(write_res.is_ok(), "IQL INSERT should succeed");
    let write_val = write_res.unwrap();
    assert!(
        write_val["isError"].is_null(),
        "INSERT should not return isError"
    );
    let write_text = write_val["content"][0]["text"].as_str().unwrap();
    assert!(
        write_text.contains("999"),
        "Response should contain node_id 999"
    );
    assert!(
        write_text.contains("node_id"),
        "Response should contain 'node_id' key"
    );

    // Execute a READ query via IQL syntax (FROM NODE#id)
    let iql_read = Some(json!({
        "name": "query_iql",
        "arguments": {
            "query": "FROM NODE#999"
        }
    }));
    let read_res = handle_tools_call(&iql_read, &executor, &storage, &default_config());
    assert!(read_res.is_ok(), "IQL FROM query should succeed");
    let read_val = read_res.unwrap();
    assert!(
        read_val["isError"].is_null(),
        "FROM query should not return isError"
    );
    let read_text = read_val["content"][0]["text"].as_str().unwrap();
    assert!(
        read_text.contains("999"),
        "Read result should contain node ID 999"
    );
    assert!(
        read_text.contains("Cold"),
        "Read result should contain tier value 'Cold'"
    );
}

/// MCP-27 + MCP-29: documents the chosen IQL semantics.
///
/// Memory records written via `memory_put` live as internal nodes with
/// reserved `__vanta_*` fields and no `type` field. Since MCP-29 each
/// namespace is exposed as an IQL table named by its sanitized form
/// (`/` and `-` map to `_`, leading digit/dot gets a `_` prefix), so
/// `SELECT * FROM <ns>` reaches the records — legacy records included,
/// no migration. Graph nodes created via `INSERT NODE ... TYPE <Type>`
/// keep working unchanged.
#[test]
fn test_query_iql_memory_namespaces_are_queryable_tables_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // 1) memory_put succeeds...
    let put = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "ProbeNs",
            "key": "k1",
            "payload": "hello world"
        }
    }));
    let put_res = handle_tools_call(&put, &executor, &storage, &default_config());
    assert!(put_res.is_ok(), "memory_put should succeed");
    assert!(
        put_res.unwrap()["isError"].is_null(),
        "memory_put should not error"
    );

    // 2) ...and the namespace IS an IQL table now (MCP-29).
    let scan_ns = Some(json!({
        "name": "query_iql",
        "arguments": { "query": "SELECT * FROM ProbeNs" }
    }));
    let res_ns = handle_tools_call(&scan_ns, &executor, &storage, &default_config()).unwrap();
    assert!(
        res_ns["isError"].is_null(),
        "scanning a namespace should not error, got: {}",
        res_ns["content"][0]["text"]
    );
    let ns_text = res_ns["content"][0]["text"].as_str().unwrap();
    assert!(
        ns_text.contains("k1") && ns_text.contains("hello world"),
        "SELECT * FROM ProbeNs must return the memory record, got: {ns_text}"
    );

    // 2b) Namespace with `/` is reachable via its sanitized table name.
    let put_slash = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "mmd/s1/history",
            "key": "k2",
            "payload": "slashed"
        }
    }));
    let put_slash_res =
        handle_tools_call(&put_slash, &executor, &storage, &default_config()).unwrap();
    assert!(
        put_slash_res["isError"].is_null(),
        "memory_put with slashed namespace should not error"
    );
    let scan_slash = Some(json!({
        "name": "query_iql",
        "arguments": { "query": "SELECT * FROM mmd_s1_history" }
    }));
    let res_slash = handle_tools_call(&scan_slash, &executor, &storage, &default_config()).unwrap();
    assert!(res_slash["isError"].is_null());
    let slash_text = res_slash["content"][0]["text"].as_str().unwrap();
    assert!(
        slash_text.contains("k2"),
        "sanitized table must reach slashed namespace records, got: {slash_text}"
    );

    // 3) Graph-node round-trip keeps working end to end from the agent
    //    channel: INSERT via query_iql → SELECT by TYPE returns the node.
    let insert = Some(json!({
        "name": "query_iql",
        "arguments": {
            "query": "INSERT NODE#777 TYPE ProbeType { label: \"graph node\" }"
        }
    }));
    let ins_res = handle_tools_call(&insert, &executor, &storage, &default_config()).unwrap();
    assert!(
        ins_res["isError"].is_null(),
        "IQL INSERT should succeed, got: {}",
        ins_res["content"][0]["text"]
    );

    let select = Some(json!({
        "name": "query_iql",
        "arguments": { "query": "SELECT * FROM ProbeType" }
    }));
    let sel_res = handle_tools_call(&select, &executor, &storage, &default_config()).unwrap();
    assert!(
        sel_res["isError"].is_null(),
        "typed SELECT should not error"
    );
    let text = sel_res["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("777") && text.contains("ProbeType"),
        "SELECT * FROM ProbeType should return the inserted node, got: {text}"
    );
}

#[test]
fn test_mcp_query_iql_sanitization() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // API-04: param-level failures are JSON-RPC invalid-params (-32602),
    // never isError content — the LLM client branches on the error channel.
    let empty_query = Some(json!({
        "name": "query_iql",
        "arguments": {
            "query": "   "
        }
    }));
    let err_empty = handle_tools_call(&empty_query, &executor, &storage, &default_config())
        .expect_err("empty query must be invalid params");
    assert_eq!(err_empty["code"], -32602);
    assert!(
        err_empty["message"]
            .as_str()
            .unwrap()
            .contains("cannot be empty"),
        "unexpected message: {err_empty}"
    );
    assert_eq!(err_empty["data"]["code"], "VANTADB_VALIDATION_ERROR");

    // Test null byte injection rejection
    let null_byte_query = Some(json!({
        "name": "query_iql",
        "arguments": {
            "query": "FROM NODE#1\0; DROP TABLE"
        }
    }));
    let err_null = handle_tools_call(&null_byte_query, &executor, &storage, &default_config())
        .expect_err("NUL query must be invalid params");
    assert_eq!(err_null["code"], -32602);
    assert!(
        err_null["message"]
            .as_str()
            .unwrap()
            .contains("invalid null bytes"),
        "unexpected message: {err_null}"
    );
}

#[test]
fn test_mcp_tool_search() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Insert some memories with vectors
    let v1 = vec![1.0, 0.0, 0.0];
    let v2 = vec![0.0, 1.0, 0.0];

    let put_params_1 = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "search_ns",
            "key": "vector_x",
            "payload": "Point X axis",
            "vector": v1
        }
    }));
    handle_tools_call(&put_params_1, &executor, &storage, &default_config()).unwrap();

    let put_params_2 = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "search_ns",
            "key": "vector_y",
            "payload": "Point Y axis",
            "vector": v2
        }
    }));
    handle_tools_call(&put_params_2, &executor, &storage, &default_config()).unwrap();

    // Test search_semantic (raw vector index)
    let search_sem_params = Some(json!({
        "name": "search_semantic",
        "arguments": {
            "vector": [0.9, 0.1, 0.0],
            "k": 1
        }
    }));
    let sem_res = handle_tools_call(&search_sem_params, &executor, &storage, &default_config());
    assert!(sem_res.is_ok(), "search_semantic tool call should succeed");
    let sem_val = sem_res.unwrap();
    let sem_text = sem_val["content"][0]["text"].as_str().unwrap();
    // Raw search returns node hits
    assert!(
        sem_text.contains("score") || sem_text.contains("id"),
        "search_semantic response should contain 'score' or 'id'"
    );

    // Test search_memory (vector-only path, no text index dependency)
    let search_mem_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "search_ns",
            "query_vector": [0.95, 0.05, 0.0],
            "top_k": 2
        }
    }));
    let mem_res = handle_tools_call(&search_mem_params, &executor, &storage, &default_config());
    assert!(mem_res.is_ok(), "search_memory tool call should succeed");
    let mem_val = mem_res.unwrap();
    // search_memory should return a valid response (even if empty for vector-only without text index)
    assert!(
        mem_val["isError"].is_null() || mem_val["content"][0]["text"].is_string(),
        "search_memory response should have no error or valid text content"
    );
}

// ── MEM-02: search_profile passthrough + paridad IQL/API/MCP (D13/D19) ─────
//
// The MCP search_memory tool must behave EXACTLY like the native API for the
// same SearchProfileConfig (same struct, same serde shape → passthrough) and
// force the same retrieval channels the IQL PROFILE clause forces. Exact
// score parity MCP↔IQL is NOT asserted: IQL text matching is a scan +
// `text_contains_query` substring filter (src/physical_plan/filter.rs) while
// the SDK uses BM25 postings (src/sdk/search/lexical.rs) — mechanically
// different engines by design (planner.rs `ponytail:` note: IQL applies mode
// only; rrf_k/candidate_k are SDK-side). Parity is asserted where the
// channels are semantically comparable: exact passthrough MCP↔API, and
// mode-driven channel selection identical in all three.

fn hits_from_mcp_search(res: Value) -> Vec<(String, f32)> {
    let text = res["content"][0]["text"]
        .as_str()
        .expect("search_memory text content");
    let hits: Vec<Value> = serde_json::from_str(text).expect("hits JSON");
    hits.iter()
        .map(|h| {
            let key = h["record"]["key"].as_str().unwrap_or_default().to_string();
            let score = h["score"].as_f64().unwrap_or(0.0) as f32;
            (key, score)
        })
        .collect()
}

fn error_text_from(res: Result<Value, Value>) -> String {
    match res {
        Ok(v) => v["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        Err(v) => v["message"].as_str().unwrap_or_default().to_string(),
    }
}

#[test]
fn test_search_profile_mcp_passthrough_parity_with_native() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Seed via the MCP memory_put path (same write pipeline as the SDK).
    for (key, payload, vec) in [
        ("a", "cat chases mouse", vec![1.0, 0.0, 0.0]),
        ("b", "dog sleeps all day", vec![0.0, 1.0, 0.0]),
        ("c", "cat food recipe", vec![0.5, 0.5, 0.0]),
    ] {
        let put_params = Some(json!({
            "name": "memory_put",
            "arguments": { "namespace": "parity_ns", "key": key, "payload": payload, "vector": vec }
        }));
        handle_tools_call(&put_params, &executor, &storage, &default_config()).unwrap();
    }

    // StorageEngine::open alone leaves the text_index state missing; rebuild
    // so text queries work (AUD-044: "reopen writable or run rebuild_index").
    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded.rebuild_index().expect("text index build");

    // Explicit profile → MCP and native API return IDENTICAL hits (keys + scores).
    let search_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "parity_ns",
            "text_query": "cat",
            "query_vector": [0.9, 0.1, 0.0],
            "top_k": 10,
            "search_profile": { "mode": "hybrid", "rrf_k": 30, "candidate_k": 64 }
        }
    }));
    let res = handle_tools_call(&search_params, &executor, &storage, &default_config()).unwrap();
    let mcp_hits = hits_from_mcp_search(res);

    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded.rebuild_index().expect("text index build");

    let native_req = vantadb::sdk::MemorySearchRequest {
        namespace: "parity_ns".into(),
        query_vector: vec![0.9, 0.1, 0.0],
        text_query: Some("cat".into()),
        top_k: 10,
        search_profile: Some(vantadb::sdk::SearchProfileConfig {
            mode: vantadb::sdk::SearchProfileMode::Hybrid,
            rrf_k: Some(30),
            candidate_k: Some(64),
            ..Default::default()
        }),
        range: None,
        group_by: None,
        mmr: None,
        cursor: None,
        ..Default::default()
    };
    let native_hits = embedded.search(native_req).expect("native search");
    let native: Vec<(String, f32)> = native_hits
        .iter()
        .map(|h| (h.record.key.clone(), h.score))
        .collect();

    assert_eq!(mcp_hits.len(), native.len(), "same hit count");
    for (m, n) in mcp_hits.iter().zip(native.iter()) {
        assert_eq!(m.0, n.0, "same key order");
        assert!(
            (m.1 - n.1).abs() < 1e-4,
            "same score: MCP {} vs native {}",
            m.1,
            n.1
        );
    }

    // No profile on both sides → identical defaults (MEM-01 constants).
    let search_none = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "parity_ns",
            "text_query": "cat",
            "query_vector": [0.9, 0.1, 0.0],
            "top_k": 10
        }
    }));
    let res_none = handle_tools_call(&search_none, &executor, &storage, &default_config()).unwrap();
    let mcp_none = hits_from_mcp_search(res_none);
    let native_none_req = vantadb::sdk::MemorySearchRequest {
        namespace: "parity_ns".into(),
        query_vector: vec![0.9, 0.1, 0.0],
        text_query: Some("cat".into()),
        top_k: 10,
        range: None,
        group_by: None,
        mmr: None,
        cursor: None,
        ..Default::default()
    };
    let native_none = embedded
        .search(native_none_req)
        .expect("native default search");
    let native_none: Vec<(String, f32)> = native_none
        .iter()
        .map(|h| (h.record.key.clone(), h.score))
        .collect();
    assert_eq!(mcp_none, native_none, "no-profile parity");
}

#[test]
fn test_search_profile_mode_force_channels() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Same dataset as the MEM-01 core test (src/sdk/search/tests.rs:968):
    // the vector favors "b" but the text "cat" only matches "a".
    for (key, payload, vec) in [
        ("a", "cat chases mouse", vec![1.0, 0.0, 0.0]),
        ("b", "dog sleeps all day", vec![0.0, 1.0, 0.0]),
    ] {
        let put_params = Some(json!({
            "name": "memory_put",
            "arguments": { "namespace": "mode_ns", "key": key, "payload": payload, "vector": vec }
        }));
        handle_tools_call(&put_params, &executor, &storage, &default_config()).unwrap();
    }

    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded.rebuild_index().expect("text index build");

    let search_with_mode = |mode: &str| {
        handle_tools_call(
            &Some(json!({
                "name": LEGACY_SEARCH_ALIAS,
                "arguments": {
                    "namespace": "mode_ns",
                    "text_query": "cat",
                    "query_vector": [0.0, 1.0, 0.0],
                    "top_k": 10,
                    "search_profile": { "mode": mode }
                }
            })),
            &executor,
            &storage,
            &default_config(),
        )
        .unwrap()
    };

    // keyword → lexical channel only: "a" (vector-only "b" excluded), matching
    // the IQL PROFILE keyword channel selection (planner mode forcing).
    let kw = hits_from_mcp_search(search_with_mode("keyword"));
    let kw_keys: Vec<&str> = kw.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        kw_keys,
        vec!["a"],
        "keyword mode must ignore the vector channel"
    );

    // vector → pure vector ordering ["b", "a"] — text ignored. Mirrors the
    // MEM-01 core assertion (tests.rs:1041) and equals a vector-only search.
    let vec_hits = hits_from_mcp_search(search_with_mode("vector"));
    let vec_keys: Vec<&str> = vec_hits.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        vec_keys,
        vec!["b", "a"],
        "vector mode: pure vector ordering"
    );

    // Control: same search without text_query must produce the same order.
    let control = handle_tools_call(
        &Some(json!({
            "name": LEGACY_SEARCH_ALIAS,
            "arguments": {
                "namespace": "mode_ns",
                "query_vector": [0.0, 1.0, 0.0],
                "top_k": 10
            }
        })),
        &executor,
        &storage,
        &default_config(),
    )
    .unwrap();
    let control_hits = hits_from_mcp_search(control);
    let control_keys: Vec<&str> = control_hits.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        vec_keys, control_keys,
        "mode Vector == vector-only puro (texto ignorado)"
    );
}

#[test]
fn test_search_profile_validation_errors() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let search_with = |profile: Value| {
        handle_tools_call(
            &Some(json!({
                "name": LEGACY_SEARCH_ALIAS,
                "arguments": { "namespace": "val_ns", "search_profile": profile }
            })),
            &executor,
            &storage,
            &default_config(),
        )
    };

    // Unknown mode → serde enum error naming search_profile (no panic).
    let text = error_text_from(search_with(json!({"mode": "bogus"})));
    assert!(text.contains("search_profile"), "bad mode: {}", text);

    // rrf_k = 0 → degenerate RRF fusion → rejected.
    let text = error_text_from(search_with(json!({"rrf_k": 0})));
    assert!(text.contains("rrf_k"), "rrf_k=0: {}", text);

    // candidate_k over the budget → memory-inflation risk → rejected.
    let text = error_text_from(search_with(json!({"candidate_k": 999_999})));
    assert!(
        text.contains("candidate_k"),
        "candidate_k too big: {}",
        text
    );

    // Wrong top-level type → clear error, not a panic.
    let text = error_text_from(search_with(json!("hybrid")));
    assert!(text.contains("object"), "non-object: {}", text);
}

// ── MCP-03: search_semantic.distance semantics ─────────────────────────────
//
// The `distance` field must be a real distance (lower = more similar), NOT the
// raw cosine similarity the HNSW score carries. Identical vector → 0.0,
// orthogonal vector → 1.0 (1 − cosine_sim). The conversion happens at the
// handler serialization boundary (vantadb-mcp/src/handlers/tools.rs); the core
// keeps its score semantics for other consumers (search_memory, WASM).

#[test]
fn test_mcp_search_semantic_distance_semantics() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Seed two records: one identical to the query, one orthogonal to it.
    for (key, vec) in [
        ("identical", vec![1.0, 0.0, 0.0]),
        ("orthogonal", vec![0.0, 1.0, 0.0]),
    ] {
        let put_params = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "mcp03_ns",
                "key": key,
                "payload": format!("{} payload", key),
                "vector": vec
            }
        }));
        let put_res = handle_tools_call(&put_params, &executor, &storage, &default_config());
        assert!(put_res.is_ok(), "seed {key} should succeed: {:?}", put_res);
    }

    let search_params = Some(json!({
        "name": "search_semantic",
        "arguments": { "vector": [1.0, 0.0, 0.0], "k": 2 }
    }));
    let res = handle_tools_call(&search_params, &executor, &storage, &default_config());
    assert!(res.is_ok(), "search_semantic should succeed");
    let val = res.unwrap();
    assert!(
        val["isError"].is_null(),
        "search_semantic should not error: {:?}",
        val
    );
    let text = val["content"][0]["text"].as_str().unwrap();
    let hits: Value = serde_json::from_str(text).expect("search_semantic response should be JSON");

    let hits = hits
        .as_array()
        .expect("search_semantic should return an array");
    assert_eq!(hits.len(), 2, "k=2 should return 2 hits");

    // Every hit must expose id, distance, and node.
    for hit in hits {
        assert!(hit["id"].is_string(), "hit must expose id field: {hit}");
        assert!(
            hit["distance"].is_f64(),
            "hit must expose distance field: {hit}"
        );
        assert!(hit["node"].is_object(), "hit must expose node field: {hit}");
    }

    // Identical vector → distance ≈ 0.0 under cosine (was 1.0 similarity).
    let identical = &hits[0];
    assert!(
        (identical["distance"].as_f64().unwrap() - 0.0).abs() < 1e-4,
        "identical vector must report distance≈0.0, got {:?}",
        identical["distance"]
    );

    // Orthogonal vector → distance ≈ 1.0 (1 − 0 similarity).
    let orthogonal = &hits[1];
    assert!(
        (orthogonal["distance"].as_f64().unwrap() - 1.0).abs() < 1e-4,
        "orthogonal vector must report distance≈1.0, got {:?}",
        orthogonal["distance"]
    );

    // Distances must be ascending: lower = more similar.
    let dists: Vec<f64> = hits
        .iter()
        .map(|h| h["distance"].as_f64().unwrap())
        .collect();
    let mut sorted = dists.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).expect("distances are finite"));
    assert_eq!(dists, sorted, "distances must be ascending, got {dists:?}");
}

// ── MOD-11 (H4): search_semantic clamps k against config.max_top_k ─────────
//
// A giant k used to materialize the whole HNSW graph into memory. search_memory
// already clamps (parse_search_request); search_semantic must behave the same.
// With a config cap of 2, k=100 must return at most 2 hits.

#[test]
fn test_mcp_search_semantic_clamps_k() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Seed three vectors so an unclamped k=100 would return all three.
    for (key, vec) in [
        ("a", vec![1.0, 0.0, 0.0]),
        ("b", vec![0.0, 1.0, 0.0]),
        ("c", vec![0.0, 0.0, 1.0]),
    ] {
        let put_params = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "clamp_ns",
                "key": key,
                "payload": format!("{key} payload"),
                "vector": vec
            }
        }));
        let put_res = handle_tools_call(&put_params, &executor, &storage, &default_config());
        assert!(put_res.is_ok(), "seed {key} should succeed: {:?}", put_res);
    }

    // Cap max_top_k at 2 via a custom config.
    let mut cfg = default_config();
    cfg.max_top_k = 2;

    let search_params = Some(json!({
        "name": "search_semantic",
        "arguments": { "vector": [1.0, 0.0, 0.0], "k": 100 }
    }));
    let res = handle_tools_call(&search_params, &executor, &storage, &cfg);
    assert!(res.is_ok(), "search_semantic should succeed");
    let val = res.unwrap();
    assert!(
        val["isError"].is_null(),
        "search_semantic should not error: {:?}",
        val
    );
    let text = val["content"][0]["text"].as_str().unwrap();
    let hits: Value = serde_json::from_str(text).expect("search_semantic response should be JSON");
    let hits = hits
        .as_array()
        .expect("search_semantic should return an array");
    assert!(
        hits.len() <= 2,
        "k=100 must be clamped to max_top_k=2, got {} hits",
        hits.len()
    );
}

// ── AUD-046: memory_put validates vector dims against the live index ─────

#[test]
fn test_mcp_put_validates_vector_dimensions() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // 1. First 4-dim put on an empty index defines the dim (no index yet).
    let first_put = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "dims_ns",
            "key": "seed",
            "payload": "seed",
            "vector": [1.0, 0.0, 0.0, 0.0]
        }
    }));
    let first_res = handle_tools_call(&first_put, &executor, &storage, &default_config());
    assert!(
        first_res.is_ok(),
        "first 4-dim put should succeed: {:?}",
        first_res
    );
    let first_val = first_res.unwrap();
    assert!(
        first_val["isError"].is_null(),
        "first put must not error: {:?}",
        first_val
    );

    // 2. A put with matching dims still works.
    let good_put = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "dims_ns",
            "key": "good",
            "payload": "good",
            "vector": [0.0, 1.0, 0.0, 0.0]
        }
    }));
    let good_res = handle_tools_call(&good_put, &executor, &storage, &default_config());
    assert!(
        good_res.is_ok(),
        "matching-dim put should succeed: {:?}",
        good_res
    );
    assert!(
        good_res.unwrap()["isError"].is_null(),
        "matching-dim put must not error"
    );

    // 3. A put with wrong dims (2 vs 4) must fail BEFORE inserting, with an
    // explicit DimensionMismatch error (AUD-046: no silent index corruption).
    let bad_put = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "dims_ns",
            "key": "bad",
            "payload": "bad",
            "vector": [0.5, 0.5]
        }
    }));
    let bad_res = handle_tools_call(&bad_put, &executor, &storage, &default_config());
    assert!(
        bad_res.is_ok(),
        "handler must return Ok with isError content, got: {:?}",
        bad_res
    );
    let bad_val = bad_res.unwrap();
    assert_eq!(
        bad_val["isError"], true,
        "wrong-dim put must be flagged as error: {:?}",
        bad_val
    );
    let bad_text = bad_val["content"][0]["text"].as_str().unwrap();
    assert!(
        bad_text.contains("Vector dimension mismatch: expected 4, got 2"),
        "error must name expected and got dims, got: {}",
        bad_text
    );

    // 4. The rejected node must NOT have been inserted.
    let get_params = Some(json!({
        "name": "memory_get",
        "arguments": { "namespace": "dims_ns", "key": "bad" }
    }));
    let get_res = handle_tools_call(&get_params, &executor, &storage, &default_config());
    let get_val = get_res.unwrap();
    assert_eq!(
        get_val["isError"], true,
        "rejected node must not be retrievable: {:?}",
        get_val
    );

    // 5. A put WITHOUT a vector (text-only) is unaffected by dim validation.
    let novec_put = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "dims_ns",
            "key": "text_only",
            "payload": "hello"
        }
    }));
    let novec_res = handle_tools_call(&novec_put, &executor, &storage, &default_config());
    assert!(
        novec_res.is_ok(),
        "text-only put should succeed: {:?}",
        novec_res
    );
    assert!(
        novec_res.unwrap()["isError"].is_null(),
        "text-only put must not error"
    );
}

// ── MCP-04: Collection Management Tests ─────────────────────────────────

#[test]
fn test_collection_stats() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Put records with vectors (all have vectors so they're discoverable)
    for i in 0..3 {
        let params = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "stats_ns",
                "key": format!("k{}", i),
                "payload": format!("record {}", i),
                "vector": [i as f32, 0.0, 0.0],
                "metadata": { "idx": i }
            }
        }));
        handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
    }
    // Put one additional record with a different vector
    let params_with_vec = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "stats_ns",
            "key": "k_vec",
            "payload": "has vector",
            "vector": [5.0, 0.0, 0.0]
        }
    }));
    handle_tools_call(&params_with_vec, &executor, &storage, &default_config()).unwrap();

    // Call collection_stats
    let params = Some(json!({
        "name": "collection_stats",
        "arguments": { "namespace": "stats_ns" }
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config());
    assert!(res.is_ok());
    let val = res.unwrap();
    assert!(
        val["isError"].is_null(),
        "collection_stats should not error"
    );
    let text = val["content"][0]["text"].as_str().unwrap();
    let stats: Value = serde_json::from_str(text).unwrap();
    assert!(
        stats["total_records"].as_u64().unwrap_or(0) >= 1,
        "should have at least 1 record"
    );
    let vector_count = stats["vector_count"].as_u64().unwrap_or(0);
    assert!(vector_count >= 1, "should have at least 1 vector");
    assert!(
        stats["total_bytes"].as_u64().unwrap_or(0) > 0,
        "total_bytes should be positive"
    );
    assert!(
        stats["created_at"].as_u64().unwrap_or(0) > 0,
        "created_at should be positive"
    );
}

#[test]
fn test_collection_list() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Create records in 2 namespaces
    for ns in &["list_a", "list_b"] {
        let params = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": ns,
                "key": "item",
                "payload": format!("in {}", ns)
            }
        }));
        handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
    }

    // Call collection_list
    let params = Some(json!({
        "name": LEGACY_COLLECTION_ALIAS,
        "arguments": {}
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config());
    assert!(res.is_ok());
    let val = res.unwrap();
    assert!(val["isError"].is_null(), "collection_list should not error");
    let text = val["content"][0]["text"].as_str().unwrap();
    let collections: Vec<Value> = serde_json::from_str(text).unwrap();
    let names: Vec<&str> = collections
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"list_a"),
        "collections should include list_a"
    );
    assert!(
        names.contains(&"list_b"),
        "collections should include list_b"
    );
    for c in &collections {
        assert_eq!(c["record_count"], 1);
    }
}

#[test]
fn test_collection_stats_large_namespace_bounded() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    // Force multi-page scans by capping page size well below the record count.
    let cfg = vantadb_mcp::McpConfig {
        max_list_limit: 5,
        ..default_config()
    };

    // Namespace bigger than one page (12 records) so aggregation must cross pages
    // without materializing the whole namespace (AUDREP-21 OOM regression test).
    for i in 0..12u32 {
        let params = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "big_ns",
                "key": format!("k{}", i),
                "payload": format!("record {}", i),
                // +1.0 keeps every vector non-zero-norm: i==0 would otherwise
                // produce [0.0,0.0,0.0], rejected by the zero-norm guard
                // (AUDREP-27) under cosine distance.
                "vector": [i as f32 + 1.0, 0.0, 0.0]
            }
        }));
        handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
    }

    let stats_params = Some(json!({
        "name": "collection_stats",
        "arguments": { "namespace": "big_ns" }
    }));
    let res = handle_tools_call(&stats_params, &executor, &storage, &cfg);
    assert!(res.is_ok());
    let val = res.unwrap();
    assert!(
        val["isError"].is_null(),
        "collection_stats should not error"
    );
    let text = val["content"][0]["text"].as_str().unwrap();
    let stats: Value = serde_json::from_str(text).unwrap();
    assert_eq!(
        stats["total_records"], 12,
        "stats must aggregate across multiple pages"
    );
    assert_eq!(
        stats["vector_count"], 12,
        "vector count must aggregate across multiple pages"
    );

    // collection_list must also report correct per-namespace counts across pages.
    let list_params = Some(json!({ "name": LEGACY_COLLECTION_ALIAS, "arguments": {} }));
    let list_res = handle_tools_call(&list_params, &executor, &storage, &cfg);
    assert!(list_res.is_ok());
    let list_val = list_res.unwrap();
    assert!(
        list_val["isError"].is_null(),
        "collection_list should not error"
    );
    let list_text = list_val["content"][0]["text"].as_str().unwrap();
    let collections: Vec<Value> = serde_json::from_str(list_text).unwrap();
    let big = collections
        .iter()
        .find(|c| c["name"] == "big_ns")
        .expect("big_ns should be listed");
    assert_eq!(big["record_count"], 12);
}

#[test]
fn test_collection_delete() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Create namespace with records
    for i in 0..3 {
        let params = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "del_ns",
                "key": format!("k{}", i),
                "payload": "to delete"
            }
        }));
        handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
    }

    // Verify records exist
    let list_params = Some(json!({
        "name": "memory_list",
        "arguments": { "namespace": "del_ns" }
    }));
    let list_res = handle_tools_call(&list_params, &executor, &storage, &default_config()).unwrap();
    let list_text = list_res["content"][0]["text"].as_str().unwrap();
    assert!(
        list_text.contains("k0"),
        "records should exist before delete"
    );

    // Delete without confirm should fail
    let del_no_confirm = Some(json!({
        "name": "collection_delete",
        "arguments": { "namespace": "del_ns", "confirm": "no" }
    }));
    let res = handle_tools_call(&del_no_confirm, &executor, &storage, &default_config());
    assert!(res.is_ok());
    assert_eq!(res.unwrap()["isError"], true);

    // Delete with confirm
    let del_params = Some(json!({
        "name": "collection_delete",
        "arguments": { "namespace": "del_ns", "confirm": "yes" }
    }));
    let del_res = handle_tools_call(&del_params, &executor, &storage, &default_config());
    assert!(del_res.is_ok());
    let del_val = del_res.unwrap();
    assert!(del_val["isError"].is_null());
    let del_text = del_val["content"][0]["text"].as_str().unwrap();
    let result: Value = serde_json::from_str(del_text).unwrap();
    assert_eq!(result["deleted"], true);
    assert_eq!(result["records_removed"], 3);

    // Verify namespace is empty
    let list_after =
        handle_tools_call(&list_params, &executor, &storage, &default_config()).unwrap();
    let after_text = list_after["content"][0]["text"].as_str().unwrap();
    let page: Value = serde_json::from_str(after_text).unwrap();
    let records = page["records"].as_array().unwrap();
    assert!(records.is_empty(), "namespace should be empty after delete");
}

/// Deleting N records in one `collection_delete` call must be all-or-nothing:
/// if any record fails, the transaction aborts and no records are removed.
/// (Happy path — all N deleted atomically — is covered by `test_collection_delete`.)
#[test]
fn test_collection_delete_abort_leaves_no_partial_deletes() {
    let (_dir, mut storage) = setup_storage();

    // Seed 3 records (executor borrows, it does not own the Arc, so a
    // scoped block lets go of the borrow before we mutate below).
    {
        let executor = Executor::new(&storage);
        for i in 0..3 {
            let params = Some(json!({
                "name": "memory_put",
                "arguments": {
                    "namespace": "abort_ns",
                    "key": format!("k{}", i),
                    "payload": "to delete"
                }
            }));
            handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
        }
    }

    // Make every per-record delete fail mid-loop so the handler aborts its
    // transaction instead of committing. `collection_delete` clones its
    // embedded handle from `storage.config` at call time, so flipping the
    // flag now is enough to gate every delete.
    Arc::get_mut(&mut storage)
        .expect("no live clones")
        .config_mut()
        .read_only = true;

    let executor = Executor::new(&storage);
    let del_params = Some(json!({
        "name": "collection_delete",
        "arguments": { "namespace": "abort_ns", "confirm": "yes" }
    }));
    let res = handle_tools_call(&del_params, &executor, &storage, &default_config());
    assert!(
        res.is_ok(),
        "handler should surface failure as error content"
    );
    let val = res.unwrap();
    assert_eq!(val["isError"], true);

    // No partial deletes: all 3 records must still be present.
    let list_params = Some(json!({
        "name": "memory_list",
        "arguments": { "namespace": "abort_ns" }
    }));
    let list_res = handle_tools_call(&list_params, &executor, &storage, &default_config()).unwrap();
    let list_text = list_res["content"][0]["text"].as_str().unwrap();
    let page: Value = serde_json::from_str(list_text).unwrap();
    let records = page["records"].as_array().unwrap();
    assert_eq!(
        records.len(),
        3,
        "aborted collection_delete must not remove any records"
    );
}

// ── Error Handling Tests ───────────────────────────────────────────────

#[test]
fn test_mcp_invalid_json() {
    // Test McpError::parse_error produces correct JSON-RPC structure (-32700)
    let err = McpError::parse_error("Expected value at line 1 column 2");
    assert_eq!(err.code, -32700);
    let err_json = err.to_json();
    assert_eq!(err_json["code"], -32700);
    assert!(err_json["message"]
        .as_str()
        .unwrap()
        .contains("Parse error"));

    // Verify that handle_tools_call with None params returns invalid params error (-32602)
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let res = handle_tools_call(&None, &executor, &storage, &default_config());
    assert!(res.is_err());
    let err_val = res.unwrap_err();
    assert_eq!(err_val["code"], -32602);
}

#[test]
fn test_mcp_unknown_method() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let params = Some(json!({
        "name": "nonexistent_tool",
        "arguments": {}
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config());
    assert!(res.is_err(), "unknown tool should return error");
    let err = res.unwrap_err();
    assert_eq!(err["code"], -32601, "should be method not found");
    assert!(
        err["message"]
            .as_str()
            .unwrap()
            .contains("nonexistent_tool"),
        "error message should include tool name"
    );
}

#[test]
fn test_mcp_missing_params() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Call memory_list without required 'namespace'
    let params = Some(json!({
        "name": "memory_list",
        "arguments": {}
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config());
    assert!(res.is_err(), "missing required params should return error");
    let err = res.unwrap_err();
    assert_eq!(err["code"], -32602, "should be invalid params");
}

#[test]
fn test_mcp_oversized_payload() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let huge = "a".repeat(2 * 1024 * 1024);
    let params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "test",
            "key": "big",
            "payload": huge
        }
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config());
    assert!(res.is_err(), "oversized payload should return error");
}

// ── Edge Cases Tests ───────────────────────────────────────────────────

#[test]
fn test_mcp_empty_namespace() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // List on non-existent namespace should return empty list
    let params = Some(json!({
        "name": "memory_list",
        "arguments": { "namespace": "nonexistent_ns" }
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config());
    assert!(res.is_ok());
    let val = res.unwrap();
    assert!(val["isError"].is_null());
    let text = val["content"][0]["text"].as_str().unwrap();
    let page: Value = serde_json::from_str(text).unwrap();
    assert!(
        page["records"].as_array().unwrap().is_empty(),
        "records for empty namespace should be empty"
    );
}

#[test]
fn test_mcp_empty_key() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "test",
            "key": "",
            "payload": "test payload"
        }
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config());
    assert!(res.is_err(), "empty key should return error");
    let err = res.unwrap_err();
    assert_eq!(err["code"], -32602);
}

#[test]
fn test_mcp_concurrent_requests() {
    let (_dir, storage) = setup_storage();
    let config = default_config();

    let mut handles = Vec::new();
    for i in 0..5u64 {
        let storage = storage.clone();
        let cfg = config.clone();
        handles.push(thread::spawn(move || {
            let executor = Executor::new(&storage);
            let params = Some(json!({
                "name": "memory_put",
                "arguments": {
                    "namespace": "concurrent_ns",
                    "key": format!("key_{}", i),
                    "payload": format!("Concurrent payload {}", i)
                }
            }));
            handle_tools_call(&params, &executor, &storage, &cfg)
        }));
    }

    for (i, handle) in handles.into_iter().enumerate() {
        let res = handle.join().expect("thread panicked");
        assert!(res.is_ok(), "concurrent request {} should succeed", i);
        let val = res.unwrap();
        assert!(
            val["isError"].is_null(),
            "concurrent request {} should not error",
            i
        );
    }

    // Verify all 5 records were created
    let list_params = Some(json!({
        "name": "memory_list",
        "arguments": { "namespace": "concurrent_ns", "limit": 100 }
    }));
    let executor = Executor::new(&storage);
    let list_res = handle_tools_call(&list_params, &executor, &storage, &config).unwrap();
    let list_text = list_res["content"][0]["text"].as_str().unwrap();
    let page: Value = serde_json::from_str(list_text).unwrap();
    assert_eq!(
        page["records"].as_array().unwrap().len(),
        5,
        "should have 5 concurrent records"
    );
}

#[test]
fn test_mcp_search_no_results() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Search in a namespace that has no records at all
    let search_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "empty_ns_for_search",
            "query_vector": [0.5, 0.5, 0.5],
            "top_k": 5
        }
    }));
    let res = handle_tools_call(&search_params, &executor, &storage, &default_config());
    assert!(res.is_ok());
    let val = res.unwrap();
    assert!(val["isError"].is_null());
    let text = val["content"][0]["text"].as_str().unwrap();
    // Should be empty array or valid JSON response
    let hits: Vec<Value> = serde_json::from_str(text).unwrap_or_else(|_| {
        // If parsing fails, check if it's a search response object
        if text.contains("error") {
            vec![] // treat as empty
        } else {
            panic!("Could not parse search response: {}", text);
        }
    });
    assert!(
        hits.is_empty(),
        "search in empty namespace should return empty results"
    );
}

// ── Resource & Prompt Tests ────────────────────────────────────────────

#[test]
fn test_mcp_resource_invalid() {
    let (_dir, storage) = setup_storage();
    let cfg = default_config();

    let res = handle_resources_read(
        &Some(json!({"uri": "nonexistent://resource"})),
        &storage,
        &cfg,
    );
    assert!(
        res.is_err(),
        "non-existent resource URI should return error"
    );
    let err = res.unwrap_err();
    assert_eq!(err["code"], -32601, "should be method not found");
}

#[test]
fn test_mcp_prompt_empty_args() {
    // Get search_memory prompt without providing optional arguments
    let res = handle_prompts_get(Some(&json!({
        "name": LEGACY_SEARCH_ALIAS
    })));
    assert!(res.is_ok(), "prompt without optional args should succeed");
    let val = res.unwrap();
    let text = val["messages"][0]["content"]["text"].as_str().unwrap();
    assert!(!text.is_empty(), "prompt text should not be empty");
    assert!(
        text.contains("namespace"),
        "prompt text should mention namespace"
    );
    assert!(
        text.contains("default"),
        "prompt text should default namespace to 'default'"
    );
}

#[test]
fn test_inject_context_lisp_injection() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Content with parentheses, newlines, and quotes that could break LISP parsing
    let inject_params = Some(json!({
        "name": "inject_context",
        "arguments": {
            "content": "); DROP TABLE nodes; --\n(context (nested \"stuff\" here))\nline2",
            "thread_id": 1
        }
    }));
    let res = handle_tools_call(&inject_params, &executor, &storage, &default_config());
    assert!(
        res.is_ok(),
        "inject_context with special chars should not fail"
    );
    let val = res.unwrap();
    // Should succeed (isError null), not crash the parser
    assert!(
        val["isError"].is_null() || val["isError"] == false,
        "inject_context should not indicate error: {:?}",
        val
    );
    let text = val["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("Context Anchored") || text.contains("affected_nodes"),
        "inject_context response should indicate success: {}",
        text
    );
}

#[test]
fn test_inject_context_thread_id_type_error() {
    // API-04: `thread_id` is a u128 decimal string (canonical wire form), so
    // the string form is now VALID; a wrong type must still error naming the
    // real problem (AUD-050: wrong type, not absence).
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let string_params = Some(json!({
        "name": "inject_context",
        "arguments": {
            "content": "hello",
            "thread_id": "200"
        }
    }));
    let val = handle_tools_call(&string_params, &executor, &storage, &default_config())
        .expect("canonical string thread_id must succeed");
    assert!(
        val["isError"].is_null() || val["isError"] == false,
        "canonical string thread_id must succeed: {val:?}"
    );

    let bool_params = Some(json!({
        "name": "inject_context",
        "arguments": {
            "content": "hello",
            "thread_id": true
        }
    }));
    let err = handle_tools_call(&bool_params, &executor, &storage, &default_config())
        .expect_err("boolean thread_id must be invalid params");
    assert_eq!(err["code"], -32602, "should be invalid params");
    assert_eq!(
        err["data"]["code"], "VANTADB_VALIDATION_ERROR",
        "wrong-typed thread_id must carry the typed data.code: {err}"
    );
    let msg = err["message"].as_str().unwrap();
    assert!(
        msg.contains("thread_id"),
        "error should name the field, got: {}",
        msg
    );
    assert!(
        msg.contains("string"),
        "error should explain the expected string form, got: {}",
        msg
    );
    assert!(
        !msg.contains("Missing"),
        "must not claim the field is missing, got: {}",
        msg
    );

    // Numeric legacy must keep working (saved prompts).
    let numeric_params = Some(json!({
        "name": "inject_context",
        "arguments": {
            "content": "hello",
            "thread_id": 200
        }
    }));
    let res = handle_tools_call(&numeric_params, &executor, &storage, &default_config());
    let val = res.expect("legacy numeric thread_id must still succeed");
    assert!(
        val["isError"].is_null() || val["isError"] == false,
        "legacy numeric inject_context should not indicate error: {:?}",
        val
    );
}

#[test]
fn test_mcp_prompt_invalid_name() {
    let res = handle_prompts_get(Some(&json!({
        "name": "nonexistent_prompt_name"
    })));
    assert!(res.is_err(), "non-existent prompt name should return error");
    let err = res.unwrap_err();
    assert_eq!(err["code"], -32602, "should be invalid params");
    assert!(
        err["message"]
            .as_str()
            .unwrap()
            .contains("nonexistent_prompt_name"),
        "error message should include prompt name"
    );
}

#[test]
fn test_mcp_get_node_neighbors_preserves_large_u128_ids() {
    // ERR-025: node ids are u128; JSON numbers lose precision above 2^53 and
    // cannot represent ids above 2^64, so IDs must round-trip as strings.
    let big_id = 9007199254740993u128; // 2^53 + 1 — first id a f64 cannot represent exactly
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let embedded = vantadb::Embedded::from_engine(storage.clone());

    embedded
        .insert_node(vantadb::sdk::NodeInput::new(7))
        .expect("insert source node");
    embedded
        .insert_node(vantadb::sdk::NodeInput::new(big_id))
        .expect("insert big-id node");
    embedded
        .add_edge(7, big_id, "knows", None, None)
        .expect("add edge");

    // 1. Big id as the *neighbor*: assert it round-trips exactly as a string.
    let neighbors_params = Some(json!({
        "name": "get_node_neighbors",
        "arguments": { "node_id": "7" }
    }));
    let res = handle_tools_call(&neighbors_params, &executor, &storage, &default_config());
    assert!(res.is_ok(), "get_node_neighbors should succeed");
    let val = res.unwrap();
    assert!(
        val["isError"].is_null(),
        "get_node_neighbors should not indicate error: {:?}",
        val
    );
    let text = val["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains(&format!("\"target_id\":\"{big_id}\"")),
        "neighbor id must round-trip exactly as a string, got: {text}"
    );

    // 2. Big id as the *query input*: a string id > 2^53 must parse to u128
    //    and find the node (was previously rejected by `as_u64`).
    let big_params = Some(json!({
        "name": "get_node_neighbors",
        "arguments": { "node_id": big_id.to_string() }
    }));
    let big_res = handle_tools_call(&big_params, &executor, &storage, &default_config());
    assert!(big_res.is_ok(), "big node_id call should succeed");
    let big_val = big_res.unwrap();
    assert!(
        big_val["isError"].is_null(),
        "big node_id should not be an error: {:?}",
        big_val
    );
    let big_text = big_val["content"][0]["text"].as_str().unwrap();
    assert!(
        !big_text.contains("Node not found") && big_text.contains("\"target_id\":\"7\""),
        "big node_id should resolve its reverse edge, got: {big_text}"
    );
}

#[test]
fn test_mcp_parse_metadata_delegates_lists_and_null() {
    // ERR-026: parse_metadata used to silently drop non-scalar metadata
    // values (arrays/objects/null), producing a super-set of results. The
    // contract is: delegate what the core can filter (lists and null via
    // Value::List* / Null with strict equality) and explicitly reject
    // only what it cannot represent (objects, mixed-type arrays).
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // memory_put must accept delegable metadata: lists, null, and scalars.
    let put_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "meta_ns",
            "key": "k1",
            "payload": "p1",
            "metadata": {
                "tags": ["a", "b"],
                "flag": null,
                "priority": 1
            }
        }
    }));
    let put_res = handle_tools_call(&put_params, &executor, &storage, &default_config());
    assert!(
        put_res.is_ok(),
        "memory_put must accept list/null metadata, got: {:?}",
        put_res
    );

    // Second record without tags: it must NOT match a tags filter.
    let put2_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "meta_ns",
            "key": "k2",
            "payload": "p2",
            "metadata": { "priority": 2 }
        }
    }));
    assert!(handle_tools_call(&put2_params, &executor, &storage, &default_config()).is_ok());

    // memory_list with a list filter must return exactly the matching subset
    // (not a superset and not an error): the core filters ListString by
    // strict equality against the record's stored ListString.
    let list_params = Some(json!({
        "name": "memory_list",
        "arguments": {
            "namespace": "meta_ns",
            "filters": { "tags": ["a", "b"] }
        }
    }));
    let list_res = handle_tools_call(&list_params, &executor, &storage, &default_config());
    assert!(
        list_res.is_ok(),
        "list filter must not error: {:?}",
        list_res
    );
    let list_val = list_res.unwrap();
    assert!(
        list_val["isError"].is_null(),
        "list filter must not indicate an error: {:?}",
        list_val
    );
    let list_text = list_val["content"][0]["text"].as_str().unwrap();
    let page: Value = serde_json::from_str(list_text).expect("list response should be JSON");
    let records = page["records"]
        .as_array()
        .expect("list response should contain a records array");
    assert_eq!(
        records.len(),
        1,
        "list filter must return exactly the matching record, got {} records: {page}",
        records.len()
    );
    assert_eq!(
        records[0]["key"],
        json!("k1"),
        "the matching record must be k1, got: {page}"
    );
    // The stored metadata round-trips: ListString serializes as an
    // externally-tagged serde enum.
    assert_eq!(
        records[0]["metadata"]["tags"],
        json!({"ListString": ["a", "b"]}),
        "stored list metadata must round-trip, got: {page}"
    );
    assert_eq!(
        records[0]["metadata"]["flag"],
        json!("Null"),
        "stored null metadata must round-trip as Value::Null, got: {page}"
    );

    // An object cannot be represented by Value → explicit rejection on
    // both memory_put and memory_list filters.
    let object_put_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "meta_ns",
            "key": "bad",
            "payload": "p",
            "metadata": { "nested": {"a": 1} }
        }
    }));
    let object_put_res =
        handle_tools_call(&object_put_params, &executor, &storage, &default_config());
    assert!(
        object_put_res.is_err(),
        "memory_put metadata with object value must be rejected, not silently ignored"
    );

    let object_list_params = Some(json!({
        "name": "memory_list",
        "arguments": {
            "namespace": "meta_ns",
            "filters": { "nested": {"a": 1} }
        }
    }));
    let object_list_res =
        handle_tools_call(&object_list_params, &executor, &storage, &default_config());
    assert!(
        object_list_res.is_err(),
        "memory_list filters with object value must be rejected, not silently ignored"
    );

    // Mixed-type arrays are also not representable → explicit rejection.
    let mixed_put_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "meta_ns",
            "key": "bad2",
            "payload": "p",
            "metadata": { "tags": ["a", 1] }
        }
    }));
    let mixed_put_res =
        handle_tools_call(&mixed_put_params, &executor, &storage, &default_config());
    assert!(
        mixed_put_res.is_err(),
        "memory_put metadata with mixed array must be rejected, not silently ignored"
    );

    // Scalar metadata must still be accepted (regression guard).
    let ok_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "meta_ns",
            "key": "ok",
            "payload": "p",
            "metadata": {
                "priority": 1,
                "verified": true,
                "label": "doc",
                "score": 1.5
            }
        }
    }));
    let res = handle_tools_call(&ok_params, &executor, &storage, &default_config());
    assert!(res.is_ok(), "scalar metadata must still be accepted");
}

#[test]
fn test_mcp_memory_list_limit_zero_returns_empty() {
    // ERR-033: memory_list(limit=0) used to return 1 record because the core
    // clamps limit to >= 1. A requested limit of 0 must return 0 records.
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let put_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "limit_ns",
            "key": "k",
            "payload": "p"
        }
    }));
    let put_res = handle_tools_call(&put_params, &executor, &storage, &default_config());
    assert!(put_res.is_ok(), "seed memory_put should succeed");

    let list_params = Some(json!({
        "name": "memory_list",
        "arguments": {
            "namespace": "limit_ns",
            "limit": 0
        }
    }));
    let list_res = handle_tools_call(&list_params, &executor, &storage, &default_config());
    assert!(list_res.is_ok(), "memory_list(limit=0) should succeed");
    let list_val = list_res.unwrap();
    assert!(
        list_val["isError"].is_null(),
        "memory_list(limit=0) should not indicate an error: {:?}",
        list_val
    );
    let list_text = list_val["content"][0]["text"].as_str().unwrap();
    let page: Value = serde_json::from_str(list_text).expect("list response should be JSON");
    let records = page["records"]
        .as_array()
        .expect("list response should contain a records array");
    assert!(
        records.is_empty(),
        "memory_list(limit=0) must return 0 records, got {}",
        records.len()
    );

    // Control: the same namespace without a limit returns the seeded record.
    let default_params = Some(json!({
        "name": "memory_list",
        "arguments": { "namespace": "limit_ns" }
    }));
    let default_res = handle_tools_call(&default_params, &executor, &storage, &default_config());
    assert!(default_res.is_ok(), "memory_list default should succeed");
    let default_val = default_res.unwrap();
    let default_text = default_val["content"][0]["text"].as_str().unwrap();
    assert!(
        default_text.contains("limit_ns") && default_text.contains("\"key\":\"k\""),
        "default memory_list should still return the seeded record, got: {default_text}"
    );
}

// ── MCP-01: text index ready on fresh DB (regression) ─────────────────────
//
// The MCP server opens a raw `StorageEngine` (not `Embedded::open_with_config`),
// so index state was never reconciled: text_query / hybrid / text-filter
// searches failed on fresh DBs with "Search Error: text_index not found: bm25".
// The server now calls `ensure_indexes_current()` at startup; this test
// reproduces that contract: without the ensure the search must fail with the
// documented error, and with it the same search must return hits.

#[test]
fn test_mcp_text_search_requires_index_ensure() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let put_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "mcp01_ns",
            "key": "doc1",
            "payload": "concise technical answer",
            "vector": [1.0, 0.0, 0.0]
        }
    }));
    let put_res = handle_tools_call(&put_params, &executor, &storage, &default_config());
    assert!(put_res.is_ok(), "seed memory_put should succeed");

    // Without startup index ensure, text search must fail with the documented error.
    let search_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": { "namespace": "mcp01_ns", "text_query": "concise", "top_k": 5 }
    }));
    let raw_res = handle_tools_call(&search_params, &executor, &storage, &default_config());
    let raw_val = raw_res.expect("search_memory call should return");
    let raw_text = raw_val["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        raw_val["isError"].is_object() || raw_text.contains("text_index not found: bm25"),
        "without ensure_indexes_current, text_query should fail with \
         'text_index not found: bm25', got: {raw_text}"
    );

    // Simulate server startup (run_stdio_server does this before serving).
    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded
        .ensure_indexes_current()
        .expect("startup index ensure should succeed");

    // Same search now succeeds and returns the seeded record.
    let fixed_res = handle_tools_call(&search_params, &executor, &storage, &default_config());
    let fixed_val = fixed_res.expect("search_memory call should return");
    assert!(
        fixed_val["isError"].is_null(),
        "after ensure_indexes_current, text_query should not error: {fixed_val}"
    );
    let fixed_text = fixed_val["content"][0]["text"].as_str().unwrap();
    assert!(
        fixed_text.contains("doc1"),
        "after ensure_indexes_current, text_query should return doc1, got: {fixed_text}"
    );

    // Hybrid (text + vector) also works after the ensure.
    let hybrid_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "mcp01_ns",
            "text_query": "concise",
            "query_vector": [1.0, 0.0, 0.0],
            "top_k": 5
        }
    }));
    let hybrid_res = handle_tools_call(&hybrid_params, &executor, &storage, &default_config());
    let hybrid_val = hybrid_res.expect("hybrid search_memory call should return");
    assert!(
        hybrid_val["isError"].is_null(),
        "hybrid search should not error after ensure: {hybrid_val}"
    );
    assert!(
        hybrid_val["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("doc1"),
        "hybrid search should return doc1 after ensure"
    );

    // Text filters (BM25 + metadata filter) also work after the ensure.
    let filter_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "mcp01_ns",
            "text_query": "concise",
            "filters": { "category": "dev" },
            "top_k": 5
        }
    }));
    let filter_res = handle_tools_call(&filter_params, &executor, &storage, &default_config());
    let filter_val = filter_res.expect("filtered search_memory call should return");
    assert!(
        filter_val["isError"].is_null(),
        "filtered text search should not error after ensure: {filter_val}"
    );
}

// ── AUD-048: unified filter semantics (operators on MCP, flat on CLI) ────
//
// Both channels now accept BOTH filter formats, normalized at parse time:
// - flat values `{"field": value}` → implicit `$eq`
// - operator objects `{"field": {"$eq": v}}` / `{"field": {"$gt": v}}` etc.
//
// `memory_list` routes operators through the core's `filter_ops` slot (full
// operator support). `search_memory`'s request has no filter_ops slot, so
// `$eq` folds into the flat metadata (identical equality semantics) and
// range operators return a clear, documented error.

#[test]
fn test_mcp_list_filters_accept_operators() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let put1 = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "aud048_list_ns",
            "key": "low",
            "payload": "p low",
            "metadata": { "score": 10 }
        }
    }));
    assert!(handle_tools_call(&put1, &executor, &storage, &default_config()).is_ok());

    let put2 = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "aud048_list_ns",
            "key": "high",
            "payload": "p high",
            "metadata": { "score": 50 }
        }
    }));
    assert!(handle_tools_call(&put2, &executor, &storage, &default_config()).is_ok());

    // `$gt` operator form must work on memory_list (core filter_ops).
    let list_params = Some(json!({
        "name": "memory_list",
        "arguments": {
            "namespace": "aud048_list_ns",
            "filters": { "score": { "$gt": 20 } }
        }
    }));
    let list_res = handle_tools_call(&list_params, &executor, &storage, &default_config());
    assert!(
        list_res.is_ok(),
        "memory_list with $gt operator should succeed: {:?}",
        list_res
    );
    let list_val = list_res.unwrap();
    assert!(
        list_val["isError"].is_null(),
        "memory_list with $gt must not error: {list_val}"
    );
    let list_text = list_val["content"][0]["text"].as_str().unwrap();
    let page: Value = serde_json::from_str(list_text).expect("list response should be JSON");
    let records = page["records"].as_array().expect("records array");
    assert_eq!(
        records.len(),
        1,
        "$gt filter must match exactly the high record, got: {page}"
    );
    assert_eq!(
        records[0]["key"],
        json!("high"),
        "must match key 'high', got: {page}"
    );

    // Flat form still works unchanged (published behavior).
    let flat_params = Some(json!({
        "name": "memory_list",
        "arguments": {
            "namespace": "aud048_list_ns",
            "filters": { "score": 10 }
        }
    }));
    let flat_res = handle_tools_call(&flat_params, &executor, &storage, &default_config());
    assert!(
        flat_res.is_ok(),
        "flat list filter must still work: {flat_res:?}"
    );
    let flat_val = flat_res.unwrap();
    assert!(
        flat_val["isError"].is_null(),
        "flat list filter must not error"
    );
    let flat_page: Value =
        serde_json::from_str(flat_val["content"][0]["text"].as_str().unwrap()).unwrap();
    let flat_records = flat_page["records"].as_array().unwrap();
    assert_eq!(
        flat_records.len(),
        1,
        "flat filter must match low only: {flat_page}"
    );
    assert_eq!(flat_records[0]["key"], json!("low"));
}

/// FIND-180: `$or` in `memory_list` filters is an OR of AND-clauses (union,
/// each record once); the group is capped, cannot nest, and the flat part is
/// ANDed with it.
#[test]
fn test_mcp_list_filters_accept_dollar_or() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    for (key, kind, lang) in [
        ("a", "note", "en"),
        ("b", "task", "en"),
        ("c", "message", "es"),
    ] {
        let put = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "find180_ns",
                "key": key,
                "payload": format!("p {key}"),
                "metadata": { "kind": kind, "lang": lang }
            }
        }));
        assert!(handle_tools_call(&put, &executor, &storage, &default_config()).is_ok());
    }

    let list = |filters: Value| {
        handle_tools_call(
            &Some(json!({
                "name": "memory_list",
                "arguments": { "namespace": "find180_ns", "filters": filters }
            })),
            &executor,
            &storage,
            &default_config(),
        )
    };
    let keys_of = |val: &Value| -> Vec<String> {
        let page: Value =
            serde_json::from_str(val["content"][0]["text"].as_str().unwrap()).expect("page JSON");
        let mut keys: Vec<String> = page["records"]
            .as_array()
            .expect("records array")
            .iter()
            .map(|r| r["key"].as_str().expect("key").to_string())
            .collect();
        keys.sort();
        keys
    };

    // 'a' matches both branches but appears once: union {a, b}.
    let val =
        list(json!({"$or": [{"kind": "note"}, {"lang": "en"}]})).expect("memory_list call returns");
    assert!(val["isError"].is_null(), "$or must not error: {val}");
    assert_eq!(keys_of(&val), ["a", "b"], "union without duplicates: {val}");

    // Flat part ANDed with the group: lang=en ∩ (kind=note ∪ kind=task) = {a, b}.
    let val = list(json!({"lang": "en", "$or": [{"kind": "note"}, {"kind": "task"}]}))
        .expect("memory_list call returns");
    assert!(
        val["isError"].is_null(),
        "flat AND $or must not error: {val}"
    );
    assert_eq!(keys_of(&val), ["a", "b"], "flat AND group: {val}");

    // Shape errors are JSON-RPC parameter errors (outer Err), never silence.
    // Cap: 65 branches rejected.
    let branches: Vec<Value> = (0..65).map(|_| json!({"kind": "note"})).collect();
    let err = list(json!({"$or": branches})).expect_err("65 branches must error");
    assert!(
        err.to_string().contains("64"),
        "cap error must name the limit: {err}"
    );

    // Nested $or rejected.
    assert!(
        list(json!({"$or": [{"$or": [{"kind": "note"}]}]})).is_err(),
        "nested $or must error"
    );

    // Empty group rejected.
    assert!(list(json!({"$or": []})).is_err(), "empty $or must error");
}

#[test]
fn test_mcp_search_filters_accept_eq_and_reject_range() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded
        .ensure_indexes_current()
        .expect("startup index ensure should succeed");

    let put1 = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "aud048_search_ns",
            "key": "doc1",
            "payload": "concise technical answer about rust",
            "metadata": { "category": "dev" }
        }
    }));
    assert!(handle_tools_call(&put1, &executor, &storage, &default_config()).is_ok());

    // `$eq` operator form folds into the flat metadata — equality semantics.
    let eq_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "aud048_search_ns",
            "text_query": "concise",
            "filters": { "category": { "$eq": "dev" } },
            "top_k": 5
        }
    }));
    let eq_res = handle_tools_call(&eq_params, &executor, &storage, &default_config());
    let eq_val = eq_res.expect("search_memory with $eq should return");
    assert!(
        eq_val["isError"].is_null(),
        "search_memory with $eq must not error: {eq_val}"
    );
    let eq_text = eq_val["content"][0]["text"].as_str().unwrap();
    assert!(
        eq_text.contains("doc1"),
        "search_memory with $eq must return doc1, got: {eq_text}"
    );

    // Range operators cannot be expressed in a search request (flat-only slot
    // in `MemorySearchRequest`) → clear documented error, not silence.
    let gt_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "aud048_search_ns",
            "text_query": "concise",
            "filters": { "category": { "$gt": "abc" } },
            "top_k": 5
        }
    }));
    let gt_res = handle_tools_call(&gt_params, &executor, &storage, &default_config());
    let gt_val = gt_res.expect("search_memory with $gt should return a call result");
    let gt_text = gt_val["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        gt_val["isError"].is_object() || gt_text.contains("equality only"),
        "search_memory with $gt must error clearly, got: {gt_text}"
    );
    assert!(
        gt_text.contains("memory_list"),
        "range-operator error must point at memory_list, got: {gt_text}"
    );

    // FIND-180: `$or` is not representable in a search request either → the
    // same explicit rejection, never silent "$or as a field name".
    let or_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "aud048_search_ns",
            "text_query": "concise",
            "filters": { "$or": [{ "category": "dev" }] },
            "top_k": 5
        }
    }));
    let or_res = handle_tools_call(&or_params, &executor, &storage, &default_config());
    let or_val = or_res.expect("search_memory with $or should return a call result");
    let or_text = or_val["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        or_val["isError"].is_object() || or_text.contains("not supported"),
        "search_memory with $or must error clearly, got: {or_text}"
    );
    assert!(
        or_text.contains("memory_list"),
        "$or error must point at memory_list, got: {or_text}"
    );
}

// ── T15: search_memory(explain=true) shape contract (regression) ──────────
//
// The MCP response for `search_memory(explain: true)` is a FLAT ARRAY of hits.
// Each hit is `{record, score, explanation?}` where `explanation` is a
// per-hit scoring breakdown: identity, score, snippet, matched_tokens,
// matched_phrases, bm25_terms, rrf_text_rank, rrf_vector_rank.
// There is NO top-level `route` / `fusion_report` on search_memory — those
// belong to the dedicated `explain_memory_search` method. This test pins the
// real shape so the docs (SKILL.md / api-reference.md) stay truthful.

#[test]
fn test_mcp_search_memory_explain_shape() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded
        .ensure_indexes_current()
        .expect("startup index ensure should succeed");

    let put_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "t15_ns",
            "key": "doc1",
            "payload": "concise technical answer about rust",
            "vector": [1.0, 0.0, 0.0]
        }
    }));
    let put_res = handle_tools_call(&put_params, &executor, &storage, &default_config());
    assert!(put_res.is_ok(), "seed memory_put should succeed");

    let search_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {
            "namespace": "t15_ns",
            "text_query": "concise",
            "query_vector": [1.0, 0.0, 0.0],
            "top_k": 5,
            "explain": true
        }
    }));
    let res = handle_tools_call(&search_params, &executor, &storage, &default_config());
    let val = res.expect("search_memory(explain=true) should return");
    assert!(
        val["isError"].is_null(),
        "search_memory(explain=true) should not error: {val}"
    );
    let text = val["content"][0]["text"].as_str().unwrap();
    let hits: Value = serde_json::from_str(text).expect("response should be JSON");

    // Contract: flat ARRAY of hits — no top-level route/fusion_report envelope.
    let arr = hits
        .as_array()
        .expect("response should be a flat hit array");
    assert!(
        !arr.is_empty(),
        "seeded search should return at least one hit"
    );
    for hit in arr {
        assert!(
            hit.get("route").is_none() && hit.get("fusion_report").is_none(),
            "hit must not carry top-level route/fusion_report, got: {hit}"
        );
        assert!(
            hit.get("record").is_some() && hit.get("score").is_some(),
            "hit must carry record and score, got: {hit}"
        );
        let explanation = hit
            .get("explanation")
            .expect("explain=true must attach explanation");
        for field in [
            "identity",
            "score",
            "snippet",
            "matched_tokens",
            "matched_phrases",
            "bm25_terms",
            "rrf_text_rank",
            "rrf_vector_rank",
        ] {
            assert!(
                explanation.get(field).is_some(),
                "explanation must contain {field}, got: {explanation}"
            );
        }
    }
}

// ── AUD-045: memory_put accepts expires_at_ms + sparse_vector ─────────────
//
// The MCP tool schema used to omit `expires_at_ms` and `sparse_vector`, so
// clients that sent them had the fields silently dropped and the returned
// record showed `expires_at_ms: null` / `sparse_vector: null`. Both fields
// must now round-trip: expires_at_ms (absolute Unix-ms) is converted to the
// SDK input's relative ttl_ms and comes back as a non-null absolute value;
// sparse_vector (object dim id -> weight) persists and is returned.

#[test]
fn test_mcp_memory_put_accepts_expires_at_ms_and_sparse_vector() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let future_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
        + 60_000;

    let put_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "aud045_ns",
            "key": "k1",
            "payload": "ttl + sparse payload",
            "expires_at_ms": future_ms,
            "sparse_vector": { "0": 0.5, "7": 1.25 }
        }
    }));
    let put_res = handle_tools_call(&put_params, &executor, &storage, &default_config());
    assert!(put_res.is_ok(), "memory_put with TTL+sparse should succeed");
    let put_val = put_res.unwrap();
    assert!(
        put_val["isError"].is_null(),
        "memory_put with TTL+sparse should not error: {put_val}"
    );
    let put_text = put_val["content"][0]["text"].as_str().unwrap();
    let record: Value = serde_json::from_str(put_text).expect("put response should be JSON");
    assert!(
        record["expires_at_ms"].is_number(),
        "record must carry a non-null expires_at_ms, got: {record}"
    );
    assert_eq!(
        record["sparse_vector"]["0"], 0.5,
        "sparse_vector dim 0 must round-trip, got: {record}"
    );
    assert_eq!(
        record["sparse_vector"]["7"], 1.25,
        "sparse_vector dim 7 must round-trip, got: {record}"
    );

    // Persistence: a get must return the same stored TTL and sparse vector.
    let get_params = Some(json!({
        "name": "memory_get",
        "arguments": { "namespace": "aud045_ns", "key": "k1" }
    }));
    let get_res = handle_tools_call(&get_params, &executor, &storage, &default_config());
    assert!(get_res.is_ok(), "memory_get should succeed");
    let get_val = get_res.unwrap();
    let get_text = get_val["content"][0]["text"].as_str().unwrap();
    let fetched: Value = serde_json::from_str(get_text).expect("get response should be JSON");
    assert!(
        fetched["expires_at_ms"].is_number(),
        "persisted record must keep expires_at_ms, got: {fetched}"
    );
    assert_eq!(
        fetched["sparse_vector"]["0"], 0.5,
        "persisted record must keep sparse_vector dim 0, got: {fetched}"
    );
    assert_eq!(
        fetched["sparse_vector"]["7"], 1.25,
        "persisted record must keep sparse_vector dim 7, got: {fetched}"
    );
}

// AUD-045 backward compatibility: omitting both new fields must keep the
// previous behaviour (record without TTL / sparse, no error).
#[test]
fn test_mcp_memory_put_without_ttl_or_sparse_stays_backward_compatible() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let put_params = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "aud045_plain_ns",
            "key": "k",
            "payload": "plain"
        }
    }));
    let put_res = handle_tools_call(&put_params, &executor, &storage, &default_config());
    assert!(put_res.is_ok(), "plain memory_put should succeed");
    let put_val = put_res.unwrap();
    assert!(
        put_val["isError"].is_null(),
        "plain memory_put should not error: {put_val}"
    );
    let put_text = put_val["content"][0]["text"].as_str().unwrap();
    let record: Value = serde_json::from_str(put_text).expect("put response should be JSON");
    assert!(
        record["expires_at_ms"].is_null() || record.get("expires_at_ms").is_none(),
        "record without TTL must have null/absent expires_at_ms, got: {record}"
    );
    assert!(
        record["sparse_vector"].is_null() || record.get("sparse_vector").is_none(),
        "record without sparse must have null/absent sparse_vector, got: {record}"
    );
}

// AUD-045: invalid sparse_vector / expires_at_ms must fail explicitly — the
// fix must never silently drop a field a client sent (the original bug).
#[test]
fn test_mcp_memory_put_rejects_invalid_sparse_and_ttl() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let bad_sparse = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "aud045_bad_ns",
            "key": "k",
            "payload": "p",
            "sparse_vector": [0.5, 1.25]
        }
    }));
    let sparse_res = handle_tools_call(&bad_sparse, &executor, &storage, &default_config());
    let sparse_err = sparse_res.expect_err("array sparse_vector must be rejected");
    assert!(
        sparse_err["code"].is_number(),
        "array sparse_vector must fail with a JSON-RPC error, got: {sparse_err}"
    );

    let bad_ttl = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "aud045_bad_ns",
            "key": "k",
            "payload": "p",
            "expires_at_ms": "not-a-number"
        }
    }));
    let ttl_res = handle_tools_call(&bad_ttl, &executor, &storage, &default_config());
    let ttl_err = ttl_res.expect_err("non-numeric expires_at_ms must be rejected");
    assert!(
        ttl_err["code"].is_number(),
        "non-numeric expires_at_ms must fail with a JSON-RPC error, got: {ttl_err}"
    );
}

// ── MCP-16/MCP-23: maintenance tools (purge_expired/compact_wal/flush/compact_layout) ──

fn maintenance_call(
    executor: &Executor<'_>,
    storage: &Arc<StorageEngine>,
    name: &str,
) -> Result<Value, Value> {
    handle_tools_call(
        &Some(json!({ "name": name, "arguments": {} })),
        executor,
        storage,
        &default_config(),
    )
}

#[test]
fn test_maintenance_tools_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Expired record: expires_at_ms=1 is in the past → saturates ttl_ms to 0
    // → expires immediately. A live record must survive the purge.
    let put_expired = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "maint_ns",
            "key": "ephemeral",
            "payload": "short lived record",
            "expires_at_ms": 1u64
        }
    }));
    let put_val = handle_tools_call(&put_expired, &executor, &storage, &default_config()).unwrap();
    assert!(
        put_val["isError"].is_null(),
        "expired put failed: {}",
        put_val["content"][0]["text"]
    );

    let put_durable = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "maint_ns",
            "key": "durable",
            "payload": "long lived record"
        }
    }));
    let put_val2 = handle_tools_call(&put_durable, &executor, &storage, &default_config()).unwrap();
    assert!(
        put_val2["isError"].is_null(),
        "durable put failed: {}",
        put_val2["content"][0]["text"]
    );

    // purge_expired compares now > expires_at_ms; give the clock room to move.
    thread::sleep(std::time::Duration::from_millis(20));

    // 1. purge_expired → purged >= 1
    let purge_val = maintenance_call(&executor, &storage, "purge_expired").unwrap();
    assert!(
        purge_val["isError"].is_null(),
        "purge_expired failed: {}",
        purge_val["content"][0]["text"]
    );
    let purged: Value = serde_json::from_str(purge_val["content"][0]["text"].as_str().unwrap())
        .expect("purge_expired payload must be JSON");
    assert_eq!(
        purged["purged"], 1,
        "expected exactly the expired record purged"
    );

    // 2. The durable record survived.
    let get_val = handle_tools_call(
        &Some(json!({
            "name": "memory_get",
            "arguments": { "namespace": "maint_ns", "key": "durable" }
        })),
        &executor,
        &storage,
        &default_config(),
    )
    .unwrap();
    assert!(
        get_val["isError"].is_null(),
        "durable record must survive purge: {}",
        get_val["content"][0]["text"]
    );

    // 3. flush → flushed:true; compact_wal → compacted_wal:true;
    //    compact_layout → bytes_reclaimed number.
    for (tool, key) in [("flush", "flushed"), ("compact_wal", "compacted_wal")] {
        let res = maintenance_call(&executor, &storage, tool).unwrap();
        assert!(
            res["isError"].is_null(),
            "{tool} failed: {}",
            res["content"][0]["text"]
        );
        let payload: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap())
            .expect("payload must be JSON");
        assert_eq!(payload[key], true, "{tool} must report success via {key}");
    }

    let layout_val = maintenance_call(&executor, &storage, "compact_layout").unwrap();
    assert!(
        layout_val["isError"].is_null(),
        "compact_layout failed: {}",
        layout_val["content"][0]["text"]
    );
    let layout: Value = serde_json::from_str(layout_val["content"][0]["text"].as_str().unwrap())
        .expect("compact_layout payload must be JSON");
    assert!(
        layout["bytes_reclaimed"].is_u64(),
        "compact_layout must return a byte count, got: {layout}"
    );
}

#[test]
fn test_mcp_tools_list_includes_backup_restore() {
    let res = handle_tools_list(&default_config()).unwrap();
    let tools = res["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    for tool in ["export", "import", "bulk_import_file", "bulk_import_stream"] {
        assert!(names.contains(&tool), "tools should include {tool}");
    }
}

/// MCP-17: round-trip export → import into a FRESH database → get returns the
/// same payload/metadata. Also covers multi-namespace export_all and malformed
/// line handling.
#[test]
fn test_mcp_tool_flow_backup_restore_roundtrip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Seed two namespaces with metadata so fidelity is checkable.
    for (ns, key, payload, prio) in [
        ("backup_ns", "alpha", "Alpha payload", 1),
        ("backup_ns", "beta", "Beta payload", 2),
        ("other_ns", "gamma", "Gamma payload", 3),
    ] {
        let params = Some(json!({
            "name": "memory_put",
            "arguments": {"namespace": ns, "key": key, "payload": payload, "metadata": {"priority": prio}}
        }));
        handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
    }

    // Single-namespace export → exactly 2 lines.
    let export_ns = Some(json!({
        "name": "export",
        "arguments": {"namespace": "backup_ns"}
    }));
    let res = handle_tools_call(&export_ns, &executor, &storage, &default_config()).unwrap();
    assert!(res["isError"].is_null(), "namespace export failed");
    let ns_jsonl = res["content"][0]["text"].as_str().unwrap();
    assert_eq!(
        ns_jsonl.lines().count(),
        2,
        "expected 2 records: {ns_jsonl}"
    );

    // export (all namespaces) → includes both namespaces, 3 lines.
    let export_all = Some(json!({ "name": "export", "arguments": {} }));
    let res = handle_tools_call(&export_all, &executor, &storage, &default_config()).unwrap();
    assert!(res["isError"].is_null(), "export all failed");
    let all_jsonl = res["content"][0]["text"].as_str().unwrap().to_string();
    assert_eq!(
        all_jsonl.lines().count(),
        3,
        "expected 3 records: {all_jsonl}"
    );
    assert!(all_jsonl.contains("backup_ns") && all_jsonl.contains("other_ns"));

    // Restore into a FRESH database and verify the report.
    let (_dir2, storage2) = setup_storage();
    let executor2 = Executor::new(&storage2);
    let import = Some(json!({
        "name": "import",
        "arguments": {"content": all_jsonl}
    }));
    let res = handle_tools_call(&import, &executor2, &storage2, &default_config()).unwrap();
    assert!(res["isError"].is_null(), "import failed");
    let report: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(report["inserted"], 3);
    assert_eq!(report["errors"], 0);

    // Round-trip equality: same payload/metadata after restore.
    let get = Some(json!({
        "name": "memory_get",
        "arguments": {"namespace": "backup_ns", "key": "alpha"}
    }));
    let res = handle_tools_call(&get, &executor2, &storage2, &default_config()).unwrap();
    let rec: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(rec["payload"], "Alpha payload");
    // Metadata round-trips as a tagged Value.
    assert_eq!(rec["metadata"]["priority"], json!({"Int": 1}));

    // Malformed line is counted as an error, not a crash; empty lines skipped.
    let bad_import = Some(json!({
        "name": "import",
        "arguments": {"content": "{not json}\n\n"}
    }));
    let res = handle_tools_call(&bad_import, &executor2, &storage2, &default_config()).unwrap();
    let report: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(report["errors"], 1);
    assert_eq!(report["skipped"], 1);
}

/// R3 (ADR-046 §D7 path test — MCP): the `import` tool accepts v1 JSONL lines
/// and normalizes them (valid_at := created_at, invalid_at := superseded_at,
/// confidence := D_a).
#[test]
fn test_mcp_import_v1_line_normalizes() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let v1 = r#"{"schema_version":1,"namespace":"v1ns","key":"a","payload":"old data","metadata":{},"vector":null,"created_at_ms":1000,"updated_at_ms":2000,"version":2,"expires_at_ms":null,"superseded_by":"b","superseded_at_ms":1500}"#;
    let import = Some(json!({
        "name": "import",
        "arguments": {"content": format!("{v1}\n")}
    }));
    let res = handle_tools_call(&import, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "v1 import failed: {}",
        res["content"][0]["text"]
    );
    let report: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(report["inserted"], 1);
    assert_eq!(report["errors"], 0);

    let get = Some(json!({
        "name": "memory_get",
        "arguments": {"namespace": "v1ns", "key": "a"}
    }));
    let res = handle_tools_call(&get, &executor, &storage, &default_config()).unwrap();
    let rec: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(rec["valid_at_ms"], 1000, "valid_at := created_at");
    assert_eq!(rec["invalid_at_ms"], 1500, "invalid_at := superseded_at");
    assert_eq!(rec["confidence"], 1.0, "v1 normalization: D_a");
}

/// MCP-25: NDJSON bulk import via stream (count correct + record landed), and
/// a nonexistent host path returns clear error_content instead of an Err.
#[test]
fn test_mcp_bulk_import_stream_ndjson_and_missing_file() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // NDJSON of 100 records → count correct.
    let mut ndjson = String::new();
    for i in 0..100 {
        ndjson.push_str(&format!(
            "{{\"namespace\":\"bulk_ns\",\"key\":\"k{i}\",\"payload\":\"payload {i}\",\"metadata\":{{}}}}\n"
        ));
    }
    let params = Some(json!({
        "name": "bulk_import_stream",
        "arguments": {"content": ndjson}
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "bulk_import_stream failed: {}",
        res["content"][0]["text"]
    );
    let report: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(report["total_records"], 100);
    assert_eq!(report["batches_committed"], 1);

    // NOTE: bulk-imported records are intentionally NOT asserted via
    // memory_get: the core's bulk_import_stream writes raw nodes without the
    // internal __vanta_namespace/__vanta_key fields, so they are not
    // addressable through the record API (pre-existing SDK limitation,
    // tracked in docs/dev/Backlog.md). The tool contract is the report counts.

    // Malformed NDJSON line → error_content naming the line.
    let bad = Some(json!({
        "name": "bulk_import_stream",
        "arguments": {"content": "{\"namespace\":\"x\"\n"}
    }));
    let res = handle_tools_call(&bad, &executor, &storage, &default_config()).unwrap();
    assert_eq!(res["isError"], true);
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("malformed NDJSON at line 1"),
        "unexpected error text: {}",
        res["content"][0]["text"]
    );

    // Nonexistent host file path → clear error_content (MEM-32), never Err.
    let missing = Some(json!({
        "name": "bulk_import_file",
        "arguments": {"path": "./definitively/missing_dump.vdbdump"}
    }));
    let res = handle_tools_call(&missing, &executor, &storage, &default_config()).unwrap();
    assert_eq!(res["isError"], true);
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            // ERR-MCP-01: structured envelope replaced the old
            // "Bulk Import File Error" prefix; canonical code + path.
            .contains("VANTADB_IO_ERROR")
            && res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("cannot import from"),
        "unexpected error text: {}",
        res["content"][0]["text"]
    );
}

/// MCP-18: put 3 records with metadata → delete_by_filter matches a subset →
/// list reflects the deletion and the returned count is correct.
#[test]
fn test_memory_delete_by_filter_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    for (key, env) in [("task_a", "dev"), ("task_b", "prod"), ("task_c", "prod")] {
        let put = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "filter_ns",
                "key": key,
                "payload": format!("payload of {key}"),
                "metadata": {"env": env}
            }
        }));
        let res = handle_tools_call(&put, &executor, &storage, &default_config()).unwrap();
        assert!(
            res["isError"].is_null(),
            "memory_put {key} should succeed: {}",
            res["content"][0]["text"]
        );
    }

    // Delete the single dev record via filter.
    let del = Some(json!({
        "name": "memory_delete_by_filter",
        "arguments": {
            "namespace": "filter_ns",
            "filters": {"env": "dev"}
        }
    }));
    let res = handle_tools_call(&del, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "delete_by_filter should succeed: {}",
        res["content"][0]["text"]
    );
    assert_eq!(
        res["content"][0]["text"].as_str().unwrap(),
        r#"{"deleted_count":1}"#,
        "count returned must match the filtered subset"
    );

    // List reflects the deletion: only the two prod records remain.
    let list = Some(json!({
        "name": "memory_list",
        "arguments": {"namespace": "filter_ns"}
    }));
    let res = handle_tools_call(&list, &executor, &storage, &default_config()).unwrap();
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(
        !text.contains("task_a"),
        "deleted record must not be listed"
    );
    assert!(text.contains("task_b") && text.contains("task_c"));

    // FIND-180: the same wire accepts an additive `$or` group; the union is
    // deleted once (task_b and task_c both match env=prod).
    let del_or = Some(json!({
        "name": "memory_delete_by_filter",
        "arguments": {
            "namespace": "filter_ns",
            "filters": {"$or": [{"env": "prod"}, {"env": "staging"}]}
        }
    }));
    let res = handle_tools_call(&del_or, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "delete_by_filter with $or should succeed: {}",
        res["content"][0]["text"]
    );
    assert_eq!(
        res["content"][0]["text"].as_str().unwrap(),
        r#"{"deleted_count":2}"#,
        "$or deletes the union exactly once"
    );
    let res = handle_tools_call(&list, &executor, &storage, &default_config()).unwrap();
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(
        !text.contains("task_b") && !text.contains("task_c"),
        "$or-deleted records must not be listed: {text}"
    );
}

/// MCP-18: operator filter ($gt) and guard rails (empty filters rejected,
/// MEM-32 error shape, missing params → invalid_params).
#[test]
fn test_memory_delete_by_filter_validation() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    for (i, prio) in [1u64, 5, 9].iter().enumerate() {
        let put = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "filter_ns",
                "key": format!("rec_{i}"),
                "payload": "x",
                "metadata": {"priority": prio}
            }
        }));
        handle_tools_call(&put, &executor, &storage, &default_config()).unwrap();
    }

    // $gt operator deletes the subset priority > 1.
    let del = Some(json!({
        "name": "memory_delete_by_filter",
        "arguments": {
            "namespace": "filter_ns",
            "filters": {"priority": {"$gt": 1}}
        }
    }));
    let res = handle_tools_call(&del, &executor, &storage, &default_config()).unwrap();
    assert_eq!(
        res["content"][0]["text"].as_str().unwrap(),
        r#"{"deleted_count":2}"#
    );

    // Empty filters object → SDK guard rail surfaces as error_content (MEM-32).
    let empty = Some(json!({
        "name": "memory_delete_by_filter",
        "arguments": {"namespace": "filter_ns", "filters": {}}
    }));
    let res = handle_tools_call(&empty, &executor, &storage, &default_config()).unwrap();
    assert_eq!(res["isError"], true);
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("at least one filter"),
        "unexpected error text: {}",
        res["content"][0]["text"]
    );

    // Missing 'filters' param → JSON-RPC invalid_params Err (param-shape error).
    let no_filters = Some(json!({
        "name": "memory_delete_by_filter",
        "arguments": {"namespace": "filter_ns"}
    }));
    assert!(
        handle_tools_call(&no_filters, &executor, &storage, &default_config()).is_err(),
        "missing 'filters' must surface as an invalid_params error"
    );

    // Unknown operator → explicit invalid_params.
    let bad_op = Some(json!({
        "name": "memory_delete_by_filter",
        "arguments": {"namespace": "filter_ns", "filters": {"p": {"$weird": 1}}}
    }));
    let err = handle_tools_call(&bad_op, &executor, &storage, &default_config())
        .expect_err("unknown operator must fail");
    assert!(
        err.to_string().contains("$eq, $neq, $gt"),
        "unexpected error: {}",
        err
    );
}

/// MCP-19: put_batch of 3 records → memory_list returns all 3. Duplicate keys
/// inside a batch are UPSERTs with version bump (documented SDK semantics),
/// and one malformed input fails the whole call before any write (all-or-nothing).
#[test]
fn test_memory_put_batch_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let batch = Some(json!({
        "name": "memory_put_batch",
        "arguments": {
            "inputs": [
                {"namespace": "batch_ns", "key": "k1", "payload": "one"},
                {"namespace": "batch_ns", "key": "k2", "payload": "two",
                 "metadata": {"env": "prod"}},
                {"namespace": "batch_ns", "key": "k3", "payload": "three"}
            ]
        }
    }));
    let res = handle_tools_call(&batch, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "put_batch should succeed: {}",
        res["content"][0]["text"]
    );
    let records: Vec<Value> =
        serde_json::from_str::<Value>(res["content"][0]["text"].as_str().unwrap())
            .expect("put_batch result should serialize as a JSON envelope")["records"]
            .as_array()
            .cloned()
            .expect("put_batch envelope must carry a 'records' array (EMB-14)");
    assert_eq!(records.len(), 3);

    // memory_list returns the 3 batch-inserted records (derived indexes rebuilt
    // by the SDK after each batch — list/count must not return 0).
    let list = Some(json!({
        "name": "memory_list",
        "arguments": {"namespace": "batch_ns"}
    }));
    let res = handle_tools_call(&list, &executor, &storage, &default_config()).unwrap();
    let text = res["content"][0]["text"].as_str().unwrap();
    for key in ["k1", "k2", "k3"] {
        assert!(text.contains(key), "list should contain {key}");
    }

    // Duplicate key in a second batch → upsert, not error; k2 version bumps.
    let dup = Some(json!({
        "name": "memory_put_batch",
        "arguments": {
            "inputs": [
                {"namespace": "batch_ns", "key": "k2", "payload": "two v2"},
                {"namespace": "batch_ns", "key": "k4", "payload": "four"}
            ]
        }
    }));
    let res = handle_tools_call(&dup, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "duplicate key is an upsert, not an error: {}",
        res["content"][0]["text"]
    );
    let get = Some(json!({
        "name": "memory_get",
        "arguments": {"namespace": "batch_ns", "key": "k2"}
    }));
    let res = handle_tools_call(&get, &executor, &storage, &default_config()).unwrap();
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("two v2"), "upserted payload wins");
    assert!(
        text.contains(r#""version":2"#),
        "version must bump on upsert: {}",
        text
    );

    // Malformed input (missing 'payload') → whole call fails as invalid_params,
    // nothing from the batch is written (SDK validates every input upfront).
    let bad = Some(json!({
        "name": "memory_put_batch",
        "arguments": {
            "inputs": [
                {"namespace": "batch_ns", "key": "good_key", "payload": "ok"},
                {"namespace": "batch_ns", "key": "bad_key"}
            ]
        }
    }));
    assert!(
        handle_tools_call(&bad, &executor, &storage, &default_config()).is_err(),
        "malformed input must surface as invalid_params"
    );
    let get_bad = Some(json!({
        "name": "memory_get",
        "arguments": {"namespace": "batch_ns", "key": "good_key"}
    }));
    let res = handle_tools_call(&get_bad, &executor, &storage, &default_config()).unwrap();
    assert_eq!(
        res["isError"], true,
        "all-or-nothing: good_key from the failed batch must NOT exist"
    );
}

/// MCP-19: vector dim mismatch against the live HNSW index is rejected at this
/// trust boundary (parity with memory_put AUD-046), and empty inputs array is
/// a param error.
#[test]
fn test_memory_put_batch_vector_and_empty_validation() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    // Define index dim = 3 with a vectorized record.
    let seed = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "vec_ns", "key": "seed", "payload": "s",
            "vector": [1.0, 0.0, 0.0]
        }
    }));
    handle_tools_call(&seed, &executor, &storage, &cfg).unwrap();

    // Batch carrying a mismatched-dim vector → domain error as error_content.
    let mismatch = Some(json!({
        "name": "memory_put_batch",
        "arguments": {
            "inputs": [
                {"namespace": "vec_ns", "key": "ok", "payload": "fine"},
                {"namespace": "vec_ns", "key": "bad_vec", "payload": "v",
                 "vector": [1.0, 2.0]}
            ]
        }
    }));
    let res = handle_tools_call(&mismatch, &executor, &storage, &cfg).unwrap();
    assert_eq!(res["isError"], true);
    assert!(
        res["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("dimension"),
        "unexpected error text: {}",
        res["content"][0]["text"]
    );

    // Empty inputs array → invalid_params.
    let none = Some(json!({
        "name": "memory_put_batch",
        "arguments": {"inputs": []}
    }));
    assert!(handle_tools_call(&none, &executor, &storage, &cfg).is_err());
}

// ── FIND-278 (SCH-02/04): provenance fields on memory_put / memory_put_batch ──

/// Helper: `memory_get` structuredContent for assertions.
fn mcp_get_record(
    storage: &Arc<StorageEngine>,
    executor: &Executor<'_>,
    ns: &str,
    key: &str,
) -> Value {
    let get = Some(json!({
        "name": "memory_get",
        "arguments": {"namespace": ns, "key": key}
    }));
    let res = handle_tools_call(&get, executor, storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "memory_get {ns}/{key} failed: {res}"
    );
    res["structuredContent"].clone()
}

/// FIND-278: `memory_put` accepts `confidence`, `confidence_class` and
/// `derived_from` and persists them — a declared asserted score round-trips
/// verbatim, and a derived record gets its score computed from parents
/// (min(parents) × DERIVATION_DISCOUNT = 0.5 × 0.9 = 0.45).
#[test]
fn test_memory_put_provenance_fields() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    // Asserted record with a declared score below D_a (1.0).
    let put = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "prov", "key": "parent", "payload": "parent fact",
            "confidence": 0.5,
            "confidence_class": "asserted"
        }
    }));
    let res = handle_tools_call(&put, &executor, &storage, &cfg).unwrap();
    assert!(
        res["isError"].is_null(),
        "memory_put with provenance fields should succeed: {res}"
    );

    let rec = mcp_get_record(&storage, &executor, "prov", "parent");
    assert!(
        (rec["confidence"].as_f64().unwrap() - 0.5).abs() < 1e-6,
        "declared confidence must round-trip, got: {rec}"
    );
    assert_eq!(rec["confidence_class"], "Asserted");
    assert_eq!(rec["derived_from"], json!([]));

    // Derived record: score computed from parents (declared score forbidden),
    // parents persisted on the record.
    let put = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "prov", "key": "child", "payload": "derived fact",
            "confidence_class": "derived",
            "derived_from": ["parent"]
        }
    }));
    let res = handle_tools_call(&put, &executor, &storage, &cfg).unwrap();
    assert!(
        res["isError"].is_null(),
        "derived memory_put should succeed: {res}"
    );

    let rec = mcp_get_record(&storage, &executor, "prov", "child");
    assert_eq!(rec["confidence_class"], "Derived");
    assert_eq!(rec["derived_from"], json!(["parent"]));
    assert!(
        (rec["confidence"].as_f64().unwrap() - 0.45).abs() < 1e-6,
        "derived score must be min(parents) × 0.9, got: {rec}"
    );
}

/// FIND-278: `memory_put` without the provenance fields preserves the v1
/// defaults — asserted class, D_a confidence (1.0), empty lineage.
#[test]
fn test_memory_put_provenance_defaults() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let put = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "prov_default", "key": "plain", "payload": "no provenance args"
        }
    }));
    let res = handle_tools_call(&put, &executor, &storage, &cfg).unwrap();
    assert!(res["isError"].is_null(), "plain put failed: {res}");

    let rec = mcp_get_record(&storage, &executor, "prov_default", "plain");
    assert_eq!(rec["confidence_class"], "Asserted");
    assert!(
        (rec["confidence"].as_f64().unwrap() - 1.0).abs() < 1e-6,
        "absent confidence must default to D_a (1.0), got: {rec}"
    );
    assert_eq!(rec["derived_from"], json!([]));
}

/// FIND-278: trust-boundary validation of the provenance fields —
/// out-of-range/non-finite `confidence`, unknown `confidence_class`, and a
/// malformed `derived_from` are rejected as JSON-RPC invalid params (-32602),
/// never silently coerced. Cross-field rules (derived+declared score,
/// asserted+parents) stay domain errors via the core boundary.
#[test]
fn test_memory_put_provenance_boundary_validation() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    for (label, args) in [
        ("out-of-range confidence", json!({"confidence": 1.5})),
        ("negative confidence", json!({"confidence": -0.1})),
        ("non-numeric confidence", json!({"confidence": "high"})),
        (
            "unknown confidence_class",
            json!({"confidence_class": "observed"}),
        ),
        (
            "non-string confidence_class",
            json!({"confidence_class": 3}),
        ),
        ("non-array derived_from", json!({"derived_from": "parent"})),
        ("non-string parent", json!({"derived_from": [42]})),
        // NOTE: a non-finite confidence is not a reachable wire case —
        // `serde_json` itself rejects `1e999`/`NaN`/`Infinity` at parse
        // ("number out of range"), and `json!(f64::INFINITY)` degrades to
        // `null` (covered by the non-numeric case). The transport is the
        // guard; core-side `is_finite` validation exists regardless.
    ] {
        let mut arguments = json!({
            "namespace": "prov_bad", "key": "k", "payload": "x"
        });
        arguments
            .as_object_mut()
            .unwrap()
            .extend(args.as_object().unwrap().clone());
        let call = Some(json!({"name": "memory_put", "arguments": arguments}));
        let err = handle_tools_call(&call, &executor, &storage, &cfg)
            .expect_err(&format!("{label} must be rejected as invalid params"));
        assert_eq!(err["code"], -32602, "{label}: got {err}");
    }

    // Seed a parent, then check core cross-field rules surface as typed
    // domain errors (isError content, VANTADB_VALIDATION_ERROR) — not -32602:
    // the core is the single source of truth for derived/asserted invariants.
    let parent = Some(json!({
        "name": "memory_put",
        "arguments": {"namespace": "prov_bad", "key": "p", "payload": "p"}
    }));
    handle_tools_call(&parent, &executor, &storage, &cfg).unwrap();

    // derived + declared confidence → D4b rejection.
    let call = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "prov_bad", "key": "d1", "payload": "x",
            "confidence_class": "derived", "derived_from": ["p"],
            "confidence": 0.9
        }
    }));
    let res = handle_tools_call(&call, &executor, &storage, &cfg).unwrap();
    assert_eq!(res["isError"], true, "derived+confidence must fail: {res}");

    // derived without parents → V1 rejection.
    let call = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "prov_bad", "key": "d2", "payload": "x",
            "confidence_class": "derived"
        }
    }));
    let res = handle_tools_call(&call, &executor, &storage, &cfg).unwrap();
    assert_eq!(
        res["isError"], true,
        "derived without parents must fail: {res}"
    );

    // asserted + derived_from → V1 rejection.
    let call = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "prov_bad", "key": "d3", "payload": "x",
            "derived_from": ["p"]
        }
    }));
    let res = handle_tools_call(&call, &executor, &storage, &cfg).unwrap();
    assert_eq!(res["isError"], true, "asserted+parents must fail: {res}");
}

/// FIND-278: `memory_put_batch` accepts the provenance fields per record —
/// a mixed batch (plain default, declared asserted score, derived child)
/// persists each record's own values, not a global default.
#[test]
fn test_memory_put_batch_provenance_fields() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let batch = Some(json!({
        "name": "memory_put_batch",
        "arguments": {
            "inputs": [
                {"namespace": "prov_batch", "key": "plain",
                 "payload": "defaults"},
                {"namespace": "prov_batch", "key": "weak",
                 "payload": "low confidence",
                 "confidence": 0.2, "confidence_class": "asserted"},
                {"namespace": "prov_batch", "key": "child",
                 "payload": "derived from weak",
                 "confidence_class": "Derived", "derived_from": ["weak"]}
            ]
        }
    }));
    let res = handle_tools_call(&batch, &executor, &storage, &cfg).unwrap();
    assert!(
        res["isError"].is_null(),
        "mixed provenance batch should succeed: {}",
        res["content"][0]["text"]
    );

    let plain = mcp_get_record(&storage, &executor, "prov_batch", "plain");
    assert_eq!(plain["confidence_class"], "Asserted");
    assert!((plain["confidence"].as_f64().unwrap() - 1.0).abs() < 1e-6);

    let weak = mcp_get_record(&storage, &executor, "prov_batch", "weak");
    assert_eq!(weak["confidence_class"], "Asserted");
    assert!((weak["confidence"].as_f64().unwrap() - 0.2).abs() < 1e-6);

    let child = mcp_get_record(&storage, &executor, "prov_batch", "child");
    assert_eq!(child["confidence_class"], "Derived");
    assert_eq!(child["derived_from"], json!(["weak"]));
    assert!(
        (child["confidence"].as_f64().unwrap() - 0.18).abs() < 1e-6,
        "derived batch score must be 0.2 × 0.9, got: {child}"
    );

    // A malformed provenance field inside ANY item fails the whole call
    // (all-or-nothing boundary validation), same as any other field.
    let bad = Some(json!({
        "name": "memory_put_batch",
        "arguments": {
            "inputs": [
                {"namespace": "prov_batch", "key": "ok2", "payload": "fine"},
                {"namespace": "prov_batch", "key": "bad",
                 "payload": "x", "confidence": 2.0}
            ]
        }
    }));
    let err = handle_tools_call(&bad, &executor, &storage, &cfg)
        .expect_err("out-of-range confidence in a batch item must be invalid params");
    assert_eq!(err["code"], -32602, "got: {err}");
    let get = Some(json!({
        "name": "memory_get",
        "arguments": {"namespace": "prov_batch", "key": "ok2"}
    }));
    let res = handle_tools_call(&get, &executor, &storage, &cfg).unwrap();
    assert_eq!(
        res["isError"], true,
        "all-or-nothing: ok2 from the failed batch must NOT exist"
    );
}

/// FIND-278 (P2-01): the batch derivation walk must see `seen` ∪ store —
/// a batch can commit a 2-cycle (`B→A ∧ A→B` via upsert) or a chain
/// deeper than MAX_DERIVATION_DEPTH only if ancestors resolve solely
/// against committed store records.
#[test]
fn test_memory_put_batch_derivation_cycle_and_depth_via_seen() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    // Seed `a` as a plain asserted record in the store.
    let put = Some(json!({
        "name": "memory_put",
        "arguments": {"namespace": "cyc", "key": "a", "payload": "seed",
                      "confidence": 0.5, "confidence_class": "asserted"}
    }));
    let res = handle_tools_call(&put, &executor, &storage, &cfg).unwrap();
    assert!(res["isError"].is_null(), "seed put failed: {res}");

    // Batch: b(new) derives from a(store); a(upsert) derives from b(seen).
    // If the ancestor walk ignored `seen`, a's chain would see no parents
    // for b and commit the cycle a→b ∧ b→a.
    let batch = Some(json!({
        "name": "memory_put_batch",
        "arguments": {
            "inputs": [
                {"namespace": "cyc", "key": "b", "payload": "derives from a",
                 "confidence_class": "derived", "derived_from": ["a"]},
                {"namespace": "cyc", "key": "a", "payload": "upsert derives from b",
                 "confidence_class": "derived", "derived_from": ["b"]}
            ]
        }
    }));
    let err = handle_tools_call(&batch, &executor, &storage, &cfg).unwrap();
    assert_eq!(
        err["isError"], true,
        "batch committing a derivation cycle must fail: {err}"
    );
    let txt = err["content"][0]["text"].as_str().unwrap_or_default();
    assert!(txt.contains("cycle"), "expected cycle error, got: {txt}");

    // Depth bypass: seed `base`, then a batch chain d1→base, d2→d1, …
    // d17→d16 exceeds MAX_DERIVATION_DEPTH (16). Without `seen` the walk
    // saw only committed ancestors and accepted arbitrary depth.
    let base = Some(json!({
        "name": "memory_put",
        "arguments": {"namespace": "deep", "key": "base", "payload": "root",
                      "confidence": 0.9, "confidence_class": "asserted"}
    }));
    let res = handle_tools_call(&base, &executor, &storage, &cfg).unwrap();
    assert!(res["isError"].is_null(), "base put failed: {res}");

    let mut inputs = vec![json!({"namespace": "deep", "key": "d1",
        "payload": "chain", "confidence_class": "derived",
        "derived_from": ["base"]})];
    for i in 2..=17usize {
        inputs.push(json!({"namespace": "deep", "key": format!("d{i}"),
            "payload": "chain", "confidence_class": "derived",
            "derived_from": [format!("d{}", i - 1)]}));
    }
    let batch = Some(json!({
        "name": "memory_put_batch",
        "arguments": {"inputs": inputs}
    }));
    let err = handle_tools_call(&batch, &executor, &storage, &cfg).unwrap();
    assert_eq!(
        err["isError"], true,
        "batch exceeding MAX_DERIVATION_DEPTH must fail: {err}"
    );
    let txt = err["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        txt.contains("MAX_DERIVATION_DEPTH"),
        "expected depth error, got: {txt}"
    );
}

/// FIND-278 (pre-mortem guard): the JSON Schema advertised by `tools/list`
/// documents the three optional provenance parameters on BOTH `memory_put`
/// and the `memory_put_batch` items — the schema and `parse_memory_input` /
/// the put handler must not drift apart.
#[test]
fn test_memory_put_provenance_schema() {
    let res = handle_tools_list(&default_config()).unwrap();
    let tools = res["tools"].as_array().unwrap();

    let put = tools
        .iter()
        .find(|t| t["name"] == "memory_put")
        .expect("memory_put listed");
    let props = &put["inputSchema"]["properties"];
    for field in ["confidence", "confidence_class", "derived_from"] {
        assert!(
            props.get(field).is_some(),
            "memory_put schema must advertise '{field}'"
        );
    }
    assert_eq!(props["confidence"]["type"], "number");
    assert_eq!(props["confidence_class"]["type"], "string");
    assert_eq!(props["derived_from"]["type"], "array");

    let batch = tools
        .iter()
        .find(|t| t["name"] == "memory_put_batch")
        .expect("memory_put_batch listed");
    let item_props = &batch["inputSchema"]["properties"]["inputs"]["items"]["properties"];
    for field in ["confidence", "confidence_class", "derived_from"] {
        assert!(
            item_props.get(field).is_some(),
            "memory_put_batch item schema must advertise '{field}'"
        );
    }
}

// ── MCP-21: GDS via MCP (graph_page_rank + graph_degree_centrality) ──────

/// Builds a directed chain A(1) -> B(2) -> C(3) through the agent channel
/// (query_iql INSERT + RELATE), the same round-trip proven by MCP-27.
fn build_chain(storage: &Arc<StorageEngine>, executor: &Executor<'_>, ids: [u128; 3]) {
    for id in ids {
        let params = Some(json!({
            "name": "query_iql",
            "arguments": { "query": format!("INSERT NODE#{id} TYPE GdsNode {{ label: \"n{id}\" }}") }
        }));
        let res = handle_tools_call(&params, executor, storage, &default_config())
            .expect("iql insert ok");
        assert!(
            res["isError"].is_null(),
            "INSERT NODE#{id} failed: {}",
            res["content"][0]["text"]
        );
    }
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    for (src, dst) in [(a, b), (b, c)] {
        let params = Some(json!({
            "name": "query_iql",
            "arguments": { "query": format!("RELATE NODE#{src} --\"next\"--> NODE#{dst}") }
        }));
        let res = handle_tools_call(&params, executor, storage, &default_config())
            .expect("iql relate ok");
        assert!(
            res["isError"].is_null(),
            "RELATE {src}->{dst} failed: {}",
            res["content"][0]["text"]
        );
    }
}

#[test]
fn test_mcp_graph_page_rank_converges_on_chain() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    build_chain(&storage, &executor, [1, 2, 3]);

    let params = Some(json!({
        "name": "graph_page_rank",
        "arguments": { "roots": ["1"] }
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config());
    assert!(res.is_ok(), "graph_page_rank should succeed");
    let val = res.unwrap();
    assert!(
        val["isError"].is_null(),
        "page_rank failed: {}",
        val["content"][0]["text"]
    );

    let text = val["content"][0]["text"].as_str().unwrap();
    let parsed: Value = serde_json::from_str(text).unwrap();
    let scores = parsed["scores"].as_object().expect("scores object");

    // All three nodes of the chain are discovered and ranked; u128 ids are
    // serialized as decimal strings.
    assert_eq!(scores.len(), 3, "all chain nodes ranked: {:?}", scores);
    assert!(scores.contains_key("1") && scores.contains_key("2") && scores.contains_key("3"));

    // Standard PageRank with dangling redistribution sums to ~1.0.
    let sum: f64 = scores.values().map(|v| v.as_f64().unwrap()).sum();
    assert!(
        (sum - 1.0).abs() < 0.01,
        "ranks should sum to ~1.0, got {sum}: {:?}",
        scores
    );

    // Chain A->B->C: the dangling leaf C accumulates the most mass.
    let r1 = scores["1"].as_f64().unwrap();
    let r3 = scores["3"].as_f64().unwrap();
    assert!(r3 > r1, "leaf C ({r3}) should outrank source A ({r1})");
}

#[test]
fn test_mcp_graph_degree_centrality_chain_counts() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    build_chain(&storage, &executor, [11, 12, 13]);

    let params = Some(json!({
        "name": "graph_degree_centrality",
        "arguments": { "roots": ["11"] }
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config());
    assert!(res.is_ok(), "graph_degree_centrality should succeed");
    let val = res.unwrap();
    assert!(
        val["isError"].is_null(),
        "degree_centrality failed: {}",
        val["content"][0]["text"]
    );

    let text = val["content"][0]["text"].as_str().unwrap();
    let parsed: Value = serde_json::from_str(text).unwrap();
    let degrees = parsed["degrees"].as_object().expect("degrees object");

    assert!(degrees.contains_key("11"), "A missing: {:?}", degrees);
    assert!(degrees.contains_key("12"), "B missing: {:?}", degrees);
    assert!(degrees.contains_key("13"), "C missing: {:?}", degrees);

    let a = &degrees["11"];
    let b = &degrees["12"];
    let c = &degrees["13"];
    assert_eq!(a["in"].as_u64(), Some(0), "A has no incoming edges");
    assert_eq!(a["out"].as_u64(), Some(1), "A -> B");
    assert_eq!(b["in"].as_u64(), Some(1));
    assert_eq!(b["out"].as_u64(), Some(1));
    assert_eq!(c["in"].as_u64(), Some(1));
    assert_eq!(c["out"].as_u64(), Some(0), "C is the leaf");
}

// ── MCP-22: graph traversal via MCP ─────────────────────────────────────

#[test]
fn test_mcp_graph_traverse_bfs_order_and_dag_analysis() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    build_chain(&storage, &executor, [21, 22, 23]);

    // BFS from A visits A,B,C in breadth order.
    let bfs = Some(json!({
        "name": "graph_traverse",
        "arguments": { "start": ["21"], "mode": "bfs", "max_depth": 10 }
    }));
    let res = handle_tools_call(&bfs, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "bfs failed: {}",
        res["content"][0]["text"]
    );
    let visited: Vec<String> =
        serde_json::from_str::<Value>(res["content"][0]["text"].as_str().unwrap()).unwrap()
            ["visited"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
    assert_eq!(
        visited,
        vec!["21", "22", "23"],
        "BFS order on chain A->B->C"
    );

    // DFS from A also covers all three nodes.
    let dfs = Some(json!({
        "name": "graph_traverse",
        "arguments": { "start": ["21"], "mode": "dfs", "max_depth": 10 }
    }));
    let res = handle_tools_call(&dfs, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "dfs failed: {}",
        res["content"][0]["text"]
    );
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("21") && text.contains("22") && text.contains("23"),
        "DFS should cover the whole chain: {text}"
    );

    // Unknown mode -> self-correctable error content (MEM-32), not Err.
    let bad = Some(json!({
        "name": "graph_traverse",
        "arguments": { "start": ["21"], "mode": "spiral", "max_depth": 10 }
    }));
    let res = handle_tools_call(&bad, &executor, &storage, &default_config()).unwrap();
    assert_eq!(res["isError"], json!(true), "unknown mode must set isError");
}

#[test]
fn test_mcp_graph_topological_sort_and_is_dag() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    build_chain(&storage, &executor, [31, 32, 33]);

    // Topo sort of the DAG returns a valid order (A before B before C).
    let topo = Some(json!({
        "name": "graph_topological_sort",
        "arguments": { "roots": ["31"] }
    }));
    let res = handle_tools_call(&topo, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "topo sort failed: {}",
        res["content"][0]["text"]
    );
    let parsed: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
    let order: Vec<String> = parsed["order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    let pos = |id: &str| order.iter().position(|x| x == id).expect("node in order");
    assert!(
        pos("31") < pos("32") && pos("32") < pos("33"),
        "valid topo order: {:?}",
        order
    );

    // Chain without cycles IS a DAG...
    let dag = Some(json!({
        "name": "graph_is_dag",
        "arguments": { "roots": ["31"] }
    }));
    let res = handle_tools_call(&dag, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "is_dag failed: {}",
        res["content"][0]["text"]
    );
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("true"), "chain is a DAG: {text}");

    // ...and closing the cycle C->A makes it not a DAG.
    let cycle = Some(json!({
        "name": "query_iql",
        "arguments": { "query": "RELATE NODE#33 --\"back\"--> NODE#31" }
    }));
    let res = handle_tools_call(&cycle, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "cycle edge failed: {}",
        res["content"][0]["text"]
    );

    let dag_after = Some(json!({
        "name": "graph_is_dag",
        "arguments": { "roots": ["31"] }
    }));
    let res = handle_tools_call(&dag_after, &executor, &storage, &default_config()).unwrap();
    let text = res["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("false"), "cycled graph is not a DAG: {text}");
}

// ── MCP-20: index recovery tools (rebuild_index/audit_text_index/repair_text_index) ──

fn recovery_call(
    executor: &Executor<'_>,
    storage: &Arc<StorageEngine>,
    name: &str,
    arguments: Value,
) -> Result<Value, Value> {
    handle_tools_call(
        &Some(json!({ "name": name, "arguments": arguments })),
        executor,
        storage,
        &default_config(),
    )
}

#[test]
fn test_mcp_tools_list_includes_recovery_and_introspection() {
    let res = handle_tools_list(&default_config()).unwrap();
    let tools = res["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    for tool in [
        "rebuild_index",
        "audit_text_index",
        "repair_text_index",
        "capabilities",
        "generate_snippet",
        "list_snapshots",
        "snapshot_create",
        "snapshot_restore",
    ] {
        assert!(names.contains(&tool), "tools should include {tool}");
    }
}

#[test]
fn test_recovery_tools_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Two vector records so rebuild has something to index.
    for (key, payload) in [
        ("alpha", "the quick brown fox"),
        ("beta", "jumps over the dog"),
    ] {
        let put = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "recover_ns",
                "key": key,
                "payload": payload,
                "vector": [0.1, 0.2, 0.3, 0.4]
            }
        }));
        let val = handle_tools_call(&put, &executor, &storage, &default_config()).unwrap();
        assert!(
            val["isError"].is_null(),
            "put {key} failed: {}",
            val["content"][0]["text"]
        );
    }

    // Tests open a raw StorageEngine (server calls ensure_indexes_current at
    // startup); build the text index before auditing BM25-derived state.
    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded
        .ensure_indexes_current()
        .expect("ensure_indexes_current must succeed");

    // 1. rebuild_index → report with counts > 0 and success.
    let rb_val = recovery_call(&executor, &storage, "rebuild_index", json!({})).unwrap();
    assert!(
        rb_val["isError"].is_null(),
        "rebuild_index failed: {}",
        rb_val["content"][0]["text"]
    );
    let rb: Value = serde_json::from_str(rb_val["content"][0]["text"].as_str().unwrap())
        .expect("rebuild_index payload must be JSON");
    assert_eq!(rb["success"], true, "rebuild must succeed: {rb}");
    assert!(
        rb["scanned_nodes"].as_u64().unwrap_or(0) >= 2,
        "scanned_nodes must count the two records: {rb}"
    );
    assert!(
        rb["indexed_vectors"].as_u64().unwrap_or(0) >= 2,
        "indexed_vectors must index both vectors: {rb}"
    );

    // 2. audit_text_index on a clean namespace → no inconsistencies.
    let audit_val = recovery_call(
        &executor,
        &storage,
        "audit_text_index",
        json!({ "namespace": "recover_ns" }),
    )
    .unwrap();
    assert!(
        audit_val["isError"].is_null(),
        "audit_text_index failed: {}",
        audit_val["content"][0]["text"]
    );
    let audit: Value = serde_json::from_str(audit_val["content"][0]["text"].as_str().unwrap())
        .expect("audit payload must be JSON");
    assert_eq!(
        audit["passed"], true,
        "clean namespace must pass audit: {audit}"
    );
    assert_eq!(audit["status"], "ok", "clean namespace status: {audit}");
    assert_eq!(
        audit["mismatches"], 0,
        "no mismatches expected after rebuild: {audit}"
    );

    // 3. repair_text_index → repair report with success.
    let rep_val = recovery_call(&executor, &storage, "repair_text_index", json!({})).unwrap();
    assert!(
        rep_val["isError"].is_null(),
        "repair_text_index failed: {}",
        rep_val["content"][0]["text"]
    );
    let rep: Value = serde_json::from_str(rep_val["content"][0]["text"].as_str().unwrap())
        .expect("repair payload must be JSON");
    assert_eq!(rep["success"], true, "repair must succeed: {rep}");
    assert!(
        rep["record_count"].as_u64().unwrap_or(0) >= 2,
        "repair must reindex both records: {rep}"
    );
}

// ── MCP-26: capabilities / generate_snippet / list_snapshots ──

#[test]
fn test_capabilities_generate_snippet_list_snapshots_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // capabilities → object with the fields of Capabilities.
    let caps_val = recovery_call(&executor, &storage, "capabilities", json!({})).unwrap();
    assert!(
        caps_val["isError"].is_null(),
        "capabilities failed: {}",
        caps_val["content"][0]["text"]
    );
    let caps: Value = serde_json::from_str(caps_val["content"][0]["text"].as_str().unwrap())
        .expect("capabilities payload must be JSON");
    assert!(
        caps["runtime_profile"].is_string(),
        "runtime_profile: {caps}"
    );
    assert_eq!(caps["persistence"], true, "embedded DB persists: {caps}");
    assert_eq!(caps["vector_search"], true, "{caps}");
    assert_eq!(caps["iql_queries"], true, "{caps}");
    assert_eq!(caps["read_only"], false, "{caps}");

    // generate_snippet → snippet present for a matching term query.
    let snip_val = recovery_call(
        &executor,
        &storage,
        "generate_snippet",
        json!({
            "payload": "the quick brown fox jumps over the lazy dog",
            "text_query": "fox"
        }),
    )
    .unwrap();
    assert!(
        snip_val["isError"].is_null(),
        "generate_snippet failed: {}",
        snip_val["content"][0]["text"]
    );
    let snip: Value = serde_json::from_str(snip_val["content"][0]["text"].as_str().unwrap())
        .expect("snippet payload must be JSON");
    assert!(
        snip["snippet"].as_str().is_some(),
        "matching query must yield a snippet: {snip}"
    );

    // generate_snippet with no query terms → null handled without error.
    let none_val = recovery_call(
        &executor,
        &storage,
        "generate_snippet",
        json!({ "payload": "anything", "text_query": "   " }),
    )
    .unwrap();
    assert!(
        none_val["isError"].is_null(),
        "empty-query generate_snippet must not error: {}",
        none_val["content"][0]["text"]
    );
    let none: Value = serde_json::from_str(none_val["content"][0]["text"].as_str().unwrap())
        .expect("payload must be JSON");
    assert!(
        none["snippet"].is_null(),
        "empty query terms → null: {none}"
    );

    // list_snapshots → array (empty on a fresh DB).
    let snaps_val = recovery_call(&executor, &storage, "list_snapshots", json!({})).unwrap();
    assert!(
        snaps_val["isError"].is_null(),
        "list_snapshots failed: {}",
        snaps_val["content"][0]["text"]
    );
    let snaps: Value = serde_json::from_str(snaps_val["content"][0]["text"].as_str().unwrap())
        .expect("snapshots payload must be JSON");
    assert!(
        snaps["snapshots"].is_array(),
        "list_snapshots must return an array: {snaps}"
    );
}

// ── MCP-34a: snapshot_create ────────────────────────────────────────────

#[test]
fn test_snapshot_create_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // snapshot_create → {path, created_at} (FsSnapshot is not Serialize, so the
    // MCP handler builds the JSON manually).
    let create_val = recovery_call(
        &executor,
        &storage,
        "snapshot_create",
        json!({ "name": "s1" }),
    )
    .unwrap();
    assert!(
        create_val["isError"].is_null(),
        "snapshot_create failed: {}",
        create_val["content"][0]["text"]
    );
    let created: Value = serde_json::from_str(create_val["content"][0]["text"].as_str().unwrap())
        .expect("snapshot payload must be JSON");
    assert!(
        created["path"].is_string(),
        "snapshot must return a path: {created}"
    );
    assert!(
        created["created_at"].is_string(),
        "snapshot must return created_at: {created}"
    );

    // list_snapshots must contain the created snapshot.
    let snaps_val = recovery_call(&executor, &storage, "list_snapshots", json!({})).unwrap();
    let snaps: Value = serde_json::from_str(snaps_val["content"][0]["text"].as_str().unwrap())
        .expect("snapshots payload must be JSON");
    assert_eq!(
        snaps["snapshots"],
        json!(["s1"]),
        "created snapshot must be listed: {snaps}"
    );

    // The snapshot directory physically exists on disk (use the path the tool
    // returned — data_dir is owned by the engine, not the temp open path).
    let snap_path = created["path"].as_str().expect("path must be a string");
    assert!(
        std::path::Path::new(snap_path).is_dir(),
        "snapshot dir must exist: {snap_path}"
    );

    // Trust boundary: path traversal in the name is rejected.
    let bad = recovery_call(
        &executor,
        &storage,
        "snapshot_create",
        json!({ "name": "../../escape" }),
    )
    .unwrap();
    assert!(
        bad["isError"].as_bool() == Some(true),
        "path traversal must be rejected: {}",
        bad
    );
}

// ── MCP-34b: snapshot_restore ───────────────────────────────────────────

#[test]
fn test_snapshot_restore_requires_confirmation_and_identifier() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Seed one snapshot so the name itself would be valid.
    let create = recovery_call(
        &executor,
        &storage,
        "snapshot_create",
        json!({ "name": "r1" }),
    )
    .unwrap();
    assert!(
        create["isError"].is_null(),
        "snapshot_create failed: {}",
        create["content"][0]["text"]
    );

    // Destructive-op confirmation: missing confirm → rejected with guidance.
    let no_confirm = recovery_call(
        &executor,
        &storage,
        "snapshot_restore",
        json!({ "name": "r1" }),
    )
    .unwrap();
    assert!(
        no_confirm["isError"].as_bool() == Some(true),
        "restore without confirm must be rejected: {no_confirm}"
    );
    assert!(
        no_confirm["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .contains("confirm"),
        "rejection must ask for confirmation: {}",
        no_confirm["content"][0]["text"]
    );

    // confirm=false / non-literal values are equally rejected.
    for confirm in [json!(false), json!("yes"), json!(1)] {
        let bad = recovery_call(
            &executor,
            &storage,
            "snapshot_restore",
            json!({ "name": "r1", "confirm": confirm }),
        )
        .unwrap();
        assert!(
            bad["isError"].as_bool() == Some(true),
            "restore with confirm={confirm} must be rejected: {bad}"
        );
    }

    // Trust boundary: path traversal rejected even WITH confirm.
    let traversal = recovery_call(
        &executor,
        &storage,
        "snapshot_restore",
        json!({ "name": "../../escape", "confirm": true }),
    )
    .unwrap();
    assert!(
        traversal["isError"].as_bool() == Some(true),
        "path traversal must be rejected: {traversal}"
    );

    // Unknown snapshot with valid identifier + confirm → domain error (not
    // a JSON-RPC error), naming the missing snapshot.
    let missing = recovery_call(
        &executor,
        &storage,
        "snapshot_restore",
        json!({ "name": "no-such-snap", "confirm": true }),
    )
    .unwrap();
    assert!(
        missing["isError"].as_bool() == Some(true),
        "unknown snapshot must fail: {missing}"
    );
    assert!(
        missing["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .contains("no-such-snap"),
        "error must identify the snapshot: {}",
        missing["content"][0]["text"]
    );
}

#[test]
fn test_snapshot_restore_schedules_and_applies_on_reopen() {
    let (dir, storage) = setup_storage();
    {
        let db = vantadb::Embedded::from_engine(storage.clone());
        db.put(vantadb::MemoryInput::new("pending", "a", "before"))
            .expect("put");
        db.create_snapshot("scheduled").expect("snapshot");
        db.put(vantadb::MemoryInput::new("pending", "b", "after"))
            .expect("put");
        let executor = Executor::new(&storage);
        let response = recovery_call(
            &executor,
            &storage,
            "snapshot_restore",
            json!({
                "name": "scheduled",
                "confirm": true
            }),
        )
        .expect("schedule call");
        assert!(response["isError"].is_null(), "{response}");
        let body: Value =
            serde_json::from_str(response["content"][0]["text"].as_str().expect("text"))
                .expect("json");
        assert_eq!(body["scheduled"], true);
        assert_eq!(body["restored"], false);
        assert_eq!(body["snapshot"], "scheduled");
        let note = body["note"].as_str().expect("note");
        assert!(!note.contains("atomically"));
        assert!(note.contains("manual recovery"));
        assert!(db.get("pending", "b").expect("get").is_some());
    }
    drop(storage);
    let db = vantadb::Embedded::open(dir.path()).expect("reopen");
    assert!(db.get("pending", "a").expect("get").is_some());
    assert!(db.get("pending", "b").expect("get").is_none());
    assert!(!dir.path().join(".restore_pending").exists());
}

// ── MOD-10: versions / supersede / vacuum / remove_edge via MCP ────────────

#[test]
fn test_mcp_tools_list_includes_mod10_tools() {
    let res = handle_tools_list(&default_config()).unwrap();
    let tools = res["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    for tool in [
        "memory_versions",
        "memory_supersede",
        "vacuum",
        "remove_edge",
    ] {
        assert!(names.contains(&tool), "tools should include {tool}");
    }
}

#[test]
fn test_mcp_memory_versions_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // Put the same key twice → version bumps to 2; versions must list v1..vN
    // ascending with the live record as the last element.
    for (i, payload) in ["first version", "second version"].iter().enumerate() {
        let put = Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "ver_ns",
                "key": "doc",
                "payload": payload,
                "metadata": { "rev": i + 1 }
            }
        }));
        let val = handle_tools_call(&put, &executor, &storage, &default_config()).unwrap();
        assert!(
            val["isError"].is_null(),
            "put {i} failed: {}",
            val["content"][0]["text"]
        );
    }

    let params = Some(json!({
        "name": "memory_versions",
        "arguments": { "namespace": "ver_ns", "key": "doc" }
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "memory_versions failed: {}",
        res["content"][0]["text"]
    );
    let parsed: Value =
        serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).expect("JSON payload");
    let versions = parsed.as_array().expect("versions must be an array");

    assert_eq!(versions.len(), 2, "two puts → two versions: {versions:?}");
    assert_eq!(versions[0]["version"].as_u64(), Some(1), "{versions:?}");
    assert_eq!(versions[1]["version"].as_u64(), Some(2), "{versions:?}");
    assert_eq!(
        versions[1]["payload"].as_str(),
        Some("second version"),
        "last element matches the live record: {versions:?}"
    );

    // A missing key → empty array (not an error).
    let missing = Some(json!({
        "name": "memory_versions",
        "arguments": { "namespace": "ver_ns", "key": "nope" }
    }));
    let miss_res = handle_tools_call(&missing, &executor, &storage, &default_config()).unwrap();
    let miss_parsed: Value =
        serde_json::from_str(miss_res["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        miss_parsed.as_array().map(Vec::len),
        Some(0),
        "missing key → []"
    );
}

#[test]
fn test_mcp_memory_supersede_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    for (key, payload) in [("alpha", "old content"), ("beta", "new content")] {
        let put = Some(json!({
            "name": "memory_put",
            "arguments": { "namespace": "sup_ns", "key": key, "payload": payload }
        }));
        let val = handle_tools_call(&put, &executor, &storage, &default_config()).unwrap();
        assert!(
            val["isError"].is_null(),
            "put {key} failed: {}",
            val["content"][0]["text"]
        );
    }

    // 1. supersede alpha → beta.
    let params = Some(json!({
        "name": "memory_supersede",
        "arguments": { "namespace": "sup_ns", "old_key": "alpha", "new_key": "beta" }
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "memory_supersede failed: {}",
        res["content"][0]["text"]
    );
    let parsed: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(parsed["superseded"], true, "{parsed}");

    // 2. The old record now carries superseded_by on its latest version.
    // 2. The live record now carries superseded_by (version snapshots
    //    deliberately drop the supersession fields — verify via memory_get).
    let get = Some(json!({
        "name": "memory_get",
        "arguments": { "namespace": "sup_ns", "key": "alpha" }
    }));
    let get_res = handle_tools_call(&get, &executor, &storage, &default_config()).unwrap();
    let record: Value =
        serde_json::from_str(get_res["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(
        record["superseded_by"].as_str(),
        Some("beta"),
        "old record marked superseded: {record}"
    );
    assert_eq!(
        record["version"].as_u64(),
        Some(2),
        "supersede bumps the version: {record}"
    );

    // 3. Idempotency guard: superseding an already-superseded record is a
    //    domain error surfaced as error content (MEM-32), not a panic.
    let again = Some(json!({
        "name": "memory_supersede",
        "arguments": { "namespace": "sup_ns", "old_key": "alpha", "new_key": "beta" }
    }));
    let again_res = handle_tools_call(&again, &executor, &storage, &default_config()).unwrap();
    assert!(
        again_res["isError"] == json!(true),
        "double supersede must be a domain error: {}",
        again_res["content"][0]["text"]
    );
}

#[test]
fn test_mcp_vacuum_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let params = Some(json!({ "name": "vacuum", "arguments": {} }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "vacuum failed: {}",
        res["content"][0]["text"]
    );
    let report: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap())
        .expect("vacuum payload must be JSON");
    for field in [
        "scanned_nodes",
        "removed_nodes",
        "reclaimed_bytes",
        "duration_ms",
        "success",
    ] {
        assert!(
            report[field].is_number() || field == "success",
            "vacuum report must carry {field}: {report}"
        );
    }
    assert_eq!(report["success"], true, "{report}");
}

#[test]
fn test_mcp_remove_edge_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    build_chain(&storage, &executor, [201, 202, 203]);

    // Before: 201 has an outgoing "next" edge to 202.
    let before = Some(json!({
        "name": "get_node_neighbors",
        "arguments": { "node_id": "201" }
    }));
    let before_res = handle_tools_call(&before, &executor, &storage, &default_config()).unwrap();
    let before_val: Value =
        serde_json::from_str(before_res["content"][0]["text"].as_str().unwrap()).unwrap();
    let targets_before: Vec<&str> = before_val["neighbors"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["target_id"].as_str())
        .collect();
    assert!(
        targets_before.contains(&"202"),
        "edge 201->202 must exist before removal: {targets_before:?}"
    );

    // remove_edge with u128 ids as decimal strings.
    let params = Some(json!({
        "name": "remove_edge",
        "arguments": { "source_id": "201", "target_id": "202", "label": "next" }
    }));
    let res = handle_tools_call(&params, &executor, &storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "remove_edge failed: {}",
        res["content"][0]["text"]
    );
    let parsed: Value = serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(parsed["removed"], true, "{parsed}");

    // After: both directions of the edge are gone.
    let after = Some(json!({
        "name": "get_node_neighbors",
        "arguments": { "node_id": "201" }
    }));
    let after_res = handle_tools_call(&after, &executor, &storage, &default_config()).unwrap();
    let after_val: Value =
        serde_json::from_str(after_res["content"][0]["text"].as_str().unwrap()).unwrap();
    let targets_after: Vec<&str> = after_val["neighbors"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["target_id"].as_str())
        .collect();
    assert!(
        !targets_after.contains(&"202"),
        "edge 201->202 must be removed: {targets_after:?}"
    );

    let after_rev = Some(json!({
        "name": "get_node_neighbors",
        "arguments": { "node_id": "202" }
    }));
    let after_rev_res =
        handle_tools_call(&after_rev, &executor, &storage, &default_config()).unwrap();
    let after_rev_val: Value =
        serde_json::from_str(after_rev_res["content"][0]["text"].as_str().unwrap()).unwrap();
    let rev_targets: Vec<&str> = after_rev_val["neighbors"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["target_id"].as_str())
        .collect();
    assert!(
        !rev_targets.contains(&"201"),
        "reverse edge 202->201 must be removed too: {rev_targets:?}"
    );

    // 203's edge to nowhere is untouched — chain integrity for 202->203.
    let c = Some(json!({
        "name": "get_node_neighbors",
        "arguments": { "node_id": "202" }
    }));
    let c_res = handle_tools_call(&c, &executor, &storage, &default_config()).unwrap();
    let c_val: Value = serde_json::from_str(c_res["content"][0]["text"].as_str().unwrap()).unwrap();
    let c_targets: Vec<&str> = c_val["neighbors"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["target_id"].as_str())
        .collect();
    assert!(
        c_targets.contains(&"203"),
        "202->203 survives: {c_targets:?}"
    );

    // Invalid node id (not a u128 decimal string) → rejected at the boundary.
    let bad = Some(json!({
        "name": "remove_edge",
        "arguments": { "source_id": "not-an-id", "target_id": "202", "label": "next" }
    }));
    assert!(
        handle_tools_call(&bad, &executor, &storage, &default_config()).is_err(),
        "non-u128 source_id must be rejected"
    );
}

// ── MCP-24: advanced search (search_with_method / search_multi) ──────────

#[test]
fn test_mcp_tools_list_includes_advanced_search() {
    let res = handle_tools_list(&default_config()).unwrap();
    let tools = res["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    for tool in ["search_with_method", "search_multi"] {
        assert!(names.contains(&tool), "tools should include {tool}");
    }
}

/// MCP-24: search_with_method overrides the dense-index backend and returns
/// the same nearest hit as the default routing (HNSW) and an exact scan
/// (Flat); an unknown method is rejected at the boundary.
#[test]
fn test_mcp_search_with_method_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    for (key, vec) in [("x", vec![1.0, 0.0, 0.0]), ("y", vec![0.0, 1.0, 0.0])] {
        let put = Some(json!({
            "name": "memory_put",
            "arguments": { "namespace": "swm_ns", "key": key, "payload": format!("{key} payload"), "vector": vec }
        }));
        handle_tools_call(&put, &executor, &storage, &default_config()).unwrap();
    }

    // method=hnsw (default routing) returns the nearest hit first.
    let res = handle_tools_call(
        &Some(json!({
            "name": "search_with_method",
            "arguments": { "namespace": "swm_ns", "query_vector": [0.99, 0.01, 0.0], "top_k": 1, "method": "hnsw" }
        })),
        &executor,
        &storage,
        &default_config(),
    )
    .unwrap();
    assert!(res["isError"].is_null(), "hnsw search failed: {res}");
    let hits = hits_from_mcp_search(res);
    assert_eq!(hits.len(), 1, "hnsw should return 1 hit");
    assert_eq!(hits[0].0, "x", "nearest to [0.99,0,0] under hnsw is x");

    // method=flat (exact scan) finds the same nearest hit.
    let res = handle_tools_call(
        &Some(json!({
            "name": "search_with_method",
            "arguments": { "namespace": "swm_ns", "query_vector": [0.99, 0.01, 0.0], "top_k": 1, "method": "flat" }
        })),
        &executor,
        &storage,
        &default_config(),
    )
    .unwrap();
    assert!(res["isError"].is_null(), "flat search failed: {res}");
    let hits = hits_from_mcp_search(res);
    assert_eq!(hits[0].0, "x", "exact flat scan nearest is also x");

    // Unknown method → rejected at the boundary (invalid params), not a
    // silent fallback to automatic routing.
    let res = handle_tools_call(
        &Some(json!({
            "name": "search_with_method",
            "arguments": { "namespace": "swm_ns", "query_vector": [0.99, 0.01, 0.0], "top_k": 1, "method": "bogus" }
        })),
        &executor,
        &storage,
        &default_config(),
    )
    .unwrap_err();
    let msg = res["message"].as_str().unwrap_or_default();
    assert!(
        msg.contains("bogus"),
        "unknown method must be rejected, got: {res}"
    );
}

/// MCP-24: search_multi runs one request across several namespaces and merges
/// the hits; top_k caps the merged list globally; empty namespaces are
/// invalid params.
#[test]
fn test_mcp_search_multi_round_trip() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    for (ns, key, vec) in [
        ("multi_a", "a1", vec![1.0, 0.0, 0.0]),
        ("multi_a", "a2", vec![0.9, 0.1, 0.0]),
        ("multi_b", "b1", vec![0.0, 1.0, 0.0]),
    ] {
        let put = Some(json!({
            "name": "memory_put",
            "arguments": { "namespace": ns, "key": key, "payload": format!("{key} payload"), "vector": vec }
        }));
        handle_tools_call(&put, &executor, &storage, &default_config()).unwrap();
    }

    // Merge across both namespaces; nearest (a1) ranks first.
    let res = handle_tools_call(
        &Some(json!({
            "name": "search_multi",
            "arguments": { "namespaces": ["multi_a", "multi_b"], "query_vector": [1.0, 0.0, 0.0], "top_k": 10 }
        })),
        &executor,
        &storage,
        &default_config(),
    )
    .unwrap();
    assert!(res["isError"].is_null(), "search_multi failed: {res}");
    let hits = hits_from_mcp_search(res);
    let keys: Vec<&str> = hits.iter().map(|(k, _)| k.as_str()).collect();
    assert!(
        keys.contains(&"a1") && keys.contains(&"a2") && keys.contains(&"b1"),
        "search_multi must merge hits across namespaces, got: {keys:?}"
    );
    assert_eq!(hits[0].0, "a1", "most similar hit must rank first");

    // top_k caps the merged result globally.
    let res = handle_tools_call(
        &Some(json!({
            "name": "search_multi",
            "arguments": { "namespaces": ["multi_a", "multi_b"], "query_vector": [1.0, 0.0, 0.0], "top_k": 2 }
        })),
        &executor,
        &storage,
        &default_config(),
    )
    .unwrap();
    let hits = hits_from_mcp_search(res);
    assert_eq!(hits.len(), 2, "top_k=2 must cap merged results");
    assert_eq!(
        hits[0].0, "a1",
        "most similar hit must rank first under cap"
    );

    // Empty namespaces → invalid params error.
    let res = handle_tools_call(
        &Some(json!({ "name": "search_multi", "arguments": { "namespaces": [] } })),
        &executor,
        &storage,
        &default_config(),
    )
    .unwrap_err();
    assert_eq!(
        res["code"], -32602,
        "empty namespaces must be invalid params"
    );
}

#[test]
fn test_mcp_structured_output_and_output_schema() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    // memory_put should return both content and structuredContent (2025-06-18)
    let put = Some(json!({
        "name": "memory_put",
        "arguments": { "namespace": "struct_ns", "key": "k1", "payload": "hello structured" }
    }));
    let res = handle_tools_call(&put, &executor, &storage, &default_config()).unwrap();
    assert!(
        res.get("structuredContent").is_some(),
        "memory_put must expose structuredContent"
    );
    assert_eq!(res["structuredContent"]["key"], "k1");
    assert_eq!(res["structuredContent"]["payload"], "hello structured");
    // text content must still be valid JSON
    let text = res["content"][0]["text"].as_str().unwrap();
    let parsed: Value = serde_json::from_str(text).unwrap();
    assert_eq!(parsed["key"], "k1");

    // memory_search hits should also carry structuredContent (API-04 canonical
    // name; the legacy `search_memory` alias shares the same dispatch).
    let search = Some(json!({
        "name": "memory_search",
        "arguments": { "namespace": "struct_ns", "query_vector": [1.0, 0.0, 0.0], "top_k": 1 }
    }));
    let search_res = handle_tools_call(&search, &executor, &storage, &default_config()).unwrap();
    assert!(
        search_res.get("structuredContent").is_some(),
        "memory_search must expose structuredContent"
    );
    assert!(search_res["structuredContent"].is_object());
    assert!(search_res["structuredContent"]["hits"].is_array());

    // memory_recall must also carry structuredContent (FIND: strict clients
    // reject outputSchema tools without it — "did not return structured content")
    let recall = Some(json!({
        "name": "memory_recall",
        "arguments": { "query": "hello structured", "scope": "agent", "top_k": 5 }
    }));
    let recall_res = handle_tools_call(&recall, &executor, &storage, &default_config()).unwrap();
    assert!(
        recall_res.get("structuredContent").is_some(),
        "memory_recall must expose structuredContent"
    );
    assert!(recall_res["structuredContent"].is_object());
    assert!(recall_res["structuredContent"]["recalled"].is_array());
    assert!(recall_res["structuredContent"]
        .get("effective_mode")
        .is_some());

    // tools/list must advertise outputSchema for key tools
    let list = handle_tools_list(&default_config()).unwrap();
    let tools = list["tools"].as_array().unwrap();
    for name in [
        "memory_put",
        "memory_get",
        "memory_search",
        "search_semantic",
        "memory_recall",
    ] {
        let tool = tools.iter().find(|t| t["name"] == name).expect(name);
        assert!(
            tool.get("outputSchema").is_some(),
            "{name} should have outputSchema"
        );
    }
}

/// MCP-38: Tool annotations coverage — every listed tool must expose the 4
/// hints per spec 2025-06-18 (blog.modelcontextprotocol.io 2026-03-16).
/// Verifies: 89 listed tools (96 in handle_tools_list() − 7 WIRE-02 absorbed code_*
/// projections), each has title + 4 bools, destructiveHint true only on
/// mutating tools that overwrite or delete, openWorldHint only on fs paths.
/// MEM-59 added `memory_recall` and `memory_search` (both read-only/idempotent);
/// API-04 canonicalized the legacy `search_memory`/`collection_list` aliases out
/// of the listing — see the contract comment at the top of handlers/tools.rs.
/// VER-07 flipped `dream_promote` (preview stub → real promotion with
/// destructive DELETE potential; still idempotent).
/// MEMG-09 added `code_index` (writer; rebuilds its own derived index records —
/// destructiveHint stays false per the `rebuild_index` precedent, openWorldHint
/// true because it reads a host filesystem path).
#[test]
fn test_mcp_tool_annotations_coverage() {
    let res = handle_tools_list(&default_config()).unwrap();
    let tools = res["tools"].as_array().expect("tools array");
    assert_eq!(
        tools.len(),
        90,
        "expected 90 listed tools (97 in handle_tools_list() − 7 WIRE-02 absorbed), got {}",
        tools.len()
    );

    let destructive_set: std::collections::HashSet<&str> = [
        "memory_delete",
        "memory_delete_by_filter",
        "memory_supersede",
        "memory_quarantine",
        "remove_edge",
        "delete_axiom",
        "collection_delete",
        "purge_expired",
        "vacuum",
        "snapshot_restore",
        "thread_delete",
        "thread_purge_expired",
        "dream_discard",
        "dream_promote",
    ]
    .into_iter()
    .collect();
    let open_world_set: std::collections::HashSet<&str> = [
        "wiki_ingest",
        "bulk_import_file",
        "verify_export_integrity",
        "code_index",
        "code_watch",
    ]
    .into_iter()
    .collect();

    for tool in tools {
        let name = tool["name"].as_str().expect("tool name");
        let ann = &tool["annotations"];
        assert!(ann.is_object(), "{name} missing annotations object");
        assert!(
            ann["title"]
                .as_str()
                .map(|s| !s.is_empty())
                .unwrap_or(false),
            "{name} missing title"
        );
        for hint in [
            "readOnlyHint",
            "destructiveHint",
            "idempotentHint",
            "openWorldHint",
        ] {
            assert!(
                ann[hint].is_boolean(),
                "{name} annotations.{hint} must be bool, got: {}",
                ann[hint]
            );
        }
        let ro = ann["readOnlyHint"].as_bool().unwrap();
        let dest = ann["destructiveHint"].as_bool().unwrap();
        let open = ann["openWorldHint"].as_bool().unwrap();

        // destructiveHint true ↔ known destructive set
        if destructive_set.contains(name) {
            assert!(dest, "{name} should have destructiveHint true");
            assert!(!ro, "{name} destructive must not be readOnly");
        } else {
            assert!(!dest, "{name} should have destructiveHint false");
        }
        // openWorldHint true ↔ only fs path tools
        if open_world_set.contains(name) {
            assert!(open, "{name} should have openWorldHint true");
        } else {
            assert!(!open, "{name} should have openWorldHint false");
        }
        // readOnly ⇒ not destructive (spec convention)
        if ro {
            assert!(!dest, "{name} readOnly must not be destructive");
        }

        // grep destructive coverage sanity: name contains delete/purge/drop/reset ⇒ destructive true
        let lower = name.to_ascii_lowercase();
        if lower.contains("delete")
            || lower.contains("purge")
            || lower.contains("drop")
            || lower.contains("reset")
        {
            // snapshot_restore contains "restore" not reset — still destructive via set above; check explicit
            if lower.contains("delete") || lower.contains("purge") {
                assert!(dest, "{name} delete/purge must be destructiveHint true");
            }
        }
    }

    // readOnlyHint hits across src must be ≥70 (contract)
    // Cross-check: count readOnlyHint true tools per our matrix (45) and false (31)
    let ro_true = tools
        .iter()
        .filter(|t| t["annotations"]["readOnlyHint"].as_bool() == Some(true))
        .count();
    assert!(
        ro_true >= 40,
        "expected ≥40 readOnlyHint true tools, got {ro_true}"
    );
}

/// FIND-1143: `test_mcp_tool_annotations_coverage` uses `McpProfile::Full`, so
/// it never sees the 6 `Brain`-exclusive tools (including `vanta_dispatch`).
/// Cover the full `Brain` listing (16 tools) and pin `vanta_dispatch` to
/// `destructiveHint: true` because it can dispatch destructive tools.
#[test]
fn test_mcp_tool_annotations_coverage_brain_vanta_dispatch() {
    let config = vantadb_mcp::McpConfig {
        profile: vantadb_mcp::McpProfile::Brain,
        ..vantadb_mcp::McpConfig::default()
    };
    let res = handle_tools_list(&config).unwrap();
    let tools = res["tools"].as_array().expect("brain tools array");
    assert_eq!(
        tools.len(),
        16,
        "expected 16 listed tools in brain profile, got {}",
        tools.len()
    );

    let brain_destructive_set: std::collections::HashSet<&str> = [
        "memory_forget",
        "memory_supersede",
        "vanta_dream",
        "vanta_graph",
        "vanta_dispatch",
    ]
    .into_iter()
    .collect();

    let mut saw_dispatch = false;
    for tool in tools {
        let name = tool["name"].as_str().expect("tool name");
        let ann = &tool["annotations"];
        assert!(ann.is_object(), "{name} missing annotations object");
        assert!(
            ann["title"]
                .as_str()
                .map(|s| !s.is_empty())
                .unwrap_or(false),
            "{name} missing title"
        );
        for hint in [
            "readOnlyHint",
            "destructiveHint",
            "idempotentHint",
            "openWorldHint",
        ] {
            assert!(
                ann[hint].is_boolean(),
                "{name} annotations.{hint} must be bool, got: {}",
                ann[hint]
            );
        }

        let ro = ann["readOnlyHint"].as_bool().unwrap();
        let dest = ann["destructiveHint"].as_bool().unwrap();
        let idem = ann["idempotentHint"].as_bool().unwrap();
        let open = ann["openWorldHint"].as_bool().unwrap();

        if brain_destructive_set.contains(name) {
            assert!(dest, "{name} should have destructiveHint true");
            assert!(!ro, "{name} destructive must not be readOnly");
        } else {
            assert!(!dest, "{name} should have destructiveHint false");
        }
        assert_eq!(
            open,
            name == "vanta_dispatch",
            "{name} openWorldHint mismatch in brain profile"
        );

        if name == "vanta_dispatch" {
            saw_dispatch = true;
            assert!(!ro, "vanta_dispatch must not be readOnlyHint true");
            assert!(dest, "vanta_dispatch must have destructiveHint true");
            assert!(!idem, "vanta_dispatch must not be idempotentHint true");
            assert!(open, "vanta_dispatch must have openWorldHint true");
        }
    }
    assert!(
        saw_dispatch,
        "vanta_dispatch must be listed in brain profile"
    );
}

/// FIND-908: the tool count `initialize` states must be the one `tools/list`
/// returns. A client plans from `initialize` and then counts `tools/list`; when
/// the two disagree it has no way to resolve which is true (88 vs 84 was the
/// measured divergence). Both sides read the same registry, so the number is
/// derived — never a literal — and this test is what keeps them tied.
#[test]
fn test_initialize_tool_count_matches_tools_list() {
    use vantadb_mcp::{handle_tools_list, McpConfig, McpProfile};

    for profile in [
        McpProfile::Full,
        McpProfile::Brain,
        McpProfile::Agent,
        McpProfile::Dev,
        McpProfile::Memory,
    ] {
        let config = McpConfig {
            profile,
            ..McpConfig::default()
        };
        let init = handle_initialize(None, &config).unwrap();
        let instructions = init["instructions"]
            .as_str()
            .expect("initialize must carry instructions")
            .to_string();
        let listed = handle_tools_list(&config).unwrap()["tools"]
            .as_array()
            .unwrap()
            .len();

        let claimed: usize = instructions
            .split_whitespace()
            .zip(instructions.split_whitespace().skip(1))
            .find(|(_, next)| next.starts_with("tool"))
            .and_then(|(n, _)| n.parse().ok())
            .unwrap_or_else(|| {
                panic!("initialize instructions must state a tool count: {instructions}")
            });
        assert_eq!(
            claimed,
            listed,
            "profile {}: initialize claims {claimed} tools while tools/list returns {listed}",
            profile.as_str()
        );
    }
}

/// FIND-908: the catalog resource must not lie about its own size either —
/// `total_tools` has to be the number of names the catalog lists.
#[test]
fn test_tool_catalog_total_matches_its_families() {
    let (_dir, storage) = setup_storage();
    let res = handle_resources_read(
        &Some(json!({"uri": "vanta://tools/catalog"})),
        &storage,
        &default_config(),
    )
    .unwrap();
    let text = res["contents"][0]["text"].as_str().unwrap();
    let catalog: Value = serde_json::from_str(text).unwrap();
    let counted: usize = catalog["families"]
        .as_object()
        .unwrap()
        .values()
        .map(|f| f.as_array().unwrap().len())
        .sum();
    assert_eq!(
        catalog["total_tools"], counted,
        "catalog declares total_tools={} but lists {counted} names",
        catalog["total_tools"]
    );
}

/// MCP-37: Profile filtering — verify tool counts per VANTADB_MCP_PROFILE.
#[test]
fn test_mcp_tool_profiles() {
    use vantadb_mcp::{handle_tools_list, McpConfig, McpProfile};

    // Full profile — 90 listed tools (54 base + 43 extend − 7 WIRE-02 absorbed
    // code_* projections; 97 in handle_tools_list()).
    let full_config = McpConfig {
        profile: McpProfile::Full,
        ..McpConfig::default()
    };
    let full_res = handle_tools_list(&full_config).unwrap();
    let full_tools = full_res["tools"].as_array().unwrap();
    assert_eq!(
        full_tools.len(),
        90,
        "Full profile should list 90 tools (97 in handle_tools_list() − 7 WIRE-02 absorbed), got {}",
        full_tools.len()
    );

    // Brain profile — 16 tools (compact cognitive surface: L0-L3 + query_iql + meta-tools + bugfix).
    let brain_config = McpConfig {
        profile: McpProfile::Brain,
        ..McpConfig::default()
    };
    let brain_res = handle_tools_list(&brain_config).unwrap();
    let brain_tools = brain_res["tools"].as_array().unwrap();
    assert_eq!(
        brain_tools.len(),
        16,
        "Brain profile should list 16 tools, got {}",
        brain_tools.len()
    );
    assert!(
        brain_tools.iter().any(|t| t["name"] == "query_iql"),
        "Brain profile must include query_iql"
    );

    // WIRE-02: `agent` (the WIRE-02-era default, now `brain`) — 42 tools
    // (25 memory + 6 threads + 5 scenes + 1 context + 5 wiki-read) ≤ 45 budget.
    let agent_config = McpConfig {
        profile: McpProfile::Agent,
        ..McpConfig::default()
    };
    let agent_res = handle_tools_list(&agent_config).unwrap();
    let agent_tools = agent_res["tools"].as_array().unwrap();
    assert_eq!(
        agent_tools.len(),
        42,
        "Agent profile should have 42 tools (25 memory + 6 thread + 5 scene + 1 context + 5 wiki-read), got {}",
        agent_tools.len()
    );

    // Dev profile — exact count after API-04 canonicalization: memory set (25)
    // + dev-only tools (16) = 41. The original 35 cap was a Cursor budget
    // heuristic, not a contract.
    let dev_config = McpConfig {
        profile: McpProfile::Dev,
        ..McpConfig::default()
    };
    let dev_res = handle_tools_list(&dev_config).unwrap();
    let dev_tools = dev_res["tools"].as_array().unwrap();
    assert_eq!(
        dev_tools.len(),
        41,
        "Dev profile should have 41 tools (25 memory + 16 dev-only), got {}",
        dev_tools.len()
    );

    // Memory profile — exact count: 25 tools (core memory CRUD + search +
    // similar_to_key + list + recall + reinforce + quarantine + embed_texts +
    // verify_certificate + wal_verify; API-04 removed 2 duplicate listings).
    let memory_config = McpConfig {
        profile: McpProfile::Memory,
        ..McpConfig::default()
    };
    let memory_res = handle_tools_list(&memory_config).unwrap();
    let memory_tools = memory_res["tools"].as_array().unwrap();
    assert_eq!(
        memory_tools.len(),
        25,
        "Memory profile should have 25 tools, got {}",
        memory_tools.len()
    );

    // Verify specific tool presence/absence per profile
    let full_names: std::collections::HashSet<&str> = full_tools
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    let agent_names: std::collections::HashSet<&str> = agent_tools
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    let dev_names: std::collections::HashSet<&str> = dev_tools
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    let memory_names: std::collections::HashSet<&str> = memory_tools
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    let brain_names: std::collections::HashSet<&str> = brain_tools
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();

    // Bugfix tools should be listed in Full and Brain, but not restricted profiles
    for tool in ["bugfix_record", "bugfix_query"] {
        assert!(full_names.contains(tool), "Full profile missing {tool}");
        assert!(brain_names.contains(tool), "Brain profile missing {tool}");
        assert!(
            !agent_names.contains(tool),
            "Agent profile must not list {tool}"
        );
        assert!(
            !dev_names.contains(tool),
            "Dev profile must not list {tool}"
        );
        assert!(
            !memory_names.contains(tool),
            "Memory profile must not list {tool}"
        );
    }

    // Memory tools should be in all profiles
    for tool in [
        "memory_put",
        "memory_get",
        "memory_list",
        "memory_search",
        "search_semantic",
        "memory_verify_certificate",
    ] {
        assert!(full_names.contains(tool), "Full profile missing {tool}");
        assert!(dev_names.contains(tool), "Dev profile missing {tool}");
        assert!(memory_names.contains(tool), "Memory profile missing {tool}");
        assert!(agent_names.contains(tool), "Agent profile missing {tool}");
    }
    // API-04 aliases + WIRE-02 absorbed code_* projections are never listed,
    // in any profile (dispatch-only redirects through their canonical tool).
    for legacy in [
        LEGACY_SEARCH_ALIAS,
        LEGACY_COLLECTION_ALIAS,
        "code_callers",
        "code_callees",
        "code_impact",
        "code_node",
        "code_status",
        "code_files",
        "code_cycles",
    ] {
        assert!(
            !full_names.contains(legacy)
                && !dev_names.contains(legacy)
                && !memory_names.contains(legacy)
                && !agent_names.contains(legacy),
            "{legacy} must stay unlisted (dispatch-only redirect)"
        );
    }

    // Dev-only tools (subset of what's actually in Dev profile)
    for tool in [
        "graph_traverse",
        "graph_topological_sort",
        "snapshot_create",
        "export",
        "get_node_neighbors",
        "remove_edge",
    ] {
        assert!(full_names.contains(tool), "Full profile missing {tool}");
        assert!(dev_names.contains(tool), "Dev profile missing {tool}");
        assert!(
            !memory_names.contains(tool),
            "Memory profile should not have {tool}"
        );
    }

    // Full profile extras (extended modules; not in dev/memory)
    for tool in [
        "code_search",
        "wiki_search",
        "skill_list",
        "thread_create",
        "scene_read",
        "context_assemble",
    ] {
        assert!(full_names.contains(tool), "Full profile missing {tool}");
        assert!(
            !dev_names.contains(tool),
            "Dev profile should not have {tool}"
        );
        assert!(
            !memory_names.contains(tool),
            "Memory profile should not have {tool}"
        );
    }

    // WIRE-02 agent profile: memory + threads + scenes + context + wiki-read
    // listed; extended families (code/skills/dreams/wiki-write/graph) absent.
    for tool in [
        "memory_put",
        "memory_recall",
        "query_iql",
        "thread_create",
        "thread_get",
        "scene_read",
        "context_assemble",
        "wiki_read",
        "wiki_ingest_status",
    ] {
        assert!(agent_names.contains(tool), "Agent profile missing {tool}");
    }
    for tool in [
        "code_search",
        "skill_list",
        "dream_list",
        "wiki_ingest",
        "graph_traverse",
        "snapshot_create",
        "get_node_neighbors",
    ] {
        assert!(
            !agent_names.contains(tool),
            "Agent profile should not have {tool}"
        );
    }
}

/// WIRE-02: `tools/call` profile enforcement — a known tool outside the active
/// profile fails with the documented method-not-found error instead of
/// silently dispatching; absorbed dispatch-only names keep working while their
/// canonical tool is listed.
#[test]
fn test_mcp_profile_enforcement_dispatch() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);

    let memory_config = McpConfig {
        profile: McpProfile::Memory,
        ..McpConfig::default()
    };
    let agent_config = McpConfig {
        profile: McpProfile::Agent,
        ..McpConfig::default()
    };
    let full_config = McpConfig {
        profile: McpProfile::Full,
        ..McpConfig::default()
    };

    let call = |name: &str, args: Value, cfg: &McpConfig| {
        let params = Some(json!({ "name": name, "arguments": args }));
        handle_tools_call(&params, &executor, &storage, cfg)
    };

    // Known tool outside the profile → exact documented error (method_not_found).
    let err = call(
        "code_search",
        json!({ "namespace": "wire02", "query": "x" }),
        &memory_config,
    )
    .expect_err("out-of-profile call must fail");
    assert_eq!(err["code"], -32601, "must be method_not_found: {err}");
    assert_eq!(
        err["message"], "Tool not found: code_search (not in profile memory)",
        "documented wire error (MCP.md §Tool Surface Profiles)"
    );

    // `code_cycles` is absorbed under `code_search`: out of profile in
    // `memory` too (the absorbed name follows its canonical tool's profile).
    let err = call(
        "code_cycles",
        json!({ "namespace": "wire02" }),
        &memory_config,
    )
    .expect_err("out-of-profile absorbed call must fail");
    assert_eq!(err["code"], -32601, "must be method_not_found: {err}");
    assert_eq!(
        err["message"], "Tool not found: code_cycles (not in profile memory)",
        "absorbed tools are gated by their canonical profile"
    );

    // Same tool under `agent`: out of profile with the agent name.
    let err = call(
        "code_search",
        json!({ "namespace": "wire02", "query": "x" }),
        &agent_config,
    )
    .expect_err("code_search is not part of the agent surface");
    assert_eq!(
        err["message"],
        "Tool not found: code_search (not in profile agent)"
    );

    // Unknown names keep the plain fall-through (no profile suffix).
    let err = call("nope_not_a_tool", json!({}), &memory_config).expect_err("unknown tool");
    assert_eq!(err["code"], -32601);
    assert_eq!(err["message"], "Tool not found: nope_not_a_tool");

    // API-04 alias (dispatch-only): allowed because its canonical tool is listed.
    let alias = call(
        LEGACY_SEARCH_ALIAS,
        json!({ "namespace": "wire02", "query_vector": [1.0, 0.0, 0.0], "top_k": 1 }),
        &memory_config,
    );
    assert!(
        alias.is_ok(),
        "search_memory alias must stay dispatchable under a restricted profile: {alias:?}"
    );

    // WIRE-02 absorbed projection: dispatchable under `full` (canonical
    // `code_explore` listed) …
    let projection = call("code_callers", json!({ "node_id": "1" }), &full_config);
    assert!(
        projection.as_ref().err().is_none_or(|e| !e["message"]
            .as_str()
            .unwrap_or_default()
            .contains("not in profile")),
        "absorbed code_callers must reach the handler under full: {projection:?}"
    );
    // … and rejected under `agent` (canonical not listed there).
    let err = call("code_callers", json!({ "node_id": "1" }), &agent_config)
        .expect_err("code_callers canonical is not listed in agent");
    assert_eq!(
        err["message"],
        "Tool not found: code_callers (not in profile agent)"
    );
}

/// WIRE-02: `agent` surface — the WIRE-02-era default (now `brain`) whose
/// `tools/list` fits the ≤45 budget the strategic report set for the default
/// surface (previously `full` ≈ 23K tokens of schema overhead per client
/// session).
#[test]
fn test_mcp_agent_default_surface() {
    let config = McpConfig {
        profile: McpProfile::Agent,
        ..McpConfig::default()
    };
    assert_eq!(config.profile, McpProfile::Agent, "profile must be agent");

    let res = handle_tools_list(&config).unwrap();
    let tools = res["tools"].as_array().expect("tools array");
    assert!(
        tools.len() <= 45,
        "agent smoke: tools/list must stay ≤45, got {}",
        tools.len()
    );
    assert_eq!(tools.len(), 42, "agent surface drift: {}", tools.len());

    let names: std::collections::HashSet<&str> =
        tools.iter().filter_map(|t| t["name"].as_str()).collect();
    for tool in [
        "memory_put",
        "memory_search",
        "memory_recall",
        "memory_reinforce",
        "thread_create",
        "scene_read",
        "context_assemble",
        "wiki_read",
    ] {
        assert!(names.contains(tool), "agent surface missing {tool}");
    }
    for tool in ["code_search", "skill_list", "dream_list", "wiki_ingest"] {
        assert!(!names.contains(tool), "agent surface must not list {tool}");
    }
}

// ── MEM-59: memory_recall / memory_search dispatch tests ────────────────────
//
// Pattern: open an in-process StorageEngine, call handle_tools_call with the
// raw JSON-RPC params, and parse the first content block as JSON.

/// Extract the first text content block of a tool result as a parsed JSON value.
fn text_of_mcp_result(res: Result<Value, Value>) -> Value {
    let val = res.expect("tool call should succeed");
    let text = val["content"][0]["text"]
        .as_str()
        .expect("text content block");
    serde_json::from_str(text).expect("parse JSON")
}

/// MEM-59 + API-04: `memory_recall` rejects an empty query at the trust
/// boundary with JSON-RPC invalid-params (-32602 + typed `data.code`) and
/// does NOT touch storage.
#[test]
fn test_memory_recall_rejects_empty_query() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let params = Some(json!({
        "name": "memory_recall",
        "arguments": { "query": "   " }
    }));
    let err = handle_tools_call(&params, &executor, &storage, &cfg)
        .expect_err("empty recall query must be invalid params");
    assert_eq!(err["code"], -32602, "got: {err}");
    assert!(
        err["message"].as_str().unwrap().contains("non-empty"),
        "expected empty-query rejection, got: {err}"
    );
    assert_eq!(
        err["data"]["code"], "VANTADB_VALIDATION_ERROR",
        "typed data.code required: {err}"
    );
}

/// MEM-59: `memory_recall` over an empty database returns the documented
/// "no relevant memories" envelope with `effective_mode: keyword` (D38
/// degradation: no embed hook → keyword). Pre-mortem: this is the test that
/// protects against the L1 search silently crashing on a fresh DB.
#[test]
fn test_memory_recall_empty_db_returns_keyword_degraded_envelope() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let params = Some(json!({
        "name": "memory_recall",
        "arguments": { "query": "anything" }
    }));
    let envelope = text_of_mcp_result(handle_tools_call(&params, &executor, &storage, &cfg));
    // Empty DB → no memories, no persona, no scenes → Ok(None) branch.
    assert!(
        envelope["recalled"].is_array(),
        "recalled should be an array, got: {envelope}"
    );
    assert_eq!(envelope["recalled"].as_array().unwrap().len(), 0);
    assert_eq!(envelope["effective_mode"], "keyword");
    assert!(
        envelope["message"]
            .as_str()
            .unwrap_or("")
            .contains("No relevant memories"),
        "expected no-memories message, got: {envelope}"
    );
}

/// MEM-59 + API-04: `memory_recall` rejects unknown scope values with
/// JSON-RPC invalid-params naming the field, instead of falling back silently.
#[test]
fn test_memory_recall_rejects_unknown_scope() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let params = Some(json!({
        "name": "memory_recall",
        "arguments": { "query": "x", "scope": "global" }
    }));
    let err = handle_tools_call(&params, &executor, &storage, &cfg)
        .expect_err("unknown scope must be invalid params");
    assert_eq!(err["code"], -32602, "got: {err}");
    assert!(
        err["message"].as_str().unwrap().contains("unknown scope"),
        "expected unknown-scope rejection, got: {err}"
    );
}

/// MEMG-02: `memory_reinforce` closes the outcome loop over MCP — an explicit
/// host signal (`used`/`corrected`/`unused`) feeds back into the record's
/// confidence via the SDK op (policy + validation live in one place). Covers
/// the happy path, the unknown-outcome rejection and the missing-record typed
/// error.
#[test]
fn test_memory_reinforce_updates_confidence_and_rejects_bad_outcome() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    // Seed with a declared confidence below D_a (1.0) so the bump is
    // observable (the MCP put surface does not declare `confidence` yet —
    // residual gap registered as FIND; the SDK path is the single source of
    // truth for seeding here).
    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded
        .put(vantadb::MemoryInput {
            confidence: Some(0.5),
            ..vantadb::MemoryInput::new("memg02", "k1", "fact")
        })
        .expect("seed record");

    // used → +0.05 + validation stamp, structuredContent present.
    let call = Some(json!({
        "name": "memory_reinforce",
        "arguments": { "namespace": "memg02", "key": "k1", "outcome": "used" }
    }));
    let res = handle_tools_call(&call, &executor, &storage, &cfg).unwrap();
    let sc = res
        .get("structuredContent")
        .expect("memory_reinforce must expose structuredContent");
    assert!(
        (sc["confidence"].as_f64().unwrap() - 0.55).abs() < 1e-6,
        "used must bump +0.05, got: {sc}"
    );
    assert!(sc["last_validated_at_ms"].is_u64(), "used must stamp: {sc}");
    assert_eq!(sc["outcome"], "used");

    // corrected → −0.10.
    let call = Some(json!({
        "name": "memory_reinforce",
        "arguments": { "namespace": "memg02", "key": "k1", "outcome": "corrected" }
    }));
    let res = handle_tools_call(&call, &executor, &storage, &cfg).unwrap();
    let sc = res["structuredContent"].clone();
    assert!(
        (sc["confidence"].as_f64().unwrap() - 0.45).abs() < 1e-6,
        "corrected must decay -0.10, got: {sc}"
    );

    // Unknown outcome → JSON-RPC invalid params naming the field (never a
    // silent no-op).
    let call = Some(json!({
        "name": "memory_reinforce",
        "arguments": { "namespace": "memg02", "key": "k1", "outcome": "maybe" }
    }));
    let err = handle_tools_call(&call, &executor, &storage, &cfg)
        .expect_err("unknown outcome must be invalid params");
    assert_eq!(err["code"], -32602, "got: {err}");
    assert!(
        err["message"].as_str().unwrap().contains("outcome"),
        "got: {err}"
    );

    // Missing record → typed error envelope (isError true), not a panic.
    let call = Some(json!({
        "name": "memory_reinforce",
        "arguments": { "namespace": "memg02", "key": "ghost", "outcome": "used" }
    }));
    let res = handle_tools_call(&call, &executor, &storage, &cfg).unwrap();
    assert_eq!(
        res["isError"], true,
        "missing record must be a typed error: {res}"
    );
}

/// MEM-59: `memory_search` is a thin alias over `search_memory`. With an empty
/// DB the dispatch must not 500, and the response shape must match
/// `search_memory`'s empty-hits behavior (empty array). Pre-mortem: this is
/// the back-compat test that protects against future drift between the two
/// dispatch arms.
#[test]
fn test_memory_search_alias_dispatches_to_search_memory() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let mem_params = Some(json!({
        "name": "memory_search",
        "arguments": { "namespace": "ns", "text_query": "anything", "top_k": 5 }
    }));
    let mem_raw = handle_tools_call(&mem_params, &executor, &storage, &cfg)
        .expect("memory_search should return an Ok envelope");
    let mem_shape: Value = json!({
        "is_error": mem_raw.get("isError").cloned().unwrap_or(Value::Null),
        "has_content_array": mem_raw["content"].is_array(),
        "first_text_kind": mem_raw["content"][0]["text"]
            .as_str()
            .map(|t| if t.starts_with('{') || t.starts_with('[') { "json" } else { "plain" })
            .unwrap_or("missing"),
    });

    // Same call shape routed through the legacy name must produce the same
    // shape (the shared dispatch is the only place that runs).
    let legacy_params = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": { "namespace": "ns", "text_query": "anything", "top_k": 5 }
    }));
    let legacy_raw = handle_tools_call(&legacy_params, &executor, &storage, &cfg)
        .expect("search_memory should return an Ok envelope");
    let legacy_shape: Value = json!({
        "is_error": legacy_raw.get("isError").cloned().unwrap_or(Value::Null),
        "has_content_array": legacy_raw["content"].is_array(),
        "first_text_kind": legacy_raw["content"][0]["text"]
            .as_str()
            .map(|t| if t.starts_with('{') || t.starts_with('[') { "json" } else { "plain" })
            .unwrap_or("missing"),
    });

    // Both shapes must match — guarantees the alias and the legacy name
    // route through the same dispatch (Pre-mortem: drift would surface here).
    assert_eq!(
        mem_shape, legacy_shape,
        "memory_search and search_memory must produce identical envelope shapes"
    );
    // Sanity: the first content block carries an MCP text entry.
    assert!(
        mem_shape["has_content_array"] == json!(true),
        "memory_search must include a content[] array, got: {mem_raw}"
    );
}

/// MEM-59: Memory profile exposes `memory_recall` and `memory_search` (the
/// Memory profile is the ≤20-tool read-mostly set we recommend to MCP
/// clients; adding them there is the whole point of the gap #4 fix).
#[test]
fn test_memory_recall_and_search_in_memory_profile() {
    let (_dir, _storage) = setup_storage();
    let mut cfg = default_config();
    cfg.profile = vantadb_mcp::McpProfile::Memory;
    let val = handle_tools_list(&cfg).expect("tools/list should succeed");
    let names: Vec<&str> = val["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"memory_recall"),
        "Memory profile must include memory_recall"
    );
    assert!(
        names.contains(&"memory_search"),
        "Memory profile must include memory_search"
    );
}

// ── ERR-MCP-01: From<Error> for McpError (ERROR_HANDLING.md §6.2) ─────

#[test]
fn err_mcp_01_from_maps_node_not_found_to_minus_32004() {
    let m = McpError::from(vantadb::Error::NodeNotFound(1));
    assert_eq!(m.code, -32004, "NodeNotFound must map to vanta_not_found");
    assert!(
        m.message.contains("not found") || m.message.contains("Node"),
        "message must stay descriptive, got: {}",
        m.message
    );
    let j = m.to_json();
    assert_eq!(j["data"]["code"], "VANTADB_NOT_FOUND");
    assert_eq!(j["data"]["retriable"], false);
    assert!(j["data"]["hint"]
        .as_str()
        .unwrap()
        .contains("may have been deleted"));
}

#[test]
fn err_mcp_01_from_maps_not_found_struct_to_minus_32004() {
    let m = McpError::from(vantadb::Error::NotFound {
        kind: "wiki".into(),
        id: "ns:s".into(),
    });
    assert_eq!(m.code, -32004);
}

#[test]
fn err_mcp_01_from_busy_is_retriable_minus_32001() {
    let m = McpError::from(vantadb::Error::DatabaseBusy("lock held".into()));
    assert_eq!(m.code, -32001, "DatabaseBusy must map to vanta_busy");
    assert_eq!(
        m.to_json()["data"]["retriable"],
        true,
        "busy must be retriable"
    );
}

#[test]
fn err_mcp_01_from_timeout_is_retriable_minus_32008() {
    let m = McpError::from(vantadb::Error::Timeout {
        operation: "flush".into(),
        duration_ms: 5,
    });
    assert_eq!(m.code, -32008);
    assert_eq!(
        m.to_json()["data"]["retriable"],
        true,
        "timeout must be retriable"
    );
    assert!(m.to_json()["data"]["hint"]
        .as_str()
        .unwrap()
        .contains("timeout"));
}

#[test]
fn err_mcp_01_from_validation_and_conflict_share_minus_32009() {
    // Core code() folds conflict variants into VANTADB_VALIDATION_ERROR, so
    // per the code()-driven contract both dimension mismatch and a collision
    // surface as -32009 (docs/api/MCP.md updated to reflect this).
    let m1 = McpError::from(vantadb::Error::DimensionMismatch {
        expected: 4,
        got: 2,
    });
    let m2 = McpError::from(vantadb::Error::ExecutionConflict {
        resource: "node".into(),
        detail: "stale version".into(),
    });
    assert_eq!(m1.code, -32009);
    assert_eq!(m2.code, -32009);
    assert!(m1.message.contains("Vector dimension mismatch"));
}

#[test]
fn err_mcp_01_from_resource_limit_minus_32007() {
    let m = McpError::from(vantadb::Error::ResourceLimit("disk".into()));
    assert_eq!(m.code, -32007);
}

#[test]
fn err_mcp_01_from_corrupt_minus_32002() {
    let m = McpError::from(vantadb::Error::WALVersionMismatch {
        expected: 2,
        found: 1,
        hint: "x".into(),
    });
    assert_eq!(m.code, -32002);
}

#[test]
fn err_mcp_01_unmapped_codes_fall_back_to_internal() {
    // VANTADB_IO_ERROR / VANTADB_WASM_ERROR have no §6.2 row → -32603.
    let m = McpError::from(vantadb::Error::generic_error("odd"));
    assert_eq!(m.code, -32603);
    assert_eq!(m.to_json()["data"]["code"], "VANTADB_WASM_ERROR");
}

#[test]
fn err_mcp_01_std_factories_keep_null_data() {
    // Compat: the protocol rejections (-32700/-32601/-32602) must not emit a
    // data field — their JSON-RPC code is the whole contract. The two
    // wrapped-failure factories are the exception (next test).
    let j = McpError::invalid_params("bad").to_json();
    assert!(
        j.get("data").is_none(),
        "legacy factories must not carry data: {j}"
    );
    for m in [
        McpError::parse_error("boom"),
        McpError::method_not_found("nope"),
    ] {
        assert!(
            m.to_json().get("data").is_none(),
            "protocol rejection {} must not carry data",
            m.code
        );
    }
}

#[test]
fn err_mcp_01_wrapped_failures_carry_data_code() {
    // API-04: a wrapped failure used to reach the client with nothing but the
    // transport code (`plain()` left `data` null and `to_json` drops null), so an
    // LLM client could not branch on the cause. Both factories now name their
    // family with a canonical code and declare retriability.
    let internal = McpError::internal_error("task panicked").to_json();
    assert_eq!(internal["code"], -32603);
    assert_eq!(internal["data"]["code"], "VANTADB_INTERNAL_ERROR");
    assert_eq!(internal["data"]["retriable"], false);

    let bad_request = McpError::invalid_request("Invalid JSON-RPC version: 1.0").to_json();
    assert_eq!(bad_request["code"], -32600);
    assert_eq!(bad_request["data"]["code"], "VANTADB_INVALID_ARGUMENT");
    assert_eq!(bad_request["data"]["retriable"], false);
}

// ── EMB-18 (Q4 bloquear+guiar): dim mismatch lleva guía de regeneración ──

/// Seed helper: put one 4d vector so the base defines dim=4.
fn emb18_seed_4d(executor: &Executor, storage: &Arc<StorageEngine>, ns: &str) {
    let seed = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": ns, "key": "seed", "payload": "seed",
            "vector": [1.0, 0.0, 0.0, 0.0]
        }
    }));
    let res = handle_tools_call(&seed, executor, storage, &default_config()).unwrap();
    assert!(
        res["isError"].is_null(),
        "seed 4d put must succeed: {res:?}"
    );
}

/// Mismatch text shared by all 4 gates: expected/got + regen command.
fn emb18_assert_guidance(text: &str) {
    assert!(
        text.contains("Vector dimension mismatch: expected 4, got 2"),
        "must name expected/got dims, got: {text}"
    );
    assert!(
        text.contains("rebuild_index"),
        "must name the MCP regen tool, got: {text}"
    );
    assert!(
        text.contains("reindex_hnsw_from_text"),
        "must name the SDK regen fn, got: {text}"
    );
}

#[test]
fn emb18_dim_mismatch_blocks_with_regen_guidance() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();
    emb18_seed_4d(&executor, &storage, "emb18_ns");

    // 1. memory_put with 2d vector → blocked with guidance.
    let bad_put = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "emb18_ns", "key": "bad", "payload": "bad",
            "vector": [0.5, 0.5]
        }
    }));
    let put_res = handle_tools_call(&bad_put, &executor, &storage, &cfg).unwrap();
    assert_eq!(put_res["isError"], true, "wrong-dim put must error");
    emb18_assert_guidance(put_res["content"][0]["text"].as_str().unwrap());

    // 2. memory_put_batch with 2d vector → blocked with guidance.
    let bad_batch = Some(json!({
        "name": "memory_put_batch",
        "arguments": {"inputs": [
            {"namespace": "emb18_ns", "key": "b1", "payload": "ok"},
            {"namespace": "emb18_ns", "key": "b2", "payload": "v",
             "vector": [1.0, 2.0]}
        ]}
    }));
    let batch_res = handle_tools_call(&bad_batch, &executor, &storage, &cfg).unwrap();
    assert_eq!(batch_res["isError"], true, "wrong-dim batch must error");
    emb18_assert_guidance(batch_res["content"][0]["text"].as_str().unwrap());

    // 3. search_semantic with 2d query vector → blocked with guidance.
    let bad_search = Some(json!({
        "name": "search_semantic",
        "arguments": {"vector": [0.5, 0.5], "k": 5}
    }));
    let search_res = handle_tools_call(&bad_search, &executor, &storage, &cfg).unwrap();
    assert_eq!(search_res["isError"], true, "wrong-dim query must error");
    emb18_assert_guidance(search_res["content"][0]["text"].as_str().unwrap());

    // 4. search_memory with 2d query_vector → blocked with guidance.
    let bad_mem = Some(json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": {"namespace": "emb18_ns", "query_vector": [0.5, 0.5]}
    }));
    let mem_res = handle_tools_call(&bad_mem, &executor, &storage, &cfg).unwrap();
    assert_eq!(
        mem_res["isError"], true,
        "wrong-dim search_memory must error"
    );
    emb18_assert_guidance(mem_res["content"][0]["text"].as_str().unwrap());
}

#[test]
fn emb18_empty_base_defines_dim_no_gate() {
    // Pre-mortem: base vacía/mixta-vacía NUNCA gatea — el primer put con
    // vector define la dim (aquí 2d, distinta del default 384d).
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();
    let first = Some(json!({
        "name": "memory_put",
        "arguments": {
            "namespace": "emb18_empty", "key": "first", "payload": "hi",
            "vector": [0.5, 0.5]
        }
    }));
    let res = handle_tools_call(&first, &executor, &storage, &cfg).unwrap();
    assert!(
        res["isError"].is_null(),
        "first vector put on empty base must succeed (no gate): {res:?}"
    );
}

// ── API-04: nombres canónicos + schemas estrictos + errores tipados (Gate P) ─
//
// Contrato: `docs/dev/tasks/API-04.md` §Contrato. Los aliases legacy
// (`search_memory`, `collection_list`, prompt `search_memory`) quedan
// despachables pero NO listados (redirección documentada, API-STD-08).

/// API-04 + WIRE-02: `tools/list` exposes exactly one name per tool — the
/// canonical `memory_search` / `memory_list_namespaces` — with zero duplicate
/// names and zero listings of the legacy aliases or the absorbed projections.
/// Total: 81 listed (87 defined − 6 `code_*` absorbed, WIRE-02; 49 base +
/// 38 extended = 87 since MEMG-02).
#[test]
fn test_api04_tools_list_canonical_names_no_duplicates() {
    let res = handle_tools_list(&default_config()).unwrap();
    let tools = res["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();

    // 1 nombre canónico por tool: sin duplicados.
    let mut sorted = names.clone();
    sorted.sort_unstable();
    let mut deduped = sorted.clone();
    deduped.dedup();
    assert_eq!(
        sorted, deduped,
        "tools/list must not contain duplicate names"
    );

    // Canónicos listados.
    assert!(
        names.contains(&"memory_search"),
        "canonical search tool must be listed"
    );
    assert!(
        names.contains(&"memory_list_namespaces"),
        "canonical namespace listing must be listed"
    );
    // Legacy aliases NO listados (dispatch-only redirects).
    assert!(
        !names.contains(&"search_memory"),
        "legacy alias search_memory must not be listed (dispatch-only)"
    );
    assert!(
        !names.contains(&"collection_list"),
        "legacy alias collection_list must not be listed (dispatch-only)"
    );
    assert_eq!(
        names.len(),
        90,
        "expected 90 listed tools after WIRE-02 absorption, got {}",
        names.len()
    );
}

/// API-04: base tool schemas are strict — top-level `additionalProperties:
/// false` so unknown keys are rejected by schema-validating clients instead of
/// silently ignored by the handler. Free-form dictionaries (`metadata`,
/// `sparse_vector`, `filters`) stay open.
#[test]
fn test_api04_base_tool_schemas_strict() {
    let res = handle_tools_list(&default_config()).unwrap();
    let tools = res["tools"].as_array().unwrap();
    let strict: std::collections::HashSet<&str> = [
        "memory_put",
        "memory_put_batch",
        "memory_merge",
        "memory_get",
        "memory_delete",
        "memory_delete_by_filter",
        "memory_list",
        "memory_list_namespaces",
        "memory_versions",
        "memory_supersede",
        "query_iql",
        "memory_recall",
        "memory_search",
        "search_semantic",
        "similar_to_key",
        "search_with_method",
        "search_multi",
        "get_node_neighbors",
        "graph_page_rank",
        "graph_degree_centrality",
        "graph_traverse",
        "graph_topological_sort",
        "graph_is_dag",
        "remove_edge",
        "inject_context",
        "read_axioms",
        "write_axiom",
        "delete_axiom",
        "collection_stats",
        "collection_delete",
        "capabilities",
        "generate_snippet",
        "list_snapshots",
        "rehydrate",
        "purge_expired",
        "compact_wal",
        "flush",
        "compact_layout",
        "vacuum",
        "rebuild_index",
        "audit_text_index",
        "repair_text_index",
        "snapshot_create",
        "snapshot_restore",
        "export",
        "import",
        "bulk_import_file",
        "bulk_import_stream",
        "embed_texts",
    ]
    .into_iter()
    .collect();

    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        let schema = &tool["inputSchema"];
        assert!(schema.is_object(), "{name} must carry an inputSchema");
        if strict.contains(name) {
            assert_eq!(
                schema["additionalProperties"],
                json!(false),
                "{name} schema must be strict (additionalProperties:false)"
            );
        }
    }

    // Nested free-form dictionaries stay open (they are maps, not fixed shapes).
    let put = tools
        .iter()
        .find(|t| t["name"] == "memory_put")
        .expect("memory_put listed");
    let props = &put["inputSchema"]["properties"];
    for open in ["metadata", "sparse_vector"] {
        assert_ne!(
            props[open]["additionalProperties"],
            json!(false),
            "{open} is a free-form dictionary and must stay open"
        );
    }
    // memory_put_batch input items are closed too (literal schema).
    let batch = tools
        .iter()
        .find(|t| t["name"] == "memory_put_batch")
        .expect("memory_put_batch listed");
    assert_eq!(
        batch["inputSchema"]["properties"]["inputs"]["items"]["additionalProperties"],
        json!(false),
        "memory_put_batch items must be strict"
    );
}

/// API-04: `thread_id` is a u128 decimal string in the schema — the canonical
/// wire form for every u128 (thread ids are random u128, `src/agentic/thread.rs:139-140`).
#[test]
fn test_api04_thread_id_schema_is_string() {
    let res = handle_tools_list(&default_config()).unwrap();
    let tools = res["tools"].as_array().unwrap();

    let inject = tools
        .iter()
        .find(|t| t["name"] == "inject_context")
        .expect("inject_context listed");
    assert_eq!(
        inject["inputSchema"]["properties"]["thread_id"]["type"], "string",
        "inject_context.thread_id must be a u128 decimal string"
    );
    assert!(
        inject["inputSchema"]["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "thread_id"),
        "thread_id stays required"
    );

    // Thread CRUD tools already use the u128-string contract; guard it.
    for tool in tools
        .iter()
        .filter(|t| t["name"].as_str().unwrap().starts_with("thread_"))
    {
        if let Some(tid) = tool["inputSchema"]["properties"].get("thread_id") {
            assert_eq!(
                tid["type"], "string",
                "{} thread_id must be string",
                tool["name"]
            );
        }
    }
}

/// API-04: the handler accepts the canonical string form and the legacy
/// numeric form (documented compat); any other type or an unparseable string
/// is JSON-RPC invalid-params naming the field.
#[test]
fn test_api04_inject_context_thread_id_string_and_legacy_number() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    // Canonical: u128 decimal string.
    let canonical = Some(json!({
        "name": "inject_context",
        "arguments": { "content": "hi", "thread_id": "200" }
    }));
    let res = handle_tools_call(&canonical, &executor, &storage, &cfg).unwrap();
    assert!(
        res["isError"].is_null() || res["isError"] == false,
        "canonical string thread_id must work: {res:?}"
    );

    // Legacy: number ≤ 2^53 keeps working (saved prompts).
    let legacy = Some(json!({
        "name": "inject_context",
        "arguments": { "content": "hi", "thread_id": 200 }
    }));
    let res = handle_tools_call(&legacy, &executor, &storage, &cfg).unwrap();
    assert!(
        res["isError"].is_null() || res["isError"] == false,
        "legacy numeric thread_id must keep working: {res:?}"
    );

    // Wrong type → invalid_params naming the field (never "Missing").
    let wrong = Some(json!({
        "name": "inject_context",
        "arguments": { "content": "hi", "thread_id": true }
    }));
    let err = handle_tools_call(&wrong, &executor, &storage, &cfg).unwrap_err();
    assert_eq!(
        err["code"], -32602,
        "wrong-typed thread_id must be invalid params"
    );
    assert_eq!(
        err["data"]["code"], "VANTADB_VALIDATION_ERROR",
        "present-but-invalid thread_id must carry the typed data.code: {err}"
    );
    let msg = err["message"].as_str().unwrap();
    assert!(
        msg.contains("thread_id"),
        "error must name the field: {msg}"
    );
    assert!(!msg.contains("Missing"), "must not claim absence: {msg}");

    // Unparseable string → invalid_params.
    let bad = Some(json!({
        "name": "inject_context",
        "arguments": { "content": "hi", "thread_id": "not-a-u128" }
    }));
    let err = handle_tools_call(&bad, &executor, &storage, &cfg).unwrap_err();
    assert_eq!(
        err["code"], -32602,
        "unparseable thread_id must be invalid params"
    );
    assert_eq!(
        err["data"]["code"], "VANTADB_VALIDATION_ERROR",
        "unparseable thread_id must carry the typed data.code: {err}"
    );
}

/// API-04: param-level failures on `query_iql` are JSON-RPC invalid-params
/// (-32602 with the typed `data.code`), not isError strings.
#[test]
fn test_api04_query_iql_param_errors_are_invalid_params() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    for (query, needle) in [("   ", "empty"), ("FROM NODE#1\0x", "null")] {
        let params = Some(json!({
            "name": "query_iql",
            "arguments": { "query": query }
        }));
        let err = handle_tools_call(&params, &executor, &storage, &cfg)
            .expect_err("param-level query_iql errors must be JSON-RPC errors");
        assert_eq!(err["code"], -32602, "must be invalid params, got: {err}");
        assert!(
            err["message"].as_str().unwrap().contains(needle),
            "error must explain the problem ({needle}): {err}"
        );
        assert_eq!(
            err["data"]["code"], "VANTADB_VALIDATION_ERROR",
            "typed data.code required: {err}"
        );
    }

    // Oversize → invalid_params too (config-capped).
    let small = vantadb_mcp::McpConfig {
        max_query_length: 8,
        ..default_config()
    };
    let long = Some(json!({
        "name": "query_iql",
        "arguments": { "query": "SELECT * FROM long_table" }
    }));
    let err = handle_tools_call(&long, &executor, &storage, &small).unwrap_err();
    assert_eq!(
        err["code"], -32602,
        "oversize query must be invalid params: {err}"
    );
}

/// API-04: param-level failures on `memory_recall` are JSON-RPC
/// invalid-params; the recall workflow itself (empty DB) keeps its successful
/// keyword-degraded envelope (regression guard: this change must not break
/// the D38 degradation path).
#[test]
fn test_api04_memory_recall_param_errors_are_invalid_params() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let empty = Some(json!({
        "name": "memory_recall",
        "arguments": { "query": "   " }
    }));
    let err = handle_tools_call(&empty, &executor, &storage, &cfg).unwrap_err();
    assert_eq!(
        err["code"], -32602,
        "empty recall query must be invalid params: {err}"
    );
    assert_eq!(err["data"]["code"], "VANTADB_VALIDATION_ERROR", "{err}");

    let scope = Some(json!({
        "name": "memory_recall",
        "arguments": { "query": "x", "scope": "global" }
    }));
    let err = handle_tools_call(&scope, &executor, &storage, &cfg).unwrap_err();
    assert_eq!(
        err["code"], -32602,
        "unknown recall scope must be invalid params: {err}"
    );
    assert!(
        err["message"].as_str().unwrap().contains("scope"),
        "error must name the field: {err}"
    );
}

/// API-04: domain rejections on the canonical surface are TYPED envelopes —
/// `content[0].text` parses as JSON carrying `data.code` (and `retriable`),
/// never a free-form string. Covers NOT_FOUND, VALIDATION and RESOURCE_LIMIT.
#[test]
fn test_api04_domain_errors_are_typed_envelopes() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let typed = |res: Result<Value, Value>| -> Value {
        let val = res.expect("domain rejection must be an Ok(isError) envelope");
        assert_eq!(val["isError"], json!(true), "isError must be true: {val}");
        let text = val["content"][0]["text"].as_str().expect("text block");
        serde_json::from_str(text).expect("typed error text must be a JSON envelope")
    };

    // memory_get on a missing key → VANTADB_NOT_FOUND.
    let get = Some(json!({
        "name": "memory_get",
        "arguments": { "namespace": "nope", "key": "k" }
    }));
    let err = typed(handle_tools_call(&get, &executor, &storage, &cfg));
    assert_eq!(err["data"]["code"], "VANTADB_NOT_FOUND", "got: {err}");
    assert_eq!(err["data"]["retriable"], json!(false), "got: {err}");

    // snapshot_restore without confirm → VALIDATION (no disk touch).
    let restore = Some(json!({
        "name": "snapshot_restore",
        "arguments": { "name": "snap-x" }
    }));
    let err = typed(handle_tools_call(&restore, &executor, &storage, &cfg));
    assert_eq!(
        err["data"]["code"], "VANTADB_VALIDATION_ERROR",
        "got: {err}"
    );

    // import over the 10 MB transfer cap → RESOURCE_LIMIT.
    let big = "x".repeat(10 * 1024 * 1024 + 1);
    let imp = Some(json!({
        "name": "import",
        "arguments": { "content": big }
    }));
    let err = typed(handle_tools_call(&imp, &executor, &storage, &cfg));
    assert_eq!(err["data"]["code"], "VANTADB_RESOURCE_LIMIT", "got: {err}");
    assert_eq!(err["data"]["retriable"], json!(true), "got: {err}");
}

/// API-04: prompts are a separate registry — no prompt may shadow a tool
/// name. The canonical prompt is `recall_search`; the legacy `search_memory`
/// prompt name keeps resolving (documented redirect).
#[test]
fn test_api04_prompts_are_separated_from_tools() {
    let prompts = handle_prompts_list().unwrap();
    let prompt_names: Vec<&str> = prompts["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    let tools = handle_tools_list(&default_config()).unwrap();
    let tool_names: Vec<&str> = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();

    assert!(
        prompt_names.contains(&"recall_search"),
        "canonical prompt recall_search must be listed"
    );
    assert!(
        !prompt_names.contains(&"search_memory"),
        "no prompt may shadow a tool name"
    );
    for p in &prompt_names {
        assert!(
            !tool_names.contains(p),
            "prompt '{p}' collides with a tool name"
        );
    }

    // Legacy prompt name still resolves (redirect); canonical works too.
    let legacy = handle_prompts_get(Some(&json!({
        "name": LEGACY_SEARCH_ALIAS,
        "arguments": { "namespace": "n", "query": "q" }
    })));
    assert!(
        legacy.is_ok(),
        "legacy prompt name must keep resolving: {legacy:?}"
    );
    let canonical = handle_prompts_get(Some(&json!({
        "name": "recall_search",
        "arguments": { "namespace": "n", "query": "q" }
    })));
    assert!(canonical.is_ok(), "canonical prompt must resolve");
    let msg = canonical.unwrap()["messages"][0]["content"]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        msg.contains("memory_search"),
        "prompt text must point at the canonical tool name: {msg}"
    );
}

// ── SCH-04: confidence fields on the MCP wire (serde propagation) ──────────

/// `memory_get` returns the full `MemoryRecord` JSON — the v2 confidence
/// fields (ADR-046 §D2) must be visible with their D_a defaults.
#[test]
fn test_mcp_memory_get_exposes_confidence_fields() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let put = Some(json!({"name": "memory_put", "arguments": {
        "namespace": "sch04_ns", "key": "k1", "payload": "confidence probe"
    }}));
    let _ = handle_tools_call(&put, &executor, &storage, &cfg).expect("memory_put");

    let get = Some(json!({"name": "memory_get", "arguments": {
        "namespace": "sch04_ns", "key": "k1"
    }}));
    let got = text_of_mcp_result(handle_tools_call(&get, &executor, &storage, &cfg));

    assert_eq!(got["confidence_class"], json!("Asserted"), "{got}");
    assert_eq!(got["confidence"], json!(1.0), "{got}");
    assert!(got["last_validated_at_ms"].is_null(), "{got}");
    assert_eq!(got["derived_from"], json!([]), "{got}");
}

/// `memory_search` hits carry the record confidence fields (the hit envelope
/// serializes `MemorySearchHit` by serde — same propagation as HTTP).
#[test]
fn test_mcp_search_hit_exposes_confidence_fields() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let put = Some(json!({"name": "memory_put", "arguments": {
        "namespace": "sch04_ns", "key": "k1", "payload": "confidence probe",
        "vector": [1.0, 0.0]
    }}));
    let _ = handle_tools_call(&put, &executor, &storage, &cfg).expect("memory_put");

    let search = Some(json!({"name": "memory_search", "arguments": {
        "namespace": "sch04_ns", "query_vector": [1.0, 0.0], "top_k": 1
    }}));
    // `content[0].text` is the raw hits array (MCP-39 kept that shape for
    // back-compat); the envelope lives under `structuredContent`.
    let hits = text_of_mcp_result(handle_tools_call(&search, &executor, &storage, &cfg));
    let record = &hits[0]["record"];

    assert_eq!(record["confidence_class"], json!("Asserted"), "{hits}");
    assert_eq!(record["confidence"], json!(1.0), "{hits}");
    assert!(record["last_validated_at_ms"].is_null(), "{hits}");
    assert_eq!(record["derived_from"], json!([]), "{hits}");
}

/// `memory_search` accepts the opt-in `min_confidence` filter and rejects
/// out-of-range / non-numeric values with an actionable error (SCH-04).
#[test]
fn test_mcp_search_min_confidence_validated() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let put = Some(json!({"name": "memory_put", "arguments": {
        "namespace": "sch04_ns", "key": "k1", "payload": "confidence probe",
        "vector": [1.0, 0.0]
    }}));
    let _ = handle_tools_call(&put, &executor, &storage, &cfg).expect("memory_put");

    // Valid threshold: asserted D_a = 1.0 passes.
    let ok = Some(json!({"name": "memory_search", "arguments": {
        "namespace": "sch04_ns", "query_vector": [1.0, 0.0], "top_k": 1,
        "min_confidence": 0.95
    }}));
    let hits = text_of_mcp_result(handle_tools_call(&ok, &executor, &storage, &cfg));
    assert_eq!(hits.as_array().map(Vec::len), Some(1), "{hits}");

    // Out of range: core boundary rejects with the stable marker.
    let bad = Some(json!({"name": "memory_search", "arguments": {
        "namespace": "sch04_ns", "query_vector": [1.0, 0.0], "top_k": 1,
        "min_confidence": 1.5
    }}));
    let out = handle_tools_call(&bad, &executor, &storage, &cfg).expect("tool call");
    assert!(
        !out["isError"].is_null(),
        "out-of-range threshold must be an error: {out}"
    );
    let text = out["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("min_confidence"), "actionable error: {text}");

    // Wrong type: param-level rejection.
    let wrong = Some(json!({"name": "memory_search", "arguments": {
        "namespace": "sch04_ns", "query_vector": [1.0, 0.0],
        "min_confidence": "high"
    }}));
    let out = handle_tools_call(&wrong, &executor, &storage, &cfg).expect("tool call");
    let text = out["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        text.contains("min_confidence must be a number"),
        "clear type error: {text}"
    );
}

// ── SCH-05: quarantine containment through MCP tool surfaces ──────────────

#[test]
fn test_mcp_memory_put_quarantine_flag_isolates_record() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    // Active record + quarantined record (T1 flag via MCP memory_put).
    let active = Some(json!({"name": "memory_put", "arguments": {
        "namespace": "sch05_ns", "key": "safe", "payload": "shared marker content"
    }}));
    let out = handle_tools_call(&active, &executor, &storage, &cfg).expect("put active");
    assert!(out["isError"].is_null(), "active put must succeed");

    let suspect = Some(json!({"name": "memory_put", "arguments": {
        "namespace": "sch05_ns", "key": "suspect", "payload": "shared marker suspect",
        "quarantine": true
    }}));
    let out = handle_tools_call(&suspect, &executor, &storage, &cfg).expect("put quarantined");
    assert!(out["isError"].is_null(), "quarantined put must succeed");
    let text = out["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        text.contains("explicit_write"),
        "state visible in response: {text}"
    );

    // memory_list (default view) must exclude the quarantined record.
    let list = Some(json!({"name": "memory_list", "arguments": {"namespace": "sch05_ns"}}));
    let out = handle_tools_call(&list, &executor, &storage, &cfg).expect("list");
    let text = out["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("safe"), "active record listed: {text}");
    assert!(
        !text.contains("suspect"),
        "quarantined record hidden: {text}"
    );

    // A present non-boolean flag is rejected, never silently coerced.
    let wrong = Some(json!({"name": "memory_put", "arguments": {
        "namespace": "sch05_ns", "key": "bad", "payload": "x", "quarantine": "yes"
    }}));
    assert!(
        handle_tools_call(&wrong, &executor, &storage, &cfg).is_err(),
        "non-boolean quarantine must be a param error"
    );
}

// ── SCH-05 review F2: quarantined axioms are hidden from `read_axioms`
//    but still reserve their id for `write_axiom`'s next-id allocation. ────

#[test]
fn test_mcp_quarantined_axiom_hidden_but_counts_for_next_id() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let write_axiom = |name: &str| {
        handle_tools_call(
            &Some(
                json!({"name": "write_axiom", "arguments": {"name": name, "description": "rule"}}),
            ),
            &executor,
            &storage,
            &cfg,
        )
        .expect("write_axiom tool call")
    };

    // First agent axiom gets id 5 (above the Iron Axioms 1-4).
    let first = write_axiom("A");
    let text = first["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("\"id\":5"), "first agent axiom id: {text}");

    // Quarantine it at storage level (the MCP apply surface lands with SCH-07).
    let db = vantadb::Embedded::from_engine(storage.clone());
    db.quarantine_apply("_axioms", "A", None)
        .expect("quarantine axiom");

    // `read_axioms` serves only active axioms.
    let read = handle_tools_call(
        &Some(json!({"name": "read_axioms", "arguments": {}})),
        &executor,
        &storage,
        &cfg,
    )
    .expect("read_axioms tool call");
    let text = read["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        !text.contains("\"name\":\"A\""),
        "quarantined axiom must not be served: {text}"
    );
    assert!(
        text.contains("Topological Axiom"),
        "Iron axioms must still be served: {text}"
    );

    // Next-id allocation MUST count the quarantined axiom (no id reuse).
    let second = write_axiom("B");
    let text = second["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        text.contains("\"id\":6"),
        "quarantined axiom must reserve its id: {text}"
    );
}

// ── SCH-07: temporal/quarantine params + selective-abstention signal ─────

/// SCH-07: `memory_search`/`memory_list` accept the temporal
/// (`as_of_ms`/`valid_window`) and quarantine-view (`include_quarantined`)
/// params with the same wire names as the SDK; bad types/shapes are rejected
/// at the MCP trust boundary instead of being coerced.
#[test]
fn test_mcp_search_and_list_temporal_quarantine_args() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();
    let embedded = vantadb::Embedded::from_engine(storage.clone());
    // MOD-12: mirror production startup — text/BM25 indexes must be current
    // before lexical searches on a freshly opened engine.
    embedded.ensure_indexes_current().expect("ensure indexes");

    let put = |key: &str, valid_at: u64, quarantine: bool| {
        let mut input = vantadb::MemoryInput::new("sch07_ns", key, "alpha temporal");
        input.valid_at_ms = Some(valid_at);
        input.quarantine = quarantine;
        embedded.put(input).expect("put");
    };
    put("early", 1000, false);
    put("late", 5000, false);
    put("hidden", 1000, true);

    let call = |args: Value| Some(json!({"name": "memory_search", "arguments": args}));

    // as_of_ms = 1000: only the record valid at T; quarantined excluded (default).
    let out = handle_tools_call(
        &call(
            json!({"namespace": "sch07_ns", "text_query": "alpha", "top_k": 10, "as_of_ms": 1000}),
        ),
        &executor,
        &storage,
        &cfg,
    )
    .expect("search as_of");
    let text = out["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("early"), "valid-at-T record visible: {text}");
    assert!(
        !text.contains("late"),
        "record valid only later hidden: {text}"
    );
    assert!(
        !text.contains("hidden"),
        "quarantined record excluded by default: {text}"
    );

    // Opt-in quarantine view at the same instant.
    let out = handle_tools_call(
        &call(
            json!({"namespace": "sch07_ns", "text_query": "alpha", "top_k": 10,
                     "as_of_ms": 1000, "include_quarantined": true}),
        ),
        &executor,
        &storage,
        &cfg,
    )
    .expect("search as_of + quarantined");
    let text = out["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("early") && text.contains("hidden"), "{text}");

    // valid_window overlap [1000, 3000).
    let out = handle_tools_call(
        &call(
            json!({"namespace": "sch07_ns", "text_query": "alpha", "top_k": 10,
                     "valid_window": {"from_ms": 1000, "to_ms": 3000}}),
        ),
        &executor,
        &storage,
        &cfg,
    )
    .expect("search window");
    let text = out["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("early") && !text.contains("late"), "{text}");

    // Inverted window: core boundary rejects (never silently swapped).
    let out = handle_tools_call(
        &call(json!({"namespace": "sch07_ns", "text_query": "alpha",
                     "valid_window": {"from_ms": 3000, "to_ms": 1000}})),
        &executor,
        &storage,
        &cfg,
    )
    .expect("tool call");
    assert!(
        !out["isError"].is_null(),
        "inverted window must be an error: {out}"
    );

    // Bad types are param errors (actionable, never coerced).
    for bad in [
        json!({"namespace": "sch07_ns", "as_of_ms": "soon"}),
        json!({"namespace": "sch07_ns", "valid_window": {"from_ms": -1, "to_ms": 5}}),
        json!({"namespace": "sch07_ns", "include_quarantined": "yes"}),
    ] {
        assert!(
            handle_tools_call(&call(bad.clone()), &executor, &storage, &cfg).is_err(),
            "expected param error for {bad}"
        );
    }

    // memory_list: quarantine view opt-in + temporal point.
    let list = Some(json!({"name": "memory_list", "arguments": {
        "namespace": "sch07_ns", "include_quarantined": true
    }}));
    let out = handle_tools_call(&list, &executor, &storage, &cfg).expect("list");
    let text = out["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        text.contains("hidden"),
        "quarantined shown on opt-in: {text}"
    );

    let list_at = Some(json!({"name": "memory_list", "arguments": {
        "namespace": "sch07_ns", "as_of_ms": 1000
    }}));
    let out = handle_tools_call(&list_at, &executor, &storage, &cfg).expect("list as_of");
    let text = out["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("early") && !text.contains("late"), "{text}");

    // min_confidence on list (ADR-046 §D2, SCH-07): low-confidence record filtered.
    let mut low = vantadb::MemoryInput::new("sch07_ns", "low", "alpha temporal");
    low.confidence = Some(0.3);
    embedded.put(low).expect("put low");
    let list_floor = Some(json!({"name": "memory_list", "arguments": {
        "namespace": "sch07_ns", "include_quarantined": true, "min_confidence": 0.9
    }}));
    let out = handle_tools_call(&list_floor, &executor, &storage, &cfg).expect("list floor");
    let text = out["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        !text.contains("low"),
        "threshold filters 0.3 record: {text}"
    );
    let bad = Some(json!({"name": "memory_list", "arguments": {
        "namespace": "sch07_ns", "min_confidence": "high"
    }}));
    assert!(
        handle_tools_call(&bad, &executor, &storage, &cfg).is_err(),
        "non-numeric min_confidence must be a param error"
    );
}

/// SCH-07: with `confidence_threshold` configured, an emptied `memory_search`
/// page carries the explicit abstention signal (`abstained` + stable reason)
/// in `structuredContent` — never a silent empty page. `search_with_method`
/// shares the same envelope.
#[test]
fn test_mcp_search_abstention_signal_in_structured_content() {
    let storage = Arc::new(
        StorageEngine::open_with_config(
            ":memory:",
            Some(vantadb::config::Config {
                backend_kind: vantadb::storage::BackendKind::InMemory,
                confidence_threshold: Some(0.9),
                ..vantadb::config::Config::default()
            }),
        )
        .expect("open with threshold"),
    );
    let executor = Executor::new(&storage);
    let cfg = default_config();
    let embedded = vantadb::Embedded::from_engine(storage.clone());
    embedded.ensure_indexes_current().expect("ensure indexes");
    let mut input = vantadb::MemoryInput::new("sch07_abs", "shaky", "below bar");
    input.confidence = Some(0.2);
    embedded.put(input).expect("put");

    let call = Some(json!({"name": "memory_search", "arguments": {
        "namespace": "sch07_abs", "text_query": "below", "top_k": 5
    }}));
    let out = handle_tools_call(&call, &executor, &storage, &cfg).expect("search");
    assert!(out["isError"].is_null(), "{out}");
    let structured = &out["structuredContent"];
    assert_eq!(structured["abstained"], true, "explicit signal: {out}");
    assert_eq!(
        structured["abstention_reason"], "no_candidates_above_threshold",
        "{out}"
    );
    // Text payload stays the raw (empty) hits array (MCP-39 back-compat).
    assert_eq!(out["content"][0]["text"], "[]", "{out}");

    // search_with_method shares the same page-shaped envelope.
    let call = Some(json!({"name": "search_with_method", "arguments": {
        "namespace": "sch07_abs", "text_query": "below", "top_k": 5, "method": "flat"
    }}));
    let out = handle_tools_call(&call, &executor, &storage, &cfg).expect("search method");
    assert!(out["isError"].is_null(), "{out}");
    assert_eq!(out["structuredContent"]["abstained"], true, "{out}");
    assert_eq!(
        out["structuredContent"]["abstention_reason"], "no_candidates_above_threshold",
        "{out}"
    );
}

/// FIND-188: the quarantine review loop must be closable over MCP. `memory_put`
/// accepts `quarantine:true` (T1) and `memory_list`/`memory_search` accept
/// `include_quarantined` (T3), so without the T1d/T2/T4 ops an agent can create
/// and see quarantined content but never resolve it — and a quarantined record
/// is excluded from default retrieval and never purged by TTL (ADR-046 §D5),
/// i.e. retained forever. `import` needs the T1c flag too.
#[test]
fn test_mcp_quarantine_lifecycle_ops_and_import_flag() {
    use vantadb_mcp::{handle_tools_list, McpProfile};

    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    let run = |name: &str, args: Value| {
        handle_tools_call(
            &Some(json!({"name": name, "arguments": args})),
            &executor,
            &storage,
            &cfg,
        )
        .expect("tools/call")
    };
    let listed_keys = |include_quarantined: bool| -> Vec<String> {
        let out = run(
            "memory_list",
            json!({"namespace": "find188", "limit": 50,
                   "include_quarantined": include_quarantined}),
        );
        assert!(out["isError"].is_null(), "{out}");
        out["content"][0]["text"]
            .as_str()
            .and_then(|t| serde_json::from_str::<Value>(t).ok())
            .and_then(|p| {
                p["records"].as_array().map(|rs| {
                    rs.iter()
                        .filter_map(|r| r["key"].as_str().map(String::from))
                        .collect()
                })
            })
            .unwrap_or_default()
    };

    // T1 over MCP: a quarantined write is invisible by default, visible on opt-in.
    let out = run(
        "memory_put",
        json!({"namespace": "find188", "key": "untrusted", "payload": "alpha",
               "quarantine": true}),
    );
    assert!(out["isError"].is_null(), "{out}");
    assert!(
        listed_keys(false).is_empty(),
        "quarantined hidden by default"
    );
    assert_eq!(listed_keys(true), vec!["untrusted".to_string()]);

    // T2: promote clears the state without bumping the version (state != content).
    let before = run(
        "memory_get",
        json!({"namespace": "find188", "key": "untrusted"}),
    );
    let version_before = before["content"][0]["text"]
        .as_str()
        .and_then(|t| serde_json::from_str::<Value>(t).ok())
        .and_then(|v| v["version"].as_u64())
        .expect("version before promote");
    let out = run(
        "memory_quarantine",
        json!({"namespace": "find188", "key": "untrusted", "op": "promote"}),
    );
    assert!(out["isError"].is_null(), "{out}");
    assert_eq!(
        out["structuredContent"]["quarantined_at_ms"],
        Value::Null,
        "promote clears the timestamp: {out}"
    );
    assert_eq!(
        out["structuredContent"]["version"].as_u64(),
        Some(version_before),
        "T2 is a state change, not a content change: {out}"
    );
    assert_eq!(listed_keys(false), vec!["untrusted".to_string()]);

    // T1d: apply quarantines an existing record post-hoc with the caller reason.
    let out = run(
        "memory_quarantine",
        json!({"namespace": "find188", "key": "untrusted", "op": "apply",
               "reason": "policy_match"}),
    );
    assert!(out["isError"].is_null(), "{out}");
    let at = out["structuredContent"]["quarantined_at_ms"]
        .as_u64()
        .expect("apply sets the timestamp");
    assert_eq!(
        out["structuredContent"]["quarantine_reason"], "policy_match",
        "{out}"
    );
    assert_eq!(
        out["structuredContent"]["quarantined_by"], "system:quarantine_apply",
        "{out}"
    );
    assert_eq!(
        out["structuredContent"]["quarantine_review_due_ms"].as_u64(),
        Some(at + 30 * 24 * 60 * 60 * 1000),
        "D5d default review deadline is 30 days: {out}"
    );
    assert!(listed_keys(false).is_empty(), "apply hides it again");

    // T4: reject deletes — destructive, and the call itself is the confirmation.
    let out = run(
        "memory_quarantine",
        json!({"namespace": "find188", "key": "untrusted", "op": "reject"}),
    );
    assert!(out["isError"].is_null(), "{out}");
    assert_eq!(out["structuredContent"]["rejected"], true, "{out}");
    let got = run(
        "memory_get",
        json!({"namespace": "find188", "key": "untrusted"}),
    );
    assert_eq!(got["isError"], true, "rejected record is gone: {got}");

    // Boundary: an unknown op is a validation error, not a silent no-op.
    let invalid = handle_tools_call(
        &Some(json!({"name": "memory_quarantine",
                     "arguments": {"namespace": "find188", "key": "x", "op": "escalate"}})),
        &executor,
        &storage,
        &cfg,
    );
    let err = invalid.expect_err("unknown op must fail");
    assert!(
        err["message"]
            .as_str()
            .unwrap_or_default()
            .contains("apply, promote, reject"),
        "validation names the supported ops: {err}"
    );

    // T1c over MCP: `import` can mark a whole batch unreviewed_import.
    let line = concat!(
        r#"{"schema_version":1,"namespace":"find188","key":"imported","payload":"beta","#,
        r#""metadata":{},"vector":null,"created_at_ms":1000,"updated_at_ms":1000,"#,
        r#""version":1,"expires_at_ms":null}"#
    );
    let out = run(
        "import",
        json!({"content": format!("{line}\n"), "quarantine": true}),
    );
    assert!(out["isError"].is_null(), "{out}");
    let report: Value = out["content"][0]["text"]
        .as_str()
        .and_then(|t| serde_json::from_str(t).ok())
        .expect("import report");
    assert_eq!(report["quarantined"].as_u64(), Some(1), "{report}");
    assert_eq!(report["inserted"].as_u64(), Some(1), "{report}");
    assert!(listed_keys(false).is_empty(), "imported record is hidden");
    assert_eq!(listed_keys(true), vec!["imported".to_string()]);

    // The tool is listed, and it sits in the Memory profile (it writes the
    // quarantine state of a memory record).
    let listed = handle_tools_list(&cfg).expect("tools/list");
    assert!(
        listed["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "memory_quarantine"),
        "memory_quarantine must be listed in the default profile"
    );
    let memory_cfg = McpConfig {
        profile: McpProfile::Memory,
        ..McpConfig::default()
    };
    let memory_listed = handle_tools_list(&memory_cfg).expect("memory tools/list");
    assert!(
        memory_listed["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "memory_quarantine"),
        "memory_quarantine must be in the Memory profile"
    );
}

// ── FIND-1164: similar_to_key + hardening (attest / strict optional strings / caveat) ──

#[test]
fn test_find1164_similar_to_key_end_to_end() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = McpConfig {
        profile: McpProfile::Memory,
        ..McpConfig::default()
    };

    // Seed anchor + near neighbor + far neighbor in same namespace, plus near record in another namespace.
    for (ns, key, vec) in [
        ("sim_ns", "anchor", json!([1.0, 0.0, 0.0])),
        ("sim_ns", "near", json!([0.99, 0.1, 0.0])),
        ("sim_ns", "far", json!([0.0, 1.0, 0.0])),
        ("other_ns", "foreign_near", json!([1.0, 0.0, 0.0])),
    ] {
        let out = handle_tools_call(
            &Some(json!({
                "name": "memory_put",
                "arguments": {
                    "namespace": ns,
                    "key": key,
                    "payload": format!("doc {key}"),
                    "vector": vec,
                    "dedup_policy": "off"
                }
            })),
            &executor,
            &storage,
            &cfg,
        )
        .expect("memory_put should succeed");
        assert!(out["isError"].is_null(), "put failed: {out}");
    }

    // Also seed a vectorless record.
    let out = handle_tools_call(
        &Some(json!({
            "name": "memory_put",
            "arguments": {
                "namespace": "sim_ns",
                "key": "no_vec",
                "payload": "plain text without vector",
                "dedup_policy": "off"
            }
        })),
        &executor,
        &storage,
        &cfg,
    )
    .expect("vectorless memory_put should succeed");
    assert!(out["isError"].is_null(), "vectorless put failed: {out}");

    // Happy path: excludes anchor and other namespaces, returns near first.
    let res = handle_tools_call(
        &Some(json!({
            "name": "similar_to_key",
            "arguments": { "namespace": "sim_ns", "key": "anchor", "top_k": 2 }
        })),
        &executor,
        &storage,
        &cfg,
    )
    .expect("similar_to_key should succeed");
    assert!(res["isError"].is_null(), "unexpected error: {res}");
    let hits: Vec<Value> =
        serde_json::from_str(res["content"][0]["text"].as_str().unwrap()).expect("hits JSON array");
    assert!(!hits.is_empty(), "expected at least one similar record");
    assert!(
        hits.len() <= 2,
        "expected <= top_k (2) hits, got {}",
        hits.len()
    );
    assert!(
        hits.iter().all(|h| h["record"]["namespace"] == "sim_ns"),
        "must preserve namespace isolation: {hits:?}"
    );
    assert!(
        hits.iter().all(|h| h["record"]["key"] != "anchor"),
        "anchor key must be excluded: {hits:?}"
    );
    assert_eq!(
        hits[0]["record"]["key"], "near",
        "closest record in namespace should rank first: {hits:?}"
    );
    assert!(res["structuredContent"]["hits"].is_array());
    assert!(res["structuredContent"]["truncated"].is_boolean());
    assert!(res["structuredContent"]["byte_count"].is_number());

    // Missing key → isError with VANTADB_NOT_FOUND (-32004).
    let missing = handle_tools_call(
        &Some(json!({
            "name": "similar_to_key",
            "arguments": { "namespace": "sim_ns", "key": "does_not_exist" }
        })),
        &executor,
        &storage,
        &cfg,
    )
    .expect("missing key returns isError envelope");
    assert_eq!(missing["isError"], true, "got: {missing}");
    let err_env: Value = serde_json::from_str(missing["content"][0]["text"].as_str().unwrap())
        .expect("typed error JSON");
    assert_eq!(err_env["code"], -32004, "got: {err_env}");
    assert_eq!(err_env["data"]["code"], "VANTADB_NOT_FOUND");

    // Vectorless key → isError with VANTADB_VALIDATION_ERROR (-32009).
    let novec = handle_tools_call(
        &Some(json!({
            "name": "similar_to_key",
            "arguments": { "namespace": "sim_ns", "key": "no_vec" }
        })),
        &executor,
        &storage,
        &cfg,
    )
    .expect("vectorless key returns isError envelope");
    assert_eq!(novec["isError"], true, "got: {novec}");
    let err_env: Value = serde_json::from_str(novec["content"][0]["text"].as_str().unwrap())
        .expect("typed error JSON");
    assert_eq!(err_env["code"], -32009, "got: {err_env}");
    assert_eq!(err_env["data"]["code"], "VANTADB_VALIDATION_ERROR");

    // Malformed params → JSON-RPC invalid_params (-32602).
    for bad_args in [
        json!({ "key": "anchor" }),
        json!({ "namespace": "sim_ns" }),
        json!({ "namespace": 123, "key": "anchor" }),
        json!({ "namespace": "sim_ns", "key": true }),
        json!({ "namespace": "sim_ns", "key": "anchor", "top_k": "5" }),
        json!({ "namespace": "sim_ns", "key": "anchor", "top_k": -1 }),
    ] {
        let err = handle_tools_call(
            &Some(json!({ "name": "similar_to_key", "arguments": bad_args })),
            &executor,
            &storage,
            &cfg,
        )
        .expect_err("malformed similar_to_key args must return -32602");
        assert_eq!(err["code"], -32602, "bad args {bad_args} got: {err}");
    }

    // Profile visibility: listed in memory/agent/dev/full, unlisted in brain but callable.
    for profile in [
        McpProfile::Memory,
        McpProfile::Agent,
        McpProfile::Dev,
        McpProfile::Full,
    ] {
        let p_cfg = McpConfig {
            profile,
            ..McpConfig::default()
        };
        let listed = handle_tools_list(&p_cfg).expect("tools/list");
        let tool = listed["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "similar_to_key")
            .unwrap_or_else(|| panic!("similar_to_key missing from profile {}", profile.as_str()));
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
        assert_eq!(tool["annotations"]["destructiveHint"], false);
        assert_eq!(tool["annotations"]["idempotentHint"], true);
        assert_eq!(tool["annotations"]["openWorldHint"], false);
    }
    let brain_cfg = McpConfig {
        profile: McpProfile::Brain,
        ..McpConfig::default()
    };
    let brain_listed = handle_tools_list(&brain_cfg).expect("brain tools/list");
    assert!(
        !brain_listed["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "similar_to_key"),
        "brain profile stays compact without listing similar_to_key"
    );
    let dispatched = handle_tools_call(
        &Some(json!({
            "name": "vanta_dispatch",
            "arguments": {
                "tool": "similar_to_key",
                "arguments": { "namespace": "sim_ns", "key": "anchor" }
            }
        })),
        &executor,
        &storage,
        &brain_cfg,
    )
    .expect("brain vanta_dispatch must reach similar_to_key");
    assert!(dispatched["isError"].is_null(), "got: {dispatched}");
}

#[test]
fn test_find1164_attest_and_optional_strings_reject_malformed_types() {
    let (_dir, storage) = setup_storage();
    let executor = Executor::new(&storage);
    let cfg = default_config();

    // Critical write/delete paths: non-boolean `attest` must be rejected with -32602.
    for (tool, args) in [
        (
            "memory_put",
            json!({ "namespace": "ns", "key": "k1", "payload": "p", "attest": "yes" }),
        ),
        (
            "memory_put_batch",
            json!({
                "inputs": [{ "namespace": "ns", "key": "k2", "payload": "p" }],
                "attest": 1
            }),
        ),
        (
            "memory_delete",
            json!({ "namespace": "ns", "key": "k1", "attest": "true" }),
        ),
    ] {
        let Err(err) = handle_tools_call(
            &Some(json!({ "name": tool, "arguments": args })),
            &executor,
            &storage,
            &cfg,
        ) else {
            panic!("non-bool attest on {tool} must return -32602");
        };
        assert_eq!(err["code"], -32602, "{tool} non-bool attest got: {err}");
    }

    // ADR/bugfix optional string fields on memory_put must reject non-strings with -32602.
    for args in [
        json!({
            "namespace": "ns", "key": "adr1", "payload": "",
            "category": "adr", "context": 123
        }),
        json!({
            "namespace": "ns", "key": "adr2", "payload": "",
            "category": "adr", "decision": ["bad"]
        }),
        json!({
            "namespace": "ns", "key": "adr3", "payload": "",
            "category": "adr", "consequences": true
        }),
        json!({
            "namespace": "ns", "key": "bf1", "payload": "s",
            "category": "bugfix", "root_cause": 42
        }),
        json!({
            "namespace": "ns", "key": "bf2", "payload": "s",
            "category": "bugfix", "fix_summary": {}
        }),
        json!({
            "namespace": "ns", "key": "bf3", "payload": "s",
            "category": "bugfix", "regression_test": false
        }),
    ] {
        let err = handle_tools_call(
            &Some(json!({ "name": "memory_put", "arguments": args })),
            &executor,
            &storage,
            &cfg,
        )
        .expect_err("non-string ADR/bugfix field must return -32602");
        assert_eq!(err["code"], -32602, "got: {err}");
    }

    // context_assemble, bugfix_query, and prompts/get reject non-string optional params.
    let ctx_err = handle_tools_call(
        &Some(json!({
            "name": "context_assemble",
            "arguments": { "session_key": "s1", "token_budget": 100, "query": 123 }
        })),
        &executor,
        &storage,
        &cfg,
    )
    .expect_err("context_assemble non-string query must return -32602");
    assert_eq!(ctx_err["code"], -32602, "got: {ctx_err}");

    for bad in [
        json!({ "file": 123 }),
        json!({ "query": true }),
        json!({ "symptom": ["x"] }),
    ] {
        let err = handle_tools_call(
            &Some(json!({ "name": "bugfix_query", "arguments": bad })),
            &executor,
            &storage,
            &cfg,
        )
        .expect_err("bugfix_query non-string arg must return -32602");
        assert_eq!(err["code"], -32602, "got: {err}");
    }

    let prompt_err = handle_prompts_get(Some(&json!({
        "name": "recall_search",
        "arguments": { "namespace": "default", "query": 99 }
    })))
    .expect_err("recall_search non-string query must return -32602");
    assert_eq!(prompt_err["code"], -32602, "got: {prompt_err}");

    let qb_err = handle_prompts_get(Some(&json!({
        "name": "query_builder",
        "arguments": { "conditions": ["a=1"] }
    })))
    .expect_err("query_builder non-string conditions must return -32602");
    assert_eq!(qb_err["code"], -32602, "got: {qb_err}");

    // collection_stats description explicitly documents the Debug-estimate caveat (MOD-11 H6).
    let listed = handle_tools_list(&cfg).expect("tools/list");
    let stats_tool = listed["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "collection_stats")
        .expect("collection_stats must be listed");
    let desc = stats_tool["description"].as_str().unwrap_or_default();
    assert!(
        desc.contains("ESTIMATE") && desc.contains("Debug"),
        "collection_stats description must disclose Debug-based estimate caveat: {desc}"
    );
}
