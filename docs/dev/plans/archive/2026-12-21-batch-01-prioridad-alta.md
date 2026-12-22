---
title: "Plan de ejecución: Batch 1/6 — prioridad alta (P0/P1 y cola P2 inmediata)"
kind: plan
status: completed
description: "Primer lote (19 tareas) del plan-batch de las 113 pendientes del Backlog: MGR-01..06/05, MEMG-25/26/05/03/09, FIND-1114/15/16/17/18/19, CORE-03, FIND-1175 y PROXY-01 (bloqueada). Paso 0 verificado por subagente read-only por tarea."
---

# Plan de Ejecución: Batch 1/6 — prioridad alta

> **Campaign ID:** ad303c02-6225-47dc-8ddb-8fb95c995f15
> **Inicio:** 2026-12-21
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** `docs/dev/Backlog.md` (113 pendientes) → lote del usuario en esta sesión
> **Regla del lote:** `todas se ejecutan` (sobre las 108 seleccionadas) — **Fuente del lote:** `usuario`
> **Exclusiones del usuario (2026-12-21):** «excluir las bloqueadas y las que no sean de codigo» → fuera del batch: `NOT-06`, `MKT-19`, `FIND-334`, `FIND-654`, `OLD-01`.
> **Paso 0:** 19/19 verificadas por subagente read-only (tandas de 5, 2026-12-21).
> **Autonomous:** false
> **SDP:** `campaign_discover_skills_v2` no disponible en esta sesión → skills inferidas del catálogo por tarea y declaradas en `SKILLS_CARGADAS` de cada bloque.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 18 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 1 |
| 🔴 BLOQUEADO | 0 |

Status: ⬇️ downhill = 18 steps pendientes · ⬆️ uphill = 0 incógnitas abiertas

> **Premisas re-definidas por el Paso 0:** `FIND-1114` (ya arreglada por `7611c14a0`: 46/46 verde), `FIND-1116` (corrida 500q ya certificada 0.8872/0.9787), `MEMG-03` (residual D1b implementado en `l1_writer.rs:576-607`), `MEMG-09` (spec restaurada; `code_files` ya implementado), `MEMG-05` (FIND-303 cerrada; ADR-0055 stale), `MGR-01` (la «regla core/server» no existe como norma vigente).

## Tasks

> **Nota de waves:** `docs/dev/Backlog.md` lo edita casi toda tarea al cierre; se trata como artefacto de cierre serializado por el pipeline y **no** cuenta como conflicto de wave. Los conflictos de wave se evalúan sobre ficheros de implementación.

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-1114 | 0 | `docs/dev/avance/activo/core-engine.md`, `docs/dev/Backlog.md` | — | `cargo nextest run --profile audit -p vantadb --test sdk_serialization --test proptest_serialization_roundtrip` | `docs/dev/tasks/FIND-1114.md` | 4h | 🟢 | 🟠 P2 | 🟩 | ✅ COMPLETED |
| FIND-1115 | 0 | `.github/workflows/release.yml`, `.github/workflows/ci-gate.yml` | FIND-1114 | `gh api "repos/ness-e/Vantadb/commits/<tag-sha>/check-runs?per_page=100&filter=latest"` evaluado contra REQUIRED de `ci-gate.yml` (política EST-03) → exit 0 | `docs/dev/tasks/FIND-1115.md` | 2d | 🟡 | 🟠 Alta | 🟨 | ✅ COMPLETED |
| FIND-1118 | 0 | `src/storage/engine/maintenance.rs` | — | `cargo nextest run --profile audit -p vantadb --features failpoints --ignore-default-filter -E 'binary(durability_recovery) or binary(chaos_integrity) or binary(wal_resilience)'` (corregido 2026-12-21: el `-E 'test(durability_recovery) or …'` original no selecciona los binarios — 0 tests, exit 4; ver Task 3 Notas) | `docs/dev/tasks/FIND-1118.md` | 2d | 🟡 | 🟠 Alta | 🟥 | ✅ COMPLETED |
| FIND-1119 | 0 | `docs/user/guide/getting-started.md` | — | `node scripts/docs/check-doc-examples.mjs --max-missing=0` | `docs/dev/tasks/FIND-1119.md` | 1d | 🟢 | 🟠 Alta | 🟩 | ✅ COMPLETED |
| MGR-01 | 0 | `docs/dev/architecture/adr/ADR-0070-governance-placement.md` | — | `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; pwsh scripts/validate-docs-coverage.ps1` | `docs/dev/tasks/MGR-01.md` | 3d | 🟡 | 🔴 Alta | 🟨 | ✅ COMPLETED |
| FIND-1117 | 1 | `docs/dev/workflow/PUBLISH.md`, `.opencode/AGENTS.md`, `AGENTS.md` | FIND-1115 | `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs` + `markdownlint-cli2 "docs/**/*.md"` | `docs/dev/tasks/FIND-1117.md` | 2d | 🟡 | 🟠 P1 | 🟩 | ✅ COMPLETED |
| MGR-02 | 1 | `.github/CONTRIBUTING.md`, `docs/dev/Backlog.md` | MGR-01 | `node scripts/docs/check-docs.mjs` (+ si se añade gate de marcas: script con `--self-test`) | `docs/dev/tasks/MGR-02.md` | 1d | 🟡 | 🔴 Alta | 🟩 | ✅ COMPLETED |
| MGR-03 | 1 | `docs/dev/research/mgr-03-governance-dimensions.md` | MGR-01 | `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; pwsh scripts/validate-docs-coverage.ps1` | `docs/dev/tasks/MGR-03.md` | 3d | 🟡 | 🔴 Alta | 🟨 | ✅ COMPLETED |
| MGR-05 | 1 | `src/entity/linking.rs`, `docs/dev/research/mgr-05-entity-resolution.md` | MGR-01 | `cargo nextest run --profile audit -p vantadb --lib -E 'test(entity) or test(linking)'` + `cargo test -p vantadb --test public_api` si cambia superficie | `docs/dev/tasks/MGR-05.md` | 4d | 🟠 | 🔴 Alta | 🟨 | ✅ COMPLETED |
| MGR-06 | 1 | `docs/dev/research/mgr-06-conflict-resolution.md`, `src/sdk/merge.rs` | MGR-01 | `cargo nextest run --profile audit -p vanta-memory --test l1_contradiction` | `docs/dev/tasks/MGR-06.md` | 3d | 🟠 | 🔴 Alta | 🟨 | ✅ COMPLETED |
| MEMG-25 | 2 | `src/sdk/types/record.rs`, `docs/api/memory-scopes.md` | MEMG-04 (cerrada) | `cargo nextest run --profile audit -p vantadb --build-jobs 2` + `cargo clippy -p vantadb --all-targets --all-features -- -D warnings` + `cargo fmt -p vantadb -- --check` | `docs/dev/tasks/MEMG-25.md` | 5d | 🟠 | 🟠 P1 | 🟨 | ✅ COMPLETED |
| MEMG-26 | 2 | `vanta-memory/src/core/`, `docs/dev/research/memg-26-event-log.md` | MEMG-05 (frontera ADR) | `cargo nextest run --profile audit -p vanta-memory --test generation_log --build-jobs 2` | `docs/dev/tasks/MEMG-26.md` | 2sem | 🔴 | 🟠 P1 | 🟥 | ✅ COMPLETED |
| MEMG-09 | 2 | `vantadb-mcp/src/code.rs`, `vantadb-mcp/src/code_index.rs`, `docs/dev/research/mgr-23-24-memoria-proyecto.md` | MGR-24 (cerrada); coordinar con MGR-23 | `cargo nextest run --profile audit -p vantadb-mcp` | `docs/dev/tasks/MEMG-09.md` | 4sem | 🔴 | 🟠 P1 | 🟥 | ✅ COMPLETED |
| CORE-03 | 2 | `docs/dev/architecture/adr/ADR-0071-core-partition.md` | post-1.0 (solo evaluación, no mover código) | `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs` | `docs/dev/tasks/CORE-03.md` | 5d | 🟠 | 🟠 P1 | 🟨 | ✅ COMPLETED |
| FIND-1175 | 2 | `docs/dev/FASE-A.md` (kit y fichas) | artefactos públicos instalables (post-release) | `(Get-ChildItem -Recurse -File -Filter 'usuario-0*').Count` + `node scripts/docs/check-links.mjs` | `docs/dev/tasks/FIND-1175.md` | 5d | 🔴 | 🔴 P0 | 🟨 | ✅ COMPLETED |
| FIND-1116 | 2 | `docs/user/operations/BENCHMARKS.md`, `docs/dev/Backlog.md`, `docs/dev/strategy/ROADMAP.md` | — | `python evals/eval_longmemeval.py --self-test` + re-lectura del JSON (`hybrid_rrf` recall all = 0.8872) | `docs/dev/tasks/FIND-1116.md` | 1d | 🟡 | 🟠 Alta | 🟩 | ✅ COMPLETED |
| MEMG-05 | 3 | `src/sdk/api/memory.rs`, `src/sdk/merge.rs`, `docs/dev/architecture/adr/ADR-0055-multi-writer-merge-lww.md` | MEMG-03 no; independiente (FIND-303 cerrada) | `cargo nextest run --profile audit -p vantadb --test memory_multi_writer` + `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'` | `docs/dev/tasks/MEMG-05.md` | 3sem | 🔴 | 🟠 P1 | 🟥 | ✅ COMPLETED |
| MEMG-03 | 4 | `src/sdk/api/memory.rs`, `vanta-memory/src/core/ontology/mod.rs`, `vanta-memory/src/core/hooks/l1_writer.rs` | MEMG-05 | `cargo nextest run --profile audit -p vantadb --test memory_graph_lineage` + `cargo nextest run --profile audit -p vanta-memory` | `docs/dev/tasks/MEMG-03.md` | 2sem | 🔴 | 🟠 P1 | 🟥 | ✅ COMPLETED |
| PROXY-01 | 5 | `Cargo.toml`, `.github/workflows/*`, `docs/index.md`, `attic/vanta-proxy/` | Decisión owner DIST-18: publicar en 0.10.0 | `cargo nextest run --profile audit -p vanta-proxy` + gate `rg -n 'vanta-proxy' Cargo.toml .github/workflows docs/index.md` = 0 (si se mueve a `attic/`) | `docs/dev/tasks/PROXY-01.md` | 2d | 🟡 | 🟠 P1 | 🟨 | ❌ SKIP (Pregunta: «PROXY-01 y DIST-18 se contradicen (congelar hasta 1.0 vs publicar en 0.10.0). ¿Qué hago con vanta-proxy?» Respuesta: «Publicar en 0.10.0») |

