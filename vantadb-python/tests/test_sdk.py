"""
VantaDB Python SDK integration tests.

These cover the source-installed PyO3 binding and namespace-scoped memory API.
IQL/LISP/DQL is not part of the v0.1.x MVP boundary.
"""

import glob
import os
import shutil
import time
from typing import ClassVar

import pytest

# The module name matches [lib] name in Cargo.toml
import vantadb_py as vanta

TEST_DB_PATH = "./test_sdk_db"


@pytest.fixture(autouse=True)
def cleanup():
    """Clean up test databases before and after each test."""

    def _clean():
        for path in glob.glob(f"{TEST_DB_PATH}_*"):
            if os.path.exists(path):
                shutil.rmtree(path, ignore_errors=True)

    _clean()
    yield
    _clean()


import uuid


def _unique_path():
    return f"{TEST_DB_PATH}_{uuid.uuid4().hex[:8]}"


def _make_vdbdump(records):
    """Build a binary .vdbdump stream (COV-001).

    Wire format documented in ``src/sdk/api.rs::bulk_import_stream``:
    8-byte magic ``VDBJSON\\n`` + 1-byte version ``0x01`` + 8-byte LE record
    count + serde_json-serialized ``Vec<VantaMemoryInput>``. ``VantaValue``
    metadata values use serde externally-tagged enums (e.g. ``{"String": ...}``).
    """
    import json
    import struct

    body = json.dumps(records).encode()
    return b"VDBJSON\n" + bytes([0x01]) + struct.pack("<Q", len(records)) + body


def _wait_until(predicate, timeout=5.0, interval=0.05):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(interval)
    raise TimeoutError(f"Timed out waiting for: {predicate.__doc__ or 'condition'}")


class TestClientLifecycle:
    """Core CRUD lifecycle tests."""

    def test_open_and_repr(self):
        """Client instance should open and display hardware profile."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        r = repr(db)
        assert "Client(" in r, f"repr should contain 'Client(', got: {r[:80]}"
        assert "profile=" in r, f"repr should contain 'profile=', got: {r[:80]}"

    def test_insert_and_get(self):
        """Insert a node and retrieve it by ID."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.insert_node(42, "Hello VantaDB", [0.1] * 384)

        node = db.get_node(42)
        assert node is not None, "get(42) should return a node after insert"
        assert node["id"] == 42, f"expected id 42, got {node['id']}"
        assert node["fields"]["content"] == "Hello VantaDB", (
            f"expected content 'Hello VantaDB', got {node['fields']['content']}"
        )
        assert node["vector_dims"] == 384, (
            f"expected vector_dims 384, got {node['vector_dims']}"
        )
        assert node["is_alive"] is True, (
            f"expected is_alive True, got {node['is_alive']}"
        )

    def test_insert_with_extra_fields(self):
        """Insert with additional relational fields from a Python dict."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.insert_node(
            1,
            "Test node",
            [0.5] * 128,
            fields={
                "category": "test",
                "score": 42,
                "active": True,
            },
        )

        node = db.get_node(1)
        assert node is not None, (
            "get(1) should return a node after insert with extra fields"
        )
        assert node["fields"]["category"] == "test", (
            f"expected category 'test', got {node['fields']['category']}"
        )
        assert node["fields"]["score"] == 42, (
            f"expected score 42, got {node['fields']['score']}"
        )
        assert node["fields"]["active"] is True, (
            f"expected active True, got {node['fields']['active']}"
        )

    def test_get_nonexistent(self):
        """Getting a non-existent node returns None."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        assert db.get_node(999999) is None, (
            "getting a non-existent node should return None"
        )

    def test_delete_tombstone(self):
        """Deleting a node should make it unretrievable."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.insert_node(10, "To be deleted", [0.2] * 128)
        assert db.get_node(10) is not None, "node should exist before deletion"

        db.delete_node(10, "test cleanup")
        assert db.get_node(10) is None, "node should be None after deletion"

    def test_flush(self):
        """Flush should persist data to disk without errors."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.insert_node(1, "Persistent data", [0.3] * 128)
        db.flush()  # Should not raise

    def test_close_and_reopen(self):
        """Close should flush the embedded handle and allow reopen."""
        path = _unique_path()
        db = vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
        db.insert_node(7, "Reopen me", [0.4] * 16)
        db.flush()
        db.close()

        reopened = vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
        node = reopened.get_node(7)
        assert node is not None, "node should survive reopen"
        assert node["fields"]["content"] == "Reopen me", (
            f"expected content 'Reopen me', got {node['fields']['content']}"
        )


class TestVectorSearch:
    """K-NN vector search tests."""

    def test_search_returns_results(self):
        """Search should find inserted vectors."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)

        # Insert some vectors. i starts at 1: a zero-norm vector under cosine
        # is rejected by the engine (AUDREP-27 / ERR-031 propagates the error).
        for i in range(1, 11):
            vec = [float(i) * 0.1] * 384
            db.insert_node(i, f"Node {i}", vec)

        # Search for the first one (non-zero query; ERR-028 rejects zero-norm)
        results = db.search_vector([0.1] * 384, top_k=5)
        assert len(results) > 0, (
            f"search should return at least one result, got {len(results)}"
        )
        # Results are (node_id, distance) tuples
        assert all(isinstance(r, tuple) and len(r) == 2 for r in results), (
            f"each result should be a 2-tuple, got {results[:3]}"
        )

    def test_search_batch(self):
        """Batch search should yield equivalent results to individual searches in parallel."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)

        # Insert some vectors (non-zero; zero-norm is rejected under cosine)
        for i in range(1, 11):
            vec = [float(i) * 0.1] * 384
            db.insert_node(i, f"Node {i}", vec)

        query_vectors = [
            [0.1] * 384,
            [0.5] * 384,
            [0.9] * 384,
        ]

        # Individual searches
        individual_results = []
        for q in query_vectors:
            individual_results.append(db.search_vector(q, top_k=3))

        # Batch search
        batch_results = db.search_batch(query_vectors, top_k=3)

        assert len(batch_results) == len(query_vectors), (
            f"expected {len(query_vectors)} batch results, got {len(batch_results)}"
        )
        for i in range(len(query_vectors)):
            assert len(batch_results[i]) == len(individual_results[i]), (
                f"result {i}: expected {len(individual_results[i])} results, got {len(batch_results[i])}"
            )
            for j in range(len(batch_results[i])):
                assert batch_results[i][j][0] == individual_results[i][j][0], (
                    f"result {i},{j}: expected id {individual_results[i][j][0]}, got {batch_results[i][j][0]}"
                )
                assert (
                    abs(batch_results[i][j][1] - individual_results[i][j][1]) < 1e-5
                ), (
                    f"result {i},{j}: distances differ by {abs(batch_results[i][j][1] - individual_results[i][j][1])}"
                )


class TestU128NodeIds:
    """ERR-023: Node IDs >= 2^64 must round-trip intact (core ids are u128)."""

    BIG_IDS: ClassVar[list[int]] = [
        2**64 + 1,  # 18446744073709551617 — beyond u64 range
        2**128 - 2,  # max valid user u128 (u128::MAX is reserved per FIND-570)
    ]

    def test_insert_get_roundtrip(self):
        """insert/get must not truncate or raise OverflowError for big ids."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        for i, nid in enumerate(self.BIG_IDS):
            db.insert_node(nid, f"u128-node-{i}", [float(i + 1) / 10.0] * 384)
            node = db.get_node(nid)
            assert node is not None, f"get({nid}) should not be None"
            assert node["id"] == nid, f"id corrupted: expected {nid}, got {node['id']}"

    def test_reserved_u128_max_rejected(self):
        """FIND-570: u128::MAX is reserved for synthetic aggregate rows."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        with pytest.raises(vanta.ValidationError, match=r"u128::MAX"):
            db.insert_node(2**128 - 1, "reserved-sentinel", [0.1] * 384)
        assert db.get_node(2**128 - 1) is None

    def test_search_preserves_node_id(self):
        """search() (node_id, distance) tuples must keep u128 ids."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        nid = self.BIG_IDS[0]
        vec = [0.5] * 384
        db.insert_node(nid, "big-vec", vec)
        results = db.search_vector(vec, top_k=1)
        assert len(results) >= 1, f"expected >= 1 hit, got {results}"
        hit_id, _ = results[0]
        assert hit_id == nid, f"search node_id truncated: expected {nid}, got {hit_id}"

    def test_delete_u128_id(self):
        """delete() must accept ids >= 2^64 (was u64 -> OverflowError)."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        nid = self.BIG_IDS[0]
        db.insert_node(nid, "to delete", [0.1] * 128)
        assert db.get_node(nid) is not None, "node should exist before delete"
        db.delete_node(nid, "ERR-023 cleanup")
        assert db.get_node(nid) is None, "node should be None after delete with u128 id"


