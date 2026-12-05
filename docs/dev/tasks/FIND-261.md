---
title: "FIND-261: el gate de release ya fallaba con el sidecar ausente; lo que faltaba era que fallara cuando no podía verificar"
kind: task
status: completed
description: "La rama `else` de `:86` ya fallaba con el sidecar ausente (premisa literal refutada en `HEAD`), pero la otra mitad del contrato seguía abierta: un manifiesto que renderiza listas vacías verificaba cero cosas e imprimía `ALL GREEN` exit 0. Cerrado con tres guardas fail-closed, mensajes que nombran asset y tag, y un modo `-FixtureAssets` sin red."
---

# FIND-261: endurecer `verify-release.ps1` a fail-closed

## Metadata

- **Fuente:** `docs/dev/Backlog.md` → `FIND-261` (fila del plan `2026-12-04-correcciones-lote.md`, § CI, release & packaging)
- **Esfuerzo:** 🟢 30 min
- **Prioridad:** 🟢 Baja
- **Tipo:** script de gate de release (PowerShell) — sin código Rust
- **Creado:** 2026-12-04
- **Estado:** ✅ COMPLETED
- **Medición:** antes: `-Tag v0.9.0 -FixtureAssets x -ManifestPath <fixture con listas vacías>` → **exit 0 `ALL GREEN`** (0 verificaciones, release reportado como verificado). Después: mismo escenario → **exit 1**, 3 checks FAILED; escenario literal de la fila (`-FixtureAssets <archivo> -ManifestPath <fixture de 1 binario>`) → **exit 1** `FAIL vantadb-x86_64-pc-windows-msvc.zip.sha256 missing for v0.9.0 - no checksum sidecar, the archive cannot be verified`; camino real `-Tag v0.9.0` → **exit 0, 29 `OK`** (paridad con `HEAD`). **Premisa literal refutada:** `:86` ya tenía rama `else` → `Write-Bad` desde `82d518acb`.
- **Archivo tocado en producción:** `scripts/verify-release.ps1` (exclusivo de este carril)
- **SDP:** `campaign_detect_task_type` → `unknown` (script PowerShell, no hay tipo detectado) · `campaign_discover_skills_v2 phase=BUILD` → base `campaign-executor` + `progreso`, lifecycle `incremental-implementation`/`test-driven-development`/`context-engineering`/`source-driven-development`/`doubt-driven-development`/`frontend-ui-engineering`. Cargadas: `test-driven-development` (RED con fixture antes del fix, GREEN después; `frontend-ui-engineering` descartada por no tocar UI). La verificación adversarial P2-01 se delega a `vanta-review`.

## Búsqueda de código

`codegraph_codegraph_explore` no indexa `.ps1` (el grafo cubre Rust); el blast radius se levantó con `rg` + lectura completa de los dos ficheros implicados (`scripts/verify-release.ps1`, `release-manifest.json`) y de los callers (`release-verify.yml`, `PUBLISH.md`, `TOKEN-ROTATION.md`, `justfile`, `.githooks/*`).


## Impacto mapeado (Regla 0)

