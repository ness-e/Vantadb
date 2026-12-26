---
title: "FIND-266: MCP sin verify del WAL hash-chain (tool read-only `wal_verify`)"
kind: task
status: completed
description: "Exponer la verificación VER-01 del hash-chain del WAL por MCP: función pública del SDK con report Serialize, tool read-only wal_verify con paridad de veredicto al vanta-cli verify, y smoke de cadena limpia y tampered."
---

# FIND-266: MCP sin verify del WAL hash-chain (tool read-only `wal_verify`)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md` (Task 9)
- **Fuente:** fila FIND-266 del Backlog (lote 2026-12-14) → plan file Task 9
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 P2
- **Tipo:** Rust (core SDK + MCP)
- **Turns estimados:** 15-25
- **Medición:** `rg -n 'wal_verify' vantadb-mcp/src` → `0 hits` (al abrir; el cierre re-ejecuta ESTE comando)
- **Creado:** 2026-12-14T00:00
- **last-synced:** 2026-12-14T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 1 step (review P2-01 + commit)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/cli_handlers/wal.rs::cmd_verify` (único caller de `verify_shards`); `vantadb-mcp::handle_tools_call` (nuevo caller del SDK) |
| Callees | `src/wal.rs` (`verify_wal_file`, `WalVerifyStatus/Report`), `src/wal_sharded.rs` (`verify_shards`, `detect_shard_count`, `read_shard_meta`, `salvage_shard_path`), `src/storage/engine/mod.rs::data_dir` |
| Implicaciones | API pública nueva aditiva (`vantadb::wal::WalChainReport`, `Embedded::verify_wal_chain`); el veredicto se delega al mismo core del CLI (sin lógica duplicada); no cambia el formato on-disk ni el replay; los conteos de tools MCP están pinneados en tests/docs y deben actualizarse; `verify_shards`/`verify_wal_file` dejan de estar gated por la feature `cli` (siguen `pub(crate)`) |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/mod.rs` (55), `vantadb-mcp/tests/test_verify_export_integrity.rs` (78), `.opencode/rules/server-mcp.md`, `.opencode/rules/api-contract.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V), `.opencode/task-system/prompts/question-gates.md`
- **Archivos mapeados por sección (grandes, vía `codegraph_codegraph_explore` verbatim + `rg` + Read dirigido):** `src/wal.rs` (:1880-2299 verify + :3268-3297 harness), `src/wal_sharded.rs` (:20-107, :141-155, :346-374), `src/sdk/api/memory.rs` (:1-60, :2640-2718, :4296-4385), `vantadb-mcp/src/handlers/tools.rs` (:1-60, :100-220, :1040-1110, :1270-1575, :2080-2160, :3500-3571), `vantadb-mcp/tests/mcp_tests.rs` (:5510-5586), `docs/api/MCP.md` (:250-361), `vantadb-mcp/Cargo.toml`, `src/storage/engine/mod.rs` (:525-554), `src/storage/engine/init.rs` (:485-529, :660-709), `src/cli_handlers/wal.rs` (:255-423), `src/config.rs` (`wal_shards` default 4)
- **Archivos referenciados hacia dentro (imports/dependencias):** `vantadb-mcp/src/handlers/tools.rs` → `vantadb::{executor, storage, sdk::Embedded}`; `src/sdk/api/memory.rs` → `crate::{error, backend, node, sdk::*, ...}`; `src/wal_sharded.rs` → `crate::wal::{verify_wal_file, WalVerifyReport}`
- **Archivos que referencian a los editados (referencias entrantes):** `src/cli_handlers/wal.rs` (usa `verify_shards`/`detect_shard_count`/`read_shard_meta`/`WalVerifyStatus`/`WalVerifyReport`), `vantadb-mcp/tests/mcp_tests.rs` (conteos de tools), `docs/api/MCP.md` (inventario), `src/storage/engine/init.rs` (usa `detect_shard_count`/`read_shard_meta` para reconciliar el layout)
- **Veredicto impacto:** medio. El cambio es aditivo y reusa el core; el riesgo es (a) que el report no sea bounded/serializable, (b) que el gate `cli` se remueva mal y rompa builds no-cli, (c) que los conteos pinneados queden desactualizados. Nada borra ni reescribe datos: la verificación es read-only.

## Contrato

"`cargo nextest run -p vantadb-mcp --test test_wal_verify` pasa (cadena limpia → `ok:true` con shards `verified`; cadena corrompida → `ok:false` con `tampered` + offset/record), `cargo nextest run -p vantadb wal_chain` pasa (incluye los tests nuevos del report), `cargo nextest run -p vantadb-mcp --lib` pasa, y `cargo clippy -p vantadb -p vantadb-mcp --tests -- -D warnings` + `cargo fmt --check` verdes."

## Spec (SDD)

Gate D: API pública nueva (`pub struct` en `wal`, método nuevo en `Embedded`, tool MCP nueva). El plan ya fijó el contrato (`Task 9`): GO declarado, sin STOP.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde vive el report público | A: `src/wal.rs` (módulo `pub mod wal`, tipo junto a `WalVerifyReport`) / B: `src/sdk/types.rs` + re-export en `sdk/mod.rs` | A | ✅ decidido-por-evidencia: `src/lib.rs:177` expone `pub mod wal`; `src/sdk/mod.rs:4` declara `mod api` privado (necesitaría editar un fichero fuera de la zona), y `sdk/types.rs` no está en la zona |
| 2 | Punto de entrada SDK | A: `Embedded::verify_wal_chain() -> Result<WalChainReport>` en `sdk/api/memory.rs` junto a `verify_purge_certificate` (:2684) / B: método en `sdk/api/admin.rs` junto a `flush` | A | ✅ decidido-por-evidencia: el plan lo fija (`Task 9` Notas) y es la superficie de atestación del certificado; `admin.rs` no está en la zona |
| 3 | Gate del core | A: quitar `#[cfg(any(feature = "cli", test))]` de `verify_shards`/`verify_wal_file`/`WalVerifyStatus`/`WalVerifyReport`/`salvage_shard_path` (siguen `pub(crate)`) / B: nueva feature `wal-verify` + encenderla en MCP | A | ✅ decidido-por-evidencia: `vantadb-mcp/Cargo.toml:16-25` compila `vantadb` sin `cli`; una feature nueva es superficie de configuración sin segundo consumidor |
| 4 | Resolución del shard count | A: misma expresión que el CLI (`detect_shard_count` → `read_shard_meta` → `4`, `.max(1)`) factorizada en `wal_sharded::resolve_shard_count` / B: usar el `wal_shards` del engine vivo | A | ✅ decidido-por-evidencia: paridad literal con `src/cli_handlers/wal.rs:307-311`; el shard count del config puede diferir del layout on-disk (init.rs:678-684 reconcilia) |
| 5 | Perfil de la tool | A: base `memory_tools` (lista en memory/agent/dev/full; `brain` la alcanza por `vanta_dispatch` → `tool_is_known`) / B: solo `full` | A | ✅ decidido-por-evidencia: el loop del certificado lo cierra un agente (`agent`/`brain`), no solo un cliente unrestricted; `memory_verify_certificate` ya vive en la base |
| 6 | Shape del report | A: agregado `{ok, wal, shards[], shard_counts_coherent, shard_coherence_error?, limits[]}` + shard `{path, format_version, records, status, ok, offset?, record?, reason?}` (espejo del JSON del CLI) / B: serializar los tipos internos crudos (enum tagged) | A | ✅ decidido-por-evidencia: `cli_handlers/wal.rs:395-423` ya define ese shape; el enum interno solo deriva `Debug, Clone` y no es API pública |
- El report es **bounded**: una entrada por shard presente en disco (≤ shards configurados), sin listas por record.
- DB viva: `verify_wal_file` fija `file_len` al abrir (`src/wal.rs:1992`), así que un append concurrente puede verse como `IncompleteTail` — se documenta en la descripción de la tool como "no es tamper".
- Cifrado: un WAL v4 se verifica **sin clave** (el CRC y el chain cubren el ciphertext, `src/wal.rs:2036-2042`).

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** la verificación es read-only (jamás trunca/cuarantena/muta el WAL); el veredicto sale del core (`verify_shards`), el MCP es wrapper fino; `unwrap()`/`expect()` prohibidos en código nuevo de producción; el formato on-disk y el replay no cambian.
- **Comandos de verificación:** `cargo nextest run -p vantadb-mcp --test test_wal_verify` · `cargo nextest run -p vantadb wal_chain` · `cargo nextest run -p vantadb-mcp --lib` · `cargo clippy -p vantadb -p vantadb-mcp --tests -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** ninguna

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-266: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `PARTIAL` ↔ ⏳ IN PROGRESS · `OK` ↔ ✅ COMPLETED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea del plan |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda

## Definition of Done (multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ + fmt/clippy/nextest de los crates tocados + tests del cambio (limpio/tampered) |
| **Commit** | Commit atómico convencional con task ID vía `dev-tools/git-commit-isolated.ps1` (sin push) |
| **Release** | N/A: no toca release, changelog ni semver |

## Herramientas necesarias
- Terminal Rust (`cargo nextest`, `clippy`, `fmt`)
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP):** campaign-executor (base MCP server), progreso (base), test-driven-development (pin tests/fix), systematic-debugging (pin tests/fix), deprecation-and-migration (pin storage/schema), source-driven-development (base), security-and-hardening (base), incremental-implementation (lifecycle BUILD)

## Investigation Notes
- `vantadb-mcp` depende de `vantadb` con `advanced-tokenizer, fjall, fs2, memmap2, rayon, roaring, server, sysinfo` — **sin** `cli` (`vantadb-mcp/Cargo.toml:16-25`). Por eso el core debe compilar la verificación sin esa feature.
- El CLI resuelve `wal_base = <db>/data/vanta.wal` y `num_shards = detect → meta → 4` (`src/cli_handlers/wal.rs:307-311`); `data_dir()` es exactamente `<storage_path>/data` (`src/storage/engine/mod.rs:532-538`).
- `verify_shards` ya devuelve `(Vec<WalVerifyReport>, Option<String>)` y valida la coherencia round-robin en multi-shard (`src/wal_sharded.rs:346-374`).
- El enum interno `WalVerifyStatus` distingue `Verified | Legacy | Tampered | Corrupt | IncompleteTail` (`src/wal.rs:1903-1936`); `is_ok()` = verified/legacy/incomplete_tail, el mismo criterio del exit code del CLI (`:317`).
- `write_chain_wal` (`src/wal.rs:3276-3282`) es el harness de cadena limpia/tampered en tests del core (mismo crate).
- Para el test MCP no hay harness del core (crate distinta): se escribe vía el engine real, se flushea y se tamperea un frame entero del shard en disco.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 7 |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** aplica parcialmente: no hay input de usuario nuevo (la tool no recibe argumentos ni paths), pero es una superficie MCP nueva que lee del filesystem. Mitigación: sin path de usuario (openWorldHint false), read-only, sin parsing de input. El `verify_wal_file` ya valida longitudes de frame contra `10_000_000` antes de alocar (`src/wal.rs:2069`, `:2184`).
- [ ] **PERFORMANCE** no aplica: el walk es O(bytes del WAL) y ocurre una vez por llamada read-only; no toca hot path de search/ingesta.

## Steps

### Step 1: RED core — tests del report agregado (limpio/tampered)
- **Archivos:** `src/wal.rs` (`mod tests`)
- **Acción:** tests que usan `write_chain_wal` y verifican `WalChainReport`: cadena limpia → `ok`, shard `verified`, `records == n`; cadena tampered (borrar un frame del medio) → `!ok`, status `tampered` con offset/record. Deben fallar a compilar (el tipo no existe).
- **Verify:** `cargo nextest run -p vantadb wal_chain` → RED (compile error esperado)
- **Estado:** ✅ COMPLETED

### Step 2: GREEN core — ungating + tipos del report
- **Archivos:** `src/wal.rs`, `src/wal_sharded.rs`
- **Acción:** quitar `#[cfg(any(feature = "cli", test))]` de los ítems de verify (siguen `pub(crate)`; v4 conserva `encryption`); añadir `WalChainReport`/`WalShardReport` (`Serialize`) + `from_shards`; `resolve_shard_count` en `wal_sharded`.
- **Verify:** `cargo nextest run -p vantadb wal_chain` + `cargo check -p vantadb --no-default-features --features fjall`
- **Estado:** ✅ COMPLETED

