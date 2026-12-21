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
> **Total open items:** recalculado el 2026-12-21 contra `HEAD` `17cface27` (tras alta del triage `FIND-1118..1174`): **120 filas** (**112 `🟡 Pendiente`**, **5 bloqueadas**, **2 `⏸️ Icebox`**, **1 `🔵 Futuro`**) — una fila cerrada el 2026-12-21. ⚠️ **Cuidado con el censo**: un patron `[A-Z]+-[A-Z0-9]+` **pierde** los IDs con digito en el prefijo (`H3-05`, `JS-01`): este recuento usa `[A-Z][A-Z0-9]*-[A-Z0-9]+`. **Histórico:** 279 filas al 2026-11-27; **+5** el 2026-12-04 (`FIND-972..976`, sección *Proof-of-write*) → 284.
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
| `MEMG-05` | — | **Multi-escritor (CRDT/vector-clock/LWW)** | `src/` | 🔴 2-3sem | 🟠 P1 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | (**VIVA · verificado 2026-11-27.** Medición: `git cat-file -t 12ed4000` → commit (2026-10-05); ADR-0055 `status: accepted`; `rg -n "fn merge_record" src/sdk/api/memory.rs` → `:2319`; `rg -c "fn merge_record" tests/memory_multi_writer.rs` → 11 tests de convergencia; transporte/vector clocks siguen en `FIND-303`, fila presente en HEAD) Qué: resolución de conflictos multi-escritor para sync multi-device (vector clock o LWW declarado). · Por qué: hoy "el que escribe gana" — escrituras paralelas pierden datos silenciosamente. · Evidencia **[actualizada 2026-10-08]**: ADR-0055 aceptado + `Embedded::merge_record` entregado (LWW explícito + detección de conflicto + convergencia determinista 9/9); el resto vive en `FIND-303` (transporte sync, bindings, vector clocks). Esta fila queda como épica padre; el trabajo pendiente se ejecuta vía `FIND-303`. | Fuente: research §2.5 · Detalle §P1 · Dueño: vanta-arch · Master #29 · Ver: `FIND-303`, ADR-0055 | — |
| `MEMG-09` | — | **Track PI restante (MGR-23/24: grafo decisión→código→test + taxonomía)** | `vantadb-mcp/src/code.rs` | 🔴 2-4sem | 🟠 P1 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | (**CAMBIADA · verificado 2026-11-27.** Medición: slice v0 VIVO: `git cat-file -t 0905e3c5` → commit (2026-10-05), `vantadb-mcp/src/code_index.rs` (60 KB) y tool `code_index` en `:69`; `code_files` sigue sin soporte (`rg -n "not supported" vantadb-mcp/src/code.rs` → `:19`, `:327`). La **spec citada ya no está en el árbol**: `docs/dev/research/mgr-23-24-memoria-proyecto.md` la borró `7114ec20f` (2026-10-24, respaldo en Notion) — se lee con `git show 542b352a0:docs/dev/research/mgr-23-24-memoria-proyecto.md` (§0-§7); v1 sigue en `FIND-299`) Qué: memoria de proyecto/ingeniería: (a) grafo decisión→código→test (commits/issues→soluciones de referencia); (b) taxonomía de lo memorable (mapa, convenciones, ADRs, historia, dependencias, deuda, patrones de fallo). MGR-22 (repo-map/indexación incremental) = FIND-196 ya registrado; (c) [validación externa 2026-09-30] incorporar detalles de industria vs PI-1/2/3: presupuestos de carga (límites tipo Claude Code ~25KB), ranking dependiente de tarea (Aider) y hooks de verificación (OpenHands). · Por qué: el repo como identidad persistente es el caso de uso natural del grafo+memoria; ventana Kuzu. · Evidencia: Notion track PI (hub + PI-1) · `code_*` tools existen (BFS profundidad-1) pero `code_files` NO soportado. | Fuente: Notion track PI · Detalle §P1 · Dueño: vanta-arch + vanta-worker · Notion "Memoria de Proyecto e Ingeniería (track PI)" · FIND-196 | — |

### P2 — Distribución + DX (H-findings de prueba real)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `DIST-07` | — | **Bundle de backup a unidad externa** | `scripts/git-backup.ps1` | 🟢 1h | 🟡 P2 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Qué: el script de git bundle ya soporta destino externo (`-Dest`, `git-backup.ps1:22`) y advierte same-volume (`:64-66`), pero el default sigue en `$HOME\VantaDB-Backups` (C:, `:14,27`). Gap residual = fijar destino externo/sincronizado como política. · Evidencia: `scripts/git-backup.ps1:14,22,27,64-66` · `RULES.md:175` · deuda registrada en `docs/dev/plans/2026-09-26-master-roadmap.md:1457` (verificación HEAD 2026-10-01). — marcado por sweep sin evidencia, requiere verificación | Fuente: Master #18 · Detalle §P2 · Dueño: vanta-lead | — |
| `DX-09` | — | **H-003: matriz CI Python 3.14 (+ Node 26)** | `.github/workflows/ci-fleet.yml` | 🟢 2-4h | 🟡 P2 | ⏸️ Bloqueada: upstream Python 3.14 / Node 26 | Qué: añadir Python 3.14 y Node 26 a la matriz de CI cuando los wheels de dependencias upstream (`langchain`, `crewai`, etc.) y runners de GitHub Actions soporten establemente ambos runtimes (`vantadb-python` ya compila con `abi3-py311`, compatible hacia adelante con CPython 3.11+). **Medición:** job de CI en `ci-fleet.yml` ejecutando la matriz con Python 3.14/Node 26 y verde (hoy bloqueado por upstream). | Fuente: H-003 · Detalle §P2 · Dueño: vanta-lead | Requiere: soporte upstream PyPI/Actions |



