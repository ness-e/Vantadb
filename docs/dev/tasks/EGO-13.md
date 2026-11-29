---
title: "EGO-13: vectores por Float32Array en el binding Node - medido, gana con vectores anchos"
kind: task
status: in-progress
description: "put/putBatch/search/graphragSearch aceptan Float32Array (cero copia en graphrag) y el bench A/B en el mismo binario mide el borde: ruido a 384d, -8.5%/-5.6% p50 a 1536d. Queda la mitad PyO3 (que la fila ya descarta) y medir la presión de GC."
id: EGO-13
---

# EGO-13 (parcial, mitad napi): vectores por `Float32Array`

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (fila `EGO-13`, `PARCIAL-REAL`)
- **Origen:** Ego `VDB-REQ-04` (2026-10-10) · **Ver:** `EGO-07`, `PERF-09` (cold-start, no confundir)
- **Esfuerzo:** fila 🔴 1-2 sem; este slice (sólo napi) 🟡 3 h · **Creado:** 2026-11-29
- **Estado:** ⏳ IN PROGRESS — la mitad napi está; el resto es la fila del Backlog.

## Premisa (medida en HEAD antes de tocar)

```
rg -c "Float32Array" vantadb-node/src   -> 0
get_f32_vec  (vantadb-node/src/lib.rs:1967) recorre Value::Array con as_f64()
graphrag_search(query_vector: Option<Vec<f64>>)  -> f64 por elemento
```

## Lo implementado

- **`put(record, vector?: Float32Array)`** y **`putBatch(records, vectors?: Float32Array[])`**:
  el buffer tipado **reemplaza** `record.vector` (documentado en el docstring). En el batch los
  largos deben coincidir, o error explícito.
- **`search(request, abort?, query_vector?: Float32Array)`**: reemplaza `request.query_vector`.
- **`graphragSearch(..., query_vector: number[] | Float32Array, ...)`**: `Either<Vec<f64>,
  Float32Array>` — la rama tipada es **cero copia** (borrow de la slice f32; el `number[]` sigue
  pagando el narrowing f64→f32 con guarda de rango).
- **`typed_vector(buf, key)`** (`vantadb-node/src/lib.rs`): las mismas guardas que el path serde
  (`MAX_VEC_DIM` + finitud, ahora con el índice del elemento inválido en el mensaje).
- Todo es **aditivo**: la forma `record.vector: number[]` sigue funcionando byte-idéntica, así
  que ningún llamador existente cambia.

## Medición (bench A/B en el mismo binario, Regla 9/11)

`vantadb-node/bench/bench-typed-vectors.mjs` — mismos datos, mismo proceso, misma ruta del
motor: sólo cambia la codificación. p50/p95/p99 por tabla y JSON en stdout.

| forma | op | p50 plain → typed | p95 | p99 |
|---|---|---|---|---|
| 2000 records, **384d**, batch 100 | `put_batch` | 128.18 → 125.96 ms (**−1.7%**) | 165.09 → 160.62 | = |
| 2000 records, 384d | `search` | 2.35 → 2.36 ms (**+0.4%**) | 2.76 → 2.86 | 2.91 → 3.24 |
| 800 records, **1536d**, batch 100 | `put_batch` | 195.05 → 178.49 ms (**−8.5%**) | 250.98 → 204.60 | = |
| 800 records, 1536d | `search` | 3.38 → 3.19 ms (**−5.6%**) | 4.66 → 4.34 | 5.44 → 4.56 |

**Lectura honesta:** a 384d el borde **no** es el cuello (`put_batch` −1.7%, dentro del ruido
entre corridas; `search` +0.4%). La ventaja aparece con vectores **anchos**, donde hay 4× más
elementos que empaquetar: −8.5% / −5.6% a 1536d. El tamaño de `put_batch` es n=8 lotes, así que
ese −8.5% es el número más débil de la tabla; el de `search` (n=200) es el que sostiene el claim.
**La presión de GC de V8 que la fila postula no está medida** — el bench mide latencia de borde,
no asignación transitoria; eso queda abierto.

## Tests

`vantadb-node/tests/ego13-typed-vectors.test.ts`, 7 casos: misma forma que `number[]`, el tipado
gana sobre `record.vector`, batch con un buffer por registro, largo desparejo rechazado, `search`
ordena igual (mismo ranking y scores), `graphragSearch` acepta el buffer, NaN rechazado con el
índice. `npm test` → **89/89** (eran 82).

**Frescura del `.node`** (lección del push que se cayó ayer): `npm run build` → el binario pasó de
8 462 336 B (03:43) a 8 506 880 B (03:59); el test "el tipado gana sobre `record.vector`" sólo
puede pasar con el binding nuevo, porque JS ignora argumentos de más y devolvería `[9,9,9,9]`.

**RED declarado, no medido contra el binario viejo:** reconstruir el `.node` anterior cuesta ~8
min de build release y se decidió no pagarlo; la evidencia de que el path es nuevo es el tamaño
del binario + los dos casos que sólo existen con esta implementación (mensaje de largo desparejo
y precedencia del buffer). Es la verificación más débil de las cuatro filas, y se declara así.

## Delta que queda (la fila NO se cierra)

1. **Presión de GC en V8**: medir asignación transitoria (no latencia) para el `number[]` de
   `putBatch`. Sin eso, la premisa de la fila sigue sin confirmar.
2. **Migrar los objetos de entrada a `#[napi(object)]`** con el vector como
   `Either<Vec<f64>, Float32Array>` en el campo (en vez del parámetro paralelo). Da el mismo
   cero-copia sin un segundo argumento, pero reescribe la superficie de `MemoryInput`/
   `SearchRequest` y toca 89 tests: fuera del alcance de este carril.
3. La mitad **PyO3** sigue fuera por decisión del owner (Python ya usa el buffer protocol).
