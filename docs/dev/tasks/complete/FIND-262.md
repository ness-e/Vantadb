---
title: "FIND-262: Release-verify tag gate accepts pre-releases"
kind: task
status: completed
description: "The stable-tag gate in release-verify.yml used a shell glob whose trailing * swallowed -rc.1; replace it with an anchored numeric regex"
---

# FIND-262: Release-verify tag gate accepts pre-releases

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-262`, CI/release & packaging · Baja · 30 min)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-262`
- **Esfuerzo:** 🟢 30 min
- **Prioridad:** 🟢 Baja
- **Tipo:** CI/CD (workflow YAML, shell)
- **Creado:** 2026-12-04T00:00
- **last-synced:** 2026-12-04T00:00
- **Estado:** ✅ COMPLETED
- **Medición:** harness que **extrae el bloque `run:` del propio YAML** y lo ejecuta con bash. Contra `git show HEAD:.github/workflows/release-verify.yml` → `RESULT: FAIL` (los 3 de 5 casos pre-release dan `ACCEPTED`); contra el working tree con `shell: bash` + ERE anclada → `RESULT: PASS` (3/3 pre-releases `REJECTED`, 2/2 estables `ACCEPTED`).
- **Incógnitas (uphill):** 0
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Ninguno. `rg -n 'release-verify'` fuera de `docs/` y `.opencode/` devuelve 0 líneas: el workflow solo se dispara por `workflow_dispatch` (humano). El `schedule:` semanal está comentado apagado (`release-verify.yml:10-11`). |
| Callees | `steps.ver.outputs.ver` → `probe` (URL de descarga de crates.io, `:91`) y `tarball-build` (`cargo install --vers`, `:101`). `steps.ver.outputs.tag` (`:85`) **no lo consume nadie** — output muerto, preexistente. |
| Implicaciones | Un tag pre-release (`v0.9.0-rc.1`) deja de pasar el gate y el job `tarball-build` falla temprano con mensaje accionable, en vez de intentar resolver contra crates.io una versión que este proyecto no publica como pre-release. Ningún otro workflow produce tags `-rc` (release-plz genera estables; política veta tags manuales), así que no se pone en rojo ningún release que hoy pase legítimamente. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `.github/workflows/release-verify.yml` (87 L en `HEAD`; 102 L con el fix) — foco en el job `tarball-build`
  - `.opencode/rules/release-ci.md` (42 L)
  - `docs/dev/workflow/PUBLISH.md` (§ post-release verification, lectura), `docs/dev/workflow/RULES.md` (§13 historia, §11 commit)
  - `docs/dev/tasks/FIND-264.md` (plantilla de task file del mismo plan)
- **Referencias hacia dentro (quién consume lo editado):** el YAML no se importa desde ningún lado; `rg -n 'release-verify'` (excluyendo `docs/`, `.opencode/`) = 0. Los outputs `ver` alimentan dos steps del mismo job (`:91`, `:101`).
- **Referencias salientes (qué depende el archivo de tocar):** `scripts/verify-release.ps1` (job `verify`, línea 46 — **otro carril, no se toca**), `gh` CLI, `curl`, `cargo install`. El gate de tag del job `verify` **no** usa el patrón editado: `TARGET_TAG` viaja por `env:` hasta el script (`:39`, `:45`), que valida por su cuenta (`:43` cita su propio `FAIL invalid tag ... (expected vX.Y.Z)`).
- **Búsqueda global del patrón:** `rg -n 'v\[0-9\]|expected vX\.Y\.Z|case "\$TAG"' .github/workflows/` → 2 hits **en `HEAD`**, ambos en `release-verify.yml` (`:43` comentario, `:69` el defecto). Tras el fix el único hit nuevo es el comentario explicativo (`:73-78` nombra el glob viejo, que quedó en `:74`); ninguna copia del glob queda viva en otro workflow.
- **Tags pre-release legítimos hoy:** `rg -n 'refs/tags|tags:' .github/workflows/` → 27 hits, todos `startsWith(github.ref, 'refs/tags/v')` o `refs/tags/<pkg>-v`; ninguno crea ni espera un sufijo `-rc`/`-beta`. `release-plz` es el único tagger (Regla 7) y taggea estable.
- **Veredicto impacto:** **bajo**. Un fichero, una condición, un job. El riesgo real es el inverso al reportado: el gate **dejaba pasar** lo que debía rechazar; apretarlo solo puede volver rojo un dispatch manual con pre-release, que es exactamente el comportamiento pedido.

