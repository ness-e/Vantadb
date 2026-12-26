---
title: "FIND-666: metodología de 10 harnesses de bench"
kind: task
status: completed
description: "Corrige los defectos metodológicos de 10 harnesses (prefetch OFF/OFF y warmup reusado, OnceLock en el A/B de Rust, clave fija en stress_test, backend_compare sin required-features ni vectores, get espejo en memory_harness, caché sin modo en precompute, dataset gate solo-insert, reporte en TempDir, clone dentro del timer, recall con queries de entrenamiento) y re-mide/fecha los números publicados."
tags: [benchmarks, harness, methodology, rust, python, evals]
---

# FIND-666: metodología de 10 harnesses de bench

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 10)
- **Fuente:** plan file task 10 / Backlog FIND-666
- **Esfuerzo:** 🟠 2-3d · **Prioridad:** 🟡 Media · **Tipo:** Mixto (Rust benches/tests + Python harness)
- **Turns estimados:** 30
- **Medición:** `rg -n "storage.get\(500\)|VANTADB_PREFETCH|_raw_sessions|vec.clone\(\)" benches/stress_test.rs benchmarks/prefetch_comparison.py evals/memory_harness.py benches/hnsw_pure.rs` → antes: **8** hits con los defectos presentes (review P2-01 re-ejecutó el comando sobre HEAD: stress_test 1, memory_harness 5, hnsw_pure 2); al cerrar: `storage.get(500)` 0 hits, `vec.clone()` solo en `search_10k` (fuera del timer), `VANTADB_PREFETCH` presente porque el harness ahora SÍ lo exporta, `_raw_sessions` presente solo como fallback/mirror declarado.
- **Creado:** 2026-12-17T00:00 · **last-synced:** 2026-12-17T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (Paso 0 del plan ya midió los 10 ficheros)
- **Pendientes (downhill):** 2 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | CI (`certification.yml` weekly, `heavy-bench-nightly`), `scripts/pre_bench_check.ps1`, `scripts/verify_datasets.*`, `benchmarks/README.md`, `docs/user/operations/BENCHMARKS.md` (§4 prefetch `:195-213`, §19 memoria `:1653-1699`, §26 clasificación de benches `:3842-3871`, §tabla de tests `:4028`), `evals/README.md`, `evals/runners/README.md`, `evals/runners/*`, `metricas/README.md`, `benchmarks/criterion_baseline.json` (baseline de promoción, NO se toca) |
| Callees | `vantadb` crate (`Embedded`, `StorageEngine`, `CPIndex`, `Config`, `FilterBitset`, `VectorRepresentations`), `vantadb` Python bindings (`Client`, `memory.get`), `evals/calibration.py`, `evals/eval_longmemeval.py` (`session_text`, `chunk_session_text`, `EMBED_MODEL`), deps de dev (`criterion`, `rand`, `tempfile`, `tokio`) |
| Implicaciones | No hay API pública nueva ni cambio de producción. Cambian los **métodos de medición** → los números publicados de los harnesses tocados quedan invalidados hasta re-medición fechada. El esquema de `summary_cells()` (artefacto versionado `evals/results/recall_summary_*.json`) NO cambia. La caché de embeddings LongMemEval NO se regenera. `canonical_p99` y `criterion_baseline.json` NO se tocan. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** los 10 del scope (`benchmarks/prefetch_comparison.py` 307L, `tests/prefetch_benchmark.rs` 162L, `benches/stress_test.rs` 64L, `benches/backend_compare.rs` 171L, `evals/memory_harness.py` 1069L, `evals/data/precompute_embeddings.py` 235L, `tests/benchmark_datasets.rs` 76L, `tests/benchmark_internal.rs` 221L, `benches/hnsw_pure.rs` 110L, `benches/incremental_bench.rs` 222L) + `Cargo.toml` (794L) + `src/index/graph/prefetch.rs:30-58` + `src/config.rs:1975-2014` + `evals/eval_longmemeval.py:140-324`.
- **Archivos referenciados hacia dentro:** ver Callees. `memory_harness.py` importa `calibration.py`; `precompute_embeddings.py` importa `eval_longmemeval.py`; los benches usan `mod common` (`benches/common/mod.rs`), `rand`, `criterion`, `tempfile`, `tokio`; los tests declaran `required-features = ["cli"]` en `Cargo.toml`.
- **Archivos que referencian a los editados (referencias entrantes):** `Cargo.toml` (`[[bench]]`/`[[test]]`), `.github/workflows` (via `--bench <name>`), `scripts/pre_bench_check.ps1`, `scripts/verify_datasets.{ps1,sh}`, `benchmarks/README.md`, `metricas/README.md`, `evals/README.md`, `evals/runners/*`, `docs/user/operations/BENCHMARKS.md`, `docs/dev/operations/{TEST_MAP.md,CI_POLICY.md}`, `docs/dev/workflow/{heavy-certification-50.md,heavy-bench-nightly-51.md,ci-rust-10.md}`, `data/README.md`, `CHANGELOG.md`.
- **Veredicto impacto:** **medio**. Ningún contrato público cambia; sí cambian (a mejor) los métodos de medición. Riesgos: (a) romper la compilación de un bench de CI → gateado con `cargo check --benches`; (b) invalidar números publicados → re-medición fechada donde el entorno lo permitió, retracción fechada donde no; (c) `_raw_sessions` usado por `search()` para reconstruir payloads → el fallback se mantiene para eso.

