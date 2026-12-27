---
title: "MGR-15: Promoción de lecciones a skills y política de retención de reflection/"
kind: task
status: completed
description: "Verifica premisas reales (MGR-07/08 cerradas, refs snapshots/export refutadas), especifica el contrato determinista de promoción de lecciones a SkillStore y la retención de reflection/, corrige nodos huérfanos en reintentos idempotentes de record_bugfix y añade poda acotada por KEEP_RECENT en consolidate_session."
id: MGR-15
---

# MGR-15: Promoción de lecciones a skills y política de retención de `reflection/`

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-06-residuales-y-docs.md` (Task 10, Wave 1)
- **Tier:** Adversarial (waiver **B6-A4** autorizado por el owner)
- **Fuente:** `docs/dev/Backlog.md:223` (fila `MGR-15`, AM9/D8)
- **Esfuerzo:** 🟡 2d
- **Prioridad:** 🟠 Media
- **Tipo:** Rust (`vantadb` + `vanta-memory`) + Docs (`research`)
- **Estado:** ✅ COMPLETED
- **Zona exclusiva:** `src/skills.rs`, `vanta-memory/src/core/reflection/mod.rs`, `vanta-memory/src/core/dream/mod.rs`, `vanta-memory/tests/adr_bugfix_tests.rs`, `vanta-memory/tests/dreaming.rs`, `docs/dev/research/mgr-15-lessons-to-skills.md`, `docs/dev/tasks/MGR-15.md`

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `record_bugfix`: `vantadb-mcp/src/skills.rs:311`, `vantadb-mcp/src/handlers/tools.rs:2030`, `vanta-memory/tests/adr_bugfix_tests.rs:151` · `consolidate_session`: `vanta-memory/src/services/pipeline_worker.rs:654`, `vantadb-mcp/src/dreams.rs:243`, `vantadb-mcp/src/handlers/tools.rs:4268`, `vanta-memory/tests/dreaming.rs` · `reflect_session`: `vanta-memory/tests/reflection.rs` (0 callers de producción) |
| Callees | `src/skills.rs` → `StorageEngine::{insert, write_backend_batch, intern_label}` · `reflection::prune_reflection_runs` → `vantadb::sdk::Embedded::{list_namespaces, get, delete}` · `dream::consolidate_session` → `reflection::prune_reflection_runs`, `vantadb::skills::KEEP_RECENT` |
| Implicaciones | Cero cambios de firma pública en `vantadb` (`tests/api/public-api.txt` intacto) y cero `pub fn` nuevas en `vanta-memory`. `record_bugfix` deja de insertar 3 nodos huérfanos en reintentos idempotentes (`result.idempotent == true`). `consolidate_session` poda `reflection/<session>/<run_id>` conservando `KEEP_RECENT` (3) corridas ordenadas por `(ended_at_ms, run_id)` descendente sin fallar el dream. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `docs/dev/plans/2026-12-21-batch-06-residuales-y-docs.md` (327 L)
  - `src/skills.rs` (1100 L — `BugFixPattern:41`, `KEEP_RECENT:69`, `SkillStore:72`, `record_bugfix:495`, `query_bugfix:617`, `query_bugfix_by_file:688`, `fnv1a_64:1007`)
  - `vanta-memory/src/core/dream/mod.rs` (2435 L — `DreamRun:204`, `plan_promotion:847`, `promote_dream_run:1143`, `consolidate_session:1349`, `curate_staged_skills:1566`, `generate_run_id:1628`)
  - `vanta-memory/src/core/reflection/mod.rs` (532 L — invariante 4 `:31-37`, `lesson_id:289`, `reflection_namespace:300`, `write_reflection_run:310`, `load_reflection_run:332`, `reflect_session:363`)
  - `vanta-memory/src/core/mod.rs` (81 L)
  - `vanta-memory/src/core/skill/mod.rs` (34 L)
  - `vanta-memory/tests/reflection.rs` (344 L)
  - `vanta-memory/tests/adr_bugfix_tests.rs` (176 L)
  - `tests/skills_smoke.rs` (205 L)
  - `docs/dev/research/mgr-07-skill-curation.md` (297 L)
  - `docs/dev/research/mgr-08-consolidation.md` (219 L)
  - `docs/dev/research/MGR-09-retention-policy.md` (254 L)
  - `docs/dev/architecture/adr/ADR-0070-governance-placement.md` (217 L)
- **Archivos leídos por sección:**
  - `src/sdk/types.rs:670-740` (`SkillRecord` en `:674`, no `:644`)
  - `src/sdk/builder.rs:380-410,515-535` (`Embedded::skill_store` exige `&StorageEngine`; `create_snapshot`/`list_snapshots`)
  - `src/cli_handlers/snapshot.rs:1-58` (`cmd_snapshot_create:8`, `cmd_snapshot_list:38`)
  - `src/cli_handlers/export_md.rs:240-280` (`cmd_export_md:262`)
  - `src/cli_handlers/backup.rs:1-60` (ruta real; `utils/backup.rs` no existe)
  - `vanta-memory/src/core/skill/conversation_add/sink.rs:1-120`
  - `vanta-memory/src/services/pipeline_worker.rs:630-665` (`run_dream`)
  - `vantadb-mcp/src/skills.rs:280-360` (`id` fallback `bf_{millis}` en `:291-299`; `record_bugfix:311`; `query_bugfix_by_file:332`; `query_bugfix:337`)
  - `vantadb-mcp/src/handlers/tools.rs:2010-2045` (`record_bugfix:2030`)
  - `vantadb-mcp/src/dreams.rs:1-290`
  - `vantadb-mcp/tests/skills_tests.rs:1-200`, `vantadb-mcp/tests/dream_tests.rs:1-120`
  - `src/skills/tests.rs:1-100`
- **Verificación de premisas en disco (H-02):**
  - `MGR-07` **ya cerrada**: `docs/dev/tasks/MGR-07.md` (`Estado: ✅ COMPLETED`, commit `818f67d0c`), `docs/dev/avance/activo/vanta-memory.md:748`, research `docs/dev/research/mgr-07-skill-curation.md`.
  - `MGR-08` **ya cerrada**: `docs/dev/tasks/complete/MGR-08.md` (`status: completed`), research `docs/dev/research/mgr-08-consolidation.md`.
  - Refs refutadas confirmadas: `snapshots`/`export` no viven en el área de promoción; `utils/backup.rs` no existe (`src/cli_handlers/backup.rs` es la ruta real); `src/sdk/types.rs:644` está desfasada (`SkillRecord` vive en `:674`).
  - Riesgo real adicional encontrado: `src/skills.rs::record_bugfix` crea 3 nodos aleatorios (`sym_node`, `root_node`, `fix_node`) incluso cuando `self.create(input)?` retorna `idempotent == true`.
  - Riesgo real en `reflection/mod.rs`: `generate_run_id` trunca `now_ms` a 32 bits (wrap cada ~49,7 días), así que la poda debe ordenar por `(ended_at_ms, run_id)` descendente, nunca solo por `run_id`.
- **Veredicto impacto:** bajo y aditivo. Sin cambios en `tests/api/public-api.txt`, sin duplicar `query_bugfix`, sin introducir puente `vanta-memory → SkillStore` (bloqueado por `ADR-0070` y encapsulación de `Embedded`).

## Contrato

1. `docs/dev/research/mgr-15-lessons-to-skills.md` (`kind: research`, `status: active`, `description` <= 400 chars) documentando: (a) refs reales corregidas, (b) contrato determinista de promoción de lecciones a skills, (c) política de retención/poda de `reflection/`, (d) `## Cierre MGR`.
2. Slice mínimo seguro sin romper API pública: retorno temprano idempotente en `src/skills.rs::record_bugfix`, helper `pub(crate) fn prune_reflection_runs` en `vanta-memory/src/core/reflection/mod.rs` (orden cronológico por `ended_at_ms`, `KEEP_RECENT`, prefijo exacto, idempotente) conectado en `consolidate_session` (`vanta-memory/src/core/dream/mod.rs`), más tests de regresión.
3. Gates del plan en verde y espacio libre en `C:` > 4 GB.

