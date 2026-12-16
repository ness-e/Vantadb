---
title: "FIND-917: el soak no lo paga el fallback (0/293 entradas); lo paga la hidratacion de candidatos del PostFilter"
kind: task
status: in-progress
description: "El fallback de pagina corta (FIND-596) no entra ni una vez en 300 turnos (0/293): la ventana ANN no sale corta y quitar exclude_superseded no mueve el tiempo (6,24 vs 6,73 ms). El coste es la hidratacion de candidatos del PostFilter: min((top_k*4)*10, N) hidrata el namespace entero para quedarse con el 20 %. Reparto a 315 claves: 7,4 de 10,6 ms (70 %)."
---

# FIND-917: el soak no lo paga el fallback de página corta

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-917`)
- **Origen:** cierre de `FIND-906` (2026-11-30) — **Ver:** `FIND-906`, `FIND-596`
- **Esfuerzo:** 4-8 h declaradas en la fila · **Prioridad:** 🟠 Alta
- **Estado:** ⏳ IN PROGRESS

## Premisa

La fila dice: el residuo del soak a 300 turnos **no** es el sondeo apagado por `FIND-906`,
es el **fallback exacto de página corta** (`FIND-596`): la consulta del soak filtra por un
`session_id` rotativo con `exclude_superseded=True`, **la ventana ANN sale corta** y entra el
fallback, que materializa el namespace entero desde `records_for_namespace`
(`src/sdk/serialization/impl_export.rs`).

Medición que arrastra: **16,6×** con el fix de `FIND-906` y **25,3×** sin él (diferencia =
ruido); shape aislado: empate a 315 claves, **−36 %** a 2 000.

## Reparto / evidencia (medido ANTES de tocar código)

Instrumento: sonda temporal en `src/sdk/search/tests.rs` (build `--release`, borrada antes
del commit) que **replica la forma del soak** —namespace único, 5 sesiones rotativas, `put`
por turno, `supersede` cada 20 turnos, mismos campos `session_id`/`turn`/`topic`/`layer`/
`lead`, mismos vectores 384d— y lee los contadores **del propio motor**
(`vector_search_fallback_stats()`). Complemento in-situ: `evals/soak_test.py` con el `.pyd`
de `target/bench-venv`.

### 1. El fallback no entra: 0 de 293 búsquedas

Barrido de 300 turnos con la consulta exacta del soak (`top_k=10`,
`exclude_superseded=True`, filtro `session_id` rotativo), contador del motor:

```
SOAK300 keys=315 searches=293 fallbacks=0 ratio=0.000 short_pages=0 p50=11.019ms p95=17.593ms
```

**Cero.** Ni una entrada del fallback de `FIND-596` (`BRUTE_FALLBACK_SEARCHES` sin mover), y
**cero páginas cortas** (`hits.len() < 10` en 0 de 293 turnos). La premisa de la fila —"la
ventana ANN sale corta y entra el fallback"— **no se sostiene**.

Por qué no puede salir corta en esta forma: la pata vectorial recibe el presupuesto de
fusión (`hybrid_candidate_budget(10) = 40`), y con `PostFilter` su ventana es
`(40 * 10).min(500) = 400` candidatos. Sobre 315 nodos el índice plano (por debajo de
`flat_threshold`) devuelve **todo** el namespace y el PostFilter se queda con los ~60 de la
sesión: `60 > 40 = top_k` ⇒ página llena ⇒ la guarda de cardinalidad del fallback
(`vector_candidates > hits.len()`) no se cumple y el escaneo exacto **no** se paga. A 105
turnos (21 registros de sesión) la página sí es corta, pero la misma guarda la declara
"agotada, no aproximada" y tampoco hay fallback.

### 2. Quitar la supersesión no cambia el tiempo

Sonda Python, misma carga, 20 consultas por variante (`evals/` temp, no versionada):

| turnos | claves | hybrid (`exclude_superseded=True`) | hybrid sin supersesión | vector-only | text-only | vector sin filtro |
|---|---|---|---|---|---|---|
| 100 | 105 | 0,354 ms | 0,346 ms | 0,186 ms | 0,143 ms | 0,544 ms |
| 300 | 315 | **6,244 ms** | **6,727 ms** | **7,572 ms** | 0,365 ms | 0,601 ms |

`exclude_superseded` **no es el eje** (6,24 vs 6,73 ms es ruido). El eje es
**filtro de sesión + vectorial**: 0,19 → 7,57 ms (40×) mientras el vectorial sin filtro se
queda plano (0,54 → 0,60 ms) y el léxico casi plano (0,14 → 0,37 ms).

### 3. Reparto del coste a 315 claves (release, contadores del motor)

| variante | p50 | qué aísla |
|---|---|---|
| `probe` = `records_for_namespace` (60 registros de sesión) | 0,52 ms | el sondeo de `FIND-906`, ya saltado por su puerta |
| `vec_filt` top_k=10 (ventana 100) | 1,57 ms | hidratar 100 de 315 candidatos |
| `vec_filt` top_k=20 (ventana 200) | 3,24 ms | hidratar 200 de 315 |
| `vec_filt` top_k=40 (ventana 400 = la del soak) | **7,40 ms** | hidratar **315 de 315** |
| `hybrid` (lo que mide el soak) | **10,61 ms** | total |

El coste escala **con el tamaño de la ventana**, no con la página: hidratar 100 → 315
candidatos para entregar 40 (+probe +léxico +fusión) pasa de 1,6 a 10,6 ms, **más de la mitad
del total** en la hidratación de candidatos del `PostFilter`
(`engine.get_many(&candidate_ids)` en `vector_memory_search`), de los cuales ~80 % se
descartan luego por el filtro de sesión (selectividad 20 %). El coste por nodo **también**
empeora con el corpus (10,5 → 21,8 µs/nodo entre 100 y 315 candidatos), coherente con el
salto que la sonda in-situ muestra al pasar de 110 a 220 nodos (0,22 → 2,12 ms con ventana
100): el `get_many` masivo cae en el camino de backend/segmentos, no en el caché volátil.

Dos multiplicadores se componen: `hybrid_candidate_budget` ×4 sobre `top_k`, y el
`PostFilter` ×10 sobre ese presupuesto ⇒ la ventana es **40× la página** (400 para `top_k=10`).
Como `400 > N` hasta ~400 claves, el soak hidrata el namespace entero en cada consulta.

**Techo declarado (no atribuido):** el coste *por nodo* de esa hidratación masiva
(10,5 → 21,8 µs/nodo) es **más alto** que el del mismo `get_many` medido por separado sobre
los ids de la sesión (5,5 → 8,5 µs/nodo a 220/441 claves). El hueco no está atribuido en esta
medición; el salto de la sonda in-situ entre 110 y 220 nodos (0,22 → 2,12 ms con la misma
ventana de 100) apunta a un umbral de flush/segmentos del backend, no al número de candidatos.

### 4. Consecuencia

- El fallback `FIND-596` **no entra**: coste por evento = **n/a** (0 eventos). La fila nombra
  mal la causa, igual que `FIND-906` nombró `flat_threshold` (1,1 %) en vez del sondeo (85 %).
- Lo que se materializa "entero" sí existe, pero **no es el fallback**: es la hidratación de
  candidatos del `PostFilter` dentro de `vector_memory_search`
  (`src/sdk/search/vector.rs`) — **archivo prohibido en esta tarea** (carril de
  `FIND-915/916`).
- `records_for_namespace` (`impl_export.rs`) aporta 0,52 ms de 10,6 ms (**5 %**): optimizarlo
  —o romper su contrato de recall— no mueve la vara de 16,6× → ≤2×.

## Contrato

| camino de la fila | medición | veredicto |
|---|---|---|
| (a) que la ventana ANN no salga corta cuando el filtro es de sesión y hay supersesión | la ventana **no** sale corta: 0 páginas cortas y 0 fallbacks en 293 búsquedas; sin supersesión el tiempo es el mismo | **no aplica** |
| (b) que el fallback no materialice el namespace entero | el fallback materializa el conjunto **filtrado** (60 registros), no el namespace; y no entra nunca | **no aplica** |
| (c) hidratar candidatos **en orden de rango y cortar al llenar `top_k`** en `vector_memory_search` (en vez de `get_many` de `min(ventana, N)` completo antes del bucle) | 7,40 → ~0,5-0,8 ms esperados a 315 claves (hidratar ~50 en vez de 315, misma selectividad); recall idéntico por construcción (mismos candidatos, mismo orden, el bucle ya corta en `top_k`) | **es el arreglo, pero vive en `src/sdk/search/vector.rs`, PROHIBIDO aquí** |

La vara (soak 300 ≤ 2× con `sha256 (key, score)` idéntico) **no es alcanzable desde esta
zona**: el 70 % del coste está en un archivo asignado a otro carril. No se toca código; se
declara con el número.

## Verificación

- `SOAK300 ... fallbacks=0 ratio=0.000 short_pages=0` (contador del motor, sonda release).
- Sonda in-situ `soak_test.py --turns 300`: registro del ratio en esta sesión (carga de CPU
  anotada) — ver § Medición al cierre.
- Gates sin cambio de código: `cargo test -p vantadb --lib -- sdk::serialization`,
  `cargo nextest run -p vantadb --profile audit --build-jobs 2`,
  `cargo test -p vantadb --test certified_delete -- --test-threads=12`.
- Recall: sin cambio de código no hay movimiento posible de `(key, score)`; la sonda de
  equivalencia de `FIND-906` (`evals/find906_equivalence_probe.py`) queda como el gate a
  correr por quien implemente (c) en el carril dueño de `vector.rs`.

## Medición al cierre (2026-11-30)

- `evals/soak_test.py --turns 300` con el `.pyd` de `target/bench-venv`
  (`evals/results/soak_test_300t_find917_before.json`): p50 **0,756 → 10,055 ms**,
  **factor 13,3×** (gate ≤ 3,0× → FAILED), claves 105 → 315, µs/clave 7,2 → 31,9 (×4,4).
  Carga de CPU medida antes del run: **100 %** (otros tres carriles vivos). El 13,3× frente
  al 16,6× de `FIND-906` cae dentro de la dispersión de una máquina al 100 %: **paridad, no
  certificado**.
- Gates de código **no corridos**: `cargo test -p vantadb --lib` no compila en este momento
  por `src/sdk/search/vector.rs:962` (edición en vuelo del carril `FIND-915/916`, cuyo archivo
  esta tarea tiene prohibido). Sin cambio de código no hay diff que verificar; el gate de
  harness sí corrió: `node dev-tools/check-harness-contract.mjs --root .` → 11/11 ok.
- Recall: sin cambio de código, `(key, score)` no puede moverse.

## Aporte del carril FIND-915/916 (2026-11-30, mismo fichero)


El arreglo vive en `src/sdk/search/vector.rs`, que este carril tenía vedado; lo
implementó el carril de `FIND-915/916` sobre el reparto de arriba:

- **Qué se hizo:** el `get_many` del `PostFilter` ya **no** hidrata `min(ventana, N)`.
  Itera los candidatos **en orden de rango** en trozos de `top_k` y **corta en cuanto la
  página está llena** ⇒ hidrata lo que la página necesita, no la ventana entera. El
  resultado no puede moverse: los candidatos se visitan en el mismo orden y sólo dejan de
  leerse los que caen después del punto de llenado.
- **Medido (soak 300 turnos, dos corridas por variante, mismo `.pyd` por lado):**

  | | antes | después |
  |---|---|---|
  | factor p50 (gate <= 3,0x) | **15,707x / 18,749x** | **8,657x / 8,726x** |
  | µs/clave 105 -> 315 | 5,235 / 6,25 | **2,886 / 2,909** |
  | p50 último checkpoint | 6,534 / 10,237 ms | **4,822 / 4,171 ms** |

- **Vara de la fila (<= 2x): NO alcanzada.** El residuo, con su número: a 315 claves el
  recuento por sesión es **~39** (315/8 sesiones) y no limpia el margen 4x de la puerta
  (**128**), así que el sondeo se paga **por diseño** y el coste dominante es el
  `records_for_namespace` O(namespace) — 315 registros hidratados por consulta, otro dueño
  (`src/sdk/serialization/impl_export.rs`). El corte en rango sólo puede tocar la parte ANN;
  por eso baja a la mitad y se detiene ahí. Bajar el margen a 1 abriría la puerta a 315 claves,
  pero es relajar la vara de recall de `FIND-906`: **no se hizo**.
- **Contrato de `FIND-596` intacto:** `test_post_filter_partial_ann_window_triggers_exact_fallback`
  verde (el fallback de página corta sigue disparando con `fallbacks == 1`).
- **Verificado:** `cargo nextest run -p vantadb --profile audit --build-jobs 2` **3083/3083**
  (4 skipped); `cargo test -p vantadb --lib -- sdk::search::vector::tests` **9/9**.

## Aporte del carril FIND-917 (2.ª vuelta, 2026-12-01) — la membresía en el índice ES el predicado

### 1. La premisa del residuo, medida antes de tocar código: **refutada en el mecanismo**

El cierre anterior nombró el residuo como *"`records_for_namespace` O(namespace) —
315 registros hidratados por consulta"*. La sonda `evals/find917_residue_probe.py`
(alta en el commit) y una sonda temporal en `src/sdk/search/tests.rs` (borrada antes
del commit) dicen que **no** es eso:

| a 315 claves | ms | qué es |
|---|---|---|
| `indexed_ids_by_filter` (el prefijo del valor) | **0,036** | el escaneo del índice de un filtro escalar |
| `get_many` de las 63 coincidencias | 1,077 | hidratación de las coincidencias (66 % del total de abajo) |
| `records_for_namespace(session)` entero | 1,299 | **O(coincidencias) = O(namespace/nº sesiones)**, no O(namespace) |
| `records_for_namespace(whole, sin filtro)` | 9,452 → 25,358 | **esta sí es O(namespace)** — y no corre en la búsqueda: la llama `current_namespace_bytes` del **path de escritura** |

Lo que sí costaba: la ventana ANN se hidrataba **entera** y el `PostFilter` tiraba
~80 % después de pagarla, así que llenar la página costaba `~1/selectividad` veces
la página. Aislado a corpus **fijo** (315 claves) comparando la forma del soak con
la misma carga en una sola sesión —que abre la puerta del sondeo—:

| corpus fijo, 315 claves | `spread` | `single` | **ruta del sondeo** |
|---|---|---|---|
| `hybrid` antes | 8,262 | 2,409 | **+5,853 ms (71 %)** |
| `hybrid` después | 1,744 | 1,704 | **+0,040 ms (2,3 %)** |

### 2. El arreglo

No toca la puerta ni su margen 4×. El sondeo **ya** mide el conjunto de ids exacto
cuando su prefijo se agota (`count < window`), y para **un único campo escalar `Eq`**
la pertenencia a ese conjunto **es** `matches_memory_filters` (el prefijo es
namespace-scoped y se escribe desde el propio metadato del registro). Así que la
ventana se **particiona** en vez de materializarse: miembros primero en su orden de
rango, resto detrás. Pasan los mismos candidatos en el mismo orden; sólo dejan de
leerse los que la página nunca alcanza. Si el conjunto no puede llenar la página
(`ids.len() < top_k`) la partición **se declina** y queda el orden de rango intacto,
así que un índice que se quede corto no mata hits.

### 3. Medición (soak 300 turnos, 3 pares intercalados, mismo `.pyd` por lado)

| | antes | después |
|---|---|---|
| factor p50 (vara ≤ 2×) | 10,34 / 9,06 / 9,46 | **4,29 / 4,77 / 4,72** |
| p50 último checkpoint | 3,61 / 3,26 / 3,78 ms | **1,65 / 1,71 / 1,76 ms** |
| µs/clave (105 → 315) | 0,0115 / 0,0104 / 0,0120 | **0,0052 / 0,0054 / 0,0056** |
| per_key_factor | 3,45 / 3,02 / 3,15 | **1,43 / 1,59 / 1,57** |

**Vara ≤2×: NO alcanzada.** El coste por clave pasa de ~3,2× a ~1,5×: casi lineal
en el corpus, que es lo que la vara no admite con un corpus 3× mayor.

### 4. Residuo declarado, con su dueño

A 315 claves la consulta son **1,74 ms**: 0,95 la pierna vectorial filtrada, 0,80 el
ensamblado léxico+RRF, 0,04 la ruta del sondeo (ya inocua). El ensamblado vive en
`src/sdk/search/mod.rs` / `hybrid.rs` / `lexical.rs`, **fuera de la zona de esta
fila**. De la pierna vectorial, el 66 % es `engine.get_many` (`src/storage/engine/get.rs`),
motor y no serialización.

### 5. Recall

`sha256` de `(key, score)` = **`09029e78e3467e6d`** antes y después (baseline vigente),
y **`910a83e19f35d36b`** idéntico en `--keys 100`, el tamaño donde la partición **sí**
entra. Es un reordenamiento de trabajo, no del resultado.

## Aporte del carril FIND-917 (3.ª vuelta, 2026-12-01) — la no monotonía es la puerta de conmutación, no el presupuesto ×10

### 0. Corrección previa, medida

El cierre anterior dijo "a 315 claves el recuento por sesión es **~39** (315/**8** sesiones)".
El soak reparte sobre **5** sesiones, no 8 (`evals/soak_test.py:45-50`, `(turn-1) % len(SESSIONS)`),
así que a 315 claves el recuento por sesión es **63**, no 39. Ese número decide todo
lo que sigue, porque es el que se compara contra `top_k.max(32)`.

### 1. El barrido se reproduce — y no lo manda el presupuesto

Sonda temporal en `src/sdk/search/vector.rs` (`#[cfg(test)]`, **borrada antes del commit**)
que lanza `vector_memory_search` con `filters={session_id}`, 30 consultas por ventana,
**ventanas intercaladas** round-robin (la máquina estaba al 79-88 % con otros carriles
vivos) y mediana por ventana. Backend disco, 315 claves, 5 sesiones:

