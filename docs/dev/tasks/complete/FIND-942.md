---
title: "FIND-942: el fmt del pre-commit solo juzga los ficheros stageados"
kind: task
status: completed
description: "El gate cargo-fmt del pre-commit (yaml y fallback) corría sobre el árbol entero: el WIP sin formatear de otro carril bloqueaba cualquier commit. Ahora es rustfmt por fichero stageado (pass_filenames), mismo idioma que fmt-range.ps1."
---

# FIND-942

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md` (Task 7, wave 0)
- **Fuente:** fila `FIND-942` del Backlog
- **Esfuerzo:** 🟡 1-2h · **Prioridad:** 🟠 Alta · **Tipo:** Hooks/CI local
- **Medición:** `.githooks/pre-commit` fallback `:123 cargo fmt --all -- --check` (árbol completo) y yaml `cargo-fmt` con `pass_filenames: false` (2026-12-13); la fila midió 6 intentos bloqueados el 2026-12-01
- **Estado:** ✅ COMPLETED (review degradado con waiver del owner, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md. Ejecución inline (fallback de proveedor); review fresco al cierre.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** todo commit en este checkout pasa por el shim `.githooks/pre-commit` → `pre-commit-config.yaml`.
- **El contraste:** el pre-push ya acotó su fmt al rango con `dev-tools/fmt-range.ps1` (FIND-760) por el mismo defecto.
- **Veredicto impacto:** bajo; cambia el alcance de un gate, no su veredicto sobre lo propio. Clippy sigue siendo de crate entero (fuera de alcance, ya cerrado para nextest en FIND-938).

## Contrato

Con WIP ajeno sin formatear en el árbol, el gate `cargo-fmt` pasa sobre un fichero stageado bueno y falla solo si el stageado está mal formateado.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Per-fichero con rustfmt o `cargo fmt` con paths? | `rustfmt --edition 2021 --check` por fichero stageado (`pass_filenames: true`): es el idioma que ya usa fmt-range.ps1 y no existe un modo de `cargo fmt` por lista de ficheros. Edición 2021 verificada en raíz y standalone. Por evidencia. |
| 2 | ¿Fallback sin el binario pre-commit? | Mismo criterio: bucle rustfmt sobre los `.rs` stageados (captura de salida + exit code del loop), nunca `cargo fmt --all`. Por evidencia. |

## Invariantes de dominio

- **A preservar:** un fichero stageado mal formateado sigue bloqueando (negativo probado); sin rustfmt el fallback lo dice en voz alta y no verifica.
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6)

Sin deuda nueva; se paga la cuarta puerta del defecto de árbol completo.

## Steps

1. ✅ Yaml: `cargo-fmt` pasa a `rustfmt --edition 2021 --check` con `pass_filenames: true`.
2. ✅ Fallback del shim: bucle rustfmt sobre `STAGED_RS` con veredicto por exit code; comentarios de trade-off actualizados (clippy sigue viendo el árbol).
3. ✅ Verificar: `bash -n` OK · `pre-commit run cargo-fmt --files src/connection_pool.rs` → Passed con WIP ajeno en el árbol · sonda con formato malo → FAIL exit 1 · sonda eliminada.
4. ✅ Post-review (ronda 1): `--config skip_children=true` en ambos sitios (sin esto, un fichero con `mod` re-juzga todo su subárbol: `src/lib.rs` arrastraba 295 ficheros); fallback reescrito a `if ! VAR=$(…)` (bajo `set -e` la asignación bare abortaba en silencio antes del veredicto y se saltaba 3 gates); `fuzz/` y `vantadb/native/` excluidos del hook (workspaces anidados que el `cargo fmt` raíz/CI no cubren; 2 ficheros con drift pre-existente solo-local).

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (pasa con WIP ajeno, falla con sonda mala) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only, sesión `ses_d9103ed0cffekIKRbG7ngEfVV0`) — 2026-12-13.
- **Premisa (H-07):** confirmada por reproducción controlada en crate temporal (hermano sucio bloquea `cargo fmt`, no bloquea el per-fichero).
- **Enfoque:** correcto en el idioma (per-fichero), incompleto en 3 bordes: (R1) `mod` arrastra subárboles sin `skip_children`; (R2) `set -e` mata la rama de error del fallback (bloqueo silencioso + 3 gates salteados); (R3) 2 ficheros fuera del scope CI quedarían en rojo solo-local.
- **Cómo se probó:** crate controlado + sonda por `--files` (pasa/falla) + barrido de los 777 `.rs` por fichero.
- **Veredicto:** ronda 1 🔴 CHANGES REQUIRED (R1/R2/R3). Fixes aplicados el 2026-12-13; confirmación no ejecutada: el proveedor cortó los subagentes («Free usage limit reached», sesión `ses_d90f7fde9ffeMqecu7FN0eCv05`); cierre degradado con waiver único del owner (question 2026-12-13) + auto-revisión inline de los 3 Required (skip_children en ambos sitios, `if !` bajo `set -e`, exclude de anidados) verificados por comando (`bash -n`, pre-commit sobre `src/lib.rs` Passed, sonda negativa FAIL).

## Notas

- El hook en sí exige que su config esté stageada cuando se commitea cualquier otra cosa (guard del propio shim): este commit la incluye y desbloquea el cierre de FIND-947 que estaba en vuelo.
