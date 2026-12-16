---
title: "FIND-405: el ADR Gate filtra por árbol de paquete y bloquea PRs que no tocan la API pública"
kind: task
status: completed
description: "El ADR Gate marcaba API pública si CUALQUIER fichero caía bajo src/, vantadb-python/, vantadb/ts/, vantadb-server/ o vantadb/wasm/ (un script de smoke o un test de binding exigían ADR). Ahora usa la superficie real: check-api-docs.mjs --changed (nombres/tipos alcanzables) + check-api-delta.mjs (breaking de firma desde el golden), fail-closed ante evaluación imposible, con [no-adr] intacto."
---

# FIND-405: el ADR Gate filtra por árbol de paquete y bloquea PRs que no tocan la API pública

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md` (Task 11, wave 2)
- **Fuente:** plan file Task 11 (FIND-405) · Backlog `FIND-405`
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media (P2)
- **Tipo:** CI/CD (workflow YAML + scripts Node)
- **Turns estimados:** 10
- **Medición:** `rg -n "for p in src/" .github/workflows/ci-rust.yml` → `765:` (2026-12-16, pre-fix; la fila del plan citaba `:443`, movido) · simulación del `run:` extraído (13 casos, bash `-eo pipefail` como Actions): bloque viejo `1/13 PASS` → bloque nuevo `13/13 PASS` · `node scripts/docs/check-api-docs.mjs --self-test` → `19/19 assertions passed`
- **Creado:** 2026-12-16T14:39
- **last-synced:** 2026-12-16T15:23
- **Estado:** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución restantes

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Runner de GitHub Actions (job `adr-gate` de `ci-rust.yml`); branch protection por nombre de check `ADR Gate (public API)`; contributors que abren PRs |
| Callees | `scripts/docs/check-api-docs.mjs` (`--changed`, `--json`, `--self-test`), `scripts/docs/check-api-delta.mjs` (`--base`, `--strict`), golden `tests/api/public-api.txt`, `git fetch --depth 1` del base SHA |
| Implicaciones | El job solo puede quedar rojo por ADR ausente cuando la superficie real cambió (o no se pudo evaluar); `[no-adr]` sigue disponible con warning; no cambia la API pública del producto; no toca `src/`; coste de runner: el mismo job corto (fetch depth-1 + 2 scripts Node locales, <10 s) |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.github/workflows/ci-rust.yml` (bloque `adr-gate` 737-799 y vecinos `public-api-golden` 600-735), `scripts/docs/check-api-docs.mjs` (1480 L), `scripts/docs/check-api-delta.mjs` (240 L), `docs/dev/workflow/RUNBOOK.md:46-52`, `docs/dev/reviews/2026-10-20-release-v0.9.0-postmortem.md:178-190,223,294`, `docs/dev/workflow/gate-api-docs.md`, `.opencode/rules/release-ci.md`, `docs/dev/operations/CI_POLICY.md` (busqueda ADR), `.opencode/references/clean-code-clean-architecture.md` Apéndice V, `.opencode/references/definition-of-done.md`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `check-api-docs.mjs` importa `abs`/`ROOT` de `scripts/docs/lib.mjs`; usa `git show`/`cat-file --batch`/`ls-tree` sobre el repo. `check-api-delta.mjs` lee `tests/api/public-api.txt` y `git diff`.
- **Archivos que referencian a los editados (referencias entrantes):** `docs/dev/workflow/RUNBOOK.md:46-52` (`[no-adr]`), `docs/dev/workflow/ci-rust-10.md:27,60`, ADR-0064:175-180, ADR-0067:16,45-46, `docs/dev/Backlog.md:213` (fila FIND-405), `docs/dev/reports/INDEX.md:83`, `docs/dev/tasks/complete/FIND-733.md` (historia del gate). Ninguna referencia depende de la implementación interna del filtro: todas hablan del contrato (API pública ⇒ ADR, opt-out `[no-adr]`), que se conserva.
- **Veredicto impacto:** medio — se cambia el disparador de un gate required. El riesgo real es un filtro demasiado laxo (falso verde) que deje pasar un cambio de API sin ADR; se mitiga con doble señal (nombres + golden) y fail-closed. El riesgo de falso rojo baja respecto del bloque viejo.

## Contrato

