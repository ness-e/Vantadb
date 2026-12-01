---
title: "FIND-931: el job del golden instalaba nightly flotante - el artefacto dependia del calendario, no de la API"
kind: task
status: active
description: "El primer run de public-api-golden (f7adc6166) salio rojo con +808 lineas de diff sin un solo cambio de superficie: el golden se genero con nightly 1.101.0 (2026-10-01) y el job instalo el flotante 1.102.0, que anade los auto-traits marker::Move y marker::Forget a 404 entradas Freeze. Pin fijado en el workflow y en el hijo del test."
---

# FIND-931: un gate cuyo artefacto depende del día en que se instala el canal

## Metadata
- **Fuente:** monitor del push `f7adc6166` (2026-12-01), job `Public API Golden (develop)`
- **Origen:** `FIND-925` (que creó el job) · **Ver:** `FIND-925`, `FIND-920`
- **Estado:** ✅ COMPLETED (2026-12-01)

## El rojo, con su aritmética

Primer run del job nuevo:

```
snapshot=11197  current=12005   →  +808 líneas de diff
808 = 2 × 404   →  marker::Move for  +  marker::Forget for
                  uno por cada 404 entradas Freeze/UnsafeUnpin del golden
el golden tenía  marker::Move = 0 · marker::Forget = 0 · 123646 = 0
```

**Cero cambios de superficie.** Lo que cambió fue el **compilador**: el golden se generó con **nightly `1.101.0 (2026-10-01)`** y el job instalaba `nightly` **flotante**, que ese día era **1.102.0**. rustc añadió dos auto-traits a 404 entradas y el diff lo reflejó fielmente — porque el instrumento mide el rustdoc, y el rustdoc cambió.

> Un gate cuyo artefacto depende del día en que se instala el canal **mide el calendario, no la API**. Y ese rojo, si el job fuera required, bloquearía el repo un día al azar.

## El arreglo (dos sitios, no uno)

1. **El workflow**: `toolchain: nightly` → **`nightly-2026-10-01`** (el mismo compilador que generó el golden).
2. **El hijo del test**: `public_api.rs` hacía `.toolchain("nightly")` a pelo, así que aunque el harness fuera pineado el hijo pedía el flotante y el artefacto volvía a moverse. Ahora lee **`VANTADB_PUBLIC_API_TOOLCHAIN`** (por defecto `nightly`, para no cambiar el comportamiento de `main`), y el job fija la variable al mismo pin.

Sin el segundo, el primero no sirve: es el mismo error que arreglar el reloj y seguir mirando el de al lado.

## Verificación

- `actionlint` sobre `ci-rust.yml`: **exit 0, 0,42 s**.
- Local con `VANTADB_PUBLIC_API_TOOLCHAIN=nightly`: `public_api_snapshot_matches_committed_file` → **ok, 8,61 s** (con caché); el mecanismo del env var funciona y el default no cambia para `main`.
- En CI: el pin `nightly-2026-10-01` instala el mismo `1.101.0 (c36f14571)` que generó el golden — el run siguiente es la confirmación.

## Cómo se sube el pin, para que no se redescubra

Regenerar el golden **con la misma fecha** y cambiar los dos sitios (el `toolchain:` del job y el `VANTADB_PUBLIC_API_TOOLCHAIN:` del step). Si se cambia uno solo, el job vuelve a comparar peras con manzanas y a cantar cientos de líneas que no son de nadie.
