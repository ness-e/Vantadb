---
title: "Dependabot vs cargo-deny: 22 alertas npm que ningún gate mira"
kind: review
status: active
description: "Las 22 alertas open de Dependabot son 100% npm dev-only (20 en vantadb-node, 2 en vantadb-ts), 0 de Rust. cargo-deny no está roto: no puede ver package-lock.json. El defecto es de cobertura del gate, no de política."
tags: [audit, security, supply-chain, dependencies, ci]
---

# Dependabot vs `cargo-deny`: 22 alertas npm que ningún gate mira

**Alcance:** los 22 alerts `open` del repo `ness-e/Vantadb` (rama default `main`), leídos vía
`gh api repos/ness-e/Vantadb/dependabot/alerts`; `deny.toml`; `.cargo/audit.toml`;
`osv-scanner.toml`; `.github/workflows/ci-rust.yml`; `.github/dependabot.yml`;
`vantadb-node/{package.json,package-lock.json}`; `vantadb-ts/{package.json,package-lock.json}`.
**Modo:** read-only. No se bumpeó ninguna dependencia, no se tocó `Cargo.lock`,
`package-lock.json` ni `deny.toml`. Cada acción del §Top 3 queda para que la ejecute otro rol.
**Fecha:** 2026-12-06 · **Fila:** `AUDIT-2026-12-06-deps`.

---

## Veredicto

**El banner no exagera: las 22 existen, y las 22 son npm `development`.** Cero Rust, cero
runtime, cero alcanzables desde código propio. Lo que sí está mal no es la cuenta de
Dependabot — es que **el gate que declaramos verde ("Dependency Policy Check", required) no
mira ninguno de los cuatro lockfiles npm del repo**, y que el canal de alertas tiene
`open-pull-requests-limit: 0`, así que ninguna de las 22 tiene camino automático a su fix.
Un gate required verde sobre un ecosistema que no audita es peor que no tener gate: da
cobertura falsa y desvía el triage.

Los 22 alerts verificados contra `origin/main` (el lock que el build realmente resuelve) son
**todos alcanzables en version**: `tar 7.5.24`, `cross-spawn 7.0.6`, `minimatch 9.0.9` /
`10.2.6`. No hay ninguno fantasma ni stale.

---

## 1. Las 22, con datos de la API

Totales, medidos con `group_by` sobre los `open`:

| Severidad | n |
|---|---|
| critical | 2 |
| high | 17 |
| medium | 3 |
| **total** | **22** |

Reparto por manifiesto — **el 100% es npm**:

| Manifiesto | n | Scope GitHub |
|---|---|---|
| `vantadb-node/package-lock.json` | 20 | `development` (×20) |
| `vantadb-ts/package-lock.json` | 2 | `development` (×2) |

Ninguno de los 22 es un crate del workspace: son tres paquetes npm de terceros
(`cross-spawn`, `tar`, `minimatch`). El repo además tiene 7 `Cargo.lock` (raíz,
`vantadb-node`, `providers/{openai,ollama,litellm}`, `fuzz`, `vantadb-wasm/threads-kernel`)
y **ninguno aporta un alert open**: los 100 alerts totales del repo, en Rust, están todos
`fixed`. Eso se lee como que `cargo audit` + `cargo deny` + OSV **sí funcionan** en su dominio.

### 1.1 `cross-spawn` — 4 alerts (2 critical, 2 high)

Instalado: `7.0.6` en ambos lockfiles. Parche: `7.1.0` (**patch**, semver-compatible).

| # | Sev | Manifiesto | Rango vulnerable | GHSA | Cadena (todo dev) |
|---|---|---|---|---|---|
| 130 | critical | `vantadb-ts` | `>= 7.0.0, < 7.1.0` | GHSA-ghv9-86vm-4v8m | `eslint` → `cross-spawn` |
| 109 | critical | `vantadb-node` | `>= 7.0.0, < 7.1.0` | GHSA-ghv9-86vm-4v8m | `builder-util` → `app-builder-lib` → `electron-builder` |
| 132 | high | `vantadb-ts` | `>= 7.0.4, < 7.1.0` | GHSA-m6qr-m48x-3xhh | `eslint` → `cross-spawn` |
| 131 | high | `vantadb-node` | `>= 7.0.4, < 7.1.0` | GHSA-m6qr-m48x-3xhh | `@malept/cross-spawn-promise` → `@electron/rebuild` → `electron-builder` |

