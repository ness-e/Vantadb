---
title: "FIND-949: aritmética del catálogo MCP derivada de la fuente"
kind: task
status: completed
description:
  "Los totales derivados del catálogo MCP no cuadraban con profile_allowed_tools: reconteo desde la
  fuente (full 87, brain-exclusive 6, listables 93) y literales corregidos en MCP.md y tools.rs."
---

# FIND-949

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md` (Task 1, wave 0)
- **Fuente:** fila `FIND-949` del Backlog
- **Esfuerzo:** 🟡 30 min · **Prioridad:** 🟡 Baja · **Tipo:** Docs/código (conteos)
- **Medición:** `rg -n 'brain.*exclusive' docs/api/MCP.md` → 3 hits con `6 brain-exclusive` ·
  `rg -n 'Full profile' tools.rs` → comentario 86 vs test que asserta 87 (`:5602-5609`) (2026-12-13)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE en confirmación, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown,
  progreso, spec-driven-development, idea-refine, documentation-skill (SDP PLAN) +
  `.opencode/references/clean-code-clean-architecture.md` Apéndice V. Ejecución inline por fallback
  de proveedor (mismo patrón que el plan anterior); review fresco `vanta-review` al cierre.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** `docs/api/MCP.md` (conteos derivados),
  `vantadb-mcp/src/handlers/tools.rs:1449-1452` (comentario con literal).
- **La fuente:** `profile_allowed_tools` (Brain 16 nombres explícitos) + tests
  `test_profile_brain_invariants` (Brain 16, Memory 23, Dev 39, Agent 40, Full 87) +
  `absorbed_canonical` (12 claves).
- **Veredicto impacto:** solo texto (doc + comentario); `initialize` ya deriva el conteo en runtime,
  así que no hay cambio conductual.

## Contrato

Los derivados citados en `MCP.md` coinciden con el conteo sobre
`profile_allowed_tools`/`absorbed_canonical`: full 87, brain-exclusive 6 (nombrados, incl.
memory_forget), listables 93, definidos 102, alcanzables 104.

## Spec

| #   | Decisión                                         | Resolución                                                                                                                                                                                                                                                                                             |
| --- | ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1   | ¿Corregir literales o citar sin totales?         | Corregir literales con la derivación escrita al lado (87 = test; 6 = diferencia Brain∖Full por nombre, incl. `memory_forget`; 93 = 87+6; 102 = 93+9 absorbed `code_*`; 104 = 102+2 alias API-04). El literal de catálogo (`96`) se eliminó por no ser recontable sin correr el recurso. Por evidencia. |
| 2   | ¿El total de definidos incluye los alias legacy? | No: `search_memory`/`collection_list` se resuelven por alias antes del dispatch (no son brazos definidos); van en el alcance por dispatch (103), no en definidos (101). Por evidencia (`absorbed_canonical` + comentario API-04).                                                                      |

## Invariantes de dominio

- **A preservar:** ningún cambio en la superficie MCP real (solo conteos citados); el ancla
  `#extended-tool-families-45-defined-36-listed` se actualizó junto al heading.
- **Deuda pendiente:** ninguna. Las notas históricas fechadas con conteos viejos (2026-11-29…)
  quedan como historia, no como afirmación vigente.

## Deuda técnica (Regla 6)

Sin deuda nueva; se paga drift de literales contra la fuente derivada.

## Steps

1. ✅ Recontar: test invariante verde (Full 87); brain-exclusive = {memory_dream, memory_forget,
   vanta_scene, vanta_dream, vanta_graph, vanta_dispatch} (6, por diferencia de conjuntos leída en
   el código; `memory_forget` no está en `memory_tools`).
2. ✅ Corregir los literales en `MCP.md` + 3 en el comentario de `tools.rs` (script con asserts de
   unicidad por fragmento). Ronda 1 de review cazó un error de conteo propio (`memory_forget` no
   está en `full`: brain-exclusive = 6, no 5) y 5 puntos derivados más; corregidos el 2026-12-13
   (93/102/104, Core 57, tabla code 13/4).
3. ✅ Verificar: `cargo nextest run -p vantadb-mcp --lib -E 'test(test_profile_brain_invariants)'` →
   passed · `check-links` 0 · `check-docs` all clear.

## Definition of Done

| Nivel       | Gate                                                               |
| ----------- | ------------------------------------------------------------------ |
| **Task**    | Contrato ✅ (conteos derivados re-ejecutables) · task file sync ✅ |
| **Commit**  | conventional commit · fila retirada al cierre con review           |
| **Release** | Gated: ningún publish en este commit                               |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only, sesión
  `ses_d9119671effek0LaDRgEZO1vTw`) — 2026-12-13.
- **Premisa (H-07):** confirmada contra el padre (6 `brain`-exclusive afirmados vs. fuente;
  comentario 86 vs. test 87).
- **Enfoque:** reconteo correcto en lo nuclear (full 87 pinned, code 4/13, extended 45/36, absorbed
  9/12) pero brain-exclusive mal contado por el ejecutor (5 vs. 6 reales: `memory_forget` no está en
  `full`).
- **Cómo se probó:** reconteo independiente del revisor sobre los arrays + `absorbed_canonical`;
  invariante verde.
- **Veredicto:** ronda 1 🔴 REQUEST CHANGES (6 puntos de literales derivados) → ronda 2 🔴 (filas
  `code_*` insertadas en la tabla Legacy por error del ejecutor, heading Search & Query y terna);
  fixes aplicados (`0df4f922a`, `44625debc`) → confirmación ✅ APPROVE (sesión
  `ses_d910b9856ffeBG7Nldbxl6dZT8`): los 4 puntos verificados por comando. Nit de la confirmación
  cerrado al cerrar: las 3 filas absorbed restantes agregadas a la tabla Legacy (11 filas). El
  mensaje del primer commit repite la cifra errónea (`brain 5`); queda supersedido.

## Notas

- El conteo de la fila (2026-12-02: full 84, brain-exclusive 5, listables 89, absorbidos 9,
  total 98) ya no describe HEAD (full creció a 87 con `code_watch` y otros); el reconteo de esta
  tarea parte del código actual, no de la fila.
- Las menciones históricas fechadas en `MCP.md:1044+` conservan sus números de su fecha a propósito.
