---
title: "FIND-648: read-only físico en el backend Fjall"
kind: task
status: completed
description: "Cierra la apertura read-only física de Fjall como upstream-blocked (fjall 3.1.12 no expone modo RO: 0 hits de read_only en su fuente, lock exclusivo, journal persistido) y rechaza el lector-por-copia (sin snapshot API → copia rasgada; costo unbounded)."
---

# FIND-648: read-only físico en el backend Fjall

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-20-backlog-codigo-workspace-8.md` (Task 6, wave 1)
- **Fuente:** `docs/dev/Backlog.md:471` (fila `FIND-648`)
- **Esfuerzo:** 🟠 3d+ (fila) — el cierre elegido (opción A, documentar el límite upstream) es docs-only: ~1h. La opción B (lector-por-copia) es lo que no entra en el appetite de 1d.
- **Prioridad:** 🟢 Baja (P3 en Backlog)
- **Tipo:** Docs (Rust doc-comments + ADR) | Mixto (zona incluye `src/backends/fjall_backend.rs`)
- **Turns estimados:** 5-8
- **Medición:** `rg -n 'read_only|ReadOnly' "$HOME/.cargo/registry/src/*/fjall-3.1.12/src"` → `0` matches (exit 1). En Windows el glob no lo expande rg ni PowerShell: se mide con `rg -n 'read_only|ReadOnly' (Get-ChildItem "$HOME\.cargo\registry\src" -Directory | ForEach-Object { Join-Path $_.FullName 'fjall-3.1.12\src' } | Where-Object { Test-Path $_ } | Select-Object -First 1)` → `0` (exit 1). Misma semántica: el árbol fuente completo de fjall 3.1.12 no contiene ningún `read_only`/`ReadOnly`.
- **Creado:** 2026-12-20T00:00
- **last-synced:** 2026-12-20T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/backends/registry.rs:33` (`FjallBackend::open` desde la factory), `src/backends/kv_crypto.rs:639,844,1153,1206,1256` (tests), `src/storage/engine/tests/read_only.rs` (tests del contrato) |
| Callees | `fjall::{Database, Keyspace, KeyspaceCreateOptions, PersistMode}` (fjall 3.1.12 / lsm-tree 3.1.10), `src/config.rs` (`Config::read_only`), `src/error.rs` |
| Implicaciones | Cambio **doc-only** en `fjall_backend.rs` (sin tocar firmas ni comportamiento): no rompe contratos, no cambia la API pública, no afecta performance ni serialización, no requiere migración. `ADR-0001` es documentación arquitectónica: su enmienda no cambia código. Los tests `read_only` existentes son la evidencia del contrato que ya se entrega. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/backends/fjall_backend.rs` (869 L), `src/storage/engine/tests/read_only.rs` (341 L), `src/storage/engine/tests/read_only_files.rs` (144 L), `docs/dev/architecture/adr/ADR-0001-unified-config-readonly.md` (124 L), `docs/dev/plans/2026-12-20-backlog-codigo-workspace-8.md` (421 L), `src/backends/rocksdb_backend.rs:190-259` (sección del open RO), `.opencode/rules/durability.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `fjall::{Database, Keyspace, KeyspaceCreateOptions, PersistMode}`; `crate::{backend, config::Config, error::{Error, Result}}`; `parking_lot::{MappedRwLockReadGuard, RwLock, RwLockReadGuard}`; `tracing::info`.
- **Archivos que referencian a los editados (referencias entrantes):** `src/backends/registry.rs`, `src/backends/kv_crypto.rs`, `src/storage/engine/tests/read_only.rs`; índices generados que citan ADR-0001 (`docs/index.md`, `docs/dev/master-index.md`, `llms.txt`, `docs/dev/architecture/adr/README.md`) — regenerados, nunca a mano.
- **Veredicto impacto:** **bajo** — solo cambian comentarios de documentación y una sección de enmienda de ADR; ningún símbolo, firma ni comportamiento se modifica. Los tests existentes deben seguir pasando sin cambios.

## Contrato

"cargo nextest run --profile audit -p vantadb --lib -E 'test(read_only)' pasa y la apertura read-only física queda documentada como upstream-blocked en ADR-0001 y en los doc-comments de `fjall_backend.rs`, con la evidencia de fjall 3.1.12 y el rechazo razonado del lector-por-copia."

## Spec (SDD)

