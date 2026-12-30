---
title: "`certification.yml` — HEAVY: Certification - tests, benches, chaos, fuzz"
kind: runbook
status: active
description: "Suite completa de certificación que ejecuta todos los tests pesados de VantaDB en modo release más benches, chaos y fuzz. Prueba estrés del protocolo, validación HNSW, recuperación de índices, persistencia de storage, concurrencia, memoria, failpoints, y tests..."
tags: [vantadb, ci, certification]
---

# `certification.yml` — HEAVY: Certification - tests, benches, chaos, fuzz

> Este runbook se llamó `heavy-certification-50.md` y titulaba el workflow `heavy-certification.yml`; ese fichero no existe desde la consolidación CI-08 (`a4c290914`), que lo fusionó con `heavy-bench-nightly.yml`, `chaos.yml` y `fuzz.yml` en `certification.yml`.

## ¿Qué hace?

Suite completa de certificación que ejecuta todos los tests pesados de VantaDB en modo release. Prueba estrés del protocolo, validación HNSW, recuperación de índices, persistencia de storage, concurrencia, memoria, failpoints, y tests de integración con datasets reales.

## ¿Cómo lo hace?

Jobs de certificación (la lista viva es el fichero: `rg -n '^  [a-z][a-z0-9_-]*:$' .github/workflows/certification.yml`). Los jobs de tests pesados son 9, cada uno ejecutando tests específicos:

| Job | Tests que ejecuta | Flags | Timeout |
|-----|------------------|-------|---------|
| `stress-protocol` | `stress_protocol` | release, 1 thread | 180m |
| `hnsw-validation` | `hnsw_validation` | release, 1 thread | 120m |
| `hnsw-recall` | `hnsw_recall_certification` | release, 1 thread | 40m |
| `sift-validation` | `sift_validation` (opcional) | release, 1 thread | 45m |
| `competitive-bench` | `competitive_bench` (opcional) | release, 1 thread | 45m |
| `failpoint-tests` | `chaos_integrity`, `wal_resilience`, `crash_injection` | failpoints, 1 thread | — |
| `storage-persistence` | 17 tests de storage: `backend_tests`, `storage`, `durability_recovery`, `derived_index_recovery`, `index_reconstruction`, `fjall_cold_copy_restore`, `property_durability`, `file_locking_stress`, `schema_evolution`, `gc`, `mmap_index`, `mutations`, `antilocality_layout`, `tombstone_ann_vstore`, `multi_process_lock`, `operational_metrics`, `prefetch_benchmark` | release + cli, 1 thread | 90m |
| `text-index` | `text_index_recovery` | release, 1 thread | 60m |
| `memory-concurrency` | `memory_brutality`, `memory_export_import`, `concurrency_parity`, `memory_api`, `memory_telemetry`, `edge_cases`, `fuzz_proptest` | release, 1 thread | 90m |
| `other-heavy` | Tests de integración varios: `benchmark_internal`, `benchmark_datasets`, `cli_tests`, `structured_api_v2`, `python_sdk_boundary`, `hybrid_ranking_metrics`, `hybrid_retrieval_quality`, `basic_node`, `hardware_profiles`, `vector_scale_check`, `integration`, `multilingual_tokenizer_integration`, `columnar`, más tests de `vantadb-server` y `vantadb-mcp` | release + cli,arrow, 1 thread | 60m |

## ¿Qué tests usa?

~35 test binaries específicos de certificación (todos en modo `--release` y `--test-threads=1`).

## ¿Qué verifica

- Integridad del protocolo bajo estrés
- Precisión y recall del índice HNSW (incluyendo recall mínimo certificado)
- Validación contra dataset SIFT-1M (opcional)
- Recuperación ante fallos (crash injection, WAL resilience)
- Persistencia de storage y recuperación ante cortes
- Recuperación de índices de texto
- Operaciones concurrentes y uso de memoria en escenarios extremos
- Integración con CLI, Python SDK, MCP server, datasets reales

## Funcionalidad final

Certificar que VantaDB cumple con los estándares de calidad, durabilidad y rendimiento antes de releases. Es la suite más exhaustiva del proyecto.

## ¿Cuándo se ejecuta?

- **Push** a `main` con cambios en `src/**`, `tests/**`, `Cargo.toml`, `Cargo.lock`, `.config/nextest.toml`, `fuzz/**`, `vantadb-*/**`, `vanta-memory/**` o el propio workflow
- **Pull Request** con los mismos paths (sin `branches:`, para no perder el fuzz histórico)
- **Schedule** con tres crons, cada uno corre solo su familia: benches 02:00 diario, certificación domingo 03:00, fuzz lunes 06:00 UTC
- **Workflow dispatch** manual, con opciones para incluir SIFT validation y competitive benchmarks

## Benchmarks (absorbidos de `heavy-bench-nightly.yml`)

Los benches que corrían en el workflow nocturno ahora son jobs de este fichero:

| Job | Qué hace |
|-----|----------|
| `light-benchmarks` | Serie de benches con `cargo bench` (`hnsw_pure`, `hybrid_queries`, `canonical_p99`, `ingestion_concurrent`, …), cron diario 02:00. Cap 240 min (FIND-716) |
| `high-density` | `high_density` en el perfil de máxima densidad, cron diario 02:00. Cap 360 min (FIND-716) |
| `analyze` | Une los directorios de resultados y publica la comparación (tolera directorios faltantes) |
| `critcmp-regression` | Comparación critcmp opt-in contra un artefacto `critcmp-baseline` previo (input `enable_critcmp`) |

La serie canónica `canonical_p99` + `param_sweep` de la lane informativa vive en `nightly.yml` (job `bench-informational`). El análisis de regresiones usa `scripts/bench_regression.py` y abre un issue con cada regresión detectada.

## CI Gate (`ci-gate`)

Antes de cualquier job pesado corre el job `ci-gate`, que reutiliza `.github/workflows/ci-gate.yml`. Verifica que los 11 checks requeridos del ruleset de `main` estén en verde en el commit objetivo; si alguno está en rojo, el gate falla y todos los jobs de certificación se saltan (no se gasta ~8h de cómputo en una suite que fallaría igual).

- En **schedule**: el gate se aplica (aborta si el CI de main está en rojo).
- En **workflow_dispatch**: el gate se salta (el dispatch manual fuerza la ejecución).

Requiere `checks: read` en el calling job (los permisos del reusable solo pueden degradarse, no elevarse).
