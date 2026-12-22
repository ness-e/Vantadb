---
title: "MGR-07: Curación de skills (D4) — modelo único y política de curación (spec + slice mínimo)"
kind: task
status: in-progress
description: "Spec de curación del modelo D4 (dedup, competición, promoción, poda) que decide que SkillRecord/SkillStore del core es el registro único y skills_extract/* un buffer de ingesta proyectado; slice mínimo: curaduría privada del historial de staging en el pase de dream (poda a KEEP_RECENT compartido + detección de duplicados por hash), sin tocar el sink."
id: MGR-07
---

# MGR-07: Curación de skills (D4) — modelo único y política de curación (spec + slice mínimo)

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 10, wave 1)
- **Fuente:** `docs/dev/Backlog.md:267` (fila `MGR-07`, P49, dimensión D4)
- **Esfuerzo:** 🟡 (appetite 3d · `develop` · commit local)
- **Prioridad:** 🟠 Media
- **Tipo:** Mixto (Rust `vanta-memory` + Docs research)
- **Turns estimados:** 20
- **Medición:** `git cat-file -e 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` → exit 0 · `git cat-file -e HEAD:docs/dev/research/archive/Investigacion-plan.md` → exit 128
- **Creado:** 2026-12-22T18:00
- **last-synced:** 2026-12-22T19:10
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (modelo único y las 4 patas de curación resueltos en la spec)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | La curaduría es privada: solo la llama `consolidate_session` (`vanta-memory/src/core/dream/mod.rs:1309`), a quien llaman `vanta-memory/src/services/pipeline_worker.rs` y 12 tests de `vanta-memory/tests/dreaming.rs` + 2 inline |
| Callees | `vantadb::sdk::Embedded` (`list`, `get`, `delete`), `vantadb::skills::KEEP_RECENT`, `crate::core::skill::{SkillVersion, conversation_add::StoredSkill}`, `crate::core::conversation::l0_recorder::{sanitize_component, sanitize_key}` |
| Implicaciones | Sin cambio de API pública (`pub fn` nueva: 0). `DreamRun`/`DreamConfig`/`PromotionPlan` intactos. La poda borra únicamente snapshots de `skills_extract/{scope}/_versions/**` más allá de la ventana: cabeza y `KEEP_RECENT` snapshots más nuevos sobreviven; idempotente. `l1/<session>` no se toca. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/skills.rs` (1096 L), `src/skills/tests.rs` (560 L), `tests/skills_smoke.rs` (205 L), `vanta-memory/src/core/skill/conversation_add/sink.rs` (478 L), `vanta-memory/tests/skill_extract.rs` (323 L), `docs/dev/architecture/adr/ADR-0070-governance-placement.md` (217 L), `docs/dev/research/MGR-09-retention-policy.md` (100 L), `.opencode/rules/api-contract.md` (64 L), `.opencode/references/definition-of-done.md` (146 L), Apéndice V de `.opencode/references/clean-code-clean-architecture.md`.
- **Regiones leídas:** `vanta-memory/src/core/dream/mod.rs` (:60-239, :760-939, :1290-1500, :1500-1559), `vanta-memory/src/core/skill/skill_extractor.rs` (:23-309), `vanta-memory/src/core/reflection/mod.rs` (:220-339), `vantadb-mcp/src/skills.rs` (:280-359, :840-960), `src/sdk/types.rs` (:630-789), `docs/dev/avance/activo/vanta-memory.md` (:560-619).
- **Archivos referenciados hacia dentro (imports/deps):** `dream/mod.rs` consume `vantadb::sdk::Embedded`, `crate::core::{abstractions, conversation, record, skill}` (los de skill ya existen: `trigger_archive_now`, `SkillMessage`, `L0Recorder`).
- **Archivos que referencian a los editados (referencias entrantes):** `vanta-memory/src/services/pipeline_worker.rs` (llama `consolidate_session`), `vantadb-mcp/src/dreams.rs` (consume `plan_promotion`), `vanta-memory/tests/dreaming.rs` (12 usos de `consolidate_session`), `vanta-memory/src/core/dream/mod.rs` tests inline (:1845, :2040).
- **Veredicto impacto:** bajo. Una función privada nueva + una llamada en `consolidate_session`; nada del wire ni de la API pública cambia, y la poda es acotada por diseño (nunca cabeza, nunca los `KEEP_RECENT` más nuevos).

## Contrato

"`cargo nextest run --profile audit -p vanta-memory --test skill_extract` (10/10) y `cargo nextest run --profile audit -p vantadb --test skills_smoke` (5/5) pasan; la curaduría de staging poda `_versions` a `vantadb::skills::KEEP_RECENT` snapshots por nombre (cabeza y 3 más nuevos intactos, segunda corrida 0, nunca borra la cabeza) y reporta nombres duplicados por hash de contenido sin borrar ninguno; `docs/dev/research/mgr-07-skill-curation.md` decide el modelo único y las 4 patas (dedup · competición · promoción · poda)."

## Spec (SDD)

- **ref:** [`docs/dev/research/mgr-07-skill-curation.md`](../research/mgr-07-skill-curation.md) §2-§3 + [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) §Decision outcome (D4: política en `vanta-memory/core/skill/`, tipo en `src/skills.rs`, tool en MCP).
- **delta:**

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Modelo único de skills | A: registro = core `SkillRecord`/`SkillStore`, staging = buffer proyectado (cuesta que el buffer no tenga identidad propia) / B: staging JSON canónico (cuesta perder índice único, batch atómico y 6 tools MCP ya cableados) / C: dos modelos con sync (cuesta un tercer escritor y drift bidireccional) | A | ✅ decidido-por-evidencia (§0: 6 tools MCP sobre el core vs 1 que degrada siempre; 0 consumidores de producción del worker; ADR-0070 D4) |
| 2 | Dedup | A: hash exacto por capa / B: hash + nombre normalizado / C: fuzzy con métrica | B (C exige métrica de similitud que no existe) | ✅ decidido-por-evidencia (§0: FNV-1a hex en core vs SipHash u64 en memoria → hashes NO comparables entre capas) |
| 3 | Competición | A: por `owner_agent` aislada / B: cross-owner / C: solo en adopción con ganador determinístico | A + C | ✅ decidido-por-evidencia (`unique_index_allows_same_name_different_owner` es invariante; la adopción es el único punto de cruce) |
| 4 | Promoción | A: automática / B: con aprobación y gate de calidad / C: no promover | B hasta que exista métrica de calidad | ✅ decidido-por-evidencia (§0: `Embedded` no expone `StorageEngine` → la promoción solo puede vivir en el data plane) |
| 5 | Poda | A: `KEEP_RECENT` compartido / B: ventana propia del staging / C: sin poda | A | ✅ decidido (slice: una sola constante de retención para las dos capas) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `SkillRecord`/`SkillCreateInput`/`SkillUpdateInput`/`SkillWriteResult` no cambian de forma; el índice único `(owner_agent, name) WHERE is_head` sigue siendo la identidad del registro.
  - La cabeza de staging (`skills_extract/{scope}/{name}`) y sus `KEEP_RECENT` snapshots más nuevos nunca se podan; la poda jamás borra `l1/`, `l2/`, `l3/` ni `dream/`.
  - `vantadb` no depende de `vanta-memory` (ADR-0070: prohibición permanente).
  - La curaduría nunca falla un pase de dream: error → log y 0 podados.
  - Nada del sink se duplica: la curaduría no escribe skills, solo poda historial y mide.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vanta-memory --test skill_extract` · `cargo nextest run --profile audit -p vantadb --test skills_smoke` · `cargo nextest run -p vanta-memory --lib dream` · `cargo fmt --check` · `cargo clippy -p vanta-memory --all-targets -- -D warnings`.
