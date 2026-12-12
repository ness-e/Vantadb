---
title: "Bindings parity matrix (JS surfaces)"
kind: reference
status: active
description:
  "Capability matrix of the three JS surfaces (wasm binding, native binding, TS facade) and the gate
  that keeps their method sets from drifting"
tags: [api, bindings, javascript, parity]
---

# Bindings parity matrix (JS surfaces)

Three surfaces exist for the web area, and they are not three versions of the same thing:

| Surface        | Source                         | Runtime                                   | What it adds                                                                        |
| -------------- | ------------------------------ | ----------------------------------------- | ----------------------------------------------------------------------------------- |
| `vantadb-wasm` | `vantadb/wasm/` (wasm-bindgen) | browser, edge, Deno/Bun, Node (in-memory) | the only browser runtime; OPFS/IndexedDB/worker persistence; `threads-kernel` spike |
| `vantadb-node` | `vantadb/native/` (napi-rs)      | Node >= 18, Electron                      | native fs persistence, `vacuum`, `reopen`, `AbortHandle`, cognitive layer           |
| `vantadb` (TS) | `vantadb/ts/`                  | both, per entrypoint                      | types, the error contract, normalization, the `./native` subpath                    |

## Capability matrix

| Capability                                                              | wasm                                | native                                     | Evidence                                            |
| ----------------------------------------------------------------------- | ----------------------------------- | ------------------------------------------ | --------------------------------------------------- |
| put / get / delete / list / count / supersede / forget / search         | ✅                                  | ✅                                         | wasm `Client`: `put`, `search`… · node `index.d.ts` |
| put_batch                                                               | ✅                                  | ✅                                         | wasm · node                                         |
| search_vector (raw ANN)                                                 | ✅                                  | ❌                                         | wasm d.ts · `BINDINGS_NAMESPACES.md:87`             |
| query IQL                                                               | ✅                                  | ✅                                         | wasm · node `index.d.ts:756`                        |
| parse / generate_snippet                                                | ✅                                  | ❌                                         | wasm                                                |
| explain search                                                          | ✅                                  | ✅                                         | wasm · node                                         |
| recover_archived_nodes                                                  | ✅                                  | ❌                                         | wasm                                                |
| export / import JSONL                                                   | ✅                                  | ❌ (solo `checkpoint_save` = `export_all`) | wasm · node                                         |
| audit / repair / reindex de texto                                       | ✅                                  | ❌                                         | wasm                                                |
| vacuum / versions / getVersion / reopen / searchWithMethod              | ❌                                  | ✅                                         | node `index.d.ts`                                   |
| memory_recall / context_assemble / consolidate / reinforce / checkpoint | ❌                                  | ✅                                         | node `index.d.ts:767-803`                           |
| memory_capture / query_structured / search_batch                        | ❌                                  | ❌                                         | solo el core Python (`docs/wiki/api/python.md:37`)  |
| embed_texts / verify_export_integrity                                   | ⚠️ fail-closed (sin fs ni provider) | ✅ (FIND-1093)                             | `vantadb/ts/src/vantadb.ts` · `native.ts`           |
| Persistencia fs real (fjall/WAL)                                        | ❌                                  | ✅                                         | wasm usa `BackendKind::InMemory` en Node            |
| OPFS / IndexedDB / worker / auto-save                                   | ✅                                  | n/a                                        | `vantadb/wasm/src/{opfs,idb,worker}.rs`             |
| Threads                                                                 | ❌ (spike)                          | ✅ (tokio + rayon)                         | `threads-kernel/`, `vantadb/native/Cargo.toml`        |

## The gate

`dev-tools/check-bindings-parity.mjs` extracts the method names of the three surfaces from their
real sources (`vantadb_wasm.d.ts`, `index.d.ts`, `vantadb.ts` + `native.ts`) and compares them with
the committed snapshot `docs/api/bindings-parity.json`.

```bash
node dev-tools/check-bindings-parity.mjs           # gate: exits 1 on drift
node dev-tools/check-bindings-parity.mjs --update  # rewrite the snapshot after a reviewed change
```

Counts at the snapshot (2026-12-12): **wasm 68 · native 56 · TS 76** members. The TS number is the
union of `Client` (WASM facade), `NativeVantaDB` and the unified `Client` (async runtime contract,
ADR-0069).

The matrix above is the _semantic_ classification (which capability exists where) and is maintained
by hand; the snapshot is the _mechanical_ truth (which method names exist). The gate catches the
drift of the second, and any change to it forces a review of the first.

Known divergences are tracked as `FIND-1091` (search_vector), `FIND-1092` (cognitive layer),
`FIND-1094` (export/import, audit) and `FIND-1095` (documentation drift).
