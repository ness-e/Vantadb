---
title: "Backlog History — Items Removed & Migrated"
kind: review
status: active
description: "71+ items removidos: ~25 originales + 6 P0 stale + 9 P1 resueltos + 24 P2 stale + 7 P3 stale + 10 P4 completados + 7 P9 completados + 11 P10 completados + 1 P7 completado + 24 crates de integración nunca implementados"
tags: [vantadb, backlog, history]
---

# Backlog History — Items Removed & Migrated

> Historial narrativo de los items que salieron del catálogo activo (`docs/dev/Backlog.md`): completados, removidos por stale, resueltos o cerrados WONTFIX. Este archivo documenta el *por qué*; el catálogo solo lista lo que queda por hacer.

## Items removidos totales

**71+ items removidos:** ~25 originales + 6 P0 stale + 9 P1 resueltos + 24 P2 stale + 7 P3 stale + 10 P4 completados + 7 P9 completados + 11 P10 completados + 1 P7 completado + 24 crates de integración nunca implementados.

## Por fase

### P0 — Release Blockers (7 removidos + 1 WONTFIX)

- `DEVOPS-10` — deferido
- `DEVOPS-12` — PyPI signing
- `DEVOPS-14` — ✅
- `NUEVO-09` — ✅
- `NUEVO-10` — ✅
- `DEVOPS-15` — ❌ **WONTFIX** (remover `cli, memmap2, fs2, sysinfo` rompe UX "it just works"; las 7 features mantienen experiencia completa)
- `META-001` — queda como único P0 activo en su momento

### P1 — Security & Critical (9 resueltos)

Todos los items P1 originales resueltos/deferidos en campañas anteriores.

### P2 — Quick Wins Técnicos (31 removidos)

`DRV-014` ✅, `DRV-028` ✅, `DRV-041` ✅, `VFY-006` ✅, `VFY-007` ✅, `REV-012` ✅, `DRV-136` ✅ + 24 stale items de la auditoría original.

> ⚠️ **Nota DRV-014:** el fix fue revertido por `cae92db3` — ver `docs/dev/architecture/adr/ADR-0051-wal-batch-tradeoff.md`. Tradeoff de performance posterior, no deuda pendiente.

### P3 — Test Coverage (14 removidos)

`DRV-013` ✅, `DRV-017` ✅, `DRV-061` ✅, `DRV-067` ✅, `DRV-073` ✅, `TEST-11` ✅, `TEST-12` ✅ + 7 stale de auditoría original.

### P4 — Engineering Health (10 completados)

`WEB-03` ✅, `WEB-04` ✅, `VFY-004` ✅, `VFY-011` ✅, `DRV-121` ✅, `DRV-122` ✅, `DRV-123` ✅, `DRV-130` ✅, `DRV-131` ✅, `DOC-20` ✅ — movidos a `docs/progreso/README.md`.

### P7 — WASM & Performance (5 removidos)

`NUEVO-11`/`NUEVO-12` (WASM IndexedDB + multi-tab coordinación — ✅ implementados), `NUEVO-14` (bundle 394KB gzip < 500KB — ✅ en WASM-04), `NUEVO-19` (`SourceDesign/` no existe), `BENCH-01` (solo mención en backlog, sin script ni dataset).

### P8 — Post-Launch & Enterprise (1 removido)

`NUEVO-20` (Dockerfile ya existe en raíz del repo — multi-stage, Rust 1.94).

### P9 — Old Docs Rescue (8 removidos a progreso)

`OLD-04` (OpenTelemetry), `OLD-07` (AutoHot/Cold tiering), `OLD-13` (Explainable ranking), `OLD-15` (Euclidean SIMD), `OLD-16` (WAL rotation 256MB), `OLD-17` (Migration guides), `OLD-18` (TEMPERATURE param), `OLD-22` (Arrow columnar export).

### P10 — Competitive Features (12 removidos a progreso)

`COMP-001` (SQ8/PQ), `COMP-002` (HNSW persist), `COMP-003` (in-filter), `COMP-004` (bitset), `COMP-005` (params), `COMP-006` (Edge Label Interning), `COMP-007` (inline u128), `COMP-010` (auto-embedding), `COMP-011` (CRUD tombstones), `COMP-015` (hybrid pipeline), `COMP-018` (Double-linked chains), `COMP-020` (RRF fusion), `COMP-030` (survival mode).

### P16 — Security gaps (1 removido como STALE)

- `AUD-036` — **STALE / falso positivo** (2026-08-13). El finding apuntaba a `src/schema.rs:255,263` (`let _ = std::fs::create_dir_all/remove_dir_all`), pero ambas líneas están dentro de `#[cfg(test)] mod tests` (setup/cleanup de test — idiomático ignorar). El código de producción (`read_from`, `write_to`, `load_or_create_schema`, `check_schema_compatibility`) propaga TODOS los errores fs con `map_err` + `?`, y todos los callers (`src/storage/engine/init.rs:259,266`, `src/migration.rs:342`, `src/cli_handlers/migrate.rs:167,181,206`) propagan con `?`. Sin fix aplicable. Evidencia grep en task file `.opencode/skills/campaign-executor/tasks/AUD-036.md`.

## Historial de verificación del catálogo

- **2026-07-27:** vanta-lead ejecutó 8 tareas de P5/P6/P8.
- **2026-07-28:** 5 sub-agentes explore validaron 69 items contra código real — ver `docs/audit-reports/backlog-validation-2026-07-28.md`.
- **2026-07-29:** 19 items INVESTIGACION agregados (INV-001 a INV-017) tras verificación de consolidación de 4 sub-agentes vs código real.

## Completados de `docs/dev/strategy/` (2026-08-05)

