// ponytail: blanket allow — unwraps with documented invariants; documented per-call.
#![allow(clippy::expect_used, clippy::unwrap_used)]

//! WAL throughput benchmark — closes critical gap (TBH-08 / TASK-08).
//!
//! Measures raw `WalWriter` throughput (ops/sec) + per-record latency p50/p95/p99
//! across a 2-axis sweep: **SyncMode** × **batch size**.
//!
//! Why this exists: `benches/incremental_bench.rs` uses `skip_wal: true` in 5
//! spots, so no existing bench actually exercises the WAL hot path. Without
//! this measurement, a WAL change could silently degrade ingest throughput
//! (Regla 9 — "No optimizar sin medir").
//!
//! Design (Ponytail: bench mínimo, mide lo que dice medir):
//! - 3 SyncMode × 4 batch sizes = 12 samples
//! - Constant 10_000 records per `iter` (so Throughput::Elements is comparable)
//! - `iter_custom` recreates the tempdir each iteration so fsync is measured
//!   cold (otherwise the 2nd iter would open an existing WAL with bytes already
//!   on disk and the numbers would not be comparable).
//! - Payload (tiny): `WalRecord::Insert(UnifiedNode::new(id))` (~24 B serialized)
//!   — the smallest real WAL write; kept verbatim as the baseline series.
//! - Payload (realistic): same + deterministic 100d `Full` vector (~424 B,
//!   mirrors a GloVe-100 node). One additive sample
//!   (`periodic/batch_100/realistic`) so serialization cost is measured
//!   without doubling the sweep or renaming the `/tiny`-less baseline labels.
//! - Latency histogram printed per sample (p50/p95/p99 in microseconds).
//!
//! **Encrypted variant (W7 of the encryption plan):** the same source runs
//! with and without the `encryption` feature; the only difference is the
//! compiled feature (and, with it, the key):
//! ```powershell
//! cargo bench -p vantadb --bench wal_throughput                     # plaintext
//! cargo bench -p vantadb --bench wal_throughput --features encryption # encrypted
//! ```
//! The master key is a **published** bench key (it protects a throwaway
//! tempdir). The encryption context is built **once**, outside the measured
//! region: `WalCrypto::open` persists the nonce epoch (a registry write +
//! fsync) and that is bookkeeping, not the WAL hot path.
//!
//! Run:  `cargo bench -p vantadb --bench wal_throughput`

use criterion::measurement::WallTime;
use criterion::{criterion_group, criterion_main, BenchmarkGroup, Criterion, Throughput};
use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};
use tempfile::tempdir;
use vantadb::config::SyncMode;
use vantadb::node::{UnifiedNode, VectorRepresentations};
use vantadb::wal::{WalRecord, WalWriter};

mod common;

/// Total records written per `iter` (constant across sweep — makes
/// `Throughput::Elements` directly comparable across samples).
const RECORDS_PER_ITER: u64 = 10_000;

/// Batch sizes to sweep — covers single-record worst case up to amortized
/// large batches. Plan-mandated: [1, 100, 1_000, 10_000].
const BATCH_SIZES: &[usize] = &[1, 100, 1_000, 10_000];

/// Payload dimension of the realistic variant — mirrors a GloVe-100 node
/// (100 x f32 ~= 400 B + header ~= 424 B vs ~24 B tiny).
const REALISTIC_DIM: usize = 100;

/// Build the WAL record for the bench. Tiny = empty node (baseline series,
/// label unchanged); realistic = node + deterministic 100d vector (no RNG
/// alloc in the hot path — id-derived pattern, run-to-run identical).
fn make_record(id: u128, realistic: bool) -> WalRecord {
    let mut node = UnifiedNode::new(id);
    if realistic {
        let v: Vec<f32> = (0..REALISTIC_DIM)
            .map(|i| ((id.wrapping_add(i as u128) % 1000) as f32) / 1000.0 * 2.0 - 1.0)
            .collect();
        node.vector = VectorRepresentations::Full(v);
    }
    WalRecord::Insert(node)
}

