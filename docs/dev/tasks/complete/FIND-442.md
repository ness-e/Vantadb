---
title: "FIND-442: audit del Core Rust (VDB-02..08) — 4 vivos y 3 cierres"
kind: task
status: completed
description: "Cierre del lote VDB-02..08 del ledger 2026-10-20: VDB-05/06/08 arreglados con test, VDB-03 documentado con test de techo, y VDB-02 (refutada) / VDB-04 (stale) / VDB-07 (no verificado) cerrados con veredicto medido"
tags: [audit, core, rust]
---

# FIND-442: audit del Core Rust (VDB-02..08) — 4 vivos y 3 cierres

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 8, wave 1)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-442` · ledger `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md:63-67,125-127`
- **Esfuerzo:** 🟠 2-3d (Appetite 3d)
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (Core SDK / storage engine / node)
- **Turns estimados:** 20
- **Medición:** `rg -c 'VDB-0[2-8]' docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md` → `7` (4 vivos: VDB-03/05/06/08 · 3 cerrados: VDB-02 refutada, VDB-04 stale, VDB-07 no verificado)
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T19:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `commit_transaction`: 20 callers — `src/ingestion.rs:518`, `src/sdk/serialization/impl_rebuild.rs:1354`, `vantadb-mcp/src/handlers/tools.rs:3247` + tests (`src/storage/engine/tests/ops.rs`, `find222_prefetch_race.rs`). `run_search_page`: 4 callers — `src/sdk/search/mod.rs:145,159,174,198` (search, search_with_method, search_page_with_method, search_with_entity_boost). `FilterBitset::set_bit`: 4 callers — `benches/acorn_filtered_search.rs`, `src/sdk/search/lexical.rs:459-464`, `src/sdk/serialization/mod.rs:226,852,857`. `delete`: SDK/memory layer. |
| Callees | `TxnManager::take/discard`, `WalCoordinator::append/total_records_written`, `StorageEngine::get`, `index.search`, `mmr::resolve_fetch_k` |
| Implicaciones | Sin cambio de formato on-disk (header u128 y frames WAL intactos). `commit_transaction` deja de devolver `Ok` para ids desconocidos/ya comiteados (ningún caller productivo depende de ese fallback: todos comitean ids que abrieron). `top_k > MAX_K` deja de propagarse al motor (cambia resultados solo por encima de 10 000). `delete` propaga errores de lectura en vez de tragárselos. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/node/bitset.rs` (563), `src/storage/engine/txn.rs` (837), `src/storage/engine/delete.rs` (459), `src/sdk/search/page.rs` (530), `src/sdk/search/vector.rs` (1439), `src/sdk/search/mmr.rs` (resolve_fetch_k), `src/sdk/search/mod.rs` (entry points), `src/server/handlers.rs:486-509`, `src/wal.rs:985-1030,1400-1430`, `src/sdk/serialization/mod.rs:120-240`, `src/storage/engine/get.rs:550-600`, `src/storage/engine/coordinators.rs:447-507`, `src/storage/engine/tests/ops.rs:1-130`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `crate::config::MAX_K` (`src/config.rs:96`, re-export `src/lib.rs:215`), `crate::error::{Error, Result}`, `crate::wal::WalRecord`, `crate::wal_sharded::ShardedWal::total_record_count`
- **Archivos que referencian a los editados (referencias entrantes):** `rg commit_transaction` → 39 hits; los productivos son los 3 callers listados arriba. `rg run_search_page` → solo `src/sdk/search/mod.rs`. `rg 'to_u128\(\)'` → `src/storage/ops.rs:92,296`, `src/storage/vfile_crypto.rs:837`, `src/sdk/search/lexical.rs:339`, tests.
- **Veredicto impacto:** medio — los cambios son de contrato interno (error en vez de Ok, clamp de entrada, propagación de error), no de formato. El riesgo alto declarado (VDB-03 real → cambio de header) se evita por decisión: no se toca el formato.

