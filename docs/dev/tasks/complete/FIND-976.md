---
title: "FIND-976: no habia evidencia reproducible del flujo completo de recibos y cuarentena"
kind: task
status: completed
description: "Ejemplo publico examples/rust/proof_of_write.rs (10 PASS deterministas) + test de flujo e2e tests/proof_of_write_flow.rs."
---

# FIND-976

## Metadata

- **Estado:** ✅ COMPLETED
- **Fuente:** `docs/dev/Backlog.md` · plan `docs/dev/plans/2026-12-04-proof-of-write.md` (T9, T10)
- **Commits:** `9d560f7a1` (T9 ejemplo) · `e6941986c` (T10 flujo)
- **Medición:** antes el ejemplo de `docs/api/WRITE_RECEIPTS.md:84-119` usaba hashes `"…64 hex chars…"` y ninguno de los 4 `examples/` tocaba recibos ni cuarentena → ahora `cargo run --example proof_of_write` imprime **10 PASS** deterministas (2 corridas idénticas; sin rutas ni timestamps en las líneas PASS), con build en frío ~**4,4 min** (< 10 min); `cargo test -p vantadb --test proof_of_write_flow` → **1/1** (write → recibo con `record_hash` del frame → verify → rechazo sin WAL ni registro → cuarentena → promote/reject → audit encadenado + Merkle → export/import con `content_kind`/`origin` preservados).

## Criterio binario

El claim se puede ejecutar en <10 min y el flujo completo queda fijado por un test que falla si una etapa deja de citar evidencia. ✅
