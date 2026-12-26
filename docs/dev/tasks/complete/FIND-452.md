---
title: "FIND-452: re-verificación en runtime de una muestra del audit con veredicto por hallazgo"
kind: task
status: completed
description: "Re-verificación medible de 17 hallazgos del audit profundo 2026-10-20: suite -p vantadb (3446/3448, 2 rojos wire-schema), lane ignorada (3/4), bench scores_semantics (release NO-EJECUTABLE por disco; debug 6/6), gates de docs sobre HEAD limpio (2/5 verdes) y veredicto CONFIRMADO-EN-RUNTIME / NO-EJECUTABLE / SIGUE-ESTÁTICO por hallazgo con su comando."
tags: [audit, verification, runtime, nextest]
---

# FIND-452: re-verificación en runtime de una muestra de hallazgos del audit profundo

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 22, wave 5)
- **Fuente:** `docs/dev/Backlog.md:362` · síntesis `docs/dev/reviews/audit-deep-sintesis-20261020-033416.md` §1
- **Esfuerzo:** 🟠 2-3d · **Appetite:** 3d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (verificación runtime) + Docs
- **Turns estimados:** 15-30
- **Medición:** `cargo nextest run --profile audit -p vantadb --build-jobs 2` → `3448 tests run: 3446 passed, 2 failed, 4 skipped` (225 s) · `cargo bench --bench scores_semantics` → NO-EJECUTABLE release (disco lleno); alternativa debug `-- --test` → 6/6 `Success` · gates de docs (HEAD limpio) → 2 pass / 3 fail
- **Creado:** 2026-12-17T22:19
- **last-synced:** 2026-12-17T22:56
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 (la suite terminó en 225 s, muy por debajo del `global-timeout` de 30m)
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | ninguno: tarea de verificación read-only; no toca código productivo, tests ni workflows |
| Callees | suite `-p vantadb` (nextest, perfil audit), `benches/scores_semantics.rs`, gates de docs (`scripts/docs/*.mjs`, `scripts/validate-docs-coverage.ps1`), worktree temporal a HEAD |
| Implicaciones | ningún contrato cambia. El artefacto es este task file con el veredicto por hallazgo. No se fija ningún número que envejezca: cada fila cita el comando que la re-mide |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/dev/reviews/audit-deep-sintesis-20261020-033416.md` · `docs/dev/reviews/audit-deep-w6-tests-20261020-033416.md` · `docs/dev/reviews/audit-deep-w9-crosscutting-20261020-033416.md` (§hallazgos) · `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md` (P0/P1/P2 inicial) · `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 22) · `.opencode/task-system/prompts/pipeline-full.md` · `.opencode/references/definition-of-done.md` · `.opencode/references/test-suite.md` · `.opencode/references/clean-code-clean-architecture.md` (Apéndice V) · `scripts/docs/check-encryption-claim.mjs` · `.config/nextest.toml` (perfil audit)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno (este task file no es importado por código).
- **Archivos que referencian a los editados (referencias entrantes):** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (fila FIND-452), `docs/dev/Backlog.md:362`, el pipeline de cierre (`pipeline-full.md` §Cierre).
- **Veredicto impacto:** bajo. El único archivo que escribo es este task file; nada lo consume en build.

## Contrato

"una muestra medible de hallazgos del audit profundo queda re-verificada en runtime con veredicto por hallazgo (CONFIRMADO-EN-RUNTIME / NO-EJECUTABLE / SIGUE-ESTÁTICO), cada uno con su comando, y la corrida completa de `-p vantadb` queda registrada con su resultado real (3446/3448: 2 rojos de contrato wire, no flakes)."

## Spec (SDD)

N/A justificado: no es feature-add. No agrega símbolos públicos, tools, endpoints ni métodos de binding; es una tarea de verificación cuyo entregable es este task file. Las decisiones metodológicas (muestra, equivalencia árbol/HEAD, perfil de medición) se documentan en `## Investigation Notes` con su evidencia.

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - No se edita código productivo, tests, benches ni workflows (zona exclusiva: este task file).
  - Ningún veredicto sin comando: se prohíbe afirmar verde/rojo sin la corrida que lo respalda.
  - El `141` de la fila del Backlog es el ledger, NO §1: la síntesis cuenta 84 (1C+7H+20M+8L+48I).
  - El perfil audit usa 2 hilos: no expone flakes de contención (declarado, no oculto).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --build-jobs 2` · `cargo bench --bench scores_semantics` · `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `node scripts/docs/gen-index.mjs --check` · `node scripts/docs/check-encryption-claim.mjs` · `pwsh scripts/validate-docs-coverage.ps1`
