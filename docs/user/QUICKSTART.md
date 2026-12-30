---
title: VantaDB 5-Minute Quickstart
kind: howto
status: active
description: This quickstart validates the published v0.9.0 artifacts and the 0.10.0 repository surface
tags: [vantadb]
---

# VantaDB 5-Minute Quickstart

This quickstart validates the current boundary from pre-built artifacts
(no clone, no Rust toolchain required): install `vantadb-py` from PyPI /
`vantadb` from npm, or use the embedded CLI. The repository source is at
workspace 0.10.0 (`Cargo.toml`); the published artifacts are 0.9.0 until the
`v0.10.0` tag is cut (see [`ADR-0067`](../dev/architecture/adr/ADR-0067-pre-1.0-minor-carries-breaking.md)).
The from-source path for contributors is kept in §1–§4.

No external database service, Docker container, Ollama runtime, or network LLM is
required.

## 0. Install without cloning (one-liner)

No clone, no Rust toolchain. Installs the pre-compiled `vanta-cli` and chains
to the interactive setup wizard, which asks **which modules to enable** —
motor, MCP, server, proxy, desktop viewer, embeddings, providers (each with a
declared state: installable or frozen). Scripted selection:
`--modules mcp,embeddings` (sh) / `-Modules mcp,embeddings` (PowerShell);
skip the wizard with `--no-wizard` / `-NoWizard`:

- **Linux / macOS / WSL**:

  ```bash
  curl -fsSL https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.sh | sh
  ```

- **Windows (PowerShell)**:

  ```powershell
  irm https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.ps1 | iex
  ```

Preview the installer→wizard chain without effects (or verify manually by
downloading the script first and comparing its hash with the published
`.sha256` release asset — the script itself verifies that asset **fail-closed**:
missing, malformed or mismatched `.sha256` aborts the install with a non-zero
exit, per `FIND-641`):

```bash
curl -fsSL https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.sh -o install.sh
sh install.sh --dry-run
```

```powershell
irm https://raw.githubusercontent.com/ness-e/Vantadb/main/scripts/install.ps1 -OutFile install.ps1
pwsh -NoProfile -File install.ps1 -DryRun
```

> **Note**: the Python examples in §5 use `vantadb-py==0.9.0` from PyPI
> (`pip install vantadb-py==0.9.0` — the published artifact; the repository is
> 0.10.0 and unpublished. Verified 2026-10-20: vector/text/hybrid
> search green in a clean venv, no Rust toolchain).
> TypeScript examples live in [`vantadb/ts/examples/`](../../vantadb/ts/examples/)
> (LangChain, LlamaIndex, Vercel AI SDK — indexed in [examples/README.md](../../examples/README.md)).
> The steps below (§1-§4) are the from-source path for contributors.

## 1. Prerequisites

- Rust stable toolchain
- Python 3.11 or newer
- `pip`
- Platform build tools needed by Rust dependencies

On Ubuntu, install the native dependencies used by CI:

```bash
sudo apt-get update
sudo apt-get install -y libclang-dev clang librocksdb-dev
```

## 2. Clone and Build the CLI

```bash
git clone https://github.com/ness-e/Vantadb.git
cd Vantadb
cargo run --bin vanta-cli -- --help
```

## 3. Put and Read Memory with the CLI

```bash
cargo run --bin vanta-cli -- put \
  --db ./quickstart_data \
  --namespace agent/main \
  --key memory-1 \
  --payload "local durable memory"

cargo run --bin vanta-cli -- get \
  --db ./quickstart_data \
  --namespace agent/main \
  --key memory-1

cargo run --bin vanta-cli -- list \
  --db ./quickstart_data \
  --namespace agent/main
```

Expected result: `get` prints `local durable memory`, and `list` shows
`memory-1`.

## 4. Install the Python Binding from Source

> **Recommended (no Rust toolchain):** install the published wheel instead:
>
> ```powershell
> python -m venv .venv
> .\.venv\Scripts\Activate.ps1
> python -m pip install --upgrade pip
> pip install vantadb-py==0.9.0
> ```
>
> **Platform matrix** (source of truth: `.github/workflows/release-wheels.yml` →
> `setup` job). **From the next release** the workflow publishes 5 wheels —
> `macosx_*_arm64` (Apple Silicon), `macosx_*_x86_64` (Intel, cross-compiled on an
> arm64 runner), `manylinux_2_28_x86_64`, `manylinux_2_28_aarch64`, `win_amd64` —
> plus a **source distribution** (`*.tar.gz`) that pip builds for every platform
> the wheels don't cover (needs a Rust toolchain: `rustup` + a C linker).
>
> **What PyPI has today** (`vantadb-py==0.9.0`, the latest published release,
> measured 2026-12-06): the 4 older wheels (`macosx_11_0_arm64`,
> `manylinux_2_28_x86_64`, `manylinux_2_28_aarch64`, `win_amd64`), **no sdist
> and no macOS x86_64** — so the pinned install above
> still ends in "No matching distribution found" on an Intel Mac. Use the
> from-source path below (or wait for the next tag) there. See `FIND-945`.
>
> From-source install (contributors):

