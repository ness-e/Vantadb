//! Derived sparse-vector inverted index for `Embedded`.
//!
//! Sparse vectors are user-provided `(dim: u32, weight: f32)` maps. Today the
//! SDK persists them on memory record nodes, but search scored them with a
//! brute-force O(n) scan over every record in the namespace (`sparse_memory_search`).
//!
//! This module maintains a persistent inverted index (posting lists per
//! namespace+dim) in its own `BackendPartition::SparseIndex`, mirroring the
//! lexical `TextIndex` pattern. A query only touches postings for the dims it
//! contains, so a sparse query with `q` populated dims is O(sum of posting-list
//! lengths) instead of O(records in namespace).
//!
//! ## Design note: dedicated index, not a merge with the lexical index
//!
//! The lexical text index (`text_index.rs`) is built from `payload` text via a
//! string tokenizer; its keys are `namespace\0token\0key` where the token is a
//! UTF-8 string. Sparse dims are `u32` vocabulary ids and their weights are
//! floats — a completely different data domain. Reusing `BackendPartition::TextIndex`
//! would require the text audit/rebuild to classify sparse keys and would make
//! `scan_partition_prefix_iter` for lexical terms able to collide with sparse
//! keys. A dedicated partition keeps the two audits and rebuilds independent.

use super::super::builder::Embedded;
use super::super::types::*;
use super::{now_ms, record_from_node};
use crate::backend::{BackendPartition, BackendWriteOp};
use crate::error::{Error, Result};
use crate::node::UnifiedNode;
use crate::storage::StorageEngine;
use postcard;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// A posting entry linking a node ID to a sparse dim with its weight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SparsePosting {
    /// Node ID referenced by this posting.
    pub node_id: u128,
    /// Term weight of the dim within the record.
    pub weight: f32,
}

// ─── Key helpers ────────────────────────────────────────────

/// Build a sparse posting key from namespace, dim, and record key.
///
/// `FIND-830`: `v2 \0 namespace \0 dim \0 tag8(record_key)` — the record key is
/// a blind tag (same primitive as the text index, `FIND-513`), and it sits
/// **after** the `(namespace, dim)` prefix so the range scan keeps working
/// verbatim: `sparse_posting_prefix` is a true prefix of this key.
///
/// `FIND-829`: the prefix (`v2`/`v3`) and the tag both follow the database
/// mode — a keyed database gets `v3` and an `HMAC` tag, so a posting written in
/// one mode is never even in the same keyspace as the other.
pub(crate) fn sparse_posting_key(
    tag_key: &crate::text_index::TagKey,
    namespace: &str,
    dim: u32,
    key: &str,
) -> Vec<u8> {
    let mut index_key = sparse_posting_prefix(tag_key, namespace, dim);
    index_key.extend_from_slice(&tag_key.sparse_record(key));
    index_key
}

/// Build a sparse posting prefix for scanning all entries of a namespace+dim.
pub(crate) fn sparse_posting_prefix(
    tag_key: &crate::text_index::TagKey,
    namespace: &str,
    dim: u32,
) -> Vec<u8> {
    let mut prefix = Vec::with_capacity(namespace.len() + 10);
    prefix.extend_from_slice(tag_key.sparse_key_prefix());
    prefix.push(0);
    prefix.extend_from_slice(namespace.as_bytes());
    prefix.push(0);
    prefix.extend_from_slice(&dim.to_le_bytes());
    prefix.push(0);
    prefix
}

// ─── Value encode/decode ────────────────────────────────────

fn serialize<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    postcard::to_allocvec(value).map_err(Error::serialization)
}

fn deserialize<T: for<'de> Deserialize<'de>>(bytes: &[u8], label: &str) -> Result<T> {
    let val: T = postcard::from_bytes(bytes).map_err(|err| {
        Error::Serialization(Box::new(crate::error::SerdeMsgError::new(
            format!("{label} decode error: {err}"),
            err,
        )))
    })?;
    Ok(val)
}

/// Encode a sparse posting entry into bytes.
pub(crate) fn sparse_posting_value(node_id: u128, weight: f32) -> Result<Vec<u8>> {
    serialize(&SparsePosting { node_id, weight })
}

