---
title: "FIND-668: search_hybrid pagaba por candidato - el co-access O(n^2) alimentado con todo el matching set"
kind: task
status: in-progress
description: "Medido: la hibrida escalaba con el corpus porque lexical_search hidrataba TODO el matching set y se lo pasaba a get_many, que registra co-access cuadratico. Proyectar (doc_id, score) hasta llenar la ventana baja la pendiente de 1.99 a 0.95."
id: FIND-668
type: bug
---

# FIND-668 — `search_hybrid` es O(n) por candidato, no por `top_k`

- **Prioridad:** 🟠 Alta · **Origen:** auditoría 59 benchmarks 2026-11-22 (#47,#49,#50)
- **Creado:** 2026-11-22 · **Medición:** 2026-11-27 · **Arreglo:** 2026-11-29
- **Estado:** ⏳ IN PROGRESS — el mecanismo está corregido y medido; la vara de
  ratio (`hyb/vec ≤ 4×`) queda con delta declarado (ver §Vara).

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

## Vara

Fijada antes de medir: **`hyb/vec ≤ 4×` a 10 000** y **pendiente híbrida
≤ 1.2**.

| vara | antes | después | veredicto |
|---|---:|---:|---|
| `hyb/vec` a 10 000 | 1 271× | **14.6–15.7×** | ❌ **no alcanzada** (delta abajo) |
| pendiente log-log (2K→10K) | 1.99 | **0.67–0.91** | ✅ |

## Medición

`evals/node_abi_search_probe.mjs --sweep 500,2000,10000 --searches 20`, addon
N-API reconstruido desde este árbol (`npm run build`, release):

| registros | vector p50 | híbrida antes | híbrida después | ratio antes | ratio después |
|---:|---:|---:|---:|---:|---:|
| 500 | 1.288 ms | 21.897 ms | **5.558 ms** | 17.0× | **9.82×** |
| 2 000 | 0.736 ms | 80.891 ms | **9.452 ms** | 109.9× | **9.62×** |
| 10 000 | 1.559 ms | **1 982.179 ms** | **36.179 ms** | **1 271×** | **14.67×** |

(corrida registrada en `evals/results/node_abi_search_probe.json`, addon
reconstruido desde HEAD. Tres corridas del árbol corregido dan 14.58× / 14.67× /
15.71× a 10 000 — se reporta **14.6–15.7×**.)

Pendiente log-log 2 000 → 10 000 (×5 datos): híbrida **×3.83 → 0.83**;
vectorial ×2.5 → 0.57.

Desglose a 10 000 (sondas propias, mismo addon):

| sonda | antes | después |
|---|---:|---:|
| `search` sólo vector | 1.230 ms | 2.932 ms |
| `search` sólo texto, término en 1 documento | 0.112 ms | 0.141 ms |
| `search` sólo texto, término en los 10 000 (×2 términos) | 1 907.380 ms | **26.846 ms** |
| `search` híbrida | 1 911.639 ms | **26.952 ms** |

Arné oficial `vantadb-node/bench/bench-abi.mjs` (reparado, 2 000 × 384d × 200q):

| | antes (2026-09-07) | después (2026-11-29) |
| :--- | ---: | ---: |
| native `search_vector` p50 / p99 | 2.26 / 4.60 ms | 1.13 / 2.37 ms |
| native `search_hybrid` p50 / p99 | 115.07 / 290.98 ms | **12.90 / 15.45 ms** |
| WASM `search_hybrid` p50 | 180.18 ms | 94.36 ms (**artefacto viejo**) |

### Delta declarado (por qué no cierra `✅`)

A 10 000 registros con **ambos** términos del query matcheando **el corpus
entero** (Σdf = 2n = 20 000 postings), la híbrida queda en **14.6–15.7×** la
vectorial y la vara pide ≤ 4×. El residuo ya no es materialización: es el
**scan + decode de los postings** de la pata léxica, ~0,9 µs por posting
(medido plano respecto del tamaño del payload), más un scan de doc-stats por
namespace (~0,8 µs por documento).

Coste actual por componente a 10 000: 2 × ~9,4 ms (scan de postings) +
~8 ms (scan de doc-stats) + ~2,5 ms (HNSW) + fusión. Bajarlo exige que los
postings dejen de ser un `range` del backend — caché en RAM del índice de texto
o decoding sin copia —, que vive en `src/text_index.rs` / `src/storage/**`:
**dueño `vanta-engine`** (con `vanta-tuner` para el perfil). La columna WASM de
§16 tampoco se mueve hasta reconstruir `vantadb-wasm`.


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

## Review (P2-01)

Tier: **Adversarial** (`src/sdk/**`).

- **Mecánico:** `cargo fmt --all -- --check` ✅ ·
  `cargo clippy -p vantadb --lib` ✅ (0 warnings) ·
  `cargo test -p vantadb --lib -- sdk::search` ✅ 149/149 ·
  `cargo test -p vantadb --test certified_delete -- --test-threads=12` ✅ 17/17
  (D3/FIND-903 intacto) ·
  `cargo nextest run -p vantadb --profile audit --build-jobs 2` ✅ **3051/3051**
  · `node scripts/docs/check-links.mjs` + `check-docs.mjs` ✅ (gating clear).
- **Correctitud del contrato:** los tres tests nuevos fijan el invariante
  (hidratación acotada por la ventana, no por el matching set), el llenado de la
  página pese a rechazos, y el orden determinista; el caso de cursor
  best-effort de `search_page` (que depende del desempate por key) sigue verde,
  lo que prueba que la expansión de empates preserva el orden público.
- **Veredicto:** **approve** para lo entregado; la fila queda **PARCIAL** por la
  vara de ratio, no por el cambio.
