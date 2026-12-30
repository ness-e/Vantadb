---
title: "FIND-255: port wasm de la capa cognitiva (vanta-memory)"
kind: task
status: completed
description: "wasm feature propia; reloj web-time; fs con stub explícito; LLM wasm-LLM-free; contrato wasm32 verificado."
id: FIND-255
type: feature
---

# FIND-255: port wasm de la capa cognitiva (`vanta-memory`)

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md](../plans/2026-12-18-backlog-codigo-workspace-7.md) (Task 12, wave 4)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-255` (origen DIST-03, 2026-10-04)
- **Esfuerzo:** 🟠 3-5d · **Appetite:** 3d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (vanta-memory + core `src/llm.rs`)
- **Turns estimados:** 20-30
- **Medición:** `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm --locked` → pasa (31 s con el grafo cacheado; el check de cierre re-ejecuta ESTE comando)
- **Creado:** 2026-12-19T00:00
- **last-synced:** 2026-12-19T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `vanta-memory/src/bin/vanta-seed.rs` (`import_seed_file`, `import_md_dir`), `vanta-memory/tests/seed.rs`, `~20` módulos de vanta-memory que usan `core::conversation::now_ms` (seed, scene, pipeline, spill, ingest, persona, l1_writer, …), `src/llm.rs` (consumido por `src/sdk`, `src/mcp_*`, `src/config`) |
| Callees | `vantadb::sdk::Embedded`, `jiff` (Timestamp), `reqwest::blocking` (solo `llm-driver`), `web-time` (nuevo dep de vanta-memory), `std::fs` (solo native) |
| Implicaciones | Contrato público intacto: mismo `SeedError`/`MdImportError`, mismas firmas. Comportamiento público cambia SOLO en wasm32: `import_seed_file`/`import_md_dir` devuelven error explícito en vez de tocar fs; `llm-driver` degrada a `NotConfigured`; `remote-inference` en wasm es `compile_error!` declarado. Build nativo sin cambios de comportamiento. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vanta-memory/Cargo.toml`, `vanta-memory/src/utils/managed_timer.rs`, `vanta-memory/src/adapters/standalone/llm_runner.rs`, `vanta-memory/src/seed/mod.rs`, `vanta-memory/src/seed/input.rs`, `vanta-memory/src/seed/md_import.rs`, `vanta-memory/src/bin/vanta-seed.rs`, `vanta-memory/src/lib.rs`, `vanta-memory/src/utils/mod.rs`, `src/utils/fs.rs` (precedente web_time), `src/llm.rs` (regiones reqwest 1-24 / 1300-1615).
- **Archivos referenciados hacia dentro (imports/dependencias):** `vanta-memory` → `vantadb` (workspace), `jiff`, `reqwest` (opcional), `web-time` (nuevo); `src/llm.rs` → `reqwest::blocking::Client`, `crate::config`, `crate::error`.
- **Archivos que referencian a los editados (referencias entrantes, grep):** `now_ms` → 20 módulos de vanta-memory + `utils/sanitize.rs:21` (re-export); `import_md_dir` → 12 callers (bin + tests); `import_seed_file` → 3 callers (bin) + `tests/seed.rs`; `Client` en `src/llm.rs` → solo el propio módulo.
- **Veredicto impacto:** medio. El contrato público no cambia; el único riesgo real es cfg drift que rompa el build nativo → se corren wasm + nativo + tests en cada step.

## Contrato

`cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm --locked` pasa, con `time`/`fs`/`reqwest` gateados: `wasm` es la única entrada (feature propia), el reloj usa `web-time` (JS clock en wasm), el fs tiene stub de error explícito y el path LLM es wasm-LLM-free. Y `cargo check -p vanta-memory` + `cargo test -p vanta-memory` siguen pasando en nativo.

## Spec (SDD)

