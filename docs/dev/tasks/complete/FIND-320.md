---
title: "FIND-320: contrato retrieve() trust-aware unificado (trust + conflicto + abstención)"
kind: task
status: completed
id: FIND-320
description: "No hay retrieve() unificado en vanta-memory: conviven perform_auto_recall/_governed/_scored/_inner. Se agrega retrieve() que envuelve _inner y compone trust (InjectionPolicy), filtros (RecallConfig, FIND-286), conflicto (is_active_record/is_adr_superseded) y abstención opt-in SCH-07 (abstained+abstention_reason, ADR-0046). Default byte-idéntico (MEMG-21)."
---

# FIND-320: contrato `retrieve()` trust-aware unificado

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md` (Task 20, wave 6)
- **Fuente:** plan file Task 20 (FIND-320) ← Backlog `FIND-320`
- **Depende de:** FIND-286 (COMPLETED, filtros en `RecallConfig`) — mismo `auto_recall.rs`; MEMG-21 (`perform_auto_recall_scored`) y MEMG-10 (`InjectionPolicy::from_parts`) ya en HEAD
- **Esfuerzo:** ~1d efectivo (appetite 3d; contrato mínimo: trust + filtros + conflicto + abstención)
- **Prioridad:** Media (P2)
- **Tipo:** Rust (`vanta-memory` library SDK)
- **Turns estimados:** 8
- **Medición:**
  - Pre-fix: `rg -n "fn retrieve" vanta-memory/src` → 0 matches (contrato unificado ausente).
  - Pre-fix: `rg -n "fn perform_auto_recall" vanta-memory/src/core/hooks/auto_recall.rs` → `:430` (`perform_auto_recall`), `:441` (`_governed`), `:463` (`_scored`); cuerpo compartido `_inner` en `:477`.
- **Creado:** 2026-12-16
- **last-synced:** 2026-12-16
- **Estado:** ✅ COMPLETED (implementado + verificado + review P2-01 APPROVE 2026-12-16)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** ver `## Steps`

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Ninguno hoy: `retrieve` es superficie nueva y aditiva. Consumidores previstos: `vantadb/native/src/lib.rs` (`memory_recall`, ya con `trust_aware`/`now_ms` opt-in) y `vantadb-mcp/src/handlers/tools.rs` (`memory_recall`) — ambos fuera de la zona de esta tarea (ver Notas). |
| Callees | `perform_auto_recall_inner` (privado, `auto_recall.rs:477`), `InjectionPolicy` (`:140`), `RecallConfig` (`:306`), `is_active_record` (`l1_reader.rs:119`), `is_adr_superseded` (`auto_recall.rs:1032`), `vantadb::sdk::AbstentionReason` (`src/sdk/serialization/vector_types.rs:238`) |
| Implicaciones | Aditivo puro: no cambia firmas ni comportamiento de `perform_auto_recall`, `_governed`, `_scored` ni `RecallResult`. `RecallResult` no gana campos (evita romper callers por struct literal). Nuevos tipos `RetrieveOptions`/`RetrieveOutcome` se exportan por `vanta_memory::core::hooks::auto_recall` (módulo ya `pub`). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos o slices relevantes):**
  - `vanta-memory/src/core/hooks/auto_recall.rs:1-120` (tipos `RecalledMemory`, `RecallGovernance`), `:190-376` (`InjectionPolicy::allows`, `RecallResult`, `RecallMode`, `RecallScope`, `RecallConfig`), `:422-662` (entry points y `_inner`), `:703-760` (`read_scoped_records`), `:880-1077` (gates de conflicto en `search_records`, `is_adr_record`/`is_adr_superseded`), `:1150-1290` (`search_records_core`), `:1373-1823` (`mod tests`)
  - `vanta-memory/src/core/record/l1_reader.rs:90-140` (`read_active_namespace_records_with`, `is_active_record`)
  - `vanta-memory/src/core/record/scoring.rs:45-90` (`CompositeScoring`)
  - `vanta-memory/tests/recall_filters.rs:1-151`, `vanta-memory/tests/memg10_trust_gate.rs:1-224` (estilo de setup `InMemory`, `put_l1`, `AutoRecallParams`)
  - `src/sdk/serialization/vector_types.rs:205-243` (`AbstentionReason`), `src/sdk/search/page.rs:486-504` (precedente de abstención SCH-07)
  - `docs/dev/architecture/adr/ADR-0046-schema-v2-migracion-unica.md:160-219` (§D2 códigos estables de abstención)
  - `vantadb/native/src/lib.rs:1826-1918` (`MemoryRecallArgs`, `memory_recall` con `trust_aware`), `vantadb-mcp/src/handlers/tools.rs` (handler `memory_recall`, árbol sucio de otro carril)
