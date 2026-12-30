---
title: TypeScript SDK Documentation
kind: reference
status: active
description:
  "Create a new in-memory instance. Accepts an optional Config object. To use persistent storage,
  call connect() or open() instead"
tags: [vantadb, api]
---

# TypeScript SDK Documentation

> **Stability:** the documented TypeScript SDK API is covered by the
> [Versioning & Stability Policy](VERSIONING.md).
>
> **Naming (ADR-0047 anti-stutter):** canonical names are `Client`, `Config`, `DbError`,
> `SearchHit`, `Value`, `Metadata`, `FilterOp`. Legacy `VantaDB`, `VantaConfig`, `VantaError`,
> `VantaValue`, … aliases were removed in 0.6.0 (AST-010). `VANTADB_*` error codes (wire) are
> intentionally unchanged.

## Installation

```bash
npm install vantadb
```

> **Note:** Requires Node.js 18+, Bun, or Deno. The package bundles pre-compiled WASM — no native
> build step needed. Also works in browsers via ESM.

## Quick Start

```ts
import { Client } from "vantadb";

// One async contract for both runtimes (ADR-0069):
// native in Node (when the platform .node is available), WASM elsewhere.
const db = await Client.open();

// Store a record
await db.put({
  namespace: "agent/main",
  key: "memory-1",
  payload: "The user prefers dark mode in all applications.",
  metadata: { theme: { String: "dark" } },
  vector: [0.1, 0.2, 0.3],
});

// Hybrid search
const hits = await db.search({
  namespace: "agent/main",
  query_vector: [0.1, 0.2, 0.3],
  text_query: "display mode",
  top_k: 10,
});

console.log(hits[0].record.payload);

await db.close();
```

### Runtime contract (ADR-0069)

- `Client.open(options?)` is the single factory: `backend: "auto" | "wasm" | "native"` (default
  `auto`), `path` (persistent database - native backend only), `native` and `wasm` per-backend
  options.
- Every public method is async on both backends, and errors always arrive as rejections (`DbError`
  with a stable code).
- `db.backend` reports the backend actually in use; `db.wasm` / `db.native` expose the
  backend-specific surfaces.
- `Client.create()` and `Client.connect()` are deprecated aliases of the same contract.
- The common surface (memory, basic graph, system/maintenance and export/import) is delegated on
  both backends (FIND-1102). Backend-specific methods (`vacuum`, `reopen`, version history, the
  cognitive layer on native; `operationalMetrics`, `parse`, `generateSnippet`,
  `recoverArchivedNodes` on WASM) reject with `VANTADB_NOT_SUPPORTED` on the other backend.
- Not delegated, because their return shapes diverge between backends: `graphBfs`, `graphDfs`,
  `graphFilteredTraversal`, `graphTopologicalSort`, `getNode` and `importRecords` — use the escape
  hatches (`db.wasm` / `db.native`) for those.

> The synchronous WASM API below (`Client.create()` returning a ready client) is still exported from
> `vantadb/ts/src/vantadb.js` during the migration window.

## API Reference

### Connecting

#### `Client.create(config?)`

```ts
static create(config?: Config): Client
```

Create a new in-memory instance. Accepts an optional `Config` object. To use persistent storage,
call `connect()` or `open()` instead.

**WASM note:** In WASM mode, `storage_path` in `Config` is ignored by `create()` (CODE-089) — the
default factory opens an in-memory WASM engine. For persistent storage, use `connect()` / `open()`
(Node on-disk), or in browsers `connect_persistent()` (OPFS) / `connect_idb()` (IndexedDB) /
`connect_worker()`. A console warning is emitted when `storage_path` is supplied to `create()` but
no persistent backend is selected.

#### `Client.connect(path?)`

```ts
static connect(path?: string): Client
```

If `path` is provided and not `":memory:"`, opens a persistent on-disk database. If `path` is empty,
omitted, or `":memory:"`, opens an in-memory engine.

#### `Client.open(path)`

```ts
static open(path: string): Client
```

Always opens a persistent database at the given filesystem path. Prefer `connect()` for portability.

#### `connect_idb(path)`

```ts
static connect_idb(path: string): Promise<Client>
```

Open a VantaDB instance with **IndexedDB-backed persistence** for browser environments. This is the
recommended persistence backend when OPFS (the Origin Private File System) is unavailable, or when
you need cross-tab coordination via `BroadcastChannel`.

**Availability:** `connect_idb` is exposed on the raw WASM constructor from `vantadb/wasm`. It is
**not** re-exported by the high-level `vantadb` wrapper — access it directly via the WASM import.

**Parameters:**

| Param  | Type     | Default | Description                                                                      |
| ------ | -------- | ------- | -------------------------------------------------------------------------------- |
| `path` | `string` | —       | Storage path / database identifier used as the IndexedDB object-store key prefix |

**Returns:** `Promise<Client>` — a fully loaded Client instance with all previously saved records
restored into memory.

**How it works:**

1. An inline JavaScript bridge (registered at wasm-bindgen time) connects to the `"VantaDB"`
   IndexedDB database with a `"state"` object store
2. On open, `load_idb()` reads the `db_state.json` key from IndexedDB and imports all stored records
   into memory
3. All mutations (`put`, `delete`, etc.) run in-memory — call `save_idb()` explicitly to persist
   changes to IndexedDB
4. Uses `web-locks` (`navigator.locks.request("vantadb-write")`) when available for multi-tab write
   coordination

**Full example:**

