---
title: "FIND-823: el gate de clippy compila el WORKTREE, no el índice privado del commit"
kind: task
status: completed
description: "Cerrada el 2026-11-27: verify_staged.ps1 y el hook pre-commit ahora compilan el índice privado del commit en preparación, no el worktree."
---

# FIND-823

## Metadata

- **Fuente:** fila `FIND-823` del Backlog (retirada el 2026-12-17 con este registro de cierre)
- **Zona:** `dev-tools/verify_staged.ps1:22-29` · `.githooks/pre-commit`
- **Estado:** ✅ COMPLETED (2026-11-27, registrado en el Backlog como RESUELTO antes de retirarse)

## Contrato

El gate de `clippy` del pre-commit verifica el árbol del índice privado del commit en preparación (lo que se va a commitear), no los ficheros sueltos del worktree.

## Verificación

- Evidencia de cierre: la fila del Backlog quedó en estado `✅ RESUELTO (2026-11-27)` y `dev-tools/verify_staged.ps1` verifica contra el índice privado.
- Re-medición: `rg -n 'verify_staged|index' .githooks/pre-commit | Select-Object -First 5`.
