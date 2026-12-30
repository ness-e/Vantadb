---
title: "FIND-193: budgetStatus/campaign_verify_cmd desambiguan con planFile explícito"
kind: task
status: completed
description: "Los helpers de budget (consume/refund/status/reset) y campaign_verify_cmd dejan de re-resolver el plan: hilan el planPath ya resuelto, verify_cmd acepta planFile opcional y la ambigüedad multi-plan viaja como budgetUnavailable; findPlanFile sigue loud sin planFile (MEM-51)."
tags: [harness, task-system, mcp, budget]
---

# FIND-193: `budgetStatus`/`campaign_verify_cmd` no desambiguan con `planFile` si hay 2+ planes activos

## Metadata
- **Plan file:** docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md (Task 1)
- **Fuente:** fila `FIND-193` del Backlog (lote 2026-12-16)
- **Esfuerzo:** 🟡 1d appetite · estimado 🟡 1h
- **Prioridad:** 🟡 P2
- **Tipo:** Mixto (Node ESM: MCP server del harness `.opencode/` + tests)
- **Turns estimados:** 15-30 (🟡 Medio)
- **Medición:** `rg -n "function budgetStatus" .opencode/task-system/mcp/campaign-server.mjs` → `380:function budgetStatus(taskId, worktree) {`; `rg -n "findPlanFile\(" .opencode/task-system/mcp/campaign-server.mjs` → 11 líneas (definición `:69` + 10 call sites); `rg -n "planFile: z\.string" .opencode/task-system/mcp/campaign-server.mjs` → 11 tools con `planFile` (`campaign_verify_cmd` no está)
- **Medición funcional (repro):** worktree temporal con 2 planes `status: active` tocados ahora → `budgetStatus("T1", wt)` / `consumeBudget("T1", wt)` lanzan `Ambiguous active plan: 2 planes activos…` aunque el caller ya conozca el plan.
- **Creado:** 2026-12-16T10:53
- **last-synced:** 2026-12-16T10:53
- **Estado (task status):** ⏳ IN PROGRESS
  - Campo del task file. NO es el **estado de ejecución C0** de la recitation (`PLAN`/`ACT`/`VERIFY`/…).
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 1 step (Step 7: re-review P2-01 + commit)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `campaign_verify_cmd`, `campaign_get_next_task`, `campaign_budget_status`, `campaign_budget_reset` (handlers MCP en `campaign-server.mjs`); tests `hardening.test.mjs:128`, `plan-store.test.mjs`, `state-persistence.test.mjs:96`; consumidores del verify-log (`eval_summary`, `dora.mjs` lee `exitCode: -1` como "no ejecutado"); orquestadores que llaman `campaign_verify_cmd` sin `planFile` (`pipeline-full.md` §Cierre) |
| Callees | `findPlanFile`/`resolvePlan` (:69-107), `withPlanLock` (:966), `readBudget`/`writeBudget` (:312-327), `parsers.mjs` (`extractPlanStatus`, `isSelectablePlan`), `tracer.mjs` (`traceEmit`), `state-tools.mjs` (`validateReviewAccept`) |
| Implicaciones | Sin tools MCP nuevas (inventario 36 intacto → `check-harness-contract` anti-drift no cambia). `campaign_verify_cmd` gana un parámetro opcional (backward compatible). Con 2+ planes activos y `planFile` explícito, budget/verify operan sobre ESE plan y no cruzan budgets. Sin `planFile` el error `Ambiguous active plan` sigue (loud, ahora como payload `budgetUnavailable` accionable en vez de excepción MCP). Los RMW siguen bajo `withPlanLock` |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `.opencode/task-system/mcp/campaign-server.mjs` (2559 L, leído completo por tramos)
  - `.opencode/task-system/mcp/parsers.mjs` (377 L)
  - `.opencode/task-system/mcp/plan-store.test.mjs` (207 L)
  - `.opencode/task-system/mcp/hardening.test.mjs` (260 L)
  - `.opencode/task-system/mcp/state-persistence.test.mjs` (521 L)
  - `.opencode/task-system/RULES.md`, `.opencode/references/{definition-of-done,task-system,agent-skills-selection}.md`, `clean-code-clean-architecture.md` Apéndice V
  - `docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md` (§Task 1)
