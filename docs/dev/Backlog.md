---
title: Active Backlog — VantaDB
kind: research
status: active
description: "Hallazgos >= medium derivados de reportes de auditoría. Fuente: Notion/Reviews 2026/audit-full-20260812-231204.md (2026-08-12)"
tags: [vantadb, backlog, engineering, phases, priorities]
verified_by: "Historial de verificación: docs/dev/avance/historial/backlog-history.md"
---

# Active Backlog — VantaDB

> **Purpose:** Single source of truth for all project tasks — organized by execution order.
> **Execution state lives in:** `docs/dev/plans/YYYY-MM-DD-<campaign>.md` (plan file) + task files — per campaign-executor RULES.md §2. This file is the task catalog; the plan file is the execution state.
> **Completed tasks moved to:** `docs/dev/avance/` (dominio), [`docs/dev/avance/activo/wontfix-archive.md`](avance/activo/wontfix-archive.md) (`SKIP` / exclusiones verificadas) y `docs/dev/avance/historial/backlog-history.md`
> **Backlog de negocio:** [`docs/dev/Backlog-negocio.md`](Backlog-negocio.md) — filas que requieren abogado/pago/decisión humana/publicación (criterio Gate P, split RES-15-C 2026-09-03). Este archivo es solo técnico: lo ejecutable por agentes.
> **Historial de syncs y migraciones:** `docs/dev/avance/historial/backlog-history.md` (último sweep mayor: 2026-08-26 — P37 DAUD-01..09 → historial vía DESKTOP-QW5; previo 2026-08-25 — limpieza P35/P38/P39 + auditoría docs/research)
> **Formato:** esquema canónico de 10 columnas (`.opencode/references/backlog-format.md`; migrado 2026-09-30). Filas completadas: **eliminadas** de las tablas (registro en `docs/dev/avance/`); sin tachados ni ✅ en tablas activas.
> **Total open items:** recalculado el 2026-11-27 contra `HEAD`: **279 filas** (**263 `🟡 Pendiente`**, **11 `🟡 Parcial`**, **4 bloqueadas por terceros**, **0 diferidas**, **1 `🔵 Futuro`**). **Cero diferidas a `v0.11.0`**: el owner levantó las 23 (4 dias hasta el 01-dic). ⚠️ **Cuidado con el censo**: un patron `[A-Z]+-[A-Z0-9]+` **pierde** los IDs con digito en el prefijo (`H3-05`, `JS-01`): este recuento usa `[A-Z][A-Z0-9]*-[A-Z0-9]+` y da **279**, siete mas que el patron viejo. **Delta 2026-12-04:** **+5** (`FIND-972..976`, sección *Proof-of-write*) → **284** por la misma base; no se re-censa el resto.
---

## Exec Summary

> **Política Canónica SemVer 2.0.0 y Target de Lanzamiento (`v0.10.0` vs `v1.0.0 GA`):**  
> De acuerdo con la **Cláusula 4 de SemVer 2.0.0** (versiones `0.y.z`), la semántica del compilador Cargo y la configuración de release automatizado en `release-plz.toml`, los commits con prefijo `feat:` y `fix!:` acumulados desde la versión `v0.9.0` incrementan de forma determinista la versión menor a **`v0.10.0`**.  
> Por tanto, **`v0.10.0`** se define canónicamente como el **Release de Lanzamiento Público (Feature-Complete & Hardened Release)** fruto de la convergencia de las Fases 1–5 y los 4 adelantos críticos de la Fase 6 (`TEC-14b`, `TEC-15`, `TEC-16`, `FIND-221`). El hito **`v1.0.0 GA`** se reserva formalmente como la congelación de estabilidad a largo plazo (LTS) y sellado de API inmutable, tras la validación en producción con los primeros adoptantes durante el ciclo `v0.10.x`.

| Phase / Dimensión | Items Totales | Completadas | Pendientes Pre-Lanzamiento v0.10.0 | Diferidas a Post-Lanzamiento (Fase 6 / v0.11.0+ / v1.0.0 GA) | Prioridad |
|---|---|---|---|---|---|
| **Phase 62** 🎯 Plan Maestro de Cierre y Lanzamiento (`v0.10.0`) | **5** activos | `ACT-02` ✅ migrada a `docs/dev/avance/activo/operaciones.md` (cerradas también `PRD-03`, `PRD-06`, `NOT-05`, `MEM0-04`) | **4** (`FASE-A` `⏸️`, `NOT-06`/`GTM-05`/`GTM-09` `🟡` — trabajo humano externo) | **1** (`NOT-04` — Fase 6) | 🔴 P0–P1 |
| **Phase 60** 🔍 Auditoría profunda histórica v0.9.0 | **66** | migradas a `docs/dev/avance/` (`FIND-580..584`, etc.) | 0 (no bloqueantes para v0.10.0) | **66** (post-lanzamiento `v0.11.0+`) | 🟠/🟡 P2–P3 |
| **Hallazgos pendientes de reportes históricos** | **119** | migradas verificadas a `wontfix-archive.md` | 0 (no bloqueantes para v0.10.0) | **119** (post-lanzamiento / `v1.0.0 GA`) | 🟠 P1–P3 |
| **Phase 49** 🧠 Memory Governance Research Program | **18** | `MGR-16` absorbe en `TEC-16` | 0 (no bloqueantes para v0.10.0) | **18** (`MGR-01..25` post-1.0) | 🟠 P1–P2 |
| **Altas Octubre (Ego / Surface / Repo-Health + 2026-11-08)** | **25** | `FIND-221`, `EGO-14`, `EGO-16`, `DOC-24`, `FIND-655` cerradas | 0 (no bloqueantes para v0.10.0) | **25** (19 Oct + 6 Nov-08, incl. `FIND-656`) | 🟡 P2–P3 |
| **Phase 59** 🧰 Harness v3 — estandarización y gates | **7** | 0 | 0 (no bloqueantes para v0.10.0) | **7** (`H3-02..08` evolutivos) | 🟠/🟡 |
| **DELTA 2026-09-30** 🚀 Residuales activos | **8** | 0 | 0 (no bloqueantes para v0.10.0) | **8** (`MEMG-*`, `DIST-07`) | 🟠 P1–P3 |
| **P28 / GOV-TK / P38 / P53** | **9** | 0 | 0 (no bloqueantes para v0.10.0) | **9** (residuales menores diferidos) | 🟡 P2–P3 |
| **Alta 2026-11-22** 📊 Auditoría 59 Benchmarks + Estándares Industria 2025–2026 | **17** activos | `FIND-662`, `FIND-663` ✅ migradas a `docs/dev/avance/activo/operaciones.md` | 0 (saneamiento doc inmediato cerrado) | **17** (`FIND-664..680` — reparaciones CI/arneses, optimizaciones y nuevos benchmarks `v0.10.x`/`v0.11.0`) | 🟠 P1–🟡 P3 |
| **Alta 2026-11-23** 🛡️ Pre-Release 1-Dic (Scopegrain `VB-*`, Regla 11, Notion, Extracción, Verificación serial) | **16** filas | **6** `✅` migradas a `docs/dev/avance/` (`FIND-686`, `FIND-688`, `FIND-694` → `activo/operaciones.md` · `FIND-690` → `investigaciones.md` · `FIND-692`, `FIND-693` → `activo/bindings.md`) | **5** `🟡 Parcial` (`FIND-681..684`, `FIND-696` — implementadas, verificación en vivo pendiente) + **1** `🆕` (`FIND-695`) | **4** ⏸️/bloqueadas (`FIND-685`, `FIND-687`, `FIND-689`, `FIND-691`) | 🔴 P0–🟡 P2 |
| **Alta 2026-11-23** 🧠 MCP autosuficiente + `vanta-memory` (wiring L0→L3, opciones A y B) | **9** filas | 0 | **9** `🆕` (`MCP-42..44`, `MCP-47..48`, `WIRE-19`, `MEM-71..73` — `MCP-42` es el bug de muerte del proceso y bloquea la verificación del resto) | 0 | 🔴 P0–🟡 P2 |

> **Historial de fases cerradas (P0–P58, Phase 61) y altas previas:** archivado en `docs/dev/avance/historial/backlog-history.md` y `docs/dev/tasks/closed/`.

---

## ✅ Definition of Ready / Done

> **DoR + DoD del proyecto (VantaDB-specific) viven en:** `.opencode/references/definition-of-done.md` — secciones "VantaDB — Definition of Ready" y "VantaDB — Project-specific DoD commands". Referencia única; no duplicar aquí.

---


## 🚀 DELTA 2026-09-30 — Post-campaña F0–F6 (residuales activos)

> **Origen:** cierre de la campaña `2026-09-26-master-roadmap` + reconciliación contra `HEAD`. Las filas ya resueltas o movidas a `Backlog-negocio.md` fueron retiradas.

### P1 — Alto (diferencian la propuesta de valor)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MEMG-03` | — | **Grafo ↔ memoria (L1–L3 como nodos/aristas)** | `src/graph.rs` | 🔴 1-2sem | 🟠 P1 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | (**CAMBIADA · verificado 2026-11-27.** Medición: L1 como aristas VIVO: `git cat-file -t e41fef7d` → commit (2026-10-05) y `rg -n "fn reconcile_lineage_edges" src/sdk/api/memory.rs` → `:187`. El residual "L2/L3 sin linkage (FIND-296)" quedó **cerrado**: ADR-0066 aceptado (`a67a39650`) y `rg -n "fn ensure_lineage_edge" vanta-memory/src/core/ontology/mod.rs` → `:262` (label `derived_from`). `FIND-296` **nunca fue una fila**: `git show 29e9c12f:docs/dev/Backlog.md` → la única mención es esta misma fila (puntero fantasma desde su creación). Citas movidas: `memory_node_id` `src/sdk/serialization/mod.rs:118` (era `:77` al 2026-10-01), `node_id` `src/sdk/types/record.rs:341` (era `:215`). Residual real por ADR-0066 §Relation: L1 batch-flushed sin linkage (D1b), procedencia a nivel mensaje diferida, query de linaje con scope para persona) Qué: conectar la memoria con el grafo: L1–L3 como nodos/aristas reales, para responder "¿quién cambió la fuente de esta decisión y por qué?". · Por qué: hoy memoria y grafo viven separados (se busca, no se razona); es el sustrato de la memoria de proyecto/ingeniería. · Evidencia (verificación HEAD 2026-10-01): `edge_index` + `graph.rs` BFS existen; mapeo determinista ns+key→u128 ya existe (`memory_node_id` `src/sdk/serialization/mod.rs:77`; campo `node_id` `src/sdk/types/record.rs:213-215`); falta la integración L1–L3 como nodos/aristas. | Fuente: research §7 · Notion track PI · Detalle §P1 · Dueño: vanta-arch + vanta-worker · H-006 | — |
| `MEMG-05` | — | **Multi-escritor (CRDT/vector-clock/LWW)** | `src/` | 🔴 2-3sem | 🟠 P1 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | (**VIVA · verificado 2026-11-27.** Medición: `git cat-file -t 12ed4000` → commit (2026-10-05); ADR-0055 `status: accepted`; `rg -n "fn merge_record" src/sdk/api/memory.rs` → `:2319`; `rg -c "fn merge_record" tests/memory_multi_writer.rs` → 11 tests de convergencia; transporte/vector clocks siguen en `FIND-303`, fila presente en HEAD) Qué: resolución de conflictos multi-escritor para sync multi-device (vector clock o LWW declarado). · Por qué: hoy "el que escribe gana" — escrituras paralelas pierden datos silenciosamente. · Evidencia **[actualizada 2026-10-08]**: ADR-0055 aceptado + `Embedded::merge_record` entregado (LWW explícito + detección de conflicto + convergencia determinista 9/9); el resto vive en `FIND-303` (transporte sync, bindings, vector clocks). Esta fila queda como épica padre; el trabajo pendiente se ejecuta vía `FIND-303`. | Fuente: research §2.5 · Detalle §P1 · Dueño: vanta-arch · Master #29 | Ver: `FIND-303`, ADR-0055 |
| `MEMG-09` | — | **Track PI restante (MGR-23/24: grafo decisión→código→test + taxonomía)** | `vantadb-mcp/src/code.rs` | 🔴 2-4sem | 🟠 P1 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | (**CAMBIADA · verificado 2026-11-27.** Medición: slice v0 VIVO: `git cat-file -t 0905e3c5` → commit (2026-10-05), `vantadb-mcp/src/code_index.rs` (60 KB) y tool `code_index` en `:69`; `code_files` sigue sin soporte (`rg -n "not supported" vantadb-mcp/src/code.rs` → `:19`, `:327`). La **spec citada ya no está en el árbol**: `docs/dev/research/mgr-23-24-memoria-proyecto.md` la borró `7114ec20f` (2026-10-24, respaldo en Notion) — se lee con `git show 542b352a0:docs/dev/research/mgr-23-24-memoria-proyecto.md` (§0-§7); v1 sigue en `FIND-299`) Qué: memoria de proyecto/ingeniería: (a) grafo decisión→código→test (commits/issues→soluciones de referencia); (b) taxonomía de lo memorable (mapa, convenciones, ADRs, historia, dependencias, deuda, patrones de fallo). MGR-22 (repo-map/indexación incremental) = FIND-196 ya registrado; (c) [validación externa 2026-09-30] incorporar detalles de industria vs PI-1/2/3: presupuestos de carga (límites tipo Claude Code ~25KB), ranking dependiente de tarea (Aider) y hooks de verificación (OpenHands). · Por qué: el repo como identidad persistente es el caso de uso natural del grafo+memoria; ventana Kuzu. · Evidencia: Notion track PI (hub + PI-1) · `code_*` tools existen (BFS profundidad-1) pero `code_files` NO soportado. | Fuente: Notion track PI · Detalle §P1 · Dueño: vanta-arch + vanta-worker · Notion "Memoria de Proyecto e Ingeniería (track PI)" · FIND-196 | Dep: MGR-22 (FIND-196) |

### P2 — Distribución + DX (H-findings de prueba real)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `DIST-07` | — | **Bundle de backup a unidad externa** | `scripts/git-backup.ps1` | 🟢 1h | 🟡 P2 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Qué: el script de git bundle ya soporta destino externo (`-Dest`, `git-backup.ps1:22`) y advierte same-volume (`:64-66`), pero el default sigue en `$HOME\VantaDB-Backups` (C:, `:14,27`). Gap residual = fijar destino externo/sincronizado como política. · Evidencia: `scripts/git-backup.ps1:14,22,27,64-66` · `RULES.md:175` · deuda registrada en `docs/dev/plans/2026-09-26-master-roadmap.md:1457` (verificación HEAD 2026-10-01). — marcado por sweep sin evidencia, requiere verificación | Fuente: Master #18 · Detalle §P2 · Dueño: vanta-lead | — |
| `DX-09` | — | **H-003: matriz CI Python 3.14 (+ Node 26)** | `.github/workflows/ci-fleet.yml` | 🟢 2-4h | 🟡 P2 | ⏸️ Bloqueada: upstream Python 3.14 / Node 26 | Qué: añadir Python 3.14 y Node 26 a la matriz de CI cuando los wheels de dependencias upstream (`langchain`, `crewai`, etc.) y runners de GitHub Actions soporten establemente ambos runtimes (`vantadb-python` ya compila con `abi3-py311`, compatible hacia adelante con CPython 3.11+). | Fuente: H-003 · Detalle §P2 · Dueño: vanta-lead | Dep: soporte upstream PyPI/Actions |



