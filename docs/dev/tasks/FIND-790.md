---
title: "FIND-790: los jobs de certificación dejan rastro ante fallo (if: always + pipefail)"
kind: task
status: active
description: "Light benchmarks y High density fallaban sin dejar log aprovechable: el upload de resultados solo corría en éxito y el `cargo bench | tee` no fijaba pipefail. Ahora los uploads corren siempre y un bench roto ya no queda enmascarado por tee."
---

# FIND-790

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md` (Task 9, wave 1)
- **Fuente:** fila `FIND-790` del Backlog
- **Esfuerzo:** 🟢 1-2h · **Prioridad:** 🟡 Media · **Tipo:** CI
- **Medición:** jobs en `.github/workflows/certification.yml:839` (Light) y `:950` (High density); uploads sin `if:` (default `success()`) y 14 pipelines `cargo bench | tee` sin `pipefail` (2026-12-13)
- **Estado:** ⏳ IN PROGRESS (implementación + verify hechos; cierre degradado con waiver)
- **Incógnitas (uphill):** 1 (causa última del `log not found` histórico: cancelación sin runner o expiración — fuera del control del repo) · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md. Ejecución inline; cierre degradado por cuota del proveedor (waiver único del owner).

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** job `analyze` (descarga ambos artefactos con continue-on-error tolerante y mergea parciales).
- **Defectos en el YAML:** (1) uploads gated por éxito → ante cualquier fallo de bench se perdían también los resultados parciales ya escritos por `tee`; (2) `cargo bench | tee` sin `pipefail` → el exit de tee (0) podía enmascarar un bench roto dejando el job verde sin números.
- **Veredicto impacto:** bajo; solo flags de steps en dos jobs.

## Contrato

Ante el fallo de un step de bench, los uploads de resultados corren igual (`if: always()`) y el step reporta el fallo real del bench (pipefail), con `actionlint` verde.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Arreglar la causa del `log not found` o el rastro? | El rastro: la causa última (cancelación sin runner / retención de logs de GitHub) no se controla desde el repo. Lo accionable en el YAML es que ningún fallo posterior al arranque pierda la evidencia parcial. Por evidencia. |

## Invariantes de dominio

- **A preservar:** `analyze` sigue tolerando artefactos ausentes (continue-on-error con CATEGORY); los nombres/paths de artefacto no cambian.
- **Deuda pendiente:** corrida CI no-bloqueante del modo `--against-tag` es de FIND-946; aquí solo se garantiza el rastro ante fallo.

## Deuda técnica (Regla 6)

Sin deuda nueva; se paga observabilidad perdida en certificación.

## Steps

1. ✅ `if: always()` en `Upload light results` y `Upload density results`.
2. ✅ `set -o pipefail;` en los 14 steps `cargo bench | tee` de ambos jobs.
3. ✅ `actionlint` exit 0 · diff acotado a 16 líneas (14 pipefail + 2 always).

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (actionlint + estructura) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** no ejecutado — cuota del proveedor agotada; cierre degradado con waiver único del owner (question 2026-12-13) + auto-revisión inline (diff revisado línea a línea; edición inicial con indentación rota detectada por actionlint y corregida antes del commit).
- **Veredicto:** ⚠️ DEGRADADO (auto-revisión inline).

## Notas

- Si un job nunca obtiene runner (cancelación en cola), GitHub no produce log y ningún YAML del repo lo puede evitar; el arreglo cubre todo fallo posterior al arranque.
