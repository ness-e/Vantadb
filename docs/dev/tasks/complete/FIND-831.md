---
title: "FIND-831: el rollback de una txn restaura el KV y no deja el nodo indexado"
kind: task
status: completed
description: "El op-loop de commit_transaction desindexaba el id antes de aplicar el insert, así que un fallo posterior dejaba la fila restaurada en el KV e invisible para get(). El arreglo no captura el offset previo: deja de desindexar."
id: FIND-831
---

# FIND-831: el rollback de una txn restauraba el KV y no re-indexaba el nodo

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-831`)
- **Origen:** review P2-01 de `FIND-222` (R1, al verificar) · **Ver:** `FIND-222`
- **Esfuerzo:** 🟡 2-4 h · **Creado:** 2026-11-29
- **Estado:** ✅ COMPLETED — test RED→GREEN, área `storage::engine` 444/444, `certified_delete` 17/17.

## Premisa (medida en HEAD, con test)

El op-loop de `commit_transaction` hacía `hnsw.remove_node(node.id)` **antes** de
`apply_insert_with_txn`. Si un op posterior del mismo txn fallaba, el rollback restauraba
los bytes previos del KV pero nada devolvía la entry del índice (la pending op se descarta
con `pending_hnsw_batch.clear()`), así que `get(id)` contestaba `None` para una fila viva.

Medición de la premisa (aserción nueva sobre el test existente de `FIND-222`, sin tocar código):

```
cargo test -p vantadb --lib txn_rollback_restores_the_previous_payload
panicked at src\storage\engine\tests\find222_prefetch_race.rs:207:
FIND-831: the rollback must leave node 2 indexed, or get() answers None
for a row that is still in the KV
test result: FAILED. 0 passed; 1 failed
```

## Contrato: dejar de desindexar, no capturar el offset

La fila proponía capturar el `storage_offset` previo y re-añadirlo en el rollback. Se
descartó por dos razones medidas en el código:

1. **`CPIndex::add` ya hace upsert in-place** para un id existente (`validate_node`,
   `src/index/graph/core.rs:331-336`: sobrescribe `bitset`/`vec_data`/`storage_offset` y
   conserva las capas). Es el mecanismo del que ya depende `apply_insert` no-txn
   (`src/storage/engine/insert.rs:648-655`), que **no** desindexa antes.
2. Re-añadir exigía reconstruir `bitset` + `vector` + offset. El puerto
   `VectorStoreRef` expone `storage_offset_of` y `stored_vector`, **no** el `FilterBitset`;
   reconstruirlo desde el header del vstore lo **trunca a 128 bits**
   (`write_node_to_vstore` persiste `header.bitset = node.bitset.to_u128()`,
   `src/storage/ops.rs:92`), así que un tenant de >128 bits perdía su filtro.

Dejando la entry anterior en su sitio, el rollback no necesita re-indexar nada: el índice
ya apunta al offset viejo y el KV restaurado es el mismo de antes del txn. El invariante
—"una entry que existía antes del commit sigue existiendo después del rollback"— se cumple
sin capturar estado y sin pérdida de información.

**Coste aceptado (`ponytail:`):** en el path de éxito, un overwrite por txn actualiza el
nodo en su sitio en vez de re-insertarlo en el grafo (mismas vecindades, mismo nivel), que
es exactamente lo que hace `insert()` no-txn. La calidad de vecindad tras un overwrite con
vector muy distinto es la misma que ya tenía el path no-txn; un `rebuild_derived_indexes`
la recupera.

## Steps

1. ✅ RED: aserciones nuevas en `txn_rollback_restores_the_previous_payload`
   (`lookup_index_offset(2).is_some()` + `get(2) == Some("old")`), falla en HEAD.
2. ✅ GREEN: borrar el `remove_node` especulativo en `commit_transaction`
   (`src/storage/engine/txn.rs`), con comentario que ancla el porqué.
3. ✅ Aserción de cache: `!contains_key(&2)` → "el cache no contiene el payload rechazado"
   (contenido, no presencia) — la nota que dejó `FIND-222` queda cumplida.
4. ✅ Verify: `storage::engine` 444/444 · `certified_delete` 17/17 · `nextest audit`.

## Por qué la aserción nueva es MÁS fuerte, no más laxa

`!contains_key(&2)` medía una **ausencia** que sólo se sostenía porque `get(2)` no
encontraba la fila (el defecto): pasaba en verde con el bug y habría fallado con el
comportamiento correcto si el payload restaurado se cacheaba. La aserción nueva mide el
**contenido** (`el cache no contiene "new"`) y se apoya en dos aserciones positivas que
antes no existían: la entry del índice está (`lookup_index_offset(2).is_some()`) y la fila
se sirve (`get(2) == Some("old")`). Antes la propiedad "nunca se sirve el payload
rechazado" era **vacuamente cierta** (no se servía nada); ahora es una propiedad real.
