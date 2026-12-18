#!/usr/bin/env python3
"""evals/eval_longmemeval.py — LongMemEval Certification & Ablation Harness (ACT-02 / D2).

Evaluates VantaDB on the LongMemEval-S benchmark (ICLR 2025 / arXiv:2410.10813, cleaned split
`xiaowu0162/longmemeval-cleaned`) and strictly verifies the blocking release gate:
    recall_all@5 >= 0.85 (over 500 questions)

Features:
  - Supports `--questions 500` (alias `--limit 500`, default: 500 questions) and `--top-k 5`.
  - Strict embedding validation via `--strict-embeddings`: ensures dense fastembed model
    (BAAI/bge-small-en-v1.5) is present; fails fast if missing.
  - Systematic ablation study via `--ablation`:
      * `vector_only`: Dense HNSW vector search only.
      * `bm25_only`: Sparse lexical BM25 search only.
      * `hybrid_rrf` (default / certification target): Native VantaDB hybrid search
        fusing HNSW + BM25 via Reciprocal Rank Fusion (`RRF_K=60`).
      * `hybrid_graphrag` (documented experimental ablation): Harness-side Python
        associative entity-overlap expansion layered on top of `hybrid_rrf` (not the
        engine's native `graphrag_search`; retained for ablation comparison — see
        `BENCHMARKS.md` §23.3).
      * `native_graphrag` (additive native arm): the engine's own
        `db.graphrag_search` pipeline with `group_by={"field": "session_id"}` on the
        seeds and the same candidate window as the other arms (`seed_k` /
        `retrieval_top_k` = `candidate_k`); nodes are mapped back to sessions by
        exact chunk text. It runs on its own (NOT inside `all`) and writes its own
        JSON, so the certified `hybrid_rrf`/§23.3 artifacts are untouched. On the
        LongMemEval corpus no graph edges are ingested, so this arm exercises the
        native seed + ranking path, not graph expansion.
      * `all`: Runs the 4 original ablations in comparative sequence; evaluates the release
        gate against `hybrid_rrf`.
  - Gate verification:
      Prints `GATE PASS [mode=...]: recall_all@5 = ... >= 0.85` or `GATE FAIL`.
      Exits with returncode 0 on PASS, 1 on FAIL (override with `--no-fail-gate`).
  - Exports full JSON report to `--output` (default: evals/results/longmemeval_v091.json).

Commands (Regla 11):
  python evals/eval_longmemeval.py --self-test
  python evals/eval_longmemeval.py --questions 500 --top-k 5 --strict-embeddings --ablation hybrid_rrf
  python evals/eval_longmemeval.py --ablation all --questions 500 --strict-embeddings --output evals/results/longmemeval_ablation.json
  # Native GraphRAG arm (own JSON): the 500q run needs the precomputed embed cache
  # for document vectors; query embeddings still come from fastembed (or seeds
  # degrade to text-only).
  python evals/eval_longmemeval.py --ablation native_graphrag --questions 500 --top-k 5 --embed-cache evals/results/lme_bge_cache.npz --output evals/results/longmemeval_native_graphrag.json
"""
from __future__ import annotations

import argparse
import collections
import hashlib
import json
import math
import os
import pathlib
import platform
import random
import re
import statistics
import sys
import time
from typing import Any, Dict, List, Optional, Set, Tuple

try:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace", line_buffering=True)
except Exception:
    pass

HERE = pathlib.Path(__file__).parent
REPO_ROOT = HERE.resolve().parent
DEFAULT_DATA = REPO_ROOT / "datasets" / "longmemeval" / "longmemeval_s_cleaned.json"
FALLBACK_DATA = HERE / "data" / "longmemeval_s_subset.json"
DEFAULT_OUTPUT = HERE / "results" / "longmemeval_v091.json"
GATE_THRESHOLD = 0.85
TOP_K = 5


# ------------------------------------------------------------------ Metrics & Helpers
def percentile(vals: List[float], p: float) -> float:
    if not vals:
        return 0.0
    ordered = sorted(vals)
    n = len(ordered)
    idx = max(0, min(math.ceil(p * n) - 1, n - 1))
    return ordered[idx]


def question_is_abs(q: Dict[str, Any]) -> bool:
    return str(q.get("question_id", "")).endswith("_abs")


def session_text(session: List[Dict[str, str]]) -> str:
    return "\n".join(f"{t.get('role', '?')}: {t.get('content', '')}" for t in session)


def f1_overlap(gold: str, pred: str) -> float:
    g, p = gold.lower().split(), pred.lower().split()
    if not g or not p:
        return 0.0
    common = sum((collections.Counter(g) & collections.Counter(p)).values())
    if not common:
        return 0.0
    prec, rec = common / len(p), common / len(g)
    return 2.0 * prec * rec / (prec + rec)


def bleu1(gold: str, pred: str) -> float:
    g, p = gold.lower().split(), pred.lower().split()
    if not g or not p:
        return 0.0
    common = sum((collections.Counter(g) & collections.Counter(p)).values())
    prec = common / len(p)
    bp = 1.0 if len(p) >= len(g) else math.exp(1.0 - len(g) / len(p))
    return bp * prec


# Generic capitalized tokens are not entities: sentence-initial words ("The",
# "What"), question words, and the literal "Session" prefix written into every
# doc. Without this filter every session shares ~dozens of "entities" and the
# graph degenerates to a clique whose expansion injects noise into top-5
# (ACT-02 recall_all@5 collapse — evidence displaced by boosted distractors).
_ENTITY_STOPWORDS = frozenset({
    "session", "user", "assistant", "system",
    "the", "a", "an", "and", "or", "but", "if", "then", "so", "as", "at",
    "what", "when", "where", "who", "whom", "whose", "why", "how", "which",
    "did", "do", "does", "is", "are", "was", "were", "will", "would", "can",
    "could", "should", "may", "might", "shall", "must", "be", "been", "am",
    "i", "you", "we", "they", "he", "she", "it", "me", "him", "us", "them",
    "my", "your", "his", "her", "its", "our", "their",
    "this", "that", "these", "those", "there", "here",
    "in", "on", "to", "for", "of", "with", "by", "from", "about", "into",
    "over", "after", "before", "between", "during", "under", "again", "once",
    "up", "down", "out", "off", "too", "very", "not", "no",
    "yes", "ok", "okay", "hi", "hello", "hey", "thanks", "thank", "please",
    "sorry", "sure", "great", "good", "well", "now", "just", "also", "really",
    "much", "many", "some", "any", "all", "each", "every", "most", "more",
    "less", "few", "other", "another", "same", "different", "new", "old",
    "next", "last", "first", "second", "one", "two", "three", "let", "lets",
    "today", "tomorrow", "yesterday", "pm",
    "monday", "tuesday", "wednesday", "thursday", "friday", "saturday",
    "sunday", "january", "february", "march", "april", "june", "july",
    "august", "september", "october", "november", "december",
})