### Task 1: FIND-1114 — Cerrar fila de tests de serialización con evidencia (ya verde)

- **Verificación real:** ❌ STALE (premisa refutada) → re-definida: los 3 tests que la fila da por rojos ya están arreglados por `7611c14a0` (2026-12-21). Medido: 46/46 passed, 0 failed.
- **Medición:** `cargo nextest run --profile audit -p vantadb --test sdk_serialization --test proptest_serialization_roundtrip` → `46 passed, 0 failed` (2026-12-21).
- **Gate Justificación:** premisa refutada con evidencia; el cierre con evidencia es ✅ DO (H-05: la fila no se descarta, se re-define).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. proptest flaky latente (floats NaN con igualdad exacta, `tests/proptest_serialization_roundtrip.rs:26-38,71,76,326,710`) · 2. el wire-schema es manual y vuelve a derivar con cada campo nuevo · 3. la lista de campos TS está hardcodeada (`tests/sdk_serialization.rs:420-431`).
- **Pre-mortem:** se cierra la fila y el flaky reaparece en CI; se cierra sin dejar constancia de la causa raíz; se duplica el trabajo si alguien la reabre.
- **Stop conditions:** appetite excedido | rabbit hole (arreglar el flaky) | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ 2 steps (verificar verde → cerrar fila + avance).
- **DoD multi-nivel:** Task ✅ (fila cerrada en avance con evidencia) · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟡×🟡 | flaky proptest reaparece | registrar causa y comando en avance | si CI lo vuelve a marcar |
  | 🟢×🟡 | cierre sin evidencia | citar commit + salida 46/46 | revisión del cierre |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | re-ejecutar medición | 46/46 verde | cargo nextest |
- **Notas:** causa = `7611c14a0` quitó `skip_serializing_if` de `record.rs:331,339`, sincronizó `docs/api/wire-schema.json:52-63` y la ruta TS (`tests/sdk_serialization.rs:412-419`). FIND-1115 depende de esta fila. **SKILLS_CARGADAS:** `systematic-debugging`, `test-driven-development`, `writing-plans`.

### Task 2: FIND-1115 — CI verde en el commit del tag de release

- **Task file:** [FIND-1115](../tasks/complete/FIND-1115.md)
- **Verificación real:** ✅ CÓDIGO-REAL con matiz — no existe gate: `release.yml:6-8` dispara en `push: main` y `:49-53` deja que release-plz cree el tag sin mirar CI; el único gate reutilizable (`ci-gate.yml`) solo lo llaman `nightly.yml:101` y `certification.yml:96`, y mide HEAD de main (`ci-gate.yml:44`).
- **Medición:** `gh run list --branch develop --limit 25` → rojos residuales hoy: `CI: Fleet` (run 50864848188), `CI: Rust` (50856764134, 51m44s).
- **Gate Justificación:** el mecanismo exacto ya existe (`ci-gate.yml:46-67`, 19 contextos REQUIRED + EST-03); solo falta invocarlo sobre el SHA taggeado.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. «todos success» literal choca con EST-03 (workflows con `paths:` sin check-run → falsos rojos) · 2. `CI: Rust` tarda 34–63 min y añade latencia al tag automático · 3. confundir CI de develop (alarma) con CI del SHA del tag (puerta, RULES.md §14).
- **Pre-mortem:** el gate bloquea releases legítimos por contextos no-required; el token de `gh api` no tiene permisos de checks; el tag se crea igual desde release-plz sin pasar por el gate.
- **Stop conditions:** appetite excedido | rabbit hole (arreglar rojos ajenos) | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (permisos del token en el workflow) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ (gate invocado + test) · Commit ✅ · Release ✅ (se prueba en el próximo tag).
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | falsos rojos por EST-03 | reusar política `success|skipped|neutral` | primer run |
  | 🟡×🔴 | tag sin gate | gate antes de `release-plz release` | revisión del workflow |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | reusar ci-gate sobre SHA del tag | hecho: `resolve-release-target` espeja `should_release` + `ci-gate` reusable con `sha`/`wait`; actionlint 0, fixtures 29/29, review P2-01 ✅ | gh api / bash |
- **Notas:** comparte `.github/workflows/` con FIND-1147 (perf gate) y FIND-1117 (depende de esta). **SKILLS_CARGADAS:** `ci-cd-and-automation`, `systematic-debugging`, `git-workflow-and-versioning`, `pr-feedback-quality-gate`.

### Task 3: FIND-1118 — fsync real en `flush()` del engine (checkpoint)

- **Verificación real:** ✅ CÓDIGO-REAL — `vs.read().flush()` (`maintenance.rs:62`) → `File::flush` (`vfile.rs:1514-1522`) → `MmapMut::flush` (`vfile.rs:815-821`); el propio comentario `vfile_mmap.rs:155-157` dice que no es fsync.
- **Medición:** `rg -n 'sync_data' src/storage/engine/maintenance.rs` → 0 matches (exit 1).
- **Gate Justificación:** hueco de durabilidad real: `checkpoint_seq` se escribe (`maintenance.rs:103-111`) tras el fsync del WAL (:85) pero el vstore solo hace msync.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. corromper el checkpoint en crash si el orden fsync→checkpoint cambia mal · 2. en Windows el fsync de directorio es no-op (`src/utils/fs.rs:102-120`) · 3. el failpoint `mmap_flush_fail` (`vfile.rs:1516-1520`) no distingue msync de fsync → sin test de power-loss real sin failpoint nuevo.
- **Pre-mortem:** test de durabilidad no cubre el camino `flush()`; regresión de rendimiento por fsync en cada flush; `compact_wal` resetea `checkpoint_seq` a 0 (`:225-228`) y enmascara el hueco.
- **Stop conditions:** appetite excedido | rabbit hole (failpoint nuevo) | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (coste del fsync en flush periódico) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟡×🔴 | crash entre msync y checkpoint | fsync vstore antes de escribir checkpoint_seq | test de recovery |
  | 🟡×🟠 | latencia de flush | medir con bench antes/después | bench |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | test RED (`vstore_sync_fail` aún inexistente) | 1 failed — «flush must surface the failed vector-store fsync» | nextest --features failpoints · 2 | `sync_data` del vstore tras msync + failpoint | 4/4 tests de flush/checkpoint verdes; módulo maintenance 103/103 | nextest --features failpoints · 3 | contrato del plan | literal → 0 tests (exit 1, default-filter); corregido `--ignore-default-filter -E 'binary(…)'` → 21/21 passed | campaign_verify_cmd |
