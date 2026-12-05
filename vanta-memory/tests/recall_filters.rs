// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! FIND-286: the four core filters (`min_confidence`, `as_of_ms`,
//! `valid_window`, `filters`) must actually narrow the recall pool, on **both**
//! routes — legacy (`core_search: false`, `db.list`) and core
//! (`core_search: true`, `db.search`).
//!
//! RED before the wiring: the fields exist on `RecallConfig` (compile) but the
//! recall ignores them, so the filtered record comes back anyway.

use vanta_memory::core::abstractions::{MemoryRecord, MemoryType};
use vanta_memory::core::hooks::{
    perform_auto_recall, AutoRecallParams, RecallConfig, RecallResult,
};
use vanta_memory::core::profile::ProfileIsolation;
use vanta_memory::core::record::l1_reader::l1_namespace;
use vantadb::config::Config;
use vantadb::sdk::{
    Embedded, ForgetMode, ForgetTarget, MemoryInput, MemoryMetadata, ValidWindow, Value,
};

/// The two recall routes. Every filter test asserts both: a fix that only
/// wires the core path leaves the live route (`core_search: false`, what the
/// MCP handler runs) filtering nothing.
const ROUTES: [bool; 2] = [false, true];

fn db() -> Embedded {
    Embedded::open_with_config(Config {
        backend_kind: vantadb::storage::BackendKind::InMemory,
        ..Config::default()
    })
    .expect("open in-memory db")
}

fn l1_record(id: &str, content: &str) -> MemoryRecord {
    MemoryRecord {
        id: id.into(),
        content: content.into(),
        memory_type: MemoryType::Persona,
        priority: 80,
        scene_name: String::new(),
        source_message_ids: vec![],
        metadata: serde_json::Value::Null,
        timestamps: vec![],
        created_at: "2026-08-20T10:00:00Z".into(),
        updated_at: "2026-08-20T10:00:00Z".into(),
        version: 1,
        session_key: "sess-1".into(),
        session_id: String::new(),
        task_id: None,
        team_id: None,
        user_id: None,
        agent_id: None,
        vector: None,
        heat: 0,
        superseded_by: None,
    }
}

/// Persist the L1 envelope as the recall reader expects it, with the core
/// fields a filter test needs (`confidence`, `valid_at_ms`, `metadata`).
fn put_l1(db: &Embedded, record: &MemoryRecord, input: MemoryInput) {
    db.put(MemoryInput {
        namespace: l1_namespace(&record.session_key),
        key: record.id.clone(),
        payload: serde_json::to_string(record).expect("serialize"),
        ..input
    })
    .expect("put l1 record");
}

fn metadata(kind: &str) -> MemoryMetadata {
    let mut map = MemoryMetadata::new();
    map.insert("kind".into(), Value::String(kind.into()));
    map
}

fn recall(db: &Embedded, config: RecallConfig) -> Option<RecallResult> {
    perform_auto_recall(
        db,
        AutoRecallParams {
            user_text: "dark mode preference in the editor",
            session_key: "sess-1",
            isolation: Some(ProfileIsolation::default()),
            config,
        },
        None,
    )
    .expect("recall")
}

fn contents(out: Option<RecallResult>) -> Vec<String> {
    out.map(|r| r.recalled_memories.into_iter().map(|m| m.content).collect())
        .unwrap_or_default()
}

/// Baseline: with no filter configured the record is recalled on both routes.
/// Pins the "default = byte-identical" half of the contract (FIND-286).
#[test]
fn unfiltered_recall_keeps_future_valid_metadata_record() {
    for core in ROUTES {
        let db = db();
        put_l1(
            &db,
            &l1_record("r1", "user prefers dark mode in the editor"),
            MemoryInput {
                confidence: Some(0.1),
                valid_at_ms: Some(4_000_000_000_000),
                metadata: metadata("note"),
                ..Default::default()
            },
        );
        let out = contents(recall(
            &db,
            RecallConfig {
                core_search: core,
                ..RecallConfig::default()
            },
        ));
        assert!(
            out.iter().any(|c| c.contains("dark mode")),
            "core_search={core}: default config must recall the record (no filters set)"
        );
    }
}

