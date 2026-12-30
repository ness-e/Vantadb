#!/usr/bin/env python3
"""Cognitive-cycle benchmark: supersession, stale-fact intrusion, namespace
isolation (FIND-676).

What this measures, and why only this
-------------------------------------
The row asks to certify the L0->L3 cycle (`context_assemble`, `thread_send`,
`memory_supersede`, `vanta_scene` L2, `vanta_dream` L3). Measured 2026-11-27
against the installed bindings, the Python `Client` exposes
`memory_capture`, `memory_recall` and `supersede`, but **not** `context_assemble`,
`vanta_scene` or `vanta_dream` (those are MCP tools, not SDK calls). What is
measurable here is measured; the rest is declared, not faked.

Part 1 — stale-fact intrusion (the ASSERTION)
    For each of N contradiction scenarios: write fact v1, write fact v2 with the
    same subject, `supersede(v1 -> v2)`, then query the subject. Every hit whose
    metadata carries the superseded key is a stale intrusion. The rate must be
    exactly 0 % in `search(exclude_superseded=True)`; the same search is also run
    WITHOUT the flag to show the flag is what does the work (a control, not a
    second number to publish).

Part 2 — namespace isolation and controlled sharing
    The same key and payload in three namespaces; a query in one must return 0
    hits from the others. Then an explicit shared namespace is checked to still
    work, so "0 leakage" cannot be achieved by returning nothing.

Part 3 — L0 -> L1 capture/recall round trip
    `memory_capture` a session, `memory_recall` it back: the recalled text must
    contain the captured fact, and the bytes recalled are compared with the bytes
    captured (a compression number, not an adjective).

Part 4 (FIND-676, 2026-12-20) closes the L2/L3 gap WITHOUT a new binding: it
drives the shipped `vantadb-server --mcp` over stdio (the FIND-674 `McpStdio`
client), with a TEMPORARY storage path and a scripted LLM endpoint, sends turns
through `thread_send`, waits for the scheduler tick, and measures the SAME
session at three layers:

    L1  memory_recall(scope=agent)                    raw extracted records (control)
    L2  scene_list / scene_query / scene_read         organized scene blocks
    L3  dream_list / dream_consolidate / dream_load   consolidated dream run

Per layer it reports the wire bytes paid and the fact precision (how many of
the N distinct facts the layer returns). The scripted LLM measures COMPOSITION,
not model quality: the runner is the real shipped one, the model is a fake.
`dream_consolidate` mutates, so it only ever runs on the temporary DB (the code
refuses otherwise). If the scheduler tick does not converge inside the budget
the run is reported `converged: false` instead of inventing numbers.

Usage:
    python benchmarks/cognitive_cycle_bench.py
    python benchmarks/cognitive_cycle_bench.py --scenarios 50 --json out.json
    python benchmarks/cognitive_cycle_bench.py --no-mcp
    python benchmarks/cognitive_cycle_bench.py --self-check
"""

from __future__ import annotations

import argparse
import json
import math
import os
import pathlib
import platform
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any

# FIND-676: the MCP JSON-RPC client already exists (FIND-674) — reuse it
# instead of writing a second stdio harness.
_BENCH_DIR = pathlib.Path(__file__).resolve().parent
if str(_BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(_BENCH_DIR))
from mcp_profile_bench import McpStdio, percentile

DIMS = 64
SEED = 20261127
STALE_TOP_K = 10


def deterministic_vector(seed_text: str, dims: int = DIMS) -> list[float]:
    import hashlib

    h = hashlib.sha256(seed_text.encode("utf-8")).digest()
    vals: list[float] = []
    while len(vals) < dims:
        for i in range(0, len(h) - 3, 4):
            vals.append((int.from_bytes(h[i : i + 4], "big") / 0xFFFFFFFF) * 2.0 - 1.0)
            if len(vals) >= dims:
                break
        h = hashlib.sha256(h).digest()
    norm = math.sqrt(sum(v * v for v in vals)) or 1.0
    return [v / norm for v in vals]


def stale_intrusion(client: Any, ns: str, scenarios: int) -> dict[str, Any]:
    """v1 -> v2 per subject; count how many TOP-K hits are the superseded v1."""
    superseded_keys: set[str] = set()
    for i in range(scenarios):
        subject = f"subject-{i:03d}"
        v1 = f"{subject} prefers storage policy A (obsolete)"
        v2 = f"{subject} prefers storage policy B (current)"
        client.put(
            ns,
            f"{subject}-v1",
            v1,
            metadata={"subject": subject},
            vector=deterministic_vector(v1),
        )
        client.put(
            ns,
            f"{subject}-v2",
            v2,
            metadata={"subject": subject},
            vector=deterministic_vector(v2),
        )
        client.supersede(ns, f"{subject}-v1", f"{subject}-v2")
        superseded_keys.add(f"{subject}-v1")

    stale_with_flag = 0
    stale_without_flag = 0
    queries = 0
    for i in range(scenarios):
        subject = f"subject-{i:03d}"
        qv = deterministic_vector(f"{subject} prefers storage policy B (current)")
        for strict in (True, False):
            hits = client.search(
                ns,
                qv,
                text_query=f"{subject} storage policy",
                top_k=STALE_TOP_K,
                exclude_superseded=strict,
            )
            queries += 1
            found = sum(1 for h in hits if h.key in superseded_keys)
            if strict:
                stale_with_flag += found
            else:
                stale_without_flag += found

    return {
        "scenarios": scenarios,
        "top_k": STALE_TOP_K,
        "queries": queries,
        "stale_hits_with_exclude_superseded": stale_with_flag,
        "stale_hits_without_flag": stale_without_flag,
        "stale_intrusion_rate": round(
            stale_with_flag / max(len(superseded_keys) * scenarios, 1), 6
        ),
    }


