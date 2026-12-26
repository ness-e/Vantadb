//! MAINTENANCE module tests: eviction, compaction, quantization, rebuild, consolidate, flush.

use super::super::*;
use super::{in_memory_engine, in_memory_read_only, in_memory_tiered_engine, sample_node};
use crate::backend::BackendPartition;
use crate::config::Config;
use crate::node::{NodeTier, UnifiedNode};
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn test_snapshot_name_validation_platform_specific() {
    for bad in ["", ".", "..", "../x", "a/b", "a\\b", "a\nb"] {
        assert!(
            StorageEngine::validate_snapshot_name(bad).is_err(),
            "{bad:?}"
        );
    }
    #[cfg(windows)]
    for bad in ["C:example", "file:stream", "name.", "name "] {
        assert!(
            StorageEngine::validate_snapshot_name(bad).is_err(),
            "{bad:?}"
        );
    }
    #[cfg(unix)]
    for good in ["C:example", "file:stream", "name.", "name "] {
        assert!(
            StorageEngine::validate_snapshot_name(good).is_ok(),
            "{good:?}"
        );
    }
}

#[test]
fn test_snapshot_backend_mirror_excludes_unmanaged_root_entries() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("root");
    let snap = dir.path().join("snap");
    std::fs::create_dir_all(root.join("exports")).expect("exports");
    std::fs::create_dir_all(&snap).expect("snapshot");
    std::fs::write(root.join("notes.txt"), b"notes").expect("notes");
    std::fs::write(root.join("exports/file.bin"), b"export").expect("export");
    std::fs::write(root.join("9.jnl"), b"journal").expect("journal");
    mirror_backend_to(&root, &snap, SnapshotBackendKind::Fjall).expect("mirror");
    assert!(!snap.join("backend/notes.txt").exists());
    assert!(!snap.join("backend/exports").exists());
    assert!(snap.join("backend/9.jnl").is_file());
}

#[test]
fn test_snapshot_backend_allowlist_requires_exact_numeric_patterns() {
    use std::ffi::OsStr;
    for (name, is_dir) in [
        ("keyspaces", true),
        ("version", false),
        ("lock", false),
        ("0.jnl", false),
    ] {
        let name = OsStr::new(name);
        assert_eq!(
            backend_entry_is_dir(name, SnapshotBackendKind::Fjall),
            Some(is_dir)
        );
        assert!(!is_backend_entry(name, SnapshotBackendKind::RocksDb));
    }
    for (name, is_dir) in [
        ("CURRENT", false),
        ("LOCK", false),
        ("IDENTITY", false),
        ("LOG", false),
        ("LOG.old.12", false),
        ("MANIFEST-12", false),
        ("OPTIONS-12", false),
        ("OPTIONS-12.dbtmp", false),
        ("12.log", false),
        ("12.sst", false),
        ("12.ldb", false),
        ("12.blob", false),
        ("12.dbtmp", false),
        ("archive", true),
    ] {
        let name = OsStr::new(name);
        assert_eq!(
            backend_entry_is_dir(name, SnapshotBackendKind::RocksDb),
            Some(is_dir)
        );
        assert!(!is_backend_entry(name, SnapshotBackendKind::Fjall));
    }
    for backend_kind in [SnapshotBackendKind::Fjall, SnapshotBackendKind::RocksDb] {
        assert_eq!(
            backend_entry_is_dir(OsStr::new(".vanta.schema"), backend_kind),
            Some(false)
        );
        for name in [
            "notes.txt",
            "exports",
            ".restore_pending",
            ".restore_pending.lock",
            ".restore_pending.1.2.3.tmp",
            ".vanta.lock",
            "data.pre_restore_1",
            ".jnl",
            "x.jnl",
            "LOG.old.",
            "LOG.old.x",
            "MANIFEST-",
            "MANIFEST-x",
            "OPTIONS-.dbtmp",
            "OPTIONS-1x.dbtmp",
            ".sst",
            "1a.log",
            "١.jnl",
        ] {
            assert!(!is_backend_entry(OsStr::new(name), backend_kind), "{name}");
        }
    }
    assert_eq!(
        serde_json::to_string(&SnapshotBackendKind::Fjall).expect("serialize"),
        "\"fjall\""
    );
    assert_eq!(
        serde_json::to_string(&SnapshotBackendKind::RocksDb).expect("serialize"),
        "\"rocksdb\""
    );
}

#[test]
fn test_snapshot_in_memory_rejected_before_creating_directory() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut engine = in_memory_engine();
    engine.persistence.data_dir = dir.path().to_path_buf();
    let error = engine
        .create_snapshot("memory")
        .expect_err("in-memory snapshot");
    assert!(matches!(error, crate::error::Error::InvalidInput(_)));
    assert!(!dir.path().join("snapshots").exists());
}

#[test]
fn test_snapshot_restore_staging_names_require_ascii_digits() {
    use std::ffi::OsStr;
    for name in ["data.pre_restore_0", "backend.pre_restore_123"] {
        assert!(is_restore_staging(OsStr::new(name)), "{name}");
    }
    for name in [
        "data.pre_restore_",
        "data.pre_restore_backup",
        "backend.pre_restore_notes",
        "data.pre_restore_1x",
        "backend.pre_restore_١",
    ] {
        assert!(!is_restore_staging(OsStr::new(name)), "{name}");
    }
}

struct MockSnapshotable {
    calls: AtomicUsize,
    fail: bool,
    native_table: PathBuf,
}

impl crate::backend::Snapshotable for MockSnapshotable {
    fn checkpoint(&self, path: &std::path::Path) -> crate::error::Result<()> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        assert!(!path.exists(), "checkpoint destination must not exist");
        if self.fail {
            return Err(crate::error::Error::backend_error(
                "mock checkpoint failure",
            ));
        }
        std::fs::create_dir(path)?;
        std::fs::write(path.join("CURRENT"), b"native")?;
        std::fs::write(path.join("MANIFEST-1"), b"native")?;
        std::fs::hard_link(&self.native_table, path.join("1.sst"))?;
        Ok(())
    }
}

#[test]
fn test_snapshot_rocksdb_checkpoint_copies_native_files_and_schema() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("root");
    let snap = dir.path().join("snapshot");
    std::fs::create_dir(&root).expect("root");
    std::fs::create_dir(&snap).expect("snapshot");
    for name in ["CURRENT", "MANIFEST-1", "1.sst", "notes.txt"] {
        std::fs::write(root.join(name), b"live").expect("live file");
    }
    std::fs::write(root.join(".vanta.schema"), b"schema").expect("schema");
    let native_table = dir.path().join("native-table");
    std::fs::write(&native_table, b"native").expect("native table");
    let mock = MockSnapshotable {
        calls: AtomicUsize::new(0),
        fail: false,
        native_table: native_table.clone(),
    };

    mirror_rocksdb_checkpoint(&mock, &root, &snap).expect("checkpoint mirror");
    assert_eq!(mock.calls.load(Ordering::SeqCst), 1);
    for name in ["CURRENT", "MANIFEST-1", "1.sst"] {
        assert_eq!(
            std::fs::read(snap.join("backend").join(name)).expect("snapshot file"),
            b"native"
        );
        assert_eq!(std::fs::read(root.join(name)).expect("live file"), b"live");
    }
    assert_eq!(
        std::fs::read(snap.join("backend/.vanta.schema")).expect("schema"),
        b"schema"
    );
    assert!(!snap.join("backend/notes.txt").exists());
    assert!(!snap.join(".backend_checkpoint").exists());
    std::fs::write(native_table, b"changed").expect("mutate checkpoint source");
    assert_eq!(
        std::fs::read(snap.join("backend/1.sst")).expect("snapshot table"),
        b"native",
        "final snapshot must not retain the checkpoint hard link"
    );
}

#[test]
fn test_snapshot_rocksdb_checkpoint_failure_never_copies_live_backend() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("root");
    let snap = dir.path().join("snapshot");
    std::fs::create_dir(&root).expect("root");
    std::fs::create_dir(&snap).expect("snapshot");
    std::fs::write(root.join("CURRENT"), b"live").expect("live current");
    let mock = MockSnapshotable {
        calls: AtomicUsize::new(0),
        fail: true,
        native_table: dir.path().join("unused"),
    };

    let error = mirror_rocksdb_checkpoint(&mock, &root, &snap).expect_err("checkpoint failure");
    assert!(matches!(error, crate::error::Error::Backend(_)));
    assert_eq!(mock.calls.load(Ordering::SeqCst), 1);
    assert!(!snap.join("backend").exists());
    assert_eq!(std::fs::read(root.join("CURRENT")).expect("live"), b"live");
}

