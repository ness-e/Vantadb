---
title: "FIND-315: el bench BEIR fuerza HNSW (flat_threshold=0 por defecto)"
kind: task
status: completed
description: "Con SciFact (5.183 nodos) la búsqueda de VantaDB rutea al escaneo exacto por el flat_threshold default de 10.000, así que el recall publicado medía fuerza bruta. El bench ahora fija VANTADB_FLAT_THRESHOLD=0 por defecto (respetando un valor explícito del operador) y el reporte ya declaraba el modo."
---

# FIND-315

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-workspace.md` (Task 7, wave 0)
- **Fuente:** fila `FIND-315` del Backlog
- **Esfuerzo:** 🟢 2-4h · **Prioridad:** 🟡 P2 · **Tipo:** Benchmarks
- **Medición:** corpus SciFact 5.183 nodos < `flat_threshold` default 10.000 (`src/config.rs:513`); el bench ya leía y reportaba threshold+modo (`beir_recall_bench.py:594-602,638`) pero no lo forzaba (2026-12-13)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE en confirmación, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md (sesión). Ejecución inline; review fresco al cierre si la cuota lo permite.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** el reporte JSON del bench (`engine_config.vanta_flat_threshold*`) y la tabla publicada en docs.
- **El defecto:** con ambos engines exactos (flat scan = fuerza bruta), `index-recall` = 1.0 por construcción y el número no decía nada del grafo HNSW que es el producto medido.
- **Veredicto impacto:** solo harness; el motor no cambia.

## Contrato

Una corrida del bench sin env explícito produce `vanta_search_mode_at_corpus_size = "hnsw"` con `VANTADB_FLAT_THRESHOLD=0` efectivo; un valor explícito del operador se respeta y queda declarado en `flat_env_source`.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Forzar HNSW o solo declarar el modo? | Forzar por defecto (`setdefault` a 0 en `main()`): declarar sin forzar dejaba el número publicado en flat. El operador puede volver al default del motor seteando el env explícitamente, y el reporte lo declara. Por evidencia. |

## Invariantes de dominio

- **A preservar:** con el env ya seteado por el operador el bench no lo pisa (`setdefault`); otros datasets sobre el umbral no cambian de modo.
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6)

Sin deuda nueva; el número publicado vuelve a medir el grafo.

## Steps

1. ✅ `os.environ.setdefault("VANTADB_FLAT_THRESHOLD", "0")` al inicio de `main()`, con el porqué en comentario.
2. ✅ Verificar CON corrida real (ronda 1 la exigió: el bench sí corre en este host — ONNX local presente): sin env → `vanta_flat_threshold: 0`, `source: bench-default:FIND-315`, `mode: hnsw`; con `VANTADB_FLAT_THRESHOLD=10000` explícito → `source: env:VANTADB_FLAT_THRESHOLD`, `mode: flat-exact`. Comando: `python benchmarks/beir_recall_bench.py --engines vanta --limit-queries 5 --json-output <temp>` (exit 0 en ambas ramas).

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (defaults forzado + declarado) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only) — 2026-12-13.
- **Premisa (H-07):** confirmada con medición propia (corpus 5.183 líneas, default 10.000, artefacto publicado 2026-10-30 en modo flat-exact; re-corrió el bench y reprodujo `hnsw`).
- **Enfoque:** mecanismo correcto (setdefault antes de la construcción del cliente; orden verificado), pero la metadata del reporte mentía: atribuía `env:` al valor forzado por el harness (rama `None` muerta), el docstring del módulo describía el default viejo, y este task file afirmaba que el bench no corría en el host (falso).
- **Veredicto:** ronda 1 🔴 CHANGES-REQUIRED (3 Required de metadata/evidencia, ninguno Critical). Fixes aplicados el 2026-12-13 (procedencia `bench-default:FIND-315` capturada antes del setdefault; docstring reescrito; evidencia E2E de ambas ramas en Steps). Confirmación ✅ APPROVE (ronda 2, sesión `ses_d8dccabf7ffes2lblFkkp3J5ef`): procedencia ejecutada en las 4 ramas (sin env → bench-default/hnsw; explícito 10000 → env/flat-exact; explícito 0 → env/hnsw; inválido → default), docstring y evidencia E2E cerrados. Nit no bloqueante: la rama `flat_env is None` quedó inalcanzable tras el setdefault (candidata a limpieza).

## Notas

- El número publicado cambiará (ahora sí es HNSW): no es una regresión, es la primera medición del grafo en este corpus.
