---
title: "FIND-570 — la fila agregada sintética reusaba `id = 0`"
kind: task
status: completed
description: "La fila de agregación salía por `db.query()` como un `NodeRecord` con id 0, que es el centinela de auto-asignación: indistinguible de un nodo inexistente. Ahora lleva un id reservado (`u128::MAX`)."
---

# FIND-570 — la fila agregada sintética reusaba `id = 0`

- **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (core · Baja · 1h)
- **SDP:** test-driven-development

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb -E 'test(physical_plan) or test(find570) or test(f527) or test(temperature) or test(governor)' --build-jobs 4`
  — antes: `aggregate_counts_all_rows_without_group_by` FAILED (`left: 0`, `right: u128::MAX`);
  después: **129/129 passed** (incluye `find570_insert_rejects_the_reserved_synthetic_id`).
- **Contrato:** `cargo nextest run --profile audit -p vantadb -E 'test(aggregate) or test(find570)' --build-jobs 4`
  + `cargo clippy -p vantadb --all-targets -- -D warnings` + `cargo fmt --check`.

## Premisa (verificada en HEAD)

- `src/physical_plan/aggregate.rs:179` — `UnifiedNode::new(0)` por cada grupo.
- `src/sdk/api/graph.rs:385-395` — `db.query()` convierte **toda** fila leída con
  `engine.node_to_record(n)`; la fila agregada sale como `NodeRecord { id: 0, .. }`.
- `src/sdk/serialization/graph_types.rs:123-129` — `id: node.id` sin ninguna marca de "sintética".
- **Desvío de la fila:** `graph.rs:317-322` (que cita el Backlog) es `collect_graph_nodes`, no la
  conversión del path de query; el sitio real es `graph.rs:385-395`. El defecto es el mismo.

## Impacto mapeado (Regla 0)

- **Archivos leídos:** `src/physical_plan/aggregate.rs` (completo), `src/sdk/api/graph.rs` (`query`
  y conversiones), `src/sdk/serialization/graph_types.rs:100-137`, `src/query.rs:513-524`.
- **Referencias hacia dentro:** `PhysicalAggregate` — compilado por `OperatorRegistry` (WIRE-13),
  consumido por el executor; `SYNTHETIC_ROW_ID` es `pub(crate)`.
- **Referencias hacia fuera:** `UnifiedNode`, `NodeRecord`.
- **Veredicto:** **bajo**. Sin cambio de API pública (`NodeRecord` intacto; el valor reservado se
  documenta en `docs/api/IQL.md`). Riesgo: un consumidor que comparase contra `0` para detectar
  filas agregadas cambia de centinela — es justamente el fix.

## Steps

- [x] Premisa re-medida (y sitio corregido: `graph.rs:385-395`)
- [x] RED: assertion sobre el id reservado → falla con `left: 0`
- [x] GREEN: `SYNTHETIC_ROW_ID = u128::MAX` en `aggregate.rs`, usado por la fila sintética
- [x] Docs: IQL.md (Aggregations + Operator Extensibility) y rustdoc de `LogicalOperator::Aggregate`
- [x] Verify: nextest + clippy + fmt
- [x] Review P2-01 (`vanta-review`)

## Review (P2-01 — agente distinto)

- **Revisor:** `vanta-review` (sesión `ses_db85ae8a1ffeiOjikamkSgFXma`; contexto fresco).
- **Premisa (H-07):** confirmada estáticamente — `db.query()` pasa **toda** fila leída por
  `node_to_record` (`graph.rs:385-395`); el sitio que citaba el Backlog (`graph.rs:317-322`) es
  `collect_graph_nodes`, no la conversión del query.
- **Enfoque:** `SYNTHETIC_ROW_ID = u128::MAX` para la fila agregada + **rechazo en las dos puertas de
  escritura** (`Embedded::insert_node` y el `INSERT` de IQL) para que la marca sea realmente reservada.
  Se descartó `NodeRecord.synthetic: bool` (rompe literales de struct de consumidores) y un variante
  nuevo de `QueryResult` (no es `#[non_exhaustive]`).
- **Cómo se probó:** RED de la assertion del id (`left: 0` → `u128::MAX`); GREEN 129/129 con
  `find570_insert_rejects_the_reserved_synthetic_id` (construye el IQL desde la constante y espera
  `Error::Validation` con `field == "id"`); `aggregate_counts_all_rows_without_group_by` pinea además
  `SYNTHETIC_ROW_ID == u128::MAX` para que el decimal documentado no derive.
- **Ronda 1:** CHANGES-REQUIRED — (Critical) el claim "ningún nodo almacenado lo lleva" era falso
  (`insert_node`/`INSERT` aceptaban cualquier u128); (Required) faltaba esta sección. Corregido con
  las dos guardas + el texto acotado a esos paths. Nits: se fijó la constante por test.
- **Veredicto ronda 2:** ✅ APPROVE.
- **Deuda aceptada:** `engine_handle()` es público y `StorageEngine::batch_insert` /
  `validate_batch_elements` (`src/storage/**`, zona prohibida) todavía pueden persistir el id; el doc
  ya no promete lo contrario. Follow-up: guard en `validate_batch_elements` o en la superficie batch.

## Invariantes

- `COUNT`/`SUM`/`GROUP BY`: sin cambios de semántica ni de orden (first-seen).
- Las filas agregadas siguen siendo inmutables por el plan: no se persisten.

## Deuda declarada

- Las guardas cubren las dos puertas públicas de escritura (`insert_node` y `INSERT` de IQL). Un
  `engine_handle()` (público) + `StorageEngine::batch_insert`/`validate_batch_elements`
  (`src/storage/**`, zona prohibida esta wave) todavía pueden persistir `u128::MAX`. Follow-up:
  extender el guard a la validación de batch. La alternativa tipada (campo `synthetic` en el
  `NodeRecord` público) sigue fuera de alcance.
