---
title: "FIND-316: agregaciones avanzadas IQL (AVG/MIN/MAX/HAVING, multi-field GROUP BY, paginación de grupos)"
kind: task
status: completed
description: "AVG/MIN/MAX + HAVING post-agregación, GROUP BY compuesto multi-campo y paginación LIMIT/OFFSET sobre grupos first-seen; AS OF pre-agregación sigue rechazado loud (FIND-316d)."
---

# FIND-316: Agregaciones avanzadas IQL (AVG/MIN/MAX/HAVING, multi-field GROUP BY, paginación de grupos)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md
- **Fuente:** fila FIND-316 (bloque Task 2 del plan, Paso 0 verificado)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟠
- **Tipo:** Rust (feature-add aditiva, wave 0)
- **Turns estimados:** 25
- **Medición:** `rg -n "AVG\(|MIN\(|MAX\(|HAVING" src/parser/grammar.rs src/query.rs src/physical_plan/aggregate.rs src/executor.rs` → solo un ejemplo en doc-comment (`query.rs:242` subquery); rechazos presentes `executor.rs:212` LIMIT/OFFSET y `:219` single GROUP BY. Re-medir al cierre.
- **Creado:** 2026-12-14T00:00
- **last-synced:** 2026-12-14T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 (decisiones cerradas en Spec por evidencia)
- **Pendientes (downhill):** 0 steps de código (cierre: review + commit)

## Blast Radius
| Dirección | Módulos |
|-----------|---------|
| Callers | `operator_registry.rs` (compile Aggregate), `executor.rs` (mensajes + e2e), `planner.rs`/`cost_estimator.rs` (patrones `{..}` sobre LogicalOperator) |
| Callees | `node::FieldValue` (Hash+Eq sin Ord), `physical_plan::filter::evaluate_condition` (HAVING), `physical_plan::cmp_int_float` (MIN/MAX cruzado) |
| Implicaciones | Sin cambio de semántica IQL existente; `SelectStatement.group_by` preservado (snapshot), campos nuevos aditivos; `LogicalOperator::Aggregate` cambia `group_by: Option<String>` → `Vec<String>` + `having` (snapshot `public-api.txt` se refresca); orden de grupos = first-seen (contrato existente, ahora también orden de paginación, documentado) |

## Impacto mapeado (Regla 0)
- **Archivos leídos (completos):** `src/physical_plan/aggregate.rs` (562L), `src/query.rs:180-659,1073-1132`, `src/parser/grammar.rs:1-203,616-856`, `src/executor.rs:190-239,440-559,2925-3144`, `src/physical_plan/mod.rs:1-199`, `src/physical_plan/filter.rs` (vía codegraph), `src/node/field.rs` (vía codegraph), `docs/api/IQL.md:130-249`, `.opencode/rules/query-dsl.md`, Apéndice V clean-code.
- **Archivos referenciados hacia dentro (imports):** `aggregate.rs` ← `physical_plan/mod.rs` (pub use), `operator_registry.rs`; `grammar.rs` ← `parser/mod.rs`; `query.rs` ← transversal.
- **Archivos que referencian a los editados (entrantes):** `SelectStatement {` = 18 sitios (12 `tests/logic/joins.rs`, 1 executor test, grammar, query test) — un campo nuevo rompe esos literales exhaustivos: se agregan los campos nuevos en cada sitio (mecánico). `LogicalOperator::Aggregate` se construye en query.rs + operator_registry tests (492,657); patrones `{..}` en cost_estimator/planner no rompen.
- **Veredicto impacto:** medio — AST público crece (aditivo en SelectStatement; cambio de tipo en variante LogicalOperator con snapshot oficial); semántica de queries existentes intacta.

## Contrato
"`cargo nextest run --profile audit -p vantadb --lib -E 'test(parser) or test(aggregate) or test(aggregation)'` + `--test parser` + executor aggregate tests pasan; `cargo clippy -p vantadb --lib --tests -- -D warnings` y `cargo fmt --check` verdes; IQL `AVG/MIN/MAX/HAVING`, `GROUP BY a, b` y `LIMIT/OFFSET` sobre grupos funcionan vía executor con rechazos loud para HAVING inválido, GROUP BY duplicado/colisionante y AS OF con agregación (deuda documentada)."

