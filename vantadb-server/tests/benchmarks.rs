// ponytail: blanket allow - unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]
//! Performance benchmarks for vantadb-server.
//!
//! These are NOT pass/fail tests — they measure latency and throughput
//! under load and print results for manual inspection or CI aggregation.
//! Run with: cargo test --features tls --test benchmarks -- --nocapture

#[path = "helpers/mod.rs"]
mod helpers;

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use vantadb_server::server::app;

// ─── Helpers ─────────────────────────────────────────────────────────────

struct BenchContext {
    base: String,
    _dir: tempfile::TempDir,
    _handle: tokio::task::JoinHandle<()>,
    counter: Arc<AtomicU64>,
}

async fn setup_bench(concurrency: usize) -> BenchContext {
    let (_dir, state) = helpers::build_server_state(Path::new("db"), None, concurrency);
    let router = app(state, 0);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{}", addr);

    let handle = tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .unwrap();
    });

    tokio::time::sleep(Duration::from_millis(200)).await;

    BenchContext {
        base,
        _dir,
        _handle: handle,
        counter: Arc::new(AtomicU64::new(1000)),
    }
}

fn next_id(counter: &AtomicU64) -> u64 {
    counter.fetch_add(1, Ordering::Relaxed)
}

fn make_insert_body(counter: &AtomicU64) -> String {
    let id = next_id(counter);
    format!(
        r#"{{"query":"INSERT NODE#{} TYPE Bench {{ value: \"benchmark\" }}"}}"#,
        id
    )
}

fn percentiles(mut d: Vec<f64>) -> (f64, f64, f64, f64, f64) {
    assert!(!d.is_empty(), "percentiles() needs at least one sample");
    d.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap());
    let len = d.len();
    let min = d[0];
    let max = d[len - 1];
    let p50 = d[(len as f64 * 0.50).floor() as usize];
    let p95 = d[(len as f64 * 0.95).floor() as usize];
    let p99 = d[(len as f64 * 0.99).floor() as usize];
    (min, max, p50, p95, p99)
}

fn print_separator() {
    println!("{}", "-".repeat(60));
}

// ─── Benchmarks ──────────────────────────────────────────────────────────

#[tokio::test]
async fn bench_latency_serial_inserts() {
    let ctx = setup_bench(100).await;
    let client = reqwest::Client::new();

    // Warmup
    for _ in 0..20 {
        let body = make_insert_body(&ctx.counter);
        client
            .post(format!("{}/api/v2/query", ctx.base))
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .unwrap();
    }

    // Measure 1000 serial INSERT latencies
    const N: usize = 1000;
    let mut latencies = Vec::with_capacity(N);
    for _ in 0..N {
        let body = make_insert_body(&ctx.counter);
        let start = Instant::now();
        let resp = client
            .post(format!("{}/api/v2/query", ctx.base))
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .unwrap();
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(resp.status(), 200);
        latencies.push(elapsed);
    }

    let (min, max, p50, p95, p99) = percentiles(latencies);
    print_separator();
    println!("  BENCH: Serial INSERT latency ({} requests)", N);
    print_separator();
    println!("  min:  {:.3} ms", min);
    println!("  p50:  {:.3} ms", p50);
    println!("  p95:  {:.3} ms", p95);
    println!("  p99:  {:.3} ms", p99);
    println!("  max:  {:.3} ms", max);
    println!();
}

#[tokio::test]
async fn bench_throughput_concurrent_inserts() {
    let ctx = setup_bench(100).await;
    let client = reqwest::Client::new();

    // Warmup
    for _ in 0..20 {
        let body = make_insert_body(&ctx.counter);
        client
            .post(format!("{}/api/v2/query", ctx.base))
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .unwrap();
    }

    const CONCURRENCY: usize = 32;
    const REQS_PER_TASK: usize = 32;
    const TOTAL: usize = CONCURRENCY * REQS_PER_TASK;

    let start = Instant::now();
    let mut handles = Vec::new();
    for _ in 0..CONCURRENCY {
        let c = client.clone();
        let url = format!("{}/api/v2/query", ctx.base);
        let counter = ctx.counter.clone();
        handles.push(tokio::spawn(async move {
            // Per-request latencies collected inside the task: the p99 is of
            // the requests themselves, not of the task wall-time.
            let mut latencies = Vec::with_capacity(REQS_PER_TASK);
            for _ in 0..REQS_PER_TASK {
                let body = make_insert_body(&counter);
                let req_start = Instant::now();
                let resp = c
                    .post(&url)
                    .header("content-type", "application/json")
                    .body(body)
                    .send()
                    .await
                    .unwrap();
                latencies.push(req_start.elapsed().as_secs_f64() * 1000.0);
                assert_eq!(resp.status(), 200);
            }
            latencies
        }));
    }
    let mut latencies = Vec::with_capacity(TOTAL);
    for h in handles {
        latencies.extend(h.await.unwrap());
    }
    let elapsed = start.elapsed().as_secs_f64();
    assert_eq!(latencies.len(), TOTAL, "one latency sample per request");

    let (min, max, p50, p95, p99) = percentiles(latencies);
    print_separator();
    println!(
        "  BENCH: Throughput ({} concurrent × {} req)",
        CONCURRENCY, REQS_PER_TASK
    );
    print_separator();
    println!("  total:     {} requests", TOTAL);
    println!("  elapsed:   {:.3} s", elapsed);
    println!("  throughput: {:.0} req/s", TOTAL as f64 / elapsed);
    println!(
        "  per-request latency (client-observed, {} samples):",
        TOTAL
    );
    println!("  min:  {:.3} ms", min);
    println!("  p50:  {:.3} ms", p50);
    println!("  p95:  {:.3} ms", p95);
    println!("  p99:  {:.3} ms", p99);
    println!("  max:  {:.3} ms", max);
    println!();
}

