---
title: "FIND-942: el fmt del pre-commit solo juzga los ficheros stageados"
kind: task
status: active
description: "El gate cargo-fmt del pre-commit (yaml y fallback) corría sobre el árbol entero: el WIP sin formatear de otro carril bloqueaba cualquier commit. Ahora es rustfmt por fichero stageado (pass_filenames), mismo idioma que fmt-range.ps1."
---

# FIND-942

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md` (Task 7, wave 0)
- **Fuente:** fila `FIND-942` del Backlog
- **Esfuerzo:** 🟡 1-2h · **Prioridad:** 🟠 Alta · **Tipo:** Hooks/CI local
- **Medición:** `.githooks/pre-commit` fallback `:123 cargo fmt --all -- --check` (árbol completo) y yaml `cargo-fmt` con `pass_filenames: false` (2026-12-13); la fila midió 6 intentos bloqueados el 2026-12-01
- **Estado:** ⏳ IN PROGRESS (implementación + verify hechos; review P2-01 pendiente)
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

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (pasa con WIP ajeno, falla con sonda mala) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** pendiente — `vanta-review` (contexto fresco) al cierre; no pre-rellenar veredicto.
- **Veredicto:** ⏳ pendiente.

## Notas

- El hook en sí exige que su config esté stageada cuando se commitea cualquier otra cosa (guard del propio shim): este commit la incluye y desbloquea el cierre de FIND-947 que estaba en vuelo.
