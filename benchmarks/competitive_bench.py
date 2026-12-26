#!/usr/bin/env python3
"""
VantaDB Competitive Benchmark Suite (T3.2)
Compares VantaDB, LanceDB, and ChromaDB on performance (Ingestion, Read Latency, QPS, Recall, RSS Memory).
Supports glove-100-angular, sift-128-euclidean, and synthetic datasets.

=== Measurement-methodology notes (read before comparing numbers) ===

1. INGEST TIMER = PUT/ADD/UPLOAD CALLS + FLUSH ONLY; setup is timed
   separately for every engine. The measured region contains exactly the
   insert calls (+ `db.flush()` for VantaDB); client construction, collection
   creation and Python-side payload preparation run BEFORE the timer and are
   reported as `setup_time_ms` — no engine pays another's setup inside its
   ingest number, and no engine's setup is invisible either (FIND-253). Every insert chunk is kept below the engine's
   incremental threshold (1000 nodes — InsertMode::Auto,
   src/storage/engine/ops.rs:50-59): a chunk >= 1000 nodes makes the SDK
   rebuild the vector index INSIDE `put_batch_raw`
   (src/sdk/api/memory.rs:721-723, 766-768), which the explicit
   `db.rebuild_index()` in the Index timer would then repeat — the same index
   built twice per run. `--batch-size` is clamped to 999 for this reason
   (0/negative = default 999): the harness cannot double-build by construction.
   Known, non-duplicated cost inside the ingest region: the SDK rebuilds
   derived/text/sparse indexes on EVERY `put_batch_raw` call
   (src/sdk/api/memory.rs:776-778), so the chunked path pays n/999 of those
   rebuilds — the real cost of this API path, not a double count.
   Historical: runs before 2026-10-04 used `--batch-size 0` (single call, the
   double build above) and are NOT directly comparable — see git history.

2. PRE-REGRESSION BASELINE IS NOT DIRECTLY COMPARABLE.
   The 3,157 QPS / 2,196 ms baseline (git diff 1235830e on this file:
   +152/-29 lines) measured different work: no cosine normalization
   (`np.linalg.norm`), no JIT ground-truth (compute_ground_truth), no warmup,
   and no median-of-3 iterations. Any comparison against those numbers is
   approximate only.

3. WINDOWS TEARDOWN (FIND-72) — every local DB teardown path uses
   shutil.rmtree(..., ignore_errors=True). Windows keeps file locks
   (WinError 32) on recently-closed DB handles (VantaDB, LanceDB, ChromaDB,
   Qdrant embedded, Milvus lite); without ignore_errors a stale lock crashes
   teardown. Cleanup dirs are regenerable scratch.
"""

import argparse
import gc
import json
import os
import platform
import re
import shutil
import statistics
import tempfile
import time
import urllib.request
import sys

# 1. Environment and dependency check
MISSING_DEPS = []
for dep in ["numpy", "h5py", "lancedb", "chromadb", "psutil", "tabulate"]:
    try:
        __import__(dep)
    except ImportError:
        MISSING_DEPS.append(dep)

if MISSING_DEPS:
    print("=" * 60)
    print("ERROR: Missing Python dependencies required for this benchmark:")
    for dep in MISSING_DEPS:
        print(f"  - {dep}")
    print("\nPlease install them using the following command:")
    print(f"  pip install {' '.join(MISSING_DEPS)}")
    print("=" * 60)
    sys.exit(1)

import numpy as np
import h5py
import lancedb
import chromadb
import psutil
from tabulate import tabulate

# Optional engines (PERF-03 competitive extension): no-docker embedded modes.
# Each guarded so a missing client never breaks the whole suite; missing engines
# are skipped at runtime and reported as "not measured" in the honest table.
try:
    from qdrant_client import QdrantClient
    from qdrant_client.models import Distance, VectorParams, PointStruct
    HAS_QDRANT = True
except ImportError:
    HAS_QDRANT = False

try:
    from pymilvus import MilvusClient
    from pymilvus.milvus_client import IndexParams
    HAS_MILVUS = True
except ImportError:
    HAS_MILVUS = False

# Optional external engine (FIND-314): PostgreSQL + pgvector via psycopg v3.
# NOT part of the default no-docker engine set; requires an operator-managed
# PostgreSQL instance with the pgvector extension and PGVECTOR_DSN configured.
try:
    import psycopg
    from pgvector.psycopg import register_vector
    HAS_PGVECTOR = True
except ImportError:
    psycopg = None
    register_vector = None
    HAS_PGVECTOR = False

try:
    import vantadb
except ImportError:
    print("ERROR: 'vantadb' is not installed.")
    print("Install it from PyPI (standalone, no Rust build required):")
    print("  pip install vantadb-py")
    print("Full benchmark dependencies: pip install -r benchmarks/requirements.txt")
    print("Or for local development against the source tree:")
    print("  maturin develop --manifest-path vantadb-python/Cargo.toml --release")
    sys.exit(1)


# 2. Memory tracking utility
PROCESS = psutil.Process()

def get_current_rss():
    """Returns the current RSS memory of the process in MB."""
    gc.collect()
    return PROCESS.memory_info().rss / (1024.0 * 1024.0)


# 3. Dataset Downloader and Reader
DATASET_URLS = {
    "glove-100-angular": "http://ann-benchmarks.com/glove-100-angular.hdf5",
    "sift-128-euclidean": "http://ann-benchmarks.com/sift-128-euclidean.hdf5",
}

def download_progress(block_num, block_size, total_size):
    read_so_far = block_num * block_size
    if total_size > 0:
        percent = min(100.0, read_so_far * 100.0 / total_size)
        sys.stdout.write(f"\rDownloading dataset... {percent:5.1f}% [{read_so_far / (1024*1024):.1f}MB / {total_size / (1024*1024):.1f}MB]")
        sys.stdout.flush()
    else:
        sys.stdout.write(f"\rDownloading dataset... {read_so_far / (1024*1024):.1f}MB")
        sys.stdout.flush()

def load_dataset(dataset_name, dataset_dir, max_size, max_queries):
    """Loads GloVe/SIFT from local/downloaded HDF5, or falls back to synthetic data."""
    if dataset_name not in DATASET_URLS:
        print(f"Dataset '{dataset_name}' not in standard ann-benchmarks list. Generating synthetic fallback...")
        return generate_synthetic_data(128, max_size, max_queries, metric="euclidean")

    os.makedirs(dataset_dir, exist_ok=True)
    filepath = os.path.join(dataset_dir, f"{dataset_name}.hdf5")

    if not os.path.exists(filepath):
        url = DATASET_URLS[dataset_name]
        print(f"Dataset '{dataset_name}' not found locally at {filepath}.")
        print(f"Initiating download from: {url}")
        try:
            urllib.request.urlretrieve(url, filepath, download_progress)
            print("\nDownload complete.")
        except Exception as e:
            print(f"\nERROR: Failed to download dataset: {e}")
            print("Falling back to synthetic dataset generation...")
            dim = 100 if "glove" in dataset_name else 128
            metric = "cosine" if "glove" in dataset_name else "euclidean"
            return generate_synthetic_data(dim, max_size, max_queries, metric)

    print(f"Loading dataset from HDF5 file: {filepath}...")
    try:
        with h5py.File(filepath, "r") as f:
            train_all = f["train"]
            test_all = f["test"]
            
            n_train = min(len(train_all), max_size)
            n_test = min(len(test_all), max_queries)
            
            train_vectors = np.array(train_all[:n_train], dtype=np.float32)
            test_vectors = np.array(test_all[:n_test], dtype=np.float32)
            
            metric = "cosine" if "glove" in dataset_name else "euclidean"
            
            # Normalize vectors for cosine metric (ann-benchmarks HDF5 stores raw vectors)
            if metric == "cosine":
                train_norms = np.linalg.norm(train_vectors, axis=1, keepdims=True)
                train_vectors = np.divide(train_vectors, train_norms, out=train_vectors, where=train_norms > 0)
                test_norms = np.linalg.norm(test_vectors, axis=1, keepdims=True)
                test_vectors = np.divide(test_vectors, test_norms, out=test_vectors, where=test_norms > 0)
            
            # If we load a subset of vectors, we MUST compute exact ground truth because the HDF5 pre-computed
            # neighbors are based on the full 1M+ dataset, which might contain closest items that we didn't load.
            if n_train < len(train_all):
                print(f"Dataset subset loaded ({n_train}/{len(train_all)}). Computing local ground truth for queries...")
                neighbors = compute_ground_truth(train_vectors, test_vectors, metric)
            else:
                print("Using pre-computed ground truth from HDF5...")
                neighbors = np.array(f["neighbors"][:n_test], dtype=np.int32)
                
            return train_vectors, test_vectors, neighbors, metric
    except Exception as e:
        print(f"ERROR reading HDF5: {e}. Falling back to synthetic...")
        dim = 100 if "glove" in dataset_name else 128
        metric = "cosine" if "glove" in dataset_name else "euclidean"
        return generate_synthetic_data(dim, max_size, max_queries, metric)

