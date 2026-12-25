---
title: "FIND-497: la rotación del WAL no rola el epoch, así que un frame movido entre segmentos de la misma línea autentica"
kind: task
status: completed
description: "Premisa CONFIRMADA con test ejecutable: el identificador del AAD es el stem (estable en rotación, FIND-586) y el epoch viaja en el nonce del frame, así que un frame del segmento archivado injertado en el fresco en el mismo ordinal autentica. Exige un id por fichero en la cabecera (formato). Se documenta el límite y se pina con test."
---

# FIND-497: el epoch no se rola en la rotación — el binding del AAD es por línea, no por fichero

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-497`, core · Media · 1d)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-497` (auditoría profunda v0.9.0, 2026-10-20)
- **Esfuerzo:** 🟡 1 d · **Prioridad:** 🟡 Media
- **Tipo:** bug-fix / límite declarado (documentación + pin ejecutable; **no** cambia formato on-disk)
- **Creado / cerrado:** 2026-12-05
- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb --features encryption --build-jobs 4 -E 'test(wal_rotation_keeps_the_frame_bound_to_its_lineage_not_its_file)'` → **antes: 0 tests** (el pin no existía; `rg -n 'intra-fichero|lineage' src/wal.rs` → 0 hits) → **después: 1/1 passed**. Slice de regresión `-E 'test(vfile) or test(encrypted) or test(wal)'` → **216/216**.
- **Dep:** `FIND-586` (cerrado 2026-11-27: el AAD ya lleva la identidad del segmento).

## Premisa (CONFIRMADA, y acotada respecto de la fila)

La fila dice: *"el epoch de nonce es por artefacto y no se rola en la rotación: un frame movido entre segmentos con el mismo ordinal seguiría autenticando"*.

Con `FIND-586` en `HEAD` la premisa ya **no** es la de la fila al pie de la letra, y esto es lo que se midió:

1. **Entre shards hermanos** (`vanta.shard0.wal` ↔ `vanta.shard1.wal`): **cerrado**. El AAD lleva `identifier = wal_identifier(path)` = el stem antes de `.wal` (`src/wal.rs:151-160`), y el test `wal_v4_frame_cannot_be_moved_to_another_shard` (`src/wal.rs:4188`) lo pina.
2. **Entre segmentos de la misma línea** (archivado ↔ fresco tras la rotación): **abierto**, y es lo que la fila nombra. `rotate()` renombra `vanta.shard0.wal` → `vanta.shard0.wal.<millis>` (`src/wal.rs:1164-1185`); el stem **no cambia** (a propósito: `file_name()` rompería todos los segmentos rotados), el ordinal vuelve a 0 y el epoch no se rola porque es del artefacto y **viaja dentro del nonce de cada frame**. AAD idéntico ⇒ el frame autentica.

**Por qué no se "arregla" rotando el epoch** (opción (b) de la fila): el epoch con el que se reconstruye el AAD al leer sale del **nonce del propio frame** (`src/wal.rs:1764-1768`), no del estado del lector. Rotar el epoch al rotar el fichero no cambia los frames ya escritos: el frame movido sigue trayendo su epoch viejo y el AAD sigue cuadrando. La opción (b) de la fila, tal como está escrita, **no cierra el hueco**.

## Qué se hizo (opción (a) de la fila: documentarlo explícitamente)

- `src/wal.rs`: párrafo en `WAL_ENCRYPTED_FORMAT_VERSION` que dice, sin rodeos, que el binding es por **línea de segmento** y no por fichero físico, que la rotación no rola el epoch, y que cerrarlo exige un identificador aleatorio por fichero persistido en la cabecera (cambio de formato).
- `src/wal.rs`: test `wal_rotation_keeps_the_frame_bound_to_its_lineage_not_its_file` — escribe el segmento A (nodo 1), rota, escribe el fresco (nodo 2), **comprueba que el epoch del nonce no cambió** (los 8 primeros bytes del nonce son iguales en las dos cabeceras de frame: es la mitad de por qué el AAD cuadra), injerta el frame archivado sobre el fresco en el ordinal 0 y comprueba que **replay devuelve el nodo 1**: el frame movido autenticó. El segmento archivado se localiza con `wal_sharded::enumerate_rotated_segments` (no se reimplementa el escaneo).

El test **pina el límite**, no lo avala: si un formato futuro ata el frame a su fichero físico, el test debe **fallar** — la señal para actualizar la doc, no para relajar la aserción.

## Contrato de verificación

```
cargo nextest run --profile audit -p vantadb --features encryption --build-jobs 4 \
  -E 'test(wal_rotation_keeps_the_frame_bound_to_its_lineage_not_its_file)'   # 1/1
cargo nextest run --profile audit -p vantadb --features encryption --build-jobs 4 \
  -E 'test(vfile) or test(encrypted) or test(wal)'                            # 216/216
cargo fmt --check                                                             # 0
cargo clippy -p vantadb --all-targets -- -D warnings                          # 0
```

**Invariante que no se puede romper:** un WAL rotado sigue siendo legible (el identificador se deriva del stem, no del nombre con timestamp) — `wal_identifier` no se toca; y dos shards no comparten identidad.

## Gate D — evaluado, no disparado

No cambia la firma pública, no cambia el formato on-disk y no invalida ningún ADR de durabilidad: la decisión (documentar el límite, no atarlo al fichero) es exactamente la que el ADR-0057 D4 ya describe como binding *intra-fichero*. Un id por fichero **sí** sería Gate D (formato) y no se hizo.

## Deuda declarada

- **Cerrar el hueco de verdad** exige un identificador por fichero (random, persistido en la cabecera del segmento) — `feat!` de formato con Gate D. No entra en un lote de correcciones.
- **El pin cubre `WalWriter::rotate`**, no la rotación automática por tamaño (`try_auto_rotate`, `src/wal.rs:1196`). La propiedad es idéntica (mismo stem, mismo `crypto`, `record_count = 0`) y `try_auto_rotate` comparte el renombrado, pero no está pinada: un segundo caso con `max_segment_size` mínimo lo cerraría.
- **`FIND-498`** (AEAD dentro del lock) queda con decisión propia: ver `docs/dev/tasks/FIND-498.md`.

## Review

### P2-01 (contexto fresco, `vanta-review`) — pendiente de veredicto

Pendiente de veredicto (no registrado en este archivo).

## Fix a la fila

- La fila daba por hecho que rotar el epoch era una alternativa válida. **Medido: no lo es** (el AAD se reconstruye con el epoch del nonce del frame, no con el estado del lector). Queda para quien redacte la próxima revisión del Backlog.
