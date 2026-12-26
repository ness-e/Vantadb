---
title: "SCH-09: Propiedades y ventana temporal (valid_at/invalid_at) en aristas"
kind: task
status: completed
description: "Añadir properties + ventana de validez a Edge dentro del envelope v2 (sin segundo breaking), copiar la ventana al par directo+reverse y cablear el filtro temporal del traversal."
---

# SCH-09: Propiedades y ventana temporal (valid_at/invalid_at) en aristas

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 14, wave 2)
- **Fuente:** fila `SCH-09` del Backlog (`docs/dev/Backlog.md:311`) + ADR-0046 §D1c (`ADR-0046-schema-v2-migracion-unica.md:86-96`)
- **Esfuerzo:** 🟡 3d (appetite)
- **Prioridad:** 🟠 Media
- **Tipo:** Rust (core: `src/node/`, `src/graph.rs`, `src/sdk/`)
- **Turns estimados:** 20
- **Medición:** `rg -n "pub struct Edge" src/node/edge.rs` → `:9`; `rg -n "properties|valid_at|invalid_at" src/node/edge.rs src/graph.rs` → 0 hits (exit 1)
- **Creado:** 2026-12-22T21:20
- **last-synced:** 2026-12-23T09:30
- **Estado:** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (Gate D resuelto por el owner el 2026-12-22: opción A, versionar el contenedor)
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/sdk/api/graph.rs` (add_edge/ensure_edge/restore_graph_nodes), `src/sdk/serialization/graph_types.rs` (unified_to_record), `src/graph.rs` (GraphTraverser), `src/executor.rs`, `src/skills.rs`, `src/gds.rs`, `src/accumulator.rs`, `src/server/handlers.rs`, `vantadb/wasm/src/lib.rs`, `tests/core/temporal_edges.rs`, `tests/graph_edge_concurrency.rs`, `tests/sdk_serialization.rs`, `tests/proptest_serialization_roundtrip.rs` |
| Callees | serde/postcard (wire on-disk), `src/node/field.rs` (`FieldValue`/`RelFields`), `src/sdk/serialization/conversions.rs` (`From<FieldValue> for Value` y viceversa) |
| Implicaciones | (1) Wire on-disk de `Edge` dentro de `UnifiedNode` (postcard) cambia de forma → el `Deserialize` manual debe tolerar buffers de 4 y 5 campos; (2) `EdgeRecord` (wire JSON del SDK) gana 3 campos con `#[serde(default)]` → `docs/api/wire-schema.json` y `EMBEDDED_SDK.md` en el mismo PR (Regla 3); (3) 28 literales `Edge { … }` en 9 archivos rompen compilación → `..Default::default()` mecánico; (4) `SCHEMA_VERSION` NO cambia (ADR-0046 §D1c: v2, nunca v3); (5) memoria por arista sube ~24 B (BTreeMap) + 16 B (ventana) |

## Impacto mapeado (Regla 0)

> **GATE ANTES DE CUALQUIER EDICIÓN (MUST).** Poblado antes del primer step de edición.