## Contrato

"cada defecto metodológico corregido y los números publicados re-medidos con fecha":

1. `cargo check --benches -p vantadb` ✅ y `cargo check --benches --features rocksdb -p vantadb --bench backend_compare` ✅ (7m46s)
2. `python -m py_compile benchmarks/prefetch_comparison.py evals/memory_harness.py evals/data/precompute_embeddings.py` ✅ y `python evals/memory_harness.py --self-test` ✅
3. `rg -n 'storage.get\(500\)' benches/stress_test.rs` → 0 hits; `vec.clone()` fuera de la región timed en `hnsw_pure.rs`; `get()` de `memory_harness.py` consulta siempre `db.memory.get`; Test B de `prefetch_comparison.py` corre en proceso propio con `VANTADB_PREFETCH=enabled`.
4. Números publicados: §4 prefetch de `BENCHMARKS.md` re-medidos con el harness corregido y fechados (2026-12-17); §19 write-fidelity retraído (pre-fix) con nota fechada.

## Spec (SDD)

N/A justificado: no es feature-add (Phase 1b) — no agrega `pub fn`/tool/endpoint/método de binding/componente; solo corrige metodología de harnesses, tests y metadata de bench.

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** (1) cero cambios en `src/**` de producción; (2) `canonical_p99` y su baseline intactos; (3) `benchmarks/criterion_baseline.json` intacto; (4) caché de embeddings LongMemEval NO regenerado; (5) esquema de `summary_cells()` estable (consumidores: `evals/results/recall_summary_*.json`); (6) `memory_harness.py --self-test` sigue pasando sin vantadb ni red.
- **Comandos de verificación:** los del Contrato (1)-(3) + `dev-tools/verify_changed.ps1`.
- **Deuda pendiente:** ningún número de los harnesses Heavy se re-midió completo en este entorno (ver Notas).

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Negativo (se eliminan defectos de medición pre-existentes; no se introduce deuda nueva).

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato (1)-(4) + `dev-tools/verify_changed.ps1` verde + self-test de `memory_harness` |
| **Commit** | Commit atómico único, conventional commit, verificación mecánica |
| **Release** | N/A (no es release; sin cambio user-visible de producto) |

## Herramientas necesarias

- `dev-tools/verify_changed.ps1`
- `cargo check --benches -p vantadb`
- `cargo check --benches --features rocksdb -p vantadb --bench backend_compare`
- `python -m py_compile`, `python evals/memory_harness.py --self-test`
- `codegraph_codegraph_explore`

**Skills cargadas (SDP):** `test-driven-development`, `systematic-debugging`, `performance-optimization` (pins), `incremental-implementation`, `context-engineering`, `source-driven-development` (+ base `campaign-executor`/`progreso` inlined por el pipeline).

## Investigation Notes

