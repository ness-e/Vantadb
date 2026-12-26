---
title: "FIND-393: artefacto versionado de recall (BEIR SciFact + north-star LongMemEval)"
kind: task
status: completed
description: "Un JSON resumen fechado y determinista en evals/results/ (maquina, commit, comandos y celdas recall/nDCG de BEIR SciFact + recall_all@5/any@5 de LongMemEval), generado por --summary-out en los benches; el reporte completo sigue gitignored en metricas/"
tags: [benchmarks, evals, recall, reproducibility, artifact]
---

# FIND-393: artefacto versionado de recall (BEIR SciFact + north-star LongMemEval)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md (Task 11)
- **Fuente:** Backlog fila FIND-393 (W7-06 deduplicada acá por FIND-463)
- **Esfuerzo:** 🟢 1h (declarado 🟠 1-2d; el harness ya mide, solo falta extraer)
- **Prioridad:** 🟡 Media
- **Tipo:** Mixto (Python benches + docs)
- **Turns estimados:** 10-20
- **Medición:** `git check-ignore -v benchmarks/beir_recall_report.json evals/memory_bench_report.json evals/memory_harness_report.json` → `.gitignore:159,161,162`; `Test-Path benchmarks/beir_recall_report.json, evals/memory_bench_report.json, evals/memory_harness_report.json, benchmarks/python_baseline.json` → `False` (los 4). Al cierre: `python -c "import json; d=json.load(open('evals/results/recall_summary_2026-12-17.json')); print(sorted(d['celdas']))"` → `['beir_scifact', 'longmemeval']`.
- **Creado:** 2026-12-17
- **last-synced:** 2026-12-17
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (resueltas: celdas HNSW idénticas en 2 corridas · el bench BEIR completo corre en este host en ~210-260 s)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `evals/runners/head_to_head.py` y `evals/runners/adapters.py` importan `run_harness`/helpers de `evals/memory_harness.py` (contrato de librería — no romper). `benchmarks/beir_recall_bench.py` y `evals/memory_bench.py` son entry points standalone (nadie los importa). `dev-tools/gen_metrics_dashboard.py` lee `metricas/memoria/memory_*_report.json` (ruta default intacta: no se cambia). |
| Callees | stdlib (`argparse`, `json`, `subprocess` para `git rev-parse`), `vantadb` bindings (memory backend), ONNX/fastembed para embeddings. |
| Implicaciones | Sin cambio de API pública del motor ni de los bindings. El default de `--output` no cambia (sigue en `metricas/`, gitignored). `--summary-out` es opt-in. Los self-tests son el único test runner de estos scripts (convención de la casa). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `benchmarks/beir_recall_bench.py` (669L), `evals/memory_harness.py` (944L), `evals/memory_bench.py` (191L), `.gitignore:150-179`, `docs/user/operations/BENCHMARKS.md` §21 (`:2089-2137`) y §19/§23 (celdas recall_all), `benchmarks/criterion_baseline.json` (precedente de artefacto versionado pequeño), `evals/results/longmemeval_v0100_official.json` (precedente de reporte versionado en el carril, con ruta absoluta del host: lo que NO hay que repetir).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `evals/runners/head_to_head.py:32-35`, `evals/runners/adapters.py:51-76` (importan `memory_harness`); `evals/memory_harness.py:63-75` importa `evals/calibration.py`; `benchmarks/beir_recall_bench.py` importa `vantadb`, `numpy`, `onnxruntime`, `tokenizers`, `psutil`, `sqlite_vec`, `embeddings/models/all-MiniLM-L6-v2` (ONNX local).
- **Archivos que referencian a los editados (referencias entrantes):** `evals/runners/{head_to_head,adapters}.py`; `dev-tools/gen_metrics_dashboard.py:132-133` (consume los reportes de `metricas/`, no los scripts); `benchmarks/README.md:145,151`, `evals/README.md:5-6`, `metricas/README.md:17`, `docs/wiki/modules/evals.md` (documentan el uso); `.gitignore:159-162,171` (ignoran los reportes completos).
- **Veredicto impacto:** medio. Solo se agregan funciones y un flag opt-in; el default (`metricas/`) y la firma de `run_harness` no cambian → `head_to_head`/`adapters` siguen funcionando.