- **Deuda pendiente:** ver `## Deuda técnica`.

## Steps

### Step 1: Contexto, SDP y equivalencia árbol/HEAD
- **Archivos:** este task file
- **Acción:** cargar contexto (rules, síntesis, W6/W9, ledger, references) · SDP con `campaign_discover_skills_v2` · demostrar que el árbol de trabajo NO difiere de HEAD en Rust ni en los docs auditados (el worktree limpio se usa donde SÍ difiere: gates de docs)
- **Verify:** `git diff --stat HEAD -- src benches tests Cargo.toml Cargo.lock .config/nextest.toml` → vacío; `git status --short -- README.md SECURITY.md docs/api/scores.md docs/api/MCP.md embeddings/manifest.json embeddings/download.py` → vacío
- **Estado:** ✅ COMPLETED

### Step 2: Corrida completa de la suite (perfil audit)
- **Archivos:** ninguno (read-only)
- **Acción:** `cargo nextest run --profile audit -p vantadb --build-jobs 2` sobre HEAD-equivalente
- **Verify:** resumen de nextest (passed/failed/ignored)
- **Estado:** ✅ COMPLETED (`3448 tests run: 3446 passed, 2 failed, 4 skipped` — 2 rojos registrados en `## Ejecución runtime`)

### Step 3: Ignorados justificados (`--run-ignored ignored-only`)
- **Archivos:** ninguno (read-only)
- **Acción:** listar los ignorados de hoy y correr una muestra; clasificar cada uno (runs / env-gated)
- **Verify:** `cargo nextest list --profile audit -p vantadb --run-ignored ignored-only` + `cargo nextest run --profile audit -p vantadb --run-ignored ignored-only`
- **Estado:** ✅ COMPLETED (`4 tests run: 3 passed, 1 failed`)

### Step 4: Bench del contrato de scoring
- **Archivos:** `benches/scores_semantics.rs` (solo lectura)
- **Acción:** `cargo bench --bench scores_semantics` (determinista, dataset xorshift con seed fija)
- **Verify:** salida de criterion sin panic + número de `bench_function` ejecutados
- **Estado:** ✅ COMPLETED con límite: release **NO-EJECUTABLE** (disco lleno, os error 112); `-- --test` en debug → 6/6 Success

### Step 5: Gates de docs sobre HEAD limpio
- **Archivos:** ninguno (read-only; worktree temporal creado y eliminado)
- **Acción:** correr los gates de docs en un worktree a HEAD para no medir el árbol sucio de otros carriles
- **Verify:** check-links · check-docs · gen-index --check · check-encryption-claim · validate-docs-coverage
- **Estado:** ✅ COMPLETED (2 pass / 3 fail, ver tabla)

### Step 6: Muestra de hallazgos con veredicto
- **Archivos:** este task file
- **Acción:** volcar la tabla `## Muestra re-verificada` con comando + salida + estado por hallazgo
- **Verify:** cada fila tiene comando reproducible y salida observada
- **Estado:** ✅ COMPLETED (17 filas)

### Step 7: Cierre
- **Archivos:** este task file · plan file (fila FIND-452)
- **Acción:** verify, DoD, Gates D/V/C, H-02 (re-medir la `Medición` de la fila), commit local
- **Verify:** `campaign_verify_cmd` por shell (el MCP puede devolver -1) + commit con `dev-tools/git-commit-isolated.ps1`
- **Estado:** ✅ COMPLETED (commit local; plan/Backlog/avance quedan al orquestador — fuera de la zona exclusiva)

## Muestra re-verificada (muestra medible de los 84 de §1 + 3 del ledger)

> Muestra declarada: **17 hallazgos** de 84 (20 %) elegidos para cubrir severidades y áreas
> (1 Critical, 4 High, 8 Medium/Info de §1, 1 P1 del ledger, 1 Info de W6).
> Los 8 Critical/High de §1 son casi todos doc/config: el runtime solo puede confirmar
> comportamiento; doc/config se re-verifica con su comando exacto.

