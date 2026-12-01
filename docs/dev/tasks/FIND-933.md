---
title: "FIND-933: retirada - la premisa era falsa y el remedio empeoraba el estado"
kind: task
status: completed
description: "La fila afirmaba que el workspace no declaraba [profile.dev] y proponia debug=line-tables-only para frenar target/ a 52,7 GB. Falso: Cargo.toml:760-762 declara [profile.dev] opt-level=1 debug=0 strip=none desde db6ad7f79 (26-nov) y Cargo.toml:772 incremental=false desde 5a614422e3 (28-nov). Los 47 GB eran target/debug/incremental, ya desactivado; aplicar el contrato habria SUBIDO debug de 0."
---

# FIND-933: retirada, con la evidencia

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-933`, creada el 2026-12-01)
- **Origen de la refutación:** auditoría **A6** (2026-12-01), verificada por el orquestador
- **Estado:** ✅ COMPLETED — **retirada, no implementada**

## Lo que la fila afirmaba

> *"El workspace no declara `[profile.dev]` ni `[profile.test]`, así que rustc emite DWARF completo por cada crate de test"* — y proponía `debug = "line-tables-only"`.

## Lo que hay en HEAD

```
Cargo.toml:757-763
  # Fast dev profile: balance between compilation speed and runtime performance.
  # opt-level=1 gives ~35% faster builds than 0 while keeping debug usable.
  # debug=1 emits line tables only (no full debug var info).
  [profile.dev]
  opt-level = 1
  debug = 0
  strip = "none"

Cargo.toml:764-772
  # R1-bis (2026-11-28): incremental OFF, y esta vez de verdad. ...
  incremental = false
```

- `[profile.dev]` **sí existe**, con `debug = 0`, desde `db6ad7f79` (**2026-11-26**).
- `incremental = false` desde `5a614422e3` (**2026-11-28**).
- Los **47 GB de `debug`** eran `target/debug/incremental`, **ya desactivado cinco días antes** de que yo escribiera la fila.

## Por qué se escribió mal

`rg '^\[profile\.(dev|test)\]' Cargo.toml` no devolvió nada en mi terminal y lo interpreté como ausencia de la sección, sin abrir el fichero. **El instrumento falló y yo creí al instrumento en vez de al fichero** — la lección que esta misma semana hemos aplicado 30 veces a otras filas, aplicada a la mía.

## Por qué el remedio habría empeorado el estado

`debug = "line-tables-only"` **sube** `debug` de `0` a un nivel con información. Habría re-inflado los artefactos **para arreglar un síntoma que ya estaba apagado por otra vía**. Es el caso raro donde una fila falsa no sólo no ayuda: **resta**.

## Lo que queda de ella

Nada operativo. El espacio en disco sigue siendo un problema real (diez limpiezas hoy), pero su causa es `target/` de compilación en un volumen de 475 GB, no el perfil — y ya está cubierto por `disk-guard` y `target-cleanup.ps1 -AutoSafe -MinFreeGB 10`, que **dos carriles distintos usaron hoy sin que nadie se lo indicara**.
