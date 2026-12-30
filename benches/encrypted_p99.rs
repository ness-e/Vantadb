#![allow(clippy::expect_used, clippy::unwrap_used)]
//! At-rest encryption cost benchmark — W7 of the encryption wiring plan
//! (`docs/dev/plans/2026-10-20-wiring-encryption-feature.md`).
//!
//! **Why a new bench and not `benches/canonical_p99.rs`:** `canonical_p99`
//! measures a **pure in-memory** `CPIndex` (no storage I/O at all). With and
//! without the `encryption` feature it would measure the same thing (≈0
//! delta) — it cannot price the at-rest cost. This bench drives the **real
//! `StorageEngine`** (WAL + VantaFile + backend-KV + HNSW image on disk), so
//! the ciphertext envelopes are actually on the write and the read path.
//!
//! **Two runs of the same source; the only difference is the compiled
//! feature** (and, with it, the key):
//!
//! ```powershell
//! cargo bench -p vantadb --bench encrypted_p99                     # plaintext
//! cargo bench -p vantadb --bench encrypted_p99 --features encryption # encrypted
//! ```
//!
//! The master key is set **programmatically** (`Config::encryption_key` — the
//! first of the three key sources of ADR-0057 D2), so the bench never
//! depends on the environment. With the feature compiled out, the field is
//! simply ignored and the database stays plaintext (byte-identical path).
//!
//! **Dataset:** GloVe-100 (`data/benchmark/glove-100/`, normalized,
//! angular) — corpus, held-out queries, no synthetic RNG. Vectors stream
//! from the loaded corpus (one chunk at a time): RSS stays flat while the
//! data is real.
//!
//! **The default scale is 25 000** (`ENCRYPTED_P99_SCALE` overrides it): it
//! is the **smallest scale of the HNSW regime**, and the regime is what
//! answers the question. Below `flat_threshold` (10 000) the search is a
//! flat scan over the in-memory copies: it never reads the vstore and it
//! never decrypts anything (BENCHMARKS.md §22.3.5).
//!
//! **The "the working set still fits in RAM" criterion** (`ram_bound` in the
//! output): if the **plaintext** variant's p50 explodes against the
//! canonical p50, the search is reading the vstore **from the disk** and
//! the run measures the I/O of the machine, not the cost of the
//! encryption. The plaintext run then **fails** instead of publishing a
//! number (the limit is `ENCRYPTED_P99_MAX_P50_MS`, default 8 ms).
//!
//! **Phases** (each one timed):
//!
//! 1. `insert` — `n` nodes with a 100d GloVe vector into a real engine
//!    (Fjall backend + WAL + vstore, on a tempdir).
//! 2. `search` — 1000 queries through `engine.vec_index()` **plus the vstore** (the
//!    engine reads the candidate vectors from the store: a zero-copy mmap
//!    read in plaintext mode, a GCM decrypt per node in encrypted mode).
//! 3. `flush` — `engine.flush()`: the **whole** HNSW image is rewritten (one
//!    AEAD over the whole image when encrypted).
//! 4. `cold` — close + reopen: the whole image is read back and decrypted
//!    (the mmap zero-copy is lost — the declared limit of ADR-0057 §5.2).
//!
//! **Protocol:** 3 runs, median reported (plan §5, W7). The `search` phase is
//! also measured by criterion with the shared fixed profile
//! (`benches/common::apply_fixed_profile`: warmup 3 s / measure 5 s).
//!
//! **Self-checks (a run that cannot prove what it measured does not report
//! a number):** the search must return hits (an empty search would be "fast"
//! for the wrong reason), and the **WAL header on disk** must say v3
//! (plaintext) or v4 (encrypted) — the direct proof of the mode, not just
//! the presence of the registry file.
//!
//! Run: `cargo bench -p vantadb --bench encrypted_p99 [--features encryption]`

use criterion::{criterion_group, criterion_main, Criterion};
use std::time::{Duration, Instant};
use tempfile::{tempdir, TempDir};
use vantadb::config::Config;
use vantadb::node::{FilterBitset, UnifiedNode};
use vantadb::storage::StorageEngine;

mod common;

const TOP_K: usize = 10;

/// The default scale of the bench: **25 000 × 100d (GloVe)**.
///
/// It is the smallest scale of the **HNSW regime** (`flat_threshold` =
/// 10 000 ⇒ above it the search reads the vector from the vstore and
/// **decrypts** it, which is the whole point of this bench).
/// `ENCRYPTED_P99_SCALE` overrides it.
const N_VECTORS: usize = 25_000;
const N_QUERIES: usize = 1_000;

/// The canonical p50 of the search (BENCHMARKS.md §11, `canonical_p99`):
/// **0.8036 ms** for a 100k **GloVe-100d** in-memory index (2026-10-29).
///
/// It is the reference of the "the working set still fits in RAM"
/// criterion: the plaintext variant reads the vstore through the mmap, so
/// a p50 that explodes against this number means the reads are hitting the
/// **disk** — the run would measure the I/O of the machine, not the cost
/// of the encryption.
const CANONICAL_P50_MS: f64 = 0.8036;

