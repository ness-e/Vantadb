---
title: "MEMG-25 — Tipos SDK `MemoryScope` (spec ya escrita)"
kind: task
status: completed
description: "Implementar los tipos SDK del spec docs/api/memory-scopes.md: MemoryScope + enums wire lowercase con rechazo en parse + defaults por campo, sin enforcement y sin tocar MemoryRecord"
tags: [vantadb, memory, scopes, sdk-types, memg]
---

# MEMG-25: Tipos SDK `MemoryScope` (el spec ya existe como propuesta)

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` (Task 11)
- **Fuente:** fila `MEMG-25` de `docs/dev/Backlog.md` (línea 108) + spec `docs/api/memory-scopes.md` (propuesta, DIST-19 S7 `d2f45557d`)
- **Esfuerzo:** 🟠 (appetite 5d; estimado ~1d: tipos + tests + doc)
- **Prioridad:** 🟠 P1
- **Tipo:** Mixto (Rust SDK + Docs)
- **Turns estimados:** 15-30 (🟡)
- **Medición (entrada, H-02):** `rg -c "MemoryScope" src/sdk/types vanta-memory` → `src/sdk/types`: 0 · `vanta-memory`: 0; `rg -c "MemoryScope" docs/api/memory-scopes.md` → 9. Al cerrar: `src/sdk/types/record.rs`: 32 (cambio esperado: la tarea implementa el tipo), `vanta-memory`: 0 (el tipo SDK vive en `vantadb`), doc: 11 (subió por la actualización del propio spec).
- **Creado:** 2026-12-22T07:10
- **last-synced:** 2026-12-22T08:55
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 (el mapeo a tipos existentes se resolvió con evidencia en `## Spec`)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Nadie consume aún `MemoryScope` (tipo nuevo). Re-exports: `src/sdk/types.rs:14-21` → `src/sdk/mod.rs:41-55` → `src/lib.rs:223-234`; el golden `tests/api/public-api.txt` (generado) cambia por adición |
| Callees | `serde::{Serialize, Deserialize}` · `MemoryMetadata`/`Value` (solo lectura del límite: `Value` no tiene variante objeto) · `crate::sdk::memory_node_id` (`src/sdk/serialization/mod.rs:124`, solo en tests) |
| Implicaciones | `MemoryRecord` (22 campos, contrato de export v2 y postcard) **no se toca** → wire/storage intactos; `MemoryInput` no se toca; API pública solo aditiva (tipos nuevos); sin enforcement (MGR-04/FIND-301); sin dependencias nuevas |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/types/record.rs` (1457L) · `src/sdk/types.rs` (1120L) · `src/sdk/mod.rs` (55L) · `docs/api/memory-scopes.md` (93L) · `.opencode/rules/api-contract.md` · `.opencode/references/definition-of-done.md` · `.opencode/references/clean-code-clean-architecture.md` (Apéndice V) · `.opencode/task-system/prompts/pipeline-full.md`
- **Archivos leídos (secciones):** `src/lib.rs:190-263` (re-exports) · `docs/api/memory-events.md:40-89` (referencia a `memory-scopes.md`) · `docs/dev/extraccion/agno/BACKLOG.md:46-63` (X-AGN-02) · `docs/dev/Backlog.md:108` (fila) · `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` (Task 11) · `tests/api/public_api.rs:1-38` (protocolo de regeneración) · `vanta-memory/src/core/hooks/auto_recall.rs` (`RecallScope:288`, `InjectionPolicy:136`, `RecallGovernance:72`, `TrustClass:126`, `trust_class:184`) · `vanta-memory/src/core/profile/profile_sync.rs` (`ProfileIsolation:25`, `ScopedPersonaRecord:75`)
- **Archivos referenciados hacia dentro (imports/deps):** `serde` · `super::{u128_serde, MemoryMetadata, Value}` · `crate::admission` · `crate::node::SparseVector` · `std::collections::BTreeMap`
- **Archivos que referencian a los editados (referencias entrantes):** `src/sdk/types.rs` (re-export de `record::*`) · `src/sdk/mod.rs` · `src/lib.rs` · `tests/api/public_api.rs` (golden) · tests del área SDK que importan `MemoryRecord`/`MemoryInput` (274 callers por codegraph)
- **Veredicto impacto:** 🟢 bajo — adición pura de tipos con defaults; ningún campo/forma existente cambia; `MemoryRecord`/`MemoryExportLine` intactos ⇒ postcard y export v2 sin cambio. El único artefacto derivado que cambia es el golden de API pública.

## Contrato

"`cargo nextest run --profile audit -p vantadb --build-jobs 2` + `cargo clippy -p vantadb --all-targets --all-features -- -D warnings` + `cargo fmt -p vantadb -- --check` pasan y el comportamiento específico es: `MemoryScope` (MEMG-25) existe como tipo SDK público con enums wire lowercase que rechazan tokens desconocidos en parse, defaults por campo idénticos a la tabla del spec, y `memory_node_id(ns, key)` sin cambio (la identidad no depende del scope)."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Qué tipos se implementan? | A: `MemoryScope` + `MemoryScopeProvenance/Validity/Retention` + `ScopeVisibility/ScopeTrust/ScopeAuthority/ScopeRetentionPolicy` (tabla del spec) / B: solo `MemoryScope` con enums como `String` / C: solo enums | A | ✅ decidido-por-evidencia: el spec declara los 15 campos y 4 vocabularios cerrados (`memory-scopes.md:60-76`); B pierde el «rechazo en parse» que el spec exige |
| 2 | ¿Dónde viven? | A: `src/sdk/types/record.rs` (zona exclusiva) / B: `src/sdk/types/scope.rs` nuevo | A | ✅ decidido-por-evidencia: zona exclusiva de la fila del plan; los tipos de dominio record ya viven ahí (`record.rs:1-4`) |
| 3 | ¿Reutilizar `RecallScope`/`ProfileIsolation`/`InjectionPolicy`? | A: no reemplazarlos — `MemoryScope` es descriptor y el doc mapea cada uno / B: envolver `RecallScope` dentro de `MemoryScope` / C: no definir nada | A | ✅ decidido-por-evidencia: viven en otra crate (`vanta-memory`) con semánticas distintas (reach, tenancy, ACL) y `vantadb` no depende de `vanta-memory`; X-AGN-02 pide mapear, no duplicar (`agno/BACKLOG.md:49`) |
| 4 | ¿Se añade el scope a `MemoryInput`/`MemoryRecord`? | A: no — tipos standalone; el doc registra el límite / B: campo `#[serde(default)]` en ambos | A | ✅ decidido-por-evidencia: `MemoryRecord` es contrato postcard/export v2 de 22 campos (postcard no es self-describing: un campo nuevo rompe snapshots viejos) y `MemoryMetadata = BTreeMap<String, Value>` no puede representar el objeto `scope` (`Value` no tiene variante objeto, `src/sdk/types.rs:123-153`). Storage del scope → MGR-04/FIND-301 |
| 5 | ¿Enums `#[non_exhaustive]`? | A: sí / B: no | A | ✅ decidido-por-evidencia: regla R-6 (`.opencode/rules/api-contract.md`), los vocabularios crecen |
| 6 | ¿`as_wire_str`/`from_wire_str` como `ReinforceOutcome`? | A: no por ahora — serde es el wire y el rechazo está testeado / B: sí, par de helpers por enum | A | ✅ decidido-por-evidencia: nadie los consume aún (YAGNI); se agregan cuando un binding parsee strings, con test de drift (patrón `record.rs:1414-1435`) |
| 7 | ¿Se regenera el golden de API pública? | A: sí (`tests/api/public-api.txt`, artefacto generado) / B: dejar los tipos no públicos | A | ✅ decidido-por-evidencia: el spec entrega «SDK types» ⇒ públicos; el golden es el gate de superficie (`tests/api/public_api.rs:1-38`) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. `MemoryRecord` sigue con 22 campos y bytes postcard idénticos (no agregar campos).
  2. `memory_node_id(namespace, key)` sigue siendo la única identidad (`src/sdk/serialization/mod.rs:124`).
  3. Sin enforcement: ningún path de lectura/escritura consulta `MemoryScope` en esta tarea.
  4. Sin dependencias nuevas en `Cargo.toml`.
  5. Los defaults del spec son la única fuente: `agent = "default"`, `visibility = private`, `trust = unverified`, `authority = writer`, `retention = {ttl_ms: null, policy: keep}`, `validity = {0, null}`.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(memory_scope)'` · `cargo nextest run --profile audit -p vantadb --test public_api` · `cargo nextest run --profile audit -p vantadb --build-jobs 2` · `cargo clippy -p vantadb --all-targets --all-features -- -D warnings` · `cargo fmt -p vantadb -- --check` · `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; node scripts/docs/gen-index.mjs --check`
