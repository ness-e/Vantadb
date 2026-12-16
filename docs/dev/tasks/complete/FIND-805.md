---
title: "FIND-805 - el hint de capacidad del bloom era asesorado y la saturacion invisible"
kind: task
status: completed
description: "`DuplicatePreventionFilter::new(hint)` acota el array por ambos lados pero no impone el hint ni exponia nada: una saturacion silenciosa. Se anade `saturation()` (checks, duplicate_hits, fill_ratio, bits) con dos contadores atomicos en `check_and_mark`, y el docstring declara que el hint solo dimensiona y cual es el clamp."
tags: [vantadb, bloom, dedupe, observabilidad]
---

# FIND-805: hint de capacidad no impuesto y saturación no observable

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-805`, sección `core (src/)`)
- **Fuente:** `docs/dev/Backlog.md:697` (fila `FIND-805`), partida de `FIND-607` (2026-11-27)
- **Esfuerzo:** 🟢 1-2h
- **Prioridad:** 🟢 Baja
- **Tipo:** Rust core (observabilidad de utilidad)
- **Medición:** `rg -n 'saturation|fill_ratio|AtomicU64' src/utils/duplicate_prevention.rs` → 0 hits en HEAD; `rg -n 'MAX_BLOOM_BITS' src/utils/duplicate_prevention.rs` → clamp presente en `new`/`new_with_bits`
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ✅ COMPLETED

## Premisa verificada (H-07)

| # | Afirmación de la fila | Evidencia en HEAD | Veredicto |
|---|---|---|---|
| 1 | `new(usize::MAX/2)` ya no reserva sin tope | `:74-76`: `optimal_bits.max(DEFAULT).min(MAX_BLOOM_BITS)`; `test_max_bloom_bits_bound` (`:431`) lo asserta | **confirmada (ya arreglado, no era de esta fila)** |
| 2 | El hint no se impone | `capacity_hint` solo entra en el tamaño; nada lo recuerda ni lo compara con lo insertado | **confirmada** |
| 3 | La saturación no produce ninguna cifra agregada | `grep -c 'counter\|metric\|saturat' src/utils/duplicate_prevention.rs` → 0 en HEAD | **confirmada** || 4 | El consumidor de producción no descarta registros en silencio | `src/sdk/api/memory.rs:993-1057`: `check_and_mark` + doble verificación exacta + inserta igual si no hay coincidencia | **confirmada (la fila ya lo corrigió)** |

**Causa raíz (una):** el filtro era *write-only* en su estado interno: no había forma de
preguntar «¿me estoy saturando?», que es el único observable real de un Bloom.

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/utils/duplicate_prevention.rs` (491 L).
- **Referencias entrantes:** `src/sdk/api/memory.rs:993` (consumidor de producción, usa
  `check_and_mark` + verificación exacta), tests del módulo. Nada más lo construye.
- **Referencias salientes:** ninguna (solo `parking_lot`, `serde`, `twox_hash`, std).
- **Veredicto impacto:** **bajo** — dos campos `AtomicU64` y un método nuevo; el
  `check_and_mark` gana dos `fetch_add(Relaxed)` fuera de la decisión.

## Contrato

```
cargo nextest run --profile audit -p vantadb -E 'test(find805) or test(duplicate) or test(check_and_mark)' --build-jobs 4
```
pasa, y:
1. `usize::MAX/2` no aborta y el bit count queda **exactamente** en `MAX_BLOOM_BITS` (cota
   superior probada, no solo «≤»); un hint de `1` cae a `DEFAULT_BLOOM_BITS` (cota inferior);
2. 100 admisiones frescas ⇒ `checks = 100`, `duplicate_hits = 0`, `fill_ratio > 0`;
3. una segunda admisión del mismo contenido ⇒ `duplicate_hits = 1`, `fill_ratio ≤ 1`;
4. el docstring de `new` declara que el hint **solo dimensiona**, y ambas cotas del clamp.

## Invariantes de dominio (handoff)

1. **El hint sigue siendo asesorado**: no se rechaza ningún insert por superarlo
   (`ponytail:` — imponerlo cambiaría el contrato del consumidor de producción, que ya
   resuelve el falso positivo con una verificación exacta).