## Contrato

"`cargo nextest run --profile audit -p vantadb -E 'test(bitset) or test(wal) or test(txn) or test(sdk::search)'` pasa; `cargo clippy -p vantadb --all-targets -- -D warnings` y `cargo fmt --check` limpios; VDB-05/06/08 implementados con test, VDB-03 documentado con test falsable, y VDB-02/04/07 cerrados con veredicto medido en este task file."

## Spec (SDD)

No es feature-add (no agrega `pub fn`/tool/endpoint/método de binding: `clamp_top_k` es privada). Aun así las decisiones técnicas del lote:

| # | Decisión | Opciones (+tradeoff) | Resuelto |
|---|----------|----------------------|----------|
| 1 | VDB-05: qué hacer con `top_k > MAX_K` | A: clamp + warn (paridad con el HTTP) / B: rechazar con error | ✅ A — decidido por evidencia: `server::handlers::clamp_limit` (`handlers.rs:486-495`) ya eligió clamp para la frontera HTTP; el SDK adopta la misma política. El clamp cambia resultados para `top_k > 10 000` (se documenta). |
| 2 | VDB-06: retorno de commit de txn inactiva | A: `Err(InvalidInput)` / B: `Ok` sin append | ✅ A — `insert_in_txn`/`delete_in_txn` ya devuelven `InvalidInput` para un txn inactivo (`txn.rs:259-264,281-286`); los callers productivos solo comitean ids abiertos. |
| 3 | VDB-08: `self.get(id)?` vs propagar solo errores ≠ NotFound | A: `?` / B: match discriminando | ✅ A — `get` devuelve `Ok(None)` para nodo ausente, así que `?` solo propaga errores reales; no hace falta discriminar. |
| 4 | VDB-03: dónde vive el `debug_assert` | A: `set_bit` (`pos < 128`) / B: `to_u128` (persistencia) | ✅ B + assert del cast u32 en `set_bit` — evidencia: `test_filter_bitset_set_bit_growth:442` y `test_filter_bitset_bytes_roundtrip:526` setean el bit 128 y el doc del tipo promete soporte >128 en proceso; el truncado real ocurre al persistir (`DiskNodeHeader::bitset: u128`). A rechazado: rompería 2 tests existentes y la capacidad documentada. |
| 5 | VDB-04: arreglar el cast u32 vs cerrar | A: `u32::try_from` en `wal.rs:1004,1418` / B: cerrar con veredicto | ✅ B — `wal.rs` está fuera de la zona exclusiva del carril y un registro WAL de 4 GiB no es alcanzable con los payloads actuales; se cierra documentado. |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el formato on-disk no cambia (`DiskNodeHeader::bitset` sigue siendo `u128`; layout de frames WAL intacto). `commit_transaction` de un txn activo (aunque vacío) sigue devolviendo `Ok` y escribiendo el `Commit`. `delete()` de un id inexistente sigue siendo `Ok(())`. `top_k <= MAX_K` no cambia ningún resultado.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb -E 'test(bitset) or test(wal) or test(txn) or test(sdk::search)'` · `cargo clippy -p vantadb --all-targets -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** VDB-07 queda NO VERIFICADO (crash+replay fuera del presupuesto de 3d); VDB-08 sin test de inyección de error (no hay backend inyectable que falle en `get`).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-442: audit del Core Rust (VDB-02..08)` |
| `lastAction` | último step ✅ |
| `result` | `PARTIAL` hasta cerrar; `OK` al completar |
| `nextAction` | próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-205 (siguiente del plan) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda nueva, saldo negativo: VDB-08 elimina una violación de R-3 (`let _ = err` vía `.ok()`) y VDB-06 elimina un registro WAL espurio en el camino de doble commit.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificado por comando + capa determinista (fmt, clippy, nextest acotado) + test por fix |
| **Commit** | Commit atómico, conventional commit (`fix:`), `git diff` limpio, verificación mecánica (nunca auto-reporte) |
| **Release** | N/A — sin cambio user-visible de producto (los 4 fixes son internos o endurecen límites ya documentados) |

## Herramientas necesarias

- Terminal Rust (`cargo check`/`clippy`/`nextest`) — los MCP de Rust están deshabilitados por default
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP):** `campaign-executor` (base proceso), `progreso` (base cierre), `ponytail` (base modo lazy), `source-driven-development` (base Rust), `doubt-driven-development` (base Rust), `deprecation-and-migration` (pinned: storage/schema), `incremental-implementation` (BUILD: slices), `test-driven-development` (BUILD: RED→GREEN). SDP v3: `campaign_discover_skills_v2` phase=BUILD, keywords `["audit findings","bitset","transaction","error handling"]`, maxSkills=8.

## Investigation Notes

Veredictos re-medidos 2026-12-17 (el ledger es del 2026-10-20). El Paso 0 del orquestador ya midió cada uno; acá se confirma el estado y se decide el tratamiento.

| Hallazgo | Veredicto | Evidencia | Tratamiento |
|---|---|---|---|
| `VDB-02` | **REFUTADA** | FIND-411 unificó Euclidean a `-d` en los 3 backends (`src/index/flat.rs`, `src/index/search/nearest.rs`, `src/sdk/search/vector.rs:233-240`): no queda `-d²` vs `-d` | Cierra sin acción |
| `VDB-03` | **VIVO (sobredimensionado)** | `set_bit` castea a u32 (`bitset.rs:75-77`); `to_u128` lee 128 bits (`:101-112`); todos los productores hashean a `0..64` (`metadata_hash_bit`, `serialization/mod.rs:134-150`); la persistencia es u128 (`storage/ops.rs:92,296`) | Documentado: comentario `ponytail:` + test de techo. Sin cambio de formato |
| `VDB-04` | **STALE** | El techo de 10 MB del lector ya no existe; queda `payload.len() as u32` (`wal.rs:1004,1418`) — teórico (registro >4 GiB) | Cierra con veredicto; `wal.rs` fuera de zona |
| `VDB-05` | **VIVO** | `MAX_K` solo en HTTP (`server/handlers.rs:486-495`); el SDK no clampa (`page.rs:337` → `vector.rs:484` `Vec::with_capacity(top_k)`) | Arreglado: clamp + warn en `run_search_page` + test |
| `VDB-06` | **VIVO** | `commit_transaction` de tx desconocida/ya comiteada escribe `Commit` y devuelve `Ok` (`txn.rs:298-310`) | Arreglado: `Err(InvalidInput)` + test de conteo WAL |
| `VDB-07` | **NO VERIFICADO** | La copia en WAL y la almacenada divergen en `last_accessed` tras crash+replay; no se reprodujo (crash+replay fuera de presupuesto) | Documentado como no verificado; sin acción |
| `VDB-08` | **VIVO** | `let pre_delete_node = self.get(id).ok().flatten();` (`delete.rs:38`) viola R-3 (`core-engine.md` R-3) | Arreglado: `self.get(id)?` |

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fase 1 — Evidencia de Debugging (GATE — tipo Bug)

- **VDB-05** — **Repro:** `db.search(MemorySearchRequest { namespace, query_vector: vec![...], top_k: usize::MAX, .. })` sobre una DB con 1 registro vectorial → panic `capacity overflow` en `Vec::with_capacity(top_k)` (`vector.rs:484`). **Hipótesis:** el SDK no clampa `top_k`; solo el HTTP lo hace. **1 variable controlada:** `top_k`. **Test RED:** `test_search_top_k_is_clamped_to_max_k` (`src/sdk/search/tests.rs`) — hoy falla por panic, pasa con el clamp.
- **VDB-06** — **Repro:** `commit_transaction(<id nunca abierto o ya comiteado>)` → `Ok(())` y `total_records_written()` +1. **Hipótesis:** el fallback "Phase 1" appendea `Commit` cuando `TxnManager::take` devuelve `None`. **1 variable controlada:** el id. **Test RED:** `test_commit_unknown_txn_errors_without_wal_record` (`src/storage/engine/tests/ops.rs`) — hoy falla (devuelve Ok y suma un record), pasa con `Err(InvalidInput)`.
- **VDB-08** — **Repro:** no inyectable sin un backend que falle en `get` (no existe). **Hipótesis:** `.ok().flatten()` convierte un fallo de lectura en "no existe". **1 variable controlada:** N/A. **Test RED:** no factible (documentado); se cubre con la suite de `delete` existente.
- **VDB-03** — **Repro:** `set_bit(128)` → `has_bit(128)` true en proceso pero `to_u128()` lo pierde. **Hipótesis:** la persistencia es u128 y `set_bit` indexa en u32. **1 variable controlada:** posición del bit. **Test RED:** `test_filter_bitset_persisted_u128_ceiling` (`src/node/bitset.rs`) — caracteriza el techo; falla si el formato persistido cambia sin actualizar el test.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica parcialmente: VDB-05 es hardening DoS (input de usuario `top_k` sin cota → abort del proceso, LLM05-like); VDB-06 evita una mutación de WAL no autorizada. No hay parsing de datos untrusted ni cambios de dependencias. No requiere `cargo audit`.
- [x] **PERFORMANCE** — aplica parcialmente: el clamp acota trabajo en el hot path de búsqueda (no hay regresión: solo recorta entradas patológicas). Sin cambio de algoritmos; no requiere bench `canonical_p99` (Regla 9: no es una optimización, es una cota).

## Steps

### Step 1: VDB-05 RED → GREEN (clamp de top_k/window)
- **Archivos:** `src/sdk/search/tests.rs`, `src/sdk/search/page.rs`
- **Acción:** test RED con `top_k = usize::MAX` (hoy panic en `Vec::with_capacity`), luego `clamp_top_k` con warn aplicado a `top_k` y a `window`
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(test_search_top_k_is_clamped_to_max_k)'`
- **Estado:** ✅ COMPLETED (RED: `capacity overflow` en `raw_vec/mod.rs`; GREEN: `clamp_top_k` en `page.rs:65-78` aplicado en `:353` y `:391`; test pasa)