## Spec (SDD)
| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | AVG semántica | A Float siempre, ignora no-numéricos, sin numéricos→Null (SQL) / B Int truncado (pierde datos) | A | ✅ decidido-por-evidencia (SUM Null sin aportes `aggregate.rs:112-120`; AVG div0 pre-mortem: guarda count==0) |
| 2 | MIN/MAX tipos | A solo escalares comparables (String/Int/Float/Bool), kind distinto se ignora, Int↔Float vía `cmp_int_float`; Null/missing/listas ignorados / B `Ord` derivado en FieldValue (toca node/, prohibido) | A | ✅ decidido-por-evidencia (`FieldValue` sin Ord `node/field.rs:6-36`; `cmp_int_float` exacto FIND-157) |
| 3 | HAVING forma | A `HAVING <output|group-field> <op> <literal> [AND ...]` reusando RelOp+literal, validación loud de campo / B Condition completo (vector/text sin sentido post-agregación) | A | ✅ (SQL HAVING; `evaluate_condition` FIND-568 three-valued ya existe) |
| 4 | HAVING sin GROUP BY | A permitido (fila global 0/1) / B exigir GROUP BY (menos SQL) | A | ✅ |
| 5 | Multi GROUP BY API | A `group_by_fields: Vec<String>` aditivo + `group_by` preservado (precedencia documentada, accessor único) / B cambiar tipo de `group_by` (rompe snapshot + literales) | A | ✅ contrato "sin breaking: aditivas" |
| 6 | Orden paginación | A first-seen (contrato blocking existente) / B derivar Ord (toca node/, inestable) | A | ✅ (`aggregate.rs:3-5` first-seen == dedup) |
| 7 | (d) AS OF pre-agregación | A mantener rechazo loud + deuda documentada / B operador valid-time pre-aggregate nuevo (fuera de zona/appetite 1d) | A | ✅ cláusula expresa del encargo |
| 8 | Constructor PhysicalAggregate | A nueva firma `(child, funcs, group_fields: Vec<String>, having)` — callers: registry + tests (enumerados) / B setter builder aditivo (doble vía) | A | ✅ callers verificados; snapshot se refresca |

Símbolos públicos nuevos declarados: `AggregateFunc::{Avg,Min,Max}`, `SelectStatement::{group_by_fields, having}`, `LogicalOperator::Aggregate::{group_by: Vec<String>, having}`, `AggregateFunc::output_name` nuevos nombres `avg_/min_/max_<field>`.

## Invariantes de dominio (handoff — MUST)
- **Invariantes a preservar:** queries WIRE-13 existentes idénticas (single GROUP BY, COUNT/SUM, first-seen, synth id u128::MAX); `group_by` legacy sigue significando single-field; AS OF con agregación sigue rechazado loud (nunca no-op silencioso); caps FIND-561 intactos para claves multi-campo.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(parser) or test(aggregate) or test(aggregation)'`; `cargo nextest run --profile audit -p vantadb --test parser`; clippy `-p vantadb --lib --tests -D warnings`; `cargo fmt --check`.
- **Deuda pendiente:** (d) valid-time-aware aggregation queda rechazado loud — reabrir como FIND nuevo si se implementa filtro pre-agregación.

## Recitation (canónico)
Ver `prompts/recitation-template.md`; campos MCP vía `campaign_update_task_state` al cierre. `activeGoal`: FIND-316; `contract` := Contrato + Invariantes de arriba.

## Deuda técnica (Regla 6 — MUST)
**Saldo neto:** Sin deuda nueva (AS OF pre-agregación ya era rechazo loud; se documenta, no se introduce atajo nuevo). ponytail: precedencia `group_by_fields` > `group_by` encapsulada en UN accessor — techo: dos fuentes hasta que un major unifique.

