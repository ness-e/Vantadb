---
title: "FIND-314: adapter opcional pgvector en competitive_bench y beir_recall_bench"
kind: task
status: completed
description: "Añade pgvector como engine opcional (opt-in vía PGVECTOR_DSN + psycopg/pgvector) en competitive_bench.py y beir_recall_bench.py, con timers separados (FIND-253), teardown limpio, skip explícito sin entorno y cobertura offline en --self-test. Sin números medidos en este entorno."
---

# FIND-314: engine opcional `pgvector` en los harnesses de benchmark

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-314`, Batch 6, Wave 0)
- **Tier:** Fast
- **Estado:** ✅ COMPLETED
- **Base HEAD:** `c8d8c34e4` (`develop`)

## Impacto mapeado (Regla 0)

- **Archivos modificados:**
  - `benchmarks/competitive_bench.py`: import opcional (`psycopg`, `pgvector.psycopg.register_vector`), helpers `_pgvector_sql` / `_format_pgvector_literal`, función `bench_pgvector`, helper `build_engine_registry`, versiones `psycopg`/`pgvector` en `detect_versions()`, y casos offline en `run_self_test()`.
  - `benchmarks/beir_recall_bench.py`: import opcional (`psycopg`, `pgvector.psycopg.register_vector`), helpers `_pgvector_sql` / `_format_pgvector_literal` / `_pkg_version`, función `bench_pgvector`, registry `ENGINE_REGISTRY` + `resolve_engines()`, versiones `psycopg`/`pgvector` en `report["environment"]`, y casos offline en `run_self_test()`.
- **Superficie no afectada:** los engines por defecto (`vanta,lance,chroma,qdrant` en `competitive_bench.py` y `vanta,sqlite-vec` en `beir_recall_bench.py`) y sus rutas de medición no cambian. Ningún número de benchmark existente se altera.
- **Límite declarado de entorno:** `docker`, PostgreSQL, `psycopg` y `pgvector` no están disponibles en este entorno. No se ejecutó ni se inventó ninguna medición real de `pgvector`.

## Contrato

Ambos harnesses registran `pgvector` como engine opcional opt-in (nunca en `--engines` por defecto). Sin `psycopg`/`pgvector` o sin `PGVECTOR_DSN`, el engine se omite explícitamente con `[SKIP]` (sin excepción ni panic). Cuando corre contra un servidor PostgreSQL con la extensión `vector`, separa los timers según `FIND-253` (setup vs ingest vs indexación HNSW) y ejecuta `DROP TABLE IF EXISTS` + `close()` en `finally`.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Cómo activar `pgvector`? | Opt-in explícito con `--engines ...,pgvector` y variable de entorno `PGVECTOR_DSN`. Los defaults no-docker no cambian. |
| 2 | ¿Qué driver se usa? | `psycopg` v3 + `pgvector.psycopg.register_vector` (import opcional guardado con `HAS_PGVECTOR`). |
| 3 | ¿Qué métrica e índice usa? | `competitive_bench.py`: `cosine` (`<=>`, `vector_cosine_ops`) y `euclidean`/`l2` (`<->`, `vector_l2_ops`). `beir_recall_bench.py`: `cosine` (`<=>`, `vector_cosine_ops`). Ambos crean índice HNSW `WITH (m = 16, ef_construction = 100)`. |
| 4 | ¿Cómo se cumplen los timers `FIND-253`? | Setup (`setup_time_ms`) = `connect` + `CREATE EXTENSION IF NOT EXISTS vector` + `register_vector` + `DROP/CREATE TABLE` + preparación de filas `np.float32`. Ingest (`ingest_throughput` / `ingest_s`) = `executemany` + `commit`. Index (`index_time_ms`) = `CREATE INDEX ... USING hnsw` + `commit`. Warm-up de hasta 10 queries excluido de las latencias medidas. |
| 5 | ¿Cómo se evita fuga de estado o SQL inválido? | Nombre de tabla validado contra `^[a-z_][a-z0-9_]*$`, `dim > 0`, métrica whitelisted, literales verificados como finitos (sin NaN/Inf). Teardown en `finally`: `rollback`, `DROP TABLE IF EXISTS`, `close`, registrando errores como `[WARN]` sin enmascarar excepciones de la corrida. |
| 6 | ¿Qué pasa con la memoria RSS en `competitive_bench.py`? | Declarado en docstring: al ser cliente-servidor, `mem_peak_rss_mb` y `mem_leak_rss_mb` solo miden el proceso Python cliente, no el servidor PostgreSQL. |

## Invariantes de dominio

- **Filosofía no-docker preservada:** el set por defecto de ambos benchmarks sigue siendo 100% local/embebido sin Docker ni servidor externo.
- **No-fabricación de datos:** no se registran métricas de `pgvector` hasta ejecutar el harness contra un entorno real con PostgreSQL + `pgvector` + `psycopg` + `PGVECTOR_DSN`.
- **Contratos offline verificables:** `run_self_test()` de ambos scripts valida registro, skip sin dependencia, skip sin `PGVECTOR_DSN`, construcción/validación de SQL y literales, separación de timers `FIND-253` con stub `psycopg`, y teardown (`DROP TABLE` + `close`).

## Steps

1. Inspeccionar el patrón de import opcional, registry, timers `FIND-253` y `--self-test` en `benchmarks/competitive_bench.py` y `benchmarks/beir_recall_bench.py`.
2. Implementar el adapter opcional `pgvector`, helpers SQL/literal, registry testable y cobertura `--self-test` en `benchmarks/competitive_bench.py`.
3. Implementar el adapter opcional `pgvector`, helpers SQL/literal, `ENGINE_REGISTRY`/`resolve_engines()` y cobertura `--self-test` en `benchmarks/beir_recall_bench.py`.
4. Ejecutar `--self-test` en ambos scripts y `ruff check` sobre ambos archivos; corregir hallazgos de lint en las líneas nuevas.
5. Documentar la tarea en `docs/dev/tasks/complete/FIND-314.md` con estado `completed`.

## DoD

| Nivel | Gate |
|---|---|
| **Offline** | `.\.venv\Scripts\python.exe benchmarks/competitive_bench.py --self-test` → exit 0 (`24/24 PASS`). |
| **Offline** | `.\.venv\Scripts\python.exe benchmarks/beir_recall_bench.py --self-test` → exit 0 (`54/54 PASS`). |
| **Lint** | `ruff check benchmarks/competitive_bench.py benchmarks/beir_recall_bench.py` sin errores en las líneas añadidas (hallazgos preexistentes fuera de alcance documentados). |
| **Honestidad** | Cero números inventados de `pgvector`; la corrida real queda condicionada a un entorno con PostgreSQL + `pgvector` + `psycopg` + `PGVECTOR_DSN`. |
| **Task file** | `docs/dev/tasks/FIND-314.md` completo, `status: completed`, sin placeholders ni pipes sin escapar en tablas. |

## Review

- **Tier:** Fast
- **Estado:** ✅ APPROVE
- **Revisor:** subagente `research` independiente (`276eb5c0-9c0a-41c5-a7f5-b94d16d4e1ba`)
- **Veredicto:** APPROVE
- **Commit:** `e3343f422` (local, sin push)
- **Notas:** Separación de timers `FIND-253`, teardown en `finally`, defaults no-docker preservados y cero números fabricados verificados. Para la corrida real: instalar `pip install "psycopg[binary]" pgvector`, exportar `PGVECTOR_DSN`, y ejecutar con `--engines ...,pgvector`.
