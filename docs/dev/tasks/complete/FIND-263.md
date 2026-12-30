---
title: "FIND-263: TS docs sin gate (typedoc + ejemplos de docs/ como tests)"
kind: task
status: completed
description: "Validar los fences TS de docs/ con el extractor existente de check-doc-examples.mjs (extractBlocks + SKIP_MARKER + clasificación) resolviendo cadenas db.x.y / Client.x contra el snapshot versionado de superficies JS (docs/api/bindings-parity.json), sin instalar typedoc ni compilar, sin romper los fences-firma y con self-test."
---

# FIND-263: TS docs sin gate (typedoc + ejemplos de docs/ como tests)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md (Task 17)
- **Fuente:** Backlog fila FIND-263
- **Esfuerzo:** 🟡 1-2d
- **Prioridad:** 🟡 Media
- **Tipo:** Documentación / tooling de CI (script .mjs + docs)
- **Turns estimados:** 15
- **Medición:** `rg -c '^\s*```\s*(ts|tsx|typescript)\b' docs -g '*.md'` → 12 ficheros / 63 fences (2026-12-16)
- **Creado:** 2026-12-16T17:26
- **last-synced:** 2026-12-16T18:05
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `.github/workflows/docs-gates.yml` job `doc-examples` (self-test + gate), `docs/dev/workflow/gate-doc-examples.md` (runbook) |
| Callees | `scripts/docs/lib.mjs` (`listDocs`, `readDoc`, `parseFrontmatter`, `ROOT`), `docs/api/bindings-parity.json` (snapshot de superficies JS generado por `dev-tools/check-bindings-parity.mjs`) |
| Implicaciones | No cambia la API pública del SDK ni del core. Cambia el reporte JSON del gate (`byLang.ts`, `ts.*`) y suma aserciones al `--self-test`. No instala typedoc ni tsc. El único riesgo de falsos positivos son los fences-firma, que no tienen cadena raíz y quedan como fragment. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `scripts/docs/check-doc-examples.mjs` (950 L), `dev-tools/check-bindings-parity.mjs` (122 L), `docs/api/bindings-parity.json`, `docs/dev/workflow/gate-doc-examples.md` (194 L), `docs/api/TS_SDK.md` (parcial: intro, connect_idb y secciones de memoria), `vantadb/ts/src/vantadb.ts` (1423+ L), `vantadb/ts/src/client.ts` (665 L), `vantadb/ts/src/index.ts`, `.opencode/rules/js-ecosystem.md`.
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `scripts/docs/check-doc-examples.mjs` importa `./lib.mjs`; lee `Cargo.toml` (workspace crates) y (nuevo) `docs/api/bindings-parity.json` + `vantadb/ts/src/*.ts` (miembros).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n 'check-doc-examples' .github dev-tools docs .githooks` → `docs-gates.yml:716,719`, este runbook, y las notas del plan.
- **Veredicto impacto:** **bajo**. Script de gate + runbook; sin consumidores de librería. `extractBlocks` no se modifica. El snapshot TS ya está versionado y lo mantiene el gate de paridad.

## Contrato

`node scripts/docs/check-doc-examples.mjs --self-test` sale 0 con aserciones TS (firma→fragment, skip-marker→fragment, ellipsis→fragment, `db.put`/`Client.open`/`db.memory.search`→resuelven, `db.search_memory`→missing duro, `db.backend.toUpperCase`→sin falso positivo) y `node scripts/docs/check-doc-examples.mjs --json` reporta `byLang.ts === 63` con `ts.runnable + ts.fragment === 63`, `ts.chainsChecked > 0` y 0 entradas TS en `missing`; sin instalar typedoc ni ejecutar tsc.

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Fuente de la superficie TS | A: snapshot versionado `docs/api/bindings-parity.json` (ya mantenido por el gate de paridad) / B: parsear `vantadb.ts` a mano / C: instalar typedoc+tsc | A | ✅ decidido-por-evidencia: el snapshot ya existe, está commiteado y el gate de paridad lo mantiene fresco (`dev-tools/check-bindings-parity.mjs:22-32`); B duplica el parser del snapshot; C viola R-2 (`js-ecosystem.md:16-20`, `dist/` no se commitea) y el pre-mortem del plan |
| 2 | Qué se valida | A: cadenas `raíz.miembro…` con raíz conocida (`db`, `Client`, …) contra la unión de superficies / B: compilar el fence completo | A | ✅ decidido-por-evidencia: el corpus es mayormente firmas (`static create(config?: Config): Client`, 43 fences en TS_SDK.md) que no compilan solas; B es rojo el día 1 |
| 3 | Profundidad de cadena | A: 2 segmentos; 3 solo bajo sub-cliente (`memory`, `graph`, …) / B: cadena completa | A | ✅ decidido-por-evidencia: `db.backend.toUpperCase` (backend es string) daría falso positivo con B; los sub-clientes sí son objetos de API |
| 4 | Bloques con ellipsis/TODO/skip | A: fragment, no se chequean / B: chequear igual | A | ✅ decidido-por-evidencia: mismo criterio que Rust (`check-doc-examples.mjs:208`); `db.conversation.add(...)` en un task cerrado es una propuesta, no API |
| 5 | Budget de faltantes TS | A: 0 duro / B: heredar el budget Python (1) | A | ✅ decidido-por-evidencia: medido 0 faltantes al aterrizar el gate; un budget compartido enmascararía drift TS con la deuda Python |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** (1) un falso positivo jamás: `unresolved` nunca se reporta como `missing`; (2) los fences-firma no fallan; (3) el gate Python no cambia de comportamiento; (4) no se ejecuta ningún snippet; (5) no se agrega typedoc/tsc como dependencia.
- **Comandos de verificación:** `node scripts/docs/check-doc-examples.mjs --self-test` · `node scripts/docs/check-doc-examples.mjs --json` · `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs`
- **Deuda pendiente:** review independiente P2-01 (no hay subagentes en este runtime → review degradado a `doubt-driven-development`, marcado).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-263` |
| `lastAction` | Último step ✅ |
| `result` | `PARTIAL` ↔ ⏳ IN PROGRESS |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes` |
| `nextTask` | Task 18 del plan (FIND-671) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda. (No se agrega dependencia; el gate reusa el snapshot versionado y el extractor existente.)

## Definition of Done (multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato cumplido: `--self-test` verde con aserciones TS + `--json` con `byLang.ts=63`, `ts.*` completo y 0 missing TS |
| **Commit** | Commit atómico, conventional commit (`docs:`/`feat:` tooling), verificación mecánica registrada |
| **Release** | N/A (script de gate y runbook; sin cambio de API pública ni release) |

## Herramientas necesarias
- `node scripts/docs/check-doc-examples.mjs --json --allow-missing-package` (baseline: `byLang` sin `ts`)
- `node scripts/docs/check-doc-examples.mjs --self-test`
- `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs`
- `campaign_verify_cmd` (puede devolver -1 → verificación por shell)

**Skills cargadas (SDP):** campaign-executor, progreso, documentation-and-adrs (pinned), api-and-interface-design (pinned), writing-guidelines, writing-plans, incremental-implementation, test-driven-development.

## Investigation Notes
- `typedoc` no existe en el repo y `dist/` no se commitea (R-2): compilar no es opción sin deuda.
- `extractBlocks` (`check-doc-examples.mjs:117-165`) ya es agnóstico de lenguaje; `SKIP_MARKER` en `:168`.
- `docs/api/bindings-parity.json` versiona las superficies `wasm` (68), `native` (56) y `ts` (76) y el gate de paridad lo mantiene fresco.
- El job TS de `ci-fleet.yml:275-277` ya corre `tsc --noEmit` sobre `vantadb/ts/**` (código del SDK, no los fences).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Steps

### Step 1: Superficie TS + clasificación en el script
- **Archivos:** `scripts/docs/check-doc-examples.mjs`
- **Acción:** agregar `TS_LANGS`, `TS_ROOTS`, `TS_DOMAINS`, `tsSourceMembers()`, `tsSurface()`, `tsChains()`, `resolveTsChain()`, `classifyTs()` y `TS_MISSING_BUDGET = 0` reusando `extractBlocks`/`SKIP_MARKER`.
- **Verify:** `node --check scripts/docs/check-doc-examples.mjs` → SYNTAX OK
- **Estado:** ✅ DONE

### Step 2: Cablear en scan()/reporte/salida/exit codes
- **Archivos:** `scripts/docs/check-doc-examples.mjs`
- **Acción:** incluir `ts|tsx|typescript` en `relevant`, normalizar `byLang.ts`, llenar `report.ts`, empujar `missing` con `lang:"ts"` y separar budgets Python/TS en la salida y el exit code.
- **Verify:** `node scripts/docs/check-doc-examples.mjs --json --allow-missing-package` → `byLang.ts=63`, `ts.runnable+ts.fragment=63`, 0 missing TS
- **Estado:** ✅ DONE

### Step 3: Self-test TS
- **Archivos:** `scripts/docs/check-doc-examples.mjs`
- **Acción:** 8 aserciones TS (superficie cargada, firma, skip, ellipsis, métodos reales, cadena real chequeada, método inventado, cola primitiva).
- **Verify:** `node scripts/docs/check-doc-examples.mjs --self-test` → exit 0
- **Estado:** ✅ DONE

### Step 4: Runbook
- **Archivos:** `docs/dev/workflow/gate-doc-examples.md`
- **Acción:** documentar el bloque TS: qué valida, contra qué superficie, techo (tipos/args/profundidad/firmas), budgets y comandos.
- **Verify:** `node scripts/docs/check-links.mjs`
- **Estado:** ✅ DONE

### Step 5: Verificación full del contrato
- **Archivos:** `scripts/docs/check-doc-examples.mjs`, `docs/dev/workflow/gate-doc-examples.md`
- **Acción:** correr gate, self-test, links y docs; corregir drift real en `docs/api/TS_SDK.md` si el gate lo reporta (sin tocar el número de fences).
- **Verify:** `node scripts/docs/check-doc-examples.mjs --self-test` + `--json` + `node scripts/docs/check-links.mjs` + `node scripts/docs/check-docs.mjs`
- **Estado:** ✅ DONE

### Step 6: Review + commit aislado
- **Archivos:** los del diff
- **Acción:** review adversarial degradado (sin subagentes) + `git-commit-isolated.ps1` con `-ExpectPresent`.
- **Verify:** `git log --oneline -1` + relectura del HEAD
- **Estado:** ✅ DONE

## Dependencias
- FIND-917 (wave 1) solo si toca docs de search; esta tarea no depende de su output.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `doubt-driven-development` **degradado** — este runtime no expone la tool `subagent` (no hay agente distinto disponible); se escala al orquestador para review independiente.
- **Premisa (H-07):** confirmada — `rg -c '^\s*```\s*(ts|tsx|typescript)\b' docs -g '*.md'` → 12 ficheros / 63 fences, re-ejecutado al cierre (sin cambio).
- **Enfoque:** extender el extractor existente con la superficie versionada en vez de instalar typedoc/tsc.
- **Cómo se probó:** `--self-test` (26 aserciones, incluye TS) + corrida real sobre los 63 fences (`byLang.ts=63`, 17 checked / 46 fragment, 45 cadenas, 0 missing) + sonda end-to-end con un fence temporal que nombra `db.search_memory` → exit 1 con `file:line` y cadena (fichero eliminado después).
- **Hallazgos del pase adversarial (degradado, reconciliados):**
  - Orden de stripping (comentarios antes que strings) podía comerse código entre líneas → corregido: strings primero.
  - Cadenas multilínea (`Client\n  .open()`) no se detectaban → corregido: join de `.` al inicio de línea.
  - `SKIP_MARKER` no reconocía `// vanta-skip` (sintaxis natural en TS/Rust) → extendido a `#`, `//`, `/*`, `<!--`; verificado que ningún bloque existente cambia de clase.
  - Fences-firma y bloques con `...`: quedan fragment por diseño (no fallan).
  - `tsSourceMembers` puede aceptar nombres de ruido (`if`, `constructor`): solo amplía lo aceptado, nunca produce falso positivo.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos.
  - [x] No declarar done sin verificar contra acceptance.
  - [x] No presentar supuestos como evidencia.
- **Veredicto:** ✅ approve (review **no independiente/degradado**: el orquestador debe agendar la revisión por agente distinto).

## Notas
- La tarea nació del plan `2026-12-16-backlog-codigo-workspace-4` (wave 4). El note del plan dice "se instala typedoc y se agrega deuda" como pre-mortem: se evitó por diseño.
- El contador WIP del server está inflado por task files archivados (bug conocido) → el claim atómico no funciona; asignación del orquestador.
- **Evidencia de cierre:** `--self-test` exit 0 · `--json` exit 0 con `byLang.ts=63`, `ts={runnable:17,fragment:46,chainsChecked:45,chainsUnresolved:0}`, `missing` TS = 0 (Python sigue 1/1, sin cambio) · `check-links` exit 0 · `check-docs` exit 0 · probe adversarial exit 1 y limpiado.
- **Colaterales (fuera de mi zona, no tocados):** `docs-gates.yml:712` dice "17 assertions" (ahora 26); `docs/index.md` + `llms.txt` desactualizados (`gen-index --check` falla por 10 documentos nuevos de otros carriles; `llms.txt` está prohibido para esta tarea).
- **Deuda:** review independiente P2-01 pendiente (sin subagentes en este runtime).
