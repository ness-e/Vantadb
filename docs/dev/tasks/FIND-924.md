---
title: "FIND-924: los tests de imagen HNSW compartian el entorno del proceso, no un fichero"
kind: task
status: active
description: "Los tests que fallaban solo en paralelo (7 u 9 segun el interleaving) no compartian fichero, ni tempdir, ni static: escribian VANTADB_ENCRYPTION_KEY con std::env y key_material_from_env la relee en persist/load. Un remove_var vecino cambiaba la rama a v8 o v9 (left 9, right 8). Arreglado con #[serial]: 2871/7 failed -> 2878/0, dos veces."
---

# FIND-924: el recurso compartido era el entorno, no la imagen

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-924`)
- **Origen:** carril de `FIND-920` (2026-12-01), que lo midió y **no lo tapó**
- **Estado:** ✅ COMPLETED (2026-12-01) — commit `b65eb1cf5`, 2 ficheros, +32 líneas

## La premisa, y por qué el número original era 9

El carril de `FIND-920` midió **9 failed** en `--features encryption`; este carril midió **7**. La diferencia no es un error de nadie: **el conjunto depende del interleaving**. Los siete de esta corrida, todos de `index::serialize::file::encryption_tests`:

```
hnsw_corrupt_image_is_detected_and_rebuilt
hnsw_engine_writes_an_encrypted_image
hnsw_image_cannot_be_copied_from_another_database
hnsw_index_roundtrip_encrypt_decrypt
hnsw_persist_mmap_writes_the_ciphertext
hnsw_rebuild_from_vstore_still_works
hnsw_search_finds_the_same_neighbours_with_an_encrypted_image
```

⇒ no hay "una lista de nueve que memorizar": hay **12 tests que comparten un recurso**, y la unión expuesta es el módulo entero.

## La causa, medida

No es un fichero de nombre fijo, ni un `tempdir` compartido (cada test ya usa el suyo), ni un `static`:

> **`VANTADB_ENCRYPTION_KEY`, variable de entorno de proceso.** Los 12 tests la escriben y borran con `std::env::set_var`/`remove_var`, cada uno con **su** clave (`0x11`, `0x22` … `0x99`, y dos la borran), y `key_material_from_env()` (`src/index/serialize/crypto.rs:357-372`) la lee **en el momento de `persist`/`load`**, no al arrancar el test.

Así que un `remove_var` vecino, entre la escritura de un test y su `persist_to_file`, cambia la rama: imagen cifrada **v9** o plana **v8**. Eso es exactamente `left: 9, right: 8`.

## El arreglo, y por qué `#[serial]` es honesto aquí

El recurso **es único de proceso**: la tabla de entorno lo es por definición, y `persist_to_file` **no ofrece punto de inyección de clave por imagen** (`key_material_from_env()` construye un `Config::default()` internamente). No hay forma de "no compartirlo" sin cambiar la API de producción.

Y no es una elección aislada: la crate ya usa `#[serial]` en `config.rs`, `executor.rs`, `governor.rs` y `llm.rs`, y su lock por defecto es **global**, así que coordina entre módulos — cosa que el `ENV_LOCK` privado de `cli_handlers/encryption.rs` no hace.

**Ninguna aserción cambió.** Los 15 pasan aislados igual que antes.

## Segunda ola, misma causa

Con los 12 serializados apareció uno nuevo: `tests::persist_and_load_roundtrip` persistía esperando plano, un test serializado tenía la clave puesta → imagen v9, y al llegar el `remove_var` antes del load → `None` → panic `"load should succeed"`. Por eso también quedaron serializados los que persisten **y** cargan con la clave ambiente en ambos extremos: ése, `test_mmap_sync_failure_preserves_image` (`failures`, `failpoints`) y `core.rs::{sync_to_mmap_preserves_data, persist_and_load_round_trip}`.

## Medición

| | |
|---|---|
Antes | `cargo test -p vantadb --lib --features encryption` → **2871 passed / 7 failed** |
Después | la misma suite **dos veces seguidas** → **2878 passed / 0 failed** en las dos |
Aislamiento | **15/15** por nombre exacto (`--exact`) |
`cargo fmt -p vantadb -- --check` | exit 0 |
El comando exacto del hook `clippy` | **EXIT 0** |

**No depende de la carga:** se reprodujo en la **primera** corrida en solitario, sin segundo carril. Es *scheduling intra-proceso*.

## Residuo declarado, con su fila

El mismo recurso lo mutan **sin serializar** `src/crypto.rs::test_from_env_not_set` (`remove_var` desnudo) y `src/cli_handlers/backup.rs::restore_of_an_encrypted_backup_without_a_key_explains_the_requirement` (`set_var` desnudo). No fallaron en dos corridas completas, pero son **la misma clase** → `FIND-930`.
