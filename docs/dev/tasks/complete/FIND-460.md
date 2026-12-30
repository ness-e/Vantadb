---
title: "FIND-460: audit embeddings W4 — comentarios del downloader alineados con manifest (10) y lock (9)"
kind: task
status: completed
description: "Los comentarios de embeddings/download.py coinciden con el manifest de 10 modelos y el lock de 9 entradas ONNX (qwen exento, merge_lock acumulativo por diseño): se corrigen los claims de :71 y :380 sin fijar números que envejecen, se borra el _embed_scratch local gitignored (268 MB, sin referencias en scripts) y el lock no se toca."
---

# FIND-460: audit embeddings W4 — comentarios del downloader alineados con manifest (10) y lock (9)

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md](../plans/2026-12-17-backlog-codigo-workspace-6.md) (Task 21, wave 5)
- **Fuente:** Backlog FIND-460 (lote W4) + digest del Paso 0 del plan
- **Esfuerzo:** 🟢 1h (la fila estima 🔴 1-2sem; el digest acota el alcance vivo a comentarios + limpieza local)
- **Prioridad:** 🟡 Media
- **Tipo:** Python (`embeddings/`) + Docs (task file)
- **Turns estimados:** 6
- **Medición:** `python embeddings/download.py --check` → `10 modelos` / `9 locked, 9/9 ONNX completos`; `Test-Path embeddings/models/multilingual-e5-small/_embed_scratch` → `True` antes del rm (la fila abrevia la ruta como `embeddings/_embed_scratch`: esa ruta nunca existió; la ruta real es la del review W4-09)
- **Creado:** 2026-12-17T17:46
- **last-synced:** 2026-12-17T17:52
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `embeddings/verify.py` (importa `_contained_path`, `_path_component_error`), `embeddings/test_supply_chain.py` (importa el módulo y monkeypatchea `sys.argv`), `scripts/setup-embeddings.ps1`, `scripts/setup-embeddinggemma.ps1`, `benchmarks/{beir_recall_bench,embed_bench}.py` y docs (solo citan el comando) |
| Callees | `huggingface_hub` (lazy), `manifest.json` / `manifest.lock` (datos) |
| Implicaciones | El cambio se limita a comentarios y al texto de `--help`: no cambia comportamiento, contratos, performance ni serialización; sin migración de datos. Los imports de `verify.py` no se tocan. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `embeddings/download.py` (681 L), `embeddings/manifest.json` (161 L), `embeddings/manifest.lock` (96 L), `embeddings/sanity_embed.py` (162 L), `.opencode/references/clean-code-clean-architecture.md` (Apéndice V), `.opencode/rules/python-bindings.md`, `.opencode/references/definition-of-done.md`, `docs/dev/reviews/audit-deep-w4-embeddings-providers-20261020-033416.md` (filas W4-05..W4-10)
- **Archivos referenciados hacia dentro:** `verify.py:43` (`from download import _contained_path, _path_component_error`), `test_supply_chain.py` (importa el módulo; `sys.argv` monkeypatcheado), CLI desde `scripts/*.ps1` y docs
- **Archivos que referencian a los editados:** grep repo-wide `download.py` → `verify.py`, `test_supply_chain.py`, `scripts/setup-embeddings.ps1`, `scripts/setup-embeddinggemma.ps1`, `docs/{user,api,dev}` y `benchmarks/*.py`
- **Veredicto impacto:** bajo. Ningún caller depende de los comentarios ni del texto de `--help` (grep `descarga los|--all` en `test_*.py`: 0 asserts sobre el help).

## Contrato

"los comentarios sobre modelos/lock coinciden con el manifest de 10 y el lock de 9":

- `python embeddings/download.py --check` → exit 0 e imprime `10 modelos` y `9 locked, 9/9 ONNX completos`.
- Ningún comentario de `download.py` afirma un conteo de modelos distinto del real.
- `python -m pytest embeddings/ integrations/test_pins.py -q` → verde.

## Spec (SDD)

