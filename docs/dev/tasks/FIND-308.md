---
title: "FIND-308: VER-10 restante — write receipts en batches + superficies CLI/MCP"
kind: task
status: completed
description: "put_batch_certified emite un recibo verificable por registro reusando el builder/verifier existentes (schema v1 sin fork); el batch comparte UN frame WAL, así que cada recibo cita no-frame honesto en vez de inventar un hash. Se exponen CLI put --attest [--out] y el flag attest en memory_put/memory_put_batch, con tests de recibo verificable, tampered e inválido tras re-put."
---

# FIND-308: VER-10 restante — write receipts en batches + superficies CLI/MCP (+ bindings)

## Metadata
- **Plan file:** [2026-12-16-backlog-codigo-workspace-4.md](../plans/2026-12-16-backlog-codigo-workspace-4.md) (Task 14, wave 3)
- **Fuente:** docs/dev/Backlog.md fila `FIND-308` (Origen: VER-10, master-plan 0.9.0 Task 59, stop L1704 2026-10-05)
- **Esfuerzo:** 🟡 1-2d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (SDK + CLI + MCP)
- **Turns estimados:** 15-30
- **Medición:** `rg -c 'attest' src/cli.rs src/cli_handlers/crud.rs vantadb-mcp/src/handlers/tools.rs` → cli.rs 4, crud.rs 1, tools.rs 7 · `rg 'put_certified|verify_write_receipt' --glob '!docs/**' --glob '!target/**'` → 2 métodos SDK Rust, 0 fuera de Rust (medido 2026-12-16)
- **Creado:** 2026-12-16T15:42
- **last-synced:** 2026-12-16T15:42
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (unidad del recibo en batch resuelta: `no-frame` honesto; ver Spec)
- **Pendientes (downhill):** steps del plan de abajo

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/bin/vanta-cli.rs` (`Commands::Put`), `vantadb-mcp/src/handlers/tools.rs` (dispatch `memory_put`/`memory_put_batch`), `tests/cli_tests.rs` + `src/cli_handlers/search.rs` (test, vía `cmd_put`), `benches/memory_governance.rs` + `examples/rust/proof_of_write.rs` + `tests/{write_receipts,proof_of_write_flow}.rs` (vía `put_certified`) |
| Callees | `put_batch_inner` → `commit_batch` → `StorageEngine::batch_insert_with_opts` (`src/storage/engine/insert.rs:979`, `Result<()>`: UN frame WAL de transacción para todo el lote), `crate::attestation::{build_write_receipt, first_non_finite_input}`, `memory_node_id` |
| Implicaciones | Aditivo: método SDK nuevo (`put_batch_certified`), flags CLI nuevos (`put --attest [--out]`), propiedades MCP nuevas (`attest` en 2 tools existentes). No cambia formato on-disk, ni recuperación, ni `WriteReceipt` (schema rígido v1). Cambia el golden `tests/api/public-api.rs` (superficie pública nueva) → se actualiza a mano con justificación. Bindings Python/WASM/TS: ninguno expone `put_certified` hoy → fuera de esta zona (se declara deuda). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** regiones completas leídas de cada archivo a editar: `src/sdk/api/memory.rs` (`put_one_with_frame` 1406-1510, `put_with_frame`/`put_certified`/`put_batch`/`put_batch_inner` 1740-2327, `verify_write_receipt` 2720-2756), `src/attestation.rs` (720-839, 960-1179), `src/cli.rs` (30-99, 200-289, 610-669), `src/cli_handlers/crud.rs` (1-130, 400-559), `vantadb-mcp/src/handlers/tools.rs` (60-174, 1700-1805, 1930-2094, 2080-2179), `tests/write_receipts.rs` (1-239), `vantadb-mcp/tests/mcp_tests.rs` (1-90, 640-759, 5740-5869), `docs/api/WRITE_RECEIPTS.md` (1-60), `src/bin/vanta-cli.rs` (30-179), `src/cli_handlers/search.rs` (530-584).
  > `memory.rs` (6345 L), `tools.rs` (5742 L) y `mcp_tests.rs` (6845 L) no se re-leen enteros por presupuesto de contexto: se leyeron completas TODAS las regiones que se editan o que las contienen, más el source verbatim de los símbolos vía `codegraph_codegraph_explore`.
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `use crate::attestation::{build_write_receipt, first_non_finite_input}`; `use crate::storage::engine::{BatchInsertOptions, InsertMode}`; `vantadb::Embedded` en `tools.rs`; `vantadb::cli_handlers` en `bin/vanta-cli.rs`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -l 'cmd_put\(' src tests` → `src/bin/vanta-cli.rs`, `src/cli_handlers/search.rs` (test), `tests/cli_tests.rs`; `rg -l 'put_batch\(' vantadb-mcp src tests benches examples` → dispatch MCP + benches/tests; `rg -l 'put_certified' src tests benches examples` → SDK + 4 consumidores de test/bench.
- **Veredicto impacto:** medio. El write path de batch NO se modifica (solo se le agrega un wrapper que emite recibos post-commit); el riesgo real es (a) golden de API pública, (b) shape de respuesta MCP, (c) que un recibo de batch no verifique si se inventa un hash de frame.

