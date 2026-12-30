---
title: "MGR-06 — Resolución de conflictos entre axiomas (AGM/TMS): spec + slice mínimo"
kind: task
status: completed
description: "Spec del modelo AGM/TMS para conflictos entre axiomas (justificaciones IN/OUT, nogoods, retirada) + slice mínimo de entrenchment en src/sdk/merge.rs sin cambiar comportamiento ni API pública"
tags: [vantadb, memory-governance, agm, tms, conflict-resolution]
---

# MGR-06: Resolución de conflictos entre axiomas (AGM/TMS) — spec + slice mínimo

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` (Task 10)
- **Fuente:** fila `MGR-06` de `docs/dev/Backlog.md` (línea 277) + plan Task 10
- **Esfuerzo:** 🟠 (appetite 3d; estimado ~1d: spec + slice chico)
- **Prioridad:** 🔴 Alta
- **Tipo:** Mixto (Docs + Rust core)
- **Turns estimados:** 15-30 (🟡)
- **Medición (entrada, H-02):** `rg -n "detect_conflicts|resolve_conflict" src vanta-memory` → 0 matches (exit 1); `git cat-file -e 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` → exit 0; `git cat-file -e HEAD:docs/dev/research/archive/Investigacion-plan.md` → exit 128 (fatal: path does not exist) · al cerrar: idéntico
- **Creado:** 2026-12-22T06:20
- **last-synced:** 2026-12-22T06:45
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 (modelo AGM/TMS y componentes de entrenchment resueltos en el research-doc §3-§8; preguntas de producto al owner en §12)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `resolve_merge` ← `merge_record_inner` (`src/sdk/api/memory.rs:3416-3454`, match sobre `MergeDecision`); `pub(crate)` nuevo `entrenchment` solo lo consume `resolve_merge` y sus tests inline |
| Callees | `crate::error::{Error, Result}` · `crate::sdk::types::MemoryRecord` · `serde` (postcard en `content_bytes`) · `std::cmp::Ordering` |
| Implicaciones | Sin cambio de API pública (`MergePolicy`/`MergeOutcome`/`MergeResult` intactos, `src/sdk/mod.rs:28` sin tocar); decisiones de merge byte-idénticas (mismo order key); `src/sdk/merge_tests.rs` queda verde sin modificarse; serialización/wire intacta; `vanta-memory/tests/l1_contradiction.rs` no depende del módulo |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/merge.rs` (155L) · `src/sdk/merge_tests.rs` (188L) · `vanta-memory/tests/l1_contradiction.rs` (727L) · `vantadb-mcp/src/axioms.rs` (65L) · `.opencode/rules/api-contract.md` · `.opencode/rules/server-mcp.md` · `docs/dev/research/mgr-05-entity-resolution.md` (plantilla) · `docs/dev/tasks/complete/MGR-05.md` (plantilla)
- **Archivos leídos (secciones):** `src/sdk/api/memory.rs` (`merge_record`/`merge_record_inner` 3300-3455, `supersede` 3457-3583) · `src/sdk/types/record.rs:440-599` · `vanta-memory/src/core/record/lifecycle.rs:53-118` · `vanta-memory/src/core/dream/mod.rs` (`resolve_contradictions` 361-423, `validate_axiom_trust_guard` 188-198) · `vantadb-mcp/src/handlers/tools.rs:3040-3179` · `docs/specs/SPEC.md:1-60` · `docs/dev/strategy/ROADMAP-v0.7.md:1-60` · `docs/dev/architecture/adr/ADR-0028-core-decay-supersession.md` · `ADR-0055-multi-writer-merge-lww.md`
- **Archivos referenciados hacia dentro (imports/deps):** `crate::error` · `crate::sdk::types::MemoryRecord` · `serde` · `std::cmp::Ordering`
- **Archivos que referencian a los editados (referencias entrantes):** `src/sdk/api/memory.rs` (`resolve_merge`, `MergeDecision`), `src/sdk/mod.rs:28` (re-export), `src/sdk/merge_tests.rs` (`super::{content_bytes, resolve_merge, MergeDecision, MergeOutcome, MergeResult}`), `tests/` del área SDK
- **Veredicto impacto:** 🟢 bajo — cambio interno (`pub(crate)`), mismo order key, sin tocar wire/serialización/API pública

## Contrato

