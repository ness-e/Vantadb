//! Unit tests for the storage engine, organized by source module.
//!
//! Split from the original 4076-line `tests.rs` into per-feature files.

use super::*; // StorageEngine, MemoryStats, EvictionReason, EvictionReport, constants, etc.
use crate::backend::BackendKind;
use crate::config::Config;
use crate::node::UnifiedNode;

// ─── Sub-modules (one per source module) ──────────────────────

mod batch_atomicity;
mod engine;
mod find222_prefetch_race;
mod find935_co_access;
mod find937_bitset_coverage;
mod incremental;
mod init;
mod maintenance;
mod ops;
mod scalar_index;
mod snapshot_quiesce;
mod stats;
mod types;

/// ADR-0057 W6: the activation of the at-rest encryption.
#[cfg(all(feature = "encryption", any(feature = "fjall", feature = "rocksdb")))]
mod encryption;

/// FIND-632 / ADR-0001: shared filesystem snapshot + Fjall open-metadata
/// allowlist used by every `read_only` file-mutation test.
#[cfg(any(feature = "fjall", all(feature = "encryption", feature = "rocksdb")))]
mod read_only_files;

/// FIND-632 / ADR-0001: the logical `read_only` barrier of the Fjall backend.
#[cfg(feature = "fjall")]
mod read_only;

// ─── Shared helpers used by all sub-modules ───────────────────

pub(super) fn in_memory_engine() -> StorageEngine {
    let config = Config {
        backend_kind: BackendKind::InMemory,
        read_only: false,
        ..Config::default()
    };
    StorageEngine::open_with_config(":memory:", Some(config))
        .expect("Failed to open in-memory engine")
}

pub(super) fn in_memory_read_only() -> StorageEngine {
    let config = Config {
        backend_kind: BackendKind::InMemory,
        read_only: true,
        ..Config::default()
    };
    StorageEngine::open_with_config(":memory:", Some(config))
        .expect("Failed to open read-only in-memory engine")
}

/// In-memory engine pre-wired with all four LSM tiers (L0..L3).
///
/// The plain `in_memory_engine()` helper creates a single L0 segment, which is
/// enough for most tests but not for tier promotion (L1/L2/L3 targets). This
/// mirrors the persistent layout produced by `SegmentRegistry::open_or_create`.
pub(super) fn in_memory_tiered_engine() -> StorageEngine {
    let mut engine = in_memory_engine();
    for _ in 1..4 {
        let vs = crate::storage::vfile::File::create_in_memory(64 * MIB);
        engine
            .persistence
            .vector_store
            .push(parking_lot::RwLock::new(vs));
    }
    engine
}

pub(super) fn sample_node(id: u128) -> UnifiedNode {
    let mut node = UnifiedNode::new(id);
    node.vector = crate::node::VectorRepresentations::Full(vec![0.1, 0.2, 0.3]);
    node
}

// ─── Frente 4-A: Coordinators & Crash Recovery Tests ───────────

#[test]
fn test_storage_engine_coordinators_facade() {
    let engine = in_memory_engine();

    // 1. IndexCoordinator
    let index_coord = engine.index_coordinator();
    assert_eq!(index_coord.node_count(), 0);
    assert!(!index_coord.contains_node(100));

    // 2. VectorStoreService
    let vss = engine.vector_store_service();
    assert!(vss.segment_count() >= 1);
    let sample = sample_node(100);
    let (local_off, packed) = vss.write_node_l0(&sample).expect("write node l0");
    assert_eq!(local_off, 64);
    assert_eq!(crate::lsm::unpack_offset(packed), (0, 64));

    // Tombstone toggle via VectorStoreService
    assert!(vss
        .set_tombstone_at_packed_offset(packed, true)
        .expect("tombstone"));
    assert!(vss
        .set_tombstone_at_packed_offset(packed, false)
        .expect("untombstone"));
    assert!(vss.flush_all_segments().is_ok());

    // 3. WalCoordinator
    let wal_coord = engine.wal_coordinator();
    // InMemory engine has no WAL enabled
    assert!(!wal_coord.is_enabled());
    assert_eq!(wal_coord.total_records_written(), 0);
    assert!(wal_coord.append(&crate::wal::WalRecord::Begin(1)).is_ok());

    // Checkpoint helpers via WalCoordinator
    assert!(wal_coord
        .record_checkpoint_seq(&*engine.backend, 10)
        .is_ok());
    let seq = wal_coord
        .read_checkpoint_seq(&*engine.backend)
        .expect("read seq");
    assert_eq!(seq, 10);
    assert!(wal_coord.reset_checkpoint_seq(&*engine.backend).is_ok());
    let reset_seq = wal_coord
        .read_checkpoint_seq(&*engine.backend)
        .expect("read reset");
    assert_eq!(reset_seq, 0);

    // Index coordinator batch drain
    index_coord.push_pending_op(PendingHnswOp {
        id: 100,
        bitset: sample.bitset.clone(),
        vector: sample.vector.clone(),
        storage_offset: packed,
        is_delete: false,
    });
    let _guard = engine.acquire_insert_lock("test_drain").expect("lock");
    assert!(index_coord.drain_batch_locked().expect("drain"));
    drop(_guard);
    assert_eq!(index_coord.node_count(), 1);
    assert!(index_coord.contains_node(100));
}