- **Deuda pendiente:** puente de promoción (requiere tool en el data plane), alimentación de `existing_skills` desde el registro, consumer del worker de extracción, sweep de TTL del core, poda de cursors de tareas cerradas, guard de «snapshot citado por promoción pendiente» (vacuo hasta el puente), reescritura del `prev_version_seq` del borde si se exige preservar la cadena completa de `SkillVersion`.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado + Contrato |
| `lastAction` | Step 4 ✅: verify full (contrato 10/10 + 5/5, lib 500/500, fmt/clippy 0, docs coverage 0 gaps) + review P2-01 approve + commit `818f67d0c` |
| `result` | `OK` |
| `nextAction` | ninguna — tarea cerrada; MGR-09 (wave 1) no depende de esta |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | MGR-09 |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva. El slice solo agrega una función privada acotada y tests; la duplicación de DTO (`StoredSkill` ⇄ `SkillRecord`) queda especificada con dueño (data plane) y no empeora. La función ya gigante `consolidate_session` gana 3 líneas de llamada + log, no lógica.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Contrato (dos nextest) + spec de curación con las 4 patas decididas + tests del slice | ✅ |
| **Commit** | Local, atómico, conventional con ID, índice aislado + `-ExpectPresent` | ✅ `818f67d0c` (verificado por contenido: 3 expectativas contra los blobs) |
| **Release** | N/A — sin cambio de wire ni de API pública | N/A |