"`cargo nextest run --profile audit -p vanta-memory --test l1_contradiction` pasa y el comportamiento específico es: spec AGM/TMS entregada en `docs/dev/research/mgr-06-conflict-resolution.md` + `entrenchment` implementado en `src/sdk/merge.rs` sin cambio de comportamiento de merge ni de API pública. Gate adicional del slice (no reemplaza el del plan): `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'` pasa (26/26)."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Qué formalismo gobierna? | A: belief base + TMS IN/OUT + AGM entrenchment como selection function / B: AGM belief set clásico (closure) / C: heurística actual | A | ✅ decidido-por-evidencia: los records no tienen entailment (texto + metadata; sin oracle de clausura) y la contradicción es oracle-relative (MEMG-01 la decide un LLM) → SEP §5 belief bases |
| 2 | ¿Contracción AGM completa o retirada? | A: severe withdrawal (retirada suave, sin Recovery) / B: partial meet con Recovery | A | ✅ decidido-por-evidencia: `superseded_by` es puntero único y no se re-escribe (`l1_writer.rs:424-430`, test `already_superseded_target_is_not_remarked`) ⇒ Recovery no puede valer; SEP §2.3 |
| 3 | ¿Dónde viven las justificaciones IN/OUT? | A: edge set del grafo + `superseded_by` como puntero primario / B: campo nuevo `Vec` en `MemoryRecord` (schema v3 breaking, dueño MEMG-25) | A hoy, B post-1.0 | ✅ decidido-por-evidencia: `LABEL_SUPERSEDED_BY`/`LABEL_SUPERSEDES_EDGE` ya materializan el set (`src/sdk/api/graph.rs:26-27`, `src/sdk/api/memory.rs:3560-3575`); `MemoryRecord` es zona de MEMG-25 |
| 4 | ¿Entrenchment? | A: orden total determinista explícito>derived, confianza>reloj>tie-break de contenido / B: prioridad+created_at (dream) / C: LLM decide (L1) | A | ✅ decidido-por-evidencia: B/C ya existen y divergen (`dream/mod.rs:402-408` vs `merge.rs:159-186`); el floor determinista (reloj, contenido) ya es el de merge y es el único total y convergente |
| 5 | ¿Slice mínimo de esta tarea? | A: `entrenchment` explícito en `src/sdk/merge.rs` (order + basis + same_content + is_conflict) / B: nogood persistido (fuera de zona) / C: nada | A | ✅ decidido-por-evidencia: A cabe en la zona exclusiva y formaliza el selection function que `resolve_merge` ya aplica; B exige storage/schema fuera de zona; C no avanza |
| 6 | ¿Retrieval de OUT beliefs? | A: excluir superseded por default / B: mantener visible (hoy) | A propuesto | ⏳ **decisión del owner** (§12 pregunta 1) — hoy `exclude_superseded` default `false` (`record.rs`/`MemoryListOptions`) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. Decisiones de merge byte-idénticas: mismo order key `(updated_at_ms, content bytes)` y mismo conflict flag.
  2. API pública sin cambios: `MergePolicy`/`MergeOutcome`/`MergeResult` intactos; solo `pub(crate)` nuevo.
  3. `src/sdk/merge_tests.rs` verde **sin modificarse** (si hubo que tocarlo, el slice cambió comportamiento).
  4. `vanta-memory/tests/l1_contradiction.rs` verde (contrato).
  5. `superseded_by` sigue siendo el puntero canónico; no se toca `MemoryRecord` (zona MEMG-25).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vanta-memory --test l1_contradiction` · `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'` · `cargo clippy -p vantadb --all-targets -- -D warnings` · `cargo fmt --check` · `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; pwsh scripts/validate-docs-coverage.ps1`
- **Deuda pendiente:** justificaciones múltiples en schema v3 (MEMG-25)/edge set como política, persistencia de nogoods, entrenchment único compartido (hoy 2 órdenes declarados divergentes + L1 sin orden), CARE en retrieval, `detect_conflicts`/`resolve_conflict` como tools.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# MGR-06: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | Siguiente tarea del plan file |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** ≤ 0.

- **Pagada:** el selection function del merge deja de ser implícito en un `match` ad-hoc: queda nombrado (`entrenchment`), con basis explícita (reloj vs tie-break) y tests de antisimetría.
- **Nueva:** ninguna (estructura + 4 tests en el mismo archivo; sin alloc extra en el path de merge más allá de la ya existente).
- **Pre-existente declarada (no se empeora):** dos órdenes de entrenchment declarados y divergentes (merge vs dream) + L1 sin orden explícito (decide el LLM); `superseded_by` único; `mark_contradiction` no cierra la ventana de validez; `resolve_axioms` sirve axiomas superseded.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato del plan se cumple + fmt/clippy/nextest del área + research-doc con modelo AGM/TMS |
| **Commit** | Commit atómico local conventional vía `dev-tools/git-commit-isolated.ps1`, `git diff` limpio, verificación mecánica |
| **Release** | N/A — sin bump ni publish (lo cubre el cierre del batch por el lead) |

