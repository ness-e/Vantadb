//! Graph-node and edge operations on `Embedded`.
//!
//! Owns direct node CRUD (`insert_node`, `get_node`, `delete_node`), edge
//! operations (`add_edge`, `remove_edge`), IQL execution (`query`), snapshot
//! export/restore (`collect_graph_nodes`, `restore_graph_nodes`), and the
//! segment-optimizer entry points (`vacuum`, `pipeline`, `optimizer_config`,
//! `set_optimizer_config` — colocated here because they share the engine
//! handle with node operations and are rarely used outside the graph path).
//!
//! Extracted from `sdk::api` (REVIEW-12, 2026-08-30).

use super::super::builder::Embedded;
use super::super::types::*;
use crate::backend::BackendPartition;
use crate::error::{Error, Result};
use crate::executor::Executor;
use crate::node::{FieldValue, UnifiedNode, VectorRepresentations};
use crate::sdk::serialization::{now_ms, validate_vector_dimension};

/// MEMG-03 canonical lineage labels: edge `superseded_by` runs old → new
/// (mirrors `MemoryRecord::superseded_by`); edge `derived_from` runs
/// child → parent (mirrors `MemoryRecord::derived_from`). The record field is
/// canonical data; the edge is derived navigability created by the op
/// (`supersede`, derived `put`).
pub(crate) const LABEL_SUPERSEDED_BY: &str = "superseded_by";
pub(crate) const LABEL_SUPERSEDES_EDGE: &str = "supersedes_edge";
pub(crate) const LABEL_DERIVED_FROM: &str = "derived_from";

/// Ids marked in the Tombstones partition, resolved **once** per traversal.
///
/// FIND-1021: `get_many` already drops rows whose vector-store header is
/// tombstoned, but the ids of a graph export come from a raw
/// `scan_keys(Default)`, so the partition is the second (legacy) marker and has
/// to be consulted. Once per traversal, not once per node.
///
/// ponytail: no cap — the partition is only read here and only
/// `purge_permanent` deletes from it (same ceiling `physical_plan::scan`
/// declares); a writer that starts filling it needs a declared limit
/// (`memory-budget.md` R-4).
fn tombstone_ids(
    engine: &crate::storage::StorageEngine,
) -> Result<std::collections::HashSet<u128>> {
    let mut ids = std::collections::HashSet::new();
    for key_bytes in engine.backend.scan_keys(BackendPartition::Tombstones)? {
        if let Ok(arr) = <[u8; 16]>::try_from(key_bytes.as_slice()) {
            ids.insert(u128::from_le_bytes(arr));
        }
    }
    Ok(ids)
}

impl Embedded {
    /// Insert or update a node directly. The `input` provides id, content, vector, and fields.
    #[tracing::instrument(skip(self), err)]
    pub fn insert_node(&self, input: NodeInput) -> Result<()> {
        self.check_read_only()?;
        // FIND-570: `u128::MAX` is reserved for synthetic aggregate rows. The
        // id is caller-supplied and never validated, so without this guard a
        // real node could carry the marker and a consumer could not tell it
        // from an aggregate row.
        if input.id == crate::physical_plan::SYNTHETIC_ROW_ID {
            return Err(crate::error::Error::Validation {
                field: "id".to_string(),
                reason: "u128::MAX is reserved for synthetic aggregate rows".to_string(),
            });
        }
        let engine = self.engine_handle()?;
        let mut node = UnifiedNode::new(input.id);

        if let Some(content) = input.content {
            node.set_field("content", FieldValue::String(content));
        }

        for (key, value) in input.fields {
            node.set_field(key, value.into());
        }

        if let Some(vector) = input.vector.filter(|v| Self::usable_vector(v)) {
            // FIND-488: the index holds vectors of ONE dimension. A vector of
            // another length was accepted and then silently dropped at query
            // time (the NaN sentinel), so the node was invisible to search
            // without any error. Reject it at the entry point, like the
            // memory path does (FIND-411).
            validate_vector_dimension(engine.hnsw.load().vector_dimension(), vector.len())?;
            node.vector = VectorRepresentations::Full(vector);
            node.flags.set(crate::node::NodeFlags::HAS_VECTOR);
        }

        engine.insert(&node)
    }

    /// Retrieve a node by its numeric id. Returns `None` if the id does not exist.
    #[tracing::instrument(skip(self), err)]
    pub fn get_node(&self, id: u128) -> Result<Option<NodeRecord>> {
        let engine = self.engine_handle()?;
        engine
            .get(id)
            .map(|node| node.map(|n| engine.node_to_record(n)))
    }