- **Archivos leídos (completos):** `src/node/edge.rs` (244 L), `src/graph.rs` (929 L), `src/node/unified.rs` (426 L), `src/sdk/serialization/graph_types.rs` (293 L), `src/node/field.rs` (140 L), `src/node/mod.rs`, `tests/core/temporal_edges.rs` (240 L), `tests/graph_edge_concurrency.rs` (227 L), `docs/dev/architecture/adr/ADR-0046-schema-v2-migracion-unica.md` (602 L), `.opencode/rules/{durability,api-contract,core-engine}.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/clean-code-clean-architecture.md` (§1–§9 + Apéndice V)
- **Archivos leídos por sección (verificado el literal a tocar, cambio mecánico):** `src/sdk/api/graph.rs:430-869` (add_edge/remove_edge/ensure_edge/restore), `src/sdk/builder.rs:685-724`, `src/skills.rs:540-599`, `src/accumulator.rs:240-279`, `docs/api/EMBEDDED_SDK.md:845-874`, `docs/api/wire-schema.json:380-419`, `tests/sdk_serialization.rs:140-448`; el resto de los literales (`src/gds.rs:208`, tests del engine) se leen en el step que los toca
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `Edge` ← `crate::node` (re-export `node/mod.rs:20`), `RelFields`/`FieldValue` ← `node/field.rs`, `Fields`/`Value` ← `sdk/types.rs`, `conversions.rs` (FieldValue↔Value). `Edge` viaja dentro de `UnifiedNode` (postcard en WAL/storage) y de `EdgeRecord` (JSON SDK).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "Edge\s*\{"` → 28 literales en 9 archivos (lista en Blast Radius); `rg -n "EdgeRecord\s*\{"` → 11 en 5 archivos; `tests/sdk_serialization.rs:333-344` pinea paridad exacta de claves contra `wire-schema.json` (anti-drift: si el schema no se actualiza, falla).
- **Veredicto impacto:** **alto** — cambio de wire on-disk (mitigado por `Deserialize` manual tolerante + tests de buffers legacy de 4 y 5 campos), cambio de wire JSON del SDK (mitigado por `#[serde(default)]` + schema/docs en el mismo PR), y 15 archivos tocados (9 por literales mecánicos). Sin cambio de `SCHEMA_VERSION` (ADR-0046 §D1c).

## Contrato

`cargo nextest run -p vantadb -E 'test(edge) or test(graph) or test(temporal)'` pasa y el comportamiento específico es: (a) buffers postcard legacy de 4 y 5 campos decodifican con `properties = {}`, `valid_at_ms` normalizado a `created_at_ms` e `invalid_at_ms = None`; (b) el roundtrip postcard del nuevo shape preserva `properties` y la ventana; (c) el filtro temporal del traversal sigue excluyendo por `created_at_ms` y además exige intersección con la ventana de validez; (d) el par directo+reverse de `add_edge` comparte la ventana; (e) `EdgeRecord` JSON conserva los campos nuevos con defaults para JSON legacy y roundtrip export/restore.

## Gate D (RESUELTO por el owner 2026-12-22) — versionado del contenedor on-disk

**Hallazgo original (review adversarial P2-01, `vanta-review`, contexto fresco; reproducido por el implementador):**
leer campos trailing con tolerancia en el `Deserialize` manual de `Edge` solo es correcto cuando el `Edge` es **lo último del buffer**. postcard no delimita structs anidados (`SeqAccess::next_element_seed` solo decrementa un contador y deserializa contra el deserializador principal). En el layout persistido `edges` NO es el último campo:

- `NodeMetadata { relational, edges, created_by_txn, deleted_by_txn }` (`src/storage/ops.rs`), postcard en `src/storage/engine/insert.rs` (write) y `deserialize_node_payload` (read).
- `UnifiedNode` completo (`edges` seguido de `label_index`, `relational`, `tier`, …), usado en el KV whole-node (`insert_to_cf`, `src/storage/engine/ops.rs:279`) y en `WalRecord::Insert/Update` (`src/wal.rs:220-229`, replay en `src/storage/engine/init.rs:864,1045`).

**Medición (implementador):** payload `NodeMetadata`-like con `edges: Vec<LegacyEdge5>` de 5 campos + `created_by_txn: 7` + `deleted_by_txn: None` decodificado con el `Edge` de 8 campos → `Err(DeserializeUnexpectedEnd)`.

**Decisión del owner (2026-12-22): opción A — versionar el contenedor.** Un solo punto versionado; el lector nuevo acepta versiones viejas rellenando defaults. Zona ampliada con autorización para `src/storage/**` (lo mínimo).

**Diseño implementado:**

