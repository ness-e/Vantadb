---
title: "FIND-951: build-jobs del pre-push — ya derivado de $Jobs; alinear los comandos de CI_POLICY"
kind: task
status: completed
description: "Premisa REFUTADA en HEAD: verify.ps1 ya usa $Jobs (RAM-aware) en los 5 sitios de nextest, sin ningún --build-jobs 1 fijo. Se cierra como ya implementada con la evidencia re-ejecutada (AST 0 errores, rg 5/5 $Jobs) y se anotan los 2 --build-jobs 1 que quedan en CI_POLICY (coste medido de mcp_tests y coverage del nightly) para que no se lean como regresión del gate."
---

# FIND-951: build-jobs del pre-push

## Metadata
- **Plan file:** docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md (Task 5, wave 1)
- **Fuente:** Backlog.md:776 (fila FIND-951) · Origen: push 2026-12-02 cortado a los 57 min
- **Esfuerzo:** 🟢 30min
- **Prioridad:** 🟡 Media
- **Tipo:** Docs
- **Turns estimados:** 3
- **Medición:** `rg -n -- '--build-jobs' dev-tools/verify.ps1` → 5 sitios (`:525,563,578,679,705`), todos `$Jobs`, 0 con valor 1; con 32 GB instalados / 12 cores y 13 GB libres → `$Jobs` = 4
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | 110 ficheros citan `CI_POLICY.md` (`rg -l CI_POLICY`): `dev-tools/verify.ps1`, `dev-tools/coverage-budget.ps1`, `dev-tools/gate-common.ps1`, `Cargo.toml`, `docs/feature-matrix.md`, `CHANGELOG.md`, `llms.txt`, docs de workflow/operaciones. Ninguno depende de las líneas editadas (anotaciones aditivas, sin cambiar headings ni anclas). |
| Callees | `dev-tools/verify.ps1` (`$Jobs` `:380`, techo por RAM libre `:388-390`, 5 usos de `--build-jobs`, `-j 1` del consumo guard `:736`), `dev-tools/coverage-budget.ps1:77` (`--build-jobs 1` del nightly), `docs/user/operations/BENCHMARKS.md` (cita `-j 1` en mediciones de bench, no del gate). |
| Implicaciones | Solo cambia prosa de `CI_POLICY.md`: se documenta el techo de `$Jobs` y su límite (FreeRAM es una foto) y se anota por qué los 2 comandos de medición usan 1. No cambia la API, no cambia el harness, no se toca `verify.ps1`. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/operations/CI_POLICY.md` (1260 L) · `dev-tools/coverage-budget.ps1:60-99` · `.opencode/rules/release-ci.md` · `.opencode/references/definition-of-done.md`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `CI_POLICY.md` enlaza a `docs/dev/workflow/README.md`, `docs/dev/workflow/TRIGGERS.md`, `docs/dev/workflow/PUBLISH.md`, ADR-0015/0018/0031, `docs/user/operations/BENCHMARKS.md`; cita `dev-tools/verify.ps1`, `dev-tools/coverage-budget.ps1` y `.config/nextest.toml`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -l CI_POLICY` → 110 ficheros; ninguno enlaza a las líneas 371/958 por número ni a un heading que cambie (no se renombra ningún heading).
- **Veredicto impacto:** bajo — anotación aditiva en un runbook; ninguna cifra se reescribe, ningún comando se cambia.

## Contrato

"La fila FIND-951 cierra como ya implementada con evidencia re-ejecutada (`rg -n -- '--build-jobs' dev-tools/verify.ps1` → 5 sitios, todos `$Jobs`, 0 con valor 1; AST de `verify.ps1` → 0 errores) y los 2 `--build-jobs 1` de `CI_POLICY.md` (`:371` coste medido de `mcp_tests`, `:958` coverage del nightly) quedan anotados con su razón, sin modificar `dev-tools/verify.ps1`."

## Spec (SDD)

