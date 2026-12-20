#!/usr/bin/env python3
"""evals/eval_beam.py — BEAM runner (opt-in) over the VER-08 memory harness.

BEAM ("Beyond a Million Tokens", ICLR 2026, arXiv 2510.27246) is an external
dataset of long conversations with probing questions over 10 memory abilities:
100 conversations across 128K / 500K / 1M / 10M tokens (~2000 questions).

What this runner does
---------------------
  * Parses the on-disk BEAM format:
      - chat.json: batches `{batch_number, time_anchor, turns: [[msg, ...]]}`
        (10M ships `[{"plan-N": [batches]}]`); each message carries
        `role`, `content`, `id`, `index`, `question_type`.
      - probing_questions.json: `{question_type: [question, ...]}` (the HF
        field is a STRING: parsed with `ast.literal_eval`, never `eval`).
  * Converts every probing question to the LongMemEval schema `run_harness`
    expects. Retrieval unit = one TURN (a turn's messages flattened); gold
    support = `source_chat_ids` (message ids: a list, nested lists, or a
    dict-of-lists) mapped to the turns that contain them. Questions without
    gold support are counted and DECLARED (`recall_all` is not computable for
    them) — never scored 0; the same applies when |gold| > k (impossible to be
    "all" in top-k). `abstention` questions carry no gold by design and get the
    `_abs` suffix so the harness abstention proxy applies.
  * INGESTS THE CONVERSATION ONCE per conversation (`ingest_once=True`): the
    O(n^2) trap is re-ingesting the same haystack for every probing question
    (20 in chats/1M/1). With one shared namespace the store work is O(turns);
    the dedupe scan is still O(questions x turns) but is a dict lookup.
  * Reuses the `.npz` embedding-cache contract (`sha256(text) -> float32
    vector`, `keys`/`vecs`) from `evals/data/precompute_embeddings.py` via
    `--embed-cache` (loaded at start, checkpointed after every conversation).
  * retrieval mode (default) = deterministic judge, 0 LLM calls. `--mode rag`
    is the ONLY LLM path (needs OPENAI_API_KEY + the `openai` package); without
    them it warns and the report stays retrieval-only. Its answer scores are
    lexical (f1/bleu1): a composition check, not upstream's LLM judge.

Dataset
-------
CC BY-SA 4.0 (the upstream CODE is MIT) -> NEVER committed to this repo.
Download (user-local):
  https://huggingface.co/datasets/Mohammadta/BEAM       (splits 100K/500K/1M; the paper labels the first 128K)
  https://huggingface.co/datasets/Mohammadta/BEAM-10M   (10M)
  or the `chats/` directory of https://github.com/mohammadtavakoli78/BEAM

Commands (Regla 11):
  python evals/eval_beam.py --self-test          # offline: no dataset, no vantadb, no network
  python evals/eval_beam.py --data chats/1M/1    # one conversation
  python evals/eval_beam.py --data chats/1M --limit 2 --embed-cache evals/results/beam_bge.npz
  python evals/eval_beam.py --data chats/1M/1 --mode rag   # needs a key

# ponytail: single-file runner, stdlib only (+ optional numpy for the .npz
# cache and openai for rag); reuses run_harness instead of forking it.
"""

from __future__ import annotations

import argparse
import ast
import contextlib
import io
import json
import os
import pathlib
import platform
import re
import sys
import tempfile
import time

try:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
except (AttributeError, OSError):
    pass

HERE = pathlib.Path(__file__).parent
REPO_ROOT = HERE.resolve().parent
sys.path.insert(0, str(HERE))  # `python evals/eval_beam.py` and imports from evals/
import memory_harness as mh

DATASET_URL = "https://huggingface.co/datasets/Mohammadta/BEAM"
DATASET_10M_URL = "https://huggingface.co/datasets/Mohammadta/BEAM-10M"
UPSTREAM_REPO_URL = "https://github.com/mohammadtavakoli78/BEAM"
DATASET_LICENSE = "CC BY-SA 4.0"
DEFAULT_OUTPUT = HERE / "results" / "beam_report.json"
TOP_K = 5
RAG_MODEL = "gpt-4o-mini"
RAG_CONTEXT_CHARS = 12000

GOLD_SUPPORT_NOTE = (
    "recall_all/recall_any are reported over questions with gold support only "
    "(source_chat_ids mapped to turns); unsupported questions are counted, never scored as 0"
)
CALIBRATION_NOTE = (
    "the harness ECE counts unsupported questions as correct_any=False by construction; "
    "it is not a BEAM calibration number"
)

MISSING_DATA_NOTICE = f"""\
[eval_beam] No hay dataset BEAM en --data (es externo y NO se commitea).
  Licencia del dataset: {DATASET_LICENSE} (el codigo upstream es MIT).
  Descargalo (elegi un track) y pasa la ruta:
    {DATASET_URL}        (splits 100K/500K/1M; el paper etiqueta 128K el primero)
    {DATASET_10M_URL}    (10M)
    o el directorio chats/ del repo: {UPSTREAM_REPO_URL}
  Formatos aceptados: chats/<track>/<n>/ (chat.json + probing_questions/),
  un chat.json suelto, o un dump HF {{"chat": ..., "probing_questions": ...}}.
  Sin dataset tambien se verifica el runner: python evals/eval_beam.py --self-test
"""


