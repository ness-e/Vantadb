---
title: "FIND-672: atribución de la latencia de §24 (M1 sync mode · M4 candidate_k) y cierre de la mitad de calidad como fantasma"
kind: task
status: completed
description: "Mide M1 (sqlite synchronous FULL/NORMAL/OFF vs el ack de VantaDB) y M4 (candidate_k 32 vs 5) con knobs opt-in del harness: la durabilidad explica ~0% del delta de escritura y el presupuesto de candidatos ~49% de la lectura híbrida; la mitad de calidad se cierra como fantasma (§21 es vector-only y empata 0.6451)."
---

# FIND-672: atribución de la latencia de §24 (M1 sync mode · M4 candidate_k) y cierre de la mitad de calidad como fantasma

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-20-backlog-codigo-workspace-8.md` (Task 7)
- **Fuente:** Backlog `FIND-672` (`docs/dev/Backlog.md:482`) · spec `docs/dev/research/find-672-benchmark-plan.md` (commit `dd7eb3690`)
- **Esfuerzo:** 🟠 2-3d en la fila · appetite del plan: 1d (esta ejecución corre solo M1+M4, las baratas)
- **Prioridad:** 🟡 Media
- **Tipo:** Mixto (Python benchmark + Docs)
- **Turns estimados:** 15-30
- **Medición:** `.venv/Scripts/python benchmarks/agent_memory_vs_sqlite_lancedb.py --turns 2000 --targets vantadb,sqlite-vec --seed 23` → publicado §24: write p50 Vanta 2.9790 vs sqlite 0.2055 ms; híbrida p50 7.0531 vs 1.8336 ms (`BENCHMARKS.md:3834-3835`). Calidad: `.venv/Scripts/python benchmarks/beir_recall_bench.py --self-test` + §21 publicado → empate nDCG@10 0.6451 exact/Vanta/sqlite (`BENCHMARKS.md:2157-2159`)
- **Creado:** 2026-12-20T02:26
- **last-synced:** 2026-12-20T02:42
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 — M1 y M4 medidos (durabilidad ≈ 0 % del delta de escritura; candidate_k ≈ 49 % de la lectura híbrida)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `benchmarks/test_agent_memory_benchmark.py:14` (importa el harness como módulo), el propio harness (`--_worker` se re-invoca por `subprocess`), `benchmarks/README.md:147`, `BENCHMARKS.md` §24 (`:3744,3752-3753,3764,3818`) |
| Callees | `vantadb` (SDK PyO3), `sqlite-vec` + `sqlite3`, `lancedb` + `pyarrow`, `psutil` |
| Implicaciones | No cambia API pública. Los knobs nuevos son opt-in con default = semántica publicada. `benchmarks/agent_memory_results.json` es el artefacto publicado (SHA citado en §24.3) y NO se sobreescribe. `docs/user/operations/BENCHMARKS.md` solo crece en §24 (se agrega §24.5); los números publicados no se editan. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `benchmarks/agent_memory_vs_sqlite_lancedb.py` (799 L, completo).
  - `docs/dev/research/find-672-benchmark-plan.md` (242 L, completo).
  - `docs/user/operations/BENCHMARKS.md` §24 (`:3740-3896`) + §21 (`:2130-2169`) + índice de headings del doc. El resto del documento (4.300+ L) queda fuera de alcance declarado: no se edita ni se cita.
  - `benchmarks/test_agent_memory_benchmark.py` (contrato por grep: llama `bench.run_worker("sqlite-vec", path)` con 2 posicionales → todo parámetro nuevo va keyword-only con default).
- **Archivos referenciados hacia dentro (imports/deps):** `sqlite3`, `sqlite_vec`, `vantadb` (→ `vantadb_py`), `lancedb`, `pyarrow`, `psutil`; `subprocess` a sí mismo con `--_worker`.
- **Archivos que referencian a los editados (referencias entrantes):** `benchmarks/test_agent_memory_benchmark.py`, `benchmarks/README.md`, `docs/user/operations/BENCHMARKS.md` §24, `docs/dev/FASE-A.md:96,125`, `docs/dev/Backlog.md:482`, plan workspace 8 Task 7, `docs/dev/avance/activo/operaciones.md:1152`, `benchmarks/agent_memory_results.json` (artefacto, no fuente).
- **Veredicto impacto:** bajo-medio — solo cambia un script de benchmark con knobs opt-in; el riesgo real es confundir una medición con otra (mitigado grabando `configuration` por corrida y usando `--output` fuera del artefacto publicado).

## Contrato

`python -m unittest discover -s benchmarks -p test_agent_memory_benchmark.py` pasa; `.venv/Scripts/python benchmarks/agent_memory_vs_sqlite_lancedb.py --turns 2000 --targets vantadb,sqlite-vec --seed 23` corre y produce JSON; M1 (sqlite `NORMAL` vs `OFF` vs Vanta) y M4 (Vanta `candidate_k` 32 vs 5) quedan medidos con ≥3 repeticiones y tabulados en `BENCHMARKS.md` §24.5 con su fuente; la mitad de calidad queda cerrada como fantasma en una línea (§21 vector-only, empate 0.6451).

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Brazo de durabilidad sqlite (M1) | knob `--sqlite-synchronous {FULL,NORMAL,OFF}` (default `NORMAL` = semántica publicada) vs hardcodear `OFF` (rompe la reproducibilidad de §24) | knob con default `NORMAL` | ✅ decidido-por-evidencia: spec M1 pide "añadir brazo sqlite synchronous=OFF", no cambiar el default (`find-672-benchmark-plan.md:209`) |
| 2 | Brazo `candidate_k` (M4) | `db.memory.search()` no acepta `search_profile` (PyO3 `search()` lo fija en `None`, `vantadb-python/src/lib.rs:1665`); `search_batch_requests` sí lo parsea (`:3364-3367`). Comparar dentro del path batch (`ck=32` vs `ck=5`) vs comparar single-search (32) contra batch (5) mezclando dos paths | knob `--vanta-candidate-k` que usa `search_batch_requests`; la atribución se lee `ck=32` vs `ck=5` (mismo path) y el single-search queda como referencia | ✅ decidido-por-evidencia: `lib.rs:1665` vs `:3364-3367` |
| 3 | Repeticiones | 1 corrida (barato, ruidoso) vs 3 corridas por brazo (mediana + rango) | 3 por brazo; reportar mediana y [min,max] | ✅ decidido-por-evidencia: Risk Register del plan ("una sola corrida sin control de carga") |
| 4 | ¿Vanta `put` hace fsync? | Medirlo desde el harness (el `Client` no expone `sync_mode`: `lib.rs:862`) vs evidencia de código + yardstick medido | evidencia de código (`SyncMode::Periodic` default, `config.rs:654`; `maybe_sync` cada 128 records, `wal.rs:1137-1153`; Fjall `put` sin `persist`, `fjall_backend.rs:421` vs `flush` `:496-500`) + spread medido sqlite `FULL` vs `OFF` como costo de fsync | ✅ decidido-por-evidencia |
| 5 | Cierre de calidad | Re-editar `beir_recall_bench.py` (ya vector-only, no puede producir delta de tokenizer) vs documentar el fantasma | documentar en una línea; solo correr `--self-test` como sanity | ✅ decidido-por-evidencia: `BENCHMARKS.md:2157-2159` empate dígito a dígito |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - Los defaults del harness conservan la semántica publicada en §24.3: sqlite WAL + `synchronous=NORMAL` + timeout 5 s; Vanta por `db.memory.search()` sin perfil.
  - `benchmarks/agent_memory_results.json` no se modifica (su SHA-256 está citado en `BENCHMARKS.md:3875`).
  - El workload es determinista: mismo seed/turns → mismo `workload_sha256` en todos los brazos.
  - No se toca código de runtime (`src/**`, `vantadb-python/**`) en esta tarea: M1/M4 son medición, no optimización (Regla 9).
  - Los números publicados de §24.3 no se reescriben; §24.5 es aditivo.
- **Comandos de verificación:** `.venv/Scripts/python -m unittest discover -s benchmarks -p test_agent_memory_benchmark.py -v` → OK; `.venv/Scripts/python benchmarks/agent_memory_vs_sqlite_lancedb.py --help` → muestra los knobs; `.venv/Scripts/python benchmarks/beir_recall_bench.py --self-test` → OK.
- **Deuda pendiente:** M2/M3 (perfilado con samply: put single-record y lectura híbrida por etapa) quedan como `FIND` si M1+M4 no cierran el delta; el review P2-01 por agente distinto lo completa el orquestador (sub-agente leaf sin capacidad de spawn).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-672: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | siguiente tarea del plan (la decide el orquestador) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva. Los knobs son medición documentada, no shortcuts; el default no cambia.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable de arriba + `unittest` del harness + `beir --self-test` |
| **Commit** | Un commit atómico con conventional commit, solo paths de la zona + task file/plan |
| **Release** | N/A — no cambia producto ni API pública; solo harness de medición y docs |

## Herramientas necesarias
- Terminal Python (`.venv/Scripts/python`) + Rust deshabilitado por default para esta tarea (no se toca runtime)
- `codegraph_codegraph_explore` / `codebase-memory-mcp_*` (blast radius)

**Skills cargadas (SDP):** `campaign-executor` (base del pipeline), `progreso` (base), `performance-optimization` (pinned policy: perf), `writing-guidelines` (base docs), `writing-plans` (base docs), `incremental-implementation` (lifecycle BUILD), `test-driven-development` (lifecycle BUILD), `context-engineering` (lifecycle BUILD).

## Investigation Notes

- **Calidad = fantasma (ya medido en fila/§21):** `beir_recall_bench.py` es vector-only (`:302` busca `query_vector` contra `vec0` exacto) y §21 publica empate nDCG@10 `0.6451` para exact kNN, VantaDB y sqlite-vec (`BENCHMARKS.md:2157-2159`). El `0.6317`/`0.6626` y "FTS5 Porter" no existen en ningún artefacto del repo. Un delta de tokenizer no puede aparecer en un bench que no usa el brazo de texto.
- **Latencia no atribuida (publicada):** write p50 Vanta `2.9790` vs sqlite `0.2055` ms (×14.5); híbrida p50 `7.0531` vs `1.8336` ms (×3.8); write p99 Vanta `4.2376` < sqlite `4.7329` ms (`BENCHMARKS.md:3834-3835`).
- **Asimetrías de config en HEAD:** sqlite corre WAL + `synchronous=NORMAL` + `timeout=5.0` (`agent_memory_vs_sqlite_lancedb.py:43,222,233-234`); Vanta usa candidatos `clamp(5×4, 32, 256) = 32`/rama (`src/sdk/search/fusion.rs:23-31`, `src/search_profile.rs:23-30`) vs sqlite `TOP_K=5` (`:38-39`).
- **Durabilidad Vanta (evidencia de código, a confirmar con la medición):** `SyncMode::Periodic` es el default (`src/config.rs:654`); `Periodic` solo fsyncea cada 128 records por shard (`src/wal.rs:1137-1153`); en Fjall el `put` no persiste y `flush()` es `PersistMode::SyncAll` (`src/backends/fjall_backend.rs:421` vs `:496-500`). El `Client` de Python no expone `sync_mode` (`vantadb-python/src/lib.rs:862`), por eso el brazo Vanta no se puede togglear desde el harness.
- **Entorno de ejecución:** `.venv` = Python 3.11.9 · `vantadb-py` 0.10.0 (binding release del checkout, no 0.9.0 como en la corrida publicada) · `sqlite-vec` 0.1.9 · `lancedb` 0.33.0 · `psutil` 7.2.2. Los absolutos no son comparables 1:1 con §24.3; las razones dentro de la misma corrida sí.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 1 — cuánto del delta explican M1/M4 (se resuelve con Steps 2-3) |
| Pendientes de ejecución (downhill) | 6 steps |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — N/A justificado: no toca trust boundaries ni agrega dependencias; el único input nuevo es un enum de CLI (`{FULL,NORMAL,OFF}`) y un int de `candidate_k` validado por argparse.
- [x] **PERFORMANCE** — aplica: es una tarea de performance pura. Baseline = §24.3 publicado; medición = M1/M4 de esta tarea; sin cambios de código de runtime.

## Steps

### Step 1: Extender el harness con los knobs de medición
- **Archivos:** `benchmarks/agent_memory_vs_sqlite_lancedb.py`
- **Acción:** `--sqlite-synchronous {FULL,NORMAL,OFF}` default `NORMAL` (aplica `PRAGMA synchronous` en seed y reopen, se graba en `configuration`, se propaga al probe de contención); `--vanta-candidate-k N` default `None` (si viene, `VantaAdapter.search` usa `search_batch_requests` con `search_profile={"candidate_k": N}` y lo graba en `configuration`). Keyword-only con default en `run_worker` para no romper `test_agent_memory_benchmark.py:94`. Docstring actualizado.
- **Verify:** `.venv/Scripts/python -m unittest discover -s benchmarks -p test_agent_memory_benchmark.py -v` + `.venv/Scripts/python benchmarks/agent_memory_vs_sqlite_lancedb.py --help`
- **Resultado:** ✅ `Ran 10 tests … OK`; `--help` lista ambos knobs. `campaign_verify_cmd` devolvió `exitCode:-1` (`spawnSync pwsh ETIMEDOUT`) → verificado por shell, como indica el prompt.
- **Estado:** ✅ COMPLETED

### Step 2: M1 — durabilidad sqlite vs Vanta
- **Archivos:** ninguno (salida a temp).
- **Acción:** 3 corridas sqlite `NORMAL`, 3 `OFF`, 1 `FULL` (cota), 3 Vanta default, `--turns 2000 --seed 23`; agregar write p50/p95/p99 e híbrida p50/p95 (mediana de corridas, rango).
- **Verify:** JSON por corrida con `status: ok` y `attempted_operations == 2000`.
- **Resultado:** ✅ 4+3+1+5 corridas ok, `attempted_operations=2000` y el mismo `workload_sha256` (`f39b93e3…`) en todas. write p50 mediana: sqlite NORMAL 0.5055 · OFF 0.5193 · FULL 1.4120 · VantaDB 1.9330 ms. `OFF−NORMAL` = +0.0138 ms (≈0 % del gap; OFF no fue más rápido); toda corrida Vanta (mín 1.7901) supera al yardstick fsync-por-commit (FULL 1.4120).
- **Estado:** ✅ COMPLETED

### Step 3: M4 — candidate_k pin
- **Archivos:** ninguno (salida a temp).
- **Acción:** 3 corridas Vanta `--vanta-candidate-k 32` y 3 con `5`; agregar híbrida p50/p95 y write p50.
- **Verify:** mismo `workload_sha256` en los brazos; `configuration.candidate_k` grabado.
- **Resultado:** ✅ lectura híbrida p50: `ck=32` 2.5690 [2.5346,2.6665] · `ck=5` 1.3086 [1.0464,1.5983] · single default 2.6518 [2.5210,5.8826]. Delta pareado 32→5 = 1.2604 / 0.9363 / 1.6201 ms (49/37/61 %): el presupuesto de candidatos explica ~la mitad de la lectura al default.
- **Estado:** ✅ COMPLETED

### Step 4: Sanity de calidad
- **Archivos:** `benchmarks/beir_recall_bench.py` (sin edit)
- **Acción:** `.venv/Scripts/python benchmarks/beir_recall_bench.py --self-test` y dejar registrado que el bench es vector-only (no puede producir el delta de tokenizer).
- **Verify:** self-test OK.
- **Resultado:** ✅ `Self-test: 20/20 PASS`. El bench es vector-only (`:302` `db.search(query_vector=...)` contra `vec0` exacto): no puede producir el delta de tokenizer.
- **Estado:** ✅ COMPLETED

### Step 5: Documentar en BENCHMARKS §24.5
- **Archivos:** `docs/user/operations/BENCHMARKS.md`
- **Acción:** agregar §24.5 "Attribution runs (FIND-672)" con las tablas M1/M4, comandos, entorno, y el veredicto de atribución; una línea de cierre de calidad.
- **Verify:** `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs` (o `scripts/validate-docs-coverage.ps1`).
- **Resultado:** ✅ §24.5 escrita (M1, M4, reproducción cross-engine, límites) + bullet de los knobs en §24.2. `check-docs`: sin hallazgos nuevos (el task file ya lleva frontmatter). `check-links`: 12 links rotos **preexistentes** en otros docs (incl. `BENCHMARKS.md:1141`, ajeno a §24); §24.5 no agrega links.
- **Estado:** ✅ COMPLETED

### Step 6: Cierre
- **Archivos:** `docs/dev/tasks/FIND-672.md`, plan file
- **Acción:** re-medición H-02, recitation, plan file actualizado, commit aislado, RESULTADO.
- **Verify:** `git log -1 --stat` muestra solo los paths de la zona.
- **Resultado:** ✅ commit aislado hecho (hash en el RESULTADO); el plan file queda editado sin commitear igual que las recitations de FIND-1109/FIND-648 que ya estaban pendientes en el árbol (archivo compartido: lo commitea el orquestador).
- **Estado:** ✅ COMPLETED

## Context Save Point

- **Artefactos crudos (no commiteados, en `C:\Users\Eros\AppData\Local\Temp\opencode\find672\`):** `m1_sqlite_normal_r1-4.json`, `m1_sqlite_off_r1-3.json`, `m1_sqlite_full_r1.json`, `m1_vanta_default_r1-5.json`, `m4_vanta_ck32_r1-3.json`, `m4_vanta_ck5_r1-3.json`, `canonical_all_targets.json`, `aggregate.py`.
- **Agregación reproducible:** `.venv/Scripts/python C:\Users\Eros\AppData\Local\Temp\opencode\find672\aggregate.py` (lee las medianas y los deltas citados en §24.5).
- **Reanudar desde acá:** solo falta el review P2-01 independiente (vanta-review) y el commit del plan file por el orquestador.

## Dependencias
- FIND-648 (wave 1, misma lane Rust pero sin solape de ficheros) — el plan la declara prerequisito de orden, no de contenido.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (agente distinto) desde el orquestador. Este sub-agente es leaf (sin capacidad de spawn): el review independiente **queda pendiente** y no puede auto-aceptarse. Auto-check degradado aplicado y marcado como tal (no sustituye al reviewer).
- **Premisa (H-07):** re-ejecutada por el implementador (el revisor debe repetirla) — **refutada en parte**: el write gap Vanta vs sqlite se reproduce (2.038 vs 0.266 ms), el read gap **no** (2.861 vs 2.591 ms = 1.1×, publicado 3.8×), y el `-2.2 pp` de calidad no existe (§21 empata 0.6451, vector-only).
- **Enfoque:** M1 y M4 son los brazos baratos de la spec; M4 se aísla dentro del mismo path batch (`ck=32` = default exacto) para no mezclar API con plan de retrieval, y el path single queda como referencia no atribuida. Alternativa no ejecutada: perfilado M2/M3 (más caro, depende de M1 para saber dónde mirar).
- **Cómo se probó:** `unittest` del harness 10/10; 16 corridas del bench con el mismo `workload_sha256`; `beir --self-test` 20/20; docs gates; agregación reproducible en `aggregate.py`. Evidencia cruda en los JSONs de `%TEMP%\opencode\find672\`.
- **Checklist anti-hábitos tóxicos** (auto-check degradado):
  - [x] No inventar salidas: todos los números salen de los JSON citados.
  - [x] No saltarse la clarificación: el contrato de la fila fija el alcance (M1/M4).
  - [x] No declarar done sin verificar: verify por shell (`campaign_verify_cmd` devolvió -1/ETIMEDOUT).
  - [x] No ignorar fallos: `lancedb` quedó `SKIPPED` (mismatch de API preexistente) y se declara; la no-reproducción del read gap se declara.
  - [x] No un solo intento de búsqueda: 3-5 corridas por brazo.
  - [x] No copiar sin citar: cada número cita su JSON/archivo.
  - [x] No reintentar en bucle sin diagnóstico: el drift del host se documenta en vez de esconderse.
  - [x] No dejar huérfanos: M2/M3 → FIND declarado.
  - [x] No degradar chequeos: sin cambios en paths de dinero/seguridad.
  - [x] Paradas explícitas: M2/M3 fuera del appetite.
  - [x] Cobertura SDP: performance-optimization + observability mapping + TDD/incremental.
- **Veredicto:** ❌ **CHANGES-REQUIRED (ronda 1, agente distinto vía orquestador, 2026-12-20)** → cambios aplicados en commit de seguimiento; ronda 2 pendiente:
  - **Required:** `docs/index.md` en `a410ab733` borraba la fila de FIND-791 (el hook regeneró el índice viendo el move a `complete/` que otro carril tiene sin commitear). **Aplicado:** fila restaurada tal cual estaba en HEAD (path `dev/tasks/FIND-791.md`, que es el que existe en el commit y el que CI regenera); la retirada viajará con el commit del move de su task file. `complete/FIND-791.md` queda untracked y se indexará cuando ese move se commitee.
  - **Optional (a):** `BENCHMARKS.md` §24.5 tenía el signo invertido (`OFF − NORMAL = +0.0138 ms`) y afirmaba un "flip entre rondas pareadas" que no existe (4 vs 3 corridas sin pareo) → corregido el signo y el texto.
  - **Optional (b):** el `5.83` no estaba en ninguna tabla de §24.5 → etiquetado como mediana de las 4 corridas SQLite WAL/NORMAL de M1 (el run canónico da 2.591).
  - **Optional (c):** "median of 3–5 runs" no aplica al brazo `FULL` (1 corrida) → aclarado en el texto.

## Notas
- No se toca `src/**` ni `vantadb-python/**`: si M1/M4 no cierran el delta, se crea la fila `FIND` para M2/M3 (perfilado samply) y se cierra igual.
- `lancedb` queda fuera de esta corrida: no participa de M1 ni M4 (declarado). Además, en este entorno `lancedb` 0.33.0 rechaza `create_index(config=…)` del harness (mismatch de API preexistente, `SKIPPED`) — hallazgo colateral, fila `FIND` propuesta.
- Las salidas crudas van a `C:\Users\Eros\AppData\Local\Temp\opencode\find672\` (no se commitean); solo los números agregados van a §24.5.
- **Veredicto de atribución:** M1 (durabilidad) ≈ 0 % del delta de escritura; M4 (candidatos) ≈ 49 % de la lectura híbrida al default. **M2/M3 siguen abiertos → FIND-673-M2M3 (perfilado samply del `put` single-record y desglose por etapa de la lectura híbrida).**
- **Hallazgo colateral:** el comando de la fila del plan (`--targets vantadb,sqlite-vec,lancedb`) no es ejecutable: `--targets` es `nargs="+"` y no acepta comas (la forma correcta es separada por espacios, como en `BENCHMARKS.md:3753`).
- **Calidad:** cerrada como fantasma en una línea — §21 es vector-only (`beir_recall_bench.py:302` contra `vec0` exacto) y empata nDCG@10 0.6451 en exact/Vanta/sqlite (`BENCHMARKS.md:2157-2159`); el `-2.2 pp` no existe en ningún artefacto.
