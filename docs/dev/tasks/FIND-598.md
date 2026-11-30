---
title: "FIND-598: el reparto del p99 cifrado dice que el sobre por pagina no es la palanca"
kind: task
status: in-progress
description: "La fila pedia el sobre por pagina; el reparto medido dice que el AEAD por nodo es solo el 0,47 % de una pasada de 1000 queries (la cache LRU ya lo amortiza: 0 misses en caliente) y que el coste que queda es la materializacion (9,0 %) mas la indireccion por lectura. Se descarta el cambio de formato: el gate sigue violado (+58 % p99) y la palanca es el retorno con dueno."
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
- **Estado:** ⏳ IN PROGRESS — PARCIAL: paso 0 medido y el sobre por página descartado con el
  número; **Step 3 (retorno con dueño) HECHO** — la materialización bajó de 9,35 % a **0,00 %** y
  la pasada es ~6 % más corta, pero **el gate del 15 % sigue violado**. Queda Step 4 (la
  indirección por lectura del residual, 90 %).

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Tocado | `src/storage/vfile.rs` (sonda `decrypt_probe` + instrumentación del camino cifrado) · `benches/encrypted_p99.rs` (reparto por query) · `evals/results/encrypted_p99_2026-11-29_find598.json` · `docs/user/operations/BENCHMARKS.md` (§22.6) · `docs/dev/tasks/FIND-598.md` · `docs/dev/Backlog.md` (sólo la fila) · `docs/dev/avance/activo/*` |
| Inmutable | `src/index_port.rs` y `src/index/search/layer.rs` (**el `VectorStoreRef` no se toca**: el cambio del trait se descartó al medir efecto cero) · formato en disco (`VFILE_ENCRYPTED_VERSION` sigue en **4**, WAL en **5**, imagen HNSW en su versión) · `src/storage/vfile_crypto.rs` (AAD y sellado del nodo) · `src/storage/archive.rs` (la compactación no cambia) · `src/wal*.rs` · `src/attestation.rs` (superficie `vector_store` sigue en `not-assessed`) · `src/index/serialize/**` |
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

### ⬜ Step 4 — (pendiente) cerrar la indirección por lectura

El residual incluye ~4 600 lecturas por query contra un mutex + hash + `Arc`. Un **espejo
descifrado** del segmento (páginas alineadas de 64 KiB descifradas bajo demanda, con el
plaintext en la misma posición intra-página que el ciphertext) haría la lectura una suma de
direcciones, igual que el camino en claro: cero mutex, cero hash, cero copia por lectura, y el
mismo `&[f32]` prestado. Es el diseño que **sí** cierra el umbral — y no necesita cambio de
formato, porque no mueve un byte del disco.

## Verificación

| Gate | Comando | Resultado |
|---|---|---|
| RED (la vara) | `encrypted_p99` pares intercalados, caliente | **+45,44 % y +71,45 % en p99** (mediana **+58,45 %**), 2026-11-29 — el umbral del 15 % sigue violado |
| GREEN | la misma vara | **no alcanzado**: el reparto prueba que el sobre por página no lo alcanza (techo 0,47 %) |
| Step 3 — materialización | sonda `ENCRYPTED_P99_PROBE=1`, 1000 queries | **9,35 % → 0,00 %** (342,2004 ms → 0,0000 ms); copias por lectura **1 → 0** (caliente) y **3 → 2** (frío, ninguna de `f32`) |
| Step 3 — reloj A/B | `p99_before` vs `p99_after`, 2 pares intercalados, `WARMUP=1`, `SCALE=25000` | p99 **−19,95 % / −27,76 %** (mediana **−23,86 %**); criterion **−5,94 % / −6,56 %** (mediana **−6,25 %**), CI solapados ⇒ consistente, no concluyente |
| Step 3 — gate | `encrypted_p99` 3+3 claro vs cifrado | **no re-corrido**: el Δ estimado por aritmética es **≈+48,5 %** ⇒ **el umbral del 15 % sigue violado** |
| CERT 02 | `cargo nextest run -p vantadb --lib --features failpoints,encryption --build-jobs 2 --ignore-default-filter` | **2862/2862** ✅ (3 corridas consecutivas) |
| CERT 04 | `cargo nextest run -p vantadb --test snapshot_certification --features failpoints,encryption --build-jobs 2 --ignore-default-filter` | **59/59** ✅ |
| delete | `cargo test -p vantadb --test certified_delete -- --test-threads=12` | **17/17** ✅ |
| audit | `cargo nextest run -p vantadb --profile audit --build-jobs 2` | **3061/3061** ✅ |
| API | `tests/api/public-api.txt` | **+16 / −0**: `NodeVector` (+ `as_slice`, `Deref`, `Target`, `deref`, 8 auto-traits) y `read_full_vector_shared` en el trait y en `File` (×2). **Ninguna línea removida** ⇒ aditivo |
| rustdoc | `RUSTDOCFLAGS="-D warnings" cargo doc -p vantadb --no-deps --lib` | **2 errores PRE-EXISTENTES en `src/wal.rs:2215,2217`** (`WalReader::open_with_key`, `Error::EncryptionKeyRequired`; fichero sin tocar por esta fila y declarado inmutable en el Blast Radius). El enlace roto que introdujo esta fila (`AlignedBlob` privado en un doc de item público) **está corregido**: backticks |
