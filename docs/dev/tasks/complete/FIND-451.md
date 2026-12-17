---
title: "FIND-451: los twins de integrations no declaran el nombre canónico de los providers"
kind: task
status: in-progress
description: "Renombrar SOLO la distribución de los twins openai/ollama (módulo intacto) y agregar un assert en integrations/test_pins.py que falle si una integración reusa el nombre PyPI de un provider."
---

# FIND-451: audit packaging — colisión de nombres PyPI integrations vs providers

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 19, wave 4)
- **Fuente:** fila `FIND-451` del Backlog · origen AUD-11 (auditoría profunda v0.9.0, `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md:120`) · re-auditoría `docs/dev/reviews/2026-12-11-auditoria-completa-9-agentes.md:312,925` (H-01)
- **Esfuerzo:** 🟠 2-3d declarado · real: ~30 min (3 líneas + 1 test)
- **Prioridad:** 🟡 Media
- **Tipo:** Python packaging (Mixto: código de test + metadata de build)
- **Archivos tocados:** `integrations/{openai,ollama}/pyproject.toml`, `integrations/test_pins.py`, `docs/api/SURFACE_MANIFEST.md` (regenerado: 2 celdas), `docs/dev/tasks/FIND-451.md`
- **Turns estimados:** 4
- **Medición:** `rg -n 'name = "vantadb-(openai|ollama)"' integrations/*/pyproject.toml providers/*/pyproject.toml` → **4 hits** (`integrations/{openai,ollama}/pyproject.toml:6` + `providers/{openai,ollama}/pyproject.toml:6`) — colisión confirmada. Al cerrar debe quedar **1 por nombre**, ambos en `providers/`.
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T00:00
- **Estado (task status):** ⏳ IN PROGRESS
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps (implementación completa; falta el gate de review P2-01)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `python -m pytest integrations/test_pins.py` (documentado en `integrations/README.md:27`); el build hatchling de cada twin (`[tool.hatch.build.targets.wheel] packages = ["vantadb_openai"]`) |
| Callees | `providers/{openai,ollama,litellm}/pyproject.toml` (los nombres canónicos que el nuevo test lee); `Cargo.toml` raíz (ya lo lee `test_pins.py` para la versión workspace) |
| Implicaciones | El **módulo** `vantadb_openai`/`vantadb_ollama` NO cambia → imports intactos. Cambia solo la identidad de la distribución. `SURFACE_MANIFEST.md:44-45` se regenera en este changeset (gate requerido, pagado); `integrations/README.md:27,48-49` queda como deuda nueva declarada (fuera de la zona exclusiva). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `integrations/openai/pyproject.toml`, `integrations/ollama/pyproject.toml`, `integrations/test_pins.py`, `providers/openai/pyproject.toml`, `providers/ollama/pyproject.toml`, `integrations/README.md`, `integrations/openai/README.md`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** el nuevo test lee `providers/*/pyproject.toml` ([project].name) y reusa `ADAPTERS`/`ROOT` de `test_pins.py`; `tomllib` + `packaging.Requirement` ya importados.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n 'vantadb-(openai|ollama)'` sobre el repo → `integrations/README.md:20,48-49` (deuda nueva chica: `:27` dice 19 tests, ahora son 20; `:48-49` lista los nombres viejos); `integrations/{openai,ollama}/README.md` (dicen que el nombre PyPI pertenece al provider — quedan MÁS correctas tras el rename); `scripts/docs/gen-surface-manifest.mjs:419` lee `[project].name` → `docs/api/SURFACE_MANIFEST.md:44-45` (regenerado en este changeset; `:161,165` son solo los strings de descripción); `dev-tools/package-stats.mjs:119` (comentario de mapeo al nombre publicado); `release-manifest.json:68-73` (lanes de los providers en PyPI — no cambian).
- **Veredicto impacto:** **bajo** sobre build/import (el módulo no se toca, los twins están retirados del release por FIND-273 y son source-only); **medio** documental: `SURFACE_MANIFEST.md` es generado y se regeneró acá (gate requerido), y `integrations/README.md` queda como deuda declarada fuera de la zona.

## Contrato

"`python -m pytest integrations/test_pins.py` pasa (20 tests) y `rg -n 'name = \"vantadb-(openai|ollama)\"' integrations providers` devuelve exactamente 1 hit por nombre, ambos en `providers/`."

## Spec (SDD)

> Phase 1b: no agrega símbolos públicos de producto (un test y metadata de build), pero se llena igual por disciplina.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Nombre nuevo de las distribuciones | A `vantadb-openai-adapter`/`vantadb-ollama-adapter` (claro, no colisiona, sugerido por la auditoría S4) / B `vantadb-openai-integration` (más largo) / C retirar los twins (borra código source-only aún útil de referencia) | A | ✅ decidido-por-evidencia: `docs/dev/reviews/audit-subagent-s4-providers-adapters-20261020-033416.md:346` y Notas del plan (`:571`) sugieren `vantadb-openai-adapter`; C excede la zona |
| 2 | Qué se renombra | A solo `[project].name` (distribución) / B además el módulo `vantadb_openai` → `vantadb_openai_adapter` | A | ✅ decidido-por-evidencia: el contrato de la fila dice "los twins no declaran el nombre canónico"; renombrar el módulo rompe imports (`providers/openai/pyproject.toml:41-44` comparte `module-name = vantadb_openai`) |
| 3 | Forma del assert | A genérico: nombres canónicos derivados de `providers/*/pyproject.toml` ∩ `integrations/*` / B hardcodear los 2 pares | A | ✅ decidido-por-evidencia: B crea una segunda lista que driftea (lección `FIND-1041` del propio `test_pins.py:32-35`) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el módulo importable `vantadb_openai`/`vantadb_ollama` y su `[tool.hatch.build.targets.wheel].packages` NO cambian; `providers/*` no se toca; los 19 tests previos de `test_pins.py` siguen pasando; no se reintroduce el claim de fallback en docs.
- **Comandos de verificación:** `python -m pytest integrations/test_pins.py` (20 passed) · `rg -n 'name = "vantadb-(openai|ollama)"' integrations providers -g 'pyproject.toml'` (2 hits, solo providers) · `node scripts/docs/gen-surface-manifest.mjs --check` (OK).
- **Deuda pendiente:** `integrations/README.md:27` ("19 tests" → son 20) y `:48-49` (tabla de paquetes con los nombres viejos). Es deuda NUEVA y chica de este cambio, fuera de la zona exclusiva → la paga el orquestador al cerrar. (El SURFACE_MANIFEST ya se regeneró acá.)

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-451: los twins no declaran el nombre canónico de los providers |
| `lastAction` | Twins renombrados a `vantadb-{openai,ollama}-adapter` (módulo intacto) + assert PEP 503 en `test_pins.py` + `SURFACE_MANIFEST` regenerado; review P2-01 ✅ approve; commit local |
| `result` | OK ↔ ✅ COMPLETED |
| `nextAction` | ninguno — handoff al orquestador (fila del plan + Backlog/avance) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-456 (siguiente del plan) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Deuda registrada (1 ítem chico, justificada en Notas): `integrations/README.md:27` (conteo 19→20) y `:48-49` (nombres viejos de los twins). No se paga acá porque el archivo está fuera de la zona exclusiva de la tarea; moneda de pago: actualizar el conteo y la tabla al cierre del orquestador. `docs/api/SURFACE_MANIFEST.md` quedó regenerado y PAGADO en este mismo changeset (gate requerido).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | `python -m pytest integrations/test_pins.py` (20 passed) + `rg` (1 por nombre) + test RED→GREEN probado |
| **Commit** | Atómico, conventional commit, índice aislado + `-ExpectPresent`, verificado por contenido desde HEAD |
| **Release** | N/A — los twins están retirados del release (FIND-273, `PUBLISH.md:319-321`); no publican |

## Herramientas necesarias

- `python -m pytest integrations/test_pins.py` (Python 3.14.7 del host; `tomllib` requiere ≥3.11)
- `rg`
- **Skills cargadas (SDP):** `campaign-executor`, `progreso` (base); `test-driven-development`, `systematic-debugging` (pins `tests/fix`); `incremental-implementation`, `context-engineering`, `source-driven-development`, `doubt-driven-development` (lifecycle BUILD). Justificación: TDD para el assert RED→GREEN; incremental para el slice metadata+test; el resto por lifecycle.

## Investigation Notes

- AUD-11 **ya no es riesgo de release**: los twins salieron del release (FIND-273) y `PUBLISH.md:319-321` lo documenta; los providers Rust son los dueños canónicos del nombre y publican `vantadb-openai`/`vantadb-ollama`/`vantadb-litellm` vía `release-providers.yml`.
- La premisa viva es la **colisión en un `python -m build` + upload manual**: dos `pyproject.toml` con el mismo `[project].name` producen wheels con el mismo nombre de distribución. S3-B15 ya está arreglado (FIND-641).
- `integrations/test_pins.py` corre offline y ya parsea los 9 `integrations/*/pyproject.toml`; el assert nuevo reusa ese barrido y lee `providers/*/pyproject.toml` como fuente de los nombres canónicos.
- El `name` no lo consume ningún import: hatchling empaqueta por `packages = [...]`, no por `name`.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% implementación (review P2-01 pendiente como gate) |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: solo metadata de build local y un test offline; sin trust boundary nuevo (no procesa input de usuario). El assert *endurece* una frontera de supply-chain (nombre de distribución único).
- [x] **PERFORMANCE** — no aplica: sin hot path; 1 lectura de TOML por adapter en un test existente.

## Steps

### Step 1: RED — assert anti-colisión en test_pins.py
- **Archivos:** `integrations/test_pins.py`
- **Acción:** helper `_project(adapter)` (reusa el parse TOML que ya hacía `_deps`) + `test_adapters_do_not_reuse_provider_distribution_names()`: compara con `canonicalize_name` (PEP 503) los `[project].name` de `integrations/*` contra los de `providers/*/pyproject.toml`, con `assert provider_names` (anti-vacuo) y assert de unicidad entre integraciones. Actualizar el docstring del módulo (ahora exige 3 cosas).
- **Verify:** `python -m pytest integrations/test_pins.py -q` → FALLA (2 twins colisionan)
- **Estado:** ✅ DONE — RED medido: `1 failed, 19 passed`; el fallo es exactamente `{'ollama': 'vantadb-ollama', 'openai': 'vantadb-openai'}` (los 19 previos siguen verdes).

### Step 2: GREEN — renombrar la distribución de los twins
- **Archivos:** `integrations/openai/pyproject.toml`, `integrations/ollama/pyproject.toml`
- **Acción:** `name = "vantadb-openai"` → `"vantadb-openai-adapter"` y `name = "vantadb-ollama"` → `"vantadb-ollama-adapter"` (solo la línea `name`; módulo y `packages` intactos). Comentar 1 línea arriba del `name` explicando por qué no es el nombre canónico.
- **Verify:** `python -m pytest integrations/test_pins.py -q` → 20 passed · `rg -n 'name = "vantadb-(openai|ollama)"' integrations providers -g 'pyproject.toml'` → 2 hits (solo providers)
- **Estado:** ✅ DONE — GREEN medido: `20 passed in 0.15s`; `campaign_verify_cmd` (2.º intento, el 1.º dio -1 por `spawnSync pwsh ETIMEDOUT`) → `passed:true, exitCode 0`. Módulos intactos: `integrations/*` siguen con `packages = ["vantadb_openai"]`/`["vantadb_ollama"]` y `providers/*` con `module-name` sin cambios.

## Dependencias

- Ninguna (wave 4 sin prerequisito declarado).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (agente distinto, sesión `ses_d7a396dedffeemXnhSb9b8XK3h`; tier **Fast**: los paths tocados no matchean los globs adversariales de `pipeline-full.md` §Cierre)
- **Premisa (H-07):** **confirmada** — `rg -n 'name = "vantadb-(openai|ollama)"' integrations providers -g 'pyproject.toml'` → 1 hit por nombre, ambos en providers; `python -m pytest integrations/test_pins.py -q` → 20 passed (re-ejecutados por el revisor, no auto-reporte)
- **Enfoque:** correcto (renombrar solo la distribución, módulo intacto, assert derivado sin segunda lista). El revisor pidió: (1) BLOQUEANTE regenerar `SURFACE_MANIFEST.md` (gate requerido rojo); (2) normalizar nombres con PEP 503; (3) guard anti-vacuo si falta `providers/`; (4) cubrir duplicados entre integraciones; (5) re-clasificar la deuda documental como NUEVA; (6) corregir la atribución `:161,165` → `:419`. Todos aplicados.
- **Cómo se probó:** RED/GREEN del test nuevo medidos por el implementador + re-ejecución independiente del reviewer (pytest, rg, `gen-surface-manifest --check`, falsabilidad reintroduciendo la colisión en un archivo y revirtiéndola con `git checkout --`).
- **Veredicto:** ✅ **approve** (2.º ciclo, mismo reviewer: 6/6 hallazgos cerrados y verificados por mutación real, 0 bloqueantes nuevos; `20 passed`, `gen-surface-manifest --check` OK, `ruff check` OK).

## Notas

- Solo se renombra la DISTRIBUCIÓN: el import `vantadb_openai`/`vantadb_ollama` es compartido a propósito con los providers y renombrarlo rompería a los consumidores existentes.
- No se tocan `integrations/README.md` ni los READMEs de los twins: fuera de la zona exclusiva de esta tarea (wave 4). El rename los deja más correctos semánticamente (el nombre PyPI pertenece al provider), salvo el conteo de tests (`:27`) y la tabla de paquetes (`:48-49`), que quedan como deuda nueva declarada arriba.
- `docs/api/SURFACE_MANIFEST.md` SÍ se regeneró: es un artefacto derivado de este cambio y su gate (`gen-surface-manifest --check`) es required en todo PR (`docs-gates.yml` job `check-npm-versions`).
- `ponytail:` el assert es genérico (providers ∩ integrations) en vez de hardcodear 2 pares: menos código y no puede driftear si mañana aparece otro twin.

## Verificación (2026-12-17)

- `python -m pytest integrations/test_pins.py -q` → **20 passed** (baseline antes del cambio: 19 passed). RED previo: `1 failed, 19 passed` con las 2 colisiones exactas.
- `rg -n 'name = "vantadb-(openai|ollama)"' integrations providers -g 'pyproject.toml'` → **2 hits** (`providers/openai:6`, `providers/ollama:6`). Antes: 4.
- `campaign_verify_cmd command="python -m pytest integrations/test_pins.py -q"` → 1.º intento `-1` (`spawnSync pwsh ETIMEDOUT`, falla de shell del server); 2.º intento `passed:true, exitCode 0`.
- Gates de docs del árbol compartido (pre-existentes, NINGUNO de mis paths — verificado con `git status`): `check-docs.mjs` reporta 8 wikilinks (dentro de budget); `check-links.mjs` `OVER BUDGET: 1` link roto en `docs/dev/avance/...` y `FIND-952.md`; `gen-index --check` out-of-date en `docs/index.md` (modificado por otro carril); `validate-docs-coverage.ps1` exit 1 por gaps en `src/config.rs`, `src/error.rs` y el espejo de skills.
- OCR delegation spec (advisory, `dev-tools/ocr-review.ps1 -Format json`): los 2 TOMLs caen en el rule group de `integrations/**` + release-ci; sin hallazgos Critical/High (no cambia versión, no agrega `continue-on-error`).
- **Review P2-01:** 1.º ciclo ❌ cambios requeridos → 2.º ciclo ✅ **approve** (`vanta-review`, sesión `ses_d7a396dedffeemXnhSb9b8XK3h`). Aplicado y verificado por mutación real: `SURFACE_MANIFEST.md` regenerado, `canonicalize_name` (PEP 503), `assert provider_names` anti-vacuo, unicidad entre integraciones, deuda re-clasificada, atribución `:419`. Re-verificado: `20 passed` · rg 2 hits solo providers · `gen-surface-manifest --check` OK · `ruff check` OK.
- **Colateral fuera de zona (N2 del review):** `dev-tools/package-stats.mjs:89-116` toma `[project].name` como nombre PyPI, así que el reporte (sin gate de CI) listará los twins como paquetes no publicados. Dev tool, no rompe build; lo cierra el orquestador si aplica.
