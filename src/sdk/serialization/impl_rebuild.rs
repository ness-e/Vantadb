//! Rebuild operations and text index audit for `Embedded`.

use super::super::builder::Embedded;
use super::super::types::*;
use super::{memory_record_from_node_include_expired, now_ms, record_from_node, TextIndexCounts};
use crate::backend::{BackendPartition, BackendWriteOp};
use crate::error::Result;
use crate::storage::StorageEngine;
use std::collections::{BTreeMap, BTreeSet};
use web_time::Instant;

impl Embedded {
    pub(crate) fn rebuild_derived_indexes_with_report(&self) -> Result<DerivedIndexRebuildReport> {
        let started = Instant::now();
        let engine = self.engine_handle()?;
        let mut ops = Vec::new();
        let mut record_count = 0u64;
        let mut namespace_entries = 0u64;
        let mut payload_entries = 0u64;

        let rows = engine.scan_rows_for_rebuild()?;
        let corrupt_rows = Self::report_rebuild_gaps("derived", &rows);
        // FIND-515: the rebuild deletes the derived partitions by key; the
        // values are re-derived below from the row set, never read here.
        for key in engine.backend.scan_keys(BackendPartition::NamespaceIndex)? {
            ops.push(BackendWriteOp::Delete {
                partition: BackendPartition::NamespaceIndex,
                key,
            });
        }
        for key in engine.backend.scan_keys(BackendPartition::PayloadIndex)? {
            ops.push(BackendWriteOp::Delete {
                partition: BackendPartition::PayloadIndex,
                key,
            });
        }
        for node in &rows.nodes {
            if let Some(record) = record_from_node(node) {
                record_count += 1;
                namespace_entries += 1;
                payload_entries += record.metadata.len() as u64;
                ops.extend(Self::derived_put_ops(engine.tag_key(), &record)?);
            }
        }

        if !ops.is_empty() {
            engine.write_backend_batch(ops)?;
        }
        // FIND-920: the materialization edge. Everything above produced the
        // entries from the row set; everything below only stamps the state
        // record. Counting here is what makes "was it rebuilt?" observable —
        // `rebuilt_at_ms` moves on both paths.
        crate::metrics::record_derived_index_rebuilt();

        Self::write_derived_index_state(
            &engine,
            &DerivedIndexState {
                schema_version: engine.tag_key().derived_schema_version(),
                rebuilt_at_ms: now_ms(),
                record_count,
                namespace_entries,
                payload_entries,
            },
        )?;

        let report = DerivedIndexRebuildReport {
            record_count,
            namespace_entries,
            payload_entries,
            corrupt_rows,
            duration_ms: started.elapsed().as_millis() as u64,
        };
        crate::metrics::record_derived_rebuild(report.duration_ms);
        Ok(report)
    }

    /// Log (and count) the rows a rebuild could not materialize in full
    /// (`FIND-812`): the id and the reason, never a silent skip.
    pub(crate) fn report_rebuild_gaps(
        index: &str,
        rows: &crate::storage::engine::get::RebuildRows,
    ) -> u64 {
        for (id, gap) in &rows.degraded {
            tracing::warn!(
                node_id = %id,
                reason = gap.label(),
                index,
                "rebuild: row kept with a degraded payload (its id stays in the index)"
            );
        }
        for id in &rows.unreadable {
            tracing::warn!(
                node_id = %id,
                reason = "metadata_corrupt",
                index,
                "rebuild: row metadata does not decode; the id is reported, not silently dropped"
            );
        }
        (rows.degraded.len() + rows.unreadable.len()) as u64
    }

    pub(crate) fn rebuild_derived_indexes(&self) -> Result<()> {
        self.rebuild_derived_indexes_with_report().map(|_| ())
    }

    pub(crate) fn rebuild_text_index_with_report(&self) -> Result<TextIndexRebuildReport> {
        let started = Instant::now();
        let engine = self.engine_handle()?;

        {
            let mut guard = engine.cache.text_stats.write();
            guard.clear();
        }
        {
            let mut guard = engine.cache.text_ns.write();
            guard.clear();
        }

        let mut ops = Vec::new();
        let mut counts = TextIndexCounts::default();
        let mut term_stats: BTreeMap<(String, String), u64> = BTreeMap::new();
        let mut namespace_stats: BTreeMap<String, crate::text_index::TextNamespaceStats> =
            BTreeMap::new();

        // `FIND-812`: the backend row set is the ground truth. Walking
        // `scan_nodes()` dropped every row whose header/vector did not decode,
        // and deleting the partition up front then erased those live rows from
        // the index for good.
        let rows = engine.scan_rows_for_rebuild()?;
        let corrupt_rows = Self::report_rebuild_gaps("text", &rows);

        // FIND-515: the rebuild deletes the postings by key; the values are
        // re-derived from the row set below, never read here.
        for key in engine.backend.scan_keys(BackendPartition::TextIndex)? {
            ops.push(BackendWriteOp::Delete {
                partition: BackendPartition::TextIndex,
                key,
            });
        }

        // Build the advanced analyzer once for the whole batch; constructing
        // the stemming/stopwords pipeline per record would pay N setups.
        #[cfg(feature = "advanced-tokenizer")]
        let mut analyzer = crate::tokenizer::build_advanced_analyzer(
            &crate::tokenizer::AdvancedTokenizerConfig::default(),
        );

        for node in &rows.nodes {
            if let Some(record) = memory_record_from_node_include_expired(node) {
                counts.record_count += 1;
                let terms = {
                    #[cfg(feature = "advanced-tokenizer")]
                    {
                        crate::text_index::record_terms_with_analyzer(
                            &mut analyzer,
                            &record.payload,
                        )
                    }
                    #[cfg(not(feature = "advanced-tokenizer"))]
                    {
                        crate::text_index::record_terms(&record.payload)
                    }
                };
                let posting_ops = crate::text_index::posting_ops_from_terms(
                    engine.tag_key(),
                    &record.namespace,
                    &record.key,
                    &terms,
                    record.node_id,
                )?;
                counts.posting_entries += posting_ops.len() as u64;
                ops.extend(posting_ops);
                ops.push(crate::text_index::doc_stats_op_from_terms(
                    engine.tag_key(),
                    &record.namespace,
                    &record.key,
                    terms.doc_len,
                    record.node_id,
                )?);
                counts.doc_stats_entries += 1;

                for token in terms.token_counts.keys() {
                    *term_stats
                        .entry((record.namespace.clone(), token.clone()))
                        .or_default() += 1;
                }
                let namespace = namespace_stats.entry(record.namespace.clone()).or_insert(
                    crate::text_index::TextNamespaceStats {
                        doc_count: 0,
                        total_doc_len: 0,
                    },
                );
                namespace.doc_count += 1;
                namespace.total_doc_len += u64::from(terms.doc_len);
            }
        }

        for ((namespace, token), df) in &term_stats {
            ops.push(crate::text_index::term_stats_put_op(
                engine.tag_key(),
                namespace,
                token,
                *df,
            )?);
        }
        for (namespace, stats) in &namespace_stats {
            ops.push(crate::text_index::namespace_stats_put_op(
                engine.tag_key(),
                namespace,
                stats,
            )?);
        }
        counts.term_stats_entries = term_stats.len() as u64;
        counts.namespace_stats_entries = namespace_stats.len() as u64;

        if !ops.is_empty() {
            engine.write_backend_batch(ops)?;
        }
        // FIND-920: same materialization edge as the derived rebuild — the
        // postings were produced from the row set above; what follows only
        // stamps the state record (and `rebuilt_at_ms` moves either way).
        crate::metrics::record_text_index_rebuilt();

        Self::write_text_index_state(
            &engine,
            &Self::fresh_text_index_state(engine.tag_key(), counts),
        )?;

        let report = TextIndexRebuildReport {
            record_count: counts.record_count,
            posting_entries: counts.posting_entries,
            doc_stats_entries: counts.doc_stats_entries,
            term_stats_entries: counts.term_stats_entries,
            namespace_stats_entries: counts.namespace_stats_entries,
            corrupt_rows,
            duration_ms: started.elapsed().as_millis() as u64,
        };
        crate::metrics::record_text_index_rebuild(report.duration_ms, report.posting_entries);
        Ok(report)
    }