# ------------------------------------------------------------------ parsing
def parse_message(msg: dict) -> dict:
    """Keep only the fields a BEAM message uses: role/content/id/index/question_type."""
    return {
        "role": str(msg.get("role") or "?"),
        "content": str(msg.get("content") or ""),
        "id": msg.get("id"),
        "index": msg.get("index"),
        "question_type": msg.get("question_type"),
    }


def _iter_batches(chat) -> list:
    """Yield batch dicts from every shipped shape.

    Covers chat.json (list of batches), 10M plans (`[{'plan-N': [batches]}]`),
    the HF record (`{'chat': ...}`) and the HF card schema where `chat` is a
    list of TURNS (`list[list[message]]`, no batch wrapper).
    """
    batches, queue = [], [chat]
    while queue:
        item = queue.pop(0)
        if isinstance(item, dict):
            if isinstance(item.get("turns"), list):
                batches.append(item)
            else:  # plan wrapper {"plan-N": [batch, ...]} or HF record {"chat": [...]}
                queue[0:0] = [v for v in item.values() if isinstance(v, (list, dict))]
        elif isinstance(item, list):
            if (
                item
                and all(isinstance(x, dict) for x in item)
                and any("content" in x or "role" in x for x in item)
            ):
                batches.append({"turns": [item]})  # a bare turn: list of messages
            else:
                queue[0:0] = item
    return batches


def flatten_turns(chat) -> list[dict]:
    """Flatten BEAM chat into ordered turns: [{'turn_id', 'messages': [...]}]."""
    turns: list[dict] = []
    for batch in _iter_batches(chat):
        for raw_turn in batch.get("turns", []):
            raw_msgs = [raw_turn] if isinstance(raw_turn, dict) else raw_turn
            if not isinstance(raw_msgs, list):
                continue
            msgs = [parse_message(m) for m in raw_msgs if isinstance(m, dict)]
            msgs = [m for m in msgs if m["content"]]
            if not msgs:
                continue
            turns.append(
                {
                    "turn_id": f"t{len(turns):04d}",
                    "messages": msgs,
                    "batch_number": batch.get("batch_number"),
                    "time_anchor": batch.get("time_anchor"),
                }
            )
    return turns


def turn_text(turn: dict) -> str:
    return "\n".join(f"{m['role']}: {m['content']}" for m in turn["messages"])


def parse_probing_questions(raw) -> list[tuple[str, dict]]:
    """Normalize probing_questions: STRING -> ast.literal_eval, then dict-of-type or list."""
    if raw is None:
        return []
    if isinstance(raw, str):
        try:
            raw = ast.literal_eval(raw)  # safe: literals only, unlike eval
        except (ValueError, SyntaxError) as exc:
            raise ValueError(
                f"probing_questions is not a Python literal ({exc}); expected the HF field string"
            ) from exc
    out: list[tuple[str, dict]] = []

    def add(qtype, q) -> None:
        if isinstance(q, dict) and str(q.get("question", "")).strip():
            out.append((str(qtype or q.get("question_type") or "unknown"), q))

    if isinstance(raw, dict):
        for qtype, items in raw.items():
            for q in items if isinstance(items, list) else [items]:
                add(qtype, q)
    elif isinstance(raw, list):
        for item in raw:
            if (
                isinstance(item, dict) and "question" not in item
            ):  # nested {type: [...]}
                for qtype, items in item.items():
                    for q in items if isinstance(items, list) else [items]:
                        add(qtype, q)
            else:
                add(None, item)
    return out


def _collect_ids(value, out: set) -> None:
    """Recurse dicts and nested lists: BEAM cites message ids in both shapes."""
    if isinstance(value, dict):
        for item in value.values():
            _collect_ids(item, out)
    elif isinstance(value, list):
        for item in value:
            _collect_ids(item, out)
    elif value is not None:
        out.add(str(value))


def gold_chat_ids(question: dict) -> set:
    """Message ids cited as evidence: source_chat_ids as list, nested list or dict-of-lists."""
    src = question.get("source_chat_ids")
    ids: set = set()
    _collect_ids(src, ids)
    return ids


_GOLD_ANSWER_KEYS = ("ideal_response", "answer", "ideal_answer", "ideal_summary")


def gold_answer_text(question: dict) -> str:
    for key in _GOLD_ANSWER_KEYS:
        value = question.get(key)
        if isinstance(value, str) and value.strip():
            return value
    rubric = question.get("rubric")
    return " ".join(str(x) for x in rubric) if isinstance(rubric, list) else ""


