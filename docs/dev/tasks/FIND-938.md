---
title: "FIND-938: el gate Rust clasifica cada rojo contra el tip que viaja, en vez de juzgar el arbol a ciegas"
kind: task
status: active
description: "El pre-push bloqueaba un push por dos tests sin commitear de otro carril. Se eligio atribuir, no callar: verify.ps1 recibe -ScopeTip y clasifica cada fallo de nextest contra los ficheros que viajan. Rojo de un fichero que no viaja no bloquea (y el paso se reporta PARTIAL, nunca verde); rojo que viaja sigue bloqueando. 14/14 autotests, incluidas dos mutaciones del clasificador."
---

# FIND-938: atribuir en vez de callar

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-938`)
- **Origen:** push bloqueado por WIP ajeno (2026-12-01) · **Ver:** `FIND-921`, `FIND-923`
- **Estado:** ✅ COMPLETED (2026-12-01) — commit `8a16d3be2`

## El diseño, y por qué no el otro

De los dos caminos del enunciado se eligió **atribuir**, no acotar el build a un worktree aislado (eso exige un build completo; coste anotado en `verify.ps1:27-33`).

| pieza | antes | ahora |
|---|---|---|
`fmt` | rango ✅ | rango ✅ |
`nextest` | árbol, rojo **indistinguible** ❌ | árbol, **cada fallo clasificado contra el tip** ✅ |
`check`/`clippy`/`audit`/`deny` | árbol ❌ | árbol, **declarado**: el hook **nombra** qué ficheros difieren del tip |
`SKIP` nuevo | `SKIP=nextest` apagaba todo | **ninguno**: deja de bloquear sólo lo que **no viaja**, y el paso se reporta `PARTIAL` |

**`PARTIAL` es la clave:** un gate que deja pasar un rojo tiene que decir que no midió, no poner verde.

## Verificación: los dos sentidos, y los bordes

| caso | resultado |
|---|---|
Rojo en fichero **untracked** del árbol | `EXIT 0` + `1 failure(s) are NOT a verdict on this push` + `PARTIAL` |
Rojo en fichero **commiteado y limpio** | `EXIT 1` + `ARE a verdict on this push: … [travels]` |
Mezcla (uno ajeno + uno que viaja) | **rojo**, probado como fixture |
Fail-closed | sin `-ScopeTip`, junit ausente **o stale** (freshness por `LastWriteTimeUtc`), drift de `Cargo.toml/Lock`, nombre de test que no mapea a fichero, error de compilación en path que sí viaja → **bloquea** |

**El gate puede fallar (mutaciones):** `-ScopeSelfTest` **14/14**; con el clasificador ciego → **2/14 rojos**; con el clasificador que nunca bloquea → **3/14 rojos**. Los fixtures usan un `git init` real y un junit real, no asserts sobre constantes.

**Y el hook no se rompe:** `bash -n` limpio, hook completo con argumentos sintéticos de pre-push, y `check-harness-contract` 12/12.

## Límites declarados, y son tres puertas del mismo bug

1. **La atribución es por fichero de test, no por crate.** WIP ajeno en un **módulo padre** (`src/x/mod.rs`, `tests/mod.rs` que añade `mod other;`) puede romper un test cuyo fichero es limpio: ese rojo **sigue bloqueando**. Cerrarlo exige un worktree aislado (build completo), coste declarado y descartado.
2. **`downstream` sigue siendo de árbol y sin atribución** — la tercera puerta → `FIND-941`.
3. **`check`/`clippy` no tienen atribución posible sin mentir sobre una crate**: se quedan de árbol, pero el hook ahora **nombra** los ficheros que difieren del tip antes de correrlos, y la salida que sugiere es `SKIP=<gate>`, no `SKIP=nextest`.
