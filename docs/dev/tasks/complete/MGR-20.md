---
title: "MGR-20: Plan de adopción (3–5 design partners, modo seguro B6-A4)"
kind: task
status: completed
description: "Redacta docs/dev/research/mgr-20-adoption-plan.md enlazando el manual estratégico vigente (§C11, M6, L20, Anexo V) sin duplicarlo ni inventar usuarios beta. Incluye Cierre MGR y tabla explícita de evidencia owner-required."
id: MGR-20
---

# MGR-20: Plan de adopción (3–5 design partners)

## Metadata

- **Batch / Wave:** Batch 6, Wave 1 (modo seguro `B6-A4`)
- **Tier:** Fast
- **Fuente:** `docs/dev/plans/2026-12-21-batch-06-residuales-y-docs.md` (Task 11)
- **Estado:** ✅ COMPLETED (evidencia real de usuarios beta: `owner-required`)
- **Base medida:** rama `develop`, `HEAD` `b49cdca69` (2026-12-26)
- **Zona exclusiva:** `docs/dev/research/mgr-20-adoption-plan.md`, `docs/dev/tasks/MGR-20.md`

## Impacto mapeado (Regla 0)

- **Archivos leídos:**
  - `docs/dev/strategy/VantaDB_Manual_Estrategico_Unificado.md` (confirmado deprecado `GOV-05` 2026-12-22; redirige a `docs/business/manual-estrategico.md`)
  - `docs/business/manual-estrategico.md` (`L20` `:94`, `M6` `:145,207`, `§C11` `:454-472`, plantilla de outreach Anexo V `:1033`)
  - `docs/dev/research/mgr-18-meta-memory.md` (`:245-282`, patrón de `## Cierre MGR`)
- **Búsqueda de evidencia previa:** `rg -n "testimonio|usuarios en producción" docs` → sin usuarios reales ni tracking vivo documentado.
- **Veredicto de impacto:** nulo sobre código, runtime, CI o API pública. Solo documentación estratégica operativa y task file.

## Contrato

1. Crear `docs/dev/research/mgr-20-adoption-plan.md` enlazando `docs/business/manual-estrategico.md` (`§C11`, `M6`, `L20`, Anexo V) sin copiarlo, con `## Cierre MGR` y marcando explícitamente toda evidencia humana externa como `owner-required` (cero usuarios/testimonios fabricados, `B6-A4`).
2. Ejecutar `node scripts/docs/check-links.mjs`, `node scripts/docs/check-docs.mjs` y `node scripts/docs/gen-index.mjs --check` (sin editar `docs/index.md` manualmente; lo regenera `git-commit-isolated.ps1`).

## Spec

- **Entregable:** [`docs/dev/research/mgr-20-adoption-plan.md`](../research/mgr-20-adoption-plan.md)
- **Hallazgo H-02:** el plan apuntaba a `docs/dev/strategy/` (`VantaDB_Manual_Estrategico_Unificado.md`), que hoy es un puntero deprecado desde `GOV-05` (2026-12-22). El documento enlaza directamente la fuente canónica viva `docs/business/manual-estrategico.md`.

## Steps

1. Verificar punteros vigentes de `§C11`, `M6`, `L20` y Anexo V (`docs/business/manual-estrategico.md`). — ✅ completado.
2. Redactar `docs/dev/research/mgr-20-adoption-plan.md` con tabla fase→entregable, matriz `owner-required`, plantilla vacía de tracking y `## Cierre MGR` (Q1–Q5 y follow-ups). — ✅ completado.
3. Crear `docs/dev/tasks/MGR-20.md` y verificar gates documentales. — ✅ completado.

## Salidas literales verificadas

```text
> node scripts/docs/check-links.mjs
files scanned          : 1492 (1419 in scope)
internal links checked : 4761
broken markdown links  : 0 (budget 0)

> node scripts/docs/check-docs.mjs
documents            : 1492 (1419 non-archived)
GATING (fail -> 1)   : all clear
ORPHANS (informativo): docs/dev/tasks/FIND-1065.md, docs/dev/tasks/MGR-20.md

> node scripts/docs/gen-index.mjs --check
GEN_INDEX_EXIT=1 (stale solo por archivos nuevos aún no commiteados: docs/index.md, llms.txt; regenerado por git-commit-isolated.ps1 al commitear)
```

## DoD

| Criterio | Estado |
|---|---|
| `docs/dev/research/mgr-20-adoption-plan.md` creado (`kind: research`, `status: active`, `description` ≤ 400 chars) | Completado |
| Enlaza `docs/business/manual-estrategico.md` (`§C11`, `M6`, `L20`, Anexo V) sin duplicarlo | Completado |
| Cero usuarios beta, empresas, entrevistas ni testimonios inventados (`B6-A4`) | Completado |
| Evidencia externa marcada explícitamente como `owner-required` + `## Cierre MGR` | Completado |
| `check-links`, `check-docs`, `gen-index --check` ejecutados con salidas literales | Completado (`check-links` 0, `check-docs` `all clear`, `gen-index` solo stale por nuevos archivos) |
| `## Review` completada (`Tier: Fast`) | Completado (`APPROVE`) |

## Review

- **Tier:** Fast
- **Modo:** `fresh` (subagente `research` independiente)
- **Estado:** ✅ APPROVE
- **Revisor:** `P2-01 Batch Reviewer W1 Fast` (`ef5d0809-9dca-417d-9a77-69c5dad2784a`)
- **Veredicto:** APPROVE
- **Commit:** `b30e6e616` (local, sin push)
- **Notas:** Enlaza `docs/business/manual-estrategico.md` (`§C11`, `M6`, `L20`, Anexo V) sin duplicarlo, cero usuarios/testimonios inventados (`B6-A4`), todo externo `owner-required` y `## Cierre MGR` coherente.
