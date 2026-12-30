---
title: "MGR-14: Versionado de resúmenes del context engine (spec + slice)"
kind: task
status: completed
description: "Versiona el resumen de compactación del context engine: formato [compacted vN M chars] con el legacy como v1, resumen terminal al recomprimir, y promoción fuera del engine (dream + MemoryRecord.version). Spec + slice con tests."
id: MGR-14
---

# MGR-14: Versionado de resúmenes del context engine (spec + slice)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 13)
- **Fuente:** `docs/dev/Backlog.md:278` (fila MGR-14, D3)
- **Esfuerzo:** 🟡 3d
- **Prioridad:** 🟠 Media
- **Tipo:** Rust (vanta-memory) + Docs (research)
- **Turns estimados:** 15
- **Medición:** `rg -n "summary.*version|version.*summary" vanta-memory/src` → `exit 1` (0 campos de versión, re-medido 2026-12-22)
- **Creado:** 2026-12-22T00:00
- **last-synced:** 2026-12-22T00:00
- **Estado:** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `vanta-memory/src/services/pipeline_worker.rs` (`assemble_with_recall` :873) · `context_engine/code_provider.rs` (:430) · `context_engine/mmd_injector.rs` · `vantadb-mcp/src/context.rs` · `vantadb/native/src/lib.rs` |
| Callees | `context_engine/{compressor,token_estimator,types,spill,report_store}.rs` · `crate::offload` (cursor) |
| Implicaciones | Sin cambio de firma pública: `stub_message`/`is_compaction_stub` son privados/`pub(crate)`. El formato del stub es texto persistido en `context/<s>/__assembled` → el parser debe seguir aceptando el formato legacy. No cambia el contrato de spill (un stub, versionado o no, no se re-reporta). `CompactionReport` no cambia de forma. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vanta-memory/src/context_engine/engine.rs` (974 L) · `compressor.rs` (283 L) · `mod.rs` (44 L) · `types.rs` (210 L) · `spill.rs` (512 L) · `token_estimator.rs` (478 L) · `report_store.rs` (198 L) · `vanta-memory/tests/context_engine.rs` (353 L) · `vanta-memory/tests/dreaming.rs` (cabecera) · `ADR-0070-governance-placement.md` (cabecera) · `docs/wiki/modules/memory-budget.md`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `engine.rs` → `compressor`, `mmd::TaskMemory`, `token_estimator`, `types` · `token_estimator.rs` → `engine::{as_sink, deleted_unit_entry, is_compaction_stub, SpillSink}` · `spill.rs` → `engine::SpillSink`, `types` · `pipeline_worker.rs` → `assemble_with_recall`, `load_active`, `record_compaction_report`, `build_memory_scores`, `SpillStorage`, `DbSpillSink`
- **Archivos que referencian a los editados (referencias entrantes):** `rg -l "context_engine" --glob '!vanta-memory/**' --glob '*.rs' .` → `vantadb/native/src/lib.rs`, `vantadb-mcp/src/context.rs`, `vantadb-mcp/tests/context_tests.rs` · `rg "is_compaction_stub"` → solo `engine.rs` y `token_estimator.rs` · `stub_message` → solo `engine.rs`
- **Veredicto impacto:** **bajo**. El único contrato observado afuera es el texto del stub (persistido); se mantiene el parseo legacy y los consumidores externos solo ven `ChatMessage`/`CompactionReport` sin cambio de forma.

## Contrato

"cargo nextest run --profile audit -p vanta-memory --test context_engine --test dreaming pasa y el versionado del resumen se usa al recomprimir: un mensaje cuyo contenido ya es un resumen (v1+) nunca se vuelve a resumir in-place y su longitud original registrada no degrada."

## Spec (SDD)

- **ref:** `docs/dev/research/mgr-14-summary-versioning.md` (este task) + fila `docs/dev/Backlog.md:278` + `vanta-memory/src/context_engine/engine.rs:403-413` (guard existente)
- **delta:**

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde vive la versión del resumen | A: en el texto del stub (`[compacted v1 N chars]`) — sobrevive serialización/persistencia sin cambio de tipo (cuesta 3 chars por stub) / B: campo nuevo en `ChatMessage` — tipado pero duplica la fuente de verdad y cambia el wire type / C: campo en `CompactionReport` — solo auditoría, no se puede usar al recomprimir | A | ✅ decidido-por-evidencia: el stub es el único artefacto que cruza corridas (`__assembled` persiste `messages`); `types.rs:24-32` no tiene campo de versión y `CompactionReport` es un evento por pase, no estado por mensaje |
| 2 | Qué significa "v1" | A: el resumen describe el contenido ORIGINAL escrito por la cascada mild (stub = puntero + longitud) / B: un contador que sube en cada recompresión | A | ✅ decidido-por-evidencia: `stub_message` (engine.rs:403-413) no resume contenido, solo lo sustituye por `[compacted N chars]`; el payload real vive en spill (`spill.rs:3-8`) |
| 3 | Cuándo se promueve | A: fuera del engine: el dream consolida el original spilleado en un `MemoryRecord` (que ya tiene `version`, `dream/mod.rs:948-989` quality gate) y la copia L1 es la que se versiona/promueve / B: el engine regenera el stub in-place desde spill y sube la versión | A | ✅ decidido-por-evidencia: el engine es store-free por diseño (`engine.rs:16-20`) y no puede leer spill; invariant 1 del dream: L1 nunca se muta (`dream/mod.rs:15-18`) |
| 4 | Cómo se descarta | A: con el mensaje (aggressive/emergency delete) o por GC de retención del spill (`spill.rs:188-222`, `MIN_RETENTION_DAYS`); un resumen nunca "se borra solo" dejando el stub | A | ✅ decidido-por-evidencia: `deleted_unit_entry` ya excluye stubs del `chars_lost` (`engine.rs:545-558`); `reclaim_as_of` ya es el único GC (`spill.rs:184-222`) |
| 5 | Qué hace el engine al encontrar un resumen existente | A: tratarlo como terminal: `stub_message` retorna `None` y la cascada mild busca otra unidad / B: re-resumirlo (comportamiento actual, medido: `[compacted 300 chars]` → `[compacted 20 chars]`) | A | ✅ decidido-por-evidencia: B pierde la longitud original y cuenta payload ya perdido como pérdida nueva (doble conteo en `DiscardedUnit.chars_lost`) |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:**
  - El guard `summary > original` sigue revirtiendo (un stub nunca es más largo que el original).
  - Un stub nunca llega al `SpillSink` como si fuera payload (no doble spill).
  - El parseo acepta el formato legacy `[compacted N chars]` (payloads persistidos en `__assembled`) y lo trata como v1.
  - El engine sigue siendo LLM-free y store-free.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vanta-memory --test context_engine --test dreaming` (contrato) · `cargo clippy -p vanta-memory --all-targets -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** métrica de fidelidad semántica del resumen (el guard solo mide longitud) y la deriva acumulativa multi-corrida quedan para MGR-08 (consolidación) o un FIND futuro; `millis_to_iso8601` duplicada en `dream/mod.rs:505` fuera de esta zona.

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (el cambio reduce deuda: elimina el re-resumen de resúmenes).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Spec en `docs/dev/research/mgr-14-summary-versioning.md` + slice con tests RED→GREEN + contrato verde |
| **Commit** | Commit atómico local con ID MGR-14 vía `dev-tools/git-commit-isolated.ps1` |
| **Release** | N/A — cambio interno de `vanta-memory`, sin cambio de wire público ni de versión; lo justifica `doc` de research |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest)
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP):** `spec-driven-development` (spec del task), `writing-plans` (descomposición), `context-engineering` (jerarquía de contexto), `documentation-and-adrs` (research doc con frontmatter) · SDP sin candidatos adicionales.

## Investigation Notes

- `stub_message` (engine.rs:403-413) toma el contenido, calcula `[compacted N chars]` y solo revierte si el stub no es más corto. Con un contenido que YA es un stub (p. ej. 20 chars), el segundo stub (19 chars) es más corto → reemplaza y **pierde N=300**.
- `mild_cascade` no excluye stubs de sus candidatos (`unit_score` no consulta `is_compaction_stub`), así que el caso es alcanzable en una segunda corrida sobre historial ya compactado (el host mantiene el historial compactado como working set).
- `is_compaction_stub` (engine.rs:436-441) ya parsea el formato exacto; es el único parser del stub (usado por spill/discard en `engine.rs` y `token_estimator.rs`).
- El quality gate del dream (`dream/mod.rs:948-990`) y la inmutabilidad de L1 (`dream/mod.rs:13-31`, `tests/dreaming.rs:11-22`) confirman que la promoción real de una memoria consolidada ocurre fuera del engine y ya está versionada por `MemoryRecord.version`.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 4 |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no toca trust boundaries ni dependencias: parseo de string del propio stub con `strip_prefix/suffix`, sin input externo nuevo. No aplica.
- [x] **PERFORMANCE** — no hot path: una comparación de prefijo por mensaje candidato en la cascada mild (O(1) por mensaje, mismo orden que el `chars().count()` ya existente). No aplica benchmark.

## Steps

### Step 1: RED — tests de versión y terminalidad del resumen
- **Archivos:** `vanta-memory/src/context_engine/engine.rs`
- **Acción:** agregar tests unitarios que fallen por la razón correcta: (1) `summary_version` parsea legacy → v1, versionado → vN, no-stub → None; (2) `stub_message` sobre un contenido que ya es resumen retorna `None` y no muta; (3) re-assemble sobre historial compactado no degrada la longitud registrada ni crea eventos `Stubbed` nuevos con `chars_lost > 0` sobre stubs.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --lib -E 'test(context_engine::engine::tests)'` → 3 tests nuevos FALLAN
- **Estado:** ✅ COMPLETED (RED medido: `[compacted 900 chars]` → `[compacted 21 chars]`; `stub_message` → `Some(...)`)

