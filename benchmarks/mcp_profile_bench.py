#!/usr/bin/env python3
"""MCP Server / Code Mode benchmark harness (FIND-674).

The row's target is the primary ICP-01 door (AI-IDEs via MCP + Code Mode + Proxy)
which had **no measurement at all**. This harness measures the three things the
row names:

  1. Schema-injection cost of `tools/list` per profile: exact **bytes and
     tokens** for `full`, `brain` and the Code-Mode surface (`vanta_dispatch`
     alone), quantified as a reduction.
  2. JSON-RPC round-trip latency p50/p95/p99 for `context_assemble`,
     `memory_recall` and `memory_put` over stdio, plus the dispatch cost of
     calling a tool through `vanta_dispatch` instead of directly.
  3. `vanta-proxy` wire overhead (`WriteBack::track`): two captures, proxied vs
     direct. Still a declared hook — see `not_measured`.

Criterion (fixed BEFORE seeing numbers, carried in the report JSON)
-------------------------------------------------------------------
  * `full` schema injection reported in bytes+tokens and the reduction
    `1 - brain/full` and `1 - code/full` published with its arithmetic;
  * dispatching through `code` must add **< 2x** the p50 of the direct call;
  * `vanta-proxy` wire overhead must be **< 5 %** of the response bytes.

A run that cannot fail does not measure anything: the harness exits 1 when a
criterion it *can* evaluate is violated, and asserts the population before
comparing (a `tools/list` with 0 tools, or latency samples that all errored,
are not a result).

The server binary is `vantadb-server --mcp` (the `vantadb-mcp` crate is a
library: it has no binary target), and the profile is chosen with
`VANTADB_MCP_PROFILE` (`agent|brain|full|dev|memory`). There is no `code`
profile: the Code-Mode surface is `vanta_dispatch`, one tool, extracted from the
real `brain` capture rather than invented.

Usage
-----
    # live measurement against the real server (build it first:
    #   cargo build -p vantadb-server)
    python benchmarks/mcp_profile_bench.py \
        --server-cmd "target/debug/vantadb-server --mcp" --json out.json

    # accounting only, from captures taken elsewhere:
    python benchmarks/mcp_profile_bench.py --tools-json full=captures/full.json \
        brain=captures/brain.json code=captures/code.json --json out.json

    # offline self-check of the accounting (no captures, no server):
    python benchmarks/mcp_profile_bench.py --self-check
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import platform
import queue
import shlex
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from typing import Any

# ~4 bytes/token is the widely used English approximation; it is an ESTIMATE and
# is labelled as such wherever it is printed, so a real tokenizer can replace it.
BYTES_PER_TOKEN = 4.0

# Tools whose round trip is timed, and the arguments the harness sends. The
# shapes are the ones the server publishes in `inputSchema` (memory_recall:
# `query`; context_assemble: `session_key` + `token_budget`; memory_put:
# `namespace` + `key` + `payload`).
PROBE_TOOLS = ("memory_put", "memory_recall", "context_assemble")
DISPATCH_TOOL = "vanta_dispatch"


def load_tools(path: str) -> Any:
    raw = pathlib.Path(path).read_text(encoding="utf-8")
    payload = json.loads(raw)
    # Accept a full JSON-RPC envelope, a `result`, or a bare array.
    if isinstance(payload, dict):
        if "result" in payload:
            payload = payload["result"]
        if isinstance(payload, dict) and "tools" in payload:
            payload = payload["tools"]
    if not isinstance(payload, list):
        raise TypeError(
            f"{path}: expected a `tools` array, got {type(payload).__name__}"
        )
    return payload


def schema_cost(tools: list[Any]) -> dict[str, Any]:
    blob = json.dumps(tools, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    return {
        "tools": len(tools),
        "bytes": len(blob),
        "tokens_estimate": round(len(blob) / BYTES_PER_TOKEN),
        "chars": len(blob.decode("utf-8")),
    }


def percentile(values: list[float], p: float) -> float:
    if not values:
        return 0.0
    s = sorted(values)
    k = (len(s) - 1) * p
    lo, hi = int(k), min(int(k) + 1, len(s) - 1)
    return round(s[lo] + (s[hi] - s[lo]) * (k - lo), 3)


def latency_row(samples: list[float]) -> dict[str, Any]:
    return {
        "n": len(samples),
        "p50_ms": percentile(samples, 0.50),
        "p95_ms": percentile(samples, 0.95),
        "p99_ms": percentile(samples, 0.99),
    }


class McpStdio:
    """Minimal MCP JSON-RPC 2.0 client over a child process's stdio.

    One reader thread turns stdout lines into a queue, so a request can time out
    instead of hanging on a dead server. stderr goes to a file: the server logs
    telemetry there and an unread pipe would deadlock the child.
    """

    def __init__(self, cmd: list[str], env: dict[str, str], stderr_path: pathlib.Path):
        self._next_id = 0
        self._err_path = stderr_path
        self._err_file = stderr_path.open("wb")
        self.proc = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=self._err_file,
            text=True,
            encoding="utf-8",
            bufsize=1,
            env=env,
        )
        self._lines: queue.Queue[str | None] = queue.Queue()
        thread = threading.Thread(target=self._pump, daemon=True)
        thread.start()

    def _pump(self) -> None:  # pragma: no cover - thread body
        for line in self.proc.stdout:
            self._lines.put(line)
        self._lines.put(None)

    def request(
        self, method: str, params: Any = None, timeout: float = 120.0
    ) -> dict[str, Any]:
        self._next_id += 1
        request_id = self._next_id
        message: dict[str, Any] = {
            "jsonrpc": "2.0",
            "id": request_id,
            "method": method,
        }
        if params is not None:
            message["params"] = params
        started = time.perf_counter()
        self.proc.stdin.write(json.dumps(message, separators=(",", ":")) + "\n")
        self.proc.stdin.flush()
        while True:
            try:
                line = self._lines.get(timeout=timeout)
            except queue.Empty:
                raise RuntimeError(
                    f"{method}: no response in {timeout}s "
                    f"(server stderr: {self._stderr_tail()})"
                ) from None
            if line is None:
                raise RuntimeError(
                    f"{method}: server closed stdout (stderr: {self._stderr_tail()})"
                )
            elapsed_ms = (time.perf_counter() - started) * 1000.0
            if not line.strip():
                continue
            payload = json.loads(line)
            if payload.get("id") != request_id:
                continue  # server-initiated notification or a stale reply
            payload["_elapsed_ms"] = round(elapsed_ms, 3)
            payload["_raw_bytes"] = len(line.encode("utf-8"))
            return payload

    def _stderr_tail(self, n: int = 6) -> str:
        try:
            text = self._err_path.read_text(encoding="utf-8", errors="replace")
        except OSError:
            return "<unreadable>"
        return " | ".join(text.strip().splitlines()[-n:])

    def notify(self, method: str, params: Any = None) -> None:
        message: dict[str, Any] = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            message["params"] = params
        self.proc.stdin.write(json.dumps(message, separators=(",", ":")) + "\n")
        self.proc.stdin.flush()

    def call(self, tool: str, arguments: dict[str, Any]) -> dict[str, Any]:
        return self.request(
            "tools/call", {"name": tool, "arguments": arguments}, timeout=120.0
        )

    def close(self) -> None:
        try:
            self.proc.stdin.close()
        except OSError:
            pass
        try:
            self.proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait(timeout=10)
        self._err_file.close()


def _spawn_server(
    cmd: str, profile: str, storage: pathlib.Path, logdir: pathlib.Path
) -> McpStdio:
    env = dict(os.environ)
    env["VANTADB_MCP_PROFILE"] = profile
    env["VANTADB_STORAGE_PATH"] = str(storage)
    env["VANTADB_QUIET"] = "1"
    args = shlex.split(cmd, posix=(os.name != "nt"))
    return McpStdio(args, env, logdir / f"stderr_{profile}.log")


def _tool_args(tool: str, index: int) -> dict[str, Any]:
    if tool == "memory_put":
        return {
            "namespace": "bench/mcp",
            "key": f"probe-{index:05d}",
            "payload": f"mcp profile probe record {index}",
        }
    if tool == "memory_recall":
        return {"query": "mcp profile probe record", "scope": "agent"}
    if tool == "context_assemble":
        return {"session_key": "bench-session", "token_budget": 512}
    raise KeyError(tool)


def _assert_ok(response: dict[str, Any], what: str) -> Any:
    if "error" in response:
        raise RuntimeError(f"{what}: JSON-RPC error {response['error']}")
    result = response.get("result") or {}
    if isinstance(result, dict) and result.get("isError"):
        raise RuntimeError(f"{what}: tool returned isError: {result}")
    return result


def measure_profile(
    cmd: str,
    profile: str,
    workdir: pathlib.Path,
    samples: int,
    warmup: int,
) -> dict[str, Any]:
    storage = workdir / f"db_{profile}"
    logdir = workdir / "logs"
    logdir.mkdir(exist_ok=True)
    client = _spawn_server(cmd, profile, storage, logdir)
    try:
        init = client.request(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "mcp_profile_bench", "version": "1"},
            },
        )
        init_result = _assert_ok(init, "initialize")
        client.notify("notifications/initialized")

        listed = client.request("tools/list", {})
        tools = _assert_ok(listed, "tools/list").get("tools") or []
        assert tools, (
            f"profile {profile}: tools/list returned 0 tools — nothing to measure"
        )
        capture = {
            "tools": tools,
            "raw_line_bytes": listed["_raw_bytes"],
            "server_info": init_result.get("serverInfo"),
            "protocol_version": init_result.get("protocolVersion"),
        }

        # Seed a few records so recall/context have a population to read.
        for i in range(10):
            _assert_ok(client.call("memory_put", _tool_args("memory_put", i)), "seed")

        direct: dict[str, Any] = {}
        for tool in PROBE_TOOLS:
            for _ in range(warmup):
                _assert_ok(client.call(tool, _tool_args(tool, 900)), f"{tool} warmup")
            latencies: list[float] = []
            for i in range(samples):
                response = client.call(tool, _tool_args(tool, i + 1000))
                _assert_ok(response, tool)
                latencies.append(response["_elapsed_ms"])
            assert latencies, f"{tool}: no latency samples"
            direct[tool] = latency_row(latencies)

        dispatch: dict[str, Any] = {}
        if any(t.get("name") == DISPATCH_TOOL for t in tools):
            inner = "memory_recall"
            payload = {
                "tool": inner,
                "arguments": _tool_args(inner, 2000),
            }
            for _ in range(warmup):
                _assert_ok(client.call(DISPATCH_TOOL, payload), "dispatch warmup")
            latencies = []
            for _ in range(samples):
                response = client.call(DISPATCH_TOOL, payload)
                _assert_ok(response, "vanta_dispatch")
                latencies.append(response["_elapsed_ms"])
            dispatch[inner] = latency_row(latencies)

        return {
            "profile": profile,
            "server_info": init_result.get("serverInfo"),
            "protocol_version": init_result.get("protocolVersion"),
            "storage_path": str(storage),
            "schema": schema_cost(tools),
            "schema_raw_line_bytes": listed["_raw_bytes"],
            "latency_direct": direct,
            "latency_via_dispatch": dispatch,
            "tool_names": [t.get("name") for t in tools],
            "capture": capture,
        }
    finally:
        client.close()


def measure_proxy(
    cmd: str, workdir: pathlib.Path, samples: int, warmup: int
) -> dict[str, Any]:
    """Wire overhead of the writer->proxy hop (MCP-35), same DB, same call.

    Instance A opens the database and is the writer. Instance B is started over
    the SAME storage path, gets DatabaseBusy, and falls back to proxying to A
    over the loopback HTTP endpoint A advertises in `.vanta.server.json`. The
    identical `tools/call` is then measured twice: directly on A and through B.
    The overhead is the byte delta of the two responses — the proxy forwards the
    payload; if it added any envelope, this is where it shows.
    """
    storage = workdir / "db_proxy"
    logdir = workdir / "logs"
    logdir.mkdir(exist_ok=True)
    writer = _spawn_server(cmd, "brain", storage, logdir)
    reader = None
    try:
        _assert_ok(
            writer.request(
                "initialize",
                {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": {"name": "mcp_profile_bench", "version": "1"},
                },
            ),
            "initialize(writer)",
        )
        writer.notify("notifications/initialized")
        for i in range(5):
            _assert_ok(writer.call("memory_put", _tool_args("memory_put", i)), "seed")

        # Second instance over the same path: DatabaseBusy -> proxy fallback.
        reader = _spawn_server(cmd, "brain", storage, logdir)
        _assert_ok(
            reader.request(
                "initialize",
                {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": {"name": "mcp_profile_bench", "version": "1"},
                },
            ),
            "initialize(proxy)",
        )
        reader.notify("notifications/initialized")

        payload = _tool_args("memory_recall", 500)

        def timed(client: McpStdio) -> tuple[list[float], list[int]]:
            for _ in range(warmup):
                _assert_ok(client.call("memory_recall", payload), "proxy warmup")
            latencies: list[float] = []
            sizes: list[int] = []
            for _ in range(samples):
                response = client.call("memory_recall", payload)
                _assert_ok(response, "proxy sample")
                latencies.append(response["_elapsed_ms"])
                sizes.append(response["_raw_bytes"])
            return latencies, sizes

        direct_ms, direct_bytes = timed(writer)
        proxied_ms, proxied_bytes = timed(reader)

        overhead_pct = round(
            (statistics.median(proxied_bytes) - statistics.median(direct_bytes))
            / statistics.median(direct_bytes)
            * 100.0,
            4,
        )
        return {
            "mechanism": "second instance over the same storage path (DatabaseBusy -> "
            "proxy to the writer's loopback HTTP endpoint, MCP-35)",
            "direct": {
                **latency_row(direct_ms),
                "bytes_median": statistics.median(direct_bytes),
            },
            "proxied": {
                **latency_row(proxied_ms),
                "bytes_median": statistics.median(proxied_bytes),
            },
            "wire_overhead_pct": overhead_pct,
            "p50_factor": (
                round(percentile(proxied_ms, 0.50) / percentile(direct_ms, 0.50), 4)
                if percentile(direct_ms, 0.50)
                else None
            ),
        }
    finally:
        if reader is not None:
            reader.close()
        writer.close()


def evaluate_criterion(
    full: dict[str, Any] | None, dispatch_vs_direct: dict[str, Any] | None
) -> dict[str, Any]:
    reduction_brain = None
    reduction_code = None
    if full:
        reduction_brain = full.get("reduction_brain")
        reduction_code = full.get("reduction_code")
    factor = None
    met = None
    if dispatch_vs_direct:
        factor = dispatch_vs_direct["p50_factor"]
        met = factor < 2.0
    return {
        "schema_reduction_reported": reduction_brain is not None,
        "brain_reduction_vs_full": reduction_brain,
        "code_reduction_vs_full": reduction_code,
        "dispatch_p50_max_factor_vs_direct": 2.0,
        "dispatch_p50_factor_measured": factor,
        "dispatch_criterion_met": met,
        "proxy_wire_overhead_max_pct": 5.0,
        "proxy_wire_overhead_measured_pct": None,
    }


def apply_proxy_criterion(
    criterion: dict[str, Any], proxy: dict[str, Any] | None
) -> dict[str, Any]:
    if not proxy:
        return criterion
    overhead = proxy["wire_overhead_pct"]
    criterion["proxy_wire_overhead_measured_pct"] = overhead
    criterion["proxy_criterion_met"] = overhead < 5.0
    return criterion


def run_live(
    cmd: str, samples: int, warmup: int, captures_dir: str, skip_proxy: bool
) -> int:
    workdir = pathlib.Path(tempfile.mkdtemp(prefix="vanta_mcp_bench_"))
    print("VantaDB MCP profile benchmark (FIND-674)")
    print(
        f"  {platform.system()} {platform.machine()} | python {platform.python_version()}"
    )
    print(f"  server: {cmd}")
    print(f"  samples={samples} warmup={warmup} profiles=full,brain")
    print()

    measured: dict[str, Any] = {}
    captures: dict[str, list[Any]] = {}
    for profile in ("full", "brain"):
        row = measure_profile(cmd, profile, workdir, samples, warmup)
        measured[profile] = row
        captures[profile] = row.pop("capture")["tools"]
        print(
            f"  {profile:<5} | {row['schema']['tools']:>3} tools | "
            f"{row['schema']['bytes']:>7} B (~{row['schema']['tokens_estimate']:>5} tok) | "
            f"wire line {row['schema_raw_line_bytes']:>7} B"
        )

    full_schema = measured["full"]["schema"]
    brain_schema = measured["brain"]["schema"]
    # The Code-Mode surface is `vanta_dispatch` alone — taken from the REAL
    # capture, not from a fixture, and only if the server actually listed it.
    dispatch_names = [t.get("name") for t in captures["brain"]]
    assert DISPATCH_TOOL in dispatch_names, (
        "the brain profile did not list vanta_dispatch: the Code-Mode surface "
        "cannot be costed from this run"
    )
    code_tools = [t for t in captures["brain"] if t.get("name") == DISPATCH_TOOL]
    code_schema = schema_cost(code_tools)

    reductions = {
        "brain": round(1 - brain_schema["bytes"] / full_schema["bytes"], 4),
        "code": round(1 - code_schema["bytes"] / full_schema["bytes"], 4),
    }
    measured["full"]["reduction_brain"] = reductions["brain"]
    measured["full"]["reduction_code"] = reductions["code"]
    measured["code"] = {
        "profile": "code (vanta_dispatch only, extracted from the brain capture)",
        "schema": code_schema,
        "source": "vanta_dispatch entry of the live brain tools/list capture",
    }

    print()
    print("profile | tools | bytes | tokens (est.) | reduction vs full")
    print("--------+-------+-------+---------------+------------------")
    print(
        f"full    | {full_schema['tools']:>5} | {full_schema['bytes']:>5} | "
        f"{full_schema['tokens_estimate']:>13} | {0.0:>17.2%}"
    )
    for name in ("brain", "code"):
        row = measured[name]["schema"]
        print(
            f"{name:<7} | {row['tools']:>5} | {row['bytes']:>5} | "
            f"{row['tokens_estimate']:>13} | {reductions[name]:>17.2%}"
        )

    print()
    print("latency (ms) — stdio, direct tools/call")
    print("profile | tool             | n  | p50 | p95 | p99")
    print("--------+------------------+----+-----+-----+-----")
    for profile in ("full", "brain"):
        for tool, row in measured[profile]["latency_direct"].items():
            print(
                f"{profile:<7} | {tool:<16} | {row['n']:>2} | {row['p50_ms']:>6.3f} | "
                f"{row['p95_ms']:>6.3f} | {row['p99_ms']:>6.3f}"
            )

    dispatch_vs_direct = None
    via = measured["brain"]["latency_via_dispatch"]
    if via:
        direct = measured["brain"]["latency_direct"]
        for tool, row in via.items():
            base = direct[tool]["p50_ms"]
            factor = round(row["p50_ms"] / base, 4) if base else None
            dispatch_vs_direct = {
                "profile": "brain",
                "tool": tool,
                "direct": direct[tool],
                "via_dispatch": row,
                "p50_factor": factor,
            }
            print()
            print(
                f"dispatch overhead (brain, {tool}): direct p50 {base:.3f} ms -> "
                f"via {DISPATCH_TOOL} {row['p50_ms']:.3f} ms (factor {factor})"
            )

    criterion = evaluate_criterion(measured.get("full"), dispatch_vs_direct)

    proxy = None
    if not skip_proxy:
        try:
            proxy = measure_proxy(cmd, workdir, samples, warmup)
        except Exception as exc:  # noqa: BLE001 - a missing proxy leg is data, not a crash
            proxy = {"error": f"{type(exc).__name__}: {exc}"}
        if proxy and "error" not in proxy:
            print()
            print(
                "proxy wire overhead (writer -> proxy, same tools/call): "
                f"direct {proxy['direct']['bytes_median']:.0f} B -> "
                f"proxied {proxy['proxied']['bytes_median']:.0f} B "
                f"({proxy['wire_overhead_pct']:+.4f} %); p50 factor {proxy['p50_factor']}"
            )
    criterion = apply_proxy_criterion(
        criterion, proxy if proxy and "error" not in proxy else None
    )

    print()
    print(
        "criterion: dispatch p50 < 2x direct -> "
        f"{criterion['dispatch_p50_factor_measured']} "
        f"({'MET' if criterion['dispatch_criterion_met'] else 'VIOLATED'})"
    )
    proxy_label = (
        f"{criterion['proxy_wire_overhead_measured_pct']:+.4f} % "
        f"({'MET' if criterion.get('proxy_criterion_met') else 'VIOLATED'})"
        if criterion.get("proxy_wire_overhead_measured_pct") is not None
        else "not measured (proxy leg failed, see report)"
    )
    print(f"criterion: proxy wire overhead < 5% -> {proxy_label}")

    report = {
        "benchmark": "mcp_profile_bench",
        "finding": "FIND-674",
        "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "bytes_per_token_assumption": BYTES_PER_TOKEN,
        "environment": {
            "os": platform.system(),
            "arch": platform.machine(),
            "python": platform.python_version(),
        },
        "server_cmd": cmd,
        "profiles": {
            name: (
                measured[name]
                if name in measured
                else {
                    "profile": measured[name]["profile"],
                    "schema": measured[name]["schema"],
                }
            )
            for name in measured
        },
        "dispatch": dispatch_vs_direct,
        "proxy": proxy,
        "criterion": criterion,
        "not_measured": [
            (
                "json_rpc_latency_http: the MCP surface is stdio-only; the only HTTP "
                "endpoint is the loopback writer proxy the second instance talks to, "
                "so its cost is reported under `proxy` instead of as a second transport"
            ),
        ],
        "samples_per_tool": samples,
        "warmup_per_tool": warmup,
    }
    if captures_dir:
        outdir = pathlib.Path(captures_dir)
        outdir.mkdir(parents=True, exist_ok=True)
        for name, tools in captures.items():
            path = outdir / f"{name}.json"
            path.write_text(
                json.dumps({"result": {"tools": tools}}, indent=2), encoding="utf-8"
            )
            print(f"  capture: {path}")
        code_path = outdir / "code.json"
        code_path.write_text(
            json.dumps({"result": {"tools": code_tools}}, indent=2), encoding="utf-8"
        )
        print(f"  capture: {code_path}")
        report["captures_dir"] = str(outdir)

    out = os.environ.get("MCP_PROFILE_BENCH_JSON") or ""
    if out:
        pathlib.Path(out).parent.mkdir(parents=True, exist_ok=True)
        pathlib.Path(out).write_text(json.dumps(report, indent=2), encoding="utf-8")
        print(f"\n  report: {out}")

    log_tail = ""
    for profile in ("full", "brain"):
        log = workdir / "logs" / f"stderr_{profile}.log"
        if log.exists():
            log_tail += f"\n--- {profile} stderr (tail) ---\n" + "\n".join(
                log.read_text(encoding="utf-8", errors="replace")
                .strip()
                .splitlines()[-5:]
            )
    if log_tail:
        print(log_tail)

    # A run that cannot fail measures nothing: exit 1 when a criterion this run
    # could evaluate is violated.
    if criterion["dispatch_criterion_met"] is False:
        print("\nFAIL: dispatch p50 factor >= 2x the direct call (criterion violated)")
        return 1
    if criterion.get("proxy_criterion_met") is False:
        print(
            "\nFAIL: proxy wire overhead >= 5% of the response bytes (criterion violated)"
        )
        return 1
    return 0


def self_check() -> int:
    """Prove the accounting without captures or a server."""
    full = [
        {
            "name": f"tool_{i}",
            "description": "x" * 40,
            "inputSchema": {"type": "object"},
        }
        for i in range(88)
    ]
    brain = full[:16]
    code = [full[0]]
    cf, cb, cc = schema_cost(full), schema_cost(brain), schema_cost(code)

    assert cf["tools"] == 88, cf
    assert cb["tools"] == 16, cb
    assert cf["bytes"] > cb["bytes"] > cc["bytes"], (cf, cb, cc)

    reduction_brain = round(1 - cb["bytes"] / cf["bytes"], 4)
    reduction_code = round(1 - cc["bytes"] / cf["bytes"], 4)
    assert 0.5 < reduction_brain < 0.95, reduction_brain
    assert reduction_code > reduction_brain, (reduction_brain, reduction_code)

    # Latency summariser must be monotone and exact on a known vector.
    row = latency_row([1.0, 2.0, 3.0, 4.0, 100.0])
    assert row["p50_ms"] == 3.0, row
    assert 96.0 <= row["p99_ms"] <= 100.0, row
    assert row["p50_ms"] <= row["p95_ms"] <= row["p99_ms"], row
    assert statistics.median([1.0, 2.0, 3.0]) == 2.0

    # The criterion evaluator must flip on a 2x factor, not pass everything.
    under = evaluate_criterion(
        {"reduction_brain": 0.5, "reduction_code": 0.9},
        {"p50_factor": 1.5},
    )
    over = evaluate_criterion(
        {"reduction_brain": 0.5, "reduction_code": 0.9},
        {"p50_factor": 2.5},
    )
    assert under["dispatch_criterion_met"] is True, under
    assert over["dispatch_criterion_met"] is False, over

    print("self-check OK")
    print(f"  {cf['tools']} tools -> {cf['bytes']} B (~{cf['tokens_estimate']} tok)")
    print(
        f"  16 tools -> {cb['bytes']} B (~{cb['tokens_estimate']} tok)  reduction {reduction_brain:.2%}"
    )
    print(
        f"   1 tool  -> {cc['bytes']} B (~{cc['tokens_estimate']} tok)  reduction {reduction_code:.2%}"
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(
        description="MCP profile / Code Mode benchmark (FIND-674)."
    )
    parser.add_argument(
        "--self-check", action="store_true", help="Validate the accounting offline."
    )
    parser.add_argument(
        "--tools-json",
        nargs="*",
        default=[],
        help="profile=path captures of tools/list (accounting only).",
    )
    parser.add_argument(
        "--server-cmd",
        default="",
        help='Live measurement: server command, e.g. "target/debug/vantadb-server --mcp".',
    )
    parser.add_argument(
        "--samples", type=int, default=30, help="Timed calls per tool per profile."
    )
    parser.add_argument(
        "--warmup", type=int, default=3, help="Discarded calls per tool."
    )
    parser.add_argument(
        "--skip-proxy",
        action="store_true",
        help="Skip the writer->proxy leg (it spawns two more servers).",
    )
    parser.add_argument(
        "--captures-dir",
        default="",
        help="Write the tools/list captures here (they can feed --tools-json later).",
    )
    parser.add_argument("--json", default="", help="Write the report JSON here.")
    args = parser.parse_args()

    if args.json:
        os.environ["MCP_PROFILE_BENCH_JSON"] = args.json

    if args.self_check:
        return self_check()

    if args.server_cmd:
        if args.samples < 5:
            print("--samples < 5 is not a percentile", file=sys.stderr)
            return 2
        return run_live(
            args.server_cmd,
            args.samples,
            args.warmup,
            args.captures_dir,
            args.skip_proxy,
        )

    if not args.tools_json:
        print(
            "FIND-674: nothing to measure. This harness needs either:\n"
            '  --server-cmd "target/debug/vantadb-server --mcp"   (live measurement)\n'
            "  or --tools-json full=<json> brain=<json> code=<json> (captures)\n"
            "A tools/list with 0 tools and a latency sample with 0 successful "
            "calls are not results. See docs/dev/tasks/FIND-674.md §Criterio.",
            file=sys.stderr,
        )
        return 2

    profiles: dict[str, Any] = {}
    for spec in args.tools_json:
        name, _, path = spec.partition("=")
        if not path:
            print(f"bad --tools-json entry {spec!r}: use profile=path", file=sys.stderr)
            return 2
        tools = load_tools(path)
        if not tools:
            print(
                f"{path}: 0 tools — an empty capture is not a result", file=sys.stderr
            )
            return 2
        profiles[name] = schema_cost(tools)

    base = profiles.get("full")
    if base:
        for name, row in profiles.items():
            if name == "full":
                continue
            row["reduction_vs_full"] = round(1 - row["bytes"] / base["bytes"], 4)

    print("profile | tools | bytes | tokens (est.) | reduction vs full")
    print("--------+-------+-------+---------------+------------------")
    for name, row in profiles.items():
        print(
            f"{name:<7} | {row['tools']:>5} | {row['bytes']:>5} | {row['tokens_estimate']:>13} | "
            f"{row.get('reduction_vs_full', 0.0):>17.2%}"
        )

    report = {
        "benchmark": "mcp_profile_bench",
        "finding": "FIND-674",
        "timestamp": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "bytes_per_token_assumption": BYTES_PER_TOKEN,
        "profiles": profiles,
        "criterion": {
            "schema_reduction_reported": base is not None,
            "dispatch_p50_max_factor_vs_direct": 2.0,
            "dispatch_p99_same_order": True,
            "proxy_wire_overhead_max_pct": 5.0,
        },
        "not_measured": [
            "json_rpc_latency_stdio (accounting-only run: pass --server-cmd)",
            "json_rpc_latency_http (accounting-only run)",
            "proxy_write_back_overhead (needs two captures: proxied vs direct)",
        ],
    }
    if args.json:
        out = pathlib.Path(args.json)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(report, indent=2), encoding="utf-8")
        print(f"\n  report: {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
