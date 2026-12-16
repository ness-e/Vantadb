// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! Integration Handlers Modernized Test Suite
//! Part of the Vanta Certification ecosystem.

#[path = "../common/mod.rs"]
mod common;

use common::{TerminalReporter, VantaHarness};
// FIND-687: this certification test exercises the deprecated `integrations`
// surface on purpose, to prove it stays functional during its removal window.
// The allow goes on the import AND the test fn: a file-level allow would also
// hide an accidental new deprecation elsewhere in this file.
#[allow(deprecated)]
use vantadb::integrations::*;

#[allow(deprecated)]
#[tokio::test]
async fn integrations_certification() {
    let mut harness = VantaHarness::new("LOGIC LAYER (HANDLERS & MCP)");

    harness.execute("Search: LangChain Handler Proximity", || {
        futures::executor::block_on(async {
            let req = SearchRequest {
                query: "What is the capital of VZLA?".to_string(),
                collection: "nodes".to_string(),
                temperature: Some(0.1),
                limit: Some(10),
            };

            TerminalReporter::sub_step("Simulating semantic search via LangChain bridge...");
            let res = search_handler(req).await;
            assert_eq!(res.latency_ms, 5);
            TerminalReporter::success("LangChain search handler response validated.");
        });
    });

    harness.execute("Proxy: Ollama Generate Request Contract", || {
        futures::executor::block_on(async {
            let req = OllamaGenerateRequest {
                model: "llama3".to_string(),
                prompt: "Tell me about memory constraints".to_string(),
                stream: Some(false),
            };

            TerminalReporter::sub_step("Validating Ollama generation request serialization...");
            let json = serde_json::to_string(&req).expect("serializing OllamaGenerateRequest");
            let back: OllamaGenerateRequest =
                serde_json::from_str(&json).expect("deserializing OllamaGenerateRequest");
            assert_eq!(back.model, "llama3");
            assert_eq!(back.prompt, "Tell me about memory constraints");
            assert_eq!(back.stream, Some(false));
            TerminalReporter::success("Ollama generation request contract validated.");
        });
    });
}
