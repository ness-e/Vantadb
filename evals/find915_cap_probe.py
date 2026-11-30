#!/usr/bin/env python3
"""FIND-915 probe: does the cardinality cap close the FIND-906 gate?

`cap_cardinality` (`src/storage/engine/insert.rs`) drops the field with the
FEWEST distinct values once `cardinality_stats` holds more than
`MAX_CARDINALITY_PAIRS = 10_000` pairs. `FIELD_NAMESPACE` has exactly one value,
so it is the first field evicted — and the FIND-906 gate used to read
`stats[FIELD_NAMESPACE].len() == 1` to decide whether the cardinality stats
describe a single namespace. Evicted field -> `map_or(0)` -> `0 != 1` -> the
gate closes forever, in exactly the stores that need it most.

The cap counts PAIRS, not keys, and a field stops growing at 100 distinct
values, so the only way to cross 10 000 pairs is a wide record shape (100+
distinct metadata fields). This probe isolates that:

  * `narrow`     — 2 metadata fields: few pairs, cap never fires;
  * `wide_under` — 80 distinct fields x 100 values ≈ 8 000 pairs: still under;
  * `wide_over`  — 110 distinct fields x 100 values ≈ 11 000 pairs: cap fires.

Same corpus size, same query, same index. If `wide_over` is dramatically slower
than `wide_under`, the difference is the gate being closed by the cap — not the
record shape (both are wide, so hydration cost is comparable).

Usage:
    python evals/find915_cap_probe.py --keys 2000 --queries 20
    python evals/find915_cap_probe.py --keys 10000 --queries 10 --json out.json
"""

import argparse
import json
import pathlib
import platform
import shutil
import statistics
import tempfile
import time
from typing import Any

DIMS = 64
NAMESPACE = "probe"
COMPONENTS = ["MemoryCoordinator", "PartitionManager", "ShreddingStore", "HnswGraphIndex"]
PATTERNS = ["FastGate filter", "Write-Ahead Log", "LSM Compactor", "RRF Fusion"]

# Distinct metadata fields per layout. A field holds at most 100 distinct values
# (`bump_val_map`), so pairs ≈ fields x 100.
LAYOUTS = {"narrow": 0, "wide_under": 80, "wide_over": 110}


def deterministic_vector(seed_text: str, dims: int = DIMS) -> list[float]:
    """Same generator as `search_scaling_probe.py`: reproducible, no numpy."""
    import hashlib
    import math

    h = hashlib.sha256(seed_text.encode("utf-8")).digest()
    vals: list[float] = []
    while len(vals) < dims:
        for i in range(0, len(h), 4):
            chunk = h[i : i + 4]
            if len(chunk) < 4:
                break
            vals.append((int.from_bytes(chunk, "big") / 0xFFFFFFFF) * 2.0 - 1.0)
            if len(vals) >= dims:
                break
        h = hashlib.sha256(h).digest()
    norm = math.sqrt(sum(v * v for v in vals)) or 1.0
    return [v / norm for v in vals]


def percentile(values: list[float], p: float) -> float:
    if not values:
        return 0.0
    s = sorted(values)
    k = (len(s) - 1) * p
    lo, hi = __import__("math").floor(k), __import__("math").ceil(k)
    if lo == hi:
        return round(s[int(k)], 4)
    return round(s[lo] * (hi - k) + s[hi] * (k - lo), 4)


def metadata_for(i: int, wide_fields: int) -> dict[str, Any]:
    meta: dict[str, Any] = {"session_id": "s1", "turn": i}
    for k in range(wide_fields):
        meta[f"f{k:03d}"] = f"v{i % 100:02d}"
    return meta


def timed_queries(client, n_queries: int, filtered: bool) -> list[float]:
    """Time `n_queries` hybrid searches; `filtered=False` drops the filter.

    Both variants keep `text_query`, so the BM25 leg is equal on both sides and
    the delta isolates what the filter adds — the selectivity probe, when the
    gate of FIND-906 is closed.
    """
    latencies: list[float] = []
    for q in range(n_queries):
        q_text = f"{COMPONENTS[q % len(COMPONENTS)]} {PATTERNS[q % len(PATTERNS)]}"
        kwargs = {"filters": {"session_id": "s1"}} if filtered else {}
        t0 = time.perf_counter()
        client.search(
            NAMESPACE,
            deterministic_vector(q_text),
            text_query=q_text,
            top_k=10,
            exclude_superseded=True,
            **kwargs,
        )
        latencies.append((time.perf_counter() - t0) * 1000.0)
    return latencies


