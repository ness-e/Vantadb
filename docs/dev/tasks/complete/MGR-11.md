---
title: "MGR-11: Señal temporal en el ranking de búsqueda (spec + slice medido)"
kind: task
status: completed
description: "El SDK rankea solo por relevancia (RRF) y el tiempo es post-filtro; el decay vive en vanta-memory. Especifica la señal temporal del ranking, mide el slice que no requiere fórmula (tie-break por valid_at bajo vista temporal explícita) y declara por qué el decay en el core espera a N-09 + ADR-0028."
id: MGR-11
---

# MGR-11: Señal temporal en el ranking de búsqueda (spec + slice medido)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 12)
- **Fuente:** `docs/dev/Backlog.md` fila `MGR-11` (programa MGR, P49; AM3/AM5; N-08/N-09)
- **Esfuerzo:** 🟡 (appetite 3d, `develop`, commit local)
- **Prioridad:** 🟠 Media
- **Tipo:** Rust (`src/sdk/search/`) + Docs (research/spec)
- **Turns estimados:** 12
- **Medición:** `rg -n "is_valid_at" src/sdk/search` → `page.rs:471` (+ test `tests.rs:2860`) · `rg -n "prior_beta|beta.*decay|decay.*beta" src/sdk/search` → 0 hits (el literal `beta` sí aparece en payloads de test: no es un parámetro de decay) · `rg -n "pub fn sort_hits" src/sdk/search/fusion.rs` → `537` · `rg -n "retention_factor|DecayPolicy" src` → 0 hits (el core no depende de `vanta-memory`)
- **Creado:** 2026-12-22T19:41
- **last-synced:** 2026-12-22T20:35
- **Estado:** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (la fórmula queda delegada a N-09 con propuesta concreta; el scope se resolvió en la Spec)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/sdk/search/mod.rs` (`search_impl` → `fuse_rrf_impl_weighted`/`fuse_rrf_many_weighted_with_entity_boost`), `src/sdk/search/vector.rs:247` y `sparse.rs:114` (`sort_hits`), `src/sdk/search/page.rs` (`run_search_page` → todos los entry points `search*` del SDK), `benches/hybrid_queries.rs` (contrato) |
| Callees | `src/sdk/types/record.rs` (`MemoryRecord.{valid_at_ms, invalid_at_ms, updated_at_ms}`), `src/sdk/serialization/vector_types.rs` (`MemorySearchRequest`), `src/search_profile.rs` (perfil), `vanta-memory/src/core/record/{lifecycle,scoring}.rs` (política, NO se importa) |
| Implicaciones | El orden de desempate bajo vista temporal cambia resultados solo cuando dos hits empatan en score y difieren en `valid_at_ms` (hoy: orden por key). No cambia wire, no cambia `MemorySearchRequest`, no cambia scores. El decay en el ranking NO se implementa (ver Spec) → no toca paginación ni fingerprint. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/search/fusion.rs` (1089→1199 L) · `src/sdk/search/page.rs` (573→643 L) · `src/sdk/search/hybrid.rs` (118 L) · `benches/hybrid_queries.rs` (260 L) · `benches/common/mod.rs:1-80,203-215` · `vanta-memory/src/core/record/lifecycle.rs:1-460` · `vanta-memory/src/core/record/scoring.rs:1-200` · `src/eviction.rs:1-200` · `src/search_profile.rs:1-240` · `src/sdk/types/record.rs:440-620` · `src/sdk/serialization/vector_types.rs:60-219` · `docs/dev/architecture/adr/ADR-0028-core-decay-supersession.md` (134 L) · `docs/dev/architecture/adr/ADR-0070-governance-placement.md:1-120` · `.opencode/rules/api-contract.md` (64 L) · `.opencode/rules/indexes.md` (16 L) · `.opencode/references/clean-code-clean-architecture.md` §Apéndice V · `docs/dev/research/MGR-09-retention-policy.md` (§Partición/§6-§8) · `docs/dev/tasks/complete/MGR-09.md` (169 L) · `.opencode/references/definition-of-done.md:1-120` · `docs/dev/backlog-notion.md:27-28` (N-08/N-09)
- **Archivos referenciados hacia dentro (imports/deps):** `page.rs` importa `fusion::{EntityBoost, EntityBoostReport}`, `mmr`, `MemorySearchPage/Request`, `now_ms`; `fusion.rs` importa `MemorySearchHit/Request`, `HybridFusionReport` y `search_profile` (constantes); `vanta-memory/scoring.rs` importa `lifecycle::retention_factor` (arista permitida memoria→core, al revés prohibida por ADR-0070).
- **Archivos que referencian a los editados:** `src/sdk/search/mod.rs` (8 call sites de fusión), `vector.rs`/`sparse.rs` (`sort_hits`), `src/sdk/search/tests.rs` (contrato de búsqueda), `benches/hybrid_queries.rs`, `docs/api/EMBEDDED_SDK.md` (documenta `search*`); el ID `MGR-11` lo citan `MGR-09-retention-policy.md:183,193`, `mgr-03-governance-dimensions.md`, el plan batch-02 y `backlog-notion.md:27-28`.
- **Veredicto impacto:** medio. `sort_hits` es `pub` y compartido por 9 callers: el fix de NaN no cambia ningún caso finito y el nuevo `sort_hits_temporal` es aditivo (no se toca la firma de `sort_hits`). La vista temporal es opt-in por request (`as_of_ms`/`valid_window`), así que el default queda byte-idéntico.

