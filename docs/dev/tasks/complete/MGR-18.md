---
title: "MGR-18: Meta-memoria (D8) — fiabilidad calibrada, lagunas y revalidación (spec)"
kind: task
status: completed
description: "Investigación y spec de meta-memoria (D8) para MGR-18: verifica el estado real (heat no es fiabilidad, DTOs de métricas duplicados, feature remote-inference no default), define reliability_score determinista vs LLM opt-in, lagunas, revalidación proactiva, protocolo ECE/Brier sin datos fabricados y Cierre MGR."
id: MGR-18
---

# MGR-18: Meta-memoria (D8) — fiabilidad calibrada, lagunas y revalidación (spec)

## Metadata

- **Batch / Wave:** Batch 6, Wave 0
- **Tier:** Fast
- **Fuente:** `docs/dev/Backlog.md:239` (fila `MGR-18`, D8 meta) · `docs/dev/plans/2026-12-21-batch-06-residuales-y-docs.md` (Task 6)
- **Estado:** ✅ COMPLETED
- **Base medida:** rama `develop`, `HEAD` `c8d9c34e4` (2026-12-26)
- **Zona exclusiva:** `docs/dev/research/mgr-18-meta-memory.md`, `docs/dev/tasks/MGR-18.md`

## Impacto mapeado (Regla 0)

- **Archivos de código leídos (solo lectura, para verificación de premisas):**
  - `src/sdk/api/admin.rs` (:140-175 — `operational_metrics` en `:154`)
  - `src/sdk/types.rs` (:505-660 — `OperationalMetrics` real en `:544-649`, 52 campos `pub`; la cita `:514` del plan corresponde a `TagVisitor::visit_str`)
  - `src/metrics/core/snapshot.rs` (:35-191 — `OperationalMetricsSnapshot` en `:46-190`, 58 campos `pub`)
  - `vantadb-python/src/convert.rs` (:690-770 — `operational_metrics_to_pydict` en `:706-749`, 37 claves)
  - `src/sdk/search/audit.rs` (:1-49 — `audit_text_index` en `:11`, `audit_text_index_deep` en `:18`, `repair_text_index` en `:25`)
  - `src/sdk/types/record.rs` (:145-270, :485-535 — `default_confidence`, `DERIVATION_DISCOUNT`, `ConfidenceClass`, `ReinforceOutcome`, `MemoryRecord` en `:448`)
  - `src/sdk/api/memory.rs` (:3590-3675 — `Embedded::reinforce` en `:3620`)
  - `src/sdk/search/page.rs` (:435-550 — exclusión de cuarentena y emisión de abstención SCH-05)
  - `src/sdk/serialization/vector_types.rs` (:215-260 — `MemorySearchPage`, `AbstentionReason`)
  - `src/config.rs` (:1635-1680 — `quarantine_review_default_days`, `max_quarantined_records`, `confidence_threshold`)
  - `vanta-memory/src/core/abstractions/types.rs` (:210-310 — `SceneMeta` en `:245`, `heat: u32` en `:253`, `SceneIndexEntry` en `:264`)
  - `vanta-memory/src/core/dream/mod.rs` (:185-265, :375-420 — `validate_axiom_trust_guard`, `DreamRun`, `resolve_contradictions`)
  - `Cargo.toml` (:140-190 — defaults sin `remote-inference` ni `embed-local`)
- **Tests referenciados (existencia verificada, no ejecutados en esta tarea doc-only):** `tests/operational_metrics.rs`, `tests/text_index_recovery.rs`, `vanta-memory/tests/forgetting_curve.rs`.
- **Verificaciones de existencia (sin código previo de meta-memoria):** `reliability_score` (0 hits), `meta_memory` (0 hits), `reliability` (1 hit en `src/entity/linking.rs:150`, matching de entidades), `revalidat` (0 hits de API/cola; 3 comentarios de validación LLM).
- **Veredicto de impacto:** nulo sobre runtime, wire o API pública. Solo crea documentación de investigación/spec y task file.

## Contrato

Entregar `docs/dev/research/mgr-18-meta-memory.md` (`kind: research`, `status: active`, `description` ≤ 400 chars) y `docs/dev/tasks/MGR-18.md` (`kind: task`, `status: completed`, `description` ≤ 400 chars) sin editar código Rust/Python ni archivos de tracking (`Backlog*.md`, `plans/**`, `avance/**`, `pipeline-state.json`). Diferenciar explícitamente qué existe hoy en código vs propuesta futura, sin inventar benchmarks, citas ni números de calibración. Gates de docs verdes: `node scripts/docs/check-links.mjs`, `node scripts/docs/check-docs.mjs` (`GATING: all clear`) y reporte literal de `pwsh scripts/validate-docs-coverage.ps1`.

## Spec

- **Referencia canónica:** [`docs/dev/research/mgr-18-meta-memory.md`](../research/mgr-18-meta-memory.md)
- **Decisiones clave:**

