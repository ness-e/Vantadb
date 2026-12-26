"""VantaDB — legacy import name.

DEPRECATED (PY-03): the canonical import is ``import vantadb``. This package
keeps working as an alias but warns on import.

Removal target: **1.0.0** — a DEFERRAL, not a constraint (registered in
``docs/api/DEPRECATIONS.md``). The originally advertised target (0.6.0) was
unreachable by construction: this very deprecation shipped *in* 0.6.0, and
VERSIONING requires the deprecated name to outlive at least one MINOR.
Removing the name today would also be legal in a 0.x MINOR (VERSIONING
§Pre-1.0), but the removal is a rename of the native module — ``module-name`` in
``pyproject.toml``, ``#[pymodule]`` in ``vantadb-python/src/lib.rs``, 52 import
sites and the workflows that validate ``import vantadb_py`` — so it is deferred.
The deferral is pending owner sign-off (FIND-118).

Note for implementers: this package is not a thin shim — it holds the compiled
extension (``vantadb_py.pyd``), the ``AsyncClient``/``SearchRequest`` wrapper and
``migrate/``; ``vantadb/__init__.py`` re-exports from here. Removing the name is
a rename of the native module, not the deletion of a file.
"""

from __future__ import annotations

import warnings

# PY-03: warn every direct user of the legacy name; `vantadb/__init__.py`
# suppresses this warning for its internal re-export, so only genuine
# `import vantadb_py` / `from vantadb_py import ...` calls see it.
warnings.warn(
    "The 'vantadb_py' import name is deprecated and will be removed in 1.0.0. "
    "Use 'import vantadb' instead "
    "(same API, same distribution 'vantadb-py').",
    DeprecationWarning,
    stacklevel=2,
)

import asyncio
from dataclasses import asdict, dataclass
from functools import partial

from .vantadb_py import (
    BusyError,
    Client,
    ConflictError,
    CorruptError,
    Error,
    ListResult,
    NotFoundError,
    NoVectorError,
    Record,
    ResourceLimitError,
    SearchHit,
    StorageError,
    TimeoutError,
    UnsupportedError,
    ValidationError,
    Vector,
    __version__,
    connect,
    memory_node_id,
)

# AST-010: rename nativo completo (vector.rs `Vector`, convert.rs `Error`).
# Sin puentes legacy: `Vector`/`Error` son los nombres expuestos por el módulo
# nativo; los aliases `VantaVector`/`VantaError` se eliminaron con el rename.

__all__ = [
    "AsyncClient",
    "BusyError",
    "Client",
    "ConflictError",
    "CorruptError",
    "Error",
    "ListResult",
    "NoVectorError",
    "NotFoundError",
    "Record",
    "ResourceLimitError",
    "SearchHit",
    "SearchRequest",
    "StorageError",
    "TimeoutError",
    "UnsupportedError",
    "ValidationError",
    "Vector",
    "__version__",
    "connect",
    "error_to_dict",
    "memory_node_id",
]


def error_to_dict(exc: BaseException) -> dict:
    """Serialize a VantaDB error to a plain dict.

    Mirrors the TS ``VantaError.toJSON()`` shape from
    ``docs/api/ERROR_HANDLING.md`` §5.2 for cross-binding log correlation:
    ``{"name", "code", "message", "retriable", "hint"}``.

    The Python exception classes are built with PyO3 ``create_exception!``,
    which cannot carry ``#[pymethods]`` — so the spec's ``exc.to_dict()`` is
    exposed as this module-level helper instead (ERR-PY-01). Works with any
    exception: missing attributes degrade to ``None``.

    Parameters
    ----------
    exc : BaseException
        Any exception (VantaDB or otherwise) to serialize.

    Returns
    -------
    dict
        Plain dict with ``name``/``code``/``message``/``retriable``/``hint``.

    Examples
    --------
    >>> error_to_dict(NotFoundError("no such node"))
    {'name': 'NotFoundError', 'code': ..., 'message': ..., ...}
    """
    return {
        "name": type(exc).__name__,
        "code": getattr(exc, "code", None),
        "message": str(exc),
        "retriable": getattr(exc, "retriable", None),
        "hint": getattr(exc, "hint", None),
    }


