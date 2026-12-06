---
title: "FIND-243: `passStringToWasm0` trapea con argumentos no-string en la superficie directa de WASM"
kind: task
status: completed
description: "Reproducido en HEAD: `db.get(\"ns\", 5)` sobre la superficie directa de `vantadb-wasm` muere con `RuntimeError: memory access out of bounds` — el glue decodifica el `&str` ANTES de que corra Rust. Fix: los 17 parámetros string de la superficie de records/IQL toman `JsValue` y validan con `js_string_arg` → `TypeError` que nombra el argumento. El `.d.ts` escrito a mano mantiene `string`."
---

# FIND-243: el glue `passStringToWasm0` trapea con argumentos no-string

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-243`, modules & bindings · 🟡 Media · 1-2d)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-243` (DX-01, 2026-10-04; viva en HEAD 2026-11-27)
- **Tipo:** robustez de FFI (DX) — un argumento mal tipado corrompe memoria en vez de fallar
- **Estado:** ✅ COMPLETED
- **Medición:** `node repro.mjs` contra `wasm-pack build --release` de HEAD → `get("ns", 5) -> RuntimeError: memory access out of bounds`; `delete("ns", {})` → lo mismo. Con el fix, los mismos casos → `TypeError: key must be a string (got number)` / `namespace must be a string (got object)`, y la instancia sigue viva. Sin claim de performance.

## Premisa de la fila

> un consumidor directo de `vantadb-wasm` (`Client.get("ns", 5)`) todavía trapea — `passStringToWasm0` con no-string → `len=undefined` → `__wbindgen_realloc` con ptr inválido → `RuntimeError`. Opciones: (a) endurecer la superficie directa (firmas `JsValue` + coerción/validación en Rust); (b) issue upstream a wasm-bindgen.

## Re-verificación contra HEAD — **CONFIRMADA**

`rg -n "pub fn (get|delete)\(" vantadb-wasm/src/lib.rs` → firmas `&str` intactas; `git ls-files vantadb-wasm/pkg` → 0 (la ruta `pkg/…_bg.js:1551` de la fila es glue generado, no versionado).

La reproducción corre contra el build generado (`vantadb-wasm/pkg`, junction desde `vantadb-ts/node_modules`), no contra una copia instalada. Antes del fix: `RuntimeError: memory access out of bounds`. Es un trap de WebAssembly, no una excepción de tipo: no se puede `catch` por tipo, no nombra el argumento y deja al caller con un `RuntimeError` donde corresponde un `TypeError`. (La instancia **sobrevive**: re-medido en el review, tres traps seguidos y el cliente siguió operando; el daño es el diagnóstico, no la muerte del módulo.)

Por qué no se arregla dentro del cuerpo: el glue decodifica el `&str` (`passStringToWasm0`) **antes** de entrar a la función; un guard interno llega tarde. Hay que cambiar el tipo del parámetro.

## Fix

- `js_string_arg(value, arg)` (`vantadb-wasm/src/lib.rs:2803`): `as_string()` o un `js_sys::TypeError` que nombra el argumento y su `typeof`.
- Endurecidos los **17 parámetros string** de la superficie de records / IQL / grafo: `get`, `delete`, `forget`, `list`, `count`, `delete_by_filter`, `supersede`, `similar_to_key`, `query`, `parse`, `get_node`, `delete_node`, `recover_archived_nodes`, `graphrag_search`, `reindex_hnsw_from_text`, `insert_node`, `generate_snippet`. La validación corre **antes** de `enter(&self.op_gate)`, así que un argumento inválido no consume un slot del gate.
- `generate_snippet` devuelve `Option`, no `Result`: un argumento malo es «sin snippet», nunca un trap.

El tipo público **no cambia**: el paquete publica el `.d.ts` escrito a mano (`vantadb-wasm/src/vantadb_wasm.d.ts`, inyectado en `pkg/` por `dev-tools/build-wasm-types.mjs`), que ya declara `get(namespace: string, key: string)`. El `.d.ts` generado es artefacto (`git check-ignore` → `pkg/.gitignore:1:*`). Por eso el commit **no** lleva `!`.

## Contrato de verificación