## Hipótesis (confirmada)

`release-verify.yml:69` (**en `HEAD`**) usa `case "$TAG" in v[0-9]*.[0-9]*.[0-9]*)`. En glob de shell el `*` final no está anclado, así que absorbe cualquier sufijo: `-rc.1`, `-beta.2`, `+meta`. El `.` es literal (no comodín), y `[0-9]*` es "un dígito y luego cualquier cosa", de modo que el patrón tampoco es numérico estricto. **Refutada la variante "la validación ocurre después de descargar assets":** el gate está en el primer step del job `tarball-build` (`:58-86` post-fix), antes de `probe` (`:88`) y del build (`:98`); el job `verify` no usa este patrón.

Matriz medida con ambos matchers (review P2-01, reproducida por el autor): además de las 3 pre-releases, el glob viejo aceptaba `v1.2.3abc`, `v1.2.3.4`, `v1x.2y.3z` y metacaracteres de shell (`v1.2.3";echo INJECTED;"`), que luego se interpolaban en `${{ steps.ver.outputs.ver }}`. La ERE los rechaza a todos menos `v1.2.3\n` (inofensivo: el `ver` resultante sigue siendo `1.2.3`).

## Contrato

Snippet autocontenido — extrae el `run:` real del step y lo ejecuta con los 5 tags:

```powershell
# verde = 5/5 (las 3 pre-releases REJECTED, los 2 estables ACCEPTED)
node "$env:TEMP\opencode\find262-run.mjs"                                        # working tree
node "$env:TEMP\opencode\find262-run.mjs" "$env:TEMP\opencode\find262-head.yml"  # HEAD = rojo
```

El harness (`%TEMP%\opencode\find262-run.mjs`) parsea `name: Resolve version` → `run: |`, dedenta el bloque y corre `TARGET_TAG=<tag> GITHUB_OUTPUT=/tmp/… bash <bloque>`; **no** copia shell a mano, así que golpea el fichero real. Vive fuera del repo (no re-ejecutable desde CI); por eso el contrato de aceptación queda además como lista de casos: `v0.9.0-rc.1`, `v1.0.0-beta.2`, `v0.10.0-rc.1+meta` → rechazados; `v0.10.0`, `v1.2.3` → aceptados.

Además `actionlint .github/workflows/release-verify.yml` sin hallazgos (valida YAML y expresiones; **no** shell: en esta máquina actionlint no corre shellcheck — el harness bash cubre el shell).

## Spec

No aplica feature-add: no hay símbolo público, endpoint ni contrato de API nuevos. Decisión tomada por evidencia:

| # | Decisión | Opciones | Resuelto |
|---|----------|----------|----------|
| 1 | Mecanismo de validación | (a) seguir con `case` glob + variantes de rechazo `*-*`/`*+*`; (b) regex anclada `^v[0-9]+\.[0-9]+\.[0-9]+$`; (c) `IFS=. read` + chequeo por campo | ✅ (b): el glob no puede expresar "uno o más dígitos y nada más" sin enumerar dígitos, y (a) seguiría aceptando `v1.2.3abc` y `v1.2.3.4`. El step corre en `ubuntu-latest` con `shell: bash` explícito (añadido en este cambio) → `[[ =~ ]]` es builtin disponible por contrato, no por default. (c) es más código para el mismo resultado. |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el step sigue escribiendo `tag` y `ver` en `$GITHUB_OUTPUT` con el mismo nombre y formato (`VER="${TAG#v}"`); el tag sigue llegando por `env:` y nunca se interpola en el script; el fallo sigue siendo `exit 1` con un mensaje que nombra el tag recibido.
- **Comandos de verificación:** harness del §Contrato (5/5) · `actionlint .github/workflows/release-verify.yml` (0) · `bash -n` sobre el bloque extraído.
- **Deuda pendiente:** `scripts/verify-release.ps1` (job `verify`) valida el tag con su **propio** criterio, fuera de este carril — ver §Deuda.

## Deuda técnica (Regla 6 — MUST)

**Saldo neto:** negativo (se elimina un gate que no gateaba). Sin deuda nueva.

