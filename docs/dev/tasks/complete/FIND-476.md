---
title: "FIND-476: re-apuntar las 4 referencias a DIST-01.md (task file borrado en la purga de COMPLETED)"
kind: task
status: completed
description: "Las 4 referencias vivas a docs/dev/tasks/DIST-01.md se re-apuntan a docs existentes (FIND-332.md, PUBLISH.md, avance/activo/vanta-memory.md). El task file NO se recrea: la purga de 508 COMPLETED fue pedida por el owner."
---

# FIND-476: re-apuntar las 4 referencias a `DIST-01.md`

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md` (Task 3, wave 0)
- **Fuente:** fila `FIND-476` de `docs/dev/Backlog.md` · auditoría profunda v0.9.0 (2026-10-20), subagente S1 (CI + release mechanics)
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟢 Baja
- **Tipo:** Docs (referencias en TOML y Markdown)
- **Turns estimados:** 5-8
- **Medición:** `rg -n "docs/dev/tasks/DIST-01\.md" release-plz.toml vanta-memory/ docs/api/` → **4 matches** (baseline 2026-12-16T10:47; el cierre re-ejecuta ESTE comando)
- **Creado:** 2026-12-16T10:47
- **last-synced:** 2026-12-16T11:05
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

### Premisa (Paso 0, verificada)

El doc **no existe** (`Test-Path` False en `tasks/`, `complete/`, `closed/`). Existió (169 líneas,
alta `f79c50551` 2026-10-04) y lo borró `2cbe9fe9f` (2026-10-10, purga de 508 task files
COMPLETED pedida por el owner). Hay **4 referencias vivas** en la zona, no 2. Recuperable:
`git show 2cbe9fe9f^:docs/dev/tasks/DIST-01.md`.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `docs/api/VANTA_MEMORY.md` ← 57 docs la referencian; `release-plz.toml` ← 63 ficheros (workflows, scripts, docs); `vanta-memory/README.md` ← 1 |
| Callees | Ninguno: son comentarios y prosa. `release-plz.toml` lo consume release-plz en CI; `vanta-memory/Cargo.toml` es el manifest de un miembro del workspace |
| Implicaciones | Ningún contrato cambia: no se renombra/borra ningún fichero, solo se sustituye texto de una referencia muerta. Build, tests y release-plz no se ven afectados |

**Riesgo:** bajo.

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `release-plz.toml` (112L), `vanta-memory/Cargo.toml` (108L),
  `vanta-memory/README.md` (9L), `docs/api/VANTA_MEMORY.md` (1030L),
  `docs/dev/tasks/FIND-332.md` (83L).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):**
  `release-plz.toml` → consumido por `.github/workflows/release.yml` y release-plz;
  `vanta-memory/Cargo.toml` → miembro del workspace (`.vanta-memory` declara
  `vantadb.workspace`); los dos `.md` → no tienen imports.
- **Archivos que referencian a los editados (referencias entrantes):**
  `rg -l "VANTA_MEMORY\.md" docs/` → 57; `rg -l "release-plz\.toml"` → 63;
  `rg -l "vanta-memory/README\.md"` → 1. Ninguna se ve afectada: no se renombra ni se borra
  ningún fichero, solo cambia una línea de comentario/prosa.
- **Veredicto impacto:** **bajo** — cambio textual de una referencia; nada se rompe si el
  texto nuevo apunta a un doc existente (verificado con `Test-Path`).

## Contrato

Las 4 referencias a `docs/dev/tasks/DIST-01.md` (en `release-plz.toml`, `vanta-memory/Cargo.toml`,
`vanta-memory/README.md`, `docs/api/VANTA_MEMORY.md`) apuntan a documentos existentes que cubren
el tema, y `rg -n "docs/dev/tasks/DIST-01\.md" release-plz.toml vanta-memory/ docs/api/` → 0
al cerrar. **El task file `DIST-01.md` NO se recrea** (la purga fue una decisión del owner).

## Spec (SDD)

N/A — tarea 100% docs sin decisiones técnicas ni símbolos públicos nuevos: solo se sustituye
el texto de una referencia muerta por la de un documento vivo.

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) el task file `DIST-01.md` no se recrea; (2) el hold de
  `vanta-memory` en `release-plz.toml` (`release = false`) sigue intacto; (3) no se edita nada
  fuera de la zona exclusiva.
- **Comandos de verificación:** `rg -n "docs/dev/tasks/DIST-01\.md" release-plz.toml vanta-memory/ docs/api/` → 0 ·
  `Test-Path docs/dev/tasks/FIND-332.md` → True · `rg -n "release = false" release-plz.toml` → el hold sigue.
- **Deuda pendiente:** ninguna.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-476: ...` |
| `lastAction` | Último step ✅ |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | FIND-1011 (siguiente del plan) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (se elimina deuda documental: 4 referencias muertas).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | `rg` de la zona → 0; los 4 destinos existen; `check-docs.mjs` exit 0 |
| **Commit** | Commit atómico (4 líneas), conventional (`docs:`), índice aislado + verificación por contenido |
| **Release** | No aplica (sin cambio de código ni de release): el único gate de release es que `release-plz.toml` siga parseando (hold intacto) |

