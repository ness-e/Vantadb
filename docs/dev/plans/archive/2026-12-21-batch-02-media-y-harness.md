---
title: "Plan de ejecución: Batch 2/6 — media prioridad, harness y gobernanza"
kind: plan
status: completed
description: "Segundo lote (17 tareas) del plan-batch de las pendientes del Backlog: harness H3-02/05/08, gobernanza MGR-07/08/09/11/14/17, memoria NOT-04/MEMG, docs EGO-08/EGO-10/FIND-1113/GOV-05/DIST-07/SCH-09/RES-16. Paso 0 verificado por subagente read-only por tarea."
---

# Plan de Ejecución: Batch 2/6 — media prioridad, harness y gobernanza

> **Campaign ID:** dc28dd6b-9618-47b4-9edd-ee2560baba0f
> **Inicio:** 2026-12-21
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** `docs/dev/Backlog.md` (113 pendientes) → lote del usuario en esta sesión
> **Regla del lote:** `todas se ejecutan` (sobre las seleccionadas) — **Fuente del lote:** `usuario`
> **Exclusiones del usuario (2026-12-21):** «excluir las bloqueadas y las que no sean de codigo» → fuera del batch: `NOT-06`, `MKT-19`, `FIND-334`, `FIND-654`, `OLD-01`, `FIND-272` (requiere VM limpia del owner), `FIND-333` (requiere tokens del owner y depende de FIND-1171/FIND-273).
> **Paso 0:** 17/17 verificadas por subagente read-only (tandas de 5, 2026-12-21).
> **Autonomous:** false
> **SDP:** `campaign_discover_skills_v2` no disponible en esta sesión → skills inferidas del catálogo por tarea y declaradas en `SKILLS_CARGADAS` de cada bloque.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 17 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬇️ downhill = 17 steps pendientes · ⬆️ uphill = 0 incógnitas abiertas

> **Premisas re-definidas por el Paso 0:** `MGR-09` (research-doc ya existe), `NOT-04` (la poda ya está implementada; falta spec + benchmark), `SCH-09` (ADR-0046 ya decidió no diseñar edges en SCH-01), `EGO-10` (path `vantadb/native/src/sdk/types.rs` no existe; el tipo es `Value`), `MGR-17` (líneas de la fila obsoletas), `MGR-08` (no existe `consolidate(ns)`; el dream opera L1, no L2→L3), `RES-16` («+20%» sin fuente: el blog dice NOT measured).

## Tasks