## Contrato

"`python benchmarks/beir_recall_bench.py --summary-out <tmp> --limit-queries 5` y `python evals/memory_harness.py --self-test` pasan, y el resumen versionado `evals/results/recall_summary_2026-12-17.json` contiene exactamente `{schema, fecha, maquina, commit, comandos, celdas}` con `celdas.beir_scifact` (recall@k/nDCG@10 por engine + sha256 del dataset) y `celdas.longmemeval` (recall_all@5/recall_any@5), sin latencias, sin ingest y sin rutas absolutas; el reporte completo sigue en `metricas/` (gitignored)."

## Spec (SDD — Phase 1b detectó símbolos nuevos)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Granularidad del artefacto | A: un JSON mergeable con todos los benches (tradeoff: merge multi-día exige disciplina) / B: un JSON por bench por día (más archivos) | A | ✅ decidido-por-evidencia: el contrato del plan pide "un JSON resumen" con ambos benches (`plan:363`); nombre fechado → sin drift |
| 2 | Qué celdas entran | A: solo deterministas (recall/nDCG/index-recall, digests, protocolo) / B: reporte completo | A | ✅ decidido-por-evidencia: riesgo #1 y pre-mortem del plan (`plan:346-347`); el reporte completo sigue en `metricas/` |
| 3 | Semántica de escritura | A: merge por `bench_id` (preserva el otro bench) / B: sobrescribir el archivo | A | ✅ evidencia: dos scripts escriben al mismo artefacto |
| 4 | Default del flag | A: opt-in `None` (no escribe nada si no se pide) / B: siempre a `evals/results/` | A | ✅ safe default (incremental Rule 4) |
| 5 | Scripts con `--summary-out` | A: solo `beir_recall_bench.py` + `memory_harness.py` (los que producen las cifras publicadas) / B: también `memory_bench.py` (sintético) | A | ✅ YAGNI: `memory_bench` es sintético/fallback (`memory_bench.py:4-7`), no alimenta cifras publicadas |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) `run_harness` y su firma no cambian (`evals/runners/*` dependen); (2) los defaults de `--output` siguen apuntando a `metricas/` (gitignored) — nunca versionar el reporte completo; (3) el resumen no contiene latencias, `ingest_s`, ni rutas absolutas del host; (4) los datasets/cachés (`benchmarks/datasets/`, `embeddings/models/`) no se versionan.
- **Comandos de verificación:** `python benchmarks/beir_recall_bench.py --self-test` (16→18 checks) · `python evals/memory_harness.py --self-test` · `python evals/memory_bench.py --no-vantadb` (sin tocar) · `pwsh scripts/validate-docs-coverage.ps1`.
- **Deuda pendiente:** ninguna al cerrar (el artefacto es regenerable; si el bench completo no corriera en este host, queda el fixture declarado con su comando).

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-393` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | OK ↔ ✅ COMPLETED · PARTIAL ↔ ⏳ IN PROGRESS · FAILED ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | Siguiente tarea del plan |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda.

## Definition of Done (contrato multi-nivel — P2-08)

- **Task:** self-tests de ambos scripts pasan (checks nuevos incluidos) + artefacto versionado con celdas deterministas + verify de determinismo documentado.
- **Commit:** atómico, convencional (`feat: FIND-393 …`), verificación mecánica por contenido.
- **Release:** N/A (no cambia API pública ni bindings; justificar en Notas).

## Herramientas necesarias
- Terminal Python (`python benchmarks/beir_recall_bench.py`, `python evals/memory_harness.py`)
- codegraph_codegraph_explore (blast radius) — devolvió símbolos homónimos de crates Rust; los scripts Python no están en el grafo: fallback grep documentado arriba.

**Skills cargadas (SDP):** `source-driven-development` (validar argparse/json/subprocess), `incremental-implementation` (slices RED→GREEN por script), `test-driven-development` (self-test como RED/GREEN), `context-engineering` (jerarquía Rules→Plan→Source). Base-only el resto; ver `SKILLS_CARGADAS` en RESULTADO.

## Investigation Notes
- Premisa re-medida (H-02): los 4 JSON no existen y están gitignored (`.gitignore:159,161-162`, `metricas/` `:171`); `evals/results/` está versionado (`git ls-files evals/results` → 78) y ninguno contiene las cifras publicadas; `BENCHMARKS.md:2091` ya declara el artefacto regenerable; `benchmarks/python_baseline.json` no existe (fila stale) pero sí `benchmarks/criterion_baseline.json` versionado (precedente de la casa).
- Entorno del host: Python 3.14.7; numpy 2.5.2, psutil, onnxruntime, tokenizers, sqlite-vec y `vantadb` 0.9.0 importables; dataset SciFact cacheado en `benchmarks/datasets/scifact/` y modelo ONNX en `embeddings/models/all-MiniLM-L6-v2/`; fastembed disponible; subset LongMemEval (`evals/data/longmemeval_s_subset.json`) = 5 preguntas / 257 sesiones.
- Línea base: `beir_recall_bench.py --self-test` 16/16 PASS; `memory_harness.py --self-test` OK; `memory_bench.py --no-vantadb` corre (dict-fallback).
- Corridas reales (2026-12-17, este host): BEIR SciFact completo 2 veces (209 s / 258 s) con celdas idénticas; harness LongMemEval subset-5q con fastembed `bge-small-en-v1.5` (257 sesiones, ~30 min) → recall_all@5 = recall_any@5 = 1.0, write-quality 1.0, isolation 0. `sqlite-vec` no está instalado en este Python → el bloque BEIR lista solo `exact-knn` y `vanta`.
- Docs gates del 2026-12-17 sobre el árbol compartido: `check-links.mjs` falla por links rotos PRE-EXISTENTES fuera de mi zona (`docs/dev/avance/activo/core-engine.md`, `complete/FIND-952.md`); `check-docs.mjs` marca `docs/dev/tasks/FIND-462.md` (otro carril, sin frontmatter); `validate-docs-coverage.ps1` falla por gaps PRE-EXISTENTES en `src/config.rs` (4), `src/error.rs` (1) y el espejo de skills (2). Ninguno involucra archivos de esta tarea.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — determinismo HNSW resuelto (3 corridas idénticas) · el bench BEIR completo corre en este host |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — N/A justificado: no toca trust boundaries, auth, red ni dependencias; el resumen filtra rutas absolutas del host (reduce exposición, no la agrega).
- [ ] **PERFORMANCE** — N/A justificado: no toca hot paths del motor; los scripts de bench no se optimizan (no se toca `vector/`, `engine.rs` ni loops de search/ingestión del core).

## Steps

### Step 1: RED — checks de resumen en los self-tests
- **Archivos:** `benchmarks/beir_recall_bench.py`, `evals/memory_harness.py`
- **Acción:** agregar al self-test de cada script checks que exigen `summary_cells()` (solo celdas deterministas: recall/nDCG presentes, latencias/ingest ausentes) y `write_summary()` (merge por bench, campos top-level). Debe FALLAR antes de implementar.
- **Verify:** `python benchmarks/beir_recall_bench.py --self-test` → FAIL (NameError); `python evals/memory_harness.py --self-test` → FAIL
- **Resultado:** RED confirmado en ambos: `NameError: name 'summary_cells' is not defined`.
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — `--summary-out` en beir_recall_bench.py
- **Archivos:** `benchmarks/beir_recall_bench.py`
- **Acción:** `summary_cells(report)` (dataset digests + modelo + protocolo + config de búsqueda + celdas recall/nDCG/index-recall por engine; SIN latencias/ingest), `write_summary(path, bench_id, command, machine, cells)` (merge), `_command_line()`, `_git_commit()`, flag `--summary-out`.
- **Verify:** `python benchmarks/beir_recall_bench.py --self-test` → 20/20 PASS
- **Resultado:** `Self-test: 20/20 PASS` (16 existentes + 4 nuevos: recall/nDCG preservados, latencias/ingest descartadas, merge de benches, redacción de paths absolutos).
- **Estado:** ✅ COMPLETED

### Step 3: GREEN — `--summary-out` en memory_harness.py
- **Archivos:** `evals/memory_harness.py`
- **Acción:** mismo helper mínimo (duplicado 30L: scripts standalone, sin import cruzado benchmarks↔evals); celdas = recall_all@k/recall_any@k + write-quality + isolation + digests del dataset/split + embedder declarado.
- **Verify:** `python evals/memory_harness.py --self-test` → OK
- **Resultado:** `memory_harness selftest: OK (EVAL-02 + summary verified)`.
- **Estado:** ✅ COMPLETED

### Step 4: Correr los benches y generar el artefacto
- **Archivos:** `evals/results/recall_summary_2026-12-17.json`
- **Acción:** `python benchmarks/beir_recall_bench.py --summary-out evals/results/recall_summary_2026-12-17.json` y `python evals/memory_harness.py --label subset-5q --summary-out evals/results/recall_summary_2026-12-17.json`; el reporte completo queda en `metricas/`.
- **Verify:** `python -c` que valida claves, ausencia de latencias/rutas absolutas y ambos bench blocks
- **Resultado:** `OK 2026-12-17 ['beir_scifact', 'longmemeval']`. BEIR: vanta recall@1/10/100 = 0.4823/0.7833/0.9250, nDCG@10 = 0.6451, index-recall = 1.0 (idéntico a lo publicado en BENCHMARKS §21, ahora en modo HNSW). North-star subset-5q: recall_all@5 = recall_any@5 = 1.0000 (n=5: no es claim de gate, BENCHMARKS §19), write-quality 1.0, isolation 0. `sqlite-vec` no instalado → engine ausente del bloque BEIR (declarado por el propio reporte).
- **Estado:** ✅ COMPLETED

### Step 5: Determinismo (riesgo de drift)
- **Archivos:** `evals/results/recall_summary_2026-12-17.json`
- **Acción:** re-correr el bench BEIR y comparar `celdas` exacto; documentar el resultado (determinista o varianza declarada).
- **Verify:** diff de celdas → idéntico | varianza documentada
- **Resultado:** 2 corridas completas del BEIR bench (209 s y 258 s): `celdas.beir_scifact` idénticas campo a campo (`recall`, `ndcg@10`, `index_recall`, digests). Solo cambian latencias/ingest, que no se versionan. Determinismo confirmado para las celdas del artefacto.
- **Estado:** ✅ COMPLETED

### Step 6: Cierre
- **Archivos:** task file, avance, resumen
- **Acción:** docs gates, OCR review, review P2-01 por `vanta-review`, commit aislado por contenido.
- **Verify:** `pwsh scripts/validate-docs-coverage.ps1` + `pwsh dev-tools/ocr-review.ps1 -Format json` + veredicto del reviewer
- **Resultado:** docs gates: `check-docs` limpio para este archivo (fallan 2 task files de otros carriles); `check-links` y `validate-docs-coverage` fallan por deuda pre-existente ajena (documentada en Investigation Notes); OCR rule group de Python revisado sin Critical/High; `vanta-review` (agente distinto) → **approve**.
- **Estado:** ✅ COMPLETED

## Dependencias
- Wave 2 (plan 2026-12-17-backlog-codigo-workspace-6). Sin dependencias de otras tareas: la zona es exclusiva.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** `vanta-review` (subagente, contexto fresco, sesión `ses_d7a241dbeffenEfAwIGqxMyE2Z`) · tier **Fast** (paths `evals/**`, `benchmarks/**`, `docs/dev/**` no están en la lista adversarial de `pipeline-full.md` §Cierre)
- **Premisa (H-07):** confirmada — re-ejecutada por el revisor: `git check-ignore -v` → `.gitignore:159,161,162`; `Test-Path` → False ×4. Matiz: los reportes completos SÍ existen ahora, pero donde el diseño manda (`metricas/benchmarks/beir_recall_report.json`, `metricas/memoria/memory_harness_report.json`), ambos bajo `**/metricas/*` gitignored.
- **Enfoque:** correcto y mínimo — filtro por allowlist (`summary_cells()` con claves explícitas) en vez de denylist; merge por `bench_id`; flag opt-in que no toca el default `metricas/`. Módulo compartido evaluado y descartado (duplicación con techo declarado).
- **Cómo se probó:** el revisor corrió el BEIR bench completo desde cero (307 s) → celdas byte-idénticas al artefacto; self-tests 20/20 y OK; comando 4 del contrato `OK 2026-12-17 ['beir_scifact', 'longmemeval']`. Determinismo: 3 corridas independientes con celdas idénticas. North-star corroborado contra el reporte completo (no re-corrió los ~30 min): recall 1.0/1.0, write-quality 1.0, isolation 0.
- **OCR:** sin Critical/High (el rule group `system/**/*.py` no cubre `benchmarks/`/`evals/`; el revisor revisó los hunks directo: sin `shell=True`, sin red, sin `eval`/`pickle`).
- **Checklist anti-hábitos tóxicos:** ninguna violación (salidas no inventadas — reproducidas; done no declarado antes de verificar; fallos de docs gates verificados como ajenos; overclaim descartado: el artefacto tiene menos engines que la tabla publicada porque sqlite-vec no está instalado, y n=5 queda marcado como subset sin conflacionar con el headline 500q).
- **Hallazgos no bloqueantes del reviewer (resueltos):** (1) `_command_line()` sólo normalizaba `argv[0]` → paths absolutos en args podían filtrarse; corregido en ambos scripts (args absolutos → basename) + check de self-test. (2) prosa del contrato decía `longmemeval_subset` → corregida a `longmemeval`. (4) `bool(merged["commit"])` era débil → `!= "unknown"`; Verify del Step 2 decía 18/18 → 20/20. (3) commit previo en el artefacto → declarado en Notas.
- **Veredicto:** ✅ approve

## Notas
- `evals/results/longmemeval_v0100_official.json` (precedente) mete `dataset_file` con ruta absoluta del host: el resumen nuevo NO repite eso (riesgo #1 del plan).
- `memory_bench.py` no recibe `--summary-out` (decisión Spec #5); su reporte sigue en `metricas/`.
- Fix mínimo en `beir_recall_bench.py` §main: el `except` compartido borraba `vantadb_version` cuando `md.version("sqlite-vec")` fallaba (sqlite-vec no instalado) → el artefacto decía `"vantadb_py": "unknown"`. Un try por paquete; ahora `0.9.0` / `not-installed`.
- El subset north-star es n=5: las celdas son deterministas pero NO certifican el gate (BENCHMARKS §19). La corrida completa de 500q queda fuera de esta tarea (30+ min por 5 preguntas en este host).
- `commit` en el artefacto = HEAD al momento de medir (`61bca3b`, con los scripts `--summary-out` en el working tree): el artefacto se commitea después, así que su propio hash no está adentro. Ordenamiento inherente de un artefacto generado pre-commit; reproducible con `git show 61bca3b` + el comando registrado.
- `ponytail:` helper de ~35 líneas duplicado en los dos scripts standalone (sync con comentario cruzado) — techo: si un tercer consumidor lo necesita, extraer a módulo compartido.
- Release N/A: no cambia API pública del motor, ni bindings, ni CLI del producto (`--summary-out` es de un dev-bench script).
