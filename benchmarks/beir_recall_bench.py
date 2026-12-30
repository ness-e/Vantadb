#!/usr/bin/env python3
"""
benchmarks/beir_recall_bench.py — BEIR/MTEB recall@k vs sqlite-vec (BENCH-02).

Measures end-to-end retrieval quality on a REAL text-retrieval dataset:
recall@k against human relevance judgments (qrels) — MTEB/TREC semantics,
recall@k = |top-k ∩ relevant| / |relevant| — on BEIR SciFact (test split),
with the SAME embeddings for every engine (all-MiniLM-L6-v2, ONNX local,
mean-pool + L2 norm). nDCG@10 is also reported: it is MTEB's main retrieval
metric, which makes the result cross-checkable against the published MTEB
reference for this model on SciFact (nDCG@10 = 64.51, MTEB paper Table 11 —
for binary qrels, linear and exponential gain conventions coincide).

Not to be confused with benchmarks/competitive_bench.py: that harness measures
index fidelity + speed on vector datasets (its `recall_at_k` compares
approximate search against exact kNN). This harness measures retrieval quality
vs qrels and ALSO reports index fidelity vs exact kNN as a secondary number.

FIND-679 adds two profiles on top of the SciFact comparison:
  - `--dataset local-mixed`: a LOCAL composite corpus >10K docs, multi-domain
    (scientific claims from SciFact + conversational-memory chunks from
    `evals/data/longmemeval_s_subset.json`). qrels exist for SciFact only and
    that is declared in the report: the extra docs are unjudged, never
    "assumed irrelevant" for an MTEB score. This is NOT a BEIR/MTEB dataset
    and its numbers are not comparable with the MTEB leaderboard.
  - metadata filtering: every doc carries nested equality buckets
    (`bucket`=1 %, `bucket5`=5 %, `bucket10`=10 %, `bucket50`=50 %) and the
    VantaDB engine is profiled at each selectivity with QPS, p50/p99 and
    recall@k (qrels restricted to the filtered set) + index-recall vs exact
    filtered kNN.
  - `--streaming`: `put_batch_raw` interleaved with filtered queries, so QPS
    under a growing index is measured (recall is NOT computed there: the
    corpus is partial by construction).

Reproduce (Regla 11):
  .venv/Scripts/python benchmarks/beir_recall_bench.py \
      --dataset scifact --split test --model all-MiniLM-L6-v2 \
      --k 10 --engines vanta,sqlite-vec --seed 42
  .venv/Scripts/python benchmarks/beir_recall_bench.py \
      --dataset local-mixed --engines vanta --streaming \
      --json-output metricas/benchmarks/beir_local_mixed_report.json

Self-test (offline — no network, no models, no engine):
  .venv/Scripts/python benchmarks/beir_recall_bench.py --self-test

Dataset: mteb/scifact on HuggingFace (BEIR SciFact: corpus 5,183 / 300 test
queries / 339 qrels rows). Cached under benchmarks/datasets/scifact/ (gitignored).
The canonical UKP host (public.ukp.informatik.tu-darmstadt.de) was unreachable
from the dev network at implementation time (2026-10-06); the HF mirror carries
the identical files (ids verified: 300/300 query-ids, 283/283 corpus-ids match).

Methodology note: sqlite-vec (vec0) is an exact brute-force scan. By the
engine default (`flat_threshold` 10,000) VantaDB would also route to its
FLAT exact scan at this corpus size — so this harness forces the HNSW path
by default (FIND-315: `VANTADB_FLAT_THRESHOLD=0` via setdefault in main();
an explicit operator value is respected and declared in the JSON report).
Without that forcing, both engines are exact at 5,183 nodes and the
comparison measures retrieval quality of the declared embedding + ranking
stack, not ANN fidelity. The JSON report records the effective search mode
and the threshold's provenance (engine default / env / bench-forced).
"""

from __future__ import annotations

import argparse
import gc
import json
import os
import platform
import random
import re
import shutil
import sqlite3
import statistics
import sys
import tempfile
import time
import urllib.request

# ---------------------------------------------------------------------------
# 0. Dependencies (clear message instead of an import traceback)
# ---------------------------------------------------------------------------

MISSING_DEPS = []
for dep in ["numpy", "onnxruntime", "tokenizers", "psutil"]:
    try:
        __import__(dep)
    except ImportError:
        MISSING_DEPS.append(dep)

if MISSING_DEPS:
    print("ERROR: missing Python dependencies for this benchmark:")
    for dep in MISSING_DEPS:
        print(f"  - {dep}")
    print("\nInstall (benchmarks/requirements.txt):")
    print("  pip install numpy onnxruntime tokenizers psutil sqlite-vec")
    sys.exit(1)

import numpy as np  # noqa: E402
import psutil  # noqa: E402

try:
    import sqlite_vec  # noqa: E402
    HAS_SQLITE_VEC = True
except ImportError:
    HAS_SQLITE_VEC = False

# Optional external engine (FIND-314): PostgreSQL + pgvector via psycopg v3.
# Opt-in via `--engines ...,pgvector` + `PGVECTOR_DSN`; never part of the default
# no-docker run.
try:
    import psycopg
    from pgvector.psycopg import register_vector
    HAS_PGVECTOR = True
except ImportError:
    psycopg = None
    register_vector = None
    HAS_PGVECTOR = False

# ---------------------------------------------------------------------------
# 1. Dataset registry (BEIR via HuggingFace mirror)
# ---------------------------------------------------------------------------

DATASETS = {
    "scifact": {
        "hf_base": "https://huggingface.co/datasets/mteb/scifact/resolve/main",
        "corpus": "corpus.jsonl",
        "queries": "queries.jsonl",
        "qrels": {"test": "qrels/test.jsonl"},
        "license": "cc-by-nc-4.0",
        "reference": "https://github.com/allenai/scifact",
    },
    # FIND-679: LOCAL composite corpus (>10K docs, multi-domain). The corpus is
    # SciFact's plus chunks of the committed LongMemEval subset; queries and
    # qrels stay SciFact's (the only judged data we have). No extra download:
    # both sources are already in the repo / cache.
    "local-mixed": {
        "base": "scifact",
        "extra_corpus": os.path.join("evals", "data", "longmemeval_s_subset.json"),
        "chunk_chars": 200,
        "license": "mixed: scifact cc-by-nc-4.0 + longmemeval CC-BY-SA-4.0",
        "reference": "local composite (NOT a BEIR/MTEB dataset)",
        "qrels_source": "scifact/test only (extra corpus docs are unjudged)",
    },
}

# FIND-679: nested equality buckets. `search(filters=...)` in the Python SDK
# goes through py_dict_to_metadata (vantadb-python/src/convert.rs:745) which is
# an equality map field->value, so each selectivity level needs its own field.
BUCKET_LEVELS = (
    ("1pct", "bucket", 100),
    ("5pct", "bucket5", 20),
    ("10pct", "bucket10", 10),
    ("50pct", "bucket50", 2),
)
FILTER_LEVELS = tuple(name for name, _, _ in BUCKET_LEVELS) + ("100pct",)
# Streaming profile: queries interleaved with ingest use this filter.
STREAM_FILTER = {"bucket10": "b0"}

MODELS = {
    "all-MiniLM-L6-v2": {
        # rev = manifest.json rev for sentence-transformers/all-MiniLM-L6-v2
        "dir": os.path.join("embeddings", "models", "all-MiniLM-L6-v2"),
        "onnx": os.path.join("onnx", "model.onnx"),
        "tokenizer": "tokenizer.json",
        "rev": "1110a24",
        "dim": 384,
        "max_seq": 256,
    },
}


