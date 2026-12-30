---
title: "FIND-549: el \"zero-copy\" del vector en WASM era una copia — comentario y docs con un claim falso"
kind: task
status: completed
description: "Confirmado: `memory_record_to_js` hace `Float32Array::new_with_length` + `copy_from` = ArrayBuffer nuevo + memcpy; no hay `Float32Array::view` en el crate (0 hits), así que no hay bug de aliasing. El defecto es el claim: \"zero-copy vector\" en el comentario, bloque `ponytail:` y dos comentarios del SDK TS. Fix: prosa corregida + test que fija la semántica real (copia)."
---

# FIND-549: el «zero-copy» del vector en WASM no lo era

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-549`, modules & bindings · 🟢 Baja · 1h)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-549` (auditoría FFI + bindings 2026-10-21, L6)
- **Tipo:** claim de rendimiento falso en código + docs del binding (no es bug de correctitud)
- **Estado:** ✅ COMPLETED
- **Medición:** `rg -n "Float32Array::view|Uint8Array::view" vantadb-wasm/src` → **0 hits**; `vantadb-wasm/src/lib.rs:2673-2674` → `new_with_length(...)` + `arr.copy_from(&sanitized)` (asignación + memcpy). Contrato de **comportamiento**: `vantadb-ts/tests/find549.test.ts` afirma `vector.buffer.byteLength === vector.length * 4` → un view sobre el heap wasm reportaría el heap entero (MB), no `len*4`. **Sin número de performance**: no se midió aquí, así que no se publica ninguno (Regla 9/11).

## Premisa de la fila

> el código asigna un `Float32Array` nuevo y copia dentro, pero los comentarios y el bloque `ponytail:` describen un beneficio que la implementación no entrega. El riesgo de aliasing queda descartado; lo que hay es un claim de rendimiento falso. Fix: corregir el comentario (o implementar la vista real).

## Re-verificación contra HEAD — **CONFIRMADA** (y el fix correcto es la prosa)

| Pieza | Estado |
|---|---|
| ¿Hay view sobre memoria lineal? | **No.** `Float32Array::new_with_length` + `copy_from` → ArrayBuffer nuevo por record. Cero `Float32Array::view` / `Uint8Array::view` en el crate. |
| ¿La vista real es viable? | **No sin gestionar la vida del buffer.** `Float32Array::view` es `unsafe`, aliasa el heap wasm y queda colgando en el próximo `memory.grow`; el valor devuelto vive más que la llamada. Implementarla sería peor, no mejor. |
| ¿Dónde estaba el claim? | `memory_record_to_js` («zero-copy vector»), el bloque `ponytail:` (que decía «zero-copy (js_sys::Float32Array + copy_from)» — se contradecía en la misma línea), `vantadb-ts/src/types.ts:88,314` y `guards.ts:127`. |

## Fix

Prosa que describe lo que el código hace, con el coste real declarado:
- `vantadb-wasm/src/lib.rs:2668` — «This is a COPY, not a view (FIND-549)», con el porqué (un view aliasa el heap y queda colgando en el `memory.grow`).
- `vantadb-wasm/src/lib.rs:2833` — el bloque `ponytail:` deja de decir zero-copy y declara el coste por vector: **un `Vec<f32>` saneado + el `Float32Array` + 1 memcpy**. No se afirma «una sola asignación» porque hay dos, y el paso de saneado (NaN/Inf → 0.0) recorre el vector siempre.
- `vantadb-ts/src/types.ts:88,314` — el `Float32Array` que sale es buffer nuevo, no view.
- `vantadb-ts/src/guards.ts:126-131` — el guard no copia **nada**: en el backend WASM el vector de entrada se deserializa elemento a elemento en un `Vec<f32>` (serde-wasm-bindgen). Ni copia masiva de entrada ni zero-copy de heap.

Cero líneas de lógica cambiadas. No hay Red→Green sobre un comentario; el test que se agrega fija la **semántica** para que un futuro «zero-copy real» tenga que actualizar prosa y contrato a la vez.

## Contrato de verificación

```
cd vantadb-ts && npx vitest run tests/find549.test.ts    # 1/1
```
`expect(vector).toBeInstanceOf(Float32Array)`, `length === 3`, `buffer.byteLength === length * 4`, `Array.from(vector) === [0.5, 0.25, -0.75]`.

## Review (P2-01)

- **Revisor:** `vanta-review` (contexto distinto), dictamen **changes-required**.
- **Hallazgo 1 (bloqueante, resuelto):** el reemplazo de `guards.ts:127` introdujo un claim **nuevo** falso —«the backend does one bulk copy into its own buffer»—; la entrada va por `serde_wasm_bindgen::from_value`, una conversión por elemento (`de.rs:19-23`, `:517-521`), sin `copy_from` de entrada. **Corregido:** la prosa ahora dice deserialización elemento a elemento y ausencia de copia masiva.
- **Hallazgo 2 (resuelto):** `status: completed` sin bloque de review. Este bloque.
- **Hallazgo 3 (resuelto):** el bloque `ponytail:` comparaba contra «N Reflect/allocs por vector»; serde-wasm-bindgen no llama `Reflect` por elemento (un `Array::new()` + un push por elemento). **Corregido** en los dos sitios del código (`:2635` y `:2833`).
- **Hallazgo 4 (resuelto):** citas del task file apuntaban a líneas pre-edición. Re-apuntadas a `2668`/`2673-2674`/`2833`.
- **Hallazgo 5 (opcional, no aplicado):** `vantadb-ts/src/__tests__/vanta.test.ts:222` conserva `it("passes on Float32Array (zero-copy path)")`. A escala del guard es defendible —el guard no copia— y renombrarlo obligaría a añadir `expect.hasAssertions()` a ese fichero; se deja como está para no ensanchar el diff.
- **Hallazgo 6 (aceptado):** el `pkg/` local que corría el test se regeneró después; el rebuild final (`wasm-pack build --release` + `build-wasm-types.mjs`) precede a la corrida de 420/420 que cierra esta tarea.
- **Recomendación futura (no aplicada, fuera de alcance):** `rec` es propio, así que `vector.iter_mut()` sobre el vector del record eliminaría la segunda asignación y volvería literal el claim de «1 alloc + 1 memcpy».
- **Veredicto final:** aprobado con los cambios aplicados.

## Notas
- El test **no** es un benchmark: verifica la forma del buffer (copia vs. view), no tiempos.
- `vantadb-node` también dice «zero-copy» de su `Float32Array` (EGO-13): ahí el typed array cruza el boundary napi como tipo, pero napi igual materializa un `Vec<f32>`. No se toca en esta fila (otro binding, otro claim).
- **No commiteado** (H-03).
