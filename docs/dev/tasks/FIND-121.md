---
title: "FIND-121: instrumento para el hit-rate de la cache de postings"
kind: task
status: in-progress
description: "La cache de postings puntuados declaro un techo ('un write invalida todas las listas, la cache casi no acierta') que nadie medía. Ahora hay tres contadores y un workload que mide el ratio."
id: FIND-121
---

# FIND-121 — la caché sin métricas

## Metadata

- **Estado:** ✅ COMPLETED (2026-12-01) — **no se implementa, y está medido**: repeat rate 1/50 (0,020), hit-rate efectivo con invalidación 0/50 = 0,000, contra un ahorro de ~6,7 s por acierto. Los slices 2-3 (recall-cache, proxy-context) se cierran con ese número; el slice 3 queda con su propia clave y su propio número si algún día se mide.
- **Tipo:** feature (observabilidad) — slice de una fila PARCIAL
- **Zona:** `src/storage/engine/cache.rs`, `src/metrics/core/mod.rs`

## La fila manda

`FIND-121` («Cache de embeddings/resultados con TTL») está en **PARCIAL-REAL**
desde el 2026-11-27: el slice 1 (`embed-cache`) lo entregó `FIND-706`, y quedan
los slices 2-3 (cache de recall por `query+top_k+filters` y proxy-context).

**Esta iteración NO cierra la fila.** Hace la parte que la fila pide en su
propio texto — *«medir hit-rate en tráfico»* — sobre el caso concreto que hoy
tiene un techo declarado y ningún instrumento: la caché de postings ya
puntuados que entró con `FIND-668` (`d0d8847a9`) en
`src/storage/engine/cache.rs`.

## El techo sin instrumento

Cita textual de la caché (`cache.rs:44-51` al abrir):

> *«la invalidación es gruesa (un write a cualquier namespace tira todas las
> listas; en un workload escritura+lectura intercalada la caché casi no acierta
> y el coste vuelve al de antes, nunca peor)»*

Eso es un número sin medir. La fila pide métricas de caché; el ratio de esta
caché decide si sirve o no.

## Spec

| Decisión | Elección | Por qué |
|---|---|---|
| Qué se mide | `hits`, `misses`, `invalidations` de la caché de postings | `hits/(hits+misses)` es el ratio del techo declarado; `invalidations` cuenta cuántos writes tiran las listas en un workload mixto |
| Dónde se cuenta | En la propia caché (`cached_scored_postings`, `bump_text_index_generation`) | Única zona permitida: `src/sdk/search/lexical.rs` (los call sites) es zona prohibida de este carril |
| Qué cuenta como miss | «ausente» **y** «presente con generación vieja» | Para la query son lo mismo: hay que reconstruir la lista. Separarlos pediría una tercera cifra que nadie pidió |
| Términos por encima de `MAX_CACHEABLE_POSTING_LIST` | Cuentan como miss permanente | No se cachean nunca; es el comportamiento real, y esconderlo inflaría el ratio |
| Superficie | 3 campos en `OperationalMetricsSnapshot` + 3 `record_*` | Es la superficie de introspección que ya existe (`text_*`); **no** se tocan los tipos del SDK (otro contrato, y fuera de zona) |
| Prometheus | No se registran series | `ponytail:` el snapshot ya hace la cifra legible y verificable; una serie `vanta_*` se añade cuando un dashboard la consuma |

## Steps

1. ✅ RED (medido): el test del workload no compila —
   `error[E0609]: no field text_postings_cache_hits on type OperationalMetricsSnapshot`.
   Eso **es** la premisa: el instrumento no existe.
2. ✅ `metrics/core/mod.rs`: `TEXT_POSTINGS_CACHE_{HITS,MISSES,INVALIDATIONS}_TOTAL`
   + `record_text_postings_cache_probe(hit)` +
   `record_text_postings_cache_invalidation()` + carga en el snapshot.
3. ✅ `metrics/core/snapshot.rs`: 3 campos documentados.
4. ✅ `cache.rs`: instrumentados el probe (hit/miss) y el bump de generación.
5. ✅ Tests: el workload (abajo) y el wiring de los contadores al snapshot.

## La medición

`postings_cache_hit_rate_under_write_read_interleaving` — 3 términos,
lectura-escritura-lectura, luego un write de namespace:

```
9 probes = 3 misses (frío) + 3 hits (caliente) + 3 misses (rancios tras el bump)
hits=3  misses=6  invalidations=1      hit-rate = 1/3 = 0,333
```

Es decir: **una caché que acierta dos de cada tres lecturas mientras no se
escriba, y vuelve a cero con cada write**. El techo declarado queda medido y
pasa a ser una cifra citable en vez de una frase.

## Verificación

```
cargo test -p vantadb --lib -- storage::engine::cache metrics
  → 81 passed
cargo nextest run -p vantadb --profile audit --build-jobs 2
  → verde (ver RESULTADO del cierre)
cargo test -p vantadb --test certified_delete -- --test-threads=12
  → 17/17 (el motor no se toca)
```

## La medición de slice 2 (2026-12-01): ¿alguien repite la consulta?

Slice 2 prescribe cachear recall por `(query, top_k, filters, namespace)`. Antes
de escribirla hay que responder si el tráfico repite la misma clave: una caché
de recall devuelve resultados **posiblemente obsoletos**, así que es una
decisión de corrección antes que de rendimiento.

Instrumento: `benchmarks/find121_recall_repeat_probe.py` (`--selftest` verifica
el conteo; sin corpus no inventa workload, sale con código 2).

### 1. Tasa de repetición — 1/50 = 0,02

Corpus: `~/.local/state/opencode/prompt-history.jsonl`, **50 prompts reales**
tipeados en sesiones reales de esta máquina. Cada prompt es exactamente una
llamada `memory_recall({query, scope:"agent", top_k:5})`, que es lo que hace el
plugin en el hook de model-request (`vanta-memory-capture.ts:555-584`).
`top_k` y `scope` son constantes del plugin, así que la clave varía sólo con el
texto — la tasa de repetición de claves es la tasa de repetición de textos.

```
queries 50 · distinct keys 49 · repeats 1 · repeat rate 0,020
```

La única repetición es `"Procede "`, y aparece **7 turnos** después de la
primera.

### 2. Ventana de validez — 100 % de las repeticiones caen tras una escritura

El plugin postea el intercambio cerrado en `session.idle`
(`vanta-memory-capture.ts:723-733`), que dispara una vez por intercambio,
*después* del recall de ese intercambio. Entre dos recalls consecutivos hay
siempre **al menos una escritura**. La repetición medida tiene **7** en medio.

Con invalidación por generación, la única repetición del corpus queda
invalidada antes de poder acertar:

```
hit-rate efectivo bajo invalidación por generación = 0/50 = 0,000
```

### 3. Coste de la consulta que se ahorraría

| Ruta | p50 | p95 | max | n | Fuente |
|---|---|---|---|---|---|
| `memory_recall` in-process (lo que ahorraría un acierto) | 6,69 s | 22,79 s | 23,61 s | 23 | Live (MCP warm, store `~/.vantadb`) |
| `memory_recall` cold-spawn (lo que paga el hook hoy) | 7,81 s | — | 9,13 s | 5 | Live (`vanta-cli mcp-call`, release) |

**Contaminación declarada:** medido con la máquina al **79 % de carga** (12
cores lógicos; otros carriles con Devin/codex/node activos). Son **cotas
superiores**, no un baseline limpio. El número de repetición no está afectado:
es una propiedad del corpus, no un tiempo.

Desglose medido en el mismo proceso: `capabilities` 60 ms · `memory_search`
11 ms · `memory_list` 31 ms · `embed_texts` 3,7 s · `memory_recall` 23,6 s.
La búsqueda que `memory_recall` envuelve cuesta **11 ms**; el sobre que la
envuelve cuesta **~2000×** eso. Cuánto de ese sobre es embedding de query
(~3,7 s, medido aparte) y cuánto persona/scenes/profile **no está aislado** en
esta medición. Y la misma query repetida cuesta lo mismo (10,8 s y 13,4 s;
23,6 s y 22,8 s).

### Steps de este carril

1. ✅ Corpus real identificado: `~/.local/state/opencode/prompt-history.jsonl`
   (50 prompts de sesiones reales), con la razón por la que cada prompt es una
   llamada `memory_recall`.
