---
title: "FIND-240 — bulk_import* sugiere import_file ante un export JSONL"
kind: task
status: completed
description: "bulk_import_stream ahora agrega al error de magic un hint que nombra import_file cuando el input empieza con `{` (export JSONL de export_all/export_namespace). Prefijo de error intacto; test RED->GREEN del mensaje."
tags: [vantadb, sdk, dx, bulk-import]
---

# FIND-240

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run -p vantadb --lib -E 'test(bulk_import)'` → pre-fix `invalid magic bytes: expected VDBJSON\n, got "{\"namesp"` (sin pista) → post-fix el mismo prefijo + `— this looks like a JSONL export (one object per line, export_all/export_namespace output); import it with import_file instead of bulk_import` · 6/6 PASS
- **Origen:** FIND-239 (docs DX post-validación v0.8.0)
- **Tier de review:** adversarial (`src/sdk/**`)

## Premisa (re-verificada en HEAD)

`src/sdk/api/memory.rs:3525-3533` (`bulk_import_stream`, cabecera): un export JSONL
de `export_all`/`export_namespace` empieza en `{`, por lo que el `read_exact(&mut
magic[8])` lee `{"namesp` y el error solo nombra el magic esperado. Python
(`bulk_import_bytes`, `vantadb-python/src/lib.rs:1982`) y `bulk_import_file`
heredan el mismo mensaje. **Confirmada.**

## Cambio

`src/sdk/api/memory.rs`: el `reason` agrega el hint cuando el primer byte es `{`:
nombra `import_file` (el inverso del export) sin alterar el prefijo de error
existente (`AUD-046`/contrato de mensaje preservado).

## Test (RED → GREEN)

`src/sdk/api.rs::test_bulk_import_stream_jsonl_export_hints_import_file` —
falló antes del fix (assert de `import_file` sobre el reason) y pasa después.
`test_bulk_import_stream_invalid_magic` (que solo asserta `field`) sigue verde.

## Verification

- `cargo nextest run -p vantadb --lib -E 'test(bulk_import)'` — ✅ 6/6
- `cargo clippy -p vantadb --all-targets --features cli -- -D warnings` — ✅
- `cargo fmt --check` — ✅

## Review (P2-01)

- **Reviewer:** `vanta-review` (agente distinto, contexto fresco) - **Veredicto:** `changes-required` -> atendido.
- **Hallazgos incorporados:** C1 (2 tests asertaban 84 tools -> 85; `mcp_tests.rs` + `adr_bugfix_mcp_tests.rs`, re-corridos PASS), H1 (el export del CLI pasaba a materializar la base entera: `write_export_file` ahora pagina de a 500, con test de 1200 registros), M1 (el `..` del CLI ahora lo rechaza el SDK: declarado abajo), M2 (`validate_safe_path` + `is_file()` en el tool MCP), M3 (sin `op_gate` en `embed_texts`), M4 (aserción de envelope en TS), M5 (`model` = provider realmente construido), M6 (test de scratch borrado), L1/L2/L3/L4/L6.
- **Deuda declarada (fila propia, no bloquea):** L5 (el envelope documentado en EMBEDDINGS.md omite `truncated`/`next_cursor`/`total_texts` de MCP), L7 (drift previo del catálogo `vanta://tools/catalog` en `bulk_import_file`/`bulk_import_stream`), M4-parcial (falta el test de forwarding positivo en TS: `inner` es privado y no hay primitivo real contra el cual engancharlo).
