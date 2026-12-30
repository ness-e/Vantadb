---
title: "MEMG-26 — Event log semántico de memoria (spec-first + slice mínimo)"
kind: task
status: completed
description: "Frontera del log semántico de memoria (eventos, IDs estables, actor/sesión, retención/GC, GDPR) + slice mínimo: envelope con event_id content-addressed, store per-sesión con cap, emisión MemoryCaptured en el write L1 y purga en el cascade forget"
tags: [vantadb, memory, event-log, provenance, gdpr, memg]
---

# MEMG-26: Event log semántico de memoria (spec-first + slice mínimo)

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` (Task 12, wave 2)
- **Fuente:** fila `MEMG-26` de `docs/dev/Backlog.md` (línea 108) + spec previo `docs/api/memory-events.md` (propuesta, DIST-19 S7)
- **Esfuerzo:** 🔴 (appetite 2sem; slice mínimo: frontera + envelope + store + un emisor + purga)
- **Prioridad:** 🟠 P1
- **Tipo:** Mixto (Rust `vanta-memory` + Docs)
- **Turns estimados:** 30-60 (🔴)
- **Medición (entrada, H-02):** `rg -c "MemoryCaptured|event_id" src vanta-memory` → 0/0; `(Get-ChildItem vanta-memory/src/core -Directory).Count` → 15 (ninguno es un event log semántico). **Al cerrar (re-medido por el revisor P2-01):** `src/` → 0 (placement ADR-0070 intacto) · `vanta-memory`: `memory_event_log/mod.rs` 17 líneas, `record/l1_writer.rs` 1, `tests/semantic_event_log.rs` 3 · módulos de `core` → 16 (`memory_event_log`).
- **Creado:** 2026-12-22T04:55
- **last-synced:** 2026-12-22T05:23
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (las 5 decisiones de la fila se resuelven con evidencia en `## Spec` y en el doc de frontera)
- **Pendientes (downhill):** 0 steps (8/8 ✅)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `l1_writer::log_and_mark` (2 call sites: write individual `:170` y batch `:613`) es el único emisor; `cascade_forget::forget` (8 call sites, `record/mod.rs` re-exporta) es el único consumidor de la purga; tests de integración `vanta-memory/tests/*` (60 binarios) |
| Callees | `vantadb::sdk::{Embedded, MemoryInput, MemoryMetadata, MemoryListOptions}` · `serde`/`serde_json` · `sha2` (ya es dependencia directa, `vanta-memory/Cargo.toml:42`) · `thiserror` · `tracing` · `core::conversation::{now_ms, sanitize_component}` |
| Implicaciones | Sin cambio de wire/serialización de `MemoryRecord` ni del WAL; el write path gana un `put` best-effort acotado (nunca propaga error, Principio 4) en un namespace propio; `forget` solo purga en `Hard`/`Certified` cuando hay eventos que citan ids borrados (los tests existentes siembran por `put_record`, sin eventos → 0 impacto medido); sin dependencias nuevas; API pública aditiva de `vanta-memory` (crate publicable, ADR-0070) |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vanta-memory/src/core/memory_generation_log/mod.rs` (90L) · `vanta-memory/src/core/memory_generation_log/store.rs` (280L) · `vanta-memory/tests/generation_log.rs` (187L) · `vanta-memory/tests/cascade_compaction_count.rs` (261L) · `vanta-memory/src/core/mod.rs` (76L) · `docs/api/memory-events.md` (103L) · `docs/dev/architecture/adr/ADR-0070-governance-placement.md` (217L) · `docs/dev/tasks/complete/MEMG-25.md` (183L) · `docs/dev/tasks/complete/FIND-303.md` (transporte de sync) · `.opencode/task-system/prompts/pipeline-full.md` (778L) · `.opencode/task-system/prompts/question-gates.md` (gates)
- **Archivos leídos (secciones):** `vanta-memory/src/core/record/l1_writer.rs:140-399` (`write_memory`, `PlannedWrite`, `persist_planned`, `log_and_mark`) · `vanta-memory/src/core/record/cascade_forget.rs:1-120,170-319,396-646` (`forget`, receipt, rewrite único FIND-826 D3) · `src/audit.rs:29-140` (`AuditEvent`: op/namespace/key/outcome/request_id/Merkle) · `vanta-memory/src/seed/mod.rs:120-209` (`superseded_by`/`derived_from` en el export) · `vanta-memory/Cargo.toml` (deps/features) · `docs/wiki/modules/memory-budget.md` (32L) · `vanta-memory/tests/{art50_provenance,lineage_graph,gdpr_cascade_forget}.rs` (cabeceras + asserts de receipt)
- **Archivos referenciados hacia dentro (imports/deps):** `crate::core::conversation::{now_ms, sanitize_component}` · `vantadb::sdk` · `serde`, `serde_json`, `sha2`, `thiserror`, `tracing`
- **Archivos que referencian a los editados (referencias entrantes):** `rg 'write_memory|forget\(' vanta-memory/src` → `record/mod.rs` re-exporta ambos y los llama desde el worker/pipeline; tests de `vanta-memory/tests/` (generation_log, gdpr_cascade_forget, erasure_l1, cascade_compaction_count, l1_batch_write, pipeline_manager + 8 más citan `write_memory`)
- **Veredicto impacto:** 🟡 medio. Aditivo y best-effort en el write path; borrado acotado por refs en `forget` (solo `Hard`/`Certified`) que no puede tocar registros fuera de `memevt/<sesión>`; el contrato `generation_log` no cambia.

## Contrato

"`cargo nextest run --profile audit -p vanta-memory --test generation_log --build-jobs 2` pasa y el comportamiento específico es: todo write L1 del pipeline (`write_memory` y batch) emite un `MemoryCaptured` consultable por sesión con `event_id` content-addressed estable y refs `ns:key`; el log se acota keep-recent por sesión; un `forget` `Hard`/`Certified` purga (y en Certified attesta los bytes de) los eventos que citan ids borrados, y un `MemoryEvent` rechaza en parse un `event_type` o `actor` desconocido. Gate extra: `cargo nextest run --profile audit -p vanta-memory --test semantic_event_log --build-jobs 2` + `cargo clippy -p vanta-memory --all-targets -- -D warnings` + `cargo fmt -p vanta-memory -- --check`."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Store nuevo o extender genlog? | A: módulo `memory_event_log` propio (identidad estable, actor, refs, purga GDPR) / B: agregar campos de evento a `GenerationLogEntry` (una sola casa, pero mezcla dos vocabularios y hereda la falta de identidad/erasure) / C: no implementar (spec only) | A | ✅ decidido-por-evidencia: genlog registra *runs de generación* `{layer,status,anchor_id,session,ts,error}` sin identidad ni actor (`memory_generation_log/mod.rs:47-59`); el pre-mortem de la fila es "tres logs con vocabularios distintos" y B lo agrava (ref: `docs/api/memory-events.md:18-30`) |
| 2 | ¿Dónde vive el vocabulario? | A: `vanta-memory/src/core/` / B: `vantadb` core / C: MCP | A | ✅ decidido-por-evidencia: ADR-0070 O3 accepted: "Política y ciclo de vida → vanta-memory" (ref: `ADR-0070-governance-placement.md:134-137`) |
| 3 | `event_id`: ¿secuencial, ULID o content-addressed? | A: `evt-` + sha256 de los campos de identidad (estable entre procesos/namespaces, sin coordinador; ids largos y cualquier corrección cambia el id) / B: ULID/seq por proceso (corto, ordenable; no reproducible: dos procesos generan ids distintos para el mismo hecho) / C: `memory_node_id(ns,key)` del anchor (estable pero identifica el registro, no el evento: dos eventos del mismo registro colisionan) | A | ✅ decidido-por-evidencia: `causal_parent`/`decision_refs` exigen ids estables entre namespaces (riesgo 2 de la fila); el precedente de dirección determinista es `memory_node_id` (`lineage_graph.rs:8-11`); `sha2` ya es dependencia (`Cargo.toml:42`) |
| 4 | `actor`: ¿string libre o tipo validado? | A: enum con wire `system`/`agent:<id>`/`user:<id>` y rechazo en parse / B: `String` libre (barato, admite basura) | A | ✅ decidido-por-evidencia: un Embedded no tiene identidad de usuario (`MemoryRecord.user_id: Option<String>` default `None`, `l1_writer.rs:236-237`) → el actor se *declara* (default `system`) y nunca se infiere del contenido; el rechazo en parse es la regla R del contrato |
| 5 | Retención/GC | A: cap keep-recent 100 por sesión, sin TTL en el slice (simple, acotado, precedente exacto) / B: TTL configurable desde el día 1 (purga por GC existente, pero expira historia y necesita config nueva) / C: sin límite (crece sin presupuesto) | A | ✅ decidido-por-evidencia: `MAX_ENTRIES_PER_SESSION = 100` de MEM-41 (`store.rs:17`) es el patrón de casa; el registro es metadata-only (sin vector/sparse) → sin coste HNSW/text; upgrade path a TTL documentado en la frontera §5 |
| 6 | GDPR: ¿la erasure cascade purga el log? | A: sí — matching por `ns:key` contra los ids borrados, `Hard` borra, `Certified` suma las claves al rewrite único y al receipt / B: no (como genlog hoy: quedan refs colgando a datos borrados) / C: borrar toda la sesión (simple; destruye historia de registros que sobreviven) | A | ✅ decidido-por-evidencia: Art. 17 exige que no queden datos personales enlazables; el receipt ya traza por `details` (`cascade_forget.rs:84-95`); B deja refs a registros borrados y C es pérdida innecesaria. `Soft` no purga: el registro sigue (tombstone) |
| 7 | ¿Desde dónde se emite? | A: `log_and_mark` (post-commit, compartido por write individual y batch) / B: solo el batch / C: no emitir (tipos muertos) | A | ✅ decidido-por-evidencia: `log_and_mark` es el seam post-commit único (`l1_writer.rs:353-386`, llamado en `:170` y `:613`) y ya hace genlog best-effort; C repite el pre-mortem "log que nunca se lee" |
| 8 | ¿Se adoptan los eventos de host (`Task*`, `Decision*`, `ArtifactChanged`, `SourceObserved`) del spec previo? | A: no — el log semántico de memoria solo lleva transiciones de memoria; esos eventos pertenecen al task-system/host (el envelope queda genérico para hosts) / B: sí, el vocabulario completo | A | ✅ decidido-por-evidencia: ADR-0070 limita la política de memoria a vanta-memory; el task-system ya registra sus transiciones (`docs/dev/tasks/`), duplicarlas crearía otro log con vocabulario ajeno |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. El WAL sigue siendo la única fuente de durabilidad: el event log nunca se lee para recuperar estado.
  2. Un fallo del event log **nunca** hace fallar un write de memoria (`record_best_effort`, Principio 4).
  3. El payload de un evento no lleva contenido de memoria, prompts, ni key material: solo refs `ns:key`, ids, actor, ts, result y evidencia no sensible.
  4. `event_id` es la identidad: `to_line` → `from_line` recomputa el mismo id; el key de storage no es identidad.
  5. `MemoryRecord`, `MemoryInput` y el wire/postcard no cambian.
  6. En `Soft` forget los eventos no se purgan (el dato sigue existiendo como tombstone); en `Hard`/`Certified` no queda ningún evento que cite un id borrado.
  7. Sin dependencias nuevas en `Cargo.toml`.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vanta-memory --test generation_log --build-jobs 2` · `cargo nextest run --profile audit -p vanta-memory --test semantic_event_log --build-jobs 2` · `cargo nextest run --profile audit -p vanta-memory --lib --build-jobs 2 -E 'test(memory_event_log)'` · `cargo clippy -p vanta-memory --all-targets -- -D warnings` · `cargo fmt -p vanta-memory -- --check` · `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; pwsh scripts/validate-docs-coverage.ps1`
