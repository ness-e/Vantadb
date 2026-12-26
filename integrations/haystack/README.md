# VantaDB × Haystack

Haystack DocumentStore adapter for [VantaDB](https://github.com/ness-e/Vantadb).

## Install

> **Published on PyPI at 0.9.0** (verified live 2026-10-20). The PyPI
> install pulls the published release; to run against the current tree use
> the repo-checkout path.

```bash
# From a repo checkout (current tree)
cd integrations/haystack && pip install .
```

### Install from PyPI

```bash
pip install vantadb-haystack
```

## Quickstart

```python
from vantadb_haystack import VantaDBDocumentStore

store = VantaDBDocumentStore(db_path="./my_data")

# Write documents
store.write_documents([
    {"id": "1", "content": "VantaDB is an embedded vector database written in Rust.",
     "meta": {"source": "docs"}},
])

# Filter documents
results = store.filter_documents(filters={"source": "docs"})
for doc in results:
    print(doc.content)
```

## API

- `write_documents(documents, policy)` — store documents
- `filter_documents(filters)` — retrieve by filter (raises `ValueError` on unsupported operators)
- `delete_documents(document_ids=None)` — remove documents by id
- `count_documents(filters=None)` — count documents (cursor-paginated when unfiltered; delegates to `filter_documents` when `filters` is provided)
- `search(query, k=4, text_query=None)` — extra method outside the Haystack `DocumentStore` protocol (vector cosine, hybrid RRF with `text_query=`, or BM25 lexical when `embedding=None`)

## Why VantaDB?

- **Embedded & local-first:** the storage engine is a Rust library embedded
  in your process — no server to deploy, no network hop; data lives in your
  filesystem.
- **Persistent vector, BM25 & hybrid search:** HNSW vector search with
  embeddings, BM25 lexical search via the extra `search()` method when
  `embedding=None`, and optional hybrid RRF fusion via `text_query=`, where
  Haystack's `InMemoryDocumentStore` covers only small single-process cases.
- **Zero-setup alternative to hosted stacks:** unlike Zep (requires a server)
  or Cognee (spins up its own knowledge-graph runtime), VantaDB is a plain
  library you import.

## Development

```bash
pip install -e .
```
