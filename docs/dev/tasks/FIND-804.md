---
title: "FIND-804 — el docstring del filtro enseña la composición racy"
kind: task
status: in-progress
description: "`DuplicatePreventionFilter` publicaba `is_duplicate` + `mark_processed` como el uso normal: dos adquisiciones del mismo lock, así que dos hilos pueden leer 'fresco' y ambos insertar. El primitivo atómico ya existía (`check_and_mark`). Se cambia el ejemplo publicado, se declaran los dos dominios de hash y se deja un test que demuestra la atomicidad."
tags: [vantadb, utils, duplicate-prevention, docs, concurrencia]
---

# FIND-804 — el ejemplo publicado era una carrera, y el primitivo atómico ya existía

## Metadata

- **Fuente:** `docs/dev/Backlog.md` `Media 2026-11-27` — `FIND-804` (fila retirada en el cierre de esta tarea).
- **Origen:** `FIND-607` (partida 2026-11-27) — **Ver:** `FIND-607`, `FIND-805`
- **Prioridad:** Media · **Tipo:** doc/contrato + guardián de concurrencia
- **Creado / cerrado:** 2026-11-30
- **Estado:** ✅ COMPLETED (local, sin push — Regla 7)
- **Archivos tocados:** `src/utils/duplicate_prevention.rs` (doc del tipo, doc de `check_and_mark` /
  `mark_processed` / `is_duplicate`, 2 tests) · `docs/dev/tasks/FIND-804.md` ·
  `docs/dev/Backlog.md` (fila retirada) · `docs/dev/avance/activo/core-engine.md`

## Impacto mapeado (Regla 0)

| Paso | Resultado |
|---|---|
| Archivo leído completo | `src/utils/duplicate_prevention.rs` (360 líneas) |
| Referencias salientes | `parking_lot::RwLock`, `twox_hash::XxHash64`, `serde` — ninguna cambia |
| Referencias entrantes (medido, `rg` sobre `*.rs`) | **Producción:** `src/sdk/api/memory.rs:1047` (`check_and_mark`), `tests/fastgate_and_group_commit_test.rs:238`. **`is_duplicate` / `mark_processed` / `block_role` / `is_role_blocked`: 0 llamadores fuera del propio módulo** (solo sus tests) |
| Veredicto | Cambio **solo de documentación + tests**. Cero cambio de comportamiento, cero riesgo para los dos llamadores de producción |

## Medición (antes)

```
src/utils/duplicate_prevention.rs:24-35   # el ejemplo publicado
    if !filter.is_duplicate(record_id) {
        filter.mark_processed(record_id);
        // Proceed with insert
    }
```

- `is_duplicate` (`:142`) hace `check_bits` → **una** adquisición de `bit_array.read()`.
- `mark_processed` (`:134`) hace `set_bits` → **otra** adquisición, de `bit_array.write()`.
- Entre las dos, cualquier otro hilo puede pasar por el mismo `if`. Es TOCTOU con el mismo lock, no con dos locks distintos (la fila original decía "locks distintos" y era falsa; eso ya lo corrigió `FIND-607-verificacion.md`).
- `check_and_mark` (`:151`) **ya existía** (añadido en `0488c7dc8`, 2026-11-03, 24 días antes de la fila) y hace test+set bajo **una** adquisición de `bit_array.write()`.
- Producción **nunca** compuso el par racy: usa `check_and_mark` (`src/sdk/api/memory.rs:1047`). El daño era el ejemplo: quien lo copiara reintroducía la carrera.

## Contrato y decisión

1. **El ejemplo publicado usa el primitivo atómico** (`check_and_mark`) y **se ejecuta** (era `no_run`): el ejemplo pasa a estar verificado por `cargo test --doc`.
2. **Los dos dominios de hash quedan declarados** en el tipo, con tabla:

   | Dominio | Entradas | Derivación |
   |---|---|---|
   | **bytes** | `check_and_mark` | `calculate_dual_hashes_bytes` |
   | **key** | `is_duplicate`, `mark_processed`, `is_role_blocked`, `block_role` | `calculate_hashes` (3 sales XxHash64) |

   Comparten el array de bits pero **no se ven entre sí**: marcar `42u128` no hace duplicado a `b"42"`. Mezclarlos pierde la protección en silencio.
3. **`check_and_mark` no cubre el caso del docstring** (que era un `u128`) y se dice con la razón: no existe `check_and_mark(u128)`. El mínimo propuesto, escrito en el doc, es hashear los bytes del id y usar el primitivo de bytes. **No se añade un método nuevo**: los dos únicos llamadores de producción ya están en el dominio de bytes y `is_duplicate`/`mark_processed` no tienen llamador fuera del módulo (`FIND-805` lo mide igual). Añadir API sin consumidor es deuda, no fix.
4. Cada método lleva ahora su dominio en su propio docstring (`mark_processed`, `is_duplicate`, `check_and_mark`), para que el aviso no dependa de leer el tipo.

## Verificación

- `cargo test -p vantadb --lib --features tui -- tui utils` → **28 passed, 0 failed**
  (incluye `check_and_mark_admits_exactly_one_of_n_racing_threads`,
  `key_and_byte_domains_do_not_see_each_other` y los tests previos del módulo).
- `cargo test -p vantadb --lib -- utils::duplicate_prevention` (feature set del gate, sin `tui`) →
  **10 passed, 0 failed**, incluido `the_racy_composition_the_doc_used_to_publish_admits_both_threads`.
- `cargo test -p vantadb --doc duplicate_prevention` → **1 passed** — el ejemplo publicado **corre**
  (antes era `no_run`, así que solo se compilaba).
- `RUSTDOCFLAGS="-D warnings" cargo doc -p vantadb --no-deps --lib` → **0 warnings**.

## RED — cómo se probó que el test tiene dientes

Un cambio de documentación no tiene RED *per se*, así que el RED se hace sobre el **guardián**, y
con la composición vieja **real**, no con una simulada: se añadió
`the_racy_composition_the_doc_used_to_publish_admits_both_threads`, que ejecuta el patrón que el
docstring publicaba (`is_duplicate` y después `mark_processed`) con una `Barrier` entre las dos
llamadas. Eso **no es un test flaky**: la barrera obliga a los dos hilos a haber leído antes de que
ninguno escriba, que es justo la intercalación que un multi-writer real consigue por suerte.

| Composición | Hilos | Admitidos | Test |
|---|---|---|---|
| `is_duplicate` + `mark_processed` (la publicada) | 2 con `Barrier` | **2** | `the_racy_composition_…_admits_both_threads` ✅ |
| `check_and_mark` (la nueva) | 8 con `Barrier` × 100 rondas | **1** | `check_and_mark_admits_exactly_one_of_n_racing_threads` ✅ |

El primer test queda como guardián permanente: si alguien "simplifica" `check_and_mark` a las dos
adquisiciones, el test de atomicidad falla y este explica por qué. No hizo falta tocar código de
producción para obtener el RED (el árbol es compartido con otros carriles).

## Estado

✅ COMPLETED (2026-11-30). Commit local, sin push (Regla 7).