- **Notas:** reusado el patrón `sync_data` de `src/wal.rs:1169`; no hizo falta tocar `vfile.rs`/`vfile_mmap.rs` (el campo `pub(crate) file` es accesible desde el mismo crate, ya usado por `archive.rs:39`). No hay rename en este paso ⇒ `sync_parent_dir` no aplica (además es no-op en Windows). Antecedentes FIND-1035 y FIND-246. **Defecto del contrato del plan:** `-E 'test(durability_recovery) or …'` matchea nombres de test (no de binario) y el `default-filter` del perfil audit excluye los 3 binarios pesados → 0 tests; la intención se verifica con `--ignore-default-filter -E 'binary(durability_recovery) or binary(chaos_integrity) or binary(wal_resilience)'` (21/21). Corregir la fila del plan en la próxima pasada del orquestador. Zona compartida con FIND-903/904/905 (tiers vectoriales). **SKILLS_CARGADAS:** `systematic-debugging`, `rust-write-tests`, `code-review-and-quality`.

### Task 4: FIND-1119 — Corregir ejemplos del getting-started contra el SDK real

- **Verificación real:** ✅ CÓDIGO-REAL — las 4 llamadas del doc fallan contra el wheel 0.10.0 instalado: `Client.open` (`getting-started.md:42`), `put(key=,text=)` (:45-46), `search(query=,limit=)` (:64-67), `hit.text` (:70), `forget("key",mode=)` sin namespace (:85,88-89).
- **Medición:** `node scripts/docs/check-doc-examples.mjs --json` → missing = 1 (`:42`); sondas `python -c` → 4/4 grupos fallan en runtime.
- **Gate Justificación:** doc público falso; el gate estático solo valida atributos (caza `Client.open`), no kwargs.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. el gate estático no valida kwargs ni ejecuta → hay que añadir sondas o confiar en PYTHON_SDK.md · 2. `hit.text` queda `unresolved` por falta de inferencia · 3. `:29` afirma `vantadb = "0.9"` con workspace 0.10.0.
- **Pre-mortem:** se corrigen ejemplos a mano y vuelven a derivar; se baja el budget a 0 sin corregir `:42`; se corrige el doc equivocado (`docs/wiki/contributor/getting-started.md`).
- **Stop conditions:** appetite excedido | rabbit hole (mejorar el checker) | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps (corregir 5 zonas → `--max-missing=0`).
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟡 | drift spec↔doc | copiar de `docs/api/PYTHON_SDK.md` (canónico) | revisión |
  | 🟢×🔴 | doc equivocado | ruta exacta `docs/user/guide/getting-started.md` | pre-commit |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | baseline (pre-fix) | 1 missing `:42`, 4/4 grupos fallan en runtime | check-doc-examples + sondas | · | 2 | corregir 5 zonas + versión `:29` | formas viejas → 0 hits | edición + PYTHON_SDK.md canónico | · | 3 | checker + sonda de bloques del doc | EXIT=0; 3/3 blocks OK (antes EXIT=1) | check-doc-examples + find1119-run-doc.py | · | 4 | fix `text_query` sin stemming (`theme preference` → 0 hits → `dark monochrome theme` → 1 hit) | búsqueda real con resultado | sonda probe4 | · | 5 | docs gates (2 fixes propios: frontmatter task file + link plan → `complete/`) | LINKS/DOCS/GENINDEX = 0/0/0 | check-links, check-docs, gen-index | · | 6 | review P2-01 agente distinto (3 rondas) | CHANGES→CHANGES→**APPROVE**, premisa confirmada, 5 findings aplicados | vanta-review-find1119 (deepseek, modelo distinto) | · | 7 | OCR | 0 reviewable (docs-only), 0 Critical/High | ocr-review.ps1 |
- **Notas:** PYTHON_SDK.md ya es correcto (`:37,:104,:341,:654`); gate compartido con FIND-263 (cerrada). Deuda registrada: `PYTHON_SDK.md:657-672` (forget con `key=`/`filters=`/`reason=`) tiene drift → FIND futuro, fuera de zona. Review halló prosa falsa post-fix (soft-forget «instantly hiding» — refutado por sonda: sigue visible por default, `exclude_superseded=True` lo oculta) y terminología imprecisa («tombstone» vs `invalid_at_ms`, `src/sdk/api/memory.rs:3021`). **SKILLS_CARGADAS:** `documentation-skill`, `source-driven-development`, `writing-guidelines`.

### Task 5: MGR-01 — ADR de placement de gobernanza (dónde vive cada dimensión)

- **Verificación real:** ✅ CÓDIGO-REAL parcial — las tres casas existen (`Cargo.toml:760`, `vantadb-mcp/Cargo.toml:16,33`, `vantadb-server/Cargo.toml:31`, ciclo en `ADR-0063:98-100`); REFUTADO que exista una «regla core/server» vigente en `.opencode/rules/`.
- **Medición:** `rg -il "partici|governance" docs/dev/architecture/adr` → sin ADR de placement; último ADR `ADR-0069` → siguiente `0070`.
- **Gate Justificación:** bloquea a MGR-02/03/05/06/07/08/09/14/17/23 (dependencia declarada); su DoD nombra `NNN_governance-placement.md`, que no sigue la convención `ADR-NNNN-kebab-slug.md`.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. la IA decide placement (Regla 5: el ADR lo articula el owner, la IA solo aporta evidencia) · 2. `.opencode/` es repo separado (Gate H) · 3. el research-doc citado por `docs/dev/avance/investigaciones.md:54` no existe.
- **Pre-mortem:** ADR con nombre fuera de convención; ADR decide placement sin evidencia de duplicación; se olvida el registry de claves del core (ADR-0057 «One hierarchy, not two»).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (decisión final del owner) · ⬇️ 3 steps (evidencia → ADR propuesto → review).
- **DoD multi-nivel:** Task ✅ (research-doc + ADR propuesto) · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🔴 | IA decide por el owner | ADR marcado `proposed`, evidencia medible | gate de review |
  | 🟡×🟠 | convención de nombre | `ADR-0070-kebab-slug.md` | pre-commit |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | recopilar evidencia | pendiente | cargo tree |
- **Notas:** hermanos cerrados como research-doc + Cierre MGR: `docs/dev/tasks/closed/MGR-10.md`, `MGR-13.md`; `MGR-24` en complete. 15 filas MGR hoy (la cabecera del Backlog dice 18 → corregir al cerrar). **SKILLS_CARGADAS:** `writing-plans`, `brainstorming`, `documentation-and-adrs`, `documentation-skill`.

### Task 6: FIND-1117 — Checklist pre-flight del release verificable

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — el checklist existe en `PUBLISH.md:25-70` (12 ítems; 1-7 = trampas del post-mortem), duplicado en `.opencode/AGENTS.md:49-75` (7 ítems). REFUTADA la ruta del post-mortem: `docs/dev/reviews/2026-10-20-release-v0.9.0-postmortem.md` no existe (unificado en `REVIEW-UNIFICADO-2026-12-18.md`).
- **Medición:** `(Select-String -Path docs/dev/workflow/PUBLISH.md -Pattern '^\d+\. \*\*').Count` → 12; `PUBLISH.md` = 553 líneas.
- **Gate Justificación:** la ruta muerta sigue citada en `REVIEW-UNIFICADO-2026-12-18.md:305` (U-162), `PUBLISH.md:21,29` y la tabla del `AGENTS.md` raíz; la ejecución real exige al owner (secrets, publish real, 2FA).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. editar PUBLISH.md sin `.opencode/AGENTS.md` (drift 12 vs 7) · 2. firmar el checklist sin poder probar el token · 3. no hay task file del release 0.10.0 donde adjuntar evidencia.
- **Pre-mortem:** checklist «verificado» por lectura y no por ejecución; triple copia divergente; link text que miente.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (quién firma) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release ✅ (`verify-release.ps1 -Smoke` post-release).
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | triple copia divergente | fuente única PUBLISH.md + puntero desde AGENTS | review |
  | 🟡×🔴 | evidencia no firmable | marcar ítems owner-required | gate de release |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | unificar ruta y checklist | pendiente | markdownlint |
- **Notas:** depende de FIND-1115; misma zona CI/release que FIND-1169; U-163 (bump `Formula/vantadb.rb`) relacionada. **SKILLS_CARGADAS:** `documentation-skill`, `ci-cd-and-automation`, `shipping-and-launch`, `writing-plans`.

### Task 7: MGR-02 — Contrato de marcas REAL/PARCIAL formalizado in-repo

