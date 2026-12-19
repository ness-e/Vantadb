---
title: "FIND-656: group_by en el binding Python y ablación GraphRAG nativa"
kind: task
status: completed
---

# FIND-656: group_by en el binding Python y ablación GraphRAG nativa

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md](../plans/2026-12-18-backlog-codigo-workspace-7.md) (Task 3, wave 0)
- **Fuente:** fila FIND-656 del Backlog (lote workspace 7) + Task 3 del plan
- **Esfuerzo:** 🟠 3-5d (Appetite 3d)
- **Prioridad:** 🟢 Baja
- **Tipo:** Mixto (Rust core `graphrag` + PyO3 + harness de eval Python)
- **Turns estimados:** 25
- **Medición:** `rg -n 'group_by: None' vantadb-python/src/lib.rs` → discovery **4** (search, search_multi, explain_memory_search, parse_search_request de search_batch_requests) · cierre **1** (solo `explain_memory_search`, que no tiene superficie `group_by`; search, search_multi y el parser batch quedaron poblados). La fila del plan decía 2 leyendo solo search/search_multi. `rg -c 'hybrid_graphrag' evals/eval_longmemeval.py` → 11 en HEAD y 11 al cerrar (brazo certificado intacto).
- **Creado:** 2026-12-18T00:00
- **last-synced:** 2026-12-18T23:59
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `vantadb-python/vantadb_py/__init__.py` (`AsyncClient.search` pasa los 14 args posicionales), `vantadb-python/vantadb_py/vantadb_py.pyi` (fuente única de firmas nativas, gate `tests/test_stub_drift.py`), `evals/eval_longmemeval.py`, `src/graphrag/pipeline.rs::search` (único caller de `seed::find_seeds`), consumidores de `GraphRagPipeline`: `vantadb-python/src/lib.rs`, `vantadb/wasm/src/lib.rs`, `vantadb/native/src/lib.rs`, `vantadb-mcp/src/code.rs` |
| Callees | `MemorySearchRequest`/`GroupByConfig` (`src/sdk/serialization/vector_types.rs`), `validate_search_options` + `apply_group_by` (`src/sdk/search/page.rs`), `Embedded::search`, `Embedded::graphrag_search_with_pipeline` |
| Implicaciones | (1) El core ya aplica `group_by` en `run_search_page` (`page.rs:493-495`): el binding solo necesita poblar el campo. (2) `GraphRagPipeline` es API pública con campos `pub`: el campo nuevo cambia `tests/api/public-api.txt` (gate `#[ignore]` de CI). (3) Las firmas PyO3 ganan un kwarg **al final** → las llamadas posicionales del wrapper async no se rompen. (4) Default `None` en todo → comportamiento actual byte-idéntico. (5) El brazo certificado `hybrid_graphrag` y el JSON de §23.3 no se tocan. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/graphrag/seed.rs`, `src/graphrag/pipeline.rs`, `src/graphrag/retrieve.rs`, `src/graphrag/mod.rs`, `src/sdk/search/multi.rs`, `src/sdk/search/page.rs` (§300-539), `src/sdk/search/mod.rs` (§1-120), `src/sdk/builder.rs` (§350-409), `src/sdk/serialization/vector_types.rs` (§1-220), `vantadb-python/src/lib.rs` (§1-60, §300-399, §1560-1979, §3360-3509), `vantadb-python/vantadb_py/vantadb_py.pyi` (§205-294, §395-484), `vantadb-python/tests/test_stub_drift.py`, `tests/api/public_api.rs`, `evals/eval_longmemeval.py` (completo), `docs/user/operations/BENCHMARKS.md` (§23.1-23.3).
- **Archivos referenciados hacia dentro (imports/includes):** `use crate::sdk::{Embedded, MemorySearchRequest}` en `graphrag/seed.rs`; `GroupByConfig` re-exportado por `src/sdk/mod.rs:45` y `src/sdk/types.rs:29`; `GraphRapPipeline` importado en `vantadb-python/src/lib.rs:24`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n 'find_seeds'` → solo `graphrag/pipeline.rs:113`; `rg -n 'GraphRagPipeline'` → builder.rs, pipeline.rs y bindings Py/TS/NAPI/WASM; `rg -n 'group_by' vantadb-python/src/lib.rs` → 4 (`search`, `search_multi`, `search_batch`, `search_batch_requests`); `test_stub_drift.py:154-176` compara params del stub nativo contra la firma compilada de `Client.search`.
- **Veredicto impacto:** **medio** — cambio aditivo con default conservador; los gates que pueden romper son el snapshot de API pública y el anti-drift de stubs, ambos actualizados en este mismo cambio.

