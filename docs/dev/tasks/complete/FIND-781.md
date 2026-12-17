---
title: "FIND-781: las cifras del informe del harness no coinciden entre sí ni con su enumeración"
kind: task
status: completed
description: "El task file H-02-H-07 y el informe 2026-11-26-harness-hardening publican 11/11 y 12/12 para la misma ronda 3, cuando sus propias enumeraciones dan 12 y 13. Corregido a una sola cifra (13/13) con sus sumandos y el comando que la sostiene, y la sonda de MEMG-03 queda re-ejecutable con la línea que reconstruye su input borrado."
id: FIND-781
---

# FIND-781: cifras del informe del harness no coinciden

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md` (Task 1, wave 0)
- **Fuente:** `docs/dev/Backlog.md:592` (fila `FIND-781`) + plan Task 1
- **Esfuerzo:** 🟢 30min | **Appetite:** 1d
- **Prioridad:** 🔵 Baja
- **Tipo:** Docs (informe + task file del harness)
- **Turns estimados:** 5-10
- **Medición:** `rg -n "11/11" docs/dev/tasks/complete/H-02-H-07.md` → `:167` · `rg -c "12/12" docs/dev/reviews/2026-11-26-harness-hardening.md` → `2` · `git cat-file -e HEAD:docs/dev/tasks/MEMG-03.md` → `exit 128` (no existe)
- **Creado:** 2026-12-17T00:36 | **last-synced:** 2026-12-17T00:41
- **Estado:** ✅ COMPLETED (task status; el fichero vive en `complete/` porque el server no hizo la transición en este carril: WIP bloqueado, ver Notas)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `docs/index.md`, `docs/dev/avance/activo/operaciones.md`, `docs/dev/Backlog.md`, plan activo, `FIND-779/783/797/777/822/773`, `dev-tools/check-closure.ps1` (docstring) y `dev-tools/check-harness-contract.mjs` (mensaje de violación) citan alguno de los dos documentos |
| Callees | ninguno: son documentos sin consumidores por import; el contrato observable son los números publicados |
| Implicaciones | ningún contrato de código cambia; el riesgo es de **tercera versión** de una cifra histórica (Risk Register del plan). Mitigado publicando sumandos + comando y sin renumerar rondas |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/tasks/complete/H-02-H-07.md` (279 L) · `docs/dev/reviews/2026-11-26-harness-hardening.md` (zonas §D.1-§D.4 y cabecera) · `docs/dev/tasks/FIND-779.md` (referencia al informe, clase `FIND-781` en `:214-215`) · plan Task 1 · `dev-tools/check-closure.ps1` (param block) · `dev-tools/check-harness-contract.mjs` (`repoIntegrityViolations`, `--ref`).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno (Markdown).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -l "H-02-H-07" docs .opencode dev-tools` → 11 sitios; `rg -l "2026-11-26-harness-hardening" docs .opencode dev-tools` → 11 sitios. Solo se editan los dos de mi zona; el resto queda declarado y no se toca.
- **Veredicto impacto:** bajo. Son documentos históricos; la corrección es de cifras, conserva los re-conteos y agrega la línea que hace re-ejecutable la sonda.

## Contrato

"En `H-02-H-07.md:167` y en `2026-11-26-harness-hardening.md:666` la misma ronda 3 publica **una sola cifra** (13/13) con sus sumandos y, donde existe, el comando que la reproduce; `§D.4` incluye la línea `git show 83ef556f7:docs/dev/tasks/MEMG-03.md > docs/dev/tasks/MEMG-03.md` y la sonda corre: `-Root` temporal con el Backlog y el fichero reconstruido → `CLOSURE OK (whole tree)`, exit 0."

## Spec (SDD)

Tarea 100 % docs, pero hay una decisión de cifra que se resuelve por evidencia:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Qué cifra publica la ronda 3 | A: 13/13 (8 de la ronda 2 + P9 + P10 + P11 + P12 + `repo-integrity`) / B: 12/12 (sin `repo-integrity`) | A | ✅ decidido-por-evidencia: el informe enumera 13 ítems (`:666-669`) y el task file registra la sonda de `repo-integrity` en el incidente (`:175`); el task file omitía esa sonda en su paréntesis (`:167`). `repo-integrity` es la única re-ejecutable hoy: `node dev-tools/check-harness-contract.mjs --ref 72643d9df` → exit 1 · `--ref HEAD` → exit 0 (2026-12-17) |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** (1) una sola cifra por corrida, la misma en los dos documentos; (2) ninguna ronda se renumera ni se borra (ronda 2 = 8/8, ronda 4 = 8/8 de B1, ronda 5 = 9/9); (3) toda cifra que se publique debe poder derivarse de su enumeración o de un comando.
- **Comandos de verificación:** `rg -n "Sondas: 1[0-9]/1[0-9]" docs/dev/tasks/complete/H-02-H-07.md docs/dev/reviews/2026-11-26-harness-hardening.md` (las dos de la ronda 3 deben decir 13/13) · `node dev-tools/check-harness-contract.mjs` → exit 0 · `pwsh dev-tools/check-closure.ps1 -Diff -Paths <mis rutas>` → exit 0.
- **Deuda pendiente:** las 12 sondas que no son `repo-integrity` corrieron sobre repos temporales borrados: no hay comando que las reproduzca hoy (es el fondo de `FIND-781`, declarado en los dos documentos).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-781: cifras del informe del harness no coinciden` |
| `lastAction` | último step ✅ |
| `result` | `OK` ↔ ✅ COMPLETED |
| `nextAction` | próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea del plan |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato del task file + las dos cifras iguales y derivables + sonda MEMG-03 re-ejecutada |
| **Commit** | Commit atómico por `git-commit-isolated.ps1`, conventional commit, verificación por contenido |
| **Release** | N/A: cambio documental, no user-visible; sin changelog ni semver |

