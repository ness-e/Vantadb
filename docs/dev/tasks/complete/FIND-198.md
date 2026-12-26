---
title: "FIND-198: registrar BEAM como sistema documentado-no-ejecutable"
kind: task
status: completed
description: "beam queda en el registro de runners como skip documentado (dataset externo MIT, ~4.6 MB por conversación, descarga local, nunca CI), reusando RunnerSkipped; sin runner nuevo (FIND-677 lo cubre)"
tags: [evals, runners, skip]
---

# FIND-198: registrar BEAM como sistema documentado-no-ejecutable

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 5, wave 1)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-198` · disposición del dataset: `evals/data/README.md:33-41`
- **Esfuerzo:** 🟢 1d (Appetite 1d)
- **Prioridad:** 🟢 Baja
- **Tipo:** Python (evals tooling)
- **Turns estimados:** 6
- **Medición:** `rg -n 'SYSTEMS = ' evals/runners/adapters.py` → `95:SYSTEMS = ("vantadb", "mem0", "zep", "letta")` · `rg -c beam evals/runners/adapters.py` → 0 (lectura pre-cambio 2026-12-17; al cerrar el número cambia **por diseño** — el contrato de la tarea es registrar beam, no eliminarlo)
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T20:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `evals/runners/head_to_head.py` (importa `SYSTEMS`, `PINNED`, `check_availability`, `build_store`; default de `--systems`), `evals/README.md:13`, `evals/runners/README.md:48,64` (citan la capa de runners) |
| Callees | Ninguno: `adapters.py` solo importa stdlib + `memory_harness` (contrato del harness, reusado nunca forkeado) |
| Implicaciones | `--check` suma una fila `beam` con status skip; el run por default agrega `beam` a la lista de skips documentados (igual que `letta`). No cambia el harness, ni las métricas, ni el contrato de ningún sistema existente, ni el dataset |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `evals/runners/adapters.py` (521 líneas); secciones relevantes de `evals/runners/head_to_head.py` (imports 42-52, run 118-194, check 198-207, self-test 211-464); `evals/data/README.md:33-41`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** stdlib (`importlib`, `os`, `pathlib`, `sys`, `tempfile`, `time`) + `memory_harness` (con fallback a `evals.memory_harness`)
- **Archivos que referencian a los editados (referencias entrantes):** `evals/runners/head_to_head.py:42-52` (único importador), `evals/README.md`, `evals/runners/README.md`
- **Veredicto impacto:** bajo — cambio aditivo de registro; ningún símbolo existente cambia de firma ni comportamiento

## Contrato

`python evals/runners/head_to_head.py --self-test` pasa sus 10 checks y `python evals/runners/head_to_head.py --check` lista `beam` con `status: skip` y un motivo que cita el dataset externo MIT, su tamaño por conversación y la descarga local / nunca CI; `beam` no tiene runner propio (FIND-677 lo cubre).

## Spec (SDD)

Fase 1b: el cambio NO agrega símbolos públicos del producto (`BeamStore` vive en el tooling de evals, no es `pub fn`, tool MCP, endpoint ni método de binding). Decisiones del contrato re-definido, por evidencia:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde registrar `beam` | A: patrón `letta` existente (clase + `check_availability` + `build_store`) / B: runner nuevo | A | ✅ decidido-por-evidencia (ref: `adapters.py:445-464,502-503,515-516`; el plan re-definió la fila: no escribir runner) |
| 2 | ¿Entra en `SYSTEMS` (default de `--systems`)? | A: sí, como `letta` (se reporta skip documentado) / B: no (invisible en `--check`) | A | ✅ decidido-por-evidencia (el plan exige `--check` liste beam) |
| 3 | ¿Runner BEAM completo? | A: no, lo cubre `FIND-677` / B: sí, duplicaría 677 | A | ✅ decidido-por-evidencia (plan Task 5: solapada con FIND-677 pendiente) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `evals/memory_harness.py` no se toca (se reusa, nunca se forkea) · ningún sistema existente cambia de estado en `--check` (vantadb/mem0/zep/letta igual que antes) · no se commitea ningún artefacto del dataset BEAM (solo documentación del skip) · el skip es documentado, nunca silencioso ni fabricado
- **Comandos de verificación:** `python evals/runners/head_to_head.py --self-test` (10 checks OK) · `python evals/runners/head_to_head.py --check` (fila beam skip) · `python -c "import sys; sys.path.insert(0,'evals/runners'); import adapters; assert 'beam' in adapters.SYSTEMS and adapters.BeamStore"` (registro vivo)
- **Deuda pendiente:** runner BEAM completo → `FIND-677` (fuera de esta tarea por diseño)

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (registro de skip documentado; no se introduce deuda nueva).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato cumplido: `--self-test` 10 checks + `--check` lista beam con motivo |
| **Commit** | Commit atómico con conventional commit, verificación mecánica, índice aislado |
| **Release** | N/A — tooling de evals, sin cambio user-visible de producto |

## Herramientas necesarias
- Terminal Python (`python evals/runners/head_to_head.py ...`)
- `rg` para la medición

**Skills cargadas (SDP):** `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`, `doubt-driven-development`, `campaign-executor`, `progreso` (SDP `campaign_discover_skills_v2` phase=BUILD, keywords `evals runner`, `skip pattern`, maxSkills=8; `frontend-ui-engineering` descartada: no hay UI/web en el scope) + `documentation-skill` (Regla 3: se escribe un `.md` bajo `docs/`).

## Investigation Notes

- `evals/data/README.md:33-41` ya decidió la disposición de BEAM: licencia MIT verificada, pero `chat.json` ≈ 4.6 MB + `chat.pickle` ≈ 4.3 MB por conversación (track 1M), por encima del techo de artefactos del repo (≤2.4 MB); el evaluador upstream usa pickle/torch. Disposición: descarga local documentada, nunca CI.
- `adapters.py:95` `SYSTEMS` no incluía `beam`; `build_store:507-517` no lo conocía; `head_to_head.py:134` rechaza sistemas desconocidos.
- El patrón exacto a reusar es `letta` (`adapters.py:445-464` clase que lanza `RunnerSkipped`, `check_availability:502-503`, `build_store:515-516`): un sistema documentado-no-ejecutable se lista y se explica, no se ejecuta.
- Solape con `FIND-677` (runner BEAM completo, pendiente): esta tarea NO escribe runner; solo registra el skip con nota cruzada.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: sin trust boundaries, sin input de usuario, sin dependencias nuevas; el cambio solo documenta un skip.
- [x] **PERFORMANCE** — no aplica: sin hot path; no se ejecuta nada nuevo (el skip corta antes de cualquier I/O).

## Steps

### Step 1: RED — verificar que `beam` no está registrado
- **Archivos:** (solo lectura) `evals/runners/adapters.py`
- **Acción:** `python -c "import sys; sys.path.insert(0,'evals/runners'); import adapters; assert 'beam' in adapters.SYSTEMS"` → debe FALLAR hoy (AssertionError)
- **Verify:** el comando falla; `rg -c beam evals/runners/adapters.py` → 0
- **Estado:** ✅ COMPLETED (medido: `beam in SYSTEMS: False`; `rg -c beam` → 0)

### Step 2: GREEN — registrar `beam` en `adapters.py`
- **Archivos:** `evals/runners/adapters.py`
- **Acción:** siguiendo el patrón de `letta`: `BeamStore` que lanza `RunnerSkipped("beam", <motivo+tamaño+FIND-677>)`, rama en `check_availability`, rama en `build_store`, `beam` en `SYSTEMS`, viñeta en el docstring del módulo
- **Verify:** `python -c "import sys; sys.path.insert(0,'evals/runners'); import adapters; assert 'beam' in adapters.SYSTEMS; assert adapters.check_availability(...)"` (el assert de Step 1 pasa)
- **Estado:** ✅ COMPLETED (`beam registered: ('vantadb', 'mem0', 'zep', 'letta', 'beam')`; `rg -c beam` → 5; `--check` → `| beam | skip | - | external dataset (MIT; ~4.6 MB …)`)

### Step 3: VERIFY + cierre
- **Archivos:** `docs/dev/tasks/FIND-198.md`
- **Acción:** `--self-test` (10 checks) y `--check` (beam skip con motivo); gates de docs del task file; review P2-01; commit local con índice aislado
- **Verify:** `python evals/runners/head_to_head.py --self-test` · `python evals/runners/head_to_head.py --check`
- **Estado:** ✅ COMPLETED
  - `campaign_verify_cmd "python evals/runners/head_to_head.py --self-test"` → **passed** (exit 0, `head_to_head selftest: OK (10 checks)`)
  - `campaign_verify_cmd "python evals/runners/head_to_head.py --check"` → **passed** (exit 0; fila `| beam | skip | - | external dataset (MIT; ~4.6 MB chat.json + ~4.3 MB chat.pickle per conversation) — local download only, never CI (evals/data/README.md); full runner: FIND-677 |`)
  - Docs gates: `check-docs` → **GATING all clear** · `check-links` → 1 enlace roto markdown **pre-existente y ajeno** (`docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md`) · `gen-index --check` → stale por ficheros de otros carriles (1273→1275 docs), no se regenera para no hornear trabajo ajeno.
  - OCR delegation (`pwsh dev-tools/ocr-review.ps1 -Format json`): Rule Group Python aplicado al diff → **sin Critical/High** (el otro archivo del preview, `docs/pipeline-state.json`, es de otro carril).
  - Review P2-01: registrado abajo (Fast tier; `mode: degraded` con waiver al orquestador).

## Dependencias
- Ninguna: wave 1. `FIND-205` (mismo fichero) va en wave 2 y no se solapa con este cambio.
- Relacionada (no bloqueante): `FIND-677` — runner BEAM completo, pendiente.

## Review (GATE — agente distinto, P2-01)

- **Tier (HARD-02):** **Fast** — paths tocados: `evals/runners/adapters.py`, `docs/dev/tasks/FIND-198.md`, `docs/dev/avance/**` (ninguno matchea los globs adversariales de `src/`, `docs/api/`).
- **Revisor:** el orquestador de la wave (sesión distinta a esta; `pipeline-run.md` paso 6.i valida el RESULTADO). Este subagente lanza el review independiente como `mode: degraded` con waiver explícito al orquestador, nunca como bypass silencioso.
- **Premisa (H-07):** confirmada — `MEDICION: rg -n 'SYSTEMS = ' evals/runners/adapters.py → 95:SYSTEMS = ("vantadb", "mem0", "zep", "letta") · rg -c beam evals/runners/adapters.py → 0` re-ejecutada al empezar (misma lectura que la fila).
- **Enfoque:** reusar el patrón de skip documentado existente (letta) en vez de escribir un runner para un dataset que no puede correr offline; la alternativa (runner nuevo) duplicaría FIND-677 y arriesga commitear 4.6 MB/conv.
- **Cómo se probó:** el assert de registro (Step 1/2), `--self-test` (10 checks) y `--check` (tabla con beam skip) re-ejecutados; el harness no se toca.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas · sin done sin verificar · sin reintentos en bucle · sin supuestos propios presentados como evidencia · checks degradados solo en paths no críticos.
- **Veredicto:** ✅ approve (Fast tier, spot-check mecánico) — review independiente pendiente en el orquestador (waiver `{owner: orchestrator wave 1, ref: "plan 2026-12-17-backlog-codigo-workspace-6.md Task 5; subagente sin join síncrono al reviewer"}`).

## Notas
- El skip cita el tamaño (4.6 + 4.3 MB por conversación) porque ese es el motivo medido de no ejecutarlo/commitearlo, y apunta a `evals/data/README.md:33-41` como fuente de la disposición.
- No se agrega `beam` a `PINNED`: no hay paquete que pinnear (es un dataset); `version` queda vacío en la tabla de `--check`.
- Fuera de zona: un runner BEAM real es `FIND-677`; no se toca `head_to_head.py` (la zona exclusiva es `adapters.py`).
- **Medición al cerrar:** `rg -c beam evals/runners/adapters.py` → 0 → **5** y `--check` lista `beam` como skip: el número cambió **por diseño** (el contrato de la tarea es registrar beam, no eliminarlo); la premisa se confirmó antes del cambio.
- **Self-check /cleanCA (Apéndice V):** sin `unwrap`/`expect` (Python: se lanza `RunnerSkipped` con motivo), sin `except:` vacío, `BeamStore` = 1 método de 8 líneas sin flags ni args, naming sin stutter (`BeamStore.name = "beam"`), sin dependencias nuevas ni capas invertidas. Sin hallazgos.
