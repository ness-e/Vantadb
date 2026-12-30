---
title: "FIND-977 — el tren de release no publica vantadb-node"
kind: task
status: completed
description: "Resuelto por decision del owner (opcion A): matriz restaurada a los 7 napi.targets + dispatch del fan-out activo. El interlock que deriva el esperado de napi.targets queda como red: si la matriz se recorta, el release falla en vez de publicar a medias."
tags: [vantadb, release, npm]
---

# FIND-977: el tren no publica `vantadb-node` — y descomentar la línea no lo arregla

## Metadata
- **Plan file:** [2026-12-04-correcciones-lote.md](../plans/2026-12-04-correcciones-lote.md)
- **Creado:** 2026-12-05 · **Ejecutado:** 2026-12-05 (interlock) · 2026-12-05 (opción A)
- **Tipo:** release / CI (gap de publicación) · **Prioridad:** Alta
- **Estado:** ✅ COMPLETED — decisión del owner: **opción A** (reactivar el fan-out completo)
- **Medición (estado inicial):** `npm view vantadb-node version` → `0.9.0`; `npm view vantadb-node@0.10.0 version` → `E404`; `npm view vantadb-node dist-tags --json` → `{"latest":"0.9.0"}`; `git tag --list` → máximo `v0.9.0`; `.github/workflows/release.yml:198` → dispatch comentado.
- **Medición (cierre, opción A):**
  - **Decisión:** del owner en esta sesión (instrucción directa: opción A). **`Backlog.md` todavía dice `⏳ Pendiente`** — el registro en la fila se hace en el commit de cierre, no acá (H-03, y `Backlog.md` es fichero caliente de otros carriles).
  - `release-npm-node.yml` matriz → **7/7** (`matrix_targets=7`, mismo conjunto que `napi.targets`, `same_set=true`); runners `windows-latest, ubuntu-latest, macos-latest` (ninguno inexistente).
  - `release.yml` → `dispatch_active=1` (`^\s+gh workflow run release-npm-node\.yml`), `dispatch_commented=0`.
  - Interlock: 2 de 7 → `exit 1`; 7 de 7 → `exit 0` (script extraído del workflow, ejecutado en workspace temporal).
  - `actionlint` → exit 0 (los 2 workflows tocados y el repo completo).
  - `node scripts/docs/gen-index.mjs --check` → **exit 1 con el corpus de CI** (`VANTA_INDEX_ONLY_TRACKED=1`: índice stale por este frontmatter **y** por el `FIND-1007.md` sin trackear de otro carril); **exit 0 sin el flag**, porque el índice del worktree ya fue regenerado por ese otro carril e incluye su fila. **No stagear `docs/index.md` ni `llms.txt`**: el commit de cierre los regenera limpios vía el wrapper. Ver § Review R1/R5.
  - **Commit de referencia: pendiente** (H-03: no se commitea en esta tanda).
- **Premisa (histórica — cerrada por A):** **confirmada en el mecanismo, no discriminada por el número.** El dispatch estaba comentado y el lane era `workflow_dispatch`-only (cierto, leído). Pero `npm view` devuelve `0.9.0` **para los tres paquetes** (`vantadb`, `vantadb-wasm`, `vantadb-node`), y eso se explica porque el tag `v0.10.0` **no existe todavía** — no porque el tren falle hoy. La fila se rompía en el **próximo** release: wheels y wasm se despachan por fan-out, `vantadb-node` no.

## La fila del Backlog
> `FIND-977` · Alta · **el tren de release NO publica `vantadb-node`: el dispatch del fan-out esta comentado**
> `.github/workflows/release.yml:198` · `release-npm-node.yml:5-11`
> **Medición:** `npm view vantadb-node version` → 0.9.0 publicado; `npm view vantadb-node@0.10.0` → E404; `release.yml:198` comentado.

## Premisa: re-medida, no heredada

