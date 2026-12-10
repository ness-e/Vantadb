---
title: "JS-01 — unificación de paquetes JS/TS: inventario, arquitectura del paquete único y tareas atómicas"
kind: research
status: active
description: "Inventario medido de vantadb-node/ts/wasm, diseño del paquete unificado vantadb (detección de entorno, versionado, nuevo nombre sin migración) y desglose en tareas atómicas de empaquetado y docs."
tags: [research, packaging, npm, javascript, typescript, js-01]
---

# JS-01 — unificación de paquetes JS/TS

> **Rol de este documento.** Investigación + especificación, no implementación. No
> toca `Backlog.md`, no reescribe `package.json`, no publica nada. Produce el
> desglose de tareas atómicas que una fase posterior ejecuta. Cada afirmación
> cita `archivo:línea` o la medición que la prueba, y distingue **medido** de
> **estimado**.

> **Premisa del owner (2026-12-07).** No hay usuarios activos → se puede romper
> compatibilidad y cambiar de nombre sin migrar versiones previas.

---

## §1 Inventario real de los paquetes JS/TS

Hoy hay **tres paquetes npm** vivos (no dos ni cuatro), todos versionados a
`0.10.0` y sincronizados con `[workspace.package] version = "0.10.0"`
(`Cargo.toml:841`) vía `scripts/docs/sync-workspace-version.mjs`:

| Paquete npm | Fuente en repo | Qué publica | Depende de (npm) | Tamaño tarball |
|---|---|---|---|---|
| **`vantadb`** | `vantadb-ts/` | SDK TypeScript ESM-only: `Client` (WASM, síncrono) en `.`; `NativeVantaDB` (nativo, async) en `./native`; tipos en `./types` | `vantadb-wasm@^X` (hard) + `vantadb-node@X` (optional) | **estimado** ~100–200 KB (`dist/` + `README`; el `.wasm` NO va embebido) |
| **`vantadb-wasm`** | `vantadb-wasm/` (wasm-pack) | Binding wasm-bindgen: `vantadb_wasm_bg.wasm` + glue `vantadb_wasm.js`/`_bg.js` + `.d.ts` | — (hoja) | **medido** ~1.8 MB raw / ~739 KB gzip (`vantadb-ts/README.md:93-95`) |
| **`vantadb-node`** | `vantadb-node/` (napi-rs) | Binding nativo: 7 `.node` + `index.js` (ESM) / `index.cjs` (CJS) / `index.d.ts` | — (hoja, salvo `@emnapi/runtime` peer opcional) | **estimado** 20–60 MB (7 binarios cdylib con fjall+memmap2+rayon, sin medir) |

Los tres nombres figuran en `release-manifest.json:34-38,80-82` como
`registries` verificados por `scripts/verify-release.ps1`.

### 1.1 `vantadb` (`vantadb-ts/package.json`)

- `"name": "vantadb"`, `"version": "0.10.0"` (`vantadb-ts/package.json:2-3`).
  **Ya es la fachada**: no es "un paquete de tipos aparte", es el SDK con dos
  backends.
- `"type": "module"`, `exports` con tres subpaths (`.`, `./types`, `./native`)
  (`vantadb-ts/package.json:11-27`). `engines.node >= 22.19`
  (`vantadb-ts/package.json:7`).
- `dependencies`: `vantadb-wasm: file:../vantadb-wasm/pkg` +
  `vantadb-node: file:../vantadb-node` (`vantadb-ts/package.json:63-66`). En
  publish se reescriben a `^X` (wasm) y `X` optional (node)
  (`release-npm-wasm.yml:237-263`).
- `Client` es un wrapper síncrono sobre `vantadb-wasm`
  (`vantadb-ts/src/vantadb.ts:1,184-227`). `NativeVantaDB` es un wrapper async
  sobre `vantadb-node` con `import("vantadb-node")` **lazy**
  (`vantadb-ts/src/native.ts:315-362`).
- El `.wasm` **no** viaja en el tarball de `vantadb`: lo aporta la dependencia
  `vantadb-wasm` (confirmado por el smoke: `smoke-pack.mjs:84-95` reescribe el
  dep `file:` a `^X` porque el tarball lo instala desde el registry).

### 1.2 `vantadb-wasm` (`vantadb-wasm/Cargo.toml` + `pkg/`)

- `publish = false` en Cargo.toml (`vantadb-wasm/Cargo.toml:12`) y
  `release = false` en release-plz (`release-plz.toml:53-58`): **nunca
  crates.io**, solo npm vía wasm-pack.
