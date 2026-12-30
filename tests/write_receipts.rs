//! VER-10: write receipts — certified write E2E (receipt + verification).
//!
//! Contract (plan Task 59): the declared write path (`put`) can emit a
//! verifiable receipt with a reference to the VER-01 chained WAL (equivalent
//! evidence: chain reference + content binding + live re-scan), verification
//! re-checks schema → sha256 integrity → live record, and an edited receipt or
//! altered content is detected. Opt-in: plain `put` pays nothing.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use vantadb::config::Config;
use vantadb::sdk::{Embedded, MemoryInput, MemoryMetadata};
use vantadb::Value;

fn open_temp_db(dir: &tempfile::TempDir) -> Embedded {
    let config = Config {
        storage_path: dir.path().to_string_lossy().to_string(),
        read_only: false,
        ..Default::default()
    };
    Embedded::open_with_config(config).expect("open embedded")
}

fn write_input(namespace: &str, key: &str) -> MemoryInput {
    let mut metadata = MemoryMetadata::new();
    metadata.insert("stage".to_string(), Value::Int(3));
    metadata.insert("color".to_string(), Value::String("blue".to_string()));
    MemoryInput {
        namespace: namespace.to_string(),
        key: key.to_string(),
        payload: "certified write payload".to_string(),
        metadata,
        vector: Some(vec![0.1, 0.2, 0.3]),
        ..Default::default()
    }
}

#[test]
fn put_certified_emits_verifiable_receipt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);

    let (record, receipt) = db
        .put_certified(write_input("write", "alpha"))
        .expect("put_certified");

    // ── Receipt shape (mirrors the VER-02 certificate contract) ──
    assert_eq!(receipt.schema_version, 1);
    assert_eq!(receipt.namespace, "write");
    assert_eq!(receipt.key, "alpha");
    assert_eq!(receipt.node_id, record.node_id.to_string());
    assert_eq!(receipt.version, record.version);
    assert_eq!(receipt.status, "recorded");
    assert_eq!(receipt.surfaces.len(), 2, "store + wal exactly once");
    for surface in &receipt.surfaces {
        assert_eq!(
            surface.residues, 0,
            "surface '{}' must report 0 residues: {surface:?}",
            surface.surface
        );
        assert!(
            !surface.evidence.is_empty(),
            "surface '{}' must carry evidence",
            surface.surface
        );
    }
    assert!(receipt
        .surfaces
        .iter()
        .any(|s| s.surface == "store" && s.action == "written"));
    assert!(receipt
        .surfaces
        .iter()
        .any(|s| s.surface == "wal" && s.action == "frame-recorded"));
    // VER-01 chain is referenced (same builder as the purge certificate).
    assert!(receipt.chain.chained);
    assert_eq!(receipt.chain.format_version, 3);
    assert!(receipt.chain.verify_command.contains("verify"));
    // Declared limits are never silent.
    assert!(!receipt.out_of_scope.is_empty());
    // Content binding + self-integrity.
    assert_eq!(receipt.content.algorithm, "sha256");
    assert_eq!(receipt.content.sha256.len(), 64, "hex SHA-256");
    assert!(receipt
        .content
        .sha256
        .chars()
        .all(|c| c.is_ascii_hexdigit()));
    assert_eq!(receipt.integrity.algorithm, "sha256");
    assert_eq!(receipt.integrity.sha256.len(), 64, "hex SHA-256");

    // ── The receipt is verifiable (JSON is the SDK surface) ──
    let json = serde_json::to_string(&receipt).expect("serialize receipt");
    let verification = db
        .verify_write_receipt(&json)
        .expect("receipt must verify against the live record");
    assert_eq!(verification.schema_version, 1);
    assert_eq!(verification.namespace, "write");
    assert_eq!(verification.key, "alpha");
    assert_eq!(verification.version, record.version);
    assert_eq!(verification.status, "recorded");
    assert_eq!(verification.integrity, "ok");
    assert_eq!(verification.content, "match");
    assert!(
        verification
            .rechecked_surfaces
            .contains(&"store".to_string()),
        "store must be part of the re-scan"
    );

    db.close().expect("close");
}

