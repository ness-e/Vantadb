---
title: "FIND-253: setup medido por separado en los 5 engines del bench competitivo"
kind: task
status: completed
description: "El timer de ingest de VantaDB excluía el setup mientras Lance/Chroma lo incluían. Ahora los 5 engines miden setup_time_ms por separado (connect/cliente + colección + prep) y el ingest solo contiene las llamadas de inserción."
---

# FIND-253

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-workspace.md` (Task 1, wave 0)
- **Fuente:** fila `FIND-253` del Backlog
- **Esfuerzo:** 🟢 2-3h · **Prioridad:** 🟡 P2 · **Tipo:** Benchmarks
- **Medición:** `rg -n 'start_time = time.perf_counter' benchmarks/competitive_bench.py` → Vanta `:301` tras el setup; Lance `:397` antes de `connect` (2026-12-13)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE en confirmación, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md (ya cargadas en la sesión del plan). Ejecución inline; review fresco al cierre si la cuota lo permite.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** el reporte (JSON + tabla) consume los dicts de resultado de las 5 funciones `bench_*`.
- **El defecto:** Vanta excluía setup del timer; Lance incluía connect+prep+create_table; Chroma incluía cliente+colección; Qdrant preparaba puntos dentro del timer; Milvus igual. Cinco criterios distintos bajo el mismo rótulo.
- **Veredicto impacto:** solo harness de benchmark; ningún número de producto cambia, cambia qué mide cada columna.

## Contrato

Cada engine reporta `setup_time_ms` (cliente/conexión + colección + preparación de payloads) separado de `ingest_throughput`, que solo contiene las llamadas de inserción (+flush en VantaDB).

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Documentar la asimetría o medir setup aparte para todos? | Medir setup aparte en los 5 (opción b de la fila): el lote exige trabajo de código dentro del workspace, y así ningún engine paga setup ajeno ni lo esconde. Por evidencia (criterio del lote). |

## Invariantes de dominio

- **A preservar:** la región de ingest de VantaDB no se toca (sigue siendo put+flush, con su guarda anti-doble-build); los nombres de artefacto y el merge de `analyze` no cambian.
- **Deuda pendiente:** ninguna.

## Deuda técnica (Regla 6)

Sin deuda nueva; se paga comparabilidad del bench competitivo.

## Steps

1. ✅ Split setup/ingest en VantaDB, LanceDB, ChromaDB, Qdrant y Milvus (prep de payloads del lado Python pasa a setup en Lance/Qdrant/Milvus, simétrico con Vanta).
2. ✅ `setup_time_ms` en los 5 dicts de resultado, en el JSON versionado y en la tabla impresa.
3. ✅ Header de metodología actualizado (ítem 1) · `python -m py_compile` → 0.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (los 5 engines separan setup; py_compile) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (rounds 1, contexto fresco, read-only, sesión `ses_d8ec53ba3ffelGrQRr1LPDOLc1`) — 2026-12-13.
- **Premisa (H-07):** confirmada contra el padre (mismos números de línea).
- **Enfoque:** correcto en Lance/Qdrant/Milvus; asimétrico en dos puntos: Chroma prep dentro del timer y la prep de Vanta fuera de ambos timers.
- **Cómo se probó:** lectura del diff por engine + py_compile (bench no ejecutable sin deps en este host, pre-existente).
- **Veredicto:** ronda 1 🔴 CHANGES-REQUIRED: (1) prep de Chroma (ids/documents) dentro del ingest — precomputada ahora en setup; (2) prep de Vanta (keys/payloads/metadatas) invisible en ambas columnas — movida dentro del timer de setup; (3) nada fijaba el boundary nuevo — self-check `setup timer captures client init` agregado. Confirmación ✅ APPROVE (sesión `ses_d8eb43012ffeNNN07R0QDRMbu4`): Chroma prep en setup, prep de Vanta dentro de setup_time, check nuevo pina el boundary; py_compile exit 0.

## Notas

- El bench completo no se ejecutó en este host: faltan las dependencias de benchmark (`h5py`, `lancedb`, `chromadb` no instaladas; el script sale con su mensaje de dependencias antes de medir). La verificación es de compilación + lectura del diff; la primera corrida con deps ejercita el resto.
