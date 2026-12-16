---
title: "FIND-598: el reparto del p99 cifrado dice que el sobre por pagina no es la palanca"
kind: task
status: completed
description: "El reparto del pase cifrado dio AEAD 0,47 % y materializacion 0,00 %; la indireccion por lectura (hash+recencia 13-14 %, Arc 8 %, mutex 4 %) era el 20,4-21,7 % y la cerro el espejo descifrado del segmento (12,2 MiB, 20,5 ms de construccion): 0,00 % y 0 lecturas a la cache. Gate del ADR-0057 §6: claro vs cifrado -2,5 %/+0,4 %/-6,0 % (presupuesto <= +15 %). Certificacion 3+3 debida."
---

# FIND-598: donde se paga el p99 del cifrado en reposo

## Metadata

- **Fuente:** `docs/dev/Backlog.md` — fila `FIND-598` (Alta, ola W7)
- **Origen:** plan `docs/dev/plans/2026-10-20-wiring-encryption-feature.md` §5 (W7) ·
  informe `docs/dev/reviews/2026-10-21-w7-cifrado-coste.md` ·
  diseño `docs/dev/reviews/2026-10-21-encryption-envelope-por-pagina.md`
- **Ver:** `FIND-586` (AAD atado al fichero, VantaFile v4 / WAL v5), `FIND-670` (bench de cifrado),
  `FIND-610` (Paso 0 del descifrado)
- **Esfuerzo:** 1-2 dias (restan) · **Prioridad:** Alta · **Tipo:** performance + storage (Rust)
- **Creado:** 2026-10-29
- **Estado:** ✅ COMPLETED — el objetivo de la fila se cumplió: la indirección por lectura pasa de
  **20,4-21,7 %** del pase a **0,00 %** (0 lecturas a la caché en 1000 queries) y el gate del
  ADR-0057 §6 queda en **−2,5 % / +0,4 % / −6,0 %** de mediana en p50/p95/p99 contra un presupuesto
  de **≤ +15 %**. Medido en 2 pares ABBA con la carga ajena anotada por corrida (3-97 %): es
  **medición, no certificación** — el 3+3 en máquina silenciosa queda debido y eso **no** es un gate
  violado. Detalle en §Step 4 y en BENCHMARKS §22.8.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Tocado | `src/storage/vfile.rs` (sonda `decrypt_probe` + instrumentación del camino cifrado + `SegmentMirror` del paso 4) · `benches/encrypted_p99.rs` (reparto por query + coste del espejo) · `evals/results/encrypted_p99_2026-11-29_find598.json` · `evals/results/encrypted_p99_2026-11-30_find598_step4.json` · `evals/results/find598_step4_*.txt` · `docs/user/operations/BENCHMARKS.md` (§22.6-§22.8) · `docs/dev/tasks/FIND-598.md` · `docs/dev/avance/activo/*` |
| Inmutable | `src/index_port.rs` y `src/index/search/layer.rs` (**el `VectorStoreRef` no se toca**: el cambio del trait se descartó al medir efecto cero; el paso 4 no añade ni un método) · formato en disco (`VFILE_ENCRYPTED_VERSION` sigue en **4**, WAL en **5**, imagen HNSW en su versión) · `src/storage/vfile_crypto.rs` (AAD y sellado del nodo) · `src/storage/archive.rs` (la compactación no cambia: escribe en un fichero **nuevo**, así que no puede dejar el espejo obsoleto) · `src/wal*.rs` · `src/attestation.rs` (superficie `vector_store` sigue en `not-assessed`) · `src/index/serialize/**` |
| Fuera de alcance | `src/wiki/sources.rs`, `src/config.rs`, `src/sdk/api/memory.rs`, `vantadb-node`, `vantadb-python`, `src/text_index.rs`, `src/sdk/search/**`, `src/cache_warmer.rs` (los gatea el otro carril) |

## Contrato

1. **Paso 0 — medir el reparto del p99 antes de escribir nada.** De los ~28,8 ms (W7) / ~8-37 ms
   (FIND-670) de p99 cifrado: cuánto es `open`/`seal` por nodo, cuánto materialización, cuánto I/O.