## Herramientas necesarias

- cargo nextest / clippy / fmt (regla dura `-p`)
- `campaign_verify_cmd` por step; docs gates `scripts/docs/*.mjs`
- codegraph / codebase-memory-mcp para blast radius

**Skills cargadas (SDP):** no hay SDP server en esta sesión (`campaign_discover_skills_v2` no disponible); inferidas del catálogo por tarea: `brainstorming` (modelo formal abierto) · `spec-driven-development` (spec antes de código) · `writing-plans` · `documentation-and-adrs` · `source-driven-development` (AGM/TMS/CARE contra fuentes) · `test-driven-development` (slice con tests primero) · `doubt-driven-development` (revisión adversarial del modelo). `web-research` no es una skill del catálogo: investigación hecha inline con `webfetch` a SEP/Wikipedia/arXiv.

## Investigation Notes

- **Premisa confirmada:** `rg -n "detect_conflicts|resolve_conflict" src vanta-memory` → 0 matches (exit 1). Solo aparecen como `[PROPUESTA]` en `docs/specs/SPEC.md:19` y `docs/dev/strategy/ROADMAP-v0.7.md:28,37`.
- **Spec inicial (fusionado D4):** `git show 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` §Governance → el único sketch es `db.detect_conflicts(namespace="prefs")` que imprime conflictos; no define modelo, ni IN/OUT, ni nogoods, ni retirada.
- **Piezas reutilizables:** `superseded_by`+`superseded_at_ms` (`record.rs:474-482`), ventana de validez (`is_valid_at:563`, `validity_overlaps:570`), `supersede()` (`src/sdk/api/memory.rs:3466`), `mark_contradiction` (`vanta-memory/src/core/record/lifecycle.rs:96`), `resolve_contradictions` (`vanta-memory/src/core/dream/mod.rs:382`), edges `superseded_by`/`supersedes_edge` (`src/sdk/api/graph.rs:26-27`), axioms namespace (`vantadb-mcp/src/axioms.rs:39-65`), TrustGuard (`vanta-memory/src/core/dream/mod.rs:189`), merge LWW+conflicto (`src/sdk/merge.rs`).
- **Huecos medidos:** (a) `mark_contradiction` setea `superseded_by` pero **no** `superseded_at_ms`/`invalid_at_ms` → `is_valid_at` sigue `true` para un contradicho; (b) puntero único: la segunda contradicción se descarta; (c) `resolve_axioms` lista con `exclude_superseded:false` → sirve axiomas OUT; (d) `write_axiom` no chequea conflicto contra axiomas existentes; (e) `delete_axiom` es borrado duro sin registro de retirada; (f) dos órdenes de entrenchment declarados y divergentes (merge vs dream) + L1 sin orden, y la confianza no participa en ninguno.
- **Referencia teórica verificada:** AGM/entrenchment (SEP `logic-belief-revision`), TMS justificaciones/ATMS (Wikipedia `Reason maintenance`, Doyle 1979, de Kleer 1986), conflict-aware memory (arXiv 2508.15253 CARE, 2610.38573 CALM, 2608.08236 LatticeMind, 2605.20926 MemConflict).
- **Solape declarado:** MEMG-01 (detección) ya cerrada; MGR-12 (confidence) define el score que el entrenchment consumirá; MEMG-25 es dueña de `record.rs` (schema).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% (3/3 steps ✅ tras el cierre) |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY:** no toca trust boundaries nuevos. El modelo AGM documenta el trust gate existente (`validate_axiom_trust_guard` = revisión no priorizada) y la poisoning defense de axioms (`vantadb-mcp` R-5 de servidor). Sin dependencias nuevas.
- [x] **PERFORMANCE:** `resolve_merge` no cambia el order key ni agrega allocs: `entrenchment` reusa `content_bytes` una vez por record (el mismo encode postcard de hoy). Nunca hot path de search; sin bench requerido (Regla 9 no aplica: no hay optimización).

## Steps