- **Deuda pendiente:** emisores de `MemoryDerived`/`MemorySuperseded`/`MemoryValidated`/`MemoryQuarantined`/`MemoryPromoted` (dependen de MEMG-03/lifecycle); tool MCP y transporte (FIND-303); TTL/GC configurable; query por `event_id`/`causal_parent`; alinear `docs/api/memory-events.md` con la frontera (fuera de zona en esta tarea).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# MEMG-26: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | Siguiente tarea del plan file (MEMG-09) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** ≤ 0.

- **Pagada:** la frontera genlog/audit/linaje/transporte queda escrita y ejecutable (encerrada por evidencia, no por prosa); el evento `MemoryCaptured` gana identidad estable y el cascade forget deja de poder invocar una excepción GDPR silenciosa en un log de procedencia.
- **Nueva:** el store del event log es acotado por cap (sin TTL configurable ni índice secundario) y un único emisor está cableado; declarado en la frontera §5/§7 y en `Deuda pendiente`.
- **Pre-existente declarada (no se empeora):** genlog no participa del cascade forget (se documenta como límite de frontera, no se toca: fuera del alcance de este slice); `docs/api/memory-events.md` queda `proposed` hasta que un consumidor lo pida.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Doc de frontera con las 5 decisiones (eventos, IDs, actor/sesión, retención/GC, GDPR) + slice mínimo con tests (envelope/ID estable, store/cap/query, emisión, purga) + camino determinista (`fmt`, `clippy`, `nextest` scoped) |
| **Commit** | Commit local atómico conventional con ID vía `dev-tools/git-commit-isolated.ps1`, verificación por contenido, nunca push |
| **Release** | N/A — sin bump ni publish (cierre del batch por el lead) |

