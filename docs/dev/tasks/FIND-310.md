---
title: "FIND-310 — verify_export_integrity en bindings/MCP + cmd_export vía SDK"
kind: task
status: completed
description: "verify_export_integrity expuesto en Python (Client + db.system + stub) y como tool MCP (perfil Full); cmd_export delega en export_namespace/export_all (borra ~70 lineas duplicadas). TS fail-closed hasta que vantadb-node exponga el primitivo."
tags: [vantadb, sdk, mcp, python, typescript, memg-15]
---

# FIND-310

## Metadata

- **Estado:** ✅ COMPLETED (Python + MCP + refactor CLI; TS bloqueado por zona — ver Blocker)
- **Medición:** `grep -c verify_export_integrity` sobre la superficie → antes: 0 en `vantadb-python/src/**`, 0 en `vantadb-mcp/src/**`, 0 en `vantadb-ts/src/**`; después: Python `Client.verify_export_integrity` (+ `system`), MCP tool `verify_export_integrity` (perfil Full), TS `verifyExportIntegrity` (fail-closed, ver Blocker). `src/cli_handlers/data.rs::cmd_export` 177 → 107 líneas (write path duplicado eliminado).
- **Origen:** MEMG-15 (master-plan 0.9.0, Task 61) · slice 2026-10-05
- **Tier de review:** adversarial (`src/sdk/**`, `vantadb-*/src/**`)

## Premisa (re-verificada en HEAD)

`Embedded::verify_export_integrity` (`src/sdk/serialization/impl_export.rs:393`)
+ `ExportManifest`/`ExportIntegrityVerification` existen solo en el SDK Rust;
`vantadb-python/src/lib.rs` no tenía el método y `vantadb-mcp` no tenía tool.
`cmd_export` (`src/cli_handlers/data.rs:20-177`) reimplementaba paginación +
serialización JSONL + sha256 + manifest. **Confirmada.**

## Cambio

1. **Python** — `Client.verify_export_integrity(path) -> dict` (GIL liberado,
   `py.detach`), helper `export_verification_to_pydict`; expuesto también vía
   `db.system.*` (`forward_to_db!`) y declarado en `vantadb_py.pyi` (Client +
   SystemClient). Stub drift arreglado de paso: `graphrag_search` declaraba 3 de
   5 parámetros (drift pre-existente, `test_stub_drift.py` rojo).
2. **MCP** — tool `verify_export_integrity` (read-only, perfil Full, junto a
   `export`/`import`): valida `path`, devuelve el JSON del
   `ExportIntegrityVerification`; errores de dominio como `error_content_vanta`.
   Documenta el límite declarado: el `export` inline no lleva sidecar.
3. **CLI** — `cmd_export` delega en `export_namespace`/`export_all`; se borran
   ~70 líneas de write path duplicado y el re-export
   `sdk::serialization::write_export_manifest` (quedaba sin uso). UX preservada:
   export vacío sigue avisando sin crear archivo (guard previo intacto).
4. **TS** — `verifyExportIntegrity(path)` + tipo `ExportIntegrityVerification`,
   fail-closed `VANTADB_NOT_SUPPORTED` mientras el binding no exponga el
   primitivo (ver Blocker).

## Test (RED → GREEN)

- `vantadb-python/tests/test_find310_export_integrity.py` — 4 casos (ok,
  tamper→mismatch, sin sidecar→no_manifest, archivo inexistente). El método no
  existía antes (AttributeError), así que el archivo entero era RED.
- `vantadb-mcp/tests/test_verify_export_integrity.rs` — tool listado en Full,
  export real verificado `ok`, tamper → `mismatch`.
- `tests/cli_tests.rs::test_cmd_export_and_import` +
  `test_cmd_export_writes_integrity_manifest` (el SDK verifica el export del
  CLI) — 2/2 PASS tras el refactor.

## Verification

- `cargo nextest run -p vantadb-mcp --test test_verify_export_integrity` — ✅
- `cargo nextest run -p vantadb --test cli_tests --features cli --ignore-default-filter -E 'test(test_cmd_export)'` — ✅ 2/2
- `vantadb-python`: `pytest tests/test_find310_export_integrity.py tests/test_stub_drift.py` — ✅ 16/16
- `cargo clippy -p vantadb --all-targets --features cli -- -D warnings` — ✅
- `cargo clippy -p vantadb_py --all-targets -- -D warnings` — ✅
- `cargo clippy -p vantadb-mcp --all-targets -- -D warnings` — ✅
- `cargo fmt --check` — ✅
- `vantadb-ts`: `npx tsc --noEmit` — ✅ · `npx vitest run` — ✅ 437/437

## Blocker (decisión del owner)

`vantadb-ts` no puede ejecutar la verificación de verdad. **Corrección del
review (H2):** `Client` (`vantadb-ts/src/vantadb.ts:1,185`) envuelve el binding
**WASM** (`WasmClient`), no `vantadb-node` — el adaptador nativo es
`NativeVantaDB` (`vantadb-ts/src/native.ts`, que sí llama `vantadb-node`). Por
eso hay dos superficies y ninguna funciona todavía:

1. `Client.verifyExportIntegrity` → `VANTADB_NOT_SUPPORTED` siempre: el build
   WASM no escribe sidecar (y no puede verificar uno).
2. `NativeVantaDB.verifyExportIntegrity` (agregado en este cambio) falla cerrado
   hasta que `vantadb-node` exponga
   `#[napi] pub fn verify_export_integrity(&self, path: String) -> napi::Result<Value>`
   sobre `VantaDb`.

Decisión del owner: si el objetivo es "TS puede verificar", el primitivo va a
`vantadb-node` (crate fuera de la zona de este grupo) y `NativeVantaDB` lo
forwardea sin más cambios; el `Client` WASM no es la vía.

## Cambio de comportamiento declarado (review M1)

`cmd_export` ahora delega en el SDK, así que `--out` pasa por
`resolve_export_path`: se rechazan componentes `..` y se respeta
`VANTADB_EXPORT_BASE_DIR` (antes no). El guard de export vacío se conserva
(warning, sin archivo), igual que el formato de la salida `--json`.

## Invariantes

- `no_manifest` nunca se reporta como `ok`.
- El export del CLI sigue produciendo un sidecar que el SDK verifica.

## Review (P2-01)

- **Reviewer:** `vanta-review` (agente distinto, contexto fresco) - **Veredicto:** `changes-required` -> atendido.
- **Hallazgos incorporados:** C1 (2 tests asertaban 84 tools -> 85; `mcp_tests.rs` + `adr_bugfix_mcp_tests.rs`, re-corridos PASS), H1 (el export del CLI pasaba a materializar la base entera: `write_export_file` ahora pagina de a 500, con test de 1200 registros), M1 (el `..` del CLI ahora lo rechaza el SDK: declarado abajo), M2 (`validate_safe_path` + `is_file()` en el tool MCP), M3 (sin `op_gate` en `embed_texts`), M4 (aserción de envelope en TS), M5 (`model` = provider realmente construido), M6 (test de scratch borrado), L1/L2/L3/L4/L6.
- **Deuda declarada (fila propia, no bloquea):** L5 (el envelope documentado en EMBEDDINGS.md omite `truncated`/`next_cursor`/`total_texts` de MCP), L7 (drift previo del catálogo `vanta://tools/catalog` en `bulk_import_file`/`bulk_import_stream`), M4-parcial (falta el test de forwarding positivo en TS: `inner` es privado y no hay primitivo real contra el cual engancharlo).
