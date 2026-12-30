---
title: "FIND-293: el loop del scheduler sobrevive a un pass que paniquea (test de punta a punta)"
kind: task
status: completed
description: "La suite existente probaba el crash sobre run_pass directo, no el loop real. Nuevo test con el scheduler spawneado: la primera extracción paniquea dentro de spawn_blocking (JoinError) y el loop sigue procesando trabajo nuevo en el tick siguiente."
---

# FIND-293

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-workspace.md` (Task 6, wave 1)
- **Fuente:** fila `FIND-293` del Backlog
- **Esfuerzo:** 🟢 2-4h · **Prioridad:** 🟢 Nice-to-have · **Tipo:** Test
- **Medición:** loop en `vanta-memory/src/services/scheduler.rs:391` (`spawn_blocking` + rama `Err(join_error)` en `:422-427`); el test existente (`tests/scheduler_crash.rs`) solo ejercita `run_pass` directo (2026-12-13)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE en confirmación, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md (sesión). Ejecución inline; review fresco al cierre.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** `spawn_memory_scheduler` (loop de fondo del host, feature `http-server`).
- **El hueco:** WIRE-18 probó crash+restart sobre `run_pass`, y el reclaim de lease con reloj falso; nadie probaba que el LOOP sobrevive al `JoinError` y sigue tickando.
- **Veredicto impacto:** solo test nuevo (sin cambios de producción); si el loop resultara no sobrevivir, el test lo expondría.

## Contrato

Con el scheduler real spawneado (intervalo 50 ms), un runner que paniquea en su primera extracción no mata el loop: trabajo encolado después se procesa en un tick posterior.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Probar el loop con reloj real o falso? | Reloj real (`SystemClock`, el que usa el spawn) con polls por condición y deadlines (10-15 s): el loop usa `tokio::time::interval`, que el FakeClock no controla. Por evidencia. |
| 2 | ¿Reclamar la tarea paniqueada o procesar trabajo nuevo? | Trabajo nuevo (segunda sesión): prueba que el loop sigue vivo sin depender del lease de la tarea muerta (cuyo reclaim ya cubre el test existente). Por evidencia. |

## Invariantes de dominio

- **A preservar:** sin gate `http-server` el test no existe (cfg), la suite por defecto compila igual; el runner de recuperación existente se reusa tal cual tras el primer panic.
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6)

Sin deuda nueva; se paga cobertura del loop completo.

## Steps

1. ✅ `PanicOnceRunner`: paniquea en la primera extracción (hook determinista, sin timing) y delega el resto a `RecoveryRunner`.
2. ✅ Test `scheduler_loop_survives_panicked_pass_and_processes_next_tick`: spawn real, panic confirmado por flag, segunda sesión procesada por poll con deadline, shutdown limpio.
3. ✅ `cargo nextest run -p vanta-memory --features http-server --test scheduler_crash` → 3 passed (1.1 s).

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (3/3 en el fichero) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only) — 2026-12-13.
- **Premisa (H-07):** confirmada — el loop con `spawn_blocking` (`scheduler.rs:391`) y la rama `Err(join_error)` (`:422-427`) existen; la suite previa solo probaba `run_pass` directo.
- **Enfoque:** correcto (el panic ocurre dentro de la extracción en el pass; polls por condición con deadlines, sin sleeps fijos), pero los imports del test rompían la compilación SIN feature `http-server` (E0432 en la corrida default del crate).
- **Cómo se probó:** revisor re-ejecutó `cargo nextest run -p vanta-memory --features http-server --test scheduler_crash` → 3 passed; y `--no-default-features` → E0432 (el hallazgo).
- **Veredicto:** ronda 1 🔴 CHANGES-REQUIRED (gatear imports por `#[cfg(feature = "http-server")]` + corregir la frase falsa del invariante). Fixes aplicados el 2026-12-13 (imports gateados, assert de `pending_count()==1` mid-pass); verificación propia: con feature 3/3, sin feature 2/2. Confirmación ✅ APPROVE (sesión `ses_d8dccac47ffe87hk8yjJ39Wsle`): sin feature 2/2 (sin E0432), con `http-server` 3/3, invariante del task file ahora cierto; premisa re-confirmada (spawn_blocking + rama Err presente).

## Notas

- El test corre solo con `--features http-server` (gate del propio `spawn_memory_scheduler`); sin la feature la suite compila sin él.
