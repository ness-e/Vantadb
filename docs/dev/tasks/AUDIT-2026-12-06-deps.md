---
title: "AUDIT-2026-12-06-deps: 22 alertas Dependabot npm fuera del alcance de cargo-deny"
kind: task
status: completed
description: "Verificadas las 22 alertas open contra origin/main: 100% npm development (20 vantadb-node, 2 vantadb-ts), 0 Rust, 0 producción, 0 sin parche. cargo-deny verde por cobertura, no por política: ningún scanner del CI lee package-lock.json."
id: AUDIT-2026-12-06-deps
---

# AUDIT-2026-12-06-deps: las 22 alertas viven donde el gate no mira

## Metadata

- **Fuente:** pedido del orquestador (dependabot-vs-cargo-deny), 2026-12-06
- **Origen:** auditoría read-only · **Ver:** `docs/dev/reviews/2026-12-06-dependabot-vs-cargo-deny.md`
- **Esfuerzo:** 🟢 1 h · **Creado / cerrado:** 2026-12-06
- **Estado:** ✅ COMPLETED (auditoría; los fixes quedan delegados, ver §Handoff)

## Premisa (medida)

> GitHub reporta 22 vulnerabilidades en la rama default (2 críticas, 17 altas, 3 moderadas) y
> `cargo-deny` está verde: el gate y Dependabot no coinciden.

Re-medición contra la API y contra `origin/main`:

```
gh api repos/ness-e/Vantadb/dependabot/alerts --paginate -q '[.[]|select(.state=="open")]|length'
→ 22

... group_by(.security_advisory.severity)
→ [{critical:2},{high:17},{medium:3}]

... group_by(.dependency.manifest_path)
→ [{vantadb-node/package-lock.json:20},{vantadb-ts/package-lock.json:2}]
```

**Premisa confirmada**, con una corrección de encuadre: `cargo-deny` no está "verde sobre 2
críticas" porque las esté ignorando ni porque audite otro lock. Está verde porque **los 22
alerts son npm y `cargo-deny` no lee `package-lock.json`**. El defecto es de cobertura del
gate, no de política de advisories.

## Las 22 (resumen; tabla completa en el informe §1)

| Paquete | n | Sev | Instalado en `origin/main` | Parche | Cadena (dev) |
|---|---|---|---|---|---|
| `tar` | 16 | 15 high, 1 medium | `7.5.24` | `8.0.0` / `8.0.2` (**major**) | `app-builder-lib` → `electron-builder`; `node-gyp` → `@electron/rebuild` |
| `cross-spawn` | 4 | 2 critical, 2 high | `7.0.6` | `7.1.0` (**patch**) | `builder-util`/`@malept/cross-spawn-promise` → `electron-builder`; `eslint` (ts) |
| `minimatch` | 2 | 2 medium | `9.0.9`, `10.2.6` (anidados) | `11.0.1` / `11.0.8` | `@electron/universal`, `app-builder-lib` |

Los 22 son paquetes npm de terceros. **Ninguno es un crate del workspace.**

## Por qué `cargo-deny` está verde (medido, archivo:línea)

| Evidencia | Línea | Lectura |
|---|---|---|
| `[advisories] version = 2`, `unmaintained = "all"` | `deny.toml:1-7` | Habilitado, no desactivado. |
| `ignore = [RUSTSEC-2026-0543, RUSTSEC-2023-0089]` | `deny.toml:8-52` | 2 IDs RustSec. Ningún ignore npm. |
| `run: cargo audit` | `ci-rust.yml:1662` | Audita `Cargo.lock` raíz. |
| `run: cargo deny check` | `ci-rust.yml:1831` | Job **required**; aplica `deny.toml` a manifiestos Cargo. |
| `osv-scanner ... --lockfile ./Cargo.lock` | `ci-rust.yml:1690` | El único scanner capaz de leer npm está pinneado a Cargo.lock. |
| "Scope is the root `./Cargo.lock` (… does not propagate to … `vantadb-node/`)" | `ci-rust.yml:1668-1669`, `osv-scanner.toml:6-7` | La limitación está declarada en el repo. |
| `rg "npm audit" .github/workflows/` | — | **0 hits.** Ningún gate npm. |
| `open-pull-requests-limit: 0` | `dependabot.yml:88`, `:104` | Alertas sí, PRs automáticos no. |

## Impacto mapeado (Regla 0)