## Herramientas necesarias

- Terminal Rust: `cargo nextest` (perfil audit, `--build-jobs 2`, siempre `-p vanta-memory`), `cargo clippy -p vanta-memory`, `cargo fmt -p vanta-memory`
- `campaign_verify_cmd` por step; docs gates `scripts/docs/*.mjs` + `scripts/validate-docs-coverage.ps1`
- codegraph / codebase-memory-mcp para blast radius

**Skills cargadas (SDP):** `campaign-executor` (base de pipeline) · `progreso` (base, cierre) · `writing-guidelines` (prosa) · `writing-plans` (task file) · `incremental-implementation` (slices) · `test-driven-development` (RED→GREEN) · `context-engineering` (jerarquía de contexto) · `source-driven-development` (APIs verificadas en código) · `documentation-skill` (doc bajo `docs/`) · `codebase-memory` (uso de ambos grafos) · `brainstorming` (frontera) · `rust-write-tests` (tests Rust: invariantes, nombres, determinismo) · `ponytail` (siempre activo).

## Investigation Notes

- **Premisa confirmada (H-02):** `rg -c "MemoryCaptured|event_id" src vanta-memory` → 0; `vanta-memory/src/core` = 15 módulos. El spec `docs/api/memory-events.md` existe (`proposed`, DIST-19 S7) pero sin frontera operativa: no dice qué es de genlog ni del audit, ni la retención, ni el GDPR, ni quién es el actor en un Embedded.
- **Los tres logs existentes no se colapsan** (evidencia): genlog = provenance de runs LLM por sesión, best-effort, cap 100, sin identidad (`memory_generation_log/store.rs:1-6,17`); audit = trail de operaciones de storage con Merkle y `request_id`, WORM-ready JSONL en el core (`src/audit.rs:29-140,182-190`); linaje = estado *actual* en el registro (`superseded_by`/`derived_from`, `vanta-memory/src/seed/mod.rs:163,173`, `ontology::ensure_lineage_edge`) y el `lineage_graph.rs:3-11` declara que el grafo es la verdad. Transporte = FIND-303 (sync), no significado.
- **Embedded sin identidad de usuario:** `MemoryRecord` ya modela `user_id`/`agent_id` como `Option<String>` con default de tenancy (`l1_writer.rs:210,236-237`); el actor del evento debe ser una declaración del host (default `system`), nunca derivada del payload.
- **Key estable de storage:** los keys de genlog son `{ts:013}_{seq}` (orden lexicográfico = cronológico, `store.rs:28-31`); el event log usa `{ts:013}_{event_id}` para que dos eventos del mismo ms no colisionen y el re-emitido sea idempotente.
- **Contrato de cap:** el cap de genlog lista *todas* las claves en cada write (`store.rs:63-77`); acá se acota a una página de 1000 (cap 100) con la misma semántica keep-recent y un `ponytail:` que declara el techo.
- **Riesgo GDPR medido:** `forget` solo cascada `l1`, `scene`, `persona`, `triplets` y `profile` (`cascade_forget.rs:34-40,189-192`); genlog y `dream/` no participan. Este slice no cambia genlog (fuera de alcance) pero sí incluye `memevt/` desde el día 1.
- **Gate D (superficie pública nueva):** la tarea llega con el slice pre-autorizado por el brief ("spec + slice mínimo con test, o spec con decisión razonada") y la superficie sigue un spec existente (`memory-events.md`) y el patrón MEM-41; el diseño exacto queda en `## Spec`. No se abre `question` porque el orquestador ya decidió el alcance (regla "no re-preguntar lo ya decidido", `question-gates.md:138`).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% (8/8 steps ✅) |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica: el log cruza un trust boundary de datos personales (refs a memoria + actor). Mitigación: sin contenido en el payload, validación de `session` no vacía y `confidence` finita en `[0,1]`, rechazo en parse de vocabulario desconocido, purga en la erasure cascade. Sin FFI ni auth (el actor es una declaración, no autenticación: documentado).
- [x] **PERFORMANCE** — aplica parcialmente: `log_and_mark` corre por cada write L1. Mitigación: best-effort, metadata-only (sin vector/sparse → sin HNSW/text), cap por sesión acotado, list acotado a una página. Sin baseline numérico en este slice (no hay hot-loop nuevo: 1 put + 1 list por write, el mismo orden que genlog); si el profiler muestra coste, se amortiza el cap (`ponytail:` declarado).

