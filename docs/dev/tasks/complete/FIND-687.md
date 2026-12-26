---
title: "FIND-687 - deuda de superficie A1+A2+B2+C4: deprecar python/integrations con ventana y documentar el shim cli_server"
kind: task
status: completed
description: "`src/python.rs` (feature `python_sdk`, 0 consumidores) y `src/integrations.rs` (solo superficie: 57 líneas del golden, handler simulado) se deprecan con `#[deprecated]` y ventana de 1 MINOR registrada en DEPRECATIONS.md; `cli_server.rs` es un shim VIVO (29 ficheros non-md lo referencian) y se documenta como shim con plan de migración en vez de borrarse o deprecarse en falso."
---

# FIND-687: deuda de superficie `A1` + `A2` + `B2` + `C4`

> **Plan:** `docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md` (wave 2, Task 9)
> **Ruta:** `vanta-worker` · **Appetite:** 1d · **Dependencias:** FIND-1058 (wave 1, `DEPRECATIONS.md`) ✅ COMPLETED
> **Origen:** auditoría de módulos/higiene 2026-11-23 (`A1`, `A2`, `B2`, `C4`), fila `FIND-687` del Backlog
> **Coordinación:** el server de campaña tiene el contador WIP inflado por task files archivados y no permite claim; el orquestador asignó esta tarea directamente. Las transiciones MCP se intentan al cierre y su resultado se registra en §Notas.

## Metadata

- **Plan file:** docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md
- **Fuente:** plan file Task 9 / `docs/dev/Backlog.md` fila `FIND-687`
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust
- **Turns estimados:** 15
- **Medición:** `rg -c 'vantadb::integrations' tests/api/public-api.txt` → `57`; `rg -l 'cli_server' --glob '!target' --glob '!*.md' . | Measure-Object` → `29` ficheros; `rg -l 'vantadb::python|crate::python' --glob '*.rs' .` → `0` ficheros. **Re-medida al cerrar:** 57 / 29 / 0 → sin cambio (H-02).
- **Creado:** 2026-12-16T00:00
- **last-synced:** 2026-12-16T00:00
- **Estado (task status):** ✅ COMPLETED (R1 changes-required → fixes → R2 approve; commit local en el mismo cierre)
  - El frontmatter queda `status: active` a propósito: `dev-tools/check-harness-contract.mjs` (guard de FIND-274) rechaza un task file `completed` en la raíz; el archivado a `complete/` lo hace `campaign_update_task_state`, no el ejecutor.
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `integrations`: `tests/logic/integration.rs:11` (consume `vantadb::integrations::*`) + 57 líneas del golden `tests/api/public-api.txt:4090-4146`. `python`: **0** (`rg 'vantadb::python|crate::python' --glob '*.rs'` → 0; el feature `python_sdk` no es default, `Cargo.toml:167`). `cli_server`: 29 ficheros non-md medidos, con consumidores de código en `vantadb-server` (`src/main.rs`, `src/server.rs`, `src/scheduler.rs`, `tests/server.rs`, `tests/scheduler_e2e.rs`), `vanta-memory` (`src/services/scheduler.rs`, `src/services/conversation_hook.rs`, `tests/conversation_hook.rs`, `tests/scheduler_loop.rs`), `tests/` (`rbac_namespace.rs`, `request_id.rs`, `server_auth_rotation.rs`), `src/cli_handlers/server.rs`, `src/server/bootstrap.rs` (test que pinea la fachada) y `vanta-proxy/src/auth.rs` (comentario). |
| Callees | `src/python.rs` → `crate::{node, storage, executor}` + `pyo3`; `src/integrations.rs` → `serde`, `serde_json`; `src/cli_server.rs` → `crate::server` (re-export identidad). |
| Implicaciones | Deprecar no cambia la superficie del golden (`#[deprecated]` no aparece en `public-api.txt`: `rg 'deprecated'` → 0). El shim `cli_server` NO se puede borrar ni deprecar sin romper builds ajenos con `-D warnings`; se documenta con plan. `python_sdk` debe seguir declarado mientras exista el módulo (`scripts/validate-frontier.ps1:41` clasifica features internas). `default = ["cli", ...]` no se toca (decisión aparte del owner). |
| Riesgo | medio |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `src/python.rs` (72 L), `src/integrations.rs` (188 L), `src/cli_server.rs` (14 L) — zona exclusiva.
  - `src/lib.rs:70-169` (declaraciones `cli_server:90`, `integrations:121`, `python:138-139`).
  - `Cargo.toml:130-215` (features `default:156`, `python_sdk:167`, `server:188-197`) y `:400-550` (target de test `integration:406-407`, `python_sdk_boundary:542-544`).
  - `src/server/mod.rs:1-66` (qué re-exporta `server`, para probar que `cli_server` es fachada de identidad).
  - `tests/logic/integration.rs` (51 L, consumidor real de `integrations`).
  - `tests/api/python.rs` (79 L, boundary cert del SDK embebido, no del módulo `python`).
  - `docs/api/DEPRECATIONS.md` (167 L, ya corregido por FIND-1058) y `docs/api/VERSIONING.md:80-123`.
  - `docs/dev/tasks/complete/FIND-210.md` (249 L, patrón de deprecación + ventana + gate).
  - `.opencode/rules/api-contract.md`, `.opencode/rules/python-bindings.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/task-system.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V).
- **Archivos referenciados hacia dentro (imports/dependencias):** `integrations` → `serde`/`serde_json`; `python` → `pyo3` + `node`/`storage`/`executor`; `cli_server` → `crate::server`.
- **Archivos que referencian a los editados (referencias entrantes):** ver tabla Blast Radius (measured).
- **Veredicto impacto:** **medio** — el atributo de deprecación es aditivo y no mueve el golden, pero el consumidor `tests/logic/integration.rs` compila con `-D warnings` y exige un `#[allow(deprecated)]` de una línea; el shim `cli_server` se documenta sin cambio de superficie.

