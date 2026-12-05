---
title: "FIND-568 — `evaluate_condition` contradice la semántica de NULL de SQL"
kind: task
status: completed
description: "Un campo ausente hacía match con `Neq`, `Null Eq Null` era true y un tipo incompatible no hacía match: tres respuestas para el mismo «no hay valor». Ahora los tres casos se descartan (SQL 3VL)."
---

# FIND-568 — `evaluate_condition` contradice la semántica de NULL de SQL

- **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (core · Baja · 2-4h)
- **SDP:** test-driven-development, systematic-debugging

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb -E 'test(evaluate_condition)' --build-jobs 4`
  — antes: `2 failed` (`Eq over a NULL field must not match`,
  `Neq over a missing field must not match`) → después: `20 passed`.
- **Contrato:** `cargo nextest run --profile audit -p vantadb -E 'test(physical_plan)' --build-jobs 4`
  + `cargo clippy -p vantadb --all-targets -- -D warnings` + `cargo fmt --check`.

## Premisa (verificada en HEAD)

- `src/physical_plan/filter.rs:126-128` — campo ausente ⇒ `matches!(op, Neq)` ⇒ **true**.
- `src/physical_plan/filter.rs:105-109` — `Null` vs `Null` ⇒ `Eq` **true**, `Neq` false.
- `src/physical_plan/filter.rs:124` — tipo incompatible ⇒ `false` para toda op (incluido `Neq`).
- `src/physical_plan/mod.rs` — `test_evaluate_condition_null_eq` y
  `test_evaluate_condition_missing_field_neq` fijaban las dos primeras conductas.
- `src/physical_plan/join.rs:282-336` — segunda copia de la misma tabla de comparación (JOIN `ON`),
  con la misma `Null`⇒`Eq true`.

## Impacto mapeado (Regla 0)

- **Archivos leídos:** `src/physical_plan/filter.rs` (completo), `src/physical_plan/mod.rs`
  (tests de `evaluate_condition` + `node_with_field`), `src/physical_plan/join.rs:270-336`,
  `src/cost_estimator.rs:180-209`.
- **Referencias hacia dentro:** `evaluate_condition` — **1** caller productivo
  (`PhysicalFilter::next`, `filter.rs:47`); el resto son tests. `compare_field_values` — 2 callers en
  `join.rs` (el `ON` del nested-loop y el `PhysicalSubqueryFilter`).
- **Referencias hacia fuera:** `cmp_int_float`/`rel_op_matches` (mod.rs), `FieldValue`, `RelOp`.
- **Veredicto:** **bajo**. Sin API pública nueva, sin cambio de firma. Cambia el resultado de
  consultas con `WHERE campo = null` / `<> <valor>` sobre campos ausentes: pasan a descartar la
  fila, que es la semántica documentada por SQL y la que el estimador ya implicaba para `Eq`.

## Steps

- [x] Premisa re-medida en HEAD
- [x] RED: tests que fijan la semántica NULL (2 fallos)
- [x] GREEN: `compare_values` único (NULL 3VL) usado por WHERE y JOIN
- [x] Verify: nextest + clippy + fmt
- [x] Review P2-01 (`vanta-review`)

## Review (P2-01)

- **Reviewer:** `vanta-review` (sesión `ses_db896e15fffeDPoVsuddzvCAo5`), contexto distinto del autor.
- **Ronda 1:** `CHANGES-REQUIRED` — premisa y contrato **re-ejecutados por el reviewer** (RED reproducido
  en worktree aislado: 2 failed; GREEN 20/20; `test(physical_plan)` 88/88; clippy/fmt exit 0).
  5 Required: (1) el comentario-contrato de `src/shred/mod.rs:214-217` quedaba falso; (2) la regla
  NULL no estaba en `docs/api/IQL.md` §Conditions; (3) el path JOIN sin cobertura; (4) el `Verif` de
  la fila del Backlog (estimador) sin cumplir; (5) `## Review` ausente en este task file.
- **Correcciones aplicadas:** (1) contrato de `shred` actualizado a "non-match for every op";
  (2) regla NULL documentada en §Relational Comparisons; (3) test unitario
  `join_comparison_uses_the_shared_null_semantics` en `join.rs` (falsable: reintroducir la tabla
  local con `Null Eq Null ⇒ true` lo rompe); (5) esta sección. (4) **no aplicable en esta zona**:
  `docs/dev/Backlog.md` está prohibido para la wave → deuda declarada abajo (requiere al owner).
- **Nits corregidos:** mapa de impacto (1 caller productivo, no 2).
- **Opcionales aceptados como deuda:** divergencia `memory_filters_match_with` (`null == null ⇒ true`
  en la superficie SDK) y ausencia de `IS NULL`/`IS NOT NULL` (gap de expresividad, no regresión).

## Invariantes

- `Int`↔`Float` sigue comparando en el dominio exacto `i64`↔`f64` (FIND-157); un float no finito
  sigue siendo `false` para toda op.
- El CBO nunca elimina predicados (FIND-554): este cambio solo decide qué filas **pasan**.

## Deuda declarada

- `src/cost_estimator.rs:194-203` estima `Neq` como `1 - eq` sin modelar el campo ausente (asume que
  las filas sin el campo matchean). No produce resultados incorrectos — el CBO no elimina predicados
  (FIND-554) y los estimados solo ordenan filtros — pero el `Verif` de la fila del Backlog pide que el
  estimador "replique" la semántica. `docs/dev/Backlog.md` está **prohibido** para esta wave: la fila
  queda pendiente de enmienda por el owner.
- `src/sdk/serialization/mod.rs:1001-1008` (`memory_filters_match_with`) sigue contestando
  `null == null ⇒ true`; superficie distinta (filtros del SDK, no IQL), sin doc que prometa paridad.
- No existe `IS NULL` / `IS NOT NULL`: con todos los operadores rechazando `Null`, ninguna fila
  null/ausente es alcanzable por un predicado relacional. Gap de expresividad → follow-up.
