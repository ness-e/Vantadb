---
title: "FIND-486 - comentario obsoleto en el app de desktop (retirada)"
kind: task
status: completed
tags: [vantadb, docs, retrospective, wave-0]
---

# FIND-486: retirada por premisa muerta

## Metadata
- **Plan file:** [2026-12-04-correcciones-lote.md](../plans/2026-12-04-correcciones-lote.md)
- **Creado:** 2026-12-04
- **Estado:** ✅ COMPLETED — retirada: el defecto no existe en `HEAD`

## La fila del Backlog
> Comentario obsoleto en el app de desktop: dice que `LocalOnnxProvider::new` "siempre funciona" porque cae a
> `feature-freez/desktop/src-tauri/.../embed.rs`

## El defecto, verificado
```
Test-Path feature-freez        -> False
```
El directorio `feature-freez/` **no existe en `HEAD`**: era el worktree de escritorio, retirado del árbol principal. El fichero que la fila cita tampoco existe, así que no hay comentario que corregir.

## Contrato
`Test-Path feature-freez` devuelve `False` y `git log --oneline -1 -- feature-freez` está vacío desde el de-bloat → no hay premisa que ejecutar.

## Por qué se retira y no se marca WONTFIX
No es una decisión de producto: es una fila cuya premisa (un fichero concreto) dejó de existir. Retirarla es lo mismo que cerrar un bug que el refactor ya borró.

## Deuda
Ninguna. Si el worktree de escritorio vuelve, el defecto vuelve con él y la fila debe renacer citando el path nuevo.