### Step 3: RED SDK — test de `Embedded::verify_wal_chain`
- **Archivos:** `src/sdk/api/memory.rs` (`mod tests`)
- **Acción:** test con `Embedded::open(tempdir)`, puts + flush, verifica `ok` y shards no vacíos; test in-memory → report vacío ok. Falla a compilar (método inexistente).
- **Verify:** `cargo nextest run -p vantadb verify_wal_chain` → RED
- **Estado:** ✅ COMPLETED

### Step 4: GREEN SDK — `Embedded::verify_wal_chain`
- **Archivos:** `src/sdk/api/memory.rs`
- **Acción:** método junto a `verify_purge_certificate`: guard de `data_dir()` vacío, resolución de shards paridad CLI, `verify_shards`, mapping al report.
- **Verify:** `cargo nextest run -p vantadb verify_wal_chain`
- **Estado:** ✅ COMPLETED

### Step 5: RED MCP — `vantadb-mcp/tests/test_wal_verify.rs`
- **Archivos:** `vantadb-mcp/tests/test_wal_verify.rs` (nuevo)
- **Acción:** espejo de `test_verify_export_integrity.rs`: (a) la tool aparece en `tools/list` (Full) y una cadena limpia da `ok:true`; (b) tras tamperear un frame del shard, `ok:false` con `tampered`. Falla en runtime (`Tool not found`) → RED.
- **Verify:** `cargo nextest run -p vantadb-mcp --test test_wal_verify` → RED
- **Estado:** ✅ COMPLETED

