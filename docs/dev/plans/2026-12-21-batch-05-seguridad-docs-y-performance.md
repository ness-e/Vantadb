---
title: "Plan de ejecución: Batch 5/6 — seguridad, docs y performance"
kind: plan
status: active
description: "Quinto lote (18 tareas): durabilidad (FIND-1154), HNSW (FIND-1155), docs/IQL (FIND-1156/57/58/59), bindings TS/Py (FIND-1160/61), MSRV (FIND-1162), WASM (FIND-1163), MCP (FIND-1164), proxy (FIND-1165), vanta-memory (FIND-1166), benches (FIND-1167), métricas (FIND-1168), CI (FIND-1169), adaptadores/providers (FIND-1170/71). Paso 0 verificado por subagente."
---

# Plan de Ejecución: Batch 5/6 — seguridad, docs y performance

> **Campaign ID:** 57013073-2222-4acf-90bb-a7fcd2eca54c
> **Inicio:** 2026-12-21
> **Estado:** ⏳ EN PROGRESO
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

Status: ⬇️ downhill = 1 steps pendientes · ⬆️ uphill = 0 incógnitas abiertas

> **Checkpoints:** Review 5/18: OK (Wave 0 cerrada: `FIND-1154` `683767df9`, `FIND-1155` `9155e3806`, `FIND-1160` `7bf3a1547`, `FIND-1163` `941662b89`, `FIND-1164` `9415ae307`) · Review 10/18: OK (Wave 1 cerrada: `FIND-1156` `eb7c1f59b`, `FIND-1161` `8aa30f296`, `FIND-1165` `a8770b565`, `FIND-1166` `e9d96ed19`, `FIND-1167` `3127a7b51`) · Wave 2 cerrada 14/18 (`FIND-1157` `9c9a597ee`, `FIND-1162` `026547061`, `FIND-1168` `b8d82e4a0`, `FIND-1170` `bf3f54486`) · Review 15/18: OK (Wave 3 cerrada 16/18: `FIND-1158` `77bec09fb`, `FIND-1171` `10764e2b2`) · Wave 4 cerrada 17/18 (`FIND-1169` `6b86e61eb`).

> **Premisas re-definidas por el Paso 0:** `FIND-1155` (dos de los cinco follow-ups ya están resueltos o mal registrados: PERF-27 marcado ✅ sin diversidad real), `FIND-1156` (3 de 8 sub-ítems ya resueltos; fuzz de `parse_statement` ya existe), `FIND-1159` (el censo «284 vs 61» no es reproducible), `FIND-1160` (el contrato `index.d.ts` ni siquiera typechequea solo: 8×TS2304), `FIND-1161` (faltan 8 métodos async, no 6), `FIND-1162` (5 manifests desalineados, no 1), `FIND-1163` (`estimate()` ya existe; el hook es `visibilitychange`/`pagehide`, no `beforeunload`), `FIND-1164` (la feature `sysinfo` sí tiene consumidor), `FIND-1167` (11 benches sin workflow, no 12), `FIND-1169` (hay 5 toolchains nightly flotantes, no 2).

## Tasks