#[test]
fn write_receipt_verifies_after_flush_and_reopen() {
    let dir = tempfile::tempdir().expect("tempdir");

    let json = {
        let db = open_temp_db(&dir);
        let (_record, receipt) = db
            .put_certified(write_input("write", "beta"))
            .expect("put_certified");
        db.flush().expect("flush");
        db.close().expect("close");
        serde_json::to_string(&receipt).expect("serialize receipt")
    };

    // A fresh handle over the same on-disk state must verify the receipt:
    // the record was persisted before the issuing process exited.
    let db = open_temp_db(&dir);
    let verification = db
        .verify_write_receipt(&json)
        .expect("receipt must verify after reopen");
    assert_eq!(verification.content, "match");
    assert_eq!(verification.version, 1);
    db.close().expect("close");
}

#[test]
fn verify_rejects_tampered_receipt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);
    let (_record, receipt) = db
        .put_certified(write_input("write", "gamma"))
        .expect("put_certified");

    // Tamper: flip the attested version (the integrity hash must catch it).
    let mut tampered = serde_json::to_value(&receipt).expect("to value");
    tampered["version"] = serde_json::json!(99);
    let err = db
        .verify_write_receipt(&tampered.to_string())
        .expect_err("tampered receipt must NOT verify");
    assert!(
        err.to_string().contains("integrity"),
        "error must name the integrity failure, got: {err}"
    );

    // Tamper: change the attested node id.
    let mut tampered_id = serde_json::to_value(&receipt).expect("to value");
    tampered_id["node_id"] = serde_json::json!("1");
    assert!(db.verify_write_receipt(&tampered_id.to_string()).is_err());

    db.close().expect("close");
}

#[test]
fn verify_detects_content_change_after_receipt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);
    let (_record, receipt) = db
        .put_certified(write_input("write", "delta"))
        .expect("put_certified");
    let json = serde_json::to_string(&receipt).expect("serialize");

    // The record is re-written with a different payload after emission →
    // the content binding (payload + version) no longer matches.
    let mut altered = write_input("write", "delta");
    altered.payload = "tampered payload".to_string();
    db.put(altered).expect("re-put with altered payload");

    let err = db
        .verify_write_receipt(&json)
        .expect_err("stale receipt must NOT verify once content changes");
    assert!(
        err.to_string().contains("content"),
        "error must name the content mismatch, got: {err}"
    );

    db.close().expect("close");
}

#[test]
fn verify_fails_when_record_deleted_after_receipt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);
    let (_record, receipt) = db
        .put_certified(write_input("write", "epsilon"))
        .expect("put_certified");
    let json = serde_json::to_string(&receipt).expect("serialize");

    db.delete("write", "epsilon").expect("delete");

    let err = db
        .verify_write_receipt(&json)
        .expect_err("receipt must NOT verify once the record is gone");
    assert!(
        err.to_string().contains("present"),
        "error must report the absent record, got: {err}"
    );

    db.close().expect("close");
}

/// H-1-style evasion (mirrors the VER-02 claimless test): a receipt with the
/// surface claims dropped and the integrity hash **recomputed** must still be
/// rejected — verification is not claim-driven.
#[test]
fn verify_rejects_claimless_receipt_even_with_recomputed_hash() {
    use sha2::{Digest, Sha256};

    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);
    let (_record, receipt) = db
        .put_certified(write_input("write", "zeta"))
        .expect("put_certified");

    // Craft the evasion: drop every surface claim and recompute the integrity
    // hash exactly like the producer would (canonical body, empty hash field).
    let mut claimless = receipt.clone();
    claimless.surfaces.clear();
    claimless.integrity.sha256.clear();
    let canonical = serde_json::to_vec(&claimless).expect("canonical bytes");
    let digest = Sha256::digest(&canonical);
    claimless.integrity.sha256 = digest.iter().map(|b| format!("{b:02x}")).collect();

    let err = db
        .verify_write_receipt(&serde_json::to_string(&claimless).expect("serialize"))
        .expect_err("claimless receipt must NOT verify, even with a valid hash");
    assert!(
        err.to_string().contains("surface"),
        "rejection must name the surface inventory, got: {err}"
    );

    // The pristine receipt still verifies (verification must not mutate).
    db.verify_write_receipt(&serde_json::to_string(&receipt).expect("serialize"))
        .expect("pristine receipt must still verify");

    db.close().expect("close");
}