```ts
import { Client as WasmClient } from "vantadb/wasm";

// Open or create an IndexedDB-backed database
const db = await WasmClient.connect_idb("./my_brain");

// Insert records (in-memory — not yet persisted)
db.put({
  namespace: "notes",
  key: "note-1",
  payload: "IndexedDB persists VantaDB state in the browser.",
  metadata: { source: { String: "docs" } },
  vector: [0.1, 0.2, 0.3],
});

db.put({
  namespace: "notes",
  key: "note-2",
  payload: "Use save_idb() to write in-memory state to IndexedDB.",
  metadata: { source: { String: "docs" } },
  vector: [0.4, 0.5, 0.6],
});

// Persist to IndexedDB
await db.save_idb();

// Hybrid search
const hits = db.search({
  namespace: "notes",
  query_vector: [0.1, 0.2, 0.3],
  text_query: "IndexedDB",
  top_k: 10,
});

console.log(hits[0].record.payload);

// Delete persisted state from IndexedDB
await db.delete_idb();

db.close();
```

**IndexedDB vs OPFS:**

| Feature            | IndexedDB (`connect_idb`)                                                                                          | OPFS (`connect_persistent` / `connect_worker`)                                                                   |
| ------------------ | ------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------- |
| Browser support    | Universal (all modern browsers)                                                                                    | Requires Chromium-based browsers (Chrome, Edge, Opera)                                                           |
| Cross-tab sync     | ✅ `BroadcastChannel("vantadb-sync")` — sends `data-changed` notifications. Use `IdbStorage.subscribe()` to listen | ❌ None — two tabs writing to the same OPFS storage **silently corrupt** each other's data                       |
| Write coordination | ✅ `navigator.locks.request("vantadb-write")` (Web Locks API) when available                                       | ❌ No locking                                                                                                    |
| Write atomicity    | ✅ IDB transactions are atomic per `put`                                                                           | ❌ `createWritable` + `write` + `close` is not atomic — crash between write and close leaves indeterminate state |
| Storage limits     | Larger quota (~50% of disk), shared with other origin data                                                         | Same origin quota, shared with OPFS                                                                              |
| Incremental append | ❌ Not supported — full-dump only                                                                                  | ✅ `OpfsFile::append()` with `{keepExistingData: true}`                                                          |

**When to use `connect_idb`:**

- You need cross-tab consistency (multiple tabs writing to the same VantaDB)
- You need broader browser support (Safari, Firefox, mobile browsers)
- OPFS is unavailable or you prefer a simpler persistence model
- You want write atomicity guarantees via IDB transactions

**When to use OPFS (`connect_persistent` / `connect_worker`):**

- Single-tab Chromium-based applications
- You need incremental append capability
- You are working with very large datasets where full-dump overhead matters

**Related methods:**

| Method         | Description                                                                                                   |
| -------------- | ------------------------------------------------------------------------------------------------------------- |
| `save_idb()`   | Persist all in-memory records to IndexedDB. Serializes all records to `db_state.json` in the IDB object store |
| `load_idb()`   | Restore all records from IndexedDB into memory (called automatically on `connect_idb`)                        |
| `delete_idb()` | Delete all persisted state from IndexedDB (`db_state.json` key)                                               |

**Multi-tab notes:**

- The `BroadcastChannel` is named `"vantadb-sync"`. On every write or delete, a
  `{type: "data-changed", key}` message is broadcast to all other tabs
- Use `IdbStorage.subscribe(callback)` to listen for cross-tab changes. The callback receives the
  changed key as a `JsValue`
- Web Locks API (`navigator.locks`) provides best-effort write coordination, but last-write-wins
  semantics apply — there is no merge or conflict detection

#### `close()`

```ts
close(): void
```

Close the database and release underlying WASM engine resources. After `close()`, all public methods
throw an error. This is safer than relying on WASM GC/finalization to prevent use-after-free.

### Memory API (Namespace-Scoped)

#### `put()`

```ts
put(input: {
  namespace: string;
  key: string;
  payload: string;
  metadata?: Record<string, Value>;
  vector?: number[];
  sparse_vector?: Record<number, number>;  // sparse term weights by dimension id
  ttl_ms?: number;
}): MemoryRecord
```

Insert or update a memory record. The record is upserted — if a record with the same
`(namespace, key)` already exists, it is replaced and the `version` counter is incremented.

#### `putBatch()`

```ts
putBatch(inputs: Array<{
  namespace: string;
  key: string;
  payload: string;
  metadata?: Record<string, Value>;
  vector?: number[];
  sparse_vector?: Record<number, number>;  // sparse term weights by dimension id
  ttl_ms?: number;
}>): MemoryRecord[]
```

Insert or update multiple records in parallel (amortizes WAL flush and index updates; no fixed speedup ratio over sequential `put()` is certified in `docs/user/operations/BENCHMARKS.md`).

#### `get()`

```ts
get(namespace: string, key: string): MemoryRecord | null
```

Retrieve a record by namespace and key. Returns `null` if not found or if the record has expired.

#### `delete()`

```ts
delete(namespace: string, key: string): boolean
```

Delete a record. Returns `true` if the record existed and was deleted, `false` if it did not exist.

#### `list()`

```ts
list(namespace: string, options?: ListOptions): MemoryListPage
```

List records in a namespace with optional metadata filters, limit, and cursor pagination.

```ts
interface ListOptions {
  filters?: Record<string, Value>; // equality filter on metadata
  limit?: number; // default: 100
  cursor?: number; // from previous page's next_cursor
}

interface MemoryListPage {
  records: MemoryRecord[];
  next_cursor?: number;
}
```

