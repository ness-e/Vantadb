---
title: "FIND-182: batching patas diferidas — decidir (a)/(b) con medición o re-definir a CPIndex::insert_hnsw"
kind: task
status: completed
description: "Re-medir el batching (A/B pareado + atribución del hold + WAL-only) antes de construir las patas diferidas (a) segmentos appendables y (b) variant engine-level con watermark; cerrar con decisión medida y FIND-1105 para la palanca real CPIndex::insert_hnsw, sin ack-antes-de-fsync."
---

# FIND-182: batching patas diferidas

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 29, wave 7)
- **Fuente:** Backlog `FIND-182` · origen WIRE-06 (2026-09-27) · re-definida 2026-12-17 tras FIND-1039
- **Esfuerzo:** 🟡 3d (appetite)
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (decisión medida; bench + docs; 0 cambio de producción)
- **Turns estimados:** 15
- **Medición:** `rg -n 'WalBatchConfig|wal_group_commit|group_commit_loss_window' src` → 0 matches; `rg -n 'segment_optimizer' src/config.rs` → `:349` (presupuesto de compactación, NO segmentos appendables)
- **Creado:** 2026-12-18T00:00
- **last-synced:** 2026-12-18T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `AsyncIngestionPipeline` (`src/ingestion.rs`, consumido por SDK/MCP/server async), `StorageEngine::insert`/`batch_insert_with_opts` (`src/storage/engine/insert.rs`), `ShardedWal::batch_append` (`src/wal_sharded.rs`) sobre `WalWriter` (`src/wal.rs`) |
| Callees | `WalWriter::{append_with_frame, batch_append, maybe_sync, sync}` (`src/wal.rs:961-1178`), `CPIndex::{add, insert_hnsw}` (`src/index/graph/core.rs:396-433`), `insert_hnsw_leveled` (`insert.rs:578`), `drain_hnsw_batch_locked` |
| Implicaciones | Sin cambio de API pública (decisión + docs + 1 aserción de test). Si la medición hubiera justificado la pata (b): config aditiva `WalBatchConfig` + coordinator + watermark (ADR-0038 §Design), riesgo R1 (ack-antes-de-fsync) y R2 (muerte del coordinator). Segmentos appendables requieren ADR propia (ADR-0037 (d) mantiene el lock). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/ingestion.rs` (550 L pre-fix) · `benches/ingestion_concurrent.rs` (757 L) · `benches/wal_throughput.rs` (460 L) · `docs/dev/architecture/adr/ADR-0038-wal-fsync-batching-opt-in.md` (263 L) · `docs/dev/architecture/adr/ADR-0037-insert-lock-granularity.md` (151 L) · `docs/dev/tasks/complete/FIND-1039.md` (227 L) · `.opencode/rules/concurrency-async.md` · `.opencode/rules/durability.md` · `.opencode/references/clean-code-clean-architecture.md` Apéndice V
- **Archivos leídos (parciales, por slice):** `src/wal.rs:940-1189` (frame/append/batch/maybe_sync/sync/rotate) · `src/storage/engine/insert.rs:180-299` (`insert_with_frame`), `:960-1319` (`batch_insert_with_opts`/`insert_batch`), `:578-597` (`insert_hnsw_leveled`) · `src/index/graph/core.rs:395-494` (`add`/`insert_hnsw`) · `src/wal_sharded.rs:575-836` (`append`/`batch_append`/`recover`/`total_record_count`)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `ingestion.rs` → `config::InsertBatchConfig`, `storage::{BatchInsertOptions, InsertMode, StorageEngine}` · `insert.rs` → `wal::WalRecord`, `index_port::IndexPort`, `storage::ops` · `wal.rs` → `config::SyncMode`
- **Archivos que referencian a los editados (grep por nombre):** `AsyncIngestionPipeline::new` → `src/ingestion.rs` (tests) + `benches/ingestion_concurrent.rs` · `batch_insert_with_opts` → `src/ingestion.rs`, `src/sdk/**`, tests de storage y benches · `WalWriter::batch_append` → `src/wal_sharded.rs:603`, `benches/wal_throughput.rs`
- **Veredicto impacto:** **bajo** — decisión documentada + FIND + 1 aserción de test; 0 cambios en el camino de escritura de producción.

## Contrato
"la pata (a)/(b) queda decidida con medición (o re-define a la palanca real `CPIndex::insert_hnsw`) sin ack-antes-de-fsync"

Verificable: (1) los 3 benches corren y sus números quedan transcriptos con entorno y comando (Regla 11); (2) la decisión por pata cita el número medido; (3) si no se implementa (b), el addendum de ADR-0038 lo registra y nace una fila `FIND-*` para `CPIndex::insert_hnsw`; (4) `cargo fmt --check` + `cargo clippy -p vantadb --all-targets -- -D warnings` + suite acotada verdes.

## Spec (decisiones por evidencia)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Pata (a) segmentos appendables ahora? | A) Implementar — diseño de arquitectura nuevo (segmentos inmutables + compactación background con presupuesto); no existen hoy (solo el presupuesto de compactación, `config.rs:349`), y ADR-0037 (d) mantiene el lock global B) Diferir | **B** | ✅ decidido-por-evidencia: hold dominado por HNSW (98.3 %, Step 2) → los segmentos no mueven el techo; además es una decisión de arquitectura (ADR propia), no de esta tarea |
| 2 | ¿Pata (b) variant engine-level ahora? | A) Implementar coordinator + watermark SeqCst + ack post-sync solo si un escenario medido lo justifica B) Diferir si el batching no sube el techo | **B si la medición confirma ≈1×** | ✅ decidido-por-evidencia: pareado OFF/ON mediana 0.995× (n=10, rango 0.82–1.11×); `b32_full` vs `b1_full` invertido vs FIND-1039 y no decisivo (celdas secuenciales); HNSW 98.3 % del hold → **B** |
| 3 | ¿La palanca real es `CPIndex::insert_hnsw`? | A) Sí — HNSW domina el hold medido B) No — otra fase domina | **A** | ✅ decidido-por-evidencia: `b1_full − b1_no_hnsw` = 3.298 ms/op = **98.3 %** del hold → **A** (`FIND-1105` creada) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) ack ⇒ applied + durable per `SyncMode` — nunca ack-antes-de-fsync (ADR-0038 R1); (2) ERR-010: WAL append y mutación HNSW de un record comparten guard con `flush()`; (3) orden global de locks `purge_lock → cardinality_stats → insert_lock → {wal, pending_hnsw_batch, hnsw, vstore, volatile_cache, backend}`; `insert_lock` FairMutex NO reentrante (Regla 8 / `concurrency-async.md` §8); (4) ADR-0037 inv 2: topología HNSW serializada; (5) `batch_insert_with_opts` no se llama con `insert_lock` retenido.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --features async-ingestion --lib -E 'test(ingestion) or test(wal) or test(insert) or test(reopen)'` · `cargo fmt --check` · `cargo clippy -p vantadb --all-targets -- -D warnings` · benches del Contrato (transcripts abajo).
- **Deuda pendiente:** la palanca `CPIndex::insert_hnsw` queda para `vanta-engine`/`vanta-tuner` (`FIND-1105`, ya registrada en el Backlog).

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-182: decidir con medición las patas (a)/(b) del batching o re-definir la palanca real (`CPIndex::insert_hnsw`) sin ack-antes-de-fsync |
| `lastAction` | Steps 1-5 ✅: baseline verde (224/224) + 3 benches medidos + decisión DEFER de ambas patas + FIND-1105 registrada + addendum ADR-0038 + review P2-01 ronda 3 ✅ approve |
| `result` | `OK` |
| `nextAction` | commit local aislado (Step 5) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | ninguna (última de la wave) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda introducida (decisión + docs + 1 aserción de test corregida; 0 código de producción).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | 3 benches corridos con números transcriptos + decisión por pata + FIND registrada + addendum ADR-0038 |
| **Commit** | Commit local atómico conventional con task ID, vía `dev-tools/git-commit-isolated.ps1` |
| **Release** | N/A — sin cambio de comportamiento público |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest/bench) — MCPs de Rust deshabilitados por default
- `codegraph_codegraph_explore` (blast radius) · `codebase-memory-mcp_check_index_coverage`
- `campaign_discover_skills_v2` (SDP) · `campaign_verify_cmd`

**Skills cargadas (SDP):** `campaign_discover_skills_v2 phase=BUILD keywords=[batching, group commit, WAL watermark, durability]` → campaign-executor, progreso, ponytail (plugin activo), deprecation-and-migration (pinned storage/schema), source-driven-development, doubt-driven-development, incremental-implementation, test-driven-development. Cargadas: source-driven-development, doubt-driven-development, deprecation-and-migration, documentation-skill (+ las de workflow ya embebidas en el prompt del agente).

## Investigation Notes

### Estado de código (Paso 0 re-verificado 2026-12-18)
- `InsertBatchConfig` existe (`src/config.rs`, default `enabled: true` por ACT-03); worker group-commit en `src/ingestion.rs:146-308`; `batch_insert_with_opts` (`insert.rs:979`), `insert_batch` (`insert.rs:1248`).
- Pata (a) segmentos appendables: NO implementada; solo infra de compactación (`segment_optimizer`, `config.rs:349`).
- Pata (b) variant engine-level: NO existe `WalBatchConfig`/`wal_group_commit`/`group_commit_loss_window` en `src` (rg → 0). ADR-0038 sigue `proposed`.
- Evidencia previa (FIND-1039): batching pareado 1.05× (rango 0.98-1.20×), barrido N plano, HNSW ≈97.8 % del hold, `CPIndex::insert_hnsw` ≈2 ms/add.

### Medición (2026-12-18, Win11 · i5-1235U · 31.8 GiB · bench profile release+debuginfo · DIM=16 · BATCH=400)

> **Comparabilidad (leer antes que los números).** La máquina es una laptop 15 W compartida y hoy estaba más cargada que el 2026-12-16: criterion marcó `Performance has regressed` contra su baseline guardado (`insert_direct`: `change: [+18.768% +37.750% +58.910%] p = 0.00`) y las medianas de las celdas están **+26 % a +118 %** vs FIND-1039 (las celdas principales: `insert_direct` 2.251→3.180 = +41 %, `b1_full` 2.105→3.355 = +59 %, `b32_full` 2.088→4.553 = +118 %; las celdas chicas difieren: `b1_no_hnsw` +26 %, `b1_no_hnsw_no_wal` +63 %). Los **valores absolutos entre corridas NO son comparables**; solo los **ratios dentro de la misma corrida** se usan para decidir. El caveat de ruido es el del propio bench (doc de `wire06_paired_ab`: los ratios de celdas secuenciales varían ~3.5–9× según qué celda agarra la fase cargada), no un ±5–10 % optimista.

**Reproduce (Regla 11):**
```powershell
cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "wire06_paired_ab"
cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "find1039_hold"
cargo bench -p vantadb --bench wal_throughput -- "wal_throughput/periodic/batch_(1|100|1000)/plaintext"
```
Logs completos (no versionados): `$env:TEMP\opencode\find182_paired_ab.log`, `$env:TEMP\opencode\find182_hold.log`, `$env:TEMP\opencode\find182_wal.log`.

**1) A/B pareado OFF vs ON (misma ventana, chunk 32, p1/w1) — `wire06_paired_ab`:**

| sample | ON/OFF |
|---|---|
| s1 (warmup, excluido de las stats) | 0.72× |
| s2 | 0.95× |
| s3 | 1.11× |
| s4 | 1.03× |
| s5 | 1.06× |
| s6 | 0.99× |
| s7 | 1.01× |
| s8 | 1.00× |
| s9 | 0.94× |
| s10 | 0.88× |
| s11 | 0.82× |

**n=10 (sin warmup): mediana 0.995×, rango 0.82–1.11×.** Con s1 incluido: mediana 0.99×, media 0.96×. FIND-1039 midió 1.05× (0.98–1.20×): mismo veredicto dentro del ruido y a años luz del 5.19–9.1× histórico de §13.1/WIRE-06 (2026-09-04/28, pre-threshold-128 de FIND-1045).

**2) Atribución del hold por segmento — `find1039_hold` (tiempo mediano de criterion por 400 nodos):**

| Celda | Qué togglea | Tiempo/iter | ms/op | ops/s |
|---|---|---|---|---|
| `insert_direct` | `engine.insert` por nodo | 1.2720 s | 3.180 | 314 |
| `insert_direct_never` | idem, sin fsync WAL (`Never*`) | 1.2488 s | 3.122 | 320 |
| `b1_full` | batch 1, HNSW ON, WAL ON | 1.3420 s | 3.355 | 298 |
| `b1_no_hnsw` | batch 1, `InsertMode::Rebuild` | 22.627 ms | 0.0566 | **17 680** |
| `b1_no_wal` | batch 1, `skip_wal=true` | 1.4490 s | 3.6225 | 276 |
| `b1_no_hnsw_no_wal` | ambos OFF (piso) | 5.8723 ms | 0.0147 | **68 100** |
| `b32_full` | batch 32 | 1.8212 s | 4.553 | 220 |

Deltas (medianas de criterion; no componen; cada uno con su caveat):
- **HNSW add:** `b1_full − b1_no_hnsw` = **3.298 ms/op → 98.3 % del hold**. Confirma FIND-1039 (97.8 %). Dos caveats heredados/medidos: (i) se mide en el camino batch (`b1_*`) y se infiere al hold de `insert_with_frame` (O6 de FIND-1039) — este run divergió MÁS que el de FIND-1039 en esa inferencia (`b1_full` 3.355 vs `insert_direct` 3.180: b1 es +5.5 % más lento; en FIND-1039 era −6.5 % más rápido); (ii) la celda `b1_no_hnsw` usa `InsertMode::Rebuild`, que el propio bench documenta como "≠ push+drain HNSW" — el Δ es el costo de la fase HNSW del batch, no un timer exacto dentro del guard. El gap es ≈58× (casi 2 órdenes de magnitud), así que ningún ruido plausible invierte la conclusión.
- **WAL append:** en ESTE run `b1_full − b1_no_wal` = **−0.27 ms (negativo, el WAL-on fue más rápido) → dentro del ruido, no medible**. El +4.2 % que suele citarse es de FIND-1039 (`FIND-1039.md:129`, esa corrida sí dio positivo); no se hereda como medido hoy. El microbench WAL-only da 8.8 µs/record = 0.26 % del op de 3.355 ms (sin el serialize/clone del engine).
- **fsync WAL:** `insert_direct − insert_direct_never` = 0.058 ms/op ≈ 1.8 % (ruidoso, único número WAL-side positivo de este run) → consistente con FIND-61 (fsync no domina).
- **Piso:** 0.0147 ms/op ≈ 0.4 %.
- **Batching:** `b32_full` 4.553 vs `b1_full` 3.355 ms/op. **No se usa como pilar:** en FIND-1039 la relación era plana (2.088 vs 2.105) y acá se invierte; son celdas secuenciales no pareadas, exactamente el caso que el doc del bench marca como ruido-dominado. La evidencia decisiva de batching es el A/B pareado (0.995×) y el barrido N plano de FIND-1039, no esta fila.

**3) WAL-only — `wal_throughput/periodic/batch_*/plaintext` (10k records/iter, cold fsync):**

| batch | tiempo | throughput |
|---|---|---|
| 1 | 87.965 ms | **113.68 Kelem/s** |
| 100 | 53.038 ms | **188.55 Kelem/s** (1.66×) |
| 1000 | 13.039 ms | **766.91 Kelem/s** (6.7×) |

El WAL sí se amortiza por lote (6.7× a N=1000). Pero el WAL es una fracción menor del op end-to-end (≤ unas pocas %, no medible hoy con ruido; 0.26 % por el microbench), así que amortizarlo no mueve el techo mientras HNSW domine.

**4) Qué NO se midió (declarado):**
- `canonical_p99`: rebuild del índice de 100k GloVe por sample (≈33 min **estimados** a la tasa de hoy); re-mide el mismo add HNSW ya atribuido. No hay diff de perf de producción que comparar (Regla 9 no aplica a una decisión).
- `wire06_attribution` (existence check `skip_existing_check=false`, que SÍ usa la producción en `ingestion.rs:278`): el 98.3 % se midió con `skip_existing_check: true` (`ingestion_concurrent.rs:660`). El check extra de producción solo puede AGRANDAR el hold y achicar la fracción HNSW → 98.3 % es cota superior de la **fracción HNSW del hold**, no un mínimo; la conclusión "HNSW domina" no se debilita.
- Concurrencia de K threads sobre `insert()` single: es justamente lo que la pata (b) agregaría; sin evidencia de que el batching suba el techo, no se construye el coordinator para medirlo.

### Decisión (cierre)
- **Pata (a) segmentos appendables → DEFER.** No existen (solo el presupuesto del compactor, `config.rs:349`); es un diseño de arquitectura nuevo (segmentos inmutables + compactación background) que requiere ADR propia, y ADR-0037 (d) mantiene el lock. El hold lo domina HNSW (98.3 %), así que no mueve el techo.
- **Pata (b) variant engine-level con watermark → DEFER.** El techo marginal medido es ≈0 (pareado 0.995×): HNSW posee 98.3 % del hold y el add por nodo no se amortiza por lote. Un coordinator con ventana de pérdida declarada (R1 ack-antes-de-fsync, R2 muerte del coordinator) por ≈0 de ganancia es todo riesgo y ninguna ganancia alcanzable. **No se implementó `WalBatchConfig`, ni watermark, ni ack `returned = queued`** — el contrato de ack sigue `returned ⇒ applied + durable per SyncMode`.
- **Señal de reapertura:** cuando `CPIndex::insert_hnsw` deje de dominar el hold (p. ej. HNSW < 50 %) Y el pareado OFF/ON muestre ≥2×, reabrir con los números en la fila.
- **Palanca real: `CPIndex::insert_hnsw`** (`src/index/graph/core.rs:433`, ~2–3.3 ms/add; dominio `vanta-engine`/`vanta-tuner`) → **`FIND-1105` registrada en `docs/dev/Backlog.md`** (§ Media 2026-12-18).

### Verificación (transcripts)
| Comando | Salida |
|---|---|
| `cargo fmt --check` | exit 0 |
| `cargo clippy -p vantadb --all-targets -- -D warnings` | `Finished dev profile ... in 1m 01s`, exit 0 |
| `cargo clippy -p vantadb --features async-ingestion --lib --tests -- -D warnings` | `Finished dev profile ... in 1m 28s`, exit 0 |
| `cargo nextest run --profile audit -p vantadb --features async-ingestion --lib -E 'test(ingestion) or test(wal) or test(insert) or test(reopen)'` | `Summary [16.842s] 224 tests run: 224 passed, 2788 skipped` |
| `node scripts/docs/check-docs.mjs` | exit 0 |
| `node scripts/docs/check-links.mjs` | exit 1 — 1 link roto pre-existente ajeno (`docs/dev/avance/activo/core-engine.md:2567 → ../../tasks/FIND-917.md`) |
| `node scripts/docs/gen-index.mjs --check` | exit 1 — stale por 10 documentos no versionados de otros carriles; NO se corre `--write` (hornearía WIP ajeno) |

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — la medición resolvió si algún escenario justifica la pata (b) |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% (5/5 steps) |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — no aplica: sin input nuevo, auth, dependencias ni FFI; la decisión documenta un protocolo de durabilidad que NO se toca. Si se implementara (b) se delegaría a `vanta-audit`.
- [x] **PERFORMANCE** — aplica: hot path de escritura. Baseline: `BENCHMARKS.md` §13 (FIND-1039: HNSW 97.8 %, batching 1.05× pareado). Re-medido antes de decidir (Regla 9): HNSW 98.3 %, pareado 0.995×.

## Steps

### Step 1: Baseline mecánico y tests de concurrencia
- **Archivos:** `src/ingestion.rs` (solo la aserción del test stale)
- **Acción:** `cargo check -p vantadb`; `cargo nextest run --profile audit -p vantadb --features async-ingestion --lib -E 'test(ingestion) or test(wal) or test(insert) or test(reopen)'`
- **Verify:** todos exit 0
- **Estado:** ✅ COMPLETED (`cargo check` OK; 224/224). **Hallazgo colateral arreglado inline:** `ingestion::tests::batched_pipeline_acks_every_task_and_persists_all` estaba ROJO en develop desde FIND-640 (esperaba 8 records WAL; el frame de txn aporta Begin+Prepare+Commit → 11). Solo se compila con `--features async-ingestion` (ningún lane de CI lo corre), por eso no se veía. Fix de 2 líneas en la aserción (8 + 3 marcadores); el reviewer independiente confirmó que la detección no es vacua (drop → 10, dup → 12) y que el test pasa.

### Step 2: Re-medición del batching (A/B pareado + atribución del hold)
- **Archivos:** `benches/ingestion_concurrent.rs` (sin cambios)
- **Acción:** `cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- "wire06_paired_ab"` y `-- "find1039_hold"`; transcribir ratios y ms/op
- **Verify:** criterio emite las tablas; números transcriptos
- **Estado:** ✅ COMPLETED (pareado n=10 mediana 0.995×; hold HNSW 98.3 %; ver §Medición)

### Step 3: Re-medición WAL-only
- **Archivos:** `benches/wal_throughput.rs` (sin cambios)
- **Acción:** `cargo bench -p vantadb --bench wal_throughput -- "wal_throughput/periodic/batch_(1|100|1000)/plaintext"` (subset reproducible del sweep, mismo método 10k records cold fsync)
- **Verify:** criterio emite las celdas; números transcriptos
- **Estado:** ✅ COMPLETED (113.68 → 188.55 → 766.91 Kelem/s; el WAL amortiza, pero es fracción menor del op)

### Step 4: Decisión por pata + FIND de la palanca real + addendum ADR-0038
- **Archivos:** `docs/dev/tasks/FIND-182.md`, `docs/dev/architecture/adr/ADR-0038-wal-fsync-batching-opt-in.md`, `docs/dev/Backlog.md` (`FIND-1105`)
- **Acción:** con los números: (i) si confirma ≈1× → cerrar (a)/(b) como DEFER-justificado, fila FIND para `CPIndex::insert_hnsw`, addendum en ADR-0038; (ii) si algún escenario justifica (b) → implementarla SOLO con watermark SeqCst y ack post-sync (steps nuevos)
- **Verify:** cada pata con veredicto citando el número; ADR addendum escrito
- **Estado:** ✅ COMPLETED (i: DEFER de ambas patas; `FIND-1105` en el Backlog; addendum en ADR-0038)

### Step 5: Verify full + OCR + review P2-01 + commit local
- **Archivos:** task file, ADR, Backlog, `src/ingestion.rs` (fix de test)
- **Acción:** `cargo fmt --check`; `cargo clippy -p vantadb --all-targets -- -D warnings`; suite acotada del Step 1; `pwsh dev-tools/ocr-review.ps1 -Format json`; review por agente distinto (`vanta-review`, ronda 1 con cambios aplicados → re-review); commit vía `dev-tools/git-commit-isolated.ps1`
- **Verify:** todo verde; commit local con task ID
- **Estado:** ⏳ IN PROGRESS

## Dependencias
- Ninguna (wave 7; FIND-1039 ya cerró sobre `insert.rs`).

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador.

- **Revisor:** vanta-review (contexto fresco, sesión hija `ses_d77f909…`)
- **Tier:** adversarial (`src/storage/**` y `src/wal.rs` son paths del contrato aunque el diff final sea docs/bench/test)
- **Premisa (H-07):** **confirmada** por el revisor, re-ejecutada por él: `rg -n 'WalBatchConfig|wal_group_commit|group_commit_loss_window' src` → 0 matches (exit 1); `rg -n 'segment_optimizer' src/config.rs` → primer hit `:349`.
- **Enfoque:** aprobado en lo medular (pareado A/B + hold como evidencia del DEFER de (b)); cuestionada la base del DEFER de (a) (regla en vez de número) y la honestidad de los números WAL/batching.
- **Cómo se probó:** el revisor recomputó las 11 filas del pareado desde el log, las 7 celdas del hold, las 3 celdas WAL, verificó el conteo del test (8 Insert + 3 marcadores), y re-corrió fmt + el test del fix.
- **Checklist anti-hábitos tóxicos:** [x] sin salidas inventadas · [x] acceptance contra comandos exactos · [x] fallo declarado · [x] SDP cubre el dominio · [x] sin over-claim
- **Ronda 1 (veredicto):** ❌ cambios requeridos — Critical: FIND-1066 colisionaba con una fila completada y no había fila nacida · Required: (a) decidida por regla; "WAL ≈4 %" importado y contradicho por el log de hoy; ruido/regresión de criterion no declarados y b32-vs-b1 invertido vs FIND-1039; verify solo en prosa.
- **Disposición ronda 1:** todos los Required y el Critical corregidos (FIND re-numerada a `FIND-1105` y registrada; Spec 1 por evidencia; signo del WAL propio y 4.2 % atribuido a FIND-1039; regresión cross-run e inversión b32 declaradas y pilar removido; transcripts de verificación añadidos; n=10 sin warmup; caveats O6/skip_existing_check/Rebuild restaurados; contadores y tamaño de archivo corregidos). Optativos: `canonical_p99` y `BENCHMARKS.md` no actualizados → trade-off declarado.
- **Ronda 2 (veredicto):** ❌ cambios requeridos — sin Critical; Required: (1) la fila 2 del Spec decía 0.99× cuando la mediana n=10 es 0.995×; (2) el rango "+41 % a +118 %" vs FIND-1039 no cubría las celdas chicas (real +25.8 % a +118.1 %). Optativos: caveat `Rebuild` y "cota superior de la fracción HNSW" en el ADR. Nits: ≈58× (casi 2 órdenes), ≈33 min es estimación.
- **Disposición ronda 2:** corregidos 0.995× (n=10), rango +26 % a +118 % (principales +41 %–+118 %) en task file y ADR, caveat `Rebuild` + "upper bound of HNSW's share" en el ADR, ≈58× y "estimados" anotados.
- **Ronda 3 (veredicto):** ✅ **approve** (0 Critical · 0 Required · 0 Optional; 3 Nits: `lastAction` desactualizado, "≈33 min" sin "estimados" en el ADR, notación de logs con llaves). Nits aplicados post-approve (cosméticos, sin cambio de contrato): `lastAction` al día, "≈33 min estimados", logs expandidos a las 3 rutas. Hash revisado en ronda 3: task `88666C97…`, ADR `6C59A469…` (el hash cambia con los nits; el contenido contractual es el revisado).
- **Premisa (H-07) final:** confirmada por el revisor en las 3 rondas (`rg` → 0 matches; `segment_optimizer` primer hit `:349`).

## Notas
- El contador WIP del server está inflado por task files archivados (bug conocido); el orquestador asignó la tarea y FIND-1039 ya cerró sobre `insert.rs`, así que este carril es el único sobre la zona.
- Appetite 3d (no 1sem): la decisión se toma con la medición, no con una implementación nueva.
- **`FIND-1105`** se registró en `docs/dev/Backlog.md` (§ Media 2026-12-18). El ID libre se calculó como max(Backlog, tasks tree, avance, plans) = FIND-1104 → 1105: el Backlog solo no alcanza porque las filas completadas se eliminan (FIND-1066..1104 ya estaban consumidas en el árbol de tareas).
- **`BENCHMARKS.md` no actualizado** (trade-off declarado): los números de hoy son de una host cargada y no comparables con la corrida canónica de FIND-1039; §13 sigue siendo el registro válido. Actualizarlo con números cross-run incomparables contradiría la Regla 11.
- **Gates docs al cierre (pre-existentes, ajenos):** `check-links` exit 1 por 1 link roto en `docs/dev/avance/activo/core-engine.md:2567` (`../../tasks/FIND-917.md`); `gen-index --check` stale por 10 documentos no versionados de otros carriles → NO se corre `--write` (hornearía WIP ajeno). `check-docs` exit 0.
- **Backlog compartido:** la fila se agregó al final del archivo (sección nueva) sin tocar filas ajenas; el commit usa índice aislado con verificación por contenido.