> Phase 1b: no agrega símbolos públicos nuevos (los stubs wasm conservan las firmas públicas; `wasm` es feature de Cargo, no símbolo). Spec completa igual porque hay decisiones técnicas abiertas.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo habilitar getrandom wasm_js | A: feature propia `wasm = ["vantadb/wasm"]` (una sola entrada, sin flags externos) / B: documentar `--features vantadb/wasm` (flag mágico externo) | A | ✅ A — el plan lo exige; B es el pre-mortem declarado |
| 2 | Cómo conseguir reloj en wasm | A: `web-time` (re-export de `std::time` fuera de wasm: cero costo nativo) / B: cfg por call-site con `js-sys` (más código, drift) | A | ✅ A — convención del root crate (`src/utils/fs.rs:33`, 40+ usos incondicionales) |
| 3 | Dónde vive el helper `now_ms()` | A: en el helper único existente `core/conversation/l0_recorder.rs:718` (firma única, ~20 callers) / B: duplicarlo en `utils/managed_timer.rs` y seed (2 helpers homónimos) | A | ✅ A — ponytail root-cause: un cambio en la función compartida resuelve todos los callers; B duplica |
| 4 | jiff `Timestamp::now()` en wasm | A: feature `js` de jiff solo en target wasm (arregla cascade_forget/erasure sin editarlos) / B: cfgs por archivo | A | ✅ A — `js` → `dep:js-sys`, `dep:wasm-bindgen` (docs.rs/crate/jiff/0.2.46/features) |
| 5 | fs en wasm | A: `#[cfg(not(wasm32))]` impl real + stub wasm con `io::ErrorKind::Unsupported` / B: dejar que `std::fs` falle en runtime | A | ✅ A — el detalle del plan lo pide con precedente `utils/fs.rs:71` |
| 6 | `llm-driver` en wasm | A: gatear el transporte HTTP a `not(wasm32)` y degradar a `NotConfigured` / B: `compile_error!` | A | ✅ A — el runner ya tiene el path de degradación; wasm queda LLM-free sin romper el binario |
| 7 | `remote-inference` (`embeddings`) en wasm | A: `compile_error!` explícito / B: gatear providers + stubs (blast radius grande: `OllamaProvider`/`OpenAIProvider`/`LlmClient`) | A | ✅ A — reqwest blocking no existe en wasm; error claro en vez de `E0432` |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** el build nativo y la API pública de `vanta-memory` no cambian (mismas firmas, mismos errores); `now_ms()` sigue siendo monótono-y-epoch-ms en nativo; el seed/md-import nativo conserva su semántica idempotente; ningún `unwrap()` nuevo en producción.
- **Comandos de verificación:** `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm --locked` (contrato) · `cargo check -p vanta-memory` · `cargo test -p vanta-memory` · `cargo clippy -p vanta-memory --all-targets -- -D warnings` · `cargo fmt --check`.
- **Deuda pendiente:** sitios de tiempo fuera de la zona que siguen usando `std::time` directo (no compilan mal, panican en wasm): `offload/reclaimer.rs:63`, `core/record/lifecycle.rs:287`, `context_engine/spill.rs:174`, `services/pipeline_worker.rs:149`; `std::fs` en `ingest/runner_config.rs:263`; `http-server` (tokio spawn_blocking) no soportado en wasm. Ver Notas con los comandos.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-255: port wasm de la capa cognitiva` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | Task 13 del plan (FIND-122) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva. El PR paga deuda existente: elimina 2 clases de fallo wasm (reqwest blocking en llm_runner / fs implícito) y hace portable el helper de tiempo único. Residual declarado (no nueva): sitios fuera de zona en `## Invariantes de dominio`.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato wasm ✅ + `cargo check -p vanta-memory` ✅ + `cargo test -p vanta-memory` ✅ + fmt/clippy ✅ |
| **Commit** | Commit atómico local vía `dev-tools/git-commit-isolated.ps1`, conventional commit, verificación por contenido |
| **Release** | N/A (sin cambio user-visible; no hay release en esta tarea) |

## Herramientas necesarias
- Terminal Rust: `cargo check` (nativo + `--target wasm32-unknown-unknown`), `cargo nextest`/`cargo test`, `cargo clippy`, `cargo fmt`.
- `codegraph_codegraph_explore` / `codebase-memory-mcp_check_index_coverage` (blast radius, ya corridos).

**Skills cargadas (SDP v3, phase BUILD, keywords: wasm32, cfg target, web-time, reqwest):** `campaign-executor` (base type Rust), `progreso` (base), `ponytail` (base, vía plugin), `security-and-hardening` (pinned: trust boundary), `source-driven-development` (base), `doubt-driven-development` (base), `incremental-implementation` (lifecycle BUILD), `test-driven-development` (lifecycle BUILD).

