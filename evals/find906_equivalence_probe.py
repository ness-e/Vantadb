#!/usr/bin/env python3
"""FIND-906 equivalence probe: does skipping the selectivity probe move a hit?

`vector_memory_search` used to hydrate + sort the whole namespace on every
filtered query just to decide whether to commute to `exact_scan`. FIND-906 skips
that hydration when the planner's cardinality stats are a measurement of the
same population (single namespace, one tracked scalar field) and the estimated
match count clears the commutation bound with margin.

This probe is the evidence for the claim "the returned page does not change".
It dumps `(key, score)` for a fixed query set on a fixed corpus, under the two
layouts that matter:

  * `single_ns`  — one namespace: the skip is ACTIVE (this is the fast path the
    change buys, and the one that must not move a hit);
  * `two_ns`     — two namespaces with the same field, one tiny and one large:
    the estimate is namespace-blind there, so the skip must stay CLOSED
    (P2-01 H1: the population mismatch). Results must still match.

Run it once per build and diff the JSON:

    python evals/find906_equivalence_probe.py --out before.json
    python evals/find906_equivalence_probe.py --out after.json
    # sha256 of both files must be equal
"""

import argparse
import hashlib
import json
import math
import pathlib
import shutil
import tempfile

DIMS = 64
COMPONENTS = ["MemoryCoordinator", "PartitionManager", "ShreddingStore", "HnswGraphIndex"]
PATTERNS = ["FastGate filter", "Write-Ahead Log", "LSM Compactor", "RRF Fusion"]
QUERIES = 20


def deterministic_vector(seed_text: str, dims: int = DIMS) -> list[float]:
    """Same generator as `search_scaling_probe.py`: reproducible, no numpy."""
    h = hashlib.sha256(seed_text.encode("utf-8")).digest()
    vals: list[float] = []
    while len(vals) < dims:
        for i in range(0, len(h), 4):
            chunk = h[i:i + 4]
            if len(chunk) < 4:
                break
            vals.append((int.from_bytes(chunk, "big") / 0xFFFFFFFF) * 2.0 - 1.0)
            if len(vals) >= dims:
                break
        h = hashlib.sha256(h).digest()
    norm = math.sqrt(sum(v * v for v in vals)) or 1.0
    return [v / norm for v in vals]


def fill(client, namespace: str, n_keys: int, tag: str) -> None:
    for i in range(n_keys):
        text = (
            f"[{tag} t={i}] {COMPONENTS[i % len(COMPONENTS)]} changes "
            f"{PATTERNS[i % len(PATTERNS)]} parameter to {16 + (i % 8192)}"
        )
        client.put(
            namespace,
            f"k_{i:06d}",
            text,
            metadata={"session_id": tag, "tag": tag, "turn": i},
            vector=deterministic_vector(text),
        )
    client.flush()


def dump(client, namespace: str, tag: str, layout: str) -> list[dict]:
    cases = []
    for qi in range(QUERIES):
        text = f"{COMPONENTS[qi % len(COMPONENTS)]} {PATTERNS[qi % len(PATTERNS)]}"
        q_vec = deterministic_vector(f"{tag}:{text}")
        for case, kwargs in (
            ("hybrid_all", dict(text_query=text, filters={"session_id": tag}, top_k=10)),
            ("vector_all", dict(filters={"session_id": tag}, top_k=10)),
            ("vector_nofilter", dict(top_k=10)),
            # narrow: one record matches → the commutation to exact_scan must
            # stay reachable (the skip is supposed to stay closed here)
            ("hybrid_narrow", dict(text_query=text, filters={"tag": tag, "turn": qi}, top_k=5)),
        ):
            hits = client.search(
                namespace, q_vec, exclude_superseded=True, **kwargs
            )
            cases.append(
                {
                    "layout": layout,
                    "case": case,
                    "q": qi,
                    "hits": [
                        [
                            h["key"] if isinstance(h, dict) else h.key,
                            round(float(h["score"] if isinstance(h, dict) else h.score), 6),
                        ]
                        for h in hits
                    ],
                }
            )
    return cases


def main() -> int:
    ap = argparse.ArgumentParser(description="FIND-906 equivalence probe.")
    ap.add_argument("--out", required=True, help="JSON dump path.")
    ap.add_argument("--keys", type=int, default=500, help="Keys per namespace.")
    args = ap.parse_args()

    import vantadb

    cases: list[dict] = []

    # layout 1: one namespace — the skip is active
    d = tempfile.mkdtemp(prefix="f906eq_single_")
    client = vantadb.Client(str(pathlib.Path(d)))
    try:
        fill(client, "single", args.keys, "s1")
        cases += dump(client, "single", "s1", "single_ns")
    finally:
        client.close()
        shutil.rmtree(d, ignore_errors=True)

    # layout 2: two namespaces, same field — namespace-blind estimate, skip
    # must stay closed
    d = tempfile.mkdtemp(prefix="f906eq_two_")
    client = vantadb.Client(str(pathlib.Path(d)))
    try:
        fill(client, "small", 40, "shared")
        fill(client, "large", args.keys, "shared")
        cases += dump(client, "small", "shared", "two_ns_small")
        cases += dump(client, "large", "shared", "two_ns_large")
    finally:
        client.close()
        shutil.rmtree(d, ignore_errors=True)

    out = pathlib.Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(cases, indent=1), encoding="utf-8")
    digest = hashlib.sha256(out.read_bytes()).hexdigest()[:16]
    print(f"{len(cases)} cases -> {out}  sha256={digest}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