### Step 2: GREEN — parser versionado + resumen terminal
- **Archivos:** `vanta-memory/src/context_engine/engine.rs`
- **Acción:** `summary_version(content) -> Option<u32>` (privada): `[compacted vN M chars]` → Some(N), `[compacted M chars]` → Some(1); `is_compaction_stub` delega en ella; `stub_message` retorna `None` si el original ya es resumen; el stub nuevo se escribe `[compacted v1 M chars]`.
- **Verify:** los tests RED del Step 1 pasan
- **Estado:** ✅ COMPLETED (13/13 unit; 503/503 suite `-p vanta-memory --lib`)

### Step 3: VERIFY full scoped
- **Archivos:** `vanta-memory/` (sin edición)
- **Acción:** `cargo fmt --check`, `cargo clippy -p vanta-memory --all-targets -- -D warnings`, contrato exacto, `scripts/validate-docs-coverage.ps1`
- **Verify:** todo verde
- **Estado:** ✅ COMPLETED (fmt ✅ · clippy ✅ · contrato 27/27 ✅ · docs coverage 0 gaps ✅)

### Step 4: Spec + cierre
- **Archivos:** `docs/dev/research/mgr-14-summary-versioning.md`, `docs/dev/tasks/MGR-14.md`, fila del Backlog
- **Acción:** escribir el research doc con el modelo de versionado (qué se versiona, cuándo se promueve, cómo se descarta, invariantes, decisiones y preguntas abiertas), registrar review P2-01 y commit local.
- **Verify:** `pwsh scripts/validate-docs-coverage.ps1` → 0 gaps; commit con ID MGR-14
- **Estado:** ✅ COMPLETED (spec escrita · review P2-01 APPROVE · commit local con ID)

