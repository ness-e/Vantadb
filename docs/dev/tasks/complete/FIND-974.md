---
title: "FIND-974: no habia clasificacion contenido-vs-instruccion"
kind: task
status: completed
description: "ContentKind + accesores MemoryRecord::content_kind()/origin() sobre metadata reservada, y los 6 escritores del pipeline declaran su procedencia."
---

# FIND-974

## Metadata

- **Estado:** ✅ COMPLETED
- **Fuente:** `docs/dev/Backlog.md` · plan `docs/dev/plans/2026-12-04-proof-of-write.md` (T6)
- **Commit:** `c9782a0d9`
- **Medición:** `rg -n 'content_kind|record_kind' src/sdk/types/record.rs` → **0** antes → `ContentKind` (`#[non_exhaustive]`) + `MemoryRecord::content_kind()`/`origin()` reusando `crate::admission::{CONTENT_KIND_KEY, ORIGIN_KEY}` ahora. Los 6 escritores del pipeline declaran: `capture`/`dream`/`persona`/`scenes` → `content`; `skills`/`seed` → `instruction` + `vanta-memory:<origen>`.
- **Tests:** `cargo test -p vantadb --test quarantine_containment` → **28/28** (incluye `import_roundtrip_preserves_content_classification`); accesores en `record.rs` (ausencia/no-string → `unclassified`).

## Criterio binario

`instruction` sin origen → cuarentena `policy_match`; allowlist OK → admitido; export/import preserva; registros viejos → `unclassified` (sin migración). ✅