## Contrato

`put_batch_certified` emite un recibo verificable por registro y CLI/MCP lo exponen: `cargo nextest run -p vantadb --test write_receipts` ✅ + `cargo nextest run -p vantadb-mcp -E 'test(receipt)'` ✅ + `cargo clippy -p vantadb -p vantadb-mcp --all-targets -- -D warnings` ✅; cada recibo de batch verifica con `verify_write_receipt`, un recibo tampered falla por `integrity`, y tras re-put falla por `content`.

## Spec (SDD)

> Gate D: no se abre ronda de `question` nueva — el plan ya fijó contrato y acceptance para esta fila (lote ✅ DO aprobado por el owner, `todas se ejecutan`) y el Paso 0 midió la premisa. Las decisiones abiertas quedan resueltas por evidencia de código:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Hash de frame en el recibo de batch | A: hash del `Commit` del lote (exige cambiar `batch_insert_with_opts` → `Result<()>`; toca recuperación/skip_wal, FIND-307-adyacente) / B: `no-frame` honesto por registro | B | ✅ decidido-por-evidencia: `insert.rs:979` devuelve `Result<()>`; el surface ya admite `no-frame` (`attestation.rs:1027,1046`); el pre-mortem del plan prohíbe inventar el hash |
| 2 | Duplicados de key dentro del batch | A: emitir todos (el recibo del primero queda inválido al instante: el último upsert supersede, `memory.rs:2066-2087,2159`) / B: rechazar el batch con `Validation` y mensaje que guía a `put_batch` | B | ✅ decidido-por-evidencia: un "recibo verificable por registro" no puede devolver recibos que no verifican |
| 3 | Guard de floats non-finite | A: reusar `first_non_finite_input` antes del commit (igual que `put_certified:1877`) / B: confiar en `validate_input_vectors_finiteness` de `put_batch_inner` | A | ✅ decidido-por-evidencia: el binding de contenido serializa `metadata` también por JSON; `put_batch_inner` solo valida vector/sparse (`memory.rs:1993-1997`) |
| 4 | Handler CLI | A: `cmd_put_certified` separado + helper compartido de parseo / B: flag `attest` en `cmd_put` (flag-bool, cambia firma pública y rompe 3 call sites de test) | A | ✅ decidido-por-evidencia: es el patrón `cmd_delete`/`cmd_delete_certified` (`crud.rs:402,466`) |
| 5 | Shape de respuesta MCP | A: single = record plano + `receipt`; batch = `records` + `receipts` paralelos (no cambia shapes existentes) / B: envelope nuevo | A | ✅ decidido-por-evidencia: aditivo, mismo principio que `memory_delete {attest}` |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `WriteReceipt` no cambia de campos ni de schema (v1, golden público) — cero fork de schema; solo se reusan `build_write_receipt`/`verify_write_receipt`.
  - Un recibo NUNCA cita un frame hash que no exista: sin `record_hash` por registro → `wal` surface `no-frame` con evidencia escrita.
  - `put_batch`/`put_batch_inner` mantienen su contrato (atomicidad Stage A/B/C, FIND-640) byte-idéntico; el wrapper certificado solo agrega guard pre-commit y construcción de recibos post-commit.
  - No se toca la firma del engine (`batch_insert_with_opts`) ni recuperación/skip_wal.
