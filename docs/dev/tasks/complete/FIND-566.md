---
title: "FIND-566 — `check_memory_pressure()` del executor es un no-op"
kind: task
status: completed
description: "El probe de admisión compara `ALLOCATED_BYTES` (que vuelve a 0 tras cada query) contra 2 GiB; nunca mira la memoria real del proceso."
---

# FIND-566 — `check_memory_pressure()` del executor es un no-op

- **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (core · Media · 1d)
- **Prioridad:** Media · **Esfuerzo:** 1d · **Wave:** 4
- **SDP:** systematic-debugging, test-driven-development

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb -E 'test(rss_over_limit)' --build-jobs 4`
  — antes: el `SELECT` pasaba (`Ok`) con `rss_threshold = 1.0` y `memory_limit = 1`
  (el probe comparaba `ALLOCATED_BYTES == 0` contra 2 GiB) → después: `Err(ResourceLimit("Memory pressure: …"))`.
- **Contrato:** `cargo nextest run --profile audit -p vantadb -E 'test(pressure) or test(governor)' --build-jobs 4` +
  `cargo clippy -p vantadb --all-targets -- -D warnings` + `cargo fmt --check` verdes.

## Premisa (verificada en HEAD)

- `src/executor.rs:387-393` — `check_memory_pressure()` construye un `ResourceGovernor::new(2 * GIB, 50)`
  y llama `request_allocation(0)`. Con `bytes = 0` la única condición que puede fallar es
  `ALLOCATED_BYTES > 2 GiB`; el contador lo llena solo `execute_plan` (línea 808) y el
  `AllocationGuard` (líneas 245-254) lo devuelve en **todos** los caminos de salida (FIND-555),
  así que en régimen normal vale 0. No toca `_get_rss_virt()` en ningún punto.
- `src/governor.rs:44-68` — `request_allocation` compara contra `self.max_memory_bytes`; no consulta el sistema.
- `src/storage/engine/stats.rs:113-205` — `check_pressure()` **sí** mide RSS real
  (`_get_rss_virt()`, FND-01-F1) contra `config.memory_limit * config.rss_threshold`, y solo lo
  llaman los paths de escritura (`insert.rs:151,431`, `delete.rs:20,189`). Es el guard real; el
  del executor no lo invocaba.

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/executor.rs` (bloque `impl Executor`: 286-882 + tests
  884-2700), `src/governor.rs` (1-243), `src/storage/engine/stats.rs` (100-215),
  `src/storage/engine/tests/stats.rs` (231-330), `.opencode/rules/memory-budget.md` (completo).
- **Referencias hacia dentro:** `execute_statement` → 42 callers (tests inline + `vantadb-mcp/tests/*`
  + `vantadb-server/tests/mcp_integration.rs`); `Executor` usado por `vantadb-server`,
  `vantadb-mcp` y `src/cli_handlers/data.rs:288`. `check_memory_pressure` es privada: 1 caller
  (`execute_statement`).
- **Referencias hacia fuera:** `check_pressure` (público en `StorageEngine`), `_get_rss_virt`
  (`pub(crate)`, `src/metrics/core/mod.rs:733`), `MemoryGovernor` (watermarks propios).
- **Veredicto impacto:** **medio**. Delegar en `check_pressure` extiende a los paths de lectura el
  rechazo que las escrituras ya sufren bajo presión real (ese es el objetivo). Sin cambio de API
  pública, sin feature flag, sin dependencias nuevas. Riesgo: con `memory_limit` por debajo del
  footprint base del proceso, todo statement (lectura incluida) es rechazado — es la política que
  `stats.rs` ya aplica a escrituras y con `memory_limit: None` (default) el límite es la RAM del
  host, así que el riesgo solo aparece con configuración explícita agresiva.

## Steps

- [x] Discovery + premisa verificada + task file
- [x] RED: test que falla con el código actual (seam: `memory_limit: Some(1)` + `rss_threshold: 1.0`)
- [x] GREEN: `check_memory_pressure` delega en el guard real por RSS
- [x] Verify: clippy + fmt + nextest filtrado (pressure/governor + executor)
- [x] Review P2-01 (`vanta-review`)

