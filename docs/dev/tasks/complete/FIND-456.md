---
title: "FIND-456: harness W0 residuales - release-ci sin numero congelado, Entry Points 1:1 y conteos medidos"
kind: task
status: completed
description: "release-ci.md no cita «8 instancias» (cita el comando de medición), la tabla Entry Points lista 1:1 los 15 commands reales (telemetry-inspect/report) y los conteos de skills son lecturas fechadas o comandos; harness contract verde."
---

# FIND-456: harness W0 residuales — release-ci sin número congelado, Entry Points completos, conteos de skills medidos

## Metadata
- **Plan file:** docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md (Task 20)
- **Fuente:** Backlog FIND-456 · plan Task 20
- **Esfuerzo:** 🟠 2-3d (plan) · **Appetite:** 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Docs (harness `.opencode/`)
- **Turns estimados:** 8
- **Medición:** `(Select-String -Path .github/workflows/*.yml -Pattern '^\s*continue-on-error:').Count` → 36; `(Get-ChildItem .opencode/commands -File).Count` → 15
- **Creado:** 2026-12-17T17:36
- **last-synced:** 2026-12-17T17:55
- **Estado (task status):** ✅ COMPLETED (commit `.opencode` `8abcbdd`; la fila del plan la cierra el orquestador)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Todo agente que lea `.opencode/AGENTS.md` (Entry Points, § Skills Manifest, Path Resolution); cualquier lector de reglas que lea `.opencode/rules/release-ci.md`; lectores de `.opencode/SKILLS-MANIFEST.md` |
| Callees | Ninguno (Markdown; sin imports) |
| Implicaciones | Sin cambio de comportamiento: solo doc del harness. El gate propio del repo `.opencode` (`.githooks/pre-commit` → `node ../dev-tools/check-harness-contract.mjs --root ..`) debe seguir verde. No cambia API, CLI, SDK, performance ni serialización |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.opencode/rules/release-ci.md` (42 L) · `.opencode/references/task-system.md` · `.opencode/references/definition-of-done.md` · `.opencode/references/clean-code-clean-architecture.md` (Apéndice V) · `dev-tools/check-harness-contract.mjs` (secciones relevantes) · `dev-tools/git-commit-isolated.ps1`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno (Markdown).
- **Archivos que referencian a los editados (referencias entrantes):** `AGENTS.md` es leído por todos los agentes (`agents/*.md`) y por el prompt pipeline; `SKILLS-MANIFEST.md` es referenciado desde `AGENTS.md` (§ Manual de Operación, § Skills Manifest); `rules/release-ci.md` desde `AGENTS.md` § Reglas del Proyecto (tabla de áreas). `dev-tools/check-harness-contract.mjs` camina `.opencode/commands`, `AGENTS.md` y `task-system/prompts`.
- **Veredicto impacto:** bajo — cambios de prosa/conteos; nada ejecutable depende del texto exacto salvo gates del harness (se verifican).

## Contrato

"`node dev-tools/check-harness-contract.mjs --root .` → `harness contract holds` y: (a) `release-ci.md` ya no cita «8 instancias» congelado — cita el comando de medición; (b) la tabla Entry Points de `AGENTS.md` lista los 15 commands reales de `.opencode/commands/` (incluye `telemetry-inspect` y `telemetry-report`); (c) los conteos de skills de `AGENTS.md`/`SKILLS-MANIFEST.md` son lecturas fechadas 2026-12-17 o comando de medición."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Entry Points y los 2 commands telemetry | A) agregar 2 filas (son `commands/*.md` reales: la tabla es 1:1 con el directorio) / B) declarar que no son entry points (contradice el criterio de la tabla y el uso `/telemetry-*`) | A | ✅ decidido-por-evidencia: `(Get-ChildItem .opencode/commands -File).Count` → 15; la tabla tenía 13 |
| 2 | Conteos de skills | A) número nuevo congelado / B) lectura fechada / C) solo comando | B en las 4 copias de AGENTS/MANIFEST + C en `SKILLS-MANIFEST.md:3` (comando junto a la fecha) | ✅ decidido-por-evidencia: la lección de `FIND-825` (una cifra congelada se desactualiza sola); medido hoy: 341 dirs / 326 con SKILL.md / 7 del proyecto |
| 3 | `release-ci.md:40` | A) número nuevo / B) comando sin número | B — misma redacción que `AGENTS.md:597` («el número no se cita: se mide») | ✅ decidido-por-evidencia: `AGENTS.md:597-604` (FIND-825) |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** no tocar WIP ajeno de `.opencode` (commands telemetry, `task-system/memory/*`); no fijar un número nuevo como verdad sin fecha/comando; el harness contract debe quedar verde antes y después; no debilitar Regla 2 (prohibición de `continue-on-error` sin CATEGORY).
- **Comandos de verificación:** `node dev-tools/check-harness-contract.mjs --root .` → `harness contract holds (16 checks)`; `git -C .opencode status --short` para separar WIP ajeno del propio.
- **Deuda pendiente:** el texto «6 skills del proyecto» (`AGENTS.md:178,210,260,298`) sigue diciendo 6 mientras `.opencode/skills/` tiene 7 (se sumó `plan-batch`) — fuera del alcance medido de esta fila; anotado como `NOTICED BUT NOT TOUCHING`. La lectura fechada de `continue-on-error` en `AGENTS.md:600-601` (39/2 al 2026-11-27; hoy 36/0) es una lectura fechada con su comando, por diseño no se re-cita.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-456: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS con steps pendientes |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | FIND-460 (siguiente tarea de la wave 5) |

`contract`:
- `verificacion`: `node dev-tools/check-harness-contract.mjs --root .` → holds
- `evidencia`: claim «release-ci ya no cita 8 instancias» ← `rg -n '8 instancias' .opencode/rules/release-ci.md` → 0; claim «15 commands listados» ← tabla Entry Points de `AGENTS.md`; claim «conteos fechados» ← `(Get-ChildItem $HOME/.agents/skills -Directory).Count` → 341
- `artefactos`: `.opencode/AGENTS.md`, `.opencode/SKILLS-MANIFEST.md`, `.opencode/rules/release-ci.md`, este task file
- `invariantes`: WIP ajeno intacto; harness contract verde
- `deuda`: ver § Invariantes de dominio
- `queda_pendiente`: fila del plan + Backlog (archivos compartidos, los cierra el orquestador)

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (solo doc; no se introduce deuda nueva).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable: harness contract verde + los 3 ítems (a)(b)(c) medidos |
| **Commit** | Commit atómico en el repo `.opencode` (configOpencode) por paths propios; conventional commit; verificación mecánica |
| **Release** | N/A — cambio del harness local, no toca crates ni registries (justificado) |

## Herramientas necesarias
- Terminal: `node dev-tools/check-harness-contract.mjs --root .` (gate del repo `.opencode`); `rg`/`Select-String` para las mediciones
- `git -C .opencode` (repo separado configOpencode) + `dev-tools/git-commit-isolated.ps1` (índice privado)

**Skills cargadas (SDP):** campaign-executor (base) · progreso (base) · doubt-driven-development (pinned: harness) · incremental-implementation (lifecycle BUILD) · test-driven-development (lifecycle BUILD) · context-engineering (lifecycle BUILD) · source-driven-development (lifecycle BUILD). `frontend-ui-engineering` devuelta por SDP pero NO cargada: el contrato no toca `web/` ni UI.

## Investigation Notes

- **WIP ajeno vivo en la zona al iniciar (2026-12-17 17:32-17:33):** `AGENTS.md`, `SKILLS-MANIFEST.md` y `rules/release-ci.md` estaban modificados en el worktree de `.opencode` por otro carril (FIND-450, wave 4, no commiteado). Sus ediciones ya incluyen: `release-ci.md:40` con el comando 36/0 fechado, conteos 341/326/7 en `SKILLS-MANIFEST.md` y la ruta `docs/specs/CONSTRAINTS.md` en `AGENTS.md:109`. Decisión: no pisar; al cerrar, el commit por paths propios decide qué entra (ver Notas).
- **Mediciones (2026-12-17):** `continue-on-error` claves = 36 (0 sin `# CATEGORY:`); `commands/` = 15 archivos; `~/.agents/skills` = 341 dirs (326 con `SKILL.md`); `.opencode/skills` = 7 dirs.
- **SDP v3:** `pinned: doubt-driven-development` (harness) cargada.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 4 |
| % completado | 0% |

## Fase 1 — Evidencia de Debugging (GATE — solo tipo Bug)

N/A — no es tipo Bug (`fix:`): es un cierre documental del harness.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- **SECURITY:** no aplica — no toca trust boundaries, input de usuario, auth, datos ni dependencias. Es prosa de reglas.
- **PERFORMANCE:** no aplica — no toca hot paths (Markdown del harness).

## Steps

### Step 1: release-ci sin número congelado
- **Archivos:** `.opencode/rules/release-ci.md`
- **Acción:** reemplazar «hoy hay 8 instancias en 4 workflows (…lista…)» por la redacción de `AGENTS.md:597`: «el número no se cita: se mide» + el comando (`rg -n '^\s*continue-on-error:' .github/workflows/` y su variante `| rg -v CATEGORY`).
- **Verify:** `rg -n '8 instancias' .opencode/rules/release-ci.md` → 0 y `rg -n 'continue-on-error:' .opencode/rules/release-ci.md` → el comando citado.
- **Estado:** ✅ COMPLETED — resuelto por el prerequisito FIND-450 (commit `64ca78b`): la regla cita el comando y la lectura fechada. Verificado: `rg '8 instancias'` → 0.

### Step 2: Entry Points 1:1 con commands/
- **Archivos:** `.opencode/AGENTS.md`
- **Acción:** agregar las 2 filas telemetry (`/telemetry-inspect <session_id>` y `/telemetry-report`) a la tabla Entry Points, 1:1 con `.opencode/commands/*.md`.
- **Verify:** `(Get-ChildItem .opencode/commands -File).Count` → 15 y las 15 filas (14 vigentes + `/build` eliminado) presentes en la tabla.
- **Estado:** ✅ COMPLETED — RED: 2 files sin fila (`telemetry-inspect.md`, `telemetry-report.md`); edit aplicado; GREEN: 0 files sin fila.

### Step 3: conteos de skills medidos
- **Archivos:** `.opencode/AGENTS.md`, `.opencode/SKILLS-MANIFEST.md`
- **Acción:** reemplazar «~340 dirs (325 con SKILL.md, medido 2026-12-07)» por la lectura fechada 2026-12-17 (341 dirs / 326 con SKILL.md) en las 4 copias y dejar el comando de medición en `SKILLS-MANIFEST.md:3`.
- **Verify:** `rg -n '325 con SKILL.md|medido 2026-12-07' .opencode/AGENTS.md .opencode/SKILLS-MANIFEST.md` → 0.
- **Estado:** ✅ COMPLETED — resuelto por FIND-450 (`64ca78b`): los conteos (proyecto 7, global 341/326) son comandos con lectura fechada. Verificado: `rg '325 con SKILL.md|medido 2026-12-07'` → 0.

### Step 4: verify + commit
- **Archivos:** `.opencode/AGENTS.md` (único edit de esta tarea)
- **Acción:** `node dev-tools/check-harness-contract.mjs --root .`; commit aislado en `.opencode` con `-ExpectPresent` por fragmento propio.
- **Verify:** harness contract holds; commit releído del HEAD.
- **Estado:** ✅ COMPLETED — verify: `harness contract holds (16 checks)`; commit `.opencode` `8abcbdd`.

## Dependencias
- FIND-450 (wave 4, mismos ficheros): al iniciar, su WIP estaba en el worktree sin commitear.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (agente distinto, contexto fresco). **Fallback de modelo declarado:** el pin de `vanta-review` no tenía cuota (`Free usage limit reached`) → relanzado una vez con el modelo de la sesión invocante (`opencode-go/subq-savant-1.4-free`). Veredicto **NO independiente en modelo** (sí en contexto): exige segunda revisión con modelo distinto o revisión humana antes de cerrar.
- **Premisa (H-07):** confirmada — re-ejecutada por el revisor: `(Select-String -Path .github/workflows/*.yml -Pattern '^\s*continue-on-error:').Count` → 36; `(Get-ChildItem .opencode/commands -File).Count` → 15; cobertura commands→AGENTS.md → vacía; `rg -n '8 instancias' .opencode/rules/release-ci.md` → 0; `node dev-tools/check-harness-contract.mjs --root .` → `harness contract holds (16 checks)`
- **Enfoque:** correcto — hunk mínimo (2 filas), 1:1 con `commands/*.md`; alternativa agrupada `/telemetry-*` descartada (la tabla es por archivo).
- **Cómo se probó:** contrato mecánico re-ejecutado por el revisor (5 comandos), no auto-reporte.
- **Checklist anti-hábitos tóxicos:** ✅ sin salidas inventadas · ✅ sin clarificación saltada · ✅ done verificado contra acceptance criteria · ✅ sin fallos ignorados · ✅ sin reintentos en bucle · ✅ pasos conectados al objetivo · ✅ sin degradar chequeos.
- **Veredicto:** ✅ approve — nit no bloqueante: `argument-hint: <session_id|latest>` vs la fila `<session_id>`; la descripción ya menciona `latest` (sin cambio).

## Notas

- **Concurrencia resuelta (2026-12-17 17:40):** al iniciar, FIND-450 tenía WIP vivo sobre los mismos 3 ficheros (writes 17:32-17:36). Se esperó su commit (`64ca78b`, poll hasta CLEAN) y se trabajó sobre su HEAD: sus ítems (a) y (c) ya están; mi único edit es el de Entry Points (b).
- `NOTICED BUT NOT TOUCHING`: «6 skills del proyecto» en `AGENTS.md` (§ Path Resolution, § .opencode Repo Separado, § Skills Manifest, § Orchestration) vs 7 dirs reales (`plan-batch`) → candidato a `FIND-*` del orquestador.
- `NOTICED BUT NOT TOUCHING`: `AGENTS.md:600-601` cita 39 claves / 2 sin tag (lectura fechada 2026-11-27); hoy 36/0. Es lectura fechada con comando, no cifra congelada.
- Commit: repo `.opencode` separado (configOpencode); el task file y el plan viven en el repo padre y los cierra el orquestador.