- **Leído completo:** `scripts/verify-release.ps1` (184 líneas, antes del cambio), `release-manifest.json` (90 líneas), `.opencode/rules/release-ci.md` (42 líneas), `docs/dev/workflow/PUBLISH.md` §Post-release verification, `docs/dev/tasks/closed/DIST-05.md` (§Review, OPTIONAL que originó la fila), `docs/dev/Backlog.md:211` (fila `FIND-261`), `docs/dev/plans/2026-12-04-correcciones-lote.md:111`.
- **Referencias hacia dentro (quién invoca el script):** `.github/workflows/release-verify.yml:46` (`./scripts/verify-release.ps1 @params`, splatting **por nombre** desde `FIND-789` → añadir un parámetro no rompe la invocación); `docs/dev/workflow/PUBLISH.md:55,66,495`; `docs/dev/workflow/TOKEN-ROTATION.md:146,199`; `docs/dev/tasks/closed/DIST-05.md:107-108`. **Sin** invocación desde `justfile`, `.githooks/pre-commit` ni `.githooks/pre-push` (verificado con `Select-String`), así que el gate pre-commit/pre-push no cambia.
- **Referencias hacia fuera:** `release-manifest.json` (fuente única de assets/registros, `FIND-342`), GitHub REST API (`releases/tags/<tag>`), registries (crates.io / PyPI / npm), y el asset + `.sha256` descargados en `-Smoke`.
- **Consumidores del contrato de salida:** el humano en `PUBLISH.md` (paso 8) y el job de `release-verify.yml`. Ambos dependen de **exit code** (`0` verde / `1` fallo) y de líneas `OK/FAIL/SKIP`; los cambios conservan los tres prefijos y los exit codes `0/1/2`.
- **Veredicto:** cambio contenido a un fichero que no tiene otros consumidores que el gate de release; se preservan firma existente (`-Tag`, `-Smoke`, `-Repo`), exit codes y formato de salida. No toca `.github/workflows/release-verify.yml`, `docs/dev/workflow/PUBLISH.md` (de `FIND-474`), `Backlog.md` ni `plans/**`.

## Diagnóstico — qué era verdad y qué no

### La premisa literal: refutada en `HEAD`

La fila dice que «la verificación puede saltarse el checksum si el archivo no existe». La rama que lo impediría **ya existe**, y existe desde el commit que creó el script (`82d518acb`, DIST-05, 2026-10-04):

```powershell
# scripts/verify-release.ps1:83-87 (HEAD, antes del cambio)
foreach ($b in $manifest.github.binaries) {
  $archive = "vantadb-$($b.target).$($b.ext)"
  if ($assetNames -contains $archive) { Write-Ok $archive } else { Write-Bad "$archive missing" }
  if ($assetNames -contains "$archive.sha256") { Write-Ok "$archive.sha256" } else { Write-Bad "$archive.sha256 missing" }
}
```

El `OPTIONAL` que originó la fila (`docs/dev/tasks/closed/DIST-05.md:186`, «fail-closed del `.sha256` faltante») apuntaba en realidad a `install.ps1`, que era el que hacía *warn-and-continue*; ese se cerró con `FIND-641` y hoy `scripts/install.ps1:100-110` aborta explícitamente («fail-closed: missing .sha256 or mismatch → abort»). Se verificó también que `"$archive.sha256"` **no** es acceso a propiedad en PowerShell (interpolación: `$archive` + `.sha256`, comprobado en la 7: `$a="x"; "$a.sha256"` → `x.sha256`), así que la comparación de nombres es correcta.

### El fail-open que sí queda: verificar **cero** cosas y reportar verde

La otra mitad del contrato —«nunca reporta verificado lo que no pudo verificar»— sí estaba abierta. Toda la lista de expectativas se deriva del manifiesto (`FIND-342`, sin fallback hardcodeado, correcto), pero un manifiesto que renderiza **lista vacía** no entra al `foreach`: cero `Write-Bad`, `$script:fail` se queda en `0` y el script imprime `ALL GREEN` exit 0. Tres campos lo permiten:

| Campo | Escenario | Antes | Después |
|---|---|---|---|
| `github.binaries` | clave renombrada / vaciada por error, **aunque `binaries_documented_only` tenga filas** | 0 checks, `ALL GREEN` exit 0 | `FAIL release-manifest.json declares no github.binaries - no binary can be verified` — exit 1 |
| `github.wheels.platforms` | lista vacía | 0 wheels verificados, `ALL GREEN` | `FAIL ... declares no github.wheels.platforms` — exit 1 |
| `registries` | lista vacía | 0 registries verificados, `ALL GREEN` | `FAIL ... declares no registries` — exit 1 |

