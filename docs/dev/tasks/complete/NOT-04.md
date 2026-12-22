---
title: "NOT-04: poda dinámica por entropía semántica — spec, benchmark y bug bytes/chars"
kind: task
status: in-progress
description: "Spec de la poda L0→L1 por entropía (criterio, métrica de retención/calidad), benchmark medido sobre corpus etiquetado y fix del bug que cuenta bytes en vez de chars (el texto CJK/emoji corto nunca se podaba)."
---

# NOT-04: Poda dinámica por entropía semántica (spec + benchmark + bytes→chars)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 9)
- **Fuente:** Backlog `NOT-04` (Bloque 4 §3.2; inspirado en REMem ICLR 2026 y MemGPT)
- **Esfuerzo:** 🟡 2d (appetite del plan)
- **Prioridad:** 🟡 P2
- **Tipo:** Rust (`vanta-memory`) + research doc
- **Turns estimados:** ~20
- **Medición:** `rg -n "2\.5|< 15" vanta-memory/src/core/conversation/l0_recorder.rs` → `:234` (`len() >= 15`), `:271` (`len() < 15`, `2.5`); `rg -c "trivial|entropy" vanta-memory/tests` → 0 tests de integración
- **Creado:** 2026-12-22T18:13
- **last-synced:** 2026-12-22T18:27
- **Estado:** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas — métrica de calidad y calibración resueltas por el benchmark (Notas)
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `vanta-memory/src/services/pipeline_worker.rs:485` (`run_l1_inner`), `vanta-memory/src/core/conversation/consolidation.rs:88` (backfill FIND-745), `vanta-memory/src/utils/sanitize.rs:21` (re-export `now_ms`/`sanitize_component`/`sanitize_key`) |
| Callees | `vantadb::sdk` (`Embedded`, `MemoryInput`), `sha2`, `serde_json`, `web_time` |
| Implicaciones | Cambia el predicado de indexabilidad L0→L1 **solo para texto multi-byte corto** (CJK, emoji, acentos): más poda, nunca menos. FIND-745 no cambia su forma ni su punto de escritura; su conjunto de mensajes indexables puede achicarse. Firma pública de `is_trivial_noise` sin cambio. Sin migración de datos. Sin impacto de performance material (O(n) sobre chars, igual que antes). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vanta-memory/src/core/conversation/l0_recorder.rs` (937 L), `vanta-memory/Cargo.toml`, `.opencode/rules/memory-budget.md`, `.opencode/references/clean-code-clean-architecture.md` §V.
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `serde`, `thiserror`, `vantadb::sdk`, `sha2`, `tracing`, `web_time`.
- **Archivos que referencian a los editados (referencias entrantes):** `is_trivial_noise` → solo `l0_recorder.rs:237,403,542,736-749` (`rg`); `read_indexable_messages` → `services/pipeline_worker.rs:485`, `core/conversation/consolidation.rs:88`; `now_ms`/`sanitize_component`/`sanitize_key` → `utils/sanitize.rs:21`.
- **Veredicto impacto:** BAJO-MEDIO. Un predicado de filtrado con dos consumidores internos. El peor caso es podar de más (retención < 1) → lo mide el benchmark con corpus etiquetado; el peor caso inverso (no podar) no pierde datos porque L0 conserva todo.

## Contrato

"`cargo nextest run -p vanta-memory -E 'test(trivial_noise)'` pasa y el benchmark retención/calidad L0→L1 queda medido sobre un corpus etiquetado (retención = 1.0 · precisión ≥ 0.85), con los umbrales `15`/`2.5` justificados por sweep y el bug bytes→chars corregido con test de regresión multibyte."

## Spec (SDD)

- **ref:** plan Task 9 (NOT-04) + este task file.
- **delta:**

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Unidad de longitud del gate | A) `chars().count()` (la intención documentada dice "15 chars") / B) seguir con `len()` bytes | A | ✅ decidido-por-evidencia: `l0_recorder.rs:230` documenta "length is < 15 chars"; el filler list compara texto plegado a minúsculas, no bytes. B es el bug: "谢谢谢谢谢谢" = 6 chars/18 bytes nunca se poda |
| 2 | Dónde se aplica la poda | A) metadata en captura + filtro L0→L1 (estado actual) / B) solo captura / C) solo L1 | A (se conserva) | ✅ decidido-por-evidencia: L0 es el buffer durable (nunca pierde), L1 es índice; `read_indexable_messages` es el único gate que consumen `pipeline_worker.rs:485` y `consolidation.rs:88`. No se borra nada en captura |
| 3 | Los `15` chars se mantienen | A) mantener 15 / B) recalibrar | A salvo que el sweep muestre mejor par | ✅ medido por sweep del benchmark (ver `docs/dev/research/not-04-pruning.md`) |
| 4 | La entropía `2.5` se mantiene | A) mantener 2.5 / B) recalibrar | A salvo que el sweep muestre mejor par | ✅ medido por sweep del benchmark (ver `docs/dev/research/not-04-pruning.md`) |
| 5 | Métrica de calidad | A) retención (útiles conservados) + precisión (ruido podado) sobre corpus etiquetado a intención / B) solo contar podados | A | ✅ A: la métrica de B no distingue podar ruido de podar memoria útil; A hace visible el trade-off |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:**
  - L0 nunca pierde mensajes: la poda solo decide indexabilidad L1 (`read_indexable_messages`); `record_turn` persiste todo.
  - FIND-745: el marcador `l0_consolidated/<session>` no cambia de forma, de namespace ni de punto de escritura (solo después de persistir el pass).
  - Sin panics: el conteo es por `chars()`, nunca slicing por byte.
  - Retención = 1.0 sobre el corpus: ningún mensaje etiquetado útil se poda.
- **Comandos de verificación:** `cargo nextest run -p vanta-memory -E 'test(trivial_noise)'`; `cargo clippy -p vanta-memory --all-targets -- -D warnings`; `cargo fmt --check`.
- **Deuda pendiente:** el filler list sigue siendo una lista hardcodeada de 25 frases (V.4 🟡: `is_trivial_noise` > 20 líneas); la entropía deja pasar frases cortas con caracteres todos distintos (limitación medida y documentada en el research doc).

## Fases explícitas — SECURITY | PERFORMANCE

- **SECURITY:** no aplica. Función pura sobre texto ya capturado, sin input externo nuevo, sin auth, sin dependencias nuevas, sin FFI.
- **PERFORMANCE:** no aplica como optimización. El predicado sigue siendo O(n) sobre el texto; el fix no cambia la complejidad (mismo recorrido, distinta unidad de conteo). El benchmark de esta tarea mide **calidad**, no velocidad (Regla 9 aplica al claim de calidad: se mide con corpus, no se estima).

## Fase 1 — Evidencia de Debugging (bug: `len()` bytes en el gate de chars)

- **Repro:** `is_trivial_noise("谢谢谢谢谢谢")` → `false` hoy (18 bytes ≥ 15), aunque son 6 chars sin entidades y entropía 1.0. Igual con `"👍👍👍👍👍👍"` (24 bytes / 6 chars, entropía 0).
- **Hipótesis:** `trimmed.len()` (`l0_recorder.rs:234,271`) cuenta bytes UTF-8; el umbral está pensado en caracteres → todo texto multi-byte cruza el umbral con pocos caracteres y nunca entra a la rama de entropía/fillers.
- **1 variable controlada:** unidad de conteo (bytes → chars), todo lo demás constante.
- **Test RED:** `test_trivial_noise_multibyte_counts_chars` (y el benchmark, cuya precisión cae por los mismos casos) verificados en rojo antes del fix.

## Steps

| # | Step | Archivos | Verify | Estado |
|---|------|----------|--------|--------|
| 1 | RED: test multibyte + benchmark de poda (corpus etiquetado + sweep) | `vanta-memory/src/core/conversation/l0_recorder.rs` | `cargo nextest run -p vanta-memory --lib -E 'test(trivial_noise)'` → falla por la razón correcta | ✅ |
| 2 | GREEN: `chars().count()` en el gate + umbrales nombrados (`MIN_SIGNIFICANT_CHARS`, `ENTROPY_THRESHOLD`) y forma parametrizada para el sweep | `vanta-memory/src/core/conversation/l0_recorder.rs` | `cargo nextest run -p vanta-memory --lib -E 'test(trivial_noise)'` → verde | ✅ |
| 3 | Benchmark medido antes/después (salida del sweep capturada) | `vanta-memory/src/core/conversation/l0_recorder.rs` | `cargo nextest run -p vanta-memory --lib -E 'test(trivial_noise)' --no-capture` | ✅ |
| 4 | Spec de poda + métricas + calibración en el research doc | `docs/dev/research/not-04-pruning.md` | `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs` | ✅ |
| 5 | Verify full scoped + review P2-01 (agente distinto) + commit local + Backlog | zona exclusiva | `cargo clippy -p vanta-memory --all-targets -- -D warnings` + `cargo fmt --check` + contrato | ⏳ IN PROGRESS |

### Resultado de los steps 1-4

- **RED:** `test_trivial_noise_multibyte_counts_chars` falló con `assertion failed: is_trivial_noise("谢谢谢谢谢谢")` (18 bytes ≥ 15 → nunca se podaba); el benchmark falló con precisión 0.842 < 0.85.
- **GREEN:** `chars().count()` en el gate de longitud → contrato en verde (4/4) y barrido con precisión 0.947 / retención 1.000 en 15/2.5.
- **Benchmark:** tabla antes/después en [not-04-pruning.md](../research/not-04-pruning.md).

## Verification

| Comando | Resultado |
|---|---|
| `cargo nextest run -p vanta-memory -E 'test(trivial_noise)'` | ✅ 4/4 |
| `cargo nextest run -p vanta-memory` (suite completa del crate) | ✅ 862 passed, 2 skipped |
| `cargo clippy -p vanta-memory --all-targets -- -D warnings` | ✅ |
| `cargo fmt -p vanta-memory -- --check` | ✅ |
| `node scripts/docs/check-links.mjs` | ✅ exit 0 |
| `node scripts/docs/check-docs.mjs` | ⚠️ exit 1 por `docs/dev/tasks/complete/H3-05.md` (carril ajeno, sin frontmatter); NOT-04 sin violaciones |
| `pwsh scripts/validate-docs-coverage.ps1` | ✅ 0 gaps |
| `node scripts/docs/gen-index.mjs --check` | ⚠️ ya estaba desactualizado antes de esta tarea (drift ajeno en `docs/index.md`); regeneración = bookkeeping del orquestador |

## Dependencias

- FIND-745 — cerrada (marcador durable de consolidación; consumidor de `read_indexable_messages`).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente distinto, sesión `ses_d602654bfffeoINYKgYQIyzjH1`); tier **Fast** (`docs/dev/**` + crate de memoria sin paths adversariales).
- **Premisa (H-07):** confirmada por el revisor re-ejecutando `cargo nextest run -p vanta-memory -E 'test(trivial_noise)'` → 4/4, y verificando el pre-estado con `git show HEAD:vanta-memory/src/core/conversation/l0_recorder.rs` (`trimmed.len() >= 15` en `:234`, `:271`).
- **Enfoque:** `chars().count()` correcto; alternativas evaluadas y descartadas por el revisor (contar solo ASCII, grapheme clusters, mantener bytes).
- **Cómo se probó:** contrato re-ejecutado, sweep `--no-capture` idéntico a la tabla del research doc, columna "antes" consistente aritméticamente (16/19 = 0.842).
- **Veredicto:** ✅ APPROVE (0 critical, 0 changes required). Recomendaciones opcionales aplicadas: anclas de línea refrescadas en el research doc y `assert_eq!(retention, 1.0)`. Tamaño de `l0_recorder.rs` (1126 L) anotado como deuda.
- **FIND-745:** semántica preservada (marcador forma/namespace/punto de escritura intactos; el conjunto indexable se achica por diseño).

## Notas

- Dos puertas de ruido solapadas, por diseño: `is_trivial_noise` (L0→L1, longitud/entropía/fillers) y `should_extract_l1`/`is_framework_noise` (`l1_extractor.rs:161,192`, ruido estructural del framework). La primera decide mensajes; la segunda decide contenido inyectado por el framework. El research doc documenta el solape para que no se fusionen a ciegas.
- `is_trivial_noise` tiene ~41 líneas y 25 fillers hardcodeados (V.4 🟡): simplificarlo no entra en el appetite; queda como deuda documentada.
- El server Campaign no resuelve el bloque `NOT-04` (`campaign_get_task_detail` → "Task NOT-04 block not found"), aunque `campaign_validate_scope` sí valida la zona; el estado se sigue por este task file y el plan.
- **Incógnitas resueltas (benchmark, ver [not-04-pruning.md](../research/not-04-pruning.md)):** (a) *métrica de calidad* = precisión (ruido podado) + retención (útiles conservados) sobre corpus etiquetado a intención; (b) *umbrales* = `15`/`2.5` justificados: 2.5 es el máximo con retención 1.0 (3.0 poda "run tests"), y `min_chars` no discrimina en el corpus (10/15/20 idénticos) → 15 se conserva por intención documentada e invariancia ASCII (`chars().count() == len()` para ASCII).
- **L0→L1 vs dos puertas:** el benchmark mide el gate de `read_indexable_messages` (mensajes); `should_extract_l1`/`is_framework_noise` queda fuera de alcance a propósito (contenido estructural del framework, otra capa).