/// The p50 above which the run is considered I/O-bound (not publishable).
///
/// 8 ms ≈ 10 × the canonical p50. The old 10k run of W7 measured 8-14 ms with
/// the working set out of RAM and was discarded for it (BENCHMARKS.md
/// §22.3.1); the same floor catches it here.
fn max_p50_ms() -> f64 {
    std::env::var("ENCRYPTED_P99_MAX_P50_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8.0)
}

/// Master key of the bench — 32 raw bytes, hex-encoded (AES-256).
///
/// A **published** key: it protects a throwaway tempdir, nothing else.
const BENCH_KEY_HEX: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";

/// Nodes inserted per outer loop iteration. The vectors are streamed **one at
/// a time** (never a batch in RAM): the values are identical to the canonical
/// dataset whatever this is, and the bench's own RSS stays flat.
const INSERT_CHUNK: usize = 2_000;

/// Warm-up passes over the query set before the measured one.
///
/// **Default 0** — the same methodology as `benches/canonical_p99.rs` (one
/// measured pass over the 1000 queries, no warm-up), so the numbers are
/// comparable with the canonical baseline.
///
/// `ENCRYPTED_P99_WARMUP=1` adds a discarded pass that warms the OS page
/// cache of the vstore: it removes the page-fault noise of a cold file from
/// the measurement (on a shared box that noise is ±100 % and swamps the
/// effect). It also evicts the CPU cache, so the absolute numbers change —
/// only the *comparison* between the two variants is meaningful.
fn warmup_passes() -> usize {
    std::env::var("ENCRYPTED_P99_WARMUP")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

/// WAL fsync batch (`Config::flush_threshold`).
///
/// `Config::default()` has `sync_mode = Periodic` and no threshold, and the
/// WAL's default periodic threshold is **1** → an fsync per record, which
/// buries the encryption cost under the fsync latency of *both* variants.
/// Batching to 1000 records keeps the delta visible. Identical in the
/// plaintext and the encrypted run, so the comparison stays fair.
///
/// The same knob also arms the engine's auto-flush (`apply_insert`), but
/// that branch is **unreachable on this path**: `insert()` holds
/// `insert_lock` while it calls `apply_insert`, and the auto-flush only
/// fires if `insert_lock.try_lock()` succeeds — it cannot. So the threshold
/// acts purely as the WAL fsync batch here (verified in the W7 note).
const WAL_FLUSH_THRESHOLD: usize = 1_000;

/// One measured run.
#[derive(Debug, Clone, Copy)]
struct RunMetrics {
    insert: Duration,
    search_p50: Duration,
    search_p95: Duration,
    search_p99: Duration,
    flush: Duration,
    cold: Duration,
    /// Hits of the first query — the sanity check of the search.
    hits: usize,
}

/// Nearest-rank percentile over sorted latencies (mirrors `canonical_p99.rs`).
fn percentile(sorted: &[Duration], q: f64) -> Duration {
    let idx = ((sorted.len() as f64 - 1.0) * q).round() as usize;
    sorted[idx]
}

/// Median of a set of durations (odd count → the middle sample).
fn median(values: &mut [Duration]) -> Duration {
    values.sort_unstable();
    values[values.len() / 2]
}

/// Samples of the registry-persist probe (FIND-1106).
#[cfg(feature = "encryption")]
const EPOCH_SAMPLES: usize = 50;

/// Attribute the fsync cost of the creation path (FIND-1106).
///
/// One registry persist is the unit: `KeyRegistry::begin_epoch` allocates a
/// fresh random epoch and persists the registry (tmp + `sync_all` + rename +
/// parent-dir fsync) **before** the first encryption under it (ADR-0057 D3).
/// The creation path pays 1 persist for the fresh registry + 4 for the
/// `ensure_dek` of the four artefacts (`src/storage/engine/init.rs`) + 4 for
/// the `begin_epoch` of their write contexts; a plain reopen pays only the 4
/// epochs.
///
/// Three legs, each with an on-disk self-check so a run that stops persisting
/// fails loudly instead of reporting a fast number:
/// 1. fresh open → 1 persist;
/// 2. `begin_epoch` × N → 1 persist each (the per-epoch unit);
/// 3. `ensure_dek` of an existing entry × N → 0 persists (the entry exists:
///    the cost belongs to the persist, not to the in-memory bookkeeping).
#[cfg(feature = "encryption")]
fn probe_registry_epoch_fsync() {
    use vantadb::crypto::{Artifact, KeyRegistry};

    let dir = tempdir().expect("tempdir for the fsync probe");
    let path = KeyRegistry::path_in(dir.path());
    // 32 raw bytes: the AES-256 master-key path, no PBKDF2 stretch.
    let key = [0x42u8; 32];

    let start = Instant::now();
    let mut registry =
        KeyRegistry::open_or_create(dir.path(), &key).expect("open the probe registry");
    let fresh_open = start.elapsed();
    assert!(
        path.exists()
            && !std::fs::read(&path)
                .expect("read the fresh registry")
                .is_empty(),
        "a fresh registry must be persisted by its open"
    );

    let mut epochs: Vec<Duration> = Vec::with_capacity(EPOCH_SAMPLES);
    for _ in 0..EPOCH_SAMPLES {
        let before = std::fs::read(&path).expect("registry before the epoch");
        let start = Instant::now();
        registry.begin_epoch(Artifact::Wal).expect("begin epoch");
        epochs.push(start.elapsed());
        let after = std::fs::read(&path).expect("registry after the epoch");
        assert_ne!(before, after, "begin_epoch must persist the registry");
    }

    let mut noops: Vec<Duration> = Vec::with_capacity(EPOCH_SAMPLES);
    for _ in 0..EPOCH_SAMPLES {
        let before = std::fs::read(&path).expect("registry before ensure_dek");
        let start = Instant::now();
        registry
            .ensure_dek(Artifact::Wal)
            .expect("ensure an existing DEK");
        noops.push(start.elapsed());
        let after = std::fs::read(&path).expect("registry after ensure_dek");
        assert_eq!(
            before, after,
            "ensure_dek of an existing entry must not persist"
        );
    }

    epochs.sort_unstable();
    noops.sort_unstable();
    let epoch_med = median(&mut epochs);
    let epoch_p95 = percentile(&epochs, 0.95);
    let noop_med = median(&mut noops);
    report(&format!(
        "encrypted_p99 FSYNC_PROBE fresh_registry_open_ms={:.4} epoch_persist_med_ms={:.4} \
         epoch_persist_p95_ms={:.4} ensure_dek_noop_med_ms={:.4} samples={} dir_sync={} \
         note=epoch_persist_includes_write_rename",
        fresh_open.as_secs_f64() * 1000.0,
        epoch_med.as_secs_f64() * 1000.0,
        epoch_p95.as_secs_f64() * 1000.0,
        noop_med.as_secs_f64() * 1000.0,
        EPOCH_SAMPLES,
        if cfg!(windows) { "noop" } else { "fsynced" },
    ));
}

/// Without the `encryption` feature there is no registry to probe.
#[cfg(not(feature = "encryption"))]
fn probe_registry_epoch_fsync() {}

/// Time the engine open on a fresh database (creation) against the same open
/// right after (reopen of an empty database), FIND-1106. The delta is the
/// creation-only work: the 5 registry persists (1 fresh + 4 `ensure_dek`) plus
/// the first creation of the backend/WAL/vstore files. Both legs pay the 4
/// `begin_epoch` persists, so they cancel in the difference.
#[cfg(feature = "encryption")]
fn probe_engine_open() {
    const OPENS: usize = 3;
    let mut creates: Vec<Duration> = Vec::with_capacity(OPENS);
    let mut reopens: Vec<Duration> = Vec::with_capacity(OPENS);
    for _ in 0..OPENS {
        let dir = tempdir().expect("tempdir for the open probe");
        let db_path = dir.path().to_str().expect("tempdir path is utf-8");
        let start = Instant::now();
        let engine =
            StorageEngine::open_with_config(db_path, Some(bench_config())).expect("create engine");
        creates.push(start.elapsed());
        drop(engine);
        let start = Instant::now();
        let engine =
            StorageEngine::open_with_config(db_path, Some(bench_config())).expect("reopen engine");
        reopens.push(start.elapsed());
        drop(engine);
    }
    creates.sort_unstable();
    reopens.sort_unstable();
    let create_med = creates[creates.len() / 2];
    let reopen_med = reopens[reopens.len() / 2];
    report(&format!(
        "encrypted_p99 OPEN_PROBE create_med_ms={:.4} reopen_empty_med_ms={:.4} delta_ms={:.4} samples={OPENS}",
        create_med.as_secs_f64() * 1000.0,
        reopen_med.as_secs_f64() * 1000.0,
        (create_med.saturating_sub(reopen_med)).as_secs_f64() * 1000.0,
    ));
}

/// Without the `encryption` feature the open is the same plaintext path.
#[cfg(not(feature = "encryption"))]
fn probe_engine_open() {}

/// Emit a measurement line **and persist it to a file**.
///
/// The file is not a convenience: Rust flushes `println!` at process exit,
/// so a run that is killed at the very end (the 100k run hit the machine's
/// commit limit while the criterion group was still holding the reopened
/// engine) loses every number it printed. The file is written and flushed
/// after every line, so a killed run still leaves its numbers behind.
///
/// Path: `ENCRYPTED_P99_OUT` (default `metricas/benchmarks/w7-results.txt`).
fn report(line: &str) {
    println!("{line}");
    let path = std::env::var("ENCRYPTED_P99_OUT")
        .unwrap_or_else(|_| "metricas/benchmarks/w7-results.txt".to_string());
    if let Some(parent) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        use std::io::Write;
        let _ = writeln!(f, "{line}");
        let _ = f.flush();
    }
}

/// Corpus + queries: slices of the GloVe-100 dataset (real, normalized).
/// Vectors stream one chunk at a time: RSS stays flat while the data is real.
struct Corpus {
    vectors: Vec<Vec<f32>>,
    queries: Vec<Vec<f32>>,
}

fn load_corpus(n: usize, n_queries: usize) -> Corpus {
    let ds = common::load_standard_dataset("glove-100");
    assert!(
        n <= ds.n_train && n_queries <= ds.n_queries,
        "glove-100 holds {} train / {} queries; asked {n}/{n_queries}",
        ds.n_train,
        ds.n_queries
    );
    let vectors = ds.train[..n * ds.dims]
        .chunks_exact(ds.dims)
        .map(|c| c.to_vec())
        .collect();
    let queries = ds.test[..n_queries * ds.dims]
        .chunks_exact(ds.dims)
        .map(|c| c.to_vec())
        .collect();
    Corpus { vectors, queries }
}

/// The engine configuration under test.
///
/// The key is always set: with the `encryption` feature compiled in the
/// database is encrypted from its first byte; with the feature compiled out
/// the field is ignored and the database stays plaintext. Same source, same
/// data, only the feature differs.
fn bench_config() -> Config {
    Config::default()
        .with_encryption(BENCH_KEY_HEX.to_string())
        .with_flush_threshold(WAL_FLUSH_THRESHOLD)
}

/// One query as the decryption probe saw it (FIND-598, step 0 and 4).
///
/// `residual = latency − (aead + copy + materialize + lock + lookup + lease)`:
/// everything the query spent outside the encrypted path's own stages
/// (traversal, distance arithmetic, page faults, scheduler). Step 4 split the
/// old single residual of §22.6 into the three read-indirection stages plus
/// the walk.
#[derive(Debug, Clone, Copy, Default)]
struct QueryRecord {
    latency: Duration,
    hits: u64,
    misses: u64,
    aead: Duration,
    copy: Duration,
    materialize: Duration,
    /// Waiting for the decrypted-node cache's mutex.
    lock: Duration,
    /// The cache's hash lookup (and LRU recency touch).
    lookup: Duration,
    /// `Arc::clone` of the decrypted blob.
    lease: Duration,
}

impl QueryRecord {
    /// Mutex + hash + lease: the per-read indirection the **plaintext path does
    /// not pay**. This is the ceiling of a decrypted mirror.
    fn indirection(&self) -> Duration {
        self.lock + self.lookup + self.lease
    }

    fn residual(&self) -> Duration {
        self.latency
            .saturating_sub(self.aead + self.copy + self.materialize + self.indirection())
    }
}

/// The outcome of one measured pass over the query set.
struct SearchMeasure {
    p50: Duration,
    p95: Duration,
    p99: Duration,
    hits: usize,
    /// Per-query latency and probe counters, **sorted by latency**.
    records: Vec<QueryRecord>,
}

/// The search phase: 1000 queries through the index **and** the vector store.
///
/// The vector store is what makes this an at-rest measurement: the engine
/// scores the candidates from the store (a zero-copy mmap read in plaintext
/// mode, a per-node GCM decrypt in encrypted mode).
///
/// Returns the percentiles **and** the number of hits of the first query —
/// the sanity check that both variants really search the same index (a search
/// that returned no candidate would be "fast" for the wrong reason).
fn measure_search(engine: &StorageEngine, queries: &[Vec<f32>]) -> SearchMeasure {
    let hnsw = engine.vec_index();
    let vs = engine.vector_store_read(0);
    // The probe is off unless asked for: with the feature compiled out the
    // snapshot is all zeros and the records are pure latency.
    let mut records: Vec<QueryRecord> = Vec::with_capacity(queries.len());
    let mut hits = 0usize;
    for (i, query) in queries.iter().enumerate() {
        let before = probe_snapshot();
        let start = Instant::now();
        let result = hnsw.search_nearest(
            std::hint::black_box(query),
            None,
            None,
            &FilterBitset::all_set(),
            TOP_K,
            Some(&*vs),
        );
        let latency = start.elapsed();
        let after = probe_snapshot();
        records.push(QueryRecord {
            latency,
            hits: after.hits - before.hits,
            misses: after.misses - before.misses,
            aead: Duration::from_nanos(after.aead_ns - before.aead_ns),
            copy: Duration::from_nanos(after.copy_ns - before.copy_ns),
            materialize: Duration::from_nanos(after.materialize_ns - before.materialize_ns),
            lock: Duration::from_nanos(after.lock_ns - before.lock_ns),
            lookup: Duration::from_nanos(after.lookup_ns - before.lookup_ns),
            lease: Duration::from_nanos(after.lease_ns - before.lease_ns),
        });
        if i == 0 {
            hits = result.len();
        }
    }
    drop(vs);
    drop(hnsw);
    let mut latencies: Vec<Duration> = records.iter().map(|r| r.latency).collect();
    latencies.sort_unstable();
    let p50 = percentile(&latencies, 0.50);
    let p95 = percentile(&latencies, 0.95);
    let p99 = percentile(&latencies, 0.99);
    records.sort_unstable_by_key(|r| r.latency);
    SearchMeasure {
        p50,
        p95,
        p99,
        hits,
        records,
    }
}

/// One reading of the decrypt probe's counters.
///
/// A named struct rather than a tuple: step 4 added three more stages to the
/// split, and positional fields stop being readable at seven.
#[derive(Debug, Clone, Copy, Default)]
struct ProbeReading {
    hits: u64,
    misses: u64,
    aead_ns: u64,
    copy_ns: u64,
    materialize_ns: u64,
    lock_ns: u64,
    lookup_ns: u64,
    lease_ns: u64,
    timer_ns: u64,
    mirror_bytes: u64,
    mirror_nodes: u64,
    mirror_build_ns: u64,
    mirror_refused_bytes: u64,
    mirror_refused_budget: u64,
}

#[cfg(not(feature = "encryption"))]
const NO_PROBE: ProbeReading = ProbeReading {
    hits: 0,
    misses: 0,
    aead_ns: 0,
    copy_ns: 0,
    materialize_ns: 0,
    lock_ns: 0,
    lookup_ns: 0,
    lease_ns: 0,
    timer_ns: 0,
    mirror_bytes: 0,
    mirror_nodes: 0,
    mirror_build_ns: 0,
    mirror_refused_bytes: 0,
    mirror_refused_budget: 0,
};

#[cfg(feature = "encryption")]
fn probe_snapshot() -> ProbeReading {
    let s = vantadb::storage::vfile::decrypt_probe::snapshot();
    ProbeReading {
        hits: s.hits,
        misses: s.misses,
        aead_ns: s.aead_ns,
        copy_ns: s.copy_ns,
        materialize_ns: s.materialize_ns,
        lock_ns: s.lock_ns,
        lookup_ns: s.lookup_ns,
        lease_ns: s.lease_ns,
        timer_ns: s.timer_ns,
        mirror_bytes: s.mirror_bytes,
        mirror_nodes: s.mirror_nodes,
        mirror_build_ns: s.mirror_build_ns,
        mirror_refused_bytes: s.mirror_refused_bytes,
        mirror_refused_budget: s.mirror_refused_budget,
    }
}

/// Without the `encryption` feature there is no decrypted path to probe.
#[cfg(not(feature = "encryption"))]
fn probe_snapshot() -> ProbeReading {
    NO_PROBE
}
/// Price **one** clock read on this box, and publish it to the probe.
///
/// The split of step 4 takes four `Instant::now()` calls per cache hit, so the
/// buckets it reports are inflated by ~4 clock reads per read. Publishing the
/// calibration lets the report net them out instead of pretending the timer is
/// free. Median of a few batches; returns nanoseconds per clock read.
#[cfg(feature = "encryption")]
fn calibrate_clock() -> u64 {
    let mut samples: Vec<u64> = Vec::with_capacity(9);
    for _ in 0..9 {
        let iterations = 100_000u64;
        let t0 = Instant::now();
        for _ in 0..iterations {
            std::hint::black_box(Instant::now());
        }
        let elapsed = t0.elapsed().as_nanos() as u64;
        // One interval = two clock reads ⇒ one read is half of it, minus the
        // loop's own arithmetic (second order, declared).
        samples.push(elapsed / iterations / 2);
    }
    samples.sort_unstable();
    let ns = samples[samples.len() / 2];
    vantadb::storage::vfile::decrypt_probe::set_timer_ns(ns);
    ns
}

#[cfg(not(feature = "encryption"))]
fn calibrate_clock() -> u64 {
    0
}

/// Turn the probe on when `ENCRYPTED_P99_PROBE=1`.
fn probe_requested() -> bool {
    std::env::var("ENCRYPTED_P99_PROBE")
        .map(|v| v == "1")
        .unwrap_or(false)
}

#[cfg(feature = "encryption")]
fn set_probe(on: bool) {
    if on {
        vantadb::storage::vfile::decrypt_probe::enable();
    } else {
        vantadb::storage::vfile::decrypt_probe::disable();
    }
}

#[cfg(not(feature = "encryption"))]
fn set_probe(_on: bool) {}

#[cfg(feature = "encryption")]
fn reset_probe() {
    vantadb::storage::vfile::decrypt_probe::reset();
}

#[cfg(not(feature = "encryption"))]
fn reset_probe() {}

/// Report the stage split of one measured pass.
///
/// Three lines: the **p50 query**, the **p99 query** and the pass total. The
/// gate of ADR-0057 §6 is about the p99, so the p99 query is the one that
/// decides what to optimise: a p99 dominated by `aead` justifies the page
/// envelope, one dominated by `residual` (page faults, traversal) does not.
fn report_probe(measure: &SearchMeasure) {
    let records = &measure.records;
    if records.is_empty() {
        return;
    }
    let timer_ns = probe_snapshot().timer_ns;
    let overhead = |hits: u64| Duration::from_nanos(hits * 3 * timer_ns);
    for (label, q) in [("q_p50", 0.50_f64), ("q_p95", 0.95), ("q_p99", 0.99)] {
        let idx = ((records.len() as f64 - 1.0) * q).round() as usize;
        let r = records[idx];
        let ind_raw = r.indirection();
        let ind_net = ind_raw.saturating_sub(overhead(r.hits));
        report(&format!(
            "encrypted_p99 PROBE {label} latency_ms={:.4} hits={} misses={} aead_ms={:.4} \
             copy_ms={:.4} mat_ms={:.4} lock_ms={:.4} lookup_ms={:.4} lease_ms={:.4} \
             indirection_ms={:.4} indirection_net_ms={:.4} residual_ms={:.4}",
            r.latency.as_secs_f64() * 1000.0,
            r.hits,
            r.misses,
            r.aead.as_secs_f64() * 1000.0,
            r.copy.as_secs_f64() * 1000.0,
            r.materialize.as_secs_f64() * 1000.0,
            r.lock.as_secs_f64() * 1000.0,
            r.lookup.as_secs_f64() * 1000.0,
            r.lease.as_secs_f64() * 1000.0,
            ind_raw.as_secs_f64() * 1000.0,
            ind_net.as_secs_f64() * 1000.0,
            r.residual().as_secs_f64() * 1000.0,
        ));
    }
    let total: Duration = records.iter().map(|r| r.latency).sum();
    let aead: Duration = records.iter().map(|r| r.aead).sum();
    let copy: Duration = records.iter().map(|r| r.copy).sum();
    let mat: Duration = records.iter().map(|r| r.materialize).sum();
    let lock: Duration = records.iter().map(|r| r.lock).sum();
    let lookup: Duration = records.iter().map(|r| r.lookup).sum();
    let lease: Duration = records.iter().map(|r| r.lease).sum();
    let residual: Duration = records.iter().map(|r| r.residual()).sum();
    let hits: u64 = records.iter().map(|r| r.hits).sum();
    let misses: u64 = records.iter().map(|r| r.misses).sum();
    let ind_raw = lock + lookup + lease;
    let ind_net = ind_raw.saturating_sub(overhead(hits));
    let total_s = total.as_secs_f64();
    let pct = |d: Duration| {
        if total_s > 0.0 {
            d.as_secs_f64() / total_s * 100.0
        } else {
            0.0
        }
    };
    report(&format!(
        "encrypted_p99 PROBE TOTAL queries={} latency_ms={:.4} hits={} misses={} miss_rate_pct={:.2} \
         aead_ms={:.4} copy_ms={:.4} mat_ms={:.4} residual_ms={:.4} aead_pct={:.2} copy_pct={:.2} \
         mat_pct={:.2} residual_pct={:.2}",
        records.len(),
        total_s * 1000.0,
        hits,
        misses,
        if hits + misses > 0 {
            misses as f64 / (hits + misses) as f64 * 100.0
        } else {
            0.0
        },
        aead.as_secs_f64() * 1000.0,
        copy.as_secs_f64() * 1000.0,
        mat.as_secs_f64() * 1000.0,
        residual.as_secs_f64() * 1000.0,
        pct(aead),
        pct(copy),
        pct(mat),
        pct(residual),
    ));
    // ─── FIND-598 step 4: the residual is not one bucket ─────────────────
    let per_read_ns = |d: Duration| {
        if hits > 0 {
            d.as_nanos() as f64 / hits as f64
        } else {
            0.0
        }
    };
    let s = probe_snapshot();
    report(&format!(
        "encrypted_p99 PROBE INDIRECTION timer_read_ns={timer_ns} reads={hits} \
         lock_ms={:.4} lookup_ms={:.4} lease_ms={:.4} \
         lock_ns_per_read={:.1} lookup_ns_per_read={:.1} lease_ns_per_read={:.1} \
         indirection_raw_ms={:.4} timer_inflation_ms={:.4} indirection_net_ms={:.4} \
         lock_pct={:.2} lookup_pct={:.2} lease_pct={:.2} indirection_net_pct={:.2} \
         residual_net_ms={:.4} residual_net_pct={:.2}",
        lock.as_secs_f64() * 1000.0,
        lookup.as_secs_f64() * 1000.0,
        lease.as_secs_f64() * 1000.0,
        per_read_ns(lock),
        per_read_ns(lookup),
        per_read_ns(lease),
        ind_raw.as_secs_f64() * 1000.0,
        overhead(hits).as_secs_f64() * 1000.0,
        ind_net.as_secs_f64() * 1000.0,
        pct(lock),
        pct(lookup),
        pct(lease),
        pct(ind_net),
        residual.saturating_sub(ind_net).as_secs_f64() * 1000.0,
        pct(residual.saturating_sub(ind_net)),
    ));
    // ─── FIND-598 step 4: what the overlay cost ──────────────────────────
    report(&format!(
        "encrypted_p99 PROBE MIRROR plaintext_bytes={} nodes={} build_ms={:.4} \
         refused_bytes={} refused_budget={} rss_note=plaintext_bytes_plus_vec_slack",
        s.mirror_bytes,
        s.mirror_nodes,
        s.mirror_build_ns as f64 / 1_000_000.0,
        s.mirror_refused_bytes,
        s.mirror_refused_budget,
    ));
}

/// The on-disk WAL format version of the database under `<root>/data`.
///
/// This is the **direct** proof that the run measured what it claims: the
/// WAL header is cleartext, so its version says whether the frames on disk
/// are the encrypted layout (v4) or the plaintext one (v3). The registry
/// file alone would only prove that a key was configured.
fn wal_format_version(data_dir: &std::path::Path) -> Option<u16> {
    let mut candidates: Vec<std::path::PathBuf> = std::fs::read_dir(data_dir)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("vanta") && n.ends_with(".wal"))
        })
        .collect();
    candidates.sort();
    let path = candidates.first()?;
    let bytes = std::fs::read(path).ok()?;
    let header =
        vantadb::wal::WalHeader::deserialize(&bytes[..vantadb::wal::WalHeader::SIZE]).ok()?;
    Some(header.base.format_version)
}