| # | Hallazgo | Sev | Afirmación original | Clase | Comando | Salida observada (2026-12-17) | Estado hoy |
|---|----------|-----|--------------------|-------|---------|------------------------------|------------|
| 1 | `FIND-407` / ledger `D-01` | Critical | `SECURITY.md` afirma cifrado en reposo que el crate publicado no tenía y la WAL no cubría | NO-EJECUTABLE (doc) | `node scripts/docs/check-encryption-claim.mjs` | `encryption claim: OK (wired - la doc describe la capacidad real)` · exit 0 | ✅ ARREGLADO + GATEADO (ADR-0057; hoy `SECURITY.md` vive en `.github/SECURITY.md`) |
| 2 | `FIND-385` / `S7-02` | High | 4 badges apuntan a workflows inexistentes (incl. "Security Audit") | NO-EJECUTABLE (doc) | `rg -n 'actions/workflows' README.md` + `Test-Path .github/workflows/<target>` | Los 4 targets de `README.md:14-17` existen: `ci-rust.yml`, `docs-gates.yml`, `platform-ops.yml`, `nightly.yml` | ✅ ARREGLADO |
| 3 | `FIND-386` / `D-13` | High | Tabla de versiones soportadas de `SECURITY.md` desfasada 4 minors | NO-EJECUTABLE (doc) | `rg -n '0\.\d+\.x' .github/SECURITY.md` + `rg -n '\[workspace.package\]' -A2 Cargo.toml` | soporte declara `0.9.x` · workspace `version = "0.10.0"` | ✅ ARREGLADO para 0.9.x · 1 minor por detrás del árbol (0.10.0) — doc-level |
| 4 | `FIND-387` | High | 7 citas `archivo:línea` rotas en `docs/api/scores.md` ("canonical scoring contract") | NO-EJECUTABLE (doc) | script: `Select-String '([\w./-]+\.(?:rs|py|md|toml|json|ya?ml)):(\d+)' docs/api/scores.md` + `Test-Path` + rango de líneas | 13 citas `path:line`, **0 rotas** | ✅ ARREGLADO |
| 5 | `FIND-390` | High | 11 `continue-on-error: true` sin tag `# CATEGORY:` | NO-EJECUTABLE (config) | `rg -n '^\s*continue-on-error:' .github/workflows \| rg -v CATEGORY` | **0** líneas | ✅ ARREGLADO / REFUTADO hoy |
| 6 | `FIND-392` | Medium | La Regla dura `-p` no se aplica en los workflows de CI | NO-EJECUTABLE (config) | script: cada bloque `cargo nextest run` (+6 líneas) sin `-p` ni `--workspace`, expandiendo los arrays `run_args` | de los 4 sitios originales: `certification.yml:535` y `snapshot-certification.yml:221` **sí** llevan `-p` (viaja en `run_args`, el grep naive da falso positivo); **1 real vigente**: `release-binaries.yml:53` (`cargo nextest run --locked --profile audit --features …`, sin `-p`/`--workspace`/`--test`) | 🟠 VIGENTE 1/4 |
| 7 | `FIND-394` | Medium | `canonical_p99` nunca se mide antes de mergear (solo se compila) | NO-EJECUTABLE (config) | `rg -n 'canonical_p99' .github/workflows` | Corre en `nightly.yml:628` y `certification.yml:918`; en PR el gate solo COMPILA (`nightly.yml:444-448`, `--no-run`) | 🟠 VIGENTE para el gate de PR · REFUTADO el "nunca se mide" |
| 8 | `FIND-395` / `W9-05` | Medium | 12-13 de 23-27 benches no se ejecutan en ningún workflow | NO-EJECUTABLE (config) | `$all = Get-ChildItem benches -Filter *.rs \| % BaseName; $ci = rg -o --no-filename -- '--bench [a-z0-9_]+' .github/workflows \| % { ($_ -split ' ')[1] } \| Sort-Object -Unique; "$($all.Count)/$($ci.Count)"` | `27/16` (en la fila: 27/15) → **11 huérfanos** | 🟠 VIGENTE (owner: `FIND-395`, wave 0 de este plan) · `scores_semantics` ya corre en `ci-rust.yml:1000` (FIND-465) |
| 9 | `FIND-393` | Medium | Resultados BEIR/north-star sin artefacto versionado | NO-EJECUTABLE (config/artefacto) | `git ls-files evals/results \| Measure-Object -Line` + `Get-ChildItem evals/results -Filter '*summary*'` | 79 archivos versionados; `evals/results/recall_summary_2026-12-17.json` presente | ✅ ARREGLADO (`FIND-393` se cerró en este plan, wave 2) |
| 10 | `FIND-408` | High | 2 de 49 tools MCP (incl. `memory_verify_certificate`) no están en la skill de usuario | NO-EJECUTABLE (doc) | `rg -c 'memory_verify_certificate' vantadb-mcp/src/handlers/tools.rs .opencode/skills/vantadb-mcp/SKILL.md` | `tools.rs`: 5 refs · `SKILL.md`: **0** | 🟠 VIGENTE |
| 11 | `FIND-409` | Medium | Un ADR aceptado certifica un estado de verificación falso | NO-EJECUTABLE (doc) | `rg -n 'Amendment 2026-12-17' docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md` | amendment presente ("workflow names in the link verification (FIND-409)") | ✅ ARREGLADO |
| 12 | `FIND-396` / `W9-03` | Medium | Único bloque `unsafe` sin invariante `SAFETY` (`txn.rs:612`) | SIGUE-ESTÁTICO | `rg -n 'unsafe' src/storage/engine/txn.rs` | **0** matches | ✅ REFUTADO hoy (no queda `unsafe` en `txn.rs`) |
| 13 | `FIND-403` | Medium | 4-5 módulos de `src/` sin una sola referencia desde la suite | CONFIRMADO/REFUTADO vía listado (hoy: REFUTADO) | `rg -c '<mod>::' tests -g '*.rs'` | `tui` → `tests/tui_repl.rs` · `utils` → `tests/utils_logic.rs` · `shred` → `tests/shred_smoke.rs` · `skills` → `tests/skills_smoke.rs` (en el audit: 0,0,0,0) | ✅ REFUTADO (hoy hay tests reales por módulo) |
| 14 | ledger `VDB-01` | P1 | La dimensión del vector nunca se valida; con Euclidean un vector de dimensión distinta puntúa 0.0 (el mejor score) | CONFIRMADO-EN-RUNTIME | `cargo nextest run --profile audit -p vantadb --test dimension_mismatch` | `Summary [0.088s] 7 tests run: 7 passed, 0 skipped` | ✅ FIX VERIFICADO EN RUNTIME (`FIND-411` cerrado; el target cubre el contrato) |
| 15 | `W6-03` | Info | 5 `#[ignore]`, todos justificados en el código | CONFIRMADO-EN-RUNTIME (corrida) | `cargo nextest run --profile audit -p vantadb --run-ignored ignored-only` | `4 tests run: 3 passed, 1 failed, 3448 skipped` (38 s): `index::core::tests::concurrent_search_during_insert` PASS · `index::serialize::bytes::tests::to_bytes_matches_writer` PASS (su justificación es no-determinismo por timestamps: hoy pasó, puede fallar) · `wal_verify_demo_producer` PASS · `public_api_snapshot_matches_committed_file` **FAIL** (`snapshot=11860 current=12066`: golden `tests/api/public-api.txt` desactualizado; corre aparte en el job de CI) | Población hoy **4** (no 5: el de `certified_delete` ya no existe — FIND-343 cerrado) · 1 rojo real en la lane ignorada |
| 16 | `FIND-405` | Medium | El ADR Gate filtra por árbol de paquete y bloquea PRs que no tocan la API | NO-EJECUTABLE (config) | `Get-Content .github/workflows/ci-rust.yml` (bloque ADR Gate) | Re-escrito el 2026-12-16: el trigger es la superficie real vía `check-api-docs.mjs --changed` + `check-api-delta`, fail-closed si no puede evaluar | ✅ ARREGLADO |
| 17 | `FIND-406` | Medium | La política de publish de `AGENTS.md` es falsa (5 secrets, 12 refs) | NO-EJECUTABLE (doc) | `rg -n 'tokenless' .opencode/AGENTS.md` | Única mención: la corrección ("La afirmación anterior («100% tokenless», 2026-09-19) era falsa"); la tabla "Secrets de CI Necesarios" declara OIDC para crates.io y tokens para PyPI/npm | ✅ ARREGLADO |

