---
title: "FIND-928: el recall pagaba 1,9 s por construir el proveedor para rankear 0 vectores - cerrado en las dos mitades"
kind: task
status: active
description: "El reparto puso el 98,9 % en la puerta del proveedor (1885,8 ms) con 0 registros con vector usable. Cerrado en dos mitades: la guarda en auto_recall evita llamar al hook y el handler dejó de construir el proveedor por peticion (hook perezoso). Medido: pool sin vectores 1 -> 0 construcciones y 1242 ms -> 0,7 ms; pool con vectores 2 -> 1."
---

# FIND-928: la puerta del proveedor, cerrada en las dos mitades

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-928`)
- **Origen:** carril de `FIND-121` (2026-12-01) · **Ver:** `FIND-927`, `FIND-906`
- **Estado:** ✅ COMPLETED (2026-12-01) — commits `775e64ee8` (reparto), `34eed1fc6` (guarda), `bdb1d272f` (hook perezoso)

## El reparto (mitad 1: medir)

| pieza | p50 | % |
|---|---|---|
`get_embedding_provider()` + `is_synthetic()` (carga ONNX) | **1 885,8 ms** | **98,9 %** |
`embed_query` real (forward, dim 384) | 53,2 ms | 2,8 % |
persona · scenes · pool L1 | ≤0,1 ms | 0,0 % |
**total frío** | **1 906,4 ms** | |

Suma: 1 885,8 + 53,2 = 1 939,0 contra 1 906,4 → residuo **−32,6 ms (−1,7 %)**, menor que el ruido entre procesos. Y el hallazgo: **0 registros con vector usable** ⇒ `semantic_ran` falso, `effective_mode = keyword`, **1,9 s + 53 ms para rankear 0 registros**.

## Mitad 2a: la guarda, en el cuerpo del recall

`vector_arm_state(records) -> Available | EmptyPool | NoUsableVectors`, un pase lineal sin allocs; `search_records` lo consulta **antes** de tocar el hook.

| pool | p50 | llamadas al hook |
|---|---|---|
**sin** vector, hook que duerme 1 900 ms | **0,1 ms** | **0** |
**con** vector, mismo hook | **1 900,4 ms** | **1** |

La fila "con vector" existe **para que la guarda no pueda aprobar no embebiendo nunca**. Equivalencia probada: `assert_eq!(with_hook, without_hook)` sobre el `RecallResult` completo. Un test fija que el predicado coincide con el filtro de la ruta de lectura (5 casos) ⇒ **no es una segunda fuente de verdad**. `EmptyPool` y `NoUsableVectors` se distinguen con su propio `debug!`.

## Mitad 2b: el handler dejó de construir por petición

`query_embed_hook()` ya devolvía una closure; lo que la hacía no perezosa eran dos líneas que construían el proveedor para preguntar `is_synthetic()`. Ahora la construcción ocurre **dentro**, en su primera llamada, que la guarda filtra.

| pool | construcciones por recall — antes | después |
|---|---|---|
**sin** vector | **1,00** | **0,00** |
**con** vector | **2,00** | **1,00** |

Primera recall sin vectores: **1242,4 ms → 0,7 ms**. Siguientes: 0,3-0,9 ms.

## Lo que se decidió NO hacer

- **Caché**: `FIND-121` midió **0 aciertos en 50 consultas reales**; cachear 1,9 s no arregla un coste por proceso.
- **Prefetch**: movería la puerta, no la quitaría, y sólo sirve si el estado caliente sobrevive.
- **Predicado público en `vanta-memory`**: habría duplicado la noción de "qué namespaces escanea el recall". El hook perezoso lo evita y **no toca superficie pública**.

## Verificación

`cargo test -p vanta-memory --lib` → **434 passed** con los 5 tests de la guarda · `--test find927_lazy_embed_hook` **2/2** (y **falla sobre el código viejo**) · clippy y fmt limpios en las dos crates.

## Residual, con su dueño

El **binario instalado** es `v0.9.0`, anterior a `FIND-706`: medir el servidor vivo mide el release. Acción de release (`vanta-lead`), declarada en `FIND-927`.
