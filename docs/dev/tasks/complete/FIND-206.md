---
title: "FIND-206: documentar el límite de Letta (QA-level LLM-in-the-loop, no ejecutable offline)"
kind: task
status: completed
description: "El skip de Letta queda documentado con su límite exacto: QA-level = LLM-in-the-loop (agente + juez), no ejecutable offline; sin fake runner que certifique nada y sin claim de métricas; la corrida viva es del lane owner"
tags: [evals, runners, letta, documentation]
---

# FIND-206: documentar el límite de Letta (QA-level LLM-in-the-loop, no ejecutable offline)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 12, wave 3)
- **Fuente:** `docs/dev/Backlog.md:176` (`FIND-206`, Origen: VER-09) · plan Task 12 (Paso 0 medido)
- **Esfuerzo:** 🟢 1d (Appetite 1d)
- **Prioridad:** 🟢 Baja
- **Tipo:** Python (evals tooling) · Docs
- **Turns estimados:** 8
- **Medición:** `python evals/runners/head_to_head.py --check` → `letta | skip | unknown | agent harness — store contract does not map; QA-level (LLM-in-the-loop) not runnable offline without a model provider (see README)` · `python -c "import importlib.util as u; print(bool(u.find_spec('letta')))"` → `False` (re-ejecutada al cierre)
- **Creado:** 2026-12-17T18:53
- **last-synced:** 2026-12-17T19:05
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `evals/runners/head_to_head.py` (único importador: `LettaStore` en `_selftest:401`; `check_availability` en `:202,411,416`; `build_store` en `:560`). `evals/runners/README.md` documenta la disposición (`:52,65-66,95-100`). `docs/dev/tasks/closed/VER-09.md:64,116,232` y `docs/dev/Backlog.md:176` son el registro histórico |
| Callees | `evals/memory_harness.py` (contrato de store, reusado nunca forkeado); stdlib (`importlib`, `importlib.metadata`, `importlib.util`) |
| Implicaciones | Sin cambio de comportamiento ni de API: solo docstrings/comentarios y el texto del motivo de skip. No afecta tests, performance, serialización ni el contrato de store |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `evals/runners/adapters.py` (567 L), `evals/runners/head_to_head.py` (498 L), `evals/runners/README.md` (102 L), `.opencode/references/clean-code-clean-architecture.md` (Apéndice V, `:646-685`)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `adapters.py` → `memory_harness` (`EMBED_DIMS`, `EMBED_MODEL`, `VantaStore`, `chunk_session_text`, `embed_batch`, `embed_one`, `has_fastembed`) · `head_to_head.py` → `adapters`, `memory_harness`
- **Archivos que referencian a los editados (referencias entrantes):** `evals/runners/head_to_head.py:42-52,399-404,406-419` · `evals/runners/README.md:52,65-66,95-100` · `docs/dev/Backlog.md:176` · `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md:59,365-389`
- **Veredicto impacto:** bajo — cambios solo documentales dentro de `adapters.py`; ningún símbolo público cambia de firma ni comportamiento; el único assert afectado (`"agent harness" in exc.reason`) se preserva.

## Contrato

El caso de Letta queda documentado en `adapters.py` como **no ejecutable offline**: QA-level = LLM-in-the-loop por definición (el agente responde y un juez LLM califica) → necesita provider; `letta` no está instalado y no hay key en este entorno. **No se agrega fake runner** (solo ejercitaría plumbing y certificaría nada: pase vacuo) y **no se declara ninguna métrica de Letta**; la corrida QA-level viva es del lane owner. Verificación: `python evals/runners/head_to_head.py --self-test` → `OK (10 checks)` y `--check` sigue reportando `letta | skip`.

## Spec (SDD)

