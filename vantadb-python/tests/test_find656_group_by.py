"""FIND-656: ``group_by`` on the Python binding (WIRE-08).

Guards the sync surface end-to-end: the dict is parsed into the core
``GroupByConfig``, applied after ranking (search / search_multi / batch), and
forwarded into the GraphRAG seed search. The semantic validation stays in the
core (``SEARCH_OPTIONS_INVALID``); the binding only validates shape/types.
"""

from __future__ import annotations

import pytest
from vantadb_py import Client


@pytest.fixture()
def db():
    client = Client(":memory:", backend="memory")
    for key, session in [("a1", "A"), ("a2", "A"), ("b1", "B")]:
        client.put("ns", key, f"alpha {key}", metadata={"session_id": session})
    yield client
    client.close()


def _sessions(hits):
    return [h.metadata["session_id"] for h in hits]


def test_search_group_by_limits_hits_per_session(db):
    assert len(db.search("ns", text_query="alpha", top_k=10)) == 3

    grouped = db.search(
        "ns",
        text_query="alpha",
        top_k=10,
        group_by={"field": "session_id", "group_size": 1},
    )
    assert len(grouped) == 2
    assert set(_sessions(grouped)) == {"A", "B"}


def test_search_group_by_group_size_two(db):
    hits = db.search(
        "ns",
        text_query="alpha",
        top_k=10,
        group_by={"field": "session_id", "group_size": 2},
    )
    assert len(hits) == 3
    assert _sessions(hits).count("A") == 2


def test_search_multi_forwards_group_by(db):
    hits = db.search_multi(
        ["ns"],
        [0.1, 0.2],
        text_query="alpha",
        top_k=10,
        group_by={"field": "session_id", "group_size": 1},
    )
    assert len(hits) == 2


def test_batch_request_parser_accepts_group_by(db):
    pages = db.search_batch_requests(
        [
            {
                "namespace": "ns",
                "text_query": "alpha",
                "top_k": 10,
                "group_by": {"field": "session_id", "group_size": 1},
            }
        ],
        top_k=10,
    )
    assert len(pages) == 1
    assert len(pages[0]) == 2


def test_search_request_dataclass_carries_group_by(db):
    from vantadb_py import SearchRequest

    req = SearchRequest(
        "ns",
        text_query="alpha",
        top_k=10,
        group_by={"field": "session_id", "group_size": 1},
    )
    assert req.asdict()["group_by"] == {"field": "session_id", "group_size": 1}
    pages = db.search_batch_requests([req], top_k=10)
    assert len(pages[0]) == 2


def test_group_by_unknown_key_raises(db):
    with pytest.raises(ValueError, match="Unknown group_by key"):
        db.search("ns", text_query="alpha", group_by={"fld": "x"})


def test_group_by_semantic_validation_stays_in_core(db):
    with pytest.raises(Exception, match="SEARCH_OPTIONS_INVALID"):
        db.search("ns", text_query="alpha", group_by={"field": ""})
    with pytest.raises(Exception, match="SEARCH_OPTIONS_INVALID"):
        db.search(
            "ns", text_query="alpha", group_by={"field": "session_id", "group_size": 0}
        )


def test_graphrag_search_group_by_reaches_seeds(db):
    plain = db.graphrag_search("ns", query="alpha")
    grouped = db.graphrag_search(
        "ns", query="alpha", group_by={"field": "session_id", "group_size": 1}
    )
    assert plain["stats"]["seeds_found"] == 3
    assert grouped["stats"]["seeds_found"] == 2


def test_graphrag_search_seed_k_and_retrieval_top_k(db):
    result = db.graphrag_search("ns", query="alpha", seed_k=2, retrieval_top_k=2)
    assert result["stats"]["seeds_found"] <= 2
    assert len(result["nodes"]) <= 2