| ventana (`top_k` de la pata) | 10 | 40 | 80 |
|---|---|---|---|
| presupuesto `(top_k*10).min(500)` | 100 | 400 | 500 |
| candidatos devueltos | 100 | **315** | 315 |
| `records.len()` del filtro | 63 | 63 | 63 |
| **conmutó a `exact_scan`** | no | no | **sí** |
| candidatos hidratados | 10 | 40 | 0 |
| **ms (p50, disco)** | **0,860** | **1,266** | **0,804** |

La forma no monótona del carril `FIND-929` (`0,95 / 1,33 / 0,87`) se reproduce:
`0,860 / 1,266 / 0,804`. **La causa no es `budget = (top_k*10).min(500)`.** A ventana 80
la pata **no llega a leer el presupuesto**: `records.len() (63) <= top_k.max(32) (80)`
⇒ `vector_memory_search` conmuta a `exact_scan` antes de tocar el índice, y los
contadores lo dicen sin ambigüedad: `ann=0`, `candidatos=0`, `hidratados=0`.

### 2. El reparto de la pata, con las piezas sumando

Misma sonda, instrumentando cada tramo **in situ** (no por fuera) y con el total por
consulta como mediana de las sumas por consulta, no suma de medianas. 5 sesiones, disco:

| tramo | v40 ms | % de 2,117 | v80 ms | % de 1,451 |
|---|---|---|---|---|
| `records_for_namespace` (sonda del `PostFilter`) | 1,010 | **47,7 %** | 1,050 | **72,4 %** |
| `record_from_node` × página | 0,292 | 13,8 % | — | — |
| `engine.get_many` (trozos de `top_k`) | 0,221 | 10,4 % | — | — |
| `index.search` (ANN/plano) | 0,188 | 8,9 % | — | — |
| `probe_candidates` (escaneo de prefijo) | 0,096 | 4,5 % | 0,087 | 6,0 % |
| `rank_by_filter_membership` | 0,036 | 1,7 % | — | — |
| `exact_scan` de la conmutación | — | — | 0,296 | 20,4 % |
| `HashMap` + estimador + routing | 0,021 | 1,0 % | 0,010 | 0,7 % |
| **suma instrumentada** | **1,869** | **88,3 %** | **1,444** | **99,5 %** |
| resto sin instrumentar | 0,248 | 11,7 % | 0,008 | 0,6 % |