/// SCH-04: `min_confidence` drops records below the threshold on both routes.
#[test]
fn min_confidence_filters_recall() {
    for core in ROUTES {
        let db = db();
        put_l1(
            &db,
            &l1_record("low", "dark mode preference low confidence"),
            MemoryInput {
                confidence: Some(0.3),
                ..Default::default()
            },
        );
        put_l1(
            &db,
            &l1_record("high", "dark mode preference high confidence"),
            MemoryInput {
                confidence: Some(0.9),
                ..Default::default()
            },
        );
        let out = contents(recall(
            &db,
            RecallConfig {
                core_search: core,
                min_confidence: Some(0.5),
                ..RecallConfig::default()
            },
        ));
        assert!(
            !out.iter().any(|c| c.contains("low confidence")),
            "core_search={core}: min_confidence=0.5 must drop the 0.3 record, got {out:?}"
        );
        assert!(
            out.iter().any(|c| c.contains("high confidence")),
            "core_search={core}: min_confidence=0.5 must keep the 0.9 record, got {out:?}"
        );
    }
}

/// SCH-03: `as_of_ms` drops records whose validity window does not contain it.
#[test]
fn as_of_ms_filters_recall() {
    const AS_OF: u64 = 1_700_000_000_000;
    for core in ROUTES {
        let db = db();
        // Valid only from year ~2096: never valid at AS_OF.
        put_l1(
            &db,
            &l1_record("future", "dark mode preference future validity"),
            MemoryInput {
                valid_at_ms: Some(4_000_000_000_000),
                ..Default::default()
            },
        );
        // Valid since 2020, open end: valid at AS_OF.
        put_l1(
            &db,
            &l1_record("past", "dark mode preference past validity"),
            MemoryInput {
                valid_at_ms: Some(1_600_000_000_000),
                ..Default::default()
            },
        );
        let out = contents(recall(
            &db,
            RecallConfig {
                core_search: core,
                as_of_ms: Some(AS_OF),
                ..RecallConfig::default()
            },
        ));
        assert!(
            !out.iter().any(|c| c.contains("future validity")),
            "core_search={core}: as_of_ms must drop the not-yet-valid record, got {out:?}"
        );
        assert!(
            out.iter().any(|c| c.contains("past validity")),
            "core_search={core}: as_of_ms must keep the record valid at that instant, got {out:?}"
        );
    }
}

/// SCH-03: `valid_window` drops records whose validity does not overlap it.
#[test]
fn valid_window_filters_recall() {
    const FROM: u64 = 1_700_000_000_000;
    const TO: u64 = 1_700_000_060_000;
    for core in ROUTES {
        let db = db();
        put_l1(
            &db,
            &l1_record("outside", "dark mode preference outside window"),
            MemoryInput {
                valid_at_ms: Some(4_000_000_000_000),
                ..Default::default()
            },
        );
        put_l1(
            &db,
            &l1_record("inside", "dark mode preference inside window"),
            MemoryInput {
                valid_at_ms: Some(1_600_000_000_000),
                ..Default::default()
            },
        );
        let out = contents(recall(
            &db,
            RecallConfig {
                core_search: core,
                valid_window: Some(ValidWindow {
                    from_ms: FROM,
                    to_ms: TO,
                }),
                ..RecallConfig::default()
            },
        ));
        assert!(
            !out.iter().any(|c| c.contains("outside window")),
            "core_search={core}: valid_window must drop the non-overlapping record, got {out:?}"
        );
        assert!(
            out.iter().any(|c| c.contains("inside window")),
            "core_search={core}: valid_window must keep the overlapping record, got {out:?}"
        );
    }
}

