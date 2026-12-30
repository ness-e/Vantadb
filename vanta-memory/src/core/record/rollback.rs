//! MEMG-17 (pieza a): rollback semántico de un registro L1 a una versión
//! retenida, con linaje append-only.
//!
//! Reuses the MEMG-13 version history (core `Embedded::versions`/`get_version`)
//! and the canonical L1 write path ([`put_record`]): a rollback is **itself a
//! new version**, so `read_record_versions` shows `v1..vN, vN+1 = restored`
//! and nothing in the history is rewritten or dropped.
//!
//! # What it reverts / what it does NOT (declared, never silent)
//!
//! - **Reverts:** the target version's payload fields (content, type,
//!   priority, scene, metadata, `superseded_by`, heat, ...) — the exact store
//!   delta is [`RollbackReport::changes`] (`live -> restored`).
//! - **Does NOT revert:** bookkeeping advances to the rollback write
//!   (`version`, `updated_at`, `timestamps`); newer versions are retained;
//!   cross-record state is not re-evaluated (another record's supersession of
//!   this one lives in *that* record's payload — restored verbatim here);
//!   deletes are not resurrected (`delete` purges the retained history — the
//!   legacy snapshot restore is the data-only path, FIND-287).
//!
//! **Audit surface:** like [`crate::core::record::l1_reader::read_record_versions`]
//! this is an explicit admin/audit operation — it does not apply the recall
//! quarantine gate (SCH-05). The write goes through the canonical L1 write
//! path, never through recall.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use vantadb::error::Error;
use vantadb::sdk::Embedded;

use crate::core::conversation::sanitize_key;
use crate::core::prompts::l1_extraction::epoch_ms_to_rfc3339;
use crate::core::record::l1_reader::{
    diff_records, l1_namespace, read_record, read_record_version, read_record_versions,
    RecordFieldChange,
};
use crate::core::record::l1_writer::{put_record, L1Error};

/// Self-integrity of a rollback report (same contract as the erasure receipt:
/// sha256 over the canonical body, `sha256` emptied).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportIntegrity {
    /// Hash algorithm (always `sha256`).
    pub algorithm: String,
    /// Hex digest over the canonical report body.
    pub sha256: String,
}

/// Outcome of a semantic rollback (MEMG-17).
///
/// The report is the lineage record of the operation: which version was live,
/// which version was requested, which version the rollback appended, the
/// field-level store delta, the digest of the version it wrote (re-checkable)
/// and its own self-integrity. The declared out-of-scope limits are never
/// silent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollbackReport {
    /// Record id as passed by the caller.
    pub record_id: String,
    /// Session whose `l1/` namespace holds the record.
    pub session_key: String,
    /// Core storage version the record was at before the rollback (live tip).
    pub from_version: u64,
    /// Core storage version the caller asked to restore.
    pub to_version: u64,
    /// Core storage version written by the rollback (new live tip).
    pub new_version: u64,
    /// Field-level store delta (`diff_records(live, restored)`) — every
    /// top-level payload field whose value changed, ordered by field name.
    pub changes: Vec<RecordFieldChange>,
    /// Declared limits: what this operation does **not** revert.
    pub out_of_scope: Vec<String>,
    /// sha256 (hex) of the stored payload of `new_version` — the re-checkable
    /// binding of this report to the version it wrote
    /// (`Embedded::get_version` returns exactly those bytes).
    pub restored_sha256: String,
    /// Self-integrity over the canonical report body.
    pub integrity: ReportIntegrity,
}

