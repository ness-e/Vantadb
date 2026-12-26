---
title: "MGR-23: PI-2 memoria de proyecto (ADRs, convenciones, skills) — Cierre MGR"
kind: task
status: completed
description: "Cierre MGR de MGR-23 (PI-2): re-mide las piezas de §2 contra HEAD (el recall de ADRs/convenciones existe; adr_propose/adr_approve y el store de convenciones no), corrige las cifras stale de la fila y deja preguntas al owner, sin reabrir §8 (MGR-24) ni duplicar §9 (cierre del track)"
---

# MGR-23: PI-2 memoria de proyecto (ADRs, convenciones, skills) — Cierre MGR

## Metadata

- **Plan file:** [2026-12-21-batch-03-storage-e-indices.md](../plans/2026-12-21-batch-03-storage-e-indices.md) (Task 1, wave 0)
- **Fuente:** fila `MGR-23` del Backlog (PI-2) + spec [mgr-23-24-memoria-proyecto.md](../research/mgr-23-24-memoria-proyecto.md) §2
- **Esfuerzo:** 🟡 4d (appetite de la fila) · **Prioridad:** 🟠 Media · **Tipo:** Docs/research (spec) + superficie memoria/MCP leída
- **Turns estimados:** 8–12
- **Medición:** `git cat-file -e HEAD:docs/dev/research/mgr-23-24-memoria-proyecto.md; $LASTEXITCODE` → `0` (la fila de 2026-11-27 decía 128: la spec fue restaurada por `0c5b0dd74`)
- **Creado:** 2026-12-23T22:58
- **last-synced:** 2026-12-23T22:58
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (las preguntas al owner son entregable del Cierre MGR, no bloqueo) · **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `vanta-memory` recall hook (`auto_recall` se invoca desde el pipeline de contexto L1) · `vantadb-mcp` tools `skill_*`/`bugfix_*` · `scripts/docs/gen-index.mjs` (índice de ADRs) |
| Callees | `vantadb::sdk` (`MemoryListOptions`, `SkillRecord`) · `vanta-memory/src/core/skill/` (política D4) · `docs/dev/architecture/adr/` (colección MADR) |
| Implicaciones | Sin cambio de contrato público ni de código: solo se añade §10 al research doc, se crea este task file y se retira la fila del Backlog al cierre. `auto_recall.rs` se lee, no se modifica. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** [mgr-23-24-memoria-proyecto.md](../research/mgr-23-24-memoria-proyecto.md) (306 L) · [MGR-24.md](complete/MGR-24.md) · [MEMG-09.md](complete/MEMG-09.md) · [ADR-0070-governance-placement.md](../architecture/adr/ADR-0070-governance-placement.md) · plan file completo
- **Archivos leídos por secciones (no se editan):** `vanta-memory/src/core/hooks/auto_recall.rs` (`:600-669`, `:1150-1209`; 2324 L totales) · `vantadb-mcp/src/skills.rs` (`:195-240`; 960 L) · `vantadb-mcp/src/dreams.rs` (`:255-300`; 290 L) · `src/sdk/types.rs` (`:638-712`) · `src/skills.rs` (`:20-38`) · [ADR-0000](../architecture/adr/ADR-0000-adoptamos-adrs.md) (`:84-143`) · `scripts/docs/gen-index.mjs` (`:210-265`) · [avance/activo/vanta-memory.md](../avance/activo/vanta-memory.md) (`:330-374`) · [mgr-07-skill-curation.md](../research/mgr-07-skill-curation.md) (`:1-60`)
- **Archivos referenciados hacia dentro (imports/dependencias):** `auto_recall.rs` → `vantadb::sdk::{MemoryListOptions, MemoryRecord}` · `vantadb-mcp/src/skills.rs` → `vantadb::sdk::SkillRecord`/`SkillStore` · `src/skills.rs` → `crate::sdk::types::Skill*` + `crate::storage::StorageEngine`
- **Archivos que referencian a los editados (referencias entrantes):** §9 del propio research doc (lo declara su predecesor) · fila `MGR-23` de [Backlog.md](../Backlog.md) · fila `MGR-23` del plan file · [avance/activo/vanta-memory.md](../avance/activo/vanta-memory.md) (entrada nueva al cierre) · `docs/index.md`/`llms.txt` (generados desde frontmatter)
- **Veredicto impacto:** bajo. Solo se añade §10 al final del research doc (después de §9), se crea este task file y se retira la fila del Backlog al cierre. Cero cambios en `auto_recall.rs` y en cualquier otro código.