> La tarea no agrega símbolos públicos (es documentación), pero sí tiene una decisión técnica abierta (A vs B) que se resuelve por evidencia.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo satisfacer "read-only físico de fjall" | A: documentar el límite upstream + evidencia + tests existentes (0 riesgo, 0 código nuevo; no entrega RO físico) / B: lector-por-copia (copia el directorio a temp y abre RW allí; sí lee "sin escribir el original", pero copia completa, semántica stale, posible copia rasgada) | A | ✅ decidido-por-evidencia: fjall 3.1.12 no expone apertura RO (0 hits de `read_only|ReadOnly` en su fuente; `locked_file.rs:37,58` abre read+write y `try_lock`; `db.rs:599` persiste el journal con `SyncAll`); no hay snapshot-to-disk API (`supports_checkpoint == false`, `fjall_backend.rs:25-27, 515`), así que la copia no puede ser consistente contra un writer vivo y su costo es unbounded (GB) → fuera del appetite de 1d. Ref: `docs/dev/architecture/adr/ADR-0001-unified-config-readonly.md` (enmienda 2026-12-20). |
| 2 | ¿Se toca código de `fjall_backend.rs`? | Sí (doc-comments) / No | Sí, doc-only | ✅ decidido: los doc-comments ya citan fjall#313; se agrega la resolución FIND-648 (upstream-blocked + B rechazado) al bloque de limitaciones. Sin cambios de lógica. |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:**
  1. **Nunca** abrir el directorio de una base viva sin el lock exclusivo de fjall: un segundo writer sobre el mismo directorio = corrupción del journal. El lector-por-copia, si alguna vez se hace, debe copiar bajo el lock/snapshot, jamás abrir el original sin lock.
  2. En `read_only` sobre Fjall: ninguna escritura de datos del engine, registry o key material; toda llamada mutante de `StorageBackend` (`put`, `delete`, `write_batch`, `flush`, `compact`) devuelve `Error::Validation { field: "read_only" }`.
  3. El allowlist de metadatos de fjall que puede mutar en el open RO sigue siendo exacto (`<n>.jnl`, `keyspaces/0/v<N>`) y cualquier path fuera de él es una violación real (falla el test).
  4. El open RO sobre un directorio bloqueado sigue dando `Error::DatabaseBusy`; sobre un FS no escribible, `Error::Io` accionable que apunta a RocksDB.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(read_only)'` → los 5 tests + el helper pasan; `cargo fmt --check` → OK; `cargo clippy -p vantadb --all-targets -- -D warnings` → OK; `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs && node scripts/docs/gen-index.mjs --check` → OK.
- **Deuda pendiente:** el read-only físico real sigue dependiendo de upstream fjall#313; si fjall lo entrega, el paso siguiente es reabrir FIND-648, hacer el open RO físico y reducir el allowlist a vacío. El lector-por-copia no se implementa (rechazado, no diferido).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-648: read-only físico en el backend Fjall |
| `lastAction` | Ver Steps ✅ |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-672 (siguiente fila de la wave 1) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda.

> No se agrega código ni deuda nueva: se documenta un límite upstream ya existente y se rechaza explícitamente la alternativa que sí sería deuda (lector-por-copia con copia rasgada y costo unbounded).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | ADR-0001 y `fjall_backend.rs` documentan el límite upstream con evidencia y el rechazo de B; `cargo nextest run --profile audit -p vantadb --lib -E 'test(read_only)'` verde; fmt/clippy verdes; docs gates verdes. |
| **Commit** | Commit atómico (3 archivos: ADR + fjall_backend.rs + task file), conventional commit `docs:`, `git-commit-isolated.ps1` con `-ExpectPresent`. |
| **Release** | N/A — cambio doc-only sin cambio de comportamiento; no hay `CHANGELOG` (no user-visible). Justificado en Notas. |

## Herramientas necesarias
- Terminal Rust (cargo nextest/clippy/fmt) — MCPs de Rust deshabilitados por default
- `node scripts/docs/*.mjs` (gates offline de documentación)

**Skills cargadas (SDP):** SDP v3 (`campaign_discover_skills_v2`, phase BUILD, keywords `read-only`,`fjall`,`lock`) → base: `documentation-skill` (obligatoria: se edita un ADR), `source-driven-development` (verificar la fuente real de fjall 3.1.12 en el registry), `test-driven-development` (los tests existentes son la evidencia; no hay lógica nueva), `incremental-implementation` (slices: task file → ADR → doc-comment → verify), `context-engineering` (jerarquía Rules→Plan→Source→Error).