```bash
python -m venv .venv
source .venv/bin/activate
python -m pip install --upgrade pip maturin pytest
python -m pip install -e ./vantadb-python
```

On Windows PowerShell:

```powershell
python -m venv .venv
.\.venv\Scripts\Activate.ps1
python -m pip install --upgrade pip maturin pytest
python -m pip install -e .\vantadb-python
```

### Alternative: Install from a Pre-built Wheel

If a wheel is available from the GitHub Actions `Python Wheels` workflow or a
GitHub Release, install it directly without needing the Rust toolchain:

```bash
python -m venv .venv
source .venv/bin/activate
pip install --upgrade pip pytest
pip install ./dist/vantadb_py-*.whl   # keep one wheel in dist/ (old builds removed)
```

Wheels are attached to each GitHub Release (`release-wheels.yml`) and built
locally with `maturin build --out dist --manifest-path ./vantadb-python/Cargo.toml`
(`vantadb-python/dist/` when building from that directory).

### Alternative: Install from TestPyPI

When a TestPyPI release is available:

```bash
python -m venv .venv
source .venv/bin/activate
pip install --upgrade pip
pip install --index-url https://test.pypi.org/simple/ --extra-index-url https://pypi.org/simple/ vantadb-py
```

> **Note**: production PyPI carries the latest published release (`0.9.0`,
> verified 2026-10-20) while the repository is at 0.10.0 (`Cargo.toml`) until
> the tag is cut — prefer the published one. TestPyPI is behind (latest
> `0.6.1`) and exists only for pre-release testing. Both registries publish
> via OIDC trusted publishing (no API tokens).

## 5. Search by Vector, Text, and Hybrid Retrieval

Create `quickstart_memory.py`:

```python
import vantadb

db = vantadb.Client("./quickstart_data", memory_limit_bytes=128_000_000)

db.put(
    "agent/main",
    "vector",
    "HNSW vector retrieval works in-process",
    metadata={"kind": "note"},
    vector=[1.0, 0.0, 0.0],
)
db.put(
    "agent/main",
    "text",
    "BM25 lexical retrieval finds durable local memory",
    metadata={"kind": "note"},
    vector=[0.0, 1.0, 0.0],
)
db.put(
    "agent/main",
    "hybrid",
    "Hybrid Retrieval v1 fuses BM25 and vector rankings",
    metadata={"kind": "note"},
    vector=[0.9, 0.1, 0.0],
)

vector_hits = db.search("agent/main", [1.0, 0.0, 0.0], top_k=3)
text_hits = db.search("agent/main", [], text_query="durable memory", top_k=3)
hybrid_hits = db.search(
    "agent/main",
    [1.0, 0.0, 0.0],
    text_query="Hybrid Retrieval",
    top_k=3,
)

print("vector:", [hit.key for hit in vector_hits])
print("text:", [hit.key for hit in text_hits])
print("hybrid:", [hit.key for hit in hybrid_hits])

db.flush()
db.close()
```

> **Windows encoding note:** PowerShell's default code page cannot represent
> UTF-8 — output with accents, arrows, or CJK raises `UnicodeEncodeError` or
> prints as mojibake. Before running any Python example, switch the session to
> UTF-8:
>
> ```powershell
> chcp 65001                        # console output → UTF-8
> $env:PYTHONIOENCODING = "utf-8"   # Python stdout/stderr → UTF-8
> ```
>
> For a single run you can also use `python -X utf8 quickstart_memory.py`.

Run it:

```bash
python quickstart_memory.py
```

## 6. Export and Audit

```bash
cargo run --bin vanta-cli -- export \
  --db ./quickstart_data \
  --namespace agent/main \
  --out ./quickstart-agent-main.jsonl

cargo run --bin vanta-cli -- audit-index \
  --db ./quickstart_data \
  --namespace agent/main \
  --json
```

Expected result: export reports records written, and audit reports
`"passed": true`. On a fresh database audit may report
`"status": "repair_recommended"` until the text index state is built —
run `cargo run --bin vanta-cli -- rebuild-index --db ./quickstart_data`
and re-run audit (verified 2026-09-15: `passed: true` after rebuild).

## 7. Optional: Local Embeddings (`embed-local`)

VantaDB is BYO-vector by default — you pass `vector=[...]` as above. For fully offline use, enable the optional `embed-local` feature (no Ollama, no network):

```bash
# 1. Download the default model (384d, 448 MB ONNX, 919 MB total)
python embeddings/download.py --only multilingual-e5-small

# 2. Run with embed-local (Rust + CLI + MCP + SQL)
cargo run --features embed-local --bin vanta-cli -- --help
VANTADB_EMBEDDING_PROVIDER=local VANTADB_LOCAL_MODEL=embeddings/models/multilingual-e5-small/onnx \
  cargo run --features embed-local --bin vanta-cli -- put --db ./quickstart_data --namespace agent/main --key hello --payload "hola mundo"

# 3. SQL auto-embed now works offline: IQL vector condition `<campo> ~ "hola mundo", min = 0.88` → LocalOnnxProvider
#    (IQL no tiene `VECTOR_SEARCH(...)`: la condición vectorial es el operador `~` con umbral `min`)
# 4. Verify without downloading (CI-friendly)
python embeddings/verify.py --check
```