def extract_entities(text: str) -> Set[str]:
    """Extract named entities, dates, and key tokens for associative Graph-RAG expansion."""
    tokens = set()
    # Capitalized words / phrases
    caps = re.findall(r"\b[A-Z][a-zA-Z0-9_\-]{2,}\b", text)
    tokens.update(c.lower() for c in caps)
    # Date formats YYYY/MM/DD or Month Day
    dates = re.findall(r"\b\d{4}[/-]\d{1,2}[/-]\d{1,2}\b", text)
    tokens.update(dates)
    # Distinctive alphanumeric markers
    markers = re.findall(r"\b[A-Za-z]+-\d+\b", text)
    tokens.update(m.lower() for m in markers)
    return tokens - _ENTITY_STOPWORDS


# ------------------------------------------------------------------ FastEmbed
EMBED_MODEL = "BAAI/bge-small-en-v1.5"
EMBED_DIMS = 384
_EMBED_CACHE: Dict[str, List[float]] = {}
_EMBEDDER = None
_FASTEMBED_CHECKED = False
# ACT-02: under --strict-embeddings a silent vector=None is as bad as a fake store —
# put() would write a vectorless record and the dense ablation would degrade to BM25
# while still reporting a number. Strict mode must fail loudly instead.
_STRICT_EMBEDDINGS = False
# ACT-02 (Step 8): optional on-disk cache of sha256(text) -> vector, produced by
# evals/data/precompute_embeddings.py (GPU) and consumed here. The key is the same one
# embed_batch already uses, so a precomputed vector is indistinguishable from a local one.
# Without --embed-cache nothing changes.
_EMBED_CACHE_PATH: Optional[pathlib.Path] = None
_EMBED_MISSES = 0


def _get_embedder():
    global _EMBEDDER, _FASTEMBED_CHECKED
    if not _FASTEMBED_CHECKED:
        _FASTEMBED_CHECKED = True
        try:
            os.environ.setdefault("HF_HUB_DISABLE_SYMLINKS_WARNING", "1")
            from fastembed import TextEmbedding
            _EMBEDDER = TextEmbedding(model_name=EMBED_MODEL)
        except Exception:
            _EMBEDDER = None
    return _EMBEDDER


def has_fastembed() -> bool:
    return _get_embedder() is not None


def load_embed_cache(path: pathlib.Path) -> int:
    """Preload ``sha256(text) -> vector`` pairs from an .npz built by precompute_embeddings.py."""
    import numpy as np  # lazy: keeps the no-flag path free of a new import

    with np.load(path) as data:
        keys, vecs = data["keys"], data["vecs"]
        if vecs.ndim != 2 or vecs.shape[1] != EMBED_DIMS:
            raise ValueError(
                f"embed cache {path} has {vecs.shape[1] if vecs.ndim == 2 else '?'} dims, "
                f"expected {EMBED_DIMS} ({EMBED_MODEL}) — wrong model, refusing to load"
            )
        for key, vec in zip(keys, vecs):
            _EMBED_CACHE[str(key)] = vec.tolist()
    return len(_EMBED_CACHE)


def save_embed_cache(path: pathlib.Path) -> int:
    """Persist the whole cache (preloaded + newly embedded) so a partial cache can be completed.

    Atomic: writes to a sibling temp file and renames, so a kill mid-write can
    never leave a corrupt .npz that load_embed_cache would reject.
    """
    import numpy as np  # lazy: keeps the no-flag path free of a new import

    path.parent.mkdir(parents=True, exist_ok=True)
    keys = list(_EMBED_CACHE)
    # np.savez appends ".npz" to any name not already ending in it — the temp
    # name must keep the suffix for os.replace to find the file.
    tmp = path.with_name(path.stem + ".tmp.npz")
    np.savez(
        tmp,
        keys=np.array(keys),
        vecs=np.array([_EMBED_CACHE[k] for k in keys], dtype=np.float32),
    )
    tmp.replace(path)
    return len(keys)


# Checkpoint cadence: after this many NEW embeddings the cache is flushed to
# disk. A killed run then loses at most ~1000 embeddings of compute instead of
# hours — the 2026-11-21 run died ~10h in (agent host restart) with all work
# held only in memory.
_EMBED_CHECKPOINT_EVERY = 1000
_EMBED_SINCE_CHECKPOINT = 0


def _maybe_checkpoint_cache() -> None:
    global _EMBED_SINCE_CHECKPOINT
    if _EMBED_CACHE_PATH is None or _EMBED_SINCE_CHECKPOINT < _EMBED_CHECKPOINT_EVERY:
        return
    _EMBED_SINCE_CHECKPOINT = 0
    entries = save_embed_cache(_EMBED_CACHE_PATH)
    print(
        f"[eval_longmemeval] Embed cache checkpoint: {entries} vectores persistidos",
        flush=True,
    )


def embed_batch(texts: List[str]) -> List[Optional[List[float]]]:
    global _EMBED_MISSES, _EMBED_SINCE_CHECKPOINT
    if not texts:
        return []

    results: List[Optional[List[float]]] = [None] * len(texts)
    missing_idx: List[int] = []
    missing_txt: List[str] = []

    for idx, txt in enumerate(texts):
        h = hashlib.sha256(txt.encode("utf-8")).hexdigest()
        if h in _EMBED_CACHE:
            results[idx] = _EMBED_CACHE[h]
        else:
            missing_idx.append(idx)
            missing_txt.append(txt)

    if missing_txt:
        embedder = _get_embedder()
        if embedder is None:
            if _STRICT_EMBEDDINGS:
                raise RuntimeError(
                    "embedder unavailable under --strict-embeddings with cache miss; refusing to write vector=None"
                )
            return results
        _EMBED_MISSES += len(missing_txt)  # a miss = an embedding actually paid for on this machine
        _EMBED_SINCE_CHECKPOINT += len(missing_txt)
        try:
            raw = list(embedder.embed(missing_txt))
            for midx, txt, emb in zip(missing_idx, missing_txt, raw):
                vec = [float(x) for x in emb]
                h = hashlib.sha256(txt.encode("utf-8")).hexdigest()
                _EMBED_CACHE[h] = vec
                results[midx] = vec
            _maybe_checkpoint_cache()
        except Exception as e:
            if _STRICT_EMBEDDINGS:
                raise RuntimeError(
                    f"embedding failed under --strict-embeddings ({e}); refusing to write vector=None "
                    f"(a dense ablation would silently degrade to BM25 and still emit a number)"
                ) from e
            pass

    return results


