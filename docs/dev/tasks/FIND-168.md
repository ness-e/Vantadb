---
title: "FIND-168: el false-success de estado no era el que la fila describía, pero existía uno con la forma `pending`"
kind: task
status: completed
description: "La premisa literal (bloque con `Estado` no reconocible + review fresco → updated:true con el estado intacto) ya la cerraba el guard de FIND-775; el agujero vivo es que el fallback del parser (⬜ PENDING) satisface la comparación sin token que escribir. Cerrado exigiendo escritura real o token canónico previo, más un segundo false-success en `campaign_verify_cmd(autoTransition)`."
---

# FIND-168: `updated:true` sin estado escrito

## Metadata

- **Fuente:** `docs/dev/Backlog.md` → `FIND-168` (fila del plan `2026-12-04-correcciones-lote.md`, § otros)
- **Esfuerzo:** 🟢 Baja
- **Prioridad:** 🟢 Baja
- **Tipo:** bug-fix en el servidor de campaña (Node, sin Rust)
- **Creado:** 2026-12-05
- **Estado:** ✅ COMPLETED
- **Medición:** antes: `node --test` en `.opencode/task-system/mcp` → **77/78** (1 rojo pre-existente por conteo congelado del plan vivo) y, sobre los dos escenarios del defecto, `updateTaskStateCore` → **`updated:true`** (`bloque sin campo Estado + pending + recitation` y `fila con celda en prosa + pending`), fichero cambiado sólo por la recitation. Después: **85/85** verdes y ambos escenarios → **`updated:false`** (`taskFound:true`, warning `no state token …`) con el plan **byte-idéntico**. Contraejemplos (write real y re-set idempotente) siguen en `updated:true`.
- **Archivos:** `.opencode/task-system/mcp/campaign-server.mjs`, `.opencode/task-system/mcp/parsers.mjs`, `.opencode/task-system/mcp/state-persistence.test.mjs`, `.opencode/task-system/mcp/parsers.test.mjs`, `.opencode/task-system/mcp/hardening.test.mjs`
- **SDP:** `campaign_detect_task_type` → `unknown` (`.mjs` no es un tipo detectado) · `campaign_discover_skills_v2 phase=BUILD` → base `campaign-executor`+`progreso`, pinned `doubt-driven-development` (harness), lifecycle `incremental-implementation`/`test-driven-development`/`context-engineering`/`source-driven-development`. Cargadas: `test-driven-development`, `systematic-debugging`, `documentation-skill`; `doubt-driven-development` aplicado como fallback degradado del review (ver §Review).

## Búsqueda de código

`codebase-memory-mcp_check_index_coverage` sobre `.opencode/task-system/mcp` → `not_indexed_dir: excluded subtree` (el grafo no indexa `.opencode`, así que no hay navegación estructural posible). Blast radius levantado con lectura completa de los 5 ficheros tocados + `rg` de call sites en `task-system/prompts/**`, `agents/**`, `commands/**`, `skills/*/SKILL.md`, `task-system/config/*.mjs`.

## Impacto mapeado (Regla 0)

- **Leído completo:** `campaign-server.mjs` (§`updateTaskStateCore` 1000-1131, handler 1135-1224, claim WIP 595-639, auto-transition 1340-1380), `parsers.mjs` (355 L), `state-persistence.test.mjs` (246 L antes), `parsers.test.mjs` (286 L antes), `hardening.test.mjs` (204 L antes), `plan-store.test.mjs` (95-204), `review-gate.test.mjs`, fila `FIND-168` de `Backlog.md:177`, `pipeline-full.md` §Cierre (contrato ACCEPT).
- **Referencias hacia dentro de `updateTaskStateCore`:** handler `campaign_update_task_state` (`:1179`), claim de `campaign_get_next_task` (`:613` — **sí** lee `claimResult.updated` y devuelve `claimBlocked`), auto-transition de `campaign_verify_cmd` (`:1346` — **no** lo leía: segundo defecto, corregido).
- **Referencias hacia dentro de `findTaskById`/`extractState`:** `updateTaskStateCore` (`:1047`, `:1074`), `updateState`, `parseTasks`, `parsers.test.mjs`. El campo nuevo `stateToken` es aditivo; ningún consumidor hace `deepStrictEqual` sobre el objeto.
- **Consumidores del payload fuera del server:** `pipeline-full.md:193` y `question-gates.md:98` documentan el patrón de rechazo (`updated:false` + flag + warning accionable) como el aceptado para el ACCEPT de HARD-07. `pipeline-run.md`, `iter-loop-tools.md`, `subagent-recovery.md`, `task.md`, `vanta-lead.md`, `vanta-worker.md` llaman a `campaign_update_task_state` pero `rg` no encuentra **ninguna** transición a `pending` ni **ningún** `autoTransition` en prompts/agents/commands/skills/config: no hay dependencia del éxito optimista que este cambio retire.
- **Veredicto:** 2 ficheros de producción del harness + 3 de test; sin símbolos públicos nuevos exportados (`stateTokenRaw` es local; `stateToken` es un campo interno del objeto de `findTaskById`), sin cambio de esquema MCP, sin tocar nada fuera de `task-system/mcp/`.