## Contrato

`cargo nextest run --profile audit -p vanta-memory --test dreaming` (20 passed) y
`cargo nextest run --profile audit -p vantadb-mcp --test dream_tests --test skills_tests`
(26 passed) pasan, y el research doc queda con un Cierre MGR de MGR-23 (§10) que declara el estado
medido de PI-2 (ADRs, convenciones, skills) y las preguntas al owner, sin reabrir §8 (MGR-24) ni
duplicar §9 (cierre del track).

## Spec

| # | Decisión | Opciones (+tradeoff) | Default | Resuelto |
|---|----------|----------------------|---------|----------|
| 1 | Alcance de este cierre | A: Cierre MGR con estado medido + preguntas / B: implementar `adr_propose`/`adr_approve` y el store de convenciones | A | ✅ decidido-por-evidencia: el DoD de la fila es spec + research-doc + Cierre MGR (`mgr-23-24-memoria-proyecto.md:165`); la implementación va en fila nueva (precedente `complete/MGR-24.md:42`; default de §9.4 Q2) |
| 2 | Dónde vive el cierre | A: §10 nuevo al final / B: editar §8, §9 o §2 | A | ✅ decidido-por-evidencia: §8 es el cierre de MGR-24 (`:202-242`), §9 el del track (`:244-306`, que declara no cerrar MGR-23) y §2 es la spec de MGR-23 |
| 3 | Template de ADR fantasma | A: declararlo + pregunta al owner / B: crear `docs/dev/_templates/adr.md` ahora | A | ✅ decidido-por-evidencia: crear el archivo queda fuera de la zona exclusiva (research doc + `auto_recall.rs` + fila del Backlog); la decisión de una-cuenta-vs-dos-fuentes es del owner |
| 4 | `TEC-19` obsoleto | A: declararlo + pregunta / B: corregir `vanta-memory.md:352-356` ahora | A | ✅ decidido-por-evidencia: `docs/dev/avance/**` no está en la zona exclusiva; el registro de esta tarea deja la corrección afirmada y trazada |

## Invariantes de dominio (handoff — MUST)

- **A preservar:** §8 intacto (solo cierra MGR-24) · §9 intacto (cierre del track) · §2 sin reescribir · MGR-24 no se reabre · cero cambios de código (`auto_recall.rs` no se toca) · no afirmar que `adr_propose`/`adr_approve` existen (medido: 0 matches).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vanta-memory --test dreaming` → 20 passed ✅ · `cargo nextest run --profile audit -p vantadb-mcp --test dream_tests --test skills_tests` → 26 passed ✅ · `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `node scripts/docs/gen-index.mjs --check` · `pwsh scripts/validate-docs-coverage.ps1`.
- **Deuda pendiente:** implementación de §2.1–2.4 (detección de cambios, `adr_propose`/`adr_approve`, store de convenciones + detector de deriva) — se abre como fila nueva al responder el owner.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# MGR-23: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS con steps pendientes · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | siguiente tarea del plan file |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda nueva (docs-only; la deuda de implementación de PI-2 queda declarada en Invariantes, no introducida por este cambio).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Cierre MGR de MGR-23 (§10) con estado medido y preguntas al owner ✅ · task file sync ✅ · contrato de tests ✅ |
| **Commit** | conventional commit `docs(MGR-23)` local, índice aislado, verificación por contenido |
| **Release** | N/A (investigación/spec; justificado en Notas) |

## Herramientas necesarias

- Terminal Rust (`cargo nextest`, `fmt`, `clippy`) scoped a `vanta-memory` y `vantadb-mcp`
- Gates de docs (`scripts/docs/*.mjs`, `scripts/validate-docs-coverage.ps1`)
- `codebase-memory-mcp_check_index_coverage` (cobertura de los paths citados)

**Skills cargadas (SDP):** `documentation-skill` (se edita un `.md` bajo `docs/`), `progreso` (cierre con avance/Backlog), `writing-plans` (tarea multi-step), `codebase-memory` (CBM para cobertura de paths). `brainstorming` se omite: el plan y la spec ya definen el entregable, no hay exploración creativa pendiente.

## Investigation Notes