### Lo que sí se sostiene (código, leído)
- `release.yml:195-202`: el fan-out despacha **solo** `release-wheels.yml` y `release-npm-wasm.yml`. Los cinco lanes restantes están comentados con el rótulo `# PRE-PUB lanes manuales (dispatch)`, entre ellos `release-npm-node.yml` (`release.yml:198`).
- `release-npm-node.yml:3-20`: `on:` es `workflow_dispatch` + `pull_request`. Ningún `tags:`. El único camino automático sería el fan-out, y está comentado → publicar depende de una persona.

### Lo que no se sostiene como estaba escrito
El número de la fila (`0.9.0` / `E404`) **no prueba el defecto**: los tres paquetes npm del proyecto están en `0.9.0` y el repo no tiene tag `v0.10.0` (`git tag --list` → `v0.5.0 … v0.9.0`). El estado es el esperado *antes* del release. Lo que el número prueba, leído bien, es que **el release 0.10.0 todavía no ocurrió**; el gap se materializa en el primero que ocurra.

### Lo que bloquea el arreglo "obvio"
Descomentar `release.yml:198` es una línea. Publicar lo que esa línea publicaría es otra cosa:

1. **La matriz está recortada 7 → 2.** El workflow lo dice en `release-npm-node.yml:50-51` y `:186-187`: se conservan `x86_64-pc-windows-msvc` y `x86_64-unknown-linux-gnu`; se retiraron `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-gnu`, `aarch64-unknown-linux-musl`, `x86_64-apple-darwin`, `aarch64-apple-darwin`. Las 7 siguen declaradas en `vantadb-node/package.json` (`napi.targets`, 7 entradas).
2. **Sin fallback.** `vantadb-node/package.json` no declara `optionalDependencies`; el loader (`vantadb-node/index.cjs`) resuelve binario local por plataforma/arquitectura y, si no está, termina en `throw new Error("Cannot find native binding...")` (`:687-697`). Publicar hoy deja un paquete que **no carga** en macOS, arm64 y linux-musl.
3. **El gate no lo veía.** El step anterior a esta tanda (`release-npm-node.yml:181-191`, hoy sustituido) exigía `count -lt 2`: verificaba la matriz **recortada**, no la real. **Corregido en esta tanda** — hoy el enforcement está en `:195-201` (§ Steps 4).

Por eso la reactivación no es mecánica: cambia **qué artefactos contiene un release** (y cuánto runner cuesta: 5 jobs más con `timeout-minutes: 25`), y hoy convive con otros 4 lanes igualmente parkeados (`adapters`, `providers`, `binaries`, y el propio `npm-node`). Descomentar solo esta línea deja la superficie de release despareja. **Decide el owner.**

### La consecuencia concreta en el próximo release (medida, no supuesta)

En el primer tag después de este, la lane que **sí** se despacha sola empaqueta `vantadb@0.10.0`
declarando `optionalDependencies.vantadb-node=0.10.0` (`release-npm-wasm.yml:262`, con guard
`:263` que lo exige igual a `pkg.version`). Esa versión **no la puede publicar nadie**: el único
camino es la lane manual, que el fan-out no llama. npm ignora en silencio un optional dependency
que no resuelve (`release-npm-wasm.yml:253-255`, FIND-550).

**Lo que pasa y lo que NO pasa** (medido en `vantadb-ts`, no heredado del comentario de la lane):

- El entry raíz (`vantadb` → `.`) es el wrapper **WASM** (`vantadb-ts/package.json` `exports["."]`,
  `vantadb-ts/src/vantadb.ts`). Nunca elige native, así que esos usuarios **no cambian nada**.
- El entry `vantadb/native` sí lo importa (`vantadb-ts/src/native.ts:331`, `await import("vantadb-node")`)
  y **no** cae a WASM: el `catch` en `:334-339` re-lanza `wrapNativeError(…, "connect (is the native
  binding built? run \`npm run build\` in vantadb-node)")`. La clase lo documenta en `:288-291`
  ("calling any method throws a `DbError`").
- Conclusión: **no hay degradación silenciosa; hay un entry roto con un error engañoso** que le dice
  al consumidor que compile un paquete que no tiene. El comentario de la lane
  (`release-npm-wasm.yml:256-257`, "Node users silently fall back to WASM") describe otra cosa.
