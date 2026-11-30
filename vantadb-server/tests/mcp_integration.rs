// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! MCP Protocol Integration Modernized Test Suite
//! Part of the Vanta Certification ecosystem.

// The shared core harness (tests/common/mod.rs) references `cfg(feature = "sysinfo")`
// which is a core-crate feature, not declared in vantadb-server — silence the lint.
#[allow(unexpected_cfgs)]
#[path = "../../tests/common/mod.rs"]
mod common;

use common::{TerminalReporter, VantaHarness};
use serde_json::json;
use vantadb::executor::Executor;
use vantadb::node::UnifiedNode;
use vantadb::storage::StorageEngine;
use vantadb_mcp::{handle_initialize, handle_tools_call, handle_tools_list, McpConfig, McpProfile};

/// WIRE-02: this certification runs extended tools (e.g. `get_node_neighbors`);
/// pin `full` explicitly (the production default is now `agent`).
fn full_config() -> McpConfig {
    McpConfig {
        profile: McpProfile::Full,
        ..Default::default()
    }
}

#[tokio::test]
async fn mcp_protocol_certification() {
    let mut harness = VantaHarness::new("API LAYER (MCP PROTOCOL)");

    harness.execute("Protocol: Handshake & Identity (2025-06-18)", || {
        let init_res = handle_initialize(None, &full_config()).expect("Initialization failed");
        assert_eq!(init_res["protocolVersion"], "2025-06-18");
        assert_eq!(init_res["serverInfo"]["name"], "vantadb");

        let list_res = handle_tools_list(&full_config()).expect("Tools listing failed");
        let tools = list_res["tools"]
            .as_array()
            .expect("Tools must be an array");
        assert!(
            tools.iter().any(|t| t["name"] == "query_iql"),
            "tools list should include query_iql"
        );

        TerminalReporter::success("MCP handshake and tools definition verified.");
    });

    harness.execute("Protocol: Tool Execution & State Mutability", || {
        let temp_dir = tempfile::tempdir().unwrap();
        let storage =
            std::sync::Arc::new(StorageEngine::open(temp_dir.path().to_str().unwrap()).unwrap());
        let executor = Executor::new(&storage);

        TerminalReporter::sub_step("Testing get_node_neighbors tool...");
        let mut node = UnifiedNode::new(100);
        node.confidence_score = 0.99;
        storage.insert(&node).unwrap();

        let params = Some(json!({
            "name": "get_node_neighbors",
            "arguments": { "node_id": 100 }
        }));

        let tool_res = handle_tools_call(&params, &executor, &storage, &full_config())
            .expect("Tool call failed");
        let text = tool_res["content"][0]["text"].as_str().unwrap();
        assert!(
            text.contains("\"confidence_score\":0.99"),
            "get_node_neighbors response should contain confidence_score:0.99"
        );

        // Note: 'query_lisp' tool now routes through execute_hybrid (IQL), since LISP
        // was extracted to the experimental-lisp crate during CUARENTENA-01.
        TerminalReporter::sub_step("Testing query_iql tool (IQL Insertion via MCP dispatcher)...");
        let lisp_params = Some(json!({
            "name": "query_iql",
            "arguments": { "query": "INSERT NODE#999 TYPE node { label: \"MCP_TEST\" }" }
        }));
        let lisp_res = handle_tools_call(&lisp_params, &executor, &storage, &full_config())
            .expect("Tool execution failed");
        assert!(
            lisp_res["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("affected_nodes"),
            "IQL INSERT response should contain 'affected_nodes' key"
        );

        TerminalReporter::success("MCP tool dispatcher correctly routed and executed calls.");
    });
}
