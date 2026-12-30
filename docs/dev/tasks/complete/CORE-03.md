---
title: "CORE-03: Evaluación de partición del core + ADR (solo evaluación, NO mover código pre-1.0)"
kind: task
status: completed
description: "ADR-0071 proposed: mide el acoplamiento del core (298 ficheros, 195.090 L, 74 mods de primer nivel, 6 clusters, gate acyclic rojo), fija 7 criterios de corte, precia 6 opciones y recomienda una sola crate hasta 1.0. Cero cambios de código; la decisión la articula el owner."
---

# CORE-03: Evaluación de partición del core + ADR

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` (Task 14, wave 2)
- **Fuente:** `docs/dev/Backlog.md` fila `CORE-03` (origen: análisis surface-reduction 2026-10-08 §2)
- **Esfuerzo:** 🟡 5d (appetite) · **Prioridad:** 🟠 P1 · **Tipo:** Docs (evaluación de arquitectura + ADR)
- **Turns estimados:** 10-15
- **Medición:** `(Get-ChildItem src -Recurse -File -Filter *.rs).Count` → **298** (fila: 268) · `(Get-Item src/config.rs).Length` → **176742 B** (fila: 99KB) · `(Get-Item src/sdk/api/memory.rs).Length` → **320597 B** (fila: 111KB) · `(Get-ChildItem docs/dev/architecture/adr -File -Filter 'ADR-*.md').Count` → **71 antes de este ADR, 72 después** (fila: 69) · `rg -il "partici" docs/dev/architecture/adr` → 3 ficheros antes de este ADR (ADR-0055, ADR-0057, ADR-0070) y ninguno decide partición del core
- **Creado:** 2026-12-22T00:00
- **last-synced:** 2026-12-22T01:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 — las 2 se resolvieron por evidencia (criterio de corte: ADR §Cut criteria C1-C7; coste: tablas medidas); la decisión del owner es el status `proposed` del ADR, no una incógnita de la tarea
- **Pendientes (downhill):** 0 steps (ADR redactado + gates + review APPROVE + commit)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Ninguno en código: el ADR es referencia futura (precedente ADR-0035, ADR-0070) |
| Callees | Solo lectura: `src/lib.rs`, `src/` (conteos), ADR-0034/0035/0057/0070, `docs/dev/architecture/BOUNDARIES.md`, `.opencode/references/clean-code-clean-architecture.md` Apéndice V.1 |
| Implicaciones | Cero cambios de código, cero cambios de API. Nuevo `ADR-0071` + este task file + regeneración de índices + fila del Backlog al cierre. El ADR queda `proposed`: no obliga a nadie hasta que el owner lo articule |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/architecture/BOUNDARIES.md` (283 L), `ADR-0034` (290 L), `ADR-0035` (64 L), `ADR-0070` (217 L), `src/lib.rs` (265 L), `docs/dev/architecture/adr/README.md`, `ADR-0057:215-254`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno (tarea docs)
- **Archivos que referencian a los editados (referencias entrantes):** `docs/dev/architecture/adr/README.md` (índice generado por `gen-index.mjs`), `docs/index.md` + `llms.txt` (agregados generados), Backlog fila CORE-03
- **Veredicto impacto:** bajo — ningún artefacto compilado cambia; el único riesgo es dejar índices generados stale (mitigado: `gen-index --write` + gates `check-links`/`check-docs`)

## Contrato

"`node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs` exit 0 y existe `docs/dev/architecture/adr/ADR-0071-core-partition.md` con `status: proposed`, criterios de corte, acoplamiento medido (comandos citados), ≥2 opciones y recomendación; `git diff --stat -- src` vacío (cero cambios de código)."

## Spec (SDD)

