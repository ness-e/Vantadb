---
title: "FIND-691: épicas post-0.10 (corte) — DiscardReason en CompactionReport"
kind: task
status: completed
description: "Corte (a) de las 3 piezas ejecutables de FIND-691: DiscardReason (Stubbed|Deleted|Truncated) + DiscardedUnit poblados en los pases mild/aggressive/emergency de context_engine, con serde backward-compatible; DeliveryLedger mínimo (2-3d) y MergeOp cerrado (2-3d) documentados como pendientes"
id: FIND-691
---

# FIND-691: épicas post-0.10 (corte) — DiscardReason en CompactionReport

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md` (Task 19, wave 7)
- **Fuente:** `docs/dev/Backlog.md:513` (fila FIND-691) · plan file línea 66
- **Esfuerzo:** 🟡 1-2d (corte elegido; la fila completa es 🔴 2-4sem)
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (`vanta-memory`)
- **Turns estimados:** 12
- **Medición:** `rg -c "DeliveryLedger|ContextBudget|DiscardReason|MergeOp|ContextId" --glob "*.rs"` → `0` matches (Paso 0, 2026-12-18)
- **Creado:** 2026-12-19
- **last-synced:** 2026-12-19
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Elección del corte (1 de 3)

| Corte | Qué es | Estimación | Estado en esta tarea |
|-------|--------|------------|---------------------|
| **(a) `DiscardReason` en `CompactionReport`** | enum de motivo + lista de unidades perdidas poblada en los pases mild/aggressive/emergency | 1-2d | ✅ **ENTREGADO** (elegido: aditivo, sin spec de arquitectura previa, sin rutas destructivas) |
| (b) `DeliveryLedger` mínimo | `DeliveryState{Selected,Rendered,Delivered}` + entradas `{context_id, revision, state, turn}` en namespace dedicado + `confirm_delivery` idempotente | 2-3d | ⬜ PENDIENTE — exige diseñar namespace/revisión y semántica de idempotencia (spec previa); toca persistencia |
| (c) `MergeOp` cerrado | `Patch|Replace|Sum|Immutable|Link` con precedencia explícita + guard anti-replay para `Sum` | 2-3d | ⬜ PENDIENTE — exige spec de precedencia y del guard (clave de op vista) antes de codificar |

El contrato de la fila acepta cualquiera de los 3. Se eligió (a) porque es la única pieza
puramente aditiva que no requiere una spec de arquitectura previa ni toca rutas
destructivas/CAS (criterio del contrato: "el corte debe ser la pieza ADITIVA y sin spec
previa"). (b) y (c) quedan documentados arriba con su estimación.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `vanta-memory/src/services/pipeline_worker.rs:873-896` (lee `out.report.{mode,msgs_before,msgs_conserved}`) · `vanta-memory/src/context_engine/report_store.rs` (persiste el report completo) · `vanta-memory/src/context_engine/code_provider.rs:430` (usa `assemble_with_recall`) |
| Callees | `context_engine/types.rs` (tipo), `context_engine/engine.rs` (3 construcciones del report), `context_engine/token_estimator.rs` (2 construcciones), `context_engine/report_store.rs` (test del wire) |
| Implicaciones | `CompactionReport` viaja serializado a `context/{session}/__assembled` y `compaction_reports/{run_id}`: el campo nuevo es `#[serde(default)]` + `skip_serializing_if` → los registros viejos decodifican y los lectores viejos ignoran el campo (serde ignora desconocidos, no hay `deny_unknown_fields`). Ninguna decisión de compresión cambia: solo se agrega observabilidad. Cero impacto en performance (el report se construye una vez por asamblea). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vanta-memory/src/context_engine/types.rs` (118L) · `engine.rs` (778L) · `token_estimator.rs` (407L) · `report_store.rs` (197L, source verbatim de codegraph) · `mod.rs` (41L) · `vanta-memory/src/ingest/merge.rs` (289L) · `compressor.rs` (283L) · `vanta-memory/src/services/pipeline_worker.rs:860-919` (consumidor del report).
- **Archivos referenciados hacia dentro (imports/dependencias):** `engine.rs` importa `compressor`, `mmd`, `token_estimator`, `types`; `token_estimator.rs` importa `engine::{as_sink, is_compaction_stub, SpillSink}` y `types`; `report_store.rs` importa `types::CompactionReport`, `engine::IntegratedContext` y `vantadb::sdk`; `pipeline_worker.rs` importa `assemble_with_recall`, `record_compaction_report`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "CompactionReport\s*\{"` → 10 sitios de construcción (engine 3, report_store 1, types 2, token_estimator 2, definición 2); `rg -n "IntegratedContext|assemble_with_recall|\.report\b"` → `pipeline_worker.rs`, `code_provider.rs`, `report_store.rs`, `mod.rs`.
- **Veredicto impacto:** bajo — cambio aditivo en un tipo de reporte interno de `vanta-memory` (crate de workspace, no figura en `tests/api/public-api.txt`), sin cambio de comportamiento de compresión y con compatibilidad serde en ambas direcciones.

## Contrato

"`cargo nextest run -p vanta-memory --lib context_engine` pasa y `CompactionReport` expone `DiscardReason` (`Stubbed|Deleted|Truncated`) poblado por los pases mild/aggressive/emergency, con decodificación de reportes persistidos sin el campo."

## Spec (SDD)

> Feature-add por símbolos públicos nuevos (`DiscardReason`, `DiscardedUnit`, campo `discarded`), aceptada explícitamente como corte por el contrato del orquestador (nombra `DiscardReason` como opción). Gate D: el contrato asignado es la aprobación; la pieza es aditiva con default serde.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde vive el motivo | A: campo `discarded: Vec<DiscardedUnit>` en `CompactionReport` (un solo wire) / B: struct de auditoría separado (segundo wire, más piezas) | A | ✅ decidido-por-evidencia: `report_store.rs:29-44` ya persiste el report completo; un campo nuevo no exige otro registro |
| 2 | Identificación de la unidad | A: struct `{unit_start, unit_len, role, chars_lost}` / B: tupla `(usize, DiscardReason)` | A | ✅ decidido: una tupla anónima pierde rol y magnitud; el struct es el mínimo autoexplicativo (los tests verifican `unit_len` del par tool_call) |
| 3 | Acumulación entre pases | A: el report final acumula eventos de todos los pases que corrieron (mode = pase que decidió) / B: solo el pase final | A | ✅ decidido: el report describe la asamblea completa; con B se pierden los stubs de mild cuando aggressive decide |
| 4 | Motivos | A: `Stubbed/Deleted/Truncated` / B: incluir `CompactionMode` por evento | A | ✅ decidido: `mode` ya está en el report; el motivo describe la operación sobre el payload |
| 5 | Compatibilidad del wire | A: `#[serde(default, skip_serializing_if = "Vec::is_empty")]` / B: romper el formato | A | ✅ decidido-por-evidencia: `report_store.rs` persiste JSON histórico que debe seguir decodificando |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** para las mismas entradas, `mode`/`messages`/`msgs_before`/`msgs_conserved`/`tokens_before`/`tokens_after` son idénticos a HEAD (el corte solo agrega observabilidad); el par tool_call/tool_result nunca se parte (un `unit_len` de un ToolCall incluye sus resultados); los stubs `[compacted N chars]` no se cuentan dos veces como payload perdido; ningún `unwrap()` nuevo; sin dependencias nuevas; formato persistido backward/forward compatible.
- **Comandos de verificación:** `cargo nextest run -p vanta-memory --lib context_engine` · `cargo nextest run -p vanta-memory --test context_engine` · `cargo clippy -p vanta-memory --all-targets -- -D warnings` · `cargo fmt --check`.
- **Deuda pendiente:** cortes (b) `DeliveryLedger` mínimo (2-3d) y (c) `MergeOp` cerrado (2-3d); cuotas por categoría + redistribución de la épica 2 (la otra mitad de `F3/C7`); `ContextId`/navegación jerárquica (épica 3) y derivados CAS (épica 4) siguen abiertos.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-691: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED |
| `nextAction` | ninguno |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-1105 (wave 7) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto:** Sin deuda nueva. El corte es aditivo y con pago: agrega observabilidad
que hace auditables los descartes de compactación (base para (b)/(c)); no introduce
`unsafe`, `unwrap()` ni dependencias.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable ✅ (tests del corte + suite `context_engine` + integración `--test context_engine`) |
| **Commit** | Commit atómico, conventional commit, `git diff` acotado a la zona, verificación mecánica |
| **Release** | N/A — crate interno de workspace, sin cambio user-visible; sin fila de CHANGELOG |