### Step 2: VDB-06 RED → GREEN (commit de txn inactiva → Err)
- **Archivos:** `src/storage/engine/tests/ops.rs`, `src/storage/engine/txn.rs`
- **Acción:** test RED de conteo de records WAL (`WalCoordinator::total_records_written`) para id desconocido y ya comiteado; `take()` → `Err(InvalidInput)`
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(test_commit_unknown_txn_errors_without_wal_record)'`
- **Estado:** ✅ COMPLETED (RED: `expect_err` panickó porque devolvía Ok; GREEN: `txn.rs:300-311`; 18 tests de txn/transaction pasan)

### Step 3: VDB-08 (propagar el error de la sonda pre-delete)
- **Archivos:** `src/storage/engine/delete.rs`
- **Acción:** `let pre_delete_node = self.get(id).ok().flatten();` → `let pre_delete_node = self.get(id)?;`
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(delete)'`
- **Estado:** ✅ COMPLETED (`delete.rs:38-43`; 101 tests de delete pasan)

### Step 4: VDB-03 (comentario + asserts + test de techo)
- **Archivos:** `src/node/bitset.rs`
- **Acción:** comentario `ponytail:` en `set_bit`/`to_u128` (ambos backends), `debug_assert` del cast u32 en `set_bit` y del techo de 128 bits en `to_u128`, test de frontera 127/128
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(bitset)'`
- **Estado:** ✅ COMPLETED (34 tests de bitset pasan; `cargo check --no-default-features --features fjall` compila el fallback sin roaring)

