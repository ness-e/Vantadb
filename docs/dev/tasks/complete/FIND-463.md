---
title: "FIND-463: benches W7 — quitar el texto stale del baseline y cerrar W7-05/06/07"
kind: task
status: completed
description: "BENCHMARKS.md §30: el seed pendiente del baseline ya no aplica (7 labels medidos, host Windows-AMD64); W7-05/W7-07 se cierran como stale y W7-06 se deduplica en FIND-393"
tags: [benchmarks, baseline, docs]
---

# FIND-463: benches W7

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 7, wave 1)
- **Fuente:** fila `FIND-463` del Backlog (wave W7, origen `docs/dev/reviews/audit-deep-w7-benchmarks-20261020-033416.md`, IDs `W7-04..W7-07`)
- **Esfuerzo:** 🟢 1h (Appetite 1d)
- **Prioridad:** 🟢 Baja
- **Tipo:** Docs
- **Turns estimados:** 5
- **Medición:** `python -c "import json;b=json.load(open('benchmarks/criterion_baseline.json'));print(len(b['benchmarks']), b['metadata']['host'])"` → `7 Windows-AMD64`
- **Creado:** 2026-12-17T16:12
- **last-synced:** 2026-12-17T16:15
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Lectores humanos/agentes de `BENCHMARKS.md` §30 — ningún código consume el texto |
| Callees | `benchmarks/criterion_baseline.json` (dato citado) · `.github/workflows/certification.yml` job `analyze` (lo produce) |
| Implicaciones | Sin cambio de contrato, API ni comportamiento: se corrige un claim desalineado de la doc |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/user/operations/BENCHMARKS.md` (1–4076, en tramos), `benchmarks/criterion_baseline.json` (metadata + labels), `.github/workflows/certification.yml:645–670`, `docs/dev/reviews/audit-deep-w7-benchmarks-20261020-033416.md` (filas W7-04..07), `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 7), `.opencode/references/definition-of-done.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V), `.opencode/references/skills-engineering.md` (SDP)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno — documento de prosa + tablas
- **Archivos que referencian a los editados (referencias entrantes):** `rg 'seed pending nightly refresh' docs/` → única ocurrencia `BENCHMARKS.md:4015`; `BENCHMARKS.md` es citado por otros docs como fuente de números, pero nadie cita esa celda
- **Veredicto impacto:** bajo — una celda de la tabla §30; §26 (de FIND-395) y §22/§23 quedan intactas

## Contrato

"`seed pending nightly refresh` desaparece de `docs/user/operations/BENCHMARKS.md` (era la única ocurrencia) y `node scripts/docs/check-docs.mjs` + `node scripts/docs/check-links.mjs` pasan; W7-05/W7-07 quedan cerradas como stale con evidencia y W7-06 deduplicada en FIND-393 sin tocar `evals/`."

## Spec (SDD)

> Tarea 100% docs: sin símbolos públicos nuevos. La única decisión abierta es el reemplazo del texto.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Reemplazo del paréntesis stale en §30 | A) borrar el paréntesis entero (pierde la referencia al baseline) / B) conservar la referencia: `(baseline: criterion_baseline.json)` | B | ✅ decidido-por-evidencia (`BENCHMARKS.md:565-568` documenta que ese archivo es el baseline versionado de la familia `hnsw_pure`) |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** no tocar las tablas de §26 (FIND-395) ni las cifras de §22/§23; no editar archivos fuera de la zona (`BENCHMARKS.md` + este task file); no tocar `evals/`.
- **Comandos de verificación:** `node scripts/docs/check-docs.mjs` · `node scripts/docs/check-links.mjs` · `python -c "import json;b=json.load(open('benchmarks/criterion_baseline.json'));print(len(b['benchmarks']), b['metadata']['host'])"` → `7 Windows-AMD64`
- **Deuda pendiente:** W7-06 (reportes gitignored) sigue en FIND-393; el riesgo de que el baseline de un host bloquee la promoción por ruido sigue en FIND-665/BENCH-BAND.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-463: benches W7` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | Siguiente tarea del plan file (la decide el orquestador de la wave) |

## Deuda técnica (Regla 6)

Sin deuda — el cambio elimina un claim desalineado y no introduce ninguno.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato como regex/medición: 0 ocurrencias del texto stale + gates de docs verdes |
| **Commit** | Atómico, conventional commit, índice aislado con verificación por contenido |
| **Release** | N/A — cambio interno de documentación, no user-visible de producto (sin CHANGELOG) |

## Herramientas necesarias
- Terminal Rust/PowerShell para los gates de docs (`node`, `pwsh`) y la medición (`python`)
- `codegraph_codegraph_explore` / `codebase-memory-mcp`: no aplica (docs-only; el fallback a búsqueda directa está permitido para configs/docs)

**Skills cargadas (SDP):** `campaign-executor` (base), `progreso` (base), `performance-optimization` (policy pin: performance), `writing-guidelines` (base), `writing-plans` (base), `incremental-implementation`, `test-driven-development`, `context-engineering` (lifecycle BUILD) + `documentation-skill` (Regla 3: cualquier `.md` bajo `docs/`).

## Investigation Notes