## Investigation Notes
- fjall 3.1.12 en el registry local: `rg -n 'read_only|ReadOnly'` sobre `src/` → **0 matches**. `src/locked_file.rs:37,58`: `OpenOptions::new().read(true).write(true)` + `try_lock()` exclusivo. `src/db.rs:599`: `active_journal.get_writer()?.persist(PersistMode::SyncAll)` en el open. `src/db.rs:844-859`: `create_new` del lock, journal y version marker.
- RocksDB sí ofrece RO físico: `DB::open_cf_descriptors_read_only(&opts, path, cf_descriptors, false)` (`src/backends/rocksdb_backend.rs:222-223`).
- ADR-0001 ya tenía la enmienda 2026-11-09 (FIND-632) con la tabla de semántica por backend y la línea "Follow-up: physical read-only on Fjall is tracked as FIND-648 (v0.11.0), contingent on upstream fjall#313." Falta el registro de la resolución: A (upstream-blocked) y el rechazo razonado de B.
- `supports_checkpoint == false` para Fjall (`fjall_backend.rs:25-27, 515`): no hay snapshot-to-disk, condición necesaria para que una copia sea consistente. Sí hay `Database::snapshot()` in-memory (`fjall-3.1.12 src/db.rs:150`), pero exige el open RW con lock exclusivo y un volcado lógico O(size): no entrega RO físico.
- Upstream: https://github.com/fjall-rs/fjall/issues/313 (sin red en esta corrida; el estado se cita del ADR existente, no verificado en vivo).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — A vs B resuelto por evidencia |
| Pendientes de ejecución (downhill) | 5 steps |
| % completado | 0% |

## Fase 1 — Evidencia de Debugging (GATE — solo tipo Bug)

No aplica: no es un bug con causa raíz desconocida; la limitación es upstream y está documentada.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — evaluada: no hay input de usuario nuevo ni FFI; el único riesgo es abrir el directorio sin lock (doble escritor). Se documenta como invariante prohibido y el código existente ya toma el lock exclusivo en todo open. Sin cambio de código → sin hallazgos nuevos.
- [x] **PERFORMANCE** — evaluada: no toca hot paths ni cambia código ejecutable. El lector-por-copia se rechaza, entre otras razones, por costo (copia completa). No aplica bench.

## Steps

### Step 1: Crear el task file con DISCOVERY completo
- **Archivos:** `docs/dev/tasks/FIND-648.md`
- **Acción:** documentar premisa medida, blast radius, impacto Regla 0, decisión A vs B, invariantes y steps (este mismo archivo).
- **Verify:** el archivo existe y contiene `## Impacto mapeado (Regla 0)` poblado.
- **Estado:** ✅ COMPLETED

### Step 2: Enmendar ADR-0001 con la resolución FIND-648
- **Archivos:** `docs/dev/architecture/adr/ADR-0001-unified-config-readonly.md`
- **Acción:** agregar `## Amendment 2026-12-20 — FIND-648 resolved: physical read-only is upstream-blocked` con la evidencia re-medida (0 hits, locked_file, db.rs), el rechazo razonado del lector-por-copia (sin snapshot → copia rasgada; costo unbounded; semántica stale) y la lista de tests que pinnean el contrato. Actualizar la línea `Follow-up:` para que no quede stale.
- **Verify:** `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs` → OK.
- **Estado:** ✅ COMPLETED (check-docs ya no reporta este archivo; la enmienda quedó en `ADR-0001:127-175`)

### Step 3: Actualizar doc-comments de fjall_backend.rs
- **Archivos:** `src/backends/fjall_backend.rs`
- **Acción:** en `## Limitations vs RocksDB` del módulo y en el doc del struct, registrar que el RO físico está upstream-blocked (FIND-648) y que el lector-por-copia se rechazó (sin snapshot API, costo unbounded). Sin cambios de lógica.
- **Verify:** `cargo check -p vantadb` → OK.
- **Estado:** ✅ COMPLETED (doc-only: módulo `## Limitations vs RocksDB`, struct `read_only` y corrección `db.rs:597`→`:599`; `cargo clippy -p vantadb --all-targets -- -D warnings` verde)

