---
title: "MEMG-05: Residual multi-escritor real + ADR-0055 stale + MergePolicy sin consumidor"
kind: task
status: completed
description: "Residual multi-escritor cerrado por medición: ADR-0055 corregido (lock por engine desde FIND-661; HTTP/MCP entregados por FIND-303), MergePolicy::Supersede documentado con su consumidor real en put/FastGate, y el techo de vector clocks/transporte declarado post-1.0 con dueño vanta-arch y sin implementación"
tags: [vantadb, memory, multi-writer, merge, memg]
---

# MEMG-05: Residual multi-escritor real + ADR-0055 stale + MergePolicy sin consumidor

## Metadata
- **Plan file:** [2026-12-21-batch-01-prioridad-alta.md](../plans/2026-12-21-batch-01-prioridad-alta.md) (Task 17, wave 3)
- **Fuente:** fila `MEMG-05` del Backlog (épica padre) + fila 17 del plan del batch
- **Esfuerzo:** 🔴 3sem (appetite del plan) · corte real: docs/contrato
- **Prioridad:** 🟠 P1
- **Tipo:** Docs + Rust (docs de API pública; sin cambio de código de comportamiento)
- **Turns estimados:** 10-15
- **Medición:** `rg -n "fn merge_record" src/sdk/api/memory.rs` → `3348, 3364`; `rg -c "fn merge_record" tests/memory_multi_writer.rs` → `11`
- **Creado:** 2026-12-22T00:00
- **last-synced:** 2026-12-22T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (la decisión «vector clocks ahora o nunca» se resolvió: documentar el techo, no implementar)
- **Pendientes (downhill):** 0 steps (todos ejecutados al escribir esta recitation final)

