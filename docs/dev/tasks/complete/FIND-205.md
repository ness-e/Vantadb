---
title: "FIND-205: fechar el claim «verificado» de Zep y documentar su límite"
kind: task
status: completed
description: "El adapter de Zep queda declarado como verificado por contrato con SDK fake el 2026-12-17 (no corrida viva), con su límite (ZEP_API_KEY + créditos) y los supuestos duros de la API documentados como límites a revisar si la API driftea"
tags: [evals, runners, zep, verification]
---

# FIND-205: fechar el claim «verificado» de Zep y documentar su límite

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 9, wave 2)
- **Fuente:** `docs/dev/Backlog.md:175` (`FIND-205`) · plan Task 9 (Paso 0 medido)
- **Esfuerzo:** 🟡 1d (Appetite 1d)
- **Prioridad:** 🟡 Media
- **Tipo:** Python (evals tooling) · Docs
- **Turns estimados:** 10
- **Medición:** `python evals/runners/head_to_head.py --check` → `zep | skip | 3.30.0 | needs ZEP_API_KEY (Zep Cloud; credits)` (re-ejecutada al cierre)
- **Creado:** 2026-12-17T16:27
- **last-synced:** 2026-12-17T16:35
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `evals/runners/head_to_head.py` (único importador: `PINNED`, `SYSTEMS`, `RunnerSkipped`, `build_store`, `check_availability`, `chunk_text`, `utc_now`; `adapters.ZepStore` en `_selftest:371,377`). `evals/runners/README.md` es citado por `adapters.py:17`, `docs/dev/avance/activo/operaciones.md:1470`, `docs/user/operations/BENCHMARKS.md:1911`, `README.md:320`, `README_ES.md:321` y los blog `head_to_head_*` |
| Callees | `evals/memory_harness.py` (contrato de store, reusado nunca forkeado); `zep_cloud.client`/`zep_cloud.types` vía `_import` perezoso; stdlib |
| Implicaciones | Sin cambio de comportamiento ni de API: solo docstring/comentario y README. No afecta tests, performance, serialización ni el contrato de store |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `evals/runners/adapters.py` (556 L), `evals/runners/head_to_head.py` (498 L), `evals/runners/README.md` (98 L)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `adapters.py` → `memory_harness` (`chunk_session_text`, `embed_batch`, `embed_one`, `has_fastembed`, `VantaStore`, `EMBED_DIMS`, `EMBED_MODEL`) + `zep_cloud`/`mem0` (perezoso) · `head_to_head.py` → `adapters`, `memory_harness`
- **Archivos que referencian a los editados (referencias entrantes):** `evals/runners/head_to_head.py:42-52,371,377` (único importador) · README citado en `adapters.py:17`, `docs/dev/avance/activo/operaciones.md:1470`, `docs/user/operations/BENCHMARKS.md:1911`, `README.md:320`, `README_ES.md:321`
- **Veredicto impacto:** bajo — cambios solo documentales; ningún símbolo público cambia de firma ni comportamiento

## Contrato

`python evals/runners/head_to_head.py --self-test` imprime `head_to_head selftest: OK (10 checks)` y `python evals/runners/head_to_head.py --check` sigue reportando `zep | skip | 3.30.0 | needs ZEP_API_KEY (Zep Cloud; credits)`; el doc del runner fecha el claim como **verificado por contrato con SDK fake el 2026-12-17** (NO corrida viva) y declara los supuestos duros de la API (4000 chars/msg con margen sobre 4096, 30 msgs/call, query 400) como límites a revisar si la API driftea.

## Spec (SDD)