## Steps

### Step 1: Frontera y spec (doc de research)
- **Archivos:** `docs/dev/research/memg-26-event-log.md`
- **Acción:** Escribir la frontera operativa: inventario de las 5 corrientes (WAL, audit, genlog, linaje, evento semántico, transporte) con dueño y qué NO puede llevar cada una; decisiones de eventos (vocabulario de memoria, rechazo, correcciones), IDs estables (`event_id` content-addressed, refs `ns:key`, `memory_node_id` como anchor canónico), actor/sesión en Embedded, retención/GC y presupuesto, GDPR/erasure/export; y la decisión de implementación (qué entra al slice y qué se difiere con triggers).
- **Verify:** `node scripts/docs/check-docs.mjs` → exit 0 (frontmatter `kind: research` válido).
- **Estado:** ✅ COMPLETED (doc de frontera `docs/dev/research/memg-26-event-log.md`, 5 decisiones + §7 slice diferido; check-docs/check-links/gen-index verdes)

### Step 2: RED — tests del envelope e identidad estable
- **Archivos:** `vanta-memory/src/core/memory_event_log/mod.rs` (`mod tests`)
- **Acción:** Escribir los tests unitarios del envelope: `event_id` determinista y content-addressed (mismo evento → mismo id; un campo distinto → id distinto; round-trip `to_line`→`from_line` conserva el id), `event_type`/`actor` desconocidos rechazados en parse, `confidence` fuera de `[0,1]` o NaN rechazada, namespace sanitizado.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --lib -E 'test(memory_event_log)'` → falla compilando (el módulo no existe). RED confirmado.
- **Estado:** ✅ COMPLETED (RED real: 44 errores de compilación `cannot find type MemoryEvent`/`cannot find function …`)

### Step 3: GREEN — tipos del envelope + `event_id`
- **Archivos:** `vanta-memory/src/core/memory_event_log/mod.rs`, `vanta-memory/src/core/mod.rs`
- **Acción:** Implementar `MemoryEventType`, `EventActor`, `EventResult`, `MemoryEvent` (constructor `new`/`captured`), `event_id()`, `to_line`/`from_line`, `validate` y `EventLogError`; declarar el módulo en `core/mod.rs`.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --lib -E 'test(memory_event_log)'` → verde.
- **Estado:** ✅ COMPLETED (GREEN 10/10 unit tests; `EventActor` con wire validado, `evidence` canonicalizado)

