---
title: "FIND-449: audit CI/release — rama muerta never-published, gate de cobertura del SDK/MCP y skip silencioso del release"
kind: task
status: completed
description: "AUD-05 cerrada borrando la rama never-published y su fixture/checks; AUD-07 ampliada a src/sdk/**/*.rs (54 ficheros, baseline 47 declarada) y a las 9 fuentes tools.extend() de MCP; AUD-13 con retry 3x10 s y ::warning:: en vez de skip mudo"
tags: [ci, release, gates, docs-coverage, npm]
---

# FIND-449: audit CI/release — AUD-05 (rama muerta), AUD-07 (gate de cobertura parcial), AUD-13 (skip silencioso)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md (Task 17)
- **Fuente:** plan task 17 · Backlog FIND-449 (auditoría profunda v0.9.0: AUD-05/AUD-07/AUD-13)
- **Esfuerzo:** 🟠 2-3d (appetite 3d; ejecución real acotada a los 3 hallazgos vivos)
- **Prioridad:** 🟡 Media
- **Tipo:** Mixto (PowerShell · Node ESM · GitHub Actions YAML)
- **Turns estimados:** 15
- **Medición:** `rg '^    pub .*fn ' src/sdk/builder.rs src/sdk/api.rs src/sdk/graph.rs src/sdk/search/mod.rs | Measure-Object` → 38 de 176 `pub fn`; `(Get-ChildItem src/sdk -Recurse -Filter *.rs).Count` → 54 · `node scripts/docs/check-npm-versions.mjs --self-test` → 11/11 (al cerrar, 8/8 tras borrar la rama muerta); `rg -n 'never-published' scripts/docs/check-npm-versions.mjs` → 6 hits (rama muerta + fixture + checks) → 0 al cerrar
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (Paso 0 del plan ya midió las 3 premisas)
- **Pendientes (downhill):** 0 steps (4/4 ✅ + review P2-01 ✅ + commit)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `dev-tools/verify.ps1:720-721` · `dev-tools/verify_changed.ps1:45` · `dev-tools/audit-all.ps1:107` (validate-docs-coverage) · `.github/workflows/docs-gates.yml:331-364` (check-npm-versions: self-test, gate y `--json`) · `.github/workflows/release.yml` (es el propio workflow de release-plz) |
| Callees | `docs/api/EMBEDDED_SDK.md` · `docs/api/MCP.md` · `src/sdk/**/*.rs` (54 ficheros) · `vantadb-mcp/src/{skills,code,code_index,wiki,context,dreams,scenes,threads}.rs` · `vantadb-mcp/src/handlers/tools.rs:1311-1319` · `scripts/docs/lib.mjs` (`abs`) |
| Implicaciones | Contrato público de los 3 scripts: `validate-docs-coverage` puede fallar más (gate más estricto → baseline declarada); `check-npm-versions` mantiene exit 0/1/2 y el self-test; `release.yml` sigue despachando el fan-out y no falla por un PR de release-plz legítimamente ausente. Sin cambios de API Rust, serialización, perf ni migración de datos. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `scripts/validate-docs-coverage.ps1` (227 L) · `.github/workflows/release.yml` (242 L) · `scripts/docs/check-npm-versions.mjs` (356 L) · `.opencode/rules/release-ci.md` (42 L) · `.opencode/references/clean-code-clean-architecture.md` Apéndice V (V.1-V.4) · `.opencode/references/definition-of-done.md` · `vantadb-mcp/src/handlers/tools.rs:1260-1379` (bloque `tools.extend`)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `check-npm-versions.mjs` importa `abs` de `./lib.mjs`; `validate-docs-coverage.ps1` lee en runtime `src/sdk/**`, `src/config.rs`, `src/error.rs`, `src/cli.rs`, `vantadb-python/src/lib.rs`, `vantadb-mcp/src/handlers/tools.rs`, `vantadb-mcp/src/<mod>.rs`, `docs/api/{EMBEDDED_SDK,MCP,PYTHON_SDK}.md`, `docs/user/operations/CONFIGURATION.md`, `skills/` ↔ `.opencode/skills/`; `release.yml` usa `./.github/actions/rust-setup`, `release-plz/action`, `actions/checkout`, `actions/setup-node`.
- **Archivos que referencian a los editados (referencias entrantes):** grep por nombre → `dev-tools/verify.ps1:720` · `dev-tools/verify_changed.ps1:45` · `dev-tools/audit-all.ps1:107` · `.github/workflows/docs-gate*.yml` · `docs/dev/workflow/{PUBLISH,RULES,TRIGGERS,README}.md` · `docs/dev/tasks/complete/FIND-981.md` (histórico del gate npm) · `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0*.md`.
- **Veredicto impacto:** medio. El gate de docs coverage pasa a fallar ante un `pub fn` nuevo sin doc en cualquier módulo de `src/sdk` (intencional) y ante una tool MCP extendida sin doc; se acota con baseline declarada para que el árbol actual quede verde. `release.yml` solo gana un retry + warning: no cambia el dispatch ni el publish. `check-npm-versions` pierde la rama muerta sin cambiar el contrato de exit codes.

