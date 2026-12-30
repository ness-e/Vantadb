---
title: "DIST-07: Backup a unidad externa — destino por defecto verificable"
kind: task
status: completed
description: "Política de destino externo/sincronizado en scripts/git-backup.ps1: el default mismo-volumen se rechaza (exit 1), -Dest explícito se mantiene, bundle verificado con git bundle verify y harness dev-tools/tests/git-backup.tests.ps1."
---

# DIST-07: Backup a unidad externa — destino por defecto verificable

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 2)
- **Fuente:** `docs/dev/Backlog.md` fila `DIST-07` (Master #18 · Detalle §P2 · Dueño: vanta-lead)
- **Esfuerzo:** 🟢 2h
- **Prioridad:** 🟡 P2
- **Tipo:** Mixto (PowerShell script + docs + harness de tests)
- **Turns estimados:** 8
- **Medición:** `rg -n 'VantaDB-Backups' scripts/git-backup.ps1` → `:14,27` (default en C:, mismo volumen que el repo)
- **Creado:** 2026-12-22T13:58
- **last-synced:** 2026-12-22T13:58
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Ninguno medido: `rg -n 'git-backup'` en el repo devuelve solo el propio script y docs (`docs/dev/workflow/RULES.md:177,187,191`, `docs/dev/Backlog.md:65`, plan file). Ningún script lo invoca. |
| Callees | `git` CLI (`bundle create`, `bundle verify`, `bundle list-heads`, `rev-list`), filesystem (`New-Item`, `Get-ChildItem`, `Remove-Item`). |
| Implicaciones | `-Dest`/`-Keep` conservan su firma y semántica. Solo cambia el caso «sin `-Dest` y default en el mismo volumen»: hoy crea un backup silencioso; después rechaza con mensaje accionable. Sin impacto en performance (script one-shot), sin migración de datos, sin cambios en el formato del bundle. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `scripts/git-backup.ps1` (115 líneas), `docs/dev/tasks` no aplica, `docs/dev/workflow/RULES.md` §8 (`:175-191`), `dev-tools/verify_changed.ps1` (completo), `dev-tools/tests/git-commit-isolated.tests.ps1` (cabecera + convención: `pwsh -NoProfile -File`, función `Check`, `$ROOT` bajo `$env:TEMP`, cleanup en `finally`).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno en el script (solo cmdlets de PowerShell y el binario `git`).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n 'git-backup'` → `docs/dev/workflow/RULES.md:177,187,191`, `docs/dev/Backlog.md:65`, `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md:78-79`, plan archivado 2026-11-07. Ningún ejecutable.
- **Veredicto impacto:** bajo — script de continuidad del owner, sin consumidores automáticos; el único contrato observable es `-Dest` explícito (se conserva) y el `git bundle verify` fail-closed (se conserva).

## Contrato

`pwsh scripts/git-backup.ps1 -Dest $env:TEMP\backup-test` exit 0 y `git bundle verify <bundle>` exit 0; destino interno del repo (no git-ignored) → exit 1; sin `-Dest` con default en el mismo volumen → exit 1 con mensaje accionable; `pwsh -NoProfile -File dev-tools/tests/git-backup.tests.ps1` exit 0.

## Spec (SDD)

- **ref:** plan file Task 2 (`docs/dev/plans/2026-12-21-batch-02-media-y-harness.md:76-93`) + fila Backlog `DIST-07`.
- **delta:** fijar la política de destino externo cuando el destino resuelto está en el mismo volumen que el repo.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Forma de la política same-volume | A: error duro si el destino es mismo volumen **siempre** (rompe el contrato: `$env:TEMP` está en C: y la corrida debe pasar) / B: `-Dest` obligatorio cuando el destino resuelto es mismo volumen (default falla, explícito avisa) / C: solo advertencia (estado actual, gap residual) | B | ✅ decidido-por-evidencia (contrato de la fila exige corrida exitosa a `$env:TEMP` → explícito debe pasar; pre-mortem F1 exige que el default no sea falso-seguro → default falla) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) `-Dest`/`-Keep` mantienen su firma y semántica; (2) el script solo reporta éxito después de `git bundle verify` exit 0; (3) nunca sobreescribe un bundle existente; (4) nunca ejecuta `git push` ni toca remotos; (5) un destino dentro del repo solo se permite si es git-ignored.
- **Comandos de verificación:** `pwsh -NoProfile -File dev-tools/tests/git-backup.tests.ps1` (exit 0, 0 FAIL) + `pwsh scripts/git-backup.ps1 -Dest $env:TEMP\backup-test` + `git bundle verify <bundle>`.
- **Deuda pendiente:** ninguna.

## Recitation (canónico)

> Fuente única: `prompts/recitation-template.md`. Este task file es la vista de datos: `activeGoal` = encabezado; `lastAction` = último step ✅ + Context Save Point; `contract` = Contrato + Invariantes; `nextTask` = siguiente tarea del plan file.

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅: harness `git-backup.tests.ps1` verde (política same-volume, destino interno exit 1, `-Dest` explícito exit 0 + `git bundle verify` exit 0). PSScriptAnalyzer no instalado → no-corrido (declarado). |
| **Commit** | Local `fix(DIST-07): ...` vía `dev-tools/git-commit-isolated.ps1` con `-ExpectPresent`. Sin push. |
| **Release** | N/A — script interno de continuidad, no es crate ni package publicable. |

## Herramientas necesarias
- `pwsh` 7.6.11, `git` 2.51.0.windows.2
- Harness `.tests.ps1` propio (convención `dev-tools/tests/git-commit-isolated.tests.ps1`); Pester 3.4.0 disponible pero el harness existente NO lo usa.
- PSScriptAnalyzer: ausente en el entorno (`Get-Module -ListAvailable PSScriptAnalyzer` → vacío) → verify declarado no-corrido.

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`, `doubt-driven-development` (SDP v3, phase BUILD). `frontend-ui-engineering` devuelta por SDP pero no aplica (sin UI). `git-workflow-and-versioning` además por lista de la fila.

## Investigation Notes
- `$HOME` del proceso hijo sigue a `$env:USERPROFILE` (medido: `pwsh -Command '$HOME'` con USERPROFILE override → `C:\fake-home-test`), así el test puede redirigir el default sin tocar el backup real del owner.
- No hay otro volumen disponible en la máquina de test (solo C:) → el caso «default en volumen distinto» no se puede ejercitar sin `subst`; se deja como rama trivial (solo advertencia) y se declara.
- El plan cita `master-roadmap.md:1457` como deuda original: borrado en `4e831d3e1` → puntero stale; esta tarea ya no depende de él (la premisa se re-verifica en el paso 0 del plan).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 5 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — el script maneja una ruta de filesystem provista por el usuario y produce un bundle con la historia completa. El cambio NO agrega superficie de entrada: reutiliza el pipeline existente (`GetFullPath` + containment check del repo + git-ignore check). Mantener esos checks es parte del contrato (invariante 5).
- [ ] **PERFORMANCE** — no aplica: script one-shot de CLI, sin hot path; el bundle completo ya existe y no cambia.

## Steps

### Step 1: Harness de tests (RED)
- **Archivos:** `dev-tools/tests/git-backup.tests.ps1` (nuevo)
- **Acción:** tres escenarios con la convención del harness existente (repo git throwaway bajo `$env:TEMP`, copia del script en `<repo>/scripts/`, función `Check`, cleanup en `finally`): (a) destino interno no ignorado → exit 1; (b) sin `-Dest` con `$HOME` redirigido al mismo volumen → exit 1 y sin bundle; (c) `-Dest` explícito en mismo volumen → exit 0, 1 bundle y `git bundle verify` exit 0. (b) debe fallar contra el script actual (hoy exit 0).
- **Verify:** `pwsh -NoProfile -File dev-tools/tests/git-backup.tests.ps1` → RED contra HEAD con el harness final: 3 FAIL en (b) (`exits 1 (got 0)`, `pass -Dest`, `no bundle`); GREEN: 11/11 PASS
- **Estado:** ✅ COMPLETED

### Step 2: Política same-volume en el script (GREEN)
- **Archivos:** `scripts/git-backup.ps1`
- **Acción:** si `-Dest` no fue provisto explícitamente (`$PSBoundParameters`) y el default resuelve al mismo volumen que el repo → `Stop-Backup` con mensaje accionable (pasar `-Dest` externo/sincronizado). Si `-Dest` es explícito y mismo volumen → mantener advertencia. Actualizar el comment-help.
- **Verify:** `pwsh -NoProfile -File dev-tools/tests/git-backup.tests.ps1` → exit 0, 0 FAIL
- **Estado:** ✅ COMPLETED

### Step 3: Sincronizar RULES.md §8
- **Archivos:** `docs/dev/workflow/RULES.md` (§8)
- **Acción:** reflejar que el default mismo-volumen se rechaza (una cláusula); sin reescribir la regla.
- **Verify:** `Select-String -Path docs/dev/workflow/RULES.md -Pattern 'git-backup.ps1'` encuentra §8
- **Estado:** ✅ COMPLETED

### Step 4: Contrato manual
- **Archivos:** ninguno
- **Acción:** `pwsh scripts/git-backup.ps1 -Dest $env:TEMP\backup-test` → exit 0; `git bundle verify` del bundle → exit 0; corrida con destino interno → exit 1; corrida sin `-Dest` → exit 1 (policy).
- **Verify:** salidas según contrato
- **Estado:** ✅ COMPLETED

### Step 5: Review P2-01 + commit local
- **Archivos:** los del cambio
- **Acción:** review por `vanta-review` (agente distinto), luego commit con `dev-tools/git-commit-isolated.ps1 -Message "fix(DIST-07): ..." -Paths ... -ExpectPresent "<path>::<fragmento>"`.
- **Verify:** `git log -1 --oneline` → `279e93db3 fix(DIST-07): rechazar el destino de backup por defecto en el mismo volumen`; working tree limpio de mis paths
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna (wave 0).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (contexto fresco, sesión `ses_d6111830affe85JPdHPd0CMy5m` ≠ autor `ses_d611d526affe9bQhhLdssP7CVE`).
- **Tier:** Fast (`scripts/**`, `dev-tools/**`, `docs/dev/**` no matchean los globs adversariales) → verify mecánico + veredicto registrado.
- **Premisa (H-07):** confirmada — `rg -n 'VantaDB-Backups' scripts/git-backup.ps1` → `:14,:24,:29` (working) · `git show HEAD:...` → `:14,:22,:27` (default en C:) · `$HOME` y repo ambos en C:. La fila citaba `:14,27` y omitía `:22`.
- **Enfoque:** ✅ aprobado. Alternativas descartadas con evidencia: error duro siempre rompe el contrato (`$env:TEMP` está en C:), `-AllowSameVolume` es un knob redundante con `-Dest` explícito, default por env var esconde estado. Callers: `rg -n 'git-backup'` → solo docs y el propio script. Límite conocido (techo preexistente): la comparación de volumen es léxica (`GetPathRoot`) → junction/`subst` la puede burlar; upgrade path: comparar serial de volumen.
- **Cómo se probó:** harness 11/11 PASS (re-corrido por el revisor); RED contra HEAD verificado sin tocar el working tree → 3 FAIL en (b), las aserciones distinguen la política del comportamiento previo; contrato real re-ejecutado completo (TEMP exit 0 · bundle verify «is okay» · interno exit 1 · default exit 1); docs gates (`gen-index --check` ✅, `check-docs` ✅, `check-links` ❌ solo links rotos preexistentes ajenos).
- **Checklist anti-hábitos tóxicos:** 10/10 OK (no inventó salidas, no declaró done sin verificar el contrato, no ignoró fallos parciales, no copió sin citar, no degradó chequeos de datos, no tocó WIP ajeno). Nit detectado y corregido: el conteo RED documentado era 2 y el harness final mide 3.
- **Veredicto:** ✅ approve (nits no bloqueantes: uno corregido arriba, el otro opcional descartado por ponytail).

## Notas
- **Re-medición (H-02)** al cerrar: `rg -n 'VantaDB-Backups' scripts/git-backup.ps1` → HEAD `:14,22,27` · working `:14,24,29` — mismo número de hits (3); la fila citaba `:14,27` (omitía el ejemplo `:22`). La premisa «default en C:» se confirma en `:27` (HEAD) y la política ahora lo rechaza.
- Contrato ejecutado en el repo real: `-Dest $env:TEMP\backup-test` → exit 0 (bundle 193.62 MB, 67 refs) · `git bundle verify` → "is okay", exit 0 · destino interno → exit 1 · sin `-Dest` → exit 1 con el mensaje de política.
- Docs gates: `check-docs` ✅ (frontmatter agregado al task file), `gen-index --check` ✅ (regenerado: `docs/index.md` + `llms.txt` solo con la fila DIST-07), `validate-docs-coverage` ✅ 0 gaps. `check-links` ❌ por 5 links markdown rotos preexistentes en archivos ajenos (memg-26, ADR-0070, ADR-0071, investigaciones) — ninguno en mis archivos.
- PSScriptAnalyzer: no instalado → verify declarado no-corrido.
- Decisión de diseño: `-Dest` explícito en mismo volumen sigue permitido con advertencia (el contrato de la fila exige que la corrida a `$env:TEMP` pase, y `$env:TEMP` está en C:).
- `ponytail:` el caso «default en otro volumen» no se testea (no hay otro volumen disponible en la máquina); rama trivial (solo advertencia), upgrade path: `subst` en un job dedicado si alguna vez importa.
