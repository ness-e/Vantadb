//! Text-index audit, repair, and query-readiness utilities.
//!
//! These functions wrap the deeper audit/rebuild infrastructure in
//! `crate::sdk::serialization::impl_rebuild` and `impl_text_index`
//! so that `search/mod.rs` remains routing-focused.

use crate::error::{Error, Result};
use crate::sdk::builder::Embedded;
use crate::sdk::serialization::validate_namespace;
use crate::sdk::types::TextIndexRebuildReport;
use crate::sdk::types::*;
use crate::storage::StorageEngine;

/// Check that the persistent text index is ready for BM25 queries.
///
/// Returns the stored index state on success, or an appropriate error
/// if the index is missing or its schema predates the required version.
pub(crate) fn ensure_text_index_query_ready(engine: &StorageEngine) -> Result<TextIndexState> {
    let state = Embedded::load_text_index_state(engine).map_err(|_| Error::NotFound {
        kind: "text_index_state".into(),
        id: "bm25".into(),
    })?;
    let Some(state) = state else {
        return Err(Error::NotFound {
            kind: "text_index".into(),
            id: "bm25".into(),
        });
    };
    if !Embedded::text_index_state_matches_spec(engine.tag_key(), &state) {
        let spec = crate::text_index::TextIndexSpec::current(engine.tag_key());
        return Err(Error::Validation {
            field: "text_index_schema".into(),
            reason: format!(
                "text_query requires text_index schema v{} ({}); reopen writable or run rebuild_index",
                spec.schema_version, spec.key_format
            ),
        });
    }
    Ok(state)
}

/// Run a shallow structural audit of the persistent text index.
pub(crate) fn run_audit(
    engine: &StorageEngine,
    namespace: Option<&str>,
) -> Result<TextIndexAuditReport> {
    if let Some(ns) = namespace {
        validate_namespace(ns)?;
    }
    Embedded::build_text_index_audit_report_shallow(engine, namespace)
}

/// Run a deep structural audit of the persistent text index.
pub(crate) fn run_audit_deep(
    engine: &StorageEngine,
    namespace: Option<&str>,
) -> Result<TextIndexAuditReport> {
    if let Some(ns) = namespace {
        validate_namespace(ns)?;
    }
    Embedded::build_text_index_audit_report_deep(engine, namespace)
}

/// Build a `TextIndexRepairReport` from a rebuild report.
pub(crate) fn run_repair(report: TextIndexRebuildReport) -> TextIndexRepairReport {
    TextIndexRepairReport {
        record_count: report.record_count,
        posting_entries: report.posting_entries,
        doc_stats_entries: report.doc_stats_entries,
        term_stats_entries: report.term_stats_entries,
        namespace_stats_entries: report.namespace_stats_entries,
        duration_ms: report.duration_ms,
        success: true,
    }
}
