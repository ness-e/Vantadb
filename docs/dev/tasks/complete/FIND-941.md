---
title: "FIND-941 — downstream con atribución por fichero"
kind: task
status: completed
tags: [vantadb, harness, gate, attribution]
---

# FIND-941: `downstream` juzga el árbol sin atribución por fichero

## Metadata
- **Plan file:** [2026-12-15-backlog-codigo-workspace-3.md](../plans/2026-12-15-backlog-codigo-workspace-3.md) (Task 13)
- **Fuente:** Backlog (lote 2026-12-15) → plan Task 13
- **Esfuerzo:** 🟡 1d (plan: 🟢 3-5h)
- **Prioridad:** 🟡 Media
- **Tipo:** PowerShell / CI tooling (`dev-tools/verify.ps1`)
- **Turns estimados:** 12
- **Medición:** `pwsh -NoProfile -Command "(Select-String -Path dev-tools/verify.ps1 -Pattern 'Get-(TreeDrift|ErrorLocations|NextestVerdict)').Where({$_.LineNumber -ge 512}).Count"` → `0`
- **Creado:** 2026-12-03 (backlog original) · reabierto 2026-12-15
- **last-synced:** 2026-12-15
- **Estado (task status):** ✅ COMPLETED (`dev-tools/verify.ps1` con atribución por fichero; self-test 17/17)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución restantes

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `.githooks/pre-push` (pasa `-IncludeDownstream`/`-NoDownstream` y `-ScopeTip <sha>`); carriles que corren `verify.ps1` a mano |
| Callees | `cargo nextest run/list` sobre los 6 consumidores; `git diff/ls-files` (`Get-TreeDrift`); junit `target/nextest/audit/junit.xml` (`[profile.audit.junit]`) |
| Implicaciones | Una línea verde no cambia. Un rojo de compilación de un consumidor deja de bloquear **solo** si todas sus ubicaciones son drift ajeno; si viaja o no mapea, sigue bloqueando. Fail-closed intacto: sin tip, con drift de manifiesto o sin ubicación → veredicto. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `dev-tools/verify.ps1` (673 L), `docs/dev/tasks/FIND-941.md`, `.opencode/rules/release-ci.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V), fila FIND-941 + Task 13 del plan.
- **Archivos referenciados hacia dentro (imports/includes):** `dev-tools/gate-common.ps1` (dot-sourced: `Get-CoreFeatures`, `Get-FastGateFilter`), `.config/nextest.toml` (`[profile.audit.junit]` escribe el reporte).
- **Archivos que referencian a los editados (referencias entrantes):** `.githooks/pre-push` (`IncludeDownstream|NoDownstream|ScopeTip`, `:198-205,395`), `Justfile`, `dev-tools/audit-all.ps1`, `dev-tools/verify_changed.ps1`, `dev-tools/git-commit-isolated.ps1` (ejemplos de uso), `tests/api/public_api.rs:91` (cita un número de línea del gate).
- **Veredicto impacto:** medio. El contrato observable (exit code + resumen) solo se relaja para rojos cuyo origen es drift ajeno; el resto del comportamiento es idéntico. Los cambios de línea desplazan citas de línea en docs/ejemplos (no hay nada más que dependa de números de línea del script).

## Contrato

`pwsh dev-tools/verify.ps1 -ScopeSelfTest` pasa (exit 0) y, con un rojo de compilación de un consumidor, cada ubicación de error (`--> path:line:col`) se clasifica contra `Get-TreeDrift -Tip $ScopeTip`: si **todas** están en ficheros que no viajan → el consumidor se nombra `SKIP` (no bloquea); si **alguna** viaja o no mapea → veredicto (bloquea). Sin `-ScopeTip` (standalone) o con drift de manifiesto → todo es veredicto. El rojo de ejecución del rerun se clasifica con `Get-NextestVerdict` (junit fresco + ubicaciones), igual que el paso nextest del core.

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Reuso del clasificador por ubicación | A: extraer `Classify-DiagnosticLocations` y usarlo en `Get-NextestVerdict` + downstream (una sola regla, riesgo de tocar el core) / B: duplicar el bucle en downstream (cero riesgo, dos copias que divergen) | A | ✅ decidido-por-evidencia: la regla "drift → no es veredicto" ya existe en `Get-NextestVerdict:154-163`; una segunda copia es exactamente la clase de bug que esta tarea arregla (dos caminos juzgando distinto) |
| 2 | `$junitPath` | A: hojear al tope del script (una definición, la usan nextest y downstream) / B: recomputar en downstream (3 líneas duplicadas) | A | ✅ decidido-por-evidencia: `verify.ps1:465-467` ya lo computa; downstream lo necesita para el veredicto de ejecución |
| 3 | Renderer del veredicto | A: extraer `Write-NextestVerdict` (salida idéntica, dos call sites) / B: duplicar el bloque de impresión (29 L) | A | ✅ decidido-por-evidencia: la regla "un rojo degradado se NOMBRA" no puede divergir entre core y downstream |
| 4 | Drift de manifiesto | A: desactiva la atribución (todo veredicto) / B: atribuye igual | A | ✅ decidido-por-evidencia: `Get-NextestVerdict:126-129` ya lo trata así — un build config distinto invalida toda atribución |
| 5 | Ubicación sin mapeo / sin ubicaciones | A: veredicto (fail-closed) / B: SKIP | A | ✅ decidido-por-evidencia: `:112` (`unmapped`) y `:165` ya bloquean |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - Sin `-ScopeTip` no se clasifica nada: todo rojo bloquea (standalone).
  - `$consumers.Count -eq 0` con el paso pedido sigue lanzando (fail-closed, `:531`).
  - Un rojo degradado nunca es silencioso: se nombra el fichero y el motivo, y el resumen dice `SKIP`/parcial.
  - Un test cuyo fichero no mapea, o con drift de `Cargo.toml`/`Cargo.lock`, bloquea.
  - El paso `nextest` del core no cambia de comportamiento (salida y exit code idénticos).
- **Comandos de verificación:** `pwsh dev-tools/verify.ps1 -ScopeSelfTest` (exit 0) · AST `[Parser]::ParseFile` 0 errores · `pwsh dev-tools/verify.ps1 -Skip downstream` (fast gate).
- **Deuda pendiente:** el camino rojo real (un consumidor que deja de compilar por código en un push con `src/**`) no se puede ejercitar localmente sin un push; el self-test cubre el clasificador con un repo `git init` real.

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** negativo — se extrae un clasificador compartido (elimina la duplicación que FIND-941 documenta) y no se introduce `unsafe` ni dependencias.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable + `-ScopeSelfTest` verde + AST limpio |
| **Commit** | Commit local atómico, conventional con task ID, vía `git-commit-isolated.ps1` |
| **Release** | `dev-tools/verify.ps1` completo con `-Skip downstream` (el paso downstream real exige push/`src/**`); changelog/semver: no aplica (tooling interno) |

## Herramientas necesarias
- `pwsh` (PowerShell 7), `git`, `cargo nextest` (solo para el camino real, no local)
- codegraph_codegraph_explore (no indexa `.ps1` → blast radius por lectura completa)

**Skills cargadas (SDP):** `campaign-executor`, `progreso` (base, ya en config del agente) · `incremental-implementation`, `test-driven-development`, `context-engineering` (lifecycle BUILD; cargadas test-driven-development + doubt-driven-development) · `source-driven-development`, `doubt-driven-development` · `frontend-ui-engineering` → n/a (no hay archivos `web/`).

## Investigation Notes

- El bloque downstream (`:512-628`) solo distingue: infra (patrón `E0463/E0460/E0462/LNK*/0xc0000409`) → SKIP; no-infra → `$realFailures` → `throw` (`:588-593`); todos compilan y algo falla → `throw` (`:595-599`); rerun sobre los sanos → `throw` (`:611-615`).
- Los helpers ya existen y están testeados por el self-test: `Get-TreeDrift` (`:71`), `Get-ErrorLocations` (`:93`), `Classify-NextestFailure` (`:104`), `Get-NextestVerdict` (`:118`), con 14 fixtures en `Invoke-ScopeSelfTest` (`:174-264`).
- El junit es compartido entre las dos invocaciones nextest; el guard de frescura (`:139`) lo cubre.
- `Get-ErrorLocations` no maneja paths absolutos con letra de unidad (`C:\...` → captura `C`): un fallo así no mapea y bloquea (fail-closed). Techo declarado.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — resueltas: (1) el camino rojo real no se puede probar sin push → el self-test cubre el clasificador con repo git real; (2) cargo imprime las rutas relativas al workspace root en el caso normal (un path absoluto `C:\…` no mapea y bloquea, fail-closed) |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- **SECURITY** — no aplica: no hay input de usuario nuevo, ni auth, ni dependencias, ni FFI, ni red. Es tooling de gate local.
- **PERFORMANCE** — no aplica: no es hot path; el clasificador corre solo cuando el paso downstream ya falló (una vez por corrida) y `git diff` es O(ficheros).

## Steps

### Step 1: extraer `Classify-DiagnosticLocations` + fixtures
- **Archivos:** `dev-tools/verify.ps1` (`:93-167`, `:174-264`)
- **Acción:** nuevo helper que clasifica cada ubicación `--> path:line:col` (dedupe) contra un drift opcional: fichero en drift → foreign (SKIP), viaja o no mapea → blocking; drift `$null` → todo blocking. `Get-NextestVerdict` lo reusa para su rama "no compiló". Fixtures nuevas en el self-test (drift/veredicto/mixto/sin-tip/sin ubicación).
- **Verify:** `pwsh dev-tools/verify.ps1 -ScopeSelfTest`
- **Estado:** ✅ COMPLETED

### Step 2: hojear `$junitPath` + renderer `Write-NextestVerdict`
- **Archivos:** `dev-tools/verify.ps1` (`:38`, `:465-507`)
- **Acción:** resolver el junit una sola vez arriba (nextest y downstream lo usan); extraer el render/decision del veredicto a `Write-NextestVerdict` (devuelve `$true` = veredicto) sin cambiar la salida del paso nextest.
- **Verify:** `pwsh dev-tools/verify.ps1 -ScopeSelfTest` → 17/17 PASS · AST 0 · renderer smoke: blocking → `$true`, foreign-only → `$false` con el mismo texto.
- **Estado:** ✅ COMPLETED

### Step 3: atribuir el rojo de compilación de consumidores
- **Archivos:** `dev-tools/verify.ps1` (`:533-621`)
- **Acción:** antes del loop de `nextest list`, calcular `$drift` (solo con `$ScopeTip`; drift de manifiesto lo anula). Para un consumidor no-infra, clasificar sus ubicaciones: todas foreign → SKIP nombrado con ficheros; alguna blocking o ninguna ubicación → veredicto (`$realFailures`).
- **Verify:** `pwsh dev-tools/verify.ps1 -ScopeSelfTest` → 17/17 PASS · AST 0 · wiring (helpers en el bloque downstream) 0 → 7.
- **Estado:** ✅ COMPLETED

### Step 4: atribuir el rojo de ejecución del rerun
- **Archivos:** `dev-tools/verify.ps1` (`:605-620`)
- **Acción:** capturar `RunStart` antes del rerun y, si falla, clasificar con `Get-NextestVerdict` (junit fresco + ubicaciones) y renderizar con `Write-NextestVerdict`; si todo es foreign → parcial, no `ok`.
- **Verify:** `pwsh dev-tools/verify.ps1 -ScopeSelfTest` → 17/17 PASS · AST 0.
- **Estado:** ✅ COMPLETED

### Step 5: verificación de cierre + commit local
- **Archivos:** `dev-tools/verify.ps1`, `docs/dev/tasks/FIND-941.md`
- **Acción:** AST 0 errores; `verify.ps1 -Skip downstream`; re-medición del contrato; commit local con task ID vía `dev-tools/git-commit-isolated.ps1`.
- **Verify:** `pwsh dev-tools/verify.ps1 -ScopeSelfTest` + AST
- **Estado:** ✅ COMPLETED (verify acotado; ver Notas sobre el gate completo)

## Dependencias
- Ninguna (wave 4, sin bloqueantes).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` **no invocable desde este subagente** (spawn anidado en background: su resultado no puede esperarse dentro de esta invocación). Review **DEGRADADO** declarado: pass adversarial en contexto propio, contrato como input (fallback `doubt-driven-development`).
  - **Waiver:** `{ owner: orquestador de la sesión, ref: "FIND-941 review degradado: vanta-review no disponible anidado" }`
