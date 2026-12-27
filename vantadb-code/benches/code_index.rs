// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! Code-indexer benchmark (FIND-1080).
//!
//! Mide el coste del indexador de código sobre un árbol SINTÉTICO determinista
//! (no `src/sdk`, que cambia con el repo y rompería la reproducibilidad):
//!
//! | Caso | Qué mide |
//! |---|---|
//! | `first_pass_100_files` | indexar 100 archivos (50 Rust, 25 TS, 25 Python) en un namespace vacío |
//! | `reindex_unchanged_100_files` | segunda pasada sin cambios (skip por hash + reconcile no-op) |
//!
//! Formato: criterio estima cada caso; la mediana y p95/p99 por pasada se
//! imprimen a stdout al terminar (5 repeticiones extra, no las de criterion).
//!
//! Run: `cargo bench -p vantadb-code --bench code_index`

use criterion::{criterion_group, criterion_main, Criterion};
use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};
use vantadb::config::Config;
use vantadb::sdk::Embedded;
use vantadb_code::index_repo;

/// Archivos del árbol sintético (50 Rust, 25 TS, 25 Python).
const FILES: usize = 100;
/// Repeticiones de la medición manual de percentiles.
const REPS: usize = 5;

fn rust_source(i: usize) -> String {
    let mut s = String::from("// generated\n");
    for j in 0..8 {
        s.push_str(&format!(
            "pub struct S{i}x{j} {{ pub a: u32, pub b: String }}\n\nimpl S{i}x{j} {{\n    pub fn method_{j}(&self, x: u32) -> u32 {{\n        let y = x * {j} + {i};\n        y\n    }}\n}}\n\npub fn free_{j}(v: &[u32]) -> usize {{\n    v.iter().filter(|n| **n > {j}).count()\n}}\n\n"
        ));
    }
    s
}

fn ts_source(i: usize) -> String {
    let mut s = String::from("// generated\n");
    for j in 0..8 {
        s.push_str(&format!(
            "export interface I{i}x{j} {{ a: number; b: string }}\n\nexport class C{i}x{j} {{\n  method_{j}(x: number): number {{\n    return x * {j} + {i};\n  }}\n}}\n\nexport function f_{j}(v: number[]): number {{\n  return v.filter((n) => n > {j}).length;\n}}\n\n"
        ));
    }
    s
}

fn py_source(i: usize) -> String {
    let mut s = String::from("# generated\n");
    for j in 0..8 {
        s.push_str(&format!(
            "class P{i}x{j}:\n    def method_{j}(self, x: int) -> int:\n        return x * {j} + {i}\n\n\ndef free_{j}(v: list[int]) -> int:\n    return len([n for n in v if n > {j}])\n\n"
        ));
    }
    s
}

/// Write the deterministic tree once; returns the number of files written.
fn write_tree(root: &Path) -> usize {
    let mut n = 0;
    for i in 0..FILES {
        let (name, body) = match i % 4 {
            0 | 1 => (format!("src/r{i}.rs"), rust_source(i)),
            2 => (format!("web/t{i}.ts"), ts_source(i)),
            _ => (format!("py/p{i}.py"), py_source(i)),
        };
        let path = root.join(&name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, body).unwrap();
        n += 1;
    }
    n
}

fn percentiles(mut samples: Vec<Duration>) -> (Duration, Duration, Duration) {
    samples.sort();
    let at = |q: f64| samples[((samples.len() - 1) as f64 * q).round() as usize];
    (at(0.5), at(0.95), at(0.99))
}

fn report(name: &str, mut run: impl FnMut() -> Duration) {
    let samples: Vec<Duration> = (0..REPS).map(|_| run()).collect();
    let (p50, p95, p99) = percentiles(samples);
    println!("code_index/{name} ({FILES} files): p50={p50:?} p95={p95:?} p99={p99:?}");
}

fn bench_code_index(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    let files = write_tree(dir.path());
    assert_eq!(files, FILES);

    let mut group = c.benchmark_group("code_index");
    group.sample_size(10);

    let open = || Embedded::open_with_config(Config::in_memory()).expect("open in-memory db");

    group.bench_function("first_pass_100_files", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            for _ in 0..iters {
                let db = open();
                let t = Instant::now();
                let rep = index_repo(&db, "bench", dir.path(), 2000).expect("index");
                total += t.elapsed();
                black_box(rep);
            }
            total
        })
    });

    group.bench_function("reindex_unchanged_100_files", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            for _ in 0..iters {
                let db = open();
                index_repo(&db, "bench", dir.path(), 2000).expect("warm index");
                let t = Instant::now();
                let rep = index_repo(&db, "bench", dir.path(), 2000).expect("reindex");
                total += t.elapsed();
                black_box(rep);
            }
            total
        })
    });

    group.finish();

    // Percentiles por pasada (mediana/p95/p99 de REPS corridas completas).
    report("first_pass", || {
        let db = open();
        let t = Instant::now();
        black_box(index_repo(&db, "bench", dir.path(), 2000).expect("index"));
        t.elapsed()
    });
    report("reindex_unchanged", || {
        let db = open();
        index_repo(&db, "bench", dir.path(), 2000).expect("warm");
        let t = Instant::now();
        black_box(index_repo(&db, "bench", dir.path(), 2000).expect("reindex"));
        t.elapsed()
    });
}

criterion_group!(benches, bench_code_index);
criterion_main!(benches);
