---
title: "Plan de ejecución: Batch 4/6 — bindings, proxy y durabilidad"
kind: plan
status: completed
description: "Cuarto lote (18 tareas) del plan-batch: paridad de bindings (FIND-1136/37/38/39/40/41/42/43), vanta-proxy (FIND-1144/45/46), CI/bench (FIND-1147/48), docs (FIND-1149), Fjall/durabilidad (FIND-1150/52), sync_ext (FIND-1151) y god files (FIND-1153). Paso 0 verificado por subagente read-only por tarea."
---

# Plan de Ejecución: Batch 4/6 — bindings, proxy y durabilidad

> **Campaign ID:** 7485c8a6-e3f3-4a56-a00a-413d816d099f
> **Inicio:** 2026-12-21
> **Estado:** ✅ COMPLETED (18/18 — 2026-12-25)
> **Post-cierre (2026-12-25):** hotfix `589c10410` (visibilidad `is_pending_restore_tmp` bajo `encryption`) + 4 fixes de riesgos vivos (`1b2e0f906` SSE tail > 4 MiB, `5d9653fa6` recovery Fjall swap state, `8757b96d3` ciclo `sdk <-> executor`, `6ec8f40a8` Prometheus live + test RocksDB) + avance `891d27636`; fix externo `cca6f3fcc` (`FIND-1140` pipe en tabla).
> **Fuente:** `docs/dev/Backlog.md` (113 pendientes) → lote del usuario en esta sesión
> **Regla del lote:** `todas se ejecutan` (sobre las seleccionadas) — **Fuente del lote:** `usuario`
> **Exclusiones del usuario (2026-12-21):** «excluir las bloqueadas y las que no sean de codigo» → fuera del batch: `NOT-06`, `MKT-19`, `FIND-334`, `FIND-654`, `OLD-01`, `FIND-272`, `FIND-333`.
> **Paso 0:** 18/18 verificadas por subagente read-only (tandas de 5, 2026-12-21).
> **Autonomous:** false
> **SDP:** `campaign_discover_skills_v2` no disponible → skills inferidas del catálogo y declaradas por tarea.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 18 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬇️ downhill = 0 steps pendientes · ⬆️ uphill = 0 incógnitas abiertas

> **Premisas re-definidas por el Paso 0:** `FIND-1137` (ADR-0068 ya rechazó paquetes por plataforma; el defecto real es win32-arm64 sin binario), `FIND-1139` (12 fallos, no 2, y 10 vienen de un `.pyd` stale), `FIND-1141` (la skill ya está validada por el gate; las copias stale son `config.rs` y `test-mcp.py`), `FIND-1148` (el guard citado no cierra ningún candado hoy), `FIND-1149` (budget 0 ya es el default: 38 ficheros / 39 defectos), `FIND-1153` (StorageEngine tiene 21 campos, no 29; el gate acyclic NO está verde).

## Tasks

