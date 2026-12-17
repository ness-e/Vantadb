---
title: "FIND-685: CAS en memoria (expected_version) en put/batch/MCP/HTTP"
kind: task
status: completed
id: FIND-685
description: "MemoryInput no tiene version esperada: put/put_batch/MCP/HTTP pisan sin deteccion de conflicto. Se agrega expected_version: Option<u64> (Some(0) = debe no existir), comparado dentro del purge_lock.write() ya tomado contra existing.version (put) y prev_version (Stage A del batch), con Error::ExecutionConflict (409 HTTP, envelope MCP) y batch all-or-nothing."
---

# FIND-685: CAS en memoria (`expected_version`)

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md` (Task 19, wave 5)
- **Fuente:** plan file Task 19 (FIND-685) ← Backlog `FIND-685`
- **Depende de:** FIND-308 (COMPLETED) — mismo `src/sdk/api/memory.rs` / `vantadb-mcp/src/handlers/tools.rs` (wave 3)
- **Esfuerzo:** ~2-3d (appetite 3d)
- **Prioridad:** Media (P2)
- **Tipo:** Rust core SDK + MCP + HTTP (breaking aditivo en struct literal: `feat!`)
- **Turns estimados:** 10
- **Medición:**
  - Pre-fix: `rg -n "expected_version" src/sdk/types/record.rs src/sdk/api/memory.rs vantadb-mcp/src/handlers/tools.rs` → 0 matches en los 4 archivos de la zona (solo en `README`/skills usan el patrón; `src/skills.rs` tiene 10 matches).
  - Pre-fix: `MemoryInput` (record.rs:201-251) sin campo; `insert_one_internal` (memory.rs:1603-1637) resuelve `existing` y calcula `version = existing.version + 1` sin comparar; `put_batch_inner` Stage A (memory.rs:2141-2167) resuelve `prev_version` y calcula `version` sin comparar; `memory_put` MCP (tools.rs:1968-1983) y `parse_memory_input` (tools.rs:4487-4502) no leen `expected_version`.
  - Pre-fix: `ExecutionConflict` ya existe (`src/error.rs:265`) y `errors::status` ya lo mapea a 409 (`src/server/errors.rs:50`); `run_db_op` (`src/server/handlers.rs:188-202`) enruta por `errors::response`.
- **Creado:** 2026-12-16
- **last-synced:** 2026-12-16
- **Estado:** ✅ COMPLETED (implementado + verificado 2026-12-16)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución restantes

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `Embedded::put` / `put_certified` / `put_shared` (vía `put_one_with_frame`), `Embedded::put_batch` / `put_batch_certified` (vía `put_batch_inner`), handler MCP `memory_put` / `memory_put_batch` (`vantadb-mcp/src/handlers/tools.rs`), HTTP `POST /api/v2/records` y `/records/batch` (`src/server/handlers.rs`), SDKs Python/WASM/TS que serializan `MemoryInput` (serde default: campo opcional compatible) |
| Callees | `resolve_existing_for_write_locked`, `purge_lock.write()`, `validate_*`, `admit_write` / `admit_write_batch`, `materialize_confidence`, `commit_record` (put) / `batch_insert_with_opts` (batch), `Error::ExecutionConflict` (`error.rs:265`), `errors::status` (409), `McpError::from_domain` |
| Implicaciones | Campo `pub` nuevo en struct no `#[non_exhaustive]`: rompe struct literals exhaustivos externos → `feat!` + golden `tests/api/public-api.txt`. `put_one_with_frame` desactiva dedup cuando `expected_version.is_some()` para que el short-circuit `reinforce` no saltee el CAS. `purge_lock` es por proceso (igual que `SkillStore`). Batch Stage A falla antes de Stage B: cero escrituras. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos o slices relevantes):**
  - `src/sdk/types/record.rs:199-330` (`MemoryInput`, `DedupPolicy`, `MemoryInput::new` exhaustivo)
  - `src/sdk/api/memory.rs:1400-1793` (`put_one_with_frame`, `insert_one_internal`), `:1794-1960` (`put`, `put_with_frame`, `put_certified`), `:1990-2411` (`put_batch_certified`, `put_batch_inner`), `:4414-4525` (`mod tests`)
  - `src/server/handlers.rs:188-270` (`run_db_op`, `records_put`, `records_put_batch`), `:1733-1833` (precedente skills CAS), `:1892-1991` (`mod tests`)
  - `src/server/errors.rs:34-166` (`status`, `query_error_response`, `response`)
  - `src/error.rs:265` (`ExecutionConflict`), `:445-480` (`code`)
  - `src/sdk/api/sharing.rs:430-465` (`put_shared` → `self.put`)
  - `vantadb-mcp/src/handlers/tools.rs:89-160` (schemas `memory_put`/`memory_put_batch`), `:1890-2024` (`memory_put`), `:2026-2108` (`memory_put_batch`), `:4375-4503` (`parse_dedup_policy`, `parse_memory_input`), `:4590-4635` (`parse_optional_u64`), `:5614+` (`mod tests`)
  - `vantadb-mcp/src/error.rs:1-170` (`From<Error>`, `from_domain`)
  - `docs/api/ERROR_HANDLING.md:114,327,407`, `docs/api/MCP.md:209-211`, `docs/api/EMBEDDED_SDK.md:650-652`, `docs/api/openapi.yaml:2050-2136` (`RecordInput`), `docs/api/HTTP_API.md:304-353`
  - `tests/api/public-api.txt:7185-7205` (golden de `MemoryInput`), `tests/api/openapi_yaml_parity.rs:482-505`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `src/sdk/types/record.rs` es reexportado por `vantadb::sdk` / `vantadb::MemoryInput`; `memory.rs` usa `crate::error::Error`, `purge_lock`, `DedupPolicy`, `resolve_existing_for_write_locked`; `tools.rs` usa `vantadb::sdk::MemoryInput` y `error_content_vanta` → `McpError::from(e)`; `handlers.rs` usa `run_db_op` → `errors::response`.
