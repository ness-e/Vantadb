---
title: Reviews y auditorías - índice
kind: index
status: active
description: "Punto de entrada de los reviews de VantaDB. El único review vivo en el repo es REVIEW-UNIFICADO-2026-12-18.md; los 69 informes originales quedaron sintetizados ahí y migrados a Notion."
tags: [vantadb, reviews, index, audit]
---

# Reviews y auditorías — índice

> Pipeline que escribe en esta carpeta: `dev-tools/audit-all.ps1` (`$ReportDir`), prompt
> `audit-full.md` (escribe `audit-<mode>-<timestamp>.md`) y la skill `unified-review`.
> El registro canónico de qué fuente está viva está en
> [`docs/dev/avance/fuentes-vivas.md`](../avance/fuentes-vivas.md).

## Review unificado (lo único vivo en el repo)

| Fichero | Qué es |
|---|---|
| [`REVIEW-UNIFICADO-2026-12-18.md`](REVIEW-UNIFICADO-2026-12-18.md) | **Síntesis única** de los 69 reviews históricos: 1.338 afirmaciones validadas contra el código actual, deduplicadas y con estado (VIGENTE / RESUELTO / OBSOLETO / NO DETERMINABLE). Es la referencia actual; los informes originales están en Notion. |

## Informes originales (migrados a Notion)

**Notion › «Reviews 2026»** (dentro de «VantaDB Docs»):
<https://app.notion.com/p/401d04459756803ab32bc3af85dcdecd>

Los 69 `.md` que vivían en esta carpeta se migraron el 2026-12-18 (una página por review con su
contenido íntegro) y se retiraron del repo, igual que los 45 anteriores. El historial completo
sigue en git. Entre ellos: la campaña del 2026-10-20 (24 ficheros), las auditorías de huecos del
2026-10-21, las auditorías de diciembre, los reviews por módulo y las certificaciones.

## Reviews de tarea

| Fichero | Qué es |
|---|---|
| [`FIND-1126-mmap-f32-alignment.md`](FIND-1126-mmap-f32-alignment.md) | Revisión del `unsafe` de `as_f32_slice` (`align_to::<f32>`): invariante de alineación, ciclo de vida del mmap, imposibilidad de cobertura Miri (con evidencia) y alineación de `dimensions()` con el cap |

## Baselines que permanecen (evidencia citada por reglas vivas)

| Fichero | Por qué se conserva |
|---|---|
| `acyclic-baseline.txt` · `acyclic-post-fase2.txt` | Evidencia de la excepción BND-03X en `docs/dev/architecture/BOUNDARIES.md` |
| `coupling-baseline.json` | Baseline de acoplamiento citado en `BOUNDARIES.md` §7 |
| `2026-11-06-dx10-clean-installs-report.json` | Reporte histórico citado por `docs/dev/FASE-A.md` (superseded) |

Los `dsm-*-slim.json` se eliminaron el 2026-12-18: no los referenciaba nada y quedan en el
historial de git.