### Step 4: Verificación mecánica
- **Archivos:** —
- **Acción:** re-medir la premisa (rg → 0), correr `cargo nextest run --profile audit -p vantadb --lib -E 'test(read_only)'`, `cargo fmt --check`, `cargo clippy -p vantadb --all-targets -- -D warnings`, y los gates de docs (`check-links`, `check-docs`, `gen-index --check`, `scripts/validate-docs-coverage.ps1`).
- **Verify:** todo verde.
- **Estado:** ✅ COMPLETED con residuos pre-existentes declarados:
  - `rg -n 'read_only|ReadOnly'` sobre `fjall-3.1.12/src` → **0 matches** (exit 1) — premisa sin cambio antes/después.
  - `cargo nextest run --profile audit -p vantadb --lib -E 'test(read_only)'` → **51/51 passed** (3010 skipped).
  - `cargo fmt --check` → OK · `cargo clippy -p vantadb --all-targets -- -D warnings` → OK.
  - `node scripts/docs/check-docs.mjs` → este archivo ya no figura; quedan `docs/dev/tasks/FIND-1064.md` y `docs/dev/tasks/FIND-672.md` (otros carriles) + 1 kindMismatch pre-existente.
  - `node scripts/docs/check-links.mjs` → 12 links rotos pre-existentes en archivos ajenos (PUBLISH.md, avance/*, reports/INDEX.md, research/find-647-mnemonic.md, reviews/README.md, BENCHMARKS.md); ninguno en los archivos de esta tarea.
  - `node scripts/docs/gen-index.mjs --check` → stale por el árbol compartido (incluye task files de otros carriles sin commitear y el move FIND-1109→complete/): los índices generados son archivos compartidos y los regenera el orquestador al cierre.
  - `pwsh scripts/validate-docs-coverage.ps1` → falla por gaps pre-existentes (`src/config.rs`, `src/error.rs`, drift del espejo de skills), ajenos a este cambio.

### Step 5: Review P2-01 (agente distinto) + commit local
- **Archivos:** los 3 del scope
- **Acción:** review por `vanta-review` (contexto distinto, no el implementador); registrar veredicto en `## Review`; commit local con `dev-tools/git-commit-isolated.ps1 -Message "docs: FIND-648 - ..." -Paths ... -ExpectPresent ...`. **Nunca push.**
- **Verify:** commit creado y contenido releído del HEAD.
- **Estado:** ✅ COMPLETED

## Dependencias
- FIND-1109 (wave 0) — no comparte fichero; misma lane Rust. Ya completada (`07c5caaa1`).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente, contexto distinto, sesión `ses_d6dd5cf2bffeDYOGBXT9A8ij5B`)
- **Premisa (H-07):** confirmada — el revisor re-ejecutó `rg -n 'read_only|ReadOnly'` sobre `fjall-3.1.12/src` → **0 matches (exit 1)**; spot-check `locked_file.rs:37,42,58,61` (read+write + try_lock), `db.rs:599` (persist SyncAll), `db.rs:585` (LockedFileGuard), `db.rs:844-859` (create_new), `rocksdb_backend.rs:222-223` (RO físico), `Cargo.lock:1700-1701` (fjall 3.1.12) y `:2782-2783` (lsm-tree 3.1.10). No es auto-reporte del implementador.
- **Enfoque:** correcto (A). B fue evaluada y no descartada a la ligera; el revisor aportó el matiz de `Database::snapshot()` in-memory (`fjall-3.1.12 src/db.rs:150`), incorporado al ADR: no evita el open RW con lock exclusivo ni el volcado lógico O(size), así que no entrega RO físico.
- **Cómo se probó:** suficiente — el revisor re-ejecutó `cargo nextest run --profile audit -p vantadb --lib -E 'test(read_only)'` → **51/51 passed** (3010 skipped) y verificó el diff doc-only por lectura.
- **Ronda 1:** ❌ cambios requeridos (3 citas de línea quedaron corridas por las líneas insertadas: `:19-21` → `:25-27, 515` en ADR y task file; `:506` → `:515`). Aplicados los 3 reemplazos + el matiz opcional.
- **Ronda 2:** ✅ approve — "Los tres cambios requeridos quedaron aplicados, la evidencia cita líneas verificadas y la premisa H-07 se sostiene contra la fuente real de fjall 3.1.12."
- **Veredicto:** ✅ approve

## Notas
- No se implementa lector-por-copia: la copia sin snapshot consistente puede rasgarse y su costo (GB) excede el appetite. La fila se cierra como upstream-blocked con evidencia. `ponytail:` la opción más lazy que satisface el contrato es documentar el límite ya medido y no escribir código nuevo.
- La fila del Backlog y el plan file son archivos compartidos: los actualiza el orquestador (no este carril).
- Sin red: upstream fjall#313 se cita del ADR previo; la evidencia propia es el código de fjall 3.1.12 del registry local.
