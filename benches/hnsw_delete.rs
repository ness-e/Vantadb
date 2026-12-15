#![allow(clippy::expect_used, clippy::unwrap_used)]
//! FIND-1040: costo de borrar K nodos de un índice HNSW ya construido.
//!
//! Antes del fix, `HnswNeighborIndex::remove_node` barría TODAS las listas
//! (`lists.iter()` + `contains`) por cada delete → O(K·N·M). Con el índice
//! inverso el borrado es O(grado entrante · M), independiente de N.
//! La firma N=50k vs N=10k lo evidencia: antes el tiempo por delete crece
//! ~lineal con N; después debe quedarse plano.
//!
//! Alcance honesto: mide el path inherent `CPIndex::remove_node` (rebuild,
//! tests). El path del engine vía trait `IndexPort::remove_node`
//! (`port_impl.rs`) NO limpia el neighbor index — bypass preexistente
//! fuera del scope de FIND-1040, registrado como colateral en el task file.
//!
//! Run: cargo bench -p vantadb --bench hnsw_delete

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use vantadb::index::{CPIndex, FilterBitset, HnswConfig, VectorRepresentations};

const DIM: usize = 32;
const K_DELETES: u128 = 1_000;

fn build_index(n: u128) -> CPIndex {
    let config = HnswConfig {
        m: 16,
        m_max0: 32,
        ef_construction: 100,
        ef_search: 50,
        ml: 1.0 / (16_f64).ln(),
        distance_metric: vantadb::node::DistanceMetric::Cosine,
        flat_threshold: None,
        index_type: vantadb::index::IndexType::Hnsw,
        auto_tune: false,
    };
    let index = CPIndex::new_with_config(config);
    for id in 0..n {
        // Vector determinístico pseudo-random (LCG por componente).
        let mut state = (id as u64).wrapping_mul(6364136223846793005) | 1;
        let vec: Vec<f32> = (0..DIM)
            .map(|_| {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (((state >> 33) as u64) % 1000) as f32 / 1000.0
            })
            .collect();
        let _ = index.add(
            id,
            FilterBitset::all_set(),
            VectorRepresentations::Full(vec),
            0,
        );
    }
    index
}

fn bench_delete(c: &mut Criterion) {
    let mut group = c.benchmark_group("hnsw_delete_batch");
    group.sample_size(10);
    for n in [10_000_u128, 50_000] {
        group.bench_function(format!("delete_{K_DELETES}_of_{n}"), |b| {
            b.iter_batched(
                || build_index(n),
                |index| {
                    for id in 0..K_DELETES {
                        index.remove_node(id);
                    }
                    // A no-op remove_node would also look "flat": assert the
                    // scrub/promotion actually ran (entry point can never
                    // stay on a deleted id), and feed it to the optimizer.
                    let ep = index.get_entry_point();
                    assert!(ep.is_none_or(|e| e >= K_DELETES));
                    std::hint::black_box(ep);
                },
                BatchSize::SmallInput,
            );
        });
    }
    group.finish();
}

criterion_group!(benches, bench_delete);
criterion_main!(benches);
