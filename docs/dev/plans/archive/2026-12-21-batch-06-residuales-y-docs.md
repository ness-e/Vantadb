---
title: "Plan de ejecución: Batch 6/6 — residuales, repo y harness"
kind: plan
status: archived
description: "Sexto y último lote (14 tareas) del plan-batch: repo/docs (FIND-1172/73), evals (FIND-207, MEMG-23), secretos (FIND-1065), harness H3-03/04/06/07, memoria MEMG-22, benchmarks FIND-314, MGR-15/18/20. Paso 0 verificado por subagente read-only por tarea."
---

# Plan de Ejecución: Batch 6/6 — residuales, repo y harness

> **Inicio:** 2026-12-21
> **Estado:** ✅ COMPLETED (14/14 — 2026-12-26) · archivado en `docs/dev/plans/archive/2026-12-21-batch-06-residuales-y-docs.md`
> **Fuente:** `docs/dev/Backlog.md` (113 pendientes) → lote del usuario en esta sesión
> **Regla del lote:** `todas se ejecutan` (sobre las seleccionadas) — **Fuente del lote:** `usuario`
> **Exclusiones del usuario (2026-12-21):** «excluir las bloqueadas y las que no sean de codigo» → fuera del batch: `NOT-06`, `MKT-19`, `FIND-334`, `FIND-654`, `OLD-01`, `FIND-272`, `FIND-333`, `FIND-1174` (corrección en Notion vía sesión del owner) y `DIST-18` (publicación con tokens del owner; la decisión del owner de publicar vanta-proxy en 0.10.0 queda registrada en el Plan 1).
> **Paso 0:** 14/14 verificadas por subagente read-only (tandas de 5, 2026-12-21).
> **Autonomous:** false
> **SDP:** `campaign_discover_skills_v2` no disponible → skills inferidas del catálogo y declaradas por tarea.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 14 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬇️ downhill = 0 steps pendientes · ⬆️ uphill = 0 incógnitas abiertas · **Wave 0:** 6/6 ✅ (`d2a1e2508`, `e3343f422`, `395c2e751`/`e33d388`, `7883d69ce`, `c8b3b9b63`, `c300a7be5`; drift `public-api.txt` aislado en `c8b5b720f`) · **Wave 1:** 6/6 ✅ (`5e212745d`, `d3d3e259e`/`c8f439b`, `f33d60e51`/`7f72da7`, `b30e6e616`, `bef5d1002`, `483e22393`; fix `md_import.rs` en `d3f275cc5`) · **Wave 2:** 2/2 ✅ (`ebcf068c8`/`7f098ef`, `0bae36026`/`f849de5`) · **Review 14/14: OK**

> **Premisas re-definidas por el Paso 0:** `FIND-1065` (token Discord ya redactado; quedan 7 tokens en claro fuera del repo), `FIND-207` (self-test de `head_to_head.py` rojo hoy), `H3-03` (rotación no aplicada desde 2026-12-07), `H3-06` (la ruta del plan de acción está borrada; doble listado en 3 agentes), `H3-07` (`instructions` no es no-op en v2.6.6), `MEMG-22` (`record.rs` mide 59 667 B), `MGR-15` (refs de snapshot/export refutadas), `MGR-18` (`heat` es popularidad, no fiabilidad).

## Tasks

