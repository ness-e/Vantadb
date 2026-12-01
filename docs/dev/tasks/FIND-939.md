---
title: "FIND-939: el calentador ya tiene denominator - par attempts/hits en el snapshot, contado en el evento"
kind: task
status: active
description: "El gauge de aciertos del calentador solo lo alimentaba el modulo de tests, y un acierto sin intentos no dice si paga. Se exponen cache_warmer_prefetch_attempts y _hits en OperationalMetricsSnapshot, contados en el retorno no vacio de suggest_warm_ids y en record_prefetch_hit. Medido: 57-60/57-60 con calentador, 0/0 sin, y el costo acompanante es +85,8 a +113,8 por ciento."
---

# FIND-939: el calentador, con denominador

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-939`)
- **Origen:** cierre de `FIND-935` (2026-12-01) · **Ver:** `FIND-935`, `FIND-920`, `FIND-121`
- **Estado:** ✅ COMPLETED (2026-12-01) — commit `eaec3532d`

## El hueco

`CacheWarmer::metrics()` era el **único** alimentador del gauge `vantadb_cache_warmer_prefetch_hits`, y su único llamador era `#[cfg(test)]`. Además:

> **`prefetch_hits` solo cuenta colocaciones: sin intentos no dice si el calentador paga.**

El carril de `FIND-935` tuvo que medirlo **a mano** para descubrir que el calentador **mueve** trabajo en vez de quitarlo. Esa medición no se podía repetir sin volver a instrumentar.

## El arreglo

Dos contadores estáticos (`CACHE_WARMER_PREFETCH_ATTEMPTS_TOTAL`, `CACHE_WARMER_PREFETCH_HITS_TOTAL`) + `record_cache_warmer_prefetch_{attempts,hit}()`, llamados **en el evento** — el mismo idioma que `FIND-920` — y expuestos en `OperationalMetricsSnapshot`.

**Por qué ese par y no un acierto suelto:** lo que el mecanismo **realmente distingue** en su frontera es (a) cuántos warm-ids **entrega** al camino de lectura —cada uno es una materialización que alguien paga— y (b) cuántos de esos logran insertarse.

Y un detalle que evita contar de más: `attempts` se cuenta en el **retorno no vacío** de `suggest_warm_ids`, **no en la consulta**. Una consulta que no entrega nada no cuesta materialización, y los tests lo fijan.

**Techo declarado:** el par mide **rendimiento de colocación**, no beneficio. El beneficio sólo se ve comparando servido/tiempo — que es exactamente lo que `FIND-935` midió a mano.

## Medición

| | con calentador | sin |
|---|---|---|
`attempts` | **57-60** | **0** |
`hits` | **57-60** | **0** |
p50 `get`×75 | 114-140 µs | 62-72 µs |
Coste acompañante | **+85,8 % / +93,6 % / +113,8 %** (una corrida invertida: −36,6 %) | — |

`attempts == hits` en **4/4** corridas ⇒ **el calentador no pierde materializaciones: las mueve.** Es `served == hits` de `FIND-935`, ahora **desde el snapshot** y sin instrumentar a mano.

## Verificación

- `check --profile ci --all-targets` (+ `--features prometheus`): **sin warnings** · `clippy` limpio · `fmt --check` OK.
- `nextest -p vantadb --lib --profile audit` → **2740 passed, 2 skipped, 0 failed**.
- **Chequeo de mutación 3/3 detectadas:** quitar el `record_*` del hit → falla "hits must be visible on the snapshot"; quitar el bump de `attempts` → falla "one id handed out must be one attempt"; sobrecontar en la entrada → fallan el test de consulta vacía **y** el de ids ya cacheados.
- `tests/api/public-api.txt`: **4 líneas** por inserción ordenada (2 campos **y 2 funciones**, porque `pub use core::*` hace públicas las `record_*`).

## Lo que no se pudo verificar aquí, y quién lo verifica

**El golden no se pudo correr en local**: el pin de nightly vive en el workflow, y un canal flotante reproduce el ruido de `FIND-931` (>800 líneas sin cambio de superficie). **El veredicto es el job `public-api-golden` de `develop`** — que es exactamente para lo que `FIND-925` lo puso ahí y `FIND-931` le puso el pin.

## Declarado

- **Zona rota por compilación:** `src/sdk/serialization/conversions.rs` tiene el literal exhaustivo de `OperationalMetricsSnapshot` en un test; añadir campos **no compila** sin esas 2 líneas. Mínimo y declarado.
- `CacheWarmer::clear()` conserva su `#[allow(dead_code)]`: **no es la ruta del gauge**, es otra fila.
- **Comportamiento del calentador intacto:** `suggest_warm_ids` devuelve el mismo `Vec`; sólo colecciona en local y cuenta.

## El golden: la edicion a mano tenia una errata, y la cazo el gate

El cierre declaro que el golden crecia **4 lineas** por insercion ordenada y que el veredicto seria del job `public-api-golden`. **Se adelanto el veredicto: lo cazo el pre-push**, no hizo falta esperar a CI.

```
line 4064:
  snapshot: pub fn vantadb::metrics::record_cache_warmer_prefetch_hits()   ← plural, escrito a mano
  current:  pub fn vantadb::metrics::record_cache_warmer_prefetch_hit()    ← singular, lo que hay en el codigo
```

**Una `s` de mas.** Se regenero con el pin (`VANTADB_PUBLIC_API_TOOLCHAIN=nightly`, `nightly` local = `1.101.0 (2026-10-01)`, el mismo que genero el golden) y `VANTADB_PUBLIC_API_UPDATE=1`: **1 linea cambiada, 1 borrada** — exactamente la errata, y nada mas. Eso confirma ademas que la insercion a mano era correcta en las otras tres lineas y en el orden.

**Lo que esto dice del andamiaje:** el golden ya se verifica en **dos** sitios (pre-push y el job de `develop`), ambos con el pin fijado. La errata habria llegado a `main` sin el segundo, y el primero la paro en el commit.