> **Nota de waves:** `docs/dev/Backlog.md` es artefacto de cierre serializado. Conflictos reales: `docs/` compartido por las tareas documentales (1156/1157/1158/1159), `Cargo.toml` (1162), `.github/workflows` (1169).

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-1154 | 0 | `src/storage/lock.rs`, `src/storage/ops.rs`, `src/text_index.rs`, `src/sdk/version_history.rs`, `src/wal.rs` | FIND-1150 (Plan 4) | `cargo nextest run --profile audit -p vantadb -E 'test(/storage::lock/) or test(/version_history/) or test(/text_index/) or test(/wal/)'` | `docs/dev/tasks/complete/FIND-1154.md` | 3d | 🟠 | 🟠 Media | 🟥 | ✅ COMPLETED |
| FIND-1155 | 0 | `src/index/` | FIND-1125 (Plan 3) | `cargo bench -p vantadb --bench hnsw_recall_ef` + `--bench canonical_p99` + `cargo nextest run --profile audit -p vantadb --lib index::` | `docs/dev/tasks/complete/FIND-1155.md` | 5d | 🟠 | 🟠 Media | 🟥 | ✅ COMPLETED |
| FIND-1160 | 0 | `vantadb/native/index.d.ts`, `vantadb/native/src/lib.rs`, `vantadb/ts/` | FIND-1136 (Plan 4) | `cd vantadb/native; npx tsc --noEmit --strict index.d.ts` + `npx vitest run` · `cd vantadb/ts; npx tsc --noEmit; npx vitest run` | `docs/dev/tasks/complete/FIND-1160.md` | 1d | 🟡 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1163 | 0 | `vantadb/wasm/src/opfs.rs`, `opfs_bridge.js`, `lib.rs` | FIND-1140 (Plan 4) | `wasm-pack test --node` + `cargo clippy -p vantadb-wasm --target wasm32-unknown-unknown --locked -- -D warnings` | `docs/dev/tasks/complete/FIND-1163.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1164 | 0 | `vantadb-mcp/` (`server.rs`, `handlers/`, `server.json`) | FIND-1141 (Plan 4) | `cargo nextest run --profile audit -p vantadb-mcp` + `python benchmarks/mcp_profile_bench.py` | `docs/dev/tasks/complete/FIND-1164.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1156 | 1 | `docs/api/IQL.md` | FIND-1133 (Plan 3) | `cargo nextest run --profile audit -p vantadb -E 'test(parser)'` + `cargo nextest run -p vantadb --test fuzz_proptest` | `docs/dev/tasks/complete/FIND-1156.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1161 | 1 | `vantadb-python/` (`convert.rs`, `__init__.py`, `.pyi`) | FIND-1138 (Plan 4) | `py -3.11 -m pytest vantadb-python/tests/test_stub_drift.py -q` | `docs/dev/tasks/complete/FIND-1161.md` | 1d | 🟡 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1165 | 1 | `vanta-proxy/src/` (`server.rs`, `forward.rs`, `auth.rs`, `config.rs`) | FIND-1146, FIND-1145 (Plan 4) | `cargo nextest run --profile audit -p vanta-proxy` + clippy `-D warnings` + fmt | `docs/dev/tasks/complete/FIND-1165.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1166 | 1 | `vanta-memory/src/utils/`, `vanta-memory/src/core/conversation/` | FIND-1153 (Plan 4) | `cargo nextest run --profile audit -p vanta-memory --test pipeline_manager --test ingest --test l0_capture --test conversation_hook` | `docs/dev/tasks/complete/FIND-1166.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1167 | 1 | `benches/` | FIND-666 (cerrada) | `cargo check --benches -p vantadb` + `cargo bench --bench <name> --no-run` | `docs/dev/tasks/complete/FIND-1167.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1157 | 2 | `docs/api/`, `docs/user/` | FIND-1158 (mutua: esta primero) | `node scripts/docs/check-links.mjs` + `check-docs.mjs` + `gen-index.mjs --check` + `check-packaging-versions.mjs` | `docs/dev/tasks/complete/FIND-1157.md` | 2d | 🟡 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1162 | 2 | `vantadb/native/Cargo.toml`, `providers/*/Cargo.toml`, `vantadb/wasm/threads-kernel/Cargo.toml` | FIND-705 (cerrada), FIND-701 | `cargo +1.95.0 check --locked --manifest-path vantadb/native/Cargo.toml` + `rg -n 'rust-version' --glob Cargo.toml` | `docs/dev/tasks/complete/FIND-1162.md` | 1d | 🟢 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1168 | 2 | `src/server/middleware.rs`, `src/metrics/core/registry.rs`, `src/cache_warmer.rs`, `src/storage/engine/get.rs` | FIND-1125 (Plan 3) | `cargo test --features prometheus metrics::core::registry` + `cargo test --lib cache_warmer storage::engine::get` | `docs/dev/tasks/complete/FIND-1168.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1170 | 2 | `integrations/` | FIND-1161 (wave 1) | `python -m pytest integrations/<adapter>/tests/ -q` por adaptador + `python -m pytest integrations/test_pins.py -q` + `actionlint .github/workflows/ci-fleet.yml` | `docs/dev/tasks/complete/FIND-1170.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1158 | 3 | `PUBLISH.md`, `.opencode/skills/progreso/SKILL.md`, `.opencode/rules/release-ci.md`, `ADR-0011`, `docs/specs/SPEC.md`, `docs/dev/strategy/ROADMAP.md` | FIND-1157 | `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs && node scripts/docs/gen-index.mjs --check` | `docs/dev/tasks/complete/FIND-1158.md` | 1d | 🟢 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1169 | 4 | `.github/workflows/`, `docs/`, `release-plz.toml` | FIND-1117 (Plan 1) | `actionlint` + `node scripts/docs/gen-index.mjs --check` | `docs/dev/tasks/complete/FIND-1169.md` | 1d | 🟡 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1171 | 3 | `providers/` (`openai`, `ollama`, `litellm`) | FIND-333 (fuera del batch: solo la parte de publicación) | `cargo clippy --manifest-path providers/<p>/Cargo.toml --all-targets -- -D warnings` ×3 + `maturin develop --release && pytest providers/<p>/tests` ×3 | `docs/dev/tasks/complete/FIND-1171.md` | 4d | 🟠 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1159 | 5 | `docs/dev/tasks/**`, `docs/dev/Backlog.md` | FIND-1113 (Plan 2) | `node dev-tools/check-harness-contract.mjs --root .` + `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs` | `docs/dev/tasks/FIND-1159.md` | 1d | 🟡 | 🟠 Media | 🟩 | ⬜ PENDING |

### Task 1: FIND-1154 — Caps de entrada y deserialización (DoS/OOM)

- **Verificación real:** ✅ CÓDIGO-REAL en lo esencial, matizada en WAL — `read_to_string` sin cota (`lock.rs:117-120`); `from_raw_parts(..., b.len() * 8)` sin `checked_mul` (`ops.rs:126`); `postcard::from_bytes` sin cap (`text_index.rs:1071`, `version_history.rs:282-286`). En WAL **sí hay cap de 10 MB** (`wal.rs:1647,1807,2233,2529`), no 128 MiB: el hallazgo real es el número mágico duplicado y `quarantine_corrupt_tail` (`:1905`).
- **Medición:** `rg -n "10_000_000" src/wal.rs` → 4 hits; `rg -n "128 \* 1024 \* 1024|MAX_PERSISTED_NODE_BYTES" src/` → solo `ops.rs:33`.
- **Gate Justificación:** el patrón ya existe: `MAX_PERSISTED_NODE_BYTES = 128 MiB` + `deserialize_node_payload` (`ops.rs:33-45`) con test de guarda (`:507-513`, AUDREP-45); `ops.rs:126` es UB si el mul desborda (seguridad, no solo OOM).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. el cap WAL sostiene la semántica fail-soft de recuperación: cambiarlo afecta replay legítimo · 2. `ops.rs:126` UB por desbordamiento · 3. `FIND-1153` incluye `wal.rs` → posible conflicto de merge.
- **Pre-mortem:** cap que rechaza ficheros válidos; deserialización corriendo antes del cap; constante de 128 MiB importada desde `sdk/` (dependencia outward, V.1).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (cap por sitio) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | UB en `ops.rs:126` | `checked_mul` + test | CI |
  | 🟡×🟠 | cap rompe replay | cap justificado por tamaño máximo real | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | caps + tests | pendiente | nextest |
- **Notas:** test inline por módulo (`lock.rs:136`, `ops.rs:474`, `version_history.rs:420`, `text_index.rs:1276`, `wal.rs:2725`); callers de `read_lock_metadata`: `cli_handlers/{config,encryption,diagnostics}.rs` y `init.rs:405`. **SKILLS_CARGADAS:** `systematic-debugging`, `writing-plans`, `security-and-hardening`, `codebase-memory`.