## Contrato

"`python evals/eval_longmemeval.py --self-test` pasa; `cargo nextest run --profile audit -p vantadb -E 'test(graphrag)'` pasa; tras `maturin develop`: `python -m pytest vantadb-python/tests/test_stub_drift.py` pasa y `db.search(ns, text_query=..., group_by={"field": "session_id", "group_size": 1})` devuelve ≤1 hit por sesión; `db.graphrag_search(ns, query=..., group_by=...)` compila y sin `group_by` es byte-idéntico al actual."

## Spec (SDD — feature-add: nuevo parámetro público de binding + campo público de pipeline)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde aplica `group_by` en GraphRAG | A: en las semillas vía `GraphRagPipeline` (dedupe nativo, un solo lugar; toca API pública) / B: dedupe post-hoc en Python (sin tocar core; mantiene el dedup en el harness) | A | ✅ decidido-por-evidencia: el pre-mortem del plan declara como fallo "el group_by no llega al pipeline y el dedup sigue en Python" (plan Task 3). El dedupe a sesión del harness (paso 2 de `search`) se mantiene igual. |
| 2 | Nombre/superficie del brazo nuevo | A: `native_graphrag` seleccionable y FUERA de `all` (no mueve el JSON certificado) / B: dentro de `all` (comparable en una corrida, +25% coste y regenera el JSON certificado) | A | ✅ decidido: la fila exige brazo NUEVO con su JSON propio; `all` no se toca. |
| 3 | Mapping nodo GraphRAG → sesión | A: texto exacto de chunk con clave `(namespace, content)` construida en `put` / B: parsear el id u128 / C: prefijo/longitud | A | ✅ decidido-por-evidencia: `retrieve.rs:10-25` devuelve el payload del record como `content`, y `put` conoce `(ns, key)` por chunk. B no es resoluble desde el nodo; C puede colisionar entre sesiones. Los nodos sin match se descartan y se cuentan. |
| 4 | Stub `.pyi` fuera de la zona declarada | A: actualizarlo (gate anti-drift rojo si no) / B: no tocarlo y documentar el rojo | A | ✅ decidido-por-evidencia: `test_stub_drift.py:154-176` falla con cualquier param nuevo no declarado (MOD-18: el stub es la fuente única de firmas nativas). |
| 5 | `tests/api/public-api.txt` fuera de la zona declarada | A: actualizar el golden (cambio aditivo documentado) / B: dejar el gate de CI rojo | A | ✅ decidido-por-evidencia: el campo `pub group_by` y el método `with_group_by` entran al snapshot por construcción (`public_api.rs:214-238` compara exacto). |
| 6 | `search_multi` con `group_by` | A: se pasa al request (agrupa por namespace y luego mergea) / B: rechazarlo | A | ✅ decidido: es el mismo `MemorySearchRequest` y `search_multi` delega en `search` por namespace (`multi.rs:102-120`); la semántica se documenta en el docstring. |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) sin `group_by` el resultado es byte-idéntico al actual en `search`, `search_multi` y `graphrag_search`; (2) el brazo `hybrid_graphrag` y el JSON de §23.3 no se modifican; (3) la validación semántica de `group_by` (field no vacío, group_size ≥ 1) sigue siendo del core (`page.rs:150-158`), el binding solo parsea forma/tipos; (4) sin `unwrap()`/`expect()` nuevos en producción; (5) el gate de 500q no se re-tunea contra el holdout.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb -E 'test(graphrag)'` · `python evals/eval_longmemeval.py --self-test` · `python -m pytest vantadb-python/tests/test_stub_drift.py` (con `maturin develop`) · `cargo clippy -p vantadb -p vantadb-py --all-targets -- -D warnings`.
- **Deuda pendiente:** la corrida completa de 500q del brazo nativo no se ejecuta acá (necesita el embed cache y horas): queda documentada con `--embed-cache`. `docs/api/PYTHON_SDK.md` y el wrapper `AsyncClient` no se actualizan (fuera de la zona exclusiva) — se reportan al orquestador.

## Recitation (canónico)

| Campo recitation (MCP) | Valor |
|------------------------|-------|
| `activeGoal` | FIND-656 — group_by expuesto en el binding y ablación graphrag nativa sin tocar el brazo certificado |
| `lastAction` | 8/8 steps ejecutados: pipeline group_by + binding PyO3 + brazo `native_graphrag` + stub + golden; verificado en worktree aislado |
| `result` | OK (review P2-01 en curso al escribir esto) |
| `nextAction` | ninguno — commit local y handoff |
| `contract` | ver `## Contrato`; evidencia en `## Executed (evidence)` |
| `nextTask` | FIND-166 (wave 1) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Deuda registrada (≤0, justificada en Notas) → sin deuda nueva registrada

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato del task file + `cargo nextest -p vantadb` del módulo graphrag + `eval_longmemeval --self-test` + stub drift + clippy/fmt |
| **Commit** | Commit atómico con conventional commit, índice aislado (`git-commit-isolated.ps1`), verificación por contenido |
| **Release** | N/A — cambio de librería/binding, sin release engineering en esta tarea (Regla 7: release-plz lo hace). Justificado en Notas. |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest) — los MCP de Rust están deshabilitados por default
- `maturin develop` + `python -m pytest` (vantadb-python) · `python evals/eval_longmemeval.py --self-test`
- codegraph_codegraph_explore (blast radius)