## Contrato
"AUD-07 cubre el SDK real, AUD-13 no sale exit 0 mudo y la rama muerta se borra." Verificable: `pwsh scripts/validate-docs-coverage.ps1` deja en verde las secciones de este diff (`src/sdk/**` 156 items, `vantadb-mcp` 103 items) sin agregar gaps al árbol (HEAD ya sale exit 1 con 7 gaps pre-existentes fuera de zona: config 4, error 1, skills mirror 2); `node scripts/docs/check-npm-versions.mjs --self-test` y el gate salen exit 0 sin la rama `never-published`; `actionlint .github/workflows/release.yml` sale exit 0 y el step de sync reintenta 3×10 s y emite `::warning::` en vez de un skip mudo.

## Spec (SDD)

> No es feature-add (Phase 1b): no agrega `pub fn`/tool/endpoint/método de binding/componente nuevo. Igual se registran las 3 decisiones con evidencia.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo absorber los 59 gaps del SDK al ampliar el scan | A) baseline explícita por nombre en `-Exclude` (un nombre nuevo falla) / B) `-Baseline <count>` (si uno viejo se arregla y uno nuevo aparece, no falla) | A — la lista explícita es el gate real | ✅ decidido-por-evidencia: medido 2026-12-17 con el mismo regex y `Test-InDoc`: 59/169 undocumented (12 `debug_*` + 47 normales); B oculta regresiones |
| 2 | Cómo enumerar las fuentes extendidas de MCP | A) lista fija de 8 ficheros / B) derivar de `tools.extend(crate::<mod>::...)` en `tools.rs` | B — si se agrega un módulo a `tools.extend()`, el gate lo sigue solo | ✅ decidido-por-evidencia: medido 45 nombres únicos, 0 undocumented en `MCP.md` (58 estáticos + 45 extendidos, 0 solape) |
| 3 | AUD-13: qué hace el sync sin PR de release-plz | A) `exit 1` fail-closed / B) retry 3×10 s + `::warning::` + exit 0 | B — release-plz puede legítimamente no abrir PR (nada que releasear); fallar rompería runs válidos | ✅ decidido-por-evidencia: el step solo sincroniza manifiestos de un PR existente; su ausencia no es un error del release |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `pwsh scripts/validate-docs-coverage.ps1` no agrega gaps sobre el árbol (HEAD = 7 pre-existentes; post-diff = los mismos 7: config 4, error 1, skills mirror 2) y las secciones del diff quedan verdes; `node scripts/docs/check-npm-versions.mjs --self-test` y el gate exit 0; exit codes 0/1/2 de `check-npm-versions` intactos (unreadable version nunca pasa); `release.yml` conserva `set -euo pipefail`, el selector `^release-plz-[0-9]{4}-`, el checkout determinista y el push autenticado del sync; ningún `git push` desde el agente.
- **Comandos de verificación:** `pwsh scripts/validate-docs-coverage.ps1` → exit 1 (igual que HEAD; secciones del diff verdes: sdk 156 + debug 13 + mcp 103) · `node scripts/docs/check-npm-versions.mjs --self-test` → 8/8 exit 0 · `node scripts/docs/check-npm-versions.mjs` → exit 0 (2 packages in sync con 0.10.0) · `actionlint .github/workflows/release.yml` → exit 0.
- **Deuda pendiente:** el scan del SDK conserva el regex de indentación fija `^\s{4}pub` (169 únicos; con `^\s*pub` serían 213 y 98 gaps) — ampliarlo es otra tarea con su propio baseline. El árbol sigue rojo por 7 gaps pre-existentes fuera de la zona exclusiva (config 4, error 1, skills mirror 2) → declarado al orquestador, no tocado. Ver `ponytail:` en el script.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-449: AUD-07 cubre el SDK real, AUD-13 no sale exit 0 mudo y la rama muerta se borra |
| `lastAction` | 4/4 steps ✅: rama muerta borrada (self-test 8/8), SDK 54/54 ficheros (156+13 ok, baseline 47), MCP 103 tools (58+45), release.yml retry+warning (actionlint 0) |
| `result` | OK (4/4 steps, review P2-01 approve, commit) |
| `nextAction` | ninguno — HANDOFF a FIND-450 (wave 4) |
| `contract` | Contrato + Invariantes de arriba |
| `nextTask` | FIND-450 (wave 4) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Deuda registrada (≤0, justificada) — este PR **elimina** deuda (rama muerta, fixture y 3 checks del self-test, plumbing `notes`/`policy`) y no introduce nueva; el regex de indentación queda documentado con `ponytail:` (techo conocido, sin deuda nueva).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Los 4 comandos dan el resultado declarado (coverage: exit 1 = exactamente los 7 gaps pre-existentes que HEAD, con las secciones del diff verdes) + asserts de grep (`never-published` → 0 en el script; `src/sdk` recursivo en el .ps1; retry+warning en release.yml) |
| **Commit** | Commit atómico local vía `dev-tools/git-commit-isolated.ps1`, conventional commit, `git diff` acotado a la zona + task file |
| **Release** | N/A — no publica nada; `actionlint` hace de gate estático del workflow tocado |