    pub(crate) fn rebuild_text_index(&self) -> Result<()> {
        self.rebuild_text_index_with_report().map(|_| ())
    }

    fn expected_text_index_entries(
        engine: &StorageEngine,
        namespace_filter: Option<&str>,
    ) -> Result<ExpectedTextIndexEntries> {
        let mut audit = ExpectedTextIndexEntries::default();
        let mut term_stats: BTreeMap<(String, String), u64> = BTreeMap::new();
        let mut namespace_stats: BTreeMap<String, crate::text_index::TextNamespaceStats> =
            BTreeMap::new();

        for node in engine.scan_rows_for_rebuild()?.nodes {
            audit.records_scanned += 1;
            if let Some(record) = memory_record_from_node_include_expired(&node) {
                if matches!(namespace_filter, Some(namespace) if record.namespace != namespace) {
                    continue;
                }
                audit.counts.record_count += 1;
                audit.namespaces.insert(record.namespace.clone());
                let terms = crate::text_index::record_terms(&record.payload);
                for (token, tf) in &terms.token_counts {
                    audit.entries.insert(
                        crate::text_index::posting_key(
                            engine.tag_key(),
                            &record.namespace,
                            token,
                            &record.key,
                        ),
                        crate::text_index::posting_value(
                            record.node_id,
                            *tf,
                            terms
                                .token_positions
                                .get(token)
                                .map(Vec::as_slice)
                                .unwrap_or(&[]),
                        )?,
                    );
                    audit.counts.posting_entries += 1;
                    *term_stats
                        .entry((record.namespace.clone(), token.clone()))
                        .or_default() += 1;
                }
                audit.entries.insert(
                    crate::text_index::doc_stats_key(
                        engine.tag_key(),
                        &record.namespace,
                        &record.key,
                    ),
                    crate::text_index::doc_stats_value(record.node_id, terms.doc_len)?,
                );
                audit.counts.doc_stats_entries += 1;
                let namespace = namespace_stats.entry(record.namespace.clone()).or_insert(
                    crate::text_index::TextNamespaceStats {
                        doc_count: 0,
                        total_doc_len: 0,
                    },
                );
                namespace.doc_count += 1;
                namespace.total_doc_len += u64::from(terms.doc_len);
            }
        }

        for ((namespace, token), df) in term_stats {
            audit.entries.insert(
                crate::text_index::term_stats_key(engine.tag_key(), &namespace, &token),
                crate::text_index::term_stats_value(df)?,
            );
        }
        for (namespace, stats) in namespace_stats {
            audit.entries.insert(
                crate::text_index::namespace_stats_key(engine.tag_key(), &namespace),
                crate::text_index::namespace_stats_value(stats.doc_count, stats.total_doc_len)?,
            );
        }

        audit.counts.term_stats_entries = audit
            .entries
            .keys()
            .filter(|key| crate::text_index::is_term_stats_key(key))
            .count() as u64;
        audit.counts.namespace_stats_entries = audit
            .entries
            .keys()
            .filter(|key| crate::text_index::is_namespace_stats_key(key))
            .count() as u64;

        Ok(audit)
    }

    fn text_index_value_readable(key: &[u8], value: &[u8]) -> bool {
        if !crate::text_index::is_internal_key(key) {
            return crate::text_index::decode_posting(value).is_ok();
        }

        if crate::text_index::is_doc_stats_key(key) {
            crate::text_index::decode_doc_stats(value).is_ok()
        } else if crate::text_index::is_term_stats_key(key) {
            crate::text_index::decode_term_stats(value).is_ok()
        } else if crate::text_index::is_namespace_stats_key(key) {
            crate::text_index::decode_namespace_stats(value).is_ok()
        } else {
            false
        }
    }

    fn text_index_state_audit_status(
        engine: &StorageEngine,
        expected_counts: TextIndexCounts,
        namespace_filter: Option<&str>,
    ) -> (bool, String) {
        let state = match Self::load_text_index_state(engine) {
            Ok(Some(state)) => state,
            Ok(None) => return (false, "missing".to_string()),
            Err(err) => return (false, format!("decode_error: {err}")),
        };

        if !Self::text_index_state_matches_spec(engine.tag_key(), &state) {
            return (false, "incompatible".to_string());
        }

        if namespace_filter.is_none()
            && (state.record_count != expected_counts.record_count
                || state.posting_entries != expected_counts.posting_entries
                || state.doc_stats_entries != expected_counts.doc_stats_entries
                || state.term_stats_entries != expected_counts.term_stats_entries
                || state.namespace_stats_entries != expected_counts.namespace_stats_entries)
        {
            return (false, "count_mismatch".to_string());
        }

        (true, "current".to_string())
    }

