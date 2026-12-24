---
title: "Plan de ejecución: Batch 3/6 — storage, WAL e índices"
kind: plan
status: completed
description: "Tercer lote (18 tareas) del plan-batch: WAL/durabilidad (FIND-1120/21/22/23/26), locks (FIND-1124), índices (FIND-1125/27/28/29/30/31/32), executor (FIND-1133/34), corpus de bindings (FIND-1135), MGR-23 y EGO-13. Paso 0 verificado por subagente read-only por tarea."
---

# Plan de Ejecución: Batch 3/6 — storage, WAL e índices

> **Campaign ID:** c113d5c4-22f1-4258-b836-70d1fc7f8b78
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

Status: ⬇️ downhill = 18 steps pendientes · ⬆️ uphill = 0 incógnitas abiertas

> **Premisas re-definidas por el Paso 0:** `MGR-23` (spec restaurada en el árbol; falta Cierre MGR), `EGO-13` (Float32Array ya entregado; «zero-copy» inexacto), `FIND-1129` (`nlist` es √n+1), `FIND-1133` (tabla de diferencias ya escrita en FIND-565), `FIND-1135` (dos nombres sí existen: `recorded_at_ms`, `VantaValue`), `FIND-1136` (plan 4).

## Tasks

> **Nota de waves:** `docs/dev/Backlog.md` es artefacto de cierre serializado y no cuenta como conflicto. Conflictos reales: `src/init.rs` (1121/1122), `src/physical_plan/vector.rs` (1125/1131/1132), `src/executor.rs` (1133/1134).

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| MGR-23 | 0 | `docs/dev/research/mgr-23-24-memoria-proyecto.md`, `vanta-memory/src/core/hooks/auto_recall.rs` | MGR-01, MGR-07 (planes previos) | `cargo nextest run --profile audit -p vanta-memory --test dreaming` + `-p vantadb-mcp --test dream_tests --test skills_tests` | `docs/dev/tasks/MGR-23.md` | 4d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1120 | 0 | `src/wal.rs` | FIND-1118 (Plan 1) | `cargo nextest run --profile audit -p vantadb -E 'test(/wal/) or test(/rotate/) or test(/checkpoint/)'` | `docs/dev/tasks/FIND-1120.md` | 2d | 🟡 | 🟠 Media | 🟥 | ✅ COMPLETED |
| FIND-1121 | 0 | `src/wal_sharded.rs`, `src/storage/engine/init.rs` | FIND-1052 (decidida), FIND-1118 | `cargo nextest run --profile audit -p vantadb --lib -E 'test(/wal/)'` + `--test durability_recovery` | `docs/dev/tasks/FIND-1121.md` | 2d | 🟡 | 🟠 Media | 🟥 | ✅ COMPLETED |
| FIND-1123 | 0 | `src/storage/engine/txn.rs`, `tests/storage/crash_injection.rs`, `src/bin/crash_helper.rs` | FIND-1120 (misma matriz SyncMode) | `cargo nextest run --profile audit -p vantadb --test crash_injection --ignore-default-filter` + `-E 'test(txn_crash)' --ignore-default-filter` | `docs/dev/tasks/FIND-1123.md` | 2d | 🟡 | 🟠 Media | 🟥 | ✅ COMPLETED |
| FIND-1126 | 0 | `src/node/vector_data.rs`, `docs/dev/reviews/` (revisión escrita) | — | `cargo nextest run --profile audit -p vantadb -E 'test(mmap_full) or test(similarity_mmap)'` | `docs/dev/tasks/FIND-1126.md` | 1d | 🟢 | 🟠 Media | 🟨 | ✅ COMPLETED |
| EGO-13 | 0 | `vantadb/native/src/lib.rs` | EGO-15 | `cargo check -p vantadb-node` + `node bench/bench-typed-vectors.mjs` | `docs/dev/tasks/EGO-13.md` | 2sem | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1122 | 1 | `src/storage/engine/init.rs` | FIND-1121 (mismo fichero) | `cargo nextest run -p vantadb --no-default-features --features fjall --test snapshot_certification` + wasm clippy | `docs/dev/tasks/FIND-1122.md` | 1d | 🟢 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1124 | 1 | `src/storage/engine/mod.rs`, `insert.rs`, `delete.rs`, `maintenance.rs` | FIND-1123 (tests crash-consistency antes del refactor) | `cargo bench -p vantadb --bench bench_concurrent` + `cargo nextest run --profile audit -p vantadb --test concurrency_primitives --test durability_recovery` | `docs/dev/tasks/FIND-1124.md` | 3d | 🟠 | 🟠 Media | 🟥 | ✅ COMPLETED (decisión medida: no tocar) |
| FIND-1127 | 1 | `src/index/graph/core.rs` | FIND-1124 (zona index) | `cargo nextest run --profile audit -p vantadb --test hnsw_recall_certification` + `--lib graph::tests` | `docs/dev/tasks/FIND-1127.md` | 2d | 🟡 | 🟠 Media | 🟥 | ✅ COMPLETED |
| FIND-1128 | 1 | `src/index/search/nearest.rs`, `src/index/distance/mapper.rs` | CORE-01 | `cargo nextest run --profile audit -p vantadb -E 'test(/index::search/) or test(/index::distance::mapper/)'` | `docs/dev/tasks/FIND-1128.md` | 2d | 🟡 | 🟠 Media | 🟥 | ✅ COMPLETED (decisión medida: no cablear; retiro diferido) |
| FIND-1134 | 1 | `src/executor.rs` | FIND-1133 (mismas líneas: esta primero) | `cargo nextest run --profile audit -p vantadb --lib -E 'test(executor::tests)'` + clippy + fmt | `docs/dev/tasks/FIND-1134.md` | 1d | 🟢 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1125 | 2 | `src/physical_plan/vector.rs` | FIND-1124 | `cargo bench -p vantadb --bench bench_concurrent` + `--bench hnsw_recall_ef` + `cargo nextest run --profile audit -p vantadb --lib physical_plan index::search` | `docs/dev/tasks/FIND-1125.md` | 2d | 🟡 | 🟠 Media | 🟥 | ✅ COMPLETED (decisión medida: no tocar en la fila; acortamiento real → FIND-1179 con GO) |
| FIND-1129 | 2 | `src/index/search/alternate.rs` | FIND-1046 (cerrada) | `cargo nextest run --profile audit -p vantadb -E 'test(ivf) or test(scann)'` + `cargo build --release --bench ivf_bench -j 1` | `docs/dev/tasks/FIND-1129.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED (decisión medida: rebuild perezoso; métrica IVF √n+1 y roundtrip SparseDot) |
| FIND-1130 | 2 | `src/index/flat.rs` | FIND-1125 (zona index) | `cargo nextest run --profile audit -p vantadb --lib index::flat --test dimension_mismatch` | `docs/dev/tasks/FIND-1130.md` | 1d | 🟢 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1133 | 2 | `src/parser/grammar.rs`, `src/parser/mod.rs`, `src/query.rs` | FIND-1134 (mismas líneas en executor) | `cargo nextest run --profile audit -p vantadb --test logic` + `-E 'test(parser)'` | `docs/dev/tasks/FIND-1133.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1135 | 2 | `docs/**` (corpus de mecanismos) | FIND-1136 (mutua; dirección elegida 1135→1136 en Plan 4) | `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs && node scripts/docs/gen-index.mjs --check && node scripts/docs/check-doc-examples.mjs` + `pwsh scripts/validate-docs-coverage.ps1` | `docs/dev/tasks/FIND-1135.md` | 1d | 🟡 | 🟠 Media | 🟩 | ✅ COMPLETED |
| FIND-1131 | 3 | `src/physical_plan/vector.rs` | FIND-1125, FIND-522 | `cargo nextest run --profile audit -p vantadb -E "test(parser) or test(vector)" --locked --build-jobs 2` | `docs/dev/tasks/FIND-1131.md` | 1d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1132 | 4 | `src/physical_plan/vector.rs` | FIND-1131 (mismo fichero) | `cargo nextest run --profile audit -p vantadb --test dimension_mismatch` + `--lib -E 'test(vector)'` | `docs/dev/tasks/FIND-1132.md` | 2d | 🟡 | 🟠 Media | 🟨 | ✅ COMPLETED |