N/A justificada: no agrega símbolos ni contratos públicos nuevos (solo comentarios y texto de ayuda); `manifest.lock` NO se toca.

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `manifest.lock` inmutable (9 entradas ONNX + `excluded_non_onnx` de qwen); semántica fail-closed de `--check` y de la descarga intacta; `manifest.json` sin cambios; `download.py` sigue importable por `verify.py` y `test_supply_chain.py`.
- **Comandos de verificación:** `python embeddings/download.py --check` (exit 0) · `python -m pytest embeddings/ integrations/test_pins.py -q` (verde).
- **Deuda pendiente:** ninguna.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-460: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea de la wave 5 del plan |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (solo se corrigieron claims y se borró basura local gitignored).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ + `py_compile` + `--check` + pytest de embeddings y pins |
| **Commit** | Commit atómico `docs(embeddings):`, `git diff` solo con `embeddings/download.py` + este task file |
| **Release** | N/A — sin cambio user-visible de comportamiento; el CHANGELOG lo maneja release-plz |

## Herramientas necesarias
- Terminal Python (`py_compile`, `pytest`) y shell PowerShell (rm local, git)
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP v3, keywords: embeddings, manifest lock, comments):** `campaign-executor`, `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development` (descartadas: `frontend-ui-engineering` — sin UI; `doubt-driven-development` — sin stakes de seguridad; `progreso` — el cierre del plan lo hace el orquestador).

## Investigation Notes

- W4-05 (lock subset): **stale** como defecto. El lock tiene 9 entradas ONNX (= los 10 del manifest menos qwen, que tiene `onnx: null` y vive en `excluded_non_onnx`) y `merge_lock` es acumulativo por diseño. `download.py:504-541` exige 1:1 para los modelos ONNX. Sin acción (no se toca el lock).
- W4-08 (comentario): los claims vivos son `download.py:71` ("el resto expone model.safetensors" — no verificable offline y dudoso para qwen, que es sharded) y `:380` ("descarga los 9 modelos" con manifest de 10). Se corrigen a hechos verificables contra el propio código/manifest.
- W4-09 (scratch): `embeddings/models/multilingual-e5-small/_embed_scratch/` existía (268.452.714 B, 0 `*.onnx`), gitignored por `.gitignore:117` (`/embeddings/models/`). Grep repo-wide: **ningún script lo referencia**; la atribución del review a `sanity_embed.py` es incorrecta (ese script solo lee modelos y escribe un JSON). Borrado tras verificar referencias.
- W4-06/07/10: ya cerrados/verificados por el Paso 0 (FIND-1041; `verify_pyi.py` 8 métodos; embeddinggemma-2 en el manifest). Sin acción.
- NOTICED BUT NOT TOUCHING: `embeddings/README.md:85` dice "8 modelos ≤3 GB" para `--all --skip-exception` cuando son 9 (10 − qwen); fuera de la zona exclusiva de esta tarea. `embeddings/verify.py:162` mantiene el piso "al menos 9 modelos" (coherente con el manifest de 10: es piso, no conteo).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — no aplica: comentarios y texto de ayuda; no se tocan trust boundaries, inputs, auth ni dependencias.
- [x] **PERFORMANCE** — no aplica: sin hot paths; cero cambios ejecutables salvo el texto de `--help`.

## Steps

### Step 1: Discovery (lectura + medición)
- **Archivos:** `embeddings/download.py`, `manifest.json`, `manifest.lock`, review W4, Backlog
- **Acción:** re-medir la premisa; verificar referencias del scratch
- **Verify:** `python embeddings/download.py --check` → exit 0; grep del scratch → solo docs
- **Estado:** ✅ COMPLETED

### Step 2: Corregir el comentario de overrides (`:71`)
- **Archivos:** `embeddings/download.py`
- **Acción:** reemplazar el claim universal "el resto expone model.safetensors" por el hecho de código: solo `embeddinggemma-2` (id canónico) tiene override; el resto usa `ALLOW_PATTERNS`
- **Verify:** `python -m py_compile embeddings/download.py` → exit 0
- **Estado:** ✅ COMPLETED

