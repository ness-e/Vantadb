---
title: Avance — Investigaciones (INV)
kind: review
status: active
description: "COMP-001/002/003/004/005/007/011/015/020/030 catalogados en historial/backlog-history.md → P10. Incluyen SQ8/PQ, HNSW persist, in-filter, bitset, params, inline u128, CRUD tombstones, hybrid pipeline, RRF fusion, survival mode"
tags: [vantadb, avance, investigacion, research]
---

# Avance — Investigaciones (INV)

> Catálogo de investigaciones completadas. Los reportes viven en `docs/dev/research/`. Cero cambios de código en la mayoría (diseño/auditoría), a menos que se indique.

## Fase 1 — Seguridad y críticos

### INV-001: RUSTSEC Advisory Audit ✅ (2026-07-29)
- **Fuente:** Backlog (Investigaciones de Seguridad) `INV-001`
- **Resultado:** Auditoría de advisories RUSTSEC. Hallazgo: bincode 1.x→2.0 ya migrado (AUD-03), rustls-pemfile ya en v2. Duplicado cerrado: `AUDREP-51` (mismo advisory RUSTSEC-2023-0089).
- **Ids:** `INV-001`

### INV-024: Unsafe Blocks Audit ✅ (2026-07-30)
- **Fuente:** Backlog (Phase 1 — Security & Critical) `INV-024`
- **Resultado:** Auditoría de bloques `unsafe`. 7 hallazgos UB cubiertos por AUDIT-03 (Miri). Reporte: `docs/dev/research/` (vía ARCHIVO_HISTORICO §INV-024).
- **Ids:** `INV-024`

## Fase 4 — Engineering Health

### INV-002: Memory Telemetry Correction ✅ (2026-07-30)
- **Fuente:** Backlog (Phase 4 — Engineering Health) `INV-002`
- **Ids:** `INV-002`

## Investigaciones de diseño (julio 2026)

### INV-006: Blog series completion — plan de finalización
- **Resultado:** ✅ Plan para la serie de blogs; cubre MKT-10 ("AI Agent Memory" campaign con DoD medibles).
- **Ids:** `INV-006`

### INV-007: Competitive benchmark vs LanceDB/Chroma — diseño
- **Resultado:** ✅ `docs/dev/research/INV-007-competitive-benchmark-lancedb-chroma.md` (19.8KB). Veredicto: NO publicar en `ann-benchmarks` (repo sin mantenimiento, recomienda VIBE) — usar solo datasets HDF5 + metodología Recall-QPS. Harness standalone Python (`benchmarks/competitive/run_competitive_benchmark.py`) con glove-100-angular + sift-128-euclidean. Slicing vertical 3 slices (harness+JSON → tabla web → CI). 10 fuentes citadas. Cero cambios de código.
- **Ids:** `INV-007` (+ `INV-007-B` ✅ implementado 2026-08-05, commit `58061ab8` — competitive_benchmark.json + competitive-table web)

### INV-008: Batch Queries Python SDK — diseño
- **Resultado:** ✅ `docs/dev/research/INV-008-batch-queries-python-sdk.md` (10.9KB). Gate: `search_batch(vectors, top_k)` YA existía. Gap real: no acepta SearchRequest completo. Propuesta `search_batch_requests()`. Veredicto YAGNI: método nuevo en binding, wrapper Python puro descartado. Cero cambios de código.
- **Ids:** `INV-008` (+ `INV-008-B` ✅ implementado 2026-08-05, commit `90fd3532`)

### INV-009: Phrase Queries + Term Positions — diseño
- **Resultado:** ✅ `docs/dev/research/INV-009-phrase-queries-term-positions.md` (13.8KB). Gate: infrastructure phrase-ready YA existía (`TextQueryPlan.phrases`, `token_positions`, `text_positions_match_phrase` + 12 tests). Gaps: sintaxis IQL, enforcement, highlight. Veredicto tantivy: CUSTOM (YAGNI) — duplicaría índice, ~40 crates. Cero cambios de código.
- **Ids:** `INV-009` (+ `INV-009-B` ✅ implementado 2026-08-05, commit `995258e9` — `Condition::TextMatch` + highlight contiguo)

### INV-010: ACID rollback multi-capa completo — diseño
- **Resultado:** ✅ Diseño de rollback multi-capa. Ver core-engine.md (ACID Fase 2-3).
- **Ids:** `INV-010`

### INV-011: Core-Server Separation — auditoría
- **Resultado:** ✅ **Separación YA limpia — sin cambios requeridos.** Server deps todas optional detrás de features; verificado mecánicamente con `cargo tree` y `cargo check`. Observación menor: `server = ["cli",...]` acopla server→cli (intencional). Doc: `docs/dev/research/INV-011-core-server-separation.md`. Cero cambios de código.
- **Ids:** `INV-011`