## Herramientas necesarias

- `rg`, `Test-Path`, `node scripts/docs/{check-links,check-docs,gen-index}.mjs`
- `codegraph_codegraph_explore` (blast radius) y `codebase-memory-mcp_check_index_coverage`

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `ci-cd-and-automation` (policy CI/release),
`git-workflow-and-versioning` (policy CI/release), `documentation-and-adrs` (policy API docs),
`api-and-interface-design` (policy API docs), `writing-guidelines`, `writing-plans` +
`documentation-skill` (MUST del AGENTS.md del proyecto para editar `.md` bajo `docs/`).
`SDP: v3, taskType Documentation, baseSkills [writing-guidelines, writing-plans, campaign-executor, progreso], pinned [ci-cd-and-automation, git-workflow-and-versioning, documentation-and-adrs, api-and-interface-design]`.

## Investigation Notes

- **Medición de baseline (2026-12-16T10:47):** `rg -n "docs/dev/tasks/DIST-01\.md" release-plz.toml vanta-memory/ docs/api/` → 4 matches
  (`release-plz.toml:83`, `vanta-memory/README.md:7`, `vanta-memory/Cargo.toml:16`, `docs/api/VANTA_MEMORY.md:37`).
- **Destinos vivos (Test-Path True):** `docs/dev/tasks/FIND-332.md` (setup, hold y receta medidos),
  `docs/dev/workflow/PUBLISH.md` (runbook por registry; §Crates publish decision per crate),
  `docs/dev/avance/activo/vanta-memory.md` §DIST-01 (registro de la decisión original).
- **Blast radius codegraph:** `codegraph_codegraph_explore` no indexa TOML/Markdown → devolvió símbolos
  de código llamados `memory` (ruido). El blast radius real es textual y se midió con `rg` (arriba).
- **Referencias fuera de zona (NO tocadas):** `docs/dev/reviews/*`, `docs/dev/Backlog.md`,
  `docs/dev/tasks/closed/DIST-05.md`, el plan file. `PUBLISH.md` menciona "DIST-01" sin la ruta
  completa en su tabla; el contrato verifica la ruta exacta `docs/dev/tasks/DIST-01.md`.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [ ] **SECURITY** — no aplica: no hay trust boundaries, input de usuario, auth, dependencias ni FFI. Solo comentarios y prosa.
- [ ] **PERFORMANCE** — no aplica: no hay hot path; no cambia código ejecutable.

## Steps

### Step 1: Editar las 4 referencias (slice único documental)
- **Archivos:** `release-plz.toml` · `vanta-memory/Cargo.toml` · `vanta-memory/README.md` · `docs/api/VANTA_MEMORY.md`
- **Acción:** sustituir cada referencia a `docs/dev/tasks/DIST-01.md` por un destino vivo,
  citado por sección (nunca por línea):
  - `release-plz.toml` → `docs/dev/tasks/FIND-332.md §Pasos de desbloqueo (owner)` + `docs/dev/workflow/PUBLISH.md §Crates — publish decision per crate`
  - `vanta-memory/Cargo.toml` → `docs/dev/tasks/FIND-332.md`
  - `vanta-memory/README.md` → `docs/dev/tasks/FIND-332.md` (enlace relativo)
  - `docs/api/VANTA_MEMORY.md` → `docs/dev/tasks/FIND-332.md §Verificación del setup (4 gates)` (enlace relativo) + `docs/dev/avance/activo/vanta-memory.md §DIST-01` (registro de la decisión)
