---
title: "EGO-08: Baseline EGO v1 (huecos declarados y matriz Ego↔VantaDB)"
kind: task
status: completed
description: "Baseline EGO v1 en docs/dev/plans/: matriz Ego↔VantaDB por fases A–G con 45 IDs verificados contra el Backlog, huecos re-medidos (MEMG-25/26 cerradas, FIND-320 sin fila) y contrato fijado en develop 0.10.0."
id: EGO-08
---

# EGO-08: Baseline EGO v1 (huecos declarados y matriz Ego↔VantaDB)

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 3)
- **Fuente:** `docs/dev/Backlog.md` fila `EGO-08` (Origen: análisis Ego-readiness 2026-10-08 §24/§27)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟠 Media
- **Tipo:** Docs
- **Turns estimados:** 15-30
- **Medición:** `(Get-ChildItem docs/dev/plans -Filter *.md).Count` → 9 al abrir / 10 al cerrar; `git ls-tree --name-only 4b8f72cd -- docs/dev/plans/` → 0 líneas
- **Creado:** 2026-12-22T14:29
- **last-synced:** 2026-12-22T14:29
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (el prereq externo se declara no verificable, ver §Incógnitas)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | fila `EGO-08` del Backlog · fila del plan batch-02 · índices generados (`docs/index.md`, `llms.txt`) |
| Callees | `docs/dev/Backlog.md` (IDs de la matriz) · `docs/dev/avance/` (estados re-medidos) · `docs/api/memory-scopes.md` (ancla del contrato) |
| Implicaciones | no cambia código ni API pública; agrega un plan de referencia y ajusta bookkeeping (fila del Backlog + fila del plan) |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (414 líneas) · `docs/dev/tasks/complete/EGO-15.md` (89) · `.opencode/task-system/prompts/pipeline-full.md` · entradas de avance de `MEMG-25`/`MEMG-26` (`docs/dev/avance/activo/vanta-memory.md`).
- **Leídos por sección (límite declarado):** `docs/dev/Backlog.md` (191 KB, append-only): se leyeron la sección Ego completa (líneas 86-115), la fila `EGO-08` (104), la línea resumen 33 y la sección 613; grep confirma que no hay otras referencias a los IDs tocados.
- **Generados (no se editan a mano):** `docs/index.md`, `llms.txt` → `node scripts/docs/gen-index.mjs --write` + `--check`.
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** n/a (docs).
- **Archivos que referencian a los editados (referencias entrantes):** `EGO-08` → `Backlog.md:104`, `avance/meta.md:410`, `avance/historial/backlog-history.md:367`, `tasks/complete/FIND-818.md` (§VIVA), `tasks/complete/MEMG-25.md:167`, índices generados (vía plan batch-02).
- **Veredicto impacto:** **bajo** — un plan nuevo, una fila de Backlog removida y una fila de plan actualizada; ninguna referencia entrante queda rota (son registros históricos).

## Contrato

`(Get-ChildItem docs/dev/plans -Filter *.md).Count` = 10 (al cerrar) **y** grep cruzado de los 45 IDs de la matriz en `docs/dev/Backlog.md` = 0 ausentes.

## Spec (SDD)

**sin decisiones técnicas** (docs-only): `docs/dev/plans/2026-12-22-baseline-ego.md` (nuevo), `docs/dev/Backlog.md` (fila `EGO-08`), `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (fila de estado), `docs/index.md` + `llms.txt` (regenerados), este task file. No hay símbolos públicos nuevos.

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** no crear ni mover filas del Backlog más allá del cierre de `EGO-08`; no tocar WIP ajeno del árbol compartido; no `git push`; historia git append-only.
- **Comandos de verificación:** el contrato de arriba + `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; node scripts/docs/gen-index.mjs --check; pwsh scripts/validate-docs-coverage.ps1`.
- **Deuda pendiente:** ninguna.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# EGO-08: ...` |
| `lastAction` | Step 6 ✅ (commit local) |
| `result` | `OK` ↔ ✅ COMPLETED |
| `nextAction` | ninguno — tarea cerrada |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | `EGO-10` (siguiente fila EGO viva del batch) |

`contract`:

    contract:
      verificacion: (Get-ChildItem docs/dev/plans -Filter *.md).Count → 10; grep cruzado matriz→Backlog → 45/45
      evidencia:
        - claim: no existía baseline EGO al abrir
          evidencia: Get-ChildItem docs/dev/plans -Filter *.md → 9, ninguno EGO; git ls-tree 4b8f72cd -- docs/dev/plans/ → 0
          confianza: alta
        - claim: MEMG-25/26 cerradas
          evidencia: commits 76f89841b / 38d410ba6 + docs/dev/avance/activo/vanta-memory.md §MEMG-25/§MEMG-26
          confianza: alta
        - claim: FIND-320 abierto sin fila viva
          evidencia: docs/dev/Backlog.md (0 filas propias; solo lo citaba EGO-08) + plans/backlog-release-v0.10.0.md §FIND-320 (🟡 Parcial)
          confianza: media (estado histórico, no re-medido contra el código)
      artefactos:
        - docs/dev/plans/2026-12-22-baseline-ego.md
        - docs/dev/tasks/EGO-08.md
      invariantes: filas del Backlog solo se cierran; WIP ajeno intacto; sin push
      deuda: ninguna
      queda_pendiente: re-filado de FIND-320 (decisión owner/orquestador); registro en docs/dev/avance (fuera de la zona exclusiva) a cargo del orquestador

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Baseline + matriz + huecos + cross-grep | ✅ |
| **Commit** | Commit atómico local `docs(EGO-08)` con el helper aislado | ✅ |
| **Release** | `verify.ps1` completo / changelog / semver | N/A (docs-only, sin release) |

