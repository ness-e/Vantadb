---
title: "FIND-174: docs del gate docs-gates.yml al día (jobs reales y required del ruleset)"
kind: task
status: completed
---

# FIND-174: docs del gate `docs-gates.yml` al día (jobs reales y required del ruleset)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 1, wave 0)
- **Fuente:** Backlog `FIND-174` (re-review DEF-03) · plan Task 1
- **Esfuerzo:** 🟢 1d · **Prioridad:** 🟢 Baja · **Tipo:** Docs (2 runbooks)
- **Turns estimados:** 8
- **Medición:** `gh api repos/ness-e/Vantadb/rulesets/23692587 --jq '[.rules[]|select(.type=="required_status_checks")|.parameters.required_status_checks[].context]|length'` → `15` (develop) · `gh api repos/ness-e/Vantadb/rulesets/16844590 --jq '…'` → `19` (main) · `rg -n '^  [a-z][a-z0-9-]*:$' .github/workflows/docs-gates.yml` → 18 claves de job
- **Creado:** 2026-12-17
- **last-synced:** 2026-12-17
- **Estado (task status):** ⏳ IN PROGRESS
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** steps de abajo

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `docs/index.md` + `llms.txt` (índices generados), `docs/dev/master-index.md`, `docs/dev/workflow/gate-docs-links.md` y `gate-docs-secrets.md` (campo `related:`), `FIND-399` (sweep de nombres viejos de workflow), plan file del lote |
| Callees | `.github/workflows/docs-gates.yml` (fuente de los jobs), ruleset de GitHub `main` 16844590 / `develop` 23692587 (fuente de los required — **no vive en el repo**), `scripts/docs/*.mjs` (check-docs, check-links, gen-index) |
| Implicaciones | Solo prosa: ningún contrato de código cambia. La única cifra consumida mecánicamente es `**N active workflow files**` (`CI_POLICY.md:17`), que lee el inventory gate del job `actionlint` de `docs-gates.yml` → se corrige a la medida. El ruleset no se toca (acción del owner). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/workflow/gate-docs-21.md` (45 L) · `docs/dev/operations/CI_POLICY.md` (1278 L) · `.github/workflows/docs-gates.yml` (981 L).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `gate-docs-21.md` describe `.github/workflows/docs-gates.yml` y los scripts `scripts/docs/*.mjs`; `CI_POLICY.md:18` enlaza `docs/dev/workflow/README.md` y `TRIGGERS.md`; `CI_POLICY.md:1165` cita los ruleset IDs 16844590/23692587.
- **Archivos que referencian a los editados (referencias entrantes):** `docs/index.md` y `llms.txt` (generados desde el frontmatter), `docs/dev/master-index.md:278`, `docs/dev/workflow/gate-docs-links.md:7`, `gate-docs-secrets.md:7` (campo `related:`), `docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md:46,57,64`, `CHANGELOG.md:2599`, `docs/dev/Backlog.md:172` (FIND-174), `docs/dev/Backlog.md:196` (FIND-399). No se renombra ningún archivo: ningún link entrante se rompe.
- **Veredicto impacto:** bajo. Sin cambios de código, sin renombres, sin borrado de secciones. Riesgo único: re-drift de los números → mitigado citando el comando de medición.

## Contrato

"`gate-docs-21.md` y `CI_POLICY.md` §3 describen el workflow real (`docs-gates.yml`) con sus jobs tal como están hoy y los required checks reales por nombre; ningún conteo de required queda congelado como cifra (se cita el comando `gh api` que los lee). Verificado con `node scripts/docs/check-docs.mjs`, `node scripts/docs/check-links.mjs`, `node scripts/docs/gen-index.mjs --check` y markdownlint en verde. El ruleset NO se toca: la propuesta queda declarada en este task file."

## Spec (SDD)

No es feature-add (0 símbolos públicos nuevos, solo prosa). Decisiones resueltas por evidencia:

| # | Decisión | Opciones (+tradeoff) | Default | Resuelto |
|---|----------|----------------------|---------|----------|
| 1 | Cómo listar los jobs del workflow | contar "N jobs" (envejece: hoy 18, la fila decía 5) / tabla job → check-run (estable, útil) | tabla | ✅ tabla; el conteo se mide con `rg -n '^  [a-z][a-z0-9-]*:$' .github/workflows/docs-gates.yml`, no se escribe |
| 2 | Cómo declarar los required | totales (main 19 / develop 15 — envejecen) / nombres + comando `gh api` | nombres + comando | ✅ nombres por rama + comando; los totales medidos quedan solo en este task file |
| 3 | Título del runbook | conservar `gate-docs.yml` (workflow inexistente) / `docs-gates.yml` | `docs-gates.yml` | ✅ frontmatter + H1; el nombre de fichero `gate-docs-21.md` NO se toca (rename = FIND-399) |
| 4 | Ruleset | tocarlo desde el agente (prohibido) / proponerlo en el task file | proponer | ✅ solo propuesta (§ Ruleset) |
| 5 | `CI_POLICY.md:17` (21 vs 20 real) | dejarlo (inventory gate rojo) / corregir a lo medido | corregir | ✅ `20`; es la única cifra que el gate consume mecánicamente |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** el ruleset de GitHub no se modifica desde un agente (solo el owner vía API/UI); no inventar jobs que no existen (`gate-docs.yml` no existe); no fijar conteos de contexts ni de jobs sin comando que los mida.
- **Comandos de verificación:** `node scripts/docs/check-docs.mjs` → 0 violaciones · `node scripts/docs/check-links.mjs` → 0 links rotos · `node scripts/docs/gen-index.mjs --check` → current · `npx markdownlint-cli2 --config .github/markdownlint-cli2.yaml "docs/**/*.md"` → 0 errores · `gh api repos/ness-e/Vantadb/rulesets/<ID> --jq '[.rules[]|select(.type=="required_status_checks")|.parameters.required_status_checks[].context]'` → lista viva.
- **Deuda pendiente:** el comentario de `.github/workflows/docs-gates.yml:55-58` dice "6 de los 18 de `main`" y hoy son 7 de 19 (1 context agregado al ruleset desde que se escribió) — fuera de zona; se declara como colateral (Gate C) para plegar en FIND-399 o fila nueva.

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda. Se corrige drift documental (deuda pre-existente pagada) sin introducir deuda nueva.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de arriba + los 4 gates de docs en verde |
| **Commit** | Commit atómico docs-only, conventional `docs(FIND-174):`, verificación por contenido (`git-commit-isolated.ps1`) |
| **Release** | N/A — cambio documental sin efecto en artefactos publicados |

