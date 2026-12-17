// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Benchmark: Incremental vs Rebuild Insert Performance
//!
//! Measures the performance difference between the old rebuild behavior and the
//! new incremental insert behavior for various batch sizes (10 — 2000).
//!
//! Three scenarios per batch size:
//!   - **Rebuild**:   `InsertMode::Rebuild` + explicit `rebuild_vector_index()`
//!   - **Auto**:      `InsertMode::Auto` (default threshold 1000)
//!   - **Incremental**: `InsertMode::Incremental` (explicit per-node HNSW insert)

use criterion::{criterion_group, criterion_main, Criterion};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::hint::black_box;
use std::time::{Duration, Instant};
use vantadb::config::Config;
use vantadb::node::{FilterBitset, UnifiedNode};
use vantadb::storage::{BackendKind, BatchInsertOptions, InsertMode, StorageEngine};

// ─── Constants ───────────────────────────────────────────────────────

const DIM: usize = 768;
const BATCH_SIZES: &[usize] = &[10, 50, 100, 500, 1000, 2000];
const SAMPLE_SIZE: usize = 10;

// ─── Helpers ─────────────────────────────────────────────────────────

fn make_engine() -> StorageEngine {
    StorageEngine::open_with_config(
        ":memory:",
        Some(Config {
            backend_kind: BackendKind::InMemory,
            ..Default::default()
        }),
    )
    .expect("in-memory engine")
}

fn generate_vectors(count: usize, dim: usize) -> Vec<Vec<f32>> {
    generate_vectors_seeded(count, dim, 42)
}

fn generate_vectors_seeded(count: usize, dim: usize, seed: u64) -> Vec<Vec<f32>> {
    let mut rng = StdRng::seed_from_u64(seed);
    (0..count)
        .map(|_| (0..dim).map(|_| rng.random::<f32>()).collect())
        .collect()
}

