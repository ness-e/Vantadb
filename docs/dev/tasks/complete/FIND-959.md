---
title: "FIND-959: sync-workspace-version cubre los Cargo.lock standalone"
kind: task
status: completed
description: "Los crates standalone (providers/*, vantadb/native) tienen lock propio: el sync actualizaba su Cargo.toml pero no el lock, y CI con --locked lo descubría tarde. Ahora --check/--write cubren los 4 locks (25 targets) con parse/transform del propio paquete."
---

# FIND-959

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md` (Task 6, wave 0)
- **Fuente:** fila `FIND-959` del Backlog
- **Esfuerzo:** 🟡 1h · **Prioridad:** 🟠 Alta · **Tipo:** Release tooling
- **Medición:** `rg -n 'Cargo\.lock' scripts/docs/sync-workspace-version.mjs` → exit 1 (ausente) · post-fix: `--check` → `OK: All 25 manifests synchronized` (2026-12-13)
- **Estado:** ✅ COMPLETED (review degradado con waiver del owner, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md. Ejecución inline (fallback de proveedor); review fresco al cierre.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** el paso de sync de `release.yml` corre este script en `--write`; CI (`--locked`) es quien explotaba con el lock viejo.
- **Locks en el repo:** raíz (workspace), `fuzz/` (propio 0.0.0), `providers/*` ×3, `vantadb/native`, `vantadb/wasm/threads-kernel/` (propio 0.1.0).
- **Veredicto impacto:** mínimo; 4 specs nuevas del mismo idioma (parse/transform fail-closed ya existente en el loop).

## Contrato

`sync-workspace-version.mjs --check` falla nombrando el lock cuando CUALQUIER entrada interna (propia o path-dep al workspace) difiere del workspace, y `--write` resincroniza todas; tras un `--write`, `cargo check --locked` pasa en cada crate standalone. Los locks entran además en el `git add` de `release.yml`.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Qué locks entran? | Todo lock standalone con entradas internas que bumpean con el workspace: `providers/*`, `vantadb/native` y `fuzz/` (su propio 0.0.0 no es interno, pero su entrada `vantadb` sí stalea). Fuera: raíz (cargo lo mantiene) y threads-kernel (sin entrada interna). Conjunto interno derivado de los members del root Cargo.toml en runtime. Por evidencia. |
| 2 | ¿Transform textual o regenerar con cargo? | Textual acotado al bloque del crate propio: los crates propios son de ruta (sin checksum en el lock) y el resto del grafo no cambia con un bump de versión propia. Por evidencia (formato del lock). |

## Invariantes de dominio

- **A preservar:** los 21 targets previos intactos; el loop fail-closed existente juzga también los locks (re-parse tras transformar).
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6)

Sin deuda nueva; se cierra el hueco medido en el PR #295 (7 rojos por esta causa).

## Steps

1. ✅ `parseLockOwnVersion`/`transformLockVersion` + 4 specs de lock en `buildTargetSpecs`.
2. ✅ Self-test: parse/transform del bloque propio sin tocar paquetes ajenos + cobertura de specs (2 checks nuevos, 20/20).
3. ✅ `--check` verde (26 targets) · negativo: drift sembrado → `DRIFT <lock>: ...@<versión vieja>` exit 1; restaurado → verde.
4. ✅ Post-review (ronda 1): el transform ahora reescribe TODAS las entradas internas sin `source` (propia + path-deps `vantadb`/`vanta-memory`/`vantadb-ffi-core`…), `fuzz/` entra al mecanismo, y los 5 locks se agregan al `git add` explícito de `release.yml` (sin eso el fix no viajaba en el commit de release).

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (check nombra el lock + self-test) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only, sesión `ses_d91049510ffecP2kpH8tG6j1ze`) — 2026-12-13.
- **Premisa (H-07):** confirmada (0 menciones pre-fix; negativo propio del revisor con otro lock).
- **Enfoque:** el loop fail-closed existente juzga bien los locks, pero el alcance del transform era insuficiente: (1) `release.yml` no stagea los locks (fix inerte en release), (2) solo cubría la entrada propia y `--locked` exige también las path-deps internas — evidencia mecánica del revisor (réplica offline: exit 101 sin bumpear la path-dep, 0 con ella).
- **Cómo se probó:** self-test + `--check` 26 targets exit 0 + negativo sembrado por ejecutor y revisor.
- **Veredicto:** ronda 1 🔴 CHANGES-REQUIRED (Critical: inert en release + transform incompleto; Required: contrato sub-especificado y falso verde del `--check`). Fixes aplicados el 2026-12-13 (entradas internas completas, fuzz incluido, locks al `git add` de release); confirmación no ejecutada: cuota del proveedor agotada (sesión `ses_d90f7fdd8ffeE4xzNkwyqZr3YE`); cierre degradado con waiver único del owner (question 2026-12-13) + auto-revisión inline (26 targets verdes, drift sembrado nombrado exit 1, locks en el `git add` de release).

## Notas

- El gate ya corre en el pre-push desde FIND-958 (readiness `version-sync`), así que el hueco se caza local antes de CI.