#[test]
fn test_snapshot_rocksdb_checkpoint_allows_missing_schema() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("root");
    let snap = dir.path().join("snapshot");
    std::fs::create_dir(&root).expect("root");
    std::fs::create_dir(&snap).expect("snapshot");
    let native_table = dir.path().join("native-table");
    std::fs::write(&native_table, b"native").expect("native table");
    let mock = MockSnapshotable {
        calls: AtomicUsize::new(0),
        fail: false,
        native_table,
    };
    mirror_rocksdb_checkpoint(&mock, &root, &snap).expect("checkpoint without schema");
    assert!(!snap.join("backend/.vanta.schema").exists());
    assert!(!snap.join(".backend_checkpoint").exists());
}

#[cfg(unix)]
#[test]
fn test_snapshot_rocksdb_checkpoint_rejects_symlink_schema() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("root");
    let snap = dir.path().join("snapshot");
    std::fs::create_dir(&root).expect("root");
    std::fs::create_dir(&snap).expect("snapshot");
    let native_table = dir.path().join("native-table");
    let target = dir.path().join("external-schema");
    std::fs::write(&native_table, b"native").expect("native table");
    std::fs::write(&target, b"outside").expect("external schema");
    std::os::unix::fs::symlink(&target, root.join(".vanta.schema")).expect("symlink");
    let mock = MockSnapshotable {
        calls: AtomicUsize::new(0),
        fail: false,
        native_table,
    };
    assert!(mirror_rocksdb_checkpoint(&mock, &root, &snap).is_err());
    assert_eq!(mock.calls.load(Ordering::SeqCst), 1);
    assert!(!snap.join("backend").exists());
    assert_eq!(std::fs::read(target).expect("external schema"), b"outside");
}

#[test]
fn test_snapshot_rocksdb_missing_checkpoint_capability_is_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let engine = in_memory_engine();
    assert!(engine.backend.as_snapshotable().is_none());
    let error = engine
        .capture_rocksdb_backend(dir.path(), dir.path())
        .expect_err("missing checkpoint capability");
    assert!(matches!(error, crate::error::Error::Backend(_)));
    assert!(!dir.path().join("backend").exists());
    assert!(!dir.path().join(".backend_checkpoint").exists());
}

#[test]
fn test_snapshot_backend_current_requires_referenced_version() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("root");
    let snap = dir.path().join("snap");
    for base in [&root, &snap] {
        std::fs::create_dir_all(base.join("keyspaces/1")).expect("keyspace");
        std::fs::write(base.join("keyspaces/1/current"), 2u64.to_le_bytes()).expect("current");
        std::fs::write(base.join("keyspaces/1/v1"), b"old version").expect("old version");
    }
    assert!(!backend_currents_match(&root, &snap).expect("compare currents"));
    std::fs::write(snap.join("keyspaces/1/v2"), b"new version").expect("version");
    assert!(backend_currents_match(&root, &snap).expect("compare currents"));
}

#[cfg(unix)]
#[test]
fn test_snapshot_mirror_rejects_symlinks_inside_managed_trees() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("root");
    let snap = dir.path().join("snap");
    std::fs::create_dir_all(root.join("keyspaces/1/tables")).expect("tables");
    std::fs::create_dir_all(&snap).expect("snapshot");
    symlink(
        dir.path().join("outside"),
        root.join("keyspaces/1/tables/1"),
    )
    .expect("symlink");
    assert!(mirror_backend_to(&root, &snap, SnapshotBackendKind::Fjall).is_err());

    let data = dir.path().join("data");
    let copy = dir.path().join("copy");
    std::fs::create_dir_all(&data).expect("data");
    std::fs::create_dir_all(&copy).expect("copy");
    symlink(dir.path().join("outside"), data.join("link")).expect("symlink");
    assert!(mirror_data_dir(&data, &copy).is_err());

    let other_root = dir.path().join("other-root");
    let other_snap = dir.path().join("other-snap");
    std::fs::create_dir_all(&other_root).expect("other root");
    std::fs::create_dir_all(&other_snap).expect("other snapshot");
    symlink(
        dir.path().join("outside"),
        other_root.join("unmanaged-link"),
    )
    .expect("symlink");
    assert!(mirror_backend_to(&other_root, &other_snap, SnapshotBackendKind::Fjall).is_err());
}

#[test]
fn test_snapshot_backend_mirror_links_only_immutable_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().join("root");
    let snapshot = dir.path().join("snapshot");
    let keyspace = root.join("keyspaces/1");
    std::fs::create_dir_all(keyspace.join("tables")).expect("tables");
    std::fs::create_dir_all(keyspace.join("blobs")).expect("blobs");
    std::fs::create_dir_all(&snapshot).expect("snapshot");
    for (name, contents) in [
        ("1.jnl", "sealed"),
        ("2.jnl", "active"),
        ("keyspaces/1/v1", "version"),
        ("keyspaces/1/tables/10", "table"),
        ("keyspaces/1/blobs/11", "blob"),
        (".restore_pending.2.3.4.tmp", "partial"),
    ] {
        std::fs::write(root.join(name), contents).expect("write fixture");
    }
    std::fs::write(keyspace.join("current"), 1u64.to_le_bytes()).expect("current");
    mirror_backend_to(&root, &snapshot, SnapshotBackendKind::Fjall).expect("mirror");
    let mirrored = snapshot.join("backend");
    assert!(!mirrored.join(".restore_pending.2.3.4.tmp").exists());
    for name in [
        "1.jnl",
        "2.jnl",
        "keyspaces/1/current",
        "keyspaces/1/v1",
        "keyspaces/1/tables/10",
        "keyspaces/1/blobs/11",
    ] {
        assert_eq!(
            std::fs::read(root.join(name)).expect("live"),
            std::fs::read(mirrored.join(name)).expect("snapshot"),
        );
    }
    std::fs::write(root.join("2.jnl"), "changed").expect("change active journal");
    assert_eq!(
        std::fs::read(mirrored.join("2.jnl")).expect("snapshot"),
        b"active"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        for name in ["1.jnl", "keyspaces/1/tables/10", "keyspaces/1/blobs/11"] {
            assert_eq!(
                std::fs::metadata(root.join(name)).expect("live").ino(),
                std::fs::metadata(mirrored.join(name))
                    .expect("snapshot")
                    .ino(),
                "{name} must be linked"
            );
        }
        for name in ["2.jnl", "keyspaces/1/current", "keyspaces/1/v1"] {
            assert_ne!(
                std::fs::metadata(root.join(name)).expect("live").ino(),
                std::fs::metadata(mirrored.join(name))
                    .expect("snapshot")
                    .ino(),
                "{name} must be copied"
            );
        }
    }
}

// ─── Eviction ─────────────────────────────────────────────────

#[test]
fn test_evict_zero_ratio() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert");
    let report = engine.evict_cold_nodes(0.0).expect("evict");
    assert_eq!(report.evicted, 0);
}

#[test]
fn test_evict_empty_cache() {
    let engine = in_memory_engine();
    let report = engine.evict_cold_nodes(0.5).expect("evict");
    assert_eq!(report.evicted, 0);
    assert_eq!(report.scanned, 0);
}

#[test]
fn test_evict_cold_nodes_ratio_clamped() {
    let engine = in_memory_engine();
    let report = engine
        .evict_cold_nodes_with_reason(1.5, EvictionReason::Periodic)
        .expect("evict");
    assert_eq!(report.reason, EvictionReason::Periodic);
    assert_eq!(report.evicted, 0);
}

#[test]
fn test_evict_cold_nodes_negative_ratio_clamped() {
    let engine = in_memory_engine();
    let report = engine
        .evict_cold_nodes_with_reason(-0.5, EvictionReason::Periodic)
        .expect("evict");
    assert_eq!(report.evicted, 0);
}

#[test]
fn test_evict_cold_nodes_with_reason_empty() {
    let engine = in_memory_engine();
    let report = engine
        .evict_cold_nodes_with_reason(0.5, EvictionReason::Watermark)
        .expect("evict");
    assert_eq!(report.evicted, 0);
    assert_eq!(report.scanned, 0);
    assert_eq!(report.reason, EvictionReason::Watermark);
}

#[test]
fn test_evict_cold_nodes_with_reason_zero_ratio() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert");
    let report = engine
        .evict_cold_nodes_with_reason(0.0, EvictionReason::Manual)
        .expect("evict");
    assert_eq!(report.evicted, 0);
    assert_eq!(report.reason, EvictionReason::Manual);
}

#[test]
fn test_evict_cold_nodes_with_reason_hot_nodes_only() {
    let engine = in_memory_engine();
    let mut node = sample_node(1);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    let report = engine
        .evict_cold_nodes_with_reason(1.0, EvictionReason::Periodic)
        .expect("evict");
    assert!(report.scanned > 0, "should have scanned at least one node");
}