- **Archivos que referencian a los editados (referencias entrantes):** 230 literales `MemoryInput { ... }` en workspace — todos usan struct-update (`..Default::default()`, `..MemoryInput::new(..)` o `..fn(..)`) salvo `MemoryInput::new` en `record.rs` (en zona); verificado por escaneo balanceado (0 literales exhaustivos fuera de zona). El golden público lista campos de `MemoryInput` (se actualiza). `openapi_yaml_parity` solo compara `RecordInput.required` (campo nuevo es opcional → no rompe).
- **Veredicto impacto:** medio — nueva superficie pública (campo opcional) y cambio de semántica solo cuando el cliente lo pasa explícitamente (`None` = comportamiento actual idéntico). Riesgo principal: dedup short-circuit saltando el CAS (mitigado desactivando dedup con `Some`) y race multi-hilo (mitigado por `purge_lock.write()` ya tomado + test de 2 hilos).

## Contrato

"Todo `put`/`put_batch` (Rust SDK), `memory_put`/`memory_put_batch` (MCP) y `POST /api/v2/records` con `expected_version: Some(e)`:
(1) si el registro no existe, solo `e == 0` es válido (crea v1);
(2) si existe con versión `v`, solo `e == v` es válido (escribe v+1);
(3) si no coincide, devuelve `Error::ExecutionConflict { resource: "ns/key", detail }` sin modificar nada (HTTP 409 con envelope `{success:false,error,code}`; MCP envelope JSON-RPC con `data.code` y mensaje `Execution conflict ...`);
(4) en batch, cualquier conflicto de Stage A aborta el lote completo (cero registros escritos, incluyendo claves nuevas previas del lote y duplicados intra-lote);
(5) con `expected_version: None` el comportamiento existente no cambia (dedup intacto)."

## Spec (SDD)