## Contrato

"`cargo nextest run --profile audit -p vantadb -E 'test(search)'` pasa, `cargo nextest run --profile audit -p vanta-memory` pasa, `cargo bench -p vantadb --bench hybrid_queries` corre sin regresión de recall, y el research documenta la señal temporal del ranking con fórmula explícita (o dependencia declarada de N-09), decisión de no implementar el decay en el core justificada, y el slice implementado medido antes/después."

## Spec (SDD)

- **ref:** [mgr-11-temporal-ranking.md](../research/mgr-11-temporal-ranking.md) §5-§8 · [ADR-0028](../architecture/adr/ADR-0028-core-decay-supersession.md) §Alternatives A · [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) §O3 · [MGR-09-retention-policy.md](../research/MGR-09-retention-policy.md) §Partición · `backlog-notion.md:27-28` (N-08/N-09)
- **delta:**

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Decay temporal en el ranking del SDK core ahora? | (A) implementar gate multiplicativo ya · (B) especificar y esperar N-09 + GO del owner · (C) descartar | B | ✅ decidido-por-evidencia: ADR-0028 rechazó decay automático en core (`ADR-0028:62-71,107-112`), ADR-0070 manda la política a `vanta-memory` (`ADR-0070:98-103`) y N-09 no tiene fórmula canónica (`backlog-notion.md:28`) |
| 2 | Señal temporal que sí se implementa | (A) tie-break ordinal por `valid_at_ms` bajo vista temporal explícita · (B) nada | A | ✅ decidido-por-evidencia: es la única señal sin fórmula, sin pesos y sin API nueva; el caller ya optó por la vista temporal (`page.rs:469-476`) |
| 3 | Fórmula canónica propuesta para N-09 | (A) gate multiplicativo `s·(1−w+w·R)` · (B) aditivo normalizado (Park/CrewAI) · (C) Beta-Binomial (`eviction.rs`) · (D) sin fórmula | A | ✅ pregunta al owner (research §6-1); B requiere min-max por query, C necesita `hits` que search no tiene |
| 4 | Dueño de la política de decay | (A) core `src/sdk/search` · (B) `vanta-memory` · (C) cliente | B | ✅ decidido-por-evidencia (ADR-0070 §O3): MEMG-07/21 ya la implementan ahí (`lifecycle.rs:142-164`, `scoring.rs:92-132`, `auto_recall.rs:488-503`) |
| 5 | ¿Duplicar `DecayPolicy` en el core? | (A) tipo nuevo espejo · (B) parametrizar por `half_life_ms` sin tipo de política | B | ✅ decidido-por-evidencia: duplicar el modelo viola ADR-0070 (D4 medido: 3 implementaciones) y `vantadb` no puede importar `vanta-memory` |
| 6 | Recency: ¿`updated_at` o `valid_at`? | (A) `updated_at` para decay (última escritura, no hay `last_access` en search) · (B) `valid_at` para el tie-break de vista temporal | A+B | ✅ decidido-por-evidencia: `retention_factor` usa `updated_at` (`lifecycle.rs:200-204`); la vista temporal ordena por cuándo empezó a valer (`record.rs:559-565`) |
| 7 | Pre-filtro temporal en el índice | (A) sí (HNSW/ANN con filtro) · (B) post-filtro + ventana creciente (hoy) | B | ✅ decidido-por-evidencia: el índice no conoce `valid_at`; hacerlo es cambio de índice (fuera de zona) y el loop ya garantiza llenar la página (`page.rs:436-519`, test `tests.rs:2826`) |
| 11 | `sort_hits` con score no finito | (A) total order: no-finito al final · (B) status quo (`unwrap_or(Equal)` → puede quedar 1º) | A | ✅ decidido-por-evidencia: precondición de cualquier decay (`R` siempre finito; si no, jamás debe ganar el ranking) |
| 8 | Medición del slice | (A) bench `hybrid_queries` antes/después + tests unitarios del orden · (B) qrels temporales nuevos | A | ✅ decidido-por-evidencia: el bench no tiene juicios temporales (qrels topológicos, `hybrid_queries.rs:57-79`); sin qrels temporales no hay ganancia de relevancia medible (research §9) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el default (sin `as_of_ms`/`valid_window`) queda **byte-idéntico** (mismo orden, mismo cursor, mismo fingerprint) · el tie-break temporal solo reordena hits con score **igual** y nunca cambia un score · `sort_hits` conserva su firma (`pub`, 9 callers) · sin pesos mágicos ni decay sin fórmula canónica · ninguna arista `vantadb → vanta-memory` (ADR-0070) · no se reescribe ADR-0028 (si se decide decay en core, va ADR nuevo) · paginación best-effort intacta (`page.rs:18-35`).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb -E 'test(search)'` · `cargo nextest run --profile audit -p vanta-memory` · `cargo bench -p vantadb --bench hybrid_queries` · `cargo fmt --check` · `cargo clippy -p vantadb --all-targets -- -D warnings`.
- **Deuda pendiente:** decay temporal en ranking (política) esperando N-09 + GO del owner; qrels temporales para medir ganancia de relevancia; pre-filtro temporal en índice si el post-filtro se vuelve cuello.

## Recitation (canónico)

| Campo recitation (MCP) | Valor |
|------------------------|-------|
| `activeGoal` | MGR-11: señal temporal en el ranking de búsqueda (spec + slice medido) |
| `lastAction` | Premisas re-medidas y Spec escrita en el research; slice de tie-break temporal + total order de NaN implementado |
| `result` | OK (al cerrar) |
| `nextAction` | ninguna implementación de decay hasta N-09 + GO del owner (research §6) |
| `contract` | ver §Contrato + §Invariantes |
| `nextTask` | MGR-14 |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** 0 o negativo. El slice cierra una trampa conocida (`sort_hits` podía rankear un score NaN primero) y no abre deuda nueva: el decay diferido está registrado con ID (N-09) y el techo del tie-break (no usa ventana abierta, no amplía la ventana de fetch) queda declarado en el research, no silencioso. Deuda adyacente fuera de zona: comparador de `search_multi` (`multi.rs:124-128`) → proponer fila FIND.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Spec temporal (fórmula o dependencia N-09) + slice medido + contrato (search tests, vanta-memory, bench) | ✅ review P2-01 APPROVE |
| **Commit** | Local, atómico, conventional con ID, índice aislado + `-ExpectPresent` (`git-commit-isolated.ps1`) | ✅ commit local de cierre (hash en el RESULTADO) |
| **Release** | N/A — sin cambio de wire ni de API pública (tie-break interno) | N/A |

## Herramientas necesarias
- Terminal Rust (`cargo check/clippy/nextest/bench`) en Windows
- `codegraph_codegraph_explore` / `codebase-memory-mcp_*` (blast radius)
- `websearch`/`webfetch` para evidencia externa (metasearch no disponible sin créditos → arXiv directo)

**Skills cargadas (SDP):** `spec-driven-development` (contrato antes de implementar) · `documentation-skill` (obligatoria: `.md` bajo `docs/`) · `writing-plans` (task file + plan §7) · `brainstorming` (explorar opciones de fórmula). SDP v2 (`campaign_discover_skills_v2`) no disponible en esta sesión (el plan ya lo declara): skills inferidas del catálogo.

## Investigation Notes

- **Premisa de la fila (H-02), re-medida 2026-12-22:** `fusion.rs` rankea (`sort_hits:537`) sin señal temporal; el tiempo es post-filtro (`page.rs:469-476`); `beta` como parámetro de decay en `sdk/search` → 0; el core no importa `DecayPolicy` (0 hits). **Confirmada**, con la salvedad de que el literal `beta` aparece en payloads de test (no es un parámetro). Al abrir la tarea `sort_hits` estaba en `521`; el slice movió la línea (deriva esperada, no premisa invalidada).
- **Ya existe ranking con recencia, en la capa de política:** `vanta-memory` `composite_rank` (MEMG-21) con pesos por defecto relevance 500 / recency 300 / importance 200 per-mille (`scoring.rs:55-63`), consumido por auto-recall opt-in (`auto_recall.rs:470-503`). El core SDK no lo usa: es la arquitectura que ADR-0070 fija.
- **ADR-0028 declaró el decay como follow-up del cliente, no del core:** «Mem0-style recency decay … Rejected for this phase; documented as follow-up» (`ADR-0028:107-112`). Cualquier decay en `src/sdk/search/` reabre esa decisión → requiere ADR nuevo + GO, no un default silencioso.
- **`MemoryRecord` del SDK no tiene `MemoryType`:** el decay por tipo (semi-vidas de `DecayPolicy`) no es aplicable en el core sin el tipo; otra evidencia de que la política es de `vanta-memory`.
- **El bench no puede medir ganancia temporal:** `hybrid_queries` usa qrels topológicos de SciFact y escribe todos los docs con el mismo reloj (`hybrid_queries.rs:85-102`). Sirve como no-regresión, no como «antes/después» de relevancia temporal.
- **N-08 cita «R@10 80%→37.5% en reasoning» sin fuente en el repo** (`backlog-notion.md:27`): no verificable sin el documento de origen → se marca NO VERIFICADO en el research.
- **Bench (2026-12-22):** `cargo bench -p vantadb --bench hybrid_queries` → recall textual@10 `0.9400` (47/50; `metricas/benchmarks/hybrid_recall.json`, gitignored). El bench no setea `as_of_ms`/`valid_window`, así que la rama temporal no se ejerce: es no-regresión, no ganancia.
- **Deuda adyacente declarada:** `search_multi` mergea con `partial_cmp().unwrap_or(Equal)` (`multi.rs:124-128`) manteniendo a propósito el merge estable por namespace; el invariante «un NaN nunca gana» cubre `sort_hits`/`sort_hits_temporal`, no ese merge. Fuera de la zona de esta tarea → se reporta para fila FIND.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 dentro del scope (fórmula canónica delegada a N-09 con propuesta; dueño de política resuelto por ADR-0070) |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no toca trust boundaries: el tie-break lee campos ya validados del record (boundary en `page.rs:112-205`); no cambia inputs públicos; sin dependencias nuevas.
- [x] **PERFORMANCE** — toca el hot path de search: el slice agrega un `sort_by` O(n log n) sobre la ventana SOLO cuando hay vista temporal (n ≤ MAX_PAGE_WINDOW, y el sort ya existía en fusión); el fix de NaN no agrega costo (mismo comparador). Baseline/after en el research §9 con `cargo bench -p vantadb --bench hybrid_queries` (recall textual) + tests de orden.

## Steps

### Step 1: Re-medir premisas y estado de la superficie
- **Archivos:** `src/sdk/search/{fusion,page}.rs`, `vanta-memory/src/core/record/{lifecycle,scoring}.rs`, `benches/hybrid_queries.rs`
- **Acción:** verificar `sort_hits:537`, post-filtros temporales, 0 parámetro beta en search, 0 arista core→memoria y el ranking con recencia en `vanta-memory`.
- **Verify:** comandos del campo Medición
- **Estado:** ✅ COMPLETED

### Step 2: Escribir la spec temporal en el research
- **Archivos:** `docs/dev/research/mgr-11-temporal-ranking.md`
- **Acción:** estado medido, evidencia externa con URLs, fórmulas candidatas con matemática, decisión (no decay en core; sí tie-break), diseño del decay futuro (API/invariantes), partición, §6 preguntas, §7 plan, §8 fuentes.
- **Verify:** `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs`
- **Estado:** ✅ COMPLETED

### Step 3: Total order de `sort_hits` + `sort_hits_temporal` (TDD)
- **Archivos:** `src/sdk/search/fusion.rs`
- **Acción:** tests primero (NaN al final; `valid_at` desc solo en empate), luego comparador compartido + nueva función aditiva.
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(sort_hits)'`
- **Estado:** ✅ COMPLETED (RED: 4× E0425; GREEN: 10/10)

