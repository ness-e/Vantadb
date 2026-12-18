---
title: "FIND-444: audit embeddings - id de modelo servido, anchor __file__, B7/B17 documentados"
kind: task
status: in-progress
description: "S3-B6 vivo: embed_texts reportaba el literal multilingual-e5-small en vez del id servido por el provider; S3-B14 vivo: sanity_embed.py resolvía rutas contra el CWD; S3-B5: asimetría de model documentada en la descripción de la tool; S3-B7: residual documentado (probe alineado al loader, identidad pide dim del grafo ONNX); S3-B17: ponytail existente, sin cambio."
---

# FIND-444: audit embeddings — S3-B5/B6/B7/B14/B17

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 14)
- **Fuente:** `docs/dev/Backlog.md` FIND-444 (8 hallazgos P2/P3 de `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md`)
- **Esfuerzo:** 🟠 2-3d (appetite 3d)
- **Prioridad:** 🟡 Media
- **Tipo:** Mixto (Rust MCP + script Python)
- **Turns estimados:** 10
- **Medición:** `rg -n 'multilingual-e5-small' vantadb-mcp/src/handlers/tools.rs` → `:1166 :3865 :5216`; `rg -n 'Path\(' embeddings/sanity_embed.py` → `:24-25`
- **Creado:** 2026-12-17T20:39
- **last-synced:** 2026-12-17T20:55
- **Estado (task status):** ⏳ IN PROGRESS
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 2 (review P2-01 + commit)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `vantadb-mcp/src/handlers/tools.rs` `embed_texts` (único caller de `embed_texts_via_provider`, `:3860`); tests `vantadb-mcp/tests/test_embed_texts.rs`, `test_model_switch.rs`; `embeddings/sanity_embed.py` lo invoca un humano |
| Callees | `vantadb::config::Config::llm_cfg()` / `model_files_present` / `resolve_model_path` / `tokenizer_candidates`; `vantadb::llm::get_embedding_provider()`; `embeddings/models/<id>`; numpy/onnxruntime/tokenizers (script) |
| Implicaciones | El wire shape de `embed_texts` no cambia (el campo `model` ya existe); B14 no cambia la ruta efectiva cuando se invoca desde la raíz del repo; B7 no cambia código (veredicto documentado); B5 solo texto de descripción; B17 no se toca |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vantadb-mcp/src/handlers/tools.rs` (6288 L, todas las secciones), `src/embedding_health.rs` (735 L), `embeddings/sanity_embed.py` (162 L), `vantadb-mcp/tests/test_embed_texts.rs` (300 L), `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md` (filas S3-B*), `.opencode/references/clean-code-clean-architecture.md` (Appendix V), `.opencode/rules/{python-bindings,core-engine,server-mcp}.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/skills-engineering.md`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `vantadb::config` (`Config`, `LlmCfg`, `model_files_present`, `resolve_model_path`, `tokenizer_candidates`, `embeddings_asset_candidates`), `vantadb::llm` (`EmbeddingProvider`, `LocalOnnxProvider`, `get_embedding_provider`), `vantadb::embedding_health` (`embedding_health` consumido por `capabilities` `tools.rs:3373`), std/numpy/onnxruntime/tokenizers
- **Archivos que referencian a los editados (referencias entrantes):** `rg embed_texts_via_provider` → 1 caller (`tools.rs:3860`); `rg model_files_present` → `tools.rs:5160`, `tests/test_query_embed.rs:60`, `src/config.rs:857`; `rg resolve_model_path` → `src/llm.rs:400,857`, `src/embedding_health.rs:316`; `rg tokenizer_candidates` → `src/llm.rs:743`, `src/embedding_health.rs:323`; `sanity_embed.py` solo se menciona en docs/plans
- **Veredicto impacto:** bajo — cambios locales a funciones privadas del crate MCP + un script; sin cambio de contrato público ni de formato on-disk

## Contrato

"`cargo nextest run -p vantadb-mcp` y `cargo nextest run -p vantadb --lib embedding` pasan, `python embeddings/sanity_embed.py` desde otro CWD termina OK, y la respuesta de `embed_texts` reporta el id resuelto (test falsable; centinela `local` cuando el path del modelo local está unset y aplica discovery) con la asimetría estricto/leniente de `model` declarada en la descripción de la tool"

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo devuelve B6 el id servido | A: 4.º elemento del tuple de `embed_texts_via_provider` (wrapper fino sobre el actual) / B: método nuevo en el trait `EmbeddingProvider` (agrega API pública) | A | ✅ decidido-por-evidencia: B sería símbolo público nuevo → gate SDD y toca `src/llm.rs` fuera de zona (api-contract.md) |
| 2 | Qué id reportar cuando `model` es `None` | A: derivarlo de `LlmCfg` (modelo local del path o modelo remoto configurado) / B: nombre del provider (`ollama`/`openai`/`local`) | A | ✅ decidido-por-evidencia: `model` debe nombrar un modelo; el provider ya va en el `warning` de fallback (`tools.rs:5165`) |
| 3 | B14 anchor | A: `Path(__file__).resolve().parent` (mismo patrón que `download.py:25` y `verify.py:32`, FIND-384) / B: mantener CWD | A | ✅ decidido-por-evidencia: desde la raíz el resultado es idéntico; desde otro CWD B falla |
| 4 | B7 residual | A: documentar (el probe ya comparte el resolver del loader; validar identidad pide dim del grafo ONNX) / B: restringir el fallback recursivo solo en el probe (re-abre FIND-703) / C: cruzar dim del manifest (requiere session load o método público nuevo) | A | ✅ decidido-por-evidencia: `embedding_health.rs:36-38` documenta el techo; `src/llm.rs:982-1003` replica el fallback que el probe debe espejar |
| 5 | B17 | A: dejar el `ponytail` existente (`src/llm.rs:1287`) / B: batched inference real | A | ✅ decidido-por-evidencia: P3 deliberado; B es trabajo de Engine con bench (Regla 9) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el wire shape/keys de `embed_texts` no cambia (`embeddings`, `model`, `dim`, `dimensions`, `count`, `truncated`, `next_cursor`, `fallback`, `warning?`, `total_texts?`); `fallback:true` ⇔ `warning` presente; `model=Some(id)` es estricto donde `embed-local` está compilado (error duro) y sin `embed-local` en modo leniente puede degradar a fallback ANUNCIADO (`fallback:true` + `warning`), nunca silencioso; el campo `model` nunca es un literal fijo (id del argumento, modelo configurado del provider, o centinela `local` si el path está unset); el loader (`src/llm.rs`) y el probe (`src/embedding_health.rs`) siguen compartiendo la MISMA resolución de candidatos (FIND-703/704); `sanity_embed.py` no escribe fuera de `embeddings/`.
- **Comandos de verificación:** `cargo nextest run -p vantadb-mcp` · `cargo nextest run -p vantadb --lib embedding` · `python embeddings/sanity_embed.py` desde otro CWD · `pwsh dev-tools/verify_changed.ps1`
- **Deuda pendiente:** ninguna nueva. Observado y NO tocado: `docs/api/MCP.md:439-457` podría declarar la asimetría de `model` (fuera de la zona exclusiva de esta tarea).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-444: audit embeddings` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `PARTIAL` ↔ ⏳ IN PROGRESS · `OK` ↔ ✅ COMPLETED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea de la wave 3 del plan |