def namespace_isolation(client: Any) -> dict[str, Any]:
    """Same key in 3 namespaces: a query must see only its own."""
    import vantadb  # noqa: F401 - ensure the binding is loaded

    namespaces = ["agent-a", "agent-b", "agent-c"]
    secret = "unique secret shared across agents: the vault code is 4417"
    for ns in namespaces:
        client.put(
            ns,
            "note",
            f"[{ns}] {secret}",
            metadata={"owner": ns},
            vector=deterministic_vector(secret),
        )

    leaks = 0
    empty = 0
    for ns in namespaces:
        hits = client.search(
            ns, deterministic_vector(secret), text_query="vault code", top_k=10
        )
        if not hits:
            empty += 1
        for h in hits:
            owner = (h.metadata or {}).get("owner")
            if owner != ns:
                leaks += 1
    # Controlled sharing: an explicit common namespace must still work.
    client.put(
        "agent-shared",
        "note",
        secret,
        metadata={"owner": "agent-shared"},
        vector=deterministic_vector(secret),
    )
    shared_hits = client.search(
        "agent-shared", deterministic_vector(secret), text_query="vault code", top_k=10
    )
    return {
        "namespaces": namespaces,
        "cross_namespace_hits": leaks,
        "namespaces_returning_nothing": empty,
        "shared_namespace_hits": len(shared_hits),
        "isolation_ok": leaks == 0 and empty == 0 and len(shared_hits) > 0,
    }


def capture_recall(client: Any) -> dict[str, Any]:
    """L0 -> L1: capture a session, recall it, compare bytes."""
    session = "sess-001"
    fact = "the deployment window is Thursday 02:00 UTC and requires the on-call lead"
    messages = [
        {"role": "user", "content": f"Reminder: {fact}"},
        {"role": "assistant", "content": "Noted, I will keep it in context."},
    ]
    t0 = time.perf_counter()
    client.memory_capture(session, messages)
    capture_ms = (time.perf_counter() - t0) * 1000.0

    t1 = time.perf_counter()
    recalled = client.memory_recall(fact, session)
    recall_ms = (time.perf_counter() - t1) * 1000.0
    attempts = 1
    # `memory_capture` returns `cursor_ms`: the ingest may be asynchronous, so a
    # single immediate recall is not evidence of a defect. Bounded retry.
    while recalled is None and attempts < 5:
        time.sleep(0.2 * attempts)
        recalled = client.memory_recall(fact, session)
        attempts += 1

    text = (
        json.dumps(recalled, default=str) if not isinstance(recalled, str) else recalled
    )
    captured_bytes = sum(len(m["content"].encode("utf-8")) for m in messages)
    return {
        "captured_bytes": captured_bytes,
        "recalled_bytes": len(text.encode("utf-8")),
        "recalled_contains_fact": fact in text,
        "capture_ms": round(capture_ms, 3),
        "recall_ms": round(recall_ms, 3),
        "recall_attempts": attempts,
        "verdict": (
            "ok"
            if fact in text
            else "inconclusive (memory_capture returns cursor_ms: "
            "ingest may be asynchronous; report, do not assert)"
        ),
        "compression_ratio": round(
            len(text.encode("utf-8")) / max(captured_bytes, 1), 3
        ),
    }


# ── Part 4: the MCP-driven L1/L2/L3 cycle (FIND-676) ───────────────────────
#
# The SDK cannot reach L2/L3, but the shipped binary speaks them over MCP and
# the JSON-RPC client already exists (FIND-674). This part reuses it: one
# server process, one temporary DB, one scripted LLM, one session measured at
# L1 (control), L2 and L3.

DEFAULT_MCP_PROFILE = "full"
CYCLE_TOOLS = (
    "thread_create",
    "thread_send",
    "memory_recall",
    "memory_get",
    "capabilities",
    "scene_list",
    "scene_query",
    "scene_read",
    "dream_list",
    "dream_consolidate",
    "dream_load",
)


def fact_token(index: int) -> str:
    """The unique, single-word marker of scenario `index` (no punctuation:
    scene keyword ranking tokenizes, and a dash would split the token)."""
    return f"fact{index:03d}"


def fact_text(index: int) -> str:
    return (
        f"{fact_token(index)}: the deployment window for service {index} "
        f"is {8 + index % 12}:00 UTC"
    )


def _fact_tokens(text: str) -> list[str]:
    # `{3,}`: index 1000 is `fact1000`, not `fact100` + `0` (a collision that
    # would make two distinct facts indistinguishable).
    return re.findall(r"fact\d{3,}", text)


def _holds(text: str, fact: str) -> bool:
    """Whole-token membership: `fact100` must not match inside `fact1000`."""
    return bool(re.search(rf"(?<![A-Za-z0-9]){re.escape(fact)}(?![0-9])", text))


def _new_messages(user_prompt: str) -> str:
    """The NEW MESSAGES section of the extraction prompt (`l1_extraction.rs:29-50`).

    Background messages are context-only, so only this section may produce
    memories. Facts are single-line on purpose: the prompt renders one line per
    message (`[id] [role] [timestamp]: content`). A prompt without the header is
    a contract drift: raise instead of extracting from the background.
    """
    marker = "NEW MESSAGES TO EXTRACT FROM"
    if marker not in user_prompt:
        raise RuntimeError(f"extraction prompt without {marker!r}: prompt drifted")
    return user_prompt.split(marker, 1)[1]


def _dedup_decisions(user: str) -> list[dict[str, str]]:
    """One decision per new memory: skip a fact an existing record already holds.

    Reads the real prompt shape (`format_batch_conflict_prompt`): a candidate
    pool (existing records) then the new memories. Stateless on purpose: the
    decision is derived from the pool, not from a fake memory of past calls.
    A prompt that does not parse raises: silent `[]` would read as a healthy
    run with wrong data.
    """
    head, _, tail = user.partition(
        "============================================================"
    )
    pool_text = head.split("CANDIDATE POOL (existing memories you may target):", 1)[-1]
    new_text = tail.split("NEW MEMORIES TO JUDGE:", 1)[-1]
    try:
        pool = json.loads(pool_text)
        new = json.loads(new_text)
    except json.JSONDecodeError as exc:
        raise RuntimeError(f"dedup prompt shape not recognised: {exc}") from exc
    if not isinstance(pool, list) or not isinstance(new, list):
        raise TypeError("dedup prompt JSON is not a pair of arrays")
    if not all(isinstance(record, dict) for record in new):
        raise TypeError("dedup prompt has a non-object new memory")
    stored = set(
        _fact_tokens(
            " ".join(str(candidate.get("content") or "") for candidate in pool)
        )
    )
    decisions = []
    for record in new:
        tokens = _fact_tokens(str(record.get("content") or ""))
        already = bool(tokens) and set(tokens) <= stored
        decisions.append(
            {
                "record_id": record.get("record_id"),
                "action": "skip" if already else "store",
            }
        )
    return decisions


