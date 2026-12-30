---
title: Los checkpoints de tarea son API de host por decisión, no código muerto
kind: task
description: "TaskCheckpointManager no tiene consumer in-repo: el pipeline ya recupera con su marca de consolidación, el cursor L1 y retry por tarea, así que un segundo mecanismo de resume sería redundante. Se declara API de host con el contrato de reanudación ya pineado por tests/task_checkpoint.rs."
id: FIND-288
status: completed
plan: docs/dev/plans/2026-12-04-correcciones-lote.md
---

# FIND-288 — checkpoints de tarea: API de host declarada, sin cableado especulativo

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `rg -n "TaskCheckpointManager::new" vanta-memory/src --glob '!**/task_checkpoint.rs'` → **0** (exit 1, sin salida); `rg -n "TaskCheckpointManager\b" vanta-memory/src --glob '!**/task_checkpoint.rs'` → **1** (el re-export en `utils/mod.rs:39`)
- **Contrato:** `cargo nextest run --profile audit -p vanta-memory -E 'binary(task_checkpoint)' --build-jobs 4` → **10/10** ✅ (incluye `resume_after_interruption_does_not_repeat_completed_steps`, Fjall close/reopen)
- **Origen:** Backlog `FIND-288` (MEMG-20, Task 43 · Step 3 2026-10-05)
- **SDP:** base-only (Rust core/memory) + `systematic-debugging`, `test-driven-development`

## Premisa verificada contra HEAD

| Afirmación | Medición | Veredicto |
|---|---|---|
| «API entregada + tests» | `utils/task_checkpoint.rs` (begin/advance/complete/fail/load/delete) + 10 tests, uno con Fjall reopen | **confirmada** |
| «no hay consumer in-repo» | `rg "TaskCheckpointManager::new"` fuera del módulo → 0; sólo la definición, el re-export y el test de integración | **confirmada** |
| «las tasks del pipeline son single-pass» | **impreciso**: L1 corre dos fases LLM (extract → dedup) y L3 dos (persona → context assembly) | **refutada (matizada)** — el motivo real es que el pipeline ya recupera por su cuenta (`mark_l0_consolidated` + cursor L1 + retry/requeue por tarea): un segundo mecanismo de resume sería redundante |

## Spec

| Decisión | Valor | Justificación |
|---|---|---|
| ¿Cablear al pipeline? | **No** | El pipeline ya tiene recuperación propia (`mark_l0_consolidated` + cursor L1 + retry/requeue): cablear el checkpoint añadiría un segundo mecanismo de resume y un modo de fallo (checkpoint stale) sin demanda |
| Cierre elegido | **declarar API de host + apuntar al test de reanudación** | La fila ya trae la acción canónica («sin acción de código mientras no haya host») y el contrato ya existía: faltaba decirlo en el módulo y en la tabla de primitivas |
| Qué NO se toca | tipos, namespace `task_checkpoints`, semántica at-least-once | Ya están especificados y probados |

## Impacto mapeado (Regla 0)

- **Leídos completos:** `vanta-memory/src/utils/task_checkpoint.rs` (doc de módulo +
  declaraciones), `vanta-memory/tests/task_checkpoint.rs` (10 tests),
  `vanta-memory/src/utils/mod.rs:38-40`, `docs/api/VANTA_MEMORY.md:205-225`.
- **Referencias entrantes:** `utils/mod.rs` (re-export) y el test de integración. Nada más.
- **Blast radius:** doc del módulo + **dos** puntos de `docs/api/VANTA_MEMORY.md`
  (la fila `:216` de la tabla y la prosa `:598`), sin código de producción.

## Steps

- [x] DISCOVERY: premisa + confirmación de 0 consumidores
- [x] Declaración en el doc de módulo («No in-repo consumer (FIND-288)») + fila de la tabla → «Host API by decision (2026-12-06)»
- [x] VERIFY: `binary(task_checkpoint)` 10/10 · suite `-p vanta-memory` 787/787 · clippy 0 · fmt OK
- [x] Review P2-01 (`vanta-review`, contexto fresco)
- [x] Cierre: task file (sin commit: H-03)

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (contexto fresco, P2-01).
- **Premisa (H-07):** *sustancia confirmada, registro refutado*. Los 0 consumidores
  se confirmaron a nivel workspace; la `Medición:` original no reproducía su salida
  (el patrón `begin(|advance(` matcheaba métodos homónimos: 11 hits) y el contrato
  decía 8/8 cuando el binario tiene 10 tests. Ambos corregidos en este cierre.
- **Enfoque:** ¿es legítimo cerrar un hallazgo de "sin consumidor" con declaración
  + contrato ya existente? ¿O el cableado era barato y no especulativo?
- **Cómo se probó:** `binary(task_checkpoint)` → 10/10; `rg "TaskCheckpointManager::new"`
  fuera del módulo → 0; revisión del resume test (`executed == [2,3,4]`).
- **Ronda 1 — 🔴 changes-required (4 must, todos al task file/doc del módulo):**
  1. medición no reproducible → comando corregido a `TaskCheckpointManager::new` (0);
  2. contrato 8/8 → **10/10**;
  3. sección Review era un puntero → poblada con premisa/enfoque/prueba;
  4. cita "pre-mortem MEMG-20 #2 prohíbe wirear" no respaldada por la fuente
     (habla de alcance de lo construido, no de prohibición de cablear) → retirada;
     la razón verificable es la redundancia con la recuperación existente.
- **Low aplicados:** el "single-pass" era impreciso (L1 y L3 tienen dos fases) →
  matizado; el wiki ingest (`ingest/worker.rs`, crash deja `Processing`) queda
  nombrado como host futuro plausible; em-dash preexistente restaurado.
- **Alternativas evaluadas y descartadas:** cablear `advance` por capa en
  `MemoryTaskHandler::handle` (duplica `mark_l0_consolidated` + retry/reclaim),
  cablear el wiki ingest (exige idempotencia de `put_page` y re-adquisición de
  `Processing`; blast radius no declarado por la fila), borrar el módulo (API
  pública re-exportada con contrato pinneado).
- **Ronda 2 — 🔴 changes-required** (medición no reproducible, `TaskCheckpointManager\b`
  sin excluir el módulo → 6; contrato 8/8 → 10/10; frontmatter con la cita retirada;
  "8 tests" en dos líneas; `docs/api/VANTA_MEMORY.md` seguía diciendo «single-pass»)
- **Ronda 3 — ✅ APPROVE** (5 mediciones reproducidas por el revisor; barrido
  `single-pass` en código + doc publicado → 0 afirmaciones vivas; doc del módulo,
  frontmatter y `docs/api` dicen lo mismo).
- **No verificado por el revisor:** suite 787/787, clippy y fmt (auto-reporte);
  el pre-mortem #2 no tiene documento primario en el repo; OCR review no corrido.
- **Backlog:** la fila sigue `🟡 Pendiente` — se retira al cierre de wave (≤1
  escritor del Backlog por ventana).

## Deuda / fuera de alcance

- Wire `begin`/`advance`/`load` cuando exista un host con pasos internos. El
  candidato in-repo más plausible es el build de wiki ingest
  (`vanta-memory/src/ingest/worker.rs`: scan → chunk → extract → merge → complete):
  hoy un crash lo deja en `Processing` y `src/wiki/store.rs:162-181` sólo arranca
  desde `Pending`. Cablearlo exige diseñar idempotencia de `put_page` y
  re-adquisición con el mismo `run_id`; no es el alcance de esta fila. El resume
  tras compactación de contexto es del host (límite ya documentado en el módulo).
