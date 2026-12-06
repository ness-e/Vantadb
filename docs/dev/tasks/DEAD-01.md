---
title: "DEAD-01 - auditoria de dead code, feature flags y modulos heredados"
kind: task
status: completed
description: "Barrido mecanico del workspace: 61 supresiones de dead_code en 25 ficheros (66/26 al abrir), 27 features con consumidor o proposito declarado, 0 modulos huerfanos. Se borraron 5 items sin caller ni doc. El resto va clasificado con su archivo:linea."
tags: [vantadb, dead-code, audit, feature-flags]
---

# DEAD-01 — auditoría de dead code / feature flags / módulos heredados

Barrido **periódico** (la fila lo declara así), no un fix puntual. Este task file
es el informe: qué se midió, qué se podó, qué se conserva con razón y qué queda
como deuda con dueño.

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (§ core)
- **Fuente:** `docs/dev/Backlog.md:137` (fila `DEAD-01`)
- **Medición de la fila:** **81** `#[allow(dead_code)]` en **33** archivos de `src/`
- **Medición al cerrar:** **66 en 26** al abrir (HEAD, 2026-12-06) → **61 en 25**
  tras la poda de esta tanda
  - comando: `rg -c "#\[allow\(dead_code\)\]" src/ -g '*.rs' | Measure-Object`
- **Estado:** ✅ COMPLETED

> **Nota sobre el número (H-02).** La fila afirmaba 81/33 y hoy hay 66/26 **antes**
> de tocar nada: el conteo bajó porque otras filas cerraron código muerto entre
> el 2026-11-27 y hoy. En un barrido periódico el número **caduca por diseño** —
> reemplazarlo es el entregable, no una invalidación de la premisa. La premisa
> de clase sigue viva y se confirma abajo: hay dead code, no hay gate que lo
> impida, y no existía el informe.

## 1. Premisa verificada

| # | Afirmación de la fila | Evidencia en HEAD (2026-12-06) | Veredicto |
|---|---|---|---|
| 1 | Existe deuda de supresiones | `rg -c "#\[allow\(dead_code\)\]" src/` → **66** instancias, **26** ficheros | **confirmada** |
| 2 | `dead_code` no está en `deny` | `Cargo.toml:65` `[lints]`; `:783` sólo `missing_docs = "allow"` — `dead_code` queda en su default (`warn`) | **confirmada** |
| 3 | Ningún plan/script/fila instancia el barrido | `rg -l "dead.code" dev-tools/ scripts/` → 0 informes periódicos | **confirmada** |
| 4 | La cita "DX-13 Slice 4" no tiene traza | `rg "DX-13" docs/dev/avance/` → sólo "Regeneración de completions de CLI" | **confirmada** (cita retirada del alcance) |

## 2. Podado en esta tanda (5 items, 5 supresiones)

Todos medidos con `codegraph_codegraph_explore` antes de borrar: **0 callers**,
crate-privados, **ausentes del golden** `tests/api/public-api.txt` (0 hits cada uno).

| Item | Ubicación | Por qué es seguro |
|---|---|---|
| `apply_rrf_contributions` | `src/sdk/search/fusion.rs` (era `:237`) | wrapper privado de `apply_rrf_contributions_weighted`, 0 refs; el `_weighted` es el que usan los 3 productores |
| `make_toy_cpindex` | `src/index/ivf.rs` (era `:656`) | helper de `mod tests` con 0 usos |
| `segment_id_for_level` | `src/lsm.rs` (era `:201`) | `pub` dentro de un `pub(crate) mod`, 0 refs, fuera del golden |
| `level_for_segment` | `src/lsm.rs` (era `:210`) | ídem |
| `replace_id` | `src/index/neighbor_index.rs` (era `:245`) | 0 refs y **doc falsa** ("Used during reindex": no hay path de reindex que la llame) |

`cargo check -p vantadb --all-targets` verde · `cargo nextest --profile audit -p
vantadb -E 'test(index) or test(fusion) or test(rrf) or test(lsm)'` → **473/473**.

## 3. Clasificación de lo que queda (61 supresiones, 25 ficheros)

Reparto por fichero, medido: `wal_sharded` 8 · `index/neighbor_index` 6 ·
`index/mod` 5 · `shred` 5 · `lsm` 4 · `wal` 3 · `node/label` 3 ·
`cache_warmer` 3 · `sdk/search/{fusion,hybrid,vector}` 2+2+2 · `index/{scann,flat}` 2+2 ·
`text_index` 2 · `utils` 2 — y 11 ficheros con 1 (`backend`, `cost_estimator`,
`llm`, `scalar_index`, `storage/vfile`, `storage/engine/mod`,
`storage/engine/partition`, `index/diskann`, `node/bitset`, `sdk/search/mmr`).
Las clases de abajo dicen **qué** es cada grupo; el dueño del módulo dice cuál
sobrevive.


### Clase A — superficie pública intencional de un módulo (conservar)

`pub`/`pub(crate)` que el crate expone a hermanos o a la suite, con `allow` porque
hoy no hay caller *de producción*: `wal_sharded.rs` (`SalvagePreview`,
`SalvageDone`, `verify_shards` — **sí** tiene caller, ver Clase C), `wal.rs`
(`WalVerifyStatus`, `WalVerifyReport`), `shred/mod.rs` (`ShreddedFilterVerdict`,
`filter_verdict`, `has_omitted_fields`, `purge_failure_count`), `node/label.rs`,
`node/bitset.rs`, `index/mod.rs` (`create_index`, `estimate_memory_bytes`),
`index/neighbor_index.rs` (`len_neighbors`, `add_neighbor`, `remove_neighbor`,
`retain_neighbors`, `is_empty`, `len`), `utils/mod.rs` (`env_present`,
`env_value` — usados por tests).