- **Archivos referenciados hacia dentro:** `vanta-memory/src/core/hooks/mod.rs:10-15` re-exporta los entry points existentes (no se toca: fuera de zona); `auto_recall.rs` importa `vantadb::sdk::{Embedded, MemoryMetadata, ValidWindow}` (se suma `AbstentionReason`).
- **Archivos que referencian a los editados:** `vantadb/native/src/lib.rs:47-52` importa `perform_auto_recall_governed`/`_scored`; ninguno referencia `retrieve` aún (nuevo).
- **Veredicto impacto:** bajo — superficie nueva aditiva, cero cambios de comportamiento por default; el riesgo real (pre-mortem) es cambiar el default o duplicar los gates, mitigado delegando en `_inner` y comparando contra `_governed`/`_scored` en tests.

## Contrato

"`retrieve(db, params, embed, policy, options) -> Result<RetrieveOutcome, RecallError>` en `vanta_memory::core::hooks::auto_recall`:

(1) **compone** en vez de duplicar: delega en `perform_auto_recall_inner` con la `InjectionPolicy` (trust: ACL + tainted) y el `RecallConfig` (filtros/freshness FIND-286: `min_confidence`, `as_of_ms`, `valid_window`, `filters`) recibidos, y hereda los gates de conflicto existentes en ambos routes (`is_active_record` / `is_adr_superseded` / `superseded_by`, FIND-277 + PI-2);

(2) **default byte-idéntico**: `RetrieveOptions::default()` (`scoring: None`, `abstain: false`) devuelve `result` igual campo a campo a `perform_auto_recall_governed(db, params, embed, policy)` y `abstained == false`, `abstention_reason == None`; con `scoring: Some((s, now_ms))` reproduce `perform_auto_recall_scored`;

(3) **abstención opt-in** (SCH-07 / ADR-0046 §D2): con `abstain: true`, si la pasada no recordó ninguna memoria L1 (`result` es `None` o `recalled_memories` está vacío) → `abstained: true` y `abstention_reason: Some(AbstentionReason::NoCandidatesAboveThreshold)`; en cualquier otro caso `abstained: false`, `abstention_reason: None`;

(4) **sin abstención por default**: `abstain: false` nunca emite señal, aunque no haya memorias;

(5) **sin campos nuevos en `RecallResult`**: el contrato vive en `RetrieveOutcome { result, abstained, abstention_reason }` — los callers existentes no cambian."

## Spec (SDD)