    /// Delete a node by its numeric id. The `reason` string is recorded for auditing.
    #[tracing::instrument(skip(self), err)]
    pub fn delete_node(&self, id: u128, reason: &str) -> Result<()> {
        self.check_read_only()?;
        self.engine_handle()?.delete(id, reason)
    }

    /// Purge tombstoned nodes from the HNSW index (vacuum).
    ///
    /// Scans all HNSW nodes and removes those flagged as tombstones.
    /// Returns a `VacuumReport` with counts and timing.
    pub fn vacuum(&self) -> Result<crate::storage::engine::VacuumReport> {
        self.check_read_only()?;
        self.engine_handle()?.vacuum()
    }

    /// Run the segment optimizer pipeline (vacuum → merge → reindex).
    ///
    /// Each phase is logged independently; a phase failure does not abort
    /// subsequent phases.
    pub fn pipeline(
        &self,
        mode: crate::storage::engine::PipelineMode,
    ) -> Result<crate::storage::engine::PipelineReport> {
        self.check_read_only()?;
        self.engine_handle()?.run_pipeline(mode)
    }

    /// Return the current segment optimizer configuration.
    pub fn optimizer_config(&self) -> crate::storage::engine::SegmentOptimizerConfig {
        self.config.segment_optimizer
    }

    /// Override the segment optimizer configuration.
    ///
    /// The new config takes effect on the next pipeline invocation.
    pub fn set_optimizer_config(&mut self, cfg: crate::storage::engine::SegmentOptimizerConfig) {
        self.config.segment_optimizer = cfg;
    }

    /// Add a directed edge between two nodes.
    ///
    /// Automatically creates a reverse edge on the target node, enabling
    /// bidirectional traversal queries.
    #[tracing::instrument(skip(self), err)]
    pub fn add_edge(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
        weight: Option<f32>,
        created_at_ms: Option<u64>,
    ) -> Result<()> {
        self.check_read_only()?;
        crate::metrics::record_graph_op("add_edge");
        let engine = self.engine_handle()?;
        // FIND-773: `get` → `push` → `insert` is a read-modify-write of the
        // node's **whole** edge list. The engine's `insert_lock` only
        // serializes the individual write, so two writers both read the same
        // list and the last `insert` wins — the loser's edge vanishes with no
        // error, indistinguishable from an edge nobody created (measured:
        // 636 of 800 edges lost with 8 concurrent writers).
        //
        // Same idiom as `insert_one_internal`/`put_batch_inner`/`delete_inner`
        // (the other read-modify-writes on this handle): the engine-owned
        // `purge_lock` **write** guard spans the entire sequence, both halves
        // included; it is shared by every `Embedded` wrapper over the same
        // engine (`from_engine`, FIND-651), so two PyO3/WASM/MCP handles
        // cannot race each other either.
        //
        // ponytail: one handle-wide write lock instead of a per-node lock —
        // an edge touches TWO nodes, so per-node locks need a total order or
        // they deadlock on A→B racing B→A. Ceiling: edge writes now serialize
        // against the other SDK read-modify-writes on this handle (they did
        // already contend on the engine's `insert_lock`). Escape hatch if
        // write throughput ever demands it: a striped lock keyed by the
        // ordered `(min(src,dst), max(src,dst))` pair.
        //
        // Not covered here: `remove_edge`/`ensure_edge` reach the same
        // read-modify-write and are called *from inside* the guard above
        // (`memory.rs`), so their public wrappers take this same guard and the
        // internal callers use the `*_locked` variants (FIND-809).
        let _write_guard = self.purge_lock.write();
        let label_id = engine.intern_label(label);
        let w = weight.unwrap_or(1.0);
        // Both the forward and reverse edge share the same logical creation time.
        let ts = created_at_ms.unwrap_or_else(now_ms);

        let mut source = engine
            .get(source_id)?
            .ok_or(Error::NodeNotFound(source_id))?;
        source.edges.push(crate::node::Edge {
            target: target_id,
            label_id,
            weight: w,
            reverse: false,
            created_at_ms: ts,
        });
        engine.insert(&source)?;

        let mut target = engine
            .get(target_id)?
            .ok_or(Error::NodeNotFound(target_id))?;
        target.edges.push(crate::node::Edge {
            target: source_id,
            label_id,
            weight: w,
            reverse: true,
            created_at_ms: ts,
        });
        engine.insert(&target)
    }