### Task 2: FIND-1155 — Follow-ups HNSW (paraguas U-28..U-34)

- **Verificación real:** ✅ CÓDIGO-REAL parcial (5/5 ítems localizados, 2 ya resueltos o mal registrados) — U-28: `neighbors.rs:9` dice «Simple top-M, no diversity heuristic» pero README/BENCHMARKS afirman un «diversity loop» inexistente y `core-engine.md:80` marca PERF-27 ✅; U-29 `DashMap<(u128, usize), NeighborVec>` (`neighbor_index.rs:24`); U-30 `nearest.rs:131-137` + `static AUTO_TUNE`; U-32 `repair_orphan_links` (`graph/core.rs:947`, coste O(n×m×layers) en `:933-935`); U-34 `visited.reserve(ef.max(top_k).saturating_mul(3))` (`nearest.rs:163`) con el clamp solo en `page.rs:66`.
- **Medición:** `rg -n "MAX_K" src/config.rs` → `:96` (10_000); `rg -n "320M" src/index/graph/core.rs`.
- **Gate Justificación:** `select_neighbors` es la única fuente de poda (AUD-014, `neighbors.rs:27`), reverse index `owners` (FIND-1040), pool de `visited` (FIND-1059) y bench `hnsw_recall_ef` ya existen.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. CSR/ids `u32` toca formato on-disk HNSW v8/v9 y el campo público `CPIndex::nodes` (FIND-1111: «no puede cambiar de tipo») · 2. la diversidad altera topología y recall (invariante 0.9950 de FIND-1111) · 3. `auto_tune` por instancia rompe el gauge global.
- **Pre-mortem:** cambiar formato sin versión; medir sin bench; tocar `auto_tune` global con tests en paralelo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (diversidad real, formato) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | recall cae | bench recall@10 antes/después | CI |
  | 🟡×🟠 | formato on-disk | bump de versión HNSW | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | split y medir | pendiente | bench |
- **Notas:** paraguas de follow-ups; depende de FIND-1125; comparte `src/sdk/search` y `src/server` con FIND-1168. **SKILLS_CARGADAS:** `writing-plans`, `systematic-debugging`, `performance-optimization`, `unified-review`.

### Task 3: FIND-1160 — Contrato Node/TS (`any` en index.d.ts)

- **Verificación real:** ✅ CÓDIGO-REAL (7/7 premisas) con peor estado del afirmado — 8 `any` (`index.d.ts:780,791,801,808,815,821,827,836`); el contrato no typechequea solo: 6 tipos no declarados → 8×TS2304 (`:837-882`); `distance_metric` divergente (native `"euclidean"` `lib.rs:2278-2283` vs WASM `"Euclidean"` `wasm/src/lib.rs:248-251`); TS sin taxonomía `{code,message,hint}` (`errors.ts:7-13` vs `ERROR_HANDLING.md:44-45,208,343`); ESM-only por decisión JS-01; vendor sin check de versión (`vendor-native.mjs:32-46`, hoy difiere 848 vs 884 líneas); `Client` sync vs `NativeVantaDB` async.
- **Medición:** `rg -c ":\s*any\b" vantadb/native/index.d.ts` → 8; `npx tsc --noEmit --strict index.d.ts` → 8×TS2304.
- **Gate Justificación:** `any` es 🔴 bloqueante (Apéndice V); el drift del vendor es real y `npx tsc --noEmit` en `vantadb/ts` ya falla con 4×TS2305.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `index.d.ts` es generado por napi: se corrige en tipos Rust, no a mano · 2. `vantadb/native` no tiene tsconfig · 3. `vendor/` es build output gitignored (difiere por máquina).
- **Pre-mortem:** editar el generado a mano; medir contra un vendor stale; romper 89 tests TS.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (taxonomía de error) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | editar generado | corregir en Rust + regenerar | review |
  | 🟡×🔴 | vendor drift | check de versión en vendor script | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | tipar en Rust | pendiente | tsc |
- **Notas:** `buildSearchRequestBase` (`guards.ts:208`), `fromNativeError` (`errors.ts:270`), `_mapRecord` (`guards.ts:169`); `MemoryRecord` duplicado en frontera (`types.ts:108` vs `index.d.ts:72`). **SKILLS_CARGADAS:** `api-and-interface-design`, `code-review-and-quality`, `vantadb`.

### Task 4: FIND-1163 — Persistencia OPFS del WASM

- **Verificación real:** ✅ CÓDIGO-REAL parcial con parte refutada — `estimate()` **ya existe** (`opfs.rs:590-613`); `persist()` no existe (0 hits); el auto-save ya es opt-in con hooks `visibilitychange`+`pagehide` (`opfs_bridge.js:155-156`), `beforeunload` no se usa; duplicación real (`opfs_bridge.js:13-57` vs `opfs.rs:104-197`); el gate `wasm-test` es `continue-on-error: true` (`ci-rust.yml:1849-1877`).
- **Medición:** `rg -n "storage.persist|beforeunload" vantadb/wasm/src` → 0; `rg -c -i quota vantadb/wasm/tests/wasm_tests.rs` → 0.
- **Gate Justificación:** `QuotaInfo`/`QuotaExceededError` (`opfs.rs:7-70`), `estimate_quota` (`:590`), `check_quota_before_write` (`:620`) y `enable_auto_save`/`try_auto_save` (`lib.rs:1074-1140`) ya están implementados.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `beforeunload` no permite awaits async · 2. `persist()` puede no-op según navegador · 3. borrar helpers JS rompe consumidores npm.
- **Pre-mortem:** depender de `beforeunload`; duplicar el bridge; test e2e con Chrome bundled sin OPFS.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (persist real) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | pérdida de datos al cerrar | hook correcto + test | e2e |
  | 🟡×🟠 | romper npm | deprecación aditiva | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | persist + dedup | pendiente | wasm-pack |
