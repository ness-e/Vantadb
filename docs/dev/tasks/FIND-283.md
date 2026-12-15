---
title: "FIND-283: BM25 sobre payload JSON — revisar el campo indexado (calidad del recall híbrido)"
kind: task
description: "Completado = el text arm indexa el contenido del payload JSON (campo content), no el ruido estructural: mismo content con distinto ruido da las mismas terms/doc_len/postings, sin postings huérfanos, con TEXT_INDEX_SCHEMA_VERSION bumpeada y rebuild declarado."
---

# FIND-283: BM25 sobre payload JSON — revisar el campo indexado (calidad del recall híbrido)

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md](../plans/2026-12-15-backlog-codigo-workspace-3.md) (Task 5)
- **Fuente:** plan file Task 5 · Backlog `FIND-283` · origen MEMG-11 (Low aceptado, `docs/dev/tasks/closed/MEMG-11.md:218`)
- **Esfuerzo:** 🟢 2-3h
- **Prioridad:** 🟡 Media
- **Tipo:** Rust
- **Turns estimados:** 8
- **Medición:** `rg -n 'record_terms|posting_put_ops' src/sdk/serialization/impl_text_index.rs` → `272: record_terms(&previous.payload)`, `299: record_terms(&current.payload)`, `300: posting_put_ops(… &current.payload …)` (hoy el text index tokeniza el payload JSON entero)
- **Creado:** 2026-12-15T00:00
- **last-synced:** 2026-12-15T00:00
- **Estado (task status):** ⏳ IN PROGRESS
  - Steps de implementación ✅; falta el review P2-01 **independiente** (subagentes sin quota en este entorno) para poder marcar COMPLETED.
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución restantes (review externo pendiente, no es step de código)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/sdk/serialization/impl_text_index.rs` (`:136-139`, `:272-315`, `:444-490`), `src/sdk/serialization/impl_index.rs` (`:318-380` batch), `src/sdk/serialization/impl_rebuild.rs` (`:161`, `:263`), `src/sdk/api/memory.rs` (`:3902` purge), `src/attestation.rs:311`, `src/backends/kv_crypto.rs:881`, `src/sdk/search/lexical.rs` (BM25 read), `src/sdk/search/text_index.rs` (`ensure_text_index_query_ready`) |
| Callees | `src/tokenizer.rs` (advanced), `src/backend.rs` (`BackendPartition`/`BackendWriteOp`), `src/node.rs`, `serde_json`/`postcard` |
| Implicaciones | Cambia el texto indexado por registro (postings, `doc_len`, `df`, `total_doc_len`) → `TEXT_INDEX_SCHEMA_VERSION` bump + rebuild. NO cambia el payload almacenado ni la clave del índice (markers `v4`/`v5` intactos), NO cambia la query side, NO toca el sparse/derived index. Afecta tests de `text_index` que fijan `schema_version` (`text_index.rs:1533-1553`). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/text_index.rs` (1554 L), `src/sdk/serialization/impl_text_index.rs` (728 L), `src/sdk/search/text_index.rs` (75 L), `vanta-memory/tests/recall_core_hybrid.rs` (369 L), `.opencode/rules/indexes.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/clean-code-clean-architecture.md` Apéndice V
- **Archivos referenciados hacia dentro (imports/deps):** `src/backend.rs` (`BackendPartition::TextIndex`, `BackendWriteOp`), `src/tokenizer.rs` (`tokenize_advanced*`), `src/node.rs` (`UnifiedNode`), `src/error.rs`
- **Archivos que referencian a los editados (referencias entrantes):** `rg 'record_terms|posting_put_ops|posting_delete_ops|unique_tokens|posting_count|doc_stats_put_op' src vanta-memory` → 29 hits en 7 archivos (listados en Blast Radius)
- **Veredicto impacto:** medio — el payload almacenado y las claves no cambian; el contenido derivado (postings/stats) sí → índice viejo declarado stale, rebuild obligatorio y `ensure_text_index_query_ready` lo rechaza hasta entonces.