(Esta corrida fue con la máquina al 79 %: los absolutos están ~1,7× por encima de la
tabla del §1; lo que se lee son las **proporciones**, que es lo que la fila pedía.)

### 3. Por qué 40 es peor que 10 y que 80, con el número

- **80 < 40 (−0,46 ms en la corrida limpia del §1; −0,67 en la del §2):** la pata se salta
  ANN + hidratación y paga un solo `exact_scan` sobre los 63 registros que **ya** estaban
  hidratados. En la corrida del §2, medida en el mismo run y bajo la misma carga, lo que
  desaparece es exactamente `index.search` 0,188 + `get_many` 0,221 +
  `record_from_node` 0,292 + partición 0,036 = **0,74 ms**, y lo que aparece es
  `exact_scan` **0,30 ms**: neto −0,44, y el resto hasta −0,67 es el residuo sin
  instrumentar, que en la ventana 40 es 0,248 y en la 80 es 0,008. La conmutación es
  rentable porque el conjunto filtrado cabe en la página.
- **40 > 10 (+0,41 ms):** mismo camino, pero hidrata y reconstruye una página de **40**
  registros en vez de **10** (`record_from_node` 0,29 vs ~0,07; `get_many` 0,22 vs ~0,05)
  y ordena una ventana de **315** candidatos en vez de 100. El `ann` **no** crece
  (0,188): a 315 nodos el backend es un escaneo plano, y el presupuesto sólo **trunca la
  salida**, no el trabajo. De ahí que el presupuesto ×10 explique el tamaño de la ventana
  (100 / 315 / 315) y **no** el tiempo.
