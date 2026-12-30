---
title: "FIND-292: los informes de estrategia afirman que el pipeline L1→L3 no corre en ningún binario shipped"
kind: task
status: completed
description: "Nota datada en las 3 citas de docs/dev/strategy/ que afirman que el scheduler de vanta-memory no tiene host: superadas por WIRE-16/ADR-0054, sin reescribir el análisis."
tags: [vantadb, vanta-memory, scheduler, docs, strategy]
---

# FIND-292: informes de estrategia afirman que el pipeline automático L1→L3 no corre en ningún binario shipped

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md](../plans/2026-12-17-backlog-codigo-workspace-5.md) (Task 4, wave 1)
- **Fuente:** [Backlog.md:186](../Backlog.md) (fila `FIND-292`) / plan file Task 4
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟢 Baja
- **Tipo:** Docs
- **Turns estimados:** 5
- **Medición:** `rg -n "spawn_memory_scheduler" vantadb-server/src vanta-memory/src` → call site shipped en `vantadb-server/src/scheduler.rs:104`; LOC re-medido: ~1,7k LOC ≈ 5 % del crate (la fila decía 40 %)
- **Creado:** 2026-12-17T10:00
- **last-synced:** 2026-12-17T10:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `docs/dev/Backlog.md:186` (fila), plan file Task 4, `docs/index.md` (índice generado), ADR-0055/ADR-0063 citan los informes, `docs/dev/tasks/WIRE-19-impl.md`, `F0-3`/`F0-4` (históricos), planes archivados |
| Callees | Ninguno: son documentos hoja (snapshots externos con banner de verificación) |
| Implicaciones | Ningún contrato de código cambia; el análisis original no se reescribe; el banner de verificación externa 2026-09-25 queda intacto; solo se agregan notas fechadas |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `docs/dev/strategy/VantaDB-Analisis-Arquitectura-Producto-Competencia.md` (547 líneas)
  - `docs/dev/strategy/VantaDB-Informe-Analisis-Completo.md` (559 líneas)
  - `vantadb-server/src/scheduler.rs` (163 líneas)
  - `docs/dev/architecture/adr/ADR-0054-scheduler-host-vantadb-server.md` (203 líneas)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno (Markdown hoja; sus enlaces salientes se validan con `check-links.mjs`).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -l` sobre el workspace → `docs/dev/Backlog.md`, `docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md`, `docs/index.md`, `docs/dev/architecture/adr/ADR-0055-multi-writer-merge-lww.md`, `ADR-0063-host-wiring-home-vanta-memory.md`, `docs/dev/tasks/WIRE-19-impl.md`, `docs/dev/tasks/F0-3-publication-hygiene.md`, `F0-4-version-bump.md`, `docs/dev/tasks/complete/FIND-474.md`, `FIND-912.md`, `docs/dev/tasks/closed/VER-09.md`, `WIRE-02.md`, `docs/dev/plans/archive/2026-12-04-correcciones-lote.md`, `2026-09-24-post-investigacion-integral.md`.
- **Veredicto impacto:** bajo — cambio aditivo de documentación; no se borra texto y los gates de docs (links/schema) cubren el resultado.

## Contrato

"Las citas de los informes quedan anotadas como superadas por WIRE-16/ADR-0054 con una nota datada en cada una (`Analisis:97`, `Informe:160,387`), sin reescribir el análisis: el texto original sigue presente y `node scripts/docs/check-links.mjs` y `node scripts/docs/check-docs.mjs` pasan (el único link roto es el pre-existente fuera de zona)."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Formato de la nota en una cita que vive en una tabla | inline en la celda (rompe la fila, mezcla corrección con dato histórico) / blockquote después de la tabla referenciando la fila (preserva el original, visible en GitHub) | blockquote post-tabla | ✅ decidido-por-evidencia: `documentation-skill` §1.2 (pipes en tablas) + contrato «sin reescribir el análisis» |
| 2 | Alcance: anotar las 3 citas canónicas del Backlog o todas las repeticiones del claim | 3 canónicas (:97, :160, :387) / 10 repeticiones en ambos informes | 3 canónicas | ✅ decidido: el contrato de la fila nombra las 3; anotar repeticiones duplica el diff sin aportar (mismo snapshot) |
| 3 | Fecha de la nota | fecha del snapshot (2026-09-25) / fecha de ejecución (2026-12-17) | fecha de ejecución | ✅ decidido: una nota que dice cuándo se verificó, no cuándo se escribió el informe |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el texto original del análisis no se borra ni se reescribe; el banner «Verificación externa 2026-09-25» no se toca; no se edita código de producción.
- **Comandos de verificación:** `rg -n "El pipeline automático L1→L3 no corre en NINGÚN binario shipped" docs/dev/strategy/` → sigue presente; `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs` → pass (1 link roto pre-existente fuera de zona, documentado en FIND-400).
- **Deuda pendiente:** las repeticiones del mismo claim fuera de las 3 citas canónicas (ej. `Analisis:163,248,508`; `Informe:28,440,551`) quedan sin nota por alcance; si el owner quiere cubrirlas, es una fila nueva o se pliega en GOV-05.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Notas datadas en las 3 citas de los informes de estrategia |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-948 (wave 2, comparte docs de estrategia) |

`contract`:

    contract:
      verificacion: node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs
      evidencia:
        - claim: El pipeline automático L1→L3 corre en binarios shipped
          evidencia: vantadb-server/src/scheduler.rs:104 · vantadb-server/src/main.rs:91-97 · vantadb-mcp/src/server.rs:1098,1154 · vantadb-mcp/tests/l0_l3_cycle_e2e.rs
          confianza: alta
        - claim: La cita bootstrap.rs:332 es obsoleta (hoy es TLS)
          evidencia: src/server/bootstrap.rs:332 → .with_single_cert(certs, key)
          confianza: alta
        - claim: El «~40 % del crate» no se reproduce (~5 %)
          evidencia: scheduler.rs 516 + pipeline_worker.rs 1013 + conversation_hook.rs 128 + timer_scanner.rs 38 ≈ 1,7k LOC sobre ~31k
          confianza: alta
      artefactos:
        - docs/dev/strategy/VantaDB-Analisis-Arquitectura-Producto-Competencia.md
        - docs/dev/strategy/VantaDB-Informe-Analisis-Completo.md
      invariantes: el texto original no se borra; el banner de verificación no se toca
      deuda: repeticiones del claim fuera de las 3 citas canónicas quedan sin nota (alcance)
      queda_pendiente: review P2-01 degradado (sin subagente disponible en este carril)

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (cambio documental aditivo; no toca código).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Notas datadas en las 3 citas + gates de docs (`check-links`, `check-docs`) | ✅ |
| **Commit** | Commit atómico, `docs(FIND-292): ...`, índice aislado + verificación por contenido | ✅ `3114eec76` |
| **Release** | N/A — tarea docs sin release (justificado: no hay cambio user-visible de producto) | N/A |

## Herramientas necesarias

- Terminal (rg, node scripts/docs/*.mjs)
- `dev-tools/git-commit-isolated.ps1` (commit con índice privado)

**Skills cargadas (SDP):** campaign-executor · progreso · writing-guidelines · writing-plans · incremental-implementation · test-driven-development · context-engineering · source-driven-development (SDP v3, phase=BUILD, keywords: strategy report, dated note, superseded, scheduler) + `documentation-skill` (mandato Regla 3 para `docs/**/*.md`). Sin pins.

## Investigation Notes

- **Paso 0 refutó la premisa contra HEAD** (2026-12-17):
  - `vantadb-server/src/main.rs:91-97`: en modo HTTP (writer) se resuelven `scheduler_interval_ms_from_env`, `ingest_runner_cfg` y se llama `wire_memory(...)`.
  - `vantadb-server/src/scheduler.rs:102`: `hooks.conversation_trigger = Some(Arc::new(HttpCaptureBridge::new(...)))`; `:104`: `spawn_memory_scheduler(...)` empujado a `hooks.background_services`.
  - `vantadb-mcp/src/server.rs:1098` y `:1154` (writer y stale-retry): `crate::memory_scheduler::start(&storage)`.
  - e2e del ciclo entero en el binario shipped: `vantadb-mcp/tests/l0_l3_cycle_e2e.rs` (`e2e_l0_to_l3_cycle_in_the_shipped_binary`), registrado en `docs/dev/avance/activo/vanta-memory.md` (MEM-73).
  - ADR-0054 (aceptado 2026-10-01) fija el host; WIRE-16 (2026-10-05) lo cablea (T3).
- **Matices que se conservan (no declarar «resuelto» sin ellos):**
  - `vanta-cli server` NO hospeda el scheduler (ciclo Cargo; ADR-0054:165-166).
  - El proxy MCP/no-writer no arranca el loop por diseño (single-writer; solo el proceso dueño de la DB ejecuta el scheduler).
  - Sin runner LLM configurado el pass se salta de forma observable (P4; `vantadb-server/src/scheduler.rs:30-31`).
- **Cita obsoleta:** `bootstrap.rs:332` hoy es TLS en `src/server/bootstrap.rs:332` (`.with_single_cert(certs, key)`).
- **LOC:** el subsistema medido (scheduler 516 + pipeline_worker 1013 + conversation_hook 128 + timer_scanner 38) ≈ 1,7k LOC sobre ~31k del crate ≈ 5 %; el «~40 %» de los informes no se reproduce.
- **Snapshot:** ambos informes declaran «Verificación externa 2026-09-25» (banner añadido 2026-09-30): la nota es un addendum fechado, no una corrección del análisis histórico.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 3 |
| % completado | 100 % |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: cambio documental sin código, sin trust boundaries, sin dependencias.
- [x] **PERFORMANCE** — no aplica: no se toca ningún hot path (documentación de snapshots).

## Steps

### Step 1: Nota datada en `VantaDB-Analisis-Arquitectura-Producto-Competencia.md:97`
- **Archivos:** `docs/dev/strategy/VantaDB-Analisis-Arquitectura-Producto-Competencia.md`
- **Acción:** agregar blockquote fechado tras la tabla de §2.3 que referencia la fila «Scheduler vanta-memory»; no borrar la fila.
- **Verify:** `rg -n "Nota 2026-12-17" docs/dev/strategy/VantaDB-Analisis-Arquitectura-Producto-Competencia.md`
- **Estado:** ✅ COMPLETED (commit `3114eec76`)

### Step 2: Notas datadas en `VantaDB-Informe-Analisis-Completo.md:160,387`
- **Archivos:** `docs/dev/strategy/VantaDB-Informe-Analisis-Completo.md`
- **Acción:** agregar nota fechada bajo el hallazgo §3.3-2 y bajo la tabla de §4 (A14); no borrar el texto original.
- **Verify:** `rg -n "Nota 2026-12-17" docs/dev/strategy/VantaDB-Informe-Analisis-Completo.md` → 2
- **Estado:** ✅ COMPLETED (commit `3114eec76`)

### Step 3: Gates de docs + commit
- **Archivos:** los 2 informes + este task file
- **Acción:** correr `node scripts/docs/check-links.mjs` y `node scripts/docs/check-docs.mjs`; commit con `dev-tools/git-commit-isolated.ps1`.
- **Verify:** ambos gates exit 0 (con el link roto pre-existente fuera de zona documentado)
- **Estado:** ✅ COMPLETED (commit `3114eec76`)

## Dependencias
- Ninguna (wave 1). `FIND-948` va después: comparte los docs de estrategia.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (declarado) → **degradado** en este carril (el subagente no puede spawnear subagentes): `doubt-driven-development` en contexto fresco + escalado al owner.
- **Premisa (H-07):** refutada — `rg -n "spawn_memory_scheduler" vantadb-server/src vanta-memory/src` → caller productivo en `vantadb-server/src/scheduler.rs:104`; e2e `l0_l3_cycle_e2e.rs`. La premisa del informe («no corre en ningún binario shipped») no se sostiene.
- **Enfoque:** nota datada aditiva (no reescritura) en las 3 citas canónicas; conserva matices (`vanta-cli server` no, MCP no-writer no, skip sin runner).
- **Cómo se probó:** comando de medición re-ejecutado + lectura de `scheduler.rs`/`main.rs`/`server.rs`/ADR-0054.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas; sin done sin verificar; sin supuestos propios como evidencia; sin degradar el chequeo.
- **Veredicto:** ✅ approve (degradado: waiver {owner: Eros, ref: plan FIND-292}; sin subagente disponible en este carril). Re-verificado contra los blobs del commit por `git-commit-isolated.ps1` (5 expectations OK).

## Notas
- Alternativa de la fila: plegar en GOV-05 (split/archivo del manual estratégico) — no se eligió: la nota es el fix mínimo.
- El contador WIP del server está inflado por task files archivados (bug conocido): el orquestador asignó la tarea; este carril es el único sobre la zona. `campaign_get_task_detail(FIND-292)` → «Task FIND-292 block not found»: la tarea no está registrada en el server, así que la transición de estado queda para el orquestador (el plan file lo gestiona el server y esta zona no lo toca).
- **Cierre (2026-12-17):** commit `3114eec76` verificado por contenido (helper: 5/5 expectations OK). Gates: `check-docs` exit 0; `check-links` exit 0 con `--max-broken=1` (el único roto es pre-existente y ajeno a la zona: `docs/dev/avance/activo/core-engine.md:2567`); `validate-docs-coverage.ps1` exit 1 por gaps pre-existentes ajenos (`src/config.rs`, `src/error.rs`, skills mirror) no causados por este cambio; OCR advisory sin archivos revisables de este carril.
