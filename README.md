<div align="center">
  <img src="assets/banner-v3.gif" alt="VantaDB — Embedded Rust engine for durable local memory and hybrid vector retrieval.">
</div>

<div align="center">
  <a href="assets/demo.mp4"><img src="assets/demo-poster.png" alt="VantaDB demo — five-stage verified local run: health check, MCP handshake, memory capture, hybrid search and supersession, L2 scene." width="760"></a>
  <br>
  <sub>60 s silent demo (edited pacing of a verified local run) — <a href="assets/demo.mp4">watch MP4</a> · <a href="assets/demo.gif">animated GIF</a> (opt-in motion) · <a href="vhs/demo-transcript.txt">full transcript</a></sub>
</div>

<br>

<div align="left">
  <a href="https://github.com/ness-e/Vantadb/actions/workflows/ci-rust.yml"><img src="https://img.shields.io/github/actions/workflow/status/ness-e/Vantadb/ci-rust.yml?label=Rust+CI" alt="Rust CI"></a>
  <a href="https://github.com/ness-e/Vantadb/actions/workflows/docs-gates.yml"><img src="https://img.shields.io/github/actions/workflow/status/ness-e/Vantadb/docs-gates.yml?label=Docs" alt="Docs"></a>
  <a href="https://github.com/ness-e/Vantadb/actions/workflows/platform-ops.yml"><img src="https://img.shields.io/github/actions/workflow/status/ness-e/Vantadb/platform-ops.yml?label=Security+Audit" alt="Security Audit"></a>
  <a href="https://github.com/ness-e/Vantadb/actions/workflows/nightly.yml"><img src="https://img.shields.io/github/actions/workflow/status/ness-e/Vantadb/nightly.yml?label=Nightly" alt="Nightly"></a>

  <br>

  <a href="https://github.com/ness-e/Vantadb/releases"><img src="https://img.shields.io/github/v/release/ness-e/Vantadb?label=Release&logo=github&logoColor=white&color=FF5500" alt="Release"></a>
  <a href="https://pypi.org/project/vantadb-py/"><img src="https://img.shields.io/pypi/v/vantadb-py?label=pip&logo=python&logoColor=white&color=3775A9" alt="PyPI"></a>
  <a href="https://www.npmjs.com/package/vantadb"><img src="https://img.shields.io/npm/v/vantadb?label=npm&logo=npm&logoColor=white&color=CB3837" alt="npm"></a>

  <br>

  <a href="https://pypi.org/project/vantadb-py/"><img src="https://img.shields.io/badge/Python-3.11%2B-3776AB?logo=python&logoColor=white" alt="Python"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.95.0%2B-000000?logo=rust&logoColor=white" alt="Rust"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-181717" alt="License"></a>

  <br>

  <a href="https://discord.gg/g8nqB3NtXt"><img src="https://img.shields.io/badge/Discord-VantaDB_Community-5865F2?logo=discord&logoColor=white" alt="Discord"></a>
  <a href="https://colab.research.google.com/github/ness-e/Vantadb/blob/main/examples/colab/vantadb_quickstart.ipynb"><img src="https://colab.research.google.com/assets/colab-badge.svg" alt="Open in Colab"></a>
</div>

<div align="center">
  <a href="README_ES.md">🇪🇸 Español</a>
</div>



VantaDB is the local-first cognitive memory engine for AI agents ("SQLite for agents"). **One core engine, four surfaces** — the durable **engine** (WAL-backed storage, hybrid retrieval BM25 + HNSW + RRF, and the agentic memory pipeline `vanta-memory` L0→L3: capture → dedup → scenes → persona + dream), the **agent door** (MCP for AI IDEs like Claude Code, Cursor, OpenCode), the **studio** (desktop viewer) and the **lab** (bounded experiments) — delivering durable, governed agent memory with crash-safe recovery via WAL, unified memory lifecycle (`forget()` with Soft, Hard and Certified modes) and native hybrid retrieval that powers local RAG workflows. One installer, one CLI; no external services, containers, or network dependencies.

---

## Installation

VantaDB is distributed as a native Python package with pre-compiled wheels for Windows, macOS, and Linux.

```bash
pip install vantadb-py
```

> **Note:** The distribution name is `vantadb-py`, and the canonical import is `import vantadb` (same as the Rust crate and the npm package). `import vantadb_py` still works but emits a `DeprecationWarning`.
>
> **Naming:** canonical names are `Client`, `Record`, `SearchHit`/`Hit`, `ListResult`, `Vector` (the TypeScript SDK additionally exposes a `Config` type). Memory methods live on the `db.memory` sub-client (`memory.get` / `memory.list` / `memory.delete` / `memory.forget`); hybrid search is `db.search(...)`, and pure vector ANN is `db.search_vector(...)`.
>
> **Naming convention:** the product is **VantaDB**; the Rust crate is `vantadb`, the PyPI package is `vantadb-py`, the npm packages are `vantadb` (TypeScript/WASM) and `vantadb-node` (native), and the GitHub repository is `ness-e/Vantadb`. The three active language connectors are **TypeScript/WASM** (`vantadb` on npm), **Node native** (`vantadb-node` on npm) and **Python** (`vantadb-py` on PyPI); the raw WASM binding ships underneath the TypeScript SDK as `vantadb-wasm`.