- **El body postcard de `Edge` queda CONGELADO en 5 campos** (`#[serde(skip)]` en `properties`/`valid_at_ms`/`invalid_at_ms`; el `Deserialize` manual es el pre-SCH-09). El body de 5 campos (la forma vigente desde 0.10) decodifica en todos los contenedores (KV, WAL, archived) sin saber de versiones. El caso previo de 4 campos anidados ya se sobre-leía en HEAD y **no** es regresión ni se declara resuelto acá.
- **Trailer `EdgeExt` versionado** al FINAL del payload de `NodeMetadata` y de `UnifiedNode`: `magic = b"SCH9"` (u32), `version = 2`, y entradas por arista `(index, properties, valid_at_ms, invalid_at_ms)` solo para aristas con metadata no-default.
- **Lectura:** trailer ausente (payload v1 → buffer agotado), magic ajeno o versión futura ⇒ defaults (`EdgeExt::default`), nunca error: el nodo ya decodificó su body. `apply()` materializa el default de ADR-0046 §D8 (`valid_at_ms := created_at_ms`) y escribe las entradas por índice.
- **Por qué al final:** es el único punto donde la lectura tolerante es segura (postcard no delimita structs); además los lectores viejos ignoran bytes trailing, así que la compat es bidireccional.
- **Versión del contenedor: antes = v1** (implícita: sin trailer, `Edge` de 5 campos) · **después = v2** (`EdgeExt` con `version = 2`). `SCHEMA_VERSION` sigue en **2** (ADR-0046 §D1c: nunca v3).
- **Tests:** payload legacy anidado de `NodeMetadata` decodifica con defaults (`legacy_node_metadata_payload_decodes_with_edge_defaults`); `UnifiedNode` legacy con campos no-default después de `edges` (`legacy_unified_node_payload_decodes_with_edge_defaults`); roundtrip v2 exacto de ambos; roundtrip JSON; body de `Edge` byte-idéntico al legacy. Fixture viejo real: `tests/compat_v090.rs` + `tests/fixtures/v0.9.0/` (no tiene aristas, pero valida el contenedor viejo).

## Spec (SDD — obligatoria si Phase 1b detectó feature-add/símbolos públicos)