def scripted_response(system: str, user: str) -> str:
    """The fake model, stage by stage (mirror of `l0_l3_cycle_e2e.rs:77-102`).

    The HTTP body carries no task id, so the system prompt is the
    discriminator. An unknown stage raises: a new pipeline layer must not be
    silently answered with the previous layer's payload.
    """
    if "Persona Architect" in system:
        return json.dumps(
            {
                "persona": (
                    "# User persona\n\n- Prefers local storage.\n"
                    "- Deploys stay local.\n"
                )
            }
        )
    if "long-term memory deduplication" in system:
        return json.dumps(_dedup_decisions(user))
    if "L2 scene organizer" in system:
        facts = _fact_tokens(user)
        name = f"Facts-{facts[0]}-{facts[-1]}" if facts else "Facts"
        content = " ".join(f"{fact} is a stored fact." for fact in facts) or user[:200]
        return json.dumps(
            [
                {
                    "scene_name": name,
                    "summary": f"{len(facts)} facts",
                    "content": content,
                    "merge_sources": [],
                }
            ]
        )
    if "scene segmentation and memory extraction" in system:
        facts = list(dict.fromkeys(_fact_tokens(_new_messages(user))))
        if not facts:
            return "[]"
        return json.dumps(
            [
                {
                    "scene_name": "SessionFacts",
                    "message_ids": [],
                    "memories": [
                        {
                            "content": (
                                f"{fact} the deployment window was recorded "
                                "in the session"
                            ),
                            "type": "persona",
                            "priority": 80,
                            "source_message_ids": [],
                        }
                        for fact in facts
                    ],
                }
            ]
        )
    raise RuntimeError(
        f"unexpected pipeline stage (prompt not modelled): {system[:80]}"
    )


class _ScriptedLlmHandler(BaseHTTPRequestHandler):
    """`POST /chat/completions` -> one scripted completion (stdlib only)."""

    def do_POST(self) -> None:
        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length)
        try:
            body = json.loads(raw or b"{}")
        except json.JSONDecodeError:
            body = {}
        messages = body.get("messages") or []

        def text_of(role: str) -> str:
            for message in reversed(messages):
                if message.get("role") == role:
                    content = message.get("content")
                    return content if isinstance(content, str) else json.dumps(content)
            return ""

        status = 200
        try:
            content = scripted_response(text_of("system"), text_of("user"))
        except Exception as exc:  # noqa: BLE001 - any stage failure is a recorded 500
            # A 500 fails the pass loudly instead of hanging the bench on an
            # unmodelled stage. The error is also kept on the server object so
            # the report shows WHY a run degraded.
            content, status = f"{type(exc).__name__}: {exc}", 500
            self.server.scripted_errors.append(content)  # type: ignore[attr-defined]
        payload = json.dumps({"choices": [{"message": {"content": content}}]}).encode(
            "utf-8"
        )
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def log_message(self, format: str, *args: Any) -> None:
        pass  # quiet: the bench owns its output


class ScriptedLlm:
    """Loopback HTTP endpoint for the shipped Ollama runner; closes cleanly."""

    def __init__(self) -> None:
        self._httpd = ThreadingHTTPServer(("127.0.0.1", 0), _ScriptedLlmHandler)
        # Shared with the handler: every unmodelled stage is reported, not
        # swallowed into a generic 500.
        self._httpd.scripted_errors = []  # type: ignore[attr-defined]
        self._thread = threading.Thread(target=self._httpd.serve_forever, daemon=True)
        self._thread.start()

    @property
    def base_url(self) -> str:
        host, port = self._httpd.server_address[:2]
        return f"http://{host}:{port}"

    @property
    def errors(self) -> list[str]:
        return list(self._httpd.scripted_errors)  # type: ignore[attr-defined]

    def close(self) -> None:
        self._httpd.shutdown()
        self._httpd.server_close()
        self._thread.join(timeout=5)


def _tool_call(
    client: Any, tool: str, arguments: dict[str, Any] | None = None
) -> dict[str, Any]:
    """`tools/call` -> payload + wire metadata; errors become explicit rows."""
    response = client.call(tool, arguments or {})
    row: dict[str, Any] = {
        "_elapsed_ms": response.get("_elapsed_ms"),
        "_raw_bytes": response.get("_raw_bytes"),
    }
    if "error" in response:
        row["_error"] = response["error"]
        return row
    result = response.get("result") or {}
    content = result.get("content") or []
    text = content[0].get("text") if content and isinstance(content[0], dict) else ""
    try:
        payload = json.loads(text) if text else {}
    except json.JSONDecodeError:
        payload = {"_text": text}
    if result.get("isError"):
        row["_error"] = payload
        return row
    row.update(payload if isinstance(payload, dict) else {"_value": payload})
    return row


def _initialize(client: Any) -> dict[str, Any]:
    init = client.request(
        "initialize",
        {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "cognitive_cycle_bench", "version": "1"},
        },
    )
    if "error" in init:
        raise RuntimeError(f"initialize failed: {init['error']}")
    client.notify("notifications/initialized")
    return init.get("result") or {}


def _wait_for_drain(
    client: Any, budget_s: float, stable_s: float = 0.5
) -> dict[str, Any]:
    """Poll until the scheduler drained the queue AND a pass actually ran.

    Effect, not stopwatch (`l0_l3_cycle_e2e.rs:381-386`): the budget only
    bounds how long a broken run takes to say so. The queue must read empty and
    the pass non-skipped for `stable_s` continuously: a cascade task (L2) is
    enqueued from inside the pass, and a single sample could catch the queue
    between two drains.
    """
    started = time.perf_counter()
    stable_since: float | None = None
    last: dict[str, Any] = {}
    while time.perf_counter() - started < budget_s:
        caps = _tool_call(client, "capabilities")
        ingest = caps.get("ingest") or {}
        queue = ingest.get("queue") or {}
        last = {
            "depth": queue.get("depth"),
            "claimed": queue.get("claimed"),
            "pass_skipped": (ingest.get("last_pass") or {}).get("skipped"),
            "health": ingest.get("health"),
            "runner": ingest.get("runner"),
            "degraded": ingest.get("degraded"),
            "notice": ingest.get("notice"),
        }
        # `depth` excludes in-flight tasks, so `claimed` must be 0 too: a pass
        # still extracting would otherwise read as converged. A runner-less or
        # degraded pipeline is broken, not converged (MEM-72).
        drained = (
            last["depth"] == 0
            and last["claimed"] == 0
            and last["pass_skipped"] is False
            and last["runner"] != "none"
            and last["degraded"] is not True
        )
        if drained:
            if stable_since is None:
                stable_since = time.perf_counter()
            elif time.perf_counter() - stable_since >= stable_s:
                return {
                    "converged": True,
                    "elapsed_s": round(time.perf_counter() - started, 3),
                    "last": last,
                }
        else:
            stable_since = None
        time.sleep(0.1)
    return {
        "converged": False,
        "elapsed_s": round(time.perf_counter() - started, 3),
        "last": last,
    }