- **Comandos de verificación:** `cargo nextest run -p vantadb --test write_receipts` · `cargo nextest run -p vantadb-mcp -E 'test(receipt)'` · `cargo clippy -p vantadb -p vantadb-mcp --all-targets -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** bindings Python/WASM/TS de `put_certified`/`verify_write_receipt`/`put_batch_certified` (no existen hoy ni para el recibo individual; fuera de la zona de este carril); golden de API pública editado a mano (validación definitiva en el job nightly `public-api-snapshot`).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-308: VER-10 restante…` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | Siguiente tarea del plan file |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva. El cambio es aditivo y reusa builder/verifier existentes. La deuda pre-existente (bindings sin certificación) queda declarada, no aumentada.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de arriba ✅: `write_receipts` + MCP mirror + clippy/fmt |
| **Commit** | Commit atómico, conventional (`feat:`), índice aislado (`git-commit-isolated.ps1`), sin push |
| **Release** | N/A: sin release en esta tarea; `verify.ps1` completo al cierre del plan (checkpoint de wave) |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest) — los MCP de Rust están deshabilitados por default
- codegraph_codegraph_explore / codebase-memory-mcp (blast radius)

**Skills cargadas (SDP):** campaign-executor, progreso (base), source-driven-development, security-and-hardening (base), documentation-and-adrs (pinned, docs de API), api-and-interface-design (pinned, superficie pública), test-driven-development (pinned, lógica nueva), systematic-debugging (pinned, si el RED no falla como se espera).

## Investigation Notes
- El write path de batch es UN frame WAL de transacción (`Begin → Insert → Prepare → apply → Commit`, `insert.rs:1007-1038`) y `batch_insert_with_opts` no devuelve ningún hash (`Result<()>`, `insert.rs:979`). No existe hoy un `record_hash` por registro del lote; obtener el hash del `Commit` exige cambiar la firma del engine (recuperación/skip_wal) → se separa (FIND-307-adyacente) y el recibo cita `no-frame` honesto.
- `build_write_receipt(record, None)` ya produce la evidencia `no-frame` y la declara en `out_of_scope` (`attestation.rs:832`), así que el batch no necesita schema nuevo.
- `put_certified` ya rechaza metadata non-finite (`memory.rs:1877`) pero `put_batch_inner` solo valida vector/sparse (`:1993-1997`) → el guard del wrapper certificado cubre metadata.
- Coste medido del sha256 por registro: `benches/memory_governance.rs:341` (`put_certified` bench) — el wrapper es opt-in, `put_batch` no paga nada.
- CLI `put` y `delete --attest` son el precedente de output: `--json` → envelope; `--out` → el CLI escribe el archivo (Windows-safe).
- `docs/api/WRITE_RECEIPTS.md:18` declara CLI/MCP como follow-up de esta fila → se actualiza al cerrar.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 7 steps |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — aplica (FFI-like trust boundary MCP/CLI + persistencia): el guard de finiteness pre-commit se reusa; `attest` solo agrega un campo de salida; el recibo no contiene payload completo (solo su hash); input ya validado por las capas existentes (validate_identifier/payload/metadata). Sin dependencias nuevas.
- [x] **PERFORMANCE** — no toca hot path: el recibo es opt-in (`attest=false` por default) y `put_batch` no paga nada. Coste por registro = sha256 ya medido en `benches/memory_governance.rs:341`. Sin bench nuevo requerido (no hay cambio de rendimiento en paths existentes).

## Steps