### P3 — Estratégico

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MEMG-22` | — | **Procedencia multi-fuente por campo (`track_property_source`)** | `src/sdk/types/record.rs` | 🟡 1-2d | 🔵 P3 | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `rg -c "track_property_source" .` → 0 fuera de esta misma fila, `rg -c "property_source" src vanta-memory` → 0, y `src/sdk/types/record.rs` existe (47 865 B). Se conserva la marca 2026-11-22 como contexto: `track_property_source`: 0 ocurrencias en repo (0% implementado; el marcador Parcial venía del sweep sin evidencia)) Qué: trazabilidad de fuente por campo/propiedad (p.ej. "email" de fuente A, "teléfono" de fuente B con linaje separado) sobre metadata v2; extiende MEMG-12 y el modelo W3C PROV. · Por qué: el ámbito 7 lo marca como brecha explícita ("falta track_property_source multi-fuente"); sin esto la procedencia es a nivel registro y se pierde en merges. · Evidencia (2026-09-30): ámbito 7 hub (brechas MGR-12/13 declaradas) · W3C PROV-DM · SCH-02 (campos v2) · MEMG-12. — marcado por sweep sin evidencia, requiere verificación | Fuente: validación externa 2026-09-30 · Detalle §P3 · Dueño: vanta-worker · análisis 2026-09-30 · ámbito 7 · W3C PROV | Dep: MEMG-12 |
| `MEMG-23` | — | **Evaluación "mejora con experiencia" (STATE-Bench-style)** | `evals/` | 🟡 2-3d | 🔵 P3 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Qué: extender el harness VER-08 con una métrica de mejora con experiencia (¿el agente mejora al acumular memoria en tareas repetidas?) estilo STATE-Bench + MemoryAgentBench (test-time learning); declarar la economía (tokens/costo) como criterio de primera clase (ya en pares accuracy+tokens); incluir olvido selectivo (MemoryAgentBench) como métrica adicional (privacidad/Art.17). · Por qué: la métrica de la industria 2026 ya no es "¿recupera?" sino "¿el agente mejora?"; cierra el ángulo test-time learning que los ámbitos no listan. · Evidencia (2026-09-30): STATE-Bench (Microsoft, may-2026) · arXiv 2507.05257 (MemoryAgentBench) · VER-08 ✅ · eRAG (economía). — marcado por sweep sin evidencia, requiere verificación | Fuente: validación externa 2026-09-30 · Detalle §P3 · Dueño: vanta-tuner (+ vanta-research) · análisis 2026-09-30 · VER-08 · STATE-Bench · arXiv 2507.05257 | Dep: VER-08 |

---


## 📥 Alta 2026-10-01 — Análisis externo (42 ítems) + decisiones owner

> Origen: análisis externo de 42 ítems (verificado contra HEAD el 2026-10-01) + decisiones del owner en sesión.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `DIST-18` | 🟢 Baja | **Publicar `vanta-proxy` (post-1.0.0 — congelado hasta entonces)** | `vanta-proxy/Cargo.toml` | 🟢 2-4h | 🟢 Baja | 🟡 Pendiente (2026-11-27: **DESBLOQUEADA** por decision del owner - el proxy se publica en `v0.10.0`, no se espera a 1.0.0) | Decisión owner 2026-10-01 (revisada): el proxy queda congelado y **sin publicar hasta 1.0.0** para no ampliar el área de desarrollo; al llegar 1.0.0 se reanuda el desarrollo y se publica. **Veredicto HEAD 2026-11-27: CAMBIADA - no es trabajo a medias, es un gate de version.** Evidencia: `vanta-proxy/Cargo.toml:7` = `publish = false`; miembro del workspace (`Cargo.toml:797`) fuera de `default-members` (`:805`, `CATEGORY: EXPERIMENTAL` `:812`); version de workspace 0.9.0 (`Cargo.toml:820`); el crate **no existe** en crates.io (`/api/v1/crates/vanta-proxy` devuelve 404, sondeado 2026-11-27). Freeze completo desde `becaa528c` (2026-08-21): nada accionable hasta 1.0.0, y ese dia hara falta autorizacion explicita de publish. Se retira del recuento de parciales. Verificación: docs/dev/tasks/PARCIALES-verificacion-B.md | Origen: decisión owner 2026-10-01 (B1 revisada) | Dep: 1.0.0 |

---

## 📥 Alta 2026-10-07 — Requisitos de Integración Ego (Cognitive OS) + decisiones owner

> Origen: Ego Readiness Plan 2026-10-07 (`Ego/docs/engineering/vantadb-readiness-plan.md` + `Ego/docs/architecture/memoria-vantadb.md`). Tareas de interoperabilidad nativa requeridas para consolidar VantaDB como el sustrato cognitivo in-process de Ego (SOC desktop Electron). IDs verificados repo-wide contra colisiones (`DIST-19..21`, `MEMG-24`).

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

---

## 📥 Alta 2026-10-08 + ampliación 2026-10-15 — Feedback integración real Ego (16 hallazgos VDB-*; 7 → tren 0.9.0)

> Origen: `Ego/docs/VANTADB-FEEDBACK-Y-MEJORAS.md` (2026-10-07 — integración real Ego × VantaDB 0.8.0 + vantadb-node Fjall/NAPI-RS) + verificación contra código VantaDB 2026-10-08. Decisión owner 2026-10-08: los 7 entran en el tren 0.9.0 (minor 0.x admite breaking → EGO-04/05 encajan). Plan: `2026-10-08-ego-feedback-0.9.0.md` (borrado 2026-10-10 con el resto de planes cerrados; filas EGO-* siguen abiertas aquí). Prefijo `EGO-*` nuevo (feedback Ego; registrado en taxonomía `.opencode/AGENTS.md` §Regla anti-proliferación). Workarounds vigentes en Ego: `packages/memory/EgoMemoryAdapter.ts` (cursor omitido, metadata tagged, expansión wildcard manual) + `packages/memory/EgoMemoryLifecycle.ts` (sanitizado de prompt). Ampliación 2026-10-15: +9 filas `EGO-09..17` (triage del resto del doc Ego 2026-10-10: `VDB-INC-02`, `VDB-BUG-04/05/06`, `VDB-INC-03/04`, `VDB-REQ-04/05/07`). Decisión owner 2026-10-15: las 9 entran al tren 0.9.0 junto a las 7 originales.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `MEMG-25` | — | **Semántica formal de `MemoryScope` (scopes multi-nivel para hosts)** | `src/sdk/types/record.rs` · `vanta-memory/` | 🟡 3-5d | 🟠 P1 | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `rg -c "MemoryScope" src/sdk/types vanta-memory` → 0; lo más cercano que existe es `RecallScope` (`vanta-memory/src/core/hooks/auto_recall.rs:288`) y `ScopedPersonaRecord` (`vanta-memory/src/core/profile/profile_sync.rs:75`), que son filtros de recall, no el modelo multi-nivel. Se conserva la marca 2026-11-22 como contexto: `MemoryScope`: 0 ocurrencias en `src/sdk/types/` ni `vanta-memory/` (0% implementado; el marcador Parcial venía del sweep sin evidencia)) Qué: primitivas genéricas de scope (tenant/org/project/principal/agent/session/task + visibility/trust/authority/provenance/validity/retention/owner/writer) sin lógica de Ego dentro; Ego modela su jerarquía User→Org→Project→Sub-Ego→Session→Task encima. Por qué: hoy solo hay namespaces planos; el aislamiento de Sub-Egos vive en el adapter, no en el motor. Diseño: spec-first (campos, defaults, wire) + tipos SDK; sin enforcement (eso es MGR-04/`FIND-301`). — marcado por sweep sin evidencia, requiere verificación | Origen: análisis Ego-readiness 2026-10-08 §14 | Ver: `MEMG-04`, `FIND-301` |
| `MEMG-26` | — | **Semantic Event / Provenance Log (qué pasó, quién, por qué, con qué evidencia)** | `vanta-memory/` · `src/sdk/` | 🟠 1-2sem | 🟠 P1 | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `rg -c "MemoryCaptured" src vanta-memory` → 0, `rg -c "event_id" src vanta-memory` → 0, y `Get-ChildItem vanta-memory/src/core -Directory` → 15 módulos, ninguno es un event log. Se conserva la marca 2026-11-22 como contexto: sin tipos de event log semántico en repo (0% implementado; el marcador Parcial venía del sweep sin evidencia)) Qué: modelo semántico de eventos (MemoryCaptured/Derived/Superseded, DecisionCreated/Approved, TaskCreated/Started/Completed/Failed, ArtifactChanged, SourceObserved, MemoryValidated/Quarantined/Promoted) con event_id/timestamp/actor/project/session/task/source/input_refs/output_refs/decision_refs/causal_parent/confidence/result — capa sobre VantaDB, NO sustituto del WAL (ese responde durabilidad, este responde historia causal). No confundir con `FIND-303` (aquel event-log es transporte de sync). Diseño: spec-first + slice mínimo. — marcado por sweep sin evidencia, requiere verificación | Origen: análisis Ego-readiness 2026-10-08 §15 | Ver: `FIND-303` |
| `EGO-08` | — | **Ego Readiness Baseline v1 (reordena backlog alrededor del contrato Ego)** | `docs/dev/plans/` · `docs/dev/Backlog.md` | 🟢 1d | 🟠 Media | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `git ls-tree --name-only 4b8f72cd -- docs/dev/plans/` → 0 entradas (el directorio no existía en git el 2026-11-22, así que la ausencia de un plan EGO ese día es verificable y vacua; `git ls-tree --name-only 4b8f72cd -- docs/` → 9 entradas, o sea `docs/` sí estaba trackeado desde `354db146d`, 2026-04-03); `Get-ChildItem docs/dev/plans -Filter *.md` → 3 planes hoy, ninguno baseline EGO. Se conserva la marca 2026-11-22 como contexto: sin plan/baseline EGO en `docs/dev/plans/` (0% implementado; el marcador Parcial venía del sweep sin evidencia)) Qué: baseline que reordena el backlog por Fases A–G del análisis (soberanía del dato → fachada → project memory → trust → lifecycle → evaluation → expansión) en vez de fases históricas del repo; fija el contrato Ego↔VantaDB emergente del develop estabilizado (no del 0.8.0 publicado). Incluye matriz fase→filas que la cubren + huecos declarados (`MEMG-25`/`26`, `FIND-320`). — marcado por sweep sin evidencia, requiere verificación | Origen: análisis Ego-readiness 2026-10-08 §24/§27 | Ver: `docs/dev/plans/2026-10-08-ego-feedback-0.9.0.md` (alta `16fe0c0b0` 2026-10-08, borrado `4e831d3e1` 2026-10-10; el plan existió, ya no está en el árbol) |
| `EGO-10` | 🟡 Media | **Metadatos anidados: `VantaValue::Map/Array` recursivo** | `src/sdk/types.rs` · `vantadb/native/src/sdk/types.rs` | 🟠 2-3d | 🟠 Media | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `rg -n "pub enum Value" src/sdk/types.rs` → `:124`, con 11 variantes (String/Int/Float/Bool/DateTime/ListString/ListInt/ListFloat/ListBool/ListDateTime/Null) y `rg -c "Array(" src/sdk/types.rs` → 0 y `rg -c "Map(String" src/sdk/types.rs` → 0: no hay variante recursiva. Se conserva la marca 2026-11-22 como contexto: `Value` (`src/sdk/types.rs:124`) sin variantes `Map`/`Array`/`Json` recursivas (0% implementado; el marcador Parcial venía del sweep sin evidencia)) `VantaValue` solo modela primitivos + arrays planos → `put` con `preconditions: [{name, satisfied}]` falla con `expected primitive or string value`; Ego aplana con `JSON.stringify` + `JSON.parse` defensivo. Acción: variantes `Map(HashMap<String, VantaValue>)` + `Array(Vec<VantaValue>)` (o `Json(serde_json::Value)`) con serialización transparente JS↔Rust. `EGO-05` cubre solo el escalar plano, no esto. — marcado por sweep sin evidencia, requiere verificación | Origen: Ego `VDB-BUG-04` (2026-10-10) · Ver: `EGO-05` (escalar plano) | — |
| `EGO-13` | 🟠 Media | **Ingesta zero-copy: `Float32Array` / `PyBuffer` → `&[f32]`** | `vantadb/native/src/` · `vantadb-python/` (el path `vantadb-py/` no existe) | 🔴 1-2sem | 🟠 Media | 🟡 Parcial | (**VIVA · verificado 2026-11-27.** Medición: `rg -c "Float32Array" vantadb/native/src` → 0; `rg -n "fn get_f32_vec" vantadb/native/src/lib.rs` → `:1929`; `rg -n "PyBuffer" vantadb-python/src/lib.rs` → `:988` y `as_slice(py)` `:1008`; `rg -n "pyo3" vantadb-python/Cargo.toml` → `:15` sin feature `numpy`; `git cat-file -e HEAD:docs/dev/tasks/EGO-03.md` → exit 128, la cita sigue purgada) Vectores vía serde genérico → presión GC V8 + CPU en ingestas masivas/concurrentes. Accion: **solo la mitad napi** - `Float32Array`/`Either<Value, Float32Array>` en `put`/`put_batch`/`search`/`graphrag`, mas el bench de binding before/after (Regla 9). La parte PyO3 **esta de mas**: Python ya usa el buffer protocol (`PyBuffer::<f32>::get` en `vantadb-python/src/lib.rs:988`, `buf.as_slice(py)` en `:1008`; vista en `types.rs:19-38`; `convert.rs:198,213`) y `vantadb-python/Cargo.toml:15` no habilita la feature `numpy` de pyo3, asi que `PyReadonlyArray1` no es la via instalada. No confundir con `PERF-09` (cold-start). **Veredicto HEAD 2026-11-27: PARCIAL-REAL** - pendiente medido en `get_f32_vec` (`vantadb/native/src/lib.rs:1929-1960`: recorre `Value::Array` con `as_f64()` + validacion de finitud; 0 ocurrencias de `Float32Array` en `vantadb/native/src`). **ESTADO 2026-11-29 (mitad napi ENTREGADA, medido):** `put(record, vector?: Float32Array)`, `putBatch(records, vectors?: Float32Array[])`, `search(request, abort?, query_vector?: Float32Array)` y `graphragSearch` con `Either<number[], Float32Array>` (rama tipada cero-copia); todo aditivo, `record.vector: number[]` sigue igual. Bench A/B en el mismo binario (`vantadb/native/bench/bench-typed-vectors.mjs`): **384d** `put_batch` 128.18 -> 125.96 ms p50 (-1.7%, ruido) y `search` 2.35 -> 2.36 ms (+0.4%); **1536d** `put_batch` 195.05 -> 178.49 ms (-8.5%, n=8 lotes) y `search` 3.38 -> 3.19 ms (-5.6%, n=200). Lectura: el borde **no** es el cuello a 384d y **si** pesa con vectores anchos. `npm test` 89/89 (eran 82). Queda: (1) **medir la presion de GC** (asignacion transitoria, no latencia) - la premisa de la fila sigue sin confirmar; (2) migrar los objetos de entrada a `#[napi(object)]` con el vector como `Either` en el campo (mismo cero-copia sin segundo argumento, reescribe la superficie y toca 89 tests); (3) la mitad **PyO3**, fuera por decision del owner (Python ya usa el buffer protocol). Verificacion: docs/dev/tasks/PARCIALES-verificacion-A.md | Origen: Ego `VDB-REQ-04` (2026-10-10) | — |

---

## 📥 Alta 2026-10-08 — Higiene repo-health (análisis arquitectura)

> Origen: análisis repo-health 2026-10-08 (verificado contra `develop` `a64d6992`: 268 archivos en `src/`, 40 workflows vs 28 declarados, plan maestro 3105 líneas, ~1900 archivos en `docs/`, `ARCHITECTURE.md` en v0.6.1). Nada aquí toca el core ni el proceso: son gaps mecánicos puntuales. Lo estructural (split del core, poda de eras, dieta de ceremonia) queda diferido a post-1.0 por decisión pendiente del owner — ver dictamen en sesión.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-1107` | 🟡 Media | **593C: EncryptionContext tipado para la tabla global de claves del registry** | `src/crypto.rs:365-376` · `src/crypto/registry.rs` | 🟠 1-2sem | 🟡 Media | 🆕 Pendiente | Salido de FIND-593: la tabla global `path->Option<Arc<clave>>` existe con purga RAII pero sin contexto tipado; el refactor toca los 4 write paths. **Medición:** `rg -n 'EncryptionContext' src/` -> 0 (2026-12-18). | Origen: FIND-593 | - |
| `FIND-1106` | 🟡 Media | **593B: decisiones de cifrado diferidas (variant de error, retiro de API publica, bench W7)** | `src/crypto.rs` · `src/error.rs` · `src/crypto/registry.rs` | 🟡 1-2d | 🟡 Media | 🟢 Nuevo gate D | Salido de FIND-593 (2cf7f2a33): #3 `EncryptionUnsupported` solo se construye en tests (contrato de error a decidir), #6 API deprecada aun `pub` hasta la ola VantaFile, #8 fsync x4 artefactos sin bench de cold start. **Medición:** `(rg -n 'EncryptionUnsupported' src/).Count` -> solo tests (2026-12-18). | Origen: FIND-593 | Gate D |
| `FIND-324` | — | **Poda documental: eras históricas y retención en `docs/` (~1900 archivos)** | `docs/` | 🟡 3-5d | 🔵 Futuro | 🔮 Futuro: post-1.0 (ventana de consolidación) | `docs/` (25 MiB vs 4.3 MiB de `src/`) acumula planes archivados, research, snapshots y auditorías sin regla de retención. Acción cuando dispare el trigger: regla de retención por tipo + poda/archivo mecánico. No ejecutar antes del release (riesgo sin retorno inmediato). | Origen: análisis repo-health 2026-10-08 §11 | — |

---

## 📥 Alta 2026-10-08 — Surface Reduction & Consolidation (campaña 1.0)

> Origen: análisis surface-reduction 2026-10-08 (verificado contra `develop`: `vanta-proxy` miembro del workspace fuera de `default-members` + `DIST-18` freeze publish hasta 1.0; `vantadb@0.8.0` depende de `vantadb-wasm` + devDep `vantadb-node@0.7.0` nunca publicado; 4/7 adapters ya publicados en PyPI con nombres inmutables; maquinaria de paridad existente — `public-api.txt`, `openapi_yaml_parity.rs`, `version_coherence.rs`, `sdk_serialization.rs`). IDs propuestos con colisión renombrados: `CI-01`→`CI-08`, `DOC-01`→`DOC-22`, `DOC-02`→`DOC-23`, `REL-01`→`REL-03`, `PY-01`→`PY-04`, `CORE-01`→`CORE-03` (todos verificados libres repo-wide). Regla de campaña: lo que renombra/mueve paquetes publicados viaja post-1.0; lo que es manifiesto/mapa/gate puede ir ya (no rompe nada).

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `PROXY-01` | — | **Freeze definitivo de `vanta-proxy` + sacar del producto activo** | `Cargo.toml` (workspace) · `.github/workflows/` · `docs/index.md` | 🟡 1-2d | 🟠 P1 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Hoy: miembro del workspace fuera de `default-members` (EXPERIMENTAL) + `DIST-18` congela publish hasta 1.0. Acción: sacarlo del workspace/CI/matrices/docs activas a `attic/` (o repo separado si es autónomo) con README FROZEN; releer `DIST-18` (¿attic ya cumple el freeze o requiere decisión?). No publicar, no borrar historia. — marcado por sweep sin evidencia, requiere verificación | Origen: análisis surface 2026-10-08 §5 | Ver: `DIST-18` |
| `CORE-03` | — | **Evaluación de partición futura del core `vantadb`** | `src/` (268 archivos; `config.rs` 99KB, `sdk/api/memory.rs` 111KB) | 🟡 3-5d (solo evaluación) | 🟠 P1 | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `Get-ChildItem docs/dev/architecture/adr -Filter *.md` → 69 ADRs; `rg -il "partici" docs/dev/architecture/adr` → 2 (ADR-0055:61 y ADR-0057:233, prosa ajena: "no participa" / "participates"), ninguno es de partición del core; `rg -c "CORE-03" docs/dev/architecture` → 0. Se conserva la marca 2026-11-22 como contexto: sin ADR de partición del core en `docs/dev/architecture/adr/` (evaluación no realizada; el marcador Parcial venía del sweep sin evidencia)) Solo evaluación + ADR (NO mover código pre-1.0): contratos de dominio estables, módulos internos chicos, superficies de cambio/compilación. Propuesta original `CORE-01` (ID en nota dedup tomado). Trigger de ejecución: post-1.0. — marcado por sweep sin evidencia, requiere verificación | Origen: análisis surface 2026-10-08 §2 | — |

---

## Phase 6: 🚀 Launch Campaign

> Todo lo necesario para el Show HN y marketing de lanzamiento.

### 👤 Tareas Humanas (no-delegables a agentes)

> Requieren identidad legal, pago, o acceso manual a dashboards externos. `owner: human`. No ingresan al flujo de agentes. (Sección creada 2026-08-05.) **Split RES-15-C 2026-09-03:** las filas puramente humanas (legal/trademark, publicación Reddit, cloud/pitch/case-study) viven ahora en [`docs/dev/Backlog-negocio.md`](Backlog-negocio.md); aquí quedan las que tienen lado código verificado (MKT-20 (ex MKT-18f)/i).

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MKT-21` | — | **AnythingLLM ↔ VantaDB (re-escalado 2026-09-03)** | upstream: `server/.env.example` | ⚪ upstream | 🟡 Baja | ⏸️ Bloqueada: feature-request upstream (humano) | Compose demo Ollama+VantaDB shipped (`abb6594c`, ver `docs/dev/avance/activo/operaciones.md`). AnythingLLM no soporta VantaDB como vector backend (evidencia: master de Mintplex-Labs/anything-llm — `VECTOR_DB` acepta lancedb/chroma/pgvector/qdrant/pinecone/astra/weaviate/milvus/zilliz/chromacloud). Requiere feature-request upstream, no glue local. | Origen: P6 · Dueño: owner · renombrado de `MKT-18i` 2026-10-01 (compatibilidad con el buscador de tareas) | — |
| `MKT-19` | — | **`awesome-vantadb` (lista curada)** | — | 🟢 1d | 🟡 Baja | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Canal de descubrimiento estándar OSS; 0 matches en repo/backlog (auditoría OLD). Contenido: SDKs, adapters, demos, benchmarks, comparativas. — marcado por sweep sin evidencia, requiere verificación | Origen: auditoría OLD 2026-09-30 | — |

---

## Phase 9: 📚 Old Docs Rescue — Reference Catalog

> Recuperado de `VANTADB DOC OLD` (~280 archivos .md analizados vía 21 sub-agentes).

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `OLD-01` | — | **PGWire (PostgreSQL wire protocol)** | — | 🟠 2-3 sem | 🔵 Futuro | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Compatibilidad con psql, pgAdmin, ecosistema PG. — marcado por sweep sin evidencia, requiere verificación | Origen: P9 Old Docs Rescue (referencia) | — |

---


## Hallazgos pendientes de reportes

