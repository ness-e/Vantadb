---
title: "FIND-548: `reopen()` movía la reserva de ruta en dos pasos — otra hebra podía cogerle la ruta"
kind: task
status: completed
description: "Confirmado en HEAD: `reopen()` hacía `slot.take()` + `release_open_path` y DESPUÉS `reserve_open_path` de la ruta nueva, en dos secciones críticas. Ventana TOCTOU: otra hebra reserva la ruta y el `reopen` falla con `VANTADB_BUSY` sobre una ruta que el propio handle acaba de cerrar. Fix: `swap_open_path()` mueve la reserva bajo UN lock y es no-op si la ruta es la misma."
---

# FIND-548: `reopen()` liberaba la reserva antes de volver a reservarla

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-548`, modules & bindings · 🟢 Baja · 2-4h)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-548` (auditoría FFI + bindings 2026-10-21, L5)
- **Tipo:** bug de concurrencia (TOCTOU) en el binding Node
- **Zona:** `vantadb-node/**` (no toca el core)
- **Estado:** ✅ COMPLETED
- **Medición:** `cd vantadb-node && cargo test --lib reservation` → **3/3 ok** (`swap_with_the_same_path_keeps_the_reservation`, `swap_keeps_the_old_reservation_when_the_new_path_is_taken`, `reopen_moves_the_reservation_end_to_end`). La propiedad pre-fix (liberar antes de reclamar) se demostró con una sonda temporal que fallaba con «the old path was free while the new one was unclaimed»; se borró al pasar a verde. Sin claim de performance.

## Premisa de la fila

> entre las dos operaciones hay una ventana en la que la ruta queda libre: otra hebra puede reservarla y el `reopen` falla con `VANTADB_BUSY` sobre una ruta que el propio handle acaba de cerrar. Fix: reservar la nueva ruta **antes** de liberar la vieja, o hacer el swap atómico bajo el mismo lock.

## Re-verificación contra HEAD — **CONFIRMADA**

`git show HEAD:vantadb-node/src/lib.rs` (cuerpo pre-fix): `inner.slot.take()` + `release_open_path(&key)` en una sección crítica, y más abajo `reserve_open_path(k, read_only)` en otra. Dos locks, dos operaciones: entre ambas la ruta no la reserva nadie.

Dos defectos, no uno:
1. **Ruta distinta:** se libera la vieja antes de reclamar la nueva → ventana de doble-open real.
2. **Misma ruta (el caso por defecto de `reopen()`):** liberar y volver a reclamar la *misma* clave no tiene ninguna razón; el handle ya es el dueño. La ventana es gratuita.

## Fix

`swap_open_path(old, new, read_only)` (`vantadb-node/src/lib.rs:208`) hace las tres operaciones bajo **un** `open_paths()` lock:
- `old == new` → **no-op** (devuelve la clave; la reserva nunca sale del registro). El `reopen()` por defecto deja de tener ventana.
- ruta nueva ocupada → `Err(DatabaseBusy)` **sin** tocar `old`.
- si no, `remove(old)` + `insert(new)` atómicos.

`reopen()` ahora **toma** el slot bajo el lock del snapshot (`inner.slot.take()`, no `clone()`), de modo que esta invocación es la única dueña del release — la invariante de EGO-06 «cada handle toma su slot exactamente una vez» sigue en pie aunque un `close()`/finalizer concurrente gane la carrera. Secuencia: config → drain → close del engine → `swap_open_path` → open. Si el close falla, el slot se devuelve a `inner`; si el swap falla, se libera la clave vieja (esta invocación la posee) y el handle queda cerrado y limpio; si el open falla, se libera la clave nueva.

`busy_error(&Path, holder_reader)` extraído para que `reserve_open_path` y `swap_open_path` no dupliquen el mensaje (byte-idéntico al inline anterior).

## Contrato de verificación

```
cd vantadb-node
cargo test --lib                    # 23/23
cargo clippy --lib --no-deps -- -D warnings
cargo fmt -- --check
```
Los tres tests codifican la propiedad, no la implementación: (1) con la ruta nueva tomada por otro handle, `old` sigue reservada; (2) un swap con la misma clave no suelta el registro; (3) end-to-end con `connect`/`reopen` reales: mismo path → transparente y la ruta sigue siendo del handle; `reopen(Some(held))` → `VANTADB_BUSY` y el handle queda cerrado (`VANTADB_CLOSED`), sin robarle la reserva al otro handle.

## Review (P2-01)

- **Revisor:** `vanta-review` (contexto distinto al autor), dictamen inicial **changes-required**.
- **Enfoque:** re-ejecutó la premisa contra `git show HEAD:vantadb-node/src/lib.rs`, el contrato (`cargo test --lib`) y buscó interleavings de `reopen`/`close`/finalizer sobre `OPEN_PATHS`.
- **Hallazgo 1 (bloqueante, resuelto):** la primera versión usaba `slot.clone()` y liberaba el clon incondicionalmente → tras un `close()` concurrente el clon era una clave obsoleta y `reopen` podía liberar la entrada de **otro** handle (regresión frente a HEAD, que con `take()` liberaba como mucho una vez). **Corregido:** el slot se **toma** bajo el lock del snapshot y desaparecen los `inner.slot = None` (un único dueño del release).
- **Hallazgo 2 (resuelto):** no había test que ejercitase `reopen()`; sólo el helper. **Corregido:** `reopen_moves_the_reservation_end_to_end`.
- **Hallazgo 3 (resuelto):** el task file estaba `completed` sin bloque de review. Este bloque.
- **Hallazgo 4 (opcional, no aplicado):** transiciones `Some→None` / `None→Some` en `swap_open_path` sin test dedicado. La lógica es de tres líneas y quedó cubierta por el no-op y el caso «ruta tomada»; se deja anotado.
- **Nit aceptado:** el `Medición:` original citaba la sonda temporal (borrada). Ahora cita los tests durables.
- **Segunda pasada (re-review), FIND-548 aprobado**, con dos mejoras aplicadas: (O1) el restore del slot en el fallo de `close` es ahora **condicional** (`if inner.slot.is_none()`), para no pisar el slot que otro `reopen` concurrente ya instaló; (O2) el test end-to-end verifica además que la ruta vieja queda **libre** tras el `reopen` fallido (`connect(path_str)` OK), que es lo que promete el doc-comment.
- **Veredicto final:** aprobado con los cambios de arriba aplicados y verificados (`3/3`, `23/23`, clippy/fmt verdes).

## Notas
- El módulo de tests de `vantadb-node` **no compilaba en HEAD**: dos `db.put(json!(…))` con un solo argumento (la firma pasó a `put(record, vector)` en EGO-13). Arreglados aquí: sin ellos no corre ningún test del crate. No es un hallazgo nuevo, es el prerequisito de la verificación.
- `swap_open_path` queda como el único punto de movimiento de reservas.
- Borde pre-existente, sin cambio: `close()` concurrente con un `reopen` en vuelo sigue siendo error del usuario (cerrar y reabrir el mismo handle a la vez no tiene semántica definida).
- **No commiteado** (H-03).
