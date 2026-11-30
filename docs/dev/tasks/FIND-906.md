---
title: "FIND-906: la busqueda es lineal en el corpus - el reparto dice que la paga el sondeo de filtros, no el escaneo plano"
kind: task
status: active
description: "El exponente 1.15-1.39 no lo produce flat_threshold: el escaneo plano es el 1 % de la consulta. El 85 % es el sondeo de selectividad de filtros (records_for_namespace), que hidrata y ordena TODO el namespace en cada busqueda filtrada. Se salta cuando las stats de cardinalidad ya prueban que la conmutacion a exact_scan no puede dispararse."
---

# FIND-906: la búsqueda es lineal en el corpus (el reparto acusa al sondeo de filtros)

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-906`)
- **Origen:** carril de escalado de `FIND-669` · **Ver:** `FIND-669`, `FIND-668`
- **Prioridad:** 🔴 Alta (última Alta del motor)
- **Estado:** ⏳ IN PROGRESS - implementado y medido (2026-11-30): exponente 1.508 → 0.050, recall idéntico, RSS −94 %. Pendiente: veredicto adversarial P2-01 (`src/sdk/**`).
- **Instrumento:** `evals/search_scaling_probe.py` (mismo pyd que produjo el `1.393` del 28/11) + sonda de reparto propia

## 1. El reparto del coste (medido ANTES de tocar nada)

`evals/search_scaling_probe.py` mide **una** consulta híbrida: vector + texto + fusión, con
`filters={"session_id":"s1"}` y `top_k=10`. Para atribuir ese total hay que mover una sola
palanca por variante sobre el mismo corpus. Sonda: `find906_split.py` (temp), pyd de
`target/bench-venv` (el que produjo el `1.393`), carga de CPU **7 %** al arrancar.

| variante | N=500 | N=2000 | qué aísla |
|---|---|---|---|
| `hybrid` (lo que mide la sonda oficial) | 20.49 ms | 103.97 ms | total |
| `vector_only` (sin `text_query`) | 12.90 ms | 89.78 ms | pata densa |
| `text_only` (sin vector) | 2.08 ms | 13.90 ms | pata léxica |
| **`vec_nofilter`** (sin `filters`) | **0.88 ms** | **1.19 ms** | índice (escaneo plano) + distancia + presupuesto |
| `vec_k1` (budget 32) | 10.74 ms | 83.81 ms | sensibilidad al presupuesto |
| `vec_k64` (budget 256) | 30.54 ms | 93.14 ms | sensibilidad al presupuesto |

Reparto a N=2000 (el tamaño donde el exponente se mide):

| componente | coste | % de la consulta |
|---|---|---|
| **sondeo de selectividad del filtro** (`records_for_namespace`: `get_many` + `record_from_node` + `sort` de TODO el namespace) | **88.6 ms** | **85.2 %** |
| pata léxica (BM25, ya batcheada por `FIND-668`) | 13.9 ms | 13.4 % |
| **escaneo plano (`flat_threshold`) + distancia + presupuesto de 40 candidatos** | **1.19 ms** | **1.1 %** |

Crecimiento del sondeo: 12.0 → 88.6 ms al cuadruplicar N → **7.4×** → exponente
`log(7.4)/log(4) = 1.44`. Es el término que produce el 1.148/1.393 del carril. El escaneo
plano, en cambio, vale 0.88 → 1.19 ms (crece, pero es el 1 % del total).

**Conclusión del reparto:** el diagnóstico de la fila ("el escaneo plano bajo
`flat_threshold: 10000`") **no es la causa medible**. Bajar el umbral mueve 1 ms de 104.

### 1.1 Antes/después controlado (el que decide)

El `.pyd` de `target/bench-venv` venía del 28/11: compararlo con un build de hoy
atribuye al cambio **también** lo que aterrizó en `develop` entre esas dos fechas. Por eso
la comparación buena es **mismo linaje**: se compila `HEAD` (sin el cambio), después
`HEAD + cambio`, y se verifican los dos `.pyd` por sha256 (7 356 416 B / 7 360 512 B,
distintos). Mismo script, back-to-back, CPU 51 % → 46 %.

`evals/search_scaling_probe.py --sizes 500 2000 10000 --queries 40 --repeats 2`:

| n_keys | p50 antes | p50 después | Δ | p95 después | p99 después |
|---|---|---|---|---|---|
| 500 | 22.934 ms | 10.399 ms | −54.7 % | 13.6 ms | 14.4 ms |
| 2 000 | 89.004 ms | 9.720 ms | −89.1 % | 17.4 ms | 18.4 ms |
| 10 000 | **2 027.563 ms** | **12.004 ms** | **−99.4 % (169×)** | 36.4 ms | 38.7 ms |

| | antes | después |
|---|---|---|
| **exponente log-log** | **1.508** | **0.050** |
| µs/clave (500 → 10 000) | 45.9 → 202.8 (×4.42) | 20.8 → 1.2 (×0.058) |
| RSS tras 50 búsquedas a 10 000 claves | 2 867.8 MiB (pico 2 876.5) | **167.9 MiB (pico 167.9)** |

El exponente 1.508 cae en la banda que la fila ya había medido (1.15–1.39, y 1.508 aquí
con la máquina al 51 %). Después del cambio el coste **no sigue al corpus**: 10 000 claves
cuestan menos que 2 000 (ruido) y menos de la mitad que 500.

RSS: el pico baja **−2 699.9 MiB (−94 %)**. Es el "+334 MiB sin atribuir" de la fila
llevado a su forma extrema: cada consulta materializaba el namespace entero
(`Vec<MemoryRecord>` de 10 000 registros) y el allocator no lo devolvía.

### 1.2 Recall: no se movió un solo hit
`find906_equiv.py` ejecuta 80 casos por tamaño (4 variantes × 20 consultas: híbrida
filtrada, vectorial filtrada, vectorial sin filtro, híbrida con filtro de cardinalidad
baja) y vuelca `(key, score)` de cada hit. sha256 de los dos volcados:

| n | HEAD | HEAD + cambio | |
|---|---|---|---|
| 500 | `E072AEA04C983B6F` | `E072AEA04C983B6F` | **idéntico** |
| 2 000 | `BFA48CB1AF794D83` | `BFA48CB1AF794D83` | **idéntico** |

### 1.3 El soak NO cierra su gate con este cambio (declarado, no escondido)

`evals/soak_test.py --turns 300 --variant full` con los dos builds:

| | p50 1er checkpoint | p50 último | factor | gate (≤ 3.0×) |
|---|---|---|---|---|
| HEAD | 0.290 ms | 7.349 ms | 25.341× | ❌ FAILED |
| HEAD + cambio | 0.386 ms | 6.421 ms | 16.635× | ❌ FAILED |

Dos corridas de una sola pasada: la diferencia 16.6× vs 25.3× **es ruido**, no mejora.
La razón es que la consulta del soak no es la de la sonda: filtra por `session_id`
**rotativo** (8 sesiones) y con `exclude_superseded=True`, así que el PostFilter descarta
la mayor parte de la ventana ANN, la página sale corta y entra el **fallback exacto**
(`FIND-596`), que materializa el espacio candidato entero — un contrato de recall, no un
descuido. Medido aparte con el shape del soak (8 sesiones, N fijo, 20 consultas):

| n | HEAD | HEAD + cambio |
|---|---|---|
| 315 | 0.717 ms | 1.146 ms (dentro del ruido) |
| 2 000 | 15.328 ms | 9.786 ms (−36 %) |

Es decir: la puerta **sí** se abre con el shape del soak, pero a 315 claves manda el
fallback, y ese fallback es de quien posee `records_for_namespace`
(`src/sdk/serialization/impl_export.rs`, carril de `FIND-829`) — no de esta tarea.
Queda como delta (§6) con el número, no como arreglo silencioso.

### Por qué el sondeo existe y por qué se paga siempre

`src/sdk/search/vector.rs` materializa todos los registros del namespace antes de buscar
sólo para decidir dos cosas:

1. conmutar a `exact_scan` si el conjunto filtrado es diminuto (`< 0.5 %` o `<= top_k.max(32)`),
2. devolver vacío si el filtro no casa con nada.

Ese reparto es correcto; lo que no lo es es pagar **O(namespace) en cada consulta** cuando
el planificador ya tiene una estimación gratis (`joint_selectivity`, leída de
`cardinality_stats`) que resuelve la misma decisión.

## 2. Decisión (con el número del reparto)

| opción | coste que ataca | veredicto |
|---|---|---|
| (a) bajar `flat_threshold` | 1.1 % de la consulta | **no**: mueve ~1 ms de 104 y encarece la inserción |
| (b) política de candidatos | 40 → 32 candidatos ahorra ~5 ms de 104 (medido: `vec_k1` vs `vec_k10`) | insuficiente y toca recall |
| (c) distancia/kernels | dentro del 1.1 % | no |
| **(d) saltar el sondeo cuando no puede pagar** | **85 %** | **sí** |

Regla del salto (equivalencia, no heurística): el sondeo sólo puede cambiar el resultado si
(a) conmuta a `exact_scan`, o (b) alimenta `adaptive_ef_search` con la selectividad medida.
Ambas son imposibles cuando se cumplen las cuatro condiciones a la vez:

1. `strategy == PostFilter` — con `est_sel >= 0.1` el presupuesto no usa la selectividad
   medida (`(top_k*10).min(500)`), así que (b) no existe;
2. todos los campos del filtro están en `cardinality_stats` — la estimación es una medición,
   no el 0.5 de "campo desconocido";
3. `est_sel >= 0.005` — por debajo, la conmutación sí puede dispararse;
4. `est_sel * population > top_k.max(32)` — el recuento estimado supera el umbral de la
   conmutación.

Con las cuatro, `real_selectivity` sería `>= 0.005` **y** `records.len() > top_k.max(32)`,
es decir, exactamente el caso en que el código de hoy **no** conmuta. Saltarse el sondeo deja
el mismo `top_k` que hoy, con el mismo orden y la misma puntuación. Cualquier otra
combinación (InFilter, campo sin stats, conjunto pequeño) conserva el sondeo actual: el
recall no se mueve.

## 3. Impacto mapeado (Regla 0)

| Archivo | Leído completo | Referencias hacia dentro | Referencias entrantes | Veredicto |
|---|---|---|---|---|
| `src/sdk/search/vector.rs` | sí (1-430 + tests) | `CostEstimator`, `records_for_namespace`, `exact_scan`, `index.search` | `sdk/search/mod.rs` (5 call-sites), `sdk/search/hybrid.rs`, `debug_ops.rs`, `explain.rs` | **se edita**: puerta del sondeo |
| `src/cost_estimator.rs` | sí (1-270, 355-400) | `cardinality_stats`, `MemoryMetadata` | `sdk/search/*`, `planner.rs`, `storage/engine/stats.rs` | **se edita**: `has_field_stats` (lectura del mismo mapa que ya lee `selectivity`) |
| `src/index/flat.rs` | sí (1-140) | `calculate_similarity`, `FilterBitset` | `index/search/nearest.rs` (ruteo por `use_flat_search`) | **no se toca**: 1.1 % del coste |
| `src/index/search/nearest.rs` · `neighbors.rs` | sí | `flat_search`, `search_layer` | `port_impl.rs`, 65 callers | **no se toca**: `src/index/search/**` está prohibido en esta tarea |
| `src/sdk/serialization/impl_export.rs` | sí (1-254) | `indexed_ids_by_filter`, `get_many` | `records_for_namespace` (aquí vive el O(N)) | **no se toca**: carril de `FIND-829` |
| `src/sdk/search/fusion.rs` | sí | `hybrid_candidate_budget` | `sdk/search/*` | no se toca (opción (b) descartada por número) |
| `evals/search_scaling_probe.py` | sí | `vantadb.Client` | — | se reusa; no se modifica la sonda |

## 4. Pasos

| # | Step | Estado |
|---|---|---|
| 1 | Medir el reparto (arriba) | ✅ |
| 2 | `CostEstimator::has_field_stats` + (la puerta lo usa) | ✅ `src/cost_estimator.rs:211-221` |
| 3 | Puerta del sondeo en `vector_memory_search` + test del predicado | ✅ `src/sdk/search/vector.rs:61-100,208-225` + `test_filter_probe_is_wasteful_is_an_equivalence` |
| 4 | Re-medir: sonda oficial 500/2000/10000, A/B mismo linaje | ✅ §1.1 (`evals/results/search_scaling_probe{,before_find906}.json`) |
| 5 | Gate: `--lib -- index`, nextest audit, `certified_delete` 17/17 | ✅ 397 / 3077 / 17 |
| 6 | Recall: volcado de equivalencia + `hnsw_recall_certification` | ✅ §1.2 (idéntico) + cert verde |

## 5. Verificación (mecánica, al cerrar)

```
cargo test -p vantadb --lib -- index                                             → 397 passed, 0 failed (2 ignored)
cargo test -p vantadb --lib -- sdk::search::vector::tests                        → 4 passed
cargo nextest run -p vantadb --profile audit --build-jobs 2                      → 3077 passed, 0 failed (337.9 s)
cargo test -p vantadb --test certified_delete -- --test-threads=12               → 17 passed
cargo test -p vantadb --test hnsw_recall_certification                           → 1 passed (recall ≥ 0.90)
RUSTDOCFLAGS="-D warnings" cargo doc -p vantadb --no-deps --lib                  → exit 0
rustfmt --check src/sdk/search/vector.rs src/cost_estimator.rs                   → OK
cargo fmt --all -- --check                                                       → ROJO por ficheros de OTROS carriles
    (src/wiki/mod.rs, src/wiki/sources.rs, src/wiki/gitignore.rs,
     vanta-proxy/src/writeback.rs, vanta-proxy/tests/find909_writeback_overhead.rs)
```

## 6. Delta para el orquestador (no toco `Backlog.md`)

1. **Quitar la fila `FIND-906`**: el objetivo de la fila (bajar el coste absoluto sin
   tocar recall) está cumplido y medido.
2. **La fila nombraba mal la causa.** Decía "por el escaneo plano bajo
   `flat_threshold: 10000`"; el reparto (§1) muestra que el escaneo plano es el **1.1 %**
   y el sondeo de filtros el **85 %**. Si se conserva alguna fila de escalado, que diga
   "sondeo de selectividad por consulta" y no `flat_threshold`.
3. **Fila nueva sugerida (no implementada, declarada):** el sondeo sigue pagándose en
   `InFilter` (0.005 ≤ est < 0.1) y en campos sin `cardinality_stats`; ahí la conmutación a
   `exact_scan` y el `adaptive_ef_search` sí dependen de la medida real, así que saltarlo
   es un cambio de contrato de recall y necesita su propia medición.
4. **RSS:** el pico de una búsqueda sobre 10 000 claves pasa de **2 867.8 MiB** a
   **167.9 MiB**. Si la fila del soak atribuía "+334 MiB sin atribuir" a una fuga, el
   sospechoso principal ya no está.
5. **Fila nueva, con número (no arreglada aquí):** `evals/soak_test.py --turns 300` sigue
   rojo (**16.6×** con el cambio, **25.3×** sin él — ruido). El residual NO es el sondeo
   que esta tarea apaga: es el **fallback exacto de página corta** (`FIND-596`), que
   materializa el espacio candidato entero cuando `exclude_superseded=True` vacía la
   ventana ANN. Vive en `records_for_namespace` (`src/sdk/serialization/impl_export.rs`,
   carril de `FIND-829`). El shape del soak medido en aislamiento da −36 % a 2 000 claves
   y empate a 315.

## Invariantes (no romper)

- El resultado de una búsqueda filtrada es **el mismo conjunto, el mismo orden y la misma
  puntuación** que antes del cambio.
- `records_for_namespace` no se modifica (carril `FIND-829`).
- No se toca `src/text_index.rs`, `src/sdk/serialization/**`, el camino cifrado, `src/tui`,
  `src/utils`, `vantadb-mcp`.

## Deuda / techo declarado

- El sondeo sigue pagándose en `InFilter` (0.005 ≤ est < 0.1) y en campos sin stats. Ahí sí
  puede importar el recall y merece su propia medición antes de tocarlo.
- `records_for_namespace` sigue siendo O(namespace) por diseño (`get_many` + orden); la
  Consulta que lo necesita de verdad (conmutación, fallback de página corta) lo sigue pagando.
