---
title: "FIND-183 - cursor best-effort: contrato aceptado (WONTFIX documentado)"
kind: task
status: completed
description: "Decision B del owner: el cursor best-effort es el contrato aceptado (WONTFIX 2026-12-06). Exactitud exige recordar los ids ya devueltos: hasta 10 000 (~400 KB de JSON) en el token o sesion server-side con TTL; el dedupe parcial cambia un modo de fallo por otro. La decision quedo escrita en page.rs, EMBEDDED_SDK y SEARCH_PARITY; sin cambio de codigo."
tags: [vantadb, cursor, paginacion, gate-d]
---

# FIND-183: cursor best-effort — WONTFIX registrado

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (§"Requieren Gate D", condición en `:179-182`)
- **Fuente:** `docs/dev/Backlog.md:183` (fila `FIND-183`), review adversarial WIRE-08
- **Esfuerzo:** 🟢 2h (verificación + registro de la decisión, sin implementación)
- **Prioridad:** 🟡 Media
- **Tipo:** Design decision (Gate D) — **no implementable como corrección**
- **Medición:** `rg -n 'best-effort' src/sdk/search/ docs/api/` → el contrato aparece en `page.rs:18-24`, `src/sdk/search/mod.rs:91`, `EMBEDDED_SDK.md:86`, `SEARCH_PARITY.md:18,27` y el test `tests.rs:2259-2340`; `rg -n 'returned_ids|seen_ids' src/sdk/search/page.rs` → **0** (el token no recuerda identidades)
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ✅ COMPLETED — decisión del owner: opción B (WONTFIX documentado)

## Decisión del owner (2026-12-06): opción B

El contrato **queda como está**. No hay código que escribir: la reanudación
best-effort ya es un contrato declarado y testeado, y el único fix completo exige
un snapshot del result-set, que es rediseño. La decisión es que eso es el diseño
aceptado, no un defecto abierto.

### Las tres opciones evaluadas

| Opción | Qué implica | Coste | Veredicto |
|---|---|---|---|
| **A) Snapshot por cursor** | El token apunta a un result-set materializado (o una sesión server-side con TTL); reanudar es exacto mientras la sesión viva | Estado por cursor en el server + política de expiración + memoria O(páginas × top_k) + invalidación por escritura; rompe la promesa actual de «el cursor es stateless» y no sirve en WASM/multi-proceso | **Descartada** por coste de rediseño |
| **B) Dejar el contrato como está** | Best-effort documentado en 5 sitios + test del caso. Quien necesita páginas más grandes sube `top_k`; `as_of_ms`/`valid_window` filtran por **tiempo de validez** (no congelan el ranking BM25 ni la transacción) | 0; es lo que ya hay | **Elegida** |
| **C) Variante acotada** | Token con bloom acumulado de ids devueltos (128 B): elimina la mayoría de duplicados y **introduce** omisiones por falso positivo | Cambia un modo de fallo declarado por otro (duplicados → omisiones) sin mejorar el contrato que el usuario lee | **Descartada** por cambio de contrato, no por coste |

## Por qué A no es «una corrección más»

| # | Hecho | Evidencia |
|---|---|---|
| 1 | La reanudación **es** best-effort y está declarada | `src/sdk/search/page.rs:18-24`: «Resume is **best-effort, not a snapshot**…»; mismo texto en `docs/api/EMBEDDED_SDK.md:86` |
| 2 | Lo que **sí** garantiza es verificable y está implementado | `skip_past_anchor` (`page.rs:276-284`) salta la identidad del ancla esté donde esté; el `offset` consumido mantiene el avance si el ancla fue borrada |
| 3 | El token **no** recuerda identidades | `CursorToken` (`page.rs:66-73`): `v, fp, offset, key, node_id` — la única identidad es **la última** devuelta |
| 4 | Deduplicar entre páginas exige esa memoria | para no re-emitir un hit de la página 1 que saltó detrás del ancla en la página 3 hay que conocer los ids ya devueltos: `offset` crece hasta `MAX_PAGE_WINDOW = 10_000` (`page.rs:63`) ⇒ hasta 10 000 ids (≈ 400 KB de JSON por cursor), o estado de sesión en el servidor |

Un dedupe *parcial* (p. ej. recordar solo la página anterior, o un bloom) cambia
un modo de fallo declarado por otro sin cambiar el contrato que el usuario lee: no
arregla la fila, la maquilla. **No hay una tercera vía.**

## Dónde quedó escrita la decisión