- El `pkg/package.json` generado (`vantadb-wasm/pkg/package.json:1-30`) tiene
  `name: vantadb-wasm`, `files` = wasm + glue + `.d.ts`. El `.d.ts` autogenerado
  se **sobrescribe** con el hand-written `vantadb-wasm/src/vantadb_wasm.d.ts`
  (`dev-tools/build-wasm-types.mjs:37-67`) y se parchea `snippets/` en `files`
  (`dev-tools/fix-wasm-pkg-files.mjs:40-43`).

### 1.3 `vantadb-node` (`vantadb-node/Cargo.toml` + `package.json`)

- `publish = false` (`vantadb-node/Cargo.toml:8`); **crate standalone, no miembro
  del workspace** (`vantadb-node/Cargo.toml:10-13`: `[workspace]` propio para
  aislar el cdylib del linker MSVC).
- `napi.targets` = **7 plataformas** (`vantadb-node/package.json:72-80`):
  win-msvc, linux-gnu, linux-musl, linux-arm64-gnu, linux-arm64-musl,
  darwin-arm64, darwin-x64.
- El loader generado (`vantadb-node/index.js` y `index.cjs`) hace detección de
  plataforma + musl a mano y **un solo tarball con los 7 `.node`** (modelo "fat
  single package", no el de napi-rs de paquetes-por-plataforma con
  optionalDependencies). El gate `Verify all targets present`
  (`release-npm-node.yml:202-224`) exige `count(*.node) >= napi.targets.length`
  antes de publicar.
- Expone `VantaDb` + alias `VantaDB` (reparado idempotentemente por
  `vantadb-node/scripts/patch-exports.mjs:12-31` porque `napi build` lo pierde).
- `engines.node >= 18` (`vantadb-node/package.json:82-84`).

### 1.4 Cómo se publican hoy (cadena)

`release.yml` (fan-out, `release.yml:171-207`) despacha tras el tag core:

1. `release-npm-wasm.yml -f package=both` → build wasm + publicar
   `vantadb-wasm`, luego reescribir dep y publicar `vantadb`.
2. `release-npm-node.yml -f publish=true` → matriz 7×, gate de targets, publicar
   `vantadb-node` (manual pre-pub: el dispatch está comentado en
   `release.yml:198`, ver `PUBLISH.md:217-224`).

La **matriz 7/7** vive en `release-npm-node.yml:42-65` (no en ci-rust/ci-fleet;
`ci-fleet.yml` tiene su propia matriz `os`×3 y la de adapters `compat-matrix`).
`ci-fleet.yml:246-265` ya corre `tsc --noEmit` sobre `vantadb-ts` (FIND-1023).

---

## §2 Diseño del paquete único `vantadb`

**Conclusión de viabilidad:** sí, un solo paquete puede despachar nativo en Node
y WASM en browser. La prueba es que `vantadb` **ya lo hace a nivel de API**
(`Client` vs `NativeVantaDB`); lo único que hoy lo parte es que los dos
runtimes viven en paquetes npm separados. La unificación es **empaquetado**, no
rediseño de API.

### 2.1 Detección de entorno: `exports` condicional

El mecanismo canónico de npm es el campo `exports` con condiciones ordenadas.
Propuesta para `vantadb/package.json`:

```jsonc
{
  "type": "module",
  "exports": {
    ".": {
      "types": "./dist/vantadb.d.ts",
      "browser": "./dist/vantadb.browser.js",   // WASM-only, sin tocar .node
      "node": "./dist/vantadb.js",              // dual: native lazy + wasm fallback
      "import": "./dist/vantadb.js",
      "require": "./dist/vantadb.cjs"
    },
    "./native": { "types": "./dist/native.d.ts", "import": "./dist/native.js" }
  }
}
```

- `browser` primero: los bundlers (Vite/Webpack/esbuild) resuelven la entrada
  WASM pura y **nunca** ven `require("./vantadb_native.*.node")`, evitando el
  error de bundling de binarios nativos.
- `node`/`import`: entrada dual que hace `import("vantadb-node")` lazy (como
  hoy `native.ts:353`) o, en la versión unificada, importa el loader nativo
  **embebido**.
- Un solo `types` en `.` más el `./native` para el backend async.

> **Decisión de implementación (JS-01B/C):** en vez de conservar el
> `import("vantadb-node")` externo, el loader nativo + los `.node` se venden
> dentro del propio `vantadb` (ver §2.2). Entonces la entrada `node` importa
> `./native/index.js` (embebido), no un paquete aparte.

### 2.2 Nativo (Node) vs WASM (browser) en un solo tarball

Dos sub-modelos posibles; ambos eliminan los 3 paquetes separados:

- **(A) Fat single package (recomendado).** El tarball de `vantadb` lleva: los
  `dist/` TS, el `.wasm` + glue (vendored de wasm-pack), los **7 `.node`** y el
  loader napi (index.js/index.cjs embebidos). Es exactamente el modelo que hoy
  usa `vantadb-node` (`release-npm-node.yml:177-190` descarga los 7 `.node` y
  `npm pack` los mete todos). Coste: tarball grande (~20-60 MB **estimado**).
  Beneficio: cero dependencias runtime, cero carrera de propagación
  (ETARGET/PUBLISH trap 5, `smoke-pack.mjs:29-53`), cero `optionalDependencies`.
- **(B) Platform packages vía optionalDependencies.** El modelo por-defecto de
  napi-rs: `vantadb` publica `vantadb-<platform>-<abi>` como
  `optionalDependencies` y el loader `require()`s el paquete correcto. Coste:
  recompone la "N paquetes" que JS-01 quiere eliminar, y reintroduce la carrera
  de versiones entre `vantadb` y sus optional deps (la misma que tumbó el 0.9.0
  dos veces, `PUBLISH.md:298`).

**Recomendación: (A)**. Sin usuarios activos, el tamaño no pesa; la simplicidad
de un solo artefacto sí. El gate de "los 7 `.node` presentes" se conserva
adaptado (§5).

### 2.3 Un solo `types` de entrada

Hoy hay **tres** superficies `.d.ts` (una por paquete) más el hand-written
`vantadb_wasm.d.ts`. Unificadas en una sola cadena:

- `dist/vantadb.d.ts` re-exporta `Client` + **`NativeVantaDB`** desde el
  top-level (hoy `NativeVantaDB` solo sale por `./native`; moverlo a `.` es un
  cambio de cara público sin usuarios que lo pague).
- El `.d.ts` del wasm se mantiene hand-written (`build-wasm-types.mjs`), pero se
  consume como módulo interno del paquete, no como paquete publicado.
- Los `type: import("vantadb-node").X` de `native.ts:32-43` pasan a tipos
  internos del paquete.

---

## §3 Nombre, versionado y estructura del monorepo

### 3.1 Nombre

**`vantadb`** (sin sufijo). Ya es el nombre del paquete fachada
(`vantadb-ts/package.json:2`) y el que la doc y `esm.sh` usan como canónico
(`vantadb-ts/README.md:10,120`). `vantadb-wasm` y `vantadb-node` se retiran de
npm como paquetes publicados y pasan a ser **crates internas de build** dentro
del monorepo (siguen compilando el `.wasm` y los `.node`, pero su salida se
consume dentro de `vantadb`, no se publica).

### 3.2 Estructura del monorepo

Opciones, de menor a mayor churn:

1. **(Recomendado) Mantener los tres directorios; solo cambia el destino del
   empaquetado.** `vantadb-wasm/` y `vantadb-node/` siguen siendo los build
   dirs del `.wasm` y los `.node`; un paso nuevo copia sus artefactos a
   `vantadb/vendor/wasm/` y `vantadb/vendor/native/` antes de `npm pack`. El
   cambio es: `package.json` de `vantadb` declara esos `vendor/` en `files` y
   deja de declarar deps externas. Menor diff, menos riesgo, los CI existentes
   (`ci-fleet.yml`, `release-npm-wasm.yml`, `release-npm-node.yml`) siguen
   construyendo igual.
2. (Alternativa) Un nuevo `js/` que unifique `vantadb-ts` + consuma los build
   dirs. Más limpio a futuro, pero reubica `src/`, tests y ejemplos, y obliga a
   reescribir paths en `ci-fleet.yml`, `sync-workspace-version.mjs`,
   `llms.txt`, y los 3 READMEs. No aporta nada funcional para un paquete sin
   usuarios.

**Recomendación: opción 1** (mover artefactos, no directorios). La opción 2 es
un refactor cosmético sin beneficio medible.

### 3.3 Versionado

Dos caminos, ambos válidos sin usuarios:

- **(Recomendado) Alinear con el semver del core.** `vantadb` sigue a
  `[workspace.package]` como hoy. `sync-workspace-version.mjs` ya lo cubre
  (`vantadb-ts/package.json` es target nº1, `sync-workspace-version.mjs:351-357`)
  y `check-npm-versions.mjs` ya lo gatea (`check-npm-versions.mjs:43-48`). Cero
  maquinaria nueva. El "romper compat" del owner se materializa como un
  **cambio de nombre sin bump semver**: los tres nombres viejos desaparecen y
  `vantadb` sigue su tren.