    /// Remove all edges between two nodes with the given label (both directions).
    ///
    /// Serialized against every other edge write on this handle: this is a
    /// read-modify-write of **both** nodes' whole edge lists (FIND-809, same
    /// defect `add_edge` had in FIND-773 — measured: 525 of 800 removals lost
    /// with 8 concurrent writers).
    #[tracing::instrument(skip(self), err)]
    pub fn remove_edge(&self, source_id: u128, target_id: u128, label: &str) -> Result<()> {
        self.check_read_only()?;
        let _write_guard = self.purge_lock.write();
        self.remove_edge_locked(source_id, target_id, label)
    }

    /// [`Embedded::remove_edge`] without the `purge_lock` guard: the caller
    /// already holds the write guard (the `*_locked` convention of
    /// `.opencode/rules/concurrency-async.md` §8). Taking it again would
    /// deadlock — `parking_lot::RwLock` is not reentrant.
    pub(crate) fn remove_edge_locked(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
    ) -> Result<()> {
        crate::metrics::record_graph_op("remove_edge");
        let engine = self.engine_handle()?;
        let label_id = engine.intern_label(label);

        let mut source = engine
            .get(source_id)?
            .ok_or(Error::NodeNotFound(source_id))?;
        source
            .edges
            .retain(|e| !(e.target == target_id && e.label_id == label_id));
        engine.insert(&source)?;

        let mut target = engine
            .get(target_id)?
            .ok_or(Error::NodeNotFound(target_id))?;
        target
            .edges
            .retain(|e| !(e.target == source_id && e.label_id == label_id));
        engine.insert(&target)
    }

    /// MEMG-03: idempotently ensure a labeled bidirectional edge exists between
    /// two existing nodes. Unlike [`Embedded::add_edge`], a half that is
    /// already present (forward on `source_id`, reverse on `target_id`) is left
    /// as-is — lineage ops (`supersede`, derived `put`) are safe to re-run
    /// without duplicating edges. Returns `true` when at least one half was
    /// created, `false` when the edge already existed in full.
    ///
    /// Serialized like [`Embedded::add_edge`]: the existence check and the
    /// push are one read-modify-write of both nodes (FIND-809).
    #[tracing::instrument(skip(self), err)]
    pub(crate) fn ensure_edge(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
    ) -> Result<bool> {
        self.check_read_only()?;
        let _write_guard = self.purge_lock.write();
        self.ensure_edge_locked(source_id, target_id, label)
    }

    /// [`Embedded::ensure_edge`] without the `purge_lock` guard (caller already
    /// holds the write guard — §8 `*_locked` convention).
    pub(crate) fn ensure_edge_locked(
        &self,
        source_id: u128,
        target_id: u128,
        label: &str,
    ) -> Result<bool> {
        crate::metrics::record_graph_op("ensure_edge");
        let engine = self.engine_handle()?;
        let label_id = engine.intern_label(label);
        let ts = now_ms();

        let mut source = engine
            .get(source_id)?
            .ok_or(Error::NodeNotFound(source_id))?;
        let mut target = engine
            .get(target_id)?
            .ok_or(Error::NodeNotFound(target_id))?;

        let mut created = false;
        if !source
            .edges
            .iter()
            .any(|e| e.target == target_id && e.label_id == label_id && !e.reverse)
        {
            source.edges.push(crate::node::Edge {
                target: target_id,
                label_id,
                weight: 1.0,
                reverse: false,
                created_at_ms: ts,
            });
            engine.insert(&source)?;
            created = true;
        }
        if !target
            .edges
            .iter()
            .any(|e| e.target == source_id && e.label_id == label_id && e.reverse)
        {
            target.edges.push(crate::node::Edge {
                target: source_id,
                label_id,
                weight: 1.0,
                reverse: true,
                created_at_ms: ts,
            });
            engine.insert(&target)?;
            created = true;
        }
        Ok(created)
    }