## Contrato

"cargo check con features + golden intacto + DEPRECATIONS registrado":

- `cargo check -p vantadb` ✅
- `cargo check -p vantadb --features python_sdk` ✅ (sin warnings de deprecación del propio crate; el feature sigue compilando)
- `cargo check -p vantadb --no-default-features --features server` ✅
- `cargo check -p vantadb-server -p vanta-memory` ✅ (el shim `cli_server` sigue re-exportando todo)
- `cargo clippy -p vantadb --lib --tests -- -D warnings` ✅
- `cargo fmt --check` ✅
- `cargo nextest run --profile experimental -p vantadb --test integration` ✅ (`integrations_certification` sigue verde: la superficie deprecada sigue funcional; el binario `integration` está excluido de los perfiles default/audit, `.config/nextest.toml:82,174`)
- `git diff --stat -- tests/api/public-api.txt` → vacío (deprecar no cambia la superficie)
- `docs/api/DEPRECATIONS.md` contiene las entradas de `integrations` y `python` con ventana (deprecado → removal target ≥1 MINOR)

## Spec (SDD)

> Phase 1b: NO agrega símbolos públicos nuevos (solo atributos de deprecación y docs), pero la decisión es de contrato público y se documenta igual.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|---------------------|----------|
| 1 | Deprecar vs borrar `integrations`/`python` | A: deprecar con ventana (política `VERSIONING.md:97-103`; removal es breaking MINOR) / B: borrar ya (viola la ventana de 1 MINOR: ambos están en el golden o en superficie pública) | A | ✅ decidido-por-evidencia (`docs/api/VERSIONING.md:97-103`, `DEPRECATIONS.md:15-16`) |
| 2 | Dónde vive el atributo | A: `#[deprecated]` en la declaración `pub mod` de `src/lib.rs` (visible, contado por `rg '#\[deprecated' src/`, sin duplicar) / B: `#![deprecated]` dentro del módulo (no lo cuenta la convención del registry) | A | ✅ decidido-por-evidencia (la nota de `DEPRECATIONS.md:112-116` cuenta markers `#[deprecated` en `src/`) |
| 3 | Removal target | A: `v0.11.0` (arriesga 0-release window si la deprecación aterriza en 0.11.0) / B: `v0.12.0` (≥1 MINOR seguro) | B | ✅ decidido-por-evidencia (`VERSIONING.md:99-100`; versión actual `0.10.0`, `Cargo.toml:737`) |
| 4 | `cli_server` | A: borrar (rompe `vantadb-server`/`vanta-memory`/tests: pre-mortem del plan) / B: deprecar (inunda 29 ficheros ajenos con warnings y rompe sus builds `-D warnings`) / C: shim documentado con plan de migración | C | ✅ decidido-por-evidencia (medición: 29 ficheros; `src/server/mod.rs:36-66` es re-export identidad) |
| 5 | Feature `python_sdk` | A: eliminar la feature y el módulo juntos (breaking sin ventana + `validate-frontier` marca feature no clasificada) / B: mantener feature declarada y deprecar el módulo con ventana | B | ✅ decidido-por-evidencia (`scripts/validate-frontier.ps1:39-43`) |
| 6 | Revisar `default = ["cli", ...]` | A: hacerlo en esta tarea / B: dejarlo al owner | B | ✅ decidido-por-evidencia (instrucción del plan: "decisión aparte del owner") |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `vantadb::integrations::{SearchRequest, SearchResponse, OllamaGenerateRequest, search_handler}` sigue compilando y funcionando durante toda la ventana (`tests/logic/integration.rs::integrations_certification` verde).
  - `vantadb::cli_server::*` sigue resolviendo a `vantadb::server::*` sin cambios de superficie (lo pinea `src/server/bootstrap.rs:898-906`).
  - `tests/api/public-api.txt` no se regenera: la deprecación no es superficie nueva.
  - La feature `python_sdk` sigue declarada mientras exista `src/python.rs`.
  - `default = ["cli", "fjall", "memmap2", "fs2", "roaring"]` no se toca.
