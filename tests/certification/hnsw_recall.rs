// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Vanta Recall & Latency Certification
//!
//! Measures search precision and timing distribution to ensure production readiness.
//! Sequential execution to maintain console clarity.

#[path = "../common/mod.rs"]
mod common;

use common::{TerminalReporter, VantaHarness};
use console::style;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::time::Instant;
use vantadb::index::{CPIndex, HnswConfig, IndexType, VectorRepresentations};
use vantadb::node::DistanceMetric;
use vantadb::node::FilterBitset;

fn generate_random_vectors(count: usize, dims: usize) -> Vec<Vec<f32>> {
    generate_random_vectors_seeded(count, dims, 42)
}

/// Same generator with an explicit seed: the recall runner reuses seed 42 for
/// dataset AND queries, so its queries are literally indexed points. Tests that
/// need held-out queries (or an updated dataset) pass their own seed.
fn generate_random_vectors_seeded(count: usize, dims: usize, seed: u64) -> Vec<Vec<f32>> {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut vectors = Vec::with_capacity(count);
    for _ in 0..count {
        let mut vec = Vec::with_capacity(dims);
        for _ in 0..dims {
            vec.push(rng.random_range(-1.0..1.0));
        }
        let norm: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > 0.0 {
            for v in &mut vec {
                *v /= norm;
            }
        }
        vectors.push(vec);
    }
    vectors
}

fn recall_config() -> HnswConfig {
    HnswConfig {
        m: 24,
        m_max0: 48,
        ef_construction: 200,
        ef_search: 100,
        ml: 1.0 / (24_f64).ln(),
        distance_metric: DistanceMetric::Cosine,
        // The measurement trap: the default `Some(10000)` routes every base
        // with N <= 10k to the exact flat scan, so an update test would pass
        // without ever exercising the HNSW graph.
        flat_threshold: None,
        index_type: IndexType::Hnsw,
        auto_tune: false,
    }
}

/// Mean recall@k of the HNSW search against brute force over `dataset`.
fn mean_recall(
    index: &CPIndex,
    dataset: &[(u64, Vec<f32>)],
    queries: &[Vec<f32>],
    top_k: usize,
) -> f64 {
    let mut total = 0.0;
    for query in queries {
        let true_neighbors = brute_force_search(query, dataset, top_k);
        let hnsw_results =
            index.search_nearest(query, None, None, &vantadb::node::ALL_BITSET, top_k, None);
        let ids: Vec<u128> = hnsw_results.into_iter().map(|(id, _)| id).collect();
        let intersection = true_neighbors
            .iter()
            .filter(|&&id| ids.contains(&(id as u128)))
            .count();
        total += intersection as f64 / top_k as f64;
    }
    total / queries.len() as f64
}

/// FIND-1127: `add()` on an existing id overwrote the payload in place but
/// left the graph edges selected for the OLD vector. Updating every node and
/// then querying the UPDATED dataset measured recall@10 = 0.642 on HEAD
/// (baseline before the updates: 0.998) — below the 0.90 certification bar.
#[test]
fn recall_certification_after_update() {
    let node_count = 5000;
    let query_count = 100;
    let dims = 64;
    let top_k = 10;

    let index = CPIndex::new_with_config(recall_config());
    let initial = generate_random_vectors_seeded(node_count, dims, 42);
    for (id, vec) in initial.iter().enumerate() {
        index
            .add(
                id as u128,
                FilterBitset::all_set(),
                VectorRepresentations::Full(vec.clone()),
                0,
            )
            .expect("test insert");
    }

    // Same ids, fresh vectors: an update, not an insert.
    let updated = generate_random_vectors_seeded(node_count, dims, 535_353);
    for (id, vec) in updated.iter().enumerate() {
        index
            .add(
                id as u128,
                FilterBitset::all_set(),
                VectorRepresentations::Full(vec.clone()),
                0,
            )
            .expect("test update");
    }
    let dataset: Vec<(u64, Vec<f32>)> = updated
        .into_iter()
        .enumerate()
        .map(|(i, v)| (i as u64, v))
        .collect();

    let queries = generate_random_vectors_seeded(query_count, dims, 7_777);
    let recall = mean_recall(&index, &dataset, &queries, top_k);
    println!("\n  recall@10 after updating every node: {recall:.4}");
    assert!(
        recall >= 0.90,
        "recall@10 after update too low: {recall:.4} (bar: 0.90) — \
         an updated node kept the edges selected for its old vector"
    );
}