## Dependencias
- MGR-01 ✅ (governance placement, ADR-0070)
- MGR-08 depende de esta tarea (política de resúmenes) — handoff en el research doc

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente distinto del implementador, contexto fresco) → **APPROVE**
- **Premisa (H-07):** **confirmada** — re-ejecutada por el revisor: `git grep -n -E "summary.*version|version.*summary" HEAD -- vanta-memory/src` → exit 1, 0 hits (estado de kickoff: la fila se sostiene); working tree → 11 hits, todos `summary_version` en `engine.rs` (el entregable esperado, no una refutación).
- **Enfoque:** correcto y mínimo — versión en el texto del stub (única opción que sobrevive `__assembled` + reportes append-only sin cambiar el wire type); terminalidad en `stub_message` es el fix real; parser único (`is_compaction_stub` delega).
- **Cómo se probó:** el revisor re-ejecutó el contrato → **27/27 passed**; unit del módulo → **13/13 passed**; los asserts sobre `v2` fallarían sin la regla de terminalidad (el guard de longitud no los frena), así que los tests no pasan por casualidad; compatibilidad legacy cubierta; sin regresión en spill ni en el guard.
- **Hallazgos del revisor (LOW, no bloqueantes):** drift de comentarios en `ADR-0029:121,152` y `tests/context_engine.rs:112` (fuera de la zona declarada; los de `context_engine/` se corrigieron en este commit) · `summary_version` acepta `v0` como generación desconocida y la trata como terminal (documentado en el doc comment: lado seguro) · `docs/dev/Backlog-negocio.md` tiene WIP ajeno en el working tree (no se commiteó).
- **Checklist anti-hábitos tóxicos:** no se debilitó el quality bar; el guard heredado sigue activo; sin `unwrap`/`expect` nuevos en código de producción; sin API pública nueva (Gate D no aplica); tests en el mismo commit que el código.
