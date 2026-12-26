"""AsyncClient smoke test (COV-001).

Exercises the async wrapper paths the coverage plan flagged as under-exercised:
``flush``, ``purge_expired``, ``query`` (IQL), the graph_* traversal/algorithms
(``add_edge``, ``graph_bfs``, ``graph_dfs``, ``graph_topological_sort``,
``graph_is_dag``, ``graph_page_rank``, ``graph_degree_centrality``), ``put``,
``delete`` (node-level), ``memory.delete``, and ``export_*`` (``export_namespace`` /
``export_all``).

Additive only — it does NOT modify the public ``AsyncClient`` API.
"""

import asyncio
import os
import shutil
import tempfile

import vantadb_py as vanta


def _tmp_db():
    return tempfile.mkdtemp(prefix="cov001_")


def _rm(path):
    shutil.rmtree(path, ignore_errors=True)


def test_async_smoke_crud_flush_purge():
    """put/memory.get/search, flush, ttl purge, and memory.delete."""
    path = _tmp_db()
    try:

        async def run():
            async with vanta.AsyncClient(
                path, memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                await db.put("ns", "k", "hello", metadata={"tag": "smoke"})
                rec = await db.memory.get("ns", "k")
                assert rec is not None, "memory.get should return the put record"
                assert rec["payload"] == "hello", (
                    f"expected 'hello', got {rec['payload']}"
                )

                hits = await db.search("ns", [1.0, 0.0, 0.0], top_k=5)
                assert isinstance(hits, list), "search should return a list"

                await db.flush()

                await db.put("ns", "exp", "gone", ttl_ms=1)
                for _ in range(80):
                    if await db.memory.get("ns", "exp") is None:
                        break
                    await asyncio.sleep(0.02)
                purged = await db.purge_expired()
                assert purged >= 1, f"expected >=1 purged, got {purged}"

                deleted = await db.memory.delete("ns", "k")
                assert deleted is True, "memory.delete should return True"

        asyncio.run(run())
    finally:
        _rm(path)


def test_async_smoke_query_graph():
    """query (IQL), graph traversal/algorithms, and low-level delete by id."""
    path = _tmp_db()
    try:

        async def run():
            async with vanta.AsyncClient(
                path, memory_limit_bytes=128 * 1024 * 1024
            ) as db:
                write = await db.query('INSERT NODE#7 TYPE Person { name: "smoke" }')
                assert isinstance(write, str), "INSERT should return a str"

                result = await db.query("FROM Person")
                assert isinstance(result, str) and "7" in result, (
                    f"query result should mention node 7, got {result!r}"
                )

                await db.insert_node(1, "A", [])
                await db.insert_node(2, "B", [])
                await db.add_edge(1, 2, "next", weight=0.5)

                bfs = await db.graph_bfs([1])
                assert 2 in bfs, f"expected target 2 in BFS, got {bfs}"
                dfs = await db.graph_dfs([1])
                assert 2 in dfs, f"expected target 2 in DFS, got {dfs}"

                order = await db.graph_topological_sort([1])
                assert isinstance(order, list) and set(order) == {1, 2}, (
                    f"expected topo order over {{1,2}}, got {order}"
                )

                assert await db.graph_is_dag([1]) is True, "expected DAG"

                ranks = await db.graph_page_rank([1], max_iterations=20)
                assert 1 in ranks and 2 in ranks, (
                    f"expected ranks for 1,2, got {ranks.keys()}"
                )

                cent = await db.graph_degree_centrality([1, 2])
                assert 1 in cent and 2 in cent, (
                    f"expected centrality for 1,2, got {cent}"
                )

                await db.delete_node(1, "smoke cleanup")
                assert await db.get_node(1) is None, (
                    "node 1 should be None after delete"
                )

        asyncio.run(run())
    finally:
        _rm(path)


def test_async_smoke_export():
    """export_namespace and export_all round-trip to disk."""
    path = _tmp_db()
    try:
        with tempfile.TemporaryDirectory() as tmp:

            async def run():
                async with vanta.AsyncClient(
                    path, memory_limit_bytes=128 * 1024 * 1024
                ) as db:
                    await db.put(
                        "agent/main",
                        "exp",
                        "portable",
                        metadata={"c": "note"},
                        vector=[1.0, 0.0, 0.0],
                    )
                    await db.flush()

                    ns_path = os.path.join(tmp, "ns.jsonl")
                    all_path = os.path.join(tmp, "all.jsonl")

                    exp = await db.export_namespace(ns_path, "agent/main")
                    assert exp["records_exported"] == 1, (
                        f"expected 1 exported, got {exp}"
                    )
                    assert os.path.exists(ns_path), f"export file missing: {ns_path}"

                    all_e = await db.export_all(all_path)
                    assert all_e["records_exported"] == 1, (
                        f"expected 1, got {all_e['records_exported']}"
                    )

            asyncio.run(run())
    finally:
        _rm(path)


def test_async_smoke_find1161_parity_methods():
    """Exercise the 8 AsyncClient methods added for Client parity (FIND-1161)."""
    path = _tmp_db()
    try:
        with tempfile.TemporaryDirectory() as tmp:
            sample = os.path.join(tmp, "sample.py")
            with open(sample, "w", encoding="utf-8") as fh:
                fh.write("def hello():\n    return 1\n")

            async def run():
                assert vanta.AsyncClient.memory_node_id("ns", "k") == (
                    vanta.memory_node_id("ns", "k")
                )
                async with vanta.AsyncClient(
                    path, memory_limit_bytes=128 * 1024 * 1024
                ) as db:
                    ast_json = await db.parse("FROM Person p WHERE n == 1")
                    assert "Query" in ast_json

                    await db.put("ns", "gone", "temp", vector=[1.0, 0.0, 0.0])
                    forgot = await db.forget("ns", "gone", mode="soft")
                    assert forgot["forgotten_count"] == 1

                    health = await db.embedding_health()
                    assert isinstance(health, dict) and "status" in health

                    recovered = await db.recover_archived_nodes("42")
                    assert isinstance(recovered, list)

                    export_path = os.path.join(tmp, "all.jsonl")
                    await db.export_all(export_path)
                    verification = await db.verify_export_integrity(export_path)
                    assert verification["status"] == "ok"

                    indexed = await db.code_index("code", tmp, max_files=10)
                    assert indexed["indexed_files"] >= 1

                    try:
                        await db.embed_texts([])
                    except vanta.ValidationError:
                        pass
                    else:
                        raise AssertionError(
                            "embed_texts([]) must raise ValidationError"
                        )

            asyncio.run(run())
    finally:
        _rm(path)