- **Notas:** 78 `#[wasm_bindgen_test]` + 41 tests en `lib.rs:2978`; e2e `e2e/e2e-persistence.mjs` (OPFS no en chromium bundled); `append_file` reescribe entero (`opfs.rs:529-544`, ponytail declarado). **SKILLS_CARGADAS:** `systematic-debugging`, `writing-plans`, `test-driven-development`, `playwright-cli`.

### Task 5: FIND-1164 — Hardening del MCP (9 ítems)

- **Verificación real:** ✅ CÓDIGO-REAL (9 ítems heterogéneos) con 1 refutado — `server.json` sin `packages`/`remotes` (`:1-22`); stdio sin tope (`server.rs:532-549,1002`); no existe tool `similar_to_key`; 17 `unwrap_or("")` exactos; timeout no cancela `spawn_blocking` (MOD-11 H5, `server.rs:820-827`); `total_bytes` aproximado por `Debug` (`tools.rs:3175-3187`). **Refutado:** la feature `sysinfo` sí se usa (`proxy::is_pid_alive`, `proxy.rs:92-100`, `Cargo.toml:39`).
- **Medición:** `rg -c 'unwrap_or\(""\)' vantadb-mcp/src` (suma 17); `rg -n '"packages"|"remotes"' server.json` → 0.
- **Gate Justificación:** MOD-11 (cerrado) ya decidió H5/H6 como *documentar*: no reabrir sin motivo; el bench MCP existe (`benchmarks/mcp_profile_bench.py`, FIND-674).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. 9 ítems en una fila → conviene split · 2. `unwrap_or("")` en attest silencia args malformados → respuesta engañosa · 3. reabrir decisiones de MOD-11.
- **Pre-mortem:** arreglar el ítem refutado; mezclar hardening con ergonomía; sin test de deadline.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (split) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | respuesta engañosa | `invalid_params` en vez de default | review |
  | 🟡×🟠 | reabrir MOD-11 | solo ítems no decididos | kickoff |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | triage y split | pendiente | nextest |
- **Notas:** `handlers/tools.rs` 3200+ líneas (god-match); patrón de deadline `tests/find782_probe_deadline.rs`. **SKILLS_CARGADAS:** `vantadb-mcp`, `systematic-debugging`, `writing-plans`, `documentation-skill`.

### Task 6: FIND-1156 — IQL: deudas de documentación y semántica

- **Verificación real:** ✅ CÓDIGO-REAL parcial (3 de 8 sub-ítems ya resueltos) — `PROFILE` descarta brazos del WHERE (`planner.rs:460-466`, documentado `IQL.md:361-362`); techo LIMIT/ventana ANN ya documentado (`IQL.md:120,279-286`); `WITH TEMPERATURE` sin efecto (`governor.rs:90-94`, `executor.rs:888-901`); agregados avanzados ya existen (`980643e69`, `IQL.md:172-255`) salvo sobre expresiones (`grammar.rs:619-649`); **fuzz de `parse_statement` ya existe** (`fuzz_targets/fuzz_parser.rs:22`, corre en CI); cobertura de `PhysicalTextFilter` débil (`physical_plan/filter.rs` sin `#[cfg(test)]`); `IQL.md:11,729` cita `src/parser/mod.rs` (la gramática vive en `grammar.rs`/`lexer.rs`); `full_vector_from_bytes` `pub` (`index_port.rs:314`, `public-api.txt:4126`).
- **Medición:** `rg -n "WITH TEMPERATURE" src/governor.rs src/executor.rs`; `rg -n "src/parser/mod.rs" docs/api/IQL.md` → `:11,:729`.
- **Gate Justificación:** el precedente FIND-545 ya concluyó que el rename es cambio de superficie pública (Gate D) y no se hizo.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. rename exige deprecación + refresco de public-api · 2. `PROFILE` descarta brazos en silencio · 3. FIND-1133 toca el mismo `IQL.md`.
- **Pre-mortem:** reabrir el fuzz ya hecho; cambiar semántica de PROFILE sin test; rename sin deprecación.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (rename o deprecar) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | cambio de superficie | deprecación + public-api | review |
  | 🟡×🟠 | silencio de PROFILE | warn en runtime | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | docs + tests | pendiente | nextest |
- **Notas:** `optimize_and_compile_with` ~378 líneas (`planner.rs:353-730`, V.4 🟡); `PhysicalAggregate::open` ~118 (`aggregate.rs:295-412`). **SKILLS_CARGADAS:** `documentation-skill`, `writing-plans`, `systematic-debugging`.

### Task 7: FIND-1161 — Deuda del SDK Python

- **Verificación real:** ✅ CÓDIGO-REAL con cifras obsoletas — `remove_edge` ausente (0 matches); LRU por `repr()` de capacidad 64 (`convert.rs:50-56,759-761`); context manager sync existe (`lib.rs:2903,2914`) pero no está en el stub ni hay test; faltan **8** métodos en `AsyncClient` (la fila dice 6): `code_index, embed_texts, embedding_health, forget, memory_node_id, parse, recover_archived_nodes, verify_export_integrity`; `query_structured` ya está documentado (`PYTHON_SDK.md:929-952`) → sub-ítem refutado; mypy ausente.
- **Medición:** `py -3.11 -B -c "...dir(Client) vs dir(AsyncClient)..."` → 8; `rg -c "__enter__|__exit__" vantadb-python/*.pyi` → 0.
- **Gate Justificación:** `test_stub_drift.py:283` ya compara firma nativa vs stub con `inspect.signature`; `PYTHON_SDK.md` es la doc única.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. el `.pyd` stale da falsos verdes en `test_stub_drift` · 2. `convert.rs` compartido con FIND-1138 (secuenciar) · 3. `AsyncClient.search` 35 líneas/15 args.
- **Pre-mortem:** documentar el sub-ítem ya hecho; duplicar firmas sync↔async a mano; medir con wheel stale.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (generar async) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | drift sync/async | generación o test de paridad | CI |
  | 🟡×🟠 | wheel stale | rebuild antes de medir | local |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | alinear stub + tests | pendiente | pytest |
