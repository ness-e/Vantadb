---
title: "MGR-08: Consolidación automática y grafo de reemplazo (spec + slice)"
kind: task
status: completed
description: "Re-define «consolidación L2→L3» contra el modelo real (el dream consolida L1; L2=escenas y L3=persona son stages separados) y especifica el grafo de reemplazo en sus dos planos (payload canónico vs aristas derivadas). Slice: nombre y test del gate TEC-18 (score de prioridad, no confianza)."
id: MGR-08
---

# MGR-08: Consolidación automática y grafo de reemplazo (spec + slice)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 17, wave 3)
- **Fuente:** `docs/dev/Backlog.md:264` (fila MGR-08, C4)
- **Esfuerzo:** 🟡 3d
- **Prioridad:** 🟠 Media
- **Tipo:** Rust (vanta-memory) + Docs (research)
- **Turns estimados:** 15
- **Medición:** `rg "pub fn consolidate\(" vanta-memory/src src` → `exit 1` (0 hits, sin cambio al cerrar) · `rg -c "" vanta-memory/src/core/dream/mod.rs` → 2276 al kickoff → **2435** al cerrar (+174/−15 del slice; la fila del plan midió 2061: +215 por MGR-07, commit `818f67d0c`, previo a esta tarea)
- **Creado:** 2026-12-23T00:00
- **last-synced:** 2026-12-23T00:00
- **Estado:** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `vantadb-mcp/src/dreams.rs` (tools `dream_*`) · `vanta-memory/src/services/pipeline_worker.rs` (`run_dream`, :637, :945) · `vantadb/native/src/lib.rs` · `vanta-memory/src/core/dream/mod.rs` (módulo de tests) |
| Callees | `core/record/l1_writer.rs` (`put_record_with_options`) · `core/record/l1_reader.rs` (`read_session_records`, `is_active_record`) · `core/ontology` (aristas `derived_from`) · `core/record/lifecycle.rs` (`mark_contradiction`) · `core/skill/conversation_add` (curación MGR-07) |
| Implicaciones | Sin cambio de firma pública: el slice agrega helpers privados y tests. No cambia el wire, ni `DreamRun`, ni `PromotionPlan`. El contrato MCP (`dream_tests`) no cambia. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vanta-memory/src/core/dream/mod.rs` (2276 L) · `vanta-memory/tests/dreaming.rs` (1146 L) · `vantadb-mcp/tests/dream_tests.rs` (496 L) · `docs/dev/architecture/adr/ADR-0070-governance-placement.md` (217 L) · `docs/dev/research/mgr-14-summary-versioning.md` (157 L) · `docs/dev/research/MGR-09-retention-policy.md` (254 L) · `docs/dev/tasks/complete/MGR-14.md` (142 L)
- **Archivos leídos por sección (declarado):** `vanta-memory/src/services/pipeline_worker.rs:1-160,600-1013` · `src/sdk/api/memory.rs:1810-1899,3230-3299,3440-3589` · `src/sdk/api/graph.rs:1-60` · `src/sdk/api/namespaces.rs:180-239` · `vanta-memory/src/core/record/l1_writer.rs:737-969` · `vanta-memory/src/core/record/l1_reader.rs:40-159` · `vantadb-mcp/src/handlers/tools.rs:4180-4249` · `docs/dev/avance/investigaciones.md:1-60`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `dream/mod.rs` → `core::abstractions`, `core::conversation`, `core::record::{l1_writer,l1_reader,lifecycle}`, `core::skill::conversation_add`, `vantadb::sdk` · `tests/dreaming.rs` → `vanta_memory::core::dream::{...}` · `vantadb-mcp/src/dreams.rs` → `vanta_memory::core::dream::{consolidate_session, plan_promotion, promote_dream_run, ...}`
- **Archivos que referencian a los editados (referencias entrantes):** `rg -l "core::dream" --glob '*.rs'` → `vantadb-mcp/src/dreams.rs`, `vanta-memory/src/services/pipeline_worker.rs`, `vantadb/native/src/lib.rs`, `vanta-memory/tests/{dreaming,art50_provenance}.rs` (18 callers de `consolidate_session` según CodeGraph)
- **Veredicto impacto:** **bajo**. Todo el código nuevo es privado (`fn`, no `pub fn`); los tests son aditivos. Los invariantes de L1 y del quality gate quedan intactos porque el slice no toca el camino de escritura.

## Contrato

"`cargo nextest run --profile audit -p vanta-memory --test dreaming` y `cargo nextest run --profile audit -p vantadb-mcp --test dream_tests` pasan, y el gate de auto-promoción TEC-18 usa un score de prioridad nombrado y testeado (derivado de `priority/100`, no de confianza calibrada), con la redefinición de «consolidación L2→L3» declarada contra el modelo L1 real del dream."

## Spec (SDD)

- **ref:** `docs/dev/research/mgr-08-consolidation.md` (a escribir en esta tarea) + fila `docs/dev/Backlog.md:264` + `vanta-memory/src/core/dream/mod.rs:1-38` (contrato del módulo)
- **delta:**

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Se construye `consolidate(ns)` público? | A: no — el camino existente es `consolidate_session` (idle, revisable) + `plan_promotion`/`promote_dream_run` (gate de calidad) / B: sí, un wrapper nuevo — duplica la fuente y exige Gate D de API pública | A | ✅ decidido-por-evidencia: las piezas existen y están cableadas (`pipeline_worker.rs:637,945`; `vantadb-mcp/src/dreams.rs:225-280`); `rg "pub fn consolidate\("` → exit 1 |
| 2 | ¿Qué es «L2→L3»? | A: el modelo real — L2 = escenas (`scene/<s>`) y L3 = persona (`persona/<s>`) son stages separados del worker que se encadenan por enqueue, no por consolidación (`pipeline_worker.rs:664-738,745-783`) / B: mantener la premisa del Backlog y mover el dream a L2→L3 | A | ✅ decidido-por-evidencia: el dream lee `l1/<s>` y escribe `dream/<s>/<run>` (`dream/mod.rs:1-38,1310-1470`); `TaskKind::L3` se encola desde `run_l2` (`:727-735`) |
| 3 | ¿El grafo de reemplazo tiene uno o dos planos? | A: dos — payload `MemoryRecord.superseded_by` (canónico) + aristas `superseded_by`/`supersedes_edge` (derivadas, solo por la API `supersede` y puts de registro completo) / B: un solo plano asumiendo que la promoción del dream crea las aristas | A | ✅ decidido-por-evidencia: `record_input` no lleva supersesión al nodo (`l1_writer.rs:799-818`); la supersesión L1 vive en el payload (`l1_reader.rs:85-90`); las aristas se crean en `memory.rs:1878-1889,3281-3292,3563-3575` pero el dream escribe por `MemoryInput` |
| 4 | ¿Se arregla el plano de grafo en esta tarea? | A: no — requiere API del core (`MemoryInput` con supersesión o un helper de aristas) → pregunta al owner en el Cierre MGR / B: forzar la arista desde el dream sin el campo del nodo — `reconcile_lineage_edges` la borraría en el siguiente put | A | ✅ decidido-por-evidencia: el campo del nodo es la fuente de reconciliación (`memory.rs:384-448`) |
| 5 | ¿`avg_confidence` mide confianza? | A: no — es la media de `priority/100`; renombrar a `mean_priority_score`, documentar y testear / B: usar la confianza del motor (`MemoryRecord.confidence`) en el gate TEC-18 | A en esta tarea (B queda como pregunta con medición) | ✅ decidido-por-evidencia: `dream/mod.rs:1454-1467` promedia `priority`; la confianza del motor ni siquiera entra al `DreamRun` |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:**
  - `consolidate_session` nunca muta `l1/<session>` (solo escribe `dream/<session>/<run_id>`).
  - `promote_dream_run` sigue idempotente (re-promote → todo `NOOP`), con quality gate fail-closed, `DELETE` acotado a `input_ids` y cuarentenados nunca borrados.
  - La API `supersede` del core (`memory.rs:3466-3583`) no se toca (fuera de zona).
  - `DreamRun`/`PromotionPlan`/`DreamConfig` no cambian de forma (wire JSON persistido).
  - Sin `pub fn`/tipo público nuevo (Gate D no dispara).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vanta-memory --test dreaming` · `cargo nextest run --profile audit -p vantadb-mcp --test dream_tests` · `cargo nextest run --profile audit -p vanta-memory --lib` · `cargo clippy -p vanta-memory --all-targets -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** el plano de grafo de la supersesión no se actualiza en la promoción del dream (requiere API del core → Gate D/Cierre MGR); el `apply` no es transaccional (batch de upserts idempotentes, documentado).

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda neta nueva — el slice reduce deuda (nombra honestamente el gate y fija con tests las dos premisas del modelo). El gap de dos planos queda documentado y con dueño propuesto, no empeorado.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Spec en `docs/dev/research/mgr-08-consolidation.md` + slice con tests + contrato de la fila verde |
| **Commit** | Commit atómico local con ID MGR-08 vía `dev-tools/git-commit-isolated.ps1` |
| **Release** | N/A — cambio interno de `vanta-memory` sin cambio de wire público; lo justifica el research doc |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest)
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `writing-guidelines`, `writing-plans`, `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development` (SDP v3, `pinned: []`) + `documentation-skill` (obligatoria AGENTS.md Regla 3 al tocar `docs/`).

## Investigation Notes

- El dream **es** la consolidación de L1: `consolidate_session` escanea `l1/<s>`, deduplica por hash, resuelve contradicciones (MEM-60), normaliza fechas relativas, corre el `Dreamer` opcional y persiste en `dream/<s>/<run>`; nunca toca el original (`dream/mod.rs:1-38`).
- La promoción es L1→L1: `build_promotion` calcula el diff por `(namespace, key)` con quality gate (supersede resoluble + TrustGuard de persona) y `promote_dream_run_with_config` aplica upserts idempotentes (`:861-1001,1154-1299`).
- L2 y L3 son otros stages: `run_l2_inner` extrae escenas a `scene/<s>` y encola `TaskKind::L3` (`pipeline_worker.rs:664-738`); `run_l3_inner` genera persona en `persona/<s>` (`:745-783`). El auto-cascade TEC-18 también existe ahí, no en el dream.
- El grafo de reemplazo: el campo `superseded_by` es canónico; las aristas `superseded_by`/`supersedes_edge` son navegabilidad derivada (`graph.rs:21-27`) que solo crean `supersede` y los puts de registro completo (`memory.rs:1878-1889,3281-3292,3563-3575`). La promoción del dream escribe por `MemoryInput` → solo actualiza el payload; `read_active_*` filtra a propósito los dos planos (`l1_reader.rs:81-103,131-139` + `namespaces.rs:203-217`).
- `avg_confidence` (TEC-18) es `Σ priority / (n × 100)`; una `priority` de 85 da 0.85 aunque la confianza del motor sea otra (`dream/mod.rs:1454-1467`).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 (L2→L3 resuelta: no aplica; transaccionalidad: idempotente documentado + pregunta al owner) |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no toca trust boundaries ni dependencias: helpers privados sobre records ya leídos en memoria. No aplica.
- [x] **PERFORMANCE** — no hot path: la media ya se calculaba una vez por run con `auto_promote_safe`; extraerla a un helper no cambia el orden (O(n) sobre la vista consolidada). No aplica benchmark.

## Steps

### Step 1: RED — tests del gate TEC-18 con nombre honesto
- **Archivos:** `vanta-memory/src/core/dream/mod.rs`
- **Acción:** agregar tests inline que fallen por la razón correcta (funciones inexistentes): `mean_priority_score` promedia `priority/100` y no lee `metadata.confidence_score`; vista vacía → 1.0 (decisión declarada; el guard es `inputs_scanned > 0`); `auto_promotion_eligible` exige 0 contradicciones, inputs > 0 y umbral 0.85 inclusive.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --lib -E 'test(dream::tests)'` → 3 tests nuevos FALLAN (cannot find function)
- **Estado:** ✅ COMPLETED (RED medido: 6 errores E0425 «cannot find function» para `mean_priority_score` ×2 y `auto_promotion_eligible` ×4)