## Definition of Done (P2-08)
Task: contrato + fmt/clippy/nextest acotados. Commit: atómico vía `git-commit-isolated.ps1`. Release: N/A (sin release en esta tarea; desarrollo en develop).

## Herramientas necesarias
- `codegraph_codegraph_explore` (blast radius) ✅ ejecutado en discovery
- cargo nextest/clippy/fmt vía terminal
**Skills cargadas (SDP):** campaign-executor, progreso, ponytail, source-driven-development, doubt-driven-development (base Rust core) + incremental-implementation, test-driven-development, context-engineering (lifecycle BUILD) — vía `campaign_discover_skills_v2`.

## Investigation Notes
- Semántica SQL validada contra diseño existente: SUM sin aportes→Null ya es precedente interno (no hizo falta web; sin duda externa nueva).
- `evaluate_condition` post-fila sintética: HAVING `Neq` sobre Null descarta (UNKNOWN, FIND-568) — consistente con WHERE.

## Incógnitas vs Pendientes
- Incógnitas: 0. Pendientes: 6 steps. % completado: 0%.

## Fases explícitas — SECURITY | PERFORMANCE
- [x] **SECURITY** — justificado N/A: sin auth/red/dependencias/FFI; input parser ya acotado por caps existentes (longitud query, grupos). Sin `security-and-hardening`.
- [x] **PERFORMANCE** — justificado: operador blocking ya materializa en `open()`; multi-key añade Vec por grupo dentro del mismo cap FIND-561 (bytes cargados por clave). Sin hot path vectorial; sin bench (Regla 9 no aplica a feature sin claim de perf).

## Steps
### Step 1: query.rs — variantes Avg/Min/Max, campos AST aditivos, LogicalOperator nuevo, paginación post-Aggregate
- **Archivos:** `src/query.rs`
- **Acción:** enum + output_name; `group_by_fields`+`having` en SelectStatement + accessor `group_fields()`; `LogicalOperator::Aggregate{funcs, group_by: Vec<String>, having}`; into_logical_plan emite Aggregate+push_pagination; actualizar helper de tests del módulo.
- **Verify:** `cargo check -p vantadb`
- **Estado:** ✅ COMPLETED

### Step 2: aggregate.rs — Accumulator AVG/MIN/MAX + clave multi-campo + filtro HAVING
- **Archivos:** `src/physical_plan/aggregate.rs`
- **Acción:** campos avg/extreme; `extreme_cmp` (Int/Float/String/Bool, cruzado exacto); clave `Vec<FieldValue>` first-seen con cap por bytes; HAVING vía evaluate_condition al materializar; tests unitarios nuevos.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib aggregate`
- **Estado:** ✅ COMPLETED

### Step 3: grammar.rs — parse AVG/MIN/MAX, GROUP BY multi, HAVING, soltar rechazos LIMIT/multi
- **Archivos:** `src/parser/grammar.rs`
- **Acción:** arms nuevos; `separated_list1` GROUP BY; cláusula HAVING (AND, relacional) tras GROUP BY; validaciones (campo HAVING ∈ outputs∪keys, GLOBAL ok, duplicados/colisión, HAVING exige agregados); quitar rechazo LIMIT/OFFSET y multi; AS OF sigue rechazado.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(parser)'`
- **Estado:** ✅ COMPLETED

### Step 4: cableado registry/executor + fixups de literales + tests parser actualizados
- **Archivos:** `src/operator_registry.rs`, `src/executor.rs`, `tests/logic/joins.rs`, `src/parser/mod.rs`, `tests/logic/parser.rs` (si aplica)
- **Acción:** compile pasa group_fields+having; mensajes estables nuevos (HAVING inválido) y retirar LIMIT/single; campos nuevos en literales SelectStatement; tests que afirmaban rechazo multi/LIMIT ahora afirman parse OK; snapshot public-api.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test parser` + lib parser
- **Estado:** ✅ COMPLETED

### Step 5: tests e2e executor (AVG/MIN/MAX/HAVING/multi/paginación + rechazos)
- **Archivos:** `src/executor.rs` (tests), `src/physical_plan/aggregate.rs` (tests si faltan)
- **Acción:** casos: AVG grupo+div0(vacío→Null), MIN/MAX strings y numéricos mixtos, HAVING filtra grupos (incl. Null excluido), GROUP BY a,b clave compuesta first-seen, LIMIT/OFFSET sobre grupos post-HAVING, HAVING campo desconocido→error estable, AS OF+agg→sigue error estable.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(executor) and test(aggregat)'` (ajustar filtro a los nombres reales)
- **Estado:** ✅ COMPLETED