def to_harness_questions(
    conv_id: str, turns: list[dict], probing: list[tuple[str, dict]]
) -> tuple[list[dict], dict]:
    """Convert probing questions to the LongMemEval schema `run_harness` expects."""
    session_ids = [t["turn_id"] for t in turns]
    sessions = [
        [{"role": m["role"], "content": m["content"]} for m in t["messages"]]
        for t in turns
    ]
    msg_to_turn: dict[str, str] = {}
    for turn in turns:
        for msg in turn["messages"]:
            # `id` only: `index` is a different composite label (and both can
            # exist on one message) -> mapping both would silently resolve
            # gold ids to the wrong turn. `index` is a fallback only when no id.
            mid = msg["id"] if msg["id"] is not None else msg["index"]
            if mid is not None:
                msg_to_turn[str(mid)] = turn["turn_id"]

    questions: list[dict] = []
    stats = {
        "questions": 0,
        "with_gold": 0,
        "without_gold": 0,
        "abstention": 0,
        "unmapped_gold_ids": 0,
    }
    for qtype, q in probing:
        gold_ids = gold_chat_ids(q)
        mapped = {msg_to_turn[i] for i in gold_ids if i in msg_to_turn}
        stats["unmapped_gold_ids"] += len(gold_ids) - len(gold_ids & set(msg_to_turn))
        if qtype == "abstention":  # no gold by design: counted apart, not as a gap
            stats["abstention"] += 1
        elif mapped:
            stats["with_gold"] += 1
        else:
            stats["without_gold"] += 1
        qid = f"{conv_id}:{qtype}:{len(questions):03d}"
        if qtype == "abstention":  # reuse the harness abstention proxy
            qid += "_abs"
        questions.append(
            {
                "question_id": qid,
                "question_type": qtype,
                "question": str(q["question"]),
                "answer": gold_answer_text(q),
                "answer_session_ids": sorted(mapped),
                "haystack_session_ids": session_ids,
                "haystack_sessions": sessions,
            }
        )
        stats["questions"] += 1
    return questions, stats


# ------------------------------------------------------------ per-run metrics
def beam_metrics(report: dict, questions: list[dict]) -> dict:
    """Recall over the gold-supported subset, per type, with the rest declared.

    ``recall_all`` additionally needs ``|gold| <= k``: with more gold sessions
    than top-k slots it is arithmetically impossible, so those questions are
    counted in ``all_impossible_gold_gt_k`` and never averaged in as 0.
    Abstention questions (``_abs``) are counted apart: they are by design
    without gold and feed the harness abstention proxy, not recall.
    """
    k = report["meta"]["top_k"]
    gold_size = {q["question_id"]: len(q["answer_session_ids"]) for q in questions}
    qtype = {q["question_id"]: q["question_type"] for q in questions}
    all_rows = report["per_question"]
    rows = [r for r in all_rows if not r["abs"]]
    sup = [r for r in rows if gold_size.get(r["question_id"], 0) > 0]
    computable = [r for r in sup if gold_size[r["question_id"]] <= k]

    by_type: dict[str, dict] = {}

    def cell(qid: str) -> dict:
        return by_type.setdefault(
            qtype[qid], {"n": 0, "n_all": 0, "correct_all": 0, "correct_any": 0}
        )

    for r in sup:
        c = cell(r["question_id"])
        c["n"] += 1
        c["correct_any"] += 1 if r["correct_any"] else 0
        if gold_size[r["question_id"]] <= k:
            c["n_all"] += 1
            c["correct_all"] += 1 if r["correct_all"] else 0
    for c in by_type.values():
        c["recall_all"] = (c["correct_all"] / c["n_all"]) if c["n_all"] else None
        c["recall_any"] = (c["correct_any"] / c["n"]) if c["n"] else None

    n_all = sum(1 for r in computable if r["correct_all"])
    n_any = sum(1 for r in sup if r["correct_any"])
    return {
        "k": k,
        "supported": len(sup),
        "unsupported": len(rows) - len(sup),
        "abstention": len(all_rows) - len(rows),
        "correct_all": n_all,
        "all_computable": len(computable),
        "all_impossible_gold_gt_k": len(sup) - len(computable),
        "correct_any": n_any,
        "recall_all": (n_all / len(computable)) if computable else None,
        "recall_any": (n_any / len(sup)) if sup else None,
        "by_type": by_type,
        "note": GOLD_SUPPORT_NOTE,
        "calibration_note": CALIBRATION_NOTE,
    }


def _rag_client():
    """(client, reason): rag is the only LLM path and needs a key + the openai package."""
    if not os.environ.get("OPENAI_API_KEY"):
        return (
            None,
            "sin OPENAI_API_KEY: el modo rag no se ejecuta (el modo retrieval hace 0 llamadas LLM)",
        )
    try:
        from openai import OpenAI  # type: ignore
    except ImportError:
        return (
            None,
            "paquete openai no instalado (pip install openai): modo rag omitido",
        )
    return OpenAI(), ""


