---
title: Vanta Studio (desktop app)
kind: index
status: active
description: What the Vanta Studio desktop app is, how to run it today, and where the installation, surface-by-surface and troubleshooting guidance lives
tags: [desktop, user]
---

# Vanta Studio (desktop app)

Vanta Studio is the desktop console for a VantaDB database: a Tauri v2 window (Rust shell +
React frontend) that inspects and operates a database from your own machine.

> **Status: pre-release, run from source.** There is no public installer and no update
> channel yet — both are tracked in
> [the roadmap](../../dev/desktop/plans/ROADMAP.md) (Phase 1 and Phase 9). Everything below
> builds from a clone.

## What it runs against

The same UI speaks to three backends, selected automatically at start-up:

| Mode | Backend | Persistence | Use it for |
|---|---|---|---|
| **Native embedded** (default in the desktop app) | the `vantadb` crate compiled into the shell | a directory you choose | single-user desktop work, maximum speed |
| **HTTP server** | a running `vantadb-server` / `vanta-cli server` over `/api/v2/*` | server-side | a remote or shared database, Bearer auth |
| **WASM + OPFS** | the engine compiled to WebAssembly inside the WebView | OPFS (IndexedDB fallback) | a zero-install browser build, offline demos |

## Run it

```bash
cd desktop
npm install

npm run tauri dev      # the desktop app (embedded engine)
npm run dev            # browser console against a local `vanta-cli server` on :8090
npm run build:wasm     # standalone browser build (needs a wasm-pack build first)
```

Prerequisites, the full script list and the transport details are in
[`desktop/README.md`](../../../desktop/README.md).

## What you can do today

| Surface | Today |
|---|---|
| Overview | counts per namespace, KPI cards, operational metrics, audit tail |
| Records (Memorias) | virtualised grid with cursor pagination, column sort/filter, metadata filter builder, multi-select batch actions, inspector with General/Metadata/Vector/Payload tabs and version history |
| Search | hybrid (BM25 + vector + RRF) retrieval lens with score bars and an IQL console |
| Graph | BFS/DFS/degree traversals rendered in a 3D canvas |
| Space | 2D UMAP projection of embeddings |
| Memory | scenes, persona, skills, generation log |
| Indexes | health of HNSW / BM25 / WAL (read-only) |
| Import / export | CSV, JSON, JSONL and `.vdbdump`, drag-and-drop or paste, with a confirmation step |
| Trash | soft-delete with restore and undo |
| Settings | connection profiles (native path / server + Bearer), search defaults, language (ES/EN) |

Maintenance operations (rebuild, vacuum, snapshots), threads, dreams, wiki ingest, skills
editing and MCP key management are **engine capabilities with no UI yet** — see the parity
table in [the redesign](../../dev/desktop/plans/REDESIGN.md).

## Keyboard

| Shortcut | Action |
|---|---|
| `Ctrl/Cmd + K` | command palette |
| `Ctrl/Cmd + Z` | undo the last trash operation |
| `Esc` | close the palette, dialog or drawer |

## Deep links

The app registers the `vanta://` scheme. `vanta://open/<namespace>/<key>` opens a record;
`vanta://open/<namespace>` opens a namespace. Deep links are validated before use.

## Troubleshooting

- **Blank window in a browser build** — the console needs a backend it can reach. Start
  `vanta-cli server` on `:8090` (the dev proxy in `desktop/vite.config.ts` forwards `/api`
  there) or run the Tauri app for the embedded engine.
- **"Generar vector local" returns meaningless similarities** — the build was made without
  `--features embed-local`, so the command falls back to a deterministic hash vector. Rebuild
  with the feature to get real ONNX embeddings.
- **The suite fails with a missing `vantadb-wasm/pkg`** — fixed: the tests now resolve the
  module through a stub. Building the wasm package is only needed for `npm run build:wasm`.
- More failure modes: [troubleshooting](../../user/troubleshooting.md).

## Related documents

- [Desktop engineering index](../../dev/desktop/README.md) — audit, redesign, design system,
  roadmap
- [Competitive research](../../dev/desktop/research/README.md)
- [Architecture decisions](../../dev/architecture/adr/) — ADR-0026/0027/0028 cover the Studio's
  REST dashboard, WASM/OPFS close-out and core decay
