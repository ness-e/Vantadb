---
title: "Getting Started with VantaDB"
kind: howto
status: active
description: "Quick start guide for embedding VantaDB as the local-first cognitive memory engine for AI agents"
tags: [getting-started, python, quickstart, memory]
---

# Getting Started with VantaDB

VantaDB is the embedded, local-first cognitive memory engine for AI agents ("SQLite for agents"). It provides durable, crash-safe storage via Write-Ahead Logging (WAL), native hybrid search (BM25 + HNSW + RRF), and a multi-tiered memory lifecycle (`vanta-memory` L0→L3) with unified forgetting semantics.

This guide walks you through installing VantaDB, storing memories, searching across semantic and lexical indices, and managing memory retention.

---

## 1. Installation

Install the native Python bindings via pip:

```bash
pip install vantadb-py
```

For Rust projects, add `vantadb` to your `Cargo.toml`:

```toml
[dependencies]
vantadb = "0.10.0"
```

---

## 2. Basic Setup and Memory Operations

Initialize an embedded instance and start storing agent memories:

```python
import vantadb

# Open a persistent local database
client = vantadb.Client("./agent_memory.vanta")

# Store a memory record with payload, optional vector, and structured metadata
client.memory.put(
    namespace="agent/main",
    key="pref_user_theme",
    payload="User prefers dark monochrome editor themes and concise responses",
    metadata={
        "category": "preferences",
        "scope": "session_global",
        "confidence": 0.95,
    },
)

# A second record so certified deletion below has a real target
client.memory.put(
    namespace="agent/main",
    key="secret_api_token",
    payload="tok-123",
    metadata={"category": "secret"},
)
```

---

## 3. Hybrid Search & Recall

Query memories using hybrid search fusing semantic similarity (HNSW) and full-text keyword matches (BM25) via Reciprocal Rank Fusion (RRF). The example below runs the text-only (BM25) form; pass `query_vector=` to fuse in vector similarity:

```python
# Search across stored memories
results = client.search(
    namespace="agent/main",
    text_query="dark monochrome theme",
    top_k=5,
)

for hit in results:
    print(f"[{hit.score:.3f}] {hit.key}: {hit.payload}")
```

---

## 4. Unified Memory Forgetting (`forget`)

VantaDB supports three distinct lifecycle forgetting modes via the unified `forget()` API:

- **Soft**: Marks the record invalid by setting `invalid_at_ms` (and bumping its version); the record and its history remain stored for audit trails. Soft-forgotten records remain visible to `search()` by default; pass `exclude_superseded=True` to hide them from search and list results.
- **Hard**: Removes the record from disk and unlinks it immediately from HNSW and BM25 indices.
- **Certified**: Performs physical zeroization and generates a cryptographically verifiable deletion receipt (`PurgeCertificate`).

```python
# Soft deletion (marks the record invalid)
client.memory.forget("agent/main", "pref_user_theme", mode="soft")

# Certified deletion with cryptographic receipt
receipt = client.memory.forget("agent/main", "secret_api_token", mode="certified")
print(f"Purge certificate: {receipt['certificates']}")
```

---

## 5. Next Steps

- Explore [Architecture](../concepts/architecture.md) for engine internals.
- Connect your AI IDE via [MCP Server Index](../../api/mcp/index.md).