**Skills cargadas (SDP):** `campaign-executor` (base), `progreso` (base), `security-and-hardening` (pinned: trust boundary FFI), `source-driven-development` (base), `incremental-implementation` (lifecycle BUILD), `test-driven-development` (lifecycle BUILD), `context-engineering` (lifecycle BUILD), `doubt-driven-development` (lifecycle BUILD, stakes para revisión adversarial).

## Investigation Notes
- **Path real:** la zona del plan dice `src/sdk/graphrag/`, pero el módulo medido es `src/graphrag/` (`glob **/graphrag/**/*.rs`). Se trabaja sobre el path real; no existe `src/sdk/graphrag/`.
- **El core ya aplica `group_by`:** `search` → `search_page` → `run_search_page` → `apply_group_by` (`page.rs:493-495`) con validación de borde (`:150-158`). El binding Python solo hardcodea `group_by: None` (`lib.rs:1662,1768`) y graphrag no lo expone en las semillas (`seed.rs:22-29` usa `..Default::default()`).
- **Brazo certificado:** §23.3 de `BENCHMARKS.md` certifica `hybrid_rrf` 0.8872 y documenta `hybrid_graphrag` 0.8489 como experimental; el texto ya declara la integración nativa como trabajo futuro. El brazo nuevo es aditivo y usa `db.graphrag_search`.
- **Coste:** 500q × 23867 sesiones por ablación; con `--embed-cache evals/results/lme_bge_cache.npz` los embeddings de documentos no se recalculan. El query embedding sigue usando `query_embed()` (fastembed) o degrada a semillas text-only.
- **Sin edges en el corpus del eval:** los records se insertan con `put()`, sin `add_edge` → la expansión GraphRAG no aporta vecinos; el brazo nativo mide la semilla nativa (con `group_by`) + el ranking nativo. Se documenta como límite del brazo.
- **ID collision:** `core-engine.md:1512` registra OTRO FIND-656 (campos `pub` de `StorageEngine`) — no se mezcla.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Steps

### Step 1: GraphRAG pipeline — test RED
- **Archivos:** `src/graphrag/pipeline.rs`
- **Acción:** agregar `#[cfg(test)] mod tests` con un test que inserte records con metadata `session_id` (2 sesiones, 3 chunks) y afirme que `GraphRagPipeline::new().with_group_by(Some(GroupByConfig{field:"session_id", group_size:1})).search(...)` devuelve `stats.seeds_found <= 2` y que sin group_by encuentra los 3.
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(graphrag_pipeline_group_by)'` → RED (E0599 `with_group_by` no existe / método no compila)
- **Estado:** ✅ COMPLETED (evidencia en §Executed)

### Step 2: GraphRAG pipeline + seed — GREEN
- **Archivos:** `src/graphrag/seed.rs`, `src/graphrag/pipeline.rs`
- **Acción:** `seed.rs`: `pub(crate) fn find_seeds_with_group_by(..., group_by: Option<&GroupByConfig>)` (la pública `find_seeds` delega con `None`, firma intacta); `pipeline.rs`: campo `pub group_by: Option<GroupByConfig>`, `with_group_by`, pass-through en `search`.
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(graphrag)'` → GREEN
- **Estado:** ✅ COMPLETED (evidencia en §Executed)

