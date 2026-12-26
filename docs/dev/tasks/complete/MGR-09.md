---
title: "MGR-09: Vigencia auditable (audit_vigency) + Cierre MGR"
kind: task
status: completed
description: "Cierra MGR-09: el research de retención ya existe; especifica audit_vigency como reporte read-only de los ejes de vigencia ya persistidos por namespace y deja el Cierre MGR (preguntas al owner + plan). Sin API pública nueva en esta tarea: Gate D."
id: MGR-09
---

# MGR-09: Vigencia auditable (audit_vigency) + Cierre MGR

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 11)
- **Fuente:** `docs/dev/Backlog.md` fila `MGR-09` (programa MGR, P49; AM5/D5/C4)
- **Esfuerzo:** 🟡 (appetite 2d, `develop`, commit local)
- **Prioridad:** 🟠 Media
- **Tipo:** Docs (research + spec); contrato Rust especificado, no implementado
- **Turns estimados:** 10
- **Medición:** `rg -n "audit_vigency" src vanta-memory` → exit 1, 0 hits (re-medido 2026-12-22) · `rg -n "pub fn purge_expired" src/sdk/api/memory.rs` → `3941` · `rg -n "pub expires_at_ms" src/sdk/types/record.rs` → `473` · `rg -n "pub fn namespace_stats" src/sdk/api/namespaces.rs` → `444`
- **Creado:** 2026-12-22T17:00
- **last-synced:** 2026-12-22T17:00
- **Estado:** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (la partición con MGR-11/MGR-08 se resolvió en la tabla de ownership del research)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `namespace_stats` → `src/server/handlers.rs:83`, `src/server/list_records.rs:150`, `src/cli_handlers/crud.rs:946`, tests `src/sdk/api.rs:770-803` · `purge_expired` → sweep del server (`src/server/bootstrap.rs:457-469`), wrapper async Python (`vantadb-python/vantadb_py/__init__.py:469`), tests de TTL |
| Callees | `src/sdk/api/namespaces.rs` (scan `scan_nodes` + `memory_record_from_node_include_expired`), `src/sdk/serialization/mod.rs` (lazy TTL, campos reservados), `src/scalar_index.rs` (`expires_at_ms <= now`), `src/storage/engine` |
| Implicaciones | Esta tarea **no cambia código**: research-doc + task file + fila del Backlog. La API propuesta (`audit_vigency`) queda especificada sin implementar (Gate D: símbolo público nuevo). No cambia wire, no cambia `NamespaceStats`, no cambia `purge_expired`. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/research/MGR-09-retention-policy.md` (100 L) · `.opencode/rules/api-contract.md` (64 L) · `docs/dev/tasks/complete/MGR-17.md` (169 L) · `docs/dev/architecture/adr/ADR-0070-governance-placement.md:1-199` · `docs/dev/research/mgr-03-governance-dimensions.md:320-378` · fragmentos completos de método/archivo vía CodeGraph (Read-equivalente): `src/sdk/api/memory.rs` (`purge_expired`, `supersede`, `effective_ttl_ms`, `quarantine_*`), `src/sdk/api/namespaces.rs`, `src/sdk/types/record.rs`, `src/sdk/search/page.rs`, `src/sdk/serialization/mod.rs`, `src/server/bootstrap.rs`, `src/server/ttl_tests.rs`, `src/sdk/api.rs` (tests de `namespace_stats`), `docs/api/EMBEDDED_SDK.md:85-155,265-309`.
- **Archivos referenciados hacia dentro (imports/deps):** `src/sdk/api/namespaces.rs` importa `memory_record_from_node_include_expired`, `now_ms`, `DEFAULT_EXPIRING_SOON_WINDOW_MS`; `src/sdk/api/memory.rs` importa `FIELD_EXPIRES_AT_MS`/`FIELD_QUARANTINED_AT_MS` y el helper de sparse postings.
- **Archivos que referencian a los editados:** el research `MGR-09-retention-policy.md` está enlazado desde `mgr-03-governance-dimensions.md:372`, `gobernanza-10-ambitos.md:155`, `gobernanza-6-areas-ciclo-vida.md:147` y `docs/index.md:418`; el ID `MGR-09` lo citan `gobernanza-validacion-proyecto.md:233,275` y el plan batch-02.
- **Veredicto impacto:** bajo hoy (docs-only, sin símbolos nuevos). Medio cuando se implemente la API propuesta: `NamespaceStats`/`audit_vigency` son contrato público del SDK core y `purge_expired` es destructivo.

## Contrato

"`pwsh scripts/validate-docs-coverage.ps1` pasa y `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs` pasa; el research documenta `audit_vigency` con contrato + semántica + no-goals + partición de dueños, y el Cierre MGR deja preguntas al owner con recomendación y un plan de implementación."

## Spec (SDD)

- **ref:** [MGR-09-retention-policy.md](../research/MGR-09-retention-policy.md) §audit_vigency + §6/§7 · [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) §Decision outcome · [ADR-0046](../architecture/adr/ADR-0046-schema-v2-migracion-unica.md) §D5
- **delta:**

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Alcance de esta tarea | (A) implementar `audit_vigency` · (B) spec + Cierre MGR | B | ✅ decidido-por-evidencia: agregar `pub fn`/tipo público dispara Gate D (sin owner en la sesión) y el contrato del plan es docs-only |
| 2 | Forma de la API | (A) extender `NamespaceStats` con `superseded` · (B) `VigencyAudit`/`VigencyStats` + `audit_vigency(window)` · (C) sin API | B | ✅ pregunta al owner (§6-1) — Gate D |
| 3 | Predicado `expired` | (A) `expires_at <= now` (hoy stats/índice) · (B) `now > expires_at` (hoy lectura/purga) · (C) unificar `now >= expires_at` | C | ✅ pregunta al owner (§6-2): hay tres predicados conviviendo |
| 4 | Ejes del reporte | (A) ortogonales (conteos separados) · (B) un `active` derivado en el core | A | ✅ decidido-por-evidencia (ADR-0070: la política de "vigente" es de `vanta-memory`) |
| 5 | Expired + cuarentena | (A) `expired` incluye cuarentenados + subset `expired_quarantined` · (B) excluirlos de `expired` | A | ✅ decidido-por-evidencia (ADR-0046 §D5: cuarentena sticky, `purge_expired` los saltea) |
| 6 | Linaje superseded | (A) detectar `superseded_dangling` read-only · (B) repararlo en la auditoría | A | ✅ decidido-por-evidencia: reparar el grafo de reemplazo es de MGR-08 (fila del Backlog) |
| 7 | TTL semántico por tipo | (A) horizonte de borrado por tipo · (B) ninguno sin ADR/fórmula del owner · (C) usar las semi-vidas del decay | B | ✅ decidido-por-evidencia (research §"Por qué el horizonte de BORRADO por tipo no está cableado") |
| 8 | Provenance del TTL | (A) aceptar que `expires_at_ms` no guarda si vino del default del namespace · (B) estampar provenance en metadata (schema) | A | ✅ decidido-por-evidencia: `effective_ttl_ms` (`memory.rs:697-698`) escribe un deadline absoluto; no hay campo de origen y agregarlo es cambio de schema |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** la auditoría es **read-only** (cero borrados, cero `mark_invalid`, cero cambios de índice; solo lectura del engine) · `purge_expired` sigue siendo el ÚNICO camino de borrado por TTL · la cuarentena es sticky y un record cuarentenado nunca se purga por TTL (ADR-0046 §D5) · `NamespaceStats` no cambia de forma en esta tarea · ningún `pub fn`/tipo público nuevo sin GO del owner (Gate D) · la arista `vantadb → vanta-memory` sigue prohibida (ADR-0070).
- **Comandos de verificación:** `pwsh scripts/validate-docs-coverage.ps1` · `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs`.
- **Deuda pendiente:** `audit_vigency` implementado con tests queda planificado (research §7), a la espera de las respuestas del owner (§6).

## Recitation (canónico)

| Campo recitation (MCP) | Valor |
|------------------------|-------|
| `activeGoal` | MGR-09: vigencia auditable (`audit_vigency`) + Cierre MGR |
| `lastAction` | Re-medición de premisas, spec de `audit_vigency` y Cierre MGR escritos en el research |
| `result` | OK (al cerrar) |
| `nextAction` | ninguna implementación en esta tarea; §6 del research espera respuestas del owner |
| `contract` | ver §Contrato + §Invariantes |
| `nextTask` | MGR-11 |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda de código nueva (docs-only). La implementación de `audit_vigency` queda planificada y no se contabiliza como deuda hasta que el owner decida la forma de la API.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | `audit_vigency` especificado (contrato + semántica + tests propuestos) + Cierre MGR (preguntas + plan) + gates de docs | ✅ review ronda 2 APPROVE |
| **Commit** | Local, atómico, conventional con ID, índice aislado + `-ExpectPresent` (`git-commit-isolated.ps1`) | ✅ commit local de cierre (hash en el RESULTADO) |
| **Release** | N/A — sin cambio de wire ni de API pública | N/A |

## Herramientas necesarias
- Terminal docs (`node scripts/docs/*.mjs`, `pwsh scripts/validate-docs-coverage.ps1`)
- `codegraph_codegraph_explore` / `codebase-memory-mcp_*` (blast radius)

**Skills cargadas (SDP):** `documentation-skill` (obligatoria: `.md` bajo `docs/`) · `spec-driven-development` (contrato antes de implementar) · `documentation-and-adrs` (decisiones del Cierre MGR) · `source-driven-development` (cada afirmación contra código en HEAD). SDP v2 no disponible en esta sesión (el plan ya lo declara): skills inferidas del catálogo.

## Investigation Notes

- **Premisa de la fila (H-02), re-medida 2026-12-22:** `rg -n "audit_vigency" src vanta-memory` → exit 1, 0 hits; `purge_expired` sigue en `memory.rs:3941`; `expires_at_ms` sigue en `record.rs:473`. **Confirmada.**
- **Deriva de líneas (la fila y el research son de fechas anteriores):** `memory_default_ttl_ms` ya no está en `config.rs:1104` sino en `config.rs:1645` (default y env `:2318-2339`); `effective_ttl_ms` ya no está en `memory.rs:449-450` sino en `:697-698`; el sweep ya no está en `bootstrap.rs:452-462` sino en `:457-469`. Los símbolos existen; cambió la línea.
- **Tres predicados de expiración conviviendo:** lectura lazy `now > deadline` (`sdk/serialization/mod.rs:714-723`), purga `now > expires` (`memory.rs:3996`), stats/índice `expires_at <= now` (`namespaces.rs:471-475`, `scalar_index.rs:49`, `storage/engine/mod.rs:753`). En el milisegundo exacto del deadline, la stats dice «expirado» y la lectura todavía lo devuelve. Lo resuelve una decisión del owner (§6-2), no un default silencioso.
- **Superficie existente:** `namespace_stats(window)` (`namespaces.rs:444`) ya reporta `count`/`expiring_soon`/`expired` por namespace y es core-only (sin binding); `purge_expired` (`memory.rs:3941`) es destructivo y saltea cuarentenados; `quarantine_counts` (`memory.rs:478`, `pub(crate)`) cuenta cuarentena viva/vencida por índice escalar. Falta el eje `superseded`, el linaje colgado y el subset cuarentenado-expirado en un solo reporte read-only.
- **Duplicación de tipo:** `MemoryRecord` existe dos veces (core `record.rs:448` y `vanta-memory/src/core/abstractions/types.rs:80`, ADR-0070). La auditoría vive UNA vez en el core; `vanta-memory` la consume (depende del core), no la reimplementa.
- **Cuarentena sticky:** `purge_expired` saltea records cuarentenados (`memory.rs:3997-4007`); un `expired` sin ese subset haría esperar un borrado que nunca ocurre (§6-4).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — la partición MGR-09/MGR-11/MGR-08 quedó en tabla de ownership (research §"Partición") |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — la API propuesta es read-only y devuelve solo contadores agregados (nunca payloads ni vectores): no abre una fuga nueva. Corre también sobre engines `read_only` (leer está permitido; `purge_expired` no). Sin dependencias nuevas. Aplica la regla de `api-contract.md` R-1 (no documentar la API como existente: el doc la marca «propuesta, pendiente GO»).
- [x] **PERFORMANCE** — no hay código nuevo en esta tarea; no aplica Regla 9 (no se optimiza nada). La nota de costo para la implementación: el scan es O(N) sobre nodos (el mismo de `namespace_stats`); `expired`/`expiring` podrían salir del índice escalar, pero `superseded`/linaje requieren el scan completo.

## Steps

### Step 1: Re-medir premisas y estado de la superficie
- **Archivos:** `src/sdk/api/memory.rs`, `src/sdk/api/namespaces.rs`, `src/sdk/types/record.rs`, `src/config.rs`, `src/server/bootstrap.rs`
- **Acción:** verificar `audit_vigency` (0 hits), líneas vigentes de `purge_expired`, `namespace_stats`, `effective_ttl_ms`, `memory_default_ttl_ms` y sweep; comparar contra la fila y el research.
- **Verify:** `rg -n "audit_vigency" src vanta-memory` (exit 1) + las ubicaciones citadas en Medición
- **Estado:** ✅ COMPLETED

### Step 2: Especificar `audit_vigency` en el research
- **Archivos:** `docs/dev/research/MGR-09-retention-policy.md`
- **Acción:** contrato propuesto (tipos, método, semántica de ejes ortogonales, garantía read-only, costo, no-goals), partición de dueños con MGR-11/MGR-08 y re-medición de líneas.
- **Verify:** `git diff -- docs/dev/research/MGR-09-retention-policy.md` (secciones presentes) + gates docs
- **Estado:** ✅ COMPLETED

### Step 3: Cierre MGR (preguntas al owner + plan de implementación)
- **Archivos:** `docs/dev/research/MGR-09-retention-policy.md`
- **Acción:** §6 preguntas con recomendación fundada y §7 plan con tareas, criterio de éxito y dependencias.
- **Verify:** `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs`
- **Estado:** ✅ COMPLETED

### Step 4: Cierre de la tarea
- **Archivos:** este task file, `docs/dev/Backlog.md`, `docs/dev/avance/investigaciones.md`
- **Acción:** verify del contrato, review P2-01 por agente distinto, commit local con índice aislado, fila del Backlog.
- **Verify:** `pwsh scripts/validate-docs-coverage.ps1` + `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs` + `git log -1`
- **Estado:** ✅ COMPLETED

## Dependencias
- MGR-01 (ADR-0070 accepted) — ✅.
- MGR-11 (decay en ranking) y MGR-08 (consolidación) comparten tema: alcance partido en la tabla de ownership del research.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto fresco; sesión `ses_d5fefad18ffem9fM3vJlzQkWjE`).
- **Premisa (H-07):** ✅ confirmada por el revisor (no auto-reporte): `rg -n "audit_vigency" src vanta-memory` → exit 1, 0 hits; `purge_expired` `memory.rs:3941`; `expires_at_ms` `record.rs:473`; `namespace_stats` `namespaces.rs:444`; y todos los spot-checks de líneas del research reproducen.
- **Enfoque:** ✅ correcto según el revisor: spec-only es la decisión correcta (Gate D sin owner; contrato del plan docs-only), ADR-0070 separa contadores (core) de política (vanta-memory), el contrato es read-only y cada contador es computable de campos persistidos.
- **Cómo se probó:** el revisor re-corrió los tres comandos del contrato (0 gaps, 0 broken markdown links, GATING all clear) y los greps de premisa/líneas.
- **Ronda 1 (vanta-review):** ❌ cambios requeridos, solo bookkeeping: (4) tabla P2-03 decía 0 pendientes/100% con Step 4 pendiente → corregido a 1/75%; (5) DoD se auto-reportaba ✅ antes del review/commit → ahora ⏳/⬜; (6) nit: `gobernanza-validacion-proyecto.md:233,275` cita el ID, no enlaza el research → reworded; (7) nit: `expired` hereda el quirk de `Some(0)` de `namespace_stats` → declarado en el research y ligado a §6-2.
- **Ronda 2 (vanta-review):** ✅ APPROVE — verificó uno por uno los 4 hallazgos de la ronda 1 (4: `:23`/`:109`/`:110` coherentes con Step 4; 5: DoD ya no se auto-reporta; 6: `:37` separa enlace de cita de ID y ambos reproducen; 7: quirk `Some(0)` declarado en `:163-167` y `§6-2`), contrato con gates verdes.
- **Veredicto:** ✅ approve (vanta-review, ronda 2).

## Notas

- `docs/index.md` y `llms.txt` son generados: el helper `git-commit-isolated.ps1` los regenera e incluye en el commit de cierre; no se editan a mano.
- La entrada en `docs/dev/avance/investigaciones.md` la exige el invariante de cierre H-04 (`check-closure.ps1`: fila del Backlog removida ⇔ task file terminal ⇔ entrada de avance), por eso se agrega aunque la zona exclusiva solo nombrara la fila del Backlog.
- El plan file no se edita desde acá: su estado lo actualiza el orquestador vía campaign (`campaign_update_task_state`).
- La fila del Backlog se retira al cierre (DoD de la fila: spec + Cierre MGR).
- Gate D queda declarado con opciones: la implementación de `audit_vigency` no se hace sin GO del owner.
