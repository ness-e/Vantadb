// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! Memory-governance write-path benchmark (proof-of-write §7, T8).
//!
//! Mide el coste de la gobernanza de escritura sobre la superficie de memoria
//! contra la línea base del engine crudo. Matriz §7.2 (6 casos), de los cuales
//! solo el primero está implementado: las filas gobernadas (`put_plain`,
//! `put_governed`, `put_certified`, `put_batch_1000`,
//! `put_instruction_quarantined`) dependen de la gobernanza que se cablea en
//! T3–T7 y **solo se miden después de T7** (spec §9.1): medirlas antes sería
//! medir un modo que no es el default.
//!
//! Formato por caso (spec §7.2): 5 repeticiones, mediana + p95/p99 de la
//! latencia por inserción, y el nº de trabajo registrado al final (para
//! detectar trabajo extra en el camino gobernado).
//!
//! Run: `cargo bench -p vantadb --bench memory_governance`

use criterion::measurement::WallTime;
use criterion::{criterion_group, criterion_main, BenchmarkGroup, Criterion, Throughput};
use std::hint::black_box;
use std::time::{Duration, Instant};
use vantadb::config::{Config, SyncMode};
use vantadb::node::{UnifiedNode, VectorRepresentations};
use vantadb::storage::{BackendKind, StorageEngine};

mod common;

/// Registros insertados por iteración (constante entre casos para que
/// `Throughput::Elements` sea comparable).
const RECORDS_PER_ITER: usize = 1_000;

/// Dimensión del vector determinista del payload (espeja un nodo GloVe-100).
const DIM: usize = 100;

/// Repeticiones por caso (spec §7.2: "5 repeticiones").
const SAMPLE_SIZE: usize = 5;

/// Percentil nearest-rank sobre latencias ordenadas (espeja `canonical_p99.rs`).
fn percentile(sorted: &[Duration], q: f64) -> Duration {
    let idx = ((sorted.len() as f64 - 1.0) * q).round() as usize;
    sorted[idx]
}

/// Nodo determinista (vector derivado del id, sin RNG/alloc en el hot path;
/// idéntico run-a-run, espeja `wal_throughput.rs`).
fn make_node(id: u128) -> UnifiedNode {
    let mut node = UnifiedNode::new(id);
    node.vector = VectorRepresentations::Full(
        (0..DIM)
            .map(|i| ((id.wrapping_add(i as u128) % 1000) as f32) / 1000.0 * 2.0 - 1.0)
            .collect(),
    );
    node
}

/// Abre un engine disk-backed (Fjall) en un tempdir fresco. Disk-backed a
/// propósito: el backend in-memory no tiene WAL y no ejercita el camino de
/// escritura crudo que este bench mide (espeja `batch_txn_overhead.rs`).
fn open_engine(dir: &std::path::Path) -> StorageEngine {
    StorageEngine::open_with_config(
        dir.to_str().expect("utf8 path"),
        Some(Config {
            backend_kind: BackendKind::Fjall,
            // fsync policy constante: el delta medido es el camino de escritura
            // (CPU/serialización), no el I/O.
            sync_mode: SyncMode::Never,
            ..Default::default()
        }),
    )
    .expect("disk engine")
}

/// Inserta `RECORDS_PER_ITER` nodos frescos; devuelve las latencias por
/// inserción y el contador de trabajo al final.
fn run_insert(dir: &std::path::Path) -> (Vec<Duration>, u64) {
    let engine = open_engine(dir);
    let mut latencies: Vec<Duration> = Vec::with_capacity(RECORDS_PER_ITER);
    for i in 0..RECORDS_PER_ITER {
        let node = make_node(i as u128);
        let start = Instant::now();
        engine.insert(black_box(&node)).expect("insert raw");
        latencies.push(start.elapsed());
    }
    // ponytail: el nº de frames WAL (`total_records_written`) es pub(crate) y no
    // se puede leer desde un bench; `total_nodes()` es el proxy público de
    // "trabajo hecho" (crece 1 por inserción fresca). T7 expone un accessor
    // público del WAL → sustituir esta línea y el campo `nodes` del output.
    let done = engine.total_nodes();
    (latencies, done)
}

/// §7.2 caso 1 — línea base del engine crudo (`StorageEngine::insert`), sin
/// gobernanza. Único caso registrado: las filas gobernadas no existen todavía.
fn engine_insert_raw(c: &mut Criterion) {
    let mut group: BenchmarkGroup<'_, WallTime> =
        c.benchmark_group("memory_governance/engine_insert_raw");
    common::apply_fixed_profile(&mut group);
    group.sample_size(SAMPLE_SIZE);
    group.throughput(Throughput::Elements(RECORDS_PER_ITER as u64));

    group.bench_function("insert", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            let mut last: (Vec<Duration>, u64) = (Vec::new(), 0);
            for _ in 0..iters {
                // tempdir fresco por iteración → el WAL se mide en frío y las
                // iteraciones son comparables (espeja `wal_throughput.rs`).
                let dir = tempfile::tempdir().expect("tempdir");
                let r = run_insert(dir.path());
                total += r.0.iter().sum::<Duration>();
                last = r;
            }
            // Histograma de la última iteración (stdout only; criterion tiene su
            // propia estimación): mediana + p95/p99 + trabajo registrado.
            if !last.0.is_empty() {
                let mut sorted = last.0.clone();
                sorted.sort_unstable();
                let p50 = percentile(&sorted, 0.50);
                let p95 = percentile(&sorted, 0.95);
                let p99 = percentile(&sorted, 0.99);
                println!(
                    "memory_governance/engine_insert_raw ({} inserts): p50={:?} p95={:?} p99={:?} nodes={}",
                    RECORDS_PER_ITER, p50, p95, p99, last.1
                );
            }
            total
        });
    });

    group.finish();
}

// ─── Casos gobernados (spec §7.2, filas 2–6) — NO registrados ──────────────
// Se miden solo después de T7 (audit required + strict activos); antes sería
// medir un modo que no es el default (spec §9.1).

/// §7.2 caso 2 — `put` con `strict=false`, audit off (comportamiento previo).
// TODO(T7): medir después de T7 (audit required). No registrado.
#[allow(dead_code)]
fn put_plain(_c: &mut Criterion) {}

/// §7.2 caso 3 — `put` con `strict=true`, audit `required` (default).
// TODO(T7): medir después de T7 (audit required). No registrado.
#[allow(dead_code)]
fn put_governed(_c: &mut Criterion) {}

/// §7.2 caso 4 — sha256 + recibo (`put_certified`).
// TODO(T7): medir después de T7 (audit required). No registrado.
#[allow(dead_code)]
fn put_certified(_c: &mut Criterion) {}

/// §7.2 caso 5 — lote gobernado de 1 000 (`put_batch_1000`).
// TODO(T7): medir después de T7 (audit required). No registrado.
#[allow(dead_code)]
fn put_batch_1000(_c: &mut Criterion) {}

/// §7.2 caso 6 — coste del camino `policy_match` (instrucción cuarentenada).
// TODO(T7): medir después de T7 (audit required). No registrado.
#[allow(dead_code)]
fn put_instruction_quarantined(_c: &mut Criterion) {}

criterion_group!(benches, engine_insert_raw);
criterion_main!(benches);