## Steps

### Step 1: Verificación de premisas y mapa de impacto (Regla 0)
- **Estado:** ✅ COMPLETED

### Step 2: Investigación y spec `docs/dev/research/mgr-15-lessons-to-skills.md`
- **Estado:** ✅ COMPLETED

### Step 3: Slice mínimo aditivo (`src/skills.rs`, `reflection/mod.rs`, `dream/mod.rs`) + tests + fix cruzado `md_import.rs`
- **Nota cruzada (`MEMG-22`):** al compilar `vanta-memory`, `vanta-memory/src/seed/md_import.rs:176` fallaba por el nuevo campo `property_sources` de `MemoryExportLine` (`c300a7be5`). Se inicializó a `BTreeMap::new()` (se commitea en commit `fix(memory)` separado antes de `MGR-15`).
- **Estado:** ✅ COMPLETED

### Step 4: Verificación completa (`fmt`, `clippy`, `nextest`, `check-links`, `check-docs`, espacio en `C:`)

```text
# Ronda 1:
FreeGB_BEFORE=7.63
FMT_EXIT=0
Finished `dev` profile [optimized] target(s) in 1m 27s (clippy -p vantadb -p vanta-memory -p vantadb-mcp --all-targets -- -D warnings)
CLIPPY_EXIT=0
Summary [   0.041s] 5 tests run: 5 passed, 0 skipped (skills_smoke)
Summary [   2.051s] 24 tests run: 24 passed, 0 skipped (dreaming, adr_bugfix_tests)
Summary [   0.025s] 2 tests run: 2 passed, 508 skipped (prune_reflection_runs)
Summary [  13.225s] 26 tests run: 26 passed, 0 skipped (skills_tests, dream_tests)
# Ronda 2 (tras fixes HIGH md_import.rs, MEDIUM keep_recent==0 runtime, MEDIUM doc record_bugfix, LOW tracing::warn + líneas):
FMT_EXIT=0
Finished `dev` profile [optimized] target(s) in 11.39s (clippy -p vantadb -p vanta-memory --all-targets -- -D warnings)
CLIPPY_EXIT=0
Summary [   0.057s] 4 tests run: 4 passed, 508 skipped (prune_reflection_runs + import_md_dir_preserves_existing_property_sources)
UNIT_EXIT=0
Summary [   1.072s] 24 tests run: 24 passed, 0 skipped (dreaming, adr_bugfix_tests)
INTEG_EXIT=0
Summary [   0.052s] 5 tests run: 5 passed, 0 skipped (skills_smoke)
SKILLS_SMOKE_EXIT=0
check-links.mjs: broken markdown links : 0 (budget 0) (exit 0)
check-docs.mjs: GATING (fail -> 1) : all clear (exit 0)
FreeGB_AFTER=6.19
```

