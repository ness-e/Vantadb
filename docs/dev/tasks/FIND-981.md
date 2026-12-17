---
title: "FIND-981: docs afirman que vantadb-node nunca se publicó y 2 números sin fuente"
kind: task
status: in-progress
---

# FIND-981: docs afirman que `vantadb-node` nunca se publicó (+2 números sin fuente)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md` (Task 9, wave 3)
- **Fuente:** Backlog `FIND-981` (lote de correcciones 2026-12-05)
- **Esfuerzo:** 🟡 1d · **Prioridad:** 🟡 Media · **Tipo:** Docs (Mixto: docs + verificación de constantes)
- **Turns estimados:** 10
- **Medición:** `npm view vantadb-node version dist-tags --json` → `{"version":"0.9.0","dist-tags":{"latest":"0.9.0"}}` (medido 2026-12-04, sin red en este carril: evidencia in-repo fechada) · `rg -n 'MAX_K' src/config.rs` → `src/config.rs:96:pub const MAX_K: usize = 10_000;` · `rg -n 'Recall@10 \(Block 1\)' docs/user/operations/BENCHMARKS.md` → `:28 50K vectors`
- **Creado:** 2026-12-17
- **last-synced:** 2026-12-17
- **Estado (task status):** ⏳ IN PROGRESS
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** steps de abajo

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `docs/index.md` (índice generado), `docs/dev/master-index.md`, `docs/dev/Backlog.md` (fila), plan file del lote |
| Callees | `scripts/docs/check-npm-versions.mjs`, `scripts/docs/check-docs.mjs`, `scripts/docs/check-links.mjs`, `src/config.rs` (MAX_K), `docs/user/operations/BENCHMARKS.md` (datos citados) |
| Implicaciones | Ningún cambio de código. Los ADR conservan su decisión; solo se corrige el estado de registry citado. `COMPARISON.md` es doc user-facing: los 2 números pasan a tener fuente exacta. `check-npm-versions` no trackea `vantadb/native/package.json` (TARGETS = `vantadb/ts/package.json`, `server.json`), así que `gate-docs-21.md` describía un job que ya no existe en esa forma. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/workflow/gate-docs-21.md` · `docs/dev/plans/artifacts/bnd-08-publish-checklist.md` · `docs/user/COMPARISON.md` (246 L) · `docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md` (129 L) · `docs/dev/architecture/adr/ADR-0045-naming-freeze.md` (144 L) · `docs/wiki/api/node.md` (precedente) · `scripts/docs/check-npm-versions.mjs` (§TARGETS + self-test) · `docs/dev/tasks/complete/FIND-474.md` (mediciones de npm)
- **Leído dirigido (no completo, declarado):** `docs/dev/avance/activo/ci-cd.md` (1.877 L, registro append-only) — entrada `:472-477` completa + vecinos `:455-484` + `rg` de todas las menciones `vantadb-node` · `docs/user/operations/BENCHMARKS.md` §1 (`:24-40`) · `docs/dev/workflow/PUBLISH.md` §Known gaps (`:520-544`)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** los ADR enlazan `docs/api/VERSIONING.md`, `docs/api/DEPRECATIONS.md`; `COMPARISON.md` enlaza `BENCHMARKS.md`, `PYTHON_SDK.md`; `gate-docs-21.md` describe `.github/workflows/docs-gates.yml` (+ `scripts/docs/check-npm-versions.mjs`); `bnd-08` referencia `release-npm-node.yml`, `vantadb/native/package.json`.
- **Archivos que referencian a los editados (referencias entrantes):** `docs/index.md`, `docs/dev/master-index.md`, `docs/dev/architecture/adr/README.md` (generado), `docs/api/VERSIONING.md` (→ADR-0045), `docs/api/PYTHON_SDK.md` (→ADR-0030), `docs/dev/Backlog.md`, plan del lote, `FIND-474.md`, `FIND-409.md`. Ninguna referencia se rompe: no se renombran archivos ni se eliminan secciones; solo se corrigen afirmaciones.
- **Veredicto impacto:** bajo. Sin cambios de código, sin renombres, sin borrado de secciones. El único riesgo es editar un ADR `accepted` (ADR-0045): se resuelve con errata fechada, sin tocar la decisión.

## Contrato
"Los 6 documentos de la zona dicen el hecho real con versión precisa (`vantadb-node` npm `0.9.0` `latest` desde `2026-10-20T07:20:44Z`; `0.10.0` NO publicado → E404; placeholder `0.0.0-stage` listado, FIND-454) y los 2 números sin fuente quedan medidos: `COMPARISON.md:65` cita `50K` (BENCHMARKS.md:28, recall 10K = 0.9980) y `:150` cita `MAX_K = 10_000` (`src/config.rs:96`). Verificado con `node scripts/docs/check-links.mjs` y `node scripts/docs/check-docs.mjs` en verde."

## Spec (SDD)

No es feature-add (no agrega símbolos públicos: solo prosa). Decisiones abiertas resueltas:

| # | Decisión | Opciones (+tradeoff) | Default | Resuelto |
|---|----------|----------------------|---------|----------|
| 1 | Cómo corregir ADR-0045 (`accepted`, inmutable) | editar el cuerpo (rompe la regla) / errata fechada (conserva la decisión y el histórico) / ADR nuevo (peso de decisión para un dato de registry) | errata | ✅ decidido: errata fechada, cuerpo intacto (convención existente: `ADR-0060` Amendment, `ADR-0001` Amendment) |
| 2 | Cómo redactar "publicado" | "publicado" a secas (ambiguo: 0.9.0 sí, 0.10.0 no) / versión precisa + fecha + dist-tag | versión precisa | ✅ decidido: `0.9.0` `latest` desde `2026-10-20T07:20:44Z`; `0.10.0` E404; `0.0.0-stage` placeholder |
| 3 | ADR-0030 (`proposed`) | editar el cuerpo / enmienda fechada (precedente FIND-409:48-71) | enmienda | ✅ decidido: enmienda fechada, cuerpo intacto |
| 4 | `Informe-Analisis-Completo.md:489` ("nunca publicado") | corregir / no tocar | no tocar | ✅ decidido: fuera de la zona; `FIND-292` (mismo plan, línea 51) posee ese snapshot fechado con política "nota fechada, sin reescribir" |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** las decisiones de ADR-0030/ADR-0045 no cambian (solo el estado de registry citado); no se borra histórico (avance/ADR mantienen lo original y agregan lo medido); ningún número queda sin fuente.
- **Comandos de verificación:** `node scripts/docs/check-links.mjs` → exit 0 · `node scripts/docs/check-docs.mjs` → 0 violaciones nuevas · `rg -n 'MAX_K' src/config.rs` → `:96 = 10_000` · `rg -n 'Recall@10 \(Block 1\)' docs/user/operations/BENCHMARKS.md` → `:28 | 50K vectors`.
- **Deuda pendiente:** `vantadb-python/src/lib.rs:1521,1577` (docstrings stale: dicen `MAX_K (1000)`) queda fuera porque el carril prohíbe cambiar código → fila FIND candidata. `Informe-Analisis-Completo.md:489` → carril FIND-292.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de arriba + `check-links`/`check-docs` verdes |
| **Commit** | Commit atómico docs-only, conventional `docs(FIND-981):`, `git diff` limpio |
| **Release** | N/A — cambio documental sin efecto en artefactos publicados |

## Herramientas necesarias
- Terminal (rg, node, git)
- Sin red: no se re-verifica npm (evidencia in-repo fechada)

**Skills cargadas (SDP):** `SDP: campaign-executor, progreso, ci-cd-and-automation (pinned), git-workflow-and-versioning (pinned), writing-guidelines, writing-plans, incremental-implementation, test-driven-development` → cargadas en este carril: `documentation-skill` (MUST de AGENTS.md para todo .md en docs/), `writing-guidelines`, `documentation-and-adrs`, `ci-cd-and-automation`, `git-workflow-and-versioning`; code-only (`incremental-implementation`, `test-driven-development`) no aplican a un diff docs-only.

## Investigation Notes

- **Hecho npm (in-repo, fechado):** `npm view vantadb-node version dist-tags --json` → `{"version":"0.9.0","dist-tags":{"latest":"0.9.0"}}`; `npm view vantadb-node time --json` → `0.0.0-stage 2026-10-20T07:18:32.983Z`, `0.9.0 2026-10-20T07:20:44.367Z`; `npm view vantadb-node@0.10.0 version` → E404. Fuentes: `docs/dev/workflow/PUBLISH.md:544`, `docs/dev/tasks/complete/FIND-474.md:18,45`, `docs/api/SURFACE_MANIFEST.md:32,55` (este último trackea la versión del workspace, 0.10.0, no la del registry).
- **`MAX_K`:** definido una sola vez en `src/config.rs:96` = `10_000`. Consumido por Python (`vantadb-python/src/lib.rs:26,63`), WASM (`vantadb/wasm/src/lib.rs:55,75`), server (`src/server/handlers.rs:7,486-494`). `COMPARISON.md:150` citaba `const MAX_K = 1_000` en `vantadb-python/src/lib.rs:43` (línea que hoy no existe con ese contenido).
- **Recall@10 block 1:** `BENCHMARKS.md:28` → `50K vectors, 128d, Cosine, 0.9560`; el 10K es `0.9980` (`:29`). `COMPARISON.md:65` etiquetaba 0.9560 como 10K.
- **`check-npm-versions` hoy:** `TARGETS = [vantadb/ts/package.json, server.json]` (`scripts/docs/check-npm-versions.mjs:42-54`); `vantadb/native/package.json` ya no se compara con el workspace (solo queda en un fixture de self-test). El workflow real es `docs-gates.yml` (job `check-npm-versions`, `:331-364`).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 6 docs |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE

- **SECURITY:** N/A — solo prosa documental; no toca trust boundaries, auth, dependencias ni FFI.
- **PERFORMANCE:** N/A — no toca hot paths del motor; los números corregidos son citas, no optimizaciones.

## Steps

### Step 1: `gate-docs-21.md` — el job `check-npm-versions` real
- **Archivos:** `docs/dev/workflow/gate-docs-21.md`
- **Acción:** `:22` describe `vantadb/native/package.json` como "excepción never-published" (falso desde 2026-10-20 y ya no trackeado); `:34` repite que la versión npm de `vantadb-node` sigue el workspace. Reemplazar por el job real (`vantadb/ts/package.json` + `server.json`; `vantadb-node` por su canal `release-npm-node.yml`/`node-v*`).
- **Verify:** `rg -n 'never-published|vantadb-node' docs/dev/workflow/gate-docs-21.md`
- **Estado:** ✅ COMPLETED

### Step 2: `ADR-0045` (accepted) — errata fechada
- **Archivos:** `docs/dev/architecture/adr/ADR-0045-naming-freeze.md`
- **Acción:** agregar `## Errata 2026-12-17 (FIND-981)` antes de §References: `:40` (tabla), `:125-127` (riesgo residual) y `:136` (riesgos aceptados) dicen npm 404 "nunca publicado"; corregir con versión precisa y evidencia, sin editar el cuerpo ni la decisión.
- **Verify:** `rg -n 'Errata 2026-12-17|0.9.0' docs/dev/architecture/adr/ADR-0045-naming-freeze.md`
- **Estado:** ✅ COMPLETED

