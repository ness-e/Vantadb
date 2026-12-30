---
title: "MEMG-23: Evaluación aditiva de mejora con experiencia y olvido selectivo (STATE-Bench / MemoryAgentBench)"
kind: task
status: completed
description: "Extiende evals/memory_harness.py de forma aditiva y opt-in con compute_experience_gain, compute_selective_forgetting y run_experience_eval sin alterar el default path de run_harness. Incluye tests sintéticos deterministas en --self-test; datasets externos STATE-Bench y MemoryAgentBench no incluidos en el repo."
---

# MEMG-23: Evaluación aditiva de mejora con experiencia y olvido selectivo

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-06-residuales-y-docs.md` (Batch 6, Wave 0, Task 4)
- **Fuente:** `docs/dev/Backlog.md` (`MEMG-23`, validación externa STATE-Bench / MemoryAgentBench arXiv 2507.05257)
- **Tier:** Fast
- **Estado:** ✅ COMPLETED
- **Zona exclusiva:** `evals/memory_harness.py`, `docs/dev/tasks/MEMG-23.md`
- **No tocados:** `evals/runners/adapters.py`, `evals/runners/head_to_head.py` (`FIND-207` en revisión paralela), `docs/dev/Backlog.md`, `docs/dev/Backlog-negocio.md`, `docs/dev/plans/**`, `docs/dev/avance/**`, `docs/pipeline-state.json`

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `evals/memory_harness.py` (1202 líneas previas: `run_harness`, `token_pairs`, `summary_cells`, `write_summary`, `VantaStore`, `FakeStore`, `_selftest`)
  - `docs/dev/plans/2026-12-21-batch-06-residuales-y-docs.md` (sección Task 4)
  - `docs/dev/tasks/complete/FIND-207.md` (referencia de formato Batch 6)
- **Referencias entrantes a `evals/memory_harness.py`:**
  - `evals/eval_beam.py:78,423` (usa `run_harness(..., ingest_once=True)`)
  - `evals/runners/adapters.py:53,64,78` (reusa `VantaStore` y helpers)
  - `evals/runners/head_to_head.py:35,150,435` (llama `run_harness`)
- **Veredicto impacto:** bajo — todos los añadidos son puramente aditivos y opt-in; ni la firma ni las claves de retorno ni las métricas del default path de `run_harness` se modifican.

## Contrato

```text
.\.venv\Scripts\python.exe evals/memory_harness.py --self-test         -> exit 0
.\.venv\Scripts\python.exe evals/calibration.py --selftest             -> exit 0
.\.venv\Scripts\python.exe evals/runners/head_to_head.py --self-test   -> exit 0
```

## Spec

| # | Decisión | Alternativas y trade-off | Resolución |
|---|---|---|---|
| 1 | Integración del protocolo multi-ronda | A: función opt-in separada `run_experience_eval(...)` sin tocar `run_harness` (cero riesgo sobre `eval_beam.py`, `adapters.py`, `head_to_head.py`) / B: añadir flags a `run_harness` (incrementa complejidad de una función ya extensa) | A — aplicado en `evals/memory_harness.py` |
| 2 | Métrica de economía en `compute_experience_gain` | A: `cost_per_accuracy_point = delta_tokens / delta_accuracy` solo cuando `delta_accuracy > 0` (`None` en ganancia cero, negativa o sin accuracy) + `economy_pairs` por ronda (`tokens_per_accuracy`) / B: dividir por `delta_accuracy` sin guarda (produce `ZeroDivisionError` o ratios engañosos) | A — aplicado; si `delta_tokens < 0` con ganancia positiva devuelve valor negativo (ahorro neto de tokens por punto ganado) |
| 3 | Conjuntos vacíos en `compute_selective_forgetting` | A: devolver `None` cuando el denominador (`forgotten` o `retained`) es vacío / B: devolver `0.0` o `1.0` (confunde ausencia de casos con olvido o retención perfectos) | A — aplicado; expone también `input_overlap_count` y `leaked_ids` |
| 4 | Soporte de `forget` en `VantaStore` | A: no modificar `VantaStore` en esta tarea; `run_experience_eval` detecta opcionalmente `store.forget` o `store.delete` y reporta `forget_supported=False` cuando faltan / B: añadir `VantaStore.forget` sin test contra bindings reales ni cobertura para sesiones chunkeadas (`key#cNNN`) | A — evita borrar parcialmente chunks o alterar el adapter compartido sin test dedicado sobre `vantadb` |
| 5 | Datasets externos STATE-Bench / MemoryAgentBench | A: implementar infraestructura reproducible y validar con casos sintéticos deterministas en `--self-test`, sin inventar números / B: hardcodear muestras inventadas como resultados de benchmark | A — sin números externos inventados |

## Invariantes de dominio

- **Default path intacto:** `run_harness` no añade claves nuevas (`experience_gain`, `selective_forgetting`, `reused_docs`) ni altera sus métricas existentes en el path por defecto (aserción existente en `--self-test` preservada y reforzada).
- **Datasets externos ausentes:** STATE-Bench y MemoryAgentBench no están incluidos en el repositorio. Ningún resultado aquí reportado constituye una medición sobre dichos benchmarks.
- **Límite de `VantaStore`:** `VantaStore` no expone `forget`. Cuando un store no implementa `forget(ns, key)` ni `delete(ns, key)`, `run_experience_eval` declara `forget_supported = False` y `selective_forgetting = None` (nunca simula borrado).
- **Proxies declarados:** los tokens en `compute_experience_gain` y `run_experience_eval` usan conteo de palabras por espacio en blanco (sin tokenizador); el olvido selectivo es un proxy a nivel de recuperación (no certifica borrado en pesos del modelo ni en respaldos externos).
- **No regresión en `FIND-207`:** `evals/runners/adapters.py` y `evals/runners/head_to_head.py` no se modificaron.

## Steps

1. **Inspección de `evals/memory_harness.py` y callers** — ✅ verificados `run_harness`, `token_pairs`, `summary_cells`/`write_summary`, `VantaStore`, `FakeStore`, `_selftest` y referencias entrantes en `evals/`.
2. **Implementación aditiva opt-in en `evals/memory_harness.py`** — ✅ añadidos `compute_experience_gain`, `compute_selective_forgetting` y `run_experience_eval`, más casos deterministas en `_selftest()` (ganancia vacía, positiva, cero, negativa, ahorro de tokens, accuracy `None`; olvido total, parcial, cero, conjuntos vacíos y solapamiento; corrida multi-ronda con store sin `forget` y con `_ForgettableFakeStore`; verificación de preservación del default path).
3. **Verificación offline** — ✅ ejecutados los tres contratos (`memory_harness.py --self-test`, `calibration.py --selftest`, `head_to_head.py --self-test`). Ver resultados en el reporte de entrega.

## DoD

- [x] `compute_experience_gain(round_metrics)` puro implementado con delta de accuracy ronda N vs ronda 1, pares `(accuracy, tokens)` y `cost_per_accuracy_point`.
- [x] `compute_selective_forgetting(retained_ids, forgotten_ids, recovered_ids)` puro implementado con `forget_recall`, `retention_rate` y manejo explícito de conjuntos vacíos (`None`).
- [x] Protocolo opt-in `run_experience_eval(...)` separado de `run_harness`.
- [x] Default path de `run_harness` intacto (sin claves nuevas ni cambios de métricas).
- [x] Casos sintéticos deterministas en `--self-test` cubriendo todos los bordes especificados.
- [x] Sin números inventados de STATE-Bench / MemoryAgentBench.
- [x] `evals/runners/adapters.py`, `evals/runners/head_to_head.py`, backlogs, planes, `docs/avance/**` y `docs/pipeline-state.json` sin modificaciones.
- [x] Contratos de verificación en verde (exit 0).
- [ ] Corrida real contra datasets externos STATE-Bench / MemoryAgentBench y soporte nativo de `VantaStore.forget` con limpieza de chunks (fuera de esta tarea offline).

## Review

- **Tier:** Fast
- **Estado:** ✅ APPROVE
- **Revisor:** subagente `research` independiente (`07e53e52-7ae0-4cca-aa4e-37efba87ced7`)
- **Veredicto:** APPROVE
- **Commit:** `c8b3b9b63` (local, sin push)
- **Hallazgos:** 0 Critical / 0 High / 0 Medium. Ruta stale de `FIND-207.md` corregida; observaciones Low/Info no bloqueantes documentadas (`int()` sobre `None`/float en helper y límite del probe de olvido por `top_k`).