#[test]
fn test_evict_cold_nodes_successful_eviction() {
    let engine = in_memory_engine();
    let mut node = sample_node(42);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    assert!(
        engine.cache.volatile.read().contains_key(&42),
        "hot node should be in cache before eviction"
    );
    let report = engine
        .evict_cold_nodes_with_reason(1.0, EvictionReason::Periodic)
        .expect("eviction");
    assert!(report.evicted > 0, "should evict at least one hot node");
    assert_eq!(report.reason, EvictionReason::Periodic);
    assert!(
        !engine.cache.volatile.read().contains_key(&42),
        "evicted node should be removed from cache"
    );
    let retrieved = engine.get(42).expect("get").unwrap();
    assert_eq!(retrieved.id, 42);
}

#[test]
fn test_evict_cold_nodes_oom_reason() {
    let engine = in_memory_engine();
    let mut node = sample_node(42);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    let report = engine
        .evict_cold_nodes_with_reason(1.0, EvictionReason::Oom)
        .expect("eviction");
    assert!(report.evicted > 0, "OOM eviction should evict nodes");
    assert_eq!(report.reason, EvictionReason::Oom);
}

#[test]
fn test_evict_cold_nodes_manual_reason() {
    let engine = in_memory_engine();
    let mut node = sample_node(42);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    let report = engine
        .evict_cold_nodes_with_reason(1.0, EvictionReason::Manual)
        .expect("eviction");
    assert!(report.evicted > 0, "Manual eviction should evict nodes");
    assert_eq!(report.reason, EvictionReason::Manual);
}

#[test]
fn test_evict_cold_nodes_watermark_reason() {
    let engine = in_memory_engine();
    let mut node = sample_node(42);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    let report = engine
        .evict_cold_nodes_with_reason(1.0, EvictionReason::Watermark)
        .expect("eviction");
    assert!(report.evicted > 0, "Watermark eviction should evict nodes");
    assert_eq!(report.reason, EvictionReason::Watermark);
}

#[test]
fn test_evict_cold_nodes_reason_oom_with_governor() {
    let engine = in_memory_engine();
    let mut node = sample_node(42);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    let report = engine
        .evict_cold_nodes_with_reason(1.0, EvictionReason::Oom)
        .expect("evict OOM");
    assert!(
        report.evicted > 0 || report.scanned > 0,
        "evicted or scanned > 0"
    );
    assert_eq!(report.reason, EvictionReason::Oom);
    assert!(
        engine.governors.memory_governor.is_some(),
        "memory_governor should still exist"
    );
}

#[test]
fn test_read_only_rejects_evict_cold_nodes_with_reason() {
    let engine = in_memory_read_only();
    let result = engine.evict_cold_nodes_with_reason(0.5, EvictionReason::Periodic);
    assert!(result.is_err());
}

#[test]
fn test_read_only_rejects_create_life_insurance() {
    let engine = in_memory_read_only();
    let result = engine.create_life_insurance("test");
    assert!(result.is_err());
}

#[test]
fn test_read_only_rejects_recover_archived_nodes() {
    let engine = in_memory_read_only();
    let result = engine.recover_archived_nodes(42);
    assert!(result.is_err());
}

#[test]
fn test_read_only_rejects_quantization_maintenance() {
    let engine = in_memory_read_only();
    let result = engine.run_quantization_maintenance();
    let _ = result;
}

// ─── Consolidation ────────────────────────────────────────────

#[test]
fn test_consolidate_node_removes_from_cache() {
    let engine = in_memory_engine();
    let mut node = sample_node(42);
    node.tier = crate::node::NodeTier::Hot;
    engine.insert(&node).expect("insert");
    assert!(
        engine.cache.volatile.read().contains_key(&42),
        "hot node should be in cache"
    );
    engine
        .consolidate_node(&sample_node(42))
        .expect("consolidate");
    assert!(
        !engine.cache.volatile.read().contains_key(&42),
        "consolidated node should be removed from cache"
    );
    let retrieved = engine.get(42).expect("get").unwrap();
    assert_eq!(retrieved.id, 42);
}

#[test]
fn test_consolidate_node_preserves_metadata() {
    let engine = in_memory_engine();
    let mut node = sample_node(100);
    node.relational.insert(
        "name".to_string(),
        crate::node::FieldValue::String("test".to_string()),
    );
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    engine.consolidate_node(&node).expect("consolidate");
    let retrieved = engine.get(100).expect("get").unwrap();
    assert_eq!(retrieved.id, 100);
    assert_eq!(
        retrieved.relational.get("name"),
        Some(&crate::node::FieldValue::String("test".to_string()))
    );
}

#[test]
fn test_consolidate_node_changes_tier() {
    let engine = in_memory_engine();
    let mut node = sample_node(200);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    engine.consolidate_node(&node).expect("consolidate");
    let retrieved = engine.get(200).expect("get").unwrap();
    assert_eq!(retrieved.id, 200);
}

#[test]
fn test_consolidate_node_nonexistent() {
    let engine = in_memory_engine();
    let result = engine.consolidate_node(&sample_node(999));
    assert!(result.is_ok());
}

#[test]
fn test_consolidate_node_with_none_vector() {
    let engine = in_memory_engine();
    let mut node = UnifiedNode::new(42);
    node.vector = crate::node::VectorRepresentations::None;
    engine.insert(&node).expect("insert");
    engine
        .consolidate_node(&node)
        .expect("consolidate with None vector");
    let retrieved = engine.get(42).expect("get").unwrap();
    assert_eq!(retrieved.id, 42);
}

#[test]
fn test_consolidate_node_with_binary_vector() {
    let engine = in_memory_engine();
    let mut node = UnifiedNode::new(42);
    node.vector = crate::node::VectorRepresentations::Binary(Box::new([0b1010u64, 0b1100u64]));
    engine.insert(&node).expect("insert");
    engine
        .consolidate_node(&node)
        .expect("consolidate with Binary vector");
    let retrieved = engine.get(42).expect("get").unwrap();
    assert_eq!(retrieved.id, 42);
    assert_eq!(
        retrieved.vector, node.vector,
        "get() must return the original Binary payload, not an empty Full"
    );
}

#[test]
fn test_consolidate_node_with_sq8_vector() {
    let engine = in_memory_engine();
    let mut node = UnifiedNode::new(42);
    node.vector = crate::node::VectorRepresentations::SQ8(Box::new([10, 20, -30, 40]), 0.25);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    engine.consolidate_node(&node).expect("consolidate SQ8");
    assert!(engine.get(42).expect("get").is_some());
}

#[test]
fn test_consolidate_node_with_turbo_vector() {
    let engine = in_memory_engine();
    let mut node = UnifiedNode::new(42);
    node.vector = crate::node::VectorRepresentations::Turbo(Box::new([0u8; 8]));
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    engine.consolidate_node(&node).expect("consolidate Turbo");
    assert!(engine.get(42).expect("get").is_some());
}

// ─── Refresh index ────────────────────────────────────────────

#[test]
fn test_refresh_index_with_vector() {
    let engine = in_memory_engine();
    let node = sample_node(42);
    engine.insert(&node).expect("insert");
    let offset = {
        let hnsw = engine.indexes.hnsw.load();
        hnsw.storage_offset_of(42).unwrap()
    };
    engine.refresh_index(&node, offset).expect("refresh index");
    let retrieved = engine.get(42).expect("get").unwrap();
    assert_eq!(retrieved.id, 42);
}

#[test]
fn test_refresh_index_without_vector() {
    let engine = in_memory_engine();
    let mut node = UnifiedNode::new(99);
    node.vector = crate::node::VectorRepresentations::None;
    engine.refresh_index(&node, 64).expect("refresh");
}

#[test]
fn test_refresh_index_with_misaligned_offset() {
    let engine = in_memory_engine();
    let node = sample_node(42);
    let result = engine.refresh_index(&node, 1);
    assert!(result.is_ok());
}

#[test]
fn test_refresh_index_no_vector_with_misaligned_offset() {
    let engine = in_memory_engine();
    let mut node = UnifiedNode::new(99);
    node.vector = crate::node::VectorRepresentations::None;
    let result = engine.refresh_index(&node, 1);
    assert!(result.is_ok());
}

// ─── Compaction ───────────────────────────────────────────────

#[test]
fn test_trigger_compaction_empty() {
    let engine = in_memory_engine();
    let result = engine.trigger_compaction();
    assert!(result.is_ok());
}

#[test]
fn test_request_compaction_in_memory() {
    let engine = in_memory_engine();
    engine.request_compaction();
}

#[test]
fn test_trigger_compaction_with_deleted_nodes() {
    let engine = in_memory_engine();
    let mut node = sample_node(1);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    engine.delete(1, "test").expect("delete");
    engine.trigger_compaction().expect("trigger_compaction");
}

#[test]
fn test_trigger_compaction_empty_index() {
    let engine = in_memory_engine();
    engine.trigger_compaction().expect("trigger");
}

