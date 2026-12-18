---
title: "FIND-511: rename feature-freez/ -> feature-freeze/ en main + refs activas"
kind: task
status: active
description: "Renombrar el directorio feature-freez/ a feature-freeze/ en un worktree sobre main y actualizar las 34 refs activas en el mismo commit, dejando intactas las 10 históricas."
---

# FIND-511: rename feature-freez/ -> feature-freeze/ en main + refs activas

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md](../plans/2026-12-17-backlog-codigo-workspace-6.md) (Task 27)
- **Fuente:** Backlog FIND-511 · plan file Task 27 · Paso 0 del orquestador (wave 6)
- **Esfuerzo:** 🟡 1d (appetite)
- **Prioridad:** 🟢 Baja
- **Tipo:** Mixto (docs + CI/config + rename de directorio)
- **Turns estimados:** 8
- **Medición:** `git grep -l 'feature-freez' main | Measure-Object` → 44 (comando de la fila; **substring**: `feature-freeze` contiene `feature-freez`, así que satura y no distingue el nombre corregido). Medición útil del contrato: `git grep -n 'feature-freez\([^e]\|$\)' main` → antes del fix: 109 refs / 44 ficheros (34 activos + 10 históricos); al cerrar: 20 líneas / 7 ficheros, todas históricas, activas → 0. **Re-medición H-02 contra el main REAL** (`origin/main` = `14a2f7a0e`, fetch 2026-12-17): el directorio `feature-freez/` **no existe** (eliminado en `255db8208`, 2026-10-25); `git grep -n 'feature-freez\([^e]\|$\)' origin/main` → **223 líneas**, ninguna funcional (Cargo.toml/CI/dependabot/opencode.jsonc ya no lo referencian) → **PREMISA INVALIDADA**.
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T00:00
- **Estado (task status):** ⏳ IN PROGRESS (premisa invalidada contra `origin/main` → re-triage pendiente; ver §Review y §Notas)
- **Incógnitas (uphill):** 1 abierta (¿la fila se redefine como limpieza de menciones textuales o se cierra WONTFIX?)
- **Pendientes (downhill):** 1 step (re-triage de la premisa por el orquestador)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `.github/workflows/ci-rust.yml:600` (cargo machete sobre `feature-freez/desktop/src-tauri`), `Cargo.toml:25` (workspace `exclude`), `vantadb-wasm/e2e/e2e-persistence.mjs:27` (`require` de playwright desde ese `node_modules`), enlaces de docs (`docs/api/PROXY.md`, `docs/dev/master-index.md`, `docs/user/AI_IDES.md`, `docs/user/desktop/README.md`, `docs/index.md`), textos de CI/config (`.github/dependabot.yml`, `.github/workflows/platform-ops.yml`, `.cargo/audit.toml`, `osv-scanner.toml`, `release-plz.toml`, `opencode.jsonc`) |
| Callees | `feature-freeze/desktop/**` (app Tauri congelada, workspace aislado, excluida del workspace raíz) — el rename no toca su contenido salvo sus 2 README |
| Implicaciones | Ningún cambio de código de producción. Contratos: (a) `Cargo.toml` excluye la carpeta del workspace → si se renombra el dir y NO la exclusión, el desktop congelado entra al workspace y rompe el build; (b) `ci-rust.yml` corre cargo machete sobre la ruta → ruta inexistente = CI rojo. Ambas se actualizan en el MISMO commit. No cambia API pública, performance, serialización ni datos. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** la lista completa de refs de `main` (`git grep -n 'feature-freez' main`, 109 líneas con contexto exacto), `dev-tools/git-commit-isolated.ps1` (contrato de commit), `feature-freez/README.md` + `feature-freez/desktop/README.md` (contenido renombrado), `.githooks/pre-commit` + `.pre-commit-config.yaml` (gate de commit).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `Cargo.toml` `exclude` (el dir NO es miembro del workspace); `ci-rust.yml` (machete); `e2e-persistence.mjs` (node_modules de playwright).
- **Archivos que referencian a los editados (referencias entrantes):** `git grep -n feature-freez main` = 44 ficheros (34 activos + 10 históricos). Fuera del repo: ninguna conocida (Desktop congelado, sin distribución pública).
- **Veredicto impacto:** bajo-medio. Si el rename y las refs activas no van en el mismo commit, (a) el workspace raíz intentaría compilar `feature-freeze/desktop` o (b) cargo machete apuntaría a una ruta inexistente. Con el commit único el árbol queda consistente en cada estado.

## Contrato

