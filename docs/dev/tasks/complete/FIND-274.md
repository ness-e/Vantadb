---
title: "FIND-274: task files completed en la raíz, duplicados e IDs reusados"
kind: task
status: completed
description: "Guard del harness contra task files completed en la raíz, basenames duplicados entre raíz/complete/closed e ID reusado; normaliza 233 completed, 8 duplicados y 2 IDs reusados."
tags: [harness, task-system, docs]
---

# FIND-274: task files completed en la raíz, duplicados e IDs reusados

## Metadata
- **Plan file:** docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md (Task 2, wave 0)
- **Fuente:** plan file task 2 / Backlog fila `FIND-274` (re-definida por Paso 0)
- **Esfuerzo:** 🟢 1-2h
- **Prioridad:** 🟢 Baja
- **Tipo:** Mixto (dev-tools `.mjs` + `docs/dev/tasks/**` + docs generados)
- **Turns estimados:** 5-10
- **Medición:** `(Get-ChildItem docs/dev/tasks -File | ? { Select-String -LiteralPath $_.FullName -Pattern '^status:\s*completed' -Quiet }).Count` → `233` (el comando de la fila, `Select-String $_`, pasa el path como PATRÓN regex y revienta con `Invalid pattern ... \U` en paths con `\U`; con `-LiteralPath` mide lo que la fila afirma: 233 de 350 en raíz). Duplicados raíz∩complete → `8`; IDs reusados raíz∩closed con contenido distinto → `2` (`FIND-98`, `FIND-343`).
- **Creado:** 2026-12-16T10:57
- **last-synced:** 2026-12-16T10:57
- **Estado (task status):** ✅ COMPLETED (guard verde, árbol normalizado, colateral reapuntado; review r1 registrado)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `.opencode/.githooks/pre-commit` (corre `check-harness-contract.mjs --root ..`), `dev-tools/readiness.ps1`, CI/harness gates; resolvers de `docs/dev/tasks/<ID>.md` en `campaign-server.mjs:150` (raíz + complete/ + closed/) y `AGENTS.md` Path Resolution |
| Callees | árbol `docs/dev/tasks/{,complete,closed}/`, `docs/index.md` + `llms.txt` (generados desde frontmatter por `gen-index.mjs`), `docs/dev/plans/*` (referencias históricas) |
| Implicaciones | Mover no rompe resolvers (fallback documentado raíz → complete → closed). Renombrar un ID sí rompe grep por ID (aceptado por contrato). `docs/index.md` queda stale si no se regenera: el helper de commit lo regenera cuando el staged set toca `docs/dev/tasks/**` (VANTA_INDEX_ONLY_TRACKED). No hay código Rust ni API pública afectada. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `dev-tools/check-harness-contract.mjs` (3030 líneas), `.opencode/references/clean-code-clean-architecture.md` (Apéndice V), `.opencode/references/definition-of-done.md`, `.opencode/references/task-system.md`, `.opencode/references/agent-skills-selection.md`, `.opencode/skills/progreso/SKILL.md` (§D2), `.githooks/pre-commit` (301 líneas), `dev-tools/check-closure.ps1` (parcial: contrato de `-Diff -Paths`), `dev-tools/git-commit-isolated.ps1` (contrato: `-Paths` → `git add`, DOC INDEX).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `check-harness-contract.mjs` importa solo builtins de Node (`fs`, `os`, `path`, `url`, `child_process`); no importa nada del repo.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "check-harness-contract"` → hooks pre-commit del padre y de `.opencode/.githooks/pre-commit`, `dev-tools/readiness.ps1`, `docs/dev/operations/CI_POLICY.md`, `docs/dev/workflow/RULES.md`, `AGENTS.md` (`.opencode/`). Ninguno depende de la forma interna: todos lo invocan como proceso (`node dev-tools/check-harness-contract.mjs --root .`) y leen el exit code.
- **Veredicto impacto:** medio-bajo — el script es un gate de proceso cuyo contrato es el exit code; se agrega un check puro + fixtures sin cambiar la CLI existente (`--root`, `--plan`, `--verbose`, `--rows`, `--self-test` siguen iguales). El movimiento de 240 archivos de datos tiene el fallback de resolvers a favor y solo git conserva el contenido eliminado.

## Contrato

"`node dev-tools/check-harness-contract.mjs --root .` sale 0 con el nuevo check `task-tree (FIND-274)` activo (raíz sin `status: completed`, 0 basenames duplicados entre raíz/complete/closed, 0 IDs reusados) y `node dev-tools/check-harness-contract.mjs --self-test` pasa todos los fixtures; `docs/index.md` queda regenerado y `node scripts/docs/check-links.mjs` sale 0 (baseline en HEAD al abrir: 1 roto). `node scripts/docs/check-docs.mjs` conserva su baseline ajeno (1: `docs/dev/tasks/FIND-193.md` sin frontmatter, otro carril)."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Qué cuenta como "completed" | (A) frontmatter `^status:` (campo máquina) / (B) cualquier mención en el cuerpo | A | ✅ decidido-por-evidencia: ambas fórmulas miden 233 hoy, y A deja fuera a propósito `FIND-937.md` (frontmatter `active`, cuerpo COMPLETED, referenciado por el plan activo). El guard juzga frontmatter si existe; sin frontmatter cae al archivo entero (ceiling declarado). |
| 2 | Pares de ubicaciones juzgados | (A) solo raíz∩complete y raíz∩closed / (B) los tres pares | B | ✅ contrato literal: "basenames duplicados entre raíz/complete/closed" incluye complete∩closed; hoy mide 0 y no cuesta nada cubrirlo. |
| 3 | Identidad vs reuso de ID | (A) un solo check "duplicado" / (B) diferenciar idéntico (duplicado) vs distinto (ID reusado) | B | ✅ el mensaje es la salida del guard: "borrá el duplicado" y "renombrá el reusado" son acciones distintas. Se compara contenido exacto. |
| 4 | Allowlist de la regla raíz-completed | (A) constante en el script / (B) flag CLI / (C) env var | B+C | ✅ decidido-por-evidencia: el hook invoca el script sin args, así que un flag solo no llega; `HARNESS_TASK_ALLOW` es el escape real desde un hook y `--task-allow` el explícito. La constante se descartó: una lista hardcodeada envejece. |
| 5 | Nombres de desambiguación | (A) prefijo `W4-FIND-98.md` / (B) sufijo `FIND-98-workspace-4.md` | B | ✅ convención medida en el repo: `FIND-756-impl.md`, `MEM-73-nightly.md`, `FIND-110-spec.md`, `DESKTOP-40-slice2.md`. El sufijo conserva el ID como prefijo greppable (`FIND-98*`). |
| 6 | Qué copia se renombra | (A) la nueva (raíz, mtime 2026-11-26/27) / (B) la vieja (closed, 2026-10-24) | A | ✅ instrucción del plan ("renombrar el nuevo") y la copia nueva es la que colisiona con la historia archivada. |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) ningún task file se pierde: cada basename vivía en ≥2 sitios y cada movimiento deja el contenido en el destino (verificado por blob de git antes y después); (2) los resolvers `tasks/<ID>.md` (raíz → complete → closed) siguen encontrando todo ID vivo; (3) el guard nunca bloquea un commit legítimo sin escape declarado (allowlist por flag/env, nombrada en el mensaje de fallo); (4) `check-harness-contract.mjs` sigue saliendo 0 en un árbol limpio.
- **Comandos de verificación:** `node dev-tools/check-harness-contract.mjs --root .` (0) · `node dev-tools/check-harness-contract.mjs --self-test` (N/N fixtures) · `node scripts/docs/check-links.mjs` (0; baseline al abrir 1) · `node scripts/docs/check-docs.mjs` (≤ baseline 1: solo `FIND-193.md`, otro carril) · `pwsh scripts/validate-docs-coverage.ps1` (baseline pre-existente 1: métodos Rust + espejo de skills, ajenos).
- **Deuda pendiente:** las referencias históricas a los basenames movidos dentro de otros task files (`docs/dev/tasks/FIND-754.md` cita `FIND-98.md`) quedan como prosa histórica, no se reescriben; los task files sin frontmatter no los juzga la regla de completed (declarado).

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-274: task files completed en la raíz, duplicados e IDs reusados` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | Siguiente tarea del plan file |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda. El cambio paga deuda existente (233 contratos stale en raíz + 8 duplicados + 2 ID reusados) y agrega un guard que impide su reintroducción; el guard no agrega deuda nueva (ceiling declarado en el docstring del check).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable: guard verde (`node dev-tools/check-harness-contract.mjs --root .` → 0) + `--self-test` verde + árbol de tasks normalizado |
| **Commit** | Commit local atómico vía `dev-tools/git-commit-isolated.ps1`, conventional commit `docs: FIND-274 …`, diff acotado a la zona exclusiva + `docs/index.md` generado |
| **Release** | N/A — cambio de tooling/docs, sin superficie publicada; justificado en Notas |