> **Nota de waves:** `docs/dev/Backlog.md` es artefacto de cierre serializado. Conflictos reales: `docs/` (1172/1173), `.opencode/agents/*.md` (H3-06/H3-07), `.opencode/` gate compartido (H3-03/04/06/07).

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-1173 | 0 | `.opencode/` (`commands/harness.md`, `agents/*.md`) | H3-07 (adyacente) | `node dev-tools/check-harness-contract.mjs --root .` + `pwsh dev-tools/check-closure.ps1 -Diff` | `docs/dev/tasks/complete/FIND-1173.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ DONE (`395c2e751` / `e33d388`) |
| FIND-207 | 0 | `evals/runners/adapters.py`, `evals/runners/head_to_head.py` | contrato write-quality reconciliado | `python evals/runners/head_to_head.py --self-test` (verde) + `--check` + `python evals/memory_harness.py --self-test` | `docs/dev/tasks/complete/FIND-207.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ DONE (`d2a1e2508`) |
| MEMG-22 | 0 | `src/sdk/types/record.rs`, `src/sdk/serialization/mod.rs` | MEMG-05 (Plan 1), MEMG-12, SCH-02 (cerradas) | `cargo nextest run --profile audit -p vantadb --test memory_api --test memory_export_import --test memory_graph_lineage --build-jobs 2` | `docs/dev/tasks/complete/MEMG-22.md` | 2d | 🟡 | 🟡 P3 | 🟥 | ✅ DONE (`c300a7be5`) |
| MEMG-23 | 0 | `evals/memory_harness.py` | VER-08 (cerrada) | `python evals/memory_harness.py --self-test` + `python evals/calibration.py --selftest` | `docs/dev/tasks/complete/MEMG-23.md` | 3d | 🟡 | 🟡 P3 | 🟨 | ✅ DONE (`c8b3b9b63`) |
| FIND-314 | 0 | `benchmarks/competitive_bench.py`, `benchmarks/beir_recall_bench.py` | BENCH-02 (cerrada) | `.venv/Scripts/python benchmarks/competitive_bench.py --self-test` + `benchmarks/beir_recall_bench.py --self-test` | `docs/dev/tasks/complete/FIND-314.md` | 4h | 🟢 | ⚪ Nice | 🟩 | ✅ DONE (`e3343f422`) |
| MGR-18 | 0 | `docs/dev/research/mgr-18-meta-memory.md` | MGR-12/13 (contexto) | `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs` + `pwsh scripts/validate-docs-coverage.ps1` | `docs/dev/tasks/complete/MGR-18.md` | 3d | 🟡 | 🟠 Media | 🟨 | ✅ DONE (`7883d69ce`) |
| FIND-1172 | 1 | `docs/.obsidian/`, `.gitignore`, `.agents/skills`, `docs/user/discord/todo.md` | FIND-1173 | `git ls-files | Select-String '\.obsidian' | Measure-Object -Line` → 0 + `git ls-files -ci --exclude-standard` → 0 + docs gates | `docs/dev/tasks/complete/FIND-1172.md` | 1d | 🟢 | 🟠 Media | 🟩 | ✅ DONE (`bef5d1002`) |
| H3-04 | 1 | `.opencode/rules/` | H3-02 (Plan 2) | `rg -n "0\.7\.0|1\.94\.1|0\.1\.5|0\.4\.0|query_lisp|metadata\.rs|vantadb-wasm/" .opencode/rules` → vacío + Gate H | `docs/dev/tasks/complete/H3-04.md` | 1d | 🟢 | 🟠 Media | 🟩 | ✅ DONE (`d3d3e259e` / `c8f439b`) |
| H3-03 | 1 | `.opencode/task-system/memory/` | — | `pwsh .opencode/task-system/memory/rotate-memory.ps1 -WhatIf` + Gate H | `docs/dev/tasks/complete/H3-03.md` | 1d | 🟡 | 🟠 Media | 🟩 | ✅ DONE (`f33d60e51` / `7f72da7`) |
| MGR-15 | 1 | `src/skills.rs`, `vanta-memory/src/core/dream/`, `docs/dev/research/mgr-15-*.md` | MGR-07 (Plan 5), MGR-08 (Plan 2) | `cargo nextest run --profile audit -p vantadb --test skills_smoke` + `-p vanta-memory --test dreaming --test adr_bugfix_tests` + `-p vantadb-mcp --test skills_tests --test dream_tests` | `docs/dev/tasks/complete/MGR-15.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ DONE (`483e22393`) |
| MGR-20 | 1 | `docs/dev/research/mgr-20-adoption-plan.md` | usuarios externos en beta (humano) | `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; node scripts/docs/gen-index.mjs --check` | `docs/dev/tasks/complete/MGR-20.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ DONE (`b30e6e616`) |
| FIND-1065 | 1 | `.env.tokens` (untracked), `docs/dev/Backlog.md` | rotación del owner (`TOKEN-ROTATION.md`) | `git check-ignore -v .env.tokens` + conteo de asignaciones con valor (hoy 7; 0 = limpio) | `docs/dev/tasks/complete/FIND-1065.md` | 1h | 🟢 | 🟡 Baja | 🟩 | ✅ DONE (`5e212745d`) |
| H3-06 | 2 | `.opencode/agents/vanta-engine.md`, `vanta-worker.md`, `vanta-arch.md` | H3-05 (Plan 2) | `rg -n '^- \`/pipeline task\`' .opencode/agents/vanta-engine.md .opencode/agents/vanta-worker.md` + `git ls-files .opencode/task-system/enforcement/verify-log.jsonl` → vacío | `docs/dev/tasks/complete/H3-06.md` | 0.5h | 🟢 | 🟡 Baja | 🟩 | ✅ DONE (`ebcf068c8` / `7f098ef`) |
| H3-07 | 2 | `opencode.jsonc`, `.opencode/agents/*.md`, `dev-tools/check-harness-contract.mjs` | H3-06 (mismos ficheros) | `cd .opencode; node ../dev-tools/check-harness-contract.mjs --root ..` + `opencode debug agents` | `docs/dev/tasks/complete/H3-07.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ DONE (`0bae36026` / `f849de5`) |

### Task 1: FIND-1173 — Harness: números stale y dependencia cruzada

- **Verificación real:** ✅ CÓDIGO-REAL con matices — `.opencode/` fuera de git padre (`.gitignore:210`, repo propio); gates fragmentados (hooks, contrato de 16 checks, closure, 13 scripts en `dev-tools/`, 26 en `scripts/docs/`); nombres de crates mixtos; monolitos confirmados pero sus cifras son líneas no vacías (`vantadb-code/src/lib.rs` = 6 548 reales / 6 067 no vacías; `tools.rs` 6 616 / 6 305).
- **Medición:** `git ls-files .opencode` → 0 en el padre; `(Get-Content vantadb-code/src/lib.rs).Count` → 6548.
- **Gate Justificación:** `/harness` (`.opencode/commands/harness.md` → subagente `vanta-harness` → contrato + closure) es el gate existente; `harness.md:13-16` dice 13 checks y el array tiene 16 (drift).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. la fila declara Dependencias=FIND-1170 (cross-link erróneo: sin path común) · 2. `.opencode` tiene 5 ficheros modificados sin commit → Gate H puede estar rojo por otro carril · 3. `.agents/skills` es junction a `.opencode/skills`: no borrar sin comprobar.
- **Pre-mortem:** medir con `Measure-Object -Line` y creer que son líneas totales; tocar `.opencode` desde el repo padre; arreglar números sin fuente única.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ (en `.opencode` con Gate H) · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | commit en repo equivocado | Gate H y commit dentro de `.opencode` | pre-commit |
  | 🟡×🟠 | números stale | derivarlos o eliminarlos | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | corregir citas | pendiente | check-harness |
- **Notas:** `vantadb-mcp/src/handlers/tools.rs` 68 fn / ~107 arms; FIND-1172 depende de esta. **SKILLS_CARGADAS:** `writing-plans`, `documentation-skill`, `ci-cd-and-automation`.

### Task 2: FIND-207 — Runner mem0 native + self-test rojo

- **Verificación real:** ✅ CÓDIGO-REAL parcial con parte refutada («test e2e verde») — soporte native existe (`evals/runners/adapters.py:207-208,217-222,241,277,348`; `--mem0-mode` en `head_to_head.py:470`), pero **el self-test está rojo hoy en develop**: `python evals/runners/head_to_head.py --self-test` → `AssertionError {'value': 0.0}` en `head_to_head.py:439` (check 8) porque `memory_harness.py:568` exige `rec["source"]=="db"` y `Mem0Store.get` (`adapters.py:280-288`) no lo devuelve.
- **Medición:** `python evals/runners/head_to_head.py --self-test` → falla check 8; `python evals/runners/head_to_head.py --check` → `mem0 | ok | 2.2.1 | mode=raw`.
- **Gate Justificación:** el harness de memoria (`evals/memory_harness.py`) es contrato compartido y no se fork; el orden es reconciliar el contrato write-quality primero (raw verde), native después.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. requiere key+budget del owner para native · 2. en native la extracción reescribe payloads → `get` por `session_id` puede dejar de ser exacto · 3. `except Exception: pass` (`adapters.py:322-325`).
- **Pre-mortem:** correr native con el contrato roto; forkear el harness; asumir metadata preservada.
- **Stop conditions:** appetite excedido | rabbit hole (native sin key) | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (native real) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ (self-test verde + contrato reconciliado; native documentado como owner-gated) · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | contrato roto | arreglar `source` en `Mem0Store.get` | self-test |
  | 🟡×🟠 | sin key | dejar `--check` documentado | owner |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | reconciliar contrato | pendiente | pytest |
- **Notas:** pin `mem0ai==2.2.1` (`adapters.py:94`); hermanos cerrados FIND-205/206; costo native $10-50 es estimación no medida (`VER-09.md:69`). **SKILLS_CARGADAS:** `systematic-debugging`, `test-driven-development`, `source-driven-development`.

### Task 3: MEMG-22 — Procedencia multi-fuente por campo

- **Verificación real:** ✅ CÓDIGO-REAL en el fondo con cifra refutada — `property_source` → 0 hits; `track_property_source` solo en docs; `record.rs` mide **59 667 B** hoy (la fila dice 47 865; re-tocada por SCH-02/MEMG-15/FIND-280 desde 2026-11-27).
- **Medición:** `(Get-Item src/sdk/types/record.rs).Length` → 59667; `rg -c "property_source" src vanta-memory` → 0.
- **Gate Justificación:** el canal v2 existe (`__vanta_*` en `serialization/mod.rs:35-51`, `memory_record_from_node_inner:635`, `memory_record_to_node_owned:769`) y `merge.rs:18-26` documenta que el fingerprint de merge es solo `payload + metadata` → el linaje por campo debe vivir en metadata para sobrevivir merges.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. golden de API pública (`public-api.txt:7197,11238`) se regenera con `VANTADB_PUBLIC_API_UPDATE=1` · 2. JSON de export v2 es contrato fijo (`memory_export_import.rs:470-471`) · 3. defaults duplicados serde vs `Default` (`record.rs:499` vs `:525-557`): un campo nuevo va en ambos.
- **Pre-mortem:** añadir al struct y no al serde; romper export v2; perderse en el merge.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (modelo de metadata) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | merge pierde el linaje | clave en metadata + test de merge | CI |
  | 🟡×🟠 | romper golden | regenerar con script | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | campo + serde + tests | pendiente | nextest |
- **Notas:** `record.rs` ~1500 líneas con 10+ tipos públicos (módulo-dios 🟡); unit `record.rs:924`; claves `__vanta_` no escribibles por usuario (`cli_handlers/crud.rs:46`). **SKILLS_CARGADAS:** `writing-plans`, `test-driven-development`, `database-schema-designer`.

### Task 4: MEMG-23 — "Mejora con experiencia" (STATE-Bench-style)

- **Verificación real:** ✅ CÓDIGO-REAL como hueco real con matices — `VER-08` cerrada (`tasks/closed/VER-08.md:4`), harness existe (`evals/memory_harness.py:477`); test-time learning y olvido selectivo: 0 (`rg "STATE-Bench|test-time|MemoryAgentBench" evals/` → 0); pares accuracy+tokens ya existen parcialmente (`:670-673,750`) con `meta.llm_calls`/`est_cost_usd` fijos en 0 (`:704-708`).
- **Medición:** `rg -n "token_pairs" evals/memory_harness.py` → `:670,:750`; `rg -n "STATE-Bench" .` → solo `Backlog.md:78`.
- **Gate Justificación:** `run_harness` es contrato de store reusado por `eval_beam.py`, `adapters.py` y `head_to_head.py`; invariante: default path sin claves nuevas ni métricas cambiadas (`:486-498`, assert `:879-881`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. medir «mejora al acumular» exige tareas repetidas y el protocolo actual ingiere cada pregunta una vez (`:513-532`) → diseño de experimento nuevo · 2. `VantaStore` no expone `forget` (`:331-460`) · 3. dataset STATE-Bench no está en el repo.
- **Pre-mortem:** cambiar la firma y romper evaluadores; dataset inventado; métrica sin baseline.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (dataset, protocolo repetido) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | romper runners | mantener default path | self-test |
  | 🟡×🟠 | sin dataset | diseñar protocolo reproducible | kickoff |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | protocolo + métrica | pendiente | selftest |
- **Notas:** `run_harness` 6 args y >20 líneas; `except Exception: pass` (`:232-233`); artefacto `summary_cells`/`write_summary` (`:967-1041`). **SKILLS_CARGADAS:** `doubt-driven-development`, `test-driven-development`, `source-driven-development`.

### Task 5: FIND-314 — Benchmark pgvector

- **Verificación real:** ✅ CÓDIGO-REAL con entorno incompleto — `docker --version` falla; no hay `pgvector`/`psycopg` en `.venv`; el registry de motores (`competitive_bench.py:1085-1091`) solo tiene vanta/lance/chroma/qdrant/milvus y `beir_recall_bench.py:979-988` solo vanta/sqlite-vec; la elección sqlite-vec sobre pgvector está documentada (`BENCHMARKS.md:2170`, §21 `:2130`).
- **Medición:** `docker --version` → no disponible; `.venv/Scripts/python -c "import importlib.util as u; print(u.find_spec('pgvector'))"` → None.
- **Gate Justificación:** el patrón está montado: import opcional (`competitive_bench.py:83-95`), entrada en registry (`:1085-1091`) y función `bench_*` que devuelve el dict común (p.ej. `bench_qdrant:606-693`).
- **Gate Result:** ✅ DO (código del bench; el rerun queda condicionado a un entorno con PostgreSQL)
- **Top 3 riesgos:** 1. pgvector exige servidor PostgreSQL + extensión + driver: rompe la filosofía no-docker (`benchmarks/README.md:83-84,142`) · 2. replicar la semántica de timers (FIND-253) y el teardown Windows (FIND-72) · 3. no verificable aquí sin PG.
- **Pre-mortem:** añadir el engine sin poder medirlo; romper el self-test; mezclar setup con ingest.
- **Stop conditions:** appetite excedido | rabbit hole (levantar PG) | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (entorno PG) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ (código + self-test; corrida documentada como pendiente de entorno) · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | bench no ejecutado | dejarlo documentado, no inventar números | cierre |
  | 🟡×🟠 | romper self-test | correr los dos self-tests | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | engine + self-test | pendiente | python |
- **Notas:** `_hit_indices` duplicado (`beir:420-429` vs `competitive:354-363`); bloques de recall+percentiles duplicados por `bench_*`. **SKILLS_CARGADAS:** `test-driven-development`, `source-driven-development`, `performance-optimization`.

### Task 6: MGR-18 — Meta-memoria: fiabilidad calibrada

- **Verificación real:** ✅ CÓDIGO-REAL (capacidad inexistente, refs vivos) — `operational_metrics` (`sdk/api/admin.rs:154`, tipo `sdk/types.rs:514`), `SceneMeta.heat` (`vanta-memory/.../abstractions/types.rs:245,253`), `audit_text_index` (`sdk/search/audit.rs:11`) existen; `rg -i "reliability_score|revalidat|meta_memory" src vanta-memory/src` → 0 hits de código.
- **Medición:** `rg -n "pub fn operational_metrics" src/sdk/api/admin.rs` → 154; `rg -c "reliability_score|revalidat" src vanta-memory/src` → 0.
- **Gate Justificación:** piezas reutilizables: `confidence`/`ConfidenceClass` (declarada, no calibrada), abstención selectiva SCH-05, decay/heat MEMG-07, auditoría de índice.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `heat` es popularidad/decay, no fiabilidad · 2. P(IK)/verbalized confidence exigen LLM y `llm` vive tras `remote-inference` (no default) → la spec debe decidir determinista vs LLM · 3. sin dataset de calibración no hay «scores calibrados vs baseline».
- **Pre-mortem:** confundir heat con fiabilidad; prometer calibración LLM sin feature; spec sin dataset.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (determinista vs LLM, dataset) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | spec sin datos | declarar dataset o método | kickoff |
  | 🟡×🟠 | heat mal usado | documentar diferencia | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | spec + Cierre | pendiente | docs |
- **Notas:** DTO duplicado 3× (`sdk/types.rs:514`, `metrics/core/snapshot.rs:46`, `vantadb-python/src/convert.rs:700`); tests `operational_metrics.rs`, `text_index_recovery.rs`, `forgetting_curve.rs`. **SKILLS_CARGADAS:** `brainstorming`, `spec-driven-development`, `writing-plans`, `documentation-skill`.

### Task 7: FIND-1172 — Limpieza de repo y docs

- **Verificación real:** ✅ CÓDIGO-REAL en 4/6 con 2 refutados/ambiguos — 27 `.obsidian` trackeados bajo `docs/.obsidian/`; `docs/user/discord/todo.md` trackeado e ignorado (`.gitignore:267`); `.agents/skills` duplica los 8 dirs de `.opencode/skills` (`.agents/` ignorado por `.git/info/exclude:9`); 12 trackeados-ignorados exactos; **no hay strays en raíz** (refutado); el claim de «4 dirs vacíos» es trivialmente cierto (git no trackea dirs), en disco hay 2 ignorados + keyspaces de runtime.
- **Medición:** `git ls-files | Select-String '\.obsidian' | Measure-Object -Line` → 27; `git ls-files -ci --exclude-standard | Measure-Object -Line` → 12.
- **Gate Justificación:** `b0d740e32` (backup del vault) y `FIND-1101` (layout monorepo) son las decisiones previas; la regla de sync de skills está en `SKILLS-MANIFEST.md:10`.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. perder `.obsidian` puede romper la navegación del vault (fue intencional) · 2. borrar trackeados-ignorados pierde notas de extracción · 3. las DBs son regenerables pero grandes (`.codegraph/codegraph.db` 156 MB).
- **Pre-mortem:** borrar el vault; borrar notas de extracción; tocar `.agents/skills` junction.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | pérdida de datos | backup antes + revisar cada path | kickoff |
  | 🟡×🟠 | junction rota | no borrar `.agents/skills` sin comprobar | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | limpieza por lotes | pendiente | git |
- **Notas:** FIND-1173 antes; gates de docs tras borrar `.md`. **SKILLS_CARGADAS:** `documentation-skill`, `git-workflow-and-versioning`, `progreso`.

### Task 8: H3-04 — Drift de `.opencode/rules`

- **Verificación real:** ✅ CÓDIGO-REAL en lo esencial — la convención `<!-- Changed YYYY-MM-DD -->` existe (`README.md:88`) y ninguna regla la usa; drift medido: 8 citas de versión stale (`0.7.0`, `1.94.1`, `0.1.5`, `0.4.0`), `server-mcp.md:12` cita `src/metadata.rs` inexistente y `query_lisp` renombrada, `js-ecosystem.md:3` con paths viejos, `python-bindings.md:12` línea en blanco, índice con 13 filas vs 14 reglas en disco.
- **Medición:** `rg -n "0\.7\.0|1\.94\.1|0\.1\.5|0\.4\.0|query_lisp|metadata\.rs|vantadb-wasm/" .opencode/rules` → 8+ hits; `(Get-ChildItem .opencode/rules -Filter *.md).Count` → 15.
- **Gate Justificación:** el propio README define R1–R6 (validación R6 `:101-107`); `mcp-integration.md:3` solapa scope con `server-mcp.md:3` (viola R1) y falta del índice (R6.4).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `.opencode` es repo aparte: `git log` del padre vacío · 2. Gate H antes del commit · 3. borrar citas que aún sirven de contexto.
- **Pre-mortem:** copiar versiones nuevas y volver a derivar; tocar reglas ajenas al drift; romper scopes.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ (Gate H) · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | volver a derivar | derivar del código o quitar el número | review |
  | 🟡×🟠 | índice desincronizado | añadir `mcp-integration.md` al índice | cierre |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | corregir drift | pendiente | rg |
- **Notas:** gate del harness en `.opencode/.githooks/pre-commit` (DOC-04 + contrato). **SKILLS_CARGADAS:** `documentation-skill`, `writing-plans`, `ponytail-review`.

### Task 9: H3-03 — Rotación de memoria del harness

- **Verificación real:** ✅ CÓDIGO-REAL con matices — `ROTATION.md` y `rotate-memory.ps1` existen (umbral 50KB/200L); lessons 399→184 líneas verificado en `01cb6bb`; decisions hoy 220 entradas; **no se aplicó rotación desde 2026-12-07** (`archive/decisions-archive-2026-12-07.md`).
- **Medición:** `pwsh .opencode/task-system/memory/rotate-memory.ps1 -WhatIf` → archivaría 164 entradas de decisions y 357 de lessons, quedando 200L.
- **Gate Justificación:** `Rotate-MemoryFile` (`:25`) archiva a `archive/<base>-archive-YYYY-MM-DD.md`; no hay hook ni scheduler que lo invoque (solo el Backlog lo cita).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. working tree sucio en memoria (`M decisions.md`, `M lessons.md` sin commitear) · 2. dedup/obsolescencia es semántico, la rotación archiva por antigüedad · 3. `-WhatIf` imprime «ROTADO» sin mutar (`:59,:90`).
- **Pre-mortem:** rotar con cambios sin commitear; asumir dedup automático; plan archivado ya la marcó SKIP.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (criterio de retención) · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ (Gate H) · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | perder contexto | archivar, nunca borrar | rotación |
  | 🟡×🟠 | WhatIf engaña | corregir el reporte bajo ShouldProcess | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | rotar + fix WhatIf | pendiente | pwsh |
- **Notas:** `ROTATION.md:19` («decisions bajo umbral») ya es falso; conviene antes de H3-08 (Plan 2) aunque los plans ya están fijados. **SKILLS_CARGADAS:** `campaign-executor`, `progreso`, `writing-plans`.

### Task 10: MGR-15 — Promoción de lecciones a skills

- **Verificación real:** ✅ CÓDIGO-REAL parcial con refs refutadas — `SkillStore` (`src/skills.rs:72`), `SkillRecord` (`sdk/types.rs:644`), `DreamRun` (`dream/mod.rs:204`) existen; REFUTADO «Refs código: snapshots, export» (no están en el área: viven en `cli_handlers/snapshot.rs:8`, `export_md.rs:254`, `utils/backup.rs:39`).
- **Medición:** `rg -n "pub struct Skill" src/sdk/types.rs` → 6 structs; `rg -n "pub struct DreamRun" vanta-memory/src/core/dream/mod.rs` → 204.
- **Gate Justificación:** `BugFixPattern` + `record_bugfix`/`query_bugfix` ya es minería bug→fix con grafo causal (`skills.rs:41-54,486-595`); dream tiene dry-run + apply con quality gate (`dream/mod.rs:847,1143`); `reflection/mod.rs` escribe lecciones con provenance sin promoción ni poda (`vanta-memory.md:587-588`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. MGR-07 y MGR-08 siguen pendientes (deps no satisfechas), y MGR-08 depende de MGR-14 · 2. un pase por sesión acuña namespace sin lector ni poda → crecimiento `sesiones × pases` · 3. `src/skills.rs` compartido con MGR-07/MGR-23.
- **Pre-mortem:** promover lecciones sin retención; duplicar `query_bugfix`; IDs no deterministas.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (promoción, retención) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | namespace sin poda | política de retención de `reflection/` | review |
  | 🟡×🟠 | deps abiertas | coordinar con MGR-07/08 | wave |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | promoción + retención | pendiente | nextest |
- **Notas:** `record_bugfix` 110 líneas y `query_bugfix` 72 (V.4 🟡); residual en FIND-290 (`backlog-release-v0.10.0.md:59`). **SKILLS_CARGADAS:** `spec-driven-development`, `writing-plans`, `context-engineering`.

### Task 11: MGR-20 — Plan de adopción (3-5 design partners)

- **Verificación real:** ✅ CÓDIGO-REAL como tarea de planeación; REFUTADA como resultado medible desde el repo — la fila es docs-only (plan + Cierre MGR) pero su Medición («3–5 usuarios en producción con tracking y testimonios») depende de humanos externos y no existe tracking ni doc de casos (`rg` → solo la fila). `Propuesta §5`/`SDKs §3` son Notion-only. El plan archivado la declaraba bloqueada por la pausa de publicación/dominio/humanos (`2026-11-07-...md:2551`) aunque la fila declara Dep «—».
- **Medición:** `rg -n "testimonio|usuarios en producción" docs` → solo la fila; `rg -n "3-5 design partners" docs/dev/strategy` → manual §C11.
- **Gate Justificación:** el playbook ya está escrito en el manual `§C11` (`:444-460`), M6 (`:135`), L20 (`:179`) y plantilla de outreach (`:1023`); el patrón de cierre research+spec es MGR-24.
- **Gate Result:** ✅ DO (alcance: plan + Cierre MGR; la evidencia de usuarios la aporta el owner)
- **Top 3 riesgos:** 1. la Medición real no se satisface con docs · 2. `Backlog.md` compartido (FIND-792) · 3. Notion-only input.
- **Pre-mortem:** cerrar la fila como si hubiera usuarios; inventar testimonios; duplicar el manual.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (evidencia del owner) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ (plan entregable) · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | cerrar sin evidencia | dejar la Medición marcada owner-required | cierre |
  | 🟡×🟠 | duplicar manual | enlazar §C11, no copiar | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | plan + Cierre | pendiente | docs |
- **Notas:** 15 filas MGR hoy (la cabecera dice 18 y la línea de cierre 25). **SKILLS_CARGADAS:** `writing-plans`, `brainstorming`, `documentation-skill`, `humanizer`.

### Task 12: FIND-1065 — Tokens en `.env.tokens`

- **Verificación real:** ✅ CÓDIGO-REAL con el punto exacto refutado — `.env.tokens:2` ya no tiene token vivo (`DISCORD_BOT_TOKEN=` vacío + `# REDACTADO 2026-12-19`); la fila sigue «Pendiente» (desactualizada). Sobrevive la premisa general: 7 asignaciones con valor en claro (líneas 9, 13, 17, 18, 22, 23, 27: VERCEL, CRATES_IO, PYPI_GLOBAL, PYPI_USERNAME, TEST_PYPI_GLOBAL, USERNAME_TEST_PYPI, NPM). No se reproducen los valores.
- **Medición:** `(Get-Content .env.tokens | Where-Object { $_ -match '^[A-Za-z_][A-Za-z0-9_]*=\s*[^#\s]' }).Count` → 7.
- **Gate Justificación:** `.env.tokens` está git-ignored (`.gitignore:219`) y sin historial; el riesgo es disco/sesiones/backups, no el repo; `TOKEN-ROTATION.md` es el runbook (6 tokens, orden por blast radius).
- **Gate Result:** ✅ DO (alcance: verificar + redactar/actualizar la fila; la rotación es del owner)
- **Top 3 riesgos:** 1. tokens vivos en disco accesibles a agentes/sesiones · 2. rotación depende del owner en cada registry · 3. no hay scanners instalados (gitleaks/secretlint no en PATH).
- **Pre-mortem:** rotar sin accesso a registry; borrar el fichero con valores usados por scripts; imprimir valores.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (rotación del owner) · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ (fila actualizada + tokens no usados redactados) · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | fuga de tokens | redactar los no usados + runbook | owner |
  | 🟡×🟠 | romper scripts | comprobar consumidores antes | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | verificar + redactar | pendiente | shell |
