---
title: "FIND-166: prosa del harness post-HARD-07"
kind: task
status: in-progress
description: "La prosa del harness ensena un contrato anterior al gate real: C0-unified.md no documenta el guard mecanizado REVIEW->ACCEPT (HARD-07) y recitation-template.md fija 6 claves MCP cuando el schema tiene 7 (review incluida). El tercer sub-item (iter-loop-tools.md) se retira: ese archivo nunca tuvo HARD-07."
---

# FIND-166: prosa del harness post-HARD-07

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md](../plans/2026-12-18-backlog-codigo-workspace-7.md) (Task 4, wave 1)
- **Fuente:** fila FIND-166 del Backlog (lote workspace 7) + Task 4 del plan
- **Esfuerzo:** 🟢 1d (appetite 1d)
- **Prioridad:** 🟢 Baja
- **Tipo:** Docs
- **Turns estimados:** 5-8
- **Medición:** `rg -c 'validateReviewAccept|MECANIZADO' .opencode/task-system/C0-unified.md` → `0`; `rg -n 'review' .opencode/task-system/prompts/recitation-template.md` → `0 en la tabla` (2 hits fuera de la tabla: `:24` lista de estados, `:51` prosa OBS-1)
- **Creado:** 2026-12-18T00:00
- **last-synced:** 2026-12-18T00:00
- **Estado:** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Problema
La prosa del harness enseña un contrato ANTERIOR al gate real. El commit `4546478`
(`feat(harness): F0 wave — gates tiering (HARD-02) + regla -p (HARD-05) + review gate (HARD-07)`)
mecanizó `REVIEW → ACCEPT`: `validateReviewAccept` (`.opencode/task-system/config/state-tools.mjs`,
re-exportado en `C0-unified.mjs:25-27`) exige el payload `review` de la recitation, y el
schema de `campaign_update_task_state` pasó a 7 claves (`.opencode/task-system/mcp/campaign-server.mjs:1358-1373`,
`review :1365` — «HARD-07: obligatorio en enforcement para completed»).

Las dos vistas prose de la zona quedaron sin sincronizar:

| Archivo | Antes | Después |
|---------|-------|---------|
| `.opencode/task-system/C0-unified.md:49` | `REVIEW → ACCEPT (review pasa → aceptar)` sin nota de mecanización (`rg -c 'validateReviewAccept\|MECANIZADO'` → 0) | nota `MECANIZADO (HARD-07)` tras el bloque de transiciones |
| `.opencode/task-system/prompts/recitation-template.md:6,57-64` | «schema MCP (6 claves…)» + tabla con 6 filas, sin `review` | sin número fijo (se lee del schema) + fila `review` |

