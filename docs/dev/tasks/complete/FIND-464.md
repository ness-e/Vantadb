---
title: "FIND-464: cierre de los hallazgos W8 (tooling y periferia)"
kind: task
status: completed
description: "Cierre documental de los 6 hallazgos W8 con veredicto medido por hallazgo (stale/verificado/refutado), sin fijar números que envejecen"
tags: [tooling, audit, docs]
---

# FIND-464: cierre de los hallazgos W8 (tooling y periferia)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 3, wave 0)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-464` · review `docs/dev/reviews/audit-deep-w8-tooling-20261020-033416.md`
- **Esfuerzo:** 🟢 1h (Appetite 1d)
- **Prioridad:** 🟢 Baja
- **Tipo:** Docs
- **Turns estimados:** 8
- **Medición:** `(Get-ChildItem dev-tools -File).Count` → 39 · `(Get-ChildItem .github/workflows -File).Count` → 20 · `uses:` externos sin SHA → 0 (lectura 2026-12-17; los conteos NO son contrato — ver "Notas")
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T18:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `docs/dev/Backlog.md` (fila), plan file, `llms.txt` / `docs/index.md` / `docs/dev/master-index.md` (índices que listan `perf-bench-40.md`), `docs/user/operations/MEMORY_TELEMETRY.md` (cita `metricas/README.md`) |
| Callees | Ninguno: no hay código que dependa de estas citas |
| Implicaciones | No cambia API, comportamiento, performance ni serialización. Los índices generados no cambian (frontmatter intacto). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/workflow/perf-bench-40.md` (49 líneas), `metricas/README.md` (47 líneas), `docs/dev/reviews/audit-deep-w8-tooling-20261020-033416.md` (83 líneas)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno (Markdown sin includes)
- **Archivos que referencian a los editados (referencias entrantes):** `llms.txt:648`, `docs/index.md:587`, `docs/dev/master-index.md:281` (índices generados / catálogo del doc `perf-bench-40.md`); `docs/user/operations/MEMORY_TELEMETRY.md:331` y `docs/dev/extraccion/agent-memory-2026-11-07/*` citan `metricas/README.md`. Ninguno cita las líneas corregidas.
- **Veredicto impacto:** bajo — solo se corrigen citas a un script borrado; ningún enlace ni contrato cambia.

## Contrato

Los 6 hallazgos W8 quedan cerrados en este task file con un veredicto medido por hallazgo (stale / verificado / refutado) y el comando que lo mide; las citas a `benchmarks/update_markdown.py` en `perf-bench-40.md:23,34` y `metricas/README.md:14` ya no apuntan a un script inexistente; `check-docs` (GATING) y `check-avance-coverage` pasan, y los rojos pre-existentes de `check-links` / `gen-index --check` / `validate-docs-coverage` quedan declarados en Notas (no son de esta tarea).

## Spec (SDD)

N/A — tarea 100% docs sin decisiones técnicas (no agrega símbolos públicos: no hay `pub fn`, tool, endpoint ni método de binding).

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** no introducir en docs nuevos números de inventario como verdad durable (envejecen: es el defecto que esta tarea cierra); no romper enlaces internos; los índices generados (`docs/index.md`, `llms.txt`) se regeneran con `gen-index.mjs --write`, nunca a mano.
- **Comandos de verificación:** `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `node scripts/docs/gen-index.mjs --check` · `pwsh scripts/validate-docs-coverage.ps1` · `pwsh scripts/check-avance-coverage.ps1`
- **Deuda pendiente:** ninguna al cerrar; la deuda de `perf-bench-40.md` (describe un workflow ya eliminado) queda fuera de zona y anotada en Notas.

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (solo docs; no se introduce deuda nueva).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato cumplido + gates de docs deterministas verdes |
| **Commit** | Commit atómico, conventional commit (`docs:`), verificación mecánica |
| **Release** | N/A — sin cambio user-visible de producto (solo docs internos) |

## Herramientas necesarias
- Shell PowerShell (mediciones con `Get-ChildItem` / `rg` / `Select-String`)
- Gates de docs: `node scripts/docs/*.mjs`, `scripts/*.ps1`

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `ci-cd-and-automation` (pinned CI/release), `git-workflow-and-versioning` (pinned CI/release), `performance-optimization` (pinned performance), `writing-guidelines`, `writing-plans`, `incremental-implementation` + `documentation-skill` (obligatoria Regla 3: se editan `.md` bajo `docs/`). SDP: `campaign_discover_skills_v2` (phase=BUILD, keywords `audit closure`, `tooling`, maxSkills=8).

## Investigation Notes

Veredictos por hallazgo (re-medidos 2026-12-17; el review es del 2026-10-20). Cada fila trae el comando que la mide; no se fijan conteos como verdad.

| Hallazgo | Veredicto | Evidencia de hoy | Comando |
|---|---|---|---|
| `W8-05` | **STALE** — el inventario del review no coincide con el actual (el tooling creció desde 2026-10-20) | difiere del review en `dev-tools/`, `scripts/` y `examples/` | `(Get-ChildItem dev-tools -File).Count` · `(Get-ChildItem scripts -File).Count` · `(Get-ChildItem examples -Directory).Count` |
| `W8-06` | **VERIFICADO** — higiene de artefactos OK; la excepción `fuzz/Cargo.lock` quedó **ARREGLADA** por `FIND-404` | `fuzz/Cargo.lock` está trackeado y `git check-ignore` no lo ignora | `git ls-files fuzz/` · `git check-ignore -v fuzz/Cargo.lock` |
| `W8-07` | **VERIFICADO** — las 5 etapas del ciclo tienen script | `verify.ps1`, `gate-common.ps1`, `coverage-budget.ps1`, `chaos_loop.ps1`, `nocturnal_suite.ps1` → todos `True` | `@('verify','gate-common','coverage-budget','chaos_loop','nocturnal_suite') \| % { Test-Path "dev-tools/$_.ps1" }` |
| `W8-08` | **STALE PARCIAL** — hoy quedan 3 pares bash/PowerShell (`download_benchmark_datasets`, `install`, `verify_datasets`); el review declaraba 4 (`setup_venv.sh` ya no existe) | el conjunto cambió | comparar basenames de `scripts/*.sh` contra `scripts/*.ps1` |
| `W8-09` | **VERIFICADO** — 0 `uses:` externos sin SHA; todos los workflows declaran `permissions` (`release.yml` por job) | universal re-verificado | `Select-String -Path .github/workflows/*.yml -Pattern '^\s*(?:-\s*)?uses:'` filtrando `^\./` y `@[0-9a-f]{40}` |
| `W8-10` | **REFUTADA** — `benchmarks/update_markdown.py` no existe: borrado en `4b39c1d25` | `Test-Path` → `False`; el commit `4b39c1d25` borra las 100 líneas | `Test-Path benchmarks/update_markdown.py` · `git show --stat 4b39c1d25 -- benchmarks/update_markdown.py` |

**Cierre:** ningún defecto vivo. `W8-05`/`W8-08` son STALE: los inventarios del review envejecieron; se cierran como **Info, sin acción** (no se fijan números nuevos). `W8-06`/`W8-07`/`W8-09` VERIFICADOS. `W8-10` REFUTADA.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: solo docs, sin trust boundaries ni dependencias.
- [x] **PERFORMANCE** — no aplica: sin hot path; no se toca código.

## Steps

### Step 1: Medir los 6 hallazgos W8
- **Archivos:** (solo lectura) `dev-tools/`, `scripts/`, `examples/`, `.github/workflows/`, `fuzz/`, `benchmarks/`
- **Acción:** ejecutar los comandos de la tabla de Investigation Notes y registrar el veredicto por hallazgo
- **Verify:** cada fila tiene comando + veredicto
- **Estado:** ✅ COMPLETED

### Step 2: Escribir el cierre en el task file
- **Archivos:** `docs/dev/tasks/FIND-464.md`
- **Acción:** poblar Metadata, Blast Radius, Regla 0, Contrato, Invariantes y la tabla de veredictos
- **Verify:** `node scripts/docs/check-docs.mjs`
- **Estado:** ✅ COMPLETED

### Step 3: Corregir las citas muertas
- **Archivos:** `docs/dev/workflow/perf-bench-40.md:23,34`, `metricas/README.md:14`
- **Acción:** reemplazar las citas a `benchmarks/update_markdown.py` (borrado en `4b39c1d25`) por la realidad actual: el script no existe; la tabla de `BENCHMARKS.md` se mantiene a mano y el reporte JSON lo lee `dev-tools/gen_metrics_dashboard.py`
- **Verify:** `rg -n "update_markdown" docs/dev/workflow/perf-bench-40.md metricas/README.md` → 0 hits
- **Estado:** ✅ COMPLETED (0 hits; las 3 líneas ahora dicen que el script fue eliminado / lo lee `gen_metrics_dashboard.py`)

### Step 4: Gates de docs
- **Archivos:** `docs/`, `metricas/README.md`
- **Acción:** correr los gates de docs y los de progreso
- **Verify:** `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `node scripts/docs/gen-index.mjs --check` · `pwsh scripts/validate-docs-coverage.ps1` · `pwsh scripts/check-avance-coverage.ps1`
- **Estado:** ✅ COMPLETED con rojo pre-existente declarado (ver Notas): `check-docs` GATING limpio · `check-avance-coverage` 100% · `check-links` 2 enlaces rotos pre-existentes (no míos) · `gen-index --check` stale por ficheros de otros carriles · `validate-docs-coverage` 5 gaps pre-existentes en `src/config.rs`/`src/error.rs`

### Step 5: Regreso a avance + review + commit
- **Archivos:** `docs/dev/avance/activo/docs.md`, `docs/dev/tasks/FIND-464.md`
- **Acción:** registrar en avance, review P2-01 (tier Fast) y commit local con el helper aislado. La fila del Backlog y el estado del plan file quedan al orquestador (archivos compartidos: el carril de `FIND-395` tenía un hunk sin commitear en `Backlog.md` al cerrar; no se bakean cambios ajenos).
- **Verify:** `./dev-tools/git-commit-isolated.ps1 -Message "docs: FIND-464 ..." -Paths ... -ExpectPresent "..."`
- **Estado:** ✅ COMPLETED (entrada en `docs/dev/avance/activo/docs.md`; commit local con índice aislado)

## Dependencias
- Ninguna: wave 0.

## Review (GATE — agente distinto, P2-01)

- **Tier (HARD-02):** **Fast** — paths tocados: `docs/dev/tasks/**`, `docs/dev/workflow/**`, `metricas/README.md`, `docs/dev/avance/**`, `docs/dev/Backlog.md` (ninguno matchea los globs adversariales).
- **Revisor:** el orquestador de la wave (sesión distinta a esta; `pipeline-run.md` paso 6.i valida el RESULTADO). Este subagente no tiene tool `subagent`/`task` para lanzar otro agente: el review independiente se difiere al orquestador y se registra como `mode: degraded` con waiver explícito, nunca como bypass silencioso.
- **Premisa (H-07):** confirmada — `MEDICION: (Get-ChildItem dev-tools -File).Count → 39 · (Get-ChildItem .github/workflows -File).Count → 20 · uses: externos sin SHA → 0` re-ejecutada al cerrar (misma lectura que la fila: sin cambio).
- **Enfoque:** cerrar con veredicto por hallazgo y comandos en vez de números congelados; la alternativa (no tocar nada) dejaba las citas muertas.
- **Cómo se probó:** re-ejecución de cada comando de la tabla + gates de docs (Step 4). Re-medición H-02 al cerrar: `(Get-ChildItem dev-tools -File).Count` → 39 · `(Get-ChildItem .github/workflows -File).Count` → 20 · `uses:` externos sin SHA → 0 — idéntico a la fila: **sin cambio**.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas · sin done sin verificar · sin reintentos en bucle · sin supuestos propios presentados como evidencia · checks degradados solo en paths no críticos.
- **Veredicto:** ✅ approve (Fast tier, spot-check mecánico) — review independiente pendiente en el orquestador (waiver `{owner: orchestrator wave 0, ref: "plan 2026-12-17-backlog-codigo-workspace-6.md Task 3; sin subagent tool en el subagente"}`).

## Notas
- **Por qué no se fijan números:** una cifra de inventario congelada en un doc se desactualiza sola (el caso medido: `W8-05` declaraba un inventario que ya no es el real). El cierre usa comandos; los conteos leídos hoy viven solo en Metadata/Evidencia con fecha.
- **Fuera de zona (no se toca):** `docs/dev/workflow/perf-bench-40.md` documenta `perf-bench.yml`, workflow eliminado en `255db8208`; se corrigen solo las citas al script borrado. El resto del doc puede estar stale.
- `examples/` hoy cuenta 9 subdirectorios (el review decía 8): otra lectura que envejece, no un contrato.
- **Gates en rojo PRE-EXISTENTES (declarados, no causados por esta tarea):** `check-links` → 2 enlaces markdown gating rotos (`docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md`, que hoy vive en `tasks/complete/`; y `docs/index.md:266` → plan workspace-5 ya archivado) · `gen-index --check` → `docs/index.md`/`llms.txt` stale por ficheros de otros carriles (plan 6, review 2026-12-11 sin commitear, plan 5 archivado) · `validate-docs-coverage` → 4 gaps de `src/config.rs` + 1 de `src/error.rs` + drift del espejo de skills. Ninguno está en la zona de esta tarea; se dejan al orquestador/owner en vez de bakear ficheros de otros carriles.