- La premisa de la fila («la spec ya no está en el árbol») está **refutada**: `git cat-file -e` exit 0 (restaurada por `0c5b0dd74`; §8 añadido por `15d78da93`; §9 por MEMG-09).
- `adr_propose`/`adr_approve` **no existen**: `rg --stats -e adr_propose -e adr_approve src vantadb-mcp vanta-memory` → 0 matches (exit 1).
- El namespace `conventions` solo se **lee** (`auto_recall.rs:628`): no hay store, writer ni detector de deriva.
- Cifras de la fila stale: ADRs 70 → **72** `ADR-NNNN` (+ `DECISIONS-NOT-TAKEN`, que el README cuenta como 73.ª entrada); `src/skills.rs` 1096 → **1100** L; `SkillRecord` `:644` → **`:674`**.
- `docs/dev/_templates/adr.md` **no existe** (ni el directorio): la plantilla real está embebida en `ADR-0000:84-143`.
- `TEC-19` ([avance/activo/vanta-memory.md](../avance/activo/vanta-memory.md), `:352-356`) marca «Resultado ✅» de la «Implementación Integral del Track PI»: el commit real (`b977df56a`, 7 files, +1003/−21) es «ADR/convention recall priority … Bug->Fix causal traceability»; la generación de ADRs y el store de convenciones no están.
- CBM: `check_index_coverage` sobre los 6 paths clave → `no_recorded_issue`; el índice es del 2026-11-26 (`indexed_at`) y el metadata figura `metadata_changed` en 5 de ellos → las afirmaciones de este cierre se sostienen con lectura directa de fuente, no con el grafo (sin re-index para no forzar churn en una sesión de carril compartido).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — la única («¿alcance PI-2?) se resolvió midiendo contra HEAD |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: sin cambio de código, de superficie ni de dependencias; solo documentación.
- [x] **PERFORMANCE** — no aplica: sin hot path tocado; no hay cambio ejecutable.

## Steps

### Step 1: Re-medir premisas y leer las fuentes
- **Archivos:** research doc, `auto_recall.rs`, `vantadb-mcp/src/skills.rs`, `dreams.rs`, `src/skills.rs`, `src/sdk/types.rs`, ADR-0070, mgr-07
- **Acción:** confirmar/refutar cada cifra y cada afirmación de la fila contra HEAD
- **Verify:** `git cat-file -e HEAD:docs/dev/research/mgr-23-24-memoria-proyecto.md; $LASTEXITCODE` → 0 · `rg --stats -e adr_propose -e adr_approve src vantadb-mcp vanta-memory` → 0 matches
- **Estado:** ✅ DONE

### Step 2: Escribir §10 (Cierre MGR-23) en el research doc
- **Archivos:** `docs/dev/research/mgr-23-24-memoria-proyecto.md`
- **Acción:** añadir §10 después de §9 sin tocar §8/§9/§2: piezas de §2 existentes vs ausentes, re-medición de cifras, skills (D4), drift documental y preguntas al owner
- **Verify:** `git diff -U0` → un solo hunk `@@ -306,0 +307,69 @@` (solo líneas nuevas al final) ✅ · `git diff --stat` → 1 file changed, 69 insertions(+) ✅
- **Estado:** ✅ DONE

