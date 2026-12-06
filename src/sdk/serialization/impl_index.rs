//! Derived index state management for `Embedded`.

use super::super::builder::Embedded;
use super::super::types::*;
use super::{namespace_index_key, node_id_bytes, now_ms, payload_index_key};
use crate::backend::{BackendPartition, BackendWriteOp};
use crate::error::{Error, Result};
use crate::node::UnifiedNode;
use crate::storage::StorageEngine;
use std::collections::BTreeMap;
use std::sync::Arc;

impl Embedded {
    /// Reconcile derived, text, and sparse index state against the current
    /// node set. Idempotent: rebuilds only when state is missing, schema
    /// mismatched, or counts disagree; writes fresh empty state otherwise.
    ///
    /// Used by `open_with_config` and by server entrypoints that open a
    /// raw `StorageEngine` (e.g. the MCP stdio server) so that query paths
    /// (`text_query`, hybrid search, text filters) work on fresh databases.
    pub fn ensure_indexes_current(&self) -> Result<()> {
        let engine = self.engine_handle()?;
        // FIND-812: the row set, not `scan_nodes()` — a row whose side storage
        // is corrupt is still a row, and the counts below it decide whether a
        // rebuild runs. Counting it as absent made `get()` and the rebuild
        // disagree forever.
        let nodes = engine.scan_rows_for_rebuild()?.nodes;

        self.ensure_derived_indexes_current_with(&engine, &nodes)?;
        self.ensure_text_index_current_with(&engine, &nodes)?;
        self.ensure_sparse_index_current_with(&engine, &nodes)?;

        Ok(())
    }

    fn ensure_derived_indexes_current_with(
        &self,
        engine: &Arc<StorageEngine>,
        nodes: &[UnifiedNode],
    ) -> Result<()> {
        let state = match Self::load_derived_index_state(engine) {
            Ok(state) => state,
            Err(_) => {
                self.rebuild_derived_indexes_with_report()?;
                return Ok(());
            }
        };

        let canonical_records = Self::count_memory_records_from(nodes);
        let (namespace_entries, payload_entries) = Self::current_derived_index_counts(engine)?;

        let has_state = state.is_some();
        let needs_rebuild = match &state {
            Some(state) => {
                state.schema_version != engine.tag_key().derived_schema_version()
                    || state.record_count != canonical_records
                    || state.namespace_entries != namespace_entries
                    || state.payload_entries != payload_entries
                    || namespace_entries < canonical_records
            }
            None => canonical_records > 0 || namespace_entries > 0 || payload_entries > 0,
        };

        if needs_rebuild {
            self.rebuild_derived_indexes_with_report()?;
        } else if !has_state {
            Self::write_derived_index_state(
                engine,
                &DerivedIndexState {
                    schema_version: engine.tag_key().derived_schema_version(),
                    rebuilt_at_ms: now_ms(),
                    record_count: canonical_records,
                    namespace_entries,
                    payload_entries,
                },
            )?;
        }

        Ok(())
    }

    pub(crate) fn load_derived_index_state(
        engine: &StorageEngine,
    ) -> Result<Option<DerivedIndexState>> {
        let Some(bytes) = engine.get_from_partition(
            BackendPartition::InternalMetadata,
            super::DERIVED_INDEX_STATE_KEY,
        )?
        else {
            return Ok(None);
        };
        postcard::from_bytes(&bytes)
            .map(Some)
            .map_err(Error::serialization)
    }

    pub(crate) fn write_derived_index_state(
        engine: &StorageEngine,
        state: &DerivedIndexState,
    ) -> Result<()> {
        let bytes = postcard::to_allocvec(state).map_err(Error::serialization)?;
        engine.put_to_partition(
            BackendPartition::InternalMetadata,
            super::DERIVED_INDEX_STATE_KEY,
            &bytes,
        )
    }

    fn current_derived_index_counts(engine: &StorageEngine) -> Result<(u64, u64)> {
        // FIND-515: this is the "count" surface the row named — both counts are
        // the **length of a key listing**, and on an encrypted backend the
        // values are AEAD envelopes, so `scan` would open (and discard) one
        // envelope per entry of two whole partitions at every SDK open.
        let namespace_entries = engine
            .backend
            .scan_keys(BackendPartition::NamespaceIndex)?
            .len() as u64;
        let payload_entries = engine
            .backend
            .scan_keys(BackendPartition::PayloadIndex)?
            .len() as u64;
        Ok((namespace_entries, payload_entries))
    }

    pub(crate) fn derived_put_ops(
        tag_key: &crate::text_index::TagKey,
        record: &MemoryRecord,
    ) -> Result<Vec<BackendWriteOp>> {
        let mut ops = Vec::new();
        ops.push(BackendWriteOp::Put {
            partition: BackendPartition::NamespaceIndex,
            key: namespace_index_key(tag_key, &record.namespace, &record.key),
            value: node_id_bytes(record.node_id),
        });

        for (field, value) in &record.metadata {
            for val in value.to_index_values() {
                ops.push(BackendWriteOp::Put {
                    partition: BackendPartition::PayloadIndex,
                    key: payload_index_key(tag_key, &record.namespace, field, &val, &record.key)?,
                    value: node_id_bytes(record.node_id),
                });
            }
        }

        Ok(ops)
    }

    pub(crate) fn derived_delete_ops(
        tag_key: &crate::text_index::TagKey,
        record: &MemoryRecord,
    ) -> Result<Vec<BackendWriteOp>> {
        let mut ops = Vec::new();
        ops.push(BackendWriteOp::Delete {
            partition: BackendPartition::NamespaceIndex,
            key: namespace_index_key(tag_key, &record.namespace, &record.key),
        });

        for (field, value) in &record.metadata {
            for val in value.to_index_values() {
                ops.push(BackendWriteOp::Delete {
                    partition: BackendPartition::PayloadIndex,
                    key: payload_index_key(tag_key, &record.namespace, field, &val, &record.key)?,
                });
            }
        }

        Ok(ops)
    }

    pub(crate) fn replace_derived_indexes(
        &self,
        engine: &StorageEngine,
        previous: Option<&MemoryRecord>,
        current: Option<&MemoryRecord>,
    ) -> Result<()> {
        let mut ops = Vec::new();
        if let Some(previous) = previous {
            ops.extend(Self::derived_delete_ops(engine.tag_key(), previous)?);
        }
        if let Some(current) = current {
            ops.extend(Self::derived_put_ops(engine.tag_key(), current)?);
        }
        let (text_ops, text_report) = Self::text_index_ops_for_replace(engine, previous, current)?;
        ops.extend(text_ops);
        let sparse_ops = super::impl_sparse_index::sparse_index_ops_for_replace(
            engine.tag_key(),
            previous,
            current,
        )?;
        ops.extend(sparse_ops);
        if ops.is_empty() {
            return Ok(());
        }
        engine.write_backend_batch(ops.clone())?;

        Self::apply_text_stats_cache_updates(engine, &ops);

        Self::adjust_derived_index_state_after_replace(engine, previous, current)?;
        Self::adjust_text_index_state_after_replace(engine, previous, current, text_report)?;
        Self::adjust_sparse_index_state_after_replace(engine, previous, current)?;
        crate::metrics::record_text_postings_written(text_report.postings_written);
        Ok(())
    }

