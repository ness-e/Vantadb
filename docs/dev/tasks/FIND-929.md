---
title: "FIND-929: el ensamblado lexico+RRF es el 46 por ciento de la consulta hibrida"
kind: task
status: active
description: "Aislado por FIND-917 cuando su vara <=2x no se alcanzaba: a 315 claves la consulta son 1,74 ms. Re-medido tras FIND-932, el residuo (RRF + ensamblado) es 3,7-7,8 por ciento: la pata lexica baja a 21-22, la vectorial sube a 71-75, y la fila se cierra con el numero nuevo."
---

# FIND-929: la fusión es casi la mitad de la consulta

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-929`)
- **Origen:** carril de `FIND-917` (2026-12-01) · **Ver:** `FIND-917`, `FIND-906`
- **Estado:** ✅ COMPLETED (2026-12-01) — re-medido tras `FIND-932`; el residuo no justifica la fila

## El reparto que la destapó

`FIND-917` bajó el soak de **15,7× a ~4,5×** (ventana ANN particionada, recall idéntico) y **no llegó a su vara ≤2×**. Al ir a buscar el resto:

| a 315 claves | ms |
|---|---|
consulta completa | **1,74** |
ensamblado **léxico + RRF** | **0,80** → **46 %** |
ruta del sondeo (ya inocua) | +0,040 (antes +5,853) |

⇒ el residuo ya no está en la **recuperación**: está en la **fusión**. Y la fusión es camino caliente de **toda** consulta híbrida, no sólo de las filtradas.

## El contrato

1. **Repartir el ensamblado**, con una sonda que mueva una pieza por vez: cuántas listas entran, cuánto cuesta el RRF **por candidato**, y si el léxico recorre el namespace entero para un prefijo.
2. **Que el reparto sume.** Un reparto que no cuadra no es un reparto (`FIND-906`).
3. **Decidir con el número.** Y si el arreglo toca el orden de fusión, el recall no puede moverse: el observable es **sha256 de `(key, score)` = `09029e78e3467e6d`**.

## Lo que NO se puede hacer

- Bajar el margen 4× del sondeo "para que `FIND-917` pase": ese margen existe porque la puerta se salta el sondeo cuando las stats miden **esa** población. `FIND-917` ya lo respetó y se quedó PARCIAL en vez de forzarlo; esta fila tampoco lo toca.
- Cambiar el orden de fusión sin medir el recall: RRF ordena, y un empate movido cambia resultados.

## Verificación

La consulta a 315 claves baja de 1,74 ms **sin mover el recall**, y el reparto por pieza suma el total con tolerancia declarada.

## Reparto (2026-12-01) — el efecto es real, el mecanismo no es la fusión

Instrumento **versionado**: `benchmarks/find929_fusion_breakdown.rs` (example del crate,
registrado en `Cargo.toml`), API pública, `--selftest` sin store. Corpus con la forma del
soak (300 turnos → **315 claves**, 5 sesiones rotativas, supersede cada 20, 384d) sobre
backend Fjall en temp, igual que `evals/soak_test.py`. Cada pieza se mueve **sola**: la
pata léxica y la vectorial se miden con la **misma llamada y los mismos argumentos** que
la híbrida les hace (`budget = hybrid_candidate_budget(10) = 40`), apagando la otra pata
en la misma request.

```
cargo run --release --example find929_fusion_breakdown -- --turns 300 --queries 40 --repeats 3
```

### 1. El reparto suma (3 corridas, p50 ms)

| pieza | run 1 | run 2 | run 3 | % | qué es |
|---|---|---|---|---|---|
| **híbrida** (lo que mide la fila) | **1,357** | **1,402** | **1,354** | 100 | las dos patas + RRF + página |
| pata léxica (`budget=40`) | 0,536 | 0,548 | 0,526 | **39 %** | `lexical_search(ns, text, filters, 40)` · devuelve **15 de 40** |
| pata vectorial (`budget=40`) | 0,791 | 0,796 | 0,765 | **57 %** | `vector_memory_search(ns, qv, filters, 40)` |
| suma de patas | 1,327 | 1,344 | 1,291 | 96-98 % | |
| **residuo** (RRF + ensamblado de página) | 0,029 | 0,058 | 0,063 | **2-5 %** | `run_search_page` |

**Suma**: el residuo queda por debajo del 5 % del total en las tres corridas. El reparto
no necesita tolerancia más ancha que esa.

### 2. El RRF, medido directo (no por resta)

Un instrumento temporal en `src/sdk/search/mod.rs` (build release, **borrado antes del
commit**) cronometró la llamada a `fuse_rrf_impl_weighted` sobre las listas reales,
94 consultas híbridas de 43 candidatos fusionados:

```
F929RRF lex=15 vec=40 fused=43 rrf_us=...      p50 = 33 us   max = 68 us
```

⇒ **0,77 µs por candidato fusionado**, **2,0 % de la consulta**. La fusión no es el
residuo: es ruido de redondeo frente a las dos hidrataciones.

### 3. El léxico **no** recorre el namespace por prefijo

`VANTA_TEXT_PROFILE=1` (instrumento ya existente, `FIND-668`), p50 sobre 108 consultas
léxicas en caliente:

| etapa | p50 | max |
|---|---|---|
| `ns_us` (stats del namespace) | 0 | 1 µs |
| `docstats_us` (scan `internal\0doc\0<ns>\0*`) | **0** | **0** |
| `scan_us` (scan de postings del token) | **0** | 132 µs |
| `loop_us` (decode + BM25) | **0** | 122 µs |
| `hydrate_us` | **592 µs** | 1 307 µs |
| total | 626 µs | 1 357 µs |

El scan del prefijo es **por token** y en caliente lo contesta la lista de postings ya
puntuada (`FIND-668`); el mapa de doc-stats del namespace entero (`df × 4 ≥ doc_count`)
**no dispara** en esta forma. La pata léxica es **hidratación, no recorrido**.

### 4. La hidratación paga el conjunto entero, no la ventana

Instrumento temporal en `src/sdk/search/lexical.rs` (borrado antes del commit) contando
el walk real de `select_ranked_candidates` en cada consulta:

```
F929PROBE limit=40 ranked=75 batch=40 batches=2 ids=75 kept=15 fetch_us=280 keep_us=220
F929PROBE limit=10 ranked=75 batch=32 batches=3 ids=75 kept=15
F929PROBE limit=80 ranked=75 batch=80 batches=1 ids=75 kept=15
```

- **`ranked=75`** candidatos, `keep` acepta **15** (el filtro de sesión).
- Con `selected.len()=15 < limit=40` el walk **no puede llenar la ventana** y agota el
  ranking: hidrata **75 de 75** con cualquier ventana (10, 40 u 80). Por eso el barrido
  de presupuesto es plano (léxico ×1,13-1,15 entre ventana 10 y 80).
- Hidratación = **280 µs `engine.get_many`** (motor) + **220 µs `record_from_node`**
  (decode completo de 75 registros para evaluar una igualdad de metadato y tirar 60)
  ≈ 6,7 µs/nodo.

**Hipótesis descartada con su control**: que el filtro selectivo fuera el culpable por
"hambre de ventana". A misma ventana y misma ruta, con `layer=L1` (que acepta los 315) la
pata cuesta **0,546-0,559 ms** y devuelve 40 de 40; con `session_id` cuesta **0,526-0,548**
y devuelve 15 de 40 ⇒ **×0,96-0,98**. El filtro no es el eje: se hidrata el conjunto
entero en ambos casos (la primera tanda de 40 ya agota el ranking de 75).

### 5. Consecuencia

- **La premisa de la fila —"la fusión es el 46 %"— se refuta midiendo: el RRF es el 2 %.**
  El **efecto** sí es real: *todo lo que no es la pata vectorial* es el **42-43 %**
  (0,57-0,63 de 1,36-1,40 ms), que es exactamente lo que `FIND-917` midió como 0,80
  (su `hybrid − pata vectorial`), y de eso el 92 % es la pata léxica.
- **El residuo tiene dueño fuera de esta zona**: 280 µs en `engine.get_many`
  (`src/storage/engine/get.rs`) y 220 µs en `record_from_node`
  (`src/sdk/serialization/`). Es el **mismo** residuo que `FIND-917` midió al 66 % de su
  pata vectorial: un `get_many` + decode por nodo que ambas patas pagan por separado.
- **Dos arreglos en zona, evaluados y no aplicados** (con su número):
  1. *Cortar la hidratación al llenar la página*: imposible sin mover el resultado. La
     ventana no se llena nunca (15 < 40) y los 75 candidatos son, por definición, el
     conjunto completo de coincidencias del término; cualquier corte pierde hits y cambia
     la fusión. El `sha256` lo delataría, y el contrato prohíbe moverlo.
  2. *Evitar el decode de los 60 rechazados* (≈220 µs, **16 %** de la consulta): exige un
     predicado de filtros sobre `UnifiedNode` que hoy **no existe**; implementarlo en
     `lexical.rs` duplicaría `matches_memory_filters` (segunda fuente de verdad para los
     campos reservados) para ganar un 16 %. Rechazado por `Ponytail` rung 1: no debe
     existir dos veces.
  Ganancia real disponible **en esta zona**: 0. Fuera de ella, el `get_many`/decode
  compartido por las dos patas es el objetivo, y no es de este carril.

### 6. Estado

**PARCIAL medida.** La fila pedía un reparto que sumase y una decisión con el número:
están los dos, y la decisión es **no tocar la fusión** porque no es el coste. La consulta
a 315 claves **no baja** (sin cambio de código no puede): se mide en **1,354-1,402 ms p50
/ 1,66-1,89 ms p95** contra los 1,744 de `FIND-917`, y esa diferencia es dispersión de
corrida, no un arreglo. El `sha256` de `(key, score)` es **`09029e78e3467e6d`** antes y
después, byte a byte (`python evals/find906_equivalence_probe.py --out <json>`, 240 casos;
el volcado está en `evals/results/find929_recall_equivalence.json` — el mismo fichero
sirve a los dos lados porque es el mismo hash).

**Siguiente dueño**: la hidratación que **ambas patas pagan por separado** — ≈1 330 µs de
los ≈1 380 µs de la consulta. De la pata léxica está medido aquí (280 µs `get_many` +
220 µs `record_from_node`); de la vectorial, `FIND-917` midió que el 66 % es `get_many`.
Fila sugerida para quien lleve `src/storage/engine/get.rs` o `src/sdk/serialization/`.

## 7. Re-medición (2026-12-01, tras `FIND-932`) — la fila se cierra con el número nuevo

`FIND-932` (commit `c28a6c6b4`) metió la puerta sobre el campo crudo en `get_many_where`:
la pata léxica pasó de **0,661 a 0,380 ms** (−42,5 %) y la híbrida de **1,572 a 1,266 ms**
(−19,5 %). El reparto de §1 se midió **antes** de eso, así que estaba obsoleto: el suelo se
movió un 20 % en la consulta completa y un 42 % en la pata léxica. Lo de abajo es el mismo
instrumento, la misma config y el mismo corpus, sobre el árbol **commiteado**.

### Cómo se midió (y por qué no en el árbol de trabajo)

El árbol tenía —y sigue teniendo— trabajo **en curso de `FIND-936`** sin commitear
(`src/storage/engine/{get,cache,probe}.rs`): un *read-through* que llena la caché desde el
camino de lectura y devuelve `cache_hits > 0`. Exactamente el eje que esta fila mide
(`FIND-932` midió `cache_hits=0` con el árbol limpio). Medir ahí habría sido atribuir a
`FIND-932` el efecto de un cambio ajeno y sin verificar.

Medición en un **worktree limpio sobre `857c33cd6`** (= `c28a6c6b4` + tres commits de
docs/CI; `git log c28a6c6b4..HEAD -- src/sdk/search src/storage/engine` sale vacío), build
`--release`, `CARGO_TARGET_DIR` aparte. Nada de `stash`: el árbol del otro carril no se tocó.

```
cargo run --release --example find929_fusion_breakdown -- --turns 300 --queries 40 --repeats 3
cargo run --release --example find929_fusion_breakdown -- --turns 300 --queries 80 --repeats 5
```

**Aviso de entorno:** la máquina está compartida con otros agentes (carga media 52 %). Los
**absolutos** derivaron 20-40 % entre grupos de corridas, por eso el reparto va en **%** y la
comparación con §1 se hace configuración a configuración, no entre configuraciones.

### El reparto nuevo (3 corridas, p50 ms)

Misma config que §1 (`--queries 40 --repeats 3`):

| pieza | run 1 | run 2 | run 3 | mediana | % | §1 (antes de `FIND-932`) |
|---|---|---|---|---|---|---|
| **híbrida** (top_k=10) | 1,982 | 1,766 | 2,122 | **1,982** | 100 | 1,354-1,402 |
| pata léxica (`budget=40`) | 0,441 | 0,364 | 0,453 | **0,441** | **22 %** | 0,526-0,548 (**39 %**) |
| pata vectorial (`budget=40`) | 1,406 | 1,248 | 1,507 | **1,406** | **71 %** | 0,765-0,796 (57 %) |
| **residuo** (RRF + página) | 0,136 | 0,154 | 0,162 | **0,154** | **7,8 %** | 0,029-0,063 (2-5 %) |

Config más ancha (`--queries 80 --repeats 5`), que es la que da el residuo más apretado
(dispersión ±7 % entre corridas):

| pieza | run 1 | run 2 | run 3 | mediana | % |
|---|---|---|---|---|---|
| **híbrida** | 2,990 | 2,340 | 2,514 | **2,514** | 100 |
| pata léxica | 0,649 | 0,510 | 0,531 | **0,531** | **21 %** |
| pata vectorial | 2,247 | 1,722 | 1,889 | **1,889** | **75 %** |
| **residuo** | 0,094 | 0,108 | 0,094 | **0,094** | **3,7 %** |

La corrida en frío (la primera tras el build) dio el otro extremo: híbrida 2,432 / léxica
0,540 / vectorial 1,870 / **residuo 0,022 (0,9 %)**. O sea: **el residuo se mueve entre 0,022
y 0,162 ms según la corrida**, y su valor lo fija la deriva de la pata vectorial, que es la
que se le resta.

### Por qué el residuo no creció: no lo tocó nadie

`git show --stat c28a6c6b4` toca `lexical.rs`, `get.rs`, `probe.rs`, `serialization/mod.rs`,
`engine/mod.rs` — **ni `fusion.rs` ni `page.rs`**. El código que produce el residuo es
**byte a byte** el que se cronometró directo en §2: **33 µs p50, 0,77 µs por candidato
fusionado, 2,0 %**. Los 43 candidatos fusionados siguen siendo 43 (`fusion: 15 lexical + 40
vector -> 43 fused, rrf_k 60`, idéntico en las 7 corridas). El crecimiento aparente del
residuo (2-5 % → 3,7-7,8 %) es **el ancho de la resta**, no del RRF.

Dos sesgos declarados de esa resta, ambos en la misma dirección (el residuo sale **corto**,
nunca largo): la variante `vec` devuelve una página de **40** hits y la híbrida de **10**, así
que la pieza vectorial paga un `truncate` y un `retain` de página que la híbrida no paga; y
las tres piezas pasan cada una por `run_search_page`, cuyo coste fijo se cuenta **dos veces**
en las patas y una en la híbrida.

### La puerta de `FIND-932` sigue en pie (confirmación, no repetición)

`VANTA_TEXT_PROFILE=1`, 7 consultas en caliente:

```
HYDRPROF ids=75 cache_hits=0 backend_ids=75 hydrated=15 records=15 kept=15 gated=60 fetch_us=249-480
         get_many: cache_us=6-20 backend_us=47-106 payload_us=110-202 vector_us=5-24 assemble_us=12-19 coaccess_us=5-14