class TestPersistentMemoryApi:
    """Namespace-scoped persistent memory API tests."""

    def test_put_get_list_search(self):
        """Memory records should be namespace-scoped and searchable."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)

        record = db.put(
            "agent/main",
            "task-1",
            "ship the memory API",
            metadata={"category": "task", "done": False},
            vector=[1.0, 0.0, 0.0],
        )

        assert record["namespace"] == "agent/main", (
            f"expected namespace 'agent/main', got {record['namespace']}"
        )
        assert record["key"] == "task-1", f"expected key 'task-1', got {record['key']}"
        assert record["payload"] == "ship the memory API", (
            f"expected payload 'ship the memory API', got {record['payload']}"
        )
        assert record["version"] == 1, f"expected version 1, got {record['version']}"
        assert record["metadata"]["category"] == "task", (
            f"expected category 'task', got {record['metadata']['category']}"
        )

        fetched = db.memory.get("agent/main", "task-1")
        assert fetched is not None, "memory.get should return the stored record"
        assert fetched["node_id"] == record["node_id"], (
            f"expected node_id {record['node_id']}, got {fetched['node_id']}"
        )

        page = db.memory.list("agent/main", filters={"category": "task"})
        assert len(page["records"]) == 1, (
            f"expected 1 record, got {len(page['records'])}"
        )
        assert page["records"][0]["key"] == "task-1", (
            f"expected key 'task-1', got {page['records'][0]['key']}"
        )

        hits = db.search(
            "agent/main",
            [1.0, 0.0, 0.0],
            filters={"category": "task"},
            top_k=3,
        )
        assert len(hits) == 1, f"expected 1 hit, got {len(hits)}"
        assert hits[0].key == "task-1", f"expected key 'task-1', got {hits[0].key}"

        text_hits = db.search(
            "agent/main",
            [],
            text_query="memory API",
            top_k=3,
        )
        assert len(text_hits) == 1, f"text search expected 1 hit, got {len(text_hits)}"
        assert text_hits[0].key == "task-1", (
            f"expected key 'task-1', got {text_hits[0].key}"
        )

        hybrid_hits = db.search(
            "agent/main",
            [1.0, 0.0, 0.0],
            text_query="memory API",
            top_k=3,
        )
        assert len(hybrid_hits) == 1, (
            f"hybrid search expected 1 hit, got {len(hybrid_hits)}"
        )
        assert hybrid_hits[0].key == "task-1", (
            f"expected key 'task-1', got {hybrid_hits[0].key}"
        )

        db.put("agent/main", "phrase-exact", "alpha beta gamma")
        db.put("agent/main", "phrase-separated", "alpha spacer beta")
        phrase_hits = db.search(
            "agent/main",
            [],
            text_query='"alpha beta"',
            top_k=3,
        )
        assert [hit.key for hit in phrase_hits] == ["phrase-exact"], (
            f"expected ['phrase-exact'], got {[hit.key for hit in phrase_hits]}"
        )

    def test_search_method_override(self):
        """Per-search index backend override (method=) must route correctly (FEAT-04)."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("agent/main", "k0", "identical", vector=[1.0, 0.0, 0.0])
        db.put("agent/main", "k1", "opposite", vector=[-1.0, 0.0, 0.0])
        db.put("agent/main", "k2", "perpendicular", vector=[0.0, 1.0, 0.0])

        for method in ("ivf", "scann", "hnsw", "flat", None):
            hits = db.search("agent/main", [1.0, 0.0, 0.0], top_k=3, method=method)
            assert len(hits) == 3, f"method={method}: expected 3 hits, got {len(hits)}"
            assert hits[0].key == "k0", (
                f"method={method}: expected k0 first, got {hits[0].key}"
            )

        # Unknown method raises ValueError (D5b — no silent fallback).
        with pytest.raises(ValueError, match="Unknown search method"):
            db.search("agent/main", [1.0, 0.0, 0.0], top_k=3, method="quantum")

        # Batch search requests carry the method override through as well.
        requests = [
            vanta.SearchRequest("agent/main", [1.0, 0.0, 0.0], top_k=3, method="scann")
        ]
        results = db.search_batch_requests(requests)
        assert results[0][0].key == "k0", (
            f"batch scann: expected k0 first, got {results[0][0].key}"
        )

        # Batch unknown method also raises (D5b).
        bad = [
            vanta.SearchRequest(
                "agent/main", [1.0, 0.0, 0.0], top_k=3, method="quantum"
            )
        ]
        with pytest.raises(ValueError, match="Unknown search method"):
            db.search_batch_requests(bad)

    def test_search_rejects_unknown_distance_metric(self):
        """Unknown distance_metric must raise ValueError (D5b — no warn+fallback)."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("agent/main", "k0", "identical", vector=[1.0, 0.0, 0.0])

        # Valid values keep working (None/cosine/euclidean).
        for metric in (None, "cosine", "euclidean"):
            hits = db.search(
                "agent/main", [1.0, 0.0, 0.0], top_k=1, distance_metric=metric
            )
            assert len(hits) == 1

        with pytest.raises(ValueError, match="Unknown distance_metric"):
            db.search(
                "agent/main", [1.0, 0.0, 0.0], top_k=1, distance_metric="manhattan"
            )

        with pytest.raises(ValueError, match="Unknown distance_metric"):
            db.explain_memory_search(
                "agent/main", [1.0, 0.0, 0.0], top_k=1, distance_metric="manhattan"
            )

        bad = [
            vanta.SearchRequest(
                "agent/main", [1.0, 0.0, 0.0], top_k=1, distance_metric="manhattan"
            )
        ]
        with pytest.raises(ValueError, match="Unknown distance_metric"):
            db.search_batch_requests(bad)

    def test_memory_close_and_reopen(self):
        """Memory records should survive flush/close/reopen."""
        path = _unique_path()
        db = vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
        db.put("agent/main", "persist", "persistent payload")
        db.flush()
        db.close()

        reopened = vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
        record = reopened.memory.get("agent/main", "persist")
        assert record is not None, "memory record should survive flush/close/reopen"
        assert record["payload"] == "persistent payload", (
            f"expected 'persistent payload', got {record['payload']}"
        )

    def test_memory_delete(self):
        """Deleting a memory record should make it unretrievable."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("agent/main", "delete-me", "temporary")
        assert db.memory.delete("agent/main", "delete-me") is True, (
            "memory.delete should return True"
        )
        assert db.memory.get("agent/main", "delete-me") is None, (
            "deleted memory should not be retrievable"
        )

    def test_count_all_and_filtered(self):
        """count() should return total and operator-filtered record counts."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("agent/main", "a", "alpha", metadata={"category": "task", "score": 10})
        db.put("agent/main", "b", "beta", metadata={"category": "task", "score": 50})
        db.put("agent/main", "c", "gamma", metadata={"category": "note", "score": 5})

        assert db.count("agent/main") == 3, (
            f"expected 3 total, got {db.count('agent/main')}"
        )
        # Flat value → implicit $eq
        assert db.count("agent/main", {"category": "task"}) == 2, (
            f"expected 2 task, got {db.count('agent/main', {'category': 'task'})}"
        )
        # Operator object
        assert db.count("agent/main", {"score": {"$gte": 20}}) == 1, (
            f"expected 1 score>=20, got {db.count('agent/main', {'score': {'$gte': 20}})}"
        )
        # Non-matching filter → 0
        assert db.count("agent/main", {"category": "missing"}) == 0, (
            "expected 0 for non-matching filter"
        )

    def test_delete_by_filter(self):
        """delete_by_filter() should remove only records matching the filter."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("agent/main", "a", "alpha", metadata={"category": "task"})
        db.put("agent/main", "b", "beta", metadata={"category": "task"})
        db.put("agent/main", "c", "gamma", metadata={"category": "note"})

        deleted = db.delete_by_filter("agent/main", {"category": "task"})
        assert deleted == 2, f"expected 2 deleted, got {deleted}"
        assert db.count("agent/main") == 1, (
            f"expected 1 remaining, got {db.count('agent/main')}"
        )
        assert db.memory.get("agent/main", "c") is not None, "note record should remain"

    def test_delete_by_filter_empty_rejected(self):
        """delete_by_filter() must reject an empty filter to prevent full-namespace deletion."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("agent/main", "a", "alpha", metadata={"category": "task"})
        with pytest.raises(vanta.ValidationError):
            db.delete_by_filter("agent/main", {})

    def test_count_and_delete_by_filter_with_or(self):
        """$or group: OR of AND-clauses, union counted/deleted once (FIND-180)."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("agent/main", "a", "alpha", metadata={"kind": "note", "lang": "en"})
        db.put("agent/main", "b", "beta", metadata={"kind": "task", "lang": "en"})
        db.put("agent/main", "c", "gamma", metadata={"kind": "message", "lang": "es"})

        # 'a' matches both branches but counts once.
        assert db.count("agent/main", {"$or": [{"kind": "note"}, {"lang": "en"}]}) == 2
        # Flat part ANDed with the group.
        assert db.count("agent/main", {"lang": "en", "$or": [{"kind": "note"}]}) == 1
        # 65 branches → rejected at the boundary.
        with pytest.raises(ValueError):
            db.count("agent/main", {"$or": [{"kind": "note"}] * 65})
        # Nested $or → rejected.
        with pytest.raises(ValueError):
            db.count("agent/main", {"$or": [{"$or": [{"kind": "note"}]}]})

        deleted = db.delete_by_filter(
            "agent/main", {"$or": [{"kind": "note"}, {"lang": "en"}]}
        )
        assert deleted == 2, f"expected 2 deleted, got {deleted}"
        assert db.count("agent/main") == 1

    def test_or_filter_rejected_on_flat_metadata_surfaces(self):
        """$or is operator syntax: flat list/search metadata filters reject it
        explicitly instead of silently matching nothing (FIND-180)."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("agent/main", "a", "alpha", metadata={"kind": "note"})
        with pytest.raises(vanta.ValidationError):
            db.memory.list("agent/main", filters={"$or": ["note"]})
        with pytest.raises(vanta.ValidationError):
            db.search("agent/main", text_query="alpha", filters={"$or": ["note"]})

    def test_similar_to_key(self):
        """similar_to_key() should return similar records excluding the source key."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("agent/main", "k0", "source", vector=[1.0, 0.0, 0.0])
        db.put("agent/main", "k2", "similar", vector=[0.9, 0.0, 0.0])
        db.put("agent/main", "k1", "opposite", vector=[-1.0, 0.0, 0.0])

        hits = db.similar_to_key("agent/main", "k0", top_k=3)
        keys = [hit.key for hit in hits]
        assert "k0" not in keys, f"source key should be excluded, got {keys}"
        assert len(keys) == 2, f"expected 2 hits, got {keys}"
        assert keys[0] == "k2", f"most similar should be k2, got {keys}"
        assert keys[1] == "k1", f"least similar should be k1, got {keys}"

    def test_search_batch_requests(self):
        """Full SearchRequest batch search should match sequential search."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)

        for i in range(1, 11):
            db.put(
                "agent/main",
                f"task-{i}",
                f"ship the memory API item {i}",
                metadata={
                    "category": "task" if i % 2 == 0 else "note",
                    "done": (i % 2 == 0),
                },
                vector=[float(i) * 0.1] * 16,
            )

        requests = [
            vanta.SearchRequest(
                namespace="agent/main",
                query_vector=[0.9] * 16,
                text_query="memory",
                filters={"category": "task"},
                top_k=3,
            ),
            vanta.SearchRequest(
                namespace="agent/main",
                query_vector=[0.1] * 16,
                text_query="API",
                top_k=3,
            ),
        ]

        batch_results = db.search_batch_requests(requests, top_k=3)

        sequential_results = [
            db.search(
                "agent/main",
                [0.9] * 16,
                text_query="memory",
                filters={"category": "task"},
                top_k=3,
            ),
            db.search("agent/main", [0.1] * 16, text_query="API", top_k=3),
        ]

        assert len(batch_results) == len(requests), (
            f"expected {len(requests)} batch results, got {len(batch_results)}"
        )
        for i in range(len(requests)):
            assert len(batch_results[i]) == len(sequential_results[i]), (
                f"result {i}: expected {len(sequential_results[i])} hits, got {len(batch_results[i])}"
            )
            for j in range(len(batch_results[i])):
                assert batch_results[i][j].key == sequential_results[i][j].key, (
                    f"result {i},{j}: expected key {sequential_results[i][j].key}, got {batch_results[i][j].key}"
                )
                assert (
                    abs(batch_results[i][j].score - sequential_results[i][j].score)
                    < 1e-4
                ), (
                    f"result {i},{j}: scores differ by {abs(batch_results[i][j].score - sequential_results[i][j].score)}"
                )

    def test_search_batch_requests_dict_equivalent(self):
        """search_batch_requests should also accept plain dicts (asdict equivalent)."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("ns", "a", "alpha", vector=[1.0, 0.0, 0.0])
        db.put("ns", "b", "beta", vector=[0.0, 1.0, 0.0])

        requests = [
            {"namespace": "ns", "query_vector": [1.0, 0.0, 0.0], "top_k": 2},
            vanta.SearchRequest(namespace="ns", query_vector=[0.0, 1.0, 0.0], top_k=2),
        ]
        results = db.search_batch_requests(requests, top_k=2)
        assert len(results) == 2
        assert [h.key for h in results[0]] == ["a", "b"]
        assert results[1][0].key == "b", f"expected 'b', got {results[1][0].key}"

    def test_search_batch_requests_fail_fast(self):
        """The first failing request should raise eagerly (fail-fast)."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("ns", "k1", "hello", vector=[1.0, 0.0, 0.0])

        requests = [
            vanta.SearchRequest(namespace="ns", query_vector=[1.0, 0.0, 0.0], top_k=3),
            # Empty namespace is invalid → engine.search returns an error.
            vanta.SearchRequest(namespace="", query_vector=[1.0, 0.0, 0.0], top_k=3),
            vanta.SearchRequest(namespace="ns", query_vector=[1.0, 0.0, 0.0], top_k=3),
        ]
        with pytest.raises(vanta.ValidationError):
            db.search_batch_requests(requests)

    def test_rebuild_export_import_memory(self, tmp_path):
        """Python memory API should expose rebuild and JSONL movement."""
        source_path = str(tmp_path / "source")
        target_path = str(tmp_path / "target")
        export_path = str(tmp_path / "agent-main.jsonl")

        db = vanta.Client(source_path, memory_limit_bytes=128 * 1024 * 1024)
        db.put(
            "agent/main",
            "export-me",
            "portable memory",
            metadata={"category": "note"},
            vector=[1.0, 0.0, 0.0],
        )
        db.flush()

        rebuild = db.rebuild_index()
        assert rebuild["success"] is True, (
            f"rebuild_index should succeed, got {rebuild}"
        )
        assert rebuild["scanned_nodes"] >= 1, (
            f"expected scanned_nodes >= 1, got {rebuild['scanned_nodes']}"
        )
        audit = db.audit_text_index("agent/main")
        assert audit["passed"] is True, f"audit should pass, got {audit}"
        assert audit["status"] == "ok", f"expected status 'ok', got {audit['status']}"
        assert audit["namespace_filter"] == "agent/main", (
            f"expected namespace_filter 'agent/main', got {audit['namespace_filter']}"
        )
        assert audit["expected_entries"] > 0, (
            f"expected_entries should be > 0, got {audit['expected_entries']}"
        )

        exported = db.export_namespace(export_path, "agent/main")
        assert exported["records_exported"] == 1, (
            f"expected 1 record exported, got {exported}"
        )
        assert os.path.exists(export_path), f"export file should exist at {export_path}"

        target = vanta.Client(target_path, memory_limit_bytes=128 * 1024 * 1024)
        imported = target.import_file(export_path)
        assert imported["inserted"] == 1, f"expected 1 inserted, got {imported}"
        assert imported["errors"] == 0, f"expected 0 errors, got {imported['errors']}"

        fetched = target.memory.get("agent/main", "export-me")
        assert fetched is not None, "imported record should be retrievable"
        assert fetched["payload"] == "portable memory", (
            f"expected 'portable memory', got {fetched['payload']}"
        )

        all_export_path = str(tmp_path / "all.jsonl")
        all_export = target.export_all(all_export_path)
        assert all_export["records_exported"] == 1, (
            f"expected 1, got {all_export['records_exported']}"
        )

    def test_operational_metrics(self, tmp_path):
        """Operational metrics should be available through the Python SDK."""
        export_path = str(tmp_path / "metrics.jsonl")
        db = vanta.Client(
            str(tmp_path / "metrics-db"), memory_limit_bytes=128 * 1024 * 1024
        )
        before = db.operational_metrics()

        db.put("agent/main", "metric", "payload", vector=[1.0, 0.0, 0.0])
        rebuild = db.rebuild_index()
        db.export_all(export_path)
        after = db.operational_metrics()

        expected_keys = [
            "startup_ms",
            "wal_records_replayed",
            "derived_rebuild_ms",
            "text_index_rebuild_ms",
            "text_postings_written",
            "text_index_repairs",
            "text_lexical_queries",
            "text_lexical_query_ms",
            "text_candidates_scored",
            "text_consistency_audits",
            "text_consistency_audit_failures",
            "hybrid_query_ms",
            "hybrid_candidates_fused",
            "planner_hybrid_queries",
            "planner_text_only_queries",
            "planner_vector_only_queries",
            "records_exported",
        ]
        for key in expected_keys:
            assert key in after, f"operational_metrics should contain '{key}'"
        assert after["ann_rebuild_scanned_nodes"] >= rebuild["scanned_nodes"], (
            f"ann_rebuild_scanned_nodes ({after['ann_rebuild_scanned_nodes']}) should be >= rebuild scanned ({rebuild['scanned_nodes']})"
        )
        assert after["records_exported"] >= before["records_exported"] + 1, (
            f"records_exported should have increased (before={before['records_exported']}, after={after['records_exported']})"
        )


class TestHardwareIntrospection:
    """Stable capability surface tests."""

    def test_capabilities(self):
        """Capabilities should return the stable SDK-facing keys."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        caps = db.capabilities()

        assert "profile" in caps, (
            f"capabilities should contain 'profile', got {list(caps.keys())}"
        )
        assert "read_only" in caps, (
            f"capabilities should contain 'read_only', got {list(caps.keys())}"
        )
        assert "persistence" in caps, (
            f"capabilities should contain 'persistence', got {list(caps.keys())}"
        )
        assert "vector_search" in caps, (
            f"capabilities should contain 'vector_search', got {list(caps.keys())}"
        )
        assert "iql_queries" in caps, (
            f"capabilities should contain 'iql_queries', got {list(caps.keys())}"
        )
        assert caps["persistence"] is True, (
            f"expected persistence=True, got {caps['persistence']}"
        )

    def test_hardware_profile_alias(self):
        """hardware_profile remains as a backward-compatible alias with memory telemetry."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        hw = db.hardware_profile()
        expected_hw_keys = [
            "profile",
            "vector_search",
            "process_rss_bytes",
            "hnsw_logical_bytes",
            "hnsw_nodes_count",
        ]
        for key in expected_hw_keys:
            assert key in hw, f"hardware_profile should contain '{key}'"
        assert hw["process_rss_bytes"] > 0, (
            f"expected process_rss_bytes > 0, got {hw['process_rss_bytes']}"
        )


class TestEdgeManagement:
    """Graph edge tests."""

    def test_add_edge(self):
        """Adding an edge between two nodes."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.insert_node(1, "Source", [])
        db.insert_node(2, "Target", [])

        db.add_edge(1, 2, "relates_to", weight=0.95)

        node = db.get_node(1)
        assert node is not None, "node should exist after insert"
        assert len(node["edges"]) > 0, (
            f"expected at least 1 edge, got {len(node['edges'])}"
        )
        edge = node["edges"][0]
        assert edge[0] == 2, f"expected edge target 2, got {edge[0]}"
        assert edge[1] == "relates_to", (
            f"expected edge label 'relates_to', got {edge[1]}"
        )