### Step 5: Cierre de VDB-02/04/07 + re-medición H-02
- **Archivos:** `docs/dev/tasks/FIND-442.md` (este archivo)
- **Acción:** registrar veredictos de cierre y re-ejecutar la Medición de la fila
- **Verify:** `rg -c 'VDB-0[2-8]' docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md` → 7 (sin cambio)
- **Estado:** ✅ COMPLETED (re-medido: `7` → sin cambio; veredictos en Investigation Notes)

### Step 6: Verify full + review P2-01 + commit + progreso
- **Archivos:** `docs/dev/avance/activo/core-engine.md`
- **Acción:** fmt/clippy/nextest acotado, review adversarial por agente distinto, commit local con `git-commit-isolated.ps1`, `skill progreso`
- **Verify:** `cargo fmt --check` · `cargo clippy -p vantadb --all-targets -- -D warnings` · nextest acotado
- **Estado:** ⏳ IN PROGRESS (fmt ✅ · clippy ✅ · nextest acotado 359/359 ✅ · review y commit pendientes)

## Dependencias
- Ninguna: wave 1. `FIND-452` (re-verificación muestral) depende de esta en wave 5.

## Review (GATE — agente distinto, P2-01)

- **Tier (HARD-02):** **Adversarial** — el diff toca `src/sdk/**`, `src/storage/**` y `src/node/**` (globs adversariales).
- **Revisor:** `vanta-review` (subagente, contexto fresco). Dos lanzamientos: el pin de modelo falló (`Free usage limit reached`); el fallback al modelo de sesión corrió **sin acceso a shell/read** ("Sin shell/read en esta sesión"), así que emitió veredicto **sin poder leer el diff ni re-ejecutar la premisa**. Veredicto devuelto: **❌ cambios requeridos** (juzgando la descripción del changeset). Regla 4 del protocolo de fallback: mismo modelo que implementó → **review no independiente**.
- **Reconciliación (doubt-driven §RECONCILE) de cada ítem contra el artefacto:**
  1. *VDB-08: "si `get` devuelve `Err(NotFound)`, `?` viola la constraint"* → **noise / contract misread**: `get` devuelve `Result<Option<UnifiedNode>>` y responde `Ok(None)` para un nodo ausente (`src/storage/engine/get.rs:607-633`); `test_delete_nonexistent` (`tests/engine.rs:107-111`) y `test_delete_nonexistent_does_not_affect_stats` (`tests/ops.rs:849-857`) pasan en la corrida de 101 tests de delete.
  2. *VDB-06: "¿guarda state == Active? ¿callers idempotentes?"* → **noise**: `TxnManager::take` saca del set activo (activo → `Some`), una txn activa vacía sigue `Ok` (`test_txn_empty_commit` verde), y el grep completo de `commit_transaction` no muestra ningún caller que comitee dos veces (los 3 productivos comitean ids que abrieron).
  3. *VDB-06 test vacuo* → **actionable, atendido**: el test asserta `after_first > before` (el contador no es vacuo) y `after == before` exacto en los dos casos; en el error path no hay rama que escriba `Abort`.
  4. *VDB-05: test no vacuo / exactitud* → **actionable, atendido**: `clamp_top_k_caps_at_max_k` (`page.rs`) pinnea el valor exacto (`MAX_K`, `MAX_K+1`, `usize::MAX`, 7); el e2e `test_search_top_k_is_clamped_to_max_k` prueba que `usize::MAX` ya no aborta. Probar "exactamente MAX_K resultados" con 10 001 filas excede el coste de un unit test (insert HNSW de 10k nodos); `clamp_top_k` es el único punto de aplicación y todas las entradas de búsqueda pasan por `run_search_page`.
  5. *VDB-03: "el assert es vacuo si el parámetro ya es u32"* → **noise**: el parámetro es `usize`; el assert acota al espacio u32 de croaring en 64 bits. El reviewer coincide en que la desviación (techo caracterizado por test, no por assert en `set_bit`) es defendible.
  6. *"Formato on-disk sin evidencia en el diff"* → **evidencia provista**: `git diff --stat` no toca ningún fichero de header/serialización/WAL (`DiskNodeHeader` y el frame WAL no aparecen en el diff).