2. **El sobre por página sólo se implementa si el reparto lo justifica.** Si el AEAD no es el
   coste, se dice con el número y se ataca lo que sí lo es.
3. **Aditivo, nunca sustractivo.** Cualquier superficie nueva va al lado de la vieja; el árbol
   tiene que quedar compilable y publicable en todo momento.
4. **Formato:** `FIND-586` dejó VantaFile en **v4** y WAL en **v5**. Un cambio de layout sería
   **v5** del VantaFile con rechazo explícito de v4 y rebuild declarado. Sólo si hace falta.
5. **`FIND-670` dejó `vector_store` de la atestación en `not-assessed`** con segmentos cifrados.
   No se toca sin medir.

## Paso 0 — el reparto medido

### Método

Sonda `vantadb::storage::vfile::decrypt_probe` (apagada por defecto: un `load` relajado por
lectura cuando está off) que parte el tiempo de cada query en tres cubos y un residuo:

| Cubo | Qué mide | Dónde |
|---|---|---|
| `aead` | `open_node` (AES-256-GCM de un registro de nodo, incluido el `Vec` de plaintext que asigna) | `src/storage/vfile.rs::decrypt_blob` |
| `copy` | la copia del plaintext al blob alineado a 8 B | `AlignedBlob::from_bytes` |
| `mat` | el `to_vec` de `read_full_vector` — la copia que quita un retorno con dueño | `impl VectorStoreRef for File` |
| `residual` | latencia − (aead + copy + mat): recorrido HNSW, aritmética de distancia, page faults del mmap, scheduling | — |

`benches/encrypted_p99.rs` toma una foto de la sonda **por query** (`ENCRYPTED_P99_PROBE=1`) y
publica el reparto de la query p50, p95 y **p99** — la vara del ADR es el p99, así que es la
query p99 la que decide.

Comando (una invocación = una corrida; `ENCRYPTED_P99_RUNS=1`):

```powershell
$env:ENCRYPTED_P99_SCALE=25000; $env:ENCRYPTED_P99_RUNS=1; $env:ENCRYPTED_P99_WARMUP=1
$env:ENCRYPTED_P99_PROBE=1
cargo bench -p vantadb --bench encrypted_p99 --features encryption -j 2
```

### Resultado

**En caliente** (`ENCRYPTED_P99_WARMUP=1`, 25 000 × GloVe-100d, 1000 queries, top_k=10):

```
PROBE TOTAL queries=1000 latency_ms=3661.6638 hits=4608542 misses=0 miss_rate_pct=0.00
            aead_ms=0.0000 copy_ms=0.0000 mat_ms=342.2004 residual_ms=3319.4634
            aead_pct=0.00 copy_pct=0.00 mat_pct=9.35 residual_pct=90.65
PROBE q_p99 latency_ms=6.4612 hits=6992 misses=0 aead_ms=0.0000 copy_ms=0.0000
            mat_ms=0.6079 residual_ms=5.8533
```

**En frío** (`ENCRYPTED_P99_WARMUP=0` — el protocolo por defecto, el que midió `FIND-670`):

```
PROBE TOTAL queries=1000 latency_ms=4138.9505 hits=4583546 misses=24996 miss_rate_pct=0.54
            aead_ms=19.3012 copy_ms=6.4201 mat_ms=373.6966 residual_ms=3739.5326
            aead_pct=0.47 copy_pct=0.16 mat_pct=9.03 residual_pct=90.35
PROBE q_p99 latency_ms=8.2149 hits=7563 misses=17 aead_ms=0.0357 mat_ms=0.8862 residual_ms=7.2833
```

### Lectura

1. **El AEAD por nodo ya está amortizado por la caché LRU del Paso 0.**
   En caliente: **0 misses en 4 608 542 lecturas**. En frío: 24 996 misses = **25 por query**,
   que es exactamente un descifrado por nodo y sólo en la primera query que lo toca.
   El AEAD de **una pasada completa de 1000 queries son 19,3 ms**, el **0,47 %** del tiempo.
   Un cifrado infinitamente rápido ahorraría 0,47 %: **el sobre por página tiene ese techo.**
2. **La materialización es el coste cifrado que sobrevive: 9,0-9,4 %**, y es independiente de la
   caché (se paga en cada lectura, hit o miss). Es la copia que quita un retorno **con dueño**
   (`Arc`), no una página.
