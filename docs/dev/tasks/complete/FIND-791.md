---
title: "FIND-791 - CERT required con deadlock evaluado y Adapter compat declarado schedule-only"
kind: task
status: completed
description: "Linux Snapshot Certification no está en ningún ruleset (15/19 contexts) y cuesta 8m53s-29m42s por PR (job de referencia 22m21s): required sin quitar el filtro = deadlock FIND-765. Adapter compat es schedule-only: en PR publica el nombre literal y skipped, nunca required. Se propone (ruleset = owner), se auto-testea el contador y se declara el adapter."
tags: [vantadb, ci, github-actions, required-checks, ruleset, paths-filter, matrix-name]
---

# FIND-791 - CERT required con deadlock evaluado y Adapter compat declarado schedule-only

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-20-backlog-codigo-workspace-8.md` (Task 5)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-791` · `Plan file task 5`
- **Esfuerzo:** 🟡 1d · **Prioridad:** 🟡 Media · **Tipo:** Mixto (CI workflows + docs)
- **Turns estimados:** 15-30
- **Medición:** `gh api repos/ness-e/Vantadb/rulesets/23692587 --jq '[.rules[]|select(.type=="required_status_checks")|.parameters.required_status_checks[].context] | length'` → `15` (sin `Linux Snapshot Certification`); el mismo comando sobre `16844590` → `19` (tampoco); `on.pull_request.paths` → `18` entradas al descubrir (`19` al cerrar: +1 por la entrada del auto-test, por diseño); `gh run view 47817504292` → CERT 22m21s
- **Creado:** 2026-12-20
- **last-synced:** 2026-12-20
- **Estado:** ✅ COMPLETED (task file; no es el estado C0 de la recitation)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** steps de ejecución en `## Steps`

## Premisa (Paso 0 del plan, re-medida en DISCOVERY)

| Afirmación de la fila | Medición | Resultado |
|---|---|---|
| `Linux Snapshot Certification` no es required | ruleset `develop` `23692587` (por API): 15 contexts — `Format Check`, `Clippy Lints`, `Tests (Linux)`, `Tests (Windows)`, `Tests (macOS)`, `MSRV Check (1.95.0)`, `Experimental Crates Check`, `Security Audit`, `Miri (UB Detection)`, `Dependency Policy Check`, `Internal links resolve`, `Frontmatter schema, kind agreement, orphans`, `Generated indexes are current`, `Generate API reference (rustdoc)`, `Tests Executed (guard)` | ✅ confirmada — el nombre no aparece |
| ídem en `main` | ruleset `16844590`: 19 contexts — **no** es develop+6: respecto de develop **quita** `Miri (UB Detection)` y `Tests Executed (guard)` y **agrega** `OSV-Scanner`, `Unused Deps (cargo-machete)`, `Check npm package versions match workspace`, `Check API Docs Version`, `actionlint (workflows lint + inventory gate)`, `Cross-language conformance (Py/Node/WASM)` (15 − 2 + 6 = 19) | ✅ confirmada — tampoco está CERT |
| El coste de un PR por CERT | `gh run list --workflow=snapshot-certification.yml --event=pull_request --limit 8` → 7 runs exitosos (2026-12-02..07) con wall clock 535–2004 s; 4 jobs muestreados: 533 s / 552 s / 1341 s / 1782 s; `gh run view 47817504292` → job `12:11:32Z → 12:33:53Z` | **varía**: job 8m53s–29m42s; referencia **22m21s** |
| `Adapter compat` en PR publica el nombre literal y `skipped` | `gh api commits/43e41f055/check-runs`: `{"name":"Adapter compat (${{ matrix.adapter }}/${{ matrix.framework_version }})","conclusion":"skipped"}` | ✅ confirmada en vivo |
| `paths:` de PR = 18 entradas (al descubrir) | parseo del bloque `pull_request` | ✅ 18 → **19** al cerrar (una entrada nueva: el script del auto-test) — ver §Verificación |
| El contador viejo contaba `::` sobre texto renderizado → 0 de 42 | comentario de cabecera `:152` (`FIND-785`) | ✅ documentado en el fichero |