#[test]
fn write_receipt_is_deterministic_across_equivalent_databases() {
    fn receipt_body() -> serde_json::Value {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = open_temp_db(&dir);
        let (_record, receipt) = db
            .put_certified(write_input("write", "eta"))
            .expect("put_certified");
        db.close().expect("close");
        let mut value = serde_json::to_value(&receipt).expect("to value");
        // The cited WAL frame hash is an identity of the frame actually
        // written (its payload carries the node's `last_accessed` stamp), not
        // a claim reproducible from the inputs: normalize it out.
        for surface in value["surfaces"].as_array_mut().expect("surfaces") {
            let evidence = surface["evidence"].as_str().expect("evidence");
            if let Some(start) = evidence.find("record_hash=") {
                let hash_start = start + "record_hash=".len();
                surface["evidence"] = serde_json::json!(format!(
                    "{}record_hash=<frame>{}",
                    &evidence[..start],
                    &evidence[hash_start + 64..]
                ));
            }
        }
        // `timestamp` varies by construction, and `integrity.sha256` is
        // derived from the timestamped body. Every other claim must be
        // byte-identical.
        let object = value.as_object_mut().expect("receipt object");
        object.remove("timestamp");
        object.remove("integrity");
        value
    }

    assert_eq!(
        receipt_body(),
        receipt_body(),
        "same state + same inputs → same receipt claims"
    );
}

/// FIND-307: a certified write cites the `record_hash` of the WAL frame that
/// committed it, inside the integrity-covered body.
#[test]
fn put_certified_cites_the_wal_frame_record_hash() {
    fn cited_frame(receipt: &vantadb::attestation::WriteReceipt) -> String {
        let wal = receipt
            .surfaces
            .iter()
            .find(|s| s.surface == "wal")
            .expect("wal surface");
        assert_eq!(wal.action, "frame-recorded");
        let marker = "record_hash=";
        let start = wal
            .evidence
            .find(marker)
            .expect("the wal evidence must cite the frame")
            + marker.len();
        wal.evidence[start..start + 64].to_string()
    }

    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);

    let (_record, receipt) = db
        .put_certified(write_input("write", "mu"))
        .expect("put_certified");
    let cited = cited_frame(&receipt);
    assert!(
        cited
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "lowercase hex, got: {cited}"
    );
    assert_ne!(cited, "0".repeat(64), "genesis is not a written frame");

    // Not a constant: the next write cites a different frame.
    let (_record2, receipt2) = db
        .put_certified(write_input("write", "nu"))
        .expect("put_certified");
    assert_ne!(
        cited_frame(&receipt2),
        cited,
        "each write cites its own frame"
    );

    // The citation is covered by the integrity hash: the pristine receipt
    // verifies, an edited citation does not.
    let json = serde_json::to_string(&receipt).expect("serialize");
    db.verify_write_receipt(&json)
        .expect("receipt must verify against the live record");
    let mut tampered = serde_json::to_value(&receipt).expect("to value");
    let wal_index = tampered["surfaces"]
        .as_array()
        .expect("surfaces")
        .iter()
        .position(|s| s["surface"] == "wal")
        .expect("wal surface");
    let edited = tampered["surfaces"][wal_index]["evidence"]
        .as_str()
        .expect("evidence")
        .replace(&cited, &"0".repeat(64));
    tampered["surfaces"][wal_index]["evidence"] = serde_json::json!(edited);
    let err = db
        .verify_write_receipt(&tampered.to_string())
        .expect_err("an edited frame citation must NOT verify");
    assert!(
        err.to_string().contains("integrity"),
        "error must name the integrity failure, got: {err}"
    );

    db.close().expect("close");
}

#[test]
fn put_certified_rejects_non_finite_floats_before_writing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);

    let mut input = write_input("write", "nan");
    // 3 dims, like the index: the dimension check (FIND-411) runs before the
    // non-finite check, so a 2-dim vector would be rejected for the wrong reason.
    input.vector = Some(vec![0.5, f32::NAN, 0.25]);
    let err = db
        .put_certified(input)
        .expect_err("non-finite floats must be rejected");
    assert!(
        err.to_string().contains("non-finite"),
        "error must name the non-finite float, got: {err}"
    );
    // The rejected certified write must not have been persisted.
    assert!(db.get("write", "nan").expect("get").is_none());

    // A non-finite metadata value is rejected the same way.
    let mut input = write_input("write", "nan-meta");
    input
        .metadata
        .insert("score".to_string(), Value::Float(f64::INFINITY));
    assert!(db.put_certified(input).is_err());
    assert!(db.get("write", "nan-meta").expect("get").is_none());

    db.close().expect("close");
}

