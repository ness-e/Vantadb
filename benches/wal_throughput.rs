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
//! - FIND-189: two extra groups isolate the hash-chain cost.
//!   `wal_chain_cost` runs the same append path over a chained (v3) and a
//!   pre-chain (v2) segment — the A/B "with and without the SHA-256 chain",
//!   same bench, same host. `wal_chain_hash_updates` compares the current
//!   four-`update` hasher feed against a merged-head and a single-`update`
//!   variant at the bench payload sizes. Filter: `-- wal_chain`.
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
use sha2::{Digest, Sha256};
use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};
use tempfile::tempdir;
use vantadb::config::SyncMode;
use vantadb::node::{UnifiedNode, VectorRepresentations};
use vantadb::wal::{WalHeader, WalRecord, WalWriter};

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
/// wall-time latencies (one sample per `append` call) plus the true total
/// elapsed time of the appends.
///
/// `iter_custom` ensures the tempdir (and therefore the WAL file) is recreated
/// every iteration — so fsync measurements stay cold and comparable.
///
/// `legacy` seeds a pre-chain (v2) header before opening: the writer then keeps
/// the legacy frame layout (no SHA-256 chain, no 64-byte tail) and the same
/// append body runs with the chain branch off (FIND-189 A/B). The seed relies
/// on v2 files staying writable (compat, pinned by
/// `wal_writer_keeps_legacy_framing_on_v2_file` in src/wal.rs).
fn run_iter(
    sync_mode: SyncMode,
    batch_size: usize,
    crypto: Option<&WalCryptoCtx>,
    realistic: bool,
    flush_threshold: Option<usize>,
    legacy: bool,
) -> (Vec<Duration>, Duration) {
    let dir = tempdir().expect("tempdir for wal bench");
    let path = dir.path().join("wal_throughput.wal");
    if legacy {
        // Bench-only artifact: production writers always create v3+
        // (`segment_version_for`). A v2 file is still writable by design
        // (`wal_writer_keeps_legacy_framing_on_v2_file`, src/wal.rs).
        std::fs::write(&path, WalHeader::new(2).serialize()).expect("seed legacy WAL header");
    }
    let mut writer = open_writer(&path, sync_mode, crypto, flush_threshold);

    let mut latencies: Vec<Duration> = Vec::with_capacity(RECORDS_PER_ITER as usize);
    let mut total = Duration::ZERO;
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
        // per-record cost for the histogram. The batch total is accumulated
        // separately: feeding the divided value to criterion under-reported
        // the time of every batch>1 cell by `batch_size` (harness accounting
        // bug fixed with FIND-189; pre-2026-12-14 batch>1 throughput numbers
        // are inflated by `batch_size` and not comparable).
        let elapsed = start.elapsed();
        total += elapsed;
        latencies.push(elapsed / batch_size as u32);
    }

    black_box(writer.bytes_written());
    (latencies, total)
}