```
cd vantadb-wasm && wasm-pack build --release && wasm-pack test --node   # 30/30
cd .. && cargo clippy -p vantadb-wasm --target wasm32-unknown-unknown --all-targets -- -D warnings
cd vantadb-ts && npx vitest run      # 28 files / 420 tests
cd vantadb-ts && npx tsc --noEmit
```
`tests/find243.test.ts` (33 casos): matriz `number | undefined | null | object | array | boolean | bigint | symbol` × `get`/`delete`, **14 filas con el nombre del argumento en el mensaje** (una por método endurecido; un intercambio de argumentos compila —ambos son `String`— y sólo el mensaje lo caza), el caso de `generate_snippet` (best-effort: `null`, no throw), el `String` boxeado (rechazado a propósito) y un round-trip que prueba que la instancia sobrevive a los rechazos.

## Review (P2-01)

- **Revisor:** `vanta-review` (contexto distinto), dictamen inicial **changes-required** sobre `js_string_arg`/`get`/`delete` (el código era correcto; lo que faltaba era cobertura y alcance).
- **Hallazgo 1 (resuelto):** `status: completed` sin bloque de review. Este bloque.
- **Hallazgo 2 (resuelto):** el alcance original (sólo `get`/`delete`) dejaba `list`, `count`, `get_node` —los métodos de lectura que nombra la fila— trapeando. **Corregido:** barrido de los 17 parámetros string de records/IQL/grafo.
- **Hallazgo 3 (resuelto, decisión documentada):** un `String` boxeado (`new String("x")`) era aceptado por el glue `&str` y ahora se rechaza. Se rechaza a propósito —es un objeto, no un `string`, y detectarlo exigiría reflejar `String.prototype` en cada argumento rechazado— y queda cubierto por un test que lo declara intencional.
- **Hallazgo 4 (resuelto):** el test cubría sólo `5` y `{}`. Ahora es una tabla con `undefined`, `null`, `Symbol`, `bigint`, objeto y array (los dos primeros son los que produce un caller real).
- **Segunda pasada (re-review, resuelta):** el encabezado del test afirmaba que el `String` boxeado «sigue funcionando» — lo contrario de lo que prueba y de la decisión registrada; corregido. Y la cobertura declarada («un caso por método») era cierta para 8 de 17: ahora son 14 filas con aserción del **nombre del argumento**, más el caso de `generate_snippet`. Nit aceptado: «mata la instancia» era falso (la instancia sobrevive al trap; lo que falta es el `TypeError`) — corregido en el task file y en el test.
- **Hallazgo 5 (aceptado como coste declarado):** un parámetro `&str` prestaba la string JS; la ruta nueva asigna un `String` de Rust por argumento. Va anotado con `ponytail:` en `js_string_arg`; el beneficio es un error correcto en vez de un trap.
- **Veredicto final:** aprobado con los cambios aplicados y verificados.

## Scope declarado (lo que queda fuera)

Siguen con `&str` sólo los parámetros que **no** son identidad de record ni texto de query: rutas del host (`open`, `connect_persistent`, `connect_idb`, `connect_worker`, `worker_read/write/delete`, `export_namespace`/`export_all`/`import_file`/`bulk_import`) y las aristas del grafo (`add_edge`/`add_edge_weighted`: `source_id`, `target_id`, `label`). Tienen exactamente el mismo trap; el helper ya existe, así que endurecerlos es mecánico. **PROXIMO_STEP** para el orquestador: abrir fila `FIND-*` (no puedo editar `docs/dev/Backlog.md` en esta lane) **o** resolverlo de una vez con el shim JS que el revisor propuso (`dev-tools/fix-wasm-pkg-files.mjs` ya parchea el `pkg/` post-build: envolver los exports restantes ahí endurece a todos sin tocar firmas Rust).

## Notas
- Los tests JS importan `vantadb-wasm` (la dependencia declarada), no una ruta relativa al `pkg/`: es exactamente lo que ve un consumidor directo.
- `cargo check --tests` requirió convertir ~50 call sites de test a `JsValue` (`.into()`); semántica idéntica. `tests/wasm_tests.rs` sólo compila acá (esa suite es browser-only por diseño y `wasm-pack test --node` la saltea); los 30 tests inline sí corrieron.
- **No commiteado** (H-03).