### Step 3: `ADR-0030` (proposed) — enmienda fechada
- **Archivos:** `docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md`
- **Acción:** agregar enmienda fechada tras la de FIND-409: filas `:34`, `:40`, `:85` y decisión pendiente `:110` (publicar `vantadb-node`) describen el estado pre-0.9.0; corregir con versión precisa y evidencia.
- **Verify:** `rg -n 'Amendment 2026-12-17|vantadb-node' docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md`
- **Estado:** ✅ COMPLETED

### Step 4: `avance/activo/ci-cd.md:476` — nota datada
- **Archivos:** `docs/dev/avance/activo/ci-cd.md`
- **Acción:** la entrada del release 0.7.0 (2026-09-25) dice "`vantadb-node` (nunca publicado; EST-11)". Es histórico: conservar la línea y agregar debajo una nota datada con el hecho medido post-2026-10-20.
- **Verify:** `rg -n -A2 'Pendiente.*vantadb-node' docs/dev/avance/activo/ci-cd.md`
- **Estado:** ✅ COMPLETED

### Step 5: `bnd-08-publish-checklist.md` — 404 de versión ≠ paquete inexistente
- **Archivos:** `docs/dev/plans/artifacts/bnd-08-publish-checklist.md`
- **Acción:** `:18` afirma "paquete nunca publicado"; el 404 de `@0.5.0` es de esa versión. Corregir `:18` y agregar banner datado con el estado real (0.9.0 latest; 0.10.0 E404; 0.0.0-stage).
- **Verify:** `rg -n 'nunca se publicó|Estado 2026-12-17' docs/dev/plans/artifacts/bnd-08-publish-checklist.md`
- **Estado:** ✅ COMPLETED