Las dos críticas son **inyección de comandos en Windows al spawnear `.bat`**: el vector es un
argumento controlado por un tercero que llegue al proceso hijo. En este repo el proceso hijo
lo arma `electron-builder`/`eslint` con argumentos propios, no con input de usuario ni de
red, y no hay camino desde la API pública de `vantadb` ni de `vantadb-node` hacia
`cross-spawn`. Riesgo real: **runner de CI / máquina de dev**, no usuario final.

### 1.2 `tar` — 16 alerts (15 high, 1 medium)

Instalado: `7.5.24` en `vantadb-node`. Parche: `8.0.0` (15) y `8.0.2` (1) — **major**.
Cadena: `tar` ← `app-builder-lib@26.18.0` ← `electron-builder` (devDep) **y** `tar` ←
`node-gyp` ← `@electron/rebuild` ← `electron-builder`.

| # | Sev | Rango vulnerable | Parche | GHSA | Resumen |
|---|---|---|---|---|---|
| 123 | high | `< 8.0.0` | 8.0.0 | GHSA-mpg7-vg3p-wc3m | newline injection en PAX → forja de atributos → **RCE en postinstall en Windows** |
| 122 | high | `< 8.0.0` | 8.0.0 | GHSA-ffhw-4r4q-5cwv | PAX global inyecta `linkpath` del atacante |
| 127 | high | `< 8.0.0` | 8.0.0 | GHSA-wpwg-r92p-fjjh | truncación por NUL en ustar/GNU/PAX |
| 126 | high | `>= 7.5.0, < 8.0.0` | 8.0.0 | GHSA-rgjp-p5j7-w36x | PAX parseado por newline en vez de longitud |
| 125 | high | `< 8.0.0` | 8.0.0 | GHSA-qv2w-fc3h-pm27 | framing diferencial PAX vs GNU |
| 124 | medium | `>= 7.0.0, < 8.0.0` | 8.0.0 | GHSA-p96f-8xj2-g85p | reaplicación del tamaño PAX → smuggling de metadata |
| 121 | high | `< 8.0.2` | 8.0.2 | GHSA-7c32-79xj-j3jp | archive chico agota CPU/memoria |
| 119 | high | `< 8.0.0` | 8.0.0 | GHSA-mhqm-9wj8-w7r4 | bypass de contención symlink + `..` |
| 118 | high | `>= 7.5.5, < 8.0.0` | 8.0.0 | GHSA-jmj2-9c5q-vw73 | bypass vía entry terminando en `/.` |
| 117 | high | `< 8.0.0` | 8.0.0 | GHSA-hqgx-p3r3-2cfg | `SymbolicLink` escapa el dir en no-Windows |
| 116 | high | `< 8.0.0` | 8.0.0 | GHSA-gvrf-jx37-rjv5 | check léxico: `..` tras symlink in-archive |
| 115 | high | `>= 7.5.22, < 8.0.0` | 8.0.0 | GHSA-6wwr-g865-f46r | target anidado escapa el root |
| 114 | high | `>= 7.5.5, < 8.0.0` | 8.0.0 | GHSA-4pf9-5fpx-xmr6 | cadena de symlinks escapa |
| 113 | high | `>= 7.5.5, < 8.0.0` | 8.0.0 | GHSA-3wwj-8j6r-q339 | regresión: contención bypass con symlinks encadenados |
| 112 | high | `>= 7.5.22, < 8.0.0` | 8.0.0 | GHSA-98v3-7xjr-fg83 | deadlock permanente en extracción async |
| 111 | high | `>= 7.5.22, < 8.0.0` | 8.0.0 | GHSA-25mm-r35j-6hgm | `UnpackSync` nunca completa |

Casi todos son **escritura fuera del directorio de extracción** (`tar.x` sobre un archivo
malicioso). `tar` se ejecuta en este repo exactamente en un sitio: `npm ci` sobre
`vantadb-node` (`ci-fleet.yml:249`, `release-npm-node.yml:96`, `:151`). Modelo de amenaza
correcto: **un tarball de dependencia comprometido se extrae en un runner de CI o en la
máquina de un dev**. `tar` nunca se invoca en un proceso del producto.

### 1.3 `minimatch` — 2 alerts (2 medium)