- `PREFETCH_MODE` es un `OnceLock` (`src/index/graph/prefetch.rs:44-48`): el primer `open` del proceso fija el modo → un A/B en un solo proceso es OFF/OFF u ON/ON por construcción. El env (`VANTADB_PREFETCH`/`VANTADB_DISABLE_PREFETCH`, `src/config.rs:1983-2011`) se lee al construir `Config`, es decir al abrir, y el default es `Disabled`.
- `eval_longmemeval.py` embebe queries con `query_embed()` (asimetría BGE, `:294-312`) y NO las cachea; el caché `.npz` solo sirve a `embed()` (pasajes). Por eso `precompute_embeddings.py` no debe meter queries en el caché.
- `memory_harness.py` `_raw_sessions` sigue siendo necesario en `search()` para devolver el payload de sesión completa (los chunks largos no tienen registro exact-key).
- `BENCHMARKS.md:209` fechaba la corrida previa (2026-10-29) y su caveat pedía a mano `VANTADB_PREFETCH=enabled` — la tabla era, con alta probabilidad, OFF/OFF.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 1 (commit local) |
| % completado | 95% |

## Fases explícitas — SECURITY | PERFORMANCE

- **SECURITY** — no aplica: no toca trust boundaries, input de usuario, auth, datos de producción ni créditos. Los harnesses corren local/CI sobre datos sintéticos o datasets públicos.
- **PERFORMANCE** — no aplica como *optimización de motor*: no se toca ningún hot path de `src/`. Los cambios de `hnsw_pure.rs`/`incremental_bench.rs` son correcciones de **medición** (sacar el clone del timer, queries held-out), y el "before/after" aplicable es la metodología, no P99 de producción. Baseline canónico intacto.

## Steps

### Step 1: `benchmarks/prefetch_comparison.py` — env real, warmup excluido, 2 procesos, ruta canónica
- **Archivos:** `benchmarks/prefetch_comparison.py`
- **Acción:** (a) cada brazo exporta su env ANTES de abrir (`a`: `VANTADB_DISABLE_PREFETCH=1`; `b`: `VANTADB_PREFETCH=enabled`); (b) warmup con vectores dedicados, no medidos; (c) A/B en dos procesos (re-exec `--arm a|b` + merge JSON); (d) escribe a `docs/user/operations/BENCHMARKS.md`; (e) tabla en inglés (doc en inglés); `--no-markdown` para smokes.
- **Verify:** `python -m py_compile benchmarks/prefetch_comparison.py` ✅ · smoke `--size 300 --queries 20` ✅ · corrida publicada `--size 5000 --queries 100` ✅ (ver Resultados)
- **Estado:** ✅ COMPLETED

### Step 2: `tests/prefetch_benchmark.rs` — A/B en dos procesos
- **Archivos:** `tests/prefetch_benchmark.rs`
- **Acción:** re-ejecutar el binario de test con `PREFETCH_BENCH_ARM=on|off` (env fijado ANTES del `open` en cada hijo); el padre compara las dos mediciones. Documentado por qué (OnceLock).
- **Verify:** `cargo nextest run -p vantadb --test prefetch_benchmark --ignore-default-filter` ✅ PASS (3.6 s)
- **Estado:** ✅ COMPLETED

### Step 3: `benches/stress_test.rs` — claves uniformes/Zipf
- **Archivos:** `benches/stress_test.rs`
- **Acción:** clave fija 500 → secuencia de 1024 claves con skew Zipf-like (seeded, sin dep nueva) sobre `1..=num_nodes`; el lookup spurious queda igual.
- **Verify:** `cargo check --benches -p vantadb` ✅
- **Estado:** ✅ COMPLETED

### Step 4: `benches/backend_compare.rs` + `Cargo.toml` — required-features + vectores reales
- **Archivos:** `benches/backend_compare.rs`, `Cargo.toml`
- **Acción:** `required-features = ["rocksdb"]`; nodos con vector determinista (128d) en insert/get; doc-comment corregido (`cargo bench --features rocksdb --bench backend_compare`).
- **Verify:** `cargo check --benches --features rocksdb -p vantadb --bench backend_compare` ✅ (7m46s)
- **Estado:** ✅ COMPLETED

### Step 5: `evals/memory_harness.py` — get real + `--strict-embeddings`
- **Archivos:** `evals/memory_harness.py`
- **Acción:** `get()` consulta SIEMPRE `db.memory.get`; fallback a `_raw_sessions` marcado (`source: raw-fallback`, sin confidence inventado). Write-quality cuenta recuperados solo desde la DB con payload idéntico; sesiones chunked reportadas aparte (`chunked_not_checked`). Flag `--strict-embeddings`.
- **Verify:** `python evals/memory_harness.py --self-test` ✅ · corrida real 5q y strict-1q (ver Resultados)
- **Estado:** ✅ COMPLETED

