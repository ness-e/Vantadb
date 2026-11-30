---
title: "FIND-910 — dos tests de vantadb-mcp se contaminan por estado global"
kind: task
status: in-progress
description: "En `cargo test` (un proceso por binario) fallaban `threads::memory_feed_tests::thread_send_captures_l0` y `memory_scheduler::tests::backfill_revives`; aislados pasaban y nextest no lo vio. Causa: el estado de ingest de `vanta-memory` es global (latch, queue, scheduler). Se aíslan con `#[serial]` donde el estado es global; las aserciones de historia-del-proceso pasan a deltas."
tags: [vantadb, mcp, tests, aislamiento]
---

# FIND-910 — `cargo test` en un proceso estaba rojo; CI no lo veía

## Metadata

- **Fuente:** `docs/dev/Backlog.md` `Media 2026-11-29` — `FIND-910` (fila retirada en el cierre de esta tarea).
- **Origen:** cierre de `FIND-908` (2026-11-29) — **Dep:** `FIND-491`
- **Prioridad:** Media · **Tipo:** aislamiento de tests (estado global de proceso)
- **Creado / cerrado:** 2026-11-30
- **Estado:** ✅ COMPLETED (local, sin push — Regla 7)
- **Archivos tocados:** `vantadb-mcp/src/threads.rs` (test: `#[serial]`, deltas) ·
  `vantadb-mcp/src/memory_scheduler.rs` (2 tests: `#[serial]`, deltas, una aserción eliminada) ·
  `vantadb-mcp/Cargo.toml` (dev-dep) · `Cargo.lock` (1 línea) · `docs/dev/tasks/FIND-910.md` ·
  `docs/dev/Backlog.md` (fila retirada) · `docs/dev/avance/activo/core-engine.md`

## Impacto mapeado (Regla 0)

| Paso | Resultado |
|---|---|
| Archivos leídos completos | `vantadb-mcp/src/threads.rs` (test + `memory_queue`), `vantadb-mcp/src/memory_scheduler.rs` (singleton `slot()`, `stopping()`, `start_with`, `stop`, tests), `vanta-memory/src/ingest/observability.rs` (latch y `state()`) |
| Referencias entrantes | `memory_scheduler::{start,stop}` ← `vantadb-mcp/src/server.rs`; `memory_queue` ← `threads.rs`/`memory_scheduler.rs`. **Ningún cambio de código de producción** |
| Referencias salientes | `vanta_memory::ingest::observability` — **prohibido por scope** (`vanta-memory/**`), así que el aislamiento se hace del lado de `vantadb-mcp` |
| Veredicto | 2 archivos de test + 1 dev-dependency. Cero cambio de comportamiento |

## Medición (antes)

```
cargo test -p vantadb-mcp            →  62 passed, 2 failed
  threads::memory_feed_tests::thread_send_captures_l0_enqueues_one_l1_task_and_recall_returns_the_turn
  memory_scheduler::tests::backfill_revives_a_turn_captured_before_a_kill_and_never_re_enqueues_consolidated_ones
cada uno aislado                     →  pasa
cargo nextest (proceso por test)     →  206/206
```

## Causa (medida en el código, no inferida)

Tres piezas de estado **de proceso**, todas fuera del alcance de un test:

| Estado | Dónde | Qué rompe |
|---|---|---|
| Latch `warned` + contador `degraded_warnings` | `vanta-memory/src/ingest/observability.rs:393-406` (`latch_backlog`) | El test asertaba `degraded_warnings() == 1` **absoluto**. Otro test que encole con runner `none` ya emitió el aviso (contador a 1) y el latch queda abierto/cerrado según su episodio → el valor absoluto deja de ser 1 |
| Queue de captura | `threads.rs:255` (`static QUEUE: OnceLock`) | `assert_eq!(len(), 1)` asume una queue vacía; y un scheduler vivo de otro test la drena mientras el test cuenta |
| Singleton del scheduler | `memory_scheduler.rs:49` (`static SLOT`) + `:62` (`STOPPING`) | `start_with` devuelve `false` si otro test tiene el slot → *"the writer's first start must spawn the loop"* falla |
| `ingest.backfill` | `observability.rs` (`note_backfill`) | `assert!(status().backfill.is_none(), "no sweep has run in this process yet")` es una afirmación sobre la **historia del proceso**, no sobre este test |