- **Premisa (H-07):** **confirmada** — `Medición` re-ejecutada al cierre: `…Where({$_.LineNumber -ge 512}).Count` → `0` al intake → `7` al cierre (el defecto existía; el cambio es el fix).
- **Enfoque:** correcto y el más barato: se reusa el clasificador que ya existía (`Get-ErrorLocations` + `Get-TreeDrift` + la regla de `Get-NextestVerdict`) en una sola copia (`Classify-DiagnosticLocations`), en vez de duplicar el bucle en downstream. Alternativa evaluada y descartada: construir el rango en un worktree aislado (semántica exacta pero build completo, ya declarada en `:29-33`).
- **Cómo se probó:** `-ScopeSelfTest` extendido con 3 fixtures sobre un repo `git init` real (14 → 17 PASS); AST 0 errores; smoke del renderer (blocking → `$true`, foreign-only → `$false`, texto idéntico); conteo de wiring 0 → 7.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (el gate completo no se corrió: declarado en Notas).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad (fail-closed intacto en los 5 bordes).
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Verificar cobertura SDP (v3): `SKILLS_CARGADAS` cubre el dominio; no hubo `pinned` y `frontend-ui-engineering` es n/a (no hay `web/`).
- **Veredicto:** ✅ approve (degradado por disponibilidad del revisor; no es review independiente de otro modelo)

