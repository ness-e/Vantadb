---
title: "FIND-474: el runbook afirmaba que vantadb-node nunca se publicó; la medición dice 0.9.0 desde 2026-10-20"
kind: task
status: completed
description: "Hasta FIND-474 el runbook daba `vantadb-node` por inexistente. Medido contra npm el 2026-12-04: publicado (0.9.0, 2026-10-20, latest=0.9.0). La afirmación se reemplazó por el estado medido con su comando, y se escribió lo que sí falta: el placeholder 0.0.0-stage (FIND-454) y la republicación del tren 0.10.0."
---

# FIND-474: estado real de `vantadb-node` en el runbook de publish

## Metadata

- **Fuente:** fila `FIND-474` de `docs/dev/plans/2026-12-04-correcciones-lote.md:120` (docs · Media) · origen auditoría profunda v0.9.0 (2026-10-20), subagente S1 (`docs/dev/reviews/audit-subagent-s1-ci-release-20261020-033416.md:59`)
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟡 Media
- **Tipo:** documentación (runbook + comentario de cabecera de script) — sin código ejecutable
- **Creado:** 2026-12-04
- **Estado:** ✅ COMPLETED
- **Medición:** `npm view vantadb-node version dist-tags --json` → `{"version":"0.9.0","dist-tags":{"latest":"0.9.0"}}` (exit 0) · `npm view vantadb-node time --json` → `created 2026-10-20T07:18:32.983Z`, `0.0.0-stage 2026-10-20T07:18:32.983Z`, `0.9.0 2026-10-20T07:20:44.367Z` · `git for-each-ref refs/tags/v0.9.0 --format="%(creatordate:iso8601)"` → `2026-10-20 02:24:19 -0400` (mismo día, 06:24Z) · `npm view vantadb-node@0.10.0 version` → **E404** (exit 1) mientras `vantadb-node/package.json` dice `0.10.0` · `git tag --list "v0.10*"` → vacío · `.github/workflows/release-npm-node.yml:5-11` → único trigger de publish `workflow_dispatch` (`publish` default `true`) · `.github/workflows/release.yml:198` → dispatch del fan-out **comentado**. **Premisa "nunca publicado": refutada.**
- **Archivos tocados:** `docs/dev/workflow/PUBLISH.md`, `scripts/verify-release.ps1` (solo el bloque de comentario de cabecera, sin tocar lógica), `docs/dev/tasks/FIND-474.md`
- **SDP:** `campaign_detect_task_type` → `docs` (Documentation) · `campaign_discover_skills_v2 phase=BUILD` → base `campaign-executor`/`progreso` (auto) + pins `ci-cd-and-automation`, `git-workflow-and-versioning` + `writing-guidelines`. Cargadas: `documentation-skill` (obligatoria, `docs/**`), `ci-cd-and-automation`, `git-workflow-and-versioning`. Descartadas por no aplicar a una corrección documental: `test-driven-development`, `incremental-implementation`, `writing-plans`.

## Búsqueda de código

`codegraph_codegraph_explore` no cubre `.md`/`.ps1` (el grafo indexa Rust): el blast radius se levantó con `rg` sobre `docs/`, `scripts/` y `release-manifest.json`, más lectura completa de `docs/dev/workflow/PUBLISH.md` (540 líneas) y `scripts/verify-release.ps1` (228 líneas).

## Impacto mapeado (Regla 0)

- **Leído completo:** `docs/dev/workflow/PUBLISH.md` (540 L), `scripts/verify-release.ps1` (228 L), `release-manifest.json` (94 L, solo lectura — zona prohibida), fila del plan y fila del Backlog.
- **Referencias hacia dentro (quién lee los pasajes):** `PUBLISH.md` es el runbook pre-release citado desde `AGENTS.md` § «Release: 7 trampas», `docs/index.md`, `llms.txt`, `docs/api/SURFACE_MANIFEST.md`, `docs/dev/workflow/TOKEN-ROTATION.md`, `docs/dev/plans/backlog-release-v0.10.0.md` y `scripts/docs/gen-surface-manifest.mjs`. `verify-release.ps1` lo invocan `.github/workflows/release-verify.yml:46`, `release-manifest.json:2`, `docs/dev/workflow/TOKEN-ROTATION.md`, `justfile` y el propio `PUBLISH.md` (paso 8 y §Post-release verification).
- **Referencias hacia fuera:** ninguno de los dos documentos genera artefactos; el script depende de `release-manifest.json` como fuente única de expectativas (`FIND-342`). **No se tocó el manifiesto** (otro carril) ni la lógica del script (`FIND-261`, cerrada hoy en `76ed70e73`).
- **Veredicto:** cambio de contenido editorial en dos pasajes + alta de este task file. No altera contrato de salida del script (exit codes `0/1/2`, prefijos `OK`/`FAIL`/`SKIP`), ni firmas, ni el manifiesto. Ninguna afirmación nueva queda sin comando que la sostenga.