/// Roll an L1 record back to a retained version.
///
/// Reads the live record and the requested `target_version`, writes the
/// target payload back through the canonical L1 write path (`version` and
/// `updated_at` advance to `now_ms`; the `timestamps` trail gains `now`),
/// and returns the [`RollbackReport`].
///
/// # Errors
///
/// - [`Error::NotFound`] when the record does not exist (never written, or
///   deleted — the delete purges the retained history) or when
///   `target_version` is not retained.
/// - [`Error::Backend`] when the record exists but its version history is
///   unavailable (best-effort history gap — the live tip version cannot be
///   established; the store is left untouched).
pub fn rollback_record(
    db: &Embedded,
    session_key: &str,
    record_id: &str,
    target_version: u64,
    now_ms: u64,
) -> Result<RollbackReport, L1Error> {
    let live = read_record(db, session_key, record_id)?.ok_or_else(|| Error::NotFound {
        kind: "l1 record".into(),
        id: format!("{session_key}/{record_id}"),
    })?;
    let target =
        read_record_version(db, session_key, record_id, target_version)?.ok_or_else(|| {
            Error::NotFound {
                kind: "l1 record version".into(),
                id: format!("{session_key}/{record_id} v{target_version}"),
            }
        })?;

    // Live tip core version from the retained history (the record exists, so
    // an empty history means the best-effort snapshot write was lost).
    let from_version = read_record_versions(db, session_key, record_id)?
        .last()
        .map(|v| v.version)
        .ok_or_else(|| {
            Error::backend_error(format!(
                "version history unavailable for {session_key}/{record_id} \
                 (rollback needs the live tip version)"
            ))
        })?;

    // Restored payload: target verbatim + bookkeeping advanced (declared).
    let mut restored = target.record;
    restored.version = live.version.saturating_add(1);
    restored.updated_at = epoch_ms_to_rfc3339(now_ms);
    restored.timestamps = restored_timestamps(&restored.timestamps, &restored.updated_at);

    // The vector travels on the node, not inside the payload (put_record
    // contract) — strip it from the write copy only, so `changes` still
    // reports the restored vector state.
    let mut for_write = restored.clone();
    let vector = for_write.vector.take();
    let written = put_record(db, &l1_namespace(session_key), &for_write, vector)?;

    let changes = diff_records(&live, &restored)?;
    let report = RollbackReport {
        record_id: record_id.to_string(),
        session_key: session_key.to_string(),
        from_version,
        to_version: target_version,
        new_version: written.version,
        changes,
        out_of_scope: declared_scope(),
        restored_sha256: sha256_hex(written.payload.as_bytes()),
        integrity: ReportIntegrity {
            algorithm: "sha256".into(),
            sha256: String::new(),
        },
    };
    finalize_rollback(report)
}

/// Result of verifying a stored rollback report against the live store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackVerification {
    /// Record id (echoed).
    pub record_id: String,
    /// Session key (echoed).
    pub session_key: String,
    /// Version the report attests.
    pub new_version: u64,
    /// `ok` when the integrity hash and the re-scan matched.
    pub integrity: String,
    /// Surfaces re-checked against the live store.
    pub rechecked_surfaces: Vec<String>,
    /// `live` (tip == attested version) | `superseded` (a newer write won) |
    /// `absent` (the record was removed after the report).
    pub live_status: String,
}

/// Verify a stored report (JSON) against the live database.
///
/// Schema + integrity hash first, then a live re-scan on **raw stored bytes**
/// (never through the payload opener): the version the report attests must
/// exist and its payload digest must equal `restored_sha256`, the version
/// history tip must not be behind it, and the live tip must not be behind it
/// either. Verification is not claim-driven: a report edited and re-hashed
/// still fails the digest re-scan.
pub fn verify_rollback_report(
    db: &Embedded,
    report_json: &str,
) -> Result<RollbackVerification, L1Error> {
    let report: RollbackReport = serde_json::from_str(report_json)?;
    validate_rollback_schema(&report)?;
    let expected = sha256_hex(&canonical_rollback_bytes(&report)?);
    if report.integrity.algorithm != "sha256" || report.integrity.sha256 != expected {
        return Err(L1Error::ReportInvalid(
            "integrity hash mismatch — the report was edited or corrupted".into(),
        ));
    }

    let ns = l1_namespace(&report.session_key);
    let key = sanitize_key(&report.record_id);
    let mut rechecked: Vec<String> = Vec::new();

    let stored = db
        .get_version(&ns, &key, report.new_version)?
        .ok_or_else(|| {
            L1Error::ReportInvalid(format!(
                "version {} attested by the report does not exist",
                report.new_version
            ))
        })?;
    rechecked.push("version".to_string());
    if sha256_hex(stored.payload.as_bytes()) != report.restored_sha256 {
        return Err(L1Error::ReportInvalid(format!(
            "version {} payload digest does not match the report's restored_sha256",
            report.new_version
        )));
    }

    let history = db.versions(&ns, &key)?;
    rechecked.push("version_history".to_string());
    let tip = history.last().map(|v| v.version).unwrap_or(0);
    if tip < report.new_version {
        return Err(L1Error::ReportInvalid(format!(
            "version history tip ({tip}) is behind the version the report attests ({})",
            report.new_version
        )));
    }

    let live_status = match db.get(&ns, &key)? {
        Some(live) if live.version == report.new_version => "live",
        Some(live) if live.version > report.new_version => "superseded",
        Some(live) => {
            return Err(L1Error::ReportInvalid(format!(
                "live tip ({}) is behind the version the report attests ({})",
                live.version, report.new_version
            )))
        }
        None => "absent",
    };
    rechecked.push("live_record".to_string());

    Ok(RollbackVerification {
        record_id: report.record_id,
        session_key: report.session_key,
        new_version: report.new_version,
        integrity: "ok".into(),
        rechecked_surfaces: rechecked,
        live_status: live_status.to_string(),
    })
}