- **Verificación real:** ✅ CÓDIGO-REAL parcial — la fila apunta a `CONTRIBUTING.md` raíz, que **no existe** (vive en `.github/CONTRIBUTING.md`, 93 líneas, movido en `dd4289825`) y ahí no hay marcas (grep 0 hits). El contrato «Propuesta Anexo A» es solo Notion.
- **Medición:** `rg -n "REAL|PARCIAL|PROPUESTA" .github/CONTRIBUTING.md` → 0 hits; `rg -c '^\| `MGR-' docs/dev/Backlog.md` → 15 filas (la cabecera dice 25).
- **Gate Justificación:** la taxonomía operativa ya existe (marcas emoji del Backlog + veredictos VIVA/PARCIAL-REAL/CAMBIADA/NO-VERIFICABLE de los sweeps PARCIALES-*); falta formalizarla.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. formalizarla en Notion otra vez · 2. gate de marcas sin mordida fuera del PR de release (FIND-719) · 3. deriva si no hay check automático.
- **Pre-mortem:** contrato escrito en un path que se vuelve a mover; marcas sin validación mecánica; contradice MGR-01.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 3 steps (redactar contrato → check con self-test → enlazar desde Backlog).
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟡 | path deriva | citar `.github/CONTRIBUTING.md` | review |
  | 🟡×🟠 | sin gate | script con `--self-test` (precedente `stamp-frontmatter.mjs:125`) | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | redactar contrato | ✅ sección Documentation Claims + checklist en .github/CONTRIBUTING.md | docs | · | 2 | review P2-01 | 12 hallazgos (0 P0/P1) → 12 corregidos | vanta-review |
- **Notas:** `dev-tools/check-closure.ps1` es la invariante mecánica de cierre (`.githooks/pre-commit:165`, `pre-push:245`). **SKILLS_CARGADAS:** `documentation-skill`, `writing-plans`, `constraint-driven-development`.

### Task 8: MGR-03 — Research-doc de las 8 dimensiones de gobernanza

- **Verificación real:** ✅ CÓDIGO-REAL — no hay research-doc `mgr-03-*`; MGR-01 sigue pendiente y su ADR no existe; el contenido fuente (hub Notion) no está en el repo.
- **Medición:** `Get-ChildItem docs/dev/research | ? Name -match 'mgr-03'` → 0; `git grep governance-placement -- docs` → 0 hits.
- **Gate Justificación:** depende de MGR-01 (mismo plan) y MGR-02; sin acceso al hub Notion, 2-3d es optimista.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. depender de contenido Notion-only · 2. contradecir el placement de MGR-01 · 3. solaparse con MGR-05/07/14/18 (semántica por dimensión ya implementada).
- **Pre-mortem:** research-doc que repite la fila; dimensiones sin evidencia de código; Cierre MGR sin preguntas al owner.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (hub Notion) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | Notion-only | pedir export o citar referencias existentes | kickoff |
  | 🟡×🟠 | solape con otras MGR | tabla de ownership por dimensión | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | mapear D1-D8 a filas existentes | pendiente | grep |
- **Notas:** patrón de frontmatter: `docs/dev/research/MGR-09-retention-policy.md:1-7`. **SKILLS_CARGADAS:** `documentation-skill`, `spec-driven-development`, `documentation-and-adrs`.

### Task 9: MGR-05 — Spec final de entity resolution (automática)

- **Verificación real:** ✅ CÓDIGO-REAL — el slice determinista existe (`Fellegi-Sunter` `src/entity/linking.rs:1,6`; `ManualLink` `:322`; `match_score` `:366`; `link_entities` `:559`) y lo automatizado falta (`rg -c "auto_resolve_entities" src` → 0).
- **Medición:** `rg -n "pub struct ManualLink" src/entity/linking.rs` → `:322`; `rg -c "auto_resolve_entities" src` → 0.
- **Gate Justificación:** WIRE-05 (cerrada) dejó a MGR-05 como dueña de la spec final; MGR-17 depende de ella.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. O(n²) todos-contra-todos (`linking.rs:572-573`) sin marcador `ponytail:` · 2. LLM-juez exige `LlmRunner` host-neutral · 3. `match_score` (~159 líneas) y `link_entities` (~166) ya violan V.4.
- **Pre-mortem:** spec que promete auto-resolve sin coste; romper la API pública (`tests/api/public-api.txt:2775-2777`); ignorar MGR-01.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (umbral, coste O(n²)) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | O(n²) | marcador ponytail + bloqueo por tamaño | bench |
  | 🟡×🔴 | API break | `cargo test -p vantadb --test public_api` | pre-commit |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | spec + slice mínimo | pendiente | nextest |
- **Notas:** zest de tests: `linking_tests.rs` 15, `checker_tests.rs` 23, `tests.rs` 11; boost RRF en `src/sdk/search/fusion.rs:176,412`. **SKILLS_CARGADAS:** `brainstorming`, `writing-plans`, `documentation-skill`, `codebase-memory`.

### Task 10: MGR-06 — Resolución de conflictos entre axiomas (AGM/TMS)

- **Verificación real:** ✅ CÓDIGO-REAL — `detect_conflicts`/`resolve_conflict` no existen en código; solo `[PROPUESTA]` en `docs/specs/SPEC.md:19`, `ROADMAP-v0.7.md:28,37`.
- **Medición:** `rg -n "detect_conflicts|resolve_conflict" src vanta-memory` → 0 matches de definición.
- **Gate Justificación:** piezas existentes reutilizables: `superseded_by` (`record.rs:474-482`), `LABEL_SUPERSEDED_BY` (`src/sdk/api/graph.rs:26`), merge supersede (`src/sdk/merge.rs:49`), `mark_contradiction` (`lifecycle.rs:96`), `resolve_contradictions` (`dream/mod.rs:382`).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. cerrar antes que MGR-01 · 2. confundir la heurística `resolve_contradictions` con AGM/TMS formal · 3. solape con MEMG-01/MGR-12.
- **Pre-mortem:** spec gigante sin slice; axiomas como records sin reglas propias; retirada de creencias sin justificación IN/OUT.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (semántica de retirada, nogoods) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | duplicar supersede | reusar `superseded_by` | review |
  | 🟡×🔴 | contradicción silenciosa | test `l1_contradiction` | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | spec + slice | pendiente | nextest |
- **Notas:** harness `vanta-memory/tests/l1_contradiction.rs`, `dreaming.rs`, `l1_semantics_v2.rs`; `vantadb-mcp/tests/mcp_tests.rs:474,7198`. **SKILLS_CARGADAS:** `brainstorming`, `spec-driven-development`, `documentation-and-adrs`.

### Task 11: MEMG-25 — Tipos SDK `MemoryScope` (spec ya escrita)

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — `MemoryScope` no existe en código (0 hits), pero `docs/api/memory-scopes.md` ya existe como propuesta (93 líneas, DIST-19 S7, `d2f45557d`) y `memory-events.md:62` la referencia.
- **Medición:** `rg -c "MemoryScope" src/sdk/types vanta-memory` → 0; `rg -c "MemoryScope" docs/api/memory-scopes.md` → >0.
- **Gate Justificación:** el spec declara identidad (`memory_node_id` no cambia), enums wire lowercase con rechazo en parse y defaults por campo → implementable sin ADR nuevo.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. drift spec↔código (el spec promete «plus SDK types» y no hay ninguno) · 2. contradecir la tenancy de MEMG-04 · 3. tensión con `docs/dev/extraccion/agno/BACKLOG.md:49` («no crear otro tipo»).
- **Pre-mortem:** tipo nuevo que duplica `RecallScope`; migración legacy sin defaults; romper `MemoryRecord` (22 campos).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (mapeo a tipos existentes) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | tipo duplicado | mapear a `RecallScope`/`ProfileIsolation` | review |
  | 🟡×🔴 | wire break | enum lowercase + rechazo en parse | tests |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | tipos + tests | pendiente | nextest |
- **Notas:** unit tests en `src/sdk/types/record.rs:924`; integración `vanta-memory/tests/recall.rs`, `ver04_governance.rs`, `memg10_trust_gate.rs`; EGO-08 cita MEMG-25. **SKILLS_CARGADAS:** `spec-driven-development`, `documentation-skill`, `test-driven-development`.

