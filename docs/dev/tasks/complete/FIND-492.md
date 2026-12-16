---
title: "FIND-492 - el score de SCANN es una estimacion sobre el codigo descomprimido y no estaba declarado"
kind: task
status: completed
description: "El re-rank 'de precision completa' de SCANN evalua la metrica exacta sobre el codigo SQ8 descomprimido, no sobre el vector original: mismo signo y escala que flat/HNSW, valor distinto. Se declara el contrato en el modulo, en full_distance y en docs/api/scores.md (nueva seccion 'Approximate backends'), con un test que fija el comportamiento. El score NO se toca."
tags: [vantadb, scann, quantizacion, scoring, contrato]
---

# FIND-492: score de SCANN aproximado por diseño

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-492`, sección `core (src/)`)
- **Fuente:** `docs/dev/Backlog.md:387` (fila `FIND-492`), auditoría profunda v0.9.0 (hueco detectado al aplicar FIND-411)
- **Esfuerzo:** 🟢 2h
- **Prioridad:** 🟡 Media
- **Tipo:** Documentación de contrato + test de comportamiento (sin cambio de score)
- **Medición:** `rg -n 'full_distance|approximate_distance' src/index/scann.rs` → ambas descomprimen `code → f32` antes de la métrica (HEAD, re-verificado); `rg -n 'Approximate backends' docs/api/scores.md` → 0 hits en HEAD
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ✅ COMPLETED

## Premisa verificada (H-07)

| # | Afirmación de la fila | Evidencia en HEAD | Veredicto |
|---|---|---|---|
| 1 | El re-rank de SCANN corre sobre el vector descomprimido del codebook | `src/index/scann.rs:196-215` (`full_distance`): `let approx: Vec<f32> = code.iter().zip(bounds).map(desquantize)` y la métrica se evalúa sobre `approx` | **confirmada** |
| 2 | La escala ya es la correcta desde FIND-411 | `:203-207` y `:120-127` devuelven `DIMENSION_MISMATCH_SCORE` en vez de truncar; el doc del módulo remite a (−d) / similitud | **confirmada** |
| 3 | El valor **no** puede igualar al de un backend exacto | el índice guarda códigos u8; no hay vector f32 que re-rankear ⇒ la distancia es a la reconstrucción, con error ≤ `(max−min)/255` por dimensión | **confirmada** |
| 4 | La doc no lo declara | `docs/api/scores.md` §"Vector Scoring" solo distingue cosine/euclidean; `src/index/scann.rs:4-13` decía «re-ranks … with full f32 precision» (engañoso) | **confirmada** |

**Causa raíz (una):** el nombre `full_distance` (y la frase «full f32 precision») describen
la **aritmética**, no el **dato**. La documentación heredó la lectura optimista y el usuario
compara scores entre backends.

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/index/scann.rs:1-30 · 120-230 · 440-500`,
  `docs/api/scores.md:37-66`.
- **Referencias entrantes:** `docs/api/scores.md` es el contrato de scoring citado por
  `EMBEDDED_SDK.md` y por los adapters; `IndexType::Scann` se elige vía
  `search_with_method` (`docs/api/EMBEDDED_SDK.md:87`).
- **Referencias salientes:** ninguna (cambio de comentarios + un test).
- **Veredicto impacto:** **bajo** — no hay cambio de comportamiento, ni de firma, ni de
  serialización. El código de búsqueda queda byte-idéntico.

## Contrato

```
cargo nextest run --profile audit -p vantadb -E 'test(find492)' --build-jobs 4
```
pasa, y:
1. `docs/api/scores.md` tiene §"Approximate backends" con la tabla de qué es exacto y qué no
   por backend, y la regla práctica (no comparar ni publicar un score de SCANN como exacto);
2. `src/index/scann.rs` declara la aproximación en el doc del módulo y en `full_distance`;
3. un test fija el comportamiento: para un vector fuera de la grilla SQ8, el score de SCANN
   **difiere** del cosine exacto del vector original y comparte su escala (`>0`, `≤1`).