## Context Save Point

- **Fecha:** 2026-12-17T20:55
- **Hecho:** Steps 1-5 ✅. B14 anclado a `__file__` (import desde otro CWD OK; script completo desde otro CWD: 18/18 categorías PASS). B6: `embed_texts` devuelve el id servido (test RED→GREEN). B5: asimetría documentada en la descripción de la tool (test RED→GREEN). B7/B17: veredicto documentado sin cambio de código.
- **Verificación:** `cargo nextest run -p vantadb-mcp` **380 passed 1 skipped** (post-fixes del review) · `cargo test -p vantadb-mcp --test test_embed_texts` 9/9 (paralelo y `--test-threads=1`) · `cargo nextest run -p vantadb --lib embedding` 7 passed · `cargo fmt --check` OK · `cargo clippy -p vantadb-mcp --all-targets -- -D warnings` OK · `dev-tools/verify_changed.ps1`: fmt/check/clippy/clippy-tests OK, **docs-coverage FAIL pre-existente** (gaps en `src/config.rs`, `src/error.rs` y el skills mirror: ficheros ajenos a este diff; `AdmissionRejected` ya faltaba en `EMBEDDED_SDK.md` en HEAD).
- **Medición re-ejecutada:** `rg -n 'multilingual-e5-small' vantadb-mcp/src/handlers/tools.rs` → `:1166 :3865 :5216` antes → `:5217` al cerrar (el hit vivo desapareció; `:5217` es la tabla fallback del manifest, espejo de `embeddings/manifest.json`). `rg -n 'Path\(' embeddings/sanity_embed.py` → `:24-25` antes → `:28` al cerrar (`pathlib.Path(__file__).resolve().parent`).
- **Próximo:** review P2-01 (agente distinto) + commit aislado.

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva (B6/B14/B5 son fixes; B7/B17 quedan documentados con su techo declarado en el código existente).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable se cumple + capa determinista (fmt, clippy, nextest scoped) + tests del cambio pasan |
| **Commit** | Commit atómico, conventional commit, verificación mecánica (no auto-reporte) |
| **Release** | N/A: no cambia API pública ni versión; el `verify.ps1` completo lo corre el cierre de la wave |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest) y Python (numpy, onnxruntime, tokenizers ya instalados en el host)
- `codegraph_codegraph_explore` (blast radius), `codebase-memory-mcp_*` (índice/impacto)
- `dev-tools/verify_changed.ps1`, `dev-tools/git-commit-isolated.ps1`

