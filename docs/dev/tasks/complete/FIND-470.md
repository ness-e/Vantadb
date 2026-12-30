---
title: "FIND-470: required checks vacuamente verdes por el guard de actor de Dependabot"
kind: task
status: completed
description: "ningún job required queda vacuamente verde por un guard de actor; la exención es por scope medido"
---

# FIND-470: required checks vacuamente verdes por el guard de actor de Dependabot

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md` (Task 14, wave 4)
- **Fuente:** plan file Task 14 · Backlog `FIND-470` (origen: auditoría profunda v0.9.0, subagente S1)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Mixto (YAML de CI + dev-tool Node)
- **Turns estimados:** 8-12
- **Medición:**
  - `rg -c "dependabot\[bot\]" .github/workflows -g "*.yml"` + parse YAML → **48 jobs con guard de actor** (medido 2026-12-15; la fila original decía 68/21/18) → **45 al cerrar** (la baja son exactamente los 3 required que este task des-gatea; `ci-rust.yml` 14 → 11). Ojo: `rg -c` cuenta LÍNEAS (46 hoy), no jobs — una línea de `docs-gates.yml` lleva 2 ocurrencias; el número de jobs sale del parse YAML.
  - Cruce ruleset `23692587` (15 contexts) × `if:` de cada job → **3 required con guard de actor** (`MSRV Check (1.95.0)`, `Experimental Crates Check`, `Miri (UB Detection)`) → **0 al cerrar**.
- **Creado:** 2026-12-15T22:16
- **last-synced:** 2026-12-15T22:42
- **Estado (task status):** ⏳ IN PROGRESS
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 1 step (Step 6: commit local)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | El ruleset `23692587` (`develop`, 15 contexts required) juzga los jobs de `ci-rust.yml`; `dev-tools/check-harness-contract.mjs` lo invocan el hook `.opencode/.githooks/pre-commit` (`node ../dev-tools/check-harness-contract.mjs --root ..`) y `dev-tools/readiness.ps1:276`. |
| Callees | Semántica de `if:`/`needs` de GitHub Actions; snapshots de ruleset en `.opencode/ops/ruleset-*.now.json`; builtins de Node (`fs`, `path`). |
| Implicaciones | Sin cambio de API pública ni de producto: cambia qué jobs required corren en PRs de Dependabot y agrega un gate estático al contrato del harness. Riesgo de coste de runner acotado y declarado (§Notas: Miri mediana ~15 min, Tests (Windows) ~31). No toca Rust, no toca tests de producto, no requiere migración. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `dev-tools/check-harness-contract.mjs` (2749 L: cabecera, helpers puros, `CHECKS`, `runSelfTest`, `checkReferencesAntiDrift`, `checkNextestSelect` y el loop `main`); de `.github/workflows/ci-rust.yml` (~2100 L) se leyeron las regiones editables y su contexto: `on:`/`concurrency`/`rust-scope` (`:1-204`), `fmt`/`clippy` (`:274-320`), `msrv` (`:1471-1487`), `experimental-check` (`:1700-1727`), `miri` (`:1904-1934`), más la estructura completa validada con `yaml.safe_load` (todos los jobs y sus `name:`/`if:`/`needs:` extraídos programáticamente).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `ci-rust.yml` → `./.github/actions/rust-setup`, `actions/checkout`, `taiki-e/install-action`; `check-harness-contract.mjs` → solo builtins de Node (`node:fs`, `node:os`, `node:path`, `node:url`, `node:child_process`).
- **Archivos que referencian a los editados (referencias entrantes):** `rg "check-harness-contract"` → `.opencode/.githooks/pre-commit`, `dev-tools/readiness.ps1:276`, `dev-tools/check-staged-frontmatter.mjs:81`, `dev-tools/git-commit-isolated.ps1:741`, `docs/dev/avance/activo/operaciones.md`; `rg "Experimental Crates Check|MSRV Check|Miri \(UB Detection\)"` → ruleset `23692587`, `docs/dev/workflow/ci-gate.md:31`, `docs/dev/operations/CI_POLICY.md:58,64,66` (stale), `docs/feature-matrix.md:50,54`, `docs/dev/avance/activo/ci-cd.md:847,1175-1178,1436,1485,1582,1593`. Ningún job de `ci-rust.yml` depende de los 3 editados (`rg "needs:.*(msrv|experimental-check|miri)"` → 0).
- **Veredicto impacto:** **bajo**. El único efecto de runtime es que 3 jobs required dejan de omitirse en PRs de Dependabot (corren cuando `rust-scope` mide diff Rust, que es todo bump de `Cargo.toml`/`Cargo.lock`); el resto es un gate estático nuevo en un dev-tool.

## Contrato

"`node dev-tools/check-harness-contract.mjs --root .` pasa con la regla nueva `required-actor-guard` (FIND-470), y en `.github/workflows/ci-rust.yml` los 3 required (`MSRV Check (1.95.0)`, `Experimental Crates Check`, `Miri (UB Detection)`) ya no llevan `github.actor` en su `if:` sino el gate de scope medido de `rust-scope`; `python -c "import yaml; yaml.safe_load(...)"` del workflow OK; `node dev-tools/check-harness-contract.mjs --self-test` pasa con fixtures que prueban que la regla puede fallar; `actionlint .github/workflows/ci-rust.yml` sin errores nuevos."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo se saca a los 3 jobs del guard de actor | A) borrar el guard (corren siempre: +coste en PRs no-Rust) / B) gate por `rust-scope` medido, como `clippy:312-314` (corren cuando el diff toca Rust; se omiten en docs-only) | B | ✅ decidido-por-evidencia: `Cargo.lock`/`Cargo.toml` están en `PATTERNS` (`ci-rust.yml:182`) → los PRs de Dependabot de deps siempre dan `rust=true`; un guard borrado malgastaría el job en PRs de actions bumps, que no dan Rust |
| 2 | Coste de Miri required | A) dejar el guard (required vacío) / B) gate por `rust-scope` / C) retirar Miri del ruleset | B | ✅ decidido-por-evidencia: Miri medido **mediana ~15 min** (rango 9-25, n≈20, `gh run view`), timeout 90 = techo; `Tests (Windows)` corre **mediana ~31 min** (24-59, n=18) en todo PR, así que ~15 min por PR de deps no excede el coste ya aceptado. C es cambio de ruleset (owner) — se deja declarado como palanca |
| 3 | Fuente del set de contexts required para la regla estática | A) lista hardcodeada (se pudre) / B) snapshot de la API en `.opencode/ops/ruleset-*.now.json` (dato real, ya versionado local) | B | ✅ decidido-por-evidencia: `ruleset-23692587.now.json` existe con los 15 contexts; sin snapshot la regla declara que no puede juzgar (falla ruidosa, no silencio) |
| 4 | Semántica del `if` nuevo | A) `success() && scope` (si `fmt` falla ⇒ skip, pero reabre `skipped` = required verde) / B) `!cancelled() && scope` (corre aunque `fmt` falle: hasta ~15 min de Miri en un PR ya bloqueado, pero ningún required queda skipped) | B | ✅ decidido-por-evidencia: byte-idéntico a `clippy:312-314`; A reabriría el bug que este task cierra. Coste declarado abajo |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** ningún job cuyo `name:` sea un context required puede omitirse por un guard de actor (`github.actor`/`github.triggering_actor`) — `skipped` cuenta como required SATISFECHO en GitHub. El gate de excepción permitido es scope medido (`rust-scope`), nunca actor. No se reemplaza un job por un stub `echo && exit 0`. `ci-rust.yml` debe seguir siendo YAML válido y pasar `actionlint`.
- **Comandos de verificación:** `node dev-tools/check-harness-contract.mjs --root .` → `ok required-actor-guard (FIND-470)` y 0 violaciones; `node dev-tools/check-harness-contract.mjs --self-test` → todos los fixtures OK; `python -c "import yaml; yaml.safe_load(open('.github/workflows/ci-rust.yml', encoding='utf-8'))"` → sin error; `actionlint .github/workflows/ci-rust.yml` → sin errores nuevos.
- **Deuda pendiente:** el ruleset de `main` (`16844590`, 19 contexts) no tiene snapshot en `.opencode/ops/`, así que `Cross-language conformance` (`ci-fleet.yml:203`, required en main, con guard de actor) queda fuera del alcance de la regla hasta que se agregue ese snapshot (y se arregle esa lane, que no es de esta tarea). `docs/dev/operations/CI_POLICY.md:58,66` está stale (dice `MSRV Check (1.94.1)` y `experimental-check (continue-on-error, non-blocking)`).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-470: ningún required vacío por guard de actor |
| `lastAction` | Steps 1-4 ✅ + review P2-01 ✅ (ronda 3, approve); falta el commit |
| `result` | OK (review aprobado; commit inminente) |
| `nextAction` | Step 6: `& ./dev-tools/git-commit-isolated.ps1 -Message "ci: FIND-470 ..." -Paths ... -ExpectPresent ...` |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-211 (wave 4) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda. El PR **reduce** deuda (3 required dejan de ser vacuamente verdes) y agrega un gate que previene la regresión. No se introduce deuda nueva. La deuda declarada (main sin snapshot, `CI_POLICY.md` stale, `ci-fleet.yml:203`) es pre-existente y queda registrada en §Invariantes.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅: regla estática verde + self-test + YAML parse + actionlint + 0 required con guard de actor en `develop` |
| **Commit** | Commit atómico local con task ID vía `dev-tools/git-commit-isolated.ps1`, conventional (`ci:`), `git diff` acotado a los 2 ficheros de zona + task file |
| **Release** | N/A: cambio de CI/harness, sin publish ni cambio user-visible de producto (justificado: no toca crates publicables) |

## Herramientas necesarias
- Terminal: `python` (PyYAML), `node`, `actionlint`, `rg`
- `codegraph_codegraph_explore` (blast radius)
- MCP: `campaign_discover_skills_v2` (SDP), `campaign_verify_cmd`

**Skills cargadas (SDP):** `campaign-executor` (base del pipeline) · `progreso` (base: registro de cierre) · `ci-cd-and-automation` (pinned CI/release: quality gates, no silenciar checks) · `git-workflow-and-versioning` (pinned CI/release: commit atómico, conventional) · `doubt-driven-development` (base tipo CI/CD: verificación adversarial del cambio) · `incremental-implementation` (lifecycle BUILD: slices delgados) · `test-driven-development` (lifecycle BUILD: RED antes del fix) · `context-engineering` (lifecycle BUILD: jerarquía de contexto).

## Investigation Notes

- **El vacío es real y está medido:** el cruce `yaml.safe_load(ci-rust.yml) × ruleset-23692587.now.json` da exactamente **3** jobs required con `github.actor` en su `if:`: `msrv` (`:1473`), `experimental-check` (`:1702`), `miri` (`:1906`). En `main` se suma `Cross-language conformance` (`ci-fleet.yml:203`) según el digest de Paso 0; sin snapshot de `16844590` no se re-midió acá.
- **Semántica de GitHub (ya verificada en Paso 0 con docs oficiales):** un job omitido por `if:` reporta `skipped`, y GitHub lo cuenta como required check satisfecho. El propio `ci-rust.yml:47-50` lo cita textual: `docs.github.com/en/pull-requests/reference/status-checks`.
- **Reproducción en vivo:** los runs de PR de Dependabot `47817504353` y `47705241743` (`dependabot/cargo/develop/rust-patch-...`) muestran los 3 jobs como `skipped`, mientras los pushes de `develop` los corren. El «no se puede mergear solo» de la fila original es falso: se puede, sin checks.
- **Coste medido (por qué Miri no excede el appetite):** `gh run view <id> --json jobs` → Miri **mediana ~15 min** (rango 9-25, n≈20; timeout 90 es techo, no medición), MSRV **~2 min**, Experimental **~2-3 min**; `Tests (Windows)` **mediana ~31 min** (rango 24-59, n=18) y es required en todo PR. La nota de `FIND-815` («Miri es el job más caro del fichero») es stale frente a la duración medida.
- **Por qué `rust-scope` y no borrar el guard:** los PRs de Dependabot de dependencias tocan `Cargo.toml`/`Cargo.lock`, ambos en `PATTERNS` (`ci-rust.yml:182`) → `rust=true` y los 3 corren justo cuando un bump puede romper MSRV/Miri. Un bump de actions (sin Rust) daría `rust=false` y se omite. Un guard borrado los correría también ahí.
- **`actionlint` disponible:** `C:\Users\Eros\AppData\Local\Microsoft\WinGet\Packages\rhysd.actionlint_...\actionlint.exe`; el plan advierte que puede colgarse (se corre con timeout declarado).
- **`docs/dev/avance/activo/ci-cd.md:1593`** ya había declarado el hallazgo (L-1 de `FIND-815`): mismo diagnóstico, coste del owner. Este task lo cierra con el número medido.
- **No aplica web research:** el comportamiento de GitHub Actions ya está verificado con docs oficiales (Paso 0).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — el Paso 0 ya midió premisa, mecanismo y coste |
| Pendientes de ejecución (downhill) | 1 step (commit local) |
| % completado | 83% (5/6 steps: review P2-01 aprobado en ronda 3) |

## Fases explícitas — SECURITY | PERFORMANCE

- **SECURITY** — no aplica: config de CI y un dev-tool; no toca trust boundaries, input de usuario, auth, datos ni dependencias. Sin `cargo audit` que correr.
- **PERFORMANCE** — no toca hot paths del engine. El "coste" que sí aplica es el de CI (runner-minutes) y se declara medido en §Spec (Miri mediana ~15 min).

## Steps

### Step 1: RED — regla estática `required-actor-guard` en `check-harness-contract.mjs`
- **Archivos:** `dev-tools/check-harness-contract.mjs`
- **Acción:** helpers puros `workflowJobs` (jobs por indentación, une block scalars de `if:`), `requiredContextMatch` (nombre literal o prefijo antes de `${{`), `actorGuardViolations`; `checkRequiredActorGuards` lee los contexts de `.opencode/ops/ruleset-*.now.json`; alta en `CHECKS` y fixtures en `--self-test`. Techo declarado en el comentario.
- **Verify:** `node dev-tools/check-harness-contract.mjs --self-test` → **117/117** ✅ · `node dev-tools/check-harness-contract.mjs --root .` → ❌ RED nombrando exactamente los 3 jobs (esperado antes del fix)
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — `msrv` gateado por `rust-scope`
- **Archivos:** `.github/workflows/ci-rust.yml` (`msrv`, `:1471-1487`)
- **Acción:** quitar `if: github.actor != 'dependabot[bot]'`, agregar `needs: [rust-scope]` y el `if` fail-open de `clippy` (`:312-314`) con comentario que cita el porqué (skipped = success) y FIND-470.
- **Verify:** parseo YAML estricto (sin claves duplicadas) ✅; `needs: ['rust-scope']`, `if` de scope ✅
- **Estado:** ✅ COMPLETED

### Step 3: GREEN — `experimental-check` y `miri` gateados por `rust-scope`
- **Archivos:** `.github/workflows/ci-rust.yml` (`:1700-1727`, `:1904-1934`)
- **Acción:** mismo cambio: `needs: [fmt, rust-scope]` (conserva `fmt`) + `if` de scope medido; comentario con la decisión de coste de Miri (mediana ~15 min, 9-25, vs timeout 90; palanca = retirar del ruleset, owner).
- **Verify:** parseo YAML estricto ✅; `needs: ['fmt','rust-scope']` en ambos, `if` de scope ✅
- **Estado:** ✅ COMPLETED

### Step 4: VERIFY mecánico completo
- **Archivos:** los 2
- **Acción:** correr contrato completo: `node dev-tools/check-harness-contract.mjs --root .`, `--self-test`, parseo YAML, `actionlint .github/workflows/ci-rust.yml`, cruce ruleset × `if:` → 0, `rg -c dependabot` → 45.
- **Verify:** `campaign_verify_cmd "node dev-tools/check-harness-contract.mjs --root ."` → **passed, 15 checks** ✅ (el 1.er intento dio el `-1` mudo conocido; el 2.º pasó) · self-test 117/117 ✅ · YAML estricto ✅ · cruce → **0** ✅ · guards 48→45 ✅ · `actionlint` se colgó >120 s (declarado), mitigado con parseo estricto + simulación
- **Estado:** ✅ COMPLETED

### Step 5: Review P2-01 por agente distinto (`vanta-review`)
- **Archivos:** diff completo
- **Acción:** subagente `vanta-review` con contexto fresco: premisa H-07 re-medida, enfoque, cómo se probó. Registrar veredicto en §Review.
- **Verify:** veredicto ✅/❌ registrado en el task file
- **Estado:** ✅ COMPLETED (veredicto final approve en Ronda 3)

### Step 6: Commit local
- **Archivos:** `.github/workflows/ci-rust.yml`, `dev-tools/check-harness-contract.mjs`, `docs/dev/tasks/FIND-470.md`
- **Acción:** `& ./dev-tools/git-commit-isolated.ps1 -Message "ci: FIND-470 required checks sin guard de actor (scope medido) + regla estática" -Paths ... -ExpectPresent ...` (LOCAL, sin push)
- **Verify:** `git log --oneline -1` con el mensaje y `git show --stat HEAD` acotado
- **Estado:** ⬜ PENDING

## Dependencias
- Ninguna en wave 4. `FIND-940`/`FIND-1037` (mismo guard/fichero) ya cerradas; se parte de `HEAD`.

## Review (GATE — agente distinto, P2-01)

### Ronda 1 (2026-12-15) — `vanta-review`, subagente de contexto fresco
- **Premisa (H-07):** CONFIRMADA y re-medida por el revisor. Cruce ruleset×if → `[]`. Parse YAML de los 20 workflows: 45 jobs con guard (HEAD 48; removidos exactamente `msrv`/`experimental-check`/`miri`; añadidos 0). `gh run view 47817504353` y `47705241743` → los 3 required en `skipped`. El vacío era real en producción.
- **Enfoque:** correcto. `if:` byte-idéntico a `clippy:312-314`, `needs: [fmt, rust-scope]` conserva `fmt`, sin ciclos ni duplicados, sin stubs/`continue-on-error`/`paths`. Supuesto load-bearing verificado: `PATTERNS` incluye `Cargo.toml$`/`Cargo.lock$`.
- **Cómo se probó:** `--root .` 15 checks exit 0 · `--self-test` 117/117 · PyYAML estricto 20/20 workflows · `actionlint` exit 0 (con `-shellcheck=`) · RED real: funciones sobre `git show HEAD:ci-rust.yml` → 3 violaciones, working tree → 0 · parser textual vs PyYAML: 132 jobs, 0 diffs.
- **Veredicto:** ❌ **cambios requeridos** (4 accionables, delta chico).
- **Resolución de findings:**
  | # | Finding | Resolución |
  |---|---------|-----------|
  | F1 🔴 | `name:` con comentario final se escapaba en silencio | ✅ `stripYamlComment` (quote-aware) + fixture `trailing comment on name:` |
  | F2 🔴 | Techo de indentación no declarado: job key a 4 espacios se ignoraba | ✅ `propIndent` derivado del primer hijo + fixture `4-space job keys`; techo de indentación declarado |
  | F3 🔴 | Cifras de coste infladas (`11-16`, `~57`) | ✅ re-medido por el worker (`gh run view`, n=18): Miri mediana **14.8** (rango 0-16.8, n=18; el 0 es un job de 0 min, artefacto de medición; el review midió 9-25 con otra ventana), Tests (Windows) mediana **30.8** (24-59, n=18). Corregido en el comentario del workflow y en los **6** sitios del task file (ronda 2 verificó los 5 restantes) |
  | F4 🟡 | Unquote asimétrico (`'` final comido en 41 jobs) | ✅ solo se quita un par de comillas coincidente + 2 fixtures (`bare condition`, `quoted condition`) |
  | F5 🟡 | `!cancelled()`: `miri`/`experimental` corren aunque `fmt` falle | ✅ declarado como coste en §Spec fila 4 (la alternativa `success()` reabre el skipped=verde) |
  | F6 ⚪ | `name:` que arranca con expresión no se juzga | ✅ agregado al bloque CEILING |
  | F7 ⚪ | Dependencia de `.opencode/` gitignored | No es regresión: patrón pre-existente y el branch es fail-closed declarado |

### Ronda 2 (2026-12-15) — re-review del artefacto final
- **Veredicto:** ❌ cambios requeridos (F3 parcial: 5 sitios stale en el task file; el resto F1/F2/F4/F5/F6 cerrados, 121/121, 132 jobs 0 diffs, RED 3→0, YAML estricto OK, actionlint exit 0).
- **Ronda 3:** delta F3 aplicado (los 5 sitios + la afirmación del Review) → **VEREDICTO FINAL: ✅ approve** (`vanta-review`, misma sesión de contexto fresco). Evidencia: `rg -n "11-16|~57|57 min" docs/dev/tasks/FIND-470.md` → solo la línea que cita el finding; `node dev-tools/check-harness-contract.mjs --root .` → 15 checks exit 0 (H-02/H-07/H-08 siguen verdes tras editar el task file).

## Notas

- `main` (`16844590`): `Cross-language conformance` (`ci-fleet.yml:203`) sigue con guard de actor y required; fuera de zona exclusiva (`ci-rust.yml` · `check-harness-contract.mjs`) y sin snapshot del ruleset en `.opencode/ops/`. Se declara, no se toca.
- `docs/dev/operations/CI_POLICY.md` está stale en `:58` (`MSRV Check (1.94.1)`) y `:66` (`experimental-check … continue-on-error`), y `docs/feature-matrix.md:54` cita Miri 3.9 min. Fuera de scope (no es zona exclusiva y el plan no lo pide): NOTICED BUT NOT TOUCHING.
- La decisión de Miri queda escrita: **se acepta el coste medido** (mediana ~15 min por PR de deps, ≤90 de techo) porque es required desde antes y `Tests (Windows)` (mediana ~31 min) ya corre en todo PR. Si el owner decide que excede el appetite, la palanca es **retirar `Miri (UB Detection)` del ruleset 23692587** (cambio de owner), no re-agregar el guard de actor.