### Step 3: Gates de docs
- **Archivos:** este task file + research doc
- **Acción:** `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `node scripts/docs/gen-index.mjs --check` · `pwsh scripts/validate-docs-coverage.ps1`
- **Verify:** `check-links` exit 1 pero **0 links del cambio** (quedan 2 gateantes ajenos: `mgr-08-consolidation.md` y `mgr-14-summary-versioning.md` → `../plans/2026-12-21-batch-02-media-y-harness.md`) · `check-docs` exit 1 solo por `docs/dev/tasks/FIND-1120.md` (carril ajeno, description 412 > 400) · `gen-index --check` exit 1 por 2 task files nuevos (`MGR-23.md` + `FIND-1120.md`): **no se regenera** para no hornear WIP ajeno en el commit · `validate-docs-coverage` exit 0, 0 gaps
- **Estado:** ✅ DONE (con 3 fallos externos atribuidos, no del cambio)

### Step 4: Verify full scoped
- **Archivos:** ninguno (sin cambios de código)
- **Acción:** `cargo fmt --check` · `cargo clippy -p vanta-memory -p vantadb-mcp --all-targets -- -D warnings` · contrato de nextest
- **Verify:** `cargo fmt --check` exit 1 **solo en `src/wal.rs`** al momento de correrlo (WIP no commiteado de otro carril; re-medido después sale 0 porque ese carril cambió su WIP — este task no tocó código) · clippy exit 0 (7m22s) · `dreaming` 20 passed · `dream_tests`+`skills_tests` 26 passed
- **Estado:** ✅ DONE

### Step 5: Review P2-01 por agente distinto + OCR advisory
- **Archivos:** §Review de este task file
- **Acción:** `subagent(agent="vanta-review")` con el diff y la premisa re-medida; registrar veredicto · `pwsh dev-tools/ocr-review.ps1`
- **Verify:** veredicto registrado: ✅ approve (ronda 2) · OCR: 0 reviewable (todos `.md` = `unsupported_ext`), 0 Critical/High
- **Estado:** ✅ DONE

### Step 6: Cierre
- **Archivos:** `docs/dev/Backlog.md` (fila retirada), `docs/dev/avance/activo/vanta-memory.md` (registro), este task file → `complete/`
- **Acción:** `skill progreso` + commit local con índice aislado
- **Verify:** `git show --stat HEAD` → 6 rutas: las 4 de la tarea (research doc, este task file, `Backlog.md` con solo la fila `MGR-23` retirada, `avance/activo/vanta-memory.md`) + `docs/index.md`/`llms.txt` regenerados por el helper ✅
- **Estado:** ✅ DONE

## Dependencias

- MGR-01: ✅ ([ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) accepted; D4 con dueño único).
- MGR-07: ✅ (spec [mgr-07-skill-curation.md](../research/mgr-07-skill-curation.md)).
- MGR-24: cerrada (§8 del research doc es su cierre; no se toca).
- MEMG-09: cerrada (§9 del research doc es el cierre del track; no se toca).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente distinto del implementador, sesión `ses_d59fa871fffengDW367PN7fFUs`).
- **Tier:** Fast (paths tocados: `docs/dev/**`) → verify mecánico + veredicto registrado.
- **Premisa (H-07):** **confirmada** por el revisor con re-ejecución propia: `git cat-file -e …` → `0` · `rg adr_propose|adr_approve` → 0 matches · ADRs → `72` · `SkillRecord` → `src/sdk/types.rs:674` · `_templates/adr.md` → `False` · `PI-2 / MGR-23` → `:627`, `:1029`.
- **Enfoque:** el cierre es de MGR-23 (PI-2) y no reabre §8 (MGR-24) ni duplica §9 (track); §10 se apoya en mediciones por comando, no en memoria de campaña.
- **Cómo se probó:** contrato re-ejecutado por el revisor: `dreaming` 20 passed · `dream_tests`+`skills_tests` 26 passed · gates de docs con los fallos externos ya atribuidos (2 links ajenos, FIND-1120 ajeno, índice compartido sin regenerar).
- **Ronda 1 (2026-12-23):** 🔴 changes-required — Required 1 (Step 2 decía `70 insertions`, real `69`) y Required 2 (contadores P2-03: 5 steps/15% vs 83%). Nits: `Backlog.md:297`→`:298` (volátil: se quitó el número de línea), bytes del `rg` (volátiles: se quitaron), `fmt --check` (hoy 0 por el WIP ajeno: anotado). El nit del template `:149` no reproduce: `rg -n '^\s*`{3,}' ADR-0000` cierra el fence en `:143`.
- **Veredicto:** ✅ **approve** (ronda 2, 2026-12-23) — sin hallazgos abiertos; el nit del template (`:149`) fue retirado por el revisor al re-medir el fence (`:143`).

## Notas

- Release N/A: la fila es investigación/spec; no cambia artefactos publicables.
- El plan file no se edita desde acá (zona compartida con otros carriles; ya lo actualizó el orquestador a ⏳ EN PROGRESO).
- El helper regeneró `docs/index.md`/`llms.txt` (closure doc en el commit) con `VANTA_INDEX_ONLY_TRACKED=1`: el índice se construye de HEAD + lo staged, así que el task file `FIND-1120.md` (untracked, de otro carril) NO entró. El commit quedó con 6 paths, todos atribuibles a este cierre.
- Al commitear el `Backlog.md`, la fila `FIND-1176` (agregada por el carril de FIND-1120) se ocultó temporalmente del working tree para que el helper commitee exactamente `HEAD − MGR-23`, y se restauró después (el índice compartido se devolvió a HEAD para ese path). Nada de otro carril queda en este commit.
- **Context Save Point:** todo el trabajo está en §10 del research doc, este task file, la fila retirada del Backlog y la entrada de avance. Nada pendiente.