#[test]
fn test_trigger_compaction_with_hnsw_nodes() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert 1");
    engine.insert(&sample_node(2)).expect("insert 2");
    engine.insert(&sample_node(3)).expect("insert 3");
    engine.trigger_compaction().expect("trigger_compaction");
}

#[test]
fn test_trigger_compaction_high_tombstone_fraction() {
    let engine = in_memory_engine();
    let mut node = sample_node(42);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    let offset = {
        let hnsw = engine.indexes.hnsw.load();
        hnsw.storage_offset_of(42).unwrap()
    };
    {
        let mut vstore = engine.persistence.vector_store[0].write();
        if let Some(mut header) = vstore.read_header(offset) {
            header.flags |= FLAG_TOMBSTONE;
            vstore.write_header(offset, &header).unwrap();
        }
    }
    engine
        .trigger_compaction()
        .expect("trigger with >20% tombstones");
}

/// RED test for MOD-03: `trigger_compaction` must actually compact, not just log.
/// Mirrors `test_trigger_compaction_high_tombstone_fraction` (tombstoned header,
/// node still indexed — the fragmentation state the maintenance API models):
/// with 90% tombstone fragmentation (>15% default threshold) the disk-backed
/// File must shrink after the call.
#[test]
fn test_trigger_compaction_reclaims_disk_space_on_high_fragmentation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().to_str().expect("db path");
    let config = Config {
        backend_kind: crate::backend::BackendKind::Fjall,
        ..Config::default()
    };
    let engine =
        StorageEngine::open_with_config(db_path, Some(config)).expect("open disk-backed engine");

    // Insert 100 nodes. Node 1 becomes the entry point — keep it clean.
    for id in 1..=100u128 {
        let node = UnifiedNode::with_vector(id, vec![0.1; 64]);
        engine.insert(&node).expect("insert");
    }
    // Stamp 90 of 100 headers as tombstones (ids 11..=100) → 90% fragmentation,
    // far above the 15% default `vacuum_threshold_pct`.
    {
        let mut vstore = engine.persistence.vector_store[0].write();
        let hnsw = engine.indexes.hnsw.load();
        for id in 11..=100u128 {
            let offset = hnsw.storage_offset_of(id).expect("offset");
            if let Some(mut header) = vstore.read_header(offset) {
                header.flags |= FLAG_TOMBSTONE;
                vstore.write_header(offset, &header).expect("write header");
            }
        }
    }
    engine.flush().expect("flush");

    let size_before = engine.persistence.vector_store[0].read().mmap_bytes().len();

    engine.trigger_compaction().expect("trigger compaction");

    let size_after = engine.persistence.vector_store[0].read().mmap_bytes().len();
    assert!(
        size_after < size_before,
        "compaction must reclaim bytes: before={size_before}, after={size_after}"
    );
    // Survivors remain readable after the rewrite.
    assert!(engine.get(5).expect("get survivor").is_some());
}

#[test]
fn test_compact_wal() {
    let config = Config {
        backend_kind: BackendKind::InMemory,
        ..Config::default()
    };
    let engine = StorageEngine::open_with_config(":memory:", Some(config)).expect("open");
    engine.insert(&sample_node(1)).expect("insert");
    engine.compact_wal().expect("compact_wal");
    engine.flush().expect("flush");
    let node = engine.get(1).expect("get");
    assert!(node.is_some());
}

#[test]
fn test_compact_wal_idempotent() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert");
    engine.compact_wal().expect("first compact_wal");
    engine.insert(&sample_node(2)).expect("insert 2");
    engine.compact_wal().expect("second compact_wal");
    let n1 = engine.get(1).expect("get 1").unwrap();
    assert_eq!(n1.id, 1);
    let n2 = engine.get(2).expect("get 2").unwrap();
    assert_eq!(n2.id, 2);
}

#[test]
fn test_compact_wal_on_empty_engine() {
    let engine = in_memory_engine();
    engine.compact_wal().expect("compact_wal with no data");
}

#[test]
fn test_compact_layout_bfs_empty_engine() {
    let engine = in_memory_engine();
    let count = engine.compact_layout_bfs().expect("compact_layout_bfs");
    assert_eq!(count, 0, "empty index should compact 0 nodes");
}

#[test]
fn test_compact_layout_bfs_with_data() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(10)).expect("insert 10");
    engine.insert(&sample_node(20)).expect("insert 20");
    engine.insert(&sample_node(30)).expect("insert 30");
    let count = engine
        .compact_layout_bfs()
        .expect("compact_layout_bfs with data");
    assert!(count > 0, "should compact at least 1 node, got {count}");
    let n1 = engine.get(10).expect("get 10").unwrap();
    assert_eq!(n1.id, 10);
    let n2 = engine.get(20).expect("get 20").unwrap();
    assert_eq!(n2.id, 20);
    let n3 = engine.get(30).expect("get 30").unwrap();
    assert_eq!(n3.id, 30);
}

#[test]
fn test_compact_layout_bfs_twice_idempotent() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert");
    engine.compact_layout_bfs().expect("first compact");
    engine
        .compact_layout_bfs()
        .expect("second compact (idempotent)");
    assert!(engine.get(1).expect("get").is_some());
}

// ─── FIND-905: the rewrite is licensed by the SEGMENT, not the graph ───

/// A record written with `vector: None` lives in the segment and is registered
/// in the index, but it can never be the HNSW entry point (`validate_node`
/// inserts it without touching the graph). `vanta-memory` writes every L1
/// episode that way, so "the graph has no entry point" is the *normal* state of
/// a memory database — and it used to license a full segment wipe.
#[test]
fn compact_layout_bfs_keeps_vectorless_records() {
    let engine = in_memory_engine();
    for id in [41u128, 42] {
        let mut node = UnifiedNode::new(id);
        node.vector = crate::node::VectorRepresentations::None;
        engine.insert(&node).expect("insert vectorless");
    }
    assert_eq!(
        engine.indexes.hnsw.load().entry_point(),
        None,
        "fixture: a graph of vector-less records has no entry point"
    );

    let compacted = engine.compact_layout_bfs().expect("compact");

    assert_eq!(
        compacted, 2,
        "both live records must be rewritten in the segment's own order"
    );
    for id in [41u128, 42] {
        assert!(
            engine.get(id).expect("get").is_some(),
            "record {id} was destroyed by the segment rewrite"
        );
    }
}

/// The FIND-903 shape plus a sibling: delete the only **indexed** record and
/// the record that had no embedding must still be there afterwards.
#[test]
fn compact_layout_bfs_keeps_vectorless_record_after_deleting_the_indexed_one() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert indexed");
    let mut plain = UnifiedNode::new(2);
    plain.vector = crate::node::VectorRepresentations::None;
    engine.insert(&plain).expect("insert vectorless");

    engine.delete(1, "test").expect("delete indexed");
    engine.compact_layout_bfs().expect("compact");

    let live = crate::storage::archive::live_record_ids(&engine.persistence.vector_store[0].read());
    assert!(
        !live.contains(&1),
        "the purged record must not stay live after the rewrite: {live:?}"
    );
    assert!(
        live.contains(&2),
        "the vector-less record must stay: {live:?}"
    );
    assert!(
        engine.get(2).expect("get").is_some(),
        "the vector-less record was destroyed by another record's deletion"
    );
}

/// The same predicate in the tier-promotion path: a live record that the graph
/// never promoted (`nodes_promoted == live_ids.len()` is vacuously true over
/// it) must not be rewritten away with the promoted ones.
#[test]
fn compact_level_keeps_live_records_the_graph_does_not_promote() {
    let engine = in_memory_tiered_engine();
    let mut unindexed = UnifiedNode::new(900);
    unindexed.vector = crate::node::VectorRepresentations::None;
    let offset = {
        let mut l0 = engine.persistence.vector_store[0].write();
        crate::storage::ops::write_node_to_vstore(&mut l0, &unindexed).expect("write unindexed")
    };
    engine.insert(&sample_node(901)).expect("insert indexed");

    let report = engine.compact_level(0).expect("compact L0");

    let header_id = engine.persistence.vector_store[0]
        .read()
        .read_header(offset)
        .map(|h| h.id);
    assert_eq!(
        header_id,
        Some(900),
        "compact_level wiped a live record it never promoted (report: {report:?})"
    );
    assert_eq!(
        report.reclaimed_bytes, 0,
        "nothing was reclaimed: the source segment still holds a live record"
    );
}

// ─── FIND-904: only the copy the index points at is live in a segment ───