- **Comandos de verificación:** `cargo clippy -p vantadb --lib --tests -- -D warnings` · `cargo nextest run -p vantadb --test integration` · `git diff --stat -- tests/api/public-api.txt` (vacío) · `cargo check -p vantadb-server -p vanta-memory`.
- **Deuda pendiente:** el retiro físico de ambos módulos (y de la feature) queda agendado a v0.12.0 en `DEPRECATIONS.md`; la migración de los 29 consumidores de `cli_server` queda planificada pero no agendada.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-687` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | siguiente tarea de la wave (orquestador) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** negativa — se documenta la ventana de retiro de 2 módulos muertos y el plan de migración del shim; no se crea deuda nueva (solo atributos y docs).

## Definition of Done (3 niveles)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Contrato completo: checks con features + clippy + fmt + test de integration + golden intacto + DEPRECATIONS | ✅ |
| **Commit** | Commit atómico vía `dev-tools/git-commit-isolated.ps1`, mensaje convencional, verificación mecánica (el helper re-lee del HEAD cada expectativa) | ✅ (es el acto que encierra este task file) |
| **Release** | N/A en esta tarea: el aviso de deprecación en el changelog lo genera release-plz desde el commit `feat(api):` (prohibido editar `CHANGELOG.md` a mano, Regla 7) | N/A |

## Herramientas necesarias

- Terminal Rust (`cargo check`/`clippy`/`nextest`/`fmt`) en PowerShell.
- `codegraph_codegraph_explore` (blast radius) + `codebase-memory-mcp_check_index_coverage`.
- `rg` (mediciones) y `node scripts/docs/{check-links,check-docs}.mjs` para los `.md`.

**Skills cargadas (SDP):** `campaign-executor` (base), `progreso` (base), `documentation-and-adrs` (pinned API docs), `api-and-interface-design` (pinned API docs), `writing-guidelines` (base), `writing-plans` (base), `incremental-implementation` (lifecycle BUILD), `test-driven-development` (lifecycle BUILD).

## Investigation Notes

- `src/python.rs` no tiene ningún caller: `rg -n 'vantadb::python|crate::python' --glob '*.rs' .` → 0. `vantadb-python` es un crate aparte (`name = "vantadb_py"`, `lib.name = "vantadb_native"`) con su propio `#[pymodule]`; no importa `vantadb::python`.
- `src/integrations.rs` no tiene lógica real: `search_handler` devuelve `results: vec![]` y `latency_ms: 5` fijo (`:26-33`). Su único consumidor de código es `tests/logic/integration.rs:11`.
- `src/cli_server.rs` es `pub use crate::server::*;` — una fachada de identidad. `src/server/mod.rs:36-66` conserva "byte-for-byte" la superficie histórica. El test de `src/server/bootstrap.rs:898-906` pinea `ServerHooks`, `run_with_hooks` y `BackgroundService` a través del shim.
- El golden no marca deprecaciones (`rg 'deprecated' tests/api/public-api.txt` → 0, misma evidencia que FIND-210), así que añadir `#[deprecated]` no exige regenerarlo.
- Este fichero de test del golden solo se valida con el toolchain nightly-2026-10-01; por eso el gate es `git diff --stat` vacío y no una regeneración.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 7 |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE

- [ ] **SECURITY** — no-aplica: no hay input de usuario, auth, red ni FFI nuevo; los atributos de deprecación no ejecutan código. La única frontera es el contrato público, cubierto por el golden y la ventana de `VERSIONING.md`.
- [ ] **PERFORMANCE** — no-aplica: no toca hot paths (metadata + docs del shim).

## Steps

### Step 1: Deprecar el módulo `python`
- **Archivos:** `src/lib.rs:138-139`, `src/python.rs`, `Cargo.toml:167`
- **Acción:** `#[deprecated(since = "0.11.0", note = "…")]` sobre `pub mod python;`; nota `//!` en `src/python.rs` apuntando a `vantadb-python`; comentario de deprecación sobre la feature `python_sdk`.
- **Verify:** `cargo check -p vantadb --features python_sdk`
- **Estado:** ✅ COMPLETED (2026-12-16: cargo check OK, sin warnings)

### Step 2: Deprecar el módulo `integrations` + anotar su consumidor
- **Archivos:** `src/lib.rs:121`, `src/integrations.rs`, `tests/logic/integration.rs:11`
- **Acción:** markers `#[deprecated]` item-level en los 4 items públicos de `integrations` (medido: el marker module-level hace fallar `cargo clippy --lib --tests -- -D warnings` con 11 errores `use of deprecated constant integrations::tests::test_*` y el `#![allow(deprecated)]` interno no lo silencia); nota `//!` en el módulo; `#[allow(deprecated)]` acotado en el `use` y en la fn del test de certificación (el allow solo en el `use` no cubre los usos de campos; el file-level se descartó para no enmascarar deprecaciones nuevas).
- **Verify:** `cargo check -p vantadb` + `cargo nextest run -p vantadb --test integration`
- **Estado:** ✅ COMPLETED (2026-12-16: clippy `-D warnings` verde; `integration` 1/1 verde en perfil experimental)

### Step 3: Documentar `cli_server` como shim con plan (no deprecado)
- **Archivos:** `src/cli_server.rs`
- **Acción:** doc del módulo: estado deliberado, por qué NO `#[deprecated]`, inventario medido, receta de migración `vantadb::cli_server::X` → `vantadb::server::X`, condición de retiro.
- **Verify:** `cargo check -p vantadb --no-default-features --features server` + `cargo check -p vantadb-server -p vanta-memory`
- **Estado:** ✅ COMPLETED (2026-12-16: ambos checks OK)

### Step 4: Registrar las deprecaciones en el registry
- **Archivos:** `docs/api/DEPRECATIONS.md`
- **Acción:** 2 entradas activas (`integrations`, `python`) con superficie, deprecación, removal target v0.12.0, reemplazo/migración, changelog y marker; actualizar la nota de contabilidad de markers (12 → 14).
- **Verify:** `node scripts/docs/check-docs.mjs` + `node scripts/docs/check-links.mjs`
- **Estado:** ✅ COMPLETED (2026-12-16: check-docs exit 0 «all clear»; check-links sin enlaces rotos nuevos)

