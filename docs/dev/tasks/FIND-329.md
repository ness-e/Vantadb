---
title: "FIND-329: ASan sin doctests que no linkean"
kind: task
status: in-progress
description: "El job sanitizer-asan ya corre --lib --tests --bins (doctests excluidos): se verifica el contrato y se documenta el invariante in situ."
---

# FIND-329

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-12-backlog-codigo-rapido.md` (Task 4, wave 0)
- **Fuente:** fila `FIND-329` del [Backlog](../Backlog.md) (origen: cierre CI 2026-10-10, PR #242)
- **Esfuerzo:** 🟢 30min · **Prioridad:** 🔴 P1 · **Tipo:** CI
- **Medición:** `rg -n 'sanitizer-asan' -A 30 .github/workflows/ci-rust.yml` → step cargo en `:1949-1951` (medido 2026-12-12, previo al comentario; `:1950-1952` tras él) · caída de doctests medida en la fila (2026-10-10)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE, 2026-12-12)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, progreso, ci-cd-and-automation (pin), git-workflow-and-versioning (pin), doubt-driven-development, incremental-implementation, test-driven-development, context-engineering (SDP v3, phase=BUILD) + documentation-skill (Regla 3) + `.opencode/references/clean-code-clean-architecture.md` (Apéndice V) + `.opencode/rules/release-ci.md` (completos).

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.github/workflows/ci-rust.yml` job `sanitizer-asan` `:1855–:1977` (completo, hasta el job siguiente); `.opencode/rules/release-ci.md`; `.opencode/references/clean-code-clean-architecture.md` (Apéndice V normativo).
- **Referencias hacia dentro (imports/includes):** ninguna — YAML de workflow, nadie lo importa.
- **Referencias entrantes:** `rg -n 'sanitizer-asan'` → solo el propio archivo y documentos que lo citan; sin consumidores de código.
- **Veredicto impacto:** mínimo. El cambio es 1 comentario en el step; cero cambio de comportamiento del job.

## Discovery — incógnita del plan resuelta

**¿Dónde corren los doctests hoy?** En ningún step. La historia explica el hallazgo:

- **Al medir (2026-10-10):** el step corría `cargo +nightly test` **sin selección de targets** (`git show 3584023c0:.github/workflows/ci-rust.yml` → `:729-733`). Sin filtro de targets, cargo ejecuta también doc-tests → los 11 fallaban en segundos bajo ASan (el harness de doctest no linkea el runtime: `__asan_memcpy`).
- **Hoy:** el step `:1949-1952` corre `cargo +nightly test --lib --tests --bins --target x86_64-unknown-linux-gnu --package vantadb --locked --features ...`. Verificado empíricamente con una crate sonda (doctest que falla a propósito):
  - `cargo test --lib --tests --bins` → **sin sección `Doc-tests`** (probado en stable 1.95 y nightly).
  - `cargo test --doc` → `Doc-tests doctest_probe` · `running 1 test` → FAILED (como se esperaba).
- **No hay otro bloque de test en el job:** 3 steps `run:` (`:1907` apt-get, `:1918` resolver del symbolizer, `:1950` cargo test). `rg -n -- '--doc' .github/workflows/ci-rust.yml` → **0 matches**.
- **Conclusión:** el fix declarado por la fila (agregar `--tests` / excluir doctests) **ya estaba aplicado** en el archivo; lo que faltaba era el registro in situ para que nadie lo revierta.

## Contrato

Ningún step del job `sanitizer-asan` ejecuta doctests (sin `--doc`; `--lib --tests --bins` vigente).

## Spec

| # | Decisión | Resolución |
|---|----------|------------|
| 1 | ¿Tocar el comando (quitar/agregar flags) o solo documentar? | Documentar. El comando ya cumple el contrato y `--tests` mantiene la cobertura ASan real (unit de lib + integration + bins). Cambiarlo sin motivo debilita cobertura. Por evidencia: sonda + actionlint. |
| 2 | ¿Cómo dejar el invariante a prueba de regresión? | 1 comentario en el step, sin `--doc` literal (para que el grep mecánico del job siga dando 0 matches). |

## Invariantes de dominio

- **A preservar:** `--lib --tests --bins` intacto (unit tests de lib, integration tests y bins siguen bajo ASan); no tocar otros jobs/workflows.
- **Comandos de verificación:** `actionlint .github/workflows/ci-rust.yml` → exit 0 · `rg -n -- '--doc' .github/workflows/ci-rust.yml` → 0 matches.
- **Deuda pendiente:** review P2-01 (`vanta-review`).

## Deuda técnica (Regla 6)

Sin deuda nueva. Se documenta un invariante existente; no se agrega código ni exención.

## Steps

1. ✅ DISCOVERY: job `:1855–:1977` leído completo; los 3 bloques `run:` auditados; ninguno ejecuta doctests.
2. ✅ Historial: la causa (sin target flags) verificada en `3584023c0` (2026-10-07).
3. ✅ Experimento decisivo: crate sonda → `--lib --tests --bins` no corre doctests (stable y nightly).
4. ✅ Fix mínimo: 1 comentario en el step documentando el invariante (`ci-rust.yml:1948`).
5. ✅ Verify: actionlint exit 0 · `--doc` 0 matches · único `cargo` del job = el test step.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (rg + actionlint + sonda) · task file sync ✅ |
| **Commit** | conventional commit `docs(ci): …` · lo hace el orquestador en serie |
| **Release** | N/A — sin publish, cambio workflow-only |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only) — 2026-12-12.
- **Premisa (H-07):** confirmada — `ci-rust.yml:1951-1952` corre `--lib --tests --bins`; `rg -n -- '--doc' .github/workflows/ci-rust.yml` → 0 matches (también en `d588b8e32^`: el fix declarado por la fila ya existía). El fallo histórico de `3584023c0:727-733` (2026-10-07) era el comando sin selección de targets.
- **Enfoque:** correcto — documentar en `:1948` sin tocar un comando ya correcto; sin otro step ASan con doctests (TSan usa nextest, que no corre doctests). El job Doc-tests vive en `docs-gates.yml:900-931`.
- **Cómo se probó:** `rg --doc` (0), lectura completa del job `:1855-1979`, padre vs hijo (comando idéntico), job cubridor localizado.
- **Veredicto:** ✅ APPROVE — "verificado sin cambio conductual" es honesto. Nits corregidos al cerrar: referencia al archivo del job Doc-tests, fecha de `3584023c0` (2026-10-07), prefijo real `docs(ci)`.

## Notas

- No se corrió `dev-tools/verify.ps1` completo: diff YAML-only (comentario), sin código Rust; el gate de workflows del repo es `actionlint` (Regla 7, pre-push), ejecutado con exit 0. `yamllint` no está instalado en la máquina.
- La fila decía "Fix: 1 línea" y esa línea (los flags de targets) ya estaba en el archivo desde antes del plan; el comentario agregado es la única pieza restante del registro.
