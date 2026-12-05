---
title: "FIND-480: documented_only declara ahora el canal crates.io de vantadb-wasm (que no existe, y el manifiesto no lo decía)"
kind: task
status: completed
description: "`documented_only` sólo listaba `crates.io vanta-memory`; `vantadb-wasm` no se publica en crates.io (publish = false, release = false) y quedaba fuera del registro que `verify-release.ps1` imprime como SKIP. Añadida la entrada con las dos razones que la sostienen."
---

# FIND-480: `documented_only` completo — el canal crates.io de `vantadb-wasm`

## Metadata

- **Fuente:** `docs/dev/Backlog.md` → `FIND-480` (fila del plan `2026-12-04-correcciones-lote.md:114`, § CI, release & packaging)
- **Esfuerzo:** 🟢 1 h
- **Prioridad:** 🟢 Baja (Nice-to-have)
- **Tipo:** manifiesto de release (JSON) + registro de tarea — sin código Rust, sin workflows
- **Creado:** 2026-12-04
- **Estado:** ✅ COMPLETED
- **Medición:** antes: `-Tag v0.9.0` (modo fixture, sin red) → **1** línea `SKIP` de `documented_only` (`crates.io vanta-memory`) + `registries: 15`; `rg -n 'crates.io' release-manifest.json` dentro de la lista → **sólo `vanta-memory`**. Después: mismo comando → **2** líneas `SKIP` (`vanta-memory` + `crates.io vantadb-wasm`), `registries` sigue en **15**, `ALL GREEN (FIXTURE …)` exit 0. Registro, no gate: el cambio no altera la cantidad de checks (15 registries + 14 assets), sólo completa el inventario de lo que **no** se publica y por qué.
- **Archivo tocado en producción:** `release-manifest.json` (exclusivo de este carril)
- **SDP:** `campaign_detect_task_type` → `unknown` (JSON/manifiesto, sin tipo detectado) · `campaign_discover_skills_v2 phase=BUILD` → base `campaign-executor`/`progreso` + pins `ci-cd-and-automation`, `git-workflow-and-versioning`, `security-and-hardening` + `writing-guidelines`. Cargadas: `documentation-skill` (obligatoria al tocar `docs/`), `ci-cd-and-automation`, `git-workflow-and-versioning`, `.opencode/rules/release-ci.md`. Descartadas: `writing-plans` (cambio de 4 líneas, sin plan), `incremental-implementation` (un solo slice reversible), `security-and-hardening` (no hay trust boundary: un manifiesto estático ya versionado; se registra el pin pero no hay checklist que aplicar).

## Búsqueda de código

`codegraph_codegraph_explore` no indexa `.json` de configuración de release ni workflows; el blast radius se levantó con `rg` + lectura completa de `release-manifest.json` (90 L antes del cambio, 94 L después), `release-plz.toml` (106 L), `vantadb-wasm/Cargo.toml` (cabecera), `scripts/verify-release.ps1` (1-159), `.github/workflows/release-npm-wasm.yml` (1-200) y `.opencode/rules/release-ci.md` (42 L).

## Impacto mapeado (Regla 0)

- **Leído completo:** `release-manifest.json` (90 L antes del cambio), `release-plz.toml` (106 L), `scripts/verify-release.ps1` (159 L leídas: 1-159), `.github/workflows/release-npm-wasm.yml` (200 L), `.opencode/rules/release-ci.md` (42 L), `vantadb-wasm/Cargo.toml:1-30`, `docs/dev/tasks/FIND-261.md` (185 L, predecesor del mismo script).
- **Referencias hacia dentro (quién lee el manifiesto):** `scripts/verify-release.ps1:90-91` (parse; fail-closed con exit 2 si no se puede leer), `:136` (`documented_only` → `Write-Skip`; era `:130` antes de que el carril de `FIND-474` creciera el comentario de cabecera en +6 líneas), `:103`/`:106`/`:109` (guards de listas vacías en `github.binaries`/`wheels.platforms`/`registries`), `scripts/docs/sync-workspace-version.mjs:402-408` (bumpea **sólo** `version`/`tag`), `.github/workflows/release-verify.yml:46` (único call site), `docs/dev/workflow/TOKEN-ROTATION.md:185`, `docs/dev/workflow/PUBLISH.md:65` (runbook: "el manifiesto al día con el tag").
- **Referencias hacia fuera:** GitHub REST API (`releases/tags/<tag>`), registries crates.io / PyPI / npm (`registries[]`), assets + `.sha256`. Nada de eso lo toca el cambio.
- **Qué se rompe si el manifiesto declara un destino que no existe:** `registries[]` → un `FAIL <label> <ver> NOT live` (exit 1) que reporta un destino inexistente como release incompleto. Por eso `crates.io vantadb-wasm` **no** va a `registries` (a diferencia de `npm vantadb-wasm`, que sí está en `release-manifest.json:35-38` y se verifica).
- **Qué se rompe si omite uno que sí existe:** el destino se publica y nadie lo verifica — el fail-open que costó 3 publishes en 0.9.0 (`docs/dev/reviews/2026-10-20-release-v0.9.0-postmortem.md`).
- **Qué se rompe al añadir una fila a `documented_only`:** nada de comportamiento — se suma una línea `SKIP` informativa al log. No crea checks, no los quita, no altera exit codes.
- **Veredicto:** cambio aditivo de 4 líneas en un campo puramente declarativo (un `Write-Skip`), con consumidor único (`verify-release.ps1`) que no cuenta ni valida cardinalidad. Sin efecto en el gate: `registries` (15) y assets (14) quedan idénticos.