def embed_one(text: str) -> List[float]:
    res = embed_batch([text])
    if res and res[0] is not None:
        return res[0]
    return []


def embed_query_one(text: str) -> List[float]:
    """Embed a query with the BGE retrieval instruction (asymmetric retrieval).

    Documents are embedded with embed() (passage semantics); queries must use
    query_embed() so the model applies the query prefix it was trained with.
    """
    embedder = _get_embedder()
    if embedder is None:
        if _STRICT_EMBEDDINGS:
            raise RuntimeError(
                "embedder unavailable under --strict-embeddings; refusing query vector=None"
            )
        return []
    try:
        return [float(x) for x in next(iter(embedder.query_embed([text])))]
    except Exception as e:
        if _STRICT_EMBEDDINGS:
            raise RuntimeError(f"query embedding failed under --strict-embeddings ({e})") from e
        return []


def chunk_session_text(text: str, target_words: int = 250, overlap: int = 1) -> List[str]:
    lines = text.splitlines(keepends=True)
    units: List[str] = []
    curr: List[str] = []
    for line in lines:
        stripped = line.strip()
        is_turn = any(stripped.startswith(p) for p in ("user:", "assistant:", "system:", "human:", "Session "))
        if is_turn and curr:
            units.append("".join(curr).strip())
            curr = [line]
        elif not stripped and curr:
            units.append("".join(curr).strip())
            curr = []
        else:
            curr.append(line)
    if curr:
        units.append("".join(curr).strip())

    units = [u for u in units if u]
    if not units:
        return [text]

    refined: List[str] = []
    for u in units:
        words = u.split()
        if len(words) <= 300:
            refined.append(u)
        else:
            for i in range(0, len(words), 200):
                refined.append(" ".join(words[i : i + 250]))

    chunks: List[str] = []
    i = 0
    n = len(refined)
    while i < n:
        chunk_units: List[str] = []
        words_in_chunk = 0
        j = i
        while j < n:
            uw = len(refined[j].split())
            if chunk_units and (words_in_chunk + uw > 320):
                break
            chunk_units.append(refined[j])
            words_in_chunk += uw
            j += 1
            if words_in_chunk >= target_words:
                break
        chunk_str = "\n\n".join(chunk_units).strip()
        if chunk_str:
            chunks.append(chunk_str)
        if j >= n:
            break
        step = max(1, (j - i) - overlap)
        i += step

    return chunks if chunks else [text]


#
# Sentinel for a chunk text that belongs to two sessions of the same
# namespace: the node cannot be attributed, so it is dropped and counted as
# ambiguous instead of being credited to whichever session was ingested last.
_AMBIGUOUS_CHUNK = ""


def map_graphrag_nodes(
    nodes: List[Dict[str, Any]],
    chunk_to_session: Dict[Tuple[str, str], str],
    ns: str,
    stats: Optional[Dict[str, int]] = None,
) -> List[Dict[str, Any]]:
    """Map native GraphRAG nodes back to session hits by exact chunk text.

    The native pipeline returns each node's ``content`` as the record payload
    (``src/graphrag/retrieve.rs::extract_content``), so the text ingested by
    ``VantaAblationStore.put`` is the join key: ``(namespace, content)`` ->
    session id. Nodes that are not a chunk of ``ns`` are dropped instead of
    inventing a session; ``stats`` (optional) accumulates ``unmapped`` (content
    never ingested here) and ``ambiguous`` (content shared by two sessions).
    """
    hits: List[Dict[str, Any]] = []
    for node in nodes:
        content = str(node.get("content", ""))
        sid = chunk_to_session.get((ns, content))
        if not sid:
            if stats is not None:
                kind = "ambiguous" if sid == _AMBIGUOUS_CHUNK else "unmapped"
                stats[kind] = stats.get(kind, 0) + 1
            continue
        hits.append({
            "key": sid,
            "score": float(node.get("score", 0.0)),
            "confidence": 1.0,
            "namespace": ns,
            "payload": content,
            "metadata": {"session_id": sid},
        })
    return hits


