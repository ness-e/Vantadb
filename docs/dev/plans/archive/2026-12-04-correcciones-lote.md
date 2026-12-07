---
title: "Plan de ejecución: lote de 74 correcciones del Backlog"
kind: plan
status: archived
description: "Las 74 filas clasificadas como corrección, agrupadas por área y ordenadas para ejecución por waves. El primer paso de cada tarea es re-verificar su premisa contra HEAD; ninguna se arregla sin eso."
tags: [vantadb, plan, backlog, correcciones]
---

# Plan de ejecución: lote de 74 correcciones

> **Campaign ID:** 2cf3b2fa-262c-403b-a88a-789562e673a2
> **Inicio:** 2026-12-04
> **Estado:** ✅ ARCHIVADO (2026-12-07) — ver §Decisiones de cierre
> **Fuente:** `docs/dev/Backlog.md` — las 74 filas clasificadas como corrección el 2026-12-04

## Resumen

| DO | RETIRADAS |
|----|-----------|
| 73 | 1 |

**Retiradas (2):**

- `FIND-486` — su premisa murió con el directorio `feature-freez/` (ver tabla de Wave 0).
- `FIND-950` — **refutada**: `git log -S'update-homebrew-formula' -- Formula/README.md` devuelve 0 commits; la referencia colgante nunca existió en ese fichero. Evidencia en [FIND-950](../tasks/FIND-950.md).

**Regla del lote:** **todas se ejecutan** en waves, pero ninguna se implementa sin
re-verificar antes su premisa contra `HEAD` (el gate 1 del triage: *bug ya
inexistente → SKIP*). 70 de las 74 citan un fichero que existe; eso prueba que
el path es real, **no** que el defecto siga vivo. Cada wave cierra con un
checkpoint de `cargo nextest run --profile audit --workspace --build-jobs 2`
y con commit local por `dev-tools/git-commit-isolated.ps1`.

**Cupos (canónico, `pipeline-run.md` §7.c):** ≤2 carriles Rust en paralelo,
≤1 escritor del Backlog, ≤1 committer por ventana. Es lo que se agotó el
2026-11-26: el índice de git, no la RAM.

## core (`src/`) — 43 tareas

| ID | Sev | Hallazgo | Esfuerzo | Primera acción |
|---|---|---|---|---|
| `FIND-672` | Media | Brecha de latencia puntual frente a `sqlite-vec` (§24) y de `-2.2 pp` nDCG@10 híbrido en BEIR SciFact por toke | 2-3d | re-verificar premisa en `HEAD` |

## modules & bindings — 17 tareas

