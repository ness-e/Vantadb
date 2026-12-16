---
title: "FIND-569 — `WITH TEMPERATURE` no tenía efecto observable"
kind: task
status: completed
description: "El governor solo capea `Traverse.max_depth`, y `Traverse` no tiene operador físico: toda query real era idéntica con TEMPERATURE 0.0 y 0.9. El límite ahora se reporta (bool) y se documenta el no-op real."
---

# FIND-569 — `WITH TEMPERATURE` no tenía efecto observable

- **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (core · Baja · 2-4h)
- **SDP:** test-driven-development, systematic-debugging

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `cargo check -p vantadb --all-targets` → antes: `4 × error[E0600] cannot apply unary
  operator '!' to type '()'` (los tests pedían el veredicto que la función no devolvía); después:
  `cargo nextest run --profile audit -p vantadb -E 'test(physical_plan) or test(find570) or test(f527) or test(temperature) or test(governor)' --build-jobs 4`
  → **129/129 passed**; el golden de API pública se regeneró
  (`public_api_snapshot_matches_committed_file` PASS) con **1 línea** cambiada.
- **Contrato:** ese selector + `cargo clippy -p vantadb --all-targets -- -D warnings` +
  `cargo fmt --check` verdes.

## Premisa (verificada en HEAD)

- `src/governor.rs:86-97` — `apply_temperature_limits` solo recorre `LogicalOperator::Traverse` y
  capea `max_depth > 3 → 3` cuando `temperature > 0.8`.
- `src/planner.rs:399-403` — `Traverse { .. } => {}`: **el planner lo ignora** y no existe operador
  físico de traversal; el executor solo compila `optimize_and_compile`.
- Conclusión medida: para todo plan que el executor puede ejecutar, `WITH TEMPERATURE 0.5` y
  `WITH TEMPERATURE 0.9` producen el **mismo** operador físico y el mismo resultado.

## Impacto mapeado (Regla 0)

- **Archivos leídos:** `src/governor.rs` (completo), `src/executor.rs` (`execute_plan` 805-850),
  `src/planner.rs` (match de operadores 347-410), `docs/api/IQL.md` (tablas de cláusulas).
- **Referencias hacia dentro:** `apply_temperature_limits` — 1 caller productivo
  (`Executor::execute_plan`) + 4 tests.
- **Referencias hacia fuera:** `LogicalPlan`, `LogicalOperator::Traverse`.
- **Veredicto:** **bajo/medio**. Firma pública: `governor` es `pub mod` (`src/lib.rs`) y
  `apply_temperature_limits` figura en `tests/api/public-api.txt`, así que `() -> bool` **sí** cambia
  la superficie → el golden se regeneró en este changeset (1 línea) y el commit llevará el cambio de
  API (aditivo: el valor de retorno). Sin flags nuevas. No se implementa un efecto sobre el
  resultado: capear `LIMIT` o la ventana ANN cambiaría **qué filas** devuelve la query según un
  parámetro de "temperatura", que es lo que FIND-521 prohíbe (el plan decide HOW, nunca WHAT).

## Steps

- [x] Premisa re-medida
- [x] RED: 4 tests contra el veredicto `bool` → E0600
- [x] GREEN: `apply_temperature_limits -> bool` + diagnóstico `debug!` en el executor
- [x] Docs: `WITH TEMPERATURE` declarado no-op en las dos superficies (`FROM`/`MATCH` y `SELECT`)
- [x] Verify: nextest + clippy + fmt
- [x] Review P2-01 (`vanta-review`)

## Review (P2-01 — agente distinto)

- **Revisor:** `vanta-review` (sesión `ses_db85ae8acffeXgQZgCbeCKL3iy`; contexto fresco).
- **Premisa (H-07):** confirmada estáticamente — `apply_temperature_limits` es el único lector de
  `LogicalPlan.temperature` y solo toca `Traverse`; `planner.rs` lo descarta (`Traverse { .. } => {}`),
  así que toda query ejecutable es idéntica a 0.0 y 0.9.
- **Enfoque:** documentar el no-op en ambas superficies + diagnóstico `debug!` keyed en el **plan**
  (no en `applied`, para cubrir `SIGUE`); `-> bool` reporta si el governor aplicó algo, sin cambiar
  semántica de resultado (FIND-521).
- **Cómo se probó:** RED `cargo check --all-targets` → 4× E0600; GREEN selector
  `physical_plan|find570|f527|temperature|governor` → 129/129; clippy/fmt limpios; golden de API
  pública regenerado y su test PASS.
- **Ronda 1:** CHANGES-REQUIRED — golden de API pública stale (Critical) + diagnóstico silencioso en
  el caso `SIGUE` + comentario stale de "Top-K" + nits. **Todos aplicados** (golden 1 línea,
  guard por temperatura del plan, comentario corregido, aserción de `max_depth`).
- **Veredicto ronda 2:** ✅ APPROVE. El "nit" de indentación del comentario no aplicaba: la
  alineación de 59 espacios es el output canónico de `rustfmt` para un bloque de comentarios tras
  una línea con comentario trailing (`cargo fmt --check` falla si se re-indenta a 8).

## Invariantes

- Ningún cambio de resultado por temperatura: el clause sigue sin narrowing.
- `temperature > 0.8` sigue capeando `Traverse.max_depth` (contrato histórico del governor).

## Deuda declarada

- Mientras no exista un operador físico de traversal, el único efecto posible de `TEMPERATURE`
  sigue siendo nulo; si se implementa `Traverse` físico, el diagnóstico `debug!` del executor deja
  de dispararse automáticamente (el bool pasa a `true`).
- `ResourceGovernor::query_timeout_ms` sigue sin consumirse en `execute_plan` (fuera de alcance).