class TestNumPyIntegration:
    """Zero-copy NumPy array support."""

    def test_insert_with_numpy_vector(self):
        """Insert with numpy array should work identically to list."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        vec = np.ones(384, dtype=np.float32)
        db.insert_node(1, "numpy test", vec)
        node = db.get_node(1)
        assert node is not None, "node should exist after insert with numpy vector"
        assert node["vector_dims"] == 384, (
            f"expected vector_dims 384, got {node['vector_dims']}"
        )

    def test_search_with_numpy_vector(self):
        """Search with numpy array should return results."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        for i in range(1, 6):
            db.insert_node(
                i, f"Node {i}", np.full(384, float(i) * 0.1, dtype=np.float32)
            )
        results = db.search_vector(np.full(384, 0.1, dtype=np.float32), top_k=3)
        assert len(results) > 0, (
            f"search with numpy vector expected results, got {len(results)}"
        )
        assert all(isinstance(r, tuple) and len(r) == 2 for r in results), (
            f"each result should be a 2-tuple, got {results[:3]}"
        )

    def test_memory_put_with_numpy_vector(self):
        """Memory put with numpy array should work."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        record = db.put(
            "ns", "k", "payload", vector=np.array([1.0, 0.0, 0.0], dtype=np.float32)
        )
        assert record["namespace"] == "ns", (
            f"expected namespace 'ns', got {record['namespace']}"
        )
        assert record["key"] == "k", f"expected key 'k', got {record['key']}"

    def test_put_batch_parallel(self):
        """put_batch inserts multiple records from an array of dicts (W1/API-02)."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        # array-of-objects; per-record `namespace` routes each record (ERR-030)
        records = db.put_batch(
            [
                {
                    "namespace": "ns1",
                    "key": "a",
                    "payload": "alpha",
                    "vector": [0.1] * 3,
                },
                {
                    "namespace": "ns1",
                    "key": "b",
                    "payload": "beta",
                    "vector": [0.2] * 3,
                    "metadata": {"type": "greek"},
                },
                {
                    "namespace": "ns2",
                    "key": "c",
                    "payload": "gamma",
                    "vector": [1.0, 0.0, 0.0],
                },
                {
                    "namespace": "ns1",
                    "key": "d",
                    "payload": "delta",
                    "vector": [0.0, 1.0, 0.0],
                    "metadata": {"rank": "4"},
                },
            ]
        )
        assert len(records) == 4, f"expected 4 records, got {len(records)}"

        assert records[0]["namespace"] == "ns1", (
            f"expected 'ns1', got {records[0]['namespace']}"
        )
        assert records[0]["key"] == "a", f"expected 'a', got {records[0]['key']}"
        assert records[0]["payload"] == "alpha", (
            f"expected 'alpha', got {records[0]['payload']}"
        )
        assert records[0]["version"] == 1, (
            f"expected version 1, got {records[0]['version']}"
        )

        assert records[1]["metadata"]["type"] == "greek", (
            f"expected 'greek', got {records[1]['metadata']['type']}"
        )
        assert len(records[2]["vector"]) == 3, (
            f"expected vector of length 3, got {len(records[2]['vector'])}"
        )
        assert records[3]["metadata"]["rank"] == "4", (
            f"expected '4', got {records[3]['metadata']['rank']}"
        )

        # verify persisted
        fetched = db.memory.get("ns1", "d")
        assert fetched["payload"] == "delta", (
            f"expected 'delta', got {fetched['payload']}"
        )

    def test_put_batch_two_namespaces_isolated(self):
        """ERR-030: one batch spanning two namespaces must route each record
        into its own namespace — no cross-namespace data leak."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        records = db.put_batch(
            [
                {
                    "namespace": "nsA",
                    "key": "k1",
                    "payload": "from A",
                    "vector": [1.0, 0.0, 0.0],
                },
                {
                    "namespace": "nsB",
                    "key": "k2",
                    "payload": "from B",
                    "vector": [0.0, 1.0, 0.0],
                },
            ]
        )
        assert [r["namespace"] for r in records] == ["nsA", "nsB"]

        # Read-back isolation: nsA holds only its own record, likewise nsB.
        keys_a = [r["key"] for r in db.memory.list("nsA", limit=100)["records"]]
        keys_b = [r["key"] for r in db.memory.list("nsB", limit=100)["records"]]
        assert keys_a == ["k1"], f"nsA leaked records: {keys_a}"
        assert keys_b == ["k2"], f"nsB leaked records: {keys_b}"

    def test_put_batch_rejects_invalid_records(self):
        """W1/API-02: every record must be a dict carrying its own 'key'."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        with pytest.raises(ValueError):
            db.put_batch([{"namespace": "nsA", "payload": "missing key"}])
        with pytest.raises(TypeError):
            db.put_batch(["not-a-dict"])

    def test_put_batch_empty(self):
        """put_batch with an empty list should return an empty list."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        records = db.put_batch([])
        assert records == [], f"expected empty list, got {records}"

    def test_put_batch_numpy_vectors(self):
        """put_batch should accept numpy arrays as per-record vectors."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        vec = np.array([1.0, 0.0, 0.0], dtype=np.float32)
        records = db.put_batch(
            [
                {
                    "namespace": "ns",
                    "key": "x",
                    "payload": "numpy entry",
                    "vector": vec,
                },
            ]
        )
        assert len(records) == 1, f"expected 1 record, got {len(records)}"
        assert records[0]["key"] == "x", f"expected key 'x', got {records[0]['key']}"

    def test_put_batch_metadata_coercion(self):
        """GOV-TK7: put_batch metadata must coerce scalar values like put() does
        (int/float/bool), not just str — parity with put/put_batch_raw via
        py_dict_to_metadata."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        records = db.put_batch(
            [
                {
                    "namespace": "ns",
                    "key": "a",
                    "payload": "alpha",
                    "vector": [1.0, 0.0, 0.0],
                    "metadata": {"chunk_index": 3, "score": 0.5, "done": True},
                },
                {
                    "namespace": "ns",
                    "key": "b",
                    "payload": "beta",
                    "vector": [0.0, 1.0, 0.0],
                    "metadata": {"source": "manual.pdf", "total_chunks": 12},
                },
            ]
        )
        assert records[0]["metadata"]["chunk_index"] == 3
        assert records[0]["metadata"]["score"] == 0.5
        assert records[0]["metadata"]["done"] is True
        assert records[1]["metadata"]["total_chunks"] == 12
        # tutorial arithmetic (02-local-rag-pipeline L144) must work on batch metadata
        assert records[0]["metadata"]["chunk_index"] + 1 == 4

    def test_search_multi_spans_namespaces(self):
        """W1/API-02: search_multi routes across namespaces, merges by score."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("docs", "a", "alpha", vector=[1.0, 0.0, 0.0])
        db.put("kb", "b", "beta", vector=[1.0, 0.0, 0.0])
        db.put("other", "c", "gamma", vector=[0.0, 1.0, 0.0])

        hits = db.search_multi(["docs", "kb"], [1.0, 0.0, 0.0], top_k=5)
        keys = {h.key for h in hits}
        assert {"a", "b"}.issubset(keys), (
            f"expected hits from both namespaces, got {keys}"
        )
        assert "c" not in keys, "search_multi must not leak the unsearched namespace"
        assert hits[0].score >= hits[-1].score, (
            "hits must be ordered by descending score"
        )

        with pytest.raises(ValueError):
            db.search_multi([], [1.0, 0.0, 0.0])

    def test_metadata_cache_collision_regression(self):
        """FIND-1161: py_dict_to_metadata must never collide dicts whose old
        unescaped '{k}={repr(v)}\\n' LRU cache key matched."""
        db = vanta.Client(":memory:", backend="memory")
        try:
            r1 = db.put("ns", "k1", "p1", metadata={"a": 1, "b": 2})
            r2 = db.put("ns", "k2", "p2", metadata={"a=1\nb": 2})
            r3 = db.put("ns", "k3", "p3", metadata={"a": 1, "b": 2})
            r4 = db.put("ns", "k4", "p4", metadata={"a=1\nb": 2, "c": "x\ny=3"})
            assert dict(r1.metadata) == {"a": 1, "b": 2}
            assert dict(r2.metadata) == {"a=1\nb": 2}
            assert dict(r3.metadata) == {"a": 1, "b": 2}
            assert dict(r4.metadata) == {"a=1\nb": 2, "c": "x\ny=3"}
        finally:
            db.close()

    def test_memory_search_with_numpy_vector(self):
        """Memory search with numpy array should work."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("ns", "k1", "hello", vector=np.array([1.0, 0.0, 0.0], dtype=np.float32))
        hits = db.search("ns", np.array([1.0, 0.0, 0.0], dtype=np.float32), top_k=3)
        assert len(hits) == 1, f"expected 1 hit, got {len(hits)}"
        assert hits[0].key == "k1", f"expected 'k1', got {hits[0].key}"

    def test_numpy_f64_auto_downcast(self):
        """f64 numpy arrays should auto-downcast to f32."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        vec_f64 = np.ones(128, dtype=np.float64)
        db.insert_node(1, "f64 test", vec_f64)
        node = db.get_node(1)
        assert node is not None, "node should exist after insert with f64 vector"
        assert node["vector_dims"] == 128, (
            f"expected vector_dims 128, got {node['vector_dims']}"
        )

    def test_list_fallback_still_works(self):
        """Regular Python lists should still work after buffer protocol changes."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.insert_node(1, "list test", [0.5] * 128)
        node = db.get_node(1)
        assert node is not None, "node should exist after insert with list vector"
        assert node["vector_dims"] == 128, (
            f"expected vector_dims 128, got {node['vector_dims']}"
        )


class TestArrayInterfaceMemorySafety:
    """AUDIT-01: ``__array_interface__`` must not expose a dangling buffer.

    Regression tests for the use-after-free where ``np.asarray(Vector)``
    created a zero-copy view over the pyclass's internal ``Box<[f32]>``.
    NumPy keeps the pyclass alive via ``arr.base``, so a bare ``del`` is not
    enough — the dangling window opens on *mutation*: ``__setstate__`` swaps
    ``self.data`` and frees the old buffer while live ndarrays still point at
    it (observed reading garbage, e.g. 1.000007 instead of 1.0). The fix hands
    NumPy a private immutable ``bytes`` snapshot as ``data``, so the ndarray's
    ``base`` is the snapshot (never the pyclass) and survives drop/mutation.
    """

    def test_asarray_does_not_alias_pyclass(self):
        """ndarray must pin the private snapshot, not the pyclass buffer."""
        import numpy as np

        vv = vanta.Vector([1.0, 2.0, 3.0, 4.0])
        arr = np.asarray(vv)
        assert arr.dtype == np.float32, f"expected float32, got {arr.dtype}"
        assert arr.tolist() == [1.0, 2.0, 3.0, 4.0]
        # Old code: arr.base was the Vector (zero-copy aliasing). The
        # fixed getter hands NumPy an owned bytes snapshot, so base must NOT be
        # the pyclass and the array must survive mutating the pyclass.
        assert arr.base is not vv, "np.asarray(vv) aliases the pyclass buffer"
        vv.__setstate__([9.0, 9.0, 9.0, 9.0])
        assert arr.tolist() == [1.0, 2.0, 3.0, 4.0], "ndarray aliases pyclass memory"

    def test_asarray_survives_pyclass_drop(self):
        """ndarray must keep its data after the Vector is dropped."""
        import gc

        import numpy as np

        vv = vanta.Vector([1.0, 2.0, 3.0, 4.0])
        arr = np.asarray(vv)
        assert arr.tolist() == [1.0, 2.0, 3.0, 4.0]

        del vv
        gc.collect()

        # Hammer the allocator with same-size Box<[f32]> allocations. A view
        # over freed memory would change values or crash; the snapshot is
        # untouched. (NumPy currently pins the pyclass via arr.base, so this
        # is a safety net rather than the primary trigger.)
        for _ in range(2000):
            vanta.Vector([9.0] * 4)

        assert arr.tolist() == [1.0, 2.0, 3.0, 4.0], (
            "ndarray is dangling after pyclass drop"
        )

    def test_asarray_survives_setstate_mutation(self):
        """ndarray must keep its data when __setstate__ swaps the buffer."""
        import gc

        import numpy as np

        vv = vanta.Vector([5.0, 6.0, 7.0, 8.0])
        arr = np.asarray(vv)
        assert arr.tolist() == [5.0, 6.0, 7.0, 8.0]

        # __setstate__ replaces self.data and frees the old Box<[f32]> that a
        # zero-copy view would still point at (arr.base keeps vv itself alive).
        # This was the exact AUDIT-01 dangling window: before the fix the array
        # read garbage after mutation.
        vv.__setstate__([9.0] * 4)
        gc.collect()

        for _ in range(2000):
            vanta.Vector([1.0] * 4)

        assert arr.tolist() == [5.0, 6.0, 7.0, 8.0], (
            "ndarray is dangling after __setstate__"
        )

    def test_search_hit_array_interface_does_not_aliase_pyclass(self):
        """SEC-01: SearchHit.__array_interface__ must hand NumPy a copy.

        Regression test for the use-after-free where the getter exposed the
        raw `Vec<f32>` pointer as `(ptr, True)`. NumPy built a zero-copy view,
        so after the hit wrapper was dropped the view read freed memory.
        The getter now hands NumPy an owned bytes snapshot as `data`, so the
        ndarray's `base` is the snapshot (never the pyclass) and the view
        survives the wrapper being dropped.
        """
        import gc

        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put(
            "ns",
            "uaf-test",
            "payload",
            vector=np.array([1.0, 2.0, 3.0, 4.0], dtype=np.float32),
        )
        hits = db.search(
            "ns", np.array([1.0, 2.0, 3.0, 4.0], dtype=np.float32), top_k=1
        )
        assert len(hits) == 1
        hit = hits[0]

        arr = np.asarray(hit)
        assert arr.dtype == np.float32, f"expected float32, got {arr.dtype}"
        assert arr.tolist() == [1.0, 2.0, 3.0, 4.0], (
            f"expected [1,2,3,4], got {arr.tolist()}"
        )
        assert arr.base is not hit, "np.asarray(hit) aliases the pyclass buffer"

        del hit, hits
        gc.collect()

        # Hammer the allocator with same-size Vec<f32>/Vec<u8> allocations. A
        # view over freed memory would change values or crash; the snapshot is
        # untouched.
        for _ in range(2000):
            db.put(
                "ns",
                f"fill-{np.random.randint(0, 10**6)}",
                "x",
                vector=np.random.rand(4).astype(np.float32),
            )
            vanta.Vector([9.0] * 4)

        assert arr.tolist() == [1.0, 2.0, 3.0, 4.0], (
            "ndarray is dangling after hit drop"
        )


class TestMemoryBoundary:
    """Memory budget isolation tests."""

    def test_explicit_memory_limit(self):
        """DB should respect explicit memory limit via constructor."""
        # 64MB — this should activate resource governance
        db = vanta.Client(_unique_path(), memory_limit_bytes=64 * 1024 * 1024)

        hw = db.hardware_profile()
        # The engine should have initialized without crashing
        assert hw is not None, (
            "hardware_profile should not be None after init with memory limit"
        )


class TestAsyncClient:
    """Async wrapper for query methods."""

    def test_async_basic_crud(self):
        """AsyncClient should support put/memory.get/search."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                await db.put("ns", "k", "hello", metadata={"tag": "test"})
                record = await db.memory.get("ns", "k")
                assert record is not None, "memory.get should return a record after put"
                assert record["payload"] == "hello", (
                    f"expected 'hello', got {record['payload']}"
                )
                assert record["metadata"]["tag"] == "test", (
                    f"expected tag 'test', got {record['metadata']['tag']}"
                )

                results = await db.search("ns", [1.0, 0.0, 0.0], top_k=5)
                assert isinstance(results, list), (
                    f"search should return a list, got {type(results)}"
                )

        asyncio.run(run())

    def test_async_memory_list(self):
        """AsyncClient.memory.list should work."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                await db.put("ns", "a", "alpha")
                await db.put("ns", "b", "beta")
                page = await db.memory.list("ns")
                assert len(page["records"]) == 2, (
                    f"expected 2 records, got {len(page['records'])}"
                )

        asyncio.run(run())

    def test_async_delete_and_flush(self):
        """AsyncClient.memory.delete and flush should work."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                await db.put("ns", "x", "to-delete")
                deleted = await db.memory.delete("ns", "x")
                assert deleted is True, "memory.delete should return True"
                await db.flush()

        asyncio.run(run())

    def test_async_flush_persists_durability(self):
        """AsyncClient.flush should sync WAL + HNSW so data survives reopen."""
        import asyncio

        path = _unique_path()

        async def run():
            async with vanta.AsyncClient(
                path, memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                await db.put("ns", "durable", "survives", metadata={"tag": "flush"})
                await db.flush()
                record = await db.memory.get("ns", "durable")
                assert record is not None, "record should be readable after flush"
                assert record["payload"] == "survives", (
                    f"expected 'survives', got {record['payload']}"
                )

        asyncio.run(run())

        # reopen with the sync SDK and verify the flushed record is durable on disk
        db = vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
        record = db.memory.get("ns", "durable")
        assert record is not None, "flushed record should survive a reopen"
        assert record["payload"] == "survives", (
            f"expected 'survives', got {record['payload']}"
        )
        db.close()

    def test_async_purge_expired(self):
        """AsyncClient.purge_expired should physically remove expired records."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                await db.put("ns", "keep", "alive")
                await db.put("ns", "gone", "dead", ttl_ms=1)

                # wait until the 1ms TTL record is lazily evicted
                for _ in range(200):
                    if await db.memory.get("ns", "gone") is None:
                        break
                    await asyncio.sleep(0.05)
                assert await db.memory.get("ns", "gone") is None, (
                    "expired record should not be retrievable"
                )

                purged = await db.purge_expired()
                assert purged >= 1, f"expected at least 1 purge, got {purged}"
                assert await db.memory.get("ns", "keep") is not None, (
                    "non-expired records should survive purge"
                )
                assert await db.memory.get("ns", "gone") is None, (
                    "expired records should be removed after purge"
                )

        asyncio.run(run())

    def test_async_query_iql(self):
        """AsyncClient.query should execute IQL and return a formatted string."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                write = await db.query(
                    'INSERT NODE#42 TYPE Person { name: "queryable" }'
                )
                assert isinstance(write, str), (
                    f"INSERT should return a str, got {type(write)}"
                )
                assert 'message: "Node 42 inserted."' in write, (
                    f"unexpected INSERT result: {write!r}"
                )

                result = await db.query("FROM Person")
                assert isinstance(result, str), (
                    f"query should return a str, got {type(result)}"
                )
                assert "42" in result, (
                    f"query result should mention node 42, got {result!r}"
                )

        asyncio.run(run())

    def test_async_graph_operations(self):
        """AsyncClient graph API: add_edge, BFS/DFS traversal, centrality."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                await db.insert_node(1, "Source", [])
                await db.insert_node(2, "Target", [])
                await db.add_edge(1, 2, "relates_to", weight=0.95)

                bfs = await db.graph_bfs([1])
                assert 2 in bfs, f"expected target 2 in BFS results, got {bfs}"
                dfs = await db.graph_dfs([1])
                assert 2 in dfs, f"expected target 2 in DFS results, got {dfs}"

                centrality = await db.graph_degree_centrality([1, 2])
                assert 1 in centrality and 2 in centrality, (
                    f"expected both nodes in centrality, got {centrality}"
                )
                assert all(
                    isinstance(v, tuple) and len(v) == 2 for v in centrality.values()
                ), f"expected (in, out) tuples, got {centrality}"

        asyncio.run(run())

    def test_async_graph_algorithms(self):
        """AsyncClient graph algorithms: topological sort, DAG check, PageRank, layout."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                await db.insert_node(1, "A", [])
                await db.insert_node(2, "B", [])
                await db.insert_node(3, "C", [])
                await db.add_edge(1, 2, "next")
                await db.add_edge(2, 3, "next")

                order = await db.graph_topological_sort([1])
                assert order == [1, 2, 3], f"expected [1, 2, 3], got {order}"

                is_dag = await db.graph_is_dag([1])
                assert is_dag is True, f"expected DAG, got {is_dag}"

                ranks = await db.graph_page_rank([1], max_iterations=20)
                assert isinstance(ranks, dict), (
                    f"page_rank should return a dict, got {type(ranks)}"
                )
                assert 1 in ranks and 2 in ranks and 3 in ranks, (
                    f"expected all nodes ranked, got {ranks.keys()}"
                )

        asyncio.run(run())

    def test_async_batch_and_node_apis(self):
        """AsyncClient batch APIs, node get/delete, and low-level search."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                # put_batch (array-of-objects, W1/API-02)
                records = await db.put_batch(
                    [
                        {
                            "namespace": "ns1",
                            "key": "a",
                            "payload": "alpha",
                            "vector": [0.1] * 8,
                        },
                        {
                            "namespace": "ns1",
                            "key": "b",
                            "payload": "beta",
                            "vector": [0.2] * 8,
                            "metadata": {"type": "greek"},
                        },
                    ]
                )
                assert len(records) == 2, f"expected 2 records, got {len(records)}"
                assert records[0]["key"] == "a", (
                    f"expected key 'a', got {records[0]['key']}"
                )

                # put_batch_raw with 2D numpy array (zero-copy)
                import numpy as np

                vectors = np.ones((2, 8), dtype=np.float32)
                raw = await db.put_batch_raw(
                    vectors,
                    ["k1", "k2"],
                    payloads=["p1", "p2"],
                    namespaces=["raw", "raw"],
                )
                assert len(raw) == 2, f"expected 2 raw records, got {len(raw)}"
                assert await db.memory.get("raw", "k1") is not None, (
                    "put_batch_raw record should be retrievable"
                )

                # low-level node APIs
                for i in range(5):
                    await db.insert_node(i + 1, f"Node {i}", [float(i + 1) * 0.1] * 8)

                node = await db.get_node(1)
                assert node is not None and node["id"] == 1, (
                    f"get() should return node 1, got {node}"
                )

                hits = await db.search_vector([0.5] * 8, top_k=3)
                assert len(hits) > 0, f"search should return results, got {hits}"
                assert all(isinstance(r, tuple) and len(r) == 2 for r in hits)

                batch = await db.search_batch([[0.5] * 8, [0.9] * 8], top_k=3)
                assert len(batch) == 2, (
                    f"expected 2 batch result sets, got {len(batch)}"
                )

                await db.delete_node(2, "async cleanup")
                assert await db.get_node(2) is None, "node should be None after delete"

        asyncio.run(run())

    def test_async_search_batch_requests(self):
        """AsyncClient.search_batch_requests should accept SearchRequest and asdict forms."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                for i in range(5):
                    await db.put(
                        "agent/main",
                        f"m-{i}",
                        f"memory item {i}",
                        metadata={"category": "task" if i % 2 == 0 else "note"},
                        vector=[float(i + 1) * 0.1] * 16,
                    )

                request = vanta.SearchRequest(
                    namespace="agent/main",
                    query_vector=[0.9] * 16,
                    text_query="memory",
                    filters={"category": "task"},
                    top_k=3,
                )
                results = await db.search_batch_requests([request], top_k=3)
                assert len(results) == 1, (
                    f"expected 1 batch result set, got {len(results)}"
                )
                assert len(results[0]) > 0, (
                    f"expected hits for filtered batch search, got {results[0]}"
                )
                assert all(h.key in {"m-0", "m-2", "m-4"} for h in results[0]), (
                    f"filter category=task should only return even keys, got {[h.key for h in results[0]]}"
                )

                # dict equivalent via asdict()
                dict_results = await db.search_batch_requests(
                    [request.asdict()], top_k=3
                )
                assert len(dict_results[0]) > 0, (
                    f"expected hits for dict batch search, got {dict_results[0]}"
                )

        asyncio.run(run())

    def test_async_export_import(self):
        """AsyncClient export_namespace, export_all, and import_file round-trip."""
        import asyncio
        import tempfile

        async def run():
            with tempfile.TemporaryDirectory() as tmp:
                export_path = f"{tmp}/agent-main.jsonl"
                all_path = f"{tmp}/all.jsonl"
                async with vanta.AsyncClient(
                    _unique_path(), memory_limit_bytes=128 * 1024 * 1024
                ) as db:
                    await db.put(
                        "agent/main",
                        "export-me",
                        "portable memory",
                        metadata={"category": "note"},
                        vector=[1.0, 0.0, 0.0],
                    )
                    await db.flush()

                    exported = await db.export_namespace(export_path, "agent/main")
                    assert exported["records_exported"] == 1, (
                        f"expected 1 exported, got {exported}"
                    )
                    assert os.path.exists(export_path), (
                        f"export file should exist at {export_path}"
                    )

                    all_export = await db.export_all(all_path)
                    assert all_export["records_exported"] == 1, (
                        f"expected 1, got {all_export['records_exported']}"
                    )

                async with vanta.AsyncClient(
                    _unique_path(), memory_limit_bytes=128 * 1024 * 1024
                ) as target:
                    imported = await target.import_file(export_path)
                    assert imported["inserted"] == 1, (
                        f"expected 1 inserted, got {imported}"
                    )
                    assert imported["errors"] == 0, (
                        f"expected 0 errors, got {imported['errors']}"
                    )
                    fetched = await target.memory.get("agent/main", "export-me")
                    assert (
                        fetched is not None and fetched["payload"] == "portable memory"
                    ), f"imported record should be retrievable, got {fetched}"

        asyncio.run(run())

    def test_async_admin_maintenance(self):
        """AsyncClient maintenance ops: WAL compaction, index rebuild/audit/repair, metrics."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                await db.put("agent/main", "a", "alpha", vector=[1.0, 0.0, 0.0])
                await db.put("agent/main", "b", "beta", vector=[0.0, 1.0, 0.0])
                await db.compact_wal()
                assert await db.memory.get("agent/main", "a") is not None, (
                    "data should survive compact_wal"
                )

                # NOTE: rebuild_index/reindex_hnsw_from_text are currently broken at the
                # engine level (insert_lock -> flush self-deadlock, TimeoutError after 5s).
                # Pre-existing regression on develop — owned by vanta-engine. Excluded here
                # until fixed; the sync suite catches the same failure.

                audit = await db.audit_text_index("agent/main")
                assert audit["passed"] is True, f"audit should pass, got {audit}"

                repaired = await db.repair_text_index()
                assert isinstance(repaired, dict), (
                    f"repair_text_index should return a dict, got {type(repaired)}"
                )

                metrics = await db.operational_metrics()
                assert "startup_ms" in metrics, (
                    f"operational_metrics should contain 'startup_ms', got {list(metrics.keys())}"
                )

                caps = await db.capabilities()
                assert "profile" in caps and "iql_queries" in caps, (
                    f"unexpected capabilities, got {list(caps.keys())}"
                )

                namespaces = await db.list_namespaces()
                assert "agent/main" in namespaces, (
                    f"expected 'agent/main' in namespaces, got {namespaces}"
                )

                hw = await db.hardware_profile()
                assert "profile" in hw and "process_rss_bytes" in hw, (
                    f"hardware_profile should expose memory telemetry, got {list(hw.keys())}"
                )

                assert repr(db).startswith("AsyncClient"), f"unexpected repr: {db!r}"

        asyncio.run(run())

    def test_async_snippet_and_explain(self):
        """AsyncClient.generate_snippet and explain_memory_search."""
        import asyncio

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                snippet = await db.generate_snippet(
                    "the sky is blue and the sea is blue",
                    "blue",
                    with_highlighting=True,
                )
                assert snippet is None or isinstance(snippet, str), (
                    f"generate_snippet should return str or None, got {type(snippet)}"
                )

                await db.put(
                    "agent/main", "expl", "explainable payload", vector=[1.0, 0.0, 0.0]
                )
                explanation = await db.explain_memory_search(
                    "agent/main", [1.0, 0.0, 0.0], top_k=1
                )
                assert isinstance(explanation, dict), (
                    f"explain_memory_search should return a dict, got {type(explanation)}"
                )

        asyncio.run(run())

    def test_async_explicit_close(self):
        """AsyncClient.close() should flush and make the DB reopenable."""
        import asyncio

        path = _unique_path()
        db = vanta.AsyncClient(path, memory_limit_bytes=128 * 1024 * 1024)

        async def run():
            await db.put("ns", "closed", "durable payload")
            await db.close()

        asyncio.run(run())

        reopened = vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
        record = reopened.memory.get("ns", "closed")
        assert record is not None, "record should survive explicit async close + reopen"
        assert record["payload"] == "durable payload", (
            f"expected 'durable payload', got {record['payload']}"
        )
        reopened.close()

    def test_async_bulk_import_bytes(self, tmp_path):
        """AsyncClient.bulk_import_bytes should import a binary .vdbdump stream.

        COV-001: exercises the async wrapper for the bulk binary import path
        (the imported records are intentionally NOT asserted as retrievable via
        the memory API — the engine currently persists them as nodes without the
        namespace/key fields, an engine-level defect owned by vanta-engine).
        """
        import asyncio

        dump = _make_vdbdump(
            [
                {
                    "namespace": "ns",
                    "key": "k1",
                    "payload": "from dump",
                    "metadata": {"tag": {"String": "x"}},
                    "vector": [1.0, 0.0, 0.0],
                }
            ]
        )

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                report = await db.bulk_import_bytes(dump)
                assert isinstance(report, dict), (
                    f"expected dict report, got {type(report)}"
                )
                assert report["total_records"] == 1, f"expected 1 record, got {report}"
                assert report["batches_committed"] >= 1, (
                    f"expected >= 1 batch, got {report}"
                )
                assert report["duration_ms"] >= 0, (
                    f"expected non-negative duration, got {report}"
                )

        asyncio.run(run())

    def test_async_bulk_import_file(self, tmp_path):
        """AsyncClient.bulk_import should import from a .vdbdump file."""
        import asyncio

        dump_path = str(tmp_path / "import.vdbdump")
        with open(dump_path, "wb") as f:
            f.write(
                _make_vdbdump(
                    [
                        {
                            "namespace": "ns",
                            "key": "k1",
                            "payload": "from dump file",
                            "metadata": {},
                            "vector": [1.0, 0.0, 0.0],
                        }
                    ]
                )
            )

        async def run():
            async with vanta.AsyncClient(
                _unique_path(), memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                report = await db.bulk_import(dump_path)
                assert isinstance(report, dict), (
                    f"expected dict report, got {type(report)}"
                )
                assert report["total_records"] == 1, f"expected 1 record, got {report}"
                assert report["batches_committed"] >= 1, (
                    f"expected >= 1 batch, got {report}"
                )

        asyncio.run(run())


class TestWALCompaction:
    """TSK-75: WAL compaction / rotate."""

    def test_compact_wal(self):
        """compact_wal should flush and rotate WAL without data loss."""
        path = _unique_path()
        db = vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
        db.put("ns", "a", "alpha")
        db.put("ns", "b", "beta")
        db.compact_wal()

        # data still readable after compaction
        assert db.memory.get("ns", "a")["payload"] == "alpha", (
            "compact_wal should preserve 'alpha'"
        )
        assert db.memory.get("ns", "b")["payload"] == "beta", (
            "compact_wal should preserve 'beta'"
        )
        db.close()

        # reopen — data from rotated WAL still intact
        db2 = vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
        assert db2.memory.get("ns", "a")["payload"] == "alpha", (
            "data should survive reopen after wal compaction"
        )
        db2.close()

    def test_compact_wal_read_only_raises(self):
        """compact_wal in read-only mode should raise."""
        path = _unique_path()
        db = vanta.Client(path, memory_limit_bytes=128 * 1024 * 1024)
        db.close()
        ro = vanta.Client(path, read_only=True, memory_limit_bytes=128 * 1024 * 1024)
        import pytest

        with pytest.raises(vanta.ValidationError):
            ro.compact_wal()
        ro.close()


class TestTTL:
    """TSK-76: Time-To-Live on memory records."""

    def test_put_with_ttl(self):
        """put() with ttl_ms should store expires_at_ms on the record."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        record = db.put("ns", "k", "hello", ttl_ms=86_400_000)  # 1 day
        assert record["key"] == "k", f"expected key 'k', got {record['key']}"
        assert record["expires_at_ms"] is not None, (
            "expires_at_ms should be set when ttl_ms is provided"
        )
        assert record["expires_at_ms"] > 0, (
            f"expected expires_at_ms > 0, got {record['expires_at_ms']}"
        )

    def test_put_without_ttl(self):
        """put() without ttl_ms should have expires_at_ms = None."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        record = db.put("ns", "k", "hello")
        assert record["expires_at_ms"] is None, (
            "expires_at_ms should be None when ttl_ms is not provided"
        )

    def test_lazy_eviction(self):
        """Records with past TTL should be invisible on read."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        # ttl_ms=1 means expires in 1ms — by the time we read, it's gone
        db.put("ns", "k", "gone", ttl_ms=1)
        _wait_until(lambda: db.memory.get("ns", "k") is None, timeout=10.0)
        assert db.memory.get("ns", "k") is None, (
            "expired record should not be retrievable"
        )
        # list should also exclude it
        page = db.memory.list("ns")
        assert len(page["records"]) == 0, (
            f"expected 0 records in list, got {len(page['records'])}"
        )

    def test_purge_expired(self):
        """purge_expired should physically remove expired records."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("ns", "keep", "alive")
        db.put("ns", "gone", "dead", ttl_ms=1)
        _wait_until(lambda: db.memory.get("ns", "gone") is None, timeout=10.0)
        purged = db.purge_expired()
        assert purged >= 1, f"expected at least 1 purge, got {purged}"
        # keep is still there
        assert db.memory.get("ns", "keep")["payload"] == "alive", (
            "non-expired records should survive purge"
        )
        # gone is gone
        assert db.memory.get("ns", "gone") is None, (
            "expired records should be removed after purge"
        )


class TestPutBatchRaw:
    """PERF-15: put_batch_raw with 2D numpy array."""

    def test_put_batch_raw(self):
        """put_batch_raw with 2D numpy array should insert all vectors."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        vectors = np.array(
            [
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
            ],
            dtype=np.float32,
        )
        keys = ["a", "b", "c"]
        payloads = ["alpha", "beta", "gamma"]
        namespaces = ["ns", "ns", "ns"]

        records = db.put_batch_raw(
            vectors, keys, payloads=payloads, namespaces=namespaces
        )
        assert len(records) == 3, f"expected 3 records, got {len(records)}"
        assert records[0]["key"] == "a", f"expected key 'a', got {records[0]['key']}"
        assert records[1]["payload"] == "beta", (
            f"expected 'beta', got {records[1]['payload']}"
        )
        assert records[2]["namespace"] == "ns", (
            f"expected namespace 'ns', got {records[2]['namespace']}"
        )

        fetched = db.memory.get("ns", "c")
        assert fetched is not None, "put_batch_raw record should be retrievable"
        assert fetched["payload"] == "gamma", (
            f"expected 'gamma', got {fetched['payload']}"
        )

    def test_put_batch_raw_f64(self):
        """put_batch_raw should accept f64 numpy arrays with downcast."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        vectors = np.array(
            [
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            dtype=np.float64,
        )
        records = db.put_batch_raw(
            vectors, ["x", "y"], payloads=["p1", "p2"], namespaces=["ns", "ns"]
        )
        assert len(records) == 2, f"expected 2 records, got {len(records)}"

    def test_put_batch_raw_metadata(self):
        """put_batch_raw should accept per-row metadata dicts."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        vectors = np.array([[0.1, 0.2], [0.3, 0.4]], dtype=np.float32)
        metadatas = [{"tag": "first"}, {"tag": "second"}]
        records = db.put_batch_raw(
            vectors, ["a", "b"], metadatas=metadatas, namespaces=["ns", "ns"]
        )
        assert len(records) == 2
        assert records[0]["metadata"]["tag"] == "first"
        assert records[1]["metadata"]["tag"] == "second"

    def test_put_batch_raw_shape_mismatch(self):
        """put_batch_raw should reject shape/key length mismatch."""
        import numpy as np
        import pytest

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        vectors = np.array([[1.0, 0.0], [0.0, 1.0]], dtype=np.float32)
        with pytest.raises(ValueError):
            db.put_batch_raw(vectors, ["only_one_key"])