### Step 6: docs IQL.md + cierre (verify acotado, OCR, review, commit)
- **Archivos:** `docs/api/IQL.md`, `tests/api/public-api.txt`
- **Acción:** gramática y tabla de funciones v4→ ampliar (AVG/MIN/MAX/HAVING/multi/paginación first-seen; AS OF sigue restricción); verify full acotado; OCR; review P2-01 tier adversarial (parser/**); commit aislado.
- **Verify:** `cargo clippy -p vantadb --lib --tests -- -D warnings` + `cargo fmt --check` + nextest acotado
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna (wave 0). No tocar WIP prohibidos: plan file, `docs/dev/Backlog.md`, `docs/pipeline-state.json`, review 2026-12-11, `llms.txt`.

## Review (GATE — P2-01)
- **Revisor:** vanta-review (tier adversarial: `src/parser/**`) — sesión `ses_d8c7c6d91ffelk1YKKN7070ynv`
- **Nota de independencia:** el pin del reviewer falló por cuota (`Free usage limit`); retry único con el modelo de la sesión autora (`opencode-go/muse-ember-1.1-free`) según protocolo de fallback → **review NO independiente** (mismo modelo): NO cierra sola para merge a main; requiere segunda revisión con modelo distinto o humana antes de PR. Declarado, no oculto.
- **Premisa (H-07):** ✅ confirmada por el revisor en HEAD (0 matches AVG/MIN/MAX/HAVING; rechazos presentes) + re-medición del autor al cierre (ver RESULTADO).
- **Ronda 1:** ❌ changes-required — 4 Required (NaN seed en MIN/MAX, claves Float Hash/Eq, overflow AVG, tests discriminantes faltantes) + 3 Optional (boundary AND, gramática doc, validación programática). Fixes aplicados: guarda `is_finite` en seed; `normalize_key_component`; media incremental; tests nuevos (unit + executor discriminantes); guarda de keyword AND; gramática IQL desanidada; validación en `open()` (Error::Schema). **Hallazgo extra del test discriminante:** `planner.rs` aplicaba `PhysicalLimit` en slot fijo ANTES de las extensiones (capaba el INPUT del agregado, exactamente el motivo del rechazo histórico) → planner ahora respeta la posición del Limit respecto de Aggregate solo cuando hay Aggregate (orden histórico intacto en el resto).
- **Ronda 2:** ❌ changes-required (2 Required: ±Inf orden en MIN/MAX por la vía candidate; overflow AVG signos opuestos) + 1 Optional (test ANDcount). Fixes: no-finitos descartados antes de seed/candidate; media por combinación convexa; asserts nuevos.
- **Ronda 3:** ✅ **approve** — sin issues tras examen exhaustivo; fixes verificados en código por el revisor con checks propios (227 tests, clippy, fmt). Veredicto degradado por mismo-modelo (ver nota de independencia): válido para commit local; merge a main exige segunda revisión independiente u humana.
- **Veredicto:** ✅ approve (degradado declarado)

- **Waiver del owner (2026-12-14):** review P2-01 degradada (mismo modelo, contexto fresco) aceptada por el owner con el mismo waiver de FIND-1051. Approve en ronda 3 tras 2 rondas changes-required con fixes verificados (253 tests + clippy). Merge a main exige segunda revision independiente o humana.

## Notas
- Gate D: disparado por símbolos públicos nuevos; resuelto por Spec (encargo del plan con hipótesis y decisiones por evidencia) sin STOP — contexto subagente no interactivo; declarado aquí y en RESULTADO.


