---
title: "FIND-947: una sola fórmula Homebrew tracked (Formula/vantadb.rb)"
kind: task
status: completed
description: "Había dos fórmulas tracked para el mismo producto (Formula/vantadb.rb y packaging/homebrew/vantadb.rb) con el mismo cuerpo. Queda Formula/ como canónica con la procedencia fusionada; la otra se elimina y el gate deja de leerla."
---

# FIND-947

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md` (Task 5, wave 0)
- **Fuente:** fila `FIND-947` del Backlog
- **Esfuerzo:** 🟡 1h · **Prioridad:** 🟡 Baja · **Tipo:** Packaging
- **Medición:** `git ls-files Formula/vantadb.rb packaging/homebrew/vantadb.rb` → ambas tracked (2026-12-13) · cuerpos idénticos salvo header (mismos 4 sha256, misma versión, mismo install/test)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE en confirmación, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md. Ejecución inline (fallback de proveedor); review fresco al cierre.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** `docs/dev/workflow/PUBLISH.md` bumpa manualmente `Formula/vantadb.rb` en cada release (item del checklist) — esa es la operativa viva.
- **El gate:** `scripts/docs/check-packaging-versions.mjs` leía ambas (cuando presentes) como fuentes separadas del grupo release.
- **Veredicto impacto:** mínimo; se elimina un duplicado cuyo cuerpo era byte-idéntico en lo ejecutable.

## Contrato

Exactamente una fórmula Homebrew tracked (`Formula/vantadb.rb`) y el gate de packaging verde sin leer el path eliminado.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Cuál es la canónica? | `Formula/vantadb.rb`: es la que bumpa el runbook de release (PUBLISH.md) y el layout que un tap sirve desde la raíz. La procedencia documentada de la otra se fusiona en su header. Por evidencia. |
| 2 | ¿Symlink o borrado? | Borrado: un symlink entre directorios no sobrevive igual en Windows ni en el tap; la fila acepta «o un symlink», y borrar con nota es lo auditable. Por evidencia. |

## Invariantes de dominio

- **A preservar:** versión y los 4 sha256 intactos (siguen describiendo v0.9.0 hasta que exista el próximo release); el gate sigue comparando release vs dev igual que antes.
- **Deuda pendiente:** ninguna. Las menciones históricas fechadas al path viejo (reviews/ADR) quedan como historia.

## Deuda técnica (Regla 6)

Sin deuda nueva; se elimina una fuente de verdad duplicada.

## Steps

1. ✅ Fusionar la procedencia (header) de `packaging/homebrew/vantadb.rb` en `Formula/vantadb.rb` (cuerpo ejecutable idéntico, sin tocar).
2. ✅ Eliminar `packaging/homebrew/vantadb.rb` (y su directorio).
3. ✅ Quitar la fuente `homebrew-packaging` del gate y actualizar sus comentarios.
4. ✅ Verificar: `node scripts/docs/check-packaging-versions.mjs` → `OK: release 0.9.0 · dev 0.10.0` exit 0 · referencias vivas al path viejo solo históricas.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (una fórmula + gate verde) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (rounds 1-2, contexto fresco, read-only; sesiones `ses_d910aca4effe0TE62eDCyihdme` y `ses_d91055cb5ffe3jf6RaQRZ7ykfO`) — 2026-12-13.
- **Premisa (H-07):** confirmada (ambas tracked pre-fix; cuerpo ejecutable idéntico 39/39 líneas no-comentario en las tres versiones).
- **Enfoque:** correcto — canónica `Formula/` (la que bumpa PUBLISH.md y sirve un tap), borrado sobre symlink; gate sigue cazando drift entre grupos.
- **Cómo se probó:** gate exit 0 + self-test 13/13 + drift sintético fail (re-ejecutado por el revisor).
- **Veredicto:** ronda 1 🔴 REQUEST CHANGES (procedencia auto-atribuida falsa en el header fusionado + puntero vivo a path borrado en avance/docs.md). Fixes `c5ae89b86`; confirmación ✅ APPROVE. Nit de rango (`:16-21` → `:17-22`) corregido en este cierre. Ruby no instalado: cuerpo byte-idéntico, riesgo de sintaxis nulo.

## Notas

- Ruby no está instalado en este host (`ruby -c` no ejecutable): el cuerpo de la fórmula no cambió (solo header), así que el riesgo de sintaxis es nulo por construcción.
