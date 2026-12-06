// ponytail: blanket allow - fixed fixtures, invariants documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! MGR-09 / FIND-279 — no per-type deletion horizon: the pipeline records are
//! governed by cursors, supersession, heat decay and upsert-by-key, and no
//! type carries a TTL of its own.
//!
//! These tests drive the **production write paths** (L0 recorder, dream run
//! writer), not hand-built `MemoryInput`s, so wiring a TTL into either path
//! fails them. Rationale and the upgrade path are in
//! `docs/dev/research/MGR-09-retention-policy.md`.
//!
//! Caveat pinned by construction: `Config::default()` has an empty
//! `memory_default_ttl_ms`, so the namespace default (WIRE-04, operator config)
//! cannot mask the absence of a per-type horizon here.

use vanta_memory::core::conversation::{L0Capture, L0Message, L0Recorder, L0Role};
use vanta_memory::core::dream::{load_dream_run, write_dream_run, DreamRun};
use vantadb::config::Config;
use vantadb::sdk::Embedded;
use vantadb::storage::BackendKind;

const SESSION: &str = "sess-retention";

fn open_db() -> Embedded {
    Embedded::open_with_config(Config {
        backend_kind: BackendKind::InMemory,
        ..Config::default()
    })
    .expect("open in-memory db")
}

/// L0 messages written through the real recorder carry no TTL, so the
/// time-based sweep cannot remove them.
#[test]
fn l0_messages_are_not_expired_by_the_ttl_sweep() {
    let db = open_db();
    let recorder = L0Recorder::new(db.clone());
    let capture = L0Capture {
        session_id: SESSION.into(),
        messages: vec![L0Message {
            id: Some("m1".into()),
            role: L0Role::User,
            content: "kept by policy".into(),
            timestamp_ms: 1_767_225_600_000,
        }],
    };
    let recorded = recorder.record_turn(&capture, None).expect("record turn");
    assert_eq!(recorded.recorded_count, 1, "fixture must write one record");

    assert_eq!(db.purge_expired().expect("purge"), 0, "no TTL to expire");
    assert_eq!(
        recorder.read_messages(SESSION).expect("read").len(),
        1,
        "L0 record survives the sweep"
    );
}

/// Dream runs are audit artifacts: one key per run, no expiry.
#[test]
fn dream_runs_are_not_expired_by_the_ttl_sweep() {
    let db = open_db();
    let run = DreamRun {
        run_id: "0123456789abcdef".into(),
        session_id: SESSION.into(),
        started_at_ms: 1_767_225_600_000,
        ended_at_ms: 1_767_225_600_500,
        inputs_scanned: 0,
        input_ids: vec![],
        merged_ids: vec![],
        contradicted_ids: vec![],
        normalized_count: 0,
        runner_label: "none".into(),
        consolidated: vec![],
    };
    write_dream_run(&db, &run).expect("write run");

    assert_eq!(db.purge_expired().expect("purge"), 0);
    let loaded = load_dream_run(&db, SESSION, &run.run_id)
        .expect("load")
        .expect("dream run still there");
    assert_eq!(loaded.run_id, run.run_id);
}