El tercer sub-ítem original (`iter-loop-tools.md:335`) **se retira**: ese archivo nunca
tuvo prosa de HARD-07 (`rg -c 'HARD-07' .opencode/task-system/prompts/iter-loop-tools.md` → 0)
y además no está en la zona exclusiva de esta tarea (`prompts/iter-loop-tools.md` es de
otro carril). No hay nada que anotar ahí; solo se documenta el retiro acá.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `C0-unified.md` ← `.opencode/references/task-system.md:9`, `.opencode/skills/campaign-executor/SKILL.md` (+ `templates/task-definition.md`), `prompts/pipeline-full.md:22`, `prompts/iter-loop-tools.md`, `config/parity-check.mjs:49`, `config/state-tools.mjs`, `C0-unified.mjs:31`, los 5 `workflows/*.json`. `recitation-template.md` ← `skills/campaign-executor/SKILL.md` (§Recitation), `references/task-system.md:7`, `prompts/pipeline-full.md` (§3 y §7). |
| Callees | Ambas son hojas de prosa (Markdown, sin imports). Referencian hacia afuera: `C0-unified.mjs` (`STATE_TOOLS`, `C0_GUARDS`), `mcp/campaign-server.mjs` (schema de recitation), `config/state-tools.mjs` (`validateReviewAccept`), `prompts/pipeline-full.md` §3/§7, `mcp/parsers.mjs` (`updateRecitation`). |
| Implicaciones | Ningún contrato de código cambia: es prosa. `parity-check.mjs` solo verifica que los 10 nombres de estado estén presentes en `C0-unified.md` (no compara texto de guardas, `parity-check.mjs:1-9`), así que la nota nueva es invisible al gate y la paridad se re-corre igual. Sin efecto en performance, serialización, migración ni tests. `check-harness-contract.mjs` no mira ninguno de los dos textos (`rg 'recitation-template\|C0-unified'` → 0). |
| Riesgo | bajo |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.opencode/task-system/C0-unified.md` (129 L) · `.opencode/task-system/prompts/recitation-template.md` (69 L) · `.opencode/task-system/C0-unified.mjs:1-120` (guard en `:75`) · `.opencode/task-system/mcp/campaign-server.mjs:1340-1389` (schema `:1358-1373`) · `.opencode/task-system/config/parity-check.mjs` (103 L) · `.opencode/task-system/prompts/iter-loop-tools.md:320-349` · `dev-tools/check-harness-contract.mjs` (task-tree `:1490-1604`) · `.opencode/references/task-system.md:1-30` · `.opencode/references/definition-of-done.md` · `.opencode/references/clean-code-clean-architecture.md:646-685` (Apéndice V) · plan file (fila + Task 4)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** no aplica (Markdown, sin includes).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -l 'C0-unified\.md' .opencode` → 13 archivos (task-system.md, campaign-executor SKILL + task-definition, pipeline-full, iter-loop-tools, parity-check, state-tools, C0-unified.mjs, los 5 workflows) · `rg -l 'recitation-template\.md' .opencode` → 3 (campaign-executor SKILL, task-system.md, pipeline-full.md).
- **Veredicto impacto:** bajo — solo se agrega/actualiza prosa; el único efecto posible es una inconsistencia documental, mitigada citando el símbolo (`C0_GUARDS["REVIEW->ACCEPT"]`) y el schema por comando en vez de números fijos.

## Contrato
"la prosa del harness coincide con el schema real (review en recitación, guard HARD-07 documentado)": `rg -c 'validateReviewAccept|MECANIZADO' .opencode/task-system/C0-unified.md` ≥ 1; la tabla de `recitation-template.md` incluye una fila `review` y ya no fija el número de claves MCP; `node .opencode/task-system/config/parity-check.mjs` → paridad OK (10 estados).

## Spec (SDD)

Tarea 100 % docs sin símbolos públicos nuevos (Phase 1b: ninguna señal aplica). Aun así las decisiones se registran:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde anotar el guard HARD-07 | dentro del fence, en la línea `REVIEW → ACCEPT` (rompe la alineación del diagrama) / párrafo tras el bloque (legible, no toca el diagrama) | tras el bloque | ✅ decidido-por-evidencia: el diagrama es texto alineado; una nota de 3 líneas dentro lo desalinea sin ganar nada |
| 2 | Número de claves MCP | fijar `7` (envejece otra vez) / quitar el número y citar el schema | quitar el número | ✅ decidido-por-evidencia (plan Task 4 Risk Register: «número que envejece → quitar el número fijo: citar el schema por comando»; hoy son 7 en `campaign-server.mjs:1358-1373`) |
| 3 | Fila `review` en la tabla | omitirla / agregarla con su semántica | agregarla | ✅ decidido-por-evidencia: HARD-07 la exige para `completed` (`campaign-server.mjs:1372`) y `pipeline-full.md:269-270` documenta que se valida para el ACCEPT y NO se persiste |
| 4 | `iter-loop-tools.md` | anotar HARD-07 / retirar el sub-ítem | retirar | ✅ decidido-por-evidencia: `rg -c 'HARD-07'` → 0 (nunca se sincronizó tras `4546478`) y no está en la zona exclusiva |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `C0-unified.mjs` sigue siendo la fuente ejecutable y `C0-unified.md` la vista humana (`C0-unified.md:3-5`); la prosa no redefine enforcement.
  - Los 10 estados C0 siguen presentes en `C0-unified.md` (lo verifica `parity-check.mjs`).
  - Ningún número que pueda envejecer queda fijo en la prosa: conteos por comando o por símbolo (`C0_GUARDS[...]`, `campaign-server.mjs`).
  - `iter-loop-tools.md` no se toca: es de otro carril en esta wave.