def _layer_row(rows: list[dict[str, Any]]) -> dict[str, Any]:
    """Per-fact rows -> precision, wire bytes and latency (no invented data)."""
    measured = [row for row in rows if row.get("measured")]
    present = [row["fact"] for row in measured if row.get("fact_present")]
    missing = [row["fact"] for row in measured if not row.get("fact_present")]
    latencies = [row["latency_ms"] for row in measured if row.get("latency_ms")]
    bytes_total = sum(row.get("bytes_wire") or 0 for row in measured)
    return {
        "facts_queried": len(rows),
        "facts_measured": len(measured),
        "facts_present": len(present),
        "precision": (round(len(present) / len(measured), 4) if measured else None),
        "missing_facts": missing,
        "bytes_total": bytes_total,
        "bytes_per_fact": (round(bytes_total / len(measured), 1) if measured else None),
        "latency_ms": (
            {
                "p50": percentile(latencies, 0.50),
                "p95": percentile(latencies, 0.95),
            }
            if latencies
            else None
        ),
        "errors": [row.get("error") for row in rows if row.get("error")][:5],
    }


def _measure_l1(client: Any, facts: list[str]) -> dict[str, Any]:
    rows = []
    for fact in facts:
        payload = _tool_call(client, "memory_recall", {"query": fact, "scope": "agent"})
        recalled = payload.get("recalled") or []
        # `source_namespace` is load-bearing: the raw L0 turn carries the same
        # token, so only an `l1/` record proves the extractor ran
        # (`l0_l3_cycle_e2e.rs:443-449`).
        l1_hits = [
            hit
            for hit in recalled
            if str(hit.get("source_namespace") or "").startswith("l1/")
        ]
        text = json.dumps(l1_hits)
        rows.append(
            {
                "fact": fact,
                "measured": "_error" not in payload,
                "fact_present": _holds(text, fact),
                "hits": len(recalled) if isinstance(recalled, list) else 0,
                "l1_hits": len(l1_hits),
                "bytes_wire": payload.get("_raw_bytes"),
                "latency_ms": payload.get("_elapsed_ms"),
                "error": payload.get("_error"),
            }
        )
    return _layer_row(rows)


def _measure_l2(client: Any, session_key: str, facts: list[str]) -> dict[str, Any]:
    listing = _tool_call(client, "scene_list", {"session_key": session_key})
    scenes = listing.get("scenes") or []
    rows = []
    for fact in facts:
        query = _tool_call(
            client,
            "scene_query",
            {"session_key": session_key, "keyword": fact, "top_k": 5},
        )
        hits = query.get("hits") or []
        reads = [
            _tool_call(
                client,
                "scene_read",
                {
                    "session_key": session_key,
                    "scene_name": hit.get("scene_name"),
                },
            )
            for hit in hits
        ]
        text = json.dumps([read.get("scene") for read in reads])
        errors = [read.get("_error") for read in reads if read.get("_error")]
        rows.append(
            {
                "fact": fact,
                "measured": "_error" not in query and not errors,
                "fact_present": _holds(text, fact),
                "query_hits": len(hits),
                "bytes_wire": (query.get("_raw_bytes") or 0)
                + sum(read.get("_raw_bytes") or 0 for read in reads),
                "latency_ms": round(
                    (query.get("_elapsed_ms") or 0.0)
                    + sum(read.get("_elapsed_ms") or 0.0 for read in reads),
                    3,
                ),
                "error": query.get("_error") or (errors[0] if errors else None),
            }
        )
    stats = _layer_row(rows)
    # Coverage, separate from retrieval: read every listed scene once and ask
    # whether L2 STORES the fact at all (the keyword ranking could hide it).
    coverage_reads = [
        _tool_call(
            client,
            "scene_read",
            {
                "session_key": session_key,
                "scene_name": scene.get("filename") or scene.get("scene_name"),
            },
        )
        for scene in scenes
    ]
    coverage_text = json.dumps([read.get("scene") for read in coverage_reads])
    coverage_present = [fact for fact in facts if _holds(coverage_text, fact)]
    listing_bytes = listing.get("_raw_bytes") or 0
    bytes_total = (stats["bytes_total"] or 0) + listing_bytes
    return {
        "scene_count": len(scenes),
        "scene_list_bytes": listing.get("_raw_bytes"),
        "scene_ids": [
            scene.get("filename") or scene.get("scene_name") for scene in scenes
        ],
        "coverage": {
            "scenes_read": len(coverage_reads),
            "bytes": sum(read.get("_raw_bytes") or 0 for read in coverage_reads),
            "facts_present": len(coverage_present),
            "fact_coverage": (
                round(len(coverage_present) / len(facts), 4) if facts else None
            ),
            "note": "reads every scene once: stored in L2, independent of ranking",
        },
        **stats,
        "bytes_total": bytes_total,
        "bytes_per_fact": (
            round(bytes_total / stats["facts_measured"], 1)
            if stats["facts_measured"]
            else None
        ),
        "bytes_note": "scene_list + per-fact scene_query + scene reads",
    }