No aplica: tarea 100% docs, sin símbolos ni contratos públicos nuevos (Phase 1b sin señales: no hay `pub fn`, tool, endpoint ni método de binding nuevo).

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `dev-tools/verify.ps1` no cambia (ya está bien: `$Jobs` con techo por RAM libre); las cifras medidas de `mcp_tests` (184.6 s ejecución / 461 s compilación) y el baseline de coverage no se reescriben; no se reabre el incidente de RAM (FIND-956 ya materializó el abort y su techo).
- **Comandos de verificación:** `rg -n -- '--build-jobs' dev-tools/verify.ps1` (5/5 `$Jobs`) · AST `[System.Management.Automation.Language.Parser]::ParseFile(dev-tools/verify.ps1, …)` (0 errores) · `node dev-tools/check-harness-contract.mjs --root .` (16 checks) · `node scripts/docs/check-docs.mjs` (exit 0)
- **Deuda pendiente:** `docs/index.md`/`llms.txt` quedan stale en el árbol compartido (gen-index --check falla por ficheros sin commitear de otros carriles); regenerarlos hornearía trabajo ajeno en este commit. `docs/dev/Backlog.md` y la entrada de `docs/dev/avance/activo/ci-cd.md` quedan fuera de la zona de esta wave (los cierra el orquestador).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-951: build-jobs del pre-push` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | Siguiente tarea del plan file |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda nueva. No se introduce deuda: la tarea documenta límites ya existentes (foto de RAM; `-j 1` del consumo guard) sin abrir ninguno.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable: AST 0 errores, `rg` 5/5 `$Jobs`, harness contract 16/16, `check-docs` exit 0, anotaciones en CI_POLICY. |
| **Commit** | Commit atómico, conventional commit (`docs:`), `git diff` solo con `CI_POLICY.md` + este task file, verificación mecánica re-leída del HEAD. |
| **Release** | N/A (docs-only, sin cambio de código ni de harness; justificado: no altera comportamiento). |

## Herramientas necesarias
- Terminal PowerShell (AST de `verify.ps1`, `rg`, scripts de docs)
- `node dev-tools/check-harness-contract.mjs --root .`

**Skills cargadas (SDP):** `campaign-executor` (base del pipeline), `progreso` (cierre), `writing-guidelines` + `writing-plans` (prosa de runbook), `incremental-implementation` (slice único y reversible), `test-driven-development` (checks mecánicos como verificación), `context-engineering` (jerarquía de contexto del slice), `source-driven-development` (cada afirmación verificada contra el código real) + `documentation-skill` (Regla 3: edición de `docs/**`). Justificación 1 línea: el SDP v3 devolvió las 8 y Regla 3 añade la de documentación.

## Investigation Notes

- **Paso 0 (re-verificado en HEAD, 2026-12-17):** `rg -n -- '--build-jobs' dev-tools/verify.ps1` → `:525` (suite core), `:563` (Write-Host del comando no ejecutado), `:578` (downstream), `:679` (rerun de downstream), `:705` (public_api): **todos `$Jobs`**, ninguno con valor 1. El único `-j 1` fijo es `:736` (`cargo check --benches`, consumo guard) con la razón R4 escrita en `:730-735` (check no hace codegen ni enlace).
- **Cómo se deriva `$Jobs`:** `:380` `min(cores, 4)` con RAM instalada ≥ 16 GB (2 si ≥ 4 GB, 1 si menos) y después techo por RAM **libre** (`:388-390`): < 6 GB → 1, < 10 GB → `min($Jobs, 2)`. Cada corrida imprime `j=<n> (free <n>GB)` (`:391`). Medido hoy: 32 GB / 12 cores / 13 GB libres → `j=4`.
- **Límite declarado (no reabrir el incidente):** `$FreeRAM` es una foto del arranque, no el commit limit; el abort por OOM que evita es el de FIND-956. Ningún gate estático caza una regresión a `1` fijo: la protección es el comentario `:520-524` + el contrato del harness (`nextest-select`), no un test del valor.
- **Los 2 `--build-jobs 1` de CI_POLICY:** `:371` es el comando exacto con el que se midió el coste de `mcp_tests` (build serial → cifra de compilación atribuible); `:958` es el comando exacto del reporte de coverage del nightly (`dev-tools/coverage-budget.ps1:77`), comparado contra un baseline medido con él y con presupuesto de 60 min (no es un gate de tiempo de pared). Ninguno describe el ajuste del fast gate.
- **Cobertura del índice:** `codebase-memory-mcp_check_index_coverage` marca ambos ficheros `parse_partial` (1 línea cada uno) y metadata cambiada → se leyó el fuente completo de `CI_POLICY.md` y los rangos relevantes de `verify.ps1` (Regla 0 satisfecha para el fichero que se edita).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- **SECURITY** — no aplica: solo prosa de un runbook; no toca trust boundaries, input de usuario, auth, datos ni dependencias.
- **PERFORMANCE** — no aplica: no se toca código caliente; el valor de `$Jobs` no se cambia (solo se documenta el ya existente).

## Steps

### Step 1: Re-verificar la premisa en HEAD
- **Archivos:** `dev-tools/verify.ps1` (solo lectura)
- **Acción:** AST parse (0 errores) + `rg -n -- '--build-jobs'` (5 sitios, todos `$Jobs`) + cómputo de `$Jobs` con la RAM actual.
- **Verify:** AST errors 0; 0 sitios con valor 1; `j=4` (free ≥ 10 GB)
- **Estado:** ✅

### Step 2: Anotar los comandos de CI_POLICY y documentar el techo
- **Archivos:** `docs/dev/operations/CI_POLICY.md`
- **Acción:** párrafo de `--build-jobs` derivado tras la tabla de scripts locales; nota en `:371` (coste de `mcp_tests`) y en el bloque de coverage (`:958`).
- **Verify:** `node scripts/docs/check-docs.mjs` exit 0; `rg -n -- '--build-jobs 1' docs/dev/operations/CI_POLICY.md` → 2 hits, cada uno con su razón al lado.
- **Estado:** ✅
- **Evidencia:** `check-docs` exit 0 (GATING all clear); `rg -n -- '--build-jobs 1'` → `:382` (comando de coste de `mcp_tests`, con la razón written en la misma entrada) y `:971` (comando de coverage, con la razón en `:976-979`); `check-links` exit 1 con el MISMO único link roto pre-existente (`docs/dev/avance/activo/core-engine.md:2567`), 0 links roto nuevos (4205 → 4207 checked).

### Step 3: Review P2-01 (agente distinto)
- **Archivos:** `docs/dev/tasks/FIND-951.md`, `docs/dev/operations/CI_POLICY.md`
- **Acción:** review por `vanta-review` (tier fast: `docs/dev/**`), veredicto registrado en §Review.
- **Verify:** veredicto ✅ approve con evidencia re-ejecutada por el revisor.
- **Estado:** ✅

### Step 4: Commit local (índice aislado)
- **Archivos:** `docs/dev/operations/CI_POLICY.md`, `docs/dev/tasks/FIND-951.md`
- **Acción:** `git-commit-isolated.ps1` con `-Paths` de esta tarea y `-ExpectPresent`; releer del HEAD el fragmento escrito.
- **Verify:** `git show --stat HEAD` → solo estos 2 paths.
- **Estado:** ✅ (este task file entra en el commit que lo cierra; el hash no puede vivir dentro de sí mismo)

## Dependencias
- Ninguna (wave 1). El plan declara `Prerequisito: —`.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente en sesión fresca `ses_d7d9f6b67ffejQQFwGmWFA08C1`; el pin por defecto falló por límite de uso → relanzado UNA vez con el modelo de la sesión invocante `opencode-go/subq-savant-1.4-free`, protocolo de fallback de AGENTS.md declarado acá).
- **Premisa (H-07):** refutada en HEAD (ya implementado) — re-ejecutada por el revisor: `rg -n -- '--build-jobs' dev-tools/verify.ps1` → 5 hits (`:525,563,578,679,705`), todos `$Jobs`, 0 con valor 1; AST → 0 errores.
- **Enfoque:** correcto: anotación en el runbook (la única zona permitida). Un comentario en `verify.ps1` habría servido igual, pero viola el invariante «no tocar verify.ps1» de esta tarea.
- **Cómo se probó:** el revisor re-corrió `check-docs` (exit 0), `check-links` (exit 1 solo por el link roto pre-existente `core-engine.md:2567 → ../../tasks/FIND-917.md`, 0 nuevos), `check-harness-contract` (16 checks) y verificó cada número de línea citado contra el fuente (`:380,:390,:391,:563,:679,:730-736`, `coverage-budget.ps1:77`, `nightly.yml:238`).
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas (todo comando citado se re-ejecutó) · sin done sin verificar · sin supuestos propios presentados como evidencia · SDP cubierto (8 skills del SDP + `documentation-skill` por Regla 3).
- **Veredicto:** ✅ approve (2 nits cosméticos: contadores de este task file y «2 at ≥ 4 GB» → «at most 2»; ambos corregidos).

## Notas
- La fila del Backlog entra como 🟠 PARCIAL con premisa "fix aplicado, medición pendiente"; el Paso 0 la REFUTÓ en HEAD y esta tarea la cierra como ya implementada. La medición del antes/después del push sigue siendo del owner (fuera del workspace), no de esta tarea.
- `docs/user/operations/BENCHMARKS.md` está modificado por otro carril en el árbol compartido: no se toca (sus `-j 1` son de mediciones de bench, no del gate).
