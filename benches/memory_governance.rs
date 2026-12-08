// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! Memory-governance write-path benchmark (proof-of-write §7, T8).
//!
//! Mide el coste de la gobernanza de escritura sobre la superficie de memoria
//! contra la línea base del engine crudo. Matriz §7.2 (6 casos):
//!
//! | Caso | Qué mide |
//! |---|---|
//! | `engine_insert_raw` | Línea base del engine crudo (sin gobernanza) |
//! | `put_plain` | `put` con `strict=false`, audit no bloqueante |
//! | `put_governed` | `put` con `strict=true`, audit `required` |
//! | `put_certified` | sha256 + recibo (`attestation.rs`) |
//! | `put_batch_1000` | Lote gobernado de 1 000 |
//! | `put_instruction_quarantined` | Coste del camino `policy_match` |
//!
//! Formato por caso: mediana + p95/p99 de la latencia por inserción y el nº de
//! trabajo registrado al final (para detectar trabajo extra en el camino
//! gobernado). Ver [`Run::report`] y [`work_proxy`].
//!
//! Run: `cargo bench -p vantadb --bench memory_governance`

use criterion::measurement::WallTime;
use criterion::{criterion_group, criterion_main, BenchmarkGroup, Criterion, Throughput};
use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};
use vantadb::admission::{CONTENT_KIND_KEY, ORIGIN_KEY, QUARANTINE_REASON_POLICY_MATCH};
use vantadb::config::{Config, MemoryGovernanceAudit, MemoryGovernanceCfg, SyncMode};
use vantadb::node::{UnifiedNode, VectorRepresentations};
use vantadb::storage::{BackendKind, StorageEngine};
use vantadb::{Embedded, MemoryInput, Value};

mod common;

/// Registros insertados por iteración (constante entre casos para que
/// `Throughput::Elements` sea comparable).
const RECORDS_PER_ITER: usize = 1_000;

/// Dimensión del vector determinista del payload (espeja un nodo GloVe-100).
const DIM: usize = 100;

/// Namespace de los casos gobernados.
const NS: &str = "bench/memory_governance";

/// Muestras por caso.
///
/// La spec §7.2 pide 5 repeticiones, pero criterion 0.8 exige
/// `sample_size >= 10` (assert en `benchmark_group.rs`): 10 es el mínimo
/// expresable. La mediana + p95/p99 salen del histograma por operación
/// ([`Run::report`]), no de la estimación de criterion.
const SAMPLE_SIZE: usize = 10;

/// Percentil nearest-rank sobre latencias ordenadas (espeja `canonical_p99.rs`).
fn percentile(sorted: &[Duration], q: f64) -> Duration {
    let idx = ((sorted.len() as f64 - 1.0) * q).round() as usize;
    sorted[idx]
}

/// Vector determinista de `DIM` dimensiones derivado del id (sin RNG:
/// idéntico run-a-run, espeja `wal_throughput.rs`).
fn vector_for(id: u128) -> Vec<f32> {
    (0..DIM)
        .map(|i| ((id.wrapping_add(i as u128) % 1000) as f32) / 1000.0 * 2.0 - 1.0)
        .collect()
}

/// Nodo determinista (vector derivado del id, sin RNG/alloc en el hot path;
/// idéntico run-a-run, espeja `wal_throughput.rs`).
fn make_node(id: u128) -> UnifiedNode {
    let mut node = UnifiedNode::new(id);
    node.vector = VectorRepresentations::Full(vector_for(id));
    node
}