- **ref:** ADR-0046 §D1c/§D3/§D8 + fila `SCH-09` del Backlog (`docs/dev/Backlog.md:311`) + precedente del record v2 (`src/sdk/types/record.rs:136-148,559-572`)
- **delta:** esta tarea decide la forma concreta de los campos de `Edge`, su normalización de compat, la semántica del filtro temporal del traversal y la exposición en el SDK.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Forma wire de los 3 campos nuevos de `Edge` | A: `properties: RelFields` + `valid_at_ms: u64` (0 = unset → `created_at_ms`) + `invalid_at_ms: Option<u64>` / B: ventana con ambos `Option<u64>` / C: solo `properties` | A | ✅ decidido-por-evidencia (ref: `src/sdk/types/record.rs:129-130` D2 del ADR; `[valid, invalid)` y `valid := created` son §D3/§D8; `Option` para `invalid` porque "abierto" es un estado real). **Wire final (owner 2026-12-22):** el body postcard de `Edge` queda congelado en 5 campos y la metadata viaja en el trailer versionado `EdgeExt` al final de los contenedores `NodeMetadata`/`UnifiedNode` |
| 2 | Colisión semántica `in_time_range` (`created_at_ms`) vs ventana de validez | A: mantener `created_at_ms` y añadir intersección con la ventana (rango inclusivo) / B: parámetro nuevo separado (rompe firmas públicas) / C: no cablear la validez al traversal | A | ✅ decidido-por-evidencia (los tests existentes `src/graph.rs:882-928` y `tests/core/temporal_edges.rs:90-137` fijan el significado de `created_at_ms`; con legacy `valid = created`, `invalid = None` la conducta es byte-idéntica; el rango del parámetro es inclusivo por doc `src/graph.rs:47-48`) |
| 3 | Exposición en `EdgeRecord` (wire JSON del SDK) | A: exponer con `#[serde(default)]` / B: no exponer | A | ✅ decidido-por-evidencia (DoD del Backlog "roundtrip export/import": `restore_graph_nodes` reconstruye `Edge` desde `EdgeRecord` y perdería la ventana; `graph_types.rs:21-25` ya usa el patrón defaults para `reverse`/`created_at_ms`) |
| 4 | Copia al par directo+reverse | A: `Edge::mirror(target)` usado por `add_edge`/`ensure_edge` / B: duplicar literales a mano | A | ✅ decidido-por-evidencia (`src/sdk/api/graph.rs:507` ya documenta "Both the forward and reverse edge share the same logical creation time"; un método hace el invariante estructural en vez de convencional) |
| 5 | Versión de schema | v2 (sin bump) / v3 | v2 | ✅ decidido por ADR-0046 §D1c (`:92-93`: "nunca un v3") |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `SCHEMA_VERSION` sigue en 2 y `EXPORT_SCHEMA_VERSION` sigue en 2 (ADR-0046 §D1c/§D1b) — prohibido v3.
  - El body postcard de `Edge` queda congelado en 5 campos: todo payload existente decodifica en todos los contenedores (KV, WAL, archived).
  - El trailer `EdgeExt` solo se escribe al FINAL de un payload de contenedor; la lectura tolerante nunca consume un campo siguiente.
  - Un payload viejo decodifica con defaults (`valid_at_ms := created_at_ms`, properties vacías, ventana abierta) y un trailer ajeno/futuro se ignora.
  - `properties`/ventana viajan idénticos en las dos mitades de un par directo+reverse.
  - Con datos legacy (`valid_at_ms = 0`, `invalid_at_ms = None`) `in_time_range` se comporta exactamente como antes para cualquier `time_range`.
  - `valid_at_ms <= invalid_at_ms` cuando ambos están seteados (documentado; la validación de escritura no existe aún para edges).
  - `unwrap()`/`expect()` prohibidos fuera de tests.
- **Comandos de verificación:** `cargo nextest run -p vantadb -E 'test(edge) or test(graph) or test(temporal)'` + `cargo clippy -p vantadb --all-targets -- -D warnings` + `cargo fmt --check` + `cargo nextest run -p vantadb --test sdk_serialization wire` (paridad del wire JSON).
- **Deuda pendiente:** setter retroactivo de `invalid_at` y validación `valid <= invalid` en la API pública de edges (no hay API de escritura de la ventana en `add_edge` en esta tarea).

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# SCH-09: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | `RES-16` (siguiente del plan) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Deuda registrada (≤0, justificada en Notas) | Sin deuda

- Deuda pagada: el trailer versionado unifica en UN punto (`EdgeExt`) la extensión on-disk, en vez de repetir lecturas tolerantes por campo; el write path (FIND-1060) gana un único `NodeMetadataBorrowed` compartido por owned y borrowed.
- Deuda nueva: el trailer agrega ~7 bytes por payload de nodo (versión explícita, costo aceptado por el owner). Sin deuda funcional pendiente salvo los ítems del review (ver Notas).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Contrato verificable del task file + fmt/clippy/nextest del cambio + tests del cambio | ✅ (contrato 183/183 · suite completa ✅ · fmt/clippy ✅) |
| **Commit** | Commit atómico, conventional (`feat:`), `git diff` limpio verificado por contenido, verificación mecánica | ⬜ pendiente (review ronda 2 primero) |
| **Release** | N/A en esta tarea (no hay release; lo cubre el plan 0.10.0 del lead) | N/A |

## Herramientas necesarias
- Terminal Rust (`cargo check/clippy/nextest`) — MCP de Rust deshabilitados por default
- `codegraph_codegraph_explore` (blast radius), `codebase-memory-mcp_*` (architecture/coverage)
- Skills: `test-driven-development`, `incremental-implementation`, `api-and-interface-design`, `deprecation-and-migration`, `doubt-driven-development`, `documentation-skill`

