---
title: "FIND-223 - el workaround delete+put de dream promote ya no existe"
kind: task
status: completed
description: "Refutada: el delete+put de `promote_dream_run` y el comentario stale 'only refreshed by inserts of Hot nodes' los retiro FIND-658 (5e5f99fda) al pasar a write-first UPSERT con `DedupPolicy::Off`. En HEAD el unico `db.delete` del fichero es el de `PromotionAction::Delete`, que es el proposito."
tags: [vantadb, vanta-memory, dream, dead-workaround]
---

# FIND-223 - `dream promote`: retirar el workaround delete+put (VER-07)

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (§ modules & bindings)
- **Fuente:** `docs/dev/Backlog.md:197` (fila `FIND-223`)
- **Esfuerzo declarado:** 1h · **Prioridad:** Baja · **Tipo:** refutación (sin cambio de código)
- **Medición:** `rg -n "only refreshed by inserts" vanta-memory/src/core/dream/mod.rs` → **0 hits** (HEAD, 2026-12-06) · `rg -n "db\.delete" vanta-memory/src/core/dream/mod.rs` → **2 hits ejecutables**: `:643` (escritura del estado, `db.delete(&ns, "run.json")` en `discard_dream_run`) y `:1009` (rama `PromotionAction::Delete` del propio promote, que existe para borrar). **Ninguno** es un delete previo a un `put`.
- **Estado:** ✅ COMPLETED (refutada)

## Premisa verificada (H-07) — refutada

| # | Afirmación de la fila | Evidencia en HEAD | Veredicto |
|---|---|---|---|
| 1 | El promote hace `delete` + `put` y el delete "cuesta un delete extra" | `promote_dream_run` (`vanta-memory/src/core/dream/mod.rs:994-1002`) llama `put_record_with_options(.., Some(DedupPolicy::Off))` directamente; los dos `db.delete` del fichero son `:643` (estado del run, en `discard_dream_run`) y `:1009` (rama `PromotionAction::Delete`, que existe para borrar) | **refutada** |
| 2 | El comentario "only refreshed by inserts of Hot nodes" quedó stale | `rg "only refreshed"` sobre el fichero → 0 hits. El comentario vigente (`:986-993`) documenta el orden write-first y por qué `DedupPolicy::Off` | **refutada** |

**Quién lo cerró:** `FIND-658` (sibling de `MEMG-27`), commit `5e5f99fda`
`fix(vanta-memory): write-first dream promotion + active-only reflection reads`,
localizado con `git log -S "only refreshed by inserts" -- vanta-memory/src/core/dream/mod.rs`.
La fila `FIND-223` (origen: review P2-01 de `FIND-190`) quedó escrita contra el
pre-`FIND-658` y nunca se re-midió.

## Qué se hizo

Nada de código: el defecto no existe. Se conserva como evidencia el hecho de que
el comentario de `:986-993` ya explica el invariante que la fila pedía escribir
("never `db.delete` before `put_record`" + por qué `DedupPolicy::Off`), así que
"actualizar el comentario" tampoco tiene trabajo pendiente.

## Contrato

`rg -n "only refreshed by inserts" vanta-memory/src/core/dream/mod.rs` → **0** ·
`rg -n "db\.delete" vanta-memory/src/core/dream/mod.rs` → **2**, y ninguno es un
workaround de upsert: `:643` escribe el estado del run y `:1009` es la rama de
borrado explícito (`PromotionAction::Delete`). Acotado a `promote_dream_run`
(`:994-1013`) hay **una** sola escritura de borrado y es esa rama.

## Review

- **Tier (globs del diff):** sin diff de código (`vanta-memory/src/core/dream/mod.rs` no cambia) → **Fast tier**; veredicto en §Review del bloque de revisión de la tanda G10 (sesión de `vanta-review` distinta a la del autor, P2-01).
- Reportado al orquestador para retirar la fila del Backlog (el Backlog no es de este carril).

## Deuda

Ninguna. La fila se cierra por refutación; el Backlog debe perderla
(`skill progreso` la migra a `docs/dev/avance/`).
