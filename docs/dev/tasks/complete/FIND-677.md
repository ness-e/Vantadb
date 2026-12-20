---
title: "FIND-677: runner BEAM opt-in con --data, ingesta única y caché .npz"
kind: task
status: in-progress
description: "evals/eval_beam.py ejecuta BEAM (chat + probing_questions) sobre el harness VER-08: una ingesta por conversación (fin del O(n²) por pregunta), juez determinista sin LLM, caché .npz reusada y modo rag opcional con aviso sin key; evals/data/README.md corrige licencia (CC BY-SA 4.0) y split (128K)."
id: FIND-677
type: feature
---

# FIND-677: runner BEAM opt-in con --data, ingesta única y caché .npz

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-20-backlog-codigo-workspace-8.md` (Task 9)
- **Fuente:** Backlog `FIND-677` (fila del lote workspace 8)
- **Esfuerzo:** 🟠 3-5d (Appetite 3d)
- **Prioridad:** 🟡 Media
- **Tipo:** Python (eval runner) + harness
- **Turns estimados:** 15-30
- **Medición:** `rg -c beam evals/runners/adapters.py` → `5` (skip registrado, FIND-198); `evals/data/` sin script BEAM → sigue sin dataset commiteado al cerrar (el runner no lo necesita para `--self-test`)
- **Creado:** 2026-12-20
- **last-synced:** 2026-12-20
- **Estado (task status):** ⏳ IN PROGRESS
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** steps en §Steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `evals/eval_beam.py` (nuevo; importa `memory_harness`) · `evals/runners/head_to_head.py` (importa `run_harness`, `_load_questions`, `sha256_file`) · `evals/data/precompute_embeddings.py` (importa `session_text`/`chunk_session_text`/`EMBED_MODEL`/`EMBED_DIMS`) · `evals/memory_harness.py` (CLI propia) |
| Callees | `evals/calibration.py` (ECE, ya importado por el harness) · bindings `vantadb` (store real) · `fastembed` opcional (embeddings; sin él, BM25) · stdlib (`ast`, `json`, `pathlib`, `argparse`) |
| Implicaciones | `run_harness` gana un parámetro keyword-only con default `False`: el reporte por default queda **byte-idéntico** (ninguna clave nueva). No cambia contrato público de Rust/SDK. No se commitea dataset ni artefacto `.npz` (`.gitignore:165-166`). Sin dependencias nuevas. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `evals/memory_harness.py` (1104 L) · `evals/eval_longmemeval.py` (1152 L) · `evals/data/precompute_embeddings.py` (241 L) · `evals/data/README.md` (49 L) · `evals/runners/adapters.py` §BEAM (`:493-516`, `:556-557`, `:571`) · `.opencode/references/definition-of-done.md` · `.opencode/references/clean-code-clean-architecture.md` Apéndice V · `.opencode/task-system/prompts/pipeline-full.md` · plan file · `docs/dev/tasks/FIND-676.md` y `docs/dev/tasks/complete/FIND-198.md` (precedente del registro BEAM).
- **Archivos referenciados hacia dentro (imports/dependencias):** `memory_harness` importa `calibration` (mismo directorio) · `precompute_embeddings` importa `eval_longmemeval` · `head_to_head` importa `memory_harness.run_harness` y `adapters` · `eval_beam.py` importará `memory_harness` (no `adapters`: arrastraría mem0/zep/letta sin necesidad).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n 'memory_harness'` en `evals/` → `head_to_head.py:35`, `precompute_embeddings` (solo `eval_longmemeval`), `adapters.py:83-85` (importa `VantaStore` de `memory_harness`); `evals/data/README.md` citado por `adapters.py:502,515,557` y por el plan. Ninguno depende de la forma del reporte por default.
- **Veredicto impacto:** **bajo-medio** — parámetro nuevo con default que no cambia el camino existente; runner nuevo opt-in; corrección documental (licencia/split) en un README. Cero cambios en `src/**`, `vanta-memory/**`, `vantadb-python/**`.

## Contrato

