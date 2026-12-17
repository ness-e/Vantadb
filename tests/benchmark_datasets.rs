// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
/// Integration test that loads real benchmark datasets (GloVe-100)
/// and runs basic HNSW insert + search to validate performance.
///
/// Requires: `data/benchmark/glove.6B.100d.txt` (download via `scripts/download_benchmark_datasets.ps1`)
/// Skips gracefully if dataset is not present.
use std::path::Path;
use tempfile::TempDir;
use vantadb::config::Config;
use vantadb::node::{FilterBitset, NodeTier, UnifiedNode};
use vantadb::storage::StorageEngine;

#[test]
fn test_glove100_hnsw_basic() {
    let glove_path = Path::new("data/benchmark/glove.6B.100d.txt");
    if !glove_path.exists() {
        println!("GloVe-100 dataset not found at data/benchmark/glove.6B.100d.txt. Skipping.");
        println!("Download via: scripts/download_benchmark_datasets.ps1");
        return;
    }

    let dir = TempDir::new().unwrap();
    let config = Config::default()
        .with_storage_path(dir.path().to_str().unwrap().to_string())
        .with_mmap_hnsw(true);
    let engine =
        StorageEngine::open_with_config(dir.path().to_str().unwrap(), Some(config)).unwrap();

    // Load a small subset of GloVe for basic validation
    let vectors = load_glove_sample(glove_path.to_str().unwrap(), 100);

    // Insert and verify
    for (i, v) in vectors.iter().enumerate() {
        let mut node = UnifiedNode::with_vector((i as u64).into(), v.clone());
        node.tier = NodeTier::Hot;
        engine.insert(&node).unwrap();
    }

    let stats = engine.stats();
    assert!(
        stats.node_count > 0,
        "node_count should be > 0 after inserts"
    );
    assert_eq!(
        stats.node_count as usize,
        vectors.len(),
        "node_count should match inserted vectors"
    );

    // Search, not just insert: a dataset gate that never queries cannot catch a
    // broken index. Self-recall@10 = the stored vector must retrieve its own id.
    let index = engine.vec_index();
    let mask = FilterBitset::all_set();
    let mut hits = 0usize;
    let mut probes = 0usize;
    for (i, q) in vectors.iter().enumerate().step_by(5) {
        probes += 1;
        let results = index.search_nearest(q, None, None, &mask, 10, None);
        if results.iter().any(|(id, _)| *id == i as u128) {
            hits += 1;
        }
    }
    let recall = hits as f64 / probes as f64;
    println!("HNSW self-recall@10 on {probes} probes: {recall:.3}");
    assert!(
        recall >= 0.9,
        "self-recall@10 should be >= 0.9 after insert, got {recall:.3}"
    );
}

fn load_glove_sample(path: &str, max_lines: usize) -> Vec<Vec<f32>> {
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    content
        .lines()
        .take(max_lines)
        .filter_map(|line| {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 2 {
                return None;
            }
            let vec: Vec<f32> = parts[1..]
                .iter()
                .filter_map(|s| s.parse::<f32>().ok())
                .collect();
            if vec.len() == 100 {
                Some(vec)
            } else {
                None
            }
        })
        .collect()
}
