---
title: "LoCoMo adaptado a VantaDB: presupuesto de 5k tokens, base oficial y resultados completos"
kind: review
status: active
description: "Corridas completas de LoCoMo (1.986 preguntas) sobre el corpus oficial con el harness adaptado: 5k tokens vs sin límite, diálogo vs observation vs summary, y la respuesta estructurada a la pregunta del 5k"
tags: [review, benchmark, locomo, evals]
---

# LoCoMo adaptado a VantaDB: 5k de contexto y resultados completos

**Pregunta que origina este reporte:**

> "¿Cuál es la precisión de recuperación del benchmark Locomo con un presupuesto de 5k tokens? Esta es una prueba offline y no requiere inferencia."

**Fecha:** 2026-12-08 · **Dataset:** `snap-research/LoCoMo` (`data/locomo10.json`, CC-BY-NC, local en `datasets/locomo/locomo_benchmark.json`, gitignored) · **Harness:** `evals/eval_locomo.py`.

## 1. Qué se hizo

1. Se descargó el corpus oficial completo: 2,68 MB, 10 conversaciones, 272 sesiones, 5.882 turnos, ~182k tokens de diálogo y 1.986 preguntas (multi_hop 282, temporal 321, open_domain 96, single_hop 841, adversarial 446; 1.982 con evidencia).
2. Se extendió el harness con dos opciones: `--token-budget N` (0 = sin límite) y `--rag-mode dialog|observation|summary`, que replica las tres bases de datos del eval oficial. Commits `fc0e2b59e` (ingesta por muestra) y `f490d4f78` (presupuesto y base).
3. Se corrieron las 6 combinaciones sobre el dataset completo, `top_k=50` para que el presupuesto sea el limitador real.

Por qué no había datos antes: el 2026-11-27 el corpus estaba en disco y se corrieron 60 preguntas; solo se commitearon los resultados (`evals/results/`), y el dataset se limpió después del árbol.

## 2. Resultados (n = 1.986 por corrida)

| Base | Presupuesto | recall@5 | recall@10 | MRR | nDCG@5 |
|---|---|---|---|---|---|
| diálogo | sin límite | 82,18 % | 91,83 % | 0,704 | 0,705 |
| diálogo | 5k | **82,10 %** | 85,51 % | 0,695 | 0,705 |
| observation | sin límite | 16,16 % | 33,99 % | 0,151 | 0,098 |
| observation | 5k | 17,78 % | 35,36 % | 0,155 | 0,108 |
| summary | sin límite | 16,48 % | 35,25 % | 0,155 | 0,103 |
| summary | 5k | 20,20 % | 38,07 % | 0,160 | 0,118 |

Referencia histórica: la corrida commiteada de 60 preguntas dio recall@5 72,06 %. La muestra estaba cargada de categorías difíciles; el dataset completo da 82,18 % con `top_k=10`.

La aproximación previa (cortar por tamaño de sesión sobre el ranking ya recuperado, sin presupuesto real) dio recall_all 81,72 %; la medición con presupuesto real da 82,10 %. Coinciden a 0,4 puntos.

## 3. Oficial vs nuestra

| | Oficial (`task_eval/evaluate_qa.py`) | Nuestra (`evals/eval_locomo.py`) |
|---|---|---|
| Qué mide | la respuesta generada por un LLM (F1, BLEU-1) | la recuperación (recall de sesión, MRR, nDCG) |
| Control de contexto | ventana del modelo (4k/8k/12k/16k) o `top_k` en modo RAG | `top_k` o presupuesto de tokens |
| Bases | diálogo / observation / summary | las tres (adaptadas) |
| Juez | el LLM responde y se compara texto | sin LLM: la evidencia está o no en el top-k |
| Inferencia | sí | no |
| Adversarial | exige abstenerse | mide si aparece la sesión |
| Corpus | locomo10.json, 1.986 QA | el mismo, completo |

Límite declarado: el F1/BLEU oficial necesita un LLM que genere respuestas, y este entorno no lo tiene. La adaptación fiel posible offline es la de recuperación, que el oficial también calcula en modo RAG.

## 4. Hallazgos

