---
title: "FIND-670: el bench de cifrado corre y mide - p50 +31.12 %, p95 +49.94 %, p99 +92.29 % contra el objetivo <15 %"
kind: task
status: in-progress
description: "Corrida real 3+3 intercalada sobre GloVe-100d 25k: la cache de desencriptado esta en el arbol y el presupuesto del 15 % sigue violado en p50, p95 y p99. Queda SQ8/F16 (a) y el contador de aciertos de la cache."
id: FIND-670
type: bug
---

# FIND-670 — p99 de cifrado contra un objetivo de `<15 %`

- **Prioridad:** 🟠 Alta · **Origen:** auditoría 59 benchmarks 2026-11-22 (#17)
- **Creado:** 2026-11-22 · **Primera medición:** 2026-11-27 (sin número) · **Corrida real:** 2026-11-28
- **Estado:** ⏳ IN PROGRESS — PARCIAL con número: el bench **corre y mide**, y el presupuesto
  **sigue violado**. Lo que queda es el camino (a) SQ8/F16 y el contador de aciertos, los dos en
  `src/**` (fuera de la zona de este carril).

## La premisa de la fila se confirma, y ahora con número nuevo

La fila decía que hay que pagar el coste de cifrar en reposo. Verificado primero que la opción
**(b) —caché LRU de vectores desencriptados gobernada por `memory_limit_bytes`, con `zeroize`—
ya está en el árbol** y que la medición registrada en `BENCHMARKS.md` §22.4 era **con la caché
puesta**:

| pieza | dónde | desde |
| :--- | :--- | :--- |
| `DecryptCache` = `lru::LruCache<u64, Arc<AlignedBlob>>` | `src/storage/vfile.rs:211-213` | `991d00c76` (2026-10-21) |
| presupuesto = `total_memory/16` clampeado a `[1 MiB, 256 MiB]` | `src/storage/vfile.rs:185-195` | ídem |
| `Zeroize` del plaintext en drop | `src/storage/vfile.rs:410-426` | `e2a05ed94` (FIND-618) |

Con (b) aplicada, el presupuesto del 15 % sigue violado. Esta corrida lo vuelve a medir sobre el
bench **actual**, que carga **GloVe-100d** (el dataset sintético de 1536d de §22.4 ya no es el
suyo: las dos series **no son comparables**, y esta sección no lo pretende).

## Por qué el 27/11 no hubo número, y qué cambió

`cargo bench --features encryption` no compilaba: otro carril tenía `src/wal.rs` y
`src/storage/vfile_crypto.rs` en edición (`E0425` en `vfile_crypto.rs:377`, `E0382` en
`wal.rs:920`). El árbol está limpio y hoy compila; el bench es **corrible sin tocar una línea**:

```
cargo bench -p vantadb --bench encrypted_p99 -j 2                    # claro
cargo bench -p vantadb --bench encrypted_p99 -j 2 --features encryption   # cifrado
```

Excepción D6 declarada: este carril usa `encryption` (el set del gate es
`cli,fjall,memmap2,fs2,roaring`; el owner admitió la variante de cifrado declarándola).

## Protocolo y artefacto

3+3 **intercaladas** (P1, E1, P2, E2, P3, E3), una invocación = una corrida,
`ENCRYPTED_P99_SCALE=25000`, `ENCRYPTED_P99_RUNS=1`, GloVe-100d, 1 000 consultas, `top_k=10`,
mismo binario salvo la feature. Criterio **fijado antes** de ver los números (el de §22.4):

```
gate A (presupuesto violado) si max(claro) x 1.15 < min(cifrado)
gate B (presupuesto cumplido) si max(cifrado) < min(claro) x 1.15
```

Artefacto: `evals/results/encrypted_p99_2026-11-28.json` (las 6 corridas, las bandas y los deltas
por par con su mediana).

## Resultados

| métrica | claro (min / **med** / max) | cifrado (min / **med** / max) | Δ de las **medianas** |
| :--- | :---: | :---: | ---: |
| **search p50** (ms) | 3.3841 / **3.5047** / 4.3636 | 4.4374 / **4.6154** / 4.7466 | **+31.12 %** |
| **search p95** (ms) | 4.1066 / **4.2320** / 7.5554 | 6.1574 / **6.3901** / 7.3240 | **+49.94 %** |
| **search p99** (ms) | 4.5452 / **4.8816** / 47.3191 | 8.7401 / **28.8350** / 37.1450 | **+92.29 %** |
| `insert` 25 000 nodos (s) | 131.321 / **137.760** / 176.435 | 124.648 / **136.528** / 136.932 | −0.9 % (sin coste medible) |
| `flush` (s) | 0.320 / **1.603** / 1.617 | 0.260 / **0.283** / 0.305 | −82.4 % (**no explicado**, ver abajo) |
| `cold start` (s) | 0.924 / **0.935** / 1.439 | 1.228 / **1.295** / 1.400 | **+31.34 %** |

**Los deltas por par** (P1/E1, P2/E2, P3/E3), que es lo que comparte la deriva de la máquina:

| métrica | par 1 | par 2 | par 3 | mediana |
| :--- | ---: | ---: | ---: | ---: |
| p50 | **+5.77 %** | **+35.44 %** | **+31.12 %** | **+31.12 %** |
| p95 | −3.06 % | **+49.94 %** | **+50.99 %** | **+49.94 %** |
| p99 | −21.50 % | **+92.29 %** | **+490.69 %** | **+92.29 %** |
| `cold` | −10.01 % | **+51.52 %** | **+31.34 %** | **+31.34 %** |

**Veredicto:** el presupuesto del **15 % está violado** en p50 (+31.12 %), p95 (+49.94 %) y p99
(+92.29 %). A p50 los **tres** pares son positivos: el signo no depende de una corrida. El
`insert` **no** paga nada medible.

## Lo que la corrida NO puede concluir, y por qué

1. **El gate de bandas NO decide.** Con el criterio fijado de antemano, ni A ni B se cumplen para
   p50, p95 ni p99 (artefacto: `bands`): la dispersión **dentro** de cada variante es mayor que el
   efecto. La causa está declarada: durante las ~50 min de la secuencia **otro carril corrió
   `cargo nextest`/`cargo test` sobre el mismo `target/`** (5-8 procesos), y se ve en la cola: el
   p99 en claro va de **4.5452 a 47.3191 ms** (10×). El p99 cifrado arrastra la misma cola.
   Por eso el veredicto se apoya en el **delta por par**, exactamente igual que §22.4.2 se apoyó
   en los tres pares y no en la mediana suelta — pero aquí se dice que la banda no cerró.
2. **`flush` sale más rápido cifrado** (−82.4 %). No es una mejora: el `flush` en claro de P2/P3
   tardó **1.60/1.62 s** y el de P1 **0.32 s**, igual que los tres cifrados (0.26-0.31 s). Un
   bimodal así no lo explica el AEAD, que sólo puede añadir trabajo. **No atribuido**; queda como
   deuda de instrumentación, no como resultado.
3. **Falta el contador de aciertos de `DecryptCache`.** El contrato de la fila lo pedía: con
   25 000 × 100d el corpus de vectores son ~10 MB y el presupuesto (`total_memory/16`, clamps
   `[1 MiB, 256 MiB]`) puede o no cubrirlo, así que **sin la tasa de aciertos el número no
   explica su propio mecanismo**. Añadirlo es un cambio en `src/storage/vfile.rs` ⇒ fuera de zona.

## Contrato de lo que queda (dueño: motor)

1. **(a) SQ8/F16 en RAM para el paseo del grafo**, con AEAD **exacto sólo en el re-ranking de
   `top_ef`**. Es lo único que hace que el coste por candidato deje de ser un AEAD, y es lo que
   §22.4 ya señaló como camino restante: la caché no ayuda cuando el paseo visita más nodos
   distintos que entradas caben, ni cuando el re-ranking vuelve a tocar el ciphertext.
   Cambiar la representación es admisible: D2 (2026-11-27) autoriza cambios de formato cifrado
   pre-1.0, **con test que falle antes** y **sin fixtures viejos** en `tests/`.
2. **Contador de aciertos por corrida** (`hits`/`misses`/`bytes` en `DecryptCache`) para que la
   próxima medición explique la suya; hoy el `flush` bimodal y la cola del p99 no se pueden
   separar de la caché sin él.
3. **Re-medir §22 con la máquina en calma** (0 procesos `cargo`/`rustc` ajenos, como §22.4.5
   exigió) y publicar la banda A/B; mientras el vecino compile, el delta por par es el estimador
   y así queda declarado.

## Impacto mapeado (Regla 0)

- **Leídos completos:** `benches/encrypted_p99.rs` (515 líneas), `src/storage/vfile.rs`
  (§`decrypt_cache_budget` 178-201, §`DecryptCache` 203-217, `Zeroize`/`Drop` 405-430),
  `docs/user/operations/BENCHMARKS.md` §22.4 (método, bandas y criterio de publicabilidad).
- **Referencias hacia dentro:** `benches/encrypted_p99.rs` (consumidor del bench),
  `BENCHMARKS.md` §22 (fuente de los números).
- **Veredicto:** **cero cambios de código de producto**. Se tocaron el artefacto JSON y la
  documentación; `src/storage/**` no se modificó (era la zona del WIP ajeno que bloqueaba el
  27/11 y sigue fuera de este carril).

## Verificación

- `cargo check -p vantadb -j 2` → **OK** (29.2 s), el árbol compila: el bloqueo del 27/11 ya no existe.
- 6 corridas reales con `exit=0` en las seis (la de E3 cortó su grupo de criterion por el timeout
  del arnés **después** de escribir su línea `MEDIAN`, y así queda declarado en el artefacto).
- Auto-verificación del propio bench en las seis: `mode=plaintext wal_version=Some(3)` /
  `mode=encrypted wal_version=Some(5)`, `hits=10`, `ram_bound=ok` (el p50 en claro nunca superó
  el límite de 8 ms de publicabilidad).
- `python -c` de consolidación: 6 corridas parseadas, 3+3 afirmadas, deltas y bandas en
  `evals/results/encrypted_p99_2026-11-28.json`.

## Review (P2-01)

Tier: **Fast**. Verify: corrida real de las dos variantes con la auto-verificación del bench
(WAL v3 vs v5, hits, `ram_bound`), población afirmada (3+3 corridas parseadas de un artefacto,
`assert len(runs) == 6`), criterio fijado antes y su resultado declarado **incluso cuando es
inconcluso**, y el sesgo de máquina compartida declarado con la evidencia (rango del p99 en
claro). **approve**.
