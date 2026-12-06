//! Physical scan operator: iterates all nodes of a given entity type.
//!
//! Split out of the monolithic `physical_plan` module (REVIEW-05).

use crate::backend::BackendPartition;
use crate::error::{Error, Result};
use crate::node::UnifiedNode;
use crate::query::PhysicalOperator;
use crate::storage::StorageEngine;
use std::collections::HashSet;

// ─── Physical Scan Operator ──────────────────────────────────

/// Maximum number of nodes a scan holds materialized at once (FIND-561).
///
/// `memory-budget.md` R-4: a resident structure that grows with the dataset
/// declares its ceiling. A node costs ~9 KB (fields + a 1536-d f32 vector), so
/// 1024 rows ≈ 9 MB — flat in `N`. Before this cap `open()` kept every row
/// (`100k × ~9 KB ≈ 0.9 GB`).
pub(crate) const SCAN_BATCH_NODES: usize = 1024;

/// Physical scan operator that iterates all nodes of a given entity type.
pub struct PhysicalScan<'a> {
    /// Storage engine reference.
    storage: &'a StorageEngine,
    /// Entity type to scan.
    entity: String,
    /// Ids of the rows that pass the entity gate, in backend order.
    pending_ids: Vec<u128>,
    /// Position in `pending_ids`.
    ids_cursor: usize,
    /// Ids marked in the Tombstones partition, resolved **once** per scan
    /// (FIND-567: the old `is_deleted` call was one backend GET per row).
    ///
    /// ponytail: no cap — the partition is only ever read here and only
    /// `purge_permanent` deletes from it; if a writer ever starts filling it,
    /// this set needs a declared ceiling (`memory-budget.md` R-4).
    tombstones: HashSet<u128>,
    /// Current materialized window (`SCAN_BATCH_NODES` rows max).
    batch: Vec<UnifiedNode>,
    /// Current position in the materialized window.
    cursor: usize,
}

impl<'a> PhysicalScan<'a> {
    /// Create a new scan operator for the given entity.
    pub fn new(storage: &'a StorageEngine, entity: String) -> Self {
        Self {
            storage,
            entity,
            pending_ids: Vec::new(),
            ids_cursor: 0,
            tombstones: HashSet::new(),
            batch: Vec::new(),
            cursor: 0,
        }
    }

    /// Resolve the Tombstones partition once instead of probing it per row.
    fn load_tombstones(storage: &StorageEngine) -> Result<HashSet<u128>> {
        let mut ids = HashSet::new();
        for (key_bytes, _) in storage.backend.scan(BackendPartition::Tombstones)? {
            if let Ok(arr) = <[u8; 16]>::try_from(key_bytes.as_slice()) {
                ids.insert(u128::from_le_bytes(arr));
            }
        }
        Ok(ids)
    }

    /// Materialize the next window of rows, or return `false` when exhausted.
    ///
    /// `get_many` itself drops rows whose vector-store header is tombstoned
    /// (`get.rs`, `FLAG_TOMBSTONE`), so the window never carries dead rows.
    fn fill_batch(&mut self) -> Result<bool> {
        self.batch.clear();
        self.cursor = 0;
        loop {
            if self.ids_cursor >= self.pending_ids.len() {
                return Ok(false);
            }
            let end = (self.ids_cursor + SCAN_BATCH_NODES).min(self.pending_ids.len());
            let window = &self.pending_ids[self.ids_cursor..end];
            self.ids_cursor = end;
            self.batch = self.storage.get_many(window)?;
            if !self.batch.is_empty() {
                // FIND-561 (P2-01 R2): the window is also bounded in **bytes**,
                // not only in rows — 1024 rows of 1 MB payloads are ~1 GB. The
                // measurement happens right after `get_many` decodes the batch
                // (it decodes atomically), so an oversized window is rejected
                // instead of being handed downstream and accumulated.
                let bytes = crate::physical_plan::nodes_resident_bytes(&self.batch);
                crate::physical_plan::ensure_materialization_cap("scan window", bytes)?;
                return Ok(true);
            }
        }
    }
}

/// Entity gate over the relational map: `type` or the memory-record namespace
/// table name (MCP-29). Shared by the streaming key prefilter and `next()`.
fn entity_matches(entity: &str, relational: &crate::node::RelFields) -> bool {
    if entity == "*" {
        return true;
    }
    if let Some(crate::node::FieldValue::String(t)) = relational.get("type") {
        if t == entity {
            return true;
        }
    }
    if let Some(crate::node::FieldValue::String(ns)) =
        relational.get(crate::sdk::serialization::FIELD_NAMESPACE)
    {
        if crate::sdk::serialization::iql_table_name_for_namespace(ns) == entity {
            return true;
        }
    }
    false
}

