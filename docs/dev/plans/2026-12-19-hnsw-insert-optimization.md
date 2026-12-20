---
title: "Plan de ejecución: optimización de HNSW insert (3 fases con gates de precisión y velocidad)"
kind: plan
status: active
description: "Tres fases secuenciales para bajar el hold de insert_lock en HNSW: wins baratos, acceso por slot sin lock por arista y layout SoA en memoria. Cada fase exige mejora medida en find1039_hold y recall sin bajar."
---

# Plan de Ejecución: optimización de HNSW insert (3 fases)

> **Campaign ID:** 887fa903-c40b-4845-9593-146b83b13b85
> **Inicio:** 2026-12-19
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-19) — filas `FIND-1110`, `FIND-1111`, `FIND-1112` de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` · **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → base doubt-driven-development, campaign-executor, progreso; skills de la sesión: spec-driven-development, writing-plans
> **Paso 0:** la evidencia es la medición ya hecha por FIND-1105 (task file `docs/dev/tasks/complete/FIND-1105.md`, 2026-12-19): atribución por temporizadores (search_layer 73 % · shrink 25 % · try_add 2 %), `b1_full` 1.92 ms/op vs `b1_no_hnsw` 0.053 (98,3 %), y el recall snapshot como contrato. No se re-deriva: se cita.

> **Regla del lote (H-05):** el lote lo listó el usuario: cada fila es ✅ DO y ninguna requiere publicar, cuentas ni servicios externos. Ningún DEFER/SKIP sin `Pregunta:` + `Respuesta:` literales del owner.

## Norma transversal

Clean Code/Architecture (Apéndice V mínimo) obligatorio en las 3 fases + `/cleanCA` del scope al cerrar. `src/index/**` es hot path de concurrencia: leer `.opencode/rules/indexes.md` + `concurrency-async.md`.

## Gates del objetivo (los mismos en las 3 fases)

| Gate | Comando | Condición binaria |
|---|---|---|
| **Velocidad** | `cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- find1039_hold` (≥5 corridas intercaladas) | mediana de `b1_full` mejora > ruido de la caja (banda declarada ±10 %) vs el baseline de la fase |
| **Precisión** | `cargo nextest run --profile audit -p vantadb --test snapshot_certification --ignore-default-filter -E 'test(hnsw_recall_snapshot)'` | recall ≥ 0.9950 (el valor de HEAD; E2 lo bajó a 0.9450 y se revirtió) |
| **Correctitud** | `cargo nextest run --profile audit -p vantadb --lib -E 'test(hnsw) or test(index)'` + `--test storage --ignore-default-filter` + `snapshot_quiesce` 8/8 | verde |

**Regla de revert:** una fase que no supere el gate de velocidad se revierte entera (Regla 9: sin medición no hay optimización); una que baje el recall se revierte siempre.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 3 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 0 incógnitas abiertas (la atribución está medida) · ⬇️ downhill = 3 tareas

**Waves:** 0 = prefetch/pools/clones (mismo código, sin rediseño) · 1 = vista por slot bajo insert_lock · 2 = SoA en memoria. Secuenciales: las 3 tocan `core.rs`/`layer.rs`.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-1110 | 0 | `src/index/graph/core.rs` · `src/index/search/layer.rs` · `src/storage/engine/insert.rs` | — | `find1039_hold` mejora fuera del ruido con recall ≥ 0.9950 (prefetch cableado, pools, sin clones) | `docs/dev/tasks/FIND-1110.md` | 1d | 🟢 4-8h | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-1111 | 1 | `src/index/graph/core.rs` · `src/index/search/layer.rs` | FIND-1110 en wave 0 (mismos ficheros) | el acceso por slot bajo `insert_lock` elimina locks/hash por arista: `find1039_hold` mejora > ruido y recall ≥ 0.9950 · **Cierre 2026-12-19:** el mecanismo literal quedó **refutado por soundness** (nodes es `pub`; readers concurrentes + `&mut` posterior = UB; `shards()` requiere `raw-api` no habilitada). Gate cumplido con la especialización const-generic del insert (`search_layer_impl<INSERT>`): A/B mediana **1.336 s → 360 ms (3.72×, ~299 → ~1112 ops/s)**, recall **0.9950** idéntico | `docs/dev/tasks/FIND-1111.md` | 3d | 🟠 1-3d | 🟡 Media | 🟧 | ✅ COMPLETED |
| FIND-1112 | 2 | `src/index/graph/core.rs` · `src/index/graph/types.rs` | FIND-1111 en wave 1 (mismos ficheros) | vecinos `[u32; M]` fijos + vectores contiguos EN MEMORIA (formato v9 intacto): `find1039_hold` y `hnsw_pure` mejoran con recall ≥ 0.9950 · **Cierre 2026-12-19:** el SoA persistente quedó **bloqueado por la superficie pública** (`CPIndex` se construye con struct literal en `serialize/bytes.rs`; `HnswNode`/`NeighborVec` son API pública usada fuera de zona; rebuild paralelo sobre el mismo índice). Se implementó y midió la variante local por insert (`InsertNodeCache`): `find1039_hold` **+11-15 %** (A/B intercalado, mediana 1.11-1.13×) pero `hnsw_pure/insert_10k` **−15 %** (3.61/3.66 s → 4.07/4.27 s) ⇒ **revert por Regla 9**; recall 0.9950 intacto. | `docs/dev/tasks/FIND-1112.md` | 3d | 🟠 3-5d | 🟢 Baja | 🟧 | ✅ COMPLETED (medido y revertido) |

### Task 1: FIND-1110 - prefetch cableado + pools + clones

- **Verificación real:** ✅ CÓDIGO-REAL (medido por FIND-1105): `layer.rs:173` implementa prefetch y `insert` pasa `vector_store=None` → nunca corre; `visited` HashSet `ef*3` y heaps se allocan por insert (`core.rs:536-540`) con pool `take_nl` ya existente (`layer.rs:6`); `inline_cache.clone()` en `core.rs:597`.
- **Medición:** `cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- find1039_hold` → `b1_full` ~1.92 ms/op (98,3 % HNSW) de baseline
- **Gate Justificación:** son los 3 wins que no tocan el algoritmo ni el layout: menor riesgo, gate binario claro.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora (prerequisito de las otras 2).
- **Top 3 riesgos:** 1. el ruido de la caja (±10-25 %) oculta la mejora; 2. prefetch con pointers inválidos = UB; 3. el pool cambia la vida de los buffers entre capas.
- **Pre-mortem:** se mide una mejora que es ruido y se mergea; el prefetch se pasa sin validar bounds y Miri no puede correr fjall/HNSW.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (gates de arriba) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | mejora = ruido | ≥5 corridas intercaladas y banda declarada antes | verify |
  | 🟢×🔴 | UB en prefetch | solo punteros del vector_store vivo, con test de recall | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Si el prefetch no mejora fuera del ruido, se deja cableado igual (es correcto) pero no se cuenta como win.

### Task 2: FIND-1111 - acceso por slot sin lock por arista

- **Verificación real:** ✅ CÓDIGO-REAL (medido): `search_layer` 73 % del hold y lookups de `shrink_neighbors` 13 %, todo sobre `DashMap<u128, HnswNode>` (1 lock de shard + SipHash por arista; ~25k aristas/insert) — `insert_hnsw` retiene el `insert_lock` global durante todo el add, así que no hay otro escritor concurrente.
- **Medición:** atribución de FIND-1105 (timers): search_layer 73 % · shrink 25 % · try_add 2 %
- **Gate Justificación:** atacar la parte dominante (73 %) sin cambiar el algoritmo de selección de vecinos.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. introducir un data race al leer el slab sin locks (el `insert_lock` cubre escritura, no lectores); 2. cambiar el orden de iteración y romper determinismo (semilla 42, grafos golden); 3. el `id→slot` con tombstones crece.
- **Pre-mortem:** se reemplaza el DashMap y los readers concurrentes ven un slot a medio escribir.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | race en readers | los readers mantienen su camino con lock; el slot view es solo para el insert bajo insert_lock | verify |
  | 🟢×🟡 | determinismo roto | misma iteración por id ordenado; golden tests | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | 1 | Micro-atribución de primitivas (temporal, fuera del diff) | `DashMap::get` 35 ns vs distancia 16 ns: el get es ~40 % por arista; sin `raw-api` solo el lock (14 ns) es recuperable, y el doble hash lo anula | criterion |
  | 2 | Análisis de soundness de la vista por slot | NO implementable sound en zona: `nodes` es API pública, readers concurrentes + `&mut` posterior = UB, slab de copias O(dim) prohibitivo, espejo persistente desincroniza por `port_impl`/deserialización | lectura + reglas |
  | 3 | `search_layer_impl<const INSERT>` (una implementación; insert monomorfiza vstore/máscara/acorn como constantes) | A/B `b1_full` 1.336 s → 360 ms (**3.72×**, ~299→~1112 ops/s); recall 0.9950 idéntico; controles `b1_no_hnsw` iguales; bisectriz `variant_x` (INSERT=false) = HEAD | criterion + nextest |

  **Notas:** ✅ Wave 1 cerrada con gate de velocidad superado por la especialización const-generic del insert (la vista por slot sin locks quedó refutada por soundness y se documentó en `docs/dev/tasks/FIND-1111.md`). Recall 0.9950 y determinismo 1.0000×3 intactos.

### Task 3: FIND-1112 - layout SoA en memoria

- **Verificación real:** ✅ CÓDIGO-REAL (medido): los accesos por vecino son miles por insert sobre nodos dispersos (`layer.rs:143,230`); M=32/max0=64 (`graph/types.rs:172-173`), ef_construction=100 (`:174`) → listas fijas permiten `[u32; M]` y vectores contiguos.
- **Medición:** `find1039_hold` → 98,3 % del hold en HNSW; `hnsw_pure` como segundo bench
- **Gate Justificación:** es la parte de cache locality que el rediseño necesita; en memoria no toca el formato en disco.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. migración a medias de `HnswNode` (SmallVec → array) rompe serde del índice; 2. memoria: el slab contiguo duplica en el swap; 3. cambios de layout que alteran el grafo golden.
- **Pre-mortem:** se cambia el layout serializado por error y se rompe compat v8/v9.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | formato en disco tocado | solo estructura en memoria; test de reopen con fixture v8/v9 | verify |
  | 🟢×🟡 | memoria duplicada | migración por fases y drop temprano | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Si la fase 2 ya rinde, esta puede DEFER con la medición (no forzar).

## Pasos por fase (guía para el task file)

1. **Baseline**: correr los 3 gates sobre HEAD y guardar el JSON del bench + el recall exacto.
2. **RED/Prove-It**: para cada cambio, una aserción que falle antes (p.ej. `prefetch_calls > 0` con un contador de test; `pool_reuse` con un pool instrumentado; `visited` sin alloc nueva en el segundo insert).
3. **Implementar** un cambio por step (~100 líneas), con `cargo check -p vantadb` entre steps.
4. **Medir**: ≥5 corridas intercaladas del bench, mediana, y el recall snapshot; comparar contra el baseline con la banda declarada.
5. **Decidir**: si supera ambos gates, commit; si no, revert de la fase y registro del número.
6. **Cierre**: task file con PREMISA/MEDICION, review P2-01, `/cleanCA` del scope, commit local.

## Notas del run

- Las 3 filas se crearon en el Backlog el 2026-12-19 (FIND-1110/1111/1112), derivadas de FIND-1105.
- Evidencia base: `docs/dev/tasks/complete/FIND-1105.md` (techo declarado, 2 optimizaciones revertidas con número y con recall).

~~~text
=== RECITATION FIND-1110 ===
Campaign ID: 887fa903-c40b-4845-9593-146b83b13b85
Objetivo activo: FIND-1110: wins baratos de HNSW insert (prefetch/pools/clones)
Estado: completed
Última acción: Medido y revertido: +1.0% (< banda ±10%), recall 0.9950 intacto. Commit cb9ddf15e (solo docs). Prefetch bloqueado por API publica + PrefetchMode disabled.
Resultado: OK (techo documentado)
Próxima acción: Wave 1: FIND-1111 (acceso por slot bajo insert_lock)
Contrato: verificacion: A/B 5 pares intercalados 301 -> 304 ops/s; recall snapshot 0.9950; across-scales 1.0000 x3
evidencia: prefetch no medible (IndexPort publico sin vector store; PrefetchMode::Disabled default config.rs:1134)
artefactos: docs/dev/tasks/FIND-1110.md, BENCHMARKS.md (commit cb9ddf15e)
invariantes: src/ identico a HEAD (revert incondicional); sin cambio de algoritmo
deuda: prefetch requiere cambio de API publica fuera de zona; techo <2% declarado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1111 ===
Campaign ID: 887fa903-c40b-4845-9593-146b83b13b85
Objetivo activo: FIND-1111: acceso por slot / monomorfizacion del search de insert
Estado: completed
Última acción: Gate superado 3.72x (297 -> 1112 ops/s), recall 0.9950 identico, determinismo 1.0000x3. Commit e4f32b98c + a8f70c440. Mecanismo literal refutado por soundness; ganancia = monomorfizacion de search_layer_impl<const INSERT>.
Resultado: OK
Próxima acción: Decidir FIND-1112 (SoA) con el owner: fase 2 ya rindio
Contrato: verificacion: A/B 5 pares intercalados 1.336 s -> 360 ms; recall snapshot 0.9950; suites 454+3+8
evidencia: bisectriz atribuye la ganancia a la monomorfizacion, no al refactor
artefactos: src/index/graph/core.rs, src/index/search/layer.rs, docs/dev/tasks/FIND-1111.md
invariantes: semantica de readers sin cambios; determinismo 1.0000 x3
deuda: vista por slot literal bloqueada (nodes pub, readers, raw-api) documentada
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1112 ===
Campaign ID: 887fa903-c40b-4845-9593-146b83b13b85
Objetivo activo: FIND-1112: layout SoA en memoria del insert HNSW (wave 2)
Estado: completed (medido y revertido; commit de cierre solo docs)
Última acción: SoA persistente bloqueado por la superficie pública (CPIndex struct literal en serialize/bytes.rs; HnswNode/NeighborVec publicos fuera de zona; rebuild paralelo). Variante local InsertNodeCache implementada y medida: find1039_hold +11-15% A/B (mediana 1.11-1.13x), hnsw_pure/insert_10k -15% (2 pares, ambos ordenes) => revert por Regla 9. Recall 0.9950 x2 y determinismo 1.0000 x3 con el cambio; suites 456/456 lib, 3/3 storage, 8/8 quiesce, 9/9 compat_v090.
Resultado: OK (fase cerrada con el numero; la fase 2 ya cumplio el objetivo)
Próxima acción: ninguna
Contrato: verificacion: find1039_hold A/B mediana 1.11-1.13x; hnsw_pure insert_10k 3.61/3.66 s -> 4.07/4.27 s (regresion); recall snapshot 0.9950; suites verdes
evidencia: target/find1112_ab/ab_log1.txt, hnsw_insert_ab.txt
artefactos: docs/dev/tasks/FIND-1112.md
invariantes: formato v8/v9 intacto (compat_v090 9/9); arbol final identico a HEAD en src/
deuda: SoA persistente requiere editar fuera de zona (CPIndex/HnswNode/NeighborVec) o cambiar el modelo de concurrencia; documentado
Próxima tarea si completa: 
=== END RECITATION ===
~~~