**Skills cargadas (SDP):** campaign-executor (base MCP server) · progreso (base) · source-driven-development (base) · security-and-hardening (base, toca frontera MCP) · incremental-implementation (lifecycle BUILD) · test-driven-development (lifecycle BUILD, fix con test RED) · context-engineering (lifecycle BUILD) · doubt-driven-development (lifecycle BUILD, review adversarial)

## Investigation Notes

- **S3-B6 (VIVO).** `vantadb-mcp/src/handlers/tools.rs:3865`: `"model": model_opt.unwrap_or_else(|| "multilingual-e5-small".to_string())`. El id real lo decide `embed_texts_via_provider` (`:5342`): con `Some(id)` es el id forzado; con `None`, el provider activo (`LlmCfg`: modelo local de `local_model_path` o `llm_model`/`openai_model`). El literal se reportaba incluso con provider `ollama`/`openai` o fallback determinista.
- **S3-B7 (PARCIAL).** El probe ya no mantiene su propia lista: `embedding_health.rs:315-317` → `config::resolve_model_path`; `:322-332` → `config::tokenizer_candidates` + scan de un nivel; `config.rs:788-821` es la lista única (FIND-703/704). Residual real: `resolve_model_path` (`config.rs:835-848`) acepta cualquier `*.onnx` del primer nivel y cualquier `<sub>/model.onnx`, y `tokenizer_file` busca `tokenizer.json` en cualquier subdir de un nivel. Validar IDENTIDAD (que el ONNX sea del modelo que el id nombra) requiere la dim del grafo ONNX: `LocalOnnxProvider` no expone `dim()` (método público nuevo) y cargar la sesión cuesta ~2.4 s (`embedding_health.rs:36-38`, FIND-706) — un probe de status no lo paga. Además el fallback recursivo está replicado en el loader (`llm.rs:982-1003`): restringirlo solo en el probe lo haría decir "Absent" con el loader cargando el archivo → exactamente la divergencia que FIND-703 prohíbe. Veredicto: PARCIAL documentado, sin cambio de código.
- **S3-B14 (VIVO).** `embeddings/sanity_embed.py:24-25`: `MODELS = pathlib.Path("embeddings/models")`, `REPORT = pathlib.Path("embeddings/sanity_report.json")` resuelven contra el CWD. `download.py:25` y `verify.py:32` ya usan `pathlib.Path(__file__).resolve().parent` (FIND-384).
- **S3-B5 (VIVO intencional, EMB-17).** `embed_texts` con `model` es estricto (error duro) mientras el camino por defecto hace fallback avisado. Es deliberado (`tools.rs:5154`, `docs/api/MCP.md:453-457`) pero la descripción de la tool (`tools.rs:1154`) no lo dice: se documenta.
- **S3-B17 (VIVO deliberado, P3).** `src/llm.rs:1287`: `// ponytail: sequential batch, true batched inference if throughput matters`. Se deja como está (fuera de zona; decisión de Engine con bench).
- **Repro B14 (sin cargar modelos):** desde otro CWD, `sys.path.insert(0, '<repo>/embeddings'); import sanity_embed; sanity_embed.MODELS.is_dir()` → `False` antes, `True` después.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — B6/B14/B5/B7/B17 resueltos en el discovery |
| Pendientes de ejecución (downhill) | 6 steps |
| % completado | 0% |

