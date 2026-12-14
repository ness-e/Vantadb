---
title: "FIND-629: mcp remove y mcp list, simétricos a mcp init"
kind: task
status: completed
description: "McpCommand solo exponía Init: desinstalar o mover el binario dejaba IDEs apuntando a un ejecutable inexistente, sin limpieza ni inventario. Ahora existen mcp remove (--client/--config-path/--dry-run/--json) y mcp list (audita los 4 clientes o uno), espejando la resolución de paths y el JSON de init."
---

# FIND-629

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-workspace.md` (Task 8, wave 1)
- **Fuente:** fila `FIND-629` del Backlog
- **Esfuerzo:** 🟡 4h · **Prioridad:** 🟡 P2 · **Tipo:** CLI
- **Medición:** `enum McpCommand` (`src/cli.rs:426` pre-fix) con una sola variante `Init`; dispatch único en `src/bin/vanta-cli.rs:424` (2026-12-13)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE ronda 3, 2026-12-13/14)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md (sesión). Ejecución inline; review fresco al cierre si la cuota lo permite.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** `McpCommand` solo se construía vía clap y se despachaba en `vanta-cli.rs`; `inject_mcp_config`/`resolve_default_config_path` intactos (los handlers nuevos espejan su resolución).
- **El defecto:** sin `remove`, la única limpieza era editar a mano el JSON de cada IDE; sin `list`, no había inventario de qué quedó inyectado dónde.
- **Veredicto impacto:** aditivo (dos subcomandos nuevos, cero cambios en `init`). `remove` es idempotente y no toca el fichero si no hay entrada que quitar (no crea ni reformatea configs ajenos).

## Contrato

1. `mcp remove --client X [--config-path P] [--dry-run] [--json]`: quita solo la entrada `vantadb` del contenedor del cliente (`mcpServers`, o `mcp` en opencode), preservando el resto del documento; sin fichero o sin entrada reporta `removed: false` y no escribe nada.
2. `mcp list [--client X] [--config-path P] [--json]`: reporta por cliente `present` + entry inyectada; sin `--client` audita los 4 soportados; `--config-path` exige `--client`.
3. Ambos parsean con el CLI real y operan sobre la config que `init` escribió (round-trip probado).

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿`remove` borra el contenedor si queda vacío? | No: solo se retira la entrada `vantadb`. Borrar el contenedor cambiaría la forma del documento ajeno más de lo necesario; `init` lo recrea si hace falta. Por evidencia (cirugía mínima). |
| 2 | ¿`list` sin `--client` falla si un path no resuelve (sin HOME)? | No: reporta ese cliente con `error` en su fila y sigue con el resto — es una auditoría, no una operación. Un `--client` desconocido sí es error duro. Por evidencia. |

## Invariantes de dominio

- **A preservar:** `mcp init` byte a byte igual (los helpers nuevos no lo tocan; las funciones puras nuevas comparten estilo de parseo/error con `inject_mcp_config`); clientes no soportados se rechazan igual que en init.
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6)

Sin deuda nueva; el ciclo init/remove/list queda cerrado con la misma resolución de paths.

## Steps

1. ✅ Variantes `Remove`/`List` en `McpCommand` + dispatch en `vanta-cli.rs`.
2. ✅ `remove_mcp_config`/`inspect_mcp_config` (puros) + `cmd_mcp_remove`/`cmd_mcp_list` en `mcp_init.rs`.
3. ✅ Tests: puras (solo-quita-vantadb, opencode≠mcpServers, ausente→false/None), round-trip init→remove idempotente, guards de `list`, parseo clap de ambos — 34/34 (`mcp_init` + `cli::tests`) · clippy 0 · smoke del binario real: init→list injected→remove→list present:false.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (tests + smoke E2E) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only) — 2026-12-13.
- **Premisa (H-07):** confirmada (enum de una sola variante en el padre; `init` byte-intacto tras el cambio).
- **Enfoque:** correcto en el binario real (round-trip, idempotencia, guards — probado con el ejecutable, no solo tests), pero (R1) el golden de public-API no se regeneró (gate de PR a `main` en rojo por este commit) y (R2) `mcp list` abortaba entera la auditoría ante una config corrupta, justo lo que una auditoría debe reportar en sitio.
- **Veredicto:** ronda 1 🔴 REQUEST CHANGES (R1 golden + R2 fila-error en `list`; Optional 1 acatado: `remove` exige `--client` explícito). Fixes aplicados el 2026-12-13 (`f753397e5`). Ronda 2 🔴 por un ítem: el render en texto ocultaba la fila de error. Fix `88fbecbf2`: render extraído a `list_row` pura con la rama de `error` primero + test de los 3 casos. Ronda 3 ✅ APPROVE (sesión `ses_d8da7d9c4ffeQ06rYYxzyvCMZv`): repro en el binario real sobre 4 escenarios (corrupta → `error (path): …`, inyectada/ausente/unavailable idénticas a antes), 23/23 + fmt 0, golden public-API PASS sin UPDATE.
- **Pendiente fuera de alcance (para `vanta-docs`):** `README.md` / `docs/api/MCP.md` no mencionan `mcp remove`/`mcp list`; `README.md:139` describe opencode como project-scoped contra FIND-944.

## Notas

- El smoke destapó que el flag es `--config-path` (no `--config`): el mensaje del guard `--config-path requires --client` quedó alineado con el flag real tras la primera corrida.