- **Leídos completos:** `deny.toml`, `.cargo/audit.toml`, `osv-scanner.toml`,
  `.github/dependabot.yml`, `vantadb-node/package.json`, `vantadb-ts/package.json`,
  `ci-rust.yml:1625-1849`, `ci-fleet.yml:220-249`, ambos `package-lock.json` (vía node).
- **Referencias hacia dentro:** `deny.toml` ← `ci-rust.yml:1831`; `.cargo/audit.toml` ←
  `ci-rust.yml:1661`; `osv-scanner.toml` ← `ci-rust.yml:1690`.
- **Referencias entrantes al cambio:** ninguna — este task **no modifica** código, locks ni
  `deny.toml`.
- **Veredicto de impacto:** nulo por diseño (read-only). Los artefactos son dos `.md`.

## Contrato de exposición (por qué "dev-only" es la clasificación correcta)

```
vantadb-node/package.json:52-59  → los 3 paquetes están en devDependencies
vantadb-node/package.json         → NO existe clave "dependencies"
vantadb-node/package.json:38-44   → files: index.{js,cjs,d.ts}, *.node, README.md
vantadb-ts/package.json:28-32     → files: dist/, README.md, LICENSE
API: .dependency.scope            → "development" ×22
```

Un consumidor de `vantadb-node` (`npm i vantadb-node`) instala **cero** dependencias: los
paquetes vulnerables no están en su árbol. Exposición real = `npm ci` en runner de CI /
máquina de dev (`ci-fleet.yml:249`, `release-npm-node.yml:96,151`), donde `tar` extrae
tarballs de registry y `cross-spawn` spawnea procesos de build.

## Handoff (no ejecutado — es cambio de código/CI, fuera del rol de auditoría)

> **Ejecutado:** los 3 puntos de abajo se resolvieron en
> [DEPS-2026-12-06](./DEPS-2026-12-06.md) (cobertura OSV npm + `dependabot` 0→5,
> `cross-spawn` cerrado, `tar`/`minimatch` por override acotado, más un
> `RUSTSEC-2026-0386` en `vantadb-node/Cargo.lock` que el gate nuevo destapó).

1. **Cobertura (estructural, primero):** agregar escaneo npm al CI. Mínimo viable, sin
   dependencia nueva, reusando el OSV ya pinneado:
   `osv-scanner scan source --lockfile ./vantadb-node/package-lock.json --lockfile ./vantadb-ts/package-lock.json --config ./osv-scanner.toml ./vantadb-node ./vantadb-ts`
   Dueño: `vanta-lead` (CI) — y subir `open-pull-requests-limit` 0→5 en `dependabot.yml:88,104`.
2. **`cross-spawn` → `7.1.0`** (2 critical + 2 high, patch, semver-compatible):
   `cd vantadb-node; npm audit fix` y `cd vantadb-ts; npm audit fix`. Dueño: `vanta-worker`.
3. **`tar` → `8.0.2` + `minimatch` anidado** (16 + 2, major): `overrides` acotado en
   `vantadb-node/package.json` (`tar: ^8.0.2`; `@electron/universal`/`app-builder-lib` con
   `minimatch >= 11.0.1` — nunca override global, `glob@3` usa la API de minimatch 3.x) +
   smoke `npx electron-builder --dir` antes de commitear. Dueño: `vanta-worker`; si el smoke
   falla, waiver con dueño + expiración como el de chrono (`deny.toml:9-21`).

## Riesgo residual declarado

- `tar 8` no fue probado contra `app-builder-lib 26.18.0` (read-only; el smoke es el paso 3).
- Los lockfiles npm de `benchmarks/` y `examples/typescript/` tampoco tienen scanner; sus
  advisories están `fixed`, así que no suman a las 22 pero el agujero es el mismo.
- `vantadb-ts` declara deps **runtime** npm (`file:`) en `package.json:63-66`: un advisory
  runtime futuro del SDK tampoco lo vería nadie. La brecha no es solo de dev-deps.

## Verificación

```
gh api .../dependabot/alerts --paginate -q '[.[]|select(.state=="open")]|length'  → 22  ✅
... group_by(severity)  → critical 2, high 17, medium 3                              ✅ (coincide con el banner)
... group_by(manifest_path) → solo package-lock.json ×2                              ✅ (0 Rust)
git show origin/main:.../package-lock.json → tar 7.5.24, cross-spawn 7.0.6           ✅ (alerts vivos, no stale)
rg "npm audit" .github/workflows/ → 0 hits                                           ✅ (cobertura 0 npm)
cargo deny: no modificado (read-only)                                                ✅
```