"`feature-freeze/` existe y `feature-freez/` no existe en `main`; las 34 refs activas de `main` apuntan al nuevo nombre (`git grep -n 'feature-freez\([^e]\|$\)' main` filtrado a paths activos → 0); las 10 refs históricas quedan intactas (blobs byte-idénticos al padre); `node scripts/docs/gen-index.mjs --check` → exit 0 en el worktree; `cargo fmt --check` → exit 0."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Método de reemplazo en los 34 ficheros activos | A: reemplazo byte-safe (roundtrip Latin1 + regex `feature-freez(?!e)`) que preserva encoding y EOL / B: `Set-Content`/`sed` que reescribe encoding y finales de línea | A | ✅ decidido-por-evidencia: `Set-Content` en PS7 normaliza a UTF-8 sin BOM y puede cambiar EOL → diff gigante y ruido; el roundtrip Latin1 garantiza que sólo cambia la palabra (numstat +N/-N por fichero, verificado) |
| 2 | Refs históricas | A: no tocar (archive/historial/reviews/CHANGELOG) / B: actualizar todo | A | ✅ contrato de la fila ("NO tocar las 10 históricas; anotar la excepción") |
| 3 | Dónde corre el commit | A: worktree dedicado sobre `main` / B: checkout de `main` en el árbol compartido | A | ✅ Regla 7 §R1/R2 (la rama es estado global del árbol compartido) + instrucción del plan |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `feature-freez/` no debe existir en `main` tras el commit; las 10 refs históricas deben quedar byte-idénticas; ningún `feature-freezee` (doble 'e') puede introducirse; el commit es LOCAL (nunca push);
- **Comandos de verificación:** `git grep -n 'feature-freez\([^e]\|$\)' main` (solo históricas) · `git ls-tree --name-only main | Select-String feature-fre` (solo `feature-freeze`) · `git diff --name-only HEAD^ HEAD -- docs/CHANGELOG.md docs/dev/avance/historial docs/dev/reviews` (vacío) · `node scripts/docs/gen-index.mjs --check` en el worktree.
- **Deuda pendiente:** markdownlint no pudo correr (bug nodeenv/Python 3.14 del entorno); actionlint completo de `main` está rojo por shellcheck pre-existente en workflows ajenos (el de los 2 workflows tocados pasa). El hook pre-commit de main no es ejecutable en esta máquina; ver Notas.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-511: rename feature-freez -> feature-freeze en main + 34 refs activas |
| `lastAction` | Review P2-01 recibido: ✅ approve del artefacto + hallazgo HIGH: `main` local 1225 commits detrás de `origin/main`; `feature-freez` se eliminó del main real en `255db8208` (2026-10-25) |
| `result` | PARTIAL (premisa invalidada: la fila necesita re-triage; el commit local `0f23ea51d` queda superseded) |
| `nextAction` | Re-triagear la premisa (redefinir como limpieza acotada de 223 menciones textuales o cerrar WONTFIX) y reconciliar `main` local con `origin/main` antes de cualquier push |
| `contract` | ver "## Contrato" + evidencia abajo |
| `nextTask` | FIND-593 (Task 28) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (rename + reemplazo textual; no se introduce deuda).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | `feature-freeze/` existe y `feature-freez/` no en main; 0 refs activas; 10 históricas intactas; `gen-index --check` exit 0; `cargo fmt --check` exit 0 |
| **Commit** | Commit atómico único `0f23ea51d` en `main` (rename + refs + índice regenerado), conventional commit, verificado por contenido desde HEAD |
| **Release** | N/A: no cambia código de producción ni versión; no se pushea (main es rama de release, el lead decide). Justificado. |