- **Notas:** `TOKEN-ROTATION.md` prerrequisito de proceso; FIND-1171 (template con rutas viejas) independiente; `gitleaks` no instalado. **SKILLS_CARGADAS:** `security-and-hardening`, `vantadb`, `documentation-skill`, `progreso`.

### Task 13: H3-06 — Residuales del harness

- **Verificación real:** ✅ CÓDIGO-REAL mixta — `PLAN-ACCION-UNIFICADO.md:122` REFUTADA como ruta viva (borrado en `a92ff22f1`; el contenido vive en `REVIEW-UNIFICADO-2026-12-18.md`); doble listado de `/pipeline task` VERIFICADO en `vanta-engine.md:368-369` y `vanta-worker.md:453-454` (+ `vanta-arch.md:319-320`, que la fila no nombra); `verify-log.jsonl` untrack VERIFICADO (`.gitignore:210`, `.opencode/.gitignore:13`); «3 SKILL.md con `/build`» VERIFICADO en número pero viven en el catálogo global `~/.agents/skills/` (fuera del repo).
- **Medición:** `rg -n '^- \`/pipeline task\`' .opencode/agents/vanta-engine.md` → 2; `git ls-files .opencode/task-system/enforcement/verify-log.jsonl` → vacío.
- **Gate Justificación:** el gate `check-harness-contract.mjs` y el hook de `.opencode/.githooks` cubren `.opencode`; `/harness` (Gate H) antes del commit.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. las 3 SKILL.md están fuera del repo → requiere decisión del owner · 2. comparte gate con H3-04/H3-05 · 3. números congelados vecinos (AGENTS.md dice 7 skills y hay 8; `dora.md:177` dice verify-log vacío y tiene 372 líneas).
- **Pre-mortem:** editar `.opencode` sin Gate H; tocar el catálogo global sin permiso; duplicar entradas.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ (Gate H) · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | catálogo global | preguntar al owner | kickoff |
  | 🟡×🟠 | commit sin Gate H | `/harness` antes | pre-commit |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | limpiar duplicados | pendiente | rg |
