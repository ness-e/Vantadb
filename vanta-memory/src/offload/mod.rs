//! Context offload: state manager, cursor, storage, after-tool-call hooks.
//!
//! Filled in by MEM-20 (see plan file).
//!
//! # Host-only surface (FIND-295)
//!
//! Nothing **in this repo** invokes [`crate::offload::hooks::after_tool_call::AfterToolCallHook`]
//! and no production path reads what it would write: the pipeline worker
//! recovers in-band and does not orchestrate provider tool calls, and the
//! MCP/binding layers do not capture tool results. The module is therefore a
//! **declared host API**, not dead code: a host (agent runtime) calls `handle`
//! after each tool call, which persists one `offload/<session>` entry and
//! advances the cursor; [`crate::offload::reclaimer`] then GCs only entries strictly pre-cursor
//! and outside the retention window. The executable form of that contract is
//! `vanta-memory/tests/offload_wiring.rs`.
//!
//! **Declared ceiling — the entry is a pointer, not the payload.** `summary` is
//! a deterministic placeholder truncated to 200 chars and `result_ref` holds
//! the record's own coordinates (`offload/<session>/<tool_call_id>`); the full
//! result is NOT retained and there is no recall-by-id. A host must keep the
//! payload itself (or accept the loss). This is MEMG-06's decision to cover the
//! loss at `stub_message`/spill instead of here; wiring the hook before a
//! reader exists would only grow records nobody reads — the rejected
//! speculative wiring (MEMG-21 pre-mortem #2).

/// Data contracts for context offload (cursor state, buffered tool pairs).
pub mod types;

/// Persistent per-session offload state + L3 cursor (`lastOffloadedToolCallId`).
pub mod state_manager;

/// Storage of offloaded tool-call entries (`OffloadEntry`) per session.
pub mod storage;

/// Post-tool-call hook: size-threshold offload decision.
pub mod hooks;

pub use state_manager::OffloadError;

/// Local-LLM offload: tolerant parsing of LLM-produced JSON (MEM-10).
pub mod local_llm;

/// Reclaimer GC of stale offloaded entries, cursor-safe (MEM-42).
pub mod reclaimer;
