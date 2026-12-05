# VantaDB Benchmark Suite

Reproducible performance benchmarks for the VantaDB Python SDK (`vantadb`).

## Quick start (standalone, public path)

No Rust toolchain required — `vantadb` is installed from PyPI.

```bash
python -m venv .venv-bench
# Windows: .venv-bench/Scripts/activate   |   Linux/macOS: source .venv-bench/bin/activate

pip install -r benchmarks/requirements.txt

# Local benchmark (BENCH-01): ingestion + BM25 + HNSW + hybrid RRF on synthetic data
python benchmarks/vantadb_local_bench.py --size 10000 --queries 1000 --output report.json
```

The script exports a JSON report with `meta` (`argv`, `seed`, `params`, `environment`) plus
`insert` / `rebuild` / `query_text` / `query_vector` / `query_hybrid` keys. For a quick sanity
check use small values (`--size 1000 --queries 50`).

## Reproducibility and environment (BENCH-01)

`vantadb_local_bench.py` needs **no dataset file**: the corpus is synthetic and generated
in-process, so there is nothing to download and nothing to miss. The only requirement is the
`vantadb` wheel; when it is absent the script exits 1 with install instructions
(`pip install vantadb-py`, or `maturin develop` for a source tree).

Exact command (Windows venv shown; use `python` on Linux/macOS):

```powershell
python benchmarks/vantadb_local_bench.py --size 10000 --dim 128 --queries 1000 --output metricas/benchmarks/vanta_benchmark_report.json
```

| Reproducible | Not reproducible |
| :--- | :--- |
| Corpus (vectors + payloads): `--seed` (default `42`) drives `random`, so the same seed yields the same dataset. | Wall-clock latencies and the throughput derived from them. Compare order of magnitude, never run-to-run deltas. |
| Report schema, record counts, parameter echo. | Absolute numbers across machines or `vantadb-py` versions. |

The report carries the run inside itself, so a saved JSON is citable under Regla 11 without
asking the author how it was produced:

```json
"meta": {
  "schema_version": 2, "generated_at": "<UTC ISO-8601>", "argv": ["…"], "seed": 42,
  "params": {"size": 10000, "dim": 128, "top_k": 10, "queries": 1000},
  "environment": {"python": "3.11.9", "vantadb_py": "0.9.0", "platform": "…",
                  "machine": "AMD64", "cpu_count": 12}
}
```

`dev-tools/gen_metrics_dashboard.py` reads the same file by key and ignores `meta`.
`argv` is recorded verbatim, so the report may contain local paths — the file is
machine-local (gitignored), not a commit candidate.

> [!NOTE]
> `BENCHMARKS.md` §2 (2026-09-30 run) notes the corpus is *unseeded*. That was measured
> before `--seed` existed: the script at `dda3d221` has no seed flag. At `HEAD` the corpus
> is seeded, so a re-run today is reproducible in its dataset even though §2's note still
> describes the older revision.

Failure modes are explicit and exit non-zero — no raw traceback:

| Situation | Message | Exit |
| :--- | :--- | :--- |
| `vantadb` import fails | install hint (`pip install vantadb-py` / `maturin develop`) | 1 |
| `--db-path` is an existing file | names the path, asks for a directory | 2 |
| `--db-path` held open by another process | names the path, suggests closing it or a fresh path | 2 |
| index rebuild reports `success: false` | prints the `rebuild_index` report | 1 |

The JSON is machine-local: it lands wherever `--output` points, and
`metricas/benchmarks/` is gitignored. The published record lives in
[`docs/user/operations/BENCHMARKS.md` §2](../docs/user/operations/BENCHMARKS.md) with the
environment of that specific run.

## Competitive benchmark (VantaDB vs LanceDB vs ChromaDB vs Qdrant)

`competitive_bench.py` requires the extra dependencies already included in
`benchmarks/requirements.txt` (`numpy`, `h5py`, `lancedb`, `chromadb`,
`qdrant-client`, `psutil`, `tabulate`). It auto-downloads the
`glove-100-angular` / `sift-128-euclidean` datasets from ann-benchmarks on
first run (large, ~1 GB). Every engine runs **embedded/local** (no docker, no
server) on the same process/CPU/RAM, so the comparison is direct.

