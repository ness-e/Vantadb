---
title: Native backend (Node.js) Documentation
kind: reference
status: active
description:
  "The native backend of the unified `vantadb` package: the napi-rs binding with real filesystem
  persistence and an async API"
tags: [vantadb, api, node]
---

# Native backend (Node.js) Documentation

> **Stability:** the documented Node.js SDK API is covered by the
> [Versioning & Stability Policy](VERSIONING.md).

The native backend is the napi-rs binding ([napi-rs](https://napi.rs)) shipped **inside the same
`vantadb` package** as the WASM backend ([`TS_SDK.md`](TS_SDK.md), ADR-0068): the `.node` module
gives Node.js real filesystem persistence (fjall/WAL/fsync) that WASM cannot provide, plus
multi-threaded execution via Tokio's blocking pool. No second npm install.

## Native vs WASM — which backend to use

|                                      | native backend (this doc, `vantadb/native`)                                      | WASM backend (`vantadb`)                                                                                                                  |
| ------------------------------------ | -------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| Node.js ≥ 18 (backend, CLIs, agents) | ✅ **recommended** — real filesystem persistence (fjall/WAL/fsync)               | ✅ works (in-memory in Node; no OPFS outside browsers)                                                                                    |
| Bun / Deno                           | ⚠️ loads via Node compat — prefer WASM there                                     | ✅ preferred path                                                                                                                         |
| Browser / edge runtimes              | ❌ native `.node` cannot load (browser stub)                                     | ✅ only path                                                                                                                              |
| Persistence                          | ✅ disk (fjall) + `":memory:"` opt-in                                            | ⚠️ OPFS/IDB in browsers, memory-only in Node                                                                                              |
| Performance numbers                  | harness only (`npm run bench`, PERF-BENCH-01) — claims published by release lead | citable bench in [BENCHMARKS.md §15](../user/operations/BENCHMARKS.md#15-jswasm-bench-vantadb-ts-ts-09--insert--search-p50p95p99) (TS-09) |

> **Fairness caveat (by design):** native runs persistent fjall storage (fsync included); WASM in
> Node is in-memory only. Native pays persistence costs WASM never sees — compare harnesses, not
> headlines.

## Installation

```bash
npm install vantadb
```

> **Note:** requires Node.js 18+. The package ships pre-built `.node` binaries for Windows (x64),
> Linux (x64/arm64, gnu/musl) and macOS (x64/arm64); Windows ARM uses the WASM backend. Building
> from source requires a Rust toolchain with the napi CLI: `npm run build` in `vantadb/native/`.

## Quick Start

```js
import { VantaDb } from "vantadb/native";

// Persistent database on disk (":memory:" gives a non-persistent engine).
const db = await VantaDb.connect("./vanta_data");

await db.put({
  namespace: "agent/main",
  key: "memory-1",
  payload: "The user prefers dark mode in all applications.",
  vector: [0.1, 0.4, 0.8],
});

// Hybrid search (vector + text, RRF fusion)
const hits = await db.search({
  namespace: "agent/main",
  text_query: "display mode",
  query_vector: [0.1, 0.4, 0.8],
  top_k: 5,
});
console.log(hits[0]?.record.payload);

// Explain the search plan without executing it
const plan = await db.explainSearch({
  namespace: "agent/main",
  text_query: "display mode",
  query_vector: [0.1, 0.4, 0.8],
});

await db.close(); // drains in-flight ops, flushes, then closes
```

## Runtimes

All methods are **async** and return Promises — the engine runs on Tokio's blocking pool, so the JS
event loop is never blocked.

| Runtime      | Support | Notes                                                                                                                         |
| ------------ | ------- | ----------------------------------------------------------------------------------------------------------------------------- |
| Node.js ≥ 18 | ✅      | ESM (`import`) and CJS (`require`)                                                                                            |
| Bun          | ⚠️      | Loads via Node compat (`bun add` + `import`); no prebuilt Bun target — prefer the WASM SDK (`vantadb`) for Bun-first projects |
| Deno         | ⚠️      | Requires `--allow-read --allow-write --allow-ffi` and Node compat; prefer the WASM SDK (`vantadb`) for Deno-first projects    |

### CommonJS

```js
const { VantaDb } = require("vantadb/native");

async function main() {
  const db = await VantaDb.connect(":memory:");
  await db.put({ namespace: "ns", key: "k", payload: "hello" });
  console.log(await db.get("ns", "k"));
  await db.close();
}
main();
```

### TypeScript

```ts
import { VantaDb, type MemoryInput, type SearchRequest } from "vantadb/native";

const db = await VantaDb.connect("./data");
const record: MemoryInput = { namespace: "ts", key: "1", payload: "typed", vector: [1, 0] };
await db.put(record);
const req: SearchRequest = { namespace: "ts", query_vector: [1, 0], top_k: 3 };
const hits = await db.search(req);
await db.close();
```

### Bun (via Node compat)

```ts
// bun add vantadb
import { VantaDb } from "vantadb-node";

const db = await VantaDb.connect(":memory:");
await db.put({ namespace: "ns", key: "k", payload: "hello from bun" });
console.log((await db.get("ns", "k"))?.payload);
await db.close();
```

> Bun-first project? Prefer the WASM SDK (`vantadb`, see [TS_SDK.md](TS_SDK.md)) — no prebuilt Bun
> target is shipped.

### Deno (via Node compat, permissions required)

```ts
// deno add npm:vantadb
// deno run --allow-read --allow-write --allow-ffi main.ts
import { VantaDb } from "npm:vantadb/native";

const db = await VantaDb.connect(":memory:");
await db.put({ namespace: "ns", key: "k", payload: "hello from deno" });
console.log((await db.get("ns", "k"))?.payload);
await db.close();
```

> Deno-first project? Prefer the WASM SDK (`vantadb`, see [TS_SDK.md](TS_SDK.md)).

## API Reference

Full typed surface: `index.d.ts` (auto-generated at build time by napi-rs — see
[`vantadb/native/`](../../vantadb/native/) when built). Summary:

| Method                                                        | Description                                                                                                                                                                                                                                                                                                                               |
| ------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `VantaDb.connect(path, options?)`                             | Open/create a database. `path` = directory (persistent) or `":memory:"`. `options: { read_only?, memory_limit?, reserve_bytes? }` — `reserve_bytes` is the pre-reserved size of **one** LSM segment (default 1 MiB; a store owns 4 → total `4 × reserve_bytes`), clamped per segment to `memory_limit / 4` when a limit is set (FIND-517) |
| `flush()`                                                     | Flush the WAL and memory-mapped files to disk                                                                                                                                                                                                                                                                                             |
| `close()`                                                     | Async drain: waits for every in-flight op to finish, then flushes and closes. New ops rejected with `database is closing`                                                                                                                                                                                                                 |
| `reopen(path?)`                                               | Drain + close the current engine, then open fresh on the same handle — same path by default, `path` to switch directories (EGO-12). On open failure the handle is left cleanly closed                                                                                                                                                     |
| `put(record)`                                                 | Insert/update one memory record → `MemoryRecord`                                                                                                                                                                                                                                                                                          |
| `putBatch(records)`                                           | Insert/update many records atomically → `MemoryRecord[]`                                                                                                                                                                                                                                                                                  |
| `get(namespace, key)`                                         | Fetch a record, or `null`                                                                                                                                                                                                                                                                                                                 |
| `delete(namespace, key)`                                      | Delete a record → `boolean` (true if deleted)                                                                                                                                                                                                                                                                                             |
| `forget(ns, key, mode?)`                                      | Unified forgetting (TEC-03): `"soft"` (default) closes the validity window, `"hard"` physically deletes — both → `boolean`; `"certified"` → `PurgeCertificate` (VER-02)                                                                                                                                                                   |
| `list(namespace, options?)`                                   | Paginate records with metadata filters → `{ records, next_cursor? }`                                                                                                                                                                                                                                                                      |
| `listNamespaces()`                                            | All namespaces holding records → `string[]`                                                                                                                                                                                                                                                                                               |
| `search(request, abort?)`                                     | Hybrid/vector search → `MemorySearchHit[]`                                                                                                                                                                                                                                                                                                |
| `explainSearch(request)`                                      | Search plan + per-hit scoring breakdown, without executing                                                                                                                                                                                                                                                                                |
| `query(iql, abort?)`                                          | Execute an IQL statement → `QueryResult` (`{Read}` / `{Write}` / `{StaleContext}`). See [IQL](#iql-query)                                                                                                                                                                                                                                 |
| `capabilities()`                                              | Stable runtime capabilities (sync): `{ runtime_profile, persistence, vector_search, iql_queries, read_only }`                                                                                                                                                                                                                             |
| `insertNode(input)`                                           | Insert/update a graph node (`id` as decimal string)                                                                                                                                                                                                                                                                                       |
| `getNode(id)`                                                 | Fetch a graph node, or `null`                                                                                                                                                                                                                                                                                                             |
| `deleteNode(id, reason)`                                      | Delete a graph node (reason recorded for auditing)                                                                                                                                                                                                                                                                                        |
| `addEdge(sourceId, targetId, label, weight?, createdAtMs?)`   | Add a directed edge (+ reverse edge)                                                                                                                                                                                                                                                                                                      |
| `removeEdge(sourceId, targetId, label)`                       | Remove all edges with label between two nodes                                                                                                                                                                                                                                                                                             |
| `graphBfs(roots, maxDepth, direction)`                        | Breadth-first traversal (`Forward`/`Reverse`/`Both`)                                                                                                                                                                                                                                                                                      |
| `graphDfs(roots, maxDepth, direction)`                        | Depth-first traversal                                                                                                                                                                                                                                                                                                                     |
| `graphTopologicalSort(roots)`                                 | Topological order; errors on cycles                                                                                                                                                                                                                                                                                                       |
| `graphIsDag(roots)`                                           | Whether the reachable subgraph is a DAG                                                                                                                                                                                                                                                                                                   |
| `graphFilteredTraversal(roots, maxDepth, direction, filter?)` | BFS with `{ labels?, time_range? }` edge filter                                                                                                                                                                                                                                                                                           |
| `graphDegree(roots)`                                          | Degree centrality entries `{ id, in_degree, out_degree }`                                                                                                                                                                                                                                                                                 |
| `versions(ns, key)`                                           | Every retained version of a record, ascending (v1..vN)                                                                                                                                                                                                                                                                                    |
| `getVersion(ns, key, version)`                                | One historical version, or `null`                                                                                                                                                                                                                                                                                                         |
| `supersede(ns, oldKey, newKey)`                               | Mark `oldKey` superseded by `newKey` (ADR-028)                                                                                                                                                                                                                                                                                            |
| `vacuum()`                                                    | Purge HNSW tombstones → `VacuumReport`                                                                                                                                                                                                                                                                                                    |
| `rebuildIndex()`                                              | Rebuild vector/derived/text/scalar indexes → `RebuildReport`                                                                                                                                                                                                                                                                              |
| `compactLayout()`                                             | Compact vector store file → estimated bytes reclaimed (`bigint`)                                                                                                                                                                                                                                                                          |
| `compactWal()`                                                | Flush, reset the WAL checkpoint, re-open the shard files and compact the backend (no segment archival)                                                                                                                                                                                                                                    |
| `purgeExpired()`                                              | Delete TTL-expired records → count actually purged (`bigint`; records re-written between the scan and the delete are deferred to a later sweep; quarantined records are never purged by TTL — only `quarantinePromote`/`quarantineReject` take them out)                                                                                  |
| `deleteByFilter(ns, filter)`                                  | Delete by metadata filter (≥1 item) → count deleted (`bigint`)                                                                                                                                                                                                                                                                            |
| `count(ns, filter?)`                                          | Count records, optionally filtered (`bigint`; `null` = all)                                                                                                                                                                                                                                                                               |
| `similarToKey(ns, key, topK)`                                 | Records similar to an existing record's vector (source excluded)                                                                                                                                                                                                                                                                          |
| `searchWithMethod(req, method?)`                              | `search()` with explicit backend (`Hnsw`/`Ivf`/`Flat`/`DiskAnn`/`Scann`, `null` = auto)                                                                                                                                                                                                                                                   |
| `searchMulti(namespaces, req)`                                | Search several namespaces at once, merged by descending score                                                                                                                                                                                                                                                                             |
| `graphragSearch(ns, query?, queryVector?, abort?)`            | GraphRAG pipeline (seed→expand→retrieve→context) → `GraphRagResult`                                                                                                                                                                                                                                                                       |
| `memoryRecall(options)`                                       | One auto-recall pass over L1/session/agent/team memory (MEMG-24) → recall JSON, or `null` when there is nothing to inject                                                                                                                                                                                                                 |
| `contextAssemble(options, abort?)`                            | Compact a chat history under a token budget (pure function — works even while the database is closing)                                                                                                                                                                                                                                    |
| `memoryConsolidate(options)`                                  | LLM-free consolidation pass over one session (dream primitives). Fail-closed on non-idle sessions                                                                                                                                                                                                                                         |
| `memoryReinforce(hit, outcome)`                               | Report a recall outcome (`used`/`corrected`/`unused`) back into the record → updated record                                                                                                                                                                                                                                               |
| `checkpointSave(path)`                                        | Full-database checkpoint: JSONL export with integrity manifest                                                                                                                                                                                                                                                                            |
| `checkpointLoad(path, quarantine?)`                           | Restore a `checkpointSave` file; `quarantine` defaults to `true`                                                                                                                                                                                                                                                                          |

> **`bigint` runtime truth (FIND-BND12-01):** `count()`, `purgeExpired()`, `compactLayout()`, and
> `deleteByFilter()` return **`bigint`** — napi-rs maps Rust `u64` → BigInt and `index.d.ts`
> declares `Promise<bigint>` to match (verified by `tests/api.test.ts`, BND-12). Compare with `0n`,
> or wrap with `Number(...)` when you need a number:
>
> ```js
> const n = await db.count("docs", null);
> console.log(n === 0n ? "empty" : `${n} records`); // bigint comparison
> const purged = Number(await db.purgeExpired()); // safe for small counts
> ```

### Memory lifecycle

```js
const db = await VantaDb.connect(":memory:");
const record = await db.put({
  namespace: "lifecycle",
  key: "draft",
  payload: "version one",
  metadata: { status: { String: "draft" } },
  ttl_ms: 60_000, // relative TTL, non-negative integer
});
// record: { namespace, key, payload, metadata, version: 1, node_id: "...", ... }

const same = await db.put({ namespace: "lifecycle", key: "draft", payload: "version two" });
// same.version === 2  (upsert bumps the version)

const found = await db.get("lifecycle", "draft");
const page = await db.list("lifecycle", { limit: 10, filters: { status: { String: "draft" } } });
const removed = await db.delete("lifecycle", "draft"); // true
await db.close();
```

> **Note:** `metadata` uses the tagged `VantaValue` form, e.g. `{ tag: { String: "keep" } }`,
> `{ count: { Int: 3 } }`. `node_id` is a decimal **string** — u128 ids exceed
> `Number.MAX_SAFE_INTEGER`.
>
> **Sparse vectors (WIRE-03):** `put()` accepts `sparse_vector` and `search()` accepts
> `query_sparse`, both as `{ "<dimension-id>": weight }` maps (finite floats; keys arrive as strings
> because JS object keys always are — Python requires `int` keys instead). Sparse scores are fused
> with dense/text scores. An empty `query_vector` combined with `text_query` selects **text-only**
> (BM25) search; with `query_sparse` it runs sparse-only.

### Search

```js
const hits = await db.search({
  namespace: "docs",
  query_vector: [0.9, 0.1],
  query_sparse: { 7: 1.5 }, // optional: sparse term weights (WIRE-03)
  text_query: "rust programming", // optional: enables hybrid RRF fusion
  top_k: 10,
  distance_metric: "Cosine", // or "Euclidean"
  filters: { lang: { String: "en" } },
  min_confidence: 0.5, // opt-in confidence floor [0, 1] (SCH-04)
  exclude_superseded: false, // hide superseded records, default false
  as_of_ms: 1788134400000, // valid-time point (ADR-046 §D3, SCH-07)
  valid_window: { from_ms: 0, to_ms: 1788134400000 }, // half-open overlap
  include_quarantined: false, // quarantine view, default false (ADR-046 §D5)
});
// text-only: db.search({ namespace: "docs", query_vector: [], text_query: "rust" })
// hit: { record: MemoryRecord, score: number, explanation?: SearchExplanationHit }
```

`list(namespace, options)` accepts the same v2 params plus `min_confidence` (`MemoryListOptions`:
`as_of_ms`, `valid_window`, `include_quarantined`, `min_confidence`, `exclude_superseded`). Records
returned by `get`/`list`/`search` carry the v2 fields (`valid_at_ms`, `invalid_at_ms`,
`confidence_class`, `confidence`, `last_validated_at_ms`, `derived_from`, `quarantined_at_ms`,
`quarantine_reason`, `quarantined_by`, `quarantine_review_due_ms`); u64 timestamps travel as numbers
(the id fields stay decimal strings). Inverted `valid_window` (`from_ms >= to_ms`) is rejected by
the core boundary.

**Score is relevance, not a distance (WSM-10):** the `score` field is **higher-is-better** — it is a
relevance score (BM25 for text, cosine similarity ∈ [-1.0, 1.0] for vectors, RRF-fused for hybrid).
It is **not** a raw L2 / cosine distance. This matches the Rust core, Python, WASM and (since
W1/API-02) the TypeScript wrapper `vantadb-ts` — every transport now reads `score` the same way. Raw
ANN distances stay on `searchVector()` / `search_vector()` (`distance`, lower-is-better).

The full per-transport field map (Rust core / WASM binding / TS wrapper / Node / Python / HTTP API)
lives in
[`WASM_API.md` → "Score vs distance semantics (WSM-10)"](WASM_API.md#score-vs-distance-semantics-wsm-10).
The Node-side rationale (the formula and the range per `distance_metric`) is documented inline in
the Rust source [`vantadb/native/src/lib.rs` `search()` docstring](../../vantadb/native/src/lib.rs).

`explainSearch(request)` returns `{ route, hits, fusion_report }` where each hit carries
`matched_tokens`, `matched_phrases`, and per-term BM25 contributions (`bm25_terms`), plus RRF ranks
when hybrid fusion ran.

### IQL (`query`)

```js
const result = await db.query('FROM docs WHERE text ~ "deploy plan", min = 0.7 FETCH text');
// { Read: GraphNodeRecord[] }        — SELECT-style reads (ids as decimal strings)
// { Write: { affected_nodes, message, node_id? } } — INSERT/UPDATE/DELETE/RELATE
// { StaleContext: { node_id } }      — rehydration required
```

`query(iql, abort?)` runs an IQL statement against the engine (FIND-268) and returns the
externally-tagged `QueryResult` enum — the same signature shape and wire shape as the WASM
(`Client.query`) and Python (`Client.query`) bindings; all `u128` ids travel as decimal strings.
Grammar and semantics: [`IQL.md`](IQL.md). The same surface is exposed by the TypeScript wrapper's
native backend (`NativeVantaDB.query`); a native binary older than `0.10.0` fails there with
`VANTADB_NOT_SUPPORTED` instead of a silent gap.

### Cooperative cancellation (`AbortHandle`, DIST-20)

`search()`, `query()`, `graphragSearch()` and `contextAssemble()` accept an optional trailing
`abort?: AbortHandle` argument:

```js
import { AbortHandle } from "vantadb/native";

const handle = new AbortHandle();
const pending = db.search(req, handle);
handle.abort(); // idempotent; safe before or after settle
```

`AbortHandle` is a **`Send`-safe cancellation token, not a DOM `AbortSignal`**: napi's `AbortSignal`
is `!Send` (`Rc` internals) and cannot enter a `#[napi]` tokio future, so the binding exposes its
own handle. Abort = **detach**: the promise settles as cancelled while the blocking op runs to
completion on the engine — the engine itself is never cancelled and `close()` never blocks on a
cancelled op. Wiring to a real `AbortSignal` is one line:
`signal.addEventListener("abort", () => handle.abort())`. A pre-fired handle fails the next op fast
with `Cancelled`.

### GraphRAG

```js
const result = await db.graphragSearch("docs", "vector database", undefined);
// { nodes: [{id, content, score, hop_distance}],
//   edges: [{source, target, label}],
//   context_text,
//   stats: { seeds_found, nodes_expanded, total_candidates, expansion_hops_used } }
```

`graphragSearch(namespace, query?, queryVector?, abort?)` runs the GraphRAG pipeline (seed → expand
→ retrieve → generate context) on a blocking thread (`spawn_blocking`). `id` / `source` / `target`
are decimal strings (u128 ids exceed `Number.MAX_SAFE_INTEGER`). An oversized `queryVector` is
rejected at the boundary. `abort` is the optional `AbortHandle` documented in
[Cooperative cancellation](#cooperative-cancellation-aborthandle-dist-20). Full pipeline semantics:
[`GRAPH_RAG.md`](GRAPH_RAG.md).

### Graph

```js
const db = await VantaDb.connect(":memory:");
await db.insertNode({ id: "42", content: "ada", fields: { name: { String: "Ada" } } });
await db.insertNode({ id: "43", content: "babbage" });
await db.addEdge("42", "43", "mentored");

const node = await db.getNode("42"); // { id: "42", fields: {…}, edges: [{ target: "43", label: "mentored", … }], … }
const visited = await db.graphBfs(["42"], 3, "Forward");
await db.removeEdge("42", "43", "mentored");
await db.deleteNode("42", "cleanup");
await db.close();
```

### Record lifecycle (versions & supersede)

```js
await db.put({ namespace: "lifecycle", key: "v1", payload: "first" });
await db.put({ namespace: "lifecycle", key: "v2", payload: "second" });
await db.supersede("lifecycle", "v1", "v2"); // both keys must exist and differ

const history = await db.versions("lifecycle", "v1"); // v1..vN ascending
const first = await db.getVersion("lifecycle", "v1", 1); // { … version: 1 }
const live = await db.get("lifecycle", "v1"); // live record carries superseded_by: "v2"
```

### Advanced search

```js
// Metadata-filtered count + delete (FilterItem: { field, op, value })
const n = await db.count("docs", [{ field: "lang", op: "Eq", value: { String: "en" } }]);
const deleted = await db.deleteByFilter("docs", [
  { field: "lang", op: "Eq", value: { String: "en" } },
]);
// op is one of: Eq | Neq | Gt | Lt | Gte | Lte (value uses the tagged VantaValue form)

// "More like this" from an existing record's vector
const similar = await db.similarToKey("docs", "seed-key", 5);

// Pin the dense-vector backend (null/undefined = automatic routing)
const flat = await db.searchWithMethod({ namespace: "docs", query_vector: [1, 0] }, "Flat");

// One call across namespaces (request.namespace is ignored)
const merged = await db.searchMulti(["docs", "notes"], {
  namespace: "",
  query_vector: [1, 0],
  top_k: 5,
});
```

### Maintenance

```js
const vacuum = await db.vacuum();
// { scanned_nodes, removed_nodes, reclaimed_bytes, duration_ms, success }

const rebuild = await db.rebuildIndex();
// { scanned_nodes, indexed_vectors, skipped_tombstones, duration_ms, derived_rebuild_ms, index_path, success }

const reclaimed = await db.compactLayout(); // bigint: estimated bytes reclaimed
await db.compactWal(); // flush + checkpoint reset + backend compaction
const purged = await db.purgeExpired(); // bigint: TTL-expired records removed
```

### Cognitive layer (DIST-19 facade over `vanta-memory`)

```js
// One recall pass — returns the recall JSON, or null when nothing yields.
const recall = await db.memoryRecall({
  user_text: "what does the user prefer?",
  session_key: "s-1",
  // scope?, max_results?, min_overlap?, team_id?, agent_id?,
  // allow_prefixes?, trust_aware?, now_ms?
});

// Compact a chat history under a token budget (pure function — safe to call
// while the database is closing).
const assembled = await db.contextAssemble({
  messages: chatHistory,
  token_budget: 4096,
  // protected_prefix?, compaction_ratio?, min_keep?
});

// LLM-free dream consolidation over one idle session (fail-closed on a
// non-idle session).
await db.memoryConsolidate({ session_id: "s-1", now_ms: Date.now() });

// Feed a recall outcome back into the record's confidence.
await db.memoryReinforce(recall.recalled_memories[0], "used");
```

These four methods are a thin facade over the `vanta-memory` crate (the cognitive layer — see
[`VANTA_MEMORY.md`](VANTA_MEMORY.md)); they exist only on this native binding, not on the WASM
build.

### Checkpoints

```js
await db.checkpointSave("./backup/export.jsonl"); // JSONL + integrity manifest
await db.checkpointLoad("./backup/export.jsonl"); // quarantined by default
await db.checkpointLoad("./backup/export.jsonl", false); // trusted source opt-out
```

## Error Handling

Rejected promises carry descriptive messages from the Rust engine, e.g.:

- `missing required field 'key'` — malformed input object
- `'query_vector' exceeds max vector dimension 10000` — FFI dimension cap
- `database is closing` — operation after `close()` began
- `invalid direction 'Sideways': expected 'Forward', 'Reverse', or 'Both'`

Engine failures are prefixed with the stable machine-readable code (`"{VANTADB_CODE}: {message}"`,
ERR-TS-01 — e.g. `VANTADB_NOT_FOUND: …`), so you can branch on `err.message` without an error class
hierarchy:

```js
try {
  await db.getNode("nope");
} catch (err) {
  if (String(err.message).startsWith("VANTADB_NOT_FOUND")) {
    // handle missing node
  }
  throw err;
}
```

Use `.catch()` or try/catch on every await; there is no error class hierarchy.

## Benchmark (PERF-BENCH-01)

A reproducible A/B harness comparing this native binding against the WASM SDK (`vantadb-ts`) on the
same operation mix. It prints numbers only — performance **claims** are published by the release
lead.

```bash
# from vantadb/native/
npm run bench                        # both backends, defaults
npm run bench -- --records 1000 --dim 384 --searches 200
npm run bench -- --backend native    # single backend
```

Prereqs: native binding built (`npm run build`) and `vantadb-ts` built
(`cd ../vantadb-ts && npm run build`). The final `JSON:` line on stdout is the machine-readable
contract.

> **Fairness caveat (by design):** the native backend runs persistent fjall storage (fsync
> included); the WASM backend in Node is in-memory only (no OPFS outside browsers). Native pays
> persistence costs WASM never sees.

## Code indexing (FIND-1083)

`await db.codeIndex(namespace, path, maxFiles?)` indexes a source tree into a namespace and returns
the index report JSON (same shape as the Python `code_index`). maxFiles defaults to 200 (cap 2000).