    pub(crate) fn build_text_index_audit_report_deep(
        engine: &StorageEngine,
        namespace_filter: Option<&str>,
    ) -> Result<TextIndexAuditReport> {
        let started = Instant::now();
        let spec = crate::text_index::TextIndexSpec::current(engine.tag_key());
        let expected = Self::expected_text_index_entries(engine, namespace_filter)?;
        let actual: BTreeMap<Vec<u8>, Vec<u8>> = engine
            .scan_partition(BackendPartition::TextIndex)?
            .into_iter()
            .filter(|(key, _value)| {
                namespace_filter
                    .map(|namespace| {
                        crate::text_index::text_index_key_belongs_to_namespace(
                            engine.tag_key(),
                            key,
                            namespace,
                        )
                    })
                    .unwrap_or(true)
            })
            .collect();

        let mut missing_entries = 0u64;
        let mut unexpected_entries = 0u64;
        let mut value_mismatches = 0u64;
        let mut unreadable_entries = 0u64;
        let mut position_errors = 0u64;
        let mut tf_errors = 0u64;
        let mut df_errors = 0u64;
        let mut doc_len_errors = 0u64;
        let mut logical_corruptions = 0u64;

        for (key, value) in &expected.entries {
            match actual.get(key) {
                Some(actual_value) if actual_value == value => {}
                Some(actual_value) => {
                    value_mismatches += 1;
                    if !Self::text_index_value_readable(key, actual_value) {
                        unreadable_entries += 1;
                    } else if crate::text_index::is_doc_stats_key(key) {
                        if let (Ok(expected_stats), Ok(actual_stats)) = (
                            crate::text_index::decode_doc_stats(value),
                            crate::text_index::decode_doc_stats(actual_value),
                        ) {
                            if expected_stats.doc_len != actual_stats.doc_len {
                                doc_len_errors += 1;
                            } else {
                                logical_corruptions += 1;
                            }
                        }
                    } else if crate::text_index::is_term_stats_key(key) {
                        if let (Ok(expected_stats), Ok(actual_stats)) = (
                            crate::text_index::decode_term_stats(value),
                            crate::text_index::decode_term_stats(actual_value),
                        ) {
                            if expected_stats.df != actual_stats.df {
                                df_errors += 1;
                            } else {
                                logical_corruptions += 1;
                            }
                        }
                    } else if !crate::text_index::is_internal_key(key) {
                        if let (Ok(expected_posting), Ok(actual_posting)) = (
                            crate::text_index::decode_posting(value),
                            crate::text_index::decode_posting(actual_value),
                        ) {
                            if expected_posting.tf != actual_posting.tf {
                                tf_errors += 1;
                            }
                            if expected_posting.positions != actual_posting.positions {
                                position_errors += 1;
                            }
                            if expected_posting.tf == actual_posting.tf
                                && expected_posting.positions == actual_posting.positions
                            {
                                logical_corruptions += 1;
                            }
                        }
                    } else {
                        logical_corruptions += 1;
                    }
                }
                None => missing_entries += 1,
            }
        }
        for key in actual.keys() {
            if !expected.entries.contains_key(key) {
                unexpected_entries += 1;
                if let Some(value) = actual.get(key) {
                    if !Self::text_index_value_readable(key, value) {
                        unreadable_entries += 1;
                    }
                }
            }
        }

        let (state_valid, state_status) =
            Self::text_index_state_audit_status(engine, expected.counts, namespace_filter);
        let state_mismatches = u64::from(!state_valid);
        let mismatches = missing_entries + unexpected_entries + value_mismatches + state_mismatches;
        let passed = mismatches == 0;
        let mut namespaces_audited: Vec<String> = expected.namespaces.into_iter().collect();
        if namespaces_audited.is_empty() {
            if let Some(namespace) = namespace_filter {
                namespaces_audited.push(namespace.to_string());
            }
        }

        let report = TextIndexAuditReport {
            schema_version: spec.schema_version,
            tokenizer: spec.tokenizer.name.to_string(),
            tokenizer_version: spec.tokenizer.version,
            key_format: spec.key_format.to_string(),
            namespace_filter: namespace_filter.map(ToOwned::to_owned),
            namespaces_audited,
            records_scanned: expected.records_scanned,
            expected_entries: expected.entries.len() as u64,
            actual_entries: actual.len() as u64,
            missing_entries,
            unexpected_entries,
            value_mismatches,
            unreadable_entries,
            mismatches,
            deep_audit: true,
            position_errors,
            tf_errors,
            df_errors,
            doc_len_errors,
            logical_corruptions,
            state_valid,
            state_status,
            duration_ms: started.elapsed().as_millis() as u64,
            passed,
            status: if passed {
                "ok".to_string()
            } else {
                "repair_recommended".to_string()
            },
        };
        crate::metrics::record_text_consistency_audit(!report.passed);
        Ok(report)
    }