/// One full run: open → insert → search → flush → close → reopen.
fn run_once(dir: &TempDir, corpus: &Corpus, n: usize) -> (RunMetrics, StorageEngine) {
    let db_path = dir.path().to_str().expect("tempdir path is utf-8");
    let engine =
        StorageEngine::open_with_config(db_path, Some(bench_config())).expect("open engine");
    let queries = &corpus.queries;

    // ---- insert ----
    let insert_start = Instant::now();
    let mut id: u128 = 0;
    while (id as usize) < n {
        let batch = (n - id as usize).min(INSERT_CHUNK);
        for vec in corpus.vectors.iter().skip(id as usize).take(batch) {
            engine
                .insert(&UnifiedNode::with_vector(id, vec.clone()))
                .expect("insert node");
            id += 1;
        }
    }
    let insert = insert_start.elapsed();

    // ---- search ----
    // Optional warm-up passes first (page cache), then the measured one.
    for _ in 0..warmup_passes() {
        let _ = measure_search(&engine, queries);
    }
    // The probe only prices the measured pass: the warm-up is discarded.
    set_probe(probe_requested());
    reset_probe();
    if probe_requested() {
        // The split takes four clock reads per cache hit; publish their price
        // so the buckets can be netted (FIND-598 step 4).
        let ns = calibrate_clock();
        report(&format!(
            "encrypted_p99 PROBE CALIBRATION timer_read_ns={ns}"
        ));
    }
    let measured = measure_search(&engine, queries);
    if probe_requested() {
        report_probe(&measured);
    }
    let (p50, p95, p99, hits) = (measured.p50, measured.p95, measured.p99, measured.hits);
    // A search that found nothing would be "fast" for the wrong reason: the
    // bench must not publish a number for a run that measured an empty
    // index. Fail loudly instead.
    assert!(
        hits > 0,
        "the measured search returned 0 hits — nothing was measured"
    );

    // ---- flush (the whole HNSW image is rewritten) ----
    let flush_start = Instant::now();
    engine.flush().expect("flush");
    let flush = flush_start.elapsed();

    // ---- cold start (close + reopen: the image is read back and decrypted) ----
    drop(engine);
    let cold_start = Instant::now();
    let engine =
        StorageEngine::open_with_config(db_path, Some(bench_config())).expect("reopen engine");
    let cold = cold_start.elapsed();

    (
        RunMetrics {
            insert,
            search_p50: p50,
            search_p95: p95,
            search_p99: p99,
            flush,
            cold,
            hits,
        },
        engine,
    )
}