#### `listNamespaces()`

```ts
listNamespaces(): string[]
```

List all namespaces in the database.

### Filters (`count` / `deleteByFilter` / `exportNamespace`)

These methods accept two interchangeable filter forms:

- the native `{field, op, value}` items (`op: "Eq" | "Neq" | "Gt" | "Gte" | "Lt" | "Lte"`);
- the canonical `$op` DSL shared with Python/MCP/CLI: `{field: value}` = implicit `$eq`,
  `{field: {"$gte": v, "$lt": v2}}` = range. A flat object is AND-combined; unknown `$op` keys throw
  `VANTADB_VALIDATION_ERROR` (never ignored).

Values accept plain JS values, tagged `Value`s (`{ String: "dark" }`), and `Date` instances (wire
form `DateTime`, RFC 3339).

```ts
db.count({
  namespace: "docs",
  filters: { when: { $gte: new Date("2026-06-01"), $lt: new Date("2026-12-01") } },
});
```

### Search

#### `search()`

```ts
search(request: SearchRequest): SearchHit[]
```

Hybrid search combining vector similarity and BM25 text search with RRF fusion.

```ts
interface SearchRequest {
  namespace: string;
  query_vector: number[];
  query_sparse?: Record<number, number>; // sparse query weights by dimension id (native backend)
  filters?: Record<string, Value>;
  text_query?: string; // BM25 lexical search term
  top_k?: number; // default: 10
  distance_metric?: "Cosine" | "Euclidean"; // default: "Cosine"
  explain?: boolean; // include score breakdown
  exclude_superseded?: boolean; // hide superseded + ended-window records (ADR-028/§D3-6)
  min_confidence?: number; // opt-in confidence floor [0, 1] (ADR-046 §D2)
  as_of_ms?: number; // valid-time point (ADR-046 §D3, SCH-07)
  valid_window?: ValidWindow; // {from_ms, to_ms} half-open overlap (SCH-07)
  include_quarantined?: boolean; // quarantine view, default false (ADR-046 §D5)
}

interface ValidWindow {
  from_ms: number;
  to_ms: number;
}
```

**v2 params (SCH-07, ADR-0046):** `as_of_ms` / `valid_window` filter on the valid-time axis (start
inclusive, end exclusive); `include_quarantined` opts into the quarantine view (default excludes
quarantined records); `min_confidence` is a confidence floor in `[0, 1]` rejected (never clamped)
when out of range. The same fields exist on `ListOptions` for `list()`, plus `min_confidence`.
`MemoryRecord` exposes the v2 fields (`valid_at_ms`, `invalid_at_ms`, `confidence_class`,
`confidence`, `last_validated_at_ms`, `derived_from`, `quarantined_at_ms`, `quarantine_reason`,
`quarantined_by`, `quarantine_review_due_ms`); the wire stays additive — old payloads without them
remain valid. The selective-abstention signal is page-shaped and lives on the HTTP/MCP envelopes
only (see [`BINDINGS_NAMESPACES.md`](BINDINGS_NAMESPACES.md)).

**Text-only and sparse (WIRE-03):** an empty `query_vector` with `text_query` selects text-only
(BM25) search. `query_sparse` is fused with the dense/text scores and requires the native backend
(`vantadb/native`) — the WASM backend throws instead of dropping the field silently.

**Score, not distance (W1/API-02, supersedes CODE-091):** the `score` field in `SearchHit` is a
**relevance score — higher is better** — matching the Rust core, WASM, Node, Python and HTTP
transports. The TS wrapper previously exposed the same number under the name `distance` with
inverted semantics; that rename was removed in W1 so every transport reads the field the same way.

