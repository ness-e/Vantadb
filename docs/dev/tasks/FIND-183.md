---
title: "FIND-183 - GATE D: el cursor best-effort solo se puede volver exacto con un snapshot del result-set"
kind: task
status: blocked
description: "Re-verificada la premisa: la reanudacion best-effort es un contrato documentado en 5 sitios y el unico fix completo (dedupe fiable entre paginas) exige recordar las identidades ya devueltas = snapshot del result-set o sesion server-side, o sea rediseno. Las variantes acotadas cambian un modo de fallo declarado por otro. Gate D disparado; no se toca codigo."
tags: [vantadb, cursor, paginacion, gate-d]
---

# FIND-183: cursor best-effort — Gate D

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (§"Requieren Gate D", condicional explícita en `:179-182`)
- **Fuente:** `docs/dev/Backlog.md:183` (fila `FIND-183`), review adversarial WIRE-08
- **Esfuerzo:** 🟢 1h (verificación, sin implementación)
- **Prioridad:** 🟡 Media
- **Tipo:** Design decision (Gate D) — **no implementable como corrección**
- **Medición:** `rg -n 'best-effort' src/sdk/search/ docs/api/` → la frase aparece como contrato en `page.rs:18-25` y en `EMBEDDED_SDK.md:87`; `rg -n 'returned_ids|seen_ids' src/sdk/search/page.rs` → 0 (el token no recuerda identidades)
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ⏳ IN PROGRESS — Gate D: decision del owner (A/B/C); analisis cerrado, sin codigo

## Por qué para: la instrucción del lote se cumple por el lado del rediseño

La condición del plan es explícita:

> «Si el fix es deduplicar por id entre páginas sin prometer snapshot, es corrección y entra
> a una wave; si exige snapshot del result-set, es rediseño y pasa a esta tabla.»

Verificado en `src/sdk/search/page.rs`:

| # | Hecho | Evidencia |
|---|---|---|
| 1 | La reanudación **es** best-effort y está declarada | `page.rs:18-25`: «Resume is **best-effort, not a snapshot**… A stronger cursor (result-set snapshot or server-side session) is tracked as FIND-183 (owner: vanta-engine)»; mismo texto en `docs/api/EMBEDDED_SDK.md:87` |
| 2 | Lo que **sí** garantiza es verificable y está implementado | `skip_past_anchor` (`page.rs:269-277`) salta la identidad del ancla esté donde esté; el `offset` consumido mantiene el avance si el ancla fue borrada |
| 3 | El token **no** recuerda identidades | `CursorToken` (`page.rs:58-66`): `v, fp, offset, key, node_id` — la única identidad es **la última** devuelta |
| 4 | Deduplicar entre páginas exige esa memoria | para no re-emitir un hit de la página 1 que saltó detrás del ancla en la página 3 hay que conocer los ids ya devueltos: `offset` crece hasta `MAX_PAGE_WINDOW = 10_000` (`page.rs:56`) ⇒ hasta 10 000 ids en el token (≈ 400 KB de JSON por cursor), o estado de sesión en el servidor |

**Conclusión:** no hay una tercera vía. Cualquier dedupe *completo* es el snapshot que la
propia fila identifica como «variante fuerte». Un dedupe *parcial* (p. ej. recordar solo la
página anterior) cambia un modo de fallo declarado («puede repetir o saltar») por otro
(«puede repetir de hace 2 páginas, no de la anterior»), sin cambiar el contrato que el
usuario lee: no arregla la fila, la maquilla. **Gate D disparado, sin código.**

## Las dos salidas reales (decisión del owner)

| Opción | Qué implica | Coste |
|---|---|---|
| **A) Snapshot por cursor** | el token apunta a un result-set materializado (o una sesión server-side con TTL); reanudar es exacto mientras la sesión viva | estado por cursor en el server + política de expiración + memoria O(páginas × top_k) + invalidación por escritura; rompe la promesa actual de «el cursor es stateless» y no sirve en WASM/multi-proceso |
| **B) Dejar el contrato como está** (recomendada) | best-effort documentado en 5 sitios + test del caso; el usuario que necesita exactitud usa `top_k` grande o `as_of_ms`/`valid_window` para fijar la vista temporal | 0; es lo que ya hay |
| **C) Variante acotada** | token con bloom acumulado de ids devueltos (128 B): elimina la mayoría de duplicados y **introduce** omisiones por falso positivo | cambio de contrato con dos modos de fallo en vez de uno; no recomendada |

## Qué **no** se hizo y por qué

- No se toca `page.rs`: el comportamiento actual es coherente con su contrato y hay tests
  que lo fijan (`test_search_page_cursor_*` en `src/sdk/search/tests.rs`).
- No se promete snapshot: hacerlo sin implementarlo sería mentir en la doc.
- No se agrega el bloom del token: es la opción C, que requiere decisión del owner.

## Handoff

- **Owner de la decisión:** owner del proyecto (vanta-engine como implementador si elige A).
- **Si elige A:** ADR + token v2 (`CURSOR_VERSION = 2`) + TTL de sesión + test de duplicado
  imposible + actualización de los 5 sitios que declaran best-effort.
- **Si elige B:** la fila `FIND-183` se cierra como «contrato aceptado», no como fix.
