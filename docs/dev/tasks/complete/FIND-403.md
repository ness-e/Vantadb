---
title: "FIND-403 - external tests for utils pure logic and tui REPL"
kind: task
status: completed
description: "Tests externos de la lógica pura de src/utils y del REPL de src/tui (feature tui) + humo de shred y skills; re-export mínimo #[doc(hidden)] para hacer alcanzable el REPL desde tests/."
tags: [vantadb, tests, tui, utils, shred, skills]
---

# FIND-403: módulos de `src/` sin referencia desde la suite de tests (re-definida: solo `tui` sin cobertura externa)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md (Task 7)
- **Fuente:** Backlog `FIND-403` + plan Task 7 (Paso 0 re-medido 2026-12-14)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust
- **Turns estimados:** 20
- **Medición:** `rg -c 'tui::' tests` → 0 (fila del plan; confirmado en discovery); `rg -c 'utils::' tests` → la fila dice 4, pero la medición real de discovery da 109 líneas en 3 ficheros (`public-api.txt` 105, `common/env_var.rs` 1, `fastgate_and_group_commit_test.rs` 3) — el "4" de la fila no reproduce (review P2-01 finding 3)
- **Creado:** 2026-12-15T10:00
- **last-synced:** 2026-12-15T10:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 1 step (cierre)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/bin/vanta-cli.rs:406` → `tui::run_tui`; `src/tui/mod.rs:79,89,110` → `repl::{ReplState, render_repl, handle_repl_key}`; `src/config.rs`, `src/cli_handlers/{config,mcp_init,server}.rs`, `src/hardware/mod.rs` → `utils::{env_chain, env_value, env_present}`; `src/sdk/builder.rs` → `utils::duplicate_prevention`; `src/sdk/api/memory.rs` → `shred::ShreddedRowStore`; `src/server/{handlers,pagination}.rs`, `vantadb-mcp/src/skills.rs`, `src/sdk/builder.rs` → `skills::SkillStore` |
| Callees | `repl`: `crate::{storage, executor, cli_handlers, error}` + `ratatui`/`crossterm` (feature `tui`); `utils`: `twox_hash`, `parking_lot`, `serde`; `shred`: `crate::{backend, query, Value}`; `skills`: `crate::{entity, storage, sdk::types}` |
| Implicaciones | Sin cambio de comportamiento. `#[doc(hidden)] pub use repl::{handle_repl_key, ReplState}` es aditivo, feature-gated (`tui`, NO default), ausente del golden `tests/api/public-api.txt` y de `docs/api/`. No afecta performance, serialización ni datos. Tests nuevos bajo `tests/` no tocan producción. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/tui/mod.rs` (159 L), `src/tui/repl.rs` (540 L), `src/utils/mod.rs` (78 L), `src/utils/confidence_metrics.rs` (451 L), `src/utils/duplicate_prevention.rs` (630 L), `src/utils/fs.rs` (187 L). Parciales por API: `src/skills.rs:1-330`, `src/shred/mod.rs:1-300,1060-1199`, `src/sdk/types.rs:634-783`.
- **Archivos referenciados hacia dentro (imports/deps):** `src/tui/repl.rs` → `crate::storage::StorageEngine`, `crate::executor`, `crate::cli_handlers::data::query_is_mutating`; `src/utils/duplicate_prevention.rs` → `twox_hash`, `parking_lot`, `serde`; `src/shred/mod.rs` → `crate::backend::{BackendPartition, BackendWriteOp, StorageBackend}`, `crate::query::RelOp`, `crate::Value`; `src/skills.rs` → `crate::entity`, `crate::storage::StorageEngine`, `crate::sdk::types`.
- **Archivos que referencian a los editados (referencias entrantes):** grep `tui::` en `src/` → solo `src/lib.rs:173` y `src/bin/vanta-cli.rs:406`; grep `utils::env_` en `src/` → `config.rs:616,632,950`, `cli_handlers/config.rs:40,54`, `cli_handlers/mcp_init.rs:194-216`, `cli_handlers/server.rs:321,381`, `hardware/mod.rs:117-124,329-330,758-760,807-849`; grep `utils::duplicate_prevention` → `sdk/builder.rs:83,355,393,402`; `tests/fastgate_and_group_commit_test.rs:19,47,231-232`.
- **Veredicto impacto:** **bajo** — solo se agrega visibilidad oculta de un módulo existente (feature no-default) y ficheros de test nuevos; ninguna rama de producción cambia.