Estado de los dos rulesets hoy (2026-12-20, por API): `develop` `23692587` = `deletion`, `non_fast_forward`, `required_status_checks` (15, `strict: true`), **sin** regla `pull_request`; `main` `16844590` = lo mismo + regla `pull_request` (19, `strict: true`). Repo público (`private: false`).

## Propuesta (a) — CERT required: evaluación de deadlock + coste

> **El ruleset NO se toca desde el agente.** Esto es la propuesta documentada para que el owner la
> aplique (o no) por API. Regla del repo: `required checks: los decide el ruleset de GitHub, no el
> repo` (`CI_POLICY.md:1065-1071`, patrón `FIND-1012`).

### El deadlock, en una línea

GitHub evalúa los required checks contra **runs que ya existen**: si el workflow no dispara, no
hay check-run y el context queda `Expected`/`Pending` **para siempre** → el PR no puede mergear
salvo bypass del admin. Es exactamente `FIND-765` (workflow con `paths:` que no dispara), medido
allí con `docs-gates.yml`, y es la razón por la que `ci-fleet.yml:28-33` documenta PRs `#242`/`#257`
bloqueados "para siempre" con bypass de admin como única salida.

Con `CERT` required **y** el `paths:` actual de 19 entradas (`snapshot-certification.yml:51-70`),
todo PR que no toque ninguna de esas 19 rutas (docs-only, `integrations/**`, `benches/**`,
`vantadb-python/**`, `web/**`…) queda en deadlock. La fila es la misma clase `FIND-714/715/787`.

Un matiz más, medido: `strict_required_status_checks_policy: true` en ambos rulesets → cada vez
que la base avanza, el PR debe actualizarse y **CERT vuelve a correr completo**. El coste no es
"una corrida por PR" sino "una corrida por PR (8m53s–29m42s) × cada actualización contra la base".

### Opciones

| # | Forma | Deadlock | Coste por PR | Cambio necesario |
|---|---|---|---|---|
| A | required + **quitar `paths` de `pull_request`** (queda en `push`) | **no**: el workflow dispara en todo PR | **el coste medido completo** (8m53s–29m42s de job; ~22 min típico), incluso docs-only | quitar el bloque `paths:` de PR (19 entradas) |
| B | required + **guard interno** (patrón `FIND-770`): job `cert-scope` sin filtro que decide, y la fase pesada `needs: cert-scope` / `if:` → cuando no aplica el job queda `skipped` = **Success** para el required (doc de GitHub, ver `FIND-765:70-78`) | **no**: el check se reporta siempre | **~segundos** fuera de scope · coste completo dentro | job nuevo + gate (implementación aparte) |
| C | no required (statu quo) | n/a | 0 | ninguno |

**Recomendación:** B si el owner quiere CERT required (conserva el coste solo donde hay cambios que certificar); A si prefiere la forma mínima y acepta el coste completo por PR. C es defendible solo por escrito: la lane corrió y falló en `43e41f055` sin bloquear nada (`FIND-787:51-54`). **Ninguna de las tres toca el ruleset desde este carril.**

## Declaración (c) — `Adapter compat` nunca será required mientras sea schedule-only

`compat-matrix` (`ci-fleet.yml:322-509`, `if:` en `:335`) está gateado a
`schedule || workflow_dispatch`. En un PR el job no arranca y GitHub publica su check con el nombre
**literal sin expandir** (`Adapter compat (${{ matrix.adapter }}/${{ matrix.framework_version }})`,
`skipped`, medido en `43e41f055`): un nombre de matrix sólo se expande para jobs que arrancan, así
que los contexts por combinación existen únicamente en runs de schedule/dispatch.