def generate_synthetic_data(dim, size, queries, metric):
    """Generates normalized synthetic vectors and calculates exact ground truth."""
    print(f"Generating synthetic dataset ({size} vectors, {dim}d, metric={metric})...")
    np.random.seed(42)  # D2: fixed seed for reproducibility
    # Ingest vectors
    train_vectors = np.random.uniform(-1.0, 1.0, (size, dim)).astype(np.float32)
    # Query vectors
    test_vectors = np.random.uniform(-1.0, 1.0, (queries, dim)).astype(np.float32)

    # Normalize to unit length for cosine/angular distance evaluation
    if metric == "cosine":
        train_norms = np.linalg.norm(train_vectors, axis=1, keepdims=True)
        train_vectors = np.divide(train_vectors, train_norms, out=train_vectors, where=train_norms > 0)
        
        test_norms = np.linalg.norm(test_vectors, axis=1, keepdims=True)
        test_vectors = np.divide(test_vectors, test_norms, out=test_vectors, where=test_norms > 0)

    neighbors = compute_ground_truth(train_vectors, test_vectors, metric)
    return train_vectors, test_vectors, neighbors, metric

def compute_ground_truth(train_vectors, test_vectors, metric, top_k=100):
    """Computes exact neighbors (indices) for test_vectors against train_vectors."""
    print(f"Computing exact neighbors via brute-force numpy (top_k={top_k})...")
    neighbors = []
    
    # Process queries in batches to avoid high memory usage for large sizes
    batch_size = 100
    for i in range(0, len(test_vectors), batch_size):
        q_batch = test_vectors[i : i + batch_size]
        
        if metric == "cosine":
            # Cosine similarity = dot product of normalized vectors
            # Distance = 1 - similarity. So we want to maximize dot product (minimize distance).
            dots = np.dot(q_batch, train_vectors.T) # shape: (batch_size, train_size)
            # Find indices of largest elements
            indices = np.argpartition(-dots, top_k, axis=1)[:, :top_k]
            # Sort partition
            for row_idx, row in enumerate(indices):
                sorted_idx = row[np.argsort(-dots[row_idx, row])]
                neighbors.append(sorted_idx)
        else:
            # Euclidean distance: ||a - b||^2 = ||a||^2 + ||b||^2 - 2<a, b>
            q_sq = np.sum(q_batch ** 2, axis=1, keepdims=True)
            t_sq = np.sum(train_vectors ** 2, axis=1, keepdims=True).T
            dists = q_sq + t_sq - 2 * np.dot(q_batch, train_vectors.T)
            indices = np.argpartition(dists, top_k, axis=1)[:, :top_k]
            for row_idx, row in enumerate(indices):
                sorted_idx = row[np.argsort(dists[row_idx, row])]
                neighbors.append(sorted_idx)
                
    return np.array(neighbors, dtype=np.int32)


# 4. Engine Benchmark Functions

# Engine InsertMode::Auto threshold (src/storage/engine/ops.rs:50-59): a batch
# with >= this many nodes makes the SDK rebuild the vector index inside
# put_batch_raw (src/sdk/api/memory.rs:721-723, 766-768) — which the explicit
# rebuild_index() would then repeat (double build).
INCREMENTAL_THRESHOLD = 1000


def effective_chunk_size(batch_size):
    """Chunk size for put_batch_raw, always below INCREMENTAL_THRESHOLD.

    A chunk >= 1000 nodes triggers a full HNSW rebuild INSIDE put_batch_raw
    (InsertMode::Auto), which db.rebuild_index() would then build again
    (double build — see header comment, item 1). 0/negative = default.
    """
    if not batch_size or batch_size <= 0:
        return INCREMENTAL_THRESHOLD - 1
    return min(batch_size, INCREMENTAL_THRESHOLD - 1)


def bench_vantadb(db_path, train_vectors, test_vectors, ground_truth, metric, top_k, batch_size=0):
    print("\nBenchmarking VantaDB...")
    if os.path.exists(db_path):
        shutil.rmtree(db_path, ignore_errors=True)

    rss_start = get_current_rss()
    
    # 0. Setup — timed separately (setup_time_ms), as for every engine
    #    (FIND-253): opening the store here; the Python-side payloads below
    #    are harness bookkeeping built before any timer starts.
    _setup_start = time.perf_counter()
    db = vantadb.Client(db_path)
    
    # VantaDB configuration check: map metric
    # The default distance metric on instantiation maps to cosine. Let's pass the parameter if supported
    # or rely on standard config.
    namespace = "bench"
    # PERF: batch insert via put_batch_raw with zero-copy numpy array (~50-300x vs per-vector put())
    n = len(train_vectors)
    keys = [f"doc-{i}" for i in range(n)]
    payloads = [f"Payload metadata entry for vector number {i}" for i in range(n)]
    metadatas = [{"index": i} for i in range(n)]
    # FIND-253 round 1: the payload preparation above is setup work (same
    # category as the other engines' tolist dicts) — count it in setup_time
    # instead of leaving it in neither timer.
    setup_time = time.perf_counter() - _setup_start

    def _put(vectors_chunk, keys_chunk, payloads_chunk, metadatas_chunk):
        db.put_batch_raw(
            vectors=vectors_chunk,  # numpy float32 ndarray (zero-copy via PyBuffer)
            keys=keys_chunk,
            payloads=payloads_chunk,
            metadatas=metadatas_chunk,
            namespaces=[namespace] * len(keys_chunk),
        )

    # 1. Ingestion — measured region: the chunked put_batch_raw calls + flush only.
    #    effective_chunk_size() keeps every call < 1000 nodes, so no hidden HNSW
    #    rebuild can run inside this timer (header item 1).
    chunk = effective_chunk_size(batch_size)
    start_time = time.perf_counter()
    for i in range(0, n, chunk):
        end = min(i + chunk, n)
        _put(
            train_vectors[i:end],
            keys[i:end],
            payloads[i:end],
            metadatas[i:end],
        )
    db.flush()
    ingest_time = time.perf_counter() - start_time
    rss_after_ingest = get_current_rss()

    # 2. Index Rebuild — exactly ONE full vector-index build: the chunked inserts
    #    above update the index incrementally; this is the canonical build the
    #    Index column reports.
    start_index = time.perf_counter()
    db.rebuild_index()
    index_time = time.perf_counter() - start_index
    rss_after_index = get_current_rss()

    # 3. Warm-up: 10 queries (not measured) — D3
    warmup_count = min(10, len(test_vectors))
    for q in test_vectors[:warmup_count]:
        db.search(
            namespace=namespace,
            query_vector=q.tolist(),
            top_k=top_k,
            distance_metric=metric
        )

    # 4. Queries
    query_times = []
    predictions = []
    
    for q in test_vectors:
        t_start = time.perf_counter()
        results = db.search(
            namespace=namespace,
            query_vector=q.tolist(),
            top_k=top_k,
            distance_metric=metric
        )
        duration = (time.perf_counter() - t_start) * 1000.0 # ms
        query_times.append(duration)
        
        # Parse result indices — VantaSearchHit has `.key` / `.id`
        pred_ids = []
        for item in results:
            try:
                key = item.key if hasattr(item, 'key') else item.get('key', '')
                idx = int(key.split('-')[1])
                pred_ids.append(idx)
            except Exception:
                pass
        predictions.append(pred_ids)

    db.close()
    
    # Calculate Recall
    recalls = []
    for pred, gt in zip(predictions, ground_truth):
        gt_set = set(gt[:top_k])
        matches = len(set(pred).intersection(gt_set))
        recalls.append(matches / top_k)
        
    avg_recall = np.mean(recalls)
    p50 = np.percentile(query_times, 50)
    p95 = np.percentile(query_times, 95)
    p99 = np.percentile(query_times, 99)
    qps = len(test_vectors) / (sum(query_times) / 1000.0)

    # Clean storage
    shutil.rmtree(db_path, ignore_errors=True)

    return {
        "engine": "VantaDB",
        "ingest_throughput": len(train_vectors) / ingest_time,
        "setup_time_ms": setup_time * 1000.0,
        "index_time_ms": index_time * 1000.0,
        "query_p50_ms": p50,
        "query_p99_ms": p99,
        "qps": qps,
        "recall_at_k": avg_recall,
        "mem_peak_rss_mb": max(rss_after_ingest, rss_after_index),
        "mem_leak_rss_mb": rss_after_index - rss_start
    }