/// Abre un engine disk-backed (Fjall) en un tempdir fresco. Disk-backed a
/// propósito: el backend in-memory no tiene WAL y no ejercita el camino de
/// escritura crudo que este bench mide (espeja `batch_txn_overhead.rs`).
fn open_engine(dir: &Path) -> StorageEngine {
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
fn run_insert(dir: &Path) -> (Vec<Duration>, u64) {
    let engine = open_engine(dir);
    let mut latencies: Vec<Duration> = Vec::with_capacity(RECORDS_PER_ITER);
    for i in 0..RECORDS_PER_ITER {
        let node = make_node(i as u128);
        let start = Instant::now();
        engine.insert(black_box(&node)).expect("insert raw");
        latencies.push(start.elapsed());
    }
    // ponytail: el nº de frames WAL (`total_records_written`) es pub(crate) y no
    // se puede leer desde un bench; `IndexReader::total_nodes()` (vía
    // `StorageEngine::vec_index()`) es el proxy público de "trabajo hecho"
    // (crece 1 por inserción fresca). Cuando exista un accessor público del WAL
    // → sustituir esta línea y el campo `nodes` del output.
    let done = engine.vec_index().total_nodes();
    (latencies, done)
}

/// §7.2 caso 1 — línea base del engine crudo (`StorageEngine::insert`), sin
/// gobernanza.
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

// ─── Casos gobernados (spec §7.2, filas 2–6) ─────────────────────────────

/// Resultado de una iteración medida de un caso gobernado.
#[derive(Default)]
struct Run {
    /// Latencia por operación: una muestra por `put`/`put_certified`; en el
    /// lote, el coste por registro del único `put_batch`.
    latencies: Vec<Duration>,
    /// Tiempo total medido — lo que criterion usa para su estimación.
    total: Duration,
    /// Contador de trabajo al final de la iteración (ver [`work_proxy`]).
    work: u64,
}

impl Run {
    /// Imprime el histograma de la última iteración (stdout only; criterion
    /// tiene su propia estimación): mediana + p95/p99 + trabajo registrado.
    fn report(&self, label: &str) {
        if self.latencies.is_empty() {
            return;
        }
        let mut sorted = self.latencies.clone();
        sorted.sort_unstable();
        let p50 = percentile(&sorted, 0.50);
        let p95 = percentile(&sorted, 0.95);
        let p99 = percentile(&sorted, 0.99);
        println!(
            "memory_governance/{label} ({RECORDS_PER_ITER} records): p50={p50:?} p95={p95:?} p99={p99:?} nodes={}",
            self.work
        );
    }
}

/// Trabajo registrado al final de la iteración (spec §7.2: "el nº de frames WAL
/// al final, para detectar trabajo extra").
///
/// ponytail: el contador real (`WalCoordinator::total_records_written`) es
/// `pub(crate)`, igual que `StorageEngine::wal_coordinator()`, así que un bench
/// externo no puede leerlo. `IndexReader::total_nodes()` (público, vía
/// `StorageEngine::vec_index()`) es el proxy: crece con cada registro
/// persistido, pero NO ve frames WAL extra (Begin/Prepare/Commit de un lote ni
/// escrituras que no crean nodo) → detecta trabajo extra que persista nodos, no
/// audita el WAL. Cuando exista un accessor público del WAL, sustituir esta
/// función y el campo `nodes` del output.
fn work_proxy(db: &Embedded) -> u64 {
    db.engine_handle()
        .expect("engine handle")
        .vec_index()
        .total_nodes()
}

/// Abre un `Embedded` disk-backed con la política de gobernanza del caso en un
/// tempdir fresco. Mismo `sync_mode` que [`open_engine`]: el delta medido es el
/// camino de escritura (CPU/serialización), no el I/O.
fn open_governed(dir: &Path, governance: &MemoryGovernanceCfg) -> Embedded {
    Embedded::open_with_config(Config {
        storage_path: dir.to_string_lossy().into_owned(),
        backend_kind: BackendKind::Fjall,
        sync_mode: SyncMode::Never,
        memory_governance: governance.clone(),
        ..Default::default()
    })
    .expect("governed disk db")
}

/// Registro determinista para los casos gobernados: misma forma que
/// [`make_node`] (payload corto + vector de 100d) y clave única por operación
/// (un upsert mediría otro camino).
fn make_input(i: usize) -> MemoryInput {
    MemoryInput::new(NS, format!("k{i}"), format!("payload {i}")).with_vector(vector_for(i as u128))
}

/// `instruction` con origen no autorizado → el camino `policy_match` la
/// cuarentena (spec §7.2 caso 6). Es una escritura, no un rechazo.
fn make_instruction(i: usize) -> MemoryInput {
    let mut input = make_input(i);
    input.metadata.insert(
        CONTENT_KIND_KEY.to_string(),
        Value::String("instruction".to_string()),
    );
    input.metadata.insert(
        ORIGIN_KEY.to_string(),
        Value::String("untrusted:web".to_string()),
    );
    input
}

/// Una iteración de un caso de registro único: engine gobernado fresco,
/// `RECORDS_PER_ITER` operaciones medidas una a una.
fn run_single(dir: &Path, governance: &MemoryGovernanceCfg, op: impl Fn(&Embedded, usize)) -> Run {
    let db = open_governed(dir, governance);
    let mut run = Run::default();
    for i in 0..RECORDS_PER_ITER {
        let start = Instant::now();
        op(&db, i);
        let elapsed = start.elapsed();
        run.latencies.push(elapsed);
        run.total += elapsed;
    }
    run.work = work_proxy(&db);
    db.close().expect("close db");
    run
}

/// Una iteración del caso de lote: 1 000 registros en un único `put_batch`
/// gobernado (la muestra de latencia es el coste por registro del lote).
fn run_batch(dir: &Path, governance: &MemoryGovernanceCfg) -> Run {
    let db = open_governed(dir, governance);
    // Fuera de la región medida: construir el lote no es trabajo del engine.
    let inputs: Vec<MemoryInput> = (0..RECORDS_PER_ITER).map(make_input).collect();
    let start = Instant::now();
    db.put_batch(inputs).expect("put_batch");
    let elapsed = start.elapsed();
    let run = Run {
        latencies: vec![elapsed / RECORDS_PER_ITER as u32],
        total: elapsed,
        work: work_proxy(&db),
    };
    db.close().expect("close db");
    run
}

/// Registra un caso: `run` ejecuta una iteración completa (tempdir fresco
/// incluido) y devuelve lo medido.
fn bench_run(c: &mut Criterion, label: &str, mut run: impl FnMut(&Path) -> Run) {
    let mut group: BenchmarkGroup<'_, WallTime> =
        c.benchmark_group(format!("memory_governance/{label}"));
    common::apply_fixed_profile(&mut group);
    group.sample_size(SAMPLE_SIZE);
    group.throughput(Throughput::Elements(RECORDS_PER_ITER as u64));

    group.bench_function("records", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            let mut last: Option<Run> = None;
            for _ in 0..iters {
                // tempdir fresco por iteración → el WAL se mide en frío y las
                // iteraciones son comparables (espeja `wal_throughput.rs`).
                let dir = tempfile::tempdir().expect("tempdir");
                let r = run(dir.path());
                total += r.total;
                last = Some(r);
            }
            if let Some(r) = &last {
                r.report(label);
            }
            total
        });
    });

    group.finish();
}