Y "required" no arregla nada en ninguna de las dos formas: requerir el nombre **literal** se
satisface con el job **skipped** (un required check acepta `skipped` → verde vacío, clase
`FIND-787`); requerir un nombre **expandido** queda `Pending` para siempre en PR (clase
`FIND-765`). Queda declarado en el workflow (comentario) y acá. Si algún día debe ser required, la
salida es un job agregador con nombre literal (sin matrix) que `needs:` el matrix y decida
explícitamente cuándo el skip es legítimo.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | rulesets `23692587`/`16844590` (matchean check-runs por **nombre**), `dev-tools/check-cert-lane-paths.mjs` (audita los bloques `paths:` del lane), gate `actionlint` del pre-push, gate de inventario de `docs-gates.yml` (cuenta **ficheros** de workflow contra el número declarado en `CI_POLICY.md:17`), `docs/dev/operations/CI_POLICY.md` §2a (documenta el lane) |
| Callees | `actions/checkout`, `rust-setup`, `node`, `bash`, `cargo nextest` dentro de los `run:` existentes |
| Implicaciones | Sin cambio de contrato público. Sin Rust. Los bloques `paths:` suman 1 entrada cada uno (superset: sólo cuesta un run más cuando se edita el script nuevo). El `run:` de las fases queda byte-idéntico (ceiling de actionlint, `:175-181`). El step nuevo corre en segundos antes de `rust-setup`. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.github/workflows/snapshot-certification.yml` (358 líneas entregadas) · `.github/workflows/ci-fleet.yml` (602) · `docs/dev/workflow/RULES.md` (359) · `dev-tools/check-cert-lane-paths.mjs` (417) · `.opencode/rules/release-ci.md` · `.opencode/references/definition-of-done.md` · `.opencode/references/clean-code-clean-architecture.md` (Apéndice V) · `.opencode/ops/ruleset-23692587.now.json`
- **Referenciados hacia dentro (imports/includes/dependencias):** el workflow usa `./.github/actions/rust-setup` y acciones pinneadas por SHA; mi script nuevo usa sólo `node:fs`/`node:path`/`node:child_process`/`node:url` (stdlib) y el workflow lo invoca tras el checkout.
- **Archivos que referencian a los editados (referencias entrantes):** los rulesets por string de check name · `docs/dev/operations/CI_POLICY.md` §2a/§3/§12 cita el lane y los rulesets · `docs/dev/workflow/TRIGGERS.md` (matriz de triggers) · `.opencode/ops/ruleset-23692587.*.json` (backups) · el pre-push corre `actionlint` si cambian workflows.
- **Veredicto impacto:** **bajo-medio**. Aditivo: 1 script nuevo, 1 step nuevo (pequeño), 2 entradas de `paths:`, comentarios y 1 regla de docs. Lo que puede romper: (i) el auto-test si el contador regresa (es lo que se quiere), (ii) nada de los 15/19 contexts existentes (no se renombra ningún job).

## Contrato

"`node dev-tools/check-cert-counter.mjs` sale 0 sobre el lane real y **sale 1 si el contador deja pasar una fase con `listed>0` y `executed=0`** (mutaciones in-memory con control no-op probadas por el propio script); `actionlint` sale 0 en los dos workflows; `node dev-tools/check-cert-lane-paths.mjs` sale 0; `Adapter compat` lleva declarado en `ci-fleet.yml` por qué nunca será required; la propuesta CERT (deadlock + coste medido 8m53s–29m42s, referencia 22m21s) y el estado de los dos rulesets quedan escritos; el ruleset no se toca; `pwsh scripts/validate-docs-coverage.ps1` no agrega ningún gap nuevo (su rojo es pre-existente y ajeno al diff: ver §Verificación)."

## Spec (SDD)

Phase 1b: **no aplica** = no hay feature-add. El cambio agrega tooling interno de verificación
(`dev-tools/check-cert-counter.mjs`, sin exports ni CLI público), comentarios de workflow, una
regla de docs y una propuesta documentada. No agrega `pub fn`, tool MCP, endpoint HTTP/CLI ni
método de binding; ningún consumidor externo gana superficie nueva. Evidencia: el script no se
exporta (todo module-local) y el workflow sólo gana un step.

## Invariantes de dominio (handoff - MUST)

- **Invariantes a preservar:** (1) el `run:` de las 7 fases + el step 08 queda **byte-idéntico** (cliff de actionlint, `:175-181`, `FIND-785/919`) — el auto-test NO se agrega dentro de ese bloque; (2) los bloques `paths:` de `push` y `pull_request` siguen simétricos y contienen lo que las fases corren (`check-cert-lane-paths.mjs` lo deriva); (3) ningún `name:` de job existente cambia (los rulesets matchean por string); (4) el ruleset no se modifica desde el agente.
- **Comandos de verificación:** `actionlint .github/workflows/snapshot-certification.yml .github/workflows/ci-fleet.yml` · `node dev-tools/check-cert-lane-paths.mjs` · `node dev-tools/check-cert-counter.mjs` · `pwsh scripts/validate-docs-coverage.ps1` · `gh api repos/ness-e/Vantadb/rulesets/{23692587,16844590} --jq ...`
- **Deuda pendiente:** ninguna. El techo de `bash` está declarado como ceiling (sin bash sale 2, nunca verde falso) y la propuesta B (guard interno) espera decisión del owner + tarea aparte.

## Deuda técnica (Regla 6 - MUST)

**Saldo neto de deuda por PR:** Sin deuda nueva. Se agrega un gate que antes no existía (el contador no tenía auto-test) y no se introduce ningún atajo; el techo de `bash` del self-test está declarado como ceiling (no es deuda: sale 2, nunca verde falso).

## Definition of Done (contrato multi-nivel - P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de arriba ✅ (script con fixtures de ambas direcciones, actionlint 0, lane-paths 0; `validate-docs-coverage` sigue rojo por deuda pre-existente ajena al diff, declarada en §Verificación) |
| **Commit** | Commit atómico convencional, índice privado + verificación por contenido (`git-commit-isolated.ps1`) |
| **Release** | N/A — no es release; no hay Rust, así que fmt/clippy/nextest no aplican (justificado en Notas) |

## Herramientas necesarias
- `actionlint` 1.7.12 (local; CI pinea 1.7.7), `node` 26, `bash` 5.3, `gh` (API viva), `pwsh`
- `codegraph_codegraph_explore` (blast radius) · `codebase-memory-mcp_detect_changes` (impacto)

**Skills cargadas (SDP):** `campaign-executor` (base del tipo CI/CD) · `progreso` (base) · `ci-cd-and-automation` (pinned CI/release + dominio) · `git-workflow-and-versioning` (pinned CI/release; commits con índice privado) · `doubt-driven-development` (base; verificación adversarial del cierre) · `incremental-implementation` (lifecycle BUILD: slices delgados) · `test-driven-development` (lifecycle BUILD: el auto-test es el RED del contador) · `context-engineering` (lifecycle BUILD: contexto del lane).

## Investigation Notes

- **Ruleset main** (`16844590`) tiene regla `pull_request` y 19 contexts; **develop** (`23692587`) no tiene regla `pull_request` y 15 contexts. Ambos `strict: true`. Verificado por API 2026-12-20.
- **`FIND-765`** estableció la distinción que decide: *workflow* saltado por `paths` → `Pending` eterno; *job* saltado por `if:` → reporta **Success**; conclusión `skipped` → tratada como success. Cita textual de GitHub en `FIND-765:70-78`.
- **`FIND-787`** midió que un required `skipped` cerraba el candado sin ejecutar un test, y fijó la restricción: "un required check tiene que reportar en cada run; lo único elegible es que el reporte del caso «no se ejecutó» sea rojo".
- El contador `listed == executed` (`FIND-768`) lee JSON desde `FIND-785`; el caso `listed>0 && executed=0` con `measurement=counted` ya cae en `elif [[ "$executed" -ne "$listed" ]]` → `status=1`. **La lógica está; el auto-test no existía.** Por eso (b) es un check externo que ejecuta el código real extraído del workflow con fixtures, y una mutación que prueba que el check tiene dientes.
- `Adapter compat` publicó `skipped` con el nombre literal en `43e41f055` (`gh api commits/.../check-runs`), y `Linux Snapshot Certification` corrió y **falló** en el mismo SHA sin bloquear nada: la evidencia viva de (a).

## Incógnitas (uphill) vs Pendientes (downhill) - P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | **0** — ruleset, coste, nombre del adapter y contador medidos |
| Pendientes de ejecución (downhill) | ver `## Steps` |
| % completado | 100% (5/5 steps; review approve en 3 rondas) |