## Premisa re-medida en `HEAD` (H-02)

La fila cita cuatro pasajes. En `HEAD` (`develop`, `2026-12-04`) **dos de los cuatro ya no contienen la afirmación** — el commit de restauración `19f759980` trajo una versión parcialmente corregida — así que la premisa se sostiene solo donde se midió:

| Pasaje citado por la fila | Qué decía en `HEAD` **antes** de este cambio | Veredicto |
|---|---|---|
| `PUBLISH.md:97` | «A release is **not complete when published** … (assets + registries + smoke)» — sobre el gate, no sobre `vantadb-node` | **estale**: el número de línea se movió; la afirmación murió con la reescritura del 0.9.0 |
| `PUBLISH.md:225` | «## Orden del bump npm y sincronización multi-manifiesto …» — encabezado; el cuerpo ya dice «publicado en npm desde v0.9.0» (`:255`) | **estale**: ya corregido |
| `PUBLISH.md:372` | «Review triggers: v1.0.0 · **first `vantadb-node` npm publish** · …» — lista como evento **futuro** algo que ocurrió el 2026-10-20 | **confirmada** |
| `PUBLISH.md:540` | fila de la tabla de gaps: columna «Gap» = «`vantadb-node` **not on npm**», columna «Status» = «Published since v0.9.0» | **confirmada** (fila autocontradictoria: el lector se queda con el «not on npm») |
| `verify-release.ps1:17-20` (la fila dice `:17`) | «Known gaps: … `vantadb-node` **was never published to npm** — not checked» | **confirmada** — y falsa dos veces: está publicado **y** sí se verifica (`registries` del manifiesto, `release-manifest.json:80-82`) |

**Medición que tumba la afirmación:** `npm view vantadb-node version dist-tags --json` → `{"version":"0.9.0","dist-tags":{"latest":"0.9.0"}}`; `vantadb-node time` fecha el primer evento de publish en **2026-10-20T07:18:32Z** (`0.0.0-stage`, el placeholder del staging) y la primera versión estable `0.9.0` en **07:20:44Z**. El tag del núcleo se congeló el mismo día: `git for-each-ref refs/tags/v0.9.0 --format="%(creatordate:iso8601)"` → `2026-10-20 02:24:19 -0400` (= `06:24:19Z`, ~56 min antes del publish). El workflow `release-npm-node.yml` existe y corre `npm publish` (`:230`); su único trigger de publicación es `workflow_dispatch` con `publish` por defecto `true` (`:5-11`), y la condición del job acepta `refs/tags/v*`, `refs/tags/node-v*` o el dispatch (`:139-142`).

**Corolario que el runbook no decía:** el workspace está en `0.10.0` (`vantadb-node/package.json:3`) y npm en `0.9.0`; `npm view vantadb-node@0.10.0 version` → `E404` y no hay tag `v0.10.0`. O sea: el paquete **no** se republica solo con el tren del núcleo — el dispatch del fan-out está **comentado** en `release.yml:198-200` y el lane solo corre a mano — así que si el release driver no despacha `release-npm-node.yml` con el tag, el check de registros de `verify-release.ps1` falla en ese canal.

## Fix (4 cambios, todos con la medición pegada)

1. **`scripts/verify-release.ps1:17-26`** — el bullet falso se reemplaza por la medición + comando + fecha, y se dice explícitamente que el paquete **sí** se verifica (entrada `registries` del manifiesto) y **cómo** se publica (lane manual, dispatch del fan-out comentado). Sin tocar una línea de lógica (`FIND-261`).
2. **`PUBLISH.md` §npm Node** — bloque «Measured state of the package (2026-12-04)» con la salida de `npm view` verbatim y los dos pendientes reales: el placeholder `0.0.0-stage` (`FIND-454`) y la republicación manual del tren `0.10.0` (comando exacto, `release.yml:198`, `release-npm-node.yml:9`).
3. **`PUBLISH.md:403` + `:575`** — el trigger «first `vantadb-node` npm publish» pasa a «any `vantadb-node` channel change (npm since 2026-10-20)», y la fila de gaps deja de afirmar «not on npm»: queda como gap histórico pre-0.9.0 con la evidencia y el residual (`FIND-454`); el encabezado de la tabla pasa a «verified 2026-10-04, re-measured 2026-12-04».
4. **`PUBLISH.md` §Post-release verification** — la frase que enumera **qué** verifica el script omitía `vantadb-node` y afirmaba «2 binary assets» cuando el manifiesto declara 5 binarios: ahora remite a `github.binaries` / `github.wheels.platforms` / `registries` del manifiesto en vez de copiar conteos que derivan.