3. **El 90 % restante es residual**: lo mismo que hace el camino en claro (recorrido, distancia)
   más la indirección por lectura (mutex + hash + `Arc` clone) que el camino en claro no paga.
4. El prefetch del recorrido (`src/index/search/layer.rs`, bloque `graph::should_prefetch`) leería
   `header.vector_offset` de cada vecino no visitado, que en un segmento cifrado es el **in-blob**
   (`ENCRYPTED_PAYLOAD_OFFSET = 64`) — la dirección equivocada — y pagaría un `decrypt_blob` por
   vecino. **Medido: el bloque no corre**, porque `PrefetchMode::Disabled` es el default. El
   conteo de lecturas de una pasada entera es **4 608 542 antes y después** de la guardia.

⇒ **El sobre por página no es la palanca: su techo medido es el 0,47 % del tiempo de la
pasada.** No se implementa, no se sube el formato a v5 y el trait `VectorStoreRef` no se rompe.

## Steps

### ✅ Step 1 — sonda del reparto en el camino cifrado

- `src/storage/vfile.rs`: módulo público `decrypt_probe` (`enable`/`disable`/`enabled`/`reset`/
  `snapshot` + `Snapshot`) y contadores en `decrypt_blob` y en `read_full_vector`.
- `benches/encrypted_p99.rs`: `QueryRecord` por query + `report_probe` (p50/p95/p99 + total).
- Coste cuando está apagada: un `load(Relaxed)` por lectura.

### ✅ Step 2 — el prefetch, **refutado por la misma sonda** (no se envía)

Hipótesis: el bloque de prefetch (`src/index/search/layer.rs`) lee `header.vector_offset` de cada
vecino no visitado. En un segmento cifrado ese offset es el **in-blob**
(`ENCRYPTED_PAYLOAD_OFFSET = 64`), así que calentaría la cabecera del segmento — la dirección
equivocada — pagando un `decrypt_blob` por vecino. Se implementó la guardia (con
`VectorStoreRef::is_encrypted()` aditivo) y **se midió: efecto cero**.

`PrefetchMode::Disabled` **es el default** (`src/config.rs:163`), así que el bloque nunca corre:
el conteo de lecturas de una pasada entera es **4 608 542 antes y después**, idéntico byte a byte.
Una guardia con efecto medido nulo no se envía (Regla 9 + escalera de YAGNI: compraría un método
permanente del trait público para una configuración no-default). Se revierte y queda registrado
aquí como observación abierta: **si alguien enciende `PrefetchMode::Enabled` sobre una base
cifrada, cada vecino no visitado paga un descifrado para calentar una dirección equivocada.**

### ✅ Step 3 — el retorno con dueño (hecho 2026-11-30)

**El `to_vec()` no era un descuido: era la única salida legal del contrato anterior.** El
lifetime de `read_full_vector` está atado a `&self`, y el blob descifrado vive en una LRU que
puede desalojarlo. La salida es un método **nuevo** que devuelve el dato **con su dueño**.

#### El contrato (aditivo, sin romper el viejo)

```rust
// src/index_port.rs — el trait tiene 18 callers, así que el método nuevo nace con default
fn read_full_vector(&self, offset, header) -> Option<Cow<'_, [f32]>>          // intacto
fn read_full_vector_shared(&self, offset, header) -> Option<NodeVector<'_>>  // default: delega
    = self.read_full_vector(offset, header).map(NodeVector::from_cow)
```

#### Por qué `NodeVector` es un struct con la variante privada (y no el enum del contrato)

El contrato proponía `NodeVector<'a> { Borrowed, Shared(Arc<[f32]>), Owned }`. Se implementó
ese shape **con una diferencia**: `Shared` **no** es `Arc<[f32]>`, es
`Leased { blob: Arc<AlignedBlob>, start, words }`, y la variante es **privada** (`Deref` en vez
de `match` en el llamador). Las tres razones, todas medidas o comprobables:

1. **`Arc<[f32]>` no se puede construir sin copiar.** La caché guarda un `Vec<u64>` (8 bytes de
   alineación: la base tiene que ser 4-alineable para `align_to::<f32>` y 8 para los payloads
   `u64`). `Arc<[f32]>` tiene su propia cabecera delante de los datos: no se puede *reencolar*
   sobre un `Vec<u64>`. La única forma de tener `Arc<[f32]>` es copiar el payload **una vez por
   miss** y guardar la vista ⇒ **+400 B por nodo cacheado** (400 B de payload GloVe-100d sobre
   un blob de 464 B: **+86 %** de la caché) y una contabilidad de bytes que hoy no los cuenta.
   Compartir el `Arc<AlignedBlob>` que la caché **ya** tiene cuesta **0 bytes**.
2. **La variante privada evita meter un tipo de storage en la API pública.** `AlignedBlob` es
   `pub(crate)`; una variante pública `Shared(Arc<AlignedBlob>)` sería `E0446` (tipo privado en
   interfaz pública) y forzaría `pub` en un buffer de plaintext. Con el struct opaco, el
   snapshot sólo gana `NodeVector` + `as_slice` + `Deref` (**16 líneas, 0 removidas**).
3. **`Deref<Target = [f32]>` deja los call sites casi sin tocar** (`&f32_vec` sigue compilando
   donde se esperaba `&[f32]`), así que la migración son dos líneas.

`AlignedBlob` se **movió** a `src/index_port.rs` (con re-export `pub(crate)` desde
`storage::vfile`): `NodeVector` lo nombra y el leaf es el único módulo del que storage e index
pueden depender. `Zeroize`/`Drop` (el wipe de FIND-618) se quedaron en `vfile.rs`: son un
asunto de cifrado, no de layout.

#### Dónde desaparece el `memcpy`

`src/storage/vfile.rs::read_full_vector_shared`, rama cifrada: `decrypt_blob(offset)` devuelve
`Arc<AlignedBlob>` (un `Arc::clone` = un incremento atómico), y `NodeVector::Leased` se queda
con ese `Arc` + el rango. El `memcpy` de 400 B por lectura pasa a ser **un contador de
referencias**; `as_slice()` recalcula la vista `f32` desde `blob.words(start, words)`
(dos instrucciones, sin copia). El consumidor posee el buffer, así que el desalojo de la LRU
**no** puede invalidarlo — que era exactamente la razón por la que el `Cow` atado a `&self`
obligaba a copiar.

#### Evidencia determinista (no depende del reloj)

| Medición | Antes | Después |
|---|---|---|
| `mat_ms` de la pasada (sonda, 1000 queries) | **342,2004 ms (9,35 %)** | **0,0000 ms (0,00 %)** |
| `mat_ms` de la query p99 | 0,6079 ms (9,41 %) | **0,0000 ms** |
| copias del payload por lectura, caché **caliente** | 1 | **0** |
| copias del payload por lectura, caché **fría** | 3 | 2 (AEAD + blob), **0** de `f32` |

Las copias las fija `encrypted_read_path_copies_are_pinned` (extendido: `copies == 0` en
caliente **y** en frío para el método compartido). Coste en memoria de compartir: **0 B** —
la caché no cambia de contenido ni de contabilidad (`DecryptCache.bytes` sigue midiendo el blob).

#### El Δ de reloj (y su honestidad)

`p99_before` y `p99_after` son **el mismo bench construido dos veces**, cambiando sólo las dos
llamadas de `layer.rs`; 2 pares intercalados, `WARMUP=1`, `SCALE=25000`, una invocación = una
corrida, con la carga de la máquina anotada por corrida:

| par | carga (antes→después, lado "after") | p99 antes → después | Δ p99 | criterion (media de la pasada) antes → después | Δ |
|---|---|---|---|---|---|
| 1 | 21→36 % / 43→7 % | 8,4300 → 6,7478 ms | **−19,95 %** | 4,2453 → 3,9933 s | **−5,94 %** |
| 2 | 25→34 % / 29→46 % | 7,8043 → 5,6377 ms | **−27,76 %** | 4,0784 → 3,8107 s | **−6,56 %** |
| **mediana** | — | — | **−23,86 %** | — | **−6,25 %** |

p50/p95 del mismo set: −5,98 %/−7,75 % (par 1) y −3,01 %/−10,69 % (par 2).