## Diagnóstico

### La premisa literal: refutada en `HEAD`

La fila dice: bloque con línea `Estado` no reconocible + `review` fresco → `updated:true` con el estado sin cambiar y la recitation escrita. En `HEAD` eso **no ocurre**: `updateTaskStateCore` prueba la escritura leyendo el estado de vuelta (`stateApplied`, guard de `FIND-775`) y devuelve `updated:false` cuando el token no se pudo escribir. Medido: bloque con `- **Estado:**` sin valor + `completed` + review fresco → `updated:false` + warning, plan byte-idéntico. Ese test queda como regresión (`FIND-168 premisa literal`).

### El agujero que sí queda: `pending` es infalsificable

`normalizeState` (`parsers.mjs`) devuelve `⬜ PENDING` como **fallback** cuando no hay token. Para `newState: "pending"` eso hace `stateApplied` verdadero *sin que exista nada que escribir*, y el early-return `updated === original` —que existía justo para este caso— no dispara porque `updateRecitation` mutó el contenido. Medido en `HEAD` con un probe sobre fixtures:

| Escenario | `newState` | `HEAD` | Fichero |
|---|---|---|---|
| `### Task 1` sin campo `Estado` + recitation | `pending` | `updated:true`, `taskId:"1"` | sólo la recitation; el estado nunca existió |
| fila `\| FIND-1 \| Pendiente \|` + recitation | `pending` | `updated:true` | celda intacta (`Pendiente`) |
| los mismos dos | `completed` | `updated:false` + warning | intacto |

La asimetría era el tell: la misma ubicación rota reportaba éxito para exactamente uno de los cuatro estados. Es la forma `H-07` pura: el resultado decía "escrito" y el estado no se movió.

### Segundo false-success de la misma familia

`campaign_verify_cmd(autoTransition=true)` devolvía `{transitioned:true, newState:"in-progress"}` **sin leer** `transitionResult.updated`: con un plan sin celda de estado, el verify afirmaba una transición que no ocurrió. Sin consumidores hoy, pero es el mismo defecto (resultado de un write no comprobado) en la misma operación.

## Fix

1. `parsers.mjs`: `stateTokenRaw(block)` separa *valor crudo* de `extractState` (mismo comportamiento, un nivel menos de indirección) y `findTaskById` expone `stateToken` — `true` sólo si el bloque tiene token en su línea `Estado`/formato compacto, o la **celda** de estado de la fila lo tiene (la prosa de otras celdas no cuenta).
2. `campaign-server.mjs`: se acepta el write sólo si `stateApplied` **y** (`stateWritten` — el contenido del estado cambió — **o** ya había token canónico). Sin token y sin escritura, el "acierto" era el fallback: `updated:false` + `taskFound:true` + warning accionable, antes de materializar la recitation.
3. `campaign-server.mjs`: `autoTransitionResult` se deriva de `transitionResult.updated`.

## Steps

| # | Step | Estado |
|---|---|---|
| 1 | `findTaskById` expone la presencia de token de estado (bloque + celda de fila) | ✅ |
| 2 | `updateTaskStateCore`: exigir escritura real o token canónico previo | ✅ |
| 3 | `campaign_verify_cmd`: `transitioned` derivado de `updated` | ✅ |
| 4 | Tests RED→GREEN (2 falsos positivos + 3 contraejemplos) + regresión de la premisa literal | ✅ |
| 5 | Gates: `node --test`, harness contract, closure, docs | ✅ |
| 6 | Review P2-01 (degradado en este runner — ver §Review) | ⚠️ degradado |

## Verificación (medida, no auto-reporter)

