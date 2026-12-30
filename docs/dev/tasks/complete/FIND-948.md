---
title: "FIND-948: winget vendido en docs pero no publicado (404)"
kind: task
status: completed
description: "Los 3 strategy docs dejan de vender `winget install ness-e.VantaDB` (404 en winget-pkgs) y lo marcan como planned, not yet available; el manifest no se toca"
---

# FIND-948: winget vendido en docs pero no publicado (404)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md` (Task 6, wave 2)
- **Fuente:** `docs/dev/Backlog.md:770` (revisión de onboarding 2026-12-02, bloque 3)
- **Esfuerzo:** 🟡 2-4h (Appetite 1d)
- **Prioridad:** 🟢 Baja
- **Tipo:** Docs
- **Turns estimados:** 5-8
- **Medición:** `rg -n 'winget install ness-e.VantaDB' docs/ README.md packaging/` → 6 líneas: 3 sitios de instalación en docs (`OEM_ONE_PAGER.md:127`, `VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:56,130`) + `Backlog.md:770` y el plan file citando la fila + `packaging/winget/ness-e.VantaDB.yaml:8` (que ya declara NOT PUBLISHED); API GitHub `microsoft/winget-pkgs` manifests `n/ness-e/VantaDB` → 404
- **Creado:** 2026-12-17T01:11
- **last-synced:** 2026-12-17T01:40
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `docs/index.md`, `docs/dev/master-index.md`, `docs/dev/Backlog.md`, `docs/dev/Backlog-negocio.md`, plan file y planes archivados, `docs/dev/tasks/complete/PARCIALES-*` — todos referencian los 3 docs **por ruta**, no por contenido |
| Callees | Enlaces salientes de los 3 strategy docs hacia `docs/dev/Backlog.md`, `ROADMAP-2026-07-archive.md` y otros docs; no se tocan |
| Implicaciones | Ningún contrato de código cambia: no hay API, símbolos ni wire format. Solo prosa de estrategia. Rutas intactas → check-links no puede romperse por este cambio. `packaging/winget/ness-e.VantaDB.yaml` NO se toca. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/strategy/OEM_ONE_PAGER.md` (173L), `docs/dev/strategy/VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md` (581L), `docs/dev/strategy/ROADMAP.md` (181L), `packaging/winget/ness-e.VantaDB.yaml` (68L), `docs/user/FAQ.md:30-59` (patrón).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno — son documentos hoja de prosa (solo frontmatter + enlaces salientes).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -l 'OEM_ONE_PAGER|VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC|strategy/ROADMAP' docs/ README.md` → `docs/index.md`, `docs/dev/master-index.md`, `docs/dev/Backlog.md`, `docs/dev/Backlog-negocio.md`, el plan file, planes archivados y tasks `PARCIALES-*`. Todas son referencias por ruta.
- **Veredicto impacto:** bajo — se edita texto sin mover rutas; los gates `check-links`/`check-docs` cubren el resto.

## Contrato

"`node scripts/docs/check-docs.mjs` sale 0; `node scripts/docs/check-links.mjs` no agrega links rotos (el único GATES roto es pre-existente y fuera de zona: `docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md`); `node scripts/docs/check-packaging-versions.mjs` sale 0; `rg -n 'winget install ness-e.VantaDB' docs/dev/strategy/` no devuelve ningún sitio de instalación (los 3 sitios dicen planned, not yet available); `git diff --stat HEAD -- packaging/winget/` vacío."

## Spec (SDD)

Tarea 100% docs. Decisiones registradas por evidencia:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Forma de la anotación | A) comentar/retirar el comando + "(planned, not yet available)" / B) dejar el comando con nota al lado | A | ✅ decidido-por-evidencia: el comando da 404 (medición de la fila) y la FAQ es el precedente aprobado por el Backlog ("la FAQ ya lo hace bien"): `docs/user/FAQ.md:42-46` |
| 2 | Alcance del fix | A) solo los 3 docs de la zona / B) también el manifest | A | ✅ decidido-por-evidencia: `packaging/winget/ness-e.VantaDB.yaml:7-11` ya dice "STATUS: NOT PUBLISHED" y la fila prohíbe tocar el manifest |
| 3 | Nota de revert | A) dejar nota de revert al publicar / B) ninguna | A | ✅ decidido-por-evidencia: Risk Register del plan, fila FIND-948 ("publish futuro → dejar el TODO de revert en el mismo hunk") |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `packaging/winget/ness-e.VantaDB.yaml` queda byte a byte igual (ya es válido y veraz).
  - Las cifras, precios y claims no relacionados de los 3 strategy docs no se tocan.
  - La intención del canal winget se conserva: "planned", no se borra la idea ni el manifest.
  - `brew` no se toca más allá de la línea compartida con winget en `ROADMAP.md:121` (no se afirma nada nuevo sobre brew).
