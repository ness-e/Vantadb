---
title: "FIND-565 — el plan IQL no expresa los filtros del contrato del SDK"
kind: task
status: completed
description: "`db.query()` no aplica cuarentena, supersesión, ventana válida, confianza, group_by, score band ni cursor; devuelve filas que `db.list`/`db.search` ocultan. Se declara la diferencia en IQL.md (opción aceptada por la fila)."
---

# FIND-565 — el plan IQL no expresa los filtros del contrato del SDK

- **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (core · Media · 1d)
- **SDP:** — (task documental; sin lógica nueva)

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `rg -c '^\| `(as_of_ms|valid_window|confidence_threshold|min_confidence|include_quarantined|exclude_superseded|group_by|range|mmr)`' docs/api/IQL.md`
  — antes: `0` (ninguna sección declaraba la diferencia) → después: **9** filas documentadas.
- **Contrato:** ese `rg` con salida `9` + `node scripts/docs/check-links.mjs` + `cargo fmt --check`.

## Premisa (verificada en HEAD)

- `src/sdk/search/page.rs:376-450` — el path SDK aplica `valid_window`, `min_confidence`,
  `!include_quarantined`, `exclude_superseded`, `confidence_threshold`, `group_by`, `range`,
  cursor (además de `as_of_ms`, `mmr`).
- `src/executor.rs:405-425` — el path IQL solo aplica `filter_low_confidence_summaries`
  (umbral fijo 0.4 sobre `SemanticSummary`) y `filter_valid_at` (`AS OF`).
- Consecuencia: `db.query("SELECT * FROM ns")` devuelve registros en cuarentena y supersedidos (el
  SDK oculta los supersedidos **sólo** con `exclude_superseded` activado, default `false`) y no
  aplica ningún filtro de confianza. Confirmado leyendo ambos paths en HEAD.

## Impacto mapeado (Regla 0)

- **Archivos leídos:** `src/sdk/search/page.rs` (`run_search_page` + selectores),
  `src/executor.rs` (`execute_select`/`execute_query`/filtros), `docs/api/IQL.md` (estructura).
- **Referencias:** solo documentación — ningún símbolo público cambia.
- **Veredicto:** **nulo en código, alto en contrato**. Portar `group_by`/`range`/cursor al plan IQL
  es capacidad nueva (semanas, no 1d) y la propia fila acepta la alternativa documental
  ("o declararlo explícitamente"). Se eligió la declaración: una tabla por filtro, con su
  equivalente IQL y la consecuencia de la diferencia.

## Steps

- [x] Premisa re-medida (ambos paths)
- [x] Sección "Contract Differences vs the SDK Search API" en `docs/api/IQL.md`
- [x] Contrato mecánico: 9 filas (los 9 filtros del hallazgo) + enlaces OK
- [x] Review P2-01 (`vanta-review`)

## Review (P2-01 — agente distinto)

- **Revisor:** `vanta-review` (sesión `ses_db85ae89bffe6c8neCLvSeh8Z6`; contexto fresco, doc-only en
  path adversarial-tier `docs/api/**`).
- **Premisa (H-07):** re-confirmada sobre el árbol — `rg` del contrato → 9; `## Data Manipulation`
  aparece exactamente 1 vez; `check-links` → 0 enlaces markdown rotos; ambos paths del código
  (`executor.rs:406-425` vs `sdk/search/page.rs:376-463`) leídos por el revisor.
- **Enfoque:** declarar la diferencia de contrato en una tabla por filtro (la fila acepta
  explícitamente esa opción frente a portar los filtros al plan IQL, que es capacidad nueva).
- **Cómo se probó:** contrato `rg` (0 en HEAD → 9 en el árbol) + link checker + lectura del código
  que sostiene cada fila. Ronda 1: CHANGES-REQUIRED con 5 Required — (1) `min_confidence`
  contradecía a `confidence_threshold`; (2) el 0.4 se atribuía a todo IQL cuando `SELECT` no aplica
  ningún filtro de confianza; (3) "usá dos `AS OF`" no reproduce `validity_overlaps` (un registro
  estrictamente entre las sondas se pierde); (4) §Valid-Time seguía afirmando equivalencia de
  `valid_window`; (5) faltaba esta sección. **Todos aplicados.**
- **Veredicto ronda 2:** ✅ APPROVE.
- **No bloqueante:** `FIND-565.md` §Premisa describe "supersedidos" sin matizar que el SDK los oculta
  **sólo** con `exclude_superseded` on; el diff de `IQL.md` mezcla hunks de FIND-527/568/569/570 (el
  commit lote los declara).

## Invariantes

- Ningún cambio de comportamiento: el código del executor/planner no se toca.
- `AS OF` y el umbral 0.4 sobre `SemanticSummary` siguen siendo el contrato del path IQL.

## Deuda declarada

- La divergencia sigue viva: documentada, no cerrada. Portar `include_quarantined`,
  `exclude_superseded`, `min_confidence` y `valid_window` al plan IQL es una feature (filas propias,
  con ADR de contrato unificado). El Backlog está bloqueado para esta wave.
- `db.query()` y `db.list()` comparten store pero no contrato; unificar exige decidir si IQL es
  "relational/graph" o "recall" (decisión de Arch, no de este carril).