## Contrato

"`cargo nextest run --profile audit -p vantadb --test utils_logic --test shred_smoke --test skills_smoke` y `cargo nextest run --profile audit -p vantadb --features tui --test tui_repl` pasan; `cargo nextest run --profile audit -p vantadb --features tui --lib -E 'test(utils) or test(tui) or test(shred) or test(skills)'` pasa; `cargo fmt --check` y `cargo clippy -p vantadb --tests --features tui -- -D warnings -A dead_code` sin warnings nuevos. **Desviación declarada del clippy:** `-A dead_code` es necesario porque `src/config.rs:866` (`resolve_ort_dylib_path` sin usar) es WIP sin commitear de OTRO carril; sin el allow el único error es ese, verificado en la salida del compilador (review P2-01)."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Cómo testear el REPL de `tui` externamente si `mod repl` es privado? | A) no tocar producción: solo inline (menos valor externo, contrato incumplido) / B) `#[doc(hidden)] pub use repl::{handle_repl_key, ReplState};` (re-export mínimo, feature no-default, sin golden) | B | ✅ decidido-por-evidencia: contrato exige tests externos; precedente del repo `src/index_port.rs:31-34` (`#[doc(hidden)] pub` como sello para tests). Gate D disparado: `question` no disponible en subagente (abortado) → default documentado |
| 2 | ¿Qué cubre `utils` externo? | A) todo, incluidos `env_*` / B) solo la superficie pública real | B | ✅ decidido-por-evidencia: `env_present/env_value/env_chain` son `pub(crate)` (`src/utils/mod.rs:26-51`) → inalcanzables desde otro crate; ya cubiertos inline (`utils/mod.rs:53-77`, `hardware/mod.rs:807-849`) |
| 3 | ¿Humo de `shred` sobre `filter_verdict`? | A) forzarlo vía API pública inexistente / B) superficie pública pura (`infer_field_type`, `matches_shredded`, discriminantes `repr(u8)`) | B | ✅ decidido-por-evidencia: `filter_verdict` es `pub(crate)` (`shred/mod.rs:232`) y ya tiene inline tests (`:1106-1172`) |
| 4 | ¿Humo de `skills`? | A) fixture de backend pesado / B) motor in-memory + `SkillStore::new(&engine)` | B | ✅ decidido-por-evidencia: patrón `src/skills/tests.rs:12-19` y `vantadb-mcp/tests/skills_tests.rs:29-34` |
| 5 | Feature `tui` no default: ¿dónde corre el test? | A) `#![cfg(feature = "tui")]` silencioso / B) cfg + `--features tui` explícito en el comando de verify documentado | B | ✅ decidido-por-evidencia: `Cargo.toml:202` `tui = [ratatui, crossterm, cli]`; el pre-mortem del plan advierte el silencio del cfg → el comando se documenta y se corre en esta tarea |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el build default no cambia (el módulo `repl` solo existe con `tui`); ningún test inicializa terminal/raw mode; no se modifica lógica de producción de `utils`, `shred`, `skills` ni `repl`; no se toca WIP de otros carriles.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --test utils_logic --test shred_smoke --test skills_smoke` ✅ · `cargo nextest run --profile audit -p vantadb --features tui --test tui_repl` ✅ · `cargo fmt --check` ✅
- **Deuda pendiente:** el test externo de `tui` solo corre con `--features tui` (no está en la suite default/CI); `handle_repl_key`/`ReplState` quedan expuestos `#[doc(hidden)]`.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-403: tests externos de la lógica pura de `utils` y del REPL de `tui`; humo de `shred` y `skills` |
| `lastAction` | Discovery completo + task file creado |
| `result` | PARTIAL (en ejecución) |
| `nextAction` | Step 1: exponer `repl` y escribir `tests/tui_repl.rs` |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-980 (siguiente del plan) |