## Fases explícitas - SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: no toca trust boundaries, auth, datos de usuario, FFI ni dependencias (se agrega un script node con stdlib). El cambio de CI no expone secretos (`permissions: contents: read` sin cambios).
- [x] **PERFORMANCE** — no aplica hot path del motor. La única cifra de coste (8m53s–29m42s por corrida de CI) es de runner de CI y se documenta, no se optimiza acá.

## Steps

### Step 1: Task file + impacto mapeado
- **Archivos:** `docs/dev/tasks/FIND-791.md`
- **Acción:** DISCOVERY completo: premisa re-medida, propuesta CERT con deadlock y coste, declaración del adapter, blast radius, Regla 0, contrato, invariantes.
- **Verify:** el task file existe con `## Impacto mapeado (Regla 0)` poblado.
- **Estado:** ✅

### Step 2: Auto-test del contador
- **Archivos:** `dev-tools/check-cert-counter.mjs` (nuevo) · `.github/workflows/snapshot-certification.yml` (step nuevo + 2 entradas de `paths:`)
- **Acción:** Extraer del workflow el `case "$listed"`, el bloque de conteo completo `if [[ -f "$report" ]] … fi`, el contador propio del step 08 y la derivación `listed=$(jq …)`; ejecutarlos con bash sobre fixtures (JUnit generado dentro de bash; `listed>0` con `executed=0` → rojo) y sobre mutaciones in-memory con un control no-op. Invocarlo como step antes de `rust-setup`.
- **Verify:** `node dev-tools/check-cert-counter.mjs` → 0 · `node dev-tools/check-cert-lane-paths.mjs` → 0 · `actionlint .github/workflows/snapshot-certification.yml` → 0
- **Estado:** ✅ (counter 22/22 local sin jq (27/27 con jq en CI); lane-paths 7 fases / 2 bloques; actionlint 0)