# ---------------------------------------------------------------------------
# 2. Download / cache helpers
# ---------------------------------------------------------------------------
def _download(url, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    print(f"Downloading {url}\n  -> {path}")

    def progress(block_num, block_size, total_size):
        if total_size > 0:
            pct = min(100.0, block_num * block_size * 100.0 / total_size)
            sys.stdout.write(f"\r  {pct:5.1f}%")
            sys.stdout.flush()

    urllib.request.urlretrieve(url, path, progress)
    print()


def ensure_dataset(dataset, split, dataset_dir):
    spec = DATASETS[dataset]
    if "base" in spec:
        # Composite local dataset: the base dataset's cached files + one local
        # extra-corpus file. Nothing else is downloaded.
        paths = ensure_dataset(spec["base"], split, dataset_dir)
        extra = spec["extra_corpus"]
        if not os.path.exists(extra):
            raise SystemExit(f"ERROR: local corpus source not found: {extra}")
        return {**paths, "extra_corpus": extra}
    if split not in spec["qrels"]:
        raise SystemExit(f"ERROR: split '{split}' not available for '{dataset}' (have: {list(spec['qrels'])})")
    base = os.path.join(dataset_dir, dataset)
    paths = {
        "corpus": os.path.join(base, spec["corpus"]),
        "queries": os.path.join(base, spec["queries"]),
        "qrels": os.path.join(base, os.path.basename(spec["qrels"][split])),
    }
    remote = {
        "corpus": f"{spec['hf_base']}/{spec['corpus']}",
        "queries": f"{spec['hf_base']}/{spec['queries']}",
        "qrels": f"{spec['hf_base']}/{spec['qrels'][split]}",
    }
    for key, path in paths.items():
        if not os.path.exists(path):
            _download(remote[key], path)
    return paths


def load_jsonl(path):
    rows = []
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            line = line.strip()
            if line:
                rows.append(json.loads(line))
    return rows


def longmemeval_docs(path, chunk_chars):
    """Extra corpus docs from the committed LongMemEval subset (FIND-679).

    Each message content is split into fixed-size chunks (deterministic, no
    overlap) so the composite corpus crosses 10K docs; ids are stable
    (`lme-<entry>-<session>-<message>-<chunk>`) and carry no qrels.
    """
    with open(path, encoding="utf-8") as fh:
        entries = json.load(fh)
    docs = []
    for e_i, entry in enumerate(entries):
        for s_i, session in enumerate(entry.get("haystack_sessions") or []):
            for m_i, msg in enumerate(session):
                text = (msg.get("content") or "").strip()
                for c_i, start in enumerate(range(0, len(text), chunk_chars)):
                    chunk = text[start : start + chunk_chars].strip()
                    if chunk:
                        docs.append({
                            "_id": f"lme-{e_i}-{s_i}-{m_i}-{c_i}",
                            "title": "",
                            "text": chunk,
                        })
    return docs


def load_beir(dataset, split, dataset_dir):
    """Returns corpus (list of dicts), queries (list), qrels {qid: set(cids)}, sha256 per file."""
    paths = ensure_dataset(dataset, split, dataset_dir)
    corpus = load_jsonl(paths["corpus"])
    if "extra_corpus" in paths:
        extra = longmemeval_docs(paths["extra_corpus"], DATASETS[dataset]["chunk_chars"])
        corpus = corpus + extra
        print(f"Local composite corpus: {len(corpus) - len(extra)} base + {len(extra)} local docs")
    queries = load_jsonl(paths["queries"])
    qrels_rows = load_jsonl(paths["qrels"])
    qrels = {}
    for row in qrels_rows:
        if float(row.get("score", 1)) > 0:
            qrels.setdefault(str(row["query-id"]), set()).add(str(row["corpus-id"]))
    # evaluation set = queries that have judgments (BEIR/MTEB convention)
    qrels = {qid: rel for qid, rel in qrels.items() if rel}
    queries_eval = [q for q in queries if str(q["_id"]) in qrels]
    digests = {key: _sha256(path) for key, path in paths.items()}
    return corpus, queries_eval, qrels, digests


def _sha256(path):
    import hashlib
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def sample_queries(queries, limit, seed):
    """Deterministic subsample (seed) — the declared seed has a real effect here."""
    if limit <= 0 or limit >= len(queries):
        return queries, 0
    rng = random.Random(seed)
    idx = sorted(rng.sample(range(len(queries)), limit))
    return [queries[i] for i in idx], limit


# ---------------------------------------------------------------------------
# 2b. Filtered-search profile (FIND-679) — pure helpers, self-tested offline
# ---------------------------------------------------------------------------

def bucket_metadata(i):
    """Per-doc metadata carrying every selectivity bucket (nested by modulus)."""
    meta = {"idx": i}
    for _, field, modulus in BUCKET_LEVELS:
        meta[field] = f"b{i % modulus}"
    return meta


def filter_spec(level):
    """Equality filter for a level name (`100pct` -> None = no filter)."""
    for name, field, _ in BUCKET_LEVELS:
        if name == level:
            return {field: "b0"}
    return None


def matched_indices(level, n):
    """Corpus indices passing the level's equality filter (the filter's truth)."""
    spec = filter_spec(level)
    if spec is None:
        return list(range(n))
    modulus = next(m for name, _, m in BUCKET_LEVELS if name == level)
    ((field, value),) = spec.items()
    return [i for i in range(n) if f"b{i % modulus}" == value]


def qps_from_ms(latencies_ms):
    """Serial queries per second from a latency sample (1 / mean latency)."""
    return 1000.0 / statistics.mean(latencies_ms) if latencies_ms else 0.0


def summary_bench_id(dataset):
    """Stable id of a dataset's cells in the versioned summary artifact."""
    return f"beir_{dataset}"



def latency_cells(latencies_ms):
    """The latency block shared by the filtered and streaming profiles."""
    return {
        "query_n": len(latencies_ms),
        "query_mean_ms": round(statistics.mean(latencies_ms), 3),
        "query_p50_ms": round(statistics.median(latencies_ms), 3),
        "query_p99_ms": round(float(np.percentile(latencies_ms, 99)), 3),
        "qps": round(qps_from_ms(latencies_ms), 1),
    }


def exact_filtered_knn(corpus_vecs, query_vecs, allowed_idx, top_k):
    """Exact cosine kNN restricted to `allowed_idx` (the filtered ceiling)."""
    if not allowed_idx:
        return [[] for _ in query_vecs]
    sub = corpus_vecs[allowed_idx]
    k_eff = min(top_k, len(sub))
    preds = []
    for q in query_vecs:
        sims = sub @ q
        idx = np.argpartition(-sims, k_eff - 1)[:k_eff]
        preds.append([allowed_idx[j] for j in idx[np.argsort(-sims[idx])].tolist()])
    return preds



# ---------------------------------------------------------------------------
# 3. Embeddings — all-MiniLM-L6-v2 ONNX (no torch)
# ---------------------------------------------------------------------------

def load_embedder(model_id, root):
    spec = MODELS[model_id]
    model_dir = os.path.join(root, spec["dir"])
    onnx_path = os.path.join(model_dir, spec["onnx"])
    tok_path = os.path.join(model_dir, spec["tokenizer"])
    if not os.path.exists(onnx_path) or not os.path.exists(tok_path):
        raise SystemExit(
            f"ERROR: model artifacts not found under {model_dir}.\n"
            "Download them with: python embeddings/download.py (see embeddings/README.md)"
        )
    import onnxruntime as ort
    import tokenizers

    sess = ort.InferenceSession(onnx_path, providers=["CPUExecutionProvider"])
    tok = tokenizers.Tokenizer.from_file(tok_path)
    tok.enable_truncation(max_length=spec["max_seq"])
    tok.enable_padding()
    return sess, tok, spec


def embed_texts(sess, tok, texts, dim, batch_size=64):
    """Mean-pool + L2 normalize. Returns float32 (n, dim) with cosine geometry."""
    out = np.empty((len(texts), dim), dtype=np.float32)
    for i in range(0, len(texts), batch_size):
        batch = texts[i : i + batch_size]
        enc = tok.encode_batch(batch)
        ids = np.array([e.ids for e in enc], dtype=np.int64)
        mask = np.array([e.attention_mask for e in enc], dtype=np.int64)
        tt = np.array([e.type_ids for e in enc], dtype=np.int64)
        hidden = sess.run(None, {"input_ids": ids, "attention_mask": mask, "token_type_ids": tt})[0]
        m = mask[..., None].astype(np.float32)
        pooled = (hidden * m).sum(1) / np.clip(m.sum(1), 1e-9, None)
        norms = np.linalg.norm(pooled, axis=1, keepdims=True)
        out[i : i + len(batch)] = (pooled / np.clip(norms, 1e-12, None)).astype(np.float32)
        sys.stdout.write(f"\r  embedded {min(i + batch_size, len(texts))}/{len(texts)}")
        sys.stdout.flush()
    print()
    return out


def doc_text(doc):
    """BEIR convention: title + text."""
    title = (doc.get("title") or "").strip()
    text = (doc.get("text") or "").strip()
    return (title + " " + text).strip() if title else text


# ---------------------------------------------------------------------------
# 4. Retrieval engines — each returns (predictions, query_ms, ingest_s)
# ---------------------------------------------------------------------------

def exact_knn(corpus_vecs, query_vecs, top_k):
    """Exact cosine kNN via numpy (vectors are L2-normalized). The ceiling row.

    Per-query latency IS measured (brute-force reference); there is no index to
    build, so ingest_s is 0. k is clamped to the corpus size (argpartition would
    raise otherwise).
    """
    k_eff = min(top_k, len(corpus_vecs))
    preds, query_ms = [], []
    for q in query_vecs:
        t1 = time.perf_counter()
        sims = corpus_vecs @ q
        idx = np.argpartition(-sims, k_eff - 1)[:k_eff]
        preds.append(idx[np.argsort(-sims[idx])].tolist())
        query_ms.append((time.perf_counter() - t1) * 1000.0)
    return preds, query_ms, 0.0


def _hit_indices(hits):
    """Corpus indices from SearchHits whose keys are `doc-<index>`."""
    row = []
    for hit in hits:
        try:
            key = hit.key if hasattr(hit, "key") else hit.get("key", "")
            row.append(int(str(key).split("-")[1]))
        except (ValueError, IndexError, AttributeError):
            continue
    return row


def filtered_profile(db, namespace, corpus_vecs, query_vecs, relevant_idx, top_k, k=10):
    """QPS + recall under metadata-equality filters at 1/5/10/50/100 % (FIND-679).

    Per level:
      - `matched_docs` from the bucket scheme itself (the filter's truth);
      - serial query latency block (mean/p50/p99 + QPS);
      - recall@k vs qrels RESTRICTED to relevant docs passing the filter
        (queries left with no judged doc are skipped and counted);
      - index-recall@k vs exact filtered kNN (the filter's own ceiling).
    """
    out = {}
    k = min(k, top_k)
    for level in FILTER_LEVELS:
        allowed = matched_indices(level, len(corpus_vecs))
        flt = filter_spec(level)
        latencies, preds = [], []
        for q in query_vecs:
            t1 = time.perf_counter()
            hits = db.search(
                namespace=namespace,
                query_vector=q.tolist(),
                top_k=top_k,
                distance_metric="cosine",
                filters=flt,
            )
            latencies.append((time.perf_counter() - t1) * 1000.0)
            preds.append(_hit_indices(hits))
        exact = exact_filtered_knn(corpus_vecs, query_vecs, allowed, top_k)
        relevant = [rel & set(allowed) for rel in relevant_idx]
        out[level] = {
            "filter": flt or {},
            "matched_docs": len(allowed),
            "matched_pct": round(100.0 * len(allowed) / len(corpus_vecs), 2),
            **latency_cells(latencies),
            "recall_at_k_qrels": round(recall_at_k(preds, relevant, k), 4),
            "judged_queries": sum(1 for rel in relevant if rel),
            "index_recall_at_k": round(index_recall_at_k(preds, exact, k), 4),
            "retrieved_per_query": round(float(np.mean([len(p) for p in preds])), 1),
        }
    return out


def bench_vanta(corpus_vecs, query_vecs, top_k, workdir, relevant_idx, filter_levels=True,
                streaming=False, batch_size=999):
    """VantaDB via Python SDK. Keys are doc-<corpus_index>.

    Returns (predictions, query_ms, ingest_s, filtered, stream). `filtered` is
    the metadata-filter profile (FIND-679) and `stream` the ingest/query
    interleave profile (None unless streaming).
    """
    import vantadb

    db_path = os.path.join(workdir, "vanta_db")
    if os.path.exists(db_path):
        shutil.rmtree(db_path, ignore_errors=True)
    namespace = "beir-bench"
    keys = [f"doc-{i}" for i in range(len(corpus_vecs))]
    payloads = [""] * len(corpus_vecs)
    metadatas = [bucket_metadata(i) for i in range(len(corpus_vecs))]

    t0 = time.perf_counter()
    db = vantadb.Client(db_path)
    chunk = max(1, min(batch_size, 999))  # < 1000: InsertMode::Auto incremental threshold
    # Streaming: smaller insert chunks so enough queries interleave with ingest.
    step = max(1, min(chunk, 256)) if streaming else chunk
    stream_ms = []
    for i in range(0, len(corpus_vecs), step):
        db.put_batch_raw(
            vectors=corpus_vecs[i : i + step],
            keys=keys[i : i + step],
            payloads=payloads[i : i + step],
            metadatas=metadatas[i : i + step],
            namespaces=[namespace] * len(keys[i : i + step]),
        )
        if streaming:
            q = query_vecs[(i // step) % len(query_vecs)]
            t1 = time.perf_counter()
            db.search(
                namespace=namespace,
                query_vector=q.tolist(),
                top_k=top_k,
                distance_metric="cosine",
                filters=STREAM_FILTER,
            )
            stream_ms.append((time.perf_counter() - t1) * 1000.0)
    ingest_s = time.perf_counter() - t0
    db.flush()
    db.rebuild_index()

    query_ms, preds = [], []
    for q in query_vecs:
        t1 = time.perf_counter()
        hits = db.search(namespace=namespace, query_vector=q.tolist(), top_k=top_k, distance_metric="cosine")
        query_ms.append((time.perf_counter() - t1) * 1000.0)
        preds.append(_hit_indices(hits))

    filtered = (
        filtered_profile(db, namespace, corpus_vecs, query_vecs, relevant_idx, top_k)
        if filter_levels
        else None
    )
    stream = None
    if streaming:
        stream = {
            "filter": STREAM_FILTER,
            "insert_chunk": step,
            "wall_ingest_s": round(ingest_s, 3),
            "note": "queries interleaved with put_batch_raw on a growing index; "
                    "wall_ingest_s includes the query time; recall is not computed (partial corpus)",
            **latency_cells(stream_ms),
        }
    db.close()
    shutil.rmtree(db_path, ignore_errors=True)
    return preds, query_ms, ingest_s, filtered, stream



def bench_sqlite_vec(corpus_vecs, query_vecs, top_k, workdir):
    """sqlite-vec vec0 (exact scan). rowid = corpus_index + 1."""
    if not HAS_SQLITE_VEC:
        raise SystemExit("ERROR: sqlite-vec not installed. pip install sqlite-vec")
    db_path = os.path.join(workdir, "sqlite_vec.db")
    if os.path.exists(db_path):
        os.remove(db_path)
    db = sqlite3.connect(db_path)
    db.enable_load_extension(True)
    sqlite_vec.load(db)
    db.enable_load_extension(False)

    dim = corpus_vecs.shape[1]
    t0 = time.perf_counter()
    db.execute(f"CREATE VIRTUAL TABLE vec_items USING vec0(embedding float[{dim}] distance_metric=cosine)")
    for i, vec in enumerate(corpus_vecs):
        db.execute("INSERT INTO vec_items(rowid, embedding) VALUES (?, ?)", (i + 1, vec))
    db.commit()
    ingest_s = time.perf_counter() - t0

    query_ms, preds = [], []
    for q in query_vecs:
        t1 = time.perf_counter()
        rows = db.execute(
            "SELECT rowid FROM vec_items WHERE embedding MATCH ? ORDER BY distance LIMIT ?",
            (q, top_k),
        ).fetchall()
        query_ms.append((time.perf_counter() - t1) * 1000.0)
        preds.append([int(r[0]) - 1 for r in rows])
    db.close()
    os.remove(db_path)
    return preds, query_ms, ingest_s


_PGVECTOR_TABLE_RE = re.compile(r"^[a-z_][a-z0-9_]*$")


def _pgvector_sql(dim, table_name="beir_pgvector_items"):
    """Build validated cosine-similarity SQL statements for pgvector (FIND-314)."""
    if not isinstance(dim, int) or dim <= 0:
        raise ValueError(f"pgvector dim must be a positive int, got {dim!r}")
    if not _PGVECTOR_TABLE_RE.match(table_name):
        raise ValueError(f"Invalid pgvector table name: {table_name!r}")
    index_name = f"{table_name}_hnsw_idx"
    return {
        "table": table_name,
        "index": index_name,
        "extension": "CREATE EXTENSION IF NOT EXISTS vector",
        "drop": f"DROP TABLE IF EXISTS {table_name}",
        "create": f"CREATE TABLE {table_name} (id BIGINT PRIMARY KEY, embedding vector({dim}))",
        "insert": f"INSERT INTO {table_name} (id, embedding) VALUES (%s, %s)",
        "create_index": (
            f"CREATE INDEX {index_name} ON {table_name} "
            f"USING hnsw (embedding vector_cosine_ops) WITH (m = 16, ef_construction = 100)"
        ),
        "query": f"SELECT id FROM {table_name} ORDER BY embedding <=> %s LIMIT %s",
    }


def _format_pgvector_literal(vec):
    """Format a 1D finite float vector as a PostgreSQL pgvector text literal."""
    arr = np.asarray(vec, dtype=np.float32).reshape(-1)
    if arr.size == 0:
        raise ValueError("pgvector vector must be non-empty")
    if not np.all(np.isfinite(arr)):
        raise ValueError("pgvector vector contains NaN or Inf")
    return "[" + ",".join(f"{float(x):.8g}" for x in arr) + "]"


def _pkg_version(name):
    """Installed distribution version, or 'not-installed'."""
    import importlib.metadata as md
    try:
        return md.version(name)
    except md.PackageNotFoundError:
        return "not-installed"


def bench_pgvector(corpus_vecs, query_vecs, top_k, workdir, dsn=None, table_name=None):
    """PostgreSQL + pgvector via psycopg v3 (optional external server, FIND-314).

    Follows FIND-253 timer separation: setup (connect + extension + table +
    payload prep), ingest (executemany + commit), and index (HNSW build) are
    timed separately. Returns `(preds, query_ms, ingest_s, extra)` or `None`
    when skipped cleanly (missing client library or `PGVECTOR_DSN`).
    """
    if not HAS_PGVECTOR:
        print('[SKIP] pgvector not measured: install `pip install "psycopg[binary]" pgvector`.')
        return None
    resolved_dsn = (dsn if dsn is not None else os.environ.get("PGVECTOR_DSN", "")).strip()
    if not resolved_dsn:
        print("[SKIP] pgvector not measured: PGVECTOR_DSN environment variable not set.")
        return None

    dim = int(corpus_vecs.shape[1])
    tbl = table_name or f"beir_pgvec_{os.getpid()}_{time.time_ns() % 1_000_000_000}"
    sql = _pgvector_sql(dim, tbl)
    conn = None
    try:
        # 0. Setup (FIND-253): connect + extension + adapter + table + payload prep.
        setup_t0 = time.perf_counter()
        conn = psycopg.connect(resolved_dsn)
        with conn.cursor() as cur:
            cur.execute(sql["extension"])
            register_vector(conn)
            cur.execute(sql["drop"])
            cur.execute(sql["create"])
        conn.commit()
        rows = [
            (int(i), np.asarray(corpus_vecs[i], dtype=np.float32))
            for i in range(len(corpus_vecs))
        ]
        setup_s = time.perf_counter() - setup_t0

        # 1. Ingest: insert calls + commit only.
        t0 = time.perf_counter()
        with conn.cursor() as cur:
            cur.executemany(sql["insert"], rows)
        conn.commit()
        ingest_s = time.perf_counter() - t0

        # 2. Index creation (HNSW, M=16, efConstruction=100).
        idx_t0 = time.perf_counter()
        with conn.cursor() as cur:
            cur.execute(sql["create_index"])
        conn.commit()
        index_s = time.perf_counter() - idx_t0

        # 3. Warm-up (not measured).
        with conn.cursor() as cur:
            for q in query_vecs[: min(10, len(query_vecs))]:
                cur.execute(sql["query"], (np.asarray(q, dtype=np.float32), top_k))
                cur.fetchall()

        # 4. Queries.
        query_ms, preds = [], []
        with conn.cursor() as cur:
            for q in query_vecs:
                q_arr = np.asarray(q, dtype=np.float32)
                t1 = time.perf_counter()
                cur.execute(sql["query"], (q_arr, top_k))
                fetched = cur.fetchall()
                query_ms.append((time.perf_counter() - t1) * 1000.0)
                preds.append([int(r[0]) for r in fetched])
    finally:
        if conn is not None:
            for step in ("rollback", "drop", "close"):
                try:
                    if step == "rollback":
                        conn.rollback()
                    elif step == "drop":
                        with conn.cursor() as cur:
                            cur.execute(sql["drop"])
                        conn.commit()
                    else:
                        conn.close()
                except Exception as exc:  # noqa: BLE001 — teardown must not mask run errors
                    print(f"[WARN] pgvector teardown ({step}): {exc}")
    extra = {
        "setup_time_ms": round(setup_s * 1000.0, 3),
        "index_time_ms": round(index_s * 1000.0, 3),
    }
    return preds, query_ms, ingest_s, extra


ENGINE_REGISTRY = {
    "vanta": bench_vanta,
    "sqlite-vec": bench_sqlite_vec,
    "pgvector": bench_pgvector,
}


def resolve_engines(requested, pgvector_dsn=None):
    """Filter requested CLI engine names against ENGINE_REGISTRY and optional deps."""
    dsn = (pgvector_dsn if pgvector_dsn is not None else os.environ.get("PGVECTOR_DSN", "")).strip()
    engines = []
    for name in requested:
        if name not in ENGINE_REGISTRY:
            print(f"[WARN] unknown engine '{name}' — skipping")
            continue
        if name == "sqlite-vec" and not HAS_SQLITE_VEC:
            print("[SKIP] sqlite-vec not installed (pip install sqlite-vec)")
            continue
        if name == "pgvector":
            if not HAS_PGVECTOR:
                print('[SKIP] pgvector not installed (pip install "psycopg[binary]" pgvector)')
                continue
            if not dsn:
                print("[SKIP] pgvector not measured: PGVECTOR_DSN not set")
                continue
        engines.append(name)
    return engines


# ---------------------------------------------------------------------------
# 5. Metrics — recall@k vs qrels (MTEB/TREC) + index fidelity vs exact kNN
# ---------------------------------------------------------------------------

def recall_at_k(preds, relevant_per_query, k):
    """MTEB/TREC recall@k = |top-k ∩ relevant| / |relevant|, averaged over queries.

    `relevant_per_query` is a list of sets aligned with `preds`; a query with an
    empty relevant set is skipped (denominator 0 — BEIR has none, defensive only).
    """
    vals = []
    for pred, relevant in zip(preds, relevant_per_query):
        if not relevant:
            continue
        hit = len(set(pred[:k]) & relevant)
        vals.append(hit / len(relevant))
    return float(np.mean(vals)) if vals else 0.0


def index_recall_at_k(preds, exact_preds, k):
    """Fidelity of an approximate index vs exact kNN (same metric competitive_bench.py reports)."""
    vals = []
    for pred, exact in zip(preds, exact_preds):
        vals.append(len(set(pred[:k]) & set(exact[:k])) / k)
    return float(np.mean(vals)) if vals else 0.0


def ndcg_at_k(preds, relevant_per_query, k):
    """nDCG@k with binary gains (MTEB/trec_eval semantics for binary qrels).

    DCG@k = sum_{i=1..k} rel_i / log2(i+1); IDCG@k = same over the ideal ranking.
    For binary relevance, gain = rel ∈ {0,1}, so linear and exponential gain
    conventions coincide. MTEB's main metric for retrieval (and SciFact).
    """
    vals = []
    for pred, relevant in zip(preds, relevant_per_query):
        if not relevant:
            continue
        dcg = sum(1.0 / np.log2(i + 2) for i, doc in enumerate(pred[:k]) if doc in relevant)
        idcg = sum(1.0 / np.log2(i + 2) for i in range(min(len(relevant), k)))
        vals.append(dcg / idcg if idcg > 0 else 0.0)
    return float(np.mean(vals)) if vals else 0.0


def summarize(name, preds, query_ms, ingest_s, relevant, exact_preds, k_values, top_k, extra=None):
    row = {
        "engine": name,
        "ingest_s": round(ingest_s, 3),
        "query_p50_ms": round(statistics.median(query_ms), 3),
        "query_p99_ms": round(float(np.percentile(query_ms, 99)), 3),
        "recall_at_k": {str(k): round(recall_at_k(preds, relevant, k), 4) for k in k_values},
        "ndcg_at_10": round(ndcg_at_k(preds, relevant, 10), 4),
        "index_recall_at_k": {str(k): round(index_recall_at_k(preds, exact_preds, k), 4) for k in k_values if k <= top_k},
        "retrieved_per_query": round(float(np.mean([len(p) for p in preds])), 1),
    }
    if extra:
        row.update({key: value for key, value in extra.items() if value is not None})
    return row



# ---------------------------------------------------------------------------
# 6. Self-test (offline — recall math + parser + sampler, no network/models)
# ---------------------------------------------------------------------------

def run_self_test():
    failures = []
    total = 0

    def check(label, cond, detail=""):
        nonlocal total
        total += 1
        status = "PASS" if cond else "FAIL"
        print(f"  [{status}] {label} {detail}")
        if not cond:
            failures.append(label)

    print("=" * 60)
    print("  beir_recall_bench self-test (offline)                   ")
    print("=" * 60)

    # 1. recall@k math — hand-computed expectations
    preds = [[1, 2, 3], [9, 8, 7]]
    relevant = [{1, 3}, {7}]
    check("recall@1 = (1/2 + 0/1)/2 = 0.25", abs(recall_at_k(preds, relevant, 1) - 0.25) < 1e-9)
    check("recall@2 = (1/2 + 0/1)/2 = 0.25", abs(recall_at_k(preds, relevant, 2) - 0.25) < 1e-9)
    check("recall@3 = (2/2 + 1/1)/2 = 1.0", abs(recall_at_k(preds, relevant, 3) - 1.0) < 1e-9)
    check("empty relevant skipped (no div0)", recall_at_k([[1]], [set()], 1) == 0.0)

    # 2. index fidelity + nDCG@10 (binary qrels — MTEB main metric)
    exact = [[1, 2, 3], [5, 6, 7]]
    check("index_recall@1 = 0.5", abs(index_recall_at_k(preds, exact, 1) - 0.5) < 1e-9)
    check("index_recall@2 = (2/2 + 0/2)/2 = 0.5", abs(index_recall_at_k(preds, exact, 2) - 0.5) < 1e-9)
    # nDCG@3 q1: DCG=1+0+1/2=1.5, IDCG=1+1/log2(3)=1.63093 -> 0.91972; q2: DCG=1/log2(4)=0.5, IDCG=1 -> 0.5
    check("ndcg@3 = (0.91972 + 0.5)/2 = 0.70986", abs(ndcg_at_k(preds, relevant, 3) - 0.70986) < 1e-4)
    check("ndcg@3 perfect ranking = 1.0", abs(ndcg_at_k([[1, 3], [7]], relevant, 3) - 1.0) < 1e-9)

    # 3. qrels parsing from JSONL fixtures (BEIR schema)
    tmp = tempfile.mkdtemp(prefix="beir_selftest_")
    try:
        corpus_p = os.path.join(tmp, "corpus.jsonl")
        queries_p = os.path.join(tmp, "queries.jsonl")
        qrels_p = os.path.join(tmp, "qrels.jsonl")
        with open(corpus_p, "w", encoding="utf-8") as fh:
            fh.write(json.dumps({"_id": "1", "title": "T", "text": "doc one"}) + "\n")
            fh.write(json.dumps({"_id": "2", "title": "", "text": "doc two"}) + "\n")
        with open(queries_p, "w", encoding="utf-8") as fh:
            fh.write(json.dumps({"_id": "10", "text": "claim a"}) + "\n")
            fh.write(json.dumps({"_id": "11", "text": "claim b (no qrels)"}) + "\n")
        with open(qrels_p, "w", encoding="utf-8") as fh:
            fh.write(json.dumps({"query-id": "10", "corpus-id": "1", "score": "1"}) + "\n")
            fh.write(json.dumps({"query-id": "10", "corpus-id": "2", "score": "0"}) + "\n")
        qrels_rows = load_jsonl(qrels_p)
        qrels = {}
        for row in qrels_rows:
            if float(row.get("score", 1)) > 0:
                qrels.setdefault(str(row["query-id"]), set()).add(str(row["corpus-id"]))
        check("qrels: score=0 excluded", qrels == {"10": {"1"}}, f"got={qrels}")
        check("doc_text: title+text", doc_text({"title": "T", "text": "doc one"}) == "T doc one")
        check("doc_text: text-only", doc_text({"title": "", "text": "doc two"}) == "doc two")

        # 4. deterministic sampling with the declared seed
        queries = [{"_id": str(i)} for i in range(20)]
        s1, n1 = sample_queries(queries, 5, seed=42)
        s2, n2 = sample_queries(queries, 5, seed=42)
        s3, _ = sample_queries(queries, 5, seed=43)
        check("sampler: seed 42 deterministic", [q["_id"] for q in s1] == [q["_id"] for q in s2])
        check("sampler: seed 43 differs", [q["_id"] for q in s1] != [q["_id"] for q in s3])
        check("sampler: limit respected", len(s1) == 5 and n1 == 5)
        check("sampler: limit>=total returns all", len(sample_queries(queries, 0, 42)[0]) == 20)
        check("sampler: negative limit returns all", len(sample_queries(queries, -5, 42)[0]) == 20)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)

    # 5. summary artifact: deterministic cells only (no latencies / ingest), mergeable
    fake_report = {
        "dataset": {"name": "mteb/scifact", "split": "test", "corpus_size": 3,
                    "eval_queries": 2, "files_sha256": {"corpus": "abc"}},
        "model": {"id": "all-MiniLM-L6-v2", "rev": "1110a24", "dim": 384},
        "protocol": {"seed": 42, "top_k": 100, "k_values": [1, 10]},
        "engine_config": {"vanta_search_mode_at_corpus_size": "hnsw",
                          "vanta_flat_threshold_source": "bench-default:FIND-315"},
        "environment": {"os": "TestOS", "cpu": "TestCPU", "ram_gb": 1.0, "python": "3.x",
                        "vantadb_py": "0.0", "sqlite_vec": "0.0"},
        "results": [{"engine": "e1", "ingest_s": 1.0, "query_p50_ms": 2.0, "query_p99_ms": 3.0,
                     "recall_at_k": {"1": 0.5}, "ndcg_at_10": 0.4,
                     "index_recall_at_k": {"1": 0.5}, "retrieved_per_query": 1.0}],
    }
    cells = summary_cells(fake_report)
    check("summary keeps recall/nDCG", cells["engines"]["e1"]["recall"]["1"] == 0.5
          and cells["engines"]["e1"]["ndcg@10"] == 0.4)
    blob = json.dumps(cells)
    check("summary drops latencies/ingest", not any(k in blob for k in ("ingest", "p50", "p99")))
    fake_report["results"][0]["filtered"] = {
        "10pct": {"filter": {"bucket10": "b0"}, "matched_pct": 10.0,
                  "recall_at_k_qrels": 0.25, "index_recall_at_k": 0.5, "qps": 999.0},
    }
    cells_filtered = summary_cells(fake_report)
    check("summary keeps filtered recall", cells_filtered["filtered"]["e1"]["10pct"]["recall"] == 0.25)
    check("summary drops filtered qps", "qps" not in json.dumps(cells_filtered["filtered"]))
    tmp_summary = tempfile.mkdtemp(prefix="beir_summary_")
    try:
        sp = os.path.join(tmp_summary, "summary.json")
        write_summary(sp, "test_bench", "python x.py", {"os": "TestOS"}, cells)
        write_summary(sp, "other_bench", "python y.py", {"os": "TestOS"}, {"x": 1})
        with open(sp, encoding="utf-8") as fh:
            merged = json.load(fh)
        check("summary merges benches", set(merged["celdas"]) == {"test_bench", "other_bench"}
              and merged["commit"] != "unknown")
    finally:
        shutil.rmtree(tmp_summary, ignore_errors=True)
    abs_out = os.path.abspath(os.path.join("nested", "out.json"))
    old_argv = sys.argv
    sys.argv = ["benchmarks/x.py", "--json-output", abs_out, "--seed", "42"]
    try:
        cmd = _command_line()
    finally:
        sys.argv = old_argv
    check("command line redacts absolute paths", abs_out not in cmd and "out.json" in cmd)

    # 6. LongMemEval chunking (FIND-679): deterministic, stable ids, text kept
    lme = [
        {"haystack_sessions": [[{"role": "user", "content": "a" * 45}],
                               [{"role": "assistant", "content": "short"}]]},
        {"haystack_sessions": [[]]},
    ]
    tmp_lme = tempfile.mkdtemp(prefix="beir_lme_")
    try:
        lme_p = os.path.join(tmp_lme, "lme.json")
        with open(lme_p, "w", encoding="utf-8") as fh:
            json.dump(lme, fh)
        docs = longmemeval_docs(lme_p, chunk_chars=20)
        check("lme chunking: deterministic", docs == longmemeval_docs(lme_p, chunk_chars=20))
        check("lme chunking: ids unique", len({d["_id"] for d in docs}) == len(docs))
        check("lme chunking: stable ids", [d["_id"] for d in docs] ==
              ["lme-0-0-0-0", "lme-0-0-0-1", "lme-0-0-0-2", "lme-0-1-0-0"])
        check("lme chunking: text covered", "".join(d["text"] for d in docs) == "a" * 45 + "short")
        check("lme chunking: chunk size respected", all(len(d["text"]) <= 20 for d in docs))
    finally:
        shutil.rmtree(tmp_lme, ignore_errors=True)

    # 7. bucket metadata: exact selectivity per declared level
    n_docs = 1000
    meta = [bucket_metadata(i) for i in range(n_docs)]
    for level, field, modulus in BUCKET_LEVELS:
        got = sum(1 for m in meta if m[field] == "b0")
        check(f"bucket {level}: {got} docs == {n_docs // modulus}", got == n_docs // modulus)
    check("filter 1pct matches 1%", len(matched_indices("1pct", n_docs)) == 10)
    check("filter 50pct matches 50%", len(matched_indices("50pct", n_docs)) == 500)
    check("filter 100pct matches all", len(matched_indices("100pct", n_docs)) == n_docs)
    check("filter 100pct has no spec", filter_spec("100pct") is None)

    # 8. exact filtered kNN respects the filter (the level's ceiling)
    rng = np.random.default_rng(7)
    cvecs = rng.normal(size=(50, 8)).astype(np.float32)
    cvecs /= np.linalg.norm(cvecs, axis=1, keepdims=True)
    qvecs = rng.normal(size=(3, 8)).astype(np.float32)
    qvecs /= np.linalg.norm(qvecs, axis=1, keepdims=True)
    allowed = [i for i in range(50) if i % 4 == 0]
    filtered_preds = exact_filtered_knn(cvecs, qvecs, allowed, 5)
    check("filtered exact kNN respects the filter",
          all(set(p) <= set(allowed) for p in filtered_preds))
    check("filtered exact kNN returns k", all(len(p) == 5 for p in filtered_preds))
    check("filtered exact kNN empty allowed",
          exact_filtered_knn(cvecs, qvecs, [], 5) == [[] for _ in qvecs])

    # 9. filtered qrels: excluded judged docs leave the denominator
    restricted = [r & {1, 2} for r in [{1, 2, 3}, {7}]]
    check("filtered relevant: fully-excluded query skipped",
          abs(recall_at_k([[1, 2], [7]], restricted, 2) - 1.0) < 1e-9)

    # 10. latency block: QPS from the mean, percentiles present
    latency = latency_cells([1.0, 2.0, 3.0, 4.0])
    check("qps = 1000/mean", abs(latency["qps"] - 400.0) < 1e-9)
    check("latency p50/p99", latency["query_p50_ms"] == 2.5 and latency["query_p99_ms"] > 3.9)
    check("qps empty sample", qps_from_ms([]) == 0.0)
    check("summary bench id per dataset",
          summary_bench_id("scifact") == "beir_scifact"
          and summary_bench_id("local-mixed") == "beir_local-mixed")

    # 11. optional pgvector engine: registry, skip guards, SQL builder, FIND-253 timers (FIND-314)
    global HAS_PGVECTOR, psycopg, register_vector
    orig_pg = (HAS_PGVECTOR, psycopg, register_vector)
    try:
        check("pgvector registered in BEIR registry", "pgvector" in ENGINE_REGISTRY)
        HAS_PGVECTOR = False
        check("resolve_engines skips pgvector without client libs",
              resolve_engines(["vanta", "pgvector"], pgvector_dsn="postgresql://u:p@localhost/db") == ["vanta"])
        check("bench_pgvector returns None without psycopg/pgvector",
              bench_pgvector(cvecs, qvecs, 5, ".", dsn="postgresql://u:p@localhost/db") is None)

        HAS_PGVECTOR = True
        check("resolve_engines skips pgvector without PGVECTOR_DSN",
              resolve_engines(["vanta", "pgvector"], pgvector_dsn="") == ["vanta"])
        check("bench_pgvector returns None without PGVECTOR_DSN",
              bench_pgvector(cvecs, qvecs, 5, ".", dsn="") is None)
        check("resolve_engines enables pgvector when installed and PGVECTOR_DSN set",
              resolve_engines(["vanta", "pgvector"], pgvector_dsn="postgresql://u:p@localhost/db") == ["vanta", "pgvector"])

        sql_pg = _pgvector_sql(384, "beir_stub_tbl")
        check("beir pgvector SQL uses cosine <=> and vector_cosine_ops",
              "<=>" in sql_pg["query"] and "vector_cosine_ops" in sql_pg["create_index"])
        bad_raised = 0
        for bad_call in (
            lambda: _pgvector_sql(0),
            lambda: _pgvector_sql(8, "bad; DROP TABLE y"),
            lambda: _format_pgvector_literal([]),
            lambda: _format_pgvector_literal([0.1, float("inf")]),
        ):
            try:
                bad_call()
            except ValueError:
                bad_raised += 1
        check("beir pgvector SQL/literal rejects invalid inputs", bad_raised == 4, f"raised={bad_raised}")
        check("beir pgvector literal format", _format_pgvector_literal([0.5, -1.0]) == "[0.5,-1]")

        pg_events = {"drops": 0, "closed": False, "registered": False, "index_sql": ""}

        class _StubCursor:
            def __enter__(self):
                return self

            def __exit__(self, *args):
                return False

            def execute(self, stmt, params=None):
                if stmt.startswith("DROP TABLE"):
                    pg_events["drops"] += 1
                elif stmt.startswith("CREATE INDEX"):
                    pg_events["index_sql"] = stmt
                    time.sleep(0.05)

            def executemany(self, stmt, seq):
                time.sleep(0.005)

            def fetchall(self):
                return [(0,), (1,), (2,)]

        class _StubConn:
            def cursor(self):
                return _StubCursor()

            def commit(self):
                pass

            def rollback(self):
                pass

            def close(self):
                pg_events["closed"] = True

        class _StubPsycopg:
            @staticmethod
            def connect(dsn):
                time.sleep(0.20)
                return _StubConn()

        def _stub_register_vector(_conn):
            pg_events["registered"] = True

        psycopg = _StubPsycopg
        register_vector = _stub_register_vector
        pg_out = bench_pgvector(cvecs, qvecs, 3, ".", dsn="postgresql://u:p@localhost/db", table_name="beir_stub_tbl")
        check("beir pgvector stub separates setup/ingest/index (FIND-253)",
              pg_out is not None
              and pg_out[3]["setup_time_ms"] >= 180.0
              and pg_out[2] < 0.10
              and pg_out[3]["index_time_ms"] >= 40.0
              and "hnsw" in pg_events["index_sql"])
        check("beir pgvector stub registers vector and tears down cleanly",
              pg_events["registered"] and pg_events["drops"] >= 2 and pg_events["closed"])
    finally:
        HAS_PGVECTOR, psycopg, register_vector = orig_pg

    print(f"\nSelf-test: {total - len(failures)}/{total} PASS")
    return 0 if not failures else 1


# ---------------------------------------------------------------------------
# 7. Versioned summary artifact (deterministic cells only)
# ---------------------------------------------------------------------------

def summary_cells(report):
    """Deterministic cells of a BEIR report: recall/nDCG/index-recall + dataset digests.

    Latencies, ingest time, QPS and the streaming profile are run-dependent
    (single machine, machine load) and stay in the full report under
    metricas/ (gitignored).
    """
    cells = {
        "dataset": {
            "name": report["dataset"]["name"],
            "split": report["dataset"]["split"],
            "corpus_size": report["dataset"]["corpus_size"],
            "eval_queries": report["dataset"]["eval_queries"],
            "files_sha256": report["dataset"]["files_sha256"],
        },
        "model": {
            "id": report["model"]["id"],
            "rev": report["model"]["rev"],
            "dim": report["model"]["dim"],
        },
        "protocol": report["protocol"],
        "config": {
            "vanta_search_mode_at_corpus_size": report["engine_config"]["vanta_search_mode_at_corpus_size"],
            "vanta_flat_threshold_source": report["engine_config"]["vanta_flat_threshold_source"],
        },
        "engines": {
            r["engine"]: {
                "recall": r["recall_at_k"],
                "ndcg@10": r["ndcg_at_10"],
                "index_recall": r["index_recall_at_k"],
            }
            for r in report["results"]
        },
    }
    # Filtered recall is deterministic; its QPS/latency are not and are dropped.
    filtered = {
        r["engine"]: {
            level: {
                "matched_pct": v["matched_pct"],
                "recall": v["recall_at_k_qrels"],
                "index_recall": v["index_recall_at_k"],
            }
            for level, v in r["filtered"].items()
        }
        for r in report["results"]
        if r.get("filtered")
    }
    if filtered:
        cells["filtered"] = filtered
    return cells



def _command_line():
    """The exact invocation, with every absolute path redacted to its basename.

    The artifact must never carry host paths (invariant #3): the script path and
    any absolute argument (e.g. --json-output) are reduced. Dataset identity is
    covered by the sha256 cells, not by a path.
    """
    script = sys.argv[0].replace(os.sep, "/")
    if os.path.isabs(script):
        try:
            script = os.path.relpath(script).replace(os.sep, "/")
        except ValueError:  # different drive on Windows
            script = os.path.basename(script)
    args = [os.path.basename(a) if os.path.isabs(a) else a for a in sys.argv[1:]]
    return " ".join(["python", script, *args])


def _git_commit():
    import subprocess
    try:
        out = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, timeout=5)
        return out.stdout.strip() or "unknown"
    except (OSError, subprocess.SubprocessError):
        return "unknown"


def write_summary(path, bench_id, command, machine, cells):
    """Merge this bench's deterministic cells into the versioned summary artifact.

    One file carries several benches: the entry for `bench_id` is replaced and
    the other entries are preserved (beir and longmemeval write the same JSON).
    `machine` fields are unioned across runs of the same host.
    """
    data = {}
    if os.path.exists(path):
        with open(path, encoding="utf-8") as fh:
            data = json.load(fh)
    data["schema"] = 1
    data["fecha"] = time.strftime("%Y-%m-%d")
    data.setdefault("maquina", {}).update(machine)
    data["commit"] = _git_commit()
    data.setdefault("comandos", {})[bench_id] = command
    data.setdefault("celdas", {})[bench_id] = cells
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        json.dump(data, fh, indent=2)
    print(f"Summary written to {path}")


# ---------------------------------------------------------------------------
# 8. Main
# ---------------------------------------------------------------------------

def main():
    parser = argparse.ArgumentParser(description="BEIR/MTEB recall@k vs sqlite-vec (BENCH-02)")
    parser.add_argument("--dataset", type=str, default="scifact",
                        help=f"Dataset (available: {', '.join(DATASETS)})")
    parser.add_argument("--split", type=str, default="test", help="Dataset split (scifact: test)")
    parser.add_argument("--model", type=str, default="all-MiniLM-L6-v2", help="Embedding model (local ONNX)")
    parser.add_argument("--k", type=int, default=10, help="Headline k for the summary table (recall@k always reports 1/10/100)")
    parser.add_argument("--top-k", type=int, default=100, help="Retrieval depth per query")
    parser.add_argument("--engines", type=str, default="vanta,sqlite-vec",
                        help="Comma-separated: vanta,sqlite-vec,pgvector (pgvector requires psycopg, pgvector and PGVECTOR_DSN)")
    parser.add_argument("--limit-queries", type=int, default=0, help="Subsample N queries (0 = all; sampled with --seed)")
    parser.add_argument("--seed", type=int, default=42, help="Sampling seed (declared in the reproducible command)")
    parser.add_argument("--dataset-dir", type=str, default=os.path.join("benchmarks", "datasets"), help="Dataset cache dir")
    parser.add_argument("--json-output", type=str,
default=os.path.join("metricas", "benchmarks", "beir_recall_report.json"), help="JSON report path (metricas/ landing zone)")
    parser.add_argument("--summary-out", type=str, default=None,
                        help="Versioned summary artifact (deterministic cells only; merged into an existing JSON)")
    parser.add_argument("--batch-size", type=int, default=64, help="Embedding batch size")
    parser.add_argument("--streaming", action="store_true",
                        help="Interleave put_batch_raw with filtered queries (QPS under a growing index)")
    parser.add_argument("--no-filter-profile", action="store_true",
                        help="Skip the 1/5/10/50/100%% metadata-filter profile (VantaDB)")
    parser.add_argument("--self-test", action="store_true", help="Offline self-test (recall math + parser + sampler) and exit")
    args = parser.parse_args()

    # FIND-315: force the HNSW path for VantaDB searches in this bench. The
    # default flat_threshold (10,000) routes Scifact's 5,183-node corpus to
    # the exact flat scan, so the published recall measured brute force, not
    # the graph. 0 disables the flat path (src/config.rs); an explicit
    # operator-provided value is respected (setdefault), and the JSON report
    # below declares threshold + mode from this same env var.
    bench_forced_flat_threshold = "VANTADB_FLAT_THRESHOLD" not in os.environ
    os.environ.setdefault("VANTADB_FLAT_THRESHOLD", "0")

    if args.self_test:
        sys.exit(run_self_test())

    if args.dataset not in DATASETS:
        raise SystemExit(f"ERROR: unknown dataset '{args.dataset}' (available: {list(DATASETS)})")
    if args.model not in MODELS:
        raise SystemExit(f"ERROR: unknown model '{args.model}' (available: {list(MODELS)})")

    requested = [e.strip().lower() for e in args.engines.split(",") if e.strip()]
    engines = resolve_engines(requested)

    print("=" * 60)
    print("   BEIR/MTEB recall@k benchmark (BENCH-02)                 ")
    print("=" * 60)
    print(f"Dataset  : {args.dataset} (split={args.split})")
    print(f"Model    : {args.model} (ONNX local)")
    print(f"Engines  : {', '.join(engines) or '(none)'}")
    print(f"Seed     : {args.seed} | top-k: {args.top_k} | limit-queries: {args.limit_queries or 'all'}")
    print("=" * 60)

    corpus, queries, qrels, digests = load_beir(args.dataset, args.split, args.dataset_dir)
    queries, _ = sample_queries(queries, args.limit_queries, args.seed)
    relevant = [qrels[str(q["_id"])] for q in queries]
    corpus_ids = [str(d["_id"]) for d in corpus]
    id_to_idx = {cid: i for i, cid in enumerate(corpus_ids)}
    # map qrels ids -> corpus indices (all present by construction; defensive filter)
    relevant_idx = [set(id_to_idx[c] for c in rel if c in id_to_idx) for rel in relevant]

    print(f"Corpus: {len(corpus)} docs | Eval queries: {len(queries)} | "
          f"Relevant per query: {np.mean([len(r) for r in relevant_idx]):.2f} avg")

    sess, tok, model_spec = load_embedder(args.model, root=".")
    print("Embedding corpus...")
    corpus_vecs = embed_texts(sess, tok, [doc_text(d) for d in corpus], model_spec["dim"], args.batch_size)
    print("Embedding queries...")
    query_vecs = embed_texts(sess, tok, [str(q["text"]) for q in queries], model_spec["dim"], args.batch_size)

    k_values = sorted({1, 10, 100, args.k})
    workdir = tempfile.mkdtemp(prefix="beir_bench_")
    results = []
    try:
        print("\nExact kNN (numpy) — ceiling row...")
        preds, qms, ing = exact_knn(corpus_vecs, query_vecs, args.top_k)
        exact_preds = preds
        results.append(summarize("exact-knn", preds, qms, ing, relevant_idx, exact_preds, k_values, args.top_k))

        for name in engines:
            if name == "vanta":
                print("\nVantaDB...")
                preds, qms, ing, filtered, stream = bench_vanta(
                    corpus_vecs, query_vecs, args.top_k, workdir, relevant_idx,
                    filter_levels=not args.no_filter_profile, streaming=args.streaming,
                )
                extra = {"filtered": filtered, "streaming": stream}
            elif name == "pgvector":
                print("\npgvector...")
                pg_out = bench_pgvector(corpus_vecs, query_vecs, args.top_k, workdir)
                if pg_out is None:
                    continue
                preds, qms, ing, extra = pg_out
            else:
                print("\nsqlite-vec...")
                preds, qms, ing = bench_sqlite_vec(corpus_vecs, query_vecs, args.top_k, workdir)
                extra = None
            results.append(summarize(name, preds, qms, ing, relevant_idx, exact_preds, k_values, args.top_k, extra))
    finally:
        shutil.rmtree(workdir, ignore_errors=True)
        gc.collect()

    # --- summary table (markdown) ---
    kcols = [k for k in k_values if k <= args.top_k]
    header = "| Engine | " + " | ".join(f"recall@{k} (qrels)" for k in kcols) + \
             " | nDCG@10 | " + " | ".join(f"index-recall@{k}" for k in kcols) + \
             " | ingest (s) | q p50 (ms) | q p99 (ms) |"
    sep = "|" + "---|" * (1 + len(kcols) + 1 + len(kcols) + 3)
    print("\n" + header)
    print(sep)
    for r in results:
        rec = " | ".join(f"{r['recall_at_k'][str(k)]:.4f}" for k in kcols)
        idx = " | ".join(f"{r['index_recall_at_k'].get(str(k), float('nan')):.4f}" for k in kcols)
        print(f"| {r['engine']} | {rec} | {r['ndcg_at_10']:.4f} | {idx} | "
              f"{r['ingest_s']:.2f} | {r['query_p50_ms']:.3f} | {r['query_p99_ms']:.3f} |")

    # --- filtered/streaming profile table (FIND-679) ---
    for r in results:
        if r.get("filtered"):
            print(f"\n| {r['engine']} filter | matched | QPS | p50 (ms) | p99 (ms) | recall@10 (qrels) | index-recall@10 |")
            print("|---|---|---|---|---|---|---|")
            for level, v in r["filtered"].items():
                print(f"| {level} {v['filter'] or '(none)'} | {v['matched_docs']} ({v['matched_pct']}%) | "
                      f"{v['qps']:.1f} | {v['query_p50_ms']:.3f} | {v['query_p99_ms']:.3f} | "
                      f"{v['recall_at_k_qrels']:.4f} ({v['judged_queries']} q) | {v['index_recall_at_k']:.4f} |")
        if r.get("streaming"):
            s = r["streaming"]
            print(f"\n[{r['engine']}] streaming {s['filter']}: {s['query_n']} queries interleaved "
                  f"(chunk {s['insert_chunk']}) -> QPS {s['qps']:.1f} | p50 {s['query_p50_ms']:.3f} ms | "
                  f"p99 {s['query_p99_ms']:.3f} ms | wall ingest {s['wall_ingest_s']:.2f} s")

    # --- JSON report ---
    try:
        import importlib.metadata as md
        import vantadb
        vantadb_version = getattr(vantadb, "__version__", None) or md.version("vantadb-py")
    except Exception:
        vantadb_version = "unknown"
    try:
        import importlib.metadata as md
        sqlite_vec_version = md.version("sqlite-vec")
    except Exception:
        sqlite_vec_version = "not-installed"
    flat_env = os.environ.get("VANTADB_FLAT_THRESHOLD")
    if flat_env is None:
        flat_threshold, flat_env_source = 10000, "default(src/config.rs:347)"
    else:
        try:
            flat_threshold = int(flat_env)
            # FIND-315 round 1: provenance must not credit the operator with
            # the value this harness forced when the env was unset.
            flat_env_source = (
                "bench-default:FIND-315"
                if bench_forced_flat_threshold
                else "env:VANTADB_FLAT_THRESHOLD"
            )
        except ValueError:
            flat_threshold, flat_env_source = 10000, "default(invalid env ignored)"
    search_mode = "flat-exact" if len(corpus) <= flat_threshold else "hnsw"
    report = {
        "benchmark": "beir_recall_bench",
        "task": "BENCH-02",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%S"),
        "dataset": {
            "name": (f"mteb/{args.dataset}" if "base" not in DATASETS[args.dataset] else args.dataset),
            "kind": ("beir" if "base" not in DATASETS[args.dataset] else "local-composite"),
            "split": args.split,
            "reference": DATASETS[args.dataset]["reference"],
            "license": DATASETS[args.dataset]["license"],
            "qrels_source": DATASETS[args.dataset].get("qrels_source", f"{args.dataset}/{args.split}"),
            "corpus_size": len(corpus),
            "eval_queries": len(queries),
            "files_sha256": digests,
        },
        "model": {
            "id": args.model,
            "rev": model_spec["rev"],
            "dim": model_spec["dim"],
            "max_seq": model_spec["max_seq"],
            "pooling": "mean",
            "normalized": True,
        },
        "protocol": {"seed": args.seed, "top_k": args.top_k, "k_values": kcols,
                     "metric": "recall@k vs qrels (MTEB/TREC: |top-k ∩ relevant| / |relevant|)",
                     "filtered_levels": [] if args.no_filter_profile else list(FILTER_LEVELS),
                     "streaming": bool(args.streaming)},
        "environment": {
            "os": platform.platform(),
            "cpu": platform.processor(),
            "ram_gb": round(psutil.virtual_memory().total / 1024**3, 2),
            "python": platform.python_version(),
            "vantadb_py": vantadb_version,
            "sqlite_vec": sqlite_vec_version,
            "psycopg": _pkg_version("psycopg"),
            "pgvector": _pkg_version("pgvector"),
        },
        "engine_config": {
            # VantaDB routes to the flat exact scan when nodes <= flat_threshold
            # (src/index/search/neighbors.rs); default 10,000 (src/config.rs:347,1430),
            # VANTADB_FLAT_THRESHOLD=0 disables the flat path (always HNSW).
            "vanta_flat_threshold": flat_threshold,
            "vanta_flat_threshold_source": flat_env_source,
            "vanta_search_mode_at_corpus_size": search_mode,
        },
        "results": results,
    }
    out_path = args.json_output
    os.makedirs(os.path.dirname(out_path) or ".", exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=2)
    print(f"\nJSON report written to {out_path}")

    if args.summary_out:
        write_summary(
            args.summary_out,
            summary_bench_id(args.dataset),
            _command_line(),
            report["environment"],
            summary_cells(report),
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
