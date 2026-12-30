---
title: "FIND-510: no .crate size gate - crates.io rejects >10 MiB with HTTP 413"
kind: task
status: completed
description: "verify-release.ps1 never measured the .crate, so an include/exclude regression could exceed the 10 MiB crates.io limit and fail the publish with HTTP 413 (the 2026-09-20 incident). Adds a compressed-size gate at 8 MiB (20% margin) driven by the real file, with -CratePath as the fixture seam, SKIP when no artifact exists, and exit 2 for an explicit missing path."
---

# FIND-510: gate de tamaño del `.crate` en `verify-release.ps1` (413 de crates.io)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md
- **Fuente:** plan file, wave 3 (fila FIND-510)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟠
- **Tipo:** CI/PowerShell (`scripts/`)
- **Turns estimados:** 8
- **Medición:** `cargo package -p vantadb --no-verify --allow-dirty --target-dir <tmp>` → `Packaged 326 files, 7.7MiB (1.8MiB compressed)`; `(Get-Item <tmp>/package/vantadb-0.10.0.crate).Length` → **1847897** (1.76 MiB) contra el límite de 10 MiB de crates.io; `rg -n "Length|MiB|size" scripts/verify-release.ps1` → ningún gate de tamaño (solo prosa de assets/registries). El 413 original (38 MiB, 2026-09-20) está documentado en `Cargo.toml:13-14`.
- **Creado:** 2026-12-16T16:00
- **last-synced:** 2026-12-16T16:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `.github/workflows/release-verify.yml:46` (único invocador; splatting **por nombre** desde FIND-789 → un parámetro nuevo no rompe la invocación), `docs/dev/workflow/PUBLISH.md` (paso 8 del pre-flight y §Post-release verification) |
| Callees | `release-manifest.json` (lista esperada), `api.github.com`, `github.com` (assets/sidecars), registries (crates.io/PyPI/npm) |
| Implicaciones | exit codes `0/1/2` conservados (`release-verify.yml` y PUBLISH.md dependen de ellos); sin `.crate` local no se inventa un resultado: SKIP explícito (el checkout de CI no tiene `target/package`); con `.crate` presente o `-CratePath`, el gate mide el tarball **comprimido** contra 8 MiB |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `scripts/verify-release.ps1` (409 L), `.github/workflows/release-verify.yml` (102 L), `release-manifest.json` (86 L), `Cargo.toml:1-61`, `.opencode/rules/release-ci.md` (42 L), `docs/dev/workflow/PUBLISH.md` §Pre-flight/§Post-release verification.
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** el script lee `release-manifest.json` (`:186`), descarga de `api.github.com`/`github.com` y consulta registries; no importa módulos.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "verify-release" .github/ docs/ scripts/ justfile` → `release-verify.yml:46` (única invocación ejecutable), `PUBLISH.md:51,492`, `TOKEN-ROTATION.md`, task files históricos (`FIND-261`, `FIND-474`, `FIND-789`, `FIND-980`, `DIST-05`). Sin invocación desde `justfile` ni `.githooks/`.
- **Veredicto impacto:** **bajo** — cambio aditivo en un script de verificación post-release, con seam de test y sin tocar `include/exclude` de `Cargo.toml` ni workflows.

## Contrato

"`pwsh -NoProfile -File scripts/verify-release.ps1 -Tag v0.9.0 -FixtureAssets '<assets>' -ManifestPath <manifest fixture> -CratePath <fixture .crate de 11 MiB>` sale con **exit 1** y una línea `FAIL` con tamaño real, umbral y remedio; el mismo comando con el `.crate` real (1.76 MiB) sale **exit 0** con la línea `OK`; sin `-CratePath` y sin `target/package/vantadb-<ver>.crate` imprime `SKIP` y el modo fixture sigue en `ALL GREEN`."

## Spec (SDD)

> Feature-add de superficie de script (parámetro nuevo en la CLI del verificador). Decisiones resueltas por evidencia, sin pregunta abierta: el contrato de la fila ya fija acceptance (umbral con margen + fixture 11 MB → FAIL + real OK).

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Umbral | A) 8 MiB (20% bajo el límite de 10 MiB) / B) 9.5 MiB (margen mínimo, un include nuevo lo cruza) / C) 10 MiB exacto (no gatea nada: el 413 llega antes) | A | ✅ decidido-por-evidencia: el `.crate` medido es 1.76 MiB (17.6% del límite); 8 MiB deja 2 MiB de margen y atrapa un salto de 4x antes del publish |
| 2 | Seam de fixture | A) `-CratePath` a un `.crate` fixture real (mide el mismo código que producción) / B) `-FixtureCrateSize <bytes>` (salta la medición: el fixture puede mentir) | A | ✅ decidido-por-evidencia: mismo idioma que `-ManifestPath` (FIND-261/980) y el camino medido es el real (`Get-Item.Length`) |
| 3 | Sin `.crate` disponible | A) SKIP explícito (el checkout de CI no tiene `target/package`; el tarball remoto lo cubre el job `tarball-build`) / B) FAIL (rompe `release-verify.yml` en cada run) | A | ✅ decidido-por-evidencia: `release-verify.yml` corre sobre un checkout limpio (`:33` solo `actions/checkout`) → B lo deja rojo crónico |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) exit codes `0`/`1`/`2` del script conservados; (2) el modo fixture de `-FixtureAssets` no se altera; (3) no se toca `include/exclude` de `Cargo.toml` (ya funciona: 1.76 MiB); (4) el gate mide el `.crate` **comprimido**, nunca el directorio desempaquetado; (5) sin artefacto no se declara verde falso: se imprime SKIP.
- **Comandos de verificación:** ver §Steps (AST + matriz de fixtures + crate real).
- **Deuda pendiente:** ninguna.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-510: gate de tamaño del .crate…` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | Siguiente tarea del plan file |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (el gate reduce deuda de release; no introduce ninguna).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de arriba + AST sin errores + matriz de fixtures (11 MiB → exit 1; 8 MiB exacto → exit 0; 8 MiB+1 → exit 1; real 1.76 MiB → exit 0; sin crate → SKIP) |
| **Commit** | Un commit atómico (~45 líneas), conventional commit, solo `scripts/verify-release.ps1` + task/avance docs |
| **Release** | N/A justificado: no cambia API pública ni el motor; el script ES parte del gate de release post-publicación |