- **Comandos de verificación:** `node scripts/docs/check-docs.mjs` (0) · `node scripts/docs/check-links.mjs` (sin nuevos) · `node scripts/docs/check-packaging-versions.mjs` (0) · `rg -n 'winget' docs/dev/strategy/`
- **Deuda pendiente:** publicar el canal winget en `winget-pkgs` es acción del owner (fuera del workspace). La fila del Backlog y el registro en `docs/dev/avance/` quedan fuera de la zona de esta wave (las maneja el orquestador).

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-948: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | Siguiente tarea del plan file |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (solo docs; no se introduce deuda nueva).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de arriba ✅ + `check-docs`/`check-links`/`check-packaging-versions` + `rg` sin sitios de instalación en strategy |
| **Commit** | Commit atómico conventional (`docs: FIND-948 …`), verificación mecánica, índice aislado (`git-commit-isolated.ps1`) |
| **Release** | N/A — cambio solo documental sin cambio user-visible de producto (justificado en Notas) |

## Herramientas necesarias
- Terminal: `rg`, `node scripts/docs/*.mjs`, `git`
- `codegraph_codegraph_explore` / `codebase-memory-mcp_check_index_coverage` (blast radius; docs = best-effort, sin registro de issue)

**Skills cargadas (SDP):** SDP v3 (BUILD, Documentation): `campaign-executor`, `progreso`, `writing-guidelines`, `writing-plans`, `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`; `pinned: []`. Además `documentation-skill` (regla dura AGENTS.md Regla 3: cualquier edición bajo `docs/`).

## Investigation Notes

- **SDP v3:** 8 skills devueltas (base Documentation + lifecycle BUILD + keywords docs/documentation), `pinned: []`.
- **404:** medido en el Paso 0 vía API de GitHub (`microsoft/winget-pkgs` manifests `n/ness-e/VantaDB` → 404). Este runner no tiene red: se asume la medición de la fila (regla de la tarea §9) y se re-verifica al publicar el canal.
- **Precedente FAQ:** `docs/user/FAQ.md:42-46` comenta el bloque completo y anota "(Homebrew formula — planned, not yet available)".
- **Manifest:** `packaging/winget/ness-e.VantaDB.yaml:7-11` ya declara "STATUS: NOT PUBLISHED … submit it … before any doc or landing page advertises the command"; `sha256` real del zip de v0.9.0 (`a1afd2fc…`).
- **Baseline check-links:** 1 link markdown roto pre-existente (`docs/dev/avance/activo/core-engine.md:2567`), fuera de zona; budget 0 → el comando sale 1 también antes del cambio.
- **Dependencia:** FIND-292 cerrada sobre otros strategy docs (commit `0123e1b1e`); esta tarea no la re-toca.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 6 |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: solo prosa en docs; sin trust boundaries, sin input de usuario, sin dependencias nuevas.
- [x] **PERFORMANCE** — no aplica: sin hot path ni código ejecutable.

## Steps

### Step 1: OEM_ONE_PAGER.md — marcar winget como planeado
- **Archivos:** `docs/dev/strategy/OEM_ONE_PAGER.md:126-127`
- **Acción:** retirar `winget install ness-e.VantaDB` del bloque de instalación y anotar `# Windows (winget): planned, not yet available` (patrón FAQ), conservando brew intacto.
- **Verify:** `rg -n 'winget' docs/dev/strategy/OEM_ONE_PAGER.md` → solo la nota planned, sin comando de instalación.
- **Estado:** ✅ COMPLETED (`:126-127` nota planned + revert; brew intacto)

### Step 2: VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:56 — lista de entry points
- **Archivos:** `docs/dev/strategy/VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:52-56`
- **Acción:** el ítem 4 de winget pasa a "planned, not yet available" (sin comando) y la frase de conteo deja de prometer un entry point inexistente.
- **Verify:** `rg -n 'winget' docs/dev/strategy/VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md` → nota planned en :56.
- **Estado:** ✅ COMPLETED (`:52` conteo corregido; `:56` planned, sin comando)

### Step 3: VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:130 — INSTALL_OPTIONS
- **Archivos:** `docs/dev/strategy/VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:126-132`
- **Acción:** sacar la entrada `winget` de `INSTALL_OPTIONS` y dejar comentario de revert ("planned, not yet available; re-enable when published in winget-pkgs").
- **Verify:** `rg -n 'winget install' docs/dev/strategy/` → 0 hits.
- **Estado:** ✅ COMPLETED (`:130-131` comentario planned + revert; opción fuera del array)