Hallazgos >= medium derivados de reportes de auditoría. Fuente: `Notion/Reviews 2026/audit-full-20260812-231204.md` (2026-08-12).

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `FIND-122` | 🟡 Media | **Router determinista de retrieval por tipo de query (version honesta de 'MoE para VantaDB')** | `src/search_profile.rs`, `src/planner.rs`, `src/physical_plan/scan.rs`, `src/api/scores.rs`, `skills/vantadb-mcp/references/recall-policy.md` | 🟡 | 🟡 Media | 🟡 Pendiente (contrato corregido) | MoE neuronal NO aplica: sin entrenamiento ni serving LLM local. (R1 web) DeepSeek-V3 (671B/37B activos, auxiliary-loss-free), Mixtral 8x7B (top-2), Expert-Choice routing; (R2 codigo, **cita corregida**) la fusion BM25+HNSW+RRF NO vive en `src/index/search/layer.rs` - ese archivo es el beam-search de HNSW desde el primer dia y `git log -S bm25` sobre el devuelve vacio. Vive en `src/planner.rs`, `src/physical_plan/scan.rs` y `src/search_profile.rs` (`RRF_K`, `CANDIDATE_MULTIPLIER`, `MIN/MAX_CANDIDATE_BUDGET` en `:20-30`); `src/api/scores.rs` si era correcta (`rrf_contribution:17`). recall-policy FIND-103 + traductor temporal; (analisis) routing keyword/vector/grafo/temporal + seleccion provider/runner por idioma/fuente; (propuesta) reglas + search_profile primero - **ya shipped**: `SearchProfileMode { Keyword, Vector, Hybrid }` (`src/search_profile.rs:35-43`) + `SearchProfileConfig` (`:50`) con `dense/lexical/sparse_weight` (`:73,80,87`); lo que falta es el **router automatico**, no el storage, gating aprendido SOLO con harness; (plan) diseno + tests; (impl) CONDICIONAL con Gate V: solo tras EXE-02 (harness LoCoMo) con recall@k/latencia sin regresion — hacer 'MoE' sin metricas seria arquitectura sin termometro. **Veredicto HEAD 2026-11-27: CAMBIADA** - el storage hibrido existe y `search_profile` es hoy una perilla explicita por request; lo que falta es el routing automatico (elegir keyword/vector/grafo/temporal y provider/runner por idioma/fuente sin que el caller pase `mode`). Sigue gateado por `EXE-02` (harness LoCoMo), que **ya no esta en el Backlog**: verificar su estado antes de implementar. Verificación: docs/dev/tasks/PARCIALES-verificacion-A.md | Origen: analisis integral 2026-09-18 (puntos 6/11) | Dep: EXE-02 (OBLIGATORIA pre-impl), MGR-19 |
| `FIND-166` | 🟢 Baja | **Deriva de prosa post-HARD-07 en superficies del harness fuera del scope declarado** | `.opencode/task-system/C0-unified.md`, `.opencode/task-system/prompts/recitation-template.md`, `.opencode/task-system/prompts/iter-loop-tools.md` | 🟢 | 🟢 Baja | 🆕 Pendiente | (a) `C0-unified.md:49` muestra `REVIEW → ACCEPT (review pasa → aceptar)` sin citar la mecanización (el `.mjs` ya la cita; parity-check no compara texto de guardas); (b) `recitation-template.md` declara "6 claves MCP" y su tabla no incluye `review` (condicional a completed); (c) `iter-loop-tools.md:335` re-anclar o retirar (la línea actual no referencia HARD-07). Contrato: cada superficie sincronizada (o decisión registrada); `rg "validateReviewAccept\|MECANIZADO" C0-unified.md` ≥1 y template con `review`. | Origen: HARD-07 Gate H (vanta-harness ronda 1, H-2/H-3) + P2-01 (nit 1) | — |
| `FIND-207` | 🟡 Media | **mem0 native (extracción LLM, `gpt-4o-mini` pinneado) pendiente de keys/budget del owner** | `evals/runners/adapters.py` | 🟡 | 🟡 Media | 🆕 Pendiente | ((owner)) el adapter ya lo soporta (`--mem0-mode native`). | Origen: VER-09 | — |
| `FIND-217` | 🟢 Baja | **Incident response: residual (DR runbook ya cubre severidades/escalación/post-mortem)** | `docs/user/operations/DISASTER_RECOVERY_RUNBOOK.md` | 🟢 1h | 🟢 Nice-to-have | 🆕 Pendiente | El runbook IR existe y cubre severidades (§1), escalación con contactos (§7) y post-incident (§5) — el hallazgo del audit 2026-07 quedó mayormente stale. Residual: enlazarlo desde README/SECURITY + verificar policy de divulgación real de `SECURITY.md`. | Origen: auditoría PDFs OLD 2026-09-30 (MED-18) · verificación HEAD | — |
| `FIND-255` | 🟡 Media | **Port wasm de la capa cognitiva (`vanta-memory`): 6 gaps verificados — hoy no compila para wasm32 ni corre capture/recall sin port** | `vanta-memory/Cargo.toml`, `vanta-memory/src/utils/managed_timer.rs:26`, `vanta-memory/src/core/conversation/l0_recorder.rs:402`, `vanta-memory/src/offload/reclaimer.rs:63`, `vanta-memory/src/core/record/lifecycle.rs:125`, `vanta-memory/src/adapters/standalone/llm_runner.rs:127` | 🟠 3-5d | 🟡 P2 | 🆕 Pendiente | Detectado por DIST-03 (2026-10-04, evaluación de viabilidad wasm para TS/WASM). Gaps verificados: (1) `cargo check -p vanta-memory --target wasm32-unknown-unknown` falla (`getrandom` wasm_js) — compila solo forzando la unificación `vantadb/wasm` → falta feature `wasm` propia; (2) `SystemTime::now()` crudo en 4 sitios de producción (capture/L0 incluido) **paniquea** en wasm32 (web-time docs) → port a `web-time`; (3) `std::fs` en seed/ingest-config siempre retorna error en wasm32 (rustc docs; precedente FIND-79) → gating; (4) `llm-driver` no compila en wasm (`E0433` reqwest::blocking, `llm_runner.rs:127`); (5) `embeddings` no compila (`E0432` en core `src/llm.rs:22`) → wasm sería LLM-free/keyword-only; (6) size: ~28k LOC al artefacto npm (~670KB gz). Requiere además trigger + re-run de Gate P (D42/D43) antes de exponer. Gap list + citas: `docs/dev/tasks/DIST-03.md` §Investigation Notes. **VIVA HEAD 2026-11-27.** Medición: `rg -n "SystemTime::now" vanta-memory/src` → 5 sitios crudos (`l0_recorder.rs:608`, `lifecycle.rs:287`, `reclaimer.rs:63`, `managed_timer.rs:26`, `spill.rs:173`), `rg -c web_time vanta-memory/src` → 0 y `rg -n wasm vanta-memory/Cargo.toml` → sin feature `wasm`. Las líneas `:402`/`:125` de la cita original envejecieron. | Origen: DIST-03 (master-plan 0.9.0) | — |
| `FIND-272` | 🟡 Media | **Smoke-test instalador NSIS+MSI en VM Windows limpia — pendiente (checklist ejecutable listo)** | `docs/dev/desktop/INSTALLER_SMOKE_CHECKLIST.md` · `desktop/src-tauri/target/release/bundle/*` | 🟡 2-4h | 🟡 P2 | 🆕 Pendiente | Detectado en el cierre de DESKTOP-41 (2026-10-04): stop condition del plan — este entorno no tiene VM limpia (Hyper-V no enumerable sin elevación: `Get-VM` → permiso denegado; sin ISOs/alternativas; shell sin elevación) → entregado checklist + evidencia parcial estática (build 6m46s con hashes; `vanta://` registrado en ambos instaladores; sidecars incluidos; WebView2 bootstrapper embebido — detalle en el checklist). Acción: ejecutar el checklist en una VM Windows limpia (owner-assisted), adjuntar la evidencia y registrar el resultado en `docs/dev/avance/activo/desktop.md`; hallazgos del run → nuevos `FIND-*` con repro. | Origen: DESKTOP-41 (master-plan 0.9.0) · Step 3 DESKTOP-24 | — |
| `FIND-280` | 🟡 Media | **Semántica v2 dream-promote restante: `derived`+parents (MGR-12 §3.4/V1) y T1b quarantine (`derived_promotion`) no expresables con los contratos actuales** | `vanta-memory/src/core/dream/mod.rs:869` (`promote_dream_run`) · `src/sdk/api/memory.rs:485-498` (`MemoryInput.quarantine` hardcodea `explicit_write`/`system:put`) · `vanta-memory/src/seed/md_import.rs:344` (`import_records(_, false)` fijo) | 🟠 3-5d | 🟡 P2 | 🆕 Pendiente | Detectado por MEMG-12 (2026-10-05, stop 1.5sem): (a) la promoción dream debería escribir `confidence_class: Derived` + `derived_from` (MGR-12 §3.4, V1) pero `Dreamer::consolidate` devuelve `Vec<MemoryRecord>` sin parent linkage (heuristicarlo violaría V1/V4); (b) T1b (MGR-13 §3.2) exige `quarantine=true` con `reason=derived_promotion` + `by=system:dream_promote` y gate default ON configurable — `MemoryInput.quarantine: bool` no expresa reason/by; (c) T1c: la opción `quarantine` del import no está plumbed en el seed de memoria. Requiere extender `MemoryInput` (reason/by) + contrato del `Dreamer` (parents) + config del gate → símbolos públicos nuevos (Gate D). | Origen: MEMG-12 (master-plan 0.9.0, Task 40) · §Spec #5/#6 2026-10-05 | MGR-12 · MGR-13 · FIND-188 |
| `FIND-298` | 🟡 Media | **MGR-25 restante: ingestores html/pdf/docx fuera del corte (txt/json/csv entregados e2e)** | `src/wiki/ingestors.rs` | 🟠 1-2sem | 🟠 Media | 🆕 Pendiente | Detectado por MEMG-08 (2026-10-05, stop condition del plan L1503: "2sem sin los 5 formatos → entregar trait + txt/json/csv end-to-end + FIND de html/pdf/docx"): el trait `Ingestor` + registry `default_ingestors()` + pipeline `scan_ingestable_sources` quedaron entregados con txt/json/csv; html (`html2text` + URL/título), pdf (`pdf-extract`, páginas como chunks) y docx (parser pesado) NO entraron — requieren deps nuevas cuya sanción vive en la spec Notion de MGR-25 (no verificable en el run; pre-mortem 1 del plan: "deps solo si la spec las sanciona"). Acción propuesta: triage de deps por formato (html→`html2text`, pdf→`pdf-extract`) + `impl Ingestor` por formato registrados en `default_ingestors()` + tests por formato (pdf: `page` real en proveniencia, `chunk` por página). | Origen: MEMG-08 (master-plan 0.9.0, Task 52) · stop L1503 2026-10-05 | MGR-25 |
| `FIND-301` | 🟠 Media | **MGR-04 restante: enforcement RBAC por acción (roles configurables + `NamespaceDelete`) + trust en retrieval HTTP + promoción curada** | `src/rbac.rs:17-27` · `src/server/middleware.rs:243-251` · `src/server/router.rs:141-159` · `src/config.rs:260-270` (`RbacCfg.roles`) | 🟠 1-2sem | 🟠 Media | 🆕 Pendiente | Detectado por MEMG-10 (2026-10-05, stop del plan Task 54 L1559: "1mes sin contrato → spec + clase mínima (trusted/tainted + gate de inyección) + FIND del RBAC por acción restante"): entregados spec MGR-04 (`git show 7114ec20f^:docs/dev/research/mgr-04-policy-engine.md`) + trust gate trusted/tainted end-to-end en las 4 superficies VER-04 (proxy/MCP, knobs opt-in) + audit de denials RBAC por acción (`auth_rbac`, tests read/write/delete). Quedan: (a) enforcement por acción — `Permission::NamespaceDelete` + separación estricta delete≠write opt-in (hoy DELETE mapea a `AccessMode::Write`, `middleware.rs:243-251`); (b) roles namespace-scoped configurables (hoy solo admin/reader/writer hardcoded en `router.rs:141-159`; `NamespaceRead/Write` no registrables desde `RbacCfg`) — **MEMG-04 (2026-10-05) entregó el registro mínimo programático (`RbacCfg.roles` read/write); quedan env/TOML + acciones estrictas**; (c) trust aplicado al retrieval HTTP explícito (search/list — es la vía de revisión hoy; requiere store de clasificación core + decisión de wire); (d) promoción curada trusted con linaje (alineada con MGR-12/SCH-01) + split de razón `deny=<acl\|trust>`; (e) superficie no gobernada `pipeline_worker` L3 (`run_context_assembly` → `perform_auto_recall` allow-all → `context/<session>/__assembled`, default on, scheduler 60s — review P2-01 R1): dotar al worker de policy (global/por sesión) o declarar el límite. Acción propuesta: slices — (a)+(b) juntos (modelo de acciones + `RbacCfg` extendido aditivo/opt-in + **ADR** por cambio de semántica de auth), luego (c), (d), (e). Medición: `rg -n "strict per-action separation is FIND-301" src/server/middleware.rs` -> `:244` y `rg -n "NamespaceRead\|NamespaceWrite" src/server/router.rs` -> `:152`, `:158` (2026-11-30). | Origen: MEMG-10 (master-plan 0.9.0, Task 54) · stop L1559 2026-10-05 | MGR-04 |
| `FIND-302` | 🟡 Media | **MEMG-17 restante: integrar el DEK registry al write path L1 (erasure de memorias L1 end-to-end) + recibos de rollback + firma de recibos** | `vanta-memory/src/core/record/l1_writer.rs` · `vanta-memory/src/utils/erasure.rs` | 🟠 1-2sem | 🟡 P2 | 🆕 Pendiente | Detectado por MEMG-17 (2026-10-05, scope declarado de las 3 piezas): entregados rollback semántico (versión append-only + snapshot con linaje/declaración FIND-287), erasure criptográfica (registry de DEK random por scope, wrapped con el master `Cipher`, destrucción + tombstone) y recibo verificable de erasure (contrato VER-02, no claim-driven, sin firma). Queda fuera del corte declarado: (a) sellar los payloads L1 con envelopes por scope/registro en el write path (`write_memory`/`put_record`) para que la erasure cubra memorias L1 reales, no solo blobs sellados vía `seal` (blobs caller-held); (b) recibos de rollback (atadura criptográfica del linaje — el contrato L1585 no los exige; `RollbackReport` cubre el linaje semántico); (c) firma ML-DSA-65 de recibos — no sancionada por spec en el run, delegada a vanta-audit (VER-01 §Diseño). | Origen: MEMG-17 (master-plan 0.9.0, Task 55) · scope declarado 2026-10-05 | MEMG-13 · VER-02 |