/// FIND-1127 (sharp, small): a node updated into a different cluster must be
/// reachable from its NEW neighbourhood. Querying with the node's own new
/// vector must return it first. Also pins what an update must NOT change:
/// `total_nodes`, the entry point and the node's layer count.
#[test]
fn updated_node_is_reachable_from_its_new_neighbourhood() {
    let dims = 16;
    let config = HnswConfig {
        m: 8,
        m_max0: 16,
        ef_construction: 64,
        ef_search: 10,
        ml: 1.0 / (8_f64).ln(),
        distance_metric: DistanceMetric::Cosine,
        flat_threshold: None,
        index_type: IndexType::Hnsw,
        auto_tune: false,
    };
    let index = CPIndex::new_with_config(config);

    // Two far-apart clusters: A around e0, B around e1.
    let cluster = |base: usize, count: u128, offset: u128| {
        for i in 0..count {
            let id = offset + i;
            let mut v = vec![0.0f32; dims];
            v[base] = 1.0;
            // Deterministic small perturbation, distinct per node.
            v[(base + 1 + (id as usize % (dims - 1))) % dims] += (id as f32 + 1.0) * 0.001;
            index
                .add(
                    id,
                    FilterBitset::all_set(),
                    VectorRepresentations::Full(v),
                    0,
                )
                .expect("test insert");
        }
    };
    cluster(0, 150, 0); // ids 0..150
    cluster(1, 150, 150); // ids 150..300

    let layers_before = index.nodes.get(&0).expect("node 0").neighbor_lists.len();
    let total_before = index.total_nodes.load(std::sync::atomic::Ordering::Relaxed);
    let entry_before = index.get_entry_point();

    // Move node 0 from cluster A to cluster B.
    let mut moved = vec![0.0f32; dims];
    moved[1] = 1.0;
    index
        .add(
            0,
            FilterBitset::all_set(),
            VectorRepresentations::Full(moved.clone()),
            0,
        )
        .expect("test update");

    // The updated node keeps its identity: no double count, same level,
    // same entry point.
    assert_eq!(
        index.total_nodes.load(std::sync::atomic::Ordering::Relaxed),
        total_before,
        "an update is not an insert: total_nodes must not move"
    );
    assert_eq!(
        index.nodes.get(&0).expect("node 0").neighbor_lists.len(),
        layers_before,
        "an update keeps the node's level"
    );
    assert_eq!(
        index.get_entry_point(),
        entry_before,
        "entry point untouched"
    );

    // Its own layer-0 list must have been re-selected into cluster B.
    let layer0 = index.nodes.get(&0).expect("node 0").neighbor_lists[0].clone();
    assert!(
        layer0.iter().any(|&n| n >= 150),
        "node 0's neighbours still point at its old cluster: {layer0:?}"
    );

    // And the new neighbourhood must point back at it: the query IS node 0.
    let results = index.search_nearest(&moved, None, None, &vantadb::node::ALL_BITSET, 1, None);
    assert_eq!(
        results.first().map(|(id, _)| *id),
        Some(0),
        "an updated node is unreachable from its own new vector"
    );
}