## Herramientas necesarias
- Terminal Node (`node dev-tools/check-harness-contract.mjs`, `node scripts/docs/*.mjs`)
- `git ls-tree` / `git hash-object` (verificar refs antes de mover)
- codegraph_codegraph_explore (blast radius)

**Skills cargadas (SDP):** `campaign-executor` (base del task-system: formato de plan/task, estados), `progreso` (convención de archivado D2 y registro en avance), `writing-guidelines` (prosa del task file), `writing-plans` (steps verificables), `incremental-implementation` (guard → cleanup en slices verdes), `test-driven-development` (fixtures del self-test como RED→GREEN), `context-engineering` (jerarquía Rules→Spec→Source→Error), `source-driven-development` (verificación contra el contrato real del script, leído completo).

## Investigation Notes

- El comando `Medición:` de la fila del plan está mal formado: `Select-String $_` interpreta el `FileInfo` como PATRÓN. Corrido con `-LiteralPath $_.FullName` mide 233/350.
- `git ls-tree` de los 10 pares: los 8 duplicados tienen el MISMO blob en raíz y complete/ (idénticos byte a byte en HEAD, no solo en worktree); `FIND-98` y `FIND-343` tienen blobs DISTINTOS raíz vs closed (ID reusado, contenido distinto).
- De los 8 duplicados de raíz, solo `FIND-941` está `status: completed`; los otros 7 no serían movidos por la regla de completed (1055/1103/470/759 sin status, 1062 in-progress, 211 active, 943 active) → se borran por la regla de duplicado, no por la de completed.
- `docs/index.md` tiene 631 links markdown a task files: mover sin regenerar rompe el budget de `check-links.mjs` (0). El helper de commit regenera el índice cuando el staged set toca `docs/dev/tasks/**` (contrato leído en `git-commit-isolated.ps1:154-163,530-569`).
- `check-closure.ps1 -Diff` solo juzga task files de la RAÍZ (complete/closed son archivo histórico, `:125`) y salta los terminales: `FIND-343.md` tiene `**Estado:** ✅ COMPLETED` en el cuerpo (`:15`), así que renombrarlo no lo vuelve orfano.
- `check-links.mjs` no mira archived trees por default (`--all`), así que los links históricos de plans archivados no cuentan; el único roto del baseline es de `docs/index.md` stale y la regeneración lo puede retirar.
- **Contenido preservado (medido):** los 2 IDs reusados conservan su blob al renombrar: `FIND-98` `ab537a6a3b` → `complete/FIND-98-workspace-4.md` `ab537a6a3b`; `FIND-343` `91a009a4c0` → `FIND-343-workspace-4.md` `91a009a4c0`. Los 8 duplicados tenían blob idéntico en complete/ antes de borrar la copia de raíz.
- **`check-docs.mjs`:** tras el movimiento queda exit 1 SOLO por `docs/dev/tasks/FIND-193.md` (missing frontmatter, task file de OTRO carril creado durante la ventana; fuera de mi zona, no se toca). Mi task file lleva frontmatter.
- **`validate-docs-coverage.ps1`:** exit 1 pre-existente y ajeno: reporta métodos Rust sin documentar y drift del espejo de skills (`FIND-83`) — no toca `docs/dev/tasks/` ni `dev-tools/` y mi cambio no agrega API pública.
- **`docs/index.md`/`llms.txt`:** otro carril los devolvió a HEAD (hash idéntico) durante la ventana; su regeneración ocurre dentro del commit aislado (`VANTA_INDEX_ONLY_TRACKED`) y se verifica post-commit con `check-links`.
- **Chronología de `check-links` (medida):** al abrir 1 roto (índice stale) → tras regenerar el índice 0 → post-commit `f33d231e0`: 46 rotos. Los 46 son links markdown relativos (`../../tasks/<ID>.md`) en 12 docs a task files que ahora viven en `complete/`; solo se volvieron visibles cuando el movimiento entró al índice/HEAD. Se reapuntaron los 46 (0 skips) → 0 roto.
- **Gate `check-staged-frontmatter`:** el primer intento de commit fue rechazado con 68 problemas porque juzgaba `**Estado:**` de task files ARCHIVADOS re-stageados por el movimiento. Fix de raíz: acotar la regla a los vivos (raíz) + fixture; re-medido 9/9 y el set staged exacto (234 docs) exit 0.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% (guard, árbol normalizado, colateral reapuntado y commit de cierre) |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: no toca trust boundaries de producto, auth, FFI ni red; el guard lee archivos locales del repo y su allowlist es una lista de nombres de archivo (sin evaluación de código). El movimiento de archivos no cambia permisos ni contenido.
- [x] **PERFORMANCE** — no aplica: el check nuevo es O(files) sobre ~630 task files (lecturas locales, una vez por invocación del gate) dentro de un script que ya recorre el workspace en ~17 s; no hay hot path de producto. Se evita leer contenido completo para la regla de duplicado (se compara solo entre basenames que existen en 2+ ubicaciones).