## Evidencia de verificación

| Comando | Resultado |
|---|---|
| `cargo nextest run --profile audit -p vantadb -E 'test(rss_over_limit)' --build-jobs 4` | RED antes: `1 failed` (`Read([])`); GREEN después: `1 passed` |
| `cargo nextest run --profile audit -p vantadb -E 'test(pressure) or test(governor)' --build-jobs 4` | 45 passed (el reviewer re-corrió el superconjunto `test(rss) or …` → 50 passed) |
| `cargo nextest run --profile audit -p vantadb -E 'test(executor)' --build-jobs 4` | exit 0 (un primer intento no compiló: `src/storage/vfile.rs` roto por otro carril, ajeno a esta tarea; reintento verde) |
| `cargo clippy -p vantadb --all-targets -- -D warnings` | clean |
| `cargo fmt --check` | clean |
| `node scripts/docs/check-links.mjs` | 0 enlaces rotos |
| `scripts/validate-docs-coverage.ps1` | rojo **pre-existente**: solo `skills mirror drift (FIND-83)` |
| `node scripts/docs/gen-index.mjs --check` | rojo **de otro carril**: índice desactualizado por `docs/dev/plans/2026-12-04-proof-of-write.md` |

`check-docs.mjs` reporta `docs/dev/tasks/FIND-566.md` solo como *orphan*: el plan lo
enlaza al cerrar la wave, y `docs/dev/plans/**` está fuera de la zona de esta tarea.

## Decisión de diseño

Delegar en `StorageEngine::check_pressure()` en vez de reimplementar la comparación: es el único
guard que ya mide RSS real y respeta `memory_limit`/`rss_threshold`/watermarks del
`MemoryGovernor`. Duplicar esa política en el executor habría creado un segundo umbral que deriva.
El costo es el mismo syscall (`GetProcessMemoryInfo`/`/proc/self/statm`) por statement y, bajo
presión, la misma evicción de nodos fríos que ya ocurre en escrituras.

## Invariantes de dominio

- `execute_plan` conserva su presupuesto propio (`request_allocation(estimated_mem_cost)` +
  `AllocationGuard`) — FIND-562 mide la calidad de esa estimación, no esta tarea.
- `ALLOCATED_BYTES` sigue saturando en 0 al liberar (FIND-572) — no se toca `governor.rs`.
- `rss_threshold == 0.0` sigue deshabilitando el guard (`stats.rs:115`).

## Review (P2-01)

- **Reviewer:** `vanta-review` (sesión `ses_dbacd9586ffeb5Djehy3zQbPWd`), contexto distinto del autor (P2-01 ok).
- **Ronda 1:** `changes-required` — código, contrato y concurrencia aprobados; bloqueante único: doc drift
  (`docs/user/operations/GC_TTL.md:133` y `docs/wiki/modules/memory-budget.md:18` describían el
  back-pressure como write-only). Nits: control positivo ausente, línea en blanco.
- **Ronda 2 (correcciones):** doc actualizada a "toda sentencia, lecturas incluidas · mide RSS real ·
  evicta y rechaza"; `test_execute_statement_allows_statement_under_rss_limit` agregado como control
  positivo; línea en blanco. Re-verificación del reviewer: `test(rss) or test(pressure) or test(governor)`
  → 50 passed, `check-links` exit 0.
- **Veredicto final:** ✅ `approve`.

## Deuda declarada (no bloqueante, aceptada por el reviewer)

- Doble `_get_rss_virt()` por escritura (`executor.rs:373` + `insert.rs:151`): defensa en profundidad
  para llamadores directos de la API de storage; ~1 syscall.
- `evict_cold_nodes_inner` clona el set `Hot` completo bajo presión (`maintenance.rs:451-458`), ahora
  también alcanzable desde lecturas — acotado al rango en que la sentencia se rechaza igual.
- Tests de `vantadb-mcp` / `vantadb-server` (que instancian `Executor`) no se corrieron por la regla
  de una sola combinación de features por wave; el checkpoint de la wave con `--workspace` los cubre.