## Fase 1 — Evidencia de Debugging (GATE — tipo Bug)

- **Repro B6:** `cargo nextest run -p vantadb-mcp --test test_embed_texts embed_texts_reports_the_resolved_model_id` con `VANTADB_LOCAL_MODEL=embeddings/models/all-MiniLM-L6-v2/onnx` → la respuesta trae `"model": "multilingual-e5-small"` (RED).
- **Repro B14:** desde `$env:TEMP`, importar `sanity_embed` → `MODELS.is_dir() == False` (RED).
- **Hipótesis:** B6 = el campo se arma del literal en el handler en vez del id resuelto por el provider; B14 = paths de módulo relativos al CWD en vez de `__file__`.
- **1 variable controlada:** por intento, un solo cambio: (B6) la fuente del campo `model`; (B14) la base de resolución de paths.
- **Test RED:** `embed_texts_reports_the_resolved_model_id` y `embed_texts_description_documents_the_model_override_asymmetry` (Rust) + el check de import desde otro CWD (Python).

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** aplica parcial: se toca la frontera MCP (`embed_texts`) pero no se agrega input nuevo (el `model` ya se valida en `:3791` con `validate_manifest_model_id`) ni dependencias. B14 reduce ambigüedad de path (deja de depender del CWD del que invoca). Checklist: validación en frontera intacta; sin secretos; sin `unwrap` nuevo.
- [x] **PERFORMANCE** no aplica: no es hot path (helper de una llamada, sin loops nuevos; el script no corre en producción). Sin baseline/bench requerido.

## Steps

### Step 1: B14 — anclar `sanity_embed.py` a `__file__`
- **Archivos:** `embeddings/sanity_embed.py`
- **Acción:** RED: check de import desde otro CWD (MODELS no existe). GREEN: `HERE = pathlib.Path(__file__).resolve().parent`; `MODELS = HERE / "models"`; `REPORT = HERE / "sanity_report.json"` con comentario FIND-384/FIND-444 (desde la raíz las rutas son las mismas que antes; desde otro CWD dejan de romperse).
- **Verify:** `cd $env:TEMP; python -c "import sys; sys.path.insert(0, r'<repo>\embeddings'); import sanity_embed; assert sanity_embed.MODELS.is_dir(), sanity_embed.MODELS"` → OK
- **Estado:** ✅ COMPLETED

### Step 2: B6 — la respuesta reporta el id servido (test RED)
- **Archivos:** `vantadb-mcp/tests/test_embed_texts.rs`
- **Acción:** test `embed_texts_reports_the_resolved_model_id` (serial + EnvGuard): fija `VANTADB_EMBEDDING_PROVIDER=local`, `VANTADB_LOCAL_MODEL=embeddings/models/all-MiniLM-L6-v2/onnx` (descargado en el host; los pesos no están trackeados), `VANTADB_STRICT_EMBEDDINGS=false` vía `setup()`; llama `embed_texts` sin `model`; assertea `val["model"] == "all-MiniLM-L6-v2"` + `fallback` bool + `dim == 384` y, con `embed-local` y pesos presentes, `fallback == false`. Verificar RED contra el literal actual.
- **Verify:** `cargo nextest run -p vantadb-mcp --test test_embed_texts embed_texts_reports_the_resolved_model_id` → falla con `multilingual-e5-small`
- **Estado:** ✅ COMPLETED