### Task 12: MEMG-26 — Event log semántico (spec-first + slice mínimo)

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — `MemoryCaptured`/`event_id` → 0 hits; `vanta-memory/src/core` tiene 15 módulos sin event log semántico. Existen sustratos adyacentes: `memory_generation_log` (MEM-41), `AuditLogger`, linaje `superseded_by`/`derived_from`.
- **Medición:** `rg -c "MemoryCaptured|event_id" src vanta-memory` → 0; `(Get-ChildItem vanta-memory/src/core -Directory).Count` → 15.
- **Gate Justificación:** freeza frontera con genlog, audit log y FIND-303 (event-log de transporte) antes de escribir tipos.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. tres logs con vocabularios distintos sin ADR · 2. refs cruzadas (`causal_parent`) exigen IDs estables entre namespaces · 3. retención/GC y GDPR si se guardan refs a contenido.
- **Pre-mortem:** log que nunca se lee; duplicar genlog; crecer sin presupuesto (`memory-budget.md`).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (modelo causal, retención) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | log duplicado | ADR de frontera primero | gate |
  | 🟡×🔴 | GDPR | borrado en cascada (tests `erasure*.rs`) | audit |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | ADR + slice | pendiente | nextest |
- **Notas:** plantilla exacta = `vanta-memory/tests/generation_log.rs` (helper `test_db()`, 4 tests); 60 tests de integración en `vanta-memory/tests/`. **SKILLS_CARGADAS:** `writing-plans`, `brainstorming`, `documentation-skill`, `codebase-memory`.

### Task 13: MEMG-09 — Track PI (memoria de proyecto/ingeniería) spec

- **Verificación real:** ✅ CÓDIGO-REAL parcial, con fila stale: spec **restaurada** el 2026-12-12 (`15d78da93`); `code_files` **ya implementado** (`vantadb-mcp/src/code.rs:189,415`) con commits `d3738ec63` (FIND-1030) y `68d920898` (FIND-1072); `code_index.rs` = 9.888 B / 211 líneas (el indexador vive en `vantadb-code` desde `bb47e4a6c`).
- **Medición:** `rg -n "not supported" vantadb-mcp/src/code.rs` → 0 hits; `(Get-Item vantadb-mcp/src/code_index.rs).Length` → 9888.
- **Gate Justificación:** el pendiente real (spec Track PI + Cierre MGR) sigue abierto; MGR-24 cerrada dejó la spec de investigación.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. re-abrir trabajo ya hecho por creer la fila · 2. `code.rs` = 1522 líneas / 9 schemas + dispatch (baja cohesión) · 3. MGR-23 abierta (coordinación).
- **Pre-mortem:** spec que reimplementa `code_files`; duplicar FIND-1030/1072; ignorar la restauración de la spec.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (qué queda real) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | trabajo duplicado | re-medir antes de actuar | kickoff |
  | 🟡×🟠 | God module `code.rs` | declarar split como follow-up | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | re-medir y escribir spec | pendiente | nextest |
- **Notas:** harness `vantadb-mcp/tests/code_tests.rs` (23 tests), `code_index_tests.rs` (43). **SKILLS_CARGADAS:** `brainstorming`, `writing-plans`, `documentation-skill`, `vantadb-mcp`.

### Task 14: CORE-03 — ADR de partición del core (solo evaluación)

- **Verificación real:** ✅ CÓDIGO-REAL — no existe ADR de partición; `src/` = 298 ficheros, `config.rs` 176 742 B / 4313 líneas, `memory.rs` 320 597 B / 7285 líneas, 72 ADRs (la fila cita 268/99KB/111KB/69).
- **Medición:** `(Get-ChildItem src -Recurse -File).Count` → 298; `(Get-Item src/sdk/api/memory.rs).Length` → 320597.
- **Gate Justificación:** Apéndice V.1 exige ADR para reorganizar `src/`; la fila ya dice «solo evaluación + ADR, NO mover código pre-1.0».
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. que el ADR acabe moviendo código pre-1.0 · 2. sacar del core el registry de claves (ADR-0057) · 3. sobre-diseñar la partición.
- **Pre-mortem:** ADR sin criterios; partición que rompe `vantadb-mcp`/server; cifras de la fila copiadas sin re-medir.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 2 incógnitas (criterio de corte, coste) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟡×🔴 | mover código pre-1.0 | ADR solo, sin cambios de código | review |
  | 🟠×🟠 | partición sobre-diseñada | criterios mínimos + ponytail-review | review |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | medir acoplamiento | pendiente | codegraph |
- **Notas:** marcas de verificación: `docs/dev/tasks/complete/FIND-818.md:127`, `docs/dev/avance/meta.md:410`; umbrella FIND-759/FIND-671. **SKILLS_CARGADAS:** `writing-plans`, `documentation-skill`, `codebase-memory`, `ponytail-review`.

### Task 15: FIND-1175 — Kit FASE-A: actualizar alcance y fichas (test humano)

- **Verificación real:** ✅ CÓDIGO-REAL con cifra refutada — el gate está diferido (`docs/dev/FASE-A.md:30-33`), kit y checklist existen; la fila pide 5 fichas `usuario-01..05` pero el kit declara 2–3 desarrolladores y `usuario-01..03` (`:39,:71,:134`).
- **Medición:** `(Get-ChildItem -Recurse -File -Filter 'usuario-0*').Count` → 0; `rg -n '2–3 desarrolladores' docs/dev/FASE-A.md` → 3 hits.
- **Gate Justificación:** la prueba real la ejecutan humanos (owner/evaluadores); el alcance del agente es dejar el kit coherente y listo (fichas, rango, versión).
- **Gate Result:** ✅ DO (alcance: preparación del kit; la ejecución del Stranger Test queda al owner)
- **Top 3 riesgos:** 1. el gate se redactó para v0.10.0 y lo publicado es 0.9.0 · 2. DX-10 cubre instalación offline, no registros públicos · 3. ambigüedad del «Quickstart de 60s».
- **Pre-mortem:** kit que dice 5 y plantilla de 3; test imposible de pasar por versión publicada; confundir quickstart MCP con put/get/search.
- **Stop conditions:** appetite excedido | rabbit hole (ejecutar el test) | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (versión objetivo) · ⬇️ 2 steps (coherencia del kit → handoff al owner).
- **DoD multi-nivel:** Task ✅ (kit coherente + handoff) · Commit ✅ · Release N/A (la validación la hace el owner).
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | versión publicada ≠ gate | marcar prerequisito post-release | kickoff |
  | 🟡×🔴 | falso positivo del test | checklist §2 con evidencia por ítem | owner |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | alinear cifras y fichas | pendiente | docs |
- **Notas:** fila hermana `Backlog-negocio.md:122` (FASE-A/R-05, owner); consumidores `docs/api/VANTA_MEMORY.md:199`, `docs/dev/backlog-notion.md:16` (N-03). **SKILLS_CARGADAS:** `documentation-skill`, `prototyping-testing`, `ux-heuristics`.

### Task 16: FIND-1116 — Cerrar (o re-certificar) el gate D2 de LongMemEval

- **Verificación real:** ❌ STALE (premisa refutada) → re-definida: la corrida oficial 500q ya se ejecutó y D2 está certificado: `hybrid_rrf` = 0.8872 / 0.9787 (PASS ≥ 0.85), artefacto `evals/results/longmemeval_ablation_all_fixed.json` (500 questions, 2026-11-22), cierre `docs/dev/tasks/complete/FIND-655.md:18`.
- **Medición:** `python -c "import json;d=json.load(open('evals/results/longmemeval_ablation_all_fixed.json'));print(d['ablation_results']['hybrid_rrf']['recall_at_k']['all'])"` → `0.8872`.
- **Gate Justificación:** si lo que se quiere es re-certificar en HEAD serían 63 commits después → es una tarea nueva (re-corrida), no esta fila; ROADMAP.md:68 sigue diciendo «re-corrida en curso» (stale).
- **Gate Result:** ✅ DO (alcance: self-test + actualizar ROADMAP + cerrar fila con evidencia; la re-corrida completa es plan-adjust si el owner la pide)
- **Top 3 riesgos:** 1. dataset 277 MB y cache gitignoreados → no reproducible en clon limpio · 2. re-corrida de horas · 3. marcar PASS sin re-verificar el JSON.
- **Pre-mortem:** cerrar sin mirar HEAD; lanzar la corrida completa sin querer; tocar BENCHMARKS.md sin evidencia.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 2 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟡×🟠 | evidencia stale | releer JSON + commit citado | cierre |
  | 🟢×🔴 | corrida accidental | no lanzar full run | --self-test |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | self-test + cierre | pendiente | eval_longmemeval |
- **Notas:** `python evals/eval_longmemeval.py --self-test` (offline). GTM-08 desbloqueado por D2. **SKILLS_CARGADAS:** `documentation-skill`, `progreso`, `writing-plans`.

### Task 17: MEMG-05 — Residual multi-escritor + ADR-0055 stale