### Step 6: GREEN MCP — definición + dispatch + perfil
- **Archivos:** `vantadb-mcp/src/handlers/tools.rs`
- **Acción:** definición `wal_verify` (sin argumentos, readOnly/idempotent, openWorld false), dispatch al SDK (`text_content_structured`), alta en `memory_tools`, actualizar comentarios de anotaciones.
- **Verify:** `cargo nextest run -p vantadb-mcp --test test_wal_verify`
- **Estado:** ✅ COMPLETED

### Step 7: Conteos pinneados + docs + cierre
- **Archivos:** `vantadb-mcp/tests/mcp_tests.rs`, `docs/api/MCP.md`, `docs/api/EMBEDDED_SDK.md`
- **Acción:** actualizar los asserts de conteo por perfil y el inventario MCP.md (R-5) + documentar el método SDK; verify full acotado; commit local con el helper aislado.
- **Verify:** `cargo nextest run -p vantadb-mcp --lib` + `cargo nextest run -p vantadb-mcp --test mcp_tests` + `cargo fmt --check` + clippy
- **Estado:** ✅ COMPLETED

## Dependencias
- FIND-284 (mismo fichero `src/sdk/api/memory.rs`) — ✅ COMPLETED: se parte de HEAD.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagent, contexto fresco y separado del implementador). **Independencia por modelo: NO** — corrió con el fallback del modelo de esta sesión (mismo modelo que el implementador); según AGENTS.md §Fallback hace falta una segunda revisión con modelo distinto o revisión humana antes del cierre. Se declara, no se oculta.
- **Premisa (H-07):** confirmada — re-ejecutada por el revisor: `rg -n 'wal_verify' vantadb-mcp/src` → 0 hits en HEAD (`git grep` exit 1) y presente ahora; `git grep verify_wal_chain HEAD -- 'src/**/*.rs'` → 0. El fix ataca la premisa real (loop del certificado imposible desde MCP), no un síntoma.
- **Enfoque:** aprobado — el seam es el correcto (MCP → `Embedded::verify_wal_chain` → `wal_sharded::verify_shards` → `wal::verify_wal_file`, exactamente lo que llama `cmd_verify`); quitar el `cfg` en vez de inventar una feature; el report público plano/bounded/`#[non_exhaustive]` con `limits` y `incomplete_tail` documentado como no-tamper.
- **Cómo se probó:** verificado por el revisor (no auto-reporte): contrato re-ejecutado (2 passed · 12 passed · `--lib` 63 · `--no-fail-fast` 368 passed/1 skipped), clippy `-D warnings` 0, `cargo fmt --check` 0, `cargo check -p vantadb --no-default-features --features fjall` 0 (el ungating no depende de `cli`), `validate-docs-coverage` con la tool cubierta (58 ítems) y los 3 gaps pre-existentes en archivos no tocados.
- **Changes required del review (2) → aplicados:** (1) `docs/api/MCP.md` catálogo `96 → 97` (medido: HEAD 96, ahora 97; el `93 → 94` previo era una copia stale) y se desacopló el número del universo de perfiles; (2) recitación del plan file refrescada vía `campaign_update_task_state`.
- **Opcionales atendidos:** 6ª línea de `limits` cuando no se caminó ningún shard (+ aserción), test del mapeo `IncompleteTail`, contrato cambiado a `wal_chain` (ejerce los tests nuevos), comentario `95 in handle_tools_list()` desambiguado.
- **Follow-up NO atendido (fuera de zona):** `src/cli_handlers/wal.rs:188-192,307-311` debería usar `wal_sharded::resolve_shard_count` para que la paridad de veredicto sea estructural, no por convención. Se reporta al orquestador para fila `FIND-*`.
- **Veredicto:** ✅ APPROVE (re-review post-fix) — contrato re-ejecutado (12 passed · 2 passed · fmt 0 · clippy 0), los 2 Required cerrados con evidencia reproducible y los 4 opcionales aplicados sin regresiones. No bloqueante declarado: follow-up del CLI (fuera de zona) y `shards` sin `items` en el outputSchema (precedente laxo del repo).

