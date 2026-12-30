// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! MEMG-17 (pieza a) — rollback semántico de L1 a una versión retenida.
//! In-memory store, sin LLM.
//!
//! What could break: la línea de tiempo (el rollback debe ser una versión
//! NUEVA, nunca un overwrite que borre historia), la semántica declarada
//! (supersession restaurada verbatim, bookkeeping avanzado), y los errores
//! de record/versión/registro borrado (NotFound, nunca fabricación).

use vanta_memory::core::abstractions::{MemoryRecord, MemoryType};
use vanta_memory::core::record::l1_reader::{l1_namespace, read_record, read_record_versions};
use vanta_memory::core::record::rollback::rollback_record;
use vanta_memory::core::record::L1Error;
use vanta_memory::utils::backup::{create_snapshot, rollback_snapshot};
use vantadb::config::Config;
use vantadb::error::Error;
use vantadb::sdk::Embedded;
use vantadb::storage::BackendKind;

fn db() -> Embedded {
    Embedded::open_with_config(Config {
        backend_kind: vantadb::storage::BackendKind::InMemory,
        ..Config::default()
    })
    .expect("open in-memory db")
}

fn record(id: &str, content: &str, version: u32) -> MemoryRecord {
    MemoryRecord {
        id: id.into(),
        content: content.into(),
        memory_type: MemoryType::Persona,
        priority: 80,
        scene_name: "ui-setup".into(),
        source_message_ids: vec![],
        metadata: serde_json::Value::Null,
        timestamps: vec![],
        created_at: "2026-08-20T10:00:00Z".into(),
        updated_at: "2026-08-20T10:00:00Z".into(),
        version,
        session_key: "sess-1".into(),
        session_id: "".into(),
        task_id: None,
        team_id: None,
        user_id: None,
        agent_id: None,
        vector: None,
        heat: 0,
        superseded_by: None,
    }
}

/// Persist an L1 record exactly as `read_record` expects it.
fn put_l1(db: &Embedded, record: &MemoryRecord) {
    use vantadb::sdk::{MemoryInput, MemoryMetadata};
    db.put(MemoryInput {
        namespace: l1_namespace(&record.session_key),
        key: record.id.clone(),
        payload: serde_json::to_string(record).unwrap(),
        metadata: MemoryMetadata::new(),
        vector: None,
        sparse_vector: None,
        ttl_ms: None,
        ..Default::default()
    })
    .expect("put l1 record");
}

const NOW_MS: u64 = 1_700_000_000_000;

#[test]
fn rollback_restores_target_content_as_new_version_with_lineage() {
    let db = db();
    put_l1(&db, &record("m1", "content A", 1));
    let mut v2 = record("m1", "content B", 2);
    v2.updated_at = "2026-08-21T10:00:00Z".into();
    put_l1(&db, &v2);
    let mut v3 = record("m1", "content C", 3);
    v3.updated_at = "2026-08-22T10:00:00Z".into();
    put_l1(&db, &v3);

    let report = rollback_record(&db, "sess-1", "m1", 1, NOW_MS).expect("rollback to v1 succeeds");

    assert_eq!(report.record_id, "m1");
    assert_eq!(report.session_key, "sess-1");
    assert_eq!(report.from_version, 3, "live tip was v3");
    assert_eq!(report.to_version, 1, "target requested was v1");
    assert_eq!(report.new_version, 4, "rollback appends core version v4");
    assert!(
        !report.out_of_scope.is_empty(),
        "declared scope never silent"
    );

    // The store delta the rollback produced: content went C -> A.
    let content = report
        .changes
        .iter()
        .find(|c| c.field == "content")
        .expect("content is part of the reverted delta");
    assert_eq!(content.before, serde_json::json!("content C"));
    assert_eq!(content.after, serde_json::json!("content A"));

    // Live record now reads as the target payload.
    let live = read_record(&db, "sess-1", "m1")
        .expect("read live")
        .expect("live present");
    assert_eq!(live.content, "content A");

    // Lineage is append-only: 4 retained versions, ascending, v4 = restored.
    let versions = read_record_versions(&db, "sess-1", "m1").expect("history");
    assert_eq!(
        versions.iter().map(|v| v.version).collect::<Vec<_>>(),
        vec![1, 2, 3, 4],
        "rollback is itself a new version; nothing is rewritten or dropped"
    );
    assert_eq!(versions[3].record.content, "content A");
    assert_eq!(
        versions[3].record.version, 4,
        "memory-level version advances from the live tip (3 -> 4)"
    );
}

#[test]
fn rollback_missing_version_is_not_found() {
    let db = db();
    put_l1(&db, &record("m1", "content A", 1));

    match rollback_record(&db, "sess-1", "m1", 99, NOW_MS) {
        Err(L1Error::Vanta(Error::NotFound { .. })) => {}
        other => panic!("expected NotFound for v99, got {other:?}"),
    }
}