/// Decode sparse posting bytes into a `SparsePosting` struct.
pub(crate) fn decode_sparse_posting(bytes: &[u8]) -> Result<SparsePosting> {
    deserialize(bytes, "sparse posting")
}

// ─── Write ops ──────────────────────────────────────────────

/// Build write operations to upsert sparse postings for a record.
pub(crate) fn sparse_put_ops(
    tag_key: &crate::text_index::TagKey,
    record: &MemoryRecord,
) -> Result<Vec<BackendWriteOp>> {
    let Some(sparse) = record.sparse_vector.as_ref() else {
        return Ok(Vec::new());
    };
    sparse
        .0
        .iter()
        .map(|(dim, weight)| {
            Ok(BackendWriteOp::Put {
                partition: BackendPartition::SparseIndex,
                key: sparse_posting_key(tag_key, &record.namespace, *dim, &record.key),
                value: sparse_posting_value(record.node_id, *weight)?,
            })
        })
        .collect()
}

/// Build write operations to delete sparse postings for a record.
pub(crate) fn sparse_delete_ops(
    tag_key: &crate::text_index::TagKey,
    record: &MemoryRecord,
) -> Vec<BackendWriteOp> {
    let Some(sparse) = record.sparse_vector.as_ref() else {
        return Vec::new();
    };
    sparse
        .0
        .keys()
        .map(|dim| BackendWriteOp::Delete {
            partition: BackendPartition::SparseIndex,
            key: sparse_posting_key(tag_key, &record.namespace, *dim, &record.key),
        })
        .collect()
}

/// Build write operations to replace sparse postings for a record
/// (delete previous, put current). No term/namespace stats are needed:
/// sparse scoring is a raw dot product.
pub(crate) fn sparse_index_ops_for_replace(
    tag_key: &crate::text_index::TagKey,
    previous: Option<&MemoryRecord>,
    current: Option<&MemoryRecord>,
) -> Result<Vec<BackendWriteOp>> {
    let mut ops = Vec::new();
    if let Some(previous) = previous {
        ops.extend(sparse_delete_ops(tag_key, previous));
    }
    if let Some(current) = current {
        ops.extend(sparse_put_ops(tag_key, current)?);
    }
    Ok(ops)
}

/// Number of sparse posting entries a record would contribute.
pub(crate) fn sparse_posting_count(record: &MemoryRecord) -> u64 {
    record
        .sparse_vector
        .as_ref()
        .map(|sparse| sparse.len() as u64)
        .unwrap_or(0)
}

// ─── State, counts, rebuild ─────────────────────────────────

impl Embedded {
    pub(crate) fn ensure_sparse_index_current_with(
        &self,
        engine: &Arc<StorageEngine>,
        nodes: &[UnifiedNode],
    ) -> Result<()> {
        let state = match Self::load_sparse_index_state(engine) {
            Ok(state) => state,
            Err(_) => {
                self.rebuild_sparse_index_with_report()?;
                return Ok(());
            }
        };

        let expected = Self::expected_sparse_index_counts_from(nodes);
        let current = Self::current_sparse_index_counts(engine)?;

        let has_state = state.is_some();
        let needs_rebuild = match &state {
            Some(state) => {
                state.schema_version != engine.tag_key().sparse_schema_version()
                    || state.record_count != expected.record_count
                    || state.posting_entries != current.posting_entries
                    || state.posting_entries != expected.posting_entries
                    || current.posting_entries != expected.posting_entries
            }
            None => {
                expected.record_count > 0
                    || current.record_count > 0
                    || expected.posting_entries > 0
                    || current.posting_entries > 0
            }
        };

        if needs_rebuild {
            self.rebuild_sparse_index_with_report()?;
        } else if !has_state {
            Self::write_sparse_index_state(
                engine,
                &Self::fresh_sparse_index_state(engine.tag_key(), expected),
            )?;
        }

        Ok(())
    }

    pub(crate) fn load_sparse_index_state(
        engine: &StorageEngine,
    ) -> Result<Option<SparseIndexState>> {
        let Some(bytes) = engine.get_from_partition(
            BackendPartition::InternalMetadata,
            super::SPARSE_INDEX_STATE_KEY,
        )?
        else {
            return Ok(None);
        };
        postcard::from_bytes(&bytes)
            .map(Some)
            .map_err(Error::serialization)
    }