> **Paso 0 (heredado del plan, re-verificado acá):** el merge existe
> (`merge_record` `src/sdk/api/memory.rs:3348`, `merge_record_inner` `:3364`;
> `resolve_merge` `src/sdk/merge.rs`; ADR-0055 `status: accepted`). La fila
> del Backlog cita `:2319` — **stale**: el símbolo está en `:3348`. `FIND-303`
> está **cerrada** (`docs/dev/tasks/complete/FIND-303.md`, `9f2484ce9`), así que
> «el trabajo pendiente se ejecuta vía FIND-303» está refutado.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `Embedded::merge_record` (`src/sdk/api/memory.rs:3348`) ← HTTP `POST /api/v2/records/merge` (`src/server/handlers.rs:251-268`) y MCP `memory_merge` (`vantadb-mcp/src/handlers/tools.rs:168,2166`); `MergePolicy` ← `MemoryInput::merge_policy` (`src/sdk/types/record.rs:343,410`) ← `put_one_with_frame` (`src/sdk/api/memory.rs:1668-1688`, único consumidor) |
| Callees | `resolve_merge`/`entrenchment`/`content_bytes` (`src/sdk/merge.rs`) → `put_record_exact_admitted` (`src/sdk/api/memory.rs:3160`) → engine (`purge_lock` write + insert); `merge_lock` = `StorageEngine::sdk_merge_lock` (`src/storage/engine/mod.rs:461`) clonado por wrapper (`src/sdk/builder.rs:109,239`) |
| Implicaciones | Sin cambio de comportamiento: solo docs (ADR-0055 consecuencias 6 y 8, docs del enum `MergePolicy`). Sin cambio de wire/serialización, sin cambio de API pública (golden `tests/api/public-api.txt` intacto), sin tocar `memory.rs` (MEMG-03, wave 4, queda sin conflicto). Los 11 tests de convergencia y los 26 de lib `merge` no cambian. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/merge.rs`, `src/sdk/merge_tests.rs`, `tests/memory_multi_writer.rs`, `docs/dev/architecture/adr/ADR-0055-multi-writer-merge-lww.md`, `.opencode/rules/api-contract.md`, `.opencode/rules/concurrency-async.md`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `src/sdk/mod.rs:28` (`pub use merge::{MergeOutcome, MergePolicy, MergeResult}`), `src/sdk/types/record.rs:343,410` (`MemoryInput::merge_policy` + builder), `src/sdk/api/memory.rs:31` (`use crate::sdk::merge::{resolve_merge, MergeDecision, MergeOutcome, MergeResult}`), `src/server/handlers.rs:251-268`, `vantadb-mcp/src/handlers/tools.rs:168,2166`
- **Archivos que referencian a los editados (referencias entrantes):** `docs/index.md` (generado desde frontmatter — sin cambio de frontmatter), `docs/api/{openapi.yaml,MEMORY_INTERCHANGE_FORMAT.md,MCP.md,HTTP_API.md,EMBEDDED_SDK.md}`, `docs/dev/research/{mgr-06-conflict-resolution,gobernanza-10-ambitos,gobernanza-validacion-proyecto}.md`, `docs/dev/architecture/adr/{README.md,ADR-0057,ADR-0071}`, task files `complete/{FIND-303,FIND-292,FIND-818,FIND-1042,MGR-06}.md`, `.opencode/skills/vantadb-mcp/SKILL.md`
- **Veredicto impacto:** bajo — los cambios son prosa dentro de docs existentes y comentarios doc de un enum público; ningún enlace, frontmatter, firma ni token wire cambia.

## Contrato

`cargo nextest run --profile audit -p vantadb --test memory_multi_writer` (11/11) + `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'` (26/26) pasan, y el residual queda cerrado de forma verificable: ADR-0055 sin la consecuencia stale, `MergePolicy::Supersede` con su consumidor documentado (medido), y el techo de vector clocks/transporte documentado con dueño declarado.

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | `MergePolicy::Supersede` ¿documentar o retirar? | A: documentar la semántica real (A: 0 cambio de API; B: retirar la variante = breaking público → Gate D + ADR de deprecación) | A | ✅ decidido-por-evidencia: `rg -n "MergePolicy::" src` → `src/sdk/api/memory.rs:1670` (consumidor parcial real en `put_one_with_frame`); retirarla rompe el golden `public-api.txt:6220` y el wire `supersede` |
| 2 | Vector clocks ¿ahora? | A: documentar el techo y el dueño (post-1.0); B: implementarlos (2-3sem, sin consumidor de transporte, fuera de este corte) | A | ✅ decidido-por-evidencia: ADR-0055 ya los rechazó para v1 (`Alternatives Considered` → upgrade path); el prompt de la tarea prohíbe implementarlos sin dueño |
| 3 | ¿Corregir también la consecuencia 6 (bindings/transporte)? | A: sí, 2 líneas (HTTP/MCP entregados por FIND-303; event-log sigue sin dueño); B: solo la 8 (dejar otra frase refutada en el mismo ADR) | A | ✅ decidido-por-evidencia: `af0928aa1` (FIND-303) entregó HTTP+MCP; `rg merge_record vantadb-python vantadb-wasm` → 0 |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el orden total de merge `(updated_at_ms, content bytes)` y la convergencia de los 11 tests; `MergePolicy` sigue serializando `last_write_wins`/`supersede`; el golden `tests/api/public-api.txt` no cambia; `memory.rs` no se toca (MEMG-03 depende de él).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --test memory_multi_writer` · `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'` · `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs`
- **Deuda pendiente:** ninguna nueva. El residual post-1.0 (event-log de sync entre dispositivos + upgrade a vector clocks) queda documentado en ADR-0055 con dueño de diseño `vanta-arch`, sin tarea activa (decisión explícita: no se implementan CRDTs sin dueño).

## Recitation

| Campo recitation (MCP) | Valor |
|------------------------|-------|
| `activeGoal` | MEMG-05: residual multi-escritor real + ADR-0055 stale + MergePolicy sin consumidor |
| `lastAction` | ADR-0055 (Decision 5; consecuencias 6 y 8) corregidas; `MergePolicy` documentado en `merge.rs`; contrato 11/11 + 26/26 (+ lib completa 3078/3078, public_api 8/8); review P2-01 ✅ approve por `vanta-review` (contexto fresco) con 2 Medium + 4 Low aplicados |
| `result` | OK |
| `nextAction` | ninguno (MEMG-03 continúa la cadena en wave 4, independiente: esta tarea no toca `memory.rs`) |
| `contract` | ver § Contrato + Invariantes de dominio (verificación ejecutada, evidencia por claim abajo) |
| `nextTask` | MEMG-03 |