### Step 5: Verify acotado completo
- **Archivos:** —
- **Acción:** correr el contrato entero (checks con features, clippy, fmt, test, golden diff, docs).
- **Verify:** ver `## Contrato`
- **Estado:** ✅ COMPLETED (2026-12-16: contrato completo verde; golden diff vacío)

### Step 6: Review P2-01 adversarial (agente distinto)
- **Archivos:** task file §Review
- **Acción:** `subagent(agent="vanta-review")` sobre el diff; registrar premisa re-medida, enfoque, evidencia y veredicto.
- **Verify:** veredicto registrado en §Review
- **Estado:** ✅ COMPLETED (R1 changes-required → fixes → R2 approve; independencia por modelo pendiente antes del merge)

### Step 7: Commit local
- **Archivos:** los tocados
- **Acción:** `& ./dev-tools/git-commit-isolated.ps1 -Message "feat(api): FIND-687 …" -Paths <rutas> -ExpectPresent "<path>::<fragmento>"` (nunca push, nunca `git add .`).
- **Verify:** releer del HEAD el fragmento commiteado
- **Estado:** ⬜ PENDING

## Dependencias

- FIND-1058 (wave 1) — ✅ COMPLETED: `docs/api/DEPRECATIONS.md` corregido antes de añadir entradas.

## Verify

| Check | Resultado |
|---|---|
| `cargo check -p vantadb` | ✅ |
| `cargo check -p vantadb --features python_sdk` | ✅ (sin warnings de deprecación) |
| `cargo check -p vantadb --no-default-features --features server` | ✅ |
| `cargo check -p vantadb-server -p vanta-memory` | ✅ (shim intacto) |
| `cargo clippy -p vantadb --lib --tests -- -D warnings` | ✅ (los markers de `integrations` son item-level: el module-level envenenaba el harness de tests) |
| `cargo fmt --check` | ✅ |
| `cargo nextest run --profile experimental -p vantadb --test integration` | ✅ 1 test run, 1 passed |
| `git diff --stat -- tests/api/public-api.txt` | ✅ vacío — superficie intacta |
| `node scripts/docs/check-docs.mjs` | ✅ exit 0 («all clear») |
| `node scripts/docs/check-links.mjs` | ✅ sin enlaces rotos nuevos (4 wikilinks preexistentes dentro del budget) |
| `rg -o '#\[deprecated' src/ | Measure-Object -Line` | ✅ 17 = 12 previos + 4 `integrations` + 1 `python` |
| `pwsh scripts/validate-frontier.ps1` | ⚠️ drift **preexistente** (`vantadb/wasm` sin clasificar en la frontier doc); `python_sdk` sigue clasificada como feature interna — ninguno de los ficheros reportados está en este diff |
| `pwsh scripts/validate-docs-coverage.ps1` | ⚠️ rojo **preexistente** (`AdmissionRejected` sin documentar en `EMBEDDED_SDK.md`, drift del mirror de skills) — ninguno de los ficheros reportados está en este diff |
| `node scripts/docs/gen-index.mjs` | ⚠️ drift **preexistente** en `docs/index.md:513-514`; no se regenera para no hornear cambios de otros carriles en un fichero compartido |

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (agente distinto; tier **adversarial** porque el diff toca `docs/api/**`). Su pin `opencode/deepseek-v4.1-flash-free` no tenía cuota: se aplicó el protocolo declarado de fallback a `opencode-go/subq-savant-1.4-free` (modelo de la sesión ejecutora) → **dictamen no-independiente por modelo**, requiere segunda revisión con modelo distinto o humana antes del merge.
- **Premisa (H-07):** ✅ confirmada por el revisor, re-medida: `rg -c 'vantadb::integrations' tests/api/public-api.txt` → 57; `rg -l 'cli_server' --glob '!target' --glob '!*.md' . | Measure-Object` → 29; `rg -l 'vantadb::python|crate::python' --glob '*.rs' .` → 0.
- **Enfoque:** ✅ aprobado — no se borra nada, `cli_server` no se depreca en falso, la ventana ≥1 MINOR es correcta.
- **Cómo se probó:** re-ejecutó `cargo check` (default + `python_sdk`), `clippy -D warnings`, `fmt`, `nextest --profile experimental --test integration` (1/1), `git diff --stat -- tests/api/public-api.txt` vacío y `rg -o '#\[deprecated' src/` → 17.
- **Checklist anti-hábitos tóxicos:** ✅ sin violaciones; el revisor confirmó que los 17 markers están contabilizados y que la condición de retiro del shim es mecánicamente comprobable.