### P3 — Estratégico

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MEMG-22` | — | **Procedencia multi-fuente por campo (`track_property_source`)** | `src/sdk/types/record.rs` | 🟡 1-2d | 🔵 P3 | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `rg -c "track_property_source" .` → 0 fuera de esta misma fila, `rg -c "property_source" src vanta-memory` → 0, y `src/sdk/types/record.rs` existe (47 865 B). Se conserva la marca 2026-11-22 como contexto: `track_property_source`: 0 ocurrencias en repo (0% implementado; el marcador Parcial venía del sweep sin evidencia)) Qué: trazabilidad de fuente por campo/propiedad (p.ej. "email" de fuente A, "teléfono" de fuente B con linaje separado) sobre metadata v2; extiende MEMG-12 y el modelo W3C PROV. · Por qué: el ámbito 7 lo marca como brecha explícita ("falta track_property_source multi-fuente"); sin esto la procedencia es a nivel registro y se pierde en merges. · Evidencia (2026-09-30): ámbito 7 hub (brechas MGR-12/13 declaradas) · W3C PROV-DM · SCH-02 (campos v2) · MEMG-12. — marcado por sweep sin evidencia, requiere verificación | Fuente: validación externa 2026-09-30 · Detalle §P3 · Dueño: vanta-worker · análisis 2026-09-30 · ámbito 7 · W3C PROV | — |
| `MEMG-23` | — | **Evaluación "mejora con experiencia" (STATE-Bench-style)** | `evals/` | 🟡 2-3d | 🔵 P3 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Qué: extender el harness VER-08 con una métrica de mejora con experiencia (¿el agente mejora al acumular memoria en tareas repetidas?) estilo STATE-Bench + MemoryAgentBench (test-time learning); declarar la economía (tokens/costo) como criterio de primera clase (ya en pares accuracy+tokens); incluir olvido selectivo (MemoryAgentBench) como métrica adicional (privacidad/Art.17). · Por qué: la métrica de la industria 2026 ya no es "¿recupera?" sino "¿el agente mejora?"; cierra el ángulo test-time learning que los ámbitos no listan. · Evidencia (2026-09-30): STATE-Bench (Microsoft, may-2026) · arXiv 2507.05257 (MemoryAgentBench) · VER-08 ✅ · eRAG (economía). — marcado por sweep sin evidencia, requiere verificación **Medición:** harness VER-08 extendido con métrica test-time learning + economía tokens/costo y reporte comparativo antes/después. | Fuente: validación externa 2026-09-30 · Detalle §P3 · Dueño: vanta-tuner (+ vanta-research) · análisis 2026-09-30 · VER-08 · STATE-Bench · arXiv 2507.05257 | — |

---


## 📥 Alta 2026-10-01 — Análisis externo (42 ítems) + decisiones owner

> Origen: análisis externo de 42 ítems (verificado contra HEAD el 2026-10-01) + decisiones del owner en sesión.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `DIST-18` | 🟢 Baja | **Publicar `vanta-proxy` (post-1.0.0 — congelado hasta entonces)** | `vanta-proxy/Cargo.toml` | 🟢 2-4h | 🟢 Baja | 🟡 Pendiente (2026-11-27: **DESBLOQUEADA** por decision del owner - el proxy se publica en `v0.10.0`, no se espera a 1.0.0) | Decisión owner 2026-10-01 (revisada): el proxy queda congelado y **sin publicar hasta 1.0.0** para no ampliar el área de desarrollo; al llegar 1.0.0 se reanuda el desarrollo y se publica. **Veredicto HEAD 2026-11-27: CAMBIADA - no es trabajo a medias, es un gate de version.** Evidencia: `vanta-proxy/Cargo.toml:7` = `publish = false`; miembro del workspace (`Cargo.toml:797`) fuera de `default-members` (`:805`, `CATEGORY: EXPERIMENTAL` `:812`); version de workspace 0.9.0 (`Cargo.toml:820`); el crate **no existe** en crates.io (`/api/v1/crates/vanta-proxy` devuelve 404, sondeado 2026-11-27). Freeze completo desde `becaa528c` (2026-08-21): nada accionable hasta 1.0.0, y ese dia hara falta autorizacion explicita de publish. Se retira del recuento de parciales. Verificación: docs/dev/tasks/PARCIALES-verificacion-B.md **Medición:** crates.io API muestra `vanta-proxy` publicado en la versión objetivo y `Cargo.toml` sin `publish = false`. | Origen: decisión owner 2026-10-01 (B1 revisada) | Requiere: 1.0.0 |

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
| `MEMG-25` | — | **Semántica formal de `MemoryScope` (scopes multi-nivel para hosts)** | `src/sdk/types/record.rs` · `vanta-memory/` | 🟡 3-5d | 🟠 P1 | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `rg -c "MemoryScope" src/sdk/types vanta-memory` → 0; lo más cercano que existe es `RecallScope` (`vanta-memory/src/core/hooks/auto_recall.rs:288`) y `ScopedPersonaRecord` (`vanta-memory/src/core/profile/profile_sync.rs:75`), que son filtros de recall, no el modelo multi-nivel. Se conserva la marca 2026-11-22 como contexto: `MemoryScope`: 0 ocurrencias en `src/sdk/types/` ni `vanta-memory/` (0% implementado; el marcador Parcial venía del sweep sin evidencia)) Qué: primitivas genéricas de scope (tenant/org/project/principal/agent/session/task + visibility/trust/authority/provenance/validity/retention/owner/writer) sin lógica de Ego dentro; Ego modela su jerarquía User→Org→Project→Sub-Ego→Session→Task encima. Por qué: hoy solo hay namespaces planos; el aislamiento de Sub-Egos vive en el adapter, no en el motor. Diseño: spec-first (campos, defaults, wire) + tipos SDK; sin enforcement (eso es MGR-04/`FIND-301`). — marcado por sweep sin evidencia, requiere verificación | Origen: análisis Ego-readiness 2026-10-08 §14 · Ver: `MEMG-04`, `FIND-301` | — |
| `MEMG-26` | — | **Semantic Event / Provenance Log (qué pasó, quién, por qué, con qué evidencia)** | `vanta-memory/` · `src/sdk/` | 🟠 1-2sem | 🟠 P1 | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `rg -c "MemoryCaptured" src vanta-memory` → 0, `rg -c "event_id" src vanta-memory` → 0, y `Get-ChildItem vanta-memory/src/core -Directory` → 15 módulos, ninguno es un event log. Se conserva la marca 2026-11-22 como contexto: sin tipos de event log semántico en repo (0% implementado; el marcador Parcial venía del sweep sin evidencia)) Qué: modelo semántico de eventos (MemoryCaptured/Derived/Superseded, DecisionCreated/Approved, TaskCreated/Started/Completed/Failed, ArtifactChanged, SourceObserved, MemoryValidated/Quarantined/Promoted) con event_id/timestamp/actor/project/session/task/source/input_refs/output_refs/decision_refs/causal_parent/confidence/result — capa sobre VantaDB, NO sustituto del WAL (ese responde durabilidad, este responde historia causal). No confundir con `FIND-303` (aquel event-log es transporte de sync). Diseño: spec-first + slice mínimo. — marcado por sweep sin evidencia, requiere verificación | Origen: análisis Ego-readiness 2026-10-08 §15 · Ver: `FIND-303` | — |
| `EGO-08` | — | **Ego Readiness Baseline v1 (reordena backlog alrededor del contrato Ego)** | `docs/dev/plans/` · `docs/dev/Backlog.md` | 🟢 1d | 🟠 Media | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `git ls-tree --name-only 4b8f72cd -- docs/dev/plans/` → 0 entradas (el directorio no existía en git el 2026-11-22, así que la ausencia de un plan EGO ese día es verificable y vacua; `git ls-tree --name-only 4b8f72cd -- docs/` → 9 entradas, o sea `docs/` sí estaba trackeado desde `354db146d`, 2026-04-03); `Get-ChildItem docs/dev/plans -Filter *.md` → 3 planes hoy, ninguno baseline EGO. Se conserva la marca 2026-11-22 como contexto: sin plan/baseline EGO en `docs/dev/plans/` (0% implementado; el marcador Parcial venía del sweep sin evidencia)) Qué: baseline que reordena el backlog por Fases A–G del análisis (soberanía del dato → fachada → project memory → trust → lifecycle → evaluation → expansión) en vez de fases históricas del repo; fija el contrato Ego↔VantaDB emergente del develop estabilizado (no del 0.8.0 publicado). Incluye matriz fase→filas que la cubren + huecos declarados (`MEMG-25`/`26`, `FIND-320`). — marcado por sweep sin evidencia, requiere verificación | Origen: análisis Ego-readiness 2026-10-08 §24/§27 | — |
| `EGO-10` | 🟡 Media | **Metadatos anidados: `VantaValue::Map/Array` recursivo** | `src/sdk/types.rs` · `vantadb/native/src/sdk/types.rs` | 🟠 2-3d | 🟠 Media | 🆕 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `rg -n "pub enum Value" src/sdk/types.rs` → `:124`, con 11 variantes (String/Int/Float/Bool/DateTime/ListString/ListInt/ListFloat/ListBool/ListDateTime/Null) y `rg -c "Array(" src/sdk/types.rs` → 0 y `rg -c "Map(String" src/sdk/types.rs` → 0: no hay variante recursiva. Se conserva la marca 2026-11-22 como contexto: `Value` (`src/sdk/types.rs:124`) sin variantes `Map`/`Array`/`Json` recursivas (0% implementado; el marcador Parcial venía del sweep sin evidencia)) `VantaValue` solo modela primitivos + arrays planos → `put` con `preconditions: [{name, satisfied}]` falla con `expected primitive or string value`; Ego aplana con `JSON.stringify` + `JSON.parse` defensivo. Acción: variantes `Map(HashMap<String, VantaValue>)` + `Array(Vec<VantaValue>)` (o `Json(serde_json::Value)`) con serialización transparente JS↔Rust. `EGO-05` cubre solo el escalar plano, no esto. — marcado por sweep sin evidencia, requiere verificación | Origen: Ego `VDB-BUG-04` (2026-10-10) · Ver: `EGO-05` (escalar plano) | — |
| `EGO-13` | 🟡 Media | **Ingesta zero-copy: `Float32Array` / `PyBuffer` → `&[f32]`** | `vantadb/native/src/` · `vantadb-python/` (el path `vantadb-py/` no existe) | 🔴 1-2sem | 🟠 Media | 🟡 Pendiente | (**VIVA · verificado 2026-11-27.** Medición: `rg -c "Float32Array" vantadb/native/src` → 0; `rg -n "fn get_f32_vec" vantadb/native/src/lib.rs` → `:1929`; `rg -n "PyBuffer" vantadb-python/src/lib.rs` → `:988` y `as_slice(py)` `:1008`; `rg -n "pyo3" vantadb-python/Cargo.toml` → `:15` sin feature `numpy`; `git cat-file -e HEAD:docs/dev/tasks/EGO-03.md` → exit 128, la cita sigue purgada) Vectores vía serde genérico → presión GC V8 + CPU en ingestas masivas/concurrentes. Accion: **solo la mitad napi** - `Float32Array`/`Either<Value, Float32Array>` en `put`/`put_batch`/`search`/`graphrag`, mas el bench de binding before/after (Regla 9). La parte PyO3 **esta de mas**: Python ya usa el buffer protocol (`PyBuffer::<f32>::get` en `vantadb-python/src/lib.rs:988`, `buf.as_slice(py)` en `:1008`; vista en `types.rs:19-38`; `convert.rs:198,213`) y `vantadb-python/Cargo.toml:15` no habilita la feature `numpy` de pyo3, asi que `PyReadonlyArray1` no es la via instalada. No confundir con `PERF-09` (cold-start). **Veredicto HEAD 2026-11-27: PARCIAL-REAL** - pendiente medido en `get_f32_vec` (`vantadb/native/src/lib.rs:1929-1960`: recorre `Value::Array` con `as_f64()` + validacion de finitud; 0 ocurrencias de `Float32Array` en `vantadb/native/src`). **ESTADO 2026-11-29 (mitad napi ENTREGADA, medido):** `put(record, vector?: Float32Array)`, `putBatch(records, vectors?: Float32Array[])`, `search(request, abort?, query_vector?: Float32Array)` y `graphragSearch` con `Either<number[], Float32Array>` (rama tipada cero-copia); todo aditivo, `record.vector: number[]` sigue igual. Bench A/B en el mismo binario (`vantadb/native/bench/bench-typed-vectors.mjs`): **384d** `put_batch` 128.18 -> 125.96 ms p50 (-1.7%, ruido) y `search` 2.35 -> 2.36 ms (+0.4%); **1536d** `put_batch` 195.05 -> 178.49 ms (-8.5%, n=8 lotes) y `search` 3.38 -> 3.19 ms (-5.6%, n=200). Lectura: el borde **no** es el cuello a 384d y **si** pesa con vectores anchos. `npm test` 89/89 (eran 82). Queda: (1) **medir la presion de GC** (asignacion transitoria, no latencia) - la premisa de la fila sigue sin confirmar; (2) migrar los objetos de entrada a `#[napi(object)]` con el vector como `Either` en el campo (mismo cero-copia sin segundo argumento, reescribe la superficie y toca 89 tests); (3) la mitad **PyO3**, fuera por decision del owner (Python ya usa el buffer protocol). Verificacion: docs/dev/tasks/PARCIALES-verificacion-A.md | Origen: Ego `VDB-REQ-04` (2026-10-10) | — |

---

## 📥 Alta 2026-10-08 — Higiene repo-health (análisis arquitectura)

