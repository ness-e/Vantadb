---
title: "FIND-593: cifrado P3 (quick wins) - persist-before-install, doc, allow por función, AEAD en CLI"
kind: task
status: completed
description: "593A: begin_epoch persiste el epoch antes de instalar el NonceAllocator (test de failpoint RED->GREEN); #![allow] de módulo -> #[allow(clippy::expect_used)] por función; doc de image_identifier honesto; WAL verify declara que el AEAD no se verificó y agrega limits al JSON. 593B (Gate D) y 593C (EncryptionContext) quedan fuera."
tags: [crypto, registry, durability, cli]
---

# FIND-593: cifrado P3 (quick wins) — persist-before-install, doc, allow por función, AEAD en CLI

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 28, wave 7)
- **Fuente:** fila `FIND-593` del Backlog + plan Task 28
- **Esfuerzo:** 🟠 3d (appetite del plan; real 🟡 horas)
- **Prioridad:** 🟡 Media
- **Tipo:** Rust
- **Turns estimados:** 8
- **Medición:** `rg -n 'persist\(\)' src/crypto/registry.rs` → 3 sitios de código (`:467`, `:624`, `:667`) · `rg -n '\.begin_epoch\(' src | rg -v registry.rs` → 8 sitios de producción · `rg -n 'impl Drop for' src/crypto/registry.rs` → 2 (solo los `FailpointCleanup` de tests; la purga RAII de la tabla global es `impl Drop for ProcessCryptoGuard`, `src/crypto.rs:480`)
- **Creado:** 2026-12-18T00:47
- **last-synced:** 2026-12-18T02:40
- **Estado:** ✅ COMPLETED
- **Context Save Point (2026-12-18T02:40):** commit local de este changeset; hash en el RESULTADO.
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

### Context Save Point (2026-12-18T02:40)

- Steps 1-6 ✅: test RED→GREEN de #1, allows por función, doc, AEAD/limits del CLI, verify final (fmt OK · clippy 0 · nextest lib 110/110 · wal_chain_verify 6/6) y review P2-01 ✅ approve.
- `campaign_update_task_state(in-progress)` **rechazado por el server**: límite WIP=3 con el contador inflado por task files archivados (bug conocido; el orquestador asignó la tarea). No es un fallo de la tarea.
- Pendiente fuera de la zona del carril: fila del Backlog / avance / plan file (archivos compartidos; los reconcilia el orquestador).

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `storage/engine/init.rs` (`DbEncryption`), `backends/kv_crypto.rs`, `storage/vfile_crypto.rs`, `wal.rs`, `index/serialize/crypto.rs`, `cli_handlers/encryption.rs`, `sdk/serialization/impl_index.rs`; `cmd_verify`: `bin/vanta-cli.rs:381`, `tests/wal_chain_verify.rs:71` |
| Callees | `crypto.rs` (`Cipher`, `Zeroizing`), `utils::fs::sync_parent_dir`, `rand`, `crc32c`, `fail` (failpoints) |
| Implicaciones | Firma de `begin_epoch` sin cambio; ante fallo de persist ya no se instala allocator (queda el previo). `verify --json` agrega `limits` (aditivo) y la salida humana una línea AEAD. Sin migración de datos ni re-indexación. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/crypto/registry.rs` (1603 L), `src/crypto.rs` (1962 L), `src/index/serialize/crypto.rs` (461 L), `src/cli_handlers/wal.rs` (417 L)
- **Archivos referenciados hacia dentro (imports/dependencias):** `crypto/registry.rs` → `crypto::{Cipher, CryptoError, Zeroizing}`, `utils::fs::sync_parent_dir`, `parking_lot::Mutex`, `rand::RngCore`; `index/serialize/crypto.rs` → `crypto::registry::{AadBuilder, Artifact, KeyRegistry, NonceAllocator}`, `crypto::{Cipher, CryptoError, Nonce}`; `cli_handlers/wal.rs` → `wal::{WalVerifyReport, WalVerifyStatus}`
- **Archivos que referencian a los editados (entrantes):** `backends/kv_crypto.rs:33`, `storage/vfile_crypto.rs:33`, `wal.rs:441`, `index/serialize/crypto.rs:40`, `storage/engine/init.rs` (16 refs), `cli_handlers/encryption.rs:163,190`, `sdk/serialization/impl_index.rs:894`, `storage/engine/tests/encryption.rs` (5), `index/serialize/file.rs:197,411`, `tests/wal_chain_verify.rs`
- **Veredicto impacto:** medio — cambio de orden dentro de `begin_epoch` (cold path de apertura/roll de epoch) con 50 callers transitivos (`trace_path` inbound, depth 2) que ya propagan `Result`; doc/texto de CLI sin cambio de contrato.

## Contrato

`cargo nextest run --profile audit -p vantadb --lib --features encryption,failpoints -E 'test(crypto) or test(registry)'` pasa (incluye `begin_epoch_persist_failure_leaves_the_durable_allocator_installed`, que falla sin el fix), `cargo clippy -p vantadb --features encryption,failpoints --all-targets -- -D warnings` sin warnings (sin el `#![allow]` de módulo), `cargo fmt --check` limpio y `cargo nextest run --profile audit -p vantadb --test wal_chain_verify --features encryption,failpoints` pasa.