#[test]
fn rollback_missing_record_is_not_found() {
    let db = db();

    match rollback_record(&db, "sess-1", "nope", 1, NOW_MS) {
        Err(L1Error::Vanta(Error::NotFound { .. })) => {}
        other => panic!("expected NotFound for missing record, got {other:?}"),
    }
}

#[test]
fn rollback_deleted_record_is_not_found() {
    let db = db();
    put_l1(&db, &record("m1", "content A", 1));
    put_l1(&db, &record("m1", "content B", 2));
    // Delete purges the retained version history: the record is not
    // resurrectable from versions (legacy snapshot restore is data-only).
    db.delete(&l1_namespace("sess-1"), "m1").expect("delete");

    match rollback_record(&db, "sess-1", "m1", 1, NOW_MS) {
        Err(L1Error::Vanta(Error::NotFound { .. })) => {}
        other => panic!("expected NotFound for deleted record, got {other:?}"),
    }
}

#[test]
fn rollback_to_superseded_target_declares_supersession() {
    let db = db();
    put_l1(&db, &record("m1", "content A", 1));
    let mut v2 = record("m1", "content A", 2);
    v2.superseded_by = Some("m9".into());
    put_l1(&db, &v2);
    let mut v3 = record("m1", "content corrected", 3);
    v3.updated_at = "2026-08-23T10:00:00Z".into();
    put_l1(&db, &v3);

    let report = rollback_record(&db, "sess-1", "m1", 2, NOW_MS).expect("rollback to v2");

    let live = read_record(&db, "sess-1", "m1")
        .expect("read live")
        .expect("live present");
    assert_eq!(
        live.superseded_by.as_deref(),
        Some("m9"),
        "target payload restored verbatim, supersession pointer included"
    );
    assert!(
        report
            .out_of_scope
            .iter()
            .any(|s| s.contains("superseded_by")),
        "the supersession caveat is declared, not silent: {:?}",
        report.out_of_scope
    );
}

// ---------------------------------------------------------------------------
// Step 3 (FIND-302) — the rollback report is a verifiable receipt:
// sha256 self-hash + a live re-scan of the version it attests.
// ---------------------------------------------------------------------------

use sha2::Digest;
use vanta_memory::core::record::rollback::verify_rollback_report;
use vanta_memory::core::record::RollbackReport;

/// Recompute the report self-hash exactly as the producer does (canonical body
/// with `integrity.sha256` emptied) — the "attacker also fixed the hash"
/// scenario for the schema/re-scan tests.
fn rehash(report: &mut RollbackReport) {
    report.integrity.sha256.clear();
    let digest = sha2::Sha256::digest(serde_json::to_vec(report).unwrap());
    report.integrity.sha256 = digest.iter().map(|b| format!("{b:02x}")).collect();
}

fn rollback_report(db: &Embedded) -> RollbackReport {
    put_l1(db, &record("m1", "content A", 1));
    put_l1(db, &record("m1", "content B", 2));
    rollback_record(db, "sess-1", "m1", 1, NOW_MS).expect("rollback to v1")
}

#[test]
fn rollback_report_verifies_against_live_state() {
    let db = db();
    let report = rollback_report(&db);
    assert_eq!(report.restored_sha256.len(), 64, "64-hex payload digest");
    assert!(
        !report.integrity.sha256.is_empty(),
        "the report is finalized with its integrity hash"
    );

    let json = serde_json::to_string(&report).expect("serialize report");
    let verdict = verify_rollback_report(&db, &json).expect("verify");

    assert_eq!(verdict.integrity, "ok");
    assert_eq!(verdict.record_id, "m1");
    assert_eq!(verdict.session_key, "sess-1");
    assert_eq!(verdict.new_version, report.new_version);
    assert_eq!(verdict.live_status, "live");
    for surface in ["version", "version_history", "live_record"] {
        assert!(
            verdict.rechecked_surfaces.contains(&surface.to_string()),
            "surface {surface} re-checked: {:?}",
            verdict.rechecked_surfaces
        );
    }

    // Append-only: a later write supersedes the attested version but the
    // report still verifies (it attests what it wrote, not the live tip).
    put_l1(&db, &record("m1", "content C", 3));
    let after = verify_rollback_report(&db, &json).expect("verify after a newer write");
    assert_eq!(after.live_status, "superseded");
}