/// Emit a `criterion::Throughput::Elements` benchmark for one
/// (sync_mode, batch_size) pair.
///
/// `chain_ab` selects the FIND-189 A/B series: `Some(true)` = chained (v3,
/// production layout), `Some(false)` = pre-chain (v2, legacy layout),
/// `None` = the regular sweep (labels unchanged, criterion baselines intact).
fn bench_one(
    c: &mut Criterion,
    sync_mode: SyncMode,
    batch_size: usize,
    crypto: Option<&WalCryptoCtx>,
    realistic: bool,
    flush_threshold: Option<usize>,
    chain_ab: Option<bool>,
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
    let group_name = match chain_ab {
        Some(chained) => format!(
            "wal_chain_cost/chain_{}/{label}",
            if chained { "on" } else { "off" }
        ),
        None if realistic => format!("wal_throughput/{label}/realistic/{MODE}"),
        None => format!("wal_throughput/{label}/{MODE}"),
    };
    let mut group: BenchmarkGroup<'_, WallTime> = c.benchmark_group(group_name);
    common::apply_fixed_profile(&mut group);
    group.sample_size(10);
    group.throughput(Throughput::Elements(RECORDS_PER_ITER));
    // Prefix of the latency line: the A/B cells live under `wal_chain_cost`,
    // so a `grep wal_throughput/` on a nightly log does not sweep them into
    // the regular series.
    let log_prefix = if chain_ab.is_some() {
        "wal_chain_cost"
    } else {
        "wal_throughput"
    };
    // Series name: the regular cells keep their historical `{MODE}` label;
    // the A/B cells say which arm they are (a nightly log would otherwise
    // carry two identical lines per cell with different values and no marker).
    let series = match chain_ab {
        Some(true) => "chain_on",
        Some(false) => "chain_off",
        None => MODE,
    };

    group.bench_function("records", |b| {
        b.iter_custom(|iters| {
            let mut total = Duration::ZERO;
            let mut last_latencies: Vec<Duration> = Vec::new();
            for _ in 0..iters {
                let (lats, iter_total) = run_iter(
                    sync_mode,
                    batch_size,
                    crypto,
                    realistic,
                    flush_threshold,
                    matches!(chain_ab, Some(false)),
                );
                total += iter_total;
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
                    "{log_prefix}/{label}/{series} per-record latencies: p50={:?} p95={:?} p99={:?}",
                    p50, p95, p99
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
            bench_one(c, sync_mode, batch_size, crypto.as_ref(), false, None, None);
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
            None,
        );
    }
    // Additive realistic-payload sample (one cell, negligible sweep cost).
    bench_one(
        c,
        SyncMode::Periodic,
        100,
        crypto.as_ref(),
        true,
        None,
        None,
    );

    // FIND-189 A/B: the cost the chain adds in the buffered path. Same
    // append path, same payloads, same host; the only difference is the
    // on-disk format version the writer opened (v3 chained vs v2 legacy).
    // `never` is fully buffered; `periodic` syncs every 128 records and is
    // kept because the row names it (its fsync dominates the delta).
    // Plaintext only: the encrypted frame has no "without chain" variant
    // (its hash covers the ciphertext that the AEAD produces), so under
    // `--features encryption` only the micro group below runs.
    #[cfg(not(feature = "encryption"))]
    for &sync_mode in &[SyncMode::Never, SyncMode::Periodic] {
        for &batch_size in &[1usize, 100] {
            for &chained in &[true, false] {
                bench_one(c, sync_mode, batch_size, None, false, None, Some(chained));
            }
        }
    }
}

/// FIND-189 micro A/B of the hasher feed used by the WAL chain.
///
/// The patterns mirror `chain_hash` (`src/wal.rs:201-214`, plaintext) and
/// `chain_hash_v4` (`src/wal.rs:693-708`, encrypted): SHA-256 over
/// `prev ‖ len ‖ payload ‖ crc` in four `update` calls.
/// * `four_updates`   — the current code, verbatim.
/// * `merged_head`    — [prev ‖ len] pre-folded into one stack buffer (digest
///   order unchanged, payload not copied).
/// * `one_update_concat` — the whole input concatenated and hashed in a single
///   `update` (upper bound: pays the copy).
fn chain_hash_micro(c: &mut Criterion) {
    let mut group = c.benchmark_group("wal_chain_hash_updates");
    common::apply_fixed_profile(&mut group);
    for &(name, payload_len) in &[("tiny", 24usize), ("realistic", 424)] {
        let payload: Vec<u8> = (0..payload_len).map(|i| (i % 251) as u8).collect();
        let prev = [0x5au8; 32];
        let len_le = (payload.len() as u32).to_le_bytes();
        let crc_le = 0x1234_5678u32.to_le_bytes();

        group.bench_function(format!("four_updates/{name}"), |b| {
            b.iter(|| {
                let mut hasher = Sha256::new();
                hasher.update(prev);
                hasher.update(len_le);
                hasher.update(&payload);
                hasher.update(crc_le);
                black_box(hasher.finalize())
            })
        });
        group.bench_function(format!("merged_head/{name}"), |b| {
            let mut head = [0u8; 36];
            head[..32].copy_from_slice(&prev);
            head[32..].copy_from_slice(&len_le);
            b.iter(|| {
                let mut hasher = Sha256::new();
                hasher.update(head);
                hasher.update(&payload);
                hasher.update(crc_le);
                black_box(hasher.finalize())
            })
        });
        group.bench_function(format!("one_update_concat/{name}"), |b| {
            b.iter(|| {
                let mut buf = Vec::with_capacity(40 + payload.len());
                buf.extend_from_slice(&prev);
                buf.extend_from_slice(&len_le);
                buf.extend_from_slice(&payload);
                buf.extend_from_slice(&crc_le);
                let mut hasher = Sha256::new();
                hasher.update(&buf);
                black_box(hasher.finalize())
            })
        });
    }

    // v4 shape (encrypted): prev ‖ ct_len ‖ crc ‖ nonce ‖ ct, five updates.
    // The ciphertext is the payload plus the 16-byte AEAD tag.
    let ct: Vec<u8> = (0..(424 + 16)).map(|i| (i % 251) as u8).collect();
    let prev = [0xa5u8; 32];
    let ct_len_le = (ct.len() as u32).to_le_bytes();
    let crc_le = 0xdead_beefu32.to_le_bytes();
    let nonce = [0x11u8; 12];
    group.bench_function("v4_four_updates", |b| {
        b.iter(|| {
            let mut hasher = Sha256::new();
            hasher.update(prev);
            hasher.update(ct_len_le);
            hasher.update(crc_le);
            hasher.update(nonce);
            hasher.update(&ct);
            black_box(hasher.finalize())
        })
    });
    group.bench_function("v4_merged_head", |b| {
        let mut head = [0u8; 52];
        head[..32].copy_from_slice(&prev);
        head[32..36].copy_from_slice(&ct_len_le);
        head[36..40].copy_from_slice(&crc_le);
        head[40..].copy_from_slice(&nonce);
        b.iter(|| {
            let mut hasher = Sha256::new();
            hasher.update(head);
            hasher.update(&ct);
            black_box(hasher.finalize())
        })
    });
    group.finish();
}

criterion_group!(benches, bench_wal_throughput, chain_hash_micro);
criterion_main!(benches);
