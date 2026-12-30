# VantaDB × OpenAI

PyO3 cdylib that exposes a `VantaDBOpenAI` class — wraps OpenAI's embedding API with VantaDB for local vector storage and hybrid search.

## Install

> **Published on PyPI at 0.9.0** (verified live 2026-10-20). The PyPI
> install pulls the published release; to build against the current tree use
> the maturin path below.

### From PyPI

```bash
pip install vantadb-openai
```

The OpenAI SDK is installed automatically (`openai>=1.0,<2`).

### From source

Requires Python 3.11+ and the OpenAI SDK. Build the extension with
[maturin](https://www.maturin.rs/):

```bash
pip install openai
maturin develop --release
```

## Quickstart

```python
from vantadb_openai import VantaDBOpenAI

store = VantaDBOpenAI("/tmp/vantadb-openai", api_key="sk-...")
emb = store.embed(["hello world"])
rid = store.store("hello world", emb[0], metadata={"lang": "en"})
results = store.search("openai_store", emb[0], top_k=5)
print(rid, results)
```

## API

| Method | Signature | Description |
|--------|-----------|-------------|
| `embed` | `embed(texts) -> list[list[float]]` | Generate embeddings via OpenAI's API. |
| `embed_batch` | `embed_batch(texts, batch_size=100) -> list[list[float]]` | Chunked variant of `embed` (PROV-11): one request per `batch_size` chunk, order preserved; `batch_size` must be `>= 1`. |
| `store` | `store(text, embedding, metadata=None, key=None) -> str` | Store a record; returns `"<namespace>:<key>"`. `key` upserts at a deterministic key, else auto-generated. Metadata values must be `str`/`bool`/`int`/`float`. |
| `search` | `search(namespace, query_embedding, text_query=None, filters=None, distance_metric=None, top_k=10) -> list[dict]` | Hybrid vector + BM25 search (`distance_metric`: `"cosine"` or `"euclidean"`/`"l2"`). Returns full records plus `score`. |
| `get` | `get(namespace, key) -> dict \| None` | Retrieve a single record, or `None` if not found. |
| `list` | `list(namespace, limit=100, cursor=None) -> dict` | Paginated listing: `{"records": [...], "next_cursor": int \| None}`. |
| `delete` | `delete(key, namespace=None) -> bool` | Delete a record by key; defaults to the instance namespace. |
| `list_namespaces` | `list_namespaces() -> list[str]` | All namespaces containing at least one record. |

Constructor options: `VantaDBOpenAI(db_path, api_key, model="text-embedding-3-small", namespace="openai_store", timeout=None)`.