**Skills cargadas (SDP):** SDP v3 (`campaign_discover_skills_v2`, fase BUILD): `campaign-executor`, `progreso`, `ponytail`, `source-driven-development`, `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `context-engineering`. Además, por la fila del plan / regla del repo: `api-and-interface-design`, `deprecation-and-migration`, `documentation-skill`.

## Investigation Notes

- **Postcard y structs: el conteo de campos es fijo.** `deserialize_struct` → `deserialize_tuple(n)`; al leer un buffer legacy, `next_element_seed` devuelve `Err(DeserializeUnexpectedEnd)` en vez de `Ok(None)` cuando el buffer se agota. Un campo trailing tolerante SOLO es seguro cuando el struct es lo ÚLTIMO del buffer: anidado, consume el campo siguiente (medido: `NodeMetadata` con edge legacy → `Err(DeserializeUnexpectedEnd)`). Por eso la extensión de `Edge` vive al final de los contenedores (`EdgeExt`), no dentro de `Edge`.
- **Precedente exacto de forma:** el record v2 (`MemoryRecord`) usa `valid_at_ms: u64` (ausente ⇒ `created_at_ms`, normalizado en el boundary) e `invalid_at_ms: Option<u64>` (ADR-0046 §D2/§D8). El edge lo espeja con normalización de lectura (0 = unset → `created_at_ms`) para no tocar los 28 literales con un valor específico.
- **Predicados canónicos:** `MemoryRecord::is_valid_at` (`record.rs:563-565`) y `validity_overlaps` (`:570-572`, ventana half-open). El edge usa `is_valid_at` igual y `is_valid_in_range` con rango **inclusivo** (la convención del `time_range` del traversal) para no repetir el nombre con otra semántica.
- **Zep precedent** (`src/sdk/importers/zep.rs:218-223`): `valid_at` ausente ⇒ `created_at`; `invalid_at` opcional. Misma normalización.
- **No v3:** `SCHEMA_VERSION` no se toca; el trailer `EdgeExt` declara `version = 2` dentro del envelope v2 (ADR-0046 §D1c).
- **Invariante de anidamiento:** `UnifiedNode` debe ser el ÚLTIMO valor de su buffer postcard (lo es en KV whole-node, `WalRecord::Insert/Update` y archived nodes). El trailer se lee al final; si algún día se anida en medio de otro struct, hay que revisar esto (hay test del layout real).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — Gate D resuelto por el owner (opción A: versionar el contenedor) |
| Pendientes de ejecución (downhill) | 2 steps (verify final + commit) |
| % completado | 95% |

Incógnitas resueltas (movidas a Notas): "¿`in_time_range` filtra por validez o por creación?" → ambos (AND), preservando exactamente la conducta legacy (Spec #2). "¿Cómo persistir la extensión sin romper la lectura on-disk?" → body de `Edge` congelado + trailer `EdgeExt` versionado al final de `NodeMetadata`/`UnifiedNode` (Gate D, owner 2026-12-22).

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica parcialmente: cambio de wire on-disk y JSON (datos untrusted al deserializar). Se carga el checklist de `api-and-interface-design` (validación en boundary, defaults seguros) y los tests cubren buffers legacy/malformados vía el patrón tolerante existente. Sin dependencias nuevas.
- [x] **PERFORMANCE** — aplica: `Edge` es hot en el payload de nodos (memoria por arista +24 B del `BTreeMap` + 16 B de la ventana) y `in_time_range` está en el loop del traversal. Mitigación: `BTreeMap` vacío no asigna heap; la comparación de ventana son 2 comparaciones u64 por arista. Sin optimización especulativa (Regla 9: no se optimiza sin medir; no hay regresión esperada).

## Steps

### Step 1: RED — tests de compat postcard y de ventana en `Edge`
- **Archivos:** `src/node/edge.rs`
- **Acción:** escribir los tests primero: (a) buffer legacy de 5 campos (forma ACTUAL) decodifica con `properties` vacío, `valid_at_ms == created_at_ms`, `invalid_at_ms == None`; (b) roundtrip del shape nuevo preserva `properties` y ventana; (c) `is_valid_at`/`is_valid_in_range` caso borde `[valid, invalid)`; (d) `mirror` copia metadata y flipea `reverse`.
- **Verify:** `cargo nextest run -p vantadb --lib edge` → RED medido: `error[E0609]: no field properties on type edge::Edge` (+ `valid_at_ms`, `invalid_at_ms`, `is_valid_at`, `mirror`).
- **Estado:** ✅ DONE

### Step 2: GREEN mínimo — campos + constructores
- **Archivos:** `src/node/edge.rs`
- **Acción:** `properties: RelFields`, `valid_at_ms: u64`, `invalid_at_ms: Option<u64>` con `#[serde(skip)]` (el body postcard queda en 5 campos); `Deserialize` manual igual al pre-SCH-09; constructores setean `valid_at_ms = created_at_ms`; `impl Default` (weight 1.0).
- **Verify:** `cargo nextest run -p vantadb --lib edge` → passed.
- **Estado:** ✅ DONE

