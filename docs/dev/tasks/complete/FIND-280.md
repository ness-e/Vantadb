---
title: "FIND-280: derived dream promotion lineage and configurable T1b quarantine"
kind: task
status: completed
description: "Dream promotion writes a declared-lineage ADD as Derived (no score, parents resolved by storage key) and quarantines it as derived_promotion unless the DreamConfig gate is off; MemoryInput carries quarantine reason/by; the md import exposes the T1c option."
---

# FIND-280: dream-promote `Derived` + parents (MGR-12 §3.4/V1) y cuarentena T1b (`derived_promotion`) configurable

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md` (Task 5, wave 1)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-280` (origen MEMG-12, §Spec #5/#6 2026-10-05)
- **Esfuerzo:** 🟠 3-5d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (vanta-memory + SDK core)
- **Turns estimados:** 20
- **Medición:** `rg -n "derived_promotion" --glob "*.rs"` → antes (HEAD) 5 hits / 0 emisores (el plan declaraba 6) → al cerrar 29 repo-wide / 28 scoped, con emisor real en `vanta-memory/src/core/dream/mod.rs` (brazo `ADD`) · `rg -n "quarantine" vanta-memory/src/core/dream/mod.rs` → antes 0 → al cerrar 44
- **Creado:** 2026-12-18T16:54
- **last-synced:** 2026-12-18T16:54
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 1 step (review P2-01 + cierre)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `vantadb-mcp/src/dreams.rs:243,275` (`dream_consolidate`/`dream_promote`), `vanta-memory/src/services/pipeline_worker.rs:654` (`consolidate_session`), `vanta-memory/src/bin/vanta-seed.rs:87` (`import_md_dir`), `vantadb/native/src/lib.rs:1547`, tests `vanta-memory/tests/{dreaming,l1_semantics_v2,md_roundtrip,art50_provenance,retention_policy}.rs`, `vantadb-mcp/tests/dream_tests.rs`, `tests/{quarantine_containment,importers}.rs` |
| Callees | `src/sdk/api/memory.rs` (`put`/`put_batch_inner`/`materialize_confidence`/`quarantine_apply`), `src/sdk/serialization/impl_export.rs` (`import_records_inner` → `enter_quarantine`), `src/sdk/types/record.rs` (`MemoryInput`/`MemoryRecord`), `vanta-memory/src/core/record/l1_writer.rs` (`record_input`/`put_record_with_options`) |
| Implicaciones | `MemoryInput` gana 2 campos opcionales con `#[serde(default)]` → wire v1 compatible (tests de default existentes). `DreamConfig` gana 1 campo con `Default` → configs existentes siguen compilando (nadie lo construye por literal). `DreamRun`/`run.json` **no cambia de forma**. La promoción solo escribe `Derived` cuando el `Dreamer` declara padres. `import_md_dir(db, dir)` conserva firma → callers out-of-zone compilan. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vanta-memory/src/core/dream/mod.rs` (1512 L), `vanta-memory/src/core/abstractions/types.rs` (445 L), `vanta-memory/src/core/record/l1_writer.rs` (1774 L), `vanta-memory/src/seed/md_import.rs` (773 L), `src/sdk/types/record.rs` (1345 L leídas), `vanta-memory/src/seed/mod.rs`, `vanta-memory/src/bin/vanta-seed.rs`, `vanta-memory/tests/l1_semantics_v2.rs`, `vantadb-mcp/tests/dream_tests.rs` (secciones), `tests/quarantine_containment.rs` (secciones), `src/sdk/serialization/impl_export.rs:447-527`, `.opencode/rules/core-engine.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/clean-code-clean-architecture.md` Apéndice V, `docs/dev/architecture/adr/ADR-0046-schema-v2-migracion-unica.md` §D2/D4/D5.
- **Archivos referenciados hacia dentro (imports):** `vantadb::sdk::{MemoryInput, MemoryRecord, ConfidenceClass, DedupPolicy, default_confidence}`; `vanta_memory::core::abstractions::{MemoryRecord, MemoryType}`; `core::record::l1_writer::{preserved_confidence, put_record_with_options}`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "put_record_with_options|record_input|StoredConfidence"` (solo `l1_writer.rs` + `dream/mod.rs`); `rg -n "import_md_dir\("` → `bin/vanta-seed.rs:87`, `tests/md_roundtrip.rs:112,118,206,231` + tests inline; `rg -n "promote_dream_run"` → `vantadb-mcp/src/dreams.rs:275`, `vanta-memory/tests/{dreaming,l1_semantics_v2}.rs`, `dream/mod.rs:1177`.
- **Veredicto impacto:** medio. Se tocan tipos públicos del SDK (`MemoryInput`, `DreamConfig`) de forma aditiva; `DreamRun` y `run.json` quedan intactos; los tests out-of-zone que construyen `MemoryRecord`/`DreamRun`/`MemoryInput` por literal no cambian (ver Spec #1).

## Contrato

"`cargo nextest run --profile audit -p vanta-memory --lib --test dreaming --test l1_semantics_v2 --test md_roundtrip` y `-p vantadb --lib --test quarantine_containment --test importers` y `-p vantadb-mcp --test dream_tests` pasan, y: (a) una promoción de sueño con linaje declarado persiste `confidence_class=Derived` + `derived_from` no vacío en el brazo `ADD`, quedando cuarentenada con `reason=derived_promotion`/`by=system:dream_promote` por default (gate ON), sin cuarentena con el gate OFF, y re-promover el run aplicado converge a todo-`NOOP` aun con el record en cuarentena; (b) `import_md_dir_with_options(quarantine=true)` marca los importados con `reason=unreviewed_import`/`by=system:import`, es idempotente en la segunda corrida y preserva stamps previos."

> `--lib` es obligatorio: los tests del comportamiento nuevo (dream, `put`/`put_batch` declarados, `MemoryInput`, `md_import`) son inline `#[cfg(test)]`; sin `--lib` el contrato pasaría con la funcionalidad revertida (hallazgo R2 del review).

## Spec (SDD — Phase 1b detectó símbolos públicos nuevos)

> Gate D: el plan aprobado (fila FIND-280 + Task 5 del plan) ya prescribe estos símbolos públicos
> (`MemoryInput.quarantine_reason/by`, `DreamConfig.quarantine_derived_promotions`,
> `promote_dream_run_with_config`, opción de cuarentena en el import md) → GO del owner en el plan;
> las decisiones abiertas quedan resueltas por evidencia abajo.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|---------------------|----------|
| 1 | Canal de linaje dream → promoción | A: metadata `derived_from` en el record consolidado (sin cambio de tipos) / B: campo nuevo en `abstractions::MemoryRecord` (rompe ~50 literales out-of-zone) / C: envoltorio en el retorno de `Dreamer` (se pierde al persistir: `DreamRun.consolidated` es `Vec<MemoryRecord>`, fijado por `l1_semantics_v2.rs:218`) | A | ✅ decidido-por-evidencia: B rompe `l1_semantics_v2.rs:79-101` (fuera de zona) y C no persiste en `run.json` sin cambiar su forma; A es el canal de linaje ya usado por scene/persona/profile (`l1_writer.rs:957`) |
| 2 | Dónde vive el gate T1b | A: `DreamConfig.quarantine_derived_promotions` + `promote_dream_run_with_config` / B: `MemoryGovernanceCfg` (`config.rs` fuera de zona) / C: env var | A | ✅ decidido-por-evidencia: el plan lo prescribe; `config.rs` está fuera de zona y `vantadb-mcp/src/dreams.rs` no es editable (firma fija de `dream_promote`) |
| 3 | Transporte de `reason`/`by` para T1b | A: campos en `MemoryInput` (aditivo, serde default) / B: struct paralelo de opciones de escritura | A | ✅ decidido-por-evidencia: Backlog y plan lo piden literalmente; B duplica el boundary |
| 4 | Firma del import md (T1c) | A: `import_md_dir_with_options(db, dir, quarantine)` aditivo, `import_md_dir` delega | A | ✅ decidido-por-evidencia: `tests/md_roundtrip.rs:112` llama la firma de 2 args (fuera de zona) |
| 5 | Padres inexistentes al promover | A: filtrar a padres existentes; sin ninguno → `Asserted` / B: fallar como `materialize_confidence` (V1) | A | ✅ decidido por el plan (riesgo declarado: "padres borrados ⇒ degradar a Asserted nunca fallar") |
| 6 | `canonical_payload` vs linaje | A: excluir metadata `derived_from` del diff / B: incluirlo | A | ✅ decidido por el plan (riesgo: "excluir los campos nuevos de `canonical_payload`") |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. `run.json` replay: un run viejo (sin linaje) deserializa igual y re-promover un run aplicado converge a todo-`NOOP` (`dreaming.rs`).
  2. La consolidación nunca muta `l1/<session>` (byte-identidad, `dreaming.rs`).
  3. Default sin linaje declarado: la promoción `Add` sigue `Asserted`/sin cuarentena (`l1_semantics_v2.rs:233-234`).
  4. `quarantine: true` sin reason/by declarados conserva `explicit_write`/`system:put` (`quarantine_containment.rs:124-125`) y un admission token gana sobre lo declarado.
  5. `Derived` exige padres no vacíos y existentes; sin score; un padre borrado degrada a `Asserted`, nunca falla.
  6. `import_md_dir(db, dir)` de 2 args sigue con `quarantine=false` (default D5e).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vanta-memory --test dreaming --test l1_semantics_v2` · `cargo nextest run --profile audit -p vantadb --test quarantine_containment --test importers` · `cargo nextest run --profile audit -p vantadb-mcp --test dream_tests` · `cargo nextest run --profile audit -p vanta-memory -p vantadb --lib` · `cargo clippy -p vantadb -p vanta-memory --all-targets -- -D warnings` · `cargo fmt --check`.
- **Deuda pendiente:** `SeedCounts` no expone `quarantined` (`vanta-memory/src/seed/mod.rs` fuera de zona) → el conteo del import md se emite por `tracing::info`. El flag T1c no se expone en el CLI `vanta-seed` (`bin/vanta-seed.rs` fuera de zona).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-280` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | siguiente tarea de la wave 1 del plan |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda en el código entregado (no se agrega `unsafe`, ni `unwrap()` en producción, ni clones en hot path; los campos nuevos son aditivos con default). Deudas fuera de zona registradas en Review/Notas (2026-12-18): `wire-schema.json` sin los campos nuevos, `SeedCounts.quarantined`, re-export en `seed/mod.rs`, flag en `vanta-seed`, gate en el tool MCP, lector compartido con `include_quarantined`.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable + `cargo fmt --check` + clippy `-D warnings` (vantadb, vanta-memory) + suites del contrato + tests inline nuevos (RED→GREEN) |
| **Commit** | Commit atómico vía `dev-tools/git-commit-isolated.ps1` con `-ExpectPresent` por contenido |
| **Release** | N/A (no es release); `dev-tools/verify_changed.ps1` como gate rápido |

## Herramientas necesarias
- Terminal Rust (`cargo check/clippy/nextest`) — MCPs de Rust deshabilitados por default
- `codegraph_codegraph_explore` (blast radius) + `codebase-memory-mcp` (índice)

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `ponytail`, `source-driven-development`, `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `context-engineering` (SDP v3, phase BUILD, keywords dream/derived/quarantine/lineage; sin `pinned`).

## Investigation Notes
- `Dreamer` es trait de extensión: 1 sola implementación en repo (test inline `IdentityDreamer`, `dream/mod.rs:1488`); los hosts la implementan fuera. Cambiar su firma rompería hosts → se prefiere el canal metadata (Spec #1).
- `materialize_confidence` (`memory.rs:662-732`) rechaza `Derived` con padre ausente (V1) y con score declarado (D4b); el score se computa `min(padres)×0.9`.
- `preserved_confidence` (`l1_writer.rs:656-699`) ya degrada a `Asserted` si un padre desapareció: mismo patrón que la promoción aplicará para `Add`.
- `import_records_inner` (`impl_export.rs:488-503`) ya marca `unreviewed_import`/`system:import` cuando `quarantine=true`; solo faltaba el plumbing desde el seed md.
- `DreamRun.consolidated` y `MemoryRecord` de `core::abstractions` son construidos por literal en `vanta-memory/tests/l1_semantics_v2.rs` (fuera de zona) → cualquier campo nuevo ahí rompe la suite. De ahí Spec #1-A.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 1 |
| % completado | 90% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — toca trust boundary (input de usuario → `MemoryInput`; cuarentena). Checklist: reason validada (snake_case, ≤64, charset) al boundary; `policy_match` reservado al admission **en los stamps declarados de `put`/`put_batch`** (rechazado sin token; el transporte exacto `import`/`quarantine_apply` preserva el estado exportado por diseño de roundtrip); `by` no vacío, sin caracteres de control y ≤128 bytes, y es **declaración, no identidad** (mismo modelo que `origin`, proof-of-write D1/D3); el admission token del sistema gana sobre valores declarados; sin `unwrap`; sin secretos en logs.
- [x] **PERFORMANCE** — no toca hot path de búsqueda ni serialización caliente: `put`/promoción son write path; el costo agregado es O(padres) `db.get` por record promovido (solo en `ADD` con linaje declarado) y 0 en el default. Sin benchmark requerido (Regla 9: no hay claim de performance).

## Steps

### Step 1: `MemoryInput` declara `quarantine_reason`/`quarantine_by` y el write path los audita
- **Archivos:** `src/sdk/types/record.rs`, `src/sdk/api/memory.rs`
- **Acción:** 2 campos `Option<String>` `#[serde(default)]` (doc: solo se consultan al entrar en cuarentena; default = `explicit_write`/`system:put`); validar reason con `validate_quarantine_reason` y `by` no vacío en `insert_one_internal`/`put_batch_inner`; usar los valores declarados en lugar de los hardcodeados (`:1690`, `:2225`) con el admission token ganando. RED: test inline (record.rs) de JSON v1 → `None`/`None` + roundtrip; test inline (memory.rs) `put` con `quarantine:true` + reason/by → persistidos, y reason inválida → `Error::Validation`.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(quarantine)'`
- **Estado:** ✅ COMPLETED (23 quarantine + 4 declared_quarantine + 5 memory_input tests)

### Step 2: `record_input`/`put_record_with_options` transportan la cuarentena
- **Archivos:** `vanta-memory/src/core/record/l1_writer.rs`
- **Acción:** parámetro `quarantine: Option<(&str, &str)>` en ambas funciones; `record_input` setea `quarantine: true` + reason/by en el `MemoryInput`; call sites (`persist_planned`, `mark_contradicted_targets`) pasan `None` (comportamiento idéntico). Test: los tests existentes de `l1_writer` (write-first, batch) verdes.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --lib -E 'test(l1_writer)'` (o `--lib` completo)
- **Estado:** ✅ COMPLETED (vanta-memory --lib 492/492)

### Step 3: Gate T1b + brazo `Add` derivado en la promoción
- **Archivos:** `vanta-memory/src/core/dream/mod.rs`
- **Acción:** `DreamConfig.quarantine_derived_promotions: bool = true` (+ builder/Clone/Debug/Default); `promote_dream_run_with_config(db, session, run_id, &DreamConfig)` con `promote_dream_run` delegando en `DreamConfig::default()`; en el brazo `Add`, leer `metadata["derived_from"]` del record consolidado, filtrar a padres existentes en `l1/<session>` (dedup) y construir `StoredConfidence{Derived, None, Some(parents)}`; con el gate ON pasar `Some(("derived_promotion","system:dream_promote"))`; si el write falla por padre ausente (carrera) reintentar como `Asserted`; `canonical_payload` excluye metadata `derived_from`. RED: tests inline (a) linaje declarado → Derived + cuarentenado (reason/by), (b) gate OFF → Derived sin cuarentena, (c) padre ausente → Asserted sin fallo, (d) `run.json` viejo replay + re-promote todo-NOOP.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --test dreaming --test l1_semantics_v2` + `--lib dream`
- **Estado:** ✅ COMPLETED (dream lib 24/24; dreaming + l1_semantics_v2 verdes en la corrida vanta-memory 825/825)

### Step 4: T1c — opción de cuarentena en el import md
- **Archivos:** `vanta-memory/src/seed/md_import.rs`
- **Acción:** `import_md_dir_with_options(db, dir, MdImportOptions { quarantine })`; `import_md_dir` delega con `Default` (`false`, D5e); la cuarentena sticky se proyecta en `same_projection` y el candidato hereda los stamps existentes; `tracing::info` del `report.quarantined`. RED: test inline import con `quarantine=true` → record con `unreviewed_import`/`system:import`; segunda corrida `unchanged`; stamps previos preservados; con default → sin cuarentena.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --test md_roundtrip` + `--lib md_import`
- **Estado:** ✅ COMPLETED (md_import lib 16/16; md_roundtrip verde en la corrida vanta-memory 825/825)

### Step 5: Verify del contrato, review P2-01 y cierre
- **Archivos:** task file + plan file (fila de estado)
- **Acción:** correr la suite del contrato completa (vanta-memory dreaming/l1_semantics_v2, vantadb quarantine_containment/importers, vantadb-mcp dream_tests, libs), fmt, clippy de ambos crates, `/cleanCA` del scope, OCR review; re-medir la premisa; review por `vanta-review` (agente distinto); commit con el helper aislado.
- **Verify:** los comandos del `## Contrato` + `cargo fmt --check` + `cargo clippy -p vantadb -p vanta-memory --all-targets -- -D warnings`
- **Estado:** ✅ COMPLETED (fmt ✅, clippy ✅, contrato ✅ scoped; review P2-01 pendiente; `--workspace` nextest bloqueado por disco lleno del entorno compartido)

## Dependencias
- Wave 1 del plan; sin prerequisito. Las tareas FIND-302 (`l1_writer.rs`), FIND-255 (`vanta-memory/src/seed/`) y FIND-303/304 (`memory.rs`) consumen esta zona en waves posteriores.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente en contexto fresco, sesión `ses_d74dceac9ffe5on4X757kM5TcY`).
- **Premisa (H-07):** CONFIRMADA por el revisor con su propia medición: `git grep -n "derived_promotion" HEAD -- "*.rs"` → 5 hits / 0 emisores (el plan declaraba 6) · worktree al cerrar `rg -n "derived_promotion" --glob "*.rs"` → 29 repo-wide / 28 scoped, con emisor real en `dream/mod.rs` (brazo `ADD`) · `rg -n "quarantine" vanta-memory/src/core/dream/mod.rs` → 44 (antes 0).
- **Enfoque:** canal de linaje por metadata en el record consolidado (Spec #1-A) para no romper `DreamRun`/`run.json` ni los tests fuera de zona; gate T1b en `DreamConfig` + `promote_dream_run_with_config`; stamps en `MemoryInput`.
- **Cómo se probó:** suites del contrato (con `--lib`): vanta-memory 825/825 · vantadb lib 3010/3010 · quarantine_containment + importers 63/63 · mcp dream_tests 12/12 · fmt/clippy verdes. `--workspace` nextest bloqueado por disco lleno del entorno compartido.
- **Ronda 1 (veredicto del revisor):** ❌ changes-required con 1 Critical (C1), 7 Required (R1-R7), 5 Optional, 2 nits. Resolución:
  - **C1 (re-promote no converge con cuarentena ON):** FIXED — `build_promotion` escanea L1 con `include_quarantined: true` (`scan_session_records_for_promotion`, dream); el test de convergencia ahora corre SIN `quarantine_promote` y asserta `version`/`updated_at_ms` intactos.
  - **R1 (stamps reservados falsificables):** FIXED — `policy_match` se rechaza sin admission token; `quarantine_by` valida charset de control y longitud; la afirmación de seguridad del task file corregida (declarativo, no identidad).
  - **R2 (símbolo del contrato + comando sin `--lib`):** FIXED — implementado `import_md_dir_with_options(db, dir, MdImportOptions)`; contrato con `--lib` + `md_roundtrip`.
  - **R3 (drift wire-schema):** MITIGADO en zona con `skip_serializing_if = "Option::is_none"` → los campos no aparecen en el wire por default; el rojo restante de `sdk_serialization` es pre-existente (`expected_version` ausente del schema en HEAD + `vantadb/ts/src/types.ts` ausente en este worktree), no de este cambio.
  - **R4 (idempotencia md + stamps previos):** FIXED — `same_projection` proyecta la cuarentena sticky y el candidato hereda los stamps existentes antes del import; tests de segunda corrida (`unchanged`) y de preservación.
  - **R5 (padres por storage key):** FIXED — `resolvable_declared_parents` normaliza con `sanitize_key` antes de resolver y persistir; test con id `m:weird/parent`.
  - **R6 (test replay + doble promote sin revisión):** FIXED — `legacy_run_json_replays_with_serde_defaults` + convergencia con gate ON sin revisión (C1).
  - **R7 (linaje solo en Add):** DOCUMENTADO — el plan y el contrato lo acotan al brazo `ADD`; `DERIVED_FROM_METADATA_KEY` y el contrato de arriba lo dicen explícitamente.
  - **O1-O5:** O1 documentado en `canonical_payload`; O3 aplicado (nombre de campo + control chars); O2/O4/O5 anotados como deuda (fuera de zona o fallback aceptado).
- **Ronda 2:** ❌ changes-required (0 Critical, 2 Required, 6 Optional). Resolución:
  - **R2-1 (`MdImportOptions.quarantine` no retroactivo):** FIXED opción (a) — el early-return de idempotencia ya no aplica cuando `quarantine=true` y el record almacenado no está retenido; test `import_md_dir_quarantine_applies_to_already_imported_records` (import plano → import con cuarentena sella → tercera corrida `unchanged`).
  - **R2-2 (afirmación SECURITY más amplia que la garantía):** FIXED — acotada a los stamps declarados de `put`/`put_batch`; el transporte exacto (`import`, `quarantine_apply`) preserva el estado exportado por diseño de roundtrip.
  - **O2-1 (DELETE de record cuarentenado post-run):** FIXED conservando el alcance de HEAD — `build_promotion` excluye del plan los records retenidos; test `promotion_never_deletes_a_record_quarantined_after_the_run`; comentario del scan corregido.
  - **O2-2 (comentario sobre-afirma):** FIXED — calificado: un archivo que declara su propio estado v2 lo conserva (transporte exacto).
  - **O2-3 (drift wire-schema):** deuda registrada 2026-12-18, fuera de zona: `docs/api/wire-schema.json` no declara `quarantine_reason`/`quarantine_by` (ni el pre-existente `expected_version`) con `additionalProperties: false` → un `MemoryInput` que los declare no es conforme al schema publicado. Requiere lane de docs.
  - **O2-4 (lector duplicado):** mitigado en el scan dedicado con el mismo filtro de vector usable; el parámetro `include_quarantined` en el lector compartido queda como deuda (requiere `l1_reader.rs`, fuera de zona).
  - **O2-5 (re-export en `seed/mod.rs`):** deuda fuera de zona, anotada.
  - **O2-6 (cap FIND-1066):** anotado en Notas.
  - **Nits:** medición y conteos corregidos en Metadata/Notas; 825/825 es la corrida final.
- **Checklist anti-hábitos tóxicos** (verificado por el revisor ronda 1: sin salidas inventadas, sin done sin verificar, sin fallos silenciados; nits de medición cubiertos):
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial.
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Verificar cobertura SDP (v3): sin `pinned`; las skills del SDP cubren el dominio.
- **Veredicto:** ronda 1 ❌ changes-required (resuelta) · ronda 2 ❌ changes-required (resuelta) · ronda 3 ✅ approve (sin hallazgos bloqueantes; opcionales/nits cerrados).

## Notas
- `run.json` NO cambia de forma: el linaje viaja en la metadata del record consolidado (Spec #1-A); el replay de runs viejos queda cubierto por un test.
- La cuarentena `derived_promotion` excluye de recall por default (`include_quarantined` para revisar) — tradeoff aceptado por el plan ("default ON oculta promociones hasta revisión").
- Cap FIND-1066: si la cola de cuarentena del namespace está llena, la promoción rechaza la entrada nueva (política explícita, no drop silencioso) y el run queda inaplicable mientras la cola siga llena — sin apply parcial ni retry selectivo. El test corre sin cap.
- Con el gate OFF, un `Derived` promovido sin padres existentes degrada a `Asserted` (nunca falla).
- **Verificación ejecutada:** `-p vanta-memory` 825/825 (incluye `dreaming`, `l1_semantics_v2`, `md_roundtrip`) · `-p vantadb --lib` 3010/3010 · `-p vantadb --test quarantine_containment --test importers` 63/63 · `-p vantadb-mcp --test dream_tests` 12/12 · `cargo check --workspace --all-targets` ✅ · `cargo fmt --check` ✅ · `cargo clippy -p vantadb -p vanta-memory --all-targets -- -D warnings` ✅.
- **Bloqueo de entorno:** `cargo nextest run --profile audit --workspace --build-jobs 2` no completa por disco lleno (`LLVM ERROR: IO failure on output stream: no space on device`): el `target/` compartido multi-carril pesa ~39 GB y el enlace de los binarios de test del workspace agota el volumen. Se recuperó espacio borrando solo `.pdb` regenerables; el gate scoped (arriba) sí pasó completo.
- **NOTICED BUT NOT TOUCHING (fuera de zona):** `docs/api/EMBEDDED_SDK.md` (campos nuevos de `MemoryInput`), `docs/api/HTTP_API.md` (reason/by declarables), `vanta-memory/src/bin/vanta-seed.rs` (flag CLI de T1c), `vanta-memory/src/seed/mod.rs` (`SeedCounts.quarantined`), `vantadb-mcp/src/dreams.rs` (exponer el gate en `dream_promote`).
- **ponytail:** `import_md_dir` conserva la firma de 2 args por compat (md_roundtrip) y delega en `import_md_dir_with_options`; el flag se adopta en el CLI cuando esa zona se abra. `record_input` llegó a 6 args (deuda 🟡 pre-existente agravada 1, no se refactoriza acá).