| ID | Sev | Hallazgo | Esfuerzo | Primera acción |
|---|---|---|---|---|
| `FIND-299` | Media | MGR-22 restante v1: tree-sitter multi-idioma + watcher `code_watch` + scene repo-map + ranking (slice v0 `code | 1-2sem | re-verificar premisa en `HEAD` |
| `FIND-332` | Media | Bootstrap `vanta-memory` en crates.io post-0.9.0 (spec → primer publish → TP → quitar hold) | 1d | re-verificar premisa en `HEAD` |
| `FIND-727` | Media | Test flaky bajo carga: `mcp_init::tests::test_brain_profile_degraded_warning_on_probe_timeout` rompe el baseli | 2-3h | re-verificar premisa en `HEAD` |
| `JS-01` | Media | Unificar distribución JS/TS en un único paquete público `vantadb` | 2-4sem | re-verificar premisa en `HEAD` |
| `FIND-454` | Baja | npm `vantadb-node` expone `0.0.0-stage` como version placeholder en el dist-tag | 1h | re-verificar premisa en `HEAD` |

## CI, release & packaging — 5 tareas

| ID | Sev | Hallazgo | Esfuerzo | Primera acción |
|---|---|---|---|---|

## docs — 4 tareas

| ID | Sev | Hallazgo | Esfuerzo | Primera acción |
|---|---|---|---|---|

## otros — 4 tareas

| ID | Sev | Hallazgo | Esfuerzo | Primera acción |
|---|---|---|---|---|

## Wave 0 — resuelta el 2026-12-04 (4 premisas dudosas)

| ID | Verificación | Veredicto |
|---|---|---|

## Orden de waves

1. ~~**Wave 0** — las 4 premisas dudosas~~ ✅ cerrada (1 SKIP, 3 DO).
2. **Wave 1** — `core (src/)` con severidad Media, ≤2 en paralelo.
3. **Wave 2** — `modules & bindings`.
4. **Wave 3** — `CI, release & packaging`.
5. **Wave 4** — `docs` y `otros`.

Cada wave: re-verificar → arreglar → `campaign_verify_cmd` → commit local →
`skill progreso`. Al cerrar la wave, checkpoint de suite completa.

## Completadas

> Formato bloque del parser (`### Task N: ID` + `- **Estado:**`) porque la tabla de
> tareas no lleva columna `Estado`: con 6 columnas el gate `H-02` la trata como tabla
> de *claims* y exige `Medición:` en cada fila. El estado vive aquí y la evidencia en
> `docs/dev/tasks/<ID>.md`.

### Task 1: FIND-179 - el probe no distingue modelo ausente de modelo inutilizable

- **Estado:** ✅ COMPLETED
- **Contrato:** `cargo nextest run --profile audit -p vantadb --features embed-local -E 'test(llm) or test(embedding) or test(f100) or test(f414)' --build-jobs 2` → 58/58
- **Commit:** `fba15a545`
- **Review:** `vanta-review` — ronda 1 changes-required (4 must + 4 low), ronda 2 approve
- **Task file:** [FIND-179](../tasks/FIND-179.md)
- **Deuda declarada:** ONNX de tamaño plausible con cuerpo corrupto sigue `Ready` hasta la primera inferencia (exige inferencia real, vetada por `FIND-706`); el slot de fallo es de una entrada.

## Requieren Gate D — decisión de diseño antes de codificar (1)

> No son ejecutables por un agente: cambian contrato público. Necesitan ADR del
> owner, no un fix.

| ID | Por qué no entra a una wave |
|---|---|
| `FIND-180` | `$or` no representable: exige un modelo de filtros anidado (`$and`/`$or`) en el core + paridad en Py/TS/Node + tests espejo. Es capacidad nueva, no un defecto. |

**`FIND-183` queda PENDIENTE con una condición:** `src/sdk/search/page.rs:18`
**documenta** que la reanudación es *"best-effort, not a snapshot"*. Si el fix es
deduplicar por id entre páginas sin prometer snapshot, es corrección y entra a una
wave; si exige snapshot del result-set, es rediseño y pasa a esta tabla.

### Task 2: FIND-210 - el simbolo muerto que no se puede borrar todavia

- **Estado:** ✅ COMPLETED
- **Contrato:** `cargo nextest run --profile audit -p vantadb -E 'test(confidence)' --build-jobs 2` → 27/27 · `git diff --stat -- tests/api/` → vacío
- **Commit:** `7bff912b0`
- **Review:** `vanta-review` — 3 rondas (changes-required → approve → approve)
- **Task file:** [FIND-210](../tasks/FIND-210.md)
- **Gate D respondido:** borrar era breaking (API pública en el golden, `production-ready`); se eligió deprecar con ventana v0.10.0 → v0.11.0 + gate de superficie.
- **Deuda:** borrado físico agendado a v0.11.0; `compute_confidence_friction` tampoco tiene caller de producción.

### Task 3: FIND-202 - COMPARISON afirmaba cosas que su fuente desmiente

- **Estado:** ✅ COMPLETED
- **Zona:** `docs/user/COMPARISON.md`
- **Contrato:** `rg -n 'FROZEN|57 ms @10k|FND-10\.md' docs/user/COMPARISON.md` → 3 hits → 0
- **Commit:** `99258b2b2`
- **Review:** `vanta-review` — APPROVE (0 fixes)
- **Task file:** [FIND-202](../tasks/FIND-202.md)
- **Qué se arregló:** Retirados 3 claims sin fuente (57 ms @10k inexistente en §11, banner FROZEN ya retirado, rutas muertas a `FND-10.md`); la tabla §2.2 quedó intacta porque ya coincidía byte a byte.
- **Deuda:** `FIND-1000` propuesta (`MAX_K` 1_000 vs 10_000) y `FIND-1001` (Recall@10 etiquetado 10K cuando `BENCHMARKS.md:28` dice 50K).

### Task 4: FIND-479 - el bump de version escribia en el paquete equivocado

- **Estado:** ✅ COMPLETED
- **Zona:** `scripts/docs/sync-workspace-version.mjs`
- **Contrato:** `node scripts/docs/sync-workspace-version.mjs --self-test` → 15/18 (RED) → 18/18
- **Commit:** `e60fa4a2d`
- **Review:** `vanta-review` — approve (reprodujo el RED por su cuenta)
- **Task file:** [FIND-479](../tasks/FIND-479.md)
- **Qué se arregló:** Identidad por clave (`version` raiz + `packages[""]`) en vez de por orden de aparicion. Sobre el lock real de 111 KB, HEAD escribia `9.9.9` en `packages["../vantadb-node"]` y dejaba la raiz en `0.10.0`. La fila citaba `:184-192`; el codigo estaba en `:223-231`.
- **Deuda:** Drift real: `vantadb-ts/package-lock.json` declara `../vantadb-node` = 0.9.0 con el paquete en 0.10.0, y `--check` sale verde porque solo audita raiz + `packages[""]`.

### Task 5: FIND-262 - el gate de release aceptaba pre-releases

- **Estado:** ✅ COMPLETED
- **Zona:** `.github/workflows/release-verify.yml`
- **Contrato:** harness que extrae el `run:` del propio YAML: HEAD acepta 3/5 tags invalidos → 5/5 correctos
- **Commit:** `9fe954092`
- **Review:** `vanta-review` — CHANGES-REQUIRED → APPROVE
- **Task file:** [FIND-262](../tasks/FIND-262.md)
- **Qué se arregló:** El `*` final del glob no estaba anclado y absorbia `-rc.1`. Sustituido por ERE anclada; el revisor añadio `shell: bash` explicito porque `[[ =~ ]]` en `sh` fallaria en runtime y en silencio.
- **Deuda:** Los workflows de publish siguen disparando con `startsWith(github.ref,'refs/tags/v')`: el gate rechaza y el publish arranca igual.

### Task 6: FIND-261 - verify-release certificaba un release sin verificar nada

- **Estado:** ✅ COMPLETED
- **Zona:** `scripts/verify-release.ps1`
- **Contrato:** `-FixtureAssets x -ManifestPath <listas vacias>` → antes exit 0 `ALL GREEN` (0 checks) → despues exit 1 con 3 FAIL
- **Commit:** `76ed70e73`
- **Review:** `vanta-review` — changes-required (3 Required) → APPROVE
- **Task file:** [FIND-261](../tasks/FIND-261.md)
- **Qué se arregló:** La fila estaba **refutada** (la rama `else` existia desde `82d518acb`): el fail-open real era la agregacion — manifiesto con listas vacias = cero verificaciones y `ALL GREEN`. Tres guardas fail-closed + 2 seams de test. Camino real identico: `-Tag v0.9.0` → 29 OK.
- **Deuda:** La seccion de assets compara la **presencia** de los 5 `.sha256`, no su contenido (el contenido solo se compara para la plataforma del runner en `-Smoke`).


### FIND-480 - docs(manifest): documenta que vantadb-wasm no se publica en crates.io

- **Estado:** ✅ COMPLETED
- **Zona:** `release-manifest.json`
- **Commit:** `4c37f0f7a`
- **Task file:** [FIND-480](../tasks/FIND-480.md)

### FIND-474 - docs(publish): el runbook refleja el estado real de vantadb-node

- **Estado:** ✅ COMPLETED
- **Zona:** `docs/dev/workflow/PUBLISH.md`
- **Commit:** `287d56553`
- **Task file:** [FIND-474](../tasks/FIND-474.md)

### FIND-245 - fix(memory): delete condicional en purge_expired

- **Estado:** ✅ COMPLETED
- **Zona:** `src/sdk/api/memory.rs`
- **Commit:** `37d8a9396 + 9cb6b402c`
- **Task file:** [FIND-245](../tasks/FIND-245.md)

### FIND-286 - feat!(memory): RecallConfig expone y aplica los 4 filtros

- **Estado:** ✅ COMPLETED
- **Zona:** `vanta-memory/src/core/hooks/auto_recall.rs`
- **Commit:** `78de05008`
- **Task file:** [FIND-286](../tasks/FIND-286.md)

### FIND-398 - docs(manifest): .opencode es repo separado, no submodule

- **Estado:** ✅ COMPLETED
- **Zona:** `.opencode/SKILLS-MANIFEST.md`
- **Commit:** `7971be0c0`
- **Task file:** [FIND-398](../tasks/FIND-398.md)

### FIND-912 - fix(bench): el reporte local se explica solo

- **Estado:** ✅ COMPLETED
- **Zona:** `benchmarks/vantadb_local_bench.py`
- **Commit:** `68f15efcf`
- **Task file:** [FIND-912](../tasks/FIND-912.md)

### FIND-209 - fix(tui): 'no data' en vez de un 0 que parece medicion

- **Estado:** ✅ COMPLETED
- **Zona:** `src/tui/monitor.rs`
- **Commit:** `82bea8bfc`
- **Task file:** [FIND-209](../tasks/FIND-209.md)

### FIND-495 - fix!(index): IvfIndex::build recibe la dimension declarada

- **Estado:** ✅ COMPLETED
- **Zona:** `src/index/ivf.rs`
- **Commit:** `b7fcfe1df`
- **Task file:** [FIND-495](../tasks/FIND-495.md)

### FIND-168 - fix(mcp): el estado no se escribe sin token y el rechazo no muta el plan

- **Estado:** ✅ COMPLETED
- **Zona:** `.opencode/task-system/mcp/campaign-server.mjs`
- **Commit:** `dcd4748aa`
- **Task file:** [FIND-168](../tasks/FIND-168.md)

### FIND-566 - fix(executor): las lecturas respetan la presion de memoria real

- **Estado:** ✅ COMPLETED
- **Zona:** `src/executor.rs`
- **Commit:** `50db060d6`
- **Task file:** [FIND-566](../tasks/FIND-566.md)


### FIND-568 - fix(iql): ausente, Null y tipo-incompatible unificados a 3VL en `compare_values`

- **Estado:** ✅ COMPLETED
- **Zona:** `src/physical_plan/filter.rs, src/physical_plan/join.rs`
- **Contrato:** `test(physical_plan)` ⊂ 129/129
- **Commit:** `0c1b04466`
- **Task file:** [FIND-568](../tasks/FIND-568.md)

### FIND-569 - feat!(iql): `WITH TEMPERATURE` ya no es un no-op silencioso — el governor reporta si aplico algo

- **Estado:** ✅ COMPLETED
- **Zona:** `src/governor.rs, src/executor.rs`
- **Contrato:** 129/129 + golden public_api PASS
- **Commit:** `0c1b04466`
- **Task file:** [FIND-569](../tasks/FIND-569.md)

### FIND-570 - fix(iql): la fila agregada usa `SYNTHETIC_ROW_ID = u128::MAX`, reservado en las dos puertas de escritura

- **Estado:** ✅ COMPLETED
- **Zona:** `src/physical_plan/aggregate.rs, src/sdk/api/graph.rs`
- **Contrato:** `test(aggregate)` ⊂ 129/129
- **Commit:** `0c1b04466`
- **Task file:** [FIND-570](../tasks/FIND-570.md)

### FIND-527 - fix(iql): `PROFILE candidate_k` fija la ventana ANN (elevada a LIMIT, capeada a 4096)

- **Estado:** ✅ COMPLETED
- **Zona:** `src/planner.rs`
- **Contrato:** `test(candidate_window)` ⊂ 129/129
- **Commit:** `0c1b04466`
- **Task file:** [FIND-527](../tasks/FIND-527.md)

### FIND-565 - docs(iql): divergencia SDK↔IQL declarada, con tabla de 9 filtros y su consecuencia

- **Estado:** ✅ COMPLETED
- **Zona:** `docs/api/IQL.md`
- **Contrato:** 9 filas en la tabla (HEAD: 0)
- **Commit:** `0c1b04466`
- **Task file:** [FIND-565](../tasks/FIND-565.md)

### FIND-497 - fix(wal): el limite del AAD es por linaje de segmento, y la rotacion NO rola el epoch

- **Estado:** ✅ COMPLETED
- **Zona:** `src/wal.rs`
- **Contrato:** `wal_rotation_keeps_the_frame_bound_to_its_lineage_not_its_file` 1/1
- **Commit:** `eb6fcb170`
- **Task file:** [FIND-497](../tasks/FIND-497.md)

### FIND-498 - docs(wal): la desviacion del ADR-0057 D5 medida (+0,18 us/registro; el 0,05 % es cota)

- **Estado:** ✅ COMPLETED
- **Zona:** `src/wal.rs`
- **Contrato:** clippy `--features encryption` 0 · slice 320/320
- **Commit:** `eb6fcb170`
- **Task file:** [FIND-498](../tasks/FIND-498.md)

### FIND-545 - docs(storage): `vector_offset` con sus dos semanticas, y un pin que las hace ejecutables

- **Estado:** ✅ COMPLETED
- **Zona:** `src/node/disk.rs, src/storage/vfile.rs`
- **Contrato:** `vector_offset_is_a_file_address_in_plaintext_and_in_blob_when_encrypted` 1/1
- **Commit:** `eb6fcb170`
- **Task file:** [FIND-545](../tasks/FIND-545.md)


### En progreso (2) — premisa viva, cierre bloqueado por un gate

| ID | Por qué no cierra | Próximo step |
|---|---|---|

**Medido:** 240 tests sin la feature vs **320** con ella → 80 tests de cifrado sin gate.
Retirarlas del Backlog como "completadas" sería premiar el test que no corre.


## Cerradas — registro por ola (2026-12-04/06)

> 71 filas retiradas de las tablas al cerrar. El detalle de cada una vive en
> `docs/dev/tasks/<ID>.md`; esto es el índice.

- `DEAD-01` — `5a206d93f`
- `FIND-1017` — `fd749cf06`
- `FIND-1018` — `998160412`
- `FIND-1019` — `998160412`
- `FIND-1020` — `d6b2c6e52`
- `FIND-1021` — `998160412`
- `FIND-168` — `dcd4748aa`
- `FIND-179` — `fba15a545`
- `FIND-183` — `1b077dcfa`
- `FIND-186` — `83faf982f`
- `FIND-188` — `33edb5ec2`
- `FIND-202` — `029cddd7e`
- `FIND-209` — `82bea8bfc`
- `FIND-210` — `cd95008f9`
- `FIND-220` — `df384bbd2`
- `FIND-223` — `ver task file`
- `FIND-240` — `cfcfc35ef`
- `FIND-243` — `5e18e6e71`
- `FIND-245` — `9cb6b402c`
- `FIND-247` — `1b077dcfa`
- `FIND-250` — `8da0fc18b`
- `FIND-254` — `c129fa47d`
- `FIND-260` — `217afdcc1`
- `FIND-261` — `029cddd7e`
- `FIND-262` — `029cddd7e`
- `FIND-270` — `217afdcc1`
- `FIND-279` — `4cd22eae0`
- `FIND-285` — `35785354c`
- `FIND-286` — `78de05008`
- `FIND-287` — `4cd22eae0`
- `FIND-288` — `4cd22eae0`
- `FIND-294` — `4cd22eae0`
- `FIND-295` — `4cd22eae0`
- `FIND-310` — `cfcfc35ef`
- `FIND-325` — `cfcfc35ef`
- `FIND-326` — `cfcfc35ef`
- `FIND-398` — `7971be0c0`
- `FIND-457` — `217afdcc1`
- `FIND-474` — `287d56553`
- `FIND-479` — `029cddd7e`
- `FIND-480` — `4c37f0f7a`
- `FIND-486` — `20bf5b18b`
- `FIND-491` — `bfb2c4ace`
- `FIND-492` — `bfb2c4ace`
- `FIND-495` — `b7fcfe1df`
- `FIND-497` — `eb6fcb170`
- `FIND-498` — `eb6fcb170`
- `FIND-500` — `21ec743cd`
- `FIND-505` — `e93e38a7a`
- `FIND-509` — `f376a1c53`
- `FIND-515` — `bfb2c4ace`
- `FIND-527` — `0c1b04466`
- `FIND-541` — `c129fa47d`
- `FIND-545` — `eb6fcb170`
- `FIND-548` — `5e18e6e71`
- `FIND-549` — `5e18e6e71`
- `FIND-561` — `046f16637`
- `FIND-562` — `046f16637`
- `FIND-565` — `0c1b04466`
- `FIND-566` — `50db060d6`
- `FIND-567` — `046f16637`
- `FIND-568` — `0c1b04466`
- `FIND-569` — `0c1b04466`
- `FIND-570` — `0c1b04466`
- `FIND-595` — `21ec743cd`
- `FIND-630` — `5a206d93f`
- `FIND-673` — `5f4282a1a`
- `FIND-756` — `5a206d93f`
- `FIND-805` — `bfb2c4ace`
- `FIND-912` — `68f15efcf`
- `FIND-945` — `c129fa47d`

## Hallazgos pendientes de registrar (5 filas, bloquedas por WIP ajeno en `Backlog.md`)

> Redactadas y medidas el 2026-12-04 durante la ejecución de la wave 1-2. **No se
> ingresaron al Backlog** porque `docs/dev/Backlog.md` tenía trabajo sin commitear
> de otro carril (sección «Gobernanza 2026-12-04», `FIND-972…976`) y el dueño del
> repo decidió esperar a que ese carril commitee (decisión 2026-12-04).
> IDs `FIND-977…981`: el rango 972-976 lo ocupa ese carril.
> Agrupadas por **consecuencia**, no por fichero (regla anti-proliferación).

### `FIND-977` — Alta — el tren de release NO publica `vantadb-node`

- **Qué:** `.github/workflows/release.yml:198` tiene el dispatch del fan-out **comentado**; `release-npm-node.yml:5-11` es solo `workflow_dispatch`. La publicación de `vantadb-node` depende de que alguien se acuerde de dispararla a mano.
- **Medición:** `.github/workflows/release.yml:198` (dispatch comentado) · `.github/workflows/release-npm-node.yml:5-11` (`workflow_dispatch`, `publish` default true) · `npm view vantadb-node version dist-tags --json` → `0.9.0`, `latest=0.9.0` · `npm view vantadb-node@0.10.0 version` → `E404`.
- **Por qué Alta:** es un release que se publica a medias en silencio. El runbook ya lo dice (`PUBLISH.md`, bloque «Measured state»), pero el automatismo no existe.

### `FIND-978` — Alta — los workflows de publish aceptan tags pre-release

- **Qué:** `release-verify.yml` ya rechaza `v0.9.0-rc.1` (cerrado hoy en `FIND-262`), pero los workflows que **publican** disparan con `startsWith(github.ref, 'refs/tags/v')`, que acepta cualquier sufijo.
- **Medición:** `release-wheels.yml:181,269` · `release-adapters.yml:147` · `release-npm-node.yml` / `release-npm-wasm.yml` (mismo predicado). Contra el gate nuevo: `v0.9.0-rc.1` → rechazado en verify, aceptado en publish.
- **Por qué Alta:** el gate dejó de mentir; el disparador sigue siendo permisivo. Un tag `-rc` publica.

### `FIND-979` — Alta — el lock de `vantadb-ts` declara otra versión del paquete vecino y el check no lo ve

- **Qué:** `vantadb-ts/package-lock.json` registra `packages["../vantadb-node"].version = "0.9.0"` mientras `vantadb-node/package.json` está en `0.10.0`. `sync-workspace-version.mjs --check` sale **verde** porque solo audita la raíz y `packages[""]`.
- **Medición:** `node scripts/docs/sync-workspace-version.mjs --check` → `OK: All 22 manifests synchronized` · `rg -n 'vantadb-node' vantadb-ts/package-lock.json` → `"version": "0.9.0"` · `vantadb-node/package.json` → `0.10.0`.
- **Por qué Alta:** es el mismo defecto que `FIND-479` acaba de cerrar, un nivel más arriba: el chequeo no cubre lo que anuncia cubrir.

### `FIND-980` — Media — gates que miran menos de lo que anuncian (3 instancias)

- **Qué (contenedora, 3 instancias):**
  1. `release-manifest.json` `documented_only` cubre **2 de 8** crates con `publish = false` (`vantadb-wasm`, `vantadb-node`, `vantadb-python`, `vantadb-mcp`, `vantadb-server`, `vanta-proxy`, `vantadb-ffi-core`, `fuzz`), y **ningún gate detecta un `reason` que quedó viejo**.
  2. `scripts/verify-release.ps1` compara la **presencia** de los 5 `.sha256`, no su **contenido** (el contenido solo se compara para la plataforma del runner en `-Smoke`).
  3. `sync-workspace-version.mjs --check` solo audita raíz + `packages[""]` (ver `FIND-979`).
- **Medición:** `rg -n 'publish = false' --glob '**/Cargo.toml' .` → 8 · `release-manifest.json` `documented_only.Count` → 2 (tras `FIND-480`) · `verify-release.ps1 -Tag v0.9.0` → 29 OK sin comparar contenido.
- **Por qué Media:** ninguno publica algo roto hoy; todos certifican más de lo que verifican.

### `FIND-981` — Media — documentos que afirman que `vantadb-node` nunca se publicó (+2 números sin fuente)

- **Qué (barrido, 5 documentos + 2 claims):** `docs/dev/workflow/gate-docs-21.md:22` · `docs/dev/architecture/adr/ADR-0045:40,125,136` y `ADR-0030:34,40` (**ADRs aceptados: inmutables → nota de supersesión, no edición**) · `docs/dev/avance/activo/ci-cd.md:476` · `docs/dev/strategy/VantaDB-Informe-Analisis-Completo.md:485` · `docs/dev/plans/artifacts/bnd-08-publish-checklist.md:18`. Además `docs/user/COMPARISON.md:143` cita `MAX_K = 1_000` en `vantadb-python/src/lib.rs:43` cuando el real es `src/config.rs:96` = `10_000`, y `:64` etiqueta `Recall@10 0.9560` como «10K vectors» cuando `BENCHMARKS.md:28` dice **50K**.
- **Medición:** `npm view vantadb-node version dist-tags --json` → `0.9.0` (publicado) · `npm view vantadb-node time --json` → `0.9.0` el `2026-10-20T07:20:44Z` · `src/config.rs:96` → `MAX_K = 10_000` · `BENCHMARKS.md:28` → 50K.
- **Por qué Media:** no rompe nada; hace que cinco documentos enseñen un estado falso. Clase ya cerrada en `FIND-474` para `PUBLISH.md`.

### Hallazgos nuevos, medidos durante la ejecución (2026-12-05)

> No ingresados al Backlog (sigue con WIP ajeno). Cada uno con su medición, listo para
> pegar como fila. Agrupados por consecuencia.

#### `FIND-1004` — Media — `pytest embeddings/` no corre en ningún workflow

- **Qué:** 34 tests de seguridad (17 de `FIND-1002` y 17 de `FIND-1003`) no gatean nada. El `High` de path traversal vivió porque la suite que lo detecta nunca se ejecutó en CI.
- **Medición:** `rg -n 'pytest embeddings' .github/workflows/` → 0 hits · `python -m pytest embeddings/test_supply_chain.py -q` → 34 passed (a mano, no en CI) · `docs/dev/tasks/FIND-505.md` §M2.

#### `FIND-1005` — Media — `verify.py` es un oráculo de lectura sin contención

- **Qué:** `embeddings/verify.py:92` usa `p = model_dir / rel` sin contención: no borra, pero hashea y reporta rutas que escapan. Deuda A1 declarada por `FIND-1002`.
- **Medición:** `rg -n 'model_dir / rel' embeddings/verify.py` → 1 hit (`:92`).

#### `FIND-1006` — Media — `--features tui` no está en default: verde vacío

- **Qué:** `nextest -E 'test(monitor)'` ejecuta **0 tests** y sale verde; toda fila de TUI hereda el problema.
- **Medición:** `src/lib.rs:166` (`cfg(feature="tui")`) · `Cargo.toml:156` sin `tui` · medido por `FIND-209` (worktree aislado).

#### `FIND-1007` — Alta — `record_*_query(0, 0)` contamina los percentiles

- **Qué:** 3 sitios registran 0 ms en los histogramas de query → p50/p95/p99 arrastrados hacia abajo. Cualquier latencia de búsqueda publicada es optimista (Regla 11).
- **Medición:** `rg -n "record_(text_lexical|hybrid)_query\(0, 0\)" src/` → 3 hits (`src/sdk/search/lexical.rs:133,139` · `src/sdk/search/hybrid.rs:29`).

#### `FIND-1008` — Media — `id` con punto/espacio final aliasa dentro del árbol

- **Qué:** `id="bge-small-en-v1.5."` pasa la regla de `FIND-1003` y escribe en el dir legítimo. No escapa; contradice el docstring "componente único".
- **Medición:** review adversarial de `FIND-1003` (~160 payloads): `EVIL.txt` apareció en `models/bge-small-en-v1.5/`; recomendado `rstrip(" .")` + nombres reservados.

#### `FIND-1009` — Baja — `check_manifest` revienta con entradas malformadas

- **Qué:** `id` ausente → `KeyError`; modelo no-dict → `AttributeError`. Pre-existente, no del diff.
- **Medición:** review de `FIND-1003`: `check_manifest({"models": [{}]})` → excepción, no FAIL limpio (`:374`).

#### `FIND-1010` — Media — `Semver Checks` solo corre en PRs a `main`

- **Qué:** dos breaking (`FIND-286`, `FIND-495`) llevan horas en `develop` sin aviso; el golden de public-api sí los registra.
- **Medición:** `.github/workflows/ci-rust.yml` (job `semver`, condicionado a `github.base_ref == 'main'`) · `tests/api/public-api.txt` con 1 línea cambiada por `FIND-495`.

#### `FIND-1011` — Baja — residuo de submodule en `.opencode`

- **Qué:** `.opencode/.git` es un fichero con `gitdir: ../.git/modules/.opencode` y ese directorio sigue en disco. Inerte, pero es la ambigüedad que originó `FIND-398`.
- **Medición:** `Test-Path .git/modules/.opencode` → True · `git submodule status` → vacío · sin `.gitmodules`.

**Prioridad sugerida:** `FIND-1007` (Alta: números publicados contaminados) y `FIND-1004`
(Media: los tests de seguridad no gatean). El resto puede esperar al desbloqueo del Backlog.

## Hallazgos del cierre (2026-12-06) — 5, a ejecutar en este plan

> Descubiertos al cerrar la tanda anterior. Los cinco entran al mismo lote: el objetivo
> sigue siendo no hacer crecer la cola.

| ID | Sev | Qué | Zona |
|---|---|---|---|

## Decisiones de cierre (2026-12-07)

> Las 74 filas del lote están resueltas: 71 cerradas con commit (registro en `docs/dev/avance/activo/*.md`
> y en §Cerradas) y 7 resueltas por decisión del owner. El plan se archiva; el terreno para las tareas
> grandes queda preparado en specs, listo para ejecutar en lotes/planes posteriores.

| ID | Decisión | Dónde queda |
|---|---|---|
| `FIND-454` | ⏸️ Diferido (2FA del owner) | Backlog `⏸️ Diferido (owner 2026-12-07)` |
| `FIND-332` | ⏸️ Diferido (token del owner) | Backlog `⏸️ Diferido (owner 2026-12-07)` |
| `FIND-727` | ✅ Cerrado no-reproducido (40 corridas / 0 fallos) | `avance/historial/no-ops.md` · `tasks/closed/FIND-727.md` |
| `FIND-180` | 📋 Spec + 11 tareas atómicas (opción c: `$or` acotado aditivo) | `docs/dev/research/find-180-filtros-or-spec.md` |
| `FIND-672` | 📋 Plan + 7 tareas de medición (samply); corregido el fantasma -2.2 pp | `docs/dev/research/find-672-benchmark-plan.md` |
| `JS-01` | 📋 Spec + 9 tareas atómicas (unificar = vendorear en `vantadb`) | `docs/dev/research/js-01-unificacion-paquetes.md` |
| `FIND-299` | 📋 Análisis + 8 filas de defectos (`FIND-1025…1032`) + plan por fases | `docs/dev/research/find-299-code-indexing-analysis.md` |

**Resultado del lote:** 83 commits en `origin/develop`, CI verde (0 rojos), 0 sin pushear.
Las tres investigaciones (180/672/JS-01) fueron **read-only**: no implementaron nada; dejaron el terreno
— specs + tareas atómicas + decisiones abiertas para el owner — preparado para ejecutarse en lotes/planes posteriores.