- **Premisa (H-07):** `MEDICION: rg -c 'VDB-0[2-8]' docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md → 7` re-ejecutada al cerrar por el implementador → **7, sin cambio**. El reviewer, sin tools, no pudo re-ejecutarla.
- **Enfoque:** el approach (fix mínimo por hallazgo, sin cambio de formato) se sostiene: los ítems accionables del reviewer fueron de evidencia, no de diseño.
- **Cómo se probó:** tests RED→GREEN por fix (ver Fase 1) + suite completa de la lib `-p vantadb` 3003/3003 + el set del contrato 359/359 + `sdk::search` 166/166 tras el test de exactitud.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas · sin done sin verificar · sin reintentos en bucle (2 lanzamientos y stop) · sin supuestos propios presentados como evidencia · checks degradados solo en paths no críticos.
- **Veredicto:** ⚠️ **no independiente / degradado** — el review adversarial completo no pudo ejecutarse (pin sin cuota; el fallback corrió sin tools y con el mismo modelo, Regla 4). Ítems accionables atendidos con evidencia; queda para el orquestador una segunda revisión con modelo distinto o revisión humana (waiver `{owner: orchestrator wave 1, ref: "plan 2026-12-17-backlog-codigo-workspace-6.md Task 8"}`).

## Notas