## Ejecución runtime

### Equivalencia árbol ↔ HEAD (por qué no se corre a ciegas sobre el árbol sucio)

- `git diff --stat HEAD -- src benches tests Cargo.toml Cargo.lock .config/nextest.toml` → **vacío**: el Rust del árbol es idéntico a HEAD.
- `git status --short -- README.md SECURITY.md docs/api/scores.md docs/api/MCP.md embeddings/manifest.json embeddings/download.py` → **vacío**: los documentos auditados no están tocados por otros carriles.
- El árbol SÍ difiere de HEAD en `docs/dev/**` (plan, task files movidos, review untracked): por eso los **gates de docs** corren en un worktree limpio a HEAD (`git worktree add --detach`), y la suite/bench corren en el árbol principal (Rust idéntico).
- Entorno: `cargo 1.95.0 (f2d3ce0bd 2026-03-21)` · `rustc 1.95.0 (59807616e 2026-04-14)` · `cargo-nextest 0.9.133 (65e806bd5 2026-04-14)` · perfil audit: `global-timeout = "30m"` (`.config/nextest.toml:124`), `retries = 1` (`:125`), `test-threads = 2` (`:132`).

### Suite completa (`cargo nextest run --profile audit -p vantadb --build-jobs 2`)

- Build: `Finished test profile in 9m 25s` · Corrida: `Summary [225.110s] 3448 tests run: 3446 passed, 2 failed, 4 skipped` (57 binarios; 47 binarios excluidos por `profile.default.default-filter`).
- **❌ ROJO** (2 fallos, ambos en `vantadb::sdk_serialization`, ambos reproducidos en TRY 1 y TRY 2 — el `retries = 1` del perfil los reintentó y volvieron a fallar: no son flakes):
  1. `wire_schema_parity::wire_dto_key_sets_match_canonical_schema` (`tests/sdk_serialization.rs:213`): `MemoryInput drift: missing from Rust wire = [], extra in Rust wire = ["expected_version"] (update docs/api/wire-schema.json in the same PR)`. Causa medible: `expected_version` entró al DTO con FIND-685 (`d96b51db7`) y `docs/api/wire-schema.json` no se actualizó.
  2. `wire_schema_parity::ts_mirror_declares_same_wire_fields` (`tests/sdk_serialization.rs:413`): `read vantadb/ts/src/types.ts: Os { code: 3, kind: NotFound }`. Causa medible: el test lee `vantadb-ts/src/types.ts`, pero FIND-1101 (`f6643c2fd`) movió el layout a `vantadb/ts/`.