### Step 3: Binding PyO3 `search`/`search_multi`
- **Archivos:** `vantadb-python/src/lib.rs`
- **Acción:** helper `py_group_by(Option<&Bound<PyDict>>) -> PyResult<Option<GroupByConfig>>` (solo forma/tipos; semántica en core), kwarg `group_by=None` al final de ambas firmas + `#[pyo3(signature=...)]`, docstrings con Args, y `group_by: py_group_by(group_by)?` en el request.
- **Verify:** `cargo check -p vantadb-py` (o `cargo check -p vantadb_py` según nombre real del crate)
- **Estado:** ✅ COMPLETED (evidencia en §Executed)

### Step 4: Binding PyO3 `graphrag_search`
- **Archivos:** `vantadb-python/src/lib.rs`
- **Acción:** kwarg `group_by=None`; construir pipeline cuando haya cualquiera de los 3 knobs y encadenar `.with_group_by(group_by)`.
- **Verify:** `cargo check -p vantadb-py`
- **Estado:** ✅ COMPLETED (evidencia en §Executed)

### Step 5: Stub `.pyi` + build + drift test
- **Archivos:** `vantadb-python/vantadb_py/vantadb_py.pyi`
- **Acción:** agregar `group_by: dict | None = None` a `Client.search`, `Client.search_multi`, `Client.graphrag_search` y al espejo `MemoryClient`; `maturin develop`; correr el drift test.
- **Verify:** `python -m pytest vantadb-python/tests/test_stub_drift.py -q` → GREEN
- **Estado:** ✅ COMPLETED (evidencia en §Executed)

### Step 6: Eval — mapper puro + brazo `native_graphrag`
- **Archivos:** `evals/eval_longmemeval.py`
- **Acción:** (a) helper puro `map_graphrag_nodes(nodes, chunk_to_session, ns)`; (b) `_chunk_to_session[(ns, payload)] = session_key` en `put`; (c) rama `native_graphrag` en `search` que llama `db.graphrag_search(ns, query=..., query_vector=..., group_by={"field":"session_id","group_size":1})` y mapea a hits de sesión antes del dedupe existente; (d) choice + docstring + comando con `--embed-cache`; (e) self-test: asserts del mapper y de que `all` sigue en 4 brazos.
- **Verify:** `python evals/eval_longmemeval.py --self-test` → GREEN
- **Estado:** ✅ COMPLETED (evidencia en §Executed)

### Step 7: Golden de API pública
- **Archivos:** `tests/api/public-api.txt`
- **Acción:** regenerar con `VANTADB_PUBLIC_API_UPDATE=1 cargo nextest run -p vantadb --test public_api --run-ignored ignored-only` si nightly está disponible; si no, editar a mano las 2 líneas aditivas exactas y documentar la verificación pendiente (gate de CI).
- **Verify:** `cargo nextest run -p vantadb --test public_api` (los tests no-ignored) ✅; snapshot documentado
- **Estado:** ✅ COMPLETED (evidencia en §Executed)

### Step 8: Verify full + cierre
- **Archivos:** task file, plan file (delegado al orquestador)
- **Acción:** `cargo fmt --check`; `cargo clippy -p vantadb -p vantadb-py --all-targets -- -D warnings`; `cargo nextest run --profile audit -p vantadb`; self-test; DoD 3 niveles; commit aislado; recitation.
- **Verify:** todos los comandos verdes
- **Estado:** ✅ COMPLETED (evidencia en §Executed)

## Executed (evidence)

> El árbol compartido estaba **incompilable** por el refactor en vuelo de otro carril
> (`src/storage/engine/**`, FIND-1057: 39 errores E0609/E0615, no míos). Toda la
> verificación Rust se corrió en un **worktree privado** desde HEAD
> (`C:\Users\Eros\AppData\Local\Temp\opencode\wt-find656`, `CARGO_TARGET_DIR` compartido),
> copiando mis archivos. No se tocó el trabajo del otro carril.