    /// Collect every live non-memory-record node as an SDK record (CORE-02).
    ///
    /// Nodes that carry [`FIELD_NAMESPACE`](crate::sdk::FIELD_NAMESPACE) belong to the memory-record layer
    /// and are exported by the memory snapshot (`collect_all_deduped`); every
    /// other live node is a graph node (created via `insert_node`, `add_edge`
    /// or IQL INSERT/RELATE). The WASM binding persists these alongside
    /// `db_state.json` so the graph store survives an OPFS/IDB reopen.
    pub fn collect_graph_nodes(&self) -> Result<Vec<NodeRecord>> {
        let engine = self.engine_handle()?;
        // FIND-515: the id **is** the key; the value is the node payload, which
        // `get_many` below fetches anyway — decrypting it here too would be one
        // wasted AEAD per node on an encrypted database.
        let ids: Vec<u128> = engine
            .backend
            .scan_keys(BackendPartition::Default)?
            .iter()
            .filter_map(|key_bytes| {
                let arr: [u8; 16] = key_bytes.as_slice().try_into().ok()?;
                Some(u128::from_le_bytes(arr))
            })
            .collect();
        // FIND-1021: resolve the Tombstones partition once per traversal. The
        // old loop called `engine.is_deleted(node.id)` per node - one backend
        // GET each, the same N+1 `FIND-567` removed from `physical_scan` and the
        // vector path.
        let tombstones = tombstone_ids(&engine)?;
        let mut out = Vec::new();
        for mut node in engine.get_many(&ids)? {
            if tombstones.contains(&node.id) {
                continue;
            }
            if node
                .relational
                .contains_key(super::super::serialization::FIELD_NAMESPACE)
            {
                continue; // memory record — owned by the memory snapshot
            }
            out.push(engine.node_to_record(std::mem::take(&mut node)));
        }
        Ok(out)
    }

    /// Restore graph nodes previously exported by [`Embedded::collect_graph_nodes`]
    /// (CORE-02). Edge labels are re-interned into the fresh engine's label
    /// table; weights, direction (`reverse`) and creation timestamps are
    /// preserved so traversal behaves identically after restore. Returns the
    /// number of nodes restored.
    pub fn restore_graph_nodes(&self, records: Vec<NodeRecord>) -> Result<usize> {
        self.check_read_only()?;
        crate::metrics::record_graph_op("restore_graph_nodes");
        let engine = self.engine_handle()?;
        let mut restored = 0usize;
        for record in records {
            let mut node = UnifiedNode::new(record.id);
            for (key, value) in record.fields {
                node.set_field(&key, value.into());
            }
            if let Some(vector) = record.vector.filter(|v| Self::usable_vector(v)) {
                // FIND-488: same rule as `insert_node` — the restored index
                // holds vectors of ONE dimension, so a record with a vector of
                // another length would be restored and then dropped at query
                // time (invisible to search, no error).
                validate_vector_dimension(engine.hnsw.load().vector_dimension(), vector.len())?;
                node.vector = VectorRepresentations::Full(vector);
                node.flags.set(crate::node::NodeFlags::HAS_VECTOR);
            }
            for edge in record.edges {
                let label_id = engine.intern_label(&edge.label);
                node.edges.push(crate::node::Edge {
                    target: edge.target,
                    label_id,
                    weight: edge.weight,
                    reverse: edge.reverse,
                    created_at_ms: edge.created_at_ms,
                });
            }
            node.tier = match record.tier {
                StorageTier::Hot => crate::node::NodeTier::Hot,
                StorageTier::Cold => crate::node::NodeTier::Cold,
            };
            node.confidence_score = record.confidence_score;
            node.importance = record.importance;
            node.hits = record.hits;
            node.last_accessed = record.last_accessed;
            node.epoch = record.epoch;
            engine.insert(&node)?;
            restored += 1;
        }
        Ok(restored)
    }

