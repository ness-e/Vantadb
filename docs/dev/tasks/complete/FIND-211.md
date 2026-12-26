---
title: "FIND-211 - helpers cognitivos inexistentes del SDK de Python: wontfix documentado + tabla de mapeo"
kind: task
status: completed
description: "Los 7 helpers cognitivos (ask/chat/query_ollama/knowledge/from_documents/from_url/split_text) nunca existieron en el SDK de Python: se cierran como wontfix en PYTHON_SDK.md con tabla de mapeo a la API real y el README apunta al mapeo. Sin tocar bindings."
---

# FIND-211: helpers cognitivos inexistentes del SDK de Python

> **Plan:** `docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md` (Task 15, wave 4)
> **Ruta:** `vanta-docs` · **Appetite:** 1d · **Dependencias:** ninguna
> **Origen:** Backlog `FIND-211`

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md`
- **Fuente:** plan file Task 15 (`FIND-211`)
- **Esfuerzo:** 🟢 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Docs (Python SDK)
- **Turns estimados:** 8
- **Medición:** `rg -n '\b(ask|chat|query_ollama|knowledge|from_documents|from_url|split_text)\b' vantadb-python -g '*.{py,pyi,rs,md,toml}'` → 2 hits antes (`README.md:65,118`, ambos el string `"chat"` de un `metadata`), 0 definiciones
- **Creado:** 2026-12-15
- **last-synced:** 2026-12-15
- **Estado:** ✅ COMPLETED (task status)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Lectores externos del README y de `PYTHON_SDK.md`; `docs/index.md:57` y `docs/api/index.md:33` (índices generados que publican la descripción del doc) |
| Callees | `docs/api/BINDINGS_NAMESPACES.md:353` (contrato de 56 métodos pyclass), `vantadb-python/vantadb/__init__.py:23-46` (`__all__`), `vantadb-python/vantadb_py/__init__.py:67-90`, `vantadb-python/tests/test_stub_drift.py` (pin de stubs) |
| Implicaciones | Solo documentación: no cambia API, CLI, SDK, performance ni serialización. `__all__`, los stubs `.pyi` y el golden quedan intactos. Añadir una sección a `PYTHON_SDK.md` es aditivo: ningún ancla existente se elimina (155 referencias al doc en `docs/`). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vantadb-python/README.md` (174 L) · `docs/api/PYTHON_SDK.md` (1676 L) · `vantadb-python/vantadb/__init__.py` (46 L) · `vantadb-python/vantadb_py/__init__.py` (673 L) · `vantadb-python/tests/test_stub_drift.py` (350 L) · `docs/dev/tasks/FIND-210.md` (249 L) · `docs/_schema/frontmatter.schema.json` (76 L) · `.opencode/references/clean-code-clean-architecture.md` (Apéndice V + §§1-4) · `.opencode/rules/python-bindings.md` · `.opencode/rules/api-contract.md`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `docs/api/PYTHON_SDK.md` cita `BINDINGS_NAMESPACES.md`, `DEPRECATIONS.md`, `VERSIONING.md`, `ERROR_HANDLING.md`, `VANTA_MEMORY.md`, `GRAPH_RAG.md`; `vantadb-python/README.md` cita `docs/user/QUICKSTART.md` y `docs/api/BINDINGS_NAMESPACES.md`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n 'PYTHON_SDK\.md' docs --glob '*.md'` → 155 menciones (índices generados, `BINDINGS_NAMESPACES.md:28`, `DEPRECATIONS.md:93`, `COMPATIBILITY.md:41`, `ERROR_HANDLING.md:493`, `docs/dev/avance/**`). `vantadb-python/README.md` solo aparece en avance histórico.
- **Veredicto impacto:** bajo — cambio aditivo de prosa en dos docs; ningún símbolo público, stub ni ancla se toca.

## Contrato

"los helpers inexistentes quedan wontfix documentado con tabla de mapeo a la API actual" — verificable por:

1. `docs/api/PYTHON_SDK.md` contiene una sección que nombra los 7 nombres y, por cada uno, el estado (`wontfix` / no re-exponer) y la API real a usar hoy.
2. `vantadb-python/README.md` apunta a esa sección (una línea).
3. `rg -n '\b(ask|chat|query_ollama|knowledge|from_documents|from_url|split_text)\b' vantadb-python -g '*.{py,pyi,rs,md,toml}'` → 0 **definiciones** (los hits de prosa crecen por diseño).
4. `node scripts/docs/check-links.mjs` y `node scripts/docs/check-docs.mjs` pasan; `pytest -q` en `vantadb-python/` sigue verde.

## Spec (SDD)

¿La solución agrega símbolos/contratos públicos nuevos? **No** (solo prosa documental), así que no es feature-add. Las decisiones documentales se resuelven por evidencia:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde vive la tabla de mapeo | A: `PYTHON_SDK.md` (reference gateado) + puntero en README / B: solo README / C: nuevo doc | A | ✅ decidido-por-evidencia (`COMPATIBILITY.md:41` gatea `PYTHON_SDK.md` como superficie 2 del SDK; el README es la puerta de entrada) |
| 2 | Cómo se cierra | A: wontfix documentado, sin código / B: wrappers de compatibilidad / C: aliases deprecados | A | ✅ decidido-por-evidencia (0 definiciones en el SDK y en el tag más viejo v0.5.0: no hay usuario que romper; el pre-mortem del plan prohíbe wrappers) |
| 3 | Registrar en `DEPRECATIONS.md` | A: no aplica / B: entrada con ventana | A | ✅ decidido-por-evidencia (`DEPRECATIONS.md:100-109` exige surface + deprecated-in + removal-target: no existe símbolo que deprecar) |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:**
  - `vantadb-python/vantadb/__init__.py:23-46` (`__all__`) y `vantadb_py/__init__.py:67-90` no se tocan.
  - Los stubs `.pyi` y el pin `vantadb-python/tests/test_stub_drift.py` no se tocan.
  - Los 7 nombres viejos no se re-exponen: ni helper, ni alias, ni `__getattr__` de compatibilidad.
  - No se toca `docs/api/BINDINGS_NAMESPACES.md` (su conteo de 56 pyclass es el contrato).
- **Comandos de verificación:** `rg -n '^\s*(def|class)\s+(ask|chat|query_ollama|knowledge|from_documents|from_url|split_text)\b' vantadb-python` → 0 · `node scripts/docs/check-links.mjs` → 0 broken · `node scripts/docs/check-docs.mjs` → sin violaciones nuevas · `pytest -q` en `vantadb-python/`.
- **Deuda pendiente:** ninguna.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-211: helpers cognitivos inexistentes del SDK de Python` |
| `lastAction` | Step 4 ✅: verify + review degradado + commit local aislado |
| `result` | `OK` ↔ ✅ COMPLETED |
| `nextAction` | ninguno — tarea cerrada; el plan sigue con FIND-1062 |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | `FIND-1062` |

## Deuda técnica (Regla 6)

**Saldo neto:** negativo (se paga deuda de documentación, no se crea ninguna). Se cierra una fila de triage con la respuesta escrita y un rail reproducible (`rg` de definiciones).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de 4 puntos ✅ + `check-links` ✅ + `check-docs` (rojo preexistente ajeno) + `pytest` (1 fallo preexistente ajeno) |
| **Commit** | Commit atómico docs-only, conventional commit con task ID, diff sin tocar bindings |
| **Release** | N/A — sin cambio de código ni de artefacto publicado; justificado: solo prosa en dos `.md` |

## Secuencia de trabajo

- **Fase SECURITY:** no aplica — sin input externo, FFI, storage ni red; solo prosa en Markdown. Justificado.
- **Fase PERFORMANCE:** no aplica — sin hot path; solo prosa en Markdown. Justificado.

## Steps

### Step 1: DISCOVERY y task file
- **Archivos:** `docs/dev/tasks/FIND-211.md`
- **Acción:** crear el task file con el formato canónico, el blast radius, el contrato y los steps.
- **Verify:** `test -f docs/dev/tasks/FIND-211.md` ✅
- **Estado:** ✅

### Step 2: `PYTHON_SDK.md` — sección de legacy helpers (wontfix)
- **Archivos:** `docs/api/PYTHON_SDK.md`
- **Acción:** añadir `## Legacy helper names (wontfix)` con la tabla de 7 filas (nombre viejo → estado → API actual) y la nota de que no se re-expondrán; insertada tras `## Roadmap` y antes de `## Development`.
- **Verify:** `rg -n 'Legacy helper names' docs/api/PYTHON_SDK.md` → 1 hit (heading) + filas de la tabla con los 7 nombres ✅
- **Estado:** ✅

### Step 3: `README.md` — puntero de una línea
- **Archivos:** `vantadb-python/README.md`
- **Acción:** añadir a la nota de naming (`:26-31`) un párrafo que lista los 7 nombres como nunca-existiendo y enlaza a `PYTHON_SDK.md#legacy-helper-names-wontfix`.
- **Verify:** `rg -n 'Legacy helper names' vantadb-python/README.md` → 1 ✅
- **Estado:** ✅

### Step 4: Verify + review + commit
- **Archivos:** los dos anteriores + task file
- **Acción:** correr los gates, review adversarial degradado, commit local aislado.
- **Verify:** ver tabla §Verify ✅
- **Estado:** ✅

## Dependencias

Ninguna (wave 4).

## Verify

| Check | Resultado |
|---|---|
| `rg -n '^\s*(def|class)\s+(ask\|chat\|query_ollama\|knowledge\|from_documents\|from_url\|split_text)\b' vantadb-python` | ✅ 0 matches (exit 1) |
| `rg -n '"(ask\|chat\|query_ollama\|knowledge\|from_documents\|from_url\|split_text)"' vantadb-python/vantadb/__init__.py vantadb-python/vantadb_py/__init__.py` (con `\b`) | ✅ 0 en `__init__.py`; 0 en `*.pyi` |
| Medición de la fila (misma): `rg -n '\b(ask\|chat\|...)\b' vantadb-python -g '*.{py,pyi,rs,md,toml}'` | 2 hits antes → **4 hits después**, todos prosa (2 strings `"chat"` de metadata que ya estaban + 2 líneas del puntero nuevo en README). **0 definiciones** antes y después. |
| `node scripts/docs/check-links.mjs` | ✅ 0 broken (4161 links); 2 wikilinks históricos presupuestados |
| `node scripts/docs/check-docs.mjs` | ⚠️ exit 1 por `docs/dev/tasks/complete/FIND-173.md` sin frontmatter — **ajeno y preexistente** (otro carril de esta wave), no es un fichero de esta tarea. Mis 3 ficheros pasan schema |
| `python -m pytest -q` (`vantadb-python/`) | ⚠️ 268 passed, 8 skipped, 4 deselected, **1 failed**: `tests/test_sdk.py::TestU128NodeIds::test_insert_get_roundtrip` — `u128::MAX is reserved for synthetic aggregate rows`. **Preexistente y ajeno a docs** (solo cambié `.md`): el test espera round-trip de `2**128-1` (`test_sdk.py:230`) y el core lo reserva. Reportado al orquestador para fila `FIND-*` (no puedo tocar `Backlog.md` en este carril) |
| `node scripts/docs/gen-index.mjs --check` | ⚠️ stale: `docs/index.md` y `llms.txt` desactualizados por ficheros de OTROS carriles (1228 committed vs 1235 real). Ambos son ficheros prohibidos en esta tarea (WIP ajeno) → no se regeneran acá; el cierre del plan los regenera |
| `pwsh dev-tools/ocr-review.ps1 -Format json` | ✅ advisory: el diff de esta tarea es Markdown y no tiene Rule Group OCR; los ficheros que lista el reporte (`.github/workflows/ci-rust.yml`, `check-harness-contract.mjs`, `pipeline-state.json`) son de otros carriles |
| `git diff --stat` de bindings (`vantadb-python/vantadb/**`, `vantadb_py/**`, `*.pyi`) | ✅ vacío |

## Review (GATE P2-01)

- **Revisor:** **DEGRADADO** — en este carril no hay tool `subagent` ni agente `vanta-review` disponible; se aplica el fallback declarado por el pipeline: `doubt-driven-development` en contexto fresco auto-revisado, marcado como degradado, con escalado al owner en el `RESULTADO` (`reviewer_context = mismo carril`).
- **Premisa (H-07):** confirmada — re-ejecuté la Medición al cerrar: misma salida estructural (0 definiciones), con el delta de menciones explicado (§Verify). No se aceptó el auto-reporte del Paso 0: el `rg` de definiciones y el `git grep` contra `v0.5.0` se corrieron de nuevo (`exit 1`, nada en el tag).
- **Enfoque:** wontfix documentado es la respuesta correcta (vs. wrappers o aliases): 0 usuarios posibles (nunca existió el símbolo, ni en el tag más viejo), y el pre-mortem del plan descarta explícitamente implementar wrappers "por compatibilidad". La tabla apunta solo a API real, verificada en `PYTHON_SDK.md`/`BINDINGS_NAMESPACES.md`.
- **Cómo se probó:** re-ejecutado por el revisor: `rg` de definiciones (0), `git grep` en `v0.5.0` (0), `check-links` (0 broken), `check-docs` (rojo ajeno), `pytest` (1 rojo ajeno), `gen-index --check` (stale compartido). Sin test propio posible: no hay código nuevo (una tabla de Markdown no tiene unit test; su rail es el `rg` y el link check).
- **Checklist anti-hábitos tóxicos:** [x] sin salidas inventadas · [x] sin saltarse clarificación · [x] verificado contra acceptance criteria · [x] fallos reportados (no "todo OK") · [x] búsqueda multi-motor hecha (`vantadb-python/`, tag v0.5.0, workspace entero) · [x] sin supuestos propios presentados como evidencia · [x] sin reintentos en bucle · [x] pasos conectados al objetivo · [x] sin degradar chequeos de seguridad · [x] presupuesto acotado · [x] cobertura SDP verificada (7 skills, ≤8).
- **Veredicto:** ✅ approve (review degradado: el owner debe confirmar con un `vanta-review` real si lo exige).

## SDP

`SDP: campaign-executor, progreso, documentation-and-adrs (pinned), api-and-interface-design (pinned), source-driven-development, documentation-skill, writing-guidelines` (7 de 8; se sustituyeron los lifecycle `incremental-implementation`/`test-driven-development`/`context-engineering` por `documentation-skill`+`writing-guidelines`, obligatorias por AGENTS.md Regla 3 para editar `docs/**`).

## Notas

- Los 7 nombres parecen salidos de una API "cognitiva" estilo LlamaIndex (`from_documents`/`from_url`/`split_text`/`knowledge`) o de un wrapper LLM (`ask`/`chat`/`query_ollama`). Ninguno existió jamás en este SDK: ni en el tag más viejo (v0.5.0, re-verificado con `git grep`).
- Fuera del SDK (no se toca, solo contexto): `ask()` está definido localmente en `docs/user/tutorials/02-local-rag-pipeline.md:159` y `chat()` en `examples/rag_pdf_chat/rag_pdf_demo.py:193`; ambos son funciones de 5-10 líneas del propio ejemplo sobre `db.search(...)`, no helpers del paquete.
- No hay equivalente de `from_url` (el SDK no descarga URLs) ni de `split_text` (el chunker wiki/TDAM es core-only, `BINDINGS_NAMESPACES.md` §Core-Only, D43): la tabla lo dice y remite a la API real que sí existe.
- Discrepancia menor del digest del plan: `vantadb/__init__.py` `__all__` tiene **22** entradas (`:24-45`), no 21. No afecta a la premisa (0 definiciones); no cité el número en los docs para no congelar un conteo.
- El fichero `docs/dev/tasks/complete/FIND-173.md` sin frontmatter (rojo de `check-docs`) y el fallo de `TestU128NodeIds` son ajenos a esta tarea y quedan para el orquestador.