## Steps

### Step 1: Guard puro + wiring del check
- **Archivos:** `dev-tools/check-harness-contract.mjs`
- **Acción:** agregar `taskStatus(text)` (frontmatter si existe, fallback archivo entero), `taskFileViolations(dir, allow)` (regla 1: completed en raíz con allowlist; reglas 2-3: basename en 2+ ubicaciones → duplicado si idéntico, ID reusado si distinto) y `checkTaskFiles()` registrado en `CHECKS` como `task-tree (FIND-274)`; allowlist `--task-allow` + `HARNESS_TASK_ALLOW`, nombrada en el mensaje de fallo.
- **Verify:** `node dev-tools/check-harness-contract.mjs --root .` → FALLA nombrando 233 raíz-completed + 8 duplicados + 2 reusados (RED esperado antes de limpiar).
- **Resultado:** RED medido: `FAIL task-tree (FIND-274)` · `243 harness-contract violation(s)` · exit 1 · desglose 233 + 8 + 2 exacto.
- **Estado step:** ✅ DONE

### Step 2: Fixtures del self-test
- **Archivos:** `dev-tools/check-harness-contract.mjs` (`runSelfTest`)
- **Acción:** árboles temporales: completed en raíz falla; completed allowlisted pasa; raíz∩complete idéntico falla como duplicado; raíz∩closed distinto falla como ID reusado; complete∩closed idéntico falla; árbol limpio pasa; `status: completed` solo en cuerpo (frontmatter active) no se juzga; archivo no-`.md` ignorado.
- **Verify:** `node dev-tools/check-harness-contract.mjs --self-test` → todos los fixtures nuevos en `ok` y el total N/N.
- **Resultado:** 8 fixtures nuevos `ok`; total medido `129/129 self-test fixtures passed` (121 fixtures en HEAD + 8 nuevas).
- **Estado step:** ✅ DONE