#[test]
fn verify_fails_safe_when_live_record_has_non_finite_floats() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);
    let (_record, receipt) = db
        .put_certified(write_input("write", "theta"))
        .expect("put_certified");
    let json = serde_json::to_string(&receipt).expect("serialize");

    // The record is re-written with a non-finite float: JSON would collapse
    // it to `null`, making the content comparison ambiguous — verification
    // must fail safe instead of comparing ambiguous hashes.
    let mut altered = write_input("write", "theta");
    altered
        .metadata
        .insert("score".to_string(), Value::Float(f64::INFINITY));
    db.put(altered)
        .expect("re-put with non-finite metadata float");

    let err = db
        .verify_write_receipt(&json)
        .expect_err("non-finite live content must NOT verify");
    assert!(
        err.to_string().contains("non-finite"),
        "error must name the non-finite float, got: {err}"
    );

    db.close().expect("close");
}

#[test]
fn write_receipt_binds_the_sparse_vector() {
    use std::collections::BTreeMap;

    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);

    let mut input = write_input("write", "lambda");
    input.sparse_vector = Some(vantadb::SparseVector(BTreeMap::from([(1, 0.5), (7, 0.25)])));
    let (_record, receipt) = db.put_certified(input).expect("put_certified");

    let json = serde_json::to_string(&receipt).expect("serialize");
    let verification = db
        .verify_write_receipt(&json)
        .expect("sparse vector must round-trip inside the binding");
    assert_eq!(verification.content, "match");

    // Altering the sparse coefficient is a content change.
    let mut altered = write_input("write", "lambda");
    altered.sparse_vector = Some(vantadb::SparseVector(BTreeMap::from([(1, 0.5), (7, 0.9)])));
    db.put(altered).expect("re-put with altered sparse vector");
    assert!(db.verify_write_receipt(&json).is_err());

    db.close().expect("close");
}

#[test]
fn verify_fails_after_the_record_ttl_expires() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);

    let mut input = write_input("write", "kappa");
    input.ttl_ms = Some(1);
    let (_record, receipt) = db.put_certified(input).expect("put_certified");
    let json = serde_json::to_string(&receipt).expect("serialize");

    // Lazy TTL: a passed deadline reads as absent.
    std::thread::sleep(std::time::Duration::from_millis(50));

    let err = db
        .verify_write_receipt(&json)
        .expect_err("an expired record reads as absent");
    assert!(
        err.to_string().contains("not readable"),
        "error must report the expired record as not readable, got: {err}"
    );

    db.close().expect("close");
}

// ─── VER-10 batch: put_batch_certified ─────────────────────────────

/// The batch is ONE shared WAL transaction frame (`batch_insert_with_opts`
/// returns `Result<()>`): no per-record `record_hash` exists, so the receipt
/// must say `no-frame` with evidence that never guesses a hash.
fn assert_batch_wal_surface_is_honest(receipt: &vantadb::attestation::WriteReceipt) {
    let wal = receipt
        .surfaces
        .iter()
        .find(|s| s.surface == "wal")
        .expect("wal surface");
    assert_eq!(wal.action, "no-frame", "batch has no per-record frame hash");
    assert!(
        !wal.evidence.contains("record_hash="),
        "the batch receipt must never cite a frame hash it does not have: {}",
        wal.evidence
    );
    assert!(
        wal.evidence.contains("never guessed"),
        "the no-frame evidence must declare itself: {}",
        wal.evidence
    );
}

#[test]
fn put_batch_certified_emits_one_verifiable_receipt_per_record() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);

    let inputs = vec![
        write_input("write", "batch-a"),
        write_input("write", "batch-b"),
        write_input("write", "batch-c"),
    ];
    let pairs = db.put_batch_certified(inputs).expect("put_batch_certified");
    assert_eq!(pairs.len(), 3, "one receipt per record");

    for (record, receipt) in &pairs {
        assert_eq!(receipt.schema_version, 1);
        assert_eq!(receipt.namespace, record.namespace);
        assert_eq!(receipt.key, record.key);
        assert_eq!(receipt.node_id, record.node_id.to_string());
        assert_eq!(receipt.version, record.version);
        assert_eq!(receipt.status, "recorded");
        assert_eq!(receipt.surfaces.len(), 2, "store + wal exactly once");
        assert!(receipt
            .surfaces
            .iter()
            .any(|s| s.surface == "store" && s.action == "written"));
        assert_batch_wal_surface_is_honest(receipt);
        assert_eq!(receipt.integrity.sha256.len(), 64, "hex SHA-256");

        // Verification: JSON is the SDK surface; the live record matches.
        let json = serde_json::to_string(receipt).expect("serialize receipt");
        let verification = db
            .verify_write_receipt(&json)
            .expect("batch receipt must verify against the live record");
        assert_eq!(verification.integrity, "ok");
        assert_eq!(verification.content, "match");
        assert_eq!(verification.version, record.version);
    }

    db.close().expect("close");
}

