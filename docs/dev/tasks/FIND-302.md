---
title: "FIND-302: erasure L1 end-to-end (payload sellado + recibo de rollback verificable + firma declarada)"
kind: task
status: in-progress
description: "El payload L1 se sella con el DEK del registry, los recibos de rollback son verificables y la firma queda declarada"
---

# FIND-302: erasure L1 end-to-end (payload sellado + recibo de rollback verificable + firma declarada)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md (Task 10)
- **Fuente:** Backlog `FIND-302` (MEMG-17 restante) · plan file task 10
- **Esfuerzo:** 🟠 1-2sem (Appetite 3d para el corte)
- **Prioridad:** 🟡 Media
- **Tipo:** Rust
- **Turns estimados:** 30
- **Medición:** `rg -n 'seal|open' vanta-memory/src/core/record/l1_writer.rs` → **0 antes** → **24 al cerrar** (el cambio ES el fix: el write point ahora sella/abre) · `rg -n 'RollbackReport' vanta-memory/src` → definición/uso antes → **16** al cerrar (recibo + verify). PREMISA confirmada, no invalidada: la ausencia medida era el defecto.
- **Creado:** 2026-12-19T02:14
- **last-synced:** 2026-12-19T03:10
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución restantes

> **Nota de asignación:** el contador WIP del server está inflado por task files archivados (bug conocido) y el claim falla; el orquestador asignó esta tarea directamente. Único carril sobre la zona exclusiva.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `core::record::l1_dedup` / `approval` / `dream` / `lifecycle` / `rollback` / `cascade_forget`, `services::pipeline_worker`, `core::hooks::auto_recall` (lectura directa de payload), tests `erasure`/`rollback`/`gdpr_cascade_forget`/`l1_*` |
| Callees | `vantadb::sdk::{Embedded, MemoryInput, MemoryMetadata, MemoryListOptions}`, `vantadb::crypto::Cipher`, `vantadb::attestation`, `utils::erasure`, `core::conversation::sanitize_key` |
| Implicaciones | (1) El payload L1 deja de ser siempre el JSON plano: con `metadata.erasure_scope` + DEK registrado pasa a envelope `{scope, blob}`; sin scope el camino es byte-idéntico. (2) Los índices text/sparse del core se construyen sobre el envelope (no filtran plaintext) pero el **vector del nodo** sigue derivado del plaintext → no cubierto. (3) `RollbackReport` gana campos públicos (aditivo) y `verify_rollback_report` nuevo. (4) `CascadeForgetReceipt.erasure_receipt` (singular) pasa a `erasure_receipts: Vec<_>` con el scope real. (5) `dream` rutea por el opener; `auto_recall` y el censo de linaje saltean el envelope (declarado). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vanta-memory/src/core/record/l1_writer.rs` (1792L), `l1_reader.rs` (792L), `utils/erasure.rs` (520L), `core/record/cascade_forget.rs` (601L), `core/record/rollback.rs` (151L), `utils/mod.rs`, `core/record/mod.rs`, `tests/erasure.rs`, `tests/rollback.rs` (parcial citado), `tests/gdpr_cascade_forget.rs`, `docs/api/VANTA_MEMORY.md:470-609`, `.opencode/rules/durability.md`, `.opencode/references/clean-code-clean-architecture.md` Apéndice V, `.opencode/references/definition-of-done.md`.
- **Referencias hacia dentro:** `rg 'record_input\('` → 2 (l1_writer:520 batch, :832 put). `rg 'RollbackReport'` → `core/record/mod.rs:72` (re-export) + `rollback.rs:13,45,68,84,123`. `rg 'erasure_receipt'` → `cascade_forget.rs` + docs.
- **Referencias entrantes:** `put_record`/`write_memory`/`apply_dedup_batch` desde dream, lifecycle, approval, l1_dedup, pipeline_worker y tests; `read_*` desde recall, dream, cascade.
- **Veredicto impacto:** medio-alto en el write/read path L1 (payload), bajo en rollback (aditivo) y cascade (campo). Ningún cambio de firma pública existente: `record_input` es privada; `RollbackReport` solo gana campos; el único cambio incompatible es el campo de `CascadeForgetReceipt` (pre-1.0, documentado en Spec D9).

## Contrato

"`cargo nextest run -p vanta-memory --features erasure --test erasure` + `--test erasure_l1` + `-p vanta-memory --test rollback` + `-p vanta-memory --test gdpr_cascade_forget` pasan, y: un payload L1 escrito con `metadata.erasure_scope` se persiste como envelope sellado bajo el DEK del registry, se lee en claro por la superficie `l1_reader`, y tras `erase_scope` la lectura/recall devuelve vacío; `RollbackReport` lleva recibo sha256 canónico + re-scan verificable; la firma ML-DSA-65 queda declarada fuera de alcance."

## Spec (SDD — feature-add: símbolos públicos nuevos)

> Gate D disparado (símbolos públicos nuevos: constantes/helpers de erasure, `verify_rollback_report`, campos de `RollbackReport`).
> En este subagente no hay usuario interactivo que responda: el payload del orquestador ya fija el contrato
> (DETAIL (a)-(d) con el corte mínimo alternativo en (8)), así que el GO se registra como implícito del contrato
> y cada decisión queda justificada por evidencia.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| D1 | Fuente del scope por registro | A) `metadata["erasure_scope"]` (el único canal por-registro que sobrevive al reader) / B) parámetro nuevo en `write_memory`/`put_record` (rompe 40+ call sites públicos) | A | ✅ decidido-por-evidencia: el payload del orquestador dice "scope por registro en metadata"; `MemoryRecord.metadata` ya se copia al `MemoryInput.metadata` (l1_writer.rs:729-759) |
| D2 | Fuente del master `Cipher` en el write path | A) `Cipher::from_env()` (`VANTADB_ENCRYPTION_KEY`, misma fuente que la erasure API documenta) / B) global `OnceLock<Cipher>` instalable (estado oculto de clave) / C) threading por firmas públicas | A | ✅ decidido-por-evidencia: `Cipher::from_env` (src/crypto.rs:970), docs/api/VANTA_MEMORY.md:537-538; B introduce estado global de clave; C es el 40+ call sites de D1-B |
| D3 | Formato del envelope | JSON `{"vanta_sealed_payload":1,"scope":..,"blob":<hex>}` sobre el payload `String` | — | ✅ decidido: el payload es `String` UTF-8; hex reusa `hex_lower`/`decode_hex` existentes (erasure.rs:502-519); el marker permite distinguir del JSON plano |
| D4 | Semántica del reader tras erasure | A) `DekNotFound` → registro ausente (`None`/skip); tamper/wrong-key → error / B) todo error (recall rompe tras erasure) / C) todo skip (tamper invisible) | A | ✅ decidido-por-evidencia: "recall/lectura vacía" es el contrato (DETAIL d) y el tamper no es erasure (AEAD tag, erasure.rs:165-175) |
| D5 | Dónde se sella/abre | Sellado en `record_input` (único punto, l1_writer:715) y apertura en los 3 decoders de `l1_reader` (list/read/versions) | — | ✅ decidido: DETAIL (a) + `rg` de decoders de payload L1 |
| D6 | Sin feature `erasure` y con scope declarado | A) fail-closed (error tipado) / B) escribir plano + warn (viola GDPR en silencio) | A | ✅ decidido: "no degradar chequeo de errores en paths de seguridad"; nadie declara el scope hoy |
| D7 | Recibo de rollback | `restored_sha256` (sha256 del payload persistido de la versión escrita) + `integrity` (sha256 canónico del reporte con `integrity.sha256` vacío) + `verify_rollback_report` con re-scan crudo (`get_version`, `versions`, `get`) | — | ✅ decidido: patrón `finalize`/`validate_schema`/`verify_erasure_receipt` (erasure.rs:273-336,440-495); el re-scan usa bytes crudos, no el opener, para verificar también tras erasure |
| D8 | Firma ML-DSA-65 | A) no implementar, declararla / B) implementar (no sancionada por spec) | A | ✅ decidido: DETAIL (c) + Backlog row (c) "no sancionada por spec en el run, delegada a vanta-audit" |
| D9 | Recibo de cascade | A) descubrir los scopes reales que sellan los registros borrados y erradicarlos (campo pasa a `Vec`) / B) dejar `session_id` (not_found mentiroso) / C) no emitir nada | A | ✅ decidido-por-evidencia: EXTRA del Paso 0 ("desacoplado del borrado real"); el collateral scope-wide es la semántica documentada de `erase_scope` (erasure.rs:177-190) y queda declarado en Notas |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. Sin `metadata.erasure_scope` (o sin feature) el payload L1 y todos los recibos previos son byte-idénticos a hoy: `erasure.rs` sigue con schema v1 y `verify_erasure_receipt` intacto.
  2. Un registro sellado cuya DEK fue destruida se lee como ausente (nunca ciphertext como `content`, nunca error por erasure esperada).
  3. Un tamper/wrong-scope/master ausente **no** se confunde con erasure: error tipado.
  4. `erase_scope` sigue destruyendo solo el registro DEK (no toca payloads); la ilegibilidad la produce el DEK faltante.
  5. La recitation/linaje de rollback es append-only: verificar no reescribe.
- **Comandos de verificación:** `cargo nextest run -p vanta-memory --features erasure --test erasure` · `--test erasure_l1` · `--test rollback` · `--test gdpr_cascade_forget` · `cargo clippy -p vanta-memory --all-targets --features erasure -- -D warnings` · `cargo fmt --check`.
- **Deuda pendiente:** consumidores que decodifican payloads fuera del opener (`core/hooks/auto_recall.rs:1252` saltea; el censo de linaje pierde parents derivados del payload) ; texto/sparse indexan el envelope (sin fuga) pero el vector del nodo y las copias fuera del store siguen fuera de la erasure. Declarado abajo.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-302: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea del plan file |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Deuda registrada (≤0, justificada en Notas): la erasure L1 cierra el diferencial declarado en docs/api/VANTA_MEMORY.md:552-553 (deuda pagada). La deuda nueva declarada (consumidores fuera del opener, vector de nodo, copias externas) se registra como límites documentados en el recibo y el API doc, no como código nuevo sin dueño.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificado con los 4 binarios de test + clippy + fmt |
| **Commit** | Atómico por step lógico, conventional commit `feat: FIND-302 — ...`, diff acotado a la zona + dependencias declaradas |
| **Release** | N/A (no publica) |

**Firma (ML-DSA-65):** NO implementada. Los recibos de erasure y de rollback quedan con integridad sha256 + re-scan; un actor que recompute el hash no se detecta. Es el límite VER-02 ya declarado (erasure.rs:426) y la fila del Backlog la delega a `vanta-audit` (VER-01 Diseño). Declarada, no silenciada.

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest)
- `codegraph_codegraph_explore` (blast radius) · `codebase-memory-mcp_check_index_coverage`

**Skills cargadas (SDP v3):** `campaign-executor` (base de ejecución, cargada) · `ponytail` (activa: escalera YAGNI) · `source-driven-development`, `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `context-engineering`, `progreso` (devueltas por SDP; sus reglas ya están embebidas en el prompt activo del rol / se aplican en ejecución: slices + RED→GREEN, contexto jerárquico, progreso al cierre). `pinned: []`.