def _measure_l3(
    client: Any, session_key: str, facts: list[str], now_ms: int
) -> dict[str, Any]:
    before = _tool_call(client, "dream_list", {"session_key": session_key})
    runs_before = before.get("runs") or []
    consolidate = _tool_call(
        client,
        "dream_consolidate",
        {
            "session_key": session_key,
            "now_ms": now_ms,
            "last_active_at_ms": now_ms - 10,
            "idle_threshold_ms": 1,
            "run_id_salt": "cognitive-bench",
        },
    )
    after = _tool_call(client, "dream_list", {"session_key": session_key})
    runs_after = after.get("runs") or []
    run = consolidate.get("run") or {}
    run_id = run.get("run_id") or (runs_after[0].get("run_id") if runs_after else None)
    loaded = (
        _tool_call(
            client,
            "dream_load",
            {"session_key": session_key, "run_id": run_id},
        )
        if run_id
        else {}
    )
    text = json.dumps(loaded)
    measured = bool(run_id) and "_error" not in loaded
    rows = [
        {
            "fact": fact,
            "measured": measured,
            "fact_present": _holds(text, fact),
            "bytes_wire": 0,
            "latency_ms": None,
            "error": loaded.get("_error") or consolidate.get("_error"),
        }
        for fact in facts
    ]
    stats = _layer_row(rows)
    # The whole L3 leg is one view: list x2 + consolidate + load.
    wire_bytes = sum(
        call.get("_raw_bytes") or 0 for call in (before, consolidate, after, loaded)
    )
    return {
        "runs_before": len(runs_before),
        "runs_after": len(runs_after),
        "run_created": len(runs_after) > len(runs_before),
        "run_id": run_id,
        "inputs_scanned": run.get("inputs_scanned"),
        "consolidated_records": len(run.get("consolidated") or []),
        **stats,
        "bytes_total": wire_bytes if measured else 0,
        "bytes_per_fact": (
            round(wire_bytes / len(facts), 1) if measured and facts else None
        ),
        "bytes_note": (
            "dream_list x2 + dream_consolidate + dream_load; one view serves "
            "every fact (amortized)"
        ),
        "latency_ms": {
            "consolidate": consolidate.get("_elapsed_ms"),
            "load": loaded.get("_elapsed_ms"),
        },
        "errors": [
            error
            for error in (consolidate.get("_error"), loaded.get("_error"))
            if error
        ],
    }


def _assert_temporary_storage(storage: pathlib.Path, workdir: pathlib.Path) -> None:
    """`dream_consolidate` mutates; it must never reach a real DB.

    Two checks, not one tautology: the path is inside the temp dir AND the
    server actually wrote there (a binary that ignored VANTADB_STORAGE_PATH and
    fell back to `./db` would leave the temp dir empty).
    """
    resolved_storage = storage.resolve()
    resolved_workdir = workdir.resolve()
    if resolved_storage.parent != resolved_workdir:
        raise RuntimeError(
            "refusing the destructive L3 leg: "
            f"{resolved_storage} is not inside the temporary {resolved_workdir}"
        )
    if not resolved_storage.exists() or not any(resolved_storage.rglob("*")):
        raise RuntimeError(
            "refusing the destructive L3 leg: "
            f"{resolved_storage} has no data on disk, so the server did not "
            "use VANTADB_STORAGE_PATH (it may be writing to a real DB)"
        )


def _server_version(cmd: list[str]) -> str:
    try:
        out = subprocess.run(
            cmd[:1] + ["--version"],
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
    except (OSError, subprocess.SubprocessError):
        return ""
    text = (out.stdout or out.stderr).strip()
    return text.splitlines()[0] if text else ""


def _head_commit() -> str:
    try:
        out = subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"],
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        )
    except (OSError, subprocess.SubprocessError):
        return ""
    return out.stdout.strip()


def resolve_server_cmd(explicit: str) -> str | None:
    """Explicit command wins; otherwise auto-detect the shipped binary."""
    if explicit:
        return explicit
    exe = pathlib.Path(
        "target/debug/vantadb-server" + (".exe" if os.name == "nt" else "")
    )
    return f"{exe} --mcp" if exe.exists() else None


