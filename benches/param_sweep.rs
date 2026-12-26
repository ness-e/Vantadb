// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! A4+A3: Parametric HNSW sweep over real datasets (sift-128).
//!
//! Loads pre-downloaded datasets from `data/benchmark/{name}/` (see
//! scripts/download_ground_truth.py). Default: single canonical build
//! (M=16, efC=100) with an ef_search sweep → the industry-standard
//! recall-QPS tradeoff curve. Recall is computed once per cell (untimed);
//! Criterion tracks search latency per cell (estimates.json feeds
//! bench_regression.py).
//!
//! Full 5×4×6 grid: PARAM_SWEEP_FULL=1 (nightly-scale cost, not for light CI).
//!
//! Run: cargo bench --bench param_sweep

use criterion::{criterion_group, criterion_main, Criterion};
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;
use vantadb::index::{auto_tune::AutoTune, CPIndex, HnswConfig, IndexType, VectorRepresentations};
use vantadb::node::{DistanceMetric, FilterBitset};

mod common;

// ── Sweep ranges ──────────────────────────────────────────────────────

// Default (fast): canonical build, ef_search curve only.
const EF_S_VALUES: &[usize] = &[10, 20, 50, 100, 200, 400];
// Full grid (PARAM_SWEEP_FULL=1): 5×4 builds × 6 efS cells.
const M_VALUES: &[usize] = &[8, 12, 16, 24, 32];
const EF_C_VALUES: &[usize] = &[50, 100, 200, 400];

// ── Data loading ──────────────────────────────────────────────────────

fn try_load_f32(path: &Path) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("missing {} ({e})", path.display()))?;
    if bytes.len() % 4 != 0 {
        return Err(format!(
            "invalid f32 byte length ({}) in {}",
            bytes.len(),
            path.display()
        ));
    }
    let mut v = Vec::with_capacity(bytes.len() / 4);
    for chunk in bytes.chunks_exact(4) {
        v.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok(v)
}

struct Dataset {
    train: Vec<f32>,
    test: Vec<f32>,
    dims: usize,
    n_train: usize,
    n_queries: usize,
    k: usize,
    metric: DistanceMetric,
    /// Brute-force ground truth computed at load time: [n_queries][k] of train indices
    ground_truth: Vec<Vec<u128>>,
}

fn try_load_dataset(name: &str) -> Result<Dataset, String> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/benchmark")
        .join(name);
    let meta_path = base.join("meta.json");
    let meta_s = std::fs::read_to_string(&meta_path)
        .map_err(|e| format!("missing dataset metadata {} ({e})", meta_path.display()))?;

    let dims = json_int(&meta_s, "\"dims\"");
    let n_train = json_int(&meta_s, "\"n_train\"");
    let n_queries = json_int(&meta_s, "\"n_test\"");
    let k = json_int(&meta_s, "\"k_ground_truth\"");
    let metric_str = json_str(&meta_s, "\"metric\"");
    let metric = match metric_str {
        "euclidean" => DistanceMetric::Euclidean,
        "angular" | "cosine" => DistanceMetric::Cosine,
        _ => {
            return Err(format!(
                "unknown metric '{metric_str}' in {}",
                meta_path.display()
            ))
        }
    };

    let train = try_load_f32(&base.join("train.f32"))?;
    let test = try_load_f32(&base.join("test.f32"))?;

    // Compute ground truth via brute-force exact search
    println!("  Computing brute-force ground truth for {name} ({n_train}×{dims})...");
    let t0 = Instant::now();
    let ground_truth = compute_brute_force_gt(&train, &test, n_train, n_queries, dims, k, metric);
    println!(
        "  Ground truth computed in {:.1}s",
        t0.elapsed().as_secs_f64()
    );

    Ok(Dataset {
        train,
        test,
        dims,
        n_train,
        n_queries,
        k,
        metric,
        ground_truth,
    })
}

fn compute_brute_force_gt(
    train: &[f32],
    test: &[f32],
    n_train: usize,
    n_queries: usize,
    dims: usize,
    k: usize,
    metric: DistanceMetric,
) -> Vec<Vec<u128>> {
    let mut gt = Vec::with_capacity(n_queries);
    for q_idx in 0..n_queries {
        let q = &test[q_idx * dims..(q_idx + 1) * dims];
        let mut scores: Vec<(f32, u128)> = (0..n_train)
            .map(|i| {
                let v = &train[i * dims..(i + 1) * dims];
                let d = match metric {
                    DistanceMetric::Euclidean => -euclidean_sq(q, v),
                    DistanceMetric::Cosine => cosine_sim(q, v),
                    DistanceMetric::SparseDot => {
                        unreachable!("SparseDot is not a dense recall metric")
                    }
                };
                (d, i as u128)
            })
            .collect();
        // Sort descending by score (highest similarity = closest)
        scores.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        gt.push(scores.into_iter().take(k).map(|(_, id)| id).collect());
    }
    gt
}

fn euclidean_sq(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

fn cosine_sim(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum();
    let nb: f32 = b.iter().map(|x| x * x).sum();
    dot / (na * nb).sqrt().max(f32::EPSILON)
}

// ── Minimal JSON helpers ──────────────────────────────────────────────

fn json_int(text: &str, key: &str) -> usize {
    let idx = text
        .find(key)
        .unwrap_or_else(|| panic!("missing key {key}"));
    let after = &text[idx + key.len()..];
    let start = after.find(|c: char| c.is_ascii_digit()).unwrap();
    let end = after[start..]
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after.len() - start);
    after[start..start + end].parse().unwrap()
}

