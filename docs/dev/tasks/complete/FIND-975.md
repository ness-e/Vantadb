---
title: "FIND-975: la cuarentena solo se disparaba si el cliente lo pedia"
kind: task
status: completed
description: "Disparador automatico de cuarentena desde la admision: un instruction sin origen autorizado entra policy_match/system:admission, en put y put_batch."
---

# FIND-975

## Metadata

- **Estado:** ✅ COMPLETED
- **Fuente:** `docs/dev/Backlog.md` · plan `docs/dev/plans/2026-12-04-proof-of-write.md` (T3, T4)
- **Commits:** `88bc5fbea` (T3 put) · `047079180` (T4 put_batch)
- **Medición:** antes la cuarentena entraba solo con `input.quarantine == true` (`src/sdk/api/memory.rs:1255-1261`, batch `:1653`, `reason=explicit_write`) o a mano; ahora un `instruction` con origen ausente/no autorizado entra en cuarentena con `reason=policy_match` y `by=system:admission` desde la decisión de admisión (`Admission::Quarantine`), en `put` y en lote (cuarentena parcial: escribe, no cancela el lote). El flujo de revisión (`promote`/`reject`) ya existía y se reutiliza.
- **Tests:** `admission_put_quarantines_instruction_without_origin`, `admission_put_quarantines_instruction_with_untrusted_origin`, `admission_batch_quarantine_partial_writes` (en `cargo test -p vantadb --lib admission` → 39/39).

## Criterio binario

Un `instruction` sin origen autorizado queda en cuarentena automática, visible solo con `include_quarantined`, recuperable por `promote` y descartable por `reject`. ✅