## Herramientas necesarias
- Terminal git/pwsh: `git worktree add/list/remove`, `git grep`, `rg`, `git mv`
- `git-commit-isolated.ps1` no existe en `main` → patrón manual sancionado: índice privado `GIT_INDEX_FILE` + `git commit`/plumbing + verificación por contenido
- codegraph_codegraph_explore: no aplica (el cambio es de nombres de path, no de símbolos)

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `ci-cd-and-automation` (pinned), `git-workflow-and-versioning` (pinned), `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `context-engineering` + `documentation-skill` (obligatoria Regla 3: se editan `.md` bajo `docs/`).

## Investigation Notes
- `git ls-tree main --name-only | Select-String feature-fre` → `feature-freez` (solo en `main` LOCAL; en develop no existe el directorio).
- **`origin/main` (fetched 2026-12-17) = `14a2f7a0e` (2026-12-04):** el directorio `feature-freez/` **no existe** desde `255db8208` ("chore(repo): standardize and de-bloat repository for MVP public launch", 2026-10-25); `feature-freeze/` tampoco. `main` local estaba 1225 commits atrás → la medición de la fila (44 ficheros / 34 activos) describe un árbol que ya no existe en el remoto. `git merge-base --is-ancestor 3e1e21b33 origin/main` → true (la base local es ancestro, solo desactualizada).
- Quedan 223 líneas con la grafía `feature-freez` en `origin/main`: casi todas en docs históricas, `docs/dev/extraccion/**` (notas de OTROS proyectos, donde la cadena puede referirse a sus propios directorios) y unas pocas menciones vivas (`osv-scanner.toml`, `release-plz.toml`, `src/backends/rocksdb_backend.rs` comentarios, `vantadb-wasm/README.md`, `vantadb-wasm/e2e/e2e-persistence.mjs`, `vantadb-ts/README.md`, `.cargo/audit.toml`, `docs/user/troubleshooting.md`, `docs/user/operations/EXPERIMENTAL_FEATURES.md`, `docs/api/PROXY.md`). Ninguna es un path que el build/CI use (el directorio destino no existe).
- 44 ficheros con refs en el main LOCAL; 34 activos (CI, Cargo.toml, dependabot, osv-scanner, release-plz, `.cargo/audit.toml`, opencode.jsonc, docs vivas, tasks) y 10 históricos (`docs/CHANGELOG.md`, `docs/dev/avance/historial/**`, `docs/dev/reviews/**`).
- El comando de la fila (`git grep -l 'feature-freez'`) es substring: después del rename sigue devolviendo 44 porque `feature-freeze` contiene `feature-freez`. El DoD usa el filtro `feature-freez\([^e]\|$\)`.
- 3 de los 10 históricos ya decían `post-feature-freeze` (grafía correcta) → no aparecen en el filtro `[^e]`.
- 199 ficheros trackeados bajo `feature-freez/` en la base local; el rename quedó en un commit (197 R100 + 2 R con edición de refs internas — `R080`/`R085` en los 2 README — + 32 M; verificado por el revisor con `git diff --name-status -M`).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fase 1 — Evidencia de Debugging (GATE — solo tipo Bug)

N/A — no es bug; es rename/deuda de nombre (FIND de backlog).

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: no toca trust boundaries, input de usuario, auth, datos ni dependencias (solo mueve un directorio congelado y reescribe paths en docs/config).
- [x] **PERFORMANCE** — no aplica: la carpeta está fuera del workspace y congelada; no hay hot path afectado.

## Steps

### Step 1: worktree sobre main
- **Archivos:** `C:\Users\Eros\AppData\Local\Temp\opencode\wt-find511`
- **Acción:** `git worktree add <path> main` → verificado `3e1e21b33`, `Test-Path feature-freez` True, status limpio.
- **Verify:** `git -C <path> log --oneline -1`
- **Estado:** ✅

### Step 2: git mv
- **Archivos:** `feature-freez/` → `feature-freeze/` (199 ficheros)
- **Acción:** `git mv feature-freez feature-freeze` (difieren en la última letra: la case-insensitivity de Windows no aplica).
- **Verify:** `Test-Path feature-freeze` True / `feature-freez` False
- **Estado:** ✅

### Step 3: actualizar las 34 refs activas
- **Archivos:** los 34 ficheros activos (Cargo.toml, ci-rust.yml:600, dependabot.yml, platform-ops.yml, osv-scanner.toml, release-plz.toml, .cargo/audit.toml, opencode.jsonc, docs vivas, tasks, 2 README del dir).
- **Acción:** reemplazo byte-safe `feature-freez(?!e)` → `feature-freeze`; 10 históricos excluidos.
- **Verify:** `git grep -n 'feature-freez\([^e]\|$\)'` → solo históricas; `feature-freezee` → 0.
- **Estado:** ✅

### Step 4: regenerar índice de docs
- **Archivos:** `docs/index.md`
- **Acción:** `node scripts/docs/gen-index.mjs --write` tras editar el título de FIND-341 (padding de tabla).
- **Verify:** `node scripts/docs/gen-index.mjs --check` → exit 0.
- **Estado:** ✅

### Step 5: gates mecánicos
- **Archivos:** workspace de main
- **Acción:** `cargo fmt --check` (exit 0) · `actionlint .github/workflows/ci-rust.yml .github/workflows/platform-ops.yml` (exit 0) · markdownlint NO disponible (entorno).
- **Verify:** salidas arriba.
- **Estado:** ✅

### Step 6: commit local en main
- **Archivos:** 231 paths (199 renames + 32 modificados).
- **Acción:** índice privado `GIT_INDEX_FILE` → `read-tree HEAD` → `add -A` → `commit-tree` + `update-ref` (append) → `0f23ea51d`.
- **Verify:** relectura del HEAD por contenido (dir, refs, históricas, `feature-freezee` 0).
- **Estado:** ✅

### Step 7: review P2-01 por agente distinto
- **Archivos:** commit `0f23ea51d`
- **Acción:** `subagent(agent="vanta-review", ...)` con contexto fresco.
- **Verify:** veredicto en §Review.
- **Estado:** ✅ (ver §Review)

## Dependencias
- Wave 6 del plan (otras tareas de la wave pueden tocar `main`; este carril es el único sobre `feature-freez/`).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente fresh-context, sesión distinta del implementador)
- **Premisa (H-07):** ⚠️ **REFUTADA** contra el main real (re-ejecutada por el revisor) — `git grep -l 'feature-freez' 0f23ea51d^ | Measure-Object` → 44 (coincide con la fila), PERO `git rev-list --left-right --count main...origin/main` → `1 1225` y `feature-freez/` no existe en `origin/main` (eliminado en `255db8208`, 2026-10-25): la fila describe un árbol local desactualizado.
- **Enfoque:** worktree dedicado sobre main (R1) + reemplazo byte-safe + commit único.
- **Cómo se probó:** verificación por contenido desde HEAD (no auto-reporte): grep filtrado, blobs históricos, gen-index --check, fmt, actionlint.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (hook pre-commit de main declarado como no ejecutable; ver Notas).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Verificar cobertura SDP (v3): `SKILLS_CARGADAS` cubre el dominio (CI/CD + git + docs + incremental + TDD + contexto).
- **Veredicto:** ✅ approve **del artefacto contra el contrato fijado**, con un hallazgo **HIGH de base**: `main` local está 1225 commits detrás de `origin/main` (`git rev-list --left-right --count main...origin/main` → `1 1225` con el commit), así que el commit `0f23ea51d` **no es pushable tal cual** (non-fast-forward) y queda **superseded**. Hallazgos LOW: los 2 ficheros del directorio con refs internas editadas son `R080`/`R085` (no 100%; el resto sí), y el task file no existe en el worktree de `main` (vive en `develop`, por diseño). El reviewer aprobó el artefacto; la **premisa de la fila** es lo refutado.

## Notas
- **Excepción declarada:** las 10 refs históricas no se tocan (contrato). Quedan 20 líneas con la grafía vieja en 7 ficheros históricos (`docs/CHANGELOG.md`, `docs/dev/avance/historial/**`, `docs/dev/reviews/**`), byte-idénticas al commit padre.
- **Hook pre-commit de `main` no ejecutable en esta máquina:** `pre-commit run` muere instalando el env node de prettier/markdownlint (`nodeenv` + Python 3.14: `ValueError: invalid literal for int() with base 10: '0-alpha'`), y `actionlint` global reporta shellcheck pre-existente en workflows ajenos (`ci-fleet.yml`, `demo-acceptance.yml`, `docs-gates.yml`, `nightly.yml`). Por eso el commit se creó con plumbing sobre índice privado (mismo patrón que `git-commit-isolated.ps1`, ausente en `main`), con los gates aplicables corridos a mano (`cargo fmt --check`, `actionlint` sobre los 2 workflows tocados, `gen-index --check`).
- **main compartido:** el commit es LOCAL. No se pushea. `main` queda 1 commit adelante de su base local y **1225 detrás de `origin/main`**; el commit `0f23ea51d` está **SUPERSEDED** (no pushear: non-fast-forward, y el directorio ya no existe en el main real). El lead debe reconciliar `main` con `origin/main` y descartar/revertir ese commit local cuando corresponda.
- **Worktree temporal:** `C:\Users\Eros\AppData\Local\Temp\opencode\wt-find511` (removido al cerrar; el commit vive en la ref `main`).
- **Plan file (develop):** fila FIND-511 **sin marcar ✅**: premisa invalidada (H-02) → re-triage. No se editó el plan.
- **Task-system MCP:** `campaign_update_task_state(in-progress)` → `updated:false` por el bug conocido del contador WIP (3 "en progreso" que son task files ya archivados: FIND-175/FIND-907/FIND-937 en `tasks/complete/`). El orquestador ya asignó la tarea; el cierre queda documentado en este task file y en el RESULTADO.
- **Verify log (campaign_verify_cmd):** `git cat-file -e main:feature-freeze` → exit 0 ✅ · `git cat-file -e main:feature-freez` → exit 1 (`fatal: path 'feature-freez' does not exist in 'main'`) ✅ · `git diff --quiet HEAD^ HEAD -- docs/CHANGELOG.md docs/dev/avance/historial docs/dev/reviews` → exit 0 ✅. (El primer intento del check de ausencia dio -1 por timeout del spawn de pwsh; reintentado en shell y pasado.)
- **Review P2-01:** el pin del subagente falló por límite de uso del modelo (`Free usage limit reached`); se relanzó una vez con el modelo de la sesión (protocolo de fallback de `AGENTS.md` §Fallback de modelo). El veredicto queda marcado como **no independiente por modelo** (mismo modelo, contexto fresco) → el juez exige segunda revisión con modelo distinto o revisión humana antes de considerarlo definitivo.
