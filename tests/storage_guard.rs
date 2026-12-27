#![allow(clippy::expect_used, clippy::unwrap_used)]
//! AUDREP-45 oversized-payload read guard restoration (ERR-005).
//!
//! The guard lives in `src/storage/ops.rs`: `deserialize_node_payload` rejects
//! persisted payloads larger than `MAX_PERSISTED_NODE_BYTES` (128 MiB) before
//! `postcard` can act on an untrusted length prefix — converting a corrupt or
//! oversized payload into a clean `Error` instead of a panic/OOM.
//!
//! Since FIND-1120 (`MAX_WAL_RECORD_BYTES = 10_000_000`), `StorageEngine::insert`
//! rejects records >10 MB at the WAL gate before they can reach the persisted
//! node cap. These integration tests therefore exercise both layers:
//!   - boundary vector payload (forces vstore growth) → insert/read round-trips OK
//!   - `insert()` with payload > `MAX_WAL_RECORD_BYTES` → returns Validation error
//!   - oversized persisted payload (> 128 MiB cap, written via `skip_wal: true`)
//!     → `get` returns Error, no panic

use std::collections::BTreeMap;

use tempfile::tempdir;
use vantadb::node::{FieldValue, NodeTier, UnifiedNode, VectorRepresentations};
use vantadb::storage::{BatchInsertOptions, StorageEngine};

/// Hardcoded mirror of `MAX_PERSISTED_NODE_BYTES` (src/storage/ops.rs).
/// Kept as a plain literal: the const itself is `pub(crate)` and the goal is
/// to exercise the guard, not import its internals.
const PERSISTED_NODE_BYTE_CAP: usize = 128 * 1024 * 1024;

/// Hardcoded mirror of `MAX_WAL_RECORD_BYTES` (src/wal.rs:175).
const WAL_RECORD_BYTE_CAP: usize = 10_000_000;

/// A vector large enough to force `write_node_to_vstore` to grow the vfile
/// past its initial size (the oversized-write path) yet comfortably within
/// every guard: 1M f32 = 4 MB.
const BOUNDARY_VEC_LEN: usize = 1_000_000;

/// Boundary payload → OK: inserting a node whose vector forces vstore growth,
/// then flushing and reopening, must round-trip the node exactly — no panic,
/// no corruption.
#[test]
fn oversized_write_guard_boundary_payload_roundtrips() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();

    let storage = StorageEngine::open(path).expect("open engine");

    let mut node = UnifiedNode::new(7);
    let mut vec = vec![0.5f32; BOUNDARY_VEC_LEN];
    vec[0] = 1.25;
    vec[BOUNDARY_VEC_LEN - 1] = -3.5;
    node.vector = VectorRepresentations::Full(vec);
    storage.insert(&node).expect("oversized write must succeed");
    storage.flush().expect("flush");

    // Drop + reopen so reads go through the persisted (backend + vstore) path.
    drop(storage);
    let storage = StorageEngine::open(path).expect("reopen engine");
    let got = storage
        .get(7)
        .expect("get must not panic")
        .expect("node must survive reopen");

    assert_eq!(got.id, 7);
    let dim = match got.vector {
        VectorRepresentations::Full(v) => Some(v.len()),
        VectorRepresentations::SQ8(data, _) => Some(data.len()),
        _ => None,
    };
    assert_eq!(
        dim,
        Some(BOUNDARY_VEC_LEN),
        "vector dimension lost across oversized write + reopen"
    );
}

/// Oversized persisted payload → Error, no panic: a node whose persisted
/// metadata exceeds the AUDREP-45 byte cap must surface as an error on read,
/// never a process panic or OOM.
///
/// The node is Cold-tier so the volatile cache is skipped and `get` reads from
/// the backend, where the guard lives. Since FIND-1120 capped WAL records at
/// `MAX_WAL_RECORD_BYTES` (10 MB < 128 MiB), the record is staged via
/// `batch_insert_with_opts(..., BatchInsertOptions { skip_wal: true, .. })` so
/// the read-side guard is still exercised end-to-end (FIND-1178).
#[test]
fn oversized_write_guard_oversized_payload_errors_not_panics() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();

    let storage = StorageEngine::open(path).expect("open engine");

    // A single relational string just past the cap: postcard serializes it as
    // length-prefixed bytes, so the persisted metadata payload exceeds
    // MAX_PERSISTED_NODE_BYTES exactly like a corrupt oversized length prefix.
    let mut node = UnifiedNode::new(9);
    let blob = "x".repeat(PERSISTED_NODE_BYTE_CAP + 1024);
    let mut relational = BTreeMap::new();
    relational.insert("blob".to_string(), FieldValue::ListString(vec![blob]));
    node.relational = relational;
    node.vector = VectorRepresentations::Full(vec![0.1, 0.2, 0.3]);
    node.tier = NodeTier::Cold;

    // Bypass the 10 MB WAL gate to persist the 128 MiB+ node into the backend
    // so we can verify the read-side AUDREP-45 guard fires cleanly.
    storage
        .batch_insert_with_opts(
            &[node],
            BatchInsertOptions {
                skip_wal: true,
                ..Default::default()
            },
        )
        .expect("skip_wal batch insert of oversized payload must not panic");

    // Cold tier → no cache hit → backend read → AUDREP-45 cap guard fires.
    let err = storage
        .get(9)
        .expect_err("oversized payload must error, not panic");
    assert!(
        err.to_string().contains("exceeds"),
        "guard error should mention the byte cap, got: {err}"
    );
}

/// WAL-gate pin (FIND-1120 / FIND-1178): `StorageEngine::insert` must reject
/// records exceeding `MAX_WAL_RECORD_BYTES` with a validation error instead of
/// panicking or writing an unreadable WAL frame.
#[test]
fn oversized_write_guard_insert_rejects_over_wal_cap() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_str().unwrap();

    let storage = StorageEngine::open(path).expect("open engine");

    let mut node = UnifiedNode::new(10);
    let blob = "y".repeat(WAL_RECORD_BYTE_CAP + 1024);
    let mut relational = BTreeMap::new();
    relational.insert("blob".to_string(), FieldValue::String(blob));
    node.relational = relational;
    node.vector = VectorRepresentations::Full(vec![0.1, 0.2, 0.3]);

    let err = storage
        .insert(&node)
        .expect_err("insert over MAX_WAL_RECORD_BYTES must error");
    assert!(
        err.to_string().contains("wal_record_bytes"),
        "expected wal_record_bytes validation error, got: {err}"
    );
}
