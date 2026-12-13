---
title: "FIND-940: el guard distingue cancelled de infraestructura de cancelación provocada"
kind: task
status: completed
description: "Un job cancelado porque GitHub nunca le asignó runner encendía el required rojo igual que un skip. El guard ahora consulta los steps del job vía API: sin steps es infra (verde con aviso), con steps es provocada (rojo), y sin respuesta de la API sigue fail-closed."
---

# FIND-940

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-workspace.md` (Task 2, wave 0)
- **Fuente:** fila `FIND-940` del Backlog
- **Esfuerzo:** 🟡 2-3h · **Prioridad:** 🟠 Alta · **Tipo:** CI
- **Medición:** guard `Tests Executed` en `.github/workflows/ci-rust.yml:1112`, lógica `success|failure` como ejecutado en `:1186` pre-fix (2026-12-13); el `cancelled` por pool de macOS es la medición de la fila sobre el run `f7adc6166`
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE ronda 2, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md (sesión). Ejecución inline; review fresco al cierre si la cuota lo permite.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** el guard es required en el ruleset (`:1103`): su rojo bloquea merges, su verde los deja pasar.
- **El defecto:** todo resultado distinto de `success|failure` (incl. `cancelled` por pool caído sin runner asignado) caía en el mismo saco que un skip deliberado (FIND-787).
- **Veredicto impacto:** bajo y acotado al step del guard; la rama de skip legítimo por rust-scope no se toca.

## Contrato

Una suite `cancelled` con 0 steps reportados por la API se reporta como infra (warning) sin encender el required; una `cancelled` con steps, un `skipped` o una API caída siguen en rojo fail-closed.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Dónde se distingue infra de provocado? | En la propia corrida del guard, vía `gh api .../actions/runs/<id>/jobs`: job sin steps = nunca tuvo runner (infra); con steps = arrancó y fue cancelado (concurrencia/humano) → rojo. Sin respuesta de la API se trata como provocado (nunca verde por silencio). Por evidencia (contrato de la fila). |

## Invariantes de dominio

- **A preservar:** el propósito FIND-787 intacto (un skip nunca satisface el required); upstream frena antes que las suites, igual que antes.
- **Deuda pendiente:** ninguna. La corrida real que lo confirme en GitHub es la primera noche con pool caído tras este cambio (no reproducible localmente; la lógica se probó simulada).

## Deuda técnica (Regla 6)

Sin deuda nueva; el guard gana un diagnóstico que ya existía en la anotación del job.

## Steps

1. ✅ Rama `cancelled` en el bucle de suites: consulta de steps vía API, split infra/provocado, resumen final con categoría propia.
2. ✅ `GH_TOKEN` cableado en el step (la API lo requiere).
3. ✅ Verificar: simulación bash con `gh` stubeado — 6 casos correctos (ok, pool→verde infra, provocado→rojo, ambos pool→verde, API caída→rojo, skipped→rojo) · YAML parseado · diff acotado al guard.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (simulación de los 6 casos + YAML válido) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only) — 2026-12-13.
- **Premisa (H-07):** confirmada por API real (run `f7adc6166`: job macOS cancelled con 0 steps; el rojo era del guard).
- **Enfoque:** correcto y fail-closed en todas las ramas dudosas, pero (a) faltaba `actions: read` en los permisos del job para la consulta nueva y (b) `steps==0` no discrimina un run ENTERO cancelado (mismo shape) — el gate ahora exige además `run.conclusion != cancelled`.
- **Cómo se probó:** 8 invocaciones del revisor (YAML parseado; actionlint colgado en su sesión también) + simulación propia 6/6 casos con el gate nuevo.
- **Veredicto:** ronda 1 🔴 CHANGES-REQUIRED (R1 permisos, R2 discriminación por conclusión). Fixes aplicados el 2026-12-13; confirmación ronda 2 cazó que `run.conclusion` es null mientras el guard corre (vive dentro de la cancelación): gate reemplazado por conteo en banda (`cancelled_count < 3`), verificado con simulación de 6 casos. Confirmación ronda 2 ✅ APPROVE (sesión `ses_d8ea89028ffeEngekqatin7G3x`): YAML parsea, `run_conclusion` eliminado (0 ocurrencias), simulación de 9 casos del revisor correcta; observación no bloqueante: un run cancelado tras terminar ≥1 suite sigue leyendo GREEN (sin señal in-band; riesgo residual bajo porque las suites canceladas son required checks).

## Notas

- `actionlint` directo se colgó en este host durante la sesión (proceso zombie ajeno, ya terminado); el YAML se verificó con parseo Python y el hook de commit corre su propio actionlint con techo de 60 s.