- **Preexistente, no tocada:** `scripts/verify-release.ps1` (job `verify`) valida el tag con su propio criterio y corre en otro carril de esta misma wave; endurecerlo es un cambio propio.
- **Observación, no regresión:** `v01.02.03` (ceros a la izquierda) sigue aceptándose; el glob viejo también lo aceptaba. Semver lo prohíbe y crates.io lo degradaría a `NO-VERIFICADO` por warning. Regex estricta si se quiere: `(0|[1-9][0-9]*)`.
- **Preexistente, no tocada:** `steps.ver.outputs.tag` se escribe y nadie lo consume.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de arriba verde + actionlint limpio |
| **Commit** | Atómico, `ci: FIND-262 — …`, solo `.github/workflows/release-verify.yml` + este task file |
| **Release** | N/A (gate de verificación post-release, no cambia packaging) |

## Herramientas necesarias
- `bash` (WSL, para probar el glob/regex con el mismo matcher que el runner)
- `actionlint` (`C:\Users\Eros\AppData\Local\Microsoft\WinGet\Packages\rhysd.actionlint_...`)
- `rg`

**Skills cargadas (SDP):** `ci-cd-and-automation` (pinned CI/release) · `git-workflow-and-versioning` (pinned CI/release) · `test-driven-development` (base; Prove-It) · `doubt-driven-development` (base) · `documentation-skill` (obligatoria: crea `.md` bajo `docs/`) · `campaign-executor` + `progreso` (base, auto-cargadas). Descartadas del output de SDP por no aportar a un fix de una condición: `incremental-implementation` (un step), `context-engineering` (sesión ya acotada), `frontend-ui-engineering`, `api-and-interface-design` (no hay API), `source-driven-development` (globs de shell no tienen doc externa que citar).

## Steps

### Step 1: Reproducir el defecto con el mismo matcher del runner
- **Archivos:** ninguno (harness efímero en `%TEMP%\opencode\find262-contract.sh`)
- **Acción:** correr los 5 tags contra `case ... v[0-9]*.[0-9]*.[0-9]*` y registrar el resultado.
- **Verify:** 3 pre-releases dan `MATCH` → `RESULT: FAIL` (exit 1). RED confirmado.
- **Estado:** ✅ COMPLETED

### Step 2: Reemplazar el glob por una regex anclada
- **Archivos:** `.github/workflows/release-verify.yml`
- **Acción:** validar `^v[0-9]+\.[0-9]+\.[0-9]+$` con `[[ =~ ]]`; mensaje de error que nombra el tag y explicita el rechazo de sufijos; comentario con `FIND-262` y el porqué (glob no anclado); `shell: bash` explícito en el step, porque el bloque pasa a depender de sintaxis bash-only y el default (`bash -e {0}`) es solo un default.
- **Verify:** harness → `RESULT: PASS` (5/5) · `actionlint` → 0 hallazgos.
- **Estado:** ✅ COMPLETED

