---
title: "FIND-207: Reconciliar contrato write-quality de Mem0Store.get y dejar native documentado (owner-gated)"
kind: task
status: completed
description: "Reconcilia Mem0Store.get con el contrato rec['source']=='db' de memory_harness.py:568 y deja head_to_head.py --self-test verde (10/10); corrida viva --mem0-mode native queda owner-gated (OPENAI_API_KEY + budget estimado no medido USD 10-50)."
---

# FIND-207: Reconciliar contrato `write-quality` de `Mem0Store.get` (`--mem0-mode native` owner-gated)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-06-residuales-y-docs.md` (Batch 6, Wave 0, Task 2)
- **Fuente:** `docs/dev/Backlog.md:160` (origen: VER-09)
- **Tier:** Fast
- **Estado:** ✅ COMPLETED (ejecución viva `--mem0-mode native` sigue owner-gated)
- **Zona exclusiva:** `evals/runners/adapters.py`, `evals/runners/head_to_head.py`, `docs/dev/tasks/FIND-207.md`
- **No tocados:** `evals/memory_harness.py` (reservado a `MEMG-23`), `docs/dev/Backlog.md`, `docs/dev/Backlog-negocio.md`, `docs/dev/plans/**`, `docs/dev/avance/**`, `docs/pipeline-state.json`

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `evals/runners/adapters.py`
  - `evals/runners/head_to_head.py`
  - `evals/memory_harness.py` (contrato de `VantaStore.get`, `run_harness` y `FakeStore.get`)
  - `evals/runners/README.md`
- **Referencias entrantes a los contratos tocados:**
  - `evals/memory_harness.py:401,409,563,568,784` consume `rec["source"]` (`"db"` para recuperación directa exacta; `"raw-fallback"` para fallback en sesiones chunkeadas).
  - `evals/runners/head_to_head.py:337` (check 2) y `:439` (check 8) ejercitan `Mem0Store.get` y `run_harness` con SDK fake.
- **Revisión de otros adapters en `evals/runners/adapters.py`:**
  - `VantaAdapter`: hereda `VantaStore.get` de `evals/memory_harness.py:391-411`, que ya devuelve `"source": "db"` / `"source": "raw-fallback"`.
  - `Mem0Store.get`: **único adapter afectado** — omitía `"source": "db"`.
  - `ZepStore.get`: devuelve `None` (`supports_write_quality = False`).
  - `LettaStore` y `BeamStore`: lanzan `RunnerSkipped` en `__init__` (`supports_write_quality = False`).
- **Veredicto impacto:** bajo — agrega la clave `"source": "db"` al dict devuelto por `Mem0Store.get`, actualiza la firma documental del contrato en `adapters.py`, documenta el teardown idempotente en `Mem0Store.close` y añade aserción directa en check 2 de `head_to_head.py`. No modifica `evals/memory_harness.py` ni cambia el comportamiento de `VantaAdapter`, `ZepStore`, `LettaStore` o `BeamStore`.

## Contrato

```text
.\.venv\Scripts\python.exe evals/runners/head_to_head.py --self-test   -> exit 0 (10 checks)
.\.venv\Scripts\python.exe evals/runners/head_to_head.py --check       -> exit 0 (vantadb 0.10.0 ok, mem0 2.2.1 ok mode=raw)
.\.venv\Scripts\python.exe evals/memory_harness.py --self-test         -> exit 0
```

## Spec

| # | Decisión | Alternativas y trade-off | Resolución |
|---|---|---|---|
| 1 | Clave `"source"` en `Mem0Store.get` | A: devolver `"source": "db"` en `Mem0Store.get` (respeta contrato de `memory_harness.py:568` sin forkear el harness) / B: relajar `memory_harness.py` (debilita la detección de `raw-fallback` para todos los sistemas) | A — aplicado en `evals/runners/adapters.py` |
| 2 | Alcance de `except Exception: pass` en `Mem0Store.close` (`adapters.py:322-330`) | A: mantener best-effort teardown y documentar explícitamente la razón (los clientes de terceros como `qdrant-client` no comparten jerarquía de excepciones de cierre) / B: capturar solo subclases concretas (riesgo de fallo en teardown sobre backends futuros o doble cierre) | A — documentado explícitamente en código y en esta tarea; ruff reporta `S110`/`BLE001` preexistentes |
| 3 | `supports_write_quality` en `--mem0-mode native` | A: dejar el atributo de clase en `True` y documentar que en `native` la extracción LLM reescribe payloads (sin tocar el path no ejecutable sin API key) / B: fijar `self.supports_write_quality = (mode == "raw")` ahora | A — cambio mínimo diferido hasta validación viva con key del owner |
| 4 | Aserción unitaria en `head_to_head.py` | A: exigir `rec.get("source") == "db"` en check 2 además del check 8 end-to-end / B: depender solo de check 8 | A — aplicado en `evals/runners/head_to_head.py` |

## Invariantes de dominio