## Diagnóstico — qué era verdad y qué no

### La premisa: CONFIRMADA (con citas movidas)

| Afirmación de la fila | Estado en `HEAD` |
|---|---|
| `documented_only` no menciona `crates.io vantadb-wasm` | **CONFIRMADA.** La clave `documented_only` está en `release-manifest.json:84` y su único objeto `crates.io` era `vanta-memory` (`:86`). La cita `:41-46` de la fila es **stale** — hoy esas líneas son los adapters PyPI; `FIND-818` ya había anotado el desplazamiento. |
| `vantadb-wasm` se publica en crates.io | **REFUTADA.** `release-plz.toml:58` → `release = false` (comentario `:55-57`: "distributed via npm (wasm-pack), not crates.io"). Además `vantadb-wasm/Cargo.toml:12` → `publish = false` (`FIND-473`, defense-in-depth contra `cargo publish --workspace`). La cita `:57` de la fila también es stale. |
| El manifiesto "declara un conjunto de destinos incompleto" | **CONFIRMADA en el sentido correcto:** lo incompleto es el **registro negativo** (qué NO se publica y por qué), no la lista de verificaciones. `npm vantadb-wasm` sí figura en `registries:36-38`; `crates.io vantadb-wasm` no figuraba en ninguna de las dos listas. |

### Evidencia de que el canal crates.io no existe

| Fuente | Lectura |
|---|---|
| `release-plz.toml:53-58` | `[[package]] name = "vantadb-wasm"` · `release = false` → release-plz **no** lo actualiza, no le escribe changelog y no lo publica. |
| `vantadb-wasm/Cargo.toml:11-12` | `publish = false` → el crate **no es publicable** a crates.io ni con `cargo publish -p vantadb-wasm` explícito. |
| `.github/workflows/release-npm-wasm.yml:126,182-186` | El único job de publicación es `Publish vantadb-wasm to npm` (`npm publish` dentro de `vantadb-wasm/pkg`). No hay `cargo publish` en ese workflow. |
| `rg -n 'cargo publish' .github/workflows/` | Sólo `nightly.yml:349` (`cargo publish -p vantadb --dry-run`) y `release.yml` (release-plz, crate `vantadb`). Ninguno menciona `vantadb-wasm`. |
| `docs/api/COMPATIBILITY.md:20` | "`vantadb-wasm` is npm-distributed and has no crates.io baseline, so it is skipped by the tool" (`cargo semver-checks`). |
| `https://crates.io/api/v1/crates/vantadb-wasm` | **404** — el crate nunca existió en el índice (verificado 2026-12-04). |
| `https://registry.npmjs.org/vantadb-wasm/latest` | `vantadb-wasm@0.9.0`, publisher `GitHub Actions` con `trustedPublisher: github` (OIDC) — el canal real está vivo. |

### Por qué la corrección es la entrada, no otra cosa

La hipótesis del brief ("la lista se escribió cuando el crate era solo npm") se confirma: `npm vantadb-wasm` entró a `registries` y nadie revisó la lista negra. El brief también advertía "si no se publica en crates.io, la entrada correcta puede ser otra (explicar por qué no está)". La conclusión con evidencia es que **sí corresponde la entrada**, con dos matices que la fila no tenía:

1. La razón no es sólo `release-plz.toml` (`release = false`): hay un segundo cerrojo a nivel Cargo (`publish = false`, `FIND-473`). Citar sólo el primero describiría un `cargo publish -p vantadb-wasm` que hoy también falla — el `reason` nombra los dos.
2. El label es `crates.io vantadb-wasm`, **no** `vantadb-wasm`: el paquete npm sí se publica (y está en `registries`). Etiquetarlo sin el canal haría creer que no se distribuye en absoluto.

Sobre el formato: la entrada existente usa `{ label, reason }`, con `reason` = causa + `; excluded from the check`. La nueva respeta ambas partes.

## Steps

| # | Step | Estado |
|---|---|---|
| 1 | Re-verificar premisa en `HEAD` (registro negativo incompleto) y refutar "se publica en crates.io" | ✅ |
| 2 | Añadir la entrada `crates.io vantadb-wasm` a `documented_only` con la razón completa | ✅ |
| 3 | Verificar JSON + render offline del `SKIP` sin alterar el conteo de checks | ✅ |
| 4 | Task file (Impacto / Contrato / Invariantes / DoD) + gates de docs | ✅ |
| 5 | Review P2-01 (`vanta-review`) | ✅ |

## Verificación (medida, no auto-reporte)

Modo fixture = `-FixtureAssets` con los 14 assets que el propio manifiesto declara, así el camino offline no depende de la red y el exit 0 significa "todos los assets esperados están declarados", no "no miré nada".

```powershell
$m = Get-Content -Raw release-manifest.json | ConvertFrom-Json
$assets = @(); foreach ($b in $m.github.binaries) { $n = "vantadb-$($b.target).$($b.ext)"; $assets += $n; $assets += "$n.sha256" }
foreach ($p in $m.github.wheels.platforms) { $assets += (($m.github.wheels.template -replace '\{version\}','0.9.0') -replace '\{platform\}',$p) }
pwsh -NoProfile -File scripts/verify-release.ps1 -Tag v0.9.0 -FixtureAssets ($assets -join ',')
```

| Comando | Antes | Después |
|---|---|---|
| `ConvertFrom-Json` sobre `release-manifest.json` | OK, `documented_only.Count = 1` | OK, `documented_only.Count = 2` |
| mismo comando de arriba, filtrado a `SKIP crates\.io`\|`ALL GREEN`\|`FAIL` | exit 0 · 14 `OK` · **1** línea `SKIP crates.io` (`vanta-memory`) · `ALL GREEN (FIXTURE - assets only, no registry check) - v0.9.0` | exit 0 · 14 `OK` · **2** líneas `SKIP crates.io` (`vanta-memory` + `vantadb-wasm`) · mismo `ALL GREEN` |
| `registries.Count` (invariante del gate) | 15 | **15** (sin cambio: la entrada es registro negativo, no verificación) |
| `node scripts/docs/check-docs.mjs` | exit 1 · 1 violación **gating** (`docs/dev/tasks/FIND-245.md`, 401 chars, otro carril) · huérfanos (reporting only) de otros carriles | exit 1 · **la misma** violación gating (este task file pasa el schema) · un huérfano más: `FIND-480.md`. El huérfano es *reporting only* (no gatea) y es la misma clase que los de `FIND-245`/`FIND-286`/`FIND-474`: el task file no se enlaza desde ninguna parte hasta que el orquestador cierre la fila, y `docs/dev/Backlog.md`/`plans/**` están fuera de la zona de este carril. |
| `node scripts/docs/check-links.mjs` | 0 broken markdown links · 1 wikilink budgeted (archivo histórico, ajeno) | **idéntico** |
| `pwsh -NoProfile -File scripts/validate-docs-coverage.ps1` (check SDP) | — | exit 0 · `0 gaps` (38+84+41+56+57+55 items ok; no toca API pública) |

## Contrato

`documented_only` de `release-manifest.json` contiene una entrada por cada canal de publicación **declarado como no publicado**, con el formato `{ "label": "<registry> <paquete>", "reason": "<causa>; excluded from the check" }`. Verificación exacta:

```powershell
pwsh -NoProfile -File scripts/verify-release.ps1 -Tag v0.9.0 -FixtureAssets ($assets -join ',')
```