| # | Decisión | Opciones | Default recomendado | Resuelto |
|---|----------|----------|--------------------|----------|
| 1 | Semántica de `expected_version` | A: `Some(0)` = debe no existir / B: 0 es versión inválida | A | decidido-por-plan: `Some(0)` = must not exist (el plan lo fija) |
| 2 | Dónde se compara (put) | A: dentro de `insert_one_internal` bajo `purge_lock.write()` (memory.rs:1603) / B: en el binding | A | decidido-por-plan: el lock ya tomado serializa read-modify-write (2 hilos) |
| 3 | Dedup con CAS | A: saltar dedup (forzar `Off`) / B: chequear CAS tras dedup | A | decidido-por-plan (pre-mortem): el short-circuit `reinforce` no bumpea versión y nunca conflictaría |
| 4 | Batch | A: Stage A chequea `prev_version` (seen ∪ store) → all-or-nothing / B: solo en commit | A | decidido-por-plan: falla antes de Stage B, cero escrituras |
| 5 | Error | A: reusar `Error::ExecutionConflict` / B: variante nueva | A | decidido-por-plan: ya mapea a 409 (`server/errors.rs:50`) y a envelope MCP (`from_domain`) |
| 6 | MCP | `expected_version` en schema de ambas tools + parse en `memory_put` y `parse_memory_input` | — | `parse_expected_version` (no reusar `parse_optional_u64` cuyo mensaje habla de unix ms) |

## Invariantes de dominio (handoff - MUST)

- **Invariantes a preservar:**
  - `expected_version: None` ⇒ comportamiento idéntico al actual (dedup, versionado, cuotas, auditoría).
  - La comparación ocurre dentro del mismo `purge_lock.write()` que resuelve `existing`: dos hilos con el mismo `expected_version` ⇒ exactamente uno `Ok` y uno `Err(ExecutionConflict)`.
  - Un conflicto CAS no escribe WAL/KV/índices ni consume versión (el registro queda intacto).
  - Batch: conflicto en cualquier elemento ⇒ cero registros escritos (ni los anteriores del lote, ni la clave nueva).
  - `Some(0)` con registro existente ⇒ conflicto; `Some(v)` con registro ausente ⇒ conflicto.
  - MCP: `expected_version` malformado (float/negativo/string) ⇒ `invalid_params` (-32602), consistente con `parse_optional_u64`.
- **Comandos de verificación:**
  - `cargo nextest run --profile audit -p vantadb -E 'test(memory)'`
  - `cargo nextest run -p vantadb-mcp`
  - `cargo test --test openapi_yaml_parity`
  - `cargo nextest run -p vantadb --test public_api --run-ignored ignored-only` (golden)
  - `cargo semver-checks check-release` (campo `pub` nuevo)
  - `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`
- **Deuda pendiente:** ninguna en la zona; `docs/api/MCP.md` / `openapi.yaml` / `EMBEDDED_SDK.md` fuera de zona (declarado en Notas).

## Recitation

| Campo recitation (MCP) | 📌 fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-685: CAS en memoria (expected_version)` |
| `lastAction` | Steps 1-5 (código + tests + verify) |
| `result` | `OK` ⇔ ✅ COMPLETED |
| `nextAction` | revisión `vanta-review` + commit local |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | FIND-320 (wave 5, siguiente del plan) |

## Deuda técnica (Regla 6 - MUST)

**Saldo neto de deuda por PR:** Sin deuda nueva de producción. `ponytail:` técnico declarado: `purge_lock` es por proceso (no cubre escritores multi-proceso; mismo techo que `SkillStore`). El campo `expected_version` es `#[serde(default)]` y no rompe deserialización de clientes existentes.

## Definition of Done (contrato multi-nivel - P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Tests inline en `memory.rs` (conflicto put, race 2 hilos, batch all-or-nothing), test HTTP 409 en `handlers.rs`, parseo MCP en `tools.rs`; `nextest -p vantadb` y `-p vantadb-mcp` verdes; golden actualizado; clippy/fmt verdes |
| **Commit** | 1 commit atómico local vía `dev-tools/git-commit-isolated.ps1`, mensaje convencional `feat!:` (campo `pub` nuevo) |
| **Release** | N/A (sin push/tag; `vanta-lead` decide versionado). Bump semver esperado: minor/major por `feat!` |

## Herramientas necesarias

- Rust stable del workspace (`cargo`, `cargo nextest`, `cargo clippy`, `cargo fmt`)
- `dev-tools/git-commit-isolated.ps1` (commit local aislado)
- Revisor: `vanta-review` (contexto fresco; declarar si el modelo es el mismo por fallback)