## Herramientas necesarias

- Terminal Rust (nextest, cargo check/clippy/fmt) — los MCP de Rust están deshabilitados por default
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP):** `spec-driven-development` (spec antes del slice) · `documentation-and-adrs` (doc de decisión en `docs/dev/research/`) · `documentation-skill` (obligatoria: `.md` bajo `docs/`) · `writing-plans` (Cierre MGR = spec + plan de implementación) · `brainstorming` (preguntas abiertas al owner en la spec). Base fija del prompt de la tarea.

## Investigation Notes

- **Medido en DISCOVERY (2026-12-22):**
  - `run_skill_extract_once` (consumidor del buffer de extracción): **0 llamadores de producción** (`rg -n "run_skill_extract_once" --glob "*.rs" vanta-memory/src src vantadb-mcp/src vantadb-server/src` → solo definición y re-export). El único disparo real del staging es `trigger_archive_now` desde la cascada TEC-18 (`dream/mod.rs:1467`): archiva tareas que nadie consume.
  - `existing_skills` (la única defensa anti-drift, bloque del prompt en `skill_extractor.rs:228-230`): **nunca se puebla en producción**; solo tests y el arg del tool MCP `skill_extract` pasan `&[]`/valores.
  - El tool MCP `skill_extract` (`vantadb-mcp/src/skills.rs:867-904`) usa `NoRunner` → siempre `success:false` (salvo transcript vacío): no puede devolver candidatos en producción.
  - El core sí está cableado: `skill_list`, `skill_view`, `skill_create`, `skill_update`, `skill_patch`, `skill_files_write` (6 tools MCP) sobre `SkillStore`.
  - `StoredSkill` (5 campos, `sink.rs:42-48`) duplica lógicamente a `SkillRecord` (12 campos, `src/sdk/types.rs:646-672`); `SkillVersion` (8 campos, `sink.rs:58-73`) duplica la cadena de versiones del core (`version`/`is_head`/`skill_head_id`).
  - Dos funciones de hash distintas: FNV-1a 64 hex (`src/skills.rs:995-1002`) vs `DefaultHasher` u64 (`sink.rs:334-338`) → los hashes no son comparables entre capas.
  - `_versions` del staging crece sin límite: el sink no borra nada (`rg -n "delete" vanta-memory/src/core/skill/conversation_add/sink.rs` → 0). El core sí poda por TTL conservando `KEEP_RECENT = 3` (`src/skills.rs:69`, `:446-481`).
  - `vanta-memory` no puede construir `SkillStore`: solo tiene `Embedded` y el store exige `&StorageEngine` (`sink.rs:24-28`; `src/sdk/builder.rs:385-388`) → el puente de promoción pertenece al data plane.
  - Spec histórica: `docs/dev/research/archive/Investigacion-plan.md` (borrada en `29d1eefbe`) proponía `extract_skills(namespace)`/`use_skill(namespace, skill_id)` como API pública — hoy **0 hits** en el código (`rg -n "use_skill|fn extract_skills" --glob "*.rs"` → solo `extract_skills_with_llm` interna).
- **Pre-mortem del plan atendido:** duplicar DTO entre capas → la spec lo prohíbe y el slice no crea DTO; curación sin métrica → la curaduría emite contadores (`skills_scanned`, `duplicate_names`, `pruned_versions`); deps abiertas → MGR-15/MGR-23 quedan con handoff explícito.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — resueltas en la spec: modelo único, dedup, competición, promoción, poda |
| Pendientes de ejecución (downhill) | 1 step (verify full + review + cierre) |
| % completado | 75% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica como trust boundary nuevo: la curaduría lee/escribe namespaces internos ya escritos por el sink, valida claves con los mismos `sanitize_*`, no acepta input de usuario ni de red y no agrega dependencias. No se cargan payloads no confiables (los `SkillVersion` son de la propia crate).
- [x] **PERFORMANCE** — no es hot path (pase de dream, idle-triggered) y no se optimiza nada: la poda es O(nombres × versiones) con un list por namespace, acotada por `KEEP_RECENT`. Sin benchmark before/after porque no hay cambio de rendimiento que medir (Regla 9 aplica a optimizar).