debe imprimir **dos** líneas `SKIP` **de `documented_only`** — `crates.io vanta-memory: …` y `crates.io vantadb-wasm: npm-distributed via wasm-pack only (publish = false in Cargo.toml, release = false in release-plz.toml); excluded from the check` — y seguir dando `ALL GREEN` exit 0 con `registries` en 15. (El log tiene una tercera línea `SKIP` en modo fixture — `registries: not queried in FIXTURE mode`, `verify-release.ps1:146` — que no es de `documented_only`: filtrá por `'SKIP crates\.io'` para contar 2.) En el otro sentido: el manifiesto **no** puede declarar `crates.io vantadb-wasm` en `registries` (sería un `FAIL … NOT live` permanente, porque el crate no existe en el índice).

Empaquetado como script efímero (mismo contenido, un solo comando; vive en `%TEMP%`, no en el repo):

```powershell
pwsh -NoProfile -File "$env:TEMP\opencode\find480\contract.ps1"
# documented_only=2 registries=15 assets=14 skips=2 verify_exit=0
# OK FIND-480 contract   (exit 0)
```

Corrido con `campaign_verify_cmd` → `passed: true`, `exitCode: 0`, 1.5 s.

## Invariantes de dominio (handoff - MUST)

- **Invariantes a preservar:** (1) `registries[]` sólo lista destinos **verificables** — una entrada ahí debe resolver 200 en el registry, y `crates.io vantadb-wasm` no lo hace (404, 2026-12-04); (2) el manifiesto sigue siendo fuente única de la lista de assets/registros (`FIND-342`): no se agregan listas hardcodeadas en `release-manifest.json` ni en `verify-release.ps1`; (3) `scripts/docs/sync-workspace-version.mjs` bumpea sólo `version`/`tag` — la lista `documented_only` es estática y no debe versionarse; (4) exit codes del script `0/1/2` intactos (`release-verify.yml` y `PUBLISH.md` dependen de ellos).
- **Comandos de verificación:** los de la tabla §Verificación (todos `pwsh`/`node`, sin `cargo`).
- **Deuda pendiente:** ver §Deuda.

## Lo que NO se verificó (declarado)

- **`-Tag v0.9.0` contra la API y los registries (camino con red):** no se corrió. El cambio no toca `registries[]` ni los assets, y el modo fixture ejerció exactamente la rama que sí cambió (`:136` `Write-Skip`). El camino con red consume rate limit anónimo de GitHub y no agrega evidencia sobre este campo.
- **Publicación futura del crate:** `publish = false` y la entrada 404 se leyeron en el estado actual. Si el owner decide abrir el canal crates.io, la entrada debe **borrarse** en el mismo cambio que quite `publish = false` (ver §Deuda).
- **`docs/dev/workflow/PUBLISH.md`:** no se tocó (carril `FIND-474` en curso) aunque el runbook sea el otro consumidor del manifiesto. No afirma nada sobre `documented_only` que este cambio contradiga — `rg -n 'documented_only' docs/dev/workflow/` da un hit genérico en `TOKEN-ROTATION.md:185` (más el que el carril de `FIND-474` está escribiendo en `PUBLISH.md` mientras corre esta tarea: conteo volátil por concurrencia, no por este cambio).

## Deuda técnica (Regla 6)

Saldo **cero o negativo**: +4 líneas declarativas, 0 abstracciones, 0 dependencias. Cierra una omisión del registro visible de canales.

Deuda registrada, no de esta fila (patrón, no instancia):

1. **La `reason` duplica estado ajeno.** `crates.io vantadb-wasm` repite en texto lo que dicen `vantadb-wasm/Cargo.toml:12` y `release-plz.toml:58`. Ningún gate detecta que ese texto quedó viejo si el crate se habilita — mismo modo de falla que `FIND-474` (doc que contradice el manifiesto). Si el owner abre el canal, el cambio debe borrar la entrada.
2. **El registro negativo sigue incompleto en el resto del workspace.** `publish = false` aparece en 8 `Cargo.toml` (`vantadb-wasm:12`, `vantadb-node:8`, `vantadb-python:8`, `vantadb-mcp:8`, `vantadb-server:7`, `vanta-proxy:7`, `vantadb-ffi-core:8`, `fuzz:4`) y sólo `vantadb-wasm` tiene fila en `documented_only`. `vantadb-node` y `vantadb-python` se distribuyen igual (npm/PyPI) y ya están en `registries`; los demás no publican en ningún registry. Decidir cuáles merecen fila es triage de una fila `FIND-*` aparte, no de esta (scope creep: ampliaría el diff sin gate que lo pida).

## Definition of Done