- (Alternativa) **Arrancar en `1.0.0`** desacoplado del core. Requiere: sacar
  `vantadb-ts/package.json` de `sync-workspace-version.mjs` y de
  `check-npm-versions.mjs` (dejarían de ownershipar la versión npm), decidir
  una cadencia npm propia, y romper la invariante "un release = una versión en
  todos los registries" que `release-manifest.json` y `verify-release.ps1`
  asumen. **Coste alto, beneficio cosmético.**

**Recomendación: alinear con el core.** Si el owner quiere `1.0.0` visible en
npm, la vía barata es dejar que el core llegue a `1.0.0` (el plan 1.0 ya
existe) y `vantadb` lo siga — no bifurcar el semver npm.

> **Fricción de `engines` a resolver (JS-01C):** `vantadb` exige Node ≥22.19
> (`vantadb-ts/package.json:7`) y `vantadb-node` ≥18 (`vantadb-node/package.json:82-84`).
> En el paquete único, el loader nativo soporta ≥18 y la fachada ESM vía
> `import` también; solo `require(esm)` exige ≥22.19. Decisión owner: unificar
> `engines.node` a `>=18` (más permisivo, alineado al nativo) o mantener
> `>=22.19`.

---

## §4 Checklist de actualización (todo lo que hay que tocar)

| Zona | Archivo(s) | Cambio |
|---|---|---|
| **Manifiesto npm** | `vantadb-ts/package.json` | `exports` condicional (§2.1), `files` con `vendor/`, quitar deps externas, unificar `engines` |
| **Build wasm** | `vantadb-wasm/` + `dev-tools/build-wasm-types.mjs`, `dev-tools/fix-wasm-pkg-files.mjs` | La salida `pkg/` pasa a `vantadb/vendor/wasm/`; los scripts apuntan al nuevo destino |
| **Build nativo** | `vantadb-node/` + `scripts/patch-exports.mjs` | La salida `.node` + `index.*` pasa a `vantadb/vendor/native/` |
| **Workflows release** | `release-npm-wasm.yml`, `release-npm-node.yml` | Fusionar en un único `release-npm.yml` (build wasm + matriz 7× + un solo publish) |
| **Fan-out** | `release.yml:197-202` | Despachar un solo workflow npm |
| **Verificación post-release** | `release-manifest.json:34-38,80-82` | De 3 entradas npm a 1 (`vantadb`); `vantadb-wasm`/`vantadb-node` pasan a `documented_only` o se borran |
| **Sync de versiones** | `scripts/docs/sync-workspace-version.mjs` | Targets 1,2,11 (`vantadb-ts/package.json`, `vantadb-node/package.json`, lockfile) → un solo target si el paquete único se llama `vantadb` |
| **Gate de versiones** | `scripts/docs/check-npm-versions.mjs:43-60` | `TARGETS` de 2 paquetes npm a 1 |
| **CI TS** | `ci-fleet.yml:246-265` | El typecheck sigue sobre `vantadb-ts` (o el nuevo dir); sin cambios de fondo salvo paths |
| **Docs API** | `docs/api/TS_SDK.md`, `docs/api/NODE_SDK.md`, `docs/api/BINDINGS_NAMESPACES.md` | Fusionar NODE_SDK dentro de TS_SDK (o reescribir como "backend nativo" §); actualizar el mapa de namespaces |
| **READMEs** | `vantadb-ts/README.md` (§"vantadb vs vantadb-node"), `vantadb-node/README.md`, `vantadb-wasm/README.md` | Reescribir el modelo de dos paquetes → un paquete con dos backends |
| **Índice** | `llms.txt` (líneas 264,281,284-285,295,573-575) + `docs/index.md` | Quitar/renombrar entradas `vantadb-node`/`vantadb-wasm` como paquetes npm |
| **Ejemplos** | `vantadb-ts/examples/**`, `vantadb-wasm/demo/` | Actualizar imports si cambia la ruta `./native` → top-level |
| **Tests bindings** | `vantadb-ts/tests/`, `vantadb-ts/src/__tests__/parity.test.ts`, `vantadb-node/tests/` | Verificar imports y el smoke de ambos backends desde el paquete único |
| **crates publish=false** | `Cargo.toml`, `vantadb-node/Cargo.toml:8`, `vantadb-wasm/Cargo.toml:12`, `release-plz.toml:53-58` | Sin cambio funcional: los dos crates ya son `publish=false`/`release=false`; solo se confirma la invariante |

> Nota sobre "los 8 crates `publish=false`": el recuento real es **12**
> (`PUBLISH.md:410-444` + `vantadb-wasm/threads-kernel`). JS-01 **no** altera
> ese inventario: los crates nativos y wasm ya son `publish = false` y siguen
> siéndolo; lo que cambia es que su salida deja de publicarse a npm como
> paquetes propios.

---

