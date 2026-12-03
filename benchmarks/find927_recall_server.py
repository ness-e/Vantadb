#!/usr/bin/env python3
"""FIND-927 / FIND-928 - measure `memory_recall` **inside the running server**.

The rows asked for the provider-construction count to be taken in the server,
not inferred from source, so this probe drives a real `vantadb-server --mcp`
over its own stdio protocol and reads the server's own counter back through the
`capabilities` tool (`embedding.recall_hook`):

  provider_resolves   how many times a recall asked the engine for a provider
  provider_resolve_ms what those resolves cost (a warm slot lookup vs a cold
                      ONNX session build)
  embeds              how many times the hook body actually ran (0 = the
                      recall's `vector_arm_state` guard kept the arm out)

Usage
-----
    python benchmarks/find927_recall_server.py --store <dir> [--runs 5]
    python benchmarks/find927_recall_server.py --store <dir> --seed   # pool WITH a vector
    python benchmarks/find927_recall_server.py --store <dir> --server <exe>

`--seed` writes one L1 record carrying a usable 384-dim vector through the
server's own `memory_put`, which is the other side of the gate: a pool that
*cannot* rank must resolve nothing, a pool that *can* must resolve exactly one
provider per recall. `--server` exists to run the same probe against an older
binary (e.g. the installed release) over the same store.

Store isolation: point `--store` at a copy, never at the live data dir - the
probe opens the storage itself and a live MCP server holding the same directory
would make the second process fall back to the HTTP proxy.
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile
import time

DEFAULT_MODEL = "embeddings/models/multilingual-e5-small/onnx"
DEFAULT_QUERY = "find927 estado caliente en el servidor"


def spawn(server, store):
    env = dict(os.environ)
    env.update({
        "VANTADB_STORAGE_PATH": store,
        "VANTADB_EMBEDDING_PROVIDER": "local",
        "VANTADB_LOCAL_MODEL": os.path.abspath(DEFAULT_MODEL),
        "VANTADB_MCP_PROFILE": "brain",
        # `ort` needs the shared library; keep the caller's ORT_DYLIB_PATH when set.
    })
    errlog = open(os.path.join(tempfile.gettempdir(), "find927_server_stderr.log"), "wb")
    proc = subprocess.Popen([server, "--mcp"], stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, stderr=errlog, env=env)
    return proc, errlog


class Client:
    def __init__(self, proc):
        self.proc = proc
        self.id = 0

    def rpc(self, method, params, notify=False):
        self.proc.stdin.flush()
        if notify:
            msg = {"jsonrpc": "2.0", "method": method, "params": params}
            self.proc.stdin.write((json.dumps(msg) + "\n").encode())
            self.proc.stdin.flush()
            return None, 0.0
        self.id += 1
        msg = {"jsonrpc": "2.0", "id": self.id, "method": method, "params": params}
        self.proc.stdin.write((json.dumps(msg) + "\n").encode())
        self.proc.stdin.flush()
        t0 = time.perf_counter()
        while True:
            line = self.proc.stdout.readline()
            if not line:
                raise SystemExit("server closed stdout (see the stderr log)")
            try:
                out = json.loads(line)
            except json.JSONDecodeError:
                continue
            if out.get("id") == self.id:
                return out, (time.perf_counter() - t0) * 1000.0

    def call(self, name, arguments):
        out, ms = self.rpc("tools/call", {"name": name, "arguments": arguments})
        if "error" in out:
            raise SystemExit(f"{name} failed: {out['error']}")
        text = out["result"]["content"][0]["text"]
        try:
            return json.loads(text), ms
        except json.JSONDecodeError:
            return text, ms

    def counters(self):
        body, _ = self.call("capabilities", {})
        return body.get("embedding", {}).get("recall_hook", {})


def seed(client, key, content):
    payload = json.dumps({
        "id": key,
        "content": content,
        "type": "Episodic",
        "priority": 50,
        "scene_name": "",
        "created_at": "2026-12-01T00:00:00Z",
        "updated_at": "2026-12-01T00:00:00Z",
        "session_key": "mcp",
        "agent_id": "default",
    })
    body, ms = client.call("memory_put", {
        "namespace": "l1/mcp",
        "key": key,
        "payload": payload,
        "vector": [0.25] * 384,
    })
    print(f"memory_put   {ms:8.1f} ms  -> {json.dumps(body)[:120]}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--server", default=os.path.join("target", "debug", "vantadb-server.exe"))
    ap.add_argument("--store", required=True)
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--query", default=DEFAULT_QUERY)
    ap.add_argument("--seed", action="store_true")
    args = ap.parse_args()

    proc, errlog = spawn(args.server, args.store)
    try:
        client = Client(proc)
        t0 = time.perf_counter()
        client.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                  "clientInfo": {"name": "find927-probe", "version": "0"}})
        client.rpc("notifications/initialized", {}, notify=True)
        init_ms = (time.perf_counter() - t0) * 1000.0

        print(f"server   {args.server}")
        print(f"store    {args.store}")
        print(f"pid      {proc.pid}")
        print(f"init     {init_ms:.1f} ms")
        emb, _ = client.call("capabilities", {})
        emb = emb.get("embedding", {})
        print(f"embedding provider={emb.get('effective_provider')} "
              f"status={emb.get('status')} fallback={emb.get('fallback')}")

        if args.seed:
            seed(client, "seed-1", "el despliegue de produccion usa postgres")

        before = client.counters()
        print(f"counters before  {json.dumps(before)}")

        for i in range(args.runs):
            body, ms = client.call("memory_recall", {"query": args.query, "top_k": 5})
            print(f"recall {i + 1}  {ms:8.1f} ms  effective_mode={body.get('effective_mode')} "
                  f"recalled={len(body.get('recalled', []))}")

        after = client.counters()
        print(f"counters after   {json.dumps(after)}")
        d_res = after.get("provider_resolves", 0) - before.get("provider_resolves", 0)
        d_emb = after.get("embeds", 0) - before.get("embeds", 0)
        d_ms = after.get("provider_resolve_ms_total", 0.0) - before.get("provider_resolve_ms_total", 0.0)
        print(f"\nDELTA over {args.runs} recalls: provider_resolves={d_res} "
              f"embeds={d_emb} resolve_ms_total={d_ms:.1f}")
        print(f"per recall: resolves={d_res / args.runs:.2f} "
              f"embeds={d_emb / args.runs:.2f} resolve_ms={d_ms / args.runs:.1f}")
    finally:
        try:
            proc.stdin.close()
        except Exception:
            pass
        proc.terminate()
        try:
            proc.wait(timeout=20)
        except subprocess.TimeoutExpired:
            proc.kill()
        errlog.close()


if __name__ == "__main__":
    main()