- **Deuda pendiente:** el spec `memory-scopes.md` sigue `proposed` para enforcement (MGR-04/FIND-301); el `scope` no puede viajar aún dentro de `MemoryRecord.metadata` porque `Value` no tiene variante objeto (documentado en el spec, no empeorado).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# MEMG-25: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | Siguiente tarea del plan file |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** ≤ 0.

- **Pagada:** el spec deja de prometer «plus SDK types» sin tipos: `MemoryScope` existe, con defaults y wire testeados.
- **Nueva:** ninguna (solo tipos + tests; cero allocs en paths existentes, no toca hot paths).
- **Pre-existente declarada (no se empeora):** `Value` sin variante objeto impide meter el scope en `MemoryRecord.metadata`; `InjectionPolicy`/`RecallGovernance` siguen siendo la ACL real (el scope es advisory).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Tipos `MemoryScope` + enums + tests verdes + spec actualizado (`memory-scopes.md`) + camino determinista (fmt/clippy/nextest scoped) |
| **Commit** | Commit local atómico conventional con ID vía `dev-tools/git-commit-isolated.ps1`, verificación por contenido, nunca push |
| **Release** | N/A — sin bump ni publish (lo cubre el cierre del batch por el lead) |

## Herramientas necesarias

- Terminal Rust: `cargo nextest` (perfil audit, `--build-jobs 2`), `cargo clippy`, `cargo fmt` — regla dura `-p`
- `campaign_verify_cmd` por step; docs gates `scripts/docs/*.mjs`
- codegraph / codebase-memory-mcp para blast radius
- Regeneración del golden: `$env:VANTADB_PUBLIC_API_UPDATE="1"; cargo nextest run -p vantadb --test public_api --run-ignored ignored-only`