- **Verify:** `rg -n "docs/dev/tasks/DIST-01\.md" release-plz.toml vanta-memory/ docs/api/` → 0 (exit 1, sin líneas) ✅
- **Estado:** ✅ COMPLETED

### Step 2: Gates de docs
- **Archivos:** ninguno (solo lectura)
- **Acción:** `node scripts/docs/check-docs.mjs` (debe seguir exit 0) · `node scripts/docs/gen-index.mjs --check`
  (baseline ya stale por otros carriles) · `node scripts/docs/check-links.mjs` (baseline ya 1 broken link
  pre-existente en `docs/index.md`; el cambio no debe agregar ninguno)
- **Verify:** `check-docs` exit 0 ✅; `check-links` exit 1 con el MISMO único broken link del baseline
  (`docs/index.md` → plan archivado, pre-existente de otro carril; links internos 4184 → 4186 = mis 2 links
  nuevos resueltos) ✅; `gen-index --check` sigue stale en los mismos 2 generados (`docs/index.md`,
  `llms.txt` — fuera de zona y `llms.txt` prohibido; mi task file sube el conteo 1248 → 1249)
- **Estado:** ✅ COMPLETED

### Step 3: Review P2-01 + commit local
- **Archivos:** los 4 de la zona + este task file
- **Acción:** review por `vanta-review` (agente distinto) y commit con índice aislado:
  `& ./dev-tools/git-commit-isolated.ps1 -Message "docs: FIND-476 — reapuntar las 4 refs a DIST-01.md" -Paths ... -ExpectPresent ...`
- **Verify:** `git show --stat HEAD` solo con los 5 paths
- **Estado:** ✅ COMPLETED

## Dependencias

- Ninguna (wave 0).

## Review (GATE — agente distinto, P2-01)

> Tier **Adversarial** por glob: el diff toca `docs/api/**` (aunque allí sea una línea de prosa).

- **Revisor:** `vanta-review` (subagente, contexto fresco, sesión `ses_d80a89a48ffe4oPa50lnCS7dw8`).
  **Fallback de modelo declarado:** el pin del reviewer no estaba disponible (límite de uso) → relanzado
  UNA vez con el modelo de la sesión invocante (`opencode-go/subq-savant-1.4-free`). El contexto es
  distinto (P2-01 de contexto ✅), pero **mismo modelo que el implementador → review no independiente a
  nivel de modelo**: el orquestador debe exigir una segunda revisión con modelo distinto o humana antes
  de cerrar.
- **Premisa (H-07):** ✅ confirmada — baseline desde HEAD: `git grep -n … HEAD -- release-plz.toml vanta-memory/ docs/api/` → 4 matches;
  re-medido ahora: `rg -n "docs/dev/tasks/DIST-01\.md" release-plz.toml vanta-memory/ docs/api/` → 0 líneas (exit 1);
  `Test-Path docs/dev/tasks/DIST-01.md` → False; los 3 destinos → True.
- **Enfoque:** ✅ correcto: reapuntar y no recrear (la purga `2cbe9fe9f` fue pedida por el owner; recrearlo
  reintroduce lo que la purga resolvió). Cada destino cubre el tema, citado por sección.
- **Cómo se probó:** gates re-ejecutados por el revisor (no auto-reporte): `check-docs` exit 0 ·
  `check-links` con exactamente el único broken pre-existente (`docs/index.md` → plan archivado, ajeno al
  diff) y 4186 links internos (4184 del baseline + mis 2, ambos resueltos) · `gen-index --check` stale solo
  en `docs/index.md` y `llms.txt` (fuera de zona, stale ya en el baseline) · hold intacto
  (`release-plz.toml`: vantadb-wasm y vanta-memory) · diff +7/−4 solo en los 4 ficheros.
- **Checklist anti-hábitos tóxicos:** ✅ los 11 ítems verificados por el revisor (sin salidas
  inventadas, sin auto-reporte, sin fallos ocultos, SDP cubierto).
- **Veredicto:** ✅ approve (nit opcional de nombre de sección aplicado después del veredicto).

## Notas

- La purga de 508 COMPLETED fue una decisión del owner (`2cbe9fe9f`); recrear `DIST-01.md`
  reintroduciría el problema que la purga resolvió (pre-mortem del plan).
- El contenido de la decisión original vive en `docs/dev/avance/activo/vanta-memory.md` §DIST-01;
  el estado vigente (hold + receta) en `docs/dev/tasks/FIND-332.md`; el runbook en `PUBLISH.md`.