### Step 6: `COMPARISON.md` — los 2 números medidos
- **Archivos:** `docs/user/COMPARISON.md`
- **Acción:** `:65` Recall@10 block 1 es 50K (0.9560), no 10K (10K = 0.9980, `BENCHMARKS.md:28-29`); `:150` `MAX_K = 10_000` (`src/config.rs:96`), consumido por Python `:26,63` y WASM `:55,75` (no `1_000` en `lib.rs:43`).
- **Verify:** `rg -n 'Recall@10 \(block 1\)|top_k.*maximum' docs/user/COMPARISON.md`
- **Estado:** ✅ COMPLETED

## Dependencias
- Wave 3 del plan: `FIND-409` cerró ADR-0030 (enmienda de workflows) antes de este carril.

## Verificación

```text
node scripts/docs/check-links.mjs  → exit 1 · GATING: 1 broken markdown link, AJENO:
                                     docs/dev/avance/activo/core-engine.md:2567 -> ../../tasks/FIND-917.md
                                     (archivo de otro carril, no tocado). Ninguno de mis 6 archivos aparece en BROKEN.
                                     El wikilink de ci-cd.md es pre-existente (budgeted, no gating): mi diff no agrega `[[`.
node scripts/docs/check-docs.mjs   → exit 1 · GATING: docs/dev/tasks/FIND-180.md description 407 chars
                                     (otro carril, untracked). FIND-981.md: 0 violaciones; orphan = reporting-only.
npx --no-install markdownlint-cli2 --config .github/markdownlint-cli2.yaml <7 archivos>
                                   → 0 issues (3 linted: ADR-0030, ADR-0045, COMPARISON; el resto lo ignora la config)
pwsh scripts/validate-docs-coverage.ps1
                                   → exit 1 por gaps pre-existentes (src/error.rs AdmissionRejected; skills mirror),
                                     ninguno de mis documentos.
```

Re-medición de la premisa al cerrar (H-02), sin red: `rg -n 'MAX_K' src/config.rs` → `:96 = 10_000` (idéntico) · `rg -n 'Recall@10 \(Block 1\)' docs/user/operations/BENCHMARKS.md` → `:28 | 50K` (idéntico) · `rg -n 'vantadb-node' docs/dev/workflow/PUBLISH.md` → `:544` `0.9.0`/`latest` (idéntico). `npm view ...` no se puede re-ejecutar (sin red); evidencia in-repo fechada 2026-12-04.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` despachado por el orquestador (agente distinto del autor, contexto fresco). Rondas sobre el commit `6fb1c1e9f` y su fix.
- **Premisa (H-07) — re-ejecutada:** `rg -n 'vantadb-node' docs/dev/workflow/PUBLISH.md` → `:544` («on npm since 2026-10-20 as `0.9.0` … `latest` = `0.9.0`») · `rg -n 'MAX_K' src/config.rs` → `:96 = 10_000` · `rg -n 'Recall@10 \(Block 1\)' docs/user/operations/BENCHMARKS.md` → `:28 | 50K`. `npm view ...` no re-ejecutable (sin red); evidencia in-repo fechada.
- **Ronda 1 (sobre `6fb1c1e9f`): CHANGES-REQUIRED** — 1 Required + 1 nit, ambos confirmados contra el repo:
  - **R1 (required) — canal de publicación inexistente.** `gate-docs-21.md:22` decía que `vantadb-node` publica por `release-npm-node.yml` (tags `node-v*`). Verificado: el workflow se borró en `5c4261cf7` (JS-01E), `git tag --list 'node-v*'` → 0, `release-npm.yml:6` declara el reemplazo, y `PUBLISH.md:386` dice que el npm name está deprecado y se distribuye dentro de `vantadb`. Corregido en `:22` y `:34`: «nombre npm deprecado (último publish `0.9.0`, 2026-10-20) que se distribuye dentro de `vantadb`, publicado por `release-npm.yml` en tags `v*`».
  - **N1 (nit) — numeración pre-enmienda.** La enmienda de ADR-0030 citaba `:85` y `:110`; con la enmienda insertada hoy son `:103` y `:128`. Corregido.
- **Ronda 2:** pendiente de re-review sobre el fix (este carril no puede re-despachar al revisor).
- **Enfoque:** errata/enmienda fechada en vez de reescribir ADRs; corrección de números contra la fuente canónica del repo.
- **Cómo se probó:** ver §Verificación (comandos y salidas arriba).
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas · sin «done» sin verificar · fallos ajenos reportados, no ocultados · sin supuestos propios presentados como evidencia · sin loops de retry · cada paso conectado al contrato.
- **Veredicto:** ronda 1: ❌ **changes-required** (aplicado exactamente); ronda 2: ⏳ **pendiente**.

## Notas
- Sin red en este carril: la re-verificación npm no se ejecuta; se usa evidencia in-repo fechada (2026-12-04) y se declara como tal.
- `Informe-Analisis-Completo.md:489` (el prompt dice `:485`, línea ya movida) sigue afirmando "nunca publicado": fuera de la zona exclusiva; `FIND-292` (mismo plan) posee ese snapshot fechado con política "nota fechada, sin reescribir el análisis".
- `vantadb-python/src/lib.rs:1521,1577` (docstrings stale `MAX_K (1000)`) no se tocan: el carril prohíbe cambiar código; queda como deuda/FIND candidata.
