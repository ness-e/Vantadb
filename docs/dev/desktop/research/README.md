---
title: Desktop Competitive Research
kind: index
status: active
description: Three independent research reports on the desktop UX of vector databases, graph/data clients and local-AI apps, plus the 2026 desktop engineering standards they converge on
tags: [desktop, research, index]
---

# Desktop Competitive Research

Commissioned 2026-10-29 to answer one question: **what does a professional desktop console for
a hybrid vector + graph + full-text engine look like in 2026, and where is the open lane?**

Three parallel investigations, ~36 000 words, ~200 primary sources (vendor docs, changelogs,
GitHub issue trackers and community threads — not marketing pages).

| Report | Scope | Key finding |
|---|---|---|
| [01 — Vector DB desktop UX](01-vector-db-desktop-ux.md) | 13 products: Attu, Qdrant, Weaviate, Chroma, Pinecone, LanceDB, Vespa, Atlas, Kibana, Redis Insight, Typesense, pgvector/Supabase + the OSS "vector explorer" ecosystem | Navigation anchors on **connections**, not resources; the market is converging on one switchable playground; **score-per-result, saved queries and import dry-run are still missing almost everywhere** |
| [02 — Graph & DB GUI UX](02-graph-and-db-gui-ux.md) | 20 products: Neo4j Browser/Bloom/Aura, Memgraph Lab, FalkorDB, ArangoDB, Surrealist, Kùzu, Ratel, TigerGraph, Cosmos, DBeaver, DataGrip, Compass, Studio 3T, Redis Insight, pgAdmin, Beekeeper | Explorers optimise for discovery, DB IDEs for precision; **nobody lets you flip a result between graph/table/JSON without re-running and losing selection**; the #1 complaint is latency, not features |
| [03 — Local AI apps & desktop standards](03-local-ai-and-desktop-standards.md) | 20 products: LM Studio, AnythingLLM, Jan, Msty, Cherry, Chatbox, Open WebUI, LibreChat, Ollama, RAGFlow, Dify, Khoj, Reor, Pieces, Mem0, Zep/Graphiti, Obsidian, Cursor, Claude Desktop, Raycast/Warp + Tauri/WinUI/HIG/WCAG standards | Chat-first IA hides the engine; **RAGFlow is the only mature ingestion UX**; Graphiti has the temporal model nobody productised; standards distilled with numbers (28 pt titlebar, 32 px Windows caption, ≤1200 ms first paint, 80–240 ms motion) |

## The three conclusions the design is built on

1. **The explainability surface is empty in every product.** No tool shows, per result, which
   terms matched, which vector neighbourhood, which graph hop, which filter excluded the
   neighbours, and how long each stage took. Vanta has the engine features (`explain`,
   per-term BM25, RRF ranks) and no UI for them.
2. **Nobody owns both halves of the category.** The richest local-AI desktop apps have the
   weakest retrieval transparency; the best retrieval UX lives in self-hosted web platforms
   with poor desktop craft. A Tauri app with Rust-side streaming and honest latency can own
   both.
3. **Hybrid engines break every conventional IA.** Vector tools have no graph, graph tools have
   no vectors, RAG tools have no memory model. The IA has to be derived from Vanta's four
   primitives (vector, BM25, graph, memory), not copied from any one competitor.

Those conclusions produced [plans/REDESIGN](../plans/REDESIGN.md) §1 and §3, and the
"deliberately do not build" list in §7.

## Method note

Each report states its own scope, marks what is shipped vs partial vs absent, and separates
**must-have** (industry standard) from **should-have** (expected) from **differentiator**.
Complaints were sourced from issue trackers and community threads on purpose: the failure modes
are more actionable than the feature lists.