fn json_str<'a>(text: &'a str, key: &'a str) -> &'a str {
    let idx = text.find(key).unwrap();
    let after = &text[idx + key.len()..];
    let after_colon = &after[after.find(':').unwrap() + 1..];
    let start = after_colon.find('"').unwrap() + 1;
    let end = after_colon[start..].find('"').unwrap();
    &after_colon[start..start + end]
}

// ── Recall computation ────────────────────────────────────────────────

fn recall_at_k(index: &CPIndex, ds: &Dataset) -> f64 {
    let mut hits = 0u64;
    for q_idx in 0..ds.n_queries {
        let query = &ds.test[q_idx * ds.dims..(q_idx + 1) * ds.dims];
        let result: Vec<u128> = index
            .search_nearest(
                black_box(query),
                None,
                None,
                &FilterBitset::all_set(),
                ds.k,
                None,
            )
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        for &t in &ds.ground_truth[q_idx] {
            if result.contains(&t) {
                hits += 1;
            }
        }
    }
    hits as f64 / (ds.n_queries * ds.k) as f64
}

// ── Build + bench one config ──────────────────────────────────────────

fn build_index(ds: &Dataset, m: usize, ef_c: usize) -> (CPIndex, f64) {
    let idx = CPIndex::new_with_config(HnswConfig {
        m,
        m_max0: m * 2,
        ef_construction: ef_c,
        ef_search: ef_c,
        ml: 1.0 / (m as f64).ln(),
        distance_metric: ds.metric,
        flat_threshold: None,
        index_type: IndexType::Hnsw,
        auto_tune: false,
    });
    let t0 = Instant::now();
    for i in 0..ds.n_train {
        let vec = &ds.train[i * ds.dims..(i + 1) * ds.dims];
        let _ = idx.add(
            i as u128,
            FilterBitset::all_set(),
            VectorRepresentations::Full(vec.to_vec()),
            0,
        );
    }
    let build_s = t0.elapsed().as_secs_f64();
    (idx, build_s)
}

fn bench_ef_curve(
    c: &mut Criterion,
    ds: &Dataset,
    name: &str,
    m: usize,
    ef_c: usize,
    ef_values: &[usize],
) -> Vec<String> {
    let (mut idx, build_s) = build_index(ds, m, ef_c);
    println!("  build M={m} efC={ef_c}: {build_s:.1}s");
    let mut group = c.benchmark_group(format!("param_sweep_{name}"));
    common::apply_fixed_profile(&mut group);
    let mut cells = Vec::new();
    for &ef_s in ef_values {
        AutoTune::set_ef(1); // bypass auto_tuner
        idx.config.ef_search = ef_s;
        let recall = recall_at_k(&idx, ds);
        println!("  M={m} efC={ef_c} efS={ef_s}: recall@10 = {recall:.4}");
        cells.push(format!(
            "{{\"m\":{m},\"ef_c\":{ef_c},\"ef_s\":{ef_s},\"build_s\":{build_s:.1},\"recall\":{recall:.4}}}"
        ));
        group.bench_function(format!("ef_search_{ef_s}"), |b| {
            b.iter(|| {
                for q_idx in 0..ds.n_queries {
                    let query = &ds.test[q_idx * ds.dims..(q_idx + 1) * ds.dims];
                    let _ = black_box(idx.search_nearest(
                        black_box(query),
                        None,
                        None,
                        &FilterBitset::all_set(),
                        ds.k,
                        None,
                    ));
                }
            });
        });
    }
    group.finish();
    cells
}

// ── Entry point ───────────────────────────────────────────────────────

fn bench_param_sweep(c: &mut Criterion) {
    let ds = match try_load_dataset("sift-128") {
        Ok(ds) => ds,
        Err(err) => {
            eprintln!(
                "[param_sweep] SKIPPED: {err}\n\
                 [param_sweep] To download sift-128 (meta.json, train.f32, test.f32), run:\n\
                 [param_sweep]   python scripts/download_ground_truth.py --datasets sift-128\n\
                 [param_sweep] For dataset-free synthetic HNSW/IVF benches, run:\n\
                 [param_sweep]   cargo bench -p vantadb --bench ivf_bench\n\
                 [param_sweep]   cargo bench -p vantadb --bench acorn_filtered_search"
            );
            return;
        }
    };
    println!(
        "\n  ── sift-128 (D={}, N={}, Nq={}) ──",
        ds.dims, ds.n_train, ds.n_queries
    );
    let mut all_cells: Vec<String> = Vec::new();
    if std::env::var("PARAM_SWEEP_FULL").as_deref() == Ok("1") {
        println!("  Full grid: M={M_VALUES:?}, efC={EF_C_VALUES:?}");
        for &m in M_VALUES {
            for &ef_c in EF_C_VALUES {
                all_cells.extend(bench_ef_curve(
                    c,
                    &ds,
                    &format!("m{m}_efc{ef_c}"),
                    m,
                    ef_c,
                    EF_S_VALUES,
                ));
            }
        }
    } else {
        println!("  Canonical build M=16 efC=100, efS curve (PARAM_SWEEP_FULL=1 for full grid)");
        all_cells.extend(bench_ef_curve(c, &ds, "canonical", 16, 100, EF_S_VALUES));
    }
    // Machine-readable curve for the dashboard (metricas/benchmarks/).
    common::write_metric_json(
        "recall_param_sweep.json",
        &format!(
            "{{\"dataset\":\"sift-128\",\"dims\":{},\"n_train\":{},\"n_queries\":{},\"k\":{},\"cells\":[{}]}}",
            ds.dims,
            ds.n_train,
            ds.n_queries,
            ds.k,
            all_cells.join(",")
        ),
    );
}

criterion_group!(benches, bench_param_sweep);
criterion_main!(benches);