- **Notas:** consumidores de verify-log: `dev-tools/dora.mjs:20`, `eval-metrics.mjs:16`, `northstar.mjs:18`. **SKILLS_CARGADAS:** `source-driven-development`, `documentation-skill`, `incremental-implementation`.

### Task 14: H3-07 — Migración nativa de config V2

- **Verificación real:** ✅ CÓDIGO-REAL en su núcleo con 1 sub-claim refutado — el mapa `permission:` V1 sigue en los 11 agentes y OpenCode v2.6.6 lo traduce a `permissions` array (verificado con `opencode debug agents`: `vanta-worker` expone `subagent | vanta-* | allow`, etc.); 15 commands file-based; `references` V2 definido en el schema pero sin uso; **`instructions` no es no-op a HEAD** (el schema v2.6.6 lo define funcional; nadie lo usa, pero el «no-op» era de la auditoría en v2.0.16).
- **Medición:** `opencode debug agents` → 11 ids `vanta-*`; `(Get-ChildItem .opencode/commands -Filter *.md).Count` → 15.
- **Gate Justificación:** la conclusión de la auditoría (`avance/meta.md:356-358`) es harness V2-ready con conversión nativa **opcional**; riesgo = perder comentarios TSYS11; forma nativa: `permissions` Ruleset.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `check-harness-contract.mjs` parsea el mapa V1 (`permissionOf():1958`, `subagentOf():1964`, `matrixViolations():1978-2012`): migrar rompe esos checks salvo actualizarlos en el mismo cambio (el self-test exige que el mismatch sea detectable) · 2. pérdida de comentarios · 3. `harness.md:13-16` dice 13 checks (hoy 16).
- **Pre-mortem:** migrar y romper el checker; perder comentarios; cambiar de formato sin test.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (migrar o no) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ (Gate H) · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | checker roto | actualizarlo en el mismo cambio | CI |
  | 🟡×🟠 | comentarios perdidos | diff revisado | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | decisión + migración | pendiente | check-harness |