- **Veredicto runtime**: la suite NO está verde en HEAD. 3446/3448 pasan: el "runtime sólido" de §7 se sostiene en lo funcional, pero "suite verde" es falso hoy. Los 2 fallos son de contrato wire (schema/doc desalineados), no de datos ni de corrupción.
- Perfil de medición: audit = 2 hilos (`test-threads = 2`, no expone flakes de contención), `retries = 1`, `global-timeout = 30m` (no se alcanzó: 225 s de tests).

### Bench del contrato de scoring (`cargo bench --bench scores_semantics`)

- **Release: ❌ NO-EJECUTABLE por entorno.** `cargo bench --bench scores_semantics` falló durante la compilación release con `error: failed to write bytecode to …\target\release\deps\tantivy-….bc: Espacio en disco insuficiente (os error 112)` (C: a **0 bytes libres**). Se limpiaron los 2 485 ficheros (1 226 MB) que ese build fallido dejó en `target/release` (mtime > 22:25) para no dejar el workspace sin espacio; los tiempos release **no se midieron**.
- **Alternativa ejecutada (semántica, no tiempos):** `cargo test -p vantadb --bench scores_semantics -- --test` (criterion `--test`: una corrida por bench, sin medición) → **6/6 `Success`**: `rrf_wire_10k`, `rrf_0based_10k`, `cosine_distance_to_similarity_10k`, `cosine_distance_to_similarity_clamped_10k`, `cosine_similarity_to_distance_10k`, `cosine_distance_to_relevance_10k`. La defensa del contrato de scoring EJECUTA y sostiene sus asserts; lo que no hay es número de performance.

### Gates de docs (worktree limpio a HEAD)

