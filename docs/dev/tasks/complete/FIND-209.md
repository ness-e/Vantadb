---
title: "FIND-209 — el Monitor del TUI imprimía ceros que parecían mediciones"
kind: task
status: completed
description: "La premisa de la fila (`refresh()` sin fuente viva) ya estaba reparada en HEAD por FIND-806 (`ff26b70aa`). Lo que seguía vivo: las dos filas de duración imprimían `0` cuando el motor nunca midió una consulta — y `text_lexical_query_ms`/`hybrid_query_ms` se escriben con `fetch_max`, así que `0` es el centinela y también lo que deja una consulta sub-milisegundo. El panel ahora dice `no data`."
tags: [vantadb, tui, observabilidad]
---

# FIND-209 — TUI Monitor sin datos reales

## Metadata

- **Fuente:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (core · Media · 1-2d) — fila `FIND-209`,
  primera acción: *re-verificar premisa en `HEAD`*.
- **Origen:** `FIND-806` (mismo panel), `FIND-607` (triaje 2026-11-27).
- **Prioridad:** Media · **Tipo:** UI que presenta un cero como si fuera una lectura.
- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb --features tui -E 'test(monitor)'`
  → antes: **2 passed / 0 failed** (los dos tests de FIND-806, con el defecto residual sin cubrir);
  al cerrar: **5 passed / 0 failed**. Re-medido sobre el árbol final: mismo resultado (5/5).
- **Archivos tocados:** `src/tui/monitor.rs` (3 tests nuevos + el render de las dos duraciones) ·
  `docs/dev/tasks/FIND-209.md`.
- **Feature:** el módulo está tras `#[cfg(feature = "tui")]` (`src/lib.rs:166`) y `tui` **no** está
  en `default` (`Cargo.toml:156`, `:198`). Verificar sin `--features tui` corre **0 tests** de este
  módulo y da un verde vacío. `tui` solo arrastra `ratatui`+`crossterm` (Rust puro): no toca
  `rocksdb`/`cl.exe`, que es lo que la regla de features de la wave evita.

## Premisa re-verificada en `HEAD` (gate H-02)

La fila afirma tres cosas; se midieron por separado:

| Afirmación de la fila | Estado en `HEAD` | Evidencia |
|---|---|---|
| `refresh()` no lee ninguna fuente viva | **REFUTADA** | `src/tui/monitor.rs:34-36` → `self.apply_snapshot(&operational_metrics_snapshot())`; `apply_snapshot` (`:40-42`) asigna el snapshot; el loop lo llama cada tick (`src/tui/mod.rs:122`). Reparado en `ff26b70aa` (FIND-806), ancestro de `HEAD` (`git merge-base --is-ancestor ff26b70aa HEAD` → exit 0) |
| Los números pintados no vienen de una fuente trazable | **REFUTADA** | cada `line(...)` del panel es un campo de `OperationalMetricsSnapshot` bajo su nombre exacto (`src/metrics/core/snapshot.rs:44`) |
| Un campo sin fuente se muestra como un cero que parece medición | **VIVA** | las dos filas de duración imprimían `0` cuando nunca se midió una consulta; `text_lexical_query_ms`/`hybrid_query_ms` se escriben con `fetch_max` (`src/metrics/core/mod.rs:216`, `:256`), así que su `0` es el centinela, no "0 ms" |

Conclusión: no se re-implementa FIND-806 (duplicaría trabajo). Se cierra el residuo vivo.

## Impacto mapeado (Regla 0)

| Paso | Resultado |
|---|---|
| Archivos leídos completos | `src/tui/monitor.rs` (237), `src/tui/mod.rs:60-139`, `src/metrics/core/snapshot.rs` (181), `src/metrics/core/mod.rs:200-274` |
| Referencias entrantes | `src/tui/mod.rs:78` (`MonitorData::new`), `:88` (`render`), `:122` (`refresh`) — el único llamador del módulo. `mod monitor;` es privado y no hay `pub use`: `MonitorData` no es alcanzable desde fuera |
| Referencias salientes | `crate::metrics::{operational_metrics_snapshot, OperationalMetricsSnapshot}` (`monitor.rs:16`) — solo lectura de atómicos `Relaxed`; ninguna escritura |
| Consumidores que dependen del cero | **ninguno**: `render` es el único consumidor de `metrics` fuera de `postings_cache_hit_rate()`, y no hay asserts sobre el contenido del panel fuera de este archivo |
| Veredicto | Módulo privado, 1 archivo, sin contrato público afectado (`tests/api/public-api.txt` intacto), sin estado compartido mutable. Sin Gate D (no agrega símbolos públicos) |