- **Verificación real:** ✅ CÓDIGO-REAL en el núcleo (merge_record `memory.rs:3348`, `merge_record_inner` `:3364`, `resolve_merge` `src/sdk/merge.rs`, ADR-0055 accepted) con punteros refutados (`:2319` → `:3348`; el `merge.rs:115` previo apuntaba a `content_bytes`, no a `resolve_merge`); FIND-303 **cerrada** (`docs/dev/tasks/complete/FIND-303.md`, `9f2484ce9`), así que «el pendiente se ejecuta vía FIND-303» está refutado.
- **Medición:** `rg -n "fn merge_record" src/sdk/api/memory.rs` → 3348, 3364 (prod; + 5103, 5813 nombres de test); `rg -c "fn merge_record" tests/memory_multi_writer.rs` → 11.
- **Gate Justificación:** residual real = ADR stale (consecuencia 8 describía lock por handle, superado por FIND-661) y transporte/vector clocks sin dueño vivo; `MergePolicy::Supersede` SÍ tiene consumidor parcial (`src/sdk/api/memory.rs:1670`, banda Supersede del FastGate) → se documenta la semántica, no se retira (retirarla sería breaking público, Gate D).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `put` concurrente vs merge en la misma clave fuera de v1 (`merge.rs:32-36`) · 2. skew de relojes de pared · 3. tocar `memory.rs` (7285 líneas) chocando con MEMG-03.
- **Pre-mortem:** implementar vector clocks sin dueño; romper convergencia 11/11; ADR editado sin decisión.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (¿vector clocks ahora o nunca?) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟡×🔴 | pérdida de escritura concurrente | tests de convergencia | CI |
  | 🟠×🟠 | conflicto con MEMG-03 | wave separada | wave gate |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | re-medir premisa + corregir ADR-0055 (Decision 5; consecuencias 6/8) | ADR sin claims stale; contrato 11/11 + 26/26 | rg / nextest | · | 2 | documentar `MergePolicy` | consumidor medido (`memory.rs:1668-1688`); `memory.rs` sin tocar; golden intacto | rustdoc | · | 3 | review P2-01 adversarial | ✅ approve por `vanta-review` (contexto fresco); 2 Medium + 4 Low aplicados | vanta-review | · | 4 | cierre | fila del Backlog retirada; avance registrado; commit local `docs(MEMG-05)` | progreso |
- **Notas:** `merge_record_inner` 92 líneas (`memory.rs:3364-3455`, V.4); 11 unit en `src/sdk/merge_tests.rs`; callers HTTP `src/server/handlers.rs:254-264` y MCP `memory_merge`. **SKILLS_CARGADAS:** `progreso`, `writing-plans`, `test-driven-development`, `documentation-skill`.

### Task 18: MEMG-03 — Linaje L1–L3: residual real

- **Verificación real:** ✅ CÓDIGO-REAL parcial con residual refutado: «L1 batch-flushed sin linkage (D1b)» ya está implementado (`l1_writer.rs:576-607`, `5a206d93f` 2026-12-06). Queda: query de linaje con scope para persona (ausente, `ADR-0066:460-461`) y procedencia a nivel mensaje (diferida; `l0_namespace` privada `l0_recorder.rs:667`).
- **Medición:** `rg -n "fn reconcile_lineage_edges" src/sdk/api/memory.rs` → 390 (fila: 187); `rg -n "fn ensure_lineage_edge" vanta-memory/src/core/ontology/mod.rs` → 274 (fila: 262).
- **Gate Justificación:** ADR-0066 accepted; `ensure_lineage_edge` es punto único con 6 sitios de producción.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. check-then-act no atómico (`ontology/mod.rs:265-270`) → depende de MEMG-05 · 2. `FIND-756-impl.md` está `status: active` (zona compartida) · 3. `memory.rs`/`l1_writer.rs` = God files.
- **Pre-mortem:** reimplementar D1b ya hecho; query sin scope que filtre datos de persona; romper 12 tests de linaje.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada.
- **Uphill/Downhill:** ⬆️ 1 incógnita (scope de persona) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | race check-then-act | MEMG-05 antes | wave |
  | 🟡×🔴 | fuga de datos de persona | test de scope | CI |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | 1 | query con scope | pendiente | nextest |
- **Notas:** `reconcile_lineage_edges` 5 args/~55 líneas y `ensure_lineage_edge` 5 args/~57 líneas con 3 niveles de anidamiento (V.4 🟡); tests `memory_graph_lineage.rs` (12). **SKILLS_CARGADAS:** `writing-plans`, `systematic-debugging`, `codebase-memory`.

### Task 19: PROXY-01 — Mover vanta-proxy fuera del producto activo

- **Verificación real:** 🟡 VERIFICAR (bloqueada por decisión) — el freeze está materializado (`publish=false` `vanta-proxy/Cargo.toml:7`, fuera de default-members, `CATEGORY: EXPERIMENTAL` `Cargo.toml:745`), pero no existe `attic/` y hay referencias activas (`Cargo.toml:59,729`, workflows, `docs/index.md`). Se contradice con DIST-18 («DESBLOQUEADA: se publica en v0.10.0») y con `PUBLISH.md:398` («No publish (until 1.0.0)»).
- **Medición:** `rg -n 'vanta-proxy' Cargo.toml .github/workflows docs/index.md` → referencias > 0; `Test-Path attic` → False.
- **Gate Justificación:** `Pregunta:` «PROXY-01 y DIST-18 se contradicen (congelar hasta 1.0 vs publicar en 0.10.0). ¿Qué hago con vanta-proxy?» `Respuesta:` «Publicar en 0.10.0». Decisión del owner (2026-12-21): se publica vanta-proxy en el tren 0.10.0 → PROXY-01 (mover a attic/) queda sin efecto; la tarea de publicación es DIST-18.
- **Gate Result:** ❌ SKIP (Pregunta: «PROXY-01 y DIST-18 se contradicen (congelar hasta 1.0 vs publicar en 0.10.0). ¿Qué hago con vanta-proxy?» Respuesta: «Publicar en 0.10.0»)
- **Top 3 riesgos:** 1. mover a attic mientras se pretende publicar · 2. romper CI que compila vanta-proxy · 3. `docs/index.md` es generado (`node scripts/docs/gen-index.mjs --write`).
- **Pre-mortem:** doble trabajo si el owner decide publicar; refs rotas; `dev-tools/verify_staged.ps1:56` y `target-cleanup.ps1:555` desactualizados.
- **Stop conditions:** decisión del owner pendiente.
- **Uphill/Downhill:** ⬆️ 1 incógnita (decisión) · ⬇️ 3 steps.
- **DoD multi-nivel:** Task ❌ (skip por decisión owner) · Commit N/A · Release vía DIST-18.
- **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |---|---|---|---|
  | 🟠×🟠 | trabajo en balde | no empezar hasta decisión | owner |
  | 🟡×🟠 | refs rotas | gate `rg` = 0 | cierre |
- **Iteraciones:** | # | Acción | Resultado | Herramienta | · | — | — | — | — |
- **Notas:** 19 suites en `vanta-proxy/tests/`; `docs/index.md` generado desde frontmatter. **SKILLS_CARGADAS:** `documentation-skill`, `ci-cd-and-automation`, `writing-plans`.

---

## Notas del run

- **Criterio de selección:** 113 pendientes → excluidas 5 por respuesta del usuario («excluir las bloqueadas y las que no sean de codigo»): `NOT-06` (Notion/owner), `MKT-19` (marketing), `FIND-334` (decisión owner), `FIND-654` (espera upstream), `OLD-01` (Futuro). Quedan 108 → 6 planes de 18. Orden: prioridad (P0/P1 primero), desempate por esfuerzo.
- **Reordenamiento por Paso 0:** `FIND-1114` subió al Plan 1 antes de `FIND-1115`; `MGR-01` antes de `MGR-02/03/05/06`; `MEMG-05` antes de `MEMG-03`.
- **Premisas re-definidas:** ver el bloque de Resumen (6 filas).
- **plan-adjust:**
  - `FIND-1116`: por defecto se cierra con evidencia; si el owner quiere re-certificar en HEAD, abrir tarea nueva de re-corrida.
  - `PROXY-01`: ❌ SKIP por decisión owner (2026-12-21): vanta-proxy se **publica en 0.10.0** → la publicación la cubre `DIST-18` (Plan 6) y no se mueve a `attic/`.
  - `FIND-1116`: ✅ DO con alcance de cierre: self-test + ROADMAP actualizado + fila cerrada con la evidencia del JSON certificado (el owner eligió «cerrar con evidencia» el 2026-12-21).
  - `Autonomous: false` confirmado por el owner (todos los gates).
  - `FIND-1175`: ✅ DO con alcance de kit; según decisión del owner (2026-12-22) el **Stranger Test se ejecuta cuando 0.10.0 esté publicado** (los testers instalan de registros públicos; con 0.9.0 probarían otro artefacto). Una corrida con 0.9.0 solo valdría como ensayo interno, nunca como gate.
  - `DIST-18`: fuera del batch (publicación con tokens del owner); el owner decidió publicar vanta-proxy en 0.10.0.