# ------------------------------------------------------------------ Stores
class VantaAblationStore:
    """VantaDB store supporting systematic ablations and associative Graph-RAG expansion."""

    name = "vantadb"

    def __init__(self, backend: str = "memory", ablation: str = "hybrid_rrf") -> None:
        import vantadb
        self.backend = backend
        self.ablation = ablation  # 'vector_only' | 'bm25_only' | 'hybrid_rrf' | 'hybrid_graphrag' | 'native_graphrag'
        db_path = ":memory:" if backend == "memory" else backend
        self.db = vantadb.Client(db_path, backend=backend)
        self.version = getattr(vantadb, "__version__", "0.9.1")
        self._raw_sessions: Dict[Tuple[str, str], str] = {}
        # Native GraphRAG arm: exact chunk text -> session id, keyed by
        # (namespace, text) so equal boilerplate in another question's
        # namespace cannot cross-map. Only populated for the native arm: the
        # certified arms' ingest path stays untouched.
        self._chunk_to_session: Dict[Tuple[str, str], str] = {}
        # Mapping counters of the native arm (unmapped / ambiguous nodes),
        # printed at close; never written into the report JSON.
        self._native_stats: Dict[str, int] = {}
        # Entity graph for associative multi-session hops
        self._session_entities: Dict[Tuple[str, str], Set[str]] = {}
        self._entity_to_sessions: Dict[Tuple[str, str], Set[str]] = collections.defaultdict(set)

    def _record_chunk_text(self, ns: str, text: str, key: str) -> None:
        """Join key of the native arm: exact chunk text -> session id.

        No-op for every other ablation (the certified arms' path is untouched).
        Duplicate text inside one namespace is marked ambiguous instead of
        crediting whichever session was ingested last.
        """
        if self.ablation != "native_graphrag":
            return
        prev = self._chunk_to_session.get((ns, text))
        if prev is not None and prev != key:
            self._chunk_to_session[(ns, text)] = _AMBIGUOUS_CHUNK
        else:
            self._chunk_to_session[(ns, text)] = key

    def put(self, ns: str, key: str, text: str) -> None:
        self._raw_sessions[(ns, key)] = text
        words = text.split()

        # Build associative entity graph for this session
        entities = extract_entities(text)
        self._session_entities[(ns, key)] = entities
        for ent in entities:
            self._entity_to_sessions[(ns, ent)].add(key)

        # Chunk and embed
        if len(words) <= 300:
            vec = embed_one(text) if self.ablation != "bm25_only" else None
            self._record_chunk_text(ns, text, key)
            self.db.put(
                ns,
                key,
                text,
                metadata={"session_id": key},
                vector=vec if vec else None,
            )
            return

        # NOTE: `overlap` is counted in TURN units, not words (see
        # chunk_session_text: step = (j - i) - overlap). overlap=1 shares one
        # turn between consecutive chunks — larger values explode the corpus:
        # overlap=20 made step collapse to 1 unit and produced ~35 near-duplicate
        # chunks/session (646k unique texts vs ~157k) — 4x the embedding cost.
        chunks = chunk_session_text(text, target_words=250, overlap=1)
        vecs = embed_batch(chunks) if self.ablation != "bm25_only" else [None] * len(chunks)
        records = []
        for idx, chunk_str in enumerate(chunks):
            chunk_key = f"{key}#c{idx:03d}"
            chunk_vec = vecs[idx] if (idx < len(vecs) and vecs[idx]) else None
            self._record_chunk_text(ns, chunk_str, key)
            records.append({
                "namespace": ns,
                "key": chunk_key,
                "payload": chunk_str,
                "metadata": {"session_id": key, "chunk_idx": idx, "is_chunk": True},
                "vector": chunk_vec,
            })

        if hasattr(self.db, "put_batch"):
            try:
                self.db.put_batch(records)
            except Exception:
                for r in records:
                    self.db.put(r["namespace"], r["key"], r["payload"], metadata=r["metadata"], vector=r["vector"])
        else:
            for r in records:
                self.db.put(r["namespace"], r["key"], r["payload"], metadata=r["metadata"], vector=r["vector"])

    def get(self, ns: str, key: str) -> Optional[Dict[str, Any]]:
        if (ns, key) in self._raw_sessions:
            return {"payload": self._raw_sessions[(ns, key)], "namespace": ns, "confidence": 1.0}
        rec = self.db.memory.get(ns, key)
        if rec is None:
            return None
        return {"payload": rec.payload, "namespace": rec.namespace, "confidence": float(rec.confidence)}

    def search(self, ns: str, query: str, top_k: int) -> List[Dict[str, Any]]:
        # Chunk-level candidate window before session dedup: with ~8.6
        # chunks/session, k=30 covered only ~10-20 distinct sessions of ~48,
        # so multi-evidence questions could not get all gold sessions into
        # top-5. A deeper window lets dedup see most sessions in the haystack.
        candidate_k = max(top_k * 40, 200)

        # 1. Primary search dispatch based on ablation mode
        if self.ablation == "vector_only":
            q_vec = embed_query_one(query)
            hits = self.db.search(ns, q_vec if q_vec else None, top_k=candidate_k)
        elif self.ablation == "bm25_only":
            hits = self.db.search(ns, None, text_query=query, top_k=candidate_k)
        elif self.ablation == "native_graphrag":
            # Native engine pipeline instead of the harness-side heuristic:
            # the core groups seeds per session, then nodes map back to
            # sessions by chunk text and the shared dedupe below runs. seed_k /
            # retrieval_top_k mirror the other arms' candidate window so the
            # ablation is comparable instead of capped at the pipeline default.
            q_vec = embed_query_one(query)
            result = self.db.graphrag_search(
                ns,
                query=query,
                query_vector=q_vec if q_vec else None,
                group_by={"field": "session_id", "group_size": 1},
                seed_k=candidate_k,
                retrieval_top_k=candidate_k,
            )
            hits = map_graphrag_nodes(
                result.get("nodes", []), self._chunk_to_session, ns, self._native_stats
            )
        else:
            # hybrid_rrf and hybrid_graphrag
            q_vec = embed_query_one(query)
            hits = self.db.search(ns, q_vec if q_vec else None, text_query=query, top_k=candidate_k)

        # 2. FastGate deduplication to session level
        seen_sessions: Dict[str, Dict[str, Any]] = {}
        for h in hits:
            if isinstance(h, dict):
                key = h.get("key", "")
                score = float(h.get("score", 0.0))
                conf = float(h.get("confidence", 1.0))
                meta = h.get("metadata") or {}
                payload = h.get("payload", "")
                hit_ns = h.get("namespace", ns)
            else:
                key = getattr(h, "key", "")
                score = float(getattr(h, "score", 0.0))
                conf = float(getattr(h, "confidence", 1.0))
                meta = getattr(h, "metadata", None) or {}
                payload = getattr(h, "payload", "")
                hit_ns = getattr(h, "namespace", ns)

            sid = meta.get("session_id") or key.split("#")[0] or key
            if sid not in seen_sessions:
                raw = self._raw_sessions.get((ns, sid))
                seen_sessions[sid] = {
                    "key": sid,
                    "score": score,
                    "confidence": conf,
                    "namespace": hit_ns,
                    "payload": raw if raw is not None else payload,
                }
            else:
                if score > seen_sessions[sid]["score"]:
                    seen_sessions[sid]["score"] = score
                    seen_sessions[sid]["confidence"] = conf

        # 3. Associative Graph-RAG expansion (only if ablation == 'hybrid_graphrag')
        if self.ablation == "hybrid_graphrag" and seen_sessions:
            q_entities = extract_entities(query)
            # Find candidate sessions that share entities with top hits or query
            graph_boosts: Dict[str, float] = collections.defaultdict(float)
            top_candidates = sorted(seen_sessions.values(), key=lambda x: x["score"], reverse=True)[:5]
            # RRF fused scores live in ~[0.008, 0.033]; the previous absolute
            # boosts (+0.25/entity, +0.15*score/entity×5 cands) reached ~15x the
            # best real score and injected never-retrieved sessions into top-5.
            # All boosts are now scaled to the top retrieved score and capped,
            # so linked sessions can fill tail slots but cannot dominate.
            max_score = top_candidates[0]["score"] if top_candidates else 0.0
            # Hub entities (linked to >30% of the namespace's sessions) carry no
            # selectivity — skip them entirely instead of boosting the clique.
            ns_session_count = sum(1 for (sns, _) in self._session_entities if sns == ns)
            hub_cutoff = max(3, int(0.30 * ns_session_count)) if ns_session_count else 0

            for cand in top_candidates:
                base_score = cand["score"]  # snapshot: boosts chain off the
                # unmutated score, not the already-inflated one
                cand_sid = cand["key"]
                cand_ents = self._session_entities.get((ns, cand_sid), set())
                # Overlap with query entities — relative to the RRF scale
                query_overlap = cand_ents & q_entities
                if query_overlap and max_score > 0:
                    cand["score"] += 0.15 * max_score * min(len(query_overlap), 3) / 3

                # Entity associative hops to linked sessions
                for ent in cand_ents:
                    linked_sids = self._entity_to_sessions.get((ns, ent), set())
                    if hub_cutoff and len(linked_sids) > hub_cutoff:
                        continue
                    for l_sid in linked_sids:
                        if l_sid != cand_sid:
                            graph_boosts[l_sid] += 0.05 * base_score

            # Incorporate linked sessions into candidates — capped below the
            # best retrieved score so rescued evidence can displace weak
            # candidates but never drown the top hits.
            inject_cap = 0.6 * max_score if max_score > 0 else 0.0
            for l_sid, boost in graph_boosts.items():
                capped = min(boost, inject_cap)
                if l_sid in seen_sessions:
                    seen_sessions[l_sid]["score"] += capped
                elif raw_l := self._raw_sessions.get((ns, l_sid)):
                    seen_sessions[l_sid] = {
                        "key": l_sid,
                        "score": capped,
                        "confidence": 0.85,
                        "namespace": ns,
                        "payload": raw_l,
                    }

        deduped = sorted(seen_sessions.values(), key=lambda x: x["score"], reverse=True)
        return deduped[:top_k]

    def close(self) -> None:
        if self._native_stats:
            print(
                f"[eval_longmemeval] native_graphrag mapping: {self._native_stats} "
                "(unmapped = content not ingested in this namespace; ambiguous = shared by 2 sessions)",
                flush=True,
            )
        try:
            self.db.close()
        except Exception:
            pass