fn make_nodes(count: usize, dim: usize) -> Vec<UnifiedNode> {
    let vectors = generate_vectors(count, dim);
    vectors
        .into_iter()
        .enumerate()
        .map(|(i, v)| {
            let mut node = UnifiedNode::new(i as u128);
            node.vector = vantadb::node::VectorRepresentations::Full(v);
            node
        })
        .collect()
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

/// Recall@10 against EXACT ground truth.
///
/// `stored` is the indexed corpus (the vectors that were inserted) and
/// `queries` are HELD-OUT vectors that were never inserted. The caller builds
/// both ONCE: the old version regenerated every stored vector per query
/// (O(n²·dim)) and queried with the training vectors themselves, which made the
/// number a self-lookup, not recall.
///
/// Note: with the default `flat_threshold` the engine scans exactly for these
/// small corpora, so this is an insert-integrity check (it catches vectors lost
/// by the incremental path), not a measure of HNSW graph quality.
fn recall_at_10(engine: &StorageEngine, stored: &[Vec<f32>], queries: &[Vec<f32>]) -> f64 {
    let mask = FilterBitset::new(); // empty mask = match everything
    let idx = engine.vec_index();
    let k = 10usize;
    let mut recall_sum = 0.0;
    for q in queries {
        let mut scored: Vec<(usize, f32)> = stored
            .iter()
            .enumerate()
            .map(|(i, v)| (i, cosine(q, v)))
            .collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let truth: std::collections::HashSet<usize> =
            scored.into_iter().take(k).map(|(i, _)| i).collect();
        let results = idx.search_nearest(
            black_box(q),
            None,
            None,
            black_box(&mask),
            black_box(k),
            None,
        );
        let hits = results
            .iter()
            .filter(|(id, _)| truth.contains(&(*id as usize)))
            .count();
        recall_sum += hits as f64 / k as f64;
    }
    if queries.is_empty() {
        0.0
    } else {
        recall_sum / queries.len() as f64
    }
}

// ─── Benchmark function ─────────────────────────────────────────────

fn bench_incremental(c: &mut Criterion) {
    let mut group = c.benchmark_group("incremental_bench");
    group.sample_size(SAMPLE_SIZE);
    group.measurement_time(Duration::from_secs(30));

    for &batch_size in BATCH_SIZES {
        // ── Rebuild path (old behaviour) ──────────────────────────
        group.bench_function(format!("rebuild_{}", batch_size), |b| {
            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    let engine = make_engine();
                    let nodes = make_nodes(batch_size, DIM);
                    let opts = BatchInsertOptions {
                        skip_existing_check: true,
                        skip_wal: true,
                        insert_mode: InsertMode::Rebuild,
                        ..Default::default()
                    };
                    let start = Instant::now();
                    engine
                        .batch_insert_with_opts(black_box(&nodes), black_box(opts))
                        .expect("batch_insert_with_opts (Rebuild)");
                    engine.rebuild_vector_index().expect("rebuild_vector_index");
                    total += start.elapsed();
                }
                total
            })
        });

        // ── Auto path (new default behaviour) ─────────────────────
        group.bench_function(format!("auto_{}", batch_size), |b| {
            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    let engine = make_engine();
                    let nodes = make_nodes(batch_size, DIM);
                    let opts = BatchInsertOptions {
                        skip_existing_check: true,
                        skip_wal: true,
                        insert_mode: InsertMode::Auto,
                        ..Default::default()
                    };
                    let start = Instant::now();
                    engine
                        .batch_insert_with_opts(black_box(&nodes), black_box(opts))
                        .expect("batch_insert_with_opts (Auto)");
                    total += start.elapsed();
                }
                total
            })
        });

        // ── Incremental path (explicit) ───────────────────────────
        group.bench_function(format!("incremental_{}", batch_size), |b| {
            b.iter_custom(|iters| {
                let mut total = Duration::ZERO;
                for _ in 0..iters {
                    let engine = make_engine();
                    let nodes = make_nodes(batch_size, DIM);
                    let opts = BatchInsertOptions {
                        skip_existing_check: true,
                        skip_wal: true,
                        insert_mode: InsertMode::Incremental,
                        ..Default::default()
                    };
                    let start = Instant::now();
                    engine
                        .batch_insert_with_opts(black_box(&nodes), black_box(opts))
                        .expect("batch_insert_with_opts (Incremental)");
                    total += start.elapsed();
                }
                total
            })
        });
    }

    group.finish();

    // ─── Recall quality (run once, not per iteration) ─────────────
    println!();
    println!("═════════════════════════════════════════════════════════");
    println!("  Recall@10 Quality Check (dim={})", DIM);
    println!("═════════════════════════════════════════════════════════");
    for &batch_size in &[50, 500, 2000] {
        let nodes = make_nodes(batch_size, DIM);
        // Held-out queries (seed != corpus seed) and the stored corpus built ONCE.
        let stored = generate_vectors(batch_size, DIM);
        let held_out = generate_vectors_seeded(batch_size.min(100), DIM, 1234);

        // Incremental recall
        let engine_inc = make_engine();
        engine_inc
            .batch_insert_with_opts(
                &nodes,
                BatchInsertOptions {
                    skip_existing_check: true,
                    skip_wal: true,
                    insert_mode: InsertMode::Incremental,
                    ..Default::default()
                },
            )
            .expect("incremental insert");
        let recall_inc = recall_at_10(&engine_inc, &stored, &held_out);

        // Rebuild recall
        let engine_rebuild = make_engine();
        engine_rebuild
            .batch_insert_with_opts(
                &nodes,
                BatchInsertOptions {
                    skip_existing_check: true,
                    skip_wal: true,
                    insert_mode: InsertMode::Rebuild,
                    ..Default::default()
                },
            )
            .expect("rebuild insert");
        engine_rebuild.rebuild_vector_index().expect("rebuild");
        let recall_rebuild = recall_at_10(&engine_rebuild, &stored, &held_out);

        println!(
            "  batch_size={:5}  Incremental recall@10={:.3}  Rebuild recall@10={:.3}  parity={:.1}%",
            batch_size,
            recall_inc,
            recall_rebuild,
            if recall_rebuild > 0.0 {
                (recall_inc / recall_rebuild) * 100.0
            } else {
                0.0
            }
        );
    }
    println!("═════════════════════════════════════════════════════════");
}

// ─── Criterion harness ──────────────────────────────────────────────

criterion_group!(benches, bench_incremental);
criterion_main!(benches);
