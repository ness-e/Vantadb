---
title: "FIND-179 - el probe no distinguia 'modelo ausente' de 'modelo inutilizable'"
kind: task
status: completed
description: "`run_onnx` devolvia `Option<Vec<f32>>` y colapsaba 'no hay modelo' con 'la inferencia fallo': el provider caia al dummy en silencio con `fallback:false`. Se introduce `OnnxError`, un registro de ultimo fallo, `classify_model` y el estado `ModelUnusable` en el probe, con 7 tests de regresion."
tags: [vantadb, embeddings, onnx, probe, observability]
---

# FIND-179: Probe de embeddings no detecta modelo presente-pero-corrupto

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (sección «core (`src/`)»)
- **Fuente:** `docs/dev/Backlog.md:181` (fila `FIND-179`), origen review slice DEF-08
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟡 Media
- **Tipo:** Rust core
- **Turns estimados:** 8
- **Medición:** `rg -n "fn run_onnx" src/llm.rs` → `1078:    fn run_onnx(&self, text: &str) -> Option<Vec<f32>> {` (re-ejecutada 2026-12-04)
- **Medición (H-02, re-ejecutada al cerrar):** `rg -n "fn run_onnx" src/llm.rs` → antes `1078:    fn run_onnx(&self, text: &str) -> Option<Vec<f32>> {` · después `1237:    fn run_onnx(&self, text: &str) -> std::result::Result<Vec<f32>, OnnxError> {`. El ancla es una **ubicación**, no un contador de defecto: el número de línea cambia porque el fix inserta código; lo que se re-mide es la firma (el `Option` que colapsaba ambos estados ya no existe). La premisa se sostiene: el defecto estaba en HEAD y el código actual expresa la distinción pedida (`NotLoaded` vs `Inference`, `ModelFiles::Unusable`).
- **Creado:** 2026-12-04T00:00
- **last-synced:** 2026-12-04T23:59
- **Estado:** ✅ COMPLETED
- **Recitation MCP:** `campaign_update_task_state(completed)` con payload `review{approve}` devolvió
  `updated:false` + `taskFound:true` — el plan `2026-12-04-correcciones-lote.md` no tiene columna
  `Estado` en la fila, así que el server no puede escribir el token de estado ahí. El registro
  autoritativo es este task file (§Review + DoD); el orquestador decide si traduce el estado.
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 3 steps (provider → probe → verify+review)

## Premisa verificada (H-07) — confirmada con evidencia en HEAD

| # | Afirmación de la fila | Evidencia en HEAD | Veredicto |
|---|---|---|---|
| 1 | `run_onnx` colapsa «sin modelo» y «falló» en `None` | `src/llm.rs:1079-1080` → `let tokenizer = self.warm.tokenizer.as_ref()?; let session_opt = self.warm.session.as_ref()?;` y los 8 `.ok()?` de `src/llm.rs:1082-1149` devuelven el mismo `None` para tokenize/tensor/`sess.run()`/extract/forma | **confirmada** |
| 2 | El provider sirve dummy en silencio aunque el modelo exista | `src/llm.rs:1059-1075`: `if let Some(v) = self.run_onnx(&effective) { … }` → cae a `if !self.allow_dummy { Err } ` → `Ok(self.deterministic_embed(text))`; no distingue ausente de fallido | **confirmada** |
| 3 | El probe reporta `Ready` / `fallback:false` con modelo presente-pero-corrupto | `src/embedding_health.rs:172-188`: `degraded` = solo `!model_present` ∨ `ort_err`; `src/embedding_health.rs:259-275`: `model_files_present` = mera existencia de `*.onnx` + `tokenizer.json` | **confirmada** |
| 4 | La aproximación está documentada | `src/embedding_health.rs:19-21`: «files present ⇒ assumed real. A present-but-corrupt model still degrades silently inside the provider» | **confirmada** |