- **Estado:** ✅ COMPLETED

### Step 5: Actualización de `docs/dev/tasks/MGR-15.md` a `in_review` con salidas literales
- **Estado:** ✅ COMPLETED

## DoD

| Criterio | Estado |
|---|---|
| `docs/dev/tasks/MGR-15.md` con frontmatter válido e Impacto mapeado completo | Completado |
| `docs/dev/research/mgr-15-lessons-to-skills.md` creado (`kind: research`, `status: active`, `description` <= 400 chars, `## Cierre MGR`) | Completado |
| `record_bugfix` idempotente sin nodos huérfanos + test | Completado |
| `prune_reflection_runs` wired en `consolidate_session` con `KEEP_RECENT` + tests | Completado |
| Cero `unwrap()`/`expect()` en código de producción y `tests/api/public-api.txt` intacto | Completado |
| Gates `fmt`, `clippy`, `nextest`, `check-links`, `check-docs` ejecutados con salidas literales | Completado |

## Review

- **Tier:** Adversarial (waiver **B6-A4** autorizado por owner)
- **Modo:** `degraded` (subagente `research` independiente en contexto fresco, waiver `B6-A4`)
- **Estado:** ✅ APPROVE (Ronda 2)
- **Revisor:** `P2-01 Adversarial R2 Reviewer MGR-15` (`c9e092c2-0b53-4566-aae5-0f9b7f875327`)
- **Veredicto:** APPROVE
- **Commit:** `483e22393` (local, sin push) · fix cruzado `md_import.rs` (`MEMG-22`) en `d3f275cc5`
- **Notas:** Ronda 1 (`7108f546-6a50-4fa8-9e2d-7977d60f262f`) detectó 1 HIGH cruzado en `md_import.rs` (`property_sources` en `same_projection` y preservación en re-import, separado en commit `fix(memory)`), 2 MEDIUM (`keep_recent == 0` en runtime y doc de estado parcial en `record_bugfix`) y LOW (`tracing::warn!` + refs de línea). Ronda 2 verificó todos los cierres, 0 `unwrap`/`expect` en producción y `tests/api/public-api.txt` intacto.
