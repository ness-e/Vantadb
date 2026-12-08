//! Proof-of-write end-to-end flow (T10, FIND-976).
//!
//! One governed write path through every stage of the public promise: a
//! certified write emits a receipt that cites its WAL frame, verification
//! re-checks integrity and content, a rejection appends no WAL frame and
//! leaves no record, an unauthorized instruction is quarantined and can be
//! promoted or rejected, the audit trail chains hash-to-hash, and an
//! export/import roundtrip preserves the declared classification.
//!
//! Contract: `docs/dev/plans/2026-12-04-proof-of-write.md` §8.3. A stage that
//! stops citing evidence (a receipt without `wal`, a verification without
//! `content`, a quarantine without an actor) fails the test.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::path::Path;

use vantadb::admission::{RejectionCode, CONTENT_KIND_KEY, ORIGIN_KEY};
use vantadb::audit::{verify_merkle_trail, GENESIS_HASH};
use vantadb::config::{Config, MemoryGovernanceCfg};
use vantadb::sdk::{ContentKind, Embedded, MemoryInput, MemoryListOptions, MemorySearchRequest};
use vantadb::wal::WalReader;
use vantadb::Value;

/// Open a file-backed database with an explicit governance policy: one
/// external instruction origin, a 4096-byte payload ceiling and an explicit
/// audit path (§8.1 step 1). A single WAL shard keeps the frame census
/// readable from one file.
fn open_governed_db(dir: &Path) -> Embedded {
    Embedded::open_with_config(Config {
        storage_path: dir.to_string_lossy().into_owned(),
        audit_log_path: Some(dir.join("audit.jsonl")),
        wal_shards: 1,
        memory_governance: MemoryGovernanceCfg {
            instruction_origins: vec!["trusted:seed".to_string()],
            max_payload_bytes: Some(4096),
            ..Default::default()
        },
        ..Default::default()
    })
    .expect("open governed database")
}

/// A clean target database for the import half of the roundtrip: default
/// governance (fail-closed audit included), no external instruction origins.
fn open_clean_db(dir: &Path) -> Embedded {
    Embedded::open_with_config(Config {
        storage_path: dir.to_string_lossy().into_owned(),
        ..Default::default()
    })
    .expect("open clean database")
}

/// A writer-declared instruction: reserved metadata, never a struct field
/// (§4.1). `origin` is a declaration, not an identity (D1).
fn instruction_input(namespace: &str, key: &str, origin: &str, payload: &str) -> MemoryInput {
    let mut input = MemoryInput::new(namespace, key, payload);
    input.metadata.insert(
        CONTENT_KIND_KEY.to_string(),
        Value::String("instruction".to_string()),
    );
    input
        .metadata
        .insert(ORIGIN_KEY.to_string(), Value::String(origin.to_string()));
    input
}

fn listed_keys(db: &Embedded, namespace: &str, include_quarantined: bool) -> Vec<String> {
    let page = db
        .list(
            namespace,
            MemoryListOptions {
                include_quarantined,
                limit: 100,
                ..Default::default()
            },
        )
        .expect("list");
    page.records.into_iter().map(|r| r.key).collect()
}

fn searched_keys(
    db: &Embedded,
    namespace: &str,
    query: &str,
    include_quarantined: bool,
) -> Vec<String> {
    db.search_page(MemorySearchRequest {
        namespace: namespace.into(),
        text_query: Some(query.into()),
        top_k: 10,
        include_quarantined,
        ..Default::default()
    })
    .expect("search")
    .hits
    .into_iter()
    .map(|h| h.record.key)
    .collect()
}

/// Public equivalent of `WalCoordinator::total_records_written()` (that
/// counter is `pub(crate)`): the number of records readable in the live WAL
/// segments under `<storage_path>/data/`. Call after `flush()` so the
/// buffered tail is on disk; a rejected write must leave this unchanged.
fn wal_records(storage_path: &Path) -> u64 {
    let mut total = 0;
    for entry in std::fs::read_dir(storage_path.join("data")).expect("read wal dir") {
        let path = entry.expect("wal dir entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("wal") {
            continue;
        }
        let mut reader = WalReader::open(&path).expect("open wal segment");
        while reader.next_record().expect("read wal record").is_some() {
            total += 1;
        }
    }
    total
}

