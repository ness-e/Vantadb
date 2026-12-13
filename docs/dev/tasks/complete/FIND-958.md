---
title: "FIND-958: version-sync --check en la batería readiness del pre-push"
kind: task
status: completed
description: "El gate de coherencia de versión corría solo en CI; un desfase de manifiestos viajó a GitHub y tumbó 10 checks. Agregado como gate version-sync (0.1 s) en dev-tools/readiness.ps1, con su id de skip en el hook."
---

# FIND-958

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md` (Task 2, wave 0)
- **Fuente:** fila `FIND-958` del Backlog
- **Esfuerzo:** 🟡 30 min · **Prioridad:** 🟠 Alta · **Tipo:** CI/hooks
- **Medición:** `rg -n 'sync-workspace-version' .githooks/pre-push` → exit 1 (ausente) · `node scripts/docs/sync-workspace-version.mjs --check` → `OK: All 21 manifests synchronized` en 0.1 s (2026-12-13)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md. Ejecución inline (fallback de proveedor); review fresco al cierre.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** `.githooks/pre-push` delega la batería no-Rust en `dev-tools/readiness.ps1` (primer gate del hook, con ids de skip).
- **La herramienta:** `scripts/docs/sync-workspace-version.mjs --check` ya existía y ya corría en CI (`.github/workflows/docs-gates.yml:359`).
- **Veredicto impacto:** mínimo; un gate más de 0.1 s en la batería existente, con skip id propio.

## Contrato

`dev-tools/readiness.ps1` incluye el gate `version-sync` y `.githooks/pre-push` acepta `SKIP=version-sync`; una corrida aislada del gate sale verde con su censo (21 manifiestos).

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Dónde va el gate: hook directo o readiness.ps1? | En readiness.ps1: es el sitio único de la batería no-Rust del pre-push (el hook solo reenvía skips). Duplicar la invocación en el hook crearía dos fuentes. Por evidencia. |
| 2 | ¿Posición en la batería? | Segunda (tras gen-index): cuesta 0.1 s y el orden es cheapest-first con parada en el primer rojo. Por evidencia (medición propia). |

## Invariantes de dominio

- **A preservar:** los gates existentes y sus ids de skip no cambian; un gate nuevo usa el mismo idioma (`SKIP=<id>` en el hook, `-Skip` en el script).
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6)

Sin deuda nueva; se cierra la asimetría local/CI medida en el PR #295.

## Steps

1. ✅ Agregar gate `version-sync` a `readiness.ps1` (header, lista de skips, array de gates).
2. ✅ Registrar el id en `.githooks/pre-push` (comentario, loop de skips, mensaje de escape).
3. ✅ Verificar aislado: `pwsh dev-tools/readiness.ps1 -Skip <resto>` → `[2/7] version-sync ... ok 0.1s | OK: All 21 manifests synchronized with workspace version 0.10.0.` (la corrida completa para en gen-index por el árbol sin commitear de la sesión, ajeno a este gate).

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (gate verde aislado) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only, sesión `ses_d91169e1dffemwsL4GnQoCDGAP`) — 2026-12-13.
- **Premisa (H-07):** confirmada contra el padre (`d76e988f8^`: ausente en hook y readiness, presente solo en CI `:359`).
- **Enfoque:** correcto — una sola fuente (readiness), el hook solo reenvía skips; subject censado por el propio gate (21 manifiestos).
- **Cómo se probó:** corrida aislada `[2/7] version-sync ... ok` exit 0 (re-ejecutada por el revisor) + skip se nombra a sí mismo.
- **Veredicto:** ✅ APPROVE (0 Critical, 0 Required; nits no bloqueantes de orden/fecha del comentario).

## Notas

- El `--check` existente también es el que FIND-959 extiende a los locks standalone; ese cambio viajará solo (zona distinta).