"`python evals/eval_beam.py --self-test` pasa offline (fixture sintético, sin dataset, sin vantadb): parsea `chat` (role/content/index/question_type) y `probing_questions` (string → `ast.literal_eval`), mapea `source_chat_ids` a turnos con soporte oro, y corre `run_harness` con INGESTA ÚNICA por conversación (puts de documentos == turnos únicos + 1 canary de aislamiento, `reused_docs` == turnos × (preguntas−1)); sin `--data` el runner imprime el aviso con la URL de descarga y sale 2 sin descargar nada; `python evals/memory_harness.py --self-test` pasa y `python evals/runners/head_to_head.py --self-test` no regresa (su check 8 falla igual en HEAD); el dataset (CC BY-SA 4.0) no se commitea."

## Spec (SDD — decisiones por evidencia)

> La solución agrega un parámetro público al harness (`ingest_once`) y un runner nuevo → feature-add para SDD.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo eliminar el O(n²) | A: parámetro `ingest_once` en `run_harness` (reuso real, un ns compartido por conversación) / B: store wrapper que deduplica `put` (no puede redirigir el ns de búsqueda, que sale del qid) / C: fork del runner en `eval_beam.py` (duplica ~240 L) | A | ✅ decidido-por-evidencia (`memory_harness.py:491-501`: ingesta por `ns = prefix/qid`; la búsqueda `:535` usa el mismo ns) |
| 2 | Unidad de sesión en BEAM | A: turno (lista de mensajes dentro del batch) / B: batch completo / C: mensaje individual | A | ✅ decidido-por-evidencia: el gold de BEAM es `source_chat_ids` (ids de mensaje); el turno es el contenedor mínimo estable y ordenado, el batch es arbitrario y el mensaje haría `recall_all@5` estructuralmente imposible |
| 3 | Soporte oro | A: `source_chat_ids` (lista, listas anidadas o dict de listas: first/second_statement, original/updated_info, first/second_event) → turnos que contienen esos mensajes / B: no intentar gold nunca | A | ✅ decidido-por-evidencia: el fixture real de `probing_questions.json` lo trae por tipo (incluido `instruction_following`); `abstention` no lo trae por diseño → se declara NO soportada, `recall_all` no se fabrica |
| 4 | Abstención | A: sufijo `_abs` en el qid (reusa el proxy del harness) / B: métrica propia | A | ✅ decidido-por-evidencia (`memory_harness.py:98-100`, `:600-624`) |
| 5 | Caché de embeddings | A: mismo contrato `.npz` (`keys` sha256 + `vecs` float32 384d) del harness / B: caché propio por conversación | A | ✅ decidido-por-evidencia (`eval_longmemeval.py:195-237`, `precompute_embeddings.py:199-226`) |
| 6 | Modo rag | A: opcional, con `OPENAI_API_KEY` + paquete `openai`; scoring léxico existente; sin key → aviso y el reporte queda retrieval | B: no implementarlo | A (la key decide; nunca una llamada LLM en el camino default) |
| 7 | Dónde vive el runner | A: `evals/eval_beam.py` standalone que importa `memory_harness` / B: dentro de `adapters.py`/`head_to_head` (BEAM no es un memory system instalable) | A | ✅ decidido-por-evidencia (`adapters.py:496-516`: BEAM ya es skip documentado, no store) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `run_harness(..., ingest_once=False)` (default) produce el MISMO reporte que hoy: sin claves nuevas, mismo orden de ingesta, misma write-quality.
  - El dataset BEAM **nunca** se commitea (CC BY-SA 4.0; `evals/data/README.md`); el runner funciona sin dataset (`--self-test`) y avisa con la URL si falta `--data`.
  - Modo retrieval = 0 llamadas LLM; el juez es el determinista del harness.
  - `recall_all` sin soporte oro NO se reporta como 0: se declara no calculable (`None`) y se informa el conteo.
  - El `.npz` no se commitea (`.gitignore:165-166`).