## Investigation Notes
- Paso 0 (medido por el orquestador, no re-derivado): write path serializa en claro (`l1_writer.rs:768`) y `db.put` sin sellar (`:815`); `seal` caller-held (`erasure.rs:148-156`, límite `:424`); `erase_scope` destruye solo el DEK (`:191-197`); `KeyRegistry` (src/crypto/registry.rs) ya persiste epoch antes de cifrar y su `Artifact` no tiene variante de memoria (`:75-84`); `RollbackReport` plano (`rollback.rs:45-61`); firma fuera de alcance (`erasure.rs:426`); cascade emite `not_found` por `session_id` (`cascade_forget.rs:554-565`).
- Internet: no aplica (sin APIs externas nuevas; `Cipher`/`Embedded` son código del repo).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — toca datos cifrados, DEKs y path de borrado: `security-and-hardening`. Hallazgos: (1) el master no se loguea ni se serializa (`Cipher` Debug redacta); (2) fail-closed sin feature; (3) tamper ≠ erasure; (4) el scope vive en metadata en claro (declarado); (5) erasure del scope en cascade es destructiva scope-wide (declarado).
- [x] **PERFORMANCE** — el write path L1 es caliente: el sello es opt-in por metadata (camino default sin coste: un match de metadata) y el reader hace un prefix-check O(1) antes de parsear el envelope. Sin benchmark formal: no hay cambio en el camino default (Regla 9: medir antes/después solo si hay regresión potencial; aquí el delta del default es un `if`).

