---
title: "FIND-914: una lane que compila vantadb SIN proveedor y ejecuta los dos tests de EGO-07"
kind: task
status: active
description: "Los dos tests del path sin proveedor de EGO-07 llevan `#[cfg(not(any(remote-inference, embed-local)))]` y ninguna lane de CI producia ese build: ci-rust.yml pasa `-p vantadb . -p vanta-memory .` en una invocacion y vanta-memory enciende remote-inference. Job nuevo `Tests (no embedding provider)` con --no-default-features --features fjall: 2 tests ejecutados, y la prueba negativa vacia el filtro."
---

# FIND-914: el build sin proveedores tiene lane, y su prueba negativa es real

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-914`)
- **Origen:** cierre de `EGO-07` (2026-11-30) · **Ver:** `EGO-07`, `FIND-919`, `FIND-925`
- **Estado:** ✅ COMPLETED (2026-12-01) — commit `1aaecffe9`, job `Tests (no embedding provider)`

## La premisa, medida antes de tocar el YAML

| Probeta | Resultado |
|---|---|
`nextest list -p vantadb --lib --features "cli,arrow,tls,opentelemetry"` + `test(embed_on_put)` | **3 tests**, los dos del `cfg` incluidos |
El mismo set **+ `remote-inference`** | `Starting 0 tests … (2861 skipped)` → `error: no tests to run` |
`cargo check --no-default-features` | compila; el **test binary** no: `E0425` en `src/migration.rs:918` |
`--no-default-features --features "fjall"` | compila el test binary y lista **2** |

El defecto de origen, confirmado en el YAML: `ci-rust.yml:517-520` pasa `-p vantadb … -p vanta-memory` **en una invocación**, y `vanta-memory/Cargo.toml:59` activa `remote-inference` sobre `vantadb`: la unificación vuelve el `cfg` inalcanzable.

## El cambio

Job nuevo **`Tests (no embedding provider)`** en `ci-rust.yml`, entre `test-embedding-features` y `msrv`:

```
cargo nextest run -p vantadb --lib --profile audit \
  --no-default-features --features "fjall" \
  -E "test(/embed_on_put.*without_provider/)" --no-tests=fail --locked --status-level pass
```

- **Aislamiento:** `-p vantadb` **solo**. `vanta-memory` no es dependencia de `vantadb`, y ni el `[dev-dependencies]` ni `cli/arrow/tls/opentelemetry/server` encienden las features de proveedor (`Cargo.toml:156-194`).
- **El set mínimo:** **1 feature, `fjall`**. Con 0 features el test binary no compila (un error, `E0425`); con `fjall` pelado compila los 2677 tests del lib y cuesta una fracción.
- **`--status-level pass`** es a propósito: sin él el perfil `audit` no imprime los PASS y la verificación dependería de creerle al resumen.

## La vara: la prueba negativa

Añadir `remote-inference` a mano **vacía el filtro** y `--no-tests=fail` lo convierte en rojo. Un job que pasa con y sin feature no mide nada; éste no pasa.

## Medición

```
Starting 2 tests across 1 binary (2675 tests skipped)
PASS sdk::api::memory::tests::embed_on_put_batch_rejects_the_whole_batch_without_provider
PASS sdk::api::memory::tests::embed_on_put_without_provider_fails_loudly
Summary: 2 run, 2 passed, 2675 skipped   EXIT=0
```

`actionlint`: **21 workflows, exit 0, 21,9 s**.

## Deltas declarados

1. **No es required** (ni ruleset, ni `ci-gate.yml`, ni `tests-guard`). Un job nuevo gana historial antes de bloquear merges — mismo criterio que `feature-combos`. Decisión del owner.
2. **Tercer test muerto, encontrado de paso:** `src/executor.rs:1851` `auto_embed_insert_marks_unavailable_without_provider` (`#[cfg(not(feature = "remote-inference"))]`, de `FIND-485`) **tampoco corre en ninguna lane**. El filtro de esta lane **no** lo incluye a propósito: su `cfg` no depende de `embed-local`, así que sumarlo debilitaría la prueba negativa (con `embed-local` seguiría seleccionando 1). Ampliarlo es una palabra si se acepta esa asimetría.
3. **`timeout-minutes: 30` es presupuesto, no medición.** El `fjall` pelado medido caliente son 6m48s; el primer run de CI es el número del frío.

## Un defecto del harness, encontrado en el camino

El hook mató `actionlint` por **HUNG (>60 s)** con el cambio y volvió a pasar en el reintento (21,9 s): es **contención de CPU** contra el techo de 60 s de `.githooks/pre-commit:255`, no el bloque. Y el remedio que el propio hook sugería —`SKIP=actionlint`— **no estaba implementado**: no había rama que lo leyera. Corregido el 2026-12-01 (el escape ahora existe y se anuncia como "no lint verdict").