- **Plan 1/6** de la serie `2026-12-21-batch-0N-*`.

~~~text
=== RECITATION FIND-1114 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: FIND-1114
Estado: completed
Última acción: Contrato re-verificado 46/46 + evidencia en core-engine.md + fila eliminada
Resultado: ✅
Próxima acción: Ejecutar FIND-1115 (depende de esta)
Contrato: cargo nextest run --profile audit -p vantadb --test sdk_serialization --test proptest_serialization_roundtrip ✅ (exit 0, 105.6s)
Próxima tarea si completa: FIND-1115
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1115 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: FIND-1115: CI verde en el commit del tag de release (gate antes de taggear)
Estado: completed
Última acción: release.yml invoca ci-gate.yml sobre el commit que release-plz tagea (resolve-release-target espeja should_release) + ci-gate reusable con sha/wait, settle con deadline y no-vacuidad; actionlint 0, fixtures 29/29, review P2-01 approve
Resultado: ✅
Próxima acción: FIND-1118 (siguiente de la wave 0)
Contrato: gh api commits/<tag-sha>/check-runs vs REQUIRED (EST-03) -> exit 0 · actionlint release.yml ci-gate.yml -> exit 0 · fixtures bash PASS=29 FAIL=0 · shellcheck 0 · check-links/check-docs -> exit 0
Próxima tarea si completa: FIND-1118
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1118 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: FIND-1118: fsync real del vstore antes de persistir checkpoint_seq
Estado: completed
Última acción: flush_locked fsynca cada segmento del vstore (sync_data) tras el msync y antes de escribir checkpoint_seq; failpoint vstore_sync_fail; test RED->GREEN; review P2-01 APPROVE; commit 8e3165286
Resultado: OK
Próxima acción: FIND-1119 (siguiente de la wave 0)
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --features failpoints --ignore-default-filter -E 'binary(durability_recovery) or binary(chaos_integrity) or binary(wal_resilience)' -> 21/21 passed; lib flush/checkpoint 4/4; maintenance 103/103; cargo fmt --check 0; clippy -p vantadb --all-targets --features failpoints -- -D warnings 0
evidencia:
- claim: File::flush es solo msync (no fsync) | evidencia: src/storage/vfile.rs:815-821,1514-1522 + src/storage/vfile_mmap.rs:155-157 | confianza: alta
- claim: El fsync del vstore ocurre antes del checkpoint | evidencia: src/storage/engine/maintenance.rs:72 (sync_data) antes de :127 (checkpoint_seq); failpoint vstore_sync_fail :77 dispara solo tras el fsync | confianza: alta
- claim: El contrato literal del plan no selecciona tests | evidencia: campaign_verify_cmd literal -> exit 1 '0 tests run'; corregido -> exit 0 21/21 | confianza: alta
- claim: Review P2-01 por agente distinto | evidencia: vanta-review ses_d649736f2ffe5FLa99Th6DDm1a: veredicto final APPROVE | confianza: alta
artefactos: docs/dev/tasks/FIND-1118.md, target/ocr-find1118.json
invariantes: checkpoint_seq nunca avanza sobre datos no durables (WAL+vstore+indice); ERR-010 no se invierte; compact_wal deja checkpoint_seq=0 tras rotate_all
deuda: test de power-loss real -> FIND-1123 (Plan 3); vector_index.bin mmap no se fsynca aqui (artefacto derivable, fuera de scope)
queda_pendiente: nada del task; el contrato literal del plan quedo corregido en la fila
Próxima tarea si completa: FIND-1119
=== END RECITATION ===
~~~

~~~text
=== RECITATION MGR-01 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: MGR-01
Estado: completed
Última acción: ADR-0070 proposed + research mgr-01; gates links/docs/coverage a 0
Resultado: ✅
Próxima acción: Ejecutar MGR-02 (Dep: MGR-01 satisfecha por ADR-0070)
Contrato: node scripts/docs/check-links.mjs; check-docs.mjs; validate-docs-coverage.ps1 → 0/0/0
Próxima tarea si completa: MGR-02
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1117 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: FIND-1117: checklist pre-flight del release verificable (fuente unica PUBLISH.md, ruta del post-mortem corregida)
Estado: completed
Última acción: PUBLISH.md = fuente unica con 12 items + Verify por item (5 owner); punteros en .opencode/AGENTS.md y AGENTS.md raiz (local-only); 2 citas muertas + la de AGENTS.md raiz -> REVIEW-UNIFICADO-2026-12-18.md; gates de docs exit 0; review P2-01 approve (3 rondas)
Resultado: OK
Próxima acción: Commit local en el repo padre (PUBLISH.md + task file) y en .opencode (AGENTS.md con SKIP=harness-contract por H-08 ajeno)
Contrato: node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs -> exit 0; markdownlint-cli2 --config .github/markdownlint-cli2.yaml 'docs/**/*.md' -> exit 0; 12 items conservados; ruta muerta 0 citas en PUBLISH.md/AGENTS.md
Próxima tarea si completa: wave 1: siguiente tarea del plan
=== END RECITATION ===
~~~

~~~text
=== RECITATION MGR-02 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: MGR-02: contrato de marcas REAL/PARCIAL/PROPUESTA formalizado in-repo
Estado: completed
Última acción: sección 'Documentation Claims' en .github/CONTRIBUTING.md (3 marcas + criterios de evidencia + frontera PARCIAL/PROPUESTA + checklist de release); review P2-01 (0 P0/P1, 12 hallazgos corregidos); commit 5a712ffc3
Resultado: ✅
Próxima acción: MGR-03 (siguiente de la wave 1)
Contrato: node scripts/docs/check-docs.mjs → exit 0 · check-links.mjs → exit 0 · gen-index.mjs --check → exit 0 · markdownlint-cli2 --config .github/markdownlint-cli2.yaml → exit 0 · medición rg -c → 0 líneas (baseline) → 11 líneas
Próxima tarea si completa: MGR-03
=== END RECITATION ===
~~~

~~~text
=== RECITATION MGR-03 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: MGR-03
Estado: completed
Última acción: research-doc 378L + fila retirada; gates docs 0/0/0
Resultado: ✅
Próxima acción: Ejecutar MGR-05
Contrato: check-links 0 · check-docs 0 · validate-docs-coverage 0 gaps
Próxima tarea si completa: MGR-05
=== END RECITATION ===
~~~

~~~text
=== RECITATION MGR-05 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: MGR-05
Estado: completed
Última acción: spec mgr-05 + slice linking.rs; 80/80 lib tests, public-api PASS, clippy/fmt 0, docs clear
Resultado: ✅
Próxima acción: Ejecutar MGR-06
Contrato: cargo nextest run --profile audit -p vantadb --lib -E 'test(entity) or test(linking)' → 80/80
Próxima tarea si completa: MGR-06
=== END RECITATION ===
~~~

~~~text
=== RECITATION MGR-06 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: MGR-06: Resolución de conflictos entre axiomas (AGM/TMS): spec + slice mínimo
Estado: completed
Última acción: Spec AGM/TMS en docs/dev/research/mgr-06-conflict-resolution.md + entrenchment en src/sdk/merge.rs; commit local e613959a4; fila del Backlog retirada; avance actualizado
Resultado: OK
Próxima acción: Ejecutar MEMG-25 (siguiente tarea de la wave 2)
Contrato: cargo nextest run --profile audit -p vanta-memory --test l1_contradiction -> 15/15 + cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)' -> 26/26 + cargo nextest run --profile audit -p vantadb --build-jobs 2 -> 3523 passed, 4 skipped + clippy/fmt 0 + docs gates clear; evidencia: e613959a4 verificado contra blobs
Próxima tarea si completa: MEMG-25
=== END RECITATION ===
~~~

~~~text
=== RECITATION MEMG-25 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: MEMG-25: Tipos SDK MemoryScope (spec ya escrita)
Estado: completed
Última acción: MemoryScope + tipos anidados + 4 enums wire lowercase implementados en src/sdk/types/record.rs y re-exportados en la cadena SDK; spec docs/api/memory-scopes.md actualizado (tipos implementados, mapeo a RecallScope/ProfileIsolation/InjectionPolicy, refs corregidas, límite de metadata); golden de API pública regenerado (+428/0); commit local 76f89841b
Resultado: OK
Próxima acción: siguiente tarea de la wave 2 (MEMG-26)
Contrato: cargo nextest run --profile audit -p vantadb --build-jobs 2 -> 3528 passed, 4 skipped | cargo clippy -p vantadb --all-targets --all-features -- -D warnings -> exit 0 | cargo fmt -p vantadb -- --check -> exit 0 | review P2-01 vanta-review APPROVE | commit 76f89841b verificado por blobs
Próxima tarea si completa: MEMG-26
=== END RECITATION ===
~~~

