---
title: "FIND-450: conteos del harness medidos, no citados; refs de CONSTRAINTS exactas"
kind: task
status: in-progress
description: "AUD-10 vivo: .opencode/AGENTS.md citaba `CONSTRAINTS.md` a secas y el fichero real es docs/specs/CONSTRAINTS.md. AUD-08 parcial: SKILLS-MANIFEST.md:13-16 y release-ci.md:40 fijaban conteos que ya envejecieron (196/197, 160, 8 instancias). Se reemplazan por el comando de medición + lectura fechada, y las refs de fichero quedan exactas. Zona: repo separado .opencode (configOpencode)."
---

# FIND-450: audit harness W0

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 18, wave 4)
- **Fuente:** fila `FIND-450` del plan; origen auditoría del harness W0 (AUD-08/09/10, S5-A12)
- **Esfuerzo:** 🟠 2-3d (appetite del plan: 1d)
- **Prioridad:** 🟡 Media
- **Tipo:** Docs (harness `.opencode/`)
- **Turns estimados:** 6
- **Medición:** `Test-Path .opencode/CONSTRAINTS.md` → **False** · `Test-Path docs/specs/CONSTRAINTS.md` → **True** · `(Get-ChildItem $HOME/.agents/skills -Directory).Count` → **341** (326 con SKILL.md) · `(Get-ChildItem .opencode/skills -Directory).Count` → **7** (medido 2026-12-17)
- **Creado:** 2026-12-17T17:31
- **last-synced:** 2026-12-17T17:41
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 4 steps

## Paso 0 (medido, del orquestador)