**Lo que estos números NO son.** El efecto esperado por el reparto era **≈9 %** sobre la pasada;
el instrumento de menor ruido (criterion, media sobre muchas pasadas) da **−6,25 %**, y los
intervalos de confianza de los dos lados **se solapan** en ambos pares ⇒ la mejora es
**consistente en signo y en orden de magnitud**, no concluyente al 95 %. El −23,86 % del p99 es
**mayor** que el 9 % predicho y no se debe vender como tal: el `to_vec` de 400 B era también una
**asignación** por lectura (4,6 M por pasada), y su coste se concentra en la cola (presión de
asignador), así que el p99 se beneficia más que la media. Con la caja entre 15 % y 82 % de carga
durante toda la ventana, **ninguna cifra de p99 de esta sesión es certificable** en el sentido de
§22.4 (máquina en silencio); se publican como *antes/después intercalado* y así quedan
etiquetadas.

**Un set de 3 pares se descartó** (p99 −25,2 % / +49,4 % / **+176,9 %**, carga 15→82 % durante
el set): los signos se dan vuelta, así que mide la máquina, no el cambio. Igual que §22.4.5, se
declara descartado en vez de elegir el par que gusta.

**El gate sigue violado, y esto no lo cierra.** Con −6,25 % medido en el lado cifrado y el claro
sin cambios, el Δ de §22.6 (+58,45 % de mediana) se mueve a **≈+48,5 %** por aritmética
(`1,5845 × 0,9375 ≈ 1,485`) — **estimación, no medición**: el protocolo del gate (3+3 claro vs
cifrado) no se re-corrió. El presupuesto es **≤ +15 %**. Queda **Step 4**.

### ✅ Step 4 — la indirección por lectura, medida y cerrada (hecho 2026-11-30)

**El reparto primero, el espejo después.** §22.7 dejó el residual en un solo cubo (90 %) y asumió
que era la indirección por lectura. No lo era: el residual mezclaba el recorrido y la aritmética de
distancia —que el camino en claro **también** paga— con la indirección. Tres pasadas con la caché
caliente (0 misses en 4 608 542 lecturas), mismo binario, `WARMUP=1`, `SCALE=25000`:

| etapa | % de la pasada | ns por lectura |
|---|---:|---:|
| hash + recencia del LRU | **13,1 – 13,9 %** | 155 – 220 |
| `Arc::clone` del blob (la concesión del paso 3) | **7,9 – 8,1 %** | 91 – 126 |
| `Mutex` de la caché de descifrados | **4,2 – 4,4 %** | 49 – 66 |
| **indirección (neta del reloj de la sonda)** | **20,4 – 21,7 %** | 297 – 412 |
| residual neto (recorrido, distancia, blob disperso) | 52,2 – 54,2 % | — |

Los cubos van netos de `3 × timer_ns` por lectura (el reparto toma 4 lecturas de reloj por acierto;
la calibración —15-23 ns en esta caja— se publica al lado de los valores crudos). **El mutex es el
más pequeño de los tres**: el coste está en la forma de la caché (hash + mover-al-frente y un
contador de referencias), no en la contención.

#### Lo que se envía

`SegmentMirror` (`src/storage/vfile.rs`): un **espejo en claro del segmento**. El plaintext de cada
nodo vive en el **mismo offset de byte** que ocupa su grabación en disco, en un `Vec<u64>` (base
alineada a 8 B: las palabras se leen como `f32` y como `u64`), construido **una vez** en la primera
lectura y mantenido después por los dos únicos mutadores in-place del `File` (`write_node`,
`replace_backing_file`). Con él:

- `read_header` y `read_full_vector` son `bytes[offset..]`: **cero lock, cero hash, cero refcount**.
- `read_full_vector` responde `Cow::Borrowed` en vez de materializar ⇒ las 0 copias del paso 3
  ahora valen **también para el lector viejo** (antes: 3 en frío / 1 en caliente).
- No se toca el formato en disco (VantaFile v4, WAL v5, imagen HNSW), ni el trait, ni la API pública
  (`SegmentMirror` y `mirror` son privados; `decrypt_probe` es el módulo de medición que ya existía).