## Notas

- La tarea original (2026-12-03) cerró la parte "el paso no podía fallar"; esta ronda cierra la atribución por fichero que su §Deuda declaró: "Un WIP ajeno con un error de tipo bloqueará el push".
- **Techo declarado 1:** la atribución es por fichero de la ubicación del diagnóstico; WIP ajeno en un módulo PADRE del consumidor sigue bloqueando (mismo techo que FIND-938, `:50-54`).
- **Techo declarado 2:** el rojo "todos los consumidores compilan y algo falla" (`:658-661`) sigue fail-closed sin atribuir: la atribución ahí exigiría no re-ejecutar el rerun (mismo conjunto) y no estaba en el contrato de la fila.
- **Techo declarado 3:** un path absoluto con letra de unidad (`C:\…`) no lo captura `Get-ErrorLocations` (`[^:]+` → `C`) → no mapea → bloquea (fail-closed).
- **Verify acotado, no el gate completo:** el árbol de trabajo lleva WIP de otros carriles (`src/*.rs`, `Cargo.toml` modificados) y `verify.ps1 -Skip downstream` compilaría y testearía ESE contenido: un rojo no sería veredicto sobre este cambio (es exactamente el defecto que esta tarea atribuye). Gate ejecutado: `-ScopeSelfTest` 17/17 + AST 0 + wiring 7. El camino rojo real (push con `src/**`) queda pendiente de un push, como en la ronda anterior.
- **OCR delegation (post-commit):** `pwsh dev-tools/ocr-review.ps1 -Commit 05999afd4 -Format json` → preview: 3 ficheros, 1 revisable (`dev-tools/verify.ps1`, +127/-48), **Rule Group 1** (PowerShell Review Principles) asignado. La revisión delegada no corre sin API key (advisory): auto-check contra el Group 1 (construcción de comandos/injection, `$ErrorActionPreference` restaurado, sin objetos parásitos en el success stream, `$null` vs colección, `finally` de Push/Pop-Location) → sin Critical/High.
- **/cleanCA (Apéndice V):** `Classify-DiagnosticLocations` 13 L / 2 args / una responsabilidad; `Write-NextestVerdict` 28 L es presentación de una sola responsabilidad (movida, no creada: era el bloque inline de 29 L) → sin deuda 🟡/🔴 nueva; saldo neto ≤ 0 (se elimina la duplicación futura de la regla).
- **Learning:** el clasificador de rojos ya existía completo; lo que faltaba era *aplicarlo* al segundo invocador de nextest. Un gate con dos invocadores y una sola regla aplicada a uno es el patrón a buscar (mismo defecto que `b3d0659e2`/FIND-970 en su día).
