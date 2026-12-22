---
title: "MEMG-09: Track PI (memoria de proyecto/ingeniería) — spec medida + Cierre MGR"
kind: task
status: completed
description: "Cierre del Track PI: re-mide las premisas de la fila (spec ya en el árbol, code_files ya implementado), actualiza la taxonomía de lo memorable contra HEAD y deja las preguntas al owner del Cierre MGR, sin reabrir §8 (MGR-24) ni cerrar MGR-23 (su tarea del Plan 3)"
---

# MEMG-09: Track PI (memoria de proyecto/ingeniería) — spec medida + Cierre MGR

## Metadata

- **Plan file:** [2026-12-21-batch-01-prioridad-alta.md](../../plans/2026-12-21-batch-01-prioridad-alta.md) (Task 13, wave 2)
- **Fuente:** fila `MEMG-09` del Backlog (Track PI restante) · filas hermanas `MGR-23` (PI-2, abierta) y `MGR-24` (PI-3, cerrada)
- **Esfuerzo:** 🔴 4sem (appetite de la fila) · el entregable de este run es la spec medida + Cierre MGR, no la implementación
- **Prioridad:** 🟠 P1 · **Tipo:** Docs/research (spec) + superficie MCP leída
- **Turns estimados:** 8–12
- **Medición:** `rg -n "not supported" vantadb-mcp/src/code.rs` → 0 hits (exit 1) · `(Get-Item vantadb-mcp/src/code_index.rs).Length` → 9888
- **Creado:** 2026-12-22T00:00
- **last-synced:** 2026-12-22T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (las preguntas al owner son entregable del Cierre MGR, no bloqueo)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | [`vantadb-mcp/src/handlers/tools.rs`](../../../vantadb-mcp/src/handlers/tools.rs) (`handle_tools_list` → definiciones de `code_*` / `code_index` / `code_watch`; `handle_tools_call` → `handle_code_tool`) · [`vantadb-mcp/src/server.rs`](../../../vantadb-mcp/src/server.rs) (`dispatch_request`, `mcp_proxy_handler`) |
| Callees | `vantadb-code` (`index_repo`, `watch_repo`, `watch_repo_sync`, `DEFAULT_MAX_FILES`, `MAX_MAX_FILES`, `IndexError`) · `vantadb::sdk::Embedded` · `vantadb::storage::{validate_index_root, StorageEngine}` · `vantadb::graph::TraversalDirection` |
| Implicaciones | Sin cambio de código ni de contrato público: solo se documenta el estado medido. `code_files` sigue dispatch-only (WIRE-02) y `code_index`/`code_watch` siguen listadas solo en el perfil `full`. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** [mgr-23-24-memoria-proyecto.md](../../research/mgr-23-24-memoria-proyecto.md) (242 L antes de §9) · [`vantadb-mcp/src/code_index.rs`](../../../vantadb-mcp/src/code_index.rs) (211 L) · [MGR-24.md](MGR-24.md) · [FIND-299.md](FIND-299.md) · [MGR-09-retention-policy.md](../../research/MGR-09-retention-policy.md) (formato research, primeras 60 L) · filas del Backlog de `MEMG-09` / `MGR-23`
- **Archivos leídos por secciones (no se editan):** `vantadb-mcp/src/code.rs` (1–60, 150–279, 380–459 + estructura `fn` por grep) · `vantadb-mcp/src/skills.rs` (198–232) · `vantadb-mcp/src/handlers/tools.rs` (1402–1430)
- **Archivos referenciados hacia dentro (imports/dependencias):** `vantadb-mcp/src/code_index.rs` usa `vantadb_code::{IndexError, DEFAULT_MAX_FILES, MAX_MAX_FILES}` · `code.rs` usa `vantadb::graph::TraversalDirection`, `vantadb::sdk::*`, `vantadb::storage::StorageEngine`
- **Archivos que referencian a los editados (referencias entrantes):** [docs/specs/SPEC.md](../../../specs/SPEC.md) (no menciona PI) · [Backlog.md](../../Backlog.md) (`MEMG-09`, `MGR-23`) · `docs/index.md` (generado desde frontmatter) · MGR-24 §8 cita este research doc
- **Veredicto impacto:** bajo. Solo se añade §9 al research doc (no se toca §8 ni §2), se crea este task file y se retira la fila del Backlog al cierre.