Instalado: **`11.0.9` deduplicado arriba, pero los alerts pegan en copias anidadas**:
`@electron/universal/node_modules/minimatch=9.0.9` y
`app-builder-lib/node_modules/minimatch=10.2.6`.

| # | Sev | Rango vulnerable | Parche | GHSA | Resumen |
|---|---|---|---|---|---|
| 110 | medium | `>= 7.4.0, <= 11.0.7` | 11.0.8 | GHSA-c859-jr93-m5j4 | `minimatch.escape()` matchea de más o de menos |
| 108 | medium | `>= 7.0.0, < 11.0.1` | 11.0.1 | GHSA-g3hv-75wg-m249 | DoS por amplificación de `globparts` |

**Trampa de lectura:** quien haga `grep minimatch package-lock.json`, vea `11.0.9` y concluya
"stale" se equivoca. `11.0.9` está fuera de rango, `9.0.9` y `10.2.6` están dentro, y son
copias reales del árbol. Los dos alerts son legítimos.

El override que `vantadb-ts/package.json:77-83` ya declara (`"minimatch": ">=11.0.7"`) es
justamente lo que impidió que `vantadb-ts` tuviera estos dos. `vantadb-node` no lo tiene.

---

## 2. Por qué `cargo-deny` está verde (y por qué no es mentira)

**No hay `ignore` de npm en `deny.toml`, ni `advisories` deshabilitado, ni un lock
equivocado.** `cargo-deny` está bien configurado y no cubre esto porque **no puede**:
lee manifiestos Cargo, no `package-lock.json`.

Evidencia medida, archivo:línea:

| Qué | Dónde | Qué dice |
|---|---|---|
| `[advisories]` habilitado | `deny.toml:1-7` | `version = 2`, `unmaintained = "all"`. Activo, no deshabilitado. |
| `ignore` real | `deny.toml:8-52` | Solo `RUSTSEC-2026-0543` (chrono) y `RUSTSEC-2023-0089` (atomic-polyfill). Ambos RustSec, ambos Rust, ninguno relacionado con npm. |
| Triage espejo | `.cargo/audit.toml:6-44` | 3 ignores RustSec. Ninguno npm. |
| `cargo audit` en CI | `ci-rust.yml:1662` | `run: cargo audit` — audita el `Cargo.lock` de la raíz, por definición. |
| `cargo deny check` en CI | `ci-rust.yml:1831` | Job `deny` / "Dependency Policy Check", **required**. Aplica `deny.toml` a manifiestos Cargo. |
| El único scanner que *podría* leer npm | `ci-rust.yml:1690` | `osv-scanner scan source --lockfile ./Cargo.lock --config ./osv-scanner.toml ./` — **pinneado a `Cargo.lock`**. |
| Y está dicho explícitamente | `ci-rust.yml:1668-1669` + `osv-scanner.toml:6-7` | "Scope is the root `./Cargo.lock` (config does not propagate to `desktop/`, `fuzz/`, `providers/`, `vantadb-node/` — separate lockfiles)". |
| `npm audit` en CI | ninguno | `rg "npm audit" .github/workflows/` → 0 hits. Los únicos matches de `package-lock` son `cache-dependency-path` (`ci-fleet.yml:233-235`). |
| Canal de fix automático | `dependabot.yml:88` y `:104` | `open-pull-requests-limit: 0` para `/vantadb-ts` y `/vantadb-node`. Alerta sí, PR no. |

**Conclusión medida:** cuatro lockfiles npm (`vantadb-node`, `vantadb-ts`,
`benchmarks`, `examples/typescript`) no están cubiertos por **ningún** scanner del CI, y los
dos del repo que producen paquetes publicados en npm tienen el canal de auto-PR apagado. Las
22 alertas no son un gate roto: son 22 cosas que el gate nunca iba a ver, en un canal donde
nadie las va a arreglar solo.

**Esto ya pasó antes y el mecanismo es el mismo.** El `deny.toml:31-34` y el
`osv-scanner.toml` documentan el caso Tauri/glib como "root graph cannot reach glib" — la
política se diseñó consciente del no-solapamiento de lockfiles. Lo que faltó fue la otra
mitad: si el gate no cubre un ecosistema, alguien tiene que cubrirlo.

