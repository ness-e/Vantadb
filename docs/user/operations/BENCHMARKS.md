---
title: "VantaDB — HNSW & Lexical Engine Performance Benchmarks"
kind: runbook
status: active
description: Reproducible engine and SDK benchmarks, historical results, and a serial synthetic agent-memory comparison with sqlite-vec and LanceDB
tags: [vantadb, operations, benchmarks]
---

# VantaDB — HNSW & Lexical Engine Performance Benchmarks

This document collects historical engine and SDK results alongside reproducible benchmark procedures. Read each section's provenance and limitations independently: projections are not measurements, and the serial synthetic comparison in section 24 is not an agent-quality or concurrency certification.

---

## 📊 1. Core Engine Certification Results (Rust)

These results come from the **Stress Protocol** (`tests/certification/stress_protocol.rs`), a 7-block certification suite that validates Recall consistency, scalability, HNSW memory consumption, crash persistence, and graph consistency.

> [!NOTE]
> These metrics are run under the heavy certification suite (`.github/workflows/certification.yml`, job `stress-protocol`) on GitHub-hosted `ubuntu-latest` CI runners with AVX2 vector instruction support. GitHub rotates the underlying runner hardware — treat these values as run-scoped certification output, not a fixed-machine baseline.

**Reproduce (Regla 11):** `cargo test --release --test stress_protocol -- --nocapture --test-threads=1` — same invocation as the `stress-protocol` job in `.github/workflows/certification.yml`.

### Stress Protocol Summary (Scale: 10K to 100K)

| Metric | Scale / Dataset | Value / Result | Status |
| :--- | :--- | :--- | :--- |
| **Recall@10 (Block 1)** | 50K vectors, 128d, Cosine | **0.9560** | ✅ Certified |
| **Scaling Recall (10K)** | 10K vectors, 128d | **0.9980** | ✅ Certified |
| **Scaling Recall (50K)** | 50K vectors, 128d | **1.0000** | ✅ Certified |
| **Scaling Recall (100K)** | 100K vectors, 128d | **0.9980** | ✅ Certified |
| **Memory Efficiency** | Per vector (HNSW estimate) | **~1172 bytes** | ✅ Certified |
| **Graph Consistency** | Orphans: 0 \| Average L0 Connections | **64.0** | ✅ Certified |
| **p50 Latency (10K)** | HNSW Vector Search | **1.2 ms** | ✅ Certified |
| **p50 Latency (50K)** | HNSW Vector Search | **6.1 ms** | ✅ Certified |
| **Scaling Factor** | Latency growth (10K ➔ 50K) | **4.88x** (Sub-linear) | ✅ Certified |

> **Provenance of the 4.88x factor (Regla 11):** it is the ratio of the *unrounded*
> p50 values reported by Block 2. The two p50s above are **rounded to one
> decimal** (1.2 ms and 6.1 ms), and the ratio of those rounded values is
> 5.08x — the two numbers are consistent, they just come from different
> precisions. The harness (`tests/certification/stress_protocol.rs`, "BLOCK 2 —
> SCALING (10K → 50K → 100K)") prints the p50 column in µs; the certified
> factor is computed before that rounding.
>
> **Scale attribution:** Recall@10 comes from **Block 1**, whose harness label
> is "BLOCK 1 — GROUND TRUTH RECALL (50K/128D)" — the 10K/50K/100K rows come
> from Block 2 ("SCALING (10K → 50K → 100K)").

---

## 🐍 2. SDK Operations Performance (Python Wrapper)

These metrics represent the performance of the Python SDK (`vantadb`) lifecycle interacting with the persistent database API (`put`, `search`, `rebuild_index`).

> [!IMPORTANT]
> Unlike raw Rust tests, these metrics include the **PyO3 (Python-Rust)** boundary transition cost and the **GIL** (Python Global Interpreter Lock) acquisition and release overhead.

**Scope for every table in this section:** Python SDK via PyO3 + GIL, single-threaded, one local run — NOT comparable with §1 (raw Rust core, no FFI boundary), with `canonical_p99` (100k GloVe-100d Rust Criterion), or across the runs below (different binary versions, shapes, and machine load). Regenerate with the command in §3.

### Current runs — 2026-12-05 (`vantadb-py` 0.9.0)

> **Why these are not the 10,000 × 128d shape.** That shape was attempted on `0.9.0`
> and **did not finish within 15 minutes** on this machine while two Rust compile lanes
> were running (the `0.7.0` run below reports `13.510 ms` per record, i.e. ~`135 s` of
> ingest by arithmetic). Publishing a number from an unfinished run would be inventing
> it, so the three shapes that did complete are published with their own parameters — and
> the `0.7.0` 10,000-record table is kept below as the historical record of that shape.
>
> **Premise corrected (FIND-673).** The footnote that excluded the lexical row claimed the
> suite's synthetic queries match **0 records**. On `0.9.0` they match: `token_0` returns
> the `doc-*000` family with real BM25 scores (`3.5993`, `3.1496`, …) while the control
> `zzzznotatoken` returns 0 hits. The lexical row is therefore published here — and at
> 2 000 records it is the **dominant** cost of the hybrid path, not an empty match.

<!-- BENCHMARK_METRICS_START -->
| Operation / Phase | Shape (records × dim, `top_k=10`) | p50 Latency | p95 Latency | p99 Latency | Throughput |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Ingestion (`PUT`)** | 300 × 32d, 30 q | **6.126 ms** | **8.895 ms** | **13.917 ms** | **152 ops/sec** |
| **Index Rebuild** | 300 × 32d, hybrid (HNSW + BM25) | **411.5 ms** | *N/A (single batch)* | *N/A (single batch)* | **729 ops/sec** |
| **Lexical Search (BM25)** | 300 × 32d, 30 q | **9.399 ms** | **19.116 ms** | **21.107 ms** | **106 qps** |
| **Vector Search (HNSW)** | 300 × 32d, 30 q | **2.033 ms** | **4.656 ms** | **15.247 ms** | **492 qps** |
| **Hybrid Search (RRF)** | 300 × 32d, 30 q | **18.334 ms** | **40.057 ms** | **42.133 ms** | **55 qps** |
| **Ingestion (`PUT`)** | 2 000 × 128d, 200 q | **6.264 ms** | **8.222 ms** | **13.065 ms** | **153 ops/sec** |
| **Index Rebuild** | 2 000 × 128d, hybrid (HNSW + BM25) | **1 506.4 ms** | *N/A (single batch)* | *N/A (single batch)* | **1 328 ops/sec** |
| **Lexical Search (BM25)** | 2 000 × 128d, 200 q | **112.334 ms** | **161.935 ms** | **332.975 ms** | **8.9 qps** |
| **Vector Search (HNSW)** | 2 000 × 128d, 200 q | **1.877 ms** | **11.200 ms** | **23.691 ms** | **533 qps** |
| **Hybrid Search (RRF)** | 2 000 × 128d, 200 q | **113.744 ms** | **147.434 ms** | **209.991 ms** | **8.8 qps** |
| **Ingestion (`PUT`)** | 5 000 × 128d, 200 q | **5.840 ms** | **8.587 ms** | **12.124 ms** | **168 ops/sec** |
| **Index Rebuild** | 5 000 × 128d, hybrid (HNSW + BM25) | **5 112.0 ms** | *N/A (single batch)* | *N/A (single batch)* | **978 ops/sec** |
| **Lexical Search (BM25)** | 5 000 × 128d, 200 q | **628.332 ms** | **1 036.583 ms** | **1 518.884 ms** | **1.6 qps** |
| **Vector Search (HNSW)** | 5 000 × 128d, 200 q | **2.464 ms** | **4.105 ms** | **5.210 ms** | **406 qps** |
| **Hybrid Search (RRF)** | 5 000 × 128d, 200 q | **585.727 ms** | **737.190 ms** | **968.987 ms** | **1.7 qps** |
<!-- BENCHMARK_METRICS_END -->

**Reading it against the `0.7.0` table below (same machine, different binary, different shape — compare directions, never ratios across shapes):**

- **Ingestion** p50 went `13.510 ms` → `6.264 ms` per record at 2 000 × 128d, i.e. ~`153` records/s vs the published `75` ops/s, and it stays flat through 5 000 (`5.840 ms`, `168` records/s). Both runs pay WAL + fsync per `PUT`.
- **Vector search** is flat in `n` and cheap: `2.033` / `1.877` / `2.464 ms` p50 at 300 / 2 000 / 5 000, p99 `5.210 ms` at 5 000. (The `23.691 ms` p99 in the 2 000 row is the outlier and was measured under compile load — the 5 000 row, same conditions, does not reproduce it.)
- **Lexical search is the defect this section was hiding.** p50 `9.399` → `112.334` → `628.332 ms` for 300 → 2 000 → 5 000 documents. Segmentation: 6.7× the data costs 12× (`300→2k` band, slope **1.31**), then 2.5× the data costs 5.6× (`2k→5k` band, slope **1.88**); the monomial through all three points is **1.49**. So the claim this data supports is **superlinear, accelerating in the last band** — with three points the global form is undetermined, and "quadratic" would be an over-read. A term in this corpus matches only ~`n/100` records, so this is not a big match set paying for itself.
- **Hybrid inherits the lexical leg**: `113.744` / `585.727 ms` p50 at 2 000 / 5 000 — it tracks the lexical row, not the vector row, the opposite of the `0.7.0` note ("dominated by its vector leg").
- **Rebuild** grows with `n`: `411.5 ms` (300) → `1 506.4 ms` (2 000) → `5 112.0 ms` (5 000); the `6.00 s` figure below was 10 000 records.
- **Why the 10 000 × 128d shape could not be published:** the suite issues `queries` requests per leg (the canonical command uses `1 000`, i.e. 3 000 queries). At the **measured** 5 000-record cost of `628 ms` p50 for one lexical query, the query loop alone exceeds the 15-minute budget — arithmetic on a measured number, not a measurement of the 10 000-record run.

**Throughput method:** search `qps` is derived — `qps = 1000 / p50_ms` (**indicative**, not a measured throughput; the report JSON emits latencies only); ingestion `ops/sec` is the JSON's `throughput_records_per_sec`, and rebuild `ops/sec` = records ÷ measured duration. Every run below uses the same method.

### Environment (Regla 11) — current runs

| Field | Value |
| :--- | :--- |
| Date | 2026-12-05 |
| OS | Windows 11 Pro (10.0.26200) |
| CPU | 12th Gen Intel Core i5-1235U (10c/12t) |
| RAM | 31.78 GB |
| Runtime | **CPython 3.14.7** (`python` on this machine's PATH) · `vantadb-py` **0.9.0** (installed `site-packages` wheel under `Python314` — **not** rebuilt from this tree; the workspace is `0.10.0`) |
| Machine load | **Two Rust compile lanes active during the runs.** Declared, because it inflates every latency here; the shapes are additionally not comparable with the 10 000-record table. |
| Dataset | Synthetic random unit vectors, seeded (`--seed 42`, the script default since `68f15efcf` / FIND-912) — same seed and shape reproduce the same corpus |
| Commands | `python benchmarks/vantadb_local_bench.py --size 300 --dim 32 --queries 30 --seed 42`<br>`python benchmarks/vantadb_local_bench.py --size 2000 --dim 128 --queries 200 --seed 42`<br>`python benchmarks/vantadb_local_bench.py --size 5000 --dim 128 --queries 200 --seed 42`<br>*`python` = CPython 3.14.7 here; the interpreter is part of the measurement — see the §3 note on the cp311/cp314 gap.* |
| Reports | Machine-local JSON (`metricas/benchmarks/…`, gitignored); the tables above are the published record |

### Previous run — 2026-09-30 (`vantadb-py` 0.7.0, historical)

> **Historical record of a `0.7.0` run.** Kept because it is the only 10 000 × 128d
> measurement published, and because the current section's numbers cite it. Do not
> present it as today's performance: the workspace is `0.10.0` and this shape has not
> been re-run since (see the attempt note above).

| Operation / Phase | Dataset / Configuration | p50 Latency | p95 Latency | p99 Latency | Throughput |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Ingestion (`PUT`)** | 10,000 records, 128d | **13.510 ms** | **18.153 ms** | **19.454 ms** | **75 ops/sec** |
| **Index Rebuild** | Hybrid rebuild (HNSW + BM25) | **6.00s** | *N/A (Single batch)* | *N/A (Single batch)* | **1,667 ops/sec** |
| **Vector Search (HNSW)** | 10,000 records, `top_k=10`, 128d | **2.372 ms** | **3.016 ms** | **3.329 ms** | **422 qps** |
| **Hybrid Search (RRF)** | 10,000 records, `top_k=10`, RRF Fusion | **5.593 ms** | **6.931 ms** | **12.025 ms** | **179 qps** |

> **† Lexical (BM25) row excluded from that run** on the then-observed premise that the
> suite's synthetic queries (`token_N keyword_N`) matched **0 records** (`p50 0.0082 ms`
> on an empty match). **That premise does not hold on `0.9.0`** — see the control above.
> Whether it holds on `0.7.0` was not re-tested; what is certain is that the exclusion
> note cannot be carried forward as if the queries never match.

| Field | Value |
| :--- | :--- |
| Date | 2026-09-30 |
| OS | Windows 11 (win32) |
| CPU | 12th Gen Intel Core i5-1235U (10c/12t) |
| RAM | 31.78 GB |
| Runtime | Python 3.11.9 (`.venv`) · `vantadb-py` 0.7.0 (release build, editable) |
| Dataset | Synthetic random unit vectors, 10,000 × 128d, `top_k=10` — generated in-process; the script was **unseeded** at that time |
| Command | `.venv/Scripts/python benchmarks/vantadb_local_bench.py --size 10000 --dim 128 --queries 1000 --output metricas/benchmarks/vanta_benchmark_report.json` |

The report JSON of that run is gitignored and machine-local — the table is its published record.

### Retired series — CI run 2026-08-12 (pre-SIMD)

> Superseded by the 2026-09-30 run above (itself now the historical `0.7.0` record); kept for provenance (different code era and hardware — **do not compare across the three series**). Full context: git history of this file.

| Operation / Phase | p50 Latency | p95 Latency | p99 Latency | Throughput |
| :--- | :--- | :--- | :--- | :--- |
| **Ingestion (`PUT`)** | 10.678 ms | 17.490 ms | 18.988 ms | 95 ops/sec |
| **Index Rebuild** | 93.51s | *N/A (Single batch)* | *N/A (Single batch)* | 107 ops/sec |
| **Lexical Search (BM25)** | 115.334 ms | 127.139 ms | 137.539 ms | 9 qps |
| **Vector Search (HNSW)** | 61.996 ms | 67.065 ms | 71.893 ms | 16 qps |
| **Hybrid (RRF)** | 179.810 ms | 191.805 ms | 211.059 ms | 6 qps |

---

## 🛠️ 3. Reproducing the Benchmark Locally

To reproduce these performance measurements locally and verify behavior on your own hardware:

```powershell
# 1. Build the Python bindings in release mode
maturin develop --manifest-path vantadb-python/Cargo.toml --release

# 2. Run the parameterized benchmark suite
#    The interpreter is part of the measurement: 3.14.7 does not behave like 3.11.9 (next note).
.venv/Scripts/python benchmarks/vantadb_local_bench.py --size 10000 --dim 128 --queries 1000 --seed 42 --output metricas/benchmarks/vanta_benchmark_report.json
```

This script will export a detailed report (gitignored, machine-local — regenerate with the command above) to `metricas/benchmarks/vanta_benchmark_report.json`. The report carries `meta` (seed, params, argv, environment) since `68f15efcf` (FIND-912), so a run explains itself without asking its author. `--seed` defaults to `42`; the synthetic queries (`token_N keyword_N`) **do** match on the current binary — see the control in §2 before excluding the lexical row.

> [!WARNING]
> **The interpreter is part of the measurement — cp311 and cp314 resolve different builds of the same `vantadb-py` 0.9.0.** Both carry version `0.9.0`, but they are different wheels: `.venv/Scripts/python` is **CPython 3.11.9** (`.venv`, `vantadb-py` 0.9.0 editable build) while `python` on this machine is **CPython 3.14.7** (`%APPDATA%\Python\Python314\site-packages`, 0.9.0 wheel). Re-running the **same command with the same installed binary** under both, the P2-01 reviewer measured lexical p50 of **`7.999` / `9.426` / `8.640 ms`** on 3.14.7 versus **`0.221` / `0.223` / `0.325 ms`** on 3.11.9 — ~**40×** lower. **The §2 tables were produced with CPython 3.14.7** (the `python` on PATH); a reader who runs them through `.venv/Scripts/python` will not reproduce them. Name your interpreter next to any number you publish from this suite.

---

## ⚠️ Limitations and Technical Considerations

1. **Synthetic Data:** Current tests run on random L2-normalized vectors (uniform distribution). Real-world index behavior may vary slightly with actual production datasets (e.g., real text/embeddings for RAG).
2. **Single-threaded Construction:** The ingestion and HNSW graph construction phase is currently single-threaded in the SDK API.
3. **Distance Metrics:** The current version is highly optimized for **Cosine Distance**.

---

## 🚀 4. Impact of Predictive Kernel Prefetching (SCALE-01)

This benchmark compares query latency on a persisted dataset under `VantaFile` with and without the predictive kernel prefetch optimization (`madvise(MADV_WILLNEED)` on Unix and `PrefetchVirtualMemory` on Windows).

<!-- PREFETCH_BENCHMARK_START -->
| Metric | Without Prefetch (A) | With Prefetch (B) | Improvement (%) |
| :--- | :--- | :--- | :--- |
| **Average Latency** | 2.043 ms | 1.910 ms | **6.5%** |
| **p50 Latency** | 1.807 ms | 1.865 ms | **-3.2%** |
| **p95 Latency** | 3.065 ms | 2.718 ms | **11.3%** |
| **p99 Latency** | 6.998 ms | 3.353 ms | **52.1%** |
| **Throughput (QPS)** | 489.4 qps | 523.6 qps | **+7.0%** |
<!-- PREFETCH_BENCHMARK_END -->

> Re-measured 2026-12-17 (Windows 11 Pro, Intel Core i5-1235U 12t, 31.78 GB RAM; installed `vantadb` Python 0.9.0): 5k vectors × 128d, 100 queries, seed 42, warmup queries excluded, each arm in its own process (`python benchmarks/prefetch_comparison.py --size 5000 --queries 100`; Rust probe in `tests/prefetch_benchmark.rs`). On this hardware prefetch shows **no material benefit**: the deltas are run-to-run noise, and the arm order is fixed A→B (B inherits a warmer OS page cache), so a "no benefit" result is the conservative reading. Do not read single-run absolutes or the p99 delta: three runs on this host spread p99 from ~2.6 ms to ~42 ms depending on machine load.
> The 2026-10-29 table (31.1% mean improvement) is **RETRACTED**: the harness never exported `VANTADB_PREFETCH=enabled` for the active arm, and the prefetch mode is a one-shot `OnceLock` read at open, so both arms measured the same (default `Disabled`) mode. Fixed in FIND-666: the harness sets the env before opening and runs each arm in its own process; warmup vectors are excluded from the measured set. The caveat that asked the operator to pass `VANTADB_PREFETCH=enabled` by hand is obsolete.

---

## 🚀 5. Impact of Loop and HNSW Distance Optimization (Phase 2)

This benchmark documents performance and build times on the standard **SIFT1M** dataset (10K and 100K scales, harness `tests/certification/competitive_bench.rs`; dataset shape verified by `tests/certification/sift_validation.rs`) after applying Phase 2 improvements:

1. **O(M²) Stack Cache in select_neighbors:** Complete elimination of redundant `HashMap` lookups (`self.nodes.get`) in the diversity loop.
2. **Squared Euclidean in Traversal:** Removal of `.sqrt()` from the hot path.
3. **SIMD vmovups Load:** Contiguous aligned/unaligned vector load via `try_from` into `f32x8` registers.

### Comparative Build and Search Results (SIFT1M — 100K Subset)

| Scale | Configuration | Metric | Build (Before) | Build (After) | Speedup | p99 Latency | Avg QPS |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **100K** | Balanced Cos | Cosine | 139.4s | **63.7s** | **2.18x** | 441.2 µs | 3,636 |
| **100K** | High Recall Cos | Cosine | 390.8s | **182.2s** | **2.14x** | 1,231.8 µs | 1,379 |
| **100K** | Balanced L2 | Euclidean | 191.4s | **68.4s** | **2.80x** | 671.4 µs | 3,270 |
| **100K** | High Recall L2 | Euclidean | 462.2s | **194.5s** | **2.37x** | 1,183.6 µs | 1,353 |
| **100K** | High Recall L2 Mmap | Mmap Euclidean | 411.2s | **189.8s** | **2.16x** | 1,094.8 µs | 1,438 |

*Certified on hardware (2026-07-21): AMD Ryzen 12-Core @ 3.5GHz, built with `-C target-cpu=native`.*

---

## 🚀 6. Batch Search Performance (`search_batch`) in Python SDK

Batch search (`search_batch()`) in the SDK (`benchmarks/batch_vs_sequential_bench.py`, which also verifies `search_batch_requests` parity under `INV-008-B`) amortizes PyO3 FFI boundary costs by performing the transfer in a single call from the Python environment, eagerly releasing the **GIL** and executing the HNSW index traversal in parallel across multiple cores with **Rayon**.

### Comparative Micro-Benchmark Results (5,000 records, 128d, Batch Size: 100)

| Search Mode | Total Time (100 queries) | Avg Latency per Query | Speedup | Latency Reduction |
| :--- | :---: | :---: | :---: | :---: |
| **Sequential (`db.search()`)** | 973.68 ms | 9.73 ms | *Baseline* | *N/A* |
| **Batch (`db.search_batch()`)** | **243.01 ms** | **2.43 ms** | **4.01x faster** | **75.0%** |

*Note (Regla 11 scope): single-iteration micro-benchmark on synthetic 128d vectors (`seed=42`, `python benchmarks/batch_vs_sequential_bench.py`) recorded on the historical pre-SIMD Python-SDK baseline without a separate hardware table — read the **4.01x relative FFI/GIL amortization ratio**, not the absolute millisecond figures.*

---

## 🚀 7. Competitive Benchmark vs LanceDB & Chroma

This benchmark compares **VantaDB** directly against **LanceDB** and **ChromaDB** in ingestion, latencies, precision (Recall), and idle memory footprint.

> Retrieval **quality** on a real text corpus (recall@k vs human qrels, BEIR SciFact) is §21 — a different metric from the vector-dataset `Recall@10` below (exact-kNN fidelity); the numbers are not comparable.

* **Execution Date**: 2026-10-30 (re-run with current harness; supersedes the 2026-06-06 run below)
* **Dataset Configuration**:
  * **Name**: `glove-100-angular`
  * **Ingested Size**: 10000 records
  * **Vector Dimension**: 100
  * **Evaluated Queries**: 100
  * **Metric**: `cosine`
  * **Neighbors (Top-K)**: 10
* **Env (Regla 11)**: Windows 11 · i5-1235U (12t) · 31.78 GB · Python 3.11.9 ·
  vantadb-py 0.8.0 · lancedb 0.33.0 · chromadb 1.5.9 · qdrant-client (embedded,
  no docker) · numpy 2.4.6. Machine-readable:
  `metricas/benchmarks/competitive-benchmark.json` (schema v1).
* **Reproduce**: `python benchmarks/competitive_bench.py --dataset glove-100-angular --size 10000 --queries 100 --engines vanta,lance,chroma,qdrant --yes`
  (LanceDB cell re-measured separately with `IVF_HNSW_FLAT`, see note).

### Comparative Table (2026-10-30)

| Engine   |   Ingest QPS | Index Time (ms)   |   Query QPS |   Latency p50 (ms) |   Latency p99 (ms) | Recall@10   |   Peak RSS (MB) |   Delta RSS (MB) |
|----------|--------------|-------------------|-------------|--------------------|--------------------|-------------|-----------------|------------------|
| VantaDB  |        449.5 | 6524.8            |       288.6 |              3.375 |              4.635 | 100.00%     |           347.1 |             -2.6 |
| LanceDB (IVF_HNSW_FLAT) | 114956 |     497.1        |       256.4 |              3.657 |              5.838 | 83.60%      |           297.9 |             39.8 |
| ChromaDB |       1971   | N/A (Inc)         |       525.7 |              1.83  |              2.76  | 95.20%      |           316.9 |             26   |
| Qdrant   |         66.5 | N/A (Inc)         |       208.5 |              4.583 |              7.804 | 100.00%     |           340   |             43.8 |

*Note: LanceDB and ChromaDB's incremental-HNSW use their native C/C++ wrappers integrated in Python. VantaDB runs through its PyO3 FFI bindings (`vantadb`) consuming the memory-mapped (`mmap`) Rust core.*

**Reading.** Query QPS: Chroma 525.7 > VantaDB 288.6 > Lance 256.4 > Qdrant 208.5;
Recall@10: VantaDB 100% = Qdrant 100% > Chroma 95.2% > Lance 83.6% (IVF
partitioning cost at nprobes=32). LanceDB ingest is a bulk append (index built
separately in 497 ms); VantaDB ingest includes the indexed path.
**LanceDB methodology note:** the harness default (`IVF_PQ`, 8 sub-vectors)
measured 23.30% on the same data (2026-10-30, reference only in
`metricas/benchmarks/competitive-benchmark.pq-ref.json`) — lossy compression,
not comparable with full-precision HNSW cells, so the table carries the
`IVF_HNSW_FLAT` (m=20, ef_construction=300) re-measurement.

### Retired: run 2026-06-06 (different harness era, not comparable)

| Engine   |   Ingest QPS | Index Time (ms)   |   Query QPS |   Latency p50 (ms) |   Latency p99 (ms) | Recall@10   |   Peak RSS (MB) |   Delta RSS (MB) |
|----------|--------------|-------------------|-------------|--------------------|--------------------|-------------|-----------------|------------------|
| VantaDB  |        598.3 | 16039.9           |        24.3 |             39.74  |             58.245 | 24.50%      |           236.5 |             91.7 |
| LanceDB  |     114583   | 602.2             |       320.5 |              2.653 |              6.98  | 13.90%      |           344.2 |             97.2 |
| ChromaDB |       3886   | N/A (Inc)         |       978.6 |              0.941 |              3.349 | 24.10%      |           253.5 |             39.1 |

Retired because: pre-BENCH-01 ingest timer (included client build + payload
prep), old HNSW defaults on all engines, no Qdrant cell. Kept as record; do
not subtract or divide between runs.

---

## 8. Embedding Models Comparative Bench (EMB-07) — corrida de 9 modelos (8 <=3GB + Qwen3)

Comparativa **ingest 1k EN+ES, QPS, recall@10, RSS, p50 embed** para los 9 modelos medidos en esa corrida (3 EN / 3 ES / 3 Combined). Qwen3 solo con `--include-exception` (16 GB, GPU).

> **Alcance:** los números de esta tabla son de la corrida del **2026-08-28**, cuando `embeddings/manifest.json` tenía 9 modelos. El manifest actual tiene **10** (`embeddinggemma-2` se añadió después), y `embeddinggemma-2` no aparece en la tabla porque no se midió en esa corrida. Qwen3 fila con `exception` — solo incluida con `--include-exception` (HF only, GPU, `trust_remote_code=True`, Matryoshka 4096→1024). Sin flag, el bench corre hoy **9 modelos** (los 10 del manifest menos la excepción >3 GB; CI-friendly).

* **Fecha**: 2026-08-28 (dummy determinístico, sin descarga ONNX/HF — `benchmarks/embed_bench.py` fallback)
* **Inferencia real desde 2026-10-30**: `try_real_embed` ejecuta `session.run` ONNX (mean-pool + L2) cuando el modelo está en `embeddings/models/` (validado: all-MiniLM-L6-v2, 384d, norma 1.0, p50 ~313 ms, recall@10 0.2 real). La tabla de arriba sigue siendo la corrida dummy del 28-08; re-correr hoy da latencias/recall reales y el JSON marca `embed_real` + `vantadb_fallback` por modelo.
* **Entorno (Regla 11)**: fallback dummy determinístico — dataset seed 42 + embedding por hash (`sha256`) del texto: sintético por diseño, no depende del CPU; reproducible run-to-run con los comandos de abajo.
* **Dataset**: `tiny-en-es-1k` — 1000 docs sintéticos (500 EN + 500 ES), 12 queries (5 EN + 5 ES + 2 cross `hola mundo`/`hello world`), dim por modelo
* **Métricas por modelo**: ingest QPS (docs/s con embed incluido), p50 embed (ms), QPS (queries/s), p50 query (ms), recall@10 (brute-force exact vs HNSW), RSS peak/delta (MB), multi cosine `hola mundo` vs `hello world` (validación ES: >0.60 para combined/es, <0.50 para EN-only)

### Tabla comparativa (dummy fallback — valores reproducibles con `benchmarks/embed_bench.py`; con modelos reales ONNX/HF las latencias y recall varían)

| model | dim | group | ingest QPS | p50 embed (ms) | QPS | p50 q (ms) | recall@10 | RSS (MB) | multi cos |
|---|---|---|---|---|---|---|---|---|---|
| bge-small-en-v1.5 | 384 | en | 69.4 | 0.77 | 1493.3 | 0.67 | 1.000 | 106.1 | 0.024 |
| all-MiniLM-L6-v2 | 384 | en | 71.0 | 0.77 | 839.6 | 1.19 | 1.000 | 110.2 | 0.024 |
| bge-base-en-v1.5 | 768 | en | 65.1 | 1.54 | 1017.8 | 0.98 | 1.000 | 123.9 | 0.047 |
| jina-es-v2-base | 768 | es | 68.7 | 1.54 | 999.1 | 0.98 | 1.000 | 130.6 | 1.000 |
| paraphrase-multilingual-MiniLM-L12-v2 | 384 | es | 70.1 | 0.77 | 1470.4 | 0.67 | 1.000 | 111.7 | 1.000 |
| distiluse-multilingual | 512 | es | 66.9 | 1.02 | 1050.9 | 0.97 | 1.000 | 123.6 | 1.000 |
| multilingual-e5-small | 384 | combined | 71.9 | 0.77 | 1471.5 | 0.69 | 1.000 | 119.9 | 1.000 |
| bge-m3 | 1024 | combined | 59.1 | 2.05 | 1116.8 | 0.84 | 1.000 | 142.7 | 1.000 |
| qwen3-embedding-8b | 4096 | combined | 49.8 | 8.19 | 432.5 | 2.32 | 1.000 | 247.8 | 1.000 |

> Qwen3 fila con `exception` — solo incluida con `--include-exception` (HF only, GPU, `trust_remote_code=True`, Matryoshka 4096→1024). Sin flag, el bench corre hoy **9 modelos** (los 10 del manifest menos la excepción >3 GB; CI-friendly).

### Comando reproducible (Regla 11)

```bash
# recomendado (2 modelos, ~5s, sin Qwen3)
python benchmarks/embed_bench.py --models multilingual-e5-small,bge-m3 --dataset tiny-en-es-1k --output metricas/embeddings/embed_bench_report.json

# 9 modelos CI-friendly (sin excepción >3GB)
python benchmarks/embed_bench.py --models all --skip-exception --dataset tiny-en-es-1k --output metricas/embeddings/embed_bench_report.json

# 10 modelos completo (requiere --include-exception, 16 GB Qwen3)
python benchmarks/embed_bench.py --models all --include-exception --dataset tiny-en-es-1k --output metricas/embeddings/embed_bench_report.json

# offline check-only (sin vantadb ni modelos, dummy determinístico)
python benchmarks/embed_bench.py --models multilingual-e5-small --dataset tiny-en-es-1k --size 100 --no-vantadb --output metricas/embeddings/embed_bench_report.json

# ayuda
python benchmarks/embed_bench.py --help
```

### Reporte JSON

`metricas/embeddings/embed_bench_report.json` (gitignored) — schema por modelo:

```json
{
  "meta": {"dataset":"tiny-en-es-1k","docs":1000,"queries":12,"models_run":9,"manifest_version":1},
  "results": [{"id":"multilingual-e5-small","dim":384,"group":"combined","ingest_qps":71.9,"embed_p50_ms":0.77,"query_qps":1471.5,"recall_at_10":1.0,"rss_peak_mb":119.9,"multi_cosine_hola_hello":1.0}, "..."]
}
```

Ver `embeddings/manifest.json` como source-of-truth (rev pinned, dims, ONNX path, langs, licencias, grupos 3/3/4 — el mínimo verificado por `embeddings/verify.py --check` es 3/3/3) y `embeddings/verify.py --check` para validación estructural.

### Notas de performance (observabilidad)

* **p50 embed** escala lineal con dim (384→0.77 ms dummy, 1024→2.05 ms, 4096→8.19 ms en CPU M1 sintético; ONNX real: ~10 ms/512t para `e5-small`, ~80 ms para `bge-m3`, GPU para Qwen3).
* **QPS** inverso a dim y a nº docs (HNSW brute-force en fallback; con `vantadb` HNSW real el QPS es 2–5× mayor).
* **RSS** crece con dim y modelos cargados (384d ~105 MB, 1024d ~143 MB, 4096d ~248 MB en bench sintético).
* **recall@10 = 1.0** en dummy fallback (pred == exact por construcción); con ONNX/HF reales y `vantadb` HNSW el recall refleja calidad del índice.
* **Multi cosine** valida soporte ES: `combined`/`es` deben dar >0.60 (`hola mundo` ≈ `hello world`), `en`-only <0.50; el dummy lo fuerza por diseño (`TRANSLATION_CANON`).
* **embeddinggemma-2 (2026-10-30):** el ONNX de `onnx-community` exige slots
  multimodales (`image/video/audio_features`); en texto-solo se alimentan con
  ceros (0, 512) y se lee `sentence_embedding` directo (ya normalizado).
  Validado smoke `--size 2`: `embed_real=true`, hola/hello = 0.918 (real, no
  dummy). Sesion ORT cacheada por modelo (load-once). Republicacion completa
  de §8 con los 9 modelos pendiente (run pesado, tras el commit).

---

## 9. Score Semantics Micro-Bench (RES-05) — `scores_semantics`

> **Source of truth:** `benches/scores_semantics.rs` (RES-05 follow-up `src/api/scores.rs`).
> Reuse `benches/common/mod.rs:apply_fixed_profile` (warmup 3s, measure 5s) — same as `canonical_p99`.
>
> **Reproduce (Regla 11):**
>
> ```powershell
> cargo bench -p vantadb --bench scores_semantics
> # quick compile-only
> cargo bench -p vantadb --bench scores_semantics --no-run
> ```

Micro-bench puro `f32` — sin alloc, inline O(1). Mide overhead de helpers centralizados que cierran FND-06 H3 (`1.0 - s/2.0` duplicada en adapters):

| Bench | Operación | Tamaño batch | Expected |
| :--- | :--- | ---: | :--- |
| `rrf_wire_10k` | `rrf_contribution(Some(rank), None)` | 10k | ~5–15 ns/op |
| `rrf_0based_10k` | `rrf_contribution_0based(rank, None)` | 10k | ~5–15 ns/op |
| `cosine_distance_to_similarity_10k` | `1 - d` | 10k | ~2–5 ns/op |
| `cosine_distance_to_similarity_clamped_10k` | `clamp(0,2) + 1-d` | 10k | ~3–7 ns/op |
| `cosine_similarity_to_distance_10k` | `(1-s).clamp(0,2)` | 10k | ~3–7 ns/op |
| `cosine_distance_to_relevance_10k` | `(1-d/2).clamp(0,1)` | 10k | ~4–8 ns/op |

**Lectura:**

- Todos O(1) por iteración; el bench agrega 10k iteraciones con `black_box` para evitar elisión del optimizador.
- Baseline para validar que migrar adapters a helper centralizado no infla: si `perf` en profiling muestra hot path, upgrade a batch SIMD está documentado como `ponytail: batch SIMD if hot path` en `src/api/scores.rs` y `benches/scores_semantics.rs`.
- Dataset determinístico xorshift seed `0x9E37_79B9_7F4A_7C15`, distancias `[0,2)` — idéntico run-to-run.

---

## 📦 10. Node.js Bindings: vantadb-node (napi) vs vantadb-ts (WASM) — PERF-BENCH-01

> **Superseded for side-by-side comparison by [§16](#16-ab-vantadb-node-native-napi-vs-vantadb-ts-wasm--perf-bench-01):** this initial `2026-08-30` sandbox run ran under `bun 1.3.14` (where the WASM side could not initialize) at `10k × 1536d`, on **`0.5.0`** prebuilt bindings — historical, not re-run on the current binary (workspace `0.10.0`). For the complete paired Node ≥22 A/B run across both `vantadb-node` and `vantadb-ts` (`search_hybrid` improved from `1869 ms` to `115.07 ms` native / `290.98 ms` WASM at `2k × 384d`), see **§16** below.
>
> **Source of truth:** `vantadb/native/bench/bench-abi.mjs` (extended 2026-08-30 with per-op p50/p95/p99 percentiles).
>
> **Reproduce (Regla 11 — medición antes de decidir):**
>
> ```bash
> # canónico (pre-mortem Fallo 2: dataset determinístico seed 42)
> # Reducido aquí a 10k × 1536d × 100q por budget wall en este sandbox (bun);
> # la shape completa (100k × 1536d × 1k) es válida con Node ≥22 + release build (~5-10 min).
> bun vantadb/native/bench/bench-abi.mjs --backend native --records 10000 --dim 1536 --searches 100
> ```
>
> **Fairness caveat (by design, not a bug):** `vantadb-node` (napi) usa persistent fjall storage on disk → paga fsync; `vantadb-ts` (WASM) en Node usa engine in-memory (Node no tiene OPFS). Comparar la rama WASM en el browser (con OPFS/IDB) es justo; en Node, el native siempre será más lento en insert por fsync.
>
> **Limitación del sandbox (2026-08-30):** este ambiente corre bajo **bun 1.3.14** (Node 22+ no instalado). Bun no soporta ESM `import ... from "*.wasm"` desde paquetes npm sin plugin, por lo que la rama WASM falla en init (`wasm.vantadb_new undefined`). La rama nativa sí corrió completa. El comando canónico para la rama WASM es **Node ≥22**, donde `vantadb-ts` corre sus tests OK via vitest con `server.deps.external: [/vantadb/wasm/]` (ESM wasm nativo de Node 22+).

### Resultados medidos — vantadb-node (napi native)

Dataset canónico: **10 000 inserts × 1536d + 100 search queries**, seed 42, top_k=10, namespace `bench`.

**Resumen one-liner (Regla 11):** `vantadb-node` insert p99 1241.61 ms · search_vector p99 17.33 ms · search_hybrid p99 2030.11 ms (10k × 1536d × 100q, seed 42, bun 1.3.14, Win11 i5-1235U).

| Operación | p50 (ms) | p95 (ms) | **p99 (ms)** | mean (ms/op) | throughput |
| :--- | ---: | ---: | ---: | ---: | ---: |
| **`vantadb-node` insert** (putBatch × 100 batches) | 731.01 | 1184.18 | **1241.61** | 706.08 | 1.4 rec/s |
| **`vantadb-node` search_vector** (cosine, top_k=10) | 6.90 | 9.44 | **17.33** | 7.36 | 136 ops/s |
| **`vantadb-node` search_hybrid** (vector + BM25 text + RRF) | 1869.12 | 1934.96 | **2030.11** | 1889.32 | 0.5 ops/s |

**Lectura:**

- **insert** está dominado por fsync + HNSW build en el batch: ~700 ms para 100 records (≈ 7 ms/record). p99 ≈ 1.24 s refleja el batch más lento (último del warmup del HNSW graph).
- **search_vector** está en el rango esperado para HNSW con 1536d en dataset chico: p50 7 ms, **p99 17 ms** — el p99 captura el cold path (recorrido del HNSW hasta hoja más lejana).
- **search_hybrid** paga el costo de **materializar snippets + BM25 + RRF** por cada hit (top_k=10) en cada query. No es comparable al search_vector puro sin esa sobrecarga — está documentada como `search_hybrid` distinto. A 10k vectores el corpus BM25 se cachea en RAM, pero la materialización de snippets por hit domina.

> ⚠️ **La lectura de `search_hybrid` de esta sección era incorrecta.** El
> mecanismo real, medido el 2026-11-29 (`FIND-668`): la pata léxica hidrataba
> **el matching set entero** (un `get_many` con todos los `node_id` del término,
> 10 000 en el probe) y `get_many` registra co-access con **todos** esos ids en
> una tabla **cuadrática** (`src/cache_warmer.rs:131`) → 50 M de pares por
> query. No eran snippets ni N-API: era la cantidad de candidatos. Ver
> §15/§16 para los números antes/después y `docs/dev/tasks/FIND-668.md` para el
> mecanismo.


### Comparación tamaño binario (ambos prebuilt, 2026-08-30)

| Backend | Artefacto | Tamaño |
| :--- | :--- | ---: |
| **`vantadb-node` napi** | `vantadb/native/vantadb_native.win32-x64-msvc.node` | **4.51 MB** |
| **`vantadb-ts` WASM** | `vantadb/wasm/pkg/vantadb_wasm_bg.wasm` | **1.35 MB** |
| `vantadb-ts` JS glue | `vantadb/ts/dist/*.js` (sin source maps) | 0.13 MB |

Lectura: el `.node` nativo es ~3.3× más grande que el `.wasm` (4.5 MB vs 1.35 MB), pero el WASM paga el costo de cold-start (`init()` async + compilación streaming del módulo ~50-150 ms en Node 22+, hasta ~500 ms en browser). El native está precompilado y carga instantáneo.

### Posicionamiento (decisión tomada: native primario en Node, condicionada a números)

**Decisión:** en runtimes Node.js, **`vantadb-node` (napi native)** es el backend primario. Razones medidas:

1. **No hay cold-start WASM** en `.node` (precompilado). En serverless/edge functions el cold-start WASM es prohibitivo.
2. **Persistent storage real** (fjall + WAL) en Node, mientras WASM en Node es in-memory puro (no OPFS disponible).
3. El `.node` (4.5 MB) es justificable en server-side; el `.wasm` (1.35 MB) gana en bundle size del lado browser.

**Limitaciones declaradas (Regla 11 — claim sin fuente reproducible no existe):**

- Los números de **insert** están dominados por fsync — en benchmarks no-persistentes (WASM browser con OPFS) la comparativa justa requiere medir allá, no acá.
- Los números de **search_hybrid** son sensibles a la implementación del materializador de snippets (cambia entre versiones); no usar para claims de posicionamiento, sí para detectar regresiones.
- **WASM side no se midió en este run** (limitación de sandbox — ver arriba). Decisión posicional se mantiene **condicionada** al run completo en Node ≥22.

### Entorno (Regla 11)

| Campo | Valor |
| :--- | :--- |
| Fecha | 2026-08-30 |
| OS | Windows 11 (NT 10.0.26200) |
| CPU | 12th Gen Intel Core i5-1235U (10c/12t) |
| RAM | 31.78 GB |
| Runtime | bun 1.3.14 (Node 22+ no instalado en sandbox) |
| VantaDB version | 0.5.0 (vantadb-node + vantadb-ts, ambas prebuilt) |
| Dataset seed | 42 (determinístico, hardcoded en `vec(VEC_SEED=42)`) |
| Storage | vantadb-node: persistent fjall tempdir; vantadb-ts: in-memory |

### Próximos pasos para medición WASM completa

1. Instalar Node ≥22 (Node 22+ soporta ESM `.wasm` nativo desde npm packages).
2. Re-correr con `--backend native,wasm` para obtener las 2 ramas.
3. Publicar tabla comparativa completa en esta sección (p50/p95/p99 lado a lado).
4. Re-evaluar decisión posicional con números reales WASM.

---

## 11. Consumo Guard — Anti-regresión (GOV-B3)

> **Guard:** `cargo bench -p vantadb --bench canonical_p99 --no-run` debe compilar sin error. Protege contra regresión de consumo (memoria/vec, p99 latency, heap) detectando cambios que rompen el bench canónico.

**Baseline canónico (Regla 9):** `benches/canonical_p99.rs` — 100k vectores GloVe-100d (reales, normalizados) + 1000 queries held-out con ground truth exacta, insert + search p50/p95/p99 + recall@10. Desde 2026-10-29 reemplaza al corpus sintético seed-42 1536d (queries = dataset, recall optimista). Measured 2026-10-29 (Windows dev, `-j 1`): **insert 176.3 s · search p50 0.8036 / p95 1.1253 / p99 1.4446 ms · recall@10 0.9046**. That is a developer-machine measurement, **not** the comparator's baseline: the machine-readable baseline is the one the CI job persists for itself (see "Corpus and baseline identity" below). §1 Stress Protocol remains the separate certified series (different scope — do not mix).

**Huella de RAM (U-143):** con `glove-100` (100k × 100d `f32`), `train.f32` pesa **40 MB** en disco; al materializar `to_vecs()` + `CPIndex` + grafo HNSW (`m=16, m_max0=32`) en memoria, se estima un pico de **~150–300 MB** (recomendar **≥ 2 GB libres** en host/runner). El corpus legado `100k × 1536d` ocupaba **614.4 MB** por copia cruda (`~1.2+ GB` entre `vectors` y `CPIndex` antes del grafo).

**Contrato consumo guard:**

```powershell
cargo bench -p vantadb --bench canonical_p99 --no-run
Select-String -Path "docs/user/operations/BENCHMARKS.md" -Pattern "consumo guard" | Measure-Object Count # >=1
Select-String -Path "benches/canonical_p99.rs" -Pattern "consumo guard" | Measure-Object Count # >=1
Select-String -Path "dev-tools/verify.ps1" -Pattern "consumo guard" | Measure-Object Count # >=1
```

**Política anti-regresión:**
- Cada PR que toque `src/index/`, `benches/`, `Cargo.toml` debe ejecutar `cargo bench -p vantadb --bench canonical_p99 --no-run` en CI (compile-gate, no timed run en fast gate).
- Regresión p99 >10% vs baseline (the job's persisted baseline + the canonical numbers above) requiere ADR o revert (Regla 9 — medir antes/después). `benchmarks/criterion_baseline.json` is the baseline of the `certification.yml`/`analyze` families, **not** of `canonical_p99`.
- **Enforcement status (Q5, resolved 2026-12-16 by `FIND-394`): the PR gate is the compile-gate; no timed run is added.** The `>10%` policy stays EVALUATED in `nightly.yml` job `bench-informational` (schedule/dispatch only) and never blocks the PR; on regression the workflow opens a `benchmark, regression` issue (the contract's "informational-opens-issue" form). Reasons, measured:
  - **Cost eats the PR budget for no PR signal.** The criterion filter (`-- search_1000_queries_glove100d`) selects benchmark functions only: `benches/canonical_p99.rs:140` builds the 100k index unconditionally and the untimed recall block (`:142-192`) still runs. Floor = dataset provisioning (the GloVe corpus is gitignored; the PR job does not provision it) + the insert cost above (~3 min on a dev box, more on a CI runner) + the search group (warmup 3 s / measure 5 s, `benches/common/mod.rs:43-49`) → it consumes most or all of the <5 min PR budget; the full bench needs ~29 min of sampling (`nightly.yml:543-547`), and `nightly.yml:528-533` already documents the "slow gate → nightly lane" move (`CI_POLICY.md` §2b). `dev-tools/verify.ps1:728-736` made the same call locally (compile the benches, never run them).
  - **There is no comparator at PR time.** The branch-scoped baseline is restored only in `bench-informational` (`nightly.yml:581-586`), and `criterion_baseline.json` is another family (line above). The instrument itself spreads 7-9% between runs on one host (max/min 9.9%, below) against a 10% band, and cross-host numbers are not comparable (§20) → a PR run would mostly report its own noise as a regression.
  - **What the compile-gate does catch:** the bench no longer compiling (API/type drift) — deterministic, and the only verdict a PR can carry without a PR-time baseline.
  - **Ceiling, declared:** a fine p99 regression is seen by the nightly issue or after merge, not on the PR. Promoting the nightly policy to a blocking gate, or changing the band, remains the owner's decision (`BENCH-BAND`) and is not implied here.
- `dev-tools/verify.ps1` incluye `consumo guard` compile-check como step adicional (ponytail: solo `--no-run`, sin bench timed en gate rápido).

### Corpus and baseline identity (FIND-720)

`canonical_p99` labels embed the corpus they measured (`insert_100k_glove100d`,
`insert_100k_1536d`). That is deliberate: a baseline may only be compared
against the same corpus, because 1536d and 100d timings differ by roughly 4x and
a cross-corpus comparison would report a fake improvement. So **which corpus a
branch measures decides which baseline it can use**:

| Branch | Corpus measured | Labels emitted | Baseline used by the comparator |
|---|---|---|---|
| `develop` (canonical since `2b821184a`, 2026-10-29) | GloVe-100 real, 100k x 100d | `canonical_p99/insert_100k_glove100d`, `canonical_p99/search_1000_queries_glove100d` | the job's own, persisted between runs |
| `main` (until the next `develop` -> `main` merge) | synthetic seed-42, 100k x 1536d — **superseded** | `canonical_p99/insert_100k_1536d`, `canonical_p99/search_1000_queries_1536d` | its own, same mechanism |

How that baseline works (`nightly.yml` job `bench-informational`):

- **Where it lives.** `actions/cache` on `metricas/benchmarks/baseline`, key
  `bench-p99-baseline-<run_id>` with `restore-keys: bench-p99-baseline-`. A
  rolling cache: entries are immutable, so the unique key writes a new one and
  the prefix restores the newest. Caches are branch-scoped, so `main`'s 1536d
  lineage and `develop`'s GloVe-100d lineage cannot be compared against each
  other.
- **How it is seeded.** The first run per lineage finds no cache: every label
  lands in `new_benchmarks`, and the job then promotes that same run's report to
  become the baseline. Comparability — and therefore the ability to fire —
  starts on the **next** run. Nothing is ever seeded from a developer machine
  (§20 measured 1.7x-2.4x cross-VM spread; that is noise, not a baseline).
- **When it is not re-seeded.** Any run that compared (stable, regression or
  improvement) keeps the existing baseline. Adopting every run would make a slow
  regression invisible by construction.
- **Where the versioned file fits.** `benchmarks/criterion_baseline.json` is
  written by `certification.yml` job `analyze` (`update-baseline` + commit) for
  the `hnsw_pure` / `hybrid_queries` / `high_density_search` families. The
  `canonical_p99` job never writes it and only reads it as a cold-cache seed.
  Sharing one slot between two producers with disjoint labels is what made the
  gate structurally silent (FIND-720: `stable_count: 0`, `has_regression: false`
  on runs 44228761011 and 44228771621).
- **Audit trail (Regla 11).** The baseline a run actually used is uploaded with
  the `canonical-p99-results` artifact (30-day retention) next to the report and
  the comparison JSON, so a published number can be traced to the baseline it
  was compared against.

`REGRESSION_THRESHOLD` in `scripts/bench_regression.py` is **10%** (raised from
5% on 2026-11-25, `BENCH-BAND`). The band is set above the noise this comparator
actually shows, not at it: two measured runs of the same 1536d bench, same
branch, 5h20m apart, differ by 7-9% (`766984.4 -> 698162.6 ms` insert,
`4260.7 -> 3958.1 ms` search). At 5% both sides of that spread were reported, so
a run that only saw its own noise could not land in `stable`.

That single band is a simplification, and it is calibrated on the two
`canonical_p99` families (insert, search) only. The hybrid/vector families of
[§20](#operator-state-and-the-attribution-verdict-2026-11-25-find-233) spread
16.7-42.2% *inside one job on one VM*, so 10% would still fire on their noise if
this comparator ever measured them. The band also sits at the edge of its own
primary source: the same pair of runs, measured max/min instead of delta-vs-first,
is a 9.9% spread.

Known ceiling: at 10% a real 8% regression reads as `stable`, and in
`certification.yml` job `analyze` it no longer blocks the nightly baseline
promotion — that promotion is gated on `has_regression`, so an 8% regression
would be baked into the baseline instead of flagged. Both lanes are
informational; this is the price of a band that means something.

So `stable_count > 0` is not the number to watch; **empty `new_benchmarks`** is.
Read any `has_regression: true` against that spread before filing a finding.

### Comparability guard (FIND-665)

A stored baseline is only compared when it is a real measurement of the same
host. `scripts/bench_regression.py` treats a baseline as **empty** (every label
reported as `new_benchmarks`, never as a regression) and prints a `::notice::`
when:

- it is a **PLACEHOLDER** seed that was never measured (`"placeholder"` in the
  description, or `metadata.commit == "TBH-02-initial-seed"`), or
- it was captured on **another host** (`metadata.host` differs from the current
  OS/arch; a baseline without `host` is legacy and is still compared).

`extract` and `update-baseline` record `metadata.host`; `--fail-on-placeholder`
turns the first case into an explicit exit 2, and the JSON comparison carries
`baseline_ignored` with the reason. Why: comparing real numbers against invented
ones fabricates verdicts (the seed had `hnsw_pure/insert_10k` at 1.85 s against
21.8 s measured), and a fabricated `has_regression` blocks the promotion of the
baseline in `certification.yml` job `analyze` (`:1161`) - the gate locks itself.
Why host-scoped: the spread of this instrument is 7-9% on the same branch
(16.7-42.2% for the vector/hybrid families, §20), so another machine's numbers
are noise, not a reference.

The versioned baseline is a capture of the programs that are faithful on the
capturing host (`hnsw_pure`, `hybrid_queries`, `stress_test`; 2026-12-16,
Windows 11 / i5-1235U). `high_density` is not captured: outside CI it seeds 1M
nodes, and with `CI=true` its spam group requests `sample_size(3)`, below
criterion's minimum of 10. Labels with no baseline row are reported as new (they
cannot fire a regression) until the scheduled `analyze` promotion replaces the
file with the runner's own capture.

The capture is honest about its own noise: `std_dev` (a lower bound of the
run-to-run spread) over the mean is 23.7% for `hnsw_pure/search_10k`, 20.3% for
`memory vector-only`, 17.0% for `hybrid rrf`, 16.3% for `text-only bm25` and
11.7% for `Point Lookup Valido` - five of the seven labels sit above the 10%
band (`insert_10k` is 3.5%, the bloom reject 8.1%). On this host those five can
report their own noise as `warning`/`critical`, and a `has_regression` from
them blocks the promotion (`certification.yml:1161`). The band is not changed
here: it is an owner decision (`BENCH-BAND`, Q5), and a per-family band or a
per-label `informational` treatment needs that OK.

### Allocator A/B — `canonical_p99` (FIND-215, 2026-12-14)

`jemalloc` / `custom-allocator` stay **opt-in**: neither is in `[features] default`.
No number meeting the bar for a default exists on this host — mimalloc did not
clear the 10% p99 bar (`REGRESSION_THRESHOLD`, above). Only mimalloc was measured:
`tikv-jemallocator` is target-gated to linux/macos, so jemalloc cannot run on this
Windows host (it keeps its opt-in status unmeasured here).

**The harness had to change first.** `#[global_allocator]` is process-global and
only a binary crate can define it. The statics live in `src/bin/vanta-cli.rs` and
`vantadb-server/src/main.rs`; `cargo bench` links the *library*, so
`cargo bench --features custom-allocator` alone still measured the system
allocator. `benches/canonical_p99.rs` now mirrors the same cfg-gated statics
(jemalloc on unix, mimalloc on Windows) and prints
`canonical_p99 allocator: <name>`, so every number states which allocator produced it.

**Reproduce (Regla 11):**

```powershell
cargo bench -p vantadb --bench canonical_p99 -- search_1000_queries_glove100d
cargo bench -p vantadb --bench canonical_p99 --features custom-allocator -- search_1000_queries_glove100d
# full insert + search A/B (~30 min per variant):
cargo bench -p vantadb --bench canonical_p99 [--features custom-allocator]
```

**Measured** (Windows 11 dev, i5-1235U, 31.8 GiB RAM, bench profile, 2026-12-14;
three runs per variant, interleaved to cancel load drift; p99 from the 1000-query
pass, recall@10 against the file ground truth; values normalised to 4 decimals):

| run | allocator | p50 (ms) | p95 (ms) | p99 (ms) | recall@10 |
|-----|-----------|----------|----------|----------|-----------|
| 1 | system | 1.9067 | 3.0944 | 3.7389 | 0.9046 |
| 1 | mimalloc | 1.6832 | 2.7217 | 3.6194 | 0.9046 |
| 2 | system | 1.8867 | 3.0017 | 3.9218 | 0.9046 |
| 2 | mimalloc | 1.6541 | 2.6560 | 3.4796 | 0.9046 |
| 3 | system | 1.8800 | 2.9191 | 3.7148 | 0.9046 |
| 3 | mimalloc | 1.7044 | 2.6524 | 3.3401 | 0.9046 |
| **median** | system | 1.8867 | 3.0017 | **3.7389** | 0.9046 |
| **median** | mimalloc | 1.6832 | 2.6560 | **3.4796** | 0.9046 |

**Decision:** p99 median improves **6.9%** (3.7389 → 3.4796 ms); only 2 of 3
pairwise runs clear 10%. Recall is identical (deterministic HNSW build). The bar
for adopting a default (≥10% p99 in ≥3 runs, recall not worse) is **not met** →
keep opt-in. p50 (−10.8%) and p95 (−11.5%) do improve: a fair argument to opt in
per deployment, not to force the dependency on every library consumer.

**Honesty notes.** (1) Absolute numbers are not comparable to the §11 baseline
above: the same system-allocator search measured 1.4446 ms p99 on 2026-10-29 vs
3.7389 ms p99 median today (≈2.6x), i.e. this host/load is slower now; the A/B is
valid because both variants ran interleaved in the same session. (2) The insert
A/B was not run (it emits no p99; ~30 min per variant) — the command above runs it.

<!-- consumo guard: anchor for GOV-B3 verification — do not remove -->

---

## 12. Memory Budget — `rss_threshold` calibration (RES-07, FND-01 F2)

> **Source of truth:** `benches/memory_budget.rs` (FND-01 — compute/storage separation + OOM risk).
> Follow-up F2 of `docs/dev/research/archive/FND-01-memory-budget.md` (§6: re-evaluate
> `DEFAULT_RSS_THRESHOLD=0.80` against real-machine data, now that F1 feeds the guard
> with the real process RSS). F3 (full scale `[10k,25k,50k,100k]`, ~40-60 min) stays in
> heavy certification — the evidence below is the `lite` scale trend, which is what the
> bench documents as significant (trend, not absolutes).
>
> **Reproduce (Regla 11):**
>
> ```powershell
> MEMORY_BUDGET_SCALE=lite cargo bench -p vantadb --bench memory_budget
> # compile-only (fast gate)
> cargo check -p vantadb --bench memory_budget
> ```

### Measured table — dataset → RSS vs logical estimate (post-F1 re-run)

Environment (Regla 11): Windows 11 (win32), 12 cores AVX2, RAM 31.78 GiB
(34,120,724,480 B), bench profile (opt + debuginfo), DIM 1536, deterministic dataset
(`benches/common::synthetic_vectors`, seed `0x9E37`), per-batch drop (bench vectors kept
out of RSS), 10k reads/batch mix + `flush()` → real process RSS sampled. Date: 2026-08-16
(FND-01 §8). Two clean runs, noise ±5% — median reported (pre-mortem: noisy bench → ×2 runs + median).

| nodes | insert (s) | rss_threshold guard signal: RSS real (MiB) | logical estimate guard (MiB) | delta rss−logical (MiB) | guard_physical mmap (MiB) | guard_effective (MiB) | pressure_ratio |
|---|---|---|---|---|---|---|---|
| 5,000 | 129.9 | 103.93 | 289.10 | 0 (logical conservative at small scale) | 0 | 103.93 | 0.003 |
| 10,000 | 110.8 | 158.64 | 322.20 | 0 (logical conservative at small scale) | 0 | 158.64 | 0.005 |
| 20,000 | 228.7 | 354.62 | 452.40 | 0 (logical conservative at small scale) | 54.41 | 354.62 | 0.011 |

**Before vs after F1** (same 20k point): guard reported `pressure_ratio = 0.002`
(54.41 MiB mmap-resident, ~6.5× under-estimate). After F1 it reports **0.011**
(354.62 MiB real RSS) — the guard now sees the same signal as the OS, trending
linearly with the dataset (0.003 → 0.005 → 0.011).

### Slope (dataset → delta RSS) and extrapolation

- Slope 5k→10k ≈ **11.6 KB/node**; slope 10k→20k ≈ **20.0 KB/node** (HNSW graph densification: neighbor lists).
- Conservative design slope: **~20 KB/node** (1536d) on the reference machine.
- Extrapolation (31.78 GiB RAM): 100k ≈ 2.0 GB (~6%) · 500k ≈ 10 GB (~31%) · 1M ≈ 20 GB (~63%) · **~1.6M ≈ 31.8 GB (~100% → OOM)**.
- At 0.80 × 31.78 GiB the guard sheds at ~25.4 GiB, leaving **~6.3 GiB** of headroom to the OS; `eviction_ratio` 0.20 evicts before rejecting. At every measured point the guard is two orders of magnitude below the threshold (max 0.011 at 20k) — no legitimate-write shedding observed.

### Decisión

decisión: DEFAULT_RSS_THRESHOLD=0.80 calibrado 2026-09-03 — MANTENER 0.80 (cambio 0%, dentro de 0.70..0.85, < ±10% → sin ADR por Regla 5). Rationale: con RSS real como señal (F1), el threshold 0.80 deja ~6.3 GiB de margen al SO en la máquina de referencia y la evicción (0.20) actúa antes del rechazo; la tendencia medida es lineal y el guard está lejos de sheddear writes legítimos. `src/config.rs:22` ya es `0.80` — sin cambio de código (la decisión documentada ES el entregable). Full-scale `[10k,25k,50k,100k]` queda para heavy certification (F3); re-evaluar al acercarse a ~500k nodos / 10 GB RSS (FND-01-F4).

## 13. Ingestión multi-consumidor — `Arc<Mutex<mpsc::Receiver>>` A/B (RES-03)

> **Source of truth:** `benches/ingestion_concurrent.rs` (nuevo, `required-features = ["async-ingestion"]`).
> Pregunta de la tarea: ¿el receiver compartido bajo mutex en `src/ingestion.rs:72`
> (patrón multi-consumidor de un canal mpsc single-consumer) es el cuello de botella
> de throughput de la ingesta, y conviene un canal multi-consumidor nativo
> (`crossbeam-channel` / `flume`)? Regla 9: medir antes de rediseñar.
>
> **Reproduce (Regla 11):**
>
> ```powershell
> cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion
> ```
>
> **Nightly coverage:** `certification.yml` (`light-benchmarks`)
> runs this bench with `--features async-ingestion` — the flag is load-bearing
> (`required-features` in `Cargo.toml`, otherwise cargo silently SKIPS the bench).

### Premisas verificadas en discovery (2026-09-03)

- `tokio::sync::mpsc` es **multi-producer, SINGLE-consumer** por diseño (docs oficiales:
  <https://docs.rs/tokio/latest/tokio/sync/mpsc/>). La opción "migrar a tokio::mpsc nativo
  multi-consumidor" NO existe: `Receiver` no es `Clone` y `Arc<Mutex<Receiver>>` es precisamente
  el patrón recomendado para compartirlo entre tasks. El código actual ya lo usa.
- Los consumers son tasks async (`tokio::spawn` + `recv().await`) y el insert del motor va en
  `spawn_blocking` fuera del guard (regla `concurrency-async.md` R1/R2). La sección crítica del
  mutex es solo el `recv()` (dequeue), no la inserción.
- `crossbeam-channel` (Receiver `Clone`) es sync — con consumers async obligaría a `spawn_blocking`
  por recv o bloquear el event loop → más complejidad, no menos.
- `vantadb-wasm` compila el core con `default-features = false, features=["wasm"]` →
  `ingestion` (feature `async-ingestion`) **no entra al build wasm** (cero riesgo de dep wasm).

### Medición — matriz producers × consumers (ops/s, acks incluidos)

Environment (Regla 11): Windows 11 (win32), 12th Gen Intel Core i5-1235U (12 hilos lógicos,
runtime tokio worker_threads=4), RAM 31.8 GiB, profile `bench` (release + debuginfo),
DIM=16, text vacío, BATCH=400 tareas/batch medido, 11 samples/celda, canal capacity 1024
(backpressure activo: 4 producers × 16 in-flight > capacity), DB fjall fresca por lote.
Fecha: 2026-09-03. Dos corridas completas + mediana (pre-mortem 3: ruido Windows).
Run exploratorio previo (BATCH=2000, p=1: 109/77/65) confirmó la misma forma.

| producers | consumers | run A (ops/s) | run B (ops/s) | mediana | vs consumers=1 |
|---|---|---|---|---|---|
| 1 | 1 | 114 | 113 | **113.5** | — |
| 1 | 2 | 80 | 77 | **78.5** | −31% |
| 1 | 4 | 65 | 65 | **65.0** | −43% |
| 4 | 1 | 115 | 112 | **113.5** | −0% |
| 4 | 2 | 83 | 79 | **81.0** | −29% |
| 4 | 4 | 65 | 65 | **65.0** | −43% |

Lectura: el throughput **degrada monótonamente al AÑADIR consumers** (efecto convoy sobre el
camino de escritura del motor — `insert_lock` global + fsync WAL por escritura — no sobre el
canal). El número de producers no cambia la celosía (≈−0/−1% entre p1 y p4 a igual consumers):
la capacity 1024 y el mutex del receiver no son el limitante; el techo es la ruta serial de
inserción (~114 ops/s). Un canal multi-consumidor nativo no puede levantar un techo serial.

### Decisión

decisión: **MEDIDO-NO-APLICA** (2026-09-03) — NO se refactoriza `src/ingestion.rs`. La
premisa de contención ("un worker acapara el mutex y serializa") está refutada por los datos:
con 1 consumer es el régimen MÁS rápido; más consumers = convoy peore. `crossbeam-channel`/
`flume` rechazados: resolverían un cuello que no existe y añadirían dep/feature-gate.
`Arc<Mutex<mpsc::Receiver>>` queda (patrón tokio documentado). El bench queda registrado
como infraestructura A/B para FUT-12 (fsync batching / desacople WAL), que SÍ ataca el
cuello medido. **Corolario fuera de scope (→ fila FIND):** `worker_count` default=4 del
pipeline es activo-perjudicial en este régimen (−43% vs 1); cambiar el default requiere
medición con payloads realistas y es gate de API/behavior — no se toca en RES-03.
Ordering (pre-mortem 1): ya hoy el process concurrente no preserva orden entre consumers;
ningún test existente depende del orden de ingesta (0 tests previos; test de caracterización
añadido: `ingestion::tests::pipeline_delivers_every_submitted_task`, sin asunción de orden).
Backpressure (pre-mortem 2): capacity 1024 intacta — no hubo cambio de canal.

### Re-measurement — default `worker_count` 1 (2026-09-03)

> **Source of truth:** same `benches/ingestion_concurrent.rs`, same config as the matrix
> above (BATCH=400, DIM=16, capacity 1024, tokio worker_threads=4, fresh fjall DB
> per batch). Tuning changed only the `None` default (`unwrap_or(4)` →
> `unwrap_or(1)`, `src/ingestion.rs:45`); the bench passes `Some(workers)` explicitly,
> so these numbers are independent of the default — they re-validate the decision
> on the current tree. Gate D approved by the user at dispatch.
> >
> > **Reproduce (Regla 11):**
> >
> > ```powershell
> > # criterion accepts a single [FILTER]; one invocation per cell, ×2 corridas
> > cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "p1/1"
> > cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "p1/4"
> > cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "p4/1"
> > cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "p4/4"
> > ```
>
> Per-corrida value = median of the 11 printed throughput samples (1 warmup + 10);
> final = median of the 2 corridas (same "×2 + mediana" rule as the matrix above).

| producers | consumers | run A (ops/s) | run B (ops/s) | mediana | vs w=1 (same p) |
|---|---|---|---|---|---|
| 1 | 1 | 114 | 109 | **111.5** | — |
| 1 | 4 | 65 | 61 | **63.0** | −43% |
| 4 | 1 | 105 | 108 | **106.5** | −4% vs p1/1 (noise, same direction as §13's −0%) |
| 4 | 4 | 62 | 62 | **62.0** | −44% |

Lectura: same shape as the pre-change matrix — adding consumers degrades
monotonically (w=4 ≈ −43/−44% vs w=1); producers don't move the lattice.
Contract check `bench post-cambio ≥110 ops/s`: **111.5 ✅**. Default=1 confirmed;
external `None` callers now get the fastest regime. Upgrade path unchanged:
serial `insert_lock` + WAL fsync ceiling.

### Análisis de concurrencia — decisión: mantener el lock global (2026-09-04)

> análisis de concurrencia: el lock global es load-bearing (ERR-010, topología HNSW, protocolo
> delete↔consolidate) y el techo es fsync-dominado — ninguna granularidad supera el gate
> >2× sin tocar la política de durabilidad (FUT-12). Detalle + matriz en `ADR-0037`;
> spike de medición (desglose fsync-vs-lock + prototype batch).

### Spike de optimización — desglose insert_lock vs fsync + prototype batch (2026-09-04)

> **Source of truth:** `benches/ingestion_concurrent.rs` (grupos bench-only
> `find61_sync` + `find61_batch`, 0 código prod, 0 defaults cambiados).
> Optimización de batching y fsync (follow-up de ADR-0037).
> >
> > **Reproduce (Regla 11):**
> >
> > ```powershell
> > cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "find61_sync"
> > cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "find61_batch"
> > ```
> >
> > Metodología §13: criterion `sample_size(10)` + mediana por corrida;
> > final = mediana de ×2 corridas. Celdas lentas (sync, ~4 s/iter): 1 warmup +
> > 10 measured = mediana de 11. Celdas rápidas (batch, sub-segundo): el warmup
> > de 3 s emite 2-3 filas → se median las 10 de `Collecting` (misma regla,
> > sin filas de warmup). Logs completos en `$env:TEMP\opencode\find61_{sync,batch}_run{B,C}.log`
> > (no versionados; los números de abajo son su transcripción).

#### Scorecard (medido — fuente Bench criterion; live: not measured)

| Metric | Value | Source | Target | Status |
|--------|-------|--------|--------|--------|
| p50 latency per-op (Always) | ~10.4 ms/op (1/96.5 ops/s) | Bench (criterion) | ≤ baseline §13 | Good (revalida §13) |
| p99 latency | not measured | — | — | — |
| Throughput Always p1/w1 | **96.5 ops/s** (97/96) | Bench (criterion) | ≥110 (§13 111.5) | Needs Work (−13% vs §13, ruido Windows — ver Entorno) |
| Throughput Never* p1/w1 | **98.0 ops/s** (103/93) | Bench (criterion) | desglose | Good (dato, no gate) |
| Throughput batch N=32 | **1016 ops/s** (1056/977) | Bench (criterion) | ≥223 (gate ≥2×) | Good (**9.1×**) |
| Memory RSS | not measured | — | — | — |
| Binary size | not measured | — | — | — |

> Artifacts used: `benches/ingestion_concurrent.rs` grupos `find61_sync`/`find61_batch`
> (×2 corridas filed) + `wal_throughput.rs` como evidencia de apoyo (diseño, no corrido acá).
> Baseline: §13 p1/1 **111.5 ops/s** (114/109).
> Campos no medidos = `not measured` (metric-honesty: el spike mide throughput+ack,
> no p99/RSS/binario).

#### Tabla 1 — Sync A/B: Always vs Never* (desglose lock vs fsync), BATCH=400 DIM=16 p1/w1

`Never*` = `SyncMode::Never + flush_threshold=Some(1_000_000)` bench-only (WAL bytes
sin fsync = solo lock+HNSW+memcpy). El `*` era load-bearing en la corrida
original: `Never` no tenía rama propia en `WalWriter::maybe_sync` y el default
de `Periodic` era threshold=1 (fsync por escritura). **Actualizado (FIND-1045,
2026-12-13):** `maybe_sync` tiene hoy rama `Never` (nunca auto-sincroniza) y el
default de `Periodic` es threshold=128 por shard — con `flush_threshold=None`,
`Never` ya NO fsyncea como Periodic. La tabla siguiente queda como registro
histórico de la corrida, no como descripción del comportamiento actual.

| modo | run B (ops/s) | run C (ops/s) | mediana | vs Always |
|---|---|---|---|---|
| Always p1/w1 (revalidación §13) | 97 (warmup 106 + 95/98/97/100/94/97/98/89/95/93) | 96 (warmup 105 + 103/87/96/92/97/87/90/98/88/98) | **96.5** | — |
| Never* p1/w1 (lock+HNSW) | 103 (warmup 95 + 97/107/97/105/101/105/105/103/103/100) | 93 (warmup 91 + 104/87/96/93/100/95/93/95/83/84) | **98.0** | **+1.6%** |
| Never* p1/w4 (testigo convoy sin fsync) | 63 | 60 | **61.5** | **−37% vs Never* p1/w1** |

Desglose por-op: `t_Always = 1/96.5 ≈ 10.36 ms`; `t_Never* = 1/98 ≈ 10.20 ms`;
**`t_fsync ≈ 0.16 ms (~1.5% de la op)`**; lock+HNSW ≈ 10.2 ms (~98.5%).
Lectura: el fsync WAL por-op es medible pero NO dominante en este régimen
(DIM=16, fjall tempdir Win11) — **revisa el "fsync-dominado" de ADR-0037
(razonamiento acotado, declarado no-medido) con evidencia: el techo es
lock+HNSW-dominado.** La decisión (d) de ADR-0037 queda intacta (ninguna
granularidad del lock se justifica igual), pero el mecanismo medido es el
lock, no el fsync. El convoy persiste SIN fsync (w=4 −37% sobre Never*):
la serialización del `insert_lock` + topología HNSW es el término dominante,
no el canal ni el fsync.

#### Tabla 2 — Prototype micro-batching bench-only N={8,16,32} (default Periodic-1)

Acumula N tasks → 1 `batch_insert_with_opts` (`skip_existing_check=true` IDs
frescos, `skip_wal=false`, `Incremental`) bajo UN guard ERR-010. Cota superior
honesta (sin overhead de canal; el pipeline real pagaría el canal además).
Ventana de pérdida ante crash = **N writes** (batch en memoria no-acked; con
`skip_wal=false` cada batch deja 1 `batch_append` durable, pero lo no-acumulado
y lo no-acked se pierde).

| N | run B ops/s (p50-ack) | run C ops/s (p50-ack) | mediana ops/s | mediana p50-ack | × vs §13 111.5 | ventana pérdida |
|---|---|---|---|---|---|---|
| 8 | 462.5 (16.91 ms) | 403.5 (20.24 ms) | **433** | **18.6 ms** | **3.9×** | 8 writes |
| 16 | 728 (21.69 ms) | 698.5 (22.72 ms) | **713** | **22.2 ms** | **6.4×** | 16 writes |
| 32 | 1056 (30.0 ms) | 977 (33.12 ms) | **1016** | **31.6 ms** | **9.1×** | 32 writes |

Lectura: el batching amortiza a la vez 1 lock-take por N ops + 1 `batch_append`
(≤1 sync por shard) por N ops + HNSW bulk (`add_with_level` ordenado, RNG
local) — por eso supera ampliamente el gate aunque el fsync aislado sea ~1.5%.
El p50-ack crece con N (el primero del batch espera al batch completo):
N=32 ackea en ~32 ms vs ~10 ms per-op — tradeoff latencia/throughput explícito.
Ruido entre corridas mayor que §13 (N=8: 462 vs 403, ~13%; celdas sub-segundo
+ compactions fjall de fondo en Win11) — se reporta mediana, no mejor corrida.

#### Verificación ERR-010 del path `commit_transaction` (`txn.rs:119-213`) — VIOLA

`commit_transaction` hace WAL `batch_append([Begin+ops+Prepare])` (L159-161) y
aplica a stores (L167-195) **SIN `acquire_insert_lock` en ningún punto** (solo
locks de `active_txns`/`txn_buffers` + `try_push` oportunista). Interleaving
concreto: commit deja sus WAL records durables (contados por
`total_record_count`) → `flush()` adquiere el guard, drena (el commit aún no
pusheó → nada), serializa, lee el count (**incluye** los records del commit),
escribe `checkpoint_seq`, libera → el commit pushea sus mutaciones HNSW (quedan
encoladas para el próximo holder). Checkpoint cubre records cuya mutación no
está en el snapshot = **invisible record en recovery** (replay los salta por
`≤ checkpoint_seq`). **Veredicto: VIOLA ERR-010** (ventana pequeña — requiere
`flush()` concurrente durante el apply — pero real; auto-flush por threshold y
mantenimiento de fondo la abren). El prototype del spike **RESPETA** ERR-010
(usa `batch_insert_with_opts`, UN guard L750, mismo que `insert`/`flush`).
Fix (envolver el apply del commit en `insert_lock`) es cambio `src/` prod con
tradeoff de serialización de commits → **fuera de este spike**; hallazgo
colateral para el lead (candidato a fila FIND nueva, no creada acá por
contrato).

#### Decisión gate (explícita, por separado)

- Gate ① batch ≥2× sobre §13 (111.5 → ≥223): **CUMPLE** (N=8 3.9×, N=16 6.4×, N=32 9.1×).
- Gate ② FUT-12 decidió la política de ventana de pérdida: **NO CUMPLE**
  (FUT-12 P24 ❌ Sin implementar al 2026-09-04; el batching ensancha la ventana
  1→N y eso es decisión de durabilidad, no de este spike).
- **Decisión: CERRAR con números — NO se abre slice de implementación.**
  El bench queda como infra A/B para FUT-12 (cuando decida la ventana, el slice
  usa Tabla 2 como baseline: N=8/16/32 + p50-ack + ventana). Revisit de ADR-0037
  solo vía FUT-12, no vía granularidad del lock.

#### Entorno (Regla 11)

Windows 11 (win32) · 12th Gen Intel Core i5-1235U (12 hilos lógicos, runtime
tokio worker_threads=4) · RAM 31.78 GiB · rustc/cargo 1.95.0 · perfil `bench`
(release + debuginfo) · DIM=16, text vacío, BATCH=400, canal capacity 1024,
DB fjall fresca por iter (`tempdir` + `open_with_config`), `sample_size(10)`,
×2 corridas + mediana. HEAD `7a0811cb`. Fecha: 2026-09-04. Ruido: celdas sync
±7% entre corridas (Always 97/96, Never* 103/93); batch N=8 ±13% — máquinas
Win11 con compactions fjall de fondo; por eso mediana-de-2, nunca mejor corrida.
`cargo bench` warnings pre-existentes en `src/sdk/search/debug_ops.rs`
(unused imports release-only, 5 warnings, no tocados acá).

### WIRE-06 — Group-commit opt-in productizado (2026-09-28)

> **Source of truth:** `benches/ingestion_concurrent.rs`, grupos
> `wire06_group_commit` + `wire06_paired_ab` + `wire06_attribution` (WIRE-06).
> Productiza el prototipo (§13.1 Tabla 2) como **config opt-in del
> engine** (`Config::insert_batch` / `VANTADB_INSERT_BATCH_*`, ver
> `CONFIGURATION.md`): el pipeline acumula ≤ `max_batch_records` tasks
> (ventana `max_wait_ms`) y commitea con UN `batch_insert_with_opts` — 1 toma
> de `insert_lock`, 1 `batch_append` por shard (≤1 fsync/shard), 1 HNSW bulk —
> en vez de uno de cada por record. `enabled=false` (default) = ruta
> per-record byte-idéntica.
>
> **Reproduce (Regla 11):**
>
> ```powershell
> cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "wire06_"
> ```
>
> **Método §13:** criterion `sample_size(10)`, BATCH=400, DIM=16, canal default
> (1024), DB fjall fresca por iter, p1/w1, chunk de submits en vuelo 32 (celda
> N=32 del prototipo); `on_serial_p1w1` usa chunk=1 (testigo de la ventana);
> `wire06_paired_ab` mide OFF y ON **en la misma ventana**, alternando orden
> por iteración (neutraliza la deriva de carga de la máquina compartida);
> latencias por task medidas por el worker (submit→ack, µs); mediana de la
> última corrida (×4 corridas totales; ver sensibilidad a carga abajo).

#### Corrida final (28-09 ~04:0x, ventana quieta) — celdas secuenciales + pareadas

| Celda | ops/s (mediana) | ON/OFF | p50-ack | p99-ack |
|---|---|---|---|---|
| `off_p1w1` (baseline, batching OFF) | **92.5** | 1.00× | 10.5 ms | ~16.8 ms |
| `on_p1w1` (ON, default: 32 rec / 1 ms) | **480.5** | **5.19×** | 70.5 ms | ~90 ms |
| `on_w2_p1w1` (ventana 2 ms) | 483.5 | 5.23× | 68.7 ms | ~90 ms |
| `on_w5_p1w1` (ventana 5 ms) | 547 | 5.91× | 61.2 ms | ~80 ms |
| `on_serial_p1w1` (ON, chunk=1) | 83 | 0.90× | 11.9 ms | ~16.7 ms |
| **`wire06_paired_ab`** (OFF vs ON, misma ventana) | — | **5.92×** (muestras 5.29–6.39×) | — | — |

#### Atribución (`wire06_attribution`, misma ventana)

| Ruta | ops/s (mediana) | × vs directa skip=false |
|---|---|---|
| directa `skip_existing_check=false` (UPSERT-correcto) | ~457 | 1.00× |
| directa `skip_existing_check=true` (atajo del prototipo) | ~465 | ~1.00× |
| pipeline ON (productizada) | ~459 | **~1.00×** |

Lectura: **el check de existencia (requerido para UPSERTs) y el plumbing del
pipeline (cola + ventana + `spawn_blocking` + acks) no agregan costo medible**
en este régimen; la ruta productizada iguala a la prototipo-equivalente dentro
del ruido. El delta contra los **1016 ops/s / 9.1× medidos (2026-09-04)**
es del entorno: en la corrida final de hoy la misma ruta directa mide ~460
ops/s (la máquina — laptop 15 W compartida — muestra la ruta batcheada, que es
un burst de CPU serial, más sensible al throttle/load que la ruta OFF).

#### Sensibilidad a carga (4 corridas, mismo código)

| Corrida | OFF ops/s | ON ops/s | ON/OFF | Nota |
|---|---|---|---|---|
| A (00:5x) | 44 | 236 | 5.36× | máquina con builds de otros agentes (WIRE-05/07) |
| B (01:2x) | 47.5 | 166 | 3.49× | carga ajena más alta durante la celda ON |
| C (sweep) | 103 | 543–628 (primeras muestras) | 5.3–6.1× | la carga subió a mitad de celda (ratio 3.0× en la cola) |
| D (quieta) | 52 | 472 | 9.09× | ventana quieta, celda OFF aún con carga residual |
| **Final (04:0x)** | **92.5** | **480** | **5.19×** + pareada **5.92×** | ventana quieta, celdas pareadas |

El ratio intra-corrida secuencial varía porque cada celda agarra una fase
distinta de carga; por eso la evidencia de gate es la **celda pareada** (misma
ventana; alternación por muestra corregida post-review P2-01 — rerun independiente min 5.93×): **mediana 5.92×, mínimo 5.29×**.

**Gate §Contrato: ≥5× ingesta sostenida — ✅** (pareada 5.92× mediana, 5.29×
mínimo; secuencial 5.19×; atribución 1.00× sin costo medible vs prototipo).

**Tradeoffs declarados:**

- **Modo ON (opt-in):** p50-ack ≈ 6–7× el per-op — una task espera a que su
  batch se cierre + commitee (`max_batch_records`/`max_wait_ms`). El ack sigue
  significando “aplicado + durable per `SyncMode`”; no hay ventana de pérdida
  de acks. El sweep w2/w5 no cambia el throughput de forma significativa en
  este harness (el backlog llena los batches); se mantiene el default 1 ms
  para minimizar el costo de latencia del opt-in.
- **`on_serial_p1w1`:** con submits seriales (chunk=1) la ventana cuesta
  ~+1.4 ms p50 (11.9 vs 10.5 ms) y ~−10% throughput — acotado por diseño
  (≤ `max_wait_ms` por task); el modo ON está pensado para carga concurrente.
- **Ruta default (OFF):** byte-idéntica (mismos 92.5 ops/s que el baseline
  documentado §13 111.5 dentro de la variabilidad de la máquina, mismo p50
  ~10 ms); sin regresión. La cláusula “p99 sin regresión >15%” del contrato
  aplica a la ruta default/canonical: `canonical_p99` no toca este path
  (`src/index/**` intacto) y su consumo guard (`--no-run`) compila ✅.

#### Scorecard WIRE-06 (medido — fuente Bench criterion)

| Metric | Value | Source | Target | Status |
|--------|-------|--------|--------|--------|
| Throughput ON/OFF (pareada, misma ventana) | **5.92×** mediana (5.29–6.39×) | `wire06_paired_ab` | ≥5× | **Good** |
| Throughput ON/OFF (secuencial, corrida final) | 5.19× (480 vs 92.5 ops/s) | `wire06_group_commit` | ≥5× | Good |
| Atribución check+plumbing vs prototipo | 1.00× | `wire06_attribution` | sin costo medible | Good |
| ON p50/p99-ack | 70.5 / ~90 ms | Bench | tradeoff declarado (opt-in) | Declarado |
| on_serial vs OFF | 0.90× throughput / +1.4 ms p50 | Bench | ≤15% regresión (ruta default) | Good |
| Default OFF | byte-idéntica; 220/220 tests | `nextest` scoped | sin regresión | Good |
| canonical_p99 consumo guard | compila (`--no-run`) | `cargo bench --no-run` | compile-gate §11 | Good |

### FIND-1039 — `insert_lock` hold attribution (2026-12-16)

> **Source of truth:** `benches/ingestion_concurrent.rs`, group `find1039_hold`
> (bench-only; 0 production code changed). FIND-1039 asks whether the hold of
> the global `insert_lock` in `insert_with_frame` (`src/storage/engine/insert.rs:247-271`)
> can be shortened without moving the WAL out of the guard (ERR-010). The
> group toggles ONE segment per cell with public knobs and attributes the
> per-node cost by subtraction (not a timer inside the guard).
>
> **Reproduce (Regla 11):**
>
> ```powershell
> cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "find1039_hold"
> ```
>
> Same §13 method: criterion `sample_size(10)`, BATCH=400, DIM=16, fresh fjall
> DB per iteration, median time per 400 nodes.

| Cell | What it toggles | ms/op | ops/s |
|---|---|---:|---:|
| `insert_direct` | `engine.insert` per node (default sync) | 2.251 | 444 |
| `insert_direct_never` | idem, `Never*` (no WAL fsync) | 2.114 | 473 |
| `b1_full` | batch 1, HNSW ON, WAL ON | 2.105 | 475 |
| `b1_no_hnsw` | batch 1, `InsertMode::Rebuild` | 0.045 | **22 000** |
| `b1_no_wal` | batch 1, `skip_wal=true` | 2.016 | 496 |
| `b1_no_hnsw_no_wal` | both OFF (floor) | 0.009 | **114 000** |
| `b32_full` | batch 32 | 2.088 | 479 |

**Reading:** the hold is HNSW-insertion-bound. `b1_full − b1_no_hnsw` = **2.06 ms/op ≈ 97.8 %**
of the hold (corroborated by the `canonical_p99` baseline, 1.76 ms/insert per vector); WAL
append + frame ≈ 0.09 ms (≈4 %); fsync ≈ 0 (pipeline `always` vs `never`: 360 vs 356 ops/s);
the floor (vstore + KV + cache + lock overhead) is 9 µs/op. Batching no longer amortizes:
`b1_full ≈ b32_full` (Δ≈1 %), the `find61_batch` N=8/16/32 sweep is flat (≈500/500/515 ops/s)
and `wire06_paired_ab` measures **1.05×** ON/OFF (12 paired samples, 0.98–1.20×) versus the
**5.19–9.1×** recorded on 2026-09-04/28 (§13.1 / WIRE-06 above) on older index code. Confounder
of that historical comparison: since FIND-1045 the `SyncMode::Periodic` default is
threshold=128 per shard (was 1), which already amortizes fsync today and shrinks the marginal
margin left for batching.

**Consequence:** no `insert_lock` granularity change can move this ceiling — the dominant
term (HNSW topology insertion) is serialized by ADR-0037 invariant 2 under any split, and
the WAL must stay inside the guard (ERR-010). The lever for per-op hold is the cost of
`CPIndex::insert_hnsw` itself (engine/tuner domain), not the lock. ADR-0037 decision (d)
stands, re-validated with today's numbers.

**Environment (Regla 11):** Windows 11 (win32) · 12th Gen Intel Core i5-1235U (12 logical,
tokio worker_threads=4) · RAM 31.8 GiB · bench profile (release + debuginfo) · DIM=16 · BATCH=400.
Date: 2026-12-16. Between-run noise on pipeline cells is high (same path measured 171–473 ops/s
in different windows) — the attribution above uses the `b1_*` cells of one run, and the paired
A/B for the batching ratio. Logs: `$env:TEMP\opencode\find1039_*.log` (not versioned).

### FIND-1110 — HNSW insert wave 0: prefetch wiring, pools, clones (2026-12-19)

> **Source of truth:** `benches/ingestion_concurrent.rs`, group `find1039_hold`, cell
> `b1_full` (same instrument as FIND-1039 above). FIND-1110 was wave 0 of
> [the 3-phase HNSW insert optimization plan](../../dev/plans/archive/2026-12-19-hnsw-insert-optimization.md):
> wire the existing mmap prefetch into the construction path, pool the `visited`
> set and the candidate heap, and stop cloning the inline neighbor cache.
> **Outcome: no gain beyond the declared ±10 % band → the phase was reverted
> (Regla 9).**
>
> **Reproduce (Regla 11):** same command as FIND-1039; the A/B below alternates two
> prebuilt binaries of this bench (HEAD vs the changed tree), 5 pairs, median per run.
> Log: `target/find1110_ab/ab_log.txt` (not versioned).

| Pair | before ops/s | after ops/s | Δ |
|---:|---:|---:|---:|
| 1 | 302 | 304 | +0.7 % |
| 2 | 303 | 305 | +0.7 % |
| 3 | 301 | 302 | +0.3 % |
| 4 | 300 | 302 | +0.7 % |
| 5 | 300 | 304 | +1.3 % |
| **Median** | **301 (3.322 ms/op)** | **304 (3.289 ms/op)** | **+1.0 %** |

**Reading:** the mechanical wins are together worth ~1 % of the hold (5/5 pairs positive,
but far inside the ±10 % band and matching FIND-1105's <2 % ceiling for in-zone mechanics).
`hnsw_recall_snapshot` stayed bit-identical (Recall@10 = 0.9950 both runs, across-scales
1.0000 x3), so the changed tree preserved the graph exactly. The prefetch half was **not**
wired: the construction path holds no vector store, `IndexPort::add_node_with_level`
(`src/index_port.rs`, public trait) is the only way to thread one, and `PrefetchMode`
defaults to `Disabled` (`src/config.rs:1134`) so the bench would not observe it either.
The real lever stays the per-edge `DashMap` access (wave 1, FIND-1111).

**Environment:** same box/session as FIND-1039 above; measured 2026-12-19, between-run
spread on this session ±0.8 % (medians 300-305 ops/s).

## 14. IVF search hot path — optimización y baseline post-`b4ff157d`


> **Source of truth:** `benches/ivf_bench.rs` (REVISAR-01). `canonical_p99.rs` **no** cubre IVF
> (`rg -in ivf` = 0 hits) → la tabla inline de `ivf_bench` es el baseline declarado de esta fila.
> **Reproduce (Regla 11):**
>
> ```powershell
> $env:RUST_MIN_STACK = "33554432"              # sin esto rustc crashea al compilar (ver Entorno)
> cargo build --release --bench ivf_bench -j 1
> .\target\release\deps\ivf_bench-<hash>.exe --quick --nocapture
> ```

### Decisión — premisa-muerta (Wave 4/5, 2026-09-03): NO hay clones en el search path

La fila del Backlog (origen `audit-full-20260825-031011`) citaba `centroid.clone()` y
`entry.vector.clone()` en el loop de `src/index/ivf.rs:250,275`. Verificación ANTES de tocar
nada (pre-mortem 1 de la tarea) — la premisa está **muerta**:

- `rg "centroid.clone\(\)|entry.vector.clone\(\)" src/index/` → **0 hits**.
- El scan por candidato ya toma borrow: `src/index/ivf.rs:255` —
  `f32_slice_similarity(query, None, &entry.vector, metric)` (`&Vec<f32>` → `&[f32]`, cero
  allocs por candidato). Lo mismo para centroides: `ivf.rs:237` itera `&self.centroids`.
- La conversión clone→borrow se hizo el mismo día que se abrió la fila: commit **`b4ff157d`
  (2026-08-25)** "perf(index): AUD-045 replace IVF vector clones with f32_slice_similarity
  (bench −59%)" reemplazó `VectorRepresentations::Full(entry.vector.clone())` dentro de
  `calculate_similarity`. La fila nunca se refrescó tras su propio fix.
- Los `.clone()` restantes en el archivo son **cold path** (build/training k-means): L82
  `bitset.clone()` (colección de nodos), L91/L209 `config.clone()`, L108/L154 vectores seed de
  Forgy/re-init. Según el ORDEN de la tarea: training es build-time → **no tocar** (costo
  único por rebuild; convertirlas a borrows obligaría a reescribir el ownership de `entries`
  sin impacto medible en p99 de búsqueda).

Sin cambio de código no hay A/B que correr ni umbral >2% que evaluar. Lo que aporta esta wave:
evidencia de cierre + **primer baseline documentado** post-`b4ff157d` (el −59% vive solo en el
mensaje de commit; desde aquí hay números en repo).

### Baseline medido — nlist × nprobe (N=10 000, D=128, k=10, seed 42, 200 queries, ×2 corridas 2026-09-03)

| nlist | nprobe | Recall@10 A/B | p50 med µs (A/B) | p99 A/B µs | QPS A/B |
|---|---|---|---|---|---|
| 25 | 1 | 0.1235 / 0.1210 | 113.2 (116.5/109.9) | 236 / 1752 | 8558 / 6236 |
| 25 | 5 | 0.4295 / 0.4240 | 542.4 (555.7/529.0) | 2801 / 2658 | 1535 / 1577 |
| 25 | 10 | 0.6740 / 0.6680 | 1192.2 (1188.5/1195.9) | 7283 / 4954 | 679 / 671 |
| 100 | 1 | 0.0630 / 0.0590 | 52.6 (53.9/51.2) | 269 / 1874 | 16955 / 12261 |
| 100 | 5 | 0.2160 / 0.2115 | 158.4 (153.9/162.8) | 374 / 1888 | 6153 / 4680 |
| 100 | 10 | 0.3470 / 0.3435 | 290.7 (303.0/278.3) | 1042 / 2361 | 2853 / 2066 |
| 400 | 1 | 0.0420 / 0.0520 | 104.0 (106.0/101.9) | 1193 / 1178 | 6954 / 6915 |
| 400 | 5 | 0.1480 / 0.1435 | 108.2 (133.9/82.5) | 1342 / 142 | 5879 / 11756 |
| 400 | 10 | 0.2290 / 0.2110 | 135.0 (175.3/94.6) | 793 / 241 | 5084 / 10008 |

Build k-means (s, mediana ×2): nlist=25 → 0.58 · 100 → 2.18 · 400 → 5.63.
Costo por candidato escaneado ≈ 0.3 µs estable (p50/cand/q coherente entre celdas).

**p95: not measured** — `ivf_bench` no lo computa (su tabla emite p50/p99/mean). No se fabrica.
**Estabilidad:** p50 varía <7% entre corridas salvo el tramo final del sweep (nlist=400: run B
hasta −40%, orden frío→caliente de los 9 builds). El "<3% con warmup" de la sesión de ingesta
(§13) NO extiende a p99 aquí: con n=200 muestras, p99 ≈ el 2.º valor más alto → se reporta
rango A–B, no mediana. Para gate de release sobre p99: ≥3 corridas o subir `N_QUERIES`.

### Hallazgo colateral — el build IVF no es determinista a pesar del seed 42

Recall@10 difiere entre corridas ((100,1): 0.0630 vs 0.0590). Causa: `IvfIndex::build`
(`src/index/ivf.rs:79`) itera el `DashMap` en orden NO garantizado → el array `entries` cambia
de orden por proceso → el shuffle Forgy (seeded, RNG determinista) elige centroides DISTINTOS.
El seed garantiza el stream RNG, no el input. Impacto: el baseline IVF no es reproducible al
dígito. Fix trivial candidato: ordenar `entries` por `id` antes del k-means. **No se ejecuta
acá** — es determinismo, no clones; fuera del alcance de la optimización (queda como hallazgo para
fila futura si se quiere gatear recall en CI).

### Pico de rebuild perezoso y métricas del camino lazy (FIND-1129, 2026-12-24)

Medido con la sección 3 de `ivf_bench` (`VANTA_BENCH_LAZY_ONLY=1`, exe release, mismo entorno que
abajo, 3 corridas A/B/C): N=10 000 vectores 128d normalizados en un `CPIndex` real con
`index_type = Ivf|Scann`; el primer search construye el snapshot; 200 queries en caliente dan el
steady y el recall@10 contra fuerza bruta cosine; cada trial agrega **1 nodo** (snapshot stale) y
cronometra el search que dispara el rebuild bajo gate (`alternate.rs:35-64,92-124`).

El pico es la **mediana/máximo de 3 trials** por corrida: una estimación del pico, **no un p99
medido** (single-thread, sin lectores esperando el gate). Bajo contención el pico medido es una
**cota inferior**: si una escritura cae durante un rebuild, el siguiente waiter que toma el gate
vuelve a reconstruir, así que con escrituras continuas y una cola de searchers la cola puede
encadenar rebuilds. p50/p99/rebuild van como rango entre corridas porque con n=200 muestras el p99
es el 2º valor más alto (regla de arriba).

| backend | build inicial (ms) | steady p50 (µs) | steady p99 (µs) | recall@10 | 1er query tras escritura: mediana / máx (ms) |
|---|---|---|---|---|---|
| IVF | 1358–1453 | 133.0–209.8 | 411.0–2159.2 | 0.343 | 1355–1413 / 1381–1424 |
| SCANN | 18.0–20.2 | 4189.5–4253.9 | 7263.3–12423.8 | 0.956–0.973 | 17.4–19.6 / 19.8–22.2 |

**Lectura:**
- **IVF:** el 1er query tras una escritura (k-means completo, `nlist = ⌊√n⌋ + 1 = 101`) es
  ~1.36–1.42 s ≈ **10⁴× el p50 steady** (133–210 µs) y ≈ 630–3300× el p99 (411–2159 µs). Ese es el
  pico real del primer query tras una escritura.
- **Recall@10 del camino lazy:** IVF 0.343 (nprobe=10 de 101 listas, coherente con la celda
  nlist=100/nprobe=10 de la tabla de arriba: 0.347; determinista en las 3 runs porque
  `collect_entries` ordena por id); SCANN 0.956–0.973 (escanea todo y re-rankea el 10%; el rango
  varía con el orden de iteración del `DashMap` en el rebuild, `alternate.rs:104` no ordena).
  El default perezoso del IVF es de recall bajo por diseño (`nprobe` fijo 10).
- **SCANN:** el 1er query es ~17–20 ms ≈ 4.1–4.7× el p50 steady. Por evento el rebuild
  (≈ 1er query − query ≈ 13–16 ms) es ~3–4× el query p50; el query domina solo en una mezcla
  read-heavy (la típica de búsqueda). El costo por query de SCANN es alto porque
  `approximate_distance`/`full_distance` descomprimen cada candidato en un `Vec<f32>`
  (`scann.rs:164-171,216-223`) → alloc por candidato (ruteado como hallazgo derivado, `FIND-1180`).
- El fast path lock-free de FIND-1046 se confirma: en caliente no se toma el gate; solo el primer
  query tras una mutación (y los que esperen el gate) pagan el rebuild.
- **Métricas del backend (FIND-1129):** `nlist` real = `⌊√node_count⌋ + 1` (`alternate.rs:47`),
  `nprobe` fijo 10 (`:48`), sin PQ (`ivf.rs:9`, `scann.rs:30`). El tag de métrica del IVF
  serializado (0=Cosine, 1=Euclidean, 2=SparseDot) ahora roundtrip: antes `2` volvía como Cosine.
- **Baseline 2026-09-03 stale:** la tabla de arriba (p50 290.7 µs, build 2.18 s a nlist=100) no se
  re-midió desde entonces; el rerun de FIND-1129 da p50 133–210 µs y build 1358–1453 ms para la
  misma operación (y p99 hasta 2159 µs). Se cita como registro histórico, no como número actual.
  El hallazgo de no-determinismo de abajo también quedó obsoleto: FIND-671 ordena `entries` por
  id antes del k-means (`ivf.rs:95`), y el recall@10 del IVF en el camino lazy salió idéntico en
  las 3 runs (el de SCANN varía, ver arriba).

**Decisión medida (FIND-1129): se mantiene el rebuild perezoso; no se implementa incremental.**
IVF/DiskANN/ScaNN están congelados (`EXPERIMENTAL_FEATURES.md` § "Explicitly frozen") y la
whitelist cerrada solo admite fixes críticos de correctitud; un rebuild incremental (asignar
deltas a centroides existentes o re-clusterizar amortizado) es feature nueva con cambio de
semántica de recall, no un fix. Queda como camino declarado si el backend se promueve: asignación
incremental de entradas nuevas + re-cluster periódico, con recall@10 medido contra este baseline.
Limitaciones declaradas: bounds SQ8 crecen online sin re-cuantizar los códigos guardados
(`scann.rs:79-100`); `ScannIndex` no serializa (FUT-14); semilla IVF fija 42 (FUT-24).

### Entorno (Regla 11)

Windows 11 (win32) · AMD Ryzen 12 núcleos, AVX2, 31.8 GiB RAM · rustc 1.95.0 ·
`-C target-cpu=native` (`.cargo/config.toml`) · perfil **release** (opt-level=3, lto=thin,
codegen-units=1); se midió con el exe de `cargo build --release --bench ivf_bench` (el perfil
`bench` solo añade `debug=1`; su recompilación vía `cargo bench` fue abortada — ver incidente).
Fecha: 2026-09-03.
**Incidente (documentado para reproducir):** sin `RUST_MIN_STACK`, la compilación release
crasheó con `STATUS_STACK_BUFFER_OVERRUN` (0xc0000409) en rustc — crate `vantadb` primero y
también `windows-future` a `-j 1`; con `RUST_MIN_STACK=33554432` build completo en 16m32s.
Worker threads de LLVM con stack por defecto insuficiente en esta máquina/toolchain.

### Verificación (gates sin cambio de código)

`cargo check --workspace --all-targets` = 0 · `cargo clippy --workspace --all-targets
--all-features -- -D warnings` = 0 · `cargo fmt --all -- --check` = 0 ·
`cargo nextest run -p vantadb ivf` = 21/21 pass (incluida la ruta `index::search::tests::test_ivf_rebuilds_*`).

---

## 15. JS/WASM Bench: vantadb-ts (TS-09) — insert + search p50/p95/p99

> **Source of truth:** `vantadb/ts/bench/bench.mjs` (harness) + `vantadb/ts/bench/smoke.mjs`
> (smoke 50 x 8d x 5q que aserta la linea `JSON:` machine-readable).
> Scope: **Node.js primero** — engine WASM in-memory (Node no tiene OPFS).
> Backends persistentes de browser (OPFS/IDB) pendientes, no medidos aca.
> Solo numeros propios — comparativa head-to-head prohibida (D1).
>
> **Status (2026-12-05, `FIND-673`) — historical record.** The table below is a
> **`0.5.0` run of 2026-09-07** (`vantadb-ts` + `vantadb-wasm` prebuilt). It has
> **not** been re-run on the current binary (workspace `0.10.0`). Read it as that
> binary's record, not as today's numbers; for the paired A/B that supersedes it,
> see §16.
>
> **Reproduce (Regla 11):**
>
> ```bash
> cd vantadb-ts
> npm run build          # el bench importa ../dist/vantadb.js
> npm run bench          # 1 corrida, defaults 2000 x 384d x 200q
> npm run bench:3x       # 3 corridas (mediana + varianza)
> node bench/smoke.mjs   # smoke rapido (50 x 8d x 5q)
> # shape canonico (lento, ~minutos): npm run bench -- --records 10000 --dim 1536 --searches 100
> ```

### Resultados medidos — vantadb-ts (WASM in-memory, Node)

Dataset: **2000 inserts x 384d (batches de 100) + 200 search queries**, seed 42,
top_k=10, namespace `bench`. Metodologia pre-mortem: x3 corridas + mediana
(GC/timers en Windows meten ruido — se reporta mediana, nunca mejor corrida).

| Operacion | p50 mediana (ms) | p95 mediana (ms) | **p99 mediana (ms)** | rango p50 A-B (ms) |
| :--- | ---: | ---: | ---: | ---: |
| **insert** (putBatch x 20 batches) | 667.61 | 1065.11 | **1453.48** | 432.13 – 717.21 |
| **search_vector** (cosine, top_k=10) | 3.84 | 10.97 | **14.28** | 2.75 – 9.63 |
| **search_hybrid** (vector + BM25 + RRF) | 184.04 | 377.25 | **447.18** | 176.66 – 204.47 |

Corridas crudas (p50/p95/p99): insert (717.21/1449.01/1453.48) · (667.61/924.95/1191.30) ·
(432.13/1065.11/1798.72); search_vector (3.84/10.97/14.28) · (2.75/4.17/6.00) ·
(9.63/15.06/19.40); search_hybrid (204.47/455.44/501.43) · (184.04/377.25/447.18) ·
(176.66/330.79/415.55).

**Lectura:**

- **insert** ~0.5–0.7 s por batch de 100 (~5–7 ms/record) con p99 dominado por el
  batch mas lento (warmup del grafo HNSW + GC de Node sobre Float64[] de 384d).
- **search_vector** en un digito de ms (dataset chico, 2000 docs): la varianza
  relativa es alta (2.75 → 9.63) porque el ruido de GC/timers domina latencias
  absolutas chicas — causa conocida, no DEFER (pre-mortem: reportar mediana +
  varianza). Para gate de release sobre p99: subir a 10k+ docs o x5 corridas.
- **search_hybrid** paga materializacion de snippets + BM25 + RRF por hit
  (top_k=10); spikes aislados de 2–5 s en 1 query por corrida (GC mayor de Node)
  inflan el max pero no la mediana — por eso se mediana x3.

### Entorno (Regla 11)

| Campo | Valor |
| :--- | :--- |
| Fecha | 2026-09-07 |
| OS | Windows 11 Pro (build 10.0.26200, 64-bit) |
| CPU | 12th Gen Intel Core i5-1235U |
| RAM | 31.78 GB |
| Runtime | Node v26.8.1 (ESM `.wasm` nativo; warning ExperimentalWarning esperado) |
| VantaDB version | 0.5.0 (`vantadb-ts` + `vantadb-wasm` prebuilt) |
| Dataset seed | 42 (deterministico, hardcoded en `bench.mjs`) |
| Storage | in-memory WASM (sin OPFS en Node) |
| Comando | `npm run bench` (= `node bench/bench.mjs`, defaults 2000/384/200/10/100) |

### Pendiente (no medido aca)

1. Rama browser con OPFS/IDB (persistente) — re-correr el mismo harness en
   browser y anexar tabla lado a lado.
2. Shape canonico 100k x 1536d x 1k (valido con Node >= 22, ~5-10 min).

---

## 16. A/B vantadb-node (native napi) vs vantadb-ts (WASM) — PERF-BENCH-01

> **Source of truth:** `vantadb/native/bench/bench-abi.mjs` (ambas ramas en un proceso,
> mismo dataset por corrida) + logs crudos en `$env:TEMP\opencode\bench_ab_run{A,B,C}.log`
> (no versionados; los numeros de abajo son su transcripcion).
> Cierra la decision condicionada de §10 ("native primario en Node, condicionada a numeros").
> Solo numeros propios — comparativa head-to-head externa prohibida (D1).
>
> **Status (2026-12-05, `FIND-673`) — historical record, not a current measurement.**
> The side-by-side table is a **`0.5.0` run of 2026-09-07**; the workspace is
> `0.10.0` today. Only the `search_hybrid` cell has been re-measured since
> (2026-11-29, last subsection of this section, `FIND-668`); `insert` and
> `search_vector` have not been re-run. Cite them as that binary pair's record.
>
> **Reproduce (Regla 11):**
>
> ```bash
> node vantadb/native/bench/bench-abi.mjs --records 2000 --dim 384 --searches 200
> # ×3 corridas, mediana + rango (pre-mortem: varianza GC/timers — nunca mejor corrida)
> ```
>
> Prereqs: `vantadb-node` con `*.node` prebuilt + `vantadb/ts/dist/` construido
> (`cd vantadb-ts && npm run build`). Rama WASM requiere Node ≥22 (ESM `.wasm` nativo).
>
> **Fairness caveat (by design, no bug):** `native` = `VantaDb.connect(dir)` persistente
> fjall en disco (paga fsync); `wasm` = `VantaDB.create()` in-memory (Node no tiene OPFS).
> Misma metrica, dos columnas honestas — el insert native incluye costo de durabilidad
> que el WASM no paga.

### Tabla lado a lado — medianas ×3 corridas (ms)

Dataset: **2000 inserts x 384d (putBatch x 20 batches de 100) + 200 search queries**,
seed 42, top_k=10, namespace `bench`. `insert` = ms por batch de 100 records;
`search_*` = ms por query.

| Operacion | native p50 / p99 (mediana ×3) | wasm p50 / p99 (mediana ×3) | rango p50 native A–C | rango p50 wasm A–C |
| :--- | ---: | ---: | ---: | ---: |
| **insert** (putBatch x100) | 191.69 / 498.26 | 507.15 / 886.35 | 171.43 – 209.79 | 491.91 – 1149.47 |
| **search_vector** (cosine, top_k=10) | 2.26 / 4.60 | 3.01 / 5.85 | 2.18 – 7.51 | 2.70 – 7.41 |
| **search_hybrid** (vector + BM25 + RRF) | 115.07 / 290.98 | 180.18 / 265.28 | 104.72 – 132.16 | 155.81 – 359.43 |

Corridas crudas (p50/p99 por corrida A · B · C) — insert: native
(191.69/498.26) · (171.43/485.27) · (209.79/1299.21); wasm (507.15/886.35) ·
(1149.47/1504.17) · (491.91/640.50). search_vector: native (2.26/4.60) ·
(2.18/4.13) · (7.51/19.74); wasm (2.70/4.45) · (7.41/13.53) · (3.01/5.85).
search_hybrid: native (115.07/290.98) · (104.72/328.59) · (132.16/289.76);
wasm (155.81/189.52) · (359.43/450.67) · (180.18/265.28).

Ratios de medianas p50 (wasm/native): insert **2.64x** · search_vector **1.33x** ·
search_hybrid **1.57x**. Los rangos de search_vector se solapan (native 2.18–7.51
vs wasm 2.70–7.41): a 2000 docs el ruido domina y no hay separacion medible;
para gate de release sobre search_vector: subir a 10k+ docs o ×5 corridas
(mismo criterio que §14/§15 para p99 con n chico).

### Binarios medidos (artefacto + comando, no absolutos universales)

Comando: `(Get-Item <path>).Length` (PowerShell).

| Backend | Artefacto | Bytes | MiB |
| :--- | :--- | ---: | ---: |
| **`vantadb-node` napi** | `vantadb/native/vantadb_native.win32-x64-msvc.node` | 5 379 072 | 5.13 |
| **`vantadb-ts` WASM** | `vantadb/wasm/pkg/vantadb_wasm_bg.wasm` | 2 512 705 | 2.40 |
| `vantadb-ts` JS glue | `vantadb/wasm/pkg/vantadb_wasm_bg.js` + `vantadb/ts/dist/vantadb.js` | 69 859 + 40 042 | 0.10 |

Difieren de §10 (4.51 MB / 1.35 MB): toolchain y perfil de build distintos —
se reporta lo medido en esta maquina, no absolutos universales (pre-mortem Fallo 3).

### Entorno (Regla 11)

| Campo | Valor |
| :--- | :--- |
| Fecha | 2026-09-07 |
| OS | Windows 11 Pro (build 10.0.26200, 64-bit) |
| CPU | 12th Gen Intel Core i5-1235U |
| RAM | 31.78 GB |
| Runtime | Node v26.8.1 (warning ExperimentalWarning ESM `.wasm` esperado) |
| VantaDB version | 0.5.0 (`vantadb-node` + `vantadb-ts` + `vantadb-wasm`, prebuilt) |
| Dataset seed | 42 (deterministico, hardcoded en `bench-abi.mjs`) |
| Storage | native: fjall persistente en tempdir (se borra por corrida); wasm: in-memory |
| Comando | `node vantadb/native/bench/bench-abi.mjs --records 2000 --dim 384 --searches 200` (×3) |

### Lectura y cierre de §10

- **insert:** nativo 191.69 ms/batch-100 p50 vs WASM 507.15 (2.64x) — aun pagando
  fsync, el nativo inserta menos ms por batch en las 3 corridas. p99 con rango
  amplio en ambos (485–1299 native, 640–1504 wasm): compactions fjall + GC.
- **search_vector:** 2.26 vs 3.01 p50 con rangos solapados — sin separacion medible
  a este shape; no usar para claims de posicionamiento, si para regresiones.
- **search_hybrid:** 115.07 vs 180.18 p50 (1.57x); maxima aislada de 2–4 s en 1
  query por corrida del lado WASM (GC mayor de Node, igual que §15) — por eso mediana ×3.
- **Decision §10:** la condicion queda levantada con estos numeros — `vantadb-node`
  (napi native) primario en Node.js: p50 menor en insert y search_hybrid medidos,
  storage persistente real (fjall + WAL) vs WASM in-memory en Node, sin cold-start
  WASM (compilacion streaming ~50–150 ms medida en §10). El `.wasm` (2.40 MiB)
  mantiene ventaja de tamano para browser (2.1x menor que el `.node` de 5.13 MiB).
- **No medido aca:** rama browser con OPFS/IDB; shape canonico 100k x 1536d x 1k.

### Re-medición 2026-11-29 — `search_hybrid` deja de pagar por candidato (FIND-668)

> **Source of truth:** `evals/node_abi_search_probe.mjs` (addon N-API prebuilt,
> `top_k=10`, 20 queries, LCG determinístico) + `vantadb/native/bench/bench-abi.mjs`
> (arnés oficial, reparado en el mismo cambio).
>
> **Reproduce (Regla 11):**
>
> ```bash
> # probe (addon prebuilt; NO recompila Rust): 500/2 000/10 000 registros
> node evals/node_abi_search_probe.mjs --sweep 500,2000,10000 --searches 20
> # arnés oficial (ambas ramas en un proceso)
> node vantadb/native/bench/bench-abi.mjs --records 2000 --dim 384 --searches 200
> ```
>
> El arnés oficial **no arrancaba** desde 2026-08: importaba
> `../../vantadb/ts/dist/vantadb.js` a nivel de módulo y pedía un export
> `VantaDB` que la SDK publica como `Client` — con el módulo sin construir, la
> mitad nativa tampoco corría. Ahora la rama WASM se carga bajo demanda y, si el
> `dist` no existe o no exporta `Client`, imprime `SKIP wasm backend` y sigue.

**Probe (dim 64, top_k 10, 20 queries) — antes / después** (después = corrida
registrada en `evals/results/node_abi_search_probe.json`; tres corridas dan
14.6–15.7× a 10 000):

| registros | vector p50 | híbrida p50 antes | híbrida p50 después | ratio antes | ratio después |
|---:|---:|---:|---:|---:|---:|
| 500 | 0.566–1.288 ms | 21.897 ms | **5.558 ms** | 17.0× | **9.82×** |
| 2 000 | 0.736–0.983 ms | 80.891 ms | **9.452 ms** | 109.9× | **9.62×** |
| 10 000 | 1.559–2.466 ms | **1 982.179 ms** | **36.179 ms** | **1 271×** | **14.67×** |

Pendiente log-log de 2 000 a 10 000 (×5 datos): **1.99 → 0.67–0.91**. La híbrida
ya no es superlineal: crece ~3.8× con 5× datos, como la vectorial.

**Arnés oficial (§16 shape, 2 000 × 384d × 200q) — antes / después (native):**

| operación | antes (2026-09-07) | después (2026-11-29) |
| :--- | ---: | ---: |
| search_vector p50 / p99 | 2.26 / 4.60 ms | 1.13 / 2.37 ms |
| **search_hybrid p50 / p99** | **115.07 / 290.98 ms** | **12.90 / 15.45 ms** |

**Lo que NO cambió en esta tabla:** la columna WASM. El `.wasm` del árbol es un
artefacto **anterior al arreglo** (el fix vive en el core compartido
`src/sdk/search/`, así que llega a cada binding cuando su artefacto se
reconstruye): medido hoy da `search_hybrid` p50 **94.36 ms** contra 12.90 ms
nativo a la misma shape, consistente con el comportamiento viejo. Reconstruir
`vantadb-wasm` mide la mejora del lado WASM.

### Segundo pase 2026-11-29 — el residuo era el `range` de postings

El pase 1 dejó la híbrida en `14.6–15.7×` y el delta escrito apuntaba al scan de
postings. Antes de elegir una solución se **midió el reparto** con
instrumentación opt-in de la pata léxica (`VANTA_TEXT_PROFILE=1` imprime una
línea `LEXPROF` por query con scan, loop, doc-stats e hidratación). Mediana de 20
queries híbridas a 10 000 registros, 2 términos, Σdf = 20 000 postings:

| etapa de la pata léxica | antes | después |
|---|---:|---:|
| `scan_partition_prefix_iter` (fjall `range` + `to_vec` por entrada) | 10.43 ms | 0 (hit) |
| decode postcard + `doc_len` + BM25 + acumular | 6.33 ms | 0 (hit) |
| scan de doc-stats del namespace (10 000 entradas) | 6.42 ms | 0 (hit) |
| hidratar la ventana (`get_many` 40) | 0.41 ms | 0.61 ms |
| acumular + ordenar + co-access | ~0.90 ms | ~0.42 ms |
| **pata léxica** | **24.53 ms** | **1.03 ms** |

La solución: **caché en RAM de las listas ya puntuadas** por
`(namespace, tag del término)`, válidas contra un contador de generación que
sube en cada escritura al `TextIndex` (`src/storage/engine/cache.rs` +
`partition.rs`). La contribución BM25 es fija por estado del corpus, así que se
guarda ya calculada: un término repetido cuesta un hash probe y un recorrido
lineal. Las queries con **frases** siguen por el camino con scan (necesitan las
posiciones, que la lista puntuada no lleva).

Descartadas con el reparto en la mano: el **decode sin copia** ahorraría el 26 %
del loop pero deja el scan intacto (ratio ~11×), y **cambiar la estructura de
postings** (un blob por término) sigue leyendo Σdf postings, así que no elimina
ni decode ni doc-stats, y agrega read-modify-write por inserción.

**Mediana de 9 corridas del addon reconstruido** (`--searches 20`, `top_k=10` →
budget 40):

| registros | vector p50 | híbrida p50 | rango híbrida | `hyb/vec` |
|---:|---:|---:|---:|---:|
| 500 | 0.92 ms | **4.98 ms** | 4.93–5.22 | 4.7–6.8× |
| 2 000 | 1.06 ms | **5.83 ms** | 5.51–8.99 | 3.99–6.97× |
| 10 000 | 2.87 ms | **7.93 ms** | 7.17–11.31 | **2.94×** (2.40–4.06) |

Pendiente 2 000 → 10 000: ×1.36 → exponente **0.19** (antes 0.83).

**Arnés oficial, pase 2 (2 000 × 384d × 200q, native):**

| operación | p50 / p99 |
| :--- | ---: |
| search_vector | 2.24 / 2.72 ms |
| **search_hybrid** | **6.77 / 12.49 ms** |

**RSS:** el probe reporta el crecimiento de `process.memoryUsage().rss` tras
calentar el índice: **+6.3 a +7.3 MB** a 10 000 registros (70 000 postings;
mediana 6.6). El escalón entre 2 000 y 10 000 (≈ 2 MB por 8 000 documentos)
coincide con el techo analítico de la caché (70 000 × 32 B ≈ 2.2 MB); el piso de
~5 MB es estado caliente previo. Techo de la caché: 2 M postings ≈ 64 MB con
evicción por marca de agua.

**Dónde quedó el residuo:** la pata léxica es ahora **1.03 ms de los 7.93 ms** de
la híbrida. El resto se fue a la **pata densa con el candidate budget de la
híbrida** (4×`top_k` = 40): una sonda nueva del probe
(`search_vector_at_budget`) mide esa pata en **7.43 ms** de mediana a 10 000. Es
decir, `hyb/vec` ya casi no mide el índice de texto: mide HNSW a 40 candidatos
contra HNSW a 10. Eso es `FIND-906` (búsqueda lineal / `flat_threshold`), y es la
evidencia que se anota ahí.

---

## 17. Memory Benchmarks LongMemEval-S + LoCoMo — harness + metodología (MEM-70)

> **Source of truth:** `evals/memory_bench.py` (MEM-70).
> Emula el SHAPE de LongMemEval-S (sesiones largas, QA sobre hechos) y LoCoMo
> (diálogo multi-turno con referencias) con sesiones sintéticas determinísticas —
> SIN descargar sus datasets (licencia/peso; stop condition del plan).
> **Real-dataset harness (VER-08):** ver §19 — esta sección queda como el
> harness sintético shape-only (gate de regresión del propio harness).
>
> **Reproduce (Regla 11):**
>
> ```bash
> python evals/memory_bench.py --sessions 20 --turns 16 --queries 40 --top-k 5 --output metricas/memoria/memory_bench_report.json
> # smoke offline/CI (sin vantadb):
> python evals/memory_bench.py --sessions 4 --turns 8 --queries 8 --no-vantadb
> ```

### Metodología

- Dataset sintético `synthetic-longmem-style`, seed 42: `--sessions` sesiones ×
  `--turns` turnos con hechos `fact-{s}-{t}` + marcador `M{s}-{t}` + distractores;
  queries muestrean hechos y preguntan por su marcador (gold = texto del hecho).
- Métricas: recall@k (gold en top-k) + latencia query p50/p99 + ingest QPS.
- Backend: `vantadb` si importable, si no fallback dict in-memory
  (`--no-vantadb` lo fuerza; el harness avisa por stderr qué backend usó).
- recall@k = 1.0 en fallback dict es TECHO del harness (match exacto por
  marcador), NO claim de calidad de VantaDB — sirve como gate de regresión
  del harness, no para posicionamiento vs SuperMemory/Hindsight.

### Resultados medidos — smoke sintético (fallback dict, sin vantadb)

| backend | dataset | docs | queries | recall@5 | q p50 (ms) | q p99 (ms) |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| dict-fallback | synthetic-longmem-style (20sess × 16turns, seed 42) | 320 | 40 | 1.0 | 0.195 | 0.687 |

### Entorno (Regla 11)

| Campo | Valor |
| :--- | :--- |
| Fecha | 2026-09-10 |
| OS | Windows 10 Pro (build 26100, 64-bit) |
| CPU | Intel64 Family 6 Model 154, 12 logical |
| RAM | 31.78 GB |
| Runtime | Python 3.14.7 |
| Comando | `python evals/memory_bench.py --sessions 20 --turns 16 --queries 40 --top-k 5 --no-vantadb --output metricas/memoria/memory_bench_report.json` |
| Reporte JSON | `metricas/memoria/memory_bench_report.json` (gitignored — regenerar con el comando) |

### Entregado (VER-08, 2026-09-29 — detalle en §19)

1. ✅ Loader versionado LongMemEval-S con sub-muestra commiteada (MIT,
   revision pinneada + sha256) — `evals/data/`, `evals/memory_harness.py`.
2. ✅ Corrida con backend `vantadb` real (bindings 0.7.0) sobre el split
   completo (500 preguntas): **recall_all@5 0.7617** (headline, upstream-comparable)
   + recall_any@5 0.9213 (hit-rate) + p50/p99 + write-quality + abstención +
   token-economy + aislamiento per-user → §19.
3. ⏳ Tabla lado a lado solo con números propios reproducibles — sigue prohibida
   hasta VER-09 (Regla 11 — ningún claim vs SuperMemory/Hindsight hasta entonces).

---

## 18. Competitive synthetic 2K — run 2026-08-12 (GOV-TK8, historical)

> Historical record (contaminated environment, synthetic data — see caveats).
> For the current real-dataset comparison (glove-100-angular 10K, 2026-10-30,
> fair HNSW cells) see **§7**.

> **Source of truth:** harness [`benchmarks/competitive_bench.py`](../../../benchmarks/competitive_bench.py).
> The standalone `docs/user/benchmarks/` directory from the initial 2026-08-12 archive was consolidated into this canonical file (single-source-of-truth policy); all measured figures, methodology, and caveats from that run are preserved directly in the table and notes below.
> >
> > **Reproduce (Regla 11):**
> >
> > ```powershell
> > python benchmarks/competitive_bench.py --dataset synthetic --size 2000 --queries 50 --engines vanta,lance,chroma,qdrant
> > # fila Milvus (harness adaptado a IndexParams, ver caveats):
> > pip install "pymilvus==2.5.18" "milvus-lite==3.2.0"
> > python benchmarks/competitive_bench.py --engines milvus --dataset synthetic --size 2000 --queries 50 --json-output docs/user/benchmarks/competitive_sdk_bench_milvus.json --output benchmarks/_n.md --yes
> > # cifras representativas (no sintéticas, ~1 GB ann-benchmarks):
> > python benchmarks/competitive_bench.py --dataset glove-100-angular --size 10000 --queries 100
> > ```

### Tabla medida — synthetic 2K / 50q / top-10, euclidean

| Engine | Ingest QPS | Index (ms) | Query QPS | p50 (ms) | p99 (ms) | Recall@10 | Peak RSS (MB) |
|--------|-----------|------------|-----------|---------|---------|-----------|--------------|
| **VantaDB** | 520.3 | 1695.7 | **635.6** | 1.510 | 2.655 | 59.20% | 236.1 |
| LanceDB | 50,086.9 | 679.3 | 126.2 | 7.379 | 17.853 | 27.00% | 233.8 |
| ChromaDB | 1,511.7 | N/A (Inc) | 398.8 | 2.242 | 5.769 | 97.60% | 257.1 |
| Qdrant | 129.5 | N/A (Inc) | 490.9 | 1.855 | 4.377 | **100.00%** | 253.9 |
| Milvus (lite) | 4,644.8 | 617.1 | 206.8 | 4.718 | 6.654 | 63.60% | 302.4 |

Metodología: 3 iteraciones por motor, mediana (D4); warmup 10 queries (D3);
ground truth brute-force numpy; chunks < 1000 forzados por el harness (sin
rebuild oculto dentro del timer Ingest — BENCH-01). `N/A (Inc)` = índice
incremental sin fase de build medible.

> [!NOTE]
> **Comparabilidad (BENCH-01, 2026-10-04):** este run se midió con el harness
> anterior al fix, cuyo timer Ingest incluía la construcción del cliente
> (~317 ms medidos en la máquina del fix) y la preparación de payloads; desde
> BENCH-01 la región mide solo los calls de inserción + `flush`. El run no se
> regenera (fuera de alcance); el delta de región medido es ≈ +8–11% de Ingest
> QPS en esta configuración. Ver `benchmarks/competitive_bench.py` (header) y
> `docs/dev/tasks/BENCH-01.md`.

### Entorno (Regla 11)

| Campo | Valor |
| :--- | :--- |
| Fecha | 2026-08-12 (JSON `generated_at` 2026-08-12 13:23:52) |
| OS | Windows 10 (build 26200) |
| CPU | Intel 12-core (Intel64 Family 6 Model 154) |
| RAM | 31.78 GB |
| Runtime | Python 3.11.9 |
| Versiones | vantadb 0.4.0, lancedb 0.30.0, chromadb 1.1.1, numpy 2.4.6, pymilvus 2.5.18, milvus-lite 3.2.0 |
| Dataset seed | sintético determinístico (fallback del harness; `ann-benchmarks` list no incluye `synthetic`) |

### Caveats (del propio raw — no maquillados)

- **ChromaDB: 1 iteración válida.** Runs 2/3 fallan con `WinError 32` (lock de
  archivo en cleanup entre corridas); sus números son menos robustos.
- **Dataset 2K sintético no extrapolable** a GloVe/SIFT reales (§7) ni a producción.
- **Entorno contaminado ese día** (health-check del raw): disco 5.6% libre,
  CPU 65.8%, 15 procesos VS Code — los absolutos llevan ese ruido; usar para
  orden de magnitud y comparativa same-process, no como récord.
- **Milvus:** harness adaptado `create_index(dict)` → `IndexParams` +
  `release_collection` + `drop_index` (milvus-lite 3.x / pymilvus 2.5.18);
  no cambia qué se mide (HNSW M=16 / efConstruction=100).
- **No-comparabilidad con §7:** §7 es GloVe-100-angular 10K cosine del
  2026-06-06; este §18 es sintético 2K euclidean del 2026-08-12. Distinto
  dataset, métrica y fecha — no restar ni dividir entre secciones.

### Lectura en una línea (con fuente, sin claims nuevos)

Query QPS: VantaDB 635.6 > Qdrant 490.9 > Chroma 398.8 > Milvus 206.8 >
LanceDB 126.2; Recall@10: Qdrant 100% ≈ Chroma 97.6% > Milvus 63.6% ≈
VantaDB 59.2% > LanceDB 27% — VantaDB no es superior en recall en esta
configuración (ver doc curado § Lectura honesta).

---

## 19. Memory Harness — LongMemEval-S (VER-08)

> **Source of truth:** `evals/memory_harness.py` (run + metrics) + `evals/calibration.py`
> (ECE + temperature scaling, MGR-12 §5.2) + `evals/data/` (committed sub-sample + provenance).
> Dataset: `xiaowu0162/longmemeval-cleaned`, split `longmemeval_s_cleaned`, **MIT**,
> revision `98d7416c…`, file sha256 `d6f21ea9…` (277,383,467 B). Judge: **deterministic**
> (no LLM) — correctness is session-level evidence recall, reported in two forms:
> **`recall_all@k`** = all `answer_session_ids` inside the top-k (the form LongMemEval's
> own retrieval eval reports — used as the headline) and **`recall_any@k`** = at least
> one evidence session in the top-k (hit-rate; secondary). Calibration pairs use the
> `any` form (`correct`, question-level) — declared in the Calibration row.
> The QA-level GPT-4o judge is deliberately NOT used here (owner Q1; manual report only).
> Declared proxies (token-economy, abstention, write-quality definition) live in the
> harness docstring and `evals/data/README.md`.

**Reproduce (Regla 11):**

```bash
python evals/data/fetch_longmemeval_subset.py            # verifies the sha256 of the 277 MB source
python evals/memory_harness.py --data datasets/longmemeval/longmemeval_s_cleaned.json --label s-full-500q
python evals/memory_harness.py --label subset-5q         # committed 5-question sub-sample (offline smoke)
```

Reports: `metricas/memoria/memory_harness_report*.json` (gitignored — regenerate with the commands).

### Results — full split, run 2026-09-30 (n=500: 470 non-abstention + 30 abstention, top_k=5)

> Re-run after review round 2 (F1): recall is reported in both session-level forms.
> 300/470 non-abstention questions carry more than one evidence session.

| Metric | Value | Notes |
|---|---|---|
| **recall_all@5** (evidence, session-level) — headline | **0.7617** | 358/470; ALL `answer_session_ids` in top-5; the form LongMemEval's retrieval eval reports |
| recall_any@5 (hit-rate any-evidence) — secondary | **0.9213** | 433/470; ≥1 evidence session in top-5 |
| recall_all@5 / recall_any@5 by type | multi-session 0.579 / 0.942 · temporal-reasoning 0.693 / 0.913 · single-session-preference 0.700 / 0.700 · knowledge-update 0.903 / 0.944 · single-session-user 0.922 / 0.922 · single-session-assistant 0.982 / 0.982 | n=30–127 per type |
| Query latency | **p50 1.459 ms · p95 1.984 ms · p99 2.446 ms** | 500 queries, single-thread, in-memory backend; raw latencies in the JSON |
| Ingest | **110.0 QPS** — 23,867 sessions in 216.9 s (p50 8.52 ms/doc) | per-question namespaces |
| Write fidelity (write-quality) | **1.0000** †‡ | medido con el harness previo (espejo `_raw_sessions`, sin tocar `memory.get`): no prueba fidelidad de la DB |
| Per-user isolation | **0 violations** / 2,500 hit checks | hits confined to the searched namespace + session set |
| Token-economy (proxy: whitespace words) | **p50 10,483 / p99 13,856 retrieved tokens per query** (accuracy+tokens pairs in the JSON) | no tokenizer |
| Abstention proxy (`_abs`, n=30) | 3/30 below τ=5.67 (value 0.10); false-alarm on answerable = 14/470 (2.98%) | retrieval-level proxy; QA-level abstention needs the LLM-judge report |
| Calibration (ECE, B=10) | **0.0787 → 0.0003** after temperature scaling (T\*=5.63; NLL 1.088 → 0.276; n=2,350 pairs) | pairs = (record `confidence` = D_a=1.0, `correct` = recall_any-style question-level, declared); reviews the Q1 policy — runtime calibration is v1.0 |

### Results — committed sub-sample (smoke / CI-style)

| label | questions | recall_all@5 | recall_any@5 | write-quality | q p50/p99 (ms) | ingest QPS | ECE before → after |
|---|---|---|---|---|---|---|---|
| subset-5q | 5 (4 non-abs + 1 abs) | 1.0000 | 1.0000 | 1.0000 †‡ | 0.774 / 0.984 †† | 245.3 | 0.0000 → 0.0000 † |

†‡ **Retraída (FIND-666, 2026-12-17):** el harness previo cortocircuitaba en su espejo
`_raw_sessions` (confidence 1.0) sin llamar a `memory.get`, así que las cifras de
write-quality de §19 no prueban fidelidad de la DB. Con el harness corregido, la
corrida estricta de 1 pregunta (2026-12-17) da **6/6** registros exact-key recuperados
desde la DB y **47** sesiones chunked que no son verificables por exact-key (se
reportan aparte, `chunked_not_checked`/`chunked_fallback_ok`). La re-corrida completa
de 500q queda pendiente. El artefacto versionado `evals/results/recall_summary_2026-12-17.json`
conserva la celda `write_quality` pre-FIND-666 (conocida inválida) hasta su regeneración.

† degenerate: 20 pairs, all correct (4 questions × top-5) — the committed sub-sample
is a reproducibility smoke, not a measurement sample.
†† single smoke run (machine under load): latency here varies run to run; the full-split
row above is the reference measurement.

### ACT-02 — dense-embeddings certification (v0.10.0): **CERTIFICADO sobre `hybrid_rrf` (`recall_all@5 = 0.8872 >= 0.85` — ver §23.3)**

> **Estado final (2026-11-22 — tabla completa y desglose por tipo en [§23.3](#233-resultados-certificación-longmemeval-s-500q-y-estudio-de-ablación)):** El estudio de ablación completo a `n=500` con embeddings locales reales (`BAAI/bge-small-en-v1.5`, `--strict-embeddings`, 23 867 sesiones, 157 926 vectores en caché, 0 llamadas LLM) certifica el motor híbrido nativo **`hybrid_rrf` con `recall_all@5 = 0.8872` / `recall_any@5 = 0.9787` (`PASS >= 0.85`)** y el brazo denso **`vector_only` con `0.8830` / `0.9660` (`PASS`)**, frente a `bm25_only = 0.8000` / `0.9596`. La heurística de expansión por entidades en Python del harness (`hybrid_graphrag = 0.8489` / `0.9340`) se mantiene como ablación experimental documentada por presentar daño neto sobre `single-session-assistant` (`1.0000 -> 0.6071`), reservándose la evaluación de `graphrag_search` nativo del motor como trabajo futuro. Se preserva también en §23.3 el registro histórico de la 1.ª corrida con harness defectuoso (`0.1383`) y debajo el smoke inicial `n=5`.

**What is measured — n=5 plumbing smoke (NOT a measurement sample):**

| Metric | Value | Notes |
|---|---|---|
| `recall_all@5` / `recall_any@5` | **0.2000 / 0.2000** (1/5) | n=5, all `single-session-user` (the file is type-block ordered, so a `--questions 5` slice is single-type); with ~50 candidate sessions per question, chance alone is ≈0.10 — **n=5 cannot certify or refute the gate** |
| answer F1 (lexical proxy) | 0.13 | deterministic judge, no LLM |
| Ingest | **0.127 docs/s** — 255 sessions in 2,003.5 s (p50 7,414 ms/session, p95 17,026 ms) | 2,066 chunks → **1.03 chunks/s**; `memory` backend, per-question namespaces |
| Query latency | **p50 134.51 ms · p95 143.24 ms** · 7.5 QPS | 5 queries; **p99 is not emitted by this harness** — do not infer one |
| Ablation | `hybrid_graphrag` | dense 384d + BM25 RRF + associative expansion |
| Real engine used | ✅ | log contains no `fallback a FakeAblationStore`; `--strict-embeddings` now aborts instead of degrading (guard added in this change) |

**Why the 500-question run is blocked (all measured, then extrapolated):**

- Corpus (counted on the real file): ≈23,867 session occurrences, **≈18,464 distinct session
  texts** (1.29× duplication), ≈205,215 chunks, ≈39.46 M words.
- Measured cost: **0.970 s per chunk** (**1.031 chunks/s**) / **7.86 s per session** (n=255
  sampled sessions, representative: the smoke slice averages 1,563 words/session vs 1,653 for
  the corpus). Batch size is irrelevant — 1 / 8 / 16 / 32 all give ≈1.0 chunks/s, and
  `batch_size=256` fails outright (`onnxruntime … Attention_0 … bad allocation`). The ceiling
  is per-document compute on a 15 W part, not batching. Multi-process (`parallel=6`) buys only
  **~1.8×** (2.57 vs 1.40 chunks/s) — bandwidth/TDP bound, not core-bound — so it does not move
  the full run from ~42 h to anything a single sitting absorbs.
- Cache-aware (the harness keys its embedding cache on the text sha256, so duplicates are
  embedded once): ≈157,354 chunks ÷ 1.031 chunks/s = **42.4 h**; worst case, nothing deduped:
  205,215 ÷ 1.031 = **55.3 h**. Cross-check by session: 23,867 × 7.86 s = 52.1 h. Band
  **~42–55 h** — the spread is the dedup assumption and it does not change the verdict.
- The cost is ONNX CPU inference (bge-small on a 15 W laptop part), not the engine:
  measured engine search alone was p50 1.459 ms in the text-only row above.

**Reproduce (Regla 11):**

```bash
# 1. Native binding from HEAD — rebuild, do not trust a pre-existing .pyd:
#    06a8eca2d changed vantadb-python/src/{lib,convert}.rs, and an older .pyd silently
#    predates it. NOTE: do NOT pass --features python_sdk — that feature belongs to the
#    core `vantadb` crate, not to `vantadb_py`; maturin fails with
#    "the package 'vantadb_py' does not contain this feature: python_sdk".
maturin build --release --manifest-path vantadb-python/Cargo.toml
python -m pip install --force-reinstall --no-deps target/wheels/vantadb_py-*.whl

# 2. Verify the entry point is Client (there is no vantadb.VantaDB in this binding):
python -c "import vantadb; vantadb.Client(':memory:', backend='memory'); print('native-ok')"

# 3. Dense smoke actually run for the numbers above (~33.5 min wall):
python evals/eval_longmemeval.py --questions 5 --top-k 5 --strict-embeddings \
  --ablation hybrid_graphrag --no-fail-gate \
  --output evals/results/longmemeval_smoke5_dense.json

# 4. Official 500-question certification on native hybrid engine path (completed 2026-11-22 — see §23.3):
python evals/eval_longmemeval.py --questions 500 --top-k 5 --strict-embeddings \
  --ablation hybrid_rrf \
  --output evals/results/longmemeval_v0100.json
```

**How to finish it without 42 h of CPU:** the protocol does not need to change — only who
computes the vectors. `evals/data/precompute_embeddings.py` embeds the ≈157K unique chunk texts
elsewhere (CUDA) into an `sha256(text) -> vector` `.npz`, and the harness replays it through
`--embed-cache`. A cache miss is counted and reported in the JSON, so a silently cold cache
cannot pass as a fast run — `misses` must be 0 for the run to mean anything.

```bash
# on a GPU box / Colab (T4) — environment only, no project dependency:
pip install fastembed onnxruntime-gpu
python evals/data/precompute_embeddings.py --provider cuda \
    --dataset longmemeval_s_cleaned.json --output embeddings_bge_small_500q.npz

# back on any machine: embeddings are read, not computed
python evals/eval_longmemeval.py --questions 500 --top-k 5 --strict-embeddings \
    --ablation hybrid_rrf \
    --embed-cache embeddings_bge_small_500q.npz \
    --output evals/results/longmemeval_v0100.json
```

The embedding half moves to the GPU; ingest and search stay where the binding was built, so the
retrieval numbers remain a property of this engine and not of the GPU box. Alignment is not
assumed: the precompute script imports `session_text`/`chunk_session_text` from the harness
instead of re-implementing them, and the pair was verified end-to-end on one question
(405 texts → `misses = 0`, identical recall).

Only `evals/results/*.log` is covered by an ignore rule (`*.log`); the `.json` reports are
**not** ignored. The 1.2 KB smoke report above is committed as the evidence for its table; the
full-split report is an order of magnitude larger and stays regenerable (Regla 11: the command
is the contract, the artifact is the receipt).

**Environment (Regla 11):**

| Field | Value |
| :--- | :--- |
| Date | 2026-11-20 (smoke run 02:00–02:33 −04:00) |
| OS | Windows 11 Pro 10.0.26200 (64-bit) |
| CPU | 12th Gen Intel Core i5-1235U (Alder Lake, 10 cores / 12 logical, 15 W) |
| RAM | 31.78 GB |
| Runtime | Python 3.14.7 (win-amd64, non-venv) · `vantadb` **0.9.0** wheel built from `HEAD` `884363b5a` (workspace version is still 0.9.0 pre-bump; the binary is HEAD, not the PyPI wheel) |
| Embeddings | `fastembed` 0.8.1 · `onnxruntime` 1.29.0 · `BAAI/bge-small-en-v1.5` (384d) |
| Dataset | `longmemeval_s_cleaned.json`, 277,383,467 B, sha256 `d6f21ea9d60a…c3a442` (verified on this machine) |

**Limits (do not over-read):**

- **n=5 is a plumbing smoke, not a measurement.** It does not show the gate passes and
  it does not show it fails. The §19 full-500 text-only row (0.7617) remains the only
  full-split number in this section.
- The 42–55 h figure is **arithmetic from a measured per-chunk cost**, not a stopped-clock
  observation of a completed 500-question run. Treat it as a feasibility bound.
- `recall_all@5` and `recall_any@5` are never spliced into one claim (see `Limits` above);
  at n=5 with a single gold session they are numerically identical by construction.
- p99 is not produced by `evals/eval_longmemeval.py` (it reports p50/p95 only).
- Dense-path query latency (p50 134 ms) includes **query embedding**, while the text-only
  row above (p50 1.459 ms) does not — the two are not comparable.
- This is own-protocol retrieval evidence recall with a deterministic judge: **not**
  comparable to vendor leaderboards or LongMemEval QA-level (GPT-4o judge) numbers.

> **Scope note:** the `### Environment` and `### Limits` blocks that follow belong to the §19
> full-split run of 2026-09-30 (vantadb 0.7.0, text-only) — **not** to the ACT-02 smoke above.
> This subsection carries its own `Environment` table.

### Environment (Regla 11)

| Campo | Valor |
| :--- | :--- |
| Fecha | 2026-09-30 (re-run post-review F1; first run 2026-09-29) |
| OS | Windows 11 (10.0.26200) |
| CPU | Intel 12th Gen (Family 6 Model 154, 12 logical) |
| RAM | 31.78 GB |
| Runtime | Python 3.14.7 · vantadb 0.7.0 (memory backend) |

### Limits (do not over-read)

- Numbers are **own-protocol and deterministic** (no LLM reader/judge): they measure
  retrieval *evidence recall*, not QA accuracy — not comparable with vendor leaderboards
  or with published LongMemEval QA numbers.
- Use `recall_all@5` when comparing against LongMemEval's retrieval eval
  (`recall_all@k`/`ndcg_any@k`). `recall_any@5` is a hit-rate and overstates retrieval
  quality on the ~300/470 multi-evidence questions — never splice the two forms.
- `single-session-preference` (n=30) and abstention (n=30) are small-n cells.
- Token-economy is a word-count proxy; abstention is a score-threshold proxy
  (τ = 5th percentile of evidence-hit scores).
- `confidence` was uniformly `D_a=1.0` (bindings 0.7.0 do not expose declared confidence
  on `put`); the ECE row reflects that declared policy under the numeric clamp — it is
  not a runtime-calibrated probability.
- canonical_p99 remains the Regla 9 baseline for hot-path changes (§11); this section is
  the memory-quality harness, not a latency gate.

---

### Head-to-head — mem0 OSS (raw mode) vs vantadb (VER-09, 2026-09-30)

> **Scope:** the same VER-08 harness (`evals/memory_harness.py`, **unmodified** — 0 forks),
> same deterministic judge, same slice, same hardware. Runner layer + full protocol:
> `evals/runners/` (adapters + driver + `README.md`). **mem0 runs in raw mode**
> (`infer=False` — LLM extraction deliberately disabled; zero LLM calls, local ONNX
> embeddings); it is NOT mem0's default product pipeline (native mode pending owner
> keys/budget — declared, not measured).
>
> **Slice (declared):** first 10 questions of EACH of the 6 question types
> (`--sample-stratified 10`) over the full split — the file is type-block ordered, so a
> plain `--limit` slice would cover one type only (accidental cherry-picking). n=60
> questions, no `_abs` cells. Dataset sha256 `d6f21ea9…`.
>
> **Reproduce (Regla 11):**
>
> ```bash
> python evals/runners/head_to_head.py --systems vantadb,mem0 \
>     --data datasets/longmemeval/longmemeval_s_cleaned.json \
>     --sample-stratified 10 --label h2h-strat10
> ```

| Metric | vantadb 0.7.0 (text-only) | mem0 2.2.1 (raw: semantic+BM25, local) | Winner |
|---|---|---|---|
| **recall_all@5** (headline) | 0.7167 (43/60) | **0.9333** (56/60) | mem0 |
| recall_any@5 | 0.8833 (53/60) | **0.9833** (59/60) | mem0 |
| by type — recall_all@5 | knowledge-update 0.7 · multi-session 0.2 · single-session-assistant 0.9 · single-session-preference 0.8 · single-session-user 1.0 · temporal-reasoning 0.7 | knowledge-update 1.0 · multi-session 0.8 · single-session-assistant 1.0 · single-session-preference 0.9 · single-session-user 1.0 · temporal-reasoning 0.9 | mem0 (all cells) |
| Query latency p50 / p99 | **0.65 / 1.09 ms** | 550.0 / 663.7 ms | vantadb |
| Ingest QPS (docs/s) | **243.9** (2,900 docs / 11.9 s) | 1.3 (2,900 docs / 2,226 s) | vantadb |
| Write fidelity (exact-key) | 1.0000 | 1.0000 | tie |
| Token-economy p50 (words) | 10,119 | 10,019 | ≈tie |
| Isolation | 0 violations / 300 checks | 0 violations / 300 checks | tie |
| ECE (B=10) | 0.1167 → 0.0002 (T\*=6.83) | N/A (retrieval scores, not calibrated probabilities) | — |

**Reading honestly (wins and losses included):** on this declared slice, mem0's raw
configuration — local embeddings (fastembed `bge-small-en-v1.5`, 384d) + BM25 hybrid —
beats VantaDB's text-only path on evidence recall in **every** type cell, and the
multi-session gap dominates the headline (0.2 vs 0.8 `recall_all@5`: multi-evidence
questions need ALL evidence sessions inside the top-5, and lexical-only retrieval misses
paraphrases). VantaDB wins the operational capabilities by orders of magnitude **on this
same machine and slice**: ~0.65 ms vs ~550 ms per query (≈850×) and ~244 vs ~1.3 docs/s
ingest (≈187×) — the mem0-raw configuration pays its local embedding at write and query
time. Retrieved tokens are comparable.

**Limits (do not over-read):** (1) mem0-raw ≠ mem0's default pipeline — extraction is
disabled; native results will be published as their own row when commissioned; (2)
**different retrieval stacks, declared not equalized**: VantaDB ran its text-only path
(empty vector + `text_query`, per `vantadb-python/src/lib.rs:1146`) while mem0-raw embeds
every session locally — this compares each system's declared configuration, not
embeddings-vs-embeddings; (3) n=60 stratified slice, no `_abs` cells — not comparable with
the §19 full-500 headline (different slice, same metric); (4) mem0-raw embeds long
sessions through a 512-token model (internal truncation — declared); (5) query latency is
single-threaded, local, machine-load sensitive; (6) Zep and Letta were **not run** on this
slice — dispositions (no API key / architectural mismatch) live in `evals/runners/README.md`
with FINDs for the owner. Reports: `metricas/memoria/report_h2h_h2h-strat10_{vantadb,mem0}.json`
(gitignored — regenerate with the command above).

---

## 20. CI perf-bench gate — RETIRED 2026-10-29

> **Retired on `develop`:** the `perf-bench.yml` workflow is gone from
> `develop` and `benchmarks/compare_baseline.py` +
> `benchmarks/python_baseline.json` were removed with it (2026-10-25 de-bloat,
> `255db8208`). The three files still exist on `main`, which is the only branch
> where the workflow is registered and runnable — see
> [Operator state](#operator-state-and-the-attribution-verdict-2026-11-25-find-233)
> below for what that means in practice. Python-side regression on `develop` is
> covered by `scripts/bench_regression.py` like every other lane. What follows
> is kept as methodology record (bands + noise floor), not an operable gate.
>
> **Source of truth (retired):** ~~`benchmarks/compare_baseline.py` (bands + A/B mode) + `.github/workflows/perf-bench.yml` (workflow)~~.
> **Reproduce (Regla 11):**
>
> ```bash
> python benchmarks/compare_baseline.py --self-test   # prove all 15 band cases offline
> ```

### What the always-on gate detects — and what it cannot

The gate runs on push (`src/**`, `vantadb-python/**`, `benchmarks/**`, `Cargo.toml`/`Cargo.lock`) and via `workflow_dispatch`, comparing the median of 3 runs against `benchmarks/python_baseline.json`. Cross-VM spread measured on identical code (measured 2026-10-03, profile 10000/1000; runs 37088714140 / 37089421873 / 37089581213) is **1.7x–2.4x** on key metrics (`insert.p99` 16.8x) — GitHub rotates runner hardware, so the bands are calibrated to that noise floor:

| Family | Warn | Block |
| :--- | :--- | :--- |
| stable (`insert`, `rebuild`, `query_vector`) | >25% | >200% (≥3x) |
| quarantined (`query_hybrid`, `query_text`) | >15% | >300% **and** >0.5 ms absolute |
| `insert.p99_ms` | relative (warn only) | absolute: ≥100 ms |

The gate therefore detects **collapses (≥3x)**, not fine regressions (<2-3x). A profile mismatch (`insert.total_records` ≠ baseline) refuses to compare (fail-closed). For the fine signal in a controlled environment, use `cargo bench -p vantadb --bench canonical_p99` vs the baseline in §11.

### Same-job A/B (opt-in) — the fine-signal instrument

Dispatch the workflow with `ab_ref` set: wheel A is built from `ab_ref` and wheel B from the triggering ref **in the same job** (the machine factor cancels), then 3 alternated pairs `(A_i, B_i)` run — alternation cancels the warm-up ramp every job shows (adjacent-run deltas −1.2%..−22% on identical code, measured from the 2026-10-03 run logs) — and `compare_baseline.py --ab-runs` gates on the **median of the paired ratios**.

```bash
# A/B vs a ref (typically the commit that generated the current baseline):
gh workflow run perf-bench.yml --ref develop -f ab_ref=<ref-or-sha> -f size=10000 -f queries=1000 -f dim=128
gh run watch <run-id> --exit-status

# Calibration (same code on both sides — the measured deltas ARE the noise floor):
gh workflow run perf-bench.yml --ref develop -f ab_ref=$(git rev-parse HEAD)
```

- **Bands (provisional):** warn >15% / block >50% (median of paired ratios). `insert.p99` warns but never blocks (fsync jitter, 16.8x cross-VM). Calibrate the bands with the same-SHA dispatch above and tighten them with the measured noise floor (calibrated using baseline noise protocol).
- **Evidence per run:** every metric delta prints in the step log (`[ab] section.metric: B … vs A … (median delta …)`); artifact `vanta-benchmark-ab-results` carries side A's median.
- **Cost:** ~+5-9 min per invocation (2 wheel builds + 3 extra runs + wheel swaps) — opt-in only; the push gate stays ~4.5 min (measured, run 37089421873: rust-setup 1.1 min + wheel 0.7 min + bench 2.4 min).

### Post-push verification

```bash
gh run list --workflow=perf-bench.yml --limit 3 --json databaseId,conclusion,headSha
```

≥2 consecutive `success` runs on the pushed ref = the gate is stable.

### Operator state and the attribution verdict (2026-11-25, FIND-233)

The backlog asked this section's instrument to attribute a **+10-19%** post-0.8.0
delta (from `FIND-233`). Answering that required knowing what the instrument
*is*, so here is the operator state, each row backed by the command that shows
it (audited 2026-11-25 against `ness-e/Vantadb`):

| Question | Answer | Command |
| :--- | :--- | :--- |
| Does the workflow still exist? | **On `main` only.** Absent from `develop` since `255db8208` (2026-10-25 de-bloat), together with `compare_baseline.py` and `python_baseline.json` | `git ls-tree develop --name-only .github/workflows/` → no `perf` entry; `git show main:benchmarks/python_baseline.json` → still carries the 2026-10-03 re-baseline metadata |
| Has the A/B path ever run? | **No.** One run survives in total and its event is `push`, not `workflow_dispatch` | `gh api repos/ness-e/Vantadb/actions/workflows/364848308/runs --jq .total_count` → `1` |
| Which run? | `40592702083` · `2026-10-27T22:10:15Z` · `success` · `main` @ `3e1e21b3` · job **6m12s** | `gh run list --workflow perf-bench.yml --limit 10 --json conclusion,createdAt,headSha` |
| Can the `FIND-232` evidence be re-derived? | **No.** All four cited runs return `HTTP 404` — artifacts and logs deleted. The 1.7x-2.4x table survives only as transcription | `gh run view 37088714140 \| 37089421873 \| 37089581213 \| 36093538630 --json databaseId` → `404 Not Found` |

#### Intra-job noise floor, measured

Three sub-runs of the same profile (`10000 × 128d`, `1000` queries) inside **one**
job, **one** VM, **one** commit. That is the most generous floor this instrument
can offer: nothing but the scheduler differs between the columns.

| Metric | sub-run 1 | sub-run 2 | sub-run 3 | spread (max/min) |
| :--- | ---: | ---: | ---: | ---: |
| ingest throughput (rec/s) | 230.19 | 243.59 | 243.37 | **5.8%** |
| `query_vector.p50` (ms) | 2.2630 | 2.2308 | 1.9384 | **16.7%** |
| `query_vector.p95` (ms) | 2.6754 | 2.5325 | 2.3638 | **13.2%** |
| `query_vector.p99` (ms) | 2.8245 | 3.0010 | 2.9553 | **6.2%** |
| `query_hybrid.p50` (ms) | 5.4610 | 6.1058 | 4.5494 | **34.2%** |
| `query_hybrid.p95` (ms) | 6.9599 | 7.3392 | 5.1622 | **42.2%** |
| `query_hybrid.p99` (ms) | 11.7452 | 12.2807 | 10.5246 | **16.7%** |
| `query_text.p50` (ms) | 0.0047 | 0.0047 | 0.0047 | 0% |

**Reproduce (Regla 11):** `gh run view 40592702083 -R ness-e/Vantadb --log` — one
`Vector HNSW` and one `Hybrid Fusion` line per sub-run. Environment: GitHub-hosted
`ubuntu-latest` (Azure `eastus2`), job `6m12s`, median-of-3 comparator, same
profile the baseline was generated with.

**Reading.** A median of 3 inherits 13-42% of spread on the vector/hybrid
families *with the machine held constant*. The warn band that gates the
quarantined family (>15%) sits **below** that floor, which is why that run
emitted two warnings (`query_text.p95 +62.1%`, `p99 +17.5%`) on sub-10 µs
numbers where ~3 µs of absolute jitter is the entire signal.

#### Why the +10-19% cannot be attributed

The delta the backlog asked to attribute (baseline run `36093538630`,
2026-09-25, ref `114f55f0`, vs the 2026-10-03 runs) is: `query_vector` p50
**+15.7%** / p95 **+19.3%**, `query_hybrid` **+10.7%** / **+8.5%**, `insert`
**−2%**, `rebuild` **−1.3%**, `text` **+8-13%**.

| Delta | Value | Intra-job floor | Cross-VM floor | Verdict |
| :--- | ---: | ---: | ---: | :--- |
| `query_vector.p50` | +15.7% | 16.7% | +70%..+140% | inside the noise |
| `query_vector.p95` | +19.3% | 13.2% | +70%..+140% | 1.46x the intra-job floor, 3.6x below the cross-VM one → inside |
| `query_hybrid.p50` | +10.7% | 34.2% | +70%..+140% | inside the noise |
| `query_hybrid.p95` | +8.5% | 42.2% | +70%..+140% | inside the noise |
| `insert` | −2% | 5.8% (throughput) | +70%..+140% | inside the noise |
| `rebuild` | −1.3% | n/a (single batch) | +70%..+140% | inside the noise |
| `text` | +8-13% | µs-scale | +70%..+140% | inside the noise |

The original comparison spans **nine days and different runners**, so the
applicable floor is the cross-VM one (`1.7x-2.4x`, i.e. +70%..+140%); every
quoted delta is 4-9x smaller than that. Against the stricter same-machine floor,
only `query_vector.p95` exceeds it (+19.3% vs 13.2%, a factor of 1.46) — and it
is still 3.6x below the cross-VM floor that actually applies to the comparison.

**Verdict: not attributable.** Not "it was the VM" either — the honest statement
is that this instrument cannot separate code from machine at that amplitude, and
the A/B that could (`ab_ref=114f55f0`) was never dispatched.

#### Decision (2026-11-25) — accept the noise

| Option | Verdict | Cost |
| :--- | :--- | :--- |
| (a) CPU calibration before the bench | **Rejected** | **≈+1 min per run, recurring** (estimate: 111 kB package + one `sysbench cpu --time=10` pass per arm, ×3 — `sysbench` is in `noble/universe`, [packages.ubuntu.com](https://packages.ubuntu.com/noble/sysbench)) = +15-22% of a 4.5-6.2 min job. It normalises CPU only: `insert.p99` is fsync-bound (16.8x cross-VM) and every number crosses PyO3, so one factor cannot model three regimes. It is also unvalidatable now — the multi-VM runs it would calibrate against were deleted. |
| (b) Same-job A/B as the only path | **Right method, not adopted as the path** | **11-15 min per invocation** on a runner like today's (6m12s base + 5-9 min A/B overhead), opt-in. Adopting it as the only path means resurrecting a workflow `FIND-317` retired and the 2026-10-25 de-bloat removed: re-litigating a closed decision with no new evidence. |
| (c) Accept the noise; keep the calibrated bands | **CHOSEN** | **0 min recurring, 0 lines of code.** The bands stay as `FIND-232` calibrated them; on `develop` there is no gate left to band, and no new run data exists to re-derive them. |

#### What that floor implies for the live comparator (2026-11-25, BENCH-BAND)

The floor above is why the Criterion comparator's band could not stay at 5%.
16.7% (`query_vector.p50`, the tighter of the two families) and 42.2%
(`query_hybrid.p95`, the worst) are spreads measured with nothing but the
scheduler differing, on a median-of-3 that was supposed to absorb exactly that —
so a 5% band fires on noise by construction. `scripts/bench_regression.py` now
defaults to **10%**, and its primary source is its own measured run-to-run spread
(7-9% on `canonical_p99`, see §11); the table above is corroboration from a
*different* instrument, not the same measurement.

That is not a reversal of option (c): (c) kept the *retired Python* gate's bands
untouched because no gate is left on `develop` to band, while this is the
Criterion lane that still runs. The cost is one constant and its comment. The
ceiling — a real 8% regression now reads as `stable`, and no longer blocks the
`analyze` baseline promotion — is written next to that constant and in §11.

**Escalation**, if the attribution must be answered — no code change, nothing
recurring:

```bash
gh workflow run "PERF: Benchmarks — Python Integration" -R ness-e/Vantadb \
  --ref main -f ab_ref=114f55f0 -f size=10000 -f queries=1000 -f dim=128
gh run watch <run-id> --exit-status
```

Budget **11-15 min** and calibrate the A/B bands in the same campaign with a
same-SHA dispatch (`-f ab_ref=$(git rev-parse main)`), which measures the
same-job ratio floor directly instead of inferring it.

**If the fine signal ever becomes load-bearing**, the instrument to build is not
a calibrated wall clock: deterministic measurement by instruction counts
(Valgrind, via [`iai-callgrind`](https://docs.rs/iai-callgrind/latest/iai_callgrind/),
which documents "consistent measurements even in virtualized CI environments")
sidesteps the machine factor rather than normalising it. That is a decision for
whoever owns §11, not a change made here.

---

## 21. BEIR/MTEB recall@k vs sqlite-vec (BENCH-02) — BEIR SciFact, test split

> **Source of truth:** `benchmarks/beir_recall_bench.py` (harness) + `metricas/benchmarks/beir_recall_report.json` (regenerable artifact, gitignored).
> **Reproduce (Regla 11):**
>
> ```bash
> .venv/Scripts/python benchmarks/beir_recall_bench.py
> # defaults: --dataset scifact --split test --model all-MiniLM-L6-v2 --k 10 --top-k 100 --seed 42 --engines vanta,sqlite-vec
> ```
>
> First run downloads the dataset (~8 MB) from the HuggingFace mirror `mteb/scifact` into `benchmarks/datasets/` (cached, gitignored). Offline self-test: `--self-test`.

### What this measures — and what it does not

Retrieval **quality** on a real text corpus: **`recall@k` against human relevance judgments (qrels)** with MTEB/TREC semantics — `recall@k = |top-k ∩ relevant| / |relevant|`, averaged over queries — plus **nDCG@10**, MTEB's main retrieval metric (MTEB paper §3.2, [arXiv:2210.07316](https://arxiv.org/abs/2210.07316)). Every engine retrieves over the **same embeddings** (all-MiniLM-L6-v2, mean-pool + L2 norm, 384d, max_seq 256, local ONNX export of rev `1110a24`), so the comparison isolates the retrieval/index layer, not the model.

- **Not comparable with:** §2 / §7 / §8 (different datasets and metrics), `competitive_bench.py` (`recall_at_k` there = fidelity of approximate search vs exact kNN on vector datasets — this section also reports that, as `index-recall`), and MTEB leaderboard values (different runtime/export; values here are pipeline-specific).
- **Both engines are exact on this corpus.** sqlite-vec (vec0) is a brute-force scan; VantaDB routes to its **flat exact scan** at this size — `flat_threshold` defaults to 10,000 nodes (`src/config.rs:347`, `VANTADB_FLAT_THRESHOLD` unset in this run) and `use_flat_search()` picks the flat path when `nodes.len() <= threshold` (`src/index/search/neighbors.rs`). `index-recall` = 1.0 is therefore expected by construction for both; the qrels recall they reach is the retrieval-quality ceiling of the declared embedding + ranking stack, not an ANN-fidelity result.

### Results — BEIR SciFact (`mteb/scifact`, split `test`), 300 queries, corpus 5,183 docs, single run 2026-10-06

> Re-run 2026-10-30 con el harness actual (self-test 16/16, salida a `metricas/`):
> calidad **idéntica dígito a dígito** (pipeline determinista); latencias dentro
> del rango del caveat (ingest 33.70 s, q p50 10.876 / p99 28.618 ms).

| Engine | recall@1 | recall@10 | recall@100 | nDCG@10 | index-recall@1/10/100 | ingest (s) | q p50 (ms) | q p99 (ms) |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| exact kNN (numpy, ceiling) | 0.4823 | 0.7833 | 0.9250 | 0.6451 | 1.0 | 0.00 | 0.208 | 0.480 |
| **VantaDB** | **0.4823** | **0.7833** | **0.9250** | **0.6451** | **1.0** | 26.268 | 7.088 | 19.413 |
| sqlite-vec 0.1.9 | 0.4823 | 0.7833 | 0.9250 | 0.6451 | 1.0 | 0.084 | 8.489 | 12.466 |

**Reading the number.** At this corpus size (5,183 nodes) VantaDB's search is the **flat exact scan**, not the HNSW graph (see the bullet above; the JSON report records `vanta_search_mode_at_corpus_size: "flat-exact"`). So both engines are exact here, `index-recall` = 1.0000 for both is by construction, and the number that matters is the **retrieval quality of the declared embedding + ranking stack: recall@10 = 0.7833 / nDCG@10 = 0.6451** — equal for VantaDB, sqlite-vec and the numpy ceiling, as expected when every engine is exact over the same embeddings. The pipeline is cross-validated against the published MTEB reference for this model on SciFact — **nDCG@10 = 64.51** (MTEB paper appendix Table 11, [arXiv:2210.07316v2](https://arxiv.org/abs/2210.07316v2); for binary qrels the linear and exponential gain conventions coincide) — the measured 0.6451 reproduces it to the last published digit. Measuring the **HNSW graph** itself requires a corpus above `flat_threshold` or `VANTADB_FLAT_THRESHOLD=0` (set to 0 to disable the flat path, `src/config.rs:903`) — tracked in development backlog.

### Methodological notes (Regla 11)

- **Dataset/split:** `mteb/scifact` on HuggingFace (BEIR SciFact; reference [allenai/scifact](https://github.com/allenai/scifact), license cc-by-nc-4.0). Corpus 5,183 docs; eval set = the 300 test queries with qrels (339 judgments). The canonical UKP host was unreachable from the dev network at implementation time (2026-10-06); the HF mirror carries identical files (ids verified: 300/300 query-ids, 283/283 corpus-ids).
- **Seed:** 42 — controls the deterministic query subsample when `--limit-queries` is used (default: all queries). The reported run used all 300.
- **Environment:** Windows 11 Pro · 12th Gen Intel Core i5-1235U (10c/12t) · 31.78 GB RAM · Python 3.11.9 · `vantadb-py` 0.8.0 (editable install) · `sqlite-vec` 0.1.9 · `onnxruntime` 1.26.0. VantaDB config: `flat_threshold` = 10,000 (default; `VANTADB_FLAT_THRESHOLD` unset) → **flat exact scan** at 5,183 nodes; `engine_config` in the JSON records it. (Python reports the OS as `Windows-10-10.0.26200-SP0` — a known Win11 reporting quirk; the OS is Windows 11 Pro.)
- **Latency caveat:** single run, single machine; recall values are deterministic for this pipeline, latency/ingest values vary run-to-run (VantaDB ingest observed 12.6–26.3 s across runs on the same machine, machine load dependent). The exact-kNN row is a brute-force numpy reference (no index). VantaDB's ingest includes index + derived-index build; sqlite-vec's ingest is a row append — speed is not the axis measured here (see §7 and `competitive_bench.py`).
- **Scale caveat:** 5,183 vectors is below `flat_threshold` (10,000) and below any meaningful HNSW operating range; the exact-scan tie here is not evidence about approximate-search quality at larger corpora (see §1 stress protocol for 10K-100K for a real-HNSW measurement).
- **Competitor choice:** sqlite-vec was selected over pgvector because pgvector requires a PostgreSQL server (Docker unavailable in the dev environment; native install outside this harness's no-docker philosophy) — tracked in development backlog.
- **Ground-truth caveat (2026-10-30):** the pinned upstream snapshot
  (`98d7416`, Sept-2025 cleaning) carries disputed labels — the third-party
  review `agentscope-ai/ReMe_longmemeval_clean_s_v2` corrected 77/500 records
  (15.4%: 57 answers, 58 evidence sets, mostly `temporal-reasoning`, incl.
  future-info leaks). Our numbers use upstream GT; re-running on ReMe GT may
  shift recall cells. Not adopted yet: different GT = different leaderboard.

---

## 22. Cifrado en reposo: el coste medido (W7 · ADR-0057)

> **Qué mide esta sección y qué NO mide.** `benches/canonical_p99.rs` (§11) es un
> `CPIndex` **puro en memoria**: sin E/S de storage, sin vector store, sin cifrado.
> Con y sin la feature `encryption` mediría **lo mismo**, así que **no puede**
> medir el coste del cifrado en reposo. §22 introduce `benches/encrypted_p99.rs`,
> que mueve el **`StorageEngine` real** (WAL + VantaFile + backend-KV + imagen HNSW
> en disco) con la feature `encryption` encendida y una clave válida: los envelopes
> están de verdad en el camino de escritura y de lectura.
>
> **Fuente:** nota de la wave `docs/dev/reviews/2026-10-21-w7-cifrado-coste.md`
> (método, auto-verificaciones y lectura). **Regla 9 + Regla 11:** cada cifra lleva
> comando, entorno y fecha.

### 22.1 Comandos (Regla 11)

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

# 1) Compilar SOLO el target del bench, UNA variante cada vez, -j 1
#    (dos compilaciones simultaneas revientan: el pagefile son 8 MB -> os error 1455)
cargo build -p vantadb --profile bench --bench encrypted_p99 -j 1
cargo build -p vantadb --profile bench --bench encrypted_p99 --features encryption -j 1

# 2) Medir: 3 corridas POR VARIANTE, INTERCALADAS (P1, E1, P2, E2, P3, E3)
#    -> una invocacion = una corrida (el bench escribe sus numeros en
#       ENCRYPTED_P99_OUT linea a linea, asi una corrida muerta deja su rastro)
$env:ENCRYPTED_P99_SCALE  = "25000"                    # escala medida (ver 22.3.1)
$env:ENCRYPTED_P99_RUNS   = "1"
$env:ENCRYPTED_P99_WARMUP = "0"                        # mismo metodo que canonical_p99
$env:ENCRYPTED_P99_OUT    = "target\w7-cert\P1.results.txt"

target\release\deps\encrypted_p99-<hash>.exe --bench    # sin cifrar
target\release\deps\encrypted_p99-<hash>.exe --bench    # con cifrar (--features encryption)

# 3) WAL (3 modos de sync x 4 tamanos de lote):
cargo build -p vantadb --profile bench --bench wal_throughput -j 1
cargo build -p vantadb --profile bench --bench wal_throughput --features encryption -j 1
target\release\deps\wal_throughput-<hash>.exe --bench
target\release\deps\wal_throughput-<hash>.exe --bench
```

> **Por que `--bench`, y sin `--`:** criterion decide su modo por el flag
> `--bench` (criterion 0.8.2, `lib.rs:958`): sin el flag, `test_mode = true` → **1
> iteracion, sin perfil, sin estimaciones**. Y PowerShell reenvia el `--` al binario
> nativo, lo que rompe el parseo de clap: el flag se pasa **directo**, sin separador.
> **Por que `cargo build --profile bench --bench <t>` y no `cargo bench`:** `cargo bench`
> construye tambien los **binarios** del paquete, y el link LTO de `vanta-cli` se queda
> **sin memoria** (`rustc-LLVM ERROR: out of memory`) en una maquina compartida. El
> comando de arriba usa **el mismo perfil** (`bench` = `release` + `debug = 1`). La medicion
> se lanza sobre el binario, sin el lock de artefactos de cargo.

### 22.2 Entorno (Regla 11)

| Campo | Valor |
| :--- | :--- |
| Fecha | **2026-10-21**, 19:59:07 → 22:21 (6 invocaciones intercaladas) |
| OS | Windows 11 Pro (10.0.26200) |
| CPU | 12th Gen Intel Core i5-1235U (10c/12t) |
| RAM | 31.78 GB (32.6 GiB utiles) — **12.33 GB libres al empezar**, **11.57 GB libres al terminar** |
| Commit charge | **28.29 / 35.78 GB (79,1 %) al empezar** → **29.34 / 35.78 GB (82,0 %) al terminar** (el limite subio a 37.79 GB durante P1: Windows expandio el pagefile) |
| Disco C: | 18.33 GB libres al empezar → 20.59 GB al terminar (el tempdir del bench se borra entre invocaciones) |
| Ruido | **0 procesos de compilacion y 0 procesos de bench** durante toda la medicion (ver §22.3.1: el intento anterior estaba contaminado por procesos zombis) |
| Toolchain | rustc 1.95.0 / cargo 1.95.0 (`x86_64-pc-windows-msvc`) |
| Perfil | `bench` = `release` (`opt-level 3`, `lto = "thin"`, `codegen-units = 1`) + `debug = 1` |
| Dataset | seed 42, **25 000 × 1536d**, `StdRng::seed_from_u64(42)` (identico a `benches/canonical_p99.rs` de entonces); 1000 queries, `top_k = 10` |
| Perfil de medicion | `benches/common::apply_fixed_profile` (warmup 3 s / measure 5 s, confianza 0.95, `sample_size(10)`) |
| Nota 2026-10-29 | `encrypted_p99` usa desde entonces GloVe-100 real (25k×100d + queries held-out); las cifras de esta sección siguen siendo válidas para el código/dataset de su fecha |
| Protocolo | **3 corridas por variante, mediana**; variantes **intercaladas** (P1, E1, P2, E2, P3, E3); una invocacion = una corrida |
| Commit | `4fb9f02` (`develop`); `src/`, `benches/` y `Cargo.toml` **identicos** entre las dos compilaciones (verificado: `git diff` del arbol de fuentes vacio y los commits intermedios del bot son **solo de docs**) |
| **Estado del codigo medido** | **anterior al "Paso 0"** (`6edc635f`, 22:10: del 2026-10-21, que reduce las copias por candidato de 5 a 3 y la cache de 1 entrada a LRU). Los dos binarios se construyeron a las **18:26** y **19:45**, antes de ese commit, y **ningun commit toco `src/` entre las 18:00 y las 20:00** ⇒ las dos variantes difieren **solo** en la feature. **Esta cifra es la del estado pre-Paso 0**; la del estado **post-Paso 0** — que es el que evalua el gate hoy — esta en **§22.4** (`docs/dev/benchmarks/`, step 5 cerrado) |
| Binarios | claro `sha256 AF7F2EA3…` (`encrypted_p99-6d1dc71414ddeff9.exe`, 6.38 MB) · cifrado `sha256 AE24C825…` (`encrypted_p99-62f8977607dfeae8.exe`, 6.70 MB). **Los dos compilados desde el mismo arbol**, la unica diferencia es la feature |
| Config | `Config::default()` (backend **Fjall**, `sync_mode = Periodic`, `flat_threshold = 10000`) + `with_encryption(<hex 32 B>)` + `with_flush_threshold(1000)` |
| Clave | **Fuente 1 de 3** de la precedencia (ADR-0057 D2): `Config::encryption_key` programatica → `VANTADB_ENCRYPTION_KEY` → `…_KEY_FILE` → `…_KEY_CMD`. En la maquina de medicion no hay ninguna variable `VANTADB_*` seteada |

### 22.3 Resultados

#### 22.3.1 La escala medida: 25 000 × 1536d, y por que no es la del plan

La escala del plan es **100 000 × 1536d**. En esta maquina **cabe** (el intento
anterior murio con `os error 1450` por culpa del *commit charge* al limite con
3 agentes compilando; aqui no habia ninguno), pero **no es affordable con el
protocolo completo**: el `insert` de 100k mide **~35-40 min por invocacion** y
el grupo de criterion del bench son 1000 queries × 10 muestras (≈ 10-20 min
mas) ⇒ **~6 h** para las 6 invocaciones intercaladas, y las 6 son las que
exige el plan (3 corridas por variante, mediana).

La escala medida es **25 000 × 1536d**, y la eleccion **no es arbitraria**:

1. **25 000 > `flat_threshold` (10 000) ⇒ el indice usa el camino HNSW (ANN), el
   mismo que ejercita el dataset canonico de 100k.** El motor enruta a
   **barrido plano (fuerza bruta)** cuando `nodes.len() <= flat_threshold`
   (`src/index/search/neighbors.rs:57`, `use_flat_search`), y
   `Config::default()` fija ese umbral en **10 000** (`src/config.rs:359`), que
   `StorageEngine::open` propaga al indice (`src/storage/engine/init.rs:462`).
   **Por tanto 10 000 y 5 000 —las dos escalas de reserva que se habían
   propuesto— son invalidas para esta comparacion**: miden un barrido sobre
   *todos* los vectores, que es otro workload, no el camino ANN que mide el
   dataset canonico. Lo mismo invalida las cifras de **2 000 × 1536d** publicadas
   anteriormente en esta seccion (estaban en el regimen plano).
2. **Los artifacts caben en el page cache** (~450 MB: WAL + vstore + imagen
   HNSW) ⇒ la medicion es de **CPU**, que es lo que el cifrado cambia, no de la
   E/S de la maquina.
3. **En el regimen HNSW el coste por query del cifrado lo fija `ef_search`**
   (los candidatos que visita el recorrido), **no `n`**: el coste del
   descifrado por candidato es el mismo a 25k y a 100k, ⇒ **el delta del
   regimen HNSW no puede colapsar a 0** al subir a 100k. Lo que **no** se ha
   medido es su **valor exacto** a la escala canonica (§22.3.5).

La comparacion valida es **cifrado vs claro en el mismo bench, la misma maquina
y la misma escala**. El baseline de **§11 (p99 4,9987 ms, 2026-09-25)** es el
bench **in-memory** (`canonical_p99`): con y sin la feature `encryption` mediria
**exactamente lo mismo**, asi que **no puede servir de umbral del coste
at-rest** y **no se compara** con las cifras de aqui.

#### 22.3.2 Motor real (`benches/encrypted_p99.rs`) — 3 corridas, mediana

`n = 25 000 × 1536d`, seed 42, `Config::default()` (Fjall) + `flush_threshold=1000`
+ `with_encryption(<hex 32 B>)`; variantes **intercaladas** (P1, E1, P2, E2, P3, E3).
Corrida del **2026-10-21 19:59-22:21** (binarios con las auto-verificaciones
activas: `mode=plaintext wal_version=Some(3)` / `mode=encrypted wal_version=Some(4)`,
`hits=10` en las 6 corridas, las 6 con `exit_code=0`).

| Métrica | Sin cifrar (min / **med** / max) | Cifrado (min / **med** / max) | Δ mediana | Spread claro | Spread cifrado | Umbral 15 % |
| :--- | :---: | :---: | ---: | ---: | ---: | :--- |
| **search p50** (ms) | 6.8135 / **13.2733** / 16.9805 | 35.3191 / **53.0399** / 63.3524 | **+299,6 %** | +149 % | +79 % | superado |
| **search p95** (ms) | 12.0319 / **20.2060** / 29.2015 | 57.9409 / **85.3295** / 116.3134 | **+322,3 %** | +143 % | +101 % | superado |
| **search p99** (ms) | 15.7945 / **40.5614** / 41.1132 | 77.4924 / **117.7418** / 192.2276 | **+190,3 %** | +160 % | +148 % | **SUPERADO** |
| `insert` 25 000 nodos (s) | 742.1 / **795.4** / 1044.7 | 452.8 / **805.0** / 1599.1 | +1,2 % | +41 % | +253 % | dentro (ruido) |
| `flush` (reescribe la imagen HNSW) (s) | 0.833 / **1.509** / 2.990 | 1.185 / **1.418** / 1.681 | −6,0 % | +259 % | +42 % | dentro (ruido) |
| `cold start` (cerrar + reabrir) (s) | 1.760 / **2.675** / 4.850 | 2.664 / **3.940** / 7.341 | **+47,3 %** | +176 % | +176 % | superado |

**El gate del 15 % queda SUPERADO en el p99: +190,3 % — y el veredicto es
concluyente, no un artefacto de ruido.** El criterio de decision se fijo
**antes** de ver los numeros (banda de las 3 corridas de cada variante, sin
supuestos estadisticos):

- **A) gate superado** si `max(claro) × 1,15 < min(cifrado)` → **41,1132 × 1,15 = 47,28 < 77,4924 ⇒ VERDADERO**;
  es decir, **las 3 corridas cifradas son mas de un 15 % peores que las 3 claras**;
- B) gate cumplido si `max(cifrado) < min(claro) × 1,15` → **192,23 < 18,16 ⇒ falso**.

El delta por par intercalado (P1/E1, P2/E2, P3/E3) es **+373,9 %**, **+186,4 %**
y **+390,6 %**: los tres pares, con la deriva de la maquina repartida entre las
dos variantes, apuntan al mismo signo y a un orden de magnitud muy por encima
del umbral. La segunda medicion independiente (el grupo de criterion del bench,
que corre sobre el motor **reabierto** y con su propio intervalo de confianza)
**confirma** el resultado y **sus intervalos no se solapan**:

| Invocacion | criterion (1000 queries, motor reabierto) | CI 95 % |
| :--- | ---: | :--- |
| P1 | 18 758,9 ms | [17 878,6 · 19 792,2] |
| E1 | 59 935,8 ms | [59 386,1 · 60 416,4] |
| P2 | 14 453,1 ms | [13 697,2 · 15 155,1] |
| E2 | 57 257,6 ms | [56 163,9 · 58 296,5] |
| P3 | 9 689,7 ms | [8 445,6 · 11 235,3] |
| E3 | 40 409,9 ms | [38 749,8 · 42 028,7] |

(medianas: 14 453,1 ms sin cifrar vs 57 257,6 ms cifrados ⇒ **+296,1 %**.)

> Las corridas incluyen las **auto-verificaciones** del bench: la cabecera del
> WAL **en disco** dice v3 (claro) o v4 (cifrado) — no solo la presencia del
> registro —, el registro y la version del WAL tienen que coincidir, y la
> busqueda tiene que devolver hits (`hits=10` en las 6 corridas) o la corrida
> falla en vez de publicar un p99 rapido y falso.

#### 22.3.2.1 Por que esta medicion **si** es certificable (y la anterior no)

El intento anterior quedo invalidado por **ruido**, no por el cifrado. La causa
concreta no era "la maquina compartida" en abstracto, sino **dos procesos
zombis** que nadie cerro:

1. una corrida de 100k del intento anterior (`w7-meas.ps1`) **siguio viva**
   41 min despues de que su sesion terminara, con 2 009 s de CPU quemados y
   613 MB de working set, y **bloqueaba el enlazado** del binario (LNK1104:
   `no se puede abrir el archivo ...encrypted_p99-...exe`);
2. una segunda medicion (`w7-25k.ps1`, escala 25 000) **arranco en paralelo**
   de esta, con lo que las dos contendian por CPU y disco.

Ambas se detuvieron antes de medir, y a partir de ahi la maquina estuvo
**realmente en silencio**: 0 procesos de compilacion, 0 procesos de bench,
12,33 GB de RAM libres y commit charge al 79,1 %. El spread intra-variante que
queda (+148 % en el p99 cifrado) es **deriva termica/de cache** de la sesion, no
competencia: el `insert` de las 6 corridas cae de forma monotone (1045 → 795 →
742 s en claro) porque la maquina se **calienta** a lo largo de las 2,5 h, y esa
deriva afecta a **las dos variantes por igual** gracias al intercalado. Por eso
el veredicto se apoya en el **solapamiento de las bandas** (criterio A) y no en
la mediana sola.

> **Correccion (2026-10-22): el spread de esta seccion no es solo "deriva
> termica".** Al re-medir el gate *post*-Paso 0 (§22.4) se vio que estas 6
> corridas cubren **dos estados de maquina**: **P1 y E1 corrieron bajo presion de
> memoria** (P1 baja a **7,22 GB libres / 95,1 % de commit**; E1 arranca con
> 8,20 GB / 90,2 %), y de P2 en adelante la maquina esta en calma (>= 10,28 GB
> libres, commit <= 85,4 %). El `insert` cae de forma monotone (1045 → 795 →
> 742 s) porque la maquina se **descomprime**, no porque se caliente.
> **El veredicto de esta seccion no cambia** —las 3 bandas siguen sin solaparse y
> los 3 pares apuntan al mismo signo— pero **su cifra (+190,3 %) no es una base
> comparable** con la de §22.4: la mediana en claro la fija P1 (medida bajo
> presion) y la mediana cifrada la fija E2 (medida en calma). La comparacion
> "like for like" es el **par en calma P3/E3** (+390,6 %): §22.4.3.

#### 22.3.2.2 La re-medición **post-Paso 0** (2026-10-22): el gate del 15 % **sigue superado**

> **Qué es esto y qué relación tiene con §22.3.2 y con §22.4.** §22.3.2 mide
> el estado de código **anterior** al "Paso 0" (`6edc635f`: 5 → 3 copias del
> payload por candidato y la cache de 1 entrada → LRU acotada por bytes). Esta
> subsección y **§22.4** son las dos **re-mediciones post-Paso 0** del gate,
> hechas en **sesiones independientes** (y con los **mismos binarios**:
> `sha256 06FEC524…` / `1D941139…`). Los dos veredictos **coinciden**
> (A) gate superado), y por eso la conclusión no depende de una sola serie.
> La diferencia entre las dos series es **de método**: §22.4 tiene las **3+3
> corridas** con las 3 en claro publicables; esta serie Sufrió la degradación de
> memoria de su sesión y publica **2 de 3** en claro, por lo que su número
> publicable es el del **grupo de criterion** (el estimador con CI) y no el `p99`
> de la pasada medida.

**Comando** (Regla 11) — los dos binarios del **mismo `src`** (hash del árbol de
fuentes verificado idéntico antes y después de las dos compilaciones:
`SRC_SHA256=8F6082F82D8F8B142DF1EE03117AB1E4702106D4FAB756661293921AA6ADDEFC`):

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

cargo build -p vantadb --profile bench --bench encrypted_p99 -j 2
cargo build -p vantadb --profile bench --bench encrypted_p99 --features encryption -j 2

# Medición: 3 corridas POR VARIANTE, INTERCALADAS (P1, E1, P2, E2, P3, E3);
# una invocación = una corrida (el bench vuelca sus números línea a línea).
$env:ENCRYPTED_P99_SCALE  = "25000"
$env:ENCRYPTED_P99_RUNS   = "1"
$env:ENCRYPTED_P99_WARMUP = "0"        # mismo método que canonical_p99
$env:ENCRYPTED_P99_OUT    = "target\f598-post\<tag>.results.txt"

target\f598-post\encrypted_p99_plain.exe --bench   # sin cifrar
target\f598-post\encrypted_p99_enc.exe   --bench   # con cifrar (--features encryption)
```

**Entorno** (Regla 11):

| Campo | Valor |
| :--- | :--- |
| Fecha | **2026-10-22**, 01:27:02 → 03:10:02 (5 corridas publicables) |
| OS | Windows 11 Pro (10.0.26200) |
| CPU | 12th Gen Intel Core i5-1235U (10c/12t) |
| RAM | 31.78 GB — **12,63 GB libres al empezar, 8,58 GB al terminar** (la sesión se degradó: el *commit charge* subió de 28,1 GB a 33,3 GB, 79 % → 88 %) |
| Toolchain | rustc 1.95.0 / cargo 1.95.0 (`x86_64-pc-windows-msvc`) |
| Perfil | `bench` = `release` (`opt-level 3`, `lto = "thin"`, `codegen-units = 1`) + `debug = 1` |
| Dataset | seed 42, **25 000 × 1536d** (`StdRng::seed_from_u64(42)`); 1000 queries, `top_k = 10` |
| Commit | `c1851c85` (contiene el Paso 0 `6edc635f`); `src/`, `benches/` y `Cargo.toml` idénticos entre las dos compilaciones |
| Binarios | claro `sha256 06FEC524…` · cifrado `sha256 1D941139…` — **los dos del mismo `src`**, la única diferencia es la feature |
| Config | `Config::default()` (backend **Fjall**, `flat_threshold = 10000`) + `with_encryption(<hex 32 B>)` + `with_flush_threshold(1000)` |
| Auto-verificaciones | `mode=plaintext wal_version=Some(3)` / `mode=encrypted wal_version=Some(4)`, `hits=10` en las 5 corridas |

##### La escala: 25 000 × 1536d (y por qué 15 000 no sirve)

**25 000 es la escala de referencia de W7** y la **más pequeña del régimen HNSW**:
por encima de `flat_threshold` (10 000) la búsqueda **lee el vector del vstore y
descifra** (`src/index/search/neighbors.rs:57`); a 10 000 o menos es un barrido
plano que **no toca el ciphertext** ⇒ no puede medir el coste del cifrado. Por
eso la escala de reserva de **10 000 es inválida** para esta comparación.

**La caja dejó de sostener los 25 000 a mitad de la sesión**: el `p50` de la
variante **clara** —el criterio de "cabe en RAM" del bench— subió de 7,05 ms
(01:27) a 9,74–11,37 ms (03:00–03:10), por encima del límite de 8 ms
(`ENCRYPTED_P99_MAX_P50_MS`). Se probó **bajando a 15 000 × 1536d** y la corrida
en claro salió **aún peor** (`p50` 11,94 ms, `p99` 78,17 ms, `ram_bound=EXCEEDED`):
el problema no era el tamaño del *working set* sino la **presión de memoria de
la máquina** (commit charge al 91,5 %, 7,6 GB libres), que hace que el mmap
vaya a disco. **Se publica, por tanto, a 25 000** (la escala de referencia) y
**el descarte de 15 000 queda documentado** (`target/f598-post-15k/P1.results.txt`).

##### Resultados — la pasada medida (1 × 1000 queries, la métrica del plan)

| Métrica | Sin cifrar (min / **med** / max) | Cifrado (min / **med** / max) | Δ mediana | Spread claro | Spread cifrado | Umbral 15 % |
| :--- | :---: | :---: | ---: | ---: | ---: | :--- |
| **search p50** (ms) | 7.0527 / **7.3787** / 7.7047 | 10.2331 / **11.7812** / 14.1960 | **+59,7 %** | +9 % | +39 % | **superado** |
| **search p95** (ms) | 9.4975 / **10.9053** / 12.3130 | 12.7310 / **15.9504** / 23.9401 | **+46,3 %** | +30 % | +88 % | superado |
| **search p99** (ms) | 11.4618 / **16.7590** / 22.0561 | 15.3712 / **20.5646** / 36.5360 | **+22,7 %** | **+92 %** | **+138 %** | superado |
| `insert` 25 000 nodos (s) | 395.8 / **477.0** / 558.1 | 432.6 / **514.2** / 765.2 | +7,8 % | +41 % | +77 % | dentro (ruido) |
| `flush` (reescribe la imagen HNSW) (s) | 0.974 / **0.996** / 1.018 | 0.875 / **0.898** / 1.136 | −9,8 % | +5 % | +30 % | dentro (ruido) |
| `cold start` (cerrar + reabrir) (s) | 1.649 / **1.7045** / 1.760 | 2.261 / **2.3260** / 5.658 | **+36,5 %** | +7 % | +150 % | **superado** |

> **n = 2 en claro, n = 3 en cifrado.** La tercera corrida en claro (P2) se
> **descartó**: dio `ram_bound=EXCEEDED` en sus **tres** intentos (p50 8,98 /
> 11,37 / 9,74 ms, los tres por encima del límite de 8 ms) ⇒ su `p99` (30,83 /
> 86,40 / 21,63 ms) mide la E/S de la máquina, no el cifrado, y **no se publica**
> (el protocolo: *"no publiques un número de una corrida que midió disco"*). Sus
> tres resultados quedan en `target/f598-post/P2-attempt1-DISCARDED.results.txt`
> y `P2.results.txt` (intento 3). La mediana en claro de la tabla es la media
> de las **dos** corridas publicables.

##### Resultados — el grupo de **criterion** (10 × 1000 queries, motor reabierto)

Es la **segunda medición del bench**, independiente de la anterior: las mismas
1000 queries, sobre el motor **reabierto**, con 10 muestras y su **intervalo de
confianza al 95 %**. Es el estimador **robusto** (10 000 queries por corrida),
mientras que el `p99` de la pasada medida es **un solo estadístico de orden** de
1000 muestras ⇒ en esta caja su dispersión (+92 % / +138 %) es del orden del
propio efecto.

| Corrida | criterion (1000 queries, motor reabierto) | CI 95 % |
| :--- | ---: | :--- |
| P1 (claro) | 9 246,9 ms | [8 703,2 · 9 786,1] |
| P3 (claro) | 7 215,9 ms | [6 771,4 · 7 686,8] |
| E1 (cifrado) | 13 101,6 ms | [10 769,5 · 15 561,3] |
| E2 (cifrado) | 11 988,9 ms | [11 042,6 · 12 810,8] |
| E3 (cifrado) | 16 753,4 ms | [15 649,2 · 18 005,1] |

**Medianas: 8 231,4 ms en claro vs 13 101,6 ms cifrados ⇒ +59,2 %**, y las
**bandas no se solapan** (el máximo de la banda clara, 9 786,1 ms, es menor que
el mínimo de la cifrada, 11 042,6 ms).

##### El veredicto (criterio fijado **antes** de ver los números)

Regla de bandas, la misma que fijó la certificación de §22.3.2: **A)** el gate
está superado si `max(claro) × 1,15 < min(cifrado)`; **B)** el gate se cumple
si `max(cifrado) < min(claro) × 1,15`; **C)** si no, no es concluyente.

- **Sobre el grupo de criterion (el estimador con CI): A) GATE SUPERADO.**
  `max(claro) × 1,15 = 9 246,9 × 1,15 = 10 633,9 < min(cifrado) = 11 988,9` ⇒
  **verdadero**: las tres corridas cifradas son **más de un 15 % peores** que las
  dos claras, **con los intervalos de confianza sin solapar**.
- **Sobre la pasada medida (el `p99` literal del plan): C) no concluyente**, y
  el motivo **no es el cifrado**: la banda en claro va de 11,46 a 22,06 ms
  (+92 %) porque la caja se degradó a lo largo de la sesión (RAM libre
  12,63 → 8,58 GB, commit charge 79 % → 88 %). Un solo estadístico de orden
  sobre 1000 muestras no puede certificar un umbral del 15 % en esta máquina.

**Por pares intercalados** (cada par corrió **back-to-back**, así que la deriva
de la caja le afecta a los dos por igual — es la comparación inmune a la deriva):

| Par (horario) | Δ p99 (pasada medida) | Δ criterion (10 × 1000 q) |
| :--- | ---: | ---: |
| P1 01:27 → E1 01:38 | **+34,1 %** | **+41,7 %** |
| E2 01:55 → P3 02:17 | −6,8 % | **+66,1 %** |
| E3 02:28 → P2 (descartada) | n/a | n/a |

El primer par coincide en las dos mediciones (+34 % / +42 %). El segundo par es
donde las dos mediciones **discrepan**: la pasada medida da −6,8 % y el grupo de
criterion +66,1 %. La explicación es estadística, no criptográfica: el `p99` de
**una** pasada es un orden estadístico de 1000 muestras (y en el segundo par el
`p99` en claro, 22,06 ms, es un outlier de la cola), mientras que el grupo de
criterion promedia **10 000 queries**. **El grupo de criterion es el estimador
que se puede publicar como número de regresión; el `p99` de una pasada no lo
es, en esta caja.**

##### Diagnóstico: el mismo par **con la cache LRU caliente** (`ENCRYPTED_P99_WARMUP=1`)

El `p99` de la pasada medida se mide sobre **una sola pasada** de 1000 queries en
proceso recién abierto ⇒ la cache LRU del cifrado **arranca fría** y se va
llenando durante la propia medición ⇒ el p99 cae en esa rampa. Para separar el
**efecto de la rampa** del **coste en estado estable** se relanzó el mismo par
con `ENCRYPTED_P99_WARMUP=1` (una pasada **descartada** que calienta la cache
y el page cache antes de la medida):

| Métrica (con la cache caliente) | Sin cifrar (PW) | Cifrado (EW) | Δ | Umbral 15 % |
| :--- | ---: | ---: | ---: | :--- |
| search p50 (ms) | 10.7231 | 11.7189 | **+9,3 %** | **dentro** |
| search p95 (ms) | 13.3119 | 15.0464 | **+13,0 %** | **dentro** |
| **search p99** (ms) | 18.9204 | 24.7219 | **+30,7 %** | **superado** (A) |
| `insert` (s) | 688,1 | 533,1 | −22,5 % | dentro (ruido) |
| `flush` (s) | 1,079 | 0,931 | −13,7 % | dentro (ruido) |
| `cold start` (s) | 2,334 | 2,323 | −0,5 % | dentro (ruido) |

**Lo que dice este par**: en **estado estable** (la cache LRU ya caliente, que es
el régimen de un proceso de larga vida — el caso real de una memoria de agente)
**el p50 y el p95 del cifrado caen dentro del umbral del 15 %** (+9,3 % y
+13,0 %): el 1 AEAD por candidato **sí** se amortiza con la cache. **Pero el p99
sigue fuera** (+30,7 %, y el test de bandas da A) `18,9204 × 1,15 = 21,76 <
24,7219`): **la cola** —las queries que caen en nodos que la cache todavia no
tiene— es la que no se amortiza. **El gate del plan es sobre el p99 ⇒ no se
cierra ni en caliente.**

> ⚠️ **Este par es un DIAGNÓSTICO, no una certificación**: su corrida en claro
> dio `ram_bound=EXCEEDED` (p50 10,72 ms > 8 ms) porque la máquina estaba en su
> peor momento de presión de memoria de la sesión (commit charge **38,12 GB
> sobre un límite de 37,57 GB** al empezar). Por eso **no se publica como
> resultado** y solo se cita como lectura de dirección. Además, el grupo de
> criterion de **PW no es utilizable**: al fallar el assert de `ram_bound` el
> bench no llega al grupo de criterion y el `estimates.json` que el driver copia
> es el de la corrida anterior (`target/f598-post/PW.criterion.json` = el de E3).

##### Qué compra el Paso 0 y qué no compra

Comparando **el mismo estimador** (grupo de criterion) antes y después del Paso 0:

| Estado del código | criterion, claro | criterion, cifrado | Δ | Veredicto |
| :--- | ---: | ---: | ---: | :--- |
| **Antes** del Paso 0 (§22.3.2, 2026-10-21 19:59-22:21) | 14 453,1 ms | 57 257,6 ms | **+296,1 %** | A) gate superado |
| **Después** del Paso 0 (esta sección, 2026-10-22) | 8 231,4 ms | 13 101,6 ms | **+59,2 %** | A) gate superado |
| **Después** del Paso 0 (§22.4, serie independiente) | 7 354,5 ms | 10 739,9 ms | **+46,0 %** | A) gate superado |

> ⚠️ **La fila "antes" no es una base *like-for-like***: las 6 corridas de
> §22.3.2 cubren **dos estados de máquina** (su P1 y su E1 corrieron bajo presión
> de memoria: 7,22 GB libres y 95,1 % de commit) ⇒ su mediana mezcla una corrida
> en clara medida bajo presión con una cifrada medida en calma, y **subestima**
> el coste relativo pre-Paso 0. La comparación *like-for-like* es la del **par en
> calma** de la sesión pre-Paso 0 contra el set post-Paso 0 completo:
> **+390,6 % → +43,2 %** en el p99 (§22.4.3). **Las tres filas de la tabla
> apuntan al mismo sitio**: el gate está superado antes y después del Paso 0.

**El Paso 0 quita una quinta parte del sobrecoste** (+296 % → +59 %) — es real y
medible: 2 de las 5 copias del payload por candidato desaparecen, el bucle de
1536 iteraciones pasa a `memcpy`, y la cache pasa de 1 entrada a una LRU acotada
por bytes con el `Arc` en manos del consumidor. **Pero el gate del 15 % sigue
superado por un factor ~4**, y la razón **es estructural, no de ruido**:

1. El envelope del VantaFile es **por nodo** (`src/storage/vfile_crypto.rs::seal_node`)
   ⇒ **1 AEAD por candidato visitado** es el mínimo posible sin cambiar el
   formato en disco. El Paso 0 **no puede** quitarlo: la cache amortiza la
   **revisita**, no la **proximidad**.
2. Con `ef_search = 100` el recorrido HNSW visita ~100 candidatos por query ⇒
   ~100 AEAD y ~100 materializaciones de 6 KB por query en el peor caso.
3. El **zero-copy sigue perdido**: el `Cow<'_, [f32]>` del trait público
   `VectorStoreRef` (`src/index_port.rs:86`) está atado a `&self` ⇒ no puede
   transportar la guarda de eviction de la cache, y el vector cifrado se
   materializa siempre en un `Vec` (`Cow::Owned`).

⇒ **El envelope por página (64 KiB) + cache LRU de páginas descifradas sigue
siendo necesario** para cerrar el gate: es la única forma de amortizar el AEAD
sobre los ~10 nodos de la página **y** de devolver la vista prestada (vuelve el
zero-copy). **Es un breaking change del trait público `VectorStoreRef`** ⇒ no es
una decisión de implementación: es una decisión del owner. El diseño está
especificado en `docs/dev/architecture/design/2026-10-21-encryption-envelope-per-page.md`.

> **Lo que esta medición NO cierra.** El `p99` de la **pasada medida** sigue
> sin ser certificable en esta caja (la banda en claro tiene un +92 % de
> dispersión por la degradación de memoria de la sesión). El número publicable
> es el del grupo de criterion (+59,2 %, bandas sin solapar). Un **gate de
> regresión en CI** necesitaría un bench corto y estable (el **coste por frame
> del WAL**, §22.3.3, +0,6 a +1,2 µs, sí lo es), no este.
> **Salvedades de la sesión (Regla 11).** (a) Una **sesión agente concurrente**
> ejecutó el mismo protocolo en la **misma máquina** a la vez que ésta: su
> *watchdog* (`target/find598/watchdog_parallel.ps1`) mató 3 de las corridas
> de la primera serie de esta sesión (que quedan transcritas con su procedencia
> en `target/f598-post/PROVENANCE-first-sequence.txt`); la serie publicada es la
> **aislada** (`target/f598-post`: directorio de resultados, `TEMP`, `CRITERION_HOME`
> y copias de los binarios propios). (b) La máquina se **degradó** a lo largo de
> la sesión (12,63 → 8,58 GB libres; commit charge 79 % → 88 %): por eso la
> tercera corrida en claro no superó el criterio de "cabe en RAM" en ninguno de
> sus tres intentos. (c) Las dos sesiones de este §22 (la de §22.3.2 y esta) no
> son la misma sesión de medición ⇒ **sus valores absolutos no son comparables**
> (misma escala y mismo dataset, distinto estado de la caja); **el delta sí**, porque
> las dos miden el mismo bench, la misma máquina y el mismo dataset.

#### 22.3.3 WAL (`benches/wal_throughput.rs`) — coste por frame

**Medicion limpia, back-to-back** (2026-10-21 **23:05-23:14**, las dos
variantes una detras de otra, los **mismos binarios pre-Paso 0** del motor;
`wal_throughput` con criterion en modo benchmark: 10 muestras por celda,
`apply_fixed_profile`). Registros de **~24 B**
(`WalRecord::Insert(UnifiedNode::new(id))` — el registro **mas pequeño** que se
puede escribir: el **peor caso** para el coste del envelope, porque un AEAD de
24 B no amortiza nada). **Aviso de trazabilidad:** desde las 23:10 corria **en
paralelo un bench ajeno** (`encrypted_p99_plain`, de otra sesion), asi que
esta ventana **no** es tan silenciosa como la del motor (§22.3.2); por eso las
cifras del camino bufferizado se **corroboran** con el barrido independiente de
las 22:21-22:47 y la celda de fsync **queda descartada** (tres mediciones
incompatibles, ver abajo).

Cifras por **registro** (el histograma p50 que imprime el propio bench) y
**throughput** de la celda (criterion):

| Celda (sync/lote) | p50/registro sin cifrar | p50/registro cifrado | Δ coste | Throughput sin cifrar | Throughput cifrado | Δ thrpt |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| `never` / 1 (bufferizado) | 900 ns | 1,10 µs | **+0,20 µs** | 896,0 Kelem/s | 562,4 Kelem/s | **−37,2 %** |
| `never` / 100 | 410 ns | 1,117 µs | **+0,71 µs** | 152,2 Melem/s | 69,1 Melem/s | −54,6 % |
| `never` / 1 000 | 949 ns | 1,124 µs | +0,18 µs | 1,480 Gelem/s | 715,8 Melem/s | −51,6 % |
| `never` / 10 000 | 778 ns | 1,05 µs | +0,27 µs | 13,592 Gelem/s | 6,816 Gelem/s | −49,9 % |
| `always` / 1 (fsync por registro) | 1,3597 ms | 1,9633 ms | +0,60 ms | 674,5 elem/s | 622,1 elem/s | **−7,8 %** |
| `always` / 100 | 13,33 µs | 44,71 µs | +31,4 µs | 6,450 Melem/s | 2,280 Melem/s | −64,7 % |
| `always` / 1 000 | 1,569 µs | 3,929 µs | +2,36 µs | 517,1 Melem/s | 220,5 Melem/s | −57,4 % |
| `always` / 10 000 | 895 ns | 1,54 µs | +0,65 µs | 10,904 Gelem/s | 5,336 Gelem/s | −51,1 % |

**El numero limpio: el envelope del WAL cuesta ≈ +0,14 a +0,71 µs por frame**
(el AEAD + el CRC32C y el SHA-256 de la cadena **sobre el ciphertext**, que
antes eran sobre el plaintext). Con un registro de 24 B eso es **−37 % a
−55 % de throughput**; con un registro real de ~6 KB (un nodo con vector) el
coste relativo es una fraccion mucho menor. Este delta **se reproduce entre
corridas** y es el unico numero del WAL que se publica como cifra de
referencia.

**El camino de fsync NO es publicable tal cual, y se dice por que.** En la
celda `always/1` (fsync por registro) el delta medido fue **−7,8 %** en la
medicion limpia, pero **−68,1 %** en el barrido completo de 12 celdas
(22:21-22:47) y **−1,5 %** en una repetition aislada posterior: **tres
mediciones del mismo par dan tres numeros que no concuerdan** ⇒ la celda
**queda descartada** (es el mismo modo de fallo que invalidaba el intento
anterior: ruido de E/S). Lo que **si** es solido y explica por que la celda
es fragil: el frame cifrado ocupa **~124 B frente a los ~32 B** del frame en
claro (4x: nonce + tag + CRC32C + SHA-256 de la cadena) ⇒ en un camino
dominado por el `FlushFileBuffers` de Windows, ese **4x de bytes se paga** en
el flush. **Por tanto el WAL cifrado en el camino de durabilidad es mas caro
de lo que sugiere el coste unitario del AEAD, y su cuantificacion no es
estable en esta maquina**: queda como pregunta abierta, no como cifra.

**Y el WAL, en cualquier caso, no es el cuello de botella del motor**: el
`insert` medido (§22.3.2) sale **+1,2 %** (dentro del ruido), porque ahi manda
la E/S, no el cifrado. El problema real es el **camino de lectura** de la
busqueda (§22.3.4).

**FIND-189 (2026-12-14): coste del hash-chain en el path buffered.**
A/B con el mismo bench y el mismo host: `wal_chain_cost/chain_on` abre un
segmento v3 (chained, layout de produccion) y `wal_chain_cost/chain_off` un v2
legacy sembrado por el bench — el mismo cuerpo de `append`/`batch_append`, solo
que sin SHA-256 ni los 64 B de cola del frame. `SyncMode::Never` (bufferizado
puro; el default del producto es `Periodic`), total real de 10 000 registros de
~24 B por iteracion, 3 corridas independientes (cada Δ es la diferencia de los
dos brazos de la MISMA corrida; la dispersion entre corridas es ±25 %; el
artefacto `target/criterion` solo conserva la ultima, las anteriores se
transcriben de la salida impresa, estimador `mean`):

| Celda | corrida | chain on | chain off | Δ por registro |
| :--- | :--- | ---: | ---: | ---: |
| `never/batch_1` | 1 | 9 336 µs | 7 109 µs | 223 ns |
| `never/batch_1` | 2 | 8 689 µs | 6 869 µs | 182 ns |
| `never/batch_1` | 3 | 8 878 µs | 7 114 µs | 176 ns |
| `never/batch_100` | 1 | 5 209 µs | 3 942 µs | 127 ns |
| `never/batch_100` | 2 | 5 267 µs | 3 810 µs | 146 ns |
| `never/batch_100` | 3 | 5 997 µs | 3 937 µs | 206 ns |
| `periodic/batch_1` | 1 | 340 836 µs | 120 960 µs | no informativo |
| `periodic/batch_100` | 1 | 205 668 µs | 221 474 µs | no informativo |

Las celdas `periodic` quedan dominadas por el fsync (78 syncs por iteracion en
`batch_1`, 50 en `batch_100`: `maybe_sync` dispara cada 128 registros) y
no aislan el delta: el par `batch_1` difiere 2,8× entre brazos (algo que el hash
no explica) y el par `batch_100` tiene intervalos solapados (171,9–226,3 vs
218,5–224,3 µs). En el modo default (`Periodic`, umbral 128) el coste del chain
queda por debajo del ruido del fsync — consistente con el "gate ≤5 % se cumple
en el path de durabilidad" que afirma la fila.

**Que significan los numeros.** El SHA-256 solo, medido en el micro-grupo,
cuesta **102,5 ns** por frame de 24 B: **4,4–4,9× menos** que los +450–500 ns
que afirma la fila. El chain **completo** en el append bufferizado (hash + 64 B
de framing + 2 `write_all`) cuesta **127–223 ns**: **2,0–3,9× menos** que la
fila. Son dos cantidades distintas y se citan por separado a proposito. El Δ no
baja de forma estable al aumentar el lote (127–206 ns en `batch_100` vs
176–223 ns en `batch_1`): `batch_append` amortiza los `write_all` en un unico
buffer, pero el hash NO se amortiza (el chain es secuencial: `record_hash` es
el `prev` del siguiente); la tendencia a la baja en 2 de 3 corridas no es un
mecanismo estable. El chain es **19–24 %** del append bufferizado de 24 B
en `Never` (869 vs 687 ns/registro, corrida 2 de `batch_1`), pero `Never` no
es el modo que se envía.

Micro-A/B del hasher (`wal_chain_hash_updates`, SHA-256 de
`prev‖len‖payload‖crc`): 4 `update` = 102,5 ns (tiny) / 298,9 ns (realistic);
cabeza fusionada = 102,8 / 293,7 ns; un solo `update` con copia = 158,6 /
354,0 ns; v4 (440 B ct) = 292,7 vs 332,4 ns. **Decision: `chain_hash` no se
toca** — fusionar la cabeza no da ganancia reproducible (en v4 empeora) y
concatenar cuesta mas que los `update` que ahorra; BLAKE3 se rechaza porque
cambia el digest (rompe `vanta-cli verify` y los recibos `ChainEvidence`) y
requiere migracion completa + dependencia nueva. SHA-NI ya esta activo: el
host es un Alder Lake (i5-1235U, con SHA-NI) y `sha2 0.10.9` despacha en
runtime por `cpufeatures` (`src/sha256/x86.rs:100`, `shani_cpuid`); el feature
`asm` no esta activado, pero la implementacion intrinseca si existe.

Comando: `cargo bench -p vantadb --bench wal_throughput -- wal_chain` (corre la
A/B y el micro-grupo; el filtro `chain_cost` del contrato corre solo la A/B).
Host: i5-1235U, 31,8 GiB, Windows 11 Pro (26200), rustc 1.95.0. Corrida
secuencial de esta sesion, sin otro bench lanzado por este carril (el host si
mostro la variabilidad habitual: criterion marco outliers y las corridas
difieren ±20 %).

> **Aviso de contabilidad (corregido por FIND-189):** en las celdas
> `batch>1` de la tabla de W7 de §22.3.3 (la de mas arriba, `:2455-2464`) el
> harness entregaba a criterion `total / batch_size` en vez del total, asi que
> sus columnas de **Throughput estan infladas ×batch_size** (×100, ×1000,
> ×10000: `13,592 Gelem/s` para `never/10 000` es fisicamente imposible). La
> columna **p50/registro no estaba afectada** (siempre fue por registro) y los
> **Δ thrpt** siguen siendo comparables entre si (mismo factor en ambos
> lados). Desde FIND-189 el bench reporta el total real.

#### 22.3.4 Lectura (el cuello de botella y el cambio de diseno)
1. **El problema es el camino de lectura, y es estructural, no de CPU.** El
   envelope del VantaFile es **por nodo**
   (`src/storage/vfile_crypto.rs::seal_node`), asi que el store cifrado
   **no puede devolver una vista prestada** del `mmap` — el plaintext es
   `Cow::Borrowed` sobre el mapping (`src/index_port.rs:86`), el cifrado tiene
   que **materializar**, y lo hace **varias** veces por candidato:
   `read_record_bytes` copia el ciphertext del mapping a un `Vec`
   (`src/storage/vfile.rs:997`), `open_node` lo descifra en otro `Vec`
   (`src/storage/vfile_crypto.rs:198`), `AlignedBlob::from_bytes` lo copia
   una tercera vez a un buffer alineado, `read_full_vector` reconstruye el
   `Vec<f32>` y `read_header` parseaba la cabecera copiando el payload
   entero. Un probe del **Paso 0** los midio en **5 copias por candidato** en
   cache fria (**1** con la cache caliente) y los reduzco a **3**: el
   ciphertext **se presta** del mapping, `read_header` parsea la cabecera *in
   situ*, `read_full_vector` paso de un bucle de 1536 iteraciones a un
   `memcpy` (`align_to::<f32>()`), y la cache de **una** entrada paso a una
   **LRU acotada** (`clamp(memory_limit/16, 16 MiB, 256 MiB)` por segmento,
   invalidada por escritura). **Lo que NO se puede quitar sin cambiar el
   formato es el 1 AEAD por candidato** (el envelope por nodo) ⇒ hace falta el
   **envelope por pagina** (que ademas es la unica forma de devolver el
   zero-copy, porque el `Cow<'_, [f32]>` del trait publico atado a `&self` no
   puede expresar una vista prestada de una cache). Con `ef_search = 100` son
   ~100 candidatos **por query**, y por eso el p99 se va.
2. **El camino de escritura no se penaliza**: el `insert` (+1,2 %) y el `flush`
   (−6,0 %) quedan **dentro del ruido** — ahi manda la E/S del WAL y del
   vstore, y el coste del envelope (µs) se pierde. El `flush` es **un** AEAD
   sobre ~150 MiB (la imagen HNSW entera): ahi el coste es **proporcional al
   tamaño**, no al numero de operaciones. El **cold start** (+47,3 %) si paga:
   descifra la **imagen HNSW entera** en cada open (sin mmap zero-copy), y el
   WAL se **valida entero** en cada open (`recover_valid_records_v4` descifra
   todos los frames).
3. **El cambio de diseno que hace falta** (el gate del plan ya lo anticipaba:
   *"superarlo es una señal de diseño, no algo que se absorba en silencio"*):
   **bajar la granularidad del envelope del VantaFile de "por nodo" a "por
   pagina"** (p. ej. 64 KiB) **y anadir una cache de paginas descifradas**
   (LRU). Con envelope por pagina el descifrado se amortiza sobre los ~10
   nodos de la pagina, y la pagina descifrada cacheada se vuelve a leer **sin
   copia** (vuelve el zero-copy). Para la **imagen HNSW**, un envelope por
   pagina permite descifrar en el arranque en frio solo las paginas que
   tocan, o descifrarlas en paralelo. Y para el **WAL**, truncarlo en el
   checkpoint (que `flush()` ya escribe) elimina el descifrado de todo el WAL
   en cada open. El diseño esta **ya especificado** en
   `docs/dev/architecture/design/2026-10-21-encryption-envelope-per-page.md`
   (commit `3c1c863`).
4. **Lo que NO se midio** y por que: (a) el dataset de **100k** del plan — cabe
   en RAM, pero el `insert` mide **~35-40 min por invocacion** y el grupo de
   criterion son 1000 queries × 10 muestras, o sea **~6 h** para el protocolo
   3+3 completo (§22.3.1): es una limitacion de **tiempo de maquina**, no de
   metodo; (b) el `p99` canonico *in-memory* de §11 en esta maquina — el bench
   canonico construye 100k × 1536 en RAM y no cabe junto al resto del trabajo
   en paralelo; (c) el **cold start** con la base ya abierta y sin `flush()`
   (la replay del WAL) — no hay API publica para "cerrar y reabrir sin
   checkpoint" y no se quiere anadir una.
#### 22.3.5 Correccion de lectura: **la escala decide si la busqueda toca el ciphertext**
> Esta subseccion es la que explica **por que** la escala decide el resultado.
> La medicion **certificada** es la de **§22.3.2** (3+3 intercaladas, maquina en
> silencio); aqui va el mecanismo, con `file:line`.

El motor cambia de camino de busqueda segun `flat_threshold`
(`Config::default()` = **10 000**, `src/config.rs:359`; el motor lo instala en
el indice en `src/storage/engine/init.rs:462`; la decision esta en
`src/index/search/neighbors.rs:57` — `nodes.len() <= threshold`):

| Escala | Camino de busqueda | De donde sale el vector | ¿Toca el ciphertext? |
| :--- | :--- | :--- | :--- |
| **≤ 10 000** | `flat_search` (`src/index/flat.rs:11`) | `node.vec_data`, **la copia en memoria** (el `vector_store` se recibe y se **ignora**, `src/index/flat.rs:122`) | **NO** |
| **> 10 000** | HNSW (`search_layer`) | `vs.read_full_vector(node.storage_offset, &header)` (`src/index/search/layer.rs:84` y `:257`) | **SI** — un AEAD + una materializacion **por candidato visitado** |

Consecuencia directa: **a 2 000 × 1536d (y a 10 000, y a 5 000) la busqueda es
un flat scan sobre las copias en memoria: no lee ni un byte del vstore, y por lo
tanto no descifra nada.** El delta de ±71 % / −14 % que media la tabla anterior
**no puede ser el coste del cifrado en la busqueda** — es ruido (y asi lo veia
la propia seccion: spread de +56 % a +200 % y un protocolo identico con el signo
contrario). Lo que esa tabla **si** media bien es todo lo que no es la
busqueda: el `insert` (que escribe el WAL, el vstore y la imagen), el `flush` y
el `cold start` (que si descifran).

**La escala que responde a la pregunta del plan tiene que estar en el regimen
HNSW**, y la mas pequena de ese regimen es **25 000 × 1536d**: por encima de
`flat_threshold` (10 000) —donde la busqueda **si** descifra— y por debajo de
lo que cabe con comodidad en el commit charge y en el **tiempo de maquina**
(§22.3.1). Ahi el p99 cifrado sale ya **~3-4x** el claro.

> **Lo que se puede afirmar (y lo que no) sobre el dataset canonico de 100k:**
> el coste de descifrado **por candidato** no depende de `n`, y el coste en claro
> **por candidato** tampoco ⇒ **el delta del regimen HNSW no puede colapsar a 0**
> al subir a 100k. Lo que **no** se ha medido es su **valor exacto** a esa
> escala: repetir el protocolo 3+3 a 100k son ~6 h de maquina (§22.3.1), y las
> cifras de §22.3.2 son a 25 000.

### 22.3.5.1 La medicion intermedia de 19:00-19:36 (1+1) queda **sustituida** por la de §22.3.2

Hubo una medicion intermedia de **1 corrida por variante** a 25 000 (19:00-19:36
del 2026-10-21) que publico un **+274,3 %** en el p99. **No se publica como
numero de referencia**: se sustituye por la de §22.3.2 (3+3 intercaladas,
maquina en silencio) por tres razones:

1. **Protocolo insuficiente**: con **una** corrida por variante la tabla es
   **una medicion, no una mediana**; el propio `insert` de esa corrida salia
   **−47,7 %** cifrado que en claro (el orden de las corridas, no el cifrado),
   o sea que el ruido de la maquina era **del orden del propio efecto**;
2. **Contaminacion**: esa corrida **coexistio con una compilacion en paralelo**
   (`rustc` + link LTO de `vanta-cli` durante los mismos 36 min), asi que la
   medicion no es atribuible al cifrado;
3. **El veredicto no cambia**: el protocolo 3+3 de §22.3.2 da **+190,3 %** en
   el p99, **con el mismo signo** y con las bandas de las dos variantes **sin
   solapamiento** (§22.3.2).

### 22.3.5.2 Lo que queda pendiente para un **gate de regresion** en CI

El **veredicto** del gate del plan (15 %) ya esta cerrado y es **concluyente**
(§22.3.2). Lo que **no** es un gate de regresion automatico es el **p99 de la
busqueda** de esta medicion: 25 000 × 1536d son **~15-20 min por invocacion**,
que no cabe en un job de CI. El gate de regresion que si es reproducible y
barato es el **coste por frame del WAL** (§22.3.3, +0,6 a +1,2 µs); y tras el
cambio de diseño del envelope por pagina (§22.3.4) habra que **re-medir** el
p99 para comprobar que baja del 15 %.

### 22.4 La re-medicion **post-Paso 0** (2026-10-21/22) — el gate **sigue SUPERADO**

> **Que es esta seccion.** §22.3.2 midio el gate del plan (ADR-0057 §6) sobre el codigo
> **anterior al "Paso 0"**. Esta seccion es la **re-medicion** del mismo gate sobre el codigo
> **post-Paso 0** (`6edc635f`, 2026-10-21 22:10: las 5 copias por candidato pasan a 3 y la
> cache de 1 entrada pasa a una LRU acotada) — que es el estado que el gate tiene que
> evaluar hoy. Mismo bench, misma maquina, misma escala, mismo dataset y **el mismo criterio
> de decision** que §22.3.2 (fijado **antes** de ver los numeros:
> `target/w7-cert/DECISION-RULE.md`).

**Comando** (Regla 11; el driver que las encadena es `target/find598/run_find598.ps1`, y una
invocacion = una corrida):

```powershell
$env:ENCRYPTED_P99_SCALE  = "25000"                 # escala (ver 22.3.1)
$env:ENCRYPTED_P99_RUNS   = "1"                     # una corrida por invocacion
$env:ENCRYPTED_P99_WARMUP = "0"                     # mismo metodo que canonical_p99
$env:ENCRYPTED_P99_OUT    = "target\find598\<TAG>.results.txt"

# 6 invocaciones INTERCALADAS (P1, E1, P2, E2, P3, E3):
target\find598\encrypted_p99_plain.exe --bench       # P1, P2, P3   (sha256 06FEC524...)
target\find598\encrypted_p99_enc.exe   --bench       # E1, E2, E3   (sha256 1D941139...)
```

**Entorno** (Regla 11):

| Campo | Valor |
| :--- | :--- |
| Fecha | **2026-10-21 23:26:02 → 2026-10-22 01:19:21** (6 invocaciones intercaladas; el tercer par se remidio aparte tras descartar dos intentos — §22.4.5) |
| OS | Windows 11 Pro (10.0.26200) |
| CPU | 12th Gen Intel Core i5-1235U (10c/12t) |
| RAM | 31.78 GB (32.6 GiB utiles) — **12,0-12,7 GB libres** en las 6 corridas publicadas |
| Commit charge | 28,2-30,4 / 35,78 GB (**78,8 % → 84,3 %**) |
| Ruido | **0 procesos de compilacion** y **0 benches ajenos** en las 6 corridas publicadas (hubo que detener una sesion de medicion **paralela** — §22.4.5) |
| Toolchain | rustc 1.95.0 / cargo 1.95.0 (`x86_64-pc-windows-msvc`) |
| Perfil | `bench` = `release` (`opt-level 3`, `lto = "thin"`, `codegen-units = 1`) + `debug = 1` |
| Dataset | seed 42, **25 000 × 1536d**, 1000 queries, `top_k = 10` |
| Perfil de medicion | `benches/common::apply_fixed_profile` (warmup 3 s / measure 5 s, confianza 0.95, `sample_size(10)`) |
| Protocolo | **3 corridas por variante, intercaladas** (P1, E1, P2, E2, P3, E3); una invocacion = una corrida |
| Commit | `da2ba860` (`develop`); el **ultimo** commit que toca `src/`/`benches/` es **`6edc635f` (el Paso 0, 22:10)** ⇒ las dos variantes son **post-Paso 0** (`git log --since=2026-10-21T22:15 -- src/ benches/ Cargo.toml` vacio) |
| Binarios | claro `sha256 06FEC524…` (`target/find598/encrypted_p99_plain.exe`, **22:23**) · cifrado `sha256 1D941139…` (`target/find598/encrypted_p99_enc.exe`, **22:33**). Compilados **despues** del Paso 0 ⇒ las dos variantes difieren **solo** en la feature |
| Config | `Config::default()` (backend **Fjall**, `sync_mode = Periodic`, `flat_threshold = 10000`) + `with_encryption(<hex 32 B>)` + `with_flush_threshold(1000)` |
| Auto-verificaciones | `mode=plaintext wal_version=Some(3)` / `mode=encrypted wal_version=Some(4)`, `hits=10` en las 6 corridas, `exit_code=0` en las 6 |

#### 22.4.1 Resultados — 3+3 intercaladas

| Métrica | Sin cifrar (min / **med** / max) | Cifrado (min / **med** / max) | Δ mediana | Spread claro | Spread cifrado | Umbral 15 % |
| :--- | :---: | :---: | ---: | ---: | ---: | :--- |
| **search p50** (ms) | 6.2507 / **6.5512** / 6.8745 | 9.7346 / **9.8823** / 12.7497 | **+50,8 %** | +10 % | +31 % | superado |
| **search p95** (ms) | 11.0806 / **11.5981** / 12.4428 | 15.1451 / **15.9925** / 18.8520 | **+37,9 %** | +12 % | +24 % | superado |
| **search p99** (ms) | 14.8142 / **16.3662** / 16.7699 | 22.0183 / **23.4357** / 30.3764 | **+43,2 %** | +13 % | +38 % | **SUPERADO** |
| `insert` 25 000 nodos (s) | 380.4 / **392.8** / 402.2 | 398.0 / **435.4** / 659.9 | +10,8 % | +6 % | +66 % | dentro (ruido) |
| `flush` (reescribe la imagen HNSW) (s) | 0.713 / **0.733** / 1.281 | 0.752 / **0.804** / 0.876 | +9,7 % | +80 % | +16 % | dentro (ruido) |
| `cold start` (cerrar + reabrir) (s) | 1.257 / **1.433** / 2.407 | 1.769 / **1.771** / 1.965 | +23,6 % | +92 % | +11 % | superado |

**La segunda medicion independiente** (el grupo de criterion del bench, sobre el motor
**reabierto**, con su propio intervalo de confianza) **confirma** el resultado y **sus
intervalos no se solapan**:

| Invocacion | criterion (1000 queries, motor reabierto) | CI 95 % |
| :--- | ---: | :--- |
| P1 | 7 038,2 ms | [6 950,3 · 7 137,6] |
| E1 | 10 801,0 ms | [10 196,6 · 11 680,7] |
| P2 | 7 354,5 ms | [7 046,0 · 7 768,4] |
| E2 | 10 580,4 ms | [10 198,9 · 11 013,5] |
| P3 | 7 773,4 ms | [7 234,2 · 8 386,8] |
| E3 | 10 739,9 ms | [10 335,8 · 11 195,1] |

(medianas: **7 354,5 ms** sin cifrar vs **10 739,9 ms** cifrados ⇒ **+46,0 %**; el CI mas alto
en claro (8 386,8) queda por debajo del CI mas bajo en cifrado (10 196,6). La **media** de
criterion es el estimador que usa la tabla de §22.3.2, para que las dos series sean
comparables.)

#### 22.4.2 El veredicto: **A) GATE SUPERADO**, concluyente

Con el criterio fijado antes de ver los numeros (banda de las 3 corridas de cada variante, sin
supuestos estadisticos):

- **A) gate superado** si `max(claro) × 1,15 < min(cifrado)`
  → **16,7699 × 1,15 = 19,2854 < 22,0183 ⇒ VERDADERO**;
- B) gate cumplido si `max(cifrado) < min(claro) × 1,15` → 30,3764 < 17,0363 ⇒ falso.

Es decir: **las 3 corridas cifradas son mas de un 15 % peores que las 3 claras**. El delta por
par intercalado (P1/E1, P2/E2, P3/E3) es **+31,3 %**, **+58,2 %** y **+85,6 %**: los tres
pares, con la deriva de la maquina repartida entre las dos variantes, apuntan al mismo signo.

**El veredicto no depende de la corrida mas lenta.** La corrida cifrada E3 corrio en una
ventana de E/S mas lenta que sus dos hermanas (`insert` 659,9 s frente a 435,4 / 398,0 s; su
numero de criterion, 10 739,9 ms, si es normal: E1 10 801,0 / E2 10 580,4). **Quitarla no
cambia ni la mediana cifrada** (la fija E2) **ni el test de bandas** (que usa `min(cifrado)`, lo
fija E1) ⇒ el veredicto es **A) con y sin E3**. Las 3 corridas **en claro** pasan el criterio
de publicabilidad del propio bench (`ram_bound=ok`: su p50 no supera el limite de 8 ms).

#### 22.4.3 Post-Paso 0 vs pre-Paso 0: **el +190,3 % de §22.3.2 no es una base comparable**

Las 6 corridas de §22.3.2 cubren **dos estados de maquina**, y eso lo hace **no comparable**
como base del delta post-Paso 0 (la deriva afecta a las dos variantes por igual — por eso el
veredicto de §22.3.2 se apoya en las bandas y no en la mediana — pero **las medianas de las
dos variantes no se pueden comparar entre si**):

| corrida (§22.3.2) | RAM libre antes→despues | commit antes→despues | `insert` (s) | p99 (ms) |
| :--- | :--- | :--- | ---: | ---: |
| P1 | 12,46 → **7,22** | 80,7 % → **95,1 %** | 1044,7 | 40,5614 |
| E1 | **8,20** → 9,65 | **90,2 %** → 85,3 % | 1599,1 | 192,2276 |
| P2 | 10,28 → 12,75 | 85,4 % → 78,9 % | 795,4 | 41,1132 |
| E2 | 12,54 → 12,41 | 78,8 % → 79,1 % | 805,0 | 117,7418 |
| P3 | 12,30 → 11,40 | 79,3 % → 80,7 % | 742,1 | 15,7945 |
| E3 | 11,70 → 11,23 | 80,8 % → 83,2 % | 452,8 | 77,4924 |

P1 y E1 corrieron con la maquina **bajo presion de memoria** (P1 baja a 7,22 GB libres y al
95,1 % de commit; E1 arranca con 8,20 GB y al 90,2 %); de P2 en adelante la maquina esta en
calma (>= 10,28 GB libres, commit <= 85,4 %). El `insert` cae de forma monotone (1045 → 795 →
742 s en claro) porque la maquina se **descomprime** a lo largo de la sesion. La mediana
publicada en §22.3.2 mezcla por eso **una corrida en claro medida bajo presion** (P1, la que
fija la mediana en claro) **con una corrida cifrada medida en calma** (E2, que fija la mediana
cifrada) ⇒ el **+190,3 %** publicado **subestima** el coste relativo pre-Paso 0 (en el par en
calma P3/E3 fue **+390,6 %**).

**La comparacion "like for like" es la del par en calma** (el ultimo de la sesion pre-Paso 0,
la maquina ya estable) **contra el set post-Paso 0 completo** (maquina estable en las 6
corridas):

| Métrica | pre-Paso 0, **par en calma** (P3/E3) | post-Paso 0 (3+3, mediana) | que movio el Paso 0 |
| :--- | ---: | ---: | :--- |
| p99 **claro** | 15,7945 ms | 16,3662 ms | **+3,6 %** ⇒ dentro del ruido: el camino en claro **no** lo toca el Paso 0 |
| p99 **cifrado** | 77,4924 ms | 23,4357 ms | **−69,8 %** |
| Δ p99 | **+390,6 %** | **+43,2 %** | — |
| criterion (medias, 1000 queries) | 9 689,7 vs 40 409,9 ms = **+317,0 %** | 7 354,5 vs 10 739,9 ms = **+46,0 %** | — |

**Lo que el Paso 0 movio, en una frase:** el **cifrado** se abarato **~3,5x** en el p99 de la
busqueda (−69,8 %; −73,4 % en el criterion del motor reabierto) y el **claro no se movio**
(+3,6 % en el p99, dentro del ruido) ⇒ el **sobrecoste relativo** del cifrado bajo de
**+390,6 %** a **+43,2 %** (un factor **9**), pero **sigue siendo ~2,9x el umbral del 15 %**.

> El criterion (una medicion **de bloque**: las 1000 queries en una sola iteracion) si se movio
> mas en el lado claro (9 689,7 → 7 354,5 ms, **−24,1 %**) que el p99 por query: es mas
> sensible al estado de la maquina. Por eso **la comparacion del gate se hace sobre el p99**
> (por query), que es el metrica del umbral de ADR-0057 §6.
> Con la mediana de §22.3.2 como base (que es como estaba publicado), el mismo calculo da
> **−80,1 %** en el p99 cifrado y **+43,2 %** de delta. Se publica **el numero del par en
> calma** porque es el unico comparable; el otro se deja dicho para que se vea la magnitud.

#### 22.4.4 Lo que el Paso 0 **quito** y lo que **queda**

**Lo que quito** (de 5 a **3** copias por candidato en cache fria; **1** con la cache caliente):

1. la copia del **ciphertext** a un `Vec`: ahora el ciphertext **se presta** del mapping
   (`read_record_bytes` devuelve `&[u8]`, `src/storage/vfile.rs:1180`);
2. la copia del **payload entero** para sacar los 64 B de cabecera: `read_header` parsea la
   cabecera **in situ**;
3. el bucle **byte a byte** de `read_full_vector` paso a `align_to::<f32>()` + `to_vec()` (un
   `memcpy`);
4. la cache de descifrado paso de **1 entrada** a una **LRU acotada**
   (`clamp(memory_limit/16, 16 MiB, 256 MiB)` por segmento) ⇒ un candidato caliente cuesta
   **0 AEAD** y **1 copia**.

**Lo que queda** (3 copias por candidato, cache fria) — y por que **no** se quita sin cambiar
el formato **o** la API publica:

1. **1 AEAD por candidato**: el envelope del VantaFile es **por nodo**
   (`seal_node`, `src/storage/vfile_crypto.rs:1121`) ⇒ quitarlo exige el **envelope por
   pagina**;
2. la copia del plaintext al **buffer alineado** (`AlignedBlob::from_bytes`);
3. la copia de los `words` al `Vec<f32>` (`to_vec()`): **estructural en el trait publico** —
   `VectorStoreRef::read_full_vector` devuelve `Option<Cow<'_, [f32]>>` con la vida atada a
   `&self` (`src/index_port.rs:86`), asi que **no puede expresar una vista prestada de una
   entrada de cache que se puede expulsar** (lo dice el propio codigo:
   `src/storage/vfile.rs:1276-1279`).

⇒ El coste que queda es **1 AEAD + 2 copias de ~6 KB por candidato**, y con `ef_search = 100`
son ~100 candidatos **por query**. **El 1 AEAD explica el resto del sobrecoste.**

⇒ **Lo que hace falta** es el **envelope por pagina** (p. ej. 64 KiB) + una cache LRU de
paginas descifradas: el AEAD se amortiza sobre los ~10 nodos de la pagina y la pagina
cacheada se vuelve a leer **sin copia** (vuelve el zero-copy) — **pero solo si el trait puede
expresar la vista prestada, y hoy no puede** ⇒ eso es un **breaking change del trait publico
`VectorStoreRef`**. El diseno esta especificado en
`docs/dev/architecture/design/2026-10-21-encryption-envelope-per-page.md` (commit `3c1c863`)
y revisado en `docs/dev/reviews/2026-10-21-encryption-envelope-por-pagina.md`.

#### 22.4.5 Las corridas que hubo que **descartar** (y por que el set publicado es certificable)

| corridas | ventana | que paso | que se hizo |
| :--- | :--- | :--- | :--- |
| P1/E1/P2 (primer intento) | 22:49-23:19 | la fase de busqueda de la corrida cifrada **se solapo con un bench ajeno** (`wal_throughput`, 23:08:34-23:13:57, de otra sesion) | descartadas; se arranco de cero |
| P3/E3 (intento 1) | 00:00-00:23 | una **sesion de medicion paralela** (`target/find598-mine`, **binarios byte-identicos**: mismos sha256) midio en la misma maquina a la vez ⇒ P3 **no paso el criterio de publicabilidad del propio bench** (p50 en claro 11,8942 ms > 8 ms, `exit 101`) y E3 salio degradada (p99 41,2512 ms) | la sesion paralela se detuvo y el tercer par se remidio |
| P3/E3 (intento 2) | 00:28-00:47 | la sesion paralela **volvio a arrancar** (00:37) ⇒ P3 fallo otra vez por el mismo criterio (p50 8,5209 ms > 8 ms, `exit 101`) y E3 salio degradada (p99 34,2305 ms) | se detuvo la sesion paralela **de forma sostenida** y se remidio el tercer par |
| **P3/E3 (publicadas)** | 00:57-01:19 | maquina en calma (**12,3-12,5 GB libres**, commit 78,8-81,2 % al empezar), **0 benches ajenos** ⇒ **P3 `ram_bound=ok`** y E3 `exit 0` | **publicadas** |

El criterio que se aplico es el del **propio bench** (`benches/encrypted_p99.rs:463`): una
corrida cuyo **p50 en claro** supera `ENCRYPTED_P99_MAX_P50_MS` (8 ms) **no publica numero** —
"the working set is not in RAM, so this run measures the I/O of the machine and NOT the cost
of the encryption". Ninguna de las 6 corridas publicadas lo incumple, y el **criterio de
decision** (bandas) se aplico sobre el set publicado, sin excluir ninguna corrida.

### 22.5 Re-measurement 2026-11-28 — the current bench **runs**: p50 +31.12 %, p95 +49.94 %, p99 +92.29 % (`FIND-670`)

> **Source of truth:** `benches/encrypted_p99.rs` and the artifact
> [`evals/results/encrypted_p99_2026-11-28.json`](../../../evals/results/encrypted_p99_2026-11-28.json).

§22.4 could not be re-run for a while: two lanes had `src/wal.rs` and
`src/storage/vfile_crypto.rs` mid-edit, so `cargo bench --features encryption` did not
compile. With a clean tree the bench compiles and runs **unchanged**:

```bash
cargo bench -p vantadb --bench encrypted_p99 -j 2                       # plaintext
cargo bench -p vantadb --bench encrypted_p99 -j 2 --features encryption # encrypted
```

**Not comparable with §22.4:** that series measured the synthetic **1536d** dataset the bench
used in 2026-10; the bench now streams **GloVe-100d**. This section publishes its own 3+3 and
claims nothing about §22.4's numbers.

Protocol: 3+3 interleaved (P1, E1, P2, E2, P3, E3), one invocation = one run,
`ENCRYPTED_P99_SCALE=25000`, `ENCRYPTED_P99_RUNS=1`, 25 000 × 100d, 1 000 queries, `top_k=10`.
Criterion fixed **before** the numbers (§22.4's): gate A (budget violated) if
`max(plaintext) × 1.15 < min(encrypted)`; gate B (budget met) if
`max(encrypted) < min(plaintext) × 1.15`.

| metric | plaintext (min / **med** / max) | encrypted (min / **med** / max) | Δ of the **medians** |
| :--- | :---: | :---: | ---: |
| **search p50** (ms) | 3.3841 / **3.5047** / 4.3636 | 4.4374 / **4.6154** / 4.7466 | **+31.12 %** |
| **search p95** (ms) | 4.1066 / **4.2320** / 7.5554 | 6.1574 / **6.3901** / 7.3240 | **+49.94 %** |
| **search p99** (ms) | 4.5452 / **4.8816** / 47.3191 | 8.7401 / **28.8350** / 37.1450 | **+92.29 %** |
| `insert` 25 000 nodes (s) | 131.321 / **137.760** / 176.435 | 124.648 / **136.528** / 136.932 | −0.9 % (no measurable cost) |
| `flush` (s) | 0.320 / **1.603** / 1.617 | 0.260 / **0.283** / 0.305 | −82.4 % (**unexplained**) |
| `cold start` (s) | 0.924 / **0.935** / 1.439 | 1.228 / **1.295** / 1.400 | **+31.34 %** |

Paired deltas (each pair shares the machine drift):

| metric | pair 1 | pair 2 | pair 3 | median |
| :--- | ---: | ---: | ---: | ---: |
| p50 | **+5.77 %** | **+35.44 %** | **+31.12 %** | **+31.12 %** |
| p95 | −3.06 % | **+49.94 %** | **+50.99 %** | **+49.94 %** |
| p99 | −21.50 % | **+92.29 %** | **+490.69 %** | **+92.29 %** |
| `cold` | −10.01 % | **+51.52 %** | **+31.34 %** | **+31.34 %** |

**Verdict: the `<15 %` budget is still violated** at p50, p95 and p99, **with the decrypt cache
already in the tree** (`DecryptCache`, `src/storage/vfile.rs:211`; budget
`total_memory/16`, `:185-195`; `Zeroize` on drop, FIND-618). At p50 **all three pairs are
positive**, so the sign does not rest on one run.

**What this run cannot conclude — declared, not hidden:**

1. **The band gate does not decide.** Neither A nor B holds for p50, p95 or p99 (artifact:
   `bands`): the spread *within* a variant is larger than the effect. Cause, measured: another
   lane ran `cargo nextest`/`cargo test` on the same `target/` for the whole ~50 min sequence, and
   the plaintext p99 ranges **4.5452 → 47.3191 ms** (10×). The verdict therefore uses the paired
   delta, exactly as §22.4.2 did — but here the band test is stated as inconclusive.
2. **`flush` is *faster* encrypted** (−82.4 %). Not an improvement: plaintext flush was 1.60/1.62 s
   in P2/P3 but 0.32 s in P1, while all three encrypted runs sit at 0.26-0.31 s. A bimodal like
   that is not explained by AEAD, which can only add work. Unattributed; it is an instrumentation
   debt, not a result.
3. **The `DecryptCache` hit-rate counter is still missing.** The row's contract asks for it: at
   25 000 × 100d the vector corpus is ~10 MB and the budget may or may not cover it, so without
   hits/misses the number cannot explain its own mechanism. Adding it is a `src/storage/vfile.rs`
   change.

What remains is `src/**`: **(a)** SQ8/F16 in RAM for the graph walk with exact AEAD only in the
`top_ef` re-ranking, plus the hit-rate counter. Tracked as `FIND-670`, owner: engine lane.

### 22.6 The p99 split by stage, 2026-11-29 — the page envelope is **not** the lever (`FIND-598`)

> **Source of truth:** `benches/encrypted_p99.rs` (`ENCRYPTED_P99_PROBE=1`) and the artifact
> [`evals/results/encrypted_p99_2026-11-29_find598.json`](../../../evals/results/encrypted_p99_2026-11-29_find598.json).

§22.3–§22.5 price the encrypted search as **one** number (p50/p95/p99) and the backlog row
attributed the tail to the granularity of the VantaFile envelope (**one AEAD per node**). That
attribution was never measured *per stage*. This section measures it: a probe in
`src/storage/vfile.rs` (`decrypt_probe`, off by default) splits each query into four buckets, and the
bench reports the split of the **p99 query** — the metric the gate is about.

| Bucket | What it times |
|---|---|
| `aead` | `open_node` — AES-256-GCM over one node record, including the plaintext `Vec` it allocates |
| `copy` | the plaintext copy into the 8-byte-aligned blob (`AlignedBlob::from_bytes`) |
| `mat` | the `to_vec` of `read_full_vector` — the copy an **owning** return type removes |
| `residual` | latency − (aead + copy + mat): HNSW walk, distance arithmetic, mmap page faults, scheduling |

**Protocol.** `ENCRYPTED_P99_SCALE=25000`, `ENCRYPTED_P99_RUNS=1`, one invocation = one run,
25 000 × GloVe-100d, 1 000 queries, `top_k=10`. Two protocols: **warm** (`ENCRYPTED_P99_WARMUP=1`,
one discarded pass fills the OS page cache) and **cold** (the default, the one §22.5 used).

**The variable is still violated** (this is the RED of `FIND-598`): two interleaved warm pairs on
this box, 2026-11-29 —

| pair | plaintext p50 / p95 / p99 (ms) | encrypted p50 / p95 / p99 (ms) | Δ p50 | Δ p95 | Δ p99 |
| :--- | :---: | :---: | ---: | ---: | ---: |
| 1 | 2.3588 / 4.0292 / 4.4424 | 3.5569 / 5.6815 / 6.4612 | +50.79 % | +41.01 % | **+45.44 %** |
| 2 | 2.2942 / 3.8578 / 4.2172 | 3.8818 / 6.5270 / 7.2306 | +69.19 % | +69.19 % | **+71.45 %** |
| **median** | — | — | **+59.99 %** | **+55.10 %** | **+58.45 %** |

Consistent with the certified §22.4 (+43.2 % / +59.2 %) and with §22.5 (+92.29 %): **the p99
budget of ADR-0057 §6 (≤ +15 %) is violated, and the two pairs agree on the sign.**

**Warm** (the decrypt cache is filled by the warm-up pass):

```
PROBE TOTAL queries=1000 latency_ms=3661.6638 hits=4608542 misses=0  miss_rate_pct=0.00
            aead_ms=0.0000 copy_ms=0.0000 mat_ms=342.2004 residual_ms=3319.4634
            aead_pct=0.00  copy_pct=0.00  mat_pct=9.35  residual_pct=90.65
PROBE q_p99 latency_ms=6.4612 hits=6992 misses=0 aead_ms=0.0000 mat_ms=0.6079 residual_ms=5.8533
```

**Cold** (the default protocol):

```
PROBE TOTAL queries=1000 latency_ms=4138.9505 hits=4583546 misses=24996 miss_rate_pct=0.54
            aead_ms=19.3012 copy_ms=6.4201 mat_ms=373.6966 residual_ms=3739.5326
            aead_pct=0.47  copy_pct=0.16  mat_pct=9.03  residual_pct=90.35
PROBE q_p99 latency_ms=8.2149 hits=7563 misses=17 aead_ms=0.0357 mat_ms=0.8862 residual_ms=7.2833
```

**Reading — three facts, and one decision.**

1. **The per-node AEAD is already amortised by `DecryptCache` (`FIND-610`, Paso 0).** Warm: **0
   misses in 4 608 542 reads**. Cold: 24 996 misses = **25 per query**, i.e. exactly one decrypt
   per node, paid by the first query that touches it. The AEAD of a **whole 1 000-query pass is
   19.3 ms — 0.47 %** of the pass. A cipher of infinite speed would buy 0.47 %.
   ⇒ **the page envelope's ceiling is 0.47 %**, not the 15-point gap.
2. **What survives the cache is the materialisation: 9.0–9.4 %**, paid on **every** read (hit or
   miss). It is removed by an **owning** return type, not by a page.
3. **The remaining ~90 % is residual**, which the plaintext path pays too (walk + distance)
   *except* the per-read indirection the encrypted path adds (mutex + hash + `Arc` clone per
   lookup: **4 608 lookups per query**).

**A second hypothesis, refuted by the same probe.** The traversal prefetches each unvisited
neighbour's vector at `header.vector_offset` (`src/index/search/layer.rs`). In an encrypted
segment that value is the **in-blob** offset (`ENCRYPTED_PAYLOAD_OFFSET = 64`), so the prefetch
would warm the segment header — the wrong bytes — and pay one `decrypt_blob` per neighbour. It
looked like free money. It is not: `PrefetchMode::Disabled` **is the default** (`src/config.rs:163`),
so the loop never runs, and the probe proved it — the lookup count of a whole pass is
**4 608 542 reads before and after** guarding the loop for encrypted stores, byte for byte the
same. A guard with a zero measured effect does not ship: it would buy a permanent trait method for
a non-default configuration. Registered instead as an open observation in
`docs/dev/tasks/FIND-598.md`.

**Decision: the page envelope is not implemented.** Its measured ceiling (0.47 % + 0.16 %) does
not pay for a disk-format bump to v5, a page cache, and the `VectorStoreRef` break. The remaining
lever is the **owning return type** (9 %) and the read indirection (inside the 90 %) — neither
needs a byte of the file to change. See `docs/dev/tasks/FIND-598.md` §Step 3/4.

---

### 22.7 The owning return, 2026-11-30 — the materialisation goes to **zero** (`FIND-598` step 3)

> **Source of truth:** `benches/encrypted_p99.rs` (`ENCRYPTED_P99_PROBE=1`), the A/B binaries
> described below, and the artifact
> [`evals/results/encrypted_p99_2026-11-29_find598_step3.json`](../../../evals/results/encrypted_p99_2026-11-29_find598_step3.json).

§22.6 put a number on where the encrypted p99 is paid and concluded that the **materialisation**
(9.0–9.4 % of the pass) is removed by an *owning* return type, not by a page. This section ships
that return type and measures it.

**What changed.** `VectorStoreRef` gained a second reader, next to the old one and with a default
that delegates to it (`src/index_port.rs`):

```rust
fn read_full_vector(&self, offset, header) -> Option<Cow<'_, [f32]>>          // unchanged
fn read_full_vector_shared(&self, offset, header) -> Option<NodeVector<'_>>  // new, defaulted
```

`NodeVector` is an opaque struct over a private three-way source: a borrow of a plaintext
mapping, materialised words, or a **lease** — `Arc<AlignedBlob>` + `(start, words)` — of the
decrypted buffer the LRU already holds. `Deref<Target = [f32]>` keeps every `&node_vector` usable
where a `&[f32]` was, so the two call sites in `src/index/search/layer.rs` changed by one method
name each. The old method stays: 18 callers, zero of them with a test of their own.

**Why a lease and not `Arc<[f32]>`.** The cache stores the plaintext in a `Vec<u64>` (8-byte
aligned — the base must be 4-aligned for `align_to::<f32>` and 8 for `u64` payloads). An
`Arc<[f32]>` carries its own header in front of the data and cannot be reshaped over that buffer,
so producing one means copying the payload **once per miss** and keeping the copy: **+400 B per
cached node** for GloVe-100d over a 464 B blob (**+86 %** of the cache) plus byte accounting the
LRU does not do today. Sharing the `Arc<AlignedBlob>` the cache already owns costs **0 bytes**.
`AlignedBlob` moved to `src/index_port.rs` (re-exported `pub(crate)` from `storage::vfile`)
because the return type names it and the leaf is the only module both storage and index may
depend on; the `Zeroize`/`Drop` wipe stayed in `vfile.rs`.

**Deterministic evidence** (probe counters, independent of the clock; 25 000 × GloVe-100d, 1 000
queries, `top_k=10`, warm):

| | before | after |
|---|---:|---:|
| `mat_ms` of the whole pass | **342.2004 ms (9.35 %)** | **0.0000 ms (0.00 %)** |
| `mat_ms` of the p99 query | 0.6079 ms | **0.0000 ms** |
| payload copies per read, cache hit | 1 | **0** |
| payload copies per read, cache miss | 3 | 2 (AEAD + blob); **0** for the `f32` words |

The copy counts are pinned by `encrypted_read_path_copies_are_pinned` (`src/storage/vfile.rs`),
which now asserts **zero** copies on the shared path for both a hit and a miss.

**Wall clock.** `p99_before` and `p99_after` are the same bench built twice, differing only in the
two call sites; two interleaved pairs, `ENCRYPTED_P99_WARMUP=1`, `ENCRYPTED_P99_SCALE=25000`, one
invocation = one run, ambient CPU load recorded per run:

| pair | ambient load (before → after) | p99 before → after (ms) | Δ p99 | criterion mean of the pass, before → after | Δ |
| :--- | :---: | :---: | ---: | :---: | ---: |
| 1 | 21→36 % / 43→7 % | 8.4300 → 6.7478 | **−19.95 %** | 4.2453 → 3.9933 s | **−5.94 %** |
| 2 | 25→34 % / 29→46 % | 7.8043 → 5.6377 | **−27.76 %** | 4.0784 → 3.8107 s | **−6.56 %** |
| **median** | — | — | **−23.86 %** | — | **−6.25 %** |

p50/p95 of the same set: −5.98 % / −7.75 % (pair 1), −3.01 % / −10.69 % (pair 2).

**What these numbers are not.** The split predicted **≈9 %** off the pass; the lowest-noise
instrument (criterion, a mean over many passes) says **−6.25 %**, and the two sides' 95 %
intervals **overlap in both pairs** — the improvement is consistent in sign and order of
magnitude, **not** conclusive at 95 %. The −23.86 % on p99 is *larger* than the 9 % predicted and
must not be sold as such: the `to_vec` was also an **allocation** per read (4.6 M per pass) and
its cost concentrates in the tail (allocator pressure), so the tail gains more than the mean.
With the box between 15 % and 82 % ambient load for the whole window, **no p99 figure in this
section is certifiable in the §22.4 sense** (silent machine); they are before/after interleaved
pairs and are labelled as that. A third 3-pair set was **discarded** (p99 −25.2 % / +49.4 % /
**+176.9 %**, load 15→82 %): the signs flip, so it measures the machine.

**The gate is still violated, and this does not close it.** With −6.25 % on the encrypted side and
the plaintext unchanged, §22.6's median gate delta (+58.45 %) moves to **≈+48.5 %** by arithmetic
(`1.5845 × 0.9375 ≈ 1.485`) — an **estimate, not a measurement**: the gate protocol (3+3
plaintext vs encrypted) was not re-run. The budget is **≤ +15 %**. What is left is the **read
indirection** inside §22.6's 90 % residual — a mutex, a hash lookup and an `Arc` clone per read
(**4 608 reads per query**), which the plaintext path does not pay. That is `FIND-598` step 4.

---

### 22.8 The decrypted mirror, 2026-11-30 — the read indirection goes to **zero** and the gate **passes** (`FIND-598` step 4)

> **Source of truth:** `benches/encrypted_p99.rs` (`ENCRYPTED_P99_PROBE=1`), the two run scripts
> [`evals/results/find598_step4_ab.ps1`](../../../evals/results/find598_step4_ab.ps1) and
> [`evals/results/find598_step4_gate.ps1`](../../../evals/results/find598_step4_gate.ps1), and the
> artifact [`evals/results/encrypted_p99_2026-11-30_find598_step4.json`](../../../evals/results/encrypted_p99_2026-11-30_find598_step4.json).

§22.6 left the encrypted p99 in **one** bucket called `residual` (90 % of the pass) and §22.7 removed
the materialisation from it. What was left was never split: it was assumed that the **read
indirection** — a `Mutex`, a hash lookup and an `Arc::clone` per read, 4 608 reads per query — was
the whole story. This section splits it, then removes it.

**The split is 21 %, not 90 %.** Three independent passes with the decrypt cache warm (0 misses in
4 608 542 reads), same binary, `ENCRYPTED_P99_WARMUP=1`, `SCALE=25000`:

| stage | share of the pass | ns per read |
| :--- | :---: | ---: |
| hash lookup + LRU recency touch | **13.1 – 13.9 %** | 155 – 220 |
| `Arc::clone` of the decrypted blob (the lease) | **7.9 – 8.1 %** | 91 – 126 |
| `Mutex` of the decrypted-node cache | **4.2 – 4.4 %** | 49 – 66 |
| **indirection, net of the probe's own clock reads** | **20.4 – 21.7 %** | 297 – 412 |
| what remains (`residual_net`: walk, distance, scattered blob access) | 52.2 – 54.2 % | — |

The buckets are netted by `3 × timer_ns` per read (the split takes four clock reads per hit; the
calibration — 15-23 ns on this box — is published next to the raw figures in the artifact). **The
`Mutex` is the smallest of the three**: the money is in the LRU's hash + move-to-front and in the
refcount, i.e. in the *cache shape*, not in contention.

**What ships.** A **plaintext overlay** of the segment (`SegmentMirror`, `src/storage/vfile.rs`):
the plaintext of every node sits at the **same byte offset** the record occupies on disk, one
`Vec<u64>` (8-byte aligned, so the words are readable as `f32` and `u64`), built once at the first
read by decrypting the segment and maintained afterwards by the two in-place mutators the file owns
(`write_node`, `replace_backing_file`). With it, `read_header` and `read_full_vector` are
`bytes[offset..]` — no lock, no hash, no refcount, and `read_full_vector` answers `Cow::Borrowed`
instead of materialising (so §22.7's 0 copies now holds on the **legacy** reader too).

**Deterministic evidence (no clock):** `indirection_net_pct` **20.4-21.7 % → 0.00 %** and
**`reads=0`** — the decrypt cache is never consulted on the measured pass.

**What it costs, measured:** **12 800 016 B (12.2 MiB)** and **20.54 ms** of one-off build for
25 000 × 100d nodes (the AEAD of the whole segment: it matches §22.6's cold number, 24 996 misses =
19.3 ms, plus the copies). Peak RSS of the bench process barely moves (mirror off 184.1-199.8 MB vs
on 184.8-209.8 MB) because the overlay **replaces** the cache content at this scale. The ceiling is
declared and enforced: the mirror is admitted only when the segment's plaintext fits
`decrypt_cache_budget` (256 MiB max per segment); otherwise it is refused — reported as
`refused_bytes`/`refused_budget` — and the decrypt cache keeps serving. `VANTADB_ENCRYPTED_MIRROR=0`
refuses it at runtime.

**Mirror off vs on, one binary, three interleaved pairs** (`SCALE=25000`, `WARMUP=1`, only the
environment differs):

| pair | ambient load % | p50 off → on (ms) | p95 | p99 | Δ p50 | Δ p95 | Δ p99 |
| :--- | :---: | :--- | :--- | :--- | ---: | ---: | ---: |
| 1 | 59 → 80 | 7.0590 → 3.3420 | 11.3449 → 4.9978 | 15.4879 → 6.0479 | **−52.7 %** | −56.0 % | **−61.0 %** |
| 2 | 3 → 72 | 4.8265 → 3.1272 | 8.4968 → 4.9863 | 12.8456 → 5.8376 | **−35.2 %** | −41.3 % | **−54.6 %** |
| 3 | 69 → 88 | 5.6634 → 3.4750 | 8.8110 → 6.2992 | 11.5500 → 13.3060 | **−38.6 %** | −28.5 % | **+15.2 %** |
| median | — | — | — | — | −38.6 % | −41.3 % | −54.6 % |

Pair 3's **p99** runs the wrong way while the box went from 83 % to 90 % ambient load; it is
published, not dropped. Its p50 and p95 agree with the other two.

**The gate: plaintext vs encrypted-with-mirror, two binaries, ABBA, 2 pairs.** Fixed before the
numbers, §22.4's: the budget is met if the encrypted side stays within +15 % of the clear one.

| pair | order | load % | p50 plain → enc (ms) | p95 | p99 | Δ p50 | Δ p95 | Δ p99 |
| :--- | :--- | :---: | :--- | :--- | :--- | ---: | ---: | ---: |
| 1 | P, E | 45→31 / 25→97 | 2.3665 → 2.2878 | 4.6499 → 4.2743 | 5.4978 → 5.4786 | −3.3 % | −8.1 % | −0.4 % |
| 2 | E, P | 94→70 / 88→90 | 3.6614 → 3.5889 | 5.0145 → 5.4293 | 7.2197 → 6.4816 | −2.0 % | +8.3 % | −10.2 % |
| **median** | — | — | — | — | — | **−2.5 %** | **+0.4 %** | **−6.0 %** |

⇒ **The ≤ +15 % budget is met** — in fact the encrypted side is at parity with the plaintext one,
inside noise. Against §22.6's certified RED (**+58.45 %** median) and §22.5's (+31.12 / +49.94 /
+92.29 %), five of the six per-pair metrics are negative and the only positive one is +8.3 % on p95.

**What this run cannot conclude — declared.** (1) With the box between **3 % and 97 %** ambient load
across the eight runs (other lanes compiling), **no band test holds**: what is published is the
paired delta with the load annotated per run, exactly as §22.4.5 requires, and the sign agreement
across pairs. (2) Two pairs, not three: 3+3 was not affordable inside the disk budget of the
session. (3) The mirror-off side of the A/B measured p50 4.83-7.06 ms against the plaintext side's
2.37-3.66 ms — a **+70-100 %** delta that is larger than §22.6's +60 %, because atomic/cache-bound
work suffers more than arithmetic when a co-tenant evicts the cache; that is why the gate uses the
**plain-vs-mirror** pairing and not the mirror-off one.

**The residual, after.** With the overlay the encrypted pass *is* the plaintext pass: the four probe
buckets are 0 and the pass time is within noise of the clear side. Nothing of the +15 % budget is
left in the read path; what remains is the one-off segment decrypt at first read (20.5 ms per
25 000 nodes) and the AEAD on the **write** path.

### 22.9 La etiqueta HMAC del índice: coste por etiqueta, **medido** (`FIND-829`)

> **Source of truth:** el instrumento es
> `src/sdk/serialization/impl_index.rs::tests::f829_hmac_tag_cost_p99_measured`; el contrato y la
> estimación que esta sección sustituye están en
> [`docs/dev/tasks/FIND-829.md`](../../dev/tasks/FIND-829.md) §2.5.
>
> **Lo que se corrige.** §2.5 fijó el coste del `tag8k` en *"≈400 ns por etiqueta con SHA-NI"*
> **sin medirlo**. Medido, el coste absoluto es **≈162 ns/etiqueta** y el **marginal del `HMAC`
> sobre el `SHA-256` histórico ≈88 ns/etiqueta**: la estimación era ~2,5× el absoluto y ~4,5× el
> marginal. Se publica el número real; el anterior era una estimación y no se reescribe para que
> cuadre.

**Qué mide.** La operación que ejecuta el camino de escritura: `posting_key` = **una etiqueta de
token + una de registro** (2 etiquetas), con la misma base, el mismo binario y la misma caja en las
dos variantes:

| variante | derivación |
| :--- | :--- |
| `TagKey::Unkeyed` | `SHA-256(domain ‖ v)[0..8]` — el layout histórico, byte a byte |
| `TagKey::Blind` | `HMAC-SHA256(k_blind(family), domain ‖ v)[0..8]` — subclaves HKDF del DEK |

**Método (el de `canonical_p99`).** Percentiles por rango más cercano sobre **2 000 muestras × 64
claves = 128 000 posting keys por variante y por corrida**; el lote amortiza la lectura de reloj y
`black_box` impide que el compilador pliegue las llamadas. **4 corridas del mismo binario** (una
bajo `nextest` y tres invocaciones directas del ejecutable de test).

**Máquina y toolchain (Regla 11).**

| Campo | Valor |
| :--- | :--- |
| Fecha | **2026-12-01**, 12:15–12:21 (medición; el build `--release` corrió antes) |
| OS | Windows 11 Pro 10.0.26200 (`x86_64-pc-windows-msvc`) |
| CPU | 12th Gen Intel Core i5-1235U (10c/12t, 1.3 GHz base) |
| RAM | 31.78 GB |
| Toolchain | rustc 1.95.0 / cargo 1.95.0 |
| Perfil | `release` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`) |
| Commit | `cf152bea4` + el cambio que introduce el instrumento |
| Ruido | **sin control de carga ambiente** (otras lanes compilando): por eso el p50 se publica como estable y el p99 como rango |

**Resultados** (ns por `posting_key` = 2 etiquetas; el delta es `keyed − unkeyed` en la misma corrida):

| corrida | unkeyed p50 / p95 / p99 | keyed p50 / p95 / p99 | Δ p50 / p95 / p99 | Δ/2 p99 |
| :--- | :--- | :--- | :--- | ---: |
| nextest | 145 / 179 / 242 | 326 / 375 / 498 | 181 / 196 / 256 | 128,0 |
| directa 1 | 159 / 214 / 317 | 321 / 385 / 470 | 162 / 171 / 153 | 76,5 |
| directa 2 | 153 / 178 / 243 | 323 / 385 / 498 | 170 / 207 / 255 | 127,5 |
| directa 3 | 140 / 165 / 217 | 325 / 453 / 729 | 185 / 288 / 512 | 256,0 |
| **mediana** | **150 / 178 / 243** | **323 / 385 / 498** | **176 / 207 / 256** | — |

**Lectura, en las dos monedas que importan.**

- **Absoluto (lo que cuesta una etiqueta con clave):** p50 **323 ns por `posting_key` ⇒ ≈162
  ns/etiqueta** (rango p50 321–326, es decir ±1 %). El p99 por `posting_key` va de 470 a 729 ns
  (147–365 ns/etiqueta) porque el p99 de esta caja no es estable sin control de carga; el número
  publicable es el p50 y el p95 (385–453 ns por `posting_key`).
- **Marginal (lo que añade el `HMAC` sobre el `SHA-256` histórico):** **176 ns por `posting_key` ⇒
  ≈88 ns/etiqueta** en p50. **El p99 del delta no se publica como cifra**: es la diferencia de dos
  colas independientes y oscila entre 153 y 512 ns por `posting_key` (la corrida 1 incluso da un
  p99 *menor* que su p50, que es la firma de una cola no correlacionada — se enseña, no se
  esconde).
- **Contra la escritura que la etiqueta acompaña:** un `posting` escribe una clave+valor en el
  backend (y, con cifrado, un AEAD por valor). **≈88 ns de `HMAC` por etiqueta es ruido** frente a
  esa escritura, que es exactamente lo que §2.5 afirmaba con un número estimado; ahora está medido.

**Reproduce (Regla 11).** Tiene que correr **optimizado** — un número de perfil `dev` mide el
build, no la etiqueta:

```powershell
cargo nextest run -p vantadb --lib --release --features encryption `
  -E 'test(f829_hmac_tag_cost_p99_measured)' --no-capture --no-tests fail

# corridas extra sobre el MISMO binario (sin recompilar), intercaladas:
$exe = Get-ChildItem target\release\deps -Filter 'vantadb-*.exe' | Sort-Object LastWriteTime -Descending | Select-Object -First 1
& $exe.FullName --exact 'sdk::serialization::impl_index::tests::f829_hmac_tag_cost_p99_measured' --nocapture --test-threads=1
```

**Por qué es un `#[test]` y no un bench en `benches/`.** `TagKey` es `pub(crate)` a propósito
(`lib.rs:163`: `mod text_index` es privado) y `benches/` es un crate externo; poner el instrumento
ahí exigía **abrir superficie pública** de la crate para alojar una medición. No compensa: el test
se ejecuta con un comando, imprime sus propios contadores (`samples`, `batch`, `ops`) y falla si el
p99 se va a 50 µs (techo flojo: sólo caza un cambio de primitiva, no jitter). El techo no es la
medición; la medición es la tabla de arriba.

### 22.10 The mirror re-measured, 2026-12-19 — the read path is at parity and cold start is attributed (`FIND-670`)

> **Source of truth:** `benches/encrypted_p99.rs` (`ENCRYPTED_P99_PROBE=1`), the driver
> [`evals/results/find670_run.ps1`](../../../evals/results/find670_run.ps1), the consolidation
> [`evals/results/find670_consolidate.mjs`](../../../evals/results/find670_consolidate.mjs) and the artifact
> [`evals/results/encrypted_p99_2026-12-19_find670.json`](../../../evals/results/encrypted_p99_2026-12-19_find670.json).

§22.5 published +31.12 / +49.94 / +92.29 % with a noisy box and an **inconclusive** band test; §22.8
showed the mirror puts the encrypted side at parity but could only afford **two** pairs at 3-97 %
load. This section re-runs the fixed **3+3** protocol of §22.4/§22.5 on the post-mirror tree, records
the box's load per run, and attributes what is left.

**Command** (Regla 11; one invocation = one run, interleaved P1 E1 P2 E2 P3 E3):

```powershell
$env:ENCRYPTED_P99_SCALE = "25000"; $env:ENCRYPTED_P99_RUNS = "1"; $env:ENCRYPTED_P99_PROBE = "1"
evals/results/find670_run.ps1 -Tag P1                     # plaintext
evals/results/find670_run.ps1 -Tag E1 -Encrypted          # --features encryption

# P3/E3: the two binaries copied aside and run with --bench (alternating features made
# cargo rebuild the crate on every invocation; §22.4 already ran the exes directly):
$env:ENCRYPTED_P99_SCALE = "25000"; $env:ENCRYPTED_P99_RUNS = "1"; $env:ENCRYPTED_P99_PROBE = "1"
$env:ENCRYPTED_P99_OUT = "evals/results/find670_P3.results.txt"; evals/results/find670_plain.exe --bench
$env:ENCRYPTED_P99_OUT = "evals/results/find670_E3.results.txt"; evals/results/find670_enc.exe   --bench
```

**Environment** (Regla 11):

| Field | Value |
| :--- | :--- |
| Date | **2026-12-19 02:57 → ~03:25** (−04:00) |
| OS | Windows 11 Pro 10.0.26200 (`x86_64-pc-windows-msvc`) |
| CPU / RAM | 12th Gen Intel Core i5-1235U (10c/12t) · 31.78 GB (11.3-12.6 GB free) |
| Toolchain | rustc 1.95.0 (59807616e) / cargo 1.95.0 |
| Profile | `bench` = release (`opt-level 3`, `lto = "thin"`, `codegen-units = 1`) + `debug = 1` |
| Dataset | GloVe-100, 25 000 × 100d, 1 000 queries, `top_k = 10` |
| Commit | `731bfdb04` (develop) |
| Binaries | plaintext `sha256 AAABDA09…` · encrypted `sha256 2103B519…` (same source, only the feature differs) |
| Config | `Config::default()` + `with_encryption(<hex 32 B>)` + `with_flush_threshold(1000)` |
| Self-checks | `mode=plaintext wal_version=Some(3)` / `mode=encrypted wal_version=Some(5)`, `hits=10`, `ram_bound=ok`, `exit=0` in **all six** |
| Load (per run, before → after; two instant samples per run, **not** during it) | P1 0→27 % · E1 28→36 % · P2 19→46 % · E2 29→31 % (2 build procs appear) · P3 24→26 % (2) · E3 23→54 % (4). **The box was never silent**: the samples span 0-54 % CPU and foreign builds appear during the last three runs. |

#### 22.10.1 Results — 3+3 interleaved

| Metric | Plaintext (min / **med** / max) | Encrypted (min / **med** / max) | Δ of the **medians** | Paired Δ (P1/E1, P2/E2, P3/E3) |
| :--- | :---: | :---: | ---: | :---: |
| **search p50** (ms) | 2.3403 / **2.3414** / 3.8796 | 2.2135 / **2.2602** / 2.7314 | **−3.47 %** | −3.47 / +16.71 / −42.95 % |
| **search p95** (ms) | 4.2952 / **4.3413** / 6.2356 | 3.6840 / **3.7583** / 5.0940 | **−13.43 %** | −14.23 / +17.34 / −39.73 % |
| **search p99** (ms) | 5.6107 / **5.7296** / 11.3323 | 4.5269 / **4.6778** / 7.9329 | **−18.36 %** | −16.63 / +38.45 / −60.05 % |
| `insert` 25 000 nodes (s) | 77.436 / **88.939** / 89.810 | 76.581 / **79.348** / 96.379 | −10.78 % | −13.89 / +24.46 / −11.65 % |
| `flush` (s) | 0.174 / **0.255** / 0.354 | 0.222 / **0.300** / 0.307 | +17.65 % | +20.39 / +27.59 / −15.25 % |
| `cold start` (s) | 1.060 / **1.066** / 1.746 | 1.257 / **1.257** / 1.560 | **+17.92 %** | +17.92 / +47.17 / −28.01 % |
| criterion mean of the pass (s) | 2.3978 / **2.4028** / 2.8989 | 2.6729 / **2.7821** / 3.3756 | +15.79 % | +16.03 / +40.49 / −7.80 % |

**The band test decides nothing** (gates A and B both false for p50, p95 and p99: the spread within
a variant is larger than the effect), because the box carried a neighbour. **What is published is
the paired delta with the load annotated per run, exactly as §22.4.5 requires.** The only positive
pair in the search percentiles is **pair 2**, the one measured while the foreign builds appeared.

#### 22.10.2 The deterministic evidence (no clock): the encrypted read path adds **zero**

Every encrypted run reports, on the measured pass:

```
PROBE INDIRECTION ... reads=0 ... indirection_net_pct=0.00 residual_net_pct=100.00
PROBE TOTAL ... aead_pct=0.00 copy_pct=0.00 mat_pct=0.00 residual_pct=100.00
PROBE MIRROR plaintext_bytes=12800016 nodes=25000 build_ms=21.9487 refused_bytes=0 refused_budget=0
```

`reads=0` is the mirror serving every read: the AEAD, the copy, the materialisation and the
lock/hash/lease indirection are all **0.00 %** of the pass, and the whole pass is the residual the
plaintext path pays too (walk + distance arithmetic). The overlay costs **12 800 016 B (12.2 MiB)**
and **21.95-24.91 ms** of one-off build for 25 000 nodes (512 B/node) in each run.

#### 22.10.3 Verdict and attribution

- **The ≤ +15 % budget of ADR-0057 §6 is consistent with being met at the median in the read path
  (not certified)**: p50 **−3.47 %**, p95 **−13.43 %**, p99 **−18.36 %**. The encrypted side is at
  parity with the clear one, and the deterministic split above says the encrypted path contributes
  nothing per read. This agrees with §22.8's gate (−2.5 / +0.4 / −6.0 %) on a second, independent
  3+3. The one instrument that reads the other way is the criterion mean of the pass (+15.79 %
  median): it is a mean over 10 passes and therefore outlier-sensitive, it is not the gate metric
  (the ADR's is the p99), and its paired deltas change sign with the box (+16.03 / +40.49 / −7.80 %);
  it is published, not hidden, but it does not govern.
- **p50, attributed:** the median is −3.47 % (parity). The probe assigns 100 % of the pass to
  `residual`, which the plaintext path pays as well; there is no encrypted-path bucket left to
  attribute. The +16.71 % of pair 2 belongs to the pair measured while the foreign builds appeared
  (load column above); no mechanism is claimed for it.
- **Cold start, attributed: +17.92 % median (1.066 → 1.257 s, ≈ +191 ms).** Of that, the registry
  epochs are **measured in this same session**: a reopen pays 4 `begin_epoch` persists (the count
  is documented at `benches/encrypted_p99.rs:186-189`) at `epoch_persist_med_ms` = 9.29 / 9.36 /
  9.96 ms (FSYNC_PROBE; p95 10.0-11.4) ⇒ **≈ 37-40 ms (≈ 20 %)**. An empty encrypted reopen costs
  70.9-78.7 ms (OPEN_PROBE) and **already includes those epochs**, so it is a baseline, not an
  addend: the remainder (≈ 150 ms) is only an **upper bound** for the AEAD and the extra I/O of
  reopening the populated artifacts (WAL replay + backend reads + HNSW image), not a split of it.
  §22.5 published +31.34 % for cold start as the **median of the paired deltas** (its min/med/max
  go 0.935 → 1.295 s, i.e. +38.5 % on the medians): same order, and the cold gap is real,
  one-off, and mostly *not* the registry.
- **`flush`, attributed:** the bimodality of §22.5 did **not** reproduce — all six runs are
  0.174-0.354 s (the encrypted side was 0.26-0.31 s then and 0.22-0.31 s now). The −82.4 % of §22.5
  was a machine artifact, not AEAD (which can only add work). The +17.65 % median here is inside the
  ×2 spread across the six runs: not separable from noise.
- **`insert`, attributed:** no measurable cost (−10.78 % median). The write-path AEAD is amortized
  against the WAL fsync and the backend/vstore writes (~3.2 ms/node).
- **The mirror ceiling is a declared bound, measured:** 512 B/node at 100d ⇒ the 256 MiB per-segment
  budget covers **≈ 524 000 nodes** at this dimensionality (≈ 43 000 at 1536d); beyond it the mirror
  is refused (`refused_bytes`/`refused_budget`) and the decrypt cache keeps serving.
- **What this section does not conclude:** no band test holds on this box, so no figure here is
  certifiable in the §22.4 sense (silent machine). The mechanism claim rests on the probe (no
  clock); the wall clock agrees in sign at the median.
- **Context of the absolute numbers:** this session's fsync is ~2.4× slower than FIND-1106's
  (`epoch_persist_med_ms` 9.3-10.0 vs 3.93; empty create 781-827 ms vs 409.6). Absolute times are
  comparable only within this session; the ratios are what is used.

---

## Planificado 2026-09-24 - sin números aún (Regla 11)

> Estas mediciones están **programadas** (filas P52 del Backlog). Mientras no existan resultados, no citar como comparativa.

- **Regeneración §2** (DEF-06): ✅ **ENTREGADO 2026-09-30** — tabla SDK regenerada (corrida local 10k×128d×1kq con entorno documentado en §2, Regla 11), banner FROZEN retirado y serie CI 2026-08-12 movida a "Retired series"; el README vuelve a citar §2 para latencias SDK.
- **Harness propio de memoria** (VER-08): ✅ **ENTREGADO 2026-09-29** — LongMemEval-S (sub-muestra MIT commiteada) + corrida con bindings reales + write-quality, abstención, aislamiento per-user y token-economy + ECE/calibración → **§19**. Gate p99 en CI: forma informativo+issue vigente; enforcement = decisión owner Q5 (§11). Runners LoCoMo/BEAM: disposición documentada (no committeables/no viables por tamaño, `evals/data/README.md`); head-to-head = VER-09.
- **Head-to-head** (VER-09, absorbe EXE-02): ✅ **ENTREGADO 2026-09-30 (alcance declarado)** — protocolo + runner layer publicados (`evals/runners/`) con la corrida mem0 OSS **raw mode** vs vantadb sobre slice estratificado (n=60, 10 por tipo; pares accuracy+tokens) en §19 (subsección Head-to-head); Zep/Letta con disposición documentada (sin key / contrato no mapea) + FINDs; mem0 native (extracción LLM) y el full-500 quedan como corridas del owner con keys/budget. Contexto: auditoría independiente de LoCoMo (6.4% del answer-key erróneo; el juez acepta hasta 63% de respuestas incorrectas) y disputa pública de números entre vendors — la respuesta es protocolo completo + win/loss con derrotas incluidas, no otro número de marketing.

---

## 23. LongMemEval-S (500q) y Benchmark LOCOMO vs Mem0 (MEM0-05 / ACT-02 / D2)

> **Source of truth:** `evals/eval_longmemeval.py` (ACT-02 / D2), artefacto medido `evals/results/longmemeval_ablation_all_fixed.json` y `evals/eval_locomo.py` (MEM0-05).
> Esta sección documenta **metodología, comandos reproducibles, la certificación completa de 500 preguntas en LongMemEval-S (4 ablaciones) y el estado del benchmark LoCoMo**:
> 1. **Gate bloqueante de release (ACT-02):** `recall_all@5 >= 0.85` sobre las 500 preguntas
>    completas de LongMemEval-S (`xiaowu0162/longmemeval-cleaned`, MIT, sha256 `d6f21ea9…`) — **CERTIFICADO (`PASS`) sobre el motor híbrido nativo `hybrid_rrf` (`recall_all@5 = 0.8872`, `recall_any@5 = 0.9787`) y en `vector_only` (`0.8830`)**.
> 2. **Estudio sistemático de ablación (completado 2026-11-22):** `vector_only` (`0.8830`) · `bm25_only` (`0.8000`) · `hybrid_rrf` (`0.8872`, target oficial) · `hybrid_graphrag` (`0.8489`, conservado como heurística experimental del harness).
> 3. **Validación estricta de embeddings:** `--strict-embeddings` impone el modelo denso
>    `BAAI/bge-small-en-v1.5` (384d, fastembed ONNX local); aborta si no está disponible.
> 4. **Benchmark LOCOMO (MEM0-05):** arnés reproducible sobre las 4 categorías canónicas
>    de `arXiv:2504.19413` (*Mem0: Building Production-Ready AI Agents with Scalable Long-Term Memory*)
>    evaluando `single_hop`, `multi_hop`, `temporal_reasoning` y `open_domain` con
>    búsqueda híbrida, filtro bitemporal y deduplicación `FastGate` (0 llamadas a LLMs).

### 23.1 Metodología y Protocolo de Certificación

- **Juez determinista sin LLMs (Regla 11):** En ambos benchmarks la corrección de recuperación
  se evalúa de forma puramente determinista a nivel de sesión (`answer_session_ids` en `top_k`),
  eliminando alucinaciones y variabilidad de jueces LLM externos (`llm_tokens_consumed = 0`).
- **Métrica principal de Gate:** `recall_all@5` exige que **todas** las sesiones con evidencia
  de la pregunta residan en el top-5 retornado (sobre las 470 preguntas no-abstención; las 30 `_abs`
  se contabilizan en el split de 500). En preguntas multi-evidencia recuperar una sola sesión no basta
  (eso mide `recall_any@5`).
- **Arquitectura de Recuperación Evaluada:**
  - **Leg Denso (`vector_only` / `hybrid_rrf`):** Ingesta particionada en chunks (~250 palabras, solape
    de 1 turno de diálogo entre chunks consecutivos — `overlap` cuenta unidades de turno, no palabras)
    vectorizados con `BAAI/bge-small-en-v1.5` (384d, pasajes vía `embed()`) y almacenados en grafo HNSW.
    Las queries se vectorizan con `query_embed()` (rama asimétrica con instrucción de retrieval BGE).
  - **Leg Léxico (`bm25_only` / `hybrid_rrf`):** Índice BM25 namespace-scoped sobre los mismos chunks
    indexados (el documento recuperable es el chunk, no la sesión íntegra).
  - **Fusión RRF (`hybrid_rrf` — target oficial de certificación):** Reciprocal Rank Fusion ($k=60$)
    nativa del motor (`db.search(ns, q_vec, text_query=query, top_k=candidate_k)`) sobre una ventana
    de `max(top_k*40, 200)` chunks antes de deduplicar a nivel de sesión.
  - **Filtro Bitemporal:** Soporte nativo para ventanas válidas (`valid_window`) y consultas históricas (`as_of_ms`).
  - **Expansión Asociativa Experimental (`hybrid_graphrag`):** Heurística escrita en Python dentro del
    harness de evaluación — **no** es el pipeline GraphRAG nativo del engine (`db.graphrag_search`).
    Extrae tokens capitalizados, fechas y marcadores por sesión, filtra stopwords y entidades-hub
    (>30% del namespace) e inyecta/bonifica sesiones enlazadas. Se conserva en el arnés únicamente
    como ablación experimental documentada; la integración de `graphrag_search` nativo sobre grafos
    conversacionales construidos en ingesta queda registrada como trabajo futuro post-`v0.10.0`.
  - **Deduplicación a sesión:** El harness agrupa los chunks recuperados por `session_id`, conserva el
    score máximo por sesión y trunca a `top_k` sesiones (`DedupPolicy::Off` en `put_batch`).

### 23.2 Comandos Reproducibles (Regla 11)

```bash
# 1. Certificación oficial de Gate LongMemEval-S (500 preguntas, top-k=5, strict-embeddings, path nativo hybrid_rrf)
python evals/eval_longmemeval.py --questions 500 --top-k 5 --strict-embeddings --ablation hybrid_rrf --embed-cache evals/results/lme_bge_cache.npz --output evals/results/longmemeval_v0100.json

# 2. Estudio completo de las 4 ablaciones (vector_only, bm25_only, hybrid_rrf, hybrid_graphrag experimental)
python evals/eval_longmemeval.py --ablation all --questions 500 --top-k 5 --strict-embeddings --embed-cache evals/results/lme_bge_cache.npz --output evals/results/longmemeval_ablation_all_fixed.json

# 3. LoCoMo Benchmark — Corrida de smoke sintético determinista (seed 42)
python evals/eval_locomo.py --smoke --output evals/results/locomo_v091.json

# 4. LoCoMo Benchmark — Corrida sobre dataset JSON local (arXiv:2504.19413)
python evals/eval_locomo.py --dataset-path datasets/locomo/locomo_benchmark.json --output evals/results/locomo_v091.json

# 5. Self-tests offline (sin red, sin dependencias externas)
python evals/eval_longmemeval.py --self-test
python evals/eval_locomo.py --self-test
```

### 23.3 Resultados: Certificación LongMemEval-S (500q) y Estudio de Ablación

Artefacto verificable en repositorio: [`evals/results/longmemeval_ablation_all_fixed.json`](../../../evals/results/longmemeval_ablation_all_fixed.json) (`timestamp: 2026-11-22T19:53:19-0400`, 500 preguntas = 470 no-abstención + 30 abstención, 23 867 sesiones ingeridas por ablación, 157 926 vectores únicos `BAAI/bge-small-en-v1.5` 384d, `llm_tokens_consumed = 0`, `$0.00` USD).

#### 1. Tabla Resumen de las 4 Ablaciones (`top_k = 5`, umbral de gate `recall_all@5 >= 0.85`)

| Ablación / Modo | Rol en el protocolo | `recall_all@5` | `recall_any@5` | `answer_f1` (proxy léxico) | Ingesta (docs/s · p50 / p95 ms) | Búsqueda (QPS · p50 / p95 ms) | Estado Gate (`>= 0.85`) |
|---|---|---:|---:|---:|---|---|---|
| **`hybrid_rrf`** | **Certificación oficial (motor nativo HNSW + BM25 + RRF)** | **0.8872** | **0.9787** | 0.66 | 35.7† · 27.38 / 50.27 ms | 24.9 · 33.79 / 66.32 ms | **PASS** |
| `vector_only` | Brazo denso HNSW aislado (`query_embed` BGE) | **0.8830** | 0.9660 | **0.67** | 0.9‡ · 189.68 / 4 483.98 ms | 23.3 · 37.00 / 61.81 ms | **PASS** |
| `bm25_only` | Brazo léxico BM25 aislado (sin embeddings) | 0.8000 | 0.9596 | 0.66 | **63.5** · 15.09 / 27.50 ms | **139.5 · 5.73 / 7.93 ms** | Informativo (`< 0.85`) |
| `hybrid_graphrag` | Experimento del harness (expansión regex Python) | 0.8489 | 0.9340 | 0.52 | 35.4† · 27.68 / 50.52 ms | 23.4 · 38.18 / 48.34 ms | Experimental (`FAIL −0.0011`) |

- **† Ingesta con caché de embeddings caliente** (`lme_bge_cache.npz` en RAM): mide chunking + inserción HNSW + BM25 vía PyO3 sin repetir inferencia ONNX de pasajes; la latencia de búsqueda (`~34–38 ms` p50) **sí** incluye `query_embed()` en vivo por consulta.
- **‡ Ingesta con inferencia ONNX en frío** (`vector_only` corrió primero en la secuencia `all`, calculando los embeddings en CPU local a `~0.9` sesiones/s).

#### 2. Desglose por Categoría de Pregunta (`n = 470` no-abstención)

| Tipo de pregunta (`n`) | `vector_only` (`all` / `any`) | `bm25_only` (`all` / `any`) | **`hybrid_rrf`** (`all` / `any`) | `hybrid_graphrag` (`all` / `any`) |
|---|---:|---:|---:|---:|
| `knowledge-update` (72) | 0.9583 / 1.0000 | 0.9444 / 1.0000 | **0.9722 / 1.0000** | 0.9861 / 1.0000 |
| `multi-session` (121) | **0.8595** / 0.9835 | 0.6033 / 0.9752 | 0.7934 / **0.9917** | 0.8347 / 0.9917 |
| `single-session-assistant` (56) | **1.0000 / 1.0000** | **1.0000 / 1.0000** | **1.0000 / 1.0000** | 0.6071 / 0.6071 |
| `single-session-preference` (30) | **0.9000 / 0.9000** | 0.7000 / 0.7000 | **0.9000 / 0.9000** | 0.9000 / 0.9000 |
| `single-session-user` (64) | 0.9531 / 0.9531 | **1.0000 / 1.0000** | 0.9844 / 0.9844 | 0.9688 / 0.9688 |
| `temporal-reasoning` (127) | 0.7717 / 0.9370 | 0.7402 / 0.9449 | **0.8268** / 0.9606 | 0.8189 / **0.9764** |
| **Global ponderado (470)** | **0.8830 / 0.9660** | **0.8000 / 0.9596** | **0.8872 / 0.9787** | **0.8489 / 0.9340** |

#### 3. Lectura Técnica, Trazabilidad Histórica y Límites

- **Complementariedad real en `hybrid_rrf` (`0.8872`):** Supera tanto a `bm25_only` (`+8.72 pp`, rescatando paráfrasis en `multi-session` `0.6033 -> 0.7934` y `preference` `0.7000 -> 0.9000`) como a `vector_only` (`+0.42 pp` en `recall_all@5` y `+1.27 pp` en `recall_any@5`, impulsado por coincidencias exactas en `temporal-reasoning` `0.7717 -> 0.8268` y `single-session-user` `0.9531 -> 0.9844`).
- **Por qué `hybrid_graphrag` se relega a experimento documentado (`0.8489`):** Aunque la expansión asociativa por entidades ayuda en `multi-session` (`0.8347` vs `0.7934`) y `knowledge-update` (`0.9861` vs `0.9722`), destruye **22 de 56 preguntas** en `single-session-assistant` (`1.0000 -> 0.6071`), causando todo el daño neto (`−3.83 pp`). Las respuestas extensas del asistente contienen decenas de sustantivos capitalizados no anclados a la query; el tope `0.6 * max_score` (`~0.0197`) supera el score RRF de hits legítimos de un solo brazo (`1/61 = 0.0164`), desplazando evidencia real. En lugar de sobre-ajustar una heurística Python contra el holdout (`EVAL-02`), la certificación se ancla en el motor nativo (`hybrid_rrf`) y el uso de `db.graphrag_search` nativo queda como línea de ingeniería futura.
- **Trazabilidad de corridas previas (conservadas en repo):**
  - `2026-09-30` (§19, `vantadb` 0.7.0 text-only sin embedder): `recall_all@5 = 0.7617` (`recall_any@5 = 0.9213`).
  - `2026-11-21` ([`longmemeval_v0100_official.json`](../../../evals/results/longmemeval_v0100_official.json), 1.ª corrida densa con harness sin corregir): `recall_all@5 = 0.1383` (**FAIL**). El colapso provino de tres bugs del script `eval_longmemeval.py` (el prefijo `Session` creaba un grafo-clique universal con boosts absolutos `+0.25` = 15× la escala RRF; `candidate_k = 30` cubría solo ~15 sesiones tras chunking; y las queries usaban `embed()` en vez de `query_embed()`), confirmado porque `bm25_only` dio `0.8000` ([`longmemeval_ablation_bm25.json`](../../../evals/results/longmemeval_ablation_bm25.json)) sobre el mismo motor.
- **Límites (no extrapolar):** Estas cifras miden **recuperación determinista de evidencia a nivel de sesión** (`answer_session_ids` en top-5, 0 tokens LLM). **No** miden generación de respuestas con lector LLM ni exactitud QA juzgada por GPT-4o, y no ejercen el ciclo cognitivo L0→L3 (`vanta-memory`); no deben compararse directamente contra leaderboards QA end-to-end de terceros.

---

### 23.4 Resultados: Benchmark LOCOMO frente a Cifras Publicadas de Mem0 (arXiv:2504.19413)

> [!WARNING]
> **ESTADO: NOT MEASURED — las cifras proyectadas que ocupaban estas tablas se retiraron el 2026-11-20 (ACT-02), alineado con §23.3.**
> El dataset oficial de LoCoMo (`snap-research/LoCoMo`, CC-BY-NC) no se encuentra commiteado en el repositorio y no se ha ejecutado una corrida real sobre el corpus completo. Las celdas de VantaDB no medidas permanecen explícitamente marcadas como `NOT MEASURED` hasta que se ejecute `evals/eval_locomo.py --dataset-path ...` y se publique el artefacto verificado.

Comparativa frente a las cifras publicadas en la literatura por el equipo de Mem0
(*Mem0: Building Production-Ready AI Agents with Scalable Long-Term Memory*, arXiv:2504.19413, Tabla 1 y Tabla 2):

#### 1. Precisión y Calidad de Recuperación por Categoría

| Categoría LoCoMo | Métrica de Calidad | Mem0 (Publicado arXiv:2504.19413) | VantaDB 0.9.0 | Estado |
|---|---|---|---|---|
| **Single-Hop** | F1 / Recall@5 | F1: 38.72 · Rec@5: 0.820 | `NOT MEASURED` | Pendiente medición dataset real |
| **Multi-Hop** | F1 / Recall@5 | F1: 28.64 · Rec@5: 0.650 | `NOT MEASURED` | Pendiente medición dataset real |
| **Temporal Reasoning** | F1 / Recall@5 | F1: 24.18 · Rec@5: 0.580 | `NOT MEASURED` | Pendiente medición dataset real |
| **Open-Domain** | F1 / Recall@5 | F1: 31.45 · Rec@5: 0.710 | `NOT MEASURED` | Pendiente medición dataset real |
| **OVERALL** | F1 / Recall@5 / NDCG@5 | F1: 30.75 · Rec@5: 0.690 · NDCG: 0.650 | `NOT MEASURED` | Pendiente medición dataset real |

#### 2. Eficiencia Computacional, Latencia y Economía de Tokens

| Dimensión Operacional | Mem0 (Pipeline LLM-Extract) | VantaDB 0.9.0 (FastGate + HNSW) | Estado |
|---|---|---|---|
| **Latencia Query p50** | ~350.0 ms | `NOT MEASURED` | Pendiente medición LoCoMo real |
| **Latencia Query p95** | ~550.0 ms | `NOT MEASURED` | Pendiente medición LoCoMo real |
| **Throughput Ingesta** | 1.3 docs/s (OSS) · 0.2 (Native) | `NOT MEASURED` | Pendiente medición LoCoMo real |
| **Throughput Búsqueda** | ~2.0 - 3.0 QPS | `NOT MEASURED` | Pendiente medición LoCoMo real |
| **Consumo Tokens LLM** | ~2,400 tokens / consulta | **0 tokens** (Determinista FastGate, sin LLM en retrieval) | Propiedad arquitectónica |
| **Costo por 1,000 queries** | ~$7.20 USD (GPT-4o extraction) | **$0.00 USD** (sin llamadas LLM externas) | Propiedad arquitectónica |
| **Consumo RAM RSS Pico** | ~350 - 400 MB | `NOT MEASURED` | Pendiente medición LoCoMo real |

### 23.5 Entorno de Verificación (Regla 11)

| Campo | Valor |
|---|---|
| Fecha de Medición | 2026-11-22 (`2026-11-22T19:53:19-0400`, ablación completa 500q) |
| Sistema Operativo | Windows 11 Pro (build 26200, 64-bit) |
| Procesador (CPU) | 12th Gen Intel Core i5-1235U (10c/12t) |
| Memoria RAM Física | 31.78 GB |
| Runtime | Python 3.11 (`.venv`) · `vantadb` PyO3 release build sobre `develop` (`v0.10.0` candidate, backend `memory`) |
| Modelo de Embeddings | `fastembed` 0.8.1 · `onnxruntime` 1.29.0 · `BAAI/bge-small-en-v1.5` (384d, `157 926` vectores únicos en caché) |
| Dataset LongMemEval | `xiaowu0162/longmemeval-cleaned` (500 preguntas = 470 no-abs + 30 abs, sha256 `d6f21ea9…`) |
| Dataset LoCoMo | `snap-research/LoCoMo` (arXiv:2504.19413 / suite sintética determinista seed 42) |

---

## 24. Agent Memory Benchmark: VantaDB vs. sqlite-vec vs. LanceDB

### 24.1 Scope and reproduction

The [agent-memory harness](../../../benchmarks/agent_memory_vs_sqlite_lancedb.py)
compares embedded, in-process Python APIs on a deterministic, synthetic dialogue-shaped
workload. **All three engines run in-process**; this is not an embedded-versus-server
comparison. It does not measure an LLM, semantic extraction, embedding inference,
answer quality or crash recovery. Serial latency samples and a separate concurrent
write-failure probe are reported independently.

```bash
python benchmarks/agent_memory_vs_sqlite_lancedb.py --help
python benchmarks/agent_memory_vs_sqlite_lancedb.py --turns 2000 --seed 23 --targets vantadb sqlite-vec lancedb --output benchmarks/agent_memory_results.json
python -m unittest discover -s benchmarks -p test_agent_memory_benchmark.py -v
```

Use a release-built `vantadb-py` and `psutil`. Comparison dependencies are optional;
the measured dependency versions are recorded with each result. For example, the
comparison environment can use `sqlite-vec==0.1.9` and `lancedb==0.34.0`. Do not
silently replace an unavailable target with another engine.

`--turns` accepts 1,000–10,000 operations, default 2,000. `--targets` accepts one or
more of `vantadb`, `sqlite-vec`, and `lancedb`; `--output` defaults to
`benchmarks/agent_memory_results.json`. Missing optional imports or unsupported
optional-engine setup are reported as `skipped` with a reason, while remaining
targets continue. Query/write failures are errors, not skipped measurements.
The process exits nonzero if no target completes or a runtime error occurs.

### 24.2 Methodology

- One generated trace is serialized once and replayed byte-for-byte in a **fresh
  subprocess and temporary on-disk database per engine**. The report includes its
  SHA-256, the harness SHA-256, seed, timestamp, Python/platform information, CPU/RAM
  information, and installed engine versions.
- The initial corpus has **1,024 records across eight sessions**, with user/assistant
  roles, `session_id`, `role`, and `timestamp` metadata, plus normalized **384d fixture
  vectors**. These topic-clustered vectors are synthetic, not model-generated
  embeddings. Text contains both ordinary topic keywords and per-record identifiers.
- Each group of five measured operations performs **one write and four hybrid reads**.
  The default run therefore measures **400 writes and 1,600 reads**, ending at
  **1,424 records**. For a turn count not divisible by five, writes are rounded down;
  the report records the actual fraction instead of claiming exactly 20%.
- Reads combine vector similarity, text retrieval and `session_id` equality,
  requesting `top_k=5`. Every returned hit is checked for session isolation.
  The read immediately after each write also checks that the new record can be
  retrieved. These are functional witnesses, **not semantic recall measurements**.
- VantaDB uses its native hybrid API, with BM25 and vector results fused by the
  engine. `sqlite-vec` uses exact cosine KNN over `vec0` metadata plus SQLite FTS5
  BM25, fused in the harness with RRF (`k=60`, five candidates per branch).
  LanceDB uses a native FTS index and exact flat vector search with
  `RRFReranker(K=60)`, five candidates per branch, and prefiltering enabled.
- Initial seeding and text-index creation are excluded from latency samples.
  Timed calls include binding conversions and result materialization. Native plans
  and returned shapes differ: LanceDB materializes full rows, including vectors.
  This is an **API-level microbenchmark**, not an equal-recall ANN competition.
- Write p50/p95/p99 and hybrid-read p50/p95 use **nearest-rank percentiles of
  successful calls**, in milliseconds. Raw samples, attempted-operation counts,
  failures, and worker diagnostics are retained in JSON.
- RSS is measured after the common trace is loaded but before engine imports,
  after setup, and after the workload but before final close. It includes Python,
  the loaded trace, native dependencies and the database. The delta is not an
  isolated Rust-engine allocation or a peak-RSS measurement.
- A **separate write-only contention probe** synchronizes four threads at a barrier,
  then attempts 25 distinct-key writes per thread (100 total), using the same frozen
  additional 384d records for every engine. VantaDB/LanceDB share one client/table;
  SQLite opens one connection per thread with WAL, `synchronous=NORMAL`, and its
  normal five-second busy timeout. The report includes attempted/successful writes,
  classified lock errors, other failures and maximum simultaneous in-flight calls.
  These extra writes are **excluded from the serial 80/20 latency distributions**.
  Lifecycle failures or non-lock probe errors produce a nonzero exit status.
- SQLite explicitly uses WAL with `synchronous=NORMAL`; VantaDB and LanceDB use
  their default write-acknowledgement behavior. These boundaries are **not certified
  as durability-equivalent**. The worker clears only the ambient
  `VANTADB_BACKEND` override so VantaDB uses its default Fjall backend.
- Two opt-in knobs exist only to attribute the native differences above:
  `--sqlite-synchronous {FULL,NORMAL,OFF}` (default `NORMAL`) and
  `--vanta-candidate-k N` (pins VantaDB's per-branch candidate budget through
  `search_profile`, which routes reads through `search_batch_requests`). The
  defaults reproduce every number in §24.3; the attribution runs that use them
  are in §24.5.

### 24.3 Local measurements

The [complete measured report](../../../benchmarks/agent_memory_results.json)
records one run started at **2026-11-06 23:11:27 UTC**. Its raw latency arrays were
checked independently against all reported nearest-rank percentiles. Each engine
completed **400 writes, 1,600 hybrid reads and 400 read-your-write checks**, with
no reported operation errors. The 1,000-operation preflight is not the published run.

**Host:** Intel Core i5-1235U, 10 physical cores / 12 logical processors,
31.78 GiB OS-visible RAM, Windows build 10.0.26200, Python 3.11.9.
The environment used the release-built checkout binding `vantadb-py` 0.9.0,
`sqlite-vec` 0.1.9 with SQLite 3.45.1, and LanceDB 0.34.0.

Latency values below are **milliseconds per successful API call**, not end-to-end
agent turns. They include result materialization and exclude setup and final close.

| Engine | Write p50 | Write p95 | Write p99 | Hybrid-read p50 | Hybrid-read p95 |
|---|---:|---:|---:|---:|---:|
| VantaDB | 2.9790 | 3.6151 | 4.2376 | 7.0531 | 10.0348 |
| sqlite-vec | 0.2055 | 0.5172 | 4.7329 | 1.8336 | 3.0621 |
| LanceDB | 19.4810 | 24.2665 | 27.6306 | 28.0845 | 49.2903 |

The following **whole-worker RSS snapshots are MiB**, not engine-only allocations
or peak memory. The initial snapshot already includes Python and the common trace.
The final snapshot precedes both the contention probe and database close.

| Engine | Initial RSS | After seeding | After serial workload | Delta from initial |
|---|---:|---:|---:|---:|
| VantaDB | 64.53 | 86.38 | 164.85 | 100.32 |
| sqlite-vec | 64.58 | 77.83 | 79.22 | 14.64 |
| LanceDB | 64.46 | 160.28 | 267.95 | 203.49 |

The serial workload produced **0 classified lock errors out of 2,000 operations
per engine**, but that phase has only one caller. The separate four-thread probe
produced the following observations:

| Engine | Attempted writes | Successful writes | Lock errors | Other errors | Maximum in-flight calls |
|---|---:|---:|---:|---:|---:|
| VantaDB | 100 | 100 | 0 | 0 | 4 |
| sqlite-vec | 100 | 100 | 0 | 0 | 4 |
| LanceDB | 100 | 100 | 0 | 0 | 4 |

Probe lifecycle errors were also zero for all three engines. In-flight calls
include time spent waiting in bindings or storage; their overlap does not prove
parallel execution inside an engine. These extra writes are not included in the
latency table or its RSS snapshots.

In this run, sqlite-vec had the lowest median write latency, hybrid-read
percentiles and final worker RSS. VantaDB had lower reported latency percentiles
and worker RSS than LanceDB, but was not the lowest-latency or lowest-memory
engine overall. Its measured write p99 was below sqlite-vec's in this single run.
These results do **not** establish universal sub-2 ms VantaDB hybrid reads, a
below-25 MB Python worker, a durability ranking, or an absence of storage locks.

Reproducibility identifiers for this exact published artifact:

```text
Workload SHA-256: f39b93e37cb9832f8a5d45e11df4f77b0d36aa5f4411ea07c685596c5be13009
Harness SHA-256:  076769e1c4d6ebe3df546b7ca74f99a219d9b32b4818f60d8ba12d7f92e7de82
Report SHA-256:   abcf700ff6bcc893d1b0a8a472aa43fdfe945a35d55d149c7d73b897003a04dd
```

The report checksum identifies the published UTF-8/LF file after repository
formatting. Formatting did not change any recorded JSON values.

### 24.4 Interpretation limits

The latency workload is serial; the additional lock-error probe exercises four
writer threads in one process. A zero observed lock-error rate means only that no
classified error occurred under that topology and timeout.
**It does not demonstrate contention-free operation or multi-process write support.**
VantaDB uses Fjall rather than SQLite, but it still has its own storage locks.
Do not equate the absence of SQLite-specific locking with the absence of locking.

Do not claim a **RAM footprint below 25 MB** from an unmeasured target or from a
Rust-only baseline: this harness reports whole Python-worker RSS and its measured
delta. A claim about isolated engine memory needs a different measurement boundary.
One local pass, fixed target order, small corpus, native-plan differences and
uncontrolled OS caches limit generalization; repeat on the deployment hardware
and report variability before making production or marketing comparisons.

### 24.5 Attribution runs (FIND-672, 2026-12-20)

Two asymmetries listed in §24.2 were isolated with the opt-in knobs: the SQLite
durability setting (M1) and VantaDB's candidate budget (M4). Same frozen trace as
§24.3 (`workload_sha256 f39b93e3…`), `--turns 2000 --seed 23`, one serial worker per
run in its own subprocess and temporary on-disk database.

**Host:** Intel Core i5-1235U (10c/12t), 31.78 GiB OS-visible RAM, Windows 11,
Python 3.11.9, `vantadb-py` 0.10.0, `sqlite-vec` 0.1.9 with SQLite 3.45.1. The host
was shared with concurrent development work, so absolute percentiles drift by up
to ~3× between runs of the same arm; **only paired comparisons are used for
attribution**. Each value is the median of 3–5 runs with `[min,max]` (the `FULL`
yardstick below is a single run). LanceDB did
not run in this environment: `lancedb` 0.33.0 rejects the harness's
`create_index(config=…)` call (pre-existing API mismatch, unrelated to the knobs;
the target reports `skipped`).

```bash
python benchmarks/agent_memory_vs_sqlite_lancedb.py --turns 2000 --targets sqlite-vec --seed 23 --sqlite-synchronous NORMAL --output <tmp>.json   # also OFF, FULL
python benchmarks/agent_memory_vs_sqlite_lancedb.py --turns 2000 --targets vantadb --seed 23 --output <tmp>.json                                    # default read path
python benchmarks/agent_memory_vs_sqlite_lancedb.py --turns 2000 --targets vantadb --seed 23 --vanta-candidate-k 32 --output <tmp>.json            # also 5
```

**M1 — SQLite durability vs VantaDB write acknowledgement** (write latency, ms):

| Arm | Runs | p50 | p95 | p99 |
|---|---:|---:|---:|---:|
| SQLite WAL / `synchronous=NORMAL` | 4 | 0.5055 [0.2472, 0.5345] | 1.5498 [0.6674, 1.8984] | 8.9634 [4.8474, 11.0853] |
| SQLite WAL / `synchronous=OFF` | 3 | 0.5193 [0.3114, 0.5728] | 1.2157 [0.7733, 3.4652] | 3.0187 [1.5166, 16.0696] |
| SQLite WAL / `synchronous=FULL` (fsync-per-commit yardstick) | 1 | 1.4120 | 2.2951 | 4.4916 |
| VantaDB, default acknowledgement | 5 | 1.9330 [1.7901, 3.8935] | 3.3203 [3.1986, 7.6550] | 4.2797 [4.1666, 14.4648] |

- `OFF − NORMAL` changes write p50 by **+0.0138 ms** (median: 0.5193 − 0.5055, so
  `OFF` was *not* faster; 4 and 3 unpaired runs, inside the run-to-run spread): the
  SQLite durability setting is inside the noise and is
  worth **≈0 % of the VantaDB–SQLite write gap** (1.3–3.6 ms depending on the run).
  This is expected: in WAL mode with `NORMAL`, SQLite performs no sync during most
  transactions (the WAL is synced before a checkpoint), so `OFF` only removes
  checkpoint syncs (SQLite docs, PRAGMA synchronous).
- Every VantaDB run (min p50 1.7901) is above even the single `FULL`
  fsync-per-commit run (1.4120): aligning durability policies would not put
  VantaDB at the SQLite level.
- Code side (v0.10.0): the default is `SyncMode::Periodic` (`src/config.rs:654`),
  which fsyncs every 128 records per WAL shard (`src/wal.rs:1137-1153`), and the
  Fjall backend's `put` does not persist (its `flush()` is
  `PersistMode::SyncAll`, `src/backends/fjall_backend.rs:421,496-500`). With 400
  measured writes, only a handful pay an fsync.
- **Verdict:** write durability does not explain the write gap. The residual is
  per-`put` engine work (storage journal write, vector-index insert, text index,
  metadata) and needs CPU/off-CPU profiling (M2).

**M4 — VantaDB candidate budget** (hybrid-read latency, ms):

| Arm | Runs | p50 | p95 |
|---|---:|---:|---:|
| `search` (engine default budget, 32/branch) | 5 | 2.6518 [2.5210, 5.8826] | 4.8450 [4.3886, 11.3001] |
| `search_batch_requests`, `candidate_k=32` | 3 | 2.5690 [2.5346, 2.6665] | 4.3414 [4.3161, 4.9671] |
| `search_batch_requests`, `candidate_k=5` | 3 | 1.3086 [1.0464, 1.5983] | 2.8868 [2.3401, 3.8739] |

- `candidate_k=32` is exactly the engine default (`clamp(5×4, 32, 256)`), so the two
  batch arms differ only in the budget. The paired 32→5 delta is 1.2604 / 0.9363 /
  1.6201 ms per round (49 / 37 / 61 % of read p50): **the candidate budget is about
  half of VantaDB's hybrid-read cost at the default budget**.
- At `candidate_k=5` (equal to sqlite-vec's five per branch) VantaDB reads in
  1.31 ms, below SQLite's same-session median (5.83 ms = median of the four
  SQLite WAL/`NORMAL` runs in the M1 table above; the same-invocation canonical
  run measured 2.591 ms) and below the 1.83 ms published for SQLite in §24.3.
- The single-search path measured slower and noisier than the batch path at the
  same budget (2.65 vs 2.57 median, ranges overlapping). That is an API-surface
  difference, not a retrieval-plan difference, and is not attributed here.

**Cross-engine reproduction (same invocation, 2026-12-20):** VantaDB write 2.038
vs SQLite 0.266 ms; hybrid read 2.861 vs 2.591 ms. Published §24.3: 2.979 vs
0.2055; 7.053 vs 1.833. The **write** direction reproduces; the **read** direction
does not (VantaDB is 1.1× slower here, 3.8× slower in §24.3). The difference cannot
be separated from the binding version (0.9.0 → 0.10.0) and host load in this
environment; it is declared as not reproduced, not explained.

**What remains:** M2 (single-record `put` profile) and M3 (hybrid-read stage
breakdown) with `samply` are tracked as a `FIND` row. **Quality half:** closed as
an attribution phantom — §21 is vector-only (exact `vec0` vs flat exact scan) and
reports a digit-for-digit tie (nDCG@10 0.6451); a tokenizer delta cannot appear in
a benchmark that does not use the text arm. `beir_recall_bench.py --self-test`
passes 20/20.

---

## 25. Database Sequential-NIAH Benchmark (Causal Chain Retrieval at Scale)

The **Database Sequential-NIAH** (Sequential Needle-In-A-Haystack) benchmark measures the engine's ability to maintain and reconstruct multi-step causal reasoning chains dispersed across a large distractor corpus in persistent storage.

Unlike standard single-needle benchmarks that evaluate isolated point lookups, Sequential-NIAH evaluates whether the database can reliably recover multi-hop causal dependencies ($E_1 \to E_2 \to \dots \to E_8$) in strict chronological order from a 10,000+ conversational record haystack without context degradation.

### 25.1 Methodology and Workload Specification

The harness generates a realistic multi-agent conversational corpus and injects independent causal chains across temporal checkpoints:

1. **Haystack Generation:** 10,000 distractor records simulating multi-agent dialogue (code reviews, infrastructure changes, security alerts, and system architecture discussions) are batch-inserted via `put_batch` into an on-disk embedded database instance.
2. **Causal Needle Injection:** 5 independent causal scenarios (distributed consensus failovers, security incident mitigations, auto-scaling events, compiler optimization pipelines, and database compaction sequences) of 8 sequential facts each (40 needles total) are interleaved at controlled depths (10% to 90%) throughout the haystack. Each needle records explicit causal lineage links (`prev_step_key`, `chain_id`), **deterministic 64d unit-normalized Gaussian pseudo-embeddings** (`SHA-256` seeded via `make_deterministic_vector` + `blend_vectors` — synthetic index vectors, not neural LLM/ONNX embeddings), and strictly monotonically increasing timestamps.
3. **Retrieval Evaluation:** Sequential retrieval queries are executed against each causal link in chronological sequence using high-resolution timers (`time.perf_counter()`), evaluating:
   - **`Sequential-Recall@5`:** The fraction of chain steps retrieved within the top 5 results.
   - **`Chain Completion Rate`:** The fraction of causal chains where 100% of the 8 constituent steps are recovered in order.
   - **Latency Percentiles:** Nearest-rank p50, p95, and p99 query execution times.
   - **Zero LLM Token Ingestion:** All indexing and retrieval operations run natively on-device without external model invocations or token consumption.

**Reproduce (Regla 11):**

```bash
python evals/bench_sequential_niah.py --haystack-size 10000 --needles 8 --chains 5 --output evals/results/sequential_niah_v10.json
```

### 25.2 Measured Results (10,040 Records on Disk)

The published run below ([`evals/results/sequential_niah_v10.json`](../../../evals/results/sequential_niah_v10.json)) was executed on an Intel Core i5-1235U (10 cores, 12 threads) running Windows with Python 3.14 / `vantadb-py` 0.9.0 on local persistent storage (`search_method: "ivf"`, `vector_dims: 64`).

| Metric | Target / Gate | Measured Result | Status |
| :--- | :--- | :--- | :--- |
| **Sequential-Recall@5** | $\ge 90.0\%$ | **100.00%** (40 / 40 needles) | ✅ Certified |
| **Chain Completion Rate** | $\ge 90.0\%$ | **100.00%** (5 / 5 chains complete) | ✅ Certified |
| **Query Latency p50** | — | **0.624 ms** | ✅ Certified |
| **Query Latency p95** | $< 3.0\text{ ms}$ | **0.915 ms** | ✅ Certified |
| **Query Latency p99** | — | **1.156 ms** | ✅ Certified |
| **Ingestion Throughput** | — | **326.0 records/sec** (30.80s total) | ✅ Certified |
| **Final Disk Storage** | — | **92.92 MiB** (10,040 records + index) | ✅ Certified |
| **Memory Delta (RSS)** | — | **255.13 MiB** | ✅ Certified |
| **LLM Tokens Consumed** | Strict $0$ | **0 tokens** | ✅ Certified |

Every tested causal chain achieved 8/8 step retrieval within the Top-5 with verified chronological order:
- `chain_01_consensus` (Distributed Consensus Failover): 8/8 recalled (100%)
- `chain_02_security` (Security Incident Mitigation): 8/8 recalled (100%)
- `chain_03_autoscaling` (Autonomous Auto-Scaling): 8/8 recalled (100%)
- `chain_04_compiler` (Compiler Optimization Pipeline): 8/8 recalled (100%)
- `chain_05_storage` (Database Storage Engine Compaction): 8/8 recalled (100%)

### 25.3 Economic and Latency Contrast: Local Retrieval vs. Long-Context LLM Window Stuffing

A common alternative architecture for agent memory is "context window stuffing": appending the entire conversational history (100k to 1.5M tokens) into the prompt of a commercial long-context LLM on every turn. The table below presents an objective comparison between local VantaDB retrieval and commercial long-context LLM context stuffing for a 10,000-turn history (~1.5M tokens):

| Dimension | VantaDB Local Retrieval | Commercial LLM (Flagship Tier)<br>*(Gemini 1.5 Pro / Claude 3.5 Sonnet)* | Commercial LLM (Heavy Tier)<br>*(GPT-4o / Claude 3 Opus)* |
| :--- | :--- | :--- | :--- |
| **Cost per Single Query** | **$0.00 USD** | ~$4.52 USD *(at $3.00 / 1M tokens)* | ~$15.06 USD *(at $10.00 / 1M tokens)* |
| **Cost across 100 Agent Turns** | **$0.00 USD** | **~$451.80 USD** | **~$1,506.00 USD** |
| **Cost across 1,000 Agent Turns** | **$0.00 USD** | **~$4,518.00 USD** | **~$15,060.00 USD** |
| **Query Latency (TTFT / Retrieval)** | **0.915 ms (p95)** | ~6,000 – 12,000 ms (Prefill TTFT) | ~10,000 – 25,000 ms (Prefill TTFT) |
| **Latency Speedup** | **Baseline (>8,700x faster)** | ~8,700x slower | ~16,000x slower |
| **Data Privacy & Egress** | **100% on-device embedded** | External API network egress | External API network egress |
| **Degradation at Scale ("Lost in the Middle")** | **None** (Targeted index lookups) | Documented attention decay over 500k+ tokens | Documented attention decay over 500k+ tokens |

### 25.4 Technical Considerations

- **Synthetic Vectors vs. Real Semantic Embeddings:** Needles and queries in this stress harness share deterministic SHA-256-seeded 64d Gaussian vectors (`evals/bench_sequential_niah.py`), so `Sequential-Recall@5 = 100%` certifies **index fidelity, metadata lineage (`prev_step_key`), and storage latency**, not neural semantic comprehension (for real `bge-small-en-v1.5` multi-session recall, see **§23.3**).
- **Hardware Profile:** All figures represent local single-node execution on standard consumer/developer laptop hardware without dedicated GPU acceleration.

---

<a id="24-benches-solo-local-sin-ci-sin-baseline"></a>

## 26. Rust benches: execution class and where each one runs

> Every `benches/*.rs` binary is declared here with its class and the reason, so no bench is
> silently orphaned. **§30** catalogues the ones that run in scheduled CI; the sections that
> publish numbers for the others are **§9** (`scores_semantics`), **§22** (`encrypted_p99`,
> `wal_throughput`), **§31** (`memory_governance`), **§32** (`code_index`) and the recall–QPS
> curve below (`hnsw_recall_ef`).

**Classes (execution tier, not a cost wish):**

| Class | Meaning | Count |
|---|---|---:|
| **CI gate (smoke)** | runs in PR/push CI in Criterion test mode (single-shot, no timing assertions): `scores_semantics` (`ci-rust.yml:1023`) | **1** |
| **Nightly / Weekly (Heavy)** | timed runs only in scheduled/heavy CI (`certification.yml` weekly, `nightly.yml` daily) | **15** |
| **Manual-only (no workflow)** | no workflow runs it; executed by hand with a declared command (hardware, features, variance, or design-gate scope) | **10** |
| **Diferido (no workflow)** | outside any practical CI budget (~12 h single-threaded on 1.18M corpus): `hnsw_recall_ef` | **1** |
| **not maintained** | nobody runs it: no owner, no data, or superseded | **0** |

> **No *timed* bench runs in the fast gate.** `ci-rust.yml:1023` executes `scores_semantics` in
> Criterion test mode (`cargo test --bench scores_semantics`, no timing assertions). The PR path
> only *compiles* `canonical_p99` (`--no-run`, and only when perf sources change, `nightly.yml`);
> every timed bench job is `schedule`/`workflow_dispatch`-gated. Note: `REVIEW-UNIFICADO-2026-12-18.md`
> U-137 cited lines `:3853-3879` and "12 of 27" before this section moved and before `scores_semantics`
> was wired into `ci-rust.yml`; the actual count without any workflow is **11** (10 `manual-only` +
> 1 `diferido`).

**Measurement (the count is re-derivable, not frozen):**

```powershell
$all = Get-ChildItem benches -Filter *.rs | % BaseName
$ci  = rg -o --no-filename -- '--bench [a-z0-9_]+' .github/workflows | % { ($_ -split ' ')[1] } | Sort-Object -Unique
"$($all.Count)/$($ci.Count)"   # 27/16 → 27 benches, 16 invoked by a workflow, 11 without workflow (2026-12-26)
```

| Bench (`benches/<name>.rs`) | Class | Reason (what it measures · where it runs / why not) |
|---|---|---|
| `acorn_filtered_search` | Heavy (weekly) | ACORN predicate-filtered HNSW latency + exact brute-force Recall@10 at 1–100 % selectivity. `certification.yml`, Light benchmarks (weekly). Uses `common::gen_unit_f32` (U-140). |
| `backend_compare` | Manual-only | `StorageEngine` `put`/`get`/bulk, Fjall vs RocksDB, with real vectors attached to every node. `required-features = ["rocksdb"]` (`librocksdb-sys` + a C++ toolchain CI does not carry): manual comparison (`cargo bench --features rocksdb --bench backend_compare`). |
| `batch_existing_check` | Heavy (weekly) | Per-node existence-probe cost in `batch_insert` (`fresh`, `overwrite`, `skip_existing_check`). `certification.yml` (weekly). |
| `batch_txn_overhead` | Manual-only | Implicit WAL-transaction overhead (`Begin → Prepare → Commit`) in multi-chunk `batch_insert` on Fjall (`SyncMode::Never`, [ADR-0061](../../dev/architecture/adr/ADR-0061-implicit-batch-transactions.md)). Measured 2026-11-21: `n=3000` pre-T54 `112.9 ms` vs post `113.1`/`110.5 ms` (`p=0.92`, 0 % regression, gate `<10 %` PASS); `n=1000` `27.8 ms` vs `37.0–42.8 ms` (`p=0.11`, `tempdir`/Fjall variance on Windows). No CI baseline. |
| `bench_concurrent` | Heavy (weekly) | Read-only and 1-writer / T-readers (`T ∈ {1,4,8,16}`) throughput + per-thread p50/p99 over 10K × 128d. `certification.yml` (weekly). Uses `common::gen_f32` (U-140). |
| `canonical_p99` | Heavy (daily + weekly) | Canonical Regla 9 baseline: 100k GloVe-100d insert + 1,000 held-out queries (p50/p95/p99 + recall@10). `train.f32` = 40 MB; estimated ~150–300 MB peak RAM (≥ 2 GB free recommended; legacy 100k × 1536d was 614.4 MB raw/copy). `certification.yml` (weekly) + `nightly.yml` (daily); on PRs only the `--no-run` compile gate. |
| `code_index` | Manual-only | Indexer over a deterministic 100-file synthetic tree (50 Rust / 25 TS / 25 Python): 36.28 s first pass, 149.7 ms re-index. Published in **§32** (measured 2026-12-10); candidate for `nightly.yml` if `vantadb-code` hot path changes (`FIND-1169` handoff). |
| `crash_recovery` | Manual-only | `open_with_config` latency + WAL replay after a clean close (`100`..`100k` vector-less nodes). Warm page cache; it does not measure `kill -9` or the undo pass ⇒ not a durability gate. |
| `encrypted_p99` | Manual-only | Real `StorageEngine` + AEAD read path (**§22**). Needs **two builds** (plaintext and `--features encryption`) and ~15–20 min per invocation at 25k; the 3+3 protocol is hours, and two simultaneous compiles exhaust the pagefile. |
| `high_density` | Heavy (weekly) | 250K (CI) / 1M (local) × 768d k-NN search + 50K monotonic bulk mutations. `certification.yml`, own job (weekly, 360 min timeout). |
| `hnsw_delete` | Manual-only | Cost of deleting K=1,000 nodes from a built HNSW (N=10k/50k, `FIND-1040`). Measures the inherent `CPIndex::remove_node` path (rebuild, tests), not the engine path ⇒ no CI gate value. |
| `hnsw_pure` | Heavy (weekly) | Raw `CPIndex` 10K build + 100-query search on GloVe-100. `certification.yml` (weekly); critcmp A/B only by `workflow_dispatch`. |
| `hnsw_recall_ef` | Diferido | Recall–QPS curve on glove-100-ann 1.18M × 100d with 10k held-out queries (curve below). ~12 h with `-j 1`: outside any CI budget. |
| `hybrid_queries` | Heavy (weekly) | Filtered BM25, vector and hybrid RRF latency + untimed `text-only` and `hybrid_rrf` (synthetic vector leg) recall on a 1,000-doc BEIR SciFact subset (`corpus.jsonl` caps at 5,183 docs total, 339 qrels; ≥10k requires another corpus). `certification.yml` (weekly). |
| `incremental_bench` | Heavy (weekly) | Batch-insert latency across `InsertMode::{Rebuild, Auto, Incremental}` (`10..2,000` × 768d). `certification.yml` (weekly). Uses `common::gen_f32` (U-140). |
| `ingestion_concurrent` | Heavy (weekly) | Producers × consumers matrix, group-commit A/Bs and lock-hold attribution. `certification.yml` (weekly, `--features async-ingestion`; without the flag cargo silently SKIPS it). |
| `ivf_bench` | Heavy (weekly) | IVF `nlist × nprobe` recall/QPS baseline. `certification.yml` (weekly). Uses `common::gen_unit_f32` (U-140). |
| `memory_budget` | Heavy (weekly) | `rss_threshold` calibration at `lite` scale. `certification.yml` (weekly, `MEMORY_BUDGET_SCALE=lite`). |
| `memory_governance` | Manual-only | Per-operation cost of memory governance (`put` plain/governed/certified, batch, quarantine; **§31**, measured 2026-12-08). Candidate for test-mode smoke or `nightly.yml` (`FIND-1169` handoff). |
| `param_sweep` | Heavy (daily) | HNSW `M × ef_construction × ef_search` Recall@10–QPS grid over `sift-128`. `nightly.yml` (daily; datasets provisioned). Skips cleanly with actionable instructions when `sift-128` is missing locally (U-144). |
| `purge_expired` | Manual-only | `Embedded::purge_expired()` over the `__vanta_expires_at_ms` scalar index (4K × 128d). The 1 ms TTL is wall-clock sensitive ⇒ a timed CI gate would be flaky. Candidate for test-mode smoke (`FIND-1169` handoff). |
| `scores_semantics` | CI gate (smoke) | `f32` micro-helpers, O(1) (`rrf_contribution`, cosine conversions; **§9**). Runs in `ci-rust.yml:1023` via `cargo test --bench scores_semantics` (test mode, no timing assertions; avoids ~2–15 ns/op jitter). |
| `sparse_hot_path` | Manual-only | Sparse hot-path decomposition (inverted index, full vs partial sort, serde, codec). Four concerns with different denominators: a local design gate, not a CI threshold. |
| `stress_test` | Heavy (weekly) | 100K (`1M` with `STRESS_LEVEL=ULTRA`) read-only point-lookup (1,024 Zipf-like keys, post-`FIND-666`) & Bloom-filter negative-lookup micro-bench; **no concurrent writes** (mixed R/W lives in `bench_concurrent`). `certification.yml` (weekly). |
| `tokenizer_bench` | Heavy (weekly) | Tantivy stemming/folding/Unicode & `batch_analyzer` reuse throughput. `certification.yml` (weekly, `--features advanced-tokenizer`). |
| `vfile_search` | Manual-only | `search_nearest` in 3 arms (in-memory, `mmap` VantaFile, BFS-compacted) plus `traverse_graph_bfs_10k` BFS micro-bench (U-142). Local page-locality validation, host page-cache dependent. Uses `common::gen_unit_f32` (U-140). |
| `wal_throughput` | Heavy (weekly) | `WalWriter` ops/s + p50/p95/p99 across 3 `SyncMode`s × 4 batch sizes; partial series in **§22.3.3**. `certification.yml` (weekly). |

**Handoffs & deuda abierta (FIND-1167, sin tocar `.github/workflows/**`, `.gitignore`, `Cargo.toml` ni `src/`):**
- **Workflows (`FIND-1169`):** no se editó `.github/workflows/**`. Candidatos a considerar si se amplía cobertura CI: `memory_governance` y `purge_expired` en test-mode smoke (patrón `scores_semantics` en `ci-rust.yml:1023`), y `code_index` en `nightly.yml` si cambia el hot path de `vantadb-code`.
- **Política de datasets BEIR / north-star (`FIND-1172`, U-148):** `.gitignore:70` ignora `/data/*` (en disco local: `beir-scifact` 7.94 MB, `glove-100` 38.6 MB, `glove-100-ann` 456.05 MB, `glove-300` 11.69 MB, `sift-128` 5 MB, `sift-1m` 49.39 MB, `cache` 966.41 MB); `:159` ignora `benchmarks/beir_recall_report*.json` y `:160` ignora `benchmarks/datasets/` (`:161` es `evals/memory_bench_report.json`). Recomendación: mantener los corpus crudos fuera de git vía `scripts/download_ground_truth.py` y, si se requiere CI sin red, versionar solo un fixture determinista `<1 MB` con manifiesto SHA-256.
- **Graph traversal (U-142):** `vfile_search` ya cronometra `traverse_graph` (BFS HNSW en `src/storage/archive.rs:418`). Un micro-bench dedicado `benches/graph_traversal.rs` para `GraphTraverser::{bfs_traverse, dfs_traverse}` (`src/graph.rs:73,246`) queda pendiente de registrar `[[bench]]` en `Cargo.toml`.
- **Tests/benches propuestos (U-149):** `sdk_score_parity` (paridad de scores entre SDKs Rust/Python/TS/WASM) y `hybrid_fusion_quality` (calidad de fusión RRF con embeddings reales, distinto al chequeo de plumbing sintético de `hybrid_queries`) no existen aún en `benches/` ni `tests/`; quedan registrados como deuda de seguimiento.

### Curva recall-QPS full-corpus (`hnsw_recall_ef`, glove-100-ann 1.18M)

Measured 2026-10-30 (Windows dev, `-j 1`, ~12h): 1.183.514 vectores × 100d,
10.000 queries held-out, ground truth exacta del dataset, build 5108.8 s
(`ef_construction=100`, m=16). Machine-readable:
`metricas/benchmarks/recall_ef_curve.json`.

| ef_search | Recall@10 | p50 (µs) | p99 (µs) | Mean (µs) | QPS |
|---|---|---|---|---|---|
| 10 | 0.2800 | 331.1 | 670.5 | 353.8 | 2826 |
| 20 | 0.3490 | 532.3 | 1197.3 | 579.8 | 1725 |
| 50 | 0.4547 | 1067.6 | 2335.1 | 1161.8 | 861 |
| 100 | 0.5446 | 1994.1 | 4211.5 | 2169.1 | 461 |
| 200 | 0.6336 | 3793.0 | 7518.0 | 4051.2 | 247 |
| 400 | 0.7107 | 7051.5 | 12600.2 | 7384.8 | 135 |

> Reproduce (Regla 11, solo-local por coste — no correr junto a otras cargas):
> `RECALL_DATASET=glove-100-ann RECALL_N=1183514 RECALL_NQ=10000 cargo bench -p vantadb --bench hnsw_recall_ef -j 1`.
> **Caveat de configuración:** esta curva fija `m=16, ef_construction=100` (perfil ligero de construcción), por lo que el techo de `Recall@10` a escala 1.18M (`0.5446` @ `ef=100`, `0.7107` @ `ef=400`) es inferior al alcanzable con `m=32, ef_construction=200..400` (`HighRecall`). No extrapolar como techo algorítmico de HNSW en VantaDB.

---

## 27. Multi-Session Soak Test & Certified Deletion Verification (1,000 Turns — PRD-04)

> **Source of truth:** [`evals/soak_test.py`](../../../evals/soak_test.py) and committed artifact [`evals/results/soak_test_1000t.json`](../../../evals/results/soak_test_1000t.json) (`seed=42`, 5 concurrent logical sessions, 384d deterministic pseudo-embeddings on persistent storage, Windows 11 AMD64, Python 3.14.7, `vantadb` 0.9.0).

```bash
python evals/soak_test.py --turns 1000 --output evals/results/soak_test_1000t.json
```

Interleaves `1,000` episodic writes, `1,000` filtered hybrid searches (`exclude_superseded=True`), `48` supersession chains (every 20 turns), and `10` cryptographic `forget(mode="certified")` purges (every 100 turns), probing cross-session, superseded, and purged-key leakage on every turn:

| Metric | Aggregate / Turn 100 → Turn 1,000 | Reading |
| :--- | :--- | :--- |
| **Context leakage incidents** | **0 / 1,000** (`0.0%` cross-session, superseded, or purged hits) | ✅ Zero-leakage invariant held |
| **Certified forgets verified** | **10 / 10** cryptographic receipts verified | ✅ Passed |
| **Write latency (overall)** | p50 **9.57 ms** · p95 **38.90 ms** · p99 **66.27 ms** | Turn 100 p50 `4.95 ms` → Turn 1,000 p50 `13.18 ms` |
| **Hybrid search latency (overall)** | p50 **27.72 ms** · p95 **108.94 ms** · p99 **168.25 ms** | ⚠️ Linear drift: Turn 100 p50 `0.91 ms` → Turn 1,000 p50 `63.59 ms` (p95 `166.43 ms`) |
| **Process RSS & Disk** | RSS `36.82 MiB` → **`126.53 MiB`** (`+89.71 MiB`) · Disk `71.71 MiB` | Tracked for incremental tombstone/segment compaction |

### 27.1 Drift attribution (2026-11-27): **it is the corpus, not the tombstones** — `FIND-669` → `FIND-906`

> **Source of truth:** [`evals/soak_test.py`](../../../evals/soak_test.py) `--variant` and
> [`evals/search_scaling_probe.py`](../../../evals/search_scaling_probe.py); artifacts
> `evals/results/soak_1000t_{baseline,no-supersede,no-forget,full}.json`,
> `evals/results/soak_10000t_full.json`, `evals/results/search_scaling_probe.json`.

The drift above was attributed to tombstones/supersession chains. It is not: **four
variants of the same workload**, one mechanism off each, 1,000 turns each in its own run
(`python evals/soak_test.py --turns 1000 --variant <v> --max-slope-factor 3.0`):

| Variant | Mechanisms active | p50 first→last checkpoint | Factor | Live keys | superseded | purges |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `baseline` | put | 0.383 → 27.457 ms | **71.69×** | 100 → 1 000 | **0** | **0** |
| `no-supersede` | put + forget | 0.500 → 24.706 ms | **49.41×** | 100 → 1 000 | 0 | 10 |
| `no-forget` | put + supersede | 0.832 → 23.474 ms | **28.21×** | 105 → 1 050 | 48 | 0 |
| `full` | put + supersede + forget | 0.542 → 20.886 ms | **38.54×** | 105 → 1 050 | 48 | 10 |

The variant with **zero tombstones, zero chains and zero rewrites** (`baseline`:
`superseded = 0`, `purges = 0`) drifts **more** than the complete one (71.69× vs 38.54×).
58 events in 1,000 turns cannot produce a sustained slope.

The fixed-size probe separates the two things the soak mixes (a fresh database per N,
exactly N keys, 100 identical searches, median of 3):

| n_keys | p50 (ms) | p95 (ms) | p99 (ms) | µs/key |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 3.099 | 3.540 | 3.892 | 30.989 |
| 250 | 9.697 | 12.500 | 15.718 | 38.789 |
| 500 | 25.460 | 31.000 | 35.690 | 50.921 |
| 1 000 | 59.447 | 68.411 | 71.268 | 59.447 |
| 2 000 | 85.096 | 117.179 | 127.484 | 42.548 |

**Growth exponent (log–log slope of p50 vs n_keys): `1.148`**; `µs/key` ×1.373 over a
corpus 20× larger. The search is **linear in the corpus** — the soak gains one key per
turn, so the "drift" is the search space growing, not an accumulation inside the engine.
`flat_threshold: Some(10_000)` (`HnswConfig`) makes the index do a **flat scan** below
10 000 nodes, and no run above goes past it.

Re-measured on 2026-11-28 with the binding rebuilt from `HEAD` (`c73e5787b`) on a machine
carrying another lane's full test suite (5 `cargo`/`rustc`): exponent **1.393** (`µs/key`
×3.08), with the run's own p99 reaching 1 413 ms against a 267 ms p50. The two runs bracket
**1.15–1.39** — both far from the quadratic 2.0, and the invariant that survives both is the
one that matters: the cost **follows the corpus**, per-key cost stays the same order.

Cross-check at the scale the row asked for (`--turns 10000 --variant full`, a real ~2 h
run, artifact `soak_10000t_full.json`): p50 0.455 → 163.131 ms (**factor 358.53**, gate
`--max-slope-factor 3.0` **FAILED**, exit 1) while the corpus grew **100×** (105 → 10 500
keys) and `µs/key` only **×3.586** ⇒ implicit exponent **1.277**, far from the quadratic
2.0. Measured and **not attributed**: RSS **371.04 MiB (delta +334.44 MiB)** for 10 500
64d vectors (**2.7 MiB** raw) — ~124× the vector volume, which neither the corpus nor the
tombstones explain.

**Why pruning is not the fix:** there are no tombstones to prune. The work that remains is
`src/index/**` (the flat-scan threshold, and whether the drift gate is defined on absolute
p50 or on `µs/key`) and is tracked as **`FIND-906`**.

---

## 28. WASM Comparative & Lock-Free `SharedArrayBuffer` Multi-Worker Benchmarks

### 28.1 Embedded WASM Engine Comparison (`benchmarks/wasm_bench.mjs` — MCP-03)

Measured `2026-10-30` (`node benchmarks/wasm_bench.mjs`, `seed=42`, Node `v26.8.1` on Windows x86_64, `1,000` vectors × `128d`, `100` queries, `top_k=10`, exact brute-force ground truth; companion notes in [`benchmarks/WASM_BENCHMARK_REPORT.md`](../../../benchmarks/WASM_BENCHMARK_REPORT.md)):

| Engine | Ingest (ms) | Search p50 (ms) | Search p95 (ms) | Search p99 (ms) | QPS | Recall@10 | Bundle (`.wasm` gzip) |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **VantaDB WASM** (incremental HNSW, no rebuild) | 1,154.0 | 1.720 | 2.386 | 2.081 | 581 | **1.000** | 728 KB (~739 KB total, [README](../../../vantadb/wasm/README.md)) |
| EdgeVec | 396.5 | 0.209 | 0.608 | 0.850 | 3,782 | 0.597 | ~100 KB |
| minimemory (`flat` exact scan) | 5.7 | 0.247 | 0.534 | 3.622 | 2,963 | 1.000 | ~200 KB |

> **Caveats:** `wasm_bench.mjs` inserts VantaDB records via per-item `put()` + `Array.from()` (penalizing ingest vs batch APIs; for `putBatch` numbers see **§15/§16**), and `minimemory` runs in exact `flat` mode (`Recall@10 = 1.0` by construction). Browser persistence overhead (`IndexedDB` / `OPFS`) is not measured in Node V8.

### 28.2 Lock-Free `SharedArrayBuffer` Multi-Worker Scaling (`benchmarks/wasm_threads_bench.mjs`)

Artefact: [`benchmarks/wasm_threads_results_400k.json`](../../../benchmarks/wasm_threads_results_400k.json) (`2026-10-06`, Node `v26.8.1`, `win32-x64`, 12 logical cores, `400,000` vectors × `128d`, chunk `256`, `seed=42`, median of 5 repeats over a single shared `WebAssembly.Memory` with atomic chunk-cursor stealing):

| Workers | Wall Median (ms) | Compute (ms) | Speedup vs 1w | Throughput (vectors/s) | Max Abs Error vs f64 |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 45.44 | 45.07 | 1.00x | 8,803,631 | `3.93e-8` |
| 2 | 28.39 | 28.13 | 1.60x | 14,088,079 | `3.93e-8` |
| 4 | 15.29 | 15.05 | 2.97x | 26,155,073 | `3.93e-8` |
| 8 | 9.35 | 9.09 | 4.86x | 42,781,664 | `3.93e-8` |
| 12 | **8.91** | **8.74** | **5.10x** (5.16x compute) | **44,883,303** | `3.93e-8` |

---

## 29. Native `GraphRAG` Example & Axum HTTP Server Benchmark Harnesses

- **Native `GraphRAG` Pipeline (`benchmarks/graphrag_bench.rs`, `cargo run --release -p vantadb --example graphrag_bench`):** Measures node+edge indexing, `GraphRagPipeline` query latency (`hops=0` RAG baseline vs `hops=1..3`), and whitespace context-token delta on deterministic 32d synthetic clusters (no LLM). Historical `2026-08-05` runs (detailed in [`docs/user/blog/graphrag-benchmark.md`](../blog/graphrag-benchmark.md)) measured `17.2 nodes/s` indexing at `3,000` nodes (`174.3 s`) and `p50 = 1.418 ms` (`hops=2`) vs `0.866 ms` (`hops=0`) at `100` nodes (`token_reduction = -649%` because 2-hop expansion on a dense 100-node graph reaches `82.5` nodes). The `3,000`-node query stack overflow was fixed in the engine on `2026-10-29`; productive-scale re-measurement on real multi-hop corpora remains scheduled.
- **HTTP Server Loopback Benchmarks (`vantadb-server/tests/benchmarks.rs`, executed weekly in `.github/workflows/certification.yml`):** Exercises a live Axum server on `127.0.0.1` across 5 integration scenarios: serial `POST /api/v2/query` (`INSERT`, 1,000 requests with p50/p95/p99 printout), concurrent `POST /api/v2/query` (`32 tasks × 32 requests`), concurrent `GET /health` (`64 × 50`), serial `GET /health` (`2,000` requests), and `Authorization: Bearer` authenticated query overhead (`500` requests). Curated percentile tables under concurrent load + TLS remain pending dedicated publication.

---

## 30. Complete Registry of CI Criterion Benches, Certification Suites & Agent Evals

Every remaining benchmark and certification binary in the repository is cataloged below so no executable exists outside `BENCHMARKS.md`:

| Target / File | Category & Workflow | What It Validates / Current Status |
| :--- | :--- | :--- |
| `hnsw_pure` (`benches/hnsw_pure.rs`) | Criterion (`certification.yml` weekly + PR A/B) | Raw `CPIndex` 10K build + 100-query search on GloVe-100 (baseline: `criterion_baseline.json`) |
| `param_sweep` (`benches/param_sweep.rs`) | Criterion (`nightly.yml`) | HNSW `M × ef_construction × ef_search` Recall@10–QPS grid over `sift-128` (requires `scripts/download_ground_truth.py`) |
| `hybrid_queries` (`benches/hybrid_queries.rs`) | Criterion (`certification.yml` weekly) | Filtered BM25, vector, and hybrid RRF latency + untimed `text-only` and `hybrid_rrf` (synthetic vector leg) recall on 1,000-doc BEIR SciFact subset (5,183 docs max in corpus) |
| `stress_test` (`benches/stress_test.rs`) | Criterion (`certification.yml` weekly) | 100K-node (`1M` with `STRESS_LEVEL=ULTRA`) read-only point-lookup (1,024 Zipf-like keys, post-`FIND-666`) & Bloom-filter negative-lookup micro-bench (no concurrent writes) |
| `bench_concurrent` (`benches/bench_concurrent.rs`) | Custom Criterion (`certification.yml` weekly) | Read-only and `1-writer / T-readers` (`T ∈ {1,4,8,16}`) throughput & per-thread p50/p99 over 10K × 128d `StorageEngine` |
| `incremental_bench` (`benches/incremental_bench.rs`) | Criterion (`certification.yml` weekly) | Batch insert latency across `InsertMode::{Rebuild, Auto, Incremental}` (`10..2,000` × 768d) |
| `tokenizer_bench` (`benches/tokenizer_bench.rs`) | Criterion (`certification.yml` weekly, `advanced-tokenizer`) | Tantivy stemming/folding/Unicode & `batch_analyzer` reuse throughput |
| `wal_throughput` (`benches/wal_throughput.rs`) | Criterion (`certification.yml` weekly; partial series in **§22.3.3**) | `WalWriter` ops/s & p50/p95/p99 across 3 `SyncMode`s × 4 batch sizes + realistic 100d vector cell + FIND-189 chain on/off A/B and hasher-update micro-A/B (`-- wal_chain`) |
| `batch_existing_check` (`benches/batch_existing_check.rs`) | Criterion (`certification.yml` weekly) | Per-node existence-probe cost in `batch_insert` (`fresh`, `overwrite`, `skip_existing_check`, `100..10K` × 768d in-memory) |
| `acorn_filtered_search` (`benches/acorn_filtered_search.rs`) | Criterion (`certification.yml` weekly) | ACORN predicate-filtered HNSW latency & exact brute-force Recall@10 across `1%, 5%, 10%, 50%, 100%` selectivities |
| `high_density` (`benches/high_density.rs`) | Criterion (`certification.yml` weekly) | 250K (CI) / 1M (local) × 768d k-NN search + 50K monotonic bulk-mutation stress |
| `hnsw_recall_certification` (`tests/certification/hnsw_recall.rs`) | Heavy test (`nightly.yml` + `certification.yml`) | Deterministic exact-kNN Recall@10 gate (`>= 0.90`) on 5K × 64d synthetic vectors |
| `hnsw_validation` (`tests/certification/hnsw_validation.rs`) | Heavy test (`nightly.yml` + `certification.yml`) | Multi-scale HNSW invariants (1K/10K/50K recall gates, 768d, zero-vector rejection, graph link bounds) |
| `glove_dimension_scale` (`tests/certification/glove_dimension_scale.rs`) | Heavy test source (pending `Cargo.toml` `[[test]]` wiring) | Dimensional scaling Recall@10 gates on real GloVe 100d (`>= 0.93`) and 300d (`>= 0.85`) |
| `hardware_profiles` (`tests/certification/hardware_profiles.rs`) | Heavy test (`certification.yml` weekly) | `HardwareCapabilities` SIMD detection, scalar cosine fallback parity, and sustained RSS-drift guard |
| `hybrid_retrieval_quality` & `hybrid_ranking_metrics` (`tests/certification/`) | Heavy tests (`certification.yml` weekly) | Deterministic functional assertions for BM25/vector/phrase/namespace isolation + `nDCG@10`/`MRR`/`Recall@10` sanity checks |
| `benchmark_internal` & `benchmark_datasets` (`tests/`) | Heavy tests (`certification.yml` weekly) | 10K internal rebuild/search smoke (JSON report to `metricas/benchmark_internal_report.json`) and GloVe-100 dataset loader + HNSW self-recall@10 gate (`TBH-01`) |
| `snapshot_certification` (`tests/core/snapshot_certification.rs`) | Mandatory CI (`snapshot-certification.yml`, [CI_POLICY.md](../../dev/operations/CI_POLICY.md)) | ~50 durability/correctness tests across plain, AES-256-GCM encrypted, and RocksDB snapshots with failpoints (`< 5s` hardlink guard) |
| `evals/agent/run_eval.py` (`evals/agent/golden_cases.json`) | PR & Nightly CI (`nightly.yml` `agent-eval`) | Deterministic zero-LLM format, citation (`file:line`), and URL-resolution gate for internal review/research agent outputs |

## 31. Memory governance (proof-of-write)

`benches/memory_governance.rs` (`FIND-972`, plan proof-of-write T8), medido 2026-12-08 con
`cargo bench -p vantadb --bench memory_governance`. 1 000 registros por caso, 10 muestras (piso
de criterion 0.8.2), mediana + p95/p99 de la latencia por operación; entorno Windows, build
release del bench.

| Caso | Qué mide | p50 | p95 | p99 |
|---|---|---|---|---|
| `engine_insert_raw` | engine crudo, sin gobernanza (1 000 inserts) | 3,62 ms | 4,77 ms | 6,51 ms |
| `put_plain` | `put` con `strict=false`, audit best-effort | 0,997 ms | 1,53 ms | 1,85 ms |
| `put_governed` | `put` con `strict=true`, audit required | 1,03 ms | 1,50 ms | 1,99 ms |
| `put_certified` | `put` + sha256 + recibo | 1,18 ms | 1,99 ms | 2,99 ms |
| `put_batch_1000` | lote gobernado de 1 000 (por registro) | 1,04 ms | — | — |
| `put_instruction_quarantined` | camino `policy_match` | 1,06 ms | 1,76 ms | 2,40 ms |

**Lectura:** la gobernanza no añade coste medible (`put_plain` ≈ `put_governed`); el recibo
certificado paga el sha256. `engine_insert_raw` es otro camino (no paga gobernanza: es el
perímetro) y no es comparable 1:1 con `put`.

**Notas de fidelidad:** `SAMPLE_SIZE` es 10 (piso de criterion 0.8.2; la spec decía 5
repeticiones); `put_plain` aproxima «audit off» con `BestEffort` + `strict=false` porque
`MemoryGovernanceAudit` no tiene variante `Off`; el conteo de trabajo usa
`IndexReader::total_nodes()` como proxy de frames WAL (`total_records_written` es `pub(crate)`).

## 32. Code indexer (`vantadb-code`)

`benches/code_index.rs` (`FIND-1080`), medido 2026-12-10 con
`cargo bench -p vantadb --bench code_index`. Árbol sintético determinista: 100 archivos
(50 Rust, 25 TS, 25 Python), 8 definiciones por archivo, generado por el propio bench
(no `src/sdk`: el repo cambia y rompería la reproducibilidad). Entorno Windows x86_64,
build release del bench, 10 muestras de criterion y 5 repeticiones manuales.

| Caso | Qué mide | Mediana | p95 | p99 |
|---|---|---|---|---|
| `first_pass_100_files` | indexar 100 archivos en un namespace vacío | 36,28 s (criterion: 35,0-37,5 s) | 40,70 s | 40,70 s |
| `reindex_unchanged_100_files` | segunda pasada sin cambios (skip por hash) | 149,7 ms (criterion: 139-163 ms) | 106,7 ms | 106,7 ms |

**Lectura:** el re-indexado incremental es ~240× más barato que el primer pase, y el
primer pase está dominado por las escrituras (una por archivo/símbolo, gobernadas por
el motor). Estos números son la línea base: cualquier optimización futura se compara
contra ellos, y el perfilado de la escritura es el primer candidato (`FIND-1039`).

## 33. Node napi-rs `Float32Array` bulk copy vs `number[]` (`EGO-13`)

`vantadb/native/bench/bench-typed-vectors.mjs` (medido 2026-12-27 con
`node --expose-gc vantadb/native/bench/bench-typed-vectors.mjs --dim <D> --rounds 3`):
mismo binario, mismos payloads, buffers `Float32Array` preconstruidos fuera del loop
cronometrado y 3 rondas alternadas (`plain→typed` / `typed→plain`) para eliminar sesgo
de orden. `2000` records (batch `100`), `300` searches, Windows x86_64.

| Dimensión | Operación | `number[]` p50 | `Float32Array` p50 | Delta p50 | Pico heap `number[]` → `Float32Array` (KB) |
|---:|---|---:|---:|---:|---:|
| **384d** | `put_batch` | `166.69 ms` | `158.45 ms` | **-4.9%** | `13619.43 → 6720.77` (**-50.7%**) |
| **384d** | `search` | `1.18 ms` | `1.12 ms` | **-5.1%** | `13186.02 → 6663.18` (**-49.5%**) |
| **1536d** | `put_batch` | `344.76 ms` | `323.11 ms` | **-6.3%** | `29991.67 → 28614.45` (-4.6%) |
| **1536d** | `search` | `3.81 ms` | `3.66 ms` | **-3.9%** | `26491.56 → 26716.33` (+0.8%) |

**Techo arquitectónico (`bulk copy`, no zero-copy):** el binding ejecuta un único
`slice.to_vec()` (`memcpy`) en `vantadb/native/src/lib.rs` porque el motor consume
`Vec<f32>` owned y las operaciones async cruzan `spawn_blocking` (`'static + Send`;
`napi = "3"` no transfiere ownership del `ArrayBuffer`). `external` delta medido: `0 KB`
en ambos modos. `#[napi(object)]` se mantiene diferido (breaking sobre 89 tests sin
eliminar la copia). Python ya usa el buffer protocol (`PyBuffer`).
