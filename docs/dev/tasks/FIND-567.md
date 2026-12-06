---
title: "FIND-567 — N+1 de I/O: `PhysicalScan` consulta los tombstones una vez por fila"
kind: task
status: completed
description: "El scan hacía un `backend.get(Tombstones)` por cada fila. Ahora resuelve el conjunto una vez en `open()`: 50 filas pasaron de 50 GETs a 0 GETs + 1 scan medidos con un backend contador; el mismo probe per-nodo se eliminó del path vectorial."
---

# FIND-567 — N+1 de I/O: `PhysicalScan` consulta los tombstones una vez por fila

- **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (core · Media · 1d)
- **SDP:** test-driven-development, systematic-debugging, incremental-implementation

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb f567 --build-jobs 4` → **2 tests, 2 passed**
  — antes: **50** `backend.get(Tombstones)` para 50 filas (`left: 50, right: 0`); después: **0** GETs
  y **1** scan del conjunto (`== 1`, verificado), 50 filas devueltas.
- **Contrato:** `cargo nextest run --profile audit -p vantadb --build-jobs 4` → **3146 passed, 4 skipped**
  + `cargo clippy -p vantadb --all-targets -- -D warnings` ✅ + `rustfmt --check` de los tocados ✅.

## Premisa (verificada en HEAD)

- `src/physical_plan/scan.rs:86` (HEAD) — `next()` llamaba `self.storage.is_deleted(node.id)?` por **cada** nodo.
- `src/storage/engine/delete.rs:322-328` — `is_deleted` = `backend.get(BackendPartition::Tombstones, key)`.
- `src/storage/engine/get.rs:739,855` — `get_many` ya descarta nodos con `NodeFlags::TOMBSTONE`
  (cache) y `FLAG_TOMBSTONE` (vstore), así que el probe por fila no aportaba ninguna fila extra.
- `src/storage/engine/delete.rs:302-318` — la partición `Tombstones` solo se borra en
  `purge_permanent`; ningún path productivo la escribe.
- `src/physical_plan/vector.rs:246` (HEAD) — el mismo probe per-nodo en `PhysicalVectorSearch::next`.

**Refutación parcial:** el coste no era 100k lookups *de tombstones existentes* — la partición está
vacía en producción — sino 100k `get` a una partición vacía: el N+1 es real (I/O por fila), el
conjunto resultante siempre estaba vacío.

## Impacto mapeado (Regla 0)

- **Archivos leídos:** `src/physical_plan/scan.rs` (completo), `src/physical_plan/vector.rs:220-274`,
  `src/storage/engine/delete.rs:180-329`, `src/storage/engine/get.rs:660-900`,
  `src/storage/engine/txn.rs:540-565`, `src/backend.rs:186-336`.
- **Referencias hacia dentro:** `PhysicalScan::new` — 4 call sites (`planner.rs:538,576,613`,
  `physical_plan/vector.rs:457`); `PhysicalOperator::next` solo lo consume el executor.
- **Referencias hacia fuera:** `storage.get_many`, `storage.backend.scan`, `deserialize_node_payload::<NodeMetadata>`.
- **Veredicto:** **bajo**. Sin API pública nueva, sin cambio de firma. El filtro pasa de `next()`
  (por fila, con I/O) a `open()` (una vez).

## Steps

- [x] Premisa re-medida en HEAD
- [x] RED `f567_scan_does_not_probe_tombstones_per_row` (50 GETs ≠ 0)
- [x] GREEN: `load_tombstones` en `open()` + `HashSet` en `next()`
- [x] P2-01: `tombstone_scans == 1` + test funcional de filtrado (`f567_tombstoned_id_is_filtered_from_the_scan`)
- [x] P2-01: mismo probe eliminado en `PhysicalVectorSearch::next` (`vector.rs:241-250`)
- [x] Verify: suite completa (3144) + clippy + rustfmt
- [x] Review P2-01 (`vanta-review`)

## Review (P2-01)

- **Reviewer:** `vanta-review` (sesión `ses_db69736a0ffeOJpO7XXrFwSBgN`), contexto distinto del autor;
  re-ejecutó la suite completa (3141/3141 en ese momento), `test(f567)` y clippy.
- **Ronda 2 / 3:** ✅ **APPROVE** sostenido (R2: 0 Required; R3: sin cambios de código en esta tarea).
- **Optionals aplicados:** (1) el snapshot ahora tiene *además* un test funcional que escribe una
  clave real en `Tombstones` y exige que la fila no salga + `tombstone_scans == 1`; (2) el N+1
  equivalente de `vector.rs:246` se eliminó en esta tanda; (3) nota `ponytail:` sobre el `HashSet`
  sin cap (partición solo-lectura) y sobre el `backend.scan` que aún materializa metadata.
- **Semántica documentada:** el conjunto es un **snapshot de `open()`**; un delete concurrente
  durante un scan largo no se ve fila a fila (antes tampoco: `is_deleted` consultaba una partición
  que nadie escribe).
- **Follow-up declarado (R2, fuera del impact map):** `src/sdk/api/graph.rs:328-331` tiene la
  **tercera** copia del N+1 (`engine.is_deleted(node.id)?` por nodo sobre todo el Default). Es la
  misma clase de defecto; no se tocó acá (superficie SDK, `src/sdk/**` solo si el cap lo exige).
  Reportado para fila `FIND-*` nueva.

## Invariantes

- El path `X#<id>` sigue validando el id numérico (FIND-524), devuelve el nodo exacto y **no** paga
  el scan de tombstones.
- Las filas devueltas por un scan son las mismas: `get_many` ya excluía tombstoneadas
  (vstore/`FLAG_TOMBSTONE` o cache), y el conjunto resuelto replica el resto.