### Step 4: RED→GREEN — store (namespace, key, cap, query)
- **Archivos:** `vanta-memory/src/core/memory_event_log/mod.rs` (`mod tests`)
- **Acción:** Tests: namespace `memevt/<sesión sanitizada>`, query ordenada por ts y filtrada por tipo, cap keep-recent, sesiones aisladas, sesión vacía rechazada. Implementar `event_namespace`, `try_record`, `record_best_effort`, `query_session`, `enforce_cap` acotado.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --lib -E 'test(memory_event_log)'` → verde (RED previo: funciones inexistentes).
- **Estado:** ✅ COMPLETED (namespace `memevt/`, cap keep-recent, query orden+filtro, sesiones aisladas)

### Step 5: RED→GREEN — emisión `MemoryCaptured` en el write L1
- **Archivos:** `vanta-memory/tests/semantic_event_log.rs`, `vanta-memory/src/core/record/l1_writer.rs`
- **Acción:** Test de integración: `write_memory` persiste el registro y deja un evento `MemoryCaptured` en `memevt/<sesión>` con `output_refs` = `l1/<sesión>:<record.id>` e id recomputable. RED: no hay eventos. GREEN: `record_best_effort` en `log_and_mark` (post-commit, junto a genlog).
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --test semantic_event_log --build-jobs 2` → verde.
- **Estado:** ✅ COMPLETED (RED: 4/4 fallaban con 0 eventos; GREEN: 4/4, emisión en `log_and_mark`)