`contract`:

    contract:
      verificacion: cargo nextest run --profile audit -p vantadb --test memory_multi_writer → 11 passed · cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)' → 26 passed
      evidencia:
        - claim: ADR-0055 consecuencia 8 describía un lock por handle superado por FIND-661
          evidencia: src/storage/engine/mod.rs:456-461 (sdk_merge_lock/sdk_supersede_lock engine-owned) + src/sdk/builder.rs:102-109,239
          confianza: alta
        - claim: MergePolicy::Supersede TIENE consumidor (refuta «sin consumidor»)
          evidencia: src/sdk/api/memory.rs:1668-1688 (put_one_with_frame, FastGate Supersede band)
          confianza: alta
        - claim: event-log de sync entre dispositivos y vector clocks no tienen tarea activa
          evidencia: docs/dev/tasks/complete/FIND-303.md (cerrada) + rg en docs/dev/Backlog.md (única fila: MEMG-05, ahora removida)
          confianza: media (ausencia por búsqueda; el ADR queda como registro)
      artefactos:
        - docs/dev/architecture/adr/ADR-0055-multi-writer-merge-lww.md
        - src/sdk/merge.rs
        - docs/dev/tasks/MEMG-05.md
      invariantes: convergencia 11/11; orden total (updated_at_ms, content bytes); MergePolicy wire intacto; memory.rs sin tocar
      deuda: ninguna nueva
      queda_pendiente: el residual post-1.0 (transporte event-log + vector clocks) queda documentado en ADR-0055 con dueño de diseño vanta-arch y sin tarea activa

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda. (No se introduce código; se documenta un techo existente en vez de implementarlo sin dueño.)

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | ✅ residual cerrado: ADR corregido + MergePolicy documentado + techo/dueño declarado; contrato 11/11 + 26/26 |
| **Commit** | ✅ commit local atómico `docs(MEMG-05)`, conventional, verificado con `git-commit-isolated.ps1` |
| **Release** | N/A — sin cambio de código de producto ni de API; `dev-tools/verify.ps1` completo no aplica a una tarea docs-only (justificado en Notas) |

## Herramientas necesarias

- Terminal Rust (cargo check/clippy/nextest) — los MCP de Rust están deshabilitados por default
- codegraph_codegraph_explore / codebase-memory-mcp (blast radius)
- `node scripts/docs/*.mjs` (gates de docs)

**Skills cargadas (SDP):** `progreso` (cierre + registro en avance) · `documentation-skill` (edición de ADR/docs bajo `docs/`) · `test-driven-development` y `writing-plans` (ya embebidas en las instrucciones del agente; sin lógica nueva que testear). SDP v2 no disponible en esta sesión (declarado en el plan: `campaign_discover_skills_v2` no disponible) → inferidas del catálogo.

## Investigation Notes

- `merge_record_inner` (`memory.rs:3364-3455`) toma `merge_lock` (`:3406`), resuelve con guard de lectura de `purge_lock` (drop antes de escribir), decide con `resolve_merge` y escribe con `put_record_exact_admitted` (`:3443`) que toma el guard de escritura. `put` concurrente vs merge sigue fuera de v1 (ADR-0055 límite 4).
- `MergePolicy` no participa de `merge_record`: es campo de `MemoryInput`, consumido solo en `put_one_with_frame` (`:1668-1688`): `merge_policy != Some(LastWriteWins)` → la banda Supersede del FastGate marca `superseded_by` (mismo comportamiento para `None` y `Some(Supersede)`).
- `FIND-661` hizo engine-owned los locks SDK (`sdk_merge_lock`, `sdk_supersede_lock`, etc.): dos handles `from_engine` sobre el mismo engine comparten serialización. `merge.rs:37-40` ya lo decía; el ADR no.
- `FIND-303` (cerrada, `9f2484ce9`) entregó HTTP + MCP; su task file tiene frontmatter `status: in-progress` con cuerpo COMPLETED (fuera de mi zona: se anota, no se toca).
- `MEMG-05` rollout: `merge_record` no está expuesto en Python/WASM/TS (`rg merge_record vantadb-python vantadb-wasm` → 0).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — «vector clocks ahora o nunca» resuelto: nunca en este corte; se documenta el techo |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — no aplica: no se toca input de usuario, auth, datos ni dependencias; solo prosa de docs. El path de merge ya valida en su frontera y no cambia.
- [x] **PERFORMANCE** — no aplica: sin cambio de código ni de hot path (los locks y el orden de merge no cambian).

## Steps

### Step 1: Corregir las consecuencias stale del ADR-0055
- **Archivos:** `docs/dev/architecture/adr/ADR-0055-multi-writer-merge-lww.md`
- **Acción:** errata fechada en la consecuencia 8 (lock por engine, FIND-661, con refs `engine/mod.rs:456,461` + `builder.rs:109,239`) y actualización de la consecuencia 6 (HTTP/MCP entregados por FIND-303 `af0928aa1`; event-log/vector clocks post-1.0, dueño de diseño `vanta-arch`, sin tarea activa).
- **Verify:** `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs`
- **Estado:** ✅