**Causa raíz (una, no dos):** el proveedor no tiene un estado «modelo instalado pero inutilizable».
`WarmLocal::build` (`src/llm.rs:296-331`) decide `session = try_load_session(...)` y `tokenizer =
try_load_tokenizer(...)` sin registrar el *porqué* de un `None`, así que `run_onnx` —y con él
`embed_as`— no puede distinguir (a) «no hay modelo: dummy documentado de CI» de (b) «hay modelo y
no carga/falla: corrupción». El probe hereda el mismo agujero porque su único insumo es la
existencia de ficheros (`embedding_health.rs:259`).

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `embed_as` (`src/llm.rs`, único caller de `run_onnx`) → trait `EmbeddingProvider::embed/embed_query/embed_batch` → `src/executor.rs:531,753` (auto-embed INSERT/InsertMessage), `src/sdk/api/memory.rs:345-374` (`embed_missing_vectors`), `vantadb-mcp/src/handlers/tools.rs` (`embed_texts`/`put`), `vantadb-python` (provider FFI) |
| Callers del probe | `src/cli_handlers/config.rs:637` (`vanta doctor`/`status`), `src/cli_handlers/server.rs:96` (banner `vanta server`); consumidores MCP de `capabilities` leen el mismo `EmbeddingHealth` |
| Callees | `src/embedding_health.rs` → `crate::llm::LocalOnnxProvider::{resolve_model_path, tokenizer_candidates}`, `crate::llm::last_embedding_failure`, `crate::config::resolve_local_model_path`, `ort::init_from` |
| Implicaciones | **Contrato público:** `EmbeddingHealth` es `pub`; se **añade un valor** al campo `status` (`"ModelUnusable"`) y se reutiliza `reason:"model"` (vocabulario `dylib\|model\|api`, `DISTRIBUTION.md:214`). Ningún consumidor compara `status` (grep: solo `fallback`), y `fallback: Some(true)` ya está cubierto por ambas superficies → additivo, **no** rompe contrato. **Comportamiento:** en el camino «modelo instalado pero inutilizable» `embed()` pasa de `Ok(dummy)` a `Err(Embedding)` — es el objetivo («nunca silencioso»), no un efecto colateral, y `is_synthetic()` deja de reportar `true` para ese estado (si no, MCP/executor cortocircuitaban antes de llamar). El dummy documentado (modelo ausente, dylib roto, skip de presupuesto) queda intacto. **Performance:** el probe sigue O(1) ficheros (sin cargar sesión); el hot path de embed gana un `OnceLock::get()` (load relaxed) por llamada exitosa, y un lock solo si hay un fallo previo registrado. **Datos:** sin migración ni re-indexación. **Docs:** se actualizó el párrafo de triggers de `docs/dev/strategy/DISTRIBUTION.md` §7 (afirmaba «session panic → dummy», ya falso con pesos presentes) |
| Riesgo | **bajo** (2 ficheros de código + 1 doc + 1 test de integración, sin `unsafe`, sin nuevos `pub` items; símbolo nuevo solo `pub(crate)`) |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/embedding_health.rs` (501 L), `src/llm.rs:150-350 ·
  349-493 · 490-609 · 608-682 · 740-1009 · 1013-1216 · 1780-1959`, `src/executor.rs:515-574`,
  `src/cli_handlers/config.rs:625-674`, `src/cli_handlers/server.rs:140-184`,
  `src/config.rs:426-462 · 582-655`
- **Archivos referenciados hacia dentro:** `src/embedding_health.rs` → `crate::config::{Config,
  resolve_local_model_path}`, `crate::llm::{LocalOnnxProvider, ort_cpu_gate}`, `ort::init_from`;
  `src/llm.rs` → `crate::memory_governor`, `crate::config::LlmCfg`
- **Archivos que referencian a los editados:** `rg -n "embedding_health|EmbeddingHealth" src/` →
  `src/lib.rs:103`, `src/cli_handlers/config.rs:637`, `src/cli_handlers/server.rs:96`;
  `rg -n "run_onnx|is_real\(\)|is_synthetic\(\)" src/` → `src/llm.rs` (definición + `embed_as`),
  `src/executor.rs:532,754`, `src/sdk/api/memory.rs:363`. `docs/` no documenta el campo `status`
  ni los valores `Ready/DegradedDummy/…` (grep sin hits) → sin doc de API que sincronizar
- **Veredicto impacto:** **bajo** — el cambio queda confinado a `src/llm.rs` +
  `src/embedding_health.rs` y sus tests; la semántica nueva es aditiva en el JSON y solo cambia
  el *outcome* del caso que la fila declara roto

## Contrato

```
cargo nextest run --profile audit -p vantadb --features embed-local -E 'test(find179)' --build-jobs 2
```
pasa (≥4 tests `find179_*`), y:
1. un modelo con pesos presentes pero no cargables devuelve `Err(Error::Embedding)` — nunca un
   vector determinista — aunque `VANTADB_ALLOW_DUMMY_EMBEDDINGS=true`;
2. el probe devuelve `fallback == Some(true)`, `status == "ModelUnusable"` y `notice` no vacío
   para ese mismo modelo, y `last_embedding_failure()` es `Some`;
3. el dummy documentado (modelo **ausente**) sigue devolviendo `Ok(384 dims)` en modo lenient
   (`f414_new_honors_allow_dummy_env` sigue verde) y `Ready` para un modelo sano.

## Spec (justificación por evidencia — no es feature-add)
Gate 1b: **no** se añade `pub fn`/tool/endpoint/método de binding. Símbolos nuevos:
`pub(crate) fn last_embedding_failure()` (intra-crate) y `pub(crate)` sobre el privado
`resolve_model_path`. Sin superficie de usuario nueva.

| # | Decisión | Opciones (+tradeoff) | Resuelto |
|---|----------|----------------------|----------|
| 1 | ¿Dónde se corta el silencio? | A) probe hace inferencia real (exacto, pero ~2.4 s + 470 MB por `status` — FIND-706 lo prohíbe) / B) el provider falla fuerte y el probe lee el fallo registrado + olfatea ficheros (barato, no 100 %) | **B** — la fila ya declara A «no apto para status» (`src/embedding_health.rs:19-21`) |
| 2 | ¿Qué evidencia barata de corrupción usa el probe? | A) cargar la sesión (2.4 s) / B) señales inequívocas de fichero roto: tamaño mínimo + primer byte HTML/JSON/ZIP/ceros | **B** — fail-open ante lo desconocido: solo se reporta lo que no puede ser un ONNX/JSON válido; techo declarado en `ponytail:` |
| 3 | ¿Cómo distingue el provider «ausente» de «inutilizable»? | A) `model_files_present` (requiere onnx **y** tokenizer → un install parcial se rotula «ausente») / B) por pesos resueltos (`resolve_model_path`), y excluir el skip documentado de presupuesto | **B** — evidencia: el skip de memoria es degradación *deliberada* y documentada (`src/llm.rs:901-925`), no corrupción |
| 4 | ¿Cambia el fallback dummy con `allow_dummy=true`? | A) no (sigue dummy → bug) / B) solo para «pesos presentes pero inutilizables»; el dummy queda para «sin modelo» | **B** — `f414_new_honors_allow_dummy_env` usa un dir inexistente (`src/llm.rs:1904`) y sigue verde |
| 5 | ¿Nuevo valor en `reason`? | A) `"inference"` (rompe el vocabulario cerrado `dylib\|model\|api` de `DISTRIBUTION.md:214`) / B) reusar `"model"` | **B** — cero vocabulario nuevo |

## Invariantes de dominio (handoff - MUST)

- **Invariantes a preservar:**
  1. **Nunca se persiste un vector sintético** (FIND-484/485): el camino dummy de CI sigue
     devolviendo determinista, pero solo cuando **no hay pesos** (`src/executor.rs:541`).
  2. **`EmbeddingHealth` sigue siendo serializable y aditivo**: no se renombran campos ni se
     quitan valores de `status` existentes (`Ready`, `StrictUnavailable`, `DegradedDummy`,
     `NotApplicable`).
  3. **El probe no carga la sesión ONNX** (coste de `status`): solo mira ficheros y el fallo
     registrado en proceso.
  4. **Strict mode sigue fallando cerrado** con `Error::Embedding` y su mensaje accionable.
- **Comandos de verificación:**
  `cargo nextest run --profile audit -p vantadb --features embed-local -E 'test(find179) or test(def08) or test(f414) or test(test_strict_embeddings_policy)' --build-jobs 2` → verde;
  `cargo clippy -p vantadb --all-targets --features embed-local -- -D warnings`; `cargo fmt --check`.
- **Deuda pendiente:** el probe de un proceso **fresco** (`vanta status` sin haber embebido nada)
  sigue sin poder detectar un ONNX con tamaño plausible y cuerpo corrupto — solo lo detecta al
  primer `embed()` (que ahora falla fuerte) o si el fichero cae en una señal inequívoca.
  Cerrar ese resto exige inferencia real en el probe = coste vetado por FIND-706. Se documenta
  en el doc-comment del módulo (`ponytail:` con techo y vía de upgrade).

## Steps atómicos

1. ✅ **RED — provider.** `find179_present_but_unloadable_model_errors_instead_of_dummy`
   (`src/llm.rs`): temp dir con `model.onnx` basura + `tokenizer.json` basura, modo
   lenient → corrió **rojo** devolviendo `[-0.07068212, 0.070480995, …]` (384 dims
   sintéticas) en vez del error exigido.
2. ✅ **GREEN — provider.** `WarmLocal.unusable` (con las tres exclusiones: sin pesos,
   skip de presupuesto, runtime ORT inutilizable), `run_onnx → Result<_, OnnxError>`
   (`NotLoaded` vs `Inference`), `embed_as` falla fuerte + `record_embedding_failure`,
   `resolve_model_path` → `pub(crate)`.
3. ✅ **RED+GREEN — probe.** `ModelFiles { Absent, Present, Unusable }`,
   `model_presence()` (existencia vía el loader + sniff de cabecera),
   `local_health_with_strict(…, runtime_err, …)` con `status: "ModelUnusable"`;
   `model_files_present` eliminado (sin callers desde el refactor de executor a
   `provider.is_synthetic()`, y era la única fuente del warning `dead_code`).
4. ✅ **VERIFY + review.** `cargo fmt --check` 0 · `cargo clippy -p vantadb --all-targets --features embed-local -- -D warnings` 0 · nextest acotado `58/58` · re-medición H-02 registrada · `vanta-review` en 2 rondas (`changes-required` → `approve`) con fixes aplicados y re-verificados.

## Definition of Done (3 niveles)

| Nivel | Criterio | Estado |
|---|---|---|
| 1 · Unit | 7 tests `find179_*` (3 en `src/llm.rs`, 4 en `src/embedding_health.rs`) verdes; `def08_*`, `f414_*`, `f100_*` existentes verdes | ✅ |
| 2 · Integración | `cargo nextest run --profile audit -p vantadb --features embed-local -E 'test(llm) or test(embedding) or test(f100) or test(f414)' --build-jobs 2` → `58 tests run: 58 passed` (incluye `f100_*`, `f414_*`, budget, `embedding_fallback_visibility`) | ✅ |
| 3 · Gate | `cargo fmt --check` ✅ · `cargo clippy -p vantadb --all-targets --features embed-local -- -D warnings` ✅ (se usa `--features embed-local` porque `--all-features` no compila en esta caja: `librocksdb-sys` falla en `cl.exe`) · re-medición H-02 registrada · veredicto P2-01 **approve** | ✅ |

## SECURITY / PERFORMANCE

- **Security:** sin `unsafe`; sin input externo nuevo; el mensaje de error incluye `model_dir`
  (ya visible en `status`) — no filtra secretos. Sin dependencias nuevas.
- **Performance:** hot path de `embed()` gana un `OnceLock::get()` (load relaxed) y, solo tras un
  fallo previo, un lock. El probe suma 2 `fs::metadata` + 2 lecturas de ≤64 B. Sin carga de
  sesión (se preserva el ahorro de FIND-706: 2421 ms → ~forward pass).

## Review (P2-01, agente distinto)

- **Tier (globs del diff):** `src/llm.rs` + `src/embedding_health.rs` no matchean
  `docs/api/**`, `src/sdk/**`, `src/parser/**`, `src/storage/**`, `src/wal*.rs`,
  `src/serialization/**`, `src/index/serialize/**`, `src/binary_header.rs`, `src/node/**`,
  `src/text_index.rs` → **Fast tier** (verify mecánico + spot-check), sin rebaja de rigor en
  la premisa (H-07).
- **Revisor:** `vanta-review`, sesión `ses_dbc5bb4a2ffeSO8U8xMCicISi1` (contexto distinto al
  autor `ses`; P2-01).
- **Ronda 1 — veredicto `changes-required`.** Premisa **confirmada** contra `HEAD`
  (`HEAD:src/llm.rs:1078` + `:1059-1075`; `HEAD:src/embedding_health.rs:172-188` + `:19-21`).
  Hallazgos y disposición:

| # | Sev | Hallazgo | Disposición |
|---|-----|----------|-------------|
| M1 | media | El test e2e ramificaba en `warm.unusable.is_some()`: si el gate regresaba a `None`, pasaba igual (no falsable) | ✅ `assert!(provider.warm.unusable.is_some())` cuando `ensure_ort_ready()` es `true` (y `is_none()` cuando no); + test puro `find179_classify_model_keeps_documented_degradations` que cubre las 3 exclusiones |
| M2 | media | Slot de fallo global sin clave por modelo: un éxito en el modelo B borraba el fallo de A y viceversa | ✅ `Option<(model_dir, msg)>`; `last_embedding_failure(dir)` sólo devuelve match; `clear` sólo limpia el mismo dir. Tests de no-contaminación cruzada |
| M3 | media | `is_synthetic()` cortocircuitaba en MCP antes de `embed`, así que el `Err` nuevo nunca llegaba a `put`/query | ✅ `is_synthetic() = !is_real() && unusable.is_none()`: un modelo instalado-roto ya no es «synthetic», los callers intentan la llamada y reciben el error fuerte (sin tocar `vantadb-mcp`, fuera de mi zona) |
| M4 | media | Sin test del cableado `health_for` (`model_presence` + fallo registrado) ni de las exclusiones con pesos presentes | ✅ `find179_health_for_wires_presence_and_runtime_facts` + los tests de `classify_model` |
| L1 | baja | `DISTRIBUTION.md:245-248` decía «session panic → dummy», ya falso para pesos presentes | ✅ párrafo actualizado (incluye el caso nuevo y el remedio correcto) |
| L2 | baja | «no valid `ModelProto` is under this floor» era falso | ✅ comentario reescrito como heurística de modelos publicados |
| L3 | baja | El error strict recomendaba «remove it to use the synthetic provider», que strict no sirve | ✅ mensaje: «el fallback sintético sólo se usa sin modelo instalado y con `VANTADB_STRICT_EMBEDDINGS=false`» |
| L4 | baja | `ensure_ort_ready()` corría en el skip por presupuesto (init + warn engañoso) | ✅ `let ort_usable = budget_ok && ensure_ort_ready();` |
| L5 | baja | DoD3 citaba `clippy --all-features`, incompilable en esta caja (`librocksdb-sys`) | ✅ gate reescrito con `--features embed-local` + salida registrada |
| nit | — | «≥4 tests» cuando hay 5 | ✅ conteo real: 7 tests `find179_*` |

- **Ronda 2 — veredicto `approve`** (mismo revisor, `ses_dbc5bb4a2ffeSO8U8xMCicISi1`): M1-M4 y L1-L5
  **cerrados**. Nuevos hallazgos menores y su disposición:

| # | Sev | Hallazgo | Disposición |
|---|-----|----------|-------------|
| N1 | baja | El warn de `try_load_session` («degrade to deterministic vectors…») y su comentario eran falsos con pesos presentes | ✅ mensaje y comentario reescritos: el modelo se trata como inutilizable y las llamadas fallan cerrado |
| N2 | baja | Slot único: un fallo posterior de otro modelo pisa la entrada | ✅ `ponytail:` declarando el techo (sólo el último modelo fallido es visible) y la vía de upgrade (`BTreeMap<dir, msg>`) |
| N3 | nit | Doc del trait decía «no real session ⇒ synthetic» sin la excepción | ✅ `FIND-179` añadido al doc de `EmbeddingProvider::is_synthetic` |
| N4 | nit | El task file seguía citando `clippy --all-features` en §Invariantes | ✅ corregido a `--features embed-local` |
| N5 | nit | Sin test de la dirección *clear* de M2 | ✅ `find179_unusable_model_state_never_serves_dummy` ahora limpia el *otro* modelo (no borra) y luego el propio (borra) |

  Evidencia de la ronda 2: revisor re-ejecutó `nextest -E 'test(find179)'` → 7/7 y una corrida más
  amplia → 23/23; `fmt` y `clippy --features embed-local` limpios. Post-nits (mismo árbol):
  `58 tests run: 58 passed`, `fmt` 0, `clippy -D warnings` 0.
- **Tier aplicado:** Fast (globs no adversariales) + revisión adversarial igual por decisión del
  ejecutor (P2-01), sin waiver.

## Deuda técnica (Regla 6)

**Saldo neto:** sin deuda nueva (se usa un campo `model_dir` que estaba con `#[allow(dead_code)]`
y se elimina esa supresión; el sniff es una heurística con techo declarado, no deuda).