    pub(crate) fn write_sparse_index_state(
        engine: &StorageEngine,
        state: &SparseIndexState,
    ) -> Result<()> {
        let bytes = postcard::to_allocvec(state).map_err(Error::serialization)?;
        engine.put_to_partition(
            BackendPartition::InternalMetadata,
            super::SPARSE_INDEX_STATE_KEY,
            &bytes,
        )
    }

    pub(crate) fn fresh_sparse_index_state(
        tag_key: &crate::text_index::TagKey,
        counts: SparseIndexCounts,
    ) -> SparseIndexState {
        SparseIndexState {
            schema_version: tag_key.sparse_schema_version(),
            rebuilt_at_ms: now_ms(),
            record_count: counts.record_count,
            posting_entries: counts.posting_entries,
        }
    }

    pub(crate) fn expected_sparse_index_counts_from(nodes: &[UnifiedNode]) -> SparseIndexCounts {
        let mut counts = SparseIndexCounts::default();
        for node in nodes {
            if let Some(record) = record_from_node(node) {
                counts.record_count += 1;
                counts.posting_entries += sparse_posting_count(&record);
            }
        }
        counts
    }

    pub(crate) fn current_sparse_index_counts(engine: &StorageEngine) -> Result<SparseIndexCounts> {
        let mut counts = SparseIndexCounts::default();
        for (_key, _value) in engine.scan_partition(BackendPartition::SparseIndex)? {
            counts.posting_entries += 1;
        }
        Ok(counts)
    }

    pub(crate) fn rebuild_sparse_index_with_report(&self) -> Result<SparseIndexRebuildReport> {
        let started = web_time::Instant::now();
        let engine = self.engine_handle()?;

        let mut ops = Vec::new();
        let mut counts = SparseIndexCounts::default();

        for (key, _value) in engine.scan_partition(BackendPartition::SparseIndex)? {
            ops.push(BackendWriteOp::Delete {
                partition: BackendPartition::SparseIndex,
                key,
            });
        }

        // FIND-812: same enumeration as the derived/text rebuilds — the backend
        // row set, not `scan_nodes()` (which drops rows whose header/vector
        // does not decode and every non-`Full` vector kind). With the two
        // enumerations disagreeing, the expected count never matched the
        // rebuilt one and the sparse partition was wiped and rewritten on
        // every writable open.
        let rows = engine.scan_rows_for_rebuild()?;
        Self::report_rebuild_gaps("sparse", &rows);
        for node in &rows.nodes {
            if let Some(record) = record_from_node(node) {
                counts.record_count += 1;
                let put_ops = sparse_put_ops(engine.tag_key(), &record)?;
                counts.posting_entries += put_ops.len() as u64;
                ops.extend(put_ops);
            }
        }

        if !ops.is_empty() {
            engine.write_backend_batch(ops)?;
        }
        // FIND-920: the materialization edge — same contract as the text and
        // derived rebuilds. A state-only rewrite never reaches this line.
        crate::metrics::record_sparse_index_rebuilt();

        Self::write_sparse_index_state(
            &engine,
            &Self::fresh_sparse_index_state(engine.tag_key(), counts),
        )?;

        let report = SparseIndexRebuildReport {
            record_count: counts.record_count,
            posting_entries: counts.posting_entries,
            duration_ms: started.elapsed().as_millis() as u64,
        };
        Ok(report)
    }