- Y `release-manifest.json:79-82` + `scripts/verify-release.ps1` sí lo notan: el manifest ya está en
  `version: 0.10.0` / `tag: v0.10.0` y lista `https://registry.npmjs.org/vantadb-node/{version}`,
  URL que hoy devuelve **404** (`0.9.0` → 200). Ese script hace `Write-Bad` + `exit 1` sobre
  cualquier no-2xx.

O sea: el gap no es "un paquete que falta" ni un fallback silencioso — es **`vantadb/native`
inutilizable desde npm con un error que apunta a un build inexistente**, más una verificación que
ya está escrita y hoy está parkeada (`release-verify.yml:9-12`, dispatch-only).

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.github/workflows/release.yml` · `release-npm-node.yml` · `vantadb-node/package.json` · `vantadb-node/index.cjs` (loader) · `release-npm-wasm.yml` (qué lanes sí se despachan + el `optionalDependencies.vantadb-node`) · `scripts/docs/check-npm-versions.mjs` · `release-manifest.json` · `scripts/verify-release.ps1` · `release-verify.yml` · `docs/dev/Backlog.md` (fila 977) · `docs/dev/plans/2026-12-04-correcciones-lote.md` § Hallazgos.
- **Archivos referenciados hacia dentro:** `release.yml:195-202` invoca por `gh workflow run` a `release-wheels.yml` y `release-npm-wasm.yml` (y a los 4 comentados). `release-npm-node.yml` depende de `.github/actions/rust-setup`.
- **Archivos que referencian a los editados:** `docs/dev/workflow/PUBLISH.md:245-253` (runbook: despacha la lane manual), `docs/dev/workflow/PUBLISH.md:520-564` (verificación post-release), `scripts/verify-release.ps1:21-29` (documenta `release.yml:198` como razón del lane manual y afirma que el driver lo publica por tag), `release-manifest.json:2-4,79-82` (lista `npm vantadb-node` y afirma que "ride[s] the core release"), `docs/api/SURFACE_MANIFEST.md`, `docs/dev/Backlog.md` (fila), `release-npm-wasm.yml:262-263` (declara el optional dep contra esta lane).
- **Veredicto impacto:** **alto si se toca** (cambia el contenido del artefacto publicado e irreversible en npm), **bajo pero no nulo en esta tanda** (sólo `release-npm-node.yml`: un gate que impide publicar recortado; no cambia lo que se publica, cambia lo que se *rehúsa* publicar).

## Contrato
**Contrato del interlock (ejecutado):** "`node -p "require('./vantadb-node/package.json').napi.targets.length"`
→ `7`; con la matriz recortada (`count=2`) el step `Verify all targets present` sale `exit 1` con
mensaje accionable; con `count>=7` pasa; `actionlint` exit 0." ✅ las tres.

**Contrato del release (no ejecutado — requiere un release real, ninguna decisión pendiente):**

> "En el release `vX.Y.Z`, `npm view vantadb-node@X.Y.Z version` devuelve `X.Y.Z`, y el tarball
> contiene los 7 `vantadb_native.<platform>.node`; `npm install vantadb-node` carga en darwin-arm64
> y linux-musl."

## Gate D — la decisión del owner (resuelta: opción A)

| Opción | Qué implica | Consecuencia |
|---|---|---|
| **A. Lanzar el lane** (recomendada si el launch es ahora) | Restaurar las 5 entradas de matriz (`release-npm-node.yml:40-51`) + descomentar `release.yml:198`. El gate de targets **ya quedó endurecido en esta tanda** (§ Steps 4): la lane se rehúsa a publicar recortada, así que A es ahora un cambio de 6 líneas sin riesgo silencioso. | +5 jobs de build (25 min de timeout cada uno) por release; `vantadb-node@X.Y.Z` en npm con cobertura real. Hoy publicaría **0.10.0** (el manifiesto ya está en `0.10.0`). |
| **B. Dejar el lane manual y hacerlo visible** | **El mecanismo ya existe**: `release-manifest.json:79-82` lista `npm vantadb-node` → `scripts/verify-release.ps1` lo comprueba y falla con `exit 1` si la URL no responde 2xx. Lo único parkeado es la clave `schedule:` de `release-verify.yml` (hoy el workflow es `workflow_dispatch`-only, `:9-12`). Activarlo son **una línea de `schedule:`** más **decidir si ese rojo es señal o ruido** — las lanes de publish están detrás de aprobaciones de `environment: release`, y ése fue el motivo de apagar el cron. | El tren sigue sin publicar node, pero un release ya no puede cerrarse sin que alguien vea el 404. Costo: la vez que el cron corrió sin que el lane publicara, dio rojo crónico — de ahí que esté apagado. |
| **C. Retirar el paquete de la superficie** | Marcar `vantadb-node` como no publicado en `docs/api/SURFACE_MANIFEST.md`, `release-manifest.json` y el README. | pm de Node queda sin binding nativo; era el diferenciador más fuerte del binding (vs WASM). Obliga además a decidir qué hace `optionalDependencies.vantadb-node` en el tarball de `vantadb`. |

**Decisión del owner:** **opción A**, dada en esta sesión. Ejecutada acá; **pendiente de reflejar en la fila del Backlog** (§ Steps 5-6).

### Resolución de A (implementada)

| Pieza | Antes | Ahora |
|---|---|---|
| `release-npm-node.yml` matriz | 2 entradas (linux-x64, win-x64) | **7**, idénticas a `napi.targets` (`same_set=true`) |
| Toolchain cross | ausente (no hacía falta con 2) | step `ziglang` + `cargo-zigbuild` para los 3 targets Linux no-gnu (`--cross-compile`), como en el release 0.9.0 |
| `release.yml` fan-out | `release-npm-node` comentado | **activo**: `gh workflow run … -R "${{ github.repository }}" --ref "$TAG" -f publish=true` |
| Interlock `Verify all targets present` | deriva `want` de `napi.targets` (7) | **sin cambios de lógica** — ahora la matriz también dice 7, así que 7<7 no dispara y 2<7 sí |

**Runners:** `windows-latest` ×1, `ubuntu-latest` ×5, `macos-latest` ×2. No se necesita `macos-13` ni un runner musl dedicado: la matriz histórica (la que publicó `vantadb-node@0.9.0`) usaba exactamente estos, y la doc de napi-rs mapea igual ([cross-build](https://napi.rs/docs/cross-build): darwin → `macos-latest` sin flag; musl → `ubuntu-latest` + `-x` + zig). **No es una decisión de infraestructura.**

**Por qué A es seguro ahora:** el interlock se aterrizó primero. Si alguien recorta la matriz otra vez, el job `publish` falla en `Verify all targets present` en vez de entregar un paquete que no carga en darwin/arm64/musl. Y la receta está **probada por artefacto**, no por analogía: el tarball de `vantadb-node@0.9.0` (publicado 2026-10-20, con esta misma matriz de 7) contiene los 7 `.node` (`darwin-arm64`, `darwin-x64`, `linux-arm64-gnu`, `linux-arm64-musl`, `linux-x64-gnu`, `linux-x64-musl`, `win32-x64-msvc`).

**Lo que A arrastra (costo):**

- **+5 jobs de build por release** (2 de ellos macOS). El repo es **público**, así que los runners estándar no se facturan: el costo es cola/fair-use, no dinero. Los 7 corren en paralelo con `fail-fast: false`; `timeout-minutes: 25` acota el peor caso y `needs: [build, test]` espera al más lento.
- **En PRs sí es latencia**: la lane también corre en `pull_request` (paths `vantadb-node/**`), y el job `test` (`needs: build`) ahora espera al más lento de 7 en vez de 2.
- **Todo o nada:** con `fail-fast: false` y `needs: [build, test]`, un solo target roto (p. ej. musl) bloquea el publish de los 7. Es el comportamiento buscado — pero convierte un fallo de cross-compile en un release sin `vantadb-node`.
- **`vantadb@X.Y.Z` ya declara `optionalDependencies.vantadb-node=X.Y.Z`** (`release-npm-wasm.yml:262-263`): desde el próximo tag esa promesa se cumple — con una ventana transitoria (estimación ~20-30 min; cota superior: `timeout-minutes: 25` del build + el publish) en la que el wrapper wasm publica antes de que la lane de node termine (el `vantadb/native` falla con el error engañoso de § "La consecuencia concreta" durante esa ventana, no de forma permanente).
- **Compatibilidad de los binarios publicados (medida en 0.9.0):** `linux-x64-gnu` requiere hasta `GLIBC_2.34` y `linux-arm64-gnu` hasta `GLIBC_2.30` (musl es estático, sin floor GLIBC). Restaurar reproduce lo ya publicado; **no mejora** el floor — el techo está en el build nativo x64 sobre `ubuntu-latest`, no en el cross.

## Steps
1. ✅ Re-verificar la premisa leyendo `release.yml` y `release-npm-node.yml` completos.
2. ✅ Re-medir el número de la fila (`npm view` ×3 paquetes + `git tag --list`).
3. ✅ Mapear el costo real de "descomentar una línea" (matriz 2/7 + loader sin fallback + gate que verificaba la matriz recortada).
4. ✅ **Interlock aterrizado** (`release-npm-node.yml:181-201`): el conteo esperado sale de `napi.targets` (7) en vez del literal `2`, así que la lane manual **se rehúsa a publicar recortada**. No publica nada, no restaura nada, no decide nada — pero cierra la trampa de que un humano siga el runbook (`PUBLISH.md:245-253`) y entregue un paquete que no carga. Verificado: `node -p …napi.targets.length` → `7`; `2 < 7` → `exit 1`; `7`/`9` → pass; `actionlint` exit 0.
5. ✅ **Decisión del owner: opción A** (instrucción directa en esta sesión). La fila del Backlog queda en `⏳ Pendiente`: actualizarla en el commit de cierre.
6. ✅ **A implementada:** matriz restaurada a 7 + `release.yml` despacha `release-npm-node.yml` sin intervención. Contrato medido: `matrix_targets=7` (`same_set=true` vs `napi.targets`), `dispatch_active=1` / `dispatch_commented=0`, interlock `2<7` → `exit 1` y `7/7` → `exit 0`, `actionlint` exit 0. Ningún workflow disparado. Bloque razonado antes de descomentar: usa `--ref "$TAG"` (tag derivado de `needs.release-plz-release.outputs.releases`, con guard si viene vacío) y `-R "${{ github.repository }}"` — sin el bug de FIND-789 (`gh workflow run` sin `-R`; el job no hace checkout, así que el `-R` es obligatorio); el motivo documentado del comentario (`PRE-PUB lanes manuales`) era el hold de launch, que el owner levantó para esta lane.
7. — **No aplica:** la opción B no fue elegida.

## Review (GATE — agente distinto, P2-01)

- **Reviewer:** `vanta-review` (contexto fresco) · sesión `ses_db7fc85d9ffe3c45pqsgVhi3Nc`.
- **Verdict inicial:** 🔴 `changes-required` — 1 Critical (trabajo aterrizable que había quedado sin hacer) + 4 Required/observaciones.
- **Disposición:**

| # | Finding | Sev | Disposición |
|---|---|---|---|
| 1 | El endurecimiento de `Verify all targets present` era separable de la decisión del owner (no publica ni restaura nada) y quedó sin aterrizar → la trampa seguía alcanzable siguiendo `PUBLISH.md` | Critical | **aterrizado** (Step 4) |
| 2 | Task file citaba `:185` como gate; el gate **estaba** en `:188` (`:185` era un comentario). Tras el interlock, el enforcement vive en `:195-201` | Required | **corregido** |
| 3 | Impacto mapeado omitía `scripts/verify-release.ps1`, `release-manifest.json`, `release-verify.yml`, `PUBLISH.md` — y esa omisión **inflaba el costo de la opción B** ("requiere un mecanismo": ya existe) | Required | **corregido**: archivos agregados y opción B reescrita con el mecanismo real |
| 4 | Consecuencia del próximo release subestimada: no es "falta un paquete", es `vantadb@0.10.0` declarando un optional dep imposible de publicar → fallback WASM silencioso | Required | **corregido**: § La consecuencia concreta |
| 5a | `PUBLISH.md:538-539` afirma que la verificación corre "weekly against `releases/latest`"; `release-verify.yml:9-12` **no tiene `schedule:`** — contradicción dura entre doc y código | Required | **no editable acá** (`docs/dev/workflow/` fuera de la zona). **DEUDA** — candidata a plegarse en `FIND-980` (prosa de gate que promete más de lo que el workflow hace). |
| 5b | `verify-release.ps1:21-29` afirma que el driver publica node por tag: **condicional**, no contradicho por el código — su propio paréntesis cita `release.yml:198` como razón del lane manual | Nit | sin acción: la prosa es correcta si el driver cumple; lo que falta es el automatismo (Gate D). |
| 6 | La lectura del número (`0.9.0` no discrimina) | confirmada | sin acción |

- **Re-verificación del interlock:** `node -p "require('./vantadb-node/package.json').napi.targets.length"` → `7`; gate: `count=2` → `exit 1` con mensaje accionable, `count=7`/`9` → pass. `actionlint` (todos los workflows) exit 0.
- **Verdict final (ronda 3) — ✅ APPROVE.** Literal: *"approve — all Required closed and re-verified; two internal-consistency nits remain."* Los dos nits quedaron cerrados: Step 7 ya no dice "sin código nuevo" y la fila 2 del review habla en pasado (`:188` era el gate; hoy `:195-201`).

### Ronda 4 — opción A (contexto fresco, sesión `ses_db7e18fdbffeMrrrUg1cQ8bQ73`)

- **Verdict inicial:** 🔴 `changes-required` — **0 Critical**, 4 Required (dos de ellos no-código).
- Re-ejecutó el contrato **de cero** (actionlint ×2, matriz vs `napi.targets`, regex del dispatch, interlock con el script extraído y `0/2/7/9` `.node`) y **abrió el artefacto de 0.9.0**: el tarball publicado trae los **7** `.node` → la receta restaurada está probada, no supuesta. También midió los floors glibc (`x64-gnu 2.34`, `arm64-gnu 2.30`).

| # | Finding | Sev | Disposición |
|---|---|---|---|
| R1 | `gen-index --check` rojo: el cambio de frontmatter (`status`/`description`) vuelve stale `docs/index.md` (gate required `docs-index`) | Required | **resuelto por procedimiento**: el commit de cierre va por `dev-tools/git-commit-isolated.ps1`, que corre `gen-index --write` + `--check` con `VANTA_INDEX_ONLY_TRACKED=1` (`:514-611`, manejo FIND-921 de untracked ajenos) |
| R2 | El task file decía "decisión registrada en la fila del Backlog" y la fila sigue en `⏳ Pendiente` | Required | **corregido** (§ Metadata, § Gate D, Step 5): decisión del owner en sesión + registro pendiente en el commit de cierre |
| R3 | La lista de deuda documental estaba incompleta | Required | **corregido**: `PUBLISH.md:85,476-478,484-486` agregados; y `:503-504` medido **falso** (`gh api …/environments` → `[]` ⇒ no hay aprobación humana, el próximo tag publica sin puerta) |
| R4 | La sección `Review` no cubría este changeset (sólo el interlock) | Required | **esta ronda** |
| O1 | El gate cuenta archivos, no identidades (7 archivos con una arch equivocada pasarían) | Optional | **no aplicado** (scope: A restaura, no rehace el gate). Deuda declarada: comparar conjuntos `napi.targets` ↔ `vantadb_native.<platform>.node` |
| O3 | Ventana transitoria wasm→node (~20-30 min) en el próximo tag | Optional | **declarado** (§ Lo que A arrastra) |
| Nit | `find` recursivo podía inflarse con un `npm ci` futuro | Nit | **aplicado** `-maxdepth 1` |
| Nit | "+5 jobs, 2 macOS ×10 facturados" | Nit | **corregido**: repo público ⇒ sin facturación; el costo real es cola y latencia (PRs) |
| Nit | "or trim napi.targets deliberately" ofrecía una puerta a un paquete roto | Nit | **corregido**: "drop the platform from napi.targets **and from the loader's expectations**" |
| R5 | El task file afirmaba `--check` → exit 1 "en el worktree" y "no se corrió `--write`"; el otro carril regeneró el índice y hoy sin flag da exit 0 (con la fila de `FIND-1007` horneada) | Required | **corregido**: la medición ahora distingue **corpus de CI** (`VANTA_INDEX_ONLY_TRACKED=1` → exit 1) de worktree (exit 0), y se declara el hazard: **no stagear `docs/index.md` ni `llms.txt`** — el wrapper los regenera limpios |

- **Verdict final (ronda 3 de esta pasada) — ✅ APPROVE.** R1-R5 cerrados y re-medidos por el reviewer sobre el árbol final: `actionlint` 2 workflows → 0 y repo → 0; `matrix=7 same_set=True`; `-maxdepth` presente; `dispatch_active=1` / `commented=0`; `CROSS_FLAG` intacto; `--check` con corpus de CI → 1 y sin flag → 0. Nits residuales declarados (no bloquean): el header del `fanout` todavía lista `binaries` aunque ese lane va por la cascada `release: published` y está comentado (inexactitud **pre-existente**, no de esta tanda), y la atribución "el índice lo regeneró el otro carril" es inferencia — lo operativo (no stagear, el wrapper regenera) es lo que sostiene R5.

## Lo que NO se tocó (scope discipline)

- **Las otras 3 lanes manuales siguen parkeadas** (`release-adapters`, `release-providers`,
  `release-binaries`): A es sobre `vantadb-node`, no sobre "lanzar todo". El comentario del
  bloque ahora dice "3 líneas" y sigue listándolas.
- No se tocó **`vantadb-node/**`** (loader, `package.json`, `napi.targets`): la matriz se alineó a
  `napi.targets`, no al revés. Si alguien recorta ese array junto con la matriz, el interlock
  pasa — techo declarado en el `ponytail:` del gate.
- No se tocó `scripts/verify-release.ps1` ni `docs/dev/workflow/PUBLISH.md` (fuera de la zona
  asignada). **Deuda abierta (prosa que A volvió falsa):**
  - `PUBLISH.md:85,88-89,217-224,247-253,412,476-478,484-486` — describe `release-npm-node` como
    "PRE-PUB manual, matriz recortada, el fan-out no lo llama / solo despacha wheels+wasm".
  - `scripts/verify-release.ps1:21-26` — "the release driver publishes it per tag through the
    manual lane … the fan-out dispatch is commented out in release.yml:198".
  - `PUBLISH.md:503-504` afirma que los publish quedan detrás de aprobaciones de
    `environment: release`; **medido falso**: `gh api repos/ness-e/Vantadb/environments` →
    `{"total_count":0,"environments":[]}`. No hay environment configurado, así que **no hay
    aprobación humana**: con A, el primer tag publica `vantadb-node@X.Y.Z` en npm sin puerta
    (igual que ya pasa con wheels/wasm). Es el dato que el owner necesita ver, no una nota menor.
  Las tres deben plegarse en la próxima pasada de runbook (misma clase que el finding 5a del review).
- **`docs/index.md` y `llms.txt` están sucios en el worktree** con la fila de `FIND-1007` (untracked,
  carril ajeno) y no forman parte de este commit. **No stagearlos:** el commit de cierre los
  regenera limpios vía el wrapper (`VANTA_INDEX_ONLY_TRACKED=1`). Si el diff final de
  `docs/index.md` trae dos filas (977 + 1007) o los contadores 1041/903/441, el flag no tomó.
- No se agregó un resumen manual de "lanes publicadas" a `release.yml`: sería una segunda copia
  del bloque comentado y derivaría en el primer cambio (misma clase de defecto que
  `FIND-819`/`FIND-980`).
- **Ningún workflow disparado.** `gh workflow run` no se ejecutó (prohibido en la instrucción); la
  prueba del lane es estática (`actionlint` + contrato de matriz/gate) hasta el próximo tag.