### Step 3: Normalizar el árbol de tasks (lote verificado)
- **Archivos:** `docs/dev/tasks/**` (232 movidos, 8 borrados, 2 renombrados)
- **Acción:** (a) borrar los 8 duplicados de raíz (blob idéntico al de complete/ verificado con `git ls-tree`); (b) renombrar `FIND-98.md` → `FIND-98-workspace-4.md` y moverlo a `complete/`; renombrar `FIND-343.md` → `FIND-343-workspace-4.md` (queda en raíz, es in-progress); (c) mover a `complete/` los restantes 232 task files de raíz con `status: completed`.
- **Verify:** `node dev-tools/check-harness-contract.mjs --root .` → 0 violaciones del check `task-tree`; conteos: raíz 350 → 110, complete 118 → 351, closed 163.
- **Resultado:** GREEN medido: `ok task-tree (FIND-274)` · `harness contract holds (16 checks)` · exit 0 · raíz-completed 0. Conteos reales: raíz 350 → 113 (110 + 3 task files creados por otros carriles durante la ventana: FIND-193, FIND-476 y el propio FIND-274), complete 118 → 350 medido al mover (351 hoy: + `complete/FIND-476.md` de otro carril), closed 163 sin cambio. 8 duplicados borrados (blob idéntico a complete/ verificado con `git ls-tree` antes), 232 movidos a complete/ (231 por la regla de completed + `FIND-98` renombrado), `FIND-343` renombrado en raíz.
- **Estado step:** ✅ DONE