    /// Execute an IQL query.
    #[tracing::instrument(skip(self), err)]
    pub fn query(&self, query: &str) -> Result<QueryResult> {
        let engine = self.engine_handle()?;
        let executor = Executor::new(&engine);
        let result = executor.execute_hybrid(query)?;
        Ok(match result {
            crate::executor::ExecutionResult::Read(nodes) => QueryResult::Read(
                nodes
                    .into_iter()
                    .map(|n| engine.node_to_record(n))
                    .collect(),
            ),
            crate::executor::ExecutionResult::Write {
                affected_nodes,
                message,
                node_id,
                degraded,
            } => QueryResult::Write {
                affected_nodes,
                message,
                node_id,
                degraded,
            },
            crate::executor::ExecutionResult::StaleContext(node_id) => {
                QueryResult::StaleContext { node_id }
            }
        })
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use crate::backend::{BackendCapabilities, BackendWriteOp, Scannable, StorageBackend};
    use crate::config::Config;
    use crate::storage::StorageEngine;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// Counting decorator: FIND-1021 measures the tombstone I/O a traversal does.
    /// Test-only: production code never counts.
    struct ProbeBackend {
        inner: Arc<dyn StorageBackend>,
        tombstone_gets: AtomicUsize,
        tombstone_scans: AtomicUsize,
    }

    impl Scannable for ProbeBackend {
        fn scan(&self, partition: BackendPartition) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
            if partition == BackendPartition::Tombstones {
                self.tombstone_scans.fetch_add(1, Ordering::SeqCst);
            }
            self.inner.scan(partition)
        }

        fn scan_prefix_iter<'a>(
            &'a self,
            partition: BackendPartition,
            prefix: &'a [u8],
        ) -> Result<Box<dyn Iterator<Item = Result<(Vec<u8>, Vec<u8>)>> + 'a>> {
            self.inner.scan_prefix_iter(partition, prefix)
        }
    }

    impl StorageBackend for ProbeBackend {
        fn put(&self, partition: BackendPartition, key: &[u8], value: &[u8]) -> Result<()> {
            self.inner.put(partition, key, value)
        }

        fn get(&self, partition: BackendPartition, key: &[u8]) -> Result<Option<Vec<u8>>> {
            if partition == BackendPartition::Tombstones {
                self.tombstone_gets.fetch_add(1, Ordering::SeqCst);
            }
            self.inner.get(partition, key)
        }

        fn delete(&self, partition: BackendPartition, key: &[u8]) -> Result<()> {
            self.inner.delete(partition, key)
        }

        fn write_batch(&self, ops: Vec<BackendWriteOp>) -> Result<()> {
            self.inner.write_batch(ops)
        }

        fn capabilities(&self) -> BackendCapabilities {
            self.inner.capabilities()
        }
    }

    /// In-memory `Embedded` whose backend counts tombstone probes.
    fn probe_embedded() -> (Embedded, Arc<StorageEngine>, Arc<ProbeBackend>) {
        let config = Config {
            backend_kind: crate::storage::BackendKind::InMemory,
            read_only: false,
            ..Config::default()
        };
        let mut engine =
            StorageEngine::open_with_config(":memory:", Some(config)).expect("open in-memory");
        let probe = Arc::new(ProbeBackend {
            inner: engine.backend.clone(),
            tombstone_gets: AtomicUsize::new(0),
            tombstone_scans: AtomicUsize::new(0),
        });
        engine.backend = probe.clone();
        let engine = Arc::new(engine);
        (Embedded::from_engine(engine.clone()), engine, probe)
    }

    fn graph_node(id: u128) -> UnifiedNode {
        let mut node = UnifiedNode::new(id);
        node.set_field("type", FieldValue::String("Probe".into()));
        node
    }

    /// FIND-1021: the traversal asked the Tombstones partition once **per node**
    /// (`is_deleted` → `backend.get`). The set is resolved once per traversal, so
    /// exporting N nodes costs O(1) tombstone I/O, not O(N).
    #[test]
    fn f1021_collect_graph_nodes_probes_tombstones_once() {
        let (db, engine, probe) = probe_embedded();
        for i in 0..50u128 {
            engine.insert(&graph_node(9_000 + i)).expect("insert");
        }
        let gets_before = probe.tombstone_gets.load(Ordering::SeqCst);
        let scans_before = probe.tombstone_scans.load(Ordering::SeqCst);

        let records = db.collect_graph_nodes().expect("collect graph nodes");
        assert_eq!(records.len(), 50, "every live node is exported");

        assert_eq!(
            probe.tombstone_gets.load(Ordering::SeqCst) - gets_before,
            0,
            "no per-node `is_deleted` backend GET"
        );
        assert_eq!(
            probe.tombstone_scans.load(Ordering::SeqCst) - scans_before,
            1,
            "the tombstone set is resolved exactly once per traversal"
        );
    }

    /// FIND-1021 (P2-01): the cost test alone would stay green if the tombstone
    /// filter stopped working. A node whose id is in the Tombstones partition
    /// must not be exported.
    #[test]
    fn f1021_tombstoned_node_is_not_exported() {
        let (db, engine, _probe) = probe_embedded();
        engine.insert(&graph_node(9_100)).expect("insert live");
        engine.insert(&graph_node(9_101)).expect("insert dead");
        engine
            .put_to_partition(BackendPartition::Tombstones, &9_101u128.to_le_bytes(), b"1")
            .expect("write tombstone");

        let exported: Vec<u128> = db
            .collect_graph_nodes()
            .expect("collect graph nodes")
            .into_iter()
            .map(|record| record.id)
            .collect();
        assert_eq!(
            exported,
            vec![9_100],
            "the tombstoned id must be excluded; the live one must survive"
        );
    }
}
