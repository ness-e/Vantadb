---
title: "FIND-926 — verificar expectativas antes de dejar el commit en la historia"
kind: task
status: completed
tags: [vantadb, harness, helper, commit]
---

# FIND-926: una expectativa equivocada dejaba un commit en la rama

## Metadata
- **Plan file:** [2026-12-03-estabilizacion-ci.md](../plans/2026-12-03-estabilizacion-ci.md)
- **Creado:** 2026-12-03
- **Estado:** ✅ COMPLETED (rollback); el reordenamiento completo queda como deuda

## Blast Radius
- **Callers:** todos los carriles que commitean (el helper es la única puerta de escritura).
- **Implicación:** un fallo aquí **pierde commits**. El cambio se limitó a la salida, no al flujo.

## El defecto, medido
Siete commits el 2026-12-03 (`0a82a4b0e`, `dbbedf0ef`, `957d88733`, `90bbcd732`, `0b82…`) se crearon correctamente y el helper imprimió `FAILED` después. El commit quedaba en la historia y corregirlo exigía **otro commit**, porque la regla prohíbe `amend`.

## Contrato
Con una `-ExpectPresent` que no se cumple: **`HEAD` no se mueve** y el helper nombra el fichero y el motivo.

## Steps
### Step 1 (hecho antes, `FIND-965`) ✅
- Filas nuevas del Backlog sin `Medición:` se rechazan **antes** de `commit-tree` (`b15cd023f`). Probado con `FIND-999`.

### Step 2 (este cambio): rollback del `update-ref` ✅
- **Archivo:** `dev-tools/git-commit-isolated.ps1` (`:1135-1160`)
- **Acción:** en las dos salidas de fallo (verificación que no pudo correr, y expectativas no cumplidas), `git update-ref -m "rollback…" HEAD $headBefore $newCommit` antes del `exit`. El commit queda **huérfano** (inocuo, `git gc` lo recoge) y la rama no lo gana.
- **Por qué así y no reordenando:** mover 230 líneas (con hooks en medio) antes de `commit-tree` es un cambio de plomería en el fichero que garantiza que no se pierdan commits. El rollback consigue el mismo efecto observable con un diff de 20 líneas.

## Verificación
Prueba real con una expectativa imposible sobre `release-plz.toml`:
```
FAILED: 1 expectation(s) unmet at ae776bcd2 (exit class 1).
  HEAD was rolled back to e07ff10d7 - no commit was added to the branch.
HEAD despues: e07ff10d7   ✅ INTACTO
```

## Deuda declarada
El reordenamiento "canónico" (verificar contra `$treePlanned` antes de crear el commit) **no se hizo**. Hoy el commit se crea y se revierte; el efecto para el usuario es el mismo, pero existe un objeto huérfano. Si se hace, `<tree>:<path>` resuelve igual que `<commit>:<path>`, así que sólo cambia el origen del SHA y el orden.