No aplica `feature-add`: no agrega símbolos públicos nuevos ni toca código (solo `docs/**`). Decisiones del alcance docs:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Status del ADR | proposed (owner decide, Regla 5) / accepted | proposed | ✅ decidido-por-evidencia (`AGENTS.md` Regla 5; plan fila CORE-03: "el ADR lo articula el owner") |
| 2 | Alcance | solo evaluación (0 código) / mover módulos ahora | solo evaluación | ✅ decidido-por-evidencia (plan: "NO mover código pre-1.0"; Apéndice V.1: "No reorganizar carpetas sin ADR") |
| 3 | Numeración | `ADR-0071` (siguiente libre tras 0070) | 0071 | ✅ decidido-por-evidencia (`docs/dev/architecture/adr/` → último `ADR-0070`) |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** el registry de claves vive en el core (ADR-0057:229 «One hierarchy, not two»); `vantadb → vanta-memory` sigue prohibido (ADR-0070:142); nada de `src/` se mueve pre-1.0.
- **Comandos de verificación:** `git diff --stat -- src` → vacío · `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs` → exit 0.
- **Deuda pendiente:** la decisión del owner sobre ADR-0071 (uphill abierta); el split de god files es de FIND-1153 (Plan 4) y de vanta-memory es FIND-1166 (Plan 5) — este ADR decide el mapa, no hace el split.

## Recitation (canónico — estructura única)

- `activeGoal`: CORE-03: evaluación de partición del core + ADR (solo evaluación, no mover código pre-1.0)
- `lastAction`: ADR-0071 escrito (proposed) con acoplamiento medido, 7 criterios y 6 opciones
- `result`: OK ↔ ✅ COMPLETED
- `nextAction`: ninguno (task cerrada); el owner decide sobre ADR-0071
- `contract.verificacion`: `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs` ✅
- `contract.evidencia`:
  - claim: "no existía ADR de partición del core"
    `evidencia`: `rg -il "partici" docs/dev/architecture/adr` → ADR-0055/0057/0070 (prosa ajena) · `rg -c "CORE-03" docs/dev/architecture` → 0
    `confianza`: alta
  - claim: "el core es una sola crate con un solo dep de workspace"
    `evidencia`: `cargo tree -p vantadb --no-default-features --depth 1` → `vantadb-code` únicamente
    `confianza`: alta
  - claim: "el gate de acyclic está rojo por el artefacto Vec↔zeroize"
    `evidencia`: `cargo modules dependencies -p vantadb --lib --acyclic` → exit 1, `circular dependency between alloc::vec::Vec and vantadb::vec::Vec::zeroize` (`src/crypto.rs:176`)
    `confianza`: alta
- `contract.artefactos`: `docs/dev/architecture/adr/ADR-0071-core-partition.md`, este task file
- `contract.invariantes`: ver §Invariantes de dominio
- `contract.deuda`: decisión del owner pendiente (ADR `proposed`)
- `contract.queda_pendiente`: el owner articula la decisión; ninguna otra tarea depende de esto
- `nextTask`: FIND-1175 (siguiente de la wave 2)

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** sin deuda (0 código nuevo; documentación de una frontera existente).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | ADR propuesto con evidencia (comandos reproducibles), criterios de corte, opciones y recomendación; contrato docs verde |
| **Commit** | Commit local `docs(CORE-03): …` por `git-commit-isolated.ps1`, verificación por contenido |
| **Release** | N/A — tarea docs sin release (justificado: no toca artefactos publicados) |

## Herramientas necesarias

- Terminal (PowerShell) para mediciones (`cargo tree`, `cargo modules`, conteos)
- `codegraph_codegraph_explore` / `codebase-memory-mcp_get_architecture` (clusters, boundaries)
- Gates docs: `node scripts/docs/check-links.mjs`, `node scripts/docs/check-docs.mjs`, `node scripts/docs/gen-index.mjs --write`

**Skills cargadas (SDP):** `writing-plans`, `documentation-skill`, `codebase-memory`, `ponytail-review` (fixas de la fila; SDP automatizado no disponible en esta sesión → inferidas del contrato, mismo criterio que el resto del batch).

## Investigation Notes

- Acoplamiento léxico (`use crate::X` agregado por módulo de primer nivel): inbound node 191, error 149, config 97, storage 86, backend 76, sdk 48 · outbound storage 176, sdk 140, server 78, index 56, physical_plan 54, planner 50.
- `vfile` es primitiva compartida: 26 ficheros en 9 módulos la usan (storage 14, index 4, node 2, y crypto/hardware/index_port/lib/lsm/migration 1 cada uno) → si `storage` se extrae, `vfile` no puede irse con él sin partir a indexer.
- Aristas de producción entre las 4 fronteras: `sdk → storage` 14 · `index → storage::vfile*` 3 ficheros de prod · `storage → index` 0 en prod (solo tests, vía `index_port`).
- Clusters Leiden de `src`: 6 con cohesión 0.6151-0.7445, y sus miembros cruzan crate (docs;src;vanta-memory;tests) → no sirven como frontera de partición (consistente con ADR-0035).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 1 — decisión del owner sobre la recomendación de ADR-0071 |
| Pendientes de ejecución (downhill) | 0 — steps ejecutables completos |
| % completado | 100% de la parte ejecutable |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — no aplica: docs-only, sin input de usuario, sin dependencias nuevas, sin FFI/red/storage.
- [x] **PERFORMANCE** — no aplica como medición: docs-only. (El ADR discute coste de compilación como criterio futuro, sin claim numérico propio.)

