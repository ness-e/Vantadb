---
title: "FIND-935: el co-access sale del camino de lectura - su unico productor sin cota, y su lector no lo alcanzaba"
kind: task
status: active
description: "get_many escribia n(n-1)/2 pares de co-acceso por lote: 200 ids = 19 900 pares = 2 832 us (debug). Su unico lector vive en get() de un id, no en get_many, y su eficacia no tenia telemetria. Medido: el calentador mueve el trabajo, no lo quita (served == hits) y cuesta 53-67 % mas. Se elimino la escritura; las dos patas de busqueda siguen alimentandolo acotado por top_k cuadrado."
---

# FIND-935: escribir en una lectura, sin cota y sin lector

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-935`)
- **Origen:** sonda de `FIND-932` (2026-12-01) · **Ver:** `FIND-932`, `FIND-936`
- **Estado:** ✅ COMPLETED (2026-12-01) — commit `2df5bbae9`

## La premisa: quién lo lee de verdad

```
suggest_warm_ids (único lector de la tabla) → 1: get.rs:641, dentro de prefetch_related
prefetch_related                          → 1: get.rs:604, dentro de get() de UN id con fallo de caché
CacheWarmer::metrics()                    → sólo los tests del módulo (#[allow(dead_code)])
```

⇒ **No es "nadie lo lee": sí hay lector, pero `get_many` nunca lo alcanza** — vive en otra forma de llamada. Y su eficacia **no tenía telemetría de producción**: el contador que la mediría sólo lo llama el módulo de tests.

Escritores de la tabla, los tres de producción:

| sitio | ids | cota |
|---|---|---|
`get.rs:927` | **todo el lote materializado** (rechazados y truncados incluidos) | **lote², sin cota** ← eliminado |
`sdk/search/lexical.rs:383` | tras `truncate(top_k)` | `top_k²` |
`sdk/search/vector.rs:254,608` | tras `truncate(top_k)` | `top_k²` |

**La señal semánticamente correcta —lo que se sirvió— ya la producen las dos patas, y acotada.** La de `get_many` era un superconjunto ruidoso sin cota.

## Medición

`record_co_access` aislado (debug, p50 de 40, estable en 3 corridas):

| n | pares | fresco µs |
|---|---|---|
15 | 105 | 8,9-19,8 |
75 | **2 775** | **370,0** |
200 | **19 900** | **2 832,8** |
400 | 79 800 | 12 170 |

`get_many(200 ids)` de punta a punta: **4 272,7 → 356,6 µs (−91,7 %)** en debug. En release, escalando la sonda de `FIND-932` (16,5 ns/par), 200 ids ≈ **330 µs**.

**Y el consumidor, medido:** prefetch ON 114 µs vs OFF 68 µs = **+66,8 %**, con `served == hits` en todas las muestras:

> **El calentador mueve el trabajo, no lo quita** — materializa por adelantado los mismos 58 nodos que luego sirve. Sólo gana si se lee un id y se abandonan sus socios.

## La decisión

**Sacarlo del camino de lectura** — no capar ni muestrear. Capar a `top_k = 40` seguiría costando ~100 µs para **una señal que esta llamada no lee**, y esa señal exacta, con esa cota exacta, ya la escribe otro productor mejor informado. Muestrear sería inventar una tasa sin consumidor que la justifique.

## Dos erratas de la fila, corregidas

1. Decía **75 ids → 5 625 pares**. El código hace `n(n-1)/2` = **2 775**; 5 625 = 75². La tabla medida lo afirma en el test.
2. Estimaba **~660 µs** para 200 ids; medidos **2 832,8 debug ≈ 330 µs release**: orden correcto, **2×** por encima.

## Verificación

| gate | resultado |
|---|---|
lote de 200 sin cuadrático | **4 272,7 → 356,6 µs**, y el test fija que `get_many` **no escribe ni un par** |
recall `sha256(key,score)` | **`09029e78e3467e6d`** idéntico (240 casos, extensión Python **recompilada** con `maturin develop`) |
`nextest --profile audit` | **3098 passed, 4 skipped, 0 failed** |

## Los dos fixtures que enseñaron lo mismo

1. **Norma cero**: `id 0` con `vec![0.0; 8]` → el índice rechaza por cosine.
2. **El caro**: las llamadas 2..4 de `get_many` volvían por la rama *all-hits* **antes** de `record_co_access`, así que la tabla nunca pasaba de `min_accesses = 3` y el test imprimía `prefetch_hits 0 -> 0` — habría "demostrado" que el calentador está muerto **sin haberlo alimentado nunca**. Es la trampa de `FIND-915`/`FIELD_NAMESPACE` otra vez. Arreglado con `cold_batches()` y un `assert` de precondición que falla si el sujeto no es alcanzable.

## Hueco declarado, con su fila

**No hay telemetría de producción de `prefetch_hits`**: hoy nadie puede ver si el calentador paga. Merece fila propia, no un parche lateral → `FIND-939`.
