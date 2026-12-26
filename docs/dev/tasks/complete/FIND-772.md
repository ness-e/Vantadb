---
title: "FIND-772 - backfill de linaje: los records escritos antes del fix no ganan aristas hasta reescribirse"
kind: task
status: completed
description: "Censo read-only de linaje declarado vs aristas materializadas (`lineage_audit --json`) y un pase único idempotente de backfill en `l1_writer`, o la decisión escrita de no hacerlo con la medición en mano"
tags: [vantadb, vanta-memory, graph, lineage]
---

# FIND-772 - backfill de linaje

Origen: `ADR-0066` D8 (deuda consciente: "records written before the fix get
their lineage edges only when they are rewritten. There is no backfill pass,
and its cost is not measured"). Plan:
[2026-12-16-backlog-codigo-workspace-4](../../plans/2026-12-16-backlog-codigo-workspace-4.md)
Task 16. Prerequisito: FIND-756 (resuelta en `5a206d93f`).

## Premisa (medida)

Las aristas `derived_from` se crean **sólo en el write path**
(`scene_index.rs:238-254`, `persona_generator.rs:481-512`,
`profile_sync.rs:177-192`, `l1_writer.rs:822-844`, batch `:552-583`, vía
`ontology/mod.rs:274-331`). No hay backfill: `rg backfill` en `*.rs` sólo
encuentra migración de schema y un barrido L0→cola. Quedan sin aristas los
records escritos antes de `5a206d93f` (2026-12-06) y los que evitan los 6
sitios (`memory_put` directo, import, early-return de
`sync_persona_to_scope` cuando el body no cambió, `profile_sync.rs:140-149`).

La procedencia **sí** está persistida en metadata (`scene_index.rs:212-221`,
`persona_generator.rs:455-464`, `profile_sync.rs:157-166`; L1: metadata
`source_episode_ids` + payload `source_message_ids`), así que el linaje es
reconstruible sin LLM.

**Medición:** ver `## Medición` al pie (se re-ejecuta en el cierre).

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | pipeline L1/L2/L3 (`apply_dedup_batch`, `write_scene_block`, `write_persona`, `sync_persona_to_scope`) |
| Callees | `vantadb::sdk::{Embedded, MemoryListOptions, MemoryRecord, memory_node_id}`, `ontology::ensure_lineage_edge` |
| Implicaciones | Aditivo: no cambia firmas existentes ni el formato on-disk. El pase escribe aristas (nodos y edges ya soportados). Coste O(records × fuentes) bajo el lock global del engine, sólo en el pase explícito, nunca en reads. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vanta-memory/src/core/record/l1_writer.rs`,
  `vanta-memory/src/core/scene/scene_index.rs` (180-279),
  `vanta-memory/src/core/profile/profile_sync.rs` (120-219),
  `vanta-memory/src/core/ontology/mod.rs` (144-331, vía codegraph),
  `vanta-memory/src/core/conversation/consolidation.rs` (90-179),
  `vanta-memory/src/core/record/mod.rs`, `vanta-memory/src/lib.rs`,
  `vanta-memory/tests/lineage_graph.rs` (completo),
  `docs/dev/tasks/complete/FIND-756.md` (120 L),
  `src/sdk/types/record.rs` (MemoryInput/MemoryRecord/MemoryListOptions),
  `src/sdk/serialization/graph_types.rs` (EdgeRecord/NodeRecord).
- **Archivos referenciados hacia dentro:** `l1_writer` importa
  `ontology::ensure_lineage_edge`, `l1_reader::l1_namespace`,
  `conversation::sanitize_key`, `prompts::l1_extraction`, `lifecycle`.
- **Archivos que referencian a los editados:** `record/mod.rs` re-exporta de
  `l1_writer` (no lo edito: el ejemplo usa `vanta_memory::core::record::l1_writer::*`
  directo); `tests/lineage_graph.rs` consume `put_record`, `apply_dedup_batch`,
  `scene`, `persona`, `profile`.
- **Veredicto impacto:** bajo. Cambio aditivo (tipos + 2 funciones nuevas) en
  `l1_writer.rs`, un ejemplo nuevo y tests. Nada de lo existente cambia de
  firma ni de comportamiento.

## Contrato

"`cargo nextest run -p vanta-memory --test lineage_graph` pasa (incluye
`test(backfill)`), `cargo clippy -p vanta-memory --all-targets -- -D warnings`
y `cargo fmt --check` verdes; `cargo run -p vanta-memory --example
lineage_audit -- --db <path> --json` emite `{records, with_derived, without,
by_namespace}` y el pase de backfill es idempotente (2ª corrida crea 0
aristas)."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde vive el pase | A: `l1_writer.rs` (zona, reusa `ensure_lineage_edge`/`sanitize_key`/`provenance_ids`) / B: sólo en el ejemplo (duplica el guard check-then-act, D7) | A | ✅ decidido-por-evidencia: `ensure_lineage_edge` es `pub(crate)` (`ontology/mod.rs:274`) y el ejemplo es otro crate |
| 2 | Semántica de "declarado" | A: unión de `derived_from` (campo v2 + metadata) + `source_episode_ids` + payload `source_message_ids`, dedup / B: sólo metadata `derived_from` | A | ✅ decidido-por-evidencia: el batch L1 no escribe metadata de procedencia (`record_input:711-778` copia `record.metadata`, que suele ser Null) |
| 3 | Pase escribe al leer | A: no, sólo pase explícito / B: backfill perezoso en recall/MCP | A | ✅ decidido-por-evidencia: reads de recall corren bajo lock global (plan #8, pre-mortem) |
| 4 | Idempotencia | A: `ensure_lineage_edge` (chequea arista forward, `:313-323`) / B: check propio en el ejemplo | A | ✅ decidido-por-evidencia: mismo guard que el write path |
| 5 | Padres en namespace sin sesión (`profile/…`) | A: índice `key → node` de los `l1/*` construido on-demand, enlazar sólo si hay match único / B: enlazar a todos los homónimos | A | ✅ decidido-por-evidencia: B cruza sesiones |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** ningún read de recall/MCP escribe; una sola
  corrida del pase explícito a la vez (check-then-act de `ensure_lineage_edge`
  no es atómico: escritor único vía `.vanta.lock`); un padre `Hard`-forgotten se
  salta sin inventar nodo ni panic.
- **Comandos de verificación:** `cargo nextest run -p vanta-memory --test
  lineage_graph`; `cargo clippy -p vanta-memory --all-targets -- -D warnings`;
  `cargo fmt --check`.
- **Deuda pendiente:** el pase no deduplica aristas duplicadas pre-existentes
  (`duplicated` en el audit sólo las cuenta); no corre en reads por diseño.

## Steps

### Step 1: censo read-only (tipos + `audit_lineage`)
- **Archivos:** `vanta-memory/src/core/record/l1_writer.rs`
- **Acción:** `NamespaceLineage`/`LineageAudit` (Serialize), `declared_parents`, `forward_derived_targets`, `list_namespace_records`, `audit_lineage`.
- **Verify:** `cargo check -p vanta-memory`
- **Estado:** ✅ COMPLETED

### Step 2: pase único idempotente (`backfill_lineage`)
- **Archivos:** `vanta-memory/src/core/record/l1_writer.rs`
- **Acción:** `LineageBackfillReport` + `backfill_lineage` reusando `ensure_lineage_edge`; índice `l1` on-demand (`l1_index_cached`) para records sin sesión.
- **Verify:** `cargo check -p vanta-memory`
- **Estado:** ✅ COMPLETED

### Step 3: ejemplo `lineage_audit` + medición real
- **Archivos:** `vanta-memory/examples/lineage_audit.rs`
- **Acción:** CLI `--db <path> --json [--backfill]`; audit antes, backfill opcional, audit después.
- **Verify:** `cargo run -p vanta-memory --example lineage_audit -- --db <path> --json`
- **Estado:** ✅ COMPLETED

### Step 4: tests de idempotencia y skip
- **Archivos:** `vanta-memory/tests/lineage_graph.rs`
- **Acción:** `backfill_links_legacy_records_idempotently` (audit without=1 → backfill → without=0 → 2ª corrida crea 0), `backfill_skips_hard_forgotten_parent`.
- **Verify:** `cargo nextest run -p vanta-memory --test lineage_graph -E 'test(backfill)'`
- **Estado:** ✅ COMPLETED

## Medición

Comandos y salida al cerrar:

1. **Universo real** (`lineage_audit --json`, read-only sobre copia de `~/.vantadb`
   porque el server MCP lo tiene en lock exclusivo, 2026-12-16; y sobre las 10
   DB locales restantes, en repos hermanos bajo `C:\Users\Eros\VantaDB Proyect\`
   (`prueba/`, `develop-desktop/`) o del workspace):
   `~/.vantadb` → `records=19 declared=0 with_derived=0 partial=0 without=0
   unlinkable=0 duplicated=0 unresolved_parents=0`;
   `.vantadb-mcp`, `db`, `vantadb_data`, `prueba/*`, `desktop/dev-data`,
   `desktop/src-tauri/vantadb-local`, `vantadb/ts/test_perf_15_16_db_*` → 0-2 records,
   `0 declared parents` en todas. Ninguna DB local tiene el hueco: el linaje no
   está declarado en ninguna.
2. **Coste a volumen, reproducible desde el repo:**
   `cargo run -p vanta-memory --example lineage_audit -- --probe 2000` →
   `audit 23,9 ms · backfill 255,4 ms (1 999 aristas) · 2ª pasada 26,1 ms con
   0 aristas creadas · audit post 19,3 ms (without=0 duplicated=0)`.
   ≈128 µs/arista, lineal; 1 M de aristas ≈ 2 min.
3. `cargo nextest run -p vanta-memory --test lineage_graph` → **14/14**
   (9 previos + 5 de backfill/audit).
4. `cargo nextest run -p vanta-memory` → 812/812 (2 skipped por feature).
5. `cargo clippy -p vanta-memory --all-targets -- -D warnings` → limpio ·
   `rustfmt --edition 2021 --check` sobre los 3 archivos tocados → limpio.

**Decisión (con la medición en mano):** se implementa el pase: el universo
local no tiene nada que migrar, pero el coste medido es lineal y barato
(≈128 µs/arista), y el ejemplo deja la decisión por-DB en manos del operador.
No se hace backfill perezoso en reads (escribiría bajo el lock global en
recall/MCP).

## Deuda técnica (Regla 6)

Sin deuda.

## Definition of Done (multi-nivel)

| Nivel | Gate |
|-------|------|
| Task | contrato + fmt/clippy/nextest del crate |
| Commit | atómico, convencional, índice aislado |
| Release | N/A (no release) |

## Review (GATE - agente distinto, P2-01)

- **Revisor:** vanta-review (sesión de subagente, contexto fresco; modelo fallback
  `opencode-go/subq-savant-1.4-free` tras agotarse la cuota del pin
  `opencode/deepseek-v4.1-flash-free` → **review de independencia degradada en
  modelo, contexto independiente**; reintento único documentado).
- **Premisa (H-07):** confirmada por el revisor con `git grep -E "fn
  backfill_lineage|audit_lineage" HEAD -- vanta-memory/src` → vacío antes; hoy
  `l1_writer.rs:1028,1133`. Y re-ejecutó la medición: `lineage_audit --db
  %TEMP%\find772-live-copy --json` → 19 records, todos los contadores 0.
- **Enfoque:** aprobado. Reusa `ensure_lineage_edge` (sin reimplementar el
  guard), el ejemplo es read-only por default y la decisión de no escribir en
  reads está documentada.
- **Cómo se probó:** el revisor corrió `lineage_graph` (14/14, "none vacuous:
  each asserts a state a no-op/buggy pass would fail"), `vanta-memory` completo
  (812 passed, 2 skipped), clippy, rustfmt y el probe `--probe 2000`.
- **Checklist anti-hábitos tóxicos:** sin hallazgos de hábitos; sí encontró 2
  defectos de diseño reales en la primera ronda, arreglados y re-revisados.
- **Ronda 1 (❌ changes-required) → arreglos:**
  1. `source_message_ids` podía ser turnos L0 → gap eterno. Ahora `unlinkable`/
     `unresolved_parents` separan lo by-design del hueco real.
  2. persona → scene invisible y `duplicated` falso positivo. Ahora
     `source_scene_names` se declara (`ParentKind::Scene`) y se resuelve en
     `scene/<session>`.
  3. (opcional) errores de `get_node` tragados → ahora se propagan.
  4. (opcional) `triplets/` excluido con razón documentada.
  5. (opcional) probe de coste ahora reproducible: `--probe <n>`.
- **Techo declarado (opcional no aplicado):** `duplicated` compara
  `edges > resolvable`, así que una arista colgante (padre `Hard`-forgotten con
  media arista viva) puede contarse como duplicada sin serlo: sólo
  sobre-reporta, nunca esconde duplicados reales.
- **Veredicto:** ✅ approve.

## Notas

- **El pase**: `backfill_lineage` reusa el guard del write path
  (`ensure_lineage_edge`), no lo reimplementa; el ejemplo sólo orquesta.
- **No en reads:** el backfill es un pase explícito (`--backfill`, escritor
  único). Un read de recall/MCP que escriba aristas lo haría bajo el lock
  global del engine (pre-mortem del plan).
- **Padres de persona con scope**: `profile/…` no lleva sesión, así que se
  resuelve por índice `key → nodo` de los `l1/*` y sólo con homónimo único;
  con 2+ candidatos se salta (enlazar a todos cruzaría sesiones).
- **Duplicadas pre-existentes**: el audit las cuenta (`duplicated`), el pase
  no las borra (fuera de contrato; D7 se cerró en FIND-756). Techo declarado:
  una arista colgante puede contarse como duplicada (sólo sobre-reporta).
- **Live DB no medible in-place**: `~/.vantadb` está en lock exclusivo del
  server MCP; se midió una copia en read-only (mismos bytes en el momento del
  copiado). La copia no se abre en modo escritura: al ser un snapshot en caliente
  el WAL queda con cola truncada y la recuperación aborta (correcto: no perder
  datos). El pase se valida en tests y en el probe, no sobre la copia.
- **Review P2-01:** ver §Review (agente distinto).
