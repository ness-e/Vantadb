---
title: Consumir en recall los filtros del core (min_confidence / as_of_ms / valid_window / filters)
kind: task
description: "El recall de vanta-memory no expone ni propaga los cuatro filtros del core (confianza, tiempo válido, metadatos): un caller que pide filtrar no puede, y nada lo avisa. Se añaden a RecallConfig y se aplican en ambos paths (list legacy + search core)."
id: FIND-286
status: completed
plan: docs/dev/plans/2026-12-04-correcciones-lote.md
---

# FIND-286 — Filtros del core no consumidos en recall

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `rg -c "min_confidence|as_of_ms|valid_window|filters" vanta-memory/src/core/hooks/auto_recall.rs` → **0** antes / **31** después (el claim «no consumidos» se vuelve falso por este fix, que es el objetivo)
- **Contrato:** `cargo nextest run --profile audit -p vanta-memory -E 'test(recall)' --build-jobs 2` → **60/60** ✅ (incluye los 8 tests de `tests/recall_filters.rs`)
- **Origen:** Backlog `FIND-286` (MEMG-13, Task 41 · DISCOVERY/§Spec #7, 2026-10-05)
- **SDP:** base-only (Rust core) + `systematic-debugging`, `test-driven-development`, `incremental-implementation`

## Objetivo

Que los cuatro filtros que el core ya implementa en `list`/`search`
(`min_confidence`, `as_of_ms`, `valid_window`, `filters`) sean expresables y
**efectivos** en el path de recall de `vanta-memory`, en los dos caminos
(`core_search: false` legacy y `core_search: true` core). Default `None`/vacío
= comportamiento actual byte-idéntico.

## Premisa verificada (campo por campo, contra HEAD)

> Los números de línea de esta tabla son **de HEAD antes del fix** (el fix
> desplaza `RecallConfig` a `:306` y el request core a `:1150-1172`).

El enunciado original decía «se aceptan y se ignoran». Medido: **no se aceptan**
— `RecallConfig` no tiene los campos — así que no hay drop silencioso, hay
**ausencia de superficie**. El defecto real sigue vivo: el recall no puede
filtrar por ninguno de los cuatro.

| Filtro | ¿Lo lee el recall? | Dónde se pierde | Dónde el core SÍ lo aplica |
|---|---|---|---|
| `min_confidence` | **No** | `auto_recall.rs:1103` (`..Default::default()` deja el campo en `None`); `RecallConfig` (`auto_recall.rs:302-323`) no tiene el campo | `src/sdk/search/page.rs:445-449` (search), `src/sdk/api/namespaces.rs:207-211` (list) |
| `as_of_ms` | **No** | ídem `:1103`; campo ausente en `RecallConfig` | `src/sdk/search/page.rs:437-440`, `src/sdk/api/namespaces.rs:195-197` |
| `valid_window` | **No** | ídem `:1103`; campo ausente en `RecallConfig` | `src/sdk/search/page.rs:441-444`, `src/sdk/api/namespaces.rs:198-206` |
| `filters` | **No** | `MemorySearchRequest { …, ..Default::default() }` (`auto_recall.rs:1088-1104`) deja `filters` vacío; el path legacy lo deja vacío en `l1_reader.rs:186-199` y `auto_recall.rs:502-505` | `src/sdk/search/page.rs:96,200`, `src/sdk/api/namespaces.rs:53-56,147` |

Superficie que **sí** llega al core hoy (para no romperla): `namespace`,
`query_vector`, `text_query`, `top_k`, `search_profile` (Hybrid),
`include_quarantined: false` (SCH-05), `exclude_superseded: true` (FIND-277).

Sin consumidor externo que «filtre en falso»: el schema MCP de `memory_recall`
(`vantadb-mcp/src/handlers/tools.rs:369-376`) solo expone `query`/`scope`/`top_k`.
Conclusión: la capacidad falta en la capa `vanta-memory`, no hay mentira de
surface todavía.

## Spec

| Decisión | Valor | Justificación |
|---|---|---|
| Dónde viven los filtros | Campos nuevos en `RecallConfig` (público, `vanta-memory`) | Es la config del hook; la alternativa (struct aparte) duplica el punto de entrada |
| `min_confidence` | `Option<f32>` | Mismo tipo que `MemoryListOptions`/`MemorySearchRequest` |
| `as_of_ms` | `Option<u64>` | ídem |
| `valid_window` | `Option<vantadb::sdk::ValidWindow>` | ídem; validación `from < to` es del core, no se duplica (R-8) |
| `filters` | `vantadb::sdk::MemoryMetadata` (vacío = sin filtro) | ídem; `MemorySearchRequest.filters` no está deprecado |
| Derivación `Eq` de `RecallConfig` | **se retira** (queda `PartialEq`) | `f32`/`f64` no son `Eq`; ningún caller usa `RecallConfig` como clave de colección (`rg` sin hits) |
| ¿Quién filtra? | El **core** (`db.list` / `db.search`) | R-8 `api-contract.md`: lógica de negocio en el core, nada de post-filtrado en cliente |
| Path legacy | `MemoryListOptions` con los 4 filtros | Es el `list` que alimenta el recall |
| Path core | `MemorySearchRequest` con los 4 filtros | Es el `search` que alimenta el recall |
| Defaults | `None` / mapa vacío | Byte-idéntico: `db.list`/`db.search` con filtros vacíos = ruta actual |
| `filter_ops` (operadores) | fuera de alcance | El enunciado nombra `filters` (mapa legacy); `filter_ops` es capacidad separada |

## Impacto mapeado (Regla 0)

- **Leídos completos:** `vanta-memory/src/core/hooks/auto_recall.rs` (1748 L),
  `vanta-memory/src/core/record/l1_reader.rs:1-230`, `src/sdk/types/record.rs:184-560`,
  `src/sdk/serialization/vector_types.rs:100-203`, `src/sdk/search/page.rs:375-455`,
  `src/sdk/api/namespaces.rs:45-215`, `.opencode/rules/api-contract.md`.
- **Referencias entrantes a `RecallConfig` (32):** `vantadb-mcp/src/context.rs:106`
  (`context_assemble`), `vantadb-mcp/src/handlers/tools.rs:2414` (`memory_recall`),
  `vantadb-python/src/lib.rs:2531`, `vantadb-node/src/lib.rs:1509`,
  `vanta-proxy/src/memory_tools.rs:169`, `benchmarks/find928_recall_breakdown.rs:157,703`,
  y 20+ tests. **Todos** construyen con `..RecallConfig::default()` salvo campos
  explícitos → los campos nuevos llegan en default (sin filtro). Ninguno usa `Eq`.
- **Referencias entrantes a `read_active_namespace_records`:** `auto_recall.rs:677`,
  `benchmarks/find928_recall_breakdown.rs:200`, `vanta-memory/tests/l1_type_diagnostics.rs`
  (3) — firma intacta, el cambio es aditivo (`pub(crate)`).
- **Referencias entrantes a `read_active_session_records`:** `pipeline_worker.rs:667`,
  `reflection/mod.rs:372`, `benchmarks` 1, tests 1 — firma intacta.
- **Veredicto:** blast radius = `auto_recall.rs` (wiring) + `l1_reader.rs` (una
  variante `pub(crate)` que reusa el paginado existente) + 1 test file nuevo
  + doc `docs/api/VANTA_MEMORY.md`. Sin cambios en el core (`src/`).

## Steps

- [x] DISCOVERY: premisa campo por campo + blast radius + task file
- [x] RED: campos en `RecallConfig` **sin** wiring → 4 de 6 tests fallan en runtime (filtro ignorado): `min_confidence`, `as_of_ms`, `valid_window`, `metadata_filters` devuelven el registro que debían filtrar
- [x] GREEN: wiring en el path core (`MemorySearchRequest`) y en el legacy (`MemoryListOptions` vía `read_active_namespace_records_with`)
- [x] RED/GREEN: test de no-regresión (default = byte-idéntico) + test de validación (ventana invertida → error del core, ambas rutas)
- [x] VERIFY: contrato 60/60 · suite completa `-p vanta-memory` 771/771 (2 skipped pre-existentes) · clippy 0 warnings · fmt OK · `cargo check` de `vantadb-mcp`/`vanta-proxy`/`vantadb_py` OK
- [x] Doc: `docs/api/VANTA_MEMORY.md` (§recall + intersección FIND-277 + fila de la tabla de FIND-286)
- [x] Review P2-01 (`vanta-review`, contexto fresco) — ronda 1 changes-required (2 medium + 4 low), ronda 2 approve
- [x] Cierre: task file + RESULTADO (sin commit: H-03)

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (contexto fresco, P2-01) — 2 rondas
- **Enfoque:** wiring de `min_confidence`/`as_of_ms`/`valid_window`/`filters` en
  ambas rutas de recall; contratos, invariantes SCH-05/FIND-277, R-8, paginación
  y default no-op. Ronda 2 verificó solo los fixes pedidos.
- **Cómo se probó:**
  - Contrato: `cargo nextest run --profile audit -p vanta-memory -E 'test(recall)' --build-jobs 2` → **60/60** (los 8 tests de `recall_filters.rs` incluidos en el filtro).
  - Suite: `cargo nextest run --profile audit -p vanta-memory --build-jobs 2` → **771/771** (2 skipped).
  - `cargo clippy -p vanta-memory --all-targets -- -D warnings` → 0; `cargo fmt -p vanta-memory -- --check` → OK.
  - `cargo check -p vantadb-mcp -p vanta-proxy` → OK; `cargo check -p vantadb_py` → OK.
  - H-07: `rg -c "min_confidence|as_of_ms|valid_window|filters" auto_recall.rs` → 0 en HEAD / 31 en el árbol.
- **Ronda 1 — 🔴 changes-required (sin cambios de lógica de producción):**
  1. *(medium)* el contrato `-E 'test(recall)'` no ejecutaba el test de ventana
     invertida → renombres `*_in_recall`/`*_recall_routes` (8/8 dentro del filtro).
  2. *(medium)* `as_of_ms`/`valid_window` están intersecados con el gate
     current-only de FIND-277 y no estaba documentado ni testeado → doc en
     `as_of_ms`/`valid_window` + `docs/api/VANTA_MEMORY.md` + test
     `temporal_filters_do_not_time_travel_in_recall` (soft-forget: registro
     válido en `AS_OF` y aun así no recordado).
  3. *(low)* techo de 1000 candidatos/página con filtros → `# ponytail:`
     declarado en `read_namespace_records_impl`.
  4. *(low)* commit breaking por API pública (`feat!`).
  5. *(low)* nombre «expired» engañoso en el baseline → renombrado.
  6. *(low, opcional)* contención de la puerta nueva → test
     `quarantined_record_never_reaches_recall`.
- **Ronda 2 — ✅ approve.** Sin bloqueantes de código. Observación no bloqueante
  del revisor: el test de la intersección solo asserta el lado negativo (la
  cobertura positiva de `as_of` vive en `as_of_ms_filters_recall`).
- **Afirmaciones que el revisor NO pudo verificar:** `pwsh dev-tools/ocr-review.ps1`
  (gate OCR del DoD, sin ejecutar); byte-identical demostrado estructuralmente
  (mismas opciones que antes), no con golden bit-a-bit; consumidores de
  `RecallConfig` fuera del workspace (`Eq`); intención de producto sobre
  time-travel (imposible deducirla del código).

## Deuda / fuera de alcance

- **Commit de cierre pendiente y marcado breaking (L4):** `feat!:` /
  `BREAKING CHANGE:` — `RecallConfig` gana 4 campos `pub` y **pierde `Eq`**
  (API pública de la crate publicable `vanta-memory`); un literal exhaustivo
  downstream deja de compilar hasta añadir `..Default::default()`.
- Wiring de los filtros en los **surfaces** (MCP `memory_recall` schema,
  `context_assemble`, Python/Node/Proxy): la capacidad queda disponible en
  `vanta-memory`; ninguna de esas capas los expone todavía. Zona de otro carril.
- `filter_ops` (operadores `Gt/Lt/…`) no se expone: `filters` es el mapa legacy.
- `filters` en `MemoryListOptions` está `#[deprecated]` en el core (usar
  `filter_ops`); se usa por ser el contrato que el Backlog nombra, con
  `#[allow(deprecated)]` localizado.
- `skill progreso` NO ejecutado: remueve la fila de `docs/dev/Backlog.md`, que es
  WIP de otro carril (prohibido tocar). Lo hace el orquestador al cerrar la wave.