## Herramientas necesarias
- Terminal (rg, node, gh solo-lectura, pwsh, git) · markdownlint-cli2

**Skills cargadas (SDP):** `SDP: campaign-executor, progreso, ci-cd-and-automation (pinned), git-workflow-and-versioning (pinned), writing-guidelines, writing-plans, incremental-implementation, test-driven-development` → cargadas: `ci-cd-and-automation`, `git-workflow-and-versioning`, `writing-guidelines`, `writing-plans`; code-only (`incremental-implementation`, `test-driven-development`) no aplican a un diff docs-only; `documentation-skill` cargada además por MUST de AGENTS.md Regla 3 para todo `.md` bajo `docs/`.

## Investigation Notes

- **`docs-gates.yml` tiene 18 jobs** (medido por claves a 2 espacios; nombres de check-run abajo). `gate-docs-21.md:17` decía "5 jobs independientes" y citaba `lint-markdown` (eliminado: subsumido por `docs-lint-regression` con baseline 0, `docs-gates.yml:260-261`).
- **El workflow real es `docs-gates.yml`.** No existe `gate-docs.yml`: `gate-docs-21.md` es un runbook con nombre histórico (el padrón de `release-npm-61.yml` → `release-npm.yml` que barre FIND-399). `CI_POLICY.md:1049` ya lo aclara.
- **Triggers reales** (`docs-gates.yml:18-71`): `push` a main/develop **sin `paths:`** (FIND-816, 2026-11-27), `pull_request` a main/develop **sin `paths:`** (FIND-765), `schedule` semanal (lun 07:23 UTC) y `workflow_dispatch`. Los 21 patrones de scope viven en el `env.PATTERNS` del job `docs-scope` (`:158`) y deciden si corren los 3 jobs caros (`doc-examples`, `doctests`, `rustdoc`) con `if:` fail-closed.
- **Ruleset medido hoy** (solo lectura, `gh api`): `develop` 23692587 → 15 contexts, de este workflow 4: `Internal links resolve`, `Frontmatter schema, kind agreement, orphans`, `Generated indexes are current`, `Generate API reference (rustdoc)`. `main` 16844590 → 19 contexts, de este workflow 7: los 4 anteriores + `Check npm package versions match workspace`, `Check API Docs Version`, `actionlint (workflows lint + inventory gate)`. `CI_POLICY.md:1054` decía "sus tres jobs son required en develop" (son 4) y `:1055` "El filtro de push se conserva (21 patrones)" (FIND-816 lo quitó).
- **`docs-gates.yml:55-58`** documenta "4 de los 15 contexts required de develop" (correcto) y "6 de los 18 de main" (hoy 7 de 19: el ruleset cambió después). Colateral fuera de zona, no se toca.
- **Inventory gate** (`docs-gates.yml:976-981`): `expected=$(grep -oP '\*\*\K[0-9]+(?= active workflow files)' CI_POLICY.md)` contra `find .github/workflows -maxdepth 1 -name '*.yml' | wc -l`. Hoy: 20 archivos reales vs **21** declarado → el gate está rojo en develop por el commit JS-01E (`5c4261cf7`, consolidó `release-npm*.yml`). Se corrige a 20 en este carril.
- **Solape con FIND-399 (triage):** FIND-399 posee el sweep de nombres viejos de workflow en 24 docs (incluye renombrar el fichero `gate-docs-21.md` y `docs-gates.yml` en `CI_POLICY.md:494`). Este carril hace la parte de verdad de contenido de 2 de esos ficheros (jobs reales + required) pero **no** renombra ficheros ni barre el resto: FIND-399 sigue abierta y su alcance se reduce, no se duplica. La parte de ruleset es exclusiva de FIND-174 (FIND-399 no la cubre).
- **Confirmado que no existe `gate-docs.yml`:** `Test-Path .github/workflows/gate-docs.yml` → `False`.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- **SECURITY:** N/A — solo prosa documental; no toca trust boundaries, auth, dependencias ni FFI.
- **PERFORMANCE:** N/A — no toca hot paths del motor.

