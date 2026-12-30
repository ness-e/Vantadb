---
title: "Bindings parity matrix (WASM, Node, Python)"
kind: reference
status: active
description:
  "Capability matrix of the three runtime bindings (wasm, native Node, Python) plus the TS facade,
  explicitly declared subsets, and the gate that keeps their method sets from drifting"
tags: [api, bindings, javascript, python, parity]
---

# Bindings parity matrix (WASM, Node, Python)

Three runtime bindings exist (plus the TypeScript facade that unifies the two JS runtimes), and
they are not identical copies of the same surface:

| Surface        | Source                                        | Runtime                                   | What it adds                                                                        |
| -------------- | --------------------------------------------- | ----------------------------------------- | ----------------------------------------------------------------------------------- |
| `vantadb-wasm` | `vantadb/wasm/` (wasm-bindgen)                | browser, edge, Deno/Bun, Node (in-memory) | the only browser runtime; OPFS/IndexedDB/worker persistence; `threads-kernel` spike |
| `vantadb-node` | `vantadb/native/` (napi-rs)                   | Node >= 18, Electron                      | native fs persistence, `vacuum`, `reopen`, `AbortHandle`, cognitive layer           |
| `vantadb-py`   | `vantadb-python/` (PyO3, stub `vantadb_py.pyi`) | Python >= 3.11                          | native fs persistence, batch/raw vector APIs, `memory_capture`, `query_structured`  |
| `vantadb` (TS) | `vantadb/ts/`                                 | WASM + Node, per entrypoint               | types, the error contract, normalization, the `./native` subpath                    |

## Capability matrix (3 runtime bindings)

