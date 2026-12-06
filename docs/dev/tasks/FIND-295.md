---
title: El hook de offload es API de host por decisión, con contrato ejecutable
kind: task
description: "AfterToolCallHook no tenía caller productivo: ni el pipeline (tareas single-pass) ni MCP/bindings ven tool-calls. Se declara API de host con la secuencia exacta que debe correr, y se pinea end-to-end en vanta-memory/tests/offload_wiring.rs para que la declaración sea ejecutable."
id: FIND-295
status: completed
plan: docs/dev/plans/2026-12-04-correcciones-lote.md
---

# FIND-295 — `AfterToolCallHook` sin callers: se declara API de host, no se cablea a ciegas

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `rg -n "AfterToolCallHook" --glob '!target' --glob '!*.md' .` → **13 hits**: 2 de código productivo (`:57`, `:62`), 1 doc-comment productivo (`offload/mod.rs:7`), 6 en `mod tests`, 4 en el test nuevo; **0 call sites productivos**. Añadido por el review: el único escritor es `OffloadStorage::append_entry` (`after_tool_call.rs:107`) y su único lector es el reclaimer (`reclaimer.rs:93`)
- **Contrato:** `cargo nextest run --profile audit -p vanta-memory -E 'binary(offload_wiring)' --build-jobs 4` → **2/2** ✅
- **Origen:** Backlog `FIND-295` (MEMG-06, Task 51 · DISCOVERY 2026-10-05)
- **SDP:** base-only (Rust core/memory) + `systematic-debugging`, `test-driven-development`

## Premisa verificada contra HEAD

| Afirmación | Medición | Veredicto |
|---|---|---|
| «sin callers productivos» | `rg AfterToolCallHook` → 13 hits, 0 call sites productivos (2 de código + 1 doc-comment en el módulo, 6 tests del módulo, 4 del test nuevo) | **confirmada** |
| «los records `offload/<session>` nunca se crean en producción» | El único escritor es `OffloadStorage::append_entry`, llamado desde `handle` (y `handle` solo desde tests) | **confirmada** |
| «el reclaimer GC no tiene entradas que reclamar» | `OffloadReclaimer` sólo se instancia en `reclaimer.rs` (definición + tests) y en el test nuevo (`tests/offload_wiring.rs`) | **confirmada** |

El mecanismo (storage + cursor + reclaimer) está completo y probado por unidad;
lo que falta es un **host** con identidad de sesión y política de tamaño.

## Spec

