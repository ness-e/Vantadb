#![warn(missing_docs)]
#![recursion_limit = "512"]
// ERR-CORE-02: keep clippy deny on prod code; tests may `unwrap`/`expect`
// freely (same pattern as the root crate's `src/lib.rs`).
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

//! VantaDB Model Context Protocol (MCP) Server.
//!
//! This module provides a complete MCP server implementation for VantaDB,
//! exposing tools, resources, and prompts for AI agent integration.

mod axioms;
mod code;
mod code_index;
mod config;
mod context;
mod dreams;
mod error;
mod governance;
mod handlers;
mod memory_scheduler;
mod metrics;
mod protocol;
mod proxy;
mod scenes;
mod server;
mod skills;
mod temporal;
mod threads;
mod validation;
mod wiki;

/// Tuning knobs for the MCP server.
pub use config::McpConfig;
/// Tool surface profile for MCP-37 (VANTADB_MCP_PROFILE env var).
pub use config::McpProfile;
/// MCP error type used across the server.
pub use error::McpError;
/// Handle the `initialize` request, returning protocol version, server info, capabilities and recall-first instructions.
pub use handlers::initialize::handle_initialize;
/// Get a specific prompt and its arguments.
pub use handlers::prompts::handle_prompts_get;
/// List available prompts.
pub use handlers::prompts::handle_prompts_list;
/// List available resources exposed by the server.
pub use handlers::resources::handle_resources_list;
/// Read the content of a resource by URI.
pub use handlers::resources::handle_resources_read;
/// Call a tool by name with the given arguments.
pub use handlers::tools::handle_tools_call;
/// List available tools.
pub use handlers::tools::handle_tools_list;
/// MCP-35 proxy handle (for tests).
pub use proxy::{cleanup_stale, is_pid_alive, try_proxy, ProxyHandle};
/// MCP-48: proxy that re-elects its writer (reconnect or promote) instead of
/// dying with it.
pub use proxy::{ProxyOutcome, WriterProxy};
/// R11: host-side code-indexing pipeline for the core HTTP route
/// (`POST /api/v2/code/index`), injected via `ServerHooks::code_index`.
pub use server::index_code_http;
/// MCP-35: run proxy-only stdio server (exposed for tests).
pub use server::run_proxy_stdio_server;
/// Run the MCP server over stdin/stdout (JSON-RPC 2.0).
pub use server::run_stdio_server;
/// MCP-35: auto fallback to HTTP proxy on DatabaseBusy (writer→proxy).
pub use server::run_stdio_server_auto;
/// Thread-safe registry for cancelled JSON-RPC request IDs (MCP-05 / PRD-03).
pub use server::CancellationRegistry;
/// MCP-35 discovery file shape.
pub use server::{discovery_path, spawn_writer_http, ServerInfo, WriterGuard};
/// Deterministic ES/EN temporal-expression → inclusive Unix-ms range (FIND-103).
pub use temporal::parse_temporal_expression;
/// Policy default (days) for the unresolvable-expression fallback.
pub use temporal::FALLBACK_LAST_DAYS;
/// Lifecycle state + progress of an async wiki build, by run_id (MEM-31).
pub use wiki::ingest_status;
/// Start an async wiki ingest build, returning its run_id immediately (MEM-52).
pub use wiki::start_ingest;
/// LLM-free runner for [`start_ingest`] (P4 degraded mode).
pub use wiki::NoLlm;