- **Notas:** FIND-1170 va después; no paralelizar tareas del mismo directorio (`meta.md:119`). **SKILLS_CARGADAS:** `systematic-debugging`, `writing-plans`, `test-driven-development`, `documentation-skill`.

### Task 8: FIND-1165 — Hardening de vanta-proxy (6 ítems)

- **Verificación real:** ✅ CÓDIGO-REAL (6/6) — guard en `server.rs:131` usa solo `config.upstream` mientras el routing usa `upstreams_resolved()` (`:219`, `config.rs:75-81`); sin `DefaultBodyLimit` (axum 0.8 → 2 MB por defecto; handlers extraen `Bytes`); `forward.rs:151-156` solo timeout total, sin `connect_timeout`, backoff sin jitter (`:30-37`), `forward_with_failover` reenvía `body.clone()` a cualquier método (`:249-255`); `PROXY.md:281` cita líneas movidas y omite `VANTADB_ENCRYPTION_KEY`; `auth.rs:123-124` dice «constant time» pero resuelve por `HashMap` (`:136,143,160`); sin validación de esquema https (`config.rs:283-295,364-386`).
- **Medición:** `rg -n "DefaultBodyLimit|connect_timeout" vanta-proxy/src` → 0; `grep -c '\.route(' vanta-proxy/src/server.rs`.
- **Gate Justificación:** `UpstreamConfig::points_at_self` + `split_host_port` (`config.rs:364-386`, tests `:406-441`) y `is_retryable_status`/`backoff_delay` (`forward.rs:26-37`) ya existen.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. reintentar POST tras 429/5xx puede duplicar efecto/coste · 2. `DefaultBodyLimit` explícito debe cubrir conversaciones >2 MB sin romper SSE · 3. separar connect/read puede cortar streams largos.
- **Pre-mortem:** jitter que rompe tests de valores exactos; body limit que rompe SSE; guard que rompe tests con upstream no-self (`server.rs:1327-1332`).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (política de retry POST) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | doble efecto en POST | no reintentar no-idempotentes | review |
  | 🟡×🟠 | SSE roto | test de stream largo | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | 6 fixes + tests | pendiente | nextest |
- **Notas:** 19 suites en `vanta-proxy/tests/`; `server.rs` 1301 líneas (god file); `send_once`/`forward_with_failover` 5 args (V.4). **SKILLS_CARGADAS:** `test-driven-development`, `security-and-hardening`, `systematic-debugging`.

### Task 9: FIND-1166 — vanta-memory: orquestadores solapados y contratos

- **Verificación real:** ✅ CÓDIGO-REAL (3 de 4; cifra del 50 % refutada) — 3 orquestadores solapados (`pipeline_manager.rs:40`, `stateful_pipeline_manager.rs:17`, `pipeline_factory.rs:15,25`); cursor L0 sin contrato single-writer declarado (`l0_recorder.rs:358,490`, solo el marcador en `:570-573`); `global_llm_concurrency` consumido como `let _llm_cap` (`ingest/merge.rs:252`); `sanitize.rs` re-exporta 9 símbolos (3 implementados) y **sí se consumen** por fachada (7 ficheros) → no es código muerto; el «50 %» no es reproducible con ninguna medida obvia.
- **Medición:** `rg -c '^' vanta-memory/src/utils/sanitize.rs` → 774; `rg -n "_llm_cap" vanta-memory/src/ingest/merge.rs` → `:252`.
- **Gate Justificación:** el harness de concurrencia existe: `ScriptedRunner` con `max_concurrent/in_flight` (`tests/ingest.rs:45-74`) y `merges_run_serially_one_page_at_a_time` (`:215`); lock de sesión `pipeline_worker.rs:292-309,352-353` con TTL.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. consolidar managers: `StatefulPipelineManager` solo lo usa un test y `PipelineFactory` no tiene caller productivo · 2. el merge serial es decisión declarada (D1 sync): un bench antes/después no tendría «after» · 3. lock con TTL liberado antes de `settle`.
- **Pre-mortem:** documentar un contrato que el código no cumple; borrar re-exports usados; medición del 50 % inventada.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (contrato del cursor) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | romper re-exports | grep de consumidores antes | review |
  | 🟡×🟠 | contrato falso | test que pinne el single-writer | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | consolidar + doc | pendiente | nextest |
- **Notas:** `record_turn_with_options` ~150 líneas (`l0_recorder.rs:346-499`, V.4); `#[allow(unused_imports)]` en la fachada (`sanitize.rs:20`). **SKILLS_CARGADAS:** `writing-plans`, `code-simplification`, `performance-optimization`, `cargo-nextest`.

### Task 10: FIND-1167 — Benchmarks: clasificación y calidad