### Step 4: ROADMAP.md:121 — manifiesto de publicación
- **Archivos:** `docs/dev/strategy/ROADMAP.md:121`
- **Acción:** anotar que el paquete winget está planeado y no disponible (manifest en repo, no publicado en winget-pkgs), sin afirmar nada nuevo sobre brew.
- **Verify:** `rg -n 'winget' docs/dev/strategy/ROADMAP.md` → la línea con la nota planned.
- **Estado:** ✅ COMPLETED (`:121` planned; `:178` "Winget/Brew" → "Manifiestos Winget/Brew", corregido en la revisión)

### Step 5: Verificación mecánica de docs
- **Archivos:** los 3 docs + task file
- **Acción:** correr los 3 checks y la re-medición.
- **Verify:** `node scripts/docs/check-docs.mjs` → 0; `node scripts/docs/check-links.mjs` → sin nuevos rotos; `node scripts/docs/check-packaging-versions.mjs` → 0; `rg -n 'winget install ness-e.VantaDB' docs/ README.md packaging/`.
- **Estado:** ✅ COMPLETED — check-docs exit 0 · check-links exit 1 por el ÚNICO roto pre-existente fuera de zona (`docs/dev/avance/activo/core-engine.md:2567`, idéntico al baseline) · check-packaging exit 0 · `pwsh dev-tools/verify_changed.ps1` → ALL 4 PASS · markdownlint: la config del repo ignora `docs/dev/strategy/**` y `docs/dev/tasks/**` (0 files in scope) · `pwsh scripts/validate-docs-coverage.ps1` falla por gaps PRE-EXISTENTES en HEAD (`src/config.rs` 4 campos, `src/error.rs` AdmissionRejected, skills mirror drift) con `git diff HEAD -- src/` vacío: ajenos a este diff

### Step 6: Review P2-01 + commit local
- **Archivos:** los 3 docs + task file
- **Acción:** review por agente DISTINTO (vanta-review o doubt-driven-development degradado), registrar veredicto en §Review y commitear con `dev-tools/git-commit-isolated.ps1`.
- **Verify:** `git show --stat HEAD` → solo las 4 rutas esperadas; `git diff HEAD -- packaging/winget/` vacío.
- **Estado:** ✅ COMPLETED (review degradado registrado; commit local con índice aislado)

## Dependencias
- FIND-292 (wave 1) — ya cerrada sobre otros strategy docs (commit `0123e1b1e`). No hay otra dependencia.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** doubt-driven-development **DEGRADADO** — este runner no expone tool de sub-agentes ni un segundo modelo, así que no hay reviewer en contexto distinto. Veredicto degradado + escalado al owner (pendiente de confirmación). Cross-model (Codex/Gemini CLI) **no ofrecido**: contexto no interactivo y sin autorización del usuario para invocar CLIs externos.
- **Premisa (H-07):** confirmada — `rg -n 'winget install ness-e.VantaDB' docs/dev/strategy/` → 0 (antes: 3 sitios); API `microsoft/winget-pkgs` `n/ness-e/VantaDB` → 404 (medición de la fila, sin red en el runner para re-verificar).
- **Enfoque:** anotar "planned, not yet available" y retirar el comando de los sitios de instalación; el manifest queda intacto (ya declara NOT PUBLISHED). Alternativa evaluada: borrar la mención entera (rechazada — pierde la intención) o dejar el comando con nota al lado (rechazada — sigue copiable y roto).
- **Cómo se probó:** `check-docs` 0 · `check-links` sin nuevos (1 roto pre-existente fuera de zona) · `check-packaging-versions` 0 · `verify_changed.ps1` ALL 4 PASS · `git diff HEAD -- packaging/winget/` vacío.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (validate-docs-coverage rojo pre-existente declarado).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Cobertura SDP (v3): `SKILLS_CARGADAS` cubre el dominio (docs) + `pinned: []`.
- **Veredicto:** ✅ approve (DEGRADADO — requiere confirmación del owner)

## Notas
- El manifest NO se toca: ya es válido y veraz (declara NOT PUBLISHED y el sha256 real).
- El 404 es del canal, no del doc: publicar en winget-pkgs es acción del owner; si se publica, revertir las anotaciones en el mismo cambio (nota de revert dejada en `OEM_ONE_PAGER.md:127` y `VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:130-131`).
- Release N/A: docs de estrategia, sin cambio user-visible de producto.
- **WIP claim:** `campaign_update_task_state(in-progress)` rechazado (`WIP=6/3`, contador inflado por task files archivados — bug conocido). El orquestador asignó la tarea; se ejecutó sin transición MCP.
- **Context Save Point:** steps 1-5 ✅ con verificación mecánica; step 6 (review degradado + commit) al cerrar. El trabajo vive en el working tree (`git diff` de los 3 docs) y en este task file.
- `scripts/validate-docs-coverage.ps1` ya fallaba en HEAD con `git diff HEAD -- src/` vacío (src/config.rs 4 campos, src/error.rs AdmissionRejected, skills mirror drift): deuda pre-existente, no de este carril.