### Step 4: Índice de docs + cierre
- **Archivos:** `docs/index.md` (regenerado por el helper de commit), `docs/dev/tasks/FIND-274.md` → `complete/`
- **Acción:** correr el verify completo, sincronizar el task file (steps ✅ + recitation) y commit LOCAL con `dev-tools/git-commit-isolated.ps1` (índice privado, `-ExpectPresent` de un fragmento por categoría); nunca push.
- **Verify:** `node scripts/docs/check-links.mjs` ≤ baseline · `node scripts/docs/check-docs.mjs` · `pwsh scripts/validate-docs-coverage.ps1` · `node dev-tools/check-harness-contract.mjs --root .` → 0 · commit creado y releído del HEAD.
- **Resultado:** `check-links` → exit 0, `broken markdown links: 0 (budget 0)` (baseline en HEAD al abrir: 1 roto) · `check-docs` → exit 1 por baseline ajeno (`FIND-193.md`, otro carril, sin frontmatter; el mío lo tiene) · `validate-docs-coverage` → exit 1 pre-existente y ajeno (métodos Rust sin documentar + drift del espejo de skills FIND-83) · `check-harness-contract` → exit 0 (16 checks) · `--self-test` → 131/131 · commit `f33d231e0` creado y releído del HEAD (246 ficheros, sin ficheros ajenos; verificado por blobs con -ExpectPresent).
- **Estado step:** ✅ DONE

### Step 5: Colateral post-commit + cierre del task file
- **Archivos:** 12 docs con links markdown a task files archivados (`docs/dev/avance/activo/*`, `docs/dev/architecture/adr/ADR-0064..0066`, `docs/dev/operations/CI_POLICY.md`, `docs/dev/reviews/2026-11-26-harness-hardening.md`), `dev-tools/check-staged-frontmatter.mjs`, `dev-tools/check-harness-contract.mjs`, `docs/dev/tasks/FIND-274.md` → `complete/`
- **Acción:** (a) tras el commit, `check-links` reveló 46 links markdown relativos a task files ahora archivados: se reapuntaron a `complete/<ID>.md` solo cuando el target viejo no existe y el nuevo sí (script mecánico, 0 skips); (b) el gate `check-staged-frontmatter` rechazaba el lote porque juzgaba el `**Estado:**` de task files ARCHIVADOS: se acotó a los vivos (raíz), misma regla que `check-closure.ps1:125`, con fixture propio; (c) nits del review: comparación CRLF-insensible, `--task-allow` en el usage, fixture del parser de allowlist, magnitud del ceiling declarada; (d) archivar este task file como `complete/FIND-274.md`.
- **Verify:** `node dev-tools/check-harness-contract.mjs --root .` → 0 · `--self-test` → 131/131 · `node scripts/docs/check-links.mjs` → 0 · `node dev-tools/check-staged-frontmatter.mjs --self-test` → 9/9 · commit local del cierre releído del HEAD.
- **Resultado:** `check-links` 0 tras reapuntar 46 links en 12 ficheros (0 skips); `check-staged-frontmatter --self-test` 9/9; contrato exit 0 con 16 checks; `--self-test` 131/131. Commit de cierre: ver `## Notas`.
- **Estado step:** ✅ DONE