## §5 Riesgos y mitigaciones

El publish de npm ya cayó **3 veces** en un día (pre-flight, `PUBLISH.md:25-78`).
Los riesgos específicos de mover la distribución, y su mitigación:

| # | Riesgo | Mitigación (mecánica, gateable) |
|---|---|---|
| 1 | **Carrera de propagación** (ETARGET): el smoke instala una versión recién publicada. En el paquete único **desaparece** el dep `vantadb-wasm@^X` → ya no hay nada que resolver del registry. | `smoke-pack.mjs` deja de reescribir deps; el backoff de instalación se elimina |
| 2 | **`snippets/` omitidos del tarball** (ERR_MODULE_NOT_FOUND, rompió 0.6.0) | `fix-wasm-pkg-files.mjs` se ejecuta sobre `vantadb/package.json` vendored; `npm pack --dry-run` verifica `snippets/` |
| 3 | **`.d.ts` autogenerado `any`** (autocomplete roto) | `build-wasm-types.mjs` se mantiene, apuntando al vendored; gate `--check` |
| 4 | **Alias `VantaDB` perdido** por `napi build` | `patch-exports.mjs` se conserva, aplicado al loader embebido |
| 5 | **`engines.node` perdido** del tarball (TS-05 / STABLE-06) | Gate `Verify package.json integrity` se conserva en el nuevo workflow |
| 6 | **Matriz recortada** → tarball sin `.node` para darwin/arm64/musl | Gate `Verify all targets present` (`release-npm-node.yml:202-224`) se porta al workflow unificado, contando los 7 `.node` vendored |
| 7 | **Primer publish de un paquete "nuevo"** (`vantadb` ya existe, así que no aplica; pero `vantadb-wasm`/`vantadb-node` se retiran) | Retirar paquetes npm es acción del owner (2FA interactiva), no CI — ver §6 tarea JS-01H |
| 8 | **Smoke solo Node, no browser** → regresión de bundling no detectada | Añadir smoke browser (import + `Client.create()` en un runner headless o vía `esm.sh`) al pipeline pre-publish |
| 9 | **`publint` no corre** → `exports` mal formado pasa al registry | Gate `npx publint` sobre el tarball empaquetado antes de `npm publish` |

**Pruebas mínimas pre-publish (gate obligatorio del paquete único):**
`npm pack --dry-run` (contenido) → `npx publint` (contrato `exports`) → import
real en Node (`Client` + `NativeVantaDB`) → import real en browser (`Client`
WASM). El fan-out 7/7 se conserva como job de build, no de publish.

---

## §6 Tareas atómicas

Cada tarea: ID, título, zona, esfuerzo, dependencias, contrato/medición de
cierre. Esfuerzo: **S** (≤1 día) · **M** (1–3 días). Orden por dependencias.