fn bench_encrypted_p99(c: &mut Criterion) {
    let n: usize = std::env::var("ENCRYPTED_P99_SCALE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(N_VECTORS);
    let runs: usize = std::env::var("ENCRYPTED_P99_RUNS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);

    // FIND-1106: attribute the fsync cost of the creation path before any
    // measured phase (isolated tempdirs; the probe reports its own lines).
    probe_registry_epoch_fsync();
    probe_engine_open();

    let corpus = load_corpus(n, N_QUERIES);
    let queries = corpus.queries.clone();
    let mut metrics: Vec<RunMetrics> = Vec::with_capacity(runs);
    let mut last: Option<(TempDir, StorageEngine)> = None;

    for run in 0..runs {
        let dir = tempdir().expect("tempdir for the bench database");
        let (m, engine) = run_once(&dir, &corpus, n);
        report(&format!(
            "encrypted_p99 run={}/{} n={} insert_s={:.3} search_p50_ms={:.4} search_p95_ms={:.4} \
             search_p99_ms={:.4} flush_s={:.3} cold_s={:.3} hits={}",
            run + 1,
            runs,
            n,
            m.insert.as_secs_f64(),
            m.search_p50.as_secs_f64() * 1000.0,
            m.search_p95.as_secs_f64() * 1000.0,
            m.search_p99.as_secs_f64() * 1000.0,
            m.flush.as_secs_f64(),
            m.cold.as_secs_f64(),
            m.hits,
        ));
        metrics.push(m);
        if run + 1 == runs {
            // Keep the last database alive: the criterion group below measures
            // the search on the **reopened** engine (the realistic state).
            last = Some((dir, engine));
        }
    }

    // The mode under test — the **only** self-check that the run measured
    // what it claims: the WAL header on disk says whether the frames are the
    // encrypted layout (v4) or the plaintext one (v3). The registry file
    // alone would only prove that a key was configured.
    let (dir, engine) = last.expect("the bench ran at least once");
    let data_dir = dir.path().join("data");
    let registry = data_dir.join("encryption.registry");
    let wal_version = wal_format_version(&data_dir);
    let mode = match wal_version {
        Some(v) if v == vantadb::wal::WAL_ENCRYPTED_FORMAT_VERSION => "encrypted",
        Some(v) if v == vantadb::wal::WAL_FORMAT_VERSION => "plaintext",
        other => {
            let listing: Vec<String> = std::fs::read_dir(&data_dir)
                .map(|rd| {
                    rd.filter_map(|e| e.ok())
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            panic!(
                "unexpected WAL format version on disk: {other:?} (data dir listing: {listing:?})"
            );
        }
    };
    // The registry and the WAL must agree: a WAL v4 without the registry (or
    // the other way round) would mean the mode was decided inconsistently.
    assert_eq!(
        registry.exists(),
        mode == "encrypted",
        "the registry and the WAL format version disagree about the mode",
    );
    let mut inserts: Vec<Duration> = metrics.iter().map(|m| m.insert).collect();
    let mut p50s: Vec<Duration> = metrics.iter().map(|m| m.search_p50).collect();
    let mut p95s: Vec<Duration> = metrics.iter().map(|m| m.search_p95).collect();
    let mut p99s: Vec<Duration> = metrics.iter().map(|m| m.search_p99).collect();
    let mut flushes: Vec<Duration> = metrics.iter().map(|m| m.flush).collect();
    let mut colds: Vec<Duration> = metrics.iter().map(|m| m.cold).collect();
    let p50_ms = median(&mut p50s).as_secs_f64() * 1000.0;
    // The "the working set still fits in RAM" criterion (see the module
    // doc): the **plaintext** variant is the reference — if its p50
    // explodes against the canonical one, the search is reading the vstore
    // from the disk and the run measures the I/O of the machine.
    let ram_bound = if p50_ms > max_p50_ms() {
        "EXCEEDED"
    } else {
        "ok"
    };
    report(&format!(
        "encrypted_p99 MEDIAN mode={mode} wal_version={wal_version:?} n={n} runs={runs} insert_s={:.3} \
         search_p50_ms={:.4} search_p95_ms={:.4} search_p99_ms={:.4} flush_s={:.3} cold_s={:.3} \
         hits={} ram_bound={ram_bound} p50_limit_ms={:.1} canonical_p50_ms={CANONICAL_P50_MS}",
        median(&mut inserts).as_secs_f64(),
        p50_ms,
        median(&mut p95s).as_secs_f64() * 1000.0,
        median(&mut p99s).as_secs_f64() * 1000.0,
        median(&mut flushes).as_secs_f64(),
        median(&mut colds).as_secs_f64(),
        metrics.iter().map(|m| m.hits).min().unwrap_or(0),
        max_p50_ms(),
    ));
    // Machine-readable summary for the dashboard (metricas/benchmarks/).
    common::write_metric_json(
        "encrypted_summary.json",
        &format!(
            "{{\"mode\":\"{mode}\",\"n\":{n},\"runs\":{runs},\"insert_s\":{:.3},\"search_p50_ms\":{p50_ms:.4},\"flush_s\":{:.3},\"cold_s\":{:.3},\"ram_bound\":\"{ram_bound}\"}}",
            median(&mut inserts).as_secs_f64(),
            median(&mut flushes).as_secs_f64(),
            median(&mut colds).as_secs_f64(),
        ),
    );
    // A run whose plaintext reference is I/O-bound does not publish a
    // number: it would measure the disk, not the encryption.
    assert!(
        mode != "plaintext" || ram_bound == "ok",
        "the plaintext variant's p50 is {p50_ms:.4} ms (limit {:.1} ms, canonical \
         {CANONICAL_P50_MS} ms): the working set is not in RAM, so this run measures the \
         I/O of the machine and NOT the cost of the encryption — it is not publishable",
        max_p50_ms(),
    );

    // ---- criterion: the search loop on the reopened engine ----
    let mut group = c.benchmark_group("encrypted_p99");
    common::apply_fixed_profile(&mut group);
    group.sample_size(10);
    group.bench_function("search_1000_queries_glove100d", |b| {
        b.iter(|| {
            let hnsw = engine.vec_index();
            let vs = engine.vector_store_read(0);
            for query in &queries {
                std::hint::black_box(hnsw.search_nearest(
                    query,
                    None,
                    None,
                    &FilterBitset::all_set(),
                    TOP_K,
                    Some(&*vs),
                ));
            }
        })
    });
    group.finish();
}

criterion_group!(benches, bench_encrypted_p99);
criterion_main!(benches);