## Steps

### Step 1: Task file (DISCOVERY)
- **Archivos:** `docs/dev/tasks/FIND-174.md`
- **Acción:** definir contrato, blast radius, Regla 0 y propuesta de ruleset.
- **Verify:** el fichero existe con `Impacto mapeado` poblado.
- **Estado:** ✅ COMPLETED

### Step 2: `gate-docs-21.md` — jobs reales
- **Archivos:** `docs/dev/workflow/gate-docs-21.md`
- **Acción:** título/H1 `gate-docs.yml` → `docs-gates.yml`; reemplazar "5 jobs" por la tabla de los 18 jobs (job → check-run → qué hace); corregir triggers (sin `paths:` en push ni PR); declarar required + comando.
- **Verify:** `rg -n 'lint-markdown|gate-docs\.yml' docs/dev/workflow/gate-docs-21.md` → solo las menciones históricas explícitas ("no existe `gate-docs.yml`", "`lint-markdown` (eliminado)"), ninguna como job activo.
- **Estado:** ✅ COMPLETED

### Step 3: `CI_POLICY.md` — §3 y el inventario
- **Archivos:** `docs/dev/operations/CI_POLICY.md`
- **Acción:** §3: jobs reales, required por nombre, push sin filtro (FIND-816); `:17` 21 → 20 (medido).
- **Verify:** `node scripts/docs/check-docs.mjs` → exit 0 · inventory gate `20 (CI_POLICY.md: 20)`.
- **Estado:** ✅ COMPLETED

### Step 4: Índices + verify + commit
- **Archivos:** `docs/index.md`, `llms.txt` (regenerados en worktree temporal de HEAD + mis 3 docs), commit de los 5 paths.
- **Acción:** `gen-index.mjs --check` → `--write` si difiere; verify de los 4 gates; commit con `git-commit-isolated.ps1`.
- **Verify:** `gen-index --check` exit 0 en worktree aislado (en el árbol compartido falla por docs de otros carriles) · `dev-tools/verify.ps1` (deny pre-existente rojo) · `verify_changed.ps1` ALL 4 PASS · commit `73bb7e602` releído del HEAD.
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna (wave 0).

## Ruleset (acción del OWNER — no se ejecuta desde el agente)

El ruleset **no es un fichero del repo**: ningún cambio de este carril lo modifica. Estado medido hoy (solo lectura):

| Ruleset | ID | Contexts required | De `docs-gates.yml` |
|---|---|---|---|
| `develop` | 23692587 | 15 | 4 |
| `main` | 16844590 | 19 | 7 |

Comando de lectura (re-medir, no confiar en la tabla):
```bash
gh api repos/ness-e/Vantadb/rulesets/23692587 --jq '[.rules[]|select(.type=="required_status_checks")|.parameters.required_status_checks[].context]'
gh api repos/ness-e/Vantadb/rulesets/16844590 --jq '[.rules[]|select(.type=="required_status_checks")|.parameters.required_status_checks[].context]'
```

Propuesta para el owner (decisión suya, vía API/UI):