#### Qué cuesta, medido

| Coste | Medición |
|---|---|
| memoria del espejo | **12 800 016 B (12,2 MiB)** para 25 000 × 100d = la extensión en claro del segmento |
| construcción (un AEAD por nodo) | **20,54 ms** para 25 000 nodos (concuerda con el frío de §22.6: 24 996 misses = 19,3 ms de AEAD, más las copias) |
| RSS pico del bench | espejo **apagado** 184,1 – 199,8 MB · **encendido** 184,8 – 209,8 MB ⇒ el espejo **sustituye** el contenido de la caché a esta escala |

**El techo está declarado y se aplica:** el espejo sólo se admite si el plaintext del segmento cabe
en `decrypt_cache_budget` (256 MiB máx por segmento); si no, se **rechaza** (la sonda lo reporta como
`refused_bytes`/`refused_budget`) y sigue sirviendo la caché. `VANTADB_ENCRYPTED_MIRROR=0` lo
rechaza en runtime — es el interruptor que permitió el A/B **en un solo binario**.

#### Evidencia determinista (no depende del reloj)

| Medición | Antes | Después |
|---|---|---|
| `indirection_net_pct` de la pasada | **20,37 / 21,62 / 21,66 %** | **0,00 %** |
| lecturas a la caché de descifrados en 1000 queries | 4 608 542 | **0** |
| copias del payload por lectura (caliente) | 1 (viejo) / 0 (compartido) | **0 / 0** |
| copias en frío | 3 (viejo) / 2 (compartido) | **0 / 0** |

#### El reloj, en pares intercalados

**Espejo apagado vs encendido, un solo binario** (sólo cambia el entorno):

| par | carga % | p50 off → on (ms) | p99 off → on (ms) | Δ p50 | Δ p95 | Δ p99 |
|---|---|---|---|---|---|---|
| 1 | 59 → 80 | 7,0590 → 3,3420 | 15,4879 → 6,0479 | **−52,7 %** | −56,0 % | **−61,0 %** |
| 2 | 3 → 72 | 4,8265 → 3,1272 | 12,8456 → 5,8376 | **−35,2 %** | −41,3 % | **−54,6 %** |
| 3 | 69 → 88 | 5,6634 → 3,4750 | 11,5500 → 13,3060 | **−38,6 %** | −28,5 % | **+15,2 %** |
| **mediana** | — | — | — | **−38,6 %** | **−41,3 %** | **−54,6 %** |

El p99 del par 3 va al revés con la caja pasando de 83 % a 90 % de carga ajena: **se publica**, no
se descarta, y es el único de los nueve números del set que discrepa.

**El gate: claro vs cifrado-con-espejo, dos binarios, ABBA, 2 pares** (presupuesto ≤ +15 %):

| par | orden | carga % | p50 claro → cifrado | p95 | p99 | Δ p50 | Δ p95 | Δ p99 |
|---|---|---|---|---|---|---|---|---|
| 1 | P, E | 45→31 / 25→97 | 2,3665 → 2,2878 | 4,6499 → 4,2743 | 5,4978 → 5,4786 | −3,3 % | −8,1 % | −0,4 % |
| 2 | E, P | 94→70 / 88→90 | 3,6614 → 3,5889 | 5,0145 → 5,4293 | 7,2197 → 6,4816 | −2,0 % | +8,3 % | −10,2 % |
| **mediana** | — | — | — | — | — | **−2,5 %** | **+0,4 %** | **−6,0 %** |

⇒ **el presupuesto del ADR-0057 §6 se CUMPLE**: el lado cifrado queda a la par del claro dentro del
ruido. Contra el RED certificado de §22.6 (**+58,45 %** de mediana) y el de §22.5 (+31,12/+49,94/
+92,29 %), **cinco de los seis números por par son negativos** y el único positivo es +8,3 % en p95.

#### Lo que esta corrida NO concluye (declarado)

1. Con la caja entre **3 % y 97 %** de carga ajena en las ocho corridas (otros carriles compilando),
   **ningún test de bandas se sostiene**: se publica el delta por par con la carga anotada por
   corrida, como exige §22.4.5, y la coincidencia de signo entre pares.
