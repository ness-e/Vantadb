---
title: "FIND-325 — superficie de embeddings en el SDK de Python"
kind: task
status: completed
description: "Python SDK gana embed_texts + embedding_health con el envelope EMB-13 de MCP: fallback siempre avisado, nunca vectores deterministas silenciosos, fail-closed sin provider compilado. Provider real y auto-embed requieren decision de packaging/red."
tags: [vantadb, sdk, python, embeddings, emb-13]
---

# FIND-325

## Metadata

- **Estado:** ✅ COMPLETED (superficie + probe + contrato; provider real requiere decisión de owner — ver Blocker)
- **Medición:** `grep -c "embed_texts\|embedding_health" vantadb-python/src/lib.rs` → antes: 0 · después: `Client.embed_texts` + `Client.embedding_health` (y vía `db.system.*`) · `pytest tests/test_find325_embeddings.py` → 5/5 PASS
- **Origen:** análisis embeddings 2026-10-10 (gap bindings Python)
- **Tier de review:** adversarial (`vantadb-python/src/**`)

## Premisa (re-verificada en HEAD)

El SDK Python no exponía ninguna superficie de embedding: 0 hits de
`embed_texts`/`embedding_health` en `vantadb-python/src/lib.rs`. El core tiene
la pieza (`vantadb::llm::EmbeddingProvider`, `src/llm.rs:38`; factory
`get_embedding_provider` gateada por `embed-local`/`remote-inference`;
`vantadb::embedding_health::embedding_health` incondicional). **Confirmada.**

## Diseño (una vez, replicado en TS — FIND-326)

Envelope idéntico al tool MCP `embed_texts` (EMB-13):
`{embeddings, model, dim, dimensions, count, fallback, warning?}`.
Semántica:

- `fallback: true` viaja **siempre** con `warning` (nunca degradación silenciosa);
- vectores deterministas falsos NUNCA se sirven (FIND-681/VB-6);
- `strict_embeddings` (`VANTADB_STRICT_EMBEDDINGS`, default **true** — FIND-692):
  provider degradado = error, no dummy disfrazado;
- sin provider compilado, `embed_texts` falla cerrado nombrando el remedio.

Deviation declarada vs. la fila: `model` **no** es un parámetro por llamada. La
selección por nombre vive en el manifiesto de `vantadb-mcp` (EMB-17,
`resolve_manifest_model`) y no del SDK; el provider se elige por proceso con
`VANTADB_EMBEDDING_PROVIDER`, y el campo `model` del envelope devuelve **el
provider que la factory realmente construyó** (`"local"` en un build
`embed-local`-only, que ignora la env var — `src/llm.rs:139-149`; la env var en
el resto). Aceptar un `model` que no podemos honrar sería una API que miente, y
reportar uno que no se usó también (review M5).

## Cambio

- `vantadb-python/src/lib.rs`: `Client.embed_texts(texts)` (validación 1..=128,
  no vacíos, sin NUL; GIL liberado vía `py.detach`) + `embed_texts_via_provider`
  con dos ramas `cfg` (provider real / fail-closed) + `Client.embedding_health()`
  (probe DEF-08). Ambos reenviados en `db.system.*`.
- `vantadb-python/src/convert.rs`: `embed_texts_to_pydict`,
  `embedding_health_to_pydict`.
- `vantadb-python/Cargo.toml`: features `embed-local` / `remote-inference`
  (forward a `vantadb/*`) para que la rama del provider sea compilable —
  **off por default**: no cambia el wheel actual.
- `vantadb_py.pyi`: firmas nuevas en `Client` y `SystemClient`.

## Test (RED → GREEN)

`vantadb-python/tests/test_find325_embeddings.py`: batch vacío, item vacío,
batch >128 (ValidationError), fail-closed con remedio (`UnsupportedError`) y
probe (`fallback is None`, `status`, `ready`). RED = el paquete no tenía los
métodos (AttributeError); GREEN tras `maturin develop`.

## Verification

- `vantadb-python/.venv`: `pytest tests/test_find325_embeddings.py tests/test_stub_drift.py tests/test_find310_export_integrity.py` — ✅ 16/16
- `cargo check -p vantadb_py` — ✅
- `cargo check -p vantadb_py --features remote-inference` — ✅ (rama del provider
  type-checkeada; sin ese check quedaría código muerto no verificado)
- `cargo clippy -p vantadb_py --all-targets -- -D warnings` — ✅
- `cargo fmt --check` — ✅

## Blocker (decisión del owner)

1. **Provider real en el wheel Python**: requiere habilitar
   `vantadb/embed-local` (ort + ~470 MB de pesos, prebuilts por plataforma) o
   `vantadb/remote-inference` (reqwest/rustls + egress de red) en
   `vantadb-python/Cargo.toml`. Es una decisión de packaging/red, no de
   implementación: la superficie ya se enciende con `--features embed-local` o
   `--features remote-inference`, cero cambios de código.
2. **Auto-embed en `put` (`embed_on_put`)** — no implementado a propósito:
   sin provider, persistiría vectores deterministas en el índice (prohibido por
   FIND-681). Necesita (1) primero. Símbolos: `MemoryInput.vector` +
   `vantadb::llm::get_embedding_provider` (`src/llm.rs:168`), gateados por los
   features de arriba.
3. **`embed_texts_fallback` público en el core**: el fallback determinista vive
   privado en `vantadb-mcp/src/handlers/tools.rs:4858`. Si el owner quiere el
   camino no-strict en los SDKs, ese símbolo debe mudarse al core (hoy la
   duplicación se evitó fallando cerrado).

## Review (P2-01)

- **Reviewer:** `vanta-review` (agente distinto, contexto fresco) - **Veredicto:** `changes-required` -> atendido.
- **Hallazgos incorporados:** C1 (2 tests asertaban 84 tools -> 85; `mcp_tests.rs` + `adr_bugfix_mcp_tests.rs`, re-corridos PASS), H1 (el export del CLI pasaba a materializar la base entera: `write_export_file` ahora pagina de a 500, con test de 1200 registros), M1 (el `..` del CLI ahora lo rechaza el SDK: declarado abajo), M2 (`validate_safe_path` + `is_file()` en el tool MCP), M3 (sin `op_gate` en `embed_texts`), M4 (aserción de envelope en TS), M5 (`model` = provider realmente construido), M6 (test de scratch borrado), L1/L2/L3/L4/L6.
- **Deuda declarada (fila propia, no bloquea):** L5 (el envelope documentado en EMBEDDINGS.md omite `truncated`/`next_cursor`/`total_texts` de MCP), L7 (drift previo del catálogo `vanta://tools/catalog` en `bulk_import_file`/`bulk_import_stream`), M4-parcial (falta el test de forwarding positivo en TS: `inner` es privado y no hay primitivo real contra el cual engancharlo).