- **Archivos referenciados hacia dentro (imports/dependencias):** `parsers.mjs`, `tracer.mjs` (`../traces/tracer.mjs`), `model-traits.mjs`, `state-tools.mjs`, `sdp-v3.mjs`, `../C0-unified.mjs` (import dinámico con fallback null); tests importan exports de `campaign-server.mjs`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "campaign-server" .opencode dev-tools docs` → `dev-tools/check-harness-contract.mjs` (anti-drift de inventario de tools + hooks), `.opencode/.githooks/pre-commit` (Gate H), `.opencode/references/mcp-tools.md` (inventario de tools), `parity-check.mjs`, prompts que invocan `campaign_verify_cmd`.
- **Veredicto impacto:** medio — la firma de helpers exportados se amplía con un parámetro opcional (compat) y el handler de `campaign_verify_cmd` cambia su ruta de error (excepción → payload JSON) solo en el caso que hoy revienta. Nada del formato de plan file, budget JSON ni recitation cambia.

## Contrato

"`budgetStatus`/`consumeBudget`/`refundBudget`/`budgetReset` dejan de re-resolver el plan y respetan un `planPath` explícito; `campaign_verify_cmd` acepta `planFile` opcional y hila el mismo planPath en budget, refund, fail-bump, verify-log, traceId y autoTransition. Con 2 planes activos y `planFile` explícito todas esas tools funcionan; sin `planFile` el error `Ambiguous active plan` sigue loud. Verificación: `node --test` sobre los test files del cambio pasa (plan-store, hardening, state-persistence) sin fallos nuevos en el suite completo (2 pre-existentes en parsers.test.mjs por el oráculo `status: superseded`) y `node dev-tools/check-harness-contract.mjs --root .` pasa."

## Spec (SDD)

> Phase 1b: la solución amplía la firma pública de helpers exportados y del schema de una tool MCP (señal "firma pública nueva") → se llena la spec aunque la tarea sea un fix. Gate D ya resuelto por el plan (`Gate Result: ✅ DO`, contrato explícito) → no se re-abre ronda de `question`.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Firma de los helpers de budget | A) 3er parámetro opcional `resolvedPlan` (compat total con tests/callers) / B) `planPath` obligatorio (rompe `hardening.test.mjs:128`, `state-persistence.test.mjs:96`) | A | ✅ decidido-por-evidencia (ref: `hardening.test.mjs:128` `consumeBudget("T1", wt)`, `state-persistence.test.mjs:96` `budgetStatus("1", worktree)`) |
| 2 | Resolución del plan en `campaign_verify_cmd` | A) resolver UNA vez al entrar y pasar `planPath` a todos los consumidores / B) dejar que `consumeBudget` re-resuelva (bug actual) | A | ✅ decidido-por-evidencia (ref: `campaign-server.mjs:1437` → `:347`; plan Notas) |
| 3 | Sin `planFile` y 2+ planes activos | A) mantener el error loud `Ambiguous active plan` / B) degradar a "sin budget" silencioso | A | ✅ decidido-por-evidencia (MEM-51, ref: `campaign-server.mjs:72-80`; `test hardening.test.mjs:118`) |
| 4 | Cómo viaja la ambigüedad al caller de verify | A) payload `{ error, executed:false, budgetUnavailable:true }` (patrón `:1441-1443`) / B) excepción MCP sin catch (`-1` mudo) | A | ✅ decidido-por-evidencia (ref: `campaign-server.mjs:1441-1443`; plan Notas) |
| 5 | Validación de `planFile` inexistente | A) `resolvePlan` queda igual (pre-existente en 13 tools) y la validación vive en `resolveVerifyPlan`/verify / B) cambiar `resolvePlan` global (10 call sites sin catch) | A | ✅ decidido-por-evidencia (ref: `campaign-server.mjs:94-107`; review P2-01 ronda 2 #1) — techo anotado en Deuda |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `findPlanFile(worktree)` sigue lanzando `Ambiguous active plan` con 2+ planes seleccionables tocados en <24h (MEM-51) — el fix NO relaja el error, solo deja de descartar el planPath explícito.
  - Todo RMW de budget sigue bajo `withPlanLock(planPath)` (mismo lock que `updateTaskStateCore`).
  - `campaign_verify_cmd` sigue validando el comando (`validateShellCommand`) antes de ejecutar y sigue devolviendo `passed`, `exitCode`, `spawnError`, `spawnSignal`, `spawnMessage`, `refunded`.
  - Los tests existentes con firma de 2 args siguen pasando.
  - Inventario de tools MCP: 36, sin altas.
- **Comandos de verificación:** `node --test .opencode/task-system/mcp/` (5 archivos de test) · `node dev-tools/check-harness-contract.mjs --root .`
- **Deuda pendiente:** `resolvePlan` acepta un `planFile` inexistente cayendo a `findPlanFile` (pre-existente, 13 tools) y `budgetPath` (:286) sigue sin uso. No se tocan (fuera de scope); verify sí valida su planFile.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-193: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | siguiente tarea del plan file (la decide el orquestador) |

`contract`:

    contract:
      verificacion: node --test .opencode/task-system/mcp/plan-store.test.mjs .opencode/task-system/mcp/hardening.test.mjs .opencode/task-system/mcp/state-persistence.test.mjs → 86/86 pass; node dev-tools/check-harness-contract.mjs --root . → harness contract holds (16 checks)
      evidencia:
        - claim: budgetStatus/consumeBudget/refundBudget/budgetReset ignoran el planPath del caller
          evidencia: .opencode/task-system/mcp/campaign-server.mjs:347,368,381,397
          confianza: alta
        - claim: campaign_verify_cmd no acepta planFile y llama consumeBudget sin catch
          evidencia: .opencode/task-system/mcp/campaign-server.mjs:1423-1437
          confianza: alta
      artefactos:
        - docs/dev/tasks/FIND-193.md
      invariantes: findPlanFile sigue loud sin planFile; budget RMW bajo withPlanLock; verify conserva su contrato de salida
      deuda: resolvePlan cae a findPlanFile si el planFile no existe (pre-existente, 13 tools; verify lo valida localmente)
      queda_pendiente: nada

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva.
- Se elimina la re-resolución del plan en 4 helpers de budget (el caller resuelto manda) y en el handler de verify (una sola resolución viaja a budget/refund/fail-bump/verify-log/traceId/autoTransition).
- `resolveVerifyPlan` valida su `planFile` (inexistente/no-fichero) sin cambiar `resolvePlan` global (13 tools): el fallback pre-existente queda declarado, no agravado.
- Deuda pre-existente NO tocada (declarada): fallback silencioso de `resolvePlan`; `budgetPath` (:286) sin uso; `refundBudget`/`budgetReset`/`resolveVerifyPlan` exportados por conveniencia de test (review #9).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable del task file + `node --test` de los test files del cambio (plan-store, hardening, state-persistence) + `node dev-tools/check-harness-contract.mjs --root .` |
| **Commit** | Commit atómico en `.opencode` (repo configOpencode), conventional commit, solo las rutas de esta tarea |
| **Release** | N/A — cambio de harness local, sin release Rust/Python/npm |

## Herramientas necesarias
- Terminal Node (`node --test`, `check-harness-contract`) — el MCP de Rust no aplica
- `codegraph_codegraph_explore` (blast radius) / lectura directa del harness

**Skills cargadas (SDP):** `campaign-executor` (base del pipeline), `progreso` (base), `doubt-driven-development` (pinned policy: harness `.opencode/`), `incremental-implementation` (lifecycle BUILD: slices delgados), `test-driven-development` (lifecycle BUILD: RED→GREEN del fix), `context-engineering` (lifecycle BUILD: empaquetar contexto del slice), `source-driven-development` (lifecycle BUILD: validar APIs de node:test/zod/PyO3 no aplica), `frontend-ui-engineering` (lifecycle BUILD: devuelta por SDP; no aplica UI en este slice)

## Investigation Notes
- `budgetStatus` (`:380-381`), `consumeBudget` (`:346-347`), `refundBudget` (`:366-368`) y `budgetReset` (`:396-397`) re-resuelven con `findPlanFile(worktree)` y descartan el `planPath` ya resuelto por el caller.
- `campaign_get_next_task` resuelve `planPath` en `:560` pero llama `budgetStatus(nextTask.id, worktree)` en `:638`.
- `campaign_budget_status` resuelve en `:666` y llama `budgetStatus(taskId, worktree)` en `:668`; `campaign_budget_reset` resuelve en `:723` y llama `budgetReset(taskId, worktree)` en `:725`.
- `campaign_verify_cmd` (`:1423-1431`) no declara `planFile`; `consumeBudget(taskId, PROJECT_ROOT)` en `:1437` puede lanzar sin catch; `refundBudget` en `:1480`, `findPlanFile` en `:1491`, `:1503`, `:1551` re-resuelven por su cuenta.
- `campaign_update_task_state` funciona porque pasa `planPath` directo a `updateTaskStateCore` (`:1349` → `:1366`).
- `findPlanFile` (`:69-83`): selectable = `status: active` o sin frontmatter; si 2+ selectables fueron tocados en <24h → throw. El throw es intencional (MEM-51).
- `withPlanLock` (`:966`) = lock file exclusivo por plan; los 4 helpers ya lo usan una vez resuelto el plan.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — el plan file fija el approach (`resolvePlan` + `withPlanLock`) |
| Pendientes de ejecución (downhill) | 1 step (re-review + commit) |
| % completado | 90% |

## Fase 1 — Evidencia de Debugging (GATE — tipo Bug)

- **Repro:**
  1. Worktree temporal con `docs/dev/plans/a.md` y `b.md`, ambos `status: active` y mtime ahora.
  2. `budgetStatus("T1", wt)` → `Error: Ambiguous active plan: 2 planes activos modificados en las últimas 24h — …`
  3. `consumeBudget("T1", wt)` → mismo throw.
  4. En el workspace real: `campaign_verify_cmd` (sin `planFile`) llama `consumeBudget` → mismo throw, reportado como `exit -1` mudo.
- **Hipótesis:** la causa raíz es que los helpers de budget re-resuelven el plan con `findPlanFile` en vez de usar el `planPath` que el caller ya resolvió con `resolvePlan`; `campaign_verify_cmd` ni siquiera expone `planFile` para que el caller lo pase. El throw de `findPlanFile` es correcto; el defecto es descartar el plan explícito.
- **1 variable controlada:** el `planPath` explícito pasado al helper (mismo worktree, mismos 2 planes, mismo taskId). Antes: se ignora. Después: manda.
- **Test RED:** `plan-store.test.mjs` §8 `FIND-193: …` — con 2 planes activos, `budgetStatus("T1", wt, planA)` y `consumeBudget("T1", wt, planA)` fallan con `/Ambiguous active plan/` antes del fix; pasan después. `hardening.test.mjs` wiring: el schema de `campaign_verify_cmd` no contiene `planFile` y el handler llama `consumeBudget(taskId, PROJECT_ROOT)` (sin planPath) antes del fix.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — evaluado: no se agregan dependencias, no hay auth/sesiones/crypto, no hay input de usuario externo. `planFile` es un argumento del caller MCP local (stdio) y la superficie de path ya existe en 11 tools (`resolvePlan` sin guard de traversal, pre-existente); este cambio agrega la misma superficie a una tool más sin ampliar quién puede llamarla. Sin hallazgos nuevos → no aplica `security-and-hardening`. La falta de guard de traversal en `resolvePlan` queda declarada como deuda pre-existente (no se toca por scope).
- [ ] **PERFORMANCE** — evaluado: no toca hot paths (llamadas MCP aisladas, no loops de search/ingesta/serialización). El cambio elimina scans redundantes de `docs/dev/plans/` por llamada. Sin benchmark requerido.

## Steps

### Step 1: RED comportamiento — tests de budget helpers con planPath explícito
- **Archivos:** `.opencode/task-system/mcp/plan-store.test.mjs`, `.opencode/task-system/mcp/campaign-server.mjs` (solo agregar `refundBudget, budgetReset` al export final para poder testearlos)
- **Acción:** nueva sección §8 en plan-store.test.mjs con fixture de 2 planes `active` recientes: (a) sin planPath, `budgetStatus`/`consumeBudget` siguen lanzando `/Ambiguous active plan/`; (b) con planPath explícito, `budgetStatus` lee el budget de ESE plan (`exists:false`), `consumeBudget` incrementa solo `a.budget.json` (b no se crea), `refundBudget` devuelve el contador, `budgetReset` borra la entrada. Importar `consumeBudget, refundBudget, budgetReset, budgetStatus`.
- **Verify:** `node --test .opencode/task-system/mcp/plan-store.test.mjs` → FAIL con `/Ambiguous active plan/` en los tests (b) (RED por la razón correcta; los (a) pasan porque fijan el invariante).
- **Estado:** ✅ DONE (RED medido: 17 pass / 3 fail, las 3 con `Ambiguous active plan`)

### Step 2: GREEN helpers — el planPath explícito manda en budgetStatus/consumeBudget/refundBudget/budgetReset
- **Archivos:** `.opencode/task-system/mcp/campaign-server.mjs` (`:346`, `:366`, `:380`, `:396`)
- **Acción:** agregar 3er parámetro opcional `resolvedPlan = null` a los 4 helpers y usar `const planPath = resolvedPlan ?? findPlanFile(worktree)`. Sin cambios en el cuerpo (mismo lock, mismos writes). Exportar `refundBudget, budgetReset` (si no se hizo en Step 1).
- **Verify:** `node --test .opencode/task-system/mcp/plan-store.test.mjs` → PASS; `node --test .opencode/task-system/mcp/hardening.test.mjs .opencode/task-system/mcp/state-persistence.test.mjs` → PASS (compat de firmas).
- **Estado:** ✅ DONE (plan-store + hardening + state-persistence: 83/83)

### Step 3: RED wiring — campaign_verify_task_cmd/planFile y call sites hilan el mismo planPath
- **Archivos:** `.opencode/task-system/mcp/hardening.test.mjs`
- **Acción:** tests de wiring (mismo patrón que `verify-wiring`): el bloque schema de `campaign_verify_cmd` declara `planFile`; el slice del handler (desde `"campaign_verify_cmd"` al próximo `server.tool(`) NO contiene `findPlanFile(PROJECT_ROOT)`, SÍ contiene `consumeBudget(taskId, PROJECT_ROOT, planPath)`, `refundBudget(taskId, PROJECT_ROOT, planPath)`, `bumpBudget(planPath, taskId, "fail")`, `plan: planPath` y `updateTaskStateCore(planPath, taskId, "in-progress"`; además `budgetStatus(nextTask.id, worktree, planPath)`, `budgetStatus(taskId, worktree, planPath)` y `budgetReset(taskId, worktree, planPath)` en el resto del server.
- **Verify:** `node --test .opencode/task-system/mcp/hardening.test.mjs` → FAIL (los asserts de planFile/planPath no existen aún).
- **Estado:** ✅ DONE (RED: 4 not ok / 23 ok)

### Step 4: GREEN wiring — verify_cmd acepta planFile y resuelve una sola vez
- **Archivos:** `.opencode/task-system/mcp/campaign-server.mjs` (`:555-560`, `:638`, `:664-669`, `:721-726`, `:1423-1443`, `:1480`, `:1491`, `:1503`, `:1551`)
- **Acción:** `campaign_verify_cmd` declara `planFile` opcional; al entrar resuelve `planPath` una vez (`resolvePlan`) capturando el error; si `taskId` y hay error de ambigüedad → payload `{ error: e.message, executed:false, budgetUnavailable:true }`; si `taskId` y no hay plan → mismo payload con `planSelectorReason`; pasa `planPath` a `consumeBudget`/`refundBudget`/`bumpBudget` y lo usa en verify-log y autoTransition. Pasar `planPath` a `budgetStatus` en `:638` y `:668`, y a `budgetReset` en `:725`.
- **Verify:** `node --test .opencode/task-system/mcp/` → PASS (todos).
- **Estado:** ✅ DONE (121 tests: 119 pass, 2 pre-existentes ajenos en parsers.test.mjs por `status: superseded` del plan oráculo 2026-11-26; los 3 test files del cambio: 87/87). Review P2-01 ronda 1: **changes-required** (7 findings, 1 requerido) → Step 6.

### Step 6: Fixes del review P2-01 (ronda 1)
- **Archivos:** `.opencode/task-system/mcp/campaign-server.mjs`, `.opencode/task-system/mcp/plan-store.test.mjs`, `.opencode/task-system/mcp/hardening.test.mjs`
- **Acción:** #1 REQUERIDO: `traceIdForTask(taskId, planPath)` lee el plan explícito y no el cache por taskId (IDs repetidos entre planes); usado en verify-log y en `updateTaskStateCore`, con test de comportamiento cross-plan. #2: extraer `resolveVerifyPlan(planFile, taskId, worktree)` puro y testearlo por comportamiento (aceptación real, no solo regex) + slice del handler anclado al registro `server.tool(`. #3/#6: `resolveVerifyPlan` rechaza un `planFile` inexistente o que no es fichero (sin cambiar `resolvePlan` global). #4: contrato y DoD acotados al suite del cambio. #5/#8: descripción de `planFile` dice que debe ser el plan del claim y qué decide; `budgetUnavailable` sale del helper. #7: regex del mapeo anclada a la rama.
- **Verify:** `node --test .opencode/task-system/mcp/plan-store.test.mjs .opencode/task-system/mcp/hardening.test.mjs .opencode/task-system/mcp/state-persistence.test.mjs` → 87/87; `node dev-tools/check-harness-contract.mjs --root .` → 16 checks.
- **Estado:** ✅ DONE

### Step 7: Re-review P2-01 y commit
- **Archivos:** `.opencode/task-system/mcp/{campaign-server,plan-store.test,hardening.test}.mjs`, `docs/dev/tasks/FIND-193.md`
- **Acción:** re-review del delta por `vanta-review` (misma sesión de review), commit en `.opencode` con su git/hooks, recitation y cierre.
- **Verify:** veredicto registrado en §Review + `git -C .opencode log --oneline -1` muestra el commit.
- **Estado:** ✅ DONE (commit `f683567` en `.opencode`; hook harness contract 16 checks OK)

### Step 5: Verify full, review P2-01 y commit
- **Archivos:** `.opencode/task-system/mcp/{campaign-server,plan-store.test,hardening.test}.mjs`, `docs/dev/tasks/FIND-193.md`
- **Acción:** `node --test .opencode/task-system/mcp/`; `node dev-tools/check-harness-contract.mjs --root .` (Gate H); `/cleanCA` del scope (auto-auditoría Apéndice V); review P2-01 por `vanta-review`; commit en `.opencode` con su git/hooks; recitation y cierre.
- **Verify:** ambos comandos ✅ + veredicto del reviewer registrado en §Review.
- **Estado:** ⬜ PENDING

## Dependencias
- Ninguna (wave 0). No hay otros carriles en esta zona.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (agente distinto al implementador; ronda 1: sesión `ses_d809afa70ffef45YB7K81i37vD`, modelo fallback declarado por límite del pin)
- **Premisa (H-07):** ✅ confirmada por el revisor (ronda 1) — re-ejecutó `git -C .opencode show HEAD:...` + fixture de 2 planes: sin planPath `THROW Ambiguous active plan`, con planPath `{"exists":false}` / `toolCalls:1`. Nota del revisor: hoy el workspace real tiene 1 plan active; el escenario multi-plan es de fixture.
- **Enfoque:** correcto (`??` en vez de re-resolver, throw de MEM-51 intacto); observó que `traceIdForTask` seguía re-resolviendo dentro del handler (finding #1, requerido) → corregido en Step 6.
- **Cómo se probó:** `node --test` (3 test files 83/83 → 87/87 tras Step 6) + `node --test .opencode/task-system/mcp/` (115→119 pass, 2 pre-existentes) + `node dev-tools/check-harness-contract.mjs --root .` (16 checks) re-ejecutados por el revisor.
- **Rondas:**
  - Ronda 1: ❌ **cambios requeridos** (findings #1 requerido; #2-#10 opcionales/nits) → atendidos #1,#2,#3,#4,#5,#6,#7,#8 en Step 6; #9 (export solo-test) y #10 (filtrar rutas del commit) se declaran.
  - Ronda 2: ❌ **cambios requeridos** — #1 ronda 1 CERRADO con evidencia; nuevos: #1 requerido (guard global de `resolvePlan` contradice la Spec y llega sin catch a 10 tools) y #2 requerido (test del traceId pinea el call site, no el comportamiento). Corregidos en la misma ronda: guard movido a `resolveVerifyPlan`, test cross-plan por comportamiento, DoD acotado, `budgetUnavailable` desde el helper; el slice del handler ya estaba anclado al registro.
  - Ronda 3: ✅ **approve** — los 2 requeridos de ronda 2 cerrados con medición (resolvePlan byte-idéntico a HEAD; test cross-plan medido en ROJO revirtiendo solo la línea del cache). Follow-ups low declarados: (a) sin taskId un planFile inválido descarta el error (verify-log pierde `plan`), (b) no hay test que fije el fallback de `resolvePlan` global.
- **Checklist anti-hábitos tóxicos** (contrato de comportamiento):
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (2 fallos pre-existentes declarados con evidencia).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Verificar cobertura SDP (v3): `SKILLS_CARGADAS` cubre el dominio (harness → doubt-driven pinned ✅).
- **Veredicto:** ✅ approve (ronda 3)

## Notas
- El throw de `findPlanFile` es intencional (MEM-51): el fix NO lo relaja; el caller que conoce el plan simplemente deja de perderlo. El workaround `campaign_update_task_state` funcionaba justamente porque pasa `planPath` directo.
- `NOTICED BUT NOT TOUCHING:` `budgetPath` (:286) sin uso · `resolvePlan` sin validación de existencia del planFile explícito (fallback silencioso; verify lo valida localmente) · `traceIdByTask` sigue claveado solo por taskId cuando no hay planPath (cache best-effort de `campaign_emit_event`).
- Al no poder tocar otros ficheros del repo padre, el registro en `docs/dev/avance/` y la retirada de la fila del Backlog quedan a cargo del orquestador (skill `progreso` no ejecutable en este carril por el límite de zona).
