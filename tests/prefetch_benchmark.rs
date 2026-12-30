// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
/// Benchmark comparing search performance with and without prefetch
/// on the current hardware. This helps determine if prefetch benefits
/// modern SSDs or if it's only useful for HDDs/slow storage.
///
/// The prefetch mode is latched in a process-global `OnceLock` on the first
/// open and read from the env when `Config` is built: an in-process A/B would
/// measure the same mode twice. The test therefore re-executes its own binary
/// once per arm (`PREFETCH_BENCH_ARM=on|off`) and compares the two child runs.
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::time::Instant;
use tempfile::TempDir;
use vantadb::sdk::{Embedded, MemoryInput, MemorySearchRequest};
use vantadb::DistanceMetric;

const ARM_ENV: &str = "PREFETCH_BENCH_ARM";
const ARM_MARKER: &str = "PREFETCH_ARM_MS";

fn insert_vectors(db: &Embedded, count: usize, dim: usize) {
    let mut rng = StdRng::seed_from_u64(42);
    for i in 0..count {
        let vec: Vec<f32> = (0..dim).map(|_| rng.random::<f32>()).collect();
        let mut input = MemoryInput::new("bench", i.to_string(), format!("doc {}", i));
        input.vector = Some(vec);
        db.put(input).unwrap();
    }
}

fn measure_search_latency(
    db: &Embedded,
    query: Vec<f32>,
    _dim: usize,
    iterations: usize,
    top_k: usize,
) -> f64 {
    // Warmup
    for _ in 0..10 {
        let request = MemorySearchRequest {
            namespace: "bench".to_string(),

            query_vector: query.clone(),
            filters: Default::default(),

            text_query: None,
            top_k,
            distance_metric: DistanceMetric::Cosine,
            explain: false,
            query_sparse: None,
            exclude_superseded: false,
            min_confidence: None,
            as_of_ms: None,
            valid_window: None,
            include_quarantined: false,
            search_profile: None,
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
        };
        let _ = db.search(request);
    }

    // Measure
    let start = Instant::now();
    for _ in 0..iterations {
        let request = MemorySearchRequest {
            namespace: "bench".to_string(),

            query_vector: query.clone(),
            filters: Default::default(),

            text_query: None,
            top_k,
            distance_metric: DistanceMetric::Cosine,
            explain: false,
            query_sparse: None,
            exclude_superseded: false,
            min_confidence: None,
            as_of_ms: None,
            valid_window: None,
            include_quarantined: false,
            search_profile: None,
            range: None,
            group_by: None,
            mmr: None,
            cursor: None,
        };
        let _ = db.search(request);
    }
    start.elapsed().as_secs_f64() / iterations as f64 * 1000.0
}

/// Set the prefetch env for one arm. MUST run before the first `open` in this
/// process: `PREFETCH_MODE` is a one-shot `OnceLock` (src/index/graph/prefetch.rs)
/// and the env is only read while building `Config`.
fn configure_arm_env(arm: &str) {
    match arm {
        "on" => {
            std::env::set_var("VANTADB_PREFETCH", "enabled");
            std::env::remove_var("VANTADB_DISABLE_PREFETCH");
        }
        "off" => {
            std::env::set_var("VANTADB_DISABLE_PREFETCH", "1");
            std::env::remove_var("VANTADB_PREFETCH");
        }
        other => panic!("unknown arm {other:?}"),
    }
}

/// One arm of the A/B, measured in this process (fresh DB, fresh mode).
fn run_arm(arm: &str) -> f64 {
    configure_arm_env(arm);

    let vector_count = 500;
    let vector_dim = 64;
    let query_iterations = 50;
    let top_k = 10;

    let mut rng = StdRng::seed_from_u64(42);
    let query: Vec<f32> = (0..vector_dim).map(|_| rng.random::<f32>()).collect();

    let dir = TempDir::new().unwrap();
    let db = Embedded::open(dir.path().to_str().unwrap()).unwrap();
    insert_vectors(&db, vector_count, vector_dim);
    measure_search_latency(&db, query, vector_dim, query_iterations, top_k)
}

#[test]
fn test_prefetch_impact_on_search_latency() {
    // Child mode: PREFETCH_BENCH_ARM is set -> measure one arm and print it.
    if let Ok(arm) = std::env::var(ARM_ENV) {
        let avg = run_arm(&arm);
        println!("{ARM_MARKER} {avg:.6}");
        return;
    }

    // Parent mode: re-exec this test binary once per arm (true A/B).
    let exe = std::env::current_exe().unwrap();
    let mut avgs = std::collections::HashMap::new();
    for arm in ["on", "off"] {
        let out = std::process::Command::new(&exe)
            .args([
                "test_prefetch_impact_on_search_latency",
                "--exact",
                "--nocapture",
            ])
            .env(ARM_ENV, arm)
            .output()
            .expect("re-exec the test binary for one arm");
        assert!(
            out.status.success(),
            "arm {arm} child failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        let avg = stdout
            .lines()
            .find_map(|line| line.strip_prefix(ARM_MARKER))
            .and_then(|v| v.trim().parse::<f64>().ok())
            .unwrap_or_else(|| panic!("arm {arm} produced no {ARM_MARKER} line:\n{stdout}"));
        avgs.insert(arm, avg);
    }

    let avg_prefetch_on = avgs["on"];
    let avg_prefetch_off = avgs["off"];
    let ratio = avg_prefetch_on / avg_prefetch_off;

    println!();
    println!("=== PREFETCH IMPACT REPORT (2 processes) ===");
    println!("Prefetch ON:  {:.3}ms", avg_prefetch_on);
    println!("Prefetch OFF: {:.3}ms", avg_prefetch_off);
    println!("Ratio (on/off): {:.3}x", ratio);
    if ratio < 0.95 {
        println!("→ Prefetch is BENEFICIAL on this hardware (faster with prefetch)");
    } else if ratio > 1.05 {
        println!("→ Prefetch is HARMFUL on this hardware (slower with prefetch)");
    } else {
        println!("→ Prefetch has NO SIGNIFICANT IMPACT on this hardware (within noise)");
    }
    println!("================================");
}