### Step 1: RED — tests del recibo de batch en el SDK
- **Archivos:** `tests/write_receipts.rs`
- **Acción:** agregar tests que fallan porque `put_batch_certified` no existe: (a) 3 registros → 3 pares `(record, receipt)` con `schema_version=1`, surfaces `store:written` + `wal:no-frame` (sin `record_hash=`), integrity 64 hex y cada recibo verifica (`integrity=ok`, `content=match`); (b) recibo tampered (version→99) falla por `integrity`; (c) tras re-put con otro payload falla por `content`; (d) metadata non-finite → `Validation` y cero registros persistidos; (e) duplicado in-batch → `Validation`; (f) batch vacío → `Ok(vec![])`; (g) `cmd_put_certified --out` escribe un recibo verificable.
- **Verify:** `cargo nextest run -p vantadb --test write_receipts` (RED: no compila / falla por método ausente)
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — `put_batch_certified` + guards compartidos
- **Archivos:** `src/sdk/api/memory.rs`
- **Acción:** extraer `reject_non_finite_certified(&MemoryInput)` (usado por `put_certified` y el batch), extraer `audit_batch_outcome(namespace, key, &Result<T>)` (usado por `put_batch` y el batch certificado), implementar `pub fn put_batch_certified(inputs) -> Result<Vec<(MemoryRecord, WriteReceipt)>>` delegando en `put_batch_inner` + `build_write_receipt(&record, None)` por registro, con rechazo de duplicados in-batch y rustdoc que declara el `no-frame` (frame compartido del lote).
- **Verify:** `cargo nextest run -p vantadb --test write_receipts` ✅
- **Estado:** ✅ COMPLETED

### Step 3: RED — tests MCP del flag attest
- **Archivos:** `vantadb-mcp/tests/mcp_tests.rs`
- **Acción:** `memory_put {attest:true}` → recibo presente y verificable vía `Embedded::from_engine`; tampered → error; `memory_put_batch {attest:true}` con 2 inputs → `records` 2 + `receipts` 2, cada uno verifica, y tras re-put el primero queda inválido.
- **Verify:** `cargo nextest run -p vantadb-mcp -E 'test(receipt)'` (RED)
- **Estado:** ✅ COMPLETED

### Step 4: GREEN — schema + dispatch MCP
- **Archivos:** `vantadb-mcp/src/handlers/tools.rs`
- **Acción:** propiedad `attest` (boolean) en `memory_put` y `memory_put_batch`; dispatch: single usa `put_certified` y agrega `receipt` al record; batch usa `put_batch_certified` y agrega `receipts` paralelo a `records` (fallback/warning intactos).
- **Verify:** `cargo nextest run -p vantadb-mcp -E 'test(receipt)'` ✅
- **Estado:** ✅ COMPLETED

### Step 5: CLI `put --attest [--out]`
- **Archivos:** `src/cli.rs`, `src/cli_handlers/crud.rs`, `src/bin/vanta-cli.rs`
- **Acción:** flags `attest`/`out` (con `requires`) en `Commands::Put`; helper compartido `put_input` extraído de `cmd_put`; `cmd_put_certified` con `--json` (envelope + `receipt`) y `--out` (archivo escrito por el CLI); rama en `vanta-cli.rs`.
- **Verify:** `cargo check -p vantadb` + `cargo nextest run -p vantadb --test write_receipts -E 'test(cli)'`
- **Estado:** ✅ COMPLETED

### Step 6: Docs + golden de API pública
- **Archivos:** `docs/api/WRITE_RECEIPTS.md`, `tests/api/public-api.txt`
- **Acción:** documentar las superficies nuevas (SDK batch, CLI, MCP) y el `no-frame` del batch; agregar al golden las líneas de `put_batch_certified` (×2), `Commands::Put::{attest,out}` y `cmd_put_certified` en orden alfabético.
- **Verify:** `rg -n 'put_batch_certified' tests/api/public-api.txt` → 2 + `git diff --stat`
- **Estado:** ✅ COMPLETED

### Step 7: Verify de cierre + review
- **Archivos:** todo el diff
- **Acción:** `cargo fmt --check` · `cargo clippy -p vantadb -p vantadb-mcp --all-targets -- -D warnings` · `cargo nextest run -p vantadb --test write_receipts` · `cargo nextest run -p vantadb-mcp -E 'test(receipt)'` · `/cleanCA` del scope · review P2-01 por agente distinto (vanta-review) · commit aislado.
- **Verify:** los 4 comandos ✅ + veredicto de review registrado
- **Estado:** ✅ COMPLETED