def run_rag(
    client, model: str, store, ns: str, questions: list[dict], top_k: int
) -> dict:
    f1s: list[float] = []
    b1s: list[float] = []
    errors = 0
    for q in questions:
        gold = q["answer"]
        if not gold:
            continue
        hits = store.search(ns, q["question"], top_k)
        context = "\n\n".join(h.get("payload", "") for h in hits)[:RAG_CONTEXT_CHARS]
        try:
            resp = client.chat.completions.create(
                model=model,
                messages=[
                    {
                        "role": "system",
                        "content": "Answer using ONLY the context. Be concise.",
                    },
                    {
                        "role": "user",
                        "content": f"Context:\n{context}\n\nQuestion: {q['question']}",
                    },
                ],
            )
            pred = resp.choices[0].message.content or ""
        except Exception:  # noqa: BLE001 - a provider hiccup must not kill a multi-hour run
            errors += 1
            continue
        f1s.append(mh.f1_overlap(gold, pred))
        b1s.append(mh.bleu1(gold, pred))
    return {
        "model": model,
        "answered": len(f1s),
        "errors": errors,
        "answer_f1_mean": (sum(f1s) / len(f1s)) if f1s else None,
        "answer_bleu1_mean": (sum(b1s) / len(b1s)) if b1s else None,
        "note": "lexical scoring of an LLM answer (composition check); upstream's LLM judge stays manual (owner Q1)",
    }


def run_conversation(
    store,
    conv: dict,
    top_k: int = TOP_K,
    measure_write_quality: bool = True,
    rag_client=None,
    rag_model: str = RAG_MODEL,
) -> dict:
    """One BEAM conversation: single ingest, per-question search, declared metrics."""
    questions, stats = to_harness_questions(conv["id"], conv["turns"], conv["probing"])
    ns = f"beam/{conv['id']}"
    report = mh.run_harness(
        store,
        questions,
        top_k=top_k,
        namespace_prefix=ns,
        measure_write_quality=measure_write_quality,
        ingest_once=True,
    )
    report["meta"].update(
        {
            "dataset": "beam",
            "conversation_id": conv["id"],
            "chat_turns": len(conv["turns"]),
            "probing_questions": len(conv["probing"]),
            "source": conv["source"],
        }
    )
    report["beam"] = beam_metrics(report, questions)
    report["beam"]["gold_stats"] = stats
    if rag_client is not None:
        report["rag"] = run_rag(rag_client, rag_model, store, ns, questions, top_k)
    return report


# ---------------------------------------------------------------- embeddings
def _fastembed_importable() -> bool:
    """Cheap check (find_spec): never loads/downloads the model just for a warning."""
    import importlib.util

    return importlib.util.find_spec("fastembed") is not None


def load_embed_cache(path: pathlib.Path) -> int:
    """Preload sha256(text) -> vector from an .npz (keys/vecs float32, 384d)."""
    import numpy as np  # lazy: the no-flag path stays free of the import

    with np.load(path) as data:
        keys, vecs = data["keys"], data["vecs"]
        if vecs.ndim != 2 or vecs.shape[1] != mh.EMBED_DIMS:
            raise ValueError(
                f"embed cache {path} has {vecs.shape[1] if vecs.ndim == 2 else '?'} dims, "
                f"expected {mh.EMBED_DIMS} ({mh.EMBED_MODEL}) — wrong model, refusing to load"
            )
        for key, vec in zip(keys, vecs):
            mh._EMBED_CACHE[str(key)] = vec.tolist()
    return len(mh._EMBED_CACHE)


def save_embed_cache(path: pathlib.Path) -> int:
    """Persist the harness cache atomically (temp file + rename, never a torn .npz)."""
    import numpy as np

    path.parent.mkdir(parents=True, exist_ok=True)
    keys = list(mh._EMBED_CACHE)
    tmp = path.with_name(
        path.stem + ".tmp.npz"
    )  # keep the suffix: np.savez appends .npz
    np.savez(
        tmp,
        keys=np.array(keys),
        vecs=np.array([mh._EMBED_CACHE[k] for k in keys], dtype=np.float32),
    )
    tmp.replace(path)
    return len(keys)


# -------------------------------------------------------------------- dataset
def _natural_key(path: pathlib.Path):
    return [
        int(part) if part.isdigit() else part for part in re.split(r"(\d+)", str(path))
    ]


def find_conversations(root: pathlib.Path) -> list[pathlib.Path]:
    """A file, a conversation dir, or a whole split: every chat.json, natural order."""
    if root.is_file():
        return [root]
    if (root / "chat.json").is_file():
        return [root]
    return sorted(root.glob("**/chat.json"), key=_natural_key)


def conversation_id(path: pathlib.Path, root: pathlib.Path) -> str:
    base = root if root.is_dir() else root.parent
    try:
        ident = path.parent.relative_to(base).as_posix()
    except ValueError:
        ident = ""
    if ident in ("", "."):
        # a bare chat.json is named after its conversation dir; a named dump after itself
        return path.parent.name if path.name == "chat.json" else path.stem
    return ident


def load_conversation(source: pathlib.Path) -> dict:
    """Read chat.json + probing_questions for one conversation (or HF record dump)."""
    if source.is_dir():
        chat_path = source / "chat.json"
        candidates = [
            source / "probing_questions" / "probing_questions.json",
            source / "probing_questions.json",
        ]
    else:
        chat_path = source
        candidates = [
            source.parent / "probing_questions" / "probing_questions.json",
            source.with_name("probing_questions.json"),
        ]
    if not chat_path.is_file():
        raise FileNotFoundError(f"chat.json not found at {chat_path}")

    raw = json.loads(chat_path.read_text(encoding="utf-8"))
    probing_raw = None
    if isinstance(raw, dict) and ("chat" in raw or "probing_questions" in raw):
        probing_raw = raw.get("probing_questions")
        raw = raw.get("chat", raw)
    for candidate in candidates:
        if candidate.is_file() and probing_raw is None:
            probing_raw = json.loads(candidate.read_text(encoding="utf-8"))
    return {
        "id": conversation_id(chat_path, source),
        "source": str(chat_path),
        "turns": flatten_turns(raw),
        "probing": parse_probing_questions(probing_raw),
    }


