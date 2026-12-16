---
title: "FIND-326 — superficie de embeddings en el SDK de TypeScript"
kind: task
status: completed
description: "TS SDK gana embedTexts + embeddingHealth con el mismo envelope que Python/MCP; resolucion opcional del primitivo nativo y DbError NOT_SUPPORTED con el simbolo exacto mientras vantadb-node no lo exponga. Nunca fabrica vectores."
tags: [vantadb, sdk, typescript, embeddings, emb-13]
---

# FIND-326

## Metadata

- **Estado:** ✅ COMPLETED (superficie/contrato/errores cerrados; primitivo nativo bloqueado — ver Blocker)
- **Medición:** `grep -c "embedTexts\|embeddingHealth\|embed_texts" vantadb-ts/src` → antes: 0 · después: `Client.embedTexts` + `Client.embeddingHealth` + `db.system.*` · `npx vitest run` → 437/437 PASS (incluye 8 casos nuevos) · `npx tsc --noEmit` → limpio
- **Origen:** análisis embeddings 2026-10-10 (gap bindings TS)
- **Tier de review:** adversarial (`vantadb-ts/src/**`)

## Premisa (re-verificada en HEAD)

0 hits de embeddings en `vantadb-ts/src/` y `vantadb-node/src/lib.rs`. **Confirmada.**

## Diseño (el mismo de FIND-325, replicado)

Misma firma, misma semántica y mismo envelope EMB-13:
`{embeddings, model, dim, dimensions, count, fallback, warning?}`; `fallback`
siempre con `warning`; nunca vectores deterministas silenciosos; validación
1..=128 / no vacío / sin NUL antes de tocar el binding.

Como el primitivo vive en `vantadb-node` (fuera de zona), el SDK resuelve el
método **opcionalmente** (`_optionalPrimitive("embed_texts")`): si el binding lo
expone, lo usa; si no, lanza `DbError(VANTADB_NOT_SUPPORTED)` nombrando el
símbolo exacto. Cero vectores fabricados.

## Cambio

- `vantadb-ts/src/types.ts`: `EmbedTextsResult`, `EmbeddingHealth`,
  `ExportIntegrityVerification` (FIND-310), documentados con el contrato.
- `vantadb-ts/src/vantadb.ts`: `embedTexts`, `embeddingHealth`,
  `verifyExportIntegrity`; helper `_optionalPrimitive`; `MAX_EMBED_BATCH = 128`;
  los tres reenviados en la interfaz `SystemClient` y su objeto lazy.
- `vantadb-ts/src/__tests__/find326-embeddings.test.ts`: 8 casos.

## Test (RED → GREEN)

Vitest: batch vacío / >128 / item vacío (VALIDATION_ERROR), fail-closed
(NOT_SUPPORTED con el nombre del primitivo), cliente cerrado, y presencia en
`db.system.*`. RED = `db.embedTexts is not a function`; GREEN tras implementar.

## Verification

- `npx tsc --noEmit` — ✅
- `npx vitest run` — ✅ 437/437 (29 archivos)
- `cargo clippy -p vantadb --all-targets --features cli -- -D warnings` — ✅
- `cargo fmt --check` — ✅

## Blocker (decisión del owner)

**Corrección del review (H2):** `vantadb-ts` `Client` envuelve el binding **WASM**
(`vantadb-ts/src/vantadb.ts:1,185` → `WasmClient`), y el build WASM es LLM-free
(FIND-255). El camino nativo es `NativeVantaDB` (`vantadb-ts/src/native.ts`, que
sí habla con `vantadb-node`). Ambas superficies existen y fallan cerrado hoy:

1. `Client.embedTexts` / `Client.embeddingHealth` → `VANTADB_NOT_SUPPORTED`
   con el remedio (`vantadb/native`); el WASM nunca va a servir embeddings.
2. `NativeVantaDB.embedTexts` / `.embeddingHealth` (agregados en este cambio)
   forwardean a `embed_texts` / `embedding_health` del addon y fallan cerrado
   mientras no existan. Símbolos exactos que faltan, en `vantadb-node`:
   `#[napi] pub fn embed_texts(&self, texts: Vec<String>) -> napi::Result<Value>`
   y `#[napi] pub fn embedding_health(&self) -> napi::Result<Value>`, con
   `vantadb-node/Cargo.toml` compilando `vantadb/embed-local` (EGO-07).

Los dos símbolos son de un crate **fuera de la zona de este grupo**: no se
agregaron. `vantadb-wasm` no aplica por diseño (FIND-255).

## Review (P2-01)

- **Reviewer:** `vanta-review` (agente distinto, contexto fresco) - **Veredicto:** `changes-required` -> atendido.
- **Hallazgos incorporados:** C1 (2 tests asertaban 84 tools -> 85; `mcp_tests.rs` + `adr_bugfix_mcp_tests.rs`, re-corridos PASS), H1 (el export del CLI pasaba a materializar la base entera: `write_export_file` ahora pagina de a 500, con test de 1200 registros), M1 (el `..` del CLI ahora lo rechaza el SDK: declarado abajo), M2 (`validate_safe_path` + `is_file()` en el tool MCP), M3 (sin `op_gate` en `embed_texts`), M4 (aserción de envelope en TS), M5 (`model` = provider realmente construido), M6 (test de scratch borrado), L1/L2/L3/L4/L6.
- **Deuda declarada (fila propia, no bloquea):** L5 (el envelope documentado en EMBEDDINGS.md omite `truncated`/`next_cursor`/`total_texts` de MCP), L7 (drift previo del catálogo `vanta://tools/catalog` en `bulk_import_file`/`bulk_import_stream`), M4-parcial (falta el test de forwarding positivo en TS: `inner` es privado y no hay primitivo real contra el cual engancharlo).
