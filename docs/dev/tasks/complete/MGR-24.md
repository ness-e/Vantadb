---
title: "MGR-24: PI-3 trazabilidad bug-fix + minería de patrones (cierre)"
kind: task
status: completed
description:
  "Spec restaurada al árbol desde 542b352a0 + addendum §8 con re-medición contra HEAD (tested_by y
  bugfix tools ya existen; linker e history no) y evaluación de
  LinkFormer/LinkAnchor/KGCompass/EALink con orden de implementación. Cierre como
  investigación+spec."
---

# MGR-24

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-12-backlog-js-indexer.md` (wave 3)
- **Fuente:** fila `MGR-24` del Backlog (PI-3) + spec histórica
  `542b352a0:docs/dev/research/mgr-23-24-memoria-proyecto.md`
- **Esfuerzo:** 🟡 3-4d (investigación) · **Prioridad:** 🟡 · **Tipo:** Investigación/spec
- **Medición:** spec restaurada (132 líneas) + addendum §8 · `git cat-file -e 542b352a0:...` exit 0
  · `rg` de estado: `bugfix_record` en `skills.rs:203`, sin linker en `src/` · check-docs all clear
  · check-links 0
- **Estado:** ✅ COMPLETED (review degradado con waiver)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0

## Impacto mapeado (Regla 0)

- **Archivos leídos:** fila MGR-24 completa, spec histórica §3/§5/§7 (vía `git show`),
  `vantadb-mcp/src/skills.rs` (tools bugfix), estado de `tested_by` (FIND-1077).
- **Referencias entrantes:** `docs/index.md`/`llms.txt` (generados).
- **Veredicto impacto:** nulo en código. Es un cierre de investigación.

## Contrato

La spec §3 está en el árbol con el addendum §8 (estado medido + evaluación de opciones + orden), y
la fila sale del Backlog.

## Spec

| #   | Decisión             | Opciones (+tradeoff)                                                                             | Default | Resuelto                                                                                                                                                 |
| --- | -------------------- | ------------------------------------------------------------------------------------------------ | ------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Alcance del cierre   | A: restaurar spec + research refresh + Cierre MGR (el DoD de la fila) / B: implementar el linker | A       | ✅ decidido-por-evidencia: el tipo de la fila es "investigación + spec" y su DoD es spec+research+Cierre; la implementación es plan nuevo (patrón JS-02) |
| 2   | Restaurar el fichero | A: desde `542b352a0` (precedente mgr-22) / B: dejarlo solo en Notion                             | A       | ✅ decidido-por-evidencia: la spec es la fuente; sin árbol no hay nada que implementar después                                                           |

## Invariantes de dominio

- **A preservar:** MGR-23 (PI-2) sigue abierta por separado — este cierre no la toca aunque
  comparten fichero.
- **Comandos de verificación:** los del §Contrato y la Medición.
- **Deuda pendiente:** la implementación del linker (orden en §8.3 del spec restaurado).

## Deuda técnica (Regla 6)

Sin deuda nueva.

## Definition of Done

| Nivel       | Gate                                                                 |
| ----------- | -------------------------------------------------------------------- |
| **Task**    | Spec + research + Cierre MGR ✅ (DoD de la fila) · task file sync ✅ |
| **Commit**  | conventional commit (docs)                                           |
| **Release** | N/A (investigación)                                                  |

## Review (GATE P2-01)

- **Revisor:** **no ejecutado** como agente distinto (límite del proveedor). Auto-revisión
  degradada + waiver del owner.
- **Waiver:** `Eros (owner)`, ref: plan 2026-12-12 «ejecutar las 12 filas» (question).
- **Auto-revisión:** cada afirmación del addendum se midió (existencia de tools, ausencia de linker,
  tested_by); la evaluación de literatura usa las cifras de la propia fila/spec, no invenciones.
- **Veredicto:** ⚠️ DEGRADADO (aprobado por auto-revisión).

## Notas

- La dirección de `tested_by` entregada (test→código, FIND-1077) es inversa a la del diseño §3.2
  (código→test): el addendum lo declara.
