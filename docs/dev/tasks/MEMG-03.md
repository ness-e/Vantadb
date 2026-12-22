---
title: "MEMG-03: Linaje L1-L3: query de linaje con scope para persona + procedencia a nivel mensaje"
kind: task
status: active
description: "Residual real de MEMG-03: la query de linaje del layer con scope de persona (ausente, ADR-0066:460-461) se cierra como composición de API pública con el límite de scope pineado por tests; la procedencia a nivel mensaje se decide/documenta con techo. D1b ya está implementado y no se rehace."
tags: [vantadb, vanta-memory, graph, lineage, scope, persona]
---

# MEMG-03: Linaje L1–L3: residual real (query con scope + procedencia a nivel mensaje)

- **Plan file:** [2026-12-21-batch-01-prioridad-alta](../plans/2026-12-21-batch-01-prioridad-alta.md) (Task 18, fila de la tabla `MEMG-03`, wave 4)
- **Fuente:** fila `MEMG-03` del Backlog (retirada en este cierre; el registro vive en `docs/dev/avance/activo/vanta-memory.md`) · `ADR-0066` §Relation to FIND-296 (`:449-465`) · `FIND-756` / `FIND-756-impl` · `FIND-772`
- **Esfuerzo:** 🔴 2sem appetite · **Prioridad:** 🟠 P1 · **Tipo:** Rust (core test + vanta-memory test + docs)
- **Dependencias:** `MEMG-05` ✅ (cerrada; esta tarea no toca `memory.rs` en código) · `FIND-756` ✅ (`5a206d93f`) · `FIND-772` ✅
- **Medición:** `rg -n "fn reconcile_lineage_edges" src/sdk/api/memory.rs` → `390` · `rg -n "fn ensure_lineage_edge" vanta-memory/src/core/ontology/mod.rs` → `274` · `rg -n "fn l0_namespace" vanta-memory/src/core/conversation/l0_recorder.rs` → `667` (re-ejecutada al cierre: sin cambio)
- **Estado (task status):** ⏳ IN PROGRESS
- **Incógnitas (uphill):** 0 abiertas (resueltas en DISCOVERY: ver §Incógnitas)
- **Pendientes (downhill):** 1 step (Step 5: commit tras el review)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `tests/memory_graph_lineage.rs` (contrato del plan) · `vanta-memory/tests/lineage_graph.rs` (home del linaje) · consumidores de `read_scoped_persona` (`auto_recall.rs:660-666`, `benchmarks/find928_recall_breakdown.rs`) |
| Callees | `vantadb::sdk::{memory_node_id, Embedded, MemoryInput, EdgeRecord}` · `graph_bfs` / `graph_bfs_filtered` (`src/sdk/graph.rs:50,89`) · `TraversalDirection` (`src/graph.rs:29-34`) · `profile_namespace` / `build_profile_isolation_scope` / `sync_persona_to_scope` (`profile_sync.rs:41,65,116`) · `ensure_lineage_edge` (`ontology/mod.rs:274`) · `audit_lineage`/`backfill_lineage` (`l1_writer.rs:1252,1335`) |
| Implicaciones | Sin cambio de comportamiento, sin símbolos públicos nuevos, sin wire change, sin migración. Tests nuevos (caracterización del contrato) + doc comments. `tests/api/public-api.txt` no cambia. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos o secciones funcionales íntegras):**
  - `vanta-memory/src/core/ontology/mod.rs` (1-100, 220-331: `ensure_lineage_edge` con su techo check-then-act `:265-270` y sus 3 tests `:368-446`).
  - `vanta-memory/src/core/record/l1_writer.rs` (540-679 Phase 3b D1b; 860-979 sitio por-record + `provenance_ids`; 980-1399 census/backfill/`ParentResolver`).
  - `vanta-memory/src/core/profile/profile_sync.rs` (completo, 239 líneas: scope, sync D5, `read_scoped_persona`).
  - `src/sdk/api/memory.rs` (`reconcile_lineage_edges` `:384-444`, uso en `bulk_import_stream` `:4513-4533`).
  - `src/graph.rs` (`TraversalDirection` `:23-45`, `bfs_traverse` `:66-112`, `bfs_traverse_filtered` `:121-207`).
  - `src/sdk/graph.rs` (superficie pública `graph_bfs` `:50`, `graph_bfs_filtered` `:89`).
  - `tests/memory_graph_lineage.rs` (completo, 12 tests) · `vanta-memory/tests/lineage_graph.rs` (1-519 + helpers, 14 tests).
  - `docs/dev/architecture/adr/ADR-0066-lineage-endpoints-are-memory-record-nodes.md` (1-260, 400-486).
  - `docs/dev/tasks/FIND-756-impl.md` · `docs/dev/tasks/complete/FIND-756.md` · `docs/dev/tasks/complete/FIND-772.md`.
  - `.opencode/rules/core-engine.md` · `.opencode/rules/api-contract.md` · `.opencode/references/clean-code-clean-architecture.md` (Apéndice V, `:646-685`).