/// The encryption context of the WAL — `()` when the feature is compiled out.
#[cfg(feature = "encryption")]
type WalCryptoCtx = vantadb::wal::WalCrypto;
#[cfg(not(feature = "encryption"))]
type WalCryptoCtx = ();

/// The mode this build measures — part of the criterion group name, so the
/// two series never overwrite each other.
#[cfg(feature = "encryption")]
const MODE: &str = "encrypted";
#[cfg(not(feature = "encryption"))]
const MODE: &str = "plaintext";

/// Master key of the bench — 32 raw bytes (AES-256). Published on purpose:
/// it protects a throwaway tempdir and nothing else.
#[cfg(feature = "encryption")]
const BENCH_KEY: [u8; 32] = [0x0f; 32];

/// Open the WAL under test: encrypted when the feature is compiled in and a
/// context is supplied, plaintext otherwise. `flush_threshold` mirrors the
/// `WalWriter::open` buffer (64 KiB) and only varies the sync cadence.
fn open_writer(
    path: &Path,
    sync_mode: SyncMode,
    crypto: Option<&WalCryptoCtx>,
    flush_threshold: Option<usize>,
) -> WalWriter {
    #[cfg(feature = "encryption")]
    if let Some(c) = crypto {
        return WalWriter::open_encrypted_with_buffer(
            path,
            sync_mode,
            64 * 1024,
            flush_threshold,
            c.clone(),
        )
        .expect("open encrypted WalWriter");
    }
    #[cfg(not(feature = "encryption"))]
    let _ = crypto;
    WalWriter::open_with_buffer(path, sync_mode, 64 * 1024, flush_threshold)
        .expect("open WalWriter")
}

/// Nearest-rank percentile over sorted latencies (mirrors `canonical_p99.rs`).
fn percentile(sorted: &[Duration], q: f64) -> Duration {
    let idx = ((sorted.len() as f64 - 1.0) * q).round() as usize;
    sorted[idx]
}

/// Run one full sweep iteration: open a fresh WAL, write `RECORDS_PER_ITER`
/// records using the requested `(sync_mode, batch_size)`, return per-record
/// wall-time latencies (one sample per `append` call).
///
/// `iter_custom` ensures the tempdir (and therefore the WAL file) is recreated
/// every iteration — so fsync measurements stay cold and comparable.
fn run_iter(
    sync_mode: SyncMode,
    batch_size: usize,
    crypto: Option<&WalCryptoCtx>,
    realistic: bool,
    flush_threshold: Option<usize>,
) -> Vec<Duration> {
    let dir = tempdir().expect("tempdir for wal bench");
    let path = dir.path().join("wal_throughput.wal");
    let mut writer = open_writer(&path, sync_mode, crypto, flush_threshold);

    let mut latencies: Vec<Duration> = Vec::with_capacity(RECORDS_PER_ITER as usize);
    let mut id_counter: u128 = 0;

    // Buffered path: one payload reused across the batch (batch_append) —
    // but per-record latency samples are still meaningful since each call
    // hits the BufWriter and (depending on threshold) the sync path.
    // For batch_size == 1 we use the single-record `append` API.
    let batches = RECORDS_PER_ITER / batch_size as u64;
    debug_assert!(batches * batch_size as u64 == RECORDS_PER_ITER);

    for _ in 0..batches {
        let start = Instant::now();
        if batch_size == 1 {
            let record = make_record(id_counter, realistic);
            id_counter += 1;
            writer.append(&record).expect("wal append");
        } else {
            let records: Vec<WalRecord> = (0..batch_size)
                .map(|_| {
                    let r = make_record(id_counter, realistic);
                    id_counter += 1;
                    r
                })
                .collect();
            writer.batch_append(&records).expect("wal batch_append");
        }
        // For the batched path the latency is the whole batch — divide to get
        // per-record cost (criterion will report it on the throughput axis
        // anyway, but the histogram below is more useful per-record).
        let elapsed = start.elapsed();
        let per_record = elapsed / batch_size as u32;
        latencies.push(per_record);
    }

    black_box(writer.bytes_written());
    latencies
}