/// Apply `entity_matches` to the raw metadata value **before** `get_many`
/// decodes the vector and builds a node (FIND-561).
fn metadata_matches(entity: &str, value: &[u8]) -> bool {
    if entity == "*" {
        return true;
    }
    match crate::storage::ops::deserialize_node_payload::<crate::storage::ops::NodeMetadata>(
        value,
        "node metadata",
    ) {
        Ok(meta) => entity_matches(entity, &meta.relational),
        Err(_) => false,
    }
}

impl PhysicalOperator for PhysicalScan<'_> {
    fn open(&mut self) -> Result<()> {
        self.pending_ids.clear();
        self.ids_cursor = 0;
        self.tombstones.clear();
        self.batch.clear();
        self.cursor = 0;

        // FIND-524: the `X#<id>` entity form requires a numeric id.
        // `FROM NODE#abc` used to fall through to the full scan below and —
        // because the entity contains `#` — `next()` returned the first live
        // node of the whole base with no error. An agent writing
        // `FROM NODE#agent42` (a symbolic id) got back an arbitrary node with
        // misplaced confidence. Validate the id instead of degrading.
        if let Some(hash_at) = self.entity.find('#') {
            let id_part = &self.entity[hash_at + 1..];
            match id_part.parse::<u128>() {
                Ok(id) => {
                    self.batch = self.storage.get_many(&[id])?;
                    return Ok(());
                }
                Err(_) => {
                    return Err(Error::Validation {
                        field: "entity".to_string(),
                        reason: format!(
                            "invalid node reference `{}`: `X#<id>` requires an unsigned integer id",
                            self.entity
                        ),
                    });
                }
            }
        }

        self.tombstones = Self::load_tombstones(self.storage)?;

        // ponytail: the backend scan still materializes the whole Default
        // partition (key + metadata, ~1-3 KB/row). Streaming it needs
        // `scan_prefix_iter` to be `Send + Sync` (it is not) or a range API on
        // `StorageBackend` — trait work outside this task. What changed here is
        // the 0.9 GB of *nodes*: they are now decoded one window at a time.
        let records = self.storage.backend.scan(BackendPartition::Default)?;
        for (key_bytes, value) in records {
            let Ok(arr) = <[u8; 16]>::try_from(key_bytes.as_slice()) else {
                continue;
            };
            let id = u128::from_le_bytes(arr);
            if self.tombstones.contains(&id) || !metadata_matches(&self.entity, &value) {
                continue;
            }
            self.pending_ids.push(id);
        }
        Ok(())
    }

    fn next(&mut self) -> Result<Option<UnifiedNode>> {
        loop {
            while self.cursor < self.batch.len() {
                let node = &self.batch[self.cursor];
                self.cursor += 1;

                if self.tombstones.contains(&node.id) {
                    continue;
                }

                // Streamed rows already passed `metadata_matches`; the single-id
                // path (`X#<id>`) asked for this exact node.
                return Ok(Some(node.clone()));
            }
            if !self.fill_batch()? {
                return Ok(None);
            }
        }
    }

    fn close(&mut self) -> Result<()> {
        self.pending_ids.clear();
        self.ids_cursor = 0;
        self.tombstones.clear();
        self.batch.clear();
        self.cursor = 0;
        Ok(())
    }
}