## Steps

### Step 1: Medir acoplamiento y estado del core
- **Archivos:** `src/` (solo lectura)
- **Acción:** conteos de ficheros/LOC, tamaño por módulo, matriz de `use crate::`, `cargo tree`, `cargo modules --acyclic`, clusters.
- **Verify:** comandos citados en §Metadata/§Investigation Notes reproducidos en sesión.
- **Estado:** ✅ COMPLETED (2026-12-22)

### Step 2: Escribir ADR-0071 (proposed) + regenerar índices
- **Archivos:** `docs/dev/architecture/adr/ADR-0071-core-partition.md` (nuevo), `docs/dev/architecture/adr/README.md` (generado)
- **Acción:** redactar el ADR con criterios, medición, opciones y recomendación; `node scripts/docs/gen-index.mjs --write`.
- **Verify:** `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs` → exit 0.
- **Estado:** ✅ COMPLETED (2026-12-22)

### Step 3: Review P2-01 + commit local
- **Archivos:** los del commit
- **Acción:** review por agente distinto (`vanta-review`), luego `git-commit-isolated.ps1` con `-ExpectPresent`.
- **Verify:** `git show --stat HEAD` acotado a las rutas.
- **Estado:** ✅ COMPLETED (2026-12-22) — review P2-01 ✅ APPROVE en ronda 2; commit local de cierre `docs(CORE-03): ADR-0071 …` (este commit)

## Dependencias

- Ninguna tarea previa: `post-1.0` es el prerequisito declarado de la fila (solo evaluación).
- Solape declarado: FIND-1153 (god files, Plan 4) y FIND-1166 (vanta-memory, Plan 5) consumen el mapa; no dependen de este ADR para empezar.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto fresco)
- **Premisa (H-07):** confirmada en lo esencial, con matices — el revisor re-ejecutó: 298 ficheros, 7 285 L `memory.rs`, 4 313 L `config.rs`, `cargo tree` (solo crate del workspace `vantadb-code`), gates docs exit 0, `git diff -- src` vacío. Matiz: el ciclo que reporta primero el gate acyclic **no es estable entre corridas** (observados `Vec↔zeroize`, `Zeroizing↔Zeroizing::new`, `Artifact↔Artifact::code`); el ADR lo declara así.
- **Enfoque:** ADR de evaluación sin mover código; la decisión queda al owner
- **Cómo se probó:** gates docs (exit 0) + `git diff --stat -- src` vacío + re-medición de cada cifra citada por el revisor (ronda 2 sobre las corregidas)
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas (cada cifra tiene comando), ronda 1 encontró done-sin-verificar en Step 3 (corregido: ahora ⏳ hasta el commit), sin supuestos presentados como evidencia
- **Veredicto:** ✅ ronda 2 APPROVE (`vanta-review`, contexto fresco, modelo distinto; los 9 findings de la ronda 1 corregidos y re-verificados, sin findings nuevos)

## Notas

- Numeración: último ADR existente `ADR-0070` → `ADR-0071` (siguiente libre).
- La fila del Backlog trae cifras de 2026-11-27; este ADR usa las re-medidas 2026-12-22 y lo declara (H-02).
- Review P2-01: ronda 1 CHANGES REQUIRED (9 findings: acyclic no estable, clusters sin scope, `config.rs +0`, steps pre-marcados done, off-by-one del conteo de ADRs, `partici`/`CORE-03` sin calificar, métrica de líneas mezclada, `vfile` y `pub` sin comando citado) → todos corregidos → ronda 2 APPROVE. El `cargo modules --acyclic` reporta un primer ciclo distinto en cada corrida (`Vec↔zeroize`, `Zeroizing↔Zeroizing::new`, `Artifact↔Artifact::code`): es no determinista, y el ADR lo documenta como tal en lugar de fijar uno.
