---
title: Python SDK Documentation
kind: reference
status: active
description: "Python SDK reference — Client, memory records, cognitive layer (memory_capture/memory_recall), async client and typed errors"
tags: [vantadb, api]
---

# Python SDK Documentation

> **Stability:** the documented Python SDK API is covered by the [Versioning & Stability Policy](VERSIONING.md).
>
> **Naming (ADR-0047 anti-stutter):** canonical names are `Client`, `Record`,
> `SearchHit` (`Hit` alias), `ListResult`, `Vector`, `SearchRequest`.
> Legacy `VantaDB`, `VantaMemoryRecord`, `VantaSearchHit`, `VantaListResult`,
> `VantaVector`, `VantaError` aliases were removed in 0.6.0 (AST-010).
> Memory-record ops live on the `db.memory` sub-client with short names
> (`get` / `list` / `delete` / `search` — TS `MemoryClient` parity, AST-012).
> Flat `get` / `delete` are node-level (graph-domain) ops in Python, unlike
> TS/WASM, so the memory path is always `db.memory.*` (see
> [BINDINGS_NAMESPACES.md](BINDINGS_NAMESPACES.md#naming-hazard-reminder)).
> The flat `*_memory` surnames were removed (direct rename, no aliases).

## Installation

```bash
pip install vantadb-py
```

> **Note:** Requires Python 3.11+ and Rust toolchain (maturin) for building from source. Pre-built wheels are available for linux/amd64, linux/arm64 (aarch64), macOS (arm64/x86_64), and Windows (amd64).

## Quick Start

```python
import vantadb

db = vantadb.Client("./vanta_data")

db.put(
    namespace="agent/main",
    key="memory-1",
    payload="The user prefers dark mode in all applications.",
    vector=[0.1] * 384,  # VectorInput: List[float], Vector, or np.ndarray
)

# Hybrid search (memory API)
# `search()` returns a plain Python list of `SearchHit` objects.
hits = db.search(
    namespace="agent/main",
    text_query="What display mode does the user prefer?",
    query_vector=[0.1] * 384,
)
print(hits)

# Generate a snippet highlighting the match
if hits:
    payload = hits[0].payload
    snippet = db.generate_snippet(
        payload=payload,
        text_query="display mode",
        with_highlighting=True
    )
    print(f"Snippet: {snippet}")
```

*Note: For more details on search execution, see Hybrid Search.*

## Import name

Use the canonical import:

```python
import vantadb
```

`import vantadb_py` remains available as a deprecated compatibility alias
(pointing at the same compiled module and emitting a `DeprecationWarning`).
Removal target: **v1.0.0** — a deferral, pending owner sign-off: removing the
name means renaming the native module (`module-name` + `#[pymodule]` + 52 import
sites), not deleting a file. A pre-1.0 MINOR would also be legal, see
[DEPRECATIONS.md](DEPRECATIONS.md).
The distribution on PyPI is `vantadb-py`; the canonical importable module is
`vantadb`. See [ADR-0030](../dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md)
for the full brand-identity decision.

## Domain Sub-clients

Every namespaced memory method is reachable through the **`db.memory`**
domain sub-client with short names (`get`/`list`/`delete`/`search`,
TS `MemoryClient` parity); `db.graph`, `db.system`, `db.wiki` group the
remaining domains. Sub-clients are pure organizational sugar — shared-name
calls forward verbatim to the same-named flat method with identical
signatures and results.

> **Canonical paths (AST-012, no aliases):** `db.memory.get(...)`,
> `db.memory.list(...)`, `db.memory.delete(...)`, `db.memory.search(...)`.
> The flat `memory.get` / `memory.list` / `memory.delete` methods were
> removed; node-level ops are `insert_node` / `get_node` / `delete_node`
> (W1/API-02 — the bare `insert`/`get`/`delete` flat methods were removed).
> Canonical method→domain map: [BINDINGS_NAMESPACES.md](BINDINGS_NAMESPACES.md).

```python
# memory — namespace+key records, search, supersede, TTL
record = db.memory.put(namespace="ns", key="k", payload="...", vector=[0.1] * 384)
record = db.memory.get(namespace="ns", key="k")
hits = db.memory.search(namespace="ns", query_vector=[0.1] * 384)
hits = db.memory.search_multi(namespaces=["ns", "kb"], query_vector=[0.1] * 384)
db.memory.supersede(namespace="ns", old_key="draft-v1", new_key="draft-v2")

# graph — node/edge CRUD + traversals
# NOTE (W1/API-02): node ops are insert_node/get_node/delete_node — the same
# canonical names as WASM/TS/Node (memory records are db.memory.*).
db.graph.insert_node(id=42, content="...", vector=[0.1] * 384)
node = db.graph.get_node(id=42)
reachable = db.graph.graph_bfs(roots=[42], max_depth=3)
ranks = db.graph.graph_page_rank(roots=[42])

# wiki — summary-node archive recovery
nodes = db.wiki.recover_archived_nodes(summary_id="42")

# system — lifecycle, metrics, IQL, maintenance, import/export
print(db.system.capabilities())
result = db.system.query("(match (node :content \"rust\") (return node))")
db.system.flush()
```

Notes:

- Each attribute returns a lightweight delegate that holds a reference to the parent `Client`; calls are forwarded with identical signatures and results.
- The full member lists per sub-client — and the authoritative counts — are fixed by [`BINDINGS_NAMESPACES.md`](BINDINGS_NAMESPACES.md) (Python section); this page deliberately does not restate them (one fact, one file). Some methods are flat-only (for example the cognitive-layer methods documented below) and are not reachable through a sub-client delegate.
- `AsyncClient` exposes `db.memory` (`get`/`list`/`delete`); all other
  async methods stay flat.

## API Reference

### Constructor

```python
vantadb.Client(
    db_path: str,
    memory_limit_bytes: Optional[int] = None,
    read_only: bool = False,
    backend: Optional[str] = None,
) -> Client
```

### Module-Level Functions

#### `connect()`

```python
vantadb.connect(
    path: str,
    memory_limit: Optional[int] = None,
    read_only: bool = False,
    backend: Optional[str] = None,
) -> Client
```

Alternative constructor. Accepts a filesystem path, empty string `""`, or `":memory:"` for an in-memory database. This is equivalent to `Client(db_path=path, memory_limit_bytes=memory_limit, read_only=read_only, backend=backend)`.

```python
import vantadb

# In-memory database
db = vantadb.connect(":memory:")

# Persistent database with memory limit
db = vanta.connect("./my_brain", memory_limit=256 * 1024 * 1024)
```

### Memory API (Namespace-Scoped)

#### `put()`

```python
db.put(
    namespace: str,
    key: str,
    payload: str,
    metadata: Optional[dict] = None,
    vector: Optional[VectorInput] = None,
    ttl_ms: Optional[int] = None,
    sparse_vector: Optional[dict] = None,
    confidence: Optional[float] = None,
) -> Record
```

Insert or update a memory record. The `metadata` is a dict of scalar fields.
`sparse_vector` is an optional `{dimension_id: weight}` dict (u32 dimension ids,
finite floats) that participates in sparse search alongside the dense vector —
the same shape WASM/TS `put()` accept. Keys must be Python `int`s (`{7: 1.5}`);
numeric-string keys (`{"7": 1.5}`) are rejected, unlike the JS bindings where
object keys are always strings.

`confidence` (FIND-199) declares the record's confidence in `[0, 1]` for
asserted records (ADR-046 §D4); `None` keeps the default `D_a` (`1.0`).
Out-of-range or non-finite values are rejected with `ValidationError`,
never clamped.
#### `put_batch()`

```python
db.put_batch(
    records: List[dict],
    confidence: Optional[float] = None,
) -> List[Record]
```

Insert or update multiple records from an **array of objects** (W1/API-02 —
the same shape as WASM `put_batch`, TS `putBatch` and Node `putBatch`). Each
dict mirrors the `put()` keyword arguments; `key` is required and
`namespace` defaults to `"default"`. The `confidence` kwarg is a batch-level
default in `[0, 1]`; a per-record `"confidence"` key takes precedence over it
(FIND-199):

```python
db.put_batch([
    {"namespace": "agent/default", "key": "k1", "payload": "payload1",
     "vector": [0.1] * 384, "metadata": {"f": "v"}, "ttl_ms": None},
    {"namespace": "agent/default", "key": "k2", "payload": "payload2",
     "vector": [0.2] * 384},
])
```

Per-record `namespace` routes each record independently (ERR-030). Metadata
accepts the same scalar values as `put()` (`str`, `int`, `float`, `bool`,
`datetime`, homogeneous lists); `sparse_vector` (optional `{dim: weight}` dict)
follows the same shape as `put()`. For zero-copy ingestion of a 2D NumPy vector
matrix use `put_batch_raw(vectors, keys, ...)` (PERF-15 buffer path).

> **Atomicity (current contract):** `put_batch` is atomic **per chunk** — records are processed in chunks of `batch_size` (default 1000); if a middle chunk fails, earlier chunks are already committed. Not all-or-nothing (fix tracked: FIND-221).

Returns a list of `Record` objects in input order.

#### `search_multi()` (W1/API-02)

```python
db.search_multi(
    namespaces: List[str],
    query_vector: VectorInput,
    filters: Optional[dict] = None,
    text_query: Optional[str] = None,
    top_k: int = 10,
    distance_metric: Optional[str] = None,
    explain: bool = False,
    exclude_superseded: bool = False,
    query_sparse: Optional[dict] = None,
    min_confidence: Optional[float] = None,
    as_of_ms: Optional[int] = None,
    valid_window: Optional[dict] = None,
    include_quarantined: bool = False,
) -> List[SearchHit]
```

Hybrid search across several namespaces in one call: each namespace is
searched independently and results are merged by descending `score`, capped
at `top_k` globally. `namespaces` must be non-empty. Also available as
`db.memory.search_multi(...)`. `query_sparse` accepts the same
`{dimension_id: weight}` dict as `memory.search()`.

```python
hits = db.search_multi(["docs", "kb"], [0.1] * 384, top_k=5)
```

#### `memory.get()`

```python
db.memory.get(
    namespace: str,
    key: str,
) -> Optional[Record]
```

#### `memory.delete()`

```python
db.memory.delete(
    namespace: str,
    key: str,
) -> bool
```

#### `memory.list()`

```python
db.memory.list(
    namespace: str,
    filters: Optional[dict] = None,
    limit: int = 100,
    cursor: Optional[int] = None,
    exclude_superseded: bool = False,
    as_of_ms: Optional[int] = None,
    valid_window: Optional[dict] = None,
    include_quarantined: bool = False,
    min_confidence: Optional[float] = None,
) -> ListResult
```

Returns a `ListResult` object with `.records`, `.total_count`, and `.next_cursor`. Supports `__getitem__` for dict-style access (`result["records"]`, `result["next_cursor"]`) and `__iter__` for record iteration. The SCH-07 v2 params (`as_of_ms`, `valid_window` `{"from_ms", "to_ms"}`, `include_quarantined`, `min_confidence`) mirror the SDK wire names (ADR-0046 §D2/§D3/§D5).

> **Semantics of `page.total_count` vs `db.count()`:** `page.total_count` represents the number of records returned in the current page/filter window (equivalent to `len(page.records)`). To obtain the full cardinality of records in a namespace, call `db.count(namespace)` (or `db.memory.count(namespace)`).

```python
page = db.memory.list("ns", limit=10)
for record in page:
    print(record.key, record.payload)

# Dict-style access
records = page["records"]
next_cursor = page["next_cursor"]
```

#### `memory.search()`

```python
db.memory.search(
    namespace: str,
    query_vector: VectorInput,
    filters: Optional[dict] = None,
    text_query: Optional[str] = None,
    top_k: int = 10,
    distance_metric: Optional[str] = None,
    method: Optional[str] = None,
    explain: bool = False,
    exclude_superseded: bool = False,
    query_sparse: Optional[dict] = None,
    min_confidence: Optional[float] = None,
    as_of_ms: Optional[int] = None,
    valid_window: Optional[dict] = None,
    include_quarantined: bool = False,
) -> List[SearchHit]
```

Search namespace-scoped persistent memory records by vector + filters + text_query.

`query_sparse` is an optional `{dimension_id: weight}` dict fused with the
dense/text scores (sparse search). An empty `query_vector` with `text_query`
selects **text-only** (BM25) search; with `query_sparse` it runs sparse-only.

```python
hits = db.search("ns", [], text_query="quick brown fox")          # text-only
hits = db.search("ns", [0.1] * 384, query_sparse={7: 1.5, 42: 0.75})
```

The `method` parameter accepts `"ivf"`, `"scann"`, `"flat"`, or `"hnsw"` to explicitly override the dense-vector index backend. `None` (default) keeps automatic engine routing.

The `exclude_superseded` parameter (default `False`) controls whether superseded records are filtered from results (ADR-0028); it also drops records whose validity window already ended (`invalid_at_ms <= now`, ADR-0046 §D3-6). The SCH-07 v2 params: `min_confidence` (opt-in floor in `[0, 1]`; out-of-range is rejected, never clamped), `as_of_ms` (valid-time point), `valid_window` (`{"from_ms", "to_ms"}` half-open overlap), `include_quarantined` (default `False`; quarantined records are excluded from search/list/retrieval, while `get` always returns them with visible state).

`Record` and `SearchHit` expose the v2 fields as typed getters (same wire names):
`valid_at_ms`, `invalid_at_ms`, `confidence_class`, `confidence`,
`last_validated_at_ms`, `derived_from`, `quarantined_at_ms`,
`quarantine_reason`, `quarantined_by`, `quarantine_review_due_ms`. `Record`
also mirrors them in `__getitem__`. Semantics and calibration limits:
[`scores.md`](scores.md).
#### `search_vector()`

```python
db.search_vector(
    vector: VectorInput,
    top_k: int = 10,
) -> List[Tuple[int, float]]
```

Pure-ANN vector search over nodes (no namespace, no filters, no text).
Returns `(node_id, distance)` tuples with lower-is-better distance
(AST-008: ex-`search`; the namespaced hybrid is `memory.search()`).
#### `explain_memory_search()`

```python
db.explain_memory_search(
    namespace: str,
    query_vector: VectorInput,
    filters: Optional[dict] = None,
    text_query: Optional[str] = None,
    top_k: int = 10,
    distance_metric: Optional[str] = None,
    query_sparse: Optional[dict] = None,
) -> dict
```

Returns a detailed breakdown of how a memory search arrives at its results.

The `method` parameter accepts `"ivf"`, `"scann"`, `"flat"`, or `"hnsw"` to explicitly override the dense-vector index backend. `None` (default) keeps automatic engine routing.

#### `count()`

```python
db.count(
    namespace: str,
    filters: Optional[dict] = None,
) -> int
```

Count memory records in a namespace, optionally filtered by metadata. The
`filters` dict follows the canonical cross-SDK operator format: a flat value is
an implicit `$eq` (`{"category": "task"}`), and a nested dict selects an
operator per key (`{"score": {"$gte": 50}}`). Supported operators: `$eq`,
`$neq`, `$gt`, `$gte`, `$lt`, `$lte`. `$or` (FIND-180) is also accepted:
`{"$or": [{"kind": "note"}, {"kind": "task"}]}` is an OR of AND-clauses (each
branch uses the same grammar), ANDed with the other keys, one level only, at
most 64 branches. Omit `filters` (or pass `None`) to count all records in the
namespace. GIL-released.

```python
db.put("ns", "a", "alpha", metadata={"category": "task", "score": 10})
db.put("ns", "b", "beta", metadata={"category": "task", "score": 50})
db.put("ns", "c", "gamma", metadata={"category": "note", "score": 5})

db.count("ns")                          # 3
db.count("ns", {"category": "task"})    # 2
db.count("ns", {"score": {"$gte": 20}}) # 1
db.count("ns", {"$or": [{"category": "note"}, {"score": 50}]})  # 2
```

#### `delete_by_filter()`

```python
db.delete_by_filter(
    namespace: str,
    filters: dict,
) -> int
```

Delete all memory records in a namespace matching a metadata filter. The
`filters` dict uses the same operator format as `count()` (flat value →
implicit `$eq`, or `{"$op": value}` per key), including the `$or` group
(FIND-180). Returns the number of records
deleted. **The filter must not be empty** — the core rejects an empty filter
with a `RuntimeError` to prevent accidental full-namespace deletion (a filter
made only of `$or` is not empty). Use
`memory.delete()` to remove individual records. GIL-released.

```python
deleted = db.delete_by_filter("ns", {"category": "draft"})
print(f"Removed {deleted} draft records")
deleted = db.delete_by_filter("ns", {"$or": [{"category": "draft"}, {"score": {"$lt": 0}}]})
```

#### `similar_to_key()`

```python
db.similar_to_key(
    namespace: str,
    key: str,
    top_k: int = 10,
) -> List[SearchHit]
```

Search namespace-scoped memory records by vector similarity to an existing
key, without supplying a query vector. Resolves the record at `key`, reads its
embedding, and runs a vector search. The source record itself is excluded from
the results. GIL-released.

```python
hits = db.similar_to_key("agent/main", "task-1", top_k=5)
for hit in hits:
    print(hit.key, hit.score)
```

Raises `RuntimeError` if the source `key` does not exist or has no vector.

### GraphRAG (`graphrag_search`)

```python
db.graphrag_search(
    namespace: str,
    query: str | None = None,
    query_vector: Any | None = None,
) -> dict
```

Runs the GraphRAG pipeline (seed → expand → retrieve → generate context) with
the default configuration (`seed_k=10`, `expansion_hops=2`,
`max_expansion_nodes=100`, `retrieval_top_k=20`). At least one of `query` /
`query_vector` should be provided; both may be combined (hybrid seeds).
GIL-released (pure Rust search + BFS expansion + ranking).

Returns the canonical wire dict shared with the WASM/TS/Node bindings:

```python
{
    "nodes": [{"id": int, "content": str, "score": float, "hop_distance": int}],
    "edges": [{"source": int, "target": int, "label": str}],
    "context_text": str,   # LLM-ready block; empty when no seeds
    "stats": {"seeds_found": int, "nodes_expanded": int,
              "total_candidates": int, "expansion_hops_used": int},
}
```

u128 ids are native ints on the Python wire (the JSON transports carry decimal
strings, API-01). A `query_vector` above `MAX_VEC_DIM` (10 000) raises
`ValidationError`.

```python
rec_a = db.put("docs", "a", "vector database for agents", vector=[0.1, 0.2, 0.3])
rec_b = db.put("docs", "b", "graph expansion uses edges", vector=[0.2, 0.3, 0.4])
db.add_edge(rec_a.node_id, rec_b.node_id, "uses")

result = db.graphrag_search("docs", query="vector database")
print(result["context_text"])
```

Full pipeline semantics and the per-binding wire shape:
[`GRAPH_RAG.md`](GRAPH_RAG.md).

### Cognitive Layer (`memory_capture` / `memory_recall`)

The cognitive layer of `vanta-memory` (L0 capture + recall) is exposed on the
`Client` (and wrapped by `AsyncClient`). Both operations are **LLM-free by
construction** (P4): capture never blocks on a runner and recall degrades to
keyword overlap when no embedding provider is attached — `effective_mode`
reports the mode actually executed.

#### `memory_capture()`

```python
db.memory_capture(
    session_id: str,
    messages: list[dict],
) -> dict
```

Records conversation turns into the L0 layer through the idempotent recorder
(per-session cursor: a replayed turn is never duplicated). Roles other than
`user`/`assistant`, empty content and code-only assistant messages are
filtered. Each message dict:
`{"role": "user" | "assistant", "content": str, "id"?: str, "timestamp_ms"?: int}`.

Returns `{"recorded_count": int, "filtered_messages": int, "cursor_ms": int}`.
Captured turns live under the `l0/<session_id>` namespace and are readable
with the normal memory API (`db.memory.list("l0/<session_id>")`).

#### `memory_recall()`

```python
db.memory_recall(
    user_text: str,
    session_key: str,
    scope: str | None = None,        # "session" | "agent" (default) | "team"
    max_results: int | None = None,  # default 5
) -> dict | None
```

Returns what to inject for the current turn — L1 memories to **prepend** to
the user prompt (`prepend_context`) and persona + scene navigation + tools
guide to **append** to the system prompt (`append_system_context`) — or
`None` when there is nothing to inject (never an empty block).
`recalled_memories` carries the structured hits
(`content` / `score` / `type` / `source_namespace` / `source_key`).

> **Recall pool:** `memory_recall` reads the **derived** layers (L1 memories,
> L2 scenes, L3 persona) — never the raw L0 turns. LLM-free capture stores L0
> only, so a recall right after `memory_capture` returns `None` until memories
> are derived by the pipeline (LLM runner / `dream`, not exposed in Python
> yet) or written to `l1/<session>` directly. L1 payloads the reader cannot
> parse are skipped silently; valid `type` values are `persona`, `episodic`,
> `instruction`, `work_fact`, `work_task`, `work_method`, `work_artifact`
> (see [`VANTA_MEMORY.md`](VANTA_MEMORY.md) for the crate's namespace/wire
> contracts).

```python
# Capture the turn into L0 (LLM-free): stored, never lost.
db.memory_capture("sess-1", [
    {"role": "user", "content": "I prefer dark mode", "timestamp_ms": 1000},
    {"role": "assistant", "content": "Noted!", "timestamp_ms": 1001},
])

# Recall reads the derived layers — e.g. an L1 memory in `l1/<session>`
# (written by the memory pipeline when a runner derives it, or by the host).
result = db.memory_recall("What display mode do I prefer?", "sess-1")
if result is not None:
    user_prompt = (result["prepend_context"] or "") + user_prompt
    system_prompt = (result["append_system_context"] or "") + system_prompt
```

> **Scope (DIST-02):** minimal viable surface — capture + recall (sync and
> async). Idle consolidation (`dream`) and recall budgets/isolation are
> follow-ups; [`VANTA_MEMORY.md`](VANTA_MEMORY.md) documents the full crate
> surface. The layer is Python-only for now (TS/WASM scope tracked by
> DIST-03).

### Node / Graph API (Low-Level)

#### `insert_node()` (W1/API-02)

```python
db.insert_node(
    id: int,
    content: str,
    vector: VectorInput,
    fields: Optional[dict] = None,
) -> None
```

Insert a graph node with text content and an optional embedding vector. `fields` can contain additional metadata key-value pairs (supports `str`, `int`, `float`, `bool`, `datetime`, and homogeneous lists). GIL-released — allows Python threads to run during the insert.

```python
db.insert_node(
    id=42,
    content="VantaDB is a vector-graph database.",
    vector=[0.1] * 384,
    fields={"source": "docs", "year": 2026},
)
```

#### `get_node()` (W1/API-02)

```python
db.get_node(
    id: int,
) -> Optional[dict]
```

Retrieve a graph node by its numeric ID. Returns a dict with `id`, `vector`, `vector_dims`, `fields`, `edges`, `confidence_score`, `importance`, `hits`, `tier`, and `is_alive`, or `None` if not found. The `content` passed to `insert_node()` is stored as `fields["content"]` (extra `fields={...}` keys sit alongside it). GIL-released.

```python
node = db.get_node(id=42)
if node:
    print(node["fields"]["content"])  # "VantaDB is a vector-graph database."
    print(node["fields"], node["vector_dims"])
```

#### `delete_node()` (W1/API-02)

```python
db.delete_node(
    id: int,
    reason: str = "manual deletion",
) -> None
```

Delete a graph node by ID with an auditable reason (recorded as a tombstone). GIL-released.

```python
db.delete_node(id=42, reason="stale training data cleaned up")
```

#### `supersede()`

```python
db.supersede(
    namespace: str,
    old_key: str,
    new_key: str,
) -> None
```

Mark an existing memory record as superseded by another existing record (ADR-0028). The old record keeps its data but gains `superseded_by`/`superseded_at_ms` and can be hidden from search/list with `exclude_superseded=True`. Raises `RuntimeError` if either key is missing, if `old_key == new_key`, or if the old record is already superseded. GIL-released.

```python
db.supersede(namespace="agents/summary", old_key="draft-v1", new_key="draft-v2")
```

#### `forget()`

```python
db.forget(
    namespace: str,
    key: Optional[str] = None,
    filters: Optional[dict] = None,
    all_in_namespace: bool = False,
    mode: str = "soft",
    reason: Optional[str] = None,
    superseded_by: Optional[str] = None,
) -> dict
```

Unified semantic and physical forgetting API across memory layers (`ForgetMode::Soft`, `ForgetMode::Hard`, `ForgetMode::Cascade`). Targets a single `key`, metadata `filters`, or `all_in_namespace=True`. Returns a dictionary with `deleted_keys`, `deleted_count`, `cascaded_nodes`, `cascaded_edges`, `certificates`, and `mode`. GIL-released.

```python
report = db.forget(namespace="agents/summary", key="draft-v1", mode="hard", reason="GDPR erasure")
print(report["deleted_count"], report["certificates"])
```

#### `search()`

```python
db.search(
    namespace: str,
    query_vector: VectorInput,
    filters: Optional[dict] = None,
    text_query: Optional[str] = None,
    top_k: int = 10,
    distance_metric: Optional[str] = None,
    method: Optional[str] = None,
    explain: bool = False,
    exclude_superseded: bool = False,
    query_sparse: Optional[dict] = None,
    min_confidence: Optional[float] = None,
    as_of_ms: Optional[int] = None,
    valid_window: Optional[dict] = None,
    include_quarantined: bool = False,
) -> List[SearchHit]
```

Flat alias of `db.memory.search()` — hybrid memory search over a namespace (vector + BM25 fused via RRF). AST-008: ex-`search_memory`; pure ANN over graph nodes is `search_vector()`. Same SCH-07 v2 params as `memory.search()` (see above).

```python
hits = db.search("ns", query_vector=[0.1] * 384, top_k=5)
for hit in hits:
    print(hit.key, hit.score)
```

#### `search_batch()`

```python
db.search_batch(
    vectors: List[VectorInput],
    top_k: int = 10,
) -> List[List[Tuple[int, float]]]
```

Batch K-NN search over multiple query vectors. Each query returns its own list of `(node_id, distance)` tuples. Internally parallelized via Rayon for concurrent HNSW traversal. GIL-released.

```python
queries = [[0.1] * 384, [0.5] * 384, [0.9] * 384]
results = db.search_batch(vectors=queries, top_k=3)
for i, hits in enumerate(results):
    print(f"Query {i}: {len(hits)} hits")
```

#### `search_batch_requests()`

```python
db.search_batch_requests(
    requests: List[Union[Dict[str, Any], "SearchRequest"]],
    top_k: int = 10,
) -> List[List[SearchHit]]
```

Batch hybrid search over multiple request objects. Each element may be a
`dict` or a typed `SearchRequest` dataclass, and supports the fields
`namespace`, `query_vector`, `query_sparse`, `text_query`, `filters`,
`distance_metric`, `method`, `explain`, `top_k` and the parity fields
`exclude_superseded`, `min_confidence`, `as_of_ms`,
`valid_window` (`{"from_ms", "to_ms"}`), `include_quarantined` and
`search_profile` (`{"mode": "keyword"|"vector"|"hybrid", "rrf_k"?,
"candidate_k"?, "dense_weight"?, "lexical_weight"?, "sparse_weight"?}`) — the
same wire names `search()` accepts, **except** `search_profile`, which only
the batch-request parser supports (`search()` has no `search_profile`
parameter and always runs the default profile) (FIND-578). Requests are validated eagerly
(raises `ValueError` on the first invalid element), then executed in parallel
via Rayon with the GIL released. Returns one `[SearchHit]` list per request,
in input order.

```python
requests = [
    {"namespace": "ns", "query_vector": [0.1] * 384},
    {"namespace": "ns", "text_query": "rust", "top_k": 5},
]
all_hits = db.search_batch_requests(requests)
```

#### `memory_node_id()` (Graph/Memory Bridge)

```python
db.memory_node_id(namespace: str, key: str) -> int
# Also available as a static method on Client / module function:
vantadb.Client.memory_node_id(namespace: str, key: str) -> int
vantadb.memory_node_id(namespace: str, key: str) -> int
```

Compute the deterministic 128-bit graph node ID (`XxHash3_128(ns + "\0" + key)`) for a memory record `(namespace, key)` pair. This bridges the memory record layer (`db.put(namespace, key, ...)`) and the low-level property graph layer (`db.add_edge(source_id, target_id, label)`), allowing you to link memory records directly in the graph without an external lookup table.

```python
src_id = db.memory_node_id("agent/main", "task-1")
dst_id = db.memory_node_id("agent/main", "task-2")
db.add_edge(source_id=src_id, target_id=dst_id, label="depends_on")
```

#### `add_edge()`

```python
db.add_edge(
    source_id: int,
    target_id: int,
    label: str,
    weight: Optional[float] = None,
    created_at_ms: Optional[int] = None,
) -> None
```

Add a labeled, optionally weighted edge between two graph nodes. Useful for building knowledge graphs, relationships between entities, or graph-based RAG pipelines. GIL-released.

`created_at_ms` sets the edge's creation timestamp as Unix epoch milliseconds (forward and reverse edges share the same logical creation time). If omitted, the current wall-clock time is used. The timestamp is persisted with the edge and available to time-aware graph queries in the core engine.

```python
# Connect two nodes with a relationship edge
db.add_edge(source_id=42, target_id=17, label="references", weight=0.95)

# Record an edge as of a historical point in time
db.add_edge(source_id=42, target_id=17, label="references", created_at_ms=1700000000000)
```

> **Note (`remove_edge`):** The Rust core exposes `Embedded::remove_edge` (`src/sdk/api/graph.rs`), and the Node/WASM/MCP bindings expose it, but `remove_edge` is **not currently exposed in the Python SDK**. See [BINDINGS_PARITY.md](./BINDINGS_PARITY.md) and [BINDINGS_NAMESPACES.md](./BINDINGS_NAMESPACES.md) for the current binding matrix.

#### `graph_bfs()`

```python
db.graph_bfs(roots: List[int], max_depth: int = 999999, direction: str = "Forward") -> List[int]
```

Breadth-First Search from root node IDs, up to `max_depth`. `direction` is one of `"Forward"`, `"Reverse"`, or `"Both"`. Returns discovered distinct node IDs. GIL-released.

```python
reachable = db.graph_bfs(roots=[42, 17], max_depth=3)
print(f"Reachable nodes: {reachable}")
```

#### `graph_dfs()`

```python
db.graph_dfs(roots: List[int], max_depth: int = 999999, direction: str = "Forward") -> List[int]
```

Depth-First Search from root node IDs, up to `max_depth`. `direction` is one of `"Forward"`, `"Reverse"`, or `"Both"`. Returns discovered distinct node IDs. GIL-released.

```python
reachable = db.graph_dfs(roots=[42], max_depth=5)
print(f"DFS reachable nodes: {reachable}")
```

#### `graph_topological_sort()`

```python
db.graph_topological_sort(roots: List[int]) -> List[int]
```

Topological sort of the subgraph reachable from the given roots. Raises `ValueError` if a cycle is detected. GIL-released.

```python
sorted_nodes = db.graph_topological_sort(roots=[1, 2, 3])
print(f"Topological order: {sorted_nodes}")
```

#### `graph_is_dag()`

```python
db.graph_is_dag(roots: List[int]) -> bool
```

Check whether the subgraph reachable from the given roots is a Directed Acyclic Graph (DAG). GIL-released.

```python
if db.graph_is_dag(roots=[1, 2]):
    print("Subgraph is a DAG — safe for topological sort")
```

#### `graph_page_rank()`

```python
db.graph_page_rank(
    roots: List[int],
    max_iterations: int = 100,
    damping: float = 0.85,
    tolerance: float = 1e-6,
) -> Dict[int, float]
```

Compute PageRank for the subgraph reachable from the given roots. Returns a dict mapping `node_id -> rank`. GIL-released - allows Python threads to run during PageRank computation.

```python
ranks = db.graph_page_rank(roots=[1, 2], max_iterations=100, damping=0.85)
for node_id, rank in sorted(ranks.items(), key=lambda kv: -kv[1]):
    print(node_id, rank)
```

#### `graph_degree_centrality()`

```python
db.graph_degree_centrality(
    roots: List[int],
) -> Dict[int, Tuple[int, int]]
```

Compute degree centrality (in/out degree counts) for the subgraph reachable from the given roots. Returns a dict mapping `node_id -> (in_degree, out_degree)`. GIL-released.

```python
centrality = db.graph_degree_centrality(roots=[1, 2])
for node_id, (in_deg, out_deg) in centrality.items():
    print(node_id, in_deg, out_deg)
```

#### `graph_bfs_filtered()`

```python
db.graph_bfs_filtered(
    roots: List[int],
    max_depth: int = 999999,
    direction: str = "Forward",
    labels: Optional[List[int]] = None,
    time_range: Optional[Tuple[int, int]] = None,
) -> List[int]
```

Breadth-First Search with optional edge label and time filtering from root node IDs, up to `max_depth`. `direction` is one of `"Forward"`, `"Reverse"`, or `"Both"`. `labels` is a list of edge label IDs to follow (empty list disables label filtering). `time_range` is an optional inclusive `(from_ms, to_ms)` window for edge creation time. Returns discovered distinct node IDs in BFS order. GIL-released.

```python
# BFS with no filtering (equivalent to graph_bfs)
reachable = db.graph_bfs_filtered(roots=[42, 17], max_depth=3)

# BFS following only edges with label IDs 1 and 2
reachable = db.graph_bfs_filtered(roots=[42], max_depth=5, labels=[1, 2])

# BFS within a time window (edges created between timestamps)
reachable = db.graph_bfs_filtered(
    roots=[42],
    max_depth=3,
    time_range=(1700000000000, 1800000000000)
)
```

### Advanced Operations

#### `query()`

```python
db.query(
    iql_query: str,
) -> str
```

Execute an IQL (Interactive Query Language) or LISP-style query string against the graph database. Returns a formatted result string describing the query outcome.

```python
# IQL query example
result = db.query("(match (node :content \"rust\") (return node))")
print(result)
```

#### `query_structured()`

```python
db.query_structured(
    iql_query: str,
) -> Dict[str, Any]
```

Execute an IQL or LISP-style query string and return a **structured dict** instead of a formatted string, so callers can consume the result as data. The dict carries a `kind` discriminator:

- `{"kind": "read", "nodes": [{"id": str, "tier": str, "confidence": float, "hits": int}, ...]}` for `SELECT`-style reads.
- `{"kind": "write", "affected_nodes": int, "message": str, "node_id": str | None}` for writes.
- `{"kind": "stale_context", "node_id": str}` when rehydration is required.

`u128` node ids are returned as strings to avoid precision loss.

```python
# IQL query example — structured
result = db.query_structured("(match (node :content \"rust\") (return node))")
print(result["kind"])   # "read"
print(result["nodes"])  # [{"id": "...", "tier": "...", "confidence": 0.5, "hits": 1}, ...]
```

> **Note:** `query_structured()` is additive — the legacy `query()` (which returns a formatted `str`) is unchanged.

#### `parse()`

```python
db.parse(query: str) -> Dict[str, Any]
```

Parse an IQL statement into its **canonical AST JSON** without executing it. The
projection is the core's own (`vantadb::parser::parse_statement` +
`serde_json`), so it matches the shape documented in
[IQL.md § AST JSON](./IQL.md#ast-json) and pinned by
`test_ast_json_projection_shape`: externally tagged enums
(`{"Query": {...}}`), tuple variants as arrays
(`{"Relational": ["edad", "Eq", {"Int": 28}]}`), and the additive `null`
fields (`limit`, `offset`, `as_of_ms`, …) when absent.

Parsing never touches the engine, so it is safe to call on a closed client and
it can never write. Invalid statements (unexpected token, or trailing input
after the statement) raise `ValidationError` carrying the core's positioned
message (`IQL parse error at line N, col M: …`) plus the 1-based `line` and
`col` attributes pointing at the rejected token. Python decodes the core's JSON
with :mod:`json`, so `u128` node ids and `Int` literals keep arbitrary
precision — this surface is exact (the JS bindings are limited to IEEE-754
doubles).

```python
ast = db.parse("FROM Person p WHERE edad == 28 FETCH name")
ast["Query"]["from_entity"]   # "Person"
ast["Query"]["where_clause"]  # [{"Relational": ["edad", "Eq", {"Int": 28}]}]
```

#### `bulk_import()`

```python
db.bulk_import(
    path: str,
) -> Dict[str, Any]
```

Bulk-import records from a binary `.vdbdump` file. Returns a dict with `total_records`, `batches_committed`, `duration_ms`. GIL-released.

> **Format bridge:** `.vdbdump` is the **binary** bulk format (magic `VDBJSON\n`), not the JSONL written by [`export_namespace()`](#export_namespace) / [`export_all()`](#export_all). To re-import a JSONL export, use [`import_file()`](#import_file). Layout spec: [EMBEDDED_SDK.md § Bulk Import](./EMBEDDED_SDK.md#bulk-import).

#### `bulk_import_bytes()`

```python
db.bulk_import_bytes(
    data: bytes,
) -> Dict[str, Any]
```

Bulk-import records from binary bytes (`.vdbdump` format). Returns a dict with `total_records`, `batches_committed`, `duration_ms`. GIL-released. Same binary format as [`bulk_import()`](#bulk_import) (magic `VDBJSON\n`) — for JSONL exports use [`import_file()`](#import_file).

#### `recover_archived_nodes()`

```python
db.recover_archived_nodes(
    summary_id: str,
) -> List[dict]
```

Recover shadow-archived nodes that belonged to a summary node. Scans TombstoneStorage for nodes with a `belonged_to` edge targeting `summary_id`, re-activates them, and inserts them back into the active store. Returns a list of recovered node dictionaries. `summary_id` is the summary node ID as a decimal string (u128). GIL-released.

```python
nodes = db.recover_archived_nodes(summary_id="42")
for node in nodes:
    print(node["id"], node["fields"])
```

### Maintenance & Diagnostics

#### `flush()`

```python
db.flush() -> None
```

Flush the Write-Ahead Log (WAL) and HNSW index to disk for durability. Recommended before shutdown or after a batch of writes. GIL-released.

```python
db.put("ns", "k", "critical data", vector=[0.1]*384)
db.flush()  # ensure data is durably on disk
```

#### `compact_wal()`

```python
db.compact_wal() -> None
```

Flush, reset `checkpoint_seq` to `0`, re-open the WAL shard files (same paths, history kept) and compact the backend. It **does not archive or truncate** WAL segments: a segment is archived automatically when it reaches 256 MiB (`<shard>.wal.<millis>`, replayed on recovery) and rotated segments are never deleted. The only WAL space it reclaims is the deleted nodes' payloads it physically erases (`redact_erased`). GIL-released.

```python
db.compact_wal()  # flush + checkpoint reset + backend compaction
```

#### `purge_expired()`

```python
db.purge_expired() -> int
```

Scan memory records and physically delete entries whose TTL has expired. Returns the number actually purged: a record re-written between the expiry scan and the delete is skipped (deferred to a later sweep), and a quarantined record is never purged by TTL (only `quarantine_promote`/`quarantine_reject` take it out). GIL-released.

```python
purged = db.purge_expired()
print(f"Cleaned up {purged} expired records")
```

#### `rebuild_index()`

```python
db.rebuild_index() -> dict
```

Rebuild the ANN (HNSW) and all derived memory indexes from canonical storage. Useful after large bulk imports or data recovery. Returns a report dict with `scanned_nodes`, `indexed_vectors`, `duration_ms`, and `success`. GIL-released.

```python
report = db.rebuild_index()
print(f"Rebuilt {report['indexed_vectors']} vectors in {report['duration_ms']}ms")
```

#### `reindex_hnsw_from_text()`

```python
db.reindex_hnsw_from_text(namespace: str, page_size: int = 1000) -> None
```

Rebuild the HNSW vector index using the text content of all memory records in a namespace. Iterates through records in paginated batches (default 1000 per page) to prevent OOM on large databases. Each record's text is re-embedded and the vector index is reconstructed from canonical storage.

```python
db.reindex_hnsw_from_text("my-namespace", page_size=500)
print("Vector index rebuilt from text records")
```

#### `compact_layout()`

```python
db.compact_layout() -> int
```

Compact the storage layout by reordering nodes in BFS order to improve locality and free unused pages. Returns the number of nodes compacted. GIL-released.

```python
compacted = db.compact_layout()
print(f"Compacted {compacted} nodes")
```

#### `list_namespaces()`

```python
db.list_namespaces() -> List[str]
```

List all namespaces currently registered in the database.

```python
namespaces = db.list_namespaces()
print(f"Active namespaces: {namespaces}")
```

#### `export_namespace()`

```python
db.export_namespace(path: str, namespace: str) -> dict
```

Export a single namespace as a JSONL file. Returns a report dict with `records_exported`, `namespaces`, `path`, `duration_ms`, `sha256`, and `manifest_path`. Also writes the integrity manifest sidecar (`<path>.manifest.json`, sha256 over the export bytes — see [MEMORY_INTERCHANGE_FORMAT.md § Integrity manifest](./MEMORY_INTERCHANGE_FORMAT.md#integrity-manifest)). GIL-released. The output is JSONL; import it back with [`import_file()`](#import_file) — not the binary [`bulk_import()`](#bulk_import) family.

> **Warning on 0 records:** If the specified namespace exports 0 records (`report["records_exported"] == 0`), indicating that the namespace is empty, does not exist, or was misspelled, `export_namespace()` emits a Python `UserWarning` alerting the caller.

```python
report = db.export_namespace("/tmp/export.jsonl", "agent/main")
print(f"Exported {report['records_exported']} records")
```

#### `export_all()`

```python
db.export_all(path: str) -> dict
```

Export all namespaces as a single JSONL file. Returns a report dict with `records_exported`, `namespaces`, `duration_ms`, `sha256`, and `manifest_path`. Also writes the integrity manifest sidecar (`<path>.manifest.json`). GIL-released. The output is JSONL; import it back with [`import_file()`](#import_file).

```python
report = db.export_all("/tmp/full_backup.jsonl")
print(f"All-namespace export: {report}")
```

#### `verify_export_integrity()`

```python
db.verify_export_integrity(path: str) -> dict
```

Verify a JSONL export against its `<path>.manifest.json` sidecar (MEMG-15, FIND-310). Returns `schema_version`, `path`, `status`, `expected_sha256`, `actual_sha256`, `records`, `namespaces`, and `limits`. `status` is `"ok"` (digest match), `"mismatch"` (digest diverged) or `"no_manifest"` (pre-manifest export — not verifiable, never reported as `"ok"`). Integrity, not authenticity: an actor who edits the file and recomputes the manifest is not detected (the declared boundary travels in `limits`). GIL-released.

```python
db.export_all("/tmp/full_backup.jsonl")
print(db.verify_export_integrity("/tmp/full_backup.jsonl")["status"])  # "ok"
```

#### `embed_texts()`

```python
db.embed_texts(texts: list[str]) -> dict
```

Embed a batch of 1-128 non-empty texts with the active embedding provider. Returns the same envelope as the MCP `embed_texts` tool (EMB-13): `embeddings`, `model` (effective provider), `dim`/`dimensions`, `count`, `fallback`, and `warning` when `fallback` is true — a degraded provider always announces itself, and deterministic dummy vectors are never served (FIND-681). GIL-released.

The provider is selected once per process with `VANTADB_EMBEDDING_PROVIDER`, so a build with no embedding feature (`--features embed-local` or `--features remote-inference`) raises `UnsupportedError` naming the remedy instead of returning fake vectors (FIND-325). In strict mode (`VANTADB_STRICT_EMBEDDINGS`, default on — FIND-692) a degraded provider is an error too.

```python
vectors = db.embed_texts(["hola"]).get("embeddings")  # requires an embedding feature
```

#### `embedding_health()`

```python
db.embedding_health() -> dict
```

The DEF-08 visible-fallback probe, identical to the MCP `capabilities` tool's `embedding` object: `provider`, `fallback` (`true` degraded / `false` verified / `None` not applicable), `reason`, `detail`, `model_dir`, `model_present`, `notice`, `status` (`Ready` | `StrictUnavailable` | `DegradedDummy` | `ModelUnusable` | `NotApplicable`) and `ready`.

#### `import_file()`

```python
db.import_file(path: str) -> dict
```

Import records from a VantaDB memory JSONL export file. Returns a report dict with `inserted`, `updated`, `skipped`, `errors`, and `duration_ms`. GIL-released. This is the inverse of the JSONL exports above; for the binary `.vdbdump` format use [`bulk_import()`](#bulk_import) / [`bulk_import_bytes()`](#bulk_import_bytes).

```python
report = db.import_file("/tmp/export.jsonl")
print(f"Imported: {report['inserted']} new, {report['updated']} updated")
```

#### `audit_text_index()`

```python
db.audit_text_index(namespace: Optional[str] = None, deep: bool = False) -> dict
```

Run a read-only structural audit of the derived text (BM25) index. With `deep=True`, also validates individual posting entries for positional and term-frequency consistency. Returns a detailed audit report. GIL-released.

```python
report = db.audit_text_index(namespace="agent/main", deep=False)
print(f"Text index audit: {report['status']}")
if not report['passed']:
    print(f"Mismatches: {report['mismatches']}")
```

#### `repair_text_index()`

```python
db.repair_text_index() -> dict
```

Rebuild the text index from canonical storage as a repair primitive. Useful when the audit report indicates corruption. Returns a report dict with `record_count`, `posting_entries`, and `duration_ms`. GIL-released.

```python
report = db.repair_text_index()
print(f"Repaired text index: {report['record_count']} records, {report['posting_entries']} postings")
```

#### `operational_metrics()`

```python
db.operational_metrics() -> dict
```

Return operational metrics: startup timing, WAL replay stats, ANN/text index rebuild times, query counts, memory breakdown (jemalloc, HNSW, mmap, cache). GIL-released.

```python
metrics = db.operational_metrics()
print(f"Process RSS: {metrics['process_rss_bytes'] / 1024**2:.1f} MB")
print(f"HNSW nodes: {metrics['hnsw_nodes_count']}")
```

#### `capabilities()`

```python
db.capabilities() -> dict
```

Introspect the stable runtime capabilities exposed by the SDK. Returns a dict with `runtime_profile` (`Enterprise`, `Performance`, or `LowResource` — the PascalCase wire labels shared with WASM/TS/Node, FIND-256), `read_only`, `persistence`, `vector_search`, and `iql_queries`. The legacy `profile` key remains as a backward-compatible alias carrying the same value.

```python
caps = db.capabilities()
print(f"Runtime profile: {caps['runtime_profile']}")
print(f"Read-only: {caps['read_only']}")
```

#### `hardware_profile()`

```python
db.hardware_profile() -> dict
```

Return capabilities merged with system memory telemetry. Combines the `capabilities()` dict with memory metrics from `operational_metrics()` (RSS, HNSW, mmap, cache, jemalloc). Useful for deployment diagnostics.

```python
profile = db.hardware_profile()
print(f"Profile: {profile['runtime_profile']}, RSS: {profile.get('process_rss_bytes', 'N/A')}")
```

#### `generate_snippet()`

```python
db.generate_snippet(
    payload: str,
    text_query: str,
    with_highlighting: bool = False,
) -> Optional[str]
```

Generate a text snippet from a payload, highlighting matched query terms. Returns a context window around the best-matching passage, or `None` if no terms match.

```python
snippet = db.generate_snippet(
    payload="VantaDB is a high-performance vector database written in Rust.",
    text_query="vector database",
    with_highlighting=True,
)
print(snippet)  # e.g. "...**VantaDB** is a high-performance **vector database**..."
```

#### `close()`

```python
db.close() -> None
```

Flush and close the embedded engine handle, releasing all resources. The database can be re-opened by creating a new `Client` instance. GIL-released.

```python
db.close()
```

#### `__enter__()` / `__exit__()` — Synchronous Context Manager

```python
db.__enter__() -> Client
db.__exit__(exc_type, exc_val, exc_tb) -> None
```

Support for the synchronous context manager protocol (`with Client(...) as db:`). `__enter__` returns the database handle; `__exit__` calls `close()` to flush and release resources. This ensures WAL is flushed even if an exception occurs within the `with` block. Available since 0.5.0 (RES-05).

```python
with Client("./my_brain") as db:
    db.put("ns", "key", "payload", vector=[0.1]*384)
# db.close() is called automatically on exit
```

#### `put_batch_raw()`

```python
db.put_batch_raw(
    vectors: VectorInput,
    keys: List[str],
    payloads: Optional[List[str]] = None,
    metadatas: Optional[List[Optional[dict]]] = None,
    namespaces: Optional[List[str]] = None,
    ttls: Optional[List[Optional[int]]] = None,
) -> List[Record]
```

Batch insert with raw arrays (no tuple wrapping). Accepts `vectors` as a 2D NumPy array (shape `[N, D]`) for zero-copy buffer protocol input. Optimized for large batches with homogeneous vector dimensions. GIL-released.

```python
import numpy as np
vectors = np.array([[0.1]*384, [0.2]*384], dtype=np.float32)
records = db.put_batch_raw(
    vectors=vectors,
    keys=["k1", "k2"],
    payloads=["payload1", "payload2"],
    namespaces=["ns1", "ns2"],
)
```

#### `new()`

```python
Client.__new__(cls, *args, **kwargs) -> Client
```

Internal constructor — prefer the class constructor `Client(db_path, ...)`.

### NumPy / Buffer Protocol

```python
db.get_array_interface() -> dict
db.get_search_hit_array_interface() -> dict
```

Return `__array_interface__`-compatible descriptors for zero-copy NumPy interop.

### Iteration Protocol

```python
db.__iter__() -> Client    # iterator over search results / record lists
db.__next__() -> dict        # next record
db.__len__() -> int          # length of current result set
db.__getitem__(key) -> Any   # index into current result set
db.__getstate__() -> dict    # pickle serialization
db.__setstate__(state) -> None  # pickle deserialization
```

## Type Aliases

```python
VectorInput = Union[List[float], Vector, numpy.ndarray, memoryview]
```

Accepts plain Python lists, `Vector`, NumPy arrays, or any buffer-protocol object (zero-copy when possible).

## Data Types

### `Vector`

```python
vantadb.Vector(data: List[float]) -> Vector
```

Zero-copy vector wrapper backed by a `Box<[f32]>`. Exposes NumPy's `__array_interface__` for zero-copy `np.asarray()` conversion, and supports Python sequence iteration, indexing, and pickle serialization.

```python
vec = Vector([0.1, 0.2, 0.3])
arr = np.asarray(vec)  # zero-copy view
len(vec)               # 3
vec[0]                 # 0.1
```

### `Record`

```python
vantadb.Record
```

Each memory record is a typed object with property access and `__getitem__` support:

| Property | Type | Description |
|---|---|---|
| `namespace` | `str` | Namespace scope |
| `key` | `str` | Unique record key |
| `payload` | `str` | Record payload text |
| `metadata` | `dict` | Metadata key-value dict |
| `vector` | `Optional[numpy.ndarray \| Vector]` | Embedding vector |
| `created_at_ms` | `int` | Creation timestamp (ms) |
| `updated_at_ms` | `int` | Last update timestamp (ms) |
| `version` | `int` | Monotonic version counter |
| `node_id` | `int` | Internal node ID |
| `expires_at_ms` | `Optional[int]` | TTL expiration timestamp (ms) |

```python
record = db.put("ns", "k", "payload", vector=[0.1]*384)

# Property access
print(record.namespace, record.key, record.payload)

# Dict-style access (via __getitem__)
print(record["namespace"], record["key"], record["version"])
```

### Search Result
Each result is a `SearchHit` object with properties:
- `namespace` — namespace of the matched record
- `key` — key of the matched record
- `payload` — payload text
- `metadata` — metadata dict
- `vector` — `Vector` or NumPy array
- `score` — relevance score (BM25, cosine similarity, or RRF fused)
- `id` / `node_id` — numeric node identifier
- `created_at_ms`, `updated_at_ms`, `version`, `expires_at_ms`

### `ListResult`

```python
vantadb.ListResult
```

Returned by `memory.list()`. Typed page of memory records with pagination.

| Property | Type | Description |
|---|---|---|
| `records` | `List[Record]` | Records in this page |
| `total_count` | `int` | Number of records in this page |
| `next_cursor` | `Optional[int]` | Cursor for the next page, or `None` |

Supports iteration, indexing, and dict-style access:

```python
page = db.memory.list("ns")
len(page)                  # total_count
for r in page:             # iterate records
    print(r.key)
page[0]                    # first record
page["records"]            # same as page.records
page["next_cursor"]        # same as page.next_cursor
```

## Async Support

`vantadb` provides an `AsyncClient` class that exposes the same API using `asyncio.to_thread` to release the GIL.

```python
from vantadb import AsyncClient

async with AsyncClient("./my_brain") as db:
    record = await db.memory.get("ns", "key")
    results = await db.search("ns", [1.0, 0.0, 0.0], top_k=5)
    # Query, diagnostics, and mutations are also async
    query_result = await db.query("(match (node :content \"rust\") (return node))")
    metrics = await db.operational_metrics()
    count = await db.purge_expired()
```

### Async Context Manager

`AsyncClient` implements the async context manager protocol (`async with`):

```python
async def __aenter__(self) -> AsyncClient
async def __aexit__(self, exc_type, exc_val, exc_tb) -> None
```

Returns the database handle on enter; calls `close()` on exit (which flushes WAL and releases resources). This ensures proper cleanup even if an exception occurs.

```python
async with AsyncClient("./my_brain") as db:
    await db.put("ns", "key", "payload", vector=[0.1]*384)
# db.close() awaited automatically
```

All public `Client` methods are available on `AsyncClient` with `async/await` (except `memory_node_id`, which is a pure synchronous `@staticmethod` mirroring `Client.memory_node_id`). This includes `put()`, `put_batch()`, `insert_node()`, `memory.get()`, `memory.list()`, `memory.delete()`, `query()`, `query_structured()`, `parse()`, `forget()`, `code_index()`, `embed_texts()`, `embedding_health()`, `verify_export_integrity()`, `recover_archived_nodes()`, `flush()`, `compact_wal()`, `purge_expired()`, `rebuild_index()`, `export_namespace()`, `export_all()`, `import_file()`, `audit_text_index()`, `repair_text_index()`, `operational_metrics()`, `capabilities()`, `hardware_profile()`, `get_node()`, `delete_node()`, `search()`, `search_multi()`, `search_batch()`, `add_edge()`, `graph_bfs()`, `graph_dfs()`, `graph_topological_sort()`, `graph_is_dag()`, `compact_layout()`, `list_namespaces()`, `generate_snippet()`, `explain_memory_search()`, `count()`, `delete_by_filter()`, and `similar_to_key()`.

## ID limits

Node IDs are **u128** end-to-end: the core engine, WAL, and the Python binding
all use 128-bit unsigned integers.

- **Range:** `0 <= id <= 2^128 - 1` (`340282366920938463463374607431768211455`).
- **Passing IDs:** use a plain Python `int`. Python integers are arbitrary
  precision, so IDs larger than `u64::MAX` (`18446744073709551615`) work
  directly — there is **no u64 truncation**. (ERR-023: IDs beyond u64 were
  previously truncated or rejected by the binding; that limit no longer
  exists.)
- **Strings:** not required for the regular APIs. The only string-based path is
  `recover_archived_nodes()`, whose `summary_id` is a decimal string parsed to
  `u128`.
- **Out of range:** negative IDs or IDs greater than `u128::MAX` raise
  `OverflowError`; `recover_archived_nodes()` raises `ValueError` for a string
  it cannot parse.

> **JSON caution:** if IDs are transported through JSON (JSONL export/import,
> HTTP API), numbers beyond `2^53` lose precision in tools that decode them as
> IEEE-754 doubles. Keep large IDs as strings in JSON payloads.

## Error Handling

Every VantaDB error raised by this binding is an instance of `Error`,
which inherits from `RuntimeError`. This keeps existing `except RuntimeError` /
`except Exception` callers working while letting you catch the specific family:

```python
except Error:
    ...
```

```python
from vantadb import (
    Error,
    NotFoundError,
    ValidationError,
    CorruptError,
    StorageError,
    ConflictError,
    UnsupportedError,
    ResourceLimitError,
    BusyError,
    NoVectorError,
    TimeoutError,
)

try:
    db.supersede("ns", "missing", "k")
except NotFoundError as exc:
    print("record not found:", exc)
    if exc.retriable:
        schedule_retry()
```

### Hierarchy

```
Error (base, inherits RuntimeError)
├── NotFoundError          # Error::NodeNotFound, Error::NotFound
├── ValidationError        # Error::DimensionMismatch, DuplicateNode, Validation, InvalidInput, IqlParse, NoVectorForKey, UnsupportedOperation, CycleDetected, NodeIdCollision
├── CorruptError           # Error::IncompatibleFormat, WALVersionMismatch, Serialization, Schema, Restore, Backup
├── StorageError           # Error::Io, Wal, Backend, Cli, Search, Runtime
├── ConflictError          # Error::ExecutionConflict
├── UnsupportedError       # Error::UnsupportedOperation (typed alias)
├── ResourceLimitError     # Error::ResourceLimit
├── BusyError              # Error::DatabaseBusy, Error::NotInitialized
├── NoVectorError          # Error::NoVectorForKey
└── TimeoutError           # Error::Timeout
```

Catch the base class to handle any VantaDB error uniformly:
`except Error:`.

### Canonical codes (10)

Every error raised through the typed hierarchy carries a `.code` attribute -
the exact `VANTADB_*` wire value produced by Rust `Error::code()`
(ERR-PY-01; identical strings as on the TS/MCP wire). **Branch on `.code` for
cross-binding logic; the variant class is for human-readable dispatch only.**

| Code | Python subclass(es) |
|------|---------------------|
| `VANTADB_NOT_FOUND` | `NotFoundError` |
| `VANTADB_VALIDATION_ERROR` | `ValidationError`, `ConflictError`, `UnsupportedError`, `NoVectorError` |
| `VANTADB_INVALID_ARGUMENT` | `ValidationError` (runtime IQL path) |
| `VANTADB_CORRUPT` | `CorruptError` |
| `VANTADB_IO_ERROR` | `StorageError`, `Error` base (`Cli`/`Search`/`Runtime`) |
| `VANTADB_RESOURCE_LIMIT` | `ResourceLimitError` |
| `VANTADB_BUSY` | `BusyError` |
| `VANTADB_TIMEOUT` | `TimeoutError` |
| `VANTADB_WASM_ERROR` | `Error` base (WASM `Generic` fallback) |
| `VANTADB_CLOSED` | (handle lifecycle, not raised via `code()`) |

> **Implemented (ERR-CORE-01 + ERR-PY-01):** `.code` carries the prefixed
> `VANTADB_*` form. The unprefixed strings in earlier drafts of this document
> are obsolete. See
> [`docs/api/ERROR_HANDLING.md`](ERROR_HANDLING.md) for the authoritative table.

### Attributes (0.5.0+)

```python
exc.code       # str - one of the 10 canonical VANTADB_* codes above
exc.retriable  # bool - equivalent to Rust `is_retriable()`
exc.hint       # str | None - recovery hint (mirrors Rust `recovery_hint()`)
str(exc)       # human-readable message (Display) - NOT for matching
```

> `.details` (structured variant fields) is **not** attached yet: PyO3
> `create_exception!` types carry no methods and variant-field extraction was
> out of ERR-PY-01 scope. Use `str(exc)` for the message; `.details` is
> tracked for a follow-up task.

Example — retry policy with `.retriable`:

```python
import time
from vantadb import Error, BusyError

def put_with_retry(db, **kwargs):
    for attempt in range(5):
        try:
            return db.put(**kwargs)
        except Error as exc:
            if exc.retriable and attempt < 4:
                time.sleep(0.1 * (2 ** attempt))
                continue
            raise
```

### `error_to_dict()` — cross-binding log correlation

The Python exception classes are built with PyO3 `create_exception!`, which
cannot carry methods - so the spec's `exc.to_dict()` is exposed as a
module-level helper instead (ERR-PY-01 decision). It returns the same plain
dict shape as the TypeScript `DbError.toJSON()` so logs and traces line up
across Rust/Python/TS/MCP:

```python
import vantadb

try:
    db.get_node(...)
except vantadb.Error as exc:
    log.error("vanta_error", extra=vantadb.error_to_dict(exc))
    # {
    #   "name": "NotFoundError",
    #   "code": "VANTADB_NOT_FOUND",
    #   "message": "...",
    #   "retriable": false,
    #   "hint": "..."
    # }
```

Providers (`vantadb_openai`/`vantadb_litellm`/`vantadb_ollama`) raise the same
MOD-20 class names with `.code`/`.retriable`/`.hint` attached (ERR-PY-01):
`except vantadb_openai.TimeoutError` now works instead of the old
`KeyError`/`RuntimeError` bucket collapse. The provider classes are distinct
type objects from `vantadb_py`'s - catch them per module.

### Migration (0.5.0+)

The binding previously mapped core errors to standard-library exceptions
(`KeyError`, `ValueError`, `FileNotFoundError`, …). These now raise the typed
`Error` subclasses above. The one behavior change to be aware of:

| Before | After |
|--------|-------|
| missing key/node → `KeyError` | `NotFoundError` |
| validation / duplicate / dimension → `ValueError` | `ValidationError` |
| file not found / permission / OSError | `StorageError` |
| other engine errors → `RuntimeError` | `Error` (still a `RuntimeError`) |

`except RuntimeError` and `except Exception` remain fully compatible because
`Error` is a `RuntimeError`.

## Roadmap (not yet available)

The following methods are planned but **not yet available in the Python SDK** — tracked for future release:

*(none currently — `delete_by_filter()`, `similar_to_key()`, and `count()` shipped in 0.5.0.)*

## Legacy helper names (wontfix)

Names such as `ask`, `chat`, `query_ollama`, `knowledge`, `from_documents`, `from_url` and `split_text` circulated in snippets around VantaDB's Python examples. **None of them is, or will be, a helper of this SDK** (wontfix, FIND-211): the package never exported them, the oldest published tag (v0.5.0) does not contain them either, and re-exposing them is explicitly out of scope. They will not come back as helpers, aliases or deprecated shims.

The real surface is `vantadb.__all__` (the 11 typed errors, `Client`/`AsyncClient`, `connect`, `Record`, `SearchHit`, `SearchRequest`, `ListResult`, `Vector`, `memory_node_id`, `error_to_dict`, `__version__`), and the authoritative method map is [BINDINGS_NAMESPACES.md](BINDINGS_NAMESPACES.md) (Python section).

| Legacy name | Status | Use today |
|---|---|---|
| `ask(...)` | wontfix — never existed | `db.query(iql)` / `db.query_structured(iql)` for graph questions; `db.graphrag_search(namespace, query=...)` for retrieval-plus-context |
| `chat(...)` | wontfix — never existed | `db.memory_capture(session_id, messages)` to store turns + `db.memory_recall(user_text, session_key)` to build the next prompt |
| `query_ollama(...)` | wontfix — never existed | `db.embed_texts(texts)` with `VANTADB_EMBEDDING_PROVIDER`, then `db.search(...)`; the LLM call is yours |
| `knowledge(...)` | wontfix — never existed | `db.put(namespace, key, payload, vector=...)` / `db.memory.put(...)` — namespaces are the knowledge store |
| `from_documents(...)` | wontfix — never existed | `db.put_batch([{...}])` (array of objects); `db.bulk_import(path)` for `.vdbdump`, `db.import_file(path)` for JSONL |
| `from_url(...)` | wontfix — never existed | no URL loader in the binding: fetch the content yourself, then `db.put` / `db.put_batch` (JSONL via `db.import_file`) |
| `split_text(...)` | wontfix — never existed | no chunker in the binding (the wiki/TDAM chunker is core-only, D43): split in your app and `db.put_batch` the chunks |

> Two of these names do appear elsewhere in the repo as *local* functions of examples, not as SDK helpers: `ask()` in [the local RAG tutorial](../user/tutorials/02-local-rag-pipeline.md) and `chat()` in `examples/rag_pdf_chat/rag_pdf_demo.py` are a few lines written on top of `db.search(...)`. Copy the pattern, not an import.

## Development

```bash
git clone https://github.com/ness-e/Vantadb.git
cd vantadb-python
pip install maturin
maturin develop
```

## Code indexing (FIND-1083)

`Client.code_index(namespace, path, max_files=200)` indexes a source tree into a namespace: symbol chunks as file-per-node records plus `defines`/`references`/`calls`/`imports` edges, so the `code_*` query surface can search and traverse it. Idempotent by content hash. Returns a `dict` with the index report (`indexed_files`, `skipped_unchanged`, `symbols_indexed`, `stale_symbols_removed`, `files_skipped`, `truncated`, `symbols_truncated`, `orphans_removed`). Raises `ValueError` for an unsafe or non-directory path.