/// Canonical bytes for the report integrity hash: the report with
/// `integrity.sha256` emptied (stable across re-reads).
fn canonical_rollback_bytes(report: &RollbackReport) -> Result<Vec<u8>, L1Error> {
    let mut canonical = report.clone();
    canonical.integrity.sha256.clear();
    Ok(serde_json::to_vec(&canonical)?)
}

/// The producer must never emit a structurally invalid report.
fn finalize_rollback(mut report: RollbackReport) -> Result<RollbackReport, L1Error> {
    validate_rollback_schema(&report)?;
    report.integrity.sha256 = sha256_hex(&canonical_rollback_bytes(&report)?);
    Ok(report)
}

/// Structural validation (claim-driven rejection): a well-formed report must
/// identify the record and session, carry positive version numbers, a
/// 64-hex restored digest, a known integrity algorithm and non-empty declared
/// limits.
fn validate_rollback_schema(report: &RollbackReport) -> Result<(), L1Error> {
    if report.record_id.trim().is_empty() || report.session_key.trim().is_empty() {
        return Err(L1Error::ReportInvalid(
            "record_id and session_key must not be empty".into(),
        ));
    }
    if report.from_version == 0 || report.to_version == 0 || report.new_version == 0 {
        return Err(L1Error::ReportInvalid(
            "from_version, to_version and new_version must be positive".into(),
        ));
    }
    if report.integrity.algorithm != "sha256" {
        return Err(L1Error::ReportInvalid(format!(
            "unsupported integrity algorithm '{}' (expected sha256)",
            report.integrity.algorithm
        )));
    }
    if report.restored_sha256.len() != 64
        || !report
            .restored_sha256
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
    {
        return Err(L1Error::ReportInvalid(
            "restored_sha256 must be a 64-char hex digest".into(),
        ));
    }
    if report.out_of_scope.is_empty() {
        return Err(L1Error::ReportInvalid(
            "declared limits must not be empty".into(),
        ));
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The restored `timestamps` trail: target entries plus the rollback write
/// time, deduped and sorted (same shape the merge path builds).
fn restored_timestamps(base: &[String], now_iso: &str) -> Vec<String> {
    let mut set: BTreeSet<String> = base.iter().cloned().collect();
    set.insert(now_iso.to_string());
    set.into_iter().collect()
}

/// Declared limits of a semantic rollback — always present, never silent.
fn declared_scope() -> Vec<String> {
    vec![
        "append-only lineage: the rollback writes a NEW version; newer versions are retained (audit)".into(),
        "bookkeeping advances to the rollback write: `version` and `updated_at` are not restored to the target values — see `changes` for the exact store delta".into(),
        "no cross-record cascade: supersession/contradiction state of other records is not re-evaluated; the target's `superseded_by` field is restored verbatim".into(),
        "deleted records are not resurrected by record rollback: `delete` purges the retained version history (legacy snapshot restore is data-only — FIND-287)".into(),
        "audit surfaces (generation log, audit JSONL, WAL frames) are append-only and not rewritten".into(),
        "no digital signature: the report's integrity is an sha256 self-hash plus a live re-scan of the version it attests; an actor who recomputes the hash is not detected (same limit class as the erasure receipt) and ML-DSA-65 signing is declared out of scope".into(),
    ]
}