### Step 6: RED→GREEN — purga del log en el cascade forget (GDPR)
- **Archivos:** `vanta-memory/tests/semantic_event_log.rs`, `vanta-memory/src/core/record/cascade_forget.rs`, `vanta-memory/src/core/memory_event_log/mod.rs`
- **Acción:** Tests: `forget` `Hard` borra los eventos que citan el id borrado y conserva los del registro que sobrevive; `Certified` attesta también los bytes del evento (certificados = registro + evento); `Soft` no purga. GREEN: `event_keys_for_ids` + purga en `forget` (`Hard` delete, `Certified` a `certified_targets`, detalle `EVLOG` en el receipt), con mapeo de error sin variante pública nueva.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --test semantic_event_log --build-jobs 2` + `cargo nextest run --profile audit -p vanta-memory --test gdpr_cascade_forget --test cascade_compaction_count --build-jobs 2` → verde.
- **Estado:** ✅ COMPLETED (Hard purga y conserva ajenos · Certified 2 certificados + detalle `EVLOG` · Soft conserva; gdpr/cascade 7/7)

### Step 7: Verify full scoped
- **Archivos:** los del cambio
- **Acción:** `cargo fmt -p vanta-memory -- --check` · `cargo clippy -p vanta-memory --all-targets -- -D warnings` · contrato `cargo nextest run --profile audit -p vanta-memory --test generation_log --build-jobs 2` · suite `cargo nextest run --profile audit -p vanta-memory --build-jobs 2` · docs gates (`check-links`, `check-docs`, `gen-index --check`, `validate-docs-coverage`).
- **Verify:** todo exit 0.
- **Estado:** ✅ COMPLETED (contrato `generation_log` 4/4 vía `campaign_verify_cmd` · suite `-p vanta-memory` 857 passed/2 skipped · clippy/fmt 0 · rustdoc `-D warnings` 0 · wasm32 check 0 · docs gates 0/0/0)

### Step 8: Review P2-01 + cierre
- **Archivos:** task file + plan + Backlog + avance
- **Acción:** Review por agente distinto (`vanta-review`, subagente fresco), aplicar hallazgos, commit local aislado con `-ExpectPresent`, actualizar plan/Backlog/avance.
- **Verify:** veredicto de review registrado + commit con verificación por contenido.
- **Estado:** ✅ COMPLETED (review P2-01 ✅ approve sin Critical/High; M1/M2/M3/L4-L10 aplicados o declarados; commit local `feat(MEMG-26): …` sin push)

## Dependencias

- MEMG-05 (frontera ADR) — cerrada en este plan; la frontera de este log no decide placement (lo hereda de ADR-0070).
- MEMG-25 (hermana de spec-first) — cerrada; su patrón de task file se reutiliza.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** `vanta-review` (subagente distinto, contexto fresco, sesión `ses_d62fb9319ffezIKnOBj5e9ulC5`)
- **Tier:** Fast (paths `vanta-memory/src/core/**` + `docs/dev/**` no están en la lista adversarial de `pipeline-full.md` §Cierre) → verificación mecánica + veredicto registrado; el review adversarial completo se hizo igual porque hay lógica nueva de GDPR.
- **Premisa (H-07):** confirmada (re-definida con evidencia, como la fila anticipó) — re-ejecutado por el revisor: `rg -c "MemoryCaptured|event_id" src vanta-memory` → `src/`: 0 · `vanta-memory`: `memory_event_log/mod.rs` 17, `l1_writer.rs` 1, `semantic_event_log.rs` 3; `(Get-ChildItem vanta-memory/src/core -Directory).Count` → 16. Las citas del doc de frontera (`store.rs:17`, `src/audit.rs:29`, `ontology/mod.rs:274`) verificadas contra el código.
- **Enfoque:** correcto (RBI). Frontera evidenciada; alternativas del Spec evaluadas con tradeoff (extender genlog, ULID, `memory_node_id` como id, sin TTL); el slice es el mínimo coherente (menos = log que nunca se lee, más = TTL/índice/MCP sin consumidor); `event_id` sin ambigüedad de encoding y truncación 128-bit segura al presupuesto declarado.
- **Cómo se probó:** re-ejecutado por el revisor: contrato `generation_log` 4 passed · `semantic_event_log` 4 passed · `gdpr_cascade_forget`+`cascade_compaction_count` 3 passed · `--lib -E 'test(memory_event_log)'` 9 passed · `cargo fmt --check` 0 · `cargo clippy -p vanta-memory --all-targets -D warnings` 0 · docs gates 0/0/0 · sin cambios en `Cargo.toml`/`Cargo.lock`.
- **Veredicto:** ✅ approve (sin Critical/High). Hallazgos Medium/Low aplicados: M1 (purga fail-closed de payloads ilegibles), M3 (este bookkeeping), L4 (canonicalización explícita del `event_id`), L6 (techo del cap documentado), L7 (contrato acotado al pipeline), L8a (matching por forma de storage), L10 (doc preciso). Diferidos/declarados: M2 (genlog no participa del cascade → trigger en la frontera §7), L5/L9 (doc precisado/condicionado), L11 (SDP: `rust-write-tests` sumada a la lista).

## Notas

- `docs/api/memory-events.md` queda fuera de zona: la frontera se escribe en el research doc y allí se lista el delta pendiente contra el spec `proposed` (no se edita un doc de otra zona sin necesidad).
- `NOTICED BUT NOT TOUCHING:` genlog (`memory_generation_log`) tampoco participa del cascade forget; es un límite pre-existente que la frontera documenta. Arreglarlo sería otro slice (no duplicarlo acá).
- El actor es una **declaración** del host, no autenticación: sin firma ni atribución criptográfica (eso es transporte, FIND-303).
