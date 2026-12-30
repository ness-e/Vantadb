---
title: "FIND-980: gates que miran menos de lo que anuncian (3 instancias)"
kind: task
status: completed
description: "Cerrar los 3 gates que verifican menos de lo que declaran: documented_only contra Cargo.toml/release-plz, contenido de los .sha256 de cada binario, y entradas linkeadas del package-lock en el sync de versiones."
---

# FIND-980: gates que miran menos de lo que anuncian (3 instancias)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md (Task 8)
- **Fuente:** Backlog.md:942 fila `FIND-980` + plan Task 8 (Paso 0)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Mixto (PowerShell + Node.js + JSON)
- **Turns estimados:** 18
- **Medición:** `rg -l '^publish\s*=\s*false' --glob '**/Cargo.toml' .` → 13 files · `node -e "console.log(require('./release-manifest.json').documented_only.length)"` → 2 · `rg -n 'nodeLockOwnVersions' scripts/docs/sync-workspace-version.mjs` → :291 (la Medición de la fila `rg -n 'publish = false' --glob '**/Cargo.toml' .` → 15 cuenta 2 menciones en comentarios además de los 13 campos)
- **Creado:** 2026-12-14T15:56
- **last-synced:** 2026-12-14T16:40
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `release-verify.yml:46` (único invocador de `verify-release.ps1`, con `@{Smoke=$true}`); `docs-gates.yml:356-359` (`--self-test` + `--check`), `release.yml:140-152` (`--write`), `dev-tools/readiness.ps1:267` (`--check`), `justfile:171` (`--write`) para el sync |
| Callees | `release-manifest.json` (fuente de listas), `release-plz.toml` (holds), `vantadb/ts/package-lock.json` (target del sync), GitHub API/asset download (solo live) |
| Implicaciones | Sin cambios de contrato público de Rust ni del SDK. `verify-release.ps1` mantiene exit 0/1/2 y el modo fixture (FIND-261): las invocaciones existentes sin contenido siguen verdes. `sync-workspace-version.mjs --check` se vuelve más estricto solo sobre entradas linkeadas ya sincronizadas hoy. El `--write` de release.yml ya incluye `vantadb/ts/package-lock.json` en su lista de `git add` (no requiere cambio de workflow). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `release-manifest.json`, `scripts/verify-release.ps1`, `scripts/docs/sync-workspace-version.mjs`, `release-plz.toml`, `vantadb/ts/package-lock.json` (estructura: raíz, `packages[""]`, 4 entradas `..*` y sus `node_modules/*` link), `.github/workflows/release-verify.yml`, `.github/workflows/docs-gates.yml:340-367`, `.github/workflows/release.yml:120-169`, `docs/dev/workflow/PUBLISH.md:483-536`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `verify-release.ps1` → `release-manifest.json` (`$PSScriptRoot/../release-manifest.json`, :93) + `Invoke-RestMethod`/`Invoke-WebRequest`; `sync-workspace-version.mjs` → `./lib.mjs` (`ROOT`, `abs`), `node:fs`, `node:child_process`
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "verify-release|sync-workspace-version" .github/workflows/ dev-tools/ justfile` → `release-verify.yml:46`, `docs-gates.yml:357,359`, `release.yml:140`, `readiness.ps1:267`, `justfile:171`. `release-manifest.json` lo leen además `verify-release.ps1:93` y `sync-workspace-version.mjs` (spec `release-manifest.json`, :513-519)
- **Veredicto impacto:** medio. Los 3 ficheros son gates de release: un check nuevo mal calibrado puede bloquear un release. Mitigación: los checks nuevos son offline y sus negativos se siembran antes de convertirlos en hard-fail; el camino live reusa la misma función validada offline.

## Contrato

"Los 3 gates miran lo que anuncian, con negativo sembrado por instancia: (1) `verify-release.ps1` cruza `documented_only`/`registries` contra `Cargo.toml`+`release-plz.toml` y un manifiesto que declara `documented_only` un crate publicable falla; (2) valida el contenido de los `.sha256` de TODOS los binarios declarados (64 hex que nombran al archive) y un sidecar basura falla; (3) `sync-workspace-version.mjs` audita y sincroniza las entradas linkeadas `..*` del lock y una entrada con versión vieja hace fallar `--check`, con `--self-test`, `--check` y los fixtures de `verify-release` verdes salvo los negativos."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Dónde vive el check manifest↔realidad? | A) `verify-release.ps1` (es quien interpreta `documented_only` y lo imprime como SKIP) / B) `sync-workspace-version.mjs` (corre en cada PR) | A | ✅ decidido-por-evidencia: el manifiesto es la fuente del gate post-release (`verify-release.ps1:93`, PUBLISH.md:489-500) y la premisa cita `verify-release.ps1:139` como el consumidor que solo imprime SKIP |
| 2 | ¿Qué significa "documented_only" válido? | A) `publish = false` estricto (rompe `vanta-memory`, que es publicable pero está en hold de release-plz) / B) `publish = false` **o** `release = false` en release-plz.toml | B | ✅ decidido-por-evidencia: `vanta-memory/Cargo.toml:12-15` es publicable por DIST-01 y su hold vive en `release-plz.toml` (`release = false`) |
| 3 | Contenido del sidecar en modo offline | A) nuevo parámetro de contenido / B) extender el token de `-FixtureAssets` a `name=content` | B | ✅ decidido-por-evidencia: el seam de FIND-261 ya es un único token separado por comas; un parámetro extra duplicaría la lista. Compat: token sin `=` sigue siendo solo nombre (contenido SKIP) |
| 4 | ¿Qué es una "entrada linkeada" del lock? | A) entradas `node_modules/<name>` con `link:true` (no llevan versión) / B) claves de ruta `..*` (llevan la versión del paquete destino) | B | ✅ decidido-por-evidencia: `node -e` sobre `vantadb/ts/package-lock.json` → `node_modules/vantadb-node` = `{resolved:"../native", link:true}` sin `version`; `../native`, `../vantadb-node`, `../wasm/pkg`, `../vantadb/wasm/pkg` = `0.10.0` |
| 5 | ¿Hard-fail o warn-only en los checks nuevos? | A) warn-only primero / B) hard-fail con negativo sembrado | B en los 3 | ✅ decidido-por-evidencia: el negativo sembrado (manifiesto mentiroso, sidecar basura, link viejo) se midió RED antes del fix; los checks no pueden dar falso positivo con el estado real (corridos verdes al cerrar). El full-hash de los 5 archives queda opt-in por descarga (ver Notas) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) `verify-release.ps1` no crece una segunda lista de assets: sigue renderizando todo desde `release-manifest.json` (FIND-342); (2) exit codes `0`/`1`/`2` y el modo fixture de FIND-261 se conservan (una invocación `-FixtureAssets` sin contenidos imprime SKIP, no FAIL); (3) `-Smoke` sigue descargando el asset de la plataforma del runner, comparando sha256 y sin ejecutar el binario si no coincide; (4) `sync-workspace-version.mjs --write` sigue siendo fail-closed (transform que no produce lo esperado no se escribe); (5) el round-trip JSON del lock sigue siendo byte-idéntico en `--write` cuando no hay drift.
- **Comandos de verificación:** `node scripts/docs/sync-workspace-version.mjs --self-test` ✅ y `--check` ✅; matriz de fixtures de `verify-release.ps1` (verde + 2 negativos) ✅; `node dev-tools/check-harness-contract.mjs --root .` ✅.
- **Deuda pendiente:** ninguna. El full-hash de los archives de las 5 plataformas no se compara offline (solo `-Smoke` en la plataforma del runner): documentado en el header del script como techo conocido.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | gates que miran menos de lo que anuncian (3 instancias) |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-266 (siguiente de la wave 1 en el plan) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (el check nuevo reemplaza un gate ciego; no se agrega deuda).

## Definition of Done (multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato cumplido: `--self-test` ✅, `--check` ✅, fixtures verde/negativos ✅, `check-harness-contract` ✅ |
| **Commit** | Commit atómico convencional con task ID vía `git-commit-isolated.ps1`, sin archivos de otros carriles |
| **Release** | N/A: sin publish; el gate nuevo se ejerce en la próxima release (el SBOM/asset nace allí) |

## Herramientas necesarias
- Terminal PowerShell 7 (`pwsh`) para `verify-release.ps1`
- Node.js 22 para `sync-workspace-version.mjs`
- codegraph_codegraph_explore (blast radius)

**Skills cargadas (SDP):** SDP v3 → campaign-executor, progreso, writing-guidelines, writing-plans, incremental-implementation, test-driven-development, context-engineering, source-driven-development. Cargadas en sesión: incremental-implementation, test-driven-development, context-engineering, source-driven-development, campaign-executor, progreso (writing-guidelines/writing-plans no aplican a un deliverable de código).

## Investigation Notes

- **Premisa re-verificada (3/3):** (1) `release-manifest.json:76-85` → 2 entradas `documented_only`; `rg -l '^publish\s*=\s*false' --glob '**/Cargo.toml' .` → 13 crates; ningún gate las cruza. (2) `verify-release.ps1:126-131` → solo `-contains` del nombre del sidecar; el contenido se compara únicamente en `-Smoke` (`:184-191`) para la plataforma del runner. (3) `nodeLockOwnVersions` (`:291-303`) lee `lock.version` y `packages[""]`; el transform (`:311-328`) escribe esos 2; el lock real tiene 4 entradas `..*` en `0.10.0`.
- **RED medido antes de implementar** (fixtures en `$env:TEMP\find980`):
  - manifiesto con `documented_only: [{"label": "crates.io vantadb"}]` (crate publicable) + assets completos → **exit 0 `ALL GREEN`** (hoy).
  - `-FixtureAssets "...zip.sha256=deadbeef"` (contenido basura) → **exit 0 `ALL GREEN`** (hoy).
  - self-test: lock con `"../native": {"version": "0.8.0"}` → `parseNodeLockVersion` devuelve `0.8.0` (hoy ignora la entrada; el caso se agrega al `--self-test` y falla antes del fix).
- **Formato del sidecar (fuente):** `release-binaries.yml:136` `sha256sum archive > archive.sha256` y `:148` `"$hash  archive.zip" | Out-File -Encoding ASCII` → `<64 hex>  <archive>`; el check acepta hash desnudo pero exige que el nombre, si está, sea el archive.
- **npm `packages` con entradas linkeadas:** el lock documenta la forma real (arriba, Spec #4); la raíz del proyecto es `packages[""]` y un paquete local enlazado aparece como clave de ruta con su propia `version` y un `node_modules/<name>` `{resolved, link:true}`. No se agregó dependencia de documentación externa: la forma se midió sobre el lock del repo.
- **Techo conocido (`ponytail:`):** el contenido del sidecar se valida por formato+nombre para los 5 binarios; la igualdad hash↔archive solo se compara en `-Smoke` (plataforma del runner) porque requiere descargar cada archive. Descargar los 5 archives en cada verify sería coste sin negativo sembrable offline.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 4 |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — el contenido descargado de sidecars es input no confiable: se parsea con regex anclada y nunca se interpola en comandos; el manifiesto de fixture es solo lectura. No toca auth ni datos de usuario.
- [x] **PERFORMANCE** — no aplica: scripts de release, sin hot path de runtime del motor. El walk de `Cargo.toml` poda `target/`/`node_modules/` para no degradar el verify.

## Steps

### Step 1: lock linkeado en el sync de versiones (instancia 3)
- **Archivos:** `scripts/docs/sync-workspace-version.mjs`
- **Acción:** agregar el caso de self-test (RED) de una entrada `..*` con versión vieja; extender `nodeLockOwnVersions` (lectura con etiqueta de la entrada) y `transformNodeLockJson` (escritura) a las claves `..*`; actualizar el caso 9b (la entrada linkeada ahora es propia) y el header del módulo.
- **Verify:** `node scripts/docs/sync-workspace-version.mjs --self-test` (RED antes: `stale linked entry missed: got 0.9.0`, 20/21; GREEN después: 21/21) + `node scripts/docs/sync-workspace-version.mjs --check` (26/26 targets ok) + round-trip del lock real byte-idéntico ✅.
- **Estado:** ✅ COMPLETED

### Step 2: manifest↔realidad en verify-release (instancia 1)
- **Archivos:** `scripts/verify-release.ps1`
- **Acción:** índice de crates desde todos los `Cargo.toml` (podando árboles de build), holds desde `release-plz.toml`, y assert de que cada `documented_only` crates.io está realmente excluido (`publish = false` o hold) y cada `registries` crates.io es publicable y no está en hold.
- **Verify:** fixture `lie.json` (documented_only = crates.io vantadb) → antes exit 0 `ALL GREEN`, después exit 1 con `FAIL crates.io vantadb : documented_only, but Cargo.toml is publishable and release-plz.toml does not hold it - the exclusion hides a real artifact`; fixture verde y manifiesto real → exit 0; registries con `vanta-memory` (hold) o `vantadb_py` (publish=false) → exit 1.
- **Estado:** ✅ COMPLETED

### Step 3: contenido de los sidecars (instancia 2)
- **Archivos:** `scripts/verify-release.ps1`
- **Acción:** parsear tokens `name=content` en `-FixtureAssets`; función `Test-Sha256Sidecar` (64 hex, nombre opcional que debe ser el archive) aplicada a cada binario declarado: contenido del fixture en offline, descarga live del sidecar (try/catch → FAIL). `-Smoke` intacto.
- **Verify:** fixture con `...zip.sha256=deadbeef` → antes exit 0 `ALL GREEN`, después exit 1 `FAIL ... content is not a sha256`; nombre de otro archive → exit 1; fixture con `...zip.sha256=<64 hex>  <archive>` → exit 0; sin contenido → SKIP y exit 0 (compat FIND-261); manifiesto real con los 14 assets y contenidos válidos → exit 0.
- **Estado:** ✅ COMPLETED

### Step 4: cierre full
- **Archivos:** `docs/dev/tasks/FIND-980.md`
- **Acción:** verificación full acotada (self-test, --check, matriz de fixtures, harness contract, OCR), re-medición de la premisa, review P2-01 y commit local aislado.
- **Verify:** `node scripts/docs/sync-workspace-version.mjs --self-test` ✅ · `--check` ✅ · fixtures ✅ (verde + 2 negativos) · `node dev-tools/check-harness-contract.mjs --root .` ✅ · OCR: `pwsh dev-tools/ocr-review.ps1 -Format json` genera el spec (grupos 1 y 2); la revisión cognitiva la ejecuta el revisor → sin Critical/High.
- **Estado:** ⬜ PENDING

## Dependencias
- Ninguna: wave 1 sin prerequisito declarado.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (sub-agente distinto). Mismo modelo de la sesión orquestadora (fallback declarado) → review **no independiente** por modelo: el veredicto exige segunda revisión con modelo distinto o revisión humana antes de merge.
- **Premisa (H-07):** **confirmada 3/3** — (1) `rg -l '^publish\s*=\s*false' --glob '**/Cargo.toml' .` → 13 archivos · `node -e "...documented_only.length"` → 2 · `git show HEAD:scripts/verify-release.ps1` :139 solo `Write-Skip`, sin cruce. (2) `git show HEAD:scripts/verify-release.ps1` :126-131 = 6 líneas de presencia; contenido solo en `-Smoke` :342-349. (3) `nodeLockOwnVersions` en :291 leyendo solo `lock.version` + `packages[""]`; el lock real tiene 4 entradas `..*`.
- **Enfoque:** correcto y mínimo. "Exclusión honesta = publish=false **o** hold de release-plz" evita el falso positivo permanente con `vanta-memory`; formato+nombre del sidecar en vez de hash↔archive es el techo correcto (declarado); `..*` medido sobre el lock real. Sin alternativa mejor que cambie el veredicto.
- **Cómo se probó:** re-ejecutado por el revisor en 2 rondas (no auto-reporte) — `--self-test` 21/21 · `--check` 26/26 · matriz de 7 fixtures (verde-nombre 0, verde-hash-desnudo 0, compat-sin-contenido 0, basura 1, nombre-ajeno 1, manifiesto-mentiroso 1, registries-publish-false/hold 1) · label crates.io no parseable → SKIP visible · **live `-Tag v0.9.0` → ALL GREEN** (5 sidecars reales + 3 claims + 13 registries) · round-trip del lock byte-idéntico · harness contract 14/14 · `check-docs`/`check-links` exit 0 · **PowerShell 5.1 runtime** ALL GREEN · `validate-docs-coverage` falla solo por deuda pre-existente ajena (`src/config.rs`, `src/error.rs`, skills mirror). `release-binaries.yml:136,148` confirma que el formato exigido es el que produce el pipeline → sin falso positivo sobre release legítimo.
- **Checklist anti-hábitos tóxicos:** [x] No inventar salidas (corregido en ronda 2: la línea de OCR ahora atribuye la revisión cognitiva al revisor) · [x] Sin saltarse clarificación · [x] done verificado contra acceptance criteria · [x] premisa re-medida por el revisor · [x] medición antes/después declarada.
- **Veredicto:** ✅ **APPROVE** (ronda 2) — 2 Required de ronda 1 cerrados (OCR en FIND-980.md, PUBLISH.md §Post-release verification); opcionales aplicados y verificados; ningún hallazgo Critical/High (OCR grupos 1 y 2). Condición que viaja: independencia por sesión, no por modelo → segunda revisión con modelo distinto o humana antes del merge. Nit no bloqueante: `verify-release.ps1` deja SKIP+exit 0 ante un label `crates.io` mal formado.

## Notas
- El plan file y el Backlog son WIP de otro carril: NO se editan en esta tarea; el cierre documental queda en este task file y en la recitation.
- `-FullHash` (comparar los 5 archives) no se implementa: sin red en el entorno de la tarea no se puede sembrar su negativo; queda documentado como techo y como posible FIND si el owner lo quiere.
- Follow-ups que el review dejó como opcionales y NO entraron en scope (candidatos a fila `FIND-*`): (a) exigir que todo crate publicable esté declarado en `registries` ∪ `documented_only` (hoy el manifiesto es completo, pero por casualidad); (b) fijar los fixtures de instancias 1-2 en `docs-gates.yml` (~10 s, sin red) para que los negativos no se aflojen en silencio.
