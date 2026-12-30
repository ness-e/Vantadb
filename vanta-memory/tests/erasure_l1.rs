// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! FIND-302 e2e: `write_memory` with a declared erasure scope seals the L1
//! payload under the scope's DEK, and `erase_scope` makes the memory
//! unreadable (recall/read empty) without touching the stored bytes.
//!
//! What could break: that the payload is stored in clear (seal not wired), that
//! the reader returns ciphertext instead of the plaintext, that erasure is
//! confused with tampering, and that a non-erased record stops being readable.
//!
//! **One test per binary on purpose:** it exports `VANTADB_ENCRYPTION_KEY` into
//! the process environment, which `Config::default` also reads.
#![cfg(feature = "erasure")]

use vanta_memory::core::abstractions::{DedupAction, DedupDecision, ExtractedMemory, MemoryType};
use vanta_memory::core::record::cascade_forget::forget;
use vanta_memory::core::record::l1_reader::{
    l1_namespace, read_record, read_record_versions, read_session_records,
    ERASURE_SCOPE_METADATA_KEY,
};
use vanta_memory::core::record::write_memory;
use vanta_memory::utils::erasure::{create_scope, erase_scope, verify_erasure_receipt};
use vantadb::config::Config;
use vantadb::crypto::Cipher;
use vantadb::sdk::{Embedded, ForgetMode};
use vantadb::storage::BackendKind;

const SESSION: &str = "sess-erasure-e2e";
const SCOPE: &str = "agent-e2e";
/// 32-byte master key as hex (`Cipher::from_env` accepts it).
const MASTER_KEY_HEX: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const SSN: &str = "999-00-1234";

fn store() -> ExtractedMemory {
    ExtractedMemory {
        content: format!("patient SSN {SSN}, acute pancreatitis"),
        memory_type: MemoryType::Episodic,
        priority: 90,
        source_message_ids: vec![],
        scene_name: "intake".into(),
        metadata: serde_json::json!({ ERASURE_SCOPE_METADATA_KEY: SCOPE }),
    }
}

fn decision(id: &str) -> DedupDecision {
    DedupDecision {
        record_id: id.into(),
        action: DedupAction::Store,
        target_ids: vec![],
        contradicts: vec![],
        merged_content: None,
        merged_type: None,
        merged_priority: None,
        merged_timestamps: None,
    }
}

