# VantaDB integrations (7 adapters + 2 superseded twins)

Python adapters standalone. Cada uno vive en su carpeta con `pyproject.toml`,
tests propios y README. Los 7 adapters publicables se liberan juntos via el
workflow `release-adapters.yml` (tag del core `v*.*.*` o tag manual
`adapters-v*`); los twins `openai`/`ollama` quedan **source-only**
(superseded por los providers Rust — ver FIND-273 abajo).

## Estado PyPI: Alpha, publicados

Los 7 paquetes publicables estan en `Development Status :: 3 - Alpha`
(classifier en cada `pyproject.toml`) y **los 7 estan publicados en PyPI**
(ultimo check live 2026-10-20: `GET https://pypi.org/pypi/<nombre>/json` = 200
×7, version `0.9.0`; el arbol local actual y `vantadb-py` estan en `0.10.0`).
Instalacion: `pip install vantadb-<adapter>` (release publicada) o, para
trabajar contra el arbol actual, `cd integrations/<adapter> && pip install .`

> **FIND-273 (resuelto 2026-10-06):** los twins `openai` y `ollama` fueron
> **retirados del release** (decisión owner): sus nombres/módulos PyPI
> pertenecen a los providers Rust canónicos (`vantadb-openai`/`vantadb-ollama`)
> y quedan en repo como **source-only** (sus READMEs lo indican). Ver
> [MKT-20 §F6-2](../docs/dev/tasks/MKT-20.md).

## Pins (FIND-84, FIND-644, FIND-1041, FIND-1170)

Toda dependencia de framework declara upper-bound next-major. Gate:
`python -m pytest integrations/test_pins.py` (29 tests: 1 de matriz + 9 de
upper-bound + 9 de piso/techo de `vantadb-py` + 1 de no-colision FIND-451 +
9 de `__version__` derivado de `[project].name` FIND-1170; ambas cotas del pin
`vantadb-py` se derivan de la version workspace y las exige
`sync-workspace-version.mjs` a la vez que este test — FIND-1041).

> Nota historica (2026-10-06): pin `vantadb-py` bumpeado a `>=0.6.1,<0.11.0`
> (0.5.0 no tiene la API `Client`).
> Actualizacion (FIND-1041, 2026-12-13): pisos y techos unificados a la
> version workspace en los 9 adapters (`vantadb-py>=0.10.0,<0.11.0` hoy).

| Adapter | Distribucion (`[project].name`) | Framework / deps pin (ademas de `vantadb-py>=0.10.0,<0.11.0`) |
|---------|---------------------------------|---------------------------------------------------------------|
| crewai | `vantadb-crewai` | `crewai>=1.14,<2`, `pydantic>=2,<3` |
| dspy | `vantadb-dspy` | `dspy>=3.0.4,<4` |
| haystack | `vantadb-haystack` | `haystack-ai>=2.3.1,<3` |
| langchain | `vantadb-langchain` | `langchain-core>=1.3.3,<2`, `langgraph-checkpoint>=4.1.1,<5` |
| letta | `vantadb-letta` | `letta-client>=1.0.0,<2` (no importada; retenida solo por `compat-matrix` `letta/latest` hasta `FIND-1169`) |
| llamaindex | `vantadb-llamaindex` | `llama-index-core>=0.13.0,<1` |
| mem0 | `vantadb-mem0` | `mem0ai>=2.0.18,<3` |
| ollama | `vantadb-ollama-adapter` (twin source-only, FIND-451) | `ollama>=0.4,<1` |
| openai | `vantadb-openai-adapter` (twin source-only, FIND-451) | `openai>=1.0,<2` |

Techos alineados con `compat-matrix` de `.github/workflows/ci-fleet.yml`
(`schedule`/`workflow_dispatch`; FIND-791: **no** usar como required check
directo — si alguna vez corre en PR, usar un agregador con nombre literal):
`langchain-core >=1.3.3,<2` (1.3.3 / latest), `llama-index-core >=0.13.0,<1`
(0.13.0 / latest), `mem0ai >=2.0.18,<3` (2.0.18 / latest), `crewai >=1.14,<2`
(1.14 / latest), `dspy >=3.0.4,<4` (3.0.4 / latest), `haystack-ai >=2.3.1,<3`
(2.3.1 / latest), `letta-client >=1.0.0,<2` (1.0.0 / latest),
`openai >=1.0,<2` (1.0 / latest), `ollama >=0.4,<1` (0.4 / latest).

## Matriz minima comun de capacidades (verificada en codigo, FIND-1170)