## Invariantes de dominio (handoff)

1. **El score no se toca.** Regla 9: cambiar el valor de un score exige medición
   before/after contra `canonical_p99` + recall; este task es de contrato, no de calidad de
   ranking. Cualquier cambio de score es otro task con banco.
2. **La escala (signo y magnitud) sí es común** con `flat`/`HNSW` desde FIND-411; lo que no
   se puede es *comparar valores*.
3. **Hacerlo exacto cuesta la compresión**: exigiría guardar los f32 originales, que es
   exactamente lo que el backend existe para evitar. Queda declarado, no agendado.

## Steps atómicos

1. ✅ **RED (de contrato, no de comportamiento).** `find492_scann_score_is_an_estimate_over_the_decompressed_code`
   (`src/index/scann.rs`): 3 vectores de forma que `0.123`/`0.9` caen **entre** pasos de la
   grilla; el score de SCANN debe diferir del cosine exacto en >1e-4 y quedar en la misma
   escala. El test pasa ya en HEAD (fija el comportamiento existente) — el RED real es que la
   documentación afirmaba lo contrario, y no existía ninguna sección de contrato.
2. ✅ **GREEN — código.** Doc del módulo (`# The score is an estimate, by construction`) y doc
   de `full_distance` reescritos: dicen qué se descomprime, por qué no hay alternativa y
   cuál es la cota del error.
3. ✅ **GREEN — contrato.** `docs/api/scores.md` §"Approximate backends": tabla
   Flat/HNSW/Ivf/Scann (escala vs valor) + reglas prácticas + puntero al test que lo fija.
4. ✅ **VERIFY.** fmt 0 · clippy `-D warnings` 0 · `test(find492)` 1/1.

## Definition of Done

| Nivel | Criterio | Estado |
|---|---|---|
| 1 · Unit | `find492_scann_score_is_an_estimate_over_the_decompressed_code` verde | ✅ |
| 2 · Integración | suite de `scann` intacta (los 4 tests previos siguen verdes) | ✅ |
| 3 · Gate | fmt 0 · clippy 0 · review adversarial `approve` | ✅ |

## SECURITY / PERFORMANCE

- **Security:** sin código ejecutable nuevo más allá del test.
- **Performance:** **ninguna** medición aplica porque no se cambia el score ni el camino de
  búsqueda (Regla 9: no hay optimización, no hay claim). El texto de la cota
  (`(max−min)/255`) es aritmética de la cuantización, no un benchmark.

## Review (P2-01, agente distinto)

- **Tier:** **adversarial** (`src/index/**` + `docs/api/**`). Revisor: `vanta-review`, sesión
  `ses_db62373f5fferrZhf6w3jYsJ67`.
- **Ronda 1 — sin hallazgos en este task.** El revisor re-midió el contrato
  (`rg -c 'Approximate backends' docs/api/scores.md` → 1) y confirmó que el diff **no toca el
  score** (solo docs + 1 test). Verificó además la afirmación sobre IVF que introduje en
  `scores.md` contra `src/index/ivf.rs:363-374`: el IVF guarda el vector f32 y re-rankea sobre
  él, así que «exacto sobre los candidatos que visita; conjunto aproximado por `nprobe`» es
  correcto, y la fila de HNSW/Flat es coherente con que esos índices retengan f32.
- **Alternativa evaluada por el revisor:** hacer el score exacto (guardar los f32) eliminaría
  la razón de existir del backend; la fila pedía contrato, no calidad de ranking (Regla 9) →
  se confirmó la opción documental.

## Deuda declarada

- El `CHANGELOG` **no** se edita: lo mantiene `release-plz` (Regla 7, prohibido a mano). La
  fila lo pedía «en el changelog»; el destino canónico es `docs/api/scores.md`, que es a lo
  que apunta la doc de la API. El release lo arrastrará con su propia entrada.