| Comando | Antes | Después |
|---|---|---|
| `node --test` (cwd `.opencode/task-system/mcp`, 5 suites) | 78 tests · **77 pass / 1 fail** (`FIND-775: el plan activo real… 67 !== 50`) | **85 tests · 85 pass / 0 fail** |
| RED probe: condición original (`if (!stateApplied)`) restaurada, `node --test state-persistence.test.mjs` | — | los 2 tests del defecto **fallan** (`actual:true, expected:false`); los 2 contraejemplos siguen verdes |
| probe fixture `bloque sin campo Estado` + `pending` + recitation | `updated:true` | `updated:false` + `no state token … nothing written` |
| probe fixture `fila con celda en prosa` + `pending` + recitation | `updated:true` | `updated:false`, celda intacta |
| probe fixture valor no canónico (`Completada`) + `completed` | `updated:true` (escribía) | `updated:true` (sigue escribiendo `✅ COMPLETED`) |
| `node dev-tools/check-harness-contract.mjs` (raíz del padre) | — | `harness contract holds (12 checks)` |
| `pwsh dev-tools/check-closure.ps1 -Diff -Paths docs/dev/tasks/FIND-168.md` | — | `CLOSURE OK (diff-scoped)` |
| `node scripts/docs/check-docs.mjs` | — | `GATING: all clear` (schema 0) |
| `node scripts/docs/check-links.mjs` | — | 0 broken markdown links (1 wikilink histórico, dentro de presupuesto) |
| `git -C .opencode diff --check -- task-system/mcp` | — | exit 0 |
| Lectura del plan vivo (sólo lectura): `findTaskById(plan, "FIND-168")` | — | `{row:true, state:"⬜ PENDING", stateToken:false}`; 71 tareas, 6 con token |

## Contrato

`updateTaskStateCore(plan, task, "pending", recitation)` sobre una ubicación **sin** token de estado (bloque sin campo `Estado`, fila sin columna de estado, o celda de estado en prosa) devuelve **`updated:false` + `taskFound:true` + warning con `state token`** y **no escribe nada** (ni estado ni recitation). En el otro sentido: un write cuya ubicación **sí** tiene token (o cuyo valor no canónico es reescribible) sigue devolviendo `updated:true` con el token canónico en el fichero, y un re-set idempotente sobre un token ya igual al objetivo no se bloquea. `campaign_verify_cmd(autoTransition)` sólo reporta `transitioned:true` si el write ocurrió.

## Invariantes de dominio (handoff - MUST)

- **Invariantes a preservar:** (1) `parseTasks`/`findTaskById` siguen siendo el ÚNICO criterio de existencia y de estado — el guard nuevo no introduce un segundo parser; (2) `updated:false` nunca deja el plan a medias: el rechazo ocurre antes de `updateRecitation` y del temp+rename; (3) el payload del ACCEPT de HARD-07 (`reviewBlocked`, `validateReviewAccept`) queda intacto y corre **antes** que este guard; (4) ningún estado distinto de `pending` cambia de comportamiento (los otros tres ya fallaban por `stateApplied`).
- **Comandos de verificación:** `node --test` desde `.opencode/task-system/mcp` (85/85) + `node dev-tools/check-harness-contract.mjs` desde la raíz del padre.
- **Deuda pendiente:** ver §Deuda.

## Deuda técnica (Regla 6)

Saldo neto negativo (se eliminan dos caminos de resultado falso, no se agrega ninguno). Deuda declarada:

- **Celdas con emoji + prosa (`✅ HECHO`) quedan rechazadas para un write aunque el parser las lea `COMPLETED`:** no hay token canónico que reescribir, así que el guard responde `updated:false`. Es la consecuencia honesta del contrato ("señalá cuando no se escribió"), no un plan vivo: los planes usan tokens canónicos. Si aparece un plan así, el fix es normalizar la celda, no relajar el guard.
- **`autoTransition` sólo tiene wiring lock, no test de comportamiento:** el handler del server no es invocable desde `node --test` (vive en el closure del `server.tool`); el test asserta la derivación sobre el fuente, mismo precedente que el `verify-wiring` de `hardening.test.mjs`. Convertirlo en test real exige extraer el handler a una función exportada (refactor mayor, no de esta fila).
- **El plan activo (`2026-12-04-correcciones-lote.md`) no tiene columna `Estado`** en sus tablas (71 tareas, 6 con token). Consecuencia: `campaign_update_task_state` sigue rechazando los cuatro estados sobre esas filas — ya era así para tres de cuatro antes de este cambio. El registro real de estado de ese plan vive en bloques `### Task N:` de §Completadas. Medido, no arreglado: cambiar el formato del plan está fuera de la zona exclusiva del brief.
- **`parsers.test.mjs` dejó de congelar el conteo del plan vivo:** ver §Verificación. El número exacto (`50`) era un fósil que puso el suite en rojo sin que el parser cambiara; ahora el test exige no bajar del baseline y cero duplicados, que es la propiedad que importa.

