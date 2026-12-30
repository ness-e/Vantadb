---
title: "FIND-926: el mensaje del rollback se imprime solo si el rollback ocurrió"
kind: task
status: completed
tags: [vantadb, harness, helper, commit, powershell]
---

# FIND-926: una expectativa equivocada dejaba un commit en la rama

## Metadata
- **Plan file:** [2026-12-15-backlog-codigo-workspace-3](../plans/2026-12-15-backlog-codigo-workspace-3.md)
- **Fuente:** fila `FIND-926` del Backlog (medición 2026-12-01: tres commits con expectativa fallida ya creados — `6dfc60329`, `8f60b99b1`, `1aaecffe9`)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟠 Alta
- **Tipo:** Mixto (dev-tool PowerShell + tests)
- **Turns estimados:** 10
- **Medición:** `rg -n 'commit-tree|update-ref \$headBefore' dev-tools/git-commit-isolated.ps1` → la fila declaraba `:758`, `:766`, `:1142`, `:1151`; con ese regex EXACTO sobre `16aabdaee` solo matchea `:758` (el `update-ref` del commit y los dos rollbacks tienen texto entre `update-ref` y `$headBefore`, así que no matchean: la medición de la fila era aproximada). Al cerrar: `:773` (`commit-tree`) y `:1152` (rollback dentro de `Undo-CommitRef`, medido con `rg -n 'rollback \(\$Why\)'`); el orden commit→verify NO cambió.
- **Creado:** 2026-12-03
- **last-synced:** 2026-12-15T20:20
- **Estado:** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | todos los carriles que commitean: el helper es la única puerta de escritura de commits del repo (docs/dev/workflow/RULES.md §11); los prompts de pipeline lo invocan |
| Callees | plumbing de git (`commit-tree`, `update-ref`, `rev-parse`, `cat-file`, `hash-object`), índice compartido (`git reset --`), generador del índice de docs (`scripts/docs/gen-index.mjs`), checker de frontmatter (`dev-tools/check-staged-frontmatter.mjs`) |
| Implicaciones | Los exit codes existentes se mantienen (0/1/2/3/4/5/6/7/8/9); `5` ahora también cubre el rollback fallido de una expectativa (documentado como «restore itself failed»). El flujo del índice privado NO se toca: la verificación lee del object database. El camino de éxito no cambia. El rollback ahora re-refresca el índice COMPARTIDO acotado a los mismos paths (si no, quedaba describiendo el commit huérfano y un `git commit` desnudo de otro carril podía arrastrar el contenido rechazado). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `dev-tools/git-commit-isolated.ps1` (1224 L), `dev-tools/tests/git-commit-isolated.tests.ps1` (822 L), `docs/dev/tasks/FIND-926.md`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `dev-tools/check-staged-frontmatter.mjs`, `scripts/docs/gen-index.mjs`, `.githooks/pre-commit` (pre-commit del padre), hooks `prepare-commit-msg`/`commit-msg`/`post-commit` (avisados, no corridos)
- **Archivos que referencian a los editados (referencias entrantes):** `dev-tools/check-harness-contract.mjs` (`COMMIT_OK` matchea `git-commit-isolated`), `docs/dev/workflow/RULES.md` §11, `scripts/docs/lib.mjs` (regeneración del índice bajo el índice privado), los prompts de `.opencode/task-system/prompts/`, `AGENTS.md`
- **Veredicto impacto:** medio — el helper garantiza que no se pierdan commits; el cambio se limita al camino de fallo posterior al commit (mensajes + resultado del rollback) y a su test. Nada del camino de éxito ni del índice privado cambia.

## Contrato