#[test]
fn put_batch_certified_empty_batch_returns_no_receipts() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);
    let pairs = db.put_batch_certified(Vec::new()).expect("empty batch");
    assert!(pairs.is_empty());
    db.close().expect("close");
}

#[test]
fn put_batch_certified_rejects_non_finite_metadata_before_writing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);

    let mut bad = write_input("write", "batch-nan");
    bad.metadata
        .insert("score".to_string(), Value::Float(f64::NAN));
    let err = db
        .put_batch_certified(vec![write_input("write", "batch-ok"), bad])
        .expect_err("non-finite metadata must be rejected");
    assert!(
        err.to_string().contains("non-finite"),
        "error must name the non-finite float, got: {err}"
    );
    // All-or-nothing: nothing was persisted.
    assert!(db.get("write", "batch-ok").expect("get").is_none());
    assert!(db.get("write", "batch-nan").expect("get").is_none());

    db.close().expect("close");
}

#[test]
fn put_batch_certified_rejects_duplicate_keys() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);

    let err = db
        .put_batch_certified(vec![
            write_input("write", "dup"),
            write_input("write", "dup"),
        ])
        .expect_err("an in-batch duplicate has no valid receipt for the first record");
    assert!(
        err.to_string().contains("duplicate"),
        "error must name the duplicate key, got: {err}"
    );
    assert!(db.get("write", "dup").expect("get").is_none());

    db.close().expect("close");
}

#[test]
fn batch_receipt_is_detected_tampered() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);
    let (_, receipt) = db
        .put_batch_certified(vec![write_input("write", "batch-tamper")])
        .expect("put_batch_certified")
        .pop()
        .expect("one pair");

    let mut tampered = serde_json::to_value(&receipt).expect("to value");
    tampered["version"] = serde_json::json!(99);
    let err = db
        .verify_write_receipt(&tampered.to_string())
        .expect_err("tampered batch receipt must NOT verify");
    assert!(
        err.to_string().contains("integrity"),
        "error must name the integrity failure, got: {err}"
    );

    db.close().expect("close");
}

#[test]
fn batch_receipt_is_invalid_after_re_put() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = open_temp_db(&dir);
    let (_, receipt) = db
        .put_batch_certified(vec![write_input("write", "batch-reput")])
        .expect("put_batch_certified")
        .pop()
        .expect("one pair");
    let json = serde_json::to_string(&receipt).expect("serialize");

    let mut altered = write_input("write", "batch-reput");
    altered.payload = "tampered payload".to_string();
    db.put(altered).expect("re-put with altered payload");

    let err = db
        .verify_write_receipt(&json)
        .expect_err("stale batch receipt must NOT verify once content changes");
    assert!(
        err.to_string().contains("content"),
        "error must name the content mismatch, got: {err}"
    );

    db.close().expect("close");
}

/// CLI surface: `put --attest --out` writes the receipt file itself (same
/// Windows-safe contract as `delete --attest --out`) and it verifies.
#[test]
fn cli_put_attest_out_writes_a_verifiable_receipt() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("receipt.json");
    let out_str = out.to_str().expect("utf-8 path").to_string();

    vantadb::cli_handlers::cmd_put_certified(
        dir.path().to_str().expect("utf-8 path"),
        "write",
        "cli-attest",
        "certified via the CLI",
        None,
        None,
        Some(&out_str),
        false,
        false,
    )
    .expect("cmd_put_certified");

    let json = std::fs::read_to_string(&out).expect("receipt file written by the CLI");
    let db = open_temp_db(&dir);
    let verification = db
        .verify_write_receipt(&json)
        .expect("the CLI-written receipt must verify");
    assert_eq!(verification.namespace, "write");
    assert_eq!(verification.key, "cli-attest");
    db.close().expect("close");
}