2. ✅ `benchmarks/find121_recall_repeat_probe.py` con `--selftest` (el selftest
   cazó que la truncación vivía en el loader y no en la clave: dos prompts que
   difieren sólo pasado `MAX_TURN_CHARS` son la misma clave para el motor).
3. ✅ Tasa de repetición y ventana tras escritura medidas.
4. ✅ Coste p50/p95/max de la ruta de recall medido, con la contaminación
   declarada. Veredicto escrito con el número.

### Veredicto: **no se implementa**

La tasa de repetición es **0,02**, y bajo la invalidación que la fila pide el
hit-rate efectivo es **0**. Un acierto valdría ~6,7 s p50, pero a 0 aciertos
ahorra 0 y añade un camino donde una respuesta obsoleta es posible. La fila se
cierra con este número, no con código.

Tres hechos estructurales que refuerzan la decisión, y que la fila no tenía
medidos:

1. **La invalidación por namespace que la fila pide no existe.**
   `bump_text_index_generation` no es un idioma por namespace: es **un**
   `AtomicU64` de motor (`cache.rs:96`, `:155-168`), bumpeado por **cualquier**
   escritura a `TextIndex` en **cualquier** namespace
   (`partition.rs:25-27`, `:42-51`). Una generación por namespace sería
   infraestructura nueva, no reutilización de `FIND-668`.
2. **El hook ya deduplica en proceso.** El plugin cachea
   `sessionID+userText` (`vanta-memory-capture.ts:461`, `:565-577`), así que
   varios model-requests del mismo turno nunca llegan dos veces al motor.
3. **Cada llamada del hook es un proceso nuevo** (`spawn` por `mcp-call`,
   `vanta-memory-capture.ts:321-367`, `:394-422`): una caché in-process nace
   vacía en cada llamada. Sólo acierta cuando el CLI cae al proxy de un server
   vivo (observado: `proxy mode → http://127.0.0.1:51841`), y aun así el techo
   es la tasa de repetición de arriba.

### Dos hallazgos adyacentes, de otra fila (no se tocan aquí)

1. **El sobre de recall domina el coste, no la búsqueda.** `memory_search`
   11 ms contra `memory_recall` 23,6 s sobre el mismo store: el coste está en
   el sobre (embedding de query + persona / scenes / profile), no en
   BM25+HNSW+RRF. Es un defecto de rendimiento propio, con su propia medición
   pendiente (el reparto interno no está aislado aquí).
2. **La caché de embeddings de `FIND-706` no acierta en esta ruta.** El mismo
   texto embebido tres veces seguidas: 3781 ms, 7566 ms, 3670 ms. Si esa caché
   funcionara, el coste que una caché de recall intentaría ahorrar ya estaría
   pagado una sola vez — y la pregunta de esta fila sería distinta.

## Lo que queda abierto (la fila NO se cierra)

- **Slice 3 de la fila (proxy-context):** clave distinta, no cubierto por esta
  medición. Slice 2 queda cerrado por la medición de arriba.
- **Snapshot de API pública:** los 3 campos nuevos son API pública
  (`OperationalMetricsSnapshot`), así que `tests/api/public-api.txt` necesita
  regenerarse con nightly:
  `$env:VANTADB_PUBLIC_API_UPDATE="1"; cargo nextest run -p vantadb --test public_api --run-ignored ignored-only`.
  **No se regeneró en este commit a propósito:** el fichero lo tiene abierto
  otro carril (`NodeVector` de `FIND-598`, 16 líneas ya en el worktree) y una
  regeneración global habría horneado su API sin commitear en este HEAD. El job
  `public-api-snapshot` de CI es quien lo cierra; el test local está `ignored`.
- Series Prometheus para los 3 contadores (cuando haya consumidor).
- El ratio de la caché de postings sigue siendo de laboratorio (workload
  sintético sobre `CacheLayer`); su medición con tráfico real de hooks no la
  cubre este instrumento, que mide la clave de recall.

## Review

Tier **Adversarial** por path (`src/storage/**` — tabla de risk-tier de
`prompts/task.md`): requiere veredicto de agente distinto. Cambio aditivo:
3 contadores, un bump ya existente y una lectura ya existente; ni una rama
nueva en la ruta de datos.

Verificación: `docs/dev/tasks/PARCIALES-verificacion-A.md` (contexto previo).