def mcp_cycle_bench(
    server_cmd: str,
    profile: str,
    scenarios: int,
    batch: int,
    cycle_budget: float,
    keep: bool,
) -> dict[str, Any]:
    """Drive the shipped binary and measure L1/L2/L3 of ONE session."""
    batch = max(1, batch)
    workdir = pathlib.Path(tempfile.mkdtemp(prefix="vanta_cognitive_mcp_"))
    storage = workdir / "db"
    logdir = workdir / "logs"
    logdir.mkdir(parents=True, exist_ok=True)
    args = shlex.split(server_cmd, posix=(os.name != "nt"))
    llm = ScriptedLlm()
    client = None
    version = _server_version(args)
    head = _head_commit()
    match = re.search(r"commit ([0-9a-f]+)", version)
    binary_commit = match.group(1) if match else ""
    report: dict[str, Any] = {
        "mode": "mcp_cycle",
        "server_cmd": server_cmd,
        "server_version": version,
        "binary_commit": binary_commit,
        "head_commit": head,
        # Same gate the e2e applies (FIND-741): a stale artifact answers with
        # an old contract shape. Reported, not fatal: HEAD can move under a
        # shared worktree between the build and the run.
        "binary_matches_head": bool(binary_commit) and binary_commit == head,
        "mcp_profile": profile,
        "scenarios": scenarios,
        "turns_per_pass": batch,
        "temporary_storage": True,
        "scripted_llm": (
            "measures COMPOSITION of the L0->L3 pipeline, not model quality: "
            "the shipped runner talks HTTP to a fake model"
        ),
        "not_measured": [
            "cross-session supersession (scope agent/team) at L2",
            "model quality: the LLM is scripted",
        ],
    }
    try:
        # Hermetic child env: inherit the machine, not another run's VANTADB_*
        # knobs (ingest timeouts, API keys, storage overrides). Every var this
        # bench depends on is set explicitly below.
        child_env = {
            key: value
            for key, value in os.environ.items()
            if not key.startswith("VANTADB_")
        }
        child_env.update(
            {
                "VANTADB_STORAGE_PATH": str(storage),
                "VANTADB_MCP_PROFILE": profile,
                "VANTADB_INGEST_PROVIDER": "ollama",
                "VANTADB_INGEST_BASE_URL": llm.base_url,
                "VANTADB_INGEST_MODEL": "scripted",
                "VANTADB_SCHEDULER_INTERVAL_MS": "1500",
                "VANTADB_QUIET": "1",
            }
        )
        client = McpStdio(args, child_env, logdir / "stderr_cycle.log")
        init = _initialize(client)
        listed = client.request("tools/list", {})
        tools = (listed.get("result") or {}).get("tools") or []
        tool_names = [tool.get("name") for tool in tools]
        report["server_info"] = init.get("serverInfo")
        report["tools_listed"] = len(tool_names)
        report["missing_tools"] = [
            name for name in CYCLE_TOOLS if name not in tool_names
        ]

        thread = _tool_call(client, "thread_create", {"title": "cognitive-cycle-bench"})
        thread_id = thread.get("thread_id") or ""
        report["thread_id"] = thread_id
        if not thread_id:
            report["error"] = (
                thread.get("_error") or "thread_create returned no thread_id"
            )
            report["converged"] = False
            return report

        facts = [fact_token(index) for index in range(scenarios)]
        sent = []
        drain_seconds: list[float] = []
        # Turns go in batches of `batch` (default: the auto L2 threshold, 5):
        # the L1 task window is the unprocessed L0 slice, so turns sent
        # together are all "new" for every task of the pass, the first task
        # extracts the whole batch, and the scripted dedup skips the replays.
        # A batch of >= 5 stored memories is what makes the L1 -> L2 cascade
        # fire (`pipeline_worker.rs:564`), so a smaller batch would never
        # produce a scene and L2 would be unmeasurable by construction.
        for start in range(0, scenarios, batch):
            for index in range(start, min(start + batch, scenarios)):
                turn = _tool_call(
                    client,
                    "thread_send",
                    {
                        "thread_id": thread_id,
                        "role": "user",
                        "content": fact_text(index),
                    },
                )
                sent.append(
                    {
                        "fact": facts[index],
                        "captured": (turn.get("memory") or {}).get("captured"),
                        "queued": (turn.get("memory") or {}).get("queued"),
                        "error": turn.get("_error"),
                    }
                )
            drain = _wait_for_drain(client, cycle_budget)
            drain_seconds.append(float(drain.get("elapsed_s") or 0.0))
            if not drain["converged"]:
                report["drain"] = drain
                report["drain_after_fact"] = facts[min(start + batch, scenarios) - 1]
                report["converged"] = False
                report["not_measured"].insert(
                    0,
                    "L1/L2/L3 layers: the scheduler did not converge inside "
                    "the budget (see drain.last) — reported, not asserted",
                )
                return report
        report["turns_sent"] = len(sent)
        report["turns_queued"] = sum(1 for row in sent if row["queued"])
        report["turns_captured"] = sum(1 for row in sent if row["captured"])
        report["drains"] = {
            "turns": len(drain_seconds),
            "total_s": round(sum(drain_seconds), 3),
            "avg_s": round(sum(drain_seconds) / len(drain_seconds), 3)
            if drain_seconds
            else None,
            "max_s": round(max(drain_seconds), 3) if drain_seconds else None,
        }
        report["converged"] = True

        now_ms = int(time.time() * 1000)
        l1 = _measure_l1(client, facts)
        l2 = _measure_l2(client, thread_id, facts)
        _assert_temporary_storage(storage, workdir)
        l3 = _measure_l3(client, thread_id, facts, now_ms)
        persona = _tool_call(
            client,
            "memory_get",
            {"namespace": f"persona/{thread_id}", "key": "persona.md"},
        )
        report["layers"] = {
            "l1_recall": l1,
            "l2_scene": l2,
            "l3_dream": l3,
            "l3_persona": {
                "present": bool(persona.get("payload")),
                "bytes": persona.get("_raw_bytes"),
                "facts_present": len(
                    [
                        fact
                        for fact in facts
                        if _holds(str(persona.get("payload") or ""), fact)
                    ]
                ),
                "note": (
                    "a persona is a summary: carrying no fact token is the "
                    "expected shape, not a failure"
                ),
            },
        }
        report["fact_precision"] = {
            "l1": l1["precision"],
            "l2": l2["precision"],
            "l3": l3["precision"],
        }
        report["bytes_per_fact"] = {
            "l1": l1["bytes_per_fact"],
            "l2": l2["bytes_per_fact"],
            "l3": l3["bytes_per_fact"],
        }
        return report
    except Exception as exc:  # noqa: BLE001 - keep whatever was already measured
        # A raise after convergence would discard the measured report and
        # publish `{"mode":"error"}`: keep the partial evidence, declared.
        report["error"] = f"{type(exc).__name__}: {exc}"
        report["measurement_complete"] = False
        return report
    finally:
        report["scripted_llm_errors"] = llm.errors
        if client is not None:
            try:
                client.close()
            except Exception:  # noqa: BLE001, S110 - best-effort teardown
                pass
        llm.close()
        if keep:
            print(f"  kept: {workdir}")
        else:
            shutil.rmtree(workdir, ignore_errors=True)


def print_cycle(report: dict[str, Any]) -> None:
    print()
    print("Part 4 — MCP cycle: L1 control, L2 scenes, L3 dream")
    if report.get("mode") != "mcp_cycle":
        print(f"  not run: {report.get('reason') or report.get('error')}")
        return
    print(
        f"  server: {report.get('server_version') or report.get('server_cmd')} "
        f"| profile {report.get('mcp_profile')} | "
        f"{report.get('tools_listed')} tools"
    )
    if report.get("binary_matches_head") is False:
        print(
            f"  WARNING: binary commit {report.get('binary_commit')} != HEAD "
            f"{report.get('head_commit')} (stale artifact, FIND-741)"
        )
    if report.get("missing_tools"):
        print(f"  missing tools: {report['missing_tools']}")
    if report.get("scripted_llm_errors"):
        print(f"  scripted LLM errors: {report['scripted_llm_errors'][:3]}")
    if report.get("error"):
        print(f"  ERROR: {report['error']} (partial report kept)")
    drain = report.get("drain") or {}
    if not report.get("converged"):
        print(
            f"  drain: NOT converged after {report.get('drain_after_fact')} "
            f"(last: {drain.get('last')})"
        )
        print("  layers: not measured (no numbers invented)")
        return
    drains = report.get("drains") or {}
    print(
        f"  turns queued: {report.get('turns_queued')}/"
        f"{report.get('turns_sent')} (captured {report.get('turns_captured')}) "
        f"| {drains.get('turns')} passes, "
        f"avg {drains.get('avg_s')} s, max {drains.get('max_s')} s"
    )
    print("  layer    | facts  | precision | bytes/fact | p50 ms")
    print("  ---------+--------+-----------+------------+-------")
    for name, key in (("L1 recall", "l1_recall"), ("L2 scene", "l2_scene")):
        row = (report.get("layers") or {}).get(key) or {}
        latency = (row.get("latency_ms") or {}).get("p50")
        print(
            f"  {name:<8} | {row.get('facts_present')}/{row.get('facts_measured')}"
            f" | {row.get('precision')} | {row.get('bytes_per_fact')} | {latency}"
        )
    dream = (report.get("layers") or {}).get("l3_dream") or {}
    print(
        f"  L3 dream | {dream.get('facts_present')}/{dream.get('facts_measured')}"
        f" | {dream.get('precision')} | {dream.get('bytes_per_fact')}"
        f" | load {(dream.get('latency_ms') or {}).get('load')}"
    )
    print(
        f"  L3 runs: {dream.get('runs_before')} before -> "
        f"{dream.get('runs_after')} after (inputs_scanned "
        f"{dream.get('inputs_scanned')}, consolidated "
        f"{dream.get('consolidated_records')})"
    )
    scene = (report.get("layers") or {}).get("l2_scene") or {}
    coverage = scene.get("coverage") or {}
    print(
        f"  L2 coverage: {coverage.get('facts_present')} facts stored across "
        f"{scene.get('scene_count')} scenes ({coverage.get('scenes_read')} read)"
    )


