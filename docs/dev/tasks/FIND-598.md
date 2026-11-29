---
title: "FIND-598: el reparto del p99 cifrado dice que el sobre por pagina no es la palanca"
kind: task
status: in-progress
description: "La fila pedia el sobre por pagina para cerrar el +30,7 %..+92 % del p99 cifrado. El reparto medido con una sonda en el camino de lectura dice que el AEAD por nodo es el 0,47 % del tiempo de una pasada de 1000 queries (la cache LRU ya lo amortiza: 0 misses en caliente, 25 misses por query en frio) y que el coste que queda es la materializacion (9,0 %) mas la indireccion por lectura. Se descarta el cambio de formato y se ataca el prefetch de vecinos, que en un segmento cifrado calienta la direccion equivocada y paga un descifrado por vecino."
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
  número; quedan el retorno con dueño (Step 3) y la indirección por lectura (Step 4)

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

### ⬜ Step 3 — (pendiente, decisión del owner) el retorno con dueño

Quitar el 9 % de materialización sin romper el trait: método **nuevo** en `VectorStoreRef`
(`read_full_vector_shared`) con default que delega en el viejo, y un `NodeVector<'_>`
(`Borrowed` / `Shared(Arc)` / `Owned`) que **posee** el blob cacheado. El llamador migra al
método nuevo; el viejo queda en su sitio (deprecado). Es el mismo patrón que el contrato pide
para el trait, aplicado sólo a lo que el número justifica.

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
| CERT 02 | `cargo nextest run -p vantadb --lib --features failpoints,encryption --build-jobs 2 --ignore-default-filter` | **2860/2860** ✅ |
| CERT 04 | `cargo nextest run -p vantadb --test snapshot_certification --features failpoints,encryption --build-jobs 2 --ignore-default-filter` | **59/59** ✅ |
| delete | `cargo test -p vantadb --test certified_delete -- --test-threads=12` | **17/17** ✅ |
| audit | `cargo nextest run -p vantadb --profile audit --build-jobs 2` | ver §Cierre |
| API | `tests/api/public-api.txt` | **0 líneas**: la sonda vive bajo `#[cfg(feature = "encryption")]` y el snapshot se genera con las features por defecto (`VANTADB_PUBLIC_API_UPDATE` regenerado y revertido: sólo traía `Config::embed_on_put`, del otro carril) |
