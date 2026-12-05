---
title: "FIND-977 — el tren de release no publica vantadb-node"
kind: task
status: in-progress
description: "Confirmado en el mecanismo (dispatch del fan-out comentado + lane manual-only). La reactivacion NO es un cambio mecanico: el lane publicaria un paquete de 2 de 7 plataformas. BLOQUEO: decision de launch del owner."
tags: [vantadb, release, npm]
---

# FIND-977: el tren no publica `vantadb-node` — y descomentar la línea no lo arregla

## Metadata
- **Plan file:** [2026-12-04-correcciones-lote.md](../plans/2026-12-04-correcciones-lote.md)
- **Creado:** 2026-12-05 · **Ejecutado:** 2026-12-05 (detenido en Gate D)
- **Tipo:** release / CI (gap de publicación) · **Prioridad:** Alta
- **Estado:** ⏳ IN PROGRESS — BLOQUEO: decisión del owner (launch, no técnica)
- **Medición:** `npm view vantadb-node version` → `0.9.0`; `npm view vantadb-node@0.10.0 version` → `E404`; `npm view vantadb-node dist-tags --json` → `{"latest":"0.9.0"}`; `git tag --list` → máximo `v0.9.0`; `.github/workflows/release.yml:198` → dispatch comentado.
- **Premisa:** **confirmada en el mecanismo, no discriminada por el número.** El dispatch está comentado y el lane es `workflow_dispatch`-only (cierto, leído). Pero `npm view` devuelve `0.9.0` **para los tres paquetes** (`vantadb`, `vantadb-wasm`, `vantadb-node`), y eso se explica porque el tag `v0.10.0` **no existe todavía** — no porque el tren falle hoy. La fila se rompe en el **próximo** release: wheels y wasm se despachan por fan-out, `vantadb-node` no.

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

**Contrato del release (no ejecutado — requiere Gate D):** cuando el owner decida:

> "En el release `vX.Y.Z`, `npm view vantadb-node@X.Y.Z version` devuelve `X.Y.Z`, y el tarball
> contiene los 7 `vantadb_native.<platform>.node`; `npm install vantadb-node` carga en darwin-arm64
> y linux-musl."

## Gate D — la decisión que no tomo yo

| Opción | Qué implica | Consecuencia |
|---|---|---|
| **A. Lanzar el lane** (recomendada si el launch es ahora) | Restaurar las 5 entradas de matriz (`release-npm-node.yml:40-51`) + descomentar `release.yml:198`. El gate de targets **ya quedó endurecido en esta tanda** (§ Steps 4): la lane se rehúsa a publicar recortada, así que A es ahora un cambio de 6 líneas sin riesgo silencioso. | +5 jobs de build (25 min de timeout cada uno) por release; `vantadb-node@X.Y.Z` en npm con cobertura real. Hoy publicaría **0.10.0** (el manifiesto ya está en `0.10.0`). |
| **B. Dejar el lane manual y hacerlo visible** | **El mecanismo ya existe**: `release-manifest.json:79-82` lista `npm vantadb-node` → `scripts/verify-release.ps1` lo comprueba y falla con `exit 1` si la URL no responde 2xx. Lo único parkeado es la clave `schedule:` de `release-verify.yml` (hoy el workflow es `workflow_dispatch`-only, `:9-12`). Activarlo son **una línea de `schedule:`** más **decidir si ese rojo es señal o ruido** — las lanes de publish están detrás de aprobaciones de `environment: release`, y ése fue el motivo de apagar el cron. | El tren sigue sin publicar node, pero un release ya no puede cerrarse sin que alguien vea el 404. Costo: la vez que el cron corrió sin que el lane publicara, dio rojo crónico — de ahí que esté apagado. |
| **C. Retirar el paquete de la superficie** | Marcar `vantadb-node` como no publicado en `docs/api/SURFACE_MANIFEST.md`, `release-manifest.json` y el README. | pm de Node queda sin binding nativo; era el diferenciador más fuerte del binding (vs WASM). Obliga además a decidir qué hace `optionalDependencies.vantadb-node` en el tarball de `vantadb`. |

**No elijo. Reportado al owner.** (Gate D, `question-gates.md`: cambio de superficie de release = decisión de producto.)

## Steps
1. ✅ Re-verificar la premisa leyendo `release.yml` y `release-npm-node.yml` completos.
2. ✅ Re-medir el número de la fila (`npm view` ×3 paquetes + `git tag --list`).
3. ✅ Mapear el costo real de "descomentar una línea" (matriz 2/7 + loader sin fallback + gate que verificaba la matriz recortada).
4. ✅ **Interlock aterrizado** (`release-npm-node.yml:181-201`): el conteo esperado sale de `napi.targets` (7) en vez del literal `2`, así que la lane manual **se rehúsa a publicar recortada**. No publica nada, no restaura nada, no decide nada — pero cierra la trampa de que un humano siga el runbook (`PUBLISH.md:245-253`) y entregue un paquete que no carga. Verificado: `node -p …napi.targets.length` → `7`; `2 < 7` → `exit 1`; `7`/`9` → pass; `actionlint` exit 0.
5. ⬜ **BLOQUEADO:** opción A / B / C — decisión del owner.
6. ⬜ Si A: restaurar las 5 entradas de matriz + descomentar `release.yml:198`; verify `actionlint` + `gh workflow run release-npm-node.yml -f publish=true -f dry_run=true` (debe pasar el gate con 7 targets).
7. ⬜ Si B: activar el `schedule:` de `release-verify.yml` (una línea; la clave no existe hoy) + decidir si el rojo por approvals pendientes es señal o ruido.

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

## Lo que NO se tocó (scope discipline)

- **No se descomentó `release.yml:198`** — es la decisión del owner (§ Gate D), y descomentar sin
  restaurar la matriz publicaría un paquete roto en macOS/arm64/musl.
- No se tocó `vantadb-node/**` ni la **matriz** de build (`release-npm-node.yml:40-51`). Lo único
  que se cambió en ese workflow es el **gate de conteo** (`:181-201`), que decide qué se rehúsa a
  publicar — no qué se construye.
- No se tocó `scripts/verify-release.ps1` ni `docs/dev/workflow/PUBLISH.md` (fuera de la zona;
  la contradicción entre su prosa y el código queda registrada en § Review, finding 5).
- No se agregó un resumen manual de "lanes publicadas" a `release.yml`: sería una segunda copia
  del bloque comentado y derivaría en el primer cambio (misma clase de defecto que
  `FIND-819`/`FIND-980`).