- **Archivos referenciados hacia dentro (imports/deps):** `profile_sync.rs` importa `get_persona`/`PersonaError`, `strip_scene_navigation`, `sanitize_component`/`now_ms`, `MemoryInput`/`MemoryMetadata`; `lineage_graph.rs` importa `put_record`, `apply_dedup_batch`, `scene`, `persona`, `profile`, `audit_lineage`/`backfill_lineage`.
- **Referencias entrantes (grep):** `read_scoped_persona` → `auto_recall.rs:662`, `profile/mod.rs:8`, tests `recall.rs:262`, `find928_recall_breakdown.rs:232`; `sync_persona_to_scope` → `profile/mod.rs`, `recall.rs`, `lineage_graph.rs:441`; `profile_namespace` → `auto_recall.rs:660`, `cascade_forget.rs:472`, `profile/mod.rs`, `profile_sync.rs`.
- **Veredicto impacto:** **BAJO** — aditivo (tests + doc comments). No toca `memory.rs` en código, ni `ensure_lineage_edge`, ni el write path, ni el formato on-disk. `FIND-756-impl.md` está `status: active` y comparte `ontology/mod.rs`/`l1_writer.rs`/`lineage_graph.rs`: se declara la coordinación y no se cambia nada de lo que ese contrato entregó (sus tests siguen intactos).

## Contrato

"`cargo nextest run --profile audit -p vantadb --test memory_graph_lineage` pasa (incluye el test de scope: `Forward` desde una persona no alcanza otra persona de otro scope, `Both` sí — la fuga queda demostrada para que el test no sea vacuous) y `cargo nextest run --profile audit -p vanta-memory` pasa (incluye el test scoped: la query de `profile/{scope}/persona` devuelve solo los parents de su scope). Sin símbolos públicos nuevos; `tests/api/public-api.txt` sin cambio."

## Spec (SDD)

> Gate D evaluado: **NO disparado con la solución elegida** (cero símbolos públicos nuevos). La forma de la query la fija la evidencia, no una preferencia.