/// Emit a `criterion::Throughput::Elements` benchmark for one
/// (sync_mode, batch_size) pair.
fn bench_one(
    c: &mut Criterion,
    sync_mode: SyncMode,
    batch_size: usize,
    crypto: Option<&WalCryptoCtx>,
    realistic: bool,
    flush_threshold: Option<usize>,
) {
    let mode_label = match sync_mode {
        SyncMode::Always => "always".to_string(),
        SyncMode::Periodic => "periodic".to_string(),
        SyncMode::Never => "never".to_string(),
    };
    // FIND-1045: threshold cells get their own label so the sweep that
    // justifies DEFAULT_PERIODIC_THRESHOLD=128 stays reproducible.
    let mode_label = match flush_threshold {
        Some(threshold) => format!("{mode_label}-thr{threshold}"),
        None => mode_label,
    };
    let label = format!("{mode_label}/batch_{batch_size}");

    // The mode is part of the group name: the plaintext and the encrypted
    // series are independent (and both survive a criterion re-run).
    // Realistic sample gets its own label; the tiny series keeps its
    // baseline label verbatim (renaming would orphan criterion_baseline.json).
    let group_name = if realistic {
        format!("wal_throughput/{label}/realistic/{MODE}")
    } else {
        format!("wal_throughput/{label}/{MODE}")
    };
    let mut group: BenchmarkGroup<'_, WallTime> = c.benchmark_group(group_name);
    common::apply_fixed_profile(&mut group);
    group.sample_size(10);
    group.throughput(Throughput::Elements(RECORDS_PER_ITER));

    group.bench_function("records", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            let mut last_latencies: Vec<Duration> = Vec::new();
            for _ in 0..iters {
                let lats = run_iter(sync_mode, batch_size, crypto, realistic, flush_threshold);
                total += lats.iter().sum::<Duration>();
                last_latencies = lats;
            }
            // Print p50/p95/p99 of the last iteration's per-record latencies
            // (one-shot, stdout-only — criterion owns its own estimate).
            if !last_latencies.is_empty() {
                let mut sorted = last_latencies.clone();
                sorted.sort_unstable();
                let p50 = percentile(&sorted, 0.50);
                let p95 = percentile(&sorted, 0.95);
                let p99 = percentile(&sorted, 0.99);
                println!(
                    "wal_throughput/{label}/{} per-record latencies: p50={:?} p95={:?} p99={:?}",
                    MODE, p50, p95, p99
                );
            }
            total
        });
    });

    group.finish();
}

fn bench_wal_throughput(c: &mut Criterion) {
    // The encryption context is built **once**, outside the measured region:
    // `WalCrypto::open` persists the nonce epoch (a registry write + fsync),
    // and that is bookkeeping — not the WAL hot path this bench measures.
    #[cfg(feature = "encryption")]
    let registry_dir = tempdir().expect("tempdir for the encryption registry");
    #[cfg(feature = "encryption")]
    let crypto = Some(
        vantadb::wal::WalCrypto::open(registry_dir.path(), &BENCH_KEY).expect("wal crypto context"),
    );
    #[cfg(not(feature = "encryption"))]
    let crypto: Option<()> = None;

    for &sync_mode in &[SyncMode::Always, SyncMode::Periodic, SyncMode::Never] {
        for &batch_size in BATCH_SIZES {
            bench_one(c, sync_mode, batch_size, crypto.as_ref(), false, None);
        }
    }
    // FIND-1045 evidence sweep: `Periodic` at batch_1 across flush
    // thresholds. Expected order on the dev host (release probe): thr1 ~=
    // always (240-740 elem/s) << thr16 (~3.7k) << thr128 (~31k) << thr1024
    // (~222k). `periodic/batch_1` (threshold None) must track thr128 — that
    // equality is what makes 128 the shipped default.
    for &threshold in &[1usize, 16, 128, 1024] {
        bench_one(
            c,
            SyncMode::Periodic,
            1,
            crypto.as_ref(),
            false,
            Some(threshold),
        );
    }
    // Additive realistic-payload sample (one cell, negligible sweep cost).
    bench_one(c, SyncMode::Periodic, 100, crypto.as_ref(), true, None);
}

criterion_group!(benches, bench_wal_throughput);
criterion_main!(benches);