# ------------------------------------------------------------------- report
def hardware() -> dict:
    return {
        "os": platform.platform(),
        "cpu": platform.processor() or platform.machine(),
        "cpu_count": {"logical": os.cpu_count()},
        "ram_gb": mh._total_ram_gb(),
        "python": platform.python_version(),
    }


def aggregate(reports: list[dict]) -> dict:
    questions = sum(r["meta"]["questions"] for r in reports)
    supported = sum(r["beam"]["supported"] for r in reports)
    computable = sum(r["beam"]["all_computable"] for r in reports)
    abstention = sum(r["beam"]["abstention"] for r in reports)
    correct_all = sum(r["beam"]["correct_all"] for r in reports)
    correct_any = sum(r["beam"]["correct_any"] for r in reports)
    latencies = [x for r in reports for x in r["search"]["latencies_ms"]]
    by_type: dict[str, dict] = {}
    for r in reports:
        for qtype, cell in r["beam"]["by_type"].items():
            agg = by_type.setdefault(
                qtype, {"n": 0, "n_all": 0, "correct_all": 0, "correct_any": 0}
            )
            agg["n"] += cell["n"]
            agg["n_all"] += cell["n_all"]
            agg["correct_all"] += cell["correct_all"]
            agg["correct_any"] += cell["correct_any"]
    for cell in by_type.values():
        cell["recall_all"] = (
            (cell["correct_all"] / cell["n_all"]) if cell["n_all"] else None
        )
        cell["recall_any"] = (cell["correct_any"] / cell["n"]) if cell["n"] else None
    return {
        "conversations": len(reports),
        "questions": questions,
        "gold_supported": supported,
        "no_gold_support": questions - abstention - supported,
        "abstention": abstention,
        "all_impossible_gold_gt_k": supported - computable,
        "recall_all": (correct_all / computable) if computable else None,
        "recall_any": (correct_any / supported) if supported else None,
        "recall_all_note": f"over {computable} questions with |gold| <= k; {supported - computable} with |gold| > k are not computable",
        "by_type": by_type,
        "ingest_docs": sum(r["ingest"]["docs"] for r in reports),
        "ingest_reused_docs": sum(r["ingest"].get("reused_docs", 0) for r in reports),
        "query_p50_ms": round(mh.percentile(latencies, 0.50), 4) if latencies else None,
        "query_p95_ms": round(mh.percentile(latencies, 0.95), 4) if latencies else None,
        "query_p99_ms": round(mh.percentile(latencies, 0.99), 4) if latencies else None,
        "note": GOLD_SUPPORT_NOTE,
    }


def _fmt(value) -> str:
    return f"{value:.4f}" if isinstance(value, (int, float)) else "n/a"


def _markdown(report: dict) -> str:
    lines = [
        "| conversation | questions | gold | recall_all@k | recall_any@k | q p50 (ms) | q p99 (ms) | docs | reused |",
        "|---|---|---|---|---|---|---|---|---|",
    ]
    for r in report["conversations"]:
        b = r["beam"]
        lines.append(
            f"| {r['meta']['conversation_id']} | {r['meta']['questions']} | {b['supported']} "
            f"| {_fmt(b['recall_all'])} | {_fmt(b['recall_any'])} "
            f"| {r['search']['p50_ms']} | {r['search']['p99_ms']} "
            f"| {r['ingest']['docs']} | {r['ingest'].get('reused_docs', 0)} |"
        )
    agg = report["aggregate"]
    lines.append(
        f"| **total** | {agg['questions']} | {agg['gold_supported']} "
        f"| {_fmt(agg['recall_all'])} | {_fmt(agg['recall_any'])} "
        f"| {_fmt(agg['query_p50_ms'])} | {_fmt(agg['query_p99_ms'])} "
        f"| {agg['ingest_docs']} | {agg['ingest_reused_docs']} |"
    )
    if agg["by_type"]:
        lines.append("")
        lines.append("| type | n | n_all | recall_all | recall_any |")
        lines.append("|---|---|---|---|---|")
        for qtype, cell in sorted(agg["by_type"].items()):
            lines.append(
                f"| {qtype} | {cell['n']} | {cell['n_all']} | {_fmt(cell['recall_all'])} | {_fmt(cell['recall_any'])} |"
            )
    if agg["no_gold_support"] or agg["abstention"] or agg["all_impossible_gold_gt_k"]:
        lines.append("")
        lines.append(
            f"> {agg['abstention']} preguntas de abstención (sin soporte por diseño; alimentan el proxy de abstención) · "
            f"{agg['no_gold_support']} preguntas sin soporte oro (recall NO calculable; nunca puntuadas como 0) · "
            f"{agg['all_impossible_gold_gt_k']} con |gold| > k (recall_all no calculable)."
        )
    return "\n".join(lines)