- **Verificación real:** ✅ CÓDIGO-REAL en sustancia con 2 desvíos — U-139 `N_DOCS=1000` (`hybrid_queries.rs:22`), recall solo textual (`:146-186`); U-140 6 `generate_vectors` en 5 ficheros cuando ya existe `gen_f32` en `benches/common/mod.rs:65`; U-141 **parcialmente refutada**: FIND-666 ya sustituyó la clave fija por 1024 claves Zipf (`stress_test.rs:24-27,60-62`), sigue sin escritura/concurrencia; U-142 sin micro-bench BFS/DFS; U-143 `canonical_p99.rs` sin nota de RAM; U-144 `param_sweep.rs:37` paniquea; U-148 `.gitignore:160` (no 159/161) es el de datasets; U-149 tests `sdk_score_parity`/`hybrid_fusion_quality` inexistentes; U-137 **11** benches sin workflow (no 12) y el puntero `BENCHMARKS.md:3853-3879` está obsoleto.
- **Medición:** cruce `[[bench]]` de Cargo.toml contra `--bench` en workflows → 11 (`backend_compare, hnsw_recall_ef, hnsw_delete, vfile_search, batch_txn_overhead, sparse_hot_path, encrypted_p99, purge_expired, memory_governance, code_index, crash_recovery`).
- **Gate Justificación:** `benches/common/mod.rs` ya centraliza `gen_f32` (`:65`), `apply_fixed_profile` (`:43`), `write_metric_json` (`:203`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. solape con FIND-666 (cerrada): no re-hacer · 2. `hybrid_queries`/`param_sweep` dependen de datasets no versionados · 3. versionar BEIR interactúa con `.gitignore` de datasets.
- **Pre-mortem:** duplicar `gen_f32`; medir con datos no versionados; panic en carga de dataset.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (qué benches versionar) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | datasets gigantes en git | decidir política con FIND-1172 | kickoff |
  | 🟡×🟠 | benches sin medir | workflow o marcar como manual | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | dedupe + workflow | pendiente | cargo bench |
- **Notas:** `benches/common/mod.rs:14` allow `dead_code`; `stress_test.rs:1-2` y `param_sweep.rs:1-2` allow clippy blanket. **SKILLS_CARGADAS:** `performance-optimization`, `test-driven-development`, `vantadb`.

### Task 11: FIND-1157 — Doc drift de contratos core (11 sub-hallazgos)

- **Verificación real:** ✅ CÓDIGO-REAL (11 ítems) con matices — `STORAGE_FORMATS.md:27-28,44,49` publica WAL cifrado 4 y VantaFile 3, el código tiene **5** (`wal.rs:65`) y **4** (`vfile.rs:98`); «bitemporal» es valid-time (`UPGRADE.md:89-97`; transaction-time diferido a v1.0, `ADR-0046:105`); versión 0.10.0 vs tag v0.9.0 vs `Formula/vantadb.rb:28` = 0.9.0; `CONFIGURATION.md:267` dice `rate_limit_rpm: 100` vs default 600 (`config.rs:682,1392`); `VantaConfig` residual en 3 docs aunque el tipo no existe; `ARCHITECTURE.md` sellada v0.8.0; `COMPATIBILITY.md:29` vs `:52` se contradicen; README GraphRAG vs Frozen; bloque «Cursor / Windsurf / OpenCode» con `mcpServers` (OpenCode usa `mcp`); `missing_docs = "allow"`. No existe test doc↔constantes.
- **Medición:** `rg -n 'ENCRYPTED.*VERSION: u16' src/wal.rs src/storage/vfile.rs docs/api/STORAGE_FORMATS.md`; `rg -n 'rate_limit_rpm' docs/user/operations/CONFIGURATION.md src/config.rs`.
- **Gate Justificación:** el molde exacto existe: `scripts/docs/check-encryption-claim.mjs` (gate doc↔código con `--self-test`), `check-packaging-versions.mjs`, wiring en `docs-gates.yml:411-497`.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. la fila excede su Contrato (`docs/api/` · `docs/user/`): ARCHITECTURE.md, README, Cargo.toml, mcp_init.rs y lints quedan fuera → decidir subfilas · 2. las líneas rotan · 3. no tocar menciones históricas en ADRs/avances.
- **Pre-mortem:** reescribir historia; gate que no valida constantes reales; duplicar el gate de encryption.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (subfila de fuera de contrato) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | doc vuelve a derivar | gate doc↔código con self-test | CI |
  | 🟡×🟠 | historial reescrito | excluir ADRs/avances | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | corregir + gate | pendiente | node |
- **Notas:** FIND-1158 comparte rutas docs; FIND-1135 comparte corpus; el residuo de claims perf va a FIND-1174. **SKILLS_CARGADAS:** `documentation-skill`, `documentation-and-adrs`, `source-driven-development`.

### Task 12: FIND-1162 — MSRV desalineado en workspaces aislados

- **Verificación real:** ✅ CÓDIGO-REAL con alcance ampliado — `vantadb/native/Cargo.toml:5` = 1.94.1; raíz `Cargo.toml:755` = 1.95.0; `rust-toolchain.toml:2` = 1.95.0. Native es workspace propio (`:13` `[workspace]`), no hereda. **5 manifests** desalineados: `providers/{openai,ollama,litellm}` = 1.94.1 y `vantadb/wasm/threads-kernel` = «1.94».
- **Medición:** `rg -n 'rust-version' -g Cargo.toml .` → 5 valores distintos.
- **Gate Justificación:** el job `msrv` (`ci-rust.yml:1616-1652`) usa 1.95.0 vía `rust-setup` (FIND-701) pero **no cubre native** (workspace separado con su lock). No se puede bajar la raíz a 1.94.1: croaring/sysinfo exigen 1.95 (FIND-705).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. doc stale que confunde el verify (`release-ci.md:26`, `CI_POLICY.md:71,576`) · 2. decidir alcance (¿solo native?) · 3. native lo consume ci-fleet/ci-electron/release-npm.
- **Pre-mortem:** bajar la raíz a 1.94.1; cambiar solo native y dejar providers; sin job de check para native.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | MSRV falso | `cargo +1.95.0 check` en el job | CI |
  | 🟡×🟠 | drift doc | corregir las 5 citas | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | alinear + job | pendiente | cargo check |
- **Notas:** `release-ci.md` §3 (MSRV del build ≥ rust-version); precedentes FIND-1064/705/701. **SKILLS_CARGADAS:** `constraint-driven-development`, `source-driven-development`, `ci-cd-and-automation`.

### Task 13: FIND-1168 — Observabilidad y hot paths

- **Verificación real:** ✅ CÓDIGO-REAL (7/8; spans parcial) — label con path crudo (`middleware.rs:478`, citado como 459/470 en el review); Prometheus opt-in (`vantadb-server/Cargo.toml:80`); buckets HTTP saturan ~1 s (`registry.rs:894-902`: `exponential_buckets(0.5, 2.0, 12)` → techo 1024 ms); `SearchProfile` no-op en release (`profile.rs:67-80`); `cache_warmer` O(n²) (`:157-177`); read path materializa (`get.rs:755-758,785,802`). Spans: el span `http_request` sí existe (`middleware.rs:483`); falta evidencia de hot paths sin span.
- **Medición:** `rg -n "exponential_buckets" src/metrics/core/registry.rs` → `:894-902`; `rg -n "req.uri().path()" src/server/middleware.rs` → `:478`.
- **Gate Justificación:** `MS_BUCKETS` ya corregido (`registry.rs:26-29`, FIND-1016) es candidato a sustituir `http_buckets()`; módulo `probe` de `get.rs` (FIND-932) para timers.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. cambiar label a `MatchedPath` altera series (dashboards/alertas) · 2. cambiar buckets rompe `histogram_quantile` calibradas · 3. `node.clone()` a `Arc`/Cow toca el contrato de `UnifiedNode`.
- **Pre-mortem:** cambiar labels sin migración de dashboards; optimizar O(n²) sin medir; romper la semántica de propiedad.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (spans faltantes) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | dashboards rotos | mantener label viejo un release | review |
  | 🟡×🟠 | sin flamegraph | generar antes/después | bench |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | medir y corregir | pendiente | cargo test |
- **Notas:** tests `registry.rs:1356,1467`, `cache_warmer.rs:355-663`, `get.rs:1029-1085`; `route` miente (es un path). **SKILLS_CARGADAS:** `observability-and-instrumentation`, `performance-optimization`, `systematic-debugging`.

### Task 14: FIND-1170 — Lote de adaptadores de integraciones

- **Verificación real:** ✅ CÓDIGO-REAL (8/9 ítems) — READMEs prometen BM25 en 5 adaptadores pero `langchain/vectorstore.py:274-275` exige embedding; `count_documents` sin filtros (`haystack/...:384`); `__version__` 1/9; `None` en `__all__` de langchain; crewai importa `pydantic` sin declararlo (`pyproject.toml:25-28`); `letta-client` declarado sin importar (`letta/pyproject.toml:27`); matriz no corre en PR (`ci-fleet.yml:337`); techos viejos (`integrations/README.md:39-56`); `demo-acceptance` pinea `langgraph>=1,<2` (`demo-acceptance.yml:147`); mem0 `update_memory`/`delete_namespace` no implementados (SDK 0.5.0).
- **Medición:** `rg -l '__version__' integrations/*/vantadb_*/__init__.py` → 1; `python -m pytest integrations/test_pins.py --collect-only -q` → 19.
- **Gate Justificación:** `vantadb_shared.EmbeddingVectorStore` (`integrations/vantadb_shared/__init__.py:31`), gate `integrations/test_pins.py` y la matriz `compat-matrix` ya existen.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `compat-matrix` no puede ser required check (FIND-791/787/765) · 2. la matriz solo varía el paquete framework · 3. entorno local Python 3.14.7 vs CI 3.11 y SDKs faltantes.
- **Pre-mortem:** romper pins; borrar dependencia «muerta» que otros usan; marcar la matriz required.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (trigger PR) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | matriz no corre | agregador con nombre literal | CI |
  | 🟡×🟠 | deps ocultas | declarar en pyproject | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | 9 fixes + matrix | pendiente | pytest |
- **Notas:** 192 funciones de test en 9 suites; `langchain` 47, `mem0` 44. **SKILLS_CARGADAS:** `ci-cd-and-automation`, `python-packaging`, `source-driven-development`.

### Task 15: FIND-1158 — Rutas de docs inexistentes

- **Verificación real:** ✅ CÓDIGO-REAL (2/3) con la 3ª parcialmente refutada — `PUBLISH.md:422` cita `docs/CHANGELOG.md` (no existe; el real es raíz `CHANGELOG.md`); `progreso/SKILL.md:6,10` dice `docs/avance` (no existe; canónico `docs/dev/avance`, la propia skill lo dice en `:19`); `src/node.rs` no existe, pero `DistanceMetric`/`SparseVector` están en `src/node/vector_data.rs:11,30` (re-exportados en `node/mod.rs:24`); `ADR-0011` es `superseded` por `ADR-0058`.
- **Medición:** `Test-Path docs/CHANGELOG.md` → False; `Test-Path CHANGELOG.md` → True; `rg -n 'docs/avance' .opencode/skills/progreso/SKILL.md`.
- **Gate Justificación:** `check-links.mjs` solo escanea links markdown en prosa: las 3 rutas stale son inline-code y no las detecta.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `docs/CHANGELOG.md` aparece en 32 ficheros, casi todos históricos → no reescribir en masa · 2. editar ADR-0011 choca con su nota de registro histórico · 3. `check-links` no cubre code spans.
- **Pre-mortem:** corregir en historial; reescribir el ADR superseded; cambiar solo un sitio de 32.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | rutas stale en historial | solo vigentes | review |
  | 🟡×🟠 | gate ciego | ampliar check-links a code spans | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | corregir 3 rutas | pendiente | node |
- **Notas:** molde `docs/dev/tasks/complete/FIND-399.md` (reparación de links). **SKILLS_CARGADAS:** `documentation-skill`, `progreso`, `writing-plans`.

### Task 16: FIND-1169 — Lote CI y docs del release

- **Verificación real:** ✅ CÓDIGO-REAL con 2 matices y 1 refutada como «2 sitios» — `release.yml:148-151` warning + exit 0; `release-plz.toml:32-34` cita módulos upstream en un comentario; `release-verify.yml:12` solo dispatch con cron desactivado; **hay 5 toolchains nightly flotantes** (`ci-rust.yml:291,443,1668,2112,2257`) y 3 pinneados (`507,624,2383`), no 2; `SECURITY.md:7` dice 0.9.x vs 0.10.0; conteos MCP stale en `Backlog-negocio.md:121`; y `a840490` **existe en el repo `.opencode`**, no está perdido.
- **Medición:** `rg -n '^\s*toolchain:\s*nightly\s*$' .github/workflows/ci-rust.yml` → 5; `git cat-file -e a840490` (fatal) vs `git -C .opencode cat-file -e a840490` (OK).
- **Gate Justificación:** el pin `nightly-YYYY-MM-DD` ya existe en el repo; el patrón «derivar del código, no literal» aplica al conteo MCP (`MCP.md:264-276`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. 7 ítems heterogéneos en una fila · 2. reactivar el cron de `release-verify` depende de un publish previo (FIND-1117) · 3. decidir qué repo es la fuente para U-167.
- **Pre-mortem:** pinear nightly y romper un job que dependía del flotante; reactivar cron sin release; cerrar U-167 sin decidir repo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (fuente de U-167) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | pinear nightly rompe | pinear y correr el job | CI |
  | 🟡×🟠 | cron sin release | solo tras FIND-1117 | kickoff |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | 7 ítems | pendiente | actionlint |
- **Notas:** `actionlint` instalado; `gen-index.mjs --check` exit 0 hoy (1297 docs). **SKILLS_CARGADAS:** `ci-cd-and-automation`, `systematic-debugging`, `documentation-skill`.

### Task 17: FIND-1171 — Providers (openai/ollama/litellm)

- **Verificación real:** ✅ CÓDIGO-REAL en su mayoría con 2 sub-claims stale — key sin validar (`openai/src/python.rs:89,102`); LiteLLM resuelve entorno sin documentar (`litellm/src/python.rs:46-47,114`); **0 hits de redacción** en `providers/`; upsert silencioso por `as_nanos` (`openai:231-237`, `litellm:289-295`, `ollama:220-226`); `cargo audit` solo corre en la raíz (`ci-rust.yml:2010`) y el OSV multi-lockfile no incluye `providers/*/Cargo.lock` (`:2047-2055`); sin budget/audit/retries (timeout sí como arg); stubs/README **no** están stale (los 3 `.pyi` listan todos los métodos y hay tabla API); sin tests de key única ni redacción (solo sanity `include_str!` `openai:343-403`).
- **Medición:** `rg -c 'redact' providers` → 0; duplicación medida **75.7 %** (306/404 líneas de openai presentes en los otros dos), no ~85 %.
- **Gate Justificación:** `providers/shared_py.rs` ya es módulo común (`#[path="../../shared_py.rs"]`, `python.rs:9-10`) con `err_to_py` (`:69-100`) y `validate_batch_size`/`batch_slices` (`:257-274`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. providers fuera del workspace por crash del linker MSVC (`ci-rust.yml:1905-1906`) → el crate común debe ser manifiesto standalone · 2. pytest con `importorskip` se salta en silencio sin wheel · 3. churn de locks.
- **Pre-mortem:** crear un crate común que rompe el build MSVC; tests que se saltan solos; cambiar locks sin sincronizar.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (crate común, publicación) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release ✅ (depende de FIND-333, fuera del batch).
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | keys en claro | validar + redactar + test | CI |
  | 🟡×🟠 | crate común no standalone | probar con el linker real | CI MSVC |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | dedupe + hardening | pendiente | pytest |
- **Notas:** LOC 404/408/401 + shared_py 339; `new()` ~30 líneas (`openai:86-117`); campo muerto `timeout` (`openai:31-33`). **SKILLS_CARGADAS:** `test-driven-development`, `incremental-implementation`, `doubt-driven-development`.

### Task 18: FIND-1159 — Normalizar estado de task files

- **Verificación real:** ✅ CÓDIGO-REAL con censo no reproducible — 30 task files sin `status:` (coincide), 29 `in-progress` + 1 `in_progress` (coincide), doble frontmatter 5 (fila: 6), `active`+COMPLETED en cuerpo 32 (fila: 33); el «284 vs 61» no se reproduce: `Backlog.md:18` declara 121 filas abiertas recalculadas 2026-12-21 y 284 es histórico.
- **Medición:** script del digest (conteos sobre `docs/dev/tasks/**/*.md`).
- **Gate Justificación:** `backlog-format.md` define el esquema del Backlog (§3: los task files no se rigen por él); `check-harness-contract.mjs` ya valida status de task files (`:1493-1548`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. FIND-1113 puede mover `tasks/{complete,closed}` a `docs/archive/` → blancos móviles, va antes · 2. `Backlog.md` sucio y compartido (FIND-792) · 3. cambiar el vocabulario `status:` puede romper el archivado de `campaign_update_task_state`.
- **Pre-mortem:** añadir `status:` a los 30 y cambiar su clasificación activa/terminal; normalizar sobre un árbol a punto de moverse; romper el parser H-05.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (vocabulario canónico) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | mover el árbol mientras se normaliza | FIND-1113 antes | wave |
  | 🟡×🟠 | romper el archivado | mantener vocabulario aceptado por el parser | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | normalizar | pendiente | check-harness |
- **Notas:** `master-index.md` y `gen-index` como índices; 113 task files en `docs/dev/tasks/`. **SKILLS_CARGADAS:** `documentation-skill`, `progreso`, `campaign-executor`.

---

## Notas del run

- **Criterio de selección:** mismo lote de 108; este plan toma las 18 siguientes por prioridad. Excluidas por respuesta del usuario: `FIND-272`, `FIND-333`.
- **Reordenamiento por Paso 0:** `FIND-1157` antes de `FIND-1158`; `FIND-1161` antes de `FIND-1170`; `FIND-1153`/`FIND-1113`/`FIND-1125`/`FIND-1133`/`FIND-1146`/`FIND-1117` (planes previos) antes de sus dependientes.
- **Premisas re-definidas:** `FIND-1155`, `FIND-1156`, `FIND-1159`, `FIND-1160`, `FIND-1161`, `FIND-1162`, `FIND-1163`, `FIND-1164`, `FIND-1167`, `FIND-1169`.
- **Plan 5/6** de la serie `2026-12-21-batch-0N-*`.