~~~text
=== RECITATION MEMG-26 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: MEMG-26: Event log semántico de memoria (spec-first + slice mínimo)
Estado: completed
Última acción: Frontera (5 decisiones) + slice mínimo implementados y verificados; review P2-01 approve; commit local 38d410ba6
Resultado: ✅
Próxima acción: Ninguna: tarea completa. El orquestador commitea el plan; MEMG-09 sigue en wave 2
Contrato: verificacion: cargo nextest run --profile audit -p vanta-memory --test generation_log --build-jobs 2 → 4/4 ✅ (campaign_verify_cmd exit 0); suite -p vanta-memory → 858 passed / 2 skipped; clippy/fmt/rustdoc/wasm/docs gates → 0
evidencia:
  - claim: frontera del log semántico con eventos, IDs estables, actor/sesión, retención/GC y GDPR | evidencia: docs/dev/research/memg-26-event-log.md | confianza: alta
  - claim: write L1 emite MemoryCaptured consultable con event_id content-addressed estable | evidencia: vanta-memory/tests/semantic_event_log.rs (4/4) | confianza: alta
  - claim: erasure purga el log (Hard borra, Certified certifica, Soft conserva) | evidencia: vanta-memory/src/core/record/cascade_forget.rs + tests | confianza: alta
artefactos: vanta-memory/src/core/memory_event_log/mod.rs · vanta-memory/tests/semantic_event_log.rs · docs/dev/research/memg-26-event-log.md · docs/dev/tasks/MEMG-26.md
invariantes: el WAL sigue siendo la durabilidad; el log nunca bloquea un write; payload sin contenido de memoria; MemoryRecord/MemoryInput intactos
deuda: emisores restantes (Derived/Superseded/Validated/Quarantined/Promoted), tool MCP/transporte (FIND-303), TTL configurable, purga GDPR del genlog (trigger en la frontera §7)
queda_pendiente: el orquestador commitea el plan file; push solo con instrucción del owner
Próxima tarea si completa: MEMG-09
=== END RECITATION ===
~~~

~~~text
=== RECITATION MEMG-09 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: MEMG-09: Track PI (memoria de proyecto/ingeniería) — spec medida + Cierre MGR
Estado: completed
Última acción: §9 en el research doc (64 líneas, §8/§2 intactos): 8 premisas re-medidas (5 refutadas), taxonomía por categoría, gaps con dueño y 5 preguntas al owner; fila del Backlog retirada, avance registrado; review P2-01 vanta-review 3 rondas → approve
Resultado: OK
Próxima acción: Ninguna: commit local de cierre (sin push)
Contrato: verificacion: cargo nextest run --profile audit -p vantadb-mcp → 383 passed / 1 skipped (campaign_verify_cmd exit 0, 239.4 s); clippy -p vantadb-mcp --all-targets -D warnings → 0; cargo fmt --check → 0; check-links/check-docs → 0; validate-docs-coverage → 0 gaps
Próxima tarea si completa: MEMG-05 (siguiente pendiente de wave 3 en el plan)
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1175 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: FIND-1175: kit FASE-A coherente (fichas usuario-01..05, versión objetivo, quickstart, DX-10) + handoff; prueba humana diferida
Estado: completed
Última acción: FASE-A.md reconciliado y 5 fichas materializadas en docs/dev/fase-a/; gates de docs verdes; commit local 0435b204a
Resultado: OK
Próxima acción: Owner: ejecutar el Stranger Test cuando v0.10.0 esté publicado y registrar GO/NO-GO en FASE-A/R-05
Contrato: verificacion: (Get-ChildItem -Recurse -File -Filter 'usuario-0*').Count -> 5; node scripts/docs/check-links.mjs -> exit 0; node scripts/docs/check-docs.mjs -> gating clear; gen-index --check (tracked) -> exit 0 | evidencia: [kit sin contradiccion 5 vs 3: rg 'usuario-01..03' FASE-A.md -> 0 hits | prerequisito v0.10.0: docs/dev/FASE-A.md:15 | fichas: docs/dev/fase-a/usuario-01..05.md] | artefactos: docs/dev/FASE-A.md, docs/dev/fase-a/usuario-01..05.md, docs/dev/tasks/FIND-1175.md | invariantes: no se ejecuta el test ni se inventan resultados; version evaluada = 0.10.0 publicada; DX-10 != instalacion publica | deuda: ejecucion humana; pins de version en QUICKSTART.md/README.md al publicar 0.10.0 | queda_pendiente: el owner ejecuta post-0.10.0 y cierra FASE-A/R-05
Próxima tarea si completa: FIND-1116
=== END RECITATION ===
~~~

~~~text
=== RECITATION MEMG-05 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: MEMG-05: Residual multi-escritor real + ADR-0055 stale + MergePolicy sin consumidor
Estado: completed
Última acción: ADR-0055 (Decision 5; consecuencias 6 y 8) corregidas; MergePolicy documentado en merge.rs; contrato 11/11 + 26/26 (+ lib completa 3078/3078, public_api 8/8); review P2-01 approve por vanta-review (contexto fresco) con 2 Medium + 4 Low aplicados
Resultado: OK
Próxima acción: ninguno (MEMG-03 continúa en wave 4, independiente: esta tarea no toca memory.rs)
Contrato: cargo nextest run --profile audit -p vantadb --test memory_multi_writer -> 11 passed; cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)' -> 26 passed. Invariantes: convergencia 11/11, orden total (updated_at_ms, content bytes), MergePolicy wire intacto, memory.rs sin tocar. Deuda: ninguna nueva.
Próxima tarea si completa: MEMG-03
=== END RECITATION ===
~~~

~~~text
=== RECITATION MEMG-03 ===
Campaign ID: ad303c02-6225-47dc-8ddb-8fb95c995f15
Objetivo activo: MEMG-03: Linaje L1-L3 - query con scope de persona + procedencia a nivel mensaje (residual)
Estado: completed
Última acción: (a) query scoped redefinida como composicion de API publica y pineada por tests (core 13/13, vanta-memory 15/15): Forward no cruza scopes, Both demuestra la fuga; (b) procedencia a nivel mensaje diferida con techo + upgrade path documentados en provenance_ids; techo del ParentResolver (homonimo global sin sesion) documentado; addendum de evidencia en ADR-0066; fila del Backlog retirada; commit ba71458e0
Resultado: OK
Próxima acción: ninguna: ultima tarea de la wave 4 (el orquestador commitea el plan file)
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --test memory_graph_lineage -> 13 passed; cargo nextest run --profile audit -p vanta-memory -> 859 passed / 2 skipped; clippy -p vantadb -p vanta-memory --all-targets -D warnings -> 0; fmt -> 0; check-links/check-docs/validate-docs-coverage -> 0/0/0 gaps | evidencia: [claim: premisa re-medida | evidencia: rg fn reconcile_lineage_edges -> 390, fn ensure_lineage_edge -> 274, fn l0_namespace -> 667 | confianza: alta; claim: D1b ya implementado, no reimplementado | evidencia: l1_writer.rs Phase 3b + 5a206d93f | confianza: alta; claim: review P2-01 por agente distinto | evidencia: vanta-review ses_d62566c0bffeJA4adJCYgOWmV6 approve | confianza: alta] | artefactos: docs/dev/tasks/MEMG-03.md, tests/memory_graph_lineage.rs, vanta-memory/tests/lineage_graph.rs, vanta-memory/src/core/record/l1_writer.rs, docs/dev/architecture/adr/ADR-0066-lineage-endpoints-are-memory-record-nodes.md, docs/dev/avance/activo/vanta-memory.md | invariantes: la query scoped nunca devuelve otra persona (Forward filtra reverse halves); memory_node_id intacto; ensure_lineage_edge conserva precondicion/debug!/false y su techo check-then-act declarado; sync_persona_to_scope idempotente; ningun read de recall escribe | deuda: procedencia a nivel mensaje (techo declarado); ParentResolver resuelve profile/* por homonimo global (techo documentado) | queda_pendiente: el orquestador commitea el plan file; push solo con instruccion del owner
Próxima tarea si completa: ninguna (PROXY-01 es SKIP por decision owner)
=== END RECITATION ===
~~~