## Herramientas necesarias
- `rg`, `git show`, `pwsh dev-tools/check-closure.ps1`, `node dev-tools/check-harness-contract.mjs`

**Skills cargadas (SDP):** campaign-executor (flujo de tarea), progreso (cierre), writing-guidelines (prosa de docs), documentation-and-adrs (correcciones fechadas en documentos históricos). SDP devolvió además writing-plans, incremental-implementation, test-driven-development, context-engineering y source-driven-development: no se cargaron porque no hay código ni lógica nueva (tarea 100 % documental).

## Investigation Notes

- El informe enumera en §D.2 trece sondas (8 de la ronda 2 + 5) y publica 12/12.
- El task file enumera doce (8 + 2 de B1 + 1 de `-Paths` + 1 de FIND-776) y publica 11/11; la sonda de `repo-integrity` está en §Ronda 3 (incidente) pero fuera del paréntesis.
- `MEMG-03.md` fue borrado el 2026-10-22 en `2d9d66a95`; su contenido vive en `83ef556f7` (33 136 bytes). La fila `MEMG-03` del Backlog sigue viva (`docs/dev/Backlog.md:60`), así que la reconstrucción del fichero basta para repetir la sonda.
- El `--self-test` de hoy (131/131) no es el de la ronda 3 (31/31): la suite creció. Re-citar el de hoy como si fuera el de la ronda 3 sería la tercera versión que el Risk Register del plan marca. Por eso la corrección no toca los fixtures históricos.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [ ] **SECURITY** — no aplica: documentos Markdown, sin input, auth, datos ni dependencias.
- [ ] **PERFORMANCE** — no aplica: sin hot path ni código.

## Steps

### Step 1: Medir el estado
- **Archivos:** los 2 de la zona
- **Acción:** `rg` de las cifras, `git cat-file` de `MEMG-03`, reconstrucción a temporal
- **Verify:** las cifras difieren entre documentos y ninguna cuadra con su lista
- **Estado:** ✅ COMPLETED

### Step 2: Corregir la cifra en `H-02-H-07.md:167`
- **Archivos:** `docs/dev/tasks/complete/H-02-H-07.md`
- **Acción:** 11/11 → 13/13 con sumandos y el comando de `repo-integrity`
- **Verify:** `rg -n "Sondas: 13/13" docs/dev/tasks/complete/H-02-H-07.md` → 1
- **Estado:** ✅ COMPLETED

### Step 3: Corregir la cifra en el informe §D.2
- **Archivos:** `docs/dev/reviews/2026-11-26-harness-hardening.md`
- **Acción:** 12/12 → 13/13 (la enumeración ya sumaba 13) + comando explícito
- **Verify:** `rg -n "Sondas: 13/13" docs/dev/reviews/2026-11-26-harness-hardening.md` → 1
- **Estado:** ✅ COMPLETED

### Step 4: §D.4 re-ejecutable
- **Archivos:** `docs/dev/reviews/2026-11-26-harness-hardening.md`
- **Acción:** agregar la línea de reconstrucción de `MEMG-03` y la condición de la fila del Backlog
- **Verify:** `-Root` temporal con Backlog + fichero reconstruido → `CLOSURE OK`, exit 0
- **Estado:** ✅ COMPLETED

### Step 5: Notas de resolución en las listas de "abierto"
- **Archivos:** los 2 de la zona
- **Acción:** `:245` y `:729` dejan de decir que la discrepancia sigue abierta
- **Verify:** `rg -n "resuelta" <los dos>`
- **Estado:** ✅ COMPLETED