### Step 3: Verify del contrato + cierre
- **Archivos:** `docs/dev/tasks/FIND-262.md`
- **Acción:** re-medir (H-02), review P2-01 con agente distinto, registrar veredicto y aplicar sus cambios requeridos.
- **Verify (medido, no auto-reporte):**
  - harness sobre el `run:` extraído → `RESULT: PASS` (5/5); contra `HEAD` → `RESULT: FAIL` (3/5 mal)
  - `actionlint .github/workflows/release-verify.yml` → exit 0
  - `node scripts/docs/check-links.mjs` → exit 0 (0 broken markdown; 1 wikilink presupuestado en `docs/dev/avance/historial/`)
  - `node scripts/docs/check-docs.mjs` → **exit 1**, y la violación gating es **ajena**: `docs/dev/tasks/FIND-245.md` (description 401 > 400). `FIND-262.md` **no** está en la lista de violaciones: aparece solo en `ORPHANS`, que es *reporting only*.
  - `node scripts/docs/gen-index.mjs --check` → exit 1 preexistente (`docs/index.md`, drift de `mkt-18f-prs`), sin mención de `FIND-262`.
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna. Carril exclusivo sobre `.github/workflows/release-verify.yml`; `scripts/verify-release.ps1` corre en otro carril y no se toca.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (sub-agente, contexto fresco; sesión `ses_dbbde0832ffeZlPQ8RJnRz5l3Y`).
- **Enfoque:** ¿regex anclada es causa raíz o parche? ¿`[[ =~ ]]` es válido en el shell real del runner? ¿el rechazo deja en rojo un release que hoy pasa? ¿los claims del task file están respaldados?
- **Cómo se probó:** A/B con el harness sobre el `run:` extraído del YAML (HEAD FAIL 3/5 → working tree PASS 5/5) · matriz de inputs hostiles (`v1.2.3abc`, `v1.2.3.4`, `v1x.2y.3z`, metacaracteres) · `actionlint` exit 0 · `git tag -l` (6 tags, 0 con sufijo) · `release-plz.toml` (`git_tag_name = "v{{ version }}"`) · `rg 'release-verify'` (0 callers) · `check-docs`/`check-links`/`gen-index`.
- **Veredicto:** **CHANGES-REQUIRED** en la primera pasada — el código fue declarado "correcto y aprobable" (causa raíz, no parche; sin regresión de releases legítimos), pero bloqueaban el cierre dos claims del task file: (1) Step 3 afirmaba `check-docs` "en verde" cuando sale 1 por una violación ajena (`FIND-245`), y (2) `✅ COMPLETED` con veredicto `_pendiente de registrar_`.
- **Cambios aplicados:** (1) Step 3 reescrito con la salida medida y la atribución de la violación; (2) este veredicto registrado. Además se aplicó su recomendación *optional*: `shell: bash` explícito (el bloque ya depende de bash-only) — verificado: harness sigue 5/5 y `actionlint` 0 tras añadirlo.
- **No aplicado (justificado):** semver estricto anti-ceros (`(0|[1-9][0-9]*)`) — `v01.02.03` ya pasaba con el glob viejo, no es regresión de este cambio, y crates.io lo degradaría a `NO-VERIFICADO` por warning; se anota en §Deuda.
- **Segunda pasada — veredicto: ✅ APPROVE** (sin required pendientes), re-verificando de forma independiente: harness 5/5, `actionlint` 0, `check-docs` exit 1 solo por `FIND-245`, `check-links` 0, `gen-index` preexistente sin FIND-262, diff = 1 hunk. Confirmó además que `shell: bash` no cambia semántica (`pipefail` inerte: no hay pipelines en el bloque; `--noprofile --norc` irrelevante) y que ahora el harness reproduce el comando exacto del runner. Sus nits de refs desfasadas (+4 líneas por el `shell: bash`), el `24 → 27 hits` y el fence del snippet se corrigieron en esta misma pasada.
- **Riesgos residuales declarados por el revisor:** (a) si algún día se publica una versión pre-release, release-plz la taguea y este gate la rechaza en duro — es política declarada; (b) `actionlint` local no ejecuta shellcheck, así que "actionlint 0" no cubre el shell (el harness sí); (c) el working tree tiene cambios de otros carriles, así que "commit atómico" lo certifica el orquestador, no este carril.

## Notas
- El plan llama "regex" al patrón; en realidad era un **glob** de `case`. Documentado en §Hipótesis para que la próxima lectura no repita el diagnóstico.
- `shell: bash` explícito en el step (`:66`): el default de Linux ya es bash, pero el bloque ahora depende de sintaxis bash-only. Un `defaults.run.shell: sh` futuro o un job containerizado rompería el gate en runtime, en silencio.
- El job `verify` (`:35-46`) sigue con la validación de `scripts/verify-release.ps1`; endurecerlo es otro carril (§Deuda).
- `docs/dev/Backlog.md` y la fila del plan los actualiza el orquestador (`progreso`); este carril tenía prohibido tocarlos.
- `campaign_update_task_state` **no pudo persistir** el estado: la tabla de `docs/dev/plans/2026-12-04-correcciones-lote.md` (§CI, release & packaging) tiene columnas `ID | Sev | Hallazgo | Esfuerzo | Primera acción`, sin columna `Estado`, así que el server responde `taskFound: true, updated: false — no state token`. El estado canónico de esta tarea vive en este fichero. Añadir la columna es trabajo del orquestador (este carril no edita `docs/dev/plans/**`).
- Refs de línea: las que describen el **defecto** son de `HEAD` (87 L); las que describen el **estado actual** son del fichero con el fix (102 L).