| Nivel | Gate | Estado |
|---|---|---|
| **Task** | Contrato verificable arriba cumplido + verificación mecánica (§Verificación: JSON parse, render offline con 14 assets, invariante `registries = 15`) | ✅ |
| **Docs** | `check-docs.mjs` sin violaciones nuevas · `check-links.mjs` sin links nuevos · frontmatter `title`+`kind: task`+`status` + `## Metadata` | ✅ |
| **Commit** | Conventional commit + índice privado (`git-commit-isolated.ps1`) | ⏸️ **no aplica en esta invocación**: el brief pide explícitamente **no** commitear ni `git add` (H-03); lo hace el orquestador |
| **Release** | `dev-tools/verify.ps1` completo (incluye `cargo`) | N/A — fuera del alcance declarado del brief («NADA de cargo») y este cambio no participa de ningún gate de Cargo |

## Review P2-01

Reviewer: `vanta-review` (contexto fresco). Tier por glob: `release-manifest.json` no matchea ningún path adversarial y `docs/dev/tasks/**` tampoco → **Fast** (spot-check del reviewer, sin adversarial completo). Veredicto: **✅ APPROVE**, sin Critical ni Required; 3 Optional (precisión de prosa y deuda de consistencia, ninguno del change).

| Ronda | Veredicto | Qué se hizo |
|---|---|---|
| 1 | ✅ `approve` | Sin Required. Optional 1 aplicado (el contrato decía "dos líneas `SKIP`" y el log tiene tres: la de `registries: not queried in FIXTURE mode` no es de `documented_only` → contrato y tabla ahora filtran `SKIP crates\.io`). Optional 2 registrado en §Deuda (8 crates con `publish = false`, 1 sola fila). Optional 3 aplicado: este §Review. Nits de concurrencia (huérfanos y hits de `rg`, que crecen con otros carriles) reescritos sin conteos absolutos. |

Dictamen (literal):

> «**Veredicto:** ✅ **APPROVE**… **Premisa (H-07):** **confirmada, con citas movidas.** … "se publica en crates.io" → **refutada**: `vantadb-wasm/Cargo.toml:12 publish = false`; `release-plz.toml:58 release = false`; `crates.io/api/v1/crates/vantadb-wasm` → **404** re-ejecutado hoy; `registry.npmjs.org/vantadb-wasm/latest` → **200, 0.9.0**. … **Contrato:** **pasó** — comando exacto ejecutado por mí, exit **0**, **14 OK**, **0 FAIL**, **2** líneas `SKIP` de `documented_only` con el texto exacto que el contrato exige, `registries.Count = 15`. Estado "antes" reproducido con un manifiesto temporal vía `-ManifestPath`: 1 `SKIP` de `documented_only`, `registries = 15`, exit 0.»

> «**Critical Issues** Ninguna. **Required Changes** Ninguna.»

> «**What's Done Well** — **La premisa se refutó, no se asumió.** El brief dejaba abierto "si no se publica, la entrada correcta puede ser otra"; el implementador fue a la evidencia de dos cerrojos (`publish = false` es un segundo lock que la fila no tenía) y ajustó la `reason` en vez de copiar el `release = false` del Backlog… **Label con canal** (`crates.io vantadb-wasm`, no `vantadb-wasm`): evita la lectura falsa "no se distribuye en absoluto"… **Disciplina de zona respetada** … confirmado por `git status`.»

> «**Recomendación** (no bloqueante): abrir un `FIND-*` de consistencia del registro negativo — `vantadb-node`, `vantadb-mcp`, `vanta-proxy`, `vantadb-server`, `vantadb-python`, `vantadb-ffi-core` … también tienen `publish = false` y no figuran en `documented_only`. FIND-480 cerró la instancia de `vantadb-wasm`; el patrón sigue abierto.» → registrado en §Deuda y en `DEUDA` del `RESULTADO` (el Backlog está fuera de la zona de este carril).

**ACCEPT P2-01:** `reviewer_context = vanta-review` (sesión fresca, sin acceso a la implementación) ≠ `author_context = implementador FIND-480`.

## No tocado (scope discipline)

- `docs/dev/workflow/PUBLISH.md` — otro carril (`FIND-474`) lo edita ahora.
- `scripts/verify-release.ps1` — su `:136` ya renderiza `documented_only`; no necesitó cambios.
- `.github/**`, `release-plz.toml`, `vantadb-wasm/Cargo.toml` — la evidencia, no el objetivo.
- `docs/dev/Backlog.md` y `docs/dev/plans/**` — el orquestador cierra esas filas; el cierre documental de esta tarea vive acá.