**Skills cargadas (SDP):** `campaign-executor` (base del pipeline, ya activo como prompt) · `progreso` (base, se carga al cierre) · `documentation-and-adrs` (pinned: edita `docs/api/`) · `api-and-interface-design` (pinned: API pública nueva) · `writing-guidelines` (prosa del spec) · `writing-plans` (plan/task file) · `incremental-implementation` (slices) · `test-driven-development` (RED→GREEN). Declaradas por el plan: `spec-driven-development` y `documentation-skill` (cargadas).

## Investigation Notes

- **Premisa confirmada:** `rg -c "MemoryScope" src/sdk/types vanta-memory` → 0/0; el spec existe (`memory-scopes.md`, 93L, `status: proposed`) y `memory-events.md:62` lo referencia. Lo más cercano en código: `RecallScope` (`auto_recall.rs:288`), `ProfileIsolation` (`profile_sync.rs:25`), `InjectionPolicy` (`auto_recall.rs:136`), `memory_node_id` (`serialization/mod.rs:124`).
- **Tensión «no crear otro tipo» (agno X-AGN-02):** el contrato hipotético agno es `MemoryScope { tenant, owner, audience, namespace }` «nombre conceptual — mapear a `RecallScope`/`RecallConfig`/`InjectionPolicy` y tenancy L1 existentes, no crear otro tipo». Resolución: el spec YA mapea esos conceptos (tabla «What exists today») y `MemoryScope` no los reemplaza; es un descriptor serializable que no decide reach ni ACL. El doc actualizado explicita el mapeo campo→tipo existente.
- **Serde:** `#[serde(default)]` de contenedor + `Default` manual; campos faltantes toman el default del struct (test `memory_scope_missing_keys_take_defaults` lo verifica). Enums con `#[serde(rename_all = "snake_case")]`: tokens desconocidos y casing distinto se rechazan (`Err`), nunca se infieren.
- **Golden API:** `tests/api/public-api.txt` (914 KB) es generado por `tests/api/public_api.rs`; la adición de tipos públicos lo cambia por diseño → se regenera y se commitea junto.
- **Zona:** `docs/dev/Backlog.md` y el plan file son artefactos de cierre compartidos (se serializan fuera de las waves); no se toca ningún otro archivo de otro carril.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% (6/6 steps ✅) |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica enforcement ni trust boundary nuevo: el scope es un descriptor sin gate (el spec lo declara advisory). Superficie nueva = parse de JSON de enums cerrados con rechazo; sin FFI, sin auth, sin red. Justificado.
- [x] **PERFORMANCE** — no toca hot paths: tipos standalone, cero cambios en `MemoryRecord`/búsqueda/ingesta. Justificado.

## Steps

### Step 1: Task file + decisiones de spec
- **Archivos:** `docs/dev/tasks/MEMG-25.md`
- **Acción:** Crear el task file con metadata, blast radius, impacto mapeado (Regla 0), contrato, spec y steps; registrar `SDP`.
- **Verify:** archivo existe y tiene las secciones del template.
- **Estado:** ✅ COMPLETED

### Step 2: RED — tests de `MemoryScope`
- **Archivos:** `src/sdk/types/record.rs` (`mod tests`)
- **Acción:** Escribir los tests del spec: defaults por campo, roundtrip JSON, claves faltantes → defaults, claves desconocidas ignoradas, enums lowercase con rechazo en parse, wire sin campos de identidad.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(memory_scope)'` → falla compilando (`MemoryScope` no existe).
- **Estado:** ✅ COMPLETED (RED confirmado: 39 errores `cannot find type MemoryScope…`)