## Definition of Done

| Nivel | Gate | Estado |
|---|---|---|
| **Task** | Contrato verificable arriba + RED→GREEN medido + 85/85 | ✅ |
| **Commit** | Conventional commit + índice privado | ⏸️ **no aplica en esta invocación**: el brief prohíbe commitear/`git add` (H-03); el cierre lo hace el orquestador. `.opencode/` es repo git separado (`git -C .opencode status` → 5 ficheros modificados, sin commit) |
| **Release** | `dev-tools/verify.ps1` | N/A — el brief prohíbe `cargo` (hay carriles Rust compilando) y nada de esto participa del gate de Cargo |

## Review P2-01

**Veredicto: APPROVE (revisor de contexto fresco, sesion independiente, 2026-12-05).**
Este bloque **sustituye** el pase degradado del carril original: `vanta-harness` es un rol leaf sin
tool de subagentes, asi que su review fue `doubt-driven-development` degradado, marcado como tal y
escalado. El orquestador forkeo `vanta-review` sobre el diff de los dos repos.

**Enfoque del revisor:** verificacion de la premisa contra `HEAD` ejecutado + falsabilidad por
mutacion + barrido de los caminos legitimos que el diff podia romper.

| Que comprobo | Resultado |
|---|---|
| Premisa | OK - el escenario literal ya lo cerraba `FIND-775` (`git log -S stateApplied` -> `5ed0c02`). El defecto vivo era otro y **mas ancho**: `normalizeState` cae a `PENDING` (`parsers.mjs:18`), `stateApplied` queda satisfecho sin token (`campaign-server.mjs:1075`) y el early-return no dispara porque `updateRecitation` muta el contenido (`:1094-1096`). |
| Test falsable | OK - revertir el guard a la condicion de `HEAD` pone **rojos exactamente los 2 tests del defecto** (`actual:true expected:false`); los contraejemplos siguen verdes. Mutar `stateToken` a un escaneo de fila entera rompe el test de `parsers.test.mjs:124`. |
| Contraejemplo legitimo | OK - `- **Estado:** Completada` + `completed` -> `updated:true` con `COMPLETED`. Ademas: reopen `COMPLETED`->`pending`, `pending`->`failed`, write real sin recitation, y `EN PROGRESO · branch/foo · abc123` conservando metadata. |
| Byte-identidad tras rechazo | OK - `bytesChanged:false` en los 4 escenarios, **incluido un plan sin `Campaign ID`** (rechazo antes de `updateRecitation` y del temp+rename). |
| `autoTransition` | Deuda aceptable: deriva de `transitionResult.updated` (`:1367-1369`), cero consumidores fuera del server. |

**Dos puertas extra que la fila no documentaba** (misma raiz, cerradas por el mismo guard):
`fila sin columna de estado` y `prosa con token sin separador` devolvian `updated:true` en `HEAD`.

**Nits non-blocking:** (1) `hardening.test.mjs:149` aceptaria el texto dentro de un comentario -
sugerido assertar tambien la rama falsa; (2) `parsers.test.mjs:242` paso de conteo exacto a `>= 50`
- sugerido congelar una copia del plan como fixture; (3) el fixture con `Campaign ID` no cubre la
ruta de insercion del ID; (4) la evidencia de `check-docs` de Verificacion ya no reproduce por una
red ajena (`FIND-509.md`); (5) el formato compacto define estado como cualquier `· TOKEN` final
(semantica pre-existente: nombrar el techo); (6) el mensaje de `:1096` quedo semanticamente viejo.

**Gates re-corridos por el revisor:** `node --test` en `task-system/mcp` -> **85/85** ·
`check-harness-contract` -> **12/12** · `check-closure -Diff` -> `CLOSURE OK` · `git diff --check`
-> exit 0.

## Lo que NO se verificó (declarado)

- **El servidor MCP arrancado de verdad** (`campaign_update_task_state` por stdio contra un plan real): la verificación es sobre `updateTaskStateCore` exportado, que es exactamente el cuerpo del handler; el wiring del handler ya lo cubre el gate `js-test-*` del harness contract, pero no se hizo una llamada MCP end-to-end.
- **El plan activo real** sólo se leyó (`findTaskById`/`parseTasks`), no se le escribió: cambiar el formato de sus tablas está fuera de la zona exclusiva del brief.
- **`skill progreso`** no se ejecutó: su Trigger 1 edita `docs/dev/Backlog.md`, que el brief prohíbe explícitamente. Queda como paso del orquestador.