| Capability                                                              | wasm                                | native (Node)                              | python                                                   | Evidence                                                                 |
| ----------------------------------------------------------------------- | ----------------------------------- | ------------------------------------------ | -------------------------------------------------------- | ------------------------------------------------------------------------ |
| put / get / delete / list / count / supersede / forget / search         | ✅                                  | ✅                                         | ✅ (`get`/`list`/`delete` on `db.memory.*`, AST-012)     | wasm `Client` · `vantadb/native/index.d.ts` · `vantadb_py.pyi`           |
| put_batch / search_multi / graphrag_search                              | ✅                                  | ✅                                         | ✅                                                       | `bindings-parity.json` (all 3)                                           |
| put_batch_raw / search_batch / search_batch_requests                    | ❌ (declared subset)                | ❌ (declared subset)                       | ✅                                                       | `vantadb_py.pyi:198,253,256`                                             |
| search_vector (raw ANN)                                                 | ✅                                  | ✅                                         | ✅ (returns `(node_id, distance)`)                       | `vantadb_wasm.d.ts:776` · `index.d.ts:733` · `vantadb_py.pyi:250`        |
| query IQL                                                               | ✅                                  | ✅                                         | ✅                                                       | all 3                                                                    |
| query_structured                                                        | ❌ (declared subset)                | ❌ (declared subset)                       | ✅                                                       | `vantadb_py.pyi:353`                                                     |
| parse / generate_snippet                                                | ✅                                  | ❌ (deferred, `FIND-443`)                  | ✅                                                       | `vantadb_wasm.d.ts:926,932` · `vantadb_py.pyi:270,354`                   |
| explain search (`explain_memory_search` / `explainSearch`)              | ✅                                  | ✅                                         | ✅                                                       | `vantadb_wasm.d.ts:811` · `index.d.ts:664` · `vantadb_py.pyi:259`        |
| recover_archived_nodes                                                  | ✅                                  | ❌ (declared subset)                       | ✅                                                       | `vantadb_wasm.d.ts:980` · `vantadb_py.pyi:376`                           |
| export_all / import_file (core JSONL)                                   | ✅                                  | ⚠️ via `checkpointSave` / `checkpointLoad` | ✅                                                       | `vantadb_wasm.d.ts:844,850` · `vantadb/native/src/lib.rs:1585,1606` · `vantadb_py.pyi:365,369` |
| export_namespace                                                        | ✅                                  | ✅                                         | ✅                                                       | `vantadb_wasm.d.ts:838` · `index.d.ts:841` · `vantadb_py.pyi:364`        |
| export_namespace_filtered                                               | ✅                                  | ❌ (optional filter on `exportNamespace`)  | ❌ (declared subset)                                     | `vantadb_wasm.d.ts:841` · `index.d.ts:841`                               |
| import_records                                                          | ✅                                  | ✅                                         | ❌ (declared subset)                                     | `vantadb_wasm.d.ts:847` · `index.d.ts:851`                               |
| bulk_import / bulk_import_bytes                                         | ✅                                  | ❌ (declared subset)                       | ✅                                                       | `vantadb_wasm.d.ts:856,861` · `vantadb_py.pyi:370-371`                   |
| audit / repair / reindex de texto                                       | ✅                                  | ✅ (`FIND-1094`)                           | ✅ (`audit_text_index(..., deep=True)`)                  | `vantadb_wasm.d.ts:873-888` · `index.d.ts:857-876` · `vantadb_py.pyi:359-361` |
| flush / compact_wal / compact_layout / purge_expired / rebuild_index    | ✅ (no real FS durability in WASM)  | ✅                                         | ✅                                                       | `vantadb/wasm/src/lib.rs:1854-1874` · `vantadb/native/src/lib.rs:490,1053-1064` · `vantadb-python/src/lib.rs:2643-2663` |
| versions / get_version / vacuum / reopen / searchWithMethod             | ❌ (no real FS / subset)            | ✅                                         | ❌ (declared subset)                                     | `vantadb/native/src/lib.rs:408,972,982,1015,1128` · `index.d.ts:496,669-681,722` |
| memory_recall                                                           | ❌ (declared subset)                | ✅                                         | ✅                                                       | `index.d.ts:799` · `vantadb_py.pyi:297`                                  |
| memory_capture                                                          | ❌ (declared subset)                | ❌ (declared subset)                       | ✅                                                       | `vantadb_py.pyi:296`                                                     |
| context_assemble / memory_consolidate / memory_reinforce                | ❌ (no real FS / subset)            | ✅                                         | ❌ (declared subset)                                     | `vantadb/native/src/lib.rs:1447,1531,1563` · `index.d.ts:809-823`        |
| checkpoint_save / checkpoint_load                                       | ❌ (use `export_all`/`import_file`) | ✅ (wrappers over `export_all`/`import_file`) | ❌ (use `export_all`/`import_file`)                   | `vantadb/native/src/lib.rs:1585,1606` · `index.d.ts:829,835`             |
| code_index                                                              | ❌ (no host FS)                     | ✅                                         | ✅                                                       | `index.d.ts:788` · `vantadb_py.pyi:278`                                  |
| embed_texts / verify_export_integrity                                   | ⚠️ fail-closed (sin fs ni provider) | ✅ (`FIND-1093`)                           | ✅                                                       | `vantadb/ts/src/vantadb.ts` · `index.d.ts:883,890` · `vantadb_py.pyi:366-367` |
| embedding_health / hardware_profile                                     | ❌ (declared subset)                | ❌ (declared subset)                       | ✅                                                       | `vantadb_py.pyi:350,368`                                                 |
| operational_metrics                                                     | ✅                                  | ❌ (deferred, `FIND-443`)                  | ✅                                                       | `vantadb_wasm.d.ts` · `vantadb_py.pyi:351`                               |
| remove_edge                                                             | ✅                                  | ✅                                         | ❌ (declared subset)                                     | `vantadb_wasm.d.ts:971` · `index.d.ts:614`                               |
| graph_degree / graph_filtered_traversal                                 | ✅                                  | ✅                                         | ⚠️ named `graph_degree_centrality` / `graph_bfs_filtered` | `vantadb_wasm.d.ts:1002,1013` · `index.d.ts:645,657` · `vantadb_py.pyi:323,343` |
| graph_page_rank                                                         | ❌ (declared subset)                | ❌ (deferred, `FIND-443`)                  | ✅                                                       | `vantadb_py.pyi:336`                                                     |
| Persistencia fs real (fjall/WAL)                                        | ❌                                  | ✅                                         | ✅                                                       | wasm usa `BackendKind::InMemory` en Node                                 |
| OPFS / IndexedDB / worker / auto-save                                   | ✅                                  | n/a                                        | n/a                                                      | `vantadb/wasm/src/{opfs,idb,worker}.rs`                                  |
| Threads                                                                 | ❌ (spike)                          | ✅ (tokio + rayon)                         | ✅ (`py.detach` + Rust engine)                           | `threads-kernel/`, `vantadb/native/Cargo.toml`, `vantadb-python/src/lib.rs` |