"El job `adr-gate` usa la superficie real de API (`check-api-docs.mjs --changed`, más `check-api-delta.mjs` como segunda señal para firmas) en vez del árbol de paquete; la simulación del `run:` extraído demuestra: script no-API → no exige ADR; `pub fn` nuevo → exige; `.pyi` → exige; cambio privado → no exige; base irresoluble → rojo; golden breaking con superficie de nombres intacta → exige; ADR presente → no falla; `[no-adr]` → no falla (warning); superficie vacía (DEGRADED) → rojo; golden ausente → rojo."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo se lee la señal 1 | A: exit code de `--changed` (pierde "superficie cambió + docs movidos": exit 0) / B: `--changed --json` y leer `added`+`removed` | B | ✅ decidido-por-evidencia: el self-test del script prueba que "changed surface WITH a doc diff" da `pass` (exit 0) con superficie cambiada (`check-api-docs.mjs:909-913`); el JSON del reporte trae `added`/`removed` (`:1352-1364`) |
| 2 | Segunda señal para firmas | A: solo `--changed` (compara NOMBRES, ciega a firma) / B: + `check-api-delta --strict` (clasifica el diff del golden) | B | ✅ decidido-por-evidencia: `check-api-docs.mjs:16-20` declara que las firmas son del snapshot/golden, no de este gate; `check-api-delta.mjs:1-30` hace exactamente esa clasificación |
| 3 | Qué pasa si la evaluación falla | A: verde (ignorar status ≠ 0/1) / B: rojo (exit con el status) | B | ✅ decidido-por-evidencia: contrato "base irresoluble → rojo"; el bloque viejo daba `exit=0` con el golden ausente (sim, medido) y, corrido sin `-e`, también con base irresoluble (en Actions `bash -e` aborta: rojo por accidente, no por diseño) |
| 4 | `[no-adr]` | A: retirarlo / B: conservarlo con warning | B | ✅ decidido-por-evidencia: `RUNBOOK.md:46-52` lo documenta como opt-out de revisión humana; el plan lo exige ("debe seguir disponible") |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - El job sigue llamándose `ADR Gate (public API)` y sigue siendo PR-only con el mismo `if:` de dependabot (branch protection referencia el nombre del check).
  - `[no-adr]` en title/body sigue saltando el step de fallo y emitiendo `::warning::` (revisión humana).
  - Un error de evaluación (base irresoluble, golden ausente, superficie vacía) NUNCA se reporta como verde; `[no-adr]` no suprime errores de evaluación.
  - El `adr=` output sigue siendo single-line (`paste -sd' '`) para no romper el parser de `$GITHUB_OUTPUT` (run 35467546726).
- **Comandos de verificación:** simulación del `run:` extraído con parseo YAML estricto (13/13 casos) · `node scripts/docs/check-api-docs.mjs --self-test` (19/19) · `node scripts/docs/check-api-delta.mjs --self-test` (6/6) · `pwsh dev-tools/verify.ps1` (deny/nextest/docs-coverage rojos pre-existentes ajenos, declarados; fmt/check/clippy/audit verdes).
- **Deuda pendiente:** ninguna.

## Recitation

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-405: …` |
| `lastAction` | Steps 1-6 ✅ (edición + simulación 13/13 + verify + review ronda 2 ✅ + commit local) |
| `result` | `OK` ↔ ✅ COMPLETED |
| `nextAction` | ninguno — tarea cerrada |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | FIND-394 (siguiente del plan, wave 3) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (el cambio REDUCE deuda: el gate deja de exigir ADRs falsos y deja de dar falso verde; no introduce ningún `unsafe`, dependency ni hot-path nuevo).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ — simulación 13/13 (bloque nuevo) vs 1/13 (bloque viejo, `bash -eo pipefail`) + YAML estricto OK + `--self-test` 19/19 y 6/6 |
| **Commit** | Commit atómico (1 workflow + 1 task file), conventional commit, verificación mecánica (no auto-reporte) |
| **Release** | N/A — el cambio es del workflow de CI, no de un artefacto de release; no hay changelog de usuario que actualizar (regla: `ci:` no genera release). Justificado en Notas. |

## Herramientas necesarias

- Node 26 (scripts `.mjs` sin dependencias), Git Bash (bash 5.3), git 2.51
- Python 3.14 + PyYAML 6.0.3 con loader estricto (parseo YAML; rechaza claves duplicadas)
- `actionlint` (instalado) — **se cuelga en esta sesión, declarado**
- `pwsh` (verify.ps1)

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `ci-cd-and-automation` (pinned CI/release), `git-workflow-and-versioning` (pinned CI/release), `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `context-engineering` — 8/8 devueltas por `campaign_discover_skills_v2` (phase=BUILD, keywords del contrato).

