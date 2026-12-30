---
title: "MEMG-22: Procedencia multi-fuente por campo (property_sources)"
kind: task
status: completed
description: "Añade `property_sources: BTreeMap<String, String>` a `MemoryRecord` y `MemoryExportLine` (`serde default`), persistencia en `__vanta_property_sources` (reservado) con cotas, wire v2 retrocompatible y unión determinista solo en `MergeDecision::Store` (B6-A1 Opción B)."
---

# MEMG-22: Procedencia multi-fuente por campo (`property_sources`)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-06-residuales-y-docs.md` (Batch 6, Wave 0, Task 3)
- **Fuente:** `docs/dev/Backlog.md` (`MEMG-22`), decisión del owner **B6-A1 (Opción B)**
- **Tier:** Adversarial (waiver **B6-A4** autorizado por el owner)
- **Estado:** ✅ COMPLETED
- **Archivos modificados (esta tarea):**
  - `src/sdk/types/record.rs`
  - `src/sdk/serialization/mod.rs`
  - `src/sdk/api/memory.rs`
  - `src/sdk/version_history.rs`
  - `docs/api/MEMORY_INTERCHANGE_FORMAT.md`
  - `tests/api/public-api.txt` (regenerado en Ronda 1; no modificado en Ronda 2)
  - `tests/memory_export_import.rs`
  - `tests/memory_graph_lineage.rs`
  - `tests/snapshots/query_result_advanced__list_page_last_page.snap`
  - `tests/snapshots/query_result_advanced__list_page_multi_page.snap`
  - `tests/snapshots/query_result_advanced__search_hit_superseded_chain.snap`
  - `tests/snapshots/query_result_advanced__search_hit_with_explanation.snap`
  - `tests/snapshots/query_result_basic__list_page_with_records.snap`
  - `tests/snapshots/query_result_basic__search_hit_basic.snap`
  - `docs/dev/tasks/MEMG-22.md`
- **No tocados:** `src/sdk/merge.rs` (fingerprint `payload + metadata` y contrato no-write intactos), `docs/dev/Backlog.md`, `docs/dev/Backlog-negocio.md`, `docs/dev/plans/**`, `docs/pipeline-state.json`, `.opencode/`

## Impacto mapeado (Regla 0)

- **Archivos leídos:**
  - `docs/dev/plans/2026-12-21-batch-06-residuales-y-docs.md` (Task 3: MEMG-22)
  - `src/sdk/types/record.rs` (`:1-75`, `:445-620`, `:615-780`, `:800-960`, `:1215-1265`)
  - `src/sdk/serialization/mod.rs` (`:1-80`, `:140-310`, `:410-510`, `:510-990`, `:1050-1200`, `:2005-2045`, `:2115-2155`)
  - `src/sdk/serialization/impl_export.rs` (`:448-485`)
  - `src/sdk/api/memory.rs` (`:1-35`, `:45-115`, `:1800-1835`, `:2350-2385`, `:3160-3470`, `:5800-5900`)
  - `src/sdk/merge.rs` (`:1-160`)
  - `src/sdk/version_history.rs` (`:195-270`, `:625-665`)
  - `src/sdk/importers/mod.rs` (`:310-355`)
  - `src/sdk/mod.rs` (`:25-57`)
  - `src/attestation.rs` (`:1430-1475`)
  - `docs/api/MEMORY_INTERCHANGE_FORMAT.md` (`:1-359`)
  - `tests/memory_multi_writer.rs` (`:1-337`)
  - `tests/memory_export_import.rs` (`:1-80`, `:450-525`)
  - `tests/memory_graph_lineage.rs` (`:1-100`, `:480-572`)
  - `.config/nextest.toml` (`:1-217`)
- **Referencias entrantes y salientes (vía `graphify` + `rg`):**
  - `MemoryRecord` (`src/sdk/types/record.rs:448`): `vanta-memory/src/core/abstractions/types.rs:80` es un struct independiente (no afectado).
  - `MemoryExportLine` (`src/sdk/types/record.rs:829`): usado por `export_line_from_record`, `record_from_export_line`, `src/sdk/importers/mod.rs:318` (usa `..Default::default()`), `src/sdk/serialization/impl_export.rs:353,840,876`, `vantadb-mcp/src/handlers/tools.rs:3715,3808`.
  - `validate_property_sources` (`src/sdk/serialization/mod.rs`): `pub(crate)`, invocado en `record_from_export_line`, `put_record_exact_admitted` y `merge_record_inner`.
  - `memory_record_to_node_owned` (`src/sdk/serialization/mod.rs:688`): invocado por `insert_one_internal`, `put_batch_inner`, `forget`, `put_record_exact_admitted`, `supersede`, `reinforce`, `quarantine_apply`, `quarantine_promote`, tests.
  - `memory_record_from_node_inner` (`src/sdk/serialization/mod.rs:554`): invocado por `record_from_node` y `memory_record_from_node_include_expired`.
  - `merge_record_inner` (`src/sdk/api/memory.rs`): invocado únicamente por `Embedded::merge_record`.
  - `From<SnapshotRecord>` y `From<SnapshotRecordV1>` en `src/sdk/version_history.rs:200,235`: literales completos sin `..Default::default()`, más 3 literales en tests unitarios (`src/sdk/serialization/mod.rs:2010,2119`, `src/sdk/version_history.rs:630`) y 2 en producción (`src/sdk/api/memory.rs:1806,2356`).
  - Golden de API pública: `tests/api/public-api.txt` (gate `tests/api/public_api.rs`).
  - Snapshots `insta` que serializan `Debug` de `MemoryRecord`: 6 archivos bajo `tests/snapshots/` actualizados con `property_sources: {}` (y `assertion_line:` emitido por `insta 1.49.0`).
