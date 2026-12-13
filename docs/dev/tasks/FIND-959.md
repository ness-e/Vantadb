---
title: "FIND-959: sync-workspace-version cubre los Cargo.lock standalone"
kind: task
status: active
description: "Los crates standalone (providers/*, vantadb/native) tienen lock propio: el sync actualizaba su Cargo.toml pero no el lock, y CI con --locked lo descubría tarde. Ahora --check/--write cubren los 4 locks (25 targets) con parse/transform del propio paquete."
---

# FIND-959

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md` (Task 6, wave 0)
- **Fuente:** fila `FIND-959` del Backlog
- **Esfuerzo:** 🟡 1h · **Prioridad:** 🟠 Alta · **Tipo:** Release tooling
- **Medición:** `rg -n 'Cargo\.lock' scripts/docs/sync-workspace-version.mjs` → exit 1 (ausente) · post-fix: `--check` → `OK: All 25 manifests synchronized` (2026-12-13)
- **Estado:** ⏳ IN PROGRESS (implementación + verify hechos; review P2-01 pendiente)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md. Ejecución inline (fallback de proveedor); review fresco al cierre.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** el paso de sync de `release.yml` corre este script en `--write`; CI (`--locked`) es quien explotaba con el lock viejo.
- **Locks en el repo:** raíz (workspace), `fuzz/` (propio 0.0.0), `providers/*` ×3, `vantadb/native`, `vantadb/wasm/threads-kernel/` (propio 0.1.0).
- **Veredicto impacto:** mínimo; 4 specs nuevas del mismo idioma (parse/transform fail-closed ya existente en el loop).

## Contrato

`sync-workspace-version.mjs --check` falla nombrando el lock cuando la versión propia de un `Cargo.lock` standalone difiere del workspace, y `--write` la resincroniza (verificado: drift sembrado → DRIFT nombrado exit 1; restaurado → verde).

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Qué locks entran? | Los 4 cuyo crate propio sigue la versión workspace: `providers/{openai,ollama,litellm}` + `vantadb/native`. Fuera: raíz (cargo lo mantiene), `fuzz/` (0.0.0 por diseño), threads-kernel (0.1.0 propio). Por evidencia (versiones en cada Cargo.toml). |
| 2 | ¿Transform textual o regenerar con cargo? | Textual acotado al bloque del crate propio: los crates propios son de ruta (sin checksum en el lock) y el resto del grafo no cambia con un bump de versión propia. Por evidencia (formato del lock). |

## Invariantes de dominio

- **A preservar:** los 21 targets previos intactos; el loop fail-closed existente juzga también los locks (re-parse tras transformar).
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6)

Sin deuda nueva; se cierra el hueco medido en el PR #295 (7 rojos por esta causa).

## Steps

1. ✅ `parseLockOwnVersion`/`transformLockVersion` + 4 specs de lock en `buildTargetSpecs`.
2. ✅ Self-test: parse/transform del bloque propio sin tocar paquetes ajenos + cobertura de specs (2 checks nuevos, 20/20).
3. ✅ `--check` verde (25 targets) · negativo: drift sembrado en `vantadb-ollama` → `DRIFT providers/ollama/Cargo.lock: found '0.9.0', expected '0.10.0'` exit 1; restaurado → verde.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (check nombra el lock + self-test) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** pendiente — `vanta-review` (contexto fresco) al cierre; no pre-rellenar veredicto.
- **Veredicto:** ⏳ pendiente.

## Notas

- El gate ya corre en el pre-push desde FIND-958 (readiness `version-sync`), así que el hueco se caza local antes de CI.
