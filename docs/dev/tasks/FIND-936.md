---
title: "FIND-936: la cache volatil no la llenaba nadie en lectura - 100 por ciento de reuso y -45 por ciento"
kind: task
status: active
description: "La escritura solo llena la cache con nodos Hot y un insert nace Cold, asi que en lectura pura no habia nada dentro. Medido el techo de reuso (2100 de 2100 hidrataciones ya vistas) se anadio el relleno en lectura con la valla de FIND-222: pata lexica 0,760 -> 0,417 ms emparejado, recall identico. Detalle en el cuerpo."
---

# FIND-936: quien debería llenar la caché, y con qué número

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-936`), hallazgo 2 de `FIND-932`
- **Origen:** sonda de `FIND-932` (commit `c28a6c6b4`) · **Ver:** `FIND-932`, `FIND-121`, `FIND-222`
- **Estado:** ✅ COMPLETED (2026-12-01)

## El diagnóstico que heredamos

La sonda de `FIND-932` imprimió `cache_hits=0` en **todas** las patas léxicas,
de forma consistente, y dejó escrito el precio: **126 µs por pata**
(payload 90 + backend batch 30 + cache lookup 5) frente a los ~5 µs de clonar
una entrada. La fila pedía tres cosas antes de escribir código: quién debería
llenarla, con qué clave y con qué invalidación.

## 1. Quién debería llenarla: la escritura ya lo intenta, y no puede

`cache_batch_hot_nodes` (batch) y el camino de `insert` (suelto) **sí** llenan la
caché volátil — pero solo con `NodeTier::Hot`, y para un nodo Cold hacen lo
contrario: `invalidate`, que es bump + `remove`. Y `UnifiedNode::new` nace
`tier: NodeTier::Cold` (`src/node/unified.rs`). Conclusión medida, no inferida:

- un registro recién escrito es **Cold**;
- Cold ⇒ el `insert` lo **borra** de la caché;
- el único otro llenador es `prefetch_related`, que solo cachea ids que el
  calentador de co-acceso ya vio juntos — en la primera consulta no hay nada
  que sugerir.

Así que en un workload de lectura pura la caché está vacía por construcción.
**No era un bug de acierto: era un llenador que no existe.**

## 2. Medir el techo antes de escribir el llenador

Antes de tocar nada se midió **cuánto reuso hay de verdad**, porque de eso
depende que un relleno pague. Se añadió al sondeo `FIND-932` un contador
`repeat_ids`: de los nodos que **esta** pata materializa, cuántos ya había
materializado una pata anterior. Se cuenta sobre el nodo *hidratado*, nunca
sobre el id *pedido*: la puerta de `FIND-932` tira 60 de cada 75 candidatos
**antes** de materializarlos, y un nodo que nunca se materializó nunca se pudo
cachear. Contarlo sobre el id pedido habría inflado el techo a un 100 % falso.

Y una trampa de banco que había que desactivar: `query_for` del arnés de
`FIND-929` tiene **periodo 4** — cuatro textos de consulta, repetidos ~120
veces por bloques × ventanas. Cualquier repetición medida ahí es el bucle del
propio arnés. Se añadió el modo `--distinct`: **80 consultas distintas**
`(sesión, componente, patrón)`, cada una **una sola vez**, por el camino de
producción (una pata léxica por consulta, `budget=40`).

Medido a 315 claves:

| | valor |
|---|---|
| consultas distintas | 80 (una pata cada una) |
| ids pedidos | 10 815 |
| hidrataciones | 2 415 (315 de ellas el calentón de índice) |
| de esas, ya hidratadas antes | **2 100 de 2 100** → **100 %** |

**Cada nodo que se materializa después del calentón ya se había materializado
antes.** El techo de un relleno en lectura no es «quizá»: es la totalidad.

Sensibilidad, porque un 100 % sobre un corpus que cabe entero en RAM invita a
desconfiar. A **3 150 claves** (10×): 20 430 ids pedidos, 3 150 hidrataciones,
**3 440 aciertos** — el 52 % de todas las materializaciones que haría el camino
caliente. Sigue pagando cuando el corpus ya no es diminuto.

Y una comprobación de que el mecanismo —no la latencia— es lo que se está
midiendo: con el relleno puesto, una corrida de 80 consultas deja
`hydrated=315` (sólo el calentón) y **`cache_hits=2 100`**, cero hidrataciones
después de la primera pasada. Ese contador no lo mueve la carga de la máquina.

## 3. El arreglo: una sola función, con la valla que ya existía

`CacheLayer::fill_materialized(generation, nodes)` en `cache.rs`, y **una** línea
de llamada en `get_many_where`. Nada más.

**Coste declarado en el camino de lectura.** Un `try_write` que **nunca bloquea**
(ERR-036): si hay contención el relleno se cae y lo único que pasa es que la
siguiente consulta paga un fallo. Un nodo que ya está en el mapa cuesta un
sondeo de hash, no un clon.

**Coste en el camino de escritura: cero.** No se toca `insert` ni `update`. Esto
es la respuesta a la pregunta 1 de la fila: el llenador va en lectura porque el
conjunto de lo que hay que cachear **solo se conoce después de leerlo**, y
porque hacerlo en escritura obligaría a cachear también los Cold — es decir, a
tener una segunda copia del almacén en RAM.

## 4. La invalidación: la clave NO lleva la generación, y por qué

La fila avisaba: «si la clave no incluye la generación del namespace, un write
deja entradas obsoletas y sirve datos viejos». Es correcto **si la escritura
olvida invalidar**. No es el caso: los cuatro caminos de escritura terminan
invalidando —`insert` Hot sobrescribe la entrada, `insert` Cold y `delete` y el
commit de `txn` llaman a `CacheLayer::invalidate` (bump + `remove` en una sola
sección crítica, `FIND-222`)—. Una entrada rellenada por un lector no sobrevive
a la escritura que la vuelve obsoleta, porque el `remove` no sabe ni le importa
quién la metió.

Lo que el relleno **sí** tenía que heredar es la carrera que el prefetch ya
resolvió en `FIND-222`: la generación se muestrea **antes** de materializar y se
re-comprueba bajo el candado; un bump en medio tira el relleno entero. Más
`or_insert` (nunca pisar una entrada que puede ser más nueva que lo leído). La
alternativa —meter el namespace o la generación en la clave— habría sido un
**segundo mecanismo para la misma garantía**, y el proyecto ya tiene ese
contrato y su test.

Cinco tests nuevos lo fijan en `cache.rs`: sirve al siguiente lector; se cae si
un escritor invalidó entre el muestreo y el relleno; no pisa una entrada
existente; **una escritura se lleva por delante lo que rellenó un lector**; y no
mete tombstones.

## 5. El fallo latente que destapó

`test_get_many_with_partial_cache_miss` falló con el relleno puesto, y no por el
relleno: `get_many` empujaba primero los aciertos de caché y después lo
materializado del backend, así que `get_many(&[1, 2])` devolvía `[2, 1]` cuando
1 estaba cacheado. Existía ya con los nodos Hot; simplemente **no se alcanzaba**
porque la caché estaba siempre vacía. Con el relleno pasó a ser el caso normal.

Se arregló en la raíz: los resultados caen en su índice de entrada
(`slots[i]`), de modo que el orden es el de `ids` y los no encontrados se
omiten. Es el contrato que el test ya declaraba. No se adaptó el test.

## Resultado

La máquina estaba cargada por otros procesos durante la tanda final (devin, node,
codex: 80 000 s de CPU acumulada), así que una latencia suelta no vale nada aquí.
Se midió **emparejado**: dos binarios, el de antes y el de después, alternando
corrida a corrida sobre el mismo corpus y el mismo almacén, para que el ruido
caiga igual en las dos mitades. Cinco pares:

| par | relleno ON (ms) | relleno OFF (ms) | Δ |
|---|---|---|---|
| 1 | 0,396 | 0,720 | −45,0 % |
| 2 | 0,417 | 0,740 | −43,6 % |
| 3 | 0,492 | 1,696 | −71,0 % |
| 4 | 0,364 | 0,760 | −52,1 % |
| 5 | 0,443 | 0,896 | −50,6 % |
| **mediana** | **0,417** | **0,760** | **−45,1 %** |

**Los cinco pares ganan; ninguno empata.** p50 de la pata léxica, 80 consultas
distintas sobre 315 claves.

| | antes | después | Δ |
|---|---|---|---|
| pata léxica p50 (`--distinct`, emparejado) | 0,760 ms | **0,417 ms** | **−45,1 %** |
| `cache_hits` por pata | **0** | **15 de 15** materializados | — |
| hidrataciones (80 consultas) | 2 415 | **315** | −87 % |
| híbrida p50 (arnés repetido, antes = `FIND-932`) | 1,266 ms | 0,599 ms | −52,7 % |
| pata léxica (arnés repetido, antes = `FIND-932`) | 0,380 ms | 0,093 ms | −75,5 % |
| canon `canonical_p99` p50 / p99 | — | 959,9 µs / 2,410 ms | — |
| canon `recall@10` | — | 0,9046 | — |
| recall (240 casos) | `09029e78e3467e6d` | **idéntico** | |
| `nextest` (lib) | 2 727 | **2 732** (+5 tests) | |

Las dos filas del arnés repetido van **marcadas**: el arnés repite 4 textos ~120
veces, así que ahí el relleno acierta casi siempre. Es el **techo del banco**, no
el de tráfico real; la fila que decide es `--distinct`.

`canonical_p99` se corrido entero (100k GloVe-100d): `insert_100k` 198–257 s por
iteración y la pata de búsqueda con `recall@10` 0,9046. **No hay un baseline
canónico previo publicado en `BENCHMARKS.md`** con el que comparar esos tres
números (el documento sólo cita `canonical_p99` como guardia de compilación), así
que esta corrida pasa a ser la referencia y no un delta. El camino de escritura
no cambió ni una línea: el diff no toca `insert.rs` ni `wal/`.

**La híbrida baja más de lo que baja la pata léxica** porque la pata vectorial
hidrata por el mismo `get_many` (`src/sdk/search/vector.rs`): un solo relleno
sirve a las dos.

## Lo que NO se hizo, y con qué número

- **No se cachean los Cold en escritura.** Convertiría el mapa volátil en una
  segunda copia del almacén; el techo de RAM/4 ya está en `cache_batch_hot_nodes`
  y el relleno lo respeta, parando en vez de disparar evicción desde lectura.
- **No se toca el decode de los 60 candidatos que la puerta tira** (~71 µs de
  los ~89 µs de payload que quedan por pata). Es `FIND-937` (payload/bitset) y
  está detrás de esta fila.
- **No se toca el co-acceso** (`FIND-935`, mismo `get.rs`).
- **No se hizo write-through.** No porque fuera caro, sino porque **no puede**:
  el id que hay que cachear solo se conoce tras leerlo.

## Lo que queda sobre la mesa

A 3 150 claves el relleno cachea el corpus entero y acierta el 52 %. Pasado el
techo de RAM/4 el relleno **deja de meter** (no expulsa), así que la cola del
corpus queda permanentemente fría: se paga un fallo por consulta en vez de una
política de víctimas. Si un banco grande muestra esa cola, la política de
evicción del relleno es la siguiente fila — con su número, no antes.

## Disco

Al empezar había **5,96 GB** libres (bajo el suelo de 10).
`pwsh dev-tools/target-cleanup.ps1 -AutoSafe -MinFreeGB 10` subió a **17,46 GB**.
La herramienta volvió a hacer su trabajo; `FIND-933` sigue siendo el que la
automatiza.