    pub(crate) fn build_text_index_audit_report_shallow(
        engine: &StorageEngine,
        namespace_filter: Option<&str>,
    ) -> Result<TextIndexAuditReport> {
        let started = Instant::now();
        let spec = crate::text_index::TextIndexSpec::current(engine.tag_key());
        let expected = Self::expected_text_index_entries(engine, namespace_filter)?;

        let (state_valid, state_status) =
            Self::text_index_state_audit_status(engine, expected.counts, namespace_filter);

        let actual: BTreeSet<Vec<u8>> = engine
            .scan_partition(BackendPartition::TextIndex)?
            .into_iter()
            .filter(|(key, _value)| {
                namespace_filter
                    .map(|namespace| {
                        crate::text_index::text_index_key_belongs_to_namespace(
                            engine.tag_key(),
                            key,
                            namespace,
                        )
                    })
                    .unwrap_or(true)
            })
            .map(|(key, _value)| key)
            .collect();

        let actual_entries = actual.len() as u64;
        let expected_keys: BTreeSet<&Vec<u8>> = expected.entries.keys().collect();
        let missing_entries = expected_keys
            .iter()
            .filter(|key| !actual.contains(**key))
            .count() as u64;
        let unexpected_entries = actual
            .iter()
            .filter(|key| !expected.entries.contains_key(*key))
            .count() as u64;
        let mismatches = missing_entries + unexpected_entries;

        let passed = state_valid && mismatches == 0;

        let mut namespaces_audited: Vec<String> = expected.namespaces.into_iter().collect();
        if namespaces_audited.is_empty() {
            if let Some(namespace) = namespace_filter {
                namespaces_audited.push(namespace.to_string());
            }
        }

        let report = TextIndexAuditReport {
            schema_version: spec.schema_version,
            tokenizer: spec.tokenizer.name.to_string(),
            tokenizer_version: spec.tokenizer.version,
            key_format: spec.key_format.to_string(),
            namespace_filter: namespace_filter.map(ToOwned::to_owned),
            namespaces_audited,
            records_scanned: expected.records_scanned,
            expected_entries: expected.entries.len() as u64,
            actual_entries,
            missing_entries,
            unexpected_entries,
            value_mismatches: 0,
            unreadable_entries: 0,
            mismatches,
            deep_audit: false,
            position_errors: 0,
            tf_errors: 0,
            df_errors: 0,
            doc_len_errors: 0,
            logical_corruptions: 0,
            state_valid,
            state_status,
            duration_ms: started.elapsed().as_millis() as u64,
            passed,
            status: if passed {
                "ok".to_string()
            } else {
                "repair_recommended".to_string()
            },
        };
        crate::metrics::record_text_consistency_audit(!report.passed);
        Ok(report)
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use crate::backend::BackendPartition;
    use crate::sdk::types::{TextIndexCounts, TextIndexState};
    use crate::sdk::Embedded;

    /// A plaintext database's tag key (`FIND-829`): the byte-identical layout.
    const TK: crate::text_index::TagKey = crate::text_index::TagKey::Unkeyed;

    // ─── text_index_value_readable ─────────────────────────────

    #[test]
    fn test_text_index_value_readable_posting() {
        // Non-internal key (posting) with valid value
        let key = b"ns\0token\0key";
        let value = crate::text_index::posting_value(42, 3, &[0, 5, 10]).unwrap();
        assert!(Embedded::text_index_value_readable(key, &value));
    }

    #[test]
    fn test_text_index_value_readable_posting_corrupted() {
        let key = b"ns\0token\0key";
        assert!(!Embedded::text_index_value_readable(
            key,
            b"not-valid-posting"
        ));
    }

    #[test]
    fn test_text_index_value_readable_term_stats() {
        let key = crate::text_index::term_stats_key(&TK, "myns", "hello");
        let value = crate::text_index::term_stats_value(5).unwrap();
        assert!(Embedded::text_index_value_readable(&key, &value));
    }

    #[test]
    fn test_text_index_value_readable_term_stats_corrupted() {
        let key = crate::text_index::term_stats_key(&TK, "myns", "hello");
        assert!(!Embedded::text_index_value_readable(&key, &[]));
    }

    #[test]
    fn test_text_index_value_readable_doc_stats() {
        let key = crate::text_index::doc_stats_key(&TK, "myns", "mykey");
        let value = crate::text_index::doc_stats_value(100, 20).unwrap();
        assert!(Embedded::text_index_value_readable(&key, &value));
    }

    #[test]
    fn test_text_index_value_readable_namespace_stats() {
        let key = crate::text_index::namespace_stats_key(&TK, "myns");
        let value = crate::text_index::namespace_stats_value(10, 500).unwrap();
        assert!(Embedded::text_index_value_readable(&key, &value));
    }

    #[test]
    fn test_text_index_value_readable_unknown_internal_key() {
        let key = b"\xffvanta_text_v4\0unknown\0data";
        let value = b"whatever";
        assert!(!Embedded::text_index_value_readable(key, value));
    }

    // ─── text_index_state_audit_status ─────────────────────────

    fn in_memory_engine() -> crate::storage::StorageEngine {
        crate::storage::StorageEngine::open_with_config(
            ":memory:",
            Some(crate::config::Config {
                backend_kind: crate::backend::BackendKind::InMemory,
                ..Default::default()
            }),
        )
        .expect("in-memory engine")
    }

    #[test]
    fn test_text_index_state_audit_status_missing() {
        let engine = in_memory_engine();
        let counts = TextIndexCounts::default();
        let (valid, status) = Embedded::text_index_state_audit_status(&engine, counts, None);
        assert!(!valid);
        assert_eq!(status, "missing");
    }

    #[test]
    fn test_text_index_state_audit_status_current() {
        let engine = in_memory_engine();
        let counts = TextIndexCounts::default();
        // Write a valid matching state
        let state = Embedded::fresh_text_index_state(&TK, counts);
        Embedded::write_text_index_state(&engine, &state).unwrap();

        let (valid, status) = Embedded::text_index_state_audit_status(&engine, counts, None);
        assert!(valid);
        assert_eq!(status, "current");
    }

    #[test]
    fn test_text_index_state_audit_status_count_mismatch() {
        let engine = in_memory_engine();
        let state_counts = TextIndexCounts {
            record_count: 5,
            ..Default::default()
        };
        let state = Embedded::fresh_text_index_state(&TK, state_counts);
        Embedded::write_text_index_state(&engine, &state).unwrap();

        // Pass different expected counts
        let expected_counts = TextIndexCounts {
            record_count: 10,
            ..Default::default()
        };
        let (valid, status) =
            Embedded::text_index_state_audit_status(&engine, expected_counts, None);
        assert!(!valid);
        assert_eq!(status, "count_mismatch");
    }

    #[test]
    fn test_text_index_state_audit_status_decode_error() {
        let engine = in_memory_engine();
        // Garbage bytes that cannot be deserialized as TextIndexState
        engine
            .put_to_partition(
                BackendPartition::InternalMetadata,
                crate::sdk::serialization::TEXT_INDEX_STATE_KEY,
                b"this-is-not-valid-postcard-data",
            )
            .expect("put garbage state");
        let counts = TextIndexCounts::default();
        let (valid, status) = Embedded::text_index_state_audit_status(&engine, counts, None);
        assert!(!valid);
        assert!(
            status.starts_with("decode_error"),
            "expected decode_error, got {status}"
        );
    }

    #[test]
    fn test_text_index_state_audit_status_incompatible() {
        let engine = in_memory_engine();
        // Write a state with mismatched schema_version/tokenizer
        let bad_state = TextIndexState {
            schema_version: 999,
            tokenizer: "wrong-tokenizer".into(),
            tokenizer_version: 0,
            key_format: "unknown".into(),
            rebuilt_at_ms: 0,
            record_count: 0,
            posting_entries: 0,
            doc_stats_entries: 0,
            term_stats_entries: 0,
            namespace_stats_entries: 0,
        };
        Embedded::write_text_index_state(&engine, &bad_state).unwrap();
        let counts = TextIndexCounts::default();
        let (valid, status) = Embedded::text_index_state_audit_status(&engine, counts, None);
        assert!(!valid);
        assert_eq!(status, "incompatible");
    }

    #[test]
    fn test_text_index_state_audit_status_namespace_filter_skips_count_check() {
        let engine = in_memory_engine();
        // State with record_count=5
        let state_counts = TextIndexCounts {
            record_count: 5,
            ..Default::default()
        };
        let state = Embedded::fresh_text_index_state(&TK, state_counts);
        Embedded::write_text_index_state(&engine, &state).unwrap();
        // Expected counts differ (10 vs 5), but namespace_filter is Some(...)
        // so the count_mismatch check is skipped → returns "current"
        let expected_counts = TextIndexCounts {
            record_count: 10,
            ..Default::default()
        };
        let (valid, status) =
            Embedded::text_index_state_audit_status(&engine, expected_counts, Some("myns"));
        assert!(
            valid,
            "expected valid when namespace_filter skips count check"
        );
        assert_eq!(status, "current");
    }

    // ─── text_index_value_readable (corrupted internal keys) ───

    #[test]
    fn test_text_index_value_readable_doc_stats_corrupted() {
        let key = crate::text_index::doc_stats_key(&TK, "myns", "mykey");
        assert!(!Embedded::text_index_value_readable(&key, b""));
    }

    #[test]
    fn test_text_index_value_readable_namespace_stats_corrupted() {
        let key = crate::text_index::namespace_stats_key(&TK, "myns");
        assert!(!Embedded::text_index_value_readable(&key, b""));
    }

    // ─── text_index_state_audit_status (individual count mismatches) ──

    #[test]
    fn test_text_index_state_audit_status_posting_entries_mismatch() {
        let engine = in_memory_engine();
        let state_counts = TextIndexCounts {
            posting_entries: 5,
            ..Default::default()
        };
        let state = Embedded::fresh_text_index_state(&TK, state_counts);
        Embedded::write_text_index_state(&engine, &state).unwrap();
        let expected_counts = TextIndexCounts {
            posting_entries: 10,
            ..Default::default()
        };
        let (valid, status) =
            Embedded::text_index_state_audit_status(&engine, expected_counts, None);
        assert!(!valid);
        assert_eq!(status, "count_mismatch");
    }

    #[test]
    fn test_text_index_state_audit_status_doc_stats_entries_mismatch() {
        let engine = in_memory_engine();
        let state_counts = TextIndexCounts {
            doc_stats_entries: 3,
            ..Default::default()
        };
        let state = Embedded::fresh_text_index_state(&TK, state_counts);
        Embedded::write_text_index_state(&engine, &state).unwrap();
        let expected_counts = TextIndexCounts {
            doc_stats_entries: 7,
            ..Default::default()
        };
        let (valid, status) =
            Embedded::text_index_state_audit_status(&engine, expected_counts, None);
        assert!(!valid);
        assert_eq!(status, "count_mismatch");
    }

    #[test]
    fn test_text_index_state_audit_status_term_stats_entries_mismatch() {
        let engine = in_memory_engine();
        let state_counts = TextIndexCounts {
            term_stats_entries: 2,
            ..Default::default()
        };
        let state = Embedded::fresh_text_index_state(&TK, state_counts);
        Embedded::write_text_index_state(&engine, &state).unwrap();
        let expected_counts = TextIndexCounts {
            term_stats_entries: 5,
            ..Default::default()
        };
        let (valid, status) =
            Embedded::text_index_state_audit_status(&engine, expected_counts, None);
        assert!(!valid);
        assert_eq!(status, "count_mismatch");
    }

    #[test]
    fn test_text_index_state_audit_status_namespace_stats_entries_mismatch() {
        let engine = in_memory_engine();
        let state_counts = TextIndexCounts {
            namespace_stats_entries: 1,
            ..Default::default()
        };
        let state = Embedded::fresh_text_index_state(&TK, state_counts);
        Embedded::write_text_index_state(&engine, &state).unwrap();
        let expected_counts = TextIndexCounts {
            namespace_stats_entries: 3,
            ..Default::default()
        };
        let (valid, status) =
            Embedded::text_index_state_audit_status(&engine, expected_counts, None);
        assert!(!valid);
        assert_eq!(status, "count_mismatch");
    }

    // ─── rebuild_text_index_with_report ──────────────────────

    #[test]
    fn test_rebuild_text_index_with_report_empty() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        let report = db.rebuild_text_index_with_report().unwrap();
        assert_eq!(report.record_count, 0);
        assert_eq!(report.posting_entries, 0);
        assert_eq!(report.doc_stats_entries, 0);
        assert_eq!(report.term_stats_entries, 0);
        assert_eq!(report.namespace_stats_entries, 0);
    }