`contract`:
```
contract:
  verificacion: cargo nextest run --profile audit -p vantadb --test utils_logic --test shred_smoke --test skills_smoke && cargo nextest run --profile audit -p vantadb --features tui --test tui_repl
  evidencia:
    - claim: repl es inalcanzable desde tests/ sin cambio de visibilidad
      evidencia: src/tui/mod.rs:8 (mod repl privado)
      confianza: alta
    - claim: env_* es pub(crate) y ya tiene cobertura inline
      evidencia: src/utils/mod.rs:26-51 + hardware/mod.rs:807-849
      confianza: alta
    - claim: filter_verdict es pub(crate) con inline tests
      evidencia: src/shred/mod.rs:232,1106-1172
      confianza: alta
  artefactos: docs/dev/tasks/FIND-403.md, tests/tui_repl.rs, tests/utils_logic.rs, tests/shred_smoke.rs, tests/skills_smoke.rs
  invariantes: build default sin cambio; sin terminal en tests; sin tocar WIP ajeno
  deuda: test tui solo con --features tui; repl #[doc(hidden)] pub
  queda_pendiente: decisión de CI para --features tui (no es de este carril)
```

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva (cambios aditivos y test-only; el hidden module sigue el patrón aceptado `index_port.rs:31-34`).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable cumple + fmt + clippy + nextest de los tests del cambio |
| **Commit** | Commit atómico, conventional con task ID, `git diff` limpio del scope |
| **Release** | N/A — tarea de tests, sin cambio user-visible ni de release; justificado en Notas |

## Herramientas necesarias
- Terminal Rust: `cargo nextest run --profile audit -p vantadb ...`, `cargo clippy`, `cargo fmt --check`
- `pwsh dev-tools/ocr-review.ps1 -Format json`
- `dev-tools/verify_changed.ps1`
- `dev-tools/git-commit-isolated.ps1`

**Skills cargadas (SDP):** test-driven-development (pinned) · systematic-debugging (pinned) · source-driven-development · doubt-driven-development · incremental-implementation · rust-write-tests · constraint-driven-development · ponytail (ya activo en la sesión). No se cargaron `campaign-executor`/`progreso`: el plan file y el Backlog son WIP de otro carril (PROHIBIDO editarlos en esta tarea), así que sus pasos de escritura no aplican.

## Investigation Notes

- `src/tui/mod.rs:8` declara `mod repl;` **privado**: un test de integración (crate separado) no puede nombrar `handle_repl_key`, `ReplState`, `fmt_bytes`, `byte_index` ni `char_len`. Se re-exportan solo `handle_repl_key` y `ReplState` como `#[doc(hidden)] pub use` (feature `tui`) para testear el contrato externo sin terminal; el renderer sigue privado.
- `byte_index`/`char_len`/`fmt_bytes` son privados incluso dentro de `repl`: se verifican indirectamente por `handle_repl_key` y `.stats`; `fmt_bytes` además directo desde el bloque inline de `repl.rs` (mismo crate).
- `src/utils/mod.rs` helpers `env_*`: `pub(crate)`; ya cubiertos inline (propio `env_chain` y `hardware/mod.rs`). No se duplica.
- `src/utils/fs.rs`: todo `pub(crate)` + inline tests → no testeable externamente.
- `shred`: la lógica interna del row store (`filter_verdict`, `encode/decode`) es `pub(crate)` y ya tiene inline tests; externo se cubre el contrato público puro (`infer_field_type`, `matches_shredded`, discriminantes congelados `repr(u8)`).
- `skills`: `SkillStore` es `pub` y `StorageEngine` abre in-memory con `Config { backend_kind: InMemory }`; el patrón ya existe en `src/skills/tests.rs` y `vantadb-mcp/tests/skills_tests.rs`.
- `crossterm` es dependencia opcional del crate habilitada por `tui`; el test de integración la usa solo bajo `--features tui` (dev-dependencies no la declaran).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — no aplica: no toca trust boundaries, input de usuario, auth ni dependencias; solo tests y visibilidad de módulo feature-gated.
- [x] **PERFORMANCE** — no aplica: sin hot paths; los tests nuevos no corren en producción.

## Steps