| Gate | Comando | Resultado |
|------|---------|-----------|
| links | `node scripts/docs/check-links.mjs` | ❌ 1 link markdown roto (`docs/dev/...` L2567 → `../../tasks/FIND-917.md`) · 4 wikilinks informativos dentro de budget |
| docs | `node scripts/docs/check-docs.mjs` | ✅ exit 0 |
| index | `node scripts/docs/gen-index.mjs --check` | ❌ `docs/index.md` y `llms.txt` stale (committed 1287 docs vs 1299) |
| encryption claim | `node scripts/docs/check-encryption-claim.mjs` | ✅ `OK (wired)` |
| docs coverage | `pwsh scripts/validate-docs-coverage.ps1` (árbol principal: necesita el junction `.agents/skills`) | ❌ gaps: `src/config.rs` 4/92 · `src/error.rs` 1/42 (`AdmissionRejected`) · skills mirror 2/10 |

## Hallazgos colaterales

NOTICED BUT NOT TOUCHING (no se arreglan acá: fuera de la zona exclusiva de esta wave):

1. **`check-links` rojo en HEAD**: 1 link markdown roto: `docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md` (el target vive en `docs/dev/tasks/complete/FIND-917.md`).
2. **`gen-index --check` rojo en HEAD**: `docs/index.md` y `llms.txt` no reflejan el árbol (committed 1287 docs vs 1299 indexados).
3. **`validate-docs-coverage` rojo en HEAD**: 4 campos de `src/config.rs` (`denied_namespaces`, `instruction_origins`, `max_payload_bytes`, `memory_governance`) y `AdmissionRejected` de `src/error.rs` sin documentar; mirror de skills drift 2/10.
4. **Suite roja en HEAD**: `sdk_serialization::wire_schema_parity` 2 tests (ver `## Ejecución runtime`) — `MemoryInput.expected_version` (FIND-685) ausente de `docs/api/wire-schema.json`, y el test TS lee `vantadb-ts/` (layout movido por FIND-1101).
5. **Golden `public-api.txt` desactualizado**: el test ignorado `public_api_snapshot_matches_committed_file` falla (`snapshot=11860 current=12066`).

Los cinco son de doc/config/schema, pre-existentes, y NO los causa esta tarea. El orquestador decide si nacen filas `FIND-*`.

## Deuda técnica (Regla 6)

- **Deuda nueva:** ninguna (no se toca código).
- **Deuda registrada:** ninguna.
- Saldo neto por PR: **sin deuda**.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Contrato verificable: veredicto por hallazgo con comando en este task file | ✅ (17 filas con comando + salida; contrato del plan cumplido) |
| **Commit** | Commit atómico, conventional (`docs:`/`test:`), verificación mecánica; sin `Co-Authored-By` | ✅ al commitear (commit local, sin push) |
| **Release** | N/A: no toca código publicado | N/A |

## Herramientas necesarias

- Terminal Rust: `cargo 1.95.0`, `cargo-nextest 0.9.133` (perfil audit)
- `node` para los gates de docs · `pwsh` para `validate-docs-coverage.ps1`
- `git worktree` para el HEAD limpio de los gates de docs

**Skills cargadas (SDP):** `campaign-executor` (base type Documentation) · `progreso` (base) · `writing-guidelines` (base docs) · `writing-plans` (base) · `incremental-implementation` (lifecycle BUILD) · `test-driven-development` (lifecycle BUILD) · `context-engineering` (lifecycle BUILD) · `source-driven-development` (lifecycle BUILD). Sin `pinned` en policy v3. SDP: las 8 devueltas por `campaign_discover_skills_v2` (phase BUILD, keywords "runtime verification, audit, second author"), sin candidatos extra.

## Investigation Notes

- **El gap original (§1 de la síntesis)**: la revisión no pudo ejecutar Rust (`cargo`/`rustc`/`nextest` ausentes del PATH) y la verificación adversarial W10 la hizo el mismo orquestador (auto-verificación), no un contexto limpio. Hoy el toolchain existe: el gap de ejecución es re-verificable; el de "segundo autor" no se cierra con esta tarea (requiere un revisor distinto: ver `## Review`).
- **"141" ≠ §1**: 141 es el total del ledger (`2026-10-20-auditoria-profunda-v0.9.0-ledger.md`, auditoría paralela); §1 de la síntesis cuenta 84 (1C+7H+20M+8L+48I). La fila del Backlog los mezclaba.
- **Perfil audit**: 2 hilos por decisión R3 (os error 1455 en Windows). Coste declarado: no expone flakes de contención que 12 hilos descubrían. Esta tarea no es una corrida de chaos/stress.
- **Retries**: el perfil audit usa `retries = 1`; un test que pasa en el retry se registra como flaky (junit marca el intento fallido): no se oculta, solo no bloquea.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 (la suite terminó en 225 s, dentro del `global-timeout` de 30m) |
| Pendientes de ejecución (downhill) | 1 (cierre) |
| % completado | ~90 % |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — no aplica: no se toca trust boundary, input, auth, datos ni dependencias. Justificado.
- [x] **PERFORMANCE** — no aplica como cambio: no se modifica hot path. La corrida del bench `scores_semantics` es medición de la defensa existente, no una optimización (Regla 9 no aplica sin cambio).