#[tokio::test]
async fn bench_throughput_health_endpoint() {
    let ctx = setup_bench(100).await;
    let client = reqwest::Client::new();

    // Warmup
    for _ in 0..10 {
        client
            .get(format!("{}/health", ctx.base))
            .send()
            .await
            .unwrap();
    }

    const CONCURRENCY: usize = 64;
    const REQS_PER_TASK: usize = 50;
    const TOTAL: usize = CONCURRENCY * REQS_PER_TASK;

    let start = Instant::now();
    let mut handles = Vec::new();
    for _ in 0..CONCURRENCY {
        let c = client.clone();
        let url = format!("{}/health", ctx.base);
        handles.push(tokio::spawn(async move {
            for _ in 0..REQS_PER_TASK {
                let resp = c.get(&url).send().await.unwrap();
                assert_eq!(resp.status(), 200);
            }
        }));
    }
    for h in handles {
        h.await.unwrap();
    }
    let elapsed = start.elapsed().as_secs_f64();

    print_separator();
    println!(
        "  BENCH: Health endpoint throughput ({} concurrent)",
        CONCURRENCY
    );
    print_separator();
    println!("  total:     {} requests", TOTAL);
    println!("  elapsed:   {:.3} s", elapsed);
    println!("  throughput: {:.0} req/s", TOTAL as f64 / elapsed);
    println!();
}

#[tokio::test]
async fn bench_latency_health_serial() {
    let ctx = setup_bench(100).await;
    let client = reqwest::Client::new();

    for _ in 0..20 {
        client
            .get(format!("{}/health", ctx.base))
            .send()
            .await
            .unwrap();
    }

    const N: usize = 2000;
    let mut latencies = Vec::with_capacity(N);
    for _ in 0..N {
        let start = Instant::now();
        let resp = client
            .get(format!("{}/health", ctx.base))
            .send()
            .await
            .unwrap();
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(resp.status(), 200);
        latencies.push(elapsed);
    }

    let (min, max, p50, p95, p99) = percentiles(latencies);
    print_separator();
    println!("  BENCH: Health serial latency ({} requests)", N);
    print_separator();
    println!("  min:  {:.3} ms", min);
    println!("  p50:  {:.3} ms", p50);
    println!("  p95:  {:.3} ms", p95);
    println!("  p99:  {:.3} ms", p99);
    println!("  max:  {:.3} ms", max);
    println!();
}

#[tokio::test]
async fn bench_latency_with_auth() {
    let (_dir, state) = helpers::build_server_state(Path::new("db"), Some("bench-key"), 100);
    let router = app(state, 0);

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{}", addr);

    let _handle = tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .unwrap();
    });
    tokio::time::sleep(Duration::from_millis(200)).await;

    let client = reqwest::Client::new();
    let counter = Arc::new(AtomicU64::new(2000));

    // Warmup
    for _ in 0..20 {
        let body = make_insert_body(&counter);
        client
            .post(format!("{}/api/v2/query", base))
            .header("content-type", "application/json")
            .header("Authorization", "Bearer bench-key")
            .body(body)
            .send()
            .await
            .unwrap();
    }

    const N: usize = 500;
    let mut latencies = Vec::with_capacity(N);
    for _ in 0..N {
        let body = make_insert_body(&counter);
        let start = Instant::now();
        let resp = client
            .post(format!("{}/api/v2/query", base))
            .header("content-type", "application/json")
            .header("Authorization", "Bearer bench-key")
            .body(body)
            .send()
            .await
            .unwrap();
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(resp.status(), 200);
        latencies.push(elapsed);
    }

    let (min, max, p50, p95, p99) = percentiles(latencies);
    print_separator();
    println!("  BENCH: Auth middleware latency ({} requests)", N);
    print_separator();
    println!("  min:  {:.3} ms", min);
    println!("  p50:  {:.3} ms", p50);
    println!("  p95:  {:.3} ms", p95);
    println!("  p99:  {:.3} ms", p99);
    println!("  max:  {:.3} ms", max);
    println!();
}