- **Conclusión:** el eje es `top_k.max(32)` en `src/sdk/search/vector.rs:421` — una puerta
  **indexada por `top_k`**, que es la firma que la fila atribuyó al presupuesto ×10. La
  ventana vale 8,9 % de la pata; no puede producir un factor 2,2×.

### 4. La premisa del `PostFilter` que "descarta el 80 % después de hidratar": **refutada**

A ventana 40: `hidratados = reconstruidos = hits = 40`. La partición por pertenencia
(`rank_by_filter_membership`, el arreglo de la 2.ª vuelta) hidrata **exactamente la
página**; no se paga ni un candidato que luego se descarte. Ese coste ya no existe.

### 5. Residuo declarado, con dueño, y el lever que NO se tocó

A 315 claves la consulta del soak son **1,875 ms** (p50, medido abajo) y la pata
vectorial **1,266 ms = 67 %** — coherente con el 71-75 % del carril `FIND-929`. De esos
1,266 ms:

- **47,7 % `records_for_namespace`** → `src/sdk/serialization/impl_export.rs`, **fuera
  de la zona de esta fila** (mismo dueño que `get.rs`). Es el precio de decidir la
  conmutación y de medir la selectividad, y la puerta que lo saltaría exige un margen 4×
  sobre `top_k.max(32)` (**160** a ventana 40) contra un recuento de **63**.