    pub(crate) fn adjust_sparse_index_state_after_replace(
        engine: &StorageEngine,
        previous: Option<&MemoryRecord>,
        current: Option<&MemoryRecord>,
    ) -> Result<()> {
        let Some(mut state) = Self::load_sparse_index_state(engine)? else {
            return Ok(());
        };
        if state.schema_version != engine.tag_key().sparse_schema_version() {
            return Ok(());
        }

        match (previous, current) {
            (None, Some(current)) => {
                state.record_count = state.record_count.saturating_add(1);
                state.posting_entries = state
                    .posting_entries
                    .saturating_add(sparse_posting_count(current));
            }
            (Some(previous), None) => {
                state.record_count = state.record_count.saturating_sub(1);
                state.posting_entries = state
                    .posting_entries
                    .saturating_sub(sparse_posting_count(previous));
            }
            (Some(previous), Some(current)) => {
                state.posting_entries = state
                    .posting_entries
                    .saturating_sub(sparse_posting_count(previous))
                    .saturating_add(sparse_posting_count(current));
            }
            (None, None) => {}
        }

        Self::write_sparse_index_state(engine, &state)
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use crate::node::SparseVector;

    fn record(namespace: &str, key: &str, sparse: Option<SparseVector>) -> MemoryRecord {
        MemoryRecord {
            namespace: namespace.into(),
            key: key.into(),
            payload: "payload".into(),
            metadata: MemoryMetadata::new(),
            created_at_ms: 100,
            updated_at_ms: 100,
            version: 1,
            node_id: crate::sdk::serialization::memory_node_id(namespace, key),
            vector: None,
            sparse_vector: sparse,
            expires_at_ms: None,
            superseded_by: None,
            superseded_at_ms: None,
            ..Default::default()
        }
    }

    /// `FIND-830`: the record key travels as a blind tag **after** the
    /// `(namespace, dim)` prefix, so the range scan (`scan_prefix`) still finds
    /// every posting of the dim — and the key no longer readable.
    #[test]
    fn sparse_posting_key_roundtrip() {
        let ns = "ns";
        let dim = 42;
        let key = "record-1";
        let tk = crate::text_index::TagKey::Unkeyed;
        let index_key = sparse_posting_key(&tk, ns, dim, key);
        // The key is the scan prefix for (ns, dim) followed by the record tag.
        let prefix = sparse_posting_prefix(&tk, ns, dim);
        assert!(index_key.starts_with(&prefix));
        assert_eq!(
            &index_key[prefix.len()..],
            &crate::text_index::blind_tag(crate::text_index::SPARSE_RECORD_DOMAIN, key.as_bytes())
        );
        // A key for another dim must not share the same prefix.
        assert!(!index_key.starts_with(&sparse_posting_prefix(&tk, ns, dim + 1)));
        // No cleartext record key, and deterministic (a reopen finds it again).
        assert!(
            !index_key
                .windows(key.len())
                .any(|window| window == key.as_bytes()),
            "the record key must not be readable in the sparse posting key: {index_key:?}"
        );
        assert_eq!(index_key, sparse_posting_key(&tk, ns, dim, key));
        assert_ne!(index_key, sparse_posting_key(&tk, ns, dim, "record-2"));
    }

    #[test]
    fn sparse_posting_value_roundtrip() {
        let value = sparse_posting_value(7, 1.25).expect("encode");
        let posting = decode_sparse_posting(&value).expect("decode");
        assert_eq!(posting.node_id, 7);
        assert_eq!(posting.weight, 1.25);
    }

    #[test]
    fn sparse_put_ops_emit_one_posting_per_dim() {
        let mut sparse = SparseVector::new();
        sparse.insert(1, 0.5);
        sparse.insert(2, 1.0);
        let rec = record("ns", "k", Some(sparse));
        let ops = sparse_put_ops(&crate::text_index::TagKey::Unkeyed, &rec).unwrap();
        assert_eq!(ops.len(), 2);
        for op in &ops {
            match op {
                BackendWriteOp::Put { partition, .. } => {
                    assert_eq!(*partition, BackendPartition::SparseIndex);
                }
                _ => panic!("expected Put"),
            }
        }
    }

    #[test]
    fn sparse_ops_empty_without_sparse_vector() {
        let rec = record("ns", "k", None);
        let tk = crate::text_index::TagKey::Unkeyed;
        assert!(sparse_put_ops(&tk, &rec).unwrap().is_empty());
        assert!(sparse_delete_ops(&tk, &rec).is_empty());
    }

    #[test]
    fn sparse_index_ops_for_replace_deletes_previous_then_puts_current() {
        let mut prev = SparseVector::new();
        prev.insert(1, 0.5);
        let mut curr = SparseVector::new();
        curr.insert(1, 0.9);
        curr.insert(2, 0.3);
        let tk = crate::text_index::TagKey::Unkeyed;
        let ops = sparse_index_ops_for_replace(
            &tk,
            Some(&record("ns", "k", Some(prev))),
            Some(&record("ns", "k", Some(curr))),
        )
        .unwrap();
        assert_eq!(ops.len(), 3); // 1 delete + 2 puts
    }
}