Verificación de los 5 documentos de `docs/dev/strategy/` (ROADMAP, GO_TO_MARKET, SHOW_HN_PREP, BLOG_SERIES_PLAN, REDDIT_POSTS) contra backlog + `docs/progreso/README.md` + git history. Items que strategy lista como tarea y **ya están completados** — registrados aquí porque no tenían fila activa en el backlog:

### Release & packaging (Fase 0 roadmap)

- `REL-01` — bump a v0.2.0 → **superado: repo en v0.5.0** (`vantadb-ts/package.json`, SHOW_HN_PREP). Commit `0b3b8353` (fase 4 release engineering).
- `REL-02` — publicar `vantadb-ts` en npm → **✅ completado** — commit explícito `cb9589db release(REL-02): publicar vantadb-ts en npm`; `vantadb@0.5.0` en package.json.
- `DEVOPS-05` — pipeline CI a PyPI para adapters → **✅ completado** — task file borrado `DEVOPS-05.md` + commits `2ac6b033`, `1e986b68`.

### Integraciones (GTM Tier 1-2)

- `INT-01` — LangChain adapter → **✅ completado** — task file borrado `INT-01.md`; adapter en `integrations/langchain-vantadb`.
- `INT-02` — LlamaIndex adapter → **✅ completado** — task file borrado `INT-02.md`.
- `INT-03→09` — 7 adapters Python puros (Mem0, CrewAI, DSPy, Haystack, Letta, OpenAI, Ollama) → **✅ completados** — commit `60c7b3e7`.
- `TSK-90` (CrewAI), `TSK-91` (DSPy) → **✅ completados** — commit `23a40320` (7 framework integration adapter crates).

### Web / Marketing / Legal

- `WEB-02` — corregir claims falsos del landing (50x→40x, SQL, auto-embeddings, cloud) → **✅ completado** — commit `e84e3c40 fix(web): correct landing page claims`; `vanta-data.ts` hoy muestra 2.80x/2.18x/2.14x.
- `MKT-13` — WASM demo funcional → **✅ completado** — `/demo` existe (`web/src/app/demo`) + commit `ee310422 feat(WEB-001): run real WASM in playground`.
- `MKT-17` — página de comparación competitiva → **✅ completado** — commit `e898b47b` (Fase 1 cierres).
- `LEG-01` — trademark → **✅ cerrado** — commit `e898b47b` (cierre en backlog-validation).

### SDK / Platform

- `TSK-61` — feature gates + build profiles → **✅ completado** — `docs/progreso/README.md:123` (✅).
- `TSK-68` — Python SDK latency <20ms / zero-copy NumPy → **✅ completado** — commit `0c1962b2 feat(python): zero-copy NumPy FFI via buffer protocol (TSK-68)`.
- `TSK-100` — Homebrew formula macOS → **✅ completado** — `Formula/vantadb.rb` existe + task file `DEVOPS-HOMEBREW.md` + `docs/progreso/README.md:1409`.
- `TSK-101` — ARM64 Linux wheels → **✅ completado** — `docs/progreso/README.md:1407` + `release-binaries-63.yml` (aarch64-apple-darwin).

### Enterprise / Governance (Q1-Q2 2027 GTM)

- `TSK-72` — AES-256 at-rest encryption → **✅ completado** — commit `b78a9b5a feat: Phase 5 complete — governance, encryption, WAL shipping, PITR`.
- `TSK-107b` — audit logging → **✅ completado** — task file archivado `tasks/complete/TSK-107b.md` + commit `cc095774`.
- `BIZ-02` — async WAL shipping → **✅ completado** — commit `b78a9b5a` (Phase 5, WAL shipping + PITR).
- `BIZ-03` — pricing page → **✅ completado** — commit `c73e8a4a docs: move BIZ-03, DOC-11 and DOC-12 to progress log`.

### Seguridad

- `SEC-13` — CSP + HSTS + nonce → **✅ completado** — task file borrado `SEC-13.md`; ARCHIVO_HISTORICO P1 lo lista cerrado.
- `SEC-14` — cargo-deny / licencias → **✅ RESUELTO** — `docs/progreso/README.md:2763` (`cargo deny check` pasa en CI).

### Engine / Engineering Health (roadmap Sem 5)

- `DRV-001` — split `search.rs` god file → **✅ completado** — task file archivado `tasks/complete/DRV-001.md`.
- `DRV-002` — `put_batch` duplica `put()` DRY → **✅ completado** — task file archivado `tasks/complete/DRV-002.md`.
- `DRV-003` — `purge_expired` O(n) index rebuilds → **✅ completado** — commit `d9e1caf9 perf(DRV-003): replace O(n) index rebuild with selective removal`.

### Nota — pendientes de strategy SIN evidencia de completado (no registrar como ✅)

`CLD-01/02/04` (cloud beta, pitch deck, case study), `OLD-001`, `VFY-008` (WAL fsync batching), `DRV-115` (MSVC linker), `DRV-117` (advisory ignores), `DRV-119` (ACID 0) — aparecen solo como **menciones** en ROADMAP/GO_TO_MARKET/backlog-guide; no hay task file, commit de fix, ni fila de progreso que demuestre completado. Siguen pendientes o sin trackear.

## Limpieza masiva 2026-08-07 (225 filas / 221 IDs eliminados de docs/dev/Backlog.md)

Accion: se eliminaron del catalogo activo todas las filas completadas (✅) — 225 filas, 221 IDs unicos — aplicando la politica nueva (completadas se eliminan del backlog, no se tachan). El registro de completado vive en docs/progreso/README.md; el por que de cada cierre quedo documentado en la propia fila del backlog antes de eliminarla (commits, fechas, ADRs).

IDs eliminados por area:

- **P0/P1 (Security & Critical):** DEVOPS-15, META-001, INV-001, INV-024, AUDIT-01..08.
- **P4 Engineering:** DEBT-01, TECH-01..08, INV-002..005, AUDIT-05..08.
- **AUDREP (P13):** AUDREP-01..62 (todos resueltos 2026-08-05..07, commits en las filas; incl. AUDREP-04), DEPS-01, NV-01, NV-04.
- **P10 (Competitive catalog):** COMP-006/008/009/010/012..019/021..029 — catalogado, decisiones registradas.
- **P9/P11 (Docs/GitHub):** OLD-02/03/08..12/14/16/19..21, GH-119/122/123/124/128/129/131/132/139..144.
- **Investigaciones:** INV-001..025 (reportes en docs/dev/research/), REC-*.
- **MKT/DISC/NUEVO/WEB/TSK:** campanas ya cerradas (MKT-03/04/05/10/14..17, NUEVO-*, TSK-103/104/106/107, WEB-001/18).
- **P12 DESKTOP base:** DESKTOP-02..11 (scaffold Tauri, conexiones, commands, frontend MVP, IQL, server wire, MCP spawn — ✅ 2026-08-06).
- **P14 REVIEW:** REVIEW-01/02/03/05 (cerrados).
- **Otros sin ubicacion por fase:** `GFI-01` (18 Good first issues creados en GitHub #118-#145), `SDK-02` (`similar_to_key()` ✅ 2026-07-31), `SDK-04` (`search_multi`/`search_all` ✅ 2026-07-31).

Nota de integridad: filas eliminadas sin entrada en docs/progreso/README.md (fases cerradas por blockquote P2/P3/P7, items reference-only) pasan al historico aqui; fuente canonica para re-auditar: docs/audit-reports/* + secciones por fase de este archivo.

## Archivado DESKTOP 2026-08-20 (10 tareas obsoletas por dirección P26 Vanta Studio)

Acción: se eliminaron del catálogo activo (docs/dev/Backlog.md Phase 12) las tareas del modelo "app multi-connection con 6 vías" que P26 Vanta Studio (Fases 0-4 ✅, completada 2026-08-20) reemplazó por un modelo de **transporte pluggable** (nativa embebida / HTTP `/api/v2/*` / WASM-OPFS standalone). `ConnectionSelector.tsx` ya había sido eliminado deliberadamente en ADMIN-03 (commit `847ab080`). El header del Phase 12 y las filas re-scopeadas (DESKTOP-23/26/27) + priorizadas (24/25) documentan el estado nuevo.

IDs archivados y por qué:

- **DESKTOP-12/13/14 (cliente rmcp / McpConnection / UI MCP)** — obsoletas: el motor está embebido (`vantadb` path `../..` en `desktop/src-tauri/Cargo.toml`); conectar la UI vía MCP stdio duplicaría la misma DB (regla 1-escritor por path → `VantaError::Lock`). `McpSpawn` (DESKTOP-11) ya existe solo como sidecar del server, no como vía UI.
- **DESKTOP-15/16/17/18 (drivers/connections Node + Python)** — obsoletas: ya deferidas en scoping 2026-08-05 (valor marginal, empaquetado frágil); F4 WASM/OPFS las supera como vía alternativa; Tauri no puede `require()` napi.
- **DESKTOP-19 (ConnectionManager completo: path_holders, capability gate, routing por id)** — obsoleta parcial: `ConnectionManager` ya existe (DESKTOP-06: registry HashMap + active_id + 14 métodos, commit `9d2d5319`); el lock de path ya lo da `NativeConnection` (DESKTOP-05 → `VantaError::Lock`); el resto era dead weight sin UI multi-connection.
- **DESKTOP-21 (UI multi-connection)** — obsoleta: contradice ADMIN-03 (`ConnectionSelector.tsx` eliminado, commit `847ab080`); el Studio es single-connection con transporte pluggable.
- **DESKTOP-22 (Eventos Tauri streaming)** — obsoleta: progreso de import ya cubierto por F2 (ImportDrop); SSE quedó "sin asignar" en la DEFER table del plan F4 (`docs/dev/plans/archive/2026-08-19-vanta-studio-fase4.md`).

Re-scopeadas (siguen en catálogo, alcance ajustado al modelo Studio):

- **DESKTOP-23** → persistencia de preferencias UI (tema/layout/lentes/filtros), no "vías guardadas".
- **DESKTOP-26** → tests frontend del Studio (vitest, hoy no configurado); Rust ya tiene tests.
- **DESKTOP-27** → docs + ADR del modelo real (transporte pluggable; ADR-0026/027/028 ya existen), no multi-connection 6 vías.

Priorizadas:

- **DESKTOP-24** (empaquetado NSIS/MSI) y **DESKTOP-25** (CI GitHub Actions desktop) → quedan como pendientes 🟡 del desktop, para ejecutar cuando se abra el plan de packaging.

Sin eliminar del catálogo: DESKTOP-20 ✅ (shutdown_all, `45f8bed8`), ADMIN-01..09 ✅ (consola admin), DESKTOP-02..11 ✅ (migrados a docs/progreso/README.md en la limpieza 2026-08-07).

---

## Gran limpieza 2026-08-25 (auditoría backlog + research huérfanas)

> **Origen:** auditoría completa del backlog (sub-agente vanta-research + verificación lead) tras crear P38.
> **Resultado:** backlog de 999 → 546 líneas. 84 tareas realmente activas (reconteo GOV-C7).
> **Nota:** sesión paralela del mismo día (batches 2026-08-25) ya había removido 31 filas y cerrado MCP-24; esta pasada fue complementaria.

### Completadas removidas (96 IDs, filas fuente sincronizadas con los DONE de la sesión P35)

- **P0/P1:** RELEASE-01..03, SEC-01
- **P12/ADMIN:** DESKTOP-20, ADMIN-01..09
- **P15:** ERR-010, ERR-021, ERR-022, ERR-035, ERR-037
- **Hallazgos:** REVIEW-07 (dup de BND-06), REVIEW-08 (`ff9b2933`), REVIEW-11 (`bf474822`), REVIEW-15 (`57090e0e`), REVIEW-16 (SKIP), REVIEW-19, REVIEW-20 (SKIP)
- **P17/P18/P19:** TSYS-12, TIR-01/02/04/05/06/07/08 (decisiones registradas; follow-ups vivos → RES-10 en P38), R4 (decidido no hacer)
- **P22/P25/P26 MCP:** MCP-01..15, T15, MCP-16..23, MCP-25/26/28/29, MCP-31/32
- **P26 Vanta Studio:** VS-00..11, VS-CORE-01..07 (sección completa ejecutada Fases 0-4)
- **GOV/P32/P33/P34/P36:** BND-01/02/06, GOV-TK6, MOD-02 (`db8b26b7`), MOD-06, MOD-08+09 (`5aa42007`), MOD-16, MOD-19 (`dc65c242`), FIND-04 (`9de39702`), FIND-06, FIND-27 (`447a07d7`), FIND-28 (`2d9fa75f`), UX-01+UX-05 (`6260938e`), UX-18 (Wontfix), AGT-05

### Secciones no-tarea colapsadas/migradas

- Header: blockquotes históricos de syncs comprimidos a puntero al historial
- Fases cerradas colapsadas a tumbas: Phase 0/1/4/7/10/11/12/13, P15, P20, P29-P31
- P35 (registro de sesión batch 2026-08-24): eliminada del catálogo — el contenido vivo (REVIEW-10/12, hallazgos) vive en "Hallazgos pendientes de reportes"; el log de sesión vive aquí y en `docs/dev/plans/archive/2026-08-24-batch-review-mod-find.md`
- Bloque `=== RECITATION DESKTOP-24 ===` eliminado (estado de sesión, no tarea)
- GOV-TK1/TK9: filas partidas por escape corrupto reparadas
- Duplicado AUD-043 ≡ FIND-30: resuelto por sesión paralela (FIND-30 removida como done; AUD-043 re-derivada pendiente desde audit-full-20260825)

### Convención

Filas completadas NO viven más en el Backlog: se eliminan al completar y su registro va aquí (o a docs/dev/avance/<dominio>.md). Ver progreso SKILL.md Trigger 1 y AGENTS.md "Progreso Skill".

## Limpieza DAUD 2026-08-26 (DESKTOP-QW5, H-13)

> **Origen:** `2026-08-25-research-desktop-quickwins` Wave1 Task5 (DESKTOP-QW5). **Motivo:** filas DAUD-01..09 en P37 marcadas ✅ Hecho/Cerrada pero aún presentes en `docs/dev/Backlog.md` como stale — fixes ya aplicados en commits `3c53d8b2`, `480935a7`, `b865c625`; DAUD-02 resuelta por `ad0f34b1` (DESKTOP-QW4); DAUD-08 stash `06aa1a86` consumida por `b865c625` (actual stash `2fc26b26`).
> **Acción:** eliminadas 9 filas `| \`DAUD-01..09\`` de `docs/dev/Backlog.md` P37 + colapso P37 a `0 — ✅ 9/9 ejecutadas` (Exec Summary 118→109 activas, `last_reviewed` 2026-08-26). Registro de dominio en `docs/dev/avance/activo/desktop.md` §P37 + este historial. Plan quickwins Wave1 5/5.

| ID | Destino | Commit/evidencia |
|---|---|---|
| `DAUD-01` | `desktop/e2e/daud01-temas.spec.ts` + `flujo-critico.spec.ts` guard E2E-VISUAL | `480935a7` |
| `DAUD-02` | `desktop/src/components/layout/WorkspaceShell.tsx:295` `filterActive` | `ad0f34b1` (QW4) |
| `DAUD-03` | `desktop/src/App.css:53-59` press-effect scopeado | `3c53d8b2` |
| `DAUD-04` | `desktop/src/index.css` body consolidado | `3c53d8b2` |
| `DAUD-05` | `desktop/src/index.css` dead utilities borradas | `3c53d8b2` |
| `DAUD-06` | `desktop/src/components/layout/WorkspaceShell.tsx` Pencil + `Mark.tsx` neon | `b865c625` |
| `DAUD-07` | `desktop/DESIGN_DECISIONS.md` §5 convención iconos | `3c53d8b2` |
| `DAUD-08` | `git stash` `06aa1a86` → consumido por `b865c625` (no dropeo manual) | `b865c625` |
| `DAUD-09` | D1-D11 commit agrupado | `3c53d8b2` + `b865c625` |

### MOD-41..45 (derivados del review providers 2026-08-23 - nunca ejecutados)

> **Fecha de archivo:** 2026-08-25 · **Origen:** INV-providers-01 H-13 (perdida de trazabilidad detectada).
> Las filas MOD-41..45 derivadas de `docs/dev/reviews/modulos/providers.md` (fase P32) desaparecieron
> del Backlog sin registro aqui ni en avance/ (grep 0 resultados en ambos arboles al 2026-08-25).
> Estado: **SUPERADAS** por la investigacion INV-providers-01 (`docs/dev/reviews/research-providers-20260825.md`),
> que re-cubro su contenido con evidencia fresca:
>
> | Vieja | Contenido | Nueva fila |
> |---|---|---|
> | MOD-41 | Tests rotos (P1/P2) | PROV-02 (Backlog P45) |
> | MOD-42 | Sin distribucion PyPI (P4) | PROV-12 (decision HITL 2026-08-25: publicar wheels) |
> | MOD-43 | Duplicacion ~85% (P6) | PROV-05 |
> | MOD-44 | Stubs .pyi stale (P3) | PROV-03 |
> | MOD-45 | Nits unwrap/README/importorskip (P7-P9) | PROV-06/07/08/09 |

### P43 Research web quickwins 2026-08-27 (INV-web-01)

> **Origen:** `docs/dev/plans/2026-08-25-research-web-quickwins.md` Wave1 Task2 (WEB-04).

| ID | Destino | Commit/evidencia |
|---|---|---|
| `WEB-04` | `docs/dev/avance/activo/web-frontend.md` §WEB-04 + task file `.opencode/skills/campaign-executor/tasks/WEB-04.md` | Build exit 0 verificado + 5 layouts español consistente (grep manual) |

### FIND-37 — dispatcher híbrido sparse unwrap (2026-08-27)

> **Origen:** `codegraph-20260827-143245` Fase 9, plan `2026-08-27-backlog-pipeline` Task 1 (Wave 0). Gap verificado: 6 unwraps en `src/sdk/search/mod.rs:207,240,265,315,346,369` + 3 en `debug_ops.rs:288,335,374` — `has_sparse` bool garantizaba Some en teoría pero violaba `clippy::unwrap_used` y era panickable en prod si request sin sparse llegaba a hybrid.

| ID | Destino | Commit/evidencia |
|---|---|---|
| `FIND-37` | `docs/dev/avance/activo/core-engine.md` §FIND-37 + task file `.opencode/skills/campaign-executor/tasks/FIND-37.md` | Commit `bd7c2691` `fix(search): FIND-37 eliminate query_sparse.unwrap panics` — 2 files `src/sdk/search/mod.rs` + `debug_ops.rs` (32+32 lines), `rg query_sparse.*unwrap` → 0, `cargo check` ✅, `nextest -E 'test(search)'` 157 passed, fmt/clippy hook ✅ |

### PY-01 — Paridad graph_bfs_filtered en Python binding (2026-08-28)

> **Origen:** `docs/dev/Backlog.md` línea 404 — task `PY-01` en plan `docs/dev/plans/2026-08-28-backlog-triage.md` (Task 8).

| ID | Destino | Commit/evidencia |
|---|---|---|
| `PY-01` | `docs/dev/avance/activo/bindings.md` §PY-01 + task file `.opencode/skills/campaign-executor/tasks/PY-01.md` | Commit `60ee7140` `feat: PY-01 — paridad graph_bfs_filtered en Python binding` — 5 files: `vantadb-python/src/lib.rs` (+flat method + GraphClient forward), `vantadb-python/vantadb_py/vantadb_py.pyi` (type stubs), `vantadb-python/tests/test_subclients.py` (test_graph_bfs_filtered_identity), `docs/api/PYTHON_SDK.md` (documentación), `.opencode/skills/campaign-executor/tasks/PY-01.md` (task file) |
| `FIND-34` | `docs/dev/avance/activo/core-engine.md` §FIND-34 + task file `.opencode/skills/campaign-executor/tasks/FIND-34.md` | `fix: FIND-34 — WAL writer DAG justification + recovery/quarantine edge tests` — `src/wal.rs` doc DAG 15L + 2 tests (mid-file scan-forward + quarantine rotation), `cargo nextest -E test(wal)` 62/62 ✅, `rg` 1 def c/u, `codegraph_explore` justificado como falso positivo Leiden (no SCC) |
| `FIND-35` | `docs/dev/avance/activo/core-engine.md` §FIND-35 + task file `.opencode/skills/campaign-executor/tasks/FIND-35.md` | `fix: FIND-35 — StorageEngine get/prefetch intentional SCC justification + PrefetchGuard doc` — `src/storage/engine/get.rs` header `//!` 18L SCC single-level bounded `PrefetchGuard` thread_local RAII + `test_get_prefetch_does_not_recurse_forever` 8/8 prefetch/get_cache (regex 10/10), `rg PrefetchGuard` 5 hits, `cargo check/clippy/fmt` ✅, `codegraph_explore` SCC justificado (no bug) |
| `FIND-36` | `docs/dev/avance/activo/core-engine.md` §FIND-36 + task file `.opencode/skills/campaign-executor/tasks/FIND-36.md` | `fix: FIND-36 — Cross-crate NativeConnection↔RocksDbBackend frontier doc (false-positive Leiden, DAG justified)` — `src/backends/rocksdb_backend.rs:1-22` + `desktop/src-tauri/src/connections/native.rs:1-20` headers DAG + falso positivo Leiden (name collision get/put/delete + clustering), `cargo check -p vantadb --all-targets` 0.65s ✅ + `--all-features` 37.55s ✅, `cargo clippy --all-features -D warnings` 0 ✅, `rg` 0 use-imports cruzados, `cargo check` 0 cycles, isolated workspaces `desktop/src-tauri` members ["."] |

## Obsoletas 2026-09-03 — veredicto tras verificación code+commits (campaña alta-prioridad)

- **RES-02** (Separar binario `chaos_failpoints` + crear `crash_kill_recovery.rs`) — 🗑️ OBSOLETA, objetivo ya cumplido bajo otro nombre: `chaos_integrity` ya es binario `[[test]]` separado con `required-features=["failpoints"]` y aislamiento en `.config/nextest.toml` (perfil default-filter `test(chaos_integrity_failpoints)` L101 + exclusión del paralelo audit L54); el kill real a mitad de escritura existe en `tests/storage/crash_injection.rs` (SIGKILL/TerminateProcess + loop de 50 recuperaciones cold-start, commit 37f49d08 AUD-02).
- **RES-08** (Benchmark delete-masivo antes de rediseñar DashMap sweep) — 🗑️ OBSOLETA: el rediseño ya está implementado, `delete.rs:102,212` llama `edge_index.remove_all_for_node(id)` (borrado O(1) por nodo; el full-shard sweep ya no existe en el camino de delete). H4 original era "documentar, no fixear" y terminó fixeado (FND-02: "los 2 fixes REDUCEN deuda"). No queda decisión que medir.

Re-escaladas en el propio Backlog (misma fecha): RES-09 (fila WAL a fsync-batching; ingestion.rs ya cubre async-ingest de nodos), RES-12 (~20 componentes → 4-5 archivos reales con <button> h-7/h-9), RES-15 (B institucionalizada via research-decide.md→wontfix.md; queda solo C, cruzar con GOV-TK5). DEC-02 → ⏸️ ICEBOX (0 consumidores de billing; gate PRX-03/Pro).

## Purgadas 2026-09-03 (Paso 0 del plan 2026-09-03-quality-gtm-wave)

- **FIND-22** (formalizar exclusiones fast gate en CI_POLICY) — cerrada en 3b1b820b (docs(ci) FIND-22, plan vanta-next-wave) pero la fila quedo stale en L219.
- **PY-02** (benchmarks reproducibles SDK Python) — obsoleta: `docs/user/operations/BENCHMARKS.md` \u00a72 `SDK Operations Performance (Python Wrapper)` + \u00a76 `search_batch` con comando reproducible (`benchmarks/vantadb_local_bench.py`); contrato ya satisfecho.
- **FIND-51** (sub-split handlers.rs) — premature por su propio contrato: disparador `>2500L` no alcanzado (hoy 1469L post-REVIEW-10). Umbral documentado en la fila; reabrir al cruzarlo.

## Stale SKIP 2026-09-07 (Paso 0 plan 2026-09-07-backlog-triage — ya implementados, 0 código)

- **MOD-22** (tipos grafo ficticios) — SKIP: `GraphBfsResult = bigint[]` + nota breaking ya en `vantadb-ts/src/types.ts:237`; grep `as GraphBfsResult` 0 hits.
- **MOD-23** (`_native` solo sync) — SKIP: `_native` ya async+await con wrap (`vantadb-ts/src/native.ts:154-163`, comentario TS-02).

## Stale SKIP 2026-09-07 Wave1 (plan 2026-09-07-backlog-triage — ya implementados, 0 código)

- **UX-02** (grid no navegable) — SKIP: `onKeyDown`+`tabIndex`+`aria-selected` ya en `desktop/src/components/DataExplorer.tsx:924-926`.
- **UX-03** (focus trap) — SKIP: `useModalFocus` conectado en `ImportPaste.tsx:77` e `ImportDrop.tsx:79`.
- **UX-07** (tabs ARIA) — ya resuelto (verificado Wave0: `role=tablist/tab/tabpanel` + roving tabindex `MemoryLens.tsx:456-486`); fila removida en próxima sync.

## Stale SKIP 2026-09-07 Wave2 (plan 2026-09-07-backlog-triage — verificado, 0 código)

- **WEB-03** (assets gato faltantes) — SKIP: `web/public/assets/mascota_gato.png` y `avatar_gato.png` ✅ EXISTEN (`Test-Path` True ×2); 4 refs válidas, 0 fallbacks rotos.
- **SRV-01** (rotación audit log) — SKIP: `AuditLogger::with_rotation` + defaults 10MiB/5 ya en `src/audit.rs:15-17,121-204`; `init_audit` con rotación (`src/sdk/builder.rs:291-295`).
- **WSM-11** (metadata descartada) — SKIP: `record_metadata_drop(1)` + comentario WSM-11 (`vantadb-wasm/src/lib.rs:2355-2363`).
- **UX-14** (PersonaPanel traga errores) — SKIP: `.catch(onError(vantaErrorMessage))` + comentario UX-14 (`MemoryLens.tsx:173-175`).

## GAP-MUERTO 2026-09-08 (plan 2026-09-07-cleanup-gates — verificado, 0 código)

- **GOV-TK2** (binario MCP expone 15 vs 33 tools) — GAP MUERTO: binario expone
  79 tools en perfil Full (49 base + 30 extendidas por merge explícito
  `tools.rs:1003-1022`) == skill "Available MCP Tools (79)". Fila stale en
  ambos lados. Sin fix, sin commit de código (task file `docs/dev/tasks/GOV-TK2.md`).

## Stale SKIP 2026-09-07 followup (plan 2026-09-07-followup-bench-a11y — verificado, 0 código)

- **UX-17** (grid no refresca) — SKIP: `onRefresh?.()` en `IngestForm.tsx:65` + wiring `WorkspaceShell.tsx:945,955` + `key={gridKey}`.
- **UX-13** (banner audit) — SKIP: texto redactado + `<details>` técnico (`ActivityPanel.tsx:149-170`).
- **MOD-05** (deprecar InMemoryEngine) — SKIP: `rg InMemoryEngine src/` → 0 hits, clase ya eliminada.
- **FIND-47** (dispatcher complejidad 295) — SKIP: el propio reporte declara "no hotspot algorítmico"; sin evidencia de problema.

## Auditoría backlog fila por fila 2026-09-14 (lead, validado en código)

- **AUD-042** (tantivy/lru allowlist) - ✅ RESUELTO: allowlist RUSTSEC-2026-0253 removida 2026-09-11 (AST-007, `deny.toml`), `lru = "0.18"` directo en `Cargo.toml`. El bloqueo upstream desapareció por el camino del bypass, no del bump.
- **REVIEW-10** (god-file `cli_server.rs`) - ✅ RESUELTO: el archivo mide 721 bytes; el server vive en `src/server/` (bootstrap, router, handlers, middleware, jwt, telemetry...). El split ya ocurrió.
- **TBH-01** (verify_datasets + gate) - ✅ completado 2026-08-31 (commit `0e67f354`).
- **FIND-26** (wal_archiver/PITR remove) - ✅ resuelta 2026-08-25 (remove + ADR-0014 superseded).
- **ISSUE-TS-001** (TS SDK `unreachable!`) - ✅ resuelto-stale 2026-09-10 (0 matches + vitest 280/280, cero código).

- **FIND-89** (consolidar `env::var` en `Config`) - ✅ completado 2026-09-14 por sesión paralela (commits `1ca57649`/`3a0e42d7`/`4cdc1970`/`c4ddb217`, BREAKING: vars `VANTA_*` → `VANTADB_*`; excepciones: test `llm.rs`, `ENV_REPORTED_VERSION`, `OTEL_*`). Fila removida del catálogo en auditoría backlog misma fecha.

- **EXE-08** (Utopia a futuro) - ✅ completado 2026-09-14 en auditoría: DoD era "fila FUT-15 creada o registro equivalente" y FUT-15 ya existe en P24 con triggers. Fila removida del catálogo.

## SKIP campaña FIND 2026-09-15 (plan 2026-09-15-find-correcciones, Gate P owner)

- **FIND-76** (gap `jwt_secret` + link `HTTP_API.md:600`) — ❌ SKIP verificado stale 2026-09-15: `validate-docs-coverage.ps1` EXIT 0 (0 gaps), `CONFIGURATION.md:45` documenta `jwt_secret`, link `HTTP_API.md:600` → `.opencode/references/research-modules.md` existe. Ambos sub-items resueltos; owner aprobó SKIP en Gate P. Fila removida sin completar.

## Migración de formato de backlogs + limpieza (2026-09-30)

- **Filas completadas eliminadas** de los 4 backlogs (campaña F0–F6 + previas) — registro de completado en `docs/dev/avance/` por dominio: FIND-96/97/99 · EMB-10..20 · FIND-123 · FIND-134..146 · FIND-154 · FIND-160..163 (tabla FIND); MGR-10/12/13/19 · EXE-01/02 · VER-01..09 · SCH-01..08 · ICP-01..03 · DEF-01..08 · WIRE-01..10 · EST-09 · C-08 · H3-01 · FUT-01/09/11 · BIZ-08.
- **Secciones cerradas comprimidas a notas de cierre:** P14 · P17–P19 · P21–P22 · P26–P27 · P32 · P36–P37 · P39–P40/P44/P47 · Phase 48 + P48 CIERRE · P51/P52/P54/P55/P56/P57.
- **Detalle de la migración:** `docs/dev/avance/activo/operaciones.md` §Migración de formato de backlogs + `.opencode/references/backlog-format.md`.

## Verificación de realidad (2026-10-01)

- **Filas cerradas** (verificadas completadas/implementadas): `DX-11` · `FIND-138` · `FIND-170` · `FIND-171` · `UX-08` · `UX-11` · `SHOW-03` · `HIG-02`. Detalle: `docs/dev/avance/activo/operaciones.md` §Verificación de realidad del backlog.

## Cierres pre-release 0.8.0 (2026-10-01)

- **FIND-176** (wizard `ORT_DYLIB_PATH` al directorio) - ✅ cerrado 2026-10-01: fix 4 sitios + test de regresión 8 PASS (commit `3ae64a7d`).
- **FIND-190** (overwrite Cold invisible a get/list) - ✅ cerrado 2026-10-01: invalidación de cache en write path + tests RED→GREEN; review P2-01 APPROVE (commit `06496a9a`); derivadas: FIND-222 (race prefetch), FIND-223 (dream promote).
- **FIND-172** (MD028 preexistente en README_ES) - ✅ cerrado 2026-10-01: callouts `[!NOTE]` fusionados (fix aplicado durante el grupo A del README); markdownlint limpio.
- **RES-17** (investigación: instalador interactivo personalizado; ex `INV-installer-01`) - ✅ entregada 2026-10-01: `docs/dev/research/installer-personalizado/RESEARCH.md` (31 URLs verificadas; roadmap F1-F4); alimenta DX-12.

## Verificacion contra HEAD (2026-10-18, 12 lotes de sub-agentes read-only)

Filas retiradas **sin completar** porque ya no aplican (obsoletas o superadas). Las filas **completadas** de esta misma verificacion quedaron registradas en docs/dev/avance/activo/* y NO aparecen aqui.

- **FIND-196** (Claim de repo-map superseded) - obsoleto: La spec + slice v0 se entregaron bajo MGR-22; el residual v1 vive en FIND-299 (`docs/dev/research/mgr-22-repo-map.md:129`). Fila removida del catalogo.
- **FIND-275** (Typecheck del desktop Electron) - obsoleto: Desktop congelado el 2026-10-16 (`feature-freez/README.md:10`, commit `6c809f11`): sin fixes ni jobs CI previstos. Fila removida del catalogo.
- **FIND-276** (Auditoria del patron Reveal en web/) - obsoleto: `web/` fue extraido a `ness-e/Vantadb-web` (commit `82317140`); el componente vive en el repo externo. Fila removida del catalogo.
- **STU-02** (react-querybuilder en Vanta Studio) - obsoleto: Desktop congelado; la ruta `desktop/src/components/` ya no existe (la dependencia vive en `feature-freez/desktop/package.json:34`). Fila removida del catalogo.
- **UX-06** (Legibilidad de la lente de indices) - obsoleto: Desktop congelado (`feature-freez/README.md:10`); el residual persiste en la copia congelada y no hay trabajo previsto. Fila removida del catalogo.
- **UX-09** (ConfirmDiscard unificado) - obsoleto: Desktop congelado (`feature-freez/README.md:10`); el residual persiste en la copia congelada. Fila removida del catalogo.
- **UX-10** (Toggle de visibilidad de columnas) - obsoleto: Desktop congelado (`feature-freez/README.md:10`); el residual persiste en la copia congelada. Fila removida del catalogo.
- **UX-12** (Jerarquia del bloque RESUMEN) - obsoleto: Desktop congelado (`feature-freez/README.md:10`); el residual persiste en la copia congelada. Fila removida del catalogo.
- **UX-15** (Microcopy EN en DataExplorer) - obsoleto: Desktop congelado (`feature-freez/README.md:10`); el residual persiste en la copia congelada. Fila removida del catalogo.

## Barrido de marcas "re-verificado" contra HEAD (2026-11-27, FIND-811)

Filas retiradas **sin completar** porque su afirmacion no se sostiene leyendo HEAD (no porque el trabajo este hecho). Las 8 filas del mismo barrido que siguen vivas quedaron en el catalogo con su campo `Medición:` y la cita de linea corregida.

- **FIND-271** (CRASH_MODEL.md:75 stale) - refutada: el path citado **nunca existio**. `git cat-file -e HEAD:docs/dev/architecture/CRASH_MODEL.md` → exit 128, y tambien falla en `b7b2b4c04` (2026-10-04, el commit del dia en que se escribio la fila). El texto real (`docs/dev/wasm/CRASH_MODEL.md:75`) ya decia "no WAL, no atomicity on OPFS writes" ese mismo dia: no habia referencia stale que corregir. Fila removida del catalogo.
- **FIND-282** (governance.source sin consumidor) - refutada: `RecallGovernance::source` (`vanta-memory/src/core/hooks/auto_recall.rs:101`) se invoca en 4 sitios (`:479`, `:537`, `:549`, `:564`) y el resumen viaja en `RecallResult.governance` (`:246`). Introducido por `b312482da` (VER-04, 2026-09-29): **6 dias antes** de que la fila se escribiera. Fila removida del catalogo.

## Cierre del barrido de marcas "verificado <fecha>" (2026-11-27, FIND-818)

Cuatro lotes midieron **37 filas** contra HEAD: **27 VIVA** (8 de ellas con la cita de línea o el path corregido), **7 CAMBIADA** (contrato reescrito) y **3 refutadas y retiradas**. El censo final quedó a **0 celdas con marca fechada sin evidencia in-cell**, medido con los predicados del gate por celda sobre las 390 filas de tabla del catálogo (490 líneas con pipe, 100 de ellas separadores).

- **FIND-271** y **FIND-282** - retiradas en el primer lote (2026-11-27, FIND-811): el path citado no existio nunca / el productor existia 6 dias antes de la marca. Detalle en la seccion anterior.
- **FIND-477** (comentario de `release-plz.toml` cita rutas upstream inexistentes) - **refutada**: las dos rutas existen hoy. `crates/release_plz_core/src/version.rs` contiene el mapping literal (`matches!(diff.semver_check, SemverCheck::Incompatible(_))` -> `VersionIncrement::breaking(self)`) y `crates/next_version/src/version_increment.rs` existe dentro del mismo repo con `pub fn breaking` -> `Minor` para 0.x (leidos 2026-11-27 de `raw.githubusercontent.com/release-plz/release-plz/main`). El comentario bajo sospecha es correcto y no habia nada que arreglar. Fila removida del catalogo.
- **FIND-818** (fila de teardown del barrido) - completada: 4 lotes, censo a 0. Se retira la fila porque ya no hay marcas sin barrer y el gate `reverify (FIND-811)` impide que una marca nueva nazca sin comando. El barrido completo, los tres modos de fallo con un ejemplo medido de cada uno y la deuda residual viven en `docs/dev/tasks/FIND-818.md`.
- **Sin retiradas en los lotes 2-3** (`2026-10-18`:10 · `2026-11-22`:11): lo que estaba mal en esas 21 filas eran las **citas**, no las filas. Los tres casos instructivos: `EGO-07` citaba `memory.rs:733`, que nunca fue `put_one` (esta en `:971` desde antes de la marca); `EGO-15` citaba `seed.rs:25`, movido a `:31` dos dias antes; y `EGO-08` "citaba un plan inexistente" que **si existio** (`2026-10-08-ego-feedback-0.9.0.md`, alta `16fe0c0b0`, baja `4e831d3e1`) — ausencia en `HEAD` no es inexistencia.



## Lote de correcciones del Backlog (2026-12-04)

- **FIND-486** (comentario obsoleto sobre `LocalOnnxProvider::new` en el app de desktop) - **retirada**: citaba `feature-freez/desktop/src-tauri/.../embed.rs` y el directorio `feature-freez/` **no existe en HEAD** (verificado con `Test-Path feature-freez` -> False). El defecto desaparecio con el de-bloat del worktree de escritorio; no habia comentario que corregir. Retirada en la Wave 0 del plan `2026-12-04-correcciones-lote.md`.
- **FIND-950** - **refutada** (2026-12-04): `git log -S'update-homebrew-formula' -- Formula/README.md` no devuelve ningun commit - la mencion al script borrado **nunca existio** en ese fichero, ni en `4912a2d95` (el commit que lo borro), donde `:40` ya decia 'verify and update the SHA256 checksums in `vantadb.rb`'. El procedimiento real esta en `Formula/vantadb.rb:8-11` (bucle `curl` de los 4 sidecars) y en `packaging/homebrew/vantadb.rb:8-16`, que nombra el script borrado **para decir que ya no existe**. Ningun documento remite a un fichero inexistente.

- **FIND-486** retirada previa (premisa muerta) y **FIND-950** refutada; ambas cerradas en la Wave 0 del plan `2026-12-04-correcciones-lote.md`.

- `FIND-1089` (2026-12-08): duplicado de `FIND-1073` (watcher en vivo) - retirada por consolidación, sin trabajo propio; contenido fusionado en la fila canónica.