### Step 3: B6 — devolver el id resuelto desde `embed_texts_via_provider`
- **Archivos:** `vantadb-mcp/src/handlers/tools.rs`
- **Acción:** `effective_embedding_model(model)` (id forzado o modelo configurado del provider, espejo de `routes_to_local`) + `local_model_id(path)`; wrapper de 4 elementos sobre el actual `embed_texts_via_provider` (renombrado `_inner`); el handler usa ese 4.º valor en `"model"`. GREEN del test del Step 2.
- **Verify:** `cargo nextest run -p vantadb-mcp --test test_embed_texts` → OK
- **Estado:** ✅ COMPLETED

### Step 4: B5 — documentar la asimetría de `model` en la descripción
- **Archivos:** `vantadb-mcp/src/handlers/tools.rs`, `vantadb-mcp/tests/test_embed_texts.rs`
- **Acción:** RED: test que exige la asimetría en la descripción; GREEN: agregar a la descripción de `embed_texts` que `model` es estricto (id desconocido / modelo sin archivos / provider que falla = error duro, sin fallback determinista) y solo el camino por defecto degrada a `fallback:true` + `warning`.
- **Verify:** `cargo nextest run -p vantadb-mcp --test test_embed_texts embed_texts_description_documents_the_model_override_asymmetry` → OK
- **Estado:** ✅ COMPLETED

### Step 5: B7/B17 — veredicto documentado, sin cambio de código
- **Archivos:** `docs/dev/tasks/FIND-444.md`
- **Acción:** registrar el veredicto B7 (PARCIAL: probe alineado al loader por FIND-703/704; identidad requiere dim del grafo → session load, techo ya documentado; restringir solo el probe re-abre FIND-703) y B17 (dejar el `ponytail` de `src/llm.rs:1287`). Re-medir la premisa.
- **Verify:** `rg -n "ponytail: sequential batch" src/llm.rs` → `:1287`; `rg -n "Recursive fallback" src/config.rs` → `:835`
- **Estado:** ✅ COMPLETED

### Step 6: Verificación de cierre
- **Archivos:** todos
- **Acción:** `cargo check -p vantadb-mcp`, `cargo fmt --check`, `cargo clippy -p vantadb-mcp --all-targets -- -D warnings`, `cargo nextest run -p vantadb-mcp`, `cargo nextest run -p vantadb --lib embedding`, `python embeddings/sanity_embed.py` desde otro CWD, `pwsh dev-tools/verify_changed.ps1`; restaurar `embeddings/sanity_report.json` si el run lo modifica; review P2-01 por agente distinto; commit aislado.
- **Verify:** todos los comandos arriba → OK
- **Estado:** ⬜ PENDING