## Declared subsets and rationale

- **WASM (no real host filesystem / no native threads):** filesystem-oriented operations are **not**
  ported to WASM — `versions`, `get_version`, `vacuum`, `reopen`, `memory_consolidate`,
  `memory_reinforce`, `context_assemble`, `checkpoint_save`/`checkpoint_load`, `code_index`,
  `embed_texts`, `verify_export_integrity`, `hardware_profile`. Browser persistence uses
  OPFS/IndexedDB/worker (`save`/`load`/`save_idb`/`load_idb`/auto-save). `flush` and `compact_wal`
  exist for API compatibility but do not provide host-FS durability in the browser.
- **Node (`vantadb/native/`):** `checkpointSave` and `checkpointLoad` are thin wrappers over
  `engine.export_all` and `engine.import_file` (`vantadb/native/src/lib.rs:1585,1606`).
  `exportNamespace` accepts an optional metadata filter directly (no separate
  `export_namespace_filtered`). `generate_snippet`, `operational_metrics`, and `graph_page_rank`
  remain deferred per `FIND-443` (`BINDINGS_NAMESPACES.md`). `VacuumReport` does not derive
  `Serialize`, so Node builds its JSON manually (`vantadb/native/src/lib.rs:1017-1026`).
- **Python (`vantadb-python/`):** `get`, `list`, and `delete` live on `db.memory.*` (AST-012);
  `export_all`/`import_file` cover the same core calls as Node's `checkpointSave`/`checkpointLoad`;
  `audit_text_index(deep=True)` covers `audit_text_index_deep`; `graph_degree_centrality` and
  `graph_bfs_filtered` correspond to `graph_degree` and `graph_filtered_traversal`. Methods
  currently absent on Python (`versions`, `get_version`, `vacuum`, `reopen`, `search_with_method`,
  `context_assemble`, `memory_consolidate`, `memory_reinforce`, `remove_edge`, `import_records`,
  `export_namespace_filtered`) are explicitly declared as a subset pending concrete consumer need.

## The gate

`dev-tools/check-bindings-parity.mjs` extracts the member names of the four surfaces from their
committed declaration sources (`vantadb_wasm.d.ts`, `index.d.ts`, `vantadb.ts` + `native.ts` +
`client.ts`, and `vantadb-python/vantadb_py/vantadb_py.pyi` across `Client` and its 4 sub-client
classes) and compares them with the committed snapshot `docs/api/bindings-parity.json`.

```bash
node dev-tools/check-bindings-parity.mjs              # gate: exits 1 on drift
node dev-tools/check-bindings-parity.mjs --update     # rewrite the snapshot after a reviewed change
node dev-tools/check-bindings-parity.mjs --self-test  # parser & drift logic self-test
```

Counts at the snapshot (2026-12-25, `FIND-1136`): **wasm 68 · native 56 · TS 76 · python 63**
members. The TS number is the union of `Client` (WASM facade), `NativeVantaDB` and the unified
`Client` (async runtime contract, ADR-0069). The Python number is the union of `Client` (including
`get memory|graph|system|wiki`) and the 4 sub-client stub classes (adding `get`, `list`, `delete`).
`scripts/docs/check-doc-examples.mjs` remains compatible because `TS_ROOTS` selects only `ts`,
`wasm`, and `native`.

The matrix above is the _semantic_ classification (which capability exists where) and is maintained
by hand; the snapshot is the _mechanical_ truth (which member names exist). The gate catches drift
of the second, and any change to it forces a review of the first.

Known divergences are tracked as `FIND-1091` (search_vector — landed in native), `FIND-1092`
(cognitive layer), `FIND-1094` (export/import, audit — landed in native) and `FIND-1095`
(documentation drift).

> **Note:** `docs/api/bindings.md` no longer exists in this repository, and `docs/api/` contains
> zero references to the obsolete `vantadb-node/src/lib.rs` path (verified in `FIND-1136`).
