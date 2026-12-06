// ponytail: blanket allow - fixed fixtures, invariants documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! FIND-295 — the tool-call offload hook is a **host-facing API with no
//! in-repo consumer**: the pipeline worker recovers in-band and never sees
//! provider tool calls, so nothing in this crate (or its bindings)
//! invokes [`AfterToolCallHook`]. Rather than wire it speculatively (MEMG-21
//! pre-mortem #2: no wiring without a host), this test pins the exact
//! sequence a host must run, end to end, so "declared host API" is executable
//! and not a comment — and proves the types are reachable from outside the
//! crate, the precondition of a host API.
//!
//! Host contract: after each tool call, `handle` → entry + cursor; the
//! reclaimer deletes only entries strictly older than the cursor AND outside
//! the retention window (the cursor target survives, and a retention below the
//! 3-day floor reclaims nothing).

use serde_json::json;
use vanta_memory::offload::hooks::after_tool_call::AfterToolCallHook;
use vanta_memory::offload::reclaimer::OffloadReclaimer;
use vanta_memory::offload::state_manager::OffloadStateManager;
use vanta_memory::offload::storage::OffloadStorage;
use vanta_memory::offload::types::ToolPair;
use vantadb::config::Config;
use vantadb::sdk::Embedded;
use vantadb::storage::BackendKind;

const SESSION: &str = "sess-host";
/// Serialized result must exceed this to be offloaded.
const THRESHOLD: usize = 64;

fn open_db() -> Embedded {
    Embedded::open_with_config(Config {
        backend_kind: BackendKind::InMemory,
        ..Config::default()
    })
    .expect("open in-memory db")
}

fn pair(id: &str, timestamp: &str) -> ToolPair {
    ToolPair {
        tool_name: "read_file".into(),
        tool_call_id: id.into(),
        params: json!({ "path": "/tmp/x" }),
        result: json!({ "content": "r".repeat(400) }),
        error: None,
        timestamp: timestamp.into(),
        duration_ms: None,
    }
}

#[test]
fn host_sequence_offloads_advances_cursor_and_reclaims_consumed_entries() {
    let db = open_db();
    let state = OffloadStateManager::new(db.clone());
    let storage = OffloadStorage::new(db.clone());
    let hook = AfterToolCallHook::new(&state, &storage);

    // 1. Host calls the hook after each tool call.
    let first = hook
        .handle(SESSION, &pair("call-1", "2026-01-01T00:00:00Z"), THRESHOLD)
        .expect("handle call-1");
    assert!(first.offloaded, "oversized result is offloaded");
    let second = hook
        .handle(SESSION, &pair("call-2", "2026-01-02T00:00:00Z"), THRESHOLD)
        .expect("handle call-2");
    assert!(second.offloaded);

    // 2. Each call left an `offload/<session>` entry and moved the cursor.
    //    `read_entries` does not guarantee order (`storage.rs:61-62`), so look
    //    the entry up by id instead of by position.
    let entries = storage.read_entries(SESSION).expect("read entries");
    assert_eq!(entries.len(), 2, "one record per offloaded tool call");
    let second_entry = entries
        .iter()
        .find(|e| e.tool_call_id == "call-2")
        .expect("call-2 entry");
    assert_eq!(
        second_entry.result_ref,
        format!("offload/{SESSION}/call-2"),
        "result_ref points at the offload namespace"
    );
    assert_eq!(
        state
            .last_offloaded_tool_call_id(SESSION)
            .expect("cursor")
            .as_deref(),
        Some("call-2"),
        "cursor tracks the last offloaded tool call"
    );

    // 3. Retention below the 3-day floor reclaims nothing, even though
    //    `call-1` is pre-cursor and old (it is still in the store).
    let stats = OffloadReclaimer::new(db.clone())
        .reclaim_as_of(SESSION, 1, 1_769_904_000 /* 2026-02-01T00:00:00Z */)
        .expect("reclaim below floor");
    assert_eq!(
        stats.deleted, 0,
        "retention below the floor reclaims nothing"
    );
    assert_eq!(storage.read_entries(SESSION).expect("read").len(), 2);

    // 4. Reclaiming past the retention window deletes only the entry strictly
    //    older than the cursor; the cursor target stays.
    let stats = OffloadReclaimer::new(db.clone())
        .reclaim_as_of(SESSION, 3, 1_769_904_000)
        .expect("reclaim");
    assert_eq!(stats.scanned, 2);
    assert_eq!(stats.deleted, 1, "only the pre-cursor entry is reclaimed");
    let kept = storage.read_entries(SESSION).expect("read entries");
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].tool_call_id, "call-2");
}

#[test]
fn hook_skips_results_below_the_host_threshold() {
    let db = open_db();
    let state = OffloadStateManager::new(db.clone());
    let storage = OffloadStorage::new(db.clone());
    let hook = AfterToolCallHook::new(&state, &storage);

    let outcome = hook
        .handle(SESSION, &pair("small", "2026-01-01T00:00:00Z"), 10_000)
        .expect("handle");
    assert!(!outcome.offloaded);
    assert!(storage.read_entries(SESSION).expect("read").is_empty());
    assert_eq!(
        state.last_offloaded_tool_call_id(SESSION).expect("cursor"),
        None,
        "a skipped call never moves the cursor"
    );
}
