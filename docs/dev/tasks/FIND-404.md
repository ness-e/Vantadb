---
title: "FIND-404: fuzz/Cargo.lock versionado para fuzzing reproducible"
kind: task
status: completed
description: "El lockfile de fuzz deja de estar gitignored: regenerado (181 paquetes) y commiteado para que los builds de fuzz en CI sean reproducibles."
---

# FIND-404

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-12-backlog-codigo-rapido.md` (Task 1, wave 0)
- **Fuente:** fila `FIND-404` del Backlog
- **Esfuerzo:** 🟢 1h · **Prioridad:** 🟠 Media · **Tipo:** CI/tooling
- **Medición:** `git check-ignore -v fuzz/Cargo.lock` → `.gitignore:29` (exit 0, ignorado) · `git ls-files fuzz/Cargo.lock` → vacío (2026-12-12, Paso 0 del plan)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE, 2026-12-12)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, ci-cd-and-automation, doubt-driven-development, progreso, planning-and-task-breakdown, git-workflow-and-versioning, systematic-debugging (SDP del plan) + `.opencode/references/clean-code-clean-architecture.md` Apéndice V (leído completo el apéndice normativo) + `.opencode/rules/release-ci.md` leído. Subagente `vanta-chaos` lanzado y caído por `rate_limit_error` → fallback inline con gates (pipeline-run.md checklist pre-spawn).

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** `.github/workflows/certification.yml` corre los 4 targets con `cargo +nightly fuzz run` (`:1321`, `:1379`) — consumen el lock si está versionado.
- **La regla:** `.gitignore:29` `fuzz/Cargo.lock` con comentario de decisión histórica («secundario; churn del lockfile») — la fila FIND-404 declara que la reproducibilidad pasa a ser requisito.
- **Veredicto impacto:** mínimo. Quitar la regla + regenerar el lock; sin cambio de código ni de CI.

## Contrato

`git ls-files --error-unmatch fuzz/Cargo.lock` exit 0 y `git check-ignore fuzz/Cargo.lock` exit 1.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Regenerar el lock o commitear el existente en disco? | Regenerar: el de disco estaba desactualizado (`cargo metadata --frozen` → "cannot update the lock file"). `cargo generate-lockfile --manifest-path fuzz/Cargo.toml` → 181 paquetes; `cargo metadata` → exit 0. Por evidencia. |
| 2 | ¿Negación `!fuzz/Cargo.lock` o borrar la regla? | Borrar regla + su comentario histórico, reemplazados por la nota FIND-404. La negación perpetúa un patrón que ya no aplica. Por evidencia. |

## Invariantes de dominio

- **A preservar:** el resto de `.gitignore` intacto; el lock es el generado por Cargo (nunca edición manual).
- **Deuda:** ninguna nueva. El churn futuro del lock es el coste aceptado de la reproducibilidad (decisión de la fila).

## Deuda técnica (Regla 6)

Sin deuda nueva; se retira una excepción de reproducibilidad.

## Steps

1. ✅ Localizar la regla (`git check-ignore -v` → `.gitignore:29`) y el canal de CI (`cargo +nightly fuzz run`).
2. ✅ Regenerar el lock y verificar resolución (`cargo metadata` exit 0).
3. ✅ Quitar la regla de `.gitignore` (con su comentario).
4. ✅ Verificar contrato + commit local vía `git-commit-isolated.ps1`.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ · task file sync ✅ |
| **Commit** | conventional commit · fila retirada del Backlog · avance registrado |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (sesión fresca, read-only) — 2026-12-12, tras la pausa por rate limit del proveedor.
- **Veredicto:** ✅ APPROVE — contrato re-ejecutado (ls-files exit 0, check-ignore exit 1, `cargo metadata --locked` exit 0); regla única retirada (ningún otro patrón ignora el lock); lock generado por Cargo y consistente (182 bloques = 181 deps + raíz); zona del commit limpia.

## Notas

- El lock anterior en disco (72 KB, v4) estaba desactualizado contra `fuzz/Cargo.toml`; el regenerado fija 181 paquetes a las versiones latest compatibles del índice.