#[test]
fn sealed_l1_payload_reads_back_then_erasure_makes_it_empty() {
    // Open the store BEFORE exporting the master key: this test is about the
    // erasure master, not at-rest DB encryption (`Config::default` reads the
    // same env var).
    let db = Embedded::open_with_config(Config {
        backend_kind: BackendKind::InMemory,
        ..Config::default()
    })
    .expect("open in-memory db");
    std::env::set_var("VANTADB_ENCRYPTION_KEY", MASTER_KEY_HEX);
    let master = Cipher::from_env().expect("master key from env");
    create_scope(&db, &master, SCOPE).expect("create erasure scope");

    // ── write: the payload is sealed under the scope's DEK ─────────────────
    let written = write_memory(
        &db,
        SESSION,
        SESSION,
        &store(),
        &decision("ep_sealed"),
        1_700_000_000_000,
        0,
        None,
    )
    .expect("write sealed memory")
    .expect("store persists a record");
    assert_eq!(
        written.content,
        format!("patient SSN {SSN}, acute pancreatitis")
    );

    let raw = db
        .get(&l1_namespace(SESSION), "ep_sealed")
        .expect("raw get")
        .expect("raw record exists");
    assert!(
        !raw.payload.contains(SSN),
        "the stored payload must not contain the plaintext: {}",
        raw.payload
    );
    assert!(
        raw.payload.contains("vanta_sealed_payload"),
        "stored payload is the sealed envelope: {}",
        raw.payload
    );
    assert_eq!(
        raw.metadata.get(ERASURE_SCOPE_METADATA_KEY),
        Some(&vantadb::sdk::Value::String(SCOPE.into())),
        "the per-record scope travels in metadata"
    );

    // ── read: the l1_reader surface opens it back to the plaintext ─────────
    let records = read_session_records(&db, SESSION).expect("read session");
    assert_eq!(records.len(), 1, "one readable record");
    assert!(records[0].content.contains(SSN));
    assert!(read_record(&db, SESSION, "ep_sealed")
        .expect("read record")
        .is_some());
    assert_eq!(
        read_record_versions(&db, SESSION, "ep_sealed")
            .expect("versions")
            .len(),
        1
    );

    // ── erase: the DEK is destroyed, the memory becomes unreadable ─────────
    let receipt = erase_scope(&db, SCOPE, "gdpr art.17").expect("erase scope");
    assert_eq!(receipt.status, "erased");
    assert_eq!(receipt.scope, SCOPE);
    let receipt_json = serde_json::to_string(&receipt).expect("receipt json");
    verify_erasure_receipt(&db, &receipt_json).expect("receipt verifies against live state");

    assert!(
        read_session_records(&db, SESSION)
            .expect("read after erase")
            .is_empty(),
        "recall/read is empty after erasure"
    );
    assert!(read_record(&db, SESSION, "ep_sealed")
        .expect("read after erase")
        .is_none());
    assert!(
        read_record_versions(&db, SESSION, "ep_sealed")
            .expect("versions after erase")
            .is_empty(),
        "retained versions are unreadable too"
    );

    // ── certified cascade: the receipt attests the real scope of a sealed
    //    record (FIND-302 O4) ───────────────────────────────────────────────
    create_scope(&db, &master, "agent-cascade").expect("cascade scope");
    let mut cascade_memory = store();
    cascade_memory.metadata = serde_json::json!({ ERASURE_SCOPE_METADATA_KEY: "agent-cascade" });
    let cascade_written = write_memory(
        &db,
        "sess-cascade",
        "sess-cascade",
        &cascade_memory,
        &decision("ep_cascade"),
        1_700_000_000_002,
        0,
        None,
    )
    .expect("write cascade memory")
    .expect("stored");
    let cascade_receipt = forget(
        &db,
        "sess-cascade",
        &cascade_written.id,
        ForgetMode::Certified,
    )
    .expect("certified cascade forget");
    assert_eq!(
        cascade_receipt.erasure_receipts.len(),
        1,
        "one receipt for the one real scope"
    );
    assert_eq!(cascade_receipt.erasure_receipts[0].scope, "agent-cascade");
    assert_eq!(cascade_receipt.erasure_receipts[0].status, "erased");

    // ── tamper is NOT erasure: it errors instead of reading as absent ───────
    create_scope(&db, &master, "agent-tamper").expect("second scope");
    let mut tampered = store();
    tampered.metadata = serde_json::json!({ ERASURE_SCOPE_METADATA_KEY: "agent-tamper" });
    write_memory(
        &db,
        SESSION,
        SESSION,
        &tampered,
        &decision("ep_tampered"),
        1_700_000_000_001,
        0,
        None,
    )
    .expect("write second sealed memory")
    .expect("stored");
    let raw = db
        .get(&l1_namespace(SESSION), "ep_tampered")
        .expect("raw get")
        .expect("raw record");
    let mut envelope: serde_json::Value = serde_json::from_str(&raw.payload).expect("envelope");
    let blob = envelope["blob"].as_str().expect("blob").to_string();
    let mut flipped = blob.clone();
    // Flip the last hex digit: the AEAD tag must reject it.
    let last = flipped.pop().expect("non-empty blob");
    let digit = last.to_digit(16).expect("hex");
    flipped.push(char::from_digit((digit ^ 0xF) & 0xF, 16).expect("hex digit"));
    envelope["blob"] = serde_json::Value::String(flipped);
    db.put(vantadb::sdk::MemoryInput {
        namespace: l1_namespace(SESSION),
        key: "ep_tampered".into(),
        payload: serde_json::to_string(&envelope).expect("serialize"),
        metadata: raw.metadata,
        ..Default::default()
    })
    .expect("overwrite tampered payload");

    assert!(
        read_record(&db, SESSION, "ep_tampered").is_err(),
        "a tampered envelope is an error, never read as erased"
    );
}