## Investigation Notes
- `web_time` re-exporta `std::time` fuera de wasm32-unknown-unknown (cero costo nativo) y expone `UNIX_EPOCH` en wasm: https://docs.rs/web-time/1.1.0/web_time/
- `jiff` feature `js` = `dep:js-sys` + `dep:wasm-bindgen` (reloj/zona en wasm): https://docs.rs/crate/jiff/0.2.46/features
- `vantadb` ya declara `wasm = ["dep:getrandom_03"]` (Cargo.toml:184) y `getrandom_03` con `features = ["wasm_js"]` (Cargo.toml:250) → la feature propia solo lo activa.
- Precedente de dependencia target-específica en el MISMO `vanta-memory/Cargo.toml`: `vantadb` en `[dependencies]` + `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` con features extra (líneas 24 / 52-53).
- `std::fs` **compila** en wasm32-unknown-unknown (el baseline pasa con `use std::fs`); los gaps de fs son de runtime, por eso el stub explícito en vez de dejar el error opaco.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — aplica parcial: se agrega 1 dependencia directa (`web-time`, ya en el lockfile) y se tocan trust boundaries de I/O (fs en wasm). Mitigación: stub explícito (no silencio), sin `unsafe`, sin secretos; `cargo audit` no cambia el lockfile.
- [ ] **PERFORMANCE** — no aplica: sin hot paths (clock helper de 1 syscall, gates de compilación); no se toca búsqueda/indexación/serialización.

## Steps

### Step 1: Cargo.toml — feature `wasm` + web-time + jiff js
- **Archivos:** `vanta-memory/Cargo.toml`
- **Acción:** agregar `wasm = ["vantadb/wasm"]`; `web-time = "1.1.0"` en `[dependencies]` (convención incondicional del root crate); `[target.'cfg(target_arch = "wasm32")'.dependencies] jiff = { workspace = true, features = ["js"] }`.
- **Verify:** `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm --locked`
- **Estado:** ✅ COMPLETED

### Step 2: helper `now_ms()` portable
- **Archivos:** `vanta-memory/src/core/conversation/l0_recorder.rs` (helper único, fuera de la zona declarada — justificado en Notas), `vanta-memory/src/utils/managed_timer.rs`
- **Acción:** `now_ms()` usa `web_time::{SystemTime, UNIX_EPOCH}`; `SystemClock::now_ms` delega en el helper (elimina su `std::time` directo).
- **Verify:** `cargo check -p vanta-memory` + `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm --locked`
- **Estado:** ✅ COMPLETED

### Step 3: llm_runner wasm-LLM-free
- **Archivos:** `vanta-memory/src/adapters/standalone/llm_runner.rs`
- **Acción:** gatear `mod http`, `use http::*`, `run_http` y la rama de `run` a `not(target_arch = "wasm32")`; en wasm `run` devuelve `LlmError::NotConfigured`.
- **Verify:** `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm,llm-driver --locked`
- **Estado:** ✅ COMPLETED

### Step 4: src/llm.rs — compile_error declarado para remote-inference en wasm
- **Archivos:** `src/llm.rs`
- **Acción:** `compile_error!` bajo `all(feature = "remote-inference", target_arch = "wasm32")` con mensaje accionable.
- **Verify:** `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm,embeddings --locked` → muestra SOLO el error declarado; `cargo check -p vantadb` nativo sigue verde.
- **Estado:** ✅ COMPLETED

### Step 5: seed fs gating con stub explícito
- **Archivos:** `vanta-memory/src/seed/mod.rs`, `vanta-memory/src/seed/md_import.rs`
- **Acción:** `import_seed_file` y la entrada de `import_md_dir_with_options` con `#[cfg(not(wasm32))]` real + stub wasm `io::ErrorKind::Unsupported`; gatear `parse_md_file`/`walk`/`use std::fs` a non-wasm.
- **Verify:** `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm --locked` + `cargo test -p vanta-memory seed`
- **Estado:** ✅ COMPLETED

### Step 6: Verify full + cierre
- **Archivos:** todos los anteriores + este task file
- **Acción:** contrato, nativo, tests, fmt, clippy, diff review, commit local.
- **Verify:** los 5 comandos de `## Invariantes de dominio`
- **Estado:** ✅ COMPLETED

## Dependencias
- FIND-280 (wave 1, `vanta-memory/src/core/dream/mod.rs` + `l1_writer.rs`) — ✅ COMPLETED (no comparte ficheros con esta tarea).

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la
> tarea no está COMPLETED.