## Dependencias

- `FIND-442..465` en waves previas: varias cerradas en este plan (393, 443, 444, 446, 459, 463, 464, 465) y otras siguen pendientes (395, 442, 456…). Esta tarea solo MIDE; no depende del cierre de ellas para medir, y no las duplica.

## Review (GATE — agente distinto, P2-01)

> Tier risk-based de los paths tocados: `docs/dev/tasks/FIND-452.md` → **Fast** (docs/dev/**).
> Fast = verify mecánico + veredicto registrado (spot-check), sin adversarial completo.

- **Revisor:** `vanta-review` (subagente, contexto fresco, sesión hija `ses_d78fdf1deffeNjn5fv34ft403O`) — tier Fast por paths `docs/dev/**`.
- **Premisa (H-07):** confirmada en lo medible: el bloqueo de §1 (sin `cargo`/`nextest`) NO existe hoy — `cargo --version` → `1.95.0` · `cargo nextest --version` → `0.9.133` · `rg -n 'global-timeout' .config/nextest.toml` → `:124` (re-ejecutados por el revisor) — y la suite corrió (ver `## Ejecución runtime`). Matiz: la suite está ROJA (3446/3448) y el gap de "segundo autor" NO se cierra con esta tarea (requiere revisión por contexto limpio del audit completo, no de esta muestra).
- **Enfoque:** correcto para el contrato del plan: muestra declarada (17/84 = 20 %), clases explícitas (CONFIRMADO-EN-RUNTIME / NO-EJECUTABLE / SIGUE-ESTÁTICO), y ningún número sin comando. El runtime se limita a lo que puede medir (comportamiento); doc/config se re-mide con su comando exacto.
- **Cómo se probó:** el revisor re-ejecutó 5 comandos baratos y leyó los logs. Resultado 5/5 filas sostenidas: FIND-390 → 0; badges → 4/4 existen; encryption claim → OK; `scores_semantics` → `ci-rust.yml:1000`; `txn.rs` → 0 `unsafe`. Logs idénticos a la tabla (`3448: 3446/2/4` y `4: 3/1`); los 2 rojos y el FAIL del golden `11860/12066` están en el log. Nit aplicado: la cita de `.config/nextest.toml` se corrigió a `:124` (global-timeout), `:125` (retries), `:132` (test-threads).
- **Veredicto:** ✅ approve (Fast tier; sin cambios requeridos; el nit no bloqueante ya está corregido).

## Notas

- No se fija ningún número que envejezca sin comando: cada fila de la muestra cita cómo se re-mide.
- La suite se corre UNA vez (es la medición); los números de la fila del plan (`cargo --version` → 1.95.0, `cargo nextest --version` → 0.9.133, `rg global-timeout` → `:124`) se re-miden al cierre (H-02) → **sin cambio**.
- **Incidente de entorno (disco):** durante el bench release el volumen C: llegó a **0 bytes libres** (`os error 112`). Se liberaron 1 226 MB borrando SOLO los artefactos parciales de ese build fallido (2 485 ficheros con mtime > 22:25 en `target/release`) y ~200 MB del worktree temporal ya usado. No se tocó ningún artefacto pre-existente de otros carriles.
- **El gap de "segundo autor" del audit original NO se cierra acá:** esta tarea tiene review de agente distinto sobre SU task file (P2-01), no una re-revisión de los 84 hallazgos por un contexto limpio. La fila del Backlog pedía ambas cosas; la parte de runtime es la que se ejecutó.
- **Estado de la fila:** el plan file, la fila del Backlog y el avance los actualiza el orquestador (fuera de la zona exclusiva de esta wave: task file + lectura del árbol).