**Corolario incómodo:** `vantadb-ts/package.json:63-66` declara dependencias **runtime**
(`vantadb-wasm`, `vantadb-node`, ambas `file:`). Hoy no aportan advisories abiertos, pero
confirmaría que un futuro advisory runtime de npm en el SDK tampoco lo vería nadie. La brecha
no es solo de dev-deps.

---

## 3. Priorización

**Riesgo real de las 22: cero exposición a usuario final.** Evidencia:

- `vantadb-node/package.json:52-59` — los tres paquetes están en `devDependencies`, y el
  paquete **no tiene clave `dependencies`**. Un consumidor de `vantadb-node` que hace
  `npm i vantadb-node` instala **cero** dependencias runtime: no hay `tar`, ni `cross-spawn`,
  ni `minimatch` en su árbol.
- `vantadb-node/package.json:38-44` — `files` publica solo `index.{js,cjs,d.ts}`, `*.node`,
  `README.md`. `node_modules` nunca viaja en el tarball.
- `vantadb-ts/package.json:28-32` — `files: ["dist/", "README.md", "LICENSE"]`.
- Los 22 alerts vienen marcados `.dependency.scope = "development"` por GitHub.

**Riesgo real = supply chain de build.** `tar` y `cross-spawn` se ejecutan en cada
`npm ci` de un runner de CI y de una máquina de dev, sobre contenido que baja de registry.
Ese es el activo en juego (credenciales de CI, `NPM_TOKEN` del job de publish).

| Bucket | n | Detalle |
|---|---|---|
| Producción, alcanzable desde código nuestro | **0** | Ninguno llega al tarball publicado ni al proceso del motor. |
| Dev/build, con exposición real al runner | **22** | `npm ci` en CI/dev extrae tarballs con `tar 7.5.24` y spawnea con `cross-spawn 7.0.6`. |
| Sin parche disponible | **0** | Las 22 tienen `first_patched_version`. Nada requiere excepción documentada. |

Lo que sí es urgente no está en la lista de 22: es que **la lista de 22 va a seguir creciendo
sin que nadie la vea**, y el próximo puede ser runtime.

---

## 4. Top 3 acciones, ordenadas por riesgo real

### 1. Cerrar la brecha de cobertura (riesgo estructural, precede a los fixes)

Un check required llamado "Dependency Policy Check" en verde mientras cuatro lockfiles npm no
se escanean es cobertura falsa. Orden de preferencia, de menos a más código:

```powershell
# Opción A (0 código nuevo, 1 línea): OSV-Scanner ya está pinneado en el CI y sabe leer npm.
# Correrlo también sobre los lockfiles npm, sin tocar el step existente:
osv-scanner scan source --lockfile ./vantadb-node/package-lock.json `
  --lockfile ./vantadb-ts/package-lock.json --config ./osv-scanner.toml ./vantadb-node ./vantadb-ts
