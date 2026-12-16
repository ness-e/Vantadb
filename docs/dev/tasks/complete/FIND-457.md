---
title: "FIND-457: los 9 hallazgos W1 no eran defectos; quedan 8 cierres y 1 deuda de tamaño"
kind: task
status: completed
description: "Los 9 IDs W1-02..W1-10 son todos Info y 8 dicen «sin acción»: eran verificaciones positivas, no P2/P3. Se re-midieron los claims numéricos contra HEAD y quedó una sola deuda real (W1-05: 12 ficheros de src/ superan 2 000 líneas), bloqueada por los carriles Rust vivos."
---

# FIND-457: el lote W1 no tenía nueve arreglos pendientes

## Metadata

- **Fuente:** `docs/dev/Backlog.md` → `FIND-457` (plan `2026-12-04-correcciones-lote.md`, § docs)
- **Esfuerzo:** 🔴 declarado 1-2 sem; el cierre real es documental + deuda
- **Tipo:** lote de auditoría (`kind: review` fuente) — sin código
- **Creado:** 2026-12-05
- **Estado:** ✅ COMPLETED — ronda 1 CHANGES-REQUIRED (conteo W1-05 falso), corregido y verificado por el orquestador contra `HEAD`: **12** ficheros >2 000 lineas (`git ls-tree` sobre todo `src/`, 289 ficheros).
- **Medición:** filas `W1-*` en `docs/dev/reviews/audit-deep-w1-core-rust-20261020-033416.md` → **9 IDs únicos** (W1-02…W1-10), cada uno listado 2× (tabla + índice) → 18 hits. Severidades: `rg -o '\| \`W1-\d+\` \| (\w+) \|'` → **9 × Info, 0 Medium, 0 Low**. Fix propuesto: **8 × «Sin accion»** + 1 con acción (`W1-05`). Re-medición 2026-12-05: `todo!`/`unimplemented!` en `src/` → **0** (igual); ficheros > 2 000 líneas → **12** de los 289 `.rs` de `src/` (era 4), medidos a `HEAD` con `git show` (no del working tree); los 3 candidatos a dead code siguen teniendo call-sites (4/2/2 refs).
- **Archivo tocado:** `docs/dev/reviews/audit-deep-w1-core-rust-20261020-033416.md` (§ Disposición, nuevo)
- **SDP:** `documentation-skill`. Sin código nuevo.

## Impacto mapeado (Regla 0)

- **Leído completo:** `docs/dev/reviews/audit-deep-w1-core-rust-20261020-033416.md` (93 líneas), `docs/dev/Backlog.md:419` (fila), y solo lectura de `src/` para medir (no se editó: dos carriles Rust vivos).
- **Referencias hacia dentro:** la fila del Backlog y el plan citan el review; el review cita `docs/dev/reviews/audit-deep-sintesis-20261020-033416.md`.
- **Referencias hacia fuera:** `src/**` (los claims), `tests/certification/stress_protocol.rs`, `docs/api/scores.md` (R-8).
- **Veredicto:** se cierra el lote en su propio reporte con disposición por ítem; ningún cambio en `src/`, ningún cambio en docs de API.

## Por qué no eran nueve defectos

El Backlog los describía como «9 hallazgos P2/P3 … drift entre el código, la documentación y la configuración … Fix: corregir item por item». Medido contra el propio reporte:

| Clase | IDs | Qué es en realidad |
|---|---|---|
| Verificación positiva, «sin acción» | W1-02, 03, 04, 06, 07, 08, 09, 10 | El core **cumple**: ~14 `unwrap()` en producción (no 2 098), 17 enums `#[non_exhaustive]`, 0 `todo!`, sin dead code confirmado, `unsafe` concentrado y documentado, límite de capa `src → sdk` limpio |
| Deuda de mantenibilidad | W1-05 | Ficheros > 2 000 líneas, con acción declarada (2-3 d) |
| Medium de la wave, fuera de esta fila | `FIND-396` | El bloque `unsafe` de `txn.rs:612` sin `SAFETY:`; se registró por separado |

El propio veredicto del review ya lo dice («PASS CON OBSERVACIONES»), así que el defecto era del **registro**, no del código: una fila que promete nueve arreglos y no tiene ninguno.

## Re-medición (Regla 11)