- **Comandos de verificación:** `python evals/eval_beam.py --self-test` → `beam selftest: OK`; `python evals/memory_harness.py --self-test` → `memory_harness selftest: OK`; `python evals/runners/head_to_head.py --self-test` → OK; `python evals/eval_beam.py` (sin `--data`) → aviso + exit 2.
- **Deuda pendiente:** ninguna de código. El QA-level de BEAM (LLM-as-judge upstream) queda fuera por diseño (owner Q1: reporte manual). El track 10M puede generar GB de `.npz` (declarado en el docstring).

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | `--self-test` OK con fixture sintético + aviso sin `--data` + ingesta única asertada + harness/head_to_head self-tests verdes |
| **Commit** | Commit atómico, conventional commit, verificación mecánica (self-tests re-ejecutados) |
| **Release** | N/A (runner de evals, sin release) — justificado |

## Herramientas necesarias

- Terminal Python (`python`) — sin cargo (no se toca Rust).
- `codegraph_codegraph_explore` / `codebase-memory` para blast radius (árbol `evals/`).

**Skills cargadas (SDP):** `campaign-executor`, `progreso` (base) · `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`, `doubt-driven-development` (lifecycle BUILD; `frontend-ui-engineering` descartada: no hay UI en esta tarea). `SDP: v3, 7 skills, pinned=[]`.

## Investigation Notes

- **Formato upstream verificado por código-fuente (no por dataset):** `src/beam/download_dataset.py` de `mohammadtavakoli78/BEAM` escribe `chat.json` = lista de batches `{batch_number, time_anchor, turns: [[mensaje, ...], ...]}` y `probing_questions/probing_questions.json` = `ast.literal_eval(<string HF>)` volcado a JSON. Los mensajes llevan `role`, `content`, `id`, `question_type` (p.ej. `main_question`), `time_anchor` (`light.py` lee `role`/`content`/`id`).
- **`probing_questions.json` por tipo:** dict `{question_type: [pregunta, ...]}` (10 tipos); cada pregunta trae `question`, `rubric`, campos específicos del tipo y, en la mayoría, `source_chat_ids` (ids de mensaje; puede ser dict de listas o listas anidadas). `abstention` no lo trae por diseño; `instruction_following` sí.
- **Split real:** el README upstream lista 128K / 500K / 1M / 10M (20/35/35/10 conversaciones); el árbol del repo nombra la carpeta `chats/100K` para el split de 128K y la card HF usa `100K`. La card decía 100K → se documenta el par 128K (etiqueta del paper) / `100K` (carpeta y split HF).
- **Magnitud del O(n²):** `chats/1M/1` tiene **20** preguntas de sondeo (10 tipos × 2), no ~105: `105` es la columna upstream "# Answer Assistant Questions" (estadística de generación del chat, otra métrica). El O(n²) es real (20× el haystack) y el runner lo elimina igual.
- **Licencia:** el README upstream separa CODE (MIT) y BEAM Benchmark (**CC BY-SA 4.0**) → `evals/data/README.md:33-41` decía MIT (incorrecto) y se corrige. `adapters.py` sigue diciendo MIT en el skip: fuera de la zona exclusiva → se declara al orquestador.
- **Tamaño:** ~4.6 MB `chat.json` + ~4.3 MB `chat.pickle` por conversación (track 1M medido en el Paso 0); 10M = GB.
- **O(n²):** `run_harness` re-ingiere el haystack por pregunta (`memory_harness.py:491-501` en HEAD); `chats/1M/1` tiene **20** preguntas de sondeo → 20× el haystack por conversación.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 (5/5 steps ✅) |
| % completado | 100% (pendiente: review P2-01 y commit) |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — no toca trust boundaries del producto: lee JSON local del usuario y escribe un reporte JSON. Riesgo real: `ast.literal_eval` sobre el string de `probing_questions` (seguro por diseño: solo literales, nunca `eval`) y no commitear el dataset. Sin dependencias nuevas (numpy/openai ya son opcionales del entorno).
- [x] **PERFORMANCE** — la tarea ES la optimización: la ingesta pasa de O(preguntas × sesiones) a O(sesiones) por conversación. Baseline declarado: `run_harness` actual (una ingesta por pregunta); medición: `reused_docs` y `docs` en el reporte + asserts del self-test (3 preguntas × 2 sesiones → 2 puts, 4 reusadas).