| `FIND-303` | 🟡 Media | **MEMG-05 restante: transporte sync event-log + bindings de `merge_record` + vector-clock/CRDT-lite** | `src/sdk/merge.rs` · `src/sdk/api/memory.rs` (`merge_record`) · `src/wal_shipping.rs` | 🔴 2-3sem | 🟠 Media | 🆕 Pendiente | Detectado por MEMG-05 (2026-10-05, stop del plan Task 57 L1648: "2-3sem sin contrato → estrategia declarada + implementación mínima en el escenario único fijado + FIND del resto (réplicas/CRDT)"): entregados ADR-0055 (escenario federación + estrategia + límites + upgrade) + `Embedded::merge_record` (LWW explícito `(updated_at_ms, contenido canónico)` + detección de conflicto + `merge_lock` + tests de convergencia determinista, 9/9) en el core SDK. Quedan: (a) **transporte de sync** device↔device (event-log) que lleve los registros a la ruta de merge — `wal_shipping` sigue siendo replicación unidireccional sin merge; (b) **bindings** de `merge_record` (MCP/HTTP/Python/WASM/TS) para que la federación no sea solo Rust; (c) upgrade **vector clocks** (detectar concurrencia causal real + corregir skew de relojes de pared) → CRDT-lite field-level sobre update operations (strategy:412); (d) persistencia de conflictos (conflict log/cuarentena del perdedor) si el producto la quiere; (e) `merge_record` batch si un transporte lo pide. Acción propuesta: slice por consumidor (transporte primero, bindings con él). | Origen: MEMG-05 (master-plan 0.9.0, Task 57) · stop L1648 2026-10-05 | MEMG-05 |
| `FIND-304` | 🟠 Media | **MEMG-04 restante: provisioning N>2 credenciales tenant (L1/L3) + cuota en superficies restantes + roles por env/TOML** | `src/server/middleware.rs` (`auth_middleware` — L1 acepta solo api_key+alt) · `src/config.rs` (`RbacCfg.roles`) · `src/sdk/api/memory.rs` (`check_namespace_quota`) · `vantadb-wasm` OPFS · `vanta-memory` L1 (`write_memory`) | 🟠 1-2sem | 🟠 Media | 🆕 Pendiente | Detectado por MEMG-04 (2026-10-05, corte declarado del run — contrato L1617): entregados enforcement por tenant (superficies body-declared en middleware + roles ns-scoped desde `RbacCfg.roles`) + cuota de records por namespace (opt-in `Config.max_records_per_namespace` en `put`/`put_batch`/`put_record_exact`, error explícito + audit) + boundary billing registrado + tests de no-cruce 2 tenants por superficie (11) + cuota (8). Quedan fuera del corte: (a) **provisioning N>2 credenciales** — L1 acepta solo primaria+alt (el `token_role_map` ya soporta N tokens): extender L1 (aceptar tokens mapeados con ct-compare) o cablear L3 (`PermissionChecker`, objeto de MEMG-16) — requiere review de seguridad/ADR; (b) cuota en superficies restantes: **bulk import `.vdbdump` (`bulk_import_stream` inserta con `engine.insert` directo — exento del check Y del contador `doc_count`, que queda subvaluado; detectado por review P2-01 C/R1)**, wasm OPFS write path y vanta-memory L1 (`write_memory`), rollback/restore (la cuota core cubre SDK Rust/Python/Node/WASM-over-`Embedded`); (c) roles por env/TOML (hoy programático, igual que `token_role_map`). Acción propuesta: (a) con review de seguridad; (b) cuando una superficie gane tráfico multi-tenant; (c) si un operador lo pide. | Origen: MEMG-04 (master-plan 0.9.0, Task 56) · corte declarado 2026-10-05 | MEMG-16 (L3) |
| `FIND-305` | 🟡 Media | **MEMG-16 restante: exposición server/MCP de sharing + recall de vanta-memory filtrado por grant + cascada multi-agente (EXE-07)** | `src/sdk/api/sharing.rs` · `src/server/state.rs:294-311` · `src/server/middleware.rs:178-180` · `vanta-memory/src/core/hooks/auto_recall.rs:652-657` · `docs/dev/Backlog.md:856` (EXE-07) | 🟠 1-2sem | 🟠 Media | 🆕 Pendiente | Detectado por MEMG-16 (2026-10-05, stop del plan Task 58 L1676: "1-2sem sin contrato → scopes + grants + revoke mínimo sobre el checker existente + doc del modelo + FIND (propagación/EXE-07)"): entregados la superficie SDK (`Embedded::{share_asset, add_team_member, revoke_team_member, grant_access, revoke_access, check_access, get_shared, put_shared}` reutilizando el `PermissionChecker`/ACL existente) + semántica de revocación (acceso futuro, nunca purga) + doc del modelo (`docs/api/SHARING.md`). Quedan: (a) **exposición server/MCP** — el server ya resuelve el principal (`AuthIdentity`, `state.rs:294-311`) y declara la intención de autorizar con `PermissionChecker` (`middleware.rs:178-180`); cablear `check_access` a los handlers de records/search (403 sobre `PermDecision`) + endpoints de gestión con gate RBAC del management plane; (b) **recall filtrado por grant** — `read_scoped_records` (auto_recall) filtra por label `team_id`/`agent_id` (D22) sin consultar ACL: consumir `check_access` por asset antes de inyectar (opt-in); (c) **cascada multi-agente EXE-07 (P50)** — containment mínimo propio entregado = revocación inmediata (membership/ACL) + frontera declarada (SHARING.md §Containment); la cascada completa sigue en EXE-07. Acción propuesta: (a) slice server primero, luego (b) en vanta-memory, (c) con EXE-07. | Origen: MEMG-16 (master-plan 0.9.0, Task 58) · stop L1676 2026-10-05 | EXE-07 · MEMG-04 (L3) |
| `FIND-314` | 🟢 Baja | **BENCH-02 restante: competidor pgvector no medido (Docker ausente en el entorno dev)** | `benchmarks/beir_recall_bench.py` · `benchmarks/competitive_bench.py` (`--engines`) | 🟢 2-4h | 🟢 Nice-to-have | 🆕 Pendiente | Detectado por BENCH-02 (2026-10-06, pre-mortem #1 de DISCOVERY): el contrato pedía "pgvector **o** sqlite-vec" y sqlite-vec fue el competidor viable (pip, embebido, sin servidor); pgvector requiere servidor PostgreSQL + extensión y Docker no está instalado en la máquina dev (`docker: NOT AVAILABLE`, verificado) — la instalación nativa queda fuera de la filosofía no-docker del harness. Acción propuesta: cuando el entorno tenga Docker/PG, añadir engine `pgvector` (container `pgvector/pgvector`) al registry — sirve a `competitive_bench.py` (velocidad) y a `beir_recall_bench.py` (calidad); documentar comando y rerun de §21. | Origen: BENCH-02 (master-plan 0.9.0, Task 67) · DISCOVERY 2026-10-06 | — |
| `FIND-330` | 🟢 Baja | **Cleanup post-publish adapters: quitar "Not on PyPI" de 7 READMEs + FRAMEWORKS.md, verificar TP ×7, rotar token PyPI** | `integrations/*/README.md:7` · `docs/user/FRAMEWORKS.md` | 🟢 1-2h | 🟡 P2 | 🆕 Pendiente | Los 7 adapters v0.5.0 están live; los avisos quedaron stale. El token PyPI quedó expuesto en el chat → revocar tras configurar TP. TP pendientes: letta, llamaindex, mem0. | Origen: ventana publish 2026-10-08 | — |
| `FIND-332` | 🟡 Media | **Bootstrap `vanta-memory` en crates.io post-0.9.0 (spec → primer publish → TP → quitar hold)** | `vanta-memory/Cargo.toml` · `release-plz.toml` | 🟡 1d | 🟠 P1 | ⏸️ Diferido (owner 2026-12-07) | No puede publicarse antes de `vantadb` 0.9.0 (usa `Embedded::reinforce`, post-0.8.0). Plan documentado en `release-plz.toml` (DIST-01); falta la ejecución. | Origen: ventana publish 2026-10-08 | DIST-01 |
| `FIND-333` | 🟡 Media | **Ventana de release de providers (`providers-v*`, 12 wheels — nunca corrida)** | `providers/` · `.github/workflows/release-providers.yml` | 🟡 1-2d | 🟡 P2 | 🆕 Pendiente | Workflow existe (openai/ollama/litellm); nunca se tagueó ni corrió el release. Decidir ventana post-0.9.0. | Origen: ventana publish 2026-10-08 | FIND-273 |
| `FIND-334` | 🟡 Media | **Ratificar ADR-0056 (object storage, sigue `proposed`)** | `docs/dev/architecture/adr/ADR-0056-object-storage-path.md` | ⚪ decisión owner | 🟠 P1 | 🆕 Pendiente | Nunca se registró como fila; pendiente desde el run 0.9.0. | Origen: run 0.9.0 | — |
| `FIND-399` | 🟡 Media | **100 referencias a nombres de workflow renombrados en 24 ficheros de documentacion viva** | `docs/dev/operations/CI_POLICY.md:494`, `docs/dev/operations/TEST_MAP.md:17-33`, `docs/dev/operations/ci-cd-guide.md:29`, `docs/dev/master-index.md:279-287`, `docs/index.md:415-431`, `docs/dev/workflow/gate-docs-21.md:2`, `docs/dev/workflow/sec-codeql-30.md:2`, `docs/dev/workflow/heavy-certification-50.md:2`, `docs/user/operations/BENCHMARKS.md:20`, `docs/user/glosario/ci-cd.md:61` | 🟡 1d | 🟠 Media | 🆕 Pendiente | Conteo: 100 ocurrencias en 24 `.md` vivos (excluyendo archive/plans/tasks/avance/reviews/research/CHANGELOG). Nombres viejos: `heavy-certification-50.yml`/`heavy-certification.yml` (real `certification.yml`), `gate-docs-21.yml`/`gate-docs.yml` (real `docs-gates.yml`), `sec-codeql-30.yml`/`sec-codeql.yml` (real `platform-ops.yml`), `ci-rust-10.yml` (real `ci-rust.yml`), `fuzz-40.yml`, `heavy-bench-nightly-51.yml`. Los propios runbooks titulan el workflow por el nombre viejo y `docs/index.md` (generado) los indexa asi. **Amplia** `FIND-204` (que cubria solo `CONTRIBUTING.md` + `.config/nextest.toml` y quedo "sweep incompleto"), sin duplicarlo. Fix: sweep completo empezando por `CI_POLICY.md` (politica normativa) y `TEST_MAP.md`; renombrar los ficheros de runbook. | Origen: docs/dev/reviews/audit-deep-w5-docs-20261020-033416.md | Ver: FIND-204, FIND-385, FIND-409 |

---

## P28 - Deuda técnica core — follow-ups (2026-08-18)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

---

## GOV-TK — Tickets derivados de la campaña GOV (2026-08-22)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `GOV-05` | — | **Split Manual Estratégico según recomendación F2** | `docs/dev/strategy/` | 🟡 1d | 🟠 Media | 🆕 Pendiente | Negocio→`docs/business/` con banner snapshot; estado técnico fuera; archivar monolito. | Origen: campaña GOV · F2/D-decisión · renombrado de `GOV-TK5` 2026-10-01 (compatibilidad con el buscador de tareas) | — |

---

## P38 - Investigaciones huérfanas convertidas en tarea (auditoría docs/research, 2026-08-25)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `RES-16` | 🟡 Media | **HippoRAG-style personalization** | `src/graphrag/` · `src/graph.rs` | 🟡 1d | 🟠 Media | 🆕 Pendiente | (Alta 2026-09-30) PageRank query-aware sobre GraphRAG para retrieval personalizado (diferenciador de recall; +20% en el análisis OLD). Hoy solo PageRank analítico y GraphRAG sin personalización (grep 0). | Origen: auditoría OLD 2026-09-30 | Dep: MGR-17 |

---

## Phase 49: 🧠 Memory Governance Research Program (Propuesta → implementación)

> Origen: Propuesta unificada de Notion (VantaDB Docs → Propuesta + Anexos A/B/C) y programa de investigación 2026-09-14 (hubs + 24 subpáginas: 8 dimensiones, 6 áreas, 10 ámbitos; validación Fase 1: se mantienen las 8). Auditoría de código 2026-09-14: 9 crates, RRF_K=60 (`fuse_rrf`, path SDK), `GraphTraverser`, `supersede` con guardia, 0 hits bitemporal, solo serde-aliases.
> Naturaleza: **análisis / investigación / planeación / validación — cero implementación**. Cada fila debe definir: cómo va a funcionar, cómo interactúa con lo demás, qué features/funciones lleva y dónde vive en el código.
> **Cierre MGR (obligatorio en las 25 filas):** (1) escribir `docs/dev/research/mgr-XX-<tema>.md` con TODA la información conseguida; (2) hacer las preguntas necesarias con question-opencode al owner; (3) crear el plan de implementación o grupo de tareas de implementación con el mismo nivel de detalle.
> Cobertura: dimensiones D1-D8 (trabajo, episódica, semántica, procedimental, temporal, confianza, identidad, meta), ciclo C1-C6 (persistencia, recuperación, selección, evolución, gobernanza, seguridad), ámbitos AM1-AM10 (hechos, relaciones, tiempo, sistema-vs-realidad, vigencia, identidad, contexto, consistencia, aprendizaje, seguridad).

### Fase 0 — Fundamentos transversales

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-01` | — | **Arquitectura de la gobernanza: dónde vive cada cosa** | `src/lib.rs`, `vanta-memory/src/`, `vantadb-mcp/src/` | 🟡 2-3d | 🔴 Alta | 🆕 Pendiente | 🎯 OP: decidir qué vive en core (`vantadb`), qué en `vanta-memory`, qué en server/MCP (regla core/server). OS: mapear skills/threads/scenes/wiki/dream actuales; fijar dependencias permitidas. Tipo: análisis + ADR. Cobertura: Notion Propuesta §1/§7 + Anexo C; D1-D8/C1-C6/AM1-AM10 (marco). Refs código: `src/lib.rs`, `src/server/router.rs`, `vanta-memory/src/`, `vantadb-mcp/src/`. DoD: ADR `docs/dev/architecture/adr/NNN_governance-placement.md` + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | — |
| `MGR-02` | — | **Contrato de marcas REAL/PARCIAL/PROPUESTA** | `CONTRIBUTING.md` | 🟢 1d | 🔴 Alta | 🆕 Pendiente | 🎯 OP: formalizar las marcas como gate de docs y releases (qué exige cada marca para publicarse). OS: criterios de evidencia por marca; checklist de release. Tipo: planeación. Cobertura: Propuesta Anexo A; transversal. Refs: Propuesta Anexo A, `CONTRIBUTING.md`. DoD: sección en CONTRIBUTING + checklist + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | — |
| `MGR-03` | — | **Interacción entre las 8 dimensiones en una operación** | `docs/` (nuevo research-doc) | 🟡 2-3d | 🔴 Alta | 🆕 Pendiente | 🎯 OP: definir orden, precedencia y fallo parcial (qué pasa si una dimensión falla dentro de un put/search). OS: tabla de precedencia; modos degradados. Tipo: análisis + diseño. Cobertura: hub Dimensiones ("Cómo cooperan"); D1-D8. Refs Notion: hub + 8 hijas. DoD: diagrama + tabla + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01 |

### Track A — Gobernanza automática (v0.7 manual → v1.0 auto)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-05` | — | **Entity resolution (dims D7, ámbitos AM6)** | `src/entity/`, `src/graph.rs` | 🟡 3-4d | 🔴 Alta | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | (**VIVA · verificado 2026-11-27.** Medición: `rg -n "Fellegi-Sunter" src/entity/linking.rs` → `:1`, `:6`; el `mark_duplicate` que nombra esta fila es `ManualLink`: `rg -n "pub struct ManualLink" src/entity/linking.rs` → `:322` (doc `:316`), no hay `fn mark_duplicate` en `src/`; `rg -c "auto_resolve_entities" src` → 0; falta spec de API y LLM-juez) 🎯 OP: diseñar matching multi-señal (Fellegi-Sunter + embeddings + LLM-juez), fusión reversible con proveniencia, `mark_duplicate` manual como paso 1 y `auto_resolve_entities` como paso 2. OS: evaluar cascada vector-first top-K + LLM solo sobre candidatos; canonicalización de menciones. Tipo: investigación + spec de API. Cobertura: Propuesta §4 + Gobernanza; D7/AM6. Refs código: `src/entity/` (checker, scenes), `src/graph.rs`; Notion: dim 7 + ámbito 6. DoD: spec + Cierre MGR. Spec inicial fusionado D4 (2026-09-14): `git show 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` §Governance — `mark_duplicate` manual (v0.7) → automática (v1.0). · Evidencia (verificación HEAD 2026-10-01): slice determinista **ya implementado** (WIRE-05): `src/entity/linking.rs:1-3` (Fellegi-Sunter + embeddings), `mark_duplicate` `:316`; pendiente solo LLM-juez + `auto_resolve_entities` (0 hits). | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01, MGR-04 (namespaces) |
| `MGR-06` | — | **Conflict detection/resolution (AM8)** | `src/sdk/types/record.rs`, `vantadb-mcp/src/axioms.rs` | 🟡 3d | 🔴 Alta | 🆕 Pendiente | 🎯 OP: diseñar detección, clasificación y resolución guiada (AGM/TMS: justificaciones IN/OUT, nogoods, invalidación por retirada). OS: evaluar `detect_conflicts`/`resolve_conflict`, conflict-aware retrieval (CARE). Tipo: investigación + spec. Cobertura: Propuesta §4 + §2.4; AM8/D6. Refs código: `superseded_by`, `vantadb-mcp/src/axioms.rs`, dream contradiction provenance; Notion: ámbito 8. DoD: spec + Cierre MGR. Spec inicial fusionado D4 (2026-09-14): `git show 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` §Governance — `detect_conflicts` + loop de ejemplo. Medición: `git cat-file -e 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` -> exit 0 y `git cat-file -e HEAD:docs/dev/research/archive/Investigacion-plan.md` -> exit 128 (2026-11-30). | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01 |
| `MGR-07` | — | **Skills extract/use (D4)** | `src/skills.rs`, `vanta-memory/src/core/skill/` | 🟡 3d | 🟠 Media | 🆕 Pendiente | 🎯 OP: diseñar generalización del runner dreamer, curaduría anti-library-drift, competición entre skills. OS: evaluar `extract_skills`/`use_skill`, `SkillVersion`, sink. Tipo: investigación + spec. Cobertura: Propuesta §4; D4. Refs código: `src/skills.rs`, `vanta-memory/src/core/skill/` (extractor, sink, versions); Notion: dim 4. DoD: spec + Cierre MGR. Spec inicial fusionado D4 (2026-09-14): `git show 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` §Governance — `extract_skills` + tests de integración propuestos. Medición: `git cat-file -e 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` -> exit 0 y `git cat-file -e HEAD:docs/dev/research/archive/Investigacion-plan.md` -> exit 128 (2026-11-30). | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01 |
| `MGR-08` | — | **Consolidación automática L2→L3 + grafo de reemplazo (C4)** | `vanta-memory/src/core/dream/`, `src/sdk/api/memory.rs` | 🟡 3d | 🟠 Media | 🆕 Pendiente | 🎯 OP: diseñar `consolidate(ns)` automático con puerta de calidad y grafo de reemplazo de obsoletos. OS: evaluar SCD Tipo 2, invalidación row-level, dream/promote como base. Tipo: investigación + spec. Cobertura: Propuesta §4; C4/D3/AM5. Refs código: `vanta-memory/src/core/dream/`, `supersede`; Notion: Evolución + Vigencia. DoD: spec + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01, MGR-14 (política resúmenes) |
| `MGR-09` | — | **Auditoría de vigencia + retention policies (AM5)** | `src/sdk/types/record.rs` | 🟢 2d | 🟠 Media | 🆕 Pendiente | 🎯 OP: diseñar `audit_vigency`, TTL semántico, decaimiento por tipo, freshness en selección. OS: evaluar predicción de duración, auditoría programada. Tipo: investigación + spec. Cobertura: Propuesta §4; AM5/D5/C4. Refs código: `expires_at_ms`, `purge_expired`; Notion: ámbito 5. DoD: spec + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01 |

### Track B — Temporal (D5, AM3/AM4/AM5)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-11` | — | **Ranking y decaimiento temporal (AM3/AM5)** | `src/sdk/search/fusion.rs` | 🟡 2-3d | 🟠 Media | 🆕 Pendiente | 🎯 OP: diseñar ranking temporal (no solo filtro `valid_at`), decaimiento por tipo con beta, ventanas/conteos/frecuencia. OS: evaluar REMem/Zep (vector recall + grafo bitemporal). Tipo: investigación + spec. Cobertura: Propuesta §2.4; AM3/AM5/C3. Refs código: `sdk/search/fusion.rs`; Notion: ámbitos 3 y 5. DoD: spec + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-10 |

### Track D — Compresión y aprendizaje (D3/D8, AM9, C4)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-14` | — | **Política de resúmenes y consolidación semántica (D3)** | `vanta-memory/src/context_engine/`, `vanta-memory/src/core/dream/` | 🟡 2-3d | 🟠 Media | 🆕 Pendiente | 🎯 OP: diseñar versionado de resúmenes, guards generalizados (`summary>original`), puerta de consolidación. OS: evaluar deriva por resúmenes, Ebbinghaus, SCD. Tipo: investigación + spec. Cobertura: Propuesta §4; D3. Refs código: `vanta-memory/src/context_engine/compressor.rs`, dream L1 inmutables; Notion: dim 3. DoD: spec + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01 |
| `MGR-15` | — | **Minería de patrones y post-mortems (AM9/D8)** | `src/skills.rs`, `vanta-memory/src/core/dream/` | 🟢 2d | 🟢 Nice-to-have | 🆕 Pendiente | 🎯 OP: diseñar Reflexion sobre memoria, skills composables, integración de lecciones a memoria operativa, doble bucle. OS: evaluar SECI/ba, feedback loops. Tipo: investigación + spec. Cobertura: Propuesta Anexo A; AM9/D8. Refs código: snapshots, export, `SkillRecord`, `DreamRun`; Notion: ámbito 9. DoD: spec + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-07, MGR-08 |

### Track E — Retrieval avanzado (D3, C2/C3, AM2)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-17` | — | **GraphRAG query (AM2/D3)** | `src/graphrag/`, `tests/graphrag_test.rs` | 🔴 4d | 🟠 Media | 🆕 Pendiente | 🎯 OP: diseñar el query sobre el pipeline existente (tests + `wiki_graph`), multi-hop evaluado, capa causal-LLM. OS: evaluar ActMem/MAGMA, DRIFT. Tipo: investigación + spec. Cobertura: Propuesta Anexo A (query ya existe: `src/graphrag/pipeline.rs:55`, `src/sdk/builder.rs:156` — residual = evaluación multi-hop + capa causal-LLM; verificación HEAD 2026-10-01); AM2/D3. Refs código: `src/graphrag/pipeline.rs`, `tests/graphrag_test.rs`; Notion: ámbito 2. DoD: spec + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01, MGR-05 (entidades) |

### Track F — Meta-memoria (D8)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-18` | — | **Auto-evaluación: reliability, lagunas, revalidación (D8)** | `src/`, `vanta-memory/src/` | 🟡 2-3d | 🟢 Nice-to-have | 🆕 Pendiente | 🎯 OP: diseñar reliability scores, detección de lagunas, revalidación proactiva, P(IK). OS: evaluar monitoring-control (Nelson-Narens), verbalized confidence + abstención. Tipo: investigación + spec. Cobertura: Propuesta Anexo A; D8. Refs código: `operational_metrics`, `SceneMeta.heat`, `audit_text_index`; Notion: dim 8. DoD: spec + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-12 (scores) |

### Track G — Validación

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-20` | — | **Adopción: 3–5 usuarios en producción (casos §3)** | `docs/` (plan) | 🟢 1-2d | 🟢 Nice-to-have | 🆕 Pendiente | 🎯 OP: planificar criterios, tracking y testimonios. OS: definir DoD de "caso en producción". Tipo: planeación. Cobertura: Propuesta §5; SDKs §3. Refs Notion: SDKs, Roadmap. DoD: plan + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-19 (números para contar la historia) |

### Track H — Docs

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-23` | — | **PI-2 ADRs automáticas + memoria de convenciones (decisiones y reglas del proyecto)** | `docs/dev/architecture/adr/`, `vanta-memory/src/core/dream/`, `src/skills.rs` | 🟡 3-4d | 🟠 Media | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | (**CAMBIADA · verificado 2026-11-27.** Medición: la spec existió y sigue íntegra en historia: `git show 542b352a0:docs/dev/research/mgr-23-24-memoria-proyecto.md` → §2 "MGR-23 — ADRs automáticas + memoria de convenciones" en `:38`; el archivo **ya no está en el árbol** porque lo borró `7114ec20f` (2026-10-24, respaldo en Notion): `git cat-file -e HEAD:docs/dev/research/mgr-23-24-memoria-proyecto.md` → exit 128; falta Cierre MGR) 🎯 OP: diseñar detección de cambios arquitectónicamente significativos (git diff → LLM-juez) + generación de ADRs en formato MADR + memoria de convenciones (estilo, lints, AGENTS.md, runbooks) con detector de deriva. OS: evaluar ventana de contexto 3–5 ADRs previos (temporal+conceptual locality), aprobación humana antes de archivar (patrón dream/approve), supersession de ADRs reemplazados. Tipo: investigación + spec. Cobertura: PI (compone D4/D6/D8); hub Notion PI. Refs código: `docs/dev/architecture/adr/`, `vanta-memory/src/core/dream/` (approve/reject como patrón), `SkillRecord`; literatura: ICSA-2024 (GPT-4 0-shot relevante pero sub-humano; GPT-3.5 few-shot ≈), DRAFT-2025 (RAG few-shot tuning), Context-Matters-2026 (Last_K 3–5 ≈ All_N), cADR (detección + MADR + git workflow + skill de agente). DoD: spec (`adr_propose`/`adr_approve`, convenciones versionadas) + research-doc + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01, MGR-07 (skills) |

---

## Phase 53: 🧬 Esquema v0.7.0 — migración única (IMPL-MGR, consume P49)

> Origen: decisión owner 2026-09-24 (D2 del plan post-investigación) — **migración única** de MGR-10 (bitemporalidad) + MGR-12 (confianza) + MGR-13 (cuarentena) en UN solo breaking change de schema, condicionada a que cada MGR cierre su research-doc (Cierre MGR = research-doc + preguntas owner + plan de implementación). Alcance 0.7.0: primitivas + superficies; derivación/grounding completo y automatización total quedan v1.0. Breaking ilimitado pre-lanzamiento (nadie usa los paquetes). Esta fase sustituye la fila "P51 IMPL-MGR" previa del Exec Summary.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `SCH-09` | — | **Edge: `properties` + validez temporal (`valid_at_ms`/`invalid_at_ms`) en el grafo** | `src/node/edge.rs`, `src/graph.rs`, `src/sdk/serialization/` | 🟡 2-3d | 🟠 Media | 🆕 Pendiente | 🎯 OP: `Edge` hoy tiene 5 campos (`target/label_id/weight/reverse/created_at_ms`, `src/node/edge.rs:9`) sin propiedades ni ventana de validez; añadir `properties: BTreeMap<String, FieldValue>` + `valid_at_ms`/`invalid_at_ms` opcionales (semántica grafo-bitemporal Zep/Graphiti; SurrealDB RELATE) + backfill (`valid_at=created_at_ms`) + filtros por ventana en las queries de SCH-03. OS: diseñar dentro de SCH-01 (misma migración v2, sin segundo breaking). Evidencia: **VIVA HEAD 2026-11-27**, Medición: `rg -n "pub struct Edge" src/node/edge.rs` → `:9`, 5 campos `target/label_id/weight/reverse/created_at_ms`, sin `properties` ni `valid_at_ms`. Tipo: implementación breaking. Cobertura: §B3/§II.2 informes; dim 5; ámbitos 2/3. Refs código: `src/node/edge.rs`, `src/graph.rs`, `src/sdk/serialization/`. DoD: edges con properties/t_valid + roundtrip export/import + query por ventana + tests. | Origen: auditoría externa 2026-09-25 | Dep: SCH-01 |

---

## Phase 59: 🧰 Harness v3 — estandarización, limpieza y gates nativos (2026-09-25)

> Origen: auditoría de simplificación + review OpenCode V2 + research SDD (2026-09-25, digest en sesión). Regla: simplicidad > complejidad; sin gates nuevos salvo nativos V2.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `H3-02` | — | **SDD: spec por plan + task ref/delta** | `task-system/prompts/spec-template.md`, `question-gates.md`, `task.md`, `pipeline-full.md`, `commands/spec.md` | 🟡 0.5d | 🟠 Media | 🆕 Pendiente | research 2026-09-25 (Spec Kit/Kiro/BMAD = feature-level, task-level es anti-patrón): mini-spec en `docs/dev/plans/<plan>.md` §Spec + `## Spec` del task = `ref` + delta (nunca copia); auto-generar y saltar ronda si 0 decisiones abiertas; gate mecánico actualizado. | Origen: auditoría harness 2026-09-25 | — |
| `H3-03` | — | **Memoria: curación profunda** | `task-system/memory/*` | 🟡 0.5d | 🟡 Baja | 🆕 Pendiente | lessons.md comprimida 2026-09-25 (400→185 líneas, −95 auto-noise); falta curar decisions.md (121 entradas al 2026-10-01: archivar obsoletas/contradichas); la política de retención YA existe (`ROTATION.md` + `rotate-memory.ps1` — verificación HEAD). | Origen: auditoría harness 2026-09-25 | — |
| `H3-04` | — | **Rules: pasada final de consistencia** | `.opencode/rules/*` | 🟢 0.5d | 🟡 Baja | 🆕 Pendiente | validación/pruebas/git/github: convención `<!-- Changed -->` de `rules/README.md` (aplicar o retirar); verificar `server-mcp.md`/`js-ecosystem.md`/`python-bindings.md` contra estado real; versiones stale restantes. | Origen: auditoría harness 2026-09-25 | — |
| `H3-05` | — | **Estandarización de flujos** | `task-system/prompts/*`, `commands/*` | 🟡 1d | 🟠 Media | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner - hay 4 dias hasta el 01-dic) | (**VIVA · verificado 2026-11-27.** Medición: `rg -c "campaign_diagnose_pipeline" .opencode/task-system/mcp/campaign-server.mjs` → 1 y es el comentario de retiro en `:1838`; `Get-ChildItem .opencode/task-system -Recurse -Filter campaign-server.mjs` → solo `task-system/mcp/campaign-server.mjs`, así que la ruta de la cita original (`task-system/campaign-server.mjs:1729`) ya no resuelve; `rg -c -e campaign_validate_command -e campaign_run_sandboxed -e campaign_get_workflow .opencode/task-system/mcp/campaign-server.mjs` → 5, siguen registrados) pasos casi nunca usados (`campaign_validate_command`, `campaign_run_sandboxed`, `campaign_session_track`, budgets, `campaign_get_workflow`, `workflows/*.json`, `campaign_diagnose_pipeline`) → marcar avanzados/opcionales o retirar de flujos normales; pasos no ejecutados (session_track/memory_write/diagnose/retrospectiva) → automatizar o eliminar del flujo. | Origen: auditoría harness 2026-09-25 | — |
| `H3-06` | — | **Residuales** | `varios` | 🟢 0.5h | 🟡 Baja | 🆕 Pendiente | skills upstream `/build` (3 SKILL.md: decidir), `PLAN-ACCION-UNIFICADO.md:122` (histórico), doble listado `/pipeline task` en vanta-engine/worker, housekeeping `verify-log.jsonl` (untrack — hecho). | Origen: auditoría harness 2026-09-25 | — |
| `H3-07` | — | **OpenCode V2 shapes** | `.opencode/agents/*`, `opencode.jsonc`, `AGENTS.md` | 🟡 1d | 🟡 Baja | 🆕 Pendiente | evaluar migrar `permission:` maps V1 → `permissions` V2 en `agents/*.md` (compat hoy), verificar `commands` file-based + `references` V2; documentar `instructions` no-op (no usar). | Origen: auditoría harness 2026-09-25 | — |
| `H3-08` | — | **Gate de cierre de tarea (imposible perder pasos)** | `task-system/prompts/pipeline-full.md`, `dev-tools/` | 🟡 1d | 🟠 Media | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner - hay 4 dias hasta el 01-dic) | (**CAMBIADA · verificado 2026-11-27.** Medición: el gate de review sigue exacto: `rg -n "function validateReviewAccept" .opencode/task-system/config/state-tools.mjs` → `:124`; apareció el **verificador** de cierre que faltaba (`git ls-files dev-tools/check-closure.ps1` → path, H-04 del hardening 2026-11-26: coteja fila del Backlog, `Estado:` del task file, avance y commit), pero sigue sin existir el COMANDO único que corra verify + review P2-01 + progreso + learnings + retrospectiva) contrato mínimo de cierre verificable por comando único: verify + review P2-01 + progreso + learnings + retrospectiva; hoy hay pasos que se saltan. | Origen: auditoría harness 2026-09-25 | — |


---

## Phase 60: 🔍 Auditoría profunda v0.9.0 (141 hallazgos, 2026-10-20)

> **Origen:** auditoría profunda multi-agente del árbol `v0.9.0`: 11 waves (W0-W10) del orquestador + 7 subagentes (S1-S7). Informe: `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0.md` · ledger con los 141 hallazgos: `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md` · sintesis por wave: `docs/dev/reviews/audit-deep-sintesis-20261020-033416.md` · post-mortem del release: `docs/dev/reviews/2026-10-20-release-v0.9.0-postmortem.md`.
> **Cobertura:** 11/11 waves (W0 harness, W1 core Rust, W2 bindings, W3 server+MCP, W4 embeddings+providers, W5 docs, W6 tests, W7 benchmarks, W8 tooling, W9 cross-cutting, W10 verificación) + S1-S7 (CI/release, core Rust, bindings+embeddings, providers+adapters, MCP+skills, docs, READMEs). La sintesis declara dos limites: verificacion **solo estatica** (no habia `cargo` en el PATH) y **sin segundo autor** (W10 auto-verificada) → `FIND-410`.
> **Regla de las filas:** los hallazgos P0/P1 van uno a uno (cada uno con su fix, trigger y verificacion); los P2/P3 van agrupados por area (el detalle por ID esta en el ledger). Los 9 hallazgos que ya estaban en el backlog **no se duplican** — la fila canonica sigue siendo la de la seccion *Hallazgos pendientes de reportes* y aqui solo se referencia: D-01 → `FIND-407` · D-13 → `FIND-386` · D-14 → `FIND-389` · S7-02 → `FIND-385` · S7-11 → `FIND-380` · S7-12 → `FIND-381` · S7-13 → `FIND-382` · AUD-01 → `FIND-405` · AUD-02 → `FIND-384`. Los 8 hallazgos Critical/High de las waves ya tenian fila (`FIND-380..409`); los 59 P2/P3 de las waves van en 10 lotes (uno por wave, `FIND-456..FIND-465`). El subagente S1 (CI + release mechanics) entrego su informe tarde y sus 19 hallazgos nunca entraron al ledger: 16 van con fila propia (`FIND-466..481`); S1-01 = AUD-02 (`FIND-384`), y S1-04/S1-12 los resolvio el revert a Trusted Publishing (OIDC) del release 0.9.0.
>
> **`FIND-249` y `FIND-407` ya no tienen fila: las cerro W6 (2026-10-21), no W7.** `FIND-249` (la feature `encryption` sin cablear: 0/6 superficies on-disk cifradas) se cerro en `2b8521fb`; `FIND-407` (el claim falso de `SECURITY.md`) en `367730ee`. Sus cierres viven en `docs/dev/avance/activo/core-engine.md` (§"El claim del cifrado en reposo pasa a ser verdad" y la entrada de `FIND-249`), por la convencion del repo de que **las filas cerradas se borran del backlog**. La **correccion de recuento** que el plan pedia en la fila de `FIND-249` ("0/6 artefactos" son **6 superficies logicas** pero solo **4 puntos de escritura independientes** — el indice de texto es un keyspace del backend-KV y los snapshots son un espejo; rutas reales: WAL `src/wal.rs:399`/`:435` y `src/wal_sharded.rs:438`/`:470` · HNSW `src/index/serialize/file.rs:16`/`:108` · VantaFile `src/storage/ops.rs:64` · backend-KV `src/backends/fjall_backend.rs:136`/`:170`/`:196` y `rocksdb_backend.rs:134`) ya estaba aplicada en la fila de `FIND-407` **antes** de cerrarse. **W7 (2026-10-21) no abre ni cierra ninguna fila**: entrega la **medicion del coste** que faltaba (el gate del 15 % del plan) en `docs/user/operations/BENCHMARKS.md` §22 y en la nota `docs/dev/reviews/2026-10-21-w7-cifrado-coste.md`.