### Step 3: Corregir el texto de `--all` (`:380`)
- **Archivos:** `embeddings/download.py`
- **Acción:** "descarga los 9 modelos" → "descarga todos los modelos del manifest" (= 10 hoy; sin número que envejezca, lección FIND-825)
- **Verify:** `python embeddings/download.py --help` → `descarga todos los modelos del manifest (por defecto)`
- **Estado:** ✅ COMPLETED

### Step 4: Borrar `_embed_scratch` local
- **Archivos:** `embeddings/models/multilingual-e5-small/_embed_scratch/` (gitignored)
- **Acción:** rm tras verificar que nada lo referencia
- **Verify:** `Test-Path` → False
- **Estado:** ✅ COMPLETED

### Step 5: Verify del contrato
- **Archivos:** `embeddings/download.py`
- **Acción:** correr los checks del contrato
- **Verify:** `python -m py_compile embeddings/download.py` → 0 · `python embeddings/download.py --check` → exit 0 (`10 modelos` · `9 locked, 9/9 ONNX completos`) · `python -m pytest embeddings/ integrations/test_pins.py -q` → **116 passed** · grep `9 modelos|model.safetensors|expone` en `download.py` → 0 hits
- **Estado:** ✅ COMPLETED

> **Context Save Point:** implementación y verify completos; queda el review P2-01 (agente distinto) y el commit local. El lock no se tocó.

### Step 6: Review P2-01 + commit local
- **Archivos:** este task file + `embeddings/download.py`
- **Acción:** review por agente distinto (`vanta-review`) sobre la zona exclusiva; registrar veredicto; commit con índice aislado
- **Verify:** `git-commit-isolated.ps1 -Message ... -Paths ... -ExpectPresent ...`
- **Estado:** ✅ COMPLETED (review APPROVE; el commit local es la acción de cierre)

## Dependencias
- Ninguna (wave 5; zona exclusiva `embeddings/download.py`; sin solape de fichero con otras filas del lote).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto distinto). ⚠️ **No independiente por modelo:** el pin del reviewer falló por límite de uso free y se relanzó UNA vez con el modelo de la sesión invocante (fallback declarado, AGENTS.md §Fallback de modelo); respaldo un segundo review con modelo distinto o review humana antes de la aceptación final.
- **Premisa (H-07):** **confirmada** — re-ejecutado `python embeddings/download.py --check` → exit 0 (`10 modelos`, `9 locked, 9/9 ONNX completos`); conteos `manifest/lock` → `10 9`; qwen en el manifest con `onnx: None` + exception y en `excluded_non_onnx` del lock.
- **Enfoque:** correcto. Corregir a hechos verificables contra el código sin fijar un número nuevo (el número ya lo imprime `--check`/`--dry-run`) es preferible a citar 10; generar el help desde el manifest se descartó por over-engineering. Lock sin tocar (W4-05 es stale, no bug).
- **Cómo se probó:** `py_compile` exit 0 · `--check` exit 0 · `pytest embeddings/ integrations/test_pins.py -q` → 116 passed · `git diff --numstat` → `2 2` (solo comentario/help) · `manifest.json`/`manifest.lock` sin modificar.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas (todo comando citado fue re-ejecutado por el revisor) · sin done prematuro · sin fallos ignorados · sin huérfanos · sin degradar paths de dinero/seguridad (N/A) · SDP cubre el dominio.
- **Veredicto:** ✅ approve. Opcionales del revisor: `:540` (`9/9 ONNX completos` como denominador congelado) y `README.md:85` (8 vs 9 modelos) → fuera de la zona exclusiva, quedan anotados para fila propia.

## Notas

- El lock fail-closed rompe a propósito ante un modelo ONNX nuevo sin pin (riesgo declarado en el plan): no se toca.
- `_embed_scratch` era una DB VantaDB local de un experimento manual; ningún script la crea ni la lee hoy, así que no hay código que impida su regeneración (la hipótesis del review que la atribuía a `sanity_embed.py` no se sostiene contra la fuente).
