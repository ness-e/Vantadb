// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! Storage point-lookup & Bloom-filter negative-lookup benchmark.
//!
//! Status (U-141 / FIND-666):
//! - Already updated by `FIND-666` to sample 1,024 Zipf-like hot/cold keys
//!   (instead of a single fixed key) across `100_000` nodes (`1_000_000` with
//!   `STRESS_LEVEL=ULTRA`).
//! - Scope limitation: **read-only and single-threaded** (no concurrent
//!   writers or mixed R/W load). For mixed 1-writer / T-reader concurrency,
//!   use `benches/bench_concurrent.rs`.

use criterion::{criterion_group, criterion_main, Criterion};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::env;
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tempfile::tempdir;
use tokio::runtime::Runtime;
use vantadb::node::UnifiedNode;
use vantadb::storage::StorageEngine;

mod common;

/// Zipf-like key over `1..=n`: a cubic skew of a uniform draw concentrates
/// mass on low ids (the hot/cold pattern real workloads have), instead of a
/// single fixed key that only ever exercises one node.
/// ponytail: cubic inverse-CDF → density ∝ k^(-2/3) (Zipf exponent s≈2/3, not
/// s≈1.2); upgrade to a rejection sampler if a heavier skew matters for the
/// reported numbers.
fn zipf_key(rng: &mut StdRng, n: u128) -> u128 {
    let u: f64 = rng.random();
    ((n as f64 * u.powi(3)).ceil() as u128).clamp(1, n)
}

fn run_stress_test(c: &mut Criterion) {
    let dir = tempdir().unwrap();
    let db_path = dir.path().to_str().unwrap();

    // Abrir motor con BlockCache (2GB) y Bloom Filter (10 bit/key)
    let storage = Arc::new(StorageEngine::open(db_path).unwrap());
    let rt = Runtime::new().unwrap();

    let is_ultra = env::var("STRESS_LEVEL").unwrap_or_default() == "ULTRA";
    let num_nodes = if is_ultra { 1_000_000 } else { 100_000 };

    println!(
        "💉 Inyectando {} nodos... (Stress Level: {})",
        num_nodes,
        if is_ultra { "ULTRA" } else { "NORMAL" }
    );

    // Inyección Preparatoria
    for i in 1..=num_nodes {
        let node = UnifiedNode::new(i);
        storage.insert(&node).unwrap();
    }
    println!("✅ Inyección finalizada.");

    let mut group = c.benchmark_group("The Memory Abyss");
    common::apply_fixed_profile(&mut group);
    group.sample_size(10);

    group.bench_function("Point Lookup Valido", |b: &mut criterion::Bencher| {
        // Mixed hot/cold key set (Zipf skew), not one fixed id.
        let mut rng = StdRng::seed_from_u64(42);
        let lookup_keys: Vec<u128> = (0..1024)
            .map(|_| zipf_key(&mut rng, num_nodes as u128))
            .collect();
        let idx = AtomicUsize::new(0);
        b.to_async(&rt).iter(|| async {
            let key = lookup_keys[idx.fetch_add(1, Ordering::Relaxed) % lookup_keys.len()];
            let _ = black_box(storage.get(key).unwrap());
        });
    });

    group.bench_function(
        "Point Lookup Spurious (Bloom Filter Reject)",
        |b: &mut criterion::Bencher| {
            b.to_async(&rt).iter(|| async {
                // Nodo que seguro NO existe. El Bloom Filter rechaza el I/O disk fetch al instante.
                let _ = black_box(storage.get(num_nodes + 9999).unwrap());
            });
        },
    );

    group.finish();
}

criterion_group!(benches, run_stress_test);
criterion_main!(benches);