## Steps

### Step 1: RED — self-test de `ingest_once` en el harness (falla hoy)
- **Archivos:** `evals/memory_harness.py`
- **Acción:** agregar al `_selftest` el bloque que exige `run_harness(..., ingest_once=True)`: store contador, 3 preguntas sobre el mismo haystack → 2 puts (no 6), `reused_docs == 4`; y que el modo default siga ingiriendo 6 sin la clave nueva.
- **Verify:** `python evals/memory_harness.py --self-test` → FALLA (`TypeError: run_harness() got an unexpected keyword argument 'ingest_once'`)
- **Estado:** ✅ COMPLETED (RED medido: `TypeError: run_harness() got an unexpected keyword argument 'ingest_once'` en `:820`)

### Step 2: GREEN — `ingest_once` en `run_harness`
- **Archivos:** `evals/memory_harness.py`
- **Acción:** dedupe de docs por `(ns, sid)` cuando `ingest_once=True` (ns compartido = `namespace_prefix`), contadores `reused_docs`/`sid_text_conflicts` solo en ese modo, búsqueda y aislamiento por pregunta sin cambios.
- **Verify:** `python evals/memory_harness.py --self-test` → OK; `python evals/runners/head_to_head.py --self-test` → OK
- **Estado:** ✅ COMPLETED (`memory_harness selftest: OK`). `head_to_head --self-test`: check 8 (write-quality de Mem0Store) FALLA igual en HEAD (medido con `git stash` del cambio): pre-existente del entorno, sin regresión; declarado al orquestador.

### Step 3: RED/GREEN — `eval_beam.py`: parsing y conversión a schema del harness
- **Archivos:** `evals/eval_beam.py` (nuevo)
- **Acción:** `flatten_turns` (batches/planes/turnos/mensajes con role/content/id/index/question_type), `parse_probing_questions` (string → `ast.literal_eval`; dict por tipo o lista), `gold_chat_ids` (lista o dict de listas), `to_harness_questions` (turnos → sesiones; `source_chat_ids` → `answer_session_ids`; `abstention` → sufijo `_abs`; stats de no-soporte y ids sin mapear).
- **Verify:** `python evals/eval_beam.py --self-test` (asserts de parsing)
- **Estado:** ✅ COMPLETED (asserts 1-3 del self-test + smoke de un dump HF `{"chat": ..., "probing_questions": "<string>"}`)

### Step 4: GREEN — runner por conversación con ingesta única + caché `.npz` + modo rag
- **Archivos:** `evals/eval_beam.py`
- **Acción:** `run_conversation` (reusa `run_harness(..., ingest_once=True)`, post-procesa recall sobre soporte oro y por tipo, declara no calculables), `--data` (archivo/dir/split), aviso honesto sin `--data`, `--embed-cache` (load/save por conversación), `--mode {retrieval,rag}` con aviso sin key, agregado multi-conversación + markdown + JSON.
- **Verify:** `python evals/eval_beam.py --self-test` → OK; `python evals/eval_beam.py` → aviso + exit 2
- **Estado:** ✅ COMPLETED (`beam selftest: OK`; aviso con URL + `exit=2`; mutation check: forzando `ingest_once=False` el assert falla con 12 puts)

### Step 5: Docs + verificación completa
- **Archivos:** `evals/data/README.md` · `docs/dev/tasks/FIND-677.md`
- **Acción:** corregir BEAM (CC BY-SA 4.0, split 128K/carpeta 100K, URLs, nunca CI) y registrar el cierre. Re-ejecutar los 3 self-tests + `Medición:`.
- **Verify:** los 3 self-tests verdes + `rg -c beam evals/runners/adapters.py` → 5 (sin cambio)
- **Estado:** ✅ COMPLETED (README corregido; medición re-ejecutada: `5`, sin cambio)

## Dependencias

- FIND-676 wave 1 (no comparte fichero) — declarada en el plan; sin dependencia real de código.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador (`vanta-review`; tier fast: `evals/**` no está en la tabla adversarial).