## Dependencias
- Ninguna: wave 0. Zona exclusiva `dev-tools/check-harness-contract.mjs` + `docs/dev/tasks/**`.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** `vanta-review` (agente distinto, contexto fresco; tier fast: paths `dev-tools/**` + `docs/dev/**`). Fallback declarado (protocolo AGENTS.md §Fallback de modelo): el pin del subagente no tenía cuota → se relanzó UNA vez con el modelo de la sesión (`opencode-go/subq-savant-1.4-free`) → **review no independiente por modelo**: requiere segunda revisión con modelo distinto o revisión humana antes de mergear.
- **Premisa (H-07):** confirmada — el revisor la re-midió sobre HEAD (no auto-reporte): 350 `.md` en raíz y, aplicando la lógica exacta del guard, 233 completed + 8 duplicados byte-idénticos + 2 IDs reusados = 243; en el worktree hoy 0/0/0. Los 12 PROV-01..12 y el plan 2026-09-19-publicacion ya no existen (histórico: `85cbe5579`/`2cbe9fe9f`/`98a0c314b`).
- **Enfoque:** aprobado en lo sustantivo — "el guard nuevo es correcto en lo sustantivo", sin Critical Issues; el allowlist flag+env es la elección correcta porque el hook invoca sin args.
- **Cómo se probó:** `--self-test` 129/129 en r1 (131/131 tras los nits), contrato exit 0, `check-links` exit 0, y no-loss verificado por blobs: de 350 `.md` de HEAD en raíz, 109 siguen con el mismo blob y 241 se encuentran con blob idéntico en su nueva ubicación (0 mismatch, 0 missing).
- **Checklist anti-hábitos tóxicos:** (a)-(j) sin hallazgos; (k) SKILLS_CARGADAS cubre el dominio (SDP v3, sin `pinned`).
- **Veredicto r1:** ❌ cambios requeridos (sin Critical) → RESUELTOS: R1 el estado del task file (este dictamen queda registrado y el task file se archiva en `complete/` al cerrar), R2 baseline real de `check-docs` documentado en Contrato/Invariantes. El revisor fija la condición de cierre: "registrar este dictamen en Review y completar el commit". Re-verdict no pedido; la independencia de modelo sigue pendiente (declarada arriba).

## Notas
- La fila del Backlog cita paths inexistentes (`PROV-12.md`): la purga (`85cbe5579`, `2cbe9fe9f`) ya los borró; al cerrar se retira la fila (server/owner).
- Nombres de desambiguación elegidos: `-workspace-4` (sufijo) por la convención medida en el repo; el ID queda como prefijo greppable. Tradeoff declarado: `tasks/FIND-343.md` ya no resuelve a la copia viva y cae en `closed/FIND-343.md` (archivada); la copia viva es `FIND-343-workspace-4.md`.
- Ceiling del guard (declarado en el docstring): una tarea con `status: completed` solo en el cuerpo y frontmatter `active` no se juzga (medido 2026-12-16: 71 task files de raíz en esa forma; FIND-937 es el caso que lo motiva, referenciado por el plan activo); archivos fuera de `.md` no se juzgan; el allowlist cubre solo la regla de raíz-completed.
- **Fix de raíz en `dev-tools/check-staged-frontmatter.mjs`** (fuera de la zona estricta, necesario): el gate juzgaba `**Estado:**` de task files ARCHIVADOS y rechazaba el lote (68 problemas). Se acotó a los vivos (raíz) con la misma regla que `check-closure.ps1:125` ("complete/ y closed/ son archivo: su estado es histórico, no vivo") + fixture. Sin esto, mover completados sería imposible sin falsificar el estado de 68 históricos.
- **Reapuntado de 46 links markdown en 12 docs** (fuera de la zona estricta, colateral directo del archivo): ADRs/avance/CI_POLICY/review enlazaban a `../../tasks/<ID>.md`; se reescribieron a `complete/<ID>.md` solo cuando el target viejo no existía y el nuevo sí (script mecánico, 0 skips). Sin esto `check-links` quedaba en 46 rotos (budget 0).
- Commits locales: `f33d231e0` (guard + árbol normalizado + índice generado) y el commit de cierre con este task file en `complete/` (hash en la recitation final). Nunca push.