**Cross-binding map:** see
[`WASM_API.md` → "Score vs distance semantics (WSM-10)"](WASM_API.md#score-vs-distance-semantics-wsm-10)
for the full per-transport field map (Rust core / WASM binding / TS wrapper / Node / Python / HTTP).
That section is the single source of truth for "which field carries which convention across which
transport"; this subsection is the TS-side rationale only.

**Cross-SDK convention (W1 parity):** every transport exposes the same field names — `score` for
memory/hybrid relevance and `distance` for raw ANN:

| SDK binding                      | Field on hit            | Convention                                                                   | Range                                                       |
| -------------------------------- | ----------------------- | ---------------------------------------------------------------------------- | ----------------------------------------------------------- |
| `vantadb-ts` (this SDK)          | `SearchHit.score`       | **higher is more relevant**                                                  | cosine `[-1.0, 1.0]`; Euclidean `(-∞, 0.0]`; BM25/RRF `≥ 0` |
| `vantadb` (Rust core)            | `MemorySearchHit.score` | higher is better (cosine `1.0 - distance`; Euclidean `-distance²` then sqrt) | `[-1.0, 1.0]` cosine; `(-∞, 0.0]` Euclidean                 |
| `vantadb-python`                 | `hit.score`             | higher is better                                                             | `[-1.0, 1.0]` cosine                                        |
| native backend                   | `{node_id, score}`      | higher is better                                                             | `[-1.0, 1.0]` cosine                                        |
| HTTP API (`POST /api/v2/search`) | `score`                 | higher is better                                                             | `[-1.0, 1.0]` cosine                                        |

The score semantics are pinned by `src/sdk/serialization/vector_types.rs::tests` (TS-03 integration
block: `score_roundtrips_through_serde_json`, `cosine_score_range_matches_documented_contract`,
`euclidean_score_supports_negative_values`, `cosine_sim_f32_zero_norm_returns_finite_zero`,
`euclidean_squared_distance_never_negative_under_fp_rounding`). A future change to the core formula
will fail CI before reaching `develop`.

When porting TS code from pre-W1 revisions, drop the inversion:
`hits.sort((a, b) => a.distance - b.distance)` becomes `hits.sort((a, b) => b.score - a.score)`.

#### `searchVector()`

```ts
searchVector(vector: number[], topK?: number): { node_id: string; distance: number }[]
```

Pure HNSW vector search against the low-level node graph. Returns distance-ranked results where
lower distance = more similar.

**WASM note:** `searchVector()` is the TypeScript wrapper name. It delegates to `search_vector()` on
the WASM binding (`vantadb-wasm`), which in turn calls the Rust core `Embedded::search_vector`.

#### `explainSearch()`

```ts
explainSearch(request: SearchRequest): any
```

Returns a detailed breakdown of how a search arrives at its results, including the planner route
(hybrid / text-only / vector-only), per-hit score breakdown, and RRF fusion report.

#### `graphragSearch()`

```ts
graphragSearch(namespace: string, query?: string, queryVector?: number[]): GraphRagResult
```

Runs the GraphRAG pipeline (seed → expand → retrieve → generate context) with the default
configuration (`seed_k=10`, `expansion_hops=2`, `max_expansion_nodes=100`, `retrieval_top_k=20`).
Returns the canonical `GraphRagResult` (`nodes` / `edges` / `context_text` / `stats`); ids are
decimal strings (u128). Available on both backends: the WASM `Client` and `NativeVantaDB`
(`vantadb/native`). Full pipeline semantics: [`GRAPH_RAG.md`](GRAPH_RAG.md).

### Graph API (Low-Level Node)

#### `insertNode()`

```ts
insertNode(
  id: number | bigint,
  content?: string,
  vector?: number[],
  fields?: Record<string, Value>
): void
```

Insert a graph node with optional content, vector, and metadata fields.

**BigInt note (CODE-090):** For IDs > 2^53, pass a `bigint` — JavaScript Numbers lose integer
precision above 2^53. Passing a non-safe-integer `number` throws.

#### `getNode()`

```ts
getNode(id: NodeId): NodeRecord | null
```

Retrieve a node by numeric ID. Returns `null` if not found or tombstoned.

#### `deleteNode()`

```ts
deleteNode(id: NodeId, reason?: string): void
```

Delete a node with an auditable reason. The node is tombstoned, not immediately removed from
storage.

#### `addEdge()`

```ts
addEdge(source: NodeId, target: NodeId, label?: string, weight?: number): void
```

Add a directed edge from source to target with an optional label and weight.

> **`NodeId` (W1/API-02):** `number | bigint` — safe-integer `number` or a `bigint` for ids above
> 2^53. Traversals (`graphBfs`, `graphDfs`, `graphTopologicalSort`, `graphIsDag`,
> `graphFilteredTraversal`, `graphDegree`) accept `NodeId[]` and reject unsafe numbers with a
> `DbError("INVALID_ARGUMENT")`.

#### `graphBfs()`

```ts
graphBfs(roots: NodeId[], maxDepth?: number): bigint[]
```

Breadth-first traversal from one or more root nodes. Returns visited node IDs in BFS order as
`bigint` (because the underlying VantaDB graph uses `u128` node IDs, which exceed
`Number.MAX_SAFE_INTEGER`).

#### `graphDfs()`

```ts
graphDfs(roots: NodeId[], maxDepth?: number): bigint[]
```

Depth-first traversal from one or more root nodes. Returns `bigint[]` of node IDs in DFS order.

#### `graphTopologicalSort()`

```ts
graphTopologicalSort(roots: NodeId[]): bigint[]
```

Topological sort of the subgraph reachable from the given roots. Returns `bigint[]` in topological
order.

#### `graphIsDag()`

```ts
graphIsDag(roots: NodeId[]): boolean
```

Check whether the subgraph reachable from the given roots is a Directed Acyclic Graph.

### Maintenance

| Method                                      | Description                                                                                                                                                                                                                                                      |
| ------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `flush()`                                   | Flush WAL and HNSW to storage for durability                                                                                                                                                                                                                     |
| `compactWal()`                              | Flush, reset the WAL checkpoint, re-open the shard files and compact the backend (no segment archival)                                                                                                                                                           |
| `purgeExpired()`                            | Purge expired records. Returns `bigint` count actually purged (a record re-written between the expiry scan and the delete is deferred to a later sweep; quarantined records are never purged by TTL — only `quarantinePromote`/`quarantineReject` take them out) |
| `rebuildIndex()`                            | Rebuild ANN (HNSW), derived, and text indexes                                                                                                                                                                                                                    |
| `reindexHnswFromText(namespace, pageSize?)` | Rebuild the HNSW index, paginating the namespace with `list()` (`pageSize` capped at 1000). Returns a report object (`scanned_nodes`, `indexed_vectors`, `success`) — the current typings declare it `unknown`                                                   |
| `compactLayout()`                           | BFS-order physical compaction of vector store. Returns `bigint`                                                                                                                                                                                                  |

> **Maintenance is not filesystem-bound.** `rebuildIndex()` and `reindexHnswFromText()` work on the
> WASM runtime (in-memory backend included) because they rewrite the index in place — only the
> `Export / Import` group below reaches `std::fs` and therefore fails on `wasm32-unknown-unknown`.

### Export / Import

| Method                             | Description                                                                                                                                                                                                                 |
| ---------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `exportNamespace(path, namespace)` | Export a namespace as JSONL                                                                                                                                                                                                 |
| `exportAll(path)`                  | Export all namespaces as JSONL                                                                                                                                                                                              |
| `verifyExportIntegrity(path)`      | Verify a JSONL export against its `.manifest.json` sidecar (`ok`/`mismatch`/`no_manifest`); `VANTADB_NOT_SUPPORTED` until the native binding forwards it (FIND-310)                                                         |
| `embedTexts(texts)`                | Embed a batch (≤128) with the active provider — EMB-13 envelope `{embeddings, model, dim, count, fallback, warning?}`; fails closed with `VANTADB_NOT_SUPPORTED` until the native binding forwards `embed_texts` (FIND-326) |
| `embeddingHealth()`                | Embedding setup probe (DEF-08); same fail-closed contract (FIND-326)                                                                                                                                                        |
| `importRecords(records)`           | Import records from a `MemoryRecord[]` array                                                                                                                                                                                |
| `importFile(path)`                 | Import records from a JSONL file                                                                                                                                                                                            |

### Text Index Diagnostics

| Method                           | Description                                                    |
| -------------------------------- | -------------------------------------------------------------- |
| `auditTextIndex(namespace?)`     | Structural audit of the text index for a namespace (or all)    |
| `auditTextIndexDeep(namespace?)` | Deep structural audit — decodes TF, positions, DF, doc lengths |
| `repairTextIndex()`              | Rebuild text index from canonical storage                      |

### Observability

| Method                                               | Description                                               |
| ---------------------------------------------------- | --------------------------------------------------------- |
| `operationalMetrics()`                               | Snapshot of runtime metrics. Returns `OperationalMetrics` |
| `capabilities()`                                     | Stable runtime capabilities. Returns `Capabilities`       |
| `generateSnippet(payload, query, withHighlighting?)` | Highlighted text snippet                                  |

### IQL Queries

```ts
query(query: string): QueryResult
```

Execute an IQL query string against the graph. Returns `QueryResult` which can be a `Read` (nodes),
`Write` (affected count), or `StaleContext`.

#### `parse()`

```ts
parse(query: string): AstJson
```

Parse an IQL statement into its **canonical AST JSON** without executing it. The projection is the
core's own (`vantadb::parser::parse_statement` + `serde_json`), so it matches the shape documented
in [IQL.md § AST JSON](./IQL.md#ast-json) and pinned by `test_ast_json_projection_shape`: externally
tagged enums (`{ Query: {...} }`), tuple variants as arrays
(`{ Relational: ["edad", "Eq", { Int: 28 }] }`), and the additive `null` fields (`limit`, `offset`,
`as_of_ms`, …) when absent. `AstJson` is `Record<string, unknown>` on purpose — mirroring the AST in
TS would drift on every grammar addition.

Parsing never touches the engine, so it cannot write and it is the one method that keeps working
after `close()`.

**Numeric caveat:** ids are safe — the core emits the six `u128` id fields as decimal strings
(ADR-0062), so they cross `JSON.parse` bit-exact; keep them as the strings the core returns and
never `Number()` them. **`Int` literals above `2^53` still lose precision** through this surface,
because every JSON _number_ becomes an IEEE-754 double (Python, which decodes with `json.loads`, is
exact). `parse()` returns an already-decoded object, so it cannot preserve such a literal at all; a
raw-text accessor is not available yet (ADR-0062, option O7). Parse failures throw `DbError` with
`code: "VANTADB_VALIDATION_ERROR"` and the core's positioned message
(`IQL parse error at line N, col M: …`, both 1-based); the position is also available structurally
as `details.line` / `details.col`, so callers never parse the message (see
[IQL.md § Error Handling](./IQL.md#error-handling)).

```ts
const ast = db.parse("FROM Person p WHERE edad == 28 FETCH name");
console.log((ast.Query as Record<string, unknown>).from_entity); // "Person"
```

## Types

### `Value`

```ts
type Value =
  | { String: string }
  | { Int: number }
  | { Float: number }
  | { Bool: boolean }
  | { DateTime: string }
  | "Null"
  | { ListString: string[] }
  | { ListInt: number[] }
  | { ListFloat: number[] }
  | { ListBool: boolean[] }
  | { ListDateTime: string[] };
```

> `Map`/`Array` (the recursive composites of the Rust `Value`, EGO-10) are not
> yet typed or normalized by this wrapper: its guards reject them. The native
> binding (`vantadb-node`, `VantaValue` in its `index.d.ts`) does type them.

`Value` is an **externally-tagged** union: the variant name is the sole key and the value sits
directly under it (`{ String: "dark" }`), not a `{ type, value }` pair. The variant names match the
Rust `Value` enum in `src/sdk/types.rs` and are what crosses the WASM/native boundary — with one
exception: `Null` is a **unit variant**, so it has no payload wrapper and crosses as the bare string
`"Null"` (the same shape the native binding always used). Writing `{ Null: null }` still works as
input (it is normalized to `"Null"`), but the engine never returns it (FIND-1022).

**Input accepts three shapes** (`MetadataInput` = `Record<string, UntrustedInput>`), normalized to
the tagged form on the way in:

| You may pass                                                                 | Normalized to                                                                   |
| :--------------------------------------------------------------------------- | :------------------------------------------------------------------------------ |
| Plain JS value — `{ lang: "en" }`, `{ n: 3 }`, `{ ok: true }`, `{ x: null }` | `String` / `Int` · `Float` / `Bool` / `Null` (number → `Float` unless integral) |
| JS `Date`                                                                    | `DateTime` (RFC 3339 string)                                                    |
| Already-tagged `Value` — `{ lang: { String: "en" } }`                        | passed through unchanged (`{ Null: null }` too, normalized to `"Null"`)         |

So `{ theme: "dark" }` and `{ theme: { String: "dark" } }` are equivalent inputs; **records returned
by the engine always use the tagged form**. `normalizeValue()` (`vantadb/ts/src/metadata.ts`)
rejects a mismatched payload (e.g. `{ ListInt: [1.5] }`) with a `DbError` rather than coercing it.

### `MemoryRecord`

```ts
interface MemoryRecord {
  namespace: string;
  key: string;
  payload: string;
  metadata: Record<string, Value>;
  created_at_ms: string; // u64 as string
  updated_at_ms: string; // u64 as string
  version: string; // u64 as string
  node_id: string; // u64 as string
  vector?: number[];
  expires_at_ms?: string; // u64 as string, present if TTL was set
}
```

Numeric timestamp fields are serialized as strings to preserve u64 precision over JSON
serialization.

### `SearchHit`

```ts
interface SearchHit {
  record: MemoryRecord;
  score: number; // relevance — higher is better (W1/API-02)
  explanation?: SearchExplanationHit;
}
```

### `OperationalMetrics`

`OperationalMetrics` contains 37+ fields grouped by subsystem:

- **Startup:** `startup_ms`, `wal_replay_ms`, `wal_records_replayed`
- **ANN rebuild:** `ann_rebuild_ms`, `ann_rebuild_scanned_nodes`
- **Derived index:** `derived_rebuild_ms`, `derived_prefix_scans`, `derived_full_scan_fallbacks`
- **Text index:** `text_index_rebuild_ms`, `text_postings_written`, `text_index_repairs`,
  `text_lexical_queries`, `text_lexical_query_ms`, `text_candidates_scored`,
  `text_consistency_audits`, `text_consistency_audit_failures`
- **Hybrid:** `hybrid_query_ms`, `hybrid_candidates_fused`, `planner_hybrid_queries`,
  `planner_text_only_queries`, `planner_vector_only_queries`
- **Export/Import:** `records_exported`, `records_imported`, `import_errors`
- **Memory:** `process_rss_bytes`, `process_virtual_bytes`, `hnsw_nodes_count`,
  `hnsw_logical_bytes`, `mmap_resident_bytes`, `volatile_cache_entries`, `volatile_cache_cap_bytes`
- **Jemalloc:** `jemalloc_allocated_bytes`, `jemalloc_active_bytes`, `jemalloc_metadata_bytes`,
  `jemalloc_resident_bytes`, `jemalloc_mapped_bytes`, `jemalloc_retained_bytes`

All numeric fields are `string` (u64 serialized over WASM boundary).

### `Capabilities`

```ts
interface Capabilities {
  runtime_profile: string; // "Enterprise" | "Performance" | "LowResource"
  persistence: boolean;
  vector_search: boolean;
  iql_queries: boolean;
  read_only: boolean;
}
```

### `Config`

```ts
interface Config {
  storage_path?: string; // ignored in WASM (CODE-089)
  read_only?: boolean;
  rss_threshold?: number;
  memory_limit?: number;
}
```

## Error Handling

Every error thrown by the SDK is an instance of the `DbError` class (see
[`vantadb/ts/src/errors.ts`](../../vantadb/ts/src/errors.ts)). All errors carry a stable `code` from
the 13-element `ERROR_CODES` contract — **branch on `code`, never on `message` text**.

> **Canonical reference:** [`docs/api/ERROR_HANDLING.md`](ERROR_HANDLING.md) documents the full code
> table, `is_retriable()` / `recovery_hint()` semantics, MCP `-320xx` mapping, and the upcoming
> `VANTADB_`-prefixed codes from `ERR-CORE-01`.

### `ERROR_CODES` (13 — contract surface)

```ts
import { ERROR_CODES, DbError, wrapWasmError } from "vantadb";

const codes = ERROR_CODES;
// {
//   CLOSED: "VANTADB_CLOSED",
//   WASM_ERROR: "VANTADB_WASM_ERROR",
//   VALIDATION_ERROR: "VANTADB_VALIDATION_ERROR",
//   NOT_FOUND: "VANTADB_NOT_FOUND",
//   INVALID_ARGUMENT: "VANTADB_INVALID_ARGUMENT",
//   CORRUPT: "VANTADB_CORRUPT",
//   SERIALIZATION: "VANTADB_SERIALIZATION",
//   RESOURCE_LIMIT: "VANTADB_RESOURCE_LIMIT",
//   QUOTA_EXCEEDED: "VANTADB_QUOTA_EXCEEDED",
//   TIMEOUT: "VANTADB_TIMEOUT",
//   BUSY: "VANTADB_BUSY",
//   IO_ERROR: "VANTADB_IO_ERROR",
//   NOT_SUPPORTED: "VANTADB_NOT_SUPPORTED",
// }
```

| Code (wire value)          | Meaning                                                                                                       | Source Rust variant(s)                                                                                                                                                            | Retriable |
| -------------------------- | ------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | :-------: |
| `VANTADB_VALIDATION_ERROR` | Input failed validation                                                                                       | `DimensionMismatch`, `DuplicateNode`, `Validation`, `InvalidInput`, `IqlParse`, `UnsupportedOperation`, `NoVectorForKey`, `NodeIdCollision`, `CycleDetected`, `ExecutionConflict` |    ❌     |
| `VANTADB_NOT_FOUND`        | Requested entity does not exist                                                                               | `NodeNotFound`, `NotFound`                                                                                                                                                        |    ❌     |
| `VANTADB_TIMEOUT`          | Operation exceeded its time budget                                                                            | `Timeout`                                                                                                                                                                         |    ✅     |
| `VANTADB_BUSY`             | Resource locked or not initialized                                                                            | `DatabaseBusy`, `NotInitialized`                                                                                                                                                  |    ✅     |
| `VANTADB_RESOURCE_LIMIT`   | Memory / disk / backpressure limit exceeded                                                                   | `ResourceLimit`                                                                                                                                                                   |    ✅     |
| `VANTADB_CORRUPT`          | Persisted data is corrupt or incompatible format                                                              | `WALVersionMismatch`, `IncompatibleFormat`, `Serialization`, `Schema`, `Restore`, `Backup`                                                                                        |    ❌     |
| `VANTADB_INVALID_ARGUMENT` | Caller passed a malformed argument                                                                            | `Iql`                                                                                                                                                                             |    ❌     |
| `VANTADB_IO_ERROR`         | Filesystem or backend I/O failure                                                                             | `Io`, `Wal`, `Backend`, `Cli`, `Search`, `Runtime`                                                                                                                                |    ✅     |
| `VANTADB_SERIALIZATION`    | Serialization/deserialization failure at the binding layer                                                    | binding-layer `ERR_SERIALIZATION` / `VANTADB_SERIALIZATION` wire codes and TS serializer failures (the core `code()` groups `Serialization` under `VANTADB_CORRUPT`)              |    ❌     |
| `VANTADB_QUOTA_EXCEEDED`   | Storage/record quota exceeded                                                                                 | binding-layer `ERR_QUOTA_EXCEEDED` / `VANTADB_QUOTA_EXCEEDED` and `quota exceeded` messages (the core `code()` groups `QuotaExceeded` under `VANTADB_RESOURCE_LIMIT`)             |    ❌     |
| `VANTADB_WASM_ERROR`       | Generic WASM-binding fallback                                                                                 | `Generic` (only when no `code` is attached)                                                                                                                                       |    ❌     |
| `VANTADB_CLOSED`           | Operation on a closed database handle                                                                         | (lifecycle, not in `DbError`)                                                                                                                                                     |    ❌     |
| `VANTADB_NOT_SUPPORTED`    | Operation has no primitive in the underlying binding — the SDK fails honestly instead of fabricating a result | SDK-level only (FIND-536): not emitted by `Error::code()`; the core's `UnsupportedOperation` variant maps to `VANTADB_VALIDATION_ERROR`                                           |    ❌     |

> **Resolved (`ERR-TS-01`):** the `VANTADB_` prefix from `Error::code()` is now live on the
> TS/WASM/Node wire — the values above are the contract. TS keeps unprefixed _keys_
> (`ERROR_CODES.BUSY === "VANTADB_BUSY"`). BREAKING for code that compared `err.code` against the
> unprefixed strings.

### `DbError` class shape

> **Compat (removed in 0.6.0, AST-010):** the `VantaError` alias was deleted
> (`export type VantaError = DbError` and the value alias are gone). New code uses `DbError`; the
> serialized `name = "VantaError"` wire value is unchanged.

```ts
import { DbError } from "vantadb";

export class DbError extends Error {
  readonly code: string; // one of the 13 VANTADB_* codes above
  readonly details?: unknown; // structured payload (Rust variant fields)
  readonly timestamp: Date;
  // readonly cause?: unknown;  // ES2022 ErrorOptions — set by wrapWasmError/wrapNativeError

  toJSON(): {
    name: string;
    code: string;
    message: string;
    details?: unknown;
    timestamp: string; // ISO-8601
  };
}
```

### `wrapWasmError` — boundary classification

The WASM binding preserves the structured `code` (via the WASM backend's `to_js_err`). When that is
missing (older pkg builds), `wrapWasmError` falls back to `classifyWasmError`, which uses
message-prefix regex mirroring the `Display` strings in `src/error.rs`.

`to_js_err` also attaches `raw_code` — the canonical `Error::code()` value from the Rust core
(FFI-02). `wrapWasmError` prefers it, because `code` is the _coarse_ `VantaErrorCode`: it folds
`Validation`, `InvalidInput`, `Iql` and `IqlParse` into one `ERR_INVALID_INPUT`
(`vantadb-ffi-core/src/lib.rs:257-260`), which would rewrite every engine validation error as
`VANTADB_INVALID_ARGUMENT`. The table above is the resolved contract.

> **Surface change (FIND-728):** two codes now reach TS callers as the core defines them instead of
> through the coarse alias — `Error::InvalidInput` → `VANTADB_VALIDATION_ERROR` (was
> `VANTADB_INVALID_ARGUMENT`) and `Error::ResourceLimit` / `QuotaExceeded` →
> `VANTADB_RESOURCE_LIMIT` (was `VANTADB_QUOTA_EXCEEDED`). Both are contract-correct per the table
> above; code that branches on the old values must be updated. A pkg built before FFI-02 carries no
> `raw_code` and keeps the previous behaviour.

```ts
import { DbError, wrapWasmError } from "vantadb";

try {
  db.put({ namespace: "ns", key: "k", payload: "hello" });
} catch (err) {
  const vantaErr = wrapWasmError(err, "db.put");
  switch (vantaErr.code) {
    case "VANTADB_VALIDATION_ERROR":
      console.warn("validation failed:", vantaErr.details);
      break;
    case "VANTADB_BUSY": // is_retriable
      await sleep(100);
      return retry();
    case "VANTADB_NOT_FOUND":
      throw new Error("resource missing");
    default:
      throw vantaErr;
  }
}
```

### Cause chain (TS 4.4+)

> Since `ERR-TS-01`, `wrapWasmError`/`wrapNativeError` set `DbError.cause` to the original thrown
> value (ES2022 `ErrorOptions`), while `details` keeps its legacy shape (`{name, stack}` or
> `{original}`) for backward compatibility:

```ts
try {
  await db.put(record);
} catch (err) {
  if (err instanceof DbError && err.cause instanceof Error) {
    console.error("root cause:", err.cause.message);
  }
}
```

### Lifecycle errors (closed handle)

Calling any method that touches the engine after `close()` throws a `DbError` with
`code: "VANTADB_CLOSED"`. The pure `parse()` is the exception (`docs/api/BINDINGS_NAMESPACES.md`).
This is safer than relying on WASM GC/finalization to prevent use-after-free:

```ts
db.close();
try {
  db.get("ns", "k");
} catch (err) {
  if (err instanceof DbError && err.code === "VANTADB_CLOSED") {
    console.warn("db was closed");
  }
}
```

## WASM vs Node.js Differences

| Feature     | WASM (browser / Bun / Deno)                                                                                                                                                             | Node.js with `connect()` |
| ----------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------ |
| Persistence | In-memory by default (`storage_path` ignored, CODE-089). Use `connect_idb()` for IndexedDB persistence in browsers, or `connect_persistent()` / `connect_worker()` for OPFS in Chromium | On-disk at given path    |
| Threading   | Single-threaded                                                                                                                                                                         | Multi-threaded (Tokio)   |
| File I/O    | Limited (export/import works via JS APIs)                                                                                                                                               | Full filesystem access   |
| Memory      | WebAssembly heap (limited)                                                                                                                                                              | Native heap              |

## Native backend (Node.js — `NativeVantaDB` via `vantadb/native`)

The WASM wrapper above is the default backend (in-memory, browsers/Bun/Deno). For **real filesystem
persistence on Node.js** (fjall backend with WAL/fsync — which WASM cannot provide, CODE-089), use
the **native backend** [`NativeVantaDB`](../../vantadb/ts/src/native.ts), powered by the vendored
native binding (`vantadb/native`) napi-rs binding (async API, platform-specific `.node` binaries).

> **Engines:** the native backend requires `node>=22.19` (source: `vantadb/ts/package.json`
> `engines`). The WASM wrapper additionally works on Node.js 18+, Bun, Deno, and browsers (see
> `## Runtimes` below).

```ts
import { NativeVantaDB } from "vantadb"; // also re-exported via `.`
import { NativeVantaDB as NativeVantaDBSubpath } from "vantadb/native"; // dedicated subpath

// In-memory native engine
const mem = await NativeVantaDB.connect(":memory:");

// Persistent native engine (fjall/WAL/fsync) — the key differential vs WASM
const db = await NativeVantaDB.connect("./vanta_data");

await db.put({ namespace: "notes", key: "n1", payload: "hello", vector: [0.1, 0.2, 0.3] });
await db.flush();
await db.close();
```

**When to use which:**

| Need                                          | Use                                                                                                 |
| --------------------------------------------- | --------------------------------------------------------------------------------------------------- |
| Browser / Bun / Deno / zero-install           | WASM wrapper (`Client.create()` / `connect()`)                                                      |
| Node.js + persistent on-disk (crash-safe WAL) | Native backend (`NativeVantaDB.connect(path)`)                                                      |
| SSR / server components                       | Create lazily in client-only code; on Node prefer native (see `vantadb/ts/README.md` §SSR guidance) |

**Notes:**

- `NativeVantaDB` methods are **async** (the engine runs on background threads via `spawn_blocking`,
  so the JS thread is never blocked); the WASM `Client` API is synchronous.
- The native `.node` binary is **platform-specific**. If it is missing for the current platform,
  every method throws a `DbError` with a canonical `VANTADB_*` code — browsers must use the WASM
  wrapper instead.
- Error surface is identical: `wrapNativeError` maps to the same 13-code `ERROR_CODES` contract as
  `wrapWasmError` (`VANTADB_*`, branch on `code`), covered by
  `vantadb/ts/src/__tests__/native-error.test.ts` (TS-02/ERR-TS-01).
- Package layout: `vantadb/native` → `dist/native.js` + `dist/native.d.ts` (shipped inside
  `files: ["dist/"]`; verify with `npm pack --dry-run`). See also
  [`vantadb/ts/README.md` → one package, two backends](../../vantadb/ts/README.md#one-package-two-backends).

## Runtimes

| Runtime       | Status |
| ------------- | ------ |
| Node.js 18+   | ✅     |
| Bun           | ✅     |
| Deno          | ✅     |
| Browser (ESM) | ✅     |

## Data Types (Subpath Import)

```ts
import type { Config, SearchHit, OperationalMetrics } from "vantadb/types";
```