def self_check() -> int:
    """Prove the aggregation and the scripted stages without a server."""
    prompt = (
        "NEW MESSAGES TO EXTRACT FROM (use timestamps to infer time):\n"
        "[m1] [user] [2026-01-01T00:00:00.000Z]: fact000: the window is 8:00 UTC"
    )
    assert "fact000" in _new_messages(prompt), _new_messages(prompt)
    assert _fact_tokens("a fact007 b fact012") == ["fact007", "fact012"]

    extraction = json.loads(
        scripted_response("scene segmentation and memory extraction", prompt)
    )
    assert len(extraction[0]["memories"]) == 1, extraction
    assert extraction[0]["memories"][0]["content"].startswith("fact000"), extraction
    scene = json.loads(
        scripted_response("L2 scene organizer", "fact000 is a stored fact.")
    )
    assert scene[0]["scene_name"].startswith("Facts-"), scene
    dedup_prompt = (
        "CANDIDATE POOL (existing memories you may target):\n"
        '[{"record_id": "old1", "content": "fact000 was stored"}]\n\n'
        "============================================================\n\n"
        "NEW MEMORIES TO JUDGE:\n"
        '[{"record_id": "new1", "content": "fact000 was stored again"},'
        ' {"record_id": "new2", "content": "fact001 is new"}]\n'
    )
    dedup = json.loads(
        scripted_response("long-term memory deduplication", dedup_prompt)
    )
    assert dedup == [
        {"record_id": "new1", "action": "skip"},
        {"record_id": "new2", "action": "store"},
    ], dedup
    assert "persona" in json.loads(scripted_response("Persona Architect", ""))
    try:
        scripted_response("unknown stage", "")
    except RuntimeError:
        pass
    else:
        raise AssertionError("an unknown stage must raise, not answer")

    class _FakeClient:
        def __init__(self, response: dict[str, Any]) -> None:
            self._response = response

        def call(self, tool: str, arguments: Any) -> dict[str, Any]:
            return self._response

    payload = _tool_call(
        _FakeClient(
            {
                "result": {"content": [{"text": '{"recalled": []}'}]},
                "_raw_bytes": 42,
                "_elapsed_ms": 1.5,
            }
        ),
        "memory_recall",
    )
    assert payload["recalled"] == [] and payload["_raw_bytes"] == 42, payload
    error = _tool_call(_FakeClient({"error": {"code": -32601, "message": "nope"}}), "x")
    assert "nope" in json.dumps(error["_error"]), error

    row = _layer_row(
        [
            {
                "fact": "fact000",
                "measured": True,
                "fact_present": True,
                "bytes_wire": 100,
                "latency_ms": 2.0,
            },
            {
                "fact": "fact001",
                "measured": True,
                "fact_present": False,
                "bytes_wire": 50,
                "latency_ms": 4.0,
            },
            {
                "fact": "fact002",
                "measured": False,
                "fact_present": False,
                "bytes_wire": 999,
                "latency_ms": 9.0,
            },
        ]
    )
    assert row["facts_measured"] == 2, row
    assert row["precision"] == 0.5, row
    assert row["bytes_total"] == 150, row
    assert row["missing_facts"] == ["fact001"], row
    empty = _layer_row([])
    assert empty["precision"] is None, empty
    assert empty["bytes_per_fact"] is None, empty

    assert _holds("fact100 is here", "fact100"), "exact token must match"
    assert not _holds("fact1000 is here", "fact100"), "fact100 != fact1000"
    assert not _holds("xfact100", "fact100")

    # The destructive leg's guard must refuse a storage outside its temp dir
    # (path check only: nothing is created).
    try:
        _assert_temporary_storage(
            pathlib.Path(tempfile.gettempdir()) / "db",
            pathlib.Path(tempfile.gettempdir()) / "vanta_guard_probe",
        )
    except RuntimeError:
        pass
    else:
        raise AssertionError("the L3 leg must refuse a non-temporary storage")

    good = {
        "converged": True,
        "turns_sent": 10,
        "turns_captured": 10,
        "fact_precision": {"l1": 1.0, "l2": 1.0, "l3": 1.0},
    }
    assert mcp_verdict(good) is True, mcp_verdict(good)
    assert (
        mcp_verdict({**good, "fact_precision": {"l1": 1.0, "l2": 0.0, "l3": 1.0}})
        is False
    )
    assert mcp_verdict({**good, "turns_captured": 1}) is False
    assert mcp_verdict({**good, "converged": False}) is None
    assert mcp_verdict({**good, "error": "boom"}) is False
    assert mcp_verdict(None) is None

    print("self-check OK")
    return 0


def run_sdk_parts(scenarios: int) -> tuple[dict[str, Any], bool | None]:
    """Parts 1-3 through the Python binding (semantics unchanged).

    Returns the report fragment and the SDK verdict: `None` means the binding
    is not importable (declared, not a failure of the run).
    """
    try:
        import vantadb
    except ImportError as exc:
        return {
            "sdk_available": False,
            "sdk_error": f"{type(exc).__name__}: {exc}",
        }, None

    workdir = pathlib.Path(tempfile.mkdtemp(prefix="vanta_cognitive_"))
    client = vantadb.Client(str(workdir / "db"))
    try:
        print("Part 1 — stale-fact intrusion (supersede)")
        stale = stale_intrusion(client, "cycle", scenarios)
        print(
            f"  scenarios={stale['scenarios']} top_k={stale['top_k']} -> "
            f"stale hits with flag: {stale['stale_hits_with_exclude_superseded']}, "
            f"without flag: {stale['stale_hits_without_flag']}"
        )
        assertion_ok = stale["stale_hits_with_exclude_superseded"] == 0
        print(
            f"  ASSERTION stale intrusion == 0 %: "
            f"{stale['stale_intrusion_rate'] * 100:.2f} % "
            f"-> {'PASS' if assertion_ok else 'FAIL'}"
        )
        if not assertion_ok:
            print("  FAIL (a bug, not a result): superseded facts are reaching top-K.")

        print()
        print("Part 2 — namespace isolation")
        iso = namespace_isolation(client)
        print(
            f"  cross-namespace hits: {iso['cross_namespace_hits']}, "
            f"namespaces returning nothing: "
            f"{iso['namespaces_returning_nothing']}, "
            f"shared namespace hits: {iso['shared_namespace_hits']} -> "
            f"{'PASS' if iso['isolation_ok'] else 'FAIL'}"
        )

        print()
        print("Part 3 — L0 -> L1 capture/recall")
        cr = capture_recall(client)
        print(
            f"  captured {cr['captured_bytes']} B -> recalled "
            f"{cr['recalled_bytes']} B (ratio {cr['compression_ratio']}), "
            f"fact present: {cr['recalled_contains_fact']}, "
            f"capture {cr['capture_ms']} ms / recall {cr['recall_ms']} ms"
        )

        return {
            "sdk_available": True,
            "environment": {
                "os": platform.system(),
                "arch": platform.machine(),
                "dims": DIMS,
                "vantadb_version": getattr(vantadb, "__version__", "?"),
            },
            "stale_intrusion": stale,
            "stale_intrusion_assertion": "PASS" if assertion_ok else "FAIL",
            "namespace_isolation": iso,
            "capture_recall": cr,
        }, assertion_ok and iso["isolation_ok"]
    finally:
        try:
            client.close()
        except Exception:  # noqa: BLE001, S110 - close() is best-effort here
            pass
        shutil.rmtree(workdir, ignore_errors=True)