### Step 1: Exponer `repl` y tests externos del REPL de tui (RED → GREEN)
- **Archivos:** `src/tui/mod.rs`, `tests/tui_repl.rs`
- **Acción:** `#[doc(hidden)] pub use repl::{handle_repl_key, ReplState};`; test con `#![cfg(feature = "tui")]` + motor in-memory: handle_repl_key (Char multibyte, Backspace, Delete, Left/Right, Home/End), historial Up/Down, PageUp/PageDown, Enter limpia input, `.clear`, `.stats` (fmt_bytes por salida), cap MAX_HISTORY (201 ejecuciones → 200), cap de resultados (51 nodos → "... and 1 more"), read-only write limit.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features tui --test tui_repl` → ✅ 12 passed
- **Estado:** ✅ COMPLETED

### Step 2: `tests/utils_logic.rs`
- **Archivos:** `tests/utils_logic.rs`
- **Acción:** token_jaccard_similarity (vacío/vacío, caso/underscore, solape exacto), normalize_content/hash_content (trim+lower determinista, hashes iguales solo si normalizados iguales), FastGateDecision::classify_with_exact (fronteras 0.92/0.85/0.78, exact_dup), fast_gate_classify == classify, DuplicatePreventionFilter (fresh/dup, dominios bytes/key ciegos entre sí, saturation counters y clamp a MAX_BLOOM_BITS), compute_confidence_friction (fórmula exacta) y OriginCollisionTracker (slash/rehabilitate/reset; `#[allow(deprecated)]`).
- **Verify:** `cargo nextest run --profile audit -p vantadb --test utils_logic` → ✅ 15 passed
- **Estado:** ✅ COMPLETED

### Step 3: `tests/shred_smoke.rs`
- **Archivos:** `tests/shred_smoke.rs`
- **Acción:** humo de la superficie pública pura: `infer_field_type` para cada variante; `matches_shredded` (I64/F64 los 6 ops, Bool/String solo Eq/Neq, mismatch de tipo falso); discriminantes congelados `ShreddedFieldType as u8` 0..=4 (formato on-disk); `ShreddedSchema::default()` vacío.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test shred_smoke` → ✅ 7 passed
- **Estado:** ✅ COMPLETED

### Step 4: `tests/skills_smoke.rs`
- **Archivos:** `tests/skills_smoke.rs`
- **Acción:** `SkillStore::new(&engine)` in-memory: create → v1 head + hash non-empty; get_head devuelve lo creado; list (owner/prefix) lo ve; create mismo contenido → idempotent; create mismo (owner,name) con otro contenido → ExecutionConflict; update → v2 head y v1 demovido.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test skills_smoke` → ✅ 5 passed
- **Estado:** ✅ COMPLETED

### Step 5: Inline de `fmt_bytes` en `repl.rs`
- **Archivos:** `src/tui/repl.rs` (bloque `#[cfg(test)]`)
- **Acción:** test directo de las fronteras de `fmt_bytes` (B/KB/MB/GB, 1000 exacto y 999) dentro del bloque inline existente.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features tui --lib -E 'test(utils) or test(tui) or test(shred) or test(skills)'` → ✅ 87 passed
- **Estado:** ✅ COMPLETED

### Step 6: Verify full acotado + OCR + review + commit
- **Archivos:** todo el scope
- **Acción:** fmt, clippy (`--tests --features tui`), nextest de los 4 tests + lib filtrada, `verify_changed.ps1`, `ocr-review.ps1`, review por `vanta-review` (declarado no-independiente si comparte modelo), commit local con `git-commit-isolated.ps1`.
- **Verify:** `campaign_verify_cmd` de los comandos de arriba → ✅ (5/5 comandos; ver Registro de verificación) + review P2-01 ✅ approve + commit local
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna (wave 1).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto fresco). Corre en el **mismo modelo** que el implementador por el fallback de AGENTS.md §Fallback de modelo → veredicto **NO independiente** (punto 4): requiere segunda revisión con modelo distinto o humana antes del cierre definitivo del orquestador.
- **Lanzamientos:** 1º falló por límite de uso del proveedor; reintento único declarado con el modelo de la sesión; el review completó.
- **Premisa (H-07):** ✅ confirmada para `tui` (`rg -c 'tui::' tests` → `tests/tui_repl.rs:1`, era 0). El número de `utils` de la fila no reproduce (finding 3) → corregido en Medición/Notas.
- **Enfoque:** ✅ el re-export mínimo `#[doc(hidden)] pub use repl::{handle_repl_key, ReplState}` es preferible a `pub mod repl` (solo lo necesario, renderer privado). Alternativas evaluadas: solo inline (rechazada: contrato exige externos), mover la lógica pura (rechazada: depende de `crossterm` opcional), test vía binario (rechazada: requiere PTY).
- **Cómo se probó:** el revisor re-ejecutó 27 + 12 + 87 tests, `cargo fmt --check` y clippy con `-A dead_code` → todo verde; trazó ≥3 aserciones por fichero hasta una mutación que las rompería.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos.
  - [x] No saltarse la clarificación: Gate D intentado (`question` abortó en subagente) → default documentado.
  - [x] No declarar done sin verificar.
  - [x] No ignorar fallos: los 2 fallos iniciales de test se diagnosticaron y corrigieron.
  - [x] No un solo intento de búsqueda.
  - [x] No copiar sin citar.
  - [x] No reintentar en bucle: 2 fallas mismo-error no ocurrieron; budget reset documentado.
  - [x] Pasos conectados al objetivo.
  - [x] No degradar chequeos en paths de dinero/seguridad (N/A).
  - [x] Paradas explícitas.
  - [x] SKILLS_CARGADAS cubre el dominio (SDP v3: pinned TDD + systematic-debugging cargadas).