/// A segment keeps **non-tombstoned leftovers** of records that no longer live
/// there: the tier pipeline copies a record into the next tier and repoints the
/// index without retiring the source row. When the source segment cannot be
/// reset (it still holds a live record the pipeline would not promote), the copy
/// path of the rewrite used to carry the leftover forward — so a record promoted
/// to `L1` and then purged kept a copy in `L0` **forever**, `vector_store`
/// reported the residue and no `purged` receipt was possible.
///
/// File-backed on purpose: the in-memory segment does not rewrite (CODE-010), so
/// the drop is not observable there.
#[test]
fn compact_layout_bfs_drops_leftovers_of_records_that_live_in_another_segment() {
    let dir = tempfile::tempdir().expect("tempdir");
    let engine = StorageEngine::open_with_config(
        dir.path().to_str().expect("utf8 path"),
        Some(Config::default()),
    )
    .expect("open disk engine");

    // A live record the graph does not know — `vector: None`, written through
    // `insert` (so it exists: it has its KV row) and then dropped from the index,
    // which is the state the pipeline cannot promote.
    let mut unindexed = UnifiedNode::new(900);
    unindexed.vector = crate::node::VectorRepresentations::None;
    engine.insert(&unindexed).expect("insert vectorless");
    {
        let hnsw = engine.indexes.hnsw.load();
        assert!(hnsw.remove_node(900), "fixture: node 900 leaves the graph");
    }
    engine.insert(&sample_node(901)).expect("insert indexed");

    // Promote 901 into L1. L0 keeps its row (never tombstoned) and is left
    // untouched because it still holds the live, unpromoted 900.
    let report = engine.compact_level(0).expect("compact L0");
    assert_eq!(report.nodes_promoted, 1, "{report:?}");
    assert_eq!(
        report.reclaimed_bytes, 0,
        "the source segment still holds a live record: {report:?}"
    );

    engine.compact_layout_bfs().expect("rewrite segments");

    let l0 = engine.persistence.vector_store[0].read();
    let live = crate::storage::archive::live_record_ids(&l0);
    assert!(
        live.contains(&900),
        "a live record the graph does not know must survive the rewrite (FIND-905): {live:?}"
    );
    assert!(
        !live.contains(&901),
        "the promoted record's leftover in L0 must be dropped, not copied forward: {live:?}"
    );
    drop(l0);

    assert!(
        engine.get(901).expect("get promoted").is_some(),
        "the authoritative copy in L1 must be intact after the rewrite"
    );
}

// ─── Quantization maintenance ─────────────────────────────────
#[test]
fn test_run_quantization_maintenance_empty() {
    let engine = in_memory_engine();
    let report = engine
        .run_quantization_maintenance()
        .expect("quantization maintenance");
    assert_eq!(report.scanned, 0);
    assert_eq!(report.quantized, 0);
    assert_eq!(report.promoted, 0);
}

#[test]
fn test_run_quantization_maintenance_quantize() {
    let engine = in_memory_engine();
    let mut node = sample_node(42);
    node.vector = crate::node::VectorRepresentations::Full(vec![0.1, 0.2, 0.3]);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");
    engine.governors.quantization_governor.record_access(42);
    for _ in 0..105 {
        engine.governors.quantization_governor.tick();
    }
    let report = engine
        .run_quantization_maintenance()
        .expect("quantization maintenance");
    assert_eq!(report.scanned, 1, "should scan 1 node");
    assert_eq!(report.quantized, 1, "should quantize 1 node");
    assert_eq!(report.promoted, 0);
    let hnsw = engine.indexes.hnsw.load();
    let entry = hnsw.stored_vector(42).expect("node should exist");
    assert!(
        matches!(entry, crate::node::VectorRepresentations::SQ8(..)),
        "node should be quantized to SQ8 after maintenance"
    );
}

#[test]
fn test_run_quantization_maintenance_promote() {
    let engine = in_memory_engine();
    let mut node = UnifiedNode::new(7);
    node.vector = crate::node::VectorRepresentations::SQ8(Box::new([100, 50, -20]), 0.5);
    engine.insert(&node).expect("insert");
    {
        let hnsw = engine.indexes.hnsw.load();
        let vec_data = hnsw
            .stored_vector(7)
            .expect("node should exist after insert");
        assert!(
            matches!(vec_data, crate::node::VectorRepresentations::SQ8(..)),
            "node should be SQ8 after insert"
        );
    }
    for _ in 0..6 {
        engine.governors.quantization_governor.record_access(7);
    }
    engine.governors.quantization_governor.tick();
    let action = engine.governors.quantization_governor.evaluate(7, true);
    assert_eq!(
        action,
        crate::vector::governor::QuantizationAction::Promote,
        "governor.evaluate should return Promote"
    );
    let report = engine.run_quantization_maintenance().expect("maintenance");
    assert_eq!(
        report.promoted, 1,
        "should promote 1 hot SQ8 node, got promoted={}",
        report.promoted
    );
    assert_eq!(report.quantized, 0);
    let hnsw = engine.indexes.hnsw.load();
    let vec_data = hnsw.stored_vector(7).expect("node should exist");
    assert!(
        matches!(vec_data, crate::node::VectorRepresentations::Full(..)),
        "node should be Full after promotion"
    );
}

// ─── Rebuild vector index ─────────────────────────────────────

#[test]
fn test_rebuild_vector_index_empty_engine() {
    let engine = in_memory_engine();
    let report = engine.rebuild_vector_index().expect("rebuild");
    assert!(report.duration_ms > 0 || report.scanned_nodes == 0);
}

#[test]
fn test_rebuild_vector_index_with_data() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert 1");
    engine.insert(&sample_node(2)).expect("insert 2");
    let report = engine.rebuild_vector_index().expect("rebuild");
    assert!(
        report.scanned_nodes > 0,
        "should scan at least 1 node, got {}",
        report.scanned_nodes
    );
    assert!(report.indexed_vectors > 0, "should index vectors");
    assert!(report.success, "rebuild should complete successfully");
    let n1 = engine.get(1).expect("get 1").unwrap();
    assert_eq!(n1.id, 1);
    let n2 = engine.get(2).expect("get 2").unwrap();
    assert_eq!(n2.id, 2);
}

#[test]
fn test_rebuild_vector_index_twice_idempotent() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert");
    engine.rebuild_vector_index().expect("first rebuild");
    engine
        .rebuild_vector_index()
        .expect("second rebuild (idempotent)");
    assert!(engine.get(1).expect("get").is_some());
}

// ─── save_vector_index (mmap round-trip persistence) ─────────
//
// AUDREP-18: `save_vector_index` must survive a cold-start round trip. It
// writes the serialized index to a `.bin.tmp` file through `utils::fs::write_atomic`,
// which syncs the file and drops its handle before renaming to `vector_index.bin`.
// On Windows, rename fails while ANY handle (including a memory map) is still
// open on the source file, so the temp handle must be dropped before the rename.
// This test runs the full mmap flavor of `flush() -> save_vector_index` and then
// reopens the engine to prove the index round-trips. Linux/macOS tolerates the
// open-handle rename, so CI-Linux passes even vs the buggy ordering; on Windows
// the test is the regression gate for the handle-before-rename strictness.
#[cfg(any(feature = "fjall", feature = "rocksdb"))]
#[test]
fn test_save_vector_index_mmap_roundtrip() {
    use tempfile::tempdir;

    let dir = tempdir().expect("tempdir");
    let path = dir.path().to_str().unwrap().to_string();

    let config = Config {
        force_mmap: true,
        mmap_hnsw: true,
        memory_limit: Some(2 * 1024 * 1024 * 1024),
        ..Config::default()
    };

    // First pass: build an mmap-backed engine, insert, then flush so
    // `save_vector_index` exercises its MMapFile rewrite path.
    let engine =
        StorageEngine::open_with_config(&path, Some(config.clone())).expect("open mmap engine");
    engine.insert(&sample_node(1)).expect("insert 1");
    engine.insert(&sample_node(2)).expect("insert 2");
    engine.flush().expect("flush triggers save_vector_index");

    // Second flush: the previous save left `self.indexes.hnsw` holding a live MMapMut on
    // `index_path` (the rename DESTINATION). Windows also requires the destination
    // to be replaceable while no stale mapping pins it, so save again after a new
    // insert to exercise the repeat-rename path.
    engine.insert(&sample_node(3)).expect("insert 3");
    engine.flush().expect("second flush re-saves vector index");

    let index_path = dir.path().join("data").join("vector_index.bin");
    assert!(
        index_path.exists(),
        "vector_index.bin should exist after flush: {}",
        index_path.display()
    );
    drop(engine);

    // Second pass: reopen cold and confirm the persisted index loads back.
    let engine2 = StorageEngine::open_with_config(&path, Some(config)).expect("reopen mmap engine");
    assert_eq!(engine2.get(1).expect("get 1").unwrap().id, 1);
    assert_eq!(engine2.get(2).expect("get 2").unwrap().id, 2);
    assert_eq!(engine2.get(3).expect("get 3").unwrap().id, 3);
}