### Step 2: GREEN — extraer `mean_priority_score` + `auto_promotion_eligible`
- **Archivos:** `vanta-memory/src/core/dream/mod.rs`
- **Acción:** implementar los dos helpers privados con doc de contrato (score de prioridad, no confianza calibrada), constante `AUTO_PROMOTION_PRIORITY_BAR = 0.85`, y re-cablear el bloque TEC-18 (`:1451-1467`) sin cambiar comportamiento (misma fórmula, mismas condiciones, mismo orden).
- **Verify:** los tests RED del Step 1 pasan + `cargo nextest run --profile audit -p vanta-memory --lib`
- **Estado:** ✅ COMPLETED (33/33 `dream::tests` incl. el test del call-site `auto_promote_safe`; suite `-p vanta-memory --lib` 507/507; clippy exigió colapsar el `if` anidado, mismo cortocircuito)

### Step 3: Pins de integración del modelo (contrato de la fila)
- **Archivos:** `vanta-memory/tests/dreaming.rs`
- **Acción:** dos tests de caracterización con su motivo escrito: (a) la promoción de una supersesión escribe el puntero en el payload y deja el plano de motor/grafo intacto (documenta el gap medido, no lo arregla); (b) una pasada del dream no escribe namespaces de L2 (`scene/`) ni L3 (`persona/`) — el dream es L1.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --test dreaming`
- **Estado:** ✅ COMPLETED (20/20: 18 existentes + 2 pins; fallan a propósito si el modelo cambia)

### Step 4: VERIFY full scoped
- **Archivos:** `vanta-memory/`, `vantadb-mcp/` (sin edición)
- **Acción:** `cargo fmt --check`, `cargo clippy -p vanta-memory --all-targets -- -D warnings`, contrato de la fila (dreaming + dream_tests), `scripts/validate-docs-coverage.ps1`.
- **Verify:** todo verde
- **Estado:** ✅ COMPLETED (fmt 0 · clippy 0 · dream_tests 12/12 · dreaming 20/20 · docs coverage 0 gaps · check-links 0 · check-docs all clear)

### Step 5: Spec + Cierre MGR + commit
- **Archivos:** `docs/dev/research/mgr-08-consolidation.md`, `docs/dev/tasks/MGR-08.md`, `docs/dev/Backlog.md`, `docs/dev/avance/investigaciones.md`, `docs/index.md`, `llms.txt`
- **Acción:** escribir el research con la redefinición (escalera L0→L1→dream→promoción→L2→L3), los dos planos del grafo de reemplazo, decisiones, invariantes, preguntas al owner (§Gate D) y el plan de implementación (Cierre MGR). Registrar review P2-01 y commit local.
- **Verify:** `pwsh scripts/validate-docs-coverage.ps1` → 0 gaps; commit con ID MGR-08
- **Estado:** ✅ COMPLETED (spec + Cierre MGR escritos · gates docs verdes · review P2-01 APPROVE · commit local con ID; hash no auto-referenciable)

## Dependencias
- MGR-01 ✅ (governance placement, ADR-0070)
- MGR-14 ✅ (el resumen del context es terminal; la promoción ocurre en el dream)
- MGR-15 depende de esta tarea (minería de patrones sobre `DreamRun`)

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente distinto del implementador, contexto fresco) → **APPROVE**
- **Premisa (H-07):** CONFIRMADA — re-ejecutada por el revisor: `rg "pub fn consolidate\(" vanta-memory/src src` → exit 1 (repo-wide también); `rg -c "" vanta-memory/src/core/dream/mod.rs` → 2380 en ese momento = 2276 kickoff (2061 del plan + 215 de MGR-07 `818f67d0c`) + 119/−15 del slice; 2435 al cerrar tras el test del call-site. «El dream opera L1, no L2→L3» se sostiene contra el código.
- **Enfoque:** correcto — re-definir la premisa contra el modelo real y no construir `consolidate(ns)`; el gap del plano derivado se documenta con opciones A–D y dueño (Cierre MGR Q1) en vez de forzar una arista que `reconcile_lineage_edges` (`memory.rs:390`) borraría.
- **Cómo se probó:** el revisor re-ejecutó el contrato → dreaming **20/20**, dream_tests **12/12**; extras: lib 506/506 (al momento), clippy 0, fmt 0, docs coverage 0 gaps, check-links/check-docs verdes. Los tests nuevos discriminan (0.65 vs 0.5 si leyera `metadata.confidence_score`, vs 65 si no dividiera); los pins tienen control positivo.
- **Hallazgos del revisor:** 0 Critical / 0 High / 0 Medium · 4 Low + 1 Nit:
  - [Low] `docs/dev/Backlog-negocio.md:148` modificado: **WIP ajeno pre-existente** (ya estaba modificado al kickoff) — no se toca ni se commitea; se declara acá.
  - [Low] plan file con bookkeeping de otros carriles (GOV-05/MGR-11): ya estaba modificado al kickoff; mi commit NO lo incluye (el orquestador lo serializa).
  - [Low] Medición de líneas stale → corregida en Metadata (2276 kickoff → 2435 al cerrar).
  - [Low] call-site TEC-18 sin test (pre-existente) → **cerrado en este slice**: `auto_promote_safe_applies_the_run_only_when_the_gate_clears` (ON promueve la fecha normalizada, OFF no).
  - [Nit] precisión del doc `confidence_score` (`or_insert`) → corregida.
- **Veredicto:** ✅ APPROVE (los Lows accionables se atendieron post-dictamen sin tocar los caminos revisados; contrato re-ejecutado tras el cambio: lib 507/507, dreaming 20/20, dream_tests 12/12, clippy/fmt 0).
- **Checklist anti-hábitos tóxicos:** no se debilitó el quality bar; sin `unwrap`/`expect` nuevos en código de producción (los tests usan el patrón existente del módulo); sin API pública nueva (Gate D no dispara); tests en el mismo commit que el código.

## Notas
- La fila del Backlog usa `docs/dev/Backlog.md` como fuente; el path exacto de la fila cambia al mover filas — se cita `:264` al kickoff.
- `vantadb-mcp/src/handlers/resources.rs:88` declara `dream_consolidate` required `namespace` y `dream_promote` required `dream_id`, mientras `dreams.rs` valida `session_key`/`run_id` (drift de docs): NOTICED BUT NOT TOUCHING (fuera de zona; fila a asignar por el orquestador si se confirma).