## Contrato

"`cargo nextest run -p vanta-memory --test recall_core_hybrid` pasa y el text arm indexa el contenido del payload JSON (campo `content`), no el ruido estructural: dos registros con el mismo `content` y distinto ruido dan las MISMAS terms/`doc_len`/postings, un registro cuyo único match es el ruido ya no se recuerda, y `TEXT_INDEX_SCHEMA_VERSION` queda bumpeada con rebuild declarado."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Mecanismo de proyección | A: proyección JSON en el analyzer de `src/text_index.rs` (dentro de la zona exclusiva; put y delete consistentes por ser función pura del payload) / B: campo nuevo en `MemoryInput`+`MemoryRecord` (108 literales sin `..Default` a corregir; cambia structs públicos) / C: marcador embebido en el payload (solo lo escribe quien lo embeba; duplica/poluciona payload) | A | ✅ decidido-por-evidencia: la zona exclusiva es `vanta-memory/src · src/text_index.rs · src/sdk/serialization/impl_text_index.rs · src/sdk/search/lexical.rs`; los call sites que pasan `&record.payload` viven en archivos fuera de la zona (`impl_index.rs`, `impl_rebuild.rs`, `memory.rs`, `attestation.rs`), así que solo una regla payload→texto aplica en TODOS ellos sin editarlos |
| 2 | Qué clave es "contenido" | `content` (campo real de `MemoryRecord`) / lista `text, body, description…` (más impacto genérico) | `content` | ✅ decidido-por-evidencia: `vanta-memory/src/core/abstractions::MemoryRecord` serializa su texto en `content`, y core ya trata `content` como clave de contenido (`src/graphrag/retrieve.rs:10-25` prefiere `content`, `text`, `payload`, `description`) |
| 3 | Payload sin `content`, `content` no-string o vacío | Fallback al payload entero (compat) / indexar vacío (dropea del text arm) | Fallback | ✅ decidido-por-evidencia: D38 ("un registro vectorless nunca se dropea del text arm", `recall_core_hybrid.rs:132-172`); el fallback conserva el comportamiento actual byte-idéntico |
| 4 | Versionado | Bump de `TEXT_INDEX_SCHEMA_VERSION` (4→5 basic, 5→6 advanced; keyed +1) + rebuild / sin bump | Bump | ✅ decidido-por-evidencia: el mismo payload produce postings distintos → sin bump `ensure_text_index_query_ready` leería postings stale en silencio (`src/sdk/search/text_index.rs:29-38`) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - put y delete usan la MISMA función pura payload→texto (nunca postings huérfanos; delete usa `unique_tokens(payload)` `text_index.rs:1116`).
  - el payload almacenado NO cambia (fuente de lectura, `FIELD_PAYLOAD`).
  - un payload sin `content` indexa byte-idéntico a hoy (compat total).
  - `text_contains_query` / IQL `TextMatch` siguen sobre el payload crudo (no se proyectan).
  - la query side (`query_plan`) NO se proyecta.
  - claves del índice intactas (markers `v4`/`v5`).
- **Comandos de verificación:** `cargo nextest run -p vantadb --lib -E 'test(text_index) or test(lexical)'` · `cargo nextest run -p vanta-memory --test recall_core_hybrid` · `cargo nextest run -p vanta-memory` · `cargo clippy -p vantadb --all-targets -- -D warnings` · `cargo clippy -p vanta-memory --all-targets -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** trade-off declarado (No. 3 abajo): un payload JSON con `content` deja de matchear por nombres de otras claves en BM25 (IQL TextMatch sigue viéndolos). Sin ID de deuda nuevo: es el límite declarado de la proyección.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-283: …` |
| `lastAction` | Último step ✅ |
| `result` | `PARTIAL` mientras haya steps pendientes |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | ninguna (última tarea de mi invocación) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva con ID. El trade-off de proyección (Spec No. 3) queda declarado en Notas.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable + fmt/clippy/nextest de `vanta-memory` y `vantadb` |
| **Commit** | Commit atómico, conventional commit con task ID, índice aislado |
| **Release** | N/A — sin publish; rebuild del text index documentado en Notas |