### INV-012: Anti-Locality Disk Layout — re-evaluación
- **Resultado:** ✅ **WONTFIX CONFIRMADO — NO re-abrir.** Re-run `benches/vfile_search.rs`: mejora locativa ~7.0% (614.5ms vs 571.5ms compacted), inferior al 15% requerido. LSM/multi-level NO alteraron el resultado. Re-apertura hipotética requiere dataset 1M+ cold-cache. Doc: `docs/dev/research/INV-012-antilocality-reevaluation.md`. Cero cambios de código.
- **Ids:** `INV-012`

### INV-013: JSON-LD structured data — auditoría
- **Resultado:** ✅ Doc: `docs/dev/research/INV-013-jsonld-structured-data.md`. **JSON-LD AUSENTE** — Next.js 16 Metadata API NO genera JSON-LD; propuesta schema.org/SoftwareApplication emitido manualmente. Cero cambios de código.
- **Nota 2026-08-04:** la entrada anterior afirmaba JSON-LD implementado (WEB-13) — **FALSA**: WEB-13 fue Pages Router que ya no existe; los commits citados son de OG/canonical. JSON-LD sigue pendiente en Backlog.
- **Ids:** `INV-013` (+ `INV-013-B` ✅ implementado 2026-08-05, commit `1d072f4a`)

### INV-014: Light mode (CSS muerto) — auditoría
- **Resultado:** ✅ Doc: `docs/dev/research/INV-014-light-mode-css.md`. Premisa invertida — **NO existe CSS light muerto; el sitio es LIGHT-ONLY por diseño**. Recomendación: eliminar plomería DARK inerte (`theme-provider` + `theme-toggle` + dep next-themes, YAGNI). NO reactivar dark mode.
- **Ids:** `INV-014` (+ `INV-014-B` ✅ implementado 2026-08-05, commit `6e7b91b8`)

### INV-015: Touch targets < 44px — auditoría
- **Resultado:** ✅ Doc: `docs/dev/research/INV-015-touch-targets-44px.md`. ~23 componentes no cumplen 44×44 (2 icon buttons 14px → severo). Inventario priorizado P0-P4. Cero cambios de código.
- **Ids:** `INV-015` (+ `INV-015-B` ✅ implementado 2026-08-05, commit `532788d2`)

### INV-016: Motion-duration tokens — auditoría
- **Resultado:** ✅ Doc: `docs/dev/research/INV-016-motion-duration-tokens.md`. **NO existen tokens de duración/easing.** Propuesta CSS vars + mapa JS `MOTION`. Cero cambios de código.
- **Ids:** `INV-016` (+ `INV-016-B` ✅ implementado 2026-08-05, commit `6afb37c3`)

### INV-017: sccache en CI — investigación (2026-08-02)
- **Resultado:** ✅ `docs/dev/research/INV-017-sccache-ci.md`. Hallazgo clave: `.opencode/AGENTS.md` afirmaba falsamente sccache implementado (drift, 0 matches en `.github/`); corregido. Diseño: `mozilla-actions/sccache-action@v0.0.11`. **Implementado** vía GH-143 (commits `44404c7d`, `1f9f5c41`): Windows tests 14m29s → 8m35s (−40.7%).
- **Ids:** `INV-017`

### INV-019: Advanced Tokenizer (Unicode + Stopwords)
- **Resultado:** ✅.
- **Ids:** `INV-019`

### INV-025: Scoping Search Quality v2
- **Resultado:** ✅ `SEARCH_QUALITY_V2_SCOPING.md`, contrato INV-009-B (2026-08-05, commit `023d6e89`).
- **Ids:** `INV-025`

## Investigaciones de web/UX (5 agosto 2026)

- **INV-005-A:** error.tsx App Router + drop dep muerta @mdxeditor/editor ✅ commit `6d0b84ec`
- **INV-013-B:** JSON-LD schema.org/SoftwareApplication en layout root ✅ commit `1d072f4a`
- **INV-014-B:** Eliminar plomería dark inerte ✅ commit `6e7b91b8`
- **INV-015-B:** Touch targets 44px + iconos X h-5 ✅ commit `532788d2`
- **INV-016-B:** Motion tokens duration/ease ✅ commit `6afb37c3`

## Índice de reportes

| Reporte | Ubicación |
|---|---|
| INV-007 | `docs/dev/research/INV-007-competitive-benchmark-lancedb-chroma.md` |
| INV-008 | `docs/dev/research/INV-008-batch-queries-python-sdk.md` |
| INV-009 | `docs/dev/research/INV-009-phrase-queries-term-positions.md` |
| INV-011 | `docs/dev/research/INV-011-core-server-separation.md` |
| INV-012 | `docs/dev/research/INV-012-antilocality-reevaluation.md` |
| INV-013 | `docs/dev/research/INV-013-jsonld-structured-data.md` |
| INV-014 | `docs/dev/research/INV-014-light-mode-css.md` |
| INV-015 | `docs/dev/research/INV-015-touch-targets-44px.md` |
| INV-016 | `docs/dev/research/INV-016-motion-duration-tokens.md` |
| INV-017 | `docs/dev/research/INV-017-sccache-ci.md` |
| AUDIT-02 | `docs/dev/research/AUDIT-02-2026-08-06.md` |

## P10 — Competitive features catalog (investigado + decidido)

