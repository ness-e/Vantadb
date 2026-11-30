---
title: "FIND-915: el cap de cardinalidad puede apagar la puerta de FIND-906"
kind: task
status: completed
description: "cap_cardinality expulsa el campo con menos valores distintos al pasar MAX_CARDINALITY_PAIRS=10_000 pares; FIELD_NAMESPACE tiene uno, así que cae primero y la puerta de FIND-906 se cierra. Arreglo: la puerta deja de leer cardinality_stats y cuenta los ids de (namespace, campo, valor) en el índice derivado que el propio sondeo usa, con salida temprana acotada."
---

# FIND-915: el cap de cardinalidad puede apagar la puerta de FIND-906

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-915`)
- **Origen:** review de `FIND-906` (2026-11-30) — **Ver:** `FIND-906`, `FIND-916`
- **Esfuerzo:** 2-4 h · **Prioridad:** 🟠 Alta
- **Estado:** ✅ COMPLETED

## Premisa

La fila afirma: «`cap_cardinality` expulsa `FIELD_NAMESPACE` cuando el store supera
~10 000 pares ⇒ por encima de ese tamaño la puerta se queda cerrada siempre y el
beneficio (169× a 10 000 claves) desaparece justo cuando más se necesita».

Verificación en dos partes, porque la fila mezcla dos unidades:

1. **¿La puerta está abierta a 10 000 claves hoy?** `evals/search_scaling_probe.py
   --sizes 500 2000 10000` (pyd `7930854E`, el «HEAD+cambio» de FIND-906) →
   p50 **7.32 / 7.24 / 12.31 ms**, exponente **0.177**. La puerta **sí** está
   abierta a 10 000 claves con la forma de registro de la sonda.
2. **¿Cuándo dispara el cap?** El cap cuenta **pares (campo, valor)**, no claves, y
   `bump_val_map` corta cada campo en 100 valores distintos ⇒ el total está acotado
   por `100 × nº de campos`. Cruzar 10 000 pares **exige >100 campos distintos**, no
   10 000 claves: con la forma de registro de la sonda (~10 campos) el store tiene
   ~1 200 pares a cualquier tamaño. El delta del cierre de `FIND-906` (§6.1) ya lo
   decía: «el `evals` a 10 000 claves no lo ve porque tiene ~100 pares totales».

⇒ **La afirmación «por encima de ~10 000 claves» es falsa; el defecto es real pero
el disparador es el ancho del registro.** Se mide con `tmp_cap_probe`
(`src/cost_estimator.rs`, 2 000 nodos × 110 campos): total de pares, presencia de
`FIELD_NAMESPACE` y de `session_id` después de la expulsión.

## Reparto / evidencia

`evals/find915_cap_probe.py` — misma consulta que la sonda oficial (híbrida,
`filters={"session_id":"s1"}`, `top_k=10`, `exclude_superseded=True`), mismo tamaño
de corpus, tres formas de registro:

| layout | campos | pares ≈ | 2 000 claves p50 | 10 000 claves p50 |
|---|---|---|---|---|
| `narrow` | 2 | ~400 | 8.28 ms | 46.89 ms |
| `wide_under` | 80 | ~8 400 | 21.98 ms | 34.26 ms |
| `wide_over` | 110 | ~11 400 | 54.92 ms | 31.85 ms |

A 10 000 claves las tres formas cuestan lo mismo (31-47 ms, sin separación
sistemática): el cap **no** está cerrando la puerta en ese tamaño — confirma la
parte 1 de la premisa y desmiente la atribución «a 10 000 claves».

A 2 000 claves `wide_over` cuesta 2.5× `wide_under`, pero eso **no se atribuye al
cap**: la forma del registro también cambia el coste de hidratación, que es
justamente el término que la puerta evita o paga. La atribución mecánica la da la
prueba en Rust sobre `cardinality_stats`, no la latencia.

**Antes de tocar nada:** la puerta no puede depender de un mapa que (a) el cap
puede vaciar y (b) no tiene dimensión de namespace.

## Contrato

La puerta del sondeo deja de leer `cardinality_stats` y pasa a **contar ids** de
`(namespace, campo, valor)` en el índice derivado (`BackendPartition::PayloadIndex`)
— la misma fuente de la que parte `records_for_namespace` — con **salida temprana**
acotada al mínimo que satisface las dos cotas de la conmutación.

- Namespace-scoped por construcción (el prefijo lleva el namespace).
- Inmune al cap (no es `cardinality_stats`).
- Coste acotado: `≤ max(top_k.max(32)×4, ⌈0.005×node_count⌉) + 1` entradas; a 10 000
  nodos son **129** entradas de índice, sin hidratar ni ordenar.
- El sub-recuerdo solo puede **cerrar** la puerta (conservador); el sobre-recuerdo
  queda declarado y absorbido por el margen 4× existente.

**Alternativa descartada:** no expulsar nunca `FIELD_NAMESPACE` en el cap. Exige
tocar la misma política en **tres** sitios fuera de esta zona
(`storage/engine/insert.rs:40`, `delete.rs:100,235`, `stats.rs:257`) y deja intacto
el defecto de fondo — un mapa sin dimensión de namespace sigue sin poder probar la
población de un namespace (`FIND-916`).

## Resultado (medido)

`evals/find915_cap_probe.py` — mismo corpus, misma consulta, control `nofilter` en la
misma base (el delta aísla lo que añade el filtro):

| layout | campos | pares | p50 con filtro ANTES | p50 con filtro DESPUÉS | Δ |
|---|---|---|---|---|---|
| `narrow` | 2 | ~400 | 8.72 ms | 8.27 ms | −5 % |
| `wide_under` | 80 | ~8 400 | 18.80 ms | 10.05 ms | −47 % |
| `wide_over` | 110 | ~11 400 | **2 590.23 ms** | **11.36 ms** | **−99.6 % (228×)** |

`wide_over / wide_under` = **137.8× → 1.13×**: con el cap actuando, la puerta ya no se
cierra. La forma ancha no cuesta más que la estrecha porque el término que dominaba era
la hidratación del sondeo, no el ancho del registro.

`evals/search_scaling_probe.py --sizes 500 2000 10000` (contrato):

| n_keys | p50 antes | p50 después | p95 después | p99 después |
|---|---|---|---|---|
| 500 | 7.321 ms | 2.149 ms | 3.218 | 3.792 |
| 2 000 | 7.243 ms | 2.000 ms | 4.062 | 6.503 |
| 10 000 | **12.305 ms** | **8.678 ms** | 12.593 | 27.360 |

Exponente log-log **0.177 → 0.478**. Los absolutos bajan en los tres tamaños; el
exponente sube porque 500/2 000 caen más que 10 000 (2.1/2.0/8.7 ms: con esos valores el
ajuste está dominado por el ruido, no por una pendiente). El contrato pedía «p50 a 10 000
en el orden de 10 ms»: **8.678 ms**.

Recall: `evals/find906_equivalence_probe.py` → `sha256 = 09029e78e3467e6d`, **idéntico**
al baseline de `FIND-906` (240 casos, uno y dos namespaces).

## Verificación (mecánica, al cerrar)

```
cargo test -p vantadb --lib -- index cost_estimator          → 406 passed, 0 failed (2 ignored)
cargo test -p vantadb --lib -- cost_estimator                 → 14 passed, 4 corridas seguidas verdes
cargo test -p vantadb --lib -- cap_cardinality                → 3 passed, 3 corridas seguidas verdes
cargo test -p vantadb --lib -- sdk::search::vector::tests     → 9 passed (incluye los 2 de FIND-916)
cargo nextest run -p vantadb --profile audit --build-jobs 2   → ver RESULTADO
cargo test -p vantadb --test certified_delete -- --test-threads=12 → 17 passed
RUSTDOCFLAGS="-D warnings" cargo doc -p vantadb --no-deps --lib → exit 0
cargo clippy -p vantadb --lib --tests -- -D warnings          → exit 0
cargo fmt -p vantadb -- src/cost_estimator.rs src/sdk/search/vector.rs --check → OK
```

## Flaky cazado y causa arreglada (mismo cierre)

`f915_the_cap_evicts_the_namespace_and_the_filter_field` pasó 3 corridas y falló la
4ª en el mismo binario. Dos causas:

1. **El fixture no insertaba `FIELD_NAMESPACE`**: `node_with_color` solo pone `color`,
   así que la primera aserción pasaba sobre un mapa que nunca tuvo el campo. Ahora el
   fixture lo escribe, como un registro de memoria real.
2. **El desempate del cap era el orden de iteración de un `HashMap`**: con
   `__vanta_namespace`, `color` y `session_id` empatados a 1 valor, `min_by_key` elegía
   distinto en cada proceso. La política pasa a **un solo dueño**
   (`cache::cap_cardinality_pairs`, desempate `(len, nombre)`) y los cuatro call sites
   delegan (insert, los dos de delete, el rebuild de arranque).

**Efecto lateral medido, no buscado:** con el desempate estable, `__vanta_namespace` es
el mínimo alfabético y el cap expulsa **un campo por insert** mientras el siguiente
insert lo vuelve a sembrar ⇒ absorbe todas las rondas y el campo del filtro
(`session_id`) ya no se pierde. La aserción se ajustó a ese estado estacionario, que es
determinista, con la razón escrita en el test.