| # | Decisión | Opciones | Default recomendado | Resuelto |
|---|----------|----------|--------------------|----------|
| 1 | Tipo del reason | A: reusar `vantadb::sdk::AbstentionReason` (ADR-0046 §D2) / B: enum nuevo en `vanta-memory` | A | elegido: códigos estables únicos en el wire (`no_candidates_above_threshold`, `all_quarantined`), ya exportado por `vantadb::sdk` |
| 2 | Forma del outcome | A: wrapper `RetrieveOutcome { result: Option<RecallResult>, abstained, abstention_reason }` / B: agregar campos a `RecallResult` | A | elegido: `RecallResult` no deriva `Serialize` y tiene callers por valor; el wrapper no rompe nada |
| 3 | Cuándo abstiene | A: `options.abstain && recalled_memories.is_empty()` / B: si `result.is_none()` | A | elegido: uma deny-all devuelve `Some` con `recalled_memories` vacío (payload de governance); la abstención debe cubrir "ninguna memoria llegó al gate", no solo "nada que inyectar" |
| 4 | Reason de recall | A: `NoCandidatesAboveThreshold` siempre / B: detectar `AllQuarantined` desde `governance.denied` | A | elegido: recall no tiene gate de cuarentena; `denied` es ACL no quarantine — mapear a `AllQuarantined` mentiría el código |
| 5 | Scoring | A: incluirlo en `RetrieveOptions` (`Option<(&CompositeScoring, u64)>`) / B: dejarlo fuera | A | elegido: compone MEMG-21 sin duplicar entry point; default `None` mantiene byte-idéntico |
| 6 | Exposición native/MCP | A: wiring en `vantadb/native` + `vantadb-mcp` en esta tarea / B: diferir a FIND | B | diferido por zona: `vantadb-mcp/src/handlers/tools.rs` está sucio (carril FIND-685) y `vantadb/native/src/lib.rs` está fuera de la zona declarada; documentado en Deuda |
| 7 | `src/rbac.rs` | A: tocar / B: no tocar | B | `src/rbac.rs` es `pub(crate)` server-only (RBAC per-namespace), no sustituye ni se compone con trust namespace-level del recall; sin cambios |

## Invariantes de dominio (handoff - MUST)

- **Invariantes a preservar:**
  - `perform_auto_recall`, `perform_auto_recall_governed`, `perform_auto_recall_scored` y `perform_auto_recall_inner` no cambian de firma ni de comportamiento (suites `recall`, `recall_filters`, `composite_scoring`, `memg10_trust_gate`, `ver04_governance` verdes sin edición).
  - `retrieve` con `RetrieveOptions::default()` == `perform_auto_recall_governed` campo a campo (incluido `governance.denied` en deny-all).
  - `retrieve` con `scoring: Some((&s, now))` == `perform_auto_recall_scored(..., &s, now)` campo a campo.
  - Trust (tainted/ACL) nunca inyecta por default y la denegación se reporta en `governance.denied` (VER-04, revisión F1: deny-all sigue devolviendo `Some`).
  - Un registro con `superseded_by` / ADR superseded nunca se recuerda en ninguno de los dos routes (`core_search: false/true`) — el gate está en `_inner`, no duplicado en `retrieve`.
  - Filtros FIND-286 (`min_confidence`, etc.) siguen viajando al core; `retrieve` no post-filtra.
- **Comandos de verificación:**
  - `cargo nextest run -p vanta-memory --test recall --test recall_filters --test composite_scoring --test memg10_trust_gate --test ver04_governance`
  - `cargo nextest run -p vanta-memory -E 'test(retrieve)'` (tests inline nuevos)
  - `cargo clippy -p vanta-memory --all-targets -- -D warnings`
  - `cargo fmt --check`
- **Deuda pendiente:** exposición por `memory_recall` (native) y el envelope MCP → FIND pendiente (ver `## Deuda técnica`).

## Recitation

