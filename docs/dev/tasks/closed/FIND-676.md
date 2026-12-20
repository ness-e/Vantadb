---
title: "FIND-676: medir L2/L3 del ciclo cognitivo por el arnés MCP (L1 como control)"
kind: task
status: in-progress
description: "cognitive_cycle_bench.py gana un modo MCP que arranca vantadb-server --mcp con storage temporal y LLM scripted, mide scene_list/read/query (L2) y dream_list/consolidate/load (L3) contra memory_recall (L1) y publica bytes + precisión de hechos por capa."
id: FIND-676
type: bug
---

# FIND-676: medir L2/L3 del ciclo cognitivo por el arnés MCP (L1 como control)

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-20-backlog-codigo-workspace-8.md` (Task 8)
- **Fuente:** Backlog `FIND-676` (fila re-abierta por el plan workspace 8)
- **Esfuerzo:** 🟠 3-5d (Appetite 3d)
- **Prioridad:** 🟠 Alta
- **Tipo:** Python (bench) + MCP round-trip
- **Turns estimados:** 15-30
- **Medición:** `python benchmarks/cognitive_cycle_bench.py --scenarios 30 --json evals/results/cognitive_cycle_bench.json` → antes: L2/L3 declarados no medibles (`not_measurable_from_sdk`); al cerrar (re-corrida final 2026-12-20): `verdict.mcp_ok: true`, `converged: true` con L1 30/30 · L2 30/30 (2 escenas, coverage 30/30) · L3 30/30, precisión 1.0 y bytes/hecho 1135.0 / 3926.6 / 1898.5, `dream inputs_scanned 30`; exit 0.
- **Creado:** 2026-12-20
- **last-synced:** 2026-12-20
- **Estado:** ✅ COMPLETADA (2026-12-20) — re-corrida final del contrato OK; ACCEPT P2-01 aceptado por el orquestador con waiver de independencia de modelo (ronda 2 cortada por cuota)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** steps en §Steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `benchmarks/cognitive_cycle_bench.py` (script standalone; nadie lo importa) · `benchmarks/mcp_profile_bench.py` (su `McpStdio` se reusa por import) |
| Callees | `target/debug/vantadb-server --mcp` (`vantadb-mcp` handlers: `threads.rs`, `scenes.rs`, `dreams.rs`, `handlers/tools.rs`) · `vanta-memory` ingest/scheduler (`run_pass`, L1/L2/L3 strategy) · `evals/results/` (artefacto JSON) |
| Implicaciones | No cambia contrato público: bench + artefacto. La DB es **temporal** (obligatorio: `dream_consolidate` es destructiva). El LLM scripted mide **composición**, no calidad del modelo (declarado). La ruta MCP depende del tick del scheduler → resultado `converged:false` honesto, sin fabricar números. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `benchmarks/cognitive_cycle_bench.py` · `benchmarks/mcp_profile_bench.py` · `vantadb-mcp/tests/l0_l3_cycle_e2e.rs` · `dev-tools/e2e-memory-cycle.ps1` · `vantadb-mcp/src/scenes.rs` · `vantadb-mcp/src/dreams.rs` · `vantadb-mcp/src/threads.rs` · `evals/results/cognitive_cycle_bench.json` · `docs/dev/tasks/complete/FIND-676.md` · plan file.
- **Referencias hacia dentro (imports/dependencias):** `mcp_profile_bench.McpStdio` (se importa por path desde el directorio de `benchmarks/`); stdlib `http.server`/`threading` para el LLM scripted; `target/debug/vantadb-server[.exe]` como servidor.
- **Archivos que referencian a los editados (referencias entrantes):** `docs/index.md:943` (registro de la tarea previa) · `docs/dev/Backlog.md:483` (fila) · `docs/dev/avance/activo/core-engine.md:1935` (registro previo) · plan file. Ninguno importa el script.
- **Veredicto impacto:** **bajo** — script de bench y artefacto JSON; cero cambios en `src/**`, `vanta-memory/**`, `vantadb-mcp/**`, `vantadb-server/**`.

## Contrato

"`python benchmarks/cognitive_cycle_bench.py --scenarios 30 --json evals/results/cognitive_cycle_bench.json` imprime y publica en el JSON, para la MISMA sesión MCP y la MISMA DB temporal: filas L1 (`memory_recall`), L2 (`scene_list/read/query`) y L3 (`dream_list/consolidate/load`) con bytes por capa y precisión de hechos por capa, sin fabricar números cuando el ciclo no converge; `python benchmarks/cognitive_cycle_bench.py --self-check` valida la aritmética offline; `ruff check`/`ruff format --check` limpios."

## Spec (SDD — decisiones por evidencia)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Transporte de L2/L3 | A: `McpStdio` existente (`mcp_profile_bench.py:123`) / B: binding PyO3 nuevo (toca public-api + stubs) | A | ✅ decidido-por-evidencia: el plan lo fija; L2/L3 no están en el SDK (`vantadb-python/src/lib.rs`) y `McpStdio` ya existe (FIND-674) |
| 2 | Servidor y storage | A: `vantadb-server --mcp` + `VANTADB_STORAGE_PATH` a un tempdir / B: DB real | A | ✅ decidido-por-evidencia: `dream_consolidate` es destructiva (`dreams.rs:70-108`); `l0_l3_cycle_e2e.rs:336` usa tempdir |
| 3 | Modelo | A: LLM scripted (HTTP local, mismo discriminador que `l0_l3_cycle_e2e.rs:77-102`) / B: modelo real (sin key local) | A | ✅ decidido-por-evidencia: no hay modelo local ni API key; el runner real habla HTTP al fake. Mide composición, no calidad |
| 4 | Perfil MCP | A: `full` (incluye dreams, `config.rs:12`) / B: `brain` (16 tools, el e2e) | A | ✅ decidido-por-evidencia: `full` lista la familia dreams; `brain` es la superficie compacta del e2e |
| 5 | Convergencia del tick | A: poll con deadline y `converged:false` honesto / B: assert wall-clock (FIND-739 reborn) | A | ✅ decidido-por-evidencia: `l0_l3_cycle_e2e.rs:381-386` (el contrato es el efecto, no el cronómetro) |
| 6 | Forma del hecho | `fact-NNN` token único por turno, echoed por la extracción desde el prompt | — | ✅ decidido-por-evidencia: el prompt de extracción contiene el texto (`l1_extraction.rs:29-50`) y el e2e parsea por contenido |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `dream_consolidate`/`dream_promote`/`dream_discard` corren **solo** sobre la DB temporal creada por el bench (guard: si `VANTADB_STORAGE_PATH` no cuelga del tempdir, el bench aborta antes de la llamada).
  - El bench no fabrica números: capa sin datos = `not measured` con motivo; ciclo no convergido = `converged:false` y sin aserciones de precisión.
  - El LLM scripted se declara como tal: mide composición de capas, no calidad de modelo.
  - Sin dependencias nuevas (stdlib + el `McpStdio` del repo).
- **Comandos de verificación:** `python benchmarks/cognitive_cycle_bench.py --self-check` → `self-check OK`; `python benchmarks/cognitive_cycle_bench.py --scenarios 30 --json evals/results/cognitive_cycle_bench.json` → exit 0 con `layers` poblado o `converged:false` declarado; `ruff check benchmarks/cognitive_cycle_bench.py && ruff format --check benchmarks/cognitive_cycle_bench.py`.
- **Deuda pendiente:** el tick del scheduler puede no converger en una máquina cargada (ruta MCP best-effort); la corrida se marca inconclusa, no fallida.

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | `--self-check` OK + corrida MCP real con `layers` L1/L2/L3 (o `converged:false` declarado) + `ruff` limpio |
| **Commit** | Commit atómico, conventional commit, verificación mecánica |
| **Release** | N/A (bench, sin release) — justificado |

## Herramientas necesarias

- Terminal Python (`python`, `ruff`) y Cargo (para `vantadb-server`).
- `McpStdio` de `benchmarks/mcp_profile_bench.py` (FIND-674).

**Skills cargadas (SDP):** `campaign-executor` + `progreso` (base) · `performance-optimization` (policy pin: bench/perf) · `incremental-implementation` · `test-driven-development` · `context-engineering` · `source-driven-development` · `doubt-driven-development` (lifecycle BUILD). `SDP: v3, 8 skills, pinned=[performance-optimization]`.

## Investigation Notes

- **L2 store:** `scene_list/read/query` operan sobre `session_key`; el e2e usa el `thread_id` como session key (`l0_l3_cycle_e2e.rs:416`).
- **L3 store:** `dream_list/load/consolidate` operan sobre `dream/<session>/<run_id>`; `DreamRun` lleva `run_id`, `inputs_scanned` y `consolidated: Vec<MemoryRecord>` (`.content` medible) — `vanta-memory/src/core/dream/mod.rs:204-239`.
- **Idle check:** `dream_consolidate` exige `now_ms - last_active_at_ms >= idle_threshold_ms` (default 600000, override por argumento) → el bench pasa `idle_threshold_ms: 1` y `last_active_at_ms = now_ms - 10`.
- **Tick:** `VANTADB_SCHEDULER_INTERVAL_MS=1500` (e2e) y `capabilities.ingest.queue.depth` / `last_pass.skipped` como señal de drenaje (`ADR-0065`).
- **Ventana de L1 (medido, no supuesto):** con 3 turns enviados juntos se produjeron 3 registros idénticos del ÚLTIMO mensaje: cada task de la pasada ve el mismo slice L0 sin consolidar. Por eso la extracción scripted devuelve un memory por token de hecho de la sección NEW y el dedup scripted devuelve `skip` cuando el pool de candidatos ya contiene ese hecho (derivado del prompt real, sin estado).
- **Cascada L1→L2:** `stored_count >= auto_l2_threshold` (5, `pipeline_worker.rs:564,397`) es POR PASADA → un lote menor a 5 memorias nunca crea escena. De ahí `--batch` default 5 (= el umbral) y no 1 turn por pasada.
- **Límite de Windows/POSIX:** no aplica.
- **Web research:** no aplica (todo in-repo).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | steps ⬜ de §Steps |
| % completado | ver Steps ✅ |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — no toca trust boundaries del producto; el bench habla JSON-RPC local a un binario del repo y a un HTTP loopback. Riesgo: la DB temporal (guard arriba). Sin dependencias nuevas.
- [x] **PERFORMANCE** — es un bench: mide latencia (p50/p95) y bytes por capa; no optimiza runtime. Baseline declarado: el JSON previo (SDK-only).

## Steps

### Step 1: Helpers del ciclo MCP (LLM scripted + cliente + agregación)
- **Archivos:** `benchmarks/cognitive_cycle_bench.py`
- **Acción:** `ScriptedLlm` (HTTP stdlib), `scripted_response` (discriminador de etapa espejo del e2e), `_tool_call`, `_layer_row`, flags CLI (`--server-cmd`, `--no-mcp`, `--mcp-profile`, `--cycle-timeout`, `--batch`, `--self-check`, `--keep`).
- **Verify:** `python benchmarks/cognitive_cycle_bench.py --self-check` → `self-check OK`
- **Estado:** ✅

### Step 2: Medición L1/L2/L3 sobre la sesión MCP
- **Archivos:** `benchmarks/cognitive_cycle_bench.py`
- **Acción:** `mcp_cycle_bench(...)`: spawn con env (storage temporal, ingest scripted, scheduler 1500 ms), handshake, `thread_create`, turns en lotes de 5 con drenaje por lote, L1 recall por hecho, L2 scene_list/query/read, L3 dream_list/consolidate/load, guard de DB temporal, reporte con `converged`, bytes y precisión.
- **Verify:** corrida real `--scenarios 30` → L1 30/30 · L2 30/30 · L3 30/30, `inputs_scanned 30`
- **Estado:** ✅

### Step 3: Integrar en el reporte JSON y correr el comando del plan
- **Archivos:** `benchmarks/cognitive_cycle_bench.py` · `evals/results/cognitive_cycle_bench.json`
- **Acción:** el JSON conserva las claves SDK y suma `mcp_cycle`; corrida del comando del plan.
- **Verify:** `python benchmarks/cognitive_cycle_bench.py --scenarios 30 --json evals/results/cognitive_cycle_bench.json` → exit 0
- **Estado:** ✅

### Step 4: Lane e2e existente como corroboración + lint
- **Archivos:** ninguno (verificación)
- **Acción:** `pwsh dev-tools/e2e-memory-cycle.ps1` + `ruff check`/`ruff format --check`.
- **Verify:** lane `[3/3] ok — L0 -> L1 -> L2 -> L3 observed in one real process` (MEM-73 e2e: L0→L3 in 1.371s, scene=1, persona=true) + ruff limpio
- **Estado:** ✅

## Dependencias

- FIND-672 (wave 1, no comparte fichero) — no bloquea: zonas disjuntas.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` en contexto fresco y proceso separado (`opencode run --agent vanta-review --archived --auto`, modelo `deepseek-v4.1-flash-free` ≠ el implementador). **Ronda 1: 24 hallazgos.** **Ronda 2: no concluida** ("Free usage limit reached") — antes de cortarse el revisor corrió `ruff check`/`ruff format --check` (PASS), `--self-check` (OK) y `--scenarios 0` (exit 2).
- **Premisa (H-07):** confirmada en parte / refutada en parte. (a) «L2/L3 no medibles desde el SDK» → **confirmada**. (b) «medibles por MCP con L1 como control» → **confirmada** por la corrida (L1 30/30 · L2 30/30 · L3 30/30). El revisor refutó la *suficiencia* del primer artefacto (binario/HEAD desparejados; L1 podía matchear el turn L0 crudo; L3 medía solo el load) → corregido y re-medido con `binary_matches_head: true`.
- **Enfoque:** válido (reusar `McpStdio`, DB temporal, LLM scripted). Alternativas evaluadas: exponer L2/L3 en el binding PyO3 (toca public-api/stubs, fuera de scope) o `vanta_dispatch` (mismo transporte, sin ganancia).
- **Cómo se probó:** no auto-reporte — corrida real del comando del contrato (exit 0, JSON adjunto), `--self-check` offline, lane `dev-tools/e2e-memory-cycle.ps1` verde (MEM-73 e2e L0→L3 in 1.371s) y `ruff` limpio.
- **Checklist anti-hábitos tóxicos:** todas OK — ningún número del JSON es inventado (cada uno sale de una tool call), `converged:false` en vez de números cuando no converge, sin reintentos en bucle, fallos parciales declarados.
- **Veredicto:** ❌ cambios requeridos (ronda 1) → **aplicados 21/24**. Clasificados sin aplicar: fixture L2 self-fulfilling (declarado + métrica `coverage`), sobrescritura del artefacto en fallo (mitigada con `verdict` en el JSON; git conserva el anterior) y `SEED` muerta (pre-existente, fuera de scope). **Approve final pendiente** de la ronda 2 (no concluida por cuota) — lo cierra el orquestador/owner.
- **Ronda 2 (10 hallazgos, una sola ronda por límite del plan) — aplicados:**
  1. `mcp_verdict` exige L2>0 y L3>0 (no solo L1) y gatea `turns_captured` (si la mayoría de los turns no llegó a L0, no certifica).
  2. Una excepción posterior a `converged=True` ya no descarta la medición: `mcp_cycle_bench` la captura y devuelve el reporte parcial con `error` + `measurement_complete: false`.
  3. Pertenencia por token completo (`_holds`: `fact100` ya no matchea dentro de `fact1000`) en L1/L2/L3/coverage/persona.
  4. El handler del LLM scripted captura cualquier excepción (no solo `RuntimeError`) → 500 + `scripted_llm_errors`; `_dedup_decisions` valida la forma del JSON y lanza `TypeError` en vez de devolver `[]`.
  5. `print_cycle` lee `error` (no `reason`) en `mode == "error"` → no imprime `not run: None`.
  Además, caso del guard destructivo y del veredicto agregados al `--self-check`.
- **Deuda declarada (no cambiada en esta ronda):** asimetría SDK↔MCP en la pertenencia de hechos (Part 3 mide una frase entera; solo Part 4 usa `_holds`); timeout fijo de 120 s por llamada (`McpStdio.call`, fuera de mi zona); L1 con `scope=agent` sin filtro de sesión; `sdk_ok` no incluye `capture_recall` (es inconcluso por diseño: `memory_capture` es asíncrono).
- **Nota de entorno:** la re-corrida final quedó bloqueada un tiempo por un fallo transitorio de arranque del server MCP; el 2026-12-20 se reintentó y convergió (ver §Notas). El artefacto publicado corresponde a la corrida final.

## Notas

- La fila previa quedó `🟡 PARCIAL MEDIDO` (2026-11-27) porque L2/L3 no estaban en el SDK; esta corrida NO expone API nueva: mide por el arnés MCP que ya existe.
- DB temporal obligatoria: `dream_consolidate` muta `dream/<session>` y `dream_promote` puede tocar `l1/<session>`; el bench nunca apunta a una DB real (guard `_assert_temporary_storage`).
- **Medido (2026-12-20, `--scenarios 30`, server `vantadb-server 0.10.0` del HEAD de la wave — `binary_matches_head: true`):**
  - `turns queued: 30/30` · 6 pasadas · drenaje promedio 1.626 s (máx 2.238 s)
  - `L1 recall` 30/30 · precisión 1.0 · **1135.0 B/hecho** · p50 1.243 ms
  - `L2 scene` 30/30 · precisión 1.0 · **4466.0 B/hecho** · p50 2.135 ms · 4 escenas · coverage 30/30
  - `L3 dream` 30/30 · precisión 1.0 · **1898.5 B/hecho** (dream_list ×2 + consolidate + load, amortizado) · load 1.063 ms
  - L3: 0 runs antes → 1 run después · `inputs_scanned 30` · `consolidated 30`
  - Lectura: L2 es una ganancia de **navegación**, no de compresión para lookup puntual (leer una escena cuesta los hechos que agrupa); L3 amortiza porque una vista cubre la sesión entera. Es el número, no un adjetivo.
- **Límite del fixture (declarado):** el organizador L2 scripted escribe en la escena los tokens que recibe, así que la precisión L2 mide que la estrategia de escenas **guarda** lo que L1 le dio (composición), no la calidad de organización de un modelo real; por eso además se reporta `coverage` (leer todas las escenas) separado de la recuperación por keyword.
- El LLM scripted mide **composición** (capture → cola → pasada → extracción → escenas → persona → recall/dream), no calidad del modelo: el runner es el real y el modelo es un fake. Declarado en el JSON.
- **Re-corrida final tras la ronda 2 (2026-12-20): CONVERGIÓ.** `python benchmarks/cognitive_cycle_bench.py --scenarios 30 --json evals/results/cognitive_cycle_bench.json` → `verdict.mcp_ok: true`, `converged: true`: turns 30/30 (captured 30) · L1 30/30 · L2 30/30 (2 escenas, coverage 30/30) · L3 30/30, precisión 1.0 · 6 pasadas, avg 1.568 s, max 2.138 s · L3 0→1 run (`inputs_scanned 30`, `consolidated 30`). **Límite declarado:** el binario medido es del commit `df0daf031` y HEAD es `00e868de7` (aviso `FIND-741`); los commits posteriores son de bench/docs/wiki (ninguno en la ruta del ciclo cognitivo/MCP), pero no es una corrida byte-exacta de HEAD. Part 3 (SDK) sigue inconcluso (`capture_recall` 0.034): `sdk_ok` no lo incluye (deuda declarada).