    #[test]
    fn test_rebuild_text_index_with_report_with_data() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        db.put(crate::sdk::MemoryInput::new("ns1", "k1", "hello world"))
            .unwrap();
        db.put(crate::sdk::MemoryInput::new("ns1", "k2", "foo bar baz"))
            .unwrap();

        let report = db.rebuild_text_index_with_report().unwrap();
        assert_eq!(report.record_count, 2);
        assert!(report.posting_entries > 0);
        assert_eq!(report.doc_stats_entries, 2);
        assert!(report.term_stats_entries > 0);
        assert!(report.namespace_stats_entries > 0);
    }

    #[test]
    fn test_rebuild_text_index_with_report_checks_exact_counts() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        // "hello world" has 2 tokens → 2 postings, 2 term stats, 1 doc stats, 1 namespace
        db.put(crate::sdk::MemoryInput::new("ns1", "k1", "hello world"))
            .unwrap();

        let report = db.rebuild_text_index_with_report().unwrap();
        assert_eq!(report.record_count, 1);
        assert_eq!(report.posting_entries, 2);
        assert_eq!(report.doc_stats_entries, 1);
        assert_eq!(report.term_stats_entries, 2);
        assert_eq!(report.namespace_stats_entries, 1);
    }

    // ─── FIND-513: v3 (clear-key) → v4 (blind key) migration ──

    /// `FIND-513`: an index written by the clear-key layout (v3) must rebuild
    /// itself on reopen — the marker and the key format both changed, and the
    /// old prefix is discarded — and answer the same query afterwards.
    ///
    /// Without the rebuild the blind lookups would return **zero** results in
    /// silence, which is worse than the leak.
    #[test]
    fn f513_v3_index_rebuilds_to_the_same_search_result() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("db").to_string_lossy().to_string();
        let open = || {
            crate::sdk::Embedded::open_with_config(crate::config::Config {
                storage_path: path.clone(),
                ..Default::default()
            })
            .expect("open db")
        };

        let db = open();
        db.put(crate::sdk::MemoryInput::new("ns1", "k1", "hello world"))
            .unwrap();
        db.put(crate::sdk::MemoryInput::new("ns1", "k2", "goodbye world"))
            .unwrap();
        let before: Vec<String> = db
            .search(crate::sdk::types::MemorySearchRequest {
                namespace: "ns1".into(),
                text_query: Some("world".into()),
                top_k: 10,
                ..Default::default()
            })
            .expect("text search before")
            .into_iter()
            .map(|hit| hit.record.key)
            .collect();
        assert_eq!(before.len(), 2, "both records mention 'world'");

        // Simulate an index left behind by the clear-key layout: the old
        // marker prefix carrying a readable token, plus a v3 state record.
        let engine = db.engine_handle().unwrap();
        engine
            .put_to_partition(
                BackendPartition::TextIndex,
                b"ns1\0world\0k1",
                &crate::text_index::posting_value(1, 1, &[1]).unwrap(),
            )
            .unwrap();
        let mut state = Embedded::load_text_index_state(&engine)
            .unwrap()
            .expect("index state");
        state.schema_version = 3;
        state.key_format = "namespace\\0token\\0key".into();
        Embedded::write_text_index_state(&engine, &state).unwrap();
        drop(engine);
        drop(db);

        // Reopen: `ensure_indexes_current` sees the incompatible state and
        // rebuilds the text index from the canonical records.
        let db = open();
        let state = Embedded::load_text_index_state(&db.engine_handle().unwrap())
            .unwrap()
            .expect("index state");
        assert!(
            Embedded::text_index_state_matches_spec(&TK, &state),
            "the reopen must leave a current text-index state"
        );

        let keys: Vec<Vec<u8>> = db
            .engine_handle()
            .unwrap()
            .scan_partition(BackendPartition::TextIndex)
            .unwrap()
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        assert!(
            !keys.iter().any(|key| key.windows(5).any(|w| w == b"world")),
            "the v3 clear-token keys must be gone: {keys:?}"
        );

        let after: Vec<String> = db
            .search(crate::sdk::types::MemorySearchRequest {
                namespace: "ns1".into(),
                text_query: Some("world".into()),
                top_k: 10,
                ..Default::default()
            })
            .expect("text search after")
            .into_iter()
            .map(|hit| hit.record.key)
            .collect();
        let mut before_sorted = before;
        let mut after_sorted = after;
        before_sorted.sort();
        after_sorted.sort();
        assert_eq!(before_sorted, after_sorted);
    }

    // ─── FIND-830: v1 (clear-key) derived/sparse → v2 (blind key) ──

    /// `FIND-830`: an index written by the clear-key layout must be **rejected**
    /// on reopen, rebuilt from canonical data, and answer the same queries —
    /// derive/payload/sparse state carries the layout in `schema_version`, so a
    /// bump is the marker (same mechanism `FIND-513` used for the text index).
    ///
    /// Two halves, same tempdir: (1) only the state is downgraded to v1 → the
    /// reopen must leave a current state and the same results; (2) a v1 key
    /// with the record key in clear is present in all three partitions → the
    /// rebuild must wipe it.
    #[test]
    fn f830_clear_key_indexes_are_rejected_and_rebuilt() {
        use crate::backend::BackendPartition;

        const CLEAR_KEY: &str = "invoice-0001";
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("db").to_string_lossy().to_string();
        let open = || {
            crate::sdk::Embedded::open_with_config(crate::config::Config {
                storage_path: path.clone(),
                ..Default::default()
            })
            .expect("open db")
        };

        let text_results = |db: &crate::sdk::Embedded| {
            let mut keys: Vec<String> = db
                .search(crate::sdk::types::MemorySearchRequest {
                    namespace: "ns1".into(),
                    text_query: Some("world".into()),
                    top_k: 10,
                    ..Default::default()
                })
                .expect("text search")
                .into_iter()
                .map(|hit| hit.record.key)
                .collect();
            keys.sort();
            keys
        };
        let filtered_results = |db: &crate::sdk::Embedded| {
            let mut keys: Vec<String> = db
                .list(
                    "ns1",
                    crate::sdk::types::MemoryListOptions {
                        filter_ops: Some(vec![crate::sdk::types::MemoryFilterItem {
                            field: "status".into(),
                            op: crate::sdk::types::FilterOp::Eq,
                            value: crate::sdk::types::Value::String("ready".into()),
                        }]),
                        limit: 10,
                        ..Default::default()
                    },
                )
                .expect("filtered list")
                .records
                .into_iter()
                .map(|record| record.key)
                .collect();
            keys.sort();
            keys
        };
        let sparse_results = |db: &crate::sdk::Embedded| {
            let mut keys: Vec<String> = db
                .search(crate::sdk::types::MemorySearchRequest {
                    namespace: "ns1".into(),
                    query_sparse: Some(crate::node::SparseVector(
                        std::collections::BTreeMap::from([(3u32, 1.0f32)]),
                    )),
                    top_k: 10,
                    ..Default::default()
                })
                .expect("sparse search")
                .into_iter()
                .map(|hit| hit.record.key)
                .collect();
            keys.sort();
            keys
        };
        let clear_key_hits = |engine: &crate::storage::StorageEngine| {
            let mut hits = Vec::new();
            for partition in [
                BackendPartition::NamespaceIndex,
                BackendPartition::PayloadIndex,
                BackendPartition::SparseIndex,
            ] {
                let count = engine
                    .scan_partition(partition)
                    .unwrap()
                    .into_iter()
                    .filter(|(key, _)| {
                        key.windows(CLEAR_KEY.len())
                            .any(|window| window == CLEAR_KEY.as_bytes())
                    })
                    .count();
                hits.push((
                    partition,
                    count,
                    engine.scan_partition(partition).unwrap().len(),
                ));
            }
            hits
        };

        let db = open();
        let mut first = crate::sdk::MemoryInput::new("ns1", CLEAR_KEY, "hello world");
        first.metadata.insert(
            "status".into(),
            crate::sdk::types::Value::String("ready".into()),
        );
        first.sparse_vector = Some(crate::node::SparseVector(std::collections::BTreeMap::from(
            [(3u32, 1.0f32)],
        )));
        db.put(first).unwrap();
        let mut second = crate::sdk::MemoryInput::new("ns1", "invoice-0002", "goodbye world");
        second.metadata.insert(
            "status".into(),
            crate::sdk::types::Value::String("ready".into()),
        );
        db.put(second).unwrap();

        let text_before = text_results(&db);
        let filtered_before = filtered_results(&db);
        let sparse_before = sparse_results(&db);
        assert_eq!(text_before.len(), 2, "both records mention 'world'");
        assert_eq!(filtered_before.len(), 2, "both records are 'ready'");
        assert_eq!(sparse_before, vec![CLEAR_KEY.to_string()], "one sparse hit");

        // (1) An index whose layout marker is v1 (and nothing else) is stale.
        let engine = db.engine_handle().unwrap();
        let mut derived = Embedded::load_derived_index_state(&engine)
            .unwrap()
            .expect("derived state");
        derived.schema_version = 1;
        Embedded::write_derived_index_state(&engine, &derived).unwrap();
        let mut sparse = Embedded::load_sparse_index_state(&engine)
            .unwrap()
            .expect("sparse state");
        sparse.schema_version = 1;
        Embedded::write_sparse_index_state(&engine, &sparse).unwrap();
        drop(engine);
        drop(db);

        let db = open();
        let engine = db.engine_handle().unwrap();
        assert_eq!(
            Embedded::load_derived_index_state(&engine)
                .unwrap()
                .expect("derived state")
                .schema_version,
            crate::sdk::serialization::DERIVED_INDEX_SCHEMA_VERSION,
            "the v1 derived state must be rejected, not read as current"
        );
        assert_eq!(
            Embedded::load_sparse_index_state(&engine)
                .unwrap()
                .expect("sparse state")
                .schema_version,
            crate::sdk::serialization::SPARSE_INDEX_SCHEMA_VERSION,
            "the v1 sparse state must be rejected, not read as current"
        );
        assert_eq!(text_results(&db), text_before);
        assert_eq!(filtered_results(&db), filtered_before);
        assert_eq!(sparse_results(&db), sparse_before);

        // (2) A clear-key entry left behind by the v1 layout is wiped, in all
        // three partitions, and the queries still answer the same.
        for (partition, key) in [
            (
                BackendPartition::NamespaceIndex,
                b"ns1\0invoice-0001".to_vec(),
            ),
            (
                BackendPartition::PayloadIndex,
                b"ns1\0status\0s:ready\0invoice-0001".to_vec(),
            ),
            (
                BackendPartition::SparseIndex,
                b"v1\0ns1\0\x03\0\0\0\0invoice-0001".to_vec(),
            ),
        ] {
            engine
                .put_to_partition(
                    partition,
                    &key,
                    &crate::sdk::serialization::node_id_bytes(1),
                )
                .unwrap();
        }
        drop(engine);
        drop(db);

        let db = open();
        let engine = db.engine_handle().unwrap();
        let hits = clear_key_hits(&engine);
        assert!(
            hits.iter()
                .all(|(_, hits, entries)| *hits == 0 && *entries > 0),
            "the v1 clear keys must be gone from a populated index: {hits:?}"
        );
        assert_eq!(text_results(&db), text_before);
        assert_eq!(filtered_results(&db), filtered_before);
        assert_eq!(sparse_results(&db), sparse_before);
    }

    // ─── FIND-812: a rebuild never drops a row it could not read ───

    /// `FIND-812`, face 1: a row whose **side storage** is unreadable (the
    /// FIND's torn header/vector) is still a row — the rebuild keeps its id in
    /// the index, and the corruption is counted and reported with the id.
    ///
    /// Before the fix `materialize_uncached` mapped "header unreadable" to
    /// `Ok(None)`, `scan_nodes()` therefore skipped the record, and the rebuild
    /// — which deletes the partition first — erased a live row from every read.
    #[test]
    fn f812_rebuild_keeps_a_row_with_a_corrupt_header() {
        use crate::node::FilterBitset;
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        db.put(crate::sdk::MemoryInput::new("ns1", "healthy", "alpha beta"))
            .unwrap();
        let corrupt = db
            .put(crate::sdk::MemoryInput::new(
                "ns1",
                "corrupt",
                "gamma delta",
            ))
            .unwrap()
            .node_id;

        // Point the corrupt record at a header slot that does not exist: the
        // backend row stays intact, only the vstore side is unusable.
        let engine = db.engine_handle().unwrap();
        let hnsw = engine.indexes.hnsw.load();
        hnsw.remove_node(corrupt);
        hnsw.add_node(
            corrupt,
            FilterBitset::new(),
            crate::node::VectorRepresentations::None,
            crate::lsm::pack_offset(0, 1 << 40),
        )
        .unwrap();
        assert!(
            matches!(
                engine.materialize_uncached(corrupt).unwrap(),
                crate::storage::engine::get::Materialized::Degraded { .. }
            ),
            "a corrupt header must not look like an absent row"
        );

        let report = db.rebuild_text_index_with_report().unwrap();
        assert_eq!(report.corrupt_rows, 1, "the corruption is counted");
        assert_eq!(report.record_count, 2, "both rows still count");

        // The id stays in the index: its postings are rebuilt from the
        // metadata row the backend still holds.
        let engine = db.engine_handle().unwrap();
        let mut indexed_ids: Vec<u128> = Vec::new();
        let mut postings = 0usize;
        for (key, value) in engine.scan_partition(BackendPartition::TextIndex).unwrap() {
            if crate::text_index::is_internal_key(&key) {
                continue;
            }
            postings += 1;
            let posting = crate::text_index::decode_posting(&value).expect("posting decodes");
            if !indexed_ids.contains(&posting.node_id) {
                indexed_ids.push(posting.node_id);
            }
        }
        assert_eq!(postings, 4, "both records' postings are rebuilt");
        assert!(
            indexed_ids.contains(&corrupt),
            "the corrupt row's id is still indexed (FIND-812)"
        );

        // The healthy row is still served end to end.
        let hits = db
            .search(crate::sdk::types::MemorySearchRequest {
                namespace: "ns1".into(),
                text_query: Some("alpha".into()),
                top_k: 10,
                ..Default::default()
            })
            .expect("text search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].record.key, "healthy");
    }

    /// `FIND-812`, third face: a row **deleted inside a transaction** keeps its
    /// metadata row on purpose (`deleted_by_txn`) and loses its index offset.
    /// Treating that as "not indexed" and re-indexing it would resurrect a
    /// deleted record in the text, derived and sparse indexes.
    #[test]
    fn f812_rebuild_purges_a_row_deleted_by_a_transaction() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        db.put(crate::sdk::MemoryInput::new("ns1", "kept", "alpha beta"))
            .unwrap();
        let doomed = db
            .put(crate::sdk::MemoryInput::new("ns1", "doomed", "gamma delta"))
            .unwrap()
            .node_id;

        let engine = db.engine_handle().unwrap();
        let txn = engine.begin_transaction().unwrap();
        engine.delete_in_txn(doomed, "test", txn).unwrap();
        engine.commit_transaction(txn).unwrap();
        assert!(
            engine.lookup_index_offset(doomed).is_none(),
            "a committed delete drops the index offset"
        );
        assert!(
            matches!(
                engine.materialize_uncached(doomed).unwrap(),
                crate::storage::engine::get::Materialized::Gap(
                    crate::storage::engine::get::RowGap::Tombstoned
                )
            ),
            "a transactional delete must read as tombstoned, not as not-indexed"
        );

        let report = db.rebuild_text_index_with_report().unwrap();
        assert_eq!(report.record_count, 1, "the deleted row is not re-indexed");
        assert!(
            db.search(crate::sdk::types::MemorySearchRequest {
                namespace: "ns1".into(),
                text_query: Some("gamma".into()),
                top_k: 10,
                ..Default::default()
            })
            .expect("text search")
            .is_empty(),
            "the deleted row does not come back into the index"
        );
    }

    /// `FIND-812`, face 4: a row the backend holds that the vector index never
    /// saw. This is the **most reachable** of the four — `batch_should_insert_hnsw`
    /// leaves whole `put_batch` chunks without an HNSW entry — and pre-fix
    /// `scan_nodes()` dropped them, so a bulk import silently lost its postings.
    #[test]
    fn f812_rebuild_keeps_a_row_the_index_never_saw() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        let orphan = db
            .put(crate::sdk::MemoryInput::new("ns1", "orphan", "gamma delta"))
            .unwrap()
            .node_id;

        // The vector index forgets the id; the backend row stays live (no
        // transaction marker).
        let engine = db.engine_handle().unwrap();
        engine.indexes.hnsw.load().remove_node(orphan);
        assert!(
            matches!(
                engine.materialize_uncached(orphan).unwrap(),
                crate::storage::engine::get::Materialized::Degraded {
                    gap: crate::storage::engine::get::RowGap::NotIndexed,
                    ..
                }
            ),
            "a row with no index offset must read as not-indexed, not as absent"
        );

        let report = db.rebuild_text_index_with_report().unwrap();
        assert_eq!(report.corrupt_rows, 1, "the row is counted and reported");
        assert_eq!(report.record_count, 1, "the row is still a record");
        assert_eq!(
            report.posting_entries, 2,
            "its postings are rebuilt from the metadata row"
        );
        assert!(
            db.search(crate::sdk::types::MemorySearchRequest {
                namespace: "ns1".into(),
                text_query: Some("gamma".into()),
                top_k: 10,
                ..Default::default()
            })
            .expect("text search")
            .is_empty(),
            "the id is indexed but not served: `get_many` cannot materialize it \
             (declared in the task file, not a promise of this fix)"
        );
    }

    /// `FIND-812` / `C1`: the **sparse** rebuild enumerates the same row set, so
    /// a row invisible to `scan_nodes()` keeps its sparse postings and a second
    /// `ensure` is a no-op instead of wiping and rewriting the partition.
    #[test]
    fn f812_sparse_rebuild_keeps_a_row_the_index_never_saw() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        let mut input = crate::sdk::MemoryInput::new("ns1", "orphan", "gamma delta");
        let mut sparse = crate::node::SparseVector::new();
        sparse.insert(3, 0.5);
        sparse.insert(7, 0.25);
        input.sparse_vector = Some(sparse);
        let orphan = db.put(input).unwrap().node_id;

        let engine = db.engine_handle().unwrap();
        engine.indexes.hnsw.load().remove_node(orphan);

        let report = db.rebuild_sparse_index_with_report().unwrap();
        assert_eq!(
            report.record_count, 1,
            "the row is in the row set even though `scan_nodes()` drops it"
        );
        assert_eq!(report.posting_entries, 2, "its 2 sparse postings are kept");

        // A second reconcile must not rewrite the partition (the pre-fix
        // mismatch between expected and rebuilt counts rewrote it every open).
        let state_before = Embedded::load_sparse_index_state(&engine)
            .unwrap()
            .expect("sparse state");
        std::thread::sleep(std::time::Duration::from_millis(5));
        db.ensure_indexes_current().unwrap();
        let state_after = Embedded::load_sparse_index_state(&engine)
            .unwrap()
            .expect("sparse state");
        assert_eq!(
            state_before.rebuilt_at_ms, state_after.rebuilt_at_ms,
            "a second ensure must be a no-op, not a rebuild storm"
        );
    }

    /// `FIND-812`, face 2: a row the backend really lost is purged — that is
    /// the one case where dropping the id is right.
    #[test]
    fn f812_rebuild_purges_a_row_the_backend_lost() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        db.put(crate::sdk::MemoryInput::new("ns1", "kept", "alpha beta"))
            .unwrap();
        let gone = db
            .put(crate::sdk::MemoryInput::new("ns1", "gone", "gamma delta"))
            .unwrap()
            .node_id;

        // The backend row disappears (the only positive proof of absence).
        db.engine_handle()
            .unwrap()
            .backend
            .delete(BackendPartition::Default, &gone.to_le_bytes())
            .unwrap();

        let report = db.rebuild_text_index_with_report().unwrap();
        assert_eq!(report.corrupt_rows, 0, "absence is not corruption");
        assert_eq!(report.record_count, 1);

        let keys: Vec<Vec<u8>> = db
            .engine_handle()
            .unwrap()
            .scan_partition(BackendPartition::TextIndex)
            .unwrap()
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        // postings + the kept row's doc stats + term stats (alpha, beta) + ns.
        assert_eq!(keys.len(), report.posting_entries as usize + 1 + 2 + 1);
        assert!(
            db.search(crate::sdk::types::MemorySearchRequest {
                namespace: "ns1".into(),
                text_query: Some("gamma".into()),
                top_k: 10,
                ..Default::default()
            })
            .expect("text search")
            .is_empty(),
            "the absent row is purged from the index"
        );
    }

    // ─── rebuild_derived_indexes_with_report ─────────────────

    #[test]
    fn test_rebuild_derived_indexes_with_report_empty() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        let report = db.rebuild_derived_indexes_with_report().unwrap();
        assert_eq!(report.record_count, 0);
        assert_eq!(report.namespace_entries, 0);
        assert_eq!(report.payload_entries, 0);
    }

    #[test]
    fn test_rebuild_derived_indexes_with_report_with_data() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        db.put(crate::sdk::MemoryInput::new("ns1", "k1", "hello"))
            .unwrap();
        db.put(crate::sdk::MemoryInput::new("ns1", "k2", "world"))
            .unwrap();

        let report = db.rebuild_derived_indexes_with_report().unwrap();
        assert_eq!(report.record_count, 2);
        assert_eq!(report.namespace_entries, 2);
        // payload_entries is 0 because MemoryInput::new has no custom metadata
        assert_eq!(report.payload_entries, 0);
    }

    // ─── build_text_index_audit_report_deep ──────────────────

    #[test]
    fn test_build_text_index_audit_report_deep_empty() {
        let engine = std::sync::Arc::new(in_memory_engine());
        // Pre-write a valid state so audit passes on an empty index
        let state = Embedded::fresh_text_index_state(&TK, TextIndexCounts::default());
        Embedded::write_text_index_state(&engine, &state).unwrap();
        let report = Embedded::build_text_index_audit_report_deep(&engine, None).unwrap();
        assert!(
            report.passed,
            "expected passed, got status: {}",
            report.status
        );
        assert_eq!(report.records_scanned, 0);
        assert!(report.deep_audit);
        assert_eq!(report.state_status, "current");
    }

    #[test]
    fn test_build_text_index_audit_report_deep_with_data() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        db.put(crate::sdk::MemoryInput::new("ns1", "k1", "hello world"))
            .unwrap();
        db.put(crate::sdk::MemoryInput::new("ns1", "k2", "foo bar baz"))
            .unwrap();

        // Rebuild to ensure fresh, consistent state
        db.rebuild_text_index_with_report().unwrap();

        let engine = db.engine_handle().unwrap();
        let report = Embedded::build_text_index_audit_report_deep(&engine, None).unwrap();
        assert!(
            report.passed,
            "expected passed, got status: {}",
            report.status
        );
        assert_eq!(report.records_scanned, 2);
        assert!(report.deep_audit);
    }

    #[test]
    fn test_build_text_index_audit_report_deep_with_namespace_filter() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        db.put(crate::sdk::MemoryInput::new("ns1", "k1", "hello"))
            .unwrap();
        db.put(crate::sdk::MemoryInput::new("ns2", "k2", "world"))
            .unwrap();

        db.rebuild_text_index_with_report().unwrap();
        let engine = db.engine_handle().unwrap();
        let report = Embedded::build_text_index_audit_report_deep(&engine, Some("ns1")).unwrap();
        // With namespace_filter count check is skipped → state stays valid
        assert!(
            report.passed,
            "expected passed, got status: {}",
            report.status
        );
        assert_eq!(report.namespace_filter.as_deref(), Some("ns1"));
    }

    // ─── build_text_index_audit_report_shallow ────────────────

    #[test]
    fn test_build_text_index_audit_report_shallow_empty() {
        let engine = std::sync::Arc::new(in_memory_engine());
        let state = Embedded::fresh_text_index_state(&TK, TextIndexCounts::default());
        Embedded::write_text_index_state(&engine, &state).unwrap();
        let report = Embedded::build_text_index_audit_report_shallow(&engine, None).unwrap();
        assert!(
            report.passed,
            "expected passed, got status: {}",
            report.status
        );
        assert!(!report.deep_audit);
        assert_eq!(report.state_status, "current");
    }

    #[test]
    fn test_build_text_index_audit_report_shallow_with_data() {
        let db = crate::sdk::Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        db.put(crate::sdk::MemoryInput::new("ns1", "k1", "hello world"))
            .unwrap();

        db.rebuild_text_index_with_report().unwrap();
        let engine = db.engine_handle().unwrap();
        let report = Embedded::build_text_index_audit_report_shallow(&engine, None).unwrap();
        assert!(
            report.passed,
            "expected passed, got status: {}",
            report.status
        );
        assert!(!report.deep_audit);
    }
}
