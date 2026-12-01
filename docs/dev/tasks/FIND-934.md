---
title: "FIND-934: clippy --all-features por crate fallaba, y el arreglo es el cfg que el consumidor ya tiene"
kind: task
status: active
description: "clippy -p vanta-memory --all-features -- -D warnings daba EXIT 101 con dos dead_code en crypto.rs, mientras el workspace salia verde: la union de features siempre da cli a vantadb. El consumidor real esta detras de cli (y encryption), asi que los dos simbolos quedaron bajo #[cfg(feature = \"cli\")]. Y el gate por crate debe ser lib-only: --all-targets lo enmascara via dev-dependency."
---

# FIND-934: el hueco que la unificación de features tapaba

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-934`)
- **Origen:** carril de `FIND-290` (2026-12-01) · **Ver:** `FIND-290`, `FIND-914`
- **Estado:** ✅ COMPLETED (2026-12-01) — commit `585429c36` (+ el step de CI en este lote)

## La premisa, corregida en dos detalles

| Invocación | Antes | Después |
|---|---|---|
`clippy -p vanta-memory --all-features` (sin `-D warnings`) | **EXIT 0** con 2 warnings | 0 |
`clippy -p vanta-memory --all-features -- -D warnings` | **EXIT 101**, 2 errores | **0** |
`clippy -p vanta-memory --lib -- -D warnings` | 0 | 0 (*sin features el módulo `crypto` ni se compila*, así que "limpio" no significaba nada) |
`clippy --workspace --all-targets --all-features -- -D warnings` | 0 | 0 (`Finished in 1m 41s`) |

Y eran **dos** símbolos, no uno: `VerifiedRegistryInfo` (`crypto.rs:1215`) además de `verify_registry_key` (`:1239`).

## La causa, y por qué `cfg` y no `allow`

El consumidor (`src/cli_handlers/encryption.rs:329`, `verify_key_with_reader`) está detrás de **`cli`** *y* de **`encryption`**. Así que la condición efectiva es `cli + encryption`, y **mover los símbolos bajo el `cfg` que los usa es exacto**:

```rust
#[cfg(feature = "cli")]
pub(crate) struct VerifiedRegistryInfo { ... }

#[cfg(feature = "cli")]
pub(crate) fn verify_registry_key(...) -> crate::error::Result<VerifiedRegistryInfo> { ... }
```

Sin el gate, la combinación `encryption` **sin** `cli` —la que construye `vanta-memory --all-features`, porque `erasure` arrastra `vantadb/encryption` pero no `vantadb/cli`— deja los dos sin llamador.

`#[expect(dead_code)]` habría sido peor: se cumpliría **al revés** y reventaría en la combinación **con** `cli`.

## El gate que faltaba, con su trampa

Step nuevo en el job `clippy` existente (hereda `rust-scope`, componente y runner: sin job ni `needs` nuevos):

```yaml
run: cargo clippy -p vanta-memory --all-features --locked -- -D warnings
```

**MUST stay lib-only.** Medido: `-p vanta-memory --all-features --all-targets` es **verde** porque `--all-targets` mete en el grafo el dev-dependency `vantadb = { features = ["cli"] }` y la unificación **vuelve a encender `cli`**. Un gate que sale verde por la razón equivocada es peor que ninguno.

## Verificación

`rustfmt --check src/crypto.rs` → 0 · `nextest -p vantadb --features cli,encryption -E 'test(verify_key)'` → **6/6**, o sea el consumidor sigue vivo tras el gate.

## Colateral declarado (no de esta fila)

`cargo clippy -p vantadb --no-default-features --features encryption -- -D warnings` da `field repeat_ids is never read` en `src/storage/engine/probe.rs:98` — campo que **no existe en HEAD**, lo está añadiendo el carril de `FIND-936`. Es **la misma clase** (combinación `encryption` sin `cli` que nadie lintea), y el mismo tipo de step con `-p vantadb --no-default-features --features encryption` la cubriría. Se comprueba cuando ese carril cierre.