> Origen: análisis repo-health 2026-10-08 (verificado contra `develop` `a64d6992`: 268 archivos en `src/`, 40 workflows vs 28 declarados, plan maestro 3105 líneas, ~1900 archivos en `docs/`, `ARCHITECTURE.md` en v0.6.1). Nada aquí toca el core ni el proceso: son gaps mecánicos puntuales. Lo estructural (split del core, poda de eras, dieta de ceremonia) queda diferido a post-1.0 por decisión pendiente del owner — ver dictamen en sesión.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-324` | — | **Poda documental: eras históricas y retención en `docs/` (~1900 archivos)** | `docs/` | 🟡 3-5d | 🔵 Futuro | 🔮 Futuro: post-1.0 (ventana de consolidación) | `docs/` (25 MiB vs 4.3 MiB de `src/`) acumula planes archivados, research, snapshots y auditorías sin regla de retención. Acción cuando dispare el trigger: regla de retención por tipo + poda/archivo mecánico. No ejecutar antes del release (riesgo sin retorno inmediato). | Origen: análisis repo-health 2026-10-08 §11 | — |

---

## 📥 Alta 2026-10-08 — Surface Reduction & Consolidation (campaña 1.0)

> Origen: análisis surface-reduction 2026-10-08 (verificado contra `develop`: `vanta-proxy` miembro del workspace fuera de `default-members` + `DIST-18` freeze publish hasta 1.0; `vantadb@0.8.0` depende de `vantadb-wasm` + devDep `vantadb-node@0.7.0` nunca publicado; 4/7 adapters ya publicados en PyPI con nombres inmutables; maquinaria de paridad existente — `public-api.txt`, `openapi_yaml_parity.rs`, `version_coherence.rs`, `sdk_serialization.rs`). IDs propuestos con colisión renombrados: `CI-01`→`CI-08`, `DOC-01`→`DOC-22`, `DOC-02`→`DOC-23`, `REL-01`→`REL-03`, `PY-01`→`PY-04`, `CORE-01`→`CORE-03` (todos verificados libres repo-wide). Regla de campaña: lo que renombra/mueve paquetes publicados viaja post-1.0; lo que es manifiesto/mapa/gate puede ir ya (no rompe nada).

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `PROXY-01` | — | **Freeze definitivo de `vanta-proxy` + sacar del producto activo** | `Cargo.toml` (workspace) · `.github/workflows/` · `docs/index.md` | 🟡 1-2d | 🟠 P1 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Hoy: miembro del workspace fuera de `default-members` (EXPERIMENTAL) + `DIST-18` congela publish hasta 1.0. Acción: sacarlo del workspace/CI/matrices/docs activas a `attic/` (o repo separado si es autónomo) con README FROZEN; releer `DIST-18` (¿attic ya cumple el freeze o requiere decisión?). No publicar, no borrar historia. — marcado por sweep sin evidencia, requiere verificación **Medición:** `rg -n 'vanta-proxy' Cargo.toml .github/workflows docs/index.md` sin referencias activas y `attic/` con README FROZEN. | Origen: análisis surface 2026-10-08 §5 · Ver: `DIST-18` | — |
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
| `FIND-207` | 🟡 Media | **mem0 native (extracción LLM, `gpt-4o-mini` pinneado) pendiente de keys/budget del owner** | `evals/runners/adapters.py` | — | 🟡 Media | 🆕 Pendiente | ((owner)) el adapter ya lo soporta (`--mem0-mode native`). **Medición:** `--mem0-mode native` ejecuta extracción LLM real con keys/budget aprobados del owner + test end-to-end verde. | Origen: VER-09 | — |
| `FIND-272` | 🟡 Media | **Smoke-test instalador NSIS+MSI en VM Windows limpia — pendiente (checklist ejecutable listo)** | `docs/dev/desktop/INSTALLER_SMOKE_CHECKLIST.md` · `desktop/src-tauri/target/release/bundle/*` | 🟡 2-4h | 🟡 P2 | 🆕 Pendiente | Detectado en el cierre de DESKTOP-41 (2026-10-04): stop condition del plan — este entorno no tiene VM limpia (Hyper-V no enumerable sin elevación: `Get-VM` → permiso denegado; sin ISOs/alternativas; shell sin elevación) → entregado checklist + evidencia parcial estática (build 6m46s con hashes; `vanta://` registrado en ambos instaladores; sidecars incluidos; WebView2 bootstrapper embebido — detalle en el checklist). Acción: ejecutar el checklist en una VM Windows limpia (owner-assisted), adjuntar la evidencia y registrar el resultado en `docs/dev/avance/activo/desktop.md`; hallazgos del run → nuevos `FIND-*` con repro. | Origen: DESKTOP-41 (master-plan 0.9.0) · Step 3 DESKTOP-24 | — |

| `FIND-314` | 🟢 Baja | **BENCH-02 restante: competidor pgvector no medido (Docker ausente en el entorno dev)** | `benchmarks/beir_recall_bench.py` · `benchmarks/competitive_bench.py` (`--engines`) | 🟢 2-4h | 🟢 Nice-to-have | 🆕 Pendiente | Detectado por BENCH-02 (2026-10-06, pre-mortem #1 de DISCOVERY): el contrato pedía "pgvector **o** sqlite-vec" y sqlite-vec fue el competidor viable (pip, embebido, sin servidor); pgvector requiere servidor PostgreSQL + extensión y Docker no está instalado en la máquina dev (`docker: NOT AVAILABLE`, verificado) — la instalación nativa queda fuera de la filosofía no-docker del harness. Acción propuesta: cuando el entorno tenga Docker/PG, añadir engine `pgvector` (container `pgvector/pgvector`) al registry — sirve a `competitive_bench.py` (velocidad) y a `beir_recall_bench.py` (calidad); documentar comando y rerun de §21. | Origen: BENCH-02 (master-plan 0.9.0, Task 67) · DISCOVERY 2026-10-06 | — |
| `FIND-332` | 🟡 Media | **Bootstrap `vanta-memory` en crates.io post-0.9.0 (spec → primer publish → TP → quitar hold)** | `vanta-memory/Cargo.toml` · `release-plz.toml` | 🟡 1d | 🟠 P1 | ⏸️ Icebox (owner 2026-12-07) | No puede publicarse antes de `vantadb` 0.9.0 (usa `Embedded::reinforce`, post-0.8.0). Plan documentado en `release-plz.toml` (DIST-01); falta la ejecución. | Origen: ventana publish 2026-10-08 | — |
| `FIND-333` | 🟡 Media | **Ventana de release de providers (`providers-v*`, 12 wheels — nunca corrida)** | `providers/` · `.github/workflows/release-providers.yml` | 🟡 1-2d | 🟡 P2 | 🆕 Pendiente | Workflow existe (openai/ollama/litellm); nunca se tagueó ni corrió el release. Decidir ventana post-0.9.0. | Origen: ventana publish 2026-10-08 | — |
| `FIND-334` | 🟡 Media | **Ratificar ADR-0056 (object storage, sigue `proposed`)** | `docs/dev/architecture/adr/ADR-0056-object-storage-path.md` | ⚪ decisión owner | 🟠 P1 | 🆕 Pendiente | Nunca se registró como fila; pendiente desde el run 0.9.0. | Origen: run 0.9.0 | — |
| `FIND-1115` | 🟠 Alta | **CI verde en el commit del tag de release** | `.github/workflows/` | 🟡 1d | 🔴 Alta | 🆕 Pendiente | Taggear sobre CI rojo es el fallo que costó ciclos en 0.9.0: Rust, Fleet, Electron y Docs deben estar verdes en el SHA del tag. **Medición:** `gh run list --branch develop` → todos `success` para el SHA del tag (hoy hay rojos residuales). | Origen: pre-release v0.10.0 (ROADMAP H1) · 2026-12-21 | Dep: FIND-1114 (cerrada 2026-12-21) |
| `FIND-1116` | 🟠 Alta | **Certificación LongMemEval 500q (gate D2: recall_all@5 ≥ 0.85)** | `evals/eval_longmemeval.py` | 🟠 2-3d | 🔴 Alta | 🆕 Pendiente | Corrida oficial sobre el dataset completo de 500 preguntas y certificación en BENCHMARKS.md del criterio bloqueante D2 del anuncio. **Medición:** `evals/eval_longmemeval.py` sobre 500q → `recall_all@5` (gate: ≥ 0.85; el último número publicado está en BENCHMARKS.md). | Origen: ROADMAP H1 `ACT-02` · GTM-08 · 2026-12-21 | FIND-1175 |
| `FIND-1117` | 🟠 Alta | **Pre-flight de publicación (7 trampas del post-mortem 0.9.0)** | `docs/dev/workflow/PUBLISH.md` | 🟡 1d | 🔴 Alta | 🆕 Pendiente | Ejecutar y firmar el checklist de pre-flight antes del tag: auth por registry, pins, permisos y trampas de publish. Cubre `U-162` del REVIEW-UNIFICADO-2026-12-18 (pre-flight del próximo release). **Medición:** cada ítem del checklist con evidencia adjunta (comando + salida) en el task file del release. | Origen: post-mortem 0.9.0 + REVIEW-UNIFICADO-2026-12-18 (U-162) · 2026-12-21 | FIND-1115 |
| `FIND-1118` | 🔴 Crítica | **Checkpoint: fsync real del vector store antes de avanzar `checkpoint_seq`** | `src/storage/engine/maintenance.rs:57-113` | — | 🔴 Alta | 🆕 Pendiente | `vs.read().flush()` llama a `mmap.flush()`, que no es fsync (`vfile_mmap.rs:155-157`): añadir `sync_data()` por vector store + fsync del directorio antes de escribir `checkpoint_seq`. **Medición:** test de power-loss con failpoint + `rg -n 'sync_data' src/storage/engine/maintenance.rs` muestra el fsync antes del checkpoint. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-01) · 2026-12-21 | — |
| `FIND-1119` | 🔴 Crítica | **Reescribir `getting-started.md` con la API real** | `getting-started.md` | — | 🔴 Alta | 🆕 Pendiente | El doc usa `vantadb.Client.open(...)`, `client.memory.put(key=..., text=...)` y `client.search(query=..., limit=...)`, que no existen en `vantadb-python` (firma real: `put(namespace, key, payload, ...)`). **Medición:** cada ejemplo del doc ejecutado contra el binding real + budget de `check-doc-examples` en 0. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-177) · 2026-12-21 | — |
| `FIND-1120` | 🟠 Alta | **Endurecer ciclo de vida del WAL** | `src/wal.rs` | — | 🟠 Media | 🆕 Pendiente | `warn!`/matriz de garantías para `Never/Periodic`; purgar WAL post-checkpoint con retención; unificar `MAX_WAL_RECORD_BYTES` escritor/lector (hoy escritor sin tope y lector a 10 MB); rotar en `flush()` sobre umbral; estimar tamaño real del payload (hoy `records.len()*128`). **Medición:** `cargo nextest run -p vantadb -E 'test(wal)'` + un caso por garantía (record > cap rechazado simétrico). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-02, U-07, U-08, U-16, U-21) · 2026-12-21 | — |
| `FIND-1121` | 🟠 Alta | **Unificar recovery WAL y semántica `read_only` + layout de shards** | `src/wal.rs` | — | 🟠 Media | 🆕 Pendiente | Eliminar `ShardedWal::recover` muerto o usarlo como único camino; decidir/testear replay en `read_only`; sustituir la inferencia por escaneo de directorio (`{stem}.shard{n}{ext}`) por sidecar/layout versionado. **Medición:** nextest de WAL + test de replay en read_only + test del layout con shards > 9. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-06, U-25) · 2026-12-21 | — |
| `FIND-1122` | 🟠 Alta | **Lock multi-proceso fail-closed sin `fs2`** | `src/storage/engine/init.rs:366-388` | — | 🟠 Media | 🆕 Pendiente | Sin la feature `fs2` devuelve `Ok(())` en silencio: devolver error accionable salvo InMemory/`read_only`. **Medición:** test sin `fs2` → error accionable; `cargo check -p vantadb --no-default-features --features wasm` sigue OK. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-14) · 2026-12-21 | — |
| `FIND-1123` | 🟠 Alta | **Tests de crash-consistency de `commit_transaction`** | `src/storage/engine/` | — | 🟠 Media | 🆕 Pendiente | Hoy aplica ops antes del marcador `Commit`: matriz por `SyncMode` + crash injection + oracle externo. **Medición:** suite de crash por modo (Always/Periodic/Never) con oracle que valida el estado tras reopen. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-15) · 2026-12-21 | — |
| `FIND-1124` | 🟠 Alta | **Reducir sección crítica de `insert_lock` global** | `src/storage/engine/mod.rs:434` | — | 🟠 Media | 🆕 Pendiente | Serializa insert/delete/batch/flush/compact/snapshot/vacuum (213 usos): acortar la sección y/o sharding por partición. **Medición:** bench de inserts concurrentes antes/después (throughput y p99) con el workload intacto. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-04) · 2026-12-21 | FIND-1123 |
| `FIND-1125` | 🟠 Alta | **Reducir alcance del read-lock en búsqueda HNSW (ERR-035)** | `src/physical_plan/vector.rs:217-228` | — | 🟠 Media | 🆕 Pendiente | Retiene `l0.read()` durante toda la búsqueda: acotar a la lectura mínima. **Medición:** bench de búsqueda concurrente con escrituras antes/después (p99) y recall sin cambio. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-05) · 2026-12-21 | FIND-1124 |
| `FIND-1126` | 🟠 Alta | **Re-evaluar UB de `MmapFull` antes del próximo release** | `src/index/distance/mapper.rs` | — | 🟠 Media | 🆕 Pendiente | Revisar la reinterpretación de slices mmap en `mapper.rs`/`as_f32_slice`; documentar o eliminar la invariante dudosa. **Medición:** revisión escrita con veredicto + Miri si cubre el camino (o justificación de por qué no). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-18) · 2026-12-21 | — |
| `FIND-1127` | 🟠 Alta | **Recablear HNSW al actualizar vector** | `src/index/graph/core.rs:354-407` | — | 🟠 Media | 🆕 Pendiente | `validate_node` sobrescribe y `add()` devuelve `Ok` sin tocar vecinos: hacer `remove_node` + `insert_hnsw` en update con test de recall. **Medición:** test de recall tras update (antes/después del fix) que hoy falla. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-26) · 2026-12-21 | — |
| `FIND-1128` | 🟠 Alta | **Cablear query cuantizada Binary/Turbo o retirar variantes** | `src/index/search/nearest.rs:22-23,50-51` | — | 🟠 Media | 🆕 Pendiente | Ignora `_q_1bit/_q_3bit` y `calculate_similarity` devuelve NaN: pasar la query cuantizada o retirar del enum. **Medición:** test que la variante produce score finito (o el enum ya no la expone). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-27) · 2026-12-21 | — |
| `FIND-1129` | 🟠 Alta | **IVF/SCANN: build explícito/incremental o marcar experimentales** | `src/index/ivf.rs` · `src/index/scann.rs` | — | 🟠 Media | 🆕 Pendiente | Rebuild perezoso bajo lock cuando cambia `node_count`, `nlist=√n`, `nprobe` fijo, sin PQ (`alternate.rs`). **Medición:** bench de recall/latencia del índice antes/después + doc de estado (experimental o soportado). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-31) · 2026-12-21 | — |
| `FIND-1130` | 🟠 Alta | **Flat scan con heap acotado** | `src/index/flat.rs` | — | 🟠 Media | 🆕 Pendiente | Materializa y ordena todos los scores con `sort_unstable_by`: usar heap de tamaño `top_k`. **Medición:** bench de latencia/memoria con top_k pequeño sobre N grande; resultados idénticos al sort. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-33) · 2026-12-21 | — |
| `FIND-1131` | 🟠 Alta | **Unificar espacio de score refine/ANN y validación de `min`** | `src/physical_plan/vector.rs` · `src/parser/grammar.rs` | — | 🟠 Media | 🆕 Pendiente | Refine puntúa siempre coseno; ANN usa la métrica del índice (Euclidean negativa) y `grammar.rs` valida `min∈[0,1]`: unificar o documentar `min` por métrica. **Medición:** test de consistencia del score por métrica + doc de `min`. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-35) · 2026-12-21 | — |
| `FIND-1132` | 🟠 Alta | **Validación canónica de vectores en el boundary del engine** | `src/physical_plan/vector.rs` | — | 🟠 Media | 🆕 Pendiente | No valida dimensión/finitud (hoy solo el SDK): añadir validador en el engine (path IQL). **Medición:** test IQL con vector de dimensión inválida o NaN → error tipado, no panic. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-39) · 2026-12-21 | — |
| `FIND-1133` | 🟠 Alta | **IQL: expresar filtros del contrato SDK o documentar subconjunto** | `src/parser/` | — | 🟠 Media | 🆕 Pendiente | `exclude_superseded`, `valid_window`, `min_confidence` e `include_quarantined` no existen en el plan IQL. **Medición:** un test por filtro implementado, o tabla de subconjunto declarado en `docs/api/IQL.md`. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-40) · 2026-12-21 | — |
| `FIND-1134` | 🟠 Alta | **Unificar pipeline post-plan de `SELECT` y `QUERY`** | `src/executor.rs:454-472` | — | 🟠 Media | 🆕 Pendiente | `execute_query` aplica `filter_low_confidence_summaries` y `execute_select` no: compartir pipeline. **Medición:** test de paridad de salida SELECT vs QUERY para el mismo plan. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-41) · 2026-12-21 | — |
| `FIND-1135` | 🟠 Alta | **Reescribir el corpus documental con mecanismos reales** | `docs/` | — | 🟠 Media | 🆕 Pendiente | Se describen SPLADE/TrustGate/TemporalIndex/ProceduralStore/etc. inexistentes: dejar estado existe/implícito/faltante con nombres reales. **Medición:** revisión doc↔código por mecanismo citado (cada uno con `rg` que lo ubica o lo declara faltante). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-57) · 2026-12-21 | FIND-1136 |
| `FIND-1136` | 🟠 Alta | **Paridad cognitiva entre bindings** | `vantadb-python/` · `vantadb/wasm/` · `vantadb/native/` | — | 🟠 Media | 🆕 Pendiente | `consolidate/checkpoint/vacuum/versions` solo en Node; ausentes en Python y WASM: portar o declarar el subset oficial por plataforma. **Medición:** matriz método × binding (3 columnas) con el subset declarado y test de humo por binding. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-61) · 2026-12-21 | FIND-1135 |
| `FIND-1137` | 🟠 Alta | **Paquetes npm por plataforma** | `vantadb/native/package.json` | — | 🟠 Media | 🆕 Pendiente | Sin `optionalDependencies`: publicar binarios por plataforma o retirar los targets no cubiertos. **Medición:** `npm pack` por target (o targets retirados del manifiesto) + instalación limpia documentada. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-64) · 2026-12-21 | FIND-454 |
| `FIND-1138` | 🟠 Alta | **Alinear mapeo de errores Python con el contrato** | `vantadb-python/src/convert.rs:995-999` | — | 🟠 Media | 🆕 Pendiente | `Serialization`, `NodeIdCollision` y `Wal` caen en `CorruptError`: alinear con la tabla canónica o corregir la tabla. **Medición:** un test por variante mapeada (tabla ↔ excepción Python real). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-67) · 2026-12-21 | — |
| `FIND-1139` | 🟠 Alta | **Arreglar 2 fallos residuales de la suite Python** | `vantadb-python/` | — | 🟠 Media | 🆕 Pendiente | Roundtrip u128 y drift de stub (`code_index`): verificar ejecutando pytest y cerrar. **Medición:** `pytest` de `vantadb-python` verde (hoy 2 fallos). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-68) · 2026-12-21 | FIND-1138 |
| `FIND-1140` | 🟠 Alta | **Política de pánico WASM (trap/abort) + fuzzing** | `vantadb/wasm/src/` | — | 🟠 Media | 🆕 Pendiente | Solo `console_error_panic_hook`: documentar `panic=trap`, fuzzear wasm. **Medición:** doc de la política + un fuzz target wasm con caso que hoy no se maneja. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-69) · 2026-12-21 | FIND-1136 |
| `FIND-1141` | 🟠 Alta | **Unificar conteos de tools MCP y derivarlos de `handle_tools_list`** | `vantadb-mcp/src/config.rs` · `docs/api/MCP.md` | — | 🟠 Media | 🆕 Pendiente | `config.rs` dice brain 16 / agent 39 / full 84; `MCP.md` 16 / 41 / 89; la skill 89/104: derivar de una fuente y ampliar `check_mcp_parity`. **Medición:** un solo número por perfil en doc+skill, verificado por el test de paridad contra `tools/list` real. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-87) · 2026-12-21 | — |
| `FIND-1142` | 🟠 Alta | **`strict_profile` por defecto en `brain`** | `vantadb-mcp/src/config.rs` | — | 🟠 Media | 🆕 Pendiente | Hoy `strict_profile: false`: el listado de 16 no es frontera real. **Medición:** test que una tool fuera del perfil brain es rechazada (no solo no listada). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-89) · 2026-12-21 | FIND-1141 |
| `FIND-1143` | 🟠 Alta | **`vanta_dispatch` con `destructiveHint: true` o hint delegado** | `vantadb-mcp/src/handlers/tools.rs:1314-1321` | — | 🟠 Media | 🆕 Pendiente | Se anuncia `destructiveHint: false` pese a privilegios totales. **Medición:** test de annotations del tool (`destructiveHint` true o derivado del tool delegado). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-88) · 2026-12-21 | FIND-1142 |
| `FIND-1144` | 🟠 Alta | **Tope de memoria para captura SSE del proxy** | `vanta-proxy/src/sse_intercept.rs:60-68` | — | 🟠 Media | 🆕 Pendiente | Bufferiza el stream completo sin límite: añadir `MAX_SSE_CAPTURE_BYTES` + replay parcial. **Medición:** test con stream > cap → rechazo o replay parcial declarado, sin OOM. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-104) · 2026-12-21 | — |
| `FIND-1145` | 🟠 Alta | **Identidad de usuario en la cache del proxy** | `vanta-proxy/src/cache.rs:54-58` | — | 🟠 Media | 🆕 Pendiente | `Key { protocol, path, body }` sin `user_id`/hash de Authorization → fuga entre usuarios. **Medición:** test con 2 identities distintas → 0 hits cruzados. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-105) · 2026-12-21 | — |
| `FIND-1146` | 🟠 Alta | **Rate-limit por identidad autenticada y sin fail-open por 429** | `vanta-proxy/src/server.rs:397` · `rate_limit.rs:54,114-118,195` | — | 🟠 Media | 🆕 Pendiente | Bucket key por `space_id`/`model` del cliente y 3×429 degradan a allow-all. **Medición:** test de 2 identidades (buckets separados) + test de 3×429 que NO degrada a allow-all. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-106) · 2026-12-21 | FIND-1145 |
| `FIND-1147` | 🟠 Alta | **Gate bloqueante de regresión de performance en PRs de motor** | `.github/workflows/nightly.yml` | — | 🟠 Media | 🆕 Pendiente | `nightly.yml` informativo/`critcmp` apagado: baseline bloqueante para cambios en `src/index/`/`src/storage/`. **Medición:** un PR que empeora un bench del motor queda rojo (probado con un cambio artificial). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-136) · 2026-12-21 | FIND-1115 |
| `FIND-1148` | 🟠 Alta | **Un job omitido por `if:` no debe reportar Success como required** | `.github/workflows/ci-rust.yml:430` · `.github/workflows/ci-gate.yml:103` | — | 🟠 Media | 🆕 Pendiente | Aceptan `success`, `skipped` o `neutral`: agregador "Dependabot gate"/skipped indeterminado. **Medición:** test del agregador con un job skipped (debe quedar indeterminado, no verde). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-150) · 2026-12-21 | FIND-1147 |
| `FIND-1149` | 🟠 Alta | **Bajar budget estructural a 0 y corregir regex de headings** | `.github/workflows/docs-gates.yml:531` · `scripts/docs/check-structure.mjs:41` | — | 🟠 Media | 🆕 Pendiente | `--budget=40`; `check-structure.mjs` marca `#6665` como `MALFORMED_HEADING`: exigir espacio real y bajar el budget. **Medición:** `node scripts/docs/check-structure.mjs` con `--budget=0` verde. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-179, U-180) · 2026-12-21 | — |
| `FIND-1150` | 🟡 Media | **Endurecer backend Fjall** | `src/backends/fjall_backend.rs` | — | 🟡 Media | 🆕 Pendiente | Compactación no crash-atómica (swap fichero a fichero sin fsync del directorio) + chaos test; mapear errores a `Error::Backend` con source; `get()` copia con `slice.to_vec()`. **Medición:** chaos test de crash en compactación + test de mapeo de errores. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-03, U-12, U-20) · 2026-12-21 | FIND-1123 |
| `FIND-1151` | 🟡 Media | **Log/métrica en recuperación de poison locks** | `src/sync_ext.rs:22-37` | — | 🟡 Media | 🆕 Pendiente | Recupera en silencio: añadir `tracing::error!` + contador. **Medición:** test que provoca el poison y verifica el log/contador. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-13) · 2026-12-21 | — |
| `FIND-1152` | 🟡 Media | **Paginación real de `scan()`** | `src/backends/fjall_backend.rs:568-577` | — | 🟡 Media | 🆕 Pendiente | Materializa particiones completas: iterador con cursor y límites duros. **Medición:** test de página con límite y cursor sobre >1 partición + memoria acotada. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-09) · 2026-12-21 | FIND-1150 |
| `FIND-1153` | 🟡 Media | **Partir núcleo y god files** | `src/` | — | 🟡 Media | 🆕 Pendiente | 17 ficheros >2.000 líneas (`memory.rs` 6.873, `wal.rs` 4.493, `config.rs` 4.034…) y `StorageEngine` con ~29 campos: extraer crates internos/subdominios + gate `cargo modules --acyclic`. **Medición:** `cargo modules --acyclic` verde + conteo de ficheros >2.000 líneas antes/después. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-10) · 2026-12-21 | FIND-1124 |
| `FIND-1154` | 🟡 Media | **Cotas anti-OOM en deserialización y locks** | `src/` | — | 🟡 Media | 🆕 Pendiente | `read_lock_metadata` sin cota (`take(64 KiB)` + `i32::try_from(pid)`); `from_raw_parts` Binary sin `checked_mul`; `text_index.rs:1071`, `version_history` y length-prefix WAL sin cap de 128 MiB. **Medición:** test por sitio con input gigante → error tipado, sin OOM/panic. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-22, U-23, U-24) · 2026-12-21 | FIND-1150 |
| `FIND-1155` | 🟡 Media | **Follow-ups de rendimiento HNSW** | `src/index/graph/` | — | 🟡 Media | 🆕 Pendiente | Heurística de diversidad opcional; CSR/ids `u32`; `ef_search` por request + `auto_tune` por instancia; medir coste `repair_orphan_links`; clamp de `visited.reserve(ef.max(top_k)*3)`. **Medición:** bench HNSW (recall/latencia) antes/después por ítem. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-28, U-29, U-30, U-32, U-34) · 2026-12-21 | FIND-1125 |
| `FIND-1156` | 🟡 Media | **Deuda IQL: docs, fuzz, cobertura y rename** | `src/parser/` · `docs/api/IQL.md` | — | 🟡 Media | 🆕 Pendiente | `PROFILE keyword/vector` descarta condiciones del WHERE (avisar/documentar); documentar techo `LIMIT`/ventana ANN; `WITH TEMPERATURE` sin efecto sin `SIGUE`; faltan agregados avanzados; target fuzz de `parse_statement`; cobertura de operadores físicos; `IQL.md` cita `src/parser/mod.rs`; renombrar `full_vector_from_bytes`. **Medición:** fuzz target activo + cobertura de operadores + doc sin rutas falsas. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-42, U-43, U-46..U-51) · 2026-12-21 | FIND-1133 |
| `FIND-1157` | 🟡 Media | **Corregir contrato de docs del core** | `docs/api/` · `docs/user/` | — | 🟡 Media | 🆕 Pendiente | `STORAGE_FORMATS.md` publica WAL v4/VantaFile v3 cuando el código es v5/v4 + test doc↔constantes; "bitemporal" es solo valid-time; versión 0.10.0 vs tag 0.9.0 y Formula; `CONFIGURATION.md` ejemplo `rate_limit_rpm: 100` vs default 600; `VantaConfig` residual en 3 docs; `ARCHITECTURE.md` sellado v0.8.0; `COMPATIBILITY.md:29` 0.8.0; README GraphRAG vs Frozen; OpenCode usa `mcpServers` en vez de `mcp`; añadir `missing_docs`; retirar claims sub-2 ms/500-800x/40 % sin medición. **Medición:** test doc↔constantes + `check-links` + grep de cada claim retirado/corregido. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-17, U-38, U-53, U-58, U-60, U-163, U-184, U-187..U-191, U-194, U-195) · 2026-12-21 | FIND-1135 |
| `FIND-1158` | 🟡 Media | **Corregir enlaces y rutas documentales menores** | `docs/dev/workflow/PUBLISH.md:422` · `.opencode/skills/progreso/` · `docs/dev/architecture/adr/ADR-0011*` | — | 🟡 Media | 🆕 Pendiente | `PUBLISH.md:422` cita `docs/CHANGELOG.md` inexistente; la skill `progreso` apunta a `docs/avance`; ADR-0011 §Decision cita `src/node.rs` (hoy `src/node/mod.rs`). **Medición:** `check-links` 0 roto + cada ruta corregida apunta a un archivo existente. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-173, U-178, U-183) · 2026-12-21 | FIND-1157 |
| `FIND-1159` | 🟡 Media | **Backlog/task files coherentes** | `docs/dev/Backlog.md` · `docs/dev/tasks/` | — | 🟡 Media | 🆕 Pendiente | El censo del Backlog dice 284 y hay 61 filas; 33 tasks `active`+`COMPLETED`, 6 con doble frontmatter, 30 sin `status`; claves unknown solo reportadas; `in-progress` (29) vs `in_progress` (1). **Medición:** censo declarado = filas reales + frontmatter normalizado (0 sin `status`, 0 dobles). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-159, U-160, U-176, U-181) · 2026-12-21 | FIND-1113 |
| `FIND-1160` | 🟡 Media | **Contrato Node/TS: tipos, métrica, errores, ESM, APIs** | `vantadb/native/` · `vantadb/ts/` | — | 🟡 Media | 🆕 Pendiente | `index.d.ts` con `any`; parseo divergente de `distance_metric` Node/WASM; taxonomía de errores FFI común `{code,message,hint}`; TS solo ESM; vendor sin check de versión; `Client` WASM vs `NativeVantaDB` napi; tests de `NativeVantaDB`. **Medición:** `tsc --noEmit` sin `any` en el contrato + test de taxonomía por binding. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-63, U-65, U-66, U-77..U-80) · 2026-12-21 | FIND-1136 |
| `FIND-1161` | 🟡 Media | **Deuda SDK Python** | `vantadb-python/` | — | 🟡 Media | 🆕 Pendiente | Stubs `.pyi`/providers con drift; documentar `query_structured`; context manager en el sync; medir/borrar cache LRU por repr; `remove_edge` o documentar su ausencia; 6 métodos faltantes de `AsyncClient` o corregir el doc; configuración mypy. **Medición:** mypy configurado + tests de los métodos documentados. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-75, U-82..U-86, U-185) · 2026-12-21 | FIND-1138 |
| `FIND-1162` | 🟡 Media | **Alinear MSRV** | `vantadb/native/Cargo.toml` | — | 🟡 Media | 🆕 Pendiente | `1.94.1` vs workspace `1.95.0`: unificar + job que compile el MSRV. **Medición:** un único `rust-version` y `cargo +1.95.0 check --locked` verde. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-76) · 2026-12-21 | — |
| `FIND-1163` | 🟡 Media | **Hardening WASM** | `vantadb/wasm/src/` | — | 🟡 Media | 🆕 Pendiente | Consultar `navigator.storage.estimate()`/`persist()`; auto-save opt-in/hook `beforeunload`; duplicación `opfs.rs`↔`opfs_bridge.js`; meter WASM/Node en el gate por defecto. **Medición:** tests wasm de quota/autosave + el gate por defecto incluye wasm (declarado). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-70, U-71, U-73, U-74) · 2026-12-21 | FIND-1140 |
| `FIND-1164` | 🟡 Media | **Hardening MCP** | `vantadb-mcp/src/` | — | 🟡 Media | 🆕 Pendiente | `server.json` sin `packages`/`remotes`; lectura stdio sin tope; timeout no cancela `spawn_blocking` (instrumentar o aceptar); falta tool `similar_to_key`; 17 `unwrap_or("")` silencian tool calls malformadas; bench MCP mínimo; feature `sysinfo` sin consumidor; caveat de `total_bytes` (longitud de `Debug`). **Medición:** un test por ítem corregido + bench mínimo corrido. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-91..U-97, U-100) · 2026-12-21 | FIND-1141 |
| `FIND-1165` | 🟡 Media | **Hardening del proxy (resto)** | `vanta-proxy/src/` | — | 🟡 Media | 🆕 Pendiente | Guard de self-forwarding solo mira `config.upstream` y no `[[upstreams]]`; sin `DefaultBodyLimit` explícito; timeouts sin split connect/read, backoff sin jitter, retry de POST no idempotente; `PROXY.md` desalineado; comentario de tiempo constante vs `HashMap`; warn si upstream no es https. **Medición:** tests por ítem (self-forwarding con `[[upstreams]]`, body limit, retry POST no reintenta). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-107..U-111, U-114) · 2026-12-21 | FIND-1146 |
| `FIND-1166` | 🟡 Media | **Deuda `vanta-memory`** | `vanta-memory/src/` | — | 🟡 Media | 🆕 Pendiente | 3 orquestadores solapados sin canónico; documentar contrato single-writer del cursor L0; `global_llm_concurrency` sobre worker serial; `sanitize.rs` 50 % re-exports. **Medición:** doc del canónico + bench del concurrency antes/después. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-115..U-118) · 2026-12-21 | FIND-1153 |
| `FIND-1167` | 🟡 Media | **Benchmarks: clasificación y calidad** | `benches/` · `benchmarks/` | — | 🟡 Media | 🆕 Pendiente | Clasificar 12 benches no ejecutados; `hybrid_queries` a ≥10k + recall RRF; `generate_vectors` duplicado 6 veces a `benches/common`; `stress_test` no estresa; falta bench de graph traversal; nota RAM de `canonical_p99`; aviso temprano de datos en `param_sweep`; versionar artefactos BEIR/north-star; faltan `sdk_score_parity` y `hybrid_fusion_quality`. **Medición:** cada bench clasificado (corre/diferido) + los 2 nuevos benches con recall medido. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-137, U-139..U-144, U-148, U-149) · 2026-12-21 | — |
| `FIND-1168` | 🟡 Media | **Perf/observabilidad de código caliente** | `src/server/` · `src/sdk/` | — | 🟡 Media | 🆕 Pendiente | `route` con path crudo (usar `MatchedPath`), Prometheus no default, buckets HTTP saturan, `SearchProfile` no-op en release, spans faltantes; `cache_warmer` co-access O(n²); el read path materializa `to_vec()` y `node.clone()`. **Medición:** flamegraph antes/después + métricas con los buckets corregidos. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-138, U-146, U-147) · 2026-12-21 | FIND-1125 |
| `FIND-1169` | 🟡 Media | **Proceso CI/release** | `.github/workflows/` · `release-plz.toml` | — | 🟡 Media | 🆕 Pendiente | Sync de manifiestos emite warning `exit 0`; `release-plz.toml` cita módulos viejos; `release-verify` solo dispatch; nightly flotante en 2 sitios; `SECURITY.md` 0.9.x; `Backlog-negocio:121` conteos stale; hash `a840490` no existe. **Medición:** actionlint + gen-index verdes y cada ítem con su corrección verificable. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-153, U-154, U-156, U-157, U-165..U-167) · 2026-12-21 | FIND-1117 |
| `FIND-1170` | 🟡 Media | **Lote adaptadores** | `integrations/` | — | 🟡 Media | 🆕 Pendiente | READMEs prometen BM25 out-of-box; falta matriz mínima común; haystack `count_documents` sin filtros; mem0 README/`update_memory`/`delete_namespace`; `__version__` en 1/9; langchain `None` en `__all__`; crewai `pydantic` no declarado; letta `letta-client` sin importar; matriz de compatibilidad no corre en PR y techos viejos; `demo-acceptance` pinea `langgraph>=1,<2`. **Medición:** matriz de compatibilidad corriendo en PR por adapter + READMEs sin claims no verificados. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-119..U-129) · 2026-12-21 | FIND-1161 |
| `FIND-1171` | 🟡 Media | **Lote providers** | `providers/` | — | 🟡 Media | 🆕 Pendiente | Validar API keys, redactar, exponer timeouts/retries, budget/audit; key generada con `as_nanos` (colisión = upsert silencioso); lockfiles de providers fuera de audit; ~85 % duplicación → crate común; stubs/README incompletos; `.env.tokens.example` rutas viejas. **Medición:** clippy providers verde (lockfiles sincronizados hoy) + tests de key única y redacción. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-130..U-135) · 2026-12-21 | FIND-333 |
| `FIND-1172` | 🟡 Media | **Limpieza de repo y docs** | `.obsidian/` · `docs/user/discord/todo.md` · `.agents/skills/` | — | 🟡 Media | 🆕 Pendiente | 27 `.obsidian` trackeados; `docs/user/discord/todo.md`; 4 directorios vacíos; `.agents/skills` duplicado y DBs repetidas; 12 ficheros trackeados-ignorados y strays en la raíz. **Medición:** `git ls-files` filtrado por `.obsidian` → 0 + 0 dirs vacíos trackeados. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-171, U-174, U-175, U-199, U-200) · 2026-12-21 | FIND-1173 |
| `FIND-1173` | 🟡 Media | **Harness reproducible** | `.opencode/` | — | 🟡 Media | 🆕 Pendiente | `.opencode/` fuera de git y gates fragmentados; nombres inconsistentes (`vanta-*` vs `vantadb-*`) y monolitos (`vantadb-code/src/lib.rs` 6.067 líneas, `tools.rs` 6.305). **Medición:** gates consolidados en una entrada documentada + renombres decididos (con su mapa). | Origen: REVIEW-UNIFICADO-2026-12-18 (U-198, U-201) · 2026-12-21 | FIND-1170 |
| `FIND-1174` | 🟡 Media | **Correcciones del corpus Notion** | Notion (externo) | — | 🟡 Media | 🆕 Pendiente | Aplicar las 20 correcciones puntuales en Notion (no verificables desde el repo). **Medición:** las 20 correcciones aplicadas y verificadas en las páginas. | Origen: REVIEW-UNIFICADO-2026-12-18 (U-196) · 2026-12-21 | FIND-1157 |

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
| `MGR-05` | — | **Entity resolution (dims D7, ámbitos AM6)** | `src/entity/`, `src/graph.rs` | 🟡 3-4d | 🔴 Alta | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | (**VIVA · verificado 2026-11-27.** Medición: `rg -n "Fellegi-Sunter" src/entity/linking.rs` → `:1`, `:6`; el `mark_duplicate` que nombra esta fila es `ManualLink`: `rg -n "pub struct ManualLink" src/entity/linking.rs` → `:322` (doc `:316`), no hay `fn mark_duplicate` en `src/`; `rg -c "auto_resolve_entities" src` → 0; falta spec de API y LLM-juez) 🎯 OP: diseñar matching multi-señal (Fellegi-Sunter + embeddings + LLM-juez), fusión reversible con proveniencia, `mark_duplicate` manual como paso 1 y `auto_resolve_entities` como paso 2. OS: evaluar cascada vector-first top-K + LLM solo sobre candidatos; canonicalización de menciones. Tipo: investigación + spec de API. Cobertura: Propuesta §4 + Gobernanza; D7/AM6. Refs código: `src/entity/` (checker, scenes), `src/graph.rs`; Notion: dim 7 + ámbito 6. DoD: spec + Cierre MGR. Spec inicial fusionado D4 (2026-09-14): `git show 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` §Governance — `mark_duplicate` manual (v0.7) → automática (v1.0). · Evidencia (verificación HEAD 2026-10-01): slice determinista **ya implementado** (WIRE-05): `src/entity/linking.rs:1-3` (Fellegi-Sunter + embeddings), `mark_duplicate` `:316`; pendiente solo LLM-juez + `auto_resolve_entities` (0 hits). | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01 |
| `MGR-06` | — | **Conflict detection/resolution (AM8)** | `src/sdk/types/record.rs`, `vantadb-mcp/src/axioms.rs` | 🟡 3d | 🔴 Alta | 🆕 Pendiente | 🎯 OP: diseñar detección, clasificación y resolución guiada (AGM/TMS: justificaciones IN/OUT, nogoods, invalidación por retirada). OS: evaluar `detect_conflicts`/`resolve_conflict`, conflict-aware retrieval (CARE). Tipo: investigación + spec. Cobertura: Propuesta §4 + §2.4; AM8/D6. Refs código: `superseded_by`, `vantadb-mcp/src/axioms.rs`, dream contradiction provenance; Notion: ámbito 8. DoD: spec + Cierre MGR. Spec inicial fusionado D4 (2026-09-14): `git show 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` §Governance — `detect_conflicts` + loop de ejemplo. Medición: `git cat-file -e 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` -> exit 0 y `git cat-file -e HEAD:docs/dev/research/archive/Investigacion-plan.md` -> exit 128 (2026-11-30). | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01 |
| `MGR-07` | — | **Skills extract/use (D4)** | `src/skills.rs`, `vanta-memory/src/core/skill/` | 🟡 3d | 🟠 Media | 🆕 Pendiente | 🎯 OP: diseñar generalización del runner dreamer, curaduría anti-library-drift, competición entre skills. OS: evaluar `extract_skills`/`use_skill`, `SkillVersion`, sink. Tipo: investigación + spec. Cobertura: Propuesta §4; D4. Refs código: `src/skills.rs`, `vanta-memory/src/core/skill/` (extractor, sink, versions); Notion: dim 4. DoD: spec + Cierre MGR. Spec inicial fusionado D4 (2026-09-14): `git show 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` §Governance — `extract_skills` + tests de integración propuestos. Medición: `git cat-file -e 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` -> exit 0 y `git cat-file -e HEAD:docs/dev/research/archive/Investigacion-plan.md` -> exit 128 (2026-11-30). | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01 |
| `MGR-08` | — | **Consolidación automática L2→L3 + grafo de reemplazo (C4)** | `vanta-memory/src/core/dream/`, `src/sdk/api/memory.rs` | 🟡 3d | 🟠 Media | 🆕 Pendiente | 🎯 OP: diseñar `consolidate(ns)` automático con puerta de calidad y grafo de reemplazo de obsoletos. OS: evaluar SCD Tipo 2, invalidación row-level, dream/promote como base. Tipo: investigación + spec. Cobertura: Propuesta §4; C4/D3/AM5. Refs código: `vanta-memory/src/core/dream/`, `supersede`; Notion: Evolución + Vigencia. DoD: spec + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01, MGR-14 (política resúmenes) |
| `MGR-09` | — | **Auditoría de vigencia + retention policies (AM5)** | `src/sdk/types/record.rs` | 🟢 2d | 🟠 Media | 🆕 Pendiente | 🎯 OP: diseñar `audit_vigency`, TTL semántico, decaimiento por tipo, freshness en selección. OS: evaluar predicción de duración, auditoría programada. Tipo: investigación + spec. Cobertura: Propuesta §4; AM5/D5/C4. Refs código: `expires_at_ms`, `purge_expired`; Notion: ámbito 5. DoD: spec + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01 |

### Track B — Temporal (D5, AM3/AM4/AM5)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-11` | — | **Ranking y decaimiento temporal (AM3/AM5)** | `src/sdk/search/fusion.rs` | 🟡 2-3d | 🟠 Media | 🆕 Pendiente | 🎯 OP: diseñar ranking temporal (no solo filtro `valid_at`), decaimiento por tipo con beta, ventanas/conteos/frecuencia. OS: evaluar REMem/Zep (vector recall + grafo bitemporal). Tipo: investigación + spec. Cobertura: Propuesta §2.4; AM3/AM5/C3. Refs código: `sdk/search/fusion.rs`; Notion: ámbitos 3 y 5. DoD: spec + Cierre MGR. **Medición:** spec de ranking temporal/decay + benchmark de relevancia por ventana temporal antes/después. | Origen: P49 (Notion+auditoría 2026-09-14) | — |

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
| `MGR-18` | — | **Auto-evaluación: reliability, lagunas, revalidación (D8)** | `src/`, `vanta-memory/src/` | 🟡 2-3d | 🟢 Nice-to-have | 🆕 Pendiente | 🎯 OP: diseñar reliability scores, detección de lagunas, revalidación proactiva, P(IK). OS: evaluar monitoring-control (Nelson-Narens), verbalized confidence + abstención. Tipo: investigación + spec. Cobertura: Propuesta Anexo A; D8. Refs código: `operational_metrics`, `SceneMeta.heat`, `audit_text_index`; Notion: dim 8. DoD: spec + Cierre MGR. **Medición:** spec de reliability/lagunas/revalidación + evaluación con scores calibrados vs baseline. | Origen: P49 (Notion+auditoría 2026-09-14) | — |

### Track G — Validación

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-20` | — | **Adopción: 3–5 usuarios en producción (casos §3)** | `docs/` (plan) | 🟢 1-2d | 🟢 Nice-to-have | 🆕 Pendiente | 🎯 OP: planificar criterios, tracking y testimonios. OS: definir DoD de "caso en producción". Tipo: planeación. Cobertura: Propuesta §5; SDKs §3. Refs Notion: SDKs, Roadmap. DoD: plan + Cierre MGR. **Medición:** 3–5 usuarios en producción con tracking y testimonios registrados según el plan. | Origen: P49 (Notion+auditoría 2026-09-14) | — |

### Track H — Docs

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `MGR-23` | — | **PI-2 ADRs automáticas + memoria de convenciones (decisiones y reglas del proyecto)** | `docs/dev/architecture/adr/`, `vanta-memory/src/core/dream/`, `src/skills.rs` | 🟡 3-4d | 🟠 Media | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | (**CAMBIADA · verificado 2026-11-27.** Medición: la spec existió y sigue íntegra en historia: `git show 542b352a0:docs/dev/research/mgr-23-24-memoria-proyecto.md` → §2 "MGR-23 — ADRs automáticas + memoria de convenciones" en `:38`; el archivo **ya no está en el árbol** porque lo borró `7114ec20f` (2026-10-24, respaldo en Notion): `git cat-file -e HEAD:docs/dev/research/mgr-23-24-memoria-proyecto.md` → exit 128; falta Cierre MGR) 🎯 OP: diseñar detección de cambios arquitectónicamente significativos (git diff → LLM-juez) + generación de ADRs en formato MADR + memoria de convenciones (estilo, lints, AGENTS.md, runbooks) con detector de deriva. OS: evaluar ventana de contexto 3–5 ADRs previos (temporal+conceptual locality), aprobación humana antes de archivar (patrón dream/approve), supersession de ADRs reemplazados. Tipo: investigación + spec. Cobertura: PI (compone D4/D6/D8); hub Notion PI. Refs código: `docs/dev/architecture/adr/`, `vanta-memory/src/core/dream/` (approve/reject como patrón), `SkillRecord`; literatura: ICSA-2024 (GPT-4 0-shot relevante pero sub-humano; GPT-3.5 few-shot ≈), DRAFT-2025 (RAG few-shot tuning), Context-Matters-2026 (Last_K 3–5 ≈ All_N), cADR (detección + MADR + git workflow + skill de agente). DoD: spec (`adr_propose`/`adr_approve`, convenciones versionadas) + research-doc + Cierre MGR. | Origen: P49 (Notion+auditoría 2026-09-14) | Dep: MGR-01, MGR-07 (skills) |

---

## Phase 53: 🧬 Esquema v0.7.0 — migración única (IMPL-MGR, consume P49)

> Origen: decisión owner 2026-09-24 (D2 del plan post-investigación) — **migración única** de MGR-10 (bitemporalidad) + MGR-12 (confianza) + MGR-13 (cuarentena) en UN solo breaking change de schema, condicionada a que cada MGR cierre su research-doc (Cierre MGR = research-doc + preguntas owner + plan de implementación). Alcance 0.7.0: primitivas + superficies; derivación/grounding completo y automatización total quedan v1.0. Breaking ilimitado pre-lanzamiento (nadie usa los paquetes). Esta fase sustituye la fila "P51 IMPL-MGR" previa del Exec Summary.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `SCH-09` | — | **Edge: `properties` + validez temporal (`valid_at_ms`/`invalid_at_ms`) en el grafo** | `src/node/edge.rs`, `src/graph.rs`, `src/sdk/serialization/` | 🟡 2-3d | 🟠 Media | 🆕 Pendiente | 🎯 OP: `Edge` hoy tiene 5 campos (`target/label_id/weight/reverse/created_at_ms`, `src/node/edge.rs:9`) sin propiedades ni ventana de validez; añadir `properties: BTreeMap<String, FieldValue>` + `valid_at_ms`/`invalid_at_ms` opcionales (semántica grafo-bitemporal Zep/Graphiti; SurrealDB RELATE) + backfill (`valid_at=created_at_ms`) + filtros por ventana en las queries de SCH-03. OS: diseñar dentro de SCH-01 (misma migración v2, sin segundo breaking). Evidencia: **VIVA HEAD 2026-11-27**, Medición: `rg -n "pub struct Edge" src/node/edge.rs` → `:9`, 5 campos `target/label_id/weight/reverse/created_at_ms`, sin `properties` ni `valid_at_ms`. Tipo: implementación breaking. Cobertura: §B3/§II.2 informes; dim 5; ámbitos 2/3. Refs código: `src/node/edge.rs`, `src/graph.rs`, `src/sdk/serialization/`. DoD: edges con properties/t_valid + roundtrip export/import + query por ventana + tests. | Origen: auditoría externa 2026-09-25 | — |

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

### P1 + P2 + P3 — hallazgos de S1 (CI + release mechanics, 18 filas)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### P2 + P3 — hallazgos de las waves W0-W10 (sin fila propia hasta ahora)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|

### Pendiente del release v0.9.0 no cubierto por la auditoría

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|----|-----------|----------|---------------|----------|-----------|--------|-------------|------------|--------------|
| `FIND-454` | 🟢 Baja | **npm `vantadb-node` expone `0.0.0-stage` como version placeholder en el dist-tag** | `vantadb/native/package.json` (npm publish de staging) | 🟢 1h | 🟢 Nice-to-have | ⏸️ Icebox (owner 2026-12-07) | (Alta 2026-10-20) Qué rompe: el primer publish de `vantadb-node` se hizo desde el staging de npm, que deja `0.0.0-stage` como version placeholder; el dist-tag `latest` ya apunta a 0.9.0 pero la version placeholder sigue visible en la pagina del paquete. Por que importa: es ruido de superficie publica en un paquete recien lanzado (npm install no la elige, pero un lector la ve y un scanner la reporta). Fix: republicar la 0.9.0 desde la cuenta real con un token direct-capable y eliminar el placeholder, o documentarlo en el README del paquete. Verif: la pagina del paquete en npm no muestra `0.0.0-stage`. **Medición:** `npm view vantadb-node versions --json` → `["0.0.0-stage", "0.9.0"]` (2026-12-12): el placeholder sigue publicado. | Origen: auditoría profunda v0.9.0 (2026-10-20) · Ver: `docs/dev/reviews/2026-10-20-release-v0.9.0-postmortem.md` | - |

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

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `NOT-04` | 🟡 Media | **Poda Dinámica por Entropía Semántica (Gobernanza L0)** | `vanta-memory/src/core/record/`, `src/sdk/api/memory.rs` | 🟡 1-2d | 🟡 P2 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Inspirado en REMem (ICLR 2026) y MemGPT: calcular score de entropía informacional y densidad de entidades antes de promover de L0 a L1, descartando ruido conversacional trivial. **Medición:** spec de poda por entropía + benchmark de retención/calidad L0→L1 vs baseline. | Bloque 4 §3.2 | — |
| `NOT-06` | 🟠 Alta | **Poblado y Sincronización Total de las 71 Páginas Canónicas de Notion (`VantaDB Docs`)** | Notion `3d4d0445975680f2a5fce53ad196a8ba` (8 Dimensiones, 6 Áreas del Ciclo de Vida, 10 Ámbitos Afectados, Track PI `MGR-22..25`, PDR, Arquitectura, Storage, ADRs, DX y Benchmarks) | 🟡 1-2d | 🟠 P1 | 🟡 Pendiente - requiere al owner: walk de las 71 | Auditar, restaurar de papelera (`in_trash: false`) y poblar exhaustivamente las **71 páginas canónicas de Notion** (incluyendo las 8 dimensiones `D1`–`D8`, las 6 áreas del ciclo de vida `C1`–`C6`, los 10 ámbitos afectados `AM1`–`AM10` y el Track PI `MGR-22..25`) sin páginas vacías ni referencias obsoletas (`v0.6.1`/`v0.7.0`). **Veredicto HEAD 2026-11-27: NO-VERIFICABLE-DESDE-EL-REPO.** En vivo (Notion MCP): "VantaDB Docs" `3d4d0445975680f2a5fce53ad196a8ba` existe y no esta en papelera, con **8 secciones** y **38 hijas de profundidad 2**; la busqueda `v0.6.1` devuelve 0 resultados y `v0.7.0` solo fuera del arbol. **El fichero de evidencia que la fila cita (`auditoria_pre_ejecucion_notion_cerebro_y_cierre.md`) no existe en el repo**, y el plan archivado afirma 100 % (`docs/dev/plans/archive/2026-11-03-master-execution-plan.md:617-634`). Requiere al owner: (1) decidir si el "100 %" del plan se acepta como evidencia o se exige el walk de las 71 paginas con el DoD del propio plan (0 vacias, 0 refs `v0.6.1`); (2) acceso al workspace de Notion; (3) guardar el informe en `docs/dev/reviews/`. Verificación: docs/dev/tasks/PARCIALES-verificacion-B.md **Medición:** walk de las 71 páginas canónicas con 0 vacías y 0 referencias obsoletas, informe archivado en `docs/dev/reviews/`. | Directriz 1.3, Bloque 4 | — |

### 7. Dimensión Científica: Extracción de Valor de Mem0 y Benchmark LOCOMO (Bloque 5)

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/` — cierre 2026-11-22 / [`activo/wontfix-archive.md`](avance/activo/wontfix-archive.md).)*

### 8. Dimensión de Lanzamiento Técnico y Activos GTM Automatizables (Bloques 6 y 7)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `GTM-05` | 🟠 Alta | **Landing Page en Vercel (`vantadb.dev`) con Waitlist Doble y Rieles VE** | Proyecto web en Vercel (`vantadb.dev`) | 🟡 1-2d | 🟠 P1 | ⏸️ Bloqueada: requiere al owner: DNS | **Veredicto HEAD 2026-11-27: PARCIAL-REAL.** Spec y contrato de UI **en repo** (`docs/dev/strategy/VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:137-160`: tracks `v1`/`teamsync`, `POST /api/waitlist`). **Lo que falta no es codigo:** `vantadb.dev` **no resuelve** (DNS NXDOMAIN y "Host desconocido", medido 2026-11-27; coherente con `BND-07` "sin DNS" en `Backlog-negocio.md:66`). Requiere al owner: (1) registrar/delegar el dominio y apuntarlo a Vercel; (2) estado de la cuenta Vercel (deploy activo, dominio asignado); (3) proveedor de pagos - no verificable desde el repo. Verificación: docs/dev/tasks/PARCIALES-verificacion-B.md | D4, D13, BND-07 | — |
| `GTM-09` | 🟠 Alta | **Página `/enterprise` (`starting at $750/month`) y One-Pager Ejecutivo OEM (`Q15` + `Q16`)** | `docs/dev/strategy/OEM_ONE_PAGER.md`, ruta `/enterprise` en `vantadb.dev` | 🟢 1d | 🟠 P1 | ⏸️ Bloqueada: requiere al owner: deploy + precio | **Veredicto HEAD 2026-11-27: PARCIAL-REAL.** El One-Pager ejecutivo OEM **existe y lleva el precio**: `docs/dev/strategy/OEM_ONE_PAGER.md:86` ("Starting at $750 / month", escalando a ~$1,000). La ruta `/enterprise` esta **especificada** (`VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:78-80`) pero el dominio no resuelve (NXDOMAIN, 2026-11-27). Requiere al owner: (1) deploy de la ruta cuando exista DNS (ver `GTM-05`); (2) decision de publicar el precio tal cual - la recomendacion del barrido es si: ya esta escrito y coincide con `Backlog-negocio.md:96`. Verificación: docs/dev/tasks/PARCIALES-verificacion-B.md **Medición:** `/enterprise` desplegada con DNS resuelto, precio decidido por el owner y one-pager enlazado. | BIZ-05, Q15, Q16 | — |

### Hallazgo pendiente del cierre del Paso 23

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/` el 2026-11-19 — pase 2 de bookkeeping `consolidation-2026-11-07`.)*

---

### 9. Gate Fase A, Certificación DX-10 y Validación de Entornos (Paso 25)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-1175` | 🔴 Crítica | **Stranger Test Humano (2–3 Desarrolladores Externos Sin Contexto)** | `docs/dev/FASE-A.md`, `docs/user/QUICKSTART.md`, `README.md` | 🟡 2d | 🔴 P0 | 🟡 Pendiente (2026-11-27: sacada de `v0.11.0` por decision del owner — hay 4 dias hasta el 01-dic) | Someter a 2–3 desarrolladores externos al Stranger Test siguiendo exclusivamente el Quickstart de 60s sin asistencia del equipo de desarrollo, recogiendo las fichas de evaluación `usuario-01..05`. Protocolo y arnés DX-10 listos; ejecución asignada al fundador previa al post de Show HN. **Validación:** 5 fichas completas, 0 bloqueos críticos y veredicto GO unánime pre-lanzamiento v0.10.0. **Medición:** 5 fichas completas `usuario-01..05`, 0 bloqueos críticos y veredicto GO unánime. | DX-10, EXE-03, R-05 · Ver: FASE-A (gate humano) | — |

---

## 📥 Alta 2026-11-07 — Brechas Críticas de Integridad Cognitiva L1 y Deriva Estratégica Pre-`v0.10.0`

> Origen: Auditoría forense cruzada contra `HEAD` (`97c9623c8`), `docs/dev/extraccion/OpenViking/OPENVIKING.md`, `docs/dev/extraccion/transversal/CONSOLIDATED.md` y `docs/dev/strategy/` durante la planificación de la ventana técnica pre-diciembre (`2026-11-07` → `2026-12-01`).

> *(Todas las filas de este bloque se migraron a `docs/dev/avance/activo/operaciones.md` — `DOC-24` cerrado el 2026-11-22.)*

## 📥 Alta 2026-11-08 — Superficie MCP, Code Mode/PTC y brechas de operación post-lanzamiento

> Origen: investigación de viabilidad de Cloudflare Code Mode y Anthropic Programmatic Tool Calling contra `HEAD` (`dba447539`), más verificación forense de 8 brechas propuestas. Solo se registran filas verificadas contra código o documentación oficial; las afirmaciones no reproducibles se descartaron explícitamente.

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-654` | 🟡 Media | **minimatch@10.2.5 (GHSA, Dependabot #104) sin camino limpio de parche — waiver documentado** | `vantadb/ts/package-lock.json` | 🟡 espera upstream | 🟡 P2 | 🆕 Pendiente | (Alta 2026-11-18) DoS por ReDoS que exige patron glob controlado por atacante con optimizationLevel>=2; minimatch vive solo en devDeps (eslint, glob, test-exclude) sobre patrones propios del repo. Sin backport a 10.x y test-exclude@8.0.0 (latest) sigue exigiendo ^10.2.2 — forzar overrides a ^11 elimina APIs (makeRe, Minimatch#regexp) que los padres usan y solo cubriria la rama anidada si los padres se mueven. Accion recomendada (triaje agente): esperar a que test-exclude/Dependabot publiquen el bump conjunto; si se fuerza, usar >=11.0.7 (11.0.0-11.0.6 tiene otro DoS GHSA-cf2h-pxjq-68xw). Revisar junto al proximo triaje de alertas. **Medición:** `rg -n minimatch vantadb/ts/package.json vantadb/native/package.json` → overrides `>=11.0.7` (ts) y `11.0.10` para `<11.0.1` (native) vigentes (2026-12-12).| Origen: triaje Dependabot 2026-11-18 | — |

---

## 📥 Alta 2026-11-22 — Auditoría Integral de los 59 Benchmarks/Evals y Mapa de Estándares de Industria (2025–2026)

> Origen: Auditoría forense individual con 60 subagentes de solo lectura sobre los 59 ejecutables de `benches/`, `benchmarks/`, `evals/`, `tests/certification/`, `vantadb/native/` y `vantadb/ts/`, cruzada contra investigación en internet de estándares y tendencias 2025–2026 (*AMB / LoCoMo-Fixed*, *BEAM*, *MemoryAgentBench* ICLR 2026, *HaluMem* EMNLP 2026, *COLLABMEM* EMNLP 2026, *Ghost Vectors* `arXiv:2606.18497`, *ProMCP* ACL 2026, *MCP-Universe*, *GraphRAG-Bench* `arXiv:2506.02404`, *BRIGHT* `arXiv:2407.12883`, *VectorDBBench 1.0* y *Browser OPFS/IndexedDB WASM*). *(Nota: `FIND-662` y `FIND-663` se completaron de inmediato el 2026-11-22 y migraron a [`docs/dev/avance/activo/operaciones.md`](avance/activo/operaciones.md).)*

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|

---

## 📥 Alta 2026-11-23 — Auditoría Pre-Release 1-Dic: Integración Scopegrain (`VB-*`), Higiene SemVer/Regla-11, Reconciliación Notion y Extracción

> Origen: Auditoría integral pre-lanzamiento (`01f49309c`) cruzando `HEAD` contra las peticiones de integración de **Scopegrain `v0.1.1`** (`VB-1..VB-22`), el árbol completo de **Notion (`VantaDB Docs` + decisiones `Negent Mind`)**, la revisión estructural de módulos (`A1..E3`) y los 43 backlogs de extracción (`docs/dev/extraccion/`).

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-689` | 🔴 Crítica | **Guardrail de transferencia GitHub `ness-e/Vantadb` → `NegentMind/vantadb` (Trusted Publishing OIDC en crates.io/PyPI, manifests, fórmulas y badges)** | `Cargo.toml` · `vantadb-python/pyproject.toml` · `vantadb/ts/package.json` · `vantadb/native/package.json` · `release-plz.toml` · `Formula/vantadb.rb` · `README*.md` | 🟡 4h | 🔴 Alta | ⏸️ Bloqueada: decisión de fecha exacta de transferencia del owner | La decisión D2/H2 en Notion prevé transferir el repositorio a la organización `NegentMind` para el lanzamiento del 1–4 Dic. Cambiar `repository_owner` invalida inmediatamente el OIDC Trusted Publishing de `crates.io` y `PyPI` si no se actualizan primero los publishers en ambos registros y todas las URLs canónicas del repo. Acción: preparar script/checklist atómico de cambio de org y no ejecutar la transferencia en mitad de un PR `release-plz-*`. **Medición:** `git remote get-url origin` → `https://github.com/ness-e/Vantadb.git` (la transferencia a `NegentMind` no se ejecutó; 2026-12-12).| Origen: cruce Notion `Negent Mind` D2/H2 vs `docs/dev/workflow/PUBLISH.md` | — |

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


## Harness y memoria 2026-12-02 - el techo de jobs ignoraba la RAM libre

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## Harness 2026-12-02 (3) - el sincronizador de versiones no corre en local

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## Harness 2026-12-02 (4) - los Cargo.lock de los crates standalone

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## Release 0.10.0 2026-12-03 - el flag que mantenia rojo el gate de API

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## CI/CD 2026-12-03 - la cache de Rust se desaloja a si misma

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## CI/CD 2026-12-03 (2) - clippy serializaba 11 jobs

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## CI/CD 2026-12-03 (3) - la cache la llenaba rust-cache, no sccache

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## CI/CD 2026-12-03 (4) - los dos lanes muertos: un permiso que no se propago

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## Harness 2026-12-03 - el validador de filas corre antes del commit

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## CI/CD 2026-12-03 (5) - el pre-push duplicaba CI

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## CI/CD 2026-12-03 (6) - el delta de la API se mide, no solo se compara

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## CI/CD 2026-12-04 - el cuelgue de 50 minutos

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## CI/CD 2026-12-04 (2) - dos hallazgos de review, reconocidos

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


## API 2026-12-04 - el registro de deltas estaba dos releases atras

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|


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

## Media 2026-12-21 - Análisis crítico de grafos UA+Graphify: 8 hallazgos para revisión y decisión (1)

| ID | Severidad | Hallazgo | Archivo:línea | Esfuerzo | Prioridad | Estado | Descripción | Relaciones | Dependencias |
|---|---|---|---|---|---|---|---|---|---|
| `FIND-1113` | 🟡 Media | **Revisión, validación y decisión a fondo de los 8 hallazgos del análisis crítico UA+Graphify** | `docs/dev/tasks/FIND-1113.md` | 🟡 1d | 🟡 Media | ⏳ Pendiente | Cada hallazgo (god nodes, modularidad débil, 50% islas, tests sin vincular, docs desbordadas, monolitos, corpus contaminado, identidad ambigua) recibe veredicto documentado (real / artefacto / intencional) con medición reproducible y acción aceptada → tareas hijas. Caveat: grafo UA 2026-12-20 adoptado sin gate de publicación. | Origen: análisis crítico de grafos 2026-12-21 (UA + Graphify) | - |