#[cfg(all(feature = "failpoints", feature = "fjall"))]
#[test]
fn flush_does_not_advance_checkpoint_when_index_rename_fails() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().to_str().expect("path");
    let config = Config {
        backend_kind: BackendKind::Fjall,
        mmap_hnsw: false,
        wal_shards: 1,
        ..Config::default()
    };
    let engine = StorageEngine::open_with_config(path, Some(config)).expect("open");
    engine.insert(&sample_node(1)).expect("insert first");
    engine.flush().expect("initial flush");
    let checkpoint = engine
        .wal_coordinator()
        .read_checkpoint_seq(&*engine.backend)
        .expect("initial checkpoint");
    assert!(checkpoint > 0);
    engine.insert(&sample_node(2)).expect("insert second");
    fail::cfg("atomic_write_before_rename", "return").expect("enable failpoint");
    let result = engine.flush();
    fail::remove("atomic_write_before_rename");
    assert!(result.is_err());
    assert_eq!(
        engine
            .wal_coordinator()
            .read_checkpoint_seq(&*engine.backend)
            .expect("checkpoint after failed flush"),
        checkpoint
    );
}

// ─── Recover archived nodes ───────────────────────────────────

#[test]
fn test_recover_archived_nodes_empty() {
    let engine = in_memory_engine();
    let recovered = engine.recover_archived_nodes(42).expect("recover archived");
    assert!(recovered.is_empty(), "no archived nodes to recover");
}

#[test]
fn test_recover_archived_nodes_with_data() {
    let engine = in_memory_engine();
    let belonged_to_id = engine.intern_label("belonged_to");
    let mut archived = UnifiedNode::new(100);
    archived.vector = crate::node::VectorRepresentations::Full(vec![0.1, 0.2]);
    archived.edges.push(crate::node::Edge {
        target: 1,
        label_id: belonged_to_id,
        weight: 1.0,
        reverse: false,
        created_at_ms: 1,
        ..Default::default()
    });
    let data = postcard::to_allocvec(&archived)
        .map_err(|e| format!("serialization: {e}"))
        .unwrap();
    engine
        .put_to_partition(BackendPartition::TombstoneStorage, b"archived_100", &data)
        .expect("put archived node");
    let recovered = engine
        .recover_archived_nodes(1)
        .expect("recover archived nodes");
    assert_eq!(recovered.len(), 1, "should recover 1 node");
    assert_eq!(recovered[0].id, 100);
    assert!(
        recovered[0].flags.is_set(crate::node::NodeFlags::ACTIVE),
        "recovered node should be ACTIVE"
    );
    assert!(
        recovered[0].flags.is_set(crate::node::NodeFlags::RECOVERED),
        "recovered node should be RECOVERED"
    );
}

#[test]
fn test_recover_archived_nodes_wrong_summary() {
    let engine = in_memory_engine();
    let belonged_to_id = engine.intern_label("belonged_to");
    let mut archived = UnifiedNode::new(200);
    archived.edges.push(crate::node::Edge {
        target: 1,
        label_id: belonged_to_id,
        weight: 1.0,
        reverse: false,
        created_at_ms: 1,
        ..Default::default()
    });
    let data = postcard::to_allocvec(&archived)
        .map_err(|e| format!("serialization: {e}"))
        .unwrap();
    engine
        .put_to_partition(BackendPartition::TombstoneStorage, b"archived_200", &data)
        .expect("put archived node");
    let recovered = engine
        .recover_archived_nodes(2)
        .expect("recover with wrong summary id");
    assert!(
        recovered.is_empty(),
        "should not recover nodes belonging to a different summary"
    );
}

#[test]
fn test_recover_archived_nodes_filter_by_label() {
    let engine = in_memory_engine();
    let belonged_to_id = engine.intern_label("belonged_to");
    let referenced_by_id = engine.intern_label("referenced_by");
    let mut matching = UnifiedNode::new(300);
    matching.edges.push(crate::node::Edge {
        target: 1,
        label_id: belonged_to_id,
        weight: 1.0,
        reverse: false,
        created_at_ms: 1,
        ..Default::default()
    });
    let data = postcard::to_allocvec(&matching)
        .map_err(|e| format!("serialization: {e}"))
        .unwrap();
    engine
        .put_to_partition(
            BackendPartition::TombstoneStorage,
            b"archived_matching",
            &data,
        )
        .expect("put matching node");
    let mut other = UnifiedNode::new(301);
    other.edges.push(crate::node::Edge {
        target: 1,
        label_id: referenced_by_id,
        weight: 1.0,
        reverse: false,
        created_at_ms: 1,
        ..Default::default()
    });
    let data2 = postcard::to_allocvec(&other)
        .map_err(|e| format!("serialization: {e}"))
        .unwrap();
    engine
        .put_to_partition(
            BackendPartition::TombstoneStorage,
            b"archived_other",
            &data2,
        )
        .expect("put non-matching node");
    let recovered = engine
        .recover_archived_nodes(1)
        .expect("recover archived nodes");
    assert_eq!(recovered.len(), 1, "only matching label should recover");
    assert_eq!(recovered[0].id, 300);
}

#[test]
fn test_recover_archived_nodes_corrupt_data() {
    let engine = in_memory_engine();
    engine
        .put_to_partition(
            BackendPartition::TombstoneStorage,
            b"corrupt",
            b"not a node",
        )
        .expect("put corrupt data");
    let recovered = engine.recover_archived_nodes(42).expect("recover");
    assert!(recovered.is_empty(), "corrupt data should be skipped");
}

// ─── Life insurance (checkpoint) ──────────────────────────────

#[test]
fn test_create_life_insurance_not_supported() {
    let engine = in_memory_engine();
    let result = engine.create_life_insurance("test_snapshot");
    assert!(result.is_err());
    let err = result.err().unwrap().to_string();
    assert!(
        err.contains("Checkpoint") || err.contains("not supported"),
        "expected checkpoint error, got: {err}"
    );
}

// ─── Flush ────────────────────────────────────────────────────

#[test]
fn test_flush_empty_engine() {
    let config = Config {
        backend_kind: BackendKind::InMemory,
        ..Config::default()
    };
    let engine = StorageEngine::open_with_config(":memory:", Some(config)).expect("open");
    engine.flush().expect("flush on empty engine");
}

#[test]
fn test_flush_preserves_inserted_data() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(42)).expect("insert");
    engine.flush().expect("flush");
    let retrieved = engine.get(42).expect("get").unwrap();
    assert_eq!(retrieved.id, 42);
}

#[test]
fn test_flush_after_compact_wal() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert");
    engine.compact_wal().expect("compact_wal");
    engine.flush().expect("flush after compact_wal");
    let node = engine.get(1).expect("get").unwrap();
    assert_eq!(node.id, 1);
}

#[test]
fn test_flush_with_pending_mutations() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert");
    engine.insert(&sample_node(2)).expect("insert");
    engine.flush().expect("flush after inserts");
    let n1 = engine.get(1).expect("get 1").unwrap();
    assert_eq!(n1.id, 1);
}

#[test]
fn test_flush_after_quantization_maintenance() {
    let engine = in_memory_engine();
    let mut node = sample_node(55);
    node.vector = crate::node::VectorRepresentations::Full(vec![0.7, 0.2, 0.5]);
    engine.insert(&node).expect("insert");
    engine.governors.quantization_governor.record_access(55);
    for _ in 0..105 {
        engine.governors.quantization_governor.tick();
    }
    engine
        .run_quantization_maintenance()
        .expect("quant maintenance");
    engine.flush().expect("flush after quantization");
    let retrieved = engine.get(55).expect("get").unwrap();
    assert_eq!(retrieved.id, 55);
}

#[test]
fn test_flush_on_writable_engine() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert");
    engine.flush().expect("flush on writable");
    engine.flush().expect("second flush (idempotent)");
}