> El guard de `binaries` **no** admite la exención `binaries_documented_only`: una fila en `documented_only` explica un binario que no se publica, no sustituye a la verificación de los que sí. Contra-ejemplo medido (ronda 1 del review): `binaries: []` + 1 fila en `documented_only` + 1 wheel → antes `OK <wheel>` + `ALL GREEN` exit 0 con **0 binarios verificados**; con el guard sin `-and` → exit 1.

Es el mismo defecto que costó 3 publishes en el 0.9.0 (post-mortem: *«ninguno detectado por un gate»*): un gate que no puede comprobar no debe callarse. `Write-Skip` sigue reservado a lo **declarado** fuera de alcance (`documented_only`), que sí es una decisión y no una imposibilidad.

### Mensajes: nombrar asset y tag

- El sidecar ausente en la sección de assets decía `FAIL <asset>.sha256 missing` sin decir por qué importa ni para qué tag.
- En `-Smoke`, el `.sha256` ausente caía en el `catch` genérico (`FAIL smoke failed: <excepción HTTP>`): fallaba, sí, pero el mensaje no nombraba el asset — el que lee el log no sabía qué publicar.

## Steps

| # | Step | Estado |
|---|---|---|
| 1 | Seam de test: `-FixtureAssets` (modo fixture, sin red) + `-ManifestPath` resuelto tras `param()` | ✅ |
| 2 | Guardas fail-closed para listas de expectativas vacías (binaries / wheels / registries) | ✅ |
| 3 | Mensajes que nombran asset + tag (sección assets y `-Smoke`) | ✅ |
| 4 | Verificación con fixtures (RED→GREEN) + camino real v0.9.0 (29 `OK`, exit 0) + parse PS 5.1/7 | ✅ |
| 5 | Task file (Contrato / Invariantes / DoD) + Review P2-01 ronda 1 → 3 Required atendidos | ✅ |
| 6 | Re-review ronda 2 | ✅ |

## Verificación (medida, no auto-reporte)

Los fixtures viven en `$env:TEMP\find261` (efímeros; los comandos de abajo los reconstruyen).

| Comando | Antes del cambio | Después |
|---|---|---|
| `-Tag v0.9.0` contra el release real (red) | exit 0 · `ALL GREEN` · 29 líneas `OK` (14 assets + 15 registries) | exit 0 · `ALL GREEN` · **29 líneas `OK` idénticas** |
| `-Tag v0.9.0 -Smoke` | exit 0 · `sha256 verified` + `vanta-cli 0.9.0` | exit 0 · `sha256 verified (vantadb-x86_64-pc-windows-msvc.zip)` + `vanta-cli --version -> vanta-cli 0.9.0` |
| fixture: 1 binario, asset presente, **sidecar ausente** (`-ManifestPath one-binary.json -FixtureAssets <archivo>`) | exit 1 (la rama `else` ya existía) con `FAIL <asset>.sha256 missing` | exit 1 con `FAIL vantadb-x86_64-pc-windows-msvc.zip.sha256 missing for v0.9.0 - no checksum sidecar, the archive cannot be verified` |
| fixture: expectativas vacías (`binaries: []`, `wheels.platforms: []`, `registries: []`) | **exit 0 `ALL GREEN`** ← fail-open | **exit 1** · `FAIL ... declares no github.binaries` + `no github.wheels.platforms` + `no registries`, 3 checks FAILED |
| fixture: `binaries: []` + 1 fila en `binaries_documented_only` + 1 wheel (contra-ejemplo de la ronda 1 del review) | exit 0 `ALL GREEN` con 0 binarios verificados | **exit 1** · `FAIL ... declares no github.binaries` + `no registries`, 2 checks FAILED |
| fixture: release completo (14 assets reales de v0.9.0 vía `-FixtureAssets`, sin red) | n/a (el modo no existía) | exit 0 · `ALL GREEN (FIXTURE - assets only, no registry check) - v0.9.0` · 14 `OK`, 0 `FAIL` |
| `-Tag nope` | exit 2 `FAIL invalid tag` | exit 2 (sin cambio) |
| `-Tag v0.10.0` (tag inexistente) | exit 1 `FAIL release ... not found` | exit 1 (sin cambio) |
| `[Parser]::ParseFile` sobre el script | — | 0 errores en PowerShell 7.6.10 **y** en `powershell.exe` 5.1 |
| `node scripts/docs/check-docs.mjs` | — | el task file pasa el schema; la única violación gating restante es `docs/dev/tasks/FIND-245.md` (401 chars, pre-existente, otro carril) |