#[cfg(test)]
#[allow(missing_docs)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::executor::Executor;
    use crate::node::FieldValue;
    use crate::sdk::serialization::iql_table_name_for_namespace;
    use crate::storage::{BackendKind, StorageEngine};

    use crate::backend::{
        BackendCapabilities, BackendPartition, BackendWriteOp, Scannable, StorageBackend,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn in_memory_engine() -> StorageEngine {
        let config = Config {
            backend_kind: BackendKind::InMemory,
            read_only: false,
            ..Config::default()
        };
        StorageEngine::open_with_config(":memory:", Some(config)).expect("open in-memory engine")
    }

    /// Counting decorator: measures the I/O the scan does per row and per
    /// partition (FIND-567 / FIND-561). Test-only: production code never
    /// counts.
    struct ProbeBackend {
        inner: Arc<dyn StorageBackend>,
        tombstone_gets: AtomicUsize,
        tombstone_scans: AtomicUsize,
        max_get_many: AtomicUsize,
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

        fn get_many(
            &self,
            partition: BackendPartition,
            keys: &[&[u8]],
        ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
            if partition == BackendPartition::Default {
                self.max_get_many.fetch_max(keys.len(), Ordering::SeqCst);
            }
            self.inner.get_many(partition, keys)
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

    /// Engine with a counting backend installed after construction.
    fn probe_engine() -> (StorageEngine, Arc<ProbeBackend>) {
        let mut engine = in_memory_engine();
        let probe = Arc::new(ProbeBackend {
            inner: engine.backend.clone(),
            tombstone_gets: AtomicUsize::new(0),
            tombstone_scans: AtomicUsize::new(0),
            max_get_many: AtomicUsize::new(0),
        });
        engine.backend = probe.clone();
        (engine, probe)
    }

    /// FIND-567: `PhysicalScan` asked the Tombstones partition once **per row**
    /// (`is_deleted` → `backend.get`). The set is resolved once per scan, so a
    /// scan of N rows costs O(1) tombstone I/O, not O(N).
    #[test]
    fn f567_scan_does_not_probe_tombstones_per_row() {
        let (storage, probe) = probe_engine();
        for i in 0..50u128 {
            storage
                .insert(&memory_shaped_node(20_000 + i, "ProbeNs", "k"))
                .expect("insert");
        }
        assert_eq!(select_ids(&storage, "SELECT * FROM ProbeNs").len(), 50);

        assert_eq!(
            probe.tombstone_gets.load(Ordering::SeqCst),
            0,
            "no per-row `is_deleted` backend GET"
        );
        assert!(
            probe.tombstone_scans.load(Ordering::SeqCst) == 1,
            "the tombstone set is resolved exactly once per scan (got {})",
            probe.tombstone_scans.load(Ordering::SeqCst)
        );
    }

    /// FIND-567 (P2-01): the cost test alone would stay green if the snapshot
    /// stopped filtering. A row whose id is in the Tombstones partition must
    /// not come out of the scan.
    #[test]
    fn f567_tombstoned_id_is_filtered_from_the_scan() {
        let storage = in_memory_engine();
        storage
            .insert(&memory_shaped_node(40_001, "TombNs", "k1"))
            .expect("insert");
        storage
            .insert(&memory_shaped_node(40_002, "TombNs", "k2"))
            .expect("insert");
        storage
            .put_to_partition(
                BackendPartition::Tombstones,
                &40_001u128.to_le_bytes(),
                b"1",
            )
            .expect("write tombstone");

        assert_eq!(
            select_ids(&storage, "SELECT * FROM TombNs"),
            vec![40_002],
            "the tombstoned id must be excluded; the live one must survive"
        );
    }

    /// FIND-561: `open()` used to materialize **every** row (`get_many` over
    /// all ids). A scan now decodes at most `SCAN_BATCH_NODES` rows at a time,
    /// so the resident node payload is flat in `N` (100k × ~9 KB ≈ 0.9 GB
    /// before).
    #[test]
    fn f561_scan_materializes_nodes_in_bounded_batches() {
        let (storage, probe) = probe_engine();
        let rows = SCAN_BATCH_NODES + 200;
        for i in 0..rows as u128 {
            storage
                .insert(&memory_shaped_node(30_000 + i, "BatchNs", "k"))
                .expect("insert");
        }

        assert_eq!(select_ids(&storage, "SELECT * FROM BatchNs").len(), rows);

        let largest = probe.max_get_many.load(Ordering::SeqCst);
        assert!(
            largest <= SCAN_BATCH_NODES,
            "at most one window of rows may be resident, got {largest} ids in one get_many"
        );
        assert!(
            largest > 0,
            "the scan must still fetch rows (otherwise the bound proves nothing)"
        );
    }

    /// Node with the exact relational shape `memory_record_to_node_owned`
    /// produces (reserved `__vanta_*` fields, no `type`).
    fn memory_shaped_node(id: u128, namespace: &str, key: &str) -> UnifiedNode {
        let mut node = UnifiedNode::new(id);
        node.set_field(
            crate::sdk::serialization::FIELD_NAMESPACE,
            FieldValue::String(namespace.to_string()),
        );
        node.set_field(
            crate::sdk::serialization::FIELD_KEY,
            FieldValue::String(key.to_string()),
        );
        node.set_field(
            crate::sdk::serialization::FIELD_PAYLOAD,
            FieldValue::String("payload".to_string()),
        );
        node
    }

    fn select_ids(storage: &StorageEngine, query: &str) -> Vec<u128> {
        let executor = Executor::new(storage);
        match executor.execute_hybrid(query).expect("execute") {
            crate::executor::ExecutionResult::Read(nodes) => nodes.iter().map(|n| n.id).collect(),
            other => panic!("expected Read result, got {other:?}"),
        }
    }

    #[test]
    fn sanitization_maps_invalid_ident_chars() {
        assert_eq!(iql_table_name_for_namespace("ProbeNs"), "ProbeNs");
        assert_eq!(
            iql_table_name_for_namespace("mmd/s1/history"),
            "mmd_s1_history"
        );
        assert_eq!(iql_table_name_for_namespace("my-ns"), "my_ns");
        // ident parser requires a leading letter or '_'
        assert_eq!(iql_table_name_for_namespace("9lives"), "_9lives");
        assert_eq!(iql_table_name_for_namespace(".hidden"), "_.hidden");
    }

    /// MCP-29 happy path + legacy policy: records written before this feature
    /// (no `type` field) are visible immediately — no migration needed.
    #[test]
    fn select_from_namespace_reaches_memory_record_without_migration() {
        let storage = in_memory_engine();
        storage
            .insert(&memory_shaped_node(1001, "ProbeNs", "k1"))
            .expect("insert");
        assert_eq!(select_ids(&storage, "SELECT * FROM ProbeNs"), vec![1001]);
    }

    #[test]
    fn namespace_with_slashes_is_queryable_via_sanitized_table() {
        let storage = in_memory_engine();
        storage
            .insert(&memory_shaped_node(2002, "mmd/s1/history", "k2"))
            .expect("insert");
        assert_eq!(
            select_ids(&storage, "SELECT * FROM mmd_s1_history"),
            vec![2002]
        );
    }

    /// Collision policy: a graph type and a namespace sanitizing to the same
    /// table name are a UNION (both returned). Documented behavior.
    #[test]
    fn collision_between_graph_type_and_namespace_returns_union() {
        let storage = in_memory_engine();
        let mut graph_node = UnifiedNode::new(3003);
        graph_node.set_field("type", FieldValue::String("Foo".to_string()));
        storage.insert(&graph_node).expect("insert graph node");
        storage
            .insert(&memory_shaped_node(3004, "Foo", "k3"))
            .expect("insert memory record");

        let mut ids = select_ids(&storage, "SELECT * FROM Foo");
        ids.sort_unstable();
        assert_eq!(ids, vec![3003, 3004]);
    }

    #[test]
    fn unknown_table_still_returns_empty_without_error() {
        let storage = in_memory_engine();
        storage
            .insert(&memory_shaped_node(4005, "RealNs", "k4"))
            .expect("insert");
        assert!(select_ids(&storage, "SELECT * FROM MissingNs").is_empty());
    }

    /// FIND-524: `FROM NODE#<no-numérico>` caía al escaneo completo y — como
    /// la entidad contiene `#` — `next()` devolvía el primer nodo vivo de
    /// toda la base, sin error. Un caller agent-facing recibía un nodo con
    /// confianza incorrecta ("este es el nodo 42" sin serlo).
    #[test]
    fn from_node_non_numeric_id_is_a_validation_error_not_an_arbitrary_node() {
        let storage = in_memory_engine();
        storage
            .insert(&memory_shaped_node(7001, "ProbeNs", "k"))
            .expect("insert");
        let executor = Executor::new(&storage);
        for q in ["FROM NODE#abc", "FROM NODE#", "FROM NODE#1#2", "FROM a#b"] {
            let err = executor
                .execute_hybrid(q)
                .expect_err("non-numeric node ref must fail");
            assert!(
                matches!(err, crate::error::Error::Validation { .. }),
                "{q} → {err:?}"
            );
        }
    }

    /// Control FIND-524: `FROM NODE#<numérico>` sigue trayendo el nodo.
    #[test]
    fn from_node_numeric_id_still_fetches_the_node() {
        let storage = in_memory_engine();
        storage
            .insert(&memory_shaped_node(7002, "ProbeNs", "k"))
            .expect("insert");
        assert_eq!(select_ids(&storage, "FROM NODE#7002"), vec![7002]);
    }
}