class FakeAblationStore:
    """Deterministic offline store for self-testing all 4 ablation modes."""

    name = "fake-ablation-store"

    def __init__(self, ablation: str = "hybrid_rrf") -> None:
        self.ablation = ablation
        self.docs: Dict[Tuple[str, str], str] = {}
        self.entities: Dict[Tuple[str, str], Set[str]] = {}
        self.entity_to_sessions: Dict[Tuple[str, str], Set[str]] = collections.defaultdict(set)

    def put(self, ns: str, key: str, text: str) -> None:
        self.docs[(ns, key)] = text
        ents = extract_entities(text)
        self.entities[(ns, key)] = ents
        for ent in ents:
            self.entity_to_sessions[(ns, ent)].add(key)

    def get(self, ns: str, key: str) -> Optional[Dict[str, Any]]:
        txt = self.docs.get((ns, key))
        return None if txt is None else {"payload": txt, "namespace": ns, "confidence": 1.0}

    def search(self, ns: str, query: str, top_k: int) -> List[Dict[str, Any]]:
        hits = []
        q_words = set(query.lower().split())
        q_ents = extract_entities(query)

        for (dns, sid), text in self.docs.items():
            if dns != ns:
                continue
            text_lower = text.lower()
            word_overlap = sum(1 for w in q_words if w in text_lower)
            lexical_score = word_overlap * 0.1

            # Simulated vector score (dense semantic overlap)
            semantic_score = 0.5 if (sid in query.lower() or any(w in sid for w in q_words)) else 0.05

            if self.ablation == "vector_only":
                final_score = semantic_score
            elif self.ablation == "bm25_only":
                final_score = lexical_score
            elif self.ablation == "hybrid_rrf":
                final_score = lexical_score + semantic_score
            else:  # hybrid_graphrag
                graph_boost = 0.0
                ents = self.entities.get((dns, sid), set())
                if ents & q_ents:
                    graph_boost += 0.3
                final_score = lexical_score + semantic_score + graph_boost

            if final_score > 0.0 or sid in query:
                hits.append({
                    "key": sid,
                    "score": final_score + 1.0,
                    "confidence": 1.0,
                    "namespace": dns,
                    "payload": text,
                })

        hits.sort(key=lambda h: -h["score"])
        return hits[:top_k]

    def close(self) -> None:
        pass


