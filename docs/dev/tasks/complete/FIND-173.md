---
title: "FIND-173: campaign_verify_cmd - el exit -1 enmascara el error real"
kind: task
status: completed
---

# FIND-173: `campaign_verify_cmd` — el exit `-1` determinista enmascara el error real

## Metadata

- **Plan file:** docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md (Task 2, Wave 0)
- **Fuente:** plan file task 2 (fila `FIND-173` del lote 2026-12-15)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Node / harness (repo `.opencode` — configOpencode, git propio)
- **Turns estimados:** 8
- **Medición:** `bun -e "execSync('pwsh -NoProfile -File ./scripts/validate-frontier.ps1',{shell:'pwsh'})"` → `EXIT 1 SIG null`, stdout **422 chars** (UTF-8 intacto: `bun` decodifica bien, `node` manglea `❌`→`?` y da **408 bytes/chars**). La cifra load-bearing es `EXIT 1 SIG null`; el conteo depende del runtime (drift aparente de 14 bytes entre `bun` y `node`, medido por el reviewer). Re-ejecutada 2026-12-15: idéntica — la fila del Backlog afirmaba `-1` mudo.
- **Creado:** 2026-12-15T00:00
- **last-synced:** 2026-12-15T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0

### Premisa re-definida (Paso 0, con evidencia)

La fila original decía «el exit `-1` tapa el error real» como si la **invocación**
estuviera rota. **Refutado**: `campaign-server.mjs:1384` ya usa
`execSync(command, { shell: "pwsh" })` y propaga el exit del script
(re-ejecutado hoy: `pwsh -NoProfile -File ./scripts/validate-frontier.ps1` →
exit **1** con **408** bytes de stdout, idéntico a la invocación directa).

Lo que **sí** está vigente es el **enmascaramiento**:

| Línea | Hecho |
|---|---|
| `:1377` | `exitCode = -1` — sentinel de «no hubo exit code» |
| `:1386` | `exitCode = e.status ?? -1` → `-1` significa **`status == null`** |
| `:1393-1405` | `spawnError = true` **solo** si el fallo ocurrió en <500 ms **y** tras el retry |
| `:1500` | la respuesta emite `spawnError` pero **nunca** `signal` ni `e.message` |

`status == null` tiene dos formas (medidas hoy, `node 26.8.1` / `bun 1.3.14`):

```
spawn fallido : status null · signal null · code ENOENT/EUNKNOWN · msg "spawn pwsh ENOENT"
timeout       : status null · signal SIGTERM · code ETIMEDOUT · msg "spawnSync pwsh ETIMEDOUT"
```

Evidencia de que el enmascaramiento muerde en producción del harness:
`docs/dev/tasks/complete/FIND-1073.md:198` — «`exitCode: -1` sin output en la
primera invocación (fallo transitorio de spawn, **`spawnError:false`**)».