- **Notas:** `AGENTS.md` ya tiene precedente de conteos duplicados divergentes (FIND-819); el mapa duplica la matriz de `task-system.md` sincronizada solo por el checker. **SKILLS_CARGADAS:** `writing-plans`, `documentation-skill`, `doubt-driven-development`.

---

## Notas del run

- **Criterio de selección:** mismo lote de 108; este plan cierra la serie con las 14 restantes. Excluidas con el criterio del usuario («bloqueadas y no-código»): `FIND-1174` (Notion/owner) y `DIST-18` (publicación con tokens del owner; decisión de publicar vanta-proxy 0.10.0 ya registrada en el Plan 1).
- **Reordenamiento por Paso 0:** `FIND-1173` antes de `FIND-1172`; `H3-06` antes de `H3-07` (mismos ficheros de agentes); `MGR-07`/`MGR-08` (planes previos) antes de `MGR-15`.
- **Premisas re-definidas:** `FIND-1065`, `FIND-207`, `H3-03`, `H3-06`, `H3-07`, `MEMG-22`, `MGR-15`, `MGR-18`.
- **Nota de coordinación:** H3-03 conviene antes de H3-08 (Plan 2) por la memoria compartida; los planes ya están fijados, el pipeline puede reordenar por dependencia si se ejecuta la serie completa.
- **Plan 6/6** de la serie `2026-12-21-batch-0N-*`.
