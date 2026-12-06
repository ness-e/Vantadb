"""FIND-325: the Python SDK's embedding surface.

Design contract (shared with the MCP ``embed_texts`` tool, EMB-13):

* envelope ``{embeddings, model, dim, dimensions, count, fallback, warning?}``;
* a degraded provider is announced (``fallback: true`` + ``warning``), never silent;
* deterministic dummy vectors are NEVER served (FIND-681) — a build without an
  embedding provider raises ``UnsupportedError`` with the remedy, and strict
  mode (``VANTADB_STRICT_EMBEDDINGS``, default true — FIND-692) turns a
  degraded provider into an error.

Default-wheel tests (no ``embed-local``/``remote-inference`` compiled) assert
the fail-closed half; the provider half is exercised when the suite is run
against a build that enables either feature.
"""

from __future__ import annotations

import pytest
from vantadb_py import Client, UnsupportedError, ValidationError


@pytest.fixture()
def db():
    return Client(":memory:", backend="memory")


def test_embed_texts_requires_a_non_empty_batch(db):
    with pytest.raises(ValidationError):
        db.embed_texts([])


def test_embed_texts_rejects_empty_text(db):
    with pytest.raises(ValidationError):
        db.embed_texts(["hola", ""])


def test_embed_texts_rejects_oversized_batch(db):
    with pytest.raises(ValidationError):
        db.embed_texts(["x"] * 129)


def test_embed_texts_fails_closed_without_provider(db):
    """No provider compiled => loud error with remedy, never dummy vectors."""
    with pytest.raises(UnsupportedError) as excinfo:
        db.embed_texts(["hola"])
    message = str(excinfo.value)
    assert "embedding provider" in message
    assert "embed-local" in message or "remote-inference" in message


def test_embedding_health_exposes_the_visible_fallback_probe(db):
    health = db.embedding_health()
    assert isinstance(health["provider"], str) and health["provider"]
    # A build without `embed-local` reports the probe as not applicable.
    assert health["fallback"] is None
    assert health["status"] in {"NotApplicable", "Ready", "StrictUnavailable"}
    assert isinstance(health["ready"], bool)
    assert health["ready"] == (health["status"] == "Ready")