## Herramientas necesarias

- Terminal PowerShell (conteos y grep de IDs)
- `codegraph_codegraph_explore` / `codebase-memory-mcp` (blast radius; repo de docs sin símbolos que resolver)

**Skills cargadas (SDP):** `documentation-skill`, `writing-plans`, `source-driven-development` (pedidas por la tarea) + `progreso`, `writing-guidelines`, `campaign-executor` (SDP v3). Descartadas con motivo: `incremental-implementation`, `test-driven-development`, `context-engineering` (docs-only: sin código ni tests).

## Investigation Notes

- La cifra "3 planes hoy" de la fila estaba caduca: 9 al abrir. El índice del directorio se mueve con cada lote; no es el claim.
- `MEMG-25` y `MEMG-26` cerraron el 2026-12-22 en el Plan 1 → sus filas ya no existen en el Backlog; `MEMG-26` ya era ausente antes de esta tarea.
- `FIND-320` no tiene fila viva: solo lo citaba `EGO-08`. `avance/activo/core-engine.md:1799` lo lista VIVA y el plan del release lo registra 🟡 Parcial.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — el prereq "contrato Ego↔VantaDB estabilizado" queda **declarado no verificable localmente** (repo Ego externo); no bloquea el baseline, lo condiciona |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Steps

### Step 1: Escribir el baseline
- **Archivos:** `docs/dev/plans/2026-12-22-baseline-ego.md`
- **Acción:** contrato declarado (§3), fases A–G + matriz (§4), huecos re-medidos (§5), fases A/B/C (§6)
- **Verify:** `(Get-ChildItem docs/dev/plans -Filter *.md).Count` → 10
- **Estado:** ✅ COMPLETED

### Step 2: Re-medir los 3 huecos
- **Archivos:** `docs/dev/avance/activo/vanta-memory.md`, `docs/dev/plans/backlog-release-v0.10.0.md`
- **Acción:** estado de `MEMG-25` (cerrada `76f89841b`), `MEMG-26` (cerrada `38d410ba6`), `FIND-320` (abierto, sin fila)
- **Verify:** commits existen (`git log --oneline -1 76f89841b`, `38d410ba6`)
- **Estado:** ✅ COMPLETED

### Step 3: Grep cruzado matriz → Backlog
- **Archivos:** `docs/dev/plans/2026-12-22-baseline-ego.md`, `docs/dev/Backlog.md`
- **Acción:** extraer IDs del bloque `matrix:start..end` y verificar presencia en el Backlog
- **Verify:** `IDs en la matriz: 45 · ausentes en Backlog: 0`
- **Estado:** ✅ COMPLETED

### Step 4: Gates de documentación
- **Archivos:** índices generados
- **Acción:** `check-links`, `check-docs`, `gen-index --write`, `validate-docs-coverage`, markdownlint
- **Verify:** `check-docs`/`gen-index --check`/`validate-docs-coverage` en verde; `check-links` con 5 broken preexistentes ajenos (confirmados en HEAD, 0 nuevos); markdownlint excluye `docs/dev/plans/**`
- **Estado:** ✅ COMPLETED

### Step 5: Review P2-01 (degradado)
- **Archivos:** este task file
- **Acción:** review en contexto separado no disponible en esta sesión → veredicto degradado + waiver en §Review
- **Verify:** premisa re-ejecutada (`Medición` del contrato)
- **Estado:** ✅ COMPLETED (degradado, declarado)

### Step 6: Cierre y commit local
- **Archivos:** Backlog (fila), plan batch-02 (fila), baseline
- **Acción:** remover fila `EGO-08` (progreso Trigger 1), marcar la fila del plan ✅, commit aislado
- **Verify:** `git log --oneline -1` con `docs(EGO-08)`
- **Estado:** ✅ COMPLETED

## Dependencias

- Prerequisito declarado: contrato Ego↔VantaDB estabilizado (externo, no verificable localmente).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` no disponible como subagente en esta sesión → **DEGRADADO** (doubt-driven en contexto propio, waiver declarado).
- **Premisa (H-07):** confirmada — `(Get-ChildItem docs/dev/plans -Filter *.md).Count` → 10 y grep cruzado → 45/45 re-ejecutados por el revisor, no auto-reportados.
- **Enfoque:** baseline separado del Backlog; huecos fuera de la matriz por estabilidad del grep; contrato fijado a develop 0.10.0.
- **Cómo se probó:** comandos de §Verificación del plan (salidas reales en §7 de `2026-12-22-baseline-ego.md`).
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas; alcance declarado; sin `done` sin acceptance; sin ignorar fallos; ID fantasma tratado explícitamente; sin push.
- **Waiver:** `{ owner: "owner (Eros)", ref: "P2-01 degradado: no hay subagente vanta-review en esta sesión" }`
- **Veredicto:** ✅ approve (degradado)

## Notas

- El plan file batch-02 estaba sucio con el cambio ajeno `EGO-08: ⬜ → ⏳` (bookkeeping del orquestador); se commiteó solo tras verificar que el diff de ese archivo era únicamente la fila de esta tarea.
- No se escribió `docs/dev/avance/` (fuera de la zona exclusiva): queda como pendiente declarado para el orquestador.
- Este task file queda en la raíz de `docs/dev/tasks/`: `campaign_get_task_detail` no resolvió el bloque (`Task EGO-08 block not found`) y el archivado automático a `complete/` lo hace `campaign_update_task_state`, que no se invocó sobre un plan file compartido y sucio.