## Spec (SDD)

> Phase 1b: **NO feature-add** — no agrega `pub fn`/endpoint/tool/binding; el campo `limits` del JSON es aditivo sobre una salida existente.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Orden en `begin_epoch` | A) persist → install (fallo: allocator previo intacto) / B) install → remove en `Err` | A | ✅ decidido-por-evidencia (ADR-0057 D3/R-8: registry durable antes del primer cifrado; un epoch in-memory fallido nunca emite nonce porque no hay allocator) |
| 2 | Texto CLI `verify` | A) línea AEAD explícita + `limits` en JSON reusando `WalChainReport` / B) duplicar los strings de límites | A | ✅ decidido-por-evidencia (`wal.rs:2129` es la única fuente de límites) |
| 3 | `allow` de clippy | A) `#[allow(clippy::expect_used)]` por función / B) mantener `#![allow]` de módulo | A | ✅ decidido-por-evidencia (solo 5 `expect` no-test en 3 funciones; tests cubiertos por `cfg_attr(test)`) |
| 4 | Doc de `image_identifier` | A) reescribir honesto (ruta idéntica en toda base; la protección real es el DEK por base) / B) borrar la frase | A | ✅ decidido-por-evidencia (Backlog, hallazgo #5) |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** (1) el epoch es durable ANTES del primer cifrado bajo él (ADR-0057 D3/R-8) — nunca se emite un nonce de un epoch no persistido; (2) un fallo de persist DESPUÉS del rename conserva el estado in-memory nuevo (FIND-636), no se revierte a ciegas; (3) `open_existing` nunca persiste (ADR-0001, test `registry.rs:1194`); (4) el JSON de `verify` conserva todos sus campos (solo agrega `limits`).
- **Comandos de verificación:** los del Contrato.
- **Deuda pendiente:** #2 (`EncryptionContext`) → 593C; #3/#6/#8 → Gate D (593B) según Notas del plan. Sin tocar acá.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente |
|------------------------|----------|
| `activeGoal` | FIND-593: cifrado P3 quick wins (593A) |
| `lastAction` | Steps 1-6 completos; review P2-01 ✅ approve; commit local |
| `result` | OK |
| `nextAction` | ninguno — handoff: el orquestador reconcilia Backlog/plan (fuera de la zona del carril) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-647 (wave 8) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Negativo (se reduce) — `#![allow]` de módulo → 3 allows acotados; doc oversell corregido; orden persist/install endurecido con test de failpoint. Sin deuda nueva.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ + fmt/clippy/nextest ✅ + test nuevo ✅ |
| **Commit** | Commit atómico convencional (`fix(FIND-593): …`) por `dev-tools/git-commit-isolated.ps1` (índice privado + `-ExpectPresent`) |
| **Release** | N/A — el campo JSON es aditivo y no hay cambio user-visible de release; justificado en Notas |

## Herramientas necesarias

- Terminal Rust (`cargo check/clippy/nextest` con `--features encryption,failpoints`)
- `codegraph_codegraph_explore` (blast radius), `codebase-memory-mcp` (`trace_path`, coverage)
- **Skills cargadas (SDP):** campaign-executor, progreso, ponytail, deprecation-and-migration (pinned), source-driven-development, doubt-driven-development, incremental-implementation, test-driven-development; + `security-and-hardening` (fase SECURITY obligatoria del pipeline)

## Investigation Notes

- **Notion:** no se fetchea (pipeline 0c-context: el orquestador pega el extracto; no vino).
- **Paso 0 (orquestador, 2026-12-17):** 8 hallazgos con veredicto por código real: #1 VIVO, #2 PARCIAL, #3 VERIFICADO (variant solo en tests), #4 PARCIAL, #5 VIVO, #6 PARCIAL (deprecada, sigue `pub`), #7 VERIFICADO, #8 VERIFICADO en coste (4 artifacts fsync) y REFUTADA la mitad read-only.
- **Subdivisión:** 593A = esta tarea (quick wins); 593B = Gate D (#3/#6/#8); 593C = FIND propia (#2 `EncryptionContext`).
- **Sin web research:** no hay APIs externas involucradas (`INTERNET: no aplica`).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 6 |
| % completado | 0 % |

## Fase 1 — Evidencia de Debugging (#1)

- **Repro:** `cargo nextest run --profile audit -p vantadb --lib --features encryption,failpoints -E 'test(begin_epoch_persist_failure)'` → RED contra el código actual.
- **Hipótesis:** `begin_epoch` instala el `NonceAllocator` (`registry.rs:664-665`) antes de `persist()` (`:667`); si el persist falla, el allocator de un epoch no durable puede emitir nonces.
- **1 variable controlada:** el orden de `persist()` y `allocators.insert`.
- **Test RED:** `begin_epoch_persist_failure_leaves_the_durable_allocator_installed`.

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — toca persistencia de material de clave; sin dependencias nuevas, sin FFI, sin input de usuario nuevo. El cambio solo endurece el orden (nunca emitir nonce de un epoch no durable) y el texto del CLI deja de sobrevender el AEAD. Checklist de `security-and-hardening` aplicada al diff.
- [ ] **PERFORMANCE** — no aplica: no toca hot paths (`begin_epoch` = apertura/roll de epoch; CLI = one-shot). Justificado.

## Steps

### Step 1: RED del #1
- **Archivos:** `src/crypto/registry.rs` (solo `mod tests`)
- **Acción:** agregar `begin_epoch_persist_failure_leaves_the_durable_allocator_installed` con el failpoint `registry_persist_before_rename`; correrlo y confirmar que FALLA (allocator del epoch fallido instalado).
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib --features encryption,failpoints -E 'test(begin_epoch_persist_failure)'` → FAIL esperado
- **Estado:** ✅ COMPLETED — RED verificado contra el código previo: `…begin_epoch_persist_failure_leaves_the_durable_allocator_installed ... FAILED` con panic en «a failed persist must not install the allocator».

### Step 2: GREEN del #1
- **Archivos:** `src/crypto/registry.rs` (`begin_epoch`)
- **Acción:** mover `persist()?` antes de `allocators.insert`; comentario con el invariante.
- **Verify:** mismo comando → PASS; + `-E 'test(rotate_persist_failure)'`
- **Estado:** ✅ COMPLETED — 3/3 tests pasan (el nuevo + `rotate_persist_failure_after_rename_keeps_new_state` + `rotate_persist_failure_before_rename_rolls_back_state`).

### Step 3: #7 allow por función
- **Archivos:** `src/crypto.rs`
- **Acción:** borrar `#![allow]` de módulo + su comentario; `#[allow(clippy::expect_used)]` en `encrypt`, `cipher_from_raw`, `derive_from_password`.
- **Verify:** `cargo clippy -p vantadb --features encryption,failpoints --all-targets -- -D warnings`
- **Estado:** ✅ COMPLETED — `Finished dev profile … in 8m 51s`, 0 warnings (re-corrido tras el refactor del test: 5m 18s, 0 warnings).

### Step 4: #5 doc
- **Archivos:** `src/index/serialize/crypto.rs` (module doc y doc de `image_identifier`)
- **Acción:** reescribir el claim "ruta atada" con el límite real y la protección real (DEK por base vía `db_salt`).
- **Verify:** `cargo doc -p vantadb --no-deps --features encryption` sin warnings
- **Estado:** ✅ COMPLETED (código) — no se corrió `cargo doc`: cambio de prosa sin links intra-doc nuevos (justificado).

### Step 5: #4 CLI AEAD + limits
- **Archivos:** `src/cli_handlers/wal.rs`
- **Acción:** header `hash-chain`, línea AEAD explícita en salida humana, `limits` en el JSON (vía `WalChainReport::from_shards`), doc de `cmd_verify`.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test wal_chain_verify --features encryption,failpoints` + `cargo check -p vantadb --features encryption,failpoints`
- **Estado:** ✅ COMPLETED — `wal_chain_verify`: 6/6 passed (1 skipped: demo producer); el build de check/test es el mismo artefacto verificado por nextest y clippy.

### Step 6: Cierre
- **Archivos:** task file
- **Acción:** verify full (fmt, clippy, nextest focalizado), re-medición H-02, OCR review, review P2-01 por agente distinto, commit aislado, `skill progreso`.
- **Verify:** Contrato completo
- **Estado:** ✅ COMPLETED — verify final verde; review ✅ approve; commit local por `git-commit-isolated.ps1`. `skill progreso`: Backlog/avance son archivos compartidos fuera de la zona del carril → los reconcilia el orquestador.

## Dependencias
- Ninguna tarea previa requerida: wave 7, carril único sobre la zona.
- Aguas abajo: FIND-647 (wave 8) espera esta tarea por `src/crypto.rs`.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente, contexto distinto al implementador)
- **Premisa (H-07):** **confirmada** — re-ejecutada por el revisor: `rg -n 'persist\(\)' src/crypto/registry.rs` → `467`, `624`, `670` · `rg -n '\.begin_epoch\(' src | rg -v registry.rs` → 8 sitios de producción (`kv_crypto:101,268`, `serialize/crypto:145,315`, `vfile_crypto:107,296`, `wal:540,639`) · `rg -n 'impl Drop for' src/crypto/registry.rs` → `1520`, `1574` (solo `FailpointCleanup` de tests; la purga RAII global es `impl Drop for ProcessCryptoGuard`, `src/crypto.rs`).
- **Enfoque:** correcto. La opción "install → remove en `Err`" se descartó con razón: un fallo post-rename deja el estado in-memory coherente con disco (FIND-636) y la remoción podría borrar el allocator previo que debe sobrevivir. El rollback completo estilo `rotate()` quedó como opcional no bloqueante (documentado en el comentario de `begin_epoch`).
- **Cómo se probó:** el revisor re-ejecutó el Contrato completo — `cargo fmt --check` exit 0 · `cargo clippy -p vantadb --features encryption,failpoints --all-targets -- -D warnings` exit 0 · nextest lib `110 tests run: 110 passed` · `wal_chain_verify` `6 tests run: 6 passed, 1 skipped` · test nuevo individual PASS. RED del test confirmado por el orden pre-fix visible en las líneas removidas del diff.
- **Checklist anti-hábitos tóxicos:** ✅ los 11 ítems (sin salidas inventadas, sin done sin verificar, sin fallos ignorados, SDP cubierto).
- **Veredicto:** ✅ approve — 0 Critical, 0 Required Changes; 3 opcionales + 2 nits (disposición en Notas).

## Notas

- **Gate P/D:** no disparado (fix acotado, sin símbolos públicos nuevos, contrato dado por el plan).
- **Gate V:** no disparado (sin fallas de verify).
- **Gate C:** al cerrar se documentan los colaterales ya triageados (593B/593C) — no se crean filas nuevas en esta tarea.
- **Decisiones diferidas (no tocar acá):** #3 `EncryptionUnsupported` sin construir; #6 `EncryptionStream` deprecada pero `pub`; #8 bench W7; #2 `EncryptionContext` tipado.
- `ponytail:` la línea AEAD del CLI reusa `WalChainReport::from_shards` (clonando reports/incoherence) en vez de exponer `declared_verify_limits` desde `wal.rs` (fuera de zona) o duplicar los strings.
- **Opcionales del review (disposición):** (1) comentario de `begin_epoch` aclarado (divergencia pre-rename reconocida; sin rollback porque `persist` no expone el commit point); (3) línea AEAD acotada a `chain: … (legacy: CRC only)`; (2) clon de `reports`/`incoherence` aceptado (one-shot, ya marcado `ponytail:`). Nit del guard RAII: aceptado (nextest = proceso por test; el inline evita un tercer `FailpointCleanup`).
- **NOTICED BUT NOT TOUCHING (fuera de zona):** `src/cli.rs:216` y `src/sdk/api/memory.rs:2814` siguen diciendo "tamper-evident" en su doc → candidato a FIND de follow-up.
- **OCR delegation (advisory):** rule group `system / **/*.rs` (+ el de `src/index/**`) aplicado al diff; sin hallazgos Critical/High/Medium. Sin `unsafe`, sin deps nuevas, sin secretos.
- **`validate-docs-coverage.ps1`:** ❌ por gaps PRE-EXISTENTES fuera de esta zona (`src/config.rs`, `src/error.rs`, drift del espejo de skills) — no introducidos por este cambio.
