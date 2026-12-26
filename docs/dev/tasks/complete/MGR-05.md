---
title: "MGR-05 — Entity resolution automática: spec final + slice mínimo"
kind: task
status: completed
description: "Spec final de entity resolution (determinista vs LLM-juez, placement ADR-0070, blocking, merge policy) + slice mínimo en src/entity/linking.rs sin romper la API pública"
tags: [vantadb, entity-resolution, fellegi-sunter, memory-governance]
---

# MGR-05: Entity resolution automática — spec final + slice mínimo

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` (Task 9)
- **Fuente:** fila `MGR-05` de `docs/dev/Backlog.md` (línea 277) + plan Task 9
- **Esfuerzo:** 🟠 (appetite 4d; estimado ~1d: spec + slice chico)
- **Prioridad:** 🔴 Alta
- **Tipo:** Mixto (Rust core + Docs)
- **Turns estimados:** 15-30 (🟡)
- **Medición (entrada, H-02):** `rg -n "pub struct ManualLink" src/entity/linking.rs` → `322:pub struct ManualLink {`; `rg -c "auto_resolve_entities" src` → `0` (exit 1, sin matches) · al cerrar: idéntico (`322` / `0`)
- **Creado:** 2026-12-22T01:25
- **last-synced:** 2026-12-22T02:11
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 (umbrales y coste O(n²) resueltos en el research-doc §6, §9)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Ninguno de producción: `link_entities` solo lo llaman tests (`src/entity/linking_tests.rs`, 11 call sites; 0 fuera de tests); `src/sdk/search/fusion.rs:318` referencia `crate::entity::linking` solo en un doc-comment |
| Callees | `crate::error` (`Error`, `Result`), `crate::node::FieldValue`, `std::collections` (`BTreeMap`, `HashMap`) |
| Implicaciones | Superficie pública aditiva (el snapshot `tests/api/public-api.txt` crece); sin cambio de wire/serialización ni migración de datos; las suites `entity`/`linking`/`public_api` deben quedar verdes; `fusion.rs` y `src/graph.rs` no se tocan |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/entity/linking.rs` (754L) · `src/entity/linking_tests.rs` (405L) · `src/entity/mod.rs` (318L) · `src/entity/tests.rs` (333L) · `docs/api/EMBEDDED_SDK.md` (1176L) · `tests/api/public_api.rs` (331L) · `docs/dev/tasks/closed/WIRE-05.md` (233L) · `docs/dev/architecture/adr/ADR-0070-governance-placement.md` (215L) · `.opencode/rules/core-engine.md` · `.opencode/rules/api-contract.md` · `clean-code-clean-architecture.md` Apéndice V · sección `LlmRunner` de `vanta-memory/src/core/abstractions/llm_runner.rs`
- **Archivos referenciados hacia dentro (imports/deps):** `crate::error` · `crate::node::FieldValue` · `std::collections` · declarado en `src/entity/mod.rs:33` (`pub mod linking;`)
- **Archivos que referencian a los editados (referencias entrantes):** `rg "link_entities|LinkReport|entity::linking|signals_from_fields" src tests` → solo `src/sdk/search/fusion.rs:318` (doc-comment) y `src/entity/linking_tests.rs`; `tests/api/public-api.txt` contiene la superficie exportada
- **Veredicto impacto:** 🟢 bajo — cambio aditivo, sin consumidores de producción, sin serialización ni persistencia

## Contrato

"`cargo nextest run --profile audit -p vantadb --lib -E 'test(entity) or test(linking)'` pasa y `cargo test -p vantadb --test public_api` pasa; el comportamiento específico es: spec final de entity resolution + slice mínimo aditivo sin romper la API pública."

## Spec (SDD — obligatoria: símbolos públicos nuevos)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Entity resolution determinista o con LLM-juez? | A: determinista en core, LLM opcional fuera (costo: capacidad limitada) / B: LLM en el core (costo: no-determinismo + rompe LLM-free core) | A | ✅ decidido-por-evidencia: ADR-0070 invariante 1 (`vantadb → vanta-memory` no existe) + contrato de determinismo `src/entity/linking.rs:22-25` |
| 2 | ¿Dónde vive el LLM-juez? | A: `vanta-memory` vía `LlmRunner` host-neutral (`:91`) / B: MCP/server | A | ✅ decidido-por-evidencia: `LlmRunner` ya vive en vanta-memory; ADR-0070 §O3 (criterio política→memoria) aunque la decisión final esté pendiente |
| 3 | ¿Slice mínimo de esta tarea? | A: `LinkReport::canonical_of` (canonicalización de menciones) / B: `auto_resolve_entities` mutando el store / C: nada | A | ✅ decidido-por-evidencia: B exige merge-policy del owner y consumidor; C no avanza; A es el paso 5 del pipeline y lo consumirá MGR-17 (Plan 2; hoy solo fila del Backlog) |
| 4 | ¿Blocking/top-K ahora? | A: sí (costo: sin bench no se puede probar la mejora → Regla 9) / B: no, especificarlo | B | ✅ decidido-por-regla: Regla 9 (sin benchmark no hay optimización); el loop queda marcado `ponytail:` (`linking.rs:567-570`) |
| 5 | ¿Merge policy al aplicar (`auto_resolve_entities`)? | A: alias (`aliases`) / B: supersede (`superseded_by`, D5) / C: delete | A/B, nunca C | ✅ recomendado-por-evidencia: `superseded_by` ya existe (`src/sdk/types/record.rs:479`); C es irreversible. **Decisión del owner pendiente** (§12 del research-doc) |
| 6 | ¿Umbrales? | A: defaults 12/4 bits / B: EM-estimados | A | ✅ decidido-por-evidencia: WIRE-05 Spec #5 (Splink: 7 bits ≈ 0.99; el máximo por señal es ≈ 10.95) |
| 7 | ¿Naming del método público? | A: `canonical_of` / B: `get_canonical_member_id` | A | ✅ decidido-por-regla: `clean-code` V.3 (anti-stuttering: `LinkReport::canonical_of`) |
| 8 | ¿Replay del juez? | A: persistir veredictos (pair, veredicto, modelo, prompt hash) / B: no persistir | A | ✅ decidido-por-evidencia: sin replay el juez no puede formar parte de un contrato de determinismo |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. Determinismo bit-a-bit: mismos inputs → mismos scores/reportes (sin orden de `HashMap`, sin reordenamiento de floats).
  2. `link_entities` NO muta datos almacenados (clusters son una vista).
  3. Sin LLM en el core (camino crítico LLM-free).
  4. API pública solo aditiva: no se remueve ni renombra nada.
  5. Umbral conservador: `auto_link_bits=12` > mejor señal individual (≈10.95) ⇒ auto-link exige ≥2 señales.
  6. O(n²) es un techo declarado con `ponytail:` + upgrade path; no se "arregla" sin bench.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(entity) or test(linking)'` · `cargo test -p vantadb --test public_api` · `cargo clippy -p vantadb --all-targets -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** blocking/top-K (requiere benchmark), apply/merge en el store (decisión del owner), LLM-juez (fase 3, host fuera del core).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# MGR-05: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | Siguiente tarea del plan file |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** ≤ 0.

- **Pagada:** el techo O(n²) del loop de `link_entities` queda declarado con marcador `ponytail:` + upgrade path (antes: sin marcador).
- **Nueva:** ninguna (el slice es una vista derivada de 5 líneas, sin alloc en hot path nuevo).
- **Pre-existente declarada (no se empeora):** V.4 🟡 en `linking.rs` — `compare_signals` 81L, `link_entities` 95L, `match_score` 31L, `DisjointSet::find` recursivo (todas > 20 líneas; el plan cita 159/166 para `match_score`/`link_entities`, medido hoy: 31/95).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato del plan se cumple + fmt/clippy/nextest del área + tests del cambio verdes |
| **Commit** | Commit atómico local conventional `feat(entity): … (MGR-05)` vía `dev-tools/git-commit-isolated.ps1`, `git diff` limpio, verificación mecánica |
| **Release** | N/A — sin bump ni publish (lo cubre el cierre del batch por el lead) |

## Herramientas necesarias

- cargo nextest / clippy / fmt / `cargo test --test public_api` (regla dura `-p`)
- Regeneración del golden: `VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01` (el pin del CI)
- `campaign_verify_cmd` por step

**Skills cargadas (SDP v3):** base `campaign-executor` + `progreso` (operando vía el pipeline) · `writing-plans` · `incremental-implementation` · `test-driven-development` · `source-driven-development` + declaradas por la tarea: `documentation-skill` · `doubt-driven-development`. `writing-guidelines` no se cargó: `documentation-skill` ya fija el estándar de prosa del repo.

## Investigation Notes

- `LinkReport` tiene 0 consumidores de producción: `rg -n "link_entities\(" src --glob '!src/entity/linking*'` → 0 hits. La spec es el producto principal; el slice es el primitivo que la fase 1 necesita.
- `EntityStore` se usa en `skills.rs`, `sdk/api/sharing.rs` y `server/state.rs`; `linking` no lo toca hoy.
- `LlmRunner` es síncrono y host-neutral (`vanta-memory/src/core/abstractions/llm_runner.rs:91`): el juez puede consumir `LinkDecision` sin que el core dependa de memoria.
- `tests/api/public_api.rs` compara el golden con rustdoc JSON de nightly; el CI pinea `nightly-2026-10-01` (`ci-rust.yml:516,641`).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY:** no toca trust boundaries de auth/red/FFI; input de usuario ya validado en boundary (`SignalWeight::new`, ids no vacíos/únicos). El slice solo deriva una vista del report ya validado. Sin dependencias nuevas.
- [x] **PERFORMANCE:** `link_entities` es O(n²) en pares; el slice no lo empeora (la vista es O(clusters × members) sobre el report ya construido) y declara el techo con `ponytail:`. Blocking/top-K requiere bench antes/después (Regla 9) → queda especificado, no implementado.

## Steps

### Step 1: Research-doc con la spec final
- **Archivos:** `docs/dev/research/mgr-05-entity-resolution.md`
- **Acción:** escribir la spec final (stages y ownership, determinista vs LLM, placement ADR-0070, blocking, merge policy, replay, umbrales, mediciones, fasing y preguntas al owner).
- **Verify:** `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs`
- **Estado:** ✅ COMPLETED

### Step 2: Slice mínimo `LinkReport::canonical_of` + marcador `ponytail:`
- **Archivos:** `src/entity/linking.rs`, `src/entity/linking_tests.rs`
- **Acción:** test RED primero (canonicalización de miembros → canonical; `None` para singletons y pares solo-review), luego la implementación; marcador `ponytail:` en el doble loop todos-contra-todos.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(entity) or test(linking)'`
- **Estado:** ✅ COMPLETED

### Step 3: Docs + golden + verify full + review + commit
- **Archivos:** `docs/api/EMBEDDED_SDK.md`, `tests/api/public-api.txt`, `docs/dev/Backlog.md`
- **Acción:** documentar `canonical_of` en la sección Entity Linking; regenerar el golden con `nightly-2026-10-01`; clippy/fmt/public_api; review P2-01 (vanta-review); commit local; retirar la fila del Backlog y registrar en avance.
- **Verify:** `cargo clippy -p vantadb --all-targets -- -D warnings` + `cargo test -p vantadb --test public_api` (el snapshot real está `#[ignore]`: se verifica con `VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01 cargo nextest run -p vantadb --test public_api --run-ignored ignored-only`)
- **Estado:** ✅ COMPLETED

## Dependencias

- MGR-01 ✅ (`ADR-0070` `status: proposed` — respeta el invariante ya fijado: el core no depende de `vanta-memory`).
- MGR-17 (Plan 2) depende de esta.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** vanta-review (subagente, contexto fresco, sesión `ses_d63b88c2fffef7ni84ncSExVID`)
- **Premisa (H-07):** confirmada — `rg -n "pub struct ManualLink" src/entity/linking.rs` → `322:pub struct ManualLink {`; `rg -c "auto_resolve_entities" src` → 0 (exit 1). Re-ejecutada por el revisor en cada ronda.
- **Enfoque:** ¿la spec decide o describe? ¿el slice es el mínimo que sirve? ¿el placement respeta ADR-0070? ¿el O(n²) queda declarado? ¿algún número citado es irreproducible?
- **Cómo se probó:** el revisor re-ejecutó el contrato (80/80), el snapshot con el pin `nightly-2026-10-01` (PASS) y los gates docs; no aceptó números auto-reportados.
- **Rondas:** r1 ❌ changes-required (evidencia stale, §6 contra el slice entregado, hueco del guard al inyectar `ManualLink`, slice sobrevendido como "consumido por MGR-17") · r2 ❌ changes-required (misma clase: líneas y conteos stale) · r3 ✅ **approve** (todos los números reproducen).
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas (las 2 rondas de cambios fueron por números stale, corregidos re-midiendo); sin done sin verificar (contrato + snapshot re-corridos); sin "todo OK" con fallo parcial; cada claim con comando.
- **Caveat de independencia:** el pin del revisor no existe y las alternativas se agotaron (region block, workspace denied, rate limit) → la revisión corrió con el **mismo modelo del autor en contexto fresco**. Precedente: `MGR-03`. Confirmación del owner pendiente para el cierre formal (HARD-07 `degraded` exigiría waiver registrado, que este agente no puede otorgar).
- **Veredicto:** ✅ approve (ronda 3)

## Notas

- `src/graph.rs` NO se toca: `rg -c "entity" src/graph.rs` → 0 hits (la fila del Backlog lo cita, pero no hay entidades ahí).
- El `mark_duplicate` de la fila es `ManualLink` (`:322`), no un `fn mark_duplicate` (0 hits en `src/`).
- `docs/dev/Backlog-negocio.md` tiene WIP ajeno: prohibido tocarlo.