- **13,8 % `record_from_node` × 40** + **8,9 % `index.search`** → `vector.rs`, míos, pero
  **irreducibles**: cada registro reconstruido entra en la página y el índice plano escanea
  los 315 nodos por definición.
- **10,4 % `engine.get_many`** → `src/storage/engine/get.rs` (`FIND-937`).

**El único lever dentro de `vector.rs`** es la cota de conmutación `records.len() <=
top_k.max(32)`: subirla haría barata también la ventana 40 (medido: 1,27 → 0,80 ms). **No
se tocó** porque conmutar convierte una página *aproximada* en la página *exacta* del
conjunto filtrado, y eso **mueve el hash de recall**, que esta fila tiene clavado en
`09029e78e3467e6d`. Queda como propuesta para un carril que pueda re-basar el recall.

**El margen 4× no se tocó** y no habría ayudado: con 63 coincidencias y cota 40, bajarlo
a 1 sí abriría la puerta — y es justo lo que no se puede hacer, porque `count` es una cota
**superior** de `records.len()` y 63 puede esconder ≤40 registros reales, que es
exactamente el caso en que la conmutación es correcta y saltarla pierde recall.

### 6. Medición al cierre (3.ª vuelta)

- **Soak 300 turnos** (`evals/soak_test.py --turns 300 --max-slope-factor 2.0`,
  `evals/results/soak_300t_find917_third.json`), carga de CPU 79-80 % (otros carriles):
  p50 **0,434 → 1,875 ms**, **factor 4,32×** (vara ≤ 2,0× → **FAILED**), claves 105 → 315,
  µs/clave 0,004133 → 0,005952 (**factor 1,44×**). Paridad con los 4,29/4,77/4,72 del
  cierre anterior: **sin cambio de código, no podía moverse**.
