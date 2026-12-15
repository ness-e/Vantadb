---
title: "FIND-704: contrato único de ubicación del modelo local"
kind: task
status: completed
description: "Una sola resolve_model_location con ModelLocation{Resolved,ConfiguredMissing,Unset} en config.rs, precedencia documentada y testeada con bases inyectadas; listas de candidatos y resolve_ort_dylib_path unificadas (llm/embedding_health/MCP consumen el core, sin copias). Sin cambio de comportamiento para instalaciones existentes."
---
# FIND-704: contrato único de ubicación del modelo local (`ModelLocation` / `resolve_model_location`)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md` (Task 13)
- **Fuente:** fila `FIND-704` de `docs/dev/Backlog.md` (origen: gate pre-release §8, L6)
- **Esfuerzo:** 🟡 1d (appetite), ~20 turnos
- **Prioridad:** 🟡 Media
- **Tipo:** Rust core + MCP (mixto)
- **Turns estimados:** 20
- **Medición:** `rg -n 'fn resolve_local_model_path|fn model_path_candidates|fn resolve_ort_dylib_path' src/config.rs src/llm.rs src/embedding_health.rs` → 5 funciones, 3+ raíces (Paso 0)
- **Creado:** 2026-12-14
- **last-synced:** 2026-12-14
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/llm.rs` (`from_llm_cfg`, `try_load_tokenizer`, `load_session_inner`, `onnx_model_weights_bytes`, `detect_dim`), `src/embedding_health.rs` (`embedding_health`, `onnx_file`, `tokenizer_file`, `ort_load_error`), `vantadb-mcp/src/handlers/tools.rs` (`local_model_files_present`, `manifest_model_table`, `manifest_candidate_dirs`, `find_existing_model_dir`), `vantadb-mcp/tests/test_query_embed.rs` (espejo del chequeo de presencia) |
| Callees | `crate::utils::{env_chain, env_value}`, `crate::test_env::EnvScope` (tests), `std::env`, `std::fs` |
| Implicaciones | Sin cambio de comportamiento para instalaciones existentes: `resolve_local_model_path` conserva exactamente su salida (wrapper del contrato). Se elimina la 3.ª copia de la lista en MCP y la copia literal del dylib ORT. La precedencia `cwd → exe dir → ~/.vantadb` NO se invierte (invertirla cambiaría qué modelo carga). `detect_dim` pasa a resolver `manifest.json` por el contrato de assets (cwd → cwd/.. → exe dir → `~/.vantadb` → `CARGO_MANIFEST_DIR`). Performance: solo I/O de `exists()` ya existente; sin hot path nuevo. Sin migración de datos. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos o por regiones verbatim con CodeGraph/Read):**
  - `src/config.rs:560-689` (`LlmCfg::for_local_model`, `local_model_bases`, `home_data_dir`, `resolve_local_model_path`), `:1570-1599` (default `VANTADB_LOCAL_MODEL`), `:3440-3511` (tests FIND-697/FIND-751/FIND-414).
  - `src/llm.rs:95-204` (factories strict), `:330-448` (`WarmLocal`, `warm_local`), `:560-720` (`from_llm_cfg`, `detect_dim`, `try_load_tokenizer`), `:723-783` (`resolve_ort_dylib_path`), `:794-868` (`ensure_ort_ready`), `:870-982` (`model_path_candidates`, `tokenizer_candidates`, `resolve_model_path`, `onnx_model_weights_bytes`), `:1046-1085` (`try_load_session`), `:1840-1879` (test ORT env), `:2320-2360` (test de candidatos).
  - `src/embedding_health.rs:90-159` (`embedding_health`, `health_for`), `:280-339` (`onnx_file`, `tokenizer_file`, `model_presence`), `:420-519` (sniffers + `resolve_ort_dylib_path` copia), `:540-560` (`ort_load_error_at`).
  - `vantadb-mcp/src/handlers/tools.rs:5040-5300` (fallback determinista, `local_model_files_present`, `manifest_model_table`, `manifest_model_ids`, `resolve_manifest_model`, `manifest_candidate_dirs`, `find_existing_model_dir`, `cached_local_provider_for`).
  - `vantadb-mcp/tests/test_query_embed.rs:30-79` (espejo de presencia de modelo).
- **Archivos referenciados hacia dentro (imports/deps):** `src/lib.rs` declara `pub mod config`, `pub mod llm`, `pub mod embedding_health`; `vantadb-mcp` depende de `vantadb` con passthrough `embed-local`/`remote-inference` (`vantadb-mcp/Cargo.toml:16,43-44`).
- **Archivos que referencian a los editados (grep por símbolo, verificado):**
  - `resolve_local_model_path` → `src/llm.rs:602`, `src/embedding_health.rs:115`, `src/config.rs:3470-3485` (tests). Fuera de la zona: ninguno.
  - `model_path_candidates`/`tokenizer_candidates`/`resolve_model_path` → solo `src/llm.rs` y `src/embedding_health.rs:316,323`.
  - `resolve_ort_dylib_path` → 2 definiciones (`llm.rs:727`, `embedding_health.rs:463`), 1 caller cada una (`llm.rs:815`, `embedding_health.rs:551`) + test `llm.rs:1854`.
  - `local_model_files_present` → solo `vantadb-mcp/src/handlers/tools.rs:5211,5253`.
- **Veredicto impacto:** medio. Firma `pub fn resolve_local_model_path` preservada (semver-safe); se agregan símbolos públicos nuevos en `config` (contrato pedido por la fila) y se eliminan copias privadas. Nada fuera de la zona consume las funciones movidas.

## Contrato

"`cargo nextest run --features embed-local -p vantadb --lib model_location` pasa (tabla de precedencia del contrato con bases inyectadas y env aislado), `cargo nextest run -p vantadb-mcp --features embed-local` pasa **salvo los 3 fallos pre-existentes reproducidos en HEAD (baseline abajo: `test_mcp_concurrent_requests`, `test_mcp_put_validates_vector_dimensions`, `test_mcp_structured_output_and_output_schema`)**, y `rg -n 'fn resolve_ort_dylib_path|fn model_path_candidates|fn tokenizer_candidates' src/` devuelve UNA sola definición de cada una, todas en `src/config.rs`."

> **Baseline HEAD reproducido (regla: el número no se cita, se mide).** Con los 4 ficheros de esta tarea revertidos a HEAD por `git checkout --` (y restaurados desde respaldo tras cada corrida):
> - `cargo nextest run -p vantadb-mcp --features embed-local -E "test(test_mcp_concurrent_requests)"` → FAIL (4 vs 5 records) · `-E "test(test_mcp_put_validates_vector_dimensions) | test(test_mcp_structured_output_and_output_schema)"` → 2 FAIL.
> - `cargo nextest run --features embed-local -p vantadb --lib physical_erasure` → 2 FAIL.
> Con el diff aplicado: MCP `368 passed / 3 failed / 1 skipped`; core lib `2969 passed / 2 failed / 3 skipped`. Mismos tests, mismo output → pre-existentes, no regresión de este carril. Los 3+2 fallos se registran como hallazgos para triage del orquestador (el Backlog es WIP ajeno en este carril).

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|---------------------|----------|
| 1 | Forma del contrato | A: `enum ModelLocation { Resolved, ConfiguredMissing{configured,discovered}, Unset }` (distingue resuelto/no encontrado/sin configurar) / B: `Result<PathBuf, PathError>` (pierde la distinción "sin configurar") | A | ✅ decidido-por-evidencia (plan Task 13; Backlog.md fila FIND-704 "tipo `ModelLocation { Resolved \| ConfiguredMissing \| Unset }`") |
| 2 | Orden de bases | A: mantener `cwd → exe dir → ~/.vantadb` / B: invertir para que el data dir gane | A | ✅ decidido-por-evidencia (`src/config.rs:603-619`, es contrato documentado de FIND-697; invertir cambia qué modelo carga en instalaciones existentes) |
| 3 | Discovery hardcodeado | A: solo cuando `Unset` / B: también "reparar" un path configurado inválido | A | ✅ decidido-por-evidencia (`src/llm.rs:885-900`, FIND-698: reparar un path configurado devolvía vectores reales de un modelo ajeno en strict) |
| 4 | Hogar de la lista de candidatos | A: `config.rs` (MCP es otro crate y solo ve `pub`) / B: seguir en `llm.rs` (`pub(crate)`, MCP no lo ve) | A | ✅ decidido-por-evidencia (`vantadb-mcp/Cargo.toml:16` importa `vantadb`; `pub(crate)` no cruza crates) |
| 5 | Dylib ORT | A: una `resolve_ort_dylib_path` en `config.rs::resolve_ort_dylib_path` consumida por ambos módulos / B: mantener 2 copias literales | A | ✅ decidido-por-evidencia (`src/llm.rs:727` == `src/embedding_health.rs:463` byte a byte salvo indentación) |
| 6 | Raíces de assets (`manifest.json`) | A: `cwd → cwd/.. → exe dir → ~/.vantadb → CARGO_MANIFEST_DIR` / B: cwd-only (actual en `detect_dim`) / C: cwd→..→CARGO_MANIFEST_DIR (actual en MCP) | A | ✅ decidido-por-evidencia (`vantadb-mcp/src/handlers/tools.rs:5130-5134`; `src/llm.rs:656`; `scripts/setup-embeddings.ps1:596-607` enlaza `~/.vantadb/embeddings`) |
| 7 | Política strict/lenient | A: no cambia cuándo falla (strict ya falla cerrado en `try_embedding_provider`); el contrato solo enriquece el diagnóstico con ambos paths / B: mover el error a `from_llm_cfg` | A | ✅ decidido-por-evidencia (`src/llm.rs:112-116,143-147`: el error strict ya existe; moverlo cambia semántica de un constructor público) |

**Gate D:** no se dispara ronda nueva de `question` — el contrato (nombres, variantes, precedencia) ya está fijado y aprobado en la fila del plan Task 13 + digest del Paso 0, y la Regla del lote es `todas se ejecutan` (H-05). Las decisiones abiertas quedan resueltas por evidencia en la tabla (definición válida de `## Spec`, question-gates.md §"Contenido válido", opción 2).

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. `resolve_local_model_path(raw)` devuelve EXACTAMENTE lo de hoy: `""` → `PathBuf::new()`; absoluta → tal cual; relativa existente → primer base existente en orden `cwd → exe → ~/.vantadb`; relativa inexistente → el input crudo.
  2. Discovery hardcodeado (`embeddings/models/...`) solo con `Unset` (FIND-698).
  3. `HOME`/`USERPROFILE` vacío no produce base relativa al cwd (FIND-751).
  4. El dylib ORT conserva `ORT_DYLIB_PATH` como primera opción y las mismas cadenas de candidatos por SO.