## Herramientas necesarias
- PowerShell 7 (`pwsh`) para correr el script y `[Parser]::ParseFile`
- `cargo package -p vantadb --no-verify --allow-dirty --target-dir <tmp>` para el `.crate` real

## Investigation Notes
- El 413 ya ocurrió y se arregló el 2026-09-20 (`9a1140420`: exclude de no-runtime, 287 files 833 KB). `Cargo.toml:13-14` conserva la medición: 4930 files / 38 MiB → 413, límite 10 MiB. Lo que falta es el gate que impida la regresión.
- El único dry-run de publish hoy es `cargo publish -p vantadb --dry-run` en `nightly.yml:353`: corre recién al día siguiente del merge, no bloquea el release.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 3 |
| % completado | 100% de ejecución (review P2-01 en curso) |

## Steps

### Step 1: parámetro `-CratePath` + cabecera de uso
- **Archivos:** `scripts/verify-release.ps1`
- **Acción:** documentar el modo en la cabecera (uso, exit codes intactos) y agregar `[string]$CratePath` al `param()` con la justificación de seam (mismo idioma que `-ManifestPath`).
- **Verify:** `[Parser]::ParseFile` → 0 errores.
- **Estado:** ✅ COMPLETED
- **Nota:** AST 0 errores (2026-12-16).

### Step 2: sección de tamaño con umbral 8 MiB
- **Archivos:** `scripts/verify-release.ps1`
- **Acción:** nueva sección antes del smoke: resuelve `-CratePath` o `target/package/vantadb-$Ver.crate`; si no existe → SKIP (o exit 2 si el path fue explícito); si existe → mide `Length` y falla con mensaje (tamaño real, umbral, límite 10 MiB, remedio) cuando supera `8 MiB`.
- **Verify:** `pwsh -NoProfile -File scripts/verify-release.ps1 -Tag v0.9.0 -FixtureAssets <assets> -ManifestPath <fixture> -CratePath <11 MiB>` → exit 1.
- **Estado:** ✅ COMPLETED
- **Nota:** `:338-369`; umbral derivado `$maxCrateMiB` para que el mensaje no repita el literal.

### Step 3: matriz de verificación
- **Archivos:** ninguno (ejecución)
- **Acción:** correr los 5 casos del DoD y registrar salidas.
- **Verify:** ver §Definition of Done → **los 6 casos + regresión OK** (ver Notas §Context Save Point).
- **Estado:** ✅ COMPLETED