```bash
python benchmarks/competitive_bench.py --dataset glove-100-angular --size 10000 --queries 100
```

The Ingest column measures only the `put_batch_raw` calls + `flush` (client init
and payload preparation are excluded), and `--batch-size` is clamped below the
engine's 1000-node incremental threshold — no hidden HNSW rebuild can run inside
the Ingest timer (BENCH-01; see the script header for the full methodology).

> [!NOTE]
> Dataset downloads are slow. The default dataset for quick local runs is
> synthetic; pass `--dataset` to opt into real ann-benchmarks data.

> [!IMPORTANT]
> **Honesty contract.** This harness produces an *honest* table, not a
> marketing one. The measured results (including runs where VantaDB is **not**
> the winner) live in [`docs/user/operations/BENCHMARKS.md`](../docs/user/operations/BENCHMARKS.md)
> (§7 for the real `glove-100-angular` 10K comparison, and §18 for the historical
> euclidean-synthetic 2K run). On the euclidean-synthetic 2K / top-10 configuration
> VantaDB query QPS is competitive, but its **Recall@10 (59.20%) is lower than
> ChromaDB (97.60%) and Qdrant (100.00%)** — do **not** claim recall superiority
> over either without citing that table. Milvus **is measured** in §18; enable it with
> `pip install "pymilvus==2.5.18" "milvus-lite==3.2.0"` (the harness needs the
> `pymilvus>=2.5` `IndexParams` API; `milvus-lite` provides the embedded server).

## Local development variant (maturin)

Benchmarking against an un-released source tree requires building the PyO3
bindings once:

```bash
maturin develop --manifest-path vantadb-python/Cargo.toml --release
python benchmarks/vantadb_local_bench.py --size 10000 --queries 1000 --output report.json
```

The scripts accept either install path (PyPI wheel or `maturin develop`).

## CI gate and same-job A/B (retired 2026-10-29)

The `perf-bench.yml` workflow no longer exists; `compare_baseline.py` and
`python_baseline.json` were retired with it (Python-side regression is covered
by `scripts/bench_regression.py`). The band design below is kept as
methodology record — collapse detection calibrated to the measured 1.7-2.4x
cross-VM spread; full rationale in
[`docs/user/operations/BENCHMARKS.md` §20](../docs/user/operations/BENCHMARKS.md). For fine regressions (<2-3x),
use `cargo bench -p vantadb --bench canonical_p99` vs §11.

## Published results

- Latest CI results: [`docs/user/operations/BENCHMARKS.md`](../docs/user/operations/BENCHMARKS.md)

## Scripts

| Script | Purpose |
| :--- | :--- |
| `vantadb_local_bench.py` | BENCH-01: ingestion + lexical/vector/hybrid search latencies (zero-dep besides `vantadb`) |
| `competitive_bench.py` | VantaDB vs LanceDB vs ChromaDB vs Qdrant vs **Milvus** (embedded, no docker; ingestion, QPS, latency, recall, RSS). Milvus via `pymilvus` + `milvus-lite`. |
| `batch_vs_sequential_bench.py` | `search_batch()` vs sequential `search()` FFI amortization |
| `prefetch_comparison.py` | Predictive kernel prefetch impact (SCALE-01) |
| `beir_recall_bench.py` | BEIR-SciFact recall@k + nDCG vs sqlite-vec (real dataset + qrels) |
| `embed_bench.py` | EMB-07: embedding model comparison (9 models + Qwen3 exception; dummy check-only mode available — §8) |
| `agent_memory_vs_sqlite_lancedb.py` | Embedded agent-memory workload & concurrent-write probe vs `sqlite-vec` and LanceDB (§24) |
| `wasm_bench.mjs` | WASM vector search comparison vs EdgeVec and minimemory (§28) |
| `wasm_threads_bench.mjs` | Lock-free `SharedArrayBuffer` multi-worker WASM cosine scoring up to 400K vectors (§28) |
| `graphrag_bench.rs` | Cargo example (`--example graphrag_bench`): native `GraphRagPipeline` hop latency & context-token delta (§29) |
| `../evals/memory_bench.py` | MEM-70: harness sintético estilo LongMemEval-S/LoCoMo (recall@k + p50/p99, offline con `--no-vantadb` — §17) |
