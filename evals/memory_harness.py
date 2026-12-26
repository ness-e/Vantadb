#!/usr/bin/env python3
"""evals/memory_harness.py — VER-08 real-dataset memory harness (LongMemEval-S).

Runs the real LongMemEval-S schema (committed sub-sample in `evals/data/`, or
the full locally-downloaded split) against the real `vantadb` Python bindings
and reports: recall_all@k + recall_any@k (session-level), p50/p95/p99 query
latency, ingest QPS, write-quality, abstention proxy, token-economy, per-user
namespace isolation, and the MGR-12 §5.2 calibration pairs (ECE + temperature
scaling live in `evals/calibration.py`).

Protocol (pinned — see docs/user/operations/BENCHMARKS.md §19):
  * Judge: DETERMINISTIC (no LLM). Correctness proxy = session-level evidence
    retrieval, reported in BOTH forms:
      - `recall_all@k` = ALL `answer_session_ids` present in the top-k hits —
        the form LongMemEval's own retrieval eval reports (upstream-comparable).
      - `recall_any@k` = at least one `answer_session_ids` session in the top-k
        (hit-rate; secondary, kept for continuity).
    The QA-level LLM judge (GPT-4o, LongMemEval's `evaluate_qa.py`) is
    deliberately NOT used here (owner Q1: manual report only, never the gate).
  * Calibration pairs carry `correct` = recall_any-style question-level
    correctness (any-evidence) — declared, not recomputed per record.
  * Determinism: dataset fixed (sha256 recorded), top_k fixed, backend fixed.
  * Hardware: recorded in the report (Regla 11).

Known proxies (declared limits — never present these as LLM-judged numbers):
  * token-economy   = whitespace word count of retrieved payloads (no tokenizer).
  * abstention      = score-threshold separation on `_abs` questions; there is
    no generated answer, so this is a retrieval-level proxy.
  * write-quality   = write→read fidelity: after ingest, every non-chunked
    record must be retrievable from the DB by exact key (`memory.get`) with a
    byte-identical payload (chunked sessions have no exact-key record: they are
    counted apart, never scored as recovered).
  * per-user isolation = every hit must belong to the searched namespace and to
    the searched question's session set (per-question namespaces = per-user).

Commands (Regla 11):
  python evals/memory_harness.py --label subset-5q
  python evals/memory_harness.py --data datasets/longmemeval/longmemeval_s_cleaned.json --limit 100 --label local-100q
  python evals/memory_harness.py --self-test     # offline, no vantadb, no network

# ponytail: single-file harness, stdlib only; reuses evals/calibration.py for ECE.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import pathlib
import platform
import statistics
import sys
import time

try:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
except Exception:
    pass

# `calibration.py` lives next to this file; `python evals/memory_harness.py`
# puts evals/ on sys.path[0], and pytest/import-from-root also works.
try:
    from calibration import (
        calibrate as calibration_report,
        split_longmemeval_calibration_holdout,
        compute_split_ids_sha256,
        CALIBRATION_SPLIT_GUARD,
    )
except ImportError:  # package-style import (evals.memory_harness)
    from evals.calibration import (  # type: ignore
        calibrate as calibration_report,
        split_longmemeval_calibration_holdout,
        compute_split_ids_sha256,
        CALIBRATION_SPLIT_GUARD,
    )

HERE = pathlib.Path(__file__).parent
REPO_ROOT = HERE.resolve().parent
DEFAULT_DATA = HERE / "data" / "longmemeval_s_subset.json"
DEFAULT_OUTPUT = REPO_ROOT / "metricas" / "memoria" / "memory_harness_report.json"
TOP_K = 5
ABSTENTION_TAU_PCTL = 0.05  # abstention proxy: 5th percentile of evidence scores


# ---------------------------------------------------------------- pure helpers
def percentile(vals: list, p: float) -> float:
    """Nearest-rank percentile (standard nearest-rank convention)."""
    if not vals:
        return 0.0
    ordered = sorted(vals)
    n = len(ordered)
    idx = max(0, min(math.ceil(p * n) - 1, n - 1))
    return ordered[idx]


def question_is_abs(q: dict) -> bool:
    return str(q.get("question_id", "")).endswith("_abs")


def f1_overlap(gold: str, pred: str) -> float:
    """LoCoMo-style lexical F1 (case-insensitive word overlap)."""
    g, p = gold.lower().split(), pred.lower().split()
    if not g or not p:
        return 0.0
    from collections import Counter
    common = sum((Counter(g) & Counter(p)).values())
    if not common:
        return 0.0
    prec, rec = common / len(p), common / len(g)
    return 2 * prec * rec / (prec + rec)


def bleu1(gold: str, pred: str) -> float:
    """BLEU-1 (Mem0/LoCoMo standard): clipped unigram precision + brevity penalty."""
    import math
    g, p = gold.lower().split(), pred.lower().split()
    if not g or not p:
        return 0.0
    from collections import Counter
    common = sum((Counter(g) & Counter(p)).values())
    prec = common / len(p)
    bp = 1.0 if len(p) >= len(g) else math.exp(1.0 - len(g) / len(p))
    return bp * prec


def session_text(session: list) -> str:
    """Flatten a LongMemEval session (list of {role, content}) to plain text."""
    return "\n".join(f"{t.get('role', '?')}: {t.get('content', '')}" for t in session)


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def _total_ram_gb() -> float | None:
    """Best-effort physical RAM (Regla 11 hardware record)."""
    try:
        if platform.system() == "Windows":
            import ctypes

            class _MemStatus(ctypes.Structure):
                _fields_ = [
                    ("dwLength", ctypes.c_ulong),
                    ("dwMemoryLoad", ctypes.c_ulong),
                    ("ullTotalPhys", ctypes.c_ulonglong),
                    ("ullAvailPhys", ctypes.c_ulonglong),
                    ("ullTotalPageFile", ctypes.c_ulonglong),
                    ("ullAvailPageFile", ctypes.c_ulonglong),
                    ("ullTotalVirtual", ctypes.c_ulonglong),
                    ("ullAvailVirtual", ctypes.c_ulonglong),
                    ("ullAvailExtendedVirtual", ctypes.c_ulonglong),
                ]

            m = _MemStatus()
            m.dwLength = ctypes.sizeof(_MemStatus)
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m))
            return round(m.ullTotalPhys / 1024**3, 2)
        page = os.sysconf("SC_PAGE_SIZE")  # type: ignore[name-defined]  # POSIX
        pages = os.sysconf("SC_PHYS_PAGES")  # type: ignore[name-defined]
        return round(page * pages / 1024**3, 2)
    except Exception:
        return None


# ------------------------------------------------------------------ embeddings + chunking helpers
EMBED_MODEL = "BAAI/bge-small-en-v1.5"
EMBED_DIMS = 384
_EMBED_CACHE: dict[str, list[float]] = {}
_EMBEDDER = None
_FASTEMBED_CHECKED = False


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
    """Return True if fastembed is importable and model loaded successfully."""
    return _get_embedder() is not None


def embed_batch(texts: list[str]) -> list[list[float] | None]:
    """Batch embed multiple texts with in-memory hash cache.

    Cache hits are served even when fastembed is unavailable (a precomputed
    .npz can replay offline); uncached texts get None without raising.
    Uncached texts are embedded in a single batch ONNX call for maximum throughput.
    """
    if not texts:
        return []

    results: list[list[float] | None] = [None] * len(texts)
    missing_indices: list[int] = []
    missing_texts: list[str] = []

    for idx, text in enumerate(texts):
        thash = hashlib.sha256(text.encode("utf-8")).hexdigest()
        cached = _EMBED_CACHE.get(thash)
        if cached is not None:
            results[idx] = cached
        else:
            missing_indices.append(idx)
            missing_texts.append(text)

    if missing_texts:
        embedder = _get_embedder()
        if embedder is None:
            return results
        try:
            raw_embeddings = list(embedder.embed(missing_texts))
            for midx, text, emb in zip(missing_indices, missing_texts, raw_embeddings):
                vec = [float(x) for x in emb]
                thash = hashlib.sha256(text.encode("utf-8")).hexdigest()
                _EMBED_CACHE[thash] = vec
                results[midx] = vec
        except Exception:
            pass

    return results


def embed_one(text: str) -> list[float]:
    """Embed a single query or text.

    If fastembed is available, returns 384d list[float].
    If fastembed is unavailable, returns [] (clean fallback for search).
    """
    res = embed_batch([text])
    if res and res[0] is not None:
        return res[0]
    return []


def chunk_session_text(text: str, target_words: int = 250, overlap: int = 1) -> list[str]:
    """Split session text into turn/paragraph windows (~200-300 words with overlap)."""
    lines = text.splitlines(keepends=True)
    units: list[str] = []
    current_unit: list[str] = []

    for line in lines:
        stripped = line.strip()
        is_turn = any(
            stripped.startswith(prefix)
            for prefix in ("user:", "assistant:", "system:", "human:", "Session ")
        )
        if is_turn and current_unit:
            units.append("".join(current_unit).strip())
            current_unit = [line]
        elif not stripped and current_unit:
            units.append("".join(current_unit).strip())
            current_unit = []
        else:
            current_unit.append(line)
    if current_unit:
        units.append("".join(current_unit).strip())

    units = [u for u in units if u]
    if not units:
        return [text]

    refined_units: list[str] = []
    for u in units:
        words = u.split()
        if len(words) <= 300:
            refined_units.append(u)
        else:
            for i in range(0, len(words), 200):
                refined_units.append(" ".join(words[i : i + 250]))

    chunks: list[str] = []
    i = 0
    n = len(refined_units)
    while i < n:
        chunk_units: list[str] = []
        words_in_chunk = 0
        j = i
        while j < n:
            u_words = len(refined_units[j].split())
            if chunk_units and (words_in_chunk + u_words > 320):
                break
            chunk_units.append(refined_units[j])
            words_in_chunk += u_words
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


# ------------------------------------------------------------------ adapters
class VantaStore:
    """Thin adapter over the real `vantadb` Python bindings."""

    name = "vantadb"
    supports_write_quality = True

    def __init__(self, backend: str = "memory") -> None:
        import vantadb  # type: ignore

        self.backend = backend
        self.db = vantadb.Client(":memory:", backend=backend)
        self.version = getattr(vantadb, "__version__", "?")
        self._raw_sessions: dict[tuple[str, str], str] = {}

    def put(self, ns: str, key: str, text: str) -> None:
        # Preserve original session text for write-quality and payload retrieval
        self._raw_sessions[(ns, key)] = text
        words = text.split()

        # Atomic / short text (<= 300 words) -> single record with dense embedding
        if len(words) <= 300:
            vec = embed_one(text)
            self.db.put(
                ns,
                key,
                text,
                metadata={"session_id": key},
                vector=vec if vec else None,
            )
            return

        # Long session (> 300 words) -> chunk into turn/paragraph windows
        chunks = chunk_session_text(text, target_words=250, overlap=1)
        vecs = embed_batch(chunks)
        records = []
        for idx, chunk_str in enumerate(chunks):
            chunk_key = f"{key}#c{idx:03d}"
            chunk_vec = vecs[idx] if (idx < len(vecs) and vecs[idx]) else None
            records.append({
                "namespace": ns,
                "key": chunk_key,
                "payload": chunk_str,
                "metadata": {
                    "session_id": key,
                    "chunk_idx": idx,
                    "is_chunk": True,
                },
                "vector": chunk_vec,
            })

        if hasattr(self.db, "put_batch") and callable(self.db.put_batch):
            try:
                self.db.put_batch(records)
            except Exception:
                for r in records:
                    self.db.put(
                        r["namespace"],
                        r["key"],
                        r["payload"],
                        metadata=r["metadata"],
                        vector=r["vector"],
                    )
        else:
            for r in records:
                self.db.put(
                    r["namespace"],
                    r["key"],
                    r["payload"],
                    metadata=r["metadata"],
                    vector=r["vector"],
                )

    def get(self, ns: str, key: str) -> dict | None:
        # Always hit the real DB first: the in-memory mirror is only a fallback
        # for chunked sessions (a long session is stored as key#cNNN chunks, so
        # its exact key has no single record). The old short-circuit returned
        # the mirror with confidence 1.0 and never touched db.memory.get, which
        # made write-quality vacuous by construction.
        rec = self.db.memory.get(ns, key)
        if rec is not None:
            return {
                "payload": rec.payload,
                "namespace": rec.namespace,
                "confidence": float(rec.confidence),
                "source": "db",
            }
        raw = self._raw_sessions.get((ns, key))
        if raw is not None:
            return {
                "payload": raw,
                "namespace": ns,
                "confidence": None,
                "source": "raw-fallback",
            }
        return None

    def search(self, ns: str, query: str, top_k: int) -> list[dict]:
        q_vec = embed_one(query)
        candidate_k = max(top_k * 6, 20)
        hits = self.db.search(ns, q_vec, text_query=query, top_k=candidate_k)

        seen_sessions: dict[str, dict] = {}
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

            sid = meta.get("session_id") or key.split("#")[0]
            if not sid:
                sid = key

            if sid not in seen_sessions:
                raw_payload = self._raw_sessions.get((ns, sid))
                seen_sessions[sid] = {
                    "key": sid,
                    "score": score,
                    "confidence": conf,
                    "namespace": hit_ns,
                    "payload": raw_payload if raw_payload is not None else payload,
                }
            else:
                if score > seen_sessions[sid]["score"]:
                    seen_sessions[sid]["score"] = score
                    seen_sessions[sid]["confidence"] = conf

        deduped = sorted(seen_sessions.values(), key=lambda x: x["score"], reverse=True)
        return deduped[:top_k]

    def close(self) -> None:
        try:
            self.db.close()
        except Exception:
            pass

    def config_summary(self) -> dict:
        return {
            "system": "vantadb",
            "backend": self.backend,
            "version": self.version,
            "embedder": f"fastembed {EMBED_MODEL} ({EMBED_DIMS}d)" if has_fastembed() else "none (text-only BM25)",
            "chunking": "turns/paragraphs window (~200-300 words, 1 overlap)",
            "search": "hybrid RRF (dense HNSW + sparse BM25) + session deduplication",
        }


VantaAdapter = VantaStore


# ------------------------------------------------------------------- runner
def run_harness(
    store,
    questions: list[dict],
    top_k: int = TOP_K,
    namespace_prefix: str = "eval",
    measure_write_quality: bool = True,
    ingest_once: bool = False,
) -> dict:
    """Core run: ingest per-question namespaces, search, compute metrics.

    ``ingest_once=True`` ingests the haystack ONCE into a single shared
    namespace (``namespace_prefix``) instead of one namespace per question, so
    a benchmark whose questions share one conversation (BEAM: 20 probing
    questions in chats/1M/1) does not re-ingest the same documents for every
    question (the O(n^2) path). Search and metrics still run per question;
    repeated ``(namespace, session)`` puts are skipped and counted as
    ``reused_docs`` (a repeated key with different content is also counted in
    ``sid_text_conflicts`` and keeps the first content). One canary document is
    written to ``<namespace_prefix>/canary`` so the isolation check can still
    observe a cross-namespace leak. The default path is unchanged: one
    namespace per question and no extra report keys.
    """
    ingest_latencies_ms: list[float] = []
    query_latencies_ms: list[float] = []
    wq_checked = wq_recovered = wq_chunked = wq_chunked_ok = 0
    isolation_checks = isolation_violations = 0
    hits_by_q: list[dict] = []
    session_ids_by_q: dict[str, set] = {}

    # Ingest streaming (no buffering: the default path keeps HEAD's memory shape
    # and its exact per-doc timing, serialization included). With ingest_once
    # the same session is written once no matter how many questions share it.
    seen_docs: dict[tuple[str, str], list] = {}
    n_reused = n_conflicts = 0
    t_ingest0 = time.perf_counter()
    n_docs = 0
    for q in questions:
        qid = q["question_id"]
        ns = namespace_prefix if ingest_once else f"{namespace_prefix}/{qid}"
        ids = list(q.get("haystack_session_ids", []))
        sessions = list(q.get("haystack_sessions", []))
        session_ids_by_q[qid] = set(ids)
        for sid, sess in zip(ids, sessions):
            if ingest_once:
                prev = seen_docs.get((ns, sid))
                if prev is not None:
                    n_reused += 1
                    if prev is not sess and prev != sess:  # identity fast path
                        n_conflicts += 1
                    continue
                seen_docs[(ns, sid)] = sess
            s = time.perf_counter()
            store.put(ns, sid, f"Session {sid}:\n{session_text(sess)}")
            ingest_latencies_ms.append((time.perf_counter() - s) * 1000.0)
            n_docs += 1
    ingest_s = time.perf_counter() - t_ingest0

    # Canary for the shared-namespace mode: the isolation check below can only
    # catch a leak if there is something to leak. One doc in a foreign
    # namespace is enough (a correct search never returns it). Untimed and
    # reported apart (canary_docs) so `ingest.docs` stays document puts.
    canary_docs = 0
    if ingest_once:
        store.put(f"{namespace_prefix}/canary", "canary", "isolation canary: must never be returned")
        canary_docs = 1

    # write-quality: write→read fidelity — exact-key get must return the
    # byte-identical payload that was written, from the DB (not from the
    # harness's own mirror).
    if measure_write_quality:
        if ingest_once:
            wq_docs = [(ns, sid, sess) for (ns, sid), sess in seen_docs.items()]
        else:  # same per-question order as the ingest loop
            wq_docs = [
                (f"{namespace_prefix}/{q['question_id']}", sid, sess)
                for q in questions
                for sid, sess in zip(q.get("haystack_session_ids", []), q.get("haystack_sessions", []))
            ]
        for ns, sid, sess in wq_docs:
            expected = f"Session {sid}:\n{session_text(sess)}"
            if len(expected.split()) > 300:
                # Stored as chunks (key#cNNN): no exact-key record exists, so
                # it cannot be scored as fidelity. The mirror fallback is
                # still exercised and reported as a weaker, declared check.
                wq_chunked += 1
                rec = store.get(ns, sid)
                if rec is not None and rec.get("source") == "raw-fallback" and rec["payload"] == expected:
                    wq_chunked_ok += 1
                continue
            rec = store.get(ns, sid)
            wq_checked += 1
            if rec is not None and rec.get("source") == "db" and rec["payload"] == expected:
                wq_recovered += 1

    # queries + isolation + calibration pairs
    calibration_pairs: list[list] = []
    for q in questions:
        qid = q["question_id"]
        ns = namespace_prefix if ingest_once else f"{namespace_prefix}/{qid}"
        s = time.perf_counter()
        hits = store.search(ns, q["question"], top_k)
        query_latencies_ms.append((time.perf_counter() - s) * 1000.0)
        expected_keys = session_ids_by_q[qid]
        for h in hits:
            isolation_checks += 1
            if h["namespace"] != ns or h["key"] not in expected_keys:
                isolation_violations += 1
        gold = set(q.get("answer_session_ids", []))
        top_keys = {h["key"] for h in hits}
        correct_any = bool(gold & top_keys)
        correct_all = bool(gold) and gold.issubset(top_keys)
        # Lexical answer-F1 (LoCoMo-style secondary): best word-overlap between
        # the gold answer text and any top-k payload. Retrieval-level only —
        # QA correctness stays with the manual LLM-judge report (owner Q1).
        f1max = None
        b1max = None
        ans = q.get("answer")
        if not question_is_abs(q) and isinstance(ans, str) and ans.strip():
            f1max = max((f1_overlap(ans, h.get("payload", "")) for h in hits), default=0.0)
            b1max = max((bleu1(ans, h.get("payload", "")) for h in hits), default=0.0)
        hits_by_q.append(
            {
                "qid": qid,
                "abs": question_is_abs(q),
                "correct_any": correct_any,
                "correct_all": correct_all,
                "f1_max": f1max,
                "bleu1_max": b1max,
                "hits": hits,
            }
        )
        if not question_is_abs(q) and hits:
            # Calibration pair correctness = recall_any-style (any-evidence),
            # question-level; declared in the docstring and BENCHMARKS §19.
            for h in hits:
                calibration_pairs.append([h["confidence"], 1 if correct_any else 0])

    nonabs = [r for r in hits_by_q if not r["abs"]]
    absq = [r for r in hits_by_q if r["abs"]]
    recall_any = (sum(1 for r in nonabs if r["correct_any"]) / len(nonabs)) if nonabs else None
    recall_all = (sum(1 for r in nonabs if r["correct_all"]) / len(nonabs)) if nonabs else None
    by_type_any: dict[str, list] = {}
    by_type_all: dict[str, list] = {}
    for q, r in zip([q for q in questions if not question_is_abs(q)], nonabs):
        t = q.get("question_type", "?")
        by_type_any.setdefault(t, []).append(1 if r["correct_any"] else 0)
        by_type_all.setdefault(t, []).append(1 if r["correct_all"] else 0)
    recall_any_by_type = {t: sum(v) / len(v) for t, v in sorted(by_type_any.items())}
    recall_all_by_type = {t: sum(v) / len(v) for t, v in sorted(by_type_all.items())}
    # F1 aggregates over questions that carry gold answer text.
    f1_by_type_vals: dict[str, list] = {}
    for q, r in zip([q for q in questions if not question_is_abs(q)], nonabs):
        if r["f1_max"] is not None:
            f1_by_type_vals.setdefault(q.get("question_type", "?"), []).append(r["f1_max"])
    f1_vals_all = [v for vs in f1_by_type_vals.values() for v in vs]
    f1_mean = (sum(f1_vals_all) / len(f1_vals_all)) if f1_vals_all else None
    f1_by_type = {t: sum(v) / len(v) for t, v in sorted(f1_by_type_vals.items())}
    # BLEU-1 aggregates over the same scored questions.
    b1_vals_all = [
        r["bleu1_max"]
        for q, r in zip([q for q in questions if not question_is_abs(q)], nonabs)
        if r["bleu1_max"] is not None
    ]
    b1_mean = (sum(b1_vals_all) / len(b1_vals_all)) if b1_vals_all else None

    # abstention proxy (retrieval-level, no LLM): tau from evidence-score tail.
    evidence_scores = [
        max((h["score"] for h in r["hits"] if h["key"] in set(q["answer_session_ids"])), default=None)
        for r, q in zip(nonabs, [q for q in questions if not question_is_abs(q)])
    ]
    positive = [s for s in evidence_scores if s is not None]
    tau = percentile(positive, ABSTENTION_TAU_PCTL) if positive else None
    abs_top1 = [r["hits"][0]["score"] if r["hits"] else None for r in absq]
    abstention = None
    if tau is not None and absq:
        abstained = sum(
            1 for s in abs_top1 if s is None or s < tau
        )
        false_alarm = sum(
            1 for r in nonabs if (not r["hits"]) or r["hits"][0]["score"] < tau
        )
        abstention = {
            "abs_questions": len(absq),
            "threshold_tau": tau,
            "correct": abstained,
            "value": abstained / len(absq),
            "false_alarm_nonabs": false_alarm,
            "false_alarm_rate": (false_alarm / len(nonabs)) if nonabs else None,
            "proxy_note": "retrieval-level proxy (no generated answer); QA-level abstention belongs to the LLM-judge report",
        }

    # token economy: whitespace words of retrieved payloads (proxy, no tokenizer).
    tokens = [sum(len(h["payload"].split()) for h in r["hits"]) for r in hits_by_q]
    token_pairs = [
        {"question_id": r["qid"], "correct_any": r["correct_any"], "tokens": t}
        for r, t in zip(hits_by_q, tokens)
    ]

    cal = None
    if len(calibration_pairs) >= 2:
        cal = calibration_report(calibration_pairs)

    ingest_report = {
        "docs": n_docs,
        "seconds": round(ingest_s, 3),
        "qps": round(n_docs / ingest_s, 1) if ingest_s else None,
        "p50_ms": round(statistics.median(ingest_latencies_ms), 4) if ingest_latencies_ms else None,
        "p99_ms": round(percentile(ingest_latencies_ms, 0.99), 4) if ingest_latencies_ms else None,
    }
    if ingest_once:  # only the shared-namespace path adds keys (default report unchanged)
        ingest_report["ingest_once"] = True
        ingest_report["reused_docs"] = n_reused
        ingest_report["sid_text_conflicts"] = n_conflicts
        ingest_report["canary_docs"] = canary_docs
        ingest_report["isolation_note"] = (
            "key-membership isolation is vacuous when every question carries the whole "
            "haystack; the namespace canary covers cross-namespace leaks only"
        )

    return {
        "meta": {
            "dataset": "longmemeval-schema",
            "questions": len(questions),
            "nonabs": len(nonabs),
            "abs": len(absq),
            "top_k": top_k,
            "namespace_prefix": namespace_prefix,
            # Cost (HELM/Mem0-style): the harness path makes zero LLM calls;
            # time cost is ingest QPS + query latencies. Runners with LLM
            # extraction (mem0 native, Zep) report their own counts when measured.
            "llm_calls": 0,
            "est_cost_usd": 0.0,
        },
        "ingest": ingest_report,
        "search": {
            "queries": len(query_latencies_ms),
            "p50_ms": round(statistics.median(query_latencies_ms), 4) if query_latencies_ms else None,
            "p95_ms": round(percentile(query_latencies_ms, 0.95), 4) if query_latencies_ms else None,
            "p99_ms": round(percentile(query_latencies_ms, 0.99), 4) if query_latencies_ms else None,
            "latencies_ms": [round(x, 4) for x in query_latencies_ms],
        },
        "recall_at_k": {
            "k": top_k,
            "all": recall_all,
            "any": recall_any,
            "all_by_type": recall_all_by_type,
            "any_by_type": recall_any_by_type,
        },
        "answer_f1": {
            "k": top_k,
            "mean_max": f1_mean,
            "by_type": f1_by_type,
            "n_scored": len(f1_vals_all),
            "note": "lexical word-overlap vs gold answer text (LoCoMo-style secondary, retrieval-level: short gold vs long session payloads reads near-zero even at recall 1.0 — do not read as answer quality); QA correctness stays with the manual LLM-judge report",
        },
        "answer_bleu1": {
            "k": top_k,
            "mean_max": b1_mean,
            "n_scored": len(b1_vals_all),
            "note": "clipped unigram precision + brevity penalty (Mem0/LoCoMo standard); same retrieval-level caveat as answer_f1",
        },
        "write_quality": {
            "checked": wq_checked,
            "recovered_top1": wq_recovered,
            "value": (wq_recovered / wq_checked) if wq_checked else None,
            "chunked_not_checked": wq_chunked,
            "chunked_fallback_ok": wq_chunked_ok,
        },
        "abstention": abstention,
        "token_economy": {
            "tokens_p50": round(statistics.median(tokens), 1) if tokens else None,
            "tokens_p99": round(percentile(tokens, 0.99), 1) if tokens else None,
            "tokens_total": sum(tokens),
            "pairs": token_pairs,
            "proxy_note": "whitespace word count (no tokenizer)",
        },
        "isolation": {"checks": isolation_checks, "violations": isolation_violations},
        "calibration": cal,
        "calibration_pairs": calibration_pairs,
        "per_question": [
            {
                "question_id": r["qid"],
                "abs": r["abs"],
                "correct_any": r["correct_any"],
                "correct_all": r["correct_all"],
                "f1_max": r["f1_max"],
                "bleu1_max": r["bleu1_max"],
                "top_keys": [h["key"] for h in r["hits"]],
                "top_scores": [h["score"] for h in r["hits"]],
            }
            for r in hits_by_q
        ],
    }


# ---------------------------------------- MEMG-23: opt-in experience & forgetting
def compute_experience_gain(round_metrics: list[dict]) -> dict:
    """Compute test-time learning gain and token economy across rounds (pure).

    Inspired by STATE-Bench / MemoryAgentBench (external datasets are NOT
    bundled in this repo; callers supply per-round measurements). Each item in
    ``round_metrics`` accepts:
      - ``round`` (optional int; defaults to 1-based position)
      - ``accuracy`` (float in [0, 1] or None)
      - ``tokens`` (int/float, default 0; whitespace word-count proxy)
      - ``est_cost_usd`` (optional float, default 0.0)

    ``cost_per_accuracy_point`` is marginal ``delta_tokens / delta_accuracy``
    when ``delta_accuracy > 0`` (negative means net token savings per gained
    unit of accuracy). It is ``None`` when there is no positive gain or when
    accuracy is missing in round 1 or round N.
    """
    if not round_metrics:
        return {
            "rounds": 0,
            "accuracy_round_1": None,
            "accuracy_round_n": None,
            "delta_accuracy": None,
            "tokens_round_1": None,
            "tokens_round_n": None,
            "delta_tokens": None,
            "tokens_total": 0,
            "cost_per_accuracy_point": None,
            "economy_pairs": [],
            "by_round": [],
            "note": (
                "STATE-Bench/MemoryAgentBench test-time learning proxy "
                "(no external dataset bundled; caller supplies round metrics)"
            ),
        }

    r1 = round_metrics[0]
    rn = round_metrics[-1]
    acc1 = r1.get("accuracy")
    accn = rn.get("accuracy")
    tok1 = int(r1.get("tokens", 0))
    tokn = int(rn.get("tokens", 0))
    delta_acc = (accn - acc1) if (acc1 is not None and accn is not None) else None
    delta_tokens = tokn - tok1
    tokens_total = sum(int(r.get("tokens", 0)) for r in round_metrics)
    cost_per_point = (
        (delta_tokens / delta_acc)
        if (delta_acc is not None and delta_acc > 0)
        else None
    )

    economy_pairs: list[dict] = []
    by_round: list[dict] = []
    for idx, r in enumerate(round_metrics, start=1):
        round_num = r.get("round", idx)
        acc = r.get("accuracy")
        tok = int(r.get("tokens", 0))
        cost_usd = float(r.get("est_cost_usd", 0.0))
        tokens_per_acc = (tok / acc) if (acc is not None and acc > 0) else None
        delta_vs_r1 = (acc - acc1) if (acc is not None and acc1 is not None) else None
        economy_pairs.append(
            {
                "round": round_num,
                "accuracy": acc,
                "tokens": tok,
                "tokens_per_accuracy": tokens_per_acc,
                "est_cost_usd": cost_usd,
            }
        )
        by_round.append(
            {
                "round": round_num,
                "accuracy": acc,
                "tokens": tok,
                "est_cost_usd": cost_usd,
                "delta_vs_round_1": delta_vs_r1,
            }
        )

    return {
        "rounds": len(round_metrics),
        "accuracy_round_1": acc1,
        "accuracy_round_n": accn,
        "delta_accuracy": delta_acc,
        "tokens_round_1": tok1,
        "tokens_round_n": tokn,
        "delta_tokens": delta_tokens,
        "tokens_total": tokens_total,
        "cost_per_accuracy_point": cost_per_point,
        "economy_pairs": economy_pairs,
        "by_round": by_round,
        "note": (
            "STATE-Bench/MemoryAgentBench test-time learning proxy "
            "(no external dataset bundled; tokens use whitespace word-count proxy)"
        ),
    }


def compute_selective_forgetting(
    retained_ids,
    forgotten_ids,
    recovered_ids,
) -> dict:
    """Compute retrieval-level selective forgetting metrics (pure).

    Follows the MemoryAgentBench / GDPR Art. 17 framing:
      - ``forget_recall = |forgotten ∩ ¬recovered| / |forgotten|``
        (``None`` if ``forgotten_ids`` is empty)
      - ``retention_rate = |retained ∩ recovered| / |retained|``
        (``None`` if ``retained_ids`` is empty)
    """
    retained = set(retained_ids)
    forgotten = set(forgotten_ids)
    recovered = set(recovered_ids)

    leaked = forgotten & recovered
    removed = forgotten - recovered
    kept = retained & recovered
    overlap = retained & forgotten

    forget_recall = (len(removed) / len(forgotten)) if forgotten else None
    retention_rate = (len(kept) / len(retained)) if retained else None

    return {
        "retained_total": len(retained),
        "retained_recovered": len(kept),
        "forgotten_total": len(forgotten),
        "forgotten_removed": len(removed),
        "forgotten_leaked": len(leaked),
        "forget_recall": forget_recall,
        "retention_rate": retention_rate,
        "input_overlap_count": len(overlap),
        "leaked_ids": sorted(leaked, key=str),
        "note": (
            "MemoryAgentBench / GDPR Art. 17 selective-forgetting proxy "
            "(retrieval-level only; does not certify erasure in weights or external backups)"
        ),
    }


def run_experience_eval(
    store,
    rounds: list[list[dict]],
    top_k: int = TOP_K,
    namespace_prefix: str = "exp",
    forget_ids: list[str] | set[str] | None = None,
    retained_ids: list[str] | set[str] | None = None,
) -> dict:
    """Opt-in multi-round experience & selective-forgetting protocol (MEMG-23).

    Separate from ``run_harness`` so the default VER-08 path and all existing
    consumers (``eval_beam.py``, ``adapters.py``, ``head_to_head.py``) remain
    byte-for-byte unchanged.

    Sessions are accumulated across rounds in a single shared namespace
    (``namespace_prefix``); each ``(namespace, session_id)`` is put once.
    After each round, non-``_abs`` questions in that round are evaluated via
    ``store.search`` for ``recall_any`` (primary ``accuracy``), ``recall_all``,
    and whitespace token-economy proxy.

    If ``forget_ids`` or ``retained_ids`` is supplied, the store is probed for
    optional ``forget(ns, key)`` or ``delete(ns, key)``. ``VantaStore`` does
    not currently expose ``forget``; when absent, ``forget_supported`` is
    ``False`` and ``selective_forgetting`` is ``None`` (never simulated).
    """
    seen_sids: set[str] = set()
    round_metrics: list[dict] = []

    for round_idx, questions in enumerate(rounds, start=1):
        new_docs = 0
        reused_docs = 0
        for q in questions:
            ids = list(q.get("haystack_session_ids", []))
            sessions = list(q.get("haystack_sessions", []))
            for sid, sess in zip(ids, sessions):
                if sid in seen_sids:
                    reused_docs += 1
                    continue
                seen_sids.add(sid)
                store.put(namespace_prefix, sid, f"Session {sid}:\n{session_text(sess)}")
                new_docs += 1

        any_hits: list[int] = []
        all_hits: list[int] = []
        round_tokens = 0
        for q in questions:
            hits = store.search(namespace_prefix, q["question"], top_k)
            round_tokens += sum(len(h.get("payload", "").split()) for h in hits)
            if question_is_abs(q):
                continue
            gold = set(q.get("answer_session_ids", []))
            top_keys = {h["key"] for h in hits}
            any_hits.append(1 if (gold & top_keys) else 0)
            all_hits.append(1 if (bool(gold) and gold.issubset(top_keys)) else 0)

        acc_any = (sum(any_hits) / len(any_hits)) if any_hits else None
        acc_all = (sum(all_hits) / len(all_hits)) if all_hits else None
        round_metrics.append(
            {
                "round": round_idx,
                "questions": len(questions),
                "nonabs": len(any_hits),
                "new_docs": new_docs,
                "reused_docs": reused_docs,
                "accuracy": acc_any,
                "recall_any": acc_any,
                "recall_all": acc_all,
                "tokens": round_tokens,
                "est_cost_usd": 0.0,
            }
        )

    experience = compute_experience_gain(round_metrics)

    forget_supported: bool | None = None
    selective: dict | None = None
    forget_note: str | None = None
    if forget_ids is not None or retained_ids is not None:
        forget_set = set(forget_ids or ())
        retained_set = set(retained_ids or ())
        forget_fn = getattr(store, "forget", None)
        if not callable(forget_fn):
            forget_fn = getattr(store, "delete", None)
        if not callable(forget_fn):
            forget_supported = False
            forget_note = (
                "store does not expose forget/delete; selective forgetting not executed"
            )
        else:
            forget_supported = True
            for fid in sorted(forget_set, key=str):
                forget_fn(namespace_prefix, fid)
            probe_ids = forget_set | retained_set
            recovered_ids: set = set()
            for target_id in sorted(probe_ids, key=str):
                hits = store.search(namespace_prefix, str(target_id), top_k)
                for h in hits:
                    if h["key"] in probe_ids:
                        recovered_ids.add(h["key"])
            selective = compute_selective_forgetting(retained_set, forget_set, recovered_ids)

    return {
        "meta": {
            "protocol": "memg-23-experience-eval",
            "namespace_prefix": namespace_prefix,
            "top_k": top_k,
            "rounds": len(rounds),
            "llm_calls": 0,
            "est_cost_usd": 0.0,
            "dataset_note": (
                "STATE-Bench / MemoryAgentBench external datasets are not bundled; "
                "metrics are deterministic retrieval-level proxies"
            ),
        },
        "rounds": round_metrics,
        "experience_gain": experience,
        "forget_supported": forget_supported,
        "forget_note": forget_note,
        "selective_forgetting": selective,
    }


# ------------------------------------------------------------------ self-test
class FakeStore:
    """Deterministic store for --self-test (no vantadb, no network)."""

    def __init__(self) -> None:
        self.docs: dict[tuple, str] = {}

    def put(self, ns: str, key: str, text: str) -> None:
        self.docs[(ns, key)] = text

    def get(self, ns: str, key: str) -> dict | None:
        text = self.docs.get((ns, key))
        return None if text is None else {"payload": text, "namespace": ns, "confidence": 1.0, "source": "db"}

    def search(self, ns: str, query: str, top_k: int) -> list[dict]:
        out = []
        for (dns, key), text in self.docs.items():
            if dns != ns:
                continue
            # Realistic-enough fake: a hit needs the query in the payload text
            # or to be an exact key lookup — NOT the payload's own "Session
            # <key>:" prefix (which would match every doc against any query).
            if query in text or query == key:
                out.append(
                    {
                        "key": key,
                        "score": 1.0 + text.count(query) * 0.1,
                        "confidence": 1.0,
                        "namespace": dns,
                        "payload": text,
                    }
                )
        out.sort(key=lambda h: -h["score"])
        return out[:top_k]


def _selftest() -> int:
    questions = [
        {
            "question_id": "q1",
            "question_type": "single-session-user",
            "question": "gold-one",
            "answer": "gold-one evidence",
            "answer_session_ids": ["s1"],
            "haystack_session_ids": ["s1", "s2"],
            "haystack_sessions": [
                [{"role": "user", "content": "gold-one evidence"}],
                [{"role": "user", "content": "distractor"}],
            ],
        },
        {
            "question_id": "q3",
            "question_type": "multi-session",
            "question": "gold-one",
            "answer_session_ids": ["s1b", "s2b"],
            "haystack_session_ids": ["s1b", "s2b"],
            "haystack_sessions": [
                [{"role": "user", "content": "gold-one evidence v2"}],
                [{"role": "user", "content": "unrelated filler"}],
            ],
        },
        {
            "question_id": "q2_abs",
            "question_type": "single-session-user",
            "question": "no-such-event",
            "answer_session_ids": [],
            "haystack_session_ids": ["s3"],
            "haystack_sessions": [[{"role": "user", "content": "filler"}]],
        },
    ]
    rep = run_harness(FakeStore(), questions, top_k=2, namespace_prefix="st")
    assert rep["ingest"]["docs"] == 5, rep["ingest"]
    # q1 retrieves its single evidence session; q3 retrieves only 1 of its 2
    # gold sessions -> any = 1.0 but all = 0.5 (the two forms must separate).
    assert rep["recall_at_k"]["any"] == 1.0, rep["recall_at_k"]
    assert rep["recall_at_k"]["all"] == 0.5, rep["recall_at_k"]
    q3row = next(p for p in rep["per_question"] if p["question_id"] == "q3")
    assert q3row["correct_any"] is True and q3row["correct_all"] is False, q3row
    assert rep["write_quality"]["value"] == 1.0, rep["write_quality"]
    assert rep["isolation"]["violations"] == 0, rep["isolation"]
    assert rep["token_economy"]["tokens_total"] > 0
    assert rep["calibration"] is not None and rep["calibration"]["pairs"] == 2, rep["calibration"]
    assert rep["abstention"] is not None, rep["abstention"]
    # percentile = nearest-rank (p*n integer -> element p*n, 1-based).
    assert percentile([1, 2, 3, 4], 0.5) == 2, percentile([1, 2, 3, 4], 0.5)
    assert len(rep["search"]["latencies_ms"]) == 3, rep["search"]
    # negative probe: evidence missing -> both recall forms are 0 + isolation clean
    bad = [dict(questions[0], answer_session_ids=["nope"])]
    rep2 = run_harness(FakeStore(), bad, top_k=2)
    assert rep2["recall_at_k"]["any"] == 0.0, rep2["recall_at_k"]
    assert rep2["recall_at_k"]["all"] == 0.0, rep2["recall_at_k"]

    # ingest_once (BEAM): N questions sharing one haystack ingest it ONCE.
    puts: list = []

    class _CountingStore(FakeStore):
        def put(self, ns, key, text):
            puts.append((ns, key))
            super().put(ns, key, text)

    shared = [dict(questions[0], question_id=f"shared{i}") for i in range(3)]
    rep_once = run_harness(_CountingStore(), shared, top_k=2, ingest_once=True)
    doc_puts = [p for p in puts if p[0] != "eval/canary"]
    assert len(doc_puts) == 2, puts  # 2 unique sessions, not 3 questions x 2
    assert ("eval/canary", "canary") in puts  # isolation canary: the check is not vacuous
    assert rep_once["ingest"]["docs"] == 2 and rep_once["ingest"]["reused_docs"] == 4, rep_once["ingest"]
    puts.clear()
    rep_default = run_harness(_CountingStore(), shared, top_k=2)
    assert len(puts) == 6, puts  # default path unchanged: one namespace per question
    assert "reused_docs" not in rep_default["ingest"], rep_default["ingest"]

    # The ingest metrics keep their meaning: text serialization stays INSIDE
    # the timed put (HEAD semantics) and runs once per unique session with
    # ingest_once (not once per question).
    import time as _time

    calls: list = []
    real_session_text = session_text

    def _slow_session_text(sess):
        calls.append(1)
        _time.sleep(0.02)
        return real_session_text(sess)

    try:
        globals()["session_text"] = _slow_session_text
        slow_default = run_harness(FakeStore(), [questions[0]], top_k=2, measure_write_quality=False)
        assert slow_default["ingest"]["p50_ms"] >= 15, slow_default["ingest"]
        calls.clear()
        slow_once = run_harness(
            FakeStore(), shared, top_k=2, measure_write_quality=False, ingest_once=True
        )
        assert len(calls) == 2, calls  # 2 unique sessions, not 3 questions x 2
        assert slow_once["ingest"]["docs"] == 2, slow_once["ingest"]
    finally:
        globals()["session_text"] = real_session_text
    assert abs(f1_overlap("a b c", "a b d") - 2 / 3) < 1e-9, f1_overlap("a b c", "a b d")
    assert f1_overlap("", "x") == 0.0 and f1_overlap("x", "") == 0.0
    assert abs(bleu1("a b c", "a b d") - 2 / 3) < 1e-9, bleu1("a b c", "a b d")
    import math as _m
    assert abs(bleu1("a b", "a") - _m.exp(-1)) < 1e-9, bleu1("a b", "a")
    assert bleu1("", "x") == 0.0 and bleu1("x", "") == 0.0
    q1row = next(p for p in rep["per_question"] if p["question_id"] == "q1")
    assert q1row["f1_max"] is not None and q1row["f1_max"] > 0.5, q1row
    assert q1row["bleu1_max"] is not None and q1row["bleu1_max"] > 0.3, q1row
    assert rep["answer_f1"]["n_scored"] == 1, rep["answer_f1"]
    assert rep["answer_bleu1"]["n_scored"] == 1, rep["answer_bleu1"]

    # EVAL-02: verify deterministic split and SHA-256 calculation
    q500 = [{"question_id": f"q_{i:04d}", "answer_session_ids": ["s1"]} for i in range(500)]
    cal, hold = split_longmemeval_calibration_holdout(q500)
    assert len(cal) == 100, f"expected 100 calibration questions, got {len(cal)}"
    assert len(hold) == 400, f"expected 400 holdout questions, got {len(hold)}"
    h_cal = compute_split_ids_sha256(cal)
    h_hold = compute_split_ids_sha256(hold)
    assert len(h_cal) == 64 and len(h_hold) == 64
    cal2, hold2 = split_longmemeval_calibration_holdout(q500)
    assert compute_split_ids_sha256(cal2) == h_cal
    assert compute_split_ids_sha256(hold2) == h_hold

    # summary artifact: deterministic cells only, merged into one file
    import tempfile
    tmp = tempfile.mkdtemp(prefix="mh_summary_")
    try:
        sp = pathlib.Path(tmp) / "summary.json"
        k = rep["recall_at_k"]["k"]
        cells = summary_cells(rep, "fastembed test")
        assert cells[f"recall_all@{k}"] == 0.5 and cells[f"recall_any@{k}"] == 1.0, cells
        blob = json.dumps(cells)
        assert "p50" not in blob and "latencies" not in blob, blob
        write_summary(sp, "longmemeval", "python x.py", {"os": "TestOS"}, cells)
        write_summary(sp, "other", "python y.py", {"os": "TestOS"}, {"x": 1})
        merged = json.loads(sp.read_text(encoding="utf-8"))
        assert set(merged["celdas"]) == {"longmemeval", "other"}, merged
        assert merged["commit"] != "unknown", merged
    finally:
        import shutil
        shutil.rmtree(tmp, ignore_errors=True)
    abs_out = os.path.abspath(os.path.join("nested", "out.json"))
    old_argv = sys.argv
    sys.argv = ["evals/x.py", "--data", abs_out, "--top-k", "5"]
    try:
        cmd = _command_line()
    finally:
        sys.argv = old_argv
    assert abs_out not in cmd and "out.json" in cmd, cmd

    # MEMG-23: default run_harness report remains intact (no opt-in keys)
    assert "experience_gain" not in rep_default, rep_default.keys()
    assert "selective_forgetting" not in rep_default, rep_default.keys()

    # MEMG-23: pure helper compute_experience_gain (empty, +, 0, -, token-saving, None)
    eg_empty = compute_experience_gain([])
    assert eg_empty["rounds"] == 0 and eg_empty["delta_accuracy"] is None
    assert eg_empty["cost_per_accuracy_point"] is None and eg_empty["economy_pairs"] == []

    eg_pos = compute_experience_gain([
        {"round": 1, "accuracy": 0.25, "tokens": 100},
        {"round": 2, "accuracy": 0.75, "tokens": 150},
    ])
    assert abs(eg_pos["delta_accuracy"] - 0.5) < 1e-9, eg_pos
    assert eg_pos["delta_tokens"] == 50 and eg_pos["tokens_total"] == 250, eg_pos
    assert abs(eg_pos["cost_per_accuracy_point"] - 100.0) < 1e-9, eg_pos
    assert len(eg_pos["economy_pairs"]) == 2 and eg_pos["economy_pairs"][1]["tokens_per_accuracy"] == 200.0

    eg_zero = compute_experience_gain([
        {"accuracy": 0.5, "tokens": 100},
        {"accuracy": 0.5, "tokens": 120},
    ])
    assert eg_zero["delta_accuracy"] == 0.0 and eg_zero["cost_per_accuracy_point"] is None, eg_zero

    eg_neg = compute_experience_gain([
        {"accuracy": 0.8, "tokens": 100},
        {"accuracy": 0.4, "tokens": 110},
    ])
    assert abs(eg_neg["delta_accuracy"] - (-0.4)) < 1e-9 and eg_neg["cost_per_accuracy_point"] is None, eg_neg

    eg_save = compute_experience_gain([
        {"accuracy": 0.4, "tokens": 200},
        {"accuracy": 0.9, "tokens": 150},
    ])
    assert abs(eg_save["delta_accuracy"] - 0.5) < 1e-9, eg_save
    assert eg_save["delta_tokens"] == -50 and abs(eg_save["cost_per_accuracy_point"] - (-100.0)) < 1e-9, eg_save

    eg_none = compute_experience_gain([
        {"accuracy": None, "tokens": 50},
        {"accuracy": 0.6, "tokens": 60},
    ])
    assert eg_none["delta_accuracy"] is None and eg_none["cost_per_accuracy_point"] is None, eg_none

    # MEMG-23: pure helper compute_selective_forgetting (total, partial, zero, empties, overlap)
    sf_total = compute_selective_forgetting(["a", "b"], ["c", "d"], ["a", "b"])
    assert sf_total["forget_recall"] == 1.0 and sf_total["retention_rate"] == 1.0 and sf_total["forgotten_leaked"] == 0

    sf_part = compute_selective_forgetting(["a", "b"], ["c", "d"], ["a", "c"])
    assert sf_part["forget_recall"] == 0.5 and sf_part["retention_rate"] == 0.5 and sf_part["leaked_ids"] == ["c"]

    sf_zero = compute_selective_forgetting(["a"], ["c", "d"], ["a", "c", "d"])
    assert sf_zero["forget_recall"] == 0.0 and sf_zero["retention_rate"] == 1.0 and sf_zero["forgotten_leaked"] == 2

    sf_no_f = compute_selective_forgetting(["a"], [], ["a"])
    assert sf_no_f["forget_recall"] is None and sf_no_f["retention_rate"] == 1.0

    sf_no_r = compute_selective_forgetting([], ["c"], [])
    assert sf_no_r["forget_recall"] == 1.0 and sf_no_r["retention_rate"] is None

    sf_both_empty = compute_selective_forgetting([], [], [])
    assert sf_both_empty["forget_recall"] is None and sf_both_empty["retention_rate"] is None

    sf_overlap = compute_selective_forgetting(["a", "b"], ["b", "c"], ["a", "b"])
    assert sf_overlap["input_overlap_count"] == 1, sf_overlap

    # MEMG-23: opt-in run_experience_eval (multi-round accumulation + optional forget)
    exp_rounds = [
        [
            {
                "question_id": "exp_q1",
                "question": "exp-gold",
                "answer_session_ids": ["s_exp_gold"],
                "haystack_session_ids": ["s_exp_fill"],
                "haystack_sessions": [[{"role": "user", "content": "distractor filler"}]],
            }
        ],
        [
            {
                "question_id": "exp_q1_r2",
                "question": "exp-gold",
                "answer_session_ids": ["s_exp_gold"],
                "haystack_session_ids": ["s_exp_fill", "s_exp_gold"],
                "haystack_sessions": [
                    [{"role": "user", "content": "distractor filler"}],
                    [{"role": "user", "content": "exp-gold lesson learned"}],
                ],
            }
        ],
    ]
    exp_no_forget = run_experience_eval(
        FakeStore(),
        exp_rounds,
        top_k=2,
        namespace_prefix="exp_st",
        forget_ids=["s_exp_fill"],
        retained_ids=["s_exp_gold"],
    )
    assert exp_no_forget["experience_gain"]["accuracy_round_1"] == 0.0, exp_no_forget
    assert exp_no_forget["experience_gain"]["accuracy_round_n"] == 1.0, exp_no_forget
    assert exp_no_forget["experience_gain"]["delta_accuracy"] == 1.0, exp_no_forget
    assert exp_no_forget["rounds"][1]["reused_docs"] == 1, exp_no_forget
    assert exp_no_forget["forget_supported"] is False and exp_no_forget["selective_forgetting"] is None

    class _ForgettableFakeStore(FakeStore):
        def forget(self, ns: str, key: str) -> None:
            self.docs.pop((ns, key), None)

    exp_forget = run_experience_eval(
        _ForgettableFakeStore(),
        exp_rounds,
        top_k=2,
        namespace_prefix="exp_st_f",
        forget_ids=["s_exp_fill"],
        retained_ids=["s_exp_gold"],
    )
    assert exp_forget["forget_supported"] is True, exp_forget
    assert exp_forget["selective_forgetting"]["forget_recall"] == 1.0, exp_forget
    assert exp_forget["selective_forgetting"]["retention_rate"] == 1.0, exp_forget

    print("memory_harness selftest: OK (EVAL-02 + summary + MEMG-23 verified)")
    return 0


# ---------------------------------------------------- versioned summary artifact
# ponytail: ~35 lines duplicated from benchmarks/beir_recall_bench.py §7 (both
# scripts are standalone by design, no cross-dir imports); keep the two copies
# in sync. Ceiling: extract to a shared module if a third consumer appears.
def summary_cells(report: dict, embedder: str) -> dict:
    """Deterministic cells only: recall (all/any), write-quality, isolation, digests.

    Latencies, ingest QPS and token counts stay in the full report under
    metricas/ (gitignored) — they vary run-to-run or are proxies.
    """
    meta, rec, wq = report["meta"], report["recall_at_k"], report["write_quality"]
    k = rec["k"]
    return {
        "dataset": {
            "label": meta.get("label"),
            "data_sha256": meta.get("data_sha256"),
            "split_mode": meta.get("split_mode"),
            "split_ids_sha256": meta.get("split_ids_sha256"),
            "questions": meta["questions"],
            "nonabs": meta["nonabs"],
            "abs": meta["abs"],
        },
        "config": {
            "top_k": k,
            "backend": meta.get("backend"),
            "vantadb_version": meta.get("vantadb_version"),
            "embedder": embedder,
        },
        f"recall_all@{k}": rec["all"],
        f"recall_any@{k}": rec["any"],
        "write_quality": wq["value"],
        "isolation_violations": report["isolation"]["violations"],
    }


def _command_line() -> str:
    """The exact invocation, with every absolute path redacted to its basename.

    The artifact must never carry host paths: the script path and any absolute
    argument (e.g. --data) are reduced. Dataset identity is covered by the
    sha256 cells, not by a path.
    """
    script = sys.argv[0].replace(os.sep, "/")
    if os.path.isabs(script):
        try:
            script = os.path.relpath(script).replace(os.sep, "/")
        except ValueError:  # different drive on Windows
            script = os.path.basename(script)
    args = [os.path.basename(a) if os.path.isabs(a) else a for a in sys.argv[1:]]
    return " ".join(["python", script, *args])


def _git_commit() -> str:
    import subprocess
    try:
        out = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, timeout=5)
        return out.stdout.strip() or "unknown"
    except (OSError, subprocess.SubprocessError):
        return "unknown"


def write_summary(path, bench_id: str, command: str, machine: dict, cells: dict) -> None:
    """Merge this bench's deterministic cells into the versioned summary artifact.

    One file carries several benches: the entry for `bench_id` is replaced and
    the other entries are preserved (longmemeval and beir write the same JSON).
    `machine` fields are unioned across runs of the same host.
    """
    path = pathlib.Path(path)
    data = json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}
    data["schema"] = 1
    data["fecha"] = time.strftime("%Y-%m-%d")
    data.setdefault("maquina", {}).update(machine)
    data["commit"] = _git_commit()
    data.setdefault("comandos", {})[bench_id] = command
    data.setdefault("celdas", {})[bench_id] = cells
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2), encoding="utf-8")
    print(f"\nSummary: {path}", file=sys.stderr)


# ---------------------------------------------------------------------- main
def _load_questions(path: pathlib.Path) -> list[dict]:
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, list) or not data:
        raise SystemExit(f"unexpected dataset shape in {path} (expected a JSON array of questions)")
    return data


def _markdown(report: dict) -> str:
    m, s, r, wq = report["meta"], report["search"], report["recall_at_k"], report["write_quality"]
    cal = report.get("calibration")
    f1 = report.get("answer_f1") or {}
    b1 = report.get("answer_bleu1") or {}

    def fmt(v) -> str:
        return f"{v:.4f}" if v is not None else "n/a"

    lines = [
        "| label | questions | top_k | recall_all@k | recall_any@k | f1_answer | bleu1 | write-quality | q p50 (ms) | q p99 (ms) | ingest QPS | ECE before → after |",
        "|---|---|---|---|---|---|---|---|---|---|---|---|",
        "| {label} | {n} ({non} non-abs + {ab} abs) | {k} | {rall} | {rany} | {f1} | {b1} | {wq} | {p50} | {p99} | {qps} | {ece} |".format(
            label=report["meta"].get("label", "?"),
            n=m["questions"],
            non=m["nonabs"],
            ab=m["abs"],
            k=r["k"],
            rall=fmt(r["all"]),
            rany=fmt(r["any"]),
            f1=fmt(f1.get("mean_max")),
            b1=fmt(b1.get("mean_max")),
            wq=fmt(wq["value"]),
            p50=s["p50_ms"],
            p99=s["p99_ms"],
            qps=report["ingest"]["qps"],
            ece=(
                f"{cal['ece_before']:.4f} → {cal['ece_after']:.4f} (T={cal['temperature']:.2f})"
                if cal
                else "n/a"
            ),
        ),
    ]
    return "\n".join(lines)


def main() -> int:
    ap = argparse.ArgumentParser(description="VER-08 memory harness (LongMemEval schema) against vantadb.")
    ap.add_argument("--data", default=str(DEFAULT_DATA), help="LongMemEval-schema JSON (subset or full split)")
    ap.add_argument("--limit", type=int, default=0, help="max questions to run (0 = all)")
    ap.add_argument("--only", choices=["all", "nonabs", "abs"], default="all", help="question filter")
    ap.add_argument("--top-k", type=int, default=TOP_K)
    ap.add_argument("--namespace-prefix", default="eval")
    ap.add_argument("--backend", default="memory", help="vantadb backend (memory default)")
    ap.add_argument("--label", default="", help="label recorded in the report (e.g. subset-5q)")
    ap.add_argument("--output", default=str(DEFAULT_OUTPUT))
    ap.add_argument("--summary-out", default=None,
                    help="Versioned summary artifact (deterministic cells only; merged into an existing JSON)")
    ap.add_argument("--no-write-quality", action="store_true", help="skip the per-record self-recovery sweep")
    ap.add_argument(
        "--split",
        choices=["all", "calibration", "holdout"],
        default="all",
        help="EVAL-02 partition mode: all (default), calibration (100q / 20 pct), or holdout (400q / 80 pct)",
    )
    ap.add_argument("--self-test", action="store_true", help="offline self-checks (no vantadb)")
    ap.add_argument(
        "--strict-embeddings",
        action="store_true",
        help="Falla si fastembed (BAAI/bge-small-en-v1.5) no está disponible en vez de degradar a BM25.",
    )
    args = ap.parse_args()

    if args.self_test:
        return _selftest()

    if args.strict_embeddings and not has_fastembed():
        raise SystemExit(
            "[memory_harness] ERROR: --strict-embeddings activado pero fastembed "
            f"({EMBED_MODEL}) no está disponible: un ablation denso degradaría a BM25 "
            "y reportaría un número igual."
        )

    data_path = pathlib.Path(args.data)
    questions = _load_questions(data_path)
    if args.split != "all":
        cal_split, hold_split = split_longmemeval_calibration_holdout(questions)
        if args.split == "calibration":
            questions = cal_split
        elif args.split == "holdout":
            questions = hold_split
    if args.only == "nonabs":
        questions = [q for q in questions if not question_is_abs(q)]
    elif args.only == "abs":
        questions = [q for q in questions if question_is_abs(q)]
    if args.limit:
        questions = questions[: args.limit]
    if not questions:
        raise SystemExit(f"no questions selected from {data_path} (filter={args.only}, limit={args.limit}, split={args.split})")

    store = VantaStore(backend=args.backend)
    started = time.strftime("%Y-%m-%dT%H:%M:%S%z")
    report = run_harness(
        store,
        questions,
        top_k=args.top_k,
        namespace_prefix=args.namespace_prefix,
        measure_write_quality=not args.no_write_quality,
    )
    store.close()

    split_ids_sha = compute_split_ids_sha256(questions)
    report["meta"].update(
        {
            "label": args.label or f"{data_path.stem}-{len(questions)}q",
            "data_file": str(data_path),
            "data_sha256": sha256_file(data_path),
            "split_mode": args.split,
            "split_question_count": len(questions),
            "split_ids_sha256": split_ids_sha,
            "backend": store.name,
            "vantadb_version": store.version,
            "started_at": started,
        }
    )
    report["split_mode"] = args.split
    report["split_question_count"] = len(questions)
    report["split_ids_sha256"] = split_ids_sha
    report["hardware"] = {
        "os": platform.platform(),
        "cpu": platform.processor() or platform.machine(),
        "cpu_count": {"logical": os.cpu_count()},
        "ram_gb": _total_ram_gb(),
        "python": platform.python_version(),
    }

    out = pathlib.Path(args.output)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(_markdown(report))
    print(f"\nJSON: {out}", file=sys.stderr)

    if args.summary_out:
        embedder = (
            f"fastembed {EMBED_MODEL} ({EMBED_DIMS}d)" if has_fastembed() else "none (text-only BM25)"
        )
        machine = dict(report["hardware"])
        machine["embedder"] = embedder
        machine["vantadb_version"] = store.version
        write_summary(
            args.summary_out,
            "longmemeval",
            _command_line(),
            machine,
            summary_cells(report, embedder),
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
