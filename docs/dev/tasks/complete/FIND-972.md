---
title: "FIND-972: la gobernanza de escrituras era opcional por construccion y su coste no estaba medido"
kind: task
status: completed
description: "Audit required por defecto (<storage_path>/audit.jsonl, fail-closed), memory_governance.strict/audit con valvulas, y el coste de gobernar medido en benches/memory_governance.rs."
---

# FIND-972

## Metadata

- **Estado:** ✅ COMPLETED
- **Fuente:** `docs/dev/Backlog.md` · plan `docs/dev/plans/2026-12-04-proof-of-write.md` (T2, T7, T8)
- **Commits:** `138e9a4e1` (T2 config + error) · `3d7989698` (T7 audit required) · `0ea250983` (T8 infra) · `c77c71c0a` (T8 medidas)
- **Medición:** `rg -n strict src/config.rs` → solo `strict_embeddings` **antes** → `memory_governance.strict` (default `true`) + `audit` (default `required`) **ahora**. `init_audit` devolvía `None` sin `audit_log_path` y degradaba a `warn!` → ahora el path por defecto es `<storage_path>/audit.jsonl`, un fallo del sink se guarda como estado del logger, y una escritura `required` devuelve `Err(AdmissionRejected { governance_unavailable })` **sin appender WAL**. `cargo test -p vantadb --lib audit_required` → **9/9**.
- **Coste medido** (`cargo bench --bench memory_governance`): `put_plain` p50 **0,997 ms** vs `put_governed` p50 **1,03 ms** → la gobernanza no añade coste medible a la superficie de memoria; `put_certified` p50 **1,18 ms** paga el sha256 del recibo.

## Criterio binario

`audit.jsonl` existe por defecto; path no escribible → `put` da `Err` y 0 frames WAL; `search` sigue funcionando; las 6 filas del bench tienen número. ✅