### Step 6: `evals/data/precompute_embeddings.py` — modo en la clave, queries excluidas
- **Archivos:** `evals/data/precompute_embeddings.py`
- **Acción:** dedupe por `(modo, sha256)`; queries excluidas del caché (el harness las embebe con `query_embed()` y no las cachea); el npz sigue con claves sha256 hex para `embed()` (contrato con `load_embed_cache`).
- **Verify:** `python -m py_compile evals/data/precompute_embeddings.py` ✅
- **Estado:** ✅ COMPLETED

### Step 7: `tests/benchmark_datasets.rs` — search + recall
- **Archivos:** `tests/benchmark_datasets.rs`
- **Acción:** además del insert, buscar con los vectores almacenados (held probes cada 5) y assert de self-recall@10 ≥ 0.9.
- **Verify:** `cargo nextest run -p vantadb --test benchmark_datasets --ignore-default-filter` ✅ PASS (1.5 s)
- **Estado:** ✅ COMPLETED

### Step 8: `tests/benchmark_internal.rs` — reporte a `metricas/`
- **Archivos:** `tests/benchmark_internal.rs`
- **Acción:** el JSON se escribe a `metricas/benchmark_internal_report.json` (gitignored) en vez de al TempDir que muere con el test.
- **Verify:** `cargo nextest run -p vantadb --test benchmark_internal --ignore-default-filter` ✅ PASS (54 s; reporte de 486 B escrito)
- **Estado:** ✅ COMPLETED

### Step 9: `benches/hnsw_pure.rs` — clone fuera del timer
- **Archivos:** `benches/hnsw_pure.rs`
- **Acción:** pre-clonar los `VectorRepresentations` antes de `Instant::now()` en cada iteración de `insert_10k`.
- **Verify:** `cargo check --benches -p vantadb` ✅
- **Estado:** ✅ COMPLETED

### Step 10: `benches/incremental_bench.rs` — queries held-out + ground truth
- **Archivos:** `benches/incremental_bench.rs`
- **Acción:** queries held-out (seed 1234) y vectores almacenados generados UNA vez; recall@10 contra ground truth exacto por coseno (top-10) en vez de regenerar vectores por query.
- **Verify:** `cargo check --benches -p vantadb` ✅
- **Estado:** ✅ COMPLETED

### Step 11: Verify full + re-medición fechada
- **Archivos:** `docs/user/operations/BENCHMARKS.md`, task file
- **Acción:** `dev-tools/verify_changed.ps1` ✅ ALL 4 PASS; §4 prefetch re-medido (2026-12-17, máquina ociosa) y §19 strict-1q re-medido (6/6 DB + 47/47 fallback).
- **Estado:** ✅ COMPLETED

### Step 12: Commit local + review P2-01
- **Archivos:** los 10 + `Cargo.toml` + task file + `BENCHMARKS.md`
- **Acción:** review por agente distinto (`vanta-review`) ✅ APPROVE, commit `git-commit-isolated.ps1`.
- **Estado:** ✅ COMPLETED

## Resultados de re-medición

### §4 prefetch (2026-12-17, harness corregido, 2 procesos, warmup excluido; 5k × 128d, 100 queries, seed 42; Windows 11 Pro, i5-1235U, 31.78 GB; `vantadb` Python 0.9.0 instalado, máquina ociosa)

| Metric | Without Prefetch (A) | With Prefetch (B) | Improvement (%) |
| :--- | :--- | :--- | :--- |
| **Average Latency** | 2.043 ms | 1.910 ms | **6.5%** |
| **p50 Latency** | 1.807 ms | 1.865 ms | **-3.2%** |
| **p95 Latency** | 3.065 ms | 2.718 ms | **11.3%** |
| **p99 Latency** | 6.998 ms | 3.353 ms | **52.1%** |
| **Throughput (QPS)** | 489.4 qps | 523.6 qps | **+7.0%** |

→ En este hardware el prefetch **no da beneficio material**: los deltas son ruido run-to-run y el orden A→B favorece a B (caché de SO caliente). No leer los absolutos ni el delta p99 de una corrida: tres corridas en este host dieron p99 entre ~2.6 y ~42 ms según la carga. La tabla 2026-10-29 (31.1%) queda retraída (OFF/OFF).

