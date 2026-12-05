---
title: "FIND-978 — los workflows de publish aceptaban tags pre-release"
kind: task
status: completed
description: "Un solo predicado de tag estable (misma propiedad que el gate de release-verify, FIND-262: sin sufijo pre-release) aplicado a los 5 lanes que publican a registro de produccion: un tag -rc/-beta/+build ya no publica nada."
tags: [vantadb, release, ci]
---

# FIND-978: ningún lane de producción publica desde un tag pre-release

## Metadata
- **Plan file:** [2026-12-04-correcciones-lote.md](../plans/2026-12-04-correcciones-lote.md)
- **Creado:** 2026-12-05 · **Ejecutado:** 2026-12-05
- **Tipo:** bug / CI (gate de release) · **Prioridad:** Alta
- **Estado:** ✅ COMPLETED
- **Medición:** `bash` con el predicado del guard sobre 13 refs → **5 PASS / 7 REFUSE / 1 PASS-sin-tag = 13**: PASS `v0.9.0`, `v0.10.0`, `adapters-v0.5.0`, `providers-v0.9.0`, `node-v0.10.0`; REFUSE `v0.10.0-rc.1`, `v1.0.0-beta.2`, `v0.9.0-alpha`, `v0.10.0+build.5`, `v0.10`, `v1`, `v1.0.0-rc.v2.3.4`; PASS`(no-tag)` `refs/heads/develop`. `actionlint` (todos los workflows) → exit 0.
- **Premisa:** **confirmada** — los 5 lanes que publican a un registro de producción aceptaban cualquier ref `refs/tags/v*`, así que un tag `-rc` publicaba la versión **estable** del manifiesto (la versión sale de `package.json`/`pyproject.toml`, no del tag).

## La fila del Backlog
> `FIND-978` · Alta · **los workflows de publish aceptan tags pre-release**
> `release-wheels.yml:181,269` · `release-adapters.yml:147` · `release-npm-*.yml`
> **Medición:** los 4 workflows usan `startsWith(github.ref, 'refs/tags/v')`; `v0.9.0-rc.1` es rechazado por el gate y aceptado por el publish.

## Premisa: re-medida, no heredada

Leídos los 5 workflows completos (no el resumen de la fila). Lo medido:

| Workflow | Predicado de publish (antes) | Publica a |
|---|---|---|
| `release-wheels.yml:181` | `startsWith(github.ref, 'refs/tags/v')` | PyPI producción |
| `release-wheels.yml:275` | idem (job `verify-pypi-install`, no publica) | — |
| `release-adapters.yml:147` | `v*` ‖ `adapters-v*` ‖ dispatch | PyPI producción |
| `release-providers.yml:194` | `v*` ‖ `providers-v*` ‖ dispatch | PyPI producción |
| `release-npm-node.yml:140` | `v*` ‖ `node-v*` ‖ dispatch | npm `latest` |
| `release-npm-wasm.yml:129,198` | `v*` ‖ dispatch | npm `latest` |