### Hallazgos individuales — P0/P1 del ledger + P2 nuevos

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
### P2 + P3 — lotes por area

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `FIND-444` | 🟡 Media | **8 hallazgos P2/P3 en Embeddings y providers** | `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md` | 🟠 2-3d | 🟡 Baja | 🆕 Pendiente | (Alta 2026-10-20) Lote de 8 hallazgos P2/P3. IDs de origen: `S3-B3`, `S3-B5`, `S3-B6`, `S3-B7`, `S3-B8`, `S3-B9`, `S3-B14`, `S3-B17`. Detalle por hallazgo en el ledger. | Origen: auditoría profunda v0.9.0 (2026-10-20) · Ver: `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md` | - |

### P1 + P2 + P3 — hallazgos de S1 (CI + release mechanics, 18 filas)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### P2 + P3 — hallazgos de las waves W0-W10 (sin fila propia hasta ahora)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### Pendiente del release v0.9.0 no cubierto por la auditoría

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `FIND-454` | 🟢 Baja | **npm `vantadb-node` expone `0.0.0-stage` como version placeholder en el dist-tag** | `vantadb/native/package.json` (npm publish de staging) | 🟢 1h | 🟢 Nice-to-have | ⏸️ Diferido (owner 2026-12-07) | (Alta 2026-10-20) Qué rompe: el primer publish de `vantadb-node` se hizo desde el staging de npm, que deja `0.0.0-stage` como version placeholder; el dist-tag `latest` ya apunta a 0.9.0 pero la version placeholder sigue visible en la pagina del paquete. Por que importa: es ruido de superficie publica en un paquete recien lanzado (npm install no la elige, pero un lector la ve y un scanner la reporta). Fix: republicar la 0.9.0 desde la cuenta real con un token direct-capable y eliminar el placeholder, o documentarlo en el README del paquete. Verif: la pagina del paquete en npm no muestra `0.0.0-stage`. **Medición:** `npm view vantadb-node versions --json` → `["0.0.0-stage", "0.9.0"]` (2026-12-12): el placeholder sigue publicado.| Origen: auditoría profunda v0.9.0 (2026-10-20) · Ver: `docs/dev/reviews/2026-10-20-release-v0.9.0-postmortem.md` | - |

### Auditoría de la gramática IQL — 2026-10-21 (FIND-518..531, 13 hallazgos)

> **Origen:** auditoría de solo lectura de `src/parser/` (FIND-502). Informe completo: `docs/dev/reviews/audit-grammar-iql-20261021.md`. Verificada contra la fuente de `nom 7.1.3` en el registry local; sin `cargo` (había otro agente compilando), así que lo no medido está marcado como tal en el informe.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### Auditoría de la frontera FFI y los bindings — 2026-10-21 (FIND-532..550, 19 hallazgos)

> **Origen:** auditoría de solo lectura de `vantadb-ffi-core/`, `vantadb/native/`, `vantadb/ts/` y `vantadb/wasm/` (FIND-504). Informe completo: `docs/dev/reviews/audit-ffi-bindings-20261021.md`. La frontera es **memoria-segura por construcción** (cero `unsafe` en los 3 transportes); los problemas reales son divergencia silenciosa de contrato entre backends y stubs que fabrican datos. Sin `cargo` ni `npm` (compilación en curso): lo no ejecutado va marcado como sospechado.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### Auditoría de physical_plan / planner / executor — 2026-10-21 (FIND-552..571, 20 hallazgos)

> **Origen:** auditoría de solo lectura del núcleo de ejecución de queries (2 de los 12 módulos de `FIND-503`). Informe completo: `docs/dev/reviews/audit-physical-plan-20261021.md`. Sin `cargo` (había otro agente compilando): todos los hallazgos son source-level.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### Auditoría de los 9 adaptadores y las skills — 2026-10-21 (FIND-573..584, 12 hallazgos)

> **Origen:** auditoría de solo lectura de la superficie pública (`integrations/**`, `skills/**`)
> — el gap que `FIND-506` declaraba. Informe completo:
> `docs/dev/reviews/audit-adapters-skills-20261021.md`. Sin `cargo`/`npm`/`pip`: lo no
> ejecutado va marcado como sospechado. Convención del repo: P0/P1 uno a uno, P2/P3 agrupados
> por área.

> *(Todas las filas de este bloque — `FIND-573..584` — completadas y migradas a [`docs/dev/avance/activo/bindings.md`](avance/activo/bindings.md) el 2026-11-22.)*

### Revisión P2-01 del cifrado en reposo — 2026-10-21 (FIND-585..593, 9 hallazgos)

> **Origen:** las dos revisiones con contexto fresco que el plan exige antes de cerrar (`vanta-review` = veredicto sobre el diff completo; `vanta-audit` = `unsafe`/mmap del ciphertext/FFI). Veredicto de la review: **APTO CON RESERVAS** — la ingenieria y el diseno criptografico son defendibles, pero la feature aun afirmaba en su propia superficie publica lo contrario de lo que hace, y existia un camino (multi-base) en el que una base plaintext se cifraba a medias sin aviso.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### Revisión de caos del cifrado — 2026-10-21 (FIND-594..595, 2 hallazgos)

> **Origen:** la tercera puerta que el plan exige antes de cerrar (vanta-chaos). Los 5 tests de `tests/encryption_chaos.rs` **pasan** (8 corridas consecutivas en verde, sin flakes) y **no hay ningun fail-open**: en los 4 escenarios (truncamiento de cola cifrada, corte de energia durante un envelope, rotacion a mitad de escritura, corrupcion de un byte) nunca se devolvio un registro con un payload ajeno, nunca se acepto un envelope a medias, nunca quedo un registro incoherente y nunca hubo un panic. Estos 2 hallazgos son los que el caos si destapo.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### Revisión P2-01 de las 4 tasks de las criticas — 2026-10-21 (FIND-596..597, 2 hallazgos)

> **Origen:** el gate P2-01 que el repo exige (un revisor **distinto** del implementador). Veredictos: FIND-518 **APTO**, FIND-552 **APTO**, FIND-553 **APTO CON RESERVAS** (2 correcciones de codigo, en curso), FIND-517 **APTO CON RESERVAS** (el fichero sin commitear, ya commiteado). Evidencia mecanica del reviewer: 2525/2525 del lib, clippy `-D warnings` 0, fmt limpio, 98 de integracion, 171/171 del MCP, 75/75 de vitest, 14/14 de node, recall 1.0000.

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/` — cierre 2026-11-22 / [`activo/wontfix-archive.md`](avance/activo/wontfix-archive.md).)*

### Wave W7 — medicion del coste del cifrado — 2026-10-21 (FIND-598)

> **Origen:** la ultima wave del plan (`docs/dev/plans/2026-10-20-wiring-encryption-feature.md` §5, W7). Informe: `docs/dev/reviews/2026-10-21-w7-cifrado-coste.md`; numeros en `docs/user/operations/BENCHMARKS.md` §22 (pre-Paso 0) y **§22.4** (post-Paso 0). **El gate de cierre del plan queda CERTIFICADO como SUPERADO**: el p99 cifrado empeora **+190,3 %** (mediana de **3+3 corridas intercaladas** a 25 000 × 1536d, maquina en silencio) y el veredicto es **concluyente** — las 3 corridas cifradas son mas de un 15 % peores que las 3 claras, con las bandas **sin solapamiento** (criterio fijado antes de ver los numeros: `max(claro) × 1,15 = 47,28 ms < min(cifrado) = 77,49 ms`). Es una **senal de diseno** (la granularidad del envelope del VantaFile, por nodo ⇒ el zero-copy se pierde), no ruido: la medicion anterior **no** era certificable por dos procesos zombis que competian por la maquina. · **Post-Paso 0 (2026-10-22):** el gate **sigue SUPERADO** pero con un sobrecoste **mucho menor** — **+43,2 %** en el p99 (3+3 intercaladas, maquina en silencio, binarios post-Paso 0; `max(claro) × 1,15 = 19,29 ms < min(cifrado) = 22,02 ms`) frente al **+390,6 %** del par en calma pre-Paso 0 (comparacion like-for-like; el +190,3 % publicado no es una base comparable). El Paso 0 abarato el cifrado **~3,5x** y no movio el claro ⇒ **falta el envelope por pagina** ⇒ **breaking change del trait publico `VectorStoreRef`**.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### Auditoría de los 10 módulos restantes del core — 2026-10-21 (FIND-603..609)

> **Origen:** la segunda mitad de `FIND-503` (los 12 módulos del core sin auditar en profundidad). Con esta auditoria, `FIND-503` queda **cerrada**: 2 módulos los cubrio `docs/dev/reviews/audit-physical-plan-20261021.md` y estos 10 los cubre esta. `FIND-599..602` completadas y archivadas. Convencion del repo: P0/P1 uno a uno, P2/P3 agrupados por area.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### Auditoría del path de descifrado tras el Paso 0 — 2026-10-21 (FIND-615..622, 8 hallazgos)

> **Origen:** la auditoria de seguridad (Regla 8) del path de descifrado tras el Paso 0, con contexto fresco. **Veredicto: APTO CON RESERVAS, 0 criticos y 0 altos.** Confirmados: D5 (el AEAD corre **fuera** del lock de la LRU, que es hoja ⇒ sin inversion de locks), la invalidacion por escritura **completa** en las 3 rutas de mutacion, **ninguna** ruta devuelve una referencia al buffer de la cache (los consumidores devuelven tipos con valor propio y el `Arc` se clona antes de insertar), el nonce/epoch sin reutilizacion, y el conteo de copias verificado de forma independiente (sin doble conteo y conservador respecto al coste real).

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/` el 2026-11-19 — pase 2 de bookkeeping `consolidation-2026-11-07`.)*

---

## Phase 62: 🎯 Plan Maestro de Cierre y Nuevas Tareas Aprobadas (Bloques 1 al 7 — 2026-11-03)

> **Origen:** Directrices obligatorias del propietario sobre los Bloques 1 al 7 del análisis forense (`docs/dev/strategy/ROADMAP.md`).  
> **Contrato de Calidad:** Cada tarea cuenta con especificación de severidad, archivos clave afectados, estado real en el árbol de trabajo, acción concreta de cierre y criterios objetivos de validación.

### 1. Las 6 Brechas Críticas Remanentes (Bloqueantes de Producción y Tracción)

> *(La fila restante `ACT-02` quedó certificada el 2026-11-22 y migrada junto a la sección a [`docs/dev/avance/activo/operaciones.md`](avance/activo/operaciones.md) — commit `4b8f72cd5`.)*

### 2. Dimensión Técnica y Arquitectónica

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/` el 2026-11-19 — pase 2 de bookkeeping `consolidation-2026-11-07`.)*

### 3. Dimensión Documental, DX y de Comunidad

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/` el 2026-11-19 — pase 2 de bookkeeping `consolidation-2026-11-07`.)*

### 4. Dimensión de Producto, MCP y Protocolos

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/` — cierre 2026-11-22 / [`activo/wontfix-archive.md`](avance/activo/wontfix-archive.md).)*

### 5. Dimensión de Benchmarks y Demos Obligatorias

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/` el 2026-11-19 — pase 2 de bookkeeping `consolidation-2026-11-07`.)*

### 6. Dimensión de Gobernanza Cognitiva, Notion y SOTA 2026 (Bloque 4)

| ID | Severidad | Brecha / Tarea | Archivos Clave Afectados | Esfuerzo | Prioridad | Estado Real | Acción Concreta de Cierre y Criterios de Validación | Relaciones |
|---|---|---|---|---|---|---|---|---|
| `NOT-04` | 🟡 P2 | **Poda Dinámica por Entropía Semántica (Gobernanza L0)** | `vanta-memory/src/core/record/`, `src/sdk/api/memory.rs` | 🟡 1-2d | 🟡 P2 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Inspirado en REMem (ICLR 2026) y MemGPT: calcular score de entropía informacional y densidad de entidades antes de promover de L0 a L1, descartando ruido conversacional trivial. | Bloque 4 §3.2 | — |
| `NOT-06` | 🟠 P1 | **Poblado y Sincronización Total de las 71 Páginas Canónicas de Notion (`VantaDB Docs`)** | Notion `3d4d0445975680f2a5fce53ad196a8ba` (8 Dimensiones, 6 Áreas del Ciclo de Vida, 10 Ámbitos Afectados, Track PI `MGR-22..25`, PDR, Arquitectura, Storage, ADRs, DX y Benchmarks) | 🟡 1-2d | 🟠 P1 | 🟡 Pendiente - requiere al owner: walk de las 71 | Auditar, restaurar de papelera (`in_trash: false`) y poblar exhaustivamente las **71 páginas canónicas de Notion** (incluyendo las 8 dimensiones `D1`–`D8`, las 6 áreas del ciclo de vida `C1`–`C6`, los 10 ámbitos afectados `AM1`–`AM10` y el Track PI `MGR-22..25`) sin páginas vacías ni referencias obsoletas (`v0.6.1`/`v0.7.0`). **Veredicto HEAD 2026-11-27: NO-VERIFICABLE-DESDE-EL-REPO.** En vivo (Notion MCP): "VantaDB Docs" `3d4d0445975680f2a5fce53ad196a8ba` existe y no esta en papelera, con **8 secciones** y **38 hijas de profundidad 2**; la busqueda `v0.6.1` devuelve 0 resultados y `v0.7.0` solo fuera del arbol. **El fichero de evidencia que la fila cita (`auditoria_pre_ejecucion_notion_cerebro_y_cierre.md`) no existe en el repo**, y el plan archivado afirma 100 % (`docs/dev/plans/archive/2026-11-03-master-execution-plan.md:617-634`). Requiere al owner: (1) decidir si el "100 %" del plan se acepta como evidencia o se exige el walk de las 71 paginas con el DoD del propio plan (0 vacias, 0 refs `v0.6.1`); (2) acceso al workspace de Notion; (3) guardar el informe en `docs/dev/reviews/`. Verificación: docs/dev/tasks/PARCIALES-verificacion-B.md | Directriz 1.3, Bloque 4 | — |

### 7. Dimensión Científica: Extracción de Valor de Mem0 y Benchmark LOCOMO (Bloque 5)

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/` — cierre 2026-11-22 / [`activo/wontfix-archive.md`](avance/activo/wontfix-archive.md).)*

### 8. Dimensión de Lanzamiento Técnico y Activos GTM Automatizables (Bloques 6 y 7)

| ID | Severidad | Brecha / Tarea | Archivos Clave Afectados | Esfuerzo | Prioridad | Estado Real | Acción Concreta de Cierre y Criterios de Validación | Relaciones |
|---|---|---|---|---|---|---|---|---|
| `GTM-05` | 🟠 P1 | **Landing Page en Vercel (`vantadb.dev`) con Waitlist Doble y Rieles VE** | Proyecto web en Vercel (`vantadb.dev`) | 🟡 1-2d | 🟠 P1 | 🟡 Parcial - requiere al owner: DNS | **Veredicto HEAD 2026-11-27: PARCIAL-REAL.** Spec y contrato de UI **en repo** (`docs/dev/strategy/VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:137-160`: tracks `v1`/`teamsync`, `POST /api/waitlist`). **Lo que falta no es codigo:** `vantadb.dev` **no resuelve** (DNS NXDOMAIN y "Host desconocido", medido 2026-11-27; coherente con `BND-07` "sin DNS" en `Backlog-negocio.md:66`). Requiere al owner: (1) registrar/delegar el dominio y apuntarlo a Vercel; (2) estado de la cuenta Vercel (deploy activo, dominio asignado); (3) proveedor de pagos - no verificable desde el repo. Verificación: docs/dev/tasks/PARCIALES-verificacion-B.md | D4, D13, BND-07 | — |
| `GTM-09` | 🟠 P1 | **Página `/enterprise` (`starting at $750/month`) y One-Pager Ejecutivo OEM (`Q15` + `Q16`)** | `docs/dev/strategy/OEM_ONE_PAGER.md`, ruta `/enterprise` en `vantadb.dev` | 🟢 1d | 🟠 P1 | 🟡 Parcial - requiere al owner: deploy + precio | **Veredicto HEAD 2026-11-27: PARCIAL-REAL.** El One-Pager ejecutivo OEM **existe y lleva el precio**: `docs/dev/strategy/OEM_ONE_PAGER.md:86` ("Starting at $750 / month", escalando a ~$1,000). La ruta `/enterprise` esta **especificada** (`VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:78-80`) pero el dominio no resuelve (NXDOMAIN, 2026-11-27). Requiere al owner: (1) deploy de la ruta cuando exista DNS (ver `GTM-05`); (2) decision de publicar el precio tal cual - la recomendacion del barrido es si: ya esta escrito y coincide con `Backlog-negocio.md:96`. Verificación: docs/dev/tasks/PARCIALES-verificacion-B.md | BIZ-05, Q15, Q16 | — |

### Hallazgo pendiente del cierre del Paso 23

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/` el 2026-11-19 — pase 2 de bookkeeping `consolidation-2026-11-07`.)*

---

### 9. Gate Fase A, Certificación DX-10 y Validación de Entornos (Paso 25)

| ID | Severidad | Brecha / Tarea | Archivos Clave Afectados | Esfuerzo | Prioridad | Estado Real | Acción Concreta de Cierre y Criterios de Validación | Relaciones |
|---|---|---|---|---|---|---|---|---|
| `FASE-A` | 🔴 P0 | **Stranger Test Humano (2–3 Desarrolladores Externos Sin Contexto)** | `docs/dev/FASE-A.md`, `docs/user/QUICKSTART.md`, `README.md` | 🟡 2d | 🔴 P0 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Someter a 2–3 desarrolladores externos al Stranger Test siguiendo exclusivamente el Quickstart de 60s sin asistencia del equipo de desarrollo, recogiendo las fichas de evaluación `usuario-01..05`. Protocolo y arnés DX-10 listos; ejecución asignada al fundador previa al post de Show HN. **Validación:** 5 fichas completas, 0 bloqueos críticos y veredicto GO unánime pre-lanzamiento v0.10.0. | DX-10, EXE-03, R-05 | — |

---

## 📥 Alta 2026-11-07 — Brechas Críticas de Integridad Cognitiva L1 y Deriva Estratégica Pre-`v0.10.0`