# ------------------------------------------------------------------ self-test
def _selftest() -> int:
    # 1. probing_questions as a STRING (HF field) -> ast.literal_eval, dict of type
    raw_str = str(
        {
            "information_extraction": [
                {
                    "question": "Which shoe did I choose?",
                    "answer": "Ultraboost",
                    "source_chat_ids": [3],
                }
            ],
            "abstention": [
                {
                    "question": "What did I eat on Mars?",
                    "ideal_response": "no info",
                    "rubric": ["no info"],
                }
            ],
        }
    )
    probing = parse_probing_questions(raw_str)
    assert [t for t, _ in probing] == ["information_extraction", "abstention"], probing
    assert parse_probing_questions(None) == []
    assert parse_probing_questions([{"question": "plain"}]) == [
        ("unknown", {"question": "plain"})
    ]
    try:  # a malformed HF field is a declared ValueError, never a bare SyntaxError
        parse_probing_questions("{not a literal}")
        raise AssertionError("malformed probing_questions must raise ValueError")
    except ValueError:
        pass

    # 2. chat shape: batches -> turns -> messages (role/content/id/question_type)
    chat = [
        {
            "batch_number": 1,
            "time_anchor": "2024-04-30",
            "turns": [
                [
                    {
                        "role": "user",
                        "content": "I chose the Ultraboost",
                        "id": 0,
                        "question_type": "main_question",
                    },
                    {"role": "assistant", "content": "Good choice", "id": 1},
                ],
                [{"role": "user", "content": "Filler about lunch", "id": 2}],
            ],
        },
        {
            "batch_number": 2,
            "time_anchor": "2024-05-01",
            "turns": [[{"role": "user", "content": "I returned them", "id": 3}]],
        },
    ]
    turns = flatten_turns(chat)
    assert [t["turn_id"] for t in turns] == ["t0000", "t0001", "t0002"], turns
    assert turns[0]["messages"][0]["question_type"] == "main_question"
    assert turns[0]["messages"][1]["role"] == "assistant"
    # 10M plan wrapper flattens identically
    assert len(flatten_turns([{"plan-1": chat}])) == 3
    # HF card schema: chat is a list of TURNS (list[list[message]]), no batches
    hf_turns = flatten_turns(
        [
            [
                {"role": "user", "content": "hf one", "id": 0},
                {"role": "assistant", "content": "hf reply", "id": 1},
            ],
            [{"role": "user", "content": "hf two", "id": 2}],
        ]
    )
    assert [t["turn_id"] for t in hf_turns] == ["t0000", "t0001"], hf_turns

    # 3. conversion: source_chat_ids -> answer_session_ids; abstention -> _abs;
    #    unmapped ids and no-gold questions are declared, not scored as 0
    probing2 = parse_probing_questions(
        {
            "information_extraction": [
                {
                    "question": "Which shoe?",
                    "answer": "Ultraboost",
                    "source_chat_ids": [3],
                }
            ],
            "temporal_reasoning": [
                {
                    "question": "When?",
                    "answer": "May 1",
                    "source_chat_ids": {"first_event": [0], "second_event": [99]},
                }
            ],
            "abstention": [{"question": "Mars?", "ideal_response": "no info"}],
        }
    )
    questions, stats = to_harness_questions("1M/1", turns, probing2)
    assert questions[0]["answer_session_ids"] == ["t0002"], questions[0]
    assert questions[1]["answer_session_ids"] == ["t0000"], questions[1]
    assert stats["unmapped_gold_ids"] == 1, stats
    assert (
        questions[2]["question_id"].endswith("_abs")
        and questions[2]["answer_session_ids"] == []
    ), questions[2]
    assert (
        stats["abstention"] == 1
        and stats["with_gold"] == 2
        and stats["without_gold"] == 0
    ), stats
    assert questions[0]["haystack_session_ids"] == ["t0000", "t0001", "t0002"]

    # 3b. nested-list gold (event_ordering ships [[ids], ...]) and a non-abstention
    #     question without gold (instruction_following): mapped and declared.
    probing3 = parse_probing_questions(
        {
            "event_ordering": [
                {"question": "Order?", "answer": "x", "source_chat_ids": [[3, 0], [2]]}
            ],
            "instruction_following": [
                {"question": "Follow?", "instruction_being_tested": "x"}
            ],
        }
    )
    questions3, stats3 = to_harness_questions("1M/2", turns, probing3)
    assert questions3[0]["answer_session_ids"] == ["t0000", "t0001", "t0002"], (
        questions3[0]
    )
    assert questions3[1]["answer_session_ids"] == [], questions3[1]
    assert stats3["with_gold"] == 1 and stats3["without_gold"] == 1, stats3

    # 4. end-to-end on a synthetic conversation: ONE ingest for all questions
    with tempfile.TemporaryDirectory(prefix="beam_st_") as tmp:
        conv_dir = pathlib.Path(tmp) / "1M" / "1"
        (conv_dir / "probing_questions").mkdir(parents=True)
        (conv_dir / "chat.json").write_text(json.dumps(chat), encoding="utf-8")
        (conv_dir / "probing_questions" / "probing_questions.json").write_text(
            json.dumps(
                {
                    "information_extraction": [
                        {
                            "question": "Ultraboost",
                            "answer": "Ultraboost",
                            "source_chat_ids": [0],
                        },
                        {
                            "question": "lunch",
                            "answer": "lunch",
                            "source_chat_ids": [2],
                        },
                        {
                            "question": "returned",
                            "answer": "returned",
                            "source_chat_ids": [3],
                        },
                    ],
                    "abstention": [
                        {"question": "no-such-event", "ideal_response": "no info"}
                    ],
                    "instruction_following": [
                        {"question": "no gold here", "instruction_being_tested": "x"}
                    ],
                    "multi_session_reasoning": [
                        {
                            "question": "Ultraboost",
                            "answer": "all",
                            "source_chat_ids": [0, 2, 3],
                        }
                    ],
                }
            ),
            encoding="utf-8",
        )
        conv = load_conversation(conv_dir)
        assert (
            conv["id"] == "1" and len(conv["turns"]) == 3 and len(conv["probing"]) == 6
        ), conv
        puts: list = []

        class CountingStore(mh.FakeStore):
            def put(self, ns, key, text):
                puts.append((ns, key))
                super().put(ns, key, text)

        report = run_conversation(CountingStore(), conv, top_k=2)
        doc_puts = [p for p in puts if p[0] != "beam/1/canary"]
        assert len(doc_puts) == 3, puts  # 3 turns, not 6 questions x 3
        assert ("beam/1/canary", "canary") in puts  # isolation canary, not vacuous
        assert (
            report["ingest"]["docs"] == 3 and report["ingest"]["reused_docs"] == 15
        ), report["ingest"]
        assert (
            report["beam"]["supported"] == 4
            and report["beam"]["unsupported"] == 1
            and report["beam"]["abstention"] == 1
        ), report["beam"]
        # |gold| > k is declared, never averaged in as a recall_all failure
        assert (
            report["beam"]["all_impossible_gold_gt_k"] == 1
            and report["beam"]["recall_all"] == 1.0
            and report["beam"]["recall_any"] == 1.0
        ), report["beam"]
        assert (
            report["beam"]["gold_stats"]["with_gold"] == 4
            and report["beam"]["gold_stats"]["without_gold"] == 1
            and report["beam"]["gold_stats"]["abstention"] == 1
        ), report["beam"]
        agg = aggregate([report])
        assert (
            agg["recall_all"] == 1.0
            and agg["no_gold_support"] == 1
            and agg["abstention"] == 1
            and agg["all_impossible_gold_gt_k"] == 1
        ), agg

    # 5. no --data: honest notice with the download URL, exit 2, nothing downloaded
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = main([])
    assert code == 2 and DATASET_URL in err.getvalue(), (code, err.getvalue())

    # 5b. an unrecognized chat shape is a declared error (exit 2), not an empty report
    with tempfile.TemporaryDirectory(prefix="beam_bad_") as tmp:
        bad = pathlib.Path(tmp) / "bad.json"
        bad.write_text(json.dumps({"unexpected": True}), encoding="utf-8")
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = main(["--data", str(bad)])
        assert code == 2 and "SKIP" in err.getvalue(), (code, err.getvalue())

    # 6. .npz cache round-trip (skipped when numpy is absent)
    try:
        import numpy as np
    except ImportError:
        np = None
    if np is not None:
        import hashlib

        with tempfile.TemporaryDirectory(prefix="beam_npz_") as tmp:
            path = pathlib.Path(tmp) / "cache.npz"
            saved = dict(mh._EMBED_CACHE)
            try:
                mh._EMBED_CACHE.clear()
                mh._EMBED_CACHE[hashlib.sha256(b"x").hexdigest()] = [
                    0.5
                ] * mh.EMBED_DIMS
                assert save_embed_cache(path) == 1
                mh._EMBED_CACHE.clear()
                assert load_embed_cache(path) == 1
                assert len(next(iter(mh._EMBED_CACHE.values()))) == mh.EMBED_DIMS
                np.savez(
                    path, keys=np.array(["k"]), vecs=np.zeros((1, 3), dtype=np.float32)
                )
                try:
                    load_embed_cache(path)
                    raise AssertionError("wrong dims must raise")
                except ValueError:
                    pass
            finally:
                mh._EMBED_CACHE.clear()
                mh._EMBED_CACHE.update(saved)

    print(
        "beam selftest: OK (parsing, gold mapping, ingesta única, aviso sin --data, cache .npz)"
    )
    return 0