LEXPROF  ns_us=0 docstats_us=0 scan_us=0 loop_us=0 hydrate_us=313-588 total_us=347-673 postings=225
```

La puerta tira **60 de 75** antes del decode (`gated=60`, `hydrated=15`) y `coaccess_us` se
queda en 5-14 µs (era 93). Lo que queda de la pata léxica es **~90 % hidratación**
(`hydrate_us` sobre `total_us`) y su pieza mayor es **decode de payload** (110-202 µs de
`fetch_us`): eso ya tiene dueño en las filas `FIND-936` (caché) y `FIND-937` (`header.bitset`),
abiertas por el carril de `FIND-932`. **No hay aquí nada nuevo que abrir.**

### Decisión

**Se cierra.** El sujeto de la fila —el ensamblado léxico+RRF— es **3,7-7,8 %**, del que el
RRF son **33 µs (2 %) medidos directo** sobre código que `FIND-932` no tocó, y el resto es
ensamblado de página que las tres rutas comparten. No queda residuo en
`src/sdk/search/{mod,hybrid,lexical}.rs` que justifique un carril: la pata léxica ya bajó a
21-22 % y lo que le queda está asignado a `FIND-936`/`FIND-937`.

**Lo que el reparto dice ahora** (dato para el siguiente, no fila de este carril): el coste se
movió de sitio otra vez. La **pata vectorial** es **71-75 %** de la consulta (1,4-1,9 ms en
esta máquina) y su barrido de ventana es **no monótono** (0,95 / 1,33 / 0,87 ms para ventana
10 / 40 / 80), que es la firma de `PostFilter` con `budget = (top_k*10).min(500)`
(`vector.rs:122`) y no la de un coste proporcional al trabajo: es material de `FIND-917`, no
de esta fila.

**Recall:** no se tocó código, así que `sha256` de `(key, score)` sigue siendo
**`09029e78e3467e6d`**. El observable propio del sondeo se mantuvo idéntico en cada
configuración: `32c2312f2ee4cb33` (40 consultas, 4 corridas) y `f44f44ccaa9b302f` (80
consultas, 3 corridas).