### Task 1: MGR-23 — Memoria de proyecto PI-2 (ADRs, convenciones, skills)

- **Verificación real:** ✅ CÓDIGO-REAL parcial con parte refutada — la spec **está** en el árbol (`docs/dev/research/mgr-23-24-memoria-proyecto.md`, restaurada `0c5b0dd74`; §8 por `15d78da93`), y MGR-23 sigue sin Cierre MGR (§8 solo cierra MGR-24, `:204-206`).
- **Medición:** `git cat-file -e HEAD:docs/dev/research/mgr-23-24-memoria-proyecto.md; $LASTEXITCODE` → 0 (la fila decía 128).
- **Gate Justificación:** reutilizables ya existen: `auto_recall.rs:627-628` inyecta namespaces `adr/conventions/architecture`, `is_adr_superseded` (`:1166`), `README.md` de ADRs generado por `gen-index.mjs`, patrón dream/approve (`vantadb-mcp/src/dreams.rs`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. reabrir §8 (compartido con MGR-24) · 2. `docs/dev/_templates/adr.md` no existe aunque AGENTS.md Regla 5 lo cita · 3. `vanta-memory.md:352-356` afirma TEC-19 «Resultado ✅» pero `adr_propose/approve` no existen en código.
- **Pre-mortem:** Cierre MGR sin preguntas al owner; templates fantasma; afirmar tools inexistentes.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (alcance PI-2) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | reabrir §8 | no tocar MGR-24 | review |
  | 🟡×🟠 | tools fantasma | verificar antes de citar | cierre |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | evidencia + Cierre | pendiente | nextest |
- **Notas:** ADR collection = 70 `ADR-*.md` + `DECISIONS-NOT-TAKEN.md` (71 entradas); `src/skills.rs` 1096 líneas; `auto_recall.rs` 2324. **SKILLS_CARGADAS:** `documentation-skill`, `writing-plans`, `brainstorming`, `codebase-memory`.

### Task 2: FIND-1120 — Contrato de garantías del WAL

- **Verificación real:** ✅ CÓDIGO-REAL mayormente — sin aviso para `SyncMode::Never` (`maybe_sync` `wal.rs:1139-1156` no emite `warn!`), WAL rota pero no purga (`wal_sharded.rs:727-739`), escritor sin tope (`wal.rs:983,1052-1067`) vs lector cortado a 10 MB (`:1647,2233,2529`); `MAX_WAL_RECORD_BYTES` no existe.
- **Medición:** `rg MAX_WAL_RECORD_BYTES src/` → 0; `rg -n '10_000_000' src/wal.rs` → 4 hits.
- **Gate Justificación:** definirá la matriz Never/Periodic/Always que consumen FIND-1123 (crash tests) y la doc de durabilidad.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. purgar rompe wal-shipping (segmentos `.wal.` por infijo, `:1371-1372`) y PITR · 2. oversized hoy = `Corrupt` (`:2233-2238`) · 3. coordinar con FIND-1118 (mismo checkpoint).
- **Pre-mortem:** cap simétrico que confunde oversized con corrupto; purga sin política de retención; test que no matchea (`test(wal)` no matchea `test_auto_rotate_*`).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (retención, cap) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | romper shipping | declarar retención mínima | review |
  | 🟡×🟠 | test no matchea | filtro explícito con nombres | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | matriz + warn + tests | pendiente | nextest |
- **Notas:** comparte `wal.rs` con FIND-1035/1045/266/343; `maintenance.rs` con FIND-1118; harness `tests/storage/wal_resilience.rs` (Heavy). **SKILLS_CARGADAS:** `rust-write-tests`, `systematic-debugging`, `code-review-and-quality`.

### Task 3: FIND-1121 — Recovery duplicado y read_only sin replay

- **Verificación real:** ✅ CÓDIGO-REAL con matices — `ShardedWal::recover` existe con `#[allow(dead_code)]` (`wal_sharded.rs:632-633`) y solo lo llaman tests; `recover_state` reimplementa el replay inline (`init.rs:733-785`); read_only sin replay (`init.rs:498-500,682`) sin test que lo pinne.
- **Medición:** `rg -n "\.recover\(" src --glob '*.rs'` → 14 hits (13 tests + `wal.rs:4846`).
- **Gate Justificación:** dos rutas de recovery ya divergieron una vez (`1b8d6ce29`); `detect_shard_count` prefiere la inferencia sobre el sidecar (`:366-368`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. read_only sirve estado stale (pre-checkpoint) · 2. shard count que se encoge si se borra el shard mayor (pin `:2078`) · 3. sidecar sin versión.
- **Pre-mortem:** unificar replay y romper shards rotados; read_only con semántica no documentada; sin test del sidecar corrupto.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (replay único, read_only) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | estado stale en read_only | test que pinne la semántica | CI |
  | 🟡×🟠 | divergencia de replay | un solo punto `ShardedWal::recover` | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | unificar + test | pendiente | nextest |
- **Notas:** `wal.rs` 4910 líneas, `wal_sharded.rs` 2161; `MAX_VEC...` ponytail en `wal_sharded.rs:159-160`. **SKILLS_CARGADAS:** `systematic-debugging`, `rust-write-tests`, `code-review-and-quality`.

### Task 4: FIND-1123 — Crash entre apply y Commit de transacción

- **Verificación real:** ✅ CÓDIGO-REAL — `commit_transaction` aplica a los stores (`txn.rs:358-416`) y luego escribe el marcador `Commit` (`:504-506`); la ventana está reconocida y cubierta por la pasada undo de recovery (`init.rs:852-854`); es el diseño WAL v2 de RES-01, no un bug oculto.
- **Medición:** `rg -n "durability commit point" src/storage/engine/txn.rs` → `:506`.
- **Gate Justificación:** el harness de crash actual es insuficiente: `crash_helper` fija `SyncMode::Always` (`:23-26`) y usa `engine.insert()` (`:33`), nunca `commit_transaction`; el segundo test está `ignore` en Windows (`crash_injection.rs:151-154`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `SyncMode::Never` puede perder incluso el frame `Commit` → el oracle debe validar «prefijo acked», nunca todo · 2. muerte en Windows = `TerminateProcess` · 3. techo del recovery: registro plano tras txn parcial indistinguible (MOD-02).
- **Pre-mortem:** oracle que exige todo; olvidar vstore/HNSW (`validate_index()`); test lento que compila dentro de sí mismo (`crash_injection.rs:26-34`).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (oracle) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | oracle laxo | validar KV+vstore+HNSW | review |
  | 🟡×🟠 | test lento | target dedicado | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | crash_helper con txn | pendiente | nextest |
- **Notas:** `commit_transaction` ≈231 líneas (`txn.rs:298-529`, V.4 🟡); test in-process `tests/mod.rs:150`; failpoints `batch_atomicity.rs:4-11`. **SKILLS_CARGADAS:** `systematic-debugging`, `test-driven-development`, `writing-plans`.

### Task 5: FIND-1126 — Ciclo de vida del mmap f32 (revisión documental)

- **Verificación real:** ✅ CÓDIGO-REAL a medias con puntero refutado — el `unsafe` real es `src/node/vector_data.rs:176` (`align_to::<f32>()`), no `mapper.rs` (`:205-222` solo despacha); Miri **no** cubre el camino (`miri_*` de `mapper.rs:871-991` usan `MmapFull(None)`, que retorna antes).
- **Medición:** `rg -n "align_to::<f32>" src/node/vector_data.rs` → `:176`; `rg -n "fn miri_" src/index/distance/mapper.rs` → 2.
- **Gate Justificación:** la invariante es defendible (alineación del slice medio; todo patrón de 32 bits es f32 válido) pero la cobertura Miri declarada es falsa.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `dimensions()` (`:124-126`) calcula `len/4` sin cap ni chequeo, puede discrepar de `as_f32_slice` · 2. contenido del mmap mutable concurrentemente (checkpoint/sync) · 3. `flat.rs:227` confía en el raw len.
- **Pre-mortem:** revisión que repite la fila; test miri que no llega al unsafe; `len` no múltiplo de 4.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (cobertura real) · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | falso «cubierto por Miri» | test miri que llegue a `MmapFull(Some(..))` | CI miri |
  | 🟡×🟠 | dimensions() inconsistente | alinear con el cap de `as_f32_slice` | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | revisión + test | pendiente | nextest |
- **Notas:** `as_f32_slice` es choke point con 10 callers; miri: `cargo +nightly miri test -p vantadb ... -- miri` (`ci-rust.yml:2136-2137`). **SKILLS_CARGADAS:** `doubt-driven-development`, `code-review-and-quality`, `unified-review`, `documentation-skill`.

### Task 6: EGO-13 — Vectores tipados en napi (Float32Array)

- **Verificación real:** ✅ CÓDIGO-REAL parcial-refutada — Float32Array ya entregado (`35d8c7b65`): 14 usos en `vantadb/native/src` (no 0); líneas obsoletas (`get_f32_vec` `lib.rs:2389`, `PyBuffer` `vantadb-python/src/lib.rs:1072/1137`); el «cero-copia» es inexacto: `typed_vector` hace `slice.to_vec()` (`:2438`).
- **Medición:** `rg -c "Float32Array" vantadb/native/src` → 14; `rg -c "^\s*(it|test)\(" vantadb/native/tests` → 89.
- **Gate Justificación:** queda alinear doc/bench (el bench `bench-typed-vectors.mjs` existe pero `package.json:50` mapea `bench` a `bench-abi.mjs`) y corregir el claim zero-copy.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. docstring «zero-copy» falso (`:2421` vs `:2438`, patrón FIND-549) · 2. presión de GC sin medir · 3. `put_batch` n=8 es número débil.
- **Pre-mortem:** re-implementar lo entregado; medir con el bench equivocado; romper 89 tests.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps (corregir claim + re-medir bench).
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | claim falso | corregir docstring a «bulk copy» | review |
  | 🟡×🟠 | bench equivocado | usar `bench-typed-vectors.mjs` | medición |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | corregir doc + medir | pendiente | node bench |
- **Notas:** helper `typed_vector` (`lib.rs:2426`) en 5 métodos; `EGO-13.md` status `in-progress`; guarda MAX_VEC_DIM duplicada en 3 sitios. **SKILLS_CARGADAS:** `unified-review`, `vantadb`, `performance-optimization`, `documentation-skill`.

### Task 7: FIND-1122 — fs2 opcional: fallar cerrado sin cooperación de locks

- **Verificación real:** ✅ CÓDIGO-REAL — `acquire_db_lock` (`init.rs:332-431`) devuelve `Ok(())` en silencio sin `fs2` en ambas ramas (read_only `:375-378`, writer `:384-387`); InMemory exento (`:41-44`).
- **Medición:** `rg -n 'not\(feature = "fs2"\)' src/storage/engine/init.rs` → 2 hits (375, 384).
- **Gate Justificación:** el patrón fail-closed ya existe: `restore_requires_fs2()` (`mod.rs:1098-1103`, `Error::Validation`) usado en `:1880-1882,1976-1980`.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. read_only sin shared-lock frente a writer fs2 (decisión explícita de la fila) · 2. wasm32: un open writable sin fs2 pasaría a error (binding `vantadb-wasm` no existe en este worktree) · 3. `tests/file_locking_stress.rs:15,47` asume semántica fs2.
- **Pre-mortem:** error en wasm; romper stress tests; usar `DatabaseBusy` donde toca `Validation`.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (wasm) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | romper wasm | cfg target wasm exento + test | CI wasm |
  | 🟡×🟠 | tests asumen fs2 | correr con y sin feature | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | error explícito + test | pendiente | nextest |
- **Notas:** test hermano `tests/core/snapshot_certification.rs:2681` (`not(feature = "fs2")`); gate wasm real = clippy (`ci-rust.yml:370`); `acquire_db_lock` ~100 líneas. **SKILLS_CARGADAS:** `systematic-debugging`, `writing-plans`, `test-driven-development`.

### Task 8: FIND-1124 — Acortar sección crítica de `insert_lock`

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — `insert_lock: FairMutex<()>` global (`mod.rs:434`) serializa escrituras (`insert.rs:247`, `delete.rs:44/238/304`, `maintenance.rs:40,185`), no búsquedas (HNSW `ArcSwap`), y es la barrera de quiesce de `create_snapshot` (`:423-425`). Ya hubo discovery: FIND-59 decidió no cambiar granularidad y FIND-61 midió lock vs fsync.
- **Medición:** `rg -o --no-filename 'insert_lock' src | Measure-Object -Line` → 290 ocurrencias (la fila dice 213 → stale); `mod.rs:434` existe.
- **Gate Justificación:** el alcance viable es «acortar sección» con bench before/after (FIND-59/61 ya refutaron sharding sin tocar durabilidad).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. romper la atomicidad topología-HNSW + WAL que FIND-59 declaró load-bearing · 2. FairMutex no reentrante (`insert.rs:974`) · 3. orden de locks `purge_lock → … → insert_lock → {wal,hnsw,vstore}` (`concurrency-async.md:54`).
- **Pre-mortem:** acortar de más y perder ERR-010 (WAL durable antes de HNSW); deadlock por reentrada; sin bench.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (qué se puede soltar, coste) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | corrupción por atomicidad | tests `durability_recovery:279` | CI |
  | 🟡×🟠 | deadlock | respetar orden de locks | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | medir sección | ✅ hold = 97.8% HNSW insert, ~4% WAL, fsync ~0, floor 9 µs/op (FIND-1039) · bench baseline mixed_rw insert 224-574/s t1 (dispersión ±44% > techo ≤4%) | bench_concurrent | · 2 | decidir | ✅ no tocar: spec en `docs/dev/tasks/FIND-1124.md` (ADR-0037 (d) + FIND-1110 revertido) | ADR-0037 |
- **Notas:** `StorageEngine` ya es god struct (FIND-1153); `acquire_insert_lock` con 12 call sites en FIND-52 (histórico; medido hoy: 30 no-test). **SKILLS_CARGADAS:** `writing-plans`, `systematic-debugging`, `codebase-memory`, `campaign-executor`.

### Task 9: FIND-1127 — Update de nodo en HNSW (vecinos huérfanos)

- **Verificación real:** ✅ CÓDIGO-REAL — `validate_node` sobrescribe y devuelve `true` (`core.rs:364-369`); `add()` retorna `Ok` sin tocar vecinos (`:402-403`); `add_with_level` igual (`:420-424`); no existe test de recall tras update.
- **Medición:** `rg 'update|overwrite|re-insert' src/index/graph/tests.rs tests/certification` → 0.
- **Gate Justificación:** ya existen `remove_node` inherente (`core.rs:270-291`), `insert_hnsw` (`:432-601`) y el test de recall `hnsw_recall.rs` con `brute_force_search` y recall@10 ≥ 0.90.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. FIND-831 aceptó el overwrite in-place (rollback no puede re-indexar) · 2. `total_nodes` deriva al reinsertar (`:511,518` vs `port_impl.rs:426`) · 3. trampa: `flat_threshold` 10000 manda a flat scan exacto → hay que forzar `None` en el test.
- **Pre-mortem:** test que pasa trivialmente por flat scan; reabrir FIND-831 sin decisión; ventana remove→insert visible a lectores.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (rollback, conteo) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | test trivial | `flat_threshold: None` | test |
  | 🟡×🔴 | recall degradado | recall@10 ≥0.90 tras update | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | test que falla + fix | pendiente | nextest |
- **Notas:** `validate_node` 39 líneas, `insert_hnsw` ~170 (V.4); `core.rs` compartido con FIND-1111/1046/411. **SKILLS_CARGADAS:** `systematic-debugging`, `test-driven-development`, `writing-plans`, `codebase-memory`.

### Task 10: FIND-1128 — Query cuantizada muerta en HNSW

- **Verificación real:** ✅ CÓDIGO-REAL — `_q_1bit/_q_3bit` declarados y solo reenviados (`nearest.rs:22-23,30-31,50-51`); ningún caller pasa `Some`; `calculate_similarity` devuelve `NaN` para Binary/Turbo sin query cuantizada (`mapper.rs:174-191`, `kernels.rs:23`); `graph/core.rs:328,345` llama con `None,None` y `layer.rs:414-430` descarta el NaN; `rabitq_quantize`/`turbo_quant_quantize` solo en tests.
- **Medición:** `rg -n "quantize" src/index --glob '!*tests*' | rg -v "fn |//"` → solo definiciones sin caller de producción.
- **Gate Justificación:** punto único `fast_similarity`→`score_node` (`graph/core.rs:294-352`); NaN es centinela deliberado de dimension-mismatch (FIND-411, `mapper.rs:729-746`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. confundir NaN centinela con bug · 2. alloc por query en hot path · 3. retirar del enum impacta storage/vfile/serialize/get/flat/graph (mucho mayor que cablear).
- **Pre-mortem:** cablear y empeorar p99; quitar params y romper 4 capas; test que no distingue NaN de mismatch.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (cablear vs retirar) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | p99 peor | bench antes/después | bench |
  | 🟡×🔴 | romper NaN centinela | distinguir en test | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | decidir y test | ✅ no cablear: Binary/Turbo no entran al grafo HNSW (`core.rs:488-518,659-689,825-830`) y el retiro es breaking público (deprecación ≥1 MINOR); guard de ancho + 2 pins; contrato 75/75 | nextest |
- **Notas:** `nearest.rs:47-222` ~176 líneas y 7 args (V.4); params muertos replicados en 4 capas (`index_port.rs:381-389`). **SKILLS_CARGADAS:** `systematic-debugging`, `test-driven-development`, `ponytail`.

### Task 11: FIND-1134 — SELECT sin filtro de baja confianza

- **Verificación real:** ✅ CÓDIGO-REAL — `execute_select` (`executor.rs:456-463`) no aplica `filter_low_confidence_summaries`; `execute_query` (`:467-475`) sí en `:471`; único call site (`rg -n` → `:471` llamada, `:479` definición); la asimetría es anterior a `35470bdb4`.
- **Medición:** `rg -n "filter_low_confidence_summaries" src/executor.rs` → 471, 479.
- **Gate Justificación:** unificar el post-procesado en un punto único (o documentar la divergencia).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. cambia salida observable de SELECT (hoy devuelve SemanticSummary de baja confianza; ningún test lo espera) · 2. orden: QUERY filtra confianza antes de valid-time · 3. agregaciones (fila sintética id=0) alteran COUNT(*) si corre antes.
- **Pre-mortem:** cambiar semántica de agregados; duplicar pipeline; sin test del nuevo orden.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (unificar o documentar) · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | COUNT alterado | test de agregados | CI |
  | 🟡×🟠 | orden roto | test valid-time + confidence | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | unificar + tests | pendiente | nextest |
- **Notas:** `filter_low_confidence_summaries` 24 líneas con magia `0.4` (V.4); mismo fichero que FIND-1133. **SKILLS_CARGADAS:** `test-driven-development`, `rust-write-tests`, `systematic-debugging`.

### Task 12: FIND-1125 — Guard del vstore retenido durante toda la búsqueda

- **Verificación real:** ✅ CÓDIGO-REAL — `let vs = l0.read()` (`vector.rs:219`) envuelve todo `search_nearest` (`:220-227`); `l0` es `RwLock<File>` (`mod.rs:350`) y los writers necesitan el write-guard; el guard solo se usa por-nodo dentro de la búsqueda (`layer.rs:148,175,333,352`).
- **Medición:** `rg -n "let vs = l0.read" src/physical_plan/vector.rs` → `:219`.
- **Gate Justificación:** el patrón se repite en `src/sdk/api/search.rs:57-66` y `src/sdk/search/vector.rs:315,1187,1282` → arreglarlo donde todos pasan (facade `IndexReader` `coordinators.rs:39-93`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. RwLock no reentrante · 2. `read_full_vector_shared` devuelve vista prestada: acortar puede reintroducir copia (`5d56950d4` la quitó) · 3. path cifrado.
- **Pre-mortem:** invertir orden de locks; perder la vista zero-copy; sin bench p99.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (acortar sin copiar) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | copia reintroducida | medir alloc + p99 | bench |
  | 🟡×🔴 | deadlock | respetar orden | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | scope mínimo | pendiente | bench_concurrent |
- **Notas:** `open()` ~50 líneas (`vector.rs:195-245`); `CHANGELOG.md:1101,2135` dicen ERR-035 arreglado antes (posible recurrencia). FIND-1155/1168 dependen de esta. **SKILLS_CARGADAS:** `systematic-debugging`, `writing-plans`, `campaign-executor`.

### Task 13: FIND-1129 — Rebuild perezoso de IVF/SCANN

- **Verificación real:** ✅ CÓDIGO-REAL con cifra inexacta — rebuild bajo lock al cambiar `node_count` (`alternate.rs:35-64,92-124`), `nprobe` fijo 10 (`:48`), pero `nlist` es `√n + 1` (`:47`), no `√n`; sin PQ (documentado en `ivf.rs:9`, `scann.rs:30`).
- **Medición:** `rg -n "sqrt" src/index/search/alternate.rs` → `:47`; `rg -n "nprobe" src/index/search/alternate.rs` → `:48`.
- **Gate Justificación:** predecesora FIND-1046 cerrada (fast path lock-free con ArcSwap); baseline `benches/ivf_bench.rs` + BENCHMARKS §14; **no hay bench SCANN**.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. rebuild retiene el lock durante k-means/re-add → pico p99 en la primera query · 2. bounds SQ8 crecen online sin re-cuantizar códigos guardados (`scann.rs:79-100`) · 3. `ivf.rs:498-501` mapea métricas ≠1 a Cosine al deserializar aunque serializa SparseDot=2.
- **Pre-mortem:** medir sin bench SCANN; deserialización de métrica incorrecta; skips silenciosos de dimensión.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (rebuild incremental, métrica) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | pico p99 | bench SCANN + rebuild medible | bench |
  | 🟡×🔴 | métrica mal mapeada | test de roundtrip de métricas | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | medir + slice | pendiente | nextest |
- **Notas:** `build_entries` ~122 líneas (`ivf.rs:211-333`); `allow(expect_used/unwrap_used)` de módulo (`scann.rs:1`). **SKILLS_CARGADAS:** `writing-plans`, `performance-optimization`, `doubt-driven-development`.

### Task 14: FIND-1130 — Flat scan ordena todo antes de truncar

- **Verificación real:** ✅ CÓDIGO-REAL — `flat.rs:29-50` materializa todos los scores y `:79` ordena completos; `:80` trunca después; dos sitios comparten `finalize_flat_results` (`:68-81`): `flat_search` (`:52`) y `FlatIndex::search` (`:169`).
- **Medición:** `rg -n "sort_unstable_by" src/index/flat.rs` → `:79`; `rg -n "flat_threshold: Some" src/config.rs` → `:663` (10k default).
- **Gate Justificación:** existen heaps acotados en el repo para reusar (`diskann.rs:122,318`, `graph/core.rs:827`, `search/neighbors.rs:29`); comparador NaN-aware ya existe (`total_cmp_sim`, `graph/types.rs:206-213`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. empates: `sort_unstable_by` no es estable → «resultados idénticos» = mismo multiconjunto por score o tie-break fijado · 2. filtrar NaN/convertir Euclidean debe ir antes de ordenar · 3. `top_k == 0` corta en `FlatIndex::search:127-129` pero no en `flat_search`.
- **Pre-mortem:** cambiar el top-k por empates; olvidar la conversión monótona; medir con N<10k.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | top-k distinto por empates | tie-break por id en ambos caminos | test |
  | 🟡×🟠 | N pequeño no mide | subir `flat_threshold` con `with_flat_threshold` | bench |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | heap acotado + tests | pendiente | nextest |
- **Notas:** solapa tema con FIND-1125/1128/1131 sin compartir fichero salvo `flat.rs`; `flat_tests` (`flat.rs:254-435`). **SKILLS_CARGADAS:** `performance-optimization`, `rust-write-tests`, `cargo-nextest`.

### Task 15: FIND-1133 — Filtros del SDK en IQL

- **Verificación real:** ✅ CÓDIGO-REAL a medias — no hay sintaxis IQL para los 4 filtros (`rg` en `src/parser` → 0; único filtro temporal `AS OF`, `grammar.rs:144`), pero la tabla de diferencias ya está escrita (`docs/api/IQL.md:373-384`, commit `0c1b04466`, FIND-565).
- **Medición:** `rg -c 'exclude_superseded|valid_window|min_confidence|include_quarantined' src/parser` → 0; `rg -n 'valid_window|min_confidence' docs/api/IQL.md` → `:376,:378`.
- **Gate Justificación:** patrón `AS OF` (`grammar.rs:144` → `query.rs:131-136` → `executor.rs:456-475`) es el molde; los filtros SDK viven en `page.rs:419-480`.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. semánticas no equivalentes (`valid_window` = overlap; `include_quarantined` default invertido; `min_confidence` ≠ drop fijo 0.4 de `SemanticSummary`) · 2. diferencia silenciosa (`IQL.md:368-371`) · 3. FIND-1156 depende de esta.
- **Pre-mortem:** implementar `AS OF` ×2 creyendo emular `valid_window`; confundir defaults; sin tests de equivalencia.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (equivalencia exacta) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | semántica distinta | test de equivalencia IQL vs SDK | CI |
  | 🟡×🟠 | default invertido | tabla IQL.md como contrato | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | parser + executor | pendiente | nextest |
- **Notas:** módulo `tests` inline ~1380 líneas en `parser/mod.rs`; `parse_as_of_clause` duplicado 3×. **SKILLS_CARGADAS:** `documentation-skill`, `writing-plans`, `test-driven-development`.

### Task 16: FIND-1135 — Corpus documental: mecanismos inexistentes

- **Verificación real:** ✅ CÓDIGO-REAL parcial con forma refutada — los nombres no existen en código, pero el corpus vivo casi no los describe (0 hits para TrustGate, TemporalIndex, ProceduralStore, EpisodicStore, SemanticStore, KnowledgeGraph, ConfidenceRecord, trust_score, trace_lineage, PromptInjectionGuard, WorkingMemory, ContextCompressor, HnswIndex, BloomFilter, MemoryMessage); sí existen `recorded_at_ms` (`lifecycle.rs:64`) y `VantaValue` (alias TS, `native/index.d.ts:26`); SPLADE ya está declarado no implementado (ADR-0011:97, ADR-0058:75).
- **Medición:** `(Get-ChildItem -Recurse docs -Filter *.md).Count` → 1363; `rg -i -c <nombre> docs` filtrado → 0 para 15 nombres.
- **Gate Justificación:** el defecto real es que cross-encoder y `vantadb-litellm` se citan como soportados (`04-hybrid-search-basics.md:191`, `migration-from-lancedb.md:354-356`) pero `integrations/` no tiene litellm y solo hay rerank MMR; `Bm25Index` no es un tipo real (`TextIndexSpec`, `src/text_index.rs:353`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. 1363 `.md` bajo `docs/` · 2. no reescribir ADRs/historial/extracción (describen terceros) · 3. mecanismos reales con otro nombre (trust gate = `InjectionConfig.tainted_namespaces`, working memory = L0 conversation).
- **Pre-mortem:** borrar historia, romper `docs/index.md` generado, confundir alias con mecanismo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (alcance del corpus vivo) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | tocar historial | excluir reviews/historial/extracción | review |
  | 🟡×🟠 | índice desincronizado | `gen-index.mjs --write` | cierre |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | tabla mecanismo→rg | pendiente | docs |
- **Notas:** dependencia mutua con FIND-1136 (dirección elegida: esta primero); solape con FIND-1157 y las docs del Plan 2. **SKILLS_CARGADAS:** `documentation-skill`, `documentation-and-adrs`, `source-driven-development`.

### Task 17: FIND-1131 — `min` con métrica mezclada (cosine vs Euclidean)

- **Verificación real:** ✅ CÓDIGO-REAL — refine puntúa siempre coseno (`vector.rs:343`, umbral `:344`); ANN usa la métrica del índice (`nearest.rs:28-36`) y el score Euclidean vuelve como `-distance` (≤0, `nearest.rs:214-219`); `min ∈ [0,1]` (`grammar.rs:104-110`); el mismo `min` corta ambos caminos (`vector.rs:229-233` y `:342-347`).
- **Medición:** `rg -n '0\.0\.\.=1\.0' src/parser/grammar.rs` → `:104-110`.
- **Gate Justificación:** contrato canónico de score en `src/api/scores.rs:32-63`; test de escala por métrica `nearest.rs:248-291` ya existe como patrón.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. con Euclidean, `min∈[0,1]` descarta todo salvo distancia 0 · 2. `min=0.8` cambia de significado según rama y según filtro relacional · 3. `docs/api/IQL.md:336-338` afirma «cosine» contra el path ANN.
- **Pre-mortem:** arreglar solo una rama; romper compat de `min`; sin test por métrica.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (contrato de `min`) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | semántica incoherente | test índice Euclidean + mismo nodo | CI |
  | 🟡×🟠 | doc contradice | corregir IQL.md | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | normalizar score | pendiente | nextest |
- **Notas:** rango mágico triplicado (`grammar.rs:105` ↔ `executor.rs:190` ↔ `IQL.md:338`); FIND-522 (task file sin archivar) va antes. **SKILLS_CARGADAS:** `systematic-debugging`, `test-driven-development`, `rust-write-tests`.

### Task 18: FIND-1132 — Validación en IQL (dimensión/finitud)

- **Verificación real:** ✅ CÓDIGO-REAL con matiz refutado — el path IQL no valida (`vector.rs:202-228` pasa el vector del embedder directo); el SDK sí (`search.rs:20` finitud, `:44` dimensión); INSERT IQL tampoco valida dimensión (`executor.rs:573-579` → `insert.rs:183`); NaN por literal ya se rechaza en parser (FIND-522) y **no hay panic**: kernels devuelven NaN centinela y `nearest.rs:208` los descarta → 0 resultados silenciosos.
- **Medición:** `rg -n 'validate_vector_dimension\(|validate_dense_vector_finiteness\(' src | rg -v '^src/sdk/'` → 0 hits.
- **Gate Justificación:** `validate_vector_dimension` (`serialization/mod.rs:261`) y `validate_dense_vector_finiteness` (`memory.rs:198`) ya son `pub(crate)`; seam de test `with_embedder` (`vector.rs:188`) y `optimize_and_compile_with` (`planner.rs:346-356`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. zero-norm cosine ya tratado (warn+empty, `nearest.rs:66-72`) → el test debe distinguirlo · 2. `PhysicalVectorRefine::next` usa `cosine_similarity` que devuelve `None` con dims distintas → drop silencioso · 3. segunda frontera: INSERT/UPDATE IQL.
- **Pre-mortem:** arreglar solo search y no insert; test que confunde zero-norm con mismatch; duplicar validación.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ 0 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | sigue silencioso en insert | cubrir ambas fronteras | CI |
  | 🟡×🟠 | test ambiguo | casos separados zero-norm/NaN/mismatch | test |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | validar en IQL (search/refine/insert/update) | ✅ contrato 9/9 + 239/239; lib 3172/3172; review r1 changes-required (Finding 1: path filtrado sin ANN) → refine+planner → r2 APPROVE | nextest |
- **Notas:** `open()` 50 líneas (V.4); `physical_plan` importa `crate::sdk::serialization` (acoplamiento de capas a vigilar). **SKILLS_CARGADAS:** `systematic-debugging`, `test-driven-development`, `code-review-and-quality`.

---

## Notas del run

- **Criterio de selección:** mismo lote de 108; este plan toma las 18 siguientes por prioridad tras el Plan 2. Excluidas por respuesta del usuario: `FIND-272` (VM del owner) y `FIND-333` (tokens del owner).
- **Reordenamiento por Paso 0:** `FIND-1123` antes de `FIND-1124`; `FIND-1124` antes de `FIND-1125`; `FIND-1134` antes de `FIND-1133` (mismas líneas de executor); `FIND-1136` (Plan 4) después de `FIND-1135`.
- **Premisas re-definidas:** `MGR-23`, `EGO-13`, `FIND-1129`, `FIND-1133`, `FIND-1135`.
- **Plan 3/6** de la serie `2026-12-21-batch-0N-*`.

~~~text
=== RECITATION FIND-1121 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1121 — ruta única de recovery WAL, read_only pinneado y resolución de shards sidecar-aware
Estado: completed
Última acción: Review P2-01 (vanta-review, contexto fresco) APPROVE en 2ª vuelta. Contrato 136/136 lib test(/wal/) + 9/9 durability_recovery (--ignore-default-filter); clippy -D warnings y fmt limpios; cargo check --features encryption OK; docs §6.4/§6.8/§6.9 sincronizadas y check-docs GATING all clear; commit local aislado.
Resultado: OK
Próxima acción: Ninguna: handoff al orquestador (fila del plan y Backlog actualizadas en este cierre).
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --lib -E 'test(/wal/)' OK 136/136; cargo nextest run --profile audit -p vantadb --test durability_recovery --ignore-default-filter --no-tests=fail OK 9/9. evidencia: una sola ruta de lectura de recovery (ShardedWal::replay_records) consumida por recover_state y ShardedWal::recover (src/wal_sharded.rs, src/storage/engine/init.rs); pin read_only_open_does_not_replay_wal_records; resolve_shard_count_with_default = max(sidecar, inferencia) con tests de sidecar corrupto/corto y monolítico. invariantes: nunca replay tras hueco, orden causal global, read_only sin escritura, sidecar no re-escrito en un open que aborta. deuda: WAL legado sin sidecar sigue encogiendo N (documentado §6.8); follow-ups declarados (pin del abort en init, versionado del sidecar, layout mixto). queda_pendiente: ninguna.
Próxima tarea si completa: FIND-1123
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1120 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1120: contrato de garantías del WAL (matriz, warn Never, cap simétrico, retención)
Estado: completed
Última acción: Matriz + retención en docs de módulo de src/wal.rs; warn accionable al abrir con Never; MAX_WAL_RECORD_BYTES simétrico (append/batch/frame AEAD y replay/recovery/verify v3/v5) con oversized distinguido; 3 Low + 3 nits del review aplicados; contrato 160/160 y encryption 4/4
Resultado: OK
Próxima acción: ninguno — handoff a FIND-1121 (siguiente de la wave 0)
Contrato: verificación: cargo nextest run --profile audit -p vantadb -E 'test(/wal/) or test(/rotate/) or test(/checkpoint/)' -> 160/160 passed; WAL --features encryption --lib -> 175/175 + 4/4 nuevos; clippy -D warnings OK; fmt OK. invariantes: formato on-disk intacto, scan-forward fail-soft, wal-shipping por infijo .wal., SyncMode sin cambio. deuda: purga online -> FIND-1176; power-loss real -> FIND-1123
Próxima tarea si completa: FIND-1121
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1123 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1123 - crash entre apply y Commit de transaccion (oracle de prefijo acked)
Estado: completed
Ultima accion: harness de crash real sobre commit_transaction (crash_helper modo txn con SyncMode x3, fases inserts/deletes) + oracle tiered en crash_injection.rs; CARGO_BIN_EXE elimina el build anidado y habilita el 2o test en Windows; FIND-1177 ruteado; review P2-01 vanta-review APPROVE (2a vuelta).
Resultado: OK
Proxima accion: ninguna - handoff al orquestador (fila del plan y avance actualizados en este cierre).
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --test crash_injection --ignore-default-filter --retries 0 -> 3/3; cargo nextest run --profile audit -p vantadb -E 'test(txn_crash)' --ignore-default-filter -> 2/2; fmt OK; clippy -p vantadb --all-targets -D warnings OK; lib vantadb 3130/3130. evidencia: el default-filter del profile audit excluye el target (.config/nextest.toml:91) y el -E se intersecta (:198-200): la forma literal corre 0 tests (medido, exit 4), por eso el contrato se declara con --ignore-default-filter. invariantes: Commit nunca antes del apply (RES-01); ack => Commit escrito; reopen siempre funciona; nunca exigir todo lo acked en Periodic/Never. deuda: oracle no distingue undo incompleto de WAL perdido sin acceso al WAL recuperado (documentado); Always: undo de delete in-flight indistinguible de commit durable; cobertura de la ventana probabilistica sin failpoints. queda_pendiente: ninguno.
Proxima tarea si completa: FIND-1124
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1122 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1122
Estado: completed
Última acción: fail-closed + tests
Resultado: ✅
Próxima acción: ninguna
Contrato: no-fs2 8/8; fs2 45/45; clippy wasm/host 0
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION EGO-13 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: EGO-13
Estado: completed
Última acción: docstring bulk-copy + bench re-medido
Resultado: ✅
Próxima acción: ninguna
Contrato: cargo check -p vantadb-node ✅; vitest 89/89
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1124 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1124: acortar la sección crítica de insert_lock (medido) o spec con decisión razonada
Estado: completed
Última acción: Decisión medida de NO TOCAR documentada: hold = 97.8% HNSW insert (FIND-1039), granularidad rechazada (ADR-0037 (d)), optimización HNSW revertida (FIND-1110); candidatos restantes en storage/engine ≤1% estimado del hold. Premisa re-medida: 290 ocurrencias (fila: 213, stale). Bench bench_concurrent baseline registrado (mixed_rw t1 226.6 QPS, insert 471.4/s; ro t1 488.9; t16 3263.1). Review P2-01 vanta-review: ronda 1 changes-required (6 documentales) -> corregidos -> ronda 2 APPROVE (4 Low cerrados/declarados).
Resultado: OK
Próxima acción: ninguna: handoff al orquestador (fila del plan y Backlog actualizados en este cierre)
Contrato: verificacion: cargo bench -p vantadb --bench bench_concurrent -> baseline registrado; cargo nextest run --profile audit -p vantadb --test concurrency_primitives --test durability_recovery --ignore-default-filter -> 15/15 passed (forma literal corre 0 tests de durability_recovery: .config/nextest.toml:53); fmt OK; clippy -p vantadb --all-targets -D warnings OK; docs coverage 0 gaps. evidencia: BENCHMARKS.md:1086-1129 (FIND-1039: 97.8% HNSW, ~4% WAL, fsync ~0, floor 9us/op); ADR-0037 decision (d); FIND-1110 +1.0% revertido. invariantes: ERR-010, ERR-014, FIND-222, FIND-651 quiesce, orden R-8, FairMutex no reentrante. deuda: ninguna nueva; techo de throughput en dominio engine/tuner (CPIndex::insert_hnsw). queda_pendiente: ninguna.
Próxima tarea si completa: FIND-1125
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1127 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1127: update de nodo en HNSW deja vecinos huérfanos
Estado: completed
Última acción: Fix + tests: relink de vecindad en update sin desinsertar; recall@10 tras update 0.6120 -> 0.9970; review P2-01 vanta-review APPROVE (2 rondas); contrato 5/5 certificación + graph::tests 79/79; lib 3130/3130; clippy/fmt OK
Resultado: OK
Próxima acción: ninguna: handoff al orquestador (fila del plan y Backlog actualizadas en este cierre)
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --test hnsw_recall_certification --ignore-default-filter -> 5/5 (recall@10 tras update 0.9970); cargo nextest run --profile audit -p vantadb --lib graph::tests -> 79/79; lib completa 3130/3130; cargo clippy -p vantadb --all-targets -- -D warnings OK; cargo fmt --check OK. evidencia: relink_node re-selecciona la vecindad por capa sin remover el nodo (src/index/graph/core.rs); tests recall_certification_after_update, updated_node_is_reachable_from_its_new_neighbourhood, updating_the_entry_point_relinks_its_lower_layers, re_adding_the_same_vector_keeps_the_graph_untouched (tests/certification/hnsw_recall.rs). invariantes: FIND-831 (la entry nunca se remueve antes del drain), total_nodes/max_layer/entry point/nivel intactos, owners espejo exacto (INV-024/ERR-012), nunca dropear el último inbound (M-8), lectores lock-free nunca ven el nodo ausente. deuda: inbound edges viejas del nodo actualizado se podan por shrink; FIND-1177 y X-FAI-01 siguen fuera de zona; storage_guard rojo es FIND-1178 (preexistente). queda_pendiente: ninguna.
Próxima tarea si completa: FIND-1128
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1128 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1128: parámetros de query cuantizada muertos en HNSW (decidir cablear o retirar)
Estado: completed
Última acción: Decisión medida de NO cablear (Binary/Turbo no entran al grafo HNSW) + guard de ancho NaN en mapper + 2 tests; contrato 75/75; fmt/clippy OK; review P2-01 vanta-review APPROVE; commit local 4ff441837.
Resultado: OK
Próxima acción: ninguna: handoff al orquestador
Contrato: verificacion: cargo nextest run --profile audit -p vantadb -E 'test(/index::search/) or test(/index::distance::mapper/)' -> 75/75 passed. evidencia: core.rs:488-518,659-689,825-830 excluyen Binary/Turbo del grafo; 0 productores (rg); retiro = breaking público (public-api.txt:3769,3946,4050,8837; DEPRECATIONS.md exige >=1 MINOR). invariantes: centinela NaN FIND-411, sin alloc en hot path, formato on-disk intacto. deuda: retiro de parámetros vía deprecación en un MINOR posterior. queda_pendiente: ninguna.
Próxima tarea si completa: FIND-1134
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1134 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1134: unificar el pipeline post-plan de SELECT y QUERY (intercepción de SemanticSummary de baja confianza + valid-time)
Estado: completed
Última acción: finish_read compartido (confianza -> valid-time) en src/executor.rs; consts LOW_CONFIDENCE/SUMMARY_TYPE; guard de fila sintética; 3 tests (paridad, orden, agregados); docs/api/IQL.md sincronizado; review P2-01 vanta-review APPROVE; commit local b54f9b986
Resultado: OK
Próxima acción: ninguna: handoff al orquestador (FIND-1133 va después: mismo fichero)
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --lib -E 'test(executor::tests)' -> 76/76 passed; cargo nextest run --profile audit -p vantadb --lib -> 3135/3135 passed (2 skipped); cargo clippy -p vantadb --all-targets -- -D warnings -> limpio; cargo fmt --check -> limpio; node scripts/docs/check-links.mjs -> 0 broken; node scripts/docs/check-docs.mjs -> GATING all clear. evidencia: finish_read (src/executor.rs:474-489) es el UNICO pipeline post-plan, usado por execute_select y execute_query; guard SYNTHETIC_ROW_ID; tests select_and_query_apply_the_same_low_confidence_summary_filter, confidence_interception_runs_before_the_valid_time_filter, aggregate_output_is_not_intercepted_by_the_confidence_filter; docs/api/IQL.md:377-378,386-390 sincronizado. invariantes: solo SemanticSummary (FIND-552); AS OF sobre nodo sin metadatos pasa (ADR-046 D3); COUNT(*) = escaneado; proyección FIND-552; ROLE fail-closed FIND-559. deuda: ninguna. queda_pendiente: fila de docs/dev/Backlog.md removida sin commitear (artefacto de cierre serializado) y llms.txt stale (se regenera al cierre del wave).
Próxima tarea si completa: FIND-1133
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1125 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1125: read-guard del vstore en la busqueda HNSW (acortar scope medido)
Estado: completed
Última acción: Medición + decisión: el guard cubre exactamente search_nearest y el writer pasa 82% de su tiempo (t1) esperándolo; acortarlo por-nodo exige VectorStoreAccess (API pública, Gate D) + arch review -> FIND-1179; review P2-01 vanta-review APPROVE; commit local f84b180f7.
Resultado: OK
Próxima acción: ninguno: handoff al orquestador
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --lib physical_plan index::search -> 152/152; cargo bench -p vantadb --bench bench_concurrent -> baseline; --bench hnsw_recall_ef -> recall@10 0.988@ef100. evidencia: rg 'let vs = l0.read' src -> 2 sitios; sonda vstore0 (revertida) mixed_rw/t1 -> 1 780 us marginales, F=0.82. invariantes: borrow del mmap <= guard; orden de locks; zero-copy plaintext; recall. deuda: FIND-1179. queda_pendiente: filas compartidas de cierre sin commitear.
Próxima tarea si completa: FIND-1129
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1125 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1125: acortar el scope del read-guard del vstore en la busqueda HNSW (medido) o spec de no tocar
Estado: completed
Última acción: Medido: guard = duracion de la busqueda; espera del writer 1.78 ms/insert (82%) al t1; decision no-touch-en-fila + FIND-1179; review P2-01 vanta-review APPROVE
Resultado: OK
Próxima acción: ninguno: handoff al orquestador
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --lib physical_plan index::search -> 152/152; cargo bench -p vantadb --bench bench_concurrent -> baseline registrado; --bench hnsw_recall_ef -> recall@10 0.988@ef100; fmt/clippy OK; docs checks OK. evidencia: rg 'let vs = l0.read' src -> 2 sitios (physical_plan/vector.rs:219, sdk/api/search.rs:57); sonda vstore0 (revertida) mixed_rw/t1 -> 15250 adquisiciones, espera marginal 1780 us, F=0.82. invariantes: borrow del mmap no sobrevive al guard; orden de locks; zero-copy plaintext; recall. deuda: FIND-1179 (acortamiento real con VectorStoreAccess, GO del owner). queda_pendiente: filas de Backlog/plan/avance en working tree compartido sin commitear (artefacto de cierre serializado).
Próxima tarea si completa: FIND-1129
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1129 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1129: rebuild perezoso de IVF/SCANN (pico medido y métricas)
Estado: completed
Última acción: pico del 1er query medido en el bench (IVF+SCANN, 3 corridas A/B/C), decisión medida de mantener el rebuild perezoso (backends congelados), tag de métrica IVF roundtrip (SparseDot), nlist documentado √n+1, review vanta-review APPROVE (ronda 3), commit local.
Resultado: OK
Próxima acción: ninguna: handoff al orquestador
Contrato: verificación: cargo nextest run --profile audit -p vantadb -E 'test(ivf) or test(scann)' -> 56/56; cargo build --release --bench ivf_bench -j 1 -> OK; clippy -p vantadb --all-targets -D warnings OK; fmt OK. evidencia: BENCHMARKS.md §14 (IVF 1er query 1355-1413 ms vs p50 133-210 µs; SCANN 17.4-19.6 ms vs 4189-4254 µs; recall@10 IVF 0.343 / SCANN 0.956-0.973); ivf.rs tag 0/1/2 roundtrip + tag desconocido -> None. invariantes: formato on-disk intacto; lectores frescos no bloquean (FIND-1046); IVF read-only tras build. deuda: FIND-1180 (alloc SCANN); unificación del tag del header exterior (bytes.rs, fuera de zona); bounds SQ8 sin re-cuantizar (limitación declarada). queda_pendiente: ninguna.
Próxima tarea si completa: FIND-1130
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1133 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1133: filtros del SDK en IQL (valid_window, min_confidence, include_quarantined, exclude_superseded)
Estado: completed
Última acción: Clausula IQL v5 (VALID FROM/TO, MIN CONFIDENCE, KEEP|HIDE QUARANTINED/SUPERSEDED) + MemoryFilters en el AST + filter_memory_view en el executor + 7 tests de equivalencia + doc IQL.md; review P2-01 ronda 1 REQUEST CHANGES -> fixes -> ronda 2 APPROVE; commit local 4db576707.
Resultado: OK
Próxima acción: ninguna: handoff al orquestador (Backlog/plan/avance actualizados en este cierre)
Contrato: verificacion: --test logic_suite 35/35 (el target literal `logic` no existe: es `logic_suite`); -E 'test(parser)' 203/203; lib test(memory_filter) 19/19; suite -p vantadb 3620/3620 (excluido tests/storage_guard.rs:100 -> FIND-1178, ajeno); fmt/clippy --all-targets -D warnings OK; docs gates OK. invariantes: sin clausula = sin filtro; intercepcion 0.4 antes de min_confidence; nodos no-memory pasan; FETCH no desactiva filtros. deuda: docs/wiki/modules/query.md con IQL_VERSION viejo (Low); pre-agregacion con filtros de memoria (analogo FIND-316d). queda_pendiente: ninguna.
Próxima tarea si completa: FIND-1135
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1130 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1130
Estado: completed
Última acción: heap acotado + medición 57.58→13.61 ms
Resultado: ✅
Próxima acción: ninguna
Contrato: index::flat + dimension_mismatch ✅
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1135 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1135
Estado: completed
Última acción: correcciones + tabla mecanismo→rg
Resultado: ✅
Próxima acción: ninguna
Contrato: check-links 0; check-docs clear; gen-index --check 0; coverage 0 gaps
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1131 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: FIND-1131 — min en un único espacio de similitud (cosine) entre ANN/refine y entre métricas
Estado: completed
Última acción: re-score cosine de los candidatos ANN cuando la métrica del índice ≠ Cosine + rango [0,1] consolidado en api::scores + docs IQL § ~ + tests por métrica. Review P2-01: APPROVE (vanta-review, contexto fresco).
Resultado: OK
Próxima acción: ninguna (handoff al orquestador).
Contrato: verificacion: cargo nextest run --profile audit -p vantadb -E "test(parser) or test(vector)" --locked --build-jobs 2 → 434/434 PASS (re-ejecutado por el revisor); fmt exit 0; clippy --all-targets -D warnings OK; validate-docs-coverage 0 gaps. evidencia: min se aplica sobre cosine en ANN y refine para toda métrica (src/physical_plan/vector.rs; src/api/scores.rs:69-85; src/parser/grammar.rs:107); el test Euclidean asegura distance_metric() == Euclidean antes de comparar. invariantes: path Cosine bit-idéntico; ANN sigue rankeando por la métrica del índice; min∈[0,1] (FIND-522); sin migración ni cambio del score público. deuda: executor.rs:201 conserva el rango literal (fuera de zona). queda_pendiente: ninguna.
Próxima tarea si completa: FIND-1132
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1132 ===
Campaign ID: c113d5c4-22f1-4258-b836-70d1fc7f8b78
Objetivo activo: Dimensión y finitud validadas en el path IQL (search, refine, insert, update) con el error accionable del SDK
Estado: completed
Última acción: Contrato 9/9 (dimension_mismatch) + 239/239 (lib test(vector)); lib completa 3172/3172; logic_suite 35/35; fmt/clippy OK; docs coverage 0 gaps. Review P2-01 adversarial: ronda 1 changes-required (Finding 1: path filtrado sin ANN) -> refine.with_index_dimension + planner wiring + 2 tests con RED probado -> ronda 2 APPROVE.
Resultado: OK
Próxima acción: Ninguna: handoff al orquestador (fila del plan, Backlog y avance actualizados en este cierre).
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --test dimension_mismatch -> 9/9 PASS; cargo nextest run --profile audit -p vantadb --lib -E 'test(vector)' -> 239/239 PASS; --lib completa 3172/3172; --test logic_suite 35/35; cargo fmt --check OK; cargo clippy -p vantadb --all-targets --locked -- -D warnings OK; validate-docs-coverage 0 gaps. evidencia: validate_query_vector en PhysicalVectorSearch::open (dimensión del índice) y PhysicalVectorRefine::open (dimensión provista por el planner en el path filtrado); validate_write_vector en execute_insert/execute_update antes de storage.insert (src/physical_plan/vector.rs, src/executor.rs, src/planner.rs:604-609); tests distinguen zero-norm (sin error, 0 filas) de NaN (InvalidInput) y mismatch (DimensionMismatch). invariantes: SDK sin cambio; zero-norm warn+vacío; primera escritura establece dimensión; sin migración; sin panic; métrica FIND-1131 intacta. deuda: 3 copias del wording de finitud (helper en módulo alcanzable pendiente); INSERT MESSAGE = FIND-1181; refine standalone sin dimensión. queda_pendiente: regenerar docs/index.md + llms.txt al serializar el cierre (stale por movimientos de task files de otros carriles).
Próxima tarea si completa: ninguna: FIND-1132 es la última tarea del plan 03 (FIND-1136 va en el Plan 4)
=== END RECITATION ===
~~~