"Con una expectativa imposible: `pwsh dev-tools/git-commit-isolated.ps1` sale **1**, `HEAD` **no se mueve** y no imprime `OK:`. Si el rollback no puede restaurar la ref: sale **5**, nombra el `HEAD` real y el comando manual, y **nunca** imprime «rolled back». `pwsh -NoProfile -File dev-tools/tests/git-commit-isolated.tests.ps1` pasa (147/147)."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Reordenar la verificación antes de `commit-tree`? | A: hacerlo (cierra la ventana de kill y el objeto huérfano; pero mueve ~150 L de funciones de verificación antes del bloque que crea commits, en el fichero que garantiza que no se pierdan commits) / B: no hacerlo (rollback verificado + mensaje honesto; mismo efecto observable salvo la ventana de kill) | B | ✅ decidido-por-evidencia: pre-mortem del plan («el reorder rompe el flujo de índice privado»), el contrato de la tarea solo exige (a)+(b) y el appetite es 1d. Queda como deuda declarada. |
| 2 | Exit code cuando el rollback falla | A: conservar la clase 1/7/8 (sugiere «commit creado, no reintentar», falso si HEAD sigue movido) / B: `5` (documentado: «restore itself failed», con HEAD real + comando manual) | B | ✅ decidido-por-evidencia: `5` ya existe para el restore fallido de FIND-778 y su semántica es la misma. |
| 3 | ¿Dónde vive la lógica del rollback? | A: duplicar el mensaje en las dos salidas / B: una función `Undo-CommitRef($Why)` usada por ambas | B | ✅ decidido-por-evidencia: un solo lugar decide qué se imprime; duplicado, el mensaje de una salida se arregla y el de la otra no. |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** los exit codes existentes conservan su número y clase (0 ok · 1 contenido · 2 sin commit · 3 refresh del índice compartido · 4 guards FIND-778 · 5 restore fallido · 6 commit ajeno/HEAD movido · 7 ambiguo · 8 expectativa no fiable · 9 fila ajena). El índice privado no se toca (`read-tree HEAD` → `add` → `write-tree`; la verificación lee del object database). Nunca `amend`, nunca reescritura de historia, nunca `push`. Una expectativa fallida no deja HEAD movido salvo que el CAS sea imposible: en ese caso se declara y se sale 5. El índice COMPARTIDO debe describir HEAD después del rollback: se re-refresca acotado a los paths del commit; si ese refresh falla se advierte con el comando exacto (no se cambia el exit code).
- **Comandos de verificación:** `pwsh -NoProfile -File dev-tools/tests/git-commit-isolated.tests.ps1` → exit 0, 147 PASS / 0 FAIL.
- **Deuda pendiente:** el reordenamiento canónico (verificar contra `$treePlanned` antes de `commit-tree`) y la ventana de kill entre `update-ref` y la verificación: un kill ahí deja el commit en la rama (el objeto queda huérfano solo si la verificación alcanza a fallar y el rollback gana).

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** negativo — se cierra la deuda del mensaje no medido y se desbloquean 10 assertions pre-existentes de 19/19b/19c/19d (el stub de frontmatter de los repos throwaway). El reorder sigue declarado como deuda con su razón (Spec #1).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | contrato de arriba + suite del helper | ✅ 147/147 |
| **Commit** | atómico, conventional con task ID, verificado por contenido con el propio helper | ✅ este mismo commit (el helper lo verifica por contenido) |
| **Release** | N/A (dev-tool del repo; no publica) | N/A justificado |

## Herramientas necesarias

- `pwsh` 7 (parser AST + suite de tests)
- `campaign_verify_cmd` (MCP) — devolvió `exitCode -1` sin salida (bug intermitente del server); la evidencia es la corrida por shell.

**Skills cargadas (SDP):** test-driven-development, systematic-debugging (pins de policy) · SDP v3 devolvió además campaign-executor, progreso, incremental-implementation, context-engineering, source-driven-development, doubt-driven-development (las cubre la base del rol y este prompt).

## Investigation Notes

- **Por qué el mensaje mentía:** el CAS `git update-ref HEAD $headBefore $newCommit` falla si HEAD ya no es `$newCommit` (un carril concurrente commiteó durante la verificación) o por lock/IO; el código viejo descartaba el exit con `2>$null` y luego imprimía «HEAD was rolled back» sin medir nada.
- **Por qué el shim del test 21 es determinista:** una función `git` definida en el launcher (Function > Application en la precedencia de PowerShell) intercepta SOLO `update-ref -m "rollback…"` y devuelve 1; todo lo demás pasa al git real. No depende de timing.
- **Por qué los escenarios 19\* estaban rojos en HEAD:** el helper valida el frontmatter de cada `docs/*.md` staged con `dev-tools/check-staged-frontmatter.mjs` relativo al cwd; un repo throwaway no tiene `dev-tools/`, node falla con MODULE_NOT_FOUND y el helper aborta con exit 2 antes del guard que el escenario mide. El stub es setup de test, no un check debilitado.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — el reorder se decidió (Spec #1) |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Steps

### Step 1 (ronda anterior, FIND-965) ✅
- Filas nuevas del Backlog sin `Medición:` se rechazan **antes** de `commit-tree` (`b15cd023f`). Probado con `FIND-999`.

### Step 2 (ronda anterior): rollback del `update-ref` ✅
- **Archivo:** `dev-tools/git-commit-isolated.ps1`
- **Acción:** en las dos salidas de fallo, `git update-ref -m "rollback…" HEAD $headBefore $newCommit` antes del `exit`. El commit queda **huérfano** (inocuo, `git gc` lo recoge) y la rama no lo gana.
- **Por qué así y no reordenando:** mover 230 líneas (con hooks en medio) antes de `commit-tree` es un cambio de plomería en el fichero que garantiza que no se pierdan commits; el rollback consigue el mismo efecto observable con un diff de 20 líneas.
- **Verificación real:** expectativa imposible sobre `release-plz.toml` → `FAILED: 1 expectation(s) unmet at ae776bcd2 (exit class 1)` + `HEAD was rolled back to e07ff10d7` + `HEAD despues: e07ff10d7 ✅ INTACTO`.

### Step 3 (esta ronda): el rollback se mide antes de contarlo ✅
- **Archivos:** `dev-tools/git-commit-isolated.ps1` (`Undo-CommitRef`, `:1151-1195`; las dos salidas la usan), `dev-tools/tests/git-commit-isolated.tests.ps1`.
- **Acción:** capturar `$LASTEXITCODE` del CAS, releer HEAD real e imprimir «HEAD was rolled back» solo con exit 0. Si falla: `ROLLBACK FAILED` + HEAD real + `git update-ref HEAD <headBefore> <newCommit>` (o el aviso de no forzar si HEAD es de otro carril) y exit 5. Si HEAD es irreconocible: se nombra y se da el comando de restauración.
- **Residual extra encontrado y cerrado:** el índice compartido se refresca ANTES de la verificación (`git reset -- <paths>` con HEAD = commit nuevo), así que tras el rollback seguía describiendo el commit huérfano y cualquier `git commit` desnudo de otro carril habría arrastrado el contenido rechazado (la clase FIND-753, al revés). `Undo-CommitRef` repite el refresh acotado a los mismos paths cuando la restauración ocurrió.
- **Verify:** escenario 21 (shim que rechaza el rollback) → exit 5, «ROLLBACK FAILED», sin «rolled back»; 20b → exit 1, HEAD sin mover, «rolled back» medido, índice compartido sin stagear el commit rechazado; suite completa 147/147. La assertion del índice se midió ROJA contra una variante del helper sin el refresh (`FIND780_HELPER` → 146 PASS / 1 FAIL, exactamente esa), no se dio por buena porque pasara.

## Dependencias
- `FIND-921`, `FIND-792` (rondas anteriores) — resueltas.
- Sin bloqueantes en esta wave.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente fresco). El pin del modelo del revisor falló por límite de uso → relanzado una vez con el modelo de la sesión (protocolo de fallback de AGENTS.md). Veredicto marcado como **review no independiente por modelo** (mismo modelo que el implementador): requiere segunda revisión con otro modelo o revisión humana antes de considerarse P2-01 plena (Regla 4 del protocolo de fallback).
- **Premisa (H-07):** CONFIRMADA por el revisor (no por el implementador): contra el helper de `HEAD` (`16aabdaee`) la suite da 142 PASS / 5 FAIL, entre ellos `never claims the branch was restored` y `exit 5 = the restore itself failed (got 1)` — el defecto que la fila declara.
- **Enfoque:** aprobado. Alternativas evaluadas: reorder vs rollback medido (el reorder queda deuda declarada), exit 5 vs conservar 1/7/8 (5 es correcto: «restore itself failed»), función única vs mensaje duplicado (función).
- **Cómo se probó:** el revisor re-ejecutó la suite completa (147 PASS / 0 FAIL, exit 0) y exportó `HEAD` a temp vía `FIND780_HELPER` para probar que los escenarios nuevos fallan contra el helper viejo.
- **Ronda 1 (veredicto):** ❌ CHANGES-REQUIRED — sin defecto bloqueante en el código; cambios requeridos de registro: (1) contar 146→147, (2) documentar el refresh del índice compartido, (3) poblar `Review`, (4) commitear la ronda con el helper. Opcionales aplicados después: no afirmar «rolled back» si HEAD volvió a moverse tras el CAS; refrescar el índice también cuando HEAD quedó en un commit ajeno.
- **Ronda 2 (veredicto):** ✅ APPROVE — contrato verificado (147/147, exit 0), premisa H-07 reproducida (`:773`/`:1152`), delta de `Undo-CommitRef` sin caminos que mientan; nits no bloqueantes (mensaje contradictorio en la rama de ref borrada, «huérfano» inferido, tests opcionales de carreras).
- **Ronda 3 (bendición del delta de nits):** ✅ APPROVE sobre el hash final `BA03B3D8…` (helper) / `EAC821…` (tests): se corrigieron los dos nits de redacción; los tests de carreras quedan como opcionales no hechos (lógica de mensajes/índice, no de datos).
- **Independencia:** el review es independiente en CONTEXTO (sesión de subagente distinta), no en modelo (misma familia por el fallback). La segunda revisión con otro modelo o humana sigue pendiente y no la puede resolver el implementador.

## Notas

- El reorder no se hizo: el contrato de la tarea es (a) mensaje honesto + (b) test negativo; (c) es explícitamente opcional. Con el rollback verificado el efecto observable es el mismo salvo la ventana de kill, que queda declarada en Deuda.
- Los escenarios 19\* estaban rojos en HEAD por un motivo ajeno al rollback (stub de frontmatter faltante); se arreglaron porque el mismo fichero está en la zona exclusiva y el DoD exige la suite verde.