### Step 3: Predicados + `mirror`
- **Archivos:** `src/node/edge.rs`
- **Acción:** `is_valid_at(t)`, `is_valid_in_range(from, to)` (inclusivo, convención del `time_range`), `mirror(target)`; tests de borde.
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(edge_is_valid) or test(mirror) or test(unset_valid)'` → passed.
- **Estado:** ✅ DONE

### Step 4: `in_time_range` con ventana de validez + tests del traversal
- **Archivos:** `src/graph.rs`
- **Acción:** `in_time_range` = creación ∈ rango AND `is_valid_in_range(from,to)` con doc; test `test_bfs_temporal_window_respects_validity_window` (ventana cerrada, validez futura, invalidación retroactiva, created_at primario).
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(graph)'` → 99/99 passed.
- **Estado:** ✅ DONE

### Step 5: `EdgeRecord` + mapeo en `unified_to_record`
- **Archivos:** `src/sdk/serialization/graph_types.rs`
- **Acción:** 3 campos `#[serde(default)]` (+ `Default` derive); mapeo FieldValue→Value; test de mapeo y asserts del JSON legacy.
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(graph_types)'` → 18/18 passed (con api/add_edge).
- **Estado:** ✅ DONE

### Step 6: Par directo+reverse con `mirror` + mapeo en `restore_graph_nodes`
- **Archivos:** `src/sdk/api/graph.rs`, `src/sdk/api.rs`
- **Acción:** `add_edge`/`ensure_edge` construyen la mitad forward y derivan la reverse con `mirror`; `restore_graph_nodes` mapea `properties` (Value→FieldValue) y ventana; tests `test_add_edge_with_timestamp_persists_both_nodes` (ventana compartida) y `test_core02_collect_restore_preserves_edge_properties_and_window`.
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(core02) or test(add_edge)'` → passed.
- **Estado:** ✅ DONE

### Step 7: Literales mecánicos (compilación del workspace)
- **Archivos:** `src/accumulator.rs`, `src/gds.rs`, `src/skills.rs`, `src/sdk/builder.rs`, `src/storage/engine/tests/{ops,engine,maintenance}.rs`, `vantadb/wasm/src/lib.rs`, `tests/{sdk_serialization,proptest_serialization_roundtrip}.rs`
- **Acción:** `..Default::default()` en 20 literales `Edge`; `..Default::default()` en literales `EdgeRecord`; arb de proptest extendido con la ventana.
- **Verify:** `cargo check -p vantadb --all-targets` → exit 0; `cargo check -p vantadb-wasm` → exit 0.
- **Estado:** ✅ DONE