| # | ID | Título | Zona | Esf. | Depende de | Contrato de cierre |
|---|---|---|---|---|---|---|
| 1 | JS-01A | ADR de distribución unificada (registra 1-paquete + nombre `vantadb` + versionado alineado al core + modelo fat) | docs | S | este research | `docs/dev/architecture/adr/ADR-NNN-*.md` aprobado; cita este doc como fuente |
| 2 | JS-01B | Vendor del build WASM dentro de `vantadb` (`vendor/wasm/`) | packaging | M | JS-01A | `npm pack --dry-run` incluye `vantadb_wasm_bg.wasm` + `.d.ts` + `snippets/`; `build-wasm-types.mjs`/`fix-wasm-pkg-files.mjs` apuntan al destino nuevo |
| 3 | JS-01C | Vendor del loader nativo + 7 `.node` dentro de `vantadb` (`vendor/native/`) + `exports` condicional | packaging | M | JS-01A | import real Node carga nativo; bundle browser no incluye `.node`; `patch-exports.mjs` aplicado; `engines` unificado (decisión owner §3.3) |
| 4 | JS-01D | Un solo `types` + re-export `NativeVantaDB` desde top-level | typescript | S | JS-01B, JS-01C | `npx tsc --noEmit` verde; `import { Client, NativeVantaDB } from "vantadb"` resuelve tipos sin `./native` |
| 5 | JS-01E | Fusionar `release-npm-wasm.yml` + `release-npm-node.yml` en un `release-npm.yml` único | ci | M | JS-01B, JS-01C, JS-01D | un solo workflow con build wasm + matriz 7× + un `npm publish`; gate de targets portado; smoke Node + browser |
| 6 | JS-01F | Actualizar `release-manifest.json` + `sync-workspace-version.mjs` + `check-npm-versions.mjs` a un solo paquete npm | scripts | S | JS-01E | `verify-release.ps1` espera 1 entrada npm; `check-npm-versions` gatea 1 manifest |
| 7 | JS-01G | Docs: fusionar `NODE_SDK.md` en `TS_SDK.md`, reescribir `BINDINGS_NAMESPACES.md`, READMEs, `llms.txt`, ejemplos | docs | M | JS-01D | `check-docs.mjs` y `check-links.mjs` verdes; `llms.txt` sin referencias a `vantadb-node`/`vantadb-wasm` como paquetes npm |
| 8 | JS-01H | Retirar `vantadb-wasm` y `vantadb-node` de npm (deprecate + notice) | release | S (owner) | JS-01E, JS-01G | `npm deprecate` ambos con mensaje de migración a `vantadb`; acción 2FA del owner, no CI |
| 9 | JS-01I | Smoke integral pre-publish (publint + pack + import Node/browser + fan-out) | verification | S | JS-01E | gate verde sobre un `npm pack` del paquete único en un dir limpio |
| 10 | JS-01J | Cerrar `require`/CJS: ESM-only con `engines >=22.19` y sin condición `require`, **o** doble build (`tsc` CJS sin dependencia nueva) con `engines >=18` | packaging | S | JS-01A | `require('vantadb')` funciona en todo el rango de `engines` declarado, o no existe la condición `require`; test en Node 18/20/22 |
| 11 | JS-01K | Smoke Electron/asar: los `.node` vendored se desempacan (`asarUnpack`) y cargan desde un `.asar` | packaging | S | JS-01C | `test:electron:asar` verde sobre el paquete único, o Electron declarado no soportado en el README |
| 12 | JS-01L | Matriz de paridad versionada + gate que falla si cambia sin actualizarse (§9 D4) | verification | M | JS-01A | `docs/api/BINDINGS_PARITY.md` con la matriz de capacidades · wasm · native · y un test/script que la compara con las superficies reales |
| 13 | JS-01M | Medir el tamaño real del tarball antes y después del vendor | verification | S | JS-01B, JS-01C | `npm pack --dry-run` reporta el tamaño; el número se publica en la ADR (hoy es estimación: 15-35 MB) |
| 14 | JS-01N | Cerrar los gaps de paridad declarados en la matriz antes de fusionar los workflows (§9 D4) | bindings | L | JS-01L | `search_vector` en nativo · `memory_recall`/`context_assemble`/`consolidate`/`reinforce` envueltos en TS · `embed_texts`/`verify_export_integrity` en ambas rutas · export/import y audit/repair en nativo |

> **Nota de H-03:** ninguna tarea publica ni commitea por sí sola. La fase de
> ejecución cierra commits locales vía `dev-tools/git-commit-isolated.ps1`; el
> push/tag/publish es del lead con instrucción explícita del owner.

---

## §7 Recomendación

**Un solo paquete `vantadb`** (no dos bajo namespace).

Justificación:

1. **El namespace (`vantadb` + subpath `vantadb/native`) ya existe** como
   contrato público (`vantadb-ts/package.json:11-27`). Dos paquetes bajo
   namespace (`vantadb` + `vantadb/native` como paquete aparte) no aporta nada:
   reintroduce exactamente la dependencia entre paquetes y la carrera de
   versiones que JS-01 quiere eliminar.
2. **La fachada ya está construida**: `Client` (WASM) y `NativeVantaDB`
   (nativo) conviven en `vantadb-ts/src/`. Lo único que los parte es que los
   dos runtimes viven en paquetes npm separados. Unificarlos es empaquetado, no
   rediseño.
3. **El riesgo se reduce, no aumenta**: un solo artefacto mata la carrera
   ETARGET (trap 5), el `optionalDependencies` fallback (FIND-550) y el
   acoplamiento de versiones entre 3 registries — tres de las causas de los 3
   publishes fallidos del 0.9.0 (`PUBLISH.md:25-78`).
4. **Coste del tamaño** (~20-60 MB **estimado** por los 7 `.node`) es
   irrelevante sin usuarios activos, y reversible: si un día importa, se migra
   al modelo napi-rs de paquetes-por-plataforma (§2.2-B) sin tocar la API.

Modelo elegido: **fat single package**, WASM vendored + 7 `.node` vendored,
versión alineada al `[workspace.package]`, nombre `vantadb`, sin migración de
los nombres previos.

---

## §8 Revisión 2026-12-08: hallazgos sobre la spec

> Revisión contra HEAD de los manifiestos, la fachada TS, los workflows de release, `release-plz.toml`, `release-manifest.json`, `sync-workspace-version.mjs` y `check-npm-versions.mjs`. No se re-auditaron los 9,2k de `vantadb-ts/src` completos: se leyeron los puntos citados.