/// FIND-1127 (entry point): an insert connects only up to the PREVIOUS top
/// layer and *then* promotes the node, so a promoted entry point keeps its
/// top layer EMPTY by construction. Updating it must still re-link the lower
/// layers instead of bailing out on the empty top.
#[test]
fn updating_the_entry_point_relinks_its_lower_layers() {
    let dims: usize = 8;
    let index = CPIndex::new_with_config(HnswConfig {
        m: 8,
        m_max0: 16,
        ef_construction: 32,
        ef_search: 16,
        ml: 1.0 / (8_f64).ln(),
        distance_metric: DistanceMetric::Cosine,
        flat_threshold: None,
        index_type: IndexType::Hnsw,
        auto_tune: false,
    });

    // Grow until an insert raises the max layer: that node becomes the entry
    // point with an empty top layer and real layer-0 links.
    let mut target = None;
    for id in 0u128..200 {
        let before_max = index.max_layer.load(std::sync::atomic::Ordering::Relaxed);
        let v: Vec<f32> = (0..dims)
            .map(|d| ((id as usize * 8 + d) as f32).sin())
            .collect();
        index
            .add(
                id,
                FilterBitset::all_set(),
                VectorRepresentations::Full(v),
                0,
            )
            .expect("test insert");
        if id > 0 && index.max_layer.load(std::sync::atomic::Ordering::Relaxed) > before_max {
            target = Some(id);
            break;
        }
    }
    let target = target.expect("an insert must raise the max layer within 200 nodes");
    assert_eq!(index.get_entry_point(), Some(target), "promoted to entry");
    let top = index
        .nodes
        .get(&target)
        .expect("entry")
        .neighbor_lists
        .len()
        - 1;
    assert!(
        index.nodes.get(&target).expect("entry").neighbor_lists[top].is_empty(),
        "precondition: a promoted entry point keeps its top layer empty"
    );
    let layer0_before = index.nodes.get(&target).expect("entry").neighbor_lists[0].clone();
    assert!(
        !layer0_before.is_empty(),
        "precondition: the entry point has layer-0 links"
    );

    // Move the entry point far away: layer 0 must be re-selected.
    let mut moved = vec![0.0f32; dims];
    moved[dims - 1] = 1.0;
    index
        .add(
            target,
            FilterBitset::all_set(),
            VectorRepresentations::Full(moved.clone()),
            0,
        )
        .expect("test update");
    let layer0_after = index.nodes.get(&target).expect("entry").neighbor_lists[0].clone();
    assert_ne!(
        layer0_after, layer0_before,
        "the updated entry point kept its old layer-0 neighbours"
    );
    // No reachability assertion here: `target` IS the entry point, so the
    // search would start at the query node and the check would be vacuous.
    // The layer-0 assertion above is the discriminating one (verified RED by
    // re-introducing the early return).
}