| ID | 2026-10-20 | 2026-12-05 | Lectura |
|---|---|---|---|
| W1-05 | 4 ficheros > 2 000 | **12** de 289 `.rs` > 2 000 y **32** > 1 300: `src/sdk/api/memory.rs` 5 025 · `src/wal.rs` 4 495 · `src/storage/vfile.rs` 3 402 · `src/config.rs` 3 319 · `src/executor.rs` 3 147 · `src/sdk/search/tests.rs` 2 895 (2 944 en working tree) · `src/llm.rs` 2 666 · `src/sdk/serialization/mod.rs` 2 594 · `src/storage/engine/mod.rs` 2 368 · `src/parser/mod.rs` 2 227 · `src/planner.rs` 2 182 · `src/sdk/api.rs` 2 037 | La deuda **creció**: `memory.rs` (2 421 → 5 025) y `wal.rs` (1 870 → 4 495) más que duplicaron; `executor.rs` pasó de 1 653 a 3 147. Solo 8 de los 9 nombrados siguen > 2 000 (`server/handlers.rs` bajó a 1 754) |
| W1-04 | 0 `todo!`/`unimplemented!` | 0 | Sin cambio |
| W1-06 | 3 candidatos con call-sites | `hit_to_json` 4 · `rate_limit_error_response` 2 · `apply_hot_reload_from_value` 2 | Sin cambio |

`W1-02`/`W1-07`/`W1-09` **no** se re-midieron con método comparable (el reporte separó producción de test por el primer `#[cfg(test)]` y contó tres formas de `unsafe`); publicar un número con otro método habría fabricado un drift. Su disposición es «sin acción», no un claim numérico.

## Verificación

```powershell
# conteo de IDs y severidades
rg -o '\| `W1-\d+` \| (\w+) \|' docs/dev/reviews/audit-deep-w1-core-rust-20261020-033416.md
# W1-05 (todos los .rs de src/, líneas a HEAD — no del working tree)
git ls-tree -r --name-only HEAD -- src | Where-Object { $_ -like '*.rs' } | ForEach-Object {
  $n = @(git show "HEAD:$_").Count
  if ($n -gt 2000) { "{0}`t{1}" -f $n, $_ }
} | Sort-Object { [int](($_ -split "`t")[0]) } -Descending
rg -n 'todo!\(|unimplemented!\(' src/ -g '*.rs'    # → 0
node scripts/docs/check-links.mjs                  # → 0 broken
node scripts/docs/check-docs.mjs                   # → GATING: all clear
```

## Deuda (código, no documental)

- **W1-05 — partir por subdominio los 12 ficheros > 2 000 líneas** (11 de módulo + `src/sdk/search/tests.rs`, puro test, que no cuenta como deuda de módulo). Punto de entrada por tamaño (líneas a `HEAD`): `src/sdk/api/memory.rs:1` (5 025), `src/wal.rs:1` (4 495), `src/storage/vfile.rs:1` (3 402), `src/config.rs:1` (3 319), `src/executor.rs:1` (3 147), `src/sdk/search/tests.rs:1` (2 895), `src/llm.rs:1` (2 666), `src/sdk/serialization/mod.rs:1` (2 594), `src/storage/engine/mod.rs:1` (2 368), `src/parser/mod.rs:1` (2 227), `src/planner.rs:1` (2 182), `src/sdk/api.rs:1` (2 037). **Bloqueada**: `src/**` está tomado por dos carriles Rust vivos; es refactor de 2-3 d sin cambio de comportamiento. Requiere decisión de owner sobre ventana.

## Review

Pass adversarial propio: se contrastó la fila del Backlog contra el reporte original ítem por ítem, y cada número nuevo se re-midió con el comando que queda escrito.

- **Hallazgo propio corregido en la ronda:** la primera versión contaba 18 filas `W1-*` como si fueran 18 hallazgos; son 9 IDs repetidos en la tabla y en el índice. Queda explicitado para que nadie vuelva a contar el índice como hallazgos.
- **Review P2-01 externo, ronda 1 — CHANGES-REQUIRED.** 1 Blocking + 1 Required + 2 Nit, todos de la medición, aplicados en esta ronda:
  - **Blocking:** el «6 ficheros > 2 000» era falso. El escaneo completo de `src/` da **12**; además 4 de los 6 listados (`storage/vfile.rs`, `llm.rs`, `storage/engine/mod.rs`, `planner.rs`) no estaban en el bucle del comando publicado. Comando, lista completa y §Deuda corregidos.
  - **Required:** el rótulo «contra `HEAD`» leía el working tree con `Get-Content` (`tests.rs` 2 944 vs 2 895 en `HEAD`). La medición ahora usa `git show HEAD:<f>` y lo declara; el working tree se cita solo como nota.
  - **Nit:** la cita del Backlog pasa a su severidad literal («0 Medium + 9 Low/Info», 🟢 Baja; «P2/P3» era el título de la fila, no su severidad); `FIND-396` se nombra con su absorbedor real, `FIND-591`, en vez de «se registró por separado».
- **Veredicto:** pendiente de la ronda 2 del review P2-01 (ronda 1: changes-required).
- **Deuda de proceso:** `vanta-review` como agente distinto no estaba disponible al escribir el task file; el review P2-01 externo llegó después y dictó changes-required.