### 8.1 Inconsistencias (spec vs código)

1. **El `exports` propuesto (§2.1) asume un `./dist/vantadb.cjs` que no existe** ni tiene tarea que lo construya. Hoy `"require"` apunta al `.js` ESM (`vantadb-ts/package.json:15`) y el build es `tsc` ESM-only (`"type": "module"`). → cubierto por `JS-01J`.
2. **`engines >=18` unificado + `require` de ESM = roto en Node 18/20.** Las dos decisiones (`engines` §3.3 y formato) no se pueden tomar por separado. → `JS-01J`.
3. **El `exports` propuesto elimina el subpath `./types`** que existe hoy (`:17-21`). Es breaking y no estaba declarado; conservarlo como alias o documentarlo en `JS-01D`.
4. **`os`/`cpu` del paquete nativo no se discuten.** `vantadb-node/package.json:85-93` declara `win32/darwin/linux` y `x64/arm64`: heredarlos en el paquete unificado bloquearía instalaciones en plataformas donde el WASM sí funciona. **No heredarlos.**
5. **Electron/asar ausente.** Existen `test:electron:asar` y la devDep `@electron/asar`: un `.node` dentro de un `.asar` no se puede cargar sin `asarUnpack`. → `JS-01K`.
6. **Falta `aarch64-pc-windows-msvc`** en los 7 targets (`vantadb-node/package.json:72-80`): Windows ARM cae al WASM. Es decisión, no bug.
7. **Recuento de crates `publish=false` discrepante: esta spec dice 12, `FIND-980` dice «2 de 8».** Uno está desactualizado; corregirlo al ejecutar `JS-01F`.
8. **`JS-01H` («deprecate + notice») choca con la premisa «no hay usuarios».** Puede simplificarse a «deprecar o dejar con notice, según lo que npm permita»; sigue siendo 2FA del owner.
9. **`JS-01` no resuelve `JS-02`.** Tras unificar el paquete seguirán la API sync (WASM) y la async (napi): un paquete, dos contratos de API. Declararlo en el resultado.

### 8.2 Casos que faltaba cubrir

- Build CJS (lo asume el `exports` propuesto) → `JS-01J`.
- `engines` ligado a `require` → `JS-01J`.
- Electron/asar → `JS-01K`.
- `os`/`cpu` en el paquete unificado → no heredarlos.
- Métrica de tamaño del tarball (hoy 20-60 MB es **estimación**): añadir al smoke de `JS-01I` el tamaño reportado por `npm pack` para poder afirmar o refutar el «irrelevante sin usuarios».

### 8.3 Relación del módulo JS final con el proyecto

```
crates.io/core (vantadb) ─ el motor Rust; no cambia
   ├── vantadb-wasm  (binding wasm-bindgen, publish=false, release=false)
   ├── vantadb-node  (binding napi, crate standalone, publish=false)
   └── npm `vantadb` (vantadb-ts) = paquete único: dist TS + vendor/wasm + vendor/native
          · Client (WASM, sync) y NativeVantaDB (nativo, async) en la misma import
          · un tarball, un workflow de release, una entrada en release-manifest

   Otros consumidores JS: ninguno. Python va por vantadb-python (PyO3).
   MCP y server son Rust; no consumen el paquete npm.
```

- El core no se toca: la unificación ocurre en la capa npm.
- `vantadb-wasm`/`vantadb-node` dejan de ser paquetes públicos pero siguen siendo crates de build; `publish=false` no cambia.
- Un solo artefacto = una sola fila en `release-manifest.json` y menos superficie para `verify-release.ps1`.
- La versión sigue al workspace (`sync-workspace-version` target 1, `check-npm-versions`): se conserva «un release = una versión en todos los registries».
- El nombre `vantadb` se comparte entre crate Rust y paquete npm: en la documentación, desambiguar siempre («el crate» vs «el paquete npm»).

---

## §9 Decisiones del owner (2026-12-08)