### Step 2: Documentar la semántica real de `MergePolicy`
- **Archivos:** `src/sdk/merge.rs`
- **Acción:** doc del enum + variantes: consumido por `put_one_with_frame` (`memory.rs:1668-1688`), NO por `merge_record`; `LastWriteWins` opta por salir de la banda Supersede; `Supersede` = mismo comportamiento que el default `None`; tokens wire `last_write_wins`/`supersede`. Nota en el module doc.
- **Verify:** `cargo check -p vantadb` + `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'`
- **Estado:** ✅

### Step 3: Re-medir la premisa y re-correr el contrato
- **Archivos:** ninguno
- **Acción:** re-ejecutar la `Medición:` de la fila y los dos comandos del contrato; gates de docs.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test memory_multi_writer` + `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'`
- **Estado:** ✅

### Step 4: Review P2-01 adversarial (agente distinto)
- **Archivos:** diff de la tarea
- **Acción:** review por `vanta-review` (tier adversarial: `src/sdk/**` en el diff), con premisa H-07 re-ejecutada.
- **Verify:** veredicto registrado en §Review
- **Estado:** ✅

### Step 5: Cierre (Backlog + avance + plan + commit local)
- **Archivos:** `docs/dev/Backlog.md`, `docs/dev/avance/activo/vanta-memory.md`, `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md`, `docs/dev/tasks/complete/MEMG-05.md`
- **Acción:** eliminar la fila MEMG-05 del Backlog (hecho); registrar en avance; marcar la fila del plan ✅; commit local `docs(MEMG-05)` con el helper aislado. El hash no es auto-referenciable desde el archivo commiteado: el commit es este mismo cambio.
- **Verify:** `& ./dev-tools/git-commit-isolated.ps1 -Message "docs(MEMG-05): ..." -Paths ... -ExpectPresent ... -ExpectAbsent 'docs/dev/Backlog.md::| `MEMG-05` |'`
- **Estado:** ✅ (commit local `docs(MEMG-05)`, sin push)

## Dependencias

- MEMG-03 (wave 4): depende de esta por zona compartida `memory.rs` — esta tarea NO toca `memory.rs`, así que no deja conflicto.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente distinto, contexto fresco; tier adversarial por `src/sdk/**`).
- **Premisa (H-07):** confirmada — `rg -n "fn merge_record" src/sdk/api/memory.rs` → 3348/3364 (+ 5103/5813 de tests); `rg -c "fn merge_record" tests/memory_multi_writer.rs` → 11; la fila del Backlog citaba `:2319` (stale) y `FIND-303` está cerrada (`complete/`). Re-ejecutada por el revisor, no auto-reportada.
- **Enfoque:** ✅ correcto — errata factual legítima (la Decision queda intacta, fechada y atribuida), documentar `MergePolicy` (API pública con consumidor parcial) en vez de retirarla, techo/dueño declarados sin implementar CRDTs.
- **Cómo se probó:** contrato re-ejecutado por el revisor: `memory_multi_writer` 11/11 · `--lib -E 'test(merge)'` 26/26; `check-links` 0 markdown rotos · `check-docs` gating all clear; `gen-index --check` stale (se regenera en este mismo commit).
- **Findings:** 0 Critical/High · 2 Medium · 4 Low. Resolución: M1 (auto-certificación: este dictamen queda registrado y Steps/recitation son consecuentes) · M2 (`gen-index.mjs --write` en este commit) · L1 (pareo de líneas ADR-0055 corregido: `:456` = supersede, `:461` = merge; clones `builder.rs:108-109,238-239`) · L2 (`resolve_merge` sin número de línea; era `:215`) · L3 (`merge.rs:37-40`) · L4 (juicio del revisor: la errata se mantiene; Decision 5 anotada «engine-owned desde FIND-661»).
- **Veredicto:** ✅ approve (sin Critical/High)

## Notas

- Sin cambio de código de comportamiento: el `git diff` de `src/` es solo comentarios doc (`merge.rs`). `memory.rs` queda intacto para MEMG-03.
- `MEMG-05` se remueve del Backlog al cerrar (política `progreso` Trigger 1); el registro vive en `docs/dev/avance/activo/vanta-memory.md`.
- `ponytail:` el residual post-1.0 no se implementa: el techo (skew de reloj, LWW explícito, sin transporte entre dispositivos) queda en el ADR; el upgrade a vector clocks se retoma cuando exista un transporte dueño.
- Fuera de zona: `docs/dev/tasks/complete/FIND-303.md` tiene frontmatter `status: in-progress` con cuerpo COMPLETED (se anota, no se toca).