## Fuera de zona — deuda declarada (no tocado)

La misma afirmación sobrevive en otros documentos. No se corrigen acá (zona prohibida por el contrato de la tarea); quedan registrados para el carril que corresponda:

| Archivo | Qué dice | Por qué no se toca acá |
|---|---|---|
| `docs/dev/workflow/gate-docs-21.md:22` | «`vantadb-node/package.json` (excepción **never-published**)» | fuera de zona; describe un gate, no el runbook |
| `docs/dev/architecture/adr/ADR-0045-naming-freeze.md:40,125,136` · `ADR-0030-brand-identity-naming-convention.md:34,40` | «npm **404 — nunca publicado**» | ADR aceptado = **inmutable**; el error es de fecha, se corrige con un ADR nuevo o una nota de supersesión, no editando el cuerpo |
| `docs/dev/avance/activo/ci-cd.md:476` | «`vantadb-node` (nunca publicado; EST-11)» | fuera de zona (registro de avance) |
| `docs/dev/strategy/VantaDB-Informe-Analisis-Completo.md:485` | «npm `vantadb-node` ❌ nunca publicado (404)» | fuera de zona (informe fechado) |
| `docs/dev/plans/artifacts/bnd-08-publish-checklist.md:18` | «paquete nunca publicado, versión libre» | artefacto histórico de plan |

`docs/wiki/api/node.md:14` ya está correcto (publicado 0.9.0, verificado 2026-11-06) — sirve de precedente de redacción.

## Steps

- ✅ **S1 — Medir el estado real antes de escribir.** `npm view vantadb-node version dist-tags --json`, `npm view vantadb-node time --json`, `npm view vantadb-node@0.10.0 version`, `git tag --list "v0.10*"`, `git for-each-ref refs/tags/v0.9.0`, `vantadb-node/package.json:3`, `release-npm-node.yml:5-11,139-142,230`, `release.yml:198`.
- ✅ **S2 — Re-medir la premisa en `HEAD`.** Tabla de arriba: 2 de 4 pasajes estale, 3 afirmaciones vivas (incluida `:540`).
- ✅ **S3 — Corregir `verify-release.ps1` (solo cabecera).** Comentario con comando, fecha y la razón por la que **sí** se verifica.
- ✅ **S4 — Corregir `PUBLISH.md`.** Bloque de estado medido en §npm Node + trigger `:403` + fila de gaps `:575` + §Post-release verification remitida al manifiesto.
- ✅ **S5 — Verificación documental.** `node scripts/docs/check-links.mjs`, `node scripts/docs/check-docs.mjs`.
- ✅ **S6 — Review P2-01** delegado a `vanta-review` (agente distinto del autor): **ronda 1 = changes-required** (R1 mecanismo de publicación falso en 3 sitios; R2 gate de review sin registrar; R3 «same day as core release» sin medición; O1 «2 binary assets» vs 5 del manifiesto; O2 conteos copiados; O3 fecha del encabezado; O4 redacción del namespace).
- ✅ **S7 — Corregir la ronda 1 y re-review.** Mecanismo reescrito a «lane manual, dispatch del fan-out comentado en `release.yml:198`»; medición del tag `v0.9.0` pegada; §Post-release verification remitida a `github.binaries`/`github.wheels.platforms`/`registries`; encabezado de gaps refechado; namespace del bullet aclarado. Veredicto final en §Review.

## Verificación

```text
node scripts/docs/check-links.mjs   → exit 0 · 0 broken markdown links (1 wikilink budgeted, histórico: docs/dev/avance/historial/snapshot-2026-08-03.md)
node scripts/docs/check-docs.mjs    → exit 1 · GATING: schema=1, y la violación NO es de este cambio:
                                      docs/dev/tasks/FIND-245.md description 401 chars (fichero de otro carril, untracked)
                                      Baseline sin FIND-474.md: schema=1 idéntico → pre-existente, no introducido acá.
                                      Este task file: 0 violaciones de schema; orphans=4 es reporting-only (STRICT off).
```

