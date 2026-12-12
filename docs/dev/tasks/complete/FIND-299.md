---
title: "FIND-299: MGR-22 restante v1 (re-medición y cierre)"
kind: task
status: completed
description:
  "Re-medido contra HEAD: los 4 slices del roadmap §3.7 están entregados (tree-sitter multi-idioma,
  code_watch+hooks, scene repo-map con stack/comandos/owners, PageRank+budget, code_files y
  FIND-300). Cierre sin código nuevo, con evidencia por slice."
---

# FIND-299

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-12-backlog-js-indexer.md` (wave 2)
- **Fuente:** fila `FIND-299` del Backlog + roadmap §3.7 de `docs/dev/research/mgr-22-repo-map.md`
- **Esfuerzo:** 🟡 1-2sem (rescopeado) · **Prioridad:** 🟡 · **Tipo:** Re-medición/cierre
- **Medición:** comandos de la tabla §Evidencia (gramáticas, tool, hook, PageRank, budget,
  code_files) contra HEAD; `FIND-300`/`FIND-120` ausentes del Backlog (cerradas, registro en
  `docs/dev/avance/`)
- **Estado:** ✅ COMPLETED (review degradado con waiver)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0

## Impacto mapeado (Regla 0)

- **Archivos leídos:** fila FIND-299 (completa), `docs/dev/research/mgr-22-repo-map.md` §3.7/§5,
  `vantadb-code/src/{chunker,repo_map}.rs`, `vantadb-mcp/src/{code,handlers/tools}.rs`,
  `skills/vantadb-mcp/assets/hooks/git/post-commit`, `docs/dev/avance/activo/core-engine.md`
  (registro FIND-300).
- **Referencias entrantes:** ninguna (fila de catálogo).
- **Veredicto impacto:** nulo en código. Es un cierre por evidencia.

## Contrato

Cada slice del roadmap §3.7 tiene evidencia medible en HEAD o una fila hermana cerrada que lo cubre;
no queda trabajo implementable bajo esta fila.

## Evidencia por slice (§3.7)

| Slice | Pedido                                         | Estado en HEAD         | Evidencia                                                                                                |
| ----- | ---------------------------------------------- | ---------------------- | -------------------------------------------------------------------------------------------------------- |
| v1    | tree-sitter Rust/Py/TS                         | ✅ (+JS/TSX y Go)      | `grammar()` en `chunker.rs:26-42` (5 entradas)                                                           |
| v1    | resumen NL                                     | ✅ repo-map documental | secciones structure/stack/commands/owners en `repo_map.rs:121-130`                                       |
| v1    | edges `imports`/`calls`                        | ✅                     | pasadas de imports y calls en `lib.rs` (FIND-1075/1076/1079)                                             |
| v2    | `code_watch` + git hooks + debounce            | ✅                     | tool registrada (`tools.rs`), hook `skills/.../git/post-commit`, watcher server con debounce (FIND-1073) |
| v3    | scene repo-map + PageRank + budget             | ✅                     | proyección a scene (FIND-1078/1085), `page_rank_files`, `budget_for` (21 refs)                           |
| v4    | `code_files`                                   | ✅                     | tool registrada y con modo diff (FIND-1072)                                                              |
| v4    | contenido no vacío en `code_search` (FIND-300) | ✅ cerrada             | registro en `docs/dev/avance/activo/core-engine.md:1615`                                                 |

## Spec

| #   | Decisión               | Opciones (+tradeoff)                                                     | Default | Resuelto                                                                                                                                                                                                 |
| --- | ---------------------- | ------------------------------------------------------------------------ | ------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Tratamiento de la fila | A: re-medir y cerrar con evidencia / B: ejecutar el texto tal cual       | A       | ✅ decidido por el owner (question 2026-12-12): "Re-medir y acotar"                                                                                                                                      |
| 2   | "resumen NL" de v1     | A: cubierto por el documento repo-map / B: generar resúmenes por símbolo | A       | ✅ decidido-por-evidencia: la aceptación de v1 es "multi-idioma con tests por gramática"; el repo-map es el resumen documental del repo y no existe pedido de resúmenes por símbolo en ninguna fila viva |

## Invariantes de dominio

- **A preservar:** ninguna superficie cambia (cierre sin código).
- **Comandos de verificación:** los de la tabla §Evidencia.
- **Deuda pendiente:** ninguna bajo esta fila. La medición recall@k/`FIND-120` pertenece a su propia
  fila (cerrada).

## Deuda técnica (Regla 6)

Sin deuda nueva.

## Definition of Done

| Nivel       | Gate                                                   |
| ----------- | ------------------------------------------------------ |
| **Task**    | Re-medición completa ✅ · task file sync ✅            |
| **Commit**  | conventional commit (docs; retira la fila del Backlog) |
| **Release** | N/A (sin código)                                       |

## Review (GATE P2-01)

- **Revisor:** **no ejecutado** como agente distinto (límite del proveedor). Auto-revisión
  degradada + waiver del owner.
- **Waiver:** `Eros (owner)`, ref: question 2026-12-12 «re-medir y acotar FIND-299».
- **Auto-revisión:** cada slice se contrastó con un comando sobre HEAD (no con memoria de campaña);
  las filas hermanas se verificaron en el árbol (ausentes = cerradas) y en avance.
- **Veredicto:** ⚠️ DEGRADADO (aprobado por auto-revisión).

## Notas

- La fila ya reconocía en su propio texto (re-medición 2026-12-07) que el multi-idioma y
  `references` existían; la campaña 2026-12-10 cerró el resto (watcher, scene, ranking, budgets,
  code_files, FIND-300).