def bench_lancedb(db_path, train_vectors, test_vectors, ground_truth, metric, top_k):
    print("\nBenchmarking LanceDB...")
    if os.path.exists(db_path):
        shutil.rmtree(db_path, ignore_errors=True)

    rss_start = get_current_rss()
    
    # 0. Setup — timed separately as for every engine (FIND-253): connect +
    #    Python-side payload preparation (the tolist dicts) run BEFORE the
    #    ingest timer; create_table below is the ingest call itself.
    setup_start = time.perf_counter()
    db = lancedb.connect(db_path)
    data = [{"vector": vec.tolist(), "id": int(i)} for i, vec in enumerate(train_vectors)]
    setup_time = time.perf_counter() - setup_start

    # 1. Ingestion
    start_time = time.perf_counter()
    tbl = db.create_table("vectors", data=data, mode="overwrite")
    ingest_time = time.perf_counter() - start_time
    rss_after_ingest = get_current_rss()

    # 2. Index Creation (IVF-PQ/Vector index to ensure fair index-to-index search)
    # LanceDB defaults to brute-force unless index is explicitly created.
    # Recommended sizes for indexing is typically >256 vectors.
    start_index = time.perf_counter()
    if len(train_vectors) >= 512:
        # Create IVF-PQ index. Partitions and sub-vectors based on dataset scale.
        num_partitions = min(256, max(16, len(train_vectors) // 64))
        dim = train_vectors.shape[1]
        num_sub_vectors = 8
        if dim % 8 != 0:
            for d in [4, 5, 10, 2, 20, 25, 50]:
                if dim % d == 0:
                    num_sub_vectors = d
                    break
        # Full-precision HNSW graph (no PQ compression): same category as the
        # VantaDB/Qdrant HNSW cells. IVF-PQ (lossy) understates LanceDB here —
        # measured 23.30% recall@10 on 2026-10-30 with PQ-8 (kept as reference).
        tbl.create_index(
            metric="cosine" if metric == "cosine" else "l2",
            num_partitions=num_partitions,
            num_sub_vectors=num_sub_vectors,
            index_type="IVF_HNSW_FLAT",
        )
    index_time = time.perf_counter() - start_index
    rss_after_index = get_current_rss()

    # 3. Warm-up: 10 queries (not measured) — D3
    warmup_count = min(10, len(test_vectors))
    for q in test_vectors[:warmup_count]:
        tbl.search(q.tolist()).metric("cosine" if metric == "cosine" else "l2").nprobes(32).limit(top_k).to_list()

    # 4. Queries
    query_times = []
    predictions = []
    
    for q in test_vectors:
        t_start = time.perf_counter()
        results = tbl.search(q.tolist()).metric("cosine" if metric == "cosine" else "l2").nprobes(32).limit(top_k).to_list()
        duration = (time.perf_counter() - t_start) * 1000.0 # ms
        query_times.append(duration)
        
        pred_ids = [int(item['id']) for item in results]
        predictions.append(pred_ids)

    # Close/garbage collect lance connections
    del tbl
    del db
    gc.collect()

    # Calculate Recall
    recalls = []
    for pred, gt in zip(predictions, ground_truth):
        gt_set = set(gt[:top_k])
        matches = len(set(pred).intersection(gt_set))
        recalls.append(matches / top_k)
        
    avg_recall = np.mean(recalls)
    p50 = np.percentile(query_times, 50)
    p95 = np.percentile(query_times, 95)
    p99 = np.percentile(query_times, 99)
    qps = len(test_vectors) / (sum(query_times) / 1000.0)

    # Clean storage
    shutil.rmtree(db_path, ignore_errors=True)

    return {
        "engine": "LanceDB",
        "ingest_throughput": len(train_vectors) / ingest_time,
        "setup_time_ms": setup_time * 1000.0,
        "index_time_ms": index_time * 1000.0,
        "query_p50_ms": p50,
        "query_p99_ms": p99,
        "qps": qps,
        "recall_at_k": avg_recall,
        "mem_peak_rss_mb": max(rss_after_ingest, rss_after_index),
        "mem_leak_rss_mb": rss_after_index - rss_start
    }


def bench_chromadb(db_path, train_vectors, test_vectors, ground_truth, metric, top_k):
    print("\nBenchmarking ChromaDB...")
    if os.path.exists(db_path):
        shutil.rmtree(db_path, ignore_errors=True)

    rss_start = get_current_rss()
    
    # 0. Setup — timed separately as for every engine (FIND-253): persistent
    #    client + collection creation run BEFORE the ingest timer.
    setup_start = time.perf_counter()
    client = chromadb.PersistentClient(path=db_path)
    
    # Map space metric
    space = "cosine" if metric == "cosine" else "l2"
    collection = client.create_collection(
        name="vectors",
        metadata={"hnsw:space": space}
    )
    # FIND-253 round 1: ids/documents are Python-side prep — build them once
    # here (setup), like the other engines' payload prep; only the per-batch
    # tolist() conversion stays inside the ingest timer (unavoidable at add).
    _ids_all = [str(i) for i in range(len(train_vectors))]
    _docs_all = [f"Doc_{i}" for i in range(len(train_vectors))]
    setup_time = time.perf_counter() - setup_start

    # 1. Ingestion (Index built automatically as metadata gets added to HNSW)
    start_time = time.perf_counter()
    
    # Ingest in batches to prevent gRPC/memory limits in Chroma's wrapper
    batch_size = 1000
    for idx in range(0, len(train_vectors), batch_size):
        end_idx = min(idx + batch_size, len(train_vectors))
        ids = _ids_all[idx:end_idx]
        vectors_list = train_vectors[idx:end_idx].tolist()
        documents = _docs_all[idx:end_idx]
        collection.add(
            ids=ids,
            embeddings=vectors_list,
            documents=documents
        )
        
    ingest_time = time.perf_counter() - start_time
    rss_after_ingest = get_current_rss()
    
    # Chroma handles indexing during inserts (incremental HNSW), 
    # so we measure indexing time as 0 or part of ingestion.
    index_time = 0.0 
    rss_after_index = get_current_rss()

    # 3. Warm-up: 10 queries (not measured) — D3
    warmup_count = min(10, len(test_vectors))
    for q in test_vectors[:warmup_count]:
        collection.query(
            query_embeddings=[q.tolist()],
            n_results=top_k
        )

    # 4. Queries
    query_times = []
    predictions = []
    
    for q in test_vectors:
        t_start = time.perf_counter()
        results = collection.query(
            query_embeddings=[q.tolist()],
            n_results=top_k
        )
        duration = (time.perf_counter() - t_start) * 1000.0 # ms
        query_times.append(duration)
        
        # Parse IDs
        pred_ids = [int(x) for x in results['ids'][0]] if results['ids'] else []
        predictions.append(pred_ids)

    # Clean Chroma references
    del collection
    del client
    gc.collect()

    # Calculate Recall
    recalls = []
    for pred, gt in zip(predictions, ground_truth):
        gt_set = set(gt[:top_k])
        matches = len(set(pred).intersection(gt_set))
        recalls.append(matches / top_k)
        
    avg_recall = np.mean(recalls)
    p50 = np.percentile(query_times, 50)
    p95 = np.percentile(query_times, 95)
    p99 = np.percentile(query_times, 99)
    qps = len(test_vectors) / (sum(query_times) / 1000.0)

    # Clean storage
    shutil.rmtree(db_path, ignore_errors=True)

    return {
        "engine": "ChromaDB",
        "ingest_throughput": len(train_vectors) / ingest_time,
        "setup_time_ms": setup_time * 1000.0,
        "index_time_ms": index_time * 1000.0,
        "query_p50_ms": p50,
        "query_p99_ms": p99,
        "qps": qps,
        "recall_at_k": avg_recall,
        "mem_peak_rss_mb": max(rss_after_ingest, rss_after_index),
        "mem_leak_rss_mb": rss_after_index - rss_start
    }


def bench_qdrant(db_path, train_vectors, test_vectors, ground_truth, metric, top_k):
    """Qdrant in embedded local mode (QdrantClient(path=...)) — NO docker, same HW.

    This is the honest replacement for the old "we don't benchmark Qdrant" gap:
    Qdrant's local/persistent mode runs in-process, so it is directly comparable
    to VantaDB/LanceDB/ChromaDB without a server or container.
    """
    if not HAS_QDRANT:
        print("\n[SKIP] Qdrant not measured: qdrant_client not installed.")
        return None
    print("\nBenchmarking Qdrant (embedded local mode, no docker)...")
    if os.path.exists(db_path):
        shutil.rmtree(db_path, ignore_errors=True)

    rss_start = get_current_rss()
    dim = train_vectors.shape[1]
    distance = Distance.COSINE if metric == "cosine" else Distance.EUCLID

    # 0. Setup — timed separately as for every engine (FIND-253): client +
    #    collection creation + Python-side point preparation (tolist/PointStruct)
    #    run BEFORE the ingest timer; upload_points below is the ingest call.
    setup_start = time.perf_counter()
    client = QdrantClient(path=db_path)
    client.recreate_collection(
        collection_name="vectors",
        vectors_config=VectorParams(size=dim, distance=distance),
    )
    points = [
        PointStruct(id=int(i), vector=train_vectors[i].tolist(), payload={"index": i})
        for i in range(len(train_vectors))
    ]
    setup_time = time.perf_counter() - setup_start

    # 1. Ingestion (HNSW is built incrementally during upload — no separate rebuild timer)
    start_time = time.perf_counter()
    client.upload_points(collection_name="vectors", points=points, wait=True)
    ingest_time = time.perf_counter() - start_time
    rss_after_ingest = get_current_rss()

    # Qdrant indexes during upload; separate index time not measured (incremental == 0).
    index_time = 0.0
    rss_after_index = get_current_rss()

    # 3. Warm-up: 10 queries (not measured)
    warmup_count = min(10, len(test_vectors))
    for q in test_vectors[:warmup_count]:
        client.query_points("vectors", query=q.tolist(), limit=top_k)

    # 4. Queries
    query_times = []
    predictions = []
    for q in test_vectors:
        t_start = time.perf_counter()
        hits = client.query_points("vectors", query=q.tolist(), limit=top_k)
        duration = (time.perf_counter() - t_start) * 1000.0
        query_times.append(duration)
        predictions.append([int(p.id) for p in hits.points])

    client.close()
    del client
    gc.collect()

    recalls = []
    for pred, gt in zip(predictions, ground_truth):
        gt_set = set(int(x) for x in gt[:top_k])
        matches = len(set(pred).intersection(gt_set))
        recalls.append(matches / top_k)

    avg_recall = np.mean(recalls)
    p50 = np.percentile(query_times, 50)
    p95 = np.percentile(query_times, 95)
    p99 = np.percentile(query_times, 99)
    qps = len(test_vectors) / (sum(query_times) / 1000.0)

    shutil.rmtree(db_path, ignore_errors=True)

    return {
        "engine": "Qdrant",
        "ingest_throughput": len(train_vectors) / ingest_time,
        "setup_time_ms": setup_time * 1000.0,
        "index_time_ms": index_time * 1000.0,
        "query_p50_ms": p50,
        "query_p99_ms": p99,
        "qps": qps,
        "recall_at_k": avg_recall,
        "mem_peak_rss_mb": max(rss_after_ingest, rss_after_index),
        "mem_leak_rss_mb": rss_after_index - rss_start,
    }


def bench_milvus(db_path, train_vectors, test_vectors, ground_truth, metric, top_k):
    """Milvus-frugal via milvus-lite (embedded, no docker). Reproducible harness.

    Guardado por import: si `pymilvus`/`milvus-lite` no está instalado, la función
    devuelve None y el motor se marca "no medido" en la tabla honesta (PERF-03).
    """
    if not HAS_MILVUS:
        print("\n[SKIP] Milvus not measured: pymilvus (milvus-lite) not installed.")
        return None
    print("\nBenchmarking Milvus (milvus-lite embedded, no docker)...")
    # Unique temp dir per run: the embedded lite server keeps a Windows file lock
    # (WinError 32) that would block the next iteration if paths collided.
    work_dir = tempfile.mkdtemp(prefix="vanta_milvus_")
    db_uri = os.path.join(work_dir, "milvus.db")

    rss_start = get_current_rss()
    dim = train_vectors.shape[1]
    metric_type = "COSINE" if metric == "cosine" else "L2"

    # 0. Setup — timed separately as for every engine (FIND-253): client +
    #    collection creation + Python-side payload preparation.
    setup_start = time.perf_counter()
    client = MilvusClient(uri=db_uri)
    if client.has_collection("vectors"):
        client.drop_collection("vectors")
    client.create_collection(
        collection_name="vectors",
        dimension=dim,
        metric_type=metric_type,
    )
    data = [
        {"id": int(i), "vector": train_vectors[i].tolist(), "index_meta": i}
        for i in range(len(train_vectors))
    ]
    setup_time = time.perf_counter() - setup_start

    # 1. Ingestion
    start_time = time.perf_counter()
    client.insert(collection_name="vectors", data=data)
    client.flush(collection_name="vectors")
    ingest_time = time.perf_counter() - start_time
    rss_after_ingest = get_current_rss()

    # 2. Index creation (HNSW, comparable to the other engines).
    # pymilvus >=2.5 auto-creates a default index on create_collection and loads
    # the collection, so release + drop it first, then build an explicit HNSW
    # index (M=16, efConstruction=100).
    start_index = time.perf_counter()
    client.release_collection(collection_name="vectors")
    client.drop_index(collection_name="vectors", index_name="vector")
    index_params = IndexParams()
    index_params.add_index(
        field_name="vector",
        index_type="HNSW",
        metric_type=metric_type,
        params={"M": 16, "efConstruction": 100},
    )
    client.create_index(collection_name="vectors", index_params=index_params)
    index_time = time.perf_counter() - start_index
    rss_after_index = get_current_rss()

    # 3. Warm-up
    warmup_count = min(10, len(test_vectors))
    for q in test_vectors[:warmup_count]:
        client.search(collection_name="vectors", data=[q.tolist()], limit=top_k)

    # 4. Queries
    query_times = []
    predictions = []
    for q in test_vectors:
        t_start = time.perf_counter()
        res = client.search(collection_name="vectors", data=[q.tolist()], limit=top_k)
        duration = (time.perf_counter() - t_start) * 1000.0
        query_times.append(duration)
        pred_ids = [int(r["id"]) for r in res[0]]
        predictions.append(pred_ids)

    client.close()
    del client
    gc.collect()

    recalls = []
    for pred, gt in zip(predictions, ground_truth):
        gt_set = set(int(x) for x in gt[:top_k])
        matches = len(set(pred).intersection(gt_set))
        recalls.append(matches / top_k)

    avg_recall = np.mean(recalls)
    p50 = np.percentile(query_times, 50)
    p95 = np.percentile(query_times, 95)
    p99 = np.percentile(query_times, 99)
    qps = len(test_vectors) / (sum(query_times) / 1000.0)

    shutil.rmtree(work_dir, ignore_errors=True)

    return {
        "engine": "Milvus",
        "ingest_throughput": len(train_vectors) / ingest_time,
        "setup_time_ms": setup_time * 1000.0,
        "index_time_ms": index_time * 1000.0,
        "query_p50_ms": p50,
        "query_p99_ms": p99,
        "qps": qps,
        "recall_at_k": avg_recall,
        "mem_peak_rss_mb": max(rss_after_ingest, rss_after_index),
        "mem_leak_rss_mb": rss_after_index - rss_start,
    }


_PGVECTOR_TABLE_RE = re.compile(r"^[a-z_][a-z0-9_]*$")
_PGVECTOR_METRICS = {
    "cosine": ("<=>", "vector_cosine_ops"),
    "euclidean": ("<->", "vector_l2_ops"),
    "l2": ("<->", "vector_l2_ops"),
}


def _pgvector_sql(dim, metric, table_name="vanta_bench_vectors"):
    """Build validated SQL statements for the optional pgvector engine (FIND-314)."""
    if not isinstance(dim, int) or dim <= 0:
        raise ValueError(f"pgvector dim must be a positive int, got {dim!r}")
    if not _PGVECTOR_TABLE_RE.match(table_name):
        raise ValueError(f"Invalid pgvector table name: {table_name!r}")
    metric_key = str(metric).strip().lower()
    if metric_key not in _PGVECTOR_METRICS:
        raise ValueError(f"Unsupported pgvector metric: {metric!r}")
    op, opclass = _PGVECTOR_METRICS[metric_key]
    index_name = f"{table_name}_hnsw_idx"
    return {
        "table": table_name,
        "index": index_name,
        "op": op,
        "opclass": opclass,
        "extension": "CREATE EXTENSION IF NOT EXISTS vector",
        "drop": f"DROP TABLE IF EXISTS {table_name}",
        "create": f"CREATE TABLE {table_name} (id BIGINT PRIMARY KEY, embedding vector({dim}))",
        "insert": f"INSERT INTO {table_name} (id, embedding) VALUES (%s, %s)",
        "create_index": (
            f"CREATE INDEX {index_name} ON {table_name} "
            f"USING hnsw (embedding {opclass}) WITH (m = 16, ef_construction = 100)"
        ),
        "query": f"SELECT id FROM {table_name} ORDER BY embedding {op} %s LIMIT %s",
    }


def _format_pgvector_literal(vec):
    """Format a 1D finite float vector as a PostgreSQL pgvector text literal."""
    arr = np.asarray(vec, dtype=np.float32).reshape(-1)
    if arr.size == 0:
        raise ValueError("pgvector vector must be non-empty")
    if not np.all(np.isfinite(arr)):
        raise ValueError("pgvector vector contains NaN or Inf")
    return "[" + ",".join(f"{float(x):.8g}" for x in arr) + "]"


def bench_pgvector(db_path, train_vectors, test_vectors, ground_truth, metric, top_k,
                   dsn=None, table_name=None):
    """PostgreSQL + pgvector via psycopg v3 (optional external server, FIND-314).

    Requires `psycopg`, `pgvector`, and `PGVECTOR_DSN` (or explicit `dsn=`).
    NOTE: unlike the embedded engines, PostgreSQL runs in a separate server
    process, so `mem_peak_rss_mb` / `mem_leak_rss_mb` reflect only the Python
    client process, NOT server memory.
    """
    if not HAS_PGVECTOR:
        print('\n[SKIP] pgvector not measured: install `pip install "psycopg[binary]" pgvector`.')
        return None
    resolved_dsn = (dsn if dsn is not None else os.environ.get("PGVECTOR_DSN", "")).strip()
    if not resolved_dsn:
        print("\n[SKIP] pgvector not measured: PGVECTOR_DSN environment variable not set.")
        return None

    print("\nBenchmarking pgvector (PostgreSQL external server via PGVECTOR_DSN)...")
    rss_start = get_current_rss()
    dim = int(train_vectors.shape[1])
    tbl = table_name or f"vanta_bench_{os.getpid()}_{time.time_ns() % 1_000_000_000}"
    sql = _pgvector_sql(dim, metric, tbl)

    conn = None
    try:
        # 0. Setup — timed separately as for every engine (FIND-253): connect +
        #    extension/adapter registration + table recreation + payload prep.
        setup_start = time.perf_counter()
        conn = psycopg.connect(resolved_dsn)
        with conn.cursor() as cur:
            cur.execute(sql["extension"])
            register_vector(conn)
            cur.execute(sql["drop"])
            cur.execute(sql["create"])
        conn.commit()
        rows = [
            (int(i), np.asarray(train_vectors[i], dtype=np.float32))
            for i in range(len(train_vectors))
        ]
        setup_time = time.perf_counter() - setup_start

        # 1. Ingestion — insert calls + commit only (FIND-253).
        start_time = time.perf_counter()
        with conn.cursor() as cur:
            cur.executemany(sql["insert"], rows)
        conn.commit()
        ingest_time = time.perf_counter() - start_time
        rss_after_ingest = get_current_rss()

        # 2. Index creation (HNSW, M=16, efConstruction=100).
        start_index = time.perf_counter()
        with conn.cursor() as cur:
            cur.execute(sql["create_index"])
        conn.commit()
        index_time = time.perf_counter() - start_index
        rss_after_index = get_current_rss()

        # 3. Warm-up: up to 10 queries (not measured).
        warmup_count = min(10, len(test_vectors))
        with conn.cursor() as cur:
            for q in test_vectors[:warmup_count]:
                cur.execute(sql["query"], (np.asarray(q, dtype=np.float32), top_k))
                cur.fetchall()

        # 4. Queries.
        query_times = []
        predictions = []
        with conn.cursor() as cur:
            for q in test_vectors:
                q_arr = np.asarray(q, dtype=np.float32)
                t_start = time.perf_counter()
                cur.execute(sql["query"], (q_arr, top_k))
                fetched = cur.fetchall()
                duration = (time.perf_counter() - t_start) * 1000.0
                query_times.append(duration)
                predictions.append([int(r[0]) for r in fetched])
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
        gc.collect()

    recalls = []
    for pred, gt in zip(predictions, ground_truth):
        gt_set = {int(x) for x in gt[:top_k]}
        matches = len(set(pred).intersection(gt_set))
        recalls.append(matches / top_k)

    avg_recall = np.mean(recalls)
    p50 = np.percentile(query_times, 50)
    p99 = np.percentile(query_times, 99)
    total_query_s = sum(query_times) / 1000.0
    qps = len(test_vectors) / total_query_s if total_query_s > 0 else 0.0

    return {
        "engine": "pgvector",
        "ingest_throughput": len(train_vectors) / ingest_time if ingest_time > 0 else 0.0,
        "setup_time_ms": setup_time * 1000.0,
        "index_time_ms": index_time * 1000.0,
        "query_p50_ms": p50,
        "query_p99_ms": p99,
        "qps": qps,
        "recall_at_k": avg_recall,
        "mem_peak_rss_mb": max(rss_after_ingest, rss_after_index),
        "mem_leak_rss_mb": rss_after_index - rss_start,
    }


def build_engine_registry(db_dir, batch_size, pgvector_dsn=None):
    """Return engine registry mapping CLI name -> (fn, path, kwargs) or None if unavailable."""
    dsn = (pgvector_dsn if pgvector_dsn is not None else os.environ.get("PGVECTOR_DSN", "")).strip()
    return {
        "vanta": (bench_vantadb, os.path.join(db_dir, "vanta_db"), {"batch_size": batch_size}),
        "lance": (bench_lancedb, os.path.join(db_dir, "lance_db"), {}),
        "chroma": (bench_chromadb, os.path.join(db_dir, "chroma_db"), {}),
        "qdrant": (bench_qdrant, os.path.join(db_dir, "qdrant_db"), {}) if HAS_QDRANT else None,
        "milvus": (bench_milvus, os.path.join(db_dir, "milvus_db.db"), {}) if HAS_MILVUS else None,
        "pgvector": (bench_pgvector, "", {"dsn": dsn}) if (HAS_PGVECTOR and dsn) else None,
    }


# 5. System Health Check (D1)
def health_check(skip_prompt=False):
    """Run system health checks before benchmark, optionally prompt user."""
    print("\n" + "-" * 50)
    print("System Health Check")
    print("-" * 50)
    ok = "  [OK]"
    warn = "  [!]"

    # Disk space
    usage = psutil.disk_usage(".")
    disk_free_pct = usage.free / usage.total * 100
    if disk_free_pct > 15:
        print(f"{ok} Disk space: {disk_free_pct:.1f}% free")
    else:
        print(f"{warn} Disk space: {disk_free_pct:.1f}% free (<15% WARNING)")

    # RAM
    ram = psutil.virtual_memory()
    ram_free_gb = ram.available / (1024**3)
    if ram_free_gb > 4:
        print(f"{ok} RAM free: {ram_free_gb:.1f} GB")
    else:
        print(f"{warn} RAM free: {ram_free_gb:.1f} GB (<4 GB WARNING)")

    # RAYON_NUM_THREADS
    rayon_threads = os.environ.get("RAYON_NUM_THREADS")
    if rayon_threads:
        print(f"{ok} RAYON_NUM_THREADS={rayon_threads}")
    else:
        print(f"{warn} RAYON_NUM_THREADS not set (may over-subscribe)")

    # CPU load (short sample)
    cpu_load = psutil.cpu_percent(interval=0.5)
    if cpu_load < 30:
        print(f"{ok} CPU load: {cpu_load:.1f}%")
    else:
        print(f"{warn} CPU load: {cpu_load:.1f}% (>30% WARNING — benchmarks will be contaminated)")

    # VS Code processes
    vscode_count = 0
    for proc in psutil.process_iter(["name"]):
        try:
            if proc.info["name"] and "code" in proc.info["name"].lower():
                vscode_count += 1
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            pass
    if vscode_count > 3:
        print(f"{warn} VS Code processes: {vscode_count} (>3 WARNING)")
    else:
        print(f"{ok} VS Code processes: {vscode_count}")

    print("-" * 50)
    if skip_prompt or not sys.stdin.isatty():
        return
    response = input("Continue with benchmark? [Y/n]: ").strip().lower()
    if response and response not in ("y", "yes", ""):
        print("Benchmark cancelled by user.")
        sys.exit(0)


# 5.5 JSON contract output (INV-007-B)
def _pkg_version(name):
    """Best-effort installed package version; None when not importable."""
    try:
        from importlib.metadata import version
        return version(name)
    except Exception:
        return None


def detect_hardware():
    """Hardware metadata recorded with every run (published in the JSON)."""
    return {
        "os": platform.platform(),
        "cpu_count": os.cpu_count(),
        "cpu_model": platform.processor() or None,
        "python": sys.version.split()[0],
    }


def detect_versions():
    """Engine/library versions at run time (published in the JSON)."""
    return {
        "vantadb": _pkg_version("vantadb-py") or _pkg_version("vantadb_py"),
        "lancedb": _pkg_version("lancedb"),
        "chromadb": _pkg_version("chromadb"),
        "psycopg": _pkg_version("psycopg"),
        "pgvector": _pkg_version("pgvector"),
        "numpy": _pkg_version("numpy"),
    }


def write_json_report(json_path, args, results, n_dim, metric, hardware, versions):
    """
    Write the versioned JSON contract consumed by web/ (INV-007-B).
    Schema lives in web/src/lib/vanta-data.ts; the web imports this file directly.
    """
    doc = {
        "schema_version": 1,
        "generated_by": "benchmarks/competitive_bench.py",
        "generated_at": time.strftime("%Y-%m-%d %H:%M:%S"),
        "source": f"run real del harness ({args.dataset}) — valores generados por esta ejecucion",
        "hardware": hardware,
        "versions": versions,
        "dataset": {
            "name": args.dataset,
            "metric": metric,
            "vectors": args.size,
            "queries": args.queries,
            "top_k": args.top_k,
            "ingest_mode": f"chunked (--batch-size {effective_chunk_size(args.batch_size)})",
        },
        "methodology": {
            "iterations_per_engine": 3,
            "aggregation": "median",
            "ground_truth": "exact brute-force numpy over the loaded subset",
            "warmup_queries": 10,
        },
        "results": [],
    }
    for r in results:
        doc["results"].append({
            "engine": r["engine"],
            "ingest_qps": round(r["ingest_throughput"], 1),
            "setup_time_ms": round(r.get("setup_time_ms", 0.0), 1),
            # index_time_ms <= 0 => incremental index (no separate rebuild measured)
            "index_time_ms": round(r["index_time_ms"], 1) if r["index_time_ms"] > 0 else None,
            "query_qps": round(r["qps"], 1),
            "query_p50_ms": round(r["query_p50_ms"], 3),
            "query_p99_ms": round(r["query_p99_ms"], 3),
            "recall_at_k": round(r["recall_at_k"], 4),
            "mem_peak_rss_mb": round(r["mem_peak_rss_mb"], 1),
            "mem_delta_rss_mb": round(r["mem_leak_rss_mb"], 1),
        })
    os.makedirs(os.path.dirname(json_path), exist_ok=True)
    with open(json_path, "w", encoding="utf-8") as f:
        json.dump(doc, f, indent=2, ensure_ascii=False)
    print(f"\nWrote versioned JSON contract: {json_path}")


# 5.6 Offline self-test (measurement regions — BENCH-01)
def run_self_test():
    """Prove the measurement regions offline, with a stub engine.

    (a) `effective_chunk_size` never reaches the engine's incremental threshold;
    (b) the Ingest timer excludes client init (stub init sleeps, inserts do not);
    (c) `rebuild_index()` runs exactly once per benchmark run.
    """
    total = 0
    failures = []

    def check(name, ok, detail=""):
        nonlocal total
        total += 1
        print(f"  [{'PASS' if ok else 'FAIL'}] {name}" + (f" -- {detail}" if detail else ""))
        if not ok:
            failures.append(name)

    # (a) Chunk planning never reaches the incremental threshold.
    check("chunk(0) = 999 (default)", effective_chunk_size(0) == 999)
    check("chunk(-5) = 999 (default)", effective_chunk_size(-5) == 999)
    check("chunk(500) = 500", effective_chunk_size(500) == 500)
    check("chunk(999) = 999", effective_chunk_size(999) == 999)
    check("chunk(1000) = 999 (clamped)", effective_chunk_size(1000) == 999)
    check("chunk(10000) = 999 (clamped)", effective_chunk_size(10000) == 999)

    # (b) Region fixture: stub client with a slow init and fast inserts.
    init_sleep, put_sleep = 0.30, 0.002
    n = 2000
    calls = {"puts": [], "rebuilds": 0}

    class _StubClient:
        def __init__(self, path):
            time.sleep(init_sleep)

        def put_batch_raw(self, vectors=None, keys=None, payloads=None, metadatas=None, namespaces=None):
            calls["puts"].append(len(keys))
            time.sleep(put_sleep)
            return []

        def flush(self):
            pass

        def rebuild_index(self):
            calls["rebuilds"] += 1

        def search(self, **kwargs):
            return []

        def close(self):
            pass

    real_client = vantadb.Client
    db_dir = os.path.join(tempfile.mkdtemp(prefix="vanta_bench_selftest_"), "db")
    try:
        vantadb.Client = _StubClient
        rng = np.random.default_rng(42)
        vectors = rng.uniform(-1.0, 1.0, (n, 8)).astype(np.float32)
        queries = vectors[:3].copy()
        ground_truth = np.zeros((3, 10), dtype=np.int32)
        res = bench_vantadb(db_dir, vectors, queries, ground_truth, "euclidean", 10, batch_size=0)
    finally:
        vantadb.Client = real_client
        shutil.rmtree(os.path.dirname(db_dir), ignore_errors=True)

    check("no put_batch_raw call >= 1000 nodes", all(c < 1000 for c in calls["puts"]),
          f"calls={calls['puts']}")
    check("exactly one rebuild_index() per run", calls["rebuilds"] == 1,
          f"rebuilds={calls['rebuilds']}")
    floor = n / (init_sleep / 2.0)  # 0.15 s budget: ~2x below init, ~25x above pure put
    check("Ingest timer excludes client init", res["ingest_throughput"] > floor,
          f"throughput={res['ingest_throughput']:.0f} rec/s, floor={floor:.0f} rec/s")
    check("setup timer captures client init (FIND-253)",
          res.get("setup_time_ms", 0.0) >= 250.0,
          f"setup_time_ms={res.get('setup_time_ms')}")

    # (c) Optional pgvector engine: registry, skip guards, SQL builder, FIND-253 timers (FIND-314).
    global HAS_PGVECTOR, psycopg, register_vector
    orig_pg = (HAS_PGVECTOR, psycopg, register_vector)
    try:
        reg_no_dsn = build_engine_registry(db_dir, 999, pgvector_dsn="")
        check("pgvector registered in competitive registry", "pgvector" in reg_no_dsn)

        HAS_PGVECTOR = False
        reg_missing_dep = build_engine_registry(db_dir, 999, pgvector_dsn="postgresql://u:p@localhost/db")
        check("pgvector skipped when client missing", reg_missing_dep["pgvector"] is None)
        rng = np.random.default_rng(7)
        vecs_pg = rng.uniform(-1.0, 1.0, (12, 4)).astype(np.float32)
        q_pg = vecs_pg[:2].copy()
        gt_pg = np.zeros((2, 3), dtype=np.int32)
        check("bench_pgvector returns None without psycopg/pgvector",
              bench_pgvector("", vecs_pg, q_pg, gt_pg, "cosine", 3, dsn="postgresql://u:p@localhost/db") is None)

        HAS_PGVECTOR = True
        reg_empty_dsn = build_engine_registry(db_dir, 999, pgvector_dsn="")
        check("pgvector skipped when PGVECTOR_DSN unset", reg_empty_dsn["pgvector"] is None)
        check("bench_pgvector returns None without PGVECTOR_DSN",
              bench_pgvector("", vecs_pg, q_pg, gt_pg, "cosine", 3, dsn="") is None)
        reg_enabled = build_engine_registry(db_dir, 999, pgvector_dsn="postgresql://u:p@localhost/db")
        check("pgvector enabled when installed and PGVECTOR_DSN set", reg_enabled["pgvector"] is not None)

        # SQL builder & literal formatting
        sql_cos = _pgvector_sql(384, "cosine", "t_cos")
        check("pgvector cosine SQL uses <=> and vector_cosine_ops",
              "<=>" in sql_cos["query"] and "vector_cosine_ops" in sql_cos["create_index"])
        sql_l2 = _pgvector_sql(128, "euclidean", "t_l2")
        check("pgvector euclidean SQL uses <-> and vector_l2_ops",
              "<->" in sql_l2["query"] and "vector_l2_ops" in sql_l2["create_index"])
        bad_raised = 0
        for bad_call in (
            lambda: _pgvector_sql(0, "cosine"),
            lambda: _pgvector_sql(4, "manhattan"),
            lambda: _pgvector_sql(4, "cosine", "bad; DROP TABLE x"),
            lambda: _format_pgvector_literal([]),
            lambda: _format_pgvector_literal([1.0, float("nan")]),
        ):
            try:
                bad_call()
            except ValueError:
                bad_raised += 1
        check("pgvector SQL/literal rejects invalid inputs", bad_raised == 5, f"raised={bad_raised}")
        check("pgvector literal format", _format_pgvector_literal([1.0, -0.5, 2.25]) == "[1,-0.5,2.25]")

        # Timer boundary & teardown check via stub psycopg module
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
        pg_res = bench_pgvector("", vecs_pg, q_pg, gt_pg, "cosine", 3,
                                dsn="postgresql://u:p@localhost/db", table_name="stub_pg_tbl")
        check("pgvector stub setup timer captures connect (FIND-253)",
              pg_res is not None and pg_res["setup_time_ms"] >= 180.0,
              f"setup_time_ms={None if pg_res is None else pg_res['setup_time_ms']:.1f}")
        check("pgvector stub ingest excludes connect",
              pg_res is not None and pg_res["ingest_throughput"] > len(vecs_pg) / 0.10,
              f"ingest_qps={None if pg_res is None else pg_res['ingest_throughput']:.1f}")
        check("pgvector stub index timer captures CREATE INDEX",
              pg_res is not None and pg_res["index_time_ms"] >= 40.0 and "hnsw" in pg_events["index_sql"],
              f"index_time_ms={None if pg_res is None else pg_res['index_time_ms']:.1f}")
        check("pgvector stub registers vector and tears down cleanly",
              pg_events["registered"] and pg_events["drops"] >= 2 and pg_events["closed"],
              f"events={pg_events}")
    finally:
        HAS_PGVECTOR, psycopg, register_vector = orig_pg

    print(f"\nSelf-test: {total - len(failures)}/{total} PASS")
    return 0 if not failures else 1


# 6. Main Execution Loop
def main():
    parser = argparse.ArgumentParser(description="VantaDB Competitive Benchmark Suite")
    parser.add_argument("--dataset", type=str, default="synthetic", help="glove-100-angular, sift-128-euclidean, or synthetic")
    parser.add_argument("--size", type=int, default=10000, help="Number of database vectors to load/generate")
    parser.add_argument("--queries", type=int, default=100, help="Number of query vectors")
    parser.add_argument("--top-k", type=int, default=10, help="Top K neighbors to retrieve")
    parser.add_argument("--batch-size", type=int, default=999,
                        help="VantaDB ingest chunk size, clamped to 999: chunks >= 1000 nodes "
                             "make the SDK rebuild the vector index inside put_batch_raw "
                             "(InsertMode::Auto) and rebuild_index() would repeat it (double "
                             "build). 0/negative = default (999). See header comment.")
    parser.add_argument("--dataset-dir", type=str, default="./datasets", help="Path to HDF5 dataset folder")
    parser.add_argument("--db-dir", type=str, default="./benchmarks/competitive_data", help="Temporal folder for databases")
    parser.add_argument("--output", type=str, default="", help="Optional path for a STANDALONE markdown table file (never BENCHMARKS.md — doc updated by hand; empty = stdout only)")
    parser.add_argument("--json-output", type=str,
                        default=os.path.join("metricas", "benchmarks", "competitive-benchmark.json"),
                        help="JSON report path (metricas/ landing zone)")
    parser.add_argument("--yes", action="store_true", help="Skip health check prompt")
    parser.add_argument("--self-test", action="store_true",
                        help="Run the offline measurement-region self-test (stub engine, no data) and exit.")
    parser.add_argument("--engines", type=str, default="vanta,lance,chroma,qdrant",
                        help="Comma-separated engines to benchmark. Default no-docker set: "
                             "vanta,lance,chroma,qdrant. Available: vanta,lance,chroma,qdrant,milvus,pgvector "
                             "(pgvector requires psycopg, pgvector and PGVECTOR_DSN). Missing clients are "
                             "skipped and reported as 'not measured' in the honest table (PERF-03, FIND-314).")
    args = parser.parse_args()

    if args.self_test:
        print("=" * 60)
        print("  competitive_bench self-test (measurement regions)      ")
        print("=" * 60)
        sys.exit(run_self_test())

    print("=" * 60)
    print("        VantaDB Competitive Benchmark Suite (T3.2)       ")
    print("=" * 60)
    print(f"Dataset      : {args.dataset}")
    print(f"Dataset Size : {args.size}")
    print(f"Queries      : {args.queries}")
    print(f"Top-K        : {args.top_k}")
    print("=" * 60)

    # D1: Health check before loading datasets
    health_check(skip_prompt=args.yes)

    # Load vectors and ground truth
    train_vectors, test_vectors, ground_truth, metric = load_dataset(
        args.dataset, args.dataset_dir, args.size, args.queries
    )

    print(f"\nVectors shape: {train_vectors.shape}")
    print(f"Queries shape: {test_vectors.shape}")
    print(f"Metric used  : {metric}")

    os.makedirs(args.db_dir, exist_ok=True)

    # D4: 3 iterations per engine, report median.
    # Engine registry (PERF-03): every engine runs on the SAME HW, no docker.
    # Embedded local modes (Qdrant path=, Milvus milvus-lite uri=) are directly
    # comparable to VantaDB/LanceDB/ChromaDB without a server or container.
    # Missing clients are skipped gracefully and reported as "not measured".
    engine_registry = build_engine_registry(args.db_dir, args.batch_size)
    requested = [e.strip().lower() for e in args.engines.split(",") if e.strip()]
    engines = []
    for name in requested:
        if name not in engine_registry:
            print(f"[WARN] Unknown engine '{name}' — skipping.")
            continue
        entry = engine_registry[name]
        if entry is None:
            if name == "pgvector":
                reason = (
                    'client libraries not installed (pip install "psycopg[binary]" pgvector)'
                    if not HAS_PGVECTOR
                    else "PGVECTOR_DSN not set"
                )
                print(f"[SKIP] Engine '{name}' not measured: {reason}.")
            else:
                print(f"[SKIP] Engine '{name}' not measured: client library not installed.")
            continue
        engines.append((name, entry[0], entry[1], entry[2]))

    if not engines:
        print("ERROR: No benchmarkable engines available for the requested set.")
        sys.exit(1)

    all_engine_results = []  # (name, [run1_dict, run2_dict, run3_dict])

    for name, bench_fn, path, kwargs in engines:
        print(f"\n--- Running {name.capitalize()} (3 iterations) ---")
        runs = []
        for i in range(3):
            gc.collect()
            try:
                res = bench_fn(path, train_vectors, test_vectors, ground_truth, metric, args.top_k, **kwargs)
                if res is None:
                    break
                runs.append(res)
            except Exception as e:
                print(f"  ERROR: Failed to benchmark {name} (run {i+1}): {e}")
                import traceback
                traceback.print_exc()
        all_engine_results.append((name, runs))

        if runs:
            qps_values = [r["qps"] for r in runs]
            qps_str = " | ".join(f"run {i+1}: {r['qps']:.1f} QPS" for i, r in enumerate(runs))
            median_qps = statistics.median(qps_values)
            print(f"  {name.capitalize()} {qps_str} | Median: {median_qps:.1f} QPS")

    # Build median results for the final table
    results = []
    for name, runs in all_engine_results:
        if not runs:
            continue
        median_res = {}
        for key in runs[0]:
            if key == "engine":
                median_res[key] = runs[0][key]
            else:
                median_res[key] = statistics.median(r[key] for r in runs)
        results.append(median_res)

    # Clear temp database folder
    shutil.rmtree(args.db_dir, ignore_errors=True)

    # Emit the versioned JSON contract (INV-007-B) with hardware/versions/date.
    write_json_report(
        args.json_output, args, results,
        train_vectors.shape[1], metric,
        detect_hardware(), detect_versions(),
    )

    # 7. Format and Print Results
    headers = ["Engine", "Ingest QPS", "Setup (ms)", "Index Time (ms)", "Query QPS", "Latency p50 (ms)", "Latency p99 (ms)", "Recall@10", "Peak RSS (MB)", "Delta RSS (MB)"]
    rows = []
    for r in results:
        rows.append([
            r["engine"],
            f"{r['ingest_throughput']:.1f}",
            f"{r.get('setup_time_ms', 0.0):.1f}",
            f"{r['index_time_ms']:.1f}" if r['index_time_ms'] > 0 else "N/A (Inc)",
            f"{r['qps']:.1f}",
            f"{r['query_p50_ms']:.3f}",
            f"{r['query_p99_ms']:.3f}",
            f"{r['recall_at_k'] * 100:.2f}%",
            f"{r['mem_peak_rss_mb']:.1f}",
            f"{r['mem_leak_rss_mb']:.1f}"
        ])

    table_md = tabulate(rows, headers=headers, tablefmt="github")
    
    print("\n" + "=" * 60)
    print("                      BENCHMARK REPORT                      ")
    print("=" * 60)
    print(table_md)
    print("=" * 60)
    print(f"Ingest mode: chunked (--batch-size {effective_chunk_size(args.batch_size)}) — every put_batch_raw call is < 1000 nodes,")
    print("  so no hidden HNSW rebuild runs inside the Ingest timer; Index measures exactly one rebuild.")
    print("\nNote: runs before 2026-10-04 that used --batch-size 0 (double rebuild) are NOT directly")
    print("  comparable. See header comment for full methodology changelog.")

    # Write report back to docs/BENCHMARKS.md if specified
    # SAFETY (2026-10-30): the old code replaced the marker span through EOF,
    # wiping every section after §7 (4128+ lines lost once, restored from git).
    # Per update_markdown precedent: harness prints the table, doc updated by hand.
    if args.output:
        try:
            with open(args.output, "w", encoding="utf-8") as f:
                f.write(table_md + "\n")
            print(f"\nStandalone table written to: {args.output} (paste into BENCHMARKS.md by hand)")
        except Exception as e:
            print(f"Error writing table file: {e}")


if __name__ == "__main__":
    main()