## Steps

### Step 1: Spec de curación (research doc)
- **Archivos:** `docs/dev/research/mgr-07-skill-curation.md`
- **Acción:** escribir la spec con lo medido (§0), el mapeo de los dos modelos, las decisiones (modelo único, dedup, competición, promoción, poda) y las preguntas al owner.
- **Verify:** `node scripts/docs/check-docs.mjs` → exit 0 (GATING all clear) · `node scripts/docs/check-links.mjs` → exit 1 por 1 link gating ajeno (`docs/dev/research/not-04-pruning.md:13 → ../tasks/NOT-04.md`, NOT-04 archivado en `complete/`); los links de esta tarea resuelven
- **Estado:** ✅ COMPLETED

### Step 2: Curaduría privada del staging en dream
- **Archivos:** `vanta-memory/src/core/dream/mod.rs`
- **Acción:** `StagedSkillCuration` + `curate_staged_skills(db, scope, keep_recent)` (poda a `KEEP_RECENT`, detección de duplicados por hash, sin tocar la cabeza) llamada desde `consolidate_session` con `vantadb::skills::KEEP_RECENT` y log de contadores; error → log y 0 podados.
- **Verify:** `cargo check -p vanta-memory`
- **Estado:** ✅ COMPLETED

### Step 3: Tests inline del slice
- **Archivos:** `vanta-memory/src/core/dream/mod.rs` (`mod tests`)
- **Acción:** poda con 5 versiones → 3 quedan y la cabeza intacta; segunda corrida → 0; duplicado por hash detectado sin borrar; scope vacío → todo 0; wiring por `consolidate_session`.
- **Verify:** `cargo nextest run -p vanta-memory --lib` → 500/500 ✅ (4 tests nuevos de curación 4/4)
- **Estado:** ✅ COMPLETED

### Step 4: Verify full + review + cierre
- **Archivos:** contrato + Backlog/plan (bookkeeping)
- **Acción:** correr el contrato (dos suites), fmt/clippy, docs gates, re-medición de la premisa, review P2-01 con `vanta-review`, commit local aislado y recitation.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory --test skill_extract` → 10/10 · `cargo nextest run --profile audit -p vantadb --test skills_smoke` → 5/5 · `cargo nextest run --profile audit -p vanta-memory --lib` → 500/500 · fmt/clippy 0 · `validate-docs-coverage.ps1` → 0 gaps · premisa re-medida: 0 / 128 sin cambio
- **Estado:** ✅ COMPLETED

## Context Save Point

Todo el trabajo está commiteado en `818f67d0c` (local). El bookkeeping compartido (avance, Backlog, plan) va en el commit de cierre; el plan file queda en el worktree porque tiene hunks ajenos sin commit (FIND-792/FIND-753).

## Dependencias

- `MGR-01` — ADR-0070 aceptado (`docs/dev/architecture/adr/ADR-0070-governance-placement.md`) ✅
- Comparte zona con `MGR-15` (Plan 6) y `MGR-23` (Plan 3) sobre `src/skills.rs`/`dream/`: esta tarea no toca `src/skills.rs` (el slice vive en `dream/`) y deja handoff escrito en la spec.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (agente distinto, contexto fresco, `subagent`)
- **Premisa (H-07):** confirmada — `git cat-file -e 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` → exit 0 · contra `HEAD` → exit 128 (re-ejecutado por el revisor)
- **Enfoque:** APPROVE. El modelo único y las 4 patas siguen de la evidencia; el slice es mínimo (0 API pública, 0 DTO nuevo, reutiliza `KEEP_RECENT`), no duplica el sink y respeta ADR-0070.
- **Cómo se probó:** contrato re-ejecutado por el revisor: `skill_extract` 10/10 · `skills_smoke` 5/5 · lib 500/500 · fmt/clippy 0 · extra `--test dreaming` 18/18.
- **Findings aplicados:** Medium 1 (task file: consistencia del nivel Commit) · Low 2 (conteo de retención: `keep_recent + 1`) · Low 3-5 (techo de cadena `prev_version_seq`, guard de promoción y poda de cursors → Deuda) · Low 6/7 (techo de página y placement documentados) · Nit 9-11 (cita corregida, `debug_assert`, acoplamiento de namespace declarado). Sin Blocking/High. Sin waiver (review fresh real).