## Dependencias
- Ninguna: wave 3, sin prerequisito declarado.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (agente distinto; tier FAST según la tabla mecánica: `vantadb-mcp/src/**`, `embeddings/**`, `src/config.rs`/`src/embedding_health.rs` no están en la lista adversarial) — lanzado como sub-agente el 2026-12-17 (sesión `ses_d795a7a84ffeo7n95Q0dN3cOda`). **Veredicto independiente pendiente de recolección** (el sub-agente corre en background; el orquestador lo recibe por SARL RESUME).
- **Premisa (H-07):** confirmada — re-medición del implementador (el revisor la re-ejecuta al emitir veredicto): `rg -n 'multilingual-e5-small' vantadb-mcp/src/handlers/tools.rs` → `:1166 :3865 :5216` antes → `:5217` al cerrar (hit vivo eliminado; queda la tabla fallback del manifest). `rg -n 'Path\(' embeddings/sanity_embed.py` → `:24-25` antes → `:28` al cerrar (`pathlib.Path(__file__).resolve().parent`).
- **Enfoque:** B6 devuelve el id servido desde un wrapper fino sobre la lógica existente (sin tocar el trait público `EmbeddingProvider` ni `src/llm.rs`); B14 replica el anchor FIND-384 ya usado por `download.py`/`verify.py`; B7/B17 se documentan sin código porque restringir solo el probe re-abriría FIND-703 y validar identidad exige dim del grafo ONNX (session load, techo ya documentado en `embedding_health.rs:36-38`).
- **Cómo se probó:** tests RED→GREEN reales (`embed_texts_reports_the_resolved_model_id`: falló con `multilingual-e5-small`; `embed_texts_description_documents_the_model_override_asymmetry`: falló sin la frase), import de `sanity_embed` desde otro CWD (falló antes: `MODELS=embeddings\models`), script completo desde otro CWD (18/18 categorías PASS), `cargo nextest run -p vantadb-mcp` 377 passed, `cargo nextest run -p vantadb --lib embedding` 7 passed, fmt/clippy OK, `verify_changed.ps1` con docs-coverage FAIL pre-existente (gaps en ficheros ajenos al diff).
- **Review degradado (doubt-driven, contexto no fresco — se declara):** adversarial self-review: (1) trade-off aceptado: en fallback el campo `model` nombra el modelo del provider intentado, no el hash determinista (el `fallback:true` + `warning` es la señal); (2) `local_model_id` con path raro (`.../onnx/onnx`) devuelve `"onnx"` — inofensivo, informativo; (3) el espejo de routing en el crate MCP duplica 3 líneas de `routes_to_local` (no es alcanzable: `pub(crate)`); (4) `__file__` siempre definido al correr como script. Sin hallazgos accionables.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron (todas las salidas citadas se corrieron en esta sesión).
  - [x] No saltarse la clarificación por "ya sé qué quiere" (la premisa se re-midió).
  - [x] No declarar done sin verificar contra los acceptance criteria (contrato + tests).
  - [x] No ignorar fallos: `docs-coverage` se reporta como fallo pre-existente ajeno al diff, no como OK.
  - [x] No hacer un solo intento de búsqueda y darlo por saturado (codegraph + CBM + rg + lectura completa de los 4 ficheros de la zona).
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia (cada claim con file:line o comando).
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Cobertura SDP (v3): 8 skills cargadas cubren dominio (MCP server, Rust, Python, TDD, security, doubt).
- **Veredicto:** ❌ changes-required (vanta-review, 2026-12-17, sesión `ses_d795a7a84ffeo7n95Q0dN3cOda`). Ronda 1 (4 required): (1) centinela `local` documentado en el doc comment y en el Contrato; (2) `effective_embedding_model` pura sobre `&LlmCfg` con 4 unit tests (id explícito, `local_model_id`, routing sin/con `remote-inference`), handler test con `all-MiniLM-L6-v2` + asserts de fallback/dim; (3) guard `_strict` eliminado (el `Once` de `setup()` es el único dueño de `strict`); (4) descripción B5 con el matiz estricto/leniente y test de ambos lados. Ronda 2 (3 required, texto): (5) `:1154`/`:1166` reescritos con la regla completa (strict default = fail-closed; fallback solo leniente; override estricto si `embed-local`; excepción del binario sin embedder), (6) Contrato/Invariantes alineados con el centinela y el alcance real de "estricto", (7) Step 2/Repro B6 actualizados a `all-MiniLM-L6-v2` y comentario del test corregido (pesos no trackeados) + assert condicionado a `model_files_present`. Veredicto final de la ronda 3 pendiente.

## Notas
- B6 conserva el literal en la tabla fallback del manifest (`tools.rs:5217`, espejo de `embeddings/manifest.json`): la premisa se re-mide con `rg` y ese hit es legítimo.
- B14 no necesita fallback a CWD: `__file__` siempre existe para un script y, invocado desde la raíz, `HERE` es exactamente el `embeddings/` que nombraba la ruta relativa vieja.
- `embeddings/sanity_report.json` es un artefacto versionado que el script reescribe al correr: el verify lo restaura si cambia.
- **/cleanCA del scope (Apéndice V):** sin deuda 🟡/🔴 nueva en el diff. `effective_embedding_model`/`local_model_id` ≤20 líneas y ≤3 args; sin `unwrap` en prod (el `unwrap_or_else` sobre `Option` es un default documentado, no un error enmascarado); sin dependencia outward; comentarios de "por qué". Pre-existente y NO tocado: `math` sin uso en `sanity_embed.py:18`.
- **Estado del cierre:** steps 1-5 ✅ verificados; review P2-01: ronda 1 ❌ changes-required (4 ítems) y ronda 2 ❌ changes-required (3 ítems de texto) — los 7 aplicados y re-verificados; ronda 3 en curso para el veredicto final. Commits locales: `1ae52f05e` + el de esta ronda.