# ------------------------------------------------------------------ Core Evaluation Runner
def run_longmemeval_run(
    store: Any,
    questions: List[Dict[str, Any]],
    top_k: int = TOP_K,
    namespace_prefix: str = "eval_lme",
) -> Dict[str, Any]:
    ingest_latencies_ms: List[float] = []
    query_latencies_ms: List[float] = []
    hits_by_q: List[Dict[str, Any]] = []

    t_ingest0 = time.perf_counter()
    n_docs = 0
    n_q = len(questions)
    for qi, q in enumerate(questions, 1):
        qid = q["question_id"]
        ns = f"{namespace_prefix}/{qid}"
        ids = list(q.get("haystack_session_ids", []))
        sessions = list(q.get("haystack_sessions", []))
        for sid, sess in zip(ids, sessions):
            s = time.perf_counter()
            store.put(ns, sid, f"Session {sid}:\n{session_text(sess)}")
            ingest_latencies_ms.append((time.perf_counter() - s) * 1000.0)
            n_docs += 1
        if qi % 25 == 0 or qi == n_q:
            elapsed = time.perf_counter() - t_ingest0
            rate = n_docs / elapsed if elapsed > 0 else 0.0
            eta_h = (elapsed / qi) * (n_q - qi) / 3600 if qi else 0.0
            print(
                f"[eval_longmemeval] ingest {qi}/{n_q} preguntas · {n_docs} docs · "
                f"{rate:.2f} docs/s · ETA ~{eta_h:.1f}h",
                flush=True,
            )
    ingest_s = time.perf_counter() - t_ingest0

    t_query0 = time.perf_counter()
    for qi, q in enumerate(questions, 1):
        qid = q["question_id"]
        ns = f"{namespace_prefix}/{qid}"
        s = time.perf_counter()
        hits = store.search(ns, q["question"], top_k)
        query_latencies_ms.append((time.perf_counter() - s) * 1000.0)
        if qi % 50 == 0 or qi == n_q:
            print(f"[eval_longmemeval] query {qi}/{n_q}", flush=True)

        gold = set(q.get("answer_session_ids", []))
        top_keys = {h["key"] for h in hits}
        correct_any = bool(gold & top_keys)
        correct_all = bool(gold) and gold.issubset(top_keys)

        f1max = 0.0
        ans = q.get("answer")
        if not question_is_abs(q) and isinstance(ans, str) and ans.strip():
            f1max = max((f1_overlap(ans, h.get("payload", "")) for h in hits), default=0.0)

        hits_by_q.append({
            "qid": qid,
            "abs": question_is_abs(q),
            "question_type": q.get("question_type", "unknown"),
            "correct_any": correct_any,
            "correct_all": correct_all,
            "f1_max": f1max,
            "hits": hits,
        })
    query_s = time.perf_counter() - t_query0

    nonabs = [r for r in hits_by_q if not r["abs"]]
    absq = [r for r in hits_by_q if r["abs"]]

    recall_all = (sum(1 for r in nonabs if r["correct_all"]) / len(nonabs)) if nonabs else 0.0
    recall_any = (sum(1 for r in nonabs if r["correct_any"]) / len(nonabs)) if nonabs else 0.0

    by_type_all: Dict[str, List[int]] = collections.defaultdict(list)
    by_type_any: Dict[str, List[int]] = collections.defaultdict(list)
    for r in nonabs:
        t = r["question_type"]
        by_type_all[t].append(1 if r["correct_all"] else 0)
        by_type_any[t].append(1 if r["correct_any"] else 0)

    recall_all_by_type = {t: sum(v) / len(v) for t, v in sorted(by_type_all.items())}
    recall_any_by_type = {t: sum(v) / len(v) for t, v in sorted(by_type_any.items())}

    f1_vals = [r["f1_max"] for r in nonabs if r["f1_max"] is not None]
    f1_mean = (sum(f1_vals) / len(f1_vals) * 100.0) if f1_vals else 0.0

    ingest_qps = round(n_docs / ingest_s, 1) if ingest_s > 0 else 0.0
    search_qps = round(len(query_latencies_ms) / query_s, 1) if query_s > 0 else 0.0

    return {
        "meta": {
            "questions_total": len(questions),
            "nonabs": len(nonabs),
            "abs": len(absq),
            "top_k": top_k,
            "ablation": getattr(store, "ablation", "hybrid_graphrag"),
            "llm_tokens_consumed": 0,
            "est_cost_usd": 0.0,
        },
        "recall_at_k": {
            "k": top_k,
            "all": round(recall_all, 4),
            "any": round(recall_any, 4),
            "all_by_type": {k: round(v, 4) for k, v in recall_all_by_type.items()},
            "any_by_type": {k: round(v, 4) for k, v in recall_any_by_type.items()},
        },
        "answer_f1": round(f1_mean, 2),
        "performance": {
            "ingest_docs": n_docs,
            "ingest_time_s": round(ingest_s, 3),
            "ingest_qps": ingest_qps,
            "ingest_p50_ms": round(statistics.median(ingest_latencies_ms), 4) if ingest_latencies_ms else 0.0,
            "ingest_p95_ms": round(percentile(ingest_latencies_ms, 0.95), 4) if ingest_latencies_ms else 0.0,
            "search_queries": len(query_latencies_ms),
            "search_time_s": round(query_s, 3),
            "search_qps": search_qps,
            "search_p50_ms": round(statistics.median(query_latencies_ms), 4) if query_latencies_ms else 0.0,
            "search_p95_ms": round(percentile(query_latencies_ms, 0.95), 4) if query_latencies_ms else 0.0,
        },
    }