**Contrato re-definido:** un `status == null` se reporta **siempre** con su
causa (`signal` / mensaje) y, cuando es un spawn que nunca arrancó, con
`spawnError: true` — a cualquier latencia, no solo tras un retry rápido.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | agentes vía MCP `campaign_verify_cmd`; `dev-tools/dora.mjs:280,542` consume `verify-log.jsonl` (`exitCode:-1` = «no ejecutado», **sentinel load-bearing: no se toca**) |
| Callees | `node:child_process.execSync` (`:1384`), `refundBudget` (`:366`), `bumpBudget` (`:1414`) |
| Implicaciones | `catchOnce` es local al handler (no exportada): sin callers externos. `spawnError` gatea el bump de `consecutiveFails` (`:1411`) → el auto-stop de SARL depende de que un timeout **sí** cuente como fallo. La respuesta gana 2 campos aditivos (`spawnSignal`, `spawnMessage`); nada los consume hoy |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.opencode/task-system/mcp/campaign-server.mjs` (región 1330-1529 + `:735-764` sandbox + `:1815-1841` validate + `:2455-2480` exports/isMain guard), `.opencode/task-system/mcp/hardening.test.mjs:1-200`
- **Archivos referenciados hacia dentro:** `node:child_process` (`:7`), `parsers.mjs`, `tracer.mjs`, `config/*`; `isMain` guard (`:2471`) permite importar el módulo en tests sin conectar stdio
- **Archivos que referencian a los editados:** `hardening.test.mjs` (importa `detectType`, `consumeBudget`, `findPlanFile`, `escapeRegExp`), `parity-check.mjs` (aserta strings del server), `dev-tools/dora.mjs` (lee el log que escribe el handler)
- **Veredicto impacto:** **bajo-medio** — `catchOnce` y `spawnError` no cruzan el borde del módulo salvo por la respuesta JSON. Riesgo real = (a) romper el auto-stop si `spawnError` se marca en un timeout, (b) romper el retry si el reset no limpia el flag. Ambos cubiertos por steps + tests.
- **Fuera de scope (evidencia, no se toca):** `:751` (sandbox) ya reporta `e.message`; `:1828` (validate) tiene `catch {}` mudo pero devuelve `ps1Ran:false` — otra tool, otra fila.

## Contrato

`node --test .opencode/task-system/mcp/hardening.test.mjs` pasa **y** los tres
casos de `classifyExecError` fijan el mapeo: `status:null,signal:null` →
`{exitCode:-1, spawnError:true, spawnMessage:"spawn pwsh ENOENT"}`;
`status:null,signal:"SIGTERM"` → `{exitCode:-1, spawnError:false, spawnSignal:"SIGTERM", spawnMessage:"spawnSync pwsh ETIMEDOUT"}`;
`status:1` → `{exitCode:1, spawnError:false, spawnMessage:null}`.
Y el handler propaga ambos campos en la respuesta (`spawnSignal`, `spawnMessage`).

## Spec (SDD — decisiones por evidencia)

> Gate P/D: **no dispara**. El plan ya trae `Gate Result: ✅ DO (alcance re-definido)`;
> no se agrega símbolo público de producto ni tool/endpoint nuevo — solo dos campos
> aditivos en una respuesta existente y un helper exportado *para tests* (mismo
> patrón que `escapeRegExp`/`detectType`, `TSYS-06-F1` `:2465-2469`).

| # | Decisión | Opciones (+tradeoff) | Resuelto |
|---|----------|----------------------|----------|
| 1 | ¿Cambiar la invocación a `execFileSync("pwsh", ["-NoProfile","-Command",…])`? | A: sí — determinismo, pero cambia el quoting de **todos** los contratos que pasan pipelines con `|`/`;` (riesgo alto, medido: la invocación actual propaga exit 1 correcto) / B: no — el defecto es el enmascaramiento, no la invocación | ✅ **B** — decidido-por-evidencia: `EXIT 1 SIG null OUT 408` (medición re-ejecutada); `execFileSync` queda documentado como deuda si reaparece un `-1` espurio |
| 2 | ¿`exitCode` pasa de `-1` a `null`? | A: sí, más honesto / B: no — `dev-tools/dora.mjs:542` usa `exitCode:-1` como sentinel «no ejecutado» y lo excluye de los pares DORA | ✅ **B** — decidido-por-evidencia (`dora.mjs:280,542`) |
| 3 | ¿`spawnError` se marca con `status == null` **y señal**? | A: sí, literal — pero un timeout (SIGTERM) pasaría a «no fue un intento real»: se apaga el bump de `consecutiveFails` (`:1411`) y el auto-stop de SARL deja de cortar un comando colgado / B: `spawnError = status == null && !signal` (spawn que nunca arrancó) y la causa del timeout viaja en `spawnSignal`/`spawnMessage` | ✅ **B** — decidido-por-evidencia (`:1411` + forma medida del timeout); el «siempre» del plan se cumple donde importa: **sin umbral de 500 ms ni dependencia del retry** |
| 4 | ¿Qué se propaga del error? | A: `code`+`signal`+`message` (3 campos) / B: `signal`+`message` (el `message` ya contiene `ENOENT`/`ETIMEDOUT`) | ✅ **B** — ponytail: el mensaje de node ya es machine-readable en su primera palabra |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. El retry de spawn (<500 ms, `isSpawnFail`) **sigue vivo** y el refund del budget sigue atado a `isSpawnFail(e2)`.
  2. Un timeout / proceso matado por señal **sí** cuenta como fallo (`consecutiveFails++`): el auto-stop de SARL no se debilita.
  3. `exitCode: -1` conserva su significado para `dora.mjs` («no ejecutado»).
  4. Ningún `catch` mudo nuevo.
- **Comandos de verificación:** `node --test .opencode/task-system/mcp/hardening.test.mjs` · `node --test .opencode/task-system/mcp/` · `node dev-tools/check-harness-contract.mjs --root .`
- **Deuda pendiente:** ninguna. La opción A de la decisión 1 (`execFileSync`) queda como camino de upgrade documentado, no como deuda abierta.

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda — el cambio **elimina** deuda (un `-1` mudo pasa a llevar causa; un `catch` que perdía `signal`/`message` deja de perderlo).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de arriba ✅ (`hardening.test.mjs` **23/23**) · suite del **dir**: 🟡 **104/106** — los 2 fallos son `parsers.test.mjs`/`FIND-775`, **pre-existentes y ajenos** (importa solo `parsers.mjs`, sin modificar; oráculo `2026-11-26-batch-parciales-y-nuevas.md` con `status: superseded` → `parseTasks` devuelve `[]`, `actual 'superseded' vs expected 'active'`) · Gate H: ✅ **15/15 ok, exit 0** (histórico: en la primera pasada daba 6 violaciones `plan-fields` sobre filas `FIND-759`/`FIND-1062` del plan de otro carril; ese plan se commiteó arreglado durante la re-review → ya **no** hay nada que skipear) |
| **Commit** | Commit atómico en el repo `.opencode` (su git + hooks: DOC-04 + harness contract solo sobre lo tocado), conventional `fix:` |
| **Release** | N/A — `.opencode` no se publica; Gate H (`/harness`) sí es obligatorio |

## Herramientas necesarias

- Terminal Node (`node --test`), `bun`/`node` para el smoke de `execSync` vs `execFileSync`
- `node dev-tools/check-harness-contract.mjs --root .` (Gate H / pre-commit del repo `.opencode`)

**Skills cargadas (SDP):** `systematic-debugging` (Iron Law — Fase 1 antes del fix) · `test-driven-development` (Prove-It: RED antes de GREEN) · `source-driven-development` (semántica de `status`/`signal` verificada empíricamente + docs de node) · `doubt-driven-development` (**pinned** por policy «harness (.opencode/)») · `incremental-implementation` + `context-engineering` (ya embebidas en el prompt del worker §3a/§3b) · `campaign-executor` (flujo PLAN→ACT→VERIFY) · **excluida:** `frontend-ui-engineering` (score por bucket genérico «UI/web», sin UI en el scope)

## Investigation Notes

- **Semántica de `execSync` (medida, no supuesta):** `status` es el exit code del **hijo**; `null` = no hubo exit code (spawn que no arrancó **o** proceso terminado por señal). `signal` = la señal que lo mató. `code` = error de node (`ENOENT`, `ETIMEDOUT`). Contrato de referencia: <https://nodejs.org/api/child_process.html#child_processexecsynccommand-options> (`error.code`/`error.signal`/`error.status`).
- **`shell: "pwsh"` cambia el mapa:** un binario inexistente **no** produce spawn failure — pwsh arranca y sale 1 con «no se reconoce…». Por eso el `status:null` alcanzable en este handler es el **timeout** (SIGTERM/ETIMEDOUT) y el flake de spawn de bun/node (FIND-1073).
- **`FIND-1073.md:198`** documenta el caso real: primera invocación `exitCode:-1` + `spawnError:false`, segunda OK → el diagnóstico se perdió.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fase 1 — Evidencia de Debugging (GATE — tipo Bug)

- **Repro:** `node -e` con `execSync("pwsh -NoProfile -Command 'Start-Sleep -Seconds 5'", {shell:"pwsh", timeout:700})` → `status:null signal:"SIGTERM" code:"ETIMEDOUT" msg:"spawnSync pwsh ETIMEDOUT"`. Con el código actual (`:1386`+`:1393`): `isSpawnFail(e)` = `status==null && !signal` = **false** → no hay retry, `spawnError` queda **false**, y la respuesta es `{passed:false, exitCode:-1, spawnError:false, stdout:"", stderr:""}` → **mudo**.
- **Hipótesis:** la causa raíz es que `catchOnce` **descarta** `e.signal` y `e.message` y que `spawnError` se marca en el `catch` del *retry* (no en el mapeo del error). Cualquier `status == null` que no pase por ese camino exacto pierde la causa.
- **1 variable controlada:** el mapeo error→respuesta (`classifyExecError` + su uso en `catchOnce`). No se toca la invocación (`runOnce`), ni el criterio de retry (`isSpawnFail`), ni el refund.
- **Test RED:** 3 casos en `hardening.test.mjs` que importan `classifyExecError` — hoy **no existe** → el import falla (RED). Pasa a GREEN solo con el fix.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: no hay input nuevo de usuario, no cambia auth/datos, no agrega dependencias. Sí toca el borde de ejecución de shell, pero **no** cambia qué se ejecuta (mismo `validateShellCommand` + mismo `execSync`). El único riesgo de la clase «shell» sería cambiar a `execFileSync` con quoting nuevo → decisión 1 = no.
- [x] **PERFORMANCE** — no aplica: el cambio agrega 2 asignaciones en un path de error (no hot path). No se mide bench; el `elapsed` de la respuesta no cambia de forma.

## Steps

### Step 1: RED — test que fija el mapeo `status == null`
- **Archivos:** `.opencode/task-system/mcp/hardening.test.mjs`
- **Acción:** agregar `import { classifyExecError }` y 3 casos: spawn fallido (`status:null,signal:null` → `spawnError:true` + mensaje), timeout (`status:null,signal:"SIGTERM"` → señal propagada, `spawnError:false`), exit real (`status:1` → sin ruido). Correr y verificar que falla por la razón correcta (export inexistente).
- **Verify:** `node --test .opencode/task-system/mcp/hardening.test.mjs` → **RED confirmado**: `SyntaxError: The requested module './campaign-server.mjs' does not provide an export named 'classifyExecError'` (falla por la razón correcta, no por el assert).
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — `classifyExecError` + `catchOnce` + respuesta
- **Archivos:** `.opencode/task-system/mcp/campaign-server.mjs`
- **Acción:** exportar `classifyExecError(e)` (mapeo único error→`{exitCode, spawnError, spawnSignal, spawnMessage}`); `catchOnce` lo usa; el retry exitoso limpia los 4; la respuesta (`:1500`) emite `spawnSignal`/`spawnMessage`; el refund sigue atado a `isSpawnFail(e2)`.
- **Verify:** `node --test .opencode/task-system/mcp/hardening.test.mjs` → **23/23 pass** (5 tests FIND-173 verdes: 3 de comportamiento + 2 wiring-locks añadidos al cerrar R1/R2); `runOnce`/`refundBudget` sin tocar; `isSpawnFail` ahora delega en `classifyExecError` (O1).
- **Estado:** ✅ COMPLETED

### Step 3: VERIFY + cierre
- **Archivos:** `.opencode/task-system/mcp/` (suite), `docs/dev/tasks/FIND-173.md`
- **Acción:** suite del dir + smoke read-only `execSync` vs `execFileSync` sobre `validate-frontier.ps1` (mismo exit 1 / 408 bytes) + `node dev-tools/check-harness-contract.mjs --root .` + `/cleanCA` del scope + review `vanta-review` (P2-01, agente distinto) + commit local en el repo `.opencode`.
- **Verify (evidencia):**
  - `node --test .opencode/task-system/mcp/hardening.test.mjs` → **23/23 pass, 0 fail**
  - `node --test .opencode/task-system/mcp/` → **106 tests, 104 pass, 2 fail** — ambos en `parsers.test.mjs` (`FIND-775`), **pre-existentes y ajenos**: ese file importa solo `parsers.mjs` (no `campaign-server.mjs`, verificado por grep) y su oráculo `docs/dev/plans/2026-11-26-batch-parciales-y-nuevas.md` hoy declara `status: superseded` → `parseTasks` devuelve `[]` correctamente; `parsers.mjs` no figura en el diff.
  - Smoke decisión 1: `execSync(shell:pwsh)` vs `execFileSync("pwsh",[-File,…])` → **PARITY OK** (`EXIT 1 SIG null`, 408 bytes en ambos) → respalda la opción B (no cambiar la invocación).
  - `node dev-tools/check-harness-contract.mjs --root .` → **15/15 `ok`, exit 0**. (Histórico de esta misma tarea: la primera pasada dio `FAIL plan-fields` con 6 violaciones sobre `docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md`, filas `FIND-759`/`FIND-1062` y bloques `### Task N` faltantes — plan de otro carril, ajeno y prohibido de tocar. Ese plan se commiteó arreglado durante la re-review: `git diff` del plan vacío, `### Task 11`/`### Task 16` presentes. Hoy **no hace falta** `SKIP=harness-contract`.)
- **Estado:** ✅ COMPLETED — commit local `f7343d7` en el repo `.opencode` (2 archivos, `+75/-3`; hooks del harness: 14/14 `ok` antes de escribir el commit)

## Dependencias

- Ninguna (wave 0).
- **FIND-167 (wave 1)** toca el mismo fichero (`campaign-server.mjs` + `parsers.mjs`) → **no se implementa acá**; queda para su carril.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (contexto distinto al implementador; SKILLS: `doubt-driven-development`, `code-review-and-quality`)
- **Premisa (H-07):** **CONFIRMADA** — `bun -e "...validate-frontier.ps1..."` → `EXIT 1 SIG null` (422 chars, UTF-8 intacto); misma medición bajo `node` → `EXIT 1 SIG null` (408 bytes). La invocación propaga el exit del script (no `-1`); el `-1` **es** `status == null` (timeout medido: `status null · signal SIGTERM · code ETIMEDOUT`). El 408 vs 422 es runtime-dependiente, no drift de premisa.
- **Enfoque:** `classifyExecError` es el punto correcto (puro, 8 líneas, sin duplicar un helper existente). Decisión 3 verificada contra `:1435`: marcar `spawnError` en un timeout apagaría el bump de `consecutiveFails` y el auto-stop de SARL.
- **Cómo se probó (re-ejecutado por el revisor, 2 rondas):** `node --test .../hardening.test.mjs` → **23/23 pass** · `node --test .../mcp/` → **106 tests, 104 pass, 2 fail** (los 2 de `parsers.test.mjs`/`FIND-775`, pre-existentes: import aislado, `parsers.mjs` sin modificar, `actual 'superseded'`) · `node dev-tools/check-harness-contract.mjs --root .` → **15/15 ok, exit 0** · mutación del string para R1/R2: 1 match cada uno y **fallan** al borrar la línea que protegen · equivalencia de O1 verificada en 5 formas de error (`status:null|null/`SIGTERM`/`1`/`0`/`undefined`).
- **Veredicto ronda 1:** 🔴 REQUEST CHANGES — **código de producción correcto**, hallazgos en tests y en las afirmaciones del DoD:
  - **R1** test de wiring no discriminante (`/spawnSignal, spawnMessage/` matcheaba también el destructuring de `catchOnce`) → **corregido**: regex anclado `/spawnError, refunded,\s*spawnSignal, spawnMessage/` (1 match; **falla** al borrar la emisión).
  - **R2** invariante 3 (reset del retry) sin test aunque el task file lo reclamaba cubierto → **corregido**: test de wiring anclado a `spawnError = false; spawnSignal = null; spawnMessage = null` (1 match; falla al borrarlo).
  - **R3** dos ✅ de DoD no respaldados (dir 105→104/106; Gate H exit 1) → **corregido**: DoD declara los conteos reales; y al re-medir, el Gate H ya estaba **verde** (el plan ajeno se commiteó arreglado) → se borró el `SKIP=harness-contract` porque apagaba un gate que pasa.
- **Opcionales aplicados:** **O1** dedup del predicado — `isSpawnFail = (e) => classifyExecError(e).spawnError` (una sola definición de «spawn que nunca arrancó», evita que retry y `spawnError` deriven en silencio; equivalencia verificada ×5).
- **Opcionales no aplicados:** **O2** la línea 123 del plan sigue diciendo «`spawnError` siempre que `status == null`» — el plan es **WIP de otro carril** y está en la lista de rutas prohibidas del prompt; queda como `NOTICED BUT NOT TOUCHING` con dueño nombrado (el carril del plan, o registrar FIND).
- **Veredicto final:** ✅ **APPROVE** — contrato verde, código correcto, hallazgos cerrados. **Residual declarado (no bloquea):** el wiring-lock de R2 prueba que la línea del reset **existe**, no que esté en la rama de éxito del retry; cubrirlo de verdad exigiría un seam sobre la secuencia de retry (`runWithRetry(runOnce, classify)` inyectable), sobre-ingeniería para un handler de harness. Se descartó extraer `buildVerifyResponse` porque el reset vive en el control flow, no en el builder.

## Notas

- **Alcance deliberadamente angosto:** no se toca `:751` ni `:1828` (otras tools, otra evidencia), ni la invocación. El pre-mortem del plan (fabricar un 0/1; desactivar el retry) queda cubierto por: `exitCode` intacto, `runOnce` intacto, y el test «el retry exitoso limpia el diagnóstico del primer intento» (invariante 3).
- **`ponytail:`** se propaga `message` en vez de un `code` propio: la primera palabra del mensaje de node ya es `ENOENT`/`ETIMEDOUT`. Si algún consumidor necesita el código machine-readable, se agrega `spawnCode` — hoy sería un campo sin lector.
- **`NOTICED BUT NOT TOUCHING:`** `docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md:123` contradice la decisión 3 (dice «siempre que `status == null`»). Es WIP de otro carril → no se edita acá.
