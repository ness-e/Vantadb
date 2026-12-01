---
title: "FIND-937: el bitset cubre el 100 por ciento de lo que escribe este build y el 0 por ciento de lo publicado"
kind: task
status: active
description: "Medida la cobertura antes de tocar la ruta: 120 de 120 nodos de este build llevan la proyeccion y cada bit es fiel a su campo, pero v0.9.0 no escribia ningun bit, asi que todo almacen publicado cae en el caso ausente. En caliente el payload son 0 us; en frio 84 us por pata con el 93,3 por ciento tirado. El cableado exige get_many_where y sdk/search, fuera de zona: se entrega la especificacion."
---

# FIND-937: cuánto del corpus lleva de verdad el bitset

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-937`), hallazgo 3 de `FIND-932`
- **Origen:** sonda de `FIND-932` (`c28a6c6b4`) · **Ver:** `FIND-932`, `FIND-936`, `FIND-935`, `FIND-915`
- **Estado:** ✅ COMPLETED (2026-12-01) — **medido y decidido: no paga hoy**. Sin cambio en la ruta de lectura.

## 1. La cobertura, que era el primer entregable

La fila pedía el número antes de tocar nada. Tres hechos, cada uno con su fuente:

| | valor | cómo se sabe |
|---|---|---|
| nodos escritos por **este** build con la proyección | **120 de 120 = 100 %** | `find937_written_nodes_carry_the_projection` (medido) |
| fidelidad bit ↔ campo | **cada `(key, value)` del metadato tiene su bit** | el mismo test, por campo |
| nodos escritos por **v0.9.0** con la proyección | **0 %** | `git grep set_bit v0.9.0 -- src/sdk/serialization` → vacío |

El tercer renglón es el que decide la fila. En `v0.9.0` (2026-10-20) el
enmascarado **ya existía en la consulta** (`src/sdk/search/lexical.rs` tenía sus
`metadata_hash_bit`) y **no existía en la escritura**: `serialization/mod.rs` no
tenía un solo `set_bit`. La proyección entró en `928df0970` (2026-10-31,
`v0.9.0-201`), **201 commits después del tag**. `metadata_hash_bit` y
`value_canonical_repr` están byte a byte iguales entre ese commit y `HEAD`.

Consecuencia, y es la que manda sobre cualquier optimización: **todo almacén
publicado tiene `bitset == 0` en cada nodo**, y todo almacén reabierto y
ampliado desde entonces es **mixto**. Un `matches_mask` estricto contra un nodo
así devuelve `false` aunque el nodo sí cumpla el filtro — el hit perdido que la
fila avisaba. El segundo test lo deja comprobado, no argumentado:
`find937_a_node_without_the_projection_is_indistinguishable_from_a_legacy_one`
inserta un nodo crudo (sin constructor), y el nodo **está en el namespace y no
matchea su propia máscara**.

**Regla que se deriva, y que la fila exige:** `bitset == 0` **no se puede
rechazar**. La puerta tiene que ser superconjunto, y el cero es su escapatoria.

## 2. La premisa, re-medida: el payload ya no está donde la fila decía

Aquí aparece una trampa de banco que costó una corrida entera descubrir. El arnés
`--distinct` **construye y consulta en el mismo proceso**, y la escritura (más el
`count` de vuelta del `fill`) deja el corpus entero en la caché volátil, con el
relleno de `FIND-936` metiendo lo que hidrata. Corre así:

```
ids=11025  cache_hits=2205  backend_ids=0  hydrated=0  payload_us=0   ← 80 patas
```

**Cero decode de payload en 11 025 candidatos.** No porque el gate lo evite: porque
el camino del backend **no se pisa nunca**. Se añadió `--no-fill` al arnés
(benchmarks/, zona de esta fila): consultar en un **proceso distinto** un almacén
que construyó otro. Nótese que la primera versión de ese modo volvía a falsear la
medida — llamaba a `db.count()`, y `count` hidrata todo lo que recorre, calentando
la caché otra vez. Es la lección de `FIND-915`/`FIELD_NAMESPACE` aplicada a mi
propio instrumento: **el fixture no llegaba al código que decía medir.**

## 3. El reparto en frío, que sí es el de la fila

Proceso nuevo, almacén de 330 claves, 80 patas léxicas distintas, sonda encendida:

| pieza | µs/pata | % de la pata (469 µs) |
|---|---|---|
| **decode del payload** | **84,3** | **18,0 %** |
| `get_many` entero (`fetch`) | 266,0 | 56,7 % |
| — caché (búsqueda) | 77,2 | 16,5 % |
| — backend (lectura) | 39,4 | 8,4 % |
| — vector + ensamblado + bookkeeping | 7,3 | 1,6 % |
| hidratación total (`hydrate`) | 367,4 | 78,3 % |
| `record_from_node` | 76,3 | 16,3 % |

Y el número que decide: de **4 725** lecturas de payload, el gate relacional
materializa 315 y **tira 4 410 — el 93,3 % del decode es trabajo perdido**. La
fila decía 90 µs; medido aquí, 84.

## 4. Decisión: no paga hoy, y el motivo es de zona, no de matemática

Si se rechazara antes del decode, el ahorro sería:

- 4 410 de 4 725 payloads evitados (el bitset caza ~63/64 de lo que el gate
  relacional tira: un solo bit de colisión por `session_id`),
- **~78 µs por pata**: **−21 % de la hidratación** (367 µs) y **−16,6 % de la pata**
  (469 µs), a costa de una comparación `u128` por candidato.

Pero la puerta **no se puede cablear desde esta fila**: la máscara tiene que
llegar a `get_many_where` desde `src/sdk/search/lexical.rs`, y tanto la puerta de
`FIND-932` como `src/sdk/search/**` están excluidos por el enunciado. Implementar
la mitad (el parámetro en `get.rs`) sin la otra mitad (el llamador) habría dejado
un `#[allow(dead_code)]` y un flag sin usar — exactamente el tipo de cambio que
esta semana costó dos carriles. **Se para y se entrega la especificación.**

Para quien la implemente, con el número ya puesto:

1. `get_many_where(ids, mask: u128, gate)`; `get_many` pasa `0` (sin máscara).
2. En el bucle del backend, leer `hnsw.node_view` + `vstore.read_header` **antes**
   del payload (ya se leen, sólo hay que adelantarlos; el guard se mantiene igual
   de largo que hoy).
3. Rechazar sólo si `mask != 0 && header.bitset != 0 && (header.bitset & mask) != mask`.
   El cero **nunca** rechaza.
4. La máscara sale de `bitset_from_filters(namespace, filters).to_u128()`, una vez
   por pata — la misma autoridad que ya usa la pata vectorial en `InFilter`.

Y una advertencia que el §1 obliga a escribir: contra un almacén **publicado**
esa puerta no rechaza nada (todos los bits están a cero), así que el ahorro sólo
existe para datos escritos desde `928df0970`. **No es un cambio neutro: es un
cambio que hoy vale cero y mañana vale 78 µs**, y sólo si se respeta el cero.

## 5. Recall

**No se tocó una línea que compile en la librería**: el cambio son dos tests
(`#[cfg(test)]`) y un modo del arnés (`benchmarks/`, que no es parte del crate
publicado). El digest de recall no puede moverse, y no se re-midió con
`maturin develop` a propósito: el árbol lleva los cambios **sin commitear de otro
carril** (`src/cache_warmer.rs`, `src/metrics/core/**`), así que una medida de la
extensión Python habría medido su árbol, no el mío. Comprobación mecánica
disponible: las cuatro corridas del arnés de hoy —tres builds distintos, en
caliente y en frío— devolvieron **2 205 hits** cada una.

## 6. Lo que deja la fila

- `--no-fill` y `--keep` en `benchmarks/find929_fusion_breakdown.rs`: medir la
  lectura **fría** sin que el propio arnés caliente la caché. Sin esto, cualquier
  fila futura que mida el camino del backend medirá cero y creerá que ganó.
- `src/storage/engine/tests/find937_bitset_coverage.rs`: la cobertura como número
  reproducible y la trampa del nodo sin proyección fijada por test.

## 7. Disco

Al empezar había **3,09 GB** libres (muy por debajo del suelo de 10).
`dev-tools/target-cleanup.ps1 -AutoSafe -MinFreeGB 10` dejó **14,39 GB**.
