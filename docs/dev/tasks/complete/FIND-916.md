---
title: "FIND-916: stats[FIELD_NAMESPACE].len()==1 no prueba un solo namespace"
kind: task
status: completed
description: "La puerta infería «un namespace» de que cardinality_stats tuviera una entrada para FIELD_NAMESPACE. Un nodo de entidad (sin ese campo) y un TTL expirado (el nodo muere, la entrada queda) sostienen la inferencia sin que el layout lo cumpla. Arreglo: contar en el índice derivado, que es namespace-scoped, y exigir que no haya TTLs."
---

# FIND-916: `stats[FIELD_NAMESPACE].len() == 1` no prueba «un solo namespace»

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-916`)
- **Origen:** review de `FIND-906` (2026-11-30) — **Ver:** `FIND-906`, `FIND-915`
- **Esfuerzo:** 1-2 h · **Prioridad:** 🟡 Media
- **Estado:** ✅ COMPLETED

## Premisa

La puerta conservadora de `FIND-906` exige «un solo namespace» y lo **infiere** de
que `stats[FIELD_NAMESPACE]` tenga **una** entrada
(`CostEstimator::single_namespace_stats_population`, `src/cost_estimator.rs:246-251`).
La fila sostiene que hay dos layouts en los que la inferencia se sostiene y el
layout no es de un namespace:

1. **Nodo de entidad.** `bump_cardinality` cuenta los campos relacionales de
   cualquier nodo, pero `record_from_node` descarta el que no lleva
   `FIELD_NAMESPACE`/`FIELD_KEY`/`FIELD_PAYLOAD`. Una entidad con un campo del
   mismo nombre que el filtro suma a `freq` sin ser un registro del namespace.
2. **TTL expirado.** `record_from_node` aplica TTL perezoso
   (`if !node.is_alive() { return None }`, `src/sdk/serialization/mod.rs:545`), así
   que el sondeo **no** cuenta el registro muerto; `cardinality_stats` no
   decrementa al expirar, así que `freq` **sí**.

Verificación: no existía test que lo refutara. Se añaden dos que **fallan en HEAD**
y pasan con el cambio (puerta cerrada en ambos casos).

## Reparto / evidencia

El sobre-recuerdo de `freq` mueve la decisión justo en la frontera del margen 4×
(`top_k.max(32) × 4` = 128 con `top_k=10`):

| layout | registros que el sondeo cuenta | `freq` en stats | HEAD | correcto |
|---|---|---|---|---|
| 100 registros + 50 entidades con el mismo campo | 100 | 150 | **abre** (150 > 128) | cerrar (100 ≤ 128 ⇒ el sondeo habría conmutado a `exact_scan`) |
| 50 vivos + 100 expirados, mismo campo/valor | 50 | 150 | **abre** | cerrar (50 ≤ 128) |

En los dos casos HEAD paga el camino ANN cuando el sondeo habría hecho un
`exact_scan` — es decir, **puede mover el resultado**, que es lo único que la
puerta no puede permitirse.

## Contrato

Un solo cambio cubre `FIND-915` y `FIND-916`: la puerta deja de inferir la
población y **mide** el conjunto filtrado en el índice derivado, que es
namespace-scoped por prefijo.

- **Entidades excluidas — estructural, no inferencia:** `PayloadIndex` solo lo
  escribe `replace_derived_indexes` (`src/sdk/serialization/impl_index.rs:132,155`)
  a partir de `MemoryRecord`, y la clave lleva `namespace\0campo\0valor\0`. Un nodo
  sin `FIELD_NAMESPACE` no puede aparecer bajo ningún prefijo de namespace.
- **TTL aplicado:** se exige que ningún registro lleve deadline
  (`!stats.contains_key(FIELD_EXPIRES_AT_MS)`), que es la condición de la fila. Sin
  deadlines no hay registro muerto que infle la cuenta. `FIELD_EXPIRES_AT_MS` solo
  se escribe cuando hay TTL (`src/sdk/api/memory.rs:3497`).

**Techo declarado:** si el cap de `FIND-915` expulsa el propio
`FIELD_EXPIRES_AT_MS` (hacen falta >100 campos distintos **y** TTLs), la condición
TTL no puede verlo. Es el único residuo que queda; el de entidades desaparece por
construcción.

## Resultado (medido)

Los dos tests nuevos pasan con el cambio y **reproducen el input del defecto dentro del
propio test** (para que no sean vacíos: `gate_is_open` es API nueva, así que la
falsificación se asserta en la premisa, no ejecutando HEAD):

| test | fixture | lo que asserta | HEAD | ahora |
|---|---|---|---|---|
| `f916_entity_nodes_sharing_the_filter_field_do_not_open_the_gate` | 100 registros + 50 entidades con `tag=wide` | `stats[tag][wide] = 150 > 128` (el input viejo abría la puerta) **y** la puerta está cerrada | abría | cerrada |
| `f916_expired_records_do_not_open_the_gate` | 150 registros con `ttl_ms=1`, expirados | `FIELD_EXPIRES_AT_MS` está en stats **y** la puerta está cerrada | abría | cerrada |

La condición de entidades ya no es una condición: el prefijo del índice es
`namespace\0campo\0valor\0` y un nodo de entidad no tiene namespace, así que no puede
aparecer. La condición de TTL sí es explícita (`!stats.contains_key(FIELD_EXPIRES_AT_MS)`).

Coste de la medición: la ventana del índice es `≤ max(128, ⌈0.5 % del corpus⌉) + 1`
entradas (129 a 10 000 nodos), verificada en `test_probe_scan_window_is_bounded`.
Efecto neto en la sonda oficial: 10 000 claves **12.305 → 8.678 ms**.

## Verificación (mecánica, al cerrar)

```
cargo test -p vantadb --lib -- sdk::search::vector::tests  → 9 passed, 0 failed
cargo test -p vantadb --lib -- index cost_estimator        → 406 passed, 0 failed
python evals/find906_equivalence_probe.py --out after.json → sha256 09029e78e3467e6d = baseline
```