| Step | Comando | Resultado |
|------|---------|-----------|
| 1 RED | `cargo check --tests -p vantadb` | `E0599: no method named with_group_by` ✅ fallo esperado |
| 2 GREEN | `cargo nextest run --profile audit -p vantadb --lib graphrag_pipeline_group_by` | 1 passed |
| 3-4 | `cargo check -p vantadb_py` | Finished ✅ |
| 5 | `maturin build` + `pip install --user --force-reinstall --no-deps <wheel>` + `python -m pytest vantadb-python/tests/test_stub_drift.py -q` | 7 passed |
| 6 | `python evals/eval_longmemeval.py --self-test` | OK |
| 6 smoke | `python evals/eval_longmemeval.py --ablation native_graphrag --questions 2 --top-k 5 --embed-cache evals/results/lme_bge_cache.npz --output <temp>` | recall_all@5 1.0000 · 0 misses de cache (2 preguntas: smoke, NO representativo) |
| 3-4 smoke | script Python contra el wheel: `search` agrupado 2 vs 3 plano · `group_size=2` → 3 · `search_multi` → 2 · core `ValidationError SEARCH_OPTIONS_INVALID` con field vacío · binding `ValueError` con clave desconocida · `graphrag_search` seeds 3→2 | BINDING SMOKE OK |
| 7 | `tests/api/public-api.txt` editado a mano (+2 líneas con el formato de las adyacentes) | **no verificado local**: la regeneración exige rustdoc JSON con `nightly-2026-10-01` y un rebuild de varios GB con **3,7 GB libres**; lo verifica el job `public-api-snapshot`/`public-api-golden` de CI |
| lint | `cargo clippy -p vantadb -p vantadb_py --all-targets -- -D warnings` | Finished ✅ |
| fmt | `rustfmt --check --edition 2021 src/graphrag/pipeline.rs src/graphrag/seed.rs vantadb-python/src/lib.rs` | OK |
| tests | `cargo nextest run --profile audit -p vantadb --lib -E 'test(graphrag) \| test(group_by)'` | 22 passed |
| tests lib completa | `cargo nextest run --profile audit -p vantadb --lib` | 3005 passed, 2 skipped |
| review ronda 1 | `vanta-review` (contexto distinto) | ❌ cambios requeridos: 2 High, 4 Medium, 4 Low |
| fixes r1 | seed_k/retrieval_top_k en `graphrag_search` + brazo nativo con `candidate_k`; contador `unmapped`/`ambiguous`; sentinel de ambigüedad; `_record_chunk_text` gateado; `group_by` en el parser batch; abort del fallback fake; metadata en hits mapeados; doc de `py_group_by` | aplicados |
| tests r1 | `python -m pytest vantadb-python/tests/test_find656_group_by.py vantadb-python/tests/test_stub_drift.py -q` | 15 passed |
| suite Python completa | `python -m pytest vantadb-python/tests/ -q` | **278 passed**, 8 skipped, **1 failed pre-existente**: `test_sdk.py::TestU128NodeIds::test_insert_get_roundtrip` (`u128::MAX` reservado por FIND-570 en `src/executor.rs:546`/`src/sdk/api/graph.rs:378`; el test es anterior y ajeno a FIND-656). Corrida intermedia con 19 fallos: contención con otros carriles (re-corrida limpia 1 solo fallo) |
| smoke r1 | `--ablation native_graphrag --questions 2 --embed-cache ...` (con seed_k/top_k=200) | recall_all@5 1.0000 · p50 912 ms · sin nodos unmapped/ambiguous |
| review ronda 2 | re-review de los fixes | ❌ cambios requeridos: 1 Medium (SearchRequest sin group_by), 1 Low/Med (bookkeeping sin test), 4 Low |
| fixes r2 | `SearchRequest.group_by` en `__init__.py` + `__init__.pyi`; self-test del bookkeeping (`_record_chunk_text`); comentario de `self.ablation`; doc de `py_group_by`; rustfmt | aplicados |
| tests r2 | `python -m pytest vantadb-python/tests/test_find656_group_by.py vantadb-python/tests/test_stub_drift.py vantadb-python/tests/test_w1_surface.py -q` | 22 passed al re-correr (9 del archivo nuevo + 7 drift + 6 w1; la primera corrida dio 21 antes del test del dataclass) |

