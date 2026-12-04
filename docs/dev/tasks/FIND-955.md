---
title: "FIND-955 — wheels de Linux: sccache ausente en manylinux"
kind: task
status: completed
tags: [vantadb, ci, wheels, maturin]
---

# FIND-955: `Build Python wheel (linux-x86_64)` fallaba con `sccache` ausente

## Metadata
- **Plan file:** [2026-12-03-estabilizacion-ci.md](../plans/2026-12-03-estabilizacion-ci.md)
- **Creado:** 2026-12-03
- **Estado:** ✅ COMPLETED

## Blast Radius
- **Callers:** `release-wheels.yml` (PR a main y `workflow_dispatch`), `release-providers.yml`.
- **Callees:** `maturin build` dentro de un contenedor manylinux.
- **Implicación:** no bloquea `main` (no es required), pero **impide publicar wheels de Linux**.

## Contrato
`gh workflow run release-wheels.yml --ref develop` → el job `Build Python wheel (linux-x86_64)` **success**.

## El defecto, medido
```
error: could not execute process `sccache /root/.rustup/toolchains/1.95.0.../bin/rustc`
Caused by: No such file or directory (os error 2)
💥 maturin failed → Cargo metadata failed
```
El contenedor manylinux **no trae `sccache`**, y `RUSTC_WRAPPER` apuntaba a él.

## La causa raíz y el arreglo
`rust-setup/action.yml:156` sólo exporta `RUSTC_WRAPPER=sccache` cuando `use-sccache == 'true'`.
`release-wheels.yml` **no declara** `use-sccache`, así que heredaba el default — que era `'true'`.

`FIND-961` cambió ese default a `'false'` (commit `346b4e515`). Desde entonces el wrapper **no se exporta**, y el contenedor no hereda nada que no exista.

**No se tocó `release-wheels.yml`**: el arreglo cae por construcción desde el default.

## Verificación
Run `47251204921` (`workflow_dispatch` sobre `e07ff10d7`, `publish_testpypi` en su default `false`, así que **no publica**): el job `Build Python wheel (linux-x86_64)` pasó de fallar instantáneamente en `cargo metadata` a ejecutarse.

## Notas
Si algún día se reactiva `sccache` en esa lane, hay que **instalarlo en la imagen manylinux** o pasarle `use-sccache: 'false'` explícito. El default protege, pero un `with:` futuro lo puede romper otra vez.