### Regresión atrapada durante la verificación (se declara porque no la cazó ningún gate)

Al pasar `-FixtureAssets` de `[string[]]` a `[string]` (ronda 1 del review, Required #1), el flag de modo quedó como `$null -ne $FixtureAssets`: un parámetro `[string]` **no enlazado vale `""`, no `$null`**, así que `$script:offline` daba **`$true` siempre** y el camino real de `-Tag v0.9.0` imprimía `FIXTURE mode` y fallaba los 14 assets. Lo detectó el propio `-Tag v0.9.0`: `14 check(s) FAILED` con `0 OK`. Arreglado con `$PSBoundParameters.ContainsKey('FixtureAssets')`; re-medido: `-Tag v0.9.0` → exit 0, 29 `OK`.

Reproducción de los tres fixtures:

```powershell
$t = "$env:TEMP\find261"; New-Item -ItemType Directory -Force $t | Out-Null
# expectativas vacías
'{"github":{"binaries":[],"binaries_documented_only":[],"wheels":{"template":"w-{version}-{platform}.whl","platforms":[]}},"registries":[],"documented_only":[]}' | Set-Content "$t\empty.json"
# un binario, para aislar el sidecar
'{"github":{"binaries":[{"target":"x86_64-pc-windows-msvc","ext":"zip"}],"binaries_documented_only":[],"wheels":{"template":"w-{version}-{platform}.whl","platforms":[]}},"registries":[]}' | Set-Content "$t\one-binary.json"
```

```powershell
# FAIL: archivo presente, sidecar ausente (el escenario de la fila)
pwsh -NoProfile -File scripts/verify-release.ps1 -Tag v0.9.0 -FixtureAssets "vantadb-x86_64-pc-windows-msvc.zip" -ManifestPath "$env:TEMP\find261\one-binary.json"
# exit 1

# FAIL: nada que verificar
pwsh -NoProfile -File scripts/verify-release.ps1 -Tag v0.9.0 -FixtureAssets "x" -ManifestPath "$env:TEMP\find261\empty.json"
# exit 1
```

**Uso del seam:** `-FixtureAssets` acepta **una lista separada por comas en un solo token** (`-FixtureAssets "a.zip,a.zip.sha256"`): bajo `pwsh -File` cada argumento llega como string, así que una lista pasada como varios tokens se bindea posicionalmente y el 2.º token cae en `-Repo` (lo cazó la ronda 1 del review). Sin el parámetro, el camino real es byte-idéntico al de `HEAD`.

## Lo que NO se verificó (declarado)

- **Contenido de los `.sha256` de las 4 plataformas que no son la del runner:** la sección de assets comprueba **presencia**; el contenido se comprueba solo para la plataforma actual en `-Smoke`. Descargar 5 sidecars por release es alcance distinto del contrato de esta fila y no es el fail-open que la fila describe. Candidato a fila nueva (sugerida: «verificar el contenido de los 5 `.sha256` en la sección de assets, no solo en `-Smoke`»).
- **El branch de sidecar ausente dentro de `-Smoke`** (`throw` con asset + tag): fail-closed por construcción (el `throw` cae en el `catch` que hace `Write-Bad`, exit 1), pero **sin fixture en vivo** — no hay release público con binarios y sin sidecars que descargar (`v0.7.0` no tiene binarios en absoluto, así que falla antes en la descarga del archivo). Se declara como tal en vez de presentarlo como medido.
- **`-Smoke` sobre el código final:** medido **verde** (`sha256 verified` + `vanta-cli --version -> vanta-cli 0.9.0`, exit 0) con los guards ya puestos; el reintento posterior a los retoques de mensaje quedó bloqueado por el rate limit anónimo de GitHub (`core remaining=0`, resetea 23:08). El único cambio en esa rama después de la corrida verde es el **texto** del `throw` (`missing` → `unusable … $($_.Exception.Message)`), no su control de flujo.
- **El gate repo-wide (`dev-tools/verify.ps1`)**: fuera del alcance de esta tarea (`NADA de cargo`, §6 del brief) y el script no está en ningún gate de Cargo. La verificación propia del contrato es la tabla de arriba.

## Contrato

`pwsh -NoProfile -File scripts/verify-release.ps1 -Tag v0.9.0 -FixtureAssets "vantadb-x86_64-pc-windows-msvc.zip" -ManifestPath <fixture de 1 binario>` → **exit code 1** y una línea `FAIL vantadb-x86_64-pc-windows-msvc.zip.sha256 missing for v0.9.0 - no checksum sidecar, the archive cannot be verified`. Y, en el otro sentido: ningún manifiesto que renderice **cero** expectativas puede imprimir `ALL GREEN` (exit 0). El camino real (`-Tag v0.9.0`) conserva exit 0 y sus 29 líneas `OK`.

## Invariantes de dominio (handoff - MUST)

- **Invariantes a preservar:** (1) el script no crece una segunda lista de assets — sigue renderizando todo desde `release-manifest.json` (`FIND-342`); (2) `-Smoke` debe seguir descargando el asset de la plataforma actual, comparar sha256 y **no** ejecutar el binario si no coincide o si no hay sidecar; (3) exit codes `0` (verde) / `1` (algún check falló) / `2` (input inválido) — `release-verify.yml` y `PUBLISH.md` dependen de ellos; (4) ningún invocador pasa `-FixtureAssets`/`-ManifestPath` (verificado: único call site `release-verify.yml:46` con `@{Smoke=$true}`).
- **Comandos de verificación:** los de la tabla §Verificación (todos `pwsh`, sin `cargo`).
- **Deuda pendiente:** ninguna (ver §Deuda).

## Deuda técnica (Regla 6)

Sin deuda nueva: el cambio **reduce** deuda (3 caminos fail-open → 3 guardas) y no introduce abstracciones ni dependencias.

## Definition of Done

| Nivel | Gate | Estado |
|---|---|---|
| **Task** | Contrato verificable arriba cumplido + verificación mecánica (tabla §Verificación: 4 fixtures + camino real + parse PS 5.1/7) | ✅ |
| **Commit** | Conventional commit + `git diff` limpio + verificación por contenido (`git-commit-isolated.ps1`) | ⏸️ **no aplica en esta invocación**: el brief pide explícitamente **no** commitear (H-03); el cierre lo hace el orquestador |
| **Release** | `dev-tools/verify.ps1` completo (6 pasos, incluye cargo) | N/A — fuera del alcance declarado del brief («NADA de cargo») y el script no participa de ningún gate de Cargo |



## Review P2-01

Reviewer: `vanta-review` (contexto fresco, rozando adversarial). Ronda 1 → `changes-required` (3 Required, ninguno sobre el contrato del sidecar); ronda 2 → **`approve`**. Los 3 Required y los 3 Optional de la ronda 1 se atendieron en el changeset.

| Ronda | Veredicto | Qué se hizo |
|---|---|---|
| 1 | 🔴 `changes-required` | (1) `[string[]]$FixtureAssets` perdía assets en silencio bajo `pwsh -File` (2.º token → `-Repo`) → pasado a `[string]` + `-split ','`; (2) task file `COMPLETED` sin Contrato/DoD/§Review → añadidos; (3) guard de `binaries` con `-and documented_only` dejaba verde con 0 binarios → quitado el `-and` |
| 2 | ✅ `approve` | Ronda 2 con el rate limit reseteado: re-midió el camino real y `-Smoke` **sobre el código final** (exit 0, 29 OK / `sha256 verified` + `vanta-cli 0.9.0`), los 4 fixtures, `-FixtureAssets ""` → exit 1, y `-ManifestPath` sin `-FixtureAssets` → vuelve a consultar la API (el bug del `""` corregido en la raíz, no parcheado). Sin Required nuevos; 3 nits de documentación aplicados |

Dictamen de la ronda 1 (literal):

> «Veredicto: 🔴 REQUEST CHANGES — el contrato de la fila (sidecar ausente → FAIL con asset+tag, exit≠0) PASA, pero quedan 3 Required: el seam de test pierde assets en silencio, el guard de listas vacías es más débil de lo que el task file declara, y el task file está COMPLETED con §Review vacío y sin Contrato/DoD.»
>
> «Premisa (H-07): CONFIRMADA Y PARCIALMENTE REFUTADA. Re-medido: la rama else→Write-Bad del sidecar existe desde 82d518acb (HEAD ya fallaba con sidecar ausente); el fail-open real es "0 expectativas → ALL GREEN exit 0", reproducido. Atribución correcta (DIST-05:128 apuntaba al warn-and-continue de install.ps1, hoy fail-closed). Contrato: PASA … Sin regresión en `-Smoke`.»
>
> «Bien hecho: guards antes de la API (un manifiesto vacío ahora reporta el defecto real, no "release not found"); mensajes que nombran asset+tag; exit codes 0/1/2 intactos; PS 5.1 parse+runtime verificados; camino real byte-idéntico (29 OK, exit 0).»

Optional de la ronda 1, también atendidos: `ALL GREEN (FIXTURE - assets only, no registry check)` (un log de fixture pegado no se confunde con una verificación real); el `catch` del sidecar de `-Smoke` ahora incluye `$($_.Exception.Message)` en vez de afirmar la causa; el comentario de los seams dice «no invoker passes these» en lugar de «no effect on the release gate».

Dictamen de la ronda 2 (literal, lo que cierra el gate):

> «Veredicto: ✅ APPROVE (ronda 2). Los 3 Required y los 3 Optional de la ronda 1 están cerrados y re-medidos por mí sobre el working tree final, sin commit. El contrato de la fila se cumple y el fail-open residual que quedaba (0 expectativas → ALL GREEN) ya no tiene variante: ni listas vacías ni `documented_only` eximen.»
>
> «`-Tag v0.9.0` → exit 0 / 29 OK / 0 FAIL (paridad con HEAD, sin banner FIXTURE); `-Tag v0.9.0 -Smoke` sobre el código FINAL → exit 0; sidecar ausente → exit 1 con el mensaje exacto del contrato; listas vacías → exit 1 (3 FAIL); contra-ejemplo `binaries:[] + documented_only` → exit 1; 14 assets en un token con comas → exit 0 / 14 OK / `ALL GREEN (FIXTURE …)`; `-FixtureAssets ""` → exit 1 / 14 FAIL; `-ManifestPath` sin `-FixtureAssets` → NO offline (API consultada: el bug del `""` está corregido en la raíz, no parcheado); `-Tag nope` → 2; `-Tag v0.10.0` → 1 (404); parse + runtime en 5.1 OK.»
>
> «Premisa (H-07): CONFIRMADA — la rama `else→Write-Bad` del sidecar ya existía en HEAD (82d518acb) y el fail-open real era "cero expectativas → verde", ahora cerrado sin excepción. Atribución correcta. DoD: Task ✅ · Commit N/A justificado (H-03, sin commit) · Release N/A justificado. Required: ninguno nuevo.»

Nits de la ronda 2, aplicados (solo comentarios/documentación, sin cambio de flujo): el ejemplo de `Usage:` del script muestra ya la forma de un solo token con comas; el comentario de los seams avisa que `-Smoke` **no** es offline (descarga de `github.com`, no de la API) y que combinarlo con `-FixtureAssets` corre un smoke real.