### Step 3: Declaración del adapter schedule-only
- **Archivos:** `.github/workflows/ci-fleet.yml` (comentario sobre `compat-matrix:`)
- **Acción:** Declarar que `Adapter compat` nunca será required mientras sea schedule/dispatch-only: en PR el job no arranca, el check sale `skipped` con el nombre literal sin expandir, y el nombre expandido sólo existe en schedule/dispatch. Salida futura: job agregador con nombre literal.
- **Verify:** `actionlint .github/workflows/ci-fleet.yml` → 0 · el comentario existe (`rg -n 'NEVER a required check' .github/workflows/ci-fleet.yml`).
- **Estado:** ✅ (actionlint 0)

### Step 4: Regla durable en RULES.md
- **Archivos:** `docs/dev/workflow/RULES.md`
- **Acción:** Regla 15: un required check tiene que reportar siempre en el evento que el ruleset gatea; prohibido required de un workflow path-filtrado (`FIND-765`) o de un nombre de matrix que sólo existe expandido (`Adapter compat`) o de un job schedule-only; CERT como caso concreto con la propuesta y el coste medido.
- **Verify:** `rg -n '### 15' docs/dev/workflow/RULES.md`.
- **Estado:** ✅

### Step 5: Verify + review P2-01 + commit
- **Archivos:** los de la zona
- **Acción:** verify completo (actionlint, lane-paths, counter, docs coverage), review por agente distinto (`vanta-review`), commit local con `git-commit-isolated.ps1`.
- **Verify:** ver §Review y `## Verificación`.
- **Estado:** ✅ (review approve; commit local en el cierre)