#[cfg(any(feature = "fjall", feature = "rocksdb"))]
#[test]
fn test_txn_crash_physical_undo_pass_on_recovery() {
    use crate::backend::BackendPartition;
    use crate::storage::ops::NodeMetadata;
    use crate::wal::WalRecord;

    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().to_str().unwrap();

    let existing_id = 42u128;
    let dirty_id = 99u128;
    let tid = 777u64;

    {
        let engine = StorageEngine::open(path).expect("open disk engine");
        // Step 0: Insert an existing node and flush so it is committed and durable
        engine
            .insert(&sample_node(existing_id))
            .expect("insert existing");
        engine.flush().expect("flush existing");

        // Simulate crash after Step 5 (mutations written to KV + vstore) but before Step 6 (no Commit)
        // WAL has [Begin(tid), Insert(dirty_node), Delete { id: existing_id }, Prepare]
        let dirty_node = sample_node(dirty_id);
        let wal = engine
            .persistence
            .wal
            .as_ref()
            .expect("disk engine has WAL");
        wal.append(&WalRecord::Begin(tid)).expect("append begin");
        wal.append(&WalRecord::Insert(dirty_node.clone()))
            .expect("append insert");
        wal.append(&WalRecord::Delete { id: existing_id })
            .expect("append delete");
        wal.append(&WalRecord::Prepare {
            txn_id: tid,
            op_count: 2,
        })
        .expect("append prepare");
        wal.flush_all().expect("flush WAL shards");

        // Mutate KV and stores as step 5 would have done before crash:
        // 1. Write dirty_node to KV with created_by_txn = tid
        let dirty_key = dirty_id.to_le_bytes();
        let dirty_meta = NodeMetadata {
            relational: dirty_node.relational.clone(),
            edges: dirty_node.edges.clone(),
            created_by_txn: tid,
            deleted_by_txn: None,
        };
        let dirty_bytes = postcard::to_allocvec(&dirty_meta).expect("serialize dirty meta");
        engine
            .backend
            .put(BackendPartition::Default, &dirty_key, &dirty_bytes)
            .expect("put dirty KV");

        // Write dirty_node to vstore and add to HNSW
        let (_local_off, packed) = engine
            .vector_store_service()
            .write_node_l0(&dirty_node)
            .expect("write dirty node vstore");
        engine
            .index_coordinator()
            .add_node(
                dirty_id,
                dirty_node.bitset.clone(),
                dirty_node.vector.clone(),
                packed,
            )
            .expect("add dirty node to hnsw");

        // 2. Existing node stamped with deleted_by_txn = Some(tid)
        let exist_key = existing_id.to_le_bytes();
        let mut exist_meta: NodeMetadata = postcard::from_bytes(
            &engine
                .backend
                .get(BackendPartition::Default, &exist_key)
                .expect("get exist")
                .expect("exist meta bytes"),
        )
        .expect("deserialize exist meta");
        exist_meta.deleted_by_txn = Some(tid);
        let exist_bytes = postcard::to_allocvec(&exist_meta).expect("serialize exist meta");
        engine
            .backend
            .put(BackendPartition::Default, &exist_key, &exist_bytes)
            .expect("stamp exist deleted");

        // Tombstone existing node in vstore and remove from HNSW
        if let Some(packed_exist) = engine.index_coordinator().storage_offset_of(existing_id) {
            let _ = engine
                .vector_store_service()
                .set_tombstone_at_packed_offset(packed_exist, true);
        }
        engine.index_coordinator().remove_node(existing_id);

        // Flush backend KV to disk to simulate dirty state survived in KV
        engine.backend.flush().expect("flush backend");

        // Drop engine without Commit record: crash occurs here
    }

    // Reopen engine: init.rs recover_state executes the Physical Crash Recovery Undo Pass
    let engine = StorageEngine::open(path).expect("reopen disk engine");

    // Verification 1: dirty_node must be physically purged from KV
    let dirty_key = dirty_id.to_le_bytes();
    assert!(
        engine
            .backend
            .get(BackendPartition::Default, &dirty_key)
            .expect("get dirty")
            .is_none(),
        "dirty_node must be physically removed from KV backend"
    );

    // Verification 2: dirty_node must not be in HNSW
    assert!(
        !engine.index_coordinator().contains_node(dirty_id),
        "dirty_node must not be present in HNSW"
    );
    assert!(
        engine.get(dirty_id).expect("get dirty").is_none(),
        "get(dirty_id) must return None"
    );

    // Verification 3: existing_id was restored in KV with deleted_by_txn == None
    let exist_key = existing_id.to_le_bytes();
    let restored_bytes = engine
        .backend
        .get(BackendPartition::Default, &exist_key)
        .expect("get exist")
        .expect("existing node must exist in KV");
    let restored_meta: NodeMetadata =
        postcard::from_bytes(&restored_bytes).expect("deserialize restored meta");
    assert_eq!(
        restored_meta.deleted_by_txn, None,
        "existing_id must have deleted_by_txn == None after undo pass"
    );

    // Verification 4: existing_id must be readable
    let existing_node = engine.get(existing_id).expect("get existing");
    assert!(
        existing_node.is_some(),
        "existing_id must be fully readable and restored"
    );
}