## Context Save Point

- **Última acción:** steps 1-6 ✅. Verificaciones corridas: `cargo fmt --check` ✅ · `cargo clippy -p vantadb -p vantadb-mcp --all-targets -- -D warnings` ✅ · `cargo nextest run -p vantadb --test write_receipts` → 19/19 ✅ · `cargo nextest run -p vantadb-mcp --test mcp_tests` → 129/129 ✅ · `cargo nextest run -p vantadb -E 'binary(cli_tests) or binary(proof_of_write_flow) or binary(memory_api) or test(attestation)'` ✅ (43/43 con write_receipts).
- **Decisiones:** batch sin hash de frame → `no-frame` honesto (no se toca la firma del engine); duplicados in-batch rechazados; `cmd_put` conserva firma (helper `put_input` compartido + `cmd_put_certified` nuevo); golden de API editado a mano (el generador nightly reharía TODO el árbol compartido y hornearía cambios de otros carriles).
- **Próximo:** OCR review + `/cleanCA` + review P2-01 (vanta-review) + commit aislado.

## Dependencias
- FIND-685 (wave 5) reusa `memory.rs`/`tools.rs`: este carril cierra antes y deja la zona limpia.
- FIND-307 (opcional): separa el hash por registro del batch (firma del engine).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (adversarial: el diff toca `src/sdk/**`)
- **Premisa (H-07):** ✅ confirmada por el revisor, re-ejecutada contra HEAD: `git show HEAD:src/cli.rs | rg -c attest` → 4 · crud.rs → 1 · tools.rs → 7 (coincide con la `Medición:` de la fila); `put_batch_certified` ausente en HEAD; 0 bindings (`rg -l put_certified vantadb-python vantadb/wasm vantadb/ts` → exit 1). Post-cambio: 7/1/15.
- **Enfoque:** ✅ correcto (no-frame honesto por registro; sin cambio de firma del engine).
- **Cómo se probó:** `write_receipts` 19/19 · MCP receipt 2/2 · rustfmt de los 7 .rs del changeset limpio.
- **Checklist anti-hábitos tóxicos:** contrato por comando ✅ · evidencia real ✅ · aditividad MCP ✅ · golden incompleto ❌ (corregido).
- **Fallback de modelo declarado:** el pin del revisor falló por cuota ("Free usage limit reached") → se relanzó UNA vez con el modelo de la sesión (`opencode-go/subq-savant-1.4-free`, AGENTS.md §Fallback). Contexto independiente (sesión fresca), modelo coincidente → por Regla 4 el veredicto se declara **no independiente por modelo**; segunda revisión/humana requerida antes de cerrar.
- **Ronda 1:** ❌ REQUEST CHANGES (Required: faltaba `crud::cmd_put_certified` en el golden; nit: `--verbose` sin vector dims) → **corregido**.
- **Ronda 2:** ✅ APPROVE (golden `:1360` en orden, 2 líneas exactas; nit aplicado; sin findings nuevos; `verdict="approve"`).
- **Segunda revisión (independencia de modelo):** ✅ vanta-audit APPROVE (`reviewer_context="fresh subagent session, segunda revisión FIND-308"`): 7/7 afirmaciones verificadas con evidencia ejecutada (write_receipts 19/19 · MCP receipt 2/2 · ast-grep y semgrep → 0 hallazgos), golden validado por inspección (no ejecutado: `#[ignore]` + nightly).
- **Hallazgos de la segunda review:** LOW (la evidencia `no-frame` no enumeraba el caso lote) → **corregido** en `src/attestation.rs:1027` + `docs/api/WRITE_RECEIPTS.md:49`, re-verificado (`write_receipts` 19/19 · MCP receipt 2/2 · `test(attestation)` 23/23 · fmt/clippy ✅); INFO (la finitud no se re-chequea tras `embed_missing_vectors`; pre-existente también en `put_certified`) → deuda declarada, no introducida por este diff.
- **Veredicto:** ✅ approve (vanta-review ronda 2 + vanta-audit)