> **Nota de waves:** `docs/dev/Backlog.md` es artefacto de cierre serializado. Conflictos reales: `vantadb-mcp/src/config.rs` (1141/1142), `vantadb-mcp/src/handlers/tools.rs` (1142/1143), `vanta-proxy/src/server.rs` (1145/1146), `nightly.yml` (1147/1148), `src/backends/fjall_backend.rs` (1150/1152).

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-1136 | 0 | `docs/api/BINDINGS_PARITY.md`, `dev-tools/check-bindings-parity.mjs` | FIND-1083 (cerrada) | `node dev-tools/check-bindings-parity.mjs` + `pytest -q vantadb-python/tests` | `docs/dev/tasks/complete/FIND-1136.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1137 | 0 | `vantadb/native/package.json`, `.github/workflows/release-npm.yml` | FIND-977 (cerrada), ADR-0068 | `npm pack --dry-run --json` en `vantadb/native` + `node -p "require('./vantadb/native/package.json').napi.targets.length"` | `docs/dev/tasks/complete/FIND-1137.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1138 | 0 | `vantadb-python/src/convert.rs` | FIND-570 | `cd vantadb-python; python -m pytest tests/test_typed_errors.py tests/test_find578_parity.py` + `cargo nextest run --profile audit -p vantadb --lib error::` | `docs/dev/tasks/complete/FIND-1138.md` | 1d | 🟢 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1141 | 0 | `vantadb-mcp/src/config.rs`, `docs/api/MCP.md`, `skills/vantadb-mcp/` | FIND-908 (cerrada) | `node scripts/check_mcp_parity.mjs --self-test && node scripts/check_mcp_parity.mjs` + `cargo nextest run -p vantadb-mcp --lib -E 'test(profile)'` | `docs/dev/tasks/complete/FIND-1141.md` | 1d | 🟡 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1144 | 0 | `vanta-proxy/src/sse_intercept.rs` | FIND-88 | `cargo nextest run --profile audit -p vanta-proxy` | `docs/dev/tasks/complete/FIND-1144.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1149 | 0 | `scripts/docs/check-structure.mjs`, `scripts/docs/fix-bad-headings.mjs` | FIND-713 (cerrada) | `node scripts/docs/check-structure.mjs --budget=0` (exit 0) + `--self-test` + dry run `fix-bad-headings.mjs` | `docs/dev/tasks/complete/FIND-1149.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1140 | 1 | `vantadb/wasm/src/lib.rs` | FIND-1136 (predecesora) | `wasm-pack test --chrome --headless` desde `vantadb/wasm` + `rg -n -e panic_hook -e set_hook -e catch_unwind vantadb/wasm/src` | `docs/dev/tasks/complete/FIND-1140.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1139 | 1 | `vantadb-python/tests/` | binario recompilado (`maturin develop`) | `cd vantadb-python; maturin develop; python -m pytest tests -q -p no:cacheprovider` | `docs/dev/tasks/complete/FIND-1139.md` | 1d | 🟡 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1142 | 1 | `vantadb-mcp/src/config.rs`, `vantadb-mcp/src/handlers/tools.rs` | FIND-1141 | `cargo nextest run --profile audit -p vantadb-mcp --lib -E "test(test_profile_brain_invariants) or test(vb3_allow_tools_and_strict_profile_gate_before_side_effects)"` | `docs/dev/tasks/complete/FIND-1142.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1145 | 1 | `vanta-proxy/src/cache.rs`, `vanta-proxy/src/server.rs` | — | `cargo nextest run --profile audit -p vanta-proxy --test prx09_cache` | `docs/dev/tasks/complete/FIND-1145.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1147 | 1 | `.github/workflows/nightly.yml`, `scripts/bench_regression.py` | FIND-1115 (Plan 1) | `python scripts/bench_regression.py compare <report> --fail-on-regression` (sintético, exit 1 esperado) + `actionlint .github/workflows/nightly.yml` | `docs/dev/tasks/complete/FIND-1147.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1150 | 1 | `src/backends/fjall_backend.rs` | FIND-1123 (Plan 3) | `cargo nextest run --profile audit -p vantadb --lib -E 'test(backends::fjall)'` + `--features failpoints` | `docs/dev/tasks/complete/FIND-1150.md` | 2d | 🟡 | 🟠 Media | 🟥 | ✅ COMPLETED |
| FIND-1143 | 2 | `vantadb-mcp/src/handlers/tools.rs`, `vantadb-mcp/tests/mcp_tests.rs` | FIND-1142 | `cargo nextest run --profile audit -p vantadb-mcp -E 'test(test_mcp_tool_annotations_coverage)'` + test brain-profile nuevo | `docs/dev/tasks/complete/FIND-1143.md` | 1d | 🟡 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1146 | 2 | `vanta-proxy/src/rate_limit.rs`, `vanta-proxy/src/server.rs` | FIND-1145 | `cargo nextest run --profile audit -p vanta-proxy` (focalizado `rate_limit` + `--test prx01_wiring`) | `docs/dev/tasks/complete/FIND-1146.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1148 | 2 | `.github/workflows/ci-gate.yml`, `dev-tools/check-harness-contract.mjs` | FIND-1147 | `node dev-tools/check-harness-contract.mjs --root .` + `--self-test` + `actionlint .github/workflows/ci-gate.yml` | `docs/dev/tasks/complete/FIND-1148.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1151 | 2 | `src/sync_ext.rs` | — | `cargo nextest run --profile audit -p vantadb -E 'test(recovers_from_poison)'` + `cargo clippy -p vantadb --lib --tests -- -D warnings` + `cargo check -p vantadb --features prometheus` | `docs/dev/tasks/complete/FIND-1151.md` | 1d | 🟢 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1152 | 2 | `src/backends/fjall_backend.rs`, `src/backend.rs`, `src/physical_plan/scan.rs` | FIND-1150 | `cargo nextest run --profile audit -p vantadb --lib -E 'test(backends::fjall) or test(physical_plan::scan)'` | `docs/dev/tasks/complete/FIND-1152.md` | 3d | 🟠 | 🟠 Media | 🟥 | ✅ COMPLETED |
| FIND-1153 | 2 | `src/storage/engine/mod.rs` (+ sub-structs del engine) | FIND-1124 (Plan 3) | `cargo modules dependencies -p vantadb --lib --acyclic` + `cargo nextest run --profile audit -p vantadb -E 'test(storage::engine)'` | `docs/dev/tasks/complete/FIND-1153.md` | 4d | 🟠 | 🟠 Media | 🟥 | ✅ COMPLETED |

### Task 1: FIND-1136 — Paridad de superficie Python/WASM vs Node

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — los 4 métodos (`versions`, `vacuum`, `memory_consolidate`, `checkpoint_save/load`) solo existen en Node (`vantadb/native/src/lib.rs:971,1014,1529,1583,1604`); Python y WASM exponen otros (flush, compact_wal, purge_expired, supersede, export_all, import_file); `checkpoint_*` son wrappers de `export_all`/`import_file`, que sí existen en los 3.
- **Medición:** `node dev-tools/check-bindings-parity.mjs` → wasm 68 · native 56 · ts 76 (exit 0).
- **Gate Justificación:** el gate y el snapshot existen (`docs/api/bindings-parity.json`, `BINDINGS_PARITY.md` solo cubre JS); BND-10 añadió 13 métodos napi y difirió la paridad completa.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. WASM sin fs real (WAL deshabilitado) → probablemente «declarar subset», no portar · 2. `VacuumReport` no deriva Serialize (Node construye JSON a mano, `native/src/lib.rs:1017-1026`) · 3. interdependencia con FIND-1135 y FIND-1140/1160.
- **Pre-mortem:** portar checkpoint a path en WASM; matriz que solo mide JS; DTO duplicado en frontera.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (qué se declara subset) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | portar algo imposible en WASM | declarar subset con razón | review |
  | 🟡×🟠 | matriz ciega a Python | extender gate con superficie Python | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | matriz 3 columnas | pendiente | check-bindings-parity |
- **Notas:** `bindings.md` cita rutas obsoletas (`vantadb-node/src/lib.rs`) tras FIND-1101. **SKILLS_CARGADAS:** `api-and-interface-design`, `test-driven-development`, `source-driven-development`.

### Task 2: FIND-1137 — Paquetes npm por plataforma (decisión ADR-0068)