- **Veredicto impacto:** medio — cambio aditivo en `MemoryRecord` y `MemoryExportLine` (`#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]`), retrocompatible en JSONL v2 (exports sin `property_sources` omiten la clave) y en nodo (`__vanta_property_sources` solo se escribe si no está vacío); validado por cotas en los límites de escritura/importación; sin cambios al fingerprint de merge (`payload + metadata`) ni escrituras en `StaleRejected` / `AlreadyCurrent`.

## Contrato y verificación literal (Ronda 2)

Comandos ejecutados:

```text
cargo fmt --check
cargo clippy -p vantadb --all-targets -- -D warnings
cargo nextest run --profile audit --ignore-default-filter -p vantadb --test memory_api --test memory_export_import --test memory_graph_lineage --test memory_multi_writer --test sdk_serialization --test query_result_basic --test query_result_advanced --build-jobs 2
cargo nextest run --profile audit -p vantadb --lib -E 'test(record_from_export_line) or test(memory_record_v2_fields) or test(postcard_roundtrip_with_vector_sparse_metadata) or test(resolve_merge) or test(merge_record_over_expired)' --build-jobs 2
cargo nextest run --profile audit -p vantadb --test public_api --run-ignored all --build-jobs 2
```

Salida literal:

```text
FMT_EXIT=0
    Checking vantadb v0.10.0 (C:\Users\Eros\VantaDB Proyect\VantaDB)
    Finished `dev` profile [optimized] target(s) in 1.87s
CLIPPY_EXIT=0
     Summary [  17.239s] 95 tests run: 95 passed, 0 skipped
INTEG_EXIT=0
     Summary [   0.159s] 18 tests run: 18 passed, 3209 skipped
UNIT_EXIT=0
     Summary [  10.504s] 9 tests run: 9 passed, 0 skipped
PUBAPI_EXIT=0
FreeGB: 7.72
```

Nota sobre `profile.audit` y `.config/nextest.toml`: `memory_api` y `memory_export_import` están excluidos del `default-filter` de `[profile.default]`, por lo que la corrida final usó `--ignore-default-filter` para ejecutar las 7 suites completas (95/95, 0 skipped).

## Invariantes y límites declarados

- **Unión estrictamente en `MergeDecision::Store` (`src/sdk/api/memory.rs`):** `AlreadyCurrent` y `StaleRejected` obedecen estrictamente el contrato no-write de `src/sdk/merge.rs:90-95` — no mutan `property_sources`, no incrementan `version` y no consumen cuota/WAL/HNSW (impide *provenance spoofing* por escritores stale o iguales). En `MergeDecision::Store` con `Some(prev)`, el ganador (`incoming`) prevalece en conflictos de clave y hereda claves no conflictivas de `prev`.
- **Cotas de validación (`validate_property_sources` en `src/sdk/serialization/mod.rs`):** máximo `256` entradas, máximo `256` bytes por clave, máximo `1024` bytes por valor, prohibidas claves vacías y bytes `\0` en claves o valores (`Error::Validation`, mismo contrato que `validate_metadata`). Invocado en `record_from_export_line`, `put_record_exact_admitted` y `merge_record_inner`.
- **Lectura tolerante (`get_property_sources_field`):** `None` devuelve `BTreeMap::new()` en silencio; `Some(Value::String(_))` con JSON inválido registra `tracing::warn!` y devuelve vacío; cualquier otro tipo (`Some(other)`) registra `tracing::warn!` y devuelve vacío.
- **`SnapshotRecord` V2 postcard congelado (`src/sdk/version_history.rs`):** postcard decodifica structs como tuplas de longitud fija, por lo que NO se añade `property_sources` a `SnapshotRecord` (evita romper lectura de snapshots V2 existentes en disco). `property_sources` se conserva en el registro vivo tras `supersede`, pero no en el snapshot histórico hasta un futuro formato versionado.
- **`put` / `put_batch` con `MemoryInput`:** inicializan `property_sources: BTreeMap::new()` para no atribuir provenance antigua a un payload reescrito por un `MemoryInput` sin `property_sources`. `supersede`, `reinforce`, `quarantine_apply`, `quarantine_promote` y `forget` preservan `property_sources` al mutar el registro existente.
- **`import_records`:** los fallos de validación por registro incrementan `ImportReport::errors` y no persisten el registro inválido (sin abortar el lote).