| Campo recitation (MCP) | 📌 fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-320: contrato retrieve() trust-aware unificado` |
| `lastAction` | Steps 1-3 (task file + RED + GREEN) |
| `result` | `OK` ⇔ ✅ COMPLETED |
| `nextAction` | revisión `vanta-review` + commit local |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | cierre de wave 6 |

## Deuda técnica (Regla 6 - MUST)

**Saldo neto de deuda por PR:** sin deuda nueva de producción; el contrato reusa `AbstentionReason` y compone `_inner` (cero lógica duplicada). Diferido declarado (no bloquea el contrato de `vanta-memory`):

- **FIND pendiente (exposición):** cablear `retrieve` en `vantadb/native/src/lib.rs::memory_recall` (reemplazando las dos ramas `_scored`/`_governed` por `retrieve` con `RetrieveOptions`) y en el envelope MCP `memory_recall` (`vantadb-mcp/src/handlers/tools.rs` + `validation.rs`/schema) — fuera de la zona exclusiva de esta tarea (native fuera de zona; MCP con árbol sucio de FIND-685).

## Definition of Done (contrato multi-nivel - P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Tests inline en `auto_recall.rs` (composición trust+filtros+conflicto, abstención opt-in, default byte-idéntico vs `_governed` y `_scored`); 5 suites de recall verdes; clippy/fmt verdes |
| **Commit** | 1 commit atómico local vía `dev-tools/git-commit-isolated.ps1`, mensaje convencional `feat:` |
| **Release** | N/A (sin push/tag; `vanta-lead` decide versionado). Aditivo en crate `vanta-memory` → minor |

## Herramientas necesarias

- Rust stable del workspace (`cargo`, `cargo nextest`, `cargo clippy`, `cargo fmt`)
- `dev-tools/git-commit-isolated.ps1` (commit local aislado)
- Revisor: `vanta-review` (contexto fresco, P2-01)

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `ponytail`, `source-driven-development`, `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `context-engineering`, `documentation-skill`.

## Investigation Notes

- `AbstentionReason` es `#[non_exhaustive]` + `serde(rename_all = "snake_case")` (`src/sdk/serialization/vector_types.rs:235-243`); construir sus variantes desde `vanta-memory` está permitido (el atributo restringe el match exhaustivo, no la construcción) y llega vía `vantadb::sdk` (`src/sdk/mod.rs:42`).
- `page.rs:488-504`: la abstención de búsqueda solo se emite cuando hay threshold configurado; mismo criterio opt-in acá (`options.abstain`).
- `RecallResult` deriva `Debug, Clone, PartialEq, Eq` (sin `Serialize`); `RecallConfig` es `PartialEq` (no `Eq`); `RecallError` es `#[non_exhaustive]`.
- El conflicto ya está compuesto en `_inner`: route core (`search_records_core` + `search_records`, gates en `:892`/`:897`); route legacy (`read_active_namespace_records_with` fuerza `exclude_superseded: true`, `recall_list_filters` lleva los filtros FIND-286, ADR namespaces con `exclude_superseded: true` + `is_adr_superseded`).
- Una pasada deny-all devuelve `Some(RecallResult)` con `recalled_memories` vacío y `governance.denied` poblado (revisión F1, `:619-628`) — de ahí que la abstención mire `recalled_memories.is_empty()` y no `result.is_none()`.
- `unwrap`/`expect` están `deny` en workspace lints, pero `vanta-memory/src/lib.rs:3` los permite bajo `cfg(test)`; los tests inline pueden usarlos.

## Steps (Uphill / Downhill)

- [x] **Step 1 - Task file (Gate D):** crear `docs/dev/tasks/FIND-320.md` con contrato/spec/invariantes/medición.
- [x] **Step 2 - Slice 1 RED:** tests inline en `auto_recall.rs mod tests` para `retrieve` (abstención opt-in, default byte-idéntico vs `_governed`/`_scored`, composición trust+filtros+conflicto); compilar y confirmar que fallan porque `retrieve` no existe.
- [x] **Step 3 - Slice 1 GREEN:** `RetrieveOptions` + `RetrieveOutcome` + `retrieve()` envolviendo `_inner`; tests nuevos verdes.
- [x] **Step 4 - Verify:** 5 suites de recall + `-E 'test(retrieve)'` + clippy + fmt verdes.
- [x] **Step 5 - Review + commit:** revisión `vanta-review` (P2-01): ronda 1 CHANGES-REQUIRED (test vacuo) → fix → ronda 2 APPROVE. Commit local aislado.