| # | Eje | Decisión de spec | Estado |
|---|---|---|---|
| 1 | `SceneMeta.heat` vs fiabilidad | `heat` es popularidad/actividad, **no** fiabilidad; prohibido como factor positivo de `reliability_score`, permitido solo como `access_signal` en prioridad de revalidación. | Definido en §1 y §5.1 |
| 2 | Determinista vs LLM | `reliability_score` determinista (edad, procedencia, revalidación, contradicciones) como camino default sin LLM; P(IK) y confianza verbalizada estrictamente opt-in en `vanta-memory` tras `remote-inference` / `embeddings`. | Definido en §3 |
| 3 | Lagunas de cobertura | 4 señales deterministas (consulta, obsolescencia, conflicto abierto, dominio huérfano offline) respetando SCH-05 (`confidence_threshold: None` = comportamiento intacto). | Definido en §4 |
| 4 | Cola de revalidación proactiva | Offline, no bloqueante, acotada, success-only al sellar `last_validated_at_ms` (MGR-12 §3.3), con cooldown y cuota anti-starvation. | Definido en §5 |
| 5 | Calibración ECE / Brier | Protocolo reproducible (B0/B1/B2/C1/C2, Brier, ECE con `M` bins, reliability diagram, selective risk) marcado explícitamente como *pendiente de dataset/owner*, sin valores fabricados. | Definido en §6 |
| 6 | Placement | Respeto estricto a [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md): `vantadb` sin depender de `vanta-memory` ni de `LlmRunner`. | Definido en §7 |
| 7 | Deuda DTO de métricas | Documentada con conteos reales (58 vs 52 vs 37) y drift documental de `fetch_max`; derivada a follow-up `FIND`. | Definido en §0 y §9 |

## Steps

### Step 1: Verificación de código real y referencias
- **Acción:** verificar en disco líneas exactas de `operational_metrics`, `OperationalMetrics`, `OperationalMetricsSnapshot`, `operational_metrics_to_pydict`, `SceneMeta.heat`, `audit_text_index`, `ConfidenceClass`, `reinforce`, `last_validated_at_ms`, abstención SCH-05, `resolve_contradictions`, `remote-inference` y ausencia de `reliability_score`/`meta_memory`/`revalidat`.
- **Resultado:** completado sobre `HEAD` `c8d9c34e4`. Corregida cita stale `src/sdk/types.rs:514` → `:544-649` y detectado drift documental `fetch_max` en `text_lexical_query_ms`/`hybrid_query_ms`.
- **Estado:** completado

### Step 2: Redacción de `docs/dev/research/mgr-18-meta-memory.md`
- **Acción:** redactar diagnóstico, spec Nelson-Narens (`reliability_score` determinista vs LLM opt-in, lagunas, cola de revalidación, protocolo ECE/Brier pendiente de dataset/owner), placement ADR-0070, riesgos y `## Cierre MGR` con preguntas Q1-Q5 y follow-ups.
- **Estado:** completado

### Step 3: Redacción de `docs/dev/tasks/MGR-18.md`
- **Acción:** documentar impacto mapeado, contrato, spec, steps, DoD y sección `## Review` pendiente.
- **Estado:** completado

### Step 4: Verificación documental
- **Acción:** ejecutar `node scripts/docs/check-links.mjs`, `node scripts/docs/check-docs.mjs` y `pwsh scripts/validate-docs-coverage.ps1`, y reportar salida literal.
- **Resultado:**
  - `node scripts/docs/check-links.mjs` → `EXIT_LINKS=0` (`broken markdown links: 0 (budget 0)`, `wikilinks remaining: 4 (budget 20)`).
  - `node scripts/docs/check-docs.mjs` → `EXIT_DOCS=0` (`GATING (fail -> 1): all clear`; `docs/dev/tasks/MGR-18.md` aparece solo en `ORPHANS` informativo hasta ser enlazado por tracking o archivado).
  - `pwsh scripts/validate-docs-coverage.ps1` → `EXIT_COV=1` (ajeno a esta tarea: todas las superficies SDK/config/error/CLI/Python/MCP dieron ✅; el fallo proviene de `skills mirror (FIND-83, 3/10 drift)` en `skills/vantadb-mcp/`).
- **Estado:** completado

## DoD

| Criterio | Estado |
|---|---|
| `docs/dev/research/mgr-18-meta-memory.md` creado con `kind: research`, `status: active`, `description` ≤ 400 chars y `## Cierre MGR` | Completado |
| `docs/dev/tasks/MGR-18.md` creado con `kind: task`, `status: completed`, `description` ≤ 400 chars y secciones requeridas | Completado |
| Sin edición de código Rust/Python ni de `Backlog*.md`, `plans/**`, `avance/**` o `pipeline-state.json` | Completado |
| Sin benchmarks, citas ni números ECE/Brier fabricados; dataset/owner marcado como pendiente | Completado |
| `node scripts/docs/check-links.mjs` → exit 0 | Completado (`EXIT_LINKS=0`, 0 broken markdown) |
| `node scripts/docs/check-docs.mjs` → exit 0 (`GATING: all clear`) | Completado (`EXIT_DOCS=0`, `GATING: all clear`) |
| `pwsh scripts/validate-docs-coverage.ps1` ejecutado y salida literal reportada | Completado (`EXIT_COV=1` por drift ajeno FIND-83 en `skills/vantadb-mcp/`) |
| `## Review` completada (`Tier: Fast`) | Completado (`APPROVE`, Ronda 2) |

## Review

- **Tier:** Fast
- **Estado:** ✅ APPROVE (Ronda 2)
- **Revisor:** subagente `research` independiente (`0958d574-d4b9-46db-bd42-47e8cb44bca0`)
- **Veredicto:** APPROVE
- **Commit:** `7883d69ce` (local, sin push)
- **Notas:** Ronda 1 detectó 3 ajustes factuales (`vanta-memory/Cargo.toml:73` `[dev-dependencies]`, `TagVisitor::visit_str`, `snapshot.rs:79-84,102-107`). Ronda 2 verificó los 3 cambios, `check-links` (exit 0) y `check-docs` (`GATING: all clear`), y aprobó sin bloqueantes.