| # | Decisión | Opciones (+tradeoff) | Resuelto |
|---|----------|----------------------|----------|
| 1 | ¿La query scoped añade un símbolo público (`read_scoped_persona_lineage`) o es composición de la API existente? | A: composición `profile_namespace` + `memory_node_id` + `get_node`/`graph_bfs(Forward)` (pro: 0 símbolos nuevos, Gate D no dispara, mismo precedente que el contrato (b) original; contra: no hay helper con nombre). B: `pub fn` nueva en `profile_sync` (pro: API clara; contra: Gate D exige `question` al usuario y este sub-agente no tiene permiso `question`; 0 callers externos → superficie semver nueva sin consumidor, y un helper interno tendría que ser `#[doc(hidden)]`/`pub(crate)` (R-2), inalcanzable desde `tests/`). | ✅ **A** — decidido-por-evidencia: `core-engine.md` R-2 (`:16-20`, los helpers internos se marcan, no se prometen), el precedente `MEMG-03` original Spec #5 (`graph_bfs`/`get_node` existentes, "Gate D no dispara") y `rg` de callers de una query de linaje = 0 (`read_scoped_persona` es lectura de contenido, no linaje). |
| 2 | Dirección del traversal de linaje para una persona con scope | A: `Forward` + label `derived_from` (pro: el nodo persona solo expone sus propias aristas forward; la mitad reverse vive en el episodio y apunta a TODAS las personas que derivan de él). B: `Both` (contra: responde con la persona de otro scope → fuga de datos de persona entre scopes, el riesgo declarado del plan). | ✅ **A** — decidido-por-evidencia: `add_edge` crea la mitad reverse en el target (`src/sdk/api/graph.rs:462-465`); el test lo demuestra (Both alcanza B, Forward no). |
| 3 | Dónde vive el test scoped | A: `vanta-memory/tests/lineage_graph.rs` (pro: reusa `open_db`/`write_l1`/`generate_persona_for`/`forward` ya existentes; contra: zona compartida con `FIND-756-impl`, declarada). B: archivo nuevo (pro: zona propia; contra: duplica ~100 líneas de harness). | ✅ **A** — decidido-por-evidencia: reuso (ponytail), y `lineage_graph.rs` ya es el home de A1-A12 + backfill. |
| 4 | Procedencia a nivel mensaje (turnos L0) | A: diferir con techo declarado y upgrade path (pro: `l0_namespace` es privada (`l0_recorder.rs:667`), cada turno suma aristas, no hay consumer; contra: el parent L0 no es navegable). B: exportar `l0_namespace` + sumar turnos a `provenance_ids` (pro: cierra el hueco; contra: cambio público en vanta-memory, multiplica aristas por record, exige backfill, flip deliberado del 0 medido en A11b). | ✅ **A** — decidido-por-evidencia: `ADR-0066:455-459` ya lo declara diferido ("deferred for scope and volume, not for lack of an address"); el id queda canónico en `source_message_ids`/payload, solo falta la navegabilidad. Techo y upgrade path documentados en `provenance_ids` (`l1_writer.rs`). |
| 5 | Dónde se pinea la propiedad de scope a nivel core | A: `tests/memory_graph_lineage.rs` (pro: es el contrato del plan y ya aloja la query de linaje existente; contra: simula namespaces `profile/…`). B: solo en vanta-memory (contra: el contrato del plan corre el core test; la propiedad de dirección es del core). | ✅ **A** — decidido-por-evidencia: el contrato del plan nombra ese binario; la propiedad `Forward` vs `Both` es de `TraversalDirection` (core). |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:**
  1. La query de linaje de una persona con scope **nunca** devuelve otra persona: solo sigue aristas forward del nodo `profile/{scope}/persona`.
  2. `memory_node_id(ns, key)` no cambia (identidad estable); no se toca `src/sdk/serialization/mod.rs`.
  3. `ensure_lineage_edge` conserva precondición, `debug!` con `missing_node` y su `false`; su techo check-then-act queda declarado, no se empeora.
  4. `sync_persona_to_scope` sigue idempotente (early return por contenido) y sigue creando la arista D5.
  5. Ningún read de recall/MCP escribe.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --test memory_graph_lineage` · `cargo nextest run --profile audit -p vanta-memory` · `cargo fmt --check` · `cargo clippy -p vantadb --all-targets -- -D warnings` · `cargo clippy -p vanta-memory --all-targets -- -D warnings`.
- **Deuda pendiente:** procedencia a nivel mensaje (techo declarado, decisión A de Spec #4); `ParentResolver` resuelve padres de `profile/*` por homónimo global porque el record scoped no guarda su sesión (techo documentado, no empeorado).

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** cero o negativo — sin `unsafe`, sin deps nuevas, sin código de producción nuevo. El cambio **pagina** deuda de documentación: el techo del `ParentResolver` y la decisión de procedencia quedan escritos junto al código que los sufre.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato del task file: core test de scope ✅ + vanta-memory scoped test ✅ + decisión de (b) documentada con techo + fmt/clippy/nextest scoped + review P2-01 por agente distinto |
| **Commit** | Commit local atómico conventional `test(...)`/`docs(...)` con ID, índice aislado + verificación por contenido (`git-commit-isolated.ps1`); ⛔ sin push |
| **Release** | N/A — sin cambio user-visible (no hay bump de changelog: tests + docs internos) |

## Herramientas necesarias

- Terminal Rust (`cargo nextest`/`clippy`/`fmt`) con `-p` (nunca raíz).
- `codegraph_codegraph_explore` (blast radius) · `codebase-memory-mcp_*` (architecture/coverage).
- `pwsh dev-tools/ocr-review.ps1 -Format json` (OCR delegation al cierre).

**Skills cargadas (SDP v3, `campaign_discover_skills_v2` BUILD):** `campaign-executor` (base tipo Rust core) · `progreso` (base) · `ponytail` (base) · `test-driven-development` (pinned tests/fix) · `systematic-debugging` (pinned tests/fix) · `source-driven-development` (base) · `doubt-driven-development` (base) · `incremental-implementation` (lifecycle BUILD). Justificación por skill: la tarea es Rust core con tests y cierre de pipeline; TDD y debugging son pins de política por `tests/`.

## Investigation Notes

- **D1b ya está hecho (no rehacer):** `l1_writer.rs:585-616` (Phase 3b) crea las aristas del batch tras el commit y el prune; `5a206d93f` (2026-12-06). `ADR-0066` accepted. El «L1 batch-flushed sin linkage (D1b)» de la fila queda **refutado** como residual.
- **`FIND-772` ya está cerrado:** `audit_lineage` (`l1_writer.rs:1252`) y `backfill_lineage` (`:1335`) existen, con idempotencia probada y decisión #5 para `profile/…` (resolver por homónimo único del índice `l1/*`). La fila del Backlog `:570` que lo cita está stale (no es de esta tarea retirarla).
- **`ADR-0066` §Relation (`:449-465`) deja 3 residuos:** D1b (hecho), procedencia a nivel mensaje (diferida), query con scope para persona (ausente). Los dos últimos son esta tarea.
- **`ensure_lineage_edge` es punto único** (`ontology/mod.rs:274`) con 6 sitios de producción: `scene_index.rs:247`, `persona_generator.rs:492,505`, `profile_sync.rs:185`, `l1_writer.rs:608,921` + backfill `:1358`.
- **`FIND-756-impl.md` sigue `status: active`** aunque su trabajo está entregado; su zona incluye `ontology/mod.rs`, `l1_writer.rs`, `lineage_graph.rs` y `profile_sync.rs`. Coordinación declarada: esta tarea no cambia comportamiento ni reescribe su contrato; solo añade un test al final de `lineage_graph.rs` y doc comments.
- **`codebase-memory-mcp_detect_changes`** sobre `main...HEAD` devuelve 3746 archivos (toda la rama desde el merge-base) y no representa el blast radius de esta tarea; el blast radius se midió con `codegraph_codegraph_explore` + greps citados arriba. `check_index_coverage` de los 6 paths clave: `no_recorded_issue` (metadata_changed → releer fuente, hecho).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — resueltas: D1b hecho; query con scope = composición; (b) = diferido con techo |
| Pendientes de ejecución (downhill) | 1 step (commit tras el review) |
| % completado | 80% (4/5) |

## Fases explícitas — SECURITY | PERFORMANCE

- [-] **SECURITY** — no toca trust boundary nuevo (tests + docs; sin input de usuario, sin FFI, sin red, sin deps, sin escritura). El test de scope ES la aserción de seguridad: no filtrar datos de persona entre scopes.
- [-] **PERFORMANCE** — no toca hot path (solo tests y comentarios). No aplica medición.

## Steps

### Step 1: Documentar los techos de la capa scoped en `l1_writer.rs`
- **Archivos:** `vanta-memory/src/core/record/l1_writer.rs`
- **Acción:** extender el doc de `provenance_ids` (`:933-939`) con la decisión de procedencia a nivel mensaje + techo + upgrade path, y el doc de `ParentResolver::resolve` (`:1158-1164`) con la ambigüedad de sesión del homónimo para `profile/*`. Doc-only.
- **Verify:** `cargo check -p vanta-memory`
- **Estado:** ✅ COMPLETED

### Step 2: Test core de scope de la query de linaje
- **Archivos:** `tests/memory_graph_lineage.rs`
- **Acción:** test `scoped_lineage_query_does_not_cross_persona_scopes`: dos personas en namespaces `profile/…` distintos derivadas del mismo episodio; `graph_bfs(Forward)` desde A contiene el episodio y **no** a B; `graph_bfs(Both)` desde A **sí** alcanza a B (mitad reverse en el episodio) → el test no es vacuous.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test memory_graph_lineage`
- **Estado:** ✅ COMPLETED

### Step 3: Query scoped de persona + test en vanta-memory
- **Archivos:** `vanta-memory/tests/lineage_graph.rs`
- **Acción:** helper `scoped_lineage(db, isolation)` (forward `derived_from` de `profile/{scope}/persona`) + test `scoped_persona_lineage_query_stays_inside_its_scope`: sincronizar la misma persona a dos scopes, la query de A devuelve solo sus parents y nunca el nodo persona de B; `Both` alcanza B (fuga demostrada), `Forward` no.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --test lineage_graph`
- **Estado:** ✅ COMPLETED

### Step 4: Cerrar documentación y registro
- **Archivos:** `docs/dev/tasks/MEMG-03.md`, `docs/dev/architecture/adr/ADR-0066-lineage-endpoints-are-memory-record-nodes.md` (addendum de evidencia, sin cambiar la decisión), `docs/dev/Backlog.md` (retirar la fila `MEMG-03`), `docs/dev/avance/activo/vanta-memory.md`
- **Acción:** registrar la resolución (a) redefinida y (b) decidida con techo; retirar la fila del Backlog; entrada de avance.
- **Verify:** `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; pwsh scripts/validate-docs-coverage.ps1`
- **Estado:** ✅ COMPLETED

### Step 5: Verify del contrato + review P2-01 + commit local
- **Archivos:** todos los tocados
- **Acción:** contrato del plan completo, `fmt`, `clippy` de los 2 crates, OCR delegation, review por `vanta-review` (agente distinto), commit con `dev-tools/git-commit-isolated.ps1`, `skill progreso`.
- **Verify:** contrato §Contrato + DoD.
- **Estado:** ⏳ IN PROGRESS — contrato ✅ (13/13 · 859/2 · clippy/fmt 0 · OCR 0 Critical/High · docs gates 0/0/0); review P2-01 lanzado a `vanta-review` (`ses_d62566c0bffeJA4adJCYgOWmV6`, contexto fresco ≠ autor `ses_d62692fe2ffeVYArMj8Kxx8gso`); falta aplicar hallazgos + commit.

## Verificación

- `cargo nextest run --profile audit -p vantadb --test memory_graph_lineage --build-jobs 2` → **13 passed** (12 previos + el de scope).
- `cargo nextest run --profile audit -p vanta-memory --test lineage_graph --build-jobs 2` → **15 passed** (14 previos + el scoped).
- `cargo nextest run --profile audit -p vanta-memory --build-jobs 2` → **859 passed, 2 skipped** (skips pre-existentes por feature).
- `cargo clippy -p vantadb --all-targets -- -D warnings` → 0 · `cargo clippy -p vanta-memory --all-targets -- -D warnings` → 0 · `cargo fmt -p vantadb -p vanta-memory -- --check` → 0.
- Gates docs: `check-links.mjs` → 0 markdown rotos (4 wikilinks dentro del budget) · `check-docs.mjs` → gating clear · `validate-docs-coverage.ps1` → 0 gaps.
- OCR delegation (`ocr-review.ps1 -Format json`): 1 archivo reviewable (`l1_writer.rs`, doc-only), 0 Critical/High.
- `tests/api/public-api.txt` sin cambio (no se corrieron símbolos públicos nuevos: `git status` no lo lista).

## Dependencias

- `MEMG-05` ✅ — cerrada; libera la zona de `memory.rs` (esta tarea no lo toca en código).
- `FIND-756` ✅ / `FIND-772` ✅ — la base implementada sobre la que se mide el residual.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (contexto fresco, sesión `ses_d62566c0bffeJA4adJCYgOWmV6` ≠ autor `ses_d62692fe2ffeVYArMj8Kxx8gso`). Tier: paths `vanta-memory/**`, `tests/**`, `docs/dev/**` → **Fast** (ningún glob adversarial: `src/sdk/**` no se toca); se revisó igual.
- **Premisa (H-07):** **confirmada** por el revisor, re-ejecutada (no auto-reporte): `rg -n "fn reconcile_lineage_edges" src/sdk/api/memory.rs` → `390` · `rg -n "fn ensure_lineage_edge" vanta-memory/src/core/ontology/mod.rs` → `274` · `rg -n "fn l0_namespace" vanta-memory/src/core/conversation/l0_recorder.rs` → `667`. Nota: el `:187` que citaba la fila retirada es anterior a esta tarea (`git diff -- src/` vacío).
- **Enfoque:** aprobado. La redefinición de (a) como composición es honesta con la evidencia (precedente del MEMG-03 original, 0 callers de una query de linaje); la dirección `Forward` está justificada contra `TraversalDirection` real. El techo de (b) es correcto.
- **Cómo se probó:** el revisor re-corrió `memory_graph_lineage` (13/13), `-p vanta-memory` (859/2), `fmt`, `clippy` de ambos crates y los 3 gates de docs; verificó que los tests nuevos no están `#[ignore]` y que `public-api.txt` no aparece en el diff.
- **Hallazgos:** M-1 (upgrade path de (b) incompleto: los write sites direccionan todo id como `l1/` y un id colisionado podría enlazar el record equivocado) → **aplicado** en el doc de `provenance_ids`; L-1 (el plan declaraba `completed` antes del review) → resuelto al cerrar; L-2 (contadores stale del task file) → **aplicado**; L-3 (bullet del ADR sin anotar + claim nuevo bajo "evidence only") → **aplicado** (bullet anotado, wording corregido); L-4 (R-2 sobre-citada) → **aplicado** (justificación reescrita); L-5 (la query pineada es más angosta: solo `derived_from`) → **aplicado** (helper renombrado `scoped_derived_parents` + nota de `superseded_by`); N-1 (puntero muerto a `Backlog.md:60`) → **aplicado** en el task file; N-2 (`A11b`) → **aplicado** en el addendum del ADR.
- **Veredicto:** ✅ **approve** del contrato (todos los ítems pasan, sin fuga de scope demostrable, sin símbolo público, sin regresión), con M-1/L-1..L-5/N-1..N-2 aplicados antes del commit.

## Notas

- **Re-definición de (a) con evidencia:** el residual no era una capacidad ausente sino una **prueba de scope ausente**. La query es una composición de 3 llamadas públicas (`profile_namespace` → `memory_node_id` → `get_node`/`graph_bfs(Forward)`); añadir un símbolo con 0 callers externos viola `core-engine.md` R-2 y dispara Gate D (que en este sub-agente no puede resolverse con `question`).
- **Decisión (b):** se mantiene diferida. Techo: el turno L0 sigue siendo un record direccionable (`l0_recorder.rs:363`) pero vive en `l0/<session>` con `l0_namespace` privada (`:667`), así que el padre L0 no es navegable en el grafo; los ids siguen canónicos en `source_message_ids`/payload. Upgrade path: exportar `l0_namespace`, sumarlo a la unión de `provenance_ids`/`declared_parents`, correr `backfill_lineage` (idempotente, coste medido ≈128 µs/arista en FIND-772) y aceptar el flip deliberado de 0 aristas a N.
- **V.4 (🟡 declarado, no empeorado):** `reconcile_lineage_edges` 5 args/~55 líneas (`memory.rs:390-444`) y `ensure_lineage_edge` 5 args/~57 líneas con 3 niveles de anidamiento (`ontology/mod.rs:274-331`) quedan como invariantes; esta tarea no los toca.
- **WIP ajeno:** `docs/dev/Backlog-negocio.md` y los `docs/dev/tasks/*.md` movidos a `complete/` por otras tareas no se stagean. El plan file contiene recitations de otras tareas (y la de esta, escrita al cerrar el review): también queda fuera del commit; el commit va con pathspec propio.