/// Metadata `filters` narrow recall to records whose core metadata matches.
#[test]
fn metadata_filters_narrow_recall() {
    for core in ROUTES {
        let db = db();
        put_l1(
            &db,
            &l1_record("note", "dark mode preference as a note"),
            MemoryInput {
                metadata: metadata("note"),
                ..Default::default()
            },
        );
        put_l1(
            &db,
            &l1_record("task", "dark mode preference as a task"),
            MemoryInput {
                metadata: metadata("task"),
                ..Default::default()
            },
        );
        let out = contents(recall(
            &db,
            RecallConfig {
                core_search: core,
                filters: metadata("task"),
                ..RecallConfig::default()
            },
        ));
        assert!(
            !out.iter().any(|c| c.contains("as a note")),
            "core_search={core}: filters kind=task must drop the note record, got {out:?}"
        );
        assert!(
            out.iter().any(|c| c.contains("as a task")),
            "core_search={core}: filters kind=task must keep the task record, got {out:?}"
        );
    }
}

/// FIND-277 intersection (pinned, not a bug): the temporal filters do **not**
/// time-travel. The current-only gate (`exclude_superseded: true`, which the
/// reader forces) drops a record whose validity already ended *before* the
/// core evaluates `as_of_ms`; `as_of`/`valid_window` only narrow the
/// current-valid pool. A soft-forgotten record that was valid at `AS_OF` is
/// still not recalled.
#[test]
fn temporal_filters_do_not_time_travel_in_recall() {
    const AS_OF: u64 = 1_700_000_000_000;
    for core in ROUTES {
        let db = db();
        let record = l1_record("expired", "dark mode preference expired in 2026");
        put_l1(
            &db,
            &record,
            MemoryInput {
                valid_at_ms: Some(1_600_000_000_000),
                ..Default::default()
            },
        );
        // Soft forget: only `invalid_at_ms` moves (a supersession would set
        // `superseded_by` too and blur which gate did the dropping).
        db.forget(
            &l1_namespace(&record.session_key),
            ForgetTarget::Key(record.id.clone()),
            ForgetMode::Soft,
        )
        .expect("soft forget");

        let out = contents(recall(
            &db,
            RecallConfig {
                core_search: core,
                as_of_ms: Some(AS_OF),
                ..RecallConfig::default()
            },
        ));
        assert!(
            !out.iter().any(|c| c.contains("expired in 2026")),
            "core_search={core}: as_of must not resurrect a non-current record \
             (FIND-277 gate runs first), got {out:?}"
        );
    }
}

/// SCH-05 at the recall door: a quarantined record never reaches the pool,
/// whatever the opt-in filters say (the reader forces `include_quarantined:
/// false`; no `RecallConfig` field can reopen it).
#[test]
fn quarantined_record_never_reaches_recall() {
    for core in ROUTES {
        let db = db();
        put_l1(
            &db,
            &l1_record("quarantined", "dark mode preference quarantined"),
            MemoryInput {
                quarantine: true,
                ..Default::default()
            },
        );
        put_l1(
            &db,
            &l1_record("clean", "dark mode preference clean"),
            MemoryInput::default(),
        );
        let out = contents(recall(
            &db,
            RecallConfig {
                core_search: core,
                min_confidence: Some(0.0),
                ..RecallConfig::default()
            },
        ));
        assert!(
            !out.iter().any(|c| c.contains("quarantined")),
            "core_search={core}: quarantined content must never be recalled, got {out:?}"
        );
        assert!(
            out.iter().any(|c| c.contains("clean")),
            "core_search={core}: the clean record must still be recalled, got {out:?}"
        );
    }
}

/// Boundary contract: an inverted window is rejected by the core (never
/// silently "no filter"), on both routes.
#[test]
fn inverted_valid_window_errors_on_both_recall_routes() {
    for core in ROUTES {
        let db = db();
        put_l1(
            &db,
            &l1_record("r1", "dark mode preference in the editor"),
            MemoryInput::default(),
        );
        let err = perform_auto_recall(
            &db,
            AutoRecallParams {
                user_text: "dark mode preference in the editor",
                session_key: "sess-1",
                isolation: Some(ProfileIsolation::default()),
                config: RecallConfig {
                    core_search: core,
                    valid_window: Some(ValidWindow {
                        from_ms: 2_000,
                        to_ms: 1_000,
                    }),
                    ..RecallConfig::default()
                },
            },
            None,
        )
        .expect_err("inverted valid_window must be rejected");
        assert!(
            err.to_string().contains("valid_window"),
            "core_search={core}: error must name valid_window, got {err}"
        );
    }
}