// ─── CRASH-01: Replay exhaustivo de segmentos WAL rotados ─────

#[cfg(any(feature = "fjall", feature = "rocksdb"))]
#[test]
fn test_crash_01_rotated_wal_segments_replay_on_recovery() {
    // 1. Caso multi-shard (wal_shards = 2)
    {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().to_str().unwrap();

        let cfg = Config {
            wal_shards: 2,
            ..Config::default()
        };

        {
            let engine =
                StorageEngine::open_with_config(path, Some(cfg.clone())).expect("open engine");
            let wal = engine.persistence.wal.as_ref().expect("has wal");

            // Segmento 1: nodos 1..=20
            for id in 1..=20 {
                engine.insert(&sample_node(id)).expect("insert seg1");
            }
            wal.force_rotate_to_archive().expect("rotate seg1");

            // Segmento 2: nodos 21..=40
            for id in 21..=40 {
                engine.insert(&sample_node(id)).expect("insert seg2");
            }
            wal.force_rotate_to_archive().expect("rotate seg2");

            // Segmento activo: nodos 41..=60
            for id in 41..=60 {
                engine.insert(&sample_node(id)).expect("insert active seg");
            }
            wal.flush_all().expect("flush WAL");

            // Crash simulado: drop sin engine.flush() (checkpoint_seq permanece en 0)
        }

        // Reabrir engine: recover_state debe procesar todos los segmentos rotados + el activo
        let engine =
            StorageEngine::open_with_config(path, Some(cfg)).expect("reopen engine after crash");
        for id in 1..=60 {
            assert!(
                engine.get(id).expect("get node").is_some(),
                "Node {id} must be recovered from rotated or active WAL segments"
            );
        }
    }

    // 2. Caso single-shard (wal_shards = 1)
    {
        let dir = tempfile::tempdir().expect("tempdir single shard");
        let path = dir.path().to_str().unwrap();

        let cfg = Config {
            wal_shards: 1,
            ..Config::default()
        };

        {
            let engine = StorageEngine::open_with_config(path, Some(cfg.clone()))
                .expect("open single shard engine");
            let wal = engine.persistence.wal.as_ref().expect("has wal");

            // Segmento 1: nodos 1..=15
            for id in 1..=15 {
                engine.insert(&sample_node(id)).expect("insert seg1");
            }
            wal.force_rotate_to_archive().expect("rotate seg1");

            // Segmento 2: nodos 16..=30
            for id in 16..=30 {
                engine.insert(&sample_node(id)).expect("insert seg2");
            }
            wal.force_rotate_to_archive().expect("rotate seg2");

            // Segmento activo: nodos 31..=45
            for id in 31..=45 {
                engine.insert(&sample_node(id)).expect("insert active seg");
            }
            wal.flush_all().expect("flush WAL");
        }

        let engine =
            StorageEngine::open_with_config(path, Some(cfg)).expect("reopen single shard engine");
        for id in 1..=45 {
            assert!(
                engine.get(id).expect("get node").is_some(),
                "Node {id} must be recovered in single-shard WAL recovery"
            );
        }
    }
}

// ─── FIND-221: Atomicidad All-or-Nothing en batch_insert ──────