## Herramientas necesarias
- Terminal Rust (`cargo check/clippy/nextest`) — MCPs de Rust deshabilitados por default
- `codegraph_codegraph_explore` (blast radius)
- `campaign_verify_cmd` — **no operativo en este entorno** (exit -1 sin salida, bug conocido del server): la verificación mecánica se corre por shell y se declara

**Skills cargadas (SDP):** `campaign-executor` (base), `progreso` (base), `ponytail` (base, ya activo), `deprecation-and-migration` (pinned: storage/schema), `source-driven-development` (base), `doubt-driven-development` (base), `incremental-implementation` (lifecycle BUILD), `test-driven-development` (lifecycle BUILD)

## Investigation Notes

- **MEMG-11 ya lo registró como Low aceptado:** `docs/dev/tasks/closed/MEMG-11.md:205,218` — "BM25 indexa el payload JSON completo (nombres de campo afectan relevancia)".
- **No existe indexación por campo:** `rg 'fields_to_index'` → 0 hits en el repo.
- **El payload L1 es el `MemoryRecord` JSON completo:** `vanta-memory/src/core/record/l1_writer.rs:11` (doc) y `:767` (`payload: serde_json::to_string(record)?`).
- **Tokenizador básico (`lowercase-alnum`, v2):** separa por cualquier no-alfanumérico (`src/text_index.rs:444-486`) → claves y valores JSON, `null`, fechas, UUIDs, todo indexado.
- **Delete de postings:** `src/text_index.rs:1116` (`unique_tokens(payload)`) → la proyección debe ser función pura del payload o quedan postings huérfanos.
- **Query side:** `query_plan` (`src/text_index.rs:621-726`) tokeniza la consulta del usuario; no se proyecta (la consulta no es un registro).
- **BM25:** `src/sdk/search/lexical.rs:237-291` (idf, tf, doc_len/avg_doc_len, k1/b) → el ruido entra por `doc_len` y por el `df` de tokens estructurales.
- **Superficie genérica:** `text_query` la exponen SDK/server/MCP; el cambio de proyección aplica a cualquier payload JSON con `content` (trade-off declarado). `text_contains_query` (IQL) no cambia.
- **Restricción de zona:** los call sites que pasan `&record.payload` (`impl_index.rs`, `impl_rebuild.rs`, `memory.rs`, `attestation.rs`, `kv_crypto.rs`) NO están en la zona exclusiva → la única regla que los cubre a todos sin editarlos es dentro de `src/text_index.rs`.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 4 |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — No abre trust boundary nuevo: el payload ya es input no confiable y ya se parsea con `serde_json` en `l1_reader`/`auto_recall`. `serde_json::from_str` no paniquea con input arbitrario y tiene límite de profundidad (128) → no hay stack overflow. Fast path barato (`{`) para no-JSON.
- [x] **PERFORMANCE** — Hot path de indexación: se agrega 1 parse JSON por `record_terms`/`token_counts` sobre payloads que empiezan con `{` (los payloads no-JSON solo pagan el `starts_with`). Sin bench de text index existente; impacto esperado: O(n) extra sobre un payload que ya se tokeniza O(n) varias veces por registro. Sin cambio en la query side.

## Steps