## Fix

1. **`#[serial]` sólo en los tres tests que tocan ese estado**, con la razón escrita en cada uno:
   `memory_scheduler::tests::scheduler_tick_consolidates_…`, `memory_scheduler::tests::backfill_revives_…`,
   `threads::memory_feed_tests::thread_send_captures_l0_…`. Son exactamente los que comparten
   queue, latch y singleton. `ingest_config_resolves_from_the_declared_storage_root_with_inmemory`
   no los toca y **no** se serializa (serializar de más esconde el próximo defecto).
2. **Las aserciones de historia-del-proceso pasan a delta** — esto es lo que hace el test
   correcto también en un proceso compartido, no sólo cuando corre solo:
   - `degraded_warnings() == 1` → `warnings_before + 1` (capturado antes del primer `thread_send`)
   - `queue.len() == 1|2` → `queued_before + 1|2`
   - `caps.ingest.queue.depth == 1` → `queued_before + 1`
   - `stats.worker.processed == 2` → `queued_before + 2`
   - `status().backfill.is_none()` → **eliminada**: no es verificable en un proceso compartido.
     La propiedad local que importaba (`capture alone is not memory`) se sigue asertando justo
     debajo, y la fase 2 sigue esperando un sweep con `requeued == 1`, que ningún otro test produce.
3. **Dev-dependency `serial_test = "4.0"`** en `vantadb-mcp`. Misma versión que el pin del paquete
   raíz (`Cargo.toml:254`), ya en `Cargo.lock` — sin movimiento de lock.

## Verificación

- `cargo test -p vantadb-mcp --lib` (un proceso para el binario lib, paralelo) → **64/64**.
- `cargo test -p vantadb-mcp --lib -- --test-threads=1` (un proceso, orden determinista) → **64/64**.
- `cargo test -p vantadb-mcp` (crate completo: lib + todas las integraciones, incluido el binario
  de 126 tests) → **todo verde**.
- Los dos módulos contaminados, juntos en un mismo proceso, verde.

**Límite declarado:** libtest estable **no** tiene orden inverso. Medido:
`cargo test -p vantadb-mcp --lib -- --shuffle` →
`error: The "shuffle" flag is only accepted on the nightly compiler with -Z unstable-options`.
El orden de registro es el único que ofrece `--test-threads=1`, así que el "orden inverso" se
cubre con (a) ejecución paralela del binario completo y (b) ejecución de la superficie de
contaminación (los dos módulos) en un mismo proceso. Con `#[serial]` el orden deja de ser una
variable: es la propiedad que el atributo compra.

## Elección de dependencia (declarada)

`serial_test = "4.0"` va en `vantadb-mcp` `[dev-dependencies]` como **pin literal**, **no** como
`{ workspace = true }`: el paquete raíz declara la misma versión igual (`Cargo.toml:254`, dentro de
su `[dev-dependencies]`, no de `[workspace.dependencies]`). Efecto en `Cargo.lock`: **una** línea
(`serial_test` añadido a la lista de dependencias de `vantadb-mcp`). Ningún cambio de workspace.
Un intento intermedio usó `{ workspace = true }` y rompió el árbol de los demás carriles mientras
duró (`error inheriting serial_test`); corregido antes de compilar nada propio.

## Nota de carril

`mcp_tests` vuelve a estar en el filtro de `nextest` (126 tests, ~185 s), así que estos dos tests
corren en cada push. El fix está verificado en un solo proceso, que es el modo que el fallo
necesitaba.

## Estado

✅ COMPLETED (2026-11-30). Commit local, sin push (Regla 7).