### Step 8: Tests de integración del grafo
- **Archivos:** `tests/core/temporal_edges.rs`
- **Acción:** `postcard_roundtrip_preserves_properties_and_validity` (StorageEngine real) y `sdk_add_edge_pair_shares_validity_window` (par directo+reverse).
- **Verify:** `cargo nextest run -p vantadb -E 'test(edge) or test(graph) or test(temporal)'` → 174/174 passed.
- **Estado:** ✅ DONE

### Step 9: Docs del wire (Regla 3)
- **Archivos:** `docs/api/EMBEDDED_SDK.md`, `docs/api/wire-schema.json`
- **Acción:** documentar los 3 campos de `EdgeRecord` y declararlos en el schema (no required).
- **Verify:** `cargo nextest run -p vantadb --test sdk_serialization -E 'test(wire)'` → 3/3 passed; `pwsh scripts/validate-docs-coverage.ps1` → 0 gaps.
- **Estado:** ✅ DONE

### Step 10: Contenedor versionado (Gate D resuelto por el owner → opción A)
- **Archivos:** `src/node/edge.rs`, `src/node/unified.rs`, `src/node/mod.rs`, `src/storage/ops.rs`, `src/storage/engine/insert.rs`
- **Acción:** `EdgeExt` (magic `b"SCH9"`, version 2, entradas por índice) al final de `NodeMetadata` y `UnifiedNode`; mirrors owned/borrowed con `#[serde(default)]`; `NodeMetadataBorrowed` compartido por el write path (FIND-1060); tests de payload legacy anidado, roundtrip v2 y JSON.
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(edge) or test(unified) or test(node_metadata) or test(legacy)'` → 93/93 passed.
- **Estado:** ✅ DONE

### Step 11: Verify full + review + commit
- **Archivos:** task file + plan file + `docs/dev/Backlog.md` + `docs/dev/avance/`
- **Acción:** fmt/clippy/contrato/suite/docs-coverage; review P2-01 por agente distinto sobre el diff final (segunda ronda, contexto fresco); commit local con `git-commit-isolated.ps1`; bookkeeping.
- **Verify:** contrato completo ✅
- **Estado:** ⬜ PENDING

## Context Save Point

- Contrato: `cargo nextest run -p vantadb -E 'test(edge) or test(graph) or test(temporal)'` → **183 passed, 0 failed** (secuencia: baseline 163 → ronda 1: 174 → fixes ronda 1: 182 → fixes ronda 2: 183).
- `cargo check -p vantadb --all-targets` ✅ · `cargo check -p vantadb-wasm` ✅ · `cargo fmt --check` ✅ · `cargo clippy -p vantadb --all-targets -- -D warnings` ✅ · `validate-docs-coverage` 0 gaps ✅ · suite completa `-p vantadb` final: **3557 passed, 4 skipped, 0 failed** (incluye `compat_v090` 9/9 sobre el fixture real v0.9.0).
- RED documentado: error de compilación E0609/E0599 por campos y métodos inexistentes; GREEN: tests de edge/unified/NodeMetadata 95/95.
- Gate D resuelto por el owner: body de `Edge` congelado + `EdgeExt` v2 al final de los contenedores. Reviewer round 1: ❌ changes-required (Critical on-disk) → corregido; falta la ronda 2 sobre el diff final.