- **Verificación real:** ✅ CÓDIGO-REAL parcial con defecto refutado — `optionalDependencies` no existe (`package.json:1-99`), 7 targets (`:73-81`), `os`/`cpu` (`:86-94`); ADR-0068 (accepted) rechazó explícitamente los paquetes por plataforma y eligió el fat tarball (`release-npm.yml:280-299`, interlock).
- **Medición:** `node -p "require('./vantadb/native/package.json').napi.targets.length"` → 7; `npm pack --dry-run --json` → 1 `.node` (win32-x64-msvc) de 7.
- **Gate Justificación:** el defecto real es que `os`/`cpu` prometen win32-arm64 sin binario (`index.js:200-221` requiere `vantadb-node-win32-arm64-msvc` inexistente), aunque `Client.open` cae a WASM (`client.ts:256-263`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. revivir la carrera ETARGET (contra ADR-0068) · 2. verdad de plataformas duplicada en 5 sitios · 3. FIND-454 (placeholder npm) requiere 2FA del owner.
- **Pre-mortem:** implementar paquetes por plataforma sin ADR nuevo; romper el interlock de release; README que se contradice (`:3-6` vs `:28`).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (win32-arm64) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release ✅ (interlock de release).
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | romper ADR-0068 | no cambiar el modelo sin ADR nuevo | review |
  | 🟡×🟠 | plataforma mentida | derivar os/cpu de napi.targets | CI |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | alinear os/cpu + loader | pendiente | npm pack |
- **Notas:** `vantadb/ts/scripts/vendor-native.mjs:1-53`; `FIND-977` completada (interlock); `JS-01` completada (paquete unificado). **SKILLS_CARGADAS:** `ci-cd-and-automation`, `git-workflow-and-versioning`, `security-and-hardening`.

### Task 3: FIND-1138 — Mapeo de errores Python: clase vs `.code`

- **Verificación real:** ✅ CÓDIGO-REAL parcial con una refutación — `Wal`→`CorruptError` (`convert.rs:999`) contra el canon `VANTADB_IO_ERROR` (`error.rs:462`); `Serialization`→`CorruptError` es correcto según la tabla (`ERROR_HANDLING.md:118`); `NodeIdCollision`→`ValidationError` ya (`convert.rs:992`) → la fila se equivoca en ese punto.
- **Medición:** `rg -n "CorruptError|ValidationError" vantadb-python/src/convert.rs` → bloque `:981-1015`.
- **Gate Justificación:** `attach_err_meta` copia `.code` desde `err.code()` → clase y code pueden discrepar (hoy `CorruptError` con `.code=VANTADB_IO_ERROR`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `Wal` es retriable (`error.rs:500`) y `CorruptError` no lo sugiere · 2. romper `test_find578_parity.py:327-340` si se toca `Serialization` · 3. `.pyd` prebuilt: hay que recompilar para testear.
- **Pre-mortem:** «arreglar» lo que estaba bien; clasificación triplicada; docstring desactualizado.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (clase canónica de Wal) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | romper paridad | no tocar Serialization | CI |
  | 🟡×🟠 | test sin rebuild | `maturin develop` antes | local |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | alinear Wal + test | pendiente | pytest |
- **Notas:** `map_vanta_error` 35 líneas (`:981-1015`, V.4 🟡); FIND-1139 hermana independiente. **SKILLS_CARGADAS:** `systematic-debugging`, `writing-plans`, `vantadb`.

### Task 4: FIND-1141 — Conteos de tools MCP desalineados

- **Verificación real:** ✅ CÓDIGO-REAL a medias con parte refutada — `config.rs:10-14` dice 16/39/84/38/22 y `MCP.md:332-334` dice 16/41/89; el derivado real: 104 defined; brain=16 memory=24 agent=41 dev=40 full=89; absorbed=12. La skill `vantadb-mcp` ya está validada por el gate (no es divergencia); las copias stale son `config.rs:10-14` y `skills/vantadb-mcp/scripts/test-mcp.py:22-26,56-65`.
- **Medición:** `node scripts/check_mcp_parity.mjs --counts`.
- **Gate Justificación:** el gate ya deriva de `handle_tools_list()` + `profile_allowed_tools()` (`tools.rs:1402`) y valida MCP.md + SKILL.md (FIND-459/908), pero no parsea `config.rs` ni `test-mcp.py` (gap del gate).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. números en comentarios sin derivar (re-derivan) · 2. `test-mcp.py` compara contra `tools/list` vivo (necesita build) · 3. avances que citan cifras viejas (`vanta-memory.md:632,149`).
- **Pre-mortem:** corregir a mano y volver a derivar; ampliar el gate con algo no determinista; tocar `config.rs` en conflicto con FIND-1142.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | re-deriva | hacer que el gate parsee config.rs | CI |
  | 🟡×🟠 | conflicto con 1142 | wave separada | wave |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | derivar y sincronizar | pendiente | check_mcp_parity |
- **Notas:** pins `mcp_tests.rs:5544-5562,5667-5707,5740-5790`; unit `tools.rs:5797+`. FIND-1142 y FIND-1164 dependen de esta. **SKILLS_CARGADAS:** `vantadb-mcp`, `documentation-skill`, `test-driven-development`.

### Task 5: FIND-1144 — Cap de captura SSE en vanta-proxy

- **Verificación real:** ✅ CÓDIGO-REAL — `drain()` consume el body entero sin tope (`sse_intercept.rs:60-69`); `StreamCapture::push` (`:49-52`) acumula `full` (copia) y `chunks` (original) → ~2× en RAM; no existe `MAX_SSE_CAPTURE_BYTES`.
- **Medición:** `rg -n "fn drain|fn push|MAX_SSE" vanta-proxy/src/sse_intercept.rs` → drain 60, push 49, sin MAX_SSE.
- **Gate Justificación:** patrón de cap ya establecido: `cache::MAX_CACHEABLE_BODY_BYTES` (`cache.rs:29`, `server.rs:625`), `MAX_TRANSLATED_RESPONSE_BYTES` (`server.rs:1023-1052`), `MAX_MEMORY_TOOL_ITERATIONS` (`server.rs:42`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. truncar a media altura pierde el último evento en silencio · 2. tool-call cortado → arguments JSON parcial que `memory_tools::extract` podría ejecutar · 3. `replay` recibe chunks originales: no cortar un `Bytes`.
- **Pre-mortem:** cap que rompe replay; doble copia mantenida; sin test de truncado.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (límite) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | evento perdido | solo eventos completos + warn | test |
  | 🟡×🟠 | replay roto | test `drain_replays_chunks_verbatim` | CI |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | cap + test | pendiente | nextest |
- **Notas:** tests `vanta-proxy/tests/tool_loop.rs:65-95,338-351` e in-module `sse_intercept.rs:319-404`; interactúa con FIND-88. **SKILLS_CARGADAS:** `test-driven-development`, `security-and-hardening`, `code-review-and-quality`.

### Task 6: FIND-1149 — `check-structure` budget 0 y headings malformados

- **Verificación real:** ✅ CÓDIGO-REAL parcial con medición refutada — la regex de `MALFORMED_HEADING` existe (`check-structure.mjs:41`) y `MEILISEARCH.md:784,787` son falsos positivos (refs a issues); pero `--budget=0` **no** está verde: es el default (`:30`) y hoy da exit 1 con 38 ficheros dañados / 39 defectos (8 empty-section, 15 orphan-prose, 16 malformed) sobre 1364 ficheros.
- **Medición:** `node scripts/docs/check-structure.mjs --budget=0` → exit 1; `--json` para el desglose.
- **Gate Justificación:** el self-test ya cubre malformed (`:148-251`) y `fix-bad-headings.mjs` usa la misma regex (`:18`) → dry run 15 ficheros / 16 headings.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. ratchet en 38/40 → 2 de holgura · 2. los 23 no-malformed son reales (15 task files con frontmatter duplicado tras `--`, 4 planes archivados, 3 complete) · 3. exigir `/^#{1,6}\s/` desactivaría `#Fjall` (66 docs) y contradiría el self-test.
- **Pre-mortem:** «arreglar» la regex y romper la detección de `#Fjall`; correr `--write` sin revisar; budget 0 sin cablear el self-test en CI.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (reparar o excluir archivo) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | falso positivo vs real | fix-bad-headings dry run como gate | CI |
  | 🟡×🟠 | silenciar el check | no relajar la regex | review |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | reparar headings | pendiente | node |
- **Notas:** regex duplicada (`check-structure.mjs:32,41` ↔ `fix-bad-headings.mjs:17,18`); budget triplicado (`:30`, `docs-gates.yml:531`, `docs-gates.md:32`); `docs-structure` no es required (`ci-gate.yml:46-67`). **SKILLS_CARGADAS:** `documentation-skill`, `constraint-driven-development`, `ci-cd-and-automation`.

### Task 7: FIND-1140 — Política de pánico WASM + fuzz target

- **Verificación real:** ✅ CÓDIGO-REAL — `init()` solo instala `console_error_panic_hook::set_once()` (`vantadb/wasm/src/lib.rs:2217-2227`); no hay hook propio, `catch_unwind` ni test de panic; no hay `panic = "abort"` en Cargo.toml; ningún `.md` del crate documenta la política; no hay fuzz target wasm (`fuzz/Cargo.toml:23-45`).
- **Medición:** `rg -n 'panic_hook|set_hook|catch_unwind' vantadb/wasm/src` → solo el hook de 2219.
- **Gate Justificación:** precedente FIND-152 (`worker.rs:237-243`: panic en wasm aborta el host) y `OBSERVABILITY.md:131` (panic→trap→`RuntimeError` capturable) con cita obsoleta `lib.rs:1901`.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `cargo fuzz` es Linux-nightly-only y `js_sys`/`web_sys` no corren en host · 2. un trap es incapturable desde Rust (solo try/catch JS) · 3. `lib.rs` 3260 líneas (FIND-1153).
- **Pre-mortem:** fuzz target que no compila; doc que promete unwind inexistente; hook duplicado.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (fuzzear helpers puros) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | política sin test | test `#[wasm_bindgen_test]` de panic | CI wasm |
  | 🟡×🟠 | doc drift | corregir cita en OBSERVABILITY | review |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | política + test | pendiente | wasm-pack |
- **Notas:** 5 constructores (`lib.rs:591,614,644,678,723`); CI `wasm-pack test --chrome --headless` (`ci-rust.yml:1877`). **SKILLS_CARGADAS:** `systematic-debugging`, `writing-plans`, `codebase-memory`, `documentation-skill`.

### Task 8: FIND-1139 — `pytest` de bindings Python

- **Verificación real:** ✅ CÓDIGO-REAL con cifra refutada — la fila dice 2 fallos; medido hoy: **12 failed / 268 passed / 8 skipped / 4 deselected**. `test_wire_u128.py` pasa 2/2; el drift que falla es `Client.graphrag_search` (`test_stub_drift.py:161`, stub con `group_by/seed_k/retrieval_top_k` vs nativo sin ellos); el u128 que falla es `test_sdk.py:237` (`BIG_IDS` incluye `2**128-1`, reservado por el core: `executor.rs:548-554`, `graph.rs:378-385`, FIND-570); los otros 10 fallos vienen de un `.pyd` stale (compilado 2026-12-17 vs `src/lib.rs` 2026-12-18).
- **Medición:** `cd vantadb-python; python -m pytest tests -q -p no:cacheprovider` (tras `maturin develop`).
- **Gate Justificación:** el contrato u128 ya verde está en `test_wire_u128.py`; el binario stale es la causa dominante y hay que recompilar antes de concluir.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. medir sin `maturin develop` → falsos rojos · 2. `u128::MAX` es conflicto contrato core vs test, no wire · 3. FIND-1138 hermana independiente.
- **Pre-mortem:** arreglar 12 tests uno a uno cuando 10 son del binario; tocar el core por un centinela de test; no re-ejecutar tras rebuild.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (u128 contrato) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | diagnóstico falso | rebuild primero, luego re-medir | local |
  | 🟡×🟠 | centinela reservado | corregir test o contrato con ADR | review |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | rebuild + triage | pendiente | pytest |
- **Notas:** conftest con floor de memoria y tracking de Client (`conftest.py:56-93`); `addopts = -m 'not slow'`. **SKILLS_CARGADAS:** `systematic-debugging`, `test-driven-development`, `vantadb`.

### Task 9: FIND-1142 — `strict_profile` evadible por frontera

- **Verificación real:** ✅ CÓDIGO-REAL — `strict_profile` bool con default false (`config.rs:173,209`), solo env (`:261-266`); `profile_allows_call` para Brain devuelve `tool_is_known` (todo el surface full) en `tools.rs:1691-1694`; el test lo afirma (`tools.rs:5864-5865`); documentado en `MCP.md:387-390`.
- **Medición:** `rg -n "strict_profile: false" vantadb-mcp/src/config.rs`.
- **Gate Justificación:** la rama strict ya existe (`config_allows_call` `tools.rs:1702-1727`, `allow_tools` `config.rs:178,267-273`); con strict el gate solo se evalúa si `profile==Brain` (`:1708`) y `vanta_dispatch`/`vanta_graph` re-despachan con `profile=Full` (`:4409-4413,4430-4434`) → frontera evadible.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. invertir el default rompe `capabilities`/`thread_create` con Brain (`tools.rs:6203-6210`, `l0_l3_cycle_e2e.rs:218,342-358`) · 2. `vanta_dispatch` es brain-exclusive pero re-despacha Full · 3. la medición pedida no existe (`vb3...` prueba strict=true explícito, `:6179-6194`).
- **Pre-mortem:** cerrar la frontera y romper e2e; cambiar default sin pregunta al owner; duplicar lógica de perfiles.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (default) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | romper Brain | lista de 16 + tests de invariantes | CI |
  | 🟡×🟠 | default sin decisión | preguntar al owner | kickoff |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | cerrar dispatch | pendiente | nextest |
- **Notas:** pin de 16 en `test_profile_brain_invariants` (`tools.rs:5798-5801`); `handle_tools_call` gigante (`:1740`). **SKILLS_CARGADAS:** `vantadb-mcp`, `rust-write-tests`, `security-and-hardening`.

### Task 10: FIND-1145 — Cache de proxy sin identidad en la key

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — `Key { protocol, path, body }` (`cache.rs:53-58`); `lookup` (163), `lookup_similar` (197) y `store` (317) no reciben identidad; `server.rs:517-521` pasa solo protocolo/path/body aunque la identidad ya se resolvió en `server.rs:338`. La identidad viene de `x-vanta-user-key` (`auth.rs:19`), no de `Authorization`.
- **Medición:** `rg -n "struct Key" vanta-proxy/src/cache.rs` → `:54`.
- **Gate Justificación:** `AuthDb::authenticate → UserIdentity` existe (`auth.rs:100-109`); precedente de pasar `user_key` a un subsistema: `context::apply` (`server.rs:493-498`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. el hit cruzado requiere body post-inyección idéntico (session key del cliente) · 2. `space_id` y upstream tampoco están en la key · 3. el replay es byte a byte (`server.rs:1082-1098`).
- **Pre-mortem:** añadir identidad y romper hits legítimos; cachear cross-tenant; sin test de 2 identidades.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | fuga cross-tenant | identidad en Key + test 2 identities | CI |
  | 🟡×🟠 | menos hits | medir hit rate antes/después | bench |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | key con identidad | pendiente | prx09_cache |
- **Notas:** `authenticate(headers)` repetido 5× por request (`server.rs:338,347,378,495,547`); `lookup_similar` ~50 líneas (V.4). FIND-1146 depende de esta. **SKILLS_CARGADAS:** `security-and-hardening`, `rust-write-tests`, `test-driven-development`.

### Task 11: FIND-1147 — Gate de regresión de performance en PR

- **Verificación real:** ✅ CÓDIGO-REAL — el gate de perf solo corre en schedule/dispatch (`nightly.yml:535` `if: github.event_name != 'pull_request'`); en PR solo compila (`:444-448`, filtrado por paths `:432-442`); `--fail-on-regression` existe (`:674`) pero el step lleva `continue-on-error: true` (`:668`); `critcmp` apagado por defecto (`certification.yml:1183`).
- **Medición:** `rg -n 'continue-on-error' .github/workflows/nightly.yml` → `:668` en el step de comparación.
- **Gate Justificación:** `scripts/bench_regression.py` ya tiene `compare --fail-on-regression` (exit 1, banda 10 %, `:54,326-329`) y baseline rolling cacheado (`:581-586,652-699`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. bench de 240 min no cabe en PR (medido 159m/145m; FIND-317 prohíbe la lane PR) · 2. ruido 7–42 % → falsos rojos · 3. cache branch-scoped: el primer run solo siembra.
- **Pre-mortem:** gate que se traga el exit 1; bench completo en PR; baseline inexistente.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (qué subset corre en PR) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | falsos rojos por ruido | banda + report-only hasta estabilizar | CI |
  | 🟡×🟠 | tiempo | subset corto en PR | CI |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | gate real sin continue-on-error | pendiente | actionlint |
- **Notas:** `FIND-1148` depende de esta; `FIND-1115` debe estar verde antes; Regla 2 para `continue-on-error` con `# CATEGORY:`. **SKILLS_CARGADAS:** `ci-cd-and-automation`, `constraint-driven-development`, `performance-optimization`.

### Task 12: FIND-1150 — Fjall: swap no atómico, errores aplanados, `get()` copia

- **Verificación real:** ✅ CÓDIGO-REAL (3/3) — `swap_and_reopen` borra entradas una a una (`fjall_backend.rs:383-399`) y renombra una a una (`:402-411`) sin fsync del directorio (solo `SyncAll` sobre ficheros `:720,793`); mapeo aplanado `Error::Io(io::Error::other(e.to_string()))` en `:435,443,457,467,573,601` aunque `ChainedError` existe (`error.rs:309-310,97`); `get()` copia (`:442`).
- **Medición:** `rg -n 'sync|persist\(' src/backends/fjall_backend.rs` → solo `:720,793`; `rg -n 'io::Error::other' src/backends/fjall_backend.rs` → 6 hits.
- **Gate Justificación:** crash entre borrado y rename deja la DB irreparable; `SwapGuard` + `catch_unwind` (`:350-424,633-670`, test `:1188`) y el failpoint `fjall_compact_after_read` (`:364`) ya existen.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. memoria O(DB) bajo write lock (`collect_live_pairs:152-162`, `:708-723`) · 2. errores silenciados (`read_dir(...).filter_map(|e| e.ok())` `:376-379`; `let _ = remove_dir_all` `:414`) · 3. abort aceptado (`:667,832`).
- **Pre-mortem:** swap «arreglado» sin failpoint de crash; perder el source de error al tipar; romper compact.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (orden fsync) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | DB irrecuperable | fsync dir + failpoint de crash | test failpoints |
  | 🟡×🟠 | errores perdidos | `ChainedError::with_source` en los 6 sitios | review |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | atomicidad + errores | pendiente | nextest |
- **Notas:** `compact()` ~143 líneas (`:703-845`) y `swap_and_reopen` 75 (V.4 🟡); tabla partición→keyspace duplicada (`:123-150`); FIND-1152 y FIND-1154 después. **SKILLS_CARGADAS:** `rust-write-tests`, `systematic-debugging`, `test-driven-development`.

### Task 13: FIND-1143 — `vanta_dispatch` anuncia `destructiveHint: false`

- **Verificación real:** ✅ CÓDIGO-REAL — `vanta_dispatch` anuncia `destructiveHint: false` (`tools.rs:1319`, bloque `1314-1332`), con `openWorldHint: true` (`:1321`) y descripción «full privileges» (`:1315`); el handler re-despacha con perfil `Full` (`:4430-4434`), igual que `vanta_graph` (`:4409-4413`).
- **Medición:** `rg -n '"name": "vanta_dispatch"' vantadb-mcp/src/handlers/tools.rs` → 1314.
- **Gate Justificación:** el bloque de annotations por tool existe (`:1313-1332`) y hay test de cobertura (`mcp_tests.rs:5555-5663`, `destructive_set` `:5566-5583`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. el test usa `default_config()` = Full y `vanta_dispatch` es brain-exclusive → **hoy no lo cubre ningún test** (medición exige config Brain) · 2. `destructiveHint` es estático por tool (la spec MCP no tiene annotations por llamada) · 3. drift de conteo de destructivas (`MCP.md:296` 13 vs `tools.rs:31` 14).
- **Pre-mortem:** marcar destructive=true y romper clientes que esperan false; test que no lo cubre; duplicar listas de nombres.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (true estático o derivar) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | hint incorrecto | test con config Brain | CI |
  | 🟡×🟠 | lista duplicada | derivar de profile_allowed_tools | review |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | hint + test Brain | pendiente | nextest |
- **Notas:** annotations como JSON stringly-typed repetido (V.4 🟡); escalado de perfil duplicado (`:4409-4413` vs `:4430-4434`). **SKILLS_CARGADAS:** `campaign-executor`, `writing-plans`, `test-driven-development`.

### Task 14: FIND-1146 — El limiter degrada a allow-all tras 3 fallos

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — bucket = `space_id`×`model` del cliente, no identidad (`rate_limit.rs:54-57`, `server.rs:397`; `user_id` autenticado en `auth.rs:100,155` no entra en la clave); 3×429 → degraded → allow-all (`rate_limit.rs:165,194-199`, `server.rs:689-700`, `rate_limit.rs:113-123`). Matiz: solo 429/5xx del upstream alimentan el tracker (`server.rs:719,723`); el 429 del propio limiter no degrada.
- **Medición:** `rg -n 'DEGRADED_(ENTER|EXIT)' vanta-proxy/src/rate_limit.rs`.
- **Gate Justificación:** `UpstreamHealth` + wiring en `AppState` (`server.rs:59,190,689-701`) existen; la identidad ya está autenticada en `process_inner` (`server.rs:338`) antes del limiter.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. los tests existentes **afirman** degradar→allow-all (`rate_limit.rs:381-387`, `prx01_wiring.rs:268-314`): el fix reescribe contrato · 2. decidir si el fail-open por 5xx se mantiene (paridad guard.ts) y solo 429 deja de degradar · 3. ruta `/v1/responses` sin `space_id` (`responses.rs:17`).
- **Pre-mortem:** quitar el fail-open y tumbar el proxy; no cubrir 429 del upstream; Mutex global sin medir.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (política 5xx) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | proxy sin limiter | mantener fail-open para 5xx | review |
  | 🟡×🟠 | identidad ausente | key por identidad autenticada | CI |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | política 429 + tests | pendiente | nextest |
- **Notas:** `process_inner` 241 líneas (`server.rs:325-565`); `MAX_BUCKETS=10_000` (`rate_limit.rs:22`). **SKILLS_CARGADAS:** `systematic-debugging`, `test-driven-development`, `security-and-hardening`.

### Task 15: FIND-1148 — `skipped` satisface un required check

- **Verificación real:** ✅ CÓDIGO-REAL con path refutado — `skipped` satisface required (`FIND-787.md:46-49`); `ci-gate.yml:103` acepta `success|skipped|neutral` (EST-03, `:71-75`); `ci-rust.yml:430` sí tiene guard de dependabot, pero `Semver Checks` **no** es required ni en ruleset de develop (`.opencode/ops/ruleset-23692587.now.json`) ni en `main` (`ci-gate.yml:46-66`) → esa línea no cierra candado hoy. Caso real: `Cross-language conformance (Py/Node/WASM)` required (`ci-gate.yml:66`) con guard de actor en `ci-fleet.yml:203-204`.
- **Medición:** `(Get-Content .github/workflows/ci-gate.yml)[45..65] | ? { $_ -match '^\s+"' } | Measure-Object` → 20 entradas (19 del ruleset + 1 declarada).
- **Gate Justificación:** regla estática `required-actor-guard` ya implementada (`check-harness-contract.mjs:1715-1756`, self-test `:2984-3092`), que cruza el snapshot de ruleset con los `if:` de actor.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. hacer `:103` fallo duro rompe EST-03 (falsos rojos en runs pesados) · 2. el ruleset es config del owner (`gh api`), no fichero · 3. deuda FIND-470: el ruleset de `main` no tiene snapshot.
- **Pre-mortem:** eliminar el skip y romper checks path-filtered; regla que juzga required sin snapshot; sin test del agregador bash.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (snapshot de main) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | EST-03 roto | distinguir skipped legítimo de actor-guard | review |
  | 🟡×🟠 | ruleset sin snapshot | pedir snapshot al owner | kickoff |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | regla + snapshot | pendiente | check-harness |
- **Notas:** agregador bash ~75 líneas sin unidad testeable (`ci-gate.yml:38-112`); catch-all tolera conclusiones desconocidas con WARN (`:105`). **SKILLS_CARGADAS:** `ci-cd-and-automation`, `github-workflow-automation`, `systematic-debugging`.

### Task 16: FIND-1151 — Recuperación de poison mutex sin log ni métrica

- **Verificación real:** ✅ CÓDIGO-REAL — `sync_ext.rs:22` (read), `:26` (write), `:37` (mutex) recuperan con `into_inner()` en silencio; 0 llamadas a logging en el fichero.
- **Medición:** `rg -n "into_inner" src/sync_ext.rs` → 22, 26, 37; `rg -n "tracing::|Atomic|metric" src/sync_ext.rs` → 0.
- **Gate Justificación:** la recuperación es el contrato B2b documentado (`sync_ext.rs:14-21`) y excepción sancionada a R-3 (`core-engine.md:25`); el patrón `CaptureWriter` de tests (`executor.rs:1506-1522`) permite asertar logs.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. el contador no debe depender de `prometheus` (feature no-default) → `AtomicU64` o dos caminos · 2. `error!` por adquisición en proceso envenenado inunda el hot path · 3. 0 callers en el workspace: `sync_ext` es API pública sin uso interno.
- **Pre-mortem:** log por adquisición; contador gated que no compila sin feature; test de poison flaky.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | log inundado | warn una vez por proceso | test |
  | 🟡×🟠 | feature gated | `cargo check --features prometheus` | CI |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | log/métrica + test | pendiente | nextest |
- **Notas:** 7 tests in-file (`:41-120`), 3 de poison (`:84,95,110`); `pub mod sync_ext` (`lib.rs:169`) sin callers internos (R-2). **SKILLS_CARGADAS:** `observability-and-instrumentation`, `test-driven-development`, `writing-plans`.

### Task 17: FIND-1152 — `scan` de Fjall materializa la partición entera

- **Verificación real:** ✅ CÓDIGO-REAL — `FjallBackend::scan` (`fjall_backend.rs:568-577`) acumula todo en `Vec` sin cursor ni límite; `Scannable::scan` no tiene parámetros de página (`backend.rs:195`); `physical_plan/scan.rs:175` escanea la partición `Default` entera antes de filtrar (ponytail reconoce la deuda en `:170-174`).
- **Medición:** `rg -n "fn scan" src/backends/fjall_backend.rs` → `:568`.
- **Gate Justificación:** fjall ya ofrece `Keyspace::range(RangeBounds)` y `prefix` → un cursor keyset no exige API nueva; FIND-1056 (completada) midió ~1-3 KB/fila y ~0,9 GB por `SELECT *` sobre 100k nodos.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. cambiar la firma toca 6 implementaciones + dobles de test (`backend.rs:978`, `scan.rs:255`) · 2. cada `scan` abre snapshot nuevo → paginar debe ser keyset, no retener `Iter` · 3. `compact()` intercambia keyspaces (`SwapGuard:633`) y las claves pueden borrarse entre páginas.
- **Pre-mortem:** cursor que retiene Iter; romper `is_empty`/tombstones/`scan_keys` defaults; sin cap declarado (`memory-budget.md` §3-4).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (keyset vs límite) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | romper 6 impls | extender trait con default | CI |
  | 🟡×🔴 | OOM en SELECT * | cap declarado + test 100k | bench |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | cursor keyset | pendiente | nextest |
- **Notas:** `scan_prefix_iter` 33 líneas (V.4); mapeo de error duplicado que pierde source (`:573,601` → solapa con FIND-1150); doc del trait dice no-hot-path (`backend.rs:194`) mientras es el camino de todo SELECT. **SKILLS_CARGADAS:** `writing-plans`, `incremental-implementation`, `test-driven-development`.

### Task 18: FIND-1153 — God files y `StorageEngine` (split)

- **Verificación real:** ✅ CÓDIGO-REAL en el fondo con 2 cifras refutadas — 18 `.rs` de `src/` >2000 líneas hoy; `StorageEngine` tiene **21** campos (FIND-1057 lo partió; `storage/engine/mod.rs:407-521`), no ~29; el gate `cargo modules dependencies -p vantadb --lib --acyclic` **NO está verde**: exit 1 con el ciclo `alloc::vec::Vec ↔ vantadb::vec::Vec::zeroize` (origen `impl Zeroize for Vec<u8>`, `crypto.rs:176`; única excepción firmada: `GraphAccumulator`, `BOUNDARIES.md:96-110`).
- **Medición:** `(Get-ChildItem -Recurse -Filter *.rs src | Where-Object {(Get-Content $_.FullName).Count -gt 2000}).Count` → 18; `cargo modules dependencies -p vantadb --lib --acyclic` → exit 1.
- **Gate Justificación:** FIND-1057 es el patrón exacto (sub-structs por fases, compilar entre fases, accessors `#[inline]`, locks intactos) y dejó olas pendientes (`FIND-1057.md:60`); la frontera `storage↔index` ya está saneada vía `src/index_port.rs` (`BOUNDARIES.md:120-131`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. mover locks rompe el orden documentado por nombre de campo (`concurrency-async.md:54`) · 2. el grafo es a granularidad de ítem → falsos ciclos (se firman excepciones, no se toca producción para callar el analizador) · 3. `memory.rs` 7285 / `wal.rs` 4910 / `config.rs` 4313 líneas.
- **Pre-mortem:** split que rompe el lock order; firmar excepción para un ciclo real; medir con criterio de líneas distinto (vacías vs totales).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (ciclo Vec/Zeroize, olas) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | deadlock por locks movidos | no mover locks; solo campos | review |
  | 🟡×🟠 | falso ciclo | excepción firmada con evidencia | gate |

- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | split por fases | pendiente | cargo modules |
- **Notas:** FIND-1166 (`vanta-memory`) va después; gate en `nightly.yml:387`; `src/` plano por módulo técnico es decisión declarada en Apéndice V (`clean-code-clean-architecture.md:660`) y CORE-03 es la evaluación de partición. **SKILLS_CARGADAS:** `writing-plans`, `ponytail`, `test-driven-development`, `campaign-executor`.

---

## Notas del run

- **Criterio de selección:** mismo lote de 108; este plan toma las 18 siguientes por prioridad. Excluidas por respuesta del usuario: `FIND-272`, `FIND-333`.
- **Reordenamiento por Paso 0:** `FIND-1141` → `1142` → `1143`; `FIND-1145` → `1146`; `FIND-1147` → `1148`; `FIND-1150` → `1152`; `FIND-1136` → `1140`.
- **Premisas re-definidas:** `FIND-1137`, `FIND-1139`, `FIND-1141`, `FIND-1148`, `FIND-1149`, `FIND-1153`.
- **Plan 4/6** de la serie `2026-12-21-batch-0N-*`.
- **Review 5/5: OK** (2026-12-25) — Wave 0 completa (6/18 ✅): `FIND-1136` (`6931191ab`), `FIND-1137` (`281527f5d`), `FIND-1141` (`9160b6973`), `FIND-1149` (`d0df857ae`), `FIND-1138` (`62602f587`), `FIND-1144` (`7594b7c63`). Estados consistentes, sin duplicados en progreso. Carriles Rust bajados a 1 por espacio libre en `C:` (~7.18 GiB).
- **Review 10/10: OK** (2026-12-26) — Wave 1 completa (12/18 ✅): `FIND-1147` (`ecd4a4d32`), `FIND-1139` (`1e9c9fe30`), `FIND-1142` (`acce88477`), `FIND-1145` (`9a0ff7e3c`), `FIND-1140` (`66d673086`), `FIND-1150` (`fa6dc38de`). `target-cleanup.ps1 -AutoSafe` liberó 18.98 GB (`23.42 GB` libres en `C:`).
- **Review 15/15: OK** (2026-12-26) — Wave 2 completa (18/18 ✅): `FIND-1148` (`a7e87f0ad`), `FIND-1143` (`1fe995f74`), `FIND-1146` (`8b56c8415`), `FIND-1151` (`0db801616`), `FIND-1152` (`bae8af127`), `FIND-1153` (`ae05b6095`).

## Retrospectiva de cierre (Batch 4/6)

- **Start (mantener):** ejecutar `dev-tools/target-cleanup.ps1 -AutoSafe` como gate automático antes de waves Rust con `--features` distintos; hacer P2-01 adversarial en tareas de almacenamiento/seguridad/paginación (cazó bugs reales High en `FIND-1150` y `FIND-1152` y Medium en `FIND-1137`/`FIND-1141`).
- **Stop (eliminar):** correr `actionlint` con shellcheck embebido en hooks locales Windows (se cuelga >60s; usar `actionlint -shellcheck=""` local + CI Linux) y paralelizar >1 carril Rust cuando el espacio libre en `C:` cae por debajo de 10 GB.
- **Continue (seguir igual):** commits aislados por tarea con `dev-tools/git-commit-isolated.ps1` + verificación de contenido (`-ExpectPresent`/`-ExpectAbsent`), 1 commit de cierre por wave para `Backlog.md`/`avance/` y reutilizar `.pyd` recién compilado entre tareas hermanas (`FIND-1138` → `FIND-1139`).
- **Acción medible:** mantener **0** regresiones de disco (`< 4 GB`) y **0** commits fallidos por `.git/index.lock` / reversión de WIP ajeno en Batch 5/6 (baseline Batch 4: 0 colisiones de índice, 0 reversiones, 1 limpieza AutoSafe de 18.98 GB, 18/18 aprobadas en P2-01, 4 de 18 en 2ª vuelta tras hallazgos reales).
