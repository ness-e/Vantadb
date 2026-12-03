---
title: "FIND-932: la hidratacion era decode, no I/O - puerta sobre el campo crudo y -19,5 por ciento en la consulta"
kind: task
status: active
description: "El reparto dio decode 59 %, I/O 7,6 %, co-access OLD-20 18 %, filtro 3 %. Se anadio get_many_where(ids, gate): la puerta se consulta sobre el mapa relacional ya decodificado y antes del vector y del UnifiedNode, con el mismo codigo de decision (no una segunda fuente de verdad). Lexica 0,661 -> 0,380 ms, hibrida 1,572 -> 1,266 ms, hidratacion 510 -> 237 us, recall identico."
---

# FIND-932: el coste de leer no era el disco

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-932`)
- **Origen:** carril de `FIND-929` (2026-12-01) · **Ver:** `FIND-929`, `FIND-917`
- **Estado:** ✅ COMPLETED (2026-12-01) — commit `c28a6c6b4`

## El reparto, y la sorpresa

Sonda nueva (`src/storage/engine/probe.rs`, `VANTA_TEXT_PROFILE`, imprime las piezas **contra la llamada que las contiene** y nombra el residuo). Pata léxica: 75 candidatos, ventana 40, filtro `session_id`, quedan 15 — **510 µs de hidratación**:

| pieza | µs | % |
|---|---|---|
**decode** (payload 100 + vector 27 + `record_from_node` 174) | **301** | **59 %** |
**I/O** (backend batch 34 + cache 5) | **39** | **7,6 %** |
materialización (`UnifiedNode` 42 + bookkeeping) | 44 | 8,6 % |
**co-access `OLD-20`** (`record_co_access(75 ids)` → 5 625 pares) | **93** | **18 %** |
filtro (`matches_memory_filters`) | 15 | 3 % |
residuo (andamiaje del bucle) | 18 | 3,5 % |

Suma 510 = `fetch 321 + record 174 + filtro 15`, cierra al 99 %. **No era I/O: era decode** — y un 18 % ni siquiera era hidratación.

## El arreglo, en la forma que no duplica nada

`get_many_where(ids, gate)` en `get.rs`: la puerta se consulta **tras decodificar el mapa relacional** y **antes** del vector y del `UnifiedNode`. `get_many` pasa `|_| true`, así que sus **23 llamadores no cambian una línea**.

**El predicado no se reimplementa.** `memory_filters_match_with` sigue siendo el único sitio donde vive la igualdad: `matches_memory_filters` (registro) y `relational_passes_memory_gate` (crudo) son **dos fuentes de valor del mismo test**, con el mismo `RESERVED_FIELDS` (ascendido a constante de módulo) y la misma conversión `FieldValue → Value`. Un test lo fija: `test_relational_gate_matches_record_filters`.

**Asimetría declarada:** TTL y Tombstone **no** se re-codifican en la puerta, así que la puerta es **superconjunto estricto** — nunca puede tirar un hit. Codificarlos habría sido la segunda fuente de verdad que la fila avisaba.

## Resultado

| | antes | después | Δ |
|---|---|---|---|
hybrid p50 | 1,572 ms | **1,266 ms** | **−19,5 %** |
híbrida p95 | 1,946 ms | 1,713 ms | −12,0 % |
pata léxica p50 | 0,661 ms | **0,380 ms** | **−42,5 %** |
`get_many` | 321 µs | 190 µs | −40,8 % |
`record_from_node` | 174 µs | **36 µs** | **−79,3 %** |
**hidratación total** | 510 µs | **237 µs** | **−53,5 %** |
recall (240 casos) | `09029e78e3467e6d` | **idéntico** | |
digest hybrid (60 consultas) | `8e6144174eadc79e` | **idéntico** | |
`nextest audit` | 3088 | **3089** (+1 test) | |

Cierre de cuentas: la hidratación baja 273 µs y la pata 281 µs — **coinciden al 3 %**.

## Un cambio de comportamiento, declarado

`record_co_access` recibe ahora **sólo los ids materializados** (15 en vez de 75). El calentador deja de aprender co-acceso de candidatos que se tiran — coherente (esos ids no se sirvieron) — y es la razón de que el co-access caiga de 93 a 3 µs. **Si alguien quiere las dos cosas, se arregla el mecanismo (abajo), no la puerta.**

## Lo que la sonda encontró y no es de esta fila

1. **`OLD-20` co-access es O(lote²) en el camino de lectura** — 93 µs por lote de 75 = **29 % de `get_many`**, con **cero** valor semántico para la consulta → `FIND-935`.
2. **La caché volátil nunca acierta en este camino** — `cache_hits=0`; un write-through convertiría **126 µs/pata** en ~5 µs → `FIND-936`.
3. **El 47 % del resto es decode de payload** (90 µs), y `header.bitset` **ya lleva los bits de metadato** con semántica Bloom (falsos positivos = superconjunto = dirección segura) → `FIND-937`, midiendo primero cuántos nodos vivos lo llevan.

## Disco

Al empezar había **8,11 GB** libres (bajo el suelo de 10). `dev-tools/target-cleanup.ps1 -AutoSafe -MinFreeGB 10` podó **239 `.pdb` (9,3 GB)** antes de compilar: **la herramienta existe y funciona**; lo que falta es que alguien la llame sin que un agente tenga que acordarse (→ `FIND-933`).