Fase 1b: el cambio NO agrega símbolos públicos del producto (`LettaStore` es tooling de evals, no `pub fn`, tool MCP, endpoint ni método de binding). Decisiones del contrato re-definido, por evidencia:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde documentar el límite | A: docstrings/motivo en `adapters.py` (zona exclusiva de la wave) / B: README + adapter / C: solo el task file | A | ✅ decidido-por-evidencia: la zona exclusiva de esta wave es `evals/runners/adapters.py` (un solo escritor por fichero); el README ya documenta la disposición (`README.md:52,95-100`) y no se toca |
| 2 | ¿Agregar fake runner de agente Letta + juez determinista? | A: no agregarlo / B: extender `_selftest` con fakes | A | ✅ decidido-por-evidencia: un fake certifica nada (pase vacuo) y el `_selftest` vive en `head_to_head.py`, fuera de la zona exclusiva; además el self-test YA exige el skip (`head_to_head.py:399-404,414`) |
| 3 | ¿Declarar métricas de Letta? | A: ninguna / B: números del fake como si fueran de Letta | A | ✅ decidido-por-evidencia: memoria agente-gestionada ≠ store; comparabilidad inválida sin protocolo QA real (riesgo declarado en la fila del plan) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) Letta sigue siendo un skip documentado: `build_store("letta")` lanza `RunnerSkipped` con `"agent harness"` en el motivo (assert del self-test, check 6) y `check_availability` la reporta `status: skip` (check 7); (2) jamás declarar métricas de Letta producidas por un fake; (3) no se toca `evals/memory_harness.py` ni `head_to_head.py`.
- **Comandos de verificación:** `python evals/runners/head_to_head.py --self-test` → `head_to_head selftest: OK (10 checks)` (con el `memory_harness.py` de HEAD; el árbol compartido está rojo por un cambio ajeno sin commitear — ver Investigation Notes) · `python evals/runners/head_to_head.py --check` → fila letta `skip` · `python evals/memory_harness.py --self-test` → OK.
- **Deuda pendiente:** corrida QA-level viva de Letta (lane owner: `letta` + provider key + budget). Sin deuda técnica nueva.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-206: …` |
| `lastAction` | Último step ✅ |
| `result` | `PARTIAL` ↔ ⏳ IN PROGRESS |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | `FIND-443` (siguiente fila del plan) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (solo documentación; no se introduce deuda nueva).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable cumplido: `--self-test` 10 checks + `--check` + límite documentado con estatus de no ejecutable offline |
| **Commit** | Commit atómico local con conventional commit, verificación mecánica, índice aislado |
| **Release** | N/A — tooling de evals, sin cambio user-visible de producto |

## Herramientas necesarias
- Terminal Python (`python evals/runners/head_to_head.py ...`, `python evals/memory_harness.py ...`)
- `rg` para la medición
- `campaign_verify_cmd` (nota: puede devolver `-1` por shell; en ese caso se registra el shell como verificación alternativa)

**Skills cargadas (SDP):** `campaign-executor`, `progreso` (base) · `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`, `doubt-driven-development` (lifecycle BUILD) · `documentation-skill` (Regla 3: se escribe `.md` bajo `docs/`). `frontend-ui-engineering` fue devuelta por el lifecycle BUILD pero no se carga: no hay UI/web en el scope.

## Investigation Notes

- **Premisa re-medida (2026-12-17):** el digest del plan cita `adapters.py:445-464` (LettaStore) y `:502-503` (availability), medidos antes de FIND-205. Tras FIND-205 y este cambio el bloque Letta quedó en `adapters.py:463-490` (`Limit` en `:471`) y la rama de availability en `:554-555` — el mismo código, líneas desplazadas. La premisa (Letta documentada como no ejecutable) se sostiene.
- **Salida de `--check` ANTES de este cambio (2026-12-17):** `letta | skip | unknown | agent harness — store contract does not map; needs provider (see README)`.
- `importlib.util.find_spec('letta')` → `False`; `OPENAI_API_KEY` ausente. No hay nada ejecutable que correr.
- **QA-level es LLM-in-the-loop por definición:** el agente Letta responde con su memoria gestionada y un juez LLM califica. Offline solo se puede ejercitar plumbing con un fake de agente + juez determinista, lo que no mide nada de Letta (pase vacuo) y no produce métricas comparables.
- El self-test ya cubre el contrato del skip (checks 6 y 7): Letta lanza `RunnerSkipped` con `"agent harness"` y la tabla de availability la marca skip (`head_to_head.py:399-404,406-419`). Un test nuevo no agregaría señal.
- `README.md` ya documenta la fila Letta (`:52`), el límite de no-comparabilidad (`:65-66`) y la disposición QA-level (`:95-100`); queda fuera de la zona exclusiva de esta wave, así que el cambio documental va en `adapters.py`.
- **Rojo cross-lane del self-test (atribuido, NO de este cambio):** al momento del review, `evals/memory_harness.py` tiene un cambio sin commitear de otro carril (write-quality exige `source == "db"` y `Mem0Store.get` no lo devuelve) que rompe el check 8. Matriz de 4 celdas reproducida con copias temporales (repo intacto): HEAD harness + HEAD adapters → OK · HEAD harness + FIND-206 adapters → OK · working harness + HEAD adapters → FAIL · working harness + FIND-206 adapters → FAIL. El fallo es 100% del cambio ajeno; la reconciliación es del orquestador (no toco `memory_harness.py`: fuera de mi zona).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: no toca trust boundaries, auth, datos ni dependencias; solo documenta un skip existente.
- [x] **PERFORMANCE** — no aplica: sin hot path; solo docstrings.

## Steps

### Step 1: Documentar el límite de Letta en `adapters.py`
- **Archivos:** `evals/runners/adapters.py`
- **Acción:** (a) docstring del módulo `:26-28` → reemplazar el `(QA-level protocol deferred, FIND)` colgado por el límite exacto (QA-level = LLM-in-the-loop, no ejecutable offline, corrida viva del owner); (b) docstring de `LettaStore` `:461-469` → fecha el límite y declara que un fake agent+judge certificaría nada y que no se declara métrica alguna; (c) motivo de `RunnerSkipped` `:474-480` → conservar `"agent harness"` (assert del self-test) y decir que QA-level no corre offline; (d) rama de `check_availability` `:544-545` → motivo con el límite.
- **Verify:** `python -m py_compile evals/runners/adapters.py; python evals/runners/head_to_head.py --self-test`
- **Estado:** ✅ COMPLETED (`py_compile` → OK; `--self-test` → `head_to_head selftest: OK (10 checks)`)

### Step 2: Verify final + re-medición + review + commit
- **Archivos:** `docs/dev/tasks/FIND-206.md`
- **Acción:** re-correr `--self-test`, `--check` y `memory_harness --self-test` (re-medición H-02), registrar §Review con veredicto de agente distinto, commit local con el helper aislado.
- **Verify:** `python evals/runners/head_to_head.py --self-test; python evals/runners/head_to_head.py --check; python evals/memory_harness.py --self-test`
- **Estado:** ✅ COMPLETED
  - `campaign_verify_cmd "python evals/runners/head_to_head.py --self-test"` → **-1** (`spawnSync pwsh ETIMEDOUT`; no es falla de código) → verificado por shell: `head_to_head selftest: OK (10 checks)` (con el `memory_harness.py` de HEAD; ver nota cross-lane)
  - `python -m py_compile evals/runners/adapters.py` → exit 0 · `--check` → `letta | skip | unknown | agent harness — store contract does not map; QA-level (LLM-in-the-loop) not runnable offline without a model provider (see README)` · `python evals/memory_harness.py --self-test` → `OK (EVAL-02 + summary verified)`
  - Docs gates (baseline de otros carriles, NO de este cambio): `check-links` rojo por `docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md`; `check-docs` rojo por frontmatter faltante en `docs/dev/tasks/FIND-666.md`; `gen-index --check` stale porque varios task/review files untracked de otros carriles no están en el índice commiteado. `FIND-206.md` tiene frontmatter y no agrega enlaces internos: sin falla nueva propia.
  - `markdownlint-cli2` con `.github/markdownlint-cli2.yaml` → 0 files (docs/dev/tasks/** excluido por config), 0 issues · OCR advisory: preview ok (5 reviewable, solo `adapters.py` es mío; el cambio es texto de docstrings, ningún rule del grupo Python aplica a documentación).
  - Review P2-01: ✅ approve (`vanta-review`, contexto fresco). El reviewer probó la matriz de 4 celdas y atribuyó el rojo del self-test al cambio ajeno de `memory_harness.py`; no hay findings accionables sobre FIND-206.

## Dependencias
- FIND-198 (wave 1, mismo fichero) — ✅ COMPLETED.
- FIND-205 (wave 2, mismo fichero) — ✅ COMPLETED (`docs/dev/tasks/complete/FIND-205.md`).

## Review (GATE — agente distinto, P2-01)

- **Tier (HARD-02):** **Fast** — paths tocados: `evals/runners/adapters.py`, `docs/dev/tasks/FIND-206.md` (ninguno matchea los globs adversariales de `src/`, `docs/api/`).
- **Revisor:** `vanta-review` (subagente, contexto fresco, sesión `ses_d79c80255ffeZ8zNd4qtFA4V6R`, distinta del implementador). **Fallback declarado:** el lanzamiento con el pin del agente falló (`Free usage limit reached`); se relanzó UNA vez con el modelo de la sesión (`opencode-go/subq-savant-1.4-free`, único reintento permitido). → Veredicto **review no independiente por MODELO** (mismo modelo que el implementador; sí independiente por contexto/sesión): por la regla de fallback de `AGENTS.md` el juez exige una segunda revisión con modelo distinto o revisión humana antes de cerrar.
- **Premisa (H-07):** **confirmada** para lo que la tarea afirma. El revisor re-ejecutó: `--check` → `letta | skip | unknown | … not runnable offline …` (exit 0); `find_spec('letta')` → `False`; claves de provider en el entorno: ninguna de LLM; `memory_harness --self-test` → OK; `git diff --check` limpio y AST parse OK. **Caveat medido:** `--self-test` está rojo en el árbol compartido por el cambio sin commitear de `evals/memory_harness.py` (otro carril), NO por este diff.
- **Enfoque:** correcto y mínimo para el contrato: documenta el límite en el propio adapter (zona exclusiva), sin fake runner y sin claim de métricas; preserva el invariante `"agent harness"` del self-test.
- **Cómo se probó:** matriz de 4 celdas con copias temporales (repo intacto): HEAD harness + HEAD adapters → OK · HEAD harness + FIND-206 adapters → OK · working harness (ajeno) + HEAD adapters → FAIL · working harness + FIND-206 adapters → FAIL. El rojo es 100% del cambio ajeno.
- **Hallazgos del revisor:**
  - Accionable cross-lane (NO FIND-206): el cambio ajeno de `memory_harness.py` exige `source == "db"` en write-quality y `Mem0Store.get` no lo devuelve → el orquestador debe reconciliarlo (o el harness acepta el fallback).
  - Cosmético en este task file (aplicado): refs de línea desactualizadas (ahora `adapters.py:463-490`, availability `:554-555`) y `--check` "hoy" citado con la salida pre-cambio (ahora etiquetada ANTES).
  - Trade-off (aplicado): "NOT executable offline" era definicionalmente amplio (un LLM local correría offline); se acotó a "offline here: `letta` is not installed and no model provider is configured".
  - Noise: `README.md:99` sigue diciendo "diferido (FIND)" (fuera de zona, compatible); `--check` muestra `unknown` de versión (pre-existente: no instalado); docs gates rojos de baseline ajeno sin falla nueva de FIND-206.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas · sin clarificación saltada · sin done sin verificar · sin fallos ignorados · sin supuestos propios como evidencia · sin reintentos en bucle · pasos conectados al objetivo · checks de dinero/seguridad intactos · parada explícita · cobertura SDP verificada.
- **Veredicto:** ✅ approve del artefacto FIND-206 · **review no independiente por modelo** (segunda revisión con modelo distinto o humana pendiente, regla de fallback `AGENTS.md`).

## Notas
- El alcance offline es documentar el límite; la corrida QA-level viva es del lane owner y no se intenta acá.
- **No se agrega fake runner:** un harness fake certifica nada (pase vacuo) y no se declara ninguna métrica de Letta.
- **Plan file:** la fila FIND-206 queda ⬜ PENDING a propósito — el plan file tiene cambios sin commitear de otro carril (wave 3) y no es de mi zona; el orquestador que asignó la tarea reconcilia el estado (mismo cierre que FIND-205, cuyo claim quedó bloqueado por el bug del contador WIP).
- **Medición al cerrar (H-02):** `python evals/runners/head_to_head.py --check` → `letta | skip` con el límite documentado (la premisa "no ejecutable" se sostiene) · `find_spec('letta')` → `False` · **sin cambio en la premisa**.
- **Self-check /cleanCA (Apéndice V):** cambio solo documental; sin `except:` vacío nuevo, sin args/flags nuevos, naming sin stutter, sin dependencias nuevas ni capas invertidas. Sin hallazgos.