## Verificación

| Comprobación | Comando | Resultado |
|---|---|---|
| auto-test del contador | `node dev-tools/check-cert-counter.mjs` | **22/22 local**: 10 fixtures del bloque de conteo, 5 del contador del step 08, 4 mutaciones, control no-op, reachability + su dirección negativa; con jq (CI) se suman 4 fixtures y 1 mutación de la derivación `listed` → 27/27. exit 0 (con el bash de git: el bash de WSL estaba caído al cierre, `HCS_E_CONNECTION_TIMEOUT` → saldría 2, declarado) |
| exploits del review, re-probados | copias mutadas del workflow: wrapper `if false` · wrapper `if [[ "$coverage" == "full" ]]` alrededor del bloque · `-lt 0` en el contador 08 | **exit 1 en las tres** (antes del fix: exit 0 en las dos primeras y en la tercera) |
| dirección negativa end-to-end | copia con `-eq 0` → `-gt 0` | **exit 1**: 7 filas FAIL (15/22 local sin jq) |
| índice generado | `node scripts/docs/gen-index.mjs --check` | en el árbol compartido: **exit 1** (índice commiteado 1284 docs vs 1287 esperados al medir: este task file + task files sin commitear de otros carriles; el número sube con cada uno). En `HEAD` (`07c5caaa1`): exit 0, 1284/1284 (medido en worktree detached). El commit lo regenera vía `git-commit-isolated.ps1` con `VANTA_INDEX_ONLY_TRACKED=1` (corpus = HEAD + lo staged, FIND-921): entra `docs/index.md` con 1285 docs (1284 + este task file) sin hornear otros carriles |
| lane paths (find-797) | `node dev-tools/check-cert-lane-paths.mjs` | `ok 7 phase(s), 2 paths block(s)`, exit 0 |
| lint workflow CERT | `actionlint .github/workflows/snapshot-certification.yml` | exit 0 |
| lint workflow fleet | `actionlint .github/workflows/ci-fleet.yml` | exit 0 |
| rulesets (CERT ausente) | `gh api repos/ness-e/Vantadb/rulesets/23692587` y `16844590` | 15 y 19 contexts; `Linux Snapshot Certification` ausente en ambos; `strict: true` |
| adapter literal | `gh api "repos/ness-e/Vantadb/commits/43e41f055/check-runs?per_page=100&filter=latest"` | `{"name":"Adapter compat (${{ matrix.adapter }}/${{ matrix.framework_version }})","conclusion":"skipped"}` |
| coste CERT por PR | `gh run view 47817504292 --json jobs` | `12:11:32Z → 12:33:53Z` = **22m21s** |
| paths de PR | parseo del bloque entre `pull_request:` y `workflow_dispatch:` | 18 al descubrir → **19** al cerrar (push 19): la entrada nueva es `dev-tools/check-cert-counter.mjs`, por diseño (el lane debe re-correr cuando su gate cambia) |
| prettier del script | `npx --no-install prettier --check dev-tools/check-cert-counter.mjs` | exit 0 |
| markdownlint | `npx -y markdownlint-cli2@0.23.2 --config .github/markdownlint-cli2.yaml <md>` | 0 issues (ambos `.md` están en el `ignore` del config) |
| schema/docs | `node scripts/docs/check-docs.mjs` | mi `FIND-791.md` corregido (description 353 ≤ 400); quedan 2 gating **pre-existentes**: `FIND-1064.md` sin frontmatter y `REVIEW-UNIFICADO-2026-12-18.md` kind mismatch |
| links | `node scripts/docs/check-links.mjs` | 12 links rojos **pre-existentes** en 10 archivos ajenos (ninguno del diff) |
| cobertura docs | `pwsh scripts/validate-docs-coverage.ps1` | exit 1 **pre-existente** (gaps de `src/sdk`, `src/config.rs`, `src/error.rs`, espejo de skills) — ninguna categoría del diff |
| Rust (fmt/clippy/nextest) | n/a | **no aplica**: el diff no toca `.rs` (justificado en Notas) |
| `campaign_verify_cmd` | `node dev-tools/check-cert-counter.mjs` | **exitCode -1** (`spawnSync pwsh ETIMEDOUT`) → verificado por shell (fila 1) |