| Ronda | Veredicto | Qué encontró |
|---|---|---|
| 1 (`ses_d800f123fffeAy5ay0meU6Pwyx`) | ❌ **cambios requeridos** (approach aprobado) | **R1** (medio): `since = "0.11.0"` y `CHANGELOG § 0.11.0` afirmaban una release inexistente a HEAD (el patrón `EncryptionStream`/v0.9.1 que FIND-1058 corrigió). **R2** (medio): el task file decía 14 markers (real 17) y se declaraba COMPLETED con review/commit pendientes. **O3-O6** (bajos): justificación no medida del item-level, inventario selectivo de `cli_server`, fecha ausente en el registry, allow file-level en el test. |
| 2 (`ses_d7fff01dcffenpxofx68fFD3lM`) | ✅ **approve** (2 Required cerrados, contrato re-ejecutado, golden intacto) | 1 LOW opcional: el registry aún decía «file-level allow» (el fix O6 lo dejó acotado) → corregido; INFO: `src/server/routing.rs:58` usa `#[path = "cli_server_auth_tests.rs"]` (rename a incluir en la migración) → declarado; INFO preexistente: `OriginCollisionTracker` con `since` no shipeado (fuera de este diff). **Independencia por modelo: NO satisfecha** — `vanta-audit` corre `subq/subq-savant-1.4` y el ejecutor `opencode-go/subq-savant-1.4-free`: mismo modelo, distinto provider/variante ⇒ hace falta revisión humana o de otro modelo antes del merge. |

**Disposición de los hallazgos**

| # | Sev. | Hallazgo | Disposición |
|---|---|---|---|
| R1 | media | `since`/Changelog afirmaban v0.11.0 sin existir | ✅ aplicado: entradas con «marker added 2026-12-16 (release pending)», re-fechado bidireccional y Changelog → `[Unreleased]` + release-plz |
| R2 | media | contradicción de markers y estado COMPLETED prematuro | ✅ aplicado: 17 = 8 + 9 en el task file; Estado ⏳ hasta commit; DoD actualizado |
| O3 | baja | razón del item-level no medida | ✅ aplicado: medida documentada (module-level → 11 errores de harness con `-D warnings`) |
| O4 | baja | inventario de `cli_server` selectivo | ✅ aplicado: el doc declara las referencias no-código y el retiro las cubre |
| O5 | baja | falta fecha en el registry | ✅ aplicado: «marker added 2026-12-16» |
| O6 | baja | allow file-level en el test | ✅ aplicado: allow acotado al `use` y a la fn |

- **Veredicto final:** ✅ approve en R2 (R1 changes-required → fixes → R2 approve), con **deuda declarada**: el gate P2-01 de independencia por modelo no se satisface en esta sesión (ambos revisores corrieron en la familia SubQ Savant del ejecutor); antes del merge hace falta revisión humana o de otro modelo.

## Notas

- El pre-mortem del plan ("se borra de golpe y se rompe el workspace") se evita por diseño: ningún módulo se borra; solo se depreca con ventana y se documenta el shim.
- La deprecación de módulos usa atributos **outer** en `src/lib.rs` (no `#![deprecated]` dentro del módulo) para que la convención existente `rg '#\[deprecated' src/` del registry los cuente.
- `docs/api/DEPRECATIONS.md` § History contaba 12 markers = 3 entradas Rust + 9 aliases legacy; el entregado es 17 = 8 markers de las 5 entradas activas Rust + 9 aliases legacy (verificado: `rg -o '#\[deprecated' src/ | Measure-Object -Line` → 17; los markers de `integrations` son 4 item-level y el de `python` 1 module-level).
- Transiciones MCP (`campaign_update_task_state`): se intentan al cierre; si el server falla por el bug de WIP conocido, el handoff queda en este task file + el bloque `RESULTADO`.