Fase 1b: el cambio NO agrega símbolos públicos del producto (`ZepStore` es tooling de evals, no `pub fn`, tool MCP, endpoint ni método de binding). Decisiones del contrato re-definido, por evidencia:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde fechar el claim | A: docstring de `ZepStore` + README (fila y disposición) / B: solo README / C: solo adapter | A | ✅ decidido-por-evidencia (el Backlog cita `adapters.py` y el protocolo operativo vive en README; `adapters.py:17` ya enlaza README — un solo hecho, dos superficies del mismo doc del runner) |
| 2 | Cómo citar los límites duros | A: por nombre de constante (`ZEP_MAX_MSG_CHARS`, `ZEP_MAX_MSGS_PER_CALL`, `query[:400]`) / B: por número de línea | A | ✅ decidido-por-evidencia: las líneas driftan (FIND-198 ya movió el bloque y este cambio volvió a moverlas; medido al cierre 2026-12-17: constantes `:98-99`, query `:426`, digest del plan citaba `:93-94,410`) |
| 3 | Qué hacer con `≈790k créditos` | A: mantenerlo declarándolo estimación de orden de magnitud sin comando de re-cómputo / B: borrarlo / C: re-medirlo | A | ✅ decidido-por-evidencia: `rg -n "790k"` → solo `docs/dev/Backlog.md:175` y `evals/runners/README.md:93`; no hay script que lo compute y sin `ZEP_API_KEY` no se puede medir |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) el adapter Zep sigue mapeando el contrato `put/get/search/close` sin cambio de comportamiento; (2) nunca declarar «verificado» sin fecha ni presentar el contrato con mock como corrida viva; (3) no tocar el manejo de `ZEP_API_KEY` ni intentar correr sin ella; (4) `evals/memory_harness.py` no se toca.
- **Comandos de verificación:** `python evals/runners/head_to_head.py --self-test` → `OK (10 checks)` · `python evals/runners/head_to_head.py --check` → fila zep `skip | 3.30.0 | needs ZEP_API_KEY (Zep Cloud; credits)`
- **Deuda pendiente:** corrida viva de Zep (owner: `ZEP_API_KEY` + créditos). Sin deuda técnica nueva.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-205: …` |
| `lastAction` | Último step ✅ |
| `result` | `PARTIAL` ↔ ⏳ IN PROGRESS |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | `FIND-666` (siguiente fila del plan) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (solo documentación; no se introduce deuda nueva).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable cumplido: `--self-test` 10 checks + `--check` + doc fechada con límites |
| **Commit** | Commit atómico local con conventional commit, verificación mecánica, índice aislado |
| **Release** | N/A — tooling de evals, sin cambio user-visible de producto |

## Herramientas necesarias
- Terminal Python (`python evals/runners/head_to_head.py ...`)
- `rg` para la medición
- `campaign_verify_cmd` (nota: puede devolver `-1` por shell; en ese caso se registra el shell como verificación alternativa)

**Skills cargadas (SDP):** `campaign-executor`, `progreso` (base) · `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`, `doubt-driven-development` (lifecycle BUILD) · `documentation-skill` (Regla 3: se escriben `.md` bajo `docs/`). `frontend-ui-engineering` fue devuelta por el lifecycle BUILD pero no se carga: no hay UI/web en el scope.

## Investigation Notes

- `--self-test` check #5 (`head_to_head.py:368-397`) es exactamente el contrato Zep: skip sin key, chunking 9000→3 chunks ≤4000 lossless, metadata `session_id`, proyección list→primer elemento, `get` → None, fallback `uuid_`. Es la prueba que sostiene el claim «verificado por contrato».
- `--check` mide el pin instalado (`importlib.metadata.version('zep-cloud')` → `3.30.0`) y la ausencia de key → skip con motivo. No ejecuta nada.
- Líneas re-medidas 2026-12-17 al cierre (el digest del plan citaba las de antes de FIND-198, y este cambio volvió a desplazarlas): `PINNED["zep"]` `:93` · `ZEP_MAX_MSG_CHARS`/`ZEP_MAX_MSGS_PER_CALL` `:98-99` · `ZepStore` `:358-455` · skip sin key `:384-391` · `get` → None `:420-421` · `query[:400]` `:426` · availability `:539-543`.
- `≈790k créditos` y free tier 10k: sin comando de re-cómputo en el repo (`rg "790k"` → solo `Backlog.md:175` y `README.md:93`); es orden de magnitud estimado, no medido. La corrida viva es del owner.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: no toca trust boundaries, auth, datos ni dependencias; solo documenta límites de una API externa y el manejo existente de la key no cambia.
- [x] **PERFORMANCE** — no aplica: sin hot path; solo comentarios/README.

## Steps

### Step 1: Fechar el claim y documentar los límites duros en `ZepStore`
- **Archivos:** `evals/runners/adapters.py`
- **Acción:** ampliar el docstring de `ZepStore` con: (a) status fechado «verificado por contrato con SDK fake el 2026-12-17 (`head_to_head.py --self-test`, 10 checks); corrida viva pendiente de `ZEP_API_KEY` + créditos»; (b) lista de supuestos duros: `ZEP_MAX_MSG_CHARS` (margen sobre el límite de 4.096 chars/msg), `ZEP_MAX_MSGS_PER_CALL` (30/call), query truncada a 400 en `search` — a re-chequear contra la doc oficial si la API driftea.
- **Verify:** `python evals/runners/head_to_head.py --self-test`
- **Estado:** ✅ COMPLETED (`python -m py_compile evals/runners/adapters.py` → OK; `--self-test` → `head_to_head selftest: OK (10 checks)`)

### Step 2: Fechar el claim en el README del runner
- **Archivos:** `evals/runners/README.md`
- **Acción:** fila Zep de la tabla de sistemas → estado con la verificación fechada (contrato con mock, NO corrida viva); §Disposiciones → fechar el claim y declarar `≈790k créditos`/free tier como estimación de orden de magnitud sin comando de re-cómputo.
- **Verify:** `python evals/runners/head_to_head.py --check`
- **Estado:** ✅ COMPLETED (`--check` → `zep | skip | 3.30.0 | needs ZEP_API_KEY (Zep Cloud; credits)`; markdownlint con `.github/markdownlint-cli2.yaml` → 0 issues)

### Step 3: Verify final + re-medición + review + commit
- **Archivos:** `docs/dev/tasks/FIND-205.md`
- **Acción:** re-correr `--self-test` y `--check` (re-medición H-02), registrar §Review con veredicto de agente distinto, commit local con el helper aislado.
- **Verify:** `python evals/runners/head_to_head.py --self-test; python evals/runners/head_to_head.py --check`
- **Estado:** ✅ COMPLETED
  - `campaign_verify_cmd "python evals/runners/head_to_head.py --self-test"` → **-1** (`spawnSync pwsh ETIMEDOUT`; no es falla de código) → verificado por shell: `head_to_head selftest: OK (10 checks)`
  - `campaign_verify_cmd "python evals/runners/head_to_head.py --check"` → **passed** (exit 0; fila zep `skip | 3.30.0 | needs ZEP_API_KEY (Zep Cloud; credits)`)
  - Review P2-01: ✅ approve (`vanta-review`, contexto fresco)

## Dependencias
- FIND-198 (wave 1, mismo fichero) — ✅ COMPLETED (commits `c68422c3c`, `5facb7114`, `3bb6f0863`).
- FIND-206 (wave 3) depende de esta tarea (mismo fichero).

## Review (GATE — agente distinto, P2-01)

- **Tier (HARD-02):** **Fast** — paths tocados: `evals/runners/*`, `docs/dev/tasks/FIND-205.md` (ninguno matchea los globs adversariales de `src/`, `docs/api/`).
- **Revisor:** `vanta-review` (subagente, contexto fresco, sesión `ses_d7a4a9cf1ffe0btQS2ioiZNain`, distinto del implementador).
- **Premisa (H-07):** confirmada — el revisor re-ejecutó `python evals/runners/head_to_head.py --check` → `zep | skip | 3.30.0 | needs ZEP_API_KEY (Zep Cloud; credits)` y `--self-test` → `head_to_head selftest: OK (10 checks)`; `py_compile` → exit 0.
- **Enfoque:** correcto y mínimo: claim fechado en dos superficies que enlazan entre sí (`adapters.py:369-378` + `README.md:51,92-98`), estatus explícito «NOT a live run» / «NO es una corrida viva», supuestos duros citados por nombre de constante (resiste drift), `≈790k` declarado estimación sin comando de re-cómputo.
- **Cómo se probó:** re-runs del revisor: `rg -n "verificad" evals/runners/` → único hit `README.md:51` fechado; `rg -n "790k"` → solo `README.md:93`; constantes reales `:98`, `:99`, `:426` coinciden con el docstring; `git diff --stat` → `README.md` 10+/3−, `adapters.py` 11+ (hunk íntegro dentro del docstring de `ZepStore`, cero cambio de comportamiento).
- **Hallazgos del revisor:** 1 requerido de proceso (volcar este dictamen en §Review antes de COMPLETED — hecho) + 3 opcionales (refs de línea desactualizadas en este task file → corregidas; límite query 400 ausente en la fila del README → agregado; «(30/call)» → «≤30/call»). Sin anti-patrones: sin outputs inventados, sin scope creep, sin checks debilitados, `memory_harness.py` intacto.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas · sin clarificación saltada · sin done sin verificar · sin fallos ignorados · sin supuestos propios como evidencia · sin reintentos en bucle · pasos conectados al objetivo · checks de dinero/seguridad intactos · parada explícita · cobertura SDP verificada.
- **Veredicto:** ✅ approve (Fast tier; los 3 opcionales se aplicaron).

## Notas
- El alcance offline es fechar + documentar el límite; la corrida viva (key + créditos) es del owner y no se intenta acá.
- `≈790k créditos` no tiene comando de re-cómputo: se mantiene como orden de magnitud estimado, declarado.
- **Medición al cerrar (H-02):** `python evals/runners/head_to_head.py --check` → `zep | skip | 3.30.0 | needs ZEP_API_KEY (Zep Cloud; credits)` · **sin cambio** (la premisa se sostiene).
- **Self-check /cleanCA (Apéndice V):** cambio solo documental; sin `except:` vacío nuevo, sin args/flags nuevos, naming sin stutter, sin dependencias nuevas ni capas invertidas. Sin hallazgos.
- **Nota de cierre:** el claim en el task system (plan file / archivo a `complete/`) quedó bloqueado por el bug conocido del contador WIP (cuenta task files archivados: FIND-175/FIND-907/FIND-937 en `tasks/complete/`); el orquestador que asignó la tarea reconcilia el estado del plan.