- **Recall:** `sha256` de `(key, score)` = **`09029e78e3467e6d`** en `--keys 500`
  (`evals/results/find917_recall_500.json`), idéntico al baseline de `FIND-906`. **Intacto.**
- **Sin cambio de código:** `git diff src/sdk/search/vector.rs` vacío; la sonda temporal
  se borró antes del commit. Gates: `cargo nextest run -p vantadb --profile audit`.

### 7. Veredicto

**PARCIAL.** La fila pedía el reparto y la explicación de la no monotonía: están, con las
piezas sumando (88 % / 99,5 %) y con el mecanismo localizado en una línea
(`src/sdk/search/vector.rs:421`, `records.len() <= top_k.max(32)`). La vara ≤ 2× **no es
alcanzable desde esta zona**: el 58 % de la pata vive en `impl_export.rs` + `get.rs`, y el
lever que queda dentro de `vector.rs` mueve el hash de recall que la fila prohíbe mover.
No se forzó.

## Aporte del carril FIND-917 (4.ª vuelta, 2026-12-16) — techo declarado con evidencia

### 0. Alcance de esta vuelta

Plan `2026-12-16-backlog-codigo-workspace-4.md` (wave 1). **Sin cambio de código:** la zona
exclusiva es `src/sdk/search/{vector,mod,hybrid,lexical}.rs` + `evals/`, y el contrato de la
fila admite el segundo camino — *"el techo alcanzado se declara con evidencia y el sha256 de
recall no empeora"*.