> Origen: Auditoría forense cruzada contra `HEAD` (`97c9623c8`), `docs/dev/extraccion/OpenViking/OPENVIKING.md`, `docs/dev/extraccion/transversal/CONSOLIDATED.md` y `docs/dev/strategy/` durante la planificación de la ventana técnica pre-diciembre (`2026-11-07` → `2026-12-01`).

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/activo/operaciones.md` — `DOC-24` cerrado el 2026-11-22.)*

## 📥 Alta 2026-11-08 — Superficie MCP, Code Mode/PTC y brechas de operación post-lanzamiento

> Origen: investigación de viabilidad de Cloudflare Code Mode y Anthropic Programmatic Tool Calling contra `HEAD` (`dba447539`), más verificación forense de 8 brechas propuestas. Solo se registran filas verificadas contra código o documentación oficial; las afirmaciones no reproducibles se descartaron explícitamente.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-648` | 🟢 Baja | **Read-only físico en el backend Fjall: hoy `read_only` es una barrera lógica y exige permiso de escritura y lock exclusivo** | `src/backends/fjall_backend.rs`, `docs/dev/architecture/adr/ADR-0001-unified-config-readonly.md` | 🔴 3d+ | 🟢 P3 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | `fjall 3.1.12` no expone apertura de solo lectura: toda apertura toma `.lock` con `write(true)` (`src/locked_file.rs:58`) y persiste el journal (`src/db.rs:597`). `FIND-632` (opción E) dejó una barrera lógica medida con allowlist exacta (`<n>.jnl`, `keyspaces/0/v<N>`), errores tipados (`DatabaseBusy`, `Io` accionable) y la enmienda de ADR-0001. Quedan sin soporte en Fjall: los volúmenes montados RO y un lector concurrente con un escritor vivo (RocksDB sí los soporta). Acción: seguir upstream [fjall#313](https://github.com/fjall-rs/fjall/issues/313); si no avanza, reevaluar una copia o instantánea consistente o una contribución upstream. | Origen: bloqueo de `FIND-632` 2026-11-09 | Dep: `FIND-632`, upstream fjall#313 |
| `FIND-654` | 🟡 Media | **minimatch@10.2.5 (GHSA, Dependabot #104) sin camino limpio de parche — waiver documentado** | `vantadb/ts/package-lock.json` | 🟡 espera upstream | 🟡 P2 | 🆕 Pendiente | (Alta 2026-11-18) DoS por ReDoS que exige patron glob controlado por atacante con optimizationLevel>=2; minimatch vive solo en devDeps (eslint, glob, test-exclude) sobre patrones propios del repo. Sin backport a 10.x y test-exclude@8.0.0 (latest) sigue exigiendo ^10.2.2 — forzar overrides a ^11 elimina APIs (makeRe, Minimatch#regexp) que los padres usan y solo cubriria la rama anidada si los padres se mueven. Accion recomendada (triaje agente): esperar a que test-exclude/Dependabot publiquen el bump conjunto; si se fuerza, usar >=11.0.7 (11.0.0-11.0.6 tiene otro DoS GHSA-cf2h-pxjq-68xw). Revisar junto al proximo triaje de alertas. **Medición:** `rg -n minimatch vantadb/ts/package.json vantadb/native/package.json` → overrides `>=11.0.7` (ts) y `11.0.10` para `<11.0.1` (native) vigentes (2026-12-12).| Origen: triaje Dependabot 2026-11-18 | — |
| `FIND-656` | 🟢 Baja | **Integrar `db.graphrag_search` nativo y `group_by` por sesión en evals conversacionales (sustitución futura del experimento Python `hybrid_graphrag`)** | `evals/eval_longmemeval.py`, `vantadb-python/src/lib.rs`, `src/sdk/graphrag/` | 🟠 3-5d | 🟢 P3 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | `hybrid_graphrag` en `eval_longmemeval.py` es una heurística regex en Python sobre el harness, no el pipeline GraphRAG nativo del motor Rust (`GraphRagPipeline` / `db.graphrag_search`). Aunque sube `multi-session` (`0.7934 -> 0.8347`) y `knowledge-update` (`0.9722 -> 0.9861`), degrada `single-session-assistant` (`1.0000 -> 0.6071`) por expandir entidades no ancladas a la query con tope `0.6 * max_score` superior al RRF de un solo brazo (`1/61`). Trabajo futuro: (1) exponer `group_by={"field": "session_id"}` en el wrapper simple de PyO3 para deduplicación nativa en el motor; (2) diseñar construcción determinista de aristas conversacionales/temporales en ingesta y evaluar `db.graphrag_search` con invariante de preservación del top-K primario sobre un split de desarrollo separado (respetando holdout `EVAL-02`). | Origen: cierre `ACT-02` / `FIND-655` (Opción C) | Dep: `ACT-02`, `EVAL-02` |

---

## 📥 Alta 2026-11-22 — Auditoría Integral de los 59 Benchmarks/Evals y Mapa de Estándares de Industria (2025–2026)

> Origen: Auditoría forense individual con 60 subagentes de solo lectura sobre los 59 ejecutables de `benches/`, `benchmarks/`, `evals/`, `tests/certification/`, `vantadb/native/` y `vantadb/ts/`, cruzada contra investigación en internet de estándares y tendencias 2025–2026 (*AMB / LoCoMo-Fixed*, *BEAM*, *MemoryAgentBench* ICLR 2026, *HaluMem* EMNLP 2026, *COLLABMEM* EMNLP 2026, *Ghost Vectors* `arXiv:2606.18497`, *ProMCP* ACL 2026, *MCP-Universe*, *GraphRAG-Bench* `arXiv:2506.02404`, *BRIGHT* `arXiv:2407.12883`, *VectorDBBench 1.0* y *Browser OPFS/IndexedDB WASM*). *(Nota: `FIND-662` y `FIND-663` se completaron de inmediato el 2026-11-22 y migraron a [`docs/dev/avance/activo/operaciones.md`](avance/activo/operaciones.md).)*

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-666` | 🟡 Media | **Defectos metodológicos en 9 harnesses existentes (`prefetch` OFF/OFF, `stress_test` clave fija, `memory_harness` `get` tautológico, `precompute_embeddings` queries, `backend_compare` panic)** | `benchmarks/prefetch_comparison.py:222,296` · `tests/prefetch_benchmark.rs:125` · `benches/stress_test.rs:46` · `benches/backend_compare.rs:8` · `evals/memory_harness.py:215,384` · `evals/data/precompute_embeddings.py:101,202` · `tests/benchmark_datasets.rs:34` · `tests/benchmark_internal.rs:211` · `benches/hnsw_pure.rs:59` · `benches/incremental_bench.rs:61` | 🟠 2-3d | 🟠 Media | 🆕 Pendiente (2026-11-22) | Correcciones puntuales requeridas: (1) `prefetch_comparison.py:222` debe exportar `VANTADB_PREFETCH=enabled` en Test B (hoy el default es `Disabled` en `src/config.rs:161`, corriendo OFF vs OFF), usar queries distintas de warmup y apuntar a `docs/user/operations/BENCHMARKS.md`, y `tests/prefetch_benchmark.rs` debe aislar procesos para no pisar `OnceLock`; (2) `stress_test.rs:46` debe muestrear claves uniformes/Zipf en vez de `storage.get(500)` constante; (3) `backend_compare.rs` debe declarar `required-features = ["rocksdb"]` (o `#[cfg(feature = "rocksdb")]`) e incluir brazo con vectores reales; (4) `memory_harness.py:384` debe leer `db.memory.get` sin cortocircuitar por `_raw_sessions` y añadir `--strict-embeddings`; (5) `precompute_embeddings.py` debe embeber queries con `query_embed()` (o excluirlas) y clavear caché por `(modo, sha256)` en coordinación con `embed_query_one()`; (6) `benchmark_datasets.rs` debe ejecutar `search` + recall como promete su docstring y `benchmark_internal.rs:211` persistir su reporte fuera del `tempdir`; (7) sacar `vec.clone()` fuera del timer en `hnsw_pure.rs:59` y usar queries held-out en `incremental_bench.rs:61`. | Origen: auditoría 59 benchmarks 2026-11-22 (#03,#05,#09,#19,#34,#35,#36,#45,#52,#53) | — |
| `FIND-670` | 🟠 Alta | **El bench de cifrado CORRE y mide: p50 +31.12 %, p95 +49.94 %, p99 +92.29 % contra el objetivo `<15 %`, con la caché de desencriptado ya en el árbol — queda (a) SQ8/F16** | `benches/encrypted_p99.rs` · `evals/results/encrypted_p99_2026-11-28.json` · `src/storage/vfile.rs:185-230` · `docs/user/operations/BENCHMARKS.md` §22.5 | 🟠 3-5d (motor) | 🟠 Media | 🟡 MEDIDO (2026-11-28) — PARCIAL: número nuevo, presupuesto violado, dueño `vanta-engine` | Corrida real **3+3 intercalada** (P1,E1,P2,E2,P3,E3; GloVe-100d 25 000 × 100d, 1 000 consultas, `ENCRYPTED_P99_RUNS=1`), el bench **sin tocar una línea**: el 27/11 no compilaba por WIP ajeno en `src/wal.rs` y `vfile_crypto.rs`. Medianas: p50 **3.5047 → 4.6154 ms (+31.12 %)**, p95 **4.2320 → 6.3901 (+49.94 %)**, p99 **4.8816 → 28.8350 (+92.29 %)**; `insert` −0.9 % (sin coste medible) y `cold start` +31.34 %. **Los tres pares** dan p50 positivo (+5.77, +35.44, +31.12 %), así que el signo no depende de una corrida. **La opción (b) ya estaba aplicada** (`DecryptCache` en `vfile.rs:211`, presupuesto `total_memory/16` clampeado a `[1 MiB, 256 MiB]`, `Zeroize` en drop por FIND-618) ⇒ **una caché no elimina el AEAD por candidato**. **No comparable con §22.4**: esa serie midió el dataset sintético **1536d** que el bench usaba en 2026-10; hoy carga GloVe-100d. **El gate de bandas de §22.4 salió INCONCLUSO** (ni A ni B) porque otro carril corrió `cargo nextest` sobre el mismo `target/` durante los ~50 min: el p99 en claro va de 4.5452 a 47.3191 ms. **Deudas medidas y no atribuidas:** `flush` sale **más rápido** cifrado (−82.4 %, bimodal 0.32 vs 1.60 s en claro) sin explicación, y falta el **contador de aciertos de `DecryptCache`** que la fila pedía. **Contrato:** (a) SQ8/F16 en RAM para el paseo con AEAD exacto sólo en el re-ranking de `top_ef` (D2 autoriza el cambio de formato pre-1.0, con test que falle antes y sin fixtures viejos) + contador hits/misses/bytes + re-medir con la máquina en calma. `src/**` no se tocó: fuera de este carril. | Origen: auditoría 59 benchmarks 2026-11-22 (#17) | Ver: `FIND-906` |
| `FIND-672` | 🟡 Media | **Brecha de latencia puntual frente a `sqlite-vec` (§24) — la mitad de calidad (-2.2 pp nDCG) es fantasma de atribución: §21 es vector-only y reporta empate** | `benchmarks/agent_memory_vs_sqlite_lancedb.py:288` · `benchmarks/beir_recall_bench.py:38` · `src/index/text/` | 🟠 2-3d | 🟡 Baja | 📋 Preparado (spec 2026-12-07) | Plan de medición en `docs/dev/research/find-672-benchmark-plan.md` (7 tareas: A refutar el fantasma, M1…M4 perfilado, Q1…Q2 calidad; perfilador = samply, nativo Windows sin admin). Hallazgos: §21 es vector-only y reporta empate exacto (0.6451); el sesgo de config citado ya está corregido en HEAD; quedan asimetrías reales de durabilidad (fsync vs WAL/NORMAL) y candidatos (32 vs 5). Decisión owner pendiente: corregir esta fila, añadir harness híbrido BEIR o cerrar la mitad de calidad, advanced-tokenizer por defecto, y confirmar si `put` hace fsync. | Origen: auditoría 59 benchmarks 2026-11-22 (#42,#43) · spec 2026-12-07 | — |
| `FIND-676` | 🟠 Alta | **Ciclo cognitivo: intrusión de hechos obsoletos medida y en 0 %, pero L2 (`vanta_scene`) y L3 (`vanta_dream`) NO son medibles desde el SDK** | `benchmarks/cognitive_cycle_bench.py` · `evals/results/cognitive_cycle_bench.json` · `vanta-memory/` · `vantadb-mcp/` | 🟠 3-5d | 🟠 Media | 🟡 PARCIAL MEDIDO (2026-11-27) — el resto está bloqueado por falta de binding | **Medido (`benchmarks/cognitive_cycle_bench.py`, 0.1 min, sin dependencias nuevas):** (1) **intrusión de hechos obsoletos = 0,00 %** en `search(exclude_superseded=True)` sobre 30 escenarios de contradicción v1→v2 con `supersede`, **con control**: los mismos 30 escenarios **sin** la bandera devuelven **125** hits obsoletos ⇒ el 0 % lo hace la bandera, no un corpus vacío. (2) **aislamiento entre namespaces**: misma clave y mismo payload en 3 namespaces ⇒ **0** hits cruzados, **0** namespaces vacíos, y un namespace compartido explícito sigue devolviendo ⇒ el 0 no se logra devolviendo nada. (3) `memory_capture` acepta la sesión (`recorded_count: 1`) pero `memory_recall(text, session_id)` devuelve `None` tras 5 reintentos con espera; el docstring documenta `None` como «nada que inyectar» y `memory_capture` devuelve `cursor_ms`, así que **se reporta como inconcluso, no como bug** (convertir una carrera en un bug sería el mismo error que esta fila persigue). **Bloqueado:** `context_assemble`, `vanta_scene` (L2), `vanta_dream` (L3) y `thread_send` **no están exportados por el `Client` de Python instalado** (medido con `dir(vantadb.Client)`): son herramientas MCP de `vantadb-mcp`. Sin un binding o un arnés que hable JSON-RPC, la ganancia de compresión/precisión de L2/L3 sobre L1 crudo **no se puede certificar**, y no se certifica con una afirmación. **Lo que falta para cerrar:** exponer esas rutas al SDK (o un arnés MCP, que es `FIND-674`) y medir (a) precisión/compresión de escenas L2 y axiomas L3 sobre L1, (b) la supersesión cross-sesión con `scope="agent"`/`"team"`. `ruff` limpio. | Origen: investigación estándares industria 2026-11-22 (*MemoryAgentBench* ICLR 2026, *HaluMem* EMNLP 2026) | Ver: `FIND-906`, `FIND-674` |
| `FIND-677` | 🟡 Media | **Runner opt-in para *BEAM* Benchmark (Memoria Conversacional a Escala Extrema 100K–10M Tokens)** | `evals/` · `docs/user/operations/BENCHMARKS.md` | 🟠 3-5d | 🟡 Baja | 🆕 Pendiente (2026-11-22) | *BEAM* (100 conversaciones de 100K a 10M tokens, 2 000 preguntas en 10 habilidades de memoria — estándar 2026 en [agentmemorybenchmark.ai](https://agentmemorybenchmark.ai/) y *State of AI Agent Memory 2026*) evalúa el régimen donde las ventanas de contexto largas colapsan por coste y *lost-in-the-middle*. Acción: añadir runner opt-in compatible con los splits `100K`/`500K`/`1M`/`10M` de BEAM en modo `retrieval` (0 tokens LLM, con caché `.npz` incremental) y modo `rag` opcional, reportando recall por las 10 categorías, latencia p50/p95 y presupuesto de tokens recuperados. | Origen: investigación estándares industria 2026-11-22 (*BEAM* / *AMB*) | — |
| `FIND-678` | 🟡 Media | **Benchmark de `GraphRAG` Nativo sobre Corpus Multi-Hop Real (*GraphRAG-Bench* `arXiv:2506.02404` / *M³GQA* ACL 2025 / *MuSiQue*)** | `benchmarks/graphrag_bench.rs` · `evals/` · `src/sdk/graphrag/` | 🟠 3-5d | 🟡 Baja | 🆕 Pendiente (2026-11-22) | Hoy `graphrag_bench.rs` usa 100 nodos sintéticos sin embeddings reales ni juicios relacionales humanos. Siguiendo *GraphRAG-Bench* (`arXiv:2506.02404`) y *M³GQA* (`2025.acl-long.1478`): construir evaluación reproducible con corpus real ≥3 000–10 000 nodos y preguntas multi-entidad/multi-hop etiquetadas (ej. subset MIT/Apache de *2WikiMultiHopQA* / *MuSiQue* / *GraphRAG-Bench*), comparando `vector_only` vs `hybrid_rrf` vs `db.graphrag_search` (1–3 hops) en Support-Recall@k, latencia por hop y eficiencia real de tokens de contexto. | Origen: investigación estándares industria 2026-11-22 (*GraphRAG-Bench*, *M³GQA*) | Ver: `FIND-656` |
| `FIND-679` | 🟡 Media | **Benchmark Híbrido Multi-Dominio (>10K docs) y *Reasoning-Intensive Retrieval* (*NanoBEIR* + *BRIGHT* `arXiv:2407.12883` + *VectorDBBench* Filtered/Streaming)** | `benchmarks/beir_recall_bench.py` · `benches/acorn_filtered_search.rs` | 🟠 2-3d | 🟡 Baja | 🆕 Pendiente (2026-11-22) | Ampliar la validación IR más allá de `SciFact` (5 183 docs): (1) incluir datasets BEIR con `>10 000` documentos (`FiQA` 57K, `Quora`/`FEVER` subset) forzando navegación HNSW real; (2) incorporar splits de código y depuración técnica de **BRIGHT** (`arXiv:2407.12883`, estándar de retrieval intensivo en razonamiento directamente aplicable a memoria de código en AI-IDEs); (3) añadir un perfil estilo **VectorDBBench 1.0** que mida simultáneamente QPS/Recall bajo filtro de metadatos (1%–50% selectividad con embeddings reales, no iid sintéticos) e ingesta streaming concurrente. | Origen: investigación estándares industria 2026-11-22 (*BRIGHT*, *VectorDBBench 1.0*) | Ver: `FIND-672` |
| `FIND-680` | 🟡 Media | **Benchmark WASM en Navegador Real (Playwright: Memory vs IndexedDB vs OPFS Worker) + Crash-Kill9 Undo Recovery & HTTP Server Concurrent p99** | `vantadb/wasm/` · `vantadb/ts/bench/` · `benches/crash_recovery.rs` · `vantadb-server/tests/benchmarks.rs` | 🟠 2-3d | 🟡 Baja | 🆕 Pendiente (2026-11-22) | Cerrar tres huecos operativos de infraestructura: (1) ejecutar en Chromium headless vía Playwright un benchmark real de cliente web comparando `in-memory`, `IndexedDB` y `OPFS SyncAccessHandle` en Web Worker (tiempo de cold-load de snapshot, persistencia de 10K vectores, p50/p99 de búsqueda y 0 ms de bloqueo de UI thread — estándar client-side DB 2026); (2) extender `benches/crash_recovery.rs` con procesos hijo terminados abruptamente (`kill`) en mitad de transacciones multi-chunk `T54` con vectores 384d para medir el tiempo real del *undo pass* + carga de imagen HNSW; (3) medir p50/p95/p99 por petición bajo concurrencia real (64–256 clientes, con y sin TLS/RBAC) en `vantadb-server` y publicarlo en `BENCHMARKS.md`. **Medición:** `rg -ln playwright vantadb/wasm` → `e2e/e2e-persistence.mjs` presente; `benches/crash_recovery.rs` existe (2026-12-12).| Origen: auditoría 59 benchmarks (#22,#38,#50) + investigación Browser OPFS 2026 | — |

---

## 📥 Alta 2026-11-23 — Auditoría Pre-Release 1-Dic: Integración Scopegrain (`VB-*`), Higiene SemVer/Regla-11, Reconciliación Notion y Extracción

> Origen: Auditoría integral pre-lanzamiento (`01f49309c`) cruzando `HEAD` contra las peticiones de integración de **Scopegrain `v0.1.1`** (`VB-1..VB-22`), el árbol completo de **Notion (`VantaDB Docs` + decisiones `Negent Mind`)**, la revisión estructural de módulos (`A1..E3`) y los 43 backlogs de extracción (`docs/dev/extraccion/`).

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-689` | 🔴 Crítica | **Guardrail de transferencia GitHub `ness-e/Vantadb` → `NegentMind/vantadb` (Trusted Publishing OIDC en crates.io/PyPI, manifests, fórmulas y badges)** | `Cargo.toml` · `vantadb-python/pyproject.toml` · `vantadb/ts/package.json` · `vantadb/native/package.json` · `release-plz.toml` · `Formula/vantadb.rb` · `README*.md` | 🟡 4h | 🔴 Alta | ⏸️ Bloqueada: decisión de fecha exacta de transferencia del owner | La decisión D2/H2 en Notion prevé transferir el repositorio a la organización `NegentMind` para el lanzamiento del 1–4 Dic. Cambiar `repository_owner` invalida inmediatamente el OIDC Trusted Publishing de `crates.io` y `PyPI` si no se actualizan primero los publishers en ambos registros y todas las URLs canónicas del repo. Acción: preparar script/checklist atómico de cambio de org y no ejecutar la transferencia en mitad de un PR `release-plz-*`. **Medición:** `git remote get-url origin` → `https://github.com/ness-e/Vantadb.git` (la transferencia a `NegentMind` no se ejecutó; 2026-12-12).| Origen: cruce Notion `Negent Mind` D2/H2 vs `docs/dev/workflow/PUBLISH.md` | — |
| `FIND-691` | 🟡 Media | **Épicas post-`v0.10.0` derivadas del corpus de extracción confirmadas como gaps reales en `HEAD` (`DeliveryLedger`, cuotas `ContextBudget`, navegación subárbol, derivados CAS, `MergeOp`)** | `vanta-memory/src/context_engine/` · `vanta-memory/src/core/` · `src/sdk/` · `docs/dev/extraccion/transversal/CONSOLIDATED.md` | 🔴 2-4sem | 🟡 Baja | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Verificado que los 3 defectos P0 (`MEMG-27`, `FIND-640`, `MEMG-28`) ya están cerrados en `HEAD`, quedan como evoluciones arquitectónicas limpias para `v0.11.0+` (diseño propio en Rust bajo `/spec` tras validar `LICENSES.md`): (1) `DeliveryLedger` (`Selected\|Rendered\|Delivered`, `F4/C8`); (2) cuotas por categoría + redistribución + `DiscardReason` en `context_engine` (`F3/C7`); (3) navegación jerárquica por subárbol/`ContextId` (`F1/C4`); (4) derivados versionados con publicación CAS por revisión (`F2/C5`); (5) `MergeOp` declarativo con guard anti-replay (`F5/C6`). | Origen: cruce `CONSOLIDATED.md` / `Backlog-OpenViking` contra `HEAD` 2026-11-23 | Dep: `FIND-690` |

## 📥 Alta 2026-11-23 — MCP autosuficiente + `vanta-memory` (wiring L0→L3, opciones A y B)

> Origen: diagnóstico del MCP `vantadb` del 2026-11-23 (`opencode.log` 16:42:11Z exit 0 / 17:36:01Z exit 255) + pedido del owner de tener (A) writer HTTP con MCP en modo proxy y (B) MCP autosuficiente con el scheduler de `vanta-memory` dentro del proceso `--mcp`, con el ciclo L0→L3 completo. Orden de ataque recomendado: `MCP-42` → `WIRE-19` → `MEM-71` → `MCP-43` → `MCP-44` → `MCP-47` → `MCP-48` → `MEM-72`/`MEM-73`. Si el scope de `v0.10.0` aprieta, `MCP-47`, `MCP-48` y `MEM-72` son los candidatos a diferir a `v0.11.0` sin bloquear las opciones A/B.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
## Media 2026-11-24 - Cierre del bloque gates v0.10.0 (residuales de FIND-485 / FIND-707)

Filas creadas al cerrar el run de gates v0.10.0 (commits `51c038efd`, `d0df55c2b`). Son deuda aditiva: no bloquean el release del 1-dic.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-24 - Higiene de gates locales (derivadas del cierre de Fase 1)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-25 - Flaky bajo carga que contamina el baseline de mutación (derivada de FIND-717)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-26 - Los ids de escena/persona no son nodos del grafo: la arista de linaje nunca se crea (derivada de FIND-747)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-26 - Los 70 `unsafe` de `src/**` siguen sin veredicto por sitio (derivada de FIND-152)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-26 - Sin backfill de aristas de linaje para los records previos (derivada de FIND-756)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Baja 2026-11-26 - Las cifras y las sondas del harness no son reproducibles desde el repo (cierre de H-02-H-07)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-26 - Dos jobs de HEAVY fallan sin dejar log y nadie sabe por que (derivada del inventario de workflows)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-26 - Dos contexts que no pueden satisfacerse como required: CERT fuera del ruleset y Adapter compat sin expandir

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-791` | 🟡 Media | **`Linux Snapshot Certification` **no es required**, así que el bug del contador pudo haber pasado verde; y `Adapter compat` exporta el nombre **sin expandir la matrix**, así que si algún día fuera required **jamás** satisfaría** | ruleset `23692587` · `.github/workflows/snapshot-certification.yml` (`on.push.paths`) · `.github/workflows/ci-fleet.yml` (`name: Adapter compat` con la matrix sin expandir) | 🟡 no medido | 🟡 Media | 🟡 Pendiente (2026-11-26) | Dos casos de la misma clase, medidos por el monitor de `dca7d5818`. **(a)** La lane de certificación de snapshots **no está en el ruleset** de `develop`, así que el contador roto de `FIND-785` —que daba **0 de 42**— habría pasado inadvertido si nadie mirase el run. **Pero añadirla no es trivial:** su `on.pull_request` tiene un filtro de `paths` de ~20 entradas, así que en cualquier PR que no las toque el context quedaría **ausente** (deadlock `FIND-765`) — y quitarlo cuesta **214 tests en 7 fases** por PR, un coste **no medido**. Es la misma decisión que `FIND-770` (570 s vs 9062 s) y merece la misma medición. **(b)** `Adapter compat` publica el literal de la matrix (dos `${…` sin expandir): hoy no es required y no duele, pero el nombre real del check **nunca** existe, así que el día que alguien lo añada al ruleset se quedará esperándolo para siempre. **Contrato:** (a) medir la wall-clock de la lane y decidir con el número: required + filtro fuera (con guard interno, patrón `FIND-770`), o declarar por escrito que no se exige y por qué; (b) expandir el nombre del check de `Adapter compat` a un literal por combinación, o aceptar que nunca será required y decirlo en el workflow. **Caso de prueba:** un PR que no toque ninguna ruta de `paths` debe reportar el context (verde, rojo o `skipped`) o el ruleset no debe exigirlo. | Origen: monitor de `dca7d5818` (2026-11-26) | Ver: `FIND-787`, `FIND-765`, `FIND-770`, `FIND-785` |

## Media 2026-11-27 - UT-03: el docstring del filtro enseña la composición racy (el primitivo atómico ya existe)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## Media 2026-11-27 - TU-04: el modo Monitor del TUI no muestra nada y su mensaje miente

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-27 - El tag del indice de texto es reversible por diccionario: falta k_blind

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-29 - Dos tests de vantadb-mcp se contaminan por estado global

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Baja 2026-11-30 - Mojibake CP437 en tests de src (ex FIND-265)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-30 - EGO-07 quedo sin cobertura en CI

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-11-30 - El cap de cardinalidad apaga la puerta de FIND-906

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-30 - La inferencia de "un solo namespace" no es una prueba

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-11-30 - El soak sigue rojo por el fallback de pagina corta

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-30 - Nadie crea el wiki que wiki_ingest exige

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-11-30 - La fase cifrada no selecciona los tests del indice de texto

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-11-30 - El indice no expone si se reconstruyo

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-11-30 - El worktree de un fichero compartido no es de nadie

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-11-30 - El soak sigue en 8,66x contra una vara de 2x

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-01 - 9 tests fallan solo en paralelo

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-01 - El golden de la API publica solo se verifica en main

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-01 - El helper verifica despues de crear el commit

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-01 - La cache de embeddings no acierta en memory_recall

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-01 - memory_recall 23,6 s contra memory_search 11 ms

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-01 - El ensamblado lexico+RRF es el 46 por ciento

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-01 - Dos tests mutan la clave de entorno sin serializar

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-01 - La hidratacion de candidatos lo paga todo

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-01 - El perfil dev llena el disco

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-01 - Clippy all-features falla por crate

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-01 - FIND-935

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-01 - FIND-936

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-01 - FIND-937

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-01 - El gate Rust del pre-push juzga el worktree entero

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-01 - El calentador no tiene telemetria

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-01 - Un cancelled de infraestructura enciende un required

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-01 - El downstream tambien juzga el arbol

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-01 - El fmt del pre-commit juzga el arbol

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Onboarding 2026-12-02 - Deuda descubierta en la revision completa

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Build y harness 2026-12-02 - el pre-push compilaba en serie

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Release 0.10.0 2026-12-02 - lo que el PR #295 destapo

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-953` | 🟠 Alta | **`Public API Snapshot` usaba `toolchain: nightly` FLOTANTE y sin `VANTADB_PUBLIC_API_TOOLCHAIN`: cualquier PR a `main` fallaba con 11176 lineas de diff falso** | `.github/workflows/ci-rust.yml` (`:424` toolchain, `:430` step) · contraste: `public-api-golden` (`:530`, `:547`) si estaba pineado | 🟡 15 min | 🟠 Alta | 🟢 MEDIDO (2026-12-02) - arreglado; se confirma en el siguiente run del PR | **El defecto es `FIND-931` en el job hermano.** `FIND-931` pineo `public-api-golden` a `nightly-2026-10-01` y le paso `VANTADB_PUBLIC_API_TOOLCHAIN`, pero `Public API Snapshot` (job distinto, mismo test) se quedo con `toolchain: nightly` flotante y sin el env. **Medido en el PR #295:** `11176` lineas de diferencia, todas auto-traits nuevos (`impl core::marker::UnsafeUnpin`, `impl !core::panic::unwind_safe::RefUnwindSafe`), **cero cambios reales de superficie**. Consecuencia: **ningun PR a `main` podia pasar ese check** desde que salio un nightly posterior al pin, con independencia de su contenido - el gate media el calendario, no la API. **Arreglo:** mismo pin en los dos sitios del job (`toolchain: nightly-2026-10-01` + `env.VANTADB_PUBLIC_API_TOOLCHAIN`), y `--no-tests=fail` anadido para que un verde vacio no tape el cambio. **Verificacion:** `actionlint` exit 0. | Origen: PR #295 (2026-12-02) · misma clase que `FIND-931` | Dep: `FIND-925`, `FIND-931` |
| `FIND-954` | 🟡 Media | **el gate de packaging exigia que las 5 fuentes dijeran la MISMA version, cuando dos de ellas describen cosas distintas**: `workspace`/npm son la version en desarrollo, Homebrew/winget son el ultimo release publicado | `scripts/docs/check-packaging-versions.mjs` (`SOURCES`, `evaluate`) | 🟡 1h | 🟡 Media | 🟢 MEDIDO (2026-12-02) - arreglado, self-test 13/13 | **Medición:** el defecto se manifesto al preparar `0.10.0`: subir `[workspace.package]` a `0.10.0` deja Homebrew y winget en `0.9.0` (correctamente: sus tarballs y su sha256 son los de `v0.9.0`), y el gate fallaba por discrepancia. **El arreglo facil era el equivocado**: bumpear la formula y el manifiesto a `0.10.0` sin assets es exactamente el P0 que el gate se creo para cazar (una formula diciendo `0.10.0` con los hash de `0.9.0`). **Diseno nuevo:** `group: "dev"` (`Cargo.toml`, `vantadb/native/package.json`) y `group: "release"` (`Formula/`, `packaging/homebrew/`, `packaging/winget/`). Dentro de un grupo, discrepar es **fallo** (conserva el P0 original: formula `0.10.0` vs winget `0.9.0` sigue fallando); entre grupos, discrepar es **nota**, con el motivo escrito. El mensaje final deja de imprimir `null` y resume por grupo. **Verificacion:** `--self-test` **13/13**, gate real `exit 0` con `OK: release 0.9.0 · dev 0.10.0 — each group is internally consistent`. | Origen: bump de `0.10.0` (2026-12-02) | Dep: `FIND-951` |
| `FIND-955` | 🟡 Media | **`Build Python wheel (linux-x86_64)` falla porque `sccache` no existe en la imagen manylinux de maturin** | `.github/workflows/release-wheels.yml` · `release-providers.yml` · log del job `143603503078` | 🟡 1-2h | 🟡 Media | 🟢 MEDIDO (2026-12-03) - resuelto por FIND-961: run 47251204921 con linux-aarch64 SUCCESS sin sccache | **Medido en el PR #295:** `error: could not execute process 'sccache /root/.rustup/toolchains/1.95.0-x86_64-unknown-linux-gnu/bin/rustc'` -> `Caused by: No such file or directory (os error 2)` -> `maturin failed` -> `Cargo metadata failed`. El contenedor de `maturin build` (manylinux) **no trae `sccache`**, pero `RUSTC_WRAPPER` apunta a el. **No es required** (los 19 de `main` pasan sin el), pero **bloquea publicar wheels** el dia del release. **Contrato:** o se desactiva `RUSTC_WRAPPER` en la lane de maturin, o se instala `sccache` en la imagen; y un smoke que ejecute `cargo metadata` dentro del contenedor antes de compilar. | Origen: PR #295 (2026-12-02) | Dep: - |


## Harness y memoria 2026-12-02 - el techo de jobs ignoraba la RAM libre

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-956` | 🟠 Alta | **`$Jobs` se calculaba con la RAM INSTALADA, no la disponible: con 1.3 GB de commit libre, `j=4` hacia abortar rustc con `STATUS_STACK_BUFFER_OVERRUN`** | `dev-tools/verify.ps1` (`:315` `$Jobs`, `:316` el print) | 🟡 30 min | 🟠 Alta | 🟢 MEDIDO (2026-12-02) - arreglado, se confirma en el siguiente push | **Medido en dos pushes consecutivos (2026-12-02).** Con 31.8 GB instalados, `$Jobs` valia **4**; en la maquina habia **5.5 GB de RAM libre y 1.3 GB de commit libre**. Resultado: `cli-probes` y `consumo guard (check --benches)` murieron con `memory allocation of 2097152 bytes failed` y `exit code 0xc0000409 (STATUS_STACK_BUFFER_OVERRUN)` - **OOM del compilador, no un fallo de codigo** (`check`, `clippy`, `audit` y `deny` pasaron en las dos corridas). **La respuesta facil era ir saltando gates con `SKIP`**: se salto `cli-probes` y el siguiente paso cayo igual, que es el antipatron que el propio hook advierte. **Causa raiz:** `FIND-951` subio `build-jobs` de 1 fijo a `$Jobs`, y `$Jobs` solo mira `TotalPhysicalMemory`. Cambio un eje por otro: gano tiempo de pared, perdio techo de memoria. **Arreglo:** techo por memoria LIBRE (`Win32_OperatingSystem.FreePhysicalMemory`): `< 6 GB` -> 1 job, `< 10 GB` -> maximo 2, y el print del harness ahora dice `(free XGB)` para que la decision sea visible. **Contrato:** ningun paso del gate debe abortar por OOM; si la maquina no da para 4 compilaciones, el harness lo decide, no el `SKIP` del operador. | Origen: pushes del 2026-12-02 · consecuencia directa de `FIND-951` | Dep: `FIND-951` |


## Harness 2026-12-02 (3) - el sincronizador de versiones no corre en local

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## Harness 2026-12-02 (4) - los Cargo.lock de los crates standalone

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## Release 0.10.0 2026-12-03 - el flag que mantenia rojo el gate de API

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-960` | 🟠 Alta | **`--release-type minor` en un crate `0.x` le dice a cargo-semver-checks que trate el release como PARCHE: el gate de API llevaba rojo con cualquier cambio real** | `.github/workflows/ci-rust.yml` (`:406` el run, `:334-353` el comentario que citaba la escala equivocada) | 🟡 30 min | 🟠 Alta | 🟢 MEDIDO (2026-12-03) - arreglado y verificado con el tool real | **El defecto es de vocabulario, no de codigo.** El comentario del job decia *"minor es el nivel correcto para un crate pre-1.0: bajo reglas 0.x, el bump MINOR (0.9 -> 0.10) es el que puede llevar breaking"*. Eso es **cierto en la especificacion semver**, pero `--release-type` se interpreta en la escala DEL TOOL: su README (`required-update`) dice `major` = `0.5.2 -> 0.6.0` y `minor` = `0.5.2 -> 0.5.3`. O sea, para la herramienta el bump `0.9 -> 0.10` **es "major"**, y pasarle `minor` le pedia tratar un release con 14 breaking como un parche. **Medición:** con cargo-semver-checks 0.49.0 contra crates.io `cargo semver-checks -p vantadb --default-features` -> `Checking vantadb v0.9.0 -> v0.10.0 (major change)` + `Summary no semver update required` + **exit 0**. Y `--release-type minor` -> `Summary semver requires new major version: 14 major and 0 minor` + exit 1. Con lo que **`0.10.0` es correcto y `1.0.0` NO hace falta** (la afirmacion contraria, hecha el 2026-12-03 leyendo el resumen con semantica de 1.x, era falsa). **Arreglo:** quitar el flag y dejar que derive del par de versiones (`Cargo.toml` vs baseline), que ademas sobrevive al proximo bump (`0.11.0` no exigira tocar nada). **Verificacion:** `actionlint` exit 0; `grep '^\s+run:.*release-type'` -> 0. AVISO para el proximo lector: el comentario nuevo lleva las dos salidas literales y la nota "no re-anadir un release-type para obtener verde". | Origen: PR #295 + main `19c98a9af` (2026-12-03) | Dep: `FIND-931`, `FIND-953` |


## CI/CD 2026-12-03 - la cache de Rust se desaloja a si misma

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-961` | 🟠 Alta | **`use-sccache` estaba ON por defecto en 11 workflows: miles de entradas pequeñas llenaban la cache de 10 GB y expulsaban el `target/` de `rust-cache`, asi que 6 de 7 jobs pesados compilaban en frio** | `.github/actions/rust-setup/action.yml:40-43` (el default) · 11 workflows que no lo declaran · `ci-rust.yml:250` (993 entradas/dia ya documentadas) | 🟡 0,5h | 🟠 Alta | 🟢 MEDIDO (2026-12-03) - default cambiado; se confirma tras purgar la cache | **Medición, toda por API (`gh api .../actions/cache/usage` y `.../actions/caches`), sin compilar:** cache en uso **12,41 GB** sobre el presupuesto de **10 GB** de GitHub; **1 439** entradas activas, de las que **294 de 300** muestreadas eran `sccache/<...>` (una por unidad de compilacion). **El sintoma que lo confirma:** `Clippy` (job `144054026039`) imprime **`No cache found.`** y compila **154 crates en frío**, gastando **746 s de sus 797 s**; y **1 de cada 7** jobs pesados restauro cache (Linux ✗, macOS ✗, Clippy ✗, ASan ✗, Miri ✗, Coverage ✗, Windows ✓). **Mecanismo:** sccache escribe ~1000 entradas pequeñas al dia; cada una toca el LRU, y la entrada grande que `rust-cache` necesita cae al fondo y se evicta antes del push siguiente. `ci-rust.yml` ya pasaba `false` en sus 22 invocaciones; **los otros 11 workflows heredaban este default**, o sea **50 invocaciones** manteniendo el pozo lleno. **Arreglo:** `default: 'false'` en el composite, con la medicion escrita al lado y la nota de que sccache **si funciona con espacio** (31,63 % de hits medidos en `Cross-language conformance` el mismo dia) - asi que se reactiva selectivamente **despues** de sanear, no antes. **Verificacion pendiente:** tras purgar, `gh api .../actions/caches` debe dar **0 entradas `sccache/*`** y los jobs pesados deben imprimir `Cache restored successfully`. | Origen: auditoria CI/CD 2026-12-03 | Dep: `FIND-951`, `FIND-956` |


## CI/CD 2026-12-03 (2) - clippy serializaba 11 jobs

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-962` | 🟠 Alta | **11 jobs declaraban `needs: [fmt, clippy, secret-scan]`: 15 jobs arrancaban en el minuto 15,7 exacto y `CI: Rust` pagaba 13,3 min de espera pura por push** | `.github/workflows/ci-rust.yml` (`:646`, `:692`, `:736`, `:941`, `:1041`, `:1103`, `:1293`, `:1334`, `:1373`, `:1476`, `:1593` antes del cambio) | 🟡 1h | 🟠 Alta | 🟢 MEDIDO (2026-12-03) - arreglado; se confirma en el siguiente push | **Medición:** sobre el timeline real del run `47048406492`: `Clippy Lints` ocupa de **02,4 a 15,7 min**; `Tests (Linux)` empieza en **15,7**; `Tests (Windows)` **15,7**; `Tests (macOS)` **15,8**; y **Miri, ASan, Coverage, Release Combo, Feature Combo, Embedding×2 y No-embedding empiezan todos en el minuto 15,7**. **Quince jobs esperando a un lint que no produce ningun artefacto que ellos consuman**: el `needs` no compraba nada y costaba 13,3 min de reloj por push (11 × 13,3 = **146 job-min**). **Arreglo:** `clippy` sale de los 11 `needs` (quedan `[fmt, secret-scan]` o `[fmt]`). **`clippy` SIGUE required y SIGUE vigilado** porque `tests-guard` (`:853`) lo conserva en su `needs` y es quien convierte su rojo en veredicto sobre el commit. **Verificacion:** `actionlint` exit 0; `grep 'needs:.*clippy'` deja **solo `tests-guard`** (el otro hit es el comentario que explica el cambio). **Metrica a confirmar:** `CI: Rust` wall de **42,3 a <30 min** en los 3 siguientes pushes verdes. | Origen: auditoria CI/CD 2026-12-03 | Dep: `FIND-961` |


## CI/CD 2026-12-03 (3) - la cache la llenaba rust-cache, no sccache

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-963` | 🟠 Alta | **`rust-cache` guardaba 29 entradas y 11,78 GB con duplicados por hash de entorno, y ningun job usaba `save-if`: el presupuesto de 10 GB se desaloja a si mismo** | `.github/actions/rust-setup/action.yml` (inputs nuevos `save-if` :81 y `env-vars` :85, reenviados en :141-142) · `ci-fleet.yml:99,146,509` · `docs-gates.yml:680` · 20 `shared-key` declarados, **0 con `save-if`** | 🟡 2h | 🟠 Alta | 🟢 MEDIDO (2026-12-03) - aplicado; se confirma en el segundo push | **Medición:** tras purgar 1 408 entradas de sccache, `1 408 entradas sccache = 0,63 GB` (~450 KB cada una) frente a **`29 entradas rust-cache = 11,78 GB`** (~400-680 MB cada una). **Es decir: `sccache` era churn, no tamaño** - apagarlo (`FIND-961`) libera medio giga, no diez. El pozo lo llena `rust-cache`, y lo llena **con duplicados**: la misma `shared-key` aparece dos y tres veces con distinto hash de entorno (`rustdoc` 474 MB ×2, `doctests` 511 MB ×2, `fleet-providers` 469 MB ×3, `python-examples` 231 ×2 + 228 + 227, `doc-examples` 231 ×2). GitHub solo evicta por LRU, y como el total supera 10 GB **lo que se evicta es la entrada que alguien acaba de escribir**. **Arreglo en dos partes:** (B) el composite pasa `env-vars` vacio a `Swatinem/rust-cache`, lo que **fija la clave y colapsa las variantes** (29 → ~20 entradas, 11,78 → ~8 GB, por debajo del presupuesto); (A) `save-if: 'false'` (restore-only) en los 4 jobs que no amortizan una entrada de 400-680 MB: `fleet-providers` (**3 × 469 MB = 1,4 GB, el mayor desperdicio del repo**, y solo hace clippy de 3 providers), `rust-examples` (3 × ~415 MB), `python-examples` (4 × ~230 MB) y `doc-examples` (2 × 231 MB). **Verificacion:** `actionlint` exit 0 en los 21 workflows; `grep save-if` da los 4 jobs + el composite. **Metrica a confirmar en el segundo push:** `gh api .../actions/cache/usage` por debajo de 8 GB y `Cache restored successfully` en `Clippy`. | Origen: auditoria CI/CD 2026-12-03 · corrige el diagnostico de `FIND-961` | Dep: `FIND-961` |


## CI/CD 2026-12-03 (4) - los dos lanes muertos: un permiso que no se propago

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-964` | 🟠 Alta | **`ci-gate.yml` paso a pedir `contents: read` y sus dos llamadores siguen concediendo solo `checks: read`: GitHub rechaza el workflow entero al arrancar, asi que HEAVY y NIGHTLY llevan ~9 runs sin ejecutar NADA** | `.github/workflows/ci-gate.yml` (`permissions:` gano `contents: read`) · llamadores: `nightly.yml:101-103` y `certification.yml:96-98` | 🟡 30 min | 🟠 Alta | 🟢 MEDIDO (2026-12-03) - arreglado; se confirma con un `workflow_dispatch` | **El sintoma:** `HEAVY: Certification` y `NIGHTLY: Heavy Certification Subset` dan `startup_failure` **sin jobs**, ni siquiera en el `schedule`. `gh run view` dice *"This run likely failed because of a workflow file issue"*, que es cierto y no dice cual. **Medición:** la que lo acota: `gh run list --workflow=nightly.yml --limit 12` -> el ultimo **success** es `2026-12-01T23:25 [schedule] c634e53` (main de antes del merge); **todos** los runs desde el **2026-12-02T15:58** (`fb20dd5`, ya de develop) son `startup_failure`, y el `schedule` del 12-03 04:33 (`19c98a9af`, ya main) tambien. O sea: **el merge del PR #295 introduce el defecto**, no es infraestructura ni un runner caido. **La causa, en el diff:** `git diff c634e5329 19c98a9af -- .github/workflows/ci-gate.yml` muestra que al bloque `permissions:` del reusable se le anadio **`contents: read`**, mientras los jobs que lo invocan conservaban `permissions: { checks: read }`. Un `uses:` local **no puede recibir mas permisos de los que el llamador concede**, y GitHub lo rechaza en la validacion previa: de ahi el `startup_failure` sin jobs, y de ahi que `actionlint` (que valida sintaxis, no la relacion permiso-llamador) siguiera verde. **Arreglo:** `contents: read` anadido a los `permissions:` de los dos jobs llamadores. **Verificacion:** `grep` de los llamadores -> los 2 conceden `contents: read`; `actionlint` exit 0. **Confirmacion pendiente:** un `gh workflow run nightly.yml` debe producir un run con jobs, no `startup_failure`. **Por que importa mas que las optimizaciones:** estos dos lanes son la cobertura pesada (tests, benches, chaos, fuzz) y llevaban **dos dias sin medir nada** mientras el tablero los mostraba como workflows existentes. | Origen: merge PR #295 (2026-12-02) · detectado en la auditoria CI/CD 2026-12-03 | Dep: `FIND-940` |


## Harness 2026-12-03 - el validador de filas corre antes del commit

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-965` | 🟡 Media | **H-02 validaba el campo `Medición:` DESPUES de crear el commit: seis commits del 2026-12-03 se crearon y luego se rechazaron por escribir el campo de otra forma** | `dev-tools/git-commit-isolated.ps1` (bloque nuevo tras `FIND-792`, antes de `commit-tree` en `:731`) · contraste: `check-harness-contract.mjs` (`medicion H-02`, post-commit) | 🟡 30 min | 🟡 Media | 🟢 MEDIDO (2026-12-03) - probado con un rechazo real | **Medición:** seis commits del 2026-12-03 (`0a82a4b0e`, `dbbedf0ef`, `957d88733`, `90bbcd732` y dos mas) se crearon correctamente y el helper imprimio `FAILED` despues, porque la fila escribia `Medicion,`, `Medición sobre` o `Medición tras` en vez del literal `Medición:` que exige H-02. Cada uno costo un segundo commit de correccion, y **ninguno se pudo deshacer** (la regla prohibe `amend`). **Arreglo:** el helper comprueba, **antes de `commit-tree`**, que toda fila NUEVA del Backlog (ID presente en `$treePlanned` y ausente en `$headBefore`) contiene `Medición:`. Reutiliza `Get-BacklogRowIds` y el mismo patron que `FIND-792` (`$preCommitRefusal` + `throw`). **Prueba real, no simulada:** se anadio una fila `FIND-999` sin el campo y se intento commitear -> `REFUSED (FIND-926b): new Backlog row(s) without the canonical 'Medición:' field` + `HEAD did not move: it is still 227dd25f3` + `this script created no commit`. Se revertio la fila y el arbol quedo limpio. **Nota:** es la mitad barata de `FIND-926` (que sigue abierta para mover la verificacion de **expectativas** antes del commit, no solo la de filas). | Origen: 6 commits del 2026-12-03 | Dep: `FIND-926` |


## CI/CD 2026-12-03 (5) - el pre-push duplicaba CI

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-966` | 🟠 Alta | **~9 de cada 10 pasos del pre-push duplican un job de CI, y 8 de ellos son required en `develop`: el hook pagaba ~40 min por lo que CI ya impone para mergear** | `.githooks/pre-push` (`:352`, bloque nuevo antes del `if [ "$RS_CHANGED" -eq 0 ]`) · `dev-tools/verify.ps1` (los 5 steps) | 🟡 1h | 🟠 Alta | 🟢 MEDIDO (2026-12-03) - aplicado; se confirma en el siguiente push | **Medición:** el mapeo paso->job de CI da `check`→`Clippy Lints`, `clippy`→`Clippy Lints`, `audit`→`Security Audit`, `deny`→`Dependency Policy Check`, `nextest`→`Tests (Linux)`, `public_api`→`Public API Golden`, `docs-coverage`→`Coverage`, `cli-probes`/`consumo-guard`→sus jobs. **8 de esos son required en `develop`**, o sea que el merge no puede ocurrir sin ellos. El propio fichero declara el coste: *"el resto de este hook mide Rust (~40 min) que ya estaba verde"*. Lo que **no** duplica nadie, y por eso se conserva: `readiness` (14 s, cubre los 3 reds que costaron ciclos de 60 min) y `fmt-range` (por rango, FIND-762). **Arreglo:** modo rápido por defecto que conserva **check + audit + deny + public_api + backup-verification** (baratos y con valor por segundo: `check` dice si compila, `public_api` es el único detector barato de una ruptura de API) y difiere a CI los caros (`clippy`, `nextest`, `docs-coverage`, `cli-probes`, `consumo-guard`). `VANTADB_PREPUSH_FULL=1 git push` restaura el gate completo. No se inventa mecanismo: `PS_SKIP` y `skip_gate` ya existían. **Verificación:** `bash -n .githooks/pre-push` **exit 0**; los 5 nombres del `-Skip` existen como step en `verify.ps1` (`Skip-Step "X"` presente en los 5). **Métrica:** duración del próximo push con Rust en el rango (hoy ~40 min; objetivo <8 min). **Riesgo declarado:** un fallo que sólo `clippy` o `nextest` verían ya no bloquea el push local; lo caza CI, y `develop` tiene bypass, así que un push rojo puede aterrizar. Es el precio de no duplicar 40 min, y es reversible con una variable. | Origen: auditoria CI/CD 2026-12-03 | Dep: `FIND-962`, `FIND-963` |


## CI/CD 2026-12-03 (6) - el delta de la API se mide, no solo se compara

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-967` | 🟠 Alta | **`public-api-golden` corria en develop a 2,8 min pero solo decia "coincide": si el contribuyente regeneraba el golden, el gate salia verde y nadie sabia QUE habia desaparecido** | `scripts/docs/check-api-delta.mjs` (nuevo) · `.github/workflows/ci-rust.yml:590-594` (el step) y `:545` (`fetch-depth: 0`) | 🟡 2h | 🟠 Alta | 🟢 MEDIDO (2026-12-03) - probado contra el rango real del PR #295 | **Medición:** en el PR #295, `Semver Checks` (main-only) descubrio **14 clases de breaking** — `mod vantadb::engine` eliminado, `EngineStats`, `SourceKey`, campos pasados a `doc(hidden)` — **despues de 1 193 commits**, cuando el PR llego a `main`. Pero el golden ya estaba en develop desde FIND-925 y `git diff` de ese fichero **ya contenia la respuesta**; ningun paso la leia, y como el gate compara el golden commiteado contra el generado, regenerarlo lo ponia verde. **Arreglo:** `check-api-delta.mjs` lee `git diff --unified=0` del golden contra el SHA base del PR, normaliza el espaciado (para no leer un reordenamiento como borrado) y separa **BREAKING** (lineas eliminadas sin equivalente anadido) de **ADDITIVE**, nombrando cada una. `--strict` lo convierte en bloqueante; por defecto **informa**, porque en develop romper es trabajo normal pre-release y el veredicto duro lo da `Semver Checks` en el PR a main. Steps: 4 (0 sin delta, 1 breaking+`--strict`, 2 no evaluable — nunca un pase). **Prueba real, no simulada:** `--self-test` **6/6**; y contra el rango del merge (`--base c634e5329`) reporta **215 breaking / 765 additive**, nombrando `pub mod vantadb::engine`, `pub mod vantadb::columnar` y las firmas de `advanced_tokenizer_config`. **Verificacion:** `actionlint` exit 0; `fetch-depth: 0` en el checkout de ese job (`:545`) para que el SHA base exista en el clon. | Origen: auditoria CI/CD 2026-12-03 · cierra el hueco de `FIND-925` | Dep: `FIND-925`, `FIND-960` |


## CI/CD 2026-12-04 - el cuelgue de 50 minutos

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-968` | 🟠 Alta | **`[profile.audit]` no tenia `global-timeout` ni `retries`: un cuelgue de 50 min en `Tests (Linux)` dejo un rojo que no nombra ningun test, y un flake es rojo duro** | `.config/nextest.toml` (`[profile.audit]`, `global-timeout` y `retries` nuevos) | 🟡 15 min | 🟠 Alta | 🟢 MEDIDO (2026-12-04) - aplicado; el techo se confirma si vuelve a colgarse | **Medición:** el job `Tests (Linux)` del run `47252290764` (job `144784975276`) corrio de **03:05:15 a 03:55:16 = 50 minutos**, con el step `Run tests (Audit profile, core)` en **`-` (sin conclusion)** y los cuatro siguientes igual. El commit anterior (`d4352c2d7`), con el **mismo codigo** - la unica diferencia era una fila del Backlog -, paso en ~10 min. **Es un cuelgue, no un fallo de test**: `slow-timeout = { period = "60s", terminate-after = 3 }` mata tests individuales, pero no habia techo para el PASO, asi que el unico limite era `timeout-minutes: 60` del workflow - 50 min de runner para un rojo sin nombre. **Arreglo:** `global-timeout = "30m"` (techo propio de nextest, >= 0.9.100; CI instala 0.9.133) y `retries = 1` (separa FLAKY de rojo real; el junit sigue marcando el intento fallido, asi que un flake no se esconde). **Verificacion:** TOML parseado con `tomllib` -> `global-timeout: 30m`, `retries: 1`, `test-threads: 2`; el perfil `audit` es el que usan `ci-rust.yml` (Tests, Coverage) y `certification.yml`. **Metrica:** si vuelve a colgarse, el job muere a los 30 min y el junit dice en que test. | Origen: push `06265fc24` (2026-12-04) · propuesta 1 del informe del harness | Dep: `FIND-962`, `FIND-966` |


## CI/CD 2026-12-04 (2) - dos hallazgos de review, reconocidos

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-969` | 🟡 Media | **`env-vars: ''` NO fija la clave de `rust-cache`: sigue hasheando sus propias variables integradas (`RUSTFLAGS`, `CARGO_*`)** | `.github/actions/rust-setup/action.yml` (`env-vars`, description) | 🟡 15 min | 🟡 Media | 🟢 MEDIDO (2026-12-04) - comentario corregido; el arreglo funcional es opcional | **Medición:** el review de `chatgpt-codex-connector` en el PR #296 lo señalo con razón: cuando dos jobs con la misma `shared-key` difieren en una variable integrada (`RUSTFLAGS`, `CARGO_*`), `env-vars: ''` **no** la excluye del hash. **Lo que el cambio SI consiguio, medido:** `Clippy` paso de **13,3 a 2,2 min** y el pozo de 29 a 11 entradas, porque el hash EXPLICITO de entorno era el que generaba los duplicados `x2`/`x3` (`rustdoc` 474 MB ×2, `fleet-providers` 469 MB ×3). **Lo que NO consiguio:** una clave totalmente estable. **Arreglo:** el `description` decia "pins the key" y ahora dice lo que hace - "removes the EXPLICIT env hash; rust-cache still hashes its built-ins, so more stable, not fixed". **Deuda:** si se quiere la clave fija de verdad, hay que fijar tambien `RUSTFLAGS`/`CARGO_*` por job o usar `prefix-key` propio. No se hace porque el objetivo (que `Clippy` restaure) ya esta medido. | Origen: review del PR #296 (2026-12-04) | Dep: `FIND-963` |
| `FIND-970` | 🟡 Media | **el clasificador de `downstream` matcheaba solo la PRIMERA linea `error`: en Windows el fallo de `link.exe` precede al `LNK1104`, asi que un fallo de artefacto se clasificaba como veredicto** | `dev-tools/verify.ps1` (bloque `FIND-941`, ahora contra `$allOut`) | 🟡 30 min | 🟡 Media | 🟢 MEDIDO (2026-12-04) - arreglado; AST OK | **Medición:** el review del mismo PR lo señalo con razon: `$why` tomaba `Select-Object -First 1` de las lineas que empiezan por `error`, y en Windows `cargo nextest list` imprime `error: linking with link.exe failed: exit code: ...` **antes** que el `LNK1104`. Un fallo de artefacto (infra) sin `LNK` en la primera linea caia en `$realFailures` y **bloqueaba el push como si fuera un cambio roto**. Es fail-closed (no miente), pero es un falso positivo que cuesta un push. **Arreglo:** la clasificacion usa `$allOut` (la salida completa) y se anadio `link.exe failed` a la lista de infra; el mensaje al usuario sigue usando `$why`, que es el util. **Verificacion:** AST de `verify.ps1` OK; el camino se ejercita en el proximo push con `src/**` en Windows. | Origen: review del PR #296 (2026-12-04) | Dep: `FIND-941` |


## API 2026-12-04 - el registro de deltas estaba dos releases atras

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-971` | 🟠 Alta | **`COMPATIBILITY.md` documentaba los deltas aceptados contra `0.8.0`: el registro canonico que el gate y el job de semver citan por nombre estaba dos releases atras** | `docs/api/COMPATIBILITY.md` (`## Pre-release deltas`, antes `vs published 0.8.0`) | 🟡 1h | 🟠 Alta | 🟢 MEDIDO (2026-12-04) - reescrito para `0.9.0 -> 0.10.0` con los 14 lints | **Medición:** el job `Semver Checks` documenta en `ci-rust.yml` que su inventario de deltas vive en `docs/api/COMPATIBILITY.md` (*"HARD-01: rails inventory + triage of accepted deltas"*), y el `ADR Gate` remite al mismo sitio. Pero la seccion decia *"Pre-release deltas (vs published **0.8.0**)"* y describia 3 familias de la ola IQL de `0.9.0`, mientras lo publicado era `0.9.0` y `0.10.0` acumulaba **14 familias**. Un consumidor que leyera ese documento para decidir si actualizar recibia la lista de la release anterior: **peor que no tenerlo**. **Arreglo:** seccion reescrita contra `0.9.0` con las 14 familias reales del job (`module_missing`, `struct_missing`, `enum_missing`, `enum_marked_non_exhaustive`, `enum_variant_added`, `enum_discriminants_undefined_non_unit_variant`, `struct_pub_field_missing`, `enum_struct_variant_field_added`, `constructible_struct_adds_field`, `struct_pub_field_now_doc_hidden`, `inherent_method_missing`, `derive_trait_impl_removed`, `auto_trait_impl_removed`, `feature_not_enabled_by_default`), mas las dos firmas `pub` de `mcp_init` que ningun lint cubre. **Y el `Reproduce` documentaba el comando equivocado:** `cargo semver-checks check-release` sin flag no es lo que corre el job; ahora dice `cargo semver-checks -p vantadb` y explica por que `--release-type minor` daba falso rojo (`FIND-960`). **Verificacion:** `gen-index --check`, `check-docs` y `check-links` exit 0. | Origen: `ADR Gate` rojo en el PR #296 (2026-12-04) | Dep: `FIND-960`, `FIND-967` |


## Proof-of-write 2026-12-04 (5) - la gobernanza es opcional por construccion

> **Diseño:** [`2026-12-04-proof-of-write.md`](plans/archive/2026-12-04-proof-of-write.md) — contrato de admisión, clasificación, disparadores de cuarentena, strict mode, benchmark y ejemplo end-to-end.
> **Autenticidad — decisión del owner, sin fila:** sin firma criptográfica en los recibos. Prueban no-alteración (integridad + referencia a la cadena WAL), no autoría; `docs/api/WRITE_RECEIPTS.md:76` lo declara y la spec lo explicita (§0, T1).
> **El recibo cita el frame del WAL = `FIND-307`, no se duplica:** es el mismo entregable (exponer `record_hash`/posicion de `append`), ya abierto con su propia medición.
> **El flujo de revisión ya está entregado y probado** — ver `FIND-975`: `quarantine_promote`, `quarantine_reject` y `quarantine_transitions_are_audited`. Solo falta el set de disparadores.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-05 - el lock de `vantadb-ts` declara otra version del paquete vecino y el check no lo ve

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-05 - gates que miran menos de lo que anuncian (3 instancias)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-05 - 5 documentos afirman que `vantadb-node` nunca se publico (+2 numeros sin fuente)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Baja 2026-12-05 - residuo de submodule en `.opencode`

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-06 - Hallazgos descubiertos al cerrar el lote (5)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-07 — `FIND-299`: defectos medidos en el indexador de código (8)

> Origen: auditoría ejecutada contra el servidor MCP compilado desde HEAD (DB en `%TEMP%\opencode\probehome`, árbol intacto). Análisis completo, matriz externa y plan por fases: `docs/dev/research/find-299-code-indexing-analysis.md`. Los cinco primeros se **reprodujeron en vivo** (guiones `probe2`…`probe6`, re-ejecutables). Ninguno se toca todavía: registrados por decisión del owner el 2026-12-07.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Baja/Media 2026-12-08 - deudas del cierre proof-of-write (2)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Alta 2026-12-08 - análisis profundo 6 agentes: P0 (8)

> Origen: `docs/dev/reviews/2026-12-07-analisis-profundo-6-agentes.md`. Los 8 P0 se **verificaron contra HEAD el 2026-12-08** (cita + existencia del defecto). Detalle y evidencia completa en el informe.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-08 - análisis profundo 6 agentes: P1 (9)

> Evidencia del informe 2026-12-07; **sin re-auditar cada cita** (el propio informe lo declara). Verificar el `file:line` antes de actuar.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Baja 2026-12-08 - análisis profundo 6 agentes: P2 y menores (14)

> Evidencia del informe 2026-12-07; sin re-auditar cada cita. Varios se solapan parcialmente con umbrellas viejas (`FIND-759`, `CORE-03`, `FIND-671`): esta fila es la instancia concreta.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-1057` | 🟢 Baja | **`StorageEngine` es un god-object de 29 campos (`engine/mod.rs` 101 KB): un cambio de persistencia toca init/insert/maintenance a la vez** | `src/storage/engine/mod.rs` | 🟠 1-2sem | 🟢 Baja | 🆕 Pendiente | Acoplamiento estructural. **Medición:** 29 campos; `init.rs` 78 KB, `parser/mod.rs` 86 KB. **Fix:** extraer `PersistenceCoordinator` (WAL+vector store+checkpoint) y `SecondaryIndexes` en tandas separadas (no junto a un fix funcional). | Origen: informe 6 agentes 2026-12-07 (vanta-arch P2) | Ver: `CORE-03` |
| `FIND-1063` | 🟢 Baja | **`retries = 1` en audit y chaos: una carrera pasa en el reintento** | `.config/nextest.toml:104,169` | 🟢 2-4h | 🟡 Media | 🆕 Pendiente | Data races tratadas como «flake», merge verde. Va en dirección opuesta a `FIND-968` (que los añadió): la decisión es de owner. **Medición:** `retries = 1` en los dos perfiles. **Fix:** 0 retries en los perfiles que gatean concurrencia, o justificar por test. | Origen: informe 6 agentes 2026-12-07 (general P2) | Ver: `FIND-968` |
| `FIND-1064` | 🟢 Baja | **MSRV/minimal-versions es advisory (`continue-on-error`) con `rust-version = 1.95.0`** | `.github/workflows/ci-rust.yml:1335` · `Cargo.toml:843` | 🟡 4-6h | 🟢 Baja | 🆕 Pendiente | Un bump de dependencia puede subir el MSRV real sin bloquear. **Medición:** el job es advisory. **Fix:** hacerlo required o ratchet explícito. | Origen: informe 6 agentes 2026-12-07 (general P2) | Ver: `FIND-960` |
| `FIND-1065` | 🟢 Baja | **`.env.tokens` con un token vivo de Discord en claro en el workspace (gitignored)** | `.env.tokens:2` | 🟢 1h | 🟢 Baja | 🆕 Pendiente | Exposición local del secreto; no está trackeado. **Medición:** token en claro en el fichero local. **Fix:** rotar el token, moverlo a un gestor de secretos o a una variable de entorno fuera del repo. | Origen: informe 6 agentes 2026-12-07 (vanta-audit P2) | — |

## Media 2026-12-08 - la cola de cuarentena no tiene tope (1)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-08 - SkillStore fuera de la gobernanza de escrituras (1)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-08 - indexador de código: deudas y brechas vs competencia (17)

> Origen: cierre de la campaña R1-R13 (`FIND-299`, `docs/dev/tasks/FIND-299.md`). Las deudas se midieron durante la campaña; las brechas comparan con CodeGraph, codebase-memory-mcp, Graphify, SCIP y Aider.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-08 - integracion memoria-codigo, frescura y precision SCIP (6)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-08 - paridad de los bindings JS/TS antes de unificar (5)

> Origen: inventario de los 3 módulos JS (2026-12-08) y decisión D4 (paridad obligatoria antes de unificar) en `docs/dev/research/js-01-unificacion-paquetes.md` §9. Evidencia de `vantadb/wasm/src/vantadb_wasm.d.ts`, `vantadb/native/index.d.ts`, `vantadb/ts/src/*.ts`.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-10 - corte de la cadena de audit por rotacion de segmento (1)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-10 - self_index no cabe en el timeout del perfil audit (1)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-10 - sin aristas de herencia/implementacion (1)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Baja 2026-12-10 - tercera copia de la validacion de path (1)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Baja 2026-12-10 - flake en memory_scheduler bajo corrida paralela (1)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

## Media 2026-12-18 - FIND-182: la palanca real del hold es CPIndex::insert_hnsw (1)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-1105` | 🟡 Media | **`CPIndex::insert_hnsw` domina el hold de `insert_lock` (~98 %) y no se amortiza por lote** | `src/index/graph/core.rs:433` | 🟠 3-5d | 🟠 Alta | 🆕 Pendiente | El techo de ingestión es el add HNSW por nodo, no el lock ni el WAL. **Medición:** `cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- find1039_hold` (2026-12-18) → `b1_full` 3.355 ms/op vs `b1_no_hnsw` 0.0566 ms/op → HNSW ≈98.3 % del hold (camino batch, cota superior: sin existence check); `wire06_paired_ab` OFF/ON mediana 0.995× (n=10, rango 0.82–1.11×); `wal_throughput/periodic` batch 1→100→1000: 113.68→188.55→766.91 Kelem/s (el WAL sí amortiza, pero es una fracción menor del op). Acción: perfilar `insert_hnsw` (`search_layer` + `connect_layer_neighbors` + kernels de distancia) con flamegraph y atacar el hot spot. | Origen: FIND-182 (plan 2026-12-17-backlog-codigo-workspace-6) · Ver: ADR-0037, ADR-0038 | — |