- **Revisor:** vanta-review (sesiones `ses_d6db3ecfdffeZ4agp55OMRhjuQ`, rondas 1 y 2)
- **Premisa (H-07):** confirmada por el revisor (ronda 2, cita literal): `Medición: rg -c beam evals/runners/adapters.py -> 5` re-ejecutada, sin cambio desde HEAD; hechos upstream re-verificados por él (split 128K/carpeta 100K; dataset CC BY-SA 4.0). La magnitud "~105 preguntas" quedó REFUTADA (son 20) y corregida.
- **Enfoque:** reuso de `run_harness` con `ingest_once` (no fork) y unidad de recuperación = turno mapeada contra `source_chat_ids`.
- **Cómo se probó:** el revisor corrió ambos self-tests, `ruff check`, los mutation checks (forzar `ingest_once=False` y anular el canary fallan) y reprodujo F1/F4/F7 contra datos reales del upstream (625 turnos, 20 preguntas, `event_ordering` 18 turnos mapeados).
- **Ronda 1 (2026-12-20):** ❌ cambios requeridos — 14 hallazgos (1 crítico, 3 altos, 7 medios, 3 bajos): HF dump con 0 turnos y exit 0; métricas de ingesta cambiadas por mover la serialización fuera del timer; serialización antes del dedupe; gold anidado descartado; `literal_eval` sin catch; contadores de "sin gold" inconsistentes; `recall_all` estructuralmente 0 con `|gold| > k`; aislamiento tautológico; gaps del self-test; premisa pre-rellenada por el autor; hechos de premisa erróneos (105 vs 20; `instruction_following` sí trae gold); caché decorativa sin fastembed; aliases especulativos; aviso con split 128K.
- **Ronda 2 (2026-12-20):** ✅ approve (relanzada con el modelo de la sesión tras agotarse el límite de uso del pin original: fallback declarado). Resolvió 12 de 14 y marcó: F8 parcial (el canary cubre fugas entre namespaces; la mitad key-membership queda declarada vacua vía `ingest.isolation_note`), F10 parcial (la línea de premisa la reescribió el revisor), F11 abierto (la línea ~105 del task file se corrigió después). Nuevos low/nits 15-22: corregidos el canary reportado aparte (`canary_docs`), ingesta streaming sin buffer, fast path de identidad en el dedupe, lista `skipped` en el payload, `_fmt` de latencias agregadas, split HF del README y separación abstención/gold en `gold_stats`; aceptado F18 (`find_spec` como señal del aviso, declarado: si fastembed está instalado pero no carga, no hay aviso).
- **Veredicto:** ✅ approve (ronda 2) con residuales declarados (F18); la tarea cierra COMPLETED.

## Notas

- `evals/data/README.md` se corrige en este carril; la fila del plan/Backlog y el string "MIT" de `adapters.py:31,499,513,557` son de archivos compartidos → los actualiza el orquestador (declarado, no tocado).
- **Pre-existente, no introducido acá:** `python evals/runners/head_to_head.py --self-test` falla el check 8 (write-quality de `Mem0Store`: `get` no devuelve `source`) igual en HEAD, medido con `git stash` del cambio → sin regresión; candidato a fila `FIND-*`.
- **Pre-existente, no introducido acá:** `pwsh scripts/validate-docs-coverage.ps1` sale 1 con gaps ajenos al diff (`src/error.rs` → `EMBEDDED_SDK.md`, skills mirror drift).
- `ponytail:` el caché `.npz` de `eval_beam.py` duplica ~20 L del formato de `eval_longmemeval.py` porque cada harness posee su propio dict `_EMBED_CACHE`; techo conocido: extraer a un módulo común si aparece un tercer consumidor.
- `ponytail:` unidad de recuperación = turno; el mapeo `Session N` de las referencias narrativas upstream no es derivable de `chat.json` sin el dataset → se documenta el límite.
- `ponytail:` en modo `ingest_once` el aislamiento se comprueba con UN canary por conversación, no por pregunta: suficiente para observar una fuga entre namespaces, barato.
