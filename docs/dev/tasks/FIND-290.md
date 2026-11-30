---
title: "FIND-290: scoring compuesto y reflexión — medición del residual (sin acción de código disponible)"
kind: task
status: active
description: "Medido en HEAD 2026-11-29: (a) cerrado con consumidor real, (b) fuera de scope por diseño, (c) wirear reflect_session no es menor que el riesgo — generate_run_id acuña un namespace por pase y nada poda reflection/. Se queda PARCIAL con el delta y su dueño."
id: FIND-290
---

# FIND-290 — medición del residual

## Metadata

- **Estado:** ⏳ IN PROGRESS — PARCIAL, con delta y dueño (D4)
- **Creado:** 2026-11-29

**Fila:** [Backlog](../Backlog.md) · 🟡 Media · 🟡 Parcial · 🟢 2-4 h (estimación original).

**Tipo:** verificación de premisa, **cero código de producto**. El residual que la fila
nombra no es implementable sin violar el pre-mortem #2 de su propio origen
(*defaults neutros + opt-in*, MEMG-21 / Task 44).

## Qué exige la fila

Tres residuales, textuales:

| # | Residual | Estado esperado |
|---|---|---|
| (a) | El scoring compuesto (recencia + relevancia + importancia) y el pase de reflexión tienen consumidor real, no sólo tests | con consumidor |
| (b) | Las lecciones de `reflection/<s>/<run_id>` se promueven a L1 con quality gate + provenance (patrón `promote_dream_run` de VER-07) | fuera de scope por diseño |
| (c) | Algún scheduler corre `reflect_session` en el ciclo de mantenimiento (`WIRE-15` era el servicio futuro) | wireado |

## Qué ya está (medido, no re-derivado)

| # | Comando | Salida | Lectura |
|---|---|---|---|
| (a) | `rg -n "perform_auto_recall_scored" --glob '*.rs' .` | `vantadb-node/src/lib.rs:48` (import) · `:1227` (llamada) · `vanta-memory/tests/composite_scoring.rs:23,134` | **cerrado**: consumidor de producción real |
| (a) | `vantadb-node/src/lib.rs:1226-1234` (lectura) | `if owned.trust_aware { perform_auto_recall_scored(…, &CompositeScoring::default(), owned.now_ms) } else { perform_auto_recall_governed(…) }` | la perilla es de host (`memoryRecall({trust_aware:true})`); el default sigue byte-idéntico |
| (b) | `vanta-memory/src/core/reflection/mod.rs:5-7` y `:244-245` (lectura) | *"promotion stays explicit and out of scope (FIND-290)"* / *"session-local until an explicit promotion — FIND-290"* | **fuera de scope por diseño**, escrito en el módulo, no es deuda olvidada |
| (c) | `rg -n "reflect_session" --glob '*.rs' .` | `reflection/mod.rs:351` (definición) + **9 hits en `vanta-memory/tests/reflection.rs`** + 0 en `src/` fuera del módulo | **abierto**: cero llamadores de producción |
| — | `rg -n "fn runner_factory\|promote_dream_run" --glob '*.rs' .` | `promote_dream_run` **sí** tiene consumidor (`vantadb-mcp/src/dreams.rs:275`); el patrón de promotion que (b) pide existe | el molde de (b) está disponible cuando se decida |

**Citas de la fila que ya no coinciden (refrescadas acá):**
`vantadb-node/src/lib.rs:45` → **`:48`**; `:1164` → **`:1227`**. Las dos citas de
`reflection/mod.rs:245` y `:6` **siguen exactas**.

## Por qué (c) no se implementa en esta ola

No es pereza ni falta de tiempo: es una **precondición medida que no existe**.

| Hecho | Evidencia |
|---|---|
| Cada pase acuña un namespace **nuevo** | `generate_run_id` hashea `now_ms` (`vanta-memory/src/core/dream/mod.rs:1215-1224`), y `reflection_namespace` compone `reflection/<session>/<run_id>` (`reflection/mod.rs:290-296`) |
| Nada poda `reflection/` | `rg -n "reflection/" --glob '*.rs' vanta-memory/src src` → sólo el propio módulo. El pase de decay filtra `l1/` explícitamente (`vanta-memory/src/services/scheduler.rs:227-233`) y `run_decay_maintenance_pass` sólo recorre `l1/` (`:236-262`) |
| Nadie lee el resultado en producción | `load_reflection_run` (`reflection/mod.rs:322`) tiene 1 llamador, en `tests/reflection.rs`; la promotion que lo haría útil es (b), fuera de scope |

Conectar `reflect_session` a un ticker del scheduler —a cualquier cadencia— escribe un
namespace por sesión y por pase **sin lector y sin poda**. Eso es exactamente el
*wirear especulativamente* que el pre-mortem #2 prohíbe, y esta vez con una fuga
medible: el número de namespaces crece con `sesiones × pases`, no con el uso.

La salida barata que sí existe ya está entregada: `reflect_session` es `pub` y
pull-based (`reflection/mod.rs:349-350`, *"the owner calls it"*). Un host que quiera
reflexión hoy la llama; lo que falta no es un llamador, es un **consumidor**.

## Delta y dueño (D4)

| Delta | Qué falta exactamente | Dueño |
|---|---|---|
| (b) promotion de lecciones a L1 | Portar el patrón de `promote_dream_run` (`core/dream/mod.rs:927`) sobre `reflection/<s>/<run_id>` con quality gate + provenance (`metadata.reflection.source_ids` ya se escribe, `reflection/mod.rs:254-260`). Es el molde exacto y ya tiene consumidor probado | carril de memoria (`vanta-worker`), cuando el owner decida abrir promotion |
| (c) wiring del pase | **Bloqueado por (b)**: sin promotion, un loop escribe lecciones que nadie lee. Precondición técnica antes de wirear: una regla de retención para `reflection/` (hoy no hay ninguna) | el mismo carril, **después** de (b) |

**No se crea** un `spawn_*` nuevo ni una variable de entorno de cadencia: sería una
superficie con cero consumidores, y `CONFIGURATION.md` (fuera del write-scope de esta
fila) tendría que documentar un knob que nadie gira.

## Contrato mecánico

| Check | Comando | Resultado |
|---|---|---|
| (a) tiene consumidor | `rg -c "perform_auto_recall_scored" vantadb-node/src/lib.rs` | **2** (import + llamada) |
| (b) sigue declarado fuera de scope | `rg -c "out of scope" vanta-memory/src/core/reflection/mod.rs` → **1** (`:6`); `rg -n "explicit promotion" …` → **1** (`:245`) | **2 declaraciones**, una por forma: el doc de módulo dice *out of scope*, el punto de uso dice *until an explicit promotion* |
| (c) sin llamadores de producción | `rg -n "reflect_session" vanta-memory/src \| rg -v "tests/"` | 1 (la definición) |
| Cero código tocado por esta fila | `git diff --stat -- '*.rs'` | sin cambios atribuibles a FIND-290 |