@dataclass
class SearchRequest:
    """Full search request for batch searches.

    Mirrors the keyword arguments of ``Client.search``. Pass instances
    (or equivalent dicts) to ``Client.search_batch_requests``, which runs them
    in parallel in the Rust engine with GIL released.

    Args:
        namespace: Namespace to search within.
        query_vector: Query embedding vector (list of floats or NumPy array).
            Empty with ``text_query`` selects text-only (BM25) search.
        filters: Optional dict of metadata field values to filter on.
        text_query: Optional full-text query for BM25 lexical search.
        top_k: Maximum number of hits to return (default 10).
        distance_metric: ``"cosine"`` (default) or ``"euclidean"``.
        method: Optional index backend override: ``"ivf"``, ``"scann"``,
            ``"hnsw"`` or ``"flat"``. Defaults to the engine's configured
            routing.
        explain: Whether to include search explanations (default False).
        query_sparse: Optional dict of sparse term weights keyed by ``u32``
            dimension id (``{7: 1.5}``); fused with dense/text scores.
        exclude_superseded: Hide superseded and validity-expired records
            (default False — ADR-028/ADR-046 §D3-6, FIND-578).
        min_confidence: Optional confidence floor in ``[0, 1]``; only hits
            whose record confidence is ``>=`` the value are returned
            (ADR-046 §D2, FIND-578).
        as_of_ms: Optional valid-time point — only records valid at that
            instant are returned (ADR-046 §D3, FIND-578).
        valid_window: Optional ``{"from_ms": int, "to_ms": int}`` half-open
            validity-window overlap filter (ADR-046 §D3, FIND-578).
        include_quarantined: Opt-in view of quarantined records (default
            False — ADR-046 §D5, FIND-578).
        search_profile: Optional dict ``{"mode": "keyword"|"vector"|"hybrid",
            "rrf_k"?: int, "candidate_k"?: int, "dense_weight"?: float,
            "lexical_weight"?: float, "sparse_weight"?: float}`` — the
            per-request search profile (MEM-01, FIND-578). Omitted fields use
            the core defaults.
        group_by: Optional dict ``{"field": str, "group_size": int}`` (WIRE-08):
            after ranking, keep at most ``group_size`` hits per metadata field
            value (FIND-656).

    Example::

        from vantadb_py import Client, SearchRequest

        db = Client(":memory:")
        requests = [
            SearchRequest("ns", [1.0, 0.0, 0.0], text_query="memory", top_k=5),
            SearchRequest("ns", [0.0, 1.0, 0.0], filters={"kind": "task"}, top_k=5),
        ]
        results = db.search_batch_requests(requests)

    A plain dict with the same keys is also accepted (e.g. ``asdict(request)``).
    """

    namespace: str
    query_vector: list[float] | None = None
    filters: dict | None = None
    text_query: str | None = None
    top_k: int = 10
    distance_metric: str | None = None
    method: str | None = None
    explain: bool = False
    query_sparse: dict | None = None
    # FIND-578: parity fields `Client.search` already exposes — the batch
    # path must not return different rows for the same corpus.
    exclude_superseded: bool = False
    min_confidence: float | None = None
    as_of_ms: int | None = None
    valid_window: dict | None = None
    include_quarantined: bool = False
    search_profile: dict | None = None
    group_by: dict | None = None

    def asdict(self) -> dict:
        """Return this request as a plain dict (for non-dataclass callers).

        Returns
        -------
        dict
            Mapping with the same keys as the dataclass fields.
        """
        return asdict(self)


class AsyncMemoryClient:
    """Async view over ``db.memory`` (namespace+key records).

    AST-012 (paridad TS ``MemoryClient``): short names ``get``/``list``/
    ``delete`` — no ``*_memory`` surname anywhere. Node-level ops use the
    canonical ``insert_node``/``get_node``/``delete_node`` names (W1/API-02),
    so ``get``/``delete`` never collide across domains.

    Usage::

        async with AsyncClient("./my_brain") as db:
            record = await db.memory.get("ns", "key")
            page = await db.memory.list("ns", limit=10)
            await db.memory.delete("ns", "key")
    """

    def __init__(self, sync_db, run):
        self._sync = sync_db
        self._run = run

    async def get(self, namespace: str, key: str):
        return await self._run(self._sync.memory.get, namespace, key)

    async def list(
        self,
        namespace: str,
        *,
        filters: dict | None = None,
        limit: int = 100,
        cursor: int | None = None,
        exclude_superseded: bool = False,
        as_of_ms: int | None = None,
        valid_window: dict | None = None,
        include_quarantined: bool = False,
        min_confidence: float | None = None,
    ):
        return await self._run(
            self._sync.memory.list,
            namespace,
            filters,
            limit,
            cursor,
            exclude_superseded,
            as_of_ms,
            valid_window,
            include_quarantined,
            min_confidence,
        )

    async def delete(self, namespace: str, key: str) -> bool:
        return await self._run(self._sync.memory.delete, namespace, key)

    def __repr__(self):
        return f"AsyncMemoryClient(sync={self._sync!r})"


