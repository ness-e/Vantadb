---
title: "FIND-399: nombres de workflow viejos en documentacion viva"
kind: task
status: completed
description: "Barrido de referencias activas a 5 runbooks renombrados y a workflows inexistentes; residuo = allowlist historica. Commit 57a4bf705."
---

# FIND-399

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md` (Task 15)
- **Estado:** ✅ COMPLETED
- **Commit:** 57a4bf705

## Contrato

Los nombres viejos de workflow quedan solo en la allowlist histórica y los runbooks renombrados con sus inbound links.

## Verificación

- Re-medición de la fila: `rg -o 'heavy-certification|gate-docs-21|gate-docs\.yml|sec-codeql|ci-rust-10|fuzz-40|heavy-bench-nightly' docs -g '*.md'` (sin archive/plans/tasks/avance/reviews/research/CHANGELOG) → 112 en 21 ficheros → 53 en 9 (residuo histórico declarado).
- Renombres: `gate-docs-21.md→docs-gates.md`, `sec-codeql-30.md→platform-ops.md`, `heavy-certification-50.md→certification.md`, `heavy-bench-nightly-51.md→nightly.md`, `ci-rust-10.md→ci-rust.md`.
- Gates: `gen-index --check` ✅ · markdownlint ✅ · `check-docs`/`check-links` solo rojos pre-existentes ajenos.
- Review P2-01: degradado (sin tool `subagent` en el carril), escalado al owner.