`embed-local` is **Optional** (not Experimental): `LocalOnnxProvider` via `ort`+`tokenizers` (9 models, default `multilingual-e5-small` 384d, `embeddings/manifest.json` as source of truth, `embed-batch` via `EmbeddingProvider::embed_batch`). See `docs/api/EMBEDDINGS.md` and `docs/user/tutorials/05-embedding-integrations.md` for the full 9-model matrix and the one-model-per-namespace rule.

### If ONNX Runtime or the model does not load

By default (`strict_embeddings = true`), VantaDB **fails closed** with `Error::Embedding`
when local embeddings are selected (`VANTADB_EMBEDDING_PROVIDER=local`) and the ONNX
Runtime library or model weights cannot be loaded — it does not silently invent
synthetic vectors. (Operators who explicitly need non-semantic offline testing must
opt out via `VANTADB_STRICT_EMBEDDINGS=false` / `VANTADB_ALLOW_DUMMY_EMBEDDINGS=true`.)
What to check when local embeddings fail to load:

- **ONNX Runtime missing or incompatible** (native ≥ 1.27 is required): the
  provider logs an explicit `Error::Embedding` diagnostic on stderr
  (`src/llm.rs`, regression-tested by `f100_incompatible_dylib_never_panics`).
  `vanta-cli status` and the MCP `capabilities` tool report the exact embedding
  health state in their `embedding` object.
- **Model files missing**: `vanta-cli status` (and the MCP `capabilities` tool)
  reports the missing model diagnostic — verify with the commands below.

To fix it, re-run the wizard — it installs a native ONNX Runtime ≥1.27 into a
persistent store and sets `ORT_DYLIB_PATH` for the current session (run it in
the same terminal that launches your client or MCP):

```powershell
pwsh scripts/setup-embeddings.ps1
```

Then verify the wiring offline (no download, no network; both commands must
exit 0):

```bash
python embeddings/verify.py --check     # manifest + structure
python embeddings/download.py --check   # manifest/lock validation (wizard contract EMB-11)
```

If both pass and you still see degraded recall, the process running your
client/MCP does not see the session environment the wizard set
(`ORT_DYLIB_PATH`, and `VANTADB_LOCAL_MODEL` for the model path) — re-run the
wizard in that terminal, or export those variables yourself.

## Operational Notes & Troubleshooting

- **Record Attributes (`record.key` & `record.payload`):** Returned records expose `.key` (string) and `.payload` (JSON/dict metadata or stored text string). To obtain the deterministic 128-bit graph node ID for `add_edge`, use `db.memory_node_id(namespace, key)` (a static method on `Client`) or the module-level `vantadb.memory_node_id(namespace, key)`.
- **Path Security (`..` Traversal Rejection):** CLI and MCP file/export commands strictly reject relative paths containing `..` parent traversal components; pass canonical or clean forward relative paths (e.g. `./exports/backup.vanta`).
- **Orphan Lock Recovery:** If a local server process was terminated abruptly and holds the storage lock, call `POST /api/shutdown` (when running) or ensure no stale `vantadb-server` process remains active before reopening the directory in embedded mode.
- **Exclusive Process Lock (`.vanta.lock` vs. IDE MCP Server):** VantaDB acquires an exclusive OS-level file lock (`fs2::FileExt::try_lock_exclusive`, `src/storage/engine/init.rs:262-305`) on `<db_path>/.vanta.lock`. While the IDE MCP server (`vanta-cli server --mcp --db <path>`) is running, opening the same `<path>` in write mode from a local Python, Node.js, or CLI script fails immediately with `VANTADB_BUSY` (`DatabaseBusy`). To avoid lock collisions, point local test scripts at a separate `--db` directory, stop the IDE MCP server temporarily, or route operations through the active MCP server.
- **Pre-allocated Storage Footprint:** VantaDB pre-allocates WAL and storage segments on initialization for zero-allocation write throughput, so a newly initialized database directory consumes several megabytes on disk even with few records.

## Current Boundary

This quickstart covers the production-facing MVP: embedded storage, WAL-backed
recovery, namespaces, metadata-bearing memory records, HNSW vector retrieval,
BM25 text retrieval, Hybrid Retrieval v1, JSONL export, and text-index audit.

> **MVP = embedded memory + WAL + vector/BM25/hybrid + export/import + CLI/Python**

It does not cover IQL/LISP/DQL, MCP, enterprise features, cloud, plugins, or graph database behavior.
Remote Ollama/LLM integration remains an external optional path; the preferred offline path is now `embed-local` (no external service). See `docs/user/operations/EXPERIMENTAL_FEATURES.md` for the full boundary.

> For runnable examples beyond this quickstart, see [examples/](../../examples/README.md) (demo + Colab).