## Dependencias
- Ninguna: wave 0, zona exclusiva propia.

## Review (GATE - agente distinto, P2-01)

> Ejecutado por `vanta-review` en sesión separada (`ses_d6e181274ffe05bEcVw8f9ZSVI`), report-only: no implementó nada. Tres rondas: changes-required → changes-required → **approve**.

- **Revisor:** `vanta-review` (P2-01, contexto fresco)
- **Premisa (H-07):** **confirmada** — `<Medición: gh api repos/ness-e/Vantadb/rulesets/23692587 → 15 contexts y 16844590 → 19, CERT ausente en ambos, strict=true; gh run view 47817504292 → job 12:11:32Z→12:33:53Z = 22m21s; gh api commits/43e41f055/check-runs → Adapter compat literal skipped>` re-ejecutada por el revisor, no el auto-reporte del implementador.
- **Enfoque:** correcto. La propuesta CERT documenta deadlock y coste sin tocar el ruleset (owner-only); el auto-test ejecuta el código REAL del workflow; la declaración del adapter es la única forma honesta de nombrarlo (literal → verde vacío; expandido → Pending).
- **Cómo se probó:** re-ejecutado por el revisor: wrappers `if false` / `coverage=="full"` sobre el workflow → exit 1 (reachability); mutación no-op → FAIL (control no vacuo); `parseStatuses` saboteado → control FAIL; contador del step 08 → exit 1 al mutar; shim de jq → 27/27; `gen-index --check` en HEAD detached (`07c5caaa1`) → exit 0; `check-cert-lane-paths.mjs` → 0; `actionlint` → 0 en ambos; `prettier --check` → 0.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron (todo número del task file fue medido; los que cambiaron se re-midieron y se corrigieron).
  - [x] No saltarse la clarificación por "ya sé qué quiere" (el ruleset no se tocó: es decisión del owner).
  - [x] No declarar done sin verificar contra los acceptance criteria (contrato en §Verificación).
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (el rojo pre-existente de docs coverage/links se declara, no se esconde).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado (ruleset, coste, nombre del adapter y citas re-medidos).
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico (cada corrección salió de un defecto medido por el review).
  - [x] No dejar huérfanos los pasos: cada step conectado al contrato.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad (no aplica: CI de certificación, no runtime).
  - [x] No gastar presupuesto infinito; paradas explícitas (3 rondas de review, el máximo declarado).
  - [x] Cobertura SDP (v3): las 8 skills cargadas cubren CI/CD + docs + TDD + review; `pinned` (`ci-cd-and-automation`, `git-workflow-and-versioning`) incluidos.
- **Veredicto:** ✅ **approve** (ronda final, 2026-12-20).

## Notas
- El ruleset lo cambia **sólo el owner** por API (`FIND-1012`): este carril documenta, no aplica.
- Ceiling declarado: el auto-test depende de `bash`; sin bash sale 2 (no finge verde), y no ve un bypass del guard sin wrapper condicional (ej. un `return 0` insertado antes) — declarado en el header del script.
- `CI_POLICY.md` §2a podría llevar el coste medido, pero está **fuera** de la zona exclusiva de esta tarea: NOTICED BUT NOT TOUCHING → no se edita.
- El gate corre como primer step (antes de `rust-setup`, segundos) y la lane se auto-dispara cuando cambian los dos ficheros que pueden romperlo (el workflow se lista a sí mismo y el script está en `paths:`) — un workflow aparte duplicaría el trigger.
- `docs/index.md`/`llms.txt` los regenera el propio helper al commitear un task file, con `VANTA_INDEX_ONLY_TRACKED=1` (corpus = HEAD + lo staged): el índice del commit no hornea task files sin commitear de otros carriles (FIND-921).
