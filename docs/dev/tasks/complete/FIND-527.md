---
title: "FIND-527 — `PROFILE candidate_k` se parseaba y se ignoraba en el path IQL"
kind: task
status: completed
description: "El AST y el parser aceptaban `candidate_k` y la doc prometía un candidate budget, pero el planner IQL nunca lo leía: solo lo consumía el path SDK. Ahora fija la ventana del brazo ANN."
---

# FIND-527 — `PROFILE candidate_k` se parseaba y se ignoraba en el path IQL

- **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (core · Media · 1d)
- **SDP:** test-driven-development

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `cargo check -p vantadb --all-targets` → antes: `3 × error[E0425]: cannot find
  function candidate_window in this scope`; después:
  `cargo nextest run --profile audit -p vantadb -E 'test(physical_plan) or test(find570) or test(f527) or test(temperature) or test(governor)' --build-jobs 4`
  → **129/129 passed** (incluye `f527_candidate_k_is_observed_end_to_end`).
- **Contrato:** `cargo nextest run --profile audit -p vantadb -E 'test(candidate_window) or test(f527)' --build-jobs 4`
  + `cargo clippy -p vantadb --all-targets -- -D warnings` + `cargo fmt --check`.

## Premisa (verificada en HEAD)

- `src/parser/grammar.rs:342,376` — `candidate_k` se parsea y se guarda en
  `SearchProfileConfig.candidate_k`.
- `src/planner.rs:417-418` (comentario en HEAD) — *"`candidate_k` sigue siendo exclusivo del path
  SDK"*; el planner usaba `vector_candidate_window(limit)` y nunca leía el profile.
- `docs/api/IQL.md:120` — prometía "candidate budget".
- Único consumidor real: `src/sdk/search/fusion.rs:23-31` (`hybrid_candidate_budget`), path SDK.

## Impacto mapeado (Regla 0)

- **Archivos leídos:** `src/parser/grammar.rs` (cláusula PROFILE), `src/search_profile.rs`
  (`SearchProfileConfig`, Copy), `src/planner.rs` (compilación del brazo vectorial 493-583),
  `src/sdk/search/fusion.rs`.
- **Referencias hacia dentro:** `candidate_window` — 1 caller (`optimize_and_compile_with`), tests.
- **Referencias hacia fuera:** `vector_candidate_window`, `SearchProfileConfig`.
- **Veredicto:** **bajo**. Sin API pública nueva (`pub(crate)`). Cambia el número de candidatos que
  se piden al índice cuando el usuario fija `candidate_k`: más recall a más coste, exactamente lo
  documentado; sin `candidate_k` el plan es byte-idéntico al anterior.

## Steps

- [x] Premisa re-medida
- [x] RED: test del contrato (`candidate_window`) → E0425
- [x] GREEN: `candidate_window(profile, limit)` + wiring en el planner + comentario corregido
- [x] Docs: IQL.md explica que `candidate_k` ES la ventana ANN y que nunca baja de `LIMIT`
- [x] Verify: nextest + clippy + fmt
- [x] Review P2-01 (`vanta-review`)

## Review (P2-01 — agente distinto)

- **Revisor:** `vanta-review` (sesión `ses_db85ae89dffeznuNsY5aBIOIlc`; contexto fresco).
- **Premisa (H-07):** confirmada contra HEAD con `git show` — el parser guardaba `candidate_k`
  (`grammar.rs:342,376`), el planner decía literalmente que era "exclusivo del path SDK" y usaba
  `vector_candidate_window(limit)`, y `IQL.md:120` prometía un "candidate budget". `src/parser/**`
  no se tocó (grammar/AST intactos).
- **Enfoque:** `candidate_window(profile, limit)` — explícito = ventana, elevado a `LIMIT` (espejo de
  `hybrid_candidate_budget`) y **capeado a 4096**; sin perfil, la derivación por `LIMIT` queda
  idéntica. Cableado en el brazo ANN (RRF y plano); el camino filtrado escanea por diseño (FIND-521).
- **Cómo se probó:** helper (default, 96, 2 vs LIMIT 10, `usize::MAX` → 4096) **y** extremo a extremo
  (`f527_candidate_k_is_observed_end_to_end`: 5 nodos sin LIMIT → 2 filas con `candidate_k 2`, 5 sin
  perfil), que es el que falla si se revierte el cableado. Verificado en la corrida 129/129.
- **Ronda 1:** CHANGES-REQUIRED — **C1**: `candidate_k` explícito sin techo hacía que
  `search_nearest` reservase cientos de GB antes de cualquier cota por datos (el cost model no ve el
  knob) → **clamp 4096**; **R1**: la doc se contradecía (PROFILE prometía el knob para todo query
  vectorial y el canon de paginación lo daba como solo derivado de LIMIT; frase stale del CBO) → 3
  frases corregidas; **R2**: el test probaba aritmética, no cableado → **test e2e**.
- **Veredicto ronda 2:** ✅ APPROVE.

## Invariantes

- Sin `PROFILE`, la ventana sigue siendo `vector_candidate_window(limit)` (×4, clamp 16-4096, 64
  sin LIMIT): cero cambio de comportamiento por defecto.
- Un `candidate_k` menor que `LIMIT` se eleva a `LIMIT` — misma regla que
  `hybrid_candidate_budget` (`k.max(top_k)`), para no starvear la página.

## Deuda declarada

- El path **SDK** sigue sin tope: `hybrid_candidate_budget` (`src/sdk/search/fusion.rs:23-31`) hace
  `Some(k) => k.max(top_k)` sin clamp y desemboca en la misma asignación ansiosa de
  `search_nearest` (`src/index/search/nearest.rs:145-149`); el cost model no la ve
  (`cost_estimator.rs` estima `VectorSearch` como `min(nodos, 100)` filas). **El guard de memoria del
  executor no cubre ese camino** (premisa inicial de esta tarea refutada por el review). El path IQL
  queda cubierto por el techo 4096 de `candidate_window`; el SDK necesita su propio FIND (clamp
  compartido o en `with_top_k`).
- Con `LIMIT > 4096` la ventana queda en 4096 < página en **ambos** caminos: es el techo pre-existente
  de FIND-313 ganando al `max`, no una regresión de esta tarea.