| Adapter | `__version__` | BM25-only (sin embedding) | Vector + hibrido RRF (`text_query=`) | Lifecycle (`flush`/`close`/`__enter__`) | Filtros de metadata | Publicacion |
|---------|---------------|---------------------------|--------------------------------------|-----------------------------------------|---------------------|-------------|
| crewai | Si (`vantadb-crewai`) | Si en `VantaDBTool`; **No** en `VantaDBMemoryBackend` | Si (`VantaDBTool` y `VantaDBMemoryBackend` con vector) | Si | `VantaDBMemoryBackend`: scope/cat/meta post-filter; `VantaDBTool`: no en `_run` | PyPI |
| dspy | Si (`vantadb-dspy`) | Si (+ fallback substring si BM25 vacio) | Si | Si | No en `forward` | PyPI |
| haystack | Si (`vantadb-haystack`) | Si en metodo extra `search()` | Si en metodo extra `search()` | Si | `filter_documents` y `count_documents(filters=...)`: pushdown `==` + post-filter DSL (`ValueError` en operador desconocido) | PyPI |
| langchain | Si (`vantadb-langchain`) | **No** (exige `Embeddings`) | Si (requiere vector; `text_query=` activa hibrido RRF) | Si (`VantaDBVectorStore`); no en `VantaDBStore`/`VantaDBCheckpointer` | `filter_key`/`filter_val` igualdad exacta | PyPI |
| letta | Si (`vantadb-letta`) | Si | Si | Si | `list(filters=...)` igualdad exacta | PyPI (experimental) |
| llamaindex | Si (`vantadb-llamaindex`) | **No** (`query_embedding=None` retorna vacio) | Si (`hybrid_mode=True` cliente o `mode="hybrid"` servidor) | Si | Pushdown `EQ` + post-filter `NE/GT/GTE/LT/LTE/IN` | PyPI |
| mem0 | Si (`vantadb-mem0`) | Si (cuando no hay `vectors` ni `embedding`) | Si | Si | Pushdown flat/`$eq` + post-filter `$neq/$ne/$gt/$gte/$lt/$lte/$in/$nin`/`AND`/`OR`/`NOT` (fail-closed) | PyPI |
| ollama | Si (`vantadb-ollama-adapter`) | **No** (siempre embebe la query) | Si (`vantadb_shared`) | Si (`vantadb_shared`) | No en `similarity_search` | Source-only (FIND-273) |
| openai | Si (`vantadb-openai-adapter`) | **No** (siempre embebe la query) | Si (`vantadb_shared`) | Si (`vantadb_shared`) | No en `similarity_search` | Source-only (FIND-273) |

## Fixtures (FIND-84)

Todas las fixtures usan `tmp_path` (auto-cleanup de pytest): cero
`tempfile.mkdtemp()` sin liberar, cero subdirectorios inexistentes, cero
escrituras a disco fuera de tmpdir. Las fixtures crean la DB bajo `tmp_path`
(backend real; sin shim — FIND-94).

## `dist/`: decision (FIND-84)

**NO commitear.** Cada adapter gitignora `dist/` en su `.gitignore`; `git
ls-files integrations | grep dist` = vacio (artefactos locales de builds
manuales, p.ej. `crewai/dist/*.whl`, ya ignorados). El workflow de release
regenera `dist/` en CI y lo sube como artefacto (`path:
integrations/<adapter>/dist/`). Limpieza local si molesta:
`rm -rf integrations/*/dist` (nunca commitear el borrado: no hay nada
trackeado que borrar).

## Suites (FIND-84; migración FIND-94 completada)

`python -m pytest integrations/<adapter>/tests/` **por adapter separado**
(un solo proceso para varios adapters colisiona: cada `tests/` trae
`conftest.py` + `__init__.py` con el mismo nombre de modulo).
FIND-94 (2026-09-16) migró los adapters de `vanta.VantaDB(...)` (API
pre-0.5.0) a `Client`/`memory.*` y eliminó el shim in-memory
(`integrations/vantadb_test_shim.py` ya no existe); las suites corren contra
el backend real (`tmp_path`). Cubren los 9 dirs (7 publicables + 2 twins
source-only).

Estado verificado local 2026-12-26 (`.venv\Scripts\python.exe`, Python 3.11.9,
`vantadb` 0.10.0 editable en `vantadb-python/`): `pins` 29 passed; `crewai` 11
passed / 2 skipped (sin SDK `crewai`); `dspy` 8 passed (fallback sin SDK
`dspy`); `haystack` 21 passed (`haystack-ai 2.31.0`); `langchain` 29 passed /
2 skipped (`langchain-core 1.4.0`, sin `langgraph-checkpoint`); `letta` 17
passed (sin import de SDK); `llamaindex` 23 passed (`llama-index-core 0.14.22`);
`mem0` 44 passed (`mem0ai 2.2.1`); `ollama` 9 passed (`ollama 0.6.2`); `openai`
9 passed (`openai 2.54.0`). Skips = `importorskip` por SDK de framework ausente
(salida valida, no rojo).

Estado historico 2026-09-15 (pre-migracion, mocks): crewai 11 passed/2 skipped,
dspy 8 passed, haystack skipped (sin SDK), langchain 47 passed, letta 17
passed, llamaindex skipped (sin SDK), mem0 skipped (sin SDK), ollama 9
passed, openai 9 passed, pins 10 passed.

`twine check` verificado 2026-09-15 sobre `dist/` locales (twine 7.0.0,
offline): 12/12 PASSED en crewai/dspy/langchain/llamaindex/mem0/openai.
haystack/letta/ollama no tienen `dist/` local y no se pudo buildear offline
(sin hatchling, sin red) → sus READMEs no afirman `twine check`.

HALLAZGO → FIND-94 (convencion `score`): el shim emite similitud coseno
(mayor = mejor) porque el test crewai `test_search_returns_scored_match`
(`score > 0.5` en match exacto) lo exige; pero los comentarios de
langchain (`store.py:254`, `vectorstore.py:270,349`), llamaindex
(`vectorstore.py:210,264`) y mem0 (`vectorstore.py:46`) describen el backend
como distancia (menor = mejor). Evidencia de motor no dirimente (engine
ordena DESC + `>= min_score`). Resuelto por FIND-94 (2026-09-16):
`score`-similitud contra el backend real.