## Contrato

`cargo nextest run --profile audit -p vantadb-mcp` pasa, y la spec del Track PI queda en §9 del
research doc con: estado medido por categoría de la taxonomía §1, gaps con su fila dueña y Cierre
MGR (preguntas al owner), sin reimplementar `code_files` (FIND-1030/1072) ni reabrir §8 (MGR-24).

## Spec

| #   | Decisión                    | Opciones (+tradeoff)                                                                                   | Default | Resuelto                                                                                                                                                                                            |
| --- | --------------------------- | ------------------------------------------------------------------------------------------------------ | ------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Alcance de este cierre      | A: spec medida + Cierre MGR (preguntas) / B: implementar el linker o las ADR tools                     | A       | ✅ decidido-por-evidencia: el DoD de la fila es spec+research+Cierre y la implementación va en plan propio (precedente `complete/MGR-24.md:42`)                                                      |
| 2   | Dónde vive el cierre        | A: §9 nuevo del research doc / B: editar §8 o §2                                                       | A       | ✅ decidido-por-evidencia: §8 es el cierre de MGR-24 (`mgr-23-24-memoria-proyecto.md:202-242`) y §2 es la spec de MGR-23, que corre en el Plan 3 (`2026-12-21-batch-03-storage-e-indices.md:38,57`)   |
| 3   | ¿Se cierra MGR-23 desde acá? | A: no (tiene su propia tarea en Plan 3) / B: sí                                                                 | A       | ✅ decidido-por-evidencia: misma fila de Plan 3; este run solo da el estado del track                                                                                                               |
| 4   | Split de `code.rs`          | A: declararlo follow-up / B: partirlo ahora                                                              | A       | ✅ decidido-por-evidencia: fuera del contrato de la fila y zona compartida con otros carriles; el assessment queda documentado                                                                        |
| 5   | Efecto en `code_files`      | A: ninguno (ya implementado y testeado) / B: re-implementar                                              | A       | ✅ decidido-por-evidencia: `vantadb-mcp/src/code.rs:189` (schema), `:415` (dispatch), tests `vantadb-mcp/tests/code_tests.rs:118,309`; commits `d3738ec63` (FIND-1030) y `68d920898` (FIND-1072)       |

## Invariantes de dominio (handoff — MUST)