## Defecto residual

`record_text_lexical_query` (`src/metrics/core/mod.rs:215`) y `record_hybrid_query` (`:255`) guardan
la duración con `fetch_max`: el valor es un **máximo observado**, y `0` es lo que vale mientras
ninguna consulta haya sido cronometrada. El panel lo pintaba como `text_lexical_query_ms 0` — un cero
en la columna de valores, indistinguible de "la última consulta tardó 0 ms".

El mismo archivo ya tenía la respuesta correcta para el caso análogo: `postings_cache_hit_rate()`
devuelve `None` con cero sondas y el panel imprime `n/a (not probed)` (`monitor.rs:44-49`). Las dos
filas de duración no recibieron el mismo trato. Un **contador** en 0 sí es una lectura real
("todavía no pasó nada") y se deja en 0.

Qué NO distingue el snapshot (y por eso el predicado es `ms > 0`, no un cruce de campos):

- `text_lexical_queries > 0` **no** prueba que algo se haya cronometrado: `src/sdk/search/lexical.rs:133`
  y `:139` llaman `record_text_lexical_query(0, 0)` en las salidas tempranas (`top_k == 0`, cero
  términos), así que el contador sube sin que exista medición (revisión r1, Required #1).
- Una consulta real de menos de 1 ms también deja `0`: es el mismo valor que el centinela.

Con un solo predicado (`ms > 0`) los dos casos caen del lado seguro: el panel no afirma "0 ms".

## TDD

- **RED:** `unmeasured_durations_render_as_no_data` — con `OperationalMetricsSnapshot::default()`
  las filas `text_lexical_query_ms` y `hybrid_query_ms` deben decir `no data`. Antes del cambio
  fallaban imprimiendo `0` (`text_lexical_query_ms     0`).
- **RED (ronda 2):** `counted_but_untimed_queries_stay_no_data` — el estado que el predicado viejo
  dejaba pasar: `text_lexical_queries: 1` con `text_lexical_query_ms: 0`, y
  `hybrid_candidates_fused: 5` con `hybrid_query_ms: 0`.
- **GREEN:** `measured(ms)` — imprime el número solo si es positivo; si no, `no data`. Una regla para
  las dos filas, sin mirar campos cruzados.
- **Anti-sobre-arreglo:** los contadores en 0 siguen siendo `0`
  (`text_lexical_queries` en el test RED), y `measured_durations_render_their_value` prueba la otra
  dirección (12 ms y 40 ms se muestran).
- La tasa de acierto pasa de `n/a (not probed)` a `no data (not probed)`: una sola frase para
  "sin datos" en todo el panel. Sin dependientes del literal viejo (`rg "not probed"` → solo este
  archivo y la propia tarea).

## Verificación

Worktree aislado sobre `78de05008` (idéntico a `HEAD` para `src/tui/**` y `src/metrics/**`:
`git diff --stat 78de05008 HEAD -- src/tui/monitor.rs src/metrics/ src/tui/mod.rs` → vacío). El árbol
compartido no se usó para verificar: `src/index/ivf.rs` está a medio editar por el carril de
`FIND-495` y el crate no compila ahí.

- `cargo nextest run --profile audit -p vantadb --features tui -E 'test(monitor)' --build-jobs 4`
  → 5 passed, 0 failed.
- `cargo nextest run --profile audit -p vantadb --features tui -E 'test(tui)' --build-jobs 4`
  → 13 passed, 0 failed.
- `cargo clippy -p vantadb --features tui --all-targets -- -D warnings` → exit 0.
- `cargo check -p vantadb` (features por defecto) → limpio.
- `cargo fmt --check` → limpio.
- `RUSTDOCFLAGS="-D warnings" cargo doc -p vantadb --features tui --no-deps --lib` → limpio.

## Review

P2-01, `vanta-review` (contexto fresco, autor distinto).

- **Ronda 1:** 🔴 REQUEST CHANGES — (1) el predicado `text_lexical_queries > 0` no prueba medición
  (`lexical.rs:133,139`); (2) faltaba el test del estado ambiguo; (3) COMPLETED con el gate abierto.
- **Revisor:** vanta-review (P2-01 · segunda opinión, contexto fresco, ronda 2).
- **Enfoque:** correcto y mínimo. La premisa de la fila (refresh sin fuente viva) ya estaba cerrada por
  FIND-806 (`ff26b70aa`, ancestro de HEAD) y no se re-implementó; el residuo vivo — un `0` de duración
  que leía como medición — se cierra en el render, no en las métricas (que es otro carril). La regla
  final es una sola: solo un valor `> 0` es una lectura, porque `fetch_max`
  (`src/metrics/core/mod.rs:216`, `:256`) hace indistinguible el centinela de un sub-milisegundo real.
  Se rechazó el predicado por fila de la ronda 1 (`text_lexical_queries > 0`,
  `hybrid_query_ms > 0 || fused > 0`): probaba que se llamó al recorder, no que se cronometró, y
  `src/sdk/search/lexical.rs:133,139` llama con `0` literal.
- **Cómo se probó:** `cargo nextest run --profile audit -p vantadb --features tui -E 'test(monitor)'`
  → 5 passed / 0 failed (RED real verificado: con el predicado de ronda 1, el fixture
  `text_lexical_queries:1, text_lexical_query_ms:0` imprime `0` y el test falla) ·
  `-E 'test(tui)'` → 13 passed · `cargo clippy --features tui --all-targets -- -D warnings` → 0 ·
  `cargo fmt --check` → 0 · `cargo check -p vantadb` → clean · `cargo doc --features tui --no-deps`
  → clean. Verificación independiente: `git hash-object src/tui/monitor.rs` byte-idéntico al diff
  revisado y `git diff HEAD -- src/metrics/ src/tui/mod.rs src/sdk/` vacío (métricas intactas).
- **Veredicto:** ✅ **APPROVE**. Sin Critical ni Required. NIT tomado en el mismo pase: el header del
  módulo ya no usa `"0 hits"` como ejemplo de cero sin lectura (un `0` de hits es una lectura real;
  la tasa sin sondear dice `no data (not probed)`).
- **Deuda rutada fuera de esta tarea (no de este carril):** `record_*_query(0, 0)` inflando
  contadores e histogramas, doc drift "cumulative" vs `fetch_max`, y `Option<u64>` en el snapshot
  público — ver § Deuda.

## Deuda

Filas propuestas para el carril de métricas / `src/sdk/search/` (fuera de la zona de esta tarea,
`src/tui/`):

1. **Consultas no cronometradas contaminan contadores e histogramas.**
   `src/sdk/search/lexical.rs:133,139` y `src/sdk/search/hybrid.rs:29` llaman `record_*_query(0, 0)`
   en salidas tempranas: (a) inflan `text_lexical_queries` con operaciones que no se ejecutaron;
   (b) con `prometheus` activo meten observaciones de `0` ms en `TEXT_LEXICAL_QUERY_LATENCY_MS` /
   `HYBRID_QUERY_LATENCY_MS` (`core/mod.rs:219`, `:258`), arrastrando p50/p95/p99 hacia abajo.
   Medición: `rg -n "record_(text_lexical|hybrid)_query\(0, 0\)" src/` → 3 hits.
2. **`*_ms` documentados como "cumulative", implementados como `fetch_max`.**
   `snapshot.rs:77-78` y `:96-97` vs `core/mod.rs:216`/`:256`. Unificar doc o algoritmo, y decidir si
   el panel debe etiquetar "max observed" en vez del nombre crudo del campo.
3. **`Option<u64>` para las duraciones del snapshot** (la solución de raíz: `None` = nunca medido),
   a evaluar con el coste de romper `tests/api/public-api.txt`.

## Estado

✅ COMPLETED. Sin commit (H-03).
