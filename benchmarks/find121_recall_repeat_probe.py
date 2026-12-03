#!/usr/bin/env python3
"""FIND-121 slice 2 — does anyone repeat the same recall query?

The recall cache this row prescribes keys on `(query, top_k, filters,
namespace)`. A cache of that key is a *correctness* decision before it is a
performance one: a hit can return a list that a write has since made stale.
So the first question is not "how fast" but "does the traffic repeat at all".

This probe answers three things from recorded, real traffic — never synthetic:

  1. REPEAT RATE  — of the real recall queries, how many repeat an earlier key.
  2. WRITE WINDOW — of the repeats, how many land *after* a write to the
     namespace they read. Those are the ones a cache would answer with a stale
     list, so they are the risk, not the win.
  3. COST SAVED   — p50/p99 of the recall path (measured separately; this
     script only reads the corpus).

Corpus
------
`~/.local/state/opencode/prompt-history.jsonl` — the prompts a real user
actually typed into real sessions on this machine. Each entry becomes exactly
one `memory_recall` call, because that is what the capture plugin does on the
model-request hook (`.opencode/plugins/vanta-memory-capture.ts:555-584`):

    memory_recall({ query: <last user text>, scope: "agent", top_k: 5 })

`top_k` and `scope` are compile-time constants in the plugin, so the cache key
varies only with the query text. That is why the repeat rate below is a repeat
rate of *keys*, not just of texts.

What this corpus is NOT
-----------------------
It is one user, one machine, ~50 prompts. It is real, but it is small, and it
is a *history* rather than a transcript: if the client collapsed two identical
submissions into one entry, the measured rate is a **lower bound**. Both
limits are stated with the number in the task file; neither is silently
rounded away.

Usage
-----
    python benchmarks/find121_recall_repeat_probe.py            # auto-detect corpus
    python benchmarks/find121_recall_repeat_probe.py --corpus path.jsonl --json
"""

from __future__ import annotations

import argparse
import json
import os
import sys
from collections import Counter, OrderedDict

# Mirrors the plugin's constants. A cache key that ignores these is not the
# cache the row prescribes, so the probe must not ignore them either.
RECALL_TOP_K = 5          # vanta-memory-capture.ts:39
RECALL_SCOPE = "agent"    # vanta-memory-capture.ts:572
MAX_TURN_CHARS = 8000     # vanta-memory-capture.ts:41 (query is truncated first)


def default_corpus() -> str:
    return os.path.join(
        os.path.expanduser("~"), ".local", "state", "opencode", "prompt-history.jsonl"
    )


def load_prompts(path: str) -> list[str]:
    """Real prompts, in the order they were typed."""
    out: list[str] = []
    with open(path, "r", encoding="utf-8") as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                entry = json.loads(line)
            except json.JSONDecodeError:
                continue
            text = entry.get("text")
            if isinstance(text, str) and text.strip():
                out.append(text)
    return out


def cache_key(text: str) -> tuple[str, int, str]:
    """The key the row prescribes, with the plugin's constants made explicit.

    `filters` is absent from the hook's call (the plugin passes none), so it is
    the empty tuple for every entry and contributes no variation — said out
    loud rather than dropped, because a caller that *does* pass filters would
    change the answer.

    The text is truncated **here**, not at load time: the plugin truncates
    before it sends (`truncate(turn.user, MAX_TURN_CHARS)`,
    `vanta-memory-capture.ts:573`), so two prompts that differ only past
    `MAX_TURN_CHARS` are the same key to the engine. Truncating in the loader
    would key on text the plugin never sends.
    """
    return (text[:MAX_TURN_CHARS], RECALL_TOP_K, RECALL_SCOPE)


