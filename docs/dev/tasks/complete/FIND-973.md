---
title: "FIND-973: no existia politica de admision de escrituras"
kind: task
status: completed
description: "src/admission.rs puro + memory_governance + Error::AdmissionRejected; gates en put/put_certified/put_batch/merge/supersede/import con AdmissionToken compile-time."
---

# FIND-973

## Metadata

- **Estado:** ✅ COMPLETED
- **Fuente:** `docs/dev/Backlog.md` · plan `docs/dev/plans/2026-12-04-proof-of-write.md` (T2, T3, T4, T5)
- **Commits:** `138e9a4e1` (T2 módulo + config + error) · `88bc5fbea` (T3 put/put_certified) · `047079180` (T4 put_batch) · `8f7baaf6e` (T5 lifecycle + token)
- **Medición:** `rg -i admission src` → solo el presupuesto de **query** (`governor.rs`, `executor.rs`, `cost_estimator.rs`, `duplicate_prevention.rs`) **antes** → `src/admission.rs` (módulo puro, solo `use std::fmt`) con `evaluate`, `WriteIntent`, `Admission`, `Provenance`, `RejectionCode`, más el `AdmissionToken` privado (sin `Clone`/`Default`, único constructor `admit_write`) que hace que `engine.insert`/`batch_insert_with_opts` de la superficie gobernada no se alcancen sin pasar por admisión **ahora**.
- **Tests:** `cargo test -p vantadb --lib admission` → **39/39** (IA-1..IA-8, determinismo IA-5, allowlist inamovible §4.2, all-or-nothing IA-4, cuarentena parcial, válvula `strict=false`).

## Criterio binario

La tabla §3.2 está cubierta por tests; un `Reject` nunca devuelve `Ok`, no appendea WAL ni muta estado; el token impide añadir una mutación sin admisión. ✅