> **Nota de waves:** `docs/dev/Backlog.md` es artefacto de cierre serializado por el pipeline y no cuenta como conflicto de wave. Los conflictos se evalúan sobre ficheros de implementación.

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| H3-02 | 0 | `.opencode/task-system/prompts/spec-template.md`, `question-gates.md` | — | `node dev-tools/check-harness-contract.mjs --root .` + `git -C .opencode diff` | `docs/dev/tasks/H3-02.md` | 1d | 🟢 | 🟠 Media | 🟨 | ✅ COMPLETED |
| DIST-07 | 0 | `scripts/git-backup.ps1` | — | corrida a `$env:TEMP` + `git bundle verify` + destino interno → exit 1 | `docs/dev/tasks/DIST-07.md` | 2h | 🟢 | 🟡 P2 | 🟩 | ✅ COMPLETED |
| EGO-08 | 0 | `docs/dev/plans/` (baseline EGO) | contrato Ego↔VantaDB estabilizado | `(Get-ChildItem docs/dev/plans -Filter *.md).Count` + grep cruzado de IDs de la matriz en `Backlog.md` | `docs/dev/tasks/EGO-08.md` | 1d | 🟡 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1113 | 0 | `docs/dev/avance/activo/docs.md` (decisión-doc) | — | `graphify god-nodes --top 20` + `graphify cycles` + `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs && node scripts/docs/gen-index.mjs --check` | `docs/dev/tasks/FIND-1113.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| GOV-05 | 0 | `docs/dev/strategy/`, `docs/business/` | campaña docs-consolidation | `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; node scripts/docs/gen-index.mjs --check; pwsh scripts/validate-docs-coverage.ps1` | `docs/dev/tasks/GOV-05.md` | 1d | 🟡 | 🟠 Media | 🟩 | ✅ COMPLETED |
| MGR-17 | 0 | `src/graphrag/`, `docs/dev/research/mgr-17-graphrag-multihop.md` | MGR-01, MGR-05 (Plan 1) | `cargo nextest run --profile audit -p vantadb --test graphrag_test` + `cargo nextest run --profile audit -p vantadb --lib graphrag` | `docs/dev/tasks/MGR-17.md` | 5d | 🟠 | 🟠 Media | 🟨 | ✅ COMPLETED |
| H3-05 | 1 | `.opencode/task-system/prompts/*`, `commands/*` | H3-02 | `node dev-tools/check-harness-contract.mjs --root .` + `rg -n -e campaign_diagnose_pipeline -e workflows .opencode/task-system/mcp/campaign-server.mjs` | `docs/dev/tasks/H3-05.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| H3-08 | 1 | `dev-tools/check-closure.ps1`, `dev-tools/readiness.ps1`, `.opencode/task-system/config/state-tools.mjs` | H3-02 | `pwsh dev-tools/check-closure.ps1 -SelfTest` + `pwsh dev-tools/check-closure.ps1 -Diff` + `node dev-tools/check-harness-contract.mjs --root .` | `docs/dev/tasks/H3-08.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| NOT-04 | 1 | `vanta-memory/src/core/conversation/l0_recorder.rs`, `docs/dev/research/not-04-pruning.md` | FIND-745 (cerrada) | `cargo nextest run -p vanta-memory -E 'test(trivial_noise)'` + benchmark retención/calidad L0→L1 | `docs/dev/tasks/NOT-04.md` | 2d | 🟡 | 🟡 P2 | 🟥 | ✅ COMPLETED |
| MGR-07 | 1 | `src/skills.rs`, `docs/dev/research/mgr-07-skill-curation.md` | MGR-01 (Plan 1) | `cargo nextest run --profile audit -p vanta-memory --test skill_extract` + `-p vantadb --test skills_smoke` | `docs/dev/tasks/MGR-07.md` | 3d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| MGR-09 | 1 | `docs/dev/research/MGR-09-retention-policy.md`, `src/sdk/api/memory.rs` | MGR-01 (Plan 1) | `pwsh scripts/validate-docs-coverage.ps1` + `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs` | `docs/dev/tasks/MGR-09.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| MGR-11 | 1 | `src/sdk/search/fusion.rs`, `src/sdk/search/page.rs`, `docs/dev/research/mgr-11-temporal-ranking.md` | MGR-01, N-09 (fórmula canónica) | `cargo nextest run --profile audit -p vantadb -E 'test(search)'` + `cargo nextest run --profile audit -p vanta-memory` + `cargo bench -p vantadb --bench hybrid_queries` | `docs/dev/tasks/MGR-11.md` | 3d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| MGR-14 | 2 | `vanta-memory/src/context_engine/`, `docs/dev/research/mgr-14-summary-versioning.md` | MGR-01 (Plan 1) | `cargo nextest run --profile audit -p vanta-memory --test context_engine --test dreaming` | `docs/dev/tasks/MGR-14.md` | 3d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| SCH-09 | 2 | `src/node/edge.rs`, `src/graph.rs` | ADR-0046 (hecho) | `cargo nextest run -p vantadb -E 'test(edge) or test(graph) or test(temporal)'` | `docs/dev/tasks/SCH-09.md` | 3d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| RES-16 | 2 | `src/graphrag/`, `tests/graphrag_test.rs` | MGR-17 | `cargo nextest run --profile audit -p vantadb --test graphrag_test` + `cargo run --release --example graphrag_bench -- 3000 100` | `docs/dev/tasks/RES-16.md` | 1d | 🟢 | 🟠 Media | 🟨 | ✅ COMPLETED |
| EGO-10 | 2 | `src/sdk/types.rs`, `vantadb/native/index.d.ts` | EGO-05 (cerrada) | `cargo nextest run --profile audit -p vantadb --test sdk_serialization` + `-E 'test(value_)'` + `cd vantadb/native && npx vitest run tests/api.test.ts` | `docs/dev/tasks/EGO-10.md` | 3d | 🟡 | 🟠 Media | 🟥 | ✅ COMPLETED |
| MGR-08 | 3 | `vanta-memory/src/core/dream/mod.rs`, `docs/dev/research/mgr-08-consolidation.md` | MGR-01 (Plan 1), MGR-14 | `cargo nextest run --profile audit -p vanta-memory --test dreaming` + `-p vantadb-mcp --test dream_tests` | `docs/dev/tasks/MGR-08.md` | 3d | 🟡 | 🟠 Media | 🟥 | ✅ COMPLETED |

### Task 1: H3-02 — Spec referenciada (ref + delta), no copiada

- **Verificación real:** ✅ CÓDIGO-REAL parcial — no existe `## Spec` en ningún plan file (0 hits); `spec-template.md:49-50` manda pegar la spec (copia), lo contrario de `ref + delta`; `question-gates.md:56-75` define el `## Spec` válido; el gate mecánico no la chequea.
- **Medición:** `Select-String -Path "docs\dev\plans\*.md" -Pattern "^## Spec"` → 0 matches.
- **Gate Justificación:** hay 3 definiciones divergentes del gate de spec (SSOT violado) y auto-skip con 0 decisiones solo existe en `commands/spec.md:40`.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. romper los markers H-02/H-07 al editar cerca de ellos (`check-harness-contract.mjs:1357-1383`) · 2. dos flujos de spec divergentes (`/spec` vs Gate P) · 3. `task.md` es un stub de 7 líneas que redirige a `pipeline-full.md`.
- **Pre-mortem:** editar el stub en vez del real; dejar la copia en un sitio y `ref+delta` en otro; sin gate, deriva.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 0 (cerrada: commit `a66eb80`, review P2-01 ✅).
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | markers roto | correr el contrato tras cada edición | pre-commit |
  | 🟡×🟠 | SSOT duplicado | declarar `question-gates.md` como dueño | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | unificar definiciones | ✅ SSOT en question-gates (ref+delta+auto-skip) | check-harness |
- **Notas:** H3-01 cerrada (`backlog-history.md:324`); comparte ficheros con H3-05/H3-08. **SKILLS_CARGADAS:** `spec-driven-development`, `writing-plans`, `campaign-executor`.

### Task 2: DIST-07 — Backup a unidad externa

- **Verificación real:** ✅ CÓDIGO-REAL — el script ya soporta `-Dest` (`git-backup.ps1:22`) y advierte same-volume (`:64-66`), pero el default sigue en `$HOME\VantaDB-Backups` (C:, `:14,27`). El roadmap citado (`master-roadmap.md:1457`) fue borrado en `4e831d3e1` → puntero stale.
- **Medición:** `rg -n 'VantaDB-Backups' scripts/git-backup.ps1` → `:14,27`.
- **Gate Justificación:** gap residual = fijar destino externo/sincronizado como política; no hay test propio del script (los Pester de `dev-tools/tests/` no lo cubren).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. escribir el backup en el mismo volumen (falso seguro) · 2. no validar el bundle · 3. romper el default de otros scripts que lo llaman.
- **Pre-mortem:** política que apunta a una ruta que no existe; bundle corrupto aceptado; silencio si el destino es C:.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟡×🔴 | backup en el mismo volumen | `git bundle verify` + exit 1 si destino interno | corrida de test |
  | 🟢×🟡 | ruta inexistente | crear/validar destino antes | corrida |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | fix default + test mínimo | pendiente | pwsh |
- **Notas:** Pester existe en `dev-tools/tests/git-commit-isolated.tests.ps1` (case-sensitive: `.tests.ps1`). **SKILLS_CARGADAS:** `git-workflow-and-versioning`, `test-driven-development`.

### Task 3: EGO-08 — Baseline de plan EGO

- **Verificación real:** ✅ CÓDIGO-REAL — no existe baseline EGO en `docs/dev/plans/`; las mediciones git siguen ciertas (`4b8f72cd:docs/dev/plans/` → 0 entradas; `docs/` → 9). La cifra «3 planes hoy» está caduca: son 5.
- **Medición:** `(Get-ChildItem docs/dev/plans -Filter *.md).Count` → 5; `git ls-tree --name-only 4b8f72cd -- docs/dev/plans/` → 0 líneas.
- **Gate Justificación:** el análisis origen (§24/§27) vive en el repo Ego (dependencia externa); el baseline ordena filas EGO/MEMG/FIND.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `Backlog.md` es fichero caliente (conflicto) · 2. mezclar el contrato de 0.8.0 con develop · 3. matriz con IDs que no existen en el Backlog.
- **Pre-mortem:** baseline antes de estabilizar el contrato; plan que duplica filas; IDs fantasma.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (contrato estabilizado) · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | conflicto en Backlog | fila como cierre serial | commit |
  | 🟡×🟠 | IDs fantasma | grep cruzado obligatorio | cierre |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | escribir baseline | pendiente | docs |
- **Notas:** template de plan: `2026-12-21-batch-01-prioridad-alta.md`; task file de referencia `complete/EGO-15.md`. **SKILLS_CARGADAS:** `documentation-skill`, `writing-plans`, `source-driven-development`.

### Task 4: FIND-1113 — Decisión sobre adopción del grafo UA

- **Verificación real:** ✅ CÓDIGO-REAL con cifras mixtas — task file existe (`docs/dev/tasks/FIND-1113.md`, commit `08784536d`); exactas: UA 11.865 nodos/17.842 aristas/9 capas, Graphify 28.071/72.205/911 comunidades, aislados 1.983 de 3.978, `tested_by=80`. Refutadas: `memory.rs` 6873 líneas (fila: 7285), `tools.rs` 6305 (fila: 6616), «33 archivos >2.000» (hoy 54 con otro filtro).
- **Medición:** `graphify god-nodes --top 20`; `graphify cycles`; `git show 1ff9b8ad:src/sdk/api/memory.rs | Measure-Object -Line` → 6873.
- **Gate Justificación:** grafo UA adoptado sin gate de publicación; `docs/.obsidian/` no está ignorado y contamina el corpus.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. decidir sobre cifras congeladas a `1ff9b8ad` · 2. `FIND-1159` depende de esta · 3. task file sin `status` en frontmatter.
- **Pre-mortem:** adoptar Graphify/UA sin excluir `.obsidian`; cifras sin filtro declarado; decisión sin documento en avance.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (qué grafo, con qué gate) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | corpus contaminado | `.understandignore` excluye `.obsidian` | decisión |
  | 🟡×🟠 | cifras stale | re-medir antes de decidir | kickoff |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | re-medir y decidir | pendiente | graphify |
- **Notas:** CLI instalado tiene `god-nodes` y `cycles`; análisis en `graphify-out/.graphify_analysis.json`. **SKILLS_CARGADAS:** `documentation-skill`, `brainstorming`, `doubt-driven-development`, `understand`.

### Task 5: GOV-05 — Split estratégico del manual (F2)

- **Verificación real:** ✅ CÓDIGO-REAL — el manual existe (164 241 B) con Anexo VI técnico; `docs/business/` no existe hoy (11 ficheros borrados en `167a8d4c3`); F2 solo consta resumida (`2026-09-02-alta-prioridad-paralelo.md:1195-1202`) y el informe de auditoría no está en el repo.
- **Medición:** `(Get-Item docs/dev/strategy/VantaDB_Manual_Estrategico_Unificado.md).Length` → 164241; `git ls-tree -r 167a8d4c3^ -- docs/business/` → 11 ficheros.
- **Gate Justificación:** monolito negocio+técnico con cita a un research inexistente; el Anexo VI es estado técnico que debería salir.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. recrear `docs/business/` sin regenerar `docs/index.md` · 2. perder matices históricos · 3. chocar con la campaña docs-consolidation.
- **Pre-mortem:** split que reescribe el análisis histórico; banner de deprecación que contradice frontmatter; índice roto.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (qué queda en strategy) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | índice desincronizado | `gen-index.mjs --write` | cierre |
  | 🟡×🟠 | pérdida de matices | archivar sin reescribir | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | split + banner | pendiente | docs |
- **Notas:** convención de banner: `ADR-0000-adoptamos-adrs.md:171-180`; archivo: `ROADMAP-2026-07-archive.md`. **SKILLS_CARGADAS:** `documentation-skill`, `documentation-and-adrs`, `spec-driven-development`.

### Task 6: MGR-17 — Evaluación multi-hop de GraphRAG + capa causal-LLM

- **Verificación real:** ✅ CÓDIGO-REAL — la query existe (`pipeline.rs:120`, `builder.rs:364`); las líneas de la fila están obsoletas (`pipeline.rs:55` es una línea en blanco); el residual (evaluación multi-hop + capa causal) sigue abierto; no hay task file.
- **Medición:** `rg -n "pub fn search" src/graphrag/pipeline.rs` → 120; `rg -n "pub fn graphrag_search" src/sdk/builder.rs` → 364; `rg -c "personaliz" src/graphrag` → 0.
- **Gate Justificación:** pipeline seed→expand→retrieve→context ya existe; falta evaluación y capa causal; `api-contract.md:13` dice que ningún binding expone GraphRAG, pero Py/Node/WASM ya lo hacen (drift).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. la capa causal toca `src/llm.rs` (gated `remote-inference`/`embed-local`) · 2. no hay harness de evaluación multi-hop propio · 3. `GraphRagResult` es contrato de paridad en 4 bindings.
- **Pre-mortem:** spec sin evaluación; pesos mágicos `0.6/0.3/0.1` sin justificar; romper paridad.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (métrica multi-hop, causal) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | paridad 4 bindings | tests de contrato | CI |
  | 🟡×🔴 | LLM gated | declarar feature flag | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | medir y escribir spec | pendiente | bench |
- **Notas:** `tests/graphrag_test.rs` 12 tests; bench `benchmarks/graphrag_bench.rs`; wiki reutilizable `vantadb-mcp/src/wiki.rs:120,253`. **SKILLS_CARGADAS:** `brainstorming`, `writing-plans`, `spec-driven-development`, `documentation-and-adrs`.

### Task 7: H3-05 — Workflows JSON legacy en campaign-server

- **Verificación real:** ✅ CÓDIGO-REAL con cita podrida — `campaign_diagnose_pipeline` está en `campaign-server.mjs:1974` (fila: `:1838`); existen 5 refs de validate/run/get; el server ya marca `workflows/*.json` como legacy (`:1914,:1994`; canónico `C0-unified.mjs:91`).
- **Medición:** `rg -n "campaign_diagnose_pipeline" .opencode/task-system/mcp/campaign-server.mjs` → 1 hit en `:1974`.
- **Gate Justificación:** doble fuente workflow JSON vs `TYPE_PROFILES`; los prompts citan conteos stale (6 skills vs 8 reales).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. borrar workflows sin tocar `loadWorkflow` (`:1828`) · 2. debilitar gates obligatorios (`campaign_validate_scope/output`) · 3. `.opencode` es repo aparte (Gate H).
- **Pre-mortem:** deprecación que rompe dispatch; conteos hardcodeados que vuelven a derivar; doble fuente.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (qué workflows quedan) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | romper dispatch | migración aditiva con flag `unified` | tests MCP |
  | 🟡×🟠 | conteos stale | eliminar números hardcodeados | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | deprecación aditiva | pendiente | node --test |
- **Notas:** tests MCP: `node --test .opencode/task-system/mcp/*.test.mjs` (5 archivos, 60/60 en `operaciones.md:2420`); gate `--self-test` 89/89. **SKILLS_CARGADAS:** `campaign-executor`, `plan-batch`, `writing-plans`, `documentation-skill`.

### Task 8: H3-08 — Comando único de cierre

- **Verificación real:** ✅ CÓDIGO-REAL — el comando único no existe: `pipeline-full.md:145-208` es una secuencia en prosa (verify, review, commit, learnings, state, progreso); `readiness.ps1:249-284` solo encadena gates baratos.
- **Medición:** `rg -n "function validateReviewAccept" .opencode/task-system/config/state-tools.mjs` → `:124`; `git ls-files dev-tools/check-closure.ps1` → tracked.
- **Gate Justificación:** cinco pasos manuales en prosa = cierre no reproducible; `readiness.ps1` es el punto de composición natural.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. la regla (b) de `check-closure.ps1` corre siempre y da rojo cruzado por el Backlog compartido (FIND-792) · 2. depende de HARD-07 · 3. retrospectiva sin dueño claro (`pipeline-run.md:293`).
- **Pre-mortem:** comando que corre de más y bloquea; comando parcial que da falsa seguridad; romper `-Diff` en pre-push.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (qué pasos entran) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | falso rojo cruzado | `-Paths` acotado (FIND-792) | primer run |
  | 🟡×🟠 | cierre incompleto | checklist contra `pipeline-full.md` | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | componer en readiness.ps1 | pendiente | pwsh |
- **Notas:** `check-closure.ps1` 463 líneas con `-SelfTest` (`:189-303`); `$ErrorActionPreference="Continue"` (`:70`) traga errores. **SKILLS_CARGADAS:** `writing-plans`, `test-driven-development`, `doubt-driven-development`, `campaign-executor`.

### Task 9: NOT-04 — Poda dinámica por entropía: spec + benchmark

- **Verificación real:** ✅ CÓDIGO-REAL con estado refutado — la poda ya existe y está cableada: `calculate_entropy`/`has_entities`/`is_trivial_noise` (`l0_recorder.rs:180-272`), aplicada al capturar (`:403`) y filtrando L0→L1 (`:538-544`). Lo que falta es spec de poda + benchmark retención/calidad.
- **Medición:** `rg -n "2\.5|< 15" vanta-memory/src/core/conversation/l0_recorder.rs` → umbrales mágicos; `rg -c "trivial|entropy" vanta-memory/tests` → 0 tests de integración.
- **Gate Justificación:** sin benchmark el claim de calidad no está medido (Reglas 9/11); y hay bug real: `trimmed.len()` es bytes, no chars (`:234,271`) → el texto CJK/acentuado nunca se poda.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. podar contenido útil sin métrica · 2. dos puertas de ruido solapadas (`should_extract_l1`) · 3. umbrales sin calibrar.
- **Pre-mortem:** benchmark que solo mide retención; spec que ignora el bug de bytes; romper FIND-745 (consolidación depende de la semántica).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (métrica de calidad, umbral) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | podar útil | benchmark retención+calidad | bench |
  | 🟡×🔴 | romper consolidación | test e2e L0→L3 (`l0_l3_cycle_e2e.rs`) | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | benchmark + fix chars | pendiente | nextest |
- **Notas:** `is_trivial_noise` ~41 líneas con 25 fillers hardcodeados (V.4 🟡); unit test en `l0_recorder.rs:733-750`; TEC-18 es el e2e relacionado. **SKILLS_CARGADAS:** `brainstorming`, `writing-plans`, `test-driven-development`, `documentation-skill`.

### Task 10: MGR-07 — Curación de skills (spec + slice)

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — `SkillStore` existe (`src/skills.rs:72`), extractor y sink existen; la spec histórica se borró del árbol (`HEAD:...` → exit 128, `29d1eefbe^:` → exit 0); `use_skill` y `extract_skills` público → 0 hits.
- **Medición:** `git cat-file -e 29d1eefbe^:docs/dev/research/<spec>; echo $?` → 0; contra HEAD → 128.
- **Gate Justificación:** dos modelos paralelos (entidades core vs JSON `skills_extract/_versions`), `StoredSkill` duplica `SkillRecord`, y la única defensa anti-drift es el prompt `existing_skills`.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. duplicar DTO entre capas · 2. curación sin competición ni métrica · 3. `src/skills.rs` compartido con MGR-15/MGR-23.
- **Pre-mortem:** spec que reimplementa el sink; romper idempotencia (`skill_extract.rs:179`); funciones ya gigantes que crecen.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (modelo único, curación) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | dos modelos | ADR de unificación antes del slice | review |
  | 🟡×🔴 | drift de skills | test de idempotencia | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | spec + slice | pendiente | nextest |
- **Notas:** `vanta-memory/tests/skill_extract.rs` 10 tests; tool MCP `skill_extract` (`vantadb-mcp/src/skills.rs:881`); V.4: `list`, `create`, `commit_new_head` >20 líneas. **SKILLS_CARGADAS:** `brainstorming`, `spec-driven-development`, `writing-plans`, `documentation-and-adrs`.

### Task 11: MGR-09 — Vigencia auditable (audit_vigency)

- **Verificación real:** ✅ CÓDIGO-REAL parcial con research ya hecho — `docs/dev/research/MGR-09-retention-policy.md` existe (2026-12-06, origen FIND-279 cerrado); `audit_vigency` → 0 hits; falta task file y Cierre MGR.
- **Medición:** `rg -n "audit_vigency" src vanta-memory` → 0; `expires_at_ms` (`record.rs:473`), `purge_expired` (`memory.rs:3941`) existen.
- **Gate Justificación:** piezas listas: `DecayPolicy` por `MemoryType` (`lifecycle.rs:146-164`), TTL de namespace (`config.rs:1104`), sweep (`bootstrap.rs:452-462`), stats (`record.rs:712-729`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. solape con MGR-11 (decay en ranking) y MGR-08 (consolidación) · 2. borrar por tipo choca con linaje (`superseded_by` → fantasma) · 3. cuarentena sticky (ADR-046 §D5).
- **Pre-mortem:** spec duplicada con MGR-11; purga que rompe linaje; política que ignora el TTL del operador.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (partición con MGR-11) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | solape MGR-11 | tabla de ownership | kickoff |
  | 🟡×🔴 | linaje roto | test de fantasma tras purge | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | audit_vigency + Cierre | pendiente | nextest |
- **Notas:** harness `memory.rs:5296,5366,5570,5790`, `tests/quarantine_containment.rs:756,798`, `src/server/ttl_tests.rs`. **SKILLS_CARGADAS:** `spec-driven-development`, `documentation-and-adrs`, `source-driven-development`.

### Task 12: MGR-11 — Decay temporal en el ranking

- **Verificación real:** ✅ CÓDIGO-REAL con referencia incompleta — `fusion.rs` existe y rankea (`sort_hits` `:521`) pero no tiene señal temporal; el tiempo es post-filtro en `page.rs:469-475`; el decay por tipo vive en `vanta-memory/src/core/record/lifecycle.rs:142-164` y `scoring.rs:92-132`.
- **Medición:** `rg -n "is_valid_at" src/sdk/search` → solo `page.rs:471`; `rg -n "beta" src/sdk/search` → 0.
- **Gate Justificación:** ADR-0028 rechazó decaimiento automático en core → la spec debe declararlo; N-09 (fórmula canónica) y N-08 siguen abiertos.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. reabrir ADR-0028 sin declararlo · 2. romper paginación (re-fetch, `page.rs:413-441`) · 3. solape con MGR-09/SCH-04.
- **Pre-mortem:** fórmula sin canónica; pesos mágicos; cambio de ranking sin re-correr pins del bench.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (fórmula, scope del filtro) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | paginación rota | tests temporales `search/tests.rs:2621+` | CI |
  | 🟡×🔴 | decisión ADR-0028 | declarar en la spec | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | spec + slice | pendiente | nextest |
- **Notas:** callers de fusión `hybrid.rs:49-56`, `debug_ops.rs:222-351`, `planner.rs:539-545`; `benches/hybrid_queries.rs` escribe `hybrid_recall.json`. **SKILLS_CARGADAS:** `brainstorming`, `spec-driven-development`, `writing-plans`, `web-research`.

### Task 13: MGR-14 — Versionado de resúmenes del context engine

- **Verificación real:** ✅ CÓDIGO-REAL parcial — el guard `summary>original` existe (`engine.rs:403-413`, test `:679-687`); el versionado de resúmenes **no** existe (grep sin campo de versión); el quality gate de sueños existe (`dream/mod.rs:948-989`).
- **Medición:** `rg -n "summary.*version|version.*summary" vanta-memory/src` → 0 campos de versión.
- **Gate Justificación:** los stubs son irreversibles salvo spill (`engine.rs:65-96`) y la deriva acumulativa no está cubierta por ningún test; el guard solo mide longitud, no fidelidad.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. deriva acumulativa no medida · 2. solape con MGR-08 (dream) · 3. `MGR-01` pendiente.
- **Pre-mortem:** versión que no se usa al recomprimir; romper spill; duplicar `millis_to_iso8601`.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (modelo de versión) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | deriva sin métrica | test de fidelidad por versión | CI |
  | 🟡×🟠 | spill roto | tests existentes `context_engine.rs` | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | spec + versión mínima | pendiente | nextest |
- **Notas:** `compressor.rs` re-exportado en `context_engine/mod.rs:22`; rama `System` duplicada (`compressor.rs:103-117`); MGR-08 depende de MGR-14. **SKILLS_CARGADAS:** `spec-driven-development`, `writing-plans`, `context-engineering`.

### Task 14: SCH-09 — Propiedades y ventana temporal en edges

- **Verificación real:** ✅ CÓDIGO-REAL con parte refutada — `Edge` tiene 5 campos (`edge.rs:9-23`), 0 hits de `properties|valid_at|invalid_at`; el «OS» está refutado: ADR-0046 §D1c delegó a envelope v2 o FIND, nunca v3 (`ADR-0046:86-96`), y SCH-01/SCH-03 ya cerraron.
- **Medición:** `rg -n "pub struct Edge" src/node/edge.rs` → `:9`; `rg -n "properties|valid_at|invalid_at" src/node/edge.rs src/graph.rs` → 0.
- **Gate Justificación:** deserializer manual fija la forma de 5 campos (`edge.rs:98-102`): cada campo nuevo exige lockstep; el par directo+reverse duplica datos (`graph.rs:518-530`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. segundo breaking (prohibido por ADR-0046) · 2. ventana no copiada a reverse · 3. ampliar el lock de `graph_edge_concurrency.rs`.
- **Pre-mortem:** v3 accidental; deserializer desincronizado; colisión semántica de `in_time_range` (`graph.rs:49`) con la ventana de validez.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 (Gate D resuelto por el owner 2026-12-22: opción A, versionar el contenedor) · ⬇️ 0.
- **DoD multi-nivel:** Task ✅ (contrato 184/184, suite 3558 passed, rustdoc gate ✅) · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟡×🔴 | breaking de wire | body de Edge congelado + trailer EdgeExt v2 al final de NodeMetadata/UnifiedNode + tests de payload legacy anidado | CI |
  | 🟠×🟠 | reverse desincronizado | `Edge::mirror` estructural + tests de ambos casos de `ensure_edge` | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | campos + deserializer | ❌ review r1: Critical on-disk (edge anidado no decodifica) | vanta-review | · 2 | contenedor versionado v2 (decisión owner A) | ✅ contrato 183/183 → 184/184 | nextest | · 3 | fixes review r2 (rustdoc, legacy test real, required schema) | ✅ APPROVE | vanta-review |
- **Notas:** test legacy `edge.rs`, `tests/core/temporal_edges.rs`; precedente Zep `src/sdk/importers/zep.rs:219-233`; fixture viejo real `tests/compat_v090.rs` (v0.9.0, sin aristas) 9/9. **SKILLS_CARGADAS:** `deprecation-and-migration`, `api-and-interface-design`, `test-driven-development`, `incremental-implementation`.

### Task 15: RES-16 — Personalización query-aware del GraphRAG

- **Verificación real:** ✅ CÓDIGO-REAL parcial con cifra refutada — `rg 'personaliz|query-aware|hippo|pagerank.*seed' src/` → 0; PageRank solo analítico (`src/gds.rs:38-138`, teleport uniforme); GraphRAG rankea `0.6·seed+0.3·hop+0.1·degree` (`retrieve.rs:83`). «+20%» **sin fuente**: `graphrag-benchmark.md:25,128` dice «+15-20%: NOT measured».
- **Medición:** `cargo run --release --example graphrag_bench -- 3000 100` → recall 0.2500/0.3025/0.3025/0.3025 (hops 0-3), reach 0.2500/0.5050/0.7550/0.7550 (2026-12-20).
- **Gate Justificación:** PageRank existe pero con teleport uniforme y `contains` O(n²) (`gds.rs:56,157`) → no reusarlo tal cual sobre el subgrafo; Regla 9: medir antes/después.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. claim de mejora sin medir · 2. romper paridad de `GraphRagResult` (4 bindings) · 3. pins del bench desactualizados.
- **Pre-mortem:** personalización sin benchmark; O(n²) escondido; cambiar ranking sin re-correr pins.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (señal query-aware) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | sin mejora medible | bench antes/después obligatorio | bench |
  | 🟡×🔴 | paridad rota | tests de contrato | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | medir baseline + slice | pendiente | bench |
- **Notas:** `expand_nodes_capped` 6 args (`expand.rs:37-44`, V.4 🟡); `GraphRagPipeline` con 8 campos `pub` (`pipeline.rs:7-24`). **SKILLS_CARGADAS:** `brainstorming`, `writing-plans`, `ponytail`, `campaign-executor`.

### Task 16: EGO-10 — `Value` con Map/Array anidados

- **Verificación real:** ✅ CÓDIGO-REAL con correcciones — `Value` tiene 11 variantes (`src/sdk/types.rs:124`), sin `Map`/`Array` recursivo; el path `vantadb/native/src/sdk/types.rs` **no existe**; el fallo subyacente es real: `visit_map` rechaza tags desconocidos (`types.rs:345-362`) y los arrays de mapas caen en «mixed-type arrays» (`:316-320`).
- **Medición:** `sed -n '124,153p' src/sdk/types.rs | rg -c '^    [A-Z]'` → 11; `rg -l "Value::Null|Value::ListString" src providers vantadb-python vantadb-mcp | Measure-Object` → 47 ficheros.
- **Gate Justificación:** metadata es `BTreeMap<String, Value>` (`record.rs:287`, `types.rs:507,510`); el índice postcard direcciona variantes por posición → variantes nuevas solo al final.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `#[derive(PartialOrd)]` (`:123`) se rompe con `HashMap` · 2. el `10` mágico repetido (`:441,:465,:471,:478`) · 3. `to_index_values` tiene catch-all que indexaría el mapa como escalar (`:501`).
- **Pre-mortem:** variante insertada en medio → wire roto; `estimated_bytes` no exhaustivo; `#[non_exhaustive]` ausente (api-contract.md:42).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 0 (cerrada: commit `5d59f1198`, review P2-01 APPROVE).
- **DoD multi-nivel:** Task ✅ (sdk_serialization 30/30 · test(value_) 99/99 · vitest 34/34 · suite workspace 5703/5703) · Commit ✅ `5d59f1198` · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟡×🔴 | wire roto | variante al final + postcard test | CI |
  | 🟠×🟠 | 47 consumidores | blast radius declarado en el task file | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | variante + conversiones + FieldValue | ✅ 30/30 · 99/99 · 34/34 · workspace 5703/5703 | nextest/vitest | · 2 | review P2-01 r1 | ❌ 2 required (repr `-0.0` con Debug; `TS_SDK.md` afirmaba Map/Array en el wrapper) | vanta-review | · 3 | fixes + re-review | ✅ APPROVE | vanta-review |
- **Notas:** patrón EGO-05 (`types.rs:374-385`: tolerancia solo human-readable); mirror TS `vantadb/native/{dts-header,index}.d.ts` (naming obsoleto corregido). Gap declarado: `vantadb/ts` aún no tipa Map/Array (fila a asignar). **SKILLS_CARGADAS:** `test-driven-development`, `writing-plans`, `spec-driven-development`, `code-review-and-quality` + `incremental-implementation`, `source-driven-development`, `doubt-driven-development`, `systematic-debugging` (SDP v3).

### Task 17: MGR-08 — Consolidación automática y grafo de reemplazo

- **Verificación real:** ✅ CÓDIGO-REAL parcial con parte refutada — existen `consolidate_session` (`dream/mod.rs:1309`, cableado `pipeline_worker.rs:637,945`), auto-promoción TEC-18 (`:1435-1447`), quality gate (`:948-989`), `supersede` (`memory.rs:3466-3524`) y arista MEMG-03 (`memory.rs:3563-3569`). **Refutado:** no existe `consolidate(ns)` público y el dream opera L1, no L2→L3 (L2=escenas, L3=persona: `pipeline_worker.rs:101,730`).
- **Medición:** `rg "pub fn consolidate\(" vanta-memory/src src` → exit 1; `rg -c "" vanta-memory/src/core/dream/mod.rs` → 2061 líneas.
- **Gate Justificación:** la premisa «L2→L3» hay que re-definirla contra lo que el dream hace hoy (L1) antes de diseñar.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. apply no transaccional (`:1134-1136`) · 2. `avg_confidence` es media de `priority/100`, no confianza (`:1438-1443`) · 3. `dream/mod.rs` 2061 líneas compartido con MGR-14/15/09.
- **Pre-mortem:** consolidar L2→L3 a mano cuando el dream es L1; romper supersede idempotente; sin test de rollback.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 (L2→L3 redefinida; transaccionalidad documentada) · ⬇️ 0.
- **DoD multi-nivel:** Task ✅ (spec + slice + contrato 20/20 + 12/12) · Commit ✅ (local con ID) · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | apply parcial | rollback/plan de recuperación | review |
  | 🟡×🟠 | confianza falsa | renombrar `avg_confidence` | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | re-definir alcance + spec | ✅ premisa L2→L3 refutada; no se construye `consolidate(ns)` | research | · 2 | slice gate TEC-18 + pins | ✅ dreaming 20/20 · dream_tests 12/12 · lib 507/507 | nextest | · 3 | review P2-01 | ✅ APPROVE (4 Low + 1 Nit; accionables cerrados) | vanta-review |
- **Notas:** `vantaMemory/tests/dreaming.rs` 18 tests, unit 25, `vantadb-mcp/tests/dream_tests.rs` 12; MGR-09 ya fijó retention de runs (`:648-650`). **SKILLS_CARGADAS:** `writing-plans`, `spec-driven-development`, `documentation-and-adrs`, `source-driven-development`.

---

## Notas del run

- **Criterio de selección:** mismo lote de 108 que el Plan 1; este plan toma las 17 siguientes por prioridad tras mover `FIND-1114` al Plan 1 y subir `MGR-17` antes de `RES-16`. Fuera del batch por respuesta del usuario («excluir las bloqueadas y las que no sean de codigo»): `FIND-272` (VM limpia del owner) y `FIND-333` (tokens del owner + depende de FIND-1171/FIND-273).
- **Reordenamiento por Paso 0:** `MGR-17` antes de `RES-16`; `MGR-14` antes de `MGR-08`; `H3-02` antes de `H3-05/H3-08` (mismo `pipeline-full.md`).
- **Premisas re-definidas:** `MGR-09`, `NOT-04`, `SCH-09`, `EGO-10`, `MGR-17`, `MGR-08`, `RES-16` (ver Resumen).
- **plan-adjust:** `FIND-1116` (Plan 1) se cierra con evidencia; `PROXY-01` skip por decisión owner de publicar en 0.10.0.
- **Plan 2/6** de la serie `2026-12-21-batch-0N-*`.

~~~text
=== RECITATION H3-02 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: H3-02 — Spec referenciada (ref + delta), no copiada; SSOT del gate de spec en question-gates.md
Estado: completed
Última acción: SSOT consolidado: question-gates.md dueño único (ref+delta, auto-skip, N/A inválido), spec-template/pipeline-full/commands-spec como punteros; review P2-01 vanta-review 2 rondas → approve; commit .opencode a66eb80
Resultado: OK
Próxima acción: ninguna — tarea cerrada; H3-05/H3-08 dependen de esta
Contrato: verificacion: node dev-tools/check-harness-contract.mjs --root . → mismos 3 rojos ajenos, 0 nuevos; pwsh dev-tools/check-closure.ps1 -Diff → CLOSURE OK; git -C .opencode log -1 → a66eb80 | evidencia: claim: question-gates.md es la única definición → evidencia: .opencode/task-system/prompts/question-gates.md:58-102 (rg 'Contenido válido de' → 9 hits, 1 heading canónico) · confianza: alta | evidencia: claim: spec = ref+delta, no copia → evidencia: question-gates.md:65-73 + pipeline-full.md:606-608 ('se pega' → 0 hits) · confianza: alta | evidencia: claim: auto-skip declarado en el canónico → evidencia: question-gates.md:89-93 y :16-18 · confianza: alta | artefactos: docs/dev/tasks/H3-02.md | invariantes: markers H-02/H-07 del contrato (Medición 4, MEDICION: 4, PREMISA: 2, re-medición 1); question-gates.md sigue dueño de los gates P/D/V/C | deuda: task-definition.md:48 (template campaign-executor) repite la frase N/A vieja; check mecánico del SSOT de spec no commiteado (dev-tools vive en el repo padre) | queda_pendiente: nada
Próxima tarea si completa: H3-05
=== END RECITATION ===
~~~

~~~text
=== RECITATION DIST-07 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: DIST-07: política de destino externo verificable para git-backup.ps1
Estado: completed
Última acción: Commit 279e93db3 (índice aislado, 6 expectativas verificadas contra blobs): política same-volume + harness 11/11 + RULES §8 sincronizado
Resultado: OK
Próxima acción: ninguna — tarea cerrada; bookkeeping (Backlog/avance) vía progreso
Contrato: verificacion: pwsh -NoProfile -File dev-tools/tests/git-backup.tests.ps1 → exit 0, 11/11 PASS · evidencia: contrato real -Dest $env:TEMP exit 0 + git bundle verify is okay + interno exit 1 + default exit 1 · invariantes: -Dest/-Keep intactos, verify fail-closed, nunca overwrite, nunca push · deuda: ninguna
Próxima tarea si completa: EGO-08
=== END RECITATION ===
~~~

~~~text
=== RECITATION H3-05 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: H3-05: Workflows JSON legacy en campaign-server: deprecación aditiva documentada
Estado: completed
Última acción: Deprecación `unified` documentada en iter-loop-tools.md:21,54 y pipeline-full.md:24; conteo de skills corregido al medido (8) en 5 archivos; commit .opencode cdc3c40
Resultado: OK
Próxima acción: ninguna — tarea cerrada; H3-08 (wave 1) comparte pipeline-full.md y corre después
Contrato: node dev-tools/check-harness-contract.mjs --root . → 3 ajenas, 0 nuevas; node --test .opencode/task-system/mcp/*.test.mjs → 121/119/2 baseline; rg -n -e campaign_diagnose_pipeline -e workflows campaign-server.mjs → :1804,:1807,:1914,:1974,:1994 sin cambio; rg -n '6 skills' prompts commands → 0
Próxima tarea si completa: H3-08
=== END RECITATION ===
~~~

~~~text
=== RECITATION H3-08 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: H3-08: Comando único de cierre (verify → review → commit → learnings → state → progreso)
Estado: completed
Última acción: check-closure -Close: secuencia por paso con dueño único por regla, parser de filas unificado, CLI --validate-review del guard HARD-07, readiness con rango, docs y 22/22 e2e; commits cbf039f (.opencode) y 4552e5cfe (padre)
Resultado: OK
Próxima acción: ninguna - tarea cerrada; bookkeeping compartido (fila del Backlog, plan) a cargo del orquestador
Contrato: verificacion: pwsh dev-tools/check-closure.ps1 -SelfTest -> 16/16 + 22/22 · pwsh dev-tools/check-closure.ps1 -Diff -> CLOSURE OK · node dev-tools/check-harness-contract.mjs --root . -> 1 ajena (FASE-A), 0 nuevas | evidencia: claim: el comando unico no existia -> evidencia: rg -n '\[switch\]\$Close' dev-tools/check-closure.ps1 -> 1 (antes 0) · confianza: alta | evidencia: claim: el guard de review se reusa sin duplicar reglas -> evidencia: node .opencode/task-system/config/state-tools.mjs --validate-review (fresh 0 / degraded 1) + rg -n 'function validateReviewAccept' -> :124 · confianza: alta | evidencia: claim: readiness lo usa acotado -> evidencia: pwsh dev-tools/readiness.ps1 ... -ClosurePaths docs/dev/tasks/H3-08.md -> [6/7] check-closure ok · confianza: alta | artefactos: dev-tools/check-closure.ps1, dev-tools/readiness.ps1, .opencode/task-system/config/state-tools.mjs, .opencode/task-system/prompts/pipeline-full.md, docs/dev/tasks/H3-08.md | invariantes: -Diff conserva su veredicto; validateReviewAccept en :124 sin cambios; NUNCA push | deuda: la fila H3-08 del Backlog se retiro en el worktree pero NO se commiteo (el hunk ajeno de H3-05 vive en el mismo fichero y el helper aborta con exit 9): la commitea el orquestador en el bookkeeping | queda_pendiente: ninguna
Próxima tarea si completa: GOV-05
=== END RECITATION ===
~~~

~~~text
=== RECITATION NOT-04 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: NOT-04: poda por entropía L0→L1 — spec, benchmark y bug bytes→chars
Estado: completed
Última acción: chars().count() en el gate de longitud; benchmark 15/2.5 → precisión 0.947/retención 1.000; spec en docs/dev/research/not-04-pruning.md; review P2-01 approve; commit af43b549a
Resultado: OK
Próxima acción: ninguna — tarea cerrada; bookkeeping del plan a cargo del orquestador
Contrato: verificacion: cargo nextest run -p vanta-memory -E 'test(trivial_noise)' → 4/4 · suite -p vanta-memory → 862 passed, 2 skipped · clippy/fmt 0 · docs coverage 0 gaps
Próxima tarea si completa: MGR-07
=== END RECITATION ===
~~~

~~~text
=== RECITATION MGR-07 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: MGR-07: curación de skills (D4) — modelo único + política (dedup/competición/promoción/poda) + slice mínimo
Estado: completed
Última acción: spec docs/dev/research/mgr-07-skill-curation.md (registro core = modelo único; staging = buffer proyectado B1-B6) + curate_staged_skills privada en dream/mod.rs cableada en consolidate_session (poda _versions a cabeza+KEEP_RECENT, mide duplicados por hash sin borrar, nunca falla el dream) + 4 tests inline; review P2-01 vanta-review APPROVE; commit 818f67d0c
Resultado: OK
Próxima acción: ninguna — tarea cerrada; MGR-15/MGR-23 heredan el handoff de la spec
Contrato: verificacion: cargo nextest run --profile audit -p vanta-memory --test skill_extract -> 10/10 · -p vantadb --test skills_smoke -> 5/5 · -p vanta-memory --lib -> 500/500 · fmt/clippy 0 · validate-docs-coverage -> 0 gaps | evidencia: claim: el core es el único modelo cableado -> evidencia: 6 tools MCP sobre SkillStore vs skill_extract con NoRunner (siempre degrada) · confianza: alta | evidencia: claim: el staging no tiene consumidor de producción -> evidencia: rg run_skill_extract_once -> solo definición/re-exports · confianza: alta | evidencia: claim: no hay curación ni retención en el buffer -> evidencia: 0 deletes en sink.rs; existing_skills nunca poblado · confianza: alta | artefactos: docs/dev/research/mgr-07-skill-curation.md, vanta-memory/src/core/dream/mod.rs | invariantes: SkillRecord/SkillCreateInput/SkillWriteResult sin cambio de forma; cabeza de staging y sus KEEP_RECENT snapshots históricos nunca se podan; vantadb no depende de vanta-memory; la curaduría nunca falla un dream | deuda: puente de promoción (data plane), existing_skills desde el registro, consumer del worker, sweep TTL del core, poda de cursors, guard de promoción pendiente, cadena prev_version_seq | queda_pendiente: preguntas 1-5 al owner en la spec
Próxima tarea si completa: MGR-09
=== END RECITATION ===
~~~

~~~text
=== RECITATION MGR-09 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: MGR-09: vigencia auditable (audit_vigency) + Cierre MGR
Estado: completed
Última acción: Spec de audit_vigency + Cierre MGR en el research de retención; gates de docs verdes; review P2-01 ronda 2 APPROVE; commit local d9d4d1dc6
Resultado: OK
Próxima acción: Sin implementación hasta GO del owner (research §6). Siguiente tarea del plan: MGR-11
Contrato: verificacion: pwsh scripts/validate-docs-coverage.ps1 -> 0 gaps ✅ · node scripts/docs/check-links.mjs -> 0 broken markdown links ✅ · node scripts/docs/check-docs.mjs -> GATING all clear ✅
evidencia: audit_vigency -> 0 hits (rg -n "audit_vigency" src vanta-memory, exit 1) · purge_expired src/sdk/api/memory.rs:3941 · expires_at_ms src/sdk/types/record.rs:473 · namespace_stats src/sdk/api/namespaces.rs:444
artefactos: docs/dev/research/MGR-09-retention-policy.md · docs/dev/tasks/MGR-09.md
invariantes: la auditoría es read-only (nunca borra); cuarentena sticky nunca purgada por TTL (ADR-0046 §D5); sin pub fn/tipo público nuevo sin GO del owner (Gate D); arista vantadb -> vanta-memory prohibida (ADR-0070)
deuda: implementación de audit_vigency planificada (research §7) a la espera de respuestas del owner
queda_pendiente: respuestas del owner §6 (forma A/B/C de la API y predicado de expiración); bookkeeping de plan file si el server no lo aplica
Próxima tarea si completa: MGR-11
=== END RECITATION ===
~~~

~~~text
=== RECITATION MGR-14 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: MGR-14: versionado de resúmenes del context engine (spec + slice)
Estado: completed
Última acción: summary_version + resumen terminal en stub_message + stub v1; spec docs/dev/research/mgr-14-summary-versioning.md; review P2-01 APPROVE (vanta-review, contexto fresco); commit local eb7021e5b
Resultado: OK
Próxima acción: ninguna — tarea cerrada; MGR-08 (wave 3) hereda la política de que el resumen es terminal y la promoción ocurre en el dream
Contrato: verificacion: cargo nextest run --profile audit -p vanta-memory --test context_engine --test dreaming -> 27/27 passed (re-ejecutado por vanta-review) · -p vanta-memory --lib -> 503 passed · cargo clippy -p vanta-memory --all-targets -- -D warnings -> 0 · cargo fmt --check -> limpio · scripts/validate-docs-coverage.ps1 -> 0 gaps | evidencia: claim: el versionado no existía y el resumen se re-resumía -> evidencia: rg summary.*version -> exit 1 (0 hits) y RED medido [compacted 900 chars] -> [compacted 21 chars] · confianza: alta | evidencia: claim: la versión se usa al recomprimir -> evidencia: mild_cascade_never_restubs_existing_summaries GREEN (engine.rs tests) · confianza: alta | artefactos: docs/dev/research/mgr-14-summary-versioning.md, docs/dev/tasks/MGR-14.md, vanta-memory/src/context_engine/engine.rs | invariantes: guard summary>original activo; un stub nunca llega al SpillSink como payload; legacy [compacted M chars] parsea como v1; engine LLM-free/store-free · deuda: métrica de fidelidad semántica del resumen (el guard solo mide longitud); millis_to_iso8601 duplicada en dream/mod.rs:505 (fuera de zona)
Próxima tarea si completa: MGR-08
=== END RECITATION ===
~~~

~~~text
=== RECITATION SCH-09 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: SCH-09: propiedades y ventana temporal (valid_at/invalid_at) en aristas dentro del envelope v2
Estado: completed
Última acción: Contenedor versionado v2: body de Edge congelado en 5 campos + trailer EdgeExt (magic SCH9, version 2) al final de NodeMetadata y UnifiedNode; par directo+reverse por Edge::mirror; EdgeRecord documentado; review P2-01 vanta-review 3 rondas -> APPROVE
Resultado: OK
Próxima acción: ninguna - tarea cerrada
Contrato: cargo nextest run -p vantadb -E 'test(edge) or test(graph) or test(temporal)' -> 184/184; suite -p vantadb 3558 passed 4 skipped; fmt/clippy/rustdoc/docs-coverage verdes
Próxima tarea si completa: RES-16
=== END RECITATION ===
~~~

~~~text
=== RECITATION EGO-10 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: EGO-10: Value con Map/Array anidados en metadata (wire + TS)
Estado: completed
Última acción: Value y FieldValue ganan Map/Array al final del wire postcard (11/12) + #[non_exhaustive] + repr canónica recursiva (sin Debug) + to_index_values seguro; mirror TS y docs sincronizados; review P2-01 vanta-review 2 rondas -> APPROVE; commit local 5d59f1198
Resultado: OK
Próxima acción: ninguna - tarea cerrada; bookkeeping (Backlog/avance/plan) via progreso
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --test sdk_serialization -> 30/30 passed · -E 'test(value_)' -> 99/99 passed · cd vantadb/native && npx vitest run tests/api.test.ts -> 34/34 passed · cargo fmt --all --check -> limpio · cargo clippy -p vantadb --all-targets -- -D warnings -> 0 · cargo nextest run --profile audit --workspace --build-jobs 2 -> 5703/5703 passed, 11 skipped | evidencia: claim: wire append-only con pin -> evidencia: src/sdk/types.rs:871-892 (Null=[10], Map=[11,0], Array=[12,0], indice 13 rechazado) + src/node/field.rs:226-247 · confianza: alta | claim: metadata anidada sobrevive put->get · evidencia: tests/sdk_serialization.rs:975 GREEN (storage real InMemory) · confianza: alta | claim: repr canonica respeta igualdad (-0.0) · evidencia: src/sdk/serialization/mod.rs test_value_canonical_repr_normalizes_signed_zero_in_composites GREEN · confianza: alta | artefactos: docs/dev/tasks/EGO-10.md, commit 5d59f1198 | invariantes: indices postcard existentes intactos (0..=10); to_index_values solo emite escalares; sin push; NUNCA --no-verify | deuda: vantadb/ts no tipa/normaliza Map/Array (fila a asignar por el orquestador); sin bump de SCHEMA_VERSION (aditivo, lectura vieja falla explicita) | queda_pendiente: sync del plan file (fila EGO-10 a COMPLETED) y fila del Backlog via progreso
Próxima tarea si completa: MGR-08
=== END RECITATION ===
~~~

~~~text
=== RECITATION GOV-05 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: GOV-05
Estado: completed
Última acción: manual dividido, stub deprecated, gates docs verdes
Resultado: ✅
Próxima acción: Ejecutar MGR-08
Contrato: check-links 0; check-docs all clear; gen-index --check 0; validate-docs-coverage 0 gaps
Próxima tarea si completa: MGR-08
=== END RECITATION ===
~~~

~~~text
=== RECITATION MGR-11 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: MGR-11
Estado: completed
Última acción: spec 297L + slice fusion/page; bench recall 0.9400
Resultado: ✅
Próxima acción: Ejecutar MGR-08
Contrato: cargo bench -p vantadb --bench hybrid_queries → recall 0.9400
Próxima tarea si completa: MGR-08
=== END RECITATION ===
~~~

~~~text
=== RECITATION MGR-08 ===
Campaign ID: dc28dd6b-9618-47b4-9edd-ee2560baba0f
Objetivo activo: MGR-08: consolidación automática y grafo de reemplazo (spec + slice)
Estado: completed
Última acción: spec mgr-08-consolidation.md (L2→L3 refutado contra el modelo L1 real; grafo de reemplazo en dos planos) + slice gate TEC-18 (mean_priority_score/auto_promotion_eligible) + 5 tests; review P2-01 vanta-review APPROVE; commit local f50e8f581
Resultado: OK
Próxima acción: ninguna - tarea cerrada; MGR-15 (Plan 6) hereda el DreamRun como input de minería
Contrato: verificacion: cargo nextest run --profile audit -p vanta-memory --test dreaming -> 20/20; -p vantadb-mcp --test dream_tests -> 12/12; -p vanta-memory --lib -> 507/507; clippy/fmt -> 0; docs coverage -> 0 gaps
evidencia:
  - claim: no existe consolidate(ns) público; evidencia: rg "pub fn consolidate\(" vanta-memory/src src -> exit 1; confianza: alta
  - claim: el dream es L1 y L2/L3 son stages del worker; evidencia: pipeline_worker.rs:637,664-738,745-783,945; confianza: alta
  - claim: el grafo de reemplazo tiene dos planos; evidencia: l1_writer.rs:799-818 + l1_reader.rs:85-90,131-139 + memory.rs:3466-3583 + test pin dreaming.rs:1159; confianza: alta
artefactos: docs/dev/research/mgr-08-consolidation.md, docs/dev/tasks/MGR-08.md, commit f50e8f581
invariantes: L1 nunca mutado por consolidate_session; promoción idempotente con gate fail-closed; payload canónico vs grafo derivado; sin API pública nueva
deuda: plano de grafo derivado no actualizado por la promoción (Gate D al owner, Cierre MGR Q1); apply no transaccional documentado
queda_pendiente: nada del plan; bookkeeping del plan file a cargo del orquestador
Próxima tarea si completa: MGR-15
=== END RECITATION ===
~~~