    /// Reflect committed TextIndex write ops in the in-memory stats caches
    /// (`engine.cache.text_stats` / `text_ns`), with the watermark eviction
    /// policy. Shared by `replace_derived_indexes`, its batch variant
    /// (FIND-640) and `purge_expired` — the cache update must run AFTER the
    /// backend batch succeeded (a failed write must not poison the cache).
    pub(crate) fn apply_text_stats_cache_updates(engine: &StorageEngine, ops: &[BackendWriteOp]) {
        for op in ops {
            match op {
                BackendWriteOp::Put {
                    partition: BackendPartition::TextIndex,
                    key,
                    value,
                } => {
                    if crate::text_index::is_term_stats_key(key) {
                        if let Some((ns, token)) = Self::parse_term_stats_key(key) {
                            if let Ok(stats) = crate::text_index::decode_term_stats(value) {
                                let mut guard = engine.cache.text_stats.write();
                                guard.insert((ns, token), stats);
                                // ponytail: watermark eviction — drop first half if over limit
                                if guard.len() > crate::config::MAX_TEXT_STATS_CACHE {
                                    let keys: Vec<_> =
                                        guard.keys().take(guard.len() / 2).cloned().collect();
                                    for k in keys {
                                        guard.remove(&k);
                                    }
                                }
                            }
                        }
                    } else if crate::text_index::is_namespace_stats_key(key) {
                        if let Some(ns) = Self::parse_namespace_stats_key(key) {
                            if let Ok(stats) = crate::text_index::decode_namespace_stats(value) {
                                let mut guard = engine.cache.text_ns.write();
                                guard.insert(ns, stats);
                                // ponytail: watermark eviction — drop first half if over limit
                                if guard.len() > crate::config::MAX_TEXT_NS_CACHE {
                                    let keys: Vec<_> =
                                        guard.keys().take(guard.len() / 2).cloned().collect();
                                    for k in keys {
                                        guard.remove(&k);
                                    }
                                }
                            }
                        }
                    }
                }
                BackendWriteOp::Delete {
                    partition: BackendPartition::TextIndex,
                    key,
                } => {
                    if crate::text_index::is_term_stats_key(key) {
                        if let Some((ns, token)) = Self::parse_term_stats_key(key) {
                            let mut guard = engine.cache.text_stats.write();
                            guard.remove(&(ns, token));
                        }
                    } else if crate::text_index::is_namespace_stats_key(key) {
                        if let Some(ns) = Self::parse_namespace_stats_key(key) {
                            let mut guard = engine.cache.text_ns.write();
                            guard.remove(&ns);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// FIND-640: batch counterpart of [`Self::replace_derived_indexes`] —
    /// computes the derived/text/sparse ops for a whole `put_batch` and
    /// commits them in **one** `write_backend_batch`, so the index layer is
    /// atomic across the batch: a failure can no longer leave a prefix of
    /// the records' index entries applied while the rest are missing.
    ///
    /// Stats resolution mirrors `purge_expired`: term/namespace deltas are
    /// netted across ALL (previous, current) pairs before resolving against
    /// the stored stats. This is equivalent to the sequential per-record
    /// replaces the old chunk loop ran — every intermediate write landed in
    /// the same atomic batch anyway — and correctly nets in-batch duplicate
    /// keys (delete-side + put-side cancel where fields overlap).
    ///
    /// `previous[i]` is the delete side for `records[i]` (`None` = fresh
    /// insert). The engine node commit must already have happened; this
    /// method only touches the derived index partitions.
    pub(crate) fn replace_derived_indexes_batch(
        &self,
        engine: &StorageEngine,
        previous: &[Option<MemoryRecord>],
        records: &[MemoryRecord],
    ) -> Result<()> {
        debug_assert_eq!(
            previous.len(),
            records.len(),
            "previous/records parallel arrays must match"
        );
        if records.is_empty() {
            return Ok(());
        }

        let mut ops = Vec::new();
        // Number of genuinely-new records (no delete side) — the
        // record_count/namespace_entries delta for the index states.
        let mut fresh_records = 0u64;
        let mut payload_entries_delta: i64 = 0;
        let mut postings_written = 0u64;
        let mut posting_entries_delta: i64 = 0;
        let mut doc_stats_delta: i64 = 0;
        let mut sparse_postings_delta: i64 = 0;
        let mut term_deltas: BTreeMap<(String, String), i64> = BTreeMap::new();
        let mut namespace_deltas: BTreeMap<String, (i64, i64)> = BTreeMap::new();

        for (prev, record) in previous.iter().zip(records.iter()) {
            if let Some(prev) = prev {
                ops.extend(Self::derived_delete_ops(engine.tag_key(), prev)?);
                ops.extend(crate::text_index::posting_delete_ops(
                    engine.tag_key(),
                    &prev.namespace,
                    &prev.key,
                    &prev.payload,
                ));
                ops.push(crate::text_index::doc_stats_delete_op(
                    engine.tag_key(),
                    &prev.namespace,
                    &prev.key,
                ));
                doc_stats_delta -= 1;
                posting_entries_delta -= crate::text_index::posting_count(&prev.payload) as i64;
                payload_entries_delta -= prev.metadata.len() as i64;
                sparse_postings_delta -=
                    super::impl_sparse_index::sparse_posting_count(prev) as i64;
                let terms = crate::text_index::record_terms(&prev.payload);
                for token in terms.token_counts.keys() {
                    *term_deltas
                        .entry((prev.namespace.clone(), token.clone()))
                        .or_default() -= 1;
                }
                let ns_delta = namespace_deltas
                    .entry(prev.namespace.clone())
                    .or_insert((0, 0));
                ns_delta.0 -= 1;
                ns_delta.1 -= i64::from(terms.doc_len);
            } else {
                fresh_records += 1;
            }

            ops.extend(Self::derived_put_ops(engine.tag_key(), record)?);
            let posting_ops = crate::text_index::posting_put_ops(
                engine.tag_key(),
                &record.namespace,
                &record.key,
                &record.payload,
                record.node_id,
            )?;
            postings_written += posting_ops.len() as u64;
            ops.extend(posting_ops);
            ops.push(crate::text_index::doc_stats_put_op(
                engine.tag_key(),
                &record.namespace,
                &record.key,
                &record.payload,
                record.node_id,
            )?);
            doc_stats_delta += 1;
            posting_entries_delta += crate::text_index::posting_count(&record.payload) as i64;
            payload_entries_delta += record.metadata.len() as i64;
            sparse_postings_delta += super::impl_sparse_index::sparse_posting_count(record) as i64;
            let terms = crate::text_index::record_terms(&record.payload);
            for token in terms.token_counts.keys() {
                *term_deltas
                    .entry((record.namespace.clone(), token.clone()))
                    .or_default() += 1;
            }
            let ns_delta = namespace_deltas
                .entry(record.namespace.clone())
                .or_insert((0, 0));
            ns_delta.0 += 1;
            ns_delta.1 += i64::from(terms.doc_len);

            ops.extend(super::impl_sparse_index::sparse_index_ops_for_replace(
                engine.tag_key(),
                prev.as_ref(),
                Some(record),
            )?);
        }

        // Netted term stats → ops (identical resolution to
        // `text_index_ops_for_replace` and `purge_expired`).
        let mut term_stats_delta: i64 = 0;
        for ((namespace, token), delta) in term_deltas {
            if delta == 0 {
                continue;
            }
            let existing = Self::load_text_term_stats(engine, &namespace, &token)?
                .map(|stats| stats.df)
                .unwrap_or(0);
            let next = Self::checked_stats_value(existing as i128 + delta as i128, "df")?;
            match (existing == 0, next == 0) {
                (true, false) => term_stats_delta += 1,
                (false, true) => term_stats_delta -= 1,
                _ => {}
            }
            if next == 0 {
                ops.push(crate::text_index::term_stats_delete_op(
                    engine.tag_key(),
                    &namespace,
                    &token,
                ));
            } else {
                ops.push(crate::text_index::term_stats_put_op(
                    engine.tag_key(),
                    &namespace,
                    &token,
                    next,
                )?);
            }
        }

        let mut namespace_stats_delta: i64 = 0;
        for (namespace, (doc_delta, len_delta)) in namespace_deltas {
            if doc_delta == 0 && len_delta == 0 {
                continue;
            }
            let existing = Self::load_text_namespace_stats(engine, &namespace)?.unwrap_or(
                crate::text_index::TextNamespaceStats {
                    doc_count: 0,
                    total_doc_len: 0,
                },
            );
            let next_doc_count = Self::checked_stats_value(
                existing.doc_count as i128 + doc_delta as i128,
                "doc_count",
            )?;
            let next_total_doc_len = Self::checked_stats_value(
                existing.total_doc_len as i128 + len_delta as i128,
                "total_doc_len",
            )?;
            match (existing.doc_count == 0, next_doc_count == 0) {
                (true, false) => namespace_stats_delta += 1,
                (false, true) => namespace_stats_delta -= 1,
                _ => {}
            }
            if next_doc_count == 0 {
                ops.push(crate::text_index::namespace_stats_delete_op(
                    engine.tag_key(),
                    &namespace,
                ));
            } else {
                ops.push(crate::text_index::namespace_stats_put_op(
                    engine.tag_key(),
                    &namespace,
                    &crate::text_index::TextNamespaceStats {
                        doc_count: next_doc_count,
                        total_doc_len: next_total_doc_len,
                    },
                )?);
            }
        }

        // ── Single atomic commit for the whole batch's index ops ──
        if !ops.is_empty() {
            engine.write_backend_batch(ops.clone())?;
        }
        // Cache only after the write succeeded (a failed batch must not
        // poison the cache — see `apply_text_stats_cache_updates`).
        Self::apply_text_stats_cache_updates(engine, &ops);

        if let Some(mut state) = Self::load_derived_index_state(engine)? {
            if state.schema_version == engine.tag_key().derived_schema_version() {
                state.record_count = state.record_count.saturating_add(fresh_records);
                state.namespace_entries = state.namespace_entries.saturating_add(fresh_records);
                state.payload_entries =
                    Self::apply_u64_delta(state.payload_entries, payload_entries_delta);
                Self::write_derived_index_state(engine, &state)?;
            }
        }

        if let Some(mut state) = Self::load_text_index_state(engine)? {
            if Self::text_index_state_matches_spec(engine.tag_key(), &state) {
                state.record_count = state.record_count.saturating_add(fresh_records);
                state.posting_entries =
                    Self::apply_u64_delta(state.posting_entries, posting_entries_delta);
                state.doc_stats_entries =
                    Self::apply_u64_delta(state.doc_stats_entries, doc_stats_delta);
                state.term_stats_entries =
                    Self::apply_u64_delta(state.term_stats_entries, term_stats_delta);
                state.namespace_stats_entries =
                    Self::apply_u64_delta(state.namespace_stats_entries, namespace_stats_delta);
                Self::write_text_index_state(engine, &state)?;
            }
        }

        if let Some(mut state) = Self::load_sparse_index_state(engine)? {
            if state.schema_version == engine.tag_key().sparse_schema_version() {
                state.record_count = state.record_count.saturating_add(fresh_records);
                state.posting_entries =
                    Self::apply_u64_delta(state.posting_entries, sparse_postings_delta);
                Self::write_sparse_index_state(engine, &state)?;
            }
        }

        crate::metrics::record_text_postings_written(postings_written);
        Ok(())
    }

    fn adjust_derived_index_state_after_replace(
        engine: &StorageEngine,
        previous: Option<&MemoryRecord>,
        current: Option<&MemoryRecord>,
    ) -> Result<()> {
        let Some(mut state) = Self::load_derived_index_state(engine)? else {
            return Ok(());
        };
        if state.schema_version != engine.tag_key().derived_schema_version() {
            return Ok(());
        }

        match (previous, current) {
            (None, Some(current)) => {
                state.record_count = state.record_count.saturating_add(1);
                state.namespace_entries = state.namespace_entries.saturating_add(1);
                state.payload_entries = state
                    .payload_entries
                    .saturating_add(current.metadata.len() as u64);
            }
            (Some(previous), None) => {
                state.record_count = state.record_count.saturating_sub(1);
                state.namespace_entries = state.namespace_entries.saturating_sub(1);
                state.payload_entries = state
                    .payload_entries
                    .saturating_sub(previous.metadata.len() as u64);
            }
            (Some(previous), Some(current)) => {
                state.payload_entries = state
                    .payload_entries
                    .saturating_sub(previous.metadata.len() as u64)
                    .saturating_add(current.metadata.len() as u64);
            }
            (None, None) => {}
        }

        Self::write_derived_index_state(engine, &state)
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use crate::backend::{BackendPartition, BackendWriteOp};
    use crate::sdk::serialization::{namespace_index_key, node_id_bytes};
    use crate::sdk::types::*;
    use crate::sdk::Embedded;

    fn sample_record(namespace: &str, key: &str) -> MemoryRecord {
        MemoryRecord {
            namespace: namespace.into(),
            key: key.into(),
            payload: "test".into(),
            metadata: MemoryMetadata::new(),
            created_at_ms: 100,
            updated_at_ms: 100,
            version: 1,
            node_id: crate::sdk::serialization::memory_node_id(namespace, key),
            vector: None,
            sparse_vector: None,
            expires_at_ms: None,
            superseded_by: None,
            superseded_at_ms: None,
            ..Default::default()
        }
    }

    fn record_with_metadata(namespace: &str, key: &str) -> MemoryRecord {
        let mut meta = MemoryMetadata::new();
        meta.insert("color".into(), Value::String("blue".into()));
        meta.insert("size".into(), Value::Int(42));
        MemoryRecord {
            metadata: meta,
            ..sample_record(namespace, key)
        }
    }

    // ─── FIND-830: no clear record key in the derived/sparse keys ──

    /// `FIND-830` byte scan: the record key must not appear **in clear** in any
    /// of the three key families `FIND-513` left open — derived namespace
    /// index, derived payload index, sparse postings. The **value** is
    /// AEAD-sealed by the backend; the **key** is not (`ADR-0057 §5.3`), so an
    /// `ls`/`strings` of the backend read the record key — and, through the
    /// payload index, which payload each record holds.
    ///
    /// The scan is over bytes, not over the name of the builder: three
    /// matching keys is the leak, zero is the fix. Population is asserted
    /// first so a zero cannot be vacuous.
    #[test]
    fn f830_no_clear_record_key_in_derived_or_sparse_keys() {
        const CLEAR_KEY: &str = "invoice-2026-0001";

        let db = Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        let mut input = crate::sdk::MemoryInput::new("ns1", CLEAR_KEY, "hello world");
        input
            .metadata
            .insert("owner".into(), Value::String("eros".into()));
        input.sparse_vector = Some(crate::node::SparseVector(std::collections::BTreeMap::from(
            [(7u32, 0.5f32)],
        )));
        db.put(input).expect("put");

        let engine = db.engine_handle().unwrap();
        let partitions = [
            BackendPartition::NamespaceIndex,
            BackendPartition::PayloadIndex,
            BackendPartition::SparseIndex,
        ];
        let mut scanned = Vec::new();
        let mut leaks = Vec::new();
        for partition in partitions {
            let keys: Vec<Vec<u8>> = engine
                .scan_partition(partition)
                .unwrap()
                .into_iter()
                .map(|(key, _)| key)
                .collect();
            let hits = keys
                .iter()
                .filter(|key| {
                    key.windows(CLEAR_KEY.len())
                        .any(|window| window == CLEAR_KEY.as_bytes())
                })
                .count();
            scanned.push((partition, keys.len(), hits));
            if hits > 0 {
                leaks.push(format!("{partition:?}: {hits}"));
            }
        }
        assert!(
            scanned.iter().all(|(_, entries, _)| *entries > 0),
            "the scan must run over a populated index: {scanned:?}"
        );
        assert!(
            leaks.is_empty(),
            "the cleartext record key is in {} of {} key families: {leaks:?}",
            leaks.len(),
            partitions.len()
        );

        // The operator-facing declaration is pinned with the layout: change one
        // without the other and this fails (same shape as `FIND-513`).
        let guide = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("docs/user/operations/SECURITY.md");
        let doc = std::fs::read_to_string(&guide)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", guide.display()));
        assert!(
            doc.contains("FIND-830"),
            "the derived/sparse key limit must be declared in {}",
            guide.display()
        );
    }

    // ─── FIND-829: the unkeyed tag is reversible by dictionary ──

    /// `FIND-829` **measurement** (the fix is NOT implemented — D4: design +
    /// measured partial): the blind tag is a bare `SHA-256` prefix, so it stops
    /// the literal leak (`FIND-513`) but does not protect the index against
    /// anyone holding the file and a wordlist.
    ///
    /// Measured against a **real** `TextIndex` partition: 200 dictionary words,
    /// 40 of them indexed → **40/40 recovered (100 %)**, 0 false positives.
    /// The tag set is read from the keys on disk, not recomputed from the
    /// builder, so the number is the attacker's view.
    ///
    /// When the keyed tag lands (`FIND-829`, §Contract of
    /// `docs/dev/tasks/FIND-829.md`) this
    /// assertion must be **inverted**: without the key, `recovered == 0`.
    #[test]
    fn f829_unkeyed_tag_is_recovered_by_dictionary_measured() {
        const INDEXED: usize = 40;
        const WORDLIST: usize = 200;
        const NS: &str = "ns1";

        let db = Embedded::open_with_config(crate::config::Config {
            backend_kind: crate::backend::BackendKind::InMemory,
            ..Default::default()
        })
        .expect("in-memory db");
        for i in 0..INDEXED {
            db.put(crate::sdk::MemoryInput::new(
                NS,
                format!("k{i:03}"),
                format!("secret{i:03} filler"),
            ))
            .expect("put");
        }
        let engine = db.engine_handle().unwrap();

        // The attacker's view: the 8-byte token tags as they sit in the keys,
        // `ns \0 tag8(token) tag8(record)`.
        let prefix = crate::text_index::posting_namespace_prefix(NS);
        let mut on_disk: std::collections::BTreeSet<[u8; 8]> = std::collections::BTreeSet::new();
        for (key, _) in engine.scan_partition(BackendPartition::TextIndex).unwrap() {
            if let Some(rest) = key.strip_prefix(prefix.as_slice()) {
                if let Ok(tag) = <[u8; 8]>::try_from(&rest[..8.min(rest.len())]) {
                    on_disk.insert(tag);
                }
            }
        }
        assert!(
            on_disk.len() >= INDEXED,
            "the scan must see the indexed tags, saw {}",
            on_disk.len()
        );

        let recovered = (0..WORDLIST)
            .filter(|i| {
                on_disk
                    .contains(&crate::text_index::TagKey::Unkeyed.token(&format!("secret{i:03}")))
            })
            .count();
        assert_eq!(
            recovered,
            INDEXED,
            "the dictionary recovers {recovered}/{INDEXED} indexed tokens \
             ({}% of a {WORDLIST}-word list): the tag has no key",
            recovered * 100 / INDEXED
        );
    }

    // ─── FIND-829: the keyed measurement ──────────────────────
    //
    // The test above measures the **plaintext** mode and asserts 40/40 on
    // purpose: that is the declared residual of `FIND-829` §2.5 — with the
    // cipher off the payload is readable anyway, so blinding the index would
    // protect nothing. The number that the fila closes is the one below: the
    // same dictionary, against the index of a **keyed** database.

    #[cfg(feature = "encryption")]
    fn open_keyed(dir: &std::path::Path, key: &str) -> Embedded {
        Embedded::open_with_config(crate::config::Config {
            storage_path: dir.to_string_lossy().into_owned(),
            backend_kind: crate::backend::BackendKind::Fjall,
            encryption_key: Some(key.to_string()),
            ..Default::default()
        })
        .expect("open keyed database")
    }

    /// `FIND-829` contract #2: the dictionary that recovered 40/40 tokens from
    /// the plaintext index recovers **0** from a keyed one. The attacker's view
    /// is the 8-byte tags on disk; the attacker's computation is the keyless
    /// one (`TagKey::Unkeyed`), because they do not have the key.
    #[cfg(feature = "encryption")]
    #[test]
    fn f829_keyed_tag_is_not_recovered_by_dictionary() {
        const INDEXED: usize = 40;
        const WORDLIST: usize = 200;
        const NS: &str = "ns1";

        let dir = tempfile::tempdir().expect("tempdir");
        // The key is hex-encoded 32 bytes (`src/crypto.rs`).
        const KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let db = open_keyed(dir.path(), KEY);
        for i in 0..INDEXED {
            db.put(crate::sdk::MemoryInput::new(
                NS,
                format!("k{i:03}"),
                format!("secret{i:03} filler"),
            ))
            .expect("put");
        }
        let engine = db.engine_handle().unwrap();
        assert!(
            engine.tag_key().is_keyed(),
            "an encrypted database must key its index tags"
        );

        let prefix = crate::text_index::posting_namespace_prefix(NS);
        let mut on_disk: std::collections::BTreeSet<[u8; 8]> = std::collections::BTreeSet::new();
        for (key, _) in engine.scan_partition(BackendPartition::TextIndex).unwrap() {
            if let Some(rest) = key.strip_prefix(prefix.as_slice()) {
                if let Ok(tag) = <[u8; 8]>::try_from(&rest[..8.min(rest.len())]) {
                    on_disk.insert(tag);
                }
            }
        }
        assert!(
            on_disk.len() >= INDEXED,
            "the scan must see the indexed tags, saw {}",
            on_disk.len()
        );

        let keyless = crate::text_index::TagKey::Unkeyed;
        let recovered = (0..WORDLIST)
            .filter(|i| on_disk.contains(&keyless.token(&format!("secret{i:03}"))))
            .count();
        assert_eq!(
            recovered, 0,
            "the dictionary recovered {recovered}/{INDEXED} tokens from a KEYED index: \
             the tags are not keyed"
        );

        // And the index still answers the query it was built for.
        let hits = db
            .search(crate::sdk::MemorySearchRequest {
                namespace: NS.to_string(),
                text_query: Some("secret007".into()),
                top_k: 5,
                ..Default::default()
            })
            .expect("keyed search");
        assert!(
            !hits.is_empty(),
            "the keyed index must still resolve its own tags"
        );
    }

    /// `FIND-829` contract #1: same binary, same master key, **different salt**
    /// ⇒ the same token gets a different tag. This is what makes the tags
    /// per-database and not a fixed function of the word.
    #[cfg(feature = "encryption")]
    #[test]
    fn f829_two_databases_tag_the_same_token_differently() {
        let (dir_a, dir_b) = (
            tempfile::tempdir().expect("tempdir a"),
            tempfile::tempdir().expect("tempdir b"),
        );
        // Same master key in both databases — the salt is what differs.
        let key = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff"; // gitleaks:allow
        let a = open_keyed(dir_a.path(), key);
        let b = open_keyed(dir_b.path(), key);
        let (ea, eb) = (a.engine_handle().unwrap(), b.engine_handle().unwrap());

        assert!(ea.tag_key().is_keyed() && eb.tag_key().is_keyed());
        assert_ne!(
            ea.tag_key().token("memory"),
            eb.tag_key().token("memory"),
            "two databases with distinct salts must not share a token tag"
        );
        // Deterministic within one database: a reopen must find its own entries.
        assert_eq!(ea.tag_key().token("memory"), ea.tag_key().token("memory"));
    }

    // ─── FIND-829: rotation keeps the tags; a stale layout is not silent ──

    /// Sorted record keys of a text query — the observable both the rotation
    /// and the rebuild must preserve.
    #[cfg(feature = "encryption")]
    fn text_hits(db: &Embedded, query: &str) -> Vec<String> {
        let mut keys: Vec<String> = db
            .search(crate::sdk::MemorySearchRequest {
                namespace: "ns1".into(),
                text_query: Some(query.into()),
                top_k: 10,
                ..Default::default()
            })
            .expect("text search")
            .into_iter()
            .map(|hit| hit.record.key)
            .collect();
        keys.sort();
        keys
    }

    #[cfg(feature = "encryption")]
    fn open_keyed_read_only(dir: &std::path::Path, key: &str) -> Embedded {
        Embedded::open_with_config(crate::config::Config {
            storage_path: dir.to_string_lossy().into_owned(),
            backend_kind: crate::backend::BackendKind::Fjall,
            encryption_key: Some(key.to_string()),
            read_only: true,
            ..Default::default()
        })
        .expect("open keyed database read-only")
    }

    /// `FIND-829` contract #3: rotating the **master key** re-wraps the DEKs
    /// and leaves `db_salt` alone (`crypto/registry.rs:756,763-775`), so
    /// `k_blind` — and with it every tag — is invariant. The index therefore
    /// survives the rotation **with no rebuild**, which is the whole reason
    /// the key is derived from the DEK and not from the KEK.
    ///
    /// Pinned mechanically, not argued: the tag bytes, the text-index state
    /// (`rebuilt_at_ms`, the rebuild marker) and the on-disk key set must all
    /// be identical after the reopen. A future DEK rotation implemented
    /// without a schema bump fails here.
    #[cfg(feature = "encryption")]
    #[test]
    fn f829_master_key_rotation_keeps_the_index_tags_and_needs_no_rebuild() {
        use crate::crypto::registry::KeyRegistry;

        const NS: &str = "ns1";
        const OLD_KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        const NEW_KEY: &str = "ffeeddccbbaa99887766554433221100ffeeddccbbaa99887766554433221100";

        let dir = tempfile::tempdir().expect("tempdir");
        let (tag_before, state_before, keys_before, hits_before) = {
            let db = open_keyed(dir.path(), OLD_KEY);
            for i in 0..3 {
                db.put(crate::sdk::MemoryInput::new(
                    NS,
                    format!("k{i}"),
                    format!("secret{i} filler"),
                ))
                .expect("put");
            }
            let engine = db.engine_handle().unwrap();
            assert!(
                engine.tag_key().is_keyed(),
                "the rotation test is vacuous on an unkeyed database"
            );
            let tag = engine.tag_key().token("secret1");
            assert_ne!(
                tag,
                crate::text_index::TagKey::Unkeyed.token("secret1"),
                "the keyed tag must not be the keyless one"
            );
            let state = Embedded::load_text_index_state(&engine)
                .unwrap()
                .expect("text index state");
            let mut keys: Vec<Vec<u8>> = engine
                .scan_partition(BackendPartition::TextIndex)
                .unwrap()
                .into_iter()
                .map(|(key, _)| key)
                .collect();
            keys.sort();
            assert!(!keys.is_empty(), "the index must be populated");
            let hits = text_hits(&db, "secret1");
            assert_eq!(hits, vec!["k1".to_string()], "the query works before");
            db.close().expect("close before the rotation");
            (tag, state, keys, hits)
        };

        // The rotation, with the database closed (the operator's `encryption
        // rotate`, `cli_handlers/encryption.rs:183`).
        let data_dir = dir.path().join("data");
        let material = crate::crypto::resolve_master_key_material_strict(Some(OLD_KEY), None, None)
            .expect("material");
        let new_material =
            crate::crypto::resolve_master_key_material_strict(Some(NEW_KEY), None, None)
                .expect("new material");
        let mut registry = KeyRegistry::open_or_create(&data_dir, &material[..]).expect("registry");
        let version_before = registry.key_version();
        let version_after = registry.rotate(&new_material[..]).expect("rotation");
        assert_eq!(
            version_after,
            version_before + 1,
            "the rotation must bump the key version — otherwise this test proves nothing"
        );
        drop(registry);

        // Reopen with the **new** key: same tags, same index, same results.
        let db = open_keyed(dir.path(), NEW_KEY);
        let engine = db.engine_handle().unwrap();
        assert!(engine.tag_key().is_keyed());
        assert_eq!(
            engine.tag_key().token("secret1"),
            tag_before,
            "rotating the master key must not change a tag: k_blind is derived \
             from the DEK, which the rotation re-wraps but does not replace"
        );
        let state_after = Embedded::load_text_index_state(&engine)
            .unwrap()
            .expect("text index state");
        assert_eq!(
            state_after.rebuilt_at_ms, state_before.rebuilt_at_ms,
            "the reopen rebuilt the text index: the rotation invalidated the tags"
        );
        assert_eq!(state_after.schema_version, state_before.schema_version);
        let mut keys_after: Vec<Vec<u8>> = engine
            .scan_partition(BackendPartition::TextIndex)
            .unwrap()
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        keys_after.sort();
        assert_eq!(
            keys_after, keys_before,
            "the index keys must be byte-identical across the rotation"
        );
        assert_eq!(
            text_hits(&db, "secret1"),
            hits_before,
            "the rotated database must answer the same query"
        );
    }

    /// `FIND-829` contract #4: an index whose state still carries the
    /// **unkeyed** layout inside a database that is now keyed is not readable
    /// with keyed tags. A writable open rebuilds it; a **read-only** open
    /// cannot, and must say so with `Validation` — never answer with a list,
    /// empty or not, that the caller cannot tell apart from a real result.
    ///
    /// Scope, stated because the simulation is state-only: the degraded state
    /// is what an older build leaves in the state record, while the partition
    /// keys here stay keyed. So the assertion pins "a spec mismatch is
    /// **refused**, never answered" — not "the answer would be `[]`".
    ///
    /// `FIND-920`: the rebuild is asserted against
    /// `OperationalMetricsSnapshot::text_index_rebuilds`, never against
    /// `rebuilt_at_ms`. The timestamp moved under both paths (rebuild and
    /// state-only rewrite), which is how the original assertion became vacuous;
    /// the counter only moves where the postings are materialized.
    #[cfg(feature = "encryption")]
    #[test]
    fn f829_unkeyed_index_in_a_keyed_database_is_rejected_on_read_only() {
        const NS: &str = "ns1";
        const KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

        let dir = tempfile::tempdir().expect("tempdir");
        {
            let db = open_keyed(dir.path(), KEY);
            db.put(crate::sdk::MemoryInput::new(NS, "k1", "hello world"))
                .expect("put");
            db.put(crate::sdk::MemoryInput::new(NS, "k2", "goodbye world"))
                .expect("put");
            assert_eq!(text_hits(&db, "world").len(), 2, "both mention 'world'");

            // Degrade the **state record** to the historical schema and key
            // format, the marker an older build leaves behind.
            let engine = db.engine_handle().unwrap();
            let mut state = Embedded::load_text_index_state(&engine)
                .unwrap()
                .expect("text index state");
            assert_ne!(
                state.key_format,
                crate::text_index::KEY_FORMAT,
                "the keyed state must already differ from the unkeyed format"
            );
            state.schema_version = crate::text_index::TEXT_INDEX_SCHEMA_VERSION;
            state.key_format = crate::text_index::KEY_FORMAT.to_string();
            Embedded::write_text_index_state(&engine, &state).expect("write stale state");
            drop(engine);
            db.close().expect("close");
        }

        // Read-only: no rebuild runs (`builder.rs:244`), so the query path has
        // to be the one that refuses — `FIND-830` `R1`.
        let ro = open_keyed_read_only(dir.path(), KEY);
        let err = ro
            .search(crate::sdk::MemorySearchRequest {
                namespace: NS.into(),
                text_query: Some("world".into()),
                top_k: 10,
                ..Default::default()
            })
            .expect_err("a stale index must not answer, and must never answer with an empty list");
        assert!(
            matches!(&err, crate::error::Error::Validation { field, .. } if field == "text_index_schema"),
            "read-only on a stale index must be a Validation on the schema, got: {err}"
        );
        ro.close().expect("close read-only");

        // Writable: `ensure_indexes_current` rebuilds from the canonical
        // records and the same query answers again.
        //
        // `FIND-920`: the rebuild counter — not `rebuilt_at_ms` — is the
        // observable. A rewrite of the state record alone also leaves a
        // matching spec AND a fresh timestamp, so the old marker assertion was
        // satisfied by both paths. Only a rebuild that re-materializes the
        // postings reaches the increment.
        let rebuilds_before = crate::metrics::operational_metrics_snapshot().text_index_rebuilds;
        let rw = open_keyed(dir.path(), KEY);
        let engine = rw.engine_handle().unwrap();
        let state = Embedded::load_text_index_state(&engine)
            .unwrap()
            .expect("text index state");
        assert!(
            Embedded::text_index_state_matches_spec(engine.tag_key(), &state),
            "the writable reopen must leave a current text-index state"
        );
        let rebuilds_after = crate::metrics::operational_metrics_snapshot().text_index_rebuilds;
        assert!(
            rebuilds_after > rebuilds_before,
            "the writable reopen must REBUILD the postings (text_index_rebuilds \
             {rebuilds_before} -> {rebuilds_after}), not merely rewrite the state \
             record"
        );
        assert_eq!(
            text_hits(&rw, "world"),
            vec!["k1".to_string(), "k2".to_string()],
            "the rebuilt index must answer the query it was rebuilt for"
        );
    }

    /// `FIND-829` delta 2 — the **faithful** v4→v6 upgrade: the old keys are in
    /// the partition, not only in the state record.
    ///
    /// The test above degrades only the state record and leaves the keyed
    /// postings in place, so it can prove "a spec mismatch is refused" but not
    /// the full upgrade. An older build also wrote the **keys** without
    /// `k_blind` — which is what makes a skipped rebuild answer with zero hits
    /// in silence (`FIND-830` `R1`). This test puts the complete unkeyed layout
    /// in a database that **is keyed**: the partition comes from the unkeyed
    /// code path (`TagKey::Unkeyed`, the byte-for-byte historical tag) and the
    /// state record carries the unkeyed spec.
    ///
    /// Observables: `rebuilt_at_ms` (monotonic sanity only), `keys_after` (no
    /// old key survives, the keyed postings are there) and `text_hits` (the
    /// same answer), plus the `FIND-920` counter — the one that lets the "was
    /// it rebuilt?" assertion be written without reading a timestamp.
    #[cfg(feature = "encryption")]
    #[test]
    fn f829_unkeyed_partition_in_a_keyed_database_rebuilds_to_the_same_search_result() {
        const NS: &str = "ns1";
        const KEY: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

        // Step 1 — the old build's index, produced by the **unkeyed** code
        // path in a plain database. The partition is a pure function of the
        // records and the tag key, so these bytes are what a 0.9.x build left
        // in a database that is opened keyed today.
        let old_dir = tempfile::tempdir().expect("tempdir old layout");
        let stale_partition: Vec<(Vec<u8>, Vec<u8>)> = {
            let old = Embedded::open_with_config(crate::config::Config {
                storage_path: old_dir.path().to_string_lossy().into_owned(),
                backend_kind: crate::backend::BackendKind::Fjall,
                ..Default::default()
            })
            .expect("open plain database");
            assert!(
                !old.engine_handle().unwrap().tag_key().is_keyed(),
                "the fixture must be the unkeyed layout"
            );
            old.put(crate::sdk::MemoryInput::new(NS, "k1", "hello world"))
                .expect("put k1");
            old.put(crate::sdk::MemoryInput::new(NS, "k2", "goodbye world"))
                .expect("put k2");
            let entries = old
                .engine_handle()
                .unwrap()
                .scan_partition(BackendPartition::TextIndex)
                .expect("scan old partition");
            old.close().expect("close old");
            entries
        };
        assert!(
            stale_partition.len() > 2,
            "the old partition must be populated (postings + stats), saw {}",
            stale_partition.len()
        );

        // Step 2 — the same records in a **keyed** database, then its index
        // replaced by the old layout (partition + state record).
        let dir = tempfile::tempdir().expect("tempdir keyed");
        let (hits_before, stale_rebuilt_at_ms, old_keys) = {
            let db = open_keyed(dir.path(), KEY);
            db.put(crate::sdk::MemoryInput::new(NS, "k1", "hello world"))
                .expect("put k1");
            db.put(crate::sdk::MemoryInput::new(NS, "k2", "goodbye world"))
                .expect("put k2");
            let hits = text_hits(&db, "world");
            assert_eq!(hits, vec!["k1".to_string(), "k2".to_string()]);

            let engine = db.engine_handle().unwrap();
            assert!(engine.tag_key().is_keyed(), "the target must be keyed");

            let deletes: Vec<BackendWriteOp> = engine
                .scan_partition(BackendPartition::TextIndex)
                .expect("scan keyed partition")
                .into_iter()
                .map(|(key, _)| BackendWriteOp::Delete {
                    partition: BackendPartition::TextIndex,
                    key,
                })
                .collect();
            engine
                .write_backend_batch(deletes)
                .expect("drop the keyed keys");
            for (key, value) in &stale_partition {
                engine
                    .put_to_partition(BackendPartition::TextIndex, key, value)
                    .expect("write an old-layout key");
            }

            let stale_spec =
                crate::text_index::TextIndexSpec::current(&crate::text_index::TagKey::Unkeyed);
            let mut state = Embedded::load_text_index_state(&engine)
                .expect("load state")
                .expect("text index state");
            state.schema_version = stale_spec.schema_version;
            state.tokenizer = stale_spec.tokenizer.name.to_string();
            state.tokenizer_version = stale_spec.tokenizer.version;
            state.key_format = stale_spec.key_format.to_string();
            Embedded::write_text_index_state(&engine, &state).expect("write stale state");

            let mut old_keys: Vec<Vec<u8>> =
                stale_partition.iter().map(|(key, _)| key.clone()).collect();
            old_keys.sort();
            drop(engine);
            db.close().expect("close keyed");
            (hits, state.rebuilt_at_ms, old_keys)
        };

        // Step 3 — the writable reopen. `ensure_indexes_current` sees the
        // version mismatch and re-materializes the partition with the key.
        let rebuilds_before = crate::metrics::operational_metrics_snapshot().text_index_rebuilds;
        let rw = open_keyed(dir.path(), KEY);
        let rebuilds_after = crate::metrics::operational_metrics_snapshot().text_index_rebuilds;
        assert!(
            rebuilds_after > rebuilds_before,
            "the reopen must REBUILD the postings (text_index_rebuilds \
             {rebuilds_before} -> {rebuilds_after}), not merely rewrite the state record"
        );

        let engine = rw.engine_handle().unwrap();
        let state = Embedded::load_text_index_state(&engine)
            .expect("load state")
            .expect("text index state");
        assert!(
            Embedded::text_index_state_matches_spec(engine.tag_key(), &state),
            "the rebuild must leave the keyed spec"
        );
        // The timestamp is the weak observable here (a clock, and the counter
        // already proves the materialization): it only has to move forward.
        assert!(
            state.rebuilt_at_ms >= stale_rebuilt_at_ms,
            "the rebuild must not stamp an older marker"
        );

        let mut keys_after: Vec<Vec<u8>> = engine
            .scan_partition(BackendPartition::TextIndex)
            .expect("scan after the rebuild")
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        keys_after.sort();
        for key in &old_keys {
            assert!(
                !keys_after.contains(key),
                "an old-format key survived the rebuild: {key:?}"
            );
        }
        for record in ["k1", "k2"] {
            let keyed = crate::text_index::posting_key(engine.tag_key(), NS, "world", record);
            assert!(
                keys_after.contains(&keyed),
                "the rebuild must materialize the keyed posting for {record}"
            );
        }

        assert_eq!(
            text_hits(&rw, "world"),
            hits_before,
            "the rebuilt index must answer the query the old index answered"
        );
    }

    /// `FIND-829` delta 3 — the HMAC tag cost, **measured** (the `≈400 ns` of
    /// §2.5 was an estimate).
    ///
    /// Measures the same operation the write path performs — `posting_key`,
    /// i.e. one token tag + one record tag — with the keyed and the historical
    /// unkeyed `TagKey`, on the same binary and box. The delta between the two
    /// is the HMAC over the `SHA-256`.
    ///
    /// Method (the percentile function of `benches/canonical_p99.rs`):
    /// nearest-rank p50/p95/p99 over `SAMPLES` timed batches of `BATCH` keys;
    /// the batch amortizes the clock read and `black_box` keeps the calls from
    /// being folded away. The published number is in
    /// `docs/user/operations/BENCHMARKS.md` §22.9, with the machine and the
    /// sample count there.
    ///
    /// Why a `#[test]` and not a criterion bench under `benches/`: `TagKey` is
    /// `pub(crate)` on purpose (`lib.rs:163` — `mod text_index` is private), so
    /// an external bench cannot call it. Widening the public API of the crate
    /// to host an instrument would be the tail wagging the dog.
    ///
    /// Run it **optimized** (`--release`): a debug-profile number prices the
    /// build, not the tag.
    #[cfg(feature = "encryption")]
    #[test]
    fn f829_hmac_tag_cost_p99_measured() {
        const SAMPLES: usize = 2_000;
        const BATCH: usize = 64;

        let keyed = crate::text_index::TagKey::blind(&[0x5au8; 32], &[0x3cu8; 16])
            .expect("derive the blind keys");
        let unkeyed = crate::text_index::TagKey::Unkeyed;
        assert!(keyed.is_keyed() && !unkeyed.is_keyed());

        let tokens: Vec<String> = (0..SAMPLES * BATCH)
            .map(|i| format!("token{i:07}"))
            .collect();

        let measure = |tag_key: &crate::text_index::TagKey| -> (u64, u64, u64) {
            let mut ns: Vec<u64> = Vec::with_capacity(SAMPLES);
            for sample in 0..SAMPLES {
                let base = sample * BATCH;
                let start = std::time::Instant::now();
                for token in &tokens[base..base + BATCH] {
                    std::hint::black_box(crate::text_index::posting_key(
                        tag_key,
                        "ns1",
                        token,
                        "record-key",
                    ));
                }
                ns.push(start.elapsed().as_nanos() as u64 / BATCH as u64);
            }
            ns.sort_unstable();
            let p = |q: f64| ns[((ns.len() as f64 - 1.0) * q).round() as usize];
            (p(0.50), p(0.95), p(0.99))
        };

        // Interleaved pair: unkeyed first, then keyed (its allocation warm-up
        // is paid by the first run of the same code shape).
        let (u50, u95, u99) = measure(&unkeyed);
        let (k50, k95, k99) = measure(&keyed);

        let profile = if cfg!(debug_assertions) {
            "dev"
        } else {
            "release"
        };
        println!(
            "f829_hmac_tag_cost: profile={profile} os={} arch={} samples={SAMPLES} batch={BATCH} \
             ops={} unkeyed_ns_per_posting_key p50={u50} p95={u95} p99={u99} | \
             keyed_ns_per_posting_key p50={k50} p95={k95} p99={k99} | \
             delta_ns_per_posting_key p50={} p95={} p99={} delta_ns_per_tag_p99={:.1}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            SAMPLES * BATCH,
            k50.saturating_sub(u50),
            k95.saturating_sub(u95),
            k99.saturating_sub(u99),
            k99.saturating_sub(u99) as f64 / 2.0,
        );

        // A loose ceiling, not a gate: it only catches an absurd swap (a KDF
        // per tag is ~3 orders of magnitude slower). The published number is
        // the measurement above, not this bound.
        assert!(
            k99 < 50_000,
            "the keyed posting key costs {k99} ns at p99: an HMAC was expected, not a KDF"
        );
    }

    // ─── derived_put_ops ───────────────────────────────────────

    #[test]
    fn test_derived_put_ops_no_metadata() {
        let record = sample_record("ns", "k");
        let tk = crate::text_index::TagKey::Unkeyed;
        let ops = Embedded::derived_put_ops(&tk, &record).unwrap();

        assert_eq!(ops.len(), 1);
        match &ops[0] {
            BackendWriteOp::Put {
                partition,
                key,
                value,
            } => {
                assert_eq!(*partition, BackendPartition::NamespaceIndex);
                assert_eq!(key, &namespace_index_key(&tk, "ns", "k"));
                assert_eq!(value, &node_id_bytes(record.node_id));
            }
            _ => panic!("expected Put op"),
        }
    }

    #[test]
    fn test_derived_put_ops_with_metadata() {
        let record = record_with_metadata("ns", "k");
        let tk = crate::text_index::TagKey::Unkeyed;
        let ops = Embedded::derived_put_ops(&tk, &record).unwrap();

        // 1 namespace + 2 payload entries
        assert_eq!(ops.len(), 3);

        // Verify namespace entry
        match &ops[0] {
            BackendWriteOp::Put { partition, .. } => {
                assert_eq!(*partition, BackendPartition::NamespaceIndex);
            }
            _ => panic!("first op should be namespace Put"),
        }

        // Verify payload entries: both should be PayloadIndex partition
        for op in &ops[1..] {
            match op {
                BackendWriteOp::Put { partition, .. } => {
                    assert_eq!(*partition, BackendPartition::PayloadIndex);
                }
                _ => panic!("payload ops should be Put"),
            }
        }
    }

    #[test]
    fn test_derived_put_ops_list_metadata() {
        let mut meta = MemoryMetadata::new();
        meta.insert(
            "tags".into(),
            Value::ListString(vec!["a".into(), "b".into()]),
        );
        let record = MemoryRecord {
            metadata: meta,
            ..sample_record("ns", "k")
        };
        let tk = crate::text_index::TagKey::Unkeyed;
        let ops = Embedded::derived_put_ops(&tk, &record).unwrap();
        // 1 namespace + 2 flattened list entries
        assert_eq!(ops.len(), 3);
    }

    // ─── derived_delete_ops ────────────────────────────────────

    #[test]
    fn test_derived_delete_ops_no_metadata() {
        let record = sample_record("ns", "k");
        let tk = crate::text_index::TagKey::Unkeyed;
        let ops = Embedded::derived_delete_ops(&tk, &record).unwrap();

        assert_eq!(ops.len(), 1);
        match &ops[0] {
            BackendWriteOp::Delete { partition, key } => {
                assert_eq!(*partition, BackendPartition::NamespaceIndex);
                assert_eq!(key, &namespace_index_key(&tk, "ns", "k"));
            }
            _ => panic!("expected Delete op"),
        }
    }

    #[test]
    fn test_derived_delete_ops_with_metadata() {
        let record = record_with_metadata("ns", "k");
        let tk = crate::text_index::TagKey::Unkeyed;
        let ops = Embedded::derived_delete_ops(&tk, &record).unwrap();

        assert_eq!(ops.len(), 3);
        match &ops[0] {
            BackendWriteOp::Delete { partition, .. } => {
                assert_eq!(*partition, BackendPartition::NamespaceIndex);
            }
            _ => panic!("first op should be namespace Delete"),
        }
        for op in &ops[1..] {
            match op {
                BackendWriteOp::Delete { partition, .. } => {
                    assert_eq!(*partition, BackendPartition::PayloadIndex);
                }
                _ => panic!("payload ops should be Delete"),
            }
        }
    }

    // ─── derived index state (load/write) ──────────────────────

    #[test]
    fn test_load_derived_index_state_none() {
        let engine = crate::storage::StorageEngine::open_with_config(
            ":memory:",
            Some(crate::config::Config {
                backend_kind: crate::backend::BackendKind::InMemory,
                ..Default::default()
            }),
        )
        .unwrap();
        let state = Embedded::load_derived_index_state(&engine).unwrap();
        assert!(state.is_none());
    }

    #[test]
    fn test_write_then_load_derived_index_state() {
        let engine = crate::storage::StorageEngine::open_with_config(
            ":memory:",
            Some(crate::config::Config {
                backend_kind: crate::backend::BackendKind::InMemory,
                ..Default::default()
            }),
        )
        .unwrap();
        let state = DerivedIndexState {
            schema_version: 1,
            rebuilt_at_ms: 1234,
            record_count: 10,
            namespace_entries: 10,
            payload_entries: 25,
        };
        Embedded::write_derived_index_state(&engine, &state).unwrap();
        let loaded = Embedded::load_derived_index_state(&engine).unwrap();
        assert_eq!(loaded, Some(state));
    }

    #[test]
    fn test_overwrite_derived_index_state() {
        let engine = crate::storage::StorageEngine::open_with_config(
            ":memory:",
            Some(crate::config::Config {
                backend_kind: crate::backend::BackendKind::InMemory,
                ..Default::default()
            }),
        )
        .unwrap();
        let state1 = DerivedIndexState {
            schema_version: 1,
            rebuilt_at_ms: 100,
            record_count: 5,
            namespace_entries: 5,
            payload_entries: 5,
        };
        let state2 = DerivedIndexState {
            schema_version: 1,
            rebuilt_at_ms: 200,
            record_count: 20,
            namespace_entries: 20,
            payload_entries: 50,
        };
        Embedded::write_derived_index_state(&engine, &state1).unwrap();
        Embedded::write_derived_index_state(&engine, &state2).unwrap();
        let loaded = Embedded::load_derived_index_state(&engine).unwrap();
        assert_eq!(loaded, Some(state2));
    }
}