## Investigation Notes

- `actionlint .github/workflows/ci-rust.yml` no terminó en 120 s (0 líneas de salida) → se movió a background y se descarta como tool de esta sesión; el mismo síntoma está documentado en FIND-940/1037. Sustituto: parseo YAML estricto con PyYAML + loader que rechaza claves duplicadas (el postmortem 0.9.0 documenta dos `if:` duplicados que PyYAML acepta y GitHub rechaza).
- `check-api-docs.mjs` tiene TRES códigos de salida relevantes, no dos: 0 ok · 1 gate failed · 2 usage · **3 DEGRADED** (ref no disponible / superficie vacía). El JSON del reporte `--changed` NO incluye `surfaceChanged` (solo `pass`, `added`, `removed`, `failures`), así que la señal se deriva de `added.length + removed.length > 0` (`:1352-1364`).
- El bloque viejo daba verde con el golden ausente (medido, `exit=0`) y con superficie vacía (`exit=0`); con base irresoluble Aborta (128) solo porque Actions corre `bash -e` — sin `-e` también quedaba verde (medido). Los tres son falsos verdes, no teóricos.
- `check-api-delta.mjs` exit 2 = "no se pudo evaluar" (golden ausente/vacío, base irresoluble, git diff falla) → se trata como rojo.
- No hay test previo del gate en CI ("el único test del gate: ninguno", plan Task 11). La simulación es el harness.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — resueltas: (a) el JSON no trae `surfaceChanged` → derivar de added/removed; (b) `[no-adr]` se conserva; (c) exit 3 DEGRADED tratado como rojo |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: no hay input de usuario nuevo ni trust boundary nuevo; el job corre en PRs de confianza con `GITHUB_TOKEN` por defecto y no agrega permisos. El base SHA viene del evento. Justificado.
- [x] **PERFORMANCE** — no aplica: no es hot path del motor. El job hace el mismo fetch depth-1 y dos scripts Node locales (~segundos) dentro de `timeout-minutes: 5`. Justificado.

## Steps