### Step 1: Research-doc con la spec AGM/TMS
- **Archivos:** `docs/dev/research/mgr-06-conflict-resolution.md`
- **Acción:** escribir el modelo (belief base, IN/OUT, nogoods, retirada, entrenchment, revision, CARE), evidencia §0, placement ADR-0070, fasing y preguntas al owner.
- **Verify:** `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs`
- **Estado:** ✅ COMPLETED

### Step 2: Slice mínimo `entrenchment` en merge
- **Archivos:** `src/sdk/merge.rs`
- **Acción:** tests inline RED primero (basis Clock vs ContentTieBreak, `is_conflict`, antisimetría), luego `Entrenchment`/`EntrenchmentBasis`/`entrenchment` y `resolve_merge` delegando; `same_content` unifica la rama de contenido idéntico.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'`
- **Estado:** ✅ COMPLETED

### Step 3: Verify full + review + cierre
- **Archivos:** `docs/dev/Backlog.md`, `docs/dev/avance/investigaciones.md`, `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md`
- **Acción:** contrato + verify full + review P2-01 (agente distinto) + commit local; retirar fila del Backlog y registrar en avance.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --test l1_contradiction` + `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'` + clippy/fmt + docs gates
- **Estado:** ✅ COMPLETED

## Dependencias

- MGR-01 ✅ (`ADR-0070-governance-placement.md`).
- Solape: MEMG-01 (detección, cerrada), MGR-12 (confidence), MEMG-25 (record.rs).

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** vanta-review (subagente, contexto fresco, sesión `ses_d638a46aaffePikZ8EE4Y1hmTo`). El pin del rol no estaba disponible → fallback declarado al modelo de la sesión (`subq/subq-savant-1.4`), mismo modelo del autor en contexto fresco; ver caveat abajo.
- **Premisa (H-07):** confirmada — re-ejecutada por el revisor: `rg -n "detect_conflicts|resolve_conflict" src vanta-memory` → 0 matches (exit 1); `git cat-file -e 29d1eefbe^:...` → exit 0; `git cat-file -e HEAD:...` → exit 128.
- **Enfoque:** revisó si la spec decide (no describe), si la clasificación severe-withdrawal se sostiene contra el SEP vivo, si el slice es el mínimo y si el contrato cubre el código cambiado.
- **Cómo se probó:** el revisor re-corrió por sí mismo el contrato (15/15), los lib tests del merge (26/26), `cargo fmt --check` y los docs gates; no aceptó números auto-reportados.
- **Rondas:**
  - r1 ❌ changes-required: (P1) task file marcado COMPLETED sin §Review; (P1) cierre marcado ✅ sin estar hecho; (P1) citas de línea stale de `merge.rs` (ya corregidas antes de la lectura); (P2) «22 campos» → 23 medidos; (P2) conteo de nogood no reproducía; (P2) «tres órdenes» sin evidencia del tercero; (P2) el contrato del plan no toca el crate del slice; (P2) path `graph.rs` impreciso.
  - r2 solicitado (misma sesión): re-verificar los 8 findings tras los fixes.
  - r2 ❌ changes-required: finding 6 still-open (`task :66` «3 órdenes»), comando de §0 sin evidencia del lado merge, contadores incoherentes con ⏳. Corregidos.
  - r3 ✅ **approve** (los 3 puntos cerrados; nit cosmético del % aplicado).
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas (los conteos stale se re-midieron); sin done sin verificar (el contrato y el slice se re-corrieron); sin "todo OK" con fallo parcial; cada claim con comando; el cierre se ejecuta antes de marcar ✅.
- **Caveat de independencia:** mismo modelo del autor en contexto fresco por indisponibilidad del pin (`OpenCode Go is active` → fallback). Precedente: `MGR-03`/`MGR-05`; el waiver del owner se declara en §Notas.
- **Veredicto:** ✅ approve (ronda 3)

## Notas

- Review P2-01 en 3 rondas (vanta-review, contexto fresco `ses_d638a46aaffePikZ8EE4Y1hmTo`): r1 changes-required (8 findings) → r2 changes-required (1 still-open + 2 P2) → r3 approve. Caveat: mismo modelo del autor en contexto fresco (pin no disponible → fallback declarado); waiver del owner para review degradado (HARD-07 `degraded`).
- `superseded_by` único no se toca (zona MEMG-25); la spec lo declara como límite y propone el edge set como justification store.
- `MergePolicy::Supersede` sí tiene consumidor parcial: import (`src/sdk/api/memory.rs:1670` compara contra `LastWriteWins`).
- `docs/dev/Backlog-negocio.md` tiene WIP ajeno: prohibido tocarlo.
