---
title: "FIND-121: instrumento para el hit-rate de la cache de postings"
kind: task
status: in-progress
description: "La cache de postings puntuados declaro un techo ('un write invalida todas las listas, la cache casi no acierta') que nadie medía. Ahora hay tres contadores y un workload que mide el ratio."
id: FIND-121
---

# FIND-121 — la caché sin métricas

## Metadata

- **Estado:** ⏳ IN PROGRESS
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

## Lo que queda abierto (la fila NO se cierra)

- Slices 2-3 de la fila: cache de recall (`query+top_k+filters`, con
  invalidación por namespace) y proxy-context.
- **Snapshot de API pública:** los 3 campos nuevos son API pública
  (`OperationalMetricsSnapshot`), así que `tests/api/public-api.txt` necesita
  regenerarse con nightly:
  `$env:VANTADB_PUBLIC_API_UPDATE="1"; cargo nextest run -p vantadb --test public_api --run-ignored ignored-only`.
  **No se regeneró en este commit a propósito:** el fichero lo tiene abierto
  otro carril (`NodeVector` de `FIND-598`, 16 líneas ya en el worktree) y una
  regeneración global habría horneado su API sin commitear en este HEAD. El job
  `public-api-snapshot` de CI es quien lo cierra; el test local está `ignored`.
- Series Prometheus para los 3 contadores (cuando haya consumidor).
- El ratio medido es de laboratorio (workload sintético sobre `CacheLayer`);
  medirlo con tráfico real de hooks sigue pendiente, como la fila pedía.

## Review

Tier **Adversarial** por path (`src/storage/**` — tabla de risk-tier de
`prompts/task.md`): requiere veredicto de agente distinto. Cambio aditivo:
3 contadores, un bump ya existente y una lectura ya existente; ni una rama
nueva en la ruta de datos.

Verificación: `docs/dev/tasks/PARCIALES-verificacion-A.md` (contexto previo).