### Step 1: RED unit tests (proyección de contenido)
- **Archivos:** `src/text_index.rs` (`#[cfg(test)] mod tests`)
- **Acción:** tests que fallan hoy: (a) mismo `content` con distinto ruido estructural (session_key/metadata/timestamps largos) → mismas `record_terms`/`unique_tokens`/`posting_count`; (b) el texto indexado de un payload con `content` es solo el contenido; (c) guardas: texto plano y JSON sin `content` se indexan verbatim.
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(f283)' --build-jobs 2` → RED: `f283_structural_noise_does_not_change_indexed_terms` (doc_len 63 vs 468) y `f283_content_field_is_the_indexed_text` (38 tokens estructurales) fallan; 3 guardas pasan.
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — `indexable_text` + wiring + schema bump
- **Archivos:** `src/text_index.rs`
- **Acción:** `indexable_text(payload) -> Cow<str>` (proyección al `content` string no vacío de un objeto JSON; fallback al payload) aplicada en `record_terms_with_config` (ambos cfg), `record_terms_with_analyzer` y `token_counts_with_config` (ambos cfg); bump `TEXT_INDEX_SCHEMA_VERSION` 4→5 / 5→6 con rebuild declarado; actualizar `spec_declares_phrase_ready_text_index_v3`.
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(text_index)' --build-jobs 2` → 75/75 pasan; `cargo check -p vantadb --features advanced-tokenizer` → OK (el cfg avanzado compila); `cargo nextest run -p vantadb --test derived_indexes` → 3/3 (rebuild reconstruye desde records canónicos).
- **Estado:** ✅ COMPLETED

### Step 3: RED→GREEN recall (el ruido cambia el orden)
- **Archivos:** `vanta-memory/tests/recall_core_hybrid.rs`
- **Acción:** un registro cuyo único match con la query vive en el ruido (metadata larga) NO debe recordarse en el path core; un registro con el término en `content` sí.
- **Verify:** `cargo nextest run -p vanta-memory --test recall_core_hybrid` → 8/8 pasan. RED probado revirtiendo temporalmente la proyección: `a match that only exists in structural noise must not recall the record: ["unrelated topic", "quasar nebula observation"]` (falla sin el fix, pasa con él).
- **Estado:** ✅ COMPLETED

### Step 4: Verify full acotado
- **Archivos:** —
- **Acción:** fmt, clippy `-p vantadb`/`-p vanta-memory` (sin `--all-features`), nextest text_index/lexical, `-p vanta-memory`, `-p vantadb --lib` completo, `derived_indexes`.
- **Verify:** `cargo fmt --check` → OK · `cargo clippy -p vantadb --all-targets -- -D warnings` → 0 · `cargo clippy -p vanta-memory --all-targets -- -D warnings` → 0 · `cargo nextest run -p vantadb --lib --no-fail-fast` → **2952/2953** (única falla `index::core::tests::deserialize_truncated_never_panics`, AJENA y pre-existente: no toco `src/index/`, el fallo es determinista en 5164/5173 bytes) · `cargo nextest run -p vanta-memory` → **807/807**.
- **Estado:** ✅ COMPLETED

