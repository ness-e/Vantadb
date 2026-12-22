---
title: "MGR-03: Interacción de las 8 dimensiones en una operación (precedencia medida + fallo parcial)"
kind: task
status: active
description: "Research-doc con D1-D8: qué implementa cada dimensión hoy (archivo:línea), qué falta, dueño medido, solapes con filas MGR vivas y preguntas al owner; más la precedencia implícita medida en put/search y la matriz de fallo parcial"
---

# MGR-03: Interacción entre las 8 dimensiones en una operación

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` (Task 8, wave 1)
- **Fuente:** fila `MGR-03` del programa MGR (P49, Fase 0) + hub Notion Dimensiones «Cómo cooperan» (no accesible desde el repo) + plan Task 8
- **Esfuerzo:** 🟡 3d (appetite) · **Prioridad:** 🔴 Alta · **Tipo:** Docs (research + diseño)
- **Turns estimados:** 15-30
- **Medición:** `Get-ChildItem docs/dev/research | ? Name -match 'mgr-03'` → 0 (no hay research-doc previo) · `rg -n 'precedencia|precedence' docs/dev -g '*.md'` → solo la propia fila MGR-03 (no hay tabla de precedencia escrita)
- **Creado:** 2026-12-22T00:00
- **last-synced:** 2026-12-22T02:10
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (la del hub Notion se declaró no verificable, no se finge resuelta)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | ninguno: 2 archivos NUEVOS (research-doc + este task file); `src/` no se toca |
| Callees | solo lectura: `src/sdk/api/memory.rs`, `src/sdk/search/{page,multi,mod,fusion}.rs`, `src/sdk/types/record.rs`, `src/sdk/serialization/vector_types.rs`, `src/admission.rs`, `vanta-memory/src/**`, `vantadb-mcp/src/**` |
| Implicaciones | Cero cambio de contrato/API/serialización. El doc es referencia del programa MGR (MGR-05/07/14/18/23 lo citarán). Al cierre se retira la fila MGR-03 del Backlog |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos o regiones citadas):**
  - Completos: `.opencode/task-system/prompts/pipeline-full.md`, `docs/dev/architecture/adr/ADR-0070-governance-placement.md` (215 L), `docs/dev/research/mgr-01-governance-placement.md` (235 L), `docs/dev/tasks/closed/MGR-10.md`, `docs/dev/tasks/closed/MGR-13.md`.
  - Regiones: `docs/specs/SPEC.md:13-19` (las 8 dimensiones) · `docs/dev/Backlog.md:261-288` (cabecera P49 + filas MGR) · `docs/dev/strategy/NOTION-SYNC-2026-09-24.md:30-59,125-144` · `docs/dev/research/MGR-09-retention-policy.md:1-40` (formato) · `src/sdk/api/memory.rs:64-70,713-720,1514-1927,1957-2031` · `src/sdk/search/page.rs:400-509` · `src/sdk/search/multi.rs:40-159` · `src/sdk/search/mod.rs:144-176` · `src/sdk/types/record.rs:479-510,640-700` · `src/sdk/serialization/vector_types.rs:100-184,214-238` · `src/admission.rs:170-249`.
- **Archivos referenciados hacia dentro (imports/dependencias):** N/A — documento de docs; no importa código.
- **Archivos que referencian a los editados (referencias entrantes):** el plan Task 8 nombra el path `docs/dev/research/mgr-03-governance-dimensions.md`; `docs/index.md` y `llms.txt` son generados y se regeneran.
- **Veredicto impacto:** **bajo** — creación de 2 archivos de docs + retiro de 1 fila del Backlog. Nada de código.

## Contrato

"`node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; pwsh scripts/validate-docs-coverage.ps1` pasan (exit 0) y el research-doc cubre D1-D8 con: qué implementa hoy (archivo:línea), qué no, dueño (core/vanta-memory/mcp/server), solapes con filas MGR vivas y preguntas al owner; más la precedencia medida en put/search y la matriz de fallo parcial."

## Spec (SDD)

> Tarea 100% docs: el "spec" son las decisiones de forma del research-doc, resueltas por evidencia.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Numeración D1-D8 | inventar orden / seguir el orden en que `docs/specs/SPEC.md:17` las nombra | el de SPEC.md:17 (trabajo, episódica, semántica, procedimental, temporal, confianza, identidad, meta) | ✅ por-evidencia (`SPEC.md:17`; mismo mapeo que `mgr-01-governance-placement.md:86-95`) |
| 2 | Qué significa «dueño» | atribuir dueño (decidir) / medir dónde vive hoy y separar el criterio propuesto | medido hoy + criterio de `ADR-0070:104` marcado como propuesto | ✅ por-evidencia (ADR-0070 sigue `proposed`, `:4`) |
| 3 | Evidencia por dimensión | prosa / archivo:línea re-medido con el comando al lado | archivo:línea + comando reproducible (MGR-01 §0 como precedente) | ✅ por-evidencia |
| 4 | Hub Notion no accesible | inventar el contenido / declararlo no verificable | declararlo `[cita NO VERIFICADA]` y citar la referencia de repo | ✅ por-evidencia (`NOTION-SYNC-2026-09-24.md:46,138` solo tiene IDs y un resumen) |
| 5 | Precedencia | describirla como política decidida / presentarla como orden implícito medido | orden medido en código + preguntas al owner para lo no decidido | ✅ por-evidencia (`src/sdk/search/page.rs:443-495`, `src/sdk/api/memory.rs:1514-1927`) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - No tocar `src/` ni ningún archivo fuera de la zona (`docs/dev/research/mgr-03-governance-dimensions.md`, este task file, la fila del Backlog, e índices generados).
  - No contradecir ADR-0070: el placement está **medido**, no decidido (`ADR-0070:4` `status: proposed`).
  - Ninguna afirmación de dimensión sin archivo:línea re-medido en esta sesión.
  - No afirmar el contenido del hub Notion «Cómo cooperan» ni de sus 8 hijas: no es verificable desde el repo.
- **Comandos de verificación:** `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; pwsh scripts/validate-docs-coverage.ps1` → exit 0 los tres (baseline medido 2026-12-22: 0 links rotos, 0 violaciones de schema, 0 gaps).
- **Deuda pendiente:** el hub Notion y las 8 hijas quedan sin leer (sin acceso desde el repo); se declara en el doc.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado + Contrato |
| `lastAction` | Step 4 ✅ (research-doc + gates + review P2-01 + commit local) |
| `result` | `OK` |
| `nextAction` | ninguno — handoff al orquestador (actualizar la fila del plan y `skill progreso` fuera de la zona) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + §0 del research-doc (evidencia por claim) |
| `nextTask` | MGR-05 (siguiente fila MGR viva del plan) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (docs-only; saldo 0).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Contrato (3 gates de docs) + research-doc con D1-D8 × 5 campos + diagrama + tabla de precedencia + Cierre MGR (§ preguntas + § plan) | ✅ |
| **Commit** | Commit local atómico `docs(MGR-03): …` vía `dev-tools/git-commit-isolated.ps1` con `-ExpectPresent` | ✅ |
| **Release** | N/A — sin cambio de código | N/A |

## Herramientas necesarias

- `rg` (evidencia por dimensión), `graphify` (contexto del grafo), gates de docs (`node`, `pwsh`).
- MCP `campaign_*`: **no disponible** en esta sesión → el estado se lleva en el plan file + este task file; la recitation queda en el RESULTADO del cierre.
- **Skills cargadas (SDP):** `documentation-skill` (OBLIGATORIA: crea un `.md` bajo `docs/`), `writing-plans` (estructura del research-doc), `documentation-and-adrs` (Cierre MGR + ADR-0070 como contrato), `spec-driven-development` (el research es la spec de la interacción). `campaign_discover_skills_v2` no disponible en esta sesión → selección por la tabla base del pipeline + el listado del plan.

## Investigation Notes

- No existe research-doc `mgr-03-*`: `Get-ChildItem docs/dev/research | ? Name -match 'mgr-03'` → 0 (medido). Sí existen `mgr-01-*`, `mgr-22-*`, `mgr-23-24-*`, `MGR-09-*`.
- El hub «Cómo cooperan» y sus 8 hijas son Notion-only: `NOTION-SYNC-2026-09-24.md:46` (estado REAL de las dims 6/8) y `:138` (página «Las 8 dimensiones de la memoria», `3dbd0445-…bc50`) son las únicas referencias de repo.
- Precedencia de lectura medida: `src/sdk/search/page.rs:443-495` (cuarentena → supersede/ventana cerrada → `as_of` → `valid_window` → `min_confidence` → umbral de config/abstención → `range` → MMR → `group_by` → cursor).
- Precedencia de escritura medida: `src/sdk/api/memory.rs:1514-1927` (read-only → admission → embed → dedup exacto → dedup semántico/supersede → validación de forma → purge/resolve → CAS → dim vectorial → cuota → TTL/created/version → confianza → valid_at → cuarentena → grafo/linaje → audit → commit WAL/KV/HNSW → post-commit best-effort → índices derivados).
- Fallo parcial: pre-commit es todo-o-nada; `replace_derived_indexes(...)?` (`memory.rs:1914`) propaga error DESPUÉS del commit durable; los edges/shred/historial se descartan con `let _` (`:1869,1879,1884,1903,1908`).
- `search_multi` (`multi.rs:60-132`) es fail-fast ante error de engine (`:118`) y salta namespaces inválidos en silencio (`:112-114`).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 (hub Notion declarado no verificable en el research) |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — N/A justificado: doc-only; no toca trust boundaries ni input de usuario; no agrega dependencias. (El análisis de admission/cuarentena es descriptivo, sin código nuevo.)
- [x] **PERFORMANCE** — N/A justificado: doc-only; cero hot path tocado.

## Steps

### Step 1: Discovery + medición por dimensión
- **Archivos:** los de Blast Radius (solo lectura)
- **Acción:** medir D1-D8 en las tres casas con `rg`/conteos; mapear filas MGR vivas; medir precedencia y fallo parcial
- **Verify:** cada dimensión con al menos un archivo:línea por casa donde exista
- **Estado:** ✅ COMPLETED

### Step 2: Redactar research-doc (D1-D8 + interacción + Cierre MGR)
- **Archivos:** `docs/dev/research/mgr-03-governance-dimensions.md` (nuevo)
- **Acción:** por dimensión: implementa hoy / no / dueño / solapes / preguntas; § precedencia medida (put/search); § fallo parcial; § diagrama; § preguntas owner; § plan de implementación
- **Verify:** `rg -n '^## ' docs/dev/research/mgr-03-governance-dimensions.md` cubre D1-D8, precedencia, fallo parcial, preguntas y plan
- **Estado:** ✅ COMPLETED

### Step 3: Gates de docs + índices
- **Archivos:** `docs/dev/research/mgr-03-governance-dimensions.md`, índices generados
- **Acción:** correr el contrato y regenerar índices si hace falta
- **Verify:** `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; pwsh scripts/validate-docs-coverage.ps1` → exit 0
- **Estado:** ✅ COMPLETED (0 roto · gating all clear · 0 gaps)

### Step 4: Review P2-01 (agente distinto) + commit local + cierre Backlog
- **Archivos:** la fila MGR-03 del Backlog, índices generados
- **Acción:** review con `vanta-review` (contexto fresco, distinto del autor), retirar la fila del Backlog, commit con `git-commit-isolated.ps1`
- **Verify:** veredicto registrado en §Review + `git log -1 --stat` con los paths esperados + `-ExpectPresent` del fragmento escrito
- **Estado:** ✅ COMPLETED

## Dependencias

- MGR-01 ✅ (ADR-0070 `proposed` + research de placement).
- MGR-02 ✅ (contrato de marcas en `.github/CONTRIBUTING.md`).
- Las filas MGR-05/06/07/08/09/11/14/15/17/18/20/23 quedan vivas: este doc declara el solape por dimensión, no las ejecuta.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` en contexto fresco (sesiones `ses_d6409348bffeDN8iIHkjMvZJue` → falló al lanzar; `ses_d6408dc93ffetn3QLuzIEEggLC` = review + re-review). Tier: **fast** (`docs/dev/**`).
- **Premisa (H-07):** ✅ **CONFIRMADA** por el revisor, re-medida: la fila MGR-03 pide exactamente el research-doc de D1-D8 con orden/precedencia/fallo parcial, tabla, modos degradados, diagrama y Cierre MGR (`plan:46,193`).
- **Enfoque:** ✅ la precedencia descrita coincide con el código (muestreo >40 refs `archivo:línea` re-medidas: `page.rs`, `memory.rs`, `multi.rs`, `admission.rs`, `record.rs`, `engine.rs`, `linking.rs`, skills en las 3 casas, `pipeline.rs`); el fallo parcial está bien caracterizado (§3.2); no contradice ADR-0070 (se cita como criterio `:104` y pregunta `:149`, sigue `proposed`); no se inventa el hub Notion.
- **Cómo se probó:** gates re-ejecutados por el revisor (links 0 roto · docs gating all clear · coverage 0 gaps), muestreo de evidencia contra el código, no auto-reporte.
- **Ronda 1:** ❌ cambios requeridos (1 Required de contenido + 1 Required de estado + 5 Optional + 3 Nits).
- **Ronda 2:** ✅ **APPROVE** con todo aplicado: asimetría de §2.2 corregida (D7 entity boost `mod.rs:192`→`:294`; `range`/MMR/`group_by` como selectores de ranking), `config.rs:1658`, §0 hub, `mmd_injector.rs:22` (producción) vs `:86` (test), dedup semántico `:1623-1687` + `:1687` en el inventario de `let _`, base única de conteo (1652/960/1096 L), fila de drift de MGR-17 movida a Notas.
- **Independencia (declarada):** el pin de `vanta-review` no estaba disponible en la sesión (falló al lanzar: «OpenCode Go is active…») y el fallback corrió en el **mismo modelo** que el autor (`subq/subq-savant-1.4`). El veredicto es de **contexto fresco pero no de modelo distinto** → por la regla de fallback de `AGENTS.md` requiere una segunda revisión con modelo distinto o revisión humana antes de considerarse definitivo. No se declara independiente.
- **Veredicto:** ✅ **APPROVE** (con la salvedad de independencia de modelo arriba).

## Notas

- La fila del plan pasa a ✅ la actualiza el orquestador: el plan file no está en la zona exclusiva de esta tarea.
- `campaign_*` MCP no disponible en esta sesión: sin `campaign_update_task_state`; el cierre queda en el commit local + RESULTADO.
- **Lección de medición:** `Measure-Object -Line` descarta líneas vacías (D4: 1.502 vs 1.652 L reales). Para conteos de líneas usar la suma de `(Get-Content <file>).Count`; el número publicado en el research se re-midió con ese método.
- **Índices generados:** `docs/index.md` y `llms.txt` se regeneraron (`gen-index.mjs --write`) pero NO se commitean: el working tree tiene el move `MGR-01.md → complete/MGR-01.md` sin commitear de otro carril, y hornearlo en este commit dejaría un link roto en HEAD. `llms.txt` tampoco se commitea para no desincronizarlo de `docs/index.md`. Regenerables con un comando.
- **Hallazgo colateral (para MGR-17, no para esta tarea):** la fila MGR-17 cita `src/graphrag/pipeline.rs:55` como «query ya existe», pero `:55` es una línea en blanco: `GraphRagStats` está en `:56-61` y el query real en `GraphRagPipeline::search:120`. Se declara aquí y se enruta desde el RESULTADO; no se toca la fila de MGR-17.