## Steps

### Step 1: Envelope + master + seal/open en `erasure.rs`
- **Archivos:** `vanta-memory/src/utils/erasure.rs`
- **Acción:** `SealedPayload`, `process_master()`, `seal_payload()`, `open_payload()`; variantes `MasterUnavailable`/`PayloadMalformed`; límites nuevos en `declared_limits`.
- **Verify:** `cargo check -p vanta-memory --features erasure` ✅
- **Estado:** ✅ COMPLETED

### Step 2: Sello en el único write point (`record_input`)
- **Archivos:** `vanta-memory/src/core/record/l1_writer.rs`
- **Acción:** `record_input(db, ...)` + `seal_record_payload` + `erasure_scope`; `L1Error::{Erasure, ErasureUnsupported, ReportInvalid}`; test `declared_erasure_scope_without_seal_context_fails_closed`.
- **Verify:** `cargo check -p vanta-memory` ✅ · `cargo check -p vanta-memory --features erasure` ✅ · `cargo nextest run -p vanta-memory --lib` → 471 passed ✅
- **Estado:** ✅ COMPLETED

### Step 3: Apertura en `l1_reader` (list / read / versions)
- **Archivos:** `vanta-memory/src/core/record/l1_reader.rs`
- **Acción:** `decode_stored_payload`, `is_sealed_payload`, `ERASURE_SCOPE_METADATA_KEY`; `decode_version` → `Option`; era esperada = skip, tamper = error.
- **Verify:** `cargo check -p vanta-memory --features erasure` ✅
- **Estado:** ✅ COMPLETED