### Step 3: GREEN — implementar los tipos
- **Archivos:** `src/sdk/types/record.rs`
- **Acción:** `MemoryScope`, `MemoryScopeProvenance`, `MemoryScopeValidity`, `MemoryScopeRetention`, `ScopeVisibility`, `ScopeTrust`, `ScopeAuthority`, `ScopeRetentionPolicy` con docs, `#[serde(default)]`, `rename_all = "snake_case"`, `#[non_exhaustive]` en enums y `Default` manual.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(memory_scope)'` → verde.
- **Estado:** ✅ COMPLETED (5/5 passed)

### Step 4: Re-exports + golden de API pública
- **Archivos:** `src/sdk/types.rs`, `src/sdk/mod.rs`, `src/lib.rs`, `tests/api/public-api.txt`
- **Acción:** Re-exportar los 8 tipos en la cadena SDK y regenerar el golden.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test public_api` → verde.
- **Estado:** ✅ COMPLETED (golden regenerado con `nightly-2026-10-01`: +428 líneas, 0 borradas; test PASS)

### Step 5: Actualizar el spec `docs/api/memory-scopes.md`
- **Archivos:** `docs/api/memory-scopes.md`
- **Acción:** Marcar los tipos como implementados (con paths), mapear campo→tipo existente, corregir refs de línea, registrar el límite `Value` sin objeto para `memory_record.metadata`.
- **Verify:** `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; node scripts/docs/gen-index.mjs --check`.
- **Estado:** ✅ COMPLETED (check-links 0 broken; check-docs all clear; índices regenerados)

### Step 6: Verify full scoped + OCR + review P2-01 + commit
- **Archivos:** todos los del cambio
- **Acción:** Contrato completo (`nextest -p vantadb --build-jobs 2`, `clippy --all-targets --all-features`, `fmt --check`), OCR advisory, review por agente distinto, commit local aislado.
- **Verify:** las 3 del contrato verdes + veredicto de review registrado.
- **Estado:** ✅ COMPLETED (nextest 3528 passed/4 skipped · clippy all-features 0 · fmt 0 · rustdoc -D warnings 0 · docs gates 0/0/0 · review P2-01 approve · commit local)

## Dependencias

- MEMG-04 (multi-tenant enforcement) — cerrada; este spec no la contradice (el scope es advisory, no ACL).
- EGO-08 (Plan 2) cita MEMG-25 como hueco declarado.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** `vanta-review` (subagente distinto, contexto fresco, sesión `ses_d633805a5ffeacZrvy3vbtBLyQ`)
- **Premisa (H-07):** confirmada — `rg -c "MemoryScope" src/sdk/types vanta-memory` → `src/sdk/types/record.rs:32` · `vanta-memory`: 0 · doc: 11 (re-ejecutado por el revisor).
- **Enfoque:** correcto — tipos standalone es la opción mínima: `MemoryRecord` es contrato postcard/export v2 de 22 campos (un campo nuevo rompe snapshots viejos y el struct-literal) y `MemoryMetadata = BTreeMap<String, Value>` no puede representar el objeto scope (`Value` sin variante objeto). Alternativa menor no evaluada: `scope: Option<MemoryScope>` en `MemorySearchRequest`/`MemoryListOptions` → alcance futuro MGR-04.
- **Cómo se probó:** el revisor re-ejecutó el contrato completo: nextest `-p vantadb --build-jobs 2` → 3528 passed / 4 skipped · `--lib -E 'test(memory_scope)'` → 5 passed · `public_api` → 8 passed / 1 skipped · clippy `--all-targets --all-features -D warnings` → exit 0 · fmt → exit 0 · docs gates → exit 0 · rustdoc `-D warnings` → exit 0 · golden +428 líneas / 0 borradas.
- **Veredicto:** ✅ approve (sin hallazgos Critical ni Required; nits no bloqueantes aplicados: atributo serde redundante en `agent` eliminado, prosa del doc precisada, rango de `Value` corregido, medición de cierre actualizada, rechazo de casing por los 4 enums + parse parcial anidado agregados a los tests).

## Notas

- `docs/api/` está en el tier **adversarial** de review P2-01 (`pipeline-full.md` §Cierre) junto con `src/sdk/**`: aplica review adversarial completo.
- No se toca `vanta-memory/` aunque la fila del Backlog lo mencione: la zona exclusiva del plan es `src/sdk/types/record.rs` + `docs/api/memory-scopes.md`, y los tipos existentes de `vanta-memory` ya están mapeados.
- `NOTICED BUT NOT TOUCHING:` `docs/api/memory-events.md` tiene el mismo patrón «spec-first con tipos pendientes» (MEMG-26); no se toca.