| Decisión | Valor | Justificación |
|---|---|---|
| ¿Cablear el hook al pipeline worker? | **No** | Las tareas L0→L3/Dream son single-pass: no ven tool-calls del proveedor, no hay dónde llamarlo sin inventar datos |
| ¿Cablear en el MCP/vantadb-mcp? | **No (este lote)** | Exige política de host (umbral, sesión, qué se devuelve al modelo) = decisión de producto, no un fix |
| Cierre elegido | **declarar API de host + contrato ejecutable** | Es la acción que la propia fila sanciona («o declarar el módulo como API de host no cableada»). MEMG-06 cubrió la pérdida de contenido en `stub_message`/spill y dejó el hook como estaba; wirearlo antes de que exista un lector sería el wireado especulativo ya rechazado (MEMG-21 pre-mortem #2) |
| Contrato | `vanta-memory/tests/offload_wiring.rs` | La secuencia host (`handle` → entry + cursor → `reclaim_as_of`) ejecutable; lo que hoy era una frase en un doc pasa a correr en CI |

## Impacto mapeado (Regla 0)

- **Leídos completos:** `offload/hooks/after_tool_call.rs`, `offload/reclaimer.rs`,
  `offload/storage.rs`, `offload/state_manager.rs`, `offload/types.rs`, `offload/mod.rs`,
  `docs/api/VANTA_MEMORY.md:205-225`.
- **Referencias entrantes:** 0 fuera del módulo (medido). `docs/api/VANTA_MEMORY.md:217`
  ya listaba la fila en la tabla de primitivas sin consumidor.
- **Blast radius:** docs del módulo + `docs/api/VANTA_MEMORY.md` + test nuevo.
  Cero cambios de comportamiento y cero API nueva.

## Steps

- [x] DISCOVERY: premisa + blast radius (0 callers, 0 escritores productivos)
- [x] Contrato ejecutable: `tests/offload_wiring.rs` (2 tests) — pasa en HEAD: es la declaración hecha ejecutable, no un fix
- [x] Doc del módulo (`offload/mod.rs`) + fila de `docs/api/VANTA_MEMORY.md` → «Host API by decision (2026-12-06)»
- [x] VERIFY: suite `-p vanta-memory` 787/787 (2 skipped) · clippy 0 · fmt OK
- [x] Review P2-01 (`vanta-review`, contexto fresco)
- [x] Cierre: task file (sin commit: H-03)

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (contexto fresco, P2-01).
- **Enfoque:** ¿es cierre legítimo declarar en vez de cablear? ¿el contrato
  ejecutable discrimina algo? ¿la premisa sigue viva?
- **Cómo se probó:** `binary(offload_wiring)` → **2/2** (0.025 s); `rg` de call
  sites → 0 productivos; lectura de `after_tool_call.rs:107` (único escritor) y
  `reclaimer.rs:93` (único lector).
- **Veredicto:** ✅ **APPROVE** del enfoque. La fila sanciona literalmente
  «o declarar el módulo como API de host no cableada»; cablearlo a
  `vantadb-mcp` produciría records que nadie lee (no hay recall-by-id) — el
  wireado especulativo con fuga que el repo ya rechazó (`VANTA_MEMORY.md:828`).
- **Ronda 1 — 🔴 changes-required (5 must, sin tocar la decisión):**
  1. §Review era un puntero → poblada con este dictamen;
  2. cita «pre-mortem MEMG-06» sin respaldo en la fuente → sustituida por la
     decisión real de MEMG-06 (cubrir la pérdida en `stub_message`/spill) y por
     MEMG-21 pre-mortem #2 para el «no wirear sin host»;
  3. `Medición:` no reproducía (13 hits, no 8) → registrada la salida real;
  4. el pin indexaba `entries[1]`, orden que `storage.rs:61-62` no garantiza →
     búsqueda por `tool_call_id`; se añadió una pasada con retención bajo el
     floor (1 día) que discrimina el gate de retención;
  5. la declaración omitía el techo para su destinatario: el record **no guarda
     el payload** (summary placeholder 200 chars + `result_ref` = coordenadas) →
     declarado en el módulo y en `docs/api/VANTA_MEMORY.md`.
- **Ronda 2 — 🔴 changes-required:** la fila Spec conservaba la cita retirada
  (MEMG-06 pre-mortem), el paso «bajo el floor» no discriminaba (la única entrada
  restante era el cursor target, así que el assert pasaba incluso sin el gate) y
  esta línea ya decía «approve» antes de emitirse → cita corregida, el pase de
  floor movido **antes** del pase que reclama (cuando `call-1` sigue en el
  store), y veredicto real registrado.
- **Ronda 3 — ✅ approve.**
- **No verificado por el revisor:** suite 787/787, clippy y fmt (auto-reporte);
  existencia de un host fuera del repo (la premisa es a nivel repo).
- **Notas no bloqueantes aplicadas:** el header ahora nombra el motivo del
  segundo test (los tipos son alcanzables desde fuera del crate) y el upgrade
  path de scores en `VANTA_MEMORY.md:1008` menciona que falta el host.
- **Backlog:** la fila `FIND-295` sigue `🆕 Pendiente`; se remueve al cerrar la
  wave (`docs/dev/Backlog.md` fuera de esta zona).

## Deuda / fuera de alcance

- Cablear el hook en un host (MCP/desktop/Ego) exige política de sesión y umbral:
  decisión del owner cuando exista ese host. No es deuda técnica, es un consumidor ausente.
- **Recall-by-id no existe.** El record guarda un placeholder (`summary`, 200 chars)
  y `result_ref` con sus propias coordenadas; el payload completo no se persiste.
  Un host que quiera recuperar el resultado debe guardarlo él. Si se quiere
  reversibilidad, la vía es el spill (`context_engine/spill.rs`), que sí persiste
  el original — no este hook.
