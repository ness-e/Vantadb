from __future__ import annotations

import uuid
from typing import Any, Callable, Dict, List, Optional

import vantadb as vanta  # FIND-1048: canonical name (vantadb_py is the deprecated alias)

DEFAULT_NAMESPACE = "letta"
DEFAULT_TOP_K = 4


class VantaDBVectorStore:
    def __init__(
        self,
        embedding: Optional[Callable[[str], List[float]]] = None,
        *,
        db_path: str = "./vantadb_data",
        namespace: str = DEFAULT_NAMESPACE,
        memory_limit_bytes: Optional[int] = None,
        read_only: bool = False,
        backend: Optional[str] = None,
    ):
        """Initialize a VantaDB vector store for Letta.

        Args:
            embedding: Optional callable that converts text to an
                embedding vector list. Used for semantic search.
            db_path: Filesystem path for the VantaDB database.
                Defaults to ``"./vantadb_data"``.
            namespace: VantaDB namespace to operate on.
                Defaults to ``"letta"``.
            memory_limit_bytes: Optional maximum memory usage in bytes.
            read_only: If True, open the database in read-only mode.
                Defaults to False.
            backend: Optional backend identifier for VantaDB.
        """
        self.embedding = embedding
        self.namespace = namespace
        self.path = db_path
        self.memory_limit_bytes = memory_limit_bytes
        self.read_only = read_only
        self.backend = backend
        self._db = vanta.Client(
            db_path,
            memory_limit_bytes=memory_limit_bytes,
            read_only=read_only,
            backend=backend,
        )

    def insert(
        self,
        text: str,
        source: Optional[str] = None,
        metadata: Optional[Dict[str, Any]] = None,
    ) -> str:
        """Insert a text entry into the store.

        Generates a UUID key automatically. If an embedding function
        is configured, the vector is computed and stored alongside
        the text.

        Args:
            text: The text content to insert. Must be non-empty.
            source: Optional source identifier; stored in metadata
                under the ``"source"`` key.
            metadata: Optional dictionary of additional metadata.

        Returns:
            The generated key (UUID string) for the inserted entry.

        Raises:
            ValueError: If ``text`` is empty or whitespace-only.
        """
        if not text or not text.strip():
            raise ValueError("text must be a non-empty string")
        key = str(uuid.uuid4())
        meta = dict(metadata or {})
        if source:
            meta["source"] = source
        kwargs: Dict[str, Any] = {"metadata": meta}
        if self.embedding is not None:
            kwargs["vector"] = self.embedding(text)
        self._db.put(self.namespace, key, text, **kwargs)
        return key

    def search(
        self,
        query: str,
        k: int = DEFAULT_TOP_K,
        *,
        text_query: Optional[str] = None,
    ) -> List[dict]:
        """Search the store by vector similarity, hybrid RRF, or BM25 text.

        When an embedding function is configured, performs a vector similarity
        search (and fuses with BM25 when ``text_query`` is provided); otherwise
        executes BM25 lexical search for non-empty queries via the core engine.

        Args:
            query: The search query string.
            k: Number of results to return. Must be positive.
                Defaults to 4.
            text_query: Optional lexical query string for hybrid RRF or BM25
                override.

        Returns:
            A list of dictionaries with ``"key"``, ``"text"``,
            ``"metadata"``, and ``"score"`` keys.

        Raises:
            ValueError: If ``k`` is not positive.
        """
        if k <= 0:
            raise ValueError("k must be > 0")
        if self.embedding is None:
            lexical = text_query or (query.strip() if query else "")
            if not lexical:
                results = self._db.memory.list(self.namespace, limit=k)
                return [
                    {"key": rec.key, "text": rec.payload, "metadata": dict(rec.metadata), "score": 1.0}
                    for rec in results.records
                ]
            results = self._db.memory.search(
                self.namespace,
                None,
                text_query=lexical,
                top_k=k,
            )
            return [
                {"key": hit.key, "text": hit.payload, "metadata": dict(hit.metadata), "score": hit.score}
                for hit in results
            ]
        vector = self.embedding(query)
        search_kwargs: Dict[str, Any] = {
            "top_k": k,
            "distance_metric": "cosine",
        }
        if text_query:
            search_kwargs["text_query"] = text_query
        results = self._db.memory.search(self.namespace, vector, **search_kwargs)
        return [
            {"key": hit.key, "text": hit.payload, "metadata": dict(hit.metadata), "score": hit.score}
            for hit in results
        ]

    def delete(self, key: str) -> bool:
        """Delete a single record by its key.

        Args:
            key: The key of the record to delete.

        Returns:
            ``True`` if the deletion succeeded, ``False`` otherwise.
        """
        return self._db.memory.delete(self.namespace, key)

    def list(self, limit: int = 100, filters: Optional[Dict[str, Any]] = None) -> List[dict]:
        """List records in the store, with optional metadata filtering.

        Args:
            limit: Maximum number of records to return.
                Defaults to 100. Must be positive.
            filters: Optional dictionary of metadata field-value pairs
                to filter by.

        Returns:
            A list of dictionaries with ``"key"``, ``"text"``, and
            ``"metadata"`` keys.

        Raises:
            ValueError: If ``limit`` is not positive.
        """
        if limit <= 0:
            raise ValueError("limit must be positive")
        kwargs: Dict[str, Any] = {"namespace": self.namespace, "limit": limit}
        if filters:
            kwargs["filters"] = filters
        results = self._db.memory.list(**kwargs)
        return [
            {"key": r.key, "text": r.payload, "metadata": dict(r.metadata)}
            for r in results.records
        ]

    def set_embedding(self, embedding_fn: Callable) -> None:
        """Set the embedding function.

        Call after ``from_dict()`` to restore embedding capability
        that was lost during serialization (callables are not
        serializable).
        """
        self.embedding = embedding_fn

    def to_dict(self) -> Dict[str, Any]:
        """Serialize the store configuration to a dictionary.

        The ``embedding`` callable is explicitly set to ``None``
        because callables are not serializable.  After deserializing
        with ``from_dict()`` call ``set_embedding()`` to restore it.

        Returns:
            A dictionary with all constructor parameters
            for round-tripping via ``from_dict()``.
        """
        return {
            "db_path": self.path,
            "namespace": self.namespace,
            "embedding": None,  # callable is not serializable
            "memory_limit_bytes": self.memory_limit_bytes,
            "read_only": self.read_only,
            "backend": self.backend,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> VantaDBVectorStore:
        """Deserialize store configuration from a dictionary.

        Args:
            data: Dictionary with constructor parameters,
                as produced by ``to_dict()``.

        Returns:
            A new ``VantaDBVectorStore`` instance.
        """
        return cls(
            db_path=data["db_path"],
            namespace=data.get("namespace", DEFAULT_NAMESPACE),
            embedding=data.get("embedding"),  # None if not present
            memory_limit_bytes=data.get("memory_limit_bytes"),
            read_only=data.get("read_only", False),
            backend=data.get("backend"),
        )

    # ── Lifecycle management ──────────────────────────────────

    def flush(self) -> None:
        """Flush pending writes to durable storage."""
        if hasattr(self._db, "flush"):
            self._db.flush()

    def close(self) -> None:
        """Close the underlying VantaDB client."""
        if hasattr(self._db, "close"):
            self._db.close()

    def __enter__(self) -> VantaDBVectorStore:
        return self

    def __exit__(self, exc_type: Any, exc: Any, tb: Any) -> None:
        self.close()
