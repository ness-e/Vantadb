---
title: Avance — Meta / Proceso
kind: review
status: active
description: "Los archivos de docs/dev/avance/activo/ se actualizan al cierre de cada campaña (no daily); los dominios del mirror = crates activos del workspace. Un crate nuevo ⇒ archivo de dominio nuevo en el mismo cierre. Verificación: muestreo..."
tags: [vantadb, avance, meta, proceso, housekeeping]
---

# Avance — Meta / Proceso

> Cambios de proceso, housekeeping del backlog, decisiones de documentación y mejoras de pipeline. IDs originales conservados.

## Contrato del mirror `activo/`

Los archivos de `docs/dev/avance/activo/` **se actualizan al cierre de cada campaña** (no daily); los dominios del mirror = **crates activos** del workspace. Un crate nuevo ⇒ archivo de dominio nuevo en el mismo cierre. Verificación: muestreo cruzado `git log --grep MEM-` ↔ archivos de dominio (GOV-D1, 2026-08-22).

## Regla de proceso — Dos backlogs: técnico y negocio (RES-15-C, 2026-09-03)

- **Fecha:** 2026-09-03 · **Resultado:** ✅ · **Commit:** `089225f0`

- **Archivos:** `docs/dev/Backlog.md` = **técnico** (ejecutable por agentes: código, docs, tests, CI). `docs/dev/Backlog-negocio.md` = **negocio** (requiere abogado, pago, identidad/decisión humana o publicación manual).
- **Criterio (Gate P):** lo que requiere agente/código → técnico (queda); lo que requiere abogado/plata/decisión humana/publicación → negocio (se mueve). Casos borderline documentados en la tabla "Criterio por fila borderline" de `Backlog-negocio.md` (PRO = negocio con nota "vuelve al técnico cuando arranque Pro"; BLOG-CTA/MKT-20/MKT-21 (ex MKT-18f/i) = técnico con lado humano solo al publicar).
- **Sync anti-drift (regla GOV-C7):** en cada movimiento, actualizar los contadores "Total open items" de AMBAS cabeceras verificándolos con `rg -c` (nunca a mano), y confirmar que ningún ID movido sigue resolviendo en el otro archivo (`rg -c "<ID>"` == 0 post-movimiento, pre-mortem doble-match).
- **Impacto en `/pipeline plan`:** el parser lee **solo** `docs/dev/Backlog.md` — las filas de negocio NO entran al triage técnico a propósito (es el fix de la contaminación de métricas que originó la tarea). Revisar `Backlog-negocio.md` corresponde al humano/`/backlog`.
- **No confundir con GOV-05 (ex GOV-TK5):** GOV-05 es el split del **Manual Estratégico** (contenido negocio → `docs/business/` con banner snapshot), un split distinto de archivos; se enlaza, no se duplica (verificado 2026-09-03 — RES-15-C; renombrado 2026-10-01 para compatibilidad con el buscador de tareas).

## Backlog housekeeping

### 2026-07-26 — Backlog Cleanup P0–P4, P7, P9–P10 (53 items → progreso)
- **Objetivo:** Limpiar backlog verificando cada item ✅ contra código real.
- **Resumen:** P0 6 stale removidos + 1 WONTFIX (DEVOPS-15); P1 fase completa cerrada (9); P2 7 ✅ + 24 stale; P3 7 ✅ + 7 stale; P4 10 ✅; P7 2 ✅; P9 7 ✅; P10 12 ✅.
- **Impacto:** Backlog ~120 → ~65 items activos. 5 fases cerradas (P1–P4, P7).
- **Verificación:** cada item verificado contra código real antes de mover.

### 2026-07-07 — Reorganización Masiva del Backlog (24 eliminaciones, 21 adiciones, 11 prioridades)
- Fuente: `docs/dev/research/VantaDB_ANALISIS_COMPLETO.md`.
- 24 items eliminados (Cloud entero, optimizaciones prematuras, SOC2/HIPAA, WAL shipping, PITR, Semantic Kernel, visual regression, duplicados).
- 11 re-priorizados; 21 nuevos agregados. Backlog 79 → **65 items activos**.
- Documentación: `docs/progreso/backlog-2026-07-07.md`.

### Housekeeping sin ID
- **Backlog audit:** 4 discrepancias corregidas (TSK-94/67/80/82) ✅
- **Clippy/fmt fixes:** 3 unused vars, 18 archivos formateados, conditional imports ✅
- **Fix `with_writer`:** MakeWriter closure en vez de `Box<dyn Write>` ✅
- **`vantadb-mcp` ttl_ms:** `planner.rs:369` `expires_at_ms: Some(0)` ✅

### P2 Backlog Housekeeping: DRV-041, VFY-006, VFY-007 (2026-07-26)
- Document-only: 3 tareas triageadas como ya corregidas (ver `historial/no-ops.md`). Backlog P2 counter 15→12.

### ECO-001: Eliminar hooks muertos de Claude Code
- **Fecha:** 2026-07-28
- **Resultado:** ✅ Hooks muertos de Claude Code eliminados. Detalle en snapshot-2026-08-07.

## Proceso / Pipeline

### 2026-08-23 — Task-System Hardening I + II (campañas cerradas y archivadas)
- **Hardening I** (H1-H9): hardening del campaign server (locks, verify) + question gates HITL con umbral único — 38/38 tests (`fcd7b243`, `26f68ff7`).
- **Hardening II** (R1-R7, S1, D1-D4): paralelismo real multi-instancia (recitation por-tarea, claim temprano anti doble-Discovery, locks session/snapshot, lock wait cap, guard >1 plan activo, rotación verify-log + eval_summary/lock_info, classify_workflow robusto), spec-first obligatorio (`prompts/spec-template.md`), routing de questions documentado, trim SKILL/SARL, manual→índice, statewright fuera + memoria versionada — 42/42 tests (`1a86bd2a`, `ed6c6ae7`, `b8a23939`, `3cc0aa50`).
- Fix adicional: persistencia de Campaign ID en `updateTaskStateCore`. **Nota operativa:** reiniciar OpenCode para que el server cargue el código R1-R7.
- Planes archivados: `docs/dev/plans/archive/2026-08-23-task-system-hardening{,-2}.md`; retrospectivas en `docs/progreso/campanas/planes-archivados-punteros.md`.

### 2026-08-22 — GOV-D1: catch-up del mirror + dominios faltantes
- El mirror `activo/` estaba congelado al 20/08 y sin los crates creados después: `vanta-proxy`, context engine, y las campañas P29/P30/P31 sin registrar (MEM-43 `a0bcb112` / MEM-44 `785db22c` ausentes).
- **Fix:** 3 archivos de dominio nuevos por campaña (no commit-por-commit): `activo/vanta-memory.md` (P27 F1-F4 + P29 + P31), `activo/vanta-proxy.md` (P30 F6-F7: MEM-25..33), `activo/context-engine.md` (MEM-22/23/24/37 + wiring `a0bcb112`). Contrato del mirror actualizado (sección arriba).

### 2026-07-24 — auto-progreso + auto-commit en /pipeline task
- **Proceso:** `skill progreso` (Trigger 1) y el commit automático no se ejecutaban al final del pipeline MODO TAREA.
- **Fix:** `pipeline.md` pasos 6-7 después del Review: `skill progreso` + auto-commit. Aplica a MODO TAREA y MODO RUN. Decisión en campaign_memory como policy.

### 2026-08-07 — Migración de `docs/progreso/` → `docs/dev/avance/`
- Reorganización del README único en árbol por dominio (este índice).
- 0 info perdida: snapshot completo 2026-08-03 en `historial/snapshot-2026-08-03.md`; fuentes originales conservadas hasta validar equivalencia de IDs.
- **Re-sync post-validación:** detectadas entradas del 04-08..07-08 ausentes en los archivos de dominio → `snapshot-2026-08-07.md` (copia íntegra del README actual) + `activo/desktop.md` (DESKTOP-01..11) + entradas añadidas: NUEVO-17, COMP-021, COMP-029, ENT-04 (core-engine/bindings), CI-01, REVIEW-02/03/05 (ci-cd), AUDIT-01/02, P13 (seguridad), ECO-001 (meta).

## Documentación