- **5k no toca el top-5.** Caben unas 7 sesiones en 5k, así que recall@5 queda igual (82,10 % vs 82,18 %) y lo que baja es recall@10 (91,8 % → 85,5 %).
- **El diálogo es la base que funciona** (82 %) frente a observation y summary (16-20 %). La evidencia apunta a sesiones del diálogo; un resumen pierde el detalle que la pregunta pide.
- **Un insert real de sesión cuesta ~2 s** (p50 2.156 ms) contra 7,45 ms de un hit de dedup. Lo destapó la optimización de ingesta: antes el promedio se diluía en reingestas deduplicadas.
- **Variabilidad entre corridas de 1-4 puntos** en las bases dispersas: observation y summary salieron *mejor* con 5k que sin límite, algo que el truncado puro no puede producir. Las corridas de diálogo son estables (~0,1 puntos).
- El `F1` que imprime el harness no sirve en este modo: compara la respuesta esperada con texto de sesión, sin generación.
- La optimización de ingesta (namespace por muestra) es neutral en resultados: el diff de las 1.986 preguntas no mostró diferencias de ranking ni de métricas, y bajó el pico de RAM de 7.080 MB a 402 MB.

## 5. La respuesta estructurada a la pregunta

### Español

**Respuesta corta**

A 5k tokens de contexto, VantaDB recupera todas las sesiones de evidencia en el top-5 en el 82 % de las 1.986 preguntas de LoCoMo. En el top-10, el 86 %. Sin límite de contexto los números son 82 % y 92 %: el presupuesto de 5k casi no toca el top-5 (caben unas siete sesiones) y recorta la cola.

**Cómo se obtuvo**

Corrida offline sobre el dataset oficial completo (`locomo10.json`: 10 conversaciones, 272 sesiones, 1.986 preguntas), sin LLM ni inferencia. La recuperación es híbrida (BM25 + vector + RRF) con deduplicación por sesión, y el presupuesto se aplica cortando las sesiones en orden de ranking hasta sumar 5.000 tokens (estimación de 4 caracteres por token, porque el entorno no tiene tokenizer).

| Base | Presupuesto | recall@5 | recall@10 |
|---|---|---|---|
| diálogo | 5k | 82,10 % | 85,51 % |
| diálogo | sin límite | 82,18 % | 91,83 % |

**Qué no dice este número**

Mide recuperación de sesiones, no calidad de respuesta: el F1/BLEU del benchmark oficial exige que un LLM genere la respuesta, y acá no hay inferencia. La categoría adversarial debería medir abstención y lo que medimos es si aparece la sesión. El presupuesto es una estimación por caracteres, no un tokenizer exacto.

**Detalle completo:** este documento y `docs/user/operations/BENCHMARKS.md` §31.

### English

**Short answer**

At a 5k-token context budget, VantaDB puts every gold evidence session in the top-5 for 82 % of the 1,986 LoCoMo questions. The top-10 figure is 86 %. Without the budget the numbers are 82 % and 92 %: 5k costs almost nothing on the top-5 (about seven sessions fit) and trims the tail.

**How it was measured**

An offline run over the complete official dataset (`locomo10.json`: 10 conversations, 272 sessions, 1,986 questions), with no LLM and no inference. Retrieval is hybrid (BM25 + vector + RRF) with session-level deduplication, and the budget is applied by taking ranked sessions until 5,000 tokens are reached (a 4-chars-per-token estimate, since the environment has no tokenizer).

| Base | Budget | recall@5 | recall@10 |
|---|---|---|---|
| dialogue | 5k | 82.10 % | 85.51 % |
| dialogue | no limit | 82.18 % | 91.83 % |

**What the number does not say**

It measures session retrieval, not answer quality: the official F1/BLEU needs an LLM to generate the answer, and there is no inference here. The adversarial category is meant to test abstention, and what we measure is whether the session shows up. The budget is a character-based estimate, not an exact token count.

**Full detail:** this document and `docs/user/operations/BENCHMARKS.md` §31.

## 6. Reproducir

```powershell
# corpus (CC-BY-NC, local, nunca se commitea)
Invoke-WebRequest -Uri 'https://raw.githubusercontent.com/snap-research/locomo/main/data/locomo10.json' -OutFile datasets/locomo/locomo_benchmark.json

# diálogo, 5k
python evals/eval_locomo.py --dataset-path datasets/locomo/locomo_benchmark.json --limit 0 --top-k 50 --token-budget 5000
# observation / summary
python evals/eval_locomo.py --dataset-path datasets/locomo/locomo_benchmark.json --limit 0 --top-k 50 --rag-mode observation
python evals/eval_locomo.py --dataset-path datasets/locomo/locomo_benchmark.json --limit 0 --top-k 50 --rag-mode summary
```