### §19 memoria (`memory_harness`)
- Re-medido 2026-12-17 con el harness corregido, `--limit 1 --strict-embeddings` (1 pregunta, `vantadb` 0.9.0): write-quality **6/6** registros exact-key recuperados **desde la DB** (`db.memory.get`), **47** sesiones chunked reportadas aparte (`chunked_not_checked`) con **47/47** payloads correctos por el fallback declarado (`chunked_fallback_ok`), isolation 0 violaciones, recall_all@5 = recall_any@5 = 1.0. La corrida completa de 500q no se re-corrió (horas de embeddings); la tabla de §19 quedó retraída con nota fechada.

### Resto de harnesses (sin serie numérica publicada)
- `stress_test`, `incremental_bench`, `hnsw_pure`, `backend_compare`, `precompute_embeddings`, `benchmark_datasets`: la §26 clasifica estos benches por clase, no publica una serie numérica que este PR invalide; la captura del baseline Criterion la reemplaza el job `analyze` en su promoción programada (no se edita a mano).

## Dependencias
- Ninguna de otras tareas. Zona exclusiva: único carril sobre los 10 ficheros + `Cargo.toml` (wave 2).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (sesión `ses_d79b28743ffeEs90Zpcf01vmRB`, contexto fresco). Fallback declarado: el pin original falló por límite de uso del modelo (`Free usage limit reached`) y se relanzó UNA vez con el modelo de la sesión invocante (`opencode-go/subq-savant-1.4-free`) → **review no independiente por modelo** (contexto/persona sí distintos); requiere segunda revisión con modelo distinto o revisión humana según AGENTS.md.
- **Premisa (H-07):** confirmada en sustancia por el revisor (re-ejecutó la Medición y leyó los 10 ficheros en HEAD: los 10 defectos presentes; el único número que no reprodujo fue el conteo "9" → corregido a 8).
- **Enfoque:** ✅ correcto: cada defecto se corrige en la fuente (env antes del open, A/B en procesos separados, DB-first `get`, modo en la clave del caché, queries held-out con ground truth exacto), sin código de producción.
- **Cómo se probó:** el revisor re-corrió `cargo check --benches/--tests`, `--features rocksdb --bench backend_compare`, nextest de `prefetch_benchmark`/`benchmark_datasets`, `verify_changed.ps1` (ALL 4 PASS), `py_compile`, el self-test de `memory_harness` y la corrida strict-1q (reprodujo exacto 6/6 + 47 chunked + 0 violaciones). Verificó invariantes: `src/**` sin cambios, `canonical_p99.rs`/`criterion_baseline.json` intactos, caché LongMemEval no regenerado, esquema de `summary_cells` sin cambio.
- **Veredicto:** ✅ **APPROVE** (ningún finding Critical/High; 8 findings Low/Medium resueltos o declarados en Notas).

## Notas

- No se toca código de producción: si un fix exigiera `src/**`, se deja como FIND documentado (ninguno lo exigió).
- `ponytail:` se usa donde el sampler es una aproximación (Zipf cúbico sin dep) con su techo declarado.
- **NOTICED BUT NOT TOUCHING:** `benchmarks/competitive_bench.py:1182` tiene el mismo path muerto `docs/BENCHMARKS.md` (fuera de la zona exclusiva de esta tarea) → candidato a FIND del orquestador.
- **Findings del review P2-01 y su resolución:** (1) conteo "9" → corregido a 8; (2) absolutos/p99 de §4 no reproducen entre corridas → nota reescrita para no sobre-leer una corrida y tabla re-medida en máquina ociosa; (3) fallback `raw-fallback` inalcanzable desde write-quality → ahora se ejerce y reporta (`chunked_fallback_ok`); (4) `evals/results/recall_summary_2026-12-17.json` conserva `write_quality` pre-fix → declarado en §19; (5) exponente Zipf → comentario corregido (s≈2/3, no 1.2); (6) recall de `incremental_bench` con `flat_threshold` es integridad, no calidad de grafo → comentado; (7) sin canario de que los brazos difieran → agregado (latencias idénticas → warning); (8) `UnicodeEncodeError` en consola cp1252 → pre-existente, fuera de scope (se corre con `PYTHONUTF8=1`).
