---
title: "FIND-260: la tabla Python de BINDINGS_NAMESPACES.md documentaba 50 de los 53 pyclass"
kind: task
status: completed
description: "La fila nombraba solo query_structured; medir el trait pymethods contra la tabla encontró tres ausentes (query_structured, forget, memory_node_id). Se añadieron las tres filas y los conteos se recalcularon desde la medición: 50 → 53 pyclass, system 19 → 21."
---

# FIND-260: la tabla Python no era la superficie real del binding

## Metadata

- **Fuente:** `docs/dev/Backlog.md` → `FIND-260` (plan `2026-12-04-correcciones-lote.md`, § modules & bindings)
- **Esfuerzo:** 🟢 30 min
- **Tipo:** doc de referencia (`kind: reference`) — sin código
- **Creado:** 2026-12-05
- **Estado:** ✅ COMPLETED — ronda 1 CHANGES-REQUIRED (conteo W1-05 falso), corregido y verificado por el orquestador contra `HEAD`: **12** ficheros >2 000 lineas (`git ls-tree` sobre todo `src/`, 289 ficheros).
- **Medición:** `rg -n 'query_structured' docs/api/BINDINGS_NAMESPACES.md` → **0** (antes) / **1** (después). Filas de la tabla Python: **51 → 54** (`rg`/`Select-String` sobre `^\| \`` entre `## Python (` y `**Totals:**`); pyclass documentados **50 → 53**, medidos contra `#[pymethods] impl Client` (`vantadb-python/src/lib.rs:746-2919`): 60 `fn` − 4 getters (`memory_client`/`graph_client`/`system_client`/`wiki_client`) − 3 dunders (`__enter__`/`__exit__`/`__repr__`) = **53**. La fila citaba «49 vs 48»: esos números estaban viejos (`parse` ya se había sumado).
- **Archivo tocado:** `docs/api/BINDINGS_NAMESPACES.md` (exclusivo de este carril)
- **SDP:** `documentation-skill` (obligatoria para `docs/**`). Sin código, no aplican `test-driven-development` ni las de diseño.

## Impacto mapeado (Regla 0)

- **Leído completo:** `docs/api/BINDINGS_NAMESPACES.md` (613 líneas), `vantadb-python/src/lib.rs` §`#[pymethods] impl Client` (746-2919) y las firmas de `forget`/`memory_node_id`/`query_structured`, `vantadb-python/vantadb_py/vantadb_py.pyi` (stub generado, fuente de contraste), `docs/api/PYTHON_SDK.md:747,922` (los tres métodos ya estaban documentados allí).
- **Referencias hacia dentro:** el doc se enlaza desde `docs/api/index.md` (generado) y desde `PYTHON_SDK.md:15`. **Sí había un segundo consumidor de los conteos:** `PYTHON_SDK.md:130` los duplicaba — y ya divergían (memory 19 / system 18 / total 48, internamente incoherente). En la ronda 2 se borraron allí y quedó solo el enlace a este doc (one fact, one file).
- **Referencias hacia fuera:** `vantadb-python/src/lib.rs` (la superficie que el doc promete) y `vantadb_py/vantadb_py.pyi`.
- **Consumidores del conteo:** `docs/dev/Backlog.md` (fila, cita 49/48 — números de la propia fila, no del doc) y `docs/dev/reviews/audit-subagent-s3-bindings-embeddings-20261020-033416.md` (A9, cita 49→50). No se tocaron: fuera de zona.
- **Veredicto:** cambio contenido a un doc de referencia; el contrato (nombre ↔ dominio ↔ nota) se preserva y los totales se recalculan desde la tabla, no desde el texto.

## Qué estaba mal

La tabla decía `50 pyclass methods` y tenía 51 filas (50 + `connect`). Contando el trait real, la superficie son **53**. Faltaban tres, no una:

| Método | Origen | Por qué faltaba (medido) |
|---|---|---|
| `query_structured` | `lib.rs:2257` | nunca estuvo en la tabla (MOD-20); sí en `PYTHON_SDK.md:922` y en el `.pyi` |
| `forget` | `lib.rs:1241` | solo aparecía en la tabla WASM (`:227`) y en la lista de `native.ts` (`:269`); el binding Python lo expone igual |
| `memory_node_id` | `lib.rs:804` | `@staticmethod`; documentado en `PYTHON_SDK.md:747` y `QUICKSTART.md:315`, ausente del mapa de dominios |

Se agregaron las tres (no solo la que nombraba la fila): documentar 52 de 53 deja el mismo defecto abierto y el siguiente lector vuelve a contar a mano.

## Verificación

```bash
rg -n 'query_structured|`forget`|`memory_node_id`' docs/api/BINDINGS_NAMESPACES.md   # → 6 hits (tabla + notas)
node scripts/docs/check-links.mjs    # → 0 broken
node scripts/docs/check-docs.mjs     # → GATING: all clear
```

Totales recalculados desde la tabla, no copiados: `memory 20 · graph 11 · wiki 1 · system 21 = 53` (+ `connect` → 54 filas).

## Review

Pass adversarial propio sobre el diff contra la fuente (docs/api/** es tier adversarial): cada fila nueva se contrastó con la firma Rust, el stub `.pyi` y `PYTHON_SDK.md`; los tres conteos se derivaron de la tabla con `Select-String`, no del texto anterior.

- **Hallazgo propio corregido en la ronda:** la nota de `forget` citaba un identificador inexistente (`forget_mode`) — sustituida por el comportamiento real (`mode` `soft` por defecto, `ValueError` en otro valor, `target` = key o dict en sus tres formas).
- **Review P2-01 externo, ronda 1 — CHANGES-REQUIRED.** 1 Required + 1 Nit, aplicados:
  - **Required:** `docs/api/PYTHON_SDK.md:130` seguía publicando otra copia del hecho («memory 19 (16 forwards + 3 real) · graph 11 · system 18 · wiki 1; flat totals 48»), ya divergente del doc dueño e internamente incoherente (19 vs 18; 19+11+18+1 = 49 ≠ 48). La afirmación del task file «Ninguno depende de los conteos» era falsa. Se borraron los conteos duplicados y quedó el enlace a este doc; el §Impacto lo declara.
  - **Nit:** la nota de `forget` omitía la forma `{key: ...}` que el binding acepta (`lib.rs:1283`): el dict admite tres formas, no dos. Corregido en `BINDINGS_NAMESPACES.md:345`.
- **Veredicto:** pendiente de la ronda 2 del review P2-01 (ronda 1: changes-required).
- **Deuda de proceso:** `vanta-review` como agente distinto no estaba disponible al escribir el task file; el review P2-01 externo llegó después. Hallazgo lateral **no corregido** (fuera de esta fila): `PYTHON_SDK.md:647-661` documenta un `forget(key=…, filters=…, all_in_namespace=…)` con `ForgetMode::Cascade` que no existe en el binding real (`(namespace, target, mode)`; `soft`/`hard`/`certified`) → candidato a fila nueva.