class AsyncClient:
    """Async wrapper around Client.

    Query methods (search, ``memory.get``, ``memory.list``) run
    in a thread pool via ``asyncio.to_thread()``, releasing the GIL
    to the Rust engine which already uses ``py.allow_threads()``.

    Memory-record ops live on ``db.memory`` (``get``/``list``/``delete``,
    no surname — AST-012, paridad TS); node ops are
    ``insert_node``/``get_node``/``delete_node`` (W1/API-02). Usage::

        async with AsyncClient("./my_brain") as db:
            record = await db.memory.get("ns", "key")
            results = await db.search("ns", [1.0, 0.0, 0.0], top_k=5)
    """

    def __init__(self, *args, max_concurrency: int = 4, **kwargs):
        self._sync = Client(*args, **kwargs)
        self._sem = asyncio.Semaphore(max_concurrency)

    async def _run(self, fn, *args, **kwargs):
        async with self._sem:
            return await asyncio.to_thread(partial(fn, *args, **kwargs))

    async def __aenter__(self):
        return self

    async def __aexit__(self, *exc):
        # Use to_thread to release the GIL so the Rust engine can close
        # without blocking the asyncio event loop. The close call itself
        # already uses py.allow_threads() on the Rust side.
        await self._run(self._sync.close)

    # ── Query methods (async via to_thread) ──

    async def search(
        self,
        namespace: str,
        query_vector: list[float] | None = None,
        *,
        filters: dict | None = None,
        text_query: str | None = None,
        top_k: int = 10,
        distance_metric: str | None = None,
        method: str | None = None,
        explain: bool = False,
        exclude_superseded: bool = False,
        query_sparse: dict | None = None,
        min_confidence: float | None = None,
        as_of_ms: int | None = None,
        valid_window: dict | None = None,
        include_quarantined: bool = False,
    ):
        return await self._run(
            self._sync.search,
            namespace,
            query_vector,
            filters,
            text_query,
            top_k,
            distance_metric,
            method,
            explain,
            exclude_superseded,
            query_sparse,
            min_confidence,
            as_of_ms,
            valid_window,
            include_quarantined,
        )

    async def search_multi(
        self,
        namespaces: list[str],
        query_vector: list[float],
        *,
        filters: dict | None = None,
        text_query: str | None = None,
        top_k: int = 10,
        distance_metric: str | None = None,
        explain: bool = False,
        exclude_superseded: bool = False,
        query_sparse: dict | None = None,
        min_confidence: float | None = None,
        as_of_ms: int | None = None,
        valid_window: dict | None = None,
        include_quarantined: bool = False,
    ):
        """Hybrid search across several namespaces (W1/API-02)."""
        return await self._run(
            self._sync.search_multi,
            namespaces,
            query_vector,
            filters,
            text_query,
            top_k,
            distance_metric,
            explain,
            exclude_superseded,
            query_sparse,
            min_confidence,
            as_of_ms,
            valid_window,
            include_quarantined,
        )

    async def graphrag_search(
        self,
        namespace: str,
        *,
        query: str | None = None,
        query_vector: list[float] | None = None,
    ):
        """Run the GraphRAG pipeline: seed -> expand -> retrieve -> generate context."""
        return await self._run(
            self._sync.graphrag_search,
            namespace,
            query=query,
            query_vector=query_vector,
        )

    @property
    def memory(self) -> AsyncMemoryClient:
        """Grouped async memory-record operations (``await db.memory.get(...)``).

        AST-012: short names, no surname (paridad TS ``MemoryClient``).
        """
        return AsyncMemoryClient(self._sync, self._run)

    # ── Mutations (sync wrappers for completeness) ──

    async def put(
        self,
        namespace: str,
        key: str,
        payload: str,
        *,
        metadata: dict | None = None,
        vector: list[float] | None = None,
        ttl_ms: int | None = None,
        sparse_vector: dict | None = None,
        confidence: float | None = None,
    ):
        return await self._run(
            self._sync.put,
            namespace,
            key,
            payload,
            metadata,
            vector,
            ttl_ms,
            sparse_vector,
            confidence,
        )

    # ── Cognitive layer (DIST-02: vanta-memory capture/recall) ──

    async def memory_capture(self, session_id: str, messages: list[dict]) -> dict:
        """Capture conversation turns into the L0 memory layer (LLM-free).

        ``messages``: list of ``{"role", "content", "id"?, "timestamp_ms"?}``
        dicts. Returns ``{"recorded_count", "filtered_messages", "cursor_ms"}``.
        """
        return await self._run(self._sync.memory_capture, session_id, messages)

    async def memory_recall(
        self,
        user_text: str,
        session_key: str,
        *,
        scope: str | None = None,
        max_results: int | None = None,
    ):
        """Recall L1 memories + persona + scene navigation for the current turn.

        Returns the injection dict (``prepend_context`` /
        ``append_system_context`` / ``recalled_memories`` / ``persona`` /
        ``effective_mode``) or ``None`` when there is nothing to inject.
        """
        return await self._run(
            self._sync.memory_recall, user_text, session_key, scope, max_results
        )

    async def delete_by_filter(self, namespace: str, filters: dict) -> int:
        return await self._run(self._sync.delete_by_filter, namespace, filters)

    async def count(self, namespace: str, filters: dict | None = None) -> int:
        return await self._run(self._sync.count, namespace, filters)

    async def similar_to_key(self, namespace: str, key: str, top_k: int = 10) -> list:
        return await self._run(self._sync.similar_to_key, namespace, key, top_k)

    async def compact_wal(self):
        return await self._run(self._sync.compact_wal)

    async def supersede(self, namespace: str, old_key: str, new_key: str):
        return await self._run(self._sync.supersede, namespace, old_key, new_key)

    async def purge_expired(self) -> int:
        return await self._run(self._sync.purge_expired)

    async def flush(self):
        return await self._run(self._sync.flush)

    async def close(self):
        return await self._run(self._sync.close)

    async def insert_node(self, id, content, vector, fields=None):
        """Insert a node by explicit id (W1/API-02 canonical name)."""
        return await self._run(self._sync.insert_node, id, content, vector, fields)

    async def put_batch(self, records, *, confidence: float | None = None):
        """Insert records from a list of dicts (W1/API-02 array-of-objects).

        Each dict mirrors ``put()`` kwargs: ``{"namespace", "key", "payload",
        "metadata", "vector", "ttl_ms", "confidence"}``. ``key`` is required.
        ``confidence`` is a batch-level default (``[0,1]``); a per-record
        ``"confidence"`` key takes precedence (FIND-199).
        """
        return await self._run(self._sync.put_batch, records, confidence)

    async def put_batch_raw(
        self,
        vectors,
        keys,
        *,
        payloads=None,
        metadatas=None,
        namespaces=None,
        ttls=None,
    ):
        """Insert multiple records using a 2D numpy array as vectors (zero-copy).

        Args:
            vectors: 2D numpy float32 array of shape ``[N, D]``, or any buffer-protocol object.
            keys: List of N string keys.
            payloads: Optional list of N string payloads.
            metadatas: Optional list of N dicts or None.
            namespaces: Optional list of N namespace strings (default "default").
            ttls: Optional list of N optional TTL values in ms.

        Returns a list of ``Record`` dicts in input order.
        """
        return await self._run(
            self._sync.put_batch_raw,
            vectors,
            keys,
            payloads,
            metadatas,
            namespaces,
            ttls,
        )

    async def rebuild_index(self):
        return await self._run(self._sync.rebuild_index)

    async def bulk_import(self, path: str):
        return await self._run(self._sync.bulk_import, path)

    async def bulk_import_bytes(self, data: bytes):
        return await self._run(self._sync.bulk_import_bytes, data)

    async def reindex_hnsw_from_text(self, namespace: str, *, page_size: int = 1000):
        return await self._run(self._sync.reindex_hnsw_from_text, namespace, page_size)

    async def export_namespace(self, path, namespace):
        return await self._run(self._sync.export_namespace, path, namespace)

    async def export_all(self, path):
        return await self._run(self._sync.export_all, path)

    async def import_file(self, path):
        return await self._run(self._sync.import_file, path)

    async def audit_text_index(self, namespace=None, deep=False):
        return await self._run(self._sync.audit_text_index, namespace, deep)

    async def repair_text_index(self):
        return await self._run(self._sync.repair_text_index)

    async def operational_metrics(self):
        return await self._run(self._sync.operational_metrics)

    async def get_node(self, id):
        """Get a node by explicit id (W1/API-02 canonical name)."""
        return await self._run(self._sync.get_node, id)

    async def delete_node(self, id, reason="manual deletion"):
        """Delete a node by explicit id (W1/API-02 canonical name)."""
        return await self._run(self._sync.delete_node, id, reason)

    async def search_vector(self, vector, top_k=10):
        return await self._run(self._sync.search_vector, vector, top_k)

    async def search_batch(self, vectors, top_k=10):
        return await self._run(self._sync.search_batch, vectors, top_k)

    async def search_batch_requests(self, requests, top_k=10):
        return await self._run(self._sync.search_batch_requests, requests, top_k)

    async def query(self, iql_query):
        return await self._run(self._sync.query, iql_query)

    async def query_structured(self, iql_query):
        return await self._run(self._sync.query_structured, iql_query)

    async def capabilities(self):
        return await self._run(self._sync.capabilities)

    async def add_edge(
        self, source_id, target_id, label, weight=None, created_at_ms=None
    ):
        return await self._run(
            self._sync.add_edge,
            source_id,
            target_id,
            label,
            weight,
            created_at_ms,
        )

    async def graph_bfs(self, roots, max_depth=999999, direction="Forward"):
        return await self._run(self._sync.graph_bfs, roots, max_depth, direction)

    async def graph_bfs_filtered(
        self,
        roots,
        max_depth=999999,
        direction="Forward",
        labels=None,
        time_range=None,
    ):
        return await self._run(
            self._sync.graph_bfs_filtered,
            roots,
            max_depth,
            direction,
            labels,
            time_range,
        )

    async def graph_dfs(self, roots, max_depth=999999, direction="Forward"):
        return await self._run(self._sync.graph_dfs, roots, max_depth, direction)

    async def graph_topological_sort(self, roots):
        return await self._run(self._sync.graph_topological_sort, roots)

    async def graph_is_dag(self, roots):
        return await self._run(self._sync.graph_is_dag, roots)

    async def graph_page_rank(
        self, roots, max_iterations=100, damping=0.85, tolerance=1e-6
    ):
        return await self._run(
            self._sync.graph_page_rank,
            roots,
            max_iterations,
            damping,
            tolerance,
        )

    async def graph_degree_centrality(self, roots):
        return await self._run(self._sync.graph_degree_centrality, roots)

    async def compact_layout(self):
        return await self._run(self._sync.compact_layout)

    async def list_namespaces(self):
        return await self._run(self._sync.list_namespaces)

    async def generate_snippet(self, payload, text_query, with_highlighting=False):
        return await self._run(
            self._sync.generate_snippet,
            payload,
            text_query,
            with_highlighting,
        )

    async def explain_memory_search(
        self,
        namespace: str,
        query_vector: list[float],
        *,
        filters: dict | None = None,
        text_query: str | None = None,
        top_k: int = 10,
        distance_metric: str | None = None,
        query_sparse: dict | None = None,
    ):
        return await self._run(
            self._sync.explain_memory_search,
            namespace,
            query_vector,
            filters,
            text_query,
            top_k,
            distance_metric,
            query_sparse,
        )

    # ── Passthrough for sync methods ──

    @staticmethod
    def memory_node_id(namespace: str, key: str) -> int:
        """Compute the deterministic 128-bit node ID for ``(namespace, key)``.

        Intentionally synchronous: pure CPU hash with no engine handle or I/O,
        so it can be called as ``AsyncClient.memory_node_id(ns, key)`` too.
        """
        return memory_node_id(namespace, key)

    async def forget(
        self, namespace: str, target: str | dict, mode: str = "soft"
    ) -> dict:
        return await self._run(self._sync.forget, namespace, target, mode)

    async def code_index(self, namespace: str, path: str, max_files: int = 200) -> dict:
        return await self._run(self._sync.code_index, namespace, path, max_files)

    async def parse(self, query: str) -> dict:
        return await self._run(self._sync.parse, query)

    async def verify_export_integrity(self, path: str) -> dict:
        return await self._run(self._sync.verify_export_integrity, path)

    async def embed_texts(self, texts: list[str]) -> dict:
        return await self._run(self._sync.embed_texts, texts)

    async def embedding_health(self) -> dict:
        return await self._run(self._sync.embedding_health)

    async def recover_archived_nodes(self, summary_id: str) -> list:
        return await self._run(self._sync.recover_archived_nodes, summary_id)

    async def hardware_profile(self):
        return await self._run(self._sync.hardware_profile)

    def __repr__(self):
        return f"AsyncClient(sync={self._sync!r})"