## Dependencias
- ninguna (wave 1).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` → **NO DISPONIBLE** (2 intentos, ambos `subagent` failed: "Free usage limit reached"; el retry con el modelo de la sesión falló igual). Se aplicó el fallback declarado: `doubt-driven-development` **degradado** (mismo contexto, no es review independiente) + escalado al owner.
- **Premisa (H-07):** confirmada al inicio (RED real: el text arm indexaba claves/valores/`null`/fechas y `doc_len` 63 vs 468 con el mismo content) y re-medida al cerrar: `rg -n 'record_terms|posting_put_ops' src/sdk/serialization/impl_text_index.rs` → `:272,:299,:300` (los call sites siguen pasando `payload`; la proyección es downstream en `src/text_index.rs`).
- **Enfoque:** correcto bajo la restricción de zona: una función pura payload→texto es lo único que mantiene consistentes put/delete/accounting/rebuild sin editar los call sites fuera de la zona. Alternativa (campo en `MemoryInput`/`MemoryRecord`) medida y descartada: 108 literales + structs públicos.
- **Cómo se probó:** RED/GREEN real de los 5 unit tests y del test de recall (RED probado revirtiendo la proyección: `unrelated topic` recordado sin el fix); `text_index` 76/76, `lexical` 15/15, `recall_core_hybrid` 8/8, `vanta-memory` 807/807, `vantadb --lib` 2952/2953 (falla ajena `index::core`), `derived_indexes` 3/3, clippy 0 en ambos crates, fmt OK, `cargo check --features advanced-tokenizer` OK.
- **Hallazgos de la pasada adversarial (degradada):**
  1. Faltaba el negativo "delete borra exactamente lo que escribió el put" → agregado `f283_delete_removes_exactly_the_put_postings` (compara las claves de `posting_put_ops` vs `posting_delete_ops`; pasa).
  2. Se intentó un test de "text_contains_query sigue viendo el payload crudo" → **descartado**: el matching literal es whitespace-based y sobre JSON no produce tokens útiles; el invariante es estructural (la función no consulta el índice), no un comportamiento testeable honesto.
  3. Verificado: `rebuild_text_index_with_report` borra TODAS las claves de `TextIndex` y re-deriva con la proyección (`impl_rebuild.rs:134-139`), así que no quedan postings estructurales viejos tras el rebuild; y `ensure_text_index_query_ready` es el gate de la query (`lexical.rs:130`).
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas (todo comando citado se corrió) · sin done sin verificar · fallo parcial reportado (no "todo OK") · supuestos propios presentados como decisión declarada, no como evidencia.
- **Veredicto:** ⚠️ **degradado** — sin defecto bloqueante encontrado en la pasada adversarial; el review independiente queda PENDIENTE (HARD-07 no se puede satisfacer sin reviewer real o waiver del owner).

## Notas

- **Rebuild declarado:** al cambiar el texto indexado, `ensure_text_index_query_ready` (`src/sdk/search/text_index.rs:29-38`) rechaza `text_query` con "requires text_index schema vN … run rebuild_index" hasta que un open writable reconstruya (`ensure_text_index_current_with`, `impl_text_index.rs:12-69`) o se corra `rebuild_index` (`src/sdk/api/admin.rs:24`). En bases existentes el primer open writable re-indexa.
- **Trade-off declarado (Spec No. 3):** un payload JSON con `content` string se indexa solo por su contenido; los nombres de claves y otros valores dejan de matchear por BM25. `text_contains_query` (IQL `TextMatch`, snippets) sigue viendo el payload crudo, así que la búsqueda literal no se pierde. Se eligió por la restricción de zona (los call sites fuera de la zona deben quedar consistentes sin editarlos) y porque `content` es la clave de contenido convencional del repo.
- **Alternativa descartada con evidencia:** campo de proyección en `MemoryInput`/`MemoryRecord` → 108 literales sin `..Default::default()` a corregir (13 `MemoryInput` + 95 `MemoryRecord`, medido con un script de brace-matching sobre el workspace) y cambio de structs públicos.
- **Fallos pre-existentes ajenos observados (no tocados):** `cargo nextest run -p vantadb --lib` → `index::core::tests::deserialize_truncated_never_panics` falla determinista en 5164/5173 bytes (`src/index/core.rs:269`; mi diff no toca `src/index/`). `pwsh scripts/validate-docs-coverage.ps1` → exit 1 por `src/error.rs` (`AdmissionRejected` sin documentar en `EMBEDDED_SDK.md`) y drift del espejo de skills (`FIND-83`) — ambos ya presentes en el árbol antes de esta tarea.
- **`campaign_verify_cmd` no operativo en este entorno** (exit -1 sin salida, bug conocido del server): toda la verificación mecánica se corrió por shell y se declara.
- **OCR delegation:** `pwsh dev-tools/ocr-review.ps1 -Format json` → exit 0; `src/text_index.rs` cae en el rule group 1 (Rust Review Principles + VantaDB index rules). Sin Critical/High del tool (es spec de delegación, el veredicto es del reviewer).