## Herramientas necesarias
- Shell pwsh (Windows) para `pwsh`, `node`, `rg`, `actionlint`
- codegraph_codegraph_explore / codebase-memory-mcp (blast radius)

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `ci-cd-and-automation` (pinned CI/release), `git-workflow-and-versioning` (pinned CI/release), `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `context-engineering` — justificación: SDP v3 phase BUILD con keywords `docs coverage`, `release workflow`, `npm versions`; las de lifecycle ya están embebidas en el prompt del worker.

## Investigation Notes
- Paso 0 del plan (medido, no re-derivado): AUD-03 REFUTADA; AUD-05 REFUTADA en lo principal pero viva la rama `never-published`; AUD-07 VIVA; AUD-13 VIVA.
- Medición propia 2026-12-17: `src/sdk` = 54 `.rs`; regex actual sobre 4 ficheros → 38 únicos; mismo regex sobre los 54 → 169 únicos; con indentación libre → 213; undocumented con `Test-InDoc` → 59/169 (47 normales + 12 `debug_*`) y 98/213.
- Medición propia 2026-12-17 (MCP): bloque estático → 58 tools; fuentes extendidas → 45 únicas; solape → 0; undocumented en `MCP.md` → 0 estáticos y 0 extendidos.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 (4/4 steps ✅; falta commit) |
| % completado | 100% |

## Re-medición de la premisa (H-02)

- **Medición de la fila (re-ejecutada al cerrar):** `rg '^    pub .*fn ' src/sdk/builder.rs src/sdk/api.rs src/sdk/graph.rs src/sdk/search/mod.rs | Measure-Object` → 38 · `(Get-ChildItem src/sdk -Recurse -Filter *.rs).Count` → 54 · mismo regex sobre los 54 → 169 únicos.
- **Resultado:** sin cambio en los números de la fila (los ficheros fuente no se tocaron); la premisa "el gate escanea 4 de 54 (38 de 176 `pub fn`)" queda **confirmada** y el fix hace que escanee 54 de 54 (169 únicos) más las 45 tools extendidas de MCP.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — no aplica: no procesa input de usuario ni toca auth/datos/FFI/red. El único cambio de CI usa `PR_BRANCH` ya interpolado por `gh`/git con el selector existente; no se agrega interpolación de `${{ }}` en `run:` (el retry usa solo variables del shell).
- [ ] **PERFORMANCE** — no aplica: no toca hot paths del motor; el scan de docs corre offline en segundos y el retry agrega ≤20 s solo cuando no hay PR.

## Steps

### Step 1: AUD-05 — borrar la rama `never-published` y su fixture/checks
- **Archivos:** `scripts/docs/check-npm-versions.mjs`
- **Acción:** borrar la rama `else if (p.policy === "never-published" ...)`, el fixture `nodePack`, los 3 checks del self-test que la ejercitan (y adaptar "one bad package" a 2 paquetes workspace), el plumbing `notes` que solo ella llenaba y los campos `policy` que quedan inertes; actualizar el comentario de exit codes.
- **Verify:** `node scripts/docs/check-npm-versions.mjs --self-test` → 8/8, exit 0 · `node scripts/docs/check-npm-versions.mjs` → exit 0 · `rg -n 'never-published|neverPublished' scripts/docs/check-npm-versions.mjs` → 0 hits (exit 1)
- **Estado:** ✅ COMPLETED

### Step 2: AUD-07 — SDK real (54 ficheros) con baseline declarada
- **Archivos:** `scripts/validate-docs-coverage.ps1`
- **Acción:** `$sdkAll` desde `Get-ChildItem "$root\src\sdk" -Recurse -Filter *.rs`; baseline explícita de los 47 nombres medidos como undocumented (más los 12 `debug_*` ya excluidos) con cabecera que cita comando, fecha y regla "solo se acorta"; actualizar el header del script.
- **Verify:** `pwsh scripts/validate-docs-coverage.ps1` → `src/sdk/** (públicos)` 156 ok, `debug_*` 13 ok; exit code sin cambios vs HEAD (1 por 7 gaps pre-existentes fuera de zona) · `rg -c 'Get-ChildItem.*src\.sdk' scripts/validate-docs-coverage.ps1` → 1
- **Estado:** ✅ COMPLETED

### Step 3: AUD-07 — tools extendidas de MCP desde `tools.extend()`
- **Archivos:** `scripts/validate-docs-coverage.ps1`
- **Acción:** derivar los módulos de `tools.extend(crate::<mod>::*_tool_definitions())` en `tools.rs` y sumar los `"name": "X"` de `vantadb-mcp/src/<mod>.rs` al set que se compara contra `MCP.md`; módulo sin fichero → rojo.
- **Verify:** `pwsh scripts/validate-docs-coverage.ps1` → `vantadb-mcp (tools: static + extended)` 103 ok (58 estáticas + 45 extendidas, 0 solape) · `rg -c 'tools\.extend' scripts/validate-docs-coverage.ps1` → 2 (comentario + regex)
- **Estado:** ✅ COMPLETED

### Step 4: AUD-13 — retry + warning en el sync de release.yml
- **Archivos:** `.github/workflows/release.yml`
- **Acción:** 3 intentos de `gh pr list` con 10 s entre ellos; si sigue vacío, `::warning::` con causa probable y `exit 0` (nunca skip mudo, nunca fail-closed).
- **Verify:** `actionlint .github/workflows/release.yml` → exit 0 · `rg -c '::warning::' .github/workflows/release.yml` → 1 · `rg -c 'for attempt in 1 2 3' .github/workflows/release.yml` → 1
- **Estado:** ✅ COMPLETED

## Dependencias
- Wave 4 del plan (2026-12-17-backlog-codigo-workspace-6): sin prerequisito declarado; zona exclusiva sin solape con otras tareas de la wave.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente distinto de esta sesión de implementación; tier Fast: paths CI/scripts/docs/dev) — snapshot `4287B7F1` / `465372F9` / `957AA745` (release.yml / validate-docs-coverage.ps1 / check-npm-versions.mjs).
- **Premisa (H-07):** CONFIRMADA — re-ejecutada por el revisor: 38 (4 ficheros) / 54 `.rs` / 169 únicos (156+13) / 58 estáticas; `--self-test` en HEAD = 11/11 (el "12/12" inicial de la Medición era la única cifra que no cerraba; corregida a 11/11 → 8/8).
- **Enfoque:** ✅ baseline explícita 47/47 exacta (cero entradas muertas) + MCP derivado de `tools.extend()` (9 extends → 8 módulos → 45 nombres, 0 solape) + retry 3×10 s con `::warning::` y exit 0. Alternativas evaluadas: baseline por conteo (habría dejado pasar regresiones compensadas), lista fija de módulos, fail-closed del release (rompería runs válidos) y `outputs.prs_created` del action (techo declarado; requiere investigar el JSON antes de cambiar).
- **Cómo se probó:** re-ejecutado por el revisor: `validate-docs-coverage` exit 1 con los MISMOS 7 gaps que HEAD (HEAD corrido de verdad, no inferido); sdk 156 + debug 13 + mcp 103 verdes; self-test 8/8; gate 0.10.0 exit 0; `actionlint` exit 0; `rg never-published` sin hits.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos
  - [x] No declarar done sin verificar
  - [x] No reintentar en bucle sin diagnóstico
  - [x] Verificar cobertura SDP
- **Veredicto:** ✅ APPROVE (0 Critical/High/Required; 3 Optional, 3 Nit). Optional 1 (fail-open si `src/sdk` desaparece) y Optional 2 (cardinalidad de `tools.extend`) aplicados post-review; Optional 3 (outputs del action) queda como techo declarado. Nit 1 (`// ---- policy` → `targets`), Nit 2 y Nit 3 (tabla DoD) corregidos.

## Notas
- La premisa del plan se sostiene: AUD-03 refutada, AUD-05 principal refutada (solo la rama muerta viva), AUD-07 y AUD-13 vivas (re-medido en este task file).
- `ponytail:` el regex del SDK queda en `^\s{4}pub` (169 únicos): con `^\s*pub` serían 213 y 98 gaps. Ampliar indentación = siguiente tarea con su baseline.
- `ponytail:` el match de baseline es por nombre: un homónimo nuevo en otro módulo hereda la exclusión.
- **Desvío declarado (no es de este diff):** `pwsh scripts/validate-docs-coverage.ps1` ya salía exit 1 en HEAD (verificado corriendo la versión de HEAD): `src/config.rs` 4 gaps en CONFIGURATION.md, `src/error.rs` 1 (`AdmissionRejected`) en EMBEDDED_SDK.md y 2/10 de drift del skills mirror (`.opencode` es repo aparte). Son fuera de la zona exclusiva → no se tocaron.
- **NOTICED BUT NOT TOUCHING:** los 7 gaps pre-existentes de arriba (docs de config/error + mirror de skills) merecen su propia fila FIND si el orquestador quiere cerrarlos.
- **SDP (Paso 0b):** campaign_discover_skills_v2 phase=BUILD, keywords `docs coverage`, `release workflow`, `npm versions` → 8 skills: campaign-executor, progreso, ci-cd-and-automation (pinned), git-workflow-and-versioning (pinned), doubt-driven-development, incremental-implementation, test-driven-development, context-engineering.
- **Post-review:** Optional 1 y 2 del revisor aplicados (guard fail-closed si `src/sdk` no tiene `.rs`; guard de cardinalidad `tools.extend()` reconocidos vs totales); Nit 1 aplicado (`// ---- targets`). La simulación bash del retry no fue posible (WSL no arranca en esta máquina: `HCS_E_CONNECTION_TIMEOUT`) → validado por `actionlint` (exit 0) y por lectura del revisor.