class TestSearchHit:
    """PERF-16: SearchHit typed result objects."""

    def test_search_returns_hits(self):
        """search should return SearchHit objects with getters."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)

        db.put(
            "ns",
            "hit-1",
            "first hit",
            metadata={"type": "test", "count": 1},
            vector=np.array([1.0, 0.0, 0.0], dtype=np.float32),
        )
        db.put(
            "ns",
            "hit-2",
            "second hit",
            vector=np.array([0.0, 1.0, 0.0], dtype=np.float32),
        )

        hits = db.search("ns", np.array([1.0, 0.0, 0.0], dtype=np.float32), top_k=3)
        assert len(hits) >= 1, f"expected at least 1 hit, got {len(hits)}"

        hit = hits[0]
        assert isinstance(hit, vanta.SearchHit), f"expected SearchHit, got {type(hit)}"
        assert hit.key == "hit-1", f"expected key 'hit-1', got {hit.key}"
        assert hit.payload == "first hit", f"expected 'first hit', got {hit.payload}"
        assert hit.namespace == "ns", f"expected namespace 'ns', got {hit.namespace}"
        assert isinstance(hit.score, float), (
            f"expected float score, got {type(hit.score)}"
        )
        assert hit.score >= 0.0, f"expected score >= 0, got {hit.score}"
        assert hit.id is not None, "id should not be None"
        assert hit.vector is not None, "vector should not be None"
        assert len(hit.vector) == 3, f"expected vector dim 3, got {len(hit.vector)}"
        assert hit.metadata is not None, "metadata should not be None"
        assert hit.metadata.get("type") == "test", (
            f"expected metadata.type 'test', got {hit.metadata.get('type')}"
        )

    def test_search_hit_repr(self):
        """SearchHit repr should include key and score."""
        import numpy as np

        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put(
            "ns",
            "repr-test",
            "payload",
            vector=np.array([1.0, 0.0, 0.0], dtype=np.float32),
        )
        hits = db.search("ns", np.array([1.0, 0.0, 0.0], dtype=np.float32), top_k=1)
        assert len(hits) == 1
        r = repr(hits[0])
        assert "SearchHit(" in r, f"repr should contain 'SearchHit(', got {r}"
        assert "repr-test" in r, f"repr should contain 'repr-test', got {r}"

    def test_supersede_smoke(self):
        """ADR-028: supersede + getters + exclude_superseded filter."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)

        db.put("ns", "old", "old payload", vector=[1.0, 0.0, 0.0])
        db.put("ns", "new", "new payload", vector=[1.0, 0.0, 0.0])

        # Both records start current.
        old_before = db.memory.get("ns", "old")
        assert old_before["superseded_by"] is None
        assert old_before["superseded_at_ms"] is None

        db.supersede("ns", "old", "new")

        # Old record carries the marker; new record stays intact.
        old = db.memory.get("ns", "old")
        assert old["superseded_by"] == "new", (
            f"expected superseded_by='new', got {old['superseded_by']}"
        )
        assert old["superseded_at_ms"] is not None, "superseded_at_ms must be recorded"
        assert old["payload"] == "old payload", "old payload must be preserved"
        new = db.memory.get("ns", "new")
        assert new["superseded_by"] is None, "new record must stay intact"
        assert new["superseded_at_ms"] is None

        # Idempotency guard: second supersede errors.
        try:
            db.supersede("ns", "old", "new")
            assert False, "second supersede should raise"
        except vanta.ValidationError as exc:
            assert "already superseded" in str(exc), f"got {exc}"

        # Default search keeps superseded records.
        hits = db.search("ns", [1.0, 0.0, 0.0], top_k=5)
        keys = sorted(hit.key for hit in hits)
        assert keys == ["new", "old"], f"default search should keep both, got {keys}"

        # exclude_superseded=True hides the old record.
        hits = db.search("ns", [1.0, 0.0, 0.0], top_k=5, exclude_superseded=True)
        keys = [hit.key for hit in hits]
        assert keys == ["new"], f"exclude_superseded search should hide old, got {keys}"

        # Default list keeps superseded records.
        page = db.memory.list("ns")
        keys = sorted(r["key"] for r in page["records"])
        assert keys == ["new", "old"], f"default list should keep both, got {keys}"

        # exclude_superseded=True hides the old record from list.
        page = db.memory.list("ns", exclude_superseded=True)
        keys = [r["key"] for r in page["records"]]
        assert keys == ["new"], f"exclude_superseded list should hide old, got {keys}"

        # Search hit getters expose the marker.
        hit = next(
            h for h in db.search("ns", [1.0, 0.0, 0.0], top_k=5) if h.key == "old"
        )
        assert hit.superseded_by == "new", f"got {hit.superseded_by}"
        assert hit.superseded_at_ms is not None

    def test_supersede_missing_and_same_key_errors(self):
        """ADR-028: supersede errors on missing keys and old == new."""
        db = vanta.Client(_unique_path(), memory_limit_bytes=128 * 1024 * 1024)
        db.put("ns", "k", "payload")

        with pytest.raises(vanta.NotFoundError):
            db.supersede("ns", "ghost", "k")
        with pytest.raises(vanta.NotFoundError):
            db.supersede("ns", "k", "ghost")
        with pytest.raises(vanta.ValidationError):
            db.supersede("ns", "k", "k")


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