2. **Los conteos son `Relaxed`**: son diagnóstico, no sincronizan nada.
3. **Un Bloom no distingue duplicado real de falso positivo**: `duplicate_hits` cuenta
   ambos, y el doc lo dice para que nadie lo use como métrica de duplicados reales.
4. **`fill_ratio` cuesta un barrido del array** (`bits/8` bytes): no se llama desde el hot
   path de ingesta.

## Steps atómicos

1. ✅ **RED.** `find805_saturation_is_reportable_and_the_hint_is_bounded`: usa
   `filter.saturation()` → `error[E0599]: no method named 'saturation'` en HEAD.
2. ✅ **GREEN.** `BloomSaturation` (4 campos) + `checks`/`duplicate_hits` `AtomicU64` +
   `saturation()` (popcount del array) + incrementos en `check_and_mark` + docstring de
   `new`/`new_with_bits` con la semántica del hint y del clamp.
3. ✅ **VERIFY.** fmt 0 · clippy `-D warnings` 0 · `test(find805)` + los 8 tests previos del
   módulo verdes.

## Definition of Done

| Nivel | Criterio | Estado |
|---|---|---|
| 1 · Unit | `find805_*` verde + `test_max_bloom_bits_bound`, `check_and_mark_admits_exactly_one_of_n_racing_threads`, `key_and_byte_domains_do_not_see_each_other` verdes | ✅ |
| 2 · Integración | el consumidor de producción (`memory.rs`) compila sin cambios y su suite acotada pasa | ✅ |
| 3 · Gate | fmt 0 · clippy 0 · review adversarial `approve` | ✅ |

## Review (P2-01, agente distinto)

- **Tier:** adversarial por decisión (`src/utils/**` no está en la tabla de tiers, pero el
  módulo es primitiva de deduplicación concurrente). Revisor: `vanta-review`, sesión
  `ses_db62373f5fferrZhf6w3jYsJ67`.

| # | Sev | Hallazgo | Disposición |
|---|-----|----------|-------------|
| 2 | required | Doc **matemáticamente falsa**: «`fill_ratio > 0.5` = responde "duplicado" más veces que no». Con `k = 3`, `P(fp) = fill³` ⇒ a 0,5 es ≈12,5 %, no mayoría; el umbral de mayoría es `fill ≈ 0,79` | ✅ doc de `fill_ratio` y de `new` reescritos con la curva (`0,79 → ≈50 %`, `0,5 → ≈12 %`) |
| 3 | required | `fill_ratio` dividía por `bits_count` mientras el array es `div_ceil(8)` bytes: el denominador describía una fracción de una cantidad que el array no tiene. (El review de la **ronda 2** corrigió mi lectura del mecanismo: los bits de padding son inalcanzables porque toda posición es `% bits_count`, así que el ratio **no** podía pasar de 1 — el cambio de denominador hace la cota estructural, no arregla un bug de valor.) El caso de test original era múltiplo de 8 y no medía nada | ✅ divide por `bit_array.len() * 8`; el caso `new_with_bits(9)` se conserva como pin del denominador, con el comentario honesto (sin afirmar falsabilidad) |
| 7 | nit | `saturation()` leía `checks` antes que `duplicate_hits` → un lector concurrente podía ver `hits > checks` | ✅ orden invertido + assert `hits <= checks` |

- **Ronda 2 — `changes-required` (solo papeleo), y `approve` con los dos textos corregidos.**
  El revisor verificó punto por punto: #1, #2, #5, #6, #7, #8, #10 cerrados; #9 (los `Vec` de
  claves) **retirado** por él; #3 pasó a "código cerrado, justificación falsa" (ver arriba) y
  #4 (`## Review` en los task files) se completó después de su lectura. Cerró con: «nada de lo
  que queda toca `src/` ejecutable».

## SECURITY / PERFORMANCE

- **Security:** sin `unsafe`; los contadores no exponen contenido (solo cardinalidades).
- **Performance:** +2 `fetch_add(Relaxed)` por admisión (nanosegundos, fuera del lock de
  escritura en el camino `check_and_mark`… dentro del mismo scope pero sin espera);
  `saturation()` es explícito y no se llama en ingesta.