## Herramientas necesarias

- Terminal Rust: `cargo nextest`, `cargo clippy`, `cargo fmt`
- codegraph / codebase-memory (blast radius), Read/rg (verificación)

**Skills cargadas (SDP):** `campaign-executor` · `progreso` · `ponytail` (activo por plugin) · `source-driven-development` · `doubt-driven-development` · `incremental-implementation` · `test-driven-development` · `context-engineering` (SDP v3: base Rust core + lifecycle BUILD)

## Investigation Notes

- `CompactionReport` (`types.rs:62-69`) es el único wire del resultado de compactación: `IntegratedContext.report` (`engine.rs:252-259`) y `PersistedCompactionReport.report` (`report_store.rs:32`) lo embeben.
- Los tres pases que pierden payload: mild (stub en `mild_cascade`, `engine.rs:446-518`), aggressive (borrado de unidades líderes, `engine.rs:527-594`), emergency (borrado + truncado, `token_estimator.rs:130-216`).
- El spill (`SpillSink`) ya recibe cada payload antes de perderse: `DiscardReason` es el espejo estructurado y auditable de esos eventos en el report.
- `vanta-memory` es crate de workspace sin fila en `tests/api/public-api.txt` (la snapshot pública es de `vantadb`): sin gate de API pública que actualizar.
- Corpus: `docs/dev/extraccion/transversal/CONSOLIDATED.md` (F3/C7) y fila `Backlog.md:513`; el owner sacó las 5 épicas de `v0.11.0`.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — N/A: no toca trust boundaries, auth, input de usuario ni FFI. El único dato nuevo es un enum de motivo y contadores derivados de contenido ya en memoria. Sin dependencias nuevas → no aplica `cargo audit` extra.
- [x] **PERFORMANCE** — N/A-hot-path-justificado: `CompactionReport` es un artefacto por asamblea (una vez por turno), no un loop caliente; el costo agregado es O(unidades descartadas) sobre trabajo ya hecho. Sin benchmark exigible (Regla 9 no aplica: no es una optimización ni un cambio de hot path).