### Step 4: Cablear la vista temporal en `page.rs` + test de integración
- **Archivos:** `src/sdk/search/page.rs`
- **Acción:** aplicar `sort_hits_temporal` tras los filtros `as_of_ms`/`valid_window`; test que mide el orden antes (key) y después (valid_at), cubre `as_of` y `valid_window`, y que el default no cambia.
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(search)'`
- **Estado:** ✅ COMPLETED (11/11 del filtro combinado; suite 336/336)

### Step 5: Cierre de la tarea
- **Archivos:** este task file, `docs/dev/Backlog.md`, `docs/dev/avance/investigaciones.md`, `docs/api/EMBEDDED_SDK.md`
- **Acción:** verify full, bench, review P2-01 por agente distinto, commit local con índice aislado, fila del Backlog.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory` + `cargo bench -p vantadb --bench hybrid_queries` + `git log -1`
- **Estado:** ✅ COMPLETED

## Dependencias
- MGR-01 (ADR-0070 accepted) — ✅.
- N-09 (fórmula canónica de decay) — abierto: esta tarea produce la propuesta y la deja delegada; no bloquea el slice.
- MGR-09 (cerrada) partió alcance: vigencia persistida es suya, decay/ranking es mío (tabla de partición).
- MGR-08 y SCH-04 comparten tema (dream/decay; confidence decay): la partición está en el research.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto fresco; sesión `ses_d5fc332f2ffek6PViX54qvXpkl`; cross-model omitido por contexto de subagente no interactivo, declarado en su dictamen).
- **Premisa (H-07):** ✅ **CONFIRMADA** re-ejecutada por el revisor (no el auto-reporte): `is_valid_at` → `page.rs:471` + `tests.rs:2860` · `prior_beta|beta.*decay|decay.*beta` en `sdk/search` → 0 · `pub fn sort_hits` → 537 (521 en HEAD; la fila cita el valor de HEAD y el slice movió la línea) · `retention_factor|DecayPolicy` en `src` → 0 · `recency` en `sdk/search` → 0. La única variación es de línea, no de premisa.
- **Enfoque:** ✅ correcto: no agregar decay al SDK por ADR-0028 (`:62-71,107-112`) + ADR-0070 (`:98-103`) + N-09 abierto; alternativa opt-in evaluada en research §8/§11-2; `valid_at` desc como tie-break mínimo (vs `updated_at`, que es transaction time, y `invalid_at`, más difícil de explicar para el mismo efecto).
- **Cómo se probó:** el revisor re-corrió contrato y gates: search **336/336**, vanta-memory **866 passed / 2 skipped**, `cargo fmt --check` limpio, `cargo clippy -p vantadb --all-targets -- -D warnings` limpio, 4 gates de docs verdes (`check-links` 0 broken, `check-docs` exit 0, `validate-docs-coverage` 0 gaps, `gen-index --check` exit 0), validó `hybrid_recall.json` contra el research §9 y fetcheó 3 de las URLs citadas (2501.13956, 2602.13530, CrewAI) coincidiendo con el research.
- **Ronda 1 (`vanta-review`):** ✅ **APPROVE** con 0 Critical / 0 Required / 2 Optional / 6 Nits. Aplicados tras el veredicto: nit 1 (línea `521` → `537` en el Metadata), nit 4 (tabla B: «identidad de score, el orden se preserva»), nit 5 (`H > 0` en la notación §5), nit 6 (`s ≥ 0` en los invariantes §8), nit 2 (este bookkeeping), nit 3 (hunks ajenos aislados del commit), optional 1 (`search_multi` declarado como deuda adyacente en research §7-5, no tocado por zona). Optional 2 (qrels temporales) queda como pregunta al owner (research §11-5).
- **Veredicto:** ✅ **approve** (`vanta-review`, contexto fresco).

## Notas

- `docs/index.md` y `llms.txt` son generados: se regeneran con `gen-index.mjs --write` y viajan en el commit de cierre.
- El plan file no se edita desde acá: su estado lo actualiza el orquestador vía campaign.
- La fila del Backlog se retira al cierre (DoD de la fila: spec + Cierre MGR).
- Gate D queda declarado: cualquier `pub` nuevo (p.ej. un `TemporalDecay` en `SearchProfileConfig`) requiere GO del owner; esta tarea no lo agrega.
