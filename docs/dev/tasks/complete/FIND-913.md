---
title: "FIND-913: mojibake CP437 eliminado de src/ (116 líneas decodificadas)"
kind: task
status: completed
description: "Secuencias CP437 mal decodificadas en comentarios y mensajes de test de 12 ficheros de src/. Decodificadas por roundtrip exacto cp437→utf-8; medición de líneas mojibake = 0 y 1233 tests de los módulos afectados verdes."
---

# FIND-913

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-12-backlog-codigo-rapido.md` (Task 5, wave 1)
- **Fuente:** fila `FIND-913` del Backlog
- **Esfuerzo:** 🟢 1h · **Prioridad:** 🟢 Baja · **Tipo:** Test/calidad
- **Medición:** scan de la fila (2026-11-30): 34 coincidencias en 6 ficheros · detector por roundtrip (2026-12-12, pre-fix): 48 líneas mojibake en 6 ficheros adicionales de `src/` · post-fix: **0**
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, progreso, planning-and-task-breakdown + `.opencode/references/clean-code-clean-architecture.md` Apéndice V. Ejecución inline: `vanta-worker` caído dos veces por `rate_limit_error` del proveedor (fallback pipeline-run.md:160).

## Impacto mapeado (Regla 0)

- **Ficheros tocados (12):** `src/sdk/types/search.rs`, `src/sdk/types.rs`, `src/sdk/types/graph.rs`, `src/sdk/serialization/mod.rs`, `src/index/search/tests.rs`, `src/cli_handlers/{crud,data}.rs` (sin cambios al final), `src/storage/engine/{txn,delete,get,insert,ops}.rs`.
- **Qué cambia:** solo texto: comentarios y dos mensajes de `assert!` (`"Euclidean scores ≤ 0"`, `"empty entry points → empty results"`) — el mensaje solo se muestra al fallar.
- **Veredicto impacto:** nulo en comportamiento; `cargo check -p vantadb --tests` exit 0 y 1233 tests de los módulos afectados verdes.

## Contrato

`rg` de las secuencias CP437 típicas (`├`, `┬`, `Γ`, `â€` con roundtrip válido) sobre `src/` devuelve 0 líneas mojibake.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Reemplazo manual por palabra o decodificación exacta? | Decodificación exacta: para cada línea con marcadores, `line.encode('cp437').decode('utf-8')`; si decodifica, ESA es la palabra original (no se adivina). Se aplica solo cuando el roundtrip es válido y cambia la línea → sin falsos positivos sobre `├` legítimos de diagramas. Por evidencia. |
| 2 | ¿Hasta dónde? | Todo `src/**/*.rs` (la zona declarada en el plan: "ficheros que contengan las secuencias"): los 6 de la fila + 6 adicionales hallados por el detector. El contrato es 0 sobre `src/`. |

## Invariantes de dominio

- **A preservar:** ningún literal de código ni dato de fixture se reinterpreta: solo se decodifica texto que era UTF-8 mal leído como CP437.
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6)

Sin deuda nueva; se paga drift de encoding acumulado.

## Steps

1. ✅ Detector por roundtrip sobre `src/` (preciso, sin falsos positivos de `├` legítimos) → 48 líneas en 6 ficheros adicionales tras el primer lote.
2. ✅ Decodificar los 12 ficheros (67 + 48 = 115 líneas).
3. ✅ Re-medición → 0 · `cargo check -p vantadb --tests` → 0 · `cargo nextest run -p vantadb --lib -E 'test(index::search) or test(sdk::) or test(storage::engine)'` → 1233 passed, 0 failed.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (0 mojibake) · suite afectada ✅ · task file sync ✅ |
| **Commit** | conventional commit · fila retirada · avance registrado |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only) — 2026-12-12, dos rondas (`ses_d93d6202cffee3xH6GwlOOEbwd`, `ses_d93cd9c07ffexCd31uui5heBm0`).
- **Premisa (H-07):** confirmada por re-medición propia: 115/115 líneas borradas del diff son mojibake genuino; ninguna línea legítima tocada.
- **Enfoque:** decodificación exacta (cp437→utf-8), sin adivinar palabras; el gate por roundtrip distingue mojibake de `├` legítimo de diagramas.
- **Cómo se probó:** detector con gate → 0 · universal (sin gate) → 0 tras corregir `src/sdk/serialization/mod.rs:1241` (`你好`) · `cargo check -p vantadb --tests` → 0 · nextest de módulos afectados 1233 passed.
- **Veredicto:** ronda 1 🔴 CHANGES-REQUIRED (R1 cierre no ejecutado, R2 una línea fuera del gate) → ronda 2 🔴 CHANGES-REQUIRED (R2 ✅ cerrado; R1 = el cierre MCP que ejecuta este ACCEPT; el revisor pidió re-invocarlo para el APPROVE final). El código quedó verificado sin defectos en ambas rondas. Ronda 3 (post-cierre): ✅ APPROVE.

## Notas

- La medición de la fila (34) y el detector (48 + los de la fila) difieren porque la fila contó secuencias sueltas con un set parcial; el detector cuenta líneas con roundtrip válido, que es el criterio del contrato (0).