### Step 4: E2E `write → erase → vacío`
- **Archivos:** `vanta-memory/tests/erasure_l1.rs` (nuevo)
- **Acción:** envelope en el store sin plaintext, lectura en claro, `erase_scope` → `read_session_records` vacío + `read_record` None + versiones vacías, recibo verifica, tamper = error.
- **Verify:** `cargo nextest run -p vanta-memory --features erasure --test erasure_l1` → 1 passed ✅
- **Estado:** ✅ COMPLETED

### Step 5: Recibo de rollback verificable
- **Archivos:** `vanta-memory/src/core/record/rollback.rs`
- **Acción:** `ReportIntegrity`, `restored_sha256`, `finalize_rollback`, `validate_rollback_schema`, `verify_rollback_report`, `RollbackVerification`; límite de firma en `declared_scope`.
- **Verify:** `cargo check -p vanta-memory` ✅
- **Estado:** ✅ COMPLETED

### Step 6: Tests del recibo de rollback
- **Archivos:** `vanta-memory/tests/rollback.rs`
- **Acción:** 4 tests (verifica OK + superseded, edición detectada, schema con hash recomputado, re-scan de digest reescrito).
- **Verify:** `cargo nextest run -p vanta-memory --test rollback` → 12 passed ✅
- **Estado:** ✅ COMPLETED

### Step 7: Cascade recibo real
- **Archivos:** `vanta-memory/src/core/record/cascade_forget.rs`
- **Acción:** scopes descubiertos de metadata de los registros que el cascade borra, antes del delete; un recibo por scope real en `Certified`; `erasure_receipts: Vec<_>`; sin scope → sin recibo.
- **Verify:** `cargo nextest run -p vanta-memory --test gdpr_cascade_forget` → 1 passed ✅ · `--features erasure` → 2 passed ✅
- **Estado:** ✅ COMPLETED

### Step 8: Docs + verificación de cierre
- **Archivos:** `docs/api/VANTA_MEMORY.md`
- **Acción:** envelope/scope/master/lectores/límites + recibo de rollback; deferral FIND-302 eliminado.
- **Verify:** `cargo fmt --check` ✅ · `cargo clippy -p vanta-memory --all-targets --features erasure -- -D warnings` ✅ · los 4 binarios de test ✅ · `node scripts/docs/check-docs.mjs` → solo kindMismatch ajeno (`REVIEW-UNIFICADO-2026-12-18.md`) · `check-links` → 10 links rotos pre-existentes (archivos ajenos) · `gen-index --check` → stale por docs de otros carriles en el árbol compartido
- **Estado:** ✅ COMPLETED