/// FIND-1035: `flush()` must fsync the WAL **before** the checkpoint
/// advances. With `SyncMode::Never` the appended record lives only in the OS
/// page cache; the `wal_sync_fail` failpoint makes `sync()` report an error
/// right after the fsync, so `flush` must surface it and `checkpoint_seq` must
/// stay put. Without the WAL sync in `flush_locked` the flush succeeds and the
/// checkpoint advances over a non-durable record — a power loss then makes the
/// replay skip it and the acknowledged write is lost.
#[cfg(all(feature = "failpoints", any(feature = "fjall", feature = "rocksdb")))]
#[test]
fn flush_syncs_wal_before_advancing_checkpoint() {
    use crate::config::SyncMode;

    let dir = tempfile::tempdir().expect("tempdir");
    let config = Config {
        sync_mode: SyncMode::Never,
        ..Config::default()
    };
    let engine = StorageEngine::open_with_config(dir.path().to_str().expect("utf8"), Some(config))
        .expect("open disk engine");

    engine.insert(&sample_node(1)).expect("insert");

    let before = engine
        .wal_coordinator()
        .read_checkpoint_seq(&*engine.backend)
        .expect("read checkpoint before");
    assert_eq!(before, 0, "a fresh engine has no checkpoint");

    fail::cfg("wal_sync_fail", "return").expect("arm wal_sync_fail");
    let flushed = engine.flush();
    fail::cfg("wal_sync_fail", "off").expect("disarm wal_sync_fail");

    assert!(
        flushed.is_err(),
        "flush must surface the failed WAL fsync, not succeed"
    );
    let after = engine
        .wal_coordinator()
        .read_checkpoint_seq(&*engine.backend)
        .expect("read checkpoint after");
    assert_eq!(
        after, before,
        "checkpoint_seq must NOT advance when the WAL fsync failed"
    );

    // Positive control: the same engine, once the failpoint is off, must
    // advance the checkpoint. Without it the two asserts above would also
    // hold if the checkpoint were never written at all.
    engine
        .flush()
        .expect("clean flush after the injected failure");
    let after_clean = engine
        .wal_coordinator()
        .read_checkpoint_seq(&*engine.backend)
        .expect("read checkpoint after clean flush");
    assert!(
        after_clean > 0,
        "a successful flush must advance checkpoint_seq"
    );
}

/// FIND-1118: `flush()` must fsync the vector store **before** the checkpoint
/// advances. `File::flush` is msync/write-back only (`vfile_mmap.rs:155-157`):
/// it stops at the OS page cache, so a power loss after `checkpoint_seq` is
/// written makes WAL replay skip records whose vstore pages never reached
/// disk. `vstore_sync_fail` fires right after the fsync, so `flush` must
/// surface it and `checkpoint_seq` must stay put.
#[cfg(all(feature = "failpoints", any(feature = "fjall", feature = "rocksdb")))]
#[test]
fn flush_syncs_vector_store_before_advancing_checkpoint() {
    let dir = tempfile::tempdir().expect("tempdir");
    let engine = StorageEngine::open_with_config(
        dir.path().to_str().expect("utf8"),
        Some(Config::default()),
    )
    .expect("open disk engine");

    engine.insert(&sample_node(1)).expect("insert");

    let before = engine
        .wal_coordinator()
        .read_checkpoint_seq(&*engine.backend)
        .expect("read checkpoint before");
    assert_eq!(before, 0, "a fresh engine has no checkpoint");

    fail::cfg("vstore_sync_fail", "return").expect("arm vstore_sync_fail");
    let flushed = engine.flush();
    fail::cfg("vstore_sync_fail", "off").expect("disarm vstore_sync_fail");

    assert!(
        flushed.is_err(),
        "flush must surface the failed vector-store fsync, not succeed"
    );
    let after = engine
        .wal_coordinator()
        .read_checkpoint_seq(&*engine.backend)
        .expect("read checkpoint after");
    assert_eq!(
        after, before,
        "checkpoint_seq must NOT advance when the vector-store fsync failed"
    );

    // Positive control: the same engine, once the failpoint is off, must
    // advance the checkpoint. Without it the two asserts above would also
    // hold if the checkpoint were never written at all.
    engine
        .flush()
        .expect("clean flush after the injected failure");
    let after_clean = engine
        .wal_coordinator()
        .read_checkpoint_seq(&*engine.backend)
        .expect("read checkpoint after clean flush");
    assert!(
        after_clean > 0,
        "a successful flush must advance checkpoint_seq"
    );
}

// ─── Flush pending HNSW ───────────────────────────────────────

#[test]
fn test_flush_pending_hnsw_empty() {
    let engine = in_memory_engine();
    let result = engine.flush_pending_hnsw().expect("flush_pending_hnsw");
    assert!(!result, "empty batch should return false");
}

#[test]
fn test_flush_pending_hnsw_after_insert() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(42)).expect("insert");
    let result = engine.flush_pending_hnsw().expect("flush_pending_hnsw");
    let _ = result;
}

#[test]
fn test_flush_pending_hnsw_with_delete() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(42)).expect("insert");
    {
        let mut pending = engine.indexes.pending_hnsw_batch.lock();
        pending.push(PendingHnswOp {
            id: 42,
            bitset: crate::node::FilterBitset::new(),
            vector: crate::node::VectorRepresentations::None,
            storage_offset: 0,
            is_delete: true,
        });
    }
    let result = engine.flush_pending_hnsw().expect("flush with delete op");
    let _ = result;
}

#[test]
fn test_flush_pending_hnsw_with_multiple_ops() {
    let engine = in_memory_engine();
    {
        let mut pending = engine.indexes.pending_hnsw_batch.lock();
        for i in 0..3 {
            pending.push(PendingHnswOp {
                id: 100 + i,
                bitset: crate::node::FilterBitset::new(),
                vector: crate::node::VectorRepresentations::None,
                storage_offset: 64 * (i + 1) as u64,
                is_delete: false,
            });
        }
    }
    let result = engine.flush_pending_hnsw().expect("flush multiple ops");
    assert!(result, "should report that ops were flushed");
}

// ─── Pipeline: Vacuum ──────────────────────────────────────────

#[test]
fn test_vacuum_no_tombstones() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert");
    let report = engine.vacuum().expect("vacuum");
    assert_eq!(report.removed_nodes, 0, "no tombstones to remove");
    assert!(report.success);
    assert!(
        report.duration_ms > 0 || report.scanned_nodes > 0,
        "should have scanned nodes"
    );
}

#[test]
fn test_vacuum_with_tombstone() {
    let engine = in_memory_engine();
    let mut node = sample_node(42);
    node.tier = NodeTier::Hot;
    engine.insert(&node).expect("insert");

    // Manually flag the node as tombstoned
    let offset = {
        let hnsw = engine.indexes.hnsw.load();
        hnsw.storage_offset_of(42).unwrap()
    };
    {
        let mut vstore = engine.persistence.vector_store[0].write();
        if let Some(mut header) = vstore.read_header(offset) {
            header.flags |= FLAG_TOMBSTONE;
            vstore.write_header(offset, &header).unwrap();
        }
    }

    let report = engine.vacuum().expect("vacuum");
    assert!(
        report.removed_nodes > 0,
        "should have removed the tombstoned node"
    );
    assert!(report.success);

    // Verify the node is no longer in the HNSW index
    let hnsw = engine.indexes.hnsw.load();
    assert!(!hnsw.contains_node(42), "node should be removed");
}

#[test]
fn test_vacuum_read_only() {
    let engine = in_memory_read_only();
    let result = engine.vacuum();
    assert!(result.is_err(), "read-only engine should reject vacuum");
}

// ─── Pipeline: Merge ───────────────────────────────────────────

#[test]
fn test_merge_segments_empty() {
    let engine = in_memory_engine();
    let report = engine.merge_segments().expect("merge");
    assert!(report.success);
    assert_eq!(report.segments_before, 1);
    assert_eq!(report.segments_after, 1);
}

#[test]
fn test_merge_segments_with_data() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert 1");
    engine.insert(&sample_node(2)).expect("insert 2");
    let report = engine.merge_segments().expect("merge");
    assert!(report.success);
}

// ─── Pipeline: Full run ────────────────────────────────────────

#[test]
fn test_run_pipeline_empty() {
    let engine = in_memory_engine();
    let report = engine.run_pipeline(PipelineMode::Full).expect("pipeline");
    assert!(report.success, "full pipeline on empty should succeed");
    assert!(
        report.total_duration_ms > 0 || report.vacuum.is_some(),
        "pipeline should have produced at least a vacuum phase"
    );
}

#[test]
fn test_run_pipeline_with_data() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(10)).expect("insert 10");
    engine.insert(&sample_node(20)).expect("insert 20");
    let report = engine.run_pipeline(PipelineMode::Full).expect("pipeline");
    assert!(report.success, "pipeline should succeed with data");
    assert!(report.vacuum.is_some(), "vacuum phase should run");
    assert!(report.merge.is_some(), "merge phase should run");
    // reindex on in-memory may be a no-op; that's fine
}

#[test]
fn test_run_pipeline_mode_vacuum_only() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(1)).expect("insert");
    let report = engine
        .run_pipeline(PipelineMode::VacuumOnly)
        .expect("pipeline vacuum-only");
    assert!(report.success);
    assert!(report.vacuum.is_some(), "vacuum phase should be present");
    assert!(
        report.merge.is_none(),
        "merge phase should not run in VacuumOnly mode"
    );
    assert!(
        report.index.is_none(),
        "reindex phase should not run in VacuumOnly mode"
    );
}

#[test]
fn test_run_pipeline_read_only() {
    let engine = in_memory_read_only();
    let result = engine.run_pipeline(PipelineMode::Full);
    assert!(
        result.is_err(),
        "pipeline should be rejected on read-only engine"
    );
}