## Steps

1. **Tipos y helpers (`src/sdk/types/record.rs`)** — ✅ añadido `pub property_sources: BTreeMap<String, String>` (`#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]`) en `MemoryRecord` y `MemoryExportLine`, actualizados ambos `impl Default`, y añadidos `track_property_source`, `with_property_source` y `property_source` en `MemoryRecord`.
2. **Serialización, validación y export/import (`src/sdk/serialization/mod.rs`)** — ✅ añadido `pub const FIELD_PROPERTY_SOURCES: &str = "__vanta_property_sources"`, incluido en `RESERVED_FIELDS`, `validate_property_sources` (cotas 256/256/1024, no vacío, sin `\0`), `get_property_sources_field` con separación explícita `None` vs `Some(other)` + `tracing::warn!`, `memory_record_to_node_owned` con `match` + `tracing::warn!` sin `.expect()`, y cableado en `export_line_from_record` / `record_from_export_line`.
3. **Merge estricto `Store`-only (`src/sdk/api/memory.rs`)** — ✅ eliminados `merge_missing_property_sources` y las escrituras en `KeepExisting`/`Unchanged`; validaciones `validate_property_sources` en `put_record_exact_admitted` y `merge_record_inner`; unión determinista únicamente en `MergeDecision::Store`.
4. **Snapshots históricos (`src/sdk/version_history.rs`)** — ✅ `SnapshotRecord` V2 postcard intacto; comentario explícito en `From<SnapshotRecord> for MemoryRecord`.
5. **Auditoría de literales** — ✅ actualizados `src/sdk/api/memory.rs:1806,2356`, `src/sdk/version_history.rs:200,235,630` y `src/sdk/serialization/mod.rs:2010,2119`.
6. **Documentación (`docs/api/MEMORY_INTERCHANGE_FORMAT.md`)** — ✅ documentados `property_sources`, `__vanta_property_sources`, `#[serde(default)]` / omisión cuando vacío y normalización v1.
7. **Tests y snapshots** — ✅ cubiertos: round-trip persist/get, export/import v2 (incl. omisión vacío y línea v2 heredada sin campo), JSON corrupto y tipo no-string corrupto (`FieldValue::Int`), normalización v1, rechazo de `__vanta_property_sources` en `metadata` vía `put` y `merge_record`, cotas (`>256` entradas, clave vacía, `\0` en clave/valor, clave `>256` B, valor `>1024` B) en `record_from_export_line`, `import_records` y `merge_record`, unión en `Store`, no-write estricto en `KeepExisting` y `Unchanged`, y `supersede` preservando `property_sources` en registro vivo. Actualizados 6 snapshots `insta` en `tests/snapshots/`.
8. **Verificación final Ronda 2** — ✅ `FMT_EXIT=0`, `CLIPPY_EXIT=0`, `INTEG_EXIT=0` (95/95), `UNIT_EXIT=0` (18/18), `PUBAPI_EXIT=0` (9/9), `C:` con `7.72 GB` libres (> 4 GB).

## Review

- **Tier:** Adversarial (waiver B6-A4 autorizado por owner)
- **Modo:** `degraded` (subagente `research` independiente en contexto fresco, waiver `B6-A4`)
- **Revisor:** `P2-01 Adversarial Reviewer MEMG-22` (`e7fa4520-dc67-4dc7-9973-16cfb5a5bdb4`)
- **Estado:** ✅ APPROVE (Ronda 2)
- **Veredicto:** APPROVE
- **Commit:** `c300a7be5` (local, sin push) · drift previo `public-api.txt` aislado en `c8b5b720f`
- **Hallazgos:**
  - **Ronda 2 — todos cerrados:** (1) unión movida estrictamente a `MergeDecision::Store` y `merge_missing_property_sources` eliminado; (2) `validate_property_sources` añadido con cotas e invocado en `record_from_export_line`, `put_record_exact_admitted` y `merge_record_inner`; (3) comentario de `SnapshotRecord` V2 postcard congelado en `src/sdk/version_history.rs`; (4) `get_property_sources_field` distingue `None` de `Some(other)` con warning; (5) tests borde completos y salidas literales + filtro exacto registrados.
  - **Residuales no bloqueantes (BAJA/INFO):** overflow cerrado cuando `|prev ∪ incoming| > 256` en `Store`; `value_type = ?other` en warning; precisión menor en doc comment de `record.rs:525-526`.
  - **Drift pre-existente en `tests/api/public-api.txt`:** aislado en commit preparatorio separado (+69/-6 de `HEAD`); el commit de `MEMG-22` contiene únicamente sus +9 líneas aditivas.