**Impacto mapeado (Regla 0):** leídos completos `evals/soak_test.py`,
`evals/find917_residue_probe.py`, `evals/find906_equivalence_probe.py` y
`src/sdk/search/vector.rs:90-569`; referencias entrantes del task file: el plan de workspace 4
y `FIND-929.md`. Veredicto: **bajo** — no se toca código de runtime; solo se agregan salidas de
medición y esta documentación.

### 1. Re-medición con el harness existente (mismos comandos)

Binario: wheel `target/wheels/vantadb_py-0.10.0-cp311-abi3-win_amd64.whl` (vantadb **0.10.0**)
instalado en `target/bench-venv`. Carga de CPU anotada por corrida (máquina compartida).

| corrida | comando | factor p50 | per-key factor | p50 first → last | claves |
|---|---|---|---|---|---|
| 1 (CPU 34 %) | `python evals/soak_test.py --turns 300 --max-slope-factor 2.0` | **5,626×** | **1,875×** | 0,155 → 0,872 ms | 105 → 315 |
| 2 (CPU 3 %) | idem | **5,198×** | **1,733×** | 0,167 → 0,868 ms | 105 → 315 |
| 3 (CPU 48 %) | idem | **6,715×** | **2,238×** | 0,179 → 1,202 ms | 105 → 315 |

Artefactos: `evals/results/soak_300t_find917_fourth.json`,
`evals/results/soak_300t_find917_fourth_run2.json`,
`evals/results/soak_300t_find917_fourth_run3.json`. La dispersión (5,2-6,7× de factor,
1,73-2,24× de per-key) es la de una máquina compartida; el signo no cambia en ninguna corrida.
La vara ≤2× **no se alcanza** (5,2-5,6×). Los absolutos no son comparables con las vueltas
previas (allí el binario era 0.9.0); lo comparable es el per-key factor y la conclusión.

### 2. Por qué ≤2× es inalcanzable en esta zona (el techo, con el número)

- A 315 claves el índice corre en **Flat**: `flat_threshold` default = **10 000**
  (`src/config.rs:517`) y 315 < 10 000. El escaneo plano es **O(N) por consulta por
  definición** (3.ª vuelta: `index.search` escanea los 315 nodos; el presupuesto solo trunca
  la salida, no el trabajo).
- El soak compara **p50 de la última ventana de 100 turnos contra la primera**
  (`soak_test.py:417-418`, `recent_s[-100:]`; `live_keys = turno + 5`). Las medianas de
  ventana son 55,5 y 255,5 claves → razón media **~4,6×**. Un motor perfectamente lineal en
  corpus reporta, por construcción, **factor ≈ 4,6× y per-key ≈ 1,53×** (el per-key divide
  por las claves del checkpoint final, 105/315, no por la media de la ventana).
- Medido: **5,198/5,626/6,715×** y per-key **1,733/1,875/2,238×** → el per-key está 13-46 %
  por encima del 1,53 lineal: el coste por clave es **plano o levemente creciente**, nunca
  decreciente. La relación exacta: `factor = 3,0 × per_key`; para cumplir ≤2× el per-key
  tendría que ser **≤ 0,667**, o sea el motor tendría que ser *más rápido por clave* al
  triplicar el corpus: solo con caché o con un índice sublineal, y HNSW empieza por encima
  de `flat_threshold` = 10 000.