Re-medición de la premisa al cerrar (H-02): `npm view vantadb-node version dist-tags --json` → `{"version":"0.9.0","dist-tags":{"latest":"0.9.0"}}` — **sin cambio** respecto de la medición de discovery.

## Review (P2-01)

- **Revisor:** `vanta-review` (agente distinto del autor, contexto fresco; `subagent` session `ses_dbbc765c0ffe48ew0sdk7an1PB`).
- **Enfoque:** adversarial P2-01, tier **Fast** (paths `docs/dev/**` + `scripts/**` — ningún glob adversarial de `pipeline-full.md` §Cierre). Dos rondas sobre el working tree: ronda 1 → `changes-required`, ronda 2 → `approve`.
- **Ronda 1 — hallazgos y resolución:**
  - **R1 (required) — mecanismo de publicación falso en 3 sitios.** Yo había heredado del `_comment` del manifiesto que el paquete «se republica con el tren del núcleo». El revisor lo tumbó con el workflow real: `release-npm-node.yml:3-20` solo tiene `workflow_dispatch` + `pull_request`, y el dispatch del fan-out está **comentado** en `release.yml:198`. Reescrito en `PUBLISH.md:247-253`, `verify-release.ps1:21-27` y este task file: el lane es manual y el driver debe correr `gh workflow run release-npm-node.yml -R ness-e/Vantadb --ref <tag> -f publish=true`.
  - **R2 (required) — gate P2-01 sin registrar** mientras el frontmatter ya decía `completed`. Cerrado con esta sección y el veredicto textual de la ronda 2.
  - **R3 (required) — «same day as the core release» sin medición.** Cerrado: `git for-each-ref refs/tags/v0.9.0` → `2026-10-20 02:24:19 -0400` (= 06:24Z, ~56 min antes del publish de `0.9.0`), pegado en `Medición:` y ahora también en el comentario del script.
  - **O1/O2 — conteos copiados** («2 binary assets» vs los 5 del manifiesto; «7 adapters / 3 providers»). Cerrado: `PUBLISH.md:530-534` remite a `github.binaries` / `github.wheels.platforms` / `registries` y dice que la página no los enumera.
  - **O3 — encabezado «verified 2026-10-04» con filas medidas el 2026-12-04.** Cerrado: `PUBLISH.md:569`.
  - **O4 — redacción del namespace** que invitaba a confusión con el `if:` del job. Cerrado: `PUBLISH.md:222-224`.
  - **Nits** (3 cambios vs 4, cita del default `publish`, «primer publish» vs primer evento del registro): corregidos.
- **Cómo se probó (comandos que corrí yo y re-ejecutó el revisor):** `npm view vantadb-node version dist-tags --json` → `{"version":"0.9.0","dist-tags":{"latest":"0.9.0"}}` · `npm view vantadb-node time --json` → `0.0.0-stage 2026-10-20T07:18:32.983Z`, `0.9.0 2026-10-20T07:20:44.367Z` · `npm view vantadb-node@0.10.0 version` → `E404` · `git for-each-ref refs/tags/v0.9.0` → `2026-10-20 02:24:19 -0400` · `rg -n "release-npm-node" .github/workflows/release.yml` → `:198` comentado · `rg -n "never published|nunca publicado|not on npm" docs/dev/workflow/PUBLISH.md scripts/verify-release.ps1` → solo la fila histórica de `:575` · diff del script filtrado por líneas no-`#` → vacío (solo comentario) · `node scripts/docs/check-links.mjs` → exit 0 · `node scripts/docs/check-docs.mjs` → `schema=1`, única violación `docs/dev/tasks/FIND-245.md` (ajena y pre-existente).
- **Veredicto:** **APPROVE** (ronda 2, textual: «**VEREDICTO: approve**», sin Critical ni Required).
- **Nota de transparencia:** tras el `approve` apliqué dos hallazgos que el propio revisor marcó como *optional/nit* y que no introducen afirmaciones nuevas — `-R ness-e/Vantadb` en el comando de `PUBLISH.md:250` (el `${{ github.repository }}` era sintaxis de Actions, no de shell) y la línea `git for-each-ref` en el comentario del script. El snapshot aprobado difiere solo en esas dos líneas.