`COMP-001/002/003/004/005/007/011/015/020/030` catalogados en `historial/backlog-history.md` → P10. Incluyen SQ8/PQ, HNSW persist, in-filter, bitset, params, inline u128, CRUD tombstones, hybrid pipeline, RRF fusion, survival mode.

## Investigaciones de ingeniería de agentes (agosto 2026)

### TIR-03: Mitigación/contención primero en incidentes - decisión (2026-08-12)
- **Fuente:** Backlog P18 `TIR-03` (gap-01 FALTA#15, REPORTE-FINAL §3.3-15)
- **Resultado:** Decisión IMPLEMENTAR docs mínimos — nueva Fase 0.5 Contención/Estabilización en `docs/dev/references/bug-workflow.md:18` (revert/pausar + registrar ANTES del debug; no reemplaza el Iron Law). Doc: `docs/dev/research/2026-08-10-agent-engineering/TIR-03-decision.md`. Review P2-01 vanta-review ✅ approve.
- **Ids:** `TIR-03`

### TSYS-06: Chaos/resilience del task-system — decisión runner DEFER (2026-08-16)
- **Fuente:** Backlog P17 `TSYS-06` + P18 `TIR-07` (misma brecha)
- **Resultado:** Decisión **DEFERIR el chaos runner** — tests de inyección de fallos puntuales cubren el riesgo real con fracción del costo. Doc: `docs/dev/research/TSYS-06-chaos-runner.md`. Resuelve también TIR-07.
- **Ids:** `TSYS-06`

### FND-24: JTBD/ICP — hipótesis + plan de validación (2026-08-16)
- **Fuente:** Backlog P20d `FND-24`
- **Resultado:** **0 evidencia de usuarios reales — todo hipótesis** (4 perfiles ICP, 10 JTBD) + plan de validación accionable post-Show HN. Regla de la tarea: no inventar evidencia. Doc: `docs/dev/research/FND-24-icp-jtbd.md`.
- **Ids:** `FND-24`### INV-vantadb-server-01: Investigación profunda `vantadb-server` vs estado del arte (2026-08-25)
- **Fuente:** `/research vantadb-server` (registro fila 18)
- **Resultado:** Score **8.0/10** (previo review 2026-08-23: 7.5; MOD-12/13/14 cerradas desde entonces). Matriz competidores (qdrant · weaviate · milvus lite/standalone · marqo) verificada contra docs oficiales: somos **únicos con rate-limit nativo fail-closed + refuse-to-start guard**; brechas: multi-key, RBAC scoping por namespace, OIDC/JWT, Docker. 14 hallazgos H-01..H-14 → P40 (`SRV-01..08`) + wontfix ×2 + referencias AUD-043/MOD-15/REVIEW-10/FIND-24. Doc: `Notion/Reviews 2026/research-vantadb-server-20260825.md`
- **Ids:** `INV-vantadb-server-01`

### INV-vantadb-wasm-01: Investigación profunda `vantadb-wasm` vs estado del arte browser (2026-08-25)
- **Fuente:** `/research vantadb-wasm` (registro fila 20)
- **Resultado:** Score **6.8/10** (previo review 2026-08-22: 7.0; competencia maduró — DuckDB-WASM validó OPFS-auto-persist como UX esperada). Persistencia de grafo RESUELTA desde el review previo (graph_state.json, CORE-02 cross-session) y wasm-pack test ya corre en CI. Matriz competidores (Orama 5.44M desc/mes · DuckDB-WASM · sql.js-httpvfs · vectra) verificada contra fuentes oficiales: únicos con persistencia real + vector+BM25+grafo en browser; brechas: robustez persistencia (fallback silencioso, cuotas), DX (d.ts any, errores string), paridad API. 23 hallazgos H-01..H-23 → P42 (`WSM-01..14`) + plan quick wins + wontfix x1 (H-23) + estrategias H-21/H-22 aprobadas.
- **Ids:** `INV-vantadb-wasm-01`

### INV-vantadb-ts-01 — Investigación profunda SDK TypeScript/WASM (2026-08-25)
- **Origen:** `/research vantadb-ts`
- **Informe:** `Notion/Reviews 2026/research-vantadb-ts-20260825.md` (score global 7.2/10)
- **Resultado:** 14 hallazgos (H-01..H-14) · decisiones HITL: 4 APLICAR · 4 MEJORAR · 2 AGREGAR+1 AGREGAR-estrategia · 1 OPTIMIZAR · 2 ESTRATEGIA · 0 DESCARTAR
- **Materialización:** filas `TS-01..TS-13` en Backlog P41 + MOD-22/23/24 restauradas en P32 + plan quick wins `2026-08-25-research-vantadb-ts-quickwins` (TS-02/05/06/07/08)

### INV-web-01 — Investigación profunda producto web (2026-08-25)
- **Origen:** `/research web` (registro fila 23, plantilla producto)
- **Informe:** `docs/dev/reviews/research-web-prod-20260825.md` (score global 7.2/10)
- **Resultado:** 11 hallazgos (H-01..H-11) → decisiones HITL: 7 APLICAR (plan quick wins) · 2 Backlog (WEB-01/02) · 1 registro corregido (H-01 dashboard embebido no vive en web) · 1 diferido (H-09 dominio). Matriz 5 competidores extraídos en vivo (qdrant/weaviate/lancedb/chroma/milvus).
- **Ids:** `INV-web-01`, filas `WEB-01..09` (Backlog P43)

### INV-integrations-01 — Investigación profunda adapters de frameworks (2026-08-25)
- **Origen:** `/research integrations` (registro fila 22)
- **Informe:** `Notion/Reviews 2026/research-integrations-20260825.md` (score global 6.3/10; review previo módulos 6.5)
- **Resultado:** 11 hallazgos (H-01..H-11) → decisiones HITL: 9 APLICAR → plan quick wins + 2 ESTRATEGIA Backlog P44 + 0 DESCARTAR. Hallazgo de proceso: MOD-46..50 huérfanas (removidas del Backlog sin completar ni archivar) — absorbidas por el plan. Convención ecosistema verificada: paquete PyPI separado por framework (dominante); MKT-20 (ex MKT-18f) ampliada 5→9 paquetes.
- **Materialización:** plan `docs/dev/plans/2026-08-25-integrations-research-wins.md` (QW-1..9) + filas `INTG-01/02` en Backlog P44
- **Ids:** `INV-integrations-01`, `INTG-01/02`, QW-1..9

### INV-providers-01 - Investigacion profunda adapters inference (2026-08-25)
- **Origen:** `/research providers` (registro fila 21)
- **Informe:** `Notion/Reviews 2026/research-providers-20260825.md` (score global 4.0/10 - regresion vs review 2026-08-23: openai ya no compila contra core actual, E0063 exclude_superseded)
- **Resultado:** 14 hallazgos (H-01..H-14) -> decisiones HITL: 4 APLICAR - 6 MEJORAR - 1 AGREGAR - 1 OPTIMIZAR - 2 ESTRATEGIA - 0 DESCARTAR
- **Materializacion:** filas `PROV-01..PROV-12` en Backlog P45 + MOD-41..45 archivadas como superadas en historial + plan quick wins `docs/dev/plans/2026-08-25-research-providers-quickwins.md` (wave1: PROV-01/06/03/07/08; wave2: PROV-02/09). Estrategia H-04 = publicar wheels PyPI (PROV-12); H-14 = ADR pendiente (superficies Rust vs Python providers).
- **Ids:** `INV-providers-01`, filas `PROV-01..12`

### INV-DECIDE — Sala de decisión global síntesis INV-* (2026-08-26)
- **Fuente:** `/research synthesis` · 9 reportes `research-*-20260825.md` (121 hallazgos, todos materializados previamente por módulo en P40-P46/wontfix/plans)
- **Resultado:** Veredicto global 6.6/10 promedio: capacidad ≥7.0 en 5/9 superficies; brecha #1 transversal = distribución (node 404 npm, ts 12 dl/sem, wasm 187/mes); patrón sistémico pérdida de trazabilidad ×4 → regla derivación atómica (meta.md). Decisiones HITL Q1-Q9: apuesta = **paridad de bindings c/excepciones documentadas** (BINDINGS_NAMESPACES.md matriz canónica); inaceptables = providers roto + npm node 404 + trazabilidad + CSP desktop; roadmap sin contradicción; ejecución aprobada de los 7 planes quickwins (waves por directorios disjuntos, tests pesados serializados); PY H-09 → consolidar import en `vantadb` (fila PY-03); síntesis formal generada.
- **Materialización:** `Notion/Reviews 2026/research-bindings-synthesis-20260825.md` + INDEX + PY-03 (Backlog) + regla meta.md + memory decisions ×4
- **Ids:** `INV-DECIDE`

### RES-02: sync 2026-09-01 (drift backlog)
- **Fecha:** 2026-09-01
- **Objetivo:** RES-02 completada previamente, removida del Backlog por drift (task file COMPLETED)
- **Resultado:** OK
- **Commit:** b85b52b3
- **Dominio:** investigaciones

### RES-03: sync 2026-09-01 (drift backlog)
- **Fecha:** 2026-09-01
- **Objetivo:** RES-03 completada previamente, removida del Backlog por drift (task file COMPLETED)
- **Resultado:** OK
- **Commit:** b85b52b3
- **Dominio:** investigaciones

### RES-05: sync 2026-09-01 (drift backlog)
- **Fecha:** 2026-09-01
- **Objetivo:** RES-05 completada previamente, removida del Backlog por drift (task file COMPLETED)
- **Resultado:** OK
- **Commit:** a7e539a9
- **Dominio:** investigaciones

### RES-09: trackeado → FUT-12/13/14 en P24 (2026-09-03)
- **Fecha:** 2026-09-03
- **Objetivo:** roadmap huérfano de `docs/dev/research/archive/investigacion-equipo-2026-08-09.md` §roadmap convertido en filas P24: FUT-12 WAL fsync-batching/flush asíncrono (`wal.rs:372` threshold default 1), FUT-13 query planner con optimizaciones reales (hoy router+heurística), FUT-14 DiskANN disk-I/O real (`diskann.rs:7` in-memory). Fila RES-09 eliminada de P38 con trazabilidad en las filas nuevas.
- **Resultado:** OK (docs-only, wave quality-gtm Task 9, ruta vanta-docs)
- **Commit:** este mismo commit — `docs(backlog): FUT-12/13/14 roadmap huérfano (RES-09)` (el hash exacto no se auto-referencia: `git log --oneline -1 docs/dev/Backlog.md`)
- **Dominio:** investigaciones

### C2D0: decision Config monolitico research + ADR-datos (Fase 2 Wave 0)
- **Fecha:** 2026-09-13
- **Objetivo:** evidencia git-log-por-seccion (14 commits intra-seccion) + constraints hot-reload/102 sitios/42 env + digest figment/config-rs + ADR-datos; decision humana B+B (split anidado + VANTADB_* mismo cambio; S-split-config futuro).
- **Resultado:** research cero codigo.
- **Commit:** 1ca58fa8
- **Dominio:** investigaciones

### MGR-19: Benchmarks propios y externos (Track G, Cierre MGR)
- **Fecha:** 2026-09-25
- **Objetivo:** baseline canónico + reconciliar README↔§2 + definir suites LoCoMo/LongMemEval-S/BEAM-subset
- **Resultado:** ✅ timed `canonical_p99` (search p50=2.2388ms/p95=4.248ms/p99=4.9987ms); triple divergencia documentada; §2 FROZEN pre-SIMD; protocolo + deferral dataset a VER-08; P2-01 approve; lead verify baseline transcripto
- **Commit:** 033f0cb0
- **Dominio:** investigaciones

### RES-17: Instalador interactivo y personalizado (ex INV-installer-01)
- **Fecha:** 2026-10-01
- **Objetivo:** benchmark multi-fuente (rustup/ollama/Docker/VS Code/uv/cargo-dist/brew/winget…) + recomendación de arquitectura para la instalación interactiva (selector de módulos) — alimenta DX-12.
- **Resultado:** ✅ `docs/dev/research/installer-personalizado/RESEARCH.md` (194 líneas; 31 URLs verificadas por fetch; recomendación: wizard nativo `vanta-cli setup` + `installer/modules.toml` + perfiles minimal/default/full/custom + sha256 obligatorio; roadmap F1-F4).
- **Commit:** 974be898
- **Dominio:** investigaciones

### agent-memory-2026-11-07: Evaluación comparativa de memoria/contexto para agentes
- **Fecha:** 2026-11-07
- **Objetivo:** evaluación estática de memoria/contexto/almacenamiento para agentes: 37 repositorios originales por umbral de estrellas (`>=30000`) + 5 excepciones expresas del propietario (Weaviate, pgvector, Letta, LanceDB, Chroma) → 42 informes ampliados. [OpenViking](../extraccion/OpenViking/OPENVIKING.md) sigue siendo la referencia central separada, no un informe adicional de los 42.
- **Resultado histórico (entrega inicial):** se registraron como completadas 37 fichas, `CONSOLIDATED.md`, `README.md`, `METHOD.md`, `BENCHMARK-NOTES.md` y los JSONs de inventario congelado, además del informe central OpenViking (F1–F10). Ese cierre inicial quedó **superado por la ampliación**: el propietario rechazó su profundidad; no se presenta como aceptación de los informes ampliados.
- **Nota histórica de incorporación:** la entrada previa registró 43 archivos incorporados selectivamente con force-add y `.gitignore` preservado. No acredita el versionado de todos los entregables actuales ni un worktree limpio.
- **Cierre documental de la ampliación (autoridad fija del lead):** **42 informes con autoría y revisión independiente**; **41 aceptados con límites** + **Meilisearch entregado con restricción expresa**. En Meilisearch, **E3 incidencias NO acreditado por prohibición de forge del usuario**: sin lectura de cuerpos ni fallbacks. No equivale a cumplimiento universal de las diez partes/ejes ni elimina las limitaciones de los otros informes.
- **Síntesis:** [CONSOLIDATED](../extraccion/transversal/CONSOLIDATED.md) conserva **16 candidatos C1–C16 propuestos**; no son features implementadas, specs listas ni tareas aprobadas automáticamente en Backlog. Este registro no autoriza implementar ni afirma bugs de VantaDB corregidos.
- **Índice y cobertura por proyecto:** [README](../extraccion/agent-memory-2026-11-07/README.md) y [REVIEW-COVERAGE](../extraccion/agent-memory-2026-11-07/REVIEW-COVERAGE.md) enlazan los informes, autorías, revisiones y dictámenes, sin duplicar aquí 42 filas.
- **Closures documentales T7:** [memoria y código](../extraccion/agent-memory-2026-11-07/reviews/corrections-memory-closure.md), [motores y RAG](../extraccion/agent-memory-2026-11-07/reviews/corrections-engines-closure.md), [plataformas y frameworks](../extraccion/agent-memory-2026-11-07/reviews/corrections-platforms-closure.md). Son reconfirmaciones documentales independientes, no certificaciones de runtime; la aceptación corresponde al lead.
- **Referencia VantaDB:** [VANTA-REFERENCE](../extraccion/agent-memory-2026-11-07/VANTA-REFERENCE.md), motor `97c9623c8ef5a70fdb51aff215bfbb3b05b15612`; Studio `0ad38c542b39a589035b0e17fdedb4c09dca24b9`, rutas `feature-freez/desktop/...`. La lectura del worktree separado `develop-desktop` con estados `AM`/`??` no se atribuye a esos bytes/rangos del commit; no se declara `clean`.
- **Límites:** integración E de codebase-memory-mcp (caller code-index/ACK/recovery) y hydrate principal→policy→resolver de Quivr siguen no acreditados; los jobs de Studio no comparten el pin citado. Sin ejecución de aplicaciones, tests, builds, benchmarks, instalaciones ni servicios; sin certificación de seguridad, crash, rendimiento o comportamiento visual. Las restricciones de licencia requieren revisión propia; reimplementar no concede una exención legal.
- **Validación documental:** auditorías acotadas sin hallazgos y checks documentales conformes; resultados y límites en [README](../extraccion/agent-memory-2026-11-07/README.md#notas-de-integridad). Entrega incorporada mediante commits locales selectivos en `develop`, sin push; sin tests, apps, builds ni benchmarks.
- **Dominio:** investigaciones

### FIND-690: Auditoría W1–W5 del corpus `docs/dev/extraccion/` (`LICENSES.md`, `AUDIT-REPO.md`, trazabilidad 43 backlogs y `AUDIT-REPORT.md`)
- **Fecha:** 2026-11-23
- **Objetivo:** Dotar a los 43 backlogs (`265` filas `X-*`) de `docs/dev/extraccion/` de (1) matriz legal consolidada `backlogs/LICENSES.md` que aísle las fuentes copyleft/source-available confirmadas en disco (`OpenViking` AGPL-3.0, `Khoj` AGPL-3.0, `SurrealDB` BSL-1.1, `Redis` RSALv2/SSPL/AGPLv3 y `NOASSERTION` en Dify/Flowise/Weaviate/TencentDB), (2) `AUDIT-REPO.md`, (3) verificación de citas `archivo:línea` contra clones y (4) `AUDIT-REPORT.md` + sincronización `42/42` en `README.md`/`EXPANSION-STATUS.md`.
- **Resultado:** ✅ — `LICENSES.md`, `AUDIT-REPO.md` y `AUDIT-REPORT.md` generados; 0 links rotos; índices regenerados. La matriz legal es el gate previo declarado para las épicas diferidas `FIND-691` (`v0.11.0+`).
- **Commit:** `600650381`
- **Dominio:** investigaciones

### MGR-01: Placement de la gobernanza (dónde vive cada dimensión D1-D8)

- **Fecha:** 2026-12-21
- **Objetivo:** decidir qué vive en core (`vantadb`), qué en `vanta-memory` y qué en server/MCP (la «regla core/server»): medir la duplicación por dimensión D1-D8 y dejar la decisión escrita como ADR.
- **Resultado:** ✅ `docs/dev/research/mgr-01-governance-placement.md` (evidencia medida: el core no tiene arista a `vanta-memory`; D1-D6 con lógica en tres crates; D4 = tres implementaciones de skills, ~3.700 L; `MemoryRecord` definido dos veces, 23 vs 20 campos) + `docs/dev/architecture/adr/ADR-0070-governance-placement.md` con **`status: proposed`** — la decisión de placement la articula el owner (6 preguntas en §7 del research). La «regla core/server» heredada de INV-011 no existe como norma vigente (0 hits en `.opencode/rules/`) y su research citado (`docs/dev/research/INV-011-core-server-separation.md`) no está en el árbol aunque `investigaciones.md:54` lo enlace.
- **Commit:** `docs: MGR-01` (local, sin push)
- **Dominio:** investigaciones

### MGR-03: Interacción de las 8 dimensiones en una operación (precedencia + fallo parcial)

- **Fecha:** 2026-12-22
- **Objetivo:** definir orden, precedencia y fallo parcial cuando D1-D8 intervienen en una misma operación (put/search): tabla de precedencia y modos degradados, con evidencia de código por dimensión.
- **Resultado:** ✅ `docs/dev/research/mgr-03-governance-dimensions.md` (306 L): las 8 dimensiones medidas en las tres casas (implementa hoy por archivo:línea, qué falta, dueño, solapes MGR, preguntas); precedencia transcrita del código (`src/sdk/search/page.rs:443-495` lectura, `src/sdk/api/memory.rs:1514-1927` escritura, `vanta-memory/src/context_engine/engine.rs:285-357` ensamblado, `src/sdk/search/multi.rs:60-132` multi-namespace); fallo parcial: pre-commit todo-o-nada y post-commit con 4 clases (Err propagado, `let _`, contador, audit) incluyendo `:1914` (Err con el record ya durable). Cierre MGR: 7 preguntas al owner (§6) y plan de 8 tareas (§7). Review P2-01: ronda 1 cambios requeridos → ronda 2 APPROVE (vanta-review, contexto fresco; modelo igual al autor por fallback declarado).
- **Commit:** `docs(MGR-03)` (local, sin push)
- **Dominio:** investigaciones

### MGR-06: Resolución de conflictos entre axiomas (AGM/TMS) (spec + slice mínimo)

- **Fecha:** 2026-12-22
- **Objetivo:** decidir el modelo formal de conflicto entre axiomas (AGM/TMS: justificaciones IN/OUT, nogoods, retirada) y entregar el slice mínimo sobre las piezas existentes, sin tocar el wire ni la API pública.
- **Resultado:** ✅ [Spec](../research/mgr-06-conflict-resolution.md): belief base (no belief set: un record es texto+metadata, sin `Cn`), oráculo de inconsistencia en vez de clausura, estado IN/OUT/suspendida, retirada = marcar OUT con justificación (nunca borrar, ADR-0028), revisión no priorizada (el trust gate es el único rechazo), entrenchment total determinista (proveniencia > confianza > aplicabilidad temporal > reloj > tie-break canónico). Clasificación: **severe withdrawal** (el puntero `superseded_by` es único y no se re-escribe → Recovery no puede valer). Nogoods: forma canónica `(namespace, {a,b})` + persistencia propuesta en `_nogoods` (patrón `_axioms`), justificaciones múltiples en el edge set hasta schema v3 (MEMG-25). Huecos medidos: `mark_contradiction` no cierra `invalid_at_ms` (dos definiciones de IN), segunda contradicción descartada, `resolve_axioms` sirve axiomas OUT, `delete_axiom` sin retirada, CARE no aplicado al recall. Slice: `EntrenchmentBasis`/`Entrenchment`/`entrenchment` en `src/sdk/merge.rs` (orden total + basis + `is_conflict`), `resolve_merge` delega y conserva las decisiones byte a byte; `merge_tests.rs` intacto. Verificación: contrato L1 15/15, lib merge 26/26, clippy/fmt 0, docs gates all clear (check-links 0 broken, check-docs 0 gating, cobertura 0 gaps). Review P2-01 3 rondas (8 findings r1, 2 r2 → approve r3); mismo modelo del autor en contexto fresco por indisponibilidad del pin (fallback declarado). Task file: [MGR-06](../tasks/complete/MGR-06.md).
- **Commit:** `docs(MGR-06): spec AGM/TMS de conflictos entre axiomas + entrenchment en merge` (local, sin push)
- **Dominio:** investigaciones

### MGR-05: Entity resolution automática (spec final + slice mínimo)

- **Fecha:** 2026-12-22
- **Objetivo:** cerrar la spec final de entity resolution que WIRE-05 dejó a MGR-05: determinista vs LLM-juez y su placement, blocking, merge policy, replay; y entregar el slice mínimo aditivo sin romper la API pública.
- **Resultado:** ✅ [Spec](../research/mgr-05-entity-resolution.md): cascada de 6 etapas con dueño (señales/blocking/scoring/vista en el core; juicio y apply fuera); juez LLM opcional solo sobre la banda de review y fuera del core por el invariante de ADR-0070 (`cargo tree -p vantadb` sin arista a `vanta-memory`); blocking opt-in especificado sin implementar (Regla 9: sin bench no hay optimización); merge policy recomendada alias/supersede (decisión del owner); replay de veredictos persistido. Slice: `LinkReport::canonical_of` (canonicalización de menciones) + marcador `ponytail:` del O(n²). Verificación: contrato 80/80, clippy/fmt 0, snapshot público PASS con el pin `nightly-2026-10-01`, docs gates all clear. Review P2-01 3 rondas (2 de cambios por evidencia stale → approve); mismo modelo del autor en contexto fresco por indisponibilidad de alternativas (pin inexistente → region → workspace → rate limit), confirmación del owner pendiente. Task file: [MGR-05](../tasks/complete/MGR-05.md).
- **Commit:** `feat(entity): LinkReport::canonical_of + ponytail marker (MGR-05)` + `docs(MGR-05): spec final de entity resolution` (local, sin push)
- **Dominio:** investigaciones

### MGR-09: Auditoría de vigencia + retention policies (AM5)

- **Fecha:** 2026-12-22
- **Objetivo:** cerrar MGR-09: el research de retención ya existía; especificar `audit_vigency` (reporte read-only de vigencias por namespace) y dejar el Cierre MGR (preguntas al owner + plan), sin fijar horizontes de borrado por tipo.
- **Resultado:** ✅ [Spec](../research/MGR-09-retention-policy.md): `audit_vigency` → 0 hits en `src`/`vanta-memory` (medido; `purge_expired` `memory.rs:3941`, `expires_at_ms` `record.rs:473`, `namespace_stats` `namespaces.rs:444`). Contrato propuesto `VigencyAudit`/`VigencyStats` con ejes ortogonales (expiring/expired/superseded/cuarentena/linaje colgado), read-only y sin derivar «vigente» en el core (ADR-0070: política en `vanta-memory`); partición de dueños con MGR-11 (ranking/decay) y MGR-08 (consolidación/reparación); tres predicados de expiración medidos y declarados; §6 8 preguntas al owner con recomendación y §7 plan de 7 tareas. Sin API pública nueva: Gate D pendiente de GO del owner. Review P2-01: ronda 1 cambios requeridos (bookkeeping) → ronda 2 APPROVE (`vanta-review`, contexto fresco). Task file: [MGR-09](../tasks/complete/MGR-09.md).
- **Commit:** `docs(MGR-09)` (local, sin push)
- **Dominio:** investigaciones

### MGR-11: Ranking y decaimiento temporal (AM3/AM5)

- **Fecha:** 2026-12-22
- **Objetivo:** especificar la señal temporal del ranking de búsqueda: hoy el SDK solo filtra por vigencia (`as_of_ms`/`valid_window`/`exclude_superseded`) y el decay por tipo vive opt-in en `vanta-memory` (MEMG-07/21).
- **Resultado:** ✅ [Spec](../research/mgr-11-temporal-ranking.md): ADR-0028 se declara reabierto y NO se cambia (el decay en el core sigue rechazado; ADR-0070 manda la política a `vanta-memory`, donde ya existe), N-09 sigue abierto → se propone la fórmula A `s' = s·(1−w+w·R)` con `R=2^(−age/half_life)` (acotada, local, `w=0` identidad) y el diseño futuro (`TemporalDecayConfig`, punto de inserción, fingerprint, invariantes). Slice implementado sin fórmula: tie-break ordinal `valid_at_ms` desc bajo vista temporal explícita (`sort_hits_temporal` en `fusion.rs`, aplicado en `page.rs:477-484`) + orden total de NaN en `sort_hits`; medido antes/después en tests (`["a","b"]` → `["b","a"]`; NaN primero → último) y bench sin regresión (recall 0.9400, 47/50). Review P2-01: APPROVE (`vanta-review`, contexto fresco). Task file: [MGR-11](../tasks/complete/MGR-11.md).
- **Commit:** `feat(search): MGR-11 señal temporal ordinal en vistas temporales + spec de decay` (local, sin push)
- **Dominio:** investigaciones

### MGR-14: Versionado de resúmenes del context engine (D3)

- **Fecha:** 2026-12-22
- **Objetivo:** versionar los resúmenes de compactación del context engine: qué se versiona, cuándo se promueve y cómo se descarta, con un slice mínimo que use la versión al recomprimir.
- **Resultado:** ✅ [Spec](../research/mgr-14-summary-versioning.md): medido que no existía campo de versión (`rg "summary.*version|version.*summary" vanta-memory/src` → exit 1) y que un resumen se re-resumía (`[compacted 900 chars]` → `[compacted 21 chars]`, doble conteo de pérdida ya reportada al spill). Modelo: la versión vive en el texto del stub (`[compacted vN M chars]`, legacy = v1, único parser `summary_version`), el resumen es terminal en el engine (nunca se re-resume in-place), y la promoción ocurre fuera (dream L1 inmutable + quality gate de supersedes + `MemoryRecord.version` monotónica); el descarte es con el mensaje o por retención del spill. Slice en `engine.rs` con 3 tests RED→GREEN. Review P2-01: APPROVE (`vanta-review`, contexto fresco, 27/27 contrato re-ejecutado). Task file: MGR-14.
- **Commit:** `feat(memory): MGR-14 versionar resúmenes del context engine y hacerlos terminales` (local, sin push)
- **Dominio:** investigaciones

### MGR-08: Consolidación automática y grafo de reemplazo (C4)

- **Fecha:** 2026-12-23
- **Objetivo:** re-definir «consolidación L2→L3» contra lo que el dream hace hoy y especificar el grafo de reemplazo antes de diseñar un `consolidate(ns)` nuevo.
- **Resultado:** ✅ [Spec](../research/mgr-08-consolidation.md): la premisa L2→L3 se refuta contra el código (L2 = escenas `scene/<s>`, L3 = persona `persona/<s>`, stages separados del worker encadenados por enqueue; el dream consolida L1 en `dream/<s>/<run>` sin mutar L1 y la promoción aplica con quality gate). No existe `consolidate(ns)` público (`rg "pub fn consolidate\("` → exit 1): no se construye uno nuevo. El grafo de reemplazo se especifica con dos planos: payload `superseded_by` (canónico) y campo/aristas del nodo (derivado); la promoción del dream escribe solo el payload (`MemoryInput` no lleva supersesión) y cerrar el plano derivado requiere API del core → Gate D al owner (§Cierre MGR: 5 preguntas + plan). Slice: gate TEC-18 renombrado a `mean_priority_score`/`auto_promotion_eligible` (score de prioridad, no confianza) con 3 tests unitarios + 2 pins de integración (payload-vs-grafo, dream-no-escribe-L2/L3). Verificación: dreaming 20/20, dream_tests 12/12, lib 506/506, clippy/fmt 0. Task file: MGR-08.
- **Commit:** `feat(memory): MGR-08 redefinir la consolidacion como L1 y nombrar el gate TEC-18` (local, sin push)
- **Dominio:** investigaciones