#[test]
fn rollback_report_integrity_detects_edits() {
    let db = db();
    let report = rollback_report(&db);
    let json = serde_json::to_string(&report)
        .unwrap()
        .replace("\"from_version\":2", "\"from_version\":9");

    match verify_rollback_report(&db, &json) {
        Err(L1Error::ReportInvalid(msg)) => {
            assert!(msg.contains("integrity"), "integrity rejection: {msg}")
        }
        other => panic!("expected integrity rejection, got {other:?}"),
    }
}

#[test]
fn rollback_report_rejects_schema_even_with_recomputed_hash() {
    let db = db();
    let mut report = rollback_report(&db);
    // Drop the declared limits and recompute the self-hash: the schema check
    // must still reject (not claim-driven).
    report.out_of_scope.clear();
    rehash(&mut report);
    let json = serde_json::to_string(&report).unwrap();

    match verify_rollback_report(&db, &json) {
        Err(L1Error::ReportInvalid(msg)) => {
            assert!(msg.contains("declared limits"), "schema rejection: {msg}")
        }
        other => panic!("expected schema rejection, got {other:?}"),
    }
}

#[test]
fn rollback_report_rescan_detects_a_rewritten_digest() {
    let db = db();
    let mut report = rollback_report(&db);
    // A valid self-hash over a digest that does not match the stored version:
    // only the live re-scan can catch this.
    report.restored_sha256 = "00".repeat(32);
    rehash(&mut report);
    let json = serde_json::to_string(&report).unwrap();

    match verify_rollback_report(&db, &json) {
        Err(L1Error::ReportInvalid(msg)) => {
            assert!(msg.contains("digest"), "re-scan rejection: {msg}")
        }
        other => panic!("expected re-scan rejection, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Step 2 — snapshot rollback declaration (Fjall + tempdir, FIND-287 pinned).
// ---------------------------------------------------------------------------

fn fjall_config(storage_path: &str) -> Config {
    Config {
        storage_path: storage_path.to_string(),
        backend_kind: BackendKind::Fjall,
        ..Config::default()
    }
}

fn snapshot_rollback_scope(legacy: bool) {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("db").to_string_lossy().to_string();
    let config = fjall_config(&db_path);

    {
        let db = Embedded::open_with_config(config.clone()).expect("open fjall");
        put_l1(&db, &record("m1", "alpha", 1));
        put_l1(&db, &record("m2", "beta", 1));
        let snapshot = create_snapshot(&db, "snap-rb").expect("create snapshot");
        if legacy {
            std::fs::remove_file(snapshot.path.join("backend.manifest"))
                .expect("remove manifest for legacy snapshot");
            std::fs::remove_file(snapshot.path.join("snapshot.format"))
                .expect("remove format marker for legacy snapshot");
        }

        // Post-snapshot mutations: an addition and a delete (both directions
        // of the FIND-287 gap are pinned below through the new surface).
        put_l1(&db, &record("m3", "gamma", 1));
        db.delete(&l1_namespace("sess-1"), "m1").expect("delete m1");
        db.close().expect("close before rollback");
    }

    let (db, report) = rollback_snapshot(config, "snap-rb").expect("rollback snapshot");

    assert_eq!(report.snapshot, "snap-rb");
    assert!(
        report.reverted.iter().any(|s| s.contains("data/")),
        "reverted declares the data-dir swap: {:?}",
        report.reverted
    );
    if legacy {
        assert!(report.not_reverted.iter().any(|s| s.contains("FIND-287")));
    } else {
        assert!(report.reverted.iter().any(|s| s.contains("backend")));
        assert!(!report.not_reverted.iter().any(|s| s.contains("FIND-287")));
    }
    assert!(
        !report.caveats.is_empty(),
        "flow caveats declared, never silent"
    );

    // Legacy FIND-287 behavior retains the delete; the full format restores
    // the backend and therefore the deleted record as well.
    let mut contents: Vec<String> = vanta_memory::core::record::read_session_records(&db, "sess-1")
        .expect("read session")
        .into_iter()
        .map(|r| r.content)
        .collect();
    contents.sort();
    assert_eq!(
        contents,
        if legacy {
            vec!["beta".to_string()]
        } else {
            vec!["alpha".to_string(), "beta".to_string()]
        },
        "rollback must match the scope declared in its report"
    );
    db.close().expect("close after rollback");
}

#[test]
fn snapshot_rollback_declares_full_scope() {
    snapshot_rollback_scope(false);
}

#[test]
fn snapshot_rollback_declares_data_only_scope() {
    snapshot_rollback_scope(true);
}

#[test]
fn snapshot_rollback_missing_is_not_found() {
    let dir = tempfile::tempdir().expect("tempdir");
    let config = fjall_config(&dir.path().join("db").to_string_lossy());

    match rollback_snapshot(config, "nope") {
        Err(Error::NotFound { .. }) => {}
        other => panic!("expected NotFound for missing snapshot, got {other:?}"),
    }
}