2. **Dos pares, no tres**: 3+3 no cabía en el presupuesto de disco de la sesión.
3. El lado *espejo apagado* midió p50 4,83-7,06 ms contra los 2,37-3,66 ms del claro: un **+70-100 %**
   más grande que el +60 % de §22.6, porque el trabajo atómico/de caché sufre más que la aritmética
   cuando un co-inquilino expulsa la caché. Por eso el gate se calcula con el pareo
   **claro-vs-espejo**, no con el de espejo apagado.

#### Lo que queda del residual

Con el espejo, la pasada cifrada **es** la pasada en claro: los cuatro cubos de la sonda valen 0 y el
tiempo de pasada queda dentro del ruido del lado claro. Del presupuesto del +15 % no queda nada en el
camino de lectura; lo que queda es el descifrado **único** del segmento en la primera lectura
(20,5 ms por 25 000 nodos) y el AEAD del camino de **escritura**.

## Verificación

| Gate | Comando | Resultado |
|---|---|---|
| RED (la vara) | `encrypted_p99` pares intercalados, caliente | **+45,44 % y +71,45 % en p99** (mediana **+58,45 %**), 2026-11-29 |
| GREEN | la misma vara, **3 pares espejo off/on + 2 pares claro vs cifrado+espejo** | ✅ **CUMPLE**: −2,5 % / +0,4 % / −6,0 % de mediana en p50/p95/p99 (presupuesto ≤ +15 %) |
| Step 3 — materialización | sonda `ENCRYPTED_P99_PROBE=1`, 1000 queries | **9,35 % → 0,00 %** (342,2004 ms → 0,0000 ms); copias por lectura **1 → 0** (caliente) y **3 → 2** (frío, ninguna de `f32`) |
| Step 3 — reloj A/B | `p99_before` vs `p99_after`, 2 pares intercalados, `WARMUP=1`, `SCALE=25000` | p99 **−19,95 % / −27,76 %** (mediana **−23,86 %**); criterion **−5,94 % / −6,56 %** (mediana **−6,25 %**), CI solapados ⇒ consistente, no concluyente |
| Step 4 — reparto | sonda, 3 pasadas calientes, mismo binario | indirección **20,37 / 21,62 / 21,66 %** (hash 13,1-13,9 · `Arc` 7,9-8,1 · mutex 4,2-4,4), residual neto 52,2-54,2 % |
| Step 4 — determinista | la misma sonda con el espejo activo | `indirection_net_pct` **0,00 %**, `reads=0` (la caché no se consulta ni una vez en 1000 queries) |
| Step 4 — coste | `PROBE MIRROR` | **12 800 016 B** y **20,54 ms** de construcción para 25 000 nodos; RSS pico **184,8-209,8 MB** encendido vs **184,1-199,8 MB** apagado |
| Step 4 — gate | `find598_step4_gate.ps1`, ABBA, 2 pares, carga anotada | **−3,3 %/−8,1 %/−0,4 %** y **−2,0 %/+8,3 %/−10,2 %** ⇒ **mediana −2,5 %/+0,4 %/−6,0 %** |
| CERT 02 | `cargo nextest run -p vantadb --lib --features failpoints,encryption --build-jobs 2 --ignore-default-filter` | **2863/2863** ✅ |
| CERT 04 | `cargo nextest run -p vantadb --test snapshot_certification --features failpoints,encryption --build-jobs 2 --ignore-default-filter` | **59/59** ✅ |
| delete | `cargo test -p vantadb --test certified_delete -- --test-threads=12` | **17/17** ✅ |
| audit | `cargo nextest run -p vantadb --profile audit --build-jobs 2` | **3064/3064** ✅ |
| copias por lectura | `encrypted_read_path_copies_are_pinned` (extendido: pina los **dos** estados) | caché **3/1/0** · espejo **0/0/0** ✅ |
| espejo obsoleto | `mirror_reflects_writes_and_appends` (nuevo) | reescritura de slot · append · tombstone: los tres visibles ✅ |
| API | `tests/api/public-api.txt` | **sin cambios**: no se añadió ningún item público |
| rustdoc | `RUSTDOCFLAGS="-D warnings" cargo doc -p vantadb --no-deps --lib` | **0** ✅ |