**Skills cargadas (SDP):** `incremental-implementation`, `test-driven-development`, `context-engineering` (cargadas con `skill`). `campaign_discover_skills_v2` (phase=BUILD, contractKeywords CAS/expected_version/optimistic concurrency/memory_put/MCP) devolvió además: `source-driven-development`, `doubt-driven-development`, `api-and-interface-design`, `documentation-and-adrs`, `security-and-hardening`, `spec-driven-development` (3/8 cargadas — las demás no aplican en este slice).

## Investigation Notes

- `MemoryInput` es `#[derive(Default)]` y todos los literales del workspace usan struct-update salvo `MemoryInput::new` en `record.rs:278` (dentro de zona). El escaneo balanceado de 230 literales encontró 0 exhaustivos fuera de zona (3 falsos positivos por `{corrupt` en strings).
- `errors::status` ya mapea `Error::ExecutionConflict` → `StatusCode::CONFLICT` (409) (`src/server/errors.rs:50`). `run_db_op` usa `errors::response`, por lo que HTTP 409 no requiere tocar `errors.rs` (fuera de zona).
- `McpError::from_domain` mapea `VANTADB_VALIDATION_ERROR` (código de `ExecutionConflict`) a JSON-RPC `-32009` con `data.code`; el mensaje incluye `Execution conflict on ns/key: ...`. Es el contrato documentado en `docs/api/MCP.md:209-211` (`-32003` reservado, no emitido).
- `put_one_with_frame`: el dedup exacto/semántico retorna `reinforce` sin bump de versión (memory.rs:1479-1497, 1537-1551). Con `expected_version: Some(_)` se fuerza `DedupPolicy::Off` para que el único camino sea `insert_one_internal` (con CAS).
- `put_shared` (sharing.rs:442) delega en `self.put(input)` → hereda CAS sin cambios.

## Steps (Uphill / Downhill)

- [x] **Step 1 - Slice 1 (campo + RED):** agregar `#[serde(default)] pub expected_version: Option<u64>` a `MemoryInput` + `expected_version: None` en `MemoryInput::new`; escribir tests RED (conflicto put, race 2 hilos, batch all-or-nothing) en `memory.rs mod tests`; correr y confirmar que fallan porque no hay CAS.
- [x] **Step 2 - Slice 2 (GREEN put):** forzar `DedupPolicy::Off` en `put_one_with_frame` cuando `expected_version.is_some()`; CAS inline en `insert_one_internal` bajo `_write_guard` contra `existing.version` (`actual = existing.map(|r| r.version).unwrap_or(0)`); tests de conflicto/race verdes.
- [x] **Step 3 - Slice 3 (GREEN batch):** CAS en `put_batch_inner` Stage A contra `prev_version` (seen ∪ store); test all-or-nothing verde.
- [x] **Step 4 - Slice 4 (MCP + HTTP):** `parse_expected_version`, wiring en `memory_put` y `parse_memory_input`, schema/description de `memory_put` y `memory_put_batch`; doc comment de `records_put`/`records_put_batch` + test HTTP 409; tests MCP de parseo.
- [x] **Step 5 - Slice 5 (golden + verify):** actualizar `tests/api/public-api.txt` (línea `expected_version`); correr nextest/parity/clippy/fmt/semver-checks; delegar review a `vanta-review`; commit local vía `dev-tools/git-commit-isolated.ps1 -Message ... -Paths ... -ExpectPresent ...`.


