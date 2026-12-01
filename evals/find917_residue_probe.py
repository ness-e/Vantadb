#!/usr/bin/env python3
"""FIND-917 residue probe: what is left after the rank-order hydration cut.

`FIND-917` reports the soak at 8.66x/8.73x against a <=2x bar, and names the
residue as "`records_for_namespace` O(namespace)". This probe tests that claim
without touching the engine, by exploiting the gate itself.

`filter_probe_is_wasteful` (src/sdk/search/vector.rs) skips the probe when the
count of index entries under `namespace|field|value` clears
`top_k.max(32) * 4`. So the SAME corpus size can be measured with the probe paid
or skipped, purely by changing how many sessions the keys are spread over:

  * `spread`  — the soak shape: N keys over 5 sessions. count ~= N/5 -> the
                gate stays CLOSED, the probe (+ `records_for_namespace`) is paid.
  * `single`  — the same N keys, all in one session. count = N -> the gate OPENS,
                the probe is skipped, `matching_records` is never materialized.

Both sides have the same namespace population, the same flat ANN scan and the
same page size, so `spread - single` at a fixed N is the cost of the probe path
and nothing else. If that delta is small, the residue is NOT the probe and
"make `records_for_namespace` cheaper" cannot close the gap.

    python evals/find917_residue_probe.py --keys 105 315 --queries 20
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import pathlib
import random
import shutil
import statistics
import tempfile
import time

DIMS = 384
NAMESPACE = "engineering_agent_memory"
SESSIONS = ["session_arch", "session_perf", "session_sec", "session_ui", "session_db"]
TOPICS = ["Architecture", "Performance", "Security", "UI Tokens", "Database WAL"]
COMPONENTS = ["MemoryCoordinator", "PartitionManager", "ShreddingStore", "HnswGraphIndex"]
PATTERNS = ["FastGate filter", "Write-Ahead Log", "LSM Compactor", "RRF Fusion"]


def deterministic_vector(seed_text: str, dims: int = DIMS) -> list[float]:
    """Same generator soak_test.py uses: sha256-seeded gauss, unit normalised."""
    raw = hashlib.sha256(seed_text.encode("utf-8")).digest()
    rng = random.Random(int.from_bytes(raw[:8], byteorder="big"))
    vec = [rng.gauss(0.0, 1.0) for _ in range(dims)]
    norm = math.sqrt(sum(x * x for x in vec)) or 1.0
    return [x / norm for x in vec]


def p50(values: list[float]) -> float:
    return round(statistics.median(values), 3) if values else 0.0


def p95(values: list[float]) -> float:
    if not values:
        return 0.0
    ordered = sorted(values)
    idx = max(0, min(math.ceil(0.95 * len(ordered)) - 1, len(ordered) - 1))
    return round(ordered[idx], 3)


def fill(client, turns: int, layout: str) -> None:
    """Write `turns` keys. `spread` rotates the 5 soak sessions; `single` uses one."""
    for turn in range(1, turns + 1):
        sess_idx = (turn - 1) % len(SESSIONS)
        sid = SESSIONS[sess_idx] if layout == "spread" else SESSIONS[0]
        topic = TOPICS[sess_idx]
        text = (
            f"[{sid} t={turn}] {COMPONENTS[turn % len(COMPONENTS)]} changes "
            f"{PATTERNS[turn % len(PATTERNS)]} parameter to {16 + (turn % 8192)}"
        )
        client.put(
            NAMESPACE,
            f"ep_{sid}_t{turn:04d}",
            text,
            metadata={
                "session_id": sid,
                "turn": turn,
                "topic": topic,
                "layer": "L1",
                "lead": "Alice",
            },
            vector=deterministic_vector(f"{topic}:{text}"),
        )
    client.flush()


def measure(client, queries: int, sid: str) -> dict[str, float]:
    """Time each variant over the same query set (median of the per-query times)."""
    variants: dict[str, list[float]] = {
        "hybrid": [],
        "vec_k10_filtered": [],
        "vec_k40_filtered": [],
        "vec_k10_nofilter": [],
        "vec_k40_nofilter": [],
    }
    for qi in range(queries):
        text = f"{COMPONENTS[qi % len(COMPONENTS)]} {PATTERNS[qi % len(PATTERNS)]}"
        q_vec = deterministic_vector(f"{TOPICS[0]}:{text}")
        cases = {
            "hybrid": dict(
                text_query=text, filters={"session_id": sid}, top_k=10,
                exclude_superseded=True,
            ),
            "vec_k10_filtered": dict(filters={"session_id": sid}, top_k=10),
            "vec_k40_filtered": dict(filters={"session_id": sid}, top_k=40),
            "vec_k10_nofilter": dict(top_k=10),
            "vec_k40_nofilter": dict(top_k=40),
        }
        for name, kwargs in cases.items():
            t0 = time.perf_counter()
            client.search(NAMESPACE, q_vec, **kwargs)
            variants[name].append((time.perf_counter() - t0) * 1000.0)
    return {name: p50(vals) for name, vals in variants.items()}, {
        name: p95(vals) for name, vals in variants.items()
    }


def run(turns: int, queries: int, layout: str) -> dict:
    import vantadb

    d = tempfile.mkdtemp(prefix=f"f917res_{layout}_")
    client = vantadb.Client(str(pathlib.Path(d)))
    try:
        fill(client, turns, layout)
        keys = int(client.count(NAMESPACE))
        sid = SESSIONS[0]
        med, p95s = measure(client, queries, sid)
        return {"layout": layout, "turns": turns, "live_keys": keys, "p50_ms": med, "p95_ms": p95s}
    finally:
        client.close()
        shutil.rmtree(d, ignore_errors=True)


def main() -> int:
    ap = argparse.ArgumentParser(description="FIND-917 residue probe.")
    ap.add_argument("--keys", type=int, nargs="+", default=[105, 315])
    ap.add_argument("--queries", type=int, default=20)
    ap.add_argument("--out", default="evals/results/find917_residue.json")
    args = ap.parse_args()

    rows = []
    for turns in args.keys:
        for layout in ("spread", "single"):
            row = run(turns, args.queries, layout)
            rows.append(row)
            print(
                f"{layout:6s} turns={turns:4d} keys={row['live_keys']:4d} "
                + " ".join(f"{k}={v:.3f}" for k, v in row["p50_ms"].items())
            )

    # `gate_delta` = what the probe path costs at a FIXED corpus size.
    print("\ngate_delta (spread - single, same keys) — the probe path and nothing else:")
    for turns in args.keys:
        pair = {r["layout"]: r for r in rows if r["turns"] == turns}
        if len(pair) < 2:
            continue
        s, g = pair["single"], pair["spread"]
        delta = {k: round(g["p50_ms"][k] - s["p50_ms"][k], 3) for k in g["p50_ms"]}
        print(f"  turns={turns:4d} keys={g['live_keys']:4d} " + " ".join(
            f"{k}={v:+.3f}" for k, v in delta.items()
        ))

    out = pathlib.Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(rows, indent=1), encoding="utf-8")
    print(f"\n-> {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
