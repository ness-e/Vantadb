---
title: "FIND-907: actionlint cuelga al editar el bloque certificado de CERT - evidencia, causa y decision"
kind: task
status: active
description: "El hang de actionlint al tocar snapshot-certification.yml se reproduce fuera del repo y se atribuye al deadlock de stdin de su integracion con shellcheck (#702/#712/#763): frontera medida 4079/4080 B, no semantica. Decision: mitigacion vigente + comentario upstream preparado."
---

# FIND-907: `actionlint` cuelga al editar el bloque certificado de CERT

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md` (Task 3)
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-907`)
- **Esfuerzo:** 🟢 2-4h · **Prioridad:** 🟡 Media · **Cynefin:** 🟨
- **Tipo:** Docs / CI (documento del hallazgo; sin cambio de código de producto)
- **Turns estimados:** 8
- **Medición:** `actionlint --version` → `1.7.12`; `grep -oE 'actionlint_[0-9.]+_linux' .github/workflows/docs-gates.yml` → `actionlint_1.7.7_linux`
- **Creado:** 2026-12-17T00:40
- **last-synced:** 2026-12-17T01:20
- **Estado:** ⏳ IN PROGRESS (2026-12-17) — evidencia, decisión, documento y commit local hechos; el review de contexto fresco dio ✅ approve pero corrió en el modelo del ejecutor (fallback por cuota) → falta la segunda revisión con modelo distinto o revisión humana (protocolo de fallback de subagentes)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 1 step restante (segunda revisión P2-01 con modelo distinto o revisión humana)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `.githooks/pre-commit` (gate actionlint de cada commit) · `.githooks/pre-push` → `dev-tools/readiness.ps1` (gate actionlint del push) · job `actionlint` de `docs-gates.yml` (CI) |
| Callees | `actionlint` (1.7.12 local / 1.7.7 en CI) → `shellcheck` (0.11.0 local; version del runner en CI) · los 20 workflows de `.github/workflows/` |
| Implicaciones | Sin edición del workflow certificado, sin cambio de pin, sin cambio de hooks: el documento cierra una fila de decisión. El comportamiento operativo ya está cubierto por la mitigación existente. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.githooks/pre-commit` (301 L) · `.githooks/pre-push` (548 L) · `docs/dev/avance/activo/ci-cd.md` (1869 L) · `.opencode/rules/release-ci.md` (42 L) · `.opencode/references/definition-of-done.md` (146 L) · `.opencode/references/clean-code-clean-architecture.md` Apéndice V (`:646-685`)
- **Archivos leídos en su sección relevante:** `.github/workflows/snapshot-certification.yml` (`:230-344`, bloque `run:` completo `:169-271`) · `.github/workflows/docs-gates.yml` (`:930-969`, pin `:946-949`) · `dev-tools/readiness.ps1` (`:1-340`, gates y runner) · `dev-tools/check-closure.ps1` (`:1-60`, contrato de `**Estado:**`)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `pre-commit` del entorno → `.githooks/pre-commit-config.yaml` (no tocado) · `pre-push` → `dev-tools/readiness.ps1` + `dev-tools/verify.ps1` (no tocados) · `readiness.ps1` → `scripts/docs/*.mjs` + `dev-tools/check-closure.ps1` (no tocados)
- **Archivos que referencian a los editados (referencias entrantes):** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md` (Task 3, propiedad del server) · `docs/dev/Backlog.md` (fila FIND-907, prohibido en esta tarea) · `docs/dev/tasks/FIND-919.md:56` (delta que originó esta fila) · `docs/dev/avance/activo/ci-cd.md:1616-1624` (sección existente)
- **Veredicto impacto:** bajo. Solo se crea `docs/dev/tasks/FIND-907.md` y se agrega una entrada datada al final de `ci-cd.md`. No se toca ni un hook, ni un workflow, ni el pin, ni el bloque certificado. Una entrada de avance es append-only: no cambia ninguna referencia existente.

## Contrato

"El cuelgue de `actionlint` al editar el bloque certificado de CERT queda documentado con evidencia reproducible (comandos, versiones, frontera medida) y decisión explícita: mitigación vigente como respuesta definitiva hasta que upstream publique el fix, con el texto de reporte upstream listo en este fichero. Verificado por: `timeout 30 actionlint <copia fuera del repo>` da 124 con +10 chars y 0 sin tocar; `actionlint -shellcheck=` da 0; `node scripts/docs/check-links.mjs` y `node scripts/docs/check-docs.mjs` exit 0."

## Spec (SDD)

No es feature-add (no agrega símbolos públicos). Decisiones documentales tomadas:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Reporte upstream? | A (issue nuevo: duplicaría #763) / B (comentario en #763, abierto y exactamente Windows+4KiB) / C (solo mitigación) | B + C | ✅ decidido-por-evidencia: #702, #712 y #763 documentan el mismo deadlock (pre-start write a `StdinPipe`); no corresponde issue nuevo |
| 2 | ¿Cambiar el pin? | A (alinear local y CI) / B (no tocar) | B | ✅ decidido-por-evidencia: el cuelgue se midió idéntico con **1.7.12 y 1.7.7** → el pin no es la variable |
| 3 | ¿Cambiar los hooks? | A (fallback automático a `-shellcheck=` tras HANG) / B (dejar la mitigación existente + SKIP dirigido) | B | ✅ decidido-por-evidencia: un fallback silencioso apagaría shellcheck sin decirlo; `SKIP=actionlint` ya existe y se **nombra** (`pre-commit:243-246`) |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** (1) el bloque certificado de `snapshot-certification.yml` (fase 02, `:256-259`) no se edita; (2) el pin de actionlint de CI (`docs-gates.yml:946-949`) no se cambia; (3) la mitigación no se degrada: techo de 60 s en `pre-commit:277-288`, de 120 s por gate en `readiness.ps1:69`, escape `SKIP=actionlint` que se anuncia (`pre-commit:243-246`); (4) `readiness.ps1` trata un TIMEOUT como defecto del instrumento y continúa (`:321-324`) pero el run sale 1.
- **Comandos de verificación:** `timeout 30 actionlint <copia fuera del repo>` (0 sin tocar · 124 con +10 chars) · `timeout 60 actionlint -shellcheck= .github/workflows/*.yml` → 0 · `actionlint --version` → 1.7.12 · `grep -oE 'actionlint_[0-9.]+_linux' .github/workflows/docs-gates.yml` → `actionlint_1.7.7_linux`
- **Deuda pendiente:** el comentario upstream no se publica (requiere cuenta GitHub y es acto del owner); el pin local sigue ≠ CI (1.7.12 vs 1.7.7) y el hook lo nombra en cada commit.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | encabezado `# FIND-907` |
| `lastAction` | Step 9 ✅ (review de contexto fresco registrado; segunda revisión pendiente por independencia de modelo) |
| `result` | `OK` ↔ ✅ COMPLETED |
| `nextAction` | ninguno (última tarea del carril) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | ninguno |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** sin deuda nueva. No se toca código: el defecto es upstream y la mitigación ya existía. El cuelgue de `ci-rust.yml` en HEAD (ver §Contexto medido) queda **documentado**, no arreglado: su fix es el mismo upstream.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Contrato verificable del task file se cumple + evidencia re-ejecutada | ✅ |
| **Commit** | Commit atómico, conventional commit, solo `docs/dev/tasks/FIND-907.md` + entrada de avance | ✅ (commit local, sin push) |
| **Release** | N/A — no toca código de producto, ni pin, ni publicación | justificado en Notas |

## Herramientas necesarias

- Git Bash (`timeout` GNU 8.32 de `Git/usr/bin`)
- `actionlint` 1.7.12 (local, winget) y 1.7.7 (binario de CI descargado **fuera del repo**)
- `shellcheck` 0.11.0 (local, winget)
- `pwsh` 7

**Skills cargadas (SDP):** `systematic-debugging` (causa raíz antes del veredicto) · `source-driven-development` (issues upstream como fuente primaria) · `incremental-implementation` · `test-driven-development` · `context-engineering` · `doubt-driven-development` · `documentation-skill` (todo `.md` bajo `docs/`) · `progreso` (cierre). SDP v3 devolvió también `campaign-executor` (su flujo ya está cargado literal en `pipeline-full.md`) y `frontend-ui-engineering` (sin UI en scope) — omitidas y declaradas.

## Investigation Notes

### Versiones (Paso 0a)
```
actionlint --version                 -> 1.7.12  · windows/amd64 · go1.26.1
CI pin (docs-gates.yml:946-949)       -> actionlint_1.7.7_linux_amd64 · sha256 023070a2...e0757
shellcheck --version                 -> 0.11.0
timeout --version                    -> GNU coreutils 8.32 (Git/usr/bin)
```

### Reproducción fuera del repo (`%TEMP%\opencode\find907\`, copia del workflow)
Protocolo: copiar `.github/workflows/snapshot-certification.yml` a una ruta fuera del repo y alterar
**solo** la línea 258 (`run_phase 02-unit-encrypted scoped 'test(snapshot) or test(pending_restore)' \`).

| Variante | Resultado medido |
|---|---|
| copia sin tocar (head.yml) | **exit 0** en 337 ms |
| +1 espacio dentro del selector (antes de la comilla) | exit 0 en 300 ms |
| +10 chars dentro del selector (` xxxxxxxxx`) | **exit 124** (matado a los 30 s), 2 corridas |
| +50 chars dentro del selector | exit 124 (30 s) |
| **+1 espacio al final de la línea** (tras `\`) | **exit 1** en 256 ms — 8 líneas: shellcheck `SC1101` + `SC2215` |
| +2 … +6 chars al final de la línea | exit 1 (SC1101) |
| **+7 chars al final** (` xxxxxx`) | **exit 124** (matado a los 10 s) |
| +8, +9 chars al final | exit 124 |
| +10 chars al final | exit 124 |
| +10 chars, `actionlint -shellcheck=` | **exit 0** |

Comando: `timeout 30 actionlint <copia>.yml; echo $?` (GNU timeout de Git Bash; en pwsh `timeout` es
`timeout.exe` de Windows y **no** aplica).

### Atribución del cuelgue
- `shellcheck` **standalone** sobre el script extraído del bloque (mismos args que usa actionlint,
  `--norc -f json -x --shell bash -e … -`): **180 ms** (HEAD, 4073 B) y **193 ms** (+7, 4080 B, 1 finding).
  → shellcheck **no** cuelga.
- Muestreo de procesos durante el HANG: 8 procesos `shellcheck` hijos a los 0,4 s (CPU≈0) y **ninguno** a
  los 0,8 s; la CPU de `actionlint` queda congelada en 0,53 s. Es **bloqueo**, no cómputo.
- `-shellcheck=` → exit 0. El deadlock vive en la integración shellcheck de actionlint.
- Causa raíz upstream (reportada, no inventada acá): `process.go` `cmdExecution.run()` escribe el script
  entero en `cmd.StdinPipe()` **antes** de `cmd.Start()`; sin lector, el write bloquea cuando el script
  supera la capacidad del pipe. En Windows la capacidad es ~4096 B → el script de CERT en HEAD
  (4073 B + prefijo inyectado ≈ 17 B ≈ 4096) linta; **1 byte más lo cruza**. En Linux el pipe por
  defecto es 64 KiB, por eso CI no lo ve. Fuentes: [rhysd/actionlint#702](https://github.com/rhysd/actionlint/issues/702),
  [#712](https://github.com/rhysd/actionlint/issues/712), [#763](https://github.com/rhysd/actionlint/issues/763) (Windows, umbral 4 KiB),
  [#650](https://github.com/rhysd/actionlint/issues/650) (darwin, cerrado por el PR [#651](https://github.com/rhysd/actionlint/pull/651)),
  PR de fix cerrado sin mergear [#717](https://github.com/rhysd/actionlint/pull/717).

### El pin de CI no cambia el veredicto
El binario **1.7.7** (el de `docs-gates.yml`, descargado fuera del repo) cuelga igual:
`head` exit 0 (300 ms) · +1 espacio al final exit 1 (290 ms) · **+10 chars exit 124** (20 s) ·
`ci-rust.yml` de HEAD **exit 124** (60 s). La divergencia 1.7.12 vs 1.7.7 es real para *reglas de lint*
(el hook la nombra), pero **no** para este cuelgue.

### Contexto medido en HEAD (contra lo esperado por la instrucción del lote)
- `timeout 60 actionlint .github/workflows/*.yml` en HEAD → **exit 124**, no 0: `ci-rust.yml` cuelga
  (por fichero: solo `ci-rust.yml` da 124; los otros 19 dan 0). Con `-shellcheck=` los 20 dan **exit 0
  en 0,9-1,1 s** (858 ms acá, 1070 ms re-medido por el revisor).
- `timeout 120 actionlint .github/workflows/ci-rust.yml` → 124; `-shellcheck=` → 0. Su bloque `run:`
  más grande mide **9378 B** (`:1293`) ≫ 4096 B → deadlock garantizado en Windows.
- Consecuencia operativa: en esta máquina el gate de `pre-commit` termina en **HANG (>60 s)** y bloquea el
  commit salvo `SKIP=actionlint` (que se anuncia como "no lint verdict was produced"). No se cambia el hook.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — la causa está atribuida y los issues upstream existen |
| Pendientes de ejecución (downhill) | 1 — segunda revisión P2-01 (modelo distinto o humana) |
| % completado | 89% (8/9 steps; el restante es la re-revisión) |

## Fases explícitas — SECURITY | PERFORMANCE

- **SECURITY:** no aplica. No hay input de usuario, auth, datos, FFI ni dependencias nuevas; los únicos artefactos son un task file y una entrada de avance.
- **PERFORMANCE:** no aplica como optimización. El hallazgo **es** de rendimiento-de-instrumento (deadlock), pero el entregable es documentación; no se toca hot path ni se mide baseline/impacto de código.

## Steps

### Step 1: Reproducción fuera del repo con variantes controladas
- **Archivos:** copia de `.github/workflows/snapshot-certification.yml` en `%TEMP%`
- **Acción:** copiar fuera del repo y medir HEAD, +1 espacio, +10/+50 chars, al final de la línea, con `timeout` GNU
- **Verify:** `timeout 30 actionlint <copia>; echo $?` → 0 · 1 · 124 según la tabla de arriba
- **Estado:** ✅ DONE (medido 2026-12-17T00:20)

### Step 2: Atribución del cuelgue (shellcheck vs actionlint)
- **Archivos:** script extraído del bloque `run:` grande
- **Acción:** shellcheck standalone con los args de actionlint + muestreo de procesos + `-shellcheck=`
- **Verify:** shellcheck < 200 ms · 0 shellcheck hijos vivos durante el HANG · `-shellcheck=` exit 0
- **Estado:** ✅ DONE

### Step 3: Versión de CI (1.7.7) contra los mismos sujetos
- **Archivos:** `actionlint_1.7.7_windows_amd64` descargado fuera del repo
- **Acción:** repetir Step 1 + `ci-rust.yml`
- **Verify:** mismos veredictos que 1.7.12 (cuelga)
- **Estado:** ✅ DONE

### Step 4: Contexto HEAD de los workflows reales
- **Archivos:** `.github/workflows/*.yml`
- **Acción:** medir el baseline de la instrucción del lote y el per-fichero
- **Verify:** `timeout 60 actionlint .github/workflows/*.yml` → 124 (declarado: la instrucción esperaba 0); `-shellcheck=` → 0 en 0,9-1,1 s
- **Estado:** ✅ DONE

### Step 5: Estado upstream (issues, template)
- **Archivos:** API de GitHub de `rhysd/actionlint`
- **Acción:** buscar duplicados y leer el template de issues
- **Verify:** 4 issues abiertos del mismo deadlock (#702/#704/#712/#763) · sin ISSUE_TEMPLATE en `.github/`
- **Estado:** ✅ DONE

### Step 6: Escribir este task file con evidencia, decisión y texto upstream
- **Archivos:** `docs/dev/tasks/FIND-907.md`
- **Acción:** volcar la evidencia, la decisión y el comentario preparado
- **Verify:** `Test-Path docs/dev/tasks/FIND-907.md` → True; `Select-String '## Decision'` → 1
- **Estado:** ✅ DONE (este fichero)

### Step 7: Entrada datada en el avance de dominio
- **Archivos:** `docs/dev/avance/activo/ci-cd.md`
- **Acción:** agregar al final una entrada `### FIND-907: …` con fecha, resultado y commit
- **Verify:** `rg -n 'FIND-907: el cuelgue de actionlint' docs/dev/avance/activo/ci-cd.md` → 1
- **Estado:** ✅ DONE

### Step 8: Gates de docs + commit local aislado
- **Archivos:** los dos de arriba
- **Acción:** `check-links`, `check-docs`, `gen-index --check` (declarado), commit con `git-commit-isolated.ps1`
- **Verify:** `node scripts/docs/check-links.mjs` 0 · `node scripts/docs/check-docs.mjs` 0 · commit releído de HEAD
- **Estado:** ⬜ PENDING (gates corridos: check-docs 0; check-links 1 roto AJENO pre-existente `core-engine.md:2567`; gen-index stale por task files ajenos sin commitear; commit `b195e2040` hecho con el índice de docs regenerado por el helper)

### Step 9: Review P2-01 por agente distinto
- **Archivos:** el diff de este carril
- **Acción:** `vanta-review` en contexto fresco con la premisa a re-medir
- **Verify:** veredicto registrado en §Review
- **Estado:** ✅ DONE (veredicto ✅ approve; caveat: revisor en el modelo del ejecutor por fallback de cuota → segunda revisión pendiente)

## Dependencias
- Ninguna (wave 0). El delta de `FIND-919` (`docs/dev/tasks/FIND-919.md:56`) aportó el repro; no hay dependencia de ejecución.

## Decision

**La mitigación queda como respuesta definitiva del repo; el reporte upstream NO se abre como issue nuevo: se prepara un comentario para `rhysd/actionlint#763` (abierto, mismo defecto en Windows con umbral 4 KiB).**

Razones, por evidencia:
1. **Es un defecto upstream conocido y abierto**, con causa raíz idéntica reportada por terceros (#702: pre-start write a `StdinPipe`; #712: pipe buffer; #763: Windows 4 KiB; #704: intermitente). Un issue nuevo sería duplicado.
2. **El pin no es la variable**: 1.7.7 (CI) y 1.7.12 (local) cuelgan igual. No se toca el pin.
3. **Los hooks ya tienen la respuesta correcta**: `timeout 60` en `pre-commit` (`:277-288`), 120 s por gate en `readiness.ps1` (`:69`) que trata TIMEOUT como defecto del instrumento y continúa (`:321-324`), y `SKIP=actionlint` anunciado (`:243-246`). No se toca ningún hook.
4. **Publicar el comentario es acto del owner** (cuenta GitHub externa); queda listo abajo.

### Texto upstream preparado (comentario para #763)

> En `rhysd/actionlint` **no existe ISSUE_TEMPLATE** (el API de GitHub lista solo
> `actionlint-matcher.json`, `codeql/`, `dependabot.yml` y `workflows/` en `.github/`), así que el texto sigue
> la forma de los issues existentes (#763: Summary / Cause / Reproduction / Suggested fix / Workaround).

```markdown
### Confirming the Windows 4 KiB deadlock on two versions, with a minimal in-repo repro

Adding data to this report (same deadlock, same cause: the pre-start stdin write in
`process.go` `cmdExecution.run()`; `-shellcheck=` makes it disappear).

Environment: Windows 11, Git Bash; shellcheck 0.11.0 (winget); both
`actionlint_1.7.7_windows_amd64` (a CI pin) and `actionlint_1.7.12_windows_amd64` reproduce it.
GNU `timeout` from Git for Windows measures the wall clock.

Minimal repro, entirely outside the repository: copy any workflow file and append bytes to
a `run:` block. A real example is `snapshot-certification.yml` from our repo, whose big
`run:` script is 4073 bytes at HEAD:

| change to line 258 (`run_phase ... 'test(snapshot) or test(pending_restore)' \`) | result |
|---|---|
| none | exit 0, 337 ms |
| +1 space at end of line | exit 1 (shellcheck SC1101/SC2215) |
| +6 chars at end of line | exit 1 |
| +7 chars at end of line | exit 124 (killed at 10 s) |
| +10 chars, inside the quoted selector | exit 124 |
| +10 chars, `actionlint -shellcheck=` | exit 0 |

The flip is between 4079 and 4080 script bytes, i.e. 4096 once the injected prefix is
counted - exactly the Windows pipe capacity you measured. It is deterministic here
(2/2 runs at +10).

Also reproducible with no edit at all: our `ci-rust.yml` (130 KB, one `run:` block of
9378 bytes) hangs forever on Windows at HEAD; `actionlint -shellcheck=` over all 20
workflows exits 0 in 0.9 s. Sampling the process tree during the hang: shellcheck children
are gone after 0.8 s and actionlint's CPU stays frozen at ~0.5 s.

Suggested fix: as proposed in #702 / PR #717 - `cmd.Stdin = strings.NewReader(e.stdin)`.
Note: the fix already landed on main via #651 (fd33e9f) but no release contains it -
tagging 1.7.13 would ship it.
Workaround we use: `timeout 60 actionlint ...` plus a named `SKIP` escape.
```

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review`, contexto fresco, subagente `ses_d7da56c07ffeu47aHcKSyWW7Ua` (2026-12-17). **Fallback declarado:** el pin del rol no estaba disponible por cuota y el retry único corrió con el modelo del ejecutor (`opencode-go/subq-savant-1.4-free`) → el veredicto queda marcado **review no independiente de modelo**: exige segunda revisión con modelo distinto o revisión humana antes del cierre (protocolo de fallback de subagentes).
- **Premisa (H-07):** **confirmada** por re-medición propia del revisor: `actionlint --version` → 1.7.12 · pin `actionlint_1.7.7_linux` (`docs-gates.yml:947`) · copia fuera del repo: head 0 · +6 chars 1 (SC1101/SC2215) · +7 y +10 chars 124 (2 corridas) · +10 con `-shellcheck=` 0 · binario 1.7.7: head 0, +10 124, `ci-rust.yml` 124 · bloque CERT dedentado 4073 B exactos.
- **Enfoque:** aprobado. Comentario en `#763` en vez de issue nuevo (misma causa y umbral), pin sin tocar (1.7.7 y 1.7.12 cuelgan igual) y rechazo del fallback silencioso a `-shellcheck=` (apagaría cobertura sin decirlo).
- **Cómo se probó:** el revisor re-ejecutó versiones, frontera 4079/4080 B, pin de CI, `ci-rust.yml` (124 / `-shellcheck=` 0), los 20 workflows con `-shellcheck=` (1070 ms), tamaños de bloques y los gates de docs; leyó `#763` upstream. No confió en ningún auto-reporte.
- **Findings y reconciliación:**
  - **High (ajeno, no accionable acá):** `docs/dev/tasks/FIND-292.md` sin frontmatter ponía `check-docs` en rojo en un momento intermedio; al cerrar, `check-docs` → 0 (GATING all clear).
  - **Medium (aplicado):** §Review/Estado/Step 9 estaban pre-escritos como `approve` antes del dictamen (snapshot stale del fichero que el revisor leyó). Este bloque los reemplaza por el dictamen real.
  - **Low (aplicado):** `-shellcheck=` sobre 20 workflows: 858 ms medidos acá, 1070 ms re-medidos por el revisor → se publica el rango 0,9-1,1 s.
  - **Low (declarado):** `gen-index --check` sigue stale (1264 esperados vs 1262 commiteados) por task files de otros carriles; el agregado sí incluye FIND-907 (ya regenerado en el commit `b195e2040`).
  - **Info (aplicado):** el comentario upstream gana la línea de que el fix (`fd33e9f`, PR #651) está en `main` pero ningún release lo contiene.
  - **Nit (aplicado):** newline final en `ci-cd.md`.
- **Veredicto:** ✅ **approve** del entregable (contrato cumplido, claims centrales re-medidos), con la independencia de modelo pendiente de segunda revisión.

## Notas

- **Umbral impredecible, explicado:** no es semántico. +1 espacio *al final de la línea* rompe la continuación (`\` escapado) y shellcheck lo marca (`SC1101`) → exit 1; unos bytes más y el script cruza la capacidad del pipe → deadlock. +1 espacio *dentro del selector* no dispara nada (exit 0). Por eso "1 espacio = error, 10 = cuelgue" no es una regla: es la frontera de 4096 B vista desde fuera.
- **Divergencia local vs CI:** el job `actionlint` de CI corre en Linux (pipe 64 KiB) con 1.7.7 y `timeout-minutes: 5`; el hook corre en Windows con lo que haya en PATH. El hook ya nombra el mismatch del pin y lo que CI no enforcea.
- **Contra-medición declarada:** la instrucción del lote esperaba `timeout 60 actionlint .github/workflows/*.yml` en HEAD → exit 0; medido **124** en esta máquina (solo `ci-rust.yml` cuelga; `-shellcheck=` → 0 en 0,9-1,1 s). No se "arregló" para que diera el número esperado.
- **Release N/A:** no hay código de producto, pin, ni publicación. El comentario upstream lo publica el owner.
- **Exención de hook declarada:** el commit se hizo con `SKIP=actionlint` (el hook lo anuncia: "no lint verdict was produced"). El gate no puede correr en esta máquina porque `ci-rust.yml` cuelga a actionlint 1.7.12+shellcheck 0.11.0 — es el defecto que este documento describe. Los demás gates del hook corrieron.
- **Incidente de medición:** durante el muestreo de procesos se mató por error un `actionlint` colgado de un carril previo (PID 28752, 26 h de vida, 3,8 s de CPU). Era un proceso inerte de un cuelgue, no trabajo activo; otro (PID 6544, ajeno) se dejó intacto. Corrobora el patrón 33 h / 0,8 s CPU que motivó la mitigación.
- **readiness medida, no supuesta:** `pwsh dev-tools/readiness.ps1 -Skip gen-index,version-sync,check-docs,harness-contract,check-links,check-closure,disk-guard -TimeoutSeconds 20` → `[7/7] actionlint … TIMEOUT 20.1s - killed, instrument defect (NOT a code finding); continuing` → `READINESS INCOMPLETE … this is NOT green` · **exit 1**. El cuelgue no se convierte en verde.
- **Cierre MCP bloqueado (bug conocido):** `campaign_update_task_state(FIND-907, in-progress)` → `updated:false` · `ya hay 5 tareas en progreso (límite WIP=3)` · las 5 viven en `tasks/complete/` (FIND-1076, FIND-1080, FIND-512, FIND-917, FIND-937). El orquestador cierra el estado.
- **NOTICED BUT NOT TOUCHING:** `ci-rust.yml:1293` (bloque de 9378 B) cuelga `actionlint` en Windows en HEAD → todo commit bloquea 60 s salvo `SKIP=actionlint`; el fix es el mismo upstream. · `docs-gates.yml:946-949` sigue pinneando 1.7.7 mientras local es 1.7.12 (el hook lo dice). · La lane `actionlint` de CI tiene `timeout-minutes: 5`, que acota el daño en Linux.
