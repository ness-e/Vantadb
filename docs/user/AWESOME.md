---
title: "Awesome VantaDB"
kind: howto
status: active
description: "Curated index of verified VantaDB SDKs, framework adapters, Rust providers, MCP server, agent skills, demos, benchmarks, and migration guides"
tags: [vantadb, ecosystem, community, awesome]
---

# Awesome VantaDB

Curated list of verified SDKs, runtimes, adapters, providers, demos, benchmarks, and documentation in this repository. Only shipped or in-repo artifacts are listed here — retired Python twins (`integrations/openai`, `integrations/ollama`) are intentionally omitted.

## Core Engine & Runtimes

- [`vantadb`](../api/EMBEDDED_SDK.md) — Embedded Rust database and hybrid retrieval engine (HNSW, BM25, RRF, graph, IQL, WAL, optional encryption) plus `vanta-cli`.
- [`vantadb-py`](../api/PYTHON_SDK.md) — Python bindings built with PyO3 (`abi3-py311`) and zero-overhead `PyBuffer` ingestion.
- [`vantadb` (TypeScript / Node / WASM)](../api/BINDINGS_NAMESPACES.md) — Unified JS/TS package bundling the WebAssembly build and native napi-rs bindings (`vantadb-node`).
- [`vantadb-server`](../api/HTTP_API.md) — HTTP/REST and MCP server binary (OpenAPI spec in [openapi.yaml](../api/openapi.yaml)).
- [`vantadb-mcp`](../api/MCP.md) — Model Context Protocol server library embedded in `vantadb-server --mcp` (90 listed tools in `full` profile; 105 defined).
- [`vanta-memory`](../api/MEMORY_INTERCHANGE_FORMAT.md) — Memory governance and lifecycle library (`EXPERIMENTAL`, prepared for `v0.10.0` crates.io bootstrap).
- [`vanta-proxy`](../api/PROXY.md) — Transparent LLM wire proxy for OpenAI Chat, Anthropic Messages, and Responses API (scheduled for `v0.10.0` publication per owner decision).

## Framework Adapters (PyPI)

Documented in [FRAMEWORKS.md](./FRAMEWORKS.md) and [`integrations/README.md`](../../integrations/README.md):

- **LangGraph / LangChain:** `vantadb-langchain` ([README](../../integrations/langchain/README.md)) — `VantaDBCheckpointer`, `VantaDBStore`, `VantaDBVectorStore`.
- **CrewAI:** `vantadb-crewai` ([README](../../integrations/crewai/README.md)) — `VantaDBMemoryBackend`, `VantaDBTool`.
- **DSPy:** `vantadb-dspy` ([README](../../integrations/dspy/README.md)) — `VantaDBRetriever`.
- **Haystack:** `vantadb-haystack` ([README](../../integrations/haystack/README.md)) — `VantaDBDocumentStore`.
- **LlamaIndex:** `vantadb-llamaindex` ([README](../../integrations/llamaindex/README.md)) — `VantaDBVectorStore`.
- **Mem0:** `vantadb-mem0` ([README](../../integrations/mem0/README.md)) — `VantaDBVectorStore`.
- **Letta:** `vantadb-letta` ([README](../../integrations/letta/README.md)) — `VantaDBVectorStore`.

## Rust Providers (PyPI, `EXPERIMENTAL`)

- **`vantadb-openai`** ([README](../../providers/openai/README.md)) — Rust-backed OpenAI vector store provider.
- **`vantadb-ollama`** ([README](../../providers/ollama/README.md)) — Rust-backed Ollama embedding vector store provider.
- **`vantadb-litellm`** ([README](../../providers/litellm/README.md)) — Rust-backed LiteLLM provider.

## Agent Skills

- [`skills/vantadb`](../../skills/vantadb/SKILL.md) — Embedded memory and hybrid search skill bundle.
- [`skills/vantadb-mcp`](../../skills/vantadb-mcp/SKILL.md) — MCP server integration skill bundle (profiles, tool catalog, resources, prompts).

## Examples & Demos

Full catalogue in [`examples/README.md`](../../examples/README.md):

- **Rust:** `basic`, `hybrid`, `graphrag`, `concurrent` (`cargo run --example <name>`).
- **Python:** `agent_memory.py`, `autogen_memory.py`, `crewai_memory.py`, `dspy_retriever.py`, `haystack_documentstore.py`, `langchain_ollama_rag.py`, `langgraph_checkpoint.py`, `mem0_integration.py`, `semantic_kernel_memory.py`, plus the [LangGraph dev-to-prod demo](../../examples/langgraph_dev_to_prod/README.md) and Colab quickstart notebook (`examples/colab/vantadb_quickstart.ipynb`).
- **TypeScript:** `langchain-rag.mjs`, `llamaindex-rag.mjs`, `vercel-ai-memory.mjs` (in `vantadb/ts/examples/`).

## Benchmarks & Comparisons

- [BENCHMARKS.md](./operations/BENCHMARKS.md) — Reproducible latency, recall, concurrency, and memory measurements with exact commands and scope.
- [COMPARISON.md](./COMPARISON.md) — Feature and architecture comparison against peer vector/memory systems.
- [PUBLIC SURFACE MANIFEST](../api/SURFACE_MANIFEST.md) — Generated inventory of every public surface, version, and distribution channel.

## Getting Started & Migration Guides

- [Quickstart](./QUICKSTART.md) — 60-second setup.
- [Getting Started](./guide/getting-started.md) — Verified Python API walkthrough.
- [Migrating from Mem0](./tutorials/migrating-from-mem0.md)
- [Migrating from Zep](./tutorials/migrating-from-zep.md)
- [Migrating from Letta](./tutorials/migrating-from-letta.md)
