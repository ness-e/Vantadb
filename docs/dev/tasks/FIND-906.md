---
title: "FIND-906: la busqueda es lineal en el corpus - el reparto dice que la paga el sondeo de filtros, no el escaneo plano"
kind: task
status: active
description: "El exponente 1.5 no lo produce flat_threshold: el escaneo plano es el 1 % de la consulta. El 85 % es el sondeo de selectividad de filtros (records_for_namespace), que hidrata y ordena TODO el namespace en cada busqueda filtrada. Se salta solo cuando las stats de cardinalidad miden ESA misma poblacion (un namespace, un campo escalar) y el recuento supera el bound de conmutacion con margen 4x."
---

# FIND-906: la búsqueda es lineal en el corpus (el reparto acusa al sondeo de filtros)

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-906`)
- **Origen:** carril de escalado de `FIND-669` · **Ver:** `FIND-669`, `FIND-668`
- **Prioridad:** 🔴 Alta (última Alta del motor)
- **Estado:** ✅ COMPLETED - implementado, medido y aprobado por el review adversarial (2026-11-30): exponente 1.507 → 0.088, recall idéntico (240 casos, 1 y 2 namespaces), RSS −94 %. H1/H2/H3/M1 corregidos y re-medidos; los dos Medium quedan declarados en §6.6.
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
`HEAD + cambio`, y se verifican los dos `.pyd` por sha256 (9B5BD995… / 7930854E…,
distintos). Mismo script, back-to-back, CPU 63 % → 52 %.

`evals/search_scaling_probe.py --sizes 500 2000 10000 --queries 40 --repeats 2`:

| n_keys | p50 antes | p50 después | Δ | p95 después | p99 después |
|---|---|---|---|---|---|
| 500 | 19.070 ms | 7.685 ms | −59.7 % | 9.5 ms | 10.1 ms |
| 2 000 | 80.102 ms | 8.159 ms | −89.8 % | 14.6 ms | 15.6 ms |
| 10 000 | **1 687.327 ms** | **9.960 ms** | **−99.4 % (169×)** | 31.1 ms | 32.4 ms |

| | antes | después |
|---|---|---|
| **exponente log-log** | **1.507** | **0.088** |
| µs/clave (500 → 10 000) | 38.1 → 168.7 (×4.42) | 15.4 → 1.0 (×0.065) |
| RSS tras 50 búsquedas a 10 000 claves | 2 868.9 MiB (pico 2 877.7) | **166.8 MiB (pico 166.8)** |

El exponente 1.508/1.507 cae por encima de la banda que la fila había medido (1.15–1.39),
no por debajo: la misma linealidad, con la máquina al 63 % y el 10 000 en el borde del
`flat_threshold`. Después del cambio el coste **no sigue al corpus**: 10 000 claves cuestan
menos que 2 000.

RSS: el pico baja **−2 710.9 MiB (−94,2 %)**. Es el "+334 MiB sin atribuir" de la fila
llevado a su forma extrema: cada consulta materializaba el namespace entero
(`Vec<MemoryRecord>` de 10 000 registros) y el allocator no lo devolvía.

### 1.2 Recall: no se movió un hit (ni en un namespace ni en dos)

`evals/find906_equivalence_probe.py` (versionado en el repo, reproducible) vuelca
`(key, score)` de 240 casos = **3 layouts × 4 variantes × 20 consultas**:

- `single_ns` — un namespace: **la puerta se abre** (este es el camino rápido que compra el
  cambio, y el que no puede mover ni un hit);
- `two_ns_small` / `two_ns_large` — dos namespaces con el mismo campo, uno de 40 claves y
  otro de 500: la estimación es ciega al namespace, así que **la puerta debe quedarse
  cerrada** (el agujero que encontró el review) y el resultado debe ser el mismo.

| | HEAD | HEAD + cambio | |
|---|---|---|---|
| 240 casos | `09029E78E3467E6D` | `09029E78E3467E6D` | **idéntico** |

`hnsw_recall_certification` verde. Test de integración nuevo que además comprueba que el
pyd/paso se ejercita: `test_filter_probe_skip_returns_the_exact_top_k_of_the_filtered_set`
(300 registros, filtro al 83 %, top-5 contra fuerza bruta, y assert
`single_namespace_stats_population == Some(300)` para que el test falle si algún día deja
de pasar por la puerta).

### 1.2b Lo que el review adversarial cambió (P2-01, tier `src/sdk/**`)

Veredicto inicial: **changes-required**. Los tres High eran reales y se corrigieron:

| Hallazgo | Qué decía | Arreglo |
|---|---|---|
| **H1** | `cardinality_stats` es `field → value → count` **sin dimensión de namespace** (`storage/engine/cache.rs:55`), y el sondeo cuenta por namespace: en un store multi-namespace `est_sel` es global y podía abrir la puerta con un conjunto real diminuto → se perdía `recall@k = 1.0` | la puerta exige `single_namespace_stats_population(...)` = `Some(pop)` sólo con **un** namespace (vía `FIELD_NAMESPACE`), **un** campo y valor **escalar**; en cualquier otro caso `None` y el sondeo se paga |
| **H2** | el doc-comment negaba el tercer efecto del sondeo (`records.is_empty()` → `return` vacío) y la telemetría de `brute_fallback` podía contaminarse con una consulta sin matches | documentado como **techo declarado** (coste/métrica, nunca recall) y el margen 4× hace que el conjunto estimado no pueda quedar por debajo del bound de conmutación |
| **H3** | `est_sel` divide por `stats_population` y el predicado multiplicaba por `node_count()` (poblaciones distintas — el bug que documenta `FIND-554`) | el predicado usa **la población de las stats**, no la del índice vectorial |
| **M1** | la sonda de equivalencia no estaba en el repo y sólo cubría un namespace (donde la equivalencia *sí* se cumple: evidencia de la parte fácil) | `evals/find906_equivalence_probe.py` versionado + layouts `single_ns`/`two_ns_*` + test de integración contra fuerza bruta |
| Nits | condición 3 inalcanzable por construcción (`PostFilter` ya implica `est >= 0.1`); 2×N tomas del read-lock | la condición se conserva como defensa (barata) con el comentario corregido; **una sola** lectura del mapa por consulta |

El margen **4×** sobre `top_k.max(32)` (`PROBE_SKIP_MARGIN`) cubre los residuos que la
estimación no prueba: registros que `record_from_node` no puede reconstruir y un `forget`
que aterrice entre la actualización de stats y la consulta. **No es una cota**: el factor
de sobre-estimación por TTL expirado o por un nodo de entidad que comparte el nombre del
campo filtrado no está acotado (§6.6). Veredicto final del review: **approve**, con los dos
Medium declarados como seguimiento, no como arreglo en este commit.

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
descuido. Medido aparte con el shape del soak (8 sesiones, N fijo, 20 consultas) y la
puerta **conservadora**:

| n | HEAD | HEAD + cambio | ¿puerta abierta? |
|---|---|---|---|
| 315 | 0.700 ms | 0.715 ms | **no**: 0.125 × 315 = 39 < 32 × 4 = 128 → el margen la mantiene cerrada |
| 2 000 | 14.741 ms | **10.517 ms (−29 %)** | sí: 0.125 × 2 000 = 250 > 128 |

Es decir: con el shape del soak y ~8 sesiones, la puerta se abre a partir de ~1 024 claves
(`128 / selectivity`), y por debajo **no hay regresión ni mejora** — se paga lo mismo que
antes, que es exactamente el objetivo de un margen. El residual del soak a 300 turnos es
el fallback exacto, y ese fallback es de quien posee `records_for_namespace`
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

Regla del salto (conservadora, no "equivalente"): el sondeo sólo puede cambiar el resultado si
(a) conmuta a `exact_scan`, o (b) alimenta `adaptive_ef_search` con la selectividad medida.
Ambas son imposibles cuando se cumplen todas estas condiciones a la vez:

1. `strategy == PostFilter` — con `est_sel >= 0.1` el presupuesto no usa la selectividad
   medida (`(top_k*10).min(500)`), así que (b) no existe;
2. `single_namespace_stats_population(filters) == Some(pob)` — las stats describen
   **exactamente** la población que el sondeo contaría: **un** namespace en el store, **un**
   campo de filtro y valor **escalar**. Sin esto la estimación es ciega al namespace (H1) o
   multiplica selectividades que no son independientes (H3);
3. `est_sel >= 0.005` — por debajo, la conmutación sí puede dispararse (defensa: `PostFilter`
   ya implica `>= 0.1`);
4. `est_sel * pob > top_k.max(32) * 4` — el recuento estimado supera el umbral de la
   conmutación **con margen 4×**, que absorbe los residuos que la estimación no prueba
   (registros no reconstruibles, `forget` concurrente).

Con las cuatro, el sondeo habría medido `real_sel >= 0.005` **y** `records.len() > top_k.max(32)`,
es decir, exactamente el caso en que el código **no** conmuta, y el namespace no está vacío.
Cualquier otra combinación (multi-namespace, campo sin stats, valor lista, filtro de varios
campos, conjunto pequeño) conserva el sondeo actual: el recall no se mueve.

## 3. Impacto mapeado (Regla 0)

| Archivo | Leído completo | Referencias hacia dentro | Referencias entrantes | Veredicto |
|---|---|---|---|---|
| `src/sdk/search/vector.rs` | sí (1-430 + tests) | `CostEstimator`, `records_for_namespace`, `exact_scan`, `index.search` | `sdk/search/mod.rs` (5 call-sites), `sdk/search/hybrid.rs`, `debug_ops.rs`, `explain.rs` | **se edita**: puerta del sondeo |
| `src/cost_estimator.rs` | sí (1-270, 355-400) | `cardinality_stats`, `MemoryMetadata` | `sdk/search/*`, `planner.rs`, `storage/engine/stats.rs` | **se edita**: `has_field_stats` (lectura del mismo mapa que ya lee `selectivity`) |
| `src/index/flat.rs` | sí (1-140) | `calculate_similarity`, `FilterBitset` | `index/search/nearest.rs` (ruteo por `use_flat_search`) | **no se toca**: 1.1 % del coste |
| `src/index/search/nearest.rs` · `neighbors.rs` | sí | `flat_search`, `search_layer` | `port_impl.rs`, 65 callers | **no se toca**: `src/index/search/**` está prohibido en esta tarea |
| `src/sdk/serialization/impl_export.rs` | sí (1-254) | `indexed_ids_by_filter`, `get_many` | `records_for_namespace` (aquí vive el O(N)) | **no se toca**: carril de `FIND-829` |
| `src/storage/engine/cache.rs` | sí (entorno) | — | `cardinality_stats: HashMap<field, HashMap<value, usize>>` | **no se toca**: es la fuente de la estimación; se lee, no se cambia (H1 del review) |
| `evals/search_scaling_probe.py` | sí | `vantadb.Client` | — | se reusa; no se modifica la sonda |
| `evals/find906_equivalence_probe.py` | nuevo | `vantadb.Client` | — | **se añade**: la evidencia del recall versionada y re-ejecutable (M1) |

## 4. Pasos

| # | Step | Estado |
|---|---|---|
| 1 | Medir el reparto (arriba) | ✅ |
| 2 | `CostEstimator::single_namespace_stats_population` (una lectura del mapa, `Some` sólo si mide ESA población) | ✅ `src/cost_estimator.rs` |
| 3 | Puerta del sondeo + predicado conservador + 2 tests | ✅ `src/sdk/search/vector.rs` |
| 4 | Re-medir: sonda oficial 500/2000/10000, A/B mismo linaje | ✅ §1.1 (`evals/results/search_scaling_probe{,before_find906}.json`) |
| 5 | Gate: `--lib -- index`, nextest audit, `certified_delete` 17/17 | ✅ |
| 6 | Recall: sonda de equivalencia versionada (240 casos, 1 y 2 namespaces) + cert | ✅ §1.2 |
| 7 | Review adversarial P2-01 → H1/H2/H3/M1 corregidos y re-medidos | ✅ §1.2b |

## 5. Verificación (mecánica, al cerrar)

```
cargo test -p vantadb --lib -- index                                             → 397 passed, 0 failed (2 ignored)
cargo test -p vantadb --lib -- sdk::search::vector::tests                        → 5 passed
cargo nextest run -p vantadb --profile audit --build-jobs 2                      → 3078 passed, 0 failed (180.5 s)
cargo test -p vantadb --test certified_delete -- --test-threads=12               → 17 passed
cargo test -p vantadb --test hnsw_recall_certification                           → 1 passed (recall ≥ 0.90)
RUSTDOCFLAGS="-D warnings" cargo doc -p vantadb --no-deps --lib                  → exit 0
cargo clippy -p vantadb --lib -- -D warnings                                     → exit 0
python evals/find906_equivalence_probe.py --out X.json  (por build)               → 240 casos, sha256 idéntico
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
   carril de `FIND-829`). Con la puerta conservadora el shape del soak medido en aislamiento
   da **empate exacto a 315 claves** (0.700 vs 0.715 ms: el margen 4× la mantiene cerrada) y
   **−29 % a 2 000** (14.741 → 10.517 ms).
6. **Dos Medium del review, declarados y NO arreglados (fuera de zona):**
   - **6.1 — el techo que limita el alcance del arreglo.** `cap_cardinality`
     (`src/storage/engine/insert.rs:40-52`) expulsa el campo con **menos valores distintos**
     cuando se pasa de `MAX_CARDINALITY_PAIRS = 10_000` (`src/config.rs:33`).
     `FIELD_NAMESPACE` tiene exactamente 1 → **es el primero en caer**, y entonces
     `map_or(0) → 0 ≠ 1` y la puerta **se cierra para siempre** justo en los stores grandes
     que la fila quería acelerar. Es conservador (no rompe recall) pero es una pérdida
     silenciosa del beneficio: el `evals` a 10 000 claves no lo ve porque tiene ~100 pares
     totales. Arreglo natural: no expulsar nunca `FIELD_NAMESPACE`. Carril: storage.
   - **6.2 — `stats[FIELD_NAMESPACE].len() == 1` prueba "un solo valor de namespace en las
     stats", no "el store tiene un namespace".** Los nodos de entidad/grafo ponen campos
     arbitrarios sin `FIELD_NAMESPACE` (`src/sdk/api/graph.rs:38,42,347`) y `bump_cardinality`
     los cuenta aunque `record_from_node` los descarte → si una entidad tiene un campo con el
     mismo nombre que el filtro, `freq` los suma. Endurecerlo son ~3 líneas (exigir "ningún
     nodo sin `FIELD_NAMESPACE`"), al precio de apagar la puerta en stores con plano de
     entidades. Junto con **TTL** (los expirados no decrementan stats,
     `src/sdk/serialization/mod.rs:628-635`) forma el techo del margen 4×.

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