### Step 6: Verify y cierre
- **Archivos:** los 2 de la zona + este task file
- **Acción:** `node dev-tools/check-harness-contract.mjs` · `check-closure.ps1 -Diff -Paths <mis rutas>` · `scripts/validate-docs-coverage.ps1`
- **Verify:** los tres → exit 0
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna (wave 0).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** ⚠️ **DEGRADADO** — este subagente no tiene tool `subagent` (no puede spawnear `vanta-review`/`vanta-audit`). Se ejecuta auto-review adversarial con el método `doubt-driven-development` y se escala al orquestador. Waiver: `owner=orquestador`, `ref=docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md Task 1`.
- **Premisa (H-07):** confirmada — re-ejecutada por el revisor (yo, contexto fresco sobre el diff): `rg -n "Sondas: 1[0-9]/1[0-9]" docs/dev/tasks/complete/H-02-H-07.md docs/dev/reviews/2026-11-26-harness-hardening.md` → `13/13` en ambos (antes `11/11` y `12/12`) · `node dev-tools/check-harness-contract.mjs --ref 72643d9df` → exit 1 · `--ref HEAD` → exit 0 · `git cat-file -e HEAD:docs/dev/tasks/MEMG-03.md` → exit 128.
- **Enfoque:** se publica la **unión** de las dos enumeraciones (13) en vez de cada cifra local (12 y 13). El task file omitía en su paréntesis la sonda de `repo-integrity` que sí documenta en §Ronda 3; el informe ya la contaba. Alternativa (12): descarta una sonda registrada. Alternativa (dejar cada documento con su cifra): incumple "una cifra por corrida". Alternativa (renumerar rondas): prohibida por el contrato.
- **Cómo se probó:** `node dev-tools/check-harness-contract.mjs` → exit 0 (16 checks) · `pwsh dev-tools/check-closure.ps1 -Diff -Paths <3 rutas>` → `CLOSURE OK (diff-scoped)`, exit 0 · sonda `MEMG-03` en `-Root` temporal (Backlog + fichero reconstruido) → `CLOSURE OK (whole tree)`, exit 0 · `scripts/validate-docs-coverage.ps1` → exit 1 por 2 clases **preexistentes** ajenas a este diff (`src/error.rs` vs `EMBEDDED_SDK.md`; skills mirror `FIND-83`), ninguna en mis paths.
- **Checklist anti-hábitos tóxicos (11/11 ✅):** no se inventó ninguna salida (las cifras salen de `rg`/`git show`/`check-closure` re-ejecutados) · no se saltó clarificación (el lote venía delimitado por el orquestador) · no se declaró done sin verificar contra el contrato · no se ignoró el fallo de `validate-docs-coverage` (declarado como preexistente) · búsqueda iterada (5 documentos + el Backlog) · toda afirmación cita ruta · sin reintentos en bucle (no hubo fallo de verify del contrato) · cada step conectado al objetivo · ninguna ruta de dinero/seguridad tocada · parada explícita al terminar · cobertura SDP revisada (`documentation-and-adrs` + `writing-guidelines` cubren el dominio; las skills de código que devolvió SDP se declaran no aplicables).
- **Veredicto:** ✅ approve **degradado** (sin revisor distinto disponible; requiere spot-check del orquestador).

## Notas
- Zona exclusiva: `docs/dev/tasks/complete/H-02-H-07.md` · `docs/dev/reviews/2026-11-26-harness-hardening.md`.
- `docs/dev/Backlog.md` y el plan file quedan fuera: los cierra el orquestador (indicación explícita del lote).
- **Delta de la cifra:** ronda 3 = **13/13** = 8 (ronda 2) + P9 + P10 + P11 + P12 + `repo-integrity`. El task file decía `11/11` y el informe `12/12`; sus listas suman 12 y 13. Las rondas 2 (8/8), 4 (8/8 de B1) y 5 (9/9) no se renumeraron.
- **Verificación (2026-12-17):** `node dev-tools/check-harness-contract.mjs` → exit 0 (16 checks) · `check-closure -Diff -Paths <3 rutas>` → CLOSURE OK · sonda `MEMG-03` → CLOSURE OK · `validate-docs-coverage.ps1` → exit 1 preexistente (2 clases ajenas al diff).
- No se corrió `skill progreso` Trigger 1: su paso C es borrar la fila del Backlog, y el Backlog está fuera de alcance de este carril (lo cierra el orquestador).
- **Archivado:** el fichero vive en `docs/dev/tasks/complete/` porque el check `task-tree` lo exige para un task file con `status: completed`. No se llamó `campaign_update_task_state`: el contador WIP está inflado por task files archivados (bug conocido) y el plan file es del orquestador.