## Context Save Point
- Slice completo: envelope L1 (sellado/apertura), recibo de rollback, cascade real.
- Estado durable: código en el working tree + task file; tests verdes por comando.
- Deuda declarada: consumidores directos fuera del opener (auto_recall, censo de linaje), vector del nodo, metadata en claro, copias fuera del store.
- Próximo: review P2-01 (vanta-review, agente distinto) → commit local.

## Dependencias
- FIND-280 (wave 1, `l1_writer.rs`): ✅ COMPLETED
- Wave 3: único carril sobre la zona.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente en contexto fresco; modelo distinto del implementador: DeepSeek V4.1 Flash 1214 Free). `reviewer_context` (sesión de review) ≠ `author_context` (sesión vanta-worker).
- **Premisa (H-07):** confirmada por el revisor re-ejecutando ambas mediciones contra `HEAD` vs working tree (`git show HEAD:... | rg`): 0 sello antes, hits hoy = el fix.
- **Enfoque:** aprobado con un Required. Validó: sello antes del put en el único builder, erasure↔corrupción distinguidas (`open_payload` consulta el DEK antes de exigir master), fail-closed en ambos builds, re-scan del recibo sobre bytes crudos, sin Map no determinista.
- **Cómo se probó:** el revisor re-corrió por su cuenta los 5 binarios (erasure 11, erasure_l1 1, rollback 12, gdpr 1 y 2 con feature), clippy `-D warnings` y fmt; más `cargo check --all-targets` en ambos cfg.
- **Veredicto ronda 1:** ❌ cambios requeridos.
  - **R1 (Required) RESUELTO:** `dream` convertía el envelope en `content` (ciphertext como contenido) y el límite declarado decía lo contrario. Fix: `dream/mod.rs` rutea por `decode_stored_payload` (abre / skip si borrado / error explícito) y la frase de límites corregida en `erasure.rs` y `VANTA_MEMORY.md`.
  - **O1 RESUELTO:** `decode_stored_payload` devuelve `Cow` (sin clon en el camino default).
  - **O2 RESUELTO (declarado):** scope del envelope no autenticado como AAD → límite declarado (solo disponibilidad).
  - **O4 RESUELTO:** e2e de cascade certificado sobre registro sellado en `erasure_l1`.
  - **O3 (cosmético) NO tocado:** `cascaded_ids` completo por recibo de scope; declarado.
- **Re-check (ronda 2):** ✅ APPROVE. R1 verificado cerrado por el revisor: `rg 'from_str::<MemoryRecord>\(&?record\.payload' vanta-memory/src` → solo `auto_recall.rs:1256` (que saltea, sin ciphertext como contenido); O1 (`Cow`), O2 (límite declarado) y O4 (e2e cascade sellado) re-verificados; O3 aceptado como cosmético. Contrato re-ejecutado: 5 binarios + `dreaming` (18/18 en ambos cfg) + clippy/fmt en ambos cfg.

## Notas
- **Charge del scope (D9):** `erase_scope` borra el DEK del scope entero; si un mismo scope sella registros de varias sesiones, la cascade los vuelve ilegibles. Es la semántica documentada de la erasure (scope = agent/tenant) y el motivo por el que `create_scope` se rechaza al re-crear (erasure.rs:53-59). Declarado, no silenciado.
- **Límites declarados (se suman a `out_of_scope` del recibo):** el vector del nodo (derivado del plaintext por el embed hook) y los índices que el core construye sobre el vector no se destruyen; la metadata del registro (tipo/prioridad/scope/`record.metadata`) sigue en claro; copias fuera del store (snapshots, backups, WAL archivado) no se destruyen; consumidores directos fuera del opener (`auto_recall.rs:1252` saltea, el censo de linaje pierde parents del payload) quedan declarados hasta que se ruteen; el `scope` del envelope no está autenticado como AAD (solo disponibilidad).
- **ponytail:** el sello es opt-in por metadata (cero coste en el camino default) y el envelope reusa `seal`/`open`/hex existentes en vez de un formato nuevo. Si en el futuro el host necesita un master ya resuelto, se agrega `install_process_master` (OnceLock) sin tocar el formato.