### Step 1: Discovery + medición de la premisa
- **Archivos:** `.github/workflows/ci-rust.yml`, `scripts/docs/check-api-docs.mjs`, `scripts/docs/check-api-delta.mjs`, `docs/dev/workflow/RUNBOOK.md`, postmortem 0.9.0
- **Acción:** leer los 5 ficheros completos; medir `rg -n "for p in src/" .github/workflows/ci-rust.yml`; correr los self-tests de ambos scripts
- **Verify:** `rg -n "for p in src/" .github/workflows/ci-rust.yml` → `:765`; `node scripts/docs/check-api-docs.mjs --self-test` → 19/19; `node scripts/docs/check-api-delta.mjs --self-test` → 6/6
- **Estado:** ✅ COMPLETED
### Step 2: RED — simulación del bloque viejo
- **Archivos:** harness temporal en `%TEMP%\opencode\find405\sim\` (`extract.py`, `sim.mjs`) — NO se commitea
- **Acción:** extraer el `run:` del job con parseo YAML estricto y correrlo sobre un repo fixture git (superficies Rust/Python/TS + golden) en los casos del contrato, con `bash -eo pipefail` (el default de `shell: bash` en Actions)
- **Verify:** bloque viejo `1/13 PASS` — falsos rojos: script no-API → `api='vantadb/ts'`, cambio privado → `api='src'`; falsos verdes: golden breaking → `api=''`, golden ausente → `exit=0`, superficie vacía → `exit=0`; base irresoluble ya rojo (`exit=128`) por el `-e` del shell
- **Estado:** ✅ COMPLETED
### Step 3: GREEN — reemplazar el filtro por superficie real
- **Archivos:** `.github/workflows/ci-rust.yml` (`adr-gate`, step `detect`)
- **Acción:** retirar el bucle de prefijos; usar `check-api-docs.mjs --changed "$BASE..HEAD" --json` (señal 1, reporte en `mktemp` y parseo con exit checkeado) + `check-api-delta.mjs --base "$BASE" --strict` (señal 2) + warning si cambió `src/**/*.rs` sin regenerar el golden; guard de base resoluble; fail-closed en status fuera de 0/1; conservar `adr=` y `[no-adr]`
- **Verify:** re-extraer y simular → `13/13 PASS` (incluye los casos adversariales R1/R2 del review); parseo YAML estricto OK (sin claves duplicadas)
- **Estado:** ✅ COMPLETED
### Step 4: Verificación mecánica del workflow
- **Archivos:** `.github/workflows/ci-rust.yml`
- **Acción:** `actionlint` (declarado colgado), self-tests de scripts, `pwsh dev-tools/verify.ps1`
- **Verify:** self-tests 19/19 y 6/6 · `verify.ps1`: fmt/check/clippy/audit ok; `deny` rojo **pre-existente y ajeno** (`Cargo.toml` wildcard, sin cambios locales en Cargo.toml/lock); resto con `-Skip deny`
- **Estado:** ✅ COMPLETED
### Step 5: Review P2-01 (agente distinto)
- **Archivos:** task file §Review
- **Acción:** spawn `vanta-review` con el diff y el contrato; ronda 1 ❌ (R1/R2/R3) → fixes → ronda 2 ✅ APPROVE
- **Verify:** veredicto ✅ APPROVE registrado en §Review (ronda 2)
- **Estado:** ✅ COMPLETED
### Step 6: Commit local
- **Archivos:** `.github/workflows/ci-rust.yml`, `docs/dev/tasks/FIND-405.md`
- **Acción:** `dev-tools/git-commit-isolated.ps1` con `-Paths` acotados y `-ExpectPresent`
- **Verify:** releer del HEAD el fragmento escrito (`git show HEAD:<path> | Select-String <fragmento>`)
- **Estado:** ✅ COMPLETED
## Dependencias

- Ninguna tarea previa: wave 2, zona exclusiva `.github/workflows/ci-rust.yml` (adr-gate). No toca ficheros de otros carriles.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto fresco). El pin del agente no estaba disponible (límite de uso) y se relanzó con el modelo de la sesión (subq-savant-1.4-free, fallback declarado) → **review no independiente por modelo** (P2-01: mismo modelo que ejecutó); exige segunda revisión con modelo distinto o revisión humana antes del merge.
- **Tier (HARD-02):** Fast — paths del diff `.github/workflows/ci-rust.yml` + `docs/dev/tasks/FIND-405.md` (CI/docs, no wire/API del producto) → verify fast + veredicto.
- **Premisa (H-07):** confirmada por el revisor — `rg -n "for p in src/"` → 0 matches hoy; `git show HEAD:... | rg` → `:765` pre-fix.
- **Ronda 1 (2026-12-16):** ❌ REQUEST CHANGES
  - **R1 (corregido):** fail-open real: el reporte JSON se escribía en el árbol del PR (`api-surface.json`); si el path era un directorio commiteado, el redirect fallaba con status 1 (aceptado) y el parseo fallaba dentro de un `if` (donde `set -e` no aborta) dejando `api=''` → verde. **Fix:** reporte en `mktemp`, parseo con `node -e` try/catch y exit checkeado (`|| { error; exit 1; }`). Regresión cubierta por el caso `R1: committed api-surface.json dir + API change -> ADR` (13/13).
  - **R2 (mitigado + techo):** cambio de firma sin regenerar el golden no disparaba ninguna señal (el fingerprint compara nombres; el delta solo ve el golden). **Fix:** `::warning::` cuando cambió `src/**/*.rs` y no `tests/api/public-api.txt` (no fail: la mayoría de PRs Rust tocan `src/` sin cambio de API). Techo declarado abajo.
  - **R3 (corregido):** el task file declaraba ✅ de commit y approve antes de existir. Este registro reemplaza ese prellenado; el commit es el último paso tras el veredicto.
  - **O1 (corregido):** el baseline de la simulación ahora corre con `bash -eo pipefail` (el default de Actions); con eso el bloque viejo ya era rojo en base irresoluble (`exit=128`), y los falsos verdes reales quedan: golden breaking/ausente y superficie vacía.
- **Enfoque:** usar las dos herramientas existentes (superficie por nombres + delta del golden) en vez de inventar un tercer inventario; el mapa de paquete se descarta porque mide ubicación, no contrato.
- **Cómo se probó:** simulación ejecutable del `run:` extraído del YAML (13 casos, bloque viejo 1/13 → nuevo 13/13), self-tests de ambos scripts, parseo YAML estricto. No auto-reporte: los casos corren en repos fixture reales.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (deny/nextest/docs-coverage ajenos declarados).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Cobertura SDP: 8/8 skills devueltas cargadas.
- **Ronda 2 (2026-12-16):** ✅ **APPROVE** (re-ejecutó sim 13/13, self-tests 19/19 y 6/6, baseline viejo 1/13; probó que `mktemp` fallando es rojo, y que el warning R2 no dispara con golden regenerado). Observaciones no bloqueantes de la ronda 2:
  - **O-A:** el warning de R2 también dispara en cambios sólo privados de `src/` (no distingue "privado" de "firma cambiada"): es ruido aceptado, no un gate; tiende a ignorarse.
  - **O-B:** task file sincronizado tras la ronda (este registro).
  - **O-C:** la independencia es de contexto, no de modelo (fallback al modelo de la sesión): exige segunda revisión con modelo distinto o revisión humana antes del merge.
- **Veredicto:** ✅ APPROVE (ronda 2)

## Notas

- **H-02 (re-medición al cierre):** `rg -n "for p in src/" .github/workflows/ci-rust.yml` → `:765` antes (premisa real) → **0 matches** al cerrar: el bucle se retiró por diseño. No es premisa invalidada: la fila afirmaba el filtro por árbol, que existía; el cambio lo elimina. La medición que no cambia es la del contrato: `check-api-docs.mjs --self-test` 19/19 antes y después.
- **Por qué `--json` y no el exit code:** exit 0 incluye "superficie cambió y docs se movieron" (`evaluate` da `pass`), que sigue exigiendo ADR.
- **Por qué `check-api-delta`:** el fingerprint compara NOMBRES; una firma cambiada conserva el nombre (el propio script lo declara). El golden es la única señal de firmas barata en este job.
- **Por qué fail-closed:** dos falsos verdes medidos en el bloque viejo (base irresoluble, golden ausente). Un `[no-adr]` no los tapa porque el guard corre antes del step de fallo.
- **Techo declarado:** `check-api-docs` es parseo estático: no ve items de macro, `include!`, `#[cfg(...)]`, ni features no-default (`ponytail:` en el script). El golden cubre firmas del crate core; Python/TS se quedan en nombres. `check-api-delta` solo mira `tests/api/public-api.txt` (Rust core). Un cambio SOLO de firma en `.pyi`/TS no dispara ninguna de las dos señales (el golden es Rust): queda para review humano, igual que hoy. Un cambio SOLO de firma en Rust sin regenerar el golden tampoco: lo avisa el `::warning::` (R2) y lo caza `Public API Golden (develop)` cuando corre — hoy NO es required. Un `#[cfg(test)] pub fn` de nivel superior cuenta como superficie (el parser no evalúa `cfg`; pre-existente, no peor que antes). Un cambio solo en `Cargo.toml` (features) no cambia el fingerprint: el bloque viejo tampoco lo miraba (Cargo.toml no estaba en la lista de prefijos), sin regresión. `vantadb-server` no necesita señal propia: su superficie pública vive en `src/server/` del crate core (`src/lib.rs:164 pub mod server;`) y sí entra en el fingerprint. Los exports WASM (`vantadb-wasm`) no están en el inventario de superficie: los cubre su lane de test, no este gate.
- **Ruido asumido (review O-A):** el warning de R2 dispara también en PRs que solo tocan código privado de `src/` — el YAML no puede saber si una firma cambió sin compilar. Se acepta: es warning, no gate.
- **Pendiente del orquestador:** `progreso` no se ejecuta en este carril (fila del Backlog, `docs/pipeline-state.json`, índices generados `docs/index.md`/`llms.txt` están en la lista de PROHIBIDOS). `gen-index --check` ya estaba stale antes de este cambio (committed dice 1242 documentos, hoy hay 1250: task files de otros carriles + este).
- **NOTICED BUT NOT TOUCHING:** `docs/dev/workflow/gate-api-docs.md` sigue titulando `gate-api-docs.yml`, un workflow que ya no existe con ese nombre (hoy `docs-gates.yml`). No es de esta tarea.
- **NOTICED BUT NOT TOUCHING:** `verify.ps1` `deny` rojo por `error[wildcard]` en `Cargo.toml:267`/`:748` — pre-existente, ajeno a este carril (no modifiqué Cargo.toml/Cargo.lock).