## Dependencias
- ADR-0046: ✅ aceptado (`accepted`, firmado 2026-09-28) — §D1c es la frontera de esta tarea.
- SCH-01 / SCH-03: cerradas; no se depende de su código (SCH-03 hizo `valid_window` sobre `MemoryRecord`, no `Edge`).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (sesión fresca `ses_d5f5cdb79ffeEwLv1VBmX01mQu`; tier adversarial: el diff toca `src/node/**`, `src/sdk/**` y wire postcard)
- **Premisa (H-07):** confirmada — re-ejecutada por el revisor: `rg -n "pub struct Edge" src/node/edge.rs` en HEAD → `:9` (working tree `:12`, desplazado); `rg -n "properties|valid_at|invalid_at" src/node/edge.rs src/graph.rs` en HEAD → 0 hits (exit 1) y en el working tree → 96 líneas (no-cero BY DESIGN).
- **Enfoque:** aceptado con reservas: `in_time_range` mantiene `created_at_ms` como filtro primario y suma la intersección (legacy idéntico); `mirror` en `add_edge`; `EdgeRecord` con defaults y mapeo total. Rechazado: extender la forma postcard de `Edge` en contenedores anidados.
- **Cómo se probó:** el revisor re-ejecutó el contrato (174/174), wire parity (3/3), fmt y `cargo check -p vantadb-wasm`; compiló un repro contra `target\debug\libvantadb.rlib` con el layout real de `NodeMetadata`.
- **Hallazgos:** ❌ **Critical 1** (BLOQUEO, § BLOQUEO): lectura on-disk rota en contenedores anidados. ⚠️ **Required 2:** `ensure_edge_locked` caso B (reverse pre-existe, forward falta) no comparte ventana/created_at entre mitades — fix al reanudar. **Optional:** `is_valid_in_range` devuelve `true` para ventanas invertidas (`valid > invalid`) — endurecer al reanudar. **Nits:** `#[serde(default)]` inerte en campos de un `Deserialize` manual (documentarlo); el test de 4 campos no afirma los 3 defaults nuevos; `arb_edge_record` no genera `properties` no vacías.
- **Veredicto:** ❌ cambios requeridos (Gate D disparado por el wire on-disk) → **ronda 2 (post-decisión A):** ❌ REQUEST CHANGES con 1 Critical (intra-doc links privados rompen `cargo doc -D warnings` del gate docs-gates), 1 Required (el test "legacy" de `UnifiedNode` serializaba con el writer nuevo, sin probar bytes v1 reales), 3 Optional (seed `.proptest-regressions` obsoleto, test forward-only de `ensure_edge`, mirrors TS/WASM de `EdgeRecord`) y nits (required del schema, comentario de insert.rs, claims numéricos del task file). **Todos corregidos** salvo los mirrors TS/WASM (deferral declarado: superficie de bindings fuera de la tarea) → ronda 3 de verificación del mismo reviewer.

## Notas
- La fila del Backlog dice "Tipo: implementación breaking"; el ADR-0046 §D1c la ancla al envelope v2: **no hay segundo breaking de schema** (los campos son aditivos con defaults). Lo "breaking" es la forma del struct Rust (campo nuevo en literal exhaustivo) y la forma postcard extendida, ambos tolerados por el deserializer manual.
- `src/sdk/api/graph.rs` está fuera de la zona exclusiva nominal pero es el ÚNICO sitio donde nace el par directo+reverse y donde se reconstruye `Edge` desde `EdgeRecord`; se toca de forma mínima (par + restore) para cumplir la aceptación "copiando la ventana al par directo+reverse" y el roundtrip del DoD.
- `in_time_range` conserva el nombre: filtra por tiempo de creación (transaction time) y ahora exige además que la ventana de validez intersecte el rango; se documenta en el mismo sitio.
- **BLOQUEO:** el cambio actual NO es commitable: extiende la forma postcard de `Edge` y rompe la lectura de `NodeMetadata`/`UnifiedNode` existentes (ver § BLOQUEO). Decisión pendiente de Arch/Engine.
- **Review P2-01 resuelto (rondas 1-3, veredicto final APPROVE):** mitades reconciliadas en `ensure_edge_locked` (ambos casos, con tests); ventana invertida en `is_valid_in_range`; asserts de defaults en el test legacy de 4 campos; `#[serde(default)]` ya no aplica a los campos nuevos (viajan en el trailer `EdgeExt`); `arb_edge_record` no genera `properties` no vacías (límite pre-existente de precisión f64 en JSON, cubierto por unit test aparte).
- El mirror TS (`vantadb/ts/src/types.ts`) y el restore WASM no exponen los 3 campos nuevos: superficie de bindings fuera de esta tarea (el wire JSON del SDK ya los documenta).