- AUD-04 **ARREGLADO** (`AGENTS.md:760-774` documenta tokens reales; residuo: `:772` omite la trampa token vs OIDC que explica `release.yml:58-71` → fuera de contrato, anotado).
- AUD-10 **VIVO** — `AGENTS.md:109,113` citan `CONSTRAINTS.md` a secas; el real es `docs/specs/CONSTRAINTS.md`.
- S5-A12 **STALE** (brain 16 confirmado en `opencode.jsonc`; sin acción).
- AUD-08 **PARCIAL** — `SKILLS-MANIFEST.md:13-16` cita 196/197 y 160 global; hoy 7 proyecto y 341/326 global.
- AUD-09 **STALE** (sin acción).

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | lectores del harness: agentes y humanos que cargan `AGENTS.md` / `SKILLS-MANIFEST.md` / `rules/release-ci.md` |
| Callees | `docs/specs/CONSTRAINTS.md` (ref corregida), catálogo `~/.agents/skills/`, `.github/workflows/` (conteo de `continue-on-error`) |
| Implicaciones | no cambia contrato de código ni API; cambia texto normativo del harness. Gate: `node dev-tools/check-harness-contract.mjs --root .` (16 checks) |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.opencode/AGENTS.md` (843 L) · `.opencode/SKILLS-MANIFEST.md` (611 L) · `.opencode/rules/release-ci.md` (42 L) · `.opencode/references/task-system.md` · `.opencode/references/definition-of-done.md` · `.opencode/references/clean-code-clean-architecture.md` Apéndice V
- **Archivos referenciados hacia dentro:** `rg -n 'CONSTRAINTS\.md' .opencode` → 12 hits: exactos ya en `SKILLS-MANIFEST.md:100,287`, `references/floor-guard.md:27`; a secas en `AGENTS.md:109,113`, `agents/vanta-lead.md:119`, `agents/vanta-worker.md:134`, `references/floor-guard.md:13,51,70`. **Solo se corrigen los 2 de `AGENTS.md` (zona del task); el resto queda anotado.**
- **Archivos que referencian a los editados:** `AGENTS.md` es entry point del harness (referenciado por prompts/agentes); `release-ci.md` lo enlaza la tabla de reglas de `AGENTS.md:469`; `SKILLS-MANIFEST.md` lo citan `AGENTS.md:109,262` y `VANTADB-OPERATING-MANUAL.md`. Ninguno se rompe: solo cambia prosa y conteos.
- **Veredicto impacto:** bajo — cambios de texto en 3 `.md`; sin consumidores mecánicos de esos strings (`check-harness-contract.mjs` no valida estos ficheros: sin hits para `SKILLS-MANIFEST|CONSTRAINTS`).

## Contrato

"Las citas de conteo se reemplazan por el comando de medición (o lectura medida fechada) y las refs de fichero son exactas: `rg -n 'CONSTRAINTS\.md' .opencode/AGENTS.md` no devuelve ninguna ruta sin `docs/specs/`; `rg -n '8 instancias' .opencode/rules/release-ci.md` → 0; `node dev-tools/check-harness-contract.mjs --root .` → harness contract holds (16 checks)."

## Spec (SDD)

N/A — 100 % docs: no agrega símbolos públicos, tools, endpoints ni métodos de binding (Phase 1b sin señales). Decisiones técnicas: ninguna abierta; las dos elecciones de redacción se resuelven por evidencia (comando de medición como fuente, lección FIND-825).

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** `.opencode` sigue siendo repo git separado (no mezclar WIP ajeno en el commit); los conteos nunca se re-congelan sin comando; `AGENTS.md` sigue siendo entry point legible y sus reglas 1-11 intactas.
- **Comandos de verificación:** `node dev-tools/check-harness-contract.mjs --root .` → 16 checks ok; `rg -n 'CONSTRAINTS\.md' .opencode/AGENTS.md` → solo `docs/specs/...`; `git -C .opencode show --stat HEAD` → solo los 3 ficheros de la zona.
- **Deuda pendiente:** refs `CONSTRAINTS.md` a secas fuera de la zona (`agents/vanta-lead.md:119`, `agents/vanta-worker.md:134`, `references/floor-guard.md:13,51,70`); lecturas fechadas que envejecen (el comando queda citado).

## Deuda técnica (Regla 6)

Sin deuda: el cambio **reduce** deuda documental (fija comandos en lugar de números) y no introduce código.

## Definition of Done (multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | ✅ contrato verificable (arriba) + medición re-ejecutada |
| **Commit** | ✅ commit atómico local en `.opencode` (índice selectivo; hooks DOC-04 + harness contract) |
| **Release** | N/A — no hay cambio publicable (harness local-only) |

## Herramientas necesarias

- `node dev-tools/check-harness-contract.mjs --root .` (en el repo padre; el hook de `.opencode` corre el mismo con `--root ..`)
- git de `.opencode` con `core.hooksPath=.githooks` (DOC-04 + harness contract)
- Medición PowerShell: `(Get-ChildItem <dir> -Directory).Count`, `rg -n`

**Skills cargadas (SDP):** keywords `harness`, `manifest`, `stale counts` → `incremental-implementation` (slices por fichero), `context-engineering` (jerarquía de contexto), `source-driven-development` (cada ref verificada contra el fichero real). Base `ponytail` ya activa por plugin. `documentation-skill` considerada y descartada: su alcance es `docs/**` del padre, no `.opencode/**`. `campaign-executor`/`progreso` no cargadas: el server no permite claim (contador WIP inflado por task files archivados) y el cierre del plan lo orquesta el padre.

## Investigation Notes

- Los conteos son de directorios, no de SKILL.md: `~/.agents/skills` = 341 dirs / 326 con SKILL.md (2026-12-17); `.opencode/skills` = 7 (2026-12-17). El `6` histórico quedó viejo al sumarse `plan-batch`.
- `continue-on-error` medido 2026-12-17: 36 claves (`^\s*continue-on-error:`) y 0 sin `# CATEGORY:`. La lectura fechada de `AGENTS.md:597` (39/2, 2026-11-27) ya cambió: por eso la regla cita el comando.
- `rg -c 'continue-on-error'` cuenta menciones en comentarios, no instancias (ancla = `^\s*continue-on-error:`).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 4 |
| % completado | 0 % |

## Fases explícitas — SECURITY / PERFORMANCE

- **SECURITY:** no aplica — sin input de usuario, auth, dependencias, FFI ni red; solo edición de prosa en `.md`.
- **PERFORMANCE:** no aplica — sin hot path; el único comando es un gate de CI de ~17 s.

## Steps

### Step 1: Refs exactas de CONSTRAINTS en AGENTS.md

- **Archivos:** `.opencode/AGENTS.md`
- **Acción:** `:109` y `:113` → `docs/specs/CONSTRAINTS.md`; en `:109` se retira el conteo congelado `326 indexadas` (el manifiesto declara sus conteos).
- **Verify:** `rg -n 'CONSTRAINTS\.md' .opencode/AGENTS.md` → solo rutas `docs/specs/...`
- **Estado:** ✅ DONE (2026-12-17): `:109` y `:113` → `docs/specs/CONSTRAINTS.md`; `326 indexadas` retirado.

### Step 2: Conteos de SKILLS-MANIFEST medidos

- **Archivos:** `.opencode/SKILLS-MANIFEST.md`
- **Acción:** en el bloque `:12-16`, declarar la medición vigente con comando y fecha, y fechar los conteos históricos como tales (196/197, 160/139, 33).
- **Verify:** `rg -n 'Get-ChildItem .*skills -Directory' .opencode/SKILLS-MANIFEST.md` → la línea de medición (2 comandos en 1 línea)
- **Estado:** ✅ DONE (2026-12-17): bloque histórico fechado + línea de medición vigente.

### Step 3: Conteo de continue-on-error en release-ci.md

- **Archivos:** `.opencode/rules/release-ci.md`
- **Acción:** `§5` — reemplazar «hoy hay 8 instancias en 4 workflows» por el comando de medición + lectura fechada.
- **Verify:** `rg -n '8 instancias' .opencode/rules/release-ci.md` → 0; `rg -n 'continue-on-error:' .opencode/rules/release-ci.md` → comando citado
- **Estado:** ✅ DONE (2026-12-17): comando + lecturas 36/0 fechadas.

### Step 4: Gate del harness + commit local

- **Archivos:** los 3 de la zona
- **Acción:** `node dev-tools/check-harness-contract.mjs --root .` → 16 checks; commit en `.opencode` con índice selectivo (sin WIP ajeno).
- **Verify:** `git -C .opencode show --stat HEAD` → 3 ficheros
- **Estado:** ✅ DONE (2026-12-17): commit local `64ca78bb96aef83a1ae263ffbf858133cc4a02ca` en `.opencode` (main), 3 ficheros, hooks DOC-04 + harness contract verdes; contenido releído del HEAD.

## Dependencias

- Wave 4 del plan. FIND-456 (wave 5) re-toca `AGENTS.md`/`SKILLS-MANIFEST.md`: esta tarea deja el estado medido, 456 verifica lo restante.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente distinto; tier **Fast** por globs: `.opencode/**` no está en la lista adversarial)
- **Premisa (H-07):** ✅ **CONFIRMADA** por el revisor (2026-12-17, re-ejecutada): `Test-Path .opencode/CONSTRAINTS.md` → False · `Test-Path docs/specs/CONSTRAINTS.md` → True · `(Get-ChildItem $HOME/.agents/skills -Directory).Count` → 341 (326 con SKILL.md) · `(Get-ChildItem .opencode/skills -Directory).Count` → 7 · `rg '^\s*continue-on-error:' .github/workflows/` → 36 (0 sin CATEGORY) · `check-harness-contract` → 16 checks.
- **Enfoque:** reemplazar números congelados por el comando de medición (lección FIND-825); refs de fichero exactas.
- **Cómo se probó:** gate mecánico del harness + `rg` de verificación por step + re-medición de la premisa por el revisor.
- **Veredicto:** ✅ **APPROVE** (ronda 3, 2026-12-17) — rondas 1 y 2 fueron ❌ cambios requeridos (contradicciones de conteo 6-vs-7 y el `326` sin comando) y se corrigieron en la misma zona; el revisor re-ejecutó la premisa y el gate (16 checks) sobre el estado final.

## Notas

- NOTICED BUT NOT TOUCHING (ronda 1 de review cerrada; estos quedan fuera del alcance medido de la fila): `AGENTS.md:772` (residuo AUD-04: falta la trampa «token presente desactiva OIDC»), `AGENTS.md:210,212` y `:597-601` (más copias de conteos viejos y la lectura fechada 39/2), refs a secas a `CONSTRAINTS.md` en `agents/vanta-lead.md:119`, `agents/vanta-worker.md:134`, `references/floor-guard.md:13,51,70`. Candidatos a fila `FIND-*` o a FIND-456/458 si el owner quiere.
- Ronda 1 de review: 2 cambios requeridos aplicados (contradicciones de conteo en `SKILLS-MANIFEST.md:3,605-606` + `AGENTS.md:260-261`; el `326` ahora tiene comando). El trap `exit 1` del `rg -v CATEGORY` quedó anotado en `release-ci.md:40`.
- Ronda 2: requerido el bloque `AGENTS.md:210,212,216` (mismo defecto) → corregido junto con `:178` y `:298`, que tenían la misma copia.
- Nit final del revisor (no bloqueante, no tocado tras el APPROVE): `SKILLS-MANIFEST.md:3,606` agrupan `plan-batch` bajo «vendorizadas» y `:10` define vendorizadas como las de doble copia; redacción a ajustar en FIND-456. `AGENTS.md:597-601` (lectura 39/2 fechada) también es refresh de FIND-456.
- El commit de esta tarea es local y va al repo `.opencode` (configOpencode); nunca push.