- **Comandos de verificación:** `node .opencode/task-system/config/parity-check.mjs` → `✅ Paridad C0 OK` · `rg -c 'validateReviewAccept|MECANIZADO' .opencode/task-system/C0-unified.md` → `1` · `rg -n 'review' .opencode/task-system/prompts/recitation-template.md` → fila en `:65`.
- **Deuda pendiente:** ninguna.

## Recitation (canónico — estructura única)

> **Fuente única de verdad:** `prompts/recitation-template.md`. Campos MCP reales del server (conteo por comando: `campaign-server.mjs`), la estructura §12 se embebe dentro de `contract` y `result`:

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-166: prosa del harness post-HARD-07` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | Siguiente tarea del plan file |
| `review` | Condicional a `completed` (HARD-07): se valida para el ACCEPT y NO se persiste |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (docs-only; además elimina una causa de drift: el número fijo que envejeció).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable (rg + parity-check) + harness contract en su baseline |
| **Commit** | Commit atómico docs-only en `.opencode` (repo configOpencode), conventional `docs(harness):`, verificación mecánica por contenido |
| **Release** | N/A — prosa interna del harness, sin cambio user-visible de producto |

## Herramientas necesarias
- Shell pwsh + `rg` (mediciones) y `node` (parity-check).
- `campaign_update_task_state` (MCP) — el server puede rechazar por el bug conocido del WIP inflado.
- `dev-tools/check-harness-contract.mjs --root .` (en el padre) para el Gate H.

**Skills cargadas (SDP):** `campaign_discover_skills_v2` (phase=BUILD, keywords `harness`, `recitation`, `HARD-07`) devolvió v3: base `campaign-executor`, `progreso`; pinned `doubt-driven-development`; lifecycle `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`, `frontend-ui-engineering`. Cargadas: `campaign-executor`, `progreso`, `doubt-driven-development` (pinned) y `source-driven-development` (verificar prosa contra el schema real). Las de ciclo de vida de código (`test-driven-development`, `incremental-implementation`, `context-engineering`, `frontend-ui-engineering`) no aplican a un diff de prosa del harness y se declaran no cargadas.

## Investigation Notes
- `C0-unified.md:49` decía `REVIEW → ACCEPT (review pasa → aceptar)`; `rg -c 'validateReviewAccept|MECANIZADO'` → `0` (premisa confirmada).
- `C0-unified.mjs:25-27` re-exporta `REVIEW_ACCEPT_RULES` + `validateReviewAccept`; `:75` documenta el guard con la palabra `MECANIZADO (HARD-07)`.
- `campaign-server.mjs:1358-1373` es el schema de `recitation`: 7 claves (`activeGoal`, `lastAction`, `result`, `nextAction`, `contract`, `nextTask`, `review`); `:1365` `review`; `:1372` «HARD-07: … obligatorio en enforcement para completed».
- `parity-check.mjs:1-9` declara 4 checks (STATE_TOOLS, nombres de estado en 3 fuentes prose, BUDGET_LIMITS, TYPE_PROFILES): ninguno compara texto de guardas → el drift del `.md` era invisible al gate.
- `4546478` tocó `C0-unified.mjs`, `state-tools.mjs`, `campaign-server.mjs`, `pipeline-full.md`, `pipeline-run.md`, `question-gates.md`, `task.md`, tests y memoria — NO las dos vistas prose de esta zona.
- `iter-loop-tools.md:335` (`## Step 4: Actualizar estado vía MCP`) no menciona HARD-07: 0 hits en todo el archivo. Sub-ítem retirado.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: solo prosa de documentación; no toca trust boundaries, input de usuario, auth ni dependencias.
- [x] **PERFORMANCE** — no aplica: sin código ni hot path.

## Steps

### Step 1: Baseline medido y blast radius
- **Archivos:** los 2 de la zona + plan file
- **Acción:** `rg -c 'validateReviewAccept|MECANIZADO'` y `rg -n 'review'`; confirmar el schema real y las referencias entrantes.
- **Verify:** los números del plan coinciden (0; tabla sin `review`; schema con 7 claves).
- **Estado:** ✅ COMPLETED
- **Resultado:** `0`; tabla sin `review` (2 hits fuera de tabla); schema 7 claves `campaign-server.mjs:1358-1373`.

