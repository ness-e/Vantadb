---
title: "FIND-307: el recibo no citaba el record_hash del frame WAL"
kind: task
status: completed
description: "append_with_frame expone el record_hash del frame recien escrito; el recibo de put_certified lo cita en la evidencia de la superficie wal."
---

# FIND-307

## Metadata

- **Estado:** ✅ COMPLETED
- **Fuente:** `docs/dev/Backlog.md` (VER-10) · `docs/api/WRITE_RECEIPTS.md` (límite declarado «not cited by hash»)
- **Commit:** `b085a8fa2`
- **Medición:** `git grep -n "record_hash=" HEAD -- src/attestation.rs` → **0** antes → **3** ahora; `rg -n append_with_frame src` → **14** (API crate-private). `append_with_frame` captura el hash del frame **antes** de `try_auto_rotate` (que resetea el chain head a génesis: leerlo después citaría un frame inexistente); `ShardedWal` mantiene el lock durante append+lectura; `StorageEngine::insert_with_frame` lo propaga; `put_certified` lo pasa a `build_write_receipt`. `cargo test -p vantadb --test write_receipts` → **12/12** (11/11 antes).
- **Límites declarados:** la cita vive en `evidence` (campo existente → sin cambio de API pública ni golden); verify no re-verifica el frame contra la cadena; no hay frame para dedup/reinforce/transacción buffereada/engine in-memory.

## Criterio binario

Un `put_certified` produce un recibo que cita el `record_hash` del frame WAL, con un test que lo fija (probado RED por mutación) y `verify_write_receipt` sigue pasando. ✅