- **Veredicto:** ✅ **approve** (no independiente) con findings; disposición:
  - F1 (edición concurrente durante el review) — reconocido: el implementador ajustó el re-export mientras corría; el veredicto aplica al snapshot final re-verificado.
  - F2 (tests `tui` no corren en CI) — fuera de zona (CI = vanta-lead); deuda declarada.
  - F3/F4/F5 (medición, cita `Cargo.toml`, desviación clippy) — corregidos.
  - F6/F8/F9/F10 (Bloom sobreclaim, carry de fmt_bytes, `repr`, schema tautológico) — corregidos/renombrados.
  - F7 (duplicación inline/externa de 2 casos) — aceptado (DAMP; la externa prueba reachability).

## Notas

### Registro de verificación (mecánica, no auto-reporte)
- `cargo nextest run --profile audit -p vantadb --test utils_logic` → **15 passed** (campaign_verify_cmd ✅)
- `cargo nextest run --profile audit -p vantadb --test shred_smoke` → **7 passed** (campaign_verify_cmd ✅)
- `cargo nextest run --profile audit -p vantadb --test skills_smoke` → **5 passed** (campaign_verify_cmd ✅)
- `cargo nextest run --profile audit -p vantadb --features tui --test tui_repl` → **12 passed** (campaign_verify_cmd ✅)
- `cargo nextest run --profile audit -p vantadb --features tui --lib -E 'test(utils) or test(tui) or test(shred) or test(skills)'` → **87 passed** (campaign_verify_cmd ✅)
- `cargo fmt --check` → ✅ limpio
- `cargo clippy -p vantadb --tests --features tui -- -D warnings -A dead_code` → ✅ limpio. **El `-A dead_code` es obligatorio por WIP AJENO**: `src/config.rs:866` (`resolve_ort_dylib_path` sin usar) está modificado sin commitear por otro carril; no se toca. Sin el allow, el gate `-D warnings` falla por ese warning ajeno.
- `campaign_verify_cmd` devolvió `Budget exceeded` (605 min acumulados) → `campaign_budget_reset(taskId="FIND-403")` y reintento, según pipeline; no cuenta como retry de código.
- `campaign_validate_scope` marcó `tests/tui_repl.rs` OUT_OF_SCOPE porque el campo "Archivos clave" del plan solo lista rutas `src/`; el prompt de la tarea autoriza explícitamente "ficheros de test nuevos bajo `tests/` asociados". Check advisory, documentado.
- `campaign_update_task_state` NO se llama: escribe el plan file, marcado PROHIBIDO (WIP del carril server).

### Medición (H-02)
- Antes (fila): `rg -c 'tui::' tests` → **0**; `rg -c 'utils::' tests` → **4**.
- Al cerrar: `rg -c 'tui::' tests` → `tests/tui_repl.rs:1`; `rg -c 'utils::' tests` → 113 líneas en 4 ficheros (public-api.txt 105, common/env_var.rs 1, fastgate 3, utils_logic 4). El cambio de `tui` es el **efecto buscado** del fix (0 refs externas era la premisa confirmada en discovery; ahora hay test externo), no una refutación de la premisa. El número de `utils` de la fila del plan (4) no reproduce ni antes ni después: se registra la medición real (review P2-01 finding 3).

### Otras decisiones
- El plan file `2026-12-14-backlog-codigo-workspace-2.md` está marcado PROHIBIDO (WIP del carril server): NO se actualiza en esta tarea, igual que `docs/dev/Backlog.md`. El cierre documental por `progreso` queda fuera de zona.
- Release N/A: cambio test-only, sin superficie user-visible (el módulo oculto no se documenta ni aparece en default).
- `fmt_bytes` se prueba directo inline porque es privado; `byte_index`/`char_len` se ejercitan indirectamente vía `handle_repl_key` (multibyte, Home/End/Left/Right/Delete).