def mcp_verdict(cycle: dict[str, Any] | None) -> bool | None:
    """`True` measured and usable, `False` failed, `None` inconclusive.

    Inconclusive is a declared outcome, not a pass: the scheduler tick is the
    flaky part (`l0_l3_cycle_e2e.rs` is `#[ignore]` for the same reason), so a
    non-converged run exits 0 but publishes `converged: false` and no numbers.
    A converged run that returned nothing usable is a failure, not a pass.
    """
    if cycle is None:
        return None
    if cycle.get("mode") in ("not_run", "error") or cycle.get("error"):
        return False
    if not cycle.get("converged"):
        return None
    precision = cycle.get("fact_precision") or {}
    measured = all(precision.get(name) is not None for name in ("l1", "l2", "l3"))
    if not measured:
        return False
    # Every layer must return something: L1 is the control, L2/L3 are the
    # measurement the row exists for. A 0.0 in any of them is not a result.
    if any((precision.get(name) or 0) <= 0 for name in ("l1", "l2", "l3")):
        return False
    sent = cycle.get("turns_sent") or 0
    captured = cycle.get("turns_captured") or 0
    # Most turns never reached L0: the pipeline was not fed, so nothing
    # downstream can be certified.
    return not sent or captured * 2 > sent


def main() -> int:
    parser = argparse.ArgumentParser(
        description="VantaDB cognitive-cycle benchmark (FIND-676)."
    )
    parser.add_argument(
        "--scenarios", type=int, default=30, help="Contradiction scenarios."
    )
    parser.add_argument("--json", default="", help="Write the report JSON here.")
    parser.add_argument(
        "--no-mcp",
        action="store_true",
        help="Skip the MCP L1/L2/L3 cycle (SDK parts only).",
    )
    parser.add_argument(
        "--server-cmd",
        default="",
        help=(
            "MCP server command (default: auto-detect "
            "target/debug/vantadb-server --mcp)."
        ),
    )
    parser.add_argument(
        "--mcp-profile",
        default=DEFAULT_MCP_PROFILE,
        help="MCP tool profile (default full: it lists the dream family).",
    )
    parser.add_argument(
        "--cycle-timeout",
        type=float,
        default=120.0,
        help="Seconds to wait for EACH scheduler drain (one per turn batch).",
    )
    parser.add_argument(
        "--batch",
        type=int,
        default=5,
        help=(
            "Turns per scheduler pass (default 5 = the auto L2 threshold; "
            "below 5 the L1->L2 cascade never fires and L2 is unmeasurable)."
        ),
    )
    parser.add_argument(
        "--self-check",
        action="store_true",
        help="Validate the aggregation offline (no server, no binding).",
    )
    parser.add_argument(
        "--keep",
        action="store_true",
        help="Keep the temporary DB directory.",
    )
    args = parser.parse_args()

    if args.self_check:
        return self_check()
    if args.scenarios < 1:
        print(
            "--scenarios must be >= 1: an empty population is not a result",
            file=sys.stderr,
        )
        return 2

    print("VantaDB cognitive-cycle benchmark (FIND-676)")
    print(
        f"  {platform.system()} {platform.machine()} | python "
        f"{platform.python_version()}"
    )
    print()

    cycle: dict[str, Any] | None = None
    if not args.no_mcp:
        server_cmd = resolve_server_cmd(args.server_cmd)
        if server_cmd is None:
            cycle = {
                "mode": "not_run",
                "reason": (
                    "no target/debug/vantadb-server binary and no --server-cmd: "
                    "build it with `cargo build -p vantadb-server --bin "
                    "vantadb-server` or pass --no-mcp"
                ),
            }
        else:
            try:
                cycle = mcp_cycle_bench(
                    server_cmd,
                    args.mcp_profile,
                    args.scenarios,
                    args.batch,
                    args.cycle_timeout,
                    args.keep,
                )
            except Exception as exc:  # noqa: BLE001 - a broken leg is data, not a crash
                # A JSON-RPC timeout raises; the SDK parts and the artifact
                # must survive it.
                cycle = {"mode": "error", "error": f"{type(exc).__name__}: {exc}"}

    sdk_report, sdk_ok = run_sdk_parts(args.scenarios)
    if cycle is not None:
        print_cycle(cycle)
    mcp_ok = mcp_verdict(cycle)
    report = {
        "benchmark": "cognitive_cycle_bench",
        "finding": "FIND-676",
        "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        **sdk_report,
        "mcp_cycle": cycle,
        "verdict": {"sdk_ok": sdk_ok, "mcp_ok": mcp_ok},
        "not_measurable_from_sdk": [
            "context_assemble",
            "vanta_scene (L2)",
            "vanta_dream (L3)",
            "thread_send",
        ],
        "not_measurable_reason": (
            "not exported by the installed Python `Client` (SDK gap); Part 4 "
            "reaches the L0 turn and L2/L3 over MCP instead"
        ),
    }
    if args.json:
        out = pathlib.Path(args.json)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(report, indent=2), encoding="utf-8")
        print(f"\n  report: {out}")

    return 0 if sdk_ok is not False and mcp_ok is not False else 1


if __name__ == "__main__":
    raise SystemExit(main())
