---
title: "FIND-545: DiskNodeHeader::vector_offset cambió de significado y su doc-comment quedó obsoleto"
kind: task
status: completed
description: "El campo pub de un struct pub significa dos cosas: dirección de fichero en un segmento plano (node_offset+64) y offset dentro del blob descifrado (64) en uno cifrado. Doc-comment reescrito con ambas semánticas y un test que las pina. Los ADRs (accepted) y el guard de index_port quedan como deuda fuera de zona."
---

# FIND-545: `DiskNodeHeader::vector_offset` — dos semánticas, un doc-comment obsoleto

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-545`, core · Media · 1d)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-545` (auditoría FFI + bindings del 2026-10-21, M9 y §4)
- **Esfuerzo:** 🟡 1 d · **Prioridad:** 🟡 Baja
- **Tipo:** bug-fix de contrato documental + pin ejecutable (aditivo, sin break)
- **Creado / cerrado:** 2026-12-05
- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb --features encryption --build-jobs 4 -E 'test(vector_offset_is_a_file_address_in_plaintext_and_in_blob_when_encrypted)'` → **antes: 0 tests** (el pin no existía y el doc-comment decía solo *"Offset to vector data in the MMap file"*) → **después: 1/1 passed**; slice `test(vfile) or test(encrypted) or test(wal)` → **216/216**. `cargo fmt --check` → 0; `cargo clippy -p vantadb --all-targets -- -D warnings` → 0.
- **Dep:** `FIND-509` (**cerrada el 2026-12-05**: `try_read_header` ya reporta la causa).

## Premisa (CONFIRMADA en su núcleo, acotada en sus dos colas)

La fila dice tres cosas:

1. **`vector_offset` cambió de significado entre 0.8.0 y 0.9.0 y el doc-comment quedó obsoleto.** — **CONFIRMADO.** En `HEAD`, el doc-comment del campo (`src/node/disk.rs:16` en el árbol previo a esta tarea) decía `/// Offset to vector data in the MMap file` y el campo es `pub` en un struct `pub` (`src/lib.rs`), mientras que en un segmento cifrado vale `ENCRYPTED_PAYLOAD_OFFSET` (= 64, el tamaño del header) y **no** es una dirección de fichero (`src/storage/vfile.rs:117-124`, `:1827-1835`). Un consumidor Rust directo (p. ej. `vantadb-pro`) lee el campo con la semántica equivocada.
2. **Los ADRs describen solo la semántica de texto plano.** — **CONFIRMADO** (`ADR-0032:63,91,150`, `ADR-0049:243`), pero ambos están `status: accepted` (`ADR-0032:4`, `ADR-0049:4`) ⇒ **inmutables** (`docs/dev/architecture/adr/README.md:15`): la regla del proyecto es nota de supersesión, no edición. Fuera de lo que puede cerrar un lote de correcciones sin decisión del owner.
3. **`index_port::full_vector_from_bytes` es `pub` y asume la semántica vieja (riesgo latente).** — **CONFIRMADO** (`src/index_port.rs:314-341`: `bytes.get(start..end)` con `checked_add`/`checked_mul`, donde `start = header.vector_offset`). `File` lo evita con un override (`src/storage/vfile.rs:2098-2117`), así que el riesgo es para un consumidor externo. **Fuera de la zona de este grupo** ⇒ deuda.

## Qué se hizo

- `src/node/disk.rs`: doc-comment del campo reescrito con **las dos semánticas** explícitas (dirección de fichero vs offset en-blob, con el valor concreto 64), el efecto de confundirlas (bytes equivocados, `bounds-checked`, sin UB y **sin error**) y **cómo desambiguar: sólo `VectorStoreRef::is_encrypted()`** — leer la cabecera con `File::try_read_header` sirve para saber si se pudo leer, **no** para saber qué significa el campo.
- `src/storage/vfile.rs`: test `vector_offset_is_a_file_address_in_plaintext_and_in_blob_when_encrypted` que hace el doc **ejecutable**:
  - segmento plano → `vector_offset == node_offset + 64`;
  - segmento cifrado → `vector_offset == ENCRYPTED_PAYLOAD_OFFSET` y `!= node_offset + 64`;
  - `ENCRYPTED_PAYLOAD_OFFSET == size_of::<DiskNodeHeader>()` (el 64 no es mágico: es el header).

Si alguien vuelve a cambiar la semántica del campo, el test falla y obliga a actualizar la doc y los lectores antes de relajar la aserción.

## Contrato de verificación

```
cargo fmt --check                                                              # 0
cargo clippy -p vantadb --all-targets -- -D warnings                            # 0
cargo nextest run --profile audit -p vantadb --features encryption --build-jobs 4 \
  -E 'test(vector_offset_is_a_file_address_in_plaintext_and_in_blob_when_encrypted)'  # 1/1
cargo nextest run --profile audit -p vantadb --features encryption --build-jobs 4 \
  -E 'test(vfile) or test(encrypted) or test(wal)'                              # 216/216
```

**Invariante que no se puede romper:** el layout on-disk no cambia (el campo es el mismo, `repr(C, align(64))`, 64 B); sólo cambia lo que dice su documentación y lo que un test exige de ella.

## Gate D — evaluado, no disparado

No se renombra el campo ni `full_vector_from_bytes`: renombrar `pub fn` es cambio de superficie pública (golden `tests/api/public-api.txt:3864`) y dispararía Gate D. La fila ofrecía "renombrar **o** exigir el `NodeBytes`" como alternativa; ambas son cambios de API fuera de zona.

## Deuda declarada (con destino)

- **ADRs `accepted`** (`ADR-0032`, `ADR-0049`): necesitan **nota de supersesión** del owner que diga que `vector_offset` tiene dos semánticas desde 0.9.0. Editar un ADR aceptado está prohibido por la regla del propio repo.
- **`index_port::full_vector_from_bytes`** (`pub`, `src/index_port.rs:314`): riesgo latente intacto — sigue aceptando un header cifrado y leyendo bytes equivocados en silencio. Es de otro carril (fuera de la zona de G2): **fila `FIND-*` propuesta** con el mismo texto de la fila 545, apuntando a `src/index_port.rs`.
- **`src/index/search/layer.rs`** ya se arregló en `FIND-509` (el `madvise` se salta el segmento cifrado).
- **No retirar la fila del Backlog con este cierre:** `docs/dev/Backlog.md:472` sigue `🆕 Pendiente` y dos de sus tres verificaciones (ADR + `full_vector_from_bytes`) quedan abiertas. El orquestador puede **partirla** en dos filas: una cerrada (doc-comment + pin, esta) y una viva (ADR + guard de `index_port`). `Backlog.md` está congelado para este grupo (un solo escritor).

## Review

### P2-01 (contexto fresco, `vanta-review`) — pendiente de veredicto

Pendiente de veredicto (no registrado en este archivo).
