---
title: "FIND-920: contador de reconstrucciones por particion - el rebuild deja de necesitar un timestamp que interpretar"
kind: task
status: active
description: "El test del rebuild afirmaba 'el spec vuelve a coincidir', y una reescritura solo-de-estado tambien lo satisfacia, porque el unico observable era rebuilt_at_ms. Se exponen tres contadores monotonos (texto, derivado, sparse) en OperationalMetricsSnapshot, incrementados en el borde de materializacion de los postings. El test falla antes del cambio y pasa despues sin leer un timestamp."
---

# FIND-920: el índice expone cuántas veces se reconstruyó

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-920`)
- **Origen:** review P2-01 de `FIND-829`, hallazgo **M-1** (2026-11-30) · **Ver:** `FIND-829`, `FIND-121`
- **Estado:** ✅ COMPLETED (2026-11-30) — commit `fbd720aae`

## Por qué el observable era el problema, y no el test

El review cazó que el test del rebuild afirmaba *"el spec vuelve a coincidir"*, y **una reescritura solo-de-estado también lo satisfacía**. La causa no estaba en el test: **el observable correcto —¿se re-materializaron los postings?— no lo exponía ninguna API**. Lo único consultable era `rebuilt_at_ms`, un timestamp que hay que interpretar. Un test escrito contra un observable equivocado pasa siempre.

De las **siete** aserciones vacuas de la sesión, **ninguna la cazó un test**: todas un review o una medición.

## El cambio

`OperationalMetricsSnapshot::{text_index_rebuilds, derived_index_rebuilds, sparse_index_rebuilds}` — contadores monotónicos, más `record_{text,derived,sparse}_index_rebuilt()`.

**Dónde se incrementan, y por qué exactamente ahí:** en el **borde de materialización** de cada partición, justo después del `write_backend_batch` que escribe los postings —

- `impl_rebuild.rs:45-51` (derivado), `impl_rebuild.rs:212-218` (texto), `impl_sparse_index.rs:313-318` (sparse)

y **nunca** donde se estampa el `rebuilt_at_ms`. El camino que satisfacía la aserción vieja —un `ensure_*_current_with` que toma la rama `else if !has_state`— **no entra a la función de rebuild**, así que no incrementa. Contar en `impl_index.rs` (la zona que la fila nombraba) habría replicado el observable equivocado con otro nombre.

## Verificación (RED antes, GREEN después)

```
RED (incremento sin cablear): "the writable reopen must REBUILD the postings
      (text_index_rebuilds 0 -> 0)"  → el test FALLA
GREEN: el mismo test pasa, sin leer un timestamp en ningún punto
```

- `cargo test -p vantadb --features encryption --lib serialization` → **268 passed**.
- `cargo test -p vantadb --features encryption --lib metrics::` → **71 passed**.
- `cargo clippy -p vantadb --features encryption --lib --tests` → 0.

## Contrato público (declarado, y **verificado el 2026-12-01**)

**3 campos y 3 funciones nuevas** en `vantadb::metrics` — aditivas, mismo idioma que `FIND-121`. Son **superficie pública**, así que `tests/api/public-api.txt` se actualizó por **inserción ordenada** (6 líneas, 0 borrados).

> **El riesgo quedó cerrado, no declarado.** Con `nightly` en la máquina se corrió el verificador real:
>
> ```
> cargo test -p vantadb --test public_api -- --ignored
> test public_api_snapshot_matches_committed_file ... ok   (63,21 s)
> ```
>
> Es el mismo test que el job `public-api-snapshot` corre en `main`, y estaba `#[ignore]` desde `develop`: **nadie lo había ejecutado**. La edición a mano era correcta — ahora está medido, no supuesto.


## Un flaky ajeno, medido y no tocado

La corrida completa `--lib --features encryption` da **2867 passed, 9 failed**; los nueve **pasan en aislamiento** y con `--test-threads=1`. Son **colisiones de estado compartido** en tests de imagen HNSW (`left: 9, right: 8` en bytes de cabecera), no de este cambio. No se tocaron ni se taparon: es una fila que hay que abrir si vuelve a aparecer en CI.

## Delta declarado

Los contadores **no se muestran** en el panel del monitor (`src/tui/monitor.rs`, fuera de zona). Añadir cuando alguien mire el monitor y los eche en falta.