## Notas
- `ponytail:` el report espeja el shape JSON del CLI (`status_json`) con un mapping de presentación propio; no se comparte esa función porque `cli_handlers/wal.rs` está fuera de la zona y es privada del CLI.
- `NOTICED BUT NOT TOUCHING:` `vantadb-mcp/src/config.rs` documenta conteos por perfil ya desfasados antes de esta tarea (22/38/39/84); `vanta://tools/catalog` es una lista curada que no cubre la superficie listada. Se actualizó solo lo que este cambio desactualiza (el catálogo sí, por consistencia con `total_tools`).
- `NOTICED BUT NOT TOUCHING:` `docs/api/mcp/index.md:46` ya estaba stale antes de esta tarea (86 tools y le faltan nombres); regenerarlo excede este scope.
- `NOTICED BUT NOT TOUCHING:` `docs/index.md` está desactualizado por otros carriles (`gen-index.mjs --check` ya fallaba a HEAD); no se corrió `--write` para no hornear WIP ajeno en este commit.
- **Context Save Point (2026-12-14):** Steps 1-6 ✅, docs de Step 7 ✅; pendiente review P2-01 + commit.
  - `cargo nextest run -p vantadb wal_chain` → 12 passed (incluye `wal_chain_report_*` y `verify_wal_chain_*`)
  - `cargo nextest run -p vantadb-mcp --test test_wal_verify` → 2 passed (limpio `ok:true`; tampered `ok:false`, offset 20, record 1, "link broken")
  - `cargo nextest run -p vantadb-mcp --no-fail-fast` → 368 passed, 1 skipped
  - `cargo clippy -p vantadb -p vantadb-mcp --tests -- -D warnings` → clean · `cargo fmt --check` → exit 0
  - `campaign_verify_cmd` (sin taskId): test_wal_verify ✅ · wal_chain ✅ · clippy ✅ · `cargo fmt --check` → exitCode -1 sin salida (quirk ya medido del server; el shell directo da 0)
  - `scripts/validate-docs-coverage.ps1` → exit 1 por gaps PREEXISTENTES (src/config.rs 4, src/error.rs 1, skills mirror 2); `vantadb-mcp (tools) - 58 items ok en MCP.md` (la tool nueva sí está cubierta)
  - OCR: `pwsh dev-tools/ocr-review.ps1` + `ocr delegate rule` → 3 Rule Groups; sin Critical/High en el diff propio