# ---------------------------------------------------------------------- main
def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        description="BEAM runner (opt-in) over the VER-08 memory harness."
    )
    ap.add_argument(
        "--data",
        default="",
        help="chat.json / conversation dir / split dir (BEAM, never committed)",
    )
    ap.add_argument(
        "--limit", type=int, default=0, help="max conversations to run (0 = all)"
    )
    ap.add_argument("--top-k", type=int, default=TOP_K)
    ap.add_argument(
        "--backend", default="memory", help="vantadb backend (memory default)"
    )
    ap.add_argument(
        "--mode",
        choices=["retrieval", "rag"],
        default="retrieval",
        help="retrieval = deterministic judge, 0 LLM calls (default); rag = LLM answers (needs a key)",
    )
    ap.add_argument("--rag-model", default=RAG_MODEL)
    ap.add_argument(
        "--embed-cache",
        default=None,
        metavar="PATH",
        help=".npz sha256(text)->vector: preload, checkpoint per conversation, report misses",
    )
    ap.add_argument("--label", default="")
    ap.add_argument("--output", default=str(DEFAULT_OUTPUT))
    ap.add_argument("--no-write-quality", action="store_true")
    ap.add_argument(
        "--self-test",
        action="store_true",
        help="offline self-checks (no dataset, no vantadb)",
    )
    args = ap.parse_args(argv)

    if args.self_test:
        return _selftest()

    if not args.data:
        print(MISSING_DATA_NOTICE, file=sys.stderr)
        return 2
    root = pathlib.Path(args.data)
    if not root.exists():
        print(MISSING_DATA_NOTICE, file=sys.stderr)
        print(f"[eval_beam] --data no existe: {root}", file=sys.stderr)
        return 2
    sources = find_conversations(root)
    if args.limit:
        sources = sources[: args.limit]
    if not sources:
        print(MISSING_DATA_NOTICE, file=sys.stderr)
        return 2

    rag_client, rag_reason = (None, "")
    if args.mode == "rag":
        rag_client, rag_reason = _rag_client()
        if rag_client is None:
            print(f"[eval_beam] rag: {rag_reason}", file=sys.stderr)

    cache_path = pathlib.Path(args.embed_cache) if args.embed_cache else None
    if cache_path is not None and cache_path.is_file():
        if not _fastembed_importable():
            print(
                "[eval_beam] AVISO: fastembed no importable: la caché sirve los textos ya "
                "precomputados; los nuevos quedan sin vector (BM25)",
                file=sys.stderr,
            )
        print(
            f"[eval_beam] Embed cache: {load_embed_cache(cache_path)} vectores precargados de {cache_path}"
        )

    reports: list[dict] = []
    skipped: list[dict] = []
    for source in sources:
        try:
            conv = load_conversation(source)
        except (OSError, ValueError) as exc:  # JSONDecodeError is a ValueError
            print(f"[eval_beam] SKIP {source}: {exc}", file=sys.stderr)
            skipped.append({"source": str(source), "reason": str(exc)})
            continue
        if not conv["turns"] or not conv["probing"]:
            reason = (
                f"turns={len(conv['turns'])} probing_questions={len(conv['probing'])}"
            )
            print(f"[eval_beam] SKIP {source}: {reason}", file=sys.stderr)
            skipped.append({"source": str(source), "reason": reason})
            continue
        try:
            store = mh.VantaStore(backend=args.backend)
        except Exception as exc:  # noqa: BLE001 - the bindings' import error is the boundary
            print(
                f"[eval_beam] vantadb no importable ({exc}): pip install de los bindings, "
                "o usá --self-test (offline, sin vantadb)",
                file=sys.stderr,
            )
            return 2
        try:
            report = run_conversation(
                store,
                conv,
                top_k=args.top_k,
                measure_write_quality=not args.no_write_quality,
                rag_client=rag_client,
                rag_model=args.rag_model,
            )
        finally:
            store.close()
        report["meta"].update(
            {
                "label": args.label or f"beam-{len(reports) + 1}conv",
                "backend": store.name,
                "vantadb_version": store.version,
                "started_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
            }
        )
        report["hardware"] = hardware()
        if args.mode == "rag" and rag_client is None:
            report["rag"] = {"skipped": rag_reason}
        reports.append(report)
        if cache_path is not None and mh._EMBED_CACHE:
            # per-conversation checkpoint: a killed 10M run loses one chat, not hours
            entries = save_embed_cache(cache_path)
            print(
                f"[eval_beam] Embed cache: {entries} vectores en {cache_path}",
                file=sys.stderr,
            )

    if not reports:
        print(
            f"[eval_beam] ERROR: ninguna conversación parseable en {root} "
            "(¿chat.json con el schema BEAM? ver --self-test)",
            file=sys.stderr,
        )
        return 2

    payload = {
        "benchmark": "BEAM",
        "label": args.label or f"beam-{len(reports)}conv",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "dataset": {
            "license": DATASET_LICENSE,
            "committed": False,
            "root": str(root),
            "splits": "128K (upstream folder chats/100K), 500K, 1M, 10M",
            "download": [DATASET_URL, DATASET_10M_URL, UPSTREAM_REPO_URL],
        },
        "protocol": {
            "judge": "deterministic (session-level evidence retrieval); 0 LLM calls",
            "unit": "turn (messages flattened); gold = source_chat_ids mapped to turns",
            "ingest": "once per conversation (run_harness ingest_once=True)",
            "mode": args.mode,
            "embed_cache": str(cache_path) if cache_path is not None else None,
        },
        "hardware": hardware(),
        "conversations": reports,
        "skipped": skipped,
        "aggregate": aggregate(reports),
    }
    output = pathlib.Path(args.output)
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(
        json.dumps(payload, indent=2, ensure_ascii=False), encoding="utf-8"
    )
    print(_markdown(payload))
    print(f"\nJSON: {output}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