1. **Status quo (recomendado si no hay urgencia):** los 11 checks restantes de `docs-gates.yml` corren pero no bloquean merges. Es el estado documentado.
2. **Si quiere que el gate de docs bloquee de verdad:** agregar contexts con `gh api -X PUT` (cuerpo completo del ruleset) o la UI. Precondición por cada context: que el job reporte SIEMPRE (un workflow filtrado por `paths:` deja `Pending` eterno, FIND-765; un job omitido por `if:` reporta `skipped` = Success, FIND-472). Los 11 no required hoy: `Docs Scope (push or PR range)`, `Check Frontmatter`, `Check Product Frontier`, `Packaging versions and documented CLI commands`, `No section has lost its body`, `Markdownlint does not regress`, `Public API surface moves only with documentation`, `Python examples match the real SDK`, `Python docstrings match signatures (pydoclint)`, `No credential in published docs`, `Doc-tests (RUSTDOCFLAGS=-D warnings)`.
3. **Nunca** desde un agente: el ruleset es del owner (patrón FIND-1012: `REQUIRED` de `ci-gate.yml` es espejo manual, el merge gate es el ruleset).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** pendiente de agente distinto. Este carril es un subagente leaf (no puede spawnear al revisor): el spot-check lo ejecuta el orquestador. Tier por paths (`docs/dev/**`) = **Fast** → verify mecánico + veredicto registrado.
- **Premisa (H-07):** confirmada por el implementador con la `Medición` re-ejecutada (15/19/18, sin cambio); el revisor debe re-ejecutarla, no leer este auto-reporte.
- **Enfoque:** corregir contenido contra el workflow real; no congelar conteos; ruleset solo propuesto.
- **Cómo se probó (mecánico, en este carril):** `check-docs` exit 0 · `gen-index --check` exit 0 en worktree aislado de HEAD+mis docs · inventory gate `workflows: 20 (CI_POLICY.md: 20)` · markdownlint: `CI_POLICY.md` 0 issues tras pagar 44 fixes MD049 pre-existentes (0 nuevos) · `verify_changed.ps1` ALL 4 PASS · `verify.ps1`: fmt/check/clippy/audit ok, `deny` FAILED por wildcard pre-existente en `Cargo.toml` (ajeno) · `check-links` falla solo por el link roto pre-existente de `core-engine.md:2567` (ajeno).
- **Checklist anti-hábitos tóxicos:** sin comandos inventados; sin "done" sin verificar; sin supuestos propios presentados como evidencia (cada número trae comando); sin degradar el chequeo en paths de la verdad (el inventory gate se corrige con la cifra medida).
- **Veredicto:** ⏳ pendiente del spot-check del orquestador (fast tier). Este carril NO puede emitir un review P2-01 independiente de sí mismo.

## Notas

- `FIND-174` plegable en `FIND-399` salvo la parte de ruleset (triage del plan); este carril cubre las 2 docs que el plan le asigna en wave 0 y reduce el alcance de FIND-399 sin duplicarlo (no renombra ficheros ni barre los otros 22 docs).
- El ruleset cambia sin aviso y ningún gate del repo lo nota: la doc cita el comando, no el número.
- `docs-gates.yml:55-58` (fuera de zona) dice "6 de los 18 de `main`"; medido hoy: 7 de 19. Colateral declarado (Gate C), no tocado.
- El inventory gate de `docs-gates.yml` estaba rojo con `21` declarado vs 20 ficheros (commit `5c4261cf7` consolidó `release-npm*.yml` sin actualizar `CI_POLICY.md`); `:17` queda en `20` con el comando al lado.
- `docs/index.md` y `llms.txt` se regeneraron en un worktree temporal de HEAD + estos 3 docs: no hornean trabajo ajeno. Ese regen también sanea drift pre-existente (plan 5 archivado, conteo de task files 654→663).
- **Exención de hook declarada:** el commit se hizo con `SKIP=actionlint` porque `actionlint 1.7.12` cuelga (>60 s) en esta máquina sobre `ci-rust.yml` (deadlock del pipe de stdin en Windows, FIND-907), no por un fallo de este diff. CI linta en Linux (`timeout-minutes: 5`).
- `markdownlint-cli2` bloqueaba el commit por 46 errores MD049 **pre-existentes** en `CI_POLICY.md`; se pagaron mecánicamente (`_x_` → `*x*`, 0 issues al cerrar) en vez de declarar otro SKIP.
- Commit `73bb7e602` (5 paths); este task file se actualiza en un commit de seguimiento (historia append-only, sin amend).
