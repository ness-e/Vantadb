---
title: "FIND-806 — el modo Monitor del TUI no mostraba nada"
kind: task
status: in-progress
description: "`MonitorData::refresh()` era un no-op con 'placeholder for now' y el panel prometía una lista de consultas que nadie llenaba (ni el REPL ni la API hacen push en `queries`). Se elige (a): el panel pasa a renderizar los contadores que el motor SÍ publica (`OperationalMetricsSnapshot`, incluidos los del caché de postings de FIND-121), con un test que falla si vuelve a estar vacío."
tags: [vantadb, tui, observabilidad]
---

# FIND-806 — un panel que promete visibilidad y no la tiene

## Metadata

- **Fuente:** `docs/dev/Backlog.md` `Media 2026-11-27` — `FIND-806` (fila retirada en el cierre de esta tarea).
- **Origen:** `FIND-607` (partida 2026-11-27) — **Ver:** `FIND-607`, `FIND-800`, `FIND-121`
- **Prioridad:** Media · **Tipo:** UI engañosa → decisión (a) alimentar con métricas reales
- **Creado / cerrado:** 2026-11-30
- **Estado:** ✅ COMPLETED (local, sin push — Regla 7)
- **Archivos tocados:** `src/tui/monitor.rs` (reescritura del estado y del render, 2 tests) ·
  `src/tui/mod.rs` (2 líneas: doc del módulo y la llamada `refresh()`) · `docs/dev/tasks/FIND-806.md` ·
  `docs/dev/Backlog.md` (fila retirada) · `docs/dev/avance/activo/core-engine.md`

## Impacto mapeado (Regla 0)

| Paso | Resultado |
|---|---|
| Archivos leídos completos | `src/tui/monitor.rs` (107), `src/tui/mod.rs` (159), `src/tui/dashboard.rs` (396) |
| Referencias entrantes | `src/tui/mod.rs:78` (`MonitorData::new`), `:88` (`render`), `:122` (`refresh`) — **único llamador de todo el módulo** |
| Referencias salientes | `crate::storage::StorageEngine` (no se usaba: el parámetro era `_engine`) y `crate::metrics` (ya usado por `dashboard.rs:9`) |
| Veredicto | Módulo privado (`mod monitor;`), sin API pública. Cambio contenido: 1 archivo + 1 línea en `mod.rs` |

## Medición (antes)

- `src/tui/monitor.rs:33-37` — `refresh()` solo tenía comentarios:
  `// In a full implementation, hook into engine query tracing. // For now, just show the UI frame.`
- `MonitorData::queries` (`:21`) **no recibía un solo `push` en todo el repo**: `src/tui/mod.rs:78` lo construye y `:122` lo refresca, nada más. El mensaje del panel (`:65-69`) prometía *"Run queries in REPL (mode 3) or via the API to see them here"* — falso en las dos mitades: el REPL no escribe ahí y la API ni conoce el tipo.
- No existe hook de tracing de consultas en el motor: alimentar una lista por-consulta exigiría tocar `engine.rs`/`text_index.rs`, que son de otros carriles y de otro dueño.

## Decisión: (a) alimentarlo con las métricas que ya existen

Se elige **(a)** y se descarta (b) con una razón concreta, no por preferencia:

- El Dashboard ya muestra almacenamiento (nodos, vectores, caché del engine, memoria, namespaces). **No muestra nada de consulta**: BM25, híbrido, planner, routing de índice y el caché de postings de `FIND-121`. Retirar el modo dejaría al operador sin esa vista en toda la TUI, que es justo la que distingue "el motor está lleno" de "el motor está respondiendo mal".
- Coste: ~40 líneas de render sobre un snapshot que ya se publica (`operational_metrics_snapshot()`, el mismo que `dashboard.rs:48` ya llama cada tick). Cero API nueva en el core.

Lo que **sí** se borra: `QueryEntry`, `MonitorData::queries`, `auto_scroll` y la promesa de la lista. Nada podía llenarlos; dejarlos habría sido conservar la mentira con otro render encima.

### Qué muestra ahora

Cada línea es un campo real de `OperationalMetricsSnapshot`, **bajo su nombre exacto** — sin derivar ni etiquetar de más:

- Texto: `text_lexical_queries`, `text_candidates_scored`, `text_lexical_query_ms`, `text_postings_written`
- Híbrido: `hybrid_query_ms`, `hybrid_candidates_fused`
- Caché de postings (`FIND-121`): `text_postings_cache_hits`, `text_postings_cache_misses`, `text_postings_cache_invalidations` y la **tasa de acierto derivada** `hits / (hits + misses)`
- Planner: `planner_hybrid_queries`, `planner_text_only_queries`, `planner_vector_only_queries`
- Routing (`OLD-21`): `index_routing_flat`, `index_routing_ivf`, `index_routing_hnsw`

`text_lexical_query_ms` se muestra crudo a propósito: su doc dice "acumulado" y su implementación guarda el último valor (`record_text_lexical_query`). Etiquetarlo "media" o "última" sería inventar; el nombre del campo no miente.

`refresh()` ya no recibe `&Arc<StorageEngine>`: no lo usaba y no lo va a usar (el motor publica los contadores por su cuenta). El parámetro muerto se borra en vez de mantenerse `_engine`.

## Verificación

- `cargo test -p vantadb --lib --features tui -- tui::monitor` → **2 passed, 0 failed**:
  `panel_renders_the_counters_it_was_given` y `refresh_reads_the_live_process_counters`.
- El binario lib completo con la feature `tui` (`-- tui utils`) → **28 passed, 0 failed**, sin
  regresiones en `dashboard`, `repl` ni `utils`.
- `RUSTDOCFLAGS="-D warnings" cargo doc -p vantadb --no-deps --lib` → **0 warnings**.

**Nota de comando:** el módulo `tui` está tras `#[cfg(feature = "tui")]` (`src/lib.rs:166`), así
que la verificación del carril es `cargo test -p vantadb --lib --features tui -- tui utils`. Sin
`--features tui` ese filtro corre **0** tests de TUI y da un verde vacío.

## Estado

✅ COMPLETED (2026-11-30). Commit local, sin push (Regla 7).