- **W7-04 (baseline):** el baseline real tiene **7 labels** y host `Windows-AMD64` (capturado 2026-12-16, `benchmarks/criterion_baseline.json`); `FIND-665` (`37a13253b`) ya lo arregló. Lo que queda es el texto plano `seed pending nightly refresh` en §30 (`:4015` hoy; el plan cita `:3970`, línea previa a FIND-395).
- **W7-05 (datasets):** STALE como gate de CI: `certification.yml:655-662` documenta que `verify_datasets.sh` ya **no** corre como pre-step (`FIND-328`); los scripts `scripts/verify_datasets.{ps1,sh}` existen con su contrato exit 0/1 para uso local y opt-in.
- **W7-06 (north-star):** VIVA: `evals/northstar.mjs` ya no existe, pero `scripts/north_star_metric.py` + `evals/memory_harness.py` sí, y `evals/memory_harness_report*.json` está gitignored (`.gitignore:162`) ⇒ el claim "el reporte no es versionado" sigue en pie. **Deduplicada en `FIND-393`** (fila existente del Backlog, mismo fix: versionar un subconjunto determinista). No se toca `evals/`.
- **W7-07 (`update_markdown.py`):** STALE: el archivo fue borrado el 2026-10-30 (commit `4b39c1d25`); `Test-Path benchmarks/update_markdown.py` → ABSENT. No hay entry point que verificar.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 3 steps |
| % completado | 100% |

## Fase 1 — Evidencia de Debugging (GATE — solo tipo Bug)

No aplica: no es un bug-fix (`fix:`); es corrección documental de claims stale.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: docs-only, sin trust boundaries, sin dependencias nuevas.
- [x] **PERFORMANCE** — no aplica a código; el pin `performance-optimization` del SDP se cumple verificando que no se altere ningún número medido (§30 es un registro, no una tabla de resultados).

## Steps

### Step 1: Quitar el texto stale del baseline
- **Archivos:** `docs/user/operations/BENCHMARKS.md`
- **Acción:** en §30, fila `hnsw_pure`: `(criterion_baseline.json seed pending nightly refresh)` → `(baseline: criterion_baseline.json)`.
- **Verify:** `rg -c 'seed pending nightly refresh' docs/user/operations/BENCHMARKS.md` → 0 hits
- **Estado:** ✅ COMPLETED (0 hits; diff = 1 línea en `:4015`)

### Step 2: Cerrar W7-05/W7-07 y deduplicar W7-06
- **Archivos:** `docs/dev/tasks/FIND-463.md` (este archivo)
- **Acción:** registrar el estado de cada hallazgo W7 con evidencia (arriba en Investigation Notes) y el destino de cada uno: W7-05/W7-07 → stale (cerradas); W7-06 → FIND-393.
- **Verify:** `rg -n 'W7-0[5-7]' docs/dev/tasks/FIND-463.md` → al menos una línea por hallazgo
- **Estado:** ✅ COMPLETED (W7-05/W7-07 stale cerradas; W7-06 → FIND-393)

### Step 3: Docs gates + cierre
- **Archivos:** los 2 tocados
- **Acción:** correr los gates, revisar el diff, commit aislado por contenido.
- **Verify:** `node scripts/docs/check-docs.mjs` ✅ · `node scripts/docs/check-links.mjs` ❌ 1 link roto pre-existente (`docs/dev/avance/activo/core-engine.md:2567 → ../../tasks/FIND-917.md`, ajeno) · `node scripts/docs/gen-index.mjs --check` ❌ índice stale por docs ajenos sin commitear · `pwsh scripts/validate-docs-coverage.ps1` ❌ gaps pre-existentes (`src/config.rs` 4, `src/error.rs` 1, skills mirror FIND-83) · `npx markdownlint-cli2 --config .github/markdownlint-cli2.yaml` ✅ 0 issues
- **Estado:** ✅ COMPLETED (ningún gate roto por este diff; ver Review)

## Dependencias
- `FIND-395` (wave 0, mismo fichero): cerrada; su §26 ya clasificó los 27 benches y este carril parte de ahí.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `doubt-driven-development` en contexto degradado (no hay tool `subagent` en esta invocación para lanzar `vanta-audit`/`vanta-review`); el review independiente por agente distinto queda **escalado al orquestador/owner**.
- **Premisa (H-07):** confirmada con corrección de línea: `python -c "...criterion_baseline..."` → `7 Windows-AMD64` re-ejecutado al cierre; el texto stale existe, pero en `:4015` (no `:3970`).
- **Enfoque:** mínima edición de contenido (B del Spec) en vez de borrar la referencia al baseline; los W7 restantes se cierran/deduplican sin trabajo duplicado (no se toca `evals/`).
- **Cómo se probó:** medición con `python`/`rg`/`Test-Path` + gates de docs, no auto-reporte.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas; sin done sin verificar; sin ignorar fallos; sin supuestos como evidencia; cada paso conectado al contrato.
- **Veredicto:** ✅ approve **degradado** (mismo contexto; sin reviewer independiente disponible). Escalado: el orquestador debe correr el review P2-01 por agente distinto antes de dar la tarea por certificada.
- **Evidencia de gates (cierre):** `check-docs` ✅ all clear · `check-links` ❌ 1 link roto pre-existente (`docs/dev/avance/activo/core-engine.md:2567`, ajeno) · `gen-index --check` ❌ stale por docs ajenos sin commitear · `validate-docs-coverage` ❌ gaps pre-existentes (`src/config.rs` 4, `src/error.rs` 1, skills mirror) · `markdownlint` (config del proyecto) ✅ 0 issues · `python -c "...criterion_baseline..."` → `7 Windows-AMD64` sin cambio.

## Notas

- El plan file lo actualiza el orquestador de la wave (tiene cambios propios sin commitear); este carril no lo edita.
- `skill progreso` (migración de la fila del Backlog a `docs/dev/avance/`) queda para el orquestador: la zona exclusiva de esta tarea es `BENCHMARKS.md` + este task file.