- **Contrato único de store:** `evals/memory_harness.py` NO se forkea ni se edita en esta tarea. Todo adapter que declare `supports_write_quality = True` y recupere desde su backend debe devolver `"source": "db"` en `get(ns, key)`.
- **Gate de ejecución viva (`--mem0-mode native`):**
  - El soporte de código existe (`Mem0Store(mode="native")`, `--mem0-mode native` en `head_to_head.py`, pin `mem0ai==2.2.1` + `gpt-4o-mini`).
  - La corrida viva con LLM real **NO se ejecutó** en esta tarea: requiere `OPENAI_API_KEY` y aprobación explícita de presupuesto del owner (**\$10–50 USD estimado, no medido** — `VER-09.md:69`).
  - Riesgo declarado para la corrida viva `native`: la extracción LLM reescribe el contenido y puede emitir múltiples hechos por `session_id`; `Mem0Store.get` devuelve solo el primer registro coincidente, por lo que `write-quality` exacto byte-a-byte puede no aplicar en modo `native` (a revisar en la validación con key real).
- **Hygiene de secretos:** no se usaron keys reales ni se leyó o imprimió `.env.tokens`.
- **Entorno Python:** verificaciones ejecutadas con `.\.venv\Scripts\python.exe` para evitar paquete global stale.
- **Nota sobre `ruff`:** `ruff check evals/runners/adapters.py evals/runners/head_to_head.py` reporta 22 hallazgos preexistentes (orden/uso de imports `I001`/`F401`, `RUF100` en `noqa`, y `S110`/`BLE001` en `except Exception: pass` de `Mem0Store.close` y `ZepStore.put`). No se tocó código fuera de alcance para limpiar lint preexistente.

## Steps

1. **Lectura y verificación de premisa** (`evals/runners/adapters.py`, `evals/runners/head_to_head.py`, `evals/memory_harness.py`, `evals/runners/README.md`) — ✅ reproducido fallo original en check 8: `AssertionError: {'checked': 2, 'recovered_top1': 0, 'value': 0.0, 'chunked_not_checked': 0, 'chunked_fallback_ok': 0}`.
2. **Reconciliar contrato en `evals/runners/adapters.py` y `evals/runners/head_to_head.py`** — ✅ agregado `"source": "db"` en `Mem0Store.get`, actualizada firma en docstring de `adapters.py`, documentado `except Exception: pass` en `Mem0Store.close` y agregada aserción `rec.get("source") == "db"` en check 2 de `head_to_head.py`.
3. **Verificación offline y de disponibilidad** — ✅ resultados exactos:
   - `.\.venv\Scripts\python.exe evals/runners/head_to_head.py --self-test` → `exit 0` (`head_to_head selftest: OK (10 checks)`)
   - `.\.venv\Scripts\python.exe evals/runners/head_to_head.py --check` → `exit 0` (`vantadb 0.10.0 ok`, `mem0 2.2.1 ok mode=raw`, `zep/letta/beam skip` documentados)
   - `.\.venv\Scripts\python.exe evals/memory_harness.py --self-test` → `exit 0` (`memory_harness selftest: OK (EVAL-02 + summary verified)`)
   - `ruff check evals/runners/adapters.py evals/runners/head_to_head.py` → `exit 1` (22 hallazgos preexistentes, 0 introducidos por este cambio)

## DoD

- [x] `Mem0Store.get` devuelve `"source": "db"` conforme a `evals/memory_harness.py:568`.
- [x] Otros adapters de `evals/runners/adapters.py` verificados (`VantaAdapter`, `ZepStore`, `LettaStore`, `BeamStore`).
- [x] Comportamiento y riesgo de `except Exception: pass` en `Mem0Store.close` documentado explícitamente.
- [x] `.\.venv\Scripts\python.exe evals/runners/head_to_head.py --self-test` → exit 0 (10/10 checks).
- [x] `.\.venv\Scripts\python.exe evals/runners/head_to_head.py --check` → exit 0.
- [x] `.\.venv\Scripts\python.exe evals/memory_harness.py --self-test` → exit 0.
- [x] `evals/memory_harness.py`, backlog, planes y `docs/pipeline-state.json` sin modificaciones.
- [ ] Corrida viva `--mem0-mode native` con `OPENAI_API_KEY` + budget aprobado (owner-gated, fuera de esta ejecución offline).

## Review

- **Tier:** Fast
- **Modo:** `fresh` (subagente `research` read-only independiente en contexto fresco, `reviewer_context ≠ author_context`).
- **Revisor:** `P2-01 Reviewer FIND-207` (`53f3eb8d-5efe-43c3-abda-19b1cdedb3c3`).
- **Ronda 1 (2026-12-26):** `APPROVE` (0 Critical/High; nota de staging selectivo para excluir `Backlog-negocio.md` y `docs/pipeline-state.json`).
- **Veredicto:** `APPROVE`
- **Commit:** `d2a1e2508` (local, sin push)
- **Commit:** pendiente de registro en el cierre de wave (`git log --grep=FIND-207`).
