---
title: "FIND-561 — Materialización sin cap: un `SELECT *` sobre 100k nodos pide ~0,9 GB"
kind: task
status: completed
description: "El scan materializaba todas las filas y el executor acumulaba el resultado sin techo. Ahora decodifica en ventanas de 1024 nodos medidas en bytes reales (strings incluidos) y todo buffer residente (resultado, ORDER BY, JOIN, RRF, GROUP BY, DISTINCT) declara su cap y falla con `ResourceLimit`."
---

# FIND-561 — Materialización sin cap: un `SELECT *` sobre 100k nodos pide ~0,9 GB

- **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (core · Media · 1-2sem)
- **SDP:** test-driven-development, incremental-implementation, performance-optimization

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb f561 --build-jobs 4` → **7 tests, 7 passed**
  — antes: **1224** ids en un solo `get_many` (`got 1224 ids in one get_many`); después: **≤1024**
  ids por `get_many`, 1224 filas devueltas. Techo declarado: `MATERIALIZATION_CAP_BYTES = 512 MiB`
  aplicado a la ventana del scan, al resultado, a Sort, Join, RRF, candidatos vectoriales y a las
  claves de GROUP BY/DISTINCT; violarlo devuelve `ResourceLimit`, no OOM. `resident_bytes` cuenta
  payloads string: un `payload` de 1 MiB medido como ≥1 MiB (antes `UnifiedNode::size()` lo contaba 64 B).
- **Contrato:** `cargo nextest run --profile audit -p vantadb --build-jobs 4` → **3146 passed, 4 skipped**
  + `cargo clippy -p vantadb --all-targets -- -D warnings` ✅ + `cargo fmt --all -- --check` ✅.

## Premisa (verificada en HEAD)

- `src/physical_plan/scan.rs:66-77` (HEAD) — `open()` escaneaba **toda** la partición Default,
  armaba el `Vec<u128>` de ids y hacía **un** `get_many` con todas: `prefetched: Vec<UnifiedNode>`.
  A ~6.560 B/nodo medidos (FIND-562) ⇒ 100k ≈ 656 MB (la fila decía ~0,9 GB a 9 KB/nodo: mismo orden).
- `src/executor.rs:865-895` — `execute_plan` acumulaba `results: Vec<UnifiedNode>` sin techo.
- `src/physical_plan/sort.rs:44-46` — drenaba el child entero; `join.rs:66-69` buffer del lado derecho;
  `aggregate.rs:154` `HashMap` de grupos sin tope; `dedup.rs:31` `HashSet` sin tope;
  `planner.rs:213-232` (`PhysicalRrfFusion`) materializa el brazo lexical, que es un `PhysicalScan` completo.
- **Refutación parcial:** `RrfFusion` *sí* está acotado en el brazo vectorial (`candidate_k ≤ 4096`),
  pero **no** en el lexical — por eso lleva cap propio.

## Impacto mapeado (Regla 0)

- **Archivos leídos:** `src/physical_plan/{scan,sort,join,dedup,aggregate,vector}.rs`,
  `src/executor.rs:810-915`, `src/planner.rs:176-267,470-560`, `src/query.rs:663-670`,
  `src/node/{unified,field,edge}.rs`, `.opencode/rules/memory-budget.md`.
- **Referencias hacia dentro:** `PhysicalScan::new` (4 call sites), `PhysicalOperator::open/next`
  (executor y composición en `planner.rs`), `execute_plan` (público, devuelve `Vec`).
- **Referencias hacia fuera:** `storage.get_many`, `backend.scan`, `UnifiedNode::size`,
  `resident_bytes`, `deserialize_node_payload::<NodeMetadata>`.
- **Veredicto:** **medio**. Sin cambio de firmas públicas; el comportamiento cambia solo cuando se
  cruza un techo declarado: antes OOM/swap, ahora `Error::ResourceLimit` accionable.

## Steps

- [x] Premisa re-medida en HEAD
- [x] RED `f561_scan_materializes_nodes_in_bounded_batches` (1224 ids en un `get_many`)
- [x] GREEN scan: ventana de `SCAN_BATCH_NODES` + pre-filtro por metadata antes de `get_many`
- [x] GREEN executor: `ResultBudget` mide bytes reales; cap inyectable (`execute_plan_with_cap`)
- [x] GREEN operadores blocking: Sort/Join/RRF con `MATERIALIZATION_CAP_BYTES`; GROUP BY/DISTINCT con caps de claves
- [x] P2-01 Required: `resident_bytes` cuenta el heap de strings (cap evadible → cerrado)
- [x] P2-01 R2: ventana del scan y claves de DISTINCT/GROUP BY también medidas en bytes
- [x] P2-01 R3: `nodes_resident_bytes` único + tests de variantes; `key.clone()` eliminado; mensaje "1 byte"
- [x] P2-01: constante única (`MATERIALIZATION_CAP_BYTES`), `saturating_add`, test de wiring real
- [x] Verify: suite completa (3146) + clippy + fmt
- [x] Review P2-01 (`vanta-review`)

## Review (P2-01)

- **Reviewer:** `vanta-review` (sesión `ses_db69736a0ffeOJpO7XXrFwSBgN`), contexto distinto del autor.
- **Ronda 1:** 🔴 **CHANGES-REQUIRED** — 1 Required: los caps se medían con `UnifiedNode::size()`,
  que cobra 64 B por campo relacional e ignora el heap de los strings; un `payload` de 10 MB contaba
  64 B ⇒ el techo de 512 MiB era **evadible** con 200 filas de 10 MB (~2 GB reales).
- **Fix aplicado:** `physical_plan::resident_bytes` (struct + vector + edges + `String::capacity()` +
  listas) usado por `ResultBudget`, Sort, Join y RRF; test `f561_resident_bytes_counts_string_payloads`
  (1 MiB de payload ⇒ ≥1 MiB contado, y estrictamente mayor que `UnifiedNode::size()`).
- **Ronda 2:** 🔴 **CHANGES-REQUIRED** (1 Required residual) — la ventana del scan se medía
  **solo por conteo** (1024 filas; con payloads de 1 MB son ~1 GB antes de que el resultado vea una
  fila) y los caps de `DISTINCT`/`GROUP BY` también (una clave `String` de 10 MB contaba 1).
- **Fix aplicado (R2):** `fill_batch` suma `resident_bytes` de la ventana y falla con
  `ensure_materialization_cap("scan window", bytes)`; `field_value_heap` ahora es `pub(crate)` y
  `Dedup`/`Aggregate` acumulan bytes de claves (Aggregate cobra las dos copias: mapa + `order`).
  Mensaje del budget sin "0 MiB" para caps < 1 MiB (nit). `f561` sigue en 5/5.
- **Optionals aplicados:** constante única; `saturating_add` en Sort/Join; test de **wiring**
  (`f561_execute_plan_rejects_a_result_above_the_injected_cap`: `execute_plan_with_cap(plan, 1)`
  sobre una fila real devuelve `ResourceLimit`, así borrar el `result_budget.add` rompe un test);
  `ponytail:` en `scan.rs` por el `backend.scan` que aún materializa metadata (blocker:
  `scan_prefix_iter` no es `Send + Sync`).
- **Optionals declarados como follow-up:** el cap de RRF rechaza un híbrido con >55k matches léxicos
  (el error es accionable; la solución de fondo es top-k acotado en el brazo lexical, no este cap);
  `PhysicalVectorSearch::prefetched` acotado por `candidate_k ≤ 4096` (justificado, no tocado).
- **Ronda 3:** ✅ **APPROVE**, 0 Required — cerró el Required de R2 y verificó las cuatro guardas de
  bytes (ventana del scan, DISTINCT, GROUP BY, candidatos vectoriales). Nits aplicados: (1) el
  `key.clone()` por fila de Dedup eliminado (se cobra el heap antes del insert); (2) medición de
  ventana centralizada en `nodes_resident_bytes` (scan + vector) con tests de suma/vacío y de los
  11 `FieldValue`; (3) mensaje del budget con singular ("1 byte"); (4) bullet stale del prefetch
  vectorial corregido más abajo. Follow-up declarado: seam de cap para ejercer el *error* de cada
  guarda (hoy se ejercen el helper y el wiring del executor).

## Decisiones y caps (valor + razón)

| Cap | Valor | Razón |
|-----|-------|-------|
| `SCAN_BATCH_NODES` + ventana en bytes (`scan.rs:20,70-95`) | 1024 filas · 512 MiB | la ventana se mide con `resident_bytes` **después** de decodificar (get_many decodifica atómicamente): una ventana que cruza el techo se rechaza en vez de acumularse. Con filas de ~9 KB son ~9 MB; con payloads de 1 MB el cap de bytes es el que manda. |
| `MATERIALIZATION_CAP_BYTES` (`physical_plan/mod.rs:52`) | 512 MiB | ~55k nodos de 9 KB; mitad del presupuesto de query (2 GiB), el resto queda para la ventana del scan, el decode y el HNSW. Autoridad única (el executor usa la misma). |
| `MAX_DEDUP_KEYS` / `MAX_AGGREGATE_GROUPS` (`dedup.rs:20`, `aggregate.rs:20`) | 1 000 000 | guarda barata por conteo **además** del cap de bytes de claves (`field_value_heap`); una clave `String` grande se detiene por bytes, no por conteo. |
| Candidatos vectoriales (`vector.rs:236-246`) | `candidate_k` (16..4096) + 512 MiB | las filas las acota el plan; la ventana decodificada se mide en bytes con `nodes_resident_bytes`. |
| Resultado del executor (`executor.rs:52`) | 512 MiB | medido con `resident_bytes` por fila; el pico de un `ORDER BY` es hasta ~2× el cap (buffer del Sort + `results` del executor, que recibe clones) — dentro de los 2 GiB. |

## Fuera de alcance declarado

- El backend `Scannable::scan` devuelve `Vec<(key, metadata)>` materializado: la partición Default
  sigue materializándose **una vez** en `open()` (~1-3 KB/fila de metadata, 656 MB a 1M filas).
  Eliminarlo exige un `scan_prefix_iter` con `Send + Sync` (hoy no lo garantiza) o una API de rangos
  en `StorageBackend` — cambio de trait fuera de esta zona. La parte de **nodos** ya no crece.
  Marcado con `ponytail:` en `scan.rs:159-166`.
- `physical_plan/vector.rs:236-246` (`PhysicalVectorSearch::open`) prefetchea sus resultados: las
  **filas** las acota `candidate_k` (clamp 16..4096) y la ventana decodificada se cobra en **bytes**
  con `nodes_resident_bytes` (mismo cap de 512 MiB), así que tampoco crece con el dataset.

## Invariantes

- Un `SELECT` sigue devolviendo las mismas filas mientras no cruce un cap.
- Los caps de nodos y de claves se evalúan sobre bytes **medidos** (`resident_bytes`,
  `field_value_heap`), no sobre el estimado del CBO; los caps por conteo son guardas baratas.
- `X#<id>` no pasa por la ventana: materializa 1 fila.