#[test]
fn proof_of_write_flow_covers_every_governed_stage_with_evidence() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_governed_db(dir.path());
    let audit_path = dir.path().join("audit.jsonl");

    // ── 1. Certified write → receipt citing the store and the WAL frame ──
    let mut content = MemoryInput::new("proof", "content-1", "certified content payload");
    content.vector = Some(vec![0.1, 0.2, 0.3]);
    let (record, receipt) = db.put_certified(content).expect("certified write");

    assert_eq!(receipt.namespace, "proof");
    assert_eq!(receipt.key, "content-1");
    assert_eq!(receipt.version, record.version);
    assert_eq!(receipt.status, "recorded");
    let store_surface = receipt
        .surfaces
        .iter()
        .find(|s| s.surface == "store")
        .expect("the receipt must cite the store surface");
    assert_eq!(store_surface.action, "written");
    assert!(!store_surface.evidence.is_empty());
    let wal_surface = receipt
        .surfaces
        .iter()
        .find(|s| s.surface == "wal")
        .expect("the receipt must cite the wal surface");
    assert_eq!(wal_surface.action, "frame-recorded");
    let marker = "record_hash=";
    let hash_start = wal_surface
        .evidence
        .find(marker)
        .expect("the wal evidence must cite the frame record_hash")
        + marker.len();
    let cited_frame = &wal_surface.evidence[hash_start..hash_start + 64];
    assert!(
        cited_frame
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "the cited frame hash must be 64 lowercase hex chars, got: {cited_frame}"
    );
    assert_ne!(
        cited_frame,
        "0".repeat(64),
        "genesis is not a written frame"
    );
    assert!(
        !receipt.out_of_scope.is_empty(),
        "declared limits are never silent"
    );

    // ── 2. Verification re-checks integrity and content ──────────────────
    let receipt_json = serde_json::to_string(&receipt).expect("serialize receipt");
    let verification = db
        .verify_write_receipt(&receipt_json)
        .expect("the receipt must verify against the live record");
    assert_eq!(verification.integrity, "ok");
    assert_eq!(verification.content, "match");
    assert_eq!(verification.version, record.version);
    assert!(
        verification
            .rechecked_surfaces
            .contains(&"store".to_string()),
        "verification must re-scan the store surface"
    );

    // ── 3. Invalid input → Validation, nothing persisted ────────────────
    let mut non_finite = MemoryInput::new("proof", "non-finite", "never committed");
    non_finite.vector = Some(vec![0.5, f32::NAN, 0.25]);
    let err = db
        .put_certified(non_finite)
        .expect_err("a non-finite vector must be rejected");
    assert!(
        matches!(err, vantadb::Error::Validation { .. }),
        "expected Validation, got {err:?}"
    );
    assert!(db.get("proof", "non-finite").expect("get").is_none());

    // ── 4. Policy rejection → no WAL frame, no record ───────────────────
    db.flush().expect("flush");
    let frames_before = wal_records(dir.path());
    assert!(
        frames_before > 0,
        "the WAL census must see the certified write's frame (never a vacuous 0 == 0)"
    );
    let oversized = MemoryInput::new("proof", "oversized", "x".repeat(4097));
    let err = db
        .put_certified(oversized)
        .expect_err("a payload over the declared limit must be rejected");
    match err {
        vantadb::Error::AdmissionRejected { code, .. } => {
            assert_eq!(code, RejectionCode::PayloadTooLarge);
            assert_eq!(code.as_str(), "payload_too_large");
        }
        other => panic!("expected AdmissionRejected(payload_too_large), got {other:?}"),
    }
    assert!(
        db.get("proof", "oversized").expect("get").is_none(),
        "a rejected write leaves no record"
    );
    db.flush().expect("flush");
    assert_eq!(
        wal_records(dir.path()),
        frames_before,
        "a rejected write must not append a WAL frame"
    );

    // ── 5. Unauthorized instruction → quarantine with actor ─────────────
    let quarantined = db
        .put(instruction_input(
            "proof",
            "instruction-1",
            "untrusted:web",
            "zebra instruction payload",
        ))
        .expect("a quarantine is a write, not an error");
    assert!(quarantined.quarantined_at_ms.is_some());
    assert_eq!(
        quarantined.quarantine_reason.as_deref(),
        Some("policy_match")
    );
    assert_eq!(
        quarantined.quarantined_by.as_deref(),
        Some("system:admission"),
        "a quarantine without its actor is not evidence"
    );
    assert!(quarantined.quarantine_review_due_ms.is_some());
    assert_eq!(quarantined.content_kind(), ContentKind::Instruction);
    assert_eq!(quarantined.origin(), Some("untrusted:web"));

    assert!(!listed_keys(&db, "proof", false).contains(&"instruction-1".to_string()));
    assert!(listed_keys(&db, "proof", true).contains(&"instruction-1".to_string()));
    assert!(searched_keys(&db, "proof", "zebra", false).is_empty());
    assert_eq!(
        searched_keys(&db, "proof", "zebra", true),
        vec!["instruction-1".to_string()]
    );

    // ── 6. Promote → active and visible, version unchanged ──────────────
    let promoted = db
        .quarantine_promote("proof", "instruction-1")
        .expect("promote");
    assert_eq!(promoted.quarantined_at_ms, None);
    assert_eq!(promoted.quarantine_reason, None);
    assert_eq!(promoted.quarantined_by, None);
    assert_eq!(promoted.version, quarantined.version);
    assert!(listed_keys(&db, "proof", false).contains(&"instruction-1".to_string()));

    // ── 7. Second unauthorized instruction → reject → absent ────────────
    db.put(instruction_input(
        "proof",
        "instruction-2",
        "untrusted:web",
        "second instruction payload",
    ))
    .expect("quarantine");
    assert!(db
        .quarantine_reject("proof", "instruction-2")
        .expect("reject"));
    assert!(db.get("proof", "instruction-2").expect("get").is_none());

    // ── 8. Export → import into a clean DB → classification preserved ───
    db.put(instruction_input(
        "export",
        "builtin-instruction",
        "vanta-memory:skills",
        "exported instruction payload",
    ))
    .expect("a built-in origin is authorized");
    let export_path = dir.path().join("proof-export.jsonl");
    let export_report = db
        .export_namespace(&export_path, "export", None)
        .expect("export");
    assert_eq!(export_report.records_exported, 1);

    let clean_dir = tempfile::tempdir().expect("clean tempdir");
    let clean = open_clean_db(clean_dir.path());
    let import_report = clean
        .import_file(&export_path, false)
        .expect("import into a clean database");
    assert_eq!(import_report.inserted, 1);
    assert_eq!(import_report.errors, 0);
    let imported = clean
        .get("export", "builtin-instruction")
        .expect("get")
        .expect("imported record");
    assert_eq!(imported.content_kind(), ContentKind::Instruction);
    assert_eq!(imported.origin(), Some("vanta-memory:skills"));
    assert!(
        imported.quarantined_at_ms.is_none(),
        "a built-in origin is authorized on import"
    );
    clean.close().expect("close clean database");

    // ── 9. Audit trail: every prev_entry_hash chains to the previous hash ─
    let audit = std::fs::read_to_string(&audit_path).expect("read audit log");
    let lines: Vec<&str> = audit.lines().filter(|l| !l.trim().is_empty()).collect();
    assert!(
        !lines.is_empty(),
        "the governed surface must journal writes"
    );
    let mut previous = GENESIS_HASH.to_string();
    let mut ops = Vec::new();
    let mut accepted_keys = Vec::new();
    for line in &lines {
        let entry: serde_json::Value = serde_json::from_str(line).expect("audit line is JSON");
        assert_eq!(
            entry["prev_entry_hash"].as_str().unwrap_or_default(),
            previous,
            "prev_entry_hash must chain to the previous entry_hash"
        );
        let entry_hash = entry["entry_hash"].as_str().expect("entry_hash");
        assert_eq!(entry_hash.len(), 64, "entry_hash is a sha256 hex digest");
        previous = entry_hash.to_string();
        ops.push(entry["op"].as_str().unwrap_or_default().to_string());
        if entry["outcome"].as_str() == Some("accepted") {
            accepted_keys.push(entry["key"].as_str().unwrap_or_default().to_string());
        }
    }
    assert!(accepted_keys.contains(&"content-1".to_string()));
    assert!(
        !accepted_keys.contains(&"oversized".to_string()),
        "a rejected write is never journaled as accepted"
    );
    assert!(
        ops.contains(&"quarantine_enter".to_string()),
        "ops: {ops:?}"
    );
    assert!(
        ops.contains(&"quarantine_promote".to_string()),
        "ops: {ops:?}"
    );
    assert!(
        ops.contains(&"quarantine_reject".to_string()),
        "ops: {ops:?}"
    );
    let merkle = verify_merkle_trail(&audit_path).expect("the audit trail must verify");
    assert_eq!(merkle.events_verified, lines.len());
    assert_eq!(merkle.head_hash, previous);

    db.close().expect("close governed database");
}