def measure(n_keys: int, n_queries: int, layout: str, warmup: int = 5) -> dict[str, Any]:
    import vantadb

    wide_fields = LAYOUTS[layout]
    temp_dir = tempfile.mkdtemp(prefix=f"vantadb_f915_{layout}_{n_keys}_")
    client = vantadb.Client(str(pathlib.Path(temp_dir)))
    try:
        for i in range(n_keys):
            text = (
                f"[s1 t={i}] {COMPONENTS[i % len(COMPONENTS)]} changes "
                f"{PATTERNS[i % len(PATTERNS)]} parameter to {16 + (i % 8192)}"
            )
            client.put(
                NAMESPACE,
                f"k_{i:06d}",
                text,
                metadata=metadata_for(i, wide_fields),
                vector=deterministic_vector(text),
            )
        client.flush()

        # Cold first hits on a real (fjall) directory dominate a short sample:
        # warm both variants before timing, or the p50 measures the page cache.
        timed_queries(client, warmup, True)
        timed_queries(client, warmup, False)

        filtered = timed_queries(client, n_queries, True)
        unfiltered = timed_queries(client, n_queries, False)

        p50_filtered = percentile(filtered, 0.50)
        p50_unfiltered = percentile(unfiltered, 0.50)
        return {
            "layout": layout,
            "wide_fields": wide_fields,
            "n_keys": n_keys,
            "n_queries": n_queries,
            "p50_ms": p50_filtered,
            "p95_ms": percentile(filtered, 0.95),
            "p50_nofilter_ms": p50_unfiltered,
            "probe_cost_ms": round(p50_filtered - p50_unfiltered, 3),
        }
    finally:
        client.close()
        shutil.rmtree(temp_dir, ignore_errors=True)


def main() -> int:
    import vantadb

    ap = argparse.ArgumentParser(description="FIND-915 cardinality-cap probe.")
    ap.add_argument("--keys", type=int, default=2000, help="Keys per layout.")
    ap.add_argument("--queries", type=int, default=20, help="Searches timed per layout.")
    ap.add_argument("--warmup", type=int, default=5, help="Untimed searches per variant.")
    ap.add_argument("--layouts", nargs="+", default=list(LAYOUTS), choices=list(LAYOUTS))
    ap.add_argument("--json", type=str, default="", help="Write the report here.")
    args = ap.parse_args()

    print("VantaDB cardinality-cap probe (FIND-915)")
    print(
        f"  vantadb {getattr(vantadb, '__version__', '?')} | "
        f"{platform.system()} {platform.machine()}"
    )
    print(f"  keys={args.keys} queries={args.queries} warmup={args.warmup}")
    print()
    print("layout      | fields | p50 filt | p50 nofilt | probe cost")
    print("------------+--------+----------+------------+-----------")

    rows: list[dict[str, Any]] = []
    for layout in args.layouts:
        row = measure(args.keys, args.queries, layout, args.warmup)
        rows.append(row)
        print(
            f"{layout:11s} | {row['wide_fields']:6d} | {row['p50_ms']:8.3f} | "
            f"{row['p50_nofilter_ms']:10.3f} | {row['probe_cost_ms']:8.3f} ms"
        )

    by_layout = {r["layout"]: r for r in rows}
    ratio = None
    if "wide_under" in by_layout and "wide_over" in by_layout:
        under, over = by_layout["wide_under"]["p50_ms"], by_layout["wide_over"]["p50_ms"]
        ratio = round(over / under, 3) if under else None
        print()
        print(f"  wide_over / wide_under (p50): {ratio}x")
    print()

    report = {
        "benchmark": "find915_cap_probe",
        "finding": "FIND-915",
        "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "environment": {
            "os": platform.system(),
            "arch": platform.machine(),
            "dims": DIMS,
            "vantadb_version": getattr(vantadb, "__version__", "?"),
        },
        "rows": rows,
        "wide_over_vs_wide_under_p50": ratio,
    }
    if args.json:
        out = pathlib.Path(args.json)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(report, indent=2), encoding="utf-8")
        print(f"  reporte: {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