| D | Pregunta | Decisión | Consecuencia en la spec |
|---|---|---|---|
| D1 | ¿Una API o dos en el paquete único? | **Las dos, documentadas**: `Client` (WASM, sync) y `NativeVantaDB` (nativo, async); unificar la forma de la API es `JS-02`, aparte | El README y la doc declaran dos contratos sobre un paquete; no se rediseña la fachada aquí |
| D2 | Fuente de verdad de tipos | **TypeScript es la única fuente pública** (`vantadb-ts/src`); los `.d.ts` de wasm (a mano, 1.008 L) y nativo (generado, 805 L) quedan internos | `JS-01D` publica solo la cadena TS; los otros dos no se exportan como superficies |
| D3 | Subpaths | **Top-level + `./native` + `./wasm`**; `./types` se conserva como alias o se elimina como breaking declarado | Quien corre en servidor no carga el `.wasm`; quien corre en navegador no toca el `.node` |
| D4 | Política de paridad | **Paridad obligatoria antes de unificar** | Nace `JS-01L` (matriz + gate) y `JS-01N` (cerrar gaps) ANTES de `JS-01E` |
| D5 | `os`/`cpu` | **No heredarlos** | `JS-01C` no los copia al paquete único |
| D6 | `threads-kernel` | **Queda como spike documentado**, sin integrar | No entra en el paquete; se documenta en el README del wasm |
| D7 | Windows ARM | **Se declara que usa el backend WASM** | La matriz sigue con 7 targets; el README lo dice |

## §10 Investigaciones (2026-12-08): resultados con evidencia

| # | Pregunta | Resultado medido |
|---|---|---|
| 1 | ¿Qué bundlers respetan `browser`? | **Vite**: condiciones por defecto del cliente `['module','browser','development\|production']` (doc oficial de `resolve.conditions`). **esbuild**: con `platform=browser` incluye `browser`; con `platform=node` incluye `node` (doc del API `Platform`). **webpack**: expone `browser`/`node`/`electron`/`worker` según el target y **el orden de condiciones importa**; `exports` gana sobre `main`/`module`/`browser` (guía Package exports). **Next.js**: el servidor corre sobre Node, así que resuelve con `node`; el bundle de cliente usa `browser`. Conclusión: poner `browser` ANTES de `node` en `exports` es lo que evita bundlear `.node` en el cliente. |
| 2 | Rango de `require(esm)` | Habilitado por defecto en **Node 22.12.0** (release notes: «require(esm) is now enabled by default»; antes requería `--experimental-require-module`, y 20.x lo recibió en su rama LTS). Existe la condición `"module-sync"` para detectar soporte. El `engines >=22.19` actual es más estricto que lo que el feature exige; `>=22.12` basta para `require(esm)` (la cifra exacta la cierra `JS-01J`). |
| 3 | `.node` dentro de asar | **Funciona sin unpack**: Electron extrae el fichero a un temporal para `process.dlopen` (usado por `require` de módulos nativos) según la doc oficial de ASAR. Pero `--unpack *.node` (asarUnpack) es la práctica recomendada: evita overhead y falsos positivos de antivirus. `JS-01K` debe probar `test:electron:asar`; retirar «obligatorio» de la afirmación previa: es recomendable, no imprescindible. |
| 4 | Tamaño real del tarball | Medido hoy: `vantadb-wasm/pkg` = **3,96 MB** (17 ficheros; `.wasm` 3,81 MB, ~739 KB gzip según el README); los `.node` del nativo en local suman **~7,5 MB** para las 7 plataformas (varían 0,6-8,1 MB). Estimación del fat tarball: **15-35 MB**, a confirmar con `JS-01M` cuando exista el vendor. |
| 5 | Gates `publint` y `attw` | **Corridos hoy sobre `vantadb-ts`**: `publint` → **FAIL** con exactamente 2 errores (`vantadb-wasm` y `vantadb-node` citan `file:` que no funciona para el usuario final: desaparece al vendorear). `attw --pack .` → **node10: falla** · **node16 (CJS): avisa ESM (solo import dinámico)** · **node16 (ESM): verde** · **bundler: verde**. Eso confirma con herramienta real el problema que `JS-01J` debe cerrar (hoy el `require` resuelve a un fichero ESM). |
| 6 | `@emnapi/runtime` peer | Es dependencia de **`@napi-rs/cli`** (herramienta de build, `devDependencies`), no del paquete publicado (`vantadb-node/node_modules/@napi-rs/cli/package.json:70,79,95`). Al vendorear los binarios **desaparece del artefacto**. Solo hace falta para builds napi sobre wasm32, que no es nuestro caso (el wasm usa wasm-bindgen). |

## §11 Orden recomendado (revisado con D4 = paridad obligatoria)

```
1. JS-01A  ADR con D1-D7                                               (bloquea)
2. JS-01L  matriz de paridad + gate
3. JS-01N  cerrar gaps de paridad (search_vector/nativo, cognitive en TS, embed/verify, export/import)
4. JS-01B/C  vendor wasm y nativo                                       (mecánico, en paralelo)
5. JS-01D  tipos únicos (fuente TS)
6. JS-01J/K  require/CJS y Electron/asar
7. JS-01E/F  workflow único y manifiesto
8. JS-01G/M  docs y tamaño · JS-01I smoke integral
9. JS-01H  retiro de nombres viejos (owner, 2FA)
```