```

Si se prefiere el camino nativo npm, el comando por directorio es
`npm audit --omit=dev --audit-level=high` (dev se puede dejar en `--audit-level=critical`),
pero **cualquiera de las dos cosas tiene que entrar como step de `ci-rust.yml` o
`ci-fleet.yml`**, no como script local. Y en paralelo, subir `open-pull-requests-limit` de
`0` a `5` en `dependabot.yml:88` y `:104` para que el canal de fix exista.

> Esto lo implementa otro rol: es cambio de CI (`vanta-lead`) + política (`deny.toml` no
> cambia; el archivo nuevo sería el step). Yo reporto, no aplico.

### 2. `cross-spawn` → `7.1.0` (2 critical + 2 high, patch bump, una pasada)

Es el mejor retorno por línea de todo el lote: semver-compatible (`^7.0.6` → `7.1.0`), lo
permiten los rangos de los padres, y cierra 2 de las 2 críticas.

```powershell
cd vantadb-node; npm audit fix
cd ../vantadb-ts;  npm audit fix
# verificar que quedó en 7.1.0 y que no se movió nada más:
node -e "for(const d of ['vantadb-node','vantadb-ts']){const l=require('./'+d+'/package-lock.json');console.log(d, l.packages['node_modules/cross-spawn']?.version)}"
```

`npm audit fix` es aceptable acá porque el rango admite el patch; si tocara un major, no
usarlo (arrastra minors de otros paquetes sin revisión).

### 3. `tar` → `8.0.0` + `minimatch` anidado (16 + 2, major, requiere smoke de `electron-builder`)

16 de los 22 son `tar`, y el parche es **major** (`7.5.24` → `8.0.0`). Los padres pinnean
`^7.5.7` (`app-builder-lib`) y `^7.5.4` (`node-gyp`), así que no sube solo: hace falta un
override explícito en `vantadb-node/package.json`, y `tar 8` rompe API de la que
`electron-builder` puede depender.

```powershell
# 1) sobreescribir SOLO los paquetes afectados (no un override global de minimatch:
#    glob@3 necesita la API de minimatch 3.x, que no está en rango vulnerable)
#    en vantadb-node/package.json:
#    "overrides": {
#      "tar": "^8.0.2",
#      "@electron/universal": { "minimatch": ">=11.0.1" },
#      "app-builder-lib":       { "minimatch": ">=11.0.1" }
#    }
cd vantadb-node; npm install
node -e "const l=require('./package-lock.json');console.log(l.packages['node_modules/tar']?.version)"
# 2) smoke obligatorio antes de commitear: el override no vale si rompe el packaging
npx electron-builder --dir --config.directories.output=dist-smoke
```

Si el smoke falla, la alternativa honesta es **esperar el bump de `electron-builder`** y
documentar la aceptación con dueño + fecha de expiración, igual que el waiver de chrono en
`deny.toml:9-21`. No hay parche parcial para `tar` 7.x: el `first_patched_version` de los 16
es `8.0.x`.

---

## 5. Observaciones positivas

- **El triage de Rust está limpio y es ejemplar**: `deny.toml:8-52` y `.cargo/audit.toml`
  llevan dueño, fecha de expiración y referencia de tracking por cada ignore, y hay dos
  ignores que se **removieron** por quedar stale (`RUSTSEC-2024-0429`, `RUSTSEC-2026-0253`).
  Por eso hay 0 alerts Rust open sobre 7 lockfiles.
- **La decisión de no poner guard de Dependabot en `audit`/`deny`/`osv` está razonada y
  documentada** (`ci-rust.yml:1639-1642`, FIND-472): un job `skipped` cuenta como required
  satisfecho, así que omitirlo sería un agujero. El razonamiento es correcto; el problema es
  que ese mismo razonamiento no se extendió a npm.
- **`vantadb-node` publica con cero dependencias runtime**, lo que hace que 20 de las 22 no
  lleguen a ningún consumidor. Eso no fue accidental y es lo que mantiene este lote en
  "dev-only" en vez de "incidente".

---

## 6. Deuda declarada

- Los 4 lockfiles npm `benchmarks/`, `examples/typescript/`, `vantadb-ts/examples/{langchain,llamaindex,vercel-ai}`
  no aparecen en las 22 porque sus advisories están `fixed`, pero tampoco tienen scanner en
  CI. Mismo agujero, sin urgencia.
- `vantadb-node` **no** tiene el `overrides.minimatch` que `vantadb-ts:77-83` sí tiene. La
  asimetría es la causa directa de los 2 alerts de `minimatch`.
- No se verificó si `tar 8` es API-compatible con `app-builder-lib 26.18.0`; el smoke del
  §Top 3 paso 3 es justamente esa verificación y no se corrió en esta pasada (read-only).

---

## 7. Cómo re-verificar este informe

```powershell
# conteo open por severidad (esperado: critical 2, high 17, medium 3)
gh api repos/ness-e/Vantadb/dependabot/alerts --paginate `
  -q '[.[] | select(.state=="open")] | group_by(.security_advisory.severity) | map({sev:.[0].security_advisory.severity, n:length})'

# que ninguno sea Rust
gh api repos/ness-e/Vantadb/dependabot/alerts --paginate `
  -q '[.[] | select(.state=="open")] | group_by(.dependency.manifest_path) | map({m:.[0].dependency.manifest_path, n:length})'

# versiones reales en la rama default (no en el working tree)
git show origin/main:vantadb-node/package-lock.json | node -e "let s='';process.stdin.on('data',d=>s+=d).on('end',()=>{const l=JSON.parse(s);for(const n of ['tar','cross-spawn'])console.log(n,l.packages['node_modules/'+n]?.version)})"

# confirmar que el CI no escanea npm
rg -n "npm audit" .github/workflows/    # esperado: 0 hits
```