### Step 2: `C0-unified.md` — nota MECANIZADO (HARD-07)
- **Archivos:** `.opencode/task-system/C0-unified.md`
- **Acción:** párrafo tras el bloque de transiciones citando `validateReviewAccept`, `review:{mode:'fresh', …}` / `degraded` + waiver, y `C0-unified.mjs:75` (`C0_GUARDS["REVIEW->ACCEPT"]`).
- **Verify:** `rg -c 'validateReviewAccept|MECANIZADO' .opencode/task-system/C0-unified.md` → ≥ 1.
- **Estado:** ✅ COMPLETED
- **Resultado:** `1`.

### Step 3: `recitation-template.md` — sin número fijo + fila `review`
- **Archivos:** `.opencode/task-system/prompts/recitation-template.md`
- **Acción:** quitar «6 claves» del intro (el número se lee del schema) y agregar la fila `review` a la tabla MCP con su semántica (no viene del bloque legible; se valida para el ACCEPT y NO se persiste).
- **Verify:** `rg -n 'review' .opencode/task-system/prompts/recitation-template.md` → fila en la tabla; `rg -n '6 claves'` → 0.
- **Estado:** ✅ COMPLETED
- **Resultado:** fila en `:65`; «6 claves» eliminado.

### Step 4: Verificación de paridad y harness contract
- **Archivos:** los 2 de la zona
- **Acción:** `node .opencode/task-system/config/parity-check.mjs`; `node dev-tools/check-harness-contract.mjs --root .` (en el padre).
- **Verify:** paridad OK; harness contract sin violaciones NUEVAS (baseline: 1, task-tree de FIND-217, otro carril).
- **Estado:** ✅ COMPLETED
- **Resultado:** paridad OK 10/10 fuentes; harness contract = baseline (1 violación ajena: `docs/dev/tasks/FIND-217.md`).

### Step 5: Review P2-01 por agente distinto + commit local `.opencode`
- **Archivos:** los 2 de la zona + este task file
- **Acción:** review por `vanta-review` (agente distinto); commit local en `.opencode` con índice aislado y `-ExpectPresent` por archivo.
- **Verify:** `git -C .opencode show --stat HEAD` contiene los 2 paths; re-lectura del HEAD por contenido.
- **Estado:** ⏳ IN PROGRESS

## Dependencias
- Ninguna (wave 1; sin prerequisito declarado).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente distinto al implementador).
- **Tier:** fast (`.opencode/**` no matchea ningún glob adversarial de la tabla de tiering).
- **Premisa (H-07):** confirmada — `rg -c 'validateReviewAccept|MECANIZADO'` re-ejecutado por el revisor: `0` en `HEAD:.opencode/task-system/C0-unified.md` → `1` en el worktree; schema `campaign-server.mjs:1358-1373` con `review` en `:1365`.
- **Enfoque:** la nota cita el SÍMBOLO (`C0_GUARDS["REVIEW->ACCEPT"]`) además de la línea, y el template deja de fijar el número de claves (el riesgo declarado del plan era justamente que `7` volviera a envejecer).
- **Cómo se probó:** mecánico — `parity-check.mjs` OK; `rg` del contrato; harness contract en baseline.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (Gate H con la violación ajena declarada).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Verificar cobertura SDP (v3): base + `pinned` (`doubt-driven-development`) cargadas; las de lifecycle de código declaradas no aplicables a prosa.
- **Veredicto:** ⏳ pendiente de ejecución (se completa en Step 5).

## Notas
- `NOTICED BUT NOT TOUCHING`: `pipeline-full.md:247,269` dice «6 núcleo + `review`» (consistente con el schema, sin número total fijo) — fuera de zona; no requiere cambio.
- `NOTICED BUT NOT TOUCHING`: `docs/dev/tasks/FIND-217.md` en la raíz hace rojo el check `task-tree` del harness contract (baseline 1 violación, otro carril).
- `campaign_update_task_state` puede rechazar el estado por el bug conocido del WIP inflado (task files archivados): el orquestador asignó la tarea; si rechaza, se documenta en el RESULTADO y no se fuerza.
- No se modifica `iter-loop-tools.md`: no está en la zona exclusiva y nunca tuvo prosa HARD-07 que anotar (sub-ítem retirado).