## Dependencias
- Wave 3: ninguna dependencia de otras filas (zona exclusiva `scripts/verify-release.ps1`).

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** `vanta-review` en contexto fresco (subagente, sesión distinta a la del autor). Modelo: fallback al modelo de la sesión porque el pin del rol agotó su límite → **review no independiente por modelo**: antes del merge hace falta una segunda revisión con modelo distinto o revisión humana (regla de fallback de subagentes, AGENTS.md).
- **Premisa (H-07):** **confirmada** por el revisor con sus propios comandos: `cargo package -p vantadb --no-verify --allow-dirty --target-dir %TEMP%\find510-review` → `Packaged 326 files, 7.7MiB (1.8MiB compressed)`; `(Get-Item …\vantadb-*.crate).Length` → **1,848,067 B (1.76 MiB)** contra el límite de 10 MiB de crates.io; `git show HEAD:scripts/verify-release.ps1 | Select-String 'Length|MiB'` → solo `$root.Length`/`$text.Length` → **HEAD no tenía gate de tamaño**. (El task file cita 1,847,897 B: 170 B de deriva por ediciones de docs posteriores a la medición; misma magnitud, no refuta nada.)
- **Enfoque:** ✅ correcto. Alternativas evaluadas y descartadas por el revisor: `cargo package` dentro del script (CI sin toolchain/artefactos, lento), `-FixtureCrateSize <bytes>` (probaría el mensaje, no la medición), `FAIL` en vez de `SKIP` sin artefacto (dejaría `release-verify.yml` rojo crónico), resolver el `*.crate` más reciente (podría medir otra versión).
- **Cómo se probó:** el revisor reprodujo la matriz completa contra el script real: real 1.76 MiB→0 · 11 MiB→1 · 8 MiB exacto→0 · 8 MiB+1→1 · sin crate→0 (SKIP) · path inexistente→2 · directorio→2 · 0 bytes→0. `[Parser]::ParseFile` → **0 errores**. Su A/B HEAD-vs-NEW desde `%TEMP%` salió contaminado (`$repoRoot` apunta a `AppData\Local`): lo descartó él mismo y usó el diff aditivo + la corrida desde el repo.
- **Checklist anti-hábitos tóxicos** (cubierto por el dictamen: Critical/High/Medium = ninguno; contrato reproducido fila por fila; sin `continue-on-error` ni checks debilitados; diff puramente aditivo):
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No degradar el chequeo de errores en paths críticos (exit codes 0/1/2 conservados).
  - [x] Verificar cobertura SDP: `SKILLS_CARGADAS` cubre CI/release + git + incremental + TDD.
- **Veredicto:** ✅ **approve**. Nits aplicados y re-verificados: hint del SKIP con `-CratePath` y "at or under" en el mensaje OK (`8 MiB→0`, `11 MiB→1`, `sin crate→0`, AST 0). Nits no aplicados por YAGNI: redondeo de MiB en el borde (los bytes exactos desambiguan) y `.crate` de 0 bytes (es techo de tamaño, no validez del tarball).
- **Seguimiento no bloqueante:** `release-verify.yml` solo hace checkout → en CI el gate SKIPea; un `cargo package -p vantadb --no-verify` antes del verify (o un job en PR) lo convertiría en gate real en CI (fuera de scope: workflow de otro carril).

## Notas
- Claim no ejecutado: el contador WIP del server está inflado por task files archivados (bug conocido); la tarea fue asignada por el orquestador y esta zona es de un único carril.
- Umbral elegido 8 MiB: 20% de margen bajo el límite duro de 10 MiB. Si el paquete legítimo crece, el gate obliga a una decisión explícita (subir umbral o recortar el paquete) en vez de un 413 sorpresivo.

### Context Save Point (2026-12-16)

Matriz contra el script real (`-Tag v0.9.0 -FixtureAssets <assets> -ManifestPath <fixture>`):

| Caso | Exit | Línea de tamaño |
|------|------|-----------------|
| `.crate` real 1847897 B (1.76 MiB) | 0 | `OK … under the 8 MiB gate (crates.io limit 10 MiB)` |
| fixture 11 MiB (11534336 B) | 1 | `FAIL … over the 8 MiB gate; crates.io rejects uploads over 10 MiB with HTTP 413. Remediation: …` |
| boundary 8 MiB (8388608 B) | 0 | `OK …` (exactamente el umbral no falla) |
| boundary 8 MiB + 1 (8388609 B) | 1 | `FAIL …` |
| sin `-CratePath` y sin `target/package/…crate` | 0 | `SKIP no .crate at … - run 'cargo package -p vantadb --no-verify' …` |
| `-CratePath` inexistente | 2 | `FAIL crate not found: …` |
| regresión `-FixtureAssets "x"` (FIND-261) | 1 | 3 FAIL + 2 SKIP (idéntico al previo, +1 SKIP de tamaño) |

Además: `[Parser]::ParseFile` → 0 errores; `cargo fmt --check` → exit 0; `scripts/validate-docs-coverage.ps1` → exit 1 **pre-existente** (`src/config.rs` 4 gaps, `src/error.rs` 1, drift del espejo `skills/vantadb-mcp`), ajeno a este diff (no toca `src/` ni `docs/api/`).