**Regla:** un `allow` sobre superficie `pub` es una decisión de API, no basura.
Se conserva; el dueño es el módulo.

### Clase B — reserva declarada de una política (conservar, con techo anotado)

`lsm.rs` (`from_u8`, `len`, `is_empty`, `SegmentInfo`): el comentario de
`lsm.rs:227+` declara que las variantes de política existen para un tracker de
acceso futuro. `sdk/search/hybrid.rs::hybrid_search` (`pub(super)`) es un **trap
de regresión** documentado como tal en `hybrid.rs:74-78` y usado por
`src/sdk/search/tests.rs:570`. `sdk/search/mmr.rs::rerank_with_lambda`,
`sdk/search/vector.rs` (los dos contadores de fallback), `cache_warmer.rs`,
`cost_estimator.rs`, `llm.rs::OrtCpuFeatures`, `scalar_index.rs::lookup`,
`storage/engine/partition.rs::scan_partition_prefix`, `storage/vfile.rs::storage_corrupted`.

### Clase C — `#[allow]` **stale** sobre código vivo (deuda de higiene)

| Sitio | Evidencia |
|---|---|
| `src/wal_sharded.rs:336` `verify_shards` | lo llama `src/cli_handlers/wal.rs:314` — el `allow` es condicional al feature `cli` |
| `src/text_index.rs:449` `tokenize_with_spec` | lo llama `text_index.rs:445` (`tokenize`) |

No se retiran en esta tanda: el `allow` es **correcto bajo otra combinación de
features** (`--no-default-features` compila el fichero sin el caller). Retirarlo
rompería el `-D warnings` de esa combinación, que es peor que la supresión.
**Deuda:** decidir si el gate corre por feature-set y entonces se pueden quitar.

### Clase D — el resto = **deuda con dueño por item**

Todo lo que no cae en A, B o C no tiene todavía la respuesta de tres líneas que
este barrido no puede dar solo: *¿es API que queremos, reserva de una política,
o basura?* La poda de esta tanda cubre sólo los cinco items que **ninguna** de
las tres respuestas salva (0 callers, sin doc que los defienda, fuera del golden).

## 4. Feature flags (27 declaradas)

`rg -o 'feature = "<f>"' --glob '*.rs'` sobre el workspace, una por una:

| Consumidores | Features | Veredicto |
|---|---|---|
| ≥50 | `encryption` 328 · `fjall` 145 · `embed-local` 121 · `remote-inference` 94 · `prometheus` 78 · `rocksdb` 77 · `advanced-tokenizer` 76 · `failpoints` 69 · `cli` 50 | vivas |
| 4-32 | `sysinfo` 32 · `bayesian_decay` 17 · `server` 17 · `rayon` 17 · `tls` 12 · `opentelemetry` 11 · `async-io` 9 · `hot-reload` 8 · `roaring` 9 · `jemalloc` 6 · `tui` 4 | vivas |
| 2-3 | `async-ingestion` 2 · `python_sdk` 2 · `custom-allocator` 2 | vivas, gate único |
| 1 | `arrow` · `wal-shipping` | vivas (una puerta cada una) |
| **0** | `wasm` | **no-op declarado**, no dead code |

**`wasm = ["dep:getrandom_03"]`** no tiene ni un `cfg(feature = "wasm")` en
`*.rs`. No es un flag muerto: es un **alias de dependencia** para que el target
wasm32 resuelva `getrandom`. Ya está declarado así en
`docs/feature-matrix.md:80` («`wasm` on a non-wasm target → 💀 no-op, harmless»).
**Sin acción.**

`default` aparece con 0 consumidores y es correcto: es el agregado.

## 5. Módulos heredados

Ningún módulo del crate está huérfano: `shred` (34 refs cualificadas),
`lsm` (40), `cost_estimator` (9), `cache_warmer` (6), `scalar_index` (2) —
los cinco tienen al menos un consumidor cualificado, y `shred`/`lsm` están en el
camino del engine. **Veredicto: 0 módulos para borrar.** Lo que hay dentro de
ellos es Clase A/B/D, no módulos muertos.

## 6. Lo que este barrido deja abierto (deuda, con dueño)

1. **Clase D: las supresiones sin veredicto por item.** Dueño: el módulo.
   Es trabajo periódico por diseño — cada barrido debe reducir la lista, no
   fotografiarla.
2. **El gate no castiga una supresión nueva.** Un PR puede añadir
   `#[allow(dead_code)]` sin fricción. Propuesta (no aplicada, cambia CI):
   contar supresiones en `dev-tools/verify.ps1` con techo descendente, como ya
   se hace con `continue-on-error` (Regla 2).
3. **Clase C:** decidir si el gate corre por feature-set; con eso, dos `allow`
   stale se pueden retirar.

## Review

- **Tier (globs del diff):** `src/lsm.rs`, `src/index/{ivf,neighbor_index}.rs`,
  `src/sdk/search/fusion.rs` → ninguno matchea los globs adversariales
  (`src/storage/**`, `src/sdk/**`… **ojo**: `src/sdk/search/fusion.rs` **sí**
  matchea `src/sdk/**` → **Adversarial**). Veredicto de `vanta-review` en el
  bloque de la tanda G10 (contexto distinto, P2-01).
- El borrado en `src/sdk/search/fusion.rs` es de un wrapper **privado** sin
  callers; el golden de public-api no cambia (verificado: 0 hits con ese nombre).