Ningún workflow tiene ya `push.tags` (`FIND-467`/`FIND-472`), así que un tag `-rc` llega por
`workflow_dispatch --ref <tag>` o por el fan-out de `release.yml`. La consecuencia que la fila
no decía y agrava el defecto: **la versión publicada no sale del tag**, sale del manifiesto
(`vantadb-node/package.json` = `0.10.0`, `[workspace.package] version` = `0.10.0`). Publicar
desde `v0.10.0-rc.1` no publica un rc: publica `0.10.0` estable en `latest`, antes de tiempo y
sin posibilidad de retirarlo del registro.

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.github/workflows/release.yml` (202 L) · `release-npm-node.yml` · `release-npm-wasm.yml` · `release-wheels.yml` · `release-adapters.yml` · `release-providers.yml` · `release-binaries.yml` · `release-verify.yml` · `vantadb-node/package.json` · `vantadb-node/index.cjs` (loader) · `scripts/docs/check-npm-versions.mjs` · `docs/dev/Backlog.md` (filas 977/978) · `docs/dev/plans/2026-12-04-correcciones-lote.md` (§ Hallazgos 977-981).
- **Archivos referenciados hacia dentro:** `.github/actions/rust-setup/action.yml` (patrón de composite action ya establecido en el repo — es la ruta que se reusa). Los 5 workflows no comparten steps: cada uno define sus propios `jobs:`.
- **Archivos que referencian a los editados:** `.github/workflows/release.yml:195-202` (fan-out por `gh workflow run`), `.githooks/pre-push` (actionlint si hay workflows en el diff), `docs/dev/workflow/PUBLISH.md` (runbook de publish/dispatch), `docs/dev/operations/CI_POLICY.md` (inventario de workflows).
- **Veredicto impacto:** **medio**. No hay consumidor de código; el contrato es *qué refs publican*. Se toca el gate, no los triggers: un dispatch sobre rama sigue publicando (lane manual legítima) y un dispatch sobre tag `-rc` pasa a fallar cerrado con `::error::`.

## Clasificación de tags (contrato exacto)

Predicado único, aplicado al tag **sin** el prefijo `refs/tags/`:

```
^[A-Za-z0-9-]*v[0-9]+\.[0-9]+\.[0-9]+$
```

| Tag | Veredicto | Motivo |
|---|---|---|
| `v0.9.0`, `v0.10.0` | **acepta** | versión estable de 3 partes |
| `adapters-v0.5.0`, `providers-v0.9.0`, `node-v0.10.0` | **acepta** | familia + versión estable |
| `v0.10.0-rc.1`, `v1.0.0-beta.2`, `v0.9.0-alpha` | **rechaza** | sufijo pre-release |
| `v0.10.0+build.5` | **rechaza** | metadata build (paridad con `release-verify.yml:79`) |
| `v0.10`, `v1` | **rechaza** | no es `X.Y.Z` |
| `v1.0.0-rc.v2.3.4` | **rechaza** | el prefijo de familia no puede contener `.`, así que el `vX.Y.Z` final no puede colgar de un identificador pre-release |
| ref que **no** es tag (`refs/heads/*`) | **deja pasar** | el lane manual por rama (`workflow_dispatch`) no se toca |

**Fuera del predicado, a propósito:** los lanes de **TestPyPI** (`publish-testpypi` en
`release-wheels.yml:153` y `release-adapters.yml:131`) siguen aceptando cualquier ref. Son el
único destino donde un `-rc` tiene sentido (ensayo del release) y no son un registro de
producción. Si el owner quiere rechazarlos también, es una línea más por lane: se reporta como
decisión, no se toma acá.

## Contrato
"`actionlint` pasa sobre los 5 workflows tocados (exit 0); el guard acepta los 5 tags estables del
table y rechaza los 7 no estables, verificado ejecutando el mismo bash del guard (12 refs con tag
+ 1 ref de rama = 13 casos, 0 discrepancias); ningún workflow se dispara (no hubo dispatch)."

## Steps

1. ✅ Re-verificar la premisa leyendo los 5 workflows y el gate `release-verify.yml:79`.
2. ✅ Escribir el predicado canónico una sola vez como composite action (`.github/actions/stable-tag-guard/`), reusando el patrón de `.github/actions/rust-setup/`.
3. ✅ Enchufarlo como primer step de los 6 jobs que publican a registro de producción; `checkout` donde el job no lo tenía (el job publicaba con artefactos descargados, nunca con el árbol).
4. ✅ `actionlint` sobre los 5 workflows. 0 errores.
5. ✅ Verificación del predicado: **13 refs** ejecutadas con el mismo bash (5 pass / 7 refuse / 1 no-tag).
6. ✅ Review P2-01 (`vanta-review`) → `changes-required`; aplicados el Critical (permiso `contents`) y los Required (Medición, sección de review, precisión del comentario). Ver § Review.
7. ✅ Escribir `Medición` y `Estado` propios. (Este archivo.)

## El set de tags que acepta el guard (exacto)

`^[A-Za-z0-9-]*v[0-9]+\.[0-9]+\.[0-9]+$` sobre el tag sin `refs/tags/` — es decir:
**cualquier prefijo de familia alfanumérico-con-guiones, seguido de `vX.Y.Z` y nada más.**

No es un set cerrado de cinco tags: `wasm-v0.10.0`, `py-v0.10.0`, `vantadb-node-v0.10.0`
también pasan. Eso es deliberado — **qué familia acepta cada lane lo decide el `if:` de ese job**
(`v*`, `adapters-v*`, `providers-v*`, `node-v*`); el guard sólo responde una pregunta: *¿este tag
tiene sufijo pre-release o build?* Ninguna forma que este repo pueda producir queda mal
clasificada: release-plz sólo emite `git_tag_name = "v{{ version }}"` (`release-plz.toml:15`) y
las familias son namespaces manuales documentados.

## Lo que NO se tocó (scope discipline)

- `release-wheels.yml:275` (`verify-pypi-install`, job en `:270`) conserva el predicado viejo: **no publica** y
  solo corre con `needs: publish-pypi` exitoso, que el guard ahora bloquea; es inalcanzable por
  un tag `-rc`. Cambiarlo sería un segundo mecanismo para una condición muerta.
- `release-binaries.yml` dispara con `release: published`, no con `refs/tags/v…`: publica
  assets en el Release, no en un registro. Una Release pre-release que adjunta binarios es el
  comportamiento esperado; fuera de la premisa de esta fila.
- `release.yml:195-202` (fan-out) — es `FIND-977`, no esta fila.
- Triggers (`on:`) de los 5 workflows: el defecto era el **gate de publish**, no el disparador.

## Adyacentes resueltos en la misma tanda (regla del owner: no diferir)

1. **`release-providers.yml` — permiso faltante (Critical del review).** El `checkout` que este
   cambio agregó al job `publish-pypi` no podía funcionar: el job declara
   `permissions: {id-token: write, attestations: write}` y **un job que declara `permissions:`
   deja el resto en `none`**; `actions/checkout` necesita `contents: read`. Sin el fix, ese lane
   de producción fallaba al 100% **antes** de llegar al guard — es decir, el fix no cubría nada y
   el lane quedaba muerto. Añadido `contents: read`.
2. **`release-wheels.yml` job `verify-pypi-install` — mismo defecto, preexistente.** Ese job ya
   hacía checkout con `permissions: {id-token: write, attestations: read}` (sin `contents`), o sea
   el checkout fallaba por la misma regla. Añadido `contents: read`. No lo introdujo este cambio;
   apareció al auditar el mismo invariante en los 6 jobs.
3. **`persist-credentials: false`** en los 3 checkouts que este cambio introduce: son jobs que
   sostienen `PYPI_TOKEN` + `id-token: write` y no hacen `git push`; no había razón para dejar una
   credencial persistida en `.git/config`. Precedente en el repo: `release.yml:37,99`.

## Review (GATE — agente distinto, P2-01)

- **Reviewer:** `vanta-review` (contexto fresco, sin acceso a mi razonamiento) · sesión `ses_db7fdf3d7ffend7ImCGD0DVrXd`.
- **Verdict inicial:** 🔴 `changes-required` — 1 Critical + 3 Required/Optional.
- **Disposición:**

| # | Finding | Sev | Disposición |
|---|---|---|---|
| 1 | `release-providers.yml` job con `permissions:` sin `contents` → checkout 403, el lane no publica **ni aplica el guard** | Critical | **corregido** (`contents: read`) |
| 2 | `FIND-978.md` sin sección de review; changeset untracked mezclado con otros carriles | Required | **sección escrita** (ésta); commit es acto del owner (H-03) |
| 3 | `Medición` irreproducible: 5+8+1=14 ≠ 13, y Step 5 decía 9 casos (4/5) | Required | **corregido** a 5+7+1=13 en ambos lugares |
| 4 | `action.yml` afirmaba "same predicate as release-verify.yml:79"; la real es `^v[0-9]+\.[0-9]+\.[0-9]+$` (v-only) → el guard es un superconjunto | Medium | **corregido**: el comentario ahora separa *propiedad* (sin sufijo) de *string*, y documenta el ancho del set (ver § El set de tags) |
| 5 | El guard no compara el tag contra el manifiesto: un tag estable mal puesto publicaría la versión del manifiesto | Medium | **no aplicado, declarado** — cubrirlo hoy exige un mapa familia→manifiesto (`Cargo.toml` / `providers/*/Cargo.toml` / `integrations/*/pyproject.toml` / `vantadb-node/package.json`); la alternativa que el reviewer señaló —un input `with: manifest: <path>` por job— evita el mapa pero agrega configuración por call site. Pertenece a la coherencia tag↔versión (`tests/version_coherence.rs:73-74` ya documenta un incidente de esta clase), no al guard de *forma*. **DEUDA.** |
| 6 | `persist-credentials` queda en `true` en los checkouts nuevos | Low | **corregido** en los 3 checkouts introducidos |
| 7 | `publish-mcp-registry.yml` es destino de producción sin guard | Low | **no aplicable hoy**: exige `confirm: PUBLISH` + approval y termina en `exit 1` (placeholder FIND-344); no alcanzable por tag |
| 8 | Sets extra aceptados (`wasm-v*`, `v00.10.0`) | Low | **documentado, no restringido**: ninguna forma es producible por este repo y la familia la decide el `if:` del job |

- **Re-verificación tras los fixes:** `actionlint` (21 workflows) exit 0; YAML parse OK en los 6
  archivos; auditoría por script de las *effective permissions* de los **17 jobs** con
  `actions/checkout` en los 5 workflows → 17/17 con `contents` (3 explícitas `write`, 2 explícitas
  `read`, 12 heredan el `contents: read` del workflow). 0 jobs con riesgo de 403.

### Verdict final

**Ronda 2 (`changes-required`, sólo en lo formal):** cero findings de código — *"No code finding
remains. The Critical is genuinely fixed and I re-verified it mechanically."* Los dos ítems que
quedaban abiertos eran de registro, no de código: (a) esta sección, que el task file citaba sin
existir; (b) el set de commit (ver checklist abajo, acto del owner). El predicado se re-ejecutó
**sobre el cuerpo extraído de `action.yml`** (no una copia) contra 21 refs → 0 discrepancias.

**Ronda 3 — ✅ APPROVE.** Línea literal del reviewer (`ses_db7fdf3d7ffend7ImCGD0DVrXd`):
*"approve — código y registro correctos: permisos 17/17, predicado 5/7/1, actionlint 0; falta el
dispatch real."* El único límite que queda es el declarado arriba: ningún workflow se ejecutó, así
que la semántica de permisos está verificada contra la spec de GitHub, no contra una corrida.

**Límite declarado de la evidencia (no se ejecutó ningún workflow):** la auditoría de permisos se
apoya en la semántica documentada por GitHub (*"If you specify the access for any of these
permissions, all of those that are not specified are set to `none`"*) más el requisito documentado
de `actions/checkout` (`contents: read`), **no en una corrida observada** — que es exactamente la
clase de gap que dejó pasar el Critical original. El cierre definitivo es el primer dispatch real:
`gh workflow run release-providers.yml -f publish_pypi=false` sobre `develop` (checkout + guard
deben pasar, sin publicar).

### Checklist pre-commit (el commit es acto del owner, H-03)

- [ ] Incluir `.github/actions/stable-tag-guard/` **en el mismo commit** que los 5 workflows: sin la
      action, los 5 lanes fallan cerrado y toda publicación queda caída.
- [ ] Dejar fuera del commit `ci-rust.yml`, `embeddings/*`, `src/sdk/search/*`,
      `docs/dev/operations/CI_POLICY.md` (lanes FIND-1005/1007/1015).
- [ ] `release-npm-node.yml` contiene **dos** cambios de tareas distintas en el mismo job
      (`:154` guard de FIND-978 · `:181-201` interlock de FIND-977): commitearlos juntos o separar
      con hunk staging. El guard corre antes, así que ambos conviven sin interferirse.