## Notas
- Bindings (+ bindings en el título de la fila): ninguno expone hoy `put_certified`/`verify_write_receipt` (0 hits en `vantadb-python`, `vantadb/wasm`, `vantadb/ts`), así que llevarlos a Python/WASM/TS excede esta zona y se declara deuda. El contrato de la fila pide SDK + CLI/MCP.
- El plan file lo actualiza el server (MCP `campaign_update_task_state`), no este carril.
- **OCR delegation (advisory, sin API key):** `pwsh dev-tools/ocr-review.ps1 -Format json` emitió el spec de delegación con Rule Groups por archivo (API-contract para `src/{sdk,cli,cli_handlers}`; server/MCP para `vantadb-mcp`). Pasada manual sobre mi diff contra cada grupo: sin Critical/High (sin `unwrap`/`expect` nuevos en prod, sin `unsafe`, locks solo dentro de `put_batch_inner`, HashSet preasignado, lógica de negocio en el core, MCP/CLI glue). Los archivos de otros carriles que aparecen en el preview (p. ej. `scripts/verify-release.ps1`, `src/storage/engine/get.rs`) no son de esta tarea.
- **check-docs (gate):** `docs/dev/tasks/FIND-308.md` ✅ sin violaciones propias. Quedan 2 gating pre-existentes de otros carriles: `docs/dev/tasks/FIND-510.md` sin frontmatter y `docs/dev/tasks/FIND-937.md` con `description` de 428 chars (>400) — fuera de mi zona, no se tocan.
- **check-harness-contract:** falla por `FIND-311.md`/`FIND-405.md` completed en la raíz (árbol de tasks de otros carriles); mi task file no viola el contrato.
- **validate-docs-coverage:** `src/cli.rs (comandos) 58 items ok` y `vantadb-mcp (tools) 58 items ok`; el exit 1 es por gaps pre-existentes (`src/error.rs` AdmissionRejected, mirror de skills FIND-83).
- **Re-medición H-02 (al cerrar):** `rg -c 'attest' src/cli.rs src/cli_handlers/crud.rs vantadb-mcp/src/handlers/tools.rs` → cli 7 · crud 1 · tools 15 (antes 4/1/7: el delta son las superficies nuevas). `rg -n 'put_batch_certified' -g '*.rs'` → 16 líneas (antes 0).
- **Golden de API:** editado a mano en `tests/api/public-api.txt` (2 líneas de `put_batch_certified`, `Commands::Put::{attest,out}`, `cmd_put_certified`). El test es `#[ignore]` (requiere rustdoc JSON nightly); regenerarlo desde el árbol compartido hornearía los cambios de otros carriles vivos. Validación definitiva: job `public-api-snapshot` en CI.
- **Observado y no tocado:** `vantadb::cli::Commands` sigue sin `#[non_exhaustive]` (api-contract R-6) → agregar campos a una variante es técnicamente breaking en 0.x; se declara, no se cambia en este carril.
- **Suite audit completa (intento):** `cargo nextest run --profile audit -p vantadb -p vantadb-mcp --build-jobs 2` agotó el `global-timeout = "30m"` del perfil (546/3942 sin correr) y reportó 1 fallo NO relacionado: `text_index::tests::f283_content_is_indexed_decoded` (src/text_index.rs, sin cambios en el árbol). Re-ejecutado aislado dos veces (default y audit): PASS en 0.03 s → flake por contención en la corrida completa, no reproducible y ajeno a este diff. Los binarios de esta tarea corrieron verdes por separado (write_receipts 19/19, mcp_tests 129/129, cli_tests/proof_of_write_flow/memory_api/attestation 43/43).
- **cleanCA del scope (inline, sin runtime de subagentes en esta sesión; se declara):** PASS con deuda declarada. Sin 🔴 (no hay `unwrap`/`expect` nuevos en prod, no hay `unsafe`, no hay dependencia outward, sin ciclos, tests AAA). 🟡 `cmd_put_certified` (≈55 líneas, 9 args) hereda la convención de los handlers CLI (`cmd_put` 8 args / `cmd_delete_certified` 6 args): un builder struct sería un refactor mayor fuera de appetite. Saldo Regla 6: la extracción de `put_input` partió `cmd_put` (115 → ~55+55), neto ≤ 0.