**Evidencia de verificación (2026-12-16):**
- RED: `cargo nextest run -p vantadb -E 'test(f685)'` → 7 failed / 1 passed antes de la implementación.
- GREEN SDK: `cargo nextest run --profile audit -p vantadb -E 'test(memory)'` → 203 tests run, 203 passed.
- GREEN SDK f685: `cargo nextest run -p vantadb -E 'test(f685)'` → 8 passed.
- GREEN MCP: `cargo nextest run -p vantadb-mcp` → 374 tests run, 374 passed, 1 skipped (tras liberar disco; fallo previo ENOSPC ambiental).
- GREEN HTTP (feature `server`): `cargo nextest run -p vantadb --features server -E 'test(f685_records)'` → 2 passed.
- `cargo test -p vantadb --test openapi_yaml_parity` → 11 passed.
- `cargo clippy -p vantadb --features server --all-targets -- -D warnings` → exit 0; `cargo clippy -p vantadb-mcp --all-targets -- -D warnings` → exit 0; `cargo fmt --check` → exit 0.
- `cargo check -p vanta-memory -p vanta-proxy --all-targets` → exit 0 (compatibilidad de literales; wasm usa `..Default::default()`).
- Golden `tests/api/public-api.txt`: 2 líneas `pub ...[MemoryInput]::expected_version: core::option::Option<u64>` (sdk::MemoryInput y reexport) verificadas contra el snapshot generado (la regeneración con `VANTADB_PUBLIC_API_UPDATE=1` produjo la línea esperada además del drift ajeno preexistente `ModelLocation`; no se incluyó ese drift). El test `public_api_snapshot_matches_committed_file` falla por el drift ajeno de `src/config.rs` ya presente en HEAD (ver Notas).
- `cargo semver-checks check-release -p vantadb`: NO verificable en este entorno — el baseline v0.9.0 intenta compilar `librocksdb-sys` y falló con `cc-rs`/ENOSPC (disco C: al 100% durante la corrida; se liberó `target/semver-checks`, 6.7GB). Cambio breaking por campo `pub` nuevo en struct no-`#[non_exhaustive]` → commit `feat!`.

## Review (P2-01)

- **Revisor:** `vanta-review` (sesión fresca independiente, `ses_d7e10b8bfffeN2cLlLN8OW4ixN`; **mismo modelo** DeepSeek V4.1 Flash 1214 Free que el implementador — declarado).
- **Veredicto 1:** 🔴 CHANGES-REQUIRED — código correcto; dos faltas de evidencia: (1) el test HTTP de `src/server/handlers.rs` está gateado por feature `server` y el comando con `--features server` no estaba registrado en el task file; (2) task file aún IN PROGRESS / Steps sin marcar.
- **Resolución:** (1) comando HTTP `cargo nextest run -p vantadb --features server -E 'test(f685_records)'` ejecutado (2 passed) y registrado arriba; (2) task file actualizado. Opcionales del revisor no adoptados: helper `parse_expected_version` compartido cubierto vía `memory_put`; efecto dedup-off ya documentado en `record.rs` (`dedup short-circuits are skipped`).
- **Re-verificación (v2):** ✅ APPROVE — `vanta-review` (sesión fresca, mismo modelo declarado) re-ejecutó `cargo nextest run -p vantadb --features server -E 'test(f685_records)'` (2/2 PASS) y `cargo fmt --check` (exit 0), confirmó golden (+2 líneas `expected_version`, drift ajeno intacto), task file completo y semver-checks declarado como deuda de entorno. Sin bloqueantes.

## Notas

- `NOTICED BUT NOT TOUCHING`: `docs/api/MCP.md`, `docs/api/openapi.yaml` (`RecordInput`), `docs/api/EMBEDDED_SDK.md`, `docs/api/HTTP_API.md` fuera de la zona exclusiva — la documentación del campo en MCP va en los `description`/`inputSchema` de `tools.rs` (en zona); el resto queda para `vanta-docs` / lane de docs.
- `docs/dev/tasks/FIND-685.md` es el artefacto de tarea requerido (no existía).
- `tests/api/public-api.txt` y los tests inline son artefactos de test; los únicos archivos de producción editados son los 4 de la zona.
- `NOTICED BUT NOT TOUCHING`: `tests/api/public-api.txt` tiene drift ajeno preexistente en HEAD: `src/config.rs` ya define `vantadb::config::ModelLocation` pero el golden commiteado (HEAD `b82d363a9`) no lo lista; `public_api_snapshot_matches_committed_file` falla por eso con o sin FIND-685. La regeneración con `VANTADB_PUBLIC_API_UPDATE=1` añade `ModelLocation` además de `expected_version`; se conservaron solo las 2 líneas de FIND-685.
- ENOSPC ambiental durante la sesión (disco C: 0 bytes): fallos transitorios de tests Fjall; resuelto liberando `target/semver-checks` (6.7GB) y re-corriendo la suite verde.
