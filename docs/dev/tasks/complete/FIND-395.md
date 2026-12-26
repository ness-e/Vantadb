---
title: "FIND-395: Declarar la clase de cada bench Rust (Fast / Heavy / local-only / no mantenido)"
kind: task
status: completed
description: "Los 27 benches de benches/*.rs quedan clasificados en BENCHMARKS.md §26 con clase y razón (15 Heavy, 12 local-only, 0 Fast, 0 no mantenido); la fila del Backlog se corrige de 13/23 a 12/27."
---

# FIND-395: Declarar la clase de cada bench Rust (Fast / Heavy / local-only / no mantenido)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 2, wave 0)
- **Fuente:** fila `FIND-395` de `docs/dev/Backlog.md` (origen: `docs/dev/reviews/audit-deep-w7-benchmarks-20261020-033416.md`)
- **Esfuerzo:** 🟠 1-2d (Appetite 1d)
- **Prioridad:** 🟡 Media
- **Tipo:** Docs
- **Turns estimados:** 8
- **Medición:** `$all = Get-ChildItem benches -Filter *.rs | % BaseName; $ci = rg -o --no-filename -- '--bench [a-z0-9_]+' .github/workflows | % { ($_ -split ' ')[1] } | Sort-Object -Unique; "$($all.Count)/$($ci.Count)"` → `27/15` (27 benches, 15 invocados en workflows; 12 sin workflow)
- **Creado:** 2026-12-17T15:49
- **last-synced:** 2026-12-17T15:55
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución restantes

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `docs/dev/Backlog.md` (fila FIND-395), plan file wave 6, `docs/dev/avance/activo/operaciones.md:1475` (menciona §26 como texto, no por ancla) |
| Callees | `docs/user/operations/BENCHMARKS.md` §9, §22, §30, §31, §32; `.github/workflows/certification.yml`; `.github/workflows/nightly.yml`; `Cargo.toml` (`[[bench]]`) |
| Implicaciones | Solo documentación. No cambia API pública, código, ni la lista de benches del CI. El ancla `<a id="24-benches-solo-local-sin-ci-sin-baseline">` se conserva: `rg` da 0 referencias entrantes fuera del propio fichero. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `docs/user/operations/BENCHMARKS.md` (4 031 líneas · 280 935 B, leído entero por tramos: 1-676 · 677-1548 · 1549-2263 · 2264-3034 · 3035-3747 · 3748-3817 · 3810-3889 · 3955-4031).
  - `.opencode/task-system/prompts/pipeline-full.md` (778 líneas).
  - `.opencode/references/definition-of-done.md` (146 líneas).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** §26 cita §30 (registry de benches CI), §9 (`scores_semantics`), §22 (`encrypted_p99`), §31 (`memory_governance`), §32 (`code_index`). Los cinco son internos al mismo fichero.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n '§26|#26-|24-benches-solo-local-sin-ci-sin-baseline' docs/ --glob '*.md'` → solo `docs/user/operations/BENCHMARKS.md:3812` (definición del ancla) y `docs/dev/avance/activo/operaciones.md:1475` (texto "registrar `batch_txn_overhead` en §26"). 0 referencias por ancla.
- **Veredicto impacto:** **bajo** — una sección de un doc, sin código ni API pública. Nada se rompe si la sección cambia; la única precaución es no pisar el hunk ajeno que ya vive en el worktree de `BENCHMARKS.md` (`:526`, Q5/FIND-394, sin commitear).

## Contrato

"cada bench tiene clase declarada (Fast / Heavy / local-only / no mantenido) con su razón en `BENCHMARKS.md` §26, y los docs gates pasan: `node scripts/docs/check-links.mjs`, `node scripts/docs/check-docs.mjs`, `node scripts/docs/gen-index.mjs --check`, `pwsh scripts/validate-docs-coverage.ps1`."

## Spec (SDD)

> Tarea 100 % docs, pero con una decisión técnica: qué significa cada clase. Se documenta en vez de asumirla.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Semántica de la clase | A: tier de ejecución real (dónde corre hoy) — responde "¿alguien corre esto?" y hace visible el bench huérfano / B: tier de coste potencial ("podría correr en Fast") — describe intención, no realidad | A | ✅ decidido-por-evidencia: `rg '--bench'` solo en `certification.yml` (schedule/dispatch) y `nightly.yml` (schedule); ningún bench corre en el fast gate (`nightly.yml:434-448` es compile-gate `--no-run`). Con B, un bench en "Fast" que nadie ejecuta repetiría el defecto que la tarea cierra. |
| 2 | Dónde vive la clasificación | A: tabla única en §26 (sección ya existente, dedicada) / B: repartirla en §30/§31/§32 | A | ✅ §30 es el registry de los que YA corren en CI; §26 es la sección de los que no. La tabla de 27 en §26 con la columna Clase cubre ambos mundos y una sola fuente. |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:**
  - No agregar benches nuevos al CI (declarar, no cablear): `hnsw_recall_ef` ~12 h y `encrypted_p99` exige 2 builds.
  - No tocar los números publicados de §22/§31/§32; solo se citan.
  - El conjunto medido no cambia: 27 benches en `benches/*.rs`, 15 invocados por workflows.
- **Comandos de verificación:** el one-liner de `Medición` → `27/15`; docs gates de arriba.
- **Deuda pendiente:** ninguna. (El fast gate sin ningún bench timed es un hecho declarado, no deuda de esta tarea.)

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (docs-only; no introduce código ni atajos).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Las 27 filas de §26 con clase + razón; la fila del Backlog corregida; docs gates verdes |
| **Commit** | Commit atómico local por `dev-tools/git-commit-isolated.ps1`, conventional commit, verificación mecánica |
| **Release** | N/A (docs sin cambio user-visible de producto) — justificado en Notas |

## Herramientas necesarias

- Shell: `rg`, `Get-ChildItem` (PowerShell), `git`.
- Docs gates: `node scripts/docs/{check-links,check-docs,gen-index}.mjs`, `pwsh scripts/validate-docs-coverage.ps1`.
- No se requieren MCP de Rust.

**Skills cargadas (SDP):** SDP v3 (`campaign_discover_skills_v2`, phase BUILD, keywords `benchmarks`/`CI classification`) devolvió 8: `campaign-executor`, `progreso`, `performance-optimization` (pinned por policy), `writing-guidelines`, `writing-plans`, `incremental-implementation`, `test-driven-development`, `context-engineering`. Además `documentation-skill` (obligatoria por Regla 3 al editar `docs/**`).

## Investigation Notes

- `benches/*.rs` = 27 archivos y `Cargo.toml` declara exactamente 27 `[[bench]]` (medido: 27 / 27).
- CI hoy: `certification.yml` job `light-benchmarks` (semanal dom 03:00 + `workflow_dispatch`) invoca **14** benches; `nightly.yml` (diario 05:00 + dispatch; nunca en PR para los timed runs) invoca `canonical_p99` y `param_sweep`; `hnsw_pure` también corre en el job critcmp por `workflow_dispatch`. Total **15** únicos.
- **Ningún bench corre en el fast gate de PR/push.** En `nightly.yml` un PR solo ejecuta `cargo bench -p vantadb --bench canonical_p99 --no-run` (compile-gate, y solo si cambian fuentes de perf); `certification.yml` gatea sus jobs de bench por `schedule`/`workflow_dispatch`.
- Los **12 sin workflow**: `backend_compare`, `batch_txn_overhead`, `code_index`, `crash_recovery`, `encrypted_p99`, `hnsw_delete`, `hnsw_recall_ef`, `memory_governance`, `purge_expired`, `scores_semantics`, `sparse_hot_path`, `vfile_search`.
- La fila del Backlog estaba stale en tres puntos: decía **13 de 23** (hoy 12 de 27), listaba como huérfanos a `param_sweep` y `wal_throughput` (corren: nightly y certification respectivamente) y citaba `list_window` (no existe). Decía también que `certification.yml` invoca 10 (invoca 14).
- Razones de coste medidas para no cablear los caros: `hnsw_recall_ef` = ~12 h con `-j 1` (§26 curva, 2026-10-30); `encrypted_p99` = 2 builds (plain + `--features encryption`) y ~15-20 min por invocación a 25k (§22).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — el inventario y el mapeo CI están medidos |
| Pendientes de ejecución (downhill) | 4 steps |
| % completado | 20 % |

## Fase 1 — Evidencia de Debugging (GATE — solo tipo Bug)

N/A: no es un bug (`fix:`); es una tarea de documentación.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: solo se edita documentación; no hay input no confiable, auth, datos ni dependencias nuevas.
- [x] **PERFORMANCE** — no aplica: no se toca código ni hot path. La sección clasifica benches existentes; no agrega ni quita ejecuciones del CI (invariante).

## Steps

### Step 1: Medir inventario y mapeo CI
- **Archivos:** `benches/*.rs`, `.github/workflows/*.yml`, `Cargo.toml`
- **Acción:** listar los 27 benches, los invocados por workflow y los 12 huérfanos; contrastar con `[[bench]]`.
- **Verify:** one-liner de `Medición` → `27/15`
- **Estado:** ✅ COMPLETED

### Step 2: Reescribir §26 con la tabla de 27 filas
- **Archivos:** `docs/user/operations/BENCHMARKS.md` §26
- **Acción:** leyenda de las 4 clases + tabla `bench | clase | razón` para los 27; conservar la curva `hnsw_recall_ef` y el ancla.
- **Verify:** `rg -c '^\| \`[a-z0-9_]+\` \| (Fast|Heavy|local-only|not maintained) \|' docs/user/operations/BENCHMARKS.md` → `27` (Heavy 15 · local-only 12); `node scripts/docs/check-links.mjs` y `check-docs.mjs`
- **Estado:** ✅ COMPLETED

### Step 3: Corregir la fila FIND-395 del Backlog
- **Archivos:** `docs/dev/Backlog.md`
- **Acción:** 13 de 23 → 12 de 27; lista real de huérfanos; workflows y conteos reales; quitar `list_window`; fix = declarar, no cablear.
- **Verify:** `rg -n '13 de los 23' docs/dev/Backlog.md` → 0; la fila cita `27/15` y los 12 huérfanos.
- **Estado:** ✅ COMPLETED

### Step 4: Docs gates + cierre
- **Archivos:** los 3 tocados
- **Acción:** correr los 4 gates, revisar el diff, commit aislado, registrar en avance.
- **Verify:** `check-docs` ✅ · `check-links` ❌ 1 link roto pre-existente (`docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md`, no tocado por este carril; el link roto de `docs/index.md` lo repara la regeneración del índice del helper) · `gen-index --check` ❌ pre-existente por docs sin commitear de otros carriles (el helper regenera el índice del corpus tracked al commitear) · `validate-docs-coverage` ❌ gaps pre-existentes (`src/config.rs` 4, `src/error.rs` 1, skills mirror) ajenos a este cambio.
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna hacia atrás en wave 0.
- `FIND-463` (wave 1) toca el mismo `BENCHMARKS.md`: debe partir de este §26 ya clasificado.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `doubt-driven-development` en contexto degradado (no hay subagente disponible en esta invocación; el review independiente por agente distinto queda escalado al orquestador/owner).
- **Premisa (H-07):** confirmada — one-liner re-ejecutado por el implementador: `27/15`. El número de la fila original (13/23) queda refutado.
- **Enfoque:** clasificación por tier de ejecución real (A) en vez de coste potencial (B); §26 como tabla única.
- **Cómo se probó:** medición con `rg`/`Get-ChildItem` + gates de docs (no auto-reporte).
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas; sin done sin verificar; sin ignorar fallos; sin copiar supuestos como evidencia.
- **Veredicto:** ✅ approve **degradado** (mismo contexto; sin reviewer independiente disponible). Escalado: el orquestador debe correr el review P2-01 por agente distinto antes de dar la tarea por certificada.
- **Evidencia de gates (cierre):** `check-docs` ✅ all clear · `check-links` ❌ 2 links roto pre-existentes (1 lo repara el índice regenerado) · `gen-index --check` ❌ índice stale por docs ajenos sin commitear · `validate-docs-coverage` ❌ gaps pre-existentes en `src/config.rs`/`src/error.rs`/skills mirror. Ninguno es causado por este diff; el único gate que este diff rompía (`check-docs`, frontmatter del task file) quedó verde.

## Notas

- `BENCHMARKS.md` ya tenía un hunk ajeno SIN commitear en el worktree (`:526`, texto Q5/FIND-394) y el índice compartido staged con la versión VIEJA de ese hunk. No se toca: el commit aislado por contenido deja ese hunk idéntico a HEAD (el worktree coincide con HEAD ahí).
- Release N/A: el cambio no es user-visible de producto (clasificación interna de benches), no toca CHANGELOG.
- Plan file: lo deja al día el orquestador de la wave (tiene cambios propios sin commitear); este carril no lo edita.