/// FIND-1127: re-adding an unchanged payload is not a graph event. Pins the
/// idempotence of the re-link decision: every node's lists stay identical.
#[test]
fn re_adding_the_same_vector_keeps_the_graph_untouched() {
    let dims = 8;
    let index = CPIndex::new_with_config(HnswConfig {
        m: 8,
        m_max0: 16,
        ef_construction: 32,
        ef_search: 16,
        ml: 1.0 / (8_f64).ln(),
        distance_metric: DistanceMetric::Cosine,
        flat_threshold: None,
        index_type: IndexType::Hnsw,
        auto_tune: false,
    });
    let vectors: Vec<Vec<f32>> = (0u128..40)
        .map(|id| {
            (0..dims)
                .map(|d| ((id as usize * 8 + d) as f32).sin())
                .collect()
        })
        .collect();
    for (id, v) in vectors.iter().enumerate() {
        index
            .add(
                id as u128,
                FilterBitset::all_set(),
                VectorRepresentations::Full(v.clone()),
                0,
            )
            .expect("test insert");
    }

    let snapshot = |index: &CPIndex| -> Vec<(u128, Vec<Vec<u128>>)> {
        let mut out: Vec<(u128, Vec<Vec<u128>>)> = index
            .nodes
            .iter()
            .map(|r| {
                (
                    *r.key(),
                    r.value()
                        .neighbor_lists
                        .iter()
                        .map(|l| l.to_vec())
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        out.sort_unstable_by_key(|(id, _)| *id);
        out
    };
    let before = snapshot(&index);

    for (id, v) in vectors.iter().enumerate() {
        index
            .add(
                id as u128,
                FilterBitset::all_set(),
                VectorRepresentations::Full(v.clone()),
                0,
            )
            .expect("test re-add");
    }
    assert_eq!(
        before,
        snapshot(&index),
        "an unchanged vector re-linked the graph"
    );
}

fn brute_force_search(query: &[f32], all_vectors: &[(u64, Vec<f32>)], top_k: usize) -> Vec<u64> {
    let mut distances = Vec::with_capacity(all_vectors.len());
    let query_vector = VectorRepresentations::Full(query.to_vec());
    for (id, vec) in all_vectors {
        let node_vec = VectorRepresentations::Full(vec.clone());
        let sim = query_vector.cosine_similarity(&node_vec).unwrap_or(0.0);
        distances.push((*id, sim));
    }
    distances.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    distances.truncate(top_k);
    distances.into_iter().map(|(id, _)| id).collect()
}

#[test]
fn recall_certification_runner() {
    let mut harness = VantaHarness::new("RECALL CERTIFICATION");

    harness.execute("Recall@10 Calibration", || {
        let node_count = 5000;
        let query_count = 100;
        let dims = 64;
        let top_k = 10;
        TerminalReporter::sub_step(&format!(
            "Generating dataset (N={}, D={})...",
            node_count, dims
        ));
        let raw_vectors = generate_random_vectors(node_count, dims);
        let query_vectors = generate_random_vectors(query_count, dims);
        let dataset: Vec<(u64, Vec<f32>)> = raw_vectors
            .into_iter()
            .enumerate()
            .map(|(i, v)| (i as u64, v))
            .collect();

        let config = recall_config();
        let index = CPIndex::new_with_config(config);

        let pb = TerminalReporter::create_progress(node_count as u64, "Building Index");
        for (id, vec) in &dataset {
            index
                .add(
                    (*id).into(),
                    FilterBitset::all_set(),
                    VectorRepresentations::Full(vec.clone()),
                    0,
                )
                .expect("test insert");
            pb.inc(1);
        }
        pb.finish_and_clear();

        let mut total_recall = 0.0;
        let mut latencies_us = Vec::with_capacity(query_count);
        let pb_query = TerminalReporter::create_progress(query_count as u64, "Computing Recall");
        for query in &query_vectors {
            let true_neighbors = brute_force_search(query, &dataset, top_k);
            let t_start = Instant::now();
            let hnsw_results =
                index.search_nearest(query, None, None, &vantadb::node::ALL_BITSET, top_k, None);
            latencies_us.push(t_start.elapsed().as_micros() as u64);
            let hnsw_neighbor_ids: Vec<u128> = hnsw_results.into_iter().map(|(id, _)| id).collect();
            let intersection = true_neighbors
                .iter()
                .filter(|&id| hnsw_neighbor_ids.contains(&(*id as u128)))
                .count();
            total_recall += intersection as f64 / top_k as f64;
            pb_query.inc(1);
        }
        pb_query.finish_and_clear();

        let mean_recall = total_recall / query_count as f64;
        latencies_us.sort_unstable();
        let _p50 = latencies_us[query_count / 2];
        let p95 = latencies_us[(query_count as f64 * 0.95) as usize];
        let avg_us = latencies_us.iter().sum::<u64>() as f64 / query_count as f64;

        println!("\n  {}", style("SEARCH RESULTS").bold().underlined());
        println!("  {} Recall:   {:.4}", style("📊").cyan(), mean_recall);
        println!("  {} Avg Lat:  {:.2} µs", style("🔹").blue(), avg_us);
        println!("  {} p95 Lat:  {} µs", style("🔸").yellow(), p95);
        println!(
            "  {} QPS:      {:.0}",
            style("⚡").green(),
            1_000_000.0 / avg_us
        );

        assert!(mean_recall >= 0.90, "Recall too low: {:.4}", mean_recall);
        TerminalReporter::success("Recall and Latency standards satisfied.");
    });
}