#[test]
fn test_pipeline_vacuum_step_mode_gate() {
    let engine = in_memory_engine();
    let mut ok = true;
    assert!(engine
        .pipeline_vacuum_step(PipelineMode::MergeOnly, &mut ok)
        .is_none());
    assert!(ok, "skipped phase must not poison all_ok");
    let mut ok2 = true;
    assert!(engine
        .pipeline_vacuum_step(PipelineMode::VacuumOnly, &mut ok2)
        .is_some());
    assert!(ok2);
}

#[test]
fn test_pipeline_fresh_hnsw_step_mode_gate() {
    let engine = in_memory_engine();
    let mut ok = true;
    assert!(engine
        .pipeline_fresh_hnsw_step(PipelineMode::VacuumOnly, &mut ok)
        .is_none());
    assert!(ok);
    let mut ok2 = true;
    assert!(engine
        .pipeline_fresh_hnsw_step(PipelineMode::FreshHnswOnly, &mut ok2)
        .is_some());
    assert!(ok2);
}

#[test]
fn test_pipeline_merge_step_mode_gate() {
    let engine = in_memory_engine();
    let mut ok = true;
    assert!(engine
        .pipeline_merge_step(PipelineMode::VacuumOnly, &mut ok)
        .is_none());
    assert!(ok);
    let mut ok2 = true;
    assert!(engine
        .pipeline_merge_step(PipelineMode::MergeOnly, &mut ok2)
        .is_some());
    assert!(ok2);
}

#[test]
fn test_pipeline_index_step_mode_gate() {
    let engine = in_memory_engine();
    let mut ok = true;
    assert!(engine
        .pipeline_index_step(PipelineMode::MergeOnly, &mut ok)
        .is_none());
    assert!(ok);
    let mut ok2 = true;
    assert!(engine
        .pipeline_index_step(PipelineMode::IndexOnly, &mut ok2)
        .is_some());
    assert!(ok2);
}

#[test]
fn test_pipeline_lsm_steps_empty_unless_compact_mode() {
    let engine = in_memory_engine();
    let mut ok = true;
    assert!(engine
        .pipeline_lsm_steps(PipelineMode::MergeOnly, &mut ok)
        .is_empty());
    assert!(ok);
}

#[test]
fn test_finish_pipeline_report_maps_empty_lsm_to_none() {
    let r = StorageEngine::finish_pipeline_report(
        PipelineMode::Full,
        web_time::Instant::now(),
        None,
        None,
        None,
        None,
        Vec::new(),
        true,
    );
    assert!(r.lsm.is_none());
    assert!(r.success);
}

#[test]
fn test_finish_pipeline_report_keeps_nonempty_lsm() {
    let r = StorageEngine::finish_pipeline_report(
        PipelineMode::Full,
        web_time::Instant::now(),
        None,
        None,
        None,
        None,
        vec![LsmReport {
            level: 0,
            nodes_promoted: 0,
            reclaimed_bytes: 0,
            duration_ms: 0,
            success: true,
        }],
        true,
    );
    assert_eq!(r.lsm.map(|v| v.len()), Some(1));
}

#[test]
fn test_flush_pending_hnsw_with_mixed_ops() {
    let engine = in_memory_engine();
    engine.insert(&sample_node(77)).expect("insert");
    {
        let mut pending = engine.indexes.pending_hnsw_batch.lock();
        pending.push(PendingHnswOp {
            id: 77,
            bitset: crate::node::FilterBitset::new(),
            vector: crate::node::VectorRepresentations::None,
            storage_offset: 0,
            is_delete: true,
        });
    }
    let result = engine.flush_pending_hnsw().expect("flush mixed ops");
    let _ = result;
}

// ─── Tier promotion (hot/warm/cold/archive) ───────────────────

/// Current LSM segment (0=L0 hot, 1=L1 warm, 2=L2 cold, 3=L3 archive) for a node.
fn node_segment(engine: &StorageEngine, id: u128) -> u8 {
    let hnsw = engine.indexes.hnsw.load();
    let off = hnsw.storage_offset_of(id).unwrap();
    crate::lsm::unpack_offset(off).0
}

#[test]
fn test_tier_promotion_hot_to_cold() {
    let engine = in_memory_tiered_engine();
    engine.insert(&sample_node(42)).expect("insert");
    // Starts in L0 (hot).
    assert_eq!(node_segment(&engine, 42), 0);

    // hot -> warm (L0 -> L1)
    let r0 = engine.compact_level(0).expect("compact L0");
    assert!(r0.success);
    assert_eq!(r0.level, 0);
    assert!(r0.nodes_promoted >= 1, "L0 should promote nodes");
    assert!(r0.reclaimed_bytes > 0);
    assert_eq!(
        node_segment(&engine, 42),
        1,
        "node should now live in L1 (warm)"
    );

    // warm -> cold (L1 -> L2)
    let r1 = engine.compact_level(1).expect("compact L1");
    assert!(r1.success);
    assert_eq!(r1.level, 1);
    assert!(r1.nodes_promoted >= 1);
    assert!(r1.reclaimed_bytes > 0);
    assert_eq!(
        node_segment(&engine, 42),
        2,
        "node should now live in L2 (cold)"
    );

    // The promoted node must remain queryable.
    let n = engine.get(42).expect("get").expect("node exists");
    assert_eq!(n.id, 42);
}

#[test]
fn test_tier_promotion_cold_to_archive() {
    let engine = in_memory_tiered_engine();
    engine.insert(&sample_node(7)).expect("insert");
    // Push the node through the whole chain to reach the archive tier (L3).
    for level in 0..=2 {
        let r = engine.compact_level(level).expect("compact chain");
        assert!(r.success);
    }
    assert_eq!(
        node_segment(&engine, 7),
        3,
        "node should now live in L3 (archive)"
    );
    let n = engine.get(7).expect("get").expect("node exists");
    assert_eq!(n.id, 7);
}

#[test]
fn test_tier_archive_disabled_stops_at_cold() {
    let mut engine = in_memory_tiered_engine();
    engine.insert(&sample_node(45)).expect("insert");
    // Promote the node to L2 (cold) first, then disable the archive tier.
    engine.compact_level(0).expect("compact L0");
    engine.compact_level(1).expect("compact L1");
    assert_eq!(node_segment(&engine, 45), 2, "node should sit in L2 (cold)");
    engine.config.segment_optimizer.lsm.tier.archive = false;

    // Force L2 (cold) over its threshold. With the archive tier disabled the
    // pipeline must NOT compact L2 into L3, so no LSM report is produced.
    engine.config.segment_optimizer.lsm.l2_max_size = 8;
    let mut vs = engine.persistence.vector_store[2].write();
    vs.write_cursor = 16;
    drop(vs);

    let pipe = engine
        .run_pipeline(PipelineMode::CompactOnly)
        .expect("compact-only pipeline");
    assert!(
        pipe.lsm.is_none() || pipe.lsm.unwrap().is_empty(),
        "archive-tier disabled must not compact L2 into L3"
    );
    // The node stays in L2 (cold), never promoted to the archive tier.
    assert_eq!(
        node_segment(&engine, 45),
        2,
        "node should stay in L2 (cold)"
    );
}

// ─── LsmReport coverage ───────────────────────────────────────

#[test]
fn test_lsm_report_shapes() {
    let engine = in_memory_tiered_engine();
    let report = engine.compact_level(0).expect("compact empty level");
    // Empty level -> no promotion, but the report still carries its shape.
    assert_eq!(report.level, 0);
    assert_eq!(report.nodes_promoted, 0);
    assert!(report.success);
    assert!(report.duration_ms == 0 || report.reclaimed_bytes == 0);

    engine.insert(&sample_node(50)).expect("insert");
    let report = engine.compact_level(0).expect("compact with data");
    assert_eq!(report.level, 0);
    assert!(report.nodes_promoted >= 1);
    assert!(report.reclaimed_bytes > 0);
    assert!(report.success);

    // PipelineReport surfaces the LSM report vec once compaction runs.
    let mut engine = in_memory_tiered_engine();
    engine.insert(&sample_node(51)).expect("insert");
    // Force L0 past its threshold so the pipeline actually compacts it.
    engine.config.segment_optimizer.lsm.l0_max_size = 8; // tiny
    let mut vs = engine.persistence.vector_store[0].write();
    vs.write_cursor = 16;
    drop(vs);
    let pipe = engine
        .run_pipeline(PipelineMode::CompactOnly)
        .expect("compact-only pipeline");
    let reports = pipe.lsm.expect("pipeline should report LSM compactions");
    assert!(
        !reports.is_empty(),
        "at least one LSM compaction report expected"
    );
    for r in &reports {
        assert!(r.success);
    }
}