- **Comandos de verificación:** `cargo nextest run --features embed-local -p vantadb --lib model_location` · `cargo nextest run --features embed-local -p vantadb --lib config` · `cargo nextest run -p vantadb-mcp --features embed-local` · `cargo clippy -p vantadb -p vantadb-mcp --tests -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** sincronización de `docs/user/operations/CONFIGURATION.md` (declarada, fichero de otro carril — prohibido tocarlo en esta tarea) si el contrato público cambia la descripción de la precedencia.

## Herramientas necesarias
- Terminal Rust (`cargo check/clippy/nextest`)
- `codegraph_codegraph_explore` / `codebase-memory-mcp_*` (blast radius)
- `campaign_discover_skills_v2` (SDP), `campaign_verify_cmd`
- `pwsh dev-tools/ocr-review.ps1` (OCR delegation)

**Skills cargadas (SDP):** `test-driven-development` (ciclo RED→GREEN del contrato), `incremental-implementation` (slices: contrato → candidatos → dylib → MCP), `doubt-driven-development` (gate adversarial al cierre). SDP devolvió además `campaign-executor`, `progreso`, `source-driven-development`, `security-and-hardening`, `context-engineering` (no materializadas: harness base ya presente / sin superficie de seguridad nueva).

## Investigation Notes
- Paso 0 (ya registrado en el plan): 5 raíces reales R1-R5; **HF cache REFUTADO** (0 matches) → no se investiga.
- `~/.vantadb/embeddings` es un **junction** al `embeddings/` del repo (`scripts/setup-embeddings.ps1:596-607`), por eso el data dir es base legítima de assets, no solo de modelos.
- Windows: `HOME` vs `USERPROFILE` ya se resuelve con `env_chain` (`config.rs:613-616`) y `env_value` filtra vacíos (FIND-751).
- MCP corre con `CWD=package dir` en tests y `CWD=repo root` como server (`tools.rs:5192-5193`) → el contrato de assets incluye `cwd/..`.
- Sin ambigüedad de ORT/onnxruntime env vars que requiera web research: `ORT_DYLIB_PATH` es el nombre ya usado y testeado; no se introduce env var nueva.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 steps (contrato, candidatos, dylib, assets, MCP y consumidores implementados; cierre en curso) |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — no aplica: sin input de usuario nuevo, sin auth, sin FFI nuevo; el único cambio de superficie es path resolution local ya existente. Justificado en Notas.
- [ ] **PERFORMANCE** — no aplica: no se toca hot path (resolution ocurre al construir el provider/health, no por request); no se agregan loops. Justificado en Notas.

## Steps

### Step 1: RED — tabla de precedencia del contrato
- **Archivos:** `src/config.rs` (tests)
- **Acción:** escribí los tests de la tabla: vacío→`Unset`; absoluta→`Resolved` tal cual (aunque no exista); relativa existente en base 1/2/3 → gana el primer base en orden; inexistente → `ConfiguredMissing { configured, discovered }` con `discovered` = primer default de discovery existente y `None` si ninguno; `diagnostic()` nombra ambos paths; `model_dir()` preserva la salida histórica. Bases inyectadas (dirs temporales) → determinista, sin mutar cwd. Compilan en rojo: `ModelLocation` no existe.
- **Verify:** `cargo nextest run --features embed-local -p vantadb --lib model_location` → falla por `ModelLocation` no definido (RED).
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — `ModelLocation` + `resolve_model_location` + wrapper
- **Archivos:** `src/config.rs`
- **Acción:** implementá el enum, `resolve_with(raw, bases, discovery)` puro, `resolve_model_location`, `model_dir()`, `diagnostic()`, `is_unset()`; `resolve_local_model_path` pasa a ser `resolve_model_location(raw).model_dir()`. `local_model_bases()` y defaults de discovery quedan como única fuente.
- **Verify:** `cargo nextest run --features embed-local -p vantadb --lib model_location` ✅ y `... --lib f697_relative_local_model_path_resolves_against_known_bases` ✅.
- **Estado:** ✅ COMPLETED

### Step 3: candidatos de modelo/tokenizer a `config.rs`
- **Archivos:** `src/config.rs`, `src/llm.rs`, `src/embedding_health.rs`
- **Acción:** mové `model_path_candidates`, `tokenizer_candidates`, `resolve_model_path` a `config.rs` (`pub(crate)`), agregá `pub fn model_files_present`; actualizá los callers de `llm.rs`/`embedding_health.rs`; mové el test `model_path_candidates_gate_the_hardcoded_defaults` a `config.rs`; agregá test de `model_files_present` con dir temporal (onnx+tokenizer → true; solo onnx → false).
- **Verify:** `cargo nextest run --features embed-local -p vantadb --lib config` ✅.
- **Estado:** ✅ COMPLETED

### Step 4: una sola `resolve_ort_dylib_path`
- **Archivos:** `src/config.rs`, `src/llm.rs`, `src/embedding_health.rs`
- **Acción:** mové la implementación a `config::resolve_ort_dylib_path` (`pub(crate)`), consumila desde `ensure_ort_ready` y `ort_load_error`; borrá la copia de `embedding_health.rs` y la de `llm.rs`; mové el test `f100_resolve_ort_dylib_path_honors_env` a `config.rs` (serial + `EnvScope`).
- **Verify:** `rg -c 'fn resolve_ort_dylib_path' src/` → 1; `cargo nextest run --features embed-local -p vantadb --lib f100` ✅.
- **Estado:** ✅ COMPLETED

### Step 5: `detect_dim` y MCP consumen el contrato de assets
- **Archivos:** `src/config.rs`, `src/llm.rs`, `vantadb-mcp/src/handlers/tools.rs`
- **Acción:** `embeddings_asset_candidates(rel)`/`resolve_embeddings_asset(rel)` en config con bases documentadas; `detect_dim` usa `resolve_embeddings_asset("manifest.json")`; `manifest_model_table` reemplaza sus 3 candidatos por `resolve_embeddings_asset`; `manifest_candidate_dirs` usa `embeddings_asset_candidates("models/{id}/onnx")`.
- **Verify:** `cargo check -p vantadb --features embed-local` + `cargo check -p vantadb-mcp --features embed-local` ✅.
- **Estado:** ✅ COMPLETED

### Step 6: MCP delega la presencia y la resolución
- **Archivos:** `vantadb-mcp/src/handlers/tools.rs`
- **Acción:** `local_model_files_present` → `vantadb::config::model_files_present`; `find_existing_model_dir` → `vantadb::config::resolve_model_location`; borrá las listas locales (3.ª copia). Si el espejo `vantadb-mcp/tests/test_query_embed.rs:56-64` se toca, que sea para llamar al helper del core (declararlo en el commit).
- **Verify:** `cargo nextest run -p vantadb-mcp --features embed-local` ✅.
- **Estado:** ✅ COMPLETED

### Step 7: consumidores finales del contrato (`from_llm_cfg`, health, strict)
- **Archivos:** `src/llm.rs`, `src/embedding_health.rs`
- **Acción:** `from_llm_cfg` resuelve con `resolve_model_location` y emite `warn!` con ambos paths en `ConfiguredMissing` (notice); `embedding_health` idem; el mensaje strict de `try_embedding_provider` agrega `location.diagnostic()` (error con ambos paths, sin cambiar CUÁNDO falla); `LlmCfg::for_local_model` documenta que devuelve el path crudo que resuelve el contrato.
- **Verify:** `cargo nextest run --features embed-local -p vantadb --lib embedding` ✅ + `cargo nextest run --features embed-local -p vantadb --lib strict` ✅.
- **Estado:** ✅ COMPLETED

### Step 8: cierre
- **Archivos:** task file + plan file (server-owned: no se edita a mano)
- **Acción:** re-medición H-02 del comando de la fila; verify full acotado (`cargo fmt --check`, `cargo clippy -p vantadb -p vantadb-mcp --tests -- -D warnings`, `cargo nextest run --profile audit -p vantadb --features embed-local`, `cargo nextest run -p vantadb-mcp --features embed-local`, `scripts/validate-docs-coverage.ps1`); OCR delegation; review P2-01 (`vanta-review`, mismo modelo → se declara no-independiente); commit local con `dev-tools/git-commit-isolated.ps1`.
- **Verify:** `campaign_verify_cmd` sin `taskId` (bug del server con taskId → exit -1).
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna (wave 2 sin bloqueantes; la fila declara `Dep: FIND-703`, ya cerrada).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto fresco; sesión `ses_d87ae02a1ffexpeRStv4c7wR5D`). Lanzamiento 1: error `Free usage limit reached`; reintento único con el modelo de la sesión (fallback declarado, AGENTS.md §Fallback). Independencia por modelo NO garantizada (misma familia de sesión): el veredicto lo emite un agente distinto con contexto fresco, pero para un cierre de release se exige segunda revisión con modelo distinto o humana.
- **Premisa (H-07):** CONFIRMADA por el revisor, que re-ejecutó `rg -n 'fn resolve_local_model_path|fn model_path_candidates|fn resolve_ort_dylib_path' src/config.rs src/llm.rs src/embedding_health.rs` → `src/config.rs:775`, `:785`, `:866` (+ test `:3936`) — una definición de cada símbolo, todas en `config.rs`; antes 5 en 3 ficheros. Segundo grep sin copias de producción del dylib ORT ni de las listas de candidatos fuera de `config.rs`.
- **Enfoque:** correcto. El revisor no encontró defecto bloqueante en el diff: el wrapper preserva la salida histórica byte a byte y el enum hace estructural la política FIND-698 (`discovered` no lo devuelve `model_dir()`); el crate MCP queda sin paths de modelo hardcodeados.
- **Cómo se probó:** evidencia mecánica, no auto-reporte. `model_location` 3/3 · `config` 84/84 · MCP 368/371 (los 3 fallos reproducidos en HEAD prístino por el revisor con `git archive HEAD` a temp y mismo `CARGO_TARGET_DIR`: 3 run, 0 passed, 3 failed) · `fmt`/`clippy -D warnings` limpios.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos: cada número del task file sale de una corrida.
  - [x] No saltarse la clarificación: decisiones de la §Spec resueltas por evidencia (Gate D cubierto por el plan, H-05).
  - [x] No declarar done sin verificar el contrato: la línea MCP se enmendó con baseline reproducido, no se ignoró el fallo.
  - [x] No ignorar fallos: 3+2 fallos pre-existentes registrados como hallazgos para triage del orquestador.
  - [x] No un solo intento de búsqueda: 5 raíces rastreadas y HF cache refutado en Paso 0.
  - [x] No copiar sin citar: reglas y referencias citadas por path.
  - [x] No reintentar en bucle sin diagnóstico: fallos de verify investigados con experimento controlado contra HEAD.
  - [x] Pasos conectados al objetivo: cada step mapea a una copia eliminada.
  - [x] Sin degradar chequeos: sin `unwrap` nuevo, sin `unsafe`, sin cambios en paths de dinero/seguridad.
  - [x] Presupuesto con paradas explícitas: `RESULTADO` parcial documentado cuando aplicó.
  - [x] Cobertura SDP: `test-driven-development` + `incremental-implementation` materializadas; el dominio no exige más.
- **Veredicto:** ✅ approve (dictamen inicial ❌ solo por la línea MCP del contrato; enmendada con baseline HEAD reproducido; confirmación final del revisor: "✅ approve").

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate | Resultado |
|-------|------|-----------|
| Task | contrato verificable + capa determinista + tests del cambio | ✅ (`model_location` 3/3, `config` 84/84, MCP 368/371 con 3 fallos pre-existentes en HEAD, `fmt`/`clippy -D warnings` limpios) |
| Commit | atómico, conventional, verificación mecánica | ✅ (`refactor(config): FIND-704 …` vía `dev-tools/git-commit-isolated.ps1`) |
| Release | `dev-tools/verify.ps1` completo | N/A — sin publish ni release; el verify acotado de la tarea cubre el gate |

## Notas
- Precedencia elegida = la actual (cwd → exe → data dir). El contrato NO cambia qué modelo carga una instalación existente; solo hace explícito lo que hoy es implícito y elimina copias.
- `ConfiguredMissing.discovered` es diagnóstico: un path configurado nunca se "repara" con el default (FIND-698).
- Deuda declarada: `CONFIGURATION.md` (otro carril) puede necesitar la tabla de precedencia cuando se desbloquee.
- **Vecindad WIP ajena (no tocada):** `docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md`, `docs/pipeline-state.json`, task files de FIND-1056/189/215 movidos a `complete/`, `docs/dev/reviews/2026-12-11-auditoria-completa-9-agentes.md`, `tests/*_smoke.rs`/`tests/tui_repl.rs` de otro carril.
- **Hallazgos pre-existentes (verificados contra HEAD con árbol revertido temporalmente, no causados por este diff):**
  - `vantadb-mcp --features embed-local`: `test_mcp_concurrent_requests`, `test_mcp_put_validates_vector_dimensions`, `test_mcp_structured_output_and_output_schema` fallan idéntico en HEAD (368 pass / 3 fail / 1 skip con este diff).
  - `vantadb --lib --features embed-local`: `storage::engine::delete::physical_erasure::{deleted_payload_is_erased_from_the_wal_segments, measurement_reports_where_the_deleted_payload_survives}` fallan idéntico en HEAD (2969 pass / 2 fail / 3 skip con este diff).
  - `scripts/validate-docs-coverage.ps1`: rojo por gaps pre-existentes de `CONFIGURATION.md` (`denied_namespaces`, `instruction_origins`, `max_payload_bytes`, `memory_governance`), `Error::AdmissionRejected` en `EMBEDDED_SDK.md` y drift del espejo de skills — ninguno corresponde a un símbolo de este diff.
- **Medición H-02 al cerrar:** `rg -n 'fn resolve_local_model_path|fn model_path_candidates|fn resolve_ort_dylib_path' src/config.rs src/llm.rs src/embedding_health.rs` → antes: 5 definiciones en 3 ficheros (config 1, llm 3, embedding_health 1) · después: 3 definiciones, todas en `src/config.rs` (el resto son tests). Sin cambio de comportamiento; cambio de propiedad del código.

### Decisiones de diseño (para el reviewer)
1. `ModelLocation::model_dir()` devuelve `&Path` (cero clones); `resolve_local_model_path` sigue devolviendo `PathBuf` para no romper su firma pública.
2. Las listas de candidatos viven en `config.rs` (`pub(crate)`), y `model_files_present` es la única puerta `pub` que MCP usa: el crate MCP no puede ver `pub(crate)`.
3. La 4.ª candidata incondicional del MCP (`embeddings/models/multilingual-e5-small/...` con dir no vacío) se eliminó a propósito: era la misma clase de bug que FIND-698 (un default que repara un path configurado). El caso real se cubre con `embeddings_asset_candidates` + `model_files_present` en `find_existing_model_dir`.
4. El error strict no cambia CUÁNDO falla (sigue en `try_embedding_provider` y `embed_as`), solo agrega `ModelLocation::diagnostic()` con el path configurado y el descubierto.