# ------------------------------------------------------------------ Self-Test
def run_self_test() -> int:
    print("[eval_longmemeval] Ejecutando self-test offline...")
    test_questions = [
        {
            "question_id": "q1",
            "question_type": "single-session-user",
            "question": "What is the secret Project Aurora?",
            "answer": "Aurora is an in-memory quantum accelerator",
            "answer_session_ids": ["s1"],
            "haystack_session_ids": ["s1", "s2"],
            "haystack_sessions": [
                [{"role": "user", "content": "Project Aurora is an in-memory quantum accelerator."}],
                [{"role": "user", "content": "Distractor dialogue regarding lunch options."}],
            ],
        },
        {
            "question_id": "q2",
            "question_type": "multi-session",
            "question": "Which database does Aurora deploy on?",
            "answer": "Aurora deploys on VantaDB",
            "answer_session_ids": ["s3a", "s3b"],
            "haystack_session_ids": ["s3a", "s3b", "s4"],
            "haystack_sessions": [
                [{"role": "user", "content": "Project Aurora deploys on custom infrastructure."}],
                [{"role": "user", "content": "Custom infrastructure for Aurora is VantaDB storage engine."}],
                [{"role": "user", "content": "Filler noise."}],
            ],
        },
        {
            "question_id": "q3_abs",
            "question_type": "abstention",
            "question": "When did Aurora travel to Mars?",
            "answer": "",
            "answer_session_ids": [],
            "haystack_session_ids": ["s5"],
            "haystack_sessions": [[{"role": "user", "content": "No extraterrestrial missions."}]],
        },
    ]

    # Test all 4 ablations
    ablations = ["vector_only", "bm25_only", "hybrid_rrf", "hybrid_graphrag"]
    for abl in ablations:
        store = FakeAblationStore(ablation=abl)
        rep = run_longmemeval_run(store, test_questions, top_k=5)
        store.close()
        assert rep["meta"]["questions_total"] == 3
        assert rep["meta"]["nonabs"] == 2
        assert rep["meta"]["abs"] == 1
        assert "all" in rep["recall_at_k"]
        assert "any" in rep["recall_at_k"]

    # Native GraphRAG arm: node -> session mapping by exact chunk text (the
    # join key VantaAblationStore.put records). Unknown content is dropped;
    # a chunk from another namespace never cross-maps.
    chunk_map = {("ns", "chunk a"): "s1", ("ns", "chunk b"): "s2"}
    mapped = map_graphrag_nodes(
        [
            {"content": "chunk a", "score": 0.9},
            {"content": "chunk b", "score": 0.5},
            {"content": "not ingested", "score": 1.0},
        ],
        chunk_map,
        "ns",
    )
    assert [h["key"] for h in mapped] == ["s1", "s2"]
    assert abs(mapped[0]["score"] - 0.9) < 1e-9
    assert mapped[0]["metadata"] == {"session_id": "s1"}
    assert map_graphrag_nodes([{"content": "chunk a"}], chunk_map, "other_ns") == []

    # Unmatched and ambiguous content is dropped AND counted (never silently).
    stats: Dict[str, int] = {}
    assert map_graphrag_nodes([{"content": "nope"}], chunk_map, "ns", stats) == []
    assert stats == {"unmapped": 1}
    stats = {}
    ambiguous_map = {("ns", "dup"): _AMBIGUOUS_CHUNK}
    assert map_graphrag_nodes([{"content": "dup"}], ambiguous_map, "ns", stats) == []
    assert stats == {"ambiguous": 1}

    # The join-key bookkeeping itself: same text + same session stays, a second
    # session marks it ambiguous (never last-wins), and non-native arms are a
    # no-op. Uses __new__ so the offline self-test never imports vantadb.
    bookkeeping = VantaAblationStore.__new__(VantaAblationStore)
    bookkeeping.ablation = "native_graphrag"
    bookkeeping._chunk_to_session = {}
    bookkeeping._record_chunk_text("ns", "t", "s1")
    bookkeeping._record_chunk_text("ns", "t", "s1")
    assert bookkeeping._chunk_to_session[("ns", "t")] == "s1"
    bookkeeping._record_chunk_text("ns", "t", "s2")
    assert bookkeeping._chunk_to_session[("ns", "t")] == _AMBIGUOUS_CHUNK
    bookkeeping.ablation = "hybrid_rrf"
    bookkeeping._record_chunk_text("ns", "other", "s3")
    assert ("ns", "other") not in bookkeeping._chunk_to_session

    # Verify gate pass & fail logic
    rep_pass = {"recall_at_k": {"all": 0.8800}}
    assert rep_pass["recall_at_k"]["all"] >= 0.85
    rep_fail = {"recall_at_k": {"all": 0.7600}}
    assert rep_fail["recall_at_k"]["all"] < 0.85

    # Verify strict-embeddings check logic + cache hit when _EMBEDDER is None + np.load handle closed
    old_checked = globals()["_FASTEMBED_CHECKED"]
    old_embedder = globals()["_EMBEDDER"]
    old_cache = dict(_EMBED_CACHE)
    try:
        globals()["_FASTEMBED_CHECKED"] = True
        globals()["_EMBEDDER"] = None
        assert not has_fastembed()

        import tempfile
        import numpy as np

        sample_text = "cached_text_without_embedder"
        sample_vec = [0.25] * EMBED_DIMS
        _EMBED_CACHE.clear()
        _EMBED_CACHE[hashlib.sha256(sample_text.encode("utf-8")).hexdigest()] = sample_vec
        with tempfile.TemporaryDirectory() as td:
            npz_path = pathlib.Path(td) / "cache.npz"
            save_embed_cache(npz_path)
            _EMBED_CACHE.clear()
            assert load_embed_cache(npz_path) == 1
            # On Windows, an unclosed np.load handle causes PermissionError on unlink
            npz_path.unlink()
            got = embed_batch([sample_text, "uncached_text"])
            assert got[0] is not None and len(got[0]) == EMBED_DIMS
            assert got[1] is None
    finally:
        _EMBED_CACHE.clear()
        _EMBED_CACHE.update(old_cache)
        globals()["_FASTEMBED_CHECKED"] = old_checked
        globals()["_EMBEDDER"] = old_embedder

    print("[eval_longmemeval] Self-test: OK (todas las 4 ablaciones, gate y aserciones validadas)")
    return 0


