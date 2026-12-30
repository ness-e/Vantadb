---
title: "FIND-944: mcp init resuelve la ruta real de OpenCode (XDG/~/.config)"
kind: task
status: completed
description: "mcp init --client opencode resolvía .opencode/opencode.json relativo al CWD, pero OpenCode lee ~/.config/opencode/opencode.json (o XDG_CONFIG_HOME). Ahora resuelve la ruta real del cliente con require_home como los demás clientes; la de proyecto queda como --config explícito."
---

# FIND-944

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md` (Task 8, wave 1)
- **Fuente:** fila `FIND-944` del Backlog
- **Esfuerzo:** 🟡 1-2h · **Prioridad:** 🟠 Alta · **Tipo:** CLI bugfix
- **Medición:** `rg -n 'opencode\.json' src/cli_handlers/mcp_init.rs` → `:215 PathBuf::from(".opencode").join("opencode.json")` pre-fix (2026-12-13)
- **Estado:** ✅ COMPLETED (review degradado con waiver del owner, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md. Ejecución inline; review fresco pendiente por cuota del proveedor.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** handler `mcp init` (`cmd_mcp_init`) vía `resolve_default_config_path` cuando no hay `--config`.
- **El defecto:** la rama `opencode` era la única sin `require_home`: devolvía ruta CWD-relativa siempre (clase FIND-751, que arregló a los demás clientes).
- **Veredicto impacto:** bajo; una rama de resolución + tests. La config de proyecto sigue disponible vía `--config` explícito.

## Contrato

`resolve_default_config_path_from("opencode", home, xdg)` devuelve `$XDG_CONFIG_HOME/opencode/opencode.json` si XDG está seteado, si no `~/.config/opencode/opencode.json`, y error accionable si no hay ninguno de los dos.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Ruta real por SO o `--project` explícito? | Ruta real (espejo de los demás clientes): XDG_CONFIG_HOME si está, si no `~/.config`. El fichero de proyecto queda como elección vía `--config`, documentado en el doc-comment y en el error. Por evidencia (fila: «o exponer --project/--out explícito y documentar que el fichero de proyecto es una elección»). |
| 2 | ¿Cómo testear sin env real? | Parámetro `xdg_config_home` inyectado en el helper puro (mismo idioma que `home`): los tests no tocan env del proceso. Por evidencia. |

## Invariantes de dominio

- **A preservar:** los otros tres clientes intactos; `--config` explícito sigue mandando; HOME vacío o XDG vacío nunca resuelven ruta relativa (FIND-751).
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6)

Sin deuda nueva; se paga la cuarta rama del mismo defecto de ruta relativa.

## Steps

1. ✅ Rama `opencode` reescrita: XDG → `~/.config`, con `require_home` si no hay XDG.
2. ✅ Tests: reescrito `test_opencode_config_resolves_the_real_user_config_dir` (home, XDG sin home, ambos ausentes/vacíos → error) + opencode en el loop de HOME vacío y en `test_home_value_resolves_under_home`.
3. ✅ `cargo nextest run -p vantadb --lib -E 'test(cli_handlers::mcp_init)'` → 17 passed · rustfmt limpio.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (17 tests del módulo) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` no pudo correr («Free usage limit reached» del proveedor). Auto-revisión inline del ejecutor (degradada): la rama nueva espeja `require_home` de los demás clientes; XDG vacío cae a HOME y ambos vacíos erroran sin escribir (cubierto por tests nuevos); `--config` explícito intacto (test existente en verde). 
- **Veredicto:** ⚠️ DEGRADADO aprobado por auto-revisión con waiver único del owner (question 2026-12-13).

## Notas

- El test preexistente `test_opencode_config_is_project_scoped_regardless_of_home` fijaba el comportamiento roto; fue reescrito, no borrado en silencio.