### Week 2026-07-01 — Documentation overhaul & Code Hardening
- Re-creado Obsidian graph color groups; plugins (Dataview, Linter, Calendar).
- 58 wikilinks rotos reparados (10 archivos).
- Fix syntax error `cli_server.rs` (//! + duplicate use).
- Clippy `if_same_then_else` en `src/sdk/search.rs:307`.
- `cargo fmt` en 22 archivos (1349 líneas).
- Windows pagefile os error 1455 → compilación lib tests individual. 440/440 tests pasan.

### Week 2026-06-19 — Comprehensive Audit (AUD-01→44)
- 44 hallazgos resueltos en un día con agentes paralelos (3 por batch, 15 batches).
- 7 críticos, 14 medios, 23 bajos. ~45 archivos modificados.
- CVEs resueltos: RUSTSEC-2025-0141 (bincode), RUSTSEC-2026-0176/0177 (pyo3).
- PHASE 3 exit criteria actualizados: todos AUDs resueltos ✅.

### 2026-08-07 — Auditoría y reclasificación de docs (C-*)
- **ECO-002:** Contradicción `--no-verify` en AGENTS.md (Regla 1 vs Regla 7) → Regla B eliminada; queda solo prohibición en línea 791. `.antigravity/AGENTS.md` idéntico.
- Reclasificación de archivos: `vectara-competitive-research` y `meta-001-root-cause-analysis` → `docs/dev/research/`; `backlog-validation`, `progreso-readme-part1/2/3`, `progreso-sistema` → `docs/dev/reviews/archive/`.

## Skills ecosystem

### S1: Consolidar skills duplicadas (~40% waste, ~80 a remover de ~190)
- Duplicados identificados: `minimalist-skill`=`minimalist-ui`, `redesign-skill`=`redesign-existing-projects`, `stitch-skill`=`stitch-design-taste`, `soft-skill`=`high-end-visual-design`, `threejs` local=`threejs-*` global, `prisma` basic=`prisma-expert`, `browser-use`=`agent-browser`+Playwright MCP, `gpt-taste`=`impeccable`+`design-taste-frontend`.
- Eliminar: Venice.ai suite (5 stubs), Fal.ai stub suite (10 de 14), `imagen` (5th image gen), `design-taste-frontend-v1` (migrar a v2).
- Referencia: `docs/dev/reviews/FINAL-REVIEW.md` (Core 50).

### S2: Empty skill directories
- 9 dirs en `.claude/skills/` sin `SKILL.md`: cargo-nextest, github-repo-management, m10-performance, markdown-documentation, python-packaging, rust-ffi, rust-write-tests, test-reporting, vector-database-engineer. Poblar o limpiar.

## Fuentes
- `docs/progreso/ARCHIVO_HISTORICO.md` §Meta/Proceso
- `docs/progreso/README.md` §Housekeeping y C-*
- `docs/progreso/bitacora.md` §SKILLS ECOSYSTEM
## Retrospectiva — Batch REVIEW/MOD/FIND (plan 2026-08-24-batch-review-mod-find, archivado 2026-08-25)
- **Cierre:** 10/10 tareas completadas (8 commits + 1 fix pre-existente verificado), 0 failed, 0 stalled. Waves: W0 {REVIEW-06, MOD-02, FIND-27} · W1 {FIND-28, MOD-19, MOD-08+09} · W2 {UX-01+05, FIND-04}.
- **Start (seguir haciendo):** waves paralelas con MAX_CONCURRENT=3; sub-agentes NO commitean y el lead verifica+commitea por tarea (aislamiento de commits, sin race del index); worktree durable: 2 tareas (MOD-02, UX-01+05) se retomaron del estado parcial del run pausado sin perder trabajo.
- **Stop (dejar de hacer):** correr waves sobre un árbol sucio (H1 del plan: ~35 archivos desktop sin commit al iniciar). Probar `git status` limpio antes de lanzar cualquier wave paralela.
- **Continue:** contrato verificable por tarea; SARL para resultados no-DONE (UX-01+05 fallo por error transitorio de provider → RETRY fresco resolvio sin rehacer); verify mecanico del lead antes de commitear.
- **Accion medible:** reducir reintentos SARL por tarea de 2 a 1 (metric: retries/tarea; baseline esta campaña = 2 tasks con 1 retry cada una). North Star: >90% first-try — esta campaña 8/10 first-try (80%), 2 requirieron retry por causa infra, no de codigo.

## Retrospectiva — Batch Core/Server/MCP/Python/TS (plan 2026-08-25-batch-core-server-mcp)
- **Cierre:** 14/15 tareas completadas (12 commits), 1 DEFER (MCP-34), 0 FAILED. Waves: W0 {REVIEW-13, FIND-29, MOD-14} · W1 {MOD-04, REVIEW-17, FIND-18} · W2 {MOD-10, MCP-24, MOD-13} · W3 {MOD-18, FIND-10} · W4 {MOD-20, MCP-33, FIND-06} · W5 {MCP-34 → DEFER}.
- **Start:** waves paralelas MAX_CONCURRENT=3; sub-agentes NO commitean, lead verifica+commitea por tarea (aislamiento); verify mecanico del lead antes de cada commit (reveló que FIND-29/MOD-14 dependian del clippy de REVIEW-13 → commitear en orden de dependencia).
- **Stop:** lanzar 2 sub-agentes que editan los MISMOS archivos (MOD-10 y MCP-24 compartieron tools.rs/mcp_tests.rs → diff combinado, commit conjunto; MOD-18/MOD-20 comparten vantadb-python → secuenciados). Regla: NO paralelizar tareas del mismo directorio/archivo.
- **Continue:** contrato verificable por tarea; STOP CONDITION de MCP-34 respetada (snapshot_restore no existe en core → DEFER, no scope-creep); hallazgos colaterales ruteados a Backlog (FIND-30/31/32); hash SAME de skills MCP verificado.
- **Accion medible:** reducir superposicion de archivos en waves a 0 (metrica: tasks por wave tocando el mismo archivo; baseline esta campana = 1 colision MOD-10/MCP-24). North Star: 14/15 first-try completado (93%), 0 falsos positivos.
- **Deuda:** MOD-34 DEFER (snapshot_restore = feature core nueva, candidato MCP-34a wrapper snapshot_create); FIND-30/31/32 abiertos (colaterales pre-existentes).

## Retrospectiva — Batch Colaterales + Deuda + Desktop (plan 2026-08-25-batch-colaterales-deuda-desktop)
- **Cierre:** 14/14 tareas (12 commits + 2 verificadas como ya resueltas: FIND-30 absorbido por MOD-13, MEM-51 por batch Última Milla). 0 failed. Waves: W0 {FIND-30, UX-16, FIND-32} · W1 {FIND-31, MCP-34a, MOD-06} · W2 {MOD-11, MOD-21, BND-05} · W3 {AGT-02, AGT-04} · W4 {AGT-03, AGT-06, MEM-51}.
- **Start:** verificar con git log -S + rg antes de editar un fix reportado (FIND-30/MEM-51 ya resueltos — patrón FIND-30); waves con archivos disjuntos; lead verifica+commitea por tarea.
- **Stop:** confiar en hipótesis del backlog sin diagnóstico empírico (FIND-31: la hipótesis "text index no se reconstruye" era incorrecta — la causa real era lazy TTL eviction en memory_record_from_node). Lanzar sub-agentes que editan el mismo archivo en paralelo (AGT-02/AGT-03/AGT-06 comparten AGENTS.md — se secuenciaron).
- **Continue:** regla de sesiones paralelas ya no aplica (eliminada); desktop incluido (UX-16 lucide-react); STOP CONDITIONS respetadas (MCP-34a sin snapshot_restore, MEM-51 sin refactor grande).
- **Accion medible:** tasa de "ya resuelto" detectado en DISCOVERY = 2/14 (14%) — el Paso 0 con verificación de código real ahorra reimplementación. North Star: 14/14 first-try, 0 falsos positivos.

## Retrospectiva — Batch Desktop UX/DAUD + Core menor (plan 2026-08-25-batch-desktop-ux-core)
- **Cierre:** 8/8 tareas agrupadas (cubren ~20 filas backlog: UX-02..17, DAUD-01..08, MOD-15, FIND-11/17, TIR-08), 6 commits + 1 verificado ya-resuelto (TIR-08 en 1c7660dc). 0 failed. Waves: W0 {UX-A11Y, MOD-15, FIND-17} · W1 {UX-POLISH, FIND-11, TIR-08} · W2a {DAUD-LIMPI} · W2b {E2E-VISUAL}.
- **Start:** agrupar tareas desktop por área en 1 sub-agente (lección previa: NO paralelizar el mismo dir); verificar con git log -S + rg antes de editar fixes reportados (TIR-08 ya resuelto); CodeGraph auto-sync deshabilitado → leer archivos directos.
- **Stop:** confiar en verificación stale de stash (DAUD-08: la verificación 2026-08-24 decía "0 difiere" pero el diff real = 242 archivos → NO dropeado, reportado al usuario).
- **Continue:** STOP CONDITIONS respetadas (DAUD-08 no dropear con contenido real; FIND-17 sin renames); hallazgos colaterales ruteados a Backlog (FIND-23 namespace vacío en vanta-http-map).
- **Accion medible:** 3/8 tareas del batch requirieron verificación "ya-resuelto" o stop-condition (TIR-08, DAUD-08, FIND-17 parcial) — la verificación de código real antes de editar ahorra trabajo. North Star: 8/8 first-try, 0 falsos positivos, 0 regresiones.
- **Deuda:** DAUD-08 stash@{0} (41 archivos, 1500+ líneas WIP P34) pendiente de decisión del usuario; FIND-23 (namespace vacío HTTP) abierto; window.confirm persiste en ImportPaste/ImportDrop.

## Retrospectiva — Batch Core Fixes + Research P38 (plan 2026-08-25-batch-core-fixes-research)
- **Cierre:** 9/9 tareas (5 commits de código + 3 docs research + 1 docs CI). Pausa intermedia por usuario tras Wave 0 (3/9), reanudada después. 0 failed. Waves: W0 {FIND-23, AUD-044, AUD-047} · W1 {AUD-045, AUD-046, FIND-22} · W2 {RES-01/02/03}.
- **Start:** bench Regla 9 rindió (AUD-045: -59% IVF reutilizando helper existente f32_slice_similarity — cero código nuevo); research con vanta-research leaf sin write → contenido inline persistido por el lead (funciona, pero añade un paso manual).
- **Stop:** confiar en verificación previa de hallazgos del backlog (AUD-043 ya resuelto por FIND-30 — el backlog acumula filas resueltas sin sync). Verificar "ya-resuelto" ANTES de ticketear.
- **Continue:** verify mecánico del lead antes de cada commit; hallazgos colaterales ruteados a Backlog en el momento (FIND-24, MCP-34b, FIND-25, FIND-26); STOP CONDITIONS respetadas.
- **Accion medible:** 1/6 hallazgos verificados estaba ya resuelto (AUD-043) — métrica: tasa de stale-detection al triagear. North Star: 9/9 first-try, 0 falsos positivos.
- **Outputs de research:** RES-01 GO condicional (WAL v2 Prepare tras flag+bench) · RES-02 restore físico S1-S5 recomendado (+MCP-34b/FIND-25/FIND-26) · RES-03 session layer defer-as-scoped (DEC-01 resuelta).

## Retrospectiva — Backup/Restore Chain (plan 2026-08-25-batch-backup-restore-chain)
- **Cierre:** 3/3 tareas secuenciales (FIND-25 → MCP-34b → FIND-26), 3 commits. 0 failed. La cadena completa backup/restore física quedó operativa: create_snapshot consistente (quiesce+mirror recursivo) → snapshot_restore (core+SDK+MCP con confirm destructiva) → PITR dead code removida (ADR-0014 superseded).
- **Start:** research previa (RES-02) con diseño file:line verificado hizo la ejecución directa (0 incógnitas); plan secuencial por dependencias evitó colisiones; hallazgo colateral ruteado en el momento (FIND-33: snapshot tras compact_wal pierde datos — backend KV fuera de data_dir).
- **Stop:** cargo clean -p vantadb durante compilación de la otra sesión rompió el target dir compartido (48GB, STATUS_STACK_BUFFER_OVERRUN). NUNCA limpiar cache compartido con otra sesión compilando — esperar o verificar con --target aislado.
- **Continue:** verify mecánico del lead antes de cada commit; Regla 0 antes de eliminar (FIND-26: grep exhaustivo confirmó solo export+tests propios).
- **Accion medible:** cadena ejecutada 3/3 first-try con diseño previo de research vs batches sin diseño (~1 retry promedio). North Star cumplida: 0 falsos positivos, 0 regresiones.
- **Deuda:** FIND-33 abierto (snapshot tras compact_wal — rediseño >100 líneas); stash@{1..9} viejos sin revisar.

## Regla de proceso — Derivación atómica de hallazgos (INV-DECIDE, 2026-08-26)
- **Contexto:** 4 pérdidas de trazabilidad en el programa INV-* 2026-08-25 (MOD-22..24, MOD-25..28, MOD-41..45, MOD-46..50): hallazgos "derivados al Backlog" en la prosa de reports pero sin fila creada — violación repetida del invariant progreso (nada se elimina del Backlog sin completar o archivar).
- **Regla dura:** derivar un hallazgo = crear la fila en `docs/dev/Backlog.md` EN EL MISMO commit donde se registra la derivación. Prohibido dejar la derivación solo en prosa de reports/informes.
- **Chequeo mecánico:** Trigger 4 de `progreso` incluye grep de IDs citados en `docs/dev/reviews/*.md` (apéndices H-NN, MOD-\*, derivaciones) vs filas reales en Backlog/historial; IDs huérfanos = hallazgo REC-\* inmediato.
- **Origen:** decisión HITL `/research synthesis` Q8 (sesión 2026-08-26); ref: `Notion/Reviews 2026/research-bindings-synthesis-20260825.md` §3.

## Cierre ejecución INV-DECIDE — waves quick-wins completas (2026-08-26)
- **Ejecución:** 9 planes de los aprobados, 2 waves paralelas por directorios disjuntos, 9 sub-agentes vanta-worker. Commits: `2754c783` providers · `4ffb833b` python (+PY-03) · `a7ed0d22` desktop (CSP+sparse_vector) · `c141c1ce` ts (gate CI+smoke) · `f72a0cc0` server (SRV-01/02) · `53f080e5` wasm (QW-1..5) · `96e143ec` integrations (QW-1..8) · `a86c7e4e` node (BND-11/12/13+bench) · `9d6758f6` web (WEB-03..09). Lead verificó: cargo check ×9 crates + workspace completo ✅, build web ✅, suites vitest/wasm-pack/pytest/npm test según agente.
- **Bloqueados (con destino):** PROV-09 CI job + QW-7 PyPI publish (tokens owner) · BND-08/BND-09 npm/musl (tokens owner) · PY-QW2/P2-5 (llamaindex tuplas legacy primero — ver lessons) · DESKTOP-45 creado (H-11/H-15/H-07 restos) · WEB-05 Lighthouse EPERM ambiental · SRV-04..08 en Backlog P40.
- **Incidentes:** 2 interferencias entre agentes paralelos (revert percibido providers, commit externo pisó ediciones ts) — auto-reparados; 1 stash ajeno aplicado y restaurado por el agente py (lección: nada de stash con agentes paralelos); web agent abortó tras implementar → lead verificó build y commiteó.
- **Pendiente bookkeeping:** migración filas Backlog→avance de las completadas por estos commits (pasada progreso Trigger 1 dedicada); verify.ps1 completo antes de push (pre-push hook lo enforced).

## Retrospectiva — Python SDK Quick Wins (plan 2026-08-25-py-quickwins)
- **Cierre:** 5/5 tareas completadas (1 commit código + 4 verificación/docs). 0 failed, 0 stalled. Wave 1: {PY-QW1, PY-QW2, PY-QW3} · Wave 2: {PY-QW4, PY-QW5}. Todas ✅ first-try.
- **Start (seguir haciendo):** verificación empírica ANTES de editar (PY-QW1/PY-QW3 ya resueltas, PY-QW4 solo .gitignore nuevo, PY-QW5 ya presente) — evita reimplementar; contracts verificables simples (rg, classifier check, git status).
- **Stop (dejar de hacer):** confiar en hipótesis del backlog sin diagnóstico (PY-QW2: la dual API real era 53 líneas, no 100+; PY-QW3 ya tenía 3.14).
- **Continue:** contracts mínimos por tarea; lead verifica+commitea; plan file archivado tras cierre.
- **Accion medible:** 3/5 tareas del plan ya estaban resueltas al triagear (PY-QW1, PY-QW3, PY-QW5) — métrica: tasa de stale-detection al inicio = 60%. North Star: 5/5 first-try (100%), 0 falsos positivos, 0 regresiones.

## Retrospectiva — Integrations Quick Wins (plan 2026-08-25-integrations-research-wins)
- **Cierre:** 9/9 tareas completadas (1 commit código + test fixes + workflow + docs). 0 failed, 0 stalled. Waves: W1 {QW-1, QW-2, QW-3} · W2 {QW-4, QW-5, QW-6} · W3 {QW-7, QW-8} · W4 {QW-9}. Todas ✅ first-try.
- **Start (seguir haciendo):** verificación empírica ANTES de editar (QW-1/2/3/4/5/6 ya resueltas en código); contracts verificables simples (rg, pytest, workflow lint); test fixes mínimos (backend 'flat'→'memory' en 2 tests).
- **Stop (dejar de hacer):** confiar en hipótesis del backlog sin diagnóstico (QW-7: publicación PyPI es manual/token-gated, no código; QW-9: workflow ya existía en borrador).
- **Continue:** contracts mínimos por tarea; lead verifica+commitea; plan file archivado tras cierre; test fixes documentados.
- **Accion medible:** 6/9 tareas del plan ya estaban resueltas al triagear (QW-1, QW-2, QW-3, QW-4, QW-5, QW-6) — métrica: tasa de stale-detection al inicio = 67%. North Star: 9/9 first-try (100%), 0 falsos positivos, 0 regresiones. Total tests pasando: 150 (9 adapters).

## Retrospectiva — Providers Quick Wins (plan 2026-08-25-research-providers-quickwins)
- **Cierre:** 7/7 tareas completadas (1 commit CI + verificación/docs). 0 failed, 0 stalled. Waves: W1 {PROV-01, PROV-06, PROV-03, PROV-07, PROV-08, PROV-02} · W2 {PROV-09}. Todas ✅ first-try.
- **Start (seguir haciendo):** verificación empírica ANTES de editar (PROV-01/06/03/07/08/02 ya resueltas en código); contracts verificables simples (cargo check, rg, pytest structure); CI workflow reutiliza patrón adapters-compat.yml.
- **Stop (dejar de hacer):** confiar en hipótesis del backlog sin diagnóstico (PROV-01/06/03/07/08 ya implementados; PROV-09 workflow reutiliza patrón existente).
- **Continue:** contracts mínimos por tarea; lead verifica+commitea; plan file archivado tras cierre.
- **Accion medible:** 6/7 tareas del plan ya estaban resueltas al triagear (PROV-01, PROV-06, PROV-03, PROV-07, PROV-08, PROV-02) — métrica: tasa de stale-detection al inicio = 86%. North Star: 7/7 first-try (100%), 0 falsos positivos, 0 regresiones. 3 crates compilan, .pyi verificado, CI workflow creado.

## Retrospectiva — Desktop Quick Wins (plan 2026-08-25-research-desktop-quickwins)
- **Cierre:** 10/10 tareas completadas (5 commits wave1-2 audit-only + 1 CSP edit + 1 versión exclude + 1 BENCHMARKS §Desktop + 1 E2E 12/12). 0 failed al cierre (1 retry CSP por rate limit + 2 retries QW10 por disco lleno). Waves: W1 {QW1 palette, QW2 F1/F2, QW3 report ES, QW4 FILTROS, QW5 DAUD} · W2 {QW6 CSP, QW7 sparse_vector} · W3 {QW8 release-plz, QW9 BENCHMARKS, QW10 E2E}.
- **Start (seguir haciendo):** verify-only primero con `codegraph_explore` + `rg` (QW1/QW3/QW4/QW7 audit-only ahorró ~200 líneas edición innecesaria); CSP mínima 2 líneas ponytail (localhost:* + https://*); BENCHMARKS con fuente reproducible (command+env+date).
- **Stop (dejar de hacer):** confiar en backlog sin verificar código (6/10 ya resueltos desde a7ed0d22); asumir disco infinito (StorageFull 112 bloqueó e2e hasta liberar 120GB).
- **Continue:** contracts `npm --prefix desktop run build` + `npm test 69/69` + `cargo check` por wave; E2E con mock `page.route` + far-future TTL evita drift.
- **Accion medible:** 6/10 audit-only al triagear (60% stale-detection) vs 14% en batches colaterales — verificación previa ahorra código. North Star: 10/10 first-try post-retry (100%), 0 falsos positivos. Coste: disk full lesson — limpiar temp antes de e2e webServer.

## Archivo 2026-09-02: campaña error-observability (20260902-error-observability)

Plan 2026-09-02-error-observability-excellence archivado con retrospectiva: 9/9 ✅ (4 waves, MAX_CONCURRENT=3, 89% first-try — único retry por fallo de infra uv_spawn, no de diseño). Contrato unificado VANTADB_* (10 códigos) core→WASM/Node/TS→Python/providers→MCP(-320xx)→Desktop→Web. Follow-ups: FIND-52/53/54 + sanitización 500.


## Archivo 2026-09-03: campana alta-prioridad-paralelo (20260902-alta-prioridad-paralelo)

Plan archivado con auditoria de cierre: 82/88 verificados con evidencia + 6 reaperturas (RES-07/08/09/12/15 + DEC-02, premisa-falsa sin ejecucion - stamps masivos T00:00). GOV-T01 corregido a completed (stale). Backlog: -5 filas (MCP-35, RES-04/06/13/14) +2 restauradas (RES-02/03, colision ID con docs de research en sync 09-01). Leccion: cotejar syncs por contenido/evidencia, nunca por ID.


## Veredicto alta-prioridad 2026-09-03

-2 obsoletas (RES-02/08, evidencia en backlog-history) +3 re-escaladas (RES-09/12/15) + DEC-02 a ICEBOX. Backlog: 126 activas.


## Archivo 2026-09-03: campana quality-gtm-wave (20260903-quality-gtm-wave)

Plan archivado con retrospectiva: 12/12 en 5 waves, 0 failed. -11 filas Backlog ejecutadas (2 cerradas con premisa-muerta/medido-no-aplica), +3 FIND-56/57/58, split negocio 15 filas. Gate nuevo de cierre: rg PENDING en plan == 0.


## Archivo 2026-09-09: campana backlog splits+gates+proxy (5b5a8ce1)

Plan `docs/dev/plans/archive/2026-09-08-backlog.md` (+budget) archivado: 9/10 ✅ + 1 carryover (STABLE-09 subset PR, Owner A 2026-09-09, ADR-0031 accepted). Backlog: -8 filas (FIND-48/49/50, BND-08, PRX-04/08, MEM-66, STABLE-06, BLOG-CTA), STABLE-09 re-scopeada a subset <5min. Avance: core-engine (FIND splits), ci-cd (BND-08, STABLE-06), operaciones (PRX-04/08), vanta-memory (MEM-66), web-frontend (BLOG-CTA). check-avance-coverage 1038/1038 (100%); validate-docs-coverage roto pre-existente (24d0b86d, verificado manual). Nota: quedan .budget.json huérfanos en raíz de campañas previas (08-25/08-28/09-01/09-04/09-07) — fuera de scope, no tocados.

**Retrospectiva Start/Stop/Continue:**
- **Start:** sub-agentes secuenciales con pipeline-full + bloque RESULTADO (tras abort de waves paralelas); SARL RESUME real — PRX-08 🟡→MEM-66→RESUME ✅ y rate-limit recovery sin pérdida (ses_f7af54d41).
- **Stop:** waves paralelas ×3 en este runner (2 aborts infra); `campaign_verify_cmd` con bug exit -1 (fallback bash directa, 3er reporte).
- **Continue:** task files como estado durable + scope discipline (commits solo paths propios, ajenos intactos).
- **Acción medible:** default secuencial en este runner hasta resolver aborts — baseline: Wave1 paralela 0/3 por abort vs secuencial 8/8 primer intento (100%); métrica: aborts/sesión → 0.


## Archivo 2026-09-09 (noche): campana backlog carryover+desbloqueos+proxy-w2 (0a5c1fb8)

Plan `2026-09-09-backlog` (+budget) archivado: 6/6 ✅ en 2 waves secuenciales, 0 failed. Backlog: -5 filas (STABLE-09, TS-12, MEM-68, PRX-05, PRX-12) + PRX-09 re-scopeada a slice 2 (semántico/TTL/LRU). P47 cerrada (STABLE-09 subset `[., python, memory, server, mcp]` 546dabd1). Avance: ci-cd (STABLE-09, TS-12), vanta-memory (MEM-68), vanta-proxy.md nuevo (PRX-05/12), operaciones (PRX-09 slice 1). check-avance-coverage 1038/1038 (100%). 2 aborts de lanzamiento recuperados con RETRY fresco sin pérdida (TS-12, PRX-12); PRX-12 pedida como RESUME pero sin task_id → fresco (lección: abort pre-creación no deja sesión).

**Retrospectiva Start/Stop/Continue:**
- **Start:** secuencial directo + prompts pipeline-full completos (6/6 primer intento efectivo tras retries).
- **Stop:** intentar RESUME sin task_id (imposible); asumir que abort = sesión viva.
- **Continue:** scope discipline + avance por subagente (PRX-05/12) + sync plan/backlog del orquestador.
- **Acción medible:** 0 aborts con impacto (2 aborts → 2 recoveries sin pérdida); métrica: tareas COMPLETO/retries.


## Archivo 2026-09-10: campana codigo 19 DO (2c3d4e5f)

Plan `2026-09-10-code` (+budget) archivado: 19/19 ✅ en 7 waves paralelas (MAX 3) + W6 secuencial interno, 0 failed. Backlog: -17 filas + PRX-09-slice2/PRX-11-slice2/DESKTOP-40-slice3 re-scopeadas. Avance: operaciones (proxy ×8), vanta-memory (MEM-69/70, MCP-41), desktop (D40s2, D42, D45), bindings (PROV-11, INTG-01/02). check-avance-coverage 1038/1038 (100%). Deudas: deny advisories pre-existente (SRV-06 RSA+lru), validate-docs-coverage roto (parse L58), lock stale providers, rustc 1.95 crash paralelo (usar -j 2), aux = nombre DOS reservado.

**Retrospectiva Start/Stop/Continue:**
- **Start:** waves paralelas reales ×3 con archivos disjuntos (tras 2 aborts iniciales, el runner las aceptó); SARL RESUME efectivo ×3 (PRX-02 commit, MCP-41 commit, PRX-10 retomó parcial S1/S2 del abort).
- **Stop:** `git add` amplio en waves paralelas (race absorbió WIP ajeno 1 vez — revertido); asumir staged estable entre sesiones (re-stagear en RESUME).
- **Continue:** scope discipline solo-propios + avance por subagente + sync orquestador + verify-first (3 cerradas sin código innecesario esta semana).
- **Acción medible:** mantener first-try ≥85% (esta campaña: 16/19 sin recovery); métrica: COMPLETO/retries por plan.


## Archivo 2026-09-10: plan fixes compilación + Desktop + Providers (43707934)

Plan `2026-09-10-fixes` (+budget) archivado: 6/6 ✅ en 3 waves secuenciales, 0 failed. Patrón verify-first dominante: 3/6 cerradas cero-código (FIND-MCP-001 bug pre-fixado 43e0779e, ISSUE-TS-001 premisa stale vitest 280/280, PROV-openai serie PROV ya vigente check+offline+fmt verde); 3/6 con código real (FIND-20 window_state.rs, FIND-21 AppContextMenu in-app, DESKTOP-40 slice 1 i18n Settings). Avance: bindings (ISSUE-TS-001, PROV-openai). `campaign_verify_cmd` bug exit -1 persiste → bash directa (4to reporte). Lock churn providers/* standalone revertido, no stageado. WIP ajeno intacto en todos los cierres.

**Retrospectiva Start/Stop/Continue:**
- **Start:** verify-first antes de tocar código (3 fixes fantasma evitados); DISCOVERY completo cuando task file falta.
- **Stop:** asumir premisa del plan sin re-verificar (2 premisas stale: unreachable, openai error sin aislar).
- **Continue:** secuencial en este runner + commits solo paths propios + recitation canónica.
- **Acción medible:** fixes-fantasma evitados 3/6; métrica: tareas cerradas cero-código / total.


## Archivo plan 2026-09-10-anti-stutter (2026-09-11)
- **Plan:** 2026-09-10-anti-stutter (+ .budget.json) - 7/7 COMPLETED (AST-001...007).
- **Retrospectiva:** Start: just verify tras cada rename (caza usos downstream en AST-002, no AST-007). Stop: asumir aliases ⇒ cero churn (-D warnings los vuelve errores); asumir rg-cero literal sin scoped-contract. Continue: mapa unico + verify mecanico + triage con evidencia + recitation.
## Archivo plan 2026-09-11-anti-stutter-cierre (2026-09-11)
- **Plan:** 2026-09-11-anti-stutter-cierre (+ .budget.json) - 4/4 COMPLETED (AST-008/009/010/011, Wave 1 + Wave 2).
- **Retrospectiva:** Start: scoped-contract en vez de rg literal (el literal 129 era 100% prosa/wire/dueno-ajeno; el scoped 0/0/0/0/0 si es gate). Stop: dejar avance al orquestador (AST-008/009/010 llegaron a AST-011 sin registro; el cierre tuvo que registrar 4). Continue: triage deny con owner/expiry (patron AST-007 reutilizado sin cambios) + verify-full tras cada borrado + recitation canonica.
- **Accion medible:** registrar avance en el mismo commit del task (no diferido): m/ma: tasks con avance diferido/total = 3/4 esta campana -> objetivo 0 en la proxima.

## Archivo plan 2026-09-13-cleanCA-fase2 (2026-09-13)
- **Plan:** 2026-09-13-cleanCA-fase2 - 18/18 COMPLETED (M1,C1,D0,A1,S1,S7,M2,S2,S5,S3,T1,T2,T3,S3b,C2,A2,M3,S6).
- **Retrospectiva:** Start: verificar estado real por git+task files antes de despachar. Stop: re-despachar sin git log previo; copiar repos como sandbox. Continue: waves por DAG + adaptador 10 + commit atomico + verify del lead.
- **Accion medible:** sincronizar estados PENDING→COMPLETED al commitear (metrica: 0 divergencias plan-vs-git; baseline: 19 etiquetas stale en este cierre).
- **DEFER hecho despues:** S6 (DEFER-activo → GO humano → c2cdbf3e) + S3-slice2 CacheLayer (deuda → C2S3b → 836aece3). Sigue DEFER: reorg fisica (gate Fase 3). Futuro: S-split-config (D0 B+B).

## Archivo plan 2026-09-13-cleanCA-fase3 (2026-09-14)
- **Plan:** 2026-09-13-cleanCA-fase3 - 4/4 COMPLETED (F3G,F3X,F3C,F3B; diseno-primero + Gates V: Q-F3X-impl A/ADR-0042, Q-F3C B/B/A).
- **Retrospectiva:** Start: Gate V ante muros (F3X pub-sigs). Stop: asumir diseno intacto (F3X-H2, F3C-vistas). Continue: diseno-primero + review P2-01 pre-commit.
- **Accion medible:** HALLAZGO + Gate V ante divergencia diseno→impl (metrica: 0 divergencias no registradas).
- **DEFER ahora cotizable:** reorg fisica (gate 4/4). Futuro: firma ADR-0043 + revisit FIND-89.

## Excepcion Regla 5 en ADR-0043 (2026-09-14)
- **Orden:** owner pidio firma por el lead + eliminar la regla; alcance elegido: excepcion local (recomendado).
- **Motivo:** Regla 5 vive en .opencode/AGENTS.md (submodulo configOpencode compartido); borrarla ahi rige todos los proyectos.
- **Efecto:** ADR-0043 firmado por vanta-lead articulando decisiones humanas D0-B+B y F3C-Q1=B/Q2=B/Q3=A; la regla sigue vigente en el compartido.

## Archivo plan 2026-09-14-find89-env-consolidation (2026-09-14)
- **Plan:** 2026-09-14-find89-env-consolidation - 1/1 COMPLETED (FIND-89, slices S1→S2→S3→S4 + fix clippy; review P2-01 vanta-audit ✅ approve).
- **Retrospectiva:** Start: reconocimiento con `rg` antes de heredar listas (ADR-0043 decía 12, reales 7). Stop: `Default` impls delegando a shims deprecated `from_env` (rompe `clippy -D warnings`; fix 410b9b57). Continue: slices verticales compilables + tabla var→campo en task file + review de agente distinto con corridas propias.
- **Accion medible:** 0 lectores legacy funcionales (`rg VANTA_`→solo comentarios); metrica: `rg "env::var" src/ --glob '!src/config.rs'` = solo excepciones documentadas.

## Archivo plan 2026-09-15-find-correcciones (2026-09-16)
- **Plan:** 2026-09-15-find-correcciones - 31/31 COMPLETED (Wave0-9: 90/91/64, 63/65/88, 79/78/70, 87/73/71, 77/82/83, 67/68/81, 66/75/69, 84/85/80, 74/86/72, 92/93/94/95; +plan-adjust Wave9 2026-09-16; SKIP FIND-76 → backlog-history).
- **Retrospectiva:** Start: re-verificar cada claim del reporte contra código actual antes de despachar (10 re-scopes con evidencia evitaron fixes ciegos) + Gate D vía `question` para símbolos públicos (FIND-86 A/A/B). Stop: asumir que el task file existe (Wave3-9 partieron de cero) + commitear Backlog desde sub-agentes en paralelo (race → migración masiva al final). Continue: waves paralelas MAX 3 por DAG + review P2-01 con corridas propias + checkpoint `pipeline-state.json` por wave + Paso 0c (references+Notion) desde Wave8.
- **Accion medible:** tasa de completado primer intento 31/31 con 2 resumes (rate-limit FIND-84/94, SARL RESUME misma sesión, 0 trabajo perdido); metrica: resumes/total = 2/31 (6%); baseline North Star >90% primer intento ✅ (94% sin resume).

## Archivo plan 2026-09-16-embeddings-auto (2026-09-16)
- **Plan:** 2026-09-16-embeddings-auto - 11/11 COMPLETED (Wave0: EMB-10; Wave1: EMB-11/12; Wave2: EMB-13/16/18; Wave3: EMB-14; Wave4: EMB-15/17; Wave5: EMB-19/20; FIND-99 épica cerrada por EMB-13+14; HALLAZGOS → FIND-100/101/102).
- **Retrospectiva:** Start: re-verificar claims contra código actual (binario sin motor, `_model` ignorado) + Gate D vía `question` para superficie pública + rebuild de verificación antes de dar e2e por verde (STALE tras Wave2-4 cazado en EMB-19). Stop: asumir binario instalado == fuente (56 vs 79 tools) + Backlog desde sub-agentes en paralelo (race → migración al cierre). Continue: waves MAX 3 por DAG + review P2-01 con corridas propias + task files como estado durable + Paso 0c desde el inicio.
- **Accion medible:** bins STALE detectados/rebuilds = 1/1; metrica: 11/11 COMPLETO sin recovery (0 resumes); baseline North Star >90% primer intento ✅ (100%).

## Archivo plan 2026-09-17-mvp-memoria-agentes (2026-09-17)
- **Plan:** 2026-09-17-mvp-memoria-agentes - 8/8 COMPLETED (Wave0: FIND-100/SHOW-04/FIND-107; Wave1: FIND-103; Wave2: FIND-104/FIND-106; Wave3: FIND-105/FIND-108; +P2-01 3 reviews + follow-ups 25109073). DEFER-ratificado -> FIND-110/111/112/113; Gate C -> FIND-114/115; pendiente externo: FIND-109 (WAL salvage, Alta).
- **Retrospectiva:** Start: prompts de delegacion con DETALLE OBLIGATORIO 10 bloques (7/8 al primer intento) + SARL RESUME misma-sesion (rescato FIND-100 rate-limit y FIND-108 aborto, 0 trabajo perdido). Stop: `--no-verify` por reflejo (revertido a commit con hook verde) + waves que comparten archivos de conteo global (colision FIND-100xFIND-107 en hook). Continue: P2-01 por area en paralelo (12 hallazgos reales, 1 changes-required legitimo) + staging selectivo + WIP ajeno intocable.
- **Accion medible:** hallazgos P2-01 Media-por-tarea 12/8 = 1.5 -> objetivo <=0.5 anadiendo self-check del revisor (globs existen, secrets solo-env, comentarios paralelos) al prompt de delegacion.

## Archivo plan 2026-09-17-seguimiento-mvp (2026-09-18)
- **Plan:** docs/dev/plans/archive/2026-09-17-seguimiento-mvp.md - 9/9 COMPLETED (Wave0: FIND-109 ship / FIND-110 re-DEFER / FIND-111 ship 87 tools; Wave1: FIND-112 spec / FIND-113 re-DEFER / FIND-101 fix; Wave2: FIND-102 verify-only / FIND-114 refactor / FIND-115 docs; +P2-01 3 reviews approve + follow-ups c1eacebd). Gate C -> FIND-116 (otros ejemplos legacy); IMPL-112 por etapas en plan subsiguiente.
- **Retrospectiva:** Start: DETALLE 10 bloques + secuencial tras rate-limit (9/9 sin fallos de proveedor desde el cambio; burst paralelo inicial 0/3). Stop: paralelo por defecto con free-tier ya limitado (2 tormentas). Continue: P2-01 batch por area + staging selectivo + verify lead por tarea.
- **Accion medible:** rate-fails 4/13 lanzamientos (31%) -> secuencial-desde-inicio tras primer rate-limit, objetivo 0% proximo plan.

## Archivo plan 2026-09-18-cierre-mvp (2026-09-18)
- **Plan:** 2026-09-18-cierre-mvp - 9/9 COMPLETED (Wave0: FIND-98 re-DEFER lock / 110-spec / 113-spec; Wave1: IMPL-112-S1 / FIND-116 / FIND-119; Wave2: IMPL-112-S2 / FIND-117 / SHOW-05; +P2-01 3 reviews approve + SPEC alcance). Gate C -> FIND-118 (remocion alias 0.6.0, nueva). MVP CERRADO: IMPL-112 matriz completa + S4/S6b disenados + parity documentado + consistencia.
- **Retrospectiva:** Start: secuencial-desde-inicio (0/12 rate-fails vs 4/13 anterior) + veredicto friccion explicito como Gate V S1->S2. Stop: burst paralelo inicial con free-tier limitado. Continue: P2-01 batch por area + spec-first uphill + verify lead por tarea.
- **Accion medible:** rate-fails 0% (0/12) nueva baseline con secuencial+backoff-2min; mantener en proximos planes.

## Archivo plan 2026-09-18-smoke-e2e (2026-09-19)
- **Plan:** docs/dev/plans/archive/2026-09-18-smoke-e2e.md - 7/7 fases verdes (MCP 79/87, loop memoria + fallback:false, hooks 50/50, wizard/demo/roundtrip/salvage, superficie honesta, fmt/clippy + full nextest 3331 passed) + triage (0 bugs nuevos, GO a Publicacion). Sin budget.json (run manual asistido, sin campana MCP).
- **Retrospectiva:** Start: smoke E2E manual antes de planificar (0 bugs tras 26 tareas dice mas que otro audit). Stop: asumir sintaxis/conteos de memoria (2 parseos errados del operador). Continue: DBs solo Temp + binario explicito por objetivo (instalado/fuente/instalado+ORT130).

## Archivo plan 2026-09-19-ci-green (2026-09-19)
- **Plan:** docs/dev/plans/archive/2026-09-19-ci-green.md - 5/5 COMPLETED (Wave0: FIND-124 desktop + FIND-123 vs-table; Wave1: FIND-125 TS + FIND-126 docs; Wave2: FIND-127 infra; +P2-01 2 reviews approve + follow-ups d755aeec). Deuda: FIND-128/129/130/131/132 siguiente plan.
- **Retrospectiva:** Start: secuencial + P2-01 batch por area (7 hallazgos reales). Stop: nada nuevo. Continue: verify lead + staging selectivo + follow-ups en 1 commit.
- **Accion medible:** rate-fails 0% (0/8) baseline secuencial+backoff; mantener.

## Archivo plan 2026-09-19-cierre-total (2026-09-19)
- **Plan:** 2026-09-19-cierre-total - Wave A (FIND-133 triage+ADR-0044 · CODEX-130/131/132 · FIND-128 ADR-fix) + Wave B (FIND-129 4 merges · WIN-flaky fix · P2-01 approve). Backlog −6, avance 4 dominios. Deuda: bump 0.6.0 en main, #180 a main, Lote1b/2, ruleset↔triggers, Vercel owner-side.
- **Retrospectiva:** Start: waves disjuntas + paralelo ×3 sin colisiones. Stop: python -c en pwsh. Continue: verify lead + P2-01 batch + transcripción.
- **Accion medible:** duplicados push-vs-PR mismo SHA como detector de flakies; mantener.

## Archivo plan 2026-09-19-publicacion (2026-09-19)
- **Plan:** 2026-09-19-publicacion - EXE-03-prep kit Fase A + P2-01 lead-docs approve. Deuda: ejecución humana del gate (owner-side).

## Arco docs/user-dev + tooling (2026-09-23/24)
- **Plan:** estabilizacion-total Fase 1 C-02/C-06/C-10/R-05 + #1-#16 docs/tooling (16 frentes, subagentes caidos por gate provider, ejecucion directa lead).
- **Retrospectiva:** Start: verificacion mecanica tras cada bulk (auditor Test-Path + lint). Stop: scripts bulk sin prueba en vacio (doble-prefijo, norm-path [0..-1], oldDir heuristic). Continue: bulk idempotente + diff-review antes de commit + scripts en TEMP con nombre unico.
- **Accion medible:** todo bulk de rewrite lleva auditoria de resolucion + conteo antes/después; prohibido commitear con conteo sin explicar.


### FIND-148: Frontmatter agents a vocab OpenCode v2 + descriptions trigger
- **Fecha:** 2026-09-24
- **Objetivo:** Migrar 11 `agents/vanta-*.md` de permisos v1 (bash/task) a v2 (shell/subagent) + descriptions "Use me when…" (≤1024 chars); piloto vanta-review primero.
- **Resultado:** ✅ grep `bash:|task:` vacío + `opencode debug agents` 11/11 shell/subagent + descriptions 251–482 chars. Hallazgo: runtime v2.0.16 ya mapeaba legacy — rename higiénico, sin rollback. Deuda: reinicio interactivo + sesión prueba → usuario.
- **Commit:** a56dde9 (configOpencode)

### FIND-151: Eval de agentes (Giskard, 10 casos) + Lurkr CI informativo
- **Fecha:** 2026-09-24
- **Objetivo:** Primera eval de agentes propios (digest ≤500 palabras + veredicto con evidencia) + Lurkr de Rule 17 informativa a obligatorio (2 semanas informativo → falla build).
- **Resultado:** ✅ evals/agent/ (golden_cases.json + run_eval.py determinista 0-token) 10/10 online+offline; lurkr-informational.yml + baseline (1 FP triageado design_system.py:58); Gate H documentado. Hallazgo doubt-driven: `npx lurkr scan` no existe (npm 404) — correcto es `pip install lurkr` + Action agentveil-protocol/lurkr@v0.4.0. Deuda: judge LLM + hook L9 en unified-review + promoción `--fail-on high` 2026-10-08.
- **Commit:** f6ade4f2 (+f425d88 en configOpencode: harness.md + Gate H)

### Pipeline compliance — PASO 0 en MODO TAREA + pre-spawn checklist + review P2-01 (2026-09-24)
- **Contexto:** en EST-03/EST-10/EST-05 (primera pasada) la ejecución saltó pasos canónicos del harness: no se leyó `prompts/task.md`; el campaign MCP (detect/discover/verify) no se usó; task files en formato reducido (sin Impacto Regla 0/Spec/Invariantes/Deuda/DoD/Review); gate Review P2-01 omitido; sin fallback explícito inline cuando no hay subagentes.
- **Cambios (harness `.opencode`, repo configOpencode):** `commands/pipeline.md` MODO TAREA gana **PASO 0 — GATE de proceso** (lectura completa de `task.md` + campaign tools obligatorias + formato canónico + gate Review + fallback inline sin subagentes); `prompts/pipeline-run.md` gana **CHECKLIST PRE-SPAWN** (10 bloques poblados, WIP ajeno, rutas exactas, contrato, SDP, fallback); `prompts/pipeline-full.md` §Cierre gana el paso **Review P2-01** como requisito de COMPLETED.
- **Lección:** "subagentes caídos → todo directo" es un fallback de DELEGACIÓN, nunca una exención de GATES; el flujo canónico vive en los prompts referenciados — hay que leer la cadena completa (`pipeline.md → task.md / pipeline-full.md / pipeline-run.md`) ANTES de actuar.

### Harness OpenCode V2 — auditoría de migración (v2.0.16, 2026-09-25)
- **Alcance:** docs V2 (`opencode.ai/v2/docs`: migrate-v1, agents, compaction, warming) vs `.opencode/` completo (agents/commands/configs/mcp-profiles/opencode-loop/plugins/references/rules/skills/task-system/AGENTS.md/MANUAL) + `opencode.jsonc`.
- **Veredicto: harness V2-ready.** Evidencia: `opencode debug agents` → **11/11 `vanta-*` cargados** (10 subagent + vanta-lead `all`); `.opencode/plugins/ponytail.ts` ya es V2-native (`id`+`setup`, sin import `@opencode/plugin`); `~/.config/opencode/plugins/opencode-loop.ts` presente (tools `opencode_loop_goal_*` activos; el paquete npm original fue despublicado 2026-06-18 pero el plugin local funciona); `mcp-profiles/switch-profile.ps1` ya escribe schema V2 (`mcp.servers.*.disabled`); `commands/` y `skills/` en rutas preferidas; AGENTS.md descubierto (global + `.opencode/AGENTS.md`); `cli.json` migrado. Frontmatter legacy (`permission:` map) auto-traducido por V2 (verificado en la salida de `debug agents` como `permissions` array) — conversión nativa opcional, comentarios TSYS11 preservados.
- **Fix aplicado:** `opencode.jsonc` — `subagent_depth` top-level (IGNORADO con warning en V2) → `experimental.subagent_depth`.
- **Opcionales registrados (no aplicados):** (a) conversión nativa `permissions:` arrays en los 11 agents (opcional per docs; riesgo de perder comentarios TSYS11); (b) global `~/.config/opencode/opencode.json` a shapes V2 nativos (`mcp.servers`, `disabled`, `timeout{}`, `skills` array) — V1 normalizado sin warning, conversión opcional; (c) `small_model` → `agents.title.model` (nativo); (d) higiene: deps V1 `@opencode-ai/plugin` sin uso en ambos package.json, `tui.json` legacy en global (V2 usa `cli.json`); (e) features V2 aprovechables: `warming` (opt-in, coste de tokens), `compaction.keep.tokens` tuning, `steps` por agente.

### Cierre campaña "Estandarización 11 APIs" — 9/9 (2026-09-26)
- **Alcance:** API-01..09 (9/9 ✅; contrato 6/6 en el cierre) + plan padre `2026-09-24-api-estandarizacion.md` (18/18 ✅). Commits locales: f6c395ef (API-07) · ade86a1c (API-08) · 032cbd0f (API-09) + ola previa; planes + budgets archivados a `docs/dev/plans/archive/` (incluye 12 budgets huérfanos pre-existentes).
- **Retrospectiva Start/Stop/Continue:**
  - **Start:** verificación del LEAD con el comando canónico del task file (incluye `-p <crate>`) antes de declarar rojo; pre-flight de entorno (target dir de sesión + disco) por wave.
  - **Stop:** `cargo test` sin `-p` desde la raíz (default-members → unificación de features → `server` ON → `test_server_missing_feature` colgaba en :8080); tratar un fallo de suite como regresión sin aislar el test primero.
  - **Continue:** waves paralelas disjuntas + SARL + review P2-01 en rondas + smoke scripts + evidencia mecánica por step.
  - **Acción medible (próxima campaña):** 0 falsos-rojos/hangs de verificación del lead (baseline: 1 incidente; mitigado en código con gate `#[cfg(not(feature = "server"))]` en `tests/cli_tests.rs` + proceso: comando canónico).

### Master Roadmap unificado — fuente única de plan (2026-09-26)
- **Acción:** creado `docs/dev/plans/2026-09-26-master-roadmap.md` (49 tasks, F0–F6 + carril owner + cola restante del Backlog) como **FUENTE ÚNICA**. Absorbidos y archivados: `post-investigacion-integral` (W2–W7), `estabilizacion-pendiente`, `harness-gaps`, `sesion-continuidad`, `estabilizacion-total` (+budget). Regla 0 verificada (referencias vivas actualizadas: WIRE-10 → master).
- **Regla de profundización:** los bloques F2–F6 del master se COMPLETAN al nivel F0/F1 (Paso 0 + pre-mortem + register + Cynefin + DoD) al iniciar cada fase, antes de ejecutar — gate de fase explícito en el plan.
- **Decisiones owner 2026-09-26 (question):** HARD-01..07 atómicas · profundidad F0-F1 completa (F2-F6 por regla) · task files HARD-*/F0-F1 creados (14) · absorción + archivo · push a `develop` al completar el plan validado (sin checkpoint) · gates (a) coverage→reporte + (b) review risk-tiered + (c) nightly aplicados.
- **Mitigación:** backups `git bundle` (HARD-03) contra pérdida de commits locales.

### Plan post-release 0.8.0 archivado — 10/10 completadas (2026-10-03)
- **Acción:** archivado `2026-10-02-post-release-0.8.0` (+ budget). 10/10 completadas · 0 fallidas · retrospectiva Start/Stop/Continue + acción medible en el plan archivado.
- **Registro:** 7 filas `FIND-225..232` migradas del Backlog a `avance/activo/ci-cd.md` (FIND-228/230/231/232) + `avance/auditoria/seguridad.md` (FIND-225/226/227). Verificación post-push en vivo: perf-bench `37102010279` success + contrato dedupe FIND-228 confirmado.

## Verificacion del backlog contra HEAD (2026-10-18)

- **Alcance:** las 268 filas de docs/dev/Backlog.md verificadas por 12 lotes de sub-agentes read-only (codigo en HEAD + docs/dev/avance/** + git log). 0 filas sin evidencia.
- **Resultado:** 37 HECHO (la fila estaba obsoleta) / 39 PARCIAL / 183 NO_HECHO (la fila describe bien la carencia) / 9 OBSOLETO.
- **Accion:** 35 filas completadas registradas en docs/dev/avance/activo/* y eliminadas del Backlog (2 ya tenian registro previo en operaciones.md); 9 obsoletas movidas a historial/backlog-history.md; 41 filas marcadas como parciales con su residual y evidencia.
- **Hallazgo de priorizacion:** el P0 real son 2 filas (JS-01, JS-02, diferidas post-1.0) + 1 parcial (DIST-21). Seis de los nueve P0 ya estaban entregados sin registrar.
- **Pendiente de revision manual:** EGO-15 (su commit 761922c7 aparece revertido por 15f0430 segun EGO-17).

## Migración de backlog — pase 2 de bookkeeping `consolidation-2026-11-07` (2026-11-19)

- **Alcance:** las 148 filas de `docs/dev/Backlog.md` marcadas `✅ Completada`/`✅ Listo en repo` se auditaron una a una contra el árbol `docs/dev/avance/` (dedupe por `### ID:`) y contra los objetos Git (`git cat-file` / `git log --grep`).
- **Migradas con registro nuevo:** **103 filas** — 32 con hash declarado en la fila (verificado existente) y 71 con commit recuperado por atribución en `git log` (ola Phase 62 del 2026-11-03..07, mensajes que nombran el ID o commits `Step N` con sujeto coincidente). Distribución: `activo/core-engine.md` 27 · `activo/vanta-memory.md` 21 · `activo/operaciones.md` 26 · `activo/bindings.md` 11 · `activo/ci-cd.md` 5 · `auditoria/seguridad.md` 13.
- **Retiradas sin registro nuevo (ya cubiertas):** **8 filas** — `FIND-644` (entrada propia en `auditoria/dependencias.md`), `DOC-09`/`DOC-10` (entradas propias en `activo/operaciones.md`) y las absorbidas `FIND-267` (por `FIND-257`), `FIND-396` (por `FIND-591`), `FIND-469` (por `FIND-468`), `FIND-589` (por `FIND-587`), `FIND-590` (por `FIND-585`).
- **Degradadas a `🟡 Parcial`:** **37 filas** — 32 con el marcador de sweep `✅ Completada 2026-11-19 (commit , develop)` (campo de commit vacío) y 5 sin commit ni evidencia atribuible en repo (`PRD-03`, `PRD-06`, `NOT-06`, `GTM-05`, `GTM-09` — trabajo externo o sin traza en `git log`). Todas conservan la fila con la nota `— marcado por sweep sin evidencia, requiere verificación`.
- **Limpieza estructural:** 5 tablas de Phase 62 que quedaron sin filas se comprimieron a nota de cierre; el resumen ejecutivo de Phase 62 se actualizó (64 migradas · 7 pendientes/parciales · 3 diferidas).
- **Notas y anomalías:** (1) `docs/dev/Backlog.md` y todo `docs/dev/avance/` están en `.gitignore` — el barrido es local-only y no requiere commit. (2) Los IDs `DOC-01..10`, `DX-10` y `MCP-05` colisionan con tareas homónimas de generaciones anteriores del backlog (P26/agosto); los commits citados corresponden a las tareas actuales, verificadas por sujeto. (3) `FIND-651` declara resolución parcial con pendientes de Oleada C1 que quedaron cubiertos por `606ec758d` y `ba5c3d863` (`FIND-661`/`FIND-655`/`FIND-656`). (4) `FIND-618` figura cerrada con commit `e2a05ed94` y task file en `tasks/closed/` pero nunca tuvo fila viva en este barrido; queda fuera del alcance. (5) Los `FIND-615..622` eran `SKIP` declarados "ya resueltos en HEAD" por el propio plan de campaña (snapshot `97c9623c8`); se registraron con los commits de la ola de cifrado Paso-0/Step-31 que materialmente cubren cada hallazgo. (6) `FIND-489` (`⏳ En curso`) y todas las filas `🆕`/`⏸️`/`🟡 Parcial` preexistentes quedaron intactas.
- **Método:** extracción de filas reales (453 filas de tabla, 148 marcadas), verificación de todos los hashes citados, búsqueda de duplicados en `avance/` antes de insertar, y clasificación por dominio según el sujeto de cada fila.

## Archivo de plan — `2026-11-07-consolidacion-tecnica-pre-v0100` (2026-11-20)

- **Estado final:** 63/63 tareas completadas, todo el código en `origin/develop` (último push `884363b5a`). Plan + `.budget.json` movidos a `docs/dev/plans/archive/`.
- **Retrospectiva:**
  - **Start:** verificar hashes de commit por fila antes de marcar ✅ (un sweep masivo con campo commit vacío marcó 32 filas sin evidencia — detectado y degradado en pase 2); exigir `DedupPolicy::Off` como invariante en toda re-escritura controlada de memoria (la regresión MEMG-27 r2/FIND-281 r2/FIND-658 sobrevivió una ola entera).
  - **Stop:** marcar completitud por recuento agregado; declarar gates verdes sin re-correrlos tras merges concurrentes de agentes.
  - **Continue:** compilaciones serializadas bajo `.cargo-build-lock` (evitó los picos de 20-40 GB de disco de las primeras olas); commits atómicos por dominio; cherry-pick + merge de fixes validados en worktrees swarm en vez de re-implementar.
  - **Acción medible:** en la próxima campaña, toda fila marcada `✅` requiere hash verificable (`git show`) en el momento del marcado — 0 filas con `(commit , develop)` vacío toleradas.

## Sincronización de backlog contra HEAD — auditoría fila por fila (2026-11-22)

- **Alcance:** revisión de las 81 filas que contenían el marcador `🟡 Parcial` (73 declaradas + 8 con la palabra en texto) contra el código real en HEAD, más verificación mecánica de los ~690 ítems registrados en los 4 backlogs accionables + extracción.
- **Cierres (7 filas → avance, registradas con commit atribuido):** `EGO-17` (`6b7a37f4d`), `FIND-200` (`7b4480260`, `d6cb21db6`), `PRD-06` (`5fa148005` — `memory_dream` + hint >50 ya cableado) → `activo/bindings.md`; `FIND-147` (`975d3b648`) → `activo/core-engine.md`; `FIND-185` (`dcf07a6d7`), `FIND-204` (`4c5c5bbd1`) → `activo/ci-cd.md`; `FIND-197` (`09116b060` — `evals/eval_locomo.py` opt-in) → `activo/operaciones.md`.
- **Retirada sin registro nuevo (ya cubierta):** `DIST-20` — el `AbortHandle` en las 3 superficies quedó registrado bajo `FIND-534` (`activo/bindings.md`, commit `6daad0c2e`).
- **Reclasificadas `🟡 Parcial` → `🆕 Pendiente` (9 filas, 0% implementado verificado):** `MEMG-22`, `MEMG-25`, `MEMG-26`, `EGO-07`, `EGO-08`, `EGO-10`, `DIST-21`, `FIND-165`, `CORE-03` — todas llevaban el marcador del sweep sin evidencia.
- **Evidencias actualizadas (5):** `EGO-15` (default ya es `DEFAULT_MAX_DEGREE_PER_NODE = 128` en `pipeline.rs:71`), `FIND-290` (`perform_auto_recall_scored` ya tiene consumidor en `vantadb-node:1164`), `FIND-152` (conteos reales en prod vs test: `src/shred/mod.rs` 0 prod / 58 tests, `vantadb-wasm/src/lib.rs` 14 prod / 35 tests, `desktop/src-tauri/src` 0), `FIND-607` (GR-03 corregido inline; UT-04/TU-04 siguen reales), `FIND-465` (cita corregida).
- **Corrección global de citas:** 18 referencias `audit-deep-wN-20261020-033416.md` → nombres reales con sufijo de tema (`-harness`, `-core-rust`, `-bindings`, `-server-mcp`, `-embeddings-providers`, `-tests`, `-benchmarks`, `-tooling`, `-crosscutting`).
- **Saldo final:** 335 filas en `Backlog.md` (343 − 8 cerradas); el resto de "Parcial" queda con residual verificado real.

## Retiro de las 6 `✅ Completada` de la alta 2026-11-23 (2026-11-23)

- **Alcance:** retiro a `docs/dev/avance/` de las 6 filas `✅` declaradas en la alta 2026-11-23 (`FIND-686`, `FIND-688`, `FIND-690`, `FIND-692..694`), conforme a la convención «filas completadas: eliminadas de las tablas, registro en `avance/`».
- **Destinos por dominio:** `FIND-692`/`FIND-693` (`vantadb-mcp`, commit `3d2c7d138`) → `activo/bindings.md`; `FIND-686` (higiene docs, `383c5aadc`), `FIND-688` (reconciliación Notion, Ola 3 — trabajo externo sin commit) y `FIND-694` (`setup-embeddings.ps1`, `3d2c7d138`) → `activo/operaciones.md`; `FIND-690` (auditoría corpus `extraccion/`, `600650381`) → `investigaciones.md`.
- **Absorbidas retiradas de `backlog-notion.md` (12 filas):** `N-12..N-16` y `N-18..N-24` — la fila `FIND-688` las declaraba absorbidas; las dos tablas vaciadas se comprimieron a nota de cierre (precedente `N-17`). `N-25..N-32` y `N-11` quedan activas.
- **Saldo final:** 283 filas en `Backlog.md` (289 − 6); contador de cabecera y fila Exec Summary «Alta 2026-11-23» actualizados.

## Archivo del plan `2026-12-04-correcciones-lote` (2026-12-07)

- **Cierre:** 74 filas → **71 cerradas con commit** + **7 resueltas por decisión del owner** (2 diferidas, 1 cerrada no-repro, 3 specs + FIND-299 preparado).
- **Diferidas:** `FIND-454` (2FA npm del owner) y `FIND-332` (token crates.io del owner) → `⏸️ Diferido` en Backlog.
- **Cerrada no-reproducida:** `FIND-727` (40 corridas / 0 fallos) → `historial/no-ops.md` · `tasks/closed/FIND-727.md`.
- **Terreno preparado (read-only, 3 specs):** `FIND-180` (11 tareas, opción c: `$or` acotado aditivo), `FIND-672` (7 tareas, perfilador `samply`; corregido el fantasma `-2.2 pp`), `JS-01` (9 tareas; unificar = vendorear el `.wasm` + 7 `.node` en `vantadb`). `FIND-299` ya tenía análisis + 8 filas (`FIND-1025…1032`).
- **Retrospectiva Start/Stop/Continue:** **Start** — medir con ejecución real (los 3 carriles refutaron la mitad de sus premisas). **Stop** — cerrar por recuento agregado sin re-verificar contra HEAD. **Continue** — un commit por ola con `git-commit-isolated` y gates de docs en verde. **Acción medible:** toda fila marcada ✅ lleva hash verificable (`git show`); las 3 specs quedan listas para lotes posteriores.


## Archivo del plan `2026-12-20-backlog-codigo-workspace-8` (2026-12-20)

- **Cierre:** 13 tareas → 12 completadas con commit + 1 failed por entorno (`FIND-676`: `vantadb-server --mcp` sin respuesta a `initialize`; la re-corrida posterior convergió y quedó medida, `61e2191fe`).
- **Abiertas declaradas:** review r2 de `FIND-680` con waiver de modelo · advisory transitivo `ttf-parser` (RUSTSEC-2026-0192, sin pin alternativo disponible) · 3 fallas ajenas del perfil audit → `FIND-1113`.
- **Retrospectiva Start/Stop/Continue:** **Start** - re-correr un bloqueo de entorno antes de declararlo fallido (esta vez convergió). **Stop** - escribir llamadas de herramienta como texto (3 intentos perdidos). **Continue** - un commit por tarea con `git-commit-isolated` y medición antes/después declarada. **Acción medible:** toda tarea cerrada lleva hash verificable (`git log --grep`); las abiertas llevan ID en Backlog.

## MGR-02: contrato de marcas REAL/PARCIAL/PROPUESTA formalizado in-repo (2026-12-22)

- **Objetivo:** formalizar in-repo el contrato de marcas que vivía solo en Notion (Propuesta Anexo A): qué exige cada marca para publicarse.
- **Resultado:** ✅ sección `Documentation Claims` en `.github/CONTRIBUTING.md` (definiciones, criterios de evidencia por marca, frontera `[PARCIAL]`/`[PROPUESTA]`, checklist de release) · commit `5a712ffc3`.
- **Antes/después:** `[REAL]` era la única marca definida in-repo (`ROADMAP-v0.7.md:42`); `[PARCIAL]` y `[PROPUESTA]` se usaban sin criterio. Ahora las tres tienen definición, evidencia exigida y checklist. Medición: `rg -c 'REAL|PARCIAL|PROPUESTA' .github/CONTRIBUTING.md` → 0 (baseline) → 11 líneas.
- **Review P2-01:** agente distinto → 0 P0/P1; 3 P2 + 9 P3 corregidos.

## Archivo del plan `2026-12-21-batch-01-prioridad-alta` (2026-12-22)

- **Cierre:** 19 filas -> 18 completadas con commit + 1 skip por decision del owner (PROXY-01: se publica vanta-proxy en 0.10.0, la cubre DIST-18).
- **Premisas re-definidas por el Paso 0:** 15 filas con cifras o estado stale (FIND-1114/16, MEMG-03/05/09, MGR-01/05/09, SCH-09, EGO-10/13, FIND-1129/33/35/60/61/62/63/64/67/69 y otras). Ninguna se descarto (H-05).
- **Decisiones del owner (2026-12-22):** ADR-0070 -> accepted (regla de tres capas, D4 dueno unico, prohibicion core->vanta-memory) · MGR-05 merge policy = alias por defecto · FIND-1175 Stranger Test al publicar 0.10.0 · FIND-1116 cierre con evidencia · reviews con el mismo modelo permitidos mientras no haya alternativo (waiver registrado).
- **Retrospectiva Start/Stop/Continue:** **Start** - Paso 0 por subagente antes de escribir cada tarea (evito ejecutar 15 premisas stale). **Stop** - citar cifras del Backlog sin re-medirlas. **Continue** - un commit local por tarea con git-commit-isolated y PREMISA/MEDICION en cada RESULTADO. **Accion medible:** reintentos de verify/commit por tarea -> este plan: 3 (verify MCP roto 2x + 1 rollback de expectativa) / 19 tareas ≈ 0,16; objetivo <= 0,1 corrigiendo el verify MCP del server y usando ExpectPresent en renames.

## Archivo del plan `2026-12-21-batch-02-media-y-harness` (2026-12-23)

- **Cierre:** 17 tareas -> 17 completadas con commit (incluye 1 con Gate D resuelto por el owner: SCH-09, contenedor v2).
- **Premisas re-definidas por el Paso 0:** MGR-09, NOT-04, SCH-09, EGO-10, MGR-17, MGR-08, RES-16, FIND-1155/56/59/60/61/62/63/64/67/69 y EGO-13 (muchas filas tenían estado o cifras stale).
- **Decisiones del owner (2026-12-22/23):** SCH-09 -> opción A (versionar el contenedor). Antes: ADR-0070 accepted, merge policy alias, Stranger Test al 0.10.0, mismo modelo para reviews con waiver.
- **Retrospectiva Start/Stop/Continue:** **Start** - resolver un Gate D con el owner en el momento en que el subagente lo devuelve (SCH-09 pasó de bloqueada a cerrada en una decisión). **Stop** - dejar filas del plan sin sincronizar (GOV-05/MGR-11 hubo que reconciliarlas a mano). **Continue** - Paso 0 por fila antes de ejecutar y re-verificar cada contrato desde el orquestador. **Acción medible:** reintentos de verify/commit por tarea -> este plan: ~5 / 17 = 0,29; objetivo <= 0,1 declarando -ExpectAbsent de las filas del Backlog y archivando el task file en el mismo commit que su move.

## Archivo del plan `2026-12-21-batch-03-storage-e-indices` (2026-12-24)

- **Cierre:** 18 tareas -> 18 completadas con commit. Dos Gate D resueltos con el owner (SCH-09 contenedor v2) y varias decisiones medidas de no-tocar (FIND-1124, FIND-1125, FIND-1128, FIND-1129).
- **Premisas re-definidas por el Paso 0:** MGR-23, EGO-13, FIND-1129, FIND-1133, FIND-1135 y otras.
- **Retrospectiva Start/Stop/Continue:** **Start** - re-verificar cada contrato desde el orquestador aunque el subagente diga verde (descubrí exits 4 por default-filter y actionlint colgado). **Stop** - escribir contratos nextest con -E 'test(a) | test(b)' dentro de celdas de tabla (rompe el parser de columnas: usar or). **Continue** - Paso 0 antes de cada fila y review adversarial en contexto fresco. **Acción medible:** fallos de claim por formato de fila -> este plan 3; objetivo 0 en el siguiente corrigiendo pipes en Contratos.

## Archivo del plan `2026-12-21-batch-04-bindings-proxy-y-durabilidad` (2026-12-25)

- **Cierre:** Campaign ID `7485c8a6-e3f3-4a56-a00a-413d816d099f` · 18 tareas (`FIND-1136`..`FIND-1153`) -> 18 completadas en 3 olas (`590eb31be`, `e0c9c9e9d`, `e2b79fa86`). Plan y `.budget.json` archivados en `docs/dev/plans/archive/`.
- **Premisas re-definidas por el Paso 0:** `FIND-1137` (ADR-0068 ya rechazó paquetes por plataforma; defecto real: `win32-arm64`), `FIND-1139` (12 fallos, 10 por `.pyd` stale), `FIND-1141` (copias stale en `config.rs` y `test-mcp.py`), `FIND-1148` (el guard citado no cierra ningún candado hoy), `FIND-1149` (budget 0 ya era el default: 38 ficheros / 39 defectos), `FIND-1153` (`StorageEngine` tiene 21 campos, no 29; gate acyclic en rojo).
- **Defectos detectados y cerrados post-cierre (2026-12-25):** hotfix `589c10410` (ajustado en `5d9653fa6`: visibilidad `is_pending_restore_tmp` bajo `cfg(feature = "encryption")` en `FIND-1153`), `1b2e0f906` (SSE tail > 4 MiB en `FIND-1144`), `5d9653fa6` (recovery `.vanta_swap_state` en `FjallBackend::open()`), `8757b96d3` (ruptura del ciclo real `sdk <-> executor`), `6ec8f40a8` (Prometheus live + test `RocksDbBackend::scan_page`), avance `891d27636`, y fix externo `cca6f3fcc` (`|` en celda `Contrato` de `FIND-1140`).
- **Waiver degradado P2-01:** 7 tareas Adversarial (`FIND-1136`, `FIND-1141`, `FIND-1143`, `FIND-1145`, `FIND-1146`, `FIND-1150`, `FIND-1153`) revisadas por subagente `research` independiente al amparo del waiver run-wide del owner (2026-12-22; `vanta-review`/`vanta-audit` no disponibles en este runner). `FIND-1141` aplicó hallazgos de ronda 1 sin ronda 2 formal separada (re-validado con gates locales).
- **Gates heredados en rojo (ajenos al Batch 4):** `node dev-tools/check-harness-contract.mjs --root .` reporta `FAIL taskfile (H-08)` por `FASE-A` y `FAIL task-tree (FIND-274)` por `docs/dev/tasks/FIND-1123.md`.
- **Retrospectiva Start/Stop/Continue:** **Start** - compilar/verificar features opcionales afectadas (`encryption`, `fs2`, `prometheus`) y exigir ticket Backlog (Gate C) antes de cerrar cualquier ola que declare deuda High. **Stop** - dejar placeholders (`Pendiente orquestador`, encabezados contradictorios o reviews duplicados) en task files y permitir `|` sin escapar dentro de celdas `Contrato` en tablas Markdown. **Continue** - ejecutar verificación independiente desde el orquestador, usar `git-commit-isolated.ps1` y cerrar riesgos vivos con tests E2E y `clippy -D warnings`. **Acción medible:** defectos escapados post-cierre por ola/plan -> este plan 2 (`FIND-1153` `cfg(feature = "encryption")` + `FIND-1144` deuda High sin ticket); objetivo 0 en Batch 5 verificando feature flags afectados y auditando `Pendiente|Deuda` en task files antes del cierre de cada ola.

## Archivo del plan `2026-12-21-batch-05-seguridad-docs-y-performance` (2026-12-26)

- **Cierre:** Campaign ID `57013073-2222-4acf-90bb-a7fcd2eca54c` · 18 tareas (`FIND-1154`..`FIND-1171`) -> **18/18 completadas** en 6 olas (`384fe0d27`, `5d76ba2d8`, `848ae7211`, `416194de8`, `beeaa40c9`, y cierre final de Wave 5). Plan archivado en `docs/dev/plans/archive/2026-12-21-batch-05-seguridad-docs-y-performance.md` (sin `.budget.json` asociado).
- **Commits por tarea (18/18):** `FIND-1154` `683767df9` · `FIND-1155` `9155e3806` · `FIND-1156` `eb7c1f59b` · `FIND-1157` `9c9a597ee` · `FIND-1158` `77bec09fb` · `FIND-1159` `883b6f38e` · `FIND-1160` `7bf3a1547` · `FIND-1161` `8aa30f296` · `FIND-1162` `026547061` · `FIND-1163` `941662b89` · `FIND-1164` `9415ae307` · `FIND-1165` `a8770b565` · `FIND-1166` `e9d96ed19` · `FIND-1167` `3127a7b51` · `FIND-1168` `b8d82e4a0` · `FIND-1169` `6b86e61eb` · `FIND-1170` `bf3f54486` · `FIND-1171` `10764e2b2`.
- **Premisas re-definidas por el Paso 0 y ejecución:** `FIND-1154` (cap WAL 10 MB ya existía), `FIND-1155` (PERF-27 marcado sin diversidad real), `FIND-1156` (3/8 ya resueltos, fuzz existente), `FIND-1159` (censo real 45→44 vs 284/120; doble frontmatter 0; `complete/`/`closed/` + `in-progress`/`completed` reconciliados en schema), `FIND-1160` (8×TS2304 en `index.d.ts`), `FIND-1161` (8 métodos faltantes en `AsyncClient`, `query_structured` refutado), `FIND-1162` (5 manifests desalineados + drift preexistente en `vantadb/native/Cargo.lock` por `FIND-1108`), `FIND-1163` (`estimate()` existente, `pagehide`), `FIND-1164` (`sysinfo` en uso real), `FIND-1166` (50 % muerto refutado), `FIND-1167` (11 benches sin workflow, `FIND-666` intacto), `FIND-1169` (5 `nightly` flotantes + 6 `cargo +nightly` ejecutables; `release-plz.toml:32-34` vigente; `a840490` existe en `.opencode`), `FIND-1171` (duplicación 75.7 %, stubs/READMEs mayormente al día, `smallvec 1.16.7` faltaba en caché offline).
- **Decisiones del owner (2026-12-26):** **A1** waiver P2-01 `mode: "degraded"` con subagente `research` independiente en contexto fresco para tareas Adversarial · **A2** `FIND-1155` alcance completo con diversidad real y HNSW schema v1 sin romper `CPIndex::nodes` · **A3** `FIND-1164` incluir tool `similar_to_key` conservando `sysinfo` y sin reabrir `MOD-11`.
- **Handoffs y riesgos residuales documentados:** `FIND-1165` (sin retry HTTP `429`/`5xx` en `POST` — evaluar `Idempotency-Key`/opt-in `429`), `FIND-1163` (`snippets/` en `pkg/package.json` standalone), `FIND-1164` (test multi-chunk >8 KiB para `read_bounded_line`), `FIND-1169` (validar primera corrida CI Linux para `nightly-2026-10-01`, `msrv` native, `wasm-test` Node bloqueante, `osv` providers y `bench-smoke`), `FIND-1157` (strings runtime `v4` en `tools.rs:272` y `src/wal.rs:2284`), `FIND-1158` (deudas `.opencode/skills/progreso/SKILL.md` y `.opencode/rules/release-ci.md` en repo separado).
- **Gates heredados en rojo (ajenos a Batch 5):** `node dev-tools/check-harness-contract.mjs --root .` reporta `FAIL taskfile (H-08)` (`FASE-A`) y `FAIL task-tree (FIND-274)` (`docs/dev/tasks/FIND-1123.md`, aún abierta en `docs/dev/Backlog.md:170`). Además, `dev-tools/verify.ps1` pasó `fmt`/`check`/`clippy`/`audit` y falló únicamente en `cargo deny check advisories` (`bans ok, licenses ok, sources ok`) por `serde`/`serde_derive v1.0.229` yanked en crates.io dentro de `Cargo.lock` raíz (ajeno a Batch 5; no se mutó `Cargo.lock` raíz).
- **Defectos escapados post-cierre:** **0** (meta de Batch 4 cumplida).
- **Retrospectiva Start/Stop/Continue:** **Start** - correr `clippy --locked` real sobre crates standalone (no sustituir por `rustc --test` aislado) y exigir verificación de features opcionales (`prometheus`, `server,prometheus`, sin `prometheus`) antes del cierre de cada tarea. **Stop** - dejar `status: completed` en task files antes de aprobar P2-01 y escribir tests `include_str!` sin recortar `#[cfg(test)]`. **Continue** - auditar los 18 task files (hashes, headers, placeholders, pipes) y usar `git-commit-isolated.ps1` con `-ExpectPresent`/`-ExpectAbsent`. **Acción medible:** defectos escapados post-cierre por plan -> Batch 4: 2, Batch 5: **0**; objetivo Batch 6: **0** defectos escapados y **18/18** hashes registrados en `## Review` antes del commit de archivo (en Batch 5 los 12 faltantes se completaron en el cierre).

## Cierre post-Batch 5 — `FIND-1123` archivada y waiver histórico `FASE-A` (2026-12-26)

- **Decisión A2 del owner (2026-12-26):** auditar `FIND-1123` ejecutando sus 2 contratos efectivos (`--ignore-default-filter`) y no fabricar task file retroactivo para `FASE-A`.
- **`FIND-1123`:** verificada **3/3 passed** (`cargo nextest run --profile audit -p vantadb --test crash_injection --ignore-default-filter`, `26.195s`) y **2/2 passed** (`-E 'test(txn_crash)' --ignore-default-filter`, `14.880s`). Archivada de `docs/dev/tasks/FIND-1123.md` → `docs/dev/tasks/complete/FIND-1123.md` (entrada preexistente en `docs/dev/avance/activo/core-engine.md:3092`, sin duplicar), retirada de `docs/dev/Backlog.md` (`44` → `43` filas). Elimina `FAIL task-tree (FIND-274)` de `check-harness-contract.mjs`.
- **Waiver histórico `FASE-A` (`H-08`):** el owner autoriza mantener `FASE-A` como excepción histórica documentada en `node dev-tools/check-harness-contract.mjs --root .` sin crear un task file retroactivo.

## Archivo del plan `2026-12-21-batch-06-residuales-y-docs` (2026-12-26)

- **Cierre:** Campaign ID `8f4b2c1d-7e9a-4b63-a512-9d0f6e3c2a81` · 14 tareas (`FIND-1173`, `FIND-207`, `MEMG-22`, `MEMG-23`, `FIND-314`, `MGR-18`, `FIND-1172`, `H3-04`, `H3-03`, `MGR-15`, `MGR-20`, `FIND-1065`, `H3-06`, `H3-07`) -> **14/14 completadas** en 3 olas (`b49cdca69`, `682b8f99c`, cierre final de Wave 2). Plan archivado en `docs/dev/plans/archive/2026-12-21-batch-06-residuales-y-docs.md` (sin `.budget.json` asociado).
- **Commits por tarea (14/14):** `FIND-207` `d2a1e2508` · `FIND-314` `e3343f422` · `FIND-1173` `395c2e751` (`.opencode` `e33d388`) · `MGR-18` `7883d69ce` · `MEMG-23` `c8b3b9b63` · `MEMG-22` `c300a7be5` (drift `public-api.txt` aislado en `c8b5b720f`) · `FIND-1065` `5e212745d` · `H3-04` `d3d3e259e` (`.opencode` `c8f439b`) · `H3-03` `f33d60e51` (`.opencode` `7f72da7`) · `MGR-20` `b30e6e616` · `FIND-1172` `bef5d1002` · `MGR-15` `483e22393` (fix cruzado `md_import.rs` en `d3f275cc5`) · `H3-06` `ebcf068c8` (`.opencode` `7f098ef`) · `H3-07` `0bae36026` (`.opencode` `f849de5`).
- **Decisiones del owner aplicadas (`B6-A1..A4`, 2026-12-26):** **B6-A1** (`MEMG-22` Opción B: `pub property_sources: BTreeMap<String, String>` en `MemoryRecord` y `MemoryExportLine` + helpers `pub fn` + `__vanta_property_sources` reservado) · **B6-A2** (`FIND-1172`: `git rm --cached` en 27 `docs/.obsidian/*` y 2 `*.budget.json` preservados en disco + negaciones `*db/` y `/todo.md` para no romper links en clones limpios; `.agents/skills` junction intacta) · **B6-A3** (`H3-07`: migración de los 11 `.opencode/agents/vanta-*.md` de `permission:` V1 a `permissions:` V2 Ruleset + actualización *last-rule-wins* en `dev-tools/check-harness-contract.mjs`, paridad `11/11`) · **B6-A4** (waiver P2-01 `mode: "degraded"` para Adversarial `MEMG-22`/`MGR-15`; modo seguro sin exponer secretos en `FIND-1065` y sin usuarios beta inventados en `MGR-20`).
- **Defectos reales atajados antes de cerrar:** (1) `MEMG-22` R1 (`KeepExisting`/`Unchanged` mutaban `prev` y carecían de cotas → unión estrictamente `Store`-only + `validate_property_sources` 256/256/1024/no-`\0`); (2) `MEMG-22` `public-api.txt` drift pre-existente en `HEAD` (+69/-6 incl. `Value #[non_exhaustive]`) aislado en `c8b5b720f`; (3) `vanta-memory/src/seed/md_import.rs` HIGH detectado en `MGR-15` R1 (borraba `property_sources` en re-import MD → corregido y separado en `d3f275cc5`); (4) `H3-04` R1 (`R-MCP-3` duplicada de `server-mcp.md` `R-2`); (5) `H3-07` R1 (*last-rule-wins* en `subagentOf` y corte de fallback V1 sobre prosa).
- **Gates heredados y acciones `owner-gated`:** `node dev-tools/check-harness-contract.mjs --root .` queda en `16/17 ok` (único FAIL: `FASE-A` H-08 histórico dispensado por el owner en A2). Acciones externas pendientes del owner: rotar los 7 tokens activos de `.env.tokens` (`TOKEN-ROTATION.md`), corrida viva `--mem0-mode native` (`FIND-207`, USD 10–50 estimados), PostgreSQL + `pgvector` para benchmark real (`FIND-314`), usuarios piloto reales (`MGR-20`) y push a remoto (`develop` solo local).
- **Defectos escapados post-cierre:** **0** (serie Batch 4→5→6: `2 → 0 → 0`).
- **Retrospectiva Start/Stop/Continue:** **Start** - probar migraciones de schema de agentes (`opencode debug agents`) en 1 archivo con snapshot `before/after` antes de aplicar en lote, y acotar concurrencia cuando se acerquen límites de cuota (`429`). **Stop** - ejecutar `git rm --cached` ciego sobre archivos ignorados por accidente (`*db/`, `todo.md`) sin comprobar enlaces entrantes en clones limpios. **Continue** - aislar drift pre-existente (`public-api.txt`, `md_import.rs`) en commits separados, exigir P2-01 fresco/adversarial antes de cerrar y verificar hashes literales en los 14 task files. **Acción medible:** defectos escapados post-cierre **0/14**; hashes literales de 9 chars **14/14** verificados antes del commit de archivo; `Backlog.md` técnico reducido de `120` (2026-12-21) → **`29` filas abiertas** tras cerrar la serie de 6 planes.

## Archivo del plan `2026-12-26-final-v0.10.0-cierre` (2026-12-27)

- **Cierre:** **12/12 tareas completadas** en 4 waves (setup `128e1131f`, `2eed31b64`). Plan archivado en `docs/dev/plans/archive/2026-12-26-final-v0.10.0-cierre.md` (sin `.budget.json` asociado). Quedan **0 planes activos** en `docs/dev/plans/`.
- **Commits por tarea (12/12):**
  - Wave 0: `FIND-1182` `46d00664d` · `FIND-1183` `e71047d81` (`.opencode` `d98789a`) · `FIND-1119` `ea4d3a86a` · `FIND-1178` `a14bbe206` · `FIND-1181` `d4b5a6cc9` · `FIND-1180` `9d4f97ae8`
  - Wave 1: `MKT-19` `6aa4de09e` · `FIND-1177` `2db0b029d` · `DIST-18` `d0894a338` + `Cargo.lock` `8bc51e322`
  - Wave 2: `EGO-13` `ba9aac281` · `FIND-1176` `0400d0cc1`
  - Wave 3: `FIND-1179` `d15e74980`
- **Hitos clave cerrados:**
  - Bloqueante post-Batches 1–6 (`FIND-1182`: `kv_crypto.rs:1427`) y gate documental (`FIND-1183`: 3 gaps `MEMG-22` + espejo `10/10` hash-SAME) reparados; **`check-harness-contract.mjs` 17/17 OK** y **`check-closure.ps1 -All` `CLOSURE OK`** (`FASE-A` y `FIND-120` cerrados en `FIND-1119`).
  - Contradicción `PROXY-01` vs `DIST-18` eliminada; ciclo dev-dep `vantadb ↔ vantadb-code` roto; `vanta-proxy` y `vantadb-code` listos para publicación `v0.10.0` (`cargo package --no-verify` 4/4 OK).
  - Rendimiento y durabilidad: SCANN SQ8 p50 **`-31.4%`** (`FIND-1180`); `EGO-13` GC medido (`-50.7%` peak heap en 384d); purga online crash-safe de segmentos WAL rotados con sidecar `.purged` atómico, soporte `WalKey` v5 y pinning RAII de snapshots (`FIND-1176`); read-guard de `vstore` acortado por batch en HNSW con **`6.3×–8.8×` Insert Rate** en `mixed_rw/t4` y guardia `h.id == m.id` contra aliasing por compactación concurrente (`FIND-1179`).
- **Defectos reales atajados en reviews Adversarial R1 (antes del cierre):** `FIND-1176` (6 hallazgos: 1 Critical cross-shard/lexicográfico, 3 High sidecars/`WalKey`/`.purged` corrupto, 1 Medium `sync_parent_dir`/orden `ts`, 1 Low TOCTOU) → R2 `APPROVE`. `FIND-1179` (1 Medium aliasing `storage_offset` en compactación concurrente, 3 Low) → R2 `APPROVE`. `FIND-1183` (límites `validate_property_sources`) y `DIST-18` (retiro `PROXY-01`/`DIST-18`) → R2 `APPROVE`.
- **Defectos escapados post-cierre:** **0** (serie Batch 4→5→6→Final: `2 → 0 → 0 → 0`).
- **Backlog restante (`18` filas abiertas):** 100% `owner-gated`, externos o upstream post-1.0 (ninguna tarea de código/docs ejecutable in-repo pendiente).
- **Retrospectiva Start/Stop/Continue:** **Start** - usar `--lib` en feature flags cuyos tests viven solo en `lib` (`wal-shipping`) para evitar agotar disco en Windows con 100+ binarios de integración; incluir `cargo clean -p vantadb` preventivo cuando `C:` baje de 6 GB libres. **Stop** - confiar en `mtime` o comparación lexicográfica de nombres de archivo WAL entre shards/timestamps variables. **Continue** - reviews P2-01 Adversarial en ronda 2 formal hasta 0 hallazgos pendientes, commits aislados vía `git-commit-isolated.ps1` y gates finales completos antes de archivar. **Acción medible:** defectos escapados **0/12**; gates de harness/closure/docs **`17/17` / `CLOSURE OK` / `0 gaps`**.