## Steps

### Step 1: RED tipos del wire
- **Archivos:** `vanta-memory/src/context_engine/types.rs`
- **Acción:** tests que fallan: `DiscardReason`/`DiscardedUnit` serde snake_case roundtrip · report con `discarded` roundtrip · decodificación de JSON legacy sin el campo.
- **Verify:** `cargo nextest run -p vanta-memory --lib context_engine::types` (falla: no existe el símbolo)
- **Estado:** ✅ COMPLETED

### Step 2: GREEN tipos del wire
- **Archivos:** `vanta-memory/src/context_engine/types.rs`
- **Acción:** `DiscardReason {Stubbed, Deleted, Truncated}` (`#[non_exhaustive]`) + `DiscardedUnit` + campo `discarded` con `#[serde(default, skip_serializing_if)]`.
- **Verify:** `cargo nextest run -p vanta-memory --lib context_engine::types`
- **Estado:** ✅ COMPLETED

### Step 3: RED poblar mild/aggressive
- **Archivos:** `vanta-memory/src/context_engine/engine.rs`
- **Acción:** tests que fallan: mild reporta `Stubbed` con `unit_len` del par tool_call y `chars_lost>0` · aggressive reporta `Deleted` · noop no reporta nada · determinismo.
- **Verify:** `cargo nextest run -p vanta-memory --lib context_engine::engine`
- **Estado:** ✅ COMPLETED

### Step 4: GREEN poblar mild/aggressive
- **Archivos:** `vanta-memory/src/context_engine/engine.rs`
- **Acción:** `mild_cascade` y `aggressive_one_shot` devuelven sus `Vec<DiscardedUnit>`; el report acumula mild+aggressive; emergency propaga el del estimator.
- **Verify:** `cargo nextest run -p vanta-memory --lib context_engine::engine`
- **Estado:** ✅ COMPLETED

### Step 5: RED+GREEN poblar emergency
- **Archivos:** `vanta-memory/src/context_engine/token_estimator.rs`
- **Acción:** test: el pase emergency reporta `Deleted` (unidades descartadas) y `Truncated` (superviviente recortado, `chars_lost = original − truncado`); implementación en `emergency_truncate_with_spill`.
- **Verify:** `cargo nextest run -p vanta-memory --lib context_engine::token_estimator`
- **Estado:** ✅ COMPLETED

### Step 6: Sincronizar consumidores y verificar
- **Archivos:** `vanta-memory/src/context_engine/report_store.rs` (test `ctx()`), `engine.rs` (noop).
- **Acción:** completar literales, correr verify completo del contrato.
- **Verify:** `cargo nextest run -p vanta-memory --lib context_engine` + `cargo nextest run -p vanta-memory --test context_engine` + clippy + fmt.
- **Estado:** ✅ COMPLETED

## Dependencias
- ADV-1057 (wave 0, `vanta-memory` core) — completada.
- Sin dependencias con FIND-1105 (zona disjunta: `src/index` y `src/storage` del crate `vantadb`).

## Evidencia de verify (medida)

