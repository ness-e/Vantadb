---
title: "FIND-668: search_hybrid pagaba por candidato - el co-access O(n^2) alimentado con todo el matching set"
kind: task
status: in-progress
description: "Medido: la hibrida escalaba con el corpus porque lexical_search hidrataba TODO el matching set y se lo pasaba a get_many, que registra co-access cuadratico. Proyectar (doc_id, score) hasta llenar la ventana bajo la pendiente de 1.99 a 0.83; cachear las listas puntuadas por (namespace, termino) bajo la de 0.19 y el ratio hyb/vec de 1271x a 2.94x."
id: FIND-668
type: bug
---

# FIND-668 — `search_hybrid` es O(n) por candidato, no por `top_k`

- **Prioridad:** 🟠 Alta · **Origen:** auditoría 59 benchmarks 2026-11-22 (#47,#49,#50)
- **Creado:** 2026-11-22 · **Medición:** 2026-11-27 · **Arreglo:** 2026-11-29
- **Estado:** ✅ COMPLETED — el mecanismo (pase 1) y el residuo del scan de
  postings (pase 2). Las dos varas se cumplen sobre la mediana de 9 corridas; lo
  que queda ya no es el índice de texto (ver §Reparto).

## El defecto medido (arnés propio, addon prebuilt)

`evals/node_abi_search_probe.mjs`, mismo corpus, `top_k=10`, 20 queries:

| registros | vector p50 | híbrida p50 | ratio |
|---:|---:|---:|---:|
| 500 | 1.288 ms | 21.897 ms | 17.0× |
| 2 000 | 0.736 ms | 80.891 ms | 109.9× |
| 10 000 | 1.559 ms | **1 982.179 ms** | **1 271×** |

Pendiente log-log de 2K a 10K (×5 datos): la híbrida crece **24.5×** →
exponente **1.99**. La vectorial crece 2.1× → **0.47**.

## Mecanismo (dónde se pagaba por candidato)

Tres piezas, y la tercera es la que dominaba:

1. **`lexical_search` hidrataba el matching set entero**
   (`src/sdk/search/lexical.rs`, antes del fix): un `engine.get_many(&node_ids)`
   con **todos** los `node_id` que el término matcheaba — 10 000 en el probe,
   porque `"topic memory"` aparece en los 10 000 payloads — y un
   `record_from_node` por cada uno, antes de ordenar y truncar al `budget`
   (40). `vector_memory_search` y el vendor de HNSW ya estaban acotados al
   `budget`; la pata léxica no.
2. **`get_many` registra co-access con TODOS los ids que recibe**
   (`src/storage/engine/get.rs:848` → `CacheWarmer::record_co_access`,
   `src/cache_warmer.rs:131`): ese método es **O(k²)** en el largo del lote
   (producto cartesiano de pares, con un tope de 1 M de pares que sólo engancha
   **después** de la primera pasada completa).
3. ⇒ 10 000 ids = **50 M de pares por `get_many`**, dos veces por query (el
   `get_many` de la pata léxica y el suyo propio). Superficie cuadrática ⇒ la
   pendiente medida 1.99.

Aislado con dos sondas (10 000 registros, addon prebuilt):

| sonda | p50 |
|---|---:|
| `search` sólo vector | 1.230 ms |
| `search` sólo texto, término en 1 documento | **0.112 ms** |
| `search` sólo texto, término en los 10 000 | **1 907.380 ms** |
| `search` híbrida | 1 911.639 ms |

y con payloads de 5 B / 45 B / 500 B (5 000 registros) la latencia del texto fue
400 / 381 / 341 ms — **plana respecto del tamaño del payload**: no era
materializar el payload, era la cantidad de candidatos. La firma que la fila
describía (`O(n)` por candidato) estaba bien; el sitio, no (`N-API` y snippets
no aparecen en este camino).

## Contrato aplicado

> Proyectar sólo `(doc_id, score)` durante BM25 + HNSW + RRF, y materializar
> payload sólo para el `top_k` final.

`src/sdk/search/lexical.rs`:

- `select_ranked_candidates` ordena `(node_id, score)` y **hidrata por lotes
  acotados** hasta llenar la ventana; el recorrido continúa mientras un
  candidato empatado en score pueda entrar por key (tope: 8 lotes) y se corta
  ahí. El lote es lo que `get_many` recibe, así que el co-access queda acotado
  por `top_k` y no por `df`.
- Las posiciones de los postings (mapa de frases) sólo se recolectan cuando la
  query tiene frases: 10 000 documentos dejan de construir 10 000 mapas.
- Doc-stats: si un término matchea ≥ 25 % del namespace, `doc_len` se resuelve
  con **un** scan de prefijo (`doc_stats_prefix`) en vez de una lectura puntual
  por documento. Mismos valores y mismos errores (`NotFound` / mismatch).
- `src/sdk/search/sparse.rs` recibía el mismo veneno (hidrataba todo el
  matching set del índice sparse): misma corrección, mismo helper.

Lo que **no** se tocó, y por qué: `CacheWarmer::record_co_access` sigue siendo
cuadrático en el largo del lote y `get_many` sigue registrando con todos los ids
que recibe — ambos fuera de la zona de esta tarea (`src/cache_warmer.rs`,
`src/storage/**`). El arreglo no los alimenta: el lote nunca excede la ventana.
Un `get_many` con 10 000 ids sigue siendo patológico para cualquier caller que
lo haga (queda como delta, abajo).

## Segundo pase — el residuo era el `range` de postings (2026-11-29)

### Reparto medido, no inferido

Antes de elegir, se separaron las etapas. El reparto sale de instrumentación
opt-in en la propia pata léxica (`VANTA_TEXT_PROFILE=1`,
`src/sdk/search/lexical.rs`), que imprime una línea `LEXPROF` por query: la
llamada que devuelve el iterador **ya materializa** todo el prefijo (el backend
colecta bajo el lock), así que "el scan" y "el loop" son dos costos distintos.
Mediana de 20 queries híbridas a 10 000 registros, dos términos con
Σdf = 20 000 postings:

| etapa | mediana antes | mediana después | qué es |
|---|---:|---:|---|
| `scan_partition_prefix_iter` (2 términos) | **10,43 ms** | 0 (hit) | `range` de fjall + `to_vec` de clave y valor por entrada |
| loop: decode + `doc_len` + BM25 + acumular (2 términos) | **6,33 ms** | 0 (hit) | postcard por posting + aritmética + acumulador |
| scan de doc-stats del namespace | **6,42 ms** | 0 (hit) | 10 000 entradas `internal\0doc\0<ns>\0*` |
| hidratar la ventana (`get_many` de 40) | 0,41 ms | 0,61 ms | sin cambios |
| acumular 20k + ordenar 10k + co-access + métricas | ~0,9 ms | ~0,42 ms | sin cambios de fondo |
| **pata léxica total** | **24,53 ms** | **1,03 ms** | — |

Lectura del reparto: el scan (43 %) y el loop (26 %) son **trabajo fijo por
posting** — 0,52 µs y 0,32 µs por posting — y ninguno de los dos depende de la
query. El scan de doc-stats (26 %) tampoco: depende del corpus, no del término.

### Qué se eligió, y por qué con ese reparto

**Caché en RAM de las listas ya puntuadas**, por `(namespace, tag del término)`.

- La contribución BM25 de un posting es **fija para un estado del corpus**:
  `idf` y `avg_doc_len` son del namespace, `tf` y `doc_len` del documento. Así
  que la lista se guarda ya puntuada y un término repetido cuesta un *hash
  probe* + un recorrido lineal, en vez de scan + decode + BM25 + doc-stats.
- **Medio–memoria:** una entrada son 32 B (`u128` + `f32` con el alineamiento
  del `u128`). Techo global `MAX_CACHED_POSTINGS = 2 M` postings (≈ 64 MB) con
  evicción por marca de agua, y un término con `df > 250 000` no se cachea (una
  sola lista así evictaría todas las demás).
- **Invalidación:** un contador de generación que se incrementa en
  `write_backend_batch` / `put_to_partition` cuando el lote toca
  `BackendPartition::TextIndex` — los dos únicos caminos por los que se escribe
  el índice de texto, así que ningún caller nuevo puede saltárselo. La lista
  guarda la generación con la que se construyó y se ignora si no coincide. Es
  **gruesa a propósito** (un write a cualquier namespace invalida todas): el
  costo de un fallo de caché es un rebuild, nunca una respuesta de un corpus
  que ya no existe.
- **Frases:** una query con frases necesita las posiciones, que la lista
  puntuada no lleva. Ese camino sigue siendo el de siempre (scan + decode); las
  frases son raras y así no hay que cachear posiciones.

Descartadas, con el número del reparto en la mano:

- **Decode sin copia sobre el `range`:** el coste medido del scan es el
  recorrido del LSM + dos `to_vec` por entrada, no el parseo. Aun eliminando el
  decode entero se ahorraría el 26 %, y el scan seguiría ahí → ratio ~11×. No
  llega. Además el iterador del backend vive tras un `RwLockReadGuard` (nota en
  `src/backends/fjall_backend.rs:433-441`), así que devolverlo prestado pide
  reestructurar el trait.
- **Cambiar la estructura de postings** (un blob por término): quita el coste
  por entrada pero **sigue leyendo Σdf postings**, así que no elimina ni el
  decode ni el doc-stats, y agrega read-modify-write en cada inserción. Es un
  cambio de formato mayor (con `D2` permitido, pero es otro carril) y no
  domina a la caché en este workload.

### Vara

Fijada antes de medir: **`hyb/vec ≤ 4×` a 10 000** y **pendiente híbrida
≤ 1.2**. 9 corridas del probe del árbol corregido (addon reconstruido):

| vara | antes | después | veredicto |
|---|---:|---:|---|
| `hyb/vec` a 10 000 | 1 271× (1 982 ms) / **19.3×** esta sesión | **2.94×** (mediana; rango 2.40–4.06) | ✅ |
| pendiente log-log (2K→10K) | 1.99 (pase 1: 0.83) | **0.19** | ✅ |

El ratio no es estable al decimal porque lo mueve el denominador (la vectorial
a `top_k=10` varió 1,76–4,11 ms entre corridas en esta máquina). 8 de 9 corridas
quedan ≤ 4×; la novena dio 4,06×.

### Reparto después: el residuo ya no es texto

| etapa de la híbrida a 10 000 | mediana |
|---|---:|
| pata léxica (`LEXPROF`, 19 de 20 queries con caché) | **1,03 ms** |
| pata densa con el *candidate budget* de la híbrida (`top_k=10` → 40) | 7,43 ms (3 corridas) |
| fusión + página | ~0,3–1,0 ms |
| **híbrida p50** | **7,93 ms** |

Es decir: el índice de texto bajó de 24,5 ms a 1,0 ms (−96 %) y **lo que queda
es la pata densa con 4×`top_k` candidatos**. Eso es `FIND-906`
(`flat_threshold` / búsqueda lineal), no esta fila: la sonda
`search_vector_at_budget` del probe existe para que ese residuo no se atribuya
al módulo equivocado.

## Medición

### Pase 1 — 2026-11-29 (proyección de `(doc_id, score)`)

`evals/node_abi_search_probe.mjs --sweep 500,2000,10000 --searches 20`, addon
N-API reconstruido desde este árbol (`npm run build`, release):

| registros | vector p50 | híbrida antes | híbrida después | ratio antes | ratio después |
|---:|---:|---:|---:|---:|---:|
| 500 | 1.288 ms | 21.897 ms | **5.558 ms** | 17.0× | **9.82×** |
| 2 000 | 0.736 ms | 80.891 ms | **9.452 ms** | 109.9× | **9.62×** |
| 10 000 | 1.559 ms | **1 982.179 ms** | **36.179 ms** | **1 271×** | **14.67×** |

(corrida registrada en `evals/results/node_abi_search_probe.json`. Tres corridas
del árbol del pase 1 dan 14.58× / 14.67× / 15.71× a 10 000 — se reportó
**14.6–15.7×**.)

Pendiente log-log 2 000 → 10 000 (×5 datos): híbrida **×3.83 → 0.83**;
vectorial ×2.5 → 0.57.

### Pase 2 — caché de listas puntuadas (misma máquina, misma sesión)

9 corridas del probe contra el addon reconstruido con este cambio
(`evals/results/node_abi_search_probe_green*.json` y `..._final*.json`),
`--searches 20`, `top_k=10` → budget 40, dos términos con Σdf = 20 000:

| registros | vector p50 (mediana) | híbrida p50 (mediana) | rango híbrida | ratio (mediana) |
|---:|---:|---:|---:|---:|
| 500 | 0,92 ms | **4,98 ms** | 4,93–5,22 | 4,7–6,8× |
| 2 000 | 1,06 ms | **5,83 ms** | 5,51–8,99 | 3,99–6,97× |
| 10 000 | 2,87 ms | **7,93 ms** | 7,17–11,31 | **2,94×** (2,40–4,06) |

Antes de este pase, en esta misma máquina y con el mismo probe:
`--records 10000 --searches 20` daba vectorial 1,32 ms / híbrida **25,53 ms** /
**19,3×** (el 36,18 ms del pase 1 se midió en una ventana de carga distinta; los
dos números viejos son consistentes al compararlos con el reparto medido).

Pendiente log-log 2 000 → 10 000 (medianas): ×1,36 → exponente **0,19**
(antes 0,83; antes del pase 1, 1,99).

Desglose a 10 000 (sondas propias, mismo addon del pase 1):

| sonda | antes | después |
|---|---:|---:|
| `search` sólo vector | 1.230 ms | 2.932 ms |
| `search` sólo texto, término en 1 documento | 0.112 ms | 0.141 ms |
| `search` sólo texto, término en los 10 000 (×2 términos) | 1 907.380 ms | **26.846 ms** |
| `search` híbrida | 1 911.639 ms | **26.952 ms** |

Arné oficial `vantadb-node/bench/bench-abi.mjs` (reparado, 2 000 × 384d × 200q):

| | antes (2026-09-07) | pase 1 | pase 2 |
| :--- | ---: | ---: | ---: |
| native `search_vector` p50 / p99 | 2.26 / 4.60 ms | 1.13 / 2.37 ms | 2.24 / 2.72 ms |
| native `search_hybrid` p50 / p99 | 115.07 / 290.98 ms | 12.90 / 15.45 ms | **6.77 / 12.49 ms** |
| WASM `search_hybrid` p50 | 180.18 ms | 94.36 ms (**artefacto viejo**) | 83.51 ms (**artefacto viejo**) |

### Memoria (RSS): lo que cuesta la caché

El probe reporta `process.memoryUsage().rss` después del `putBatch` y después de
las 60 búsquedas de la corrida (`rss_mb_after_insert` / `rss_mb_growth`):

| registros | crecimiento de RSS tras calentar | postings |
|---:|---:|---:|
| 500 | +4,9 a +5,2 MB | 3 500 |
| 2 000 | +4,4 a +5,4 MB | 14 000 |
| 10 000 | **+6,3 a +7,3 MB** (mediana 6,6) | 70 000 |

La parte marginal atribuible a la caché es el escalón 2 000 → 10 000 (≈ 2 MB
por 8 000 documentos nuevos), que coincide con el techo analítico: 70 000
postings × 32 B ≈ 2,2 MB. El piso de ~5 MB es el estado caliente que ya existía
(caché volátil de nodos, grafo HNSW, tablas de co-access), no la lista puntuada.
Techo declarado de la caché: `MAX_CACHED_POSTINGS = 2 000 000` postings ≈ 64 MB,
con evicción por marca de agua. `FIND-906` arrastra +334 MiB sin atribuir: este
cambio aporta ~2 MB por 10 000 documentos y queda declarado.

### Verificación

- `cargo test -p vantadb --lib -- sdk::search` → **152/152** (149 previos + 3
  tests nuevos de la caché: lista caliente == fría, write invalida, delete
  invalida).
- `cargo test -p vantadb --test certified_delete -- --test-threads=12` →
  **17/17**.
- `cargo nextest run -p vantadb --profile audit --build-jobs 2` → verde.
- `node vantadb-node/bench/bench-abi.mjs --records 2000 --dim 384 --searches 200`
  → mide (números arriba).


## Impacto mapeado (Regla 0)

- **Leídos completos:** `src/sdk/search/lexical.rs` (la pata BM25),
  `src/sdk/search/page.rs` (embudo único `run_search_page`),
  `src/sdk/search/fusion.rs:1-270` (RRF + budget),
  `src/sdk/search/vector.rs:100-360` (pata HNSW),
  `src/sdk/search/mod.rs`, `src/sdk/search/hybrid.rs`,
  `src/cache_warmer.rs:100-180` (co-access),
  `src/storage/engine/get.rs:677-855` (`get_many`),
  `src/sdk/serialization/impl_text_index.rs:150-240` (stats),
  `src/text_index.rs:560-680` (layout de claves: `posting_prefix`,
  `doc_stats_prefix`), `src/backends/fjall_backend.rs:428-458` (scan),
  `vantadb-node/bench/bench-abi.mjs`, `evals/node_abi_search_probe.mjs`.
- **Referencias hacia dentro de `lexical_search`:** `mod.rs:269/322/345/446/497`
  y `hybrid.rs:34` (todas pasan `budget`, nunca `top_k` directo).
- **Referencias hacia dentro de `get_many`:** 23 callers; el único que le pasaba
  el *matching set* entero era `lexical_search` (y `sparse_memory_search`).
- **Referencias hacia fuera:** `engine.get_many` → `CacheWarmer::record_co_access`
  (cuadrático en el largo del lote) y `load_text_doc_stats` (una lectura puntual
  por documento).
- **Veredicto:** el cambio vive en `src/sdk/search/lexical.rs` y
  `src/sdk/search/sparse.rs` (zona propia). No toca `src/storage/**`,
  `src/cache_warmer.rs`, `src/text_index.rs` ni `src/sdk/serialization/**`.

### Pase 2 — impacto mapeado

- **Leídos completos:** `src/sdk/search/lexical.rs`,
  `src/storage/engine/cache.rs` (cachés de stats + generación de invalidación),
  `src/storage/engine/partition.rs` (los dos únicos caminos de escritura al
  backend), `src/backends/fjall_backend.rs:414-459` (`scan_prefix_iter` colecta
  bajo el lock), `src/sdk/serialization/impl_index.rs:160-255`
  (`apply_text_stats_cache_updates`, la disciplina de caché que ya existía),
  `src/sdk/serialization/impl_text_index.rs:140-230`, `src/text_index.rs`.
- **Referencias hacia dentro de lo tocado:** `engine.cache` es campo privado del
  motor, solo accedido desde `storage::engine` y `sdk`; los dos métodos de
  escritura (`write_backend_batch` / `put_to_partition`) tienen 23 callers, todos
  dentro del crate, ninguno afectado por el `Result` (sigue igual) ni por el
  orden (el bump va **después** del commit).
- **Referencias hacia fuera:** `write_backend_batch` → `cache.bump_text_index_generation`
  (contador atómico, sin lock) y `lexical_search` → `cache.cached_scored_postings`
  (read lock breve).
- **Invariantes que NO se tocan:** el guard de `sparse_index_schema` (`FIND-830`)
  y `ensure_text_index_query_ready` corren antes de todo; la
  `invalidation_generation` de `FIND-222` es otro contador y no se toca.
- **Veredicto:** el cambio vive en `src/sdk/search/lexical.rs` (pata léxica),
  `src/storage/engine/cache.rs` (estado de caché) y
  `src/storage/engine/partition.rs` (3 líneas de invalidación). No toca
  `src/text_index.rs` (el formato de postings queda igual), ni
  `src/sdk/serialization/**`, ni el camino de escritura de datos.

## Review (P2-01)

Tier: **Adversarial** (`src/sdk/**` + `src/storage/**`).

- **Mecánico:** `cargo fmt --check` sobre los archivos tocados ✅ ·
  `cargo clippy -p vantadb --lib --no-default-features --features
  fjall,memmap2,rayon -- -D warnings` ✅ (0 warnings) ·
  `cargo test -p vantadb --lib -- sdk::search` ✅ **152/152** (149 + 3) ·
  `cargo test -p vantadb --test certified_delete -- --test-threads=12` ✅ 17/17
  (D3/FIND-903 intacto) ·
  `cargo nextest run -p vantadb --profile audit --build-jobs 2` ✅
  · `node scripts/docs/check-links.mjs` + `check-docs.mjs` ✅.
- **Correctitud del contrato (pase 1):** los tres tests fijan el invariante
  (hidratación acotada por la ventana, no por el matching set), el llenado de la
  página pese a rechazos, y el orden determinista; el caso de cursor
  best-effort de `search_page` (que depende del desempate por key) sigue verde,
  lo que prueba que la expansión de empates preserva el orden público.
- **Correctitud del contrato (pase 2):** tres tests nuevos fijan que una lista
  caliente puntúa **idéntico** a una fría (mismo orden y mismos scores), que un
  `put` posterior aparece en la siguiente consulta, y que un `delete` desaparece
  — el último es el que prueba la invalidación, porque sin el bump la consulta
  seguiría viendo el corpus viejo.
- **Riesgo declarado:** la invalidación es **gruesa** (un write a cualquier
  namespace tira todas las listas). Con escritura y búsqueda intercaladas la
  caché casi no acierta: el costo vuelve al de antes (nunca peor: el rebuild es
  el camino de siempre más un `Arc`), y se paga memoria hasta la evicción. Un
  workload read-heavy (el del probe, y el de un agente que consulta memoria) es
  donde gana.
- **Veredicto:** **approve**. Las dos varas se cumplen sobre la mediana de 9
  corridas.