/// §7.2 caso 2 — `put` con `strict=false` y audit no bloqueante (comportamiento
/// previo a la gobernanza estricta).
///
/// ponytail: `MemoryGovernanceAudit` no tiene variante `Off` (solo `Required` y
/// `BestEffort`), así que "audit off" se aproxima con `BestEffort`: el evento se
/// intenta registrar, pero un fallo del sink no bloquea la escritura. `strict`
/// es la otra válvula de escape (§9.1).
fn put_plain(c: &mut Criterion) {
    let governance = MemoryGovernanceCfg {
        strict: false,
        audit: MemoryGovernanceAudit::BestEffort,
        ..Default::default()
    };
    bench_run(c, "put_plain", |dir| {
        run_single(dir, &governance, |db, i| {
            db.put(make_input(i)).expect("put");
        })
    });
}

/// §7.2 caso 3 — `put` con la política por defecto: `strict=true`, audit
/// `required` (fail-closed).
fn put_governed(c: &mut Criterion) {
    let governance = MemoryGovernanceCfg::default();
    bench_run(c, "put_governed", |dir| {
        run_single(dir, &governance, |db, i| {
            db.put(make_input(i)).expect("put");
        })
    });
}

/// §7.2 caso 4 — escritura certificada: `put` + sha256 del contenido + recibo
/// (`attestation.rs`).
fn put_certified(c: &mut Criterion) {
    let governance = MemoryGovernanceCfg::default();
    bench_run(c, "put_certified", |dir| {
        run_single(dir, &governance, |db, i| {
            db.put_certified(make_input(i)).expect("put_certified");
        })
    });
}

/// §7.2 caso 5 — lote gobernado de 1 000 en un único `put_batch`.
fn put_batch_1000(c: &mut Criterion) {
    let governance = MemoryGovernanceCfg::default();
    bench_run(c, "put_batch_1000", |dir| run_batch(dir, &governance));
}

/// §7.2 caso 6 — coste del camino `policy_match`: `instruction` con origen no
/// autorizado → cuarentenada por `system:admission` (escritura, no rechazo).
fn put_instruction_quarantined(c: &mut Criterion) {
    let governance = MemoryGovernanceCfg::default();
    bench_run(c, "put_instruction_quarantined", |dir| {
        run_single(dir, &governance, |db, i| {
            let rec = db.put(make_instruction(i)).expect("quarantine is a write");
            // Una vez por iteración (fuera del ruido de ns): el caso mide el
            // camino `policy_match`, no un rechazo ni una escritura admitida.
            if i == 0 {
                assert_eq!(
                    rec.quarantine_reason.as_deref(),
                    Some(QUARANTINE_REASON_POLICY_MATCH),
                    "the instruction must take the policy_match quarantine path"
                );
            }
        })
    });
}

criterion_group!(
    benches,
    engine_insert_raw,
    put_plain,
    put_governed,
    put_certified,
    put_batch_1000,
    put_instruction_quarantined
);
criterion_main!(benches);
