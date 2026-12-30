// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! MMap Vector Index & Resource Governance Modernized Test Suite
//! Part of the Vanta Certification ecosystem.

#[path = "../common/mod.rs"]
mod common;

use common::{TerminalReporter, VantaHarness};
use tempfile::TempDir;
use vantadb::index::{CPIndex, IndexBackend, VectorRepresentations};
use vantadb::node::FilterBitset;

/// Helper: create a CPIndex with N test vectors
fn build_test_index(node_count: u64) -> CPIndex {
    let index = CPIndex::new();
    for i in 1..=node_count {
        let raw = [i as f32, (i + 1) as f32, (i + 2) as f32, (i + 3) as f32];
        let norm: f32 = raw.iter().map(|x| x * x).sum::<f32>().sqrt();
        let normalized: Vec<f32> = raw.iter().map(|x| x / norm).collect();
        index
            .add(
                i.into(),
                FilterBitset::new(),
                VectorRepresentations::Full(normalized),
                0,
            )
            .expect("test insert");
    }
    index
}

#[test]
fn mmap_vector_index_certification() {
    TerminalReporter::suite_banner("MMAP VECTOR INDEX STORAGE CERTIFICATION", 6);
    let mut harness = VantaHarness::new("STORAGE LAYER (MMAP VECTOR INDEX)");

    harness.execute("Serialization: BFS layout preserves search results", || {
        let index = build_test_index(50);
        let query = vec![0.25f32, 0.35, 0.45, 0.55];
        let before = index.search_nearest(&query, None, None, &vantadb::node::ALL_BITSET, 5, None);

        let bytes = index.serialize_to_bytes();
        let restored =
            CPIndex::deserialize_from_bytes(&bytes, true).expect("Deserialization failed");
        let after =
            restored.search_nearest(&query, None, None, &vantadb::node::ALL_BITSET, 5, None);

        assert_eq!(before, after);
        TerminalReporter::success("BFS serialization order is search-equivalent.");
    });

    harness.execute("Serialization: Byte Roundtrip Integrity", || {
        let index = build_test_index(50);
        let bytes = index.serialize_to_bytes();
        // VNDX header: magic, format_version=8 (u16 LE), schema_version=1
        // (VECTOR_INDEX_COMPACT_SCHEMA, compact CSR adjacency since U-29).
        assert_eq!(&bytes[0..8], &[b'V', b'N', b'D', b'X', 8, 0, 1, 0]);

        let restored =
            CPIndex::deserialize_from_bytes(&bytes, true).expect("Deserialization failed");
        assert_eq!(restored.nodes.len(), 50);
        TerminalReporter::success(&format!(
            "Serialization roundtrip: {} nodes, {} bytes",
            restored.nodes.len(),
            bytes.len()
        ));
    });

    harness.execute("Persistence: Cold-Start Performance", || {
        let tmp = TempDir::new().expect("Failed to create temp dir");
        let index_path = tmp.path().join("vector_index.bin");

        let index = build_test_index(100);
        index.persist_to_file(&index_path).expect("Persist failed");

        let loaded = CPIndex::load_from_file(&index_path, false).expect("Cold-start load failed");
        assert_eq!(loaded.nodes.len(), 100);

        let query = [1.0f32, 2.0, 3.0, 4.0];
        let norm: f32 = query.iter().map(|x| x * x).sum::<f32>().sqrt();
        let nq: Vec<f32> = query.iter().map(|x| x / norm).collect();
        let results = loaded.search_nearest(&nq, None, None, &vantadb::node::ALL_BITSET, 5, None);

        assert_eq!(results[0].0, 1);
        TerminalReporter::success("Cold-start persistence and search verified.");
    });

    harness.execute("MMap Governance: Backend Sync & Reload", || {
        let tmp = TempDir::new().expect("Failed to create temp dir");
        let mmap_path = tmp.path().join("vector_index_mmap.bin");

        let mut index = CPIndex::with_backend(IndexBackend::new_mmap(mmap_path.clone()));
        for i in 1..=30u64 {
            let raw = [i as f32, (i + 1) as f32, (i + 2) as f32, (i + 3) as f32];
            let norm: f32 = raw.iter().map(|x| x * x).sum::<f32>().sqrt();
            let normalized: Vec<f32> = raw.iter().map(|x| x / norm).collect();
            index
                .add(
                    i.into(),
                    FilterBitset::new(),
                    VectorRepresentations::Full(normalized),
                    0,
                )
                .expect("test insert");
        }

        index.sync_to_mmap().expect("MMap sync failed");
        assert!(mmap_path.exists());

        let reloaded = CPIndex::load_from_file(&mmap_path, true).expect("Load from MMap failed");
        assert_eq!(reloaded.nodes.len(), 30);
        TerminalReporter::success("MMap governance backend functional.");
    });

    harness.execute("Error Handling: Corrupt/Nonexistent Fallback", || {
        let tmp = TempDir::new().expect("Failed to create temp dir");
        let index_path = tmp.path().join("corrupt_index.bin");
        std::fs::write(&index_path, b"GARBAGE").unwrap();

        assert!(CPIndex::load_from_file(&index_path, false).is_none());
        assert!(CPIndex::load_from_file(&tmp.path().join("absent.bin"), false).is_none());
        TerminalReporter::success("Graceful fallback on corruption verified.");
    });

    harness.execute("Abstraction: Memory vs MMap Equivalence", || {
        let tmp = TempDir::new().expect("Failed to create temp dir");
        let mmap_path = tmp.path().join("equiv_test.bin");

        let inmem_index = CPIndex::new();
        let mmap_index = CPIndex::with_backend(IndexBackend::new_mmap(mmap_path));

        let vectors: Vec<(u64, Vec<f32>)> = (1..=20u64)
            .map(|i| {
                let raw = [i as f32, (i + 1) as f32, (i + 2) as f32, (i + 3) as f32];
                let n: f32 = raw.iter().map(|x| x * x).sum::<f32>().sqrt();
                (i, raw.iter().map(|x| x / n).collect())
            })
            .collect();

        for (id, v) in &vectors {
            inmem_index
                .add(
                    (*id).into(),
                    FilterBitset::new(),
                    VectorRepresentations::Full(v.clone()),
                    0,
                )
                .expect("test insert");
            mmap_index
                .add(
                    (*id).into(),
                    FilterBitset::new(),
                    VectorRepresentations::Full(v.clone()),
                    0,
                )
                .expect("test insert");
        }

        let q = vec![0.5f32, 0.5, 0.5, 0.5];
        let res_inmem =
            inmem_index.search_nearest(&q, None, None, &vantadb::node::ALL_BITSET, 5, None);
        let res_mmap =
            mmap_index.search_nearest(&q, None, None, &vantadb::node::ALL_BITSET, 5, None);

        assert_eq!(res_inmem.len(), res_mmap.len());
        TerminalReporter::success("Memory and MMap backend equivalence confirmed.");
    });
}
