// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! MEMG-26: semantic event log boundary tests.
//!
//! (a) a persisted L1 write emits one `MemoryCaptured` event with a stable,
//! content-addressed id and `ns:key` refs; (b) a `Hard`/`Certified` forget
//! purges the events that cite erased ids (and attests their bytes when
//! certified) while `Soft` keeps them (the record still exists).

use vantadb::config::Config;
use vantadb::sdk::{Embedded, ForgetMode};
use vantadb::storage::BackendKind;

use vanta_memory::core::abstractions::{
    DedupAction, DedupDecision, ExtractedMemory, MemoryRecord, MemoryType,
};
use vanta_memory::core::memory_event_log::{
    query_session, try_record, MemoryEvent, MemoryEventType,
};
use vanta_memory::core::record::cascade_forget::forget;
use vanta_memory::core::record::l1_reader::l1_namespace;
use vanta_memory::core::record::write_memory;

fn test_db() -> Embedded {
    Embedded::open_with_config(Config {
        backend_kind: BackendKind::InMemory,
        read_only: false,
        ..Config::default()
    })
    .expect("open in-memory db")
}

fn memory(content: &str) -> ExtractedMemory {
    ExtractedMemory {
        content: content.to_string(),
        memory_type: MemoryType::Episodic,
        priority: 80,
        scene_name: "general".to_string(),
        source_message_ids: vec![],
        metadata: serde_json::Value::Null,
    }
}

fn store_decision() -> DedupDecision {
    DedupDecision {
        record_id: String::new(),
        action: DedupAction::Store,
        target_ids: vec![],
        contradicts: vec![],
        merged_content: None,
        merged_type: None,
        merged_priority: None,
        merged_timestamps: None,
    }
}

fn write(db: &Embedded, session: &str, content: &str) -> MemoryRecord {
    write_memory(
        db,
        session,
        session,
        &memory(content),
        &store_decision(),
        1_000,
        0,
        None,
    )
    .expect("write")
    .expect("stored")
}

/// (a): a persisted L1 write leaves one capturable event citing the record.
#[test]
fn l1_write_emits_captured_event_with_stable_id() {
    let db = test_db();
    let record = write(&db, "sess-evt", "user likes rust");

    let events = query_session(&db, "sess-evt", Some(MemoryEventType::Captured)).expect("query");
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.session, "sess-evt");
    assert_eq!(event.source, l1_namespace("sess-evt"));
    assert!(event
        .output_refs
        .contains(&format!("{}:{}", l1_namespace("sess-evt"), record.id)));
    assert!(event.event_id().starts_with("evt-"));

    // The id is identity, not storage: recomputing from the wire yields the same.
    let reparsed = MemoryEvent::from_line(&event.to_line().expect("line")).expect("reparse");
    assert_eq!(reparsed.event_id(), event.event_id());
}

/// (b): a Hard forget removes the events that cite the erased record and keeps
/// the ones that do not.
#[test]
fn hard_forget_purges_events_of_erased_records_only() {
    let db = test_db();
    let doomed = write(&db, "sess-gdpr", "secret of the doomed record");
    let mut survivor = MemoryEvent::captured("sess-gdpr", "l1/sess-gdpr", "survivor-1");
    survivor.timestamp_ms = 5;
    try_record(&db, &survivor).expect("record survivor event");
    assert_eq!(
        query_session(&db, "sess-gdpr", None).expect("query").len(),
        2
    );

    let receipt = forget(&db, "sess-gdpr", doomed.id.clone(), ForgetMode::Hard).expect("forget");
    assert_eq!(receipt.status, "erased");
    assert!(
        receipt.details.iter().any(|d| d.layer == "EVLOG"),
        "the receipt must trace the event purge: {:?}",
        receipt.details
    );

    let events = query_session(&db, "sess-gdpr", None).expect("query");
    assert_eq!(events.len(), 1, "only the surviving record's event remains");
    assert!(events[0]
        .output_refs
        .iter()
        .any(|r| r.ends_with("survivor-1")));
    assert!(events
        .iter()
        .all(|e| !e.output_refs.iter().any(|r| r.ends_with(&doomed.id))));
}

/// (b): a Certified forget folds the event keys into the single byte rewrite
/// and attests them.
#[test]
fn certified_forget_attests_the_event_bytes_too() {
    let db = test_db();
    let doomed = write(&db, "sess-cert", "certified secret");

    let receipt =
        forget(&db, "sess-cert", doomed.id.clone(), ForgetMode::Certified).expect("forget");
    assert_eq!(receipt.status, "erased");
    assert_eq!(
        receipt.certificates.len(),
        2,
        "the L1 record and its event are attested in the single rewrite"
    );
    assert!(receipt.details.iter().any(|d| d.layer == "EVLOG"));
    assert!(query_session(&db, "sess-cert", None)
        .expect("query")
        .is_empty());
}

/// (b) negative: Soft forget keeps the events — the record still exists as an
/// invalidated tombstone, so its refs are not dangling.
#[test]
fn soft_forget_keeps_events_because_the_record_still_exists() {
    let db = test_db();
    let doomed = write(&db, "sess-soft", "soft secret");

    let receipt = forget(&db, "sess-soft", doomed.id.clone(), ForgetMode::Soft).expect("forget");
    assert_eq!(receipt.status, "soft_invalidated");
    assert_eq!(
        query_session(&db, "sess-soft", None).expect("query").len(),
        1
    );
}