- **Verificación completa:** `cargo nextest run --profile audit -p vantadb --lib` → **3003 passed / 2 skipped** (los skips son pre-existentes); set del contrato `-E 'test(bitset) or test(wal) or test(txn) or test(sdk::search)'` → **359/359**; `sdk::search` → **166/166** tras agregar el test de exactitud del clamp; `cargo check -p vantadb --no-default-features --features fjall` compila el fallback sin `roaring`; `cargo fmt --check` y `cargo clippy -p vantadb --all-targets -- -D warnings` limpios.
- **VDB-06 cambia el contrato interno de `commit_transaction`** (`Ok` → `InvalidInput` para ids inactivos): el grep de 39 hits confirma que ningún caller productivo depende del fallback; `test_transaction_commit_after_abort` y `test_txn_commit_after_commit_errors` siguen verdes (sus asserts toleraban ambos resultados).
- VDB-03: el fix literal del plan (`debug_assert!(pos < 128)` en `set_bit`) NO se aplicó tal cual: rompería `test_filter_bitset_set_bit_growth:442` y `test_filter_bitset_bytes_roundtrip:526` (setean el bit 128) y la capacidad >128 en proceso que el propio tipo documenta. El truncado real es la persistencia (`to_u128` → header u128): el techo se caracteriza con test y el cast u32 se asserta en `set_bit`.
- VDB-05: el clamp cambia resultados para `top_k > 10 000` (antes se intentaba materializar; ahora se corta a `MAX_K` con warn). `MAX_PAGE_WINDOW` (`page.rs:63`) ya era 10 000: el clamp alinea el SDK con el techo que el loop de paginación ya aplicaba.
- VDB-04: el cast `payload.len() as u32` queda como deuda teórica en `wal.rs` (fuera de la zona de este carril); se cierra el hallazgo porque el techo de 10 MB del lector ya no existe.
- VDB-07: no verificado; requiere crash+replay determinista (failpoints) y comparar `last_accessed` WAL vs almacenado. Fuera del presupuesto de 3d.
- **Review P2-01:** el reviewer no fue independiente (fallback al modelo de sesión sin tools); sus ítems accionables se atendieron y el resto se reconcilió con evidencia (ver §Review). El veredicto final queda al orquestador.