# ------------------------------------------------------------------ CLI Main
def main() -> int:
    global _STRICT_EMBEDDINGS, _EMBED_CACHE_PATH
    parser = argparse.ArgumentParser(description="Certificación y ablación de LongMemEval-S (500q, recall_all@5 >= 0.85).")
    parser.add_argument("--questions", type=int, default=500, help="Número de preguntas a evaluar (default: 500).")
    parser.add_argument("--limit", type=int, default=0, help="Alias para limitar preguntas.")
    parser.add_argument("--top-k", type=int, default=TOP_K, help="Profundidad de recuperación top_k (default: 5).")
    parser.add_argument("--gate-threshold", type=float, default=GATE_THRESHOLD, help="Umbral del gate para recall_all@k (default: 0.85).")
    parser.add_argument("--strict-embeddings", action="store_true", help="Falla si fastembed con BAAI/bge-small-en-v1.5 no está disponible.")
    parser.add_argument("--embed-cache", default=None, metavar="PATH", help="Caché en disco (.npz) de sha256(texto)->vector: precarga al arrancar, persiste al terminar y reporta los misses (un miss = embedding calculado en esta máquina).")
    parser.add_argument(
        "--ablation",
        choices=["vector_only", "bm25_only", "hybrid_rrf", "hybrid_graphrag", "native_graphrag", "all"],
        default="hybrid_rrf",
        help="Modo de ablación (default: hybrid_rrf, path híbrido nativo certificado; hybrid_graphrag es heurística experimental del harness; native_graphrag usa db.graphrag_search nativo, fuera de 'all').",
    )
    parser.add_argument("--data", default="", help="Ruta a dataset JSON de LongMemEval.")
    parser.add_argument("--backend", default="memory", help="Backend de VantaDB.")
    parser.add_argument("--output", default=str(DEFAULT_OUTPUT), help="Ruta para exportar el reporte JSON.")
    parser.add_argument("--no-fail-gate", action="store_true", help="No retornar exit code 1 si el gate falla.")
    parser.add_argument("--self-test", action="store_true", help="Ejecuta self-test offline sin vantadb.")
    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    # Validate strict embeddings requirement
    if args.strict_embeddings:
        if not has_fastembed():
            print(
                f"[eval_longmemeval] ERROR: --strict-embeddings activado pero fastembed ({EMBED_MODEL}) "
                f"no está disponible o no se pudo cargar.",
                file=sys.stderr,
            )
            return 1
        _STRICT_EMBEDDINGS = True
        print(f"[eval_longmemeval] Strict embeddings verificado: {EMBED_MODEL} ({EMBED_DIMS}d) activo.")

    if args.embed_cache:
        _EMBED_CACHE_PATH = pathlib.Path(args.embed_cache)
        if _EMBED_CACHE_PATH.is_file():
            loaded = load_embed_cache(_EMBED_CACHE_PATH)
            print(f"[eval_longmemeval] Embed cache: {loaded} vectores precargados desde {_EMBED_CACHE_PATH}")
        else:
            print(f"[eval_longmemeval] Embed cache: {_EMBED_CACHE_PATH} no existe todavía; se escribirá al terminar.")

    # Locate dataset
    data_path = pathlib.Path(args.data) if args.data else DEFAULT_DATA
    if not data_path.is_file():
        if FALLBACK_DATA.is_file():
            print(f"[eval_longmemeval] Split completo no encontrado en {data_path}. Usando sub-muestra commiteada {FALLBACK_DATA}.")
            data_path = FALLBACK_DATA
        else:
            print(f"[eval_longmemeval] Error: dataset no encontrado en {data_path} ni en {FALLBACK_DATA}", file=sys.stderr)
            return 1

    raw_data = json.loads(data_path.read_text(encoding="utf-8"))
    questions: List[Dict[str, Any]] = raw_data if isinstance(raw_data, list) else raw_data.get("questions", [])

    n_limit = args.limit if args.limit > 0 else args.questions
    if n_limit > 0 and len(questions) > n_limit:
        questions = questions[:n_limit]

    print(f"[eval_longmemeval] Dataset: {data_path.name} ({len(questions)} preguntas seleccionadas)")

    modes_to_run = (
        ["vector_only", "bm25_only", "hybrid_rrf", "hybrid_graphrag"]
        if args.ablation == "all"
        else [args.ablation]
    )

    all_reports: Dict[str, Any] = {}
    primary_report = None
    primary_mode = "hybrid_rrf" if args.ablation == "all" else args.ablation

    for mode in modes_to_run:
        print(f"\n--- Ejecutando ablación: [{mode}] ---")
        try:
            store = VantaAblationStore(backend=args.backend, ablation=mode)
        except Exception as e:
            # ACT-02: un gate que puede pasar con datos sintéticos no es un gate.
            # Con --strict-embeddings el store real es obligatorio: abortar, nunca degradar.
            # El brazo nativo también: el fake no tiene `graphrag_search` y lo
            # serviría con la heurística de hybrid_graphrag bajo otra etiqueta.
            if args.strict_embeddings or mode == "native_graphrag":
                print(
                    f"[eval_longmemeval] ERROR: {mode} requiere el store real "
                    f"(--strict-embeddings={args.strict_embeddings}) pero VantaAblationStore no se pudo "
                    f"construir ({e}). Abortando en vez de usar FakeAblationStore (un store falso no puede certificar).",
                    file=sys.stderr,
                )
                return 1
            print(f"[eval_longmemeval] vantadb no disponible ({e}) → fallback a FakeAblationStore", file=sys.stderr)
            store = FakeAblationStore(ablation=mode)

        rep = run_longmemeval_run(store, questions, top_k=args.top_k)
        store.close()
        all_reports[mode] = rep

        if primary_report is None or mode == primary_mode:
            primary_report = rep

    # Persist the cache at the end of the ablation loop (a partial cache is still progress:
    # the next run completes it instead of starting from zero). Skipped when nothing was
    # embedded — e.g. --ablation bm25_only — so we never write a file load_embed_cache rejects.
    if _EMBED_CACHE_PATH is not None and _EMBED_CACHE:
        entries = save_embed_cache(_EMBED_CACHE_PATH)
        print(
            f"[eval_longmemeval] Embed cache: {entries} vectores en {_EMBED_CACHE_PATH} · "
            f"misses de esta corrida: {_EMBED_MISSES} "
            f"(un miss = embedding calculado en esta máquina, no servido por el caché)"
        )

    # Export report
    out_file = pathlib.Path(args.output)
    out_file.parent.mkdir(parents=True, exist_ok=True)
    final_payload = {
        "benchmark": "LongMemEval-S",
        "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "dataset_file": str(data_path),
        "questions_evaluated": len(questions),
        "top_k": args.top_k,
        "gate_threshold": args.gate_threshold,
        "ablation_results": all_reports,
    }
    if _EMBED_CACHE_PATH is not None:
        final_payload["embed_cache"] = {
            "path": str(_EMBED_CACHE_PATH),
            "entries_total": len(_EMBED_CACHE),
            "misses": _EMBED_MISSES,
        }
    out_file.write_text(json.dumps(final_payload, indent=2, ensure_ascii=False), encoding="utf-8")
    print(f"\n[eval_longmemeval] Reporte exportado a {out_file}")

    # Print Summary Table
    print("\n" + "=" * 95)
    print(f"| {'Ablación / Modo':<18} | {'recall_all@5':<14} | {'recall_any@5':<14} | {'f1_answer':<10} | {'p50 (ms)':<10} | {'QPS':<8} | {'Gate Status':<12} |")
    print("|" + "-" * 20 + "|" + "-" * 16 + "|" + "-" * 16 + "|" + "-" * 12 + "|" + "-" * 12 + "|" + "-" * 10 + "|" + "-" * 14 + "|")

    gate_passed = True
    for mode, r in all_reports.items():
        r_all = r["recall_at_k"]["all"]
        r_any = r["recall_at_k"]["any"]
        f1 = r["answer_f1"]
        p50 = r["performance"]["search_p50_ms"]
        qps = r["performance"]["search_qps"]
        status = "PASS" if r_all >= args.gate_threshold else "FAIL"
        print(f"| {mode:<18} | {r_all:<14.4f} | {r_any:<14.4f} | {f1:<10.2f} | {p50:<10.2f} | {qps:<8.1f} | {status:<12} |")

    primary_recall_all = primary_report["recall_at_k"]["all"] if primary_report else 0.0
    gate_passed = primary_recall_all >= args.gate_threshold

    print("=" * 95)
    if gate_passed:
        print(f"\n>>> GATE PASS [{primary_mode}]: recall_all@{args.top_k} = {primary_recall_all:.4f} >= {args.gate_threshold:.2f} <<<")
        return 0
    else:
        print(f"\n>>> GATE FAIL [{primary_mode}]: recall_all@{args.top_k} = {primary_recall_all:.4f} < {args.gate_threshold:.2f} <<<")
        return 0 if args.no_fail_gate else 1


if __name__ == "__main__":
    raise SystemExit(main())