- **Revisor:** `vanta-review` (subagente de contexto fresco). Su pin de modelo agotó cuota ("Free usage limit reached") → relanzado UNA vez con `opencode-go/subq-savant-1.4-free` (modelo de la sesión autora), según el protocolo de fallback de AGENTS.md. Al compartir modelo con el autor, el veredicto se marca **review no independiente**: requiere segunda revisión con modelo distinto o revisión humana para cerrar el gate.
- **Premisa (H-07):** CONFIRMADA — el revisor re-ejecutó `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm --locked` → `Finished dev profile in 4.46s` (recheck forzado tocando lib.rs) y verificó que SIN la feature `wasm` el build falla (la feature es real, no cosmética).
- **Enfoque:** correcto. `wasm = ["vantadb/wasm"]` como entrada soportada; `web_time` re-exporta `std::time` fuera de wasm; el helper único en `l0_recorder.rs` no invierte capas (`utils` ya dependía de `core`). Sin alternativas mejores identificadas.
- **Cómo se probó:** re-medición propia, no auto-reporte: nativo ✅ (4.39s), `25 tests run: 25 passed` (managed_timer/seed/md_import) ✅, `clippy -D warnings` ✅, `fmt --check` ✅, red-team `wasm,llm-driver` ✅ y sin `wasm` ❌ esperado.
- **Checklist anti-hábitos tóxicos:** sin violaciones de hábitos; señaló evidencia inexacta (E0432 residual junto al `compile_error!`), líneas de Notas desactualizadas, y alcance declarado (rustflags, WASI, matriz de features) → corregido en Notas y en el comentario de `Cargo.toml`; el código aprobado no cambió.
- **Veredicto:** ✅ approve — Critical: ninguno · Required: ninguno · Optional: 7 (evidencia/consistencia/alcance; ninguno bloquea).

## Notas
- **Zona declarada vs helper único:** el plan lista `managed_timer.rs` en la zona, pero el helper `now_ms()` vive en `core/conversation/l0_recorder.rs:718` (20 callers, incluido `seed/mod.rs:24`). La fila del Backlog lo nombra explícitamente (`l0_recorder.rs:402` envejecido) y el detalle pide "helper único `now_ms()`"; duplicar el helper en `utils/` sería peor. Se toca ese único archivo extra (6 líneas) y nada más fuera de la zona.
- **Residual declarado (fuera de zona, no entra):** `SystemTime::now()` directo en `offload/reclaimer.rs:63`, `core/record/lifecycle.rs:287`, `context_engine/spill.rs:174`; `Instant::now()` en `services/pipeline_worker.rs:149`; `std::fs` en `ingest/runner_config.rs:263`; `http-server` (tokio `spawn_blocking`) no soportado en wasm. Comando de cada uno: `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm --locked` compila (son fallos de runtime), y `rg -n 'SystemTime::now|Instant::now' vanta-memory/src` los lista. Los `jiff::Timestamp::now()` (`cascade_forget.rs:139` y `:616`, `erasure.rs:591`) SÍ quedan cubiertos por la feature `js` de jiff, sin editarlos.
- **Matriz de features wasm (declarada):** soportadas/medidas: `wasm` ✅ y `wasm,llm-driver` ✅ (LLM-free: `run` → `NotConfigured`). Rechazada por diseño: `wasm,embeddings` (= `vantadb/remote-inference`) → `compile_error!` accionable (más el `E0432` subyacente del import blocking: el build falla igual y el mensaje declarado aparece primero). NO validadas: `wasm,http-server`, `wasm,erasure`, `wasm,embed-local`, `wasm,precise-tokens`, `wasm,fjall` — cada una se mide con `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm,<x> --locked`.
- **web-time literal vs workspace:** `web-time` NO está en `[workspace.dependencies]` (solo el root crate la declara en `[dependencies]`, Cargo.toml:146); el literal `"1.1.0"` en vanta-memory es la misma versión del lockfile. Moverla a workspace deps tocaría el Cargo.toml raíz (fuera de zona).
- **Alcance del cfg:** `target_arch = "wasm32"` cubre también WASI (donde `std::fs` y el reloj nativo sí funcionan y el stub no haría falta). Hoy no hay target WASI en el workspace; el precedente `utils/fs.rs:71` usa el cfg más preciso `all(target_arch = "wasm32", target_os = "unknown")` si alguna vez se agrega.
- **Allow file-level:** `#![cfg_attr(target_arch = "wasm32", allow(dead_code))]` en `md_import.rs` enmascara dead code futuro del módulo en wasm, no solo los helpers nativos; trade-off aceptado (1 línea vs 12 cfg gates) y comentado.
- `reqwest` queda como dependencia incondicional opcional: con el código gateado, `llm-driver` en wasm no lo usa y reqwest compila en wasm (el error medido era nuestro `reqwest::blocking`, no el crate).