| Archivo | Qué dice ahora |
|---|---|
| `src/sdk/search/page.rs:26-32` | «This contract is the **accepted design**, not an open defect (FIND-183, closed WONTFIX 2026-12-06)» + por qué A y C se descartaron (solo comentario) |
| `docs/api/EMBEDDED_SDK.md:86` | La fila de `search_page` cierra con «This is the accepted contract, not an open defect (FIND-183 closed WONTFIX 2026-12-06)» y el coste de A / C |
| `docs/api/EMBEDDED_SDK.md:205` | La fila del campo `MemorySearchRequest::cursor` dice «Resume is best-effort, not a snapshot (see `search_page` above)» — el contrato también donde se lee el request |
| `docs/api/SEARCH_PARITY.md:18,27` | «was rejected in FIND-183 (WONTFIX, 2026-12-06…)» en el mapeo contra Milvus/Qdrant |
| `docs/dev/tasks/FIND-183.md` | este archivo: las tres opciones con su coste y el veredicto |

## Impacto mapeado (Regla 0)
- **Archivos leídos (secciones relevantes):** `src/sdk/search/page.rs` (1-110, 260-295), `docs/api/EMBEDDED_SDK.md` (§`search_page` 78-107), `docs/api/SEARCH_PARITY.md` (1-40), `src/sdk/search/mod.rs` (85-105, solo lectura), `src/sdk/search/tests.rs` (2240-2350, solo lectura), `docs/dev/Backlog.md:183` (solo lectura).
- **Referencias hacia dentro:** `page.rs` es el pipeline único de `Embedded::search*`; el comentario no cambia firma ni comportamiento.
- **Referencias salientes:** `SEARCH_PARITY.md` enlaza a `EMBEDDED_SDK.md`; ambos están indexados en `docs/api/index.md`.
- **Veredicto impacto:** nulo sobre el comportamiento — 0 líneas de lógica (`git diff -- src` = comentarios).

## Qué **no** se hizo y por qué

- No se toca el algoritmo de `page.rs`: el comportamiento actual es coherente con su
  contrato y hay tests que lo fijan (`test_search_page_cursor_*` y la KNOWN
  best-effort de `src/sdk/search/tests.rs:2259-2340`).
- No se promete snapshot: prometerlo sin implementarlo sería mentir en la doc.
- No se agrega el bloom del token: es la opción C, descartada por cambiar un modo
  de fallo declarado por otro.

## Verificación
- `node scripts/docs/check-links.mjs` → 0 broken markdown
- `node scripts/docs/check-docs.mjs` → exit 0
- `rg -n 'best-effort' src/sdk/search/ docs/api/` → los 5 sitios del contrato, sin
  contradicción entre ellos
- **Fuera de zona:** `src/sdk/search/mod.rs:98` sigue diciendo «tracked as FIND-183»
  (G9 vivo en `src/sdk/**`: solo se permitía comentar `page.rs`). Reemplazo de una
  línea para el PR de ese carril.

## Review (GATE P2-01)

- **Modo:** degraded — sin tool `subagent` en este contexto, no hubo contexto
  fresco; se aplicó el fallback adversarial de `doubt-driven-development` y se
  declara degradado. El orquestador debe confirmar con `vanta-review`.
- **Veredicto:** ✅ APPROVE (degradado) — no hay lógica que revisar; el objeto del
  review es que la decisión quede escrita donde el usuario la lee.
- **Premisa (H-07):** confirmada — `rg -n 'returned_ids|seen_ids'
  src/sdk/search/page.rs` sigue dando **0**: el token no puede deduplicar, así que
  A es rediseño y B/C son las únicas salidas.
- **Contrato:** gates de docs en verde; sin `cargo` (prohibido por dos carriles Rust
  vivos).
- **Hallazgos del pase adversarial, ya reconciliados:**
  1. La fila de la opción B heredada decía que `as_of_ms`/`valid_window` «fijan la
     vista temporal» y dan exactitud. **Falso**: son tiempo de **validez**
     (`EMBEDDED_SDK.md:192`, «start inclusive, end exclusive»), no tiempo de
     transacción; no congelan el ranking BM25. Corregido.
  2. Citas `page.rs` desviadas por el comentario insertado (56→63, 58-66→66-73,
     269→276): actualizadas.
  3. El contrato también estaba sin la marca de decisión en la fila del campo
     `MemorySearchRequest::cursor` (`EMBEDDED_SDK.md:205`): se agregó el puntero
     «Resume is best-effort, not a snapshot».