- Residuo (3.ª vuelta): pata vectorial 67-75 %, ensamblado léxico+RRF 22 %. El único lever
  dentro de `vector.rs` es la cota de conmutación `records.len() <= top_k.max(32)`
  (`vector.rs:421`), que cambia la página *aproximada* por la *exacta* → **mueve el hash de
  recall**: no se toca sin re-basar (regla de la fila).

### 3. Recall intacto

`python evals/find906_equivalence_probe.py --keys 500 --out evals/results/find917_round4_recall_500.json`
→ `sha256[:16] = **09029e78e3467e6d**`, idéntico al baseline citado (`FIND-906`).
El artefacto versionado `evals/results/find917_recall_500.json` tiene otros bytes
(`5ff21364…`: formato de serialización) pero **contenido parseado idéntico** (240 casos,
comparado con `json.loads` → igual). No hay movimiento de `(key, score)`.
Y en el tamaño donde la partición **sí** entra, `--keys 100` →
`sha256[:16] = 910a83e19f35d36b`, también idéntico al citado. Los dos digests de la fila se
reproducen con el binario actual.

### 4. Residuo re-medido (sin regresión)

`python evals/find917_residue_probe.py --keys 105 315 --queries 20 --out evals/results/find917_round4_residue.json`:

| corpus fijo 315 claves | spread | single | gate_delta (ruta del sondeo) |
|---|---|---|---|
| hybrid | 0,695 | 0,797 | **−0,102** |
| vec_k10_filtered | 0,390 | 0,180 | +0,210 |
| vec_k40_filtered | 0,521 | 0,330 | +0,191 |

La ruta del sondeo ya no domina (delta híbrido ≤ 0): el residuo es la pata vectorial en
régimen Flat, no el sondeo.

### 5. Veredicto

**TECHO ALCANZADO, declarado.** El contrato cumple su segundo camino: la vara no baja a 2× y
el sha256 de recall **no empeora** (idéntico). La vara ≤2× a 300 turnos no mide una regresión
del motor: mide "el índice ya es sublineal a 315 claves", cosa que la configuración
(`flat_threshold` 10 000) prohíbe por diseño.

**Follow-up propuesto** (fila `FIND-*` nueva; el Backlog es de otro carril y no se toca en esta
tarea): *"soak ≤2× es inalcanzable bajo flat_threshold (O(N) por consulta): re-basar la vara a
per-key ≤ 2× (hoy 1,73-2,24; lineal teórico 1,53) o declararla no-aplicable a 300 turnos.
Correr por encima de 10 000 claves no basta por sí solo: `records_for_namespace` es
O(coincidencias) y crece con el corpus (47,7 % de la pata en la 3.ª vuelta) aunque HNSW sea
sublineal; si se intenta, medir también `impl_export.rs`/`get.rs`"*.

### 6. Context Save Point

- **Hecho:** re-medición completa (3 soak, recall 500 y 100, residuo), techo argumentado,
  gates acotados: `cargo nextest run --profile audit -p vantadb -E 'test(sdk::search)'`
  → **162/162**; `rustfmt --check` de los 4 ficheros de la zona → limpio.
- **Rojo de otro carril (declarado, no mío):** `cargo fmt --check` y
  `cargo clippy -p vantadb --lib --tests -- -D warnings` fallan en
  `src/sdk/importers/{agents_md,aimem,amp}.rs` + `tests/importers.rs` (carril FIND-311,
  edición concurrente); `scripts/validate-docs-coverage.ps1` falla por gaps preexistentes
  (config fields, `src/error.rs`, espejo de skills).
- **Review P2-01 (vanta-review, sesión `ses_d804fbdbfffe0Cq4ZPJzLRQ6TK`): ✅ approve.**
  Re-ejecutó el soak (5,141×, per-key 1,714×) y el recall (`09029e78e3467e6d`), verificó la
  tabla contra los JSON y el código sin modificar. Nits aplicados: medias de ventana
  55,5/255,5 → razón 4,6× y per-key lineal 1,53 (no 5,0/1,67); follow-up ampliado con
  `impl_export.rs`/`get.rs`. Sin hallazgos Critical/Required.


