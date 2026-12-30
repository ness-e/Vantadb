---
title: "EGO-13: vectores por Float32Array en el binding Node - bulk copy (no cero-copia), bench ruido-dominado"
kind: task
status: completed
description: "put/putBatch/search/graphragSearch aceptan Float32Array (bulk copy: un memcpy, no cero-copia) y el bench A/B en el mismo binario no reproduce una mejora: ruido-dominado a 384d y 1536d en la re-medición 2026-12-24. Queda la mitad PyO3 (que la fila ya descarta) y medir la presión de GC."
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
  Float32Array>` — la rama tipada evita el serde por elemento (borrow de la slice f32 + un
  `memcpy`; el `number[]` sigue pagando el narrowing f64→f32 con guarda de rango). Ver
  Slice 2026-12-24.
- **`typed_vector(buf, key)`** (`vantadb-node/src/lib.rs`): las mismas guardas que el path serde
  (`MAX_VEC_DIM` + finitud, ahora con el índice del elemento inválido en el mensaje).
- Todo es **aditivo**: la forma `record.vector: number[]` sigue funcionando byte-idéntica, así
  que ningún llamador existente cambia.

## Medición (bench A/B en el mismo binario, Regla 9/11)

> **Registro histórico 2026-11-29** (máquina/estado de esa corrida): NO reproducido en la
> re-medición 2026-12-24 — el delta es ruido-dominado y los signos cambian entre corridas.
> Ver «Slice 2026-12-24».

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

## Slice 2026-12-24 (plan batch-03 · Task 6) — claim corregido y bench re-medido

- **Claim «cero-copia» → «bulk copy» (un `memcpy`)** en los 3 sitios del binding:
  `src/lib.rs:524-529` (`put`), `:1211-1213` (`graphrag_search`), `:2423-2431`
  (`typed_vector`), más el espejo generado `index.d.ts:513-516` y el comentario
  de cabecera del test. `rg "zero-copy" vantadb/native` sólo deja la negación
  explícita («not zero-copy»).
- **`to_vec()` NO se elimina** (decisión con evidencia): `Float32Array::as_ref()`
  presta memoria del JS (`napi-3.12.0/src/bindgen_runtime/js_values/arraybuffer.rs:686-691`);
  el motor consume `Vec<f32>` owned y la llamada cruza `spawn_blocking`
  (`'static + Send`) en los 5 métodos. napi 3.12 no expone transferencia de
  ownership del typed array, y sostener el préstamo en otro hilo aliasaría
  memoria que JS puede mutar (el `as_mut` del crate lo documenta como UB). La
  copia masiva es el mínimo posible; sin `Red→Green`: la dirección de entrada no
  es observable desde JS (copia y cero-copia devuelven lo mismo).
- **Bench re-medido** (`node bench/bench-typed-vectors.mjs`, 3 corridas): 384d
  `put_batch` 403.53→199.07 y 182.18→160.74 ms; `search` 1.71→2.29 y 1.39→1.62 ms;
  1536d (`--records 800 --dim 1536 --searches 200`) `put_batch` 359.17→364.75,
  `search` 3.56→3.71 ms. **No reproduce** la tabla 2026-11-29 (allí 1536d era
  −8.5%/−5.6%; acá +1.6%/+4.2%): ruido dominante, sesgo de orden (plain siempre
  primero, typed después en el mismo proceso) y n=8/20 lotes en `put_batch`.
  Ningún número de esta tabla sostiene un claim de mejora; la presión de GC
  sigue sin medir.
- **Verificación:** `cargo check -p vantadb-node` ✅ (el selector literal del
  plan `-p vantadb_native` no existe: `[package] name = "vantadb-node"`,
  `[lib] name = "vantadb_native"`) · `cargo clippy -p vantadb-node -- -D warnings`
  ✅ (`--all-targets` falla por 32 `expect_used` preexistentes del módulo de
  tests, ninguno en líneas tocadas) · `cargo fmt --check` ✅ · `npm test` 89/89 ✅ ·
  `rg -c "Float32Array" vantadb/native/src` → 14 (sin cambio) · suma de
  `rg -c "^\s*(it|test)\(" vantadb/native/tests` → 89 (sin cambio).
- **NOTICED BUT NOT TOUCHING:** la guarda `MAX_VEC_DIM`+finitud sigue duplicada en
  3 sitios (`get_f32_vec`, `get_opt_f32_vec`, `typed_vector`). Consolidarla es
  cambio de código: los 89 tests corren contra el `.node` prebuilt, así que
  exigiría un rebuild release (~8 min) para verificarse. Cero ganancia
  funcional → se deja para una fila propia.

## Review (P2-01) — 2026-12-24

- **Revisor:** `vanta-review` (subagente, contexto fresco, sesión `ses_d596b2979ffen6VtfFU8Var2fc`)
  · **Veredicto: changes-required** sobre el registro (el cambio del binding quedó aprobado).
- **Premisa (H-07):** confirmada por el revisor re-ejecutando `rg`: 14 usos de `Float32Array`,
  suma 89 tests, y `typed_vector` = `as_ref()` + `to_vec()` = un bulk copy.
- **Hallazgo 1 (resuelto):** el frontmatter y `:33` seguían afirmando «cero copia» / «gana con
  vectores anchos» / «−8.5%/−5.6%» → corregidos; la tabla 2026-11-29 quedó marcada como
  registro histórico no reproducido.
- **Hallazgo 2 (handoff, NO tocado acá):** la fila del plan (`2026-12-21-batch-03…:44`) dice
  `cargo check -p vantadb_native`, que no existe como package (`[package] name =
  "vantadb-node"`). El plan file no está en la zona exclusiva de esta tarea y lleva WIP sin
  commit de otro carril (fila FIND-1122) → lo corrige el orquestador.
- **Hallazgo 3 (fuera de alcance):** `docs/dev/architecture/adr/ADR-0025-zero-copy-arrow-deferred.md:51`
  afirma cero-copia en napi; ADR histórico → follow-up.
- **Hallazgo 5 (declarado):** el revisor re-resolvió `vantadb/native/Cargo.lock` al correr cargo
  sin `--locked`; el lock se restauró a HEAD antes del commit.

## Cierre final GC y docs (2026-12-27)

- **Bench GC (`vantadb/native/bench/bench-typed-vectors.mjs`, `--expose-gc`, 3 rondas alternadas, buffers preconstruidos):**
  - **384d:** `put_batch` p50 `166.69 → 158.45 ms` (`-4.9%`), `search` p50 `1.18 → 1.12 ms` (`-5.1%`), pico heap `put` `13619.43 → 6720.77 KB` (`-50.7%`), `search` `13186.02 → 6663.18 KB` (`-49.5%`), `external` `0 KB`.
  - **1536d:** `put_batch` p50 `344.76 → 323.11 ms` (`-6.3%`), `search` p50 `3.81 → 3.66 ms` (`-3.9%`), pico heap `put` `29991.67 → 28614.45 KB` (`-4.6%`), `search` `26491.56 → 26716.33 KB` (`+0.8%`), `external` `0 KB`.
- **Docs actualizadas:** `docs/user/operations/BENCHMARKS.md` §33 y `vantadb/native/README.md` (documentado techo `bulk copy`, `#[napi(object)]` diferido por breaking sobre 89 tests).
- **Tests:** `npm --prefix vantadb/native test` → **`13 files / 89 passed`**. `check-links` `0` broken markdown, `check-docs` `GATING: all clear`.
- **Review P2-01 Fast (`dcbd0d20-e733-4062-b17d-830fa45aa057`):** **`APPROVE`**.