| Comando | Resultado |
|---------|-----------|
| `cargo nextest run -p vanta-memory --lib context_engine` | ✅ 58 passed |
| `cargo nextest run -p vanta-memory --test context_engine` | ✅ 9 passed |
| `cargo nextest run -p vanta-memory --lib` | ✅ 482 passed, 0 skipped |
| `cargo clippy -p vanta-memory --all-targets -- -D warnings` | ✅ clean |
| `cargo fmt --check` | ✅ exit 0 |
| `rg -c "DeliveryLedger\|ContextBudget\|DiscardReason\|MergeOp\|ContextId" --glob "*.rs"` | antes **0** (5/5) → al cierre `DiscardReason` 21 (entregable) · `DeliveryLedger`/`ContextBudget`/`MergeOp`/`ContextId` **0** |

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente fresco, contexto distinto al implementador `vanta-worker`; sesión `ses_d71c9b3b2ffeE1iOX3SdkQ7JB5`).
- **Fallback de modelo declarado:** el modelo pinneado del revisor no estaba disponible (límite de uso) → relanzado UNA vez con el modelo de la sesión invocante (`subq-savant-1.4-free`). Independencia de agente/contexto: sí. Independencia de modelo: no → el veredicto queda marcado como **no independiente por modelo**; el orquestador/owner decide si exige revisión humana antes del merge (no hay otro modelo disponible en esta sesión).
- **Premisa (H-07):** confirmada (ronda 1) — `rg -c "DeliveryLedger|ContextBudget|DiscardReason|MergeOp|ContextId" --glob "*.rs"` re-ejecutado: antes 0 (5/5); al cierre `DiscardReason`=21 en 4 archivos (el entregable) y las otras 4 siguen en 0.
- **Enfoque:** ✅ el corte (a) es el correcto entre los 3 por ser aditivo y sin spec previa; el campo serde-default en el report ya persistido es el mínimo correcto (vs. wire de auditoría separado).
- **Cómo se probó:** el revisor re-ejecutó el contrato (59 lib context_engine · 9 integración · 483 lib · clippy `-D warnings` · fmt).
- **Ronda 1:** ❌ changes required — (1) `Truncated.unit_start` indexaba `kept` y no la historia recibida; (2) falta test del no-doble-conteo de stubs. Ambos corregidos.
- **Ronda 2:** ✅ APPROVE — sin hallazgos Critical/Required restantes; ambos Required resueltos y re-verificados.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas; sin "ya sé qué quiere"; done verificado contra el contrato; fallos reportados; búsqueda por codegraph; supuestos citados (file:line); retries con diagnóstico; pasos conectados al objetivo; sin degradar chequeos; parada explícita.
- **Veredicto:** ✅ approve (ronda 2) — *no independiente por modelo (fallback declarado)*.

## Iteraciones

| # | Acción | Resultado | Herramienta |
|---|--------|-----------|-------------|
| 1 | RED tipos del wire (legacy decode, roundtrip, serde del motivo) | 3 tests fallan por símbolo ausente | cargo nextest |
| 2 | GREEN tipos + literales de los 5 sitios de construcción | 53 passed | cargo nextest |
| 3 | RED pases mild/aggressive/noop/determinismo | 2 fallan por `discarded` vacío | cargo nextest |
| 4 | GREEN `mild_cascade`/`aggressive_one_shot` devuelven sus eventos; el report acumula | 9/9 engine | cargo nextest |
| 5 | RED+GREEN pase emergency (borrado + truncado con `chars_lost` exacto) | 59/59 context_engine | cargo nextest |
| 6 | Dedup `deleted_unit_entry` + re-export en `mod.rs` | 58/58 → 59/59 | cargo nextest |
| 7 | Review P2-01 ronda 1 (❌ 2 Required) → fixes (`idx + pos`, test de no-doble-conteo) → ronda 2 | ✅ APPROVE | vanta-review |

## Notas

- **Corte (a) entregado:** `DiscardReason` en `CompactionReport` con acumulación mild→aggressive→emergency, `unit_start` relativo a la historia que recibió cada pase, `unit_len` atómico (par tool_call incluido), `chars_lost` por evento.
- **Pendientes documentados:** (b) `DeliveryLedger` mínimo (2-3d) y (c) `MergeOp` cerrado (2-3d) — ver tabla de elección arriba.
- **Verify en este entorno:** `campaign_verify_cmd` puede devolver -1 (no spawnea pwsh); el verify canónico se corre por shell directo: `cargo nextest run -p vanta-memory --lib context_engine`, `cargo nextest run -p vanta-memory --test context_engine`, `cargo clippy -p vanta-memory --all-targets -- -D warnings`, `cargo fmt --check`.
- **NOTICED BUT NOT TOUCHING:** `vanta-memory/src/ingest/merge.rs` queda como está (los cortes (b)/(c) son tareas propias); `docs/dev/plans/...` tiene cambios de otros carriles sin commitear en el árbol compartido → no se incluyen en este commit.
