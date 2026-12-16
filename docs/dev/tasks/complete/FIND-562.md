---
title: "FIND-562 — La estimación del governor subestima el pico ~9x"
kind: task
status: completed
description: "El estimate del scan usaba 1024 B/fila para un nodo de ~6,5 KB. Ahora se deriva de la dimensión real del índice (`vector_dimension() × 4` + overhead) y un test mide el estimate contra `node.size()`: antes 1024 B vs 6560 B medidos (6,4×), ahora 8192 B (factor 1,25)."
---

# FIND-562 — La estimación del governor subestima el pico ~9x

- **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (core · Media · 2-4h)
- **SDP:** test-driven-development, systematic-debugging, performance-optimization

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb f562 --build-jobs 4` → **2 tests, 2 passed**
  — antes (sonda RED con la constante flat): `estimate 1024 B must be within factor 2 of the measured
  6560 B` (2 failed) → después: estimate de un nodo 1536-d = `2048 + 1536×4 = 8192 B` contra **6560 B**
  medidos con `UnifiedNode::size()`, factor **1,25** (antes **6,4×**).
- **Contrato:** `cargo nextest run --profile audit -p vantadb --build-jobs 4` → **3146 passed, 4 skipped**
  + `cargo clippy -p vantadb --all-targets -- -D warnings` ✅ + `rustfmt --check` de los tocados ✅.

## Premisa (verificada en HEAD)

- `src/cost_estimator.rs:56` (HEAD) — `const AVG_NODE_BYTES: usize = 1024`.
- `src/cost_estimator.rs:257-264` (HEAD) — el estimate del scan es `rows × AVG_NODE_BYTES`, y
  `estimate_plan` toma el pico entre operadores. Con 100k nodos: estimate 100 MB vs ~656 MB reales
  (factor 6,4× medido; la fila decía ~9× — mismo orden, magnitud corregida por medición).
- `src/governor.rs:44-67` — `request_allocation(estimate)` compara contra `max_memory_bytes`
  (2 GiB en `executor.rs:819`): con el estimate mentiroso el guard admite ~6-9× más de lo que cree.
- `src/storage/engine/stats.rs:125-130` — el guard de presión **ya** usa el RSS real
  (`_get_rss_virt`) con fallback: la segunda mitad del `Fix` de la fila ya estaba aplicada en HEAD.
- `src/index_port.rs:431` — `vector_dimension()` da la dimensión viva sin escanear nada.

**Refutación parcial:** el "guard de 2 GiB" no es el guard de memoria del proceso — es la admisión
por query del governor; el guard de presión (RSS) ya medía bien desde FND-01-F1. Lo que mentía era
**el estimate**, y es lo que se corrige acá.

## Impacto mapeado (Regla 0)

- **Archivos leídos:** `src/cost_estimator.rs` (completo), `src/governor.rs` (completo),
  `src/executor.rs:810-850`, `src/storage/engine/stats.rs:105-206`, `src/index_port.rs:425-440`,
  `src/node/unified.rs:164-176`, `src/node/vector_data.rs:121-132,266-275`.
- **Referencias hacia dentro:** `AVG_NODE_BYTES` — 6 usos, todos dentro del módulo;
  `estimate_plan_cost` (governor) → `CostEstimator::estimate_plan` (executor, admisión).
- **Referencias hacia fuera:** `IndexPort::vector_dimension`, `hnsw.node_count`, `UnifiedNode::size`.
- **Veredicto:** **bajo**. Sin API pública nueva; cambia un número interno (el estimate) y por eso
  puede rechazar queries que antes se admitían — que es el objetivo de la fila.

## Steps

- [x] Premisa re-medida en HEAD
- [x] RED: sonda con la constante flat → 1024 B vs 6560 B medidos (factor 2 falla)
- [x] GREEN: `node_bytes()` = overhead fijo + `vector_dimension() × sizeof(f32)`
- [x] P2-01: el brazo `VectorSearch` también usa la dimensión viva (el fallback ya no se usa siempre)
- [x] Verify: suite completa (3144) + clippy + rustfmt
- [x] Review P2-01 (`vanta-review`)

## Review (P2-01)

- **Reviewer:** `vanta-review` (sesión `ses_db69736a0ffeOJpO7XXrFwSBgN`), contexto distinto del autor.
- **Ronda 1:** ✅ **APPROVE**, 0 Required. Verificó: `node_bytes()` lee `vector_dimension()` (dato en
  memoria); el test compara contra `node.size()` medido; el estimate nuevo no rompe
  `test_estimate_plan_cost_feeds_allocation` ni la admisión normal.
- **Ronda 2:** ✅ **APPROVE**. Confirmó que el brazo `VectorSearch` también usa la dimensión viva y
  que la Medición del archivo (2 tests, 6,4×) coincide con la corrida.
- **Ronda 3:** ✅ **APPROVE** (sin cambios de veredicto): solo comentarios/mensajes y el refactor
  `live_dims()`; el estimate es idéntico al aprobado.
- **Nits corregidos:** (1) la evidencia de Medición citaba el selector combinado (6 tests) — ahora
  cita `f562` → **2 tests**; (2) "~9x" queda como título de la fila original, pero la medición
  registrada es **6,4×** (1024 vs 6560 B) — Regla 9: el número citado es el medido; también se
  corrigieron los comentarios y el mensaje del test en el código; (3) `live_dims()` único para los
  dos brazos (Scan y VectorSearch) para que no diverjan.
- **Optionals aceptados como deuda declarada:** (a) `NODE_FIXED_BYTES = 2048` sobreestima bases sin
  vector (~5-7×/fila) — falla cerrado, heurística documentada; (b) el estimate de **filas** del scan
  sigue siendo `hnsw.node_count()`, que puede ser 0 en una base cargada en bulk con rebuild diferido
  (pre-existente, fuera de la fila: el fix de esta fila es de **bytes**).

## Nota de zona

`src/cost_estimator.rs` no figuraba en la lista ZONA del dispatch, pero la fila `FIND-562` cita
`cost_estimator.rs:56` y `:260` como el sitio del defecto; el fix no cabe en `governor.rs` sin
duplicar la autoridad del estimador (el governor solo delega). Se tocó únicamente `node_bytes()`,
la constante del módulo y el brazo `VectorSearch`.

## Invariantes

- El estimador sigue sin escanear: solo lee `cardinality_stats`, `hnsw.node_count()` y
  `vector_dimension()` (ya en memoria).
- El estimate es una **heurística de bytes por fila, no un techo**: con filas de strings grandes
  subestima; el techo real es el cap medido de `FIND-561` (`resident_bytes`).
- Los tests de selectividad (FIND-554/560/915) no cambian.
