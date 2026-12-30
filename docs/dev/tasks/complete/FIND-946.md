---
title: "FIND-946: el Gate 1 de comandos CLI avisa contra el tag publicado"
kind: task
status: completed
description:
  "check-cli-commands valida contra el árbol y aprueba comandos que aún no existen en el release
  instalable. Nuevo modo --against-tag que re-evalúa contra el cli.rs del tag y avisa sin fallar; 4
  warnings reales contra v0.9.0."
---

# FIND-946

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md` (Task 3, wave 0)
- **Fuente:** fila `FIND-946` del Backlog
- **Esfuerzo:** 🟡 30-60 min · **Prioridad:** 🟡 Media · **Tipo:** Gate/docs
- **Medición:** `rg -n 'against-tag' scripts/docs/check-cli-commands.mjs` → exit 1 (ausente) ·
  post-fix: `--against-tag v0.9.0` → 4 WARN (`mcp init` en README/README_ES), exit 0 (2026-12-13)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown,
  progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de
  clean-code-clean-architecture.md. Ejecución inline (fallback de proveedor); review fresco al
  cierre.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** job `packaging-and-cli-docs` de `.github/workflows/docs-gates.yml` (sin
  cambios: el modo es opt-in por flag).
- **Reúso:** `buildModel`/`evaluate`/`resolveCommand` existentes se aplican tal cual al `cli.rs` del
  tag (`git show <tag>:src/cli.rs`); ninguna extracción nueva.
- **Veredicto impacto:** mínimo; una pasada extra opt-in que nunca cambia el exit code del gate.

## Contrato

`node scripts/docs/check-cli-commands.mjs --against-tag [tag]` avisa (exit sin cambios) por cada
comando que resuelve en HEAD pero no en el tag; tag ilegible → exit 2 (no es un pass).

## Spec

| #   | Decisión                                | Resolución                                                                                                                                   |
| --- | --------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | ¿El aviso falla el gate o solo reporta? | Solo reporta (contrato de la fila): exit code intacto; el gate sigue juzgando contra HEAD. Por evidencia (fila: «que **avise** (no falle)»). |
| 2   | ¿Tag por defecto?                       | `git describe --tags --abbrev=0` (último `v*` alcanzable); explícito con `--against-tag vX.Y.Z` o `--against-tag=vX.Y.Z`. Por evidencia.     |

## Invariantes de dominio

- **A preservar:** sin flag, comportamiento byte a byte idéntico (mismo exit, mismos mensajes);
  `--self-test` sigue sin tocar el repo.
- **Deuda pendiente:** cablear una corrida `--against-tag` no-bloqueante en CI o en el pre-flight de release (PUBLISH.md) para que el aviso se vea sin que un humano lo recuerde; el mecanismo ya existe y nunca cambia el exit code. Que los docs declaren versión mínima por comando queda como nota del contrato, no implementado.

## Deuda técnica (Regla 6)

Sin deuda nueva; el modo reusa el modelo existente en vez de duplicar extracción.

## Steps

1. ✅ `tagWarnings` + `cliSourceAtTag` + `resolveTag` exportados y testeables desde `--self-test`.
2. ✅ Parseo de `--against-tag [tag]` en `main()` (sin romper args de ficheros) + warnings tras el
   resumen, exit intacto; tag ilegible → exit 2.
3. ✅ Verificar: `--self-test` 20/20 (nuevo check del caso `mcp init` ausente en el tag) · gate
   normal exit 0 · `--against-tag v0.9.0` exit 0 con 4 WARN reales · `--against-tag v9.9.9` exit 2 ·
   prettier.

## Definition of Done

| Nivel       | Gate                                                                        |
| ----------- | --------------------------------------------------------------------------- |
| **Task**    | Contrato ✅ (warnings contra v0.9.0 + degradado exit 2) · task file sync ✅ |
| **Commit**  | conventional commit · fila retirada al cierre con review                    |
| **Release** | Gated: el modo es local/opt-in; ningún publish en este commit               |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only, sesión `ses_d91156fefffeFhMtI414hTWRcJ`) — 2026-12-13.
- **Premisa (H-07):** confirmada y más fuerte: en v0.9.0 no falta solo `init`, falta el subcomando `mcp` entero (`git show v0.9.0:src/cli.rs`).
- **Enfoque:** correcto — reuso de `buildModel`/`evaluate` sobre el cli.rs del tag; warnings sin tocar el exit code; tag ilegible → exit 2.
- **Cómo se probó:** 8 invocaciones re-ejecutadas por el revisor (self-test 20/20, gate exit 0, against-tag exit 0 con 4 WARN, bogus exit 2, args con fichero en ambos órdenes).
- **Veredicto:** ✅ APPROVE. Opcionales aplicados al cerrar: heurística fichero/tag por existencia real (`existsSync`) y stderr del `git show` capturado. Deuda declarada: corrida CI no-bloqueante del modo.

## Notas

- Los 4 warnings contra v0.9.0 son el caso exacto de la fila (`vanta-cli mcp init` documentado antes
  de existir en el release): el modo los muestra sin romper el gate de HEAD.