**Evidencia de verificación (2026-12-16):**
- RED: `cargo nextest run -p vanta-memory --lib -E 'test(retrieve)'` → 5 errores de compilación `E0422/E0425/E0433` (`cannot find struct ... RetrieveOptions`, `cannot find function retrieve`) antes de implementar.
- GREEN (tests nuevos): `cargo nextest run -p vanta-memory --lib -E 'test(retrieve)'` → 5 tests run, 5 passed.
- GREEN (suites de recall): `cargo nextest run -p vanta-memory --test recall --test recall_filters --test composite_scoring --test memg10_trust_gate --test ver04_governance` → 43 tests run, 43 passed.
- GREEN (lib completa): `cargo nextest run -p vanta-memory --lib` → 460 tests run, 460 passed.
- `cargo clippy -p vanta-memory --all-targets -- -D warnings` → exit 0.
- `cargo fmt --check -p vanta-memory` → exit 0.
- Blast radius (codegraph, `retrieve`/`RetrieveOptions`/`RetrieveOutcome`): solo callers internos de tests; ningún crate externo depende aún. `check_index_coverage` sobre los dos paths citados: `no_recorded_issue`, freshness `metadata_changed` (índice del 2026-11-26 previo a esta edición) → los claims se apoyan en el source verbatim y en las suites, no en el grafo.

## Review (P2-01)

- **Revisor:** `vanta-review` (agente distinto, contexto fresco; sesión `ses_d7ded1511ffe1dqrfL7Q5Axgkv`; **mismo modelo** `opencode-go/subq-savant-1.4-free` por fallback declarado: el lanzamiento con el pin del revisor murió por límite del proveedor `Free usage limit reached`). Review independiente a nivel de agente/contexto, **no** de modelo.
- **Veredicto ronda 1:** 🔴 CHANGES-REQUIRED — 1 bloqueante: `retrieve_scoring_matches_scored_entry_point` era mutación-vacuo (el fixture no discriminaba: orden legacy y compuesto coincidían, así que pasar `scoring: None` dejaba el test verde). Premisa confirmada contra HEAD y contrato (1)/(3)/(4)/(5) aprobados; código de producción correcto.
- **Resolución:** fixture rediseñado (pesos importance-only + registros donde legacy ordena por overlap y el compuesto por prioridad) + guarda `assert_ne!(scored.recalled_memories, governed.recalled_memories)` para que el test no pueda volver a ser vacuo. Mutación reproducida por el implementador: con `options.scoring` → `None` en `retrieve`, `retrieve_scoring_matches_scored_entry_point` **FAIL** (`scoring options must reproduce perform_auto_recall_scored field by field`); revertido y 5/5 verdes.
- **Opcional adoptado:** el registro tainted del test de composición ahora lleva `agent_id: Some("default")` → sería elegible bajo `Agent` scope, así que el conteo de supervivientes caza una fuga de trust directamente (no solo vía `governance.denied`).
- **Opcional no adoptado:** re-export en `hooks/mod.rs` (fuera de zona; accesible por `vanta_memory::core::hooks::auto_recall::*`) — declarado en Notas.
- **Veredicto ronda 2:** ✅ APPROVE — el revisor re-ejecutó la mutación (`options.scoring` → `None`) y el test ahora falla con `left` (legacy) ≠ `right` (compuesto), confirmó 460/460 lib, 43/43 suites, clippy y fmt exit 0, y validó el opcional adoptado. Sin bloqueantes restantes.

## Notas

- `NOTICED BUT NOT TOUCHING`: `vanta-memory/src/core/hooks/mod.rs` (re-export de `retrieve`/`RetrieveOptions`/`RetrieveOutcome` para paridad con los entry points existentes) — fuera de la zona exclusiva; el módulo `auto_recall` ya es `pub`, así que el contrato es accesible por `vanta_memory::core::hooks::auto_recall::*`.
- `NOTICED BUT NOT TOUCHING`: `docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md`, `docs/dev/Backlog.md`, `docs/dev/reviews/2026-12-11-auditoria-completa-9-agentes.md`, `docs/pipeline-state.json`, `llms.txt` — prohibidos por instrucción del run.
- `src/rbac.rs` no tocado: RBAC per-namespace `pub(crate)` server-only, capa distinta al trust namespace-level del recall (`InjectionPolicy`).