#[test]
fn test_find_221_batch_insert_all_or_nothing_atomicity() {
    let engine = in_memory_engine();

    // Crear 1,050 nodos válidos con vectores de 64 dimensiones
    let mut nodes: Vec<UnifiedNode> = (1..=1050)
        .map(|id| {
            let mut n = UnifiedNode::new(id);
            n.vector = crate::node::VectorRepresentations::Full(vec![0.1f32; 64]);
            n
        })
        .collect();

    // Caso A: Registro #1,020 (índice 1019) tiene clave relacional inválida (vacía "")
    nodes[1019].relational.insert(
        String::new(),
        crate::node::FieldValue::String("invalid".into()),
    );

    let res = engine.batch_insert(&nodes);
    assert!(
        res.is_err(),
        "batch_insert must fail when node #1,020 has empty relational key"
    );

    // Verificar que 0 registros quedaron escritos en el motor (ni HNSW ni KV backend)
    assert!(
        engine.get(1).expect("get 1").is_none(),
        "Node 1 must NOT be written"
    );
    assert!(
        engine.get(500).expect("get 500").is_none(),
        "Node 500 must NOT be written"
    );
    assert!(
        engine.get(1000).expect("get 1000").is_none(),
        "Node 1000 must NOT be written"
    );
    assert_eq!(
        engine.index_coordinator().node_count(),
        0,
        "Index must have 0 nodes"
    );
    assert!(engine
        .backend
        .get(BackendPartition::Default, &1u128.to_le_bytes())
        .expect("kv 1")
        .is_none());
    assert!(engine
        .backend
        .get(BackendPartition::Default, &1000u128.to_le_bytes())
        .expect("kv 1000")
        .is_none());
    nodes[1019].relational.clear();

    // Caso B: Registro #1,020 tiene dimensión vectorial inconsistente (128 en vez de 64)
    nodes[1019].vector = crate::node::VectorRepresentations::Full(vec![0.1f32; 128]);

    let res_dim = engine.batch_insert(&nodes);
    assert!(
        res_dim.is_err(),
        "batch_insert must fail with dimension mismatch for node #1,020"
    );

    // Verificar nuevamente que 0 registros quedaron escritos
    assert!(
        engine.get(1).expect("get 1").is_none(),
        "Node 1 must NOT be written after dim mismatch"
    );
    assert!(
        engine.get(1000).expect("get 1000").is_none(),
        "Node 1000 must NOT be written after dim mismatch"
    );
    assert_eq!(
        engine.index_coordinator().node_count(),
        0,
        "Index must still have 0 nodes"
    );

    // Caso C: Registro #1,020 tiene valor float no finito (NaN)
    nodes[1019].vector = crate::node::VectorRepresentations::Full(vec![f32::NAN; 64]);

    let res_nan = engine.batch_insert(&nodes);
    assert!(
        res_nan.is_err(),
        "batch_insert must fail with NaN in vector for node #1,020"
    );
    assert_eq!(
        engine.index_coordinator().node_count(),
        0,
        "Index must remain at 0 nodes"
    );

    // Caso D: Batch con clave relacional vacía en registro #1,020 falla atómicamente
    nodes[1019].vector = crate::node::VectorRepresentations::Full(vec![0.1f32; 64]);
    nodes[1019]
        .relational
        .insert(String::new(), crate::node::FieldValue::String("val".into()));
    let res_empty_key = engine.batch_insert(&nodes);
    assert!(
        res_empty_key.is_err(),
        "batch_insert must fail with empty relational key"
    );
    assert_eq!(
        engine.index_coordinator().node_count(),
        0,
        "Index must remain at 0 nodes"
    );
    nodes[1019].relational.clear();

    // Caso E: Batch completamente válido de 1,050 nodos se inserta con éxito con InsertMode::Incremental
    let res_ok = engine.batch_insert_with_opts(
        &nodes,
        crate::storage::engine::BatchInsertOptions {
            insert_mode: crate::storage::engine::InsertMode::Incremental,
            ..Default::default()
        },
    );
    assert!(res_ok.is_ok(), "Fully valid batch must succeed");

    assert!(
        engine.get(1).expect("get 1").is_some(),
        "Node 1 must be present"
    );
    assert!(
        engine.get(500).expect("get 500").is_some(),
        "Node 500 must be present"
    );
    assert!(
        engine.get(1020).expect("get 1020").is_some(),
        "Node 1020 must be present"
    );
    assert!(
        engine.get(1050).expect("get 1050").is_some(),
        "Node 1050 must be present"
    );
    assert_eq!(
        engine.index_coordinator().node_count(),
        1050,
        "All 1,050 nodes must be indexed"
    );
}