For development from source:

```bash
pip install -e ./vantadb-python
```

For Rust-native integration, add the crate to your `Cargo.toml`:

```toml
[dependencies]
vantadb = "0.9"
```

The `vanta-cli` / `vantadb-server` binaries are **not** installed by `pip` — they come from the one-line installer or `cargo install` in [Embedded CLI](#embedded-cli).

### Verify the install

```bash
vanta-cli --version        # binary is on PATH, resolved version
vanta-cli config doctor    # pre-flight health and configuration checks
vanta-cli status           # database health diagnostics and system status
```

`status` reports on the database at `--db` (default `./db`), so run it after you have created one or point it at an existing directory.

---

## ⚡ 60-Second Quickstart by IDE (MCP Integration)

The MCP door is launched by `vanta-cli server --mcp`, with an **absolute** `--db` path. This is the canonical setup and it works on the published **0.9.0** build:

```bash
vanta-cli server --mcp --db /absolute/path/to/vantadb-data
```

Point `--db` at the database you intend: your MCP client launches the server from its own working directory, not from your shell's.

> **The profile is environment-only.** `server --mcp` has no `--profile` flag — the tool surface is selected by the `VANTADB_MCP_PROFILE` environment variable (`brain` | `agent` | `dev` | `memory` | `full`), read from the environment the client starts the server with: the `"env"` object below, or your shell:
>
> ```bash
> VANTADB_MCP_PROFILE=brain vanta-cli server --mcp --db /absolute/path/to/vantadb-data
> ```

> **Version note — `brain` requires >= 0.10.0.** On **0.9.0** the profile enum has no `brain`, and the env var is parsed leniently: setting `VANTADB_MCP_PROFILE=brain` there does not fail — it is **silently ignored** and the `agent` default (39 tools) applies. Leave the variable unset on 0.9.0, or upgrade to 0.10.0 for the 16-tool cognitive surface.

Add the entry to your client's config — Cursor / Windsurf / OpenCode:

<details>
<summary><b>View JSON configuration snippet for Cursor / Windsurf / OpenCode</b></summary>

```json
{
  "mcpServers": {
    "vantadb": {
      "command": "vanta-cli",
      "args": ["server", "--mcp", "--db", "/absolute/path/to/vantadb-data"],
      "env": { "VANTADB_MCP_PROFILE": "brain" }
    }
  }
}
```

</details>

### Convenience: let the CLI write the config (0.10.0+)

`vanta-cli mcp init` patches the client's config file for you, so you never hand-edit the JSON above:

```bash
vanta-cli mcp init --client claude-code        # claude-code | cursor | windsurf | opencode
vanta-cli mcp init --client cursor --dry-run   # print the JSON, write nothing
```

| IDE / Client | One-Line CLI Setup | Configuration File It Writes |
| :--- | :--- | :--- |
| **Claude Code** | `vanta-cli mcp init --client claude-code` | `~/.claude.json` (or the project `.mcp.json` when one exists) |
| **Cursor** | `vanta-cli mcp init --client cursor` | `~/.cursor/mcp.json` |
| **Windsurf** | `vanta-cli mcp init --client windsurf` | `~/.codeium/windsurf/mcp_config.json` |
| **OpenCode** | `vanta-cli mcp init --client opencode` | `.opencode/opencode.json` (project-scoped) |

Add a global `--db` to record the database path in the generated config.

> **Version note — `mcp init` is 0.10.0+.** The published **0.9.0** build has no `mcp` subcommand at all (its namespace carries `mcp-call` only), so `vanta-cli mcp init …` fails as an unknown subcommand there. On 0.9.0, use the JSON snippet above — it is the same configuration, written by hand.

---

## Quick Links

| Need | Start here |
| :--- | :--- |
| Configure in 60s for your IDE | [60-Second Quickstart](#-60-second-quickstart-by-ide-mcp-integration) |
| Compare vs other engines | [Architectural Comparison (David vs. Goliath)](#️-architectural-comparison-david-vs-goliath) |
| Honest thresholds | [When to Use VantaDB](#when-to-use-vantadb-and-when-not-to) |
| Understand the product boundary | [Product Boundary](#product-boundary--one-product-four-surfaces) |
| Try the MVP in five minutes | [5-Minute Quickstart](docs/user/QUICKSTART.md) |
| Install via pip | [Installation](#installation) |
| Use the embedded CLI | [CLI Reference](#embedded-cli) |
| Run as a local server | [Server Mode](#server-mode--self-healing-daemon) |
| Follow a tutorial | [Tutorials](docs/user/tutorials/) |
| Run runnable examples | [Demo + Colab](examples/README.md) · [TypeScript](vantadb/ts/examples/) |
| Read the FAQ | [FAQ](docs/user/FAQ.md) |
| Read architecture docs | [Documentation](#documentation) |
| Contribute safely | [CONTRIBUTING.md](.github/CONTRIBUTING.md) |
| Report a vulnerability | [SECURITY.md](.github/SECURITY.md) |

---

## 5-Minute Quickstart

Initialize a persistent memory store, save structured records with vectors, and run retrieval in pure Python (hybrid BM25 + RRF as soon as you pass `text_query=`):

```python
import vantadb

# 1. Open or create a local database (zero configuration)
db = vantadb.Client("./vanta_data", memory_limit_bytes=512_000_000)

# 2. Store a memory record with payload, metadata, and embedding
record = db.put(
    "agent/main",
    "memory-001",
    "In-process execution minimizes latency for local AI agents.",
    metadata={"category": "architecture", "priority": 1},
    vector=[0.12, 0.88, 0.54],
)

# 3. Retrieve exact record by key
stored = db.memory.get("agent/main", "memory-001")

# 4. Vector search (add `text_query="..."` for hybrid BM25 + RRF)
hits = db.search("agent/main", query_vector=[0.11, 0.89, 0.55], top_k=5)

# 5. Batch vector search (multi-query parallel SIMD evaluation)
#    search_batch(vectors, top_k=10) -> list[list[tuple[int, float]]]: one list
#    per query of (node_id, score) pairs. It returns ids and scores, NOT records
#    — no key/payload. Pair them with db.memory_node_id(ns, key) to map back.
batch_hits = db.search_batch(
    [
        [0.11, 0.89, 0.55],
        [0.45, 0.22, 0.88],
    ],
    top_k=5,
)

# 6. Operational Telemetry & Safe Shutdown
caps = db.hardware_profile()
db.flush()
db.close()

print(record)
print(stored)
print(hits)
print(batch_hits)
print(caps)
```

---

## Integrations

VantaDB ships runnable Python examples that connect the embedded engine to popular AI memory / RAG frameworks. Each example defines a thin wrapper class over the stable Python SDK (`vantadb`) and is exercised end-to-end by the CI example smoke suite (`ci-fleet.yml`).

### Mem0 — persistence backend

Use VantaDB as the storage backend for [Mem0](https://mem0.ai) memories. [`VantaDBMem0Backend`](examples/python/mem0_integration.py) implements the memory CRUD/search interface (`add`, `get`, `search`, `update`, `delete`, `get_all`, `delete_all`) over a namespaced hybrid store (`mem0/memories`):

```python
backend = VantaDBMem0Backend(namespace="mem0/memories")
backend.add(
    "User prefers dark mode in all applications",
    user_id="user-001",
    metadata={"category": "preference", "priority": "high"},
)
for r in backend.search("dark mode", user_id="user-001"):
    print(f"  Score: {r['score']:.3f}  Content: {r['content']}")
backend.close()
```

### Semantic Kernel — memory interface

Use VantaDB's hybrid retrieval for the **Microsoft Semantic Kernel** memory / context surface. [`VantaDBSemanticMemory`](examples/python/semantic_kernel_memory.py) exposes the store operations (`add`, `get`, `search`, `remove`) an AI-augmented runtime consumes, all backed by an embedded network-free engine:

```python
memory = VantaDBSemanticMemory(collection_name="demo-app")
memory.save_information(
    "User prefers concise technical answers with code examples",
    metadata={"category": "preference", "priority": "high"},
)
for r in memory.retrieve("Semantic Kernel", limit=5):
    print(f"  Relevance: {r['relevance']:.3f}  Text: {r['text'][:80]}...")
memory.close()
```

### DSPy — retriever

Use VantaDB as a retriever for [DSPy](https://github.com/stanfordnlp/dspy) pipelines. [`VantaDBRetriever`](examples/python/dspy_retriever.py) implements the callable retriever interface (`__call__`) to plug straight into DSPy pipelines, backed by hybrid vector + text search over `dspy/documents`:

```python
retriever = VantaDBRetriever(namespace="dspy/documents", k=3)
retriever.add([
    {"id": "doc-001", "text": "VantaDB is an embedded persistent memory and vector retrieval engine for local-first AI applications."},
    {"id": "doc-002", "text": "DSPy is a framework for algorithmically optimizing LM prompts and weights."},
])
for doc in retriever("vector database"):
    print(f"  Score: {doc['score']:.3f}  Text: {doc['text'][:80]}...")
retriever.close()
```

Run any of the examples directly (they mirror the CI smoke commands):

```bash
python examples/python/mem0_integration.py
python examples/python/semantic_kernel_memory.py
python examples/python/dspy_retriever.py
```

---

## Core Capabilities

| Engine | Mechanism | Details |
| :--- | :--- | :--- |
| **Persistent Core** | `StorageBackend` + VantaFile + WAL | Fjall (default); RocksDB opt-in (Cargo feature `rocksdb` + `VANTADB_BACKEND=rocksdb`), in-memory via `VANTADB_BACKEND=memory`. Automatic crash recovery via Write-Ahead Log with CRC32C checksums. |
| **Hybrid Search** | BM25 + HNSW via RRF | Fuses lexical scoring and vector similarity using Reciprocal Rank Fusion. Automatically routed via query planner. |
| **Vector Retrieval** | Native HNSW | Cosine similarity. `M`, `ef_construction`, and `ef_search` are tunable at the Rust API level (`HnswParams`); the user-facing config exposes `mmap_hnsw` and `flat_threshold` (`VANTADB_FLAT_THRESHOLD`). Validated on 10K–100K synthetic datasets. |
| **Memory API** | `namespace + key` records | `put/get/delete/list/search` store UTF-8 payloads, scalar metadata, optional vectors, timestamps, versions, and deterministic node IDs. |
| **Structured Indexes** | Derived prefix-scan indexes | Equality filters use persisted metadata indexes that can be rebuilt from canonical records. |
| **Graph Edges** | Local adjacency lists | Directed edges with optional weights stored in the internal node model. Not a graph database claim. |
| **Operational Flows** | Rebuild + JSONL + Metrics | ANN rebuild, memory export/import, text-index repair, stale derived-index repair, and process telemetry exposed through the SDK boundary. |
| **Embedded Surface** | Rust Core + PyO3 Bindings | Zero-network overhead. Python bindings route through a stable `src/sdk/` boundary. |

No separate cluster, daemon, or external service is required. VantaDB runs in-process.

---

## Search Semantics

- The shipped ANN path uses **cosine similarity**.
- Namespace-scoped `list/search` use derived namespace and scalar metadata indexes, with canonical records remaining the source of truth.
- **Hybrid Search** is supported natively. The engine plans and executes lexical (BM25) and vector (Cosine) queries, fusing them using Reciprocal Rank Fusion (RRF).
- SIFT-1M remains useful as a stress/recovery scenario via the [Heavy Certification](https://github.com/ness-e/Vantadb/actions/workflows/certification.yml) workflow.

---

## ⚔️ Architectural Comparison: David vs. Goliath

How VantaDB compares to legacy vector databases and heavy agent-memory frameworks:

| Feature / Metric | VantaDB (v0.9.0+) | Mem0 OSS (`raw` local, §19) | Zep / Graphiti | Letta (MemGPT) | ChromaDB / sqlite-vec |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **Execution Architecture** | **In-process embedded Rust (0 deps)** | Python SDK + embedded Qdrant / SaaS | External service + Neo4j / Postgres | Stateful Python agent server | Embedded Python / SQLite C extension |
| **Write Ingestion Latency & QPS (§19 h2h)** | **0.65 ms p50 · 243.9 docs/s** (text-only) / **35.7 docs/s** (cached BGE §23.3) | **550.0 ms p50 · 1.3 docs/s** (local ONNX embed + hybrid) | *Not run in-repo (API key / Neo4j stack — see §19)* | *Not run in-repo (agent-loop contract — see §19)* | See embedded runs in [§7 & §24](docs/user/operations/BENCHMARKS.md) |
| **Evidence Recall (`recall_all@5`)** | **0.8872** (500q `hybrid_rrf`, §23.3) · 0.7167 (60q text-only, §19) | **0.9333** (60q `raw` local, §19 — *beats VantaDB 0.7.0 text-only*) | *Not run in-repo* | *Not run in-repo* | Vector/FTS primitives (no built-in session lifecycle) |
| **Mandatory LLM Calls on Put** | **0 (Zero)** — Deterministic FastGate | 0 in `raw` (`infer=False`) · 1+ in default LLM mode | LLM graph extraction | Multi-turn LLM reasoning | 0 (No semantic dedup) |
| **Native Hybrid Search** | **BM25 + HNSW via RRF** in-process | Semantic + BM25 via Qdrant | Graph + Vector via Neo4j | Text search or pgvector | Chroma vector/FTS or SQLite FTS5 (manual fusion) |
| **Storage Durability** | **WAL v4 + CRC32C** + atomic batch txns (ADR-0061) | Qdrant local / Cloud Postgres | Postgres / Neo4j WAL | Postgres / SQLite | SQLite WAL / Lance / Parquet |
| **GDPR / Right to be Forgotten** | **Cryptographic Purge Receipt** (`forget(mode="certified")`) | Logical/store delete | Logical/graph delete | Cascade delete (unattested) | Manual delete (no cryptographic receipt) |
| **License** | **Apache-2.0** (Self-hosted & Local) | Apache-2.0 OSS + Managed Cloud | Apache-2.0 Graphiti + Commercial Cloud | Apache-2.0 + Managed Cloud | Apache-2.0 / MIT-MPL |

*Every figure above comes from reproducible in-repo harnesses on declared hardware (Windows 11, Intel i5-1235U, 32 GB RAM): [`evals/runners/head_to_head.py`](evals/runners/README.md) (§19), [`evals/eval_longmemeval.py`](evals/eval_longmemeval.py) (§23.3), and [`benchmarks/competitive_bench.py`](benchmarks/competitive_bench.py) (§7). Per Regla 11, competitors not executed in-repo carry documented skip dispositions rather than unverified third-party numbers — see [BENCHMARKS.md](docs/user/operations/BENCHMARKS.md) and [COMPARISON.md](docs/user/COMPARISON.md).*

### When to Use VantaDB (and When Not To)

We believe in engineering honesty over marketing hype:

| Dataset Size / Scope | Recommended Tool | Architectural Reason |
| :--- | :--- | :--- |
| **< 1,000 fragments** | Plain text files, `grep`, or in-memory dict | Zero overhead; linear scan completes in microseconds. No database engine needed. |
| **1,000 – 50,000 fragments** | **VantaDB Hybrid (BM25 + HNSW)** | Sub-millisecond hybrid retrieval with zero network overhead, deterministic crash-safe persistence, and automatic deduplication. |
| **50,000 – 500,000 fragments** | **VantaDB with GraphRAG + L2/L3 Consolidation** | Semantic scenes, relational graph traversal, bitemporal valid-time windows, and memory decay prevent context drift without blowing RAM. |
| **> 500,000 fragments / Distributed** | Qdrant, Milvus, or ClickHouse | Massive distributed sharding and horizontal multi-node scaling across server clusters. VantaDB is intentionally embedded and local-first. |

---

## Product Boundary — one product, four surfaces

VantaDB is **one product** you install once (one installer → one CLI → one wizard) with **four surfaces**:

| Surface | What it is | Status until 1.0 |
| :--- | :--- | :--- |
| **Engine** (core) | Embedded memory: WAL-backed durability, HNSW vector retrieval, BM25 + hybrid (RRF), namespaces, metadata indexes, export/import — plus the **agentic memory engine `vanta-memory` (L0→L3)**: capture → dedup → scenes → persona + dream consolidation. | **Active** |
| **Agent** (MCP) | `vantadb-mcp` — the door for AI IDEs and agents ([setup guide](docs/api/MCP.md)). This is where the North Star is measured: sessions that combine put + search. | **Active** |
| **Studio** (desktop) | Tauri app, being **reduced to a viewer** (inspect memory and sessions). The rest of its surface is frozen. | **Frozen** (viewer) |
| **Lab** | Explicitly bounded experiments: `vanta-proxy` (LLM gateway — frozen, **not published until 1.0.0**), web console (separate repo), remote LLM providers, GraphRAG exposure, IQL extras. | **Frozen** |

> **MVP = embedded memory + WAL + vector/BM25/hybrid + export/import + CLI/Python** — plus the agentic layer (`vanta-memory` L0→L3) as the differentiating engine.

**Not part of the product until 1.0** (closed list): cloud/enterprise platform, HA/replication/clustering, SQL/OLTP/warehouse/time-series, plugins/marketplace, multimodal, alternative ANN indexes (IVF/DiskANN/ScaNN), RBAC/multi-tenancy, proxy gateway features. See the [Freeze List](docs/user/operations/EXPERIMENTAL_FEATURES.md) for the owner-approved scope.

*VantaDB is an embedded memory engine for agents — not a universal multimodel database or a cloud platform.*

### Agent Continuity & Memory Retention

VantaDB is designed to maximize long-term agent effectiveness across sessions. By capturing conversation turns and memory events through its cognitive layers (`vanta-memory` L0→L3), agents maintain durable, stateful context, personal preferences, and relevant background over multi-day interactions without bloating prompt windows or losing past decisions.

### Platform notes

- **Windows**: engine, CLI, local embeddings, MCP and Python SDK are supported. Remote LLM providers (OpenAI/Ollama/litellm) do not build on Windows yet — fix in progress.
- **Linux / macOS / WSL**: full support, including remote providers.

---

## Embedded CLI

For local development, debugging, or pipeline automation without Python.

### 📥 One-Line Installation

Select the quickest method for your environment:

#### 1. Precompiled Binary (Recommended)

Download and install the CLI binary instantly in a single command without compiling:

- **Linux / macOS / WSL**:

  ```bash
  curl -fsSL https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.sh | sh
  ```

- **Windows (PowerShell)**:

  ```powershell
  irm https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.ps1 | iex
  ```

> **Trust:** both one-liners use TLS against the official `ness-e/Vantadb`
> repo, and the script verifies the payload `.sha256` before installing.
> Verification is **fail-closed**: if the `.sha256` asset is missing, is not a
> valid SHA-256, or does not match the payload, the installer **aborts** with a
> non-zero exit and installs nothing (`FIND-641` — see the `Trust:` header in
> `scripts/install.sh` / `scripts/install.ps1`).
> To verify manually, download the script and compare its hash against the
> published `.sha256` release asset before piping it to a shell.
>
> **What happens next:** the installer chains to the interactive setup wizard
> (`scripts/setup-embeddings.ps1`), which asks **which modules to enable** — motor,
> MCP, server, proxy, desktop viewer, embeddings, providers (each with a
> declared state: installable or frozen; desktop is a frozen viewer).
> Scripted selection: `--modules mcp,embeddings` (sh) /
> `-Modules mcp,embeddings` (PowerShell). Skip with `--no-wizard` (sh) /
> `-NoWizard` (PowerShell). Preview the chain without effects via
> `--dry-run` / `-DryRun`.

#### 2. Via Cargo (Rust Developers)

Installs and registers `vanta-cli` directly into your Cargo binary directory:

```bash
cargo install --git https://github.com/ness-e/Vantadb.git --bin vanta-cli
```

> [!IMPORTANT]
> **C/C++ Toolchain Requirement:** When building from source or installing with `cargo install`, your system requires a C/C++ compiler (`gcc`, `clang`, or MSVC on Windows) in the `PATH`. This is required to compile `croaring-sys` (C Roaring Bitmaps), which powers VantaDB's ultra-fast set operations and metadata bitset filtering.

> [!NOTE]
> Source of truth: `README.md` § One-Line Installation and `docs/user/QUICKSTART.md` §0
> (one-liner installation with `.sha256` verification + `--no-wizard`/`-NoWizard` wizard
> + `--dry-run`/`-DryRun`). If this block drifts, the source wins.
>
> Prebuilt binaries from [GitHub Releases](https://github.com/ness-e/Vantadb/releases) (and the install scripts above) already include the HTTP server feature. If you install from source with `cargo install` and need `vanta-cli server --http`, enable it explicitly:
>
> ```bash
> cargo install --git https://github.com/ness-e/Vantadb.git --bin vanta-cli --features server
> ```

---

### 🚀 Usage Guide

Once installed and added to your `PATH`, use the global `vanta-cli` command:

```bash
# Configuration & Health Diagnostics
vanta-cli config show              # Display effective 5-layer configuration
vanta-cli config doctor            # Pre-flight check: storage, ONNX runtime, locks, memory
vanta-cli config set port 8081     # Persist settings in vanta.toml or ~/.vanta/config.toml

# In-Process Server & Agent MCP Door
vanta-cli server --http --port 8080 # Launch unified HTTP/REST server with Self-Healing daemon
vanta-cli server --mcp             # Launch Model Context Protocol (MCP) Stdio server

# Data & Knowledge Graph Operations
vanta-cli put --db ./vanta_data --namespace agent/main --key mem-1 --payload "hello"
vanta-cli list --db ./vanta_data --namespace agent/main
vanta-cli export --db ./vanta_data --namespace agent/main --out ./memory.jsonl
vanta-cli rebuild-index --db ./vanta_data
vanta-cli audit-index --db ./vanta_data --namespace agent/main --json --deep
vanta-cli repair-text-index --db ./vanta_data
vanta-cli verify --db ./vanta_data
vanta-cli certificate verify --file ./cert.json --db ./vanta_data
```

*(If you are developing locally inside this repository, you can also run directly from source using `cargo run --bin vanta-cli -- <command>`).*

### Shell completions

Two complementary paths — static scripts for packaging, dynamic completion for live values:

```bash
# Static script (bash | zsh | fish | powershell) — write it once, source it
vanta-cli completions --shell bash > ~/.local/share/bash-completion/completions/vanta-cli
vanta-cli completions --shell zsh  > ~/.zfunc/_vanta-cli

# Dynamic completion (clap CompleteEnv): the shell calls the binary on TAB, so
# subcommands and flags always match the installed version. `--namespace` and
# `--key` complete live values from the resolved DB (read-only open; empty DB,
# locked backend or missing --namespace yield no candidates, never an error).
# Re-source on upgrade.
echo 'source <(COMPLETE=bash vanta-cli)' >> ~/.bashrc          # bash
echo 'COMPLETE=fish vanta-cli | source' >> ~/.config/fish/config.fish   # fish
```

Homebrew installs bash/zsh/fish completions automatically. The checked-in
`completions/` snapshot is gated against `src/cli.rs`
(`dev-tools/check_completions.ps1`), so it can't drift from the CLI.

---

## Server Mode & Self-Healing Daemon

For network exposure or agent hosting without Python bindings, you can run the server directly via `vanta-cli server --http` or using the standalone `vantadb-server` binary.

### Key Capabilities:
- **Unified In-Process Runtime:** Serves REST APIs and MCP tools directly with zero external process spawning.
- **Automated Self-Healing:** An internal background daemon tracks request activity via `ActivityTracker`. During low-activity quiet windows, it executes storage vacuum and HNSW index reconstruction, with cooperative cancellation if user traffic resumes.
- **Orphan Lock Auto-Recovery:** Detects stale lock files left by crashes via OS PID probes (`OpenProcess` on Windows / `kill(pid, 0)` on Unix) and safely reclaims the database directory.
- **Strict Embeddings Mode:** Enforces fail-closed validation on embedding models by default, preventing silent synthetic vector degradation.

```bash
# Run server with custom port and host
vanta-cli server --http --host 0.0.0.0 --port 8080

# Or execute the standalone binary (same feature set, no CLI wrapper)
./vantadb-server
```

`vantadb-server` is not a separate download: the one-line installer drops it
next to `vanta-cli` in `~/.vanta/bin`, and from a source checkout
`cargo build -p vantadb-server --release` produces it at
`target/release/vantadb-server`.

**Defaults:**

- **Data Directory**: Creates a `vantadb_data` folder in the current execution directory.
- **Bind Address**: Listens on `127.0.0.1:8080` (safe localhost default).

**Exposing to the Network:** Override the host via environment variable or CLI flag:

```bash
export VANTADB_HOST=0.0.0.0
./vantadb-server
```

> [!WARNING]
> **Windows SmartScreen Note (Unsigned Binary):** When launching the Windows binary (`vantadb-server.exe`), SmartScreen may show an "Unrecognized Publisher" warning. This is expected because the current release binaries are not yet digitally signed. Only execute binaries downloaded from the official [GitHub Releases](https://github.com/ness-e/Vantadb/releases).

---

## Benchmarks & Performance Baseline

VantaDB includes a formal Python-native performance benchmark suite to capture ingestion throughput and query latency profiles under single-threaded synthetic workloads.

### In-Process Performance Baseline (10K Vectors, 128d, Cosine)

Measured baselines are published in [docs/user/operations/BENCHMARKS.md](docs/user/operations/BENCHMARKS.md): the certified Rust stress-protocol results (10K–100K, recall, memory, scaling — §1) plus the Python-SDK operation tables (`put`, rebuild, lexical, HNSW, hybrid — §2: the current `vantadb-py` 0.9.0 runs of 2026-12-05 at 300 × 32d / 2 000 × 128d / 5 000 × 128d, and the `0.7.0` 10 000 × 128d run kept below them as history). Numbers depend on hardware, binary **and interpreter** — regenerate locally with the suite below to reproduce them on your machine.

| Metric | Canonical baseline (BENCHMARKS.md §1 — Rust core 10K×128d, no PyO3/GIL) |
| :--- | :--- |
| **Search (Vector HNSW)** | p50 1.2 ms |
| **Scaling** (10K → 50K) | 4.88x sub-linear (p50 6.1 ms @50K) |
| **Recall@10** | 0.9560 @50K (Bloque 1) / 0.9980 @10K & @100K (scaling) |

*Source: [BENCHMARKS.md §1](docs/user/operations/BENCHMARKS.md) — Stress Protocol on AVX2 CI hardware (Regla 11: the harness and its command are versioned in-repo; the runner environment is not: GitHub-hosted `ubuntu-latest` with rotated hardware → these are run-scoped certification values, not a fixed-machine baseline — see the [§1 note](docs/user/operations/BENCHMARKS.md#-1-core-engine-certification-results-rust)).* SDK-scope latencies (`put` p50 6.264 ms · lexical BM25 p50 112.334 ms · HNSW p50 1.877 ms · hybrid RRF p50 113.744 ms, at 2 000 × 128d, `vantadb-py` 0.9.0 — PyO3/GIL, single-thread) are published in [§2](docs/user/operations/BENCHMARKS.md) with their environment, commands and shapes; never compare or subtract across §1/§2 scopes. The hybrid row tracks the lexical leg, not the vector leg: at 2 000 records lexical search is the dominant cost of the hybrid path (see the §2 reading). Regenerate locally with `python benchmarks/vantadb_local_bench.py --size 2000 --dim 128 --queries 200 --seed 42` (output `metricas/benchmarks/vanta_benchmark_report.json` is gitignored — machine-local; published numbers live in §2 with their environment).

### SIFT-1M Competitive Benchmarks (100K Subset Scale) — Phase 2

VantaDB's HNSW engine was optimized in Phase 2 through static prefetch, elimination of Euclidean square-root computation in the hot graph walk, pure-SIMD cosine similarity, and the **`select_neighbors` O(M²) optimization** (which caches references to eliminate HashMap lookups during the diversity loop).

The certified performance results on the standard SIFT dataset in optimized mode are:

| Scale (Vectors) | HNSW Configuration | Metric | Construction Time (Before) | Construction Time (Now) | Speedup | p99 Search Latency | Average QPS |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **100K** | Balanced Cos | Cosine | 139.4s | **63.7s** | **2.18x** | 441.2 µs | 3,636 |
| **100K** | High Recall Cos | Cosine | 390.8s | **182.2s** | **2.14x** | 1,231.8 µs | 1,379 |
| **100K** | Balanced L2 | Euclidean | 191.4s | **68.4s** | **2.80x** | 671.4 µs | 3,270 |
| **100K** | High Recall L2 | Euclidean | 462.2s | **194.5s** | **2.37x** | 1,183.6 µs | 1,353 |
| **100K** | High Recall L2 Mmap | Mmap Euclidean | 411.2s | **189.8s** | **2.16x** | 1,094.8 µs | 1,438 |

*Certification hardware: AMD Ryzen 12-Core @ 3.5GHz, compiled with `-C target-cpu=native`.*

*Source: [docs/user/operations/BENCHMARKS.md §5](docs/user/operations/BENCHMARKS.md) — "Impact of Loop and HNSW Distance Optimization (Phase 2)" (2026-07-21). For the head-to-head comparison against LanceDB/ChromaDB/Qdrant (2026-10-30) see [§7](docs/user/operations/BENCHMARKS.md).*

<p align="center">
  <img src="assets/benchmark-sift1m.svg" alt="SIFT1M HNSW build acceleration — Phase 1 vs Phase 2 (2.14x–2.80x)" width="760">
</p>

### LongMemEval-S Evidence Retrieval Certification (500 Questions, Zero LLM Calls)

Measured on the full `xiaowu0162/longmemeval-cleaned` split (500 questions = 470 non-abstention + 30 abstention, 23,867 sessions ingested, local `BAAI/bge-small-en-v1.5` 384d embeddings via FastEmbed ONNX, `llm_tokens_consumed = 0`):

| Ablation Mode | Role | `recall_all@5` | `recall_any@5` | Search Latency (p50) | Gate (`>= 0.85`) |
| :--- | :--- | :---: | :---: | :---: | :---: |
| **`hybrid_rrf`** | **Certified native hybrid (`HNSW + BM25 + RRF`)** | **0.8872** | **0.9787** | 33.79 ms | **PASS** |
| `vector_only` | Dense HNSW leg (`query_embed` BGE) | **0.8830** | 0.9660 | 37.00 ms | **PASS** |
| `bm25_only` | Lexical BM25 leg (no embeddings) | 0.8000 | 0.9596 | 5.73 ms | Baseline (`< 0.85`) |
| `hybrid_graphrag` | Harness Python entity-expansion experiment | 0.8489 | 0.9340 | 38.18 ms | Experimental |

*Source & reproduction: [docs/user/operations/BENCHMARKS.md §23.3](docs/user/operations/BENCHMARKS.md) and [`evals/results/longmemeval_ablation_all_fixed.json`](evals/results/longmemeval_ablation_all_fixed.json) (`python evals/eval_longmemeval.py --questions 500 --top-k 5 --strict-embeddings --ablation hybrid_rrf`). Scope note: measures deterministic session-level evidence recall (`answer_session_ids` in top-5, 0 LLM tokens) — not directly comparable to end-to-end QA leaderboards scored by an LLM judge.*

### Running the Local Benchmark Suite

To measure performance baseline on your local hardware:

1. **Install python bindings in your active environment:**

   ```bash
   pip install maturin
   maturin develop --release --manifest-path vantadb-python/Cargo.toml
   ```

2. **Execute the benchmark script:**

   ```bash
   # 2 000 × 128d is the shape published in BENCHMARKS.md §2. For 10 000 × 128d,
   # budget the run: the query loop alone exceeds 15 minutes at the measured
   # per-query cost — see §2 "Why these are not the 10,000 × 128d shape".
   python benchmarks/vantadb_local_bench.py --size 2000 --dim 128 --queries 200 --seed 42
   ```

Results are printed to the console and written to `metricas/benchmarks/vanta_benchmark_report.json` (gitignored, machine-local — the published record lives in [BENCHMARKS.md §2](docs/user/operations/BENCHMARKS.md), where the interpreter is named next to every number: the §2 tables are CPython 3.14.7, and the same command under CPython 3.11.9 measures ~40× lower lexical latency).

---

## Documentation

| Resource | Description |
| :--- | :--- |
| [Architecture](docs/dev/architecture/ARCHITECTURE.md) | Core engine, durability model, retrieval mechanisms, and SDK boundary. |
| [Mutation & Recovery Protocol](docs/dev/architecture/MUTATION_RECOVERY_PROTOCOL.md) | Canonical mutation order and WAL recovery behavior. |
| [Text Index Design](docs/dev/architecture/TEXT_INDEX_DESIGN.md) | BM25, phrase positions, derived index repair, and Hybrid Retrieval v1 boundaries. |
| [Operations & Configuration](docs/user/operations/CONFIGURATION.md) | Runtime parameters and server wrapper configuration. |
| [Disaster Recovery Runbook](docs/user/operations/DISASTER_RECOVERY_RUNBOOK.md) | Incident response, severity levels, recovery procedures, escalation, and post-incident review. |
| [Memory Telemetry](docs/user/operations/MEMORY_TELEMETRY.md) | Process-memory metrics contract and interpretation guidelines. |
| [Python SDK Status](docs/api/PYTHON_SDK.md) | Stable boundary, current binding surface, and distribution policy. |
| [Python Release Policy](docs/user/operations/PYTHON_RELEASE_POLICY.md) | TestPyPI, production publishing, signing, release assets, and rollback. |
| [Reliability Gate](docs/user/operations/RELIABILITY_GATE.md) | Policies for RSS memory stability, chaos injection, and WAL durability. |
| [Experimental Features](docs/user/operations/EXPERIMENTAL_FEATURES.md) | Production, optional, experimental, and deferred surface classification. |
| [Benchmarks](docs/user/operations/BENCHMARKS.md) | Performance benchmark methodology and results. |
| [Changelog](CHANGELOG.md) | Version history, post-mortems, and release notes. |

---

## Contributing & Security

- Contributions must follow [.github/CONTRIBUTING.md](.github/CONTRIBUTING.md).

---

## License

VantaDB is licensed under the **Apache 2.0 License**. See [LICENSE](LICENSE) for details.