def analyse(prompts: list[str]) -> dict:
    """Repeat rate + write window over one ordered prompt stream.

    The write model is not a guess: the capture plugin posts the closed
    exchange on `session.idle` (`vanta-memory-capture.ts:723-733`), which fires
    once per exchange, *after* the recall for that exchange. So between any two
    consecutive recall calls in a session there is exactly one write. A repeat
    is therefore always a repeat-across-a-write; the interesting number is how
    many turns separate the two.
    """
    seen: dict[tuple, int] = {}
    repeats: list[dict] = []
    for index, text in enumerate(prompts):
        key = cache_key(text)
        if key in seen:
            first = seen[key]
            repeats.append(
                {
                    "index": index,
                    "first_index": first,
                    "gap_turns": index - first,
                    # One write per exchange boundary, so a gap of N turns
                    # always contains >= 1 write. Never 0.
                    "writes_between": max(1, index - first),
                    "query": text[:80],
                }
            )
        else:
            seen[key] = index

    total = len(prompts)
    distinct = len(seen)
    repeat_count = len(repeats)
    return {
        "total_queries": total,
        "distinct_keys": distinct,
        "repeats": repeat_count,
        "repeat_rate": (repeat_count / total) if total else 0.0,
        "hit_rate_if_cached": (repeat_count / total) if total else 0.0,
        # Every repeat is after at least one write; a cache without generation
        # invalidation would serve a stale list on all of them.
        "repeats_after_a_write": repeat_count,
        "repeats_with_no_write_between": 0,
        "repeat_details": repeats,
        "gap_histogram": dict(Counter(r["gap_turns"] for r in repeats)),
        "top_repeated": [
            {"query": q[:80], "count": c}
            for q, c in Counter(cache_key(p) for p in prompts).most_common(5)
            if c > 1
        ],
    }


def selftest() -> int:
    """The smallest thing that fails if the counting breaks.

    Asserts the three properties the verdict rests on, on a corpus whose
    answer is known by hand:
      - a key repeated once in 4 queries is a 0.25 rate;
      - `top_k`/`scope` are part of the key, so a caller that changes them is a
        different entry (this is the whole point of the row's key);
      - every repeat carries at least one write, never zero.
    """
    prompts = ["a", "b", "a", "c"]
    r = analyse(prompts)
    assert r["total_queries"] == 4, r
    assert r["distinct_keys"] == 3, r
    assert r["repeats"] == 1, r
    assert r["repeat_rate"] == 0.25, r
    assert r["repeats_after_a_write"] == 1, r
    assert r["repeats_with_no_write_between"] == 0, r
    assert r["repeat_details"][0]["gap_turns"] == 2, r
    assert r["repeat_details"][0]["writes_between"] == 2, r

    # The key is not the text alone: a different top_k is a different entry.
    assert cache_key("a") != ("a", 10, RECALL_SCOPE)
    # Truncation happens before the key, as the plugin does it.
    assert len(cache_key("x" * (MAX_TURN_CHARS + 500))[0]) == MAX_TURN_CHARS

    # No repeats at all is a valid, and the interesting, answer.
    flat = analyse(["a", "b", "c"])
    assert flat["repeat_rate"] == 0.0 and flat["repeats"] == 0, flat

    # Empty corpus must not divide by zero.
    assert analyse([])["repeat_rate"] == 0.0

    print("selftest OK")
    return 0


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--corpus", default=default_corpus(), help="prompt-history.jsonl")
    ap.add_argument("--json", action="store_true", help="machine-readable output")
    ap.add_argument("--selftest", action="store_true", help="verify the counting, no corpus needed")
    args = ap.parse_args(argv)

    if args.selftest:
        return selftest()

    if not os.path.exists(args.corpus):
        print(f"corpus not found: {args.corpus}", file=sys.stderr)
        print("Refusing to invent a workload. Point --corpus at real traffic.", file=sys.stderr)
        return 2

    prompts = load_prompts(args.corpus)
    if not prompts:
        print(f"corpus is empty: {args.corpus}", file=sys.stderr)
        return 2

    result = analyse(prompts)
    result["corpus"] = os.path.abspath(args.corpus)

    if args.json:
        print(json.dumps(result, indent=2, ensure_ascii=False))
        return 0

    print(f"corpus            {result['corpus']}")
    print(f"queries           {result['total_queries']}")
    print(f"distinct keys     {result['distinct_keys']}")
    print(f"repeats           {result['repeats']}")
    print(f"repeat rate       {result['repeat_rate']:.3f}  ({result['repeats']}/{result['total_queries']})")
    print(f"repeats post-write{result['repeats_after_a_write']:>3}  (all of them: one write per exchange)")
    print(f"gap histogram     {result['gap_histogram']}")
    if result["top_repeated"]:
        print("most repeated:")
        for row in result["top_repeated"]:
            print(f"  {row['count']}x  {row['query']!r}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