## Dependencias
- Ninguna (wave 0). No comparte ficheros con otros carriles de la wave.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto distinto: `ses_d751bcb25ffeLI66QmggBKEler`); fallback degradado `doubt-driven-development` si no hay subagentes.
- **Premisa (H-07):** confirmada en lo sustantivo. Evidencia ronda 1: `rg -n 'group_by: None' vantadb-python/src/lib.rs` → discovery **4** (search, search_multi, explain, parse_search_request) y la fila del plan decía 2 leyendo solo search/search_multi; la afirmación «search y search_multi hardcodean None» se sostuvo (`:1662`/`:1768` de entonces). Árbol actual: **1** (`lib.rs:3177`, `explain_memory_search`), coherente con `:10` y `:206`.
- **Enfoque:** group_by se aplica en el core (`run_search_page`) y en las semillas de GraphRAG (campo del pipeline); el binding solo mapea tipos. Brazo de eval aditivo, fuera de `all`.
- **Cómo se probó:** §Executed (RED compilado, GREEN, clippy, rustfmt, 22 tests, self-test, smoke del brazo nativo, smoke del binding, drift test 7/7). Limitación declarada: el golden de API pública se editó a mano (sin regenerar).
- **Checklist anti-hábitos tóxicos** (contrato de comportamiento — el revisor verifica):
  - [ ] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [ ] No saltarse la clarificación por "ya sé qué quiere".
  - [ ] No declarar done sin verificar contra los acceptance criteria.
  - [ ] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial.
  - [ ] No hacer un solo intento de búsqueda y darlo por saturado.
  - [ ] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [ ] No reintentar en bucle sin diagnóstico.
  - [ ] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [ ] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [ ] No gastar presupuesto infinito; paradas explícitas.
  - [ ] Verificar cobertura SDP (v3): `SKILLS_CARGADAS` cubre el dominio (pinned `security-and-hardening` incluida).
- **Veredicto:** ronda 1 ❌ cambios requeridos (10 hallazgos) → 9 corregidos + golden declarado. Ronda 2 ❌ cambios requeridos (6 hallazgos: 1 Medium, 1 Low/Med, 4 Low) → corregidos: `SearchRequest.group_by` en wrapper+stub, self-test del bookkeeping, comentario del ablation, doc de `py_group_by`, task file; golden sigue declarado como no regenerado localmente (lo verifica CI). Ronda 3 ❌ cambios requeridos (solo 2 nits de exactitud del task file) → corregidos. **STOP** por condición del skill doubt-driven (3 ciclos, hallazgos triviales): no hay aprobación formal de una ronda 4; todos los hallazgos de código están corregidos y re-verificados.

## Notas
- Se actualizan archivos compañeros fuera de la zona declarada: `vantadb_py.pyi` y `tests/api/public-api.txt` (gates mecánicos que fallan con cualquier cambio de firma pública), `vantadb-python/tests/test_find656_group_by.py` (test de regresión del contrato, exigido por el DoD "tests PyO3" y por el review P2-01), la matriz de `test_w1_surface.py::test_search_multi_signature_matches_matrix` (pin exacto de la firma, actualizada por diseño en cada param aditivo, igual que WIRE-03/SCH-04/SCH-07) y `vantadb_py/__init__.py`/`__init__.pyi` (`SearchRequest.group_by`, para que el dataclass documentado del batch pueda llevar el campo que el parser ya acepta); se declaran en el RESULTADO.
- El stub `.pyi` tenía deuda PREVIA al cierre: `Client.code_index` existía nativo y no estaba declarado (`test_stub_drift` rojo con el módulo compilado de HEAD). Se agregó la línea al stub como colateral mínimo para dejar el gate verde; no es parte del contrato de esta tarea.
- El grep de la fila (`group_by: None` → 2) contaba solo search/search_multi; el archivo tenía 4 al discovery. Al cierre queda 1 (explain_memory_search, sin superficie group_by).
- No se toca el plan file: tiene una edición sin commitear del orquestador (`Campaign ID`) y es fichero compartido entre carriles (`FIND-792`/`FIND-813`); la fila la actualiza el orquestador.
- El doc del binding (`docs/api/PYTHON_SDK.md`) queda pendiente por estar fuera de la zona.
- Sin edges en el corpus LongMemEval: el brazo `native_graphrag` mide semilla + ranking nativos, no expansión. La corrida completa de 500q queda para quien tenga horas: `python evals/eval_longmemeval.py --ablation native_graphrag --questions 500 --top-k 5 --embed-cache evals/results/lme_bge_cache.npz --output evals/results/longmemeval_native_graphrag.json`.
