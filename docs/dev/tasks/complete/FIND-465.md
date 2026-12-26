---
title: "FIND-465: W9 cross-cutting — el bench scores_semantics corre en el gate y las 3 filas de verificación en PUBLISH"
kind: task
status: completed
description: "scores_semantics se ejecuta en ci-rust.yml (smoke criterion en el job test de Linux, mismo string de features que el step vecino) y PUBLISH.md gana las 3 filas de 'métodos que mienten' (check-runs truncado, 405 de Invoke-WebRequest -Form, env sin OIDC); W9-03/04/06/08 se cierran con veredicto medido."
---

# FIND-465: W9 cross-cutting — el bench scores_semantics corre en el gate y las 3 filas de verificación en PUBLISH

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 4, wave 0)
- **Fuente:** fila `FIND-465` de `docs/dev/Backlog.md` (origen: `docs/dev/reviews/audit-deep-w9-crosscutting-20261020-033416.md`)
- **Esfuerzo:** 🟠 1-2d (Appetite 1d)
- **Prioridad:** 🟢 Baja
- **Tipo:** Mixto (CI + Docs)
- **Turns estimados:** 8
- **Medición:** `rg -n '^\s+cargo test .*--bench scores_semantics' .github/workflows` → `0` (ningún workflow lo ejecuta; medido también sobre HEAD) · `cargo test -p vantadb --features encryption,cli,arrow,tls,opentelemetry --bench scores_semantics --locked` → 6 × `Testing … Success`, exit 0
- **Creado:** 2026-12-17T16:13
- **last-synced:** 2026-12-17T17:20
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución restantes

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Ruleset `23692587` (el job `test` de `ci-rust.yml` es el required check `Tests (Linux)`), `docs/dev/operations/CI_POLICY.md` (cita jobs de `ci-rust.yml`), `AGENTS.md` / `.github/CONTRIBUTING.md` / `docs/dev/references/*` (enlazan a `PUBLISH.md` como runbook de release) |
| Callees | `benches/scores_semantics.rs` → `benches/common/mod.rs` (`apply_fixed_profile`) y `src/api/scores.rs` (contrato de scoring); `Cargo.toml:381-382` (`[[bench]] harness = false`); `criterion` (dev-dependency); `.github/actions/rust-setup` |
| Implicaciones | CI: agrega un step a un job required (Linux) — si el bench deja de compilar o ejecutar, el merge se bloquea (es el objetivo). No hay API pública nueva, ni cambio de comportamiento del producto, ni migración de datos. Docs: solo se agregan 3 filas a un runbook; ningún ancla existente se rompe. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `.github/workflows/ci-rust.yml` (2 418 líneas · 130 205 B) — inventario de jobs y comentarios de coste/fingerprint.
  - `docs/dev/workflow/PUBLISH.md` (544 líneas · 40 784 B).
  - `benches/scores_semantics.rs` (115 líneas) y `benches/common/mod.rs:35-64` (`apply_fixed_profile`).
  - `docs/dev/reviews/audit-deep-w9-crosscutting-20261020-033416.md` (fila W9-05/W9-07) y `docs/dev/reviews/2026-10-20-release-v0.9.0-postmortem.md:194-210` (§3, tabla de métodos que mienten).
  - `docs/dev/operations/CI_POLICY.md` §6 (reglas de benches) y `docs/dev/tasks/FIND-395.md` (formato y task hermana de la misma wave).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** el bench importa `vantadb::api::scores::{rrf_contribution, rrf_contribution_0based, cosine_distance_to_*, cosine_similarity_to_distance}` y `mod common`; el step de CI depende de `.github/actions/rust-setup` y del string de features del step nextest previo (la huella NO se comparte: nextest selecciona 6 paquetes y cargo unifica en `vantadb` 4 features más).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n 'ci-rust.yml' docs/ .github/ | head` → `CI_POLICY.md` (varias), `PUBLISH.md:101` (`semver-checks` del mismo workflow), `RULES.md`; `rg -n 'PUBLISH.md' docs/ AGENTS.md` → `AGENTS.md` (pre-flight de release), `docs/dev/workflow/RUNBOOK.md`.
- **Veredicto impacto:** **bajo** — un step nuevo en un job existente (mismo string de features; el lib se recompila una vez porque la unificación de 6 paquetes en nextest difiere) y 3 filas de tabla en un runbook. Nada se rompe si se revierten: el step no tiene estado y las filas son aditivas.

## Contrato

"`cargo test -p vantadb --features encryption,cli,arrow,tls,opentelemetry --bench scores_semantics --locked` pasa (criterion en test mode: el conteo de `Testing scores_semantics/… Success` iguala los `bench_function` declarados en el bench, exit 0; el step falla si no ejecuta ninguno), `rg -n '^\s+cargo test .*--bench scores_semantics' .github/workflows` → 1, y los docs gates no empeoran: `node scripts/docs/check-docs.mjs` no señala `FIND-465.md` ni `PUBLISH.md` (el gate global hoy sale 1 por `docs/dev/tasks/FIND-393.md`, untracked de otro carril) y `node scripts/docs/check-links.mjs` sin links nuevos roto (hoy rojo pre-existente por `docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md`, ajeno a este diff)."

## Spec (SDD)

> No es feature-add (sin símbolos públicos nuevos, sin endpoint, sin método de binding): el gate mecánico de spec no dispara. Aun así las decisiones técnicas reales quedan resueltas por evidencia.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Qué ejecuta el gate | A: `cargo test --bench` (criterion test mode, 1 iteración por bench, segundos) / B: `cargo bench` timed (48 s de medición: 6 grupos × 3 s warmup + 5 s measure) / C: `cargo bench --no-run` (solo compila) | A | ✅ decidido-por-evidencia: A ejecuta el bench entero (contrato: "corre") y es determinista sin aserciones de tiempo; B paga además un compile en perfil bench (~9-10 min, análogo medido en CI_POLICY §6 `Toolchain compiles bench`) por números que ningún gate lee; C no ejecuta nada. |
| 2 | Dónde vive el step | A: step en el job `test` (Linux) existente / B: job nuevo `bench-smoke` | A | ✅ decidido-por-evidencia: el job `test` ya compila el grafo y el step usa el mismo string de features que el step vecino (regla "una combinación por wave", pipeline-full §Cierre); la unificación de nextest (6 paquetes) difiere y el lib se recompila una vez — coste acotado y medido (2m30s primera invocación con criterion cacheado, 1.34s caliente). Un job nuevo paga setup (~1-3 min), compilación fría y crea un check nuevo sin ganar cobertura. `test` es required, así que el smoke bloquea de verdad. |
| 3 | Features de la invocación | A: el string idéntico al step nextest previo (`encryption,cli,arrow,tls,opentelemetry`) / B: default | A | ✅ A mantiene una sola combinación de flags en la wave (B sería una tercera); `cli` es redundante (ya en default) pero se incluye a propósito para que el string sea idéntico al vecino. El bench usa `api::scores` y no consume ninguna de las features. |
| 4 | Qué filas entran a PUBLISH | A: las 3 ausentes que el contrato nombra (check-runs, `Invoke-WebRequest -Form`, dump de `env` sin OIDC) / B: la tabla de 6 completa | A | ✅ A: `cargo owner --list` ya está documentado (`PUBLISH.md:174-176`); el contrato pide "las 3 filas faltantes". La tabla del postmortem §3 tiene **6** filas: con A quedan 2 sin incorporar (`python -c` con comillas anidadas; `cargo owner --list` + `gh run watch` con deadline propio) → se rutean al orquestador, no se agregan por scope (review 1, FIND-465). |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:**
  - El bench se ejecuta, no se modifica: prohibido tocar `benches/scores_semantics.rs`, `benches/common/` o `src/api/scores.rs` (contrato de scoring).
  - No se agrega ningún job nuevo al workflow (nada de ruleset nuevo): el step vive dentro de `test`.
  - `ci-rust.yaml` sigue siendo YAML válido y los steps existentes del job `test` quedan intactos.
  - `PUBLISH.md`: solo filas aditivas; la lección existente (`cargo owner --list`) no se reescribe.
- **Comandos de verificación:** el comando cargo de la `Medición` (exit 0, 6 `Testing … Success`); parseo YAML de `.github/workflows/ci-rust.yml`; `node scripts/docs/check-links.mjs` + `node scripts/docs/check-docs.mjs`.
- **Deuda pendiente:** `BENCHMARKS.md` §26 (FIND-395, misma wave) clasifica `scores_semantics` como local-only por la foto de hoy; cuando este cambio aterrice, el bench corre en el fast gate → esa fila debe reconciliarse a Fast. Fichero fuera de mi zona (`BENCHMARKS.md` es de FIND-395) → lo resuelve el orquestador.

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva. El step reusa el build existente y las filas de docs son aditivas; no introduce atajos ni exenciones (`continue-on-error` no se toca).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | El bench corre en el gate (comando verificado) + las 3 filas en `PUBLISH.md` + YAML válido + docs gates verdes |
| **Commit** | Commit atómico local por `dev-tools/git-commit-isolated.ps1`, conventional commit, verificación mecánica por contenido |
| **Release** | N/A: no hay cambio user-visible de producto (CI + runbook interno) — justificado en Notas |

## Herramientas necesarias

- Terminal cargo (`cargo test --bench`, `cargo check`), PowerShell, `rg`.
- Parseo YAML: `python -c "import yaml,sys; yaml.safe_load(open(...))"` o el loader estricto disponible en el repo.
- Docs gates: `node scripts/docs/{check-links,check-docs}.mjs`.
- codegraph/codebase-memory para blast radius.

**Skills cargadas (SDP):** SDP v3 (`campaign_discover_skills_v2`, phase BUILD, keywords `bench gate`/`CI workflow`/`publish verification`) devolvió 8: `campaign-executor`, `progreso`, `ci-cd-and-automation` y `git-workflow-and-versioning` (pinned, CI/release), `performance-optimization` (pinned, performance), `doubt-driven-development`, `incremental-implementation`, `test-driven-development`. Además `documentation-skill` (obligatoria por Regla 3 al editar `docs/**`).

## Investigation Notes

- **W9-05 VIVO (premisa confirmada):** `Cargo.toml:381-382` declara `[[bench]] name = "scores_semantics" harness = false`; `rg scores_semantics .github/workflows` → 0 (exit 1). `docs/api/BENCHMARKS.md` documenta el comando pero nadie lo ejecuta.
- **Inventario de `ci-rust.yml`:** 30 jobs (rust-scope … sanitizer-tsan) y **ninguno** invoca `cargo bench` (`rg -n 'cargo bench' .github/workflows/ci-rust.yml` → 0). El "job de benches" que asumía el plan no existe: se materializa como step del job `test`, el único required que ya compila el grafo.
- **Ejecución verificada localmente:** `cargo test -p vantadb --features encryption,cli,arrow,tls,opentelemetry --bench scores_semantics --locked` → 6 × `Testing scores_semantics/... Success`, exit 0 (medido: primera invocación 2m30s con criterion ya cacheado, re-run caliente 1.34s; el compile del target de bench y de criterion se paga una vez). Cargo **no pasa flag**: criterion entra en test mode por la ausencia de `--bench` (criterion 0.8.2 `src/lib.rs:959-981`), no porque detecte un `--test`.
- **POR QUÉ no un `cargo bench` timed:** el perfil fijo (`benches/common/mod.rs:43-49`) da 3 s warmup + 5 s medición × 6 = ~48 s de medición, más un compile en perfil bench (~9-10 min medidos en CI_POLICY §6 para `canonical_p99 --no-run`). Ningún gate compara esos números (no hay baseline de scores en el fast gate) → el valor del gate es "compila y corre", que A provee por segundos.
- **Distinción con CI_POLICY §6:** esa regla reserva los *checks de bench* (timed, con baseline) a `nightly.yml`/`certification.yml`. Este step es un smoke funcional del binario de bench (sin comparar tiempos), no un check de performance: no se mide ni se interpreta ningún número.
- **W9-07 PARCIAL (premisa confirmada):** `PUBLISH.md:174-176` ya documenta que `cargo owner --list` no autentica. Faltan las 3 filas del §3 del postmortem (`2026-10-20-release-v0.9.0-postmortem.md:200-210`): `gh api check-runs?per_page=100` trunca en 100 (un commit con 128 check-runs ocultaba 5 requeridos), `Invoke-WebRequest -Form` a PyPI devuelve 405 (enrutado) y el dump de `env` de un job no incluye variables OIDC.
- **W9-03/04/06/08:** se cierran con veredicto, sin código (W9-03 STALE: 63 bloques unsafe en 17 ficheros hoy; W9-04 VERIFICADO: Miri corre en `ci-rust.yml:2039-2078`; W9-06 VERIFICADO con drift; W9-08 ARREGLADO). El contrato de esta tarea solo cubre W9-05 y W9-07.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100 % |

## Fase 1 — Evidencia de Debugging (GATE — solo tipo Bug)

N/A: no es un bug (`fix:`); es CI + documentación.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: se edita YAML de CI y un runbook; no hay input no confiable, auth, datos ni dependencias nuevas.
- [x] **PERFORMANCE** — no aplica como cambio de hot path (no se toca `src/`). El coste del step se declara: un rebuild del lib (la unificación de features de nextest difiere), el target de bench + criterion una vez, y segundos de ejecución en el job required; el compile en perfil bench se evita a propósito.

## Steps

### Step 1: Medir premisa, inventario del workflow y coste de la invocación
- **Archivos:** `.github/workflows/ci-rust.yml`, `benches/scores_semantics.rs`, `benches/common/mod.rs`
- **Acción:** `rg scores_semantics .github/workflows` (0), inventario de jobs, `cargo test -p vantadb --bench scores_semantics` local para probar test mode, y comparación de coste contra un `cargo bench` timed.
- **Verify:** `rg scores_semantics .github/workflows` → 0 antes del cambio; bench local exit 0 con 6 `Success`.
- **Estado:** ✅ COMPLETED

### Step 2: Crear el task file y poblar el impacto
- **Archivos:** `docs/dev/tasks/FIND-465.md`
- **Acción:** DISCOVERY completo (no existía task file): metadata, blast radius, Regla 0, contrato, spec, invariantes, steps.
- **Verify:** el fichero existe; `node scripts/docs/check-docs.mjs` no señala a `FIND-465.md` (aparece como ORPHAN en reporting-only, esperado: doc nuevo sin inbound link; no gatea). Nota: el gate global hoy sale 1 por `docs/dev/tasks/FIND-393.md` (untracked de otro carril, sin frontmatter).
- **Estado:** ✅ COMPLETED

### Step 3: Cablear el bench en `ci-rust.yml`
- **Archivos:** `.github/workflows/ci-rust.yml` (job `test`, tras el step nextest)
- **Acción:** step `Bench smoke - scores_semantics` con `cargo test -p vantadb --features encryption,cli,arrow,tls,opentelemetry --bench scores_semantics --locked`, guard de conteo y comentario con el porqué (test mode vs timed, string de features idéntico al vecino y coste medido, no es un gate de performance).
- **Verify:** `rg -n '^\s+cargo test .*--bench scores_semantics' .github/workflows` → 1 (`ci-rust.yml`, solo la línea de `run:`; los comentarios no matchean); YAML estricto parsea (30 jobs, sin claves duplicadas, step presente en `test`); el comando del step → 6 × `Success` exit 0 y `benchmarks executed: 6`.
- **Estado:** ✅ COMPLETED

### Step 4: Agregar las 3 filas a `PUBLISH.md`
- **Archivos:** `docs/dev/workflow/PUBLISH.md` (§ "Trampa de verificación", `:174-185`)
- **Acción:** tabla con las 3 filas del postmortem §3 que faltan (check-runs truncado, 405 de `Invoke-WebRequest -Form`, dump de `env` sin OIDC), citando la fuente; la lección existente (`cargo owner --list`) queda intacta.
- **Verify:** `rg -c 'check-runs|Invoke-WebRequest|ACTIONS_ID_TOKEN_REQUEST' docs/dev/workflow/PUBLISH.md` → 3; `check-docs` no señala a `FIND-465.md`/`PUBLISH.md`; `check-links` → solo el link roto pre-existente de `core-engine.md:2567` (ajeno).
- **Estado:** ✅ COMPLETED

### Step 5: Verify, review P2-01 y commit
- **Archivos:** los 3 tocados
- **Acción:** `campaign_verify_cmd` (o equivalente local: parseo YAML + comando del bench + docs gates), review por agente distinto (`vanta-review`), commit aislado por contenido.
- **Verify:** los gates de arriba + veredicto registrado en §Review (ronda 3: approve).
- **Estado:** ✅ COMPLETED

## Dependencias
- Wave 0: ninguna hacia atrás. `FIND-1037`/`FIND-940` cerraron sobre el mismo `ci-rust.yml` → se parte de HEAD.
- `FIND-395` (misma wave) toca `BENCHMARKS.md` §26: nota de reconciliación cruzada (no se edita desde acá).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente distinto, contexto fresco `ses_d7a56ac24ffeJnkK4I4dgyg1qZ`; sin acceso a este contexto).
- **Premisa (H-07):** ronda 1: premisa del bench confirmada con medición propia del revisor (`git show HEAD:… | rg scores_semantics` → 0 antes) y **conteo "3 faltantes" refutado**: la tabla del postmortem §3 tiene 6 filas y con las 3 incorporadas quedan 2 sin documentar.
- **Enfoque:** test mode en el job `test` existente con el mismo string de features que el step vecino; filas aditivas desde el postmortem §3.
- **Cómo se probó:** ronda 1 del revisor: YAML estricto OK (30 jobs), `run:` == comando esperado, step en `test`, gate FIND-1036 intacto (solo matchea `--test`), link nuevo resuelve, filas fieles a `postmortem:203,204,206`, y el comando exacto de CI ejecutado (2m30s primera vez con criterion cacheado, 1.34s caliente, 6 × `Success` exit 0).
- **Ronda 1 → `changes-required`.** Clasificación (doubt-driven, precedencia):
  - **Corregido (valid + actionable):** #1 el lead-in de la tabla ya no afirma ser la tabla completa (3 de 6; las 2 restantes se escalan); #3 el comentario ya no dice "no second compile": declara el compile del target de bench + criterion con la medición; #5 el contrato mide la invocación ejecutada (`cargo test .*--bench scores_semantics`), no el token (los comentarios matcheaban); #6 el step falla si criterion ejecuta 0 benchmarks (patrón FIND-768) y se retiró el overclaim "keeps the bench honest against [scores.rs]"; #10 el mecanismo es "criterion entra en test mode por ausencia de `--bench`" (cargo no pasa flag); #11 la Medición usa el comando shippeado; #12 la decisión de features cita el string idéntico al step nextest (`cli` redundante incluido a propósito).
  - **Escalado al orquestador (fuera de zona):** #2 `BENCHMARKS.md` §26 (FIND-395) queda falsificado por este cambio en cualquier orden de merge: declara "Fast = timed run" y `scores_semantics | local-only`; necesita una clase para smoke sin timing o una reconciliación explícita. #4/#7 `CI_POLICY.md` (inventario del job `test` y §6 "benches en nightly/certification") no se actualiza: fuera de la zona exclusiva del plan (`ci-rust.yml` + `PUBLISH.md`).
  - **Trade-off aceptado:** #8 el worktree es compartido (12+ paths de otros carriles): el commit aislado por contenido (`git-commit-isolated.ps1`, `RULES.md` §11) es el mecanismo previsto; el task file entra en `-Paths`.
  - **Noise:** #9 el link roto de `check-links` es pre-existente y ajeno (el revisor lo verificó con `git cat-file`); el ORPHAN de `check-docs` es reporting-only y esperado en un doc nuevo.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas; sin done sin verificar; sin ignorar fallos; sin copiar supuestos como evidencia.
- **Veredicto ronda 1:** ❌ changes-required (accionables corregidos; 3 hallazgos escalados fuera de zona).
- **Ronda 2 → `changes-required`.** Clasificación:
  - **Corregido (valid + actionable):** #1 refutado por medición que "shared lib fingerprint" era falso: nextest selecciona 6 paquetes y cargo unifica en `vantadb` 4 features más (`advanced-tokenizer`, `rayon`, `remote-inference`, `sysinfo`), así que el step de bench (solo `-p vantadb`) compila el lib bajo un segundo fingerprint; comentario y task file corregidos con el mecanismo real y el coste medido. #2 el guard ahora deriva el esperado de `bench_function(` en el bench y exige `ran == expected` (patrón listed == executed, sin número congelado). #4 el log va a `${RUNNER_TEMP:-/tmp}`.
  - **Contrato ajustado (Info):** #3 `check-docs` global sale 1 en este worktree por `docs/dev/tasks/FIND-393.md` (untracked de otro carril, sin frontmatter); el contrato se evalúa por fichero: no señala `FIND-465.md` ni `PUBLISH.md`.
- **Veredicto ronda 2:** ❌ changes-required.
- **Veredicto ronda 3:** ✅ approve (sin defectos nuevos; nota Info: el guard deriva el esperado textualmente de `bench_function(`, un refactor futuro falla cerrado (rojo), nunca verde silencioso).

## Notas

- El plan asumía un "job de benches" en `ci-rust.yml` que no existe (medido: 30 jobs, ninguno invoca `cargo bench`). La solución mínima que cumple "corre en el gate" es un step en el job `test`, no un job nuevo.
- Release N/A: CI + runbook interno no son user-visible de producto; no toca CHANGELOG.
- `PUBLISH.md` documenta el modelo de publish; las filas nuevas son lecciones de verificación, no cambios de política.
- **Estado MCP:** `campaign_update_task_state` bloqueado por WIP=3 inflado por task files archivados en `tasks/complete/` (FIND-175/907/937, bug conocido); la tarea fue asignada por el orquestador. `campaign_verify_cmd` devolvió `-1` (`spawnSync pwsh ETIMEDOUT`) → verificación mecánica por shell local (YAML estricto, comando cargo, guard bash, docs gates).
- **Worktree compartido:** 12+ paths de otros carriles sin commitear; el commit aislado por contenido (`git-commit-isolated.ps1`, `RULES.md` §11) commitea solo los 3 paths de esta tarea.
- **Escalado al orquestador:** (a) `BENCHMARKS.md` §26 (FIND-395) declara `Fast = timed run` y `scores_semantics | local-only`: este cambio lo falsifica en cualquier orden de merge → reconciliar clase; (b) `CI_POLICY.md` (inventario del job `test` y §6 "benches en nightly/certification") no se actualizó: fuera de la zona exclusiva; (c) las 2 filas restantes de la tabla del postmortem §3 (`python -c` con comillas anidadas; `gh run watch` con deadline propio) no entraron por scope.