- **A preservar:** §8 del research doc intacto (solo cierra MGR-24) · §2 (spec MGR-23) sin reescribir · MGR-23 sigue abierta · `code.rs`/`code_index.rs` sin cambios · `code_files` dispatch-only y `code_index`/`code_watch` solo en perfil `full`.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb-mcp` → 383 passed, 1 skipped ✅ · `cargo clippy -p vantadb-mcp --all-targets -- -D warnings` → 0 ✅ · `cargo fmt --check` → 0 ✅ · `node scripts/docs/check-links.mjs` → 0 ✅ · `node scripts/docs/check-docs.mjs` → 0 ✅ · `pwsh scripts/validate-docs-coverage.ps1` → 0 gaps ✅
- **Deuda pendiente:** implementación del Track PI (linker `history`, `adr_propose`/`adr_approve`, convenciones + deriva, post-mortem estructurado) — queda bajo MGR-23 / filas nuevas, no bajo esta.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal`            | Encabezado `# MEMG-09: …` |
| `lastAction`            | Ronda 1 del review P2-01: changes-required (8 hallazgos) → corregidos; ronda 2: residuos de bookkeeping corregidos |
| `result`                | `OK` |
| `nextAction`            | ninguna (tarea completa; el push no se ejecuta) |
| `contract`              | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask`              | siguiente tarea del plan |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda nueva (docs-only).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel       | Gate                                                                                                     |
| ----------- | -------------------------------------------------------------------------------------------------------- |
| **Task**    | Spec §9 con estado medido, gaps y Cierre MGR ✅ · task file sync ✅ · contrato `nextest -p vantadb-mcp` ✅ |
| **Commit**  | conventional commit `docs(MEMG-09)` local, índice aislado, verificación por contenido                     |
| **Release** | N/A (investigación; justificado en Notas)                                                                 |

## Herramientas necesarias

- Terminal Rust (`cargo nextest`, `clippy`, `fmt`) scoped a `vantadb-mcp`
- `codegraph_codegraph_explore` (blast radius) · `codebase-memory-mcp` (cobertura/arquitectura) · gates de docs (`scripts/docs/*.mjs`)

**Skills cargadas (SDP):** SDP v3 (`campaign_discover_skills_v2`, 2026-12-22): `campaign-executor`, `progreso`, `source-driven-development`, `security-and-hardening`, `incremental-implementation`, `test-driven-development`, `context-engineering`, `doubt-driven-development` (pinned: ninguno). Además, por el dominio del cambio: `documentation-skill` (se edita un `.md` bajo `docs/`), `codebase-memory` (se usan CodeGraph/CBM), `vantadb-mcp` (superficie `code_*`). `brainstorming`/`writing-plans` se omiten: el plan ya define la tarea y no hay exploración creativa pendiente.

## Investigation Notes

- Premisas de la fila refutadas por re-medición (2026-12-22): la spec **está** en el árbol (`0c5b0dd74` la restaura, `15d78da93` añade §8); `code_files` **ya existe** (`code.rs:189,415`, commits `d3738ec63`/`68d920898`); `code_index.rs` = 9.888 B / 211 L y la tool `code_index` está en `:23` (la fila decía 60 KB y `:69`); el indexador vive en el crate `vantadb-code` desde `bb47e4a6c` (1612 líneas movidas de `vantadb-mcp/src/code_index.rs`, medido con `git show --stat`).
- Premisa confirmada: `rg -n "not supported" vantadb-mcp/src/code.rs` → 0 hits (exit 1).
- Conteo refutado: `vantadb-mcp/tests/code_tests.rs` tiene **9** tests (`#[test]`/`#[tokio::test]`), no 23; `code_index_tests.rs` sí tiene 43.
- Drift propio del módulo: `code.rs:3` dice «Nine query-only tools» y la tabla `:10-20` no lista `code_implementations`, pero `code_tool_definitions` define **10** (`:60,79,97,115,133,153,171,189,211,229`).
- Estructura de `code.rs` (1522 L): schemas (~190 L, `:57-247`) + dispatch (~250 L, `:254-500`) + 4 áreas (`code_files`/affected `:502-747`, freshness `:1016-1133`, implementations `:1189-1240`, cycles `:1241-1389`) + helpers compartidos + 6 unit tests (`:1391+`).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — la única («qué queda real») se resolvió midiendo |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: sin cambio de código ni de superficie; solo documentación. La superficie MCP se lee, no se modifica.
- [x] **PERFORMANCE** — no aplica: sin hot path tocado; no hay cambio ejecutable.

## Steps

### Step 1: Re-medir premisas y leer las fuentes
- **Archivos:** `docs/dev/research/mgr-23-24-memoria-proyecto.md`, `vantadb-mcp/src/code.rs`, `vantadb-mcp/src/code_index.rs`, `vantadb-mcp/tests/code_tests.rs`, `vantadb-mcp/tests/code_index_tests.rs`
- **Acción:** confirmar/refutar cada cifra de la fila (Medición, commits, tool lines, conteos de tests)
- **Verify:** `rg -n "not supported" vantadb-mcp/src/code.rs` (0 hits) · `(Get-Item vantadb-mcp/src/code_index.rs).Length` (9888)
- **Estado:** ✅ DONE

### Step 2: Escribir §9 del research doc (estado medido + gaps + Cierre MGR)
- **Archivos:** [mgr-23-24-memoria-proyecto.md](../../research/mgr-23-24-memoria-proyecto.md)
- **Acción:** añadir §9 sin tocar §8 ni §2: re-medición de la taxonomía §1 por categoría, gaps con fila dueña y preguntas al owner
- **Verify:** `node scripts/docs/check-docs.mjs` ✅ · `git diff -U0` → un solo hunk `@@ -242,0 +243,64 @@` (solo líneas nuevas después de §8) ✅
- **Estado:** ✅ DONE

### Step 3: Gates de docs
- **Archivos:** este task file + research doc
- **Acción:** `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `pwsh scripts/validate-docs-coverage.ps1` · `node scripts/docs/gen-index.mjs --check`
- **Verify:** check-links exit 0 ✅ · check-docs exit 0 ✅ · coverage 0 gaps ✅ · gen-index --check: **falla** (exit 1) — ya fallaba antes de este cambio por los task files de otros carriles movidos a `complete/` sin regenerar, y este task file añade una entrada más que falta; no se regenera para no hornear trabajo ajeno en el commit (ver Notas)
- **Estado:** ✅ DONE

### Step 4: Verify full scoped
- **Archivos:** ninguno (sin cambios de código)
- **Acción:** `cargo fmt --check` · `cargo clippy -p vantadb-mcp --all-targets -- -D warnings` · `cargo nextest run --profile audit -p vantadb-mcp`
- **Verify:** fmt exit 0 ✅ · clippy exit 0 (64,5 s, `campaign_verify_cmd`) ✅ · nextest 383 passed / 1 skipped (239,4 s, `campaign_verify_cmd`) ✅
- **Estado:** ✅ DONE

### Step 5: Review P2-01 por agente distinto + OCR advisory
- **Archivos:** este task file (§Review)
- **Acción:** `subagent(agent="vanta-review")` con el diff y la premisa re-medida; registrar veredicto · `pwsh dev-tools/ocr-review.ps1`
- **Verify:** OCR: 0 reviewable (12 archivos, todos `.md` = unsupported_ext) ✅ · Review ronda 1: ❌ changes-required (8 hallazgos) → corregidos · ronda 2: ❌ changes-required (residuos de bookkeeping) → corregidos · ronda 3: ✅ approve
- **Estado:** ✅ DONE

### Step 6: Cierre
- **Archivos:** `docs/dev/Backlog.md` (fila retirada), `docs/dev/avance/activo/vanta-memory.md` (registro), task file → `complete/`
- **Acción:** `skill progreso` + commit local con el patrón de índice privado (`GIT_INDEX_FILE` temporal → `git read-tree HEAD` → `git add <rutas>` → `git commit`): el helper `git-commit-isolated.ps1` regenera `docs/index.md` desde el worktree (hornea los movimientos no commiteados de otros carriles) y su hook `actionlint` colgó (`SKIP=actionlint`, documentado en el hook)
- **Verify:** `git show --stat HEAD` solo con rutas de esta tarea ✅ (`97d28ec9a`, 4 archivos)
- **Estado:** ✅ DONE (fila retirada, avance registrado, commit en este cierre)

## Dependencias

- MGR-24: cerrada ([MGR-24.md](MGR-24.md)) — §8 del research doc es su cierre, no se toca.
- MGR-23: abierta, corre en [2026-12-21-batch-03-storage-e-indices.md](../../plans/2026-12-21-batch-03-storage-e-indices.md) sobre el mismo research doc — coordinación: no reescribir §2 ni cerrar su fila.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente distinto del implementador, sesión `ses_d62d58701ffejZNGGGFXT0oVR6`).
- **Tier:** Fast (paths tocados: `docs/dev/**`) → verify mecánico + veredicto registrado.
- **Premisa (H-07):** confirmada por el revisor con re-ejecución propia: `rg -n "not supported" vantadb-mcp/src/code.rs` → 0 hits (exit 1) · `(Get-Item vantadb-mcp/src/code_index.rs).Length` → 9888.
- **Enfoque:** el cierre es del track (taxonomía + gaps + preguntas) y no reabre §8 ni cierra MGR-23; §9 se apoya en mediciones por comando, no en memoria de campaña.
- **Cómo se probó:** contrato `cargo nextest run --profile audit -p vantadb-mcp` → 383 passed, 1 skipped, vía `campaign_verify_cmd` (verify-log `2026-12-22T09:48:53Z`); gates de docs exit 0; sin cambios de código que testear más allá de eso.
- **Ronda 1 (2026-12-22):** ❌ changes-required — 8 hallazgos (2 high, 2 medium, 4 low), todos válidos; corregidos en dos rondas: link de §9 roto por el movimiento del task file (repuesto en `complete/`), §Review vacío con estado COMPLETED prematuro (estado corregido a `active`), cita `code_watch` `:50`→`:51`, cifra «10,9 MB» sin comando (ahora `rg --stats`), entrada de avance citando un commit todavía inexistente (reformulada como «este mismo commit»), atribución de `gen-index` solo a WIP ajeno (el task file propio también contribuye), contadores/recitation de completitud prematuros y el nit 383/383 vs 383 passed + 1 skipped.
- **Ronda 3 (2026-12-22):** ✅ approve — sin hallazgos bloqueantes (3 nits no bloqueantes: ubicación transitoria del task file, agrupación histórica en la ronda 1 y la referencia forward del commit).
- **Veredicto:** ✅ approve (P2-01, agente distinto, `vanta-review`).

## Notas

- MGR-23 sigue abierta: su Cierre MGR (PI-2) lo hace su propia tarea del Plan 3; acá solo se mide el track.
- La fila MEMG-09 del Backlog tenía 3 afirmaciones stale (spec borrada, `code_files` sin soporte, tamaño de `code_index.rs`) ya refutadas por el Paso 0 del plan (`2026-12-21-batch-01-prioridad-alta.md:31,290`).
- `gen-index.mjs --check` ya fallaba ANTES de este cambio por el WIP de otros carriles (task files movidos a `complete/` sin regenerar el índice); este task file añade una entrada más que el índice aún no tiene. Regenerarlo ahora hornearía ese WIP ajeno en este commit y `docs/index.md` no está en la zona exclusiva: lo regenera el carril que cierre primero.
- OCR delegation: `pwsh dev-tools/ocr-review.ps1` → 0 reviewable / 12 total (`.md` = `unsupported_ext`); 0 Critical/High.
- La fila del plan cita `docs/dev/tasks/MEMG-09.md`; el archivo vive en `complete/` porque la tarea cerró. Es la resolución documentada de AGENTS.md (`tasks/<ID>.md` → `docs/dev/tasks/<ID>.md`, si no existe `complete/<ID>.md` → `closed/<ID>.md`), no un path roto: el plan file no se edita desde acá (zona compartida, WIP de otros carriles).
- Release N/A: la fila es investigación/spec; no cambia artefactos publicables.
- Commit `97d28ec9a` creado con el patrón manual de índice privado (`pipeline-full.md` §Cierre lo manda cuando el helper no sirve): el helper regeneraba `docs/index.md` desde el worktree y horneaba los movimientos no commiteados de otros carriles (FIND-921 cubre untracked-nuevos, no tracked-borrados); `docs/index.md` y `llms.txt` quedaron sin cambios.
- **Context Save Point:** todo el trabajo está en `docs/dev/research/mgr-23-24-memoria-proyecto.md` §9, este task file, la fila retirada del Backlog y la entrada de avance. Nada pendiente.
