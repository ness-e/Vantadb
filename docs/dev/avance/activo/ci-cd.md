---
title: "Avance — CI/CD & Release"
kind: review
status: active
description: ".github/workflows/providers-ci.yml, un workflow que no existe (fue consolidado en"
tags: [vantadb, avance, ci, cd, release, github-actions]
---

# Avance — CI/CD & Release

> Registro consolidado del trabajo completado sobre el pipeline: GitHub Actions, quality gates, releases, wheels, changelog. IDs originales conservados.

## Campañas de ingeniería de salud (P1–P8)

### P1 — Engineering Health Wave 0 (2026-07-17)
| ID | Tarea | Resultado |
|---|---|---|
| P1-2 | Timeout tests Windows 25→30 min | ✅ `ci-rust-10.yml` `test-windows` step timeout 30m; `test-threads=2` preservado (evita OS error 1455). Commit `3acd07c`. |
| P1-3 | Clave de cache GloVe → hashFiles | ✅ cache `glove-100d-v1` → `hashFiles('scripts/download_benchmark_datasets.sh')` en jobs `test` y `coverage`. Commit `9386079`. |
| P1-4 | macOS unificar con action rust-setup | ✅ Reemplazado dtolnay + Swatinem + cargo-nextest manual por `./.github/actions/rust-setup`. −10 líneas. Commit `8bd15fa`. |
| P1-5 | Re-activar wasm-opt | ✅ Eliminado override `wasm-opt = false`; Binaryen v128+ soporta bulk-memory-opt; corre con `-Os`. |
| P1-6 | Título CI-Rust en checks | ✅ workflow `name: CI-Rust`. |
| P1-7 | Doc: retirada fue not bug | ✅ documentado. |

### P4 — Engineering Health Wave 1 (2026-07-25)
| ID | Tarea | Resultado |
|---|---|---|
| WEB-03 | Async WAL batching fsyncs | ✅ `c59e0f80` — flush_all fsync paralelo por shard, short-circuit shard único. 25/25 tests. |
| WEB-04 | Storage format versioning | ✅ `21432104` — `VantaHeader::validate_compat()` check por rangos para VantaFile/HNSW/WAL. |

### P8 — Engineering Health Wave 2 (2026-07-28/08-03)
- P8-01: ci-rust-1.yml → **separación nextest de integration tests** (2 jobs: unit; integration con `nextest partition`). ✅
- P8-02: build single shared: **cache-limit + build profile persist** (shared-cache key `cargo-${{ runner.os }}-${{ hashFiles('**/Cargo.lock') }}`). ✅
- P8-03: dependabot **semver-minor/patch + auto-merge label** `dependencies`/`auto-merge` con review 0 y checks (build/test). ✅
- P8-04: cron **weekly security check** (cargo-deny check advisories). ✅
- P8-05: MCP Linux/macOS gate. ✅
- P8-06: sec-ffi audit (SEC-01/02) milestone pass. ✅
- P8-07: release-plz publish draft + prerelease flag. ✅

> Los pasos de CI catalogados P10 que no se adoptaron por decisión: ver `decisiones/wontfix.md` → sección CI/CD deferidos (NIGHTLY benchmarks, self-hosted runners, matrix OS, coverage window auto, benchmark CI failure auto-window).

### CI-01: Arreglar todos los workflows de GitHub Actions
- **Fecha:** 2026-07-28
- **Resultado:** ✅ (Batch CI `5652a9f` + P8 waves) — ver inventario de workflows abajo.

### REVIEW-02: Clear stale `--ignore RUSTSEC-2026-0176/0177` audit flags
- **Fecha:** 2026-08-06
- **Resultado:** ✅ Limpiados flags `--ignore` obsoletos en audit (advisories ya resueltos).

### REVIEW-03: Verificar política `continue-on-error` en CI
- **Fecha:** 2026-08-06
- **Resultado:** ✅ Política `continue-on-error` revisada/verificada en workflows.

### REVIEW-05: Deps muertas en web/ eliminadas (prismjs + sharp)
- **Fecha:** 2026-08-06
- **Resultado:** ✅ `prismjs` + `sharp` removidos de `web/` (deps muertas).

### REVIEW-06: OOM rustc en cargo test --workspace — fix [profile.test]
- **Fecha:** 2026-08-24
- **Objetivo:** Eliminar OOM del compilador al compilar tests del workspace (17+ crates en paralelo con debug info completa).
- **Resultado:** ✅ Fix commiteado por lead en `167a8d4c` (`[profile.test]` debug=1/opt-level=0 + `[build] jobs=2` en `.cargo/config.toml`); verificado por vanta-tuner: `cargo nextest run -p vantadb --profile audit` compila y ejecuta 2055 tests sin OOM (2052 pass, 3 fail = tests nuevos de MOD-02, colateral), `cargo check --workspace` 42.84s sin OOM.


### TSYS-01..16: Mejoras task-system (plan 2026-08-11-residuo-consolidado)
- **Fecha:** 2026-08-11
- **Resultado:** ✅ TSYS-01..05, 07..11, 13..16 implementados (14/16; TSYS-06 runner DEFER, TSYS-12 runtime opcional NO gate-CI). Commits: 8f774c18 (T12/T14/T15/T16), d9f2a4cb (T10/T11/T13), 138d8735 (TSYS-14/15/16), TSYS-09/ADR-0017. Ver `docs/progreso/README.md` sección migradas.

## Workflows existentes (inventario 2026-08-03)

| Workflow | Propósito | Estado |
|---|---|---|
| `ci-rust-1.yml` | Fast Gate Rust (<5 min) | ✅ |
| `ci-rust-10.yml` | Full Rust (Windows/macOS) | ✅ |
| `ci-wasm.yml` | WASM build + TS SDK | ✅ |
| `ci-docs.yml` | docs site | ✅ |
| `release-plz.yml` | release PR + publish | ✅ (P8-07) |
| `ci-dependabot.yml` | dependabot auto-merge | ✅ (P8-03) |
| `ci-security-weekly.yml` | cargo-deny advisories semanal | ✅ (P8-04) |
| `ci-mcp.yml` | MCP gate Linux/macOS | ✅ (P8-05) |

## Batch CI (6 errores) — commit `5652a9f`
| ID | Tarea |
|---|---|
| CODE-044 | Cargo_test.toml stale |
| CODE-049 | Clippy deprecation warnings |
| CODE-050 | Doc test ci-rust stale |
| CODE-051 | deny.toml stale ignore |
| CODE-058 | Ignored advisories sin rationale |
| CODE-066 | workflow name fallback |

## Changelog & release discipline

- `release-plz` con Conventional Commits: `feat:`→minor, `fix:`→patch, `docs:/test:/perf:/refactor:`→patch, `feat!:`/`BREAKING CHANGE:`→major, `ci:/chore:`→no release.
- **NUNCA** tocar versión en Cargo.toml/CHANGELOG/tags manualmente (Regla 7, AGENTS.md).
- Flujo: `develop → commit → PR → merge a main → release-plz → Release PR → merge → publish`.

### REV-001: Release notes generation
- **Fecha:** 2026-07-23
- **Resultado:** ✅ `scripts/release_notes.py` auto-genera release notes desde conventional commits; `docs/RELEASES/` publicado.

### REV-002: Changelog stale
- **Resultado:** ✅ Comprobación de que el changelog no está stale antes de merge; gate en CI.

## Verificación

- `cargo check -p vantadb` ✅ en cada wave.
- CI Fast Gate <5 min vs Heavy Certification hasta 2h (separados por diseño).
- ERR-009 (job Miri en CI cubierto) — migrado 2026-08-12 (ver docs/progreso/README.md)
- COV-004 (ADR-0018 coverage gate = root crate vantadb ≥80%, supersede ADR-0015) — migrado 2026-08-12 (ver docs/progreso/README.md)

### CI-04: CodeQL multi-lenguaje (rust + python + javascript-typescript) — migrado 2026-08-12 (ver docs/progreso/README.md)
- **Resultado:** ✅ `sec-codeql-30.yml` `languages: rust` → `rust, python, javascript-typescript`; timeout 30→45 min. Sin tocar queries (suite default del codeql-action). actionlint exit 0. Commits `202af1f6`, `6477aa87`.

### CI-03: SBOM multi-ecosistema (rust + npm + python) — migrado 2026-08-12 (ver docs/progreso/README.md)
- **Resultado:** ✅ `release-sbom-64.yml` genera 3 artifacts: `sbom.json` (cargo-cyclonedx, existente), `sbom-web.json` (`npx @cyclonedx/cyclonedx-npm --package-lock-only`), `sbom-python.json` (`cyclonedx-py requirements - --pyproject`). Docs sincronizadas (Regla 3): `docs/dev/workflow/release-sbom-64.md`, `docs/ci-cd-guide.md`. actionlint exit 0 + pre-commit hook ok. Commit `a8735174`.

### CI-02: Fuzzing en PRs (gate acotado) — migrado 2026-08-12 (ver docs/progreso/README.md)
- **Resultado:** ✅ `fuzz-40.yml` agrega job `fuzz-pr` en `pull_request` (timeout 15 min, ubuntu-only, `-max_total_time=75` × 4 targets ≈ 5-8 min wall-clock, paths `src/**`+`fuzz/**`); fuzz semanal completo con `if: github.event_name != 'pull_request'`. actionlint exit 0. Commit `1c8029f1`.

### CI-05: Benchmark baseline fijo — migrado 2026-08-12 (ver docs/progreso/README.md)
- **Resultado:** ✅ `perf-bench-40.yml` corre bench 3× y compara mediana contra `benchmarks/python_baseline.json` versionado; regresión >15% → job falla; rebaseline manual vía `workflow_dispatch` `update_baseline=true`. Gate no-op hasta rebaseline (baseline inicial vacío). actionlint exit 0 + test sintético 3 caminos. Commits `adec84e7`, `56ebc126`, `9026000b`.

### CI-06: Tests gate en release workflows — migrado 2026-08-12 (ver docs/progreso/README.md)
- **Resultado:** ✅ `release-binaries-63.yml` y `release-npm-61.yml` agregan job `tests` (cargo nextest --profile audit / wasm-pack + npm test) como `needs` del publish. actionlint exit 0. Commits `3ca9e3e0`, `720bb7ab`.

### CI-07: SHA pinning de acciones — migrado 2026-08-12 (ver docs/progreso/README.md)
- **Resultado:** ✅ 67 refs tag/branch → SHA de 40 hex en 16 workflows (API GitHub + `git ls-remote`); 0 uses de terceros sin SHA restantes; 34 internos `./.github/...` sin pinear (correcto). Fix de ref muerta `release-plz@release-plz-v0.3.160` → v0.5.131. actionlint exit 0. Commits `faec5826`, `73bbf6e1`, `97c21d81`, `b84e4186`, `117c1ac4`.

### CI-01 (pre-commit-config): Registrar prettier + ruff + cargo fmt en pre-commit — verificado 2026-08-14 (ver docs/progreso/README.md)
- **Resultado:** ✅ `.pre-commit-config.yaml` con los 3 formatters (cargo-fmt local, ruff scoped `vantadb-python/`, prettier scoped `web/` rev v3.1.0). Commit `501758a3`. Fila stale del backlog eliminada.

### AUD-026: Dropped cli/arrow/tantivy from native DLL default features — migrado 2026-08-14 (ver docs/progreso/README.md)
- **Resultado:** ✅ `vantadb-node/Cargo.toml:24` — `vantadb = { path = "..", default-features = false, features = ["fjall", "memmap2", "rayon"] }`; único cdylib que arrastraba cli/arrow/tantivy (6.7MiB debug). `cargo check --manifest-path vantadb-node/Cargo.toml` ✅ + `cargo tree -e features` limpio. Commit `404f1625`.

- AUD-027: Least-privilege per-job permissions in release workflow — migrado 2026-08-14 (ver docs/progreso/README.md)

### AUD-047: binario release con feature `server` (2026-08-18)
- **Resultado:** ✅ `release-binaries-63.yml`: `vanta-cli` se compila con `--features "server,$ALLOC_FEATURES"` (default queda lean; `cargo install` activa solo default → nunca entraba server). README/README_ES: release binario incluye HTTP; source installs `cargo install --git ... --bin vanta-cli --features server`. Verificado runtime: `vanta-cli server --http` + `/health` OK. Commit `4ac3b9fa`. (ver docs/progreso/README.md)
- **Resultado:** ✅ Permisos movidos de workflow-level a por-job en `release-plz.yml` (release: `contents: write, pull-requests: read, id-token: write`; PR: `contents: write, pull-requests: write`); Trusted Publishing intacto, sin `CARGO_REGISTRY_TOKEN`; pin `release-plz/action@2eb1d8bcb7 # v0.5.131` confirmado correcto (tag del action vs CLI 0.3.160). actionlint exit 0. Commit `d66b267d`.

### R2: Crear agente vanta-research (read-only research subagent) — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ `.opencode/agents/vanta-research.md` (nuevo): mode subagent, tools read-only + web (edit/bash deny), skills coordinated-web-search/source-driven-development/progreso; 7 secciones idénticas a los 9 agentes. Contrato grep exit 0. Commit `2b4cbd6b`.

### R7: Corregir comandos de verificación rotos en Output Templates — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ `vanta-worker.md:102` `cargo check -p vantadb_py` (package real; learning AUD-039) + `vanta-docs.md:102` `target/audit-venv/Scripts/python -m pytest vantadb-python/tests/test_sdk.py`. Commit `5bda5662`.

### FND-09: Regla 8 — Concurrencia paranoica en PRs — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ Regla 8 en `.opencode/AGENTS.md` (paths multi-índice/dashmap/parking_lot/Tokio → auditoría deadlocks/data races, carga 10k w/s + 1k r/s, delegación vanta-chaos/vanta-review) + referencia en `vanta-worker.md` L104. Commit `c34a0dc8`.

### FND-17: API reference automatizada (docs-as-code) — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ análisis + plan en `docs/dev/research/FND-17-api-reference-docs-as-code.md`: Fase 1 cargo doc en CI (sin deps), defer typedoc/pydoc/site justificado. Citas archivo:línea + URLs verificadas. Commit `5dc71f0d`.

### R1: Skills obligatorias en §6 de los 9 agentes — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ línea "> **OBLIGATORIO:** … cargá con skill <nombre> …" al inicio de §6 en los 9 agentes. Commit `ec7f947a`.

### R3: Delegar fase DISCOVERY a vanta-research — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ `commands/pipeline.md` + `task.md` Phase 2-3 referencian fork a vanta-research para tareas 🟡/🔴 (híbrido, el lead arma el task file con el digest). Commit `1885f64e`.

### R5: Sync §6 ↔ `campaign_load_skills` — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ §6 sincronizado con `campaign_load_skills` en los 9 agentes; 0 refs desfasadas (grep verificado). Commit `ec7f947a`.

### R6: Routing table + manual con vanta-research — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ fila "Research/Discovery → vanta-research" en `vanta-lead.md` §8 + `.opencode/VANTADB-OPERATING-MANUAL.md` actualizado. Commit `7c21c8a4`.

### R8: Eliminar referencia colgante a skill `typescript-expert` — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ `vanta-worker.md:125` `typescript-expert` → `source-driven-development`. Commit `ec7f947a`.

### R9: Alinear bloques `permission:` con tablas MCP ❌/✅ — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ permission blocks de los 9 agentes denegan los servers ❌ de su tabla MCP (deuda TSYS-11 saldada). Commit `ec7f947a`.

### R10: Consolidar bloque §7 duplicado en reference compartido — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ `.opencode/references/task-system.md` creado (patrón `definition-of-done.md`) + §7 = 1 línea por agente. Commit `ec7f947a`.

### FND-03: Aislamiento de features Cargo + compile matrix — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ feature set mínimo compila (`--no-default-features --features fjall`) + wheels empaquetan set mínimo; compile matrix CI verde. Commit `71c58753`.

### FND-10: Regla 9 — No optimizar sin medir + benchmark canónico P99 — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ Regla 9 en `.opencode/AGENTS.md` + `benches/canonical_p99.rs` ejecutable con baseline **3.07ms p99** (`docs/user/operations/BENCHMARKS.md`). Commit `89943c7d`.

### FND-11: No mergear código IA sin poder explicarlo (AI Guardian) — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ Regla 10 (AI Guardian) en `.opencode/AGENTS.md` + referenciada en workflow de PR. Commit `3b0d2a3b`.

### FND-12: ADRs como forcing function (escrito por humano, no IA) — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ Regla 5 reforzada en `.opencode/AGENTS.md` con formato mínimo (Contexto/Decisión/Consecuencias — quién articula). Commit `3b0d2a3b`.

### FND-13: Benchmarks honestos (extiende FND-10) — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ Regla 11 en `.opencode/AGENTS.md` (claims citan benchmark reproducible + números) + claims README alineados. Commit `d61a006c`.

### FND-14: Ritual de inicio — validación de feature stack — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ paso 5 del Ritual de Inicio en `.opencode/AGENTS.md` (`cargo check --no-default-features --features fjall`). Commit `3b0d2a3b`.

### FND-16: Multi-target CI (wheels + WASM por PR) — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ plan multi-target CI implementado: job wasm/TS por PR con paths filter + fix path CONTRIBUTING + dictamen P2-01 en FND-02. Commits `0f15a817` + `fb878cba`.

---

## 2026-08-27: Backlog Pipeline — Quick Wins (P25/P42/P41/P47)

### STABLE-00: Checklist y ADR de promoción a default-members (gate 100% estable)
- **Fecha:** 2026-08-27
- **Plan:** `2026-08-27-backlog-pipeline` Task 7 · P47 · `vanta-docs`
- **Objetivo:** Sin ADR de criterios no hay definición de "100% estable" → promoción ad-hoc sin trace; `Cargo.toml:636` deja `server/mcp/wasm/memory/proxy` fuera del Fast Gate.
- **Resultado:** ✅ `docs/dev/architecture/adr/ADR-0031-default-members-promotion.md` (nuevo, 205L) `status: proposed`: Context (Cargo:636), §1 tabla 10 checks (check/fmt/clippy, nextest/vitest, deny, docs-coverage, workflow timeout/continue-on-error, cargo package, wasm-pack/wasm32, napi 7-target, verify <5min, ADR reversible) en 3 corridas limpias, §2 cost table per crate (vantadb ~22s / python 12s / vanta-memory 36s / vanta-proxy 32s / server 21s / mcp 6.7s / wasm 3.6s / ts ~26s / node 8s), §3 Reversibilidad 1 línea `git revert Cargo.toml:636`, §4 Question to Owner A (<5 hard) vs B (<5 soft → ~8min) pending `Owner:___ Date:___ Choice:[ ]A [ ]B` (bloquea STABLE-09). `docs/dev/operations/CI_POLICY.md` §Promotion to default-members añadida (4 hits ADR-0031, 6 hits default-members, 10 checks). Verify: fmt ✅ + clippy ✅ + docs-coverage 0 gaps. Commit `fa5f04f0`.
- **Gates:** D: no-disparado (docs-only) · V: no-disparado · C: no-disparado
- **Contrato:** `Test-Path ADR-0031` True + `Select-String \| [0-9]` 10 rows + `Question to Owner` hit + `grep ADR-0031 CI_POLICY` 4 hits + `grep default-members CI_POLICY` 6 hits + `cargo fmt --check` ✅ + `clippy` ✅ + `docs-coverage` 0 gaps
- **Archivos:** `docs/dev/architecture/adr/ADR-0031-default-members-promotion.md`, `docs/dev/operations/CI_POLICY.md`, `.opencode/skills/campaign-executor/tasks/STABLE-00.md`

---

## 2026-08-31: Testing & Benchmarking Hardening (P48, fase 1)

### TBH-01: verify_datasets.{sh,ps1} + CI pre-test gate (heavy-certification)
- **Fecha:** 2026-08-31
- **Plan:** `docs/dev/plans/2026-08-30-testing-bench-harden.md` Fase 1 (ALTA)
- **Objetivo:** Auditoría multi-agente del 2026-08-30 (`ses_fabf69692ffeP5c7mycKcsGSV0`) identificó que los tests de certificación en `tests/certification/*` y `tests/benchmark_datasets.rs` skippean silenciosamente cuando los datasets no están descargados, permitiendo que Recall@10 degrade sin que CI se queje. Top #1 gap (ALTA).
- **Resultado:** ✅ Dos scripts (bash + PowerShell) con contrato idéntico + gate inyectado en `heavy-certification-50.yml` como pre-test step. Verifica 5 datasets canónicos: SIFT-1M (datasets/sift/*), GloVe-100 + GloVe-300 (data/benchmark/glove.6B.*.txt), SIFT-128 euclidean subset + GloVe-100 angular subset (data/benchmark/{sift-128,glove-100-angular}/*). Tabla human-readable por defecto; flag `--json` / `-Json` para CI annotation. Exit 0 cuando todos los paths existen, exit 1 con tabla diagnóstica cuando ≥1 falta.
- **Whitelist #[ignore]:** Tests con `#[ignore]` que NO son por dataset (Miri/FFI/croaring ×18 + tests con razones no-dataset) NO entran al gate — el gate solo chequea paths en disco, no enumera tests. Documentado en el task file.
- **Verify local (run 2026-08-31):**
  - `bash scripts/verify_datasets.sh` con glove-100-angular subset presente (touch) → exit 0 ✅
  - `bash scripts/verify_datasets.sh` con glove-100-angular subset borrado → exit 1, tabla correcta ✅
  - `pwsh scripts/verify_datasets.ps1` (PowerShell 7) → mismo contrato ✅
  - `bash scripts/verify_datasets.sh --json` / `pwsh ... -Json` → JSON parseable ✅
  - `cargo fmt --check` → 0 ✅
  - `cargo check --workspace --benches` → 0 ✅
  - `cargo check --workspace --benches --tests` → falla en `vantadb-mcp/tests/context_tests.rs` (pre-existing, falta `heat`+`superseded_by` en `MemoryRecord` — NO introducido por TBH-01, fuera de scope)
  - YAML sintaxis (`yaml.safe_load`) → parsea, step "Verify required benchmark datasets (TBH-01)" presente en `other-heavy` job ✅
  - Pre-commit hook: `actionlint` OK
- **Commit:** `0e67f354` — `feat(TBH-01): verify_datasets.ps1 + heavy-certification pre-test gate` (3 files, +92)
- **Archivos tocados:** `scripts/verify_datasets.sh` (mode 100644→100755), `scripts/verify_datasets.ps1` (nuevo, 86L), `.github/workflows/heavy-certification-50.yml` (+6 lines: nuevo pre-test step), `.opencode/skills/campaign-executor/tasks/TBH-01.md` (task file)
- **Próximo:** TBH-02 (initialize `benchmarks/criterion_baseline.json`)
- **Lecciones (memoria):** `verify_datasets pre-test gate | listar paths esperados via test -e (bash) / Test-Path (pwsh); exit 1 si MISSING; el whitelist #[ignore] por dataset NO requiere lógica porque el gate solo chequea paths en disco`


### GOV-TK4: sync 2026-09-01 (drift backlog)
- **Fecha:** 2026-09-01
- **Objetivo:** GOV-TK4 completada previamente, removida del Backlog por drift (task file COMPLETED)
- **Resultado:** OK
- **Commit:** 31b0902d
- **Dominio:** ci-cd

### RES-11: sync 2026-09-01 (drift backlog)
- **Fecha:** 2026-09-01
- **Objetivo:** RES-11 completada previamente, removida del Backlog por drift (task file COMPLETED)
- **Resultado:** OK
- **Commit:** 25792e30
- **Dominio:** ci-cd

### REVIEW-07: sync 2026-09-01 (drift backlog)
- **Fecha:** 2026-09-01
- **Objetivo:** REVIEW-07 completada previamente, removida del Backlog por drift (task file COMPLETED)
- **Resultado:** OK
- **Commit:** verify-only
- **Dominio:** ci-cd

### STABLE-01: sync 2026-09-01 (drift backlog)
- **Fecha:** 2026-09-01
- **Objetivo:** STABLE-01 completada previamente, removida del Backlog por drift (task file COMPLETED)
- **Resultado:** OK
- **Commit:** 3fa87560
- **Dominio:** ci-cd

### STABLE-08: sync 2026-09-01 (drift backlog)
- **Fecha:** 2026-09-01
- **Objetivo:** STABLE-08 completada previamente, removida del Backlog por drift (task file COMPLETED)
- **Resultado:** OK
- **Commit:** 142e8f1d
- **Dominio:** ci-cd

### ERR-CORE-02: clippy unwrap/expect deny en prod + anyhow bins (plan error-observability Wave 0)
- **Fecha:** 2026-09-02
- **Objetivo:** workspace.lints.clippy unwrap_used/expect_used deny (Cargo.toml, previo en HEAD 73f49e6f) + sweep collateral de allows justificados (~190 archivos tests/benches/examples + cfg_attr(test) en 5 lib.rs) + bins vanta-cli/vantadb-server a anyhow::Result con .context(); anyhow optional gated tras feature cli (lib sin anyhow)
- **Resultado:** OK - clippy -p vantadb y --workspace --all-targets --all-features exit 0; fmt 0; contrato 5/5
- **Commit:** af0bb8b8
- **Dominio:** ci-cd

### MKT-18h: Wheels ARM64 Linux + SHA256 reales Homebrew (plan quality-gtm-wave Task 4)
- **Fecha:** 2026-09-03
- **Objetivo:** `release-wheels-60.yml` suma target `aarch64-unknown-linux-gnu` al matrix de maturin (cross container oficial manylinux_2_28-cross, patrón documentado); `Formula/vantadb.rb` con 4 SHA256 reales verificados (hash local de los tarballs v0.5.0 == sidecar CI) + remove `bin.install vantadb-mcp` (no existe en los tarballs); removido input muerto `musllinux` inexistente en maturin-action v1.51.0
- **Resultado:** OK - contrato 4/4: rg aarch64 ≥1, actionlint exit 0, 0 placeholders en Formula, cargo check -p vantadb_py exit 0. Verificación real del job aarch64 diferida a corrida CI (stop-condition plan)
- **Commit:** `ci(wheels): aarch64 linux + SHA real formula (MKT-18h)` (2026-09-03; el cambio de workflow cabalgó `2ab706ec` por race de worktree compartido — ver nota en plan)
- **Dominio:** ci-cd

- STABLE-06 (worker): gate npm TS medido - Resultado: 278/278 vitest (no 264), ~16-21s wall; eslint 1 error fixeado; job tests+lint+pack en release-npm-61.yml. Commit 7ff70b01 (2026-09-05).

- BND-09 (worker): targets linux musl verificados sin codigo - Resultado: contrato ya cumplido en HEAD via ed75cb0b (napi.targets package.json:39,41 + matriz CI release-npm-node.yml:44-46,50-52); toolchain local sin docker/cross/musl documentado, sin codigo forzado. Gated por BND-08 (pipeline verificado e9843100). Sin commit nuevo (2026-09-06).

### STABLE-07: validar matrix node 7 targets (plan 2026-09-07-followup Wave1)
- **Fecha:** 2026-09-07
- **Objetivo:** YAML 7/7 == napi 7/7, suite verde, pack incluye `.node`, 0 `continue-on-error` indebido, tiempo matrix medido.
- **Resultado:** ✅ `npm test` 35/35; `npm pack --dry-run` 6 files incluye `.node` 5.4MB; único COE con CATEGORY:INFORMATIONAL permitida; veredicto **Heavy justificado** (7 jobs LTO × 3 OS, wall ≈45min worst-case). Validación read-only, 0 código (solo task file).
- **Dominio:** ci-cd

### STABLE-05: validar wasm gates 1-8 (plan 2026-09-07-cleanup-gates Wave0)
- **Fecha:** 2026-09-08
- **Objetivo:** último paquete sin validar: toolchain + check + clippy + fmt + build bundler + test chrome + docs + deny.
- **Resultado:** ✅ check/clippy/fmt 0 · build 1m06s (wasm 1.6MB) · chrome headless 67/67 · WASM_PERSISTENCE.md sin drift · deny ok (warning no-fatal advisory-not-detected documentado). Ejecución SARL STRATEGY lead-inline (ejecutor dejó G1-G8 con evidencia y murió pre-RESULTADO; 2 aborts infra).
- **Commit:** 9d338a18

### BND-08: pipeline npm napi-rs verificado (plan 2026-09-08-backlog Wave1)
- **Fecha:** 2026-09-09
- **Objetivo:** reconciliar scope dry-run 2026-09-05 con contrato workflow + matrix 5 targets.
- **Resultado:** ✅ workflow `release-npm-node.yml` ya existía (223L, 7 targets ⊇ 5) + actionlint 0 + `npm pack --dry-run` 6 files + E404 (nunca publicado). PROHIBIDO publish real.
- **Commit:** df1baa2e (solo task file)

### STABLE-06: validar vantadb-ts gate npm Fast Gate (plan 2026-09-08-backlog Wave2)
- **Fecha:** 2026-09-09
- **Objetivo:** último gate npm sin validar tras STABLE-05; "264 tests" confirmada stale.
- **Resultado:** ✅ 280/280 vitest (275+5 graph) + eslint 0 + engines + pack dry-run + porción TS ~30s <5min.
- **Commit:** ceb81d90 (solo task file)

### STABLE-09: promoción subset default-members (plan 2026-09-09 Wave0, Owner A)
- **Fecha:** 2026-09-09
- **Objetivo:** carryover plan 2026-09-08 — PR único subset que mantiene Fast Gate <5min.
- **Resultado:** ✅ `default-members` → `[., python, memory, server, mcp]`; proxy (Heavy) y wasm (toolchain Tier 3) fuera con justificación CI_POLICY; nextest warm ×2 296s 2831/0; rollback `git revert 546dabd1`.
- **Commit:** 546dabd1

### TS-12: prep publish vantadb-node en npm (plan 2026-09-09 Wave0)
- **Fecha:** 2026-09-09
- **Objetivo:** desbloqueada por BND-08 — prebuilds + README experimental + checklist publish humano.
- **Resultado:** ✅ pack dry-run 6 files + tags sin colisión + secrets 0; publish real PROHIBIDO (humano vía checklist 9 ítems).
- **Commit:** 88ef674b (RETRY tras abort sin task_id)

### AST-007: Release major + barrido final cero-remanentes (plan 2026-09-10 anti-stutter 7/7)
- **Fecha:** 2026-09-11
- **Objetivo:** gate pre-publish (semver major, deny, verify) + barrido cero-remanentes + rollback plan + retrospectiva + archivar plan. Sin publish (via release-plz al mergear a main).
- **Resultado:** ✅ semver-checks major 15/0 (FormatKind::VantaFile removida, QueryResult struct->enum + drift develop) + deny exit 0 (RUSTSEC-2023-0071 triaged HS256-only, stale RUSTSEC-2026-0253 removido) + just verify exit 0 (fmt + clippy -D warnings + nextest 3143 passed/1 skipped + deny); migracion 38 pares del mapa en 102 ficheros downstream (346 errores clippy -D warnings) + VantaFileMap->FileMap + WasmMemoryInput; superficie Python preservada (pyclass/m.add/repr).
- **Commit:** 8fb3dd77 (+59b7b46c archiva plan)

### C2M1: baseline metricas Ca/Ce/I/A/D + gate ADP informativo (Fase 2 Wave 0)
- **Fecha:** 2026-09-13
- **Objetivo:** termometros pineados (cargo-modules 0.27 + cargo-coupling 0.4.0 + rust-dsm@5950a18) + JSON archivado + workflow informativo no bloqueante + tabla baseline.
- **Resultado:** ✅ 352 modulos/6207 couplings/health C + 13 SCC + acyclic artefacto documentado.
- **Commit:** 90aeca88

### F3G: cierre gate Fase 2 a 4/4 (Fase 3 Wave 0)
- **Fecha:** 2026-09-13
- **Objetivo:** re-medicion M1 post (D crate 0.5238->0.5167, campos 26->20) + excepcion accumulator firmada BND-03X + firma A1.
- **Resultado:** 3 artefactos + firmas con fecha, cero src.
- **Commit:** dd892c4c
### F3B: job CI informativo canonical_p99 (Fase 3 Wave 2)
- **Fecha:** 2026-09-13
- **Objetivo:** toolchain-check release (tantivy NO reproduce: compila 8m18s) + workflow no bloqueante + baseline publicado.
- **Resultado:** YAML-OK + fmt; issues ante regresion, nunca verde falso.
- **Commit:** e33c307f

### FIND-64: `'vanta-memory/**'` en paths `ci-rust-10.yml` (campaña 2026-09-15; distinto del FIND-64 llamaindex 2026-09-07)
- **Fecha:** 2026-09-15
- **Objetivo:** cambios solo-`vanta-memory/` disparan CI (push+PR); fix 2 líneas + gemelo `ci-rustdoc.yml` ticketado como FIND-92.
- **Resultado:** ✅ YAML parse + actionlint 0 + diff-check limpio; review P2-01 approve.
- **Commit:** 9a419d65 (nota: Backlog citaba hash `0f16cd39` erróneo; real `9a419d65`)

### FIND-66: Formula sync (ARM64 + head + mcp)
- **Fecha:** 2026-09-15
- **Objetivo:** `Formula/README.md` veraz ×3 (fila mcp quitada, Linux x86_64-or-ARM64, sección `--head` sin stanza eliminada, macOS ARM64 ✅ + fila Linux ARM64); rb shas intactos.
- **Resultado:** ✅ diff +3/-11 solo README + hooks verdes; review P2-01 approve.
- **Commit:** f50da880

### FIND-70: bench `ingestion_concurrent` en nightly con feature
- **Fecha:** 2026-09-15
- **Objetivo:** nightly corre el bench con `--features async-ingestion` (antes citado pero jamás corrido); `Cargo.toml` intacto.
- **Resultado:** ✅ actionlint 0 + YAML 12 steps + diff-check limpio; monitorear 1ª corrida nightly.
- **Commit:** 34effd35

### FIND-92: `'vanta-memory/**'` en paths `ci-rustdoc.yml` (gemelo FIND-64)
- **Fecha:** 2026-09-15
- **Objetivo:** réplica del fix FIND-64 sobre `ci-rustdoc.yml` push+PR + HALLAZGO gemelo-del-gemelo (`rustdoc-70.yml` → FIND-95).
- **Resultado:** ✅ YAML + actionlint 0 + rg 4 hits/0 gaps; review P2-01 reconciliado.
- **Commit:** e395b563

### FIND-95: `'vanta-memory/**'` en paths `rustdoc-70.yml` (gemelo-del-gemelo FIND-92)
- **Fecha:** 2026-09-16
- **Objetivo:** `rustdoc-70.yml` (`cargo doc --workspace`) ciego a `vanta-memory/`; +2 líneas push+PR.
- **Resultado:** ✅ actionlint 0 + YAML parse + review P2-01 approve.
- **Commit:** 79a4942d

### FIND-104: instalador interactivo completo end-to-end
- **Fecha:** 2026-09-17
- **Objetivo:** wizard guiado cero-friccion (proxy default-on + opt-out, bloques MCP por cliente, regla agente, prueba viva final).
- **Resultado:** ✅ setup-embeddings.ps1 (DbPath + MCP + regla + proxy TOML + resumen + live test) + launcher passthrough -ProxyConfig + assets/install/ (6 plantillas); NonInteractive intacto, secrets 0 hits, idempotente, test-mcp 5/5; P2-01 approve + follow-ups (backup .bak en Install-AgentRule).
- **Commit:** a1bea54b + 25109073 (follow-ups P2-01)

### FIND-105: comando unico de instalacion
- **Fecha:** 2026-09-17
- **Objetivo:** one-liner por OS (sin clone ni rustup) que encadena instalador->wizard + docs; incluye resto SHOW-05.
- **Resultado:** ✅ install.sh/ps1 con dry-run/no-wizard, backup idempotente, trust header honesto (sha256 cuando hay asset), README + QUICKSTART con one-liner; P2-01 approve + follow-ups (header sha256 suavizado, nota skew fallback).
- **Commit:** 1349e63c + 25109073 (follow-ups P2-01)

### FIND-108: integracion completa open-code-review
- **Fecha:** 2026-09-17
- **Objetivo:** review-rules por path + job CI nocturno + viewer como evidencia; delegation default sin key.
- **Resultado:** ✅ .opencodereview/rule.json (13 entradas 1:1, pretty, 13/13 Custom) + ocr-nightly.yml (delegate siempre-verde + full con key via check-key env-only + artefactos 30d) + task file sync; actionlint 0 + wrapper exit 0; P2-01 changes-required levantado (paths reales, secret via env, glob docs/api/**).
- **Commit:** 2430385a + 25109073 (follow-ups P2-01)

### FIND-115: sync one-liner con FIND-105
- **Fecha:** 2026-09-18
- **Objetivo:** superficies con instrucciones viejas muestran el one-liner FIND-105 o referencian la fuente unica.
- **Resultado:** ✅ comandos bare byte-identicos en 4 superficies (delta = contexto Trust/wizard/dry-run); README_ES nota-referencia ES (sin re-traduccion) + docs-view parrafo Trust/wizard EN + referencia a fuente; path web confirmado existente (sin SKIP); coverage 0 gaps + diff-check 0 + tsc exit 0 + OCR advisory sin Critical/High.
- **Commit:** c1e72d88

### FIND-119: sync counts mirrors `.opencode` (solo strings)
- **Fecha:** 2026-09-18
- **Objetivo:** 6 x `86 tools` stale en mirrors submodule vs 87 fuente.
- **Resultado:** 12 strings (submodule + espejo parent por invariante FIND-83 hash-SAME); 0 hits 86 + coverage 0 gaps + 10 pares SAME; cero commit en submodule; breakdowns suman-86 tracked a configOpencode; P2-01 approve.
- **Commit:** 83ff5ce0 (docs-only padre)

### SHOW-05 (resto): decision `vantadb-ts/examples`
- **Fecha:** 2026-09-18
- **Objetivo:** resto pendiente: mover-vs-referenciar `vantadb-ts/examples/`.
- **Resultado:** decision REFERENCIAR (precedente FIND-74, sin evidencia nueva) + 2 lineas (README:65, QUICKSTART:53); coverage 0 gaps; P2-01 approve.
- **Commit:** 9398b2bc

### FIND-126: limpieza docs formato-only (frontmatter + 70 lints)
- **Fecha:** 2026-09-19
- **Objetivo:** Lint Markdown + Frontmatter rojos en PR #182.
- **Resultado:** 11 archivos formato-only + acote `docs/dev/research/archive/**` en config; 1423 files 0 issues + frontmatter 0 missing; P2-01 approve.
- **Commit:** aa07c887

### FIND-127: triage infra CI + Dependabot (PR #182)
- **Fecha:** 2026-09-19
- **Objetivo:** providers sin rustc, wheel aarch64 sin docker, CodeQL/Vercel, 20 vulns npm/web.
- **Resultado:** renombres providers a API actual + wheels portable + triage 12 fix-ya / 8 aceptar-riesgo; P2-01 approve + follow-ups (lru motivo).
- **Commit:** d3774c1a/909a119b (mismo contenido) + d755aeec (follow-ups P2-01)

### FIND-128: fix ADR-Gate multiline + matriz triggers 28 workflows
- **Fecha:** 2026-09-19
- **Objetivo:** ADR Gate rojo (`Invalid format ADR-0015` + `output` command) + duplicados push-vs-PR en PR #182.
- **Resultado:** 1 línea (`paste -sd`) + comentario; matriz 28 triggers (duplicados = push[develop]+PR[main] mismo SHA); dedup como propuesta escrita; P2-01 approve.
- **Commit:** 50c799d9 (rebase de ddd9d58c)

### FIND-129: triage 20 PRs dependabot + release-plz
- **Fecha:** 2026-09-19
- **Objetivo:** 20 PRs abiertos sin cerrar a ciegas.
- **Resultado:** Lote1a mergeado (#168/#165/#164/#163 pins CI); 9 rebases pateados; majors #174/#175 + #180 + #161 con veredicto; hallazgo: ruleset 11 checks vs triggers PR-a-main (ningún dependabot-PR lo satisface).
- **Commit:** remotos #168/#165/#164/#163 + 72b29b92 (task file)

### FIND-133: triage semver ~20 breakings intencional-0.6.0
- **Fecha:** 2026-09-19
- **Objetivo:** Semver Checks rojo (develop vs crates.io 0.5.0) — HACERLO PASAR con triage, no con revert ciego.
- **Resultado:** 21 cats/~100 ítems, 0 accidentales; ADR-0044 sin-revert; verde real solo con bump 0.6.0 vía release-plz en main (rojo-en-develop bendecido por scope main-only); P2-01 approve.
- **Commit:** 30b6a1f2/ab3eb373 (rebase de 3c4f146c/6afbe06e)

### C-06 fast/heavy + otel quartet
- **Fecha:** 2026-09-23
- **Objetivo:** sacar bench FULL del path de PR; resolver skew otel 0.33.
- **Resultado:** ✅ heavy-bench-nightly sin trigger PR; otel trio + tracing-opentelemetry 0.34 atomicos (rustdoc verde).
- **Commit:** e0f79a85 + 18b7352b

### FIND-150: Higiene dependencias + DoD v2 (llvm-cov/machete/OSV)
- **Fecha:** 2026-09-24
- **Objetivo:** Dar herramienta medible al DoD v2 (70% cobertura) + 0 deps sin justificar (Regla 6) + OSV-Scanner en CI junto a cargo audit.
- **Resultado:** ✅ machete 9 paths exit 0 (1 dev-dep `clap` removida + 7 ignored justificados); OSV 2.6.0 exit 0 (2 vulns reales lru/paste triageadas en osv-scanner.toml — audit.toml las silencia); jobs `osv`+`machete` en ci-rust.yml + REQUIRED en ci-gate; DoD v2 nombra las 3 herramientas reales.
- **Commit:** 3fef3cf9 (+9b75978 en configOpencode: DoD v2)

### EST-03: ci-gate mide `main` HEAD (fix del rojo eterno en PRs)
- **Fecha:** 2026-09-24
- **Objetivo:** El check `ci-gate / Main is green` (reusable; consumido por `fuzz`/`heavy-bench-nightly`/`heavy-certification` vía `needs: ci-gate`) fallaba en cada PR: usaba el head SHA del PR, corría a los 14s con checks pending → 13 `<not found>` → fail-closed eterno (y skipeaba los jobs de fuzz en PRs).
- **Resultado:** ✅ mide `main` HEAD vía API + conclusión más reciente por nombre (`sort_by(.started_at)`); `success|skipped|neutral` pass; `failure|timed_out|cancelled|action_required` fail; sin runs en main → WARN tolerado (OSV/machete aún no corren en main pre-merge). Decisión owner opción A. Verificación local 3/3 casos (REQUIRED real → FAILED=0; +`Lint Markdown` failure → FAILED=1; inexistente → WARN) + `ci-gate / Main is green` = **pass** en PR #222 (run `36084499760`). Nota: el check no está en los rulesets (11 contexts) — no bloqueaba merge, pero su rojo skipeaba fuzz.
- **Commit:** 0c27a960

### FIND-153: perf-bench regression gate activado (baseline compuesto)
- **Fecha:** 2026-09-25
- **Objetivo:** Activar el gate de regresión de perf-bench (detectado INERTE por el review P2-01 de EST-05: baseline vacío → compare warning + exit 0).
- **Resultado:** ✅ Rebaseline via `workflow_dispatch update_baseline=true` (run `36093538630`, median 3 runs, artifact `vanta-benchmark-results`) → `benchmarks/python_baseline.json` compuesto (5 secciones / 16 métricas, `updated: 2026-09-25`, metadata `perf-bench.yml` corregida — fold-in del review) + push. Run de verificación `36094025761`: compare REAL → `##[notice]No regression > 15.0% detected across 16 metrics.` (runtime `##[warning]No baseline stored` = 0). El job ya puede fallar por regresión >15%.
- **Commit:** 114f55f0

### C-07: curación de PRs/ramas (contrato: PRs abiertos = solo vivos)
- **Fecha:** 2026-09-25
- **Objetivo:** Cerrar la higiene de ramas: borrar stale sin PR; dejar solo PRs vivos.
- **Resultado:** ✅ Remoto: solo `develop`/`main` (8 ramas `release-plz` stale borradas tras capturar SHAs `ce164415…af105a7f`; 8/8 recuperables vía API); locales: 2 merged borradas (`ccc8ee4e`, `bd22f387`), 5 no-merged conservadas; ~35 refs dependabot stale limpiadas con `fetch --prune`; PR abierto único = #222 (intacto). Verify `campaign_verify_cmd` passed=true (`origin=['develop','main'] | open PRs=[222]`). Review P2-01 ✅ ronda 2 (ronda 1 cazó verify por cardinalidad → v2 con set de nombres).
- **Commit:** ac46911d (+02e7d32a docs)

### Release 0.7.0: merge #222 → publish completo (crates.io/npm/PyPI/wheels/SBOM)
- **Fecha:** 2026-09-25
- **Objetivo:** Cerrar la puerta de release (merge develop→main + tag + publish) tras GO owner.
- **Resultado:** ✅ Merge #222 (`58a41ad8`; 11/11 checks requeridos verde; ASan/TSan = ruido informativo) → release-plz publicó por el bump previo en develop: crates.io `0.7.0` + tag `v0.7.0` + GitHub Release `vantadb-v0.7.0`. Cascada: los tags de release-plz usan `GITHUB_TOKEN` → no disparan workflows; se completó con `workflow_dispatch --ref v0.7.0` (wheels `publish-pypi` evalúa `github.ref` tag) + aprobación deployments `pypi`/`npm`: npm `vantadb`/`vantadb-wasm` 0.7.0, PyPI `vantadb-py` 0.7.0, 4 wheels adjuntos al Release, SBOM ok. Release PR #223 (CHANGELOG) mergeado con bypass admin (0 checks por diseño, igual que #221).
- **Pendiente:** `vantadb-node` (nunca publicado; EST-11), binaries (nunca construidos; parity 0.6.1 = solo wheels), release PR #225 (v0.7.1 acumulando — no mergear sin decisión).
- **Actualización 2026-12-17 (FIND-981):** el pendiente de `vantadb-node` quedó resuelto después de esta entrada: está en npm como `0.9.0` (`latest`) desde `2026-10-20T07:20:44Z`; `0.10.0` todavía no (E404) y el placeholder `0.0.0-stage` sigue listado (FIND-454). Evidencia in-repo: `docs/dev/workflow/PUBLISH.md:544` · `docs/dev/tasks/complete/FIND-474.md:18`.
- **Commit:** `58a41ad8` + `2d4d24bf` (main)

### Fix mojibake CHANGELOG 0.7.0 (PR #226)
- **Fecha:** 2026-09-25
- **Objetivo:** Corregir `ΓåÆ`/`├│` en la entrada 0.7.0 de `docs/CHANGELOG.md` (UTF-8 leído como CP437/CP850).
- **Causa raíz:** el subject del squash de #222 se pasó por consola PowerShell (CP850) → commit `58a41ad8` con mojibake → release-plz lo copió al changelog.
- **Resultado:** ✅ PR #226 (worktree + bytes UTF-8 exactos) → `16d78dff`; verificado por API (0 marcadores) + scan repo-wide de secuencias CP437 = 0. Residual: mensaje del commit histórico `58a41ad8` (irreparable sin reescribir main). Prevención: `gh pr merge` sin `--subject` o `[Console]::OutputEncoding=UTF8` antes de capturar no-ASCII.
- **Commit:** `16d78dff` (main)

### EST-09: cierre stale configs CodeQL (post-merge #222)
- **Fecha:** 2026-09-25
- **Objetivo:** Confirmar que no reaparece la categoría stale tras el merge (contrato: últimas 20 analyses solo `sec-codeql.yml:analyze` + banner apagado).
- **Resultado:** ✅ `codeql.yml`/`sec-codeql-30.yml` ya no existen en `main`; sin analyses nuevas con categoría stale post-merge (las 3 históricas quedan ≤2026-09-24 18:27 y se deslizan del top-20 con los próximos runs). **Banner apagado: confirmación visual del owner pendiente (1 clic en Security → Code scanning).**
- **Commit:** (este commit)

### C-08: CodeQL setup post-release
- **Fecha:** 2026-09-25
- **Objetivo:** Confirmar el setup correcto y check verde tras el release (el check apuntaba a `codeql.yml` inexistente) + triage de alertas.
- **Resultado:** ✅ El check requerido `Analyze` lo provee `sec-codeql.yml` (job `Analyze`, línea 18) — verde en #222 (16m35s); `default-setup` = `not-configured` es el estado correcto (advanced setup activo; activarlo lo reemplazaría); 0 alertas abiertas. Contrato: check verde ✅.
- **Commit:** (este commit)

### FIND-154: perf-bench gate falso positivo por varianza de runner
- **Fecha:** 2026-09-25
- **Objetivo:** Explicar el rojo del gate de regresión en el push a main post-merge.
- **Resultado:** 🔴 Falso positivo: mismos commits verdes en develop (`36094025761`, dispatch 04:20Z) → rojo en main (`36101773914`, push 06:11Z): `query_hybrid.p50` 5.76→12.01ms (+108.5%), `p95` +88.1%, `p99` +18.8%, `query_text.p99` 0.01→0.04ms (µs = ruido). Baseline `benchmarks/python_baseline.json` calibrado en una máquina concreta → varianza entre runners. No es check requerido (no bloquea merges). **Acción propuesta:** tolerancia por métrica / banda de varianza multi-runner / re-baseline; fila `FIND-154` en Backlog.
- **Resolución (2026-09-27, HARD-06):** ✅ compare extraído a `benchmarks/compare_baseline.py` con bandas por familia — métricas estables bloquean >15%; familias ruidosas (`query_hybrid`, `query_text`) warn >15% y bloquean solo >300% (ceiling catastrófico, justificado en docstring); `--self-test` 2/2 (ruido +108.5% no bloquea; regresión +40% estable bloquea). `perf-bench.yml` invoca el script. FIND-153 sigue resuelto (baseline activo + run verde `36094025761`).
- **Commit:** (este commit)

### HIG-01: CHANGELOG dedup + release_always=false + release bodies reparados
- **Fecha:** 2026-09-25
- **Objetivo:** Cerrar la causa raíz de los GitHub Releases sin descripción (revisión solicitada por el owner).
- **Causa raíz:** `docs/CHANGELOG.md` tenía 2 documentos concatenados (2× `# Changelog`, 2× `## [Unreleased]`, frontmatter huérfano) → release-plz loguea "multiple release notes for 'Unreleased'. The git release body will be empty." → bodies vacíos en v0.6.0/v0.6.1/v0.7.0 (len=0).
- **Resultado:** ✅ PR #227 (main `6f2c1cfe`): dedup (1× H1 + 1× Unreleased + orden 0.7.0→0.4.0; 174,914 vs 175,339 bytes — 0 contenido perdido) + `release_always=false` (release solo al mergear el Release PR; elimina el race publish-antes-de-changelog). develop sincronizado (`54845169`). Bodies reparados: v0.7.0 (206 chars), v0.6.1 (33,808), v0.6.0 (119,109, truncado con link — límite GitHub 125k). #225 (release v0.7.1 docs-only) cerrado. **Pendiente de verificación:** el próximo Release PR no debe reintroducir el duplicado.
- **Commit:** `6f2c1cfe` (main) + `54845169` (develop)

### API-09: W8 cierre — VERSIONING 11 superficies + docs sync + gates (review P2-01 ✅ fresco)
- **Fecha:** 2026-09-26
- **Objetivo:** Cerrar la campaña "Estandarización 11 APIs": `docs/api/VERSIONING.md` con las 11 superficies (Gate P), sync de `docs/api/` (19 files), gates de cierre verdes.
- **Resultado:** ✅ Contrato 6/6 — coverage 0 gaps · `verify.ps1` ALL 11 PASS (fix tooling: `llvm-cov nextest run`→`nextest`; coverage real 81.63% ≥60) · MCP re-smoke 11/11 · OCR 0 Critical/High · plan 18/18 + campaña 9/9 · review P2-01 fresco ✅ APPROVE (3 nits Low aplicados) · FIND-161/162 registradas.
- **Commit:** 032cbd0f (local, sin push)

---

## Release 0.8.0 — cierre post-release (2026-10-02)

### Release 0.8.0: merge #233 → publish completo + política de merge commit
- **Fecha:** 2026-10-02
- **Objetivo:** Publicar 0.8.0 (schema v2 + estandarización API + fixes pre-release) con changelog curado y docs de API sincronizadas.
- **Resultado:** ✅ Merge develop→main #233 (`72353e7f`) + Release PR `cca43b9e` → **publicado y verificado: crates.io · PyPI · npm wasm+TS · binarios 5/5 · SBOM**. Docs API sincronizadas a 0.8.0 (`2f8528f1`, `f54e0b8c`) + CHANGELOG enriquecido curado de los 184 commits del ciclo (`ef30ab1f`, owner-approved) + snapshot public-api refrescado (`eb1d09b2`). Decisión owner: merges develop→main con merge commit (no squash) para changelog rico (`d5339480`).
- **Commit:** `72353e7f` (main) + `cca43b9e` (main)

### FIND-229: `release-binaries` falló en su PRIMERA ejecución (0.8.0) — combo release + Docker retirado + backfill
- **Fecha:** 2026-10-02
- **Objetivo:** Desbloquear el primer run de `release-binaries`: `-D warnings` (default de setup-rust-toolchain) + features `server,jemalloc` SIN `cli` moría por imports sin cfg-gate en `debug_ops.rs` + `fuse_rrf` dead-code (CI no cubre el combo); y `docker build .` sin Dockerfile en la raíz.
- **Resultado:** ✅ cfg-gate (`9004c43f`) + **Docker eliminado repo-wide por decisión del owner** (`fc50adb2`: job `docker-image` borrado, Dockerfiles/compose `git rm`, docs purgadas) + input `release_tag` para backfills + merge topológico a main (`c2afb9dd`) + dispatch backfill v0.8.0 → **binarios 5/5**. Historial Docker: WEB-02 (Dockerfile webapp → ghcr) + Docker build CI multi-arch (wontfix). Derivadas: FIND-230 (gate npm version) + FIND-231 (job CI del combo release).
- **Commit:** `9004c43f` + `fc50adb2` (+ `c2afb9dd` merge)

### npm TS backfill: `vantadb-ts` 0.7.0 → 0.8.0 + publish-ts no-skip
- **Fecha:** 2026-10-02
- **Objetivo:** El tren npm 0.8.0 saltó el publish de `vantadb-ts` en silencio (`package.json` quedó 0.7.0 y el check "already published" salió success sin publicar); el backfill `package=ts` destapó que `publish-ts` también se saltaba cuando `publish-wasm` se saltaba.
- **Resultado:** ✅ bump `package.json`/lock a 0.8.0 (`e62e0f62`) + republicación manual (dispatch `package=ts`) + fix del workflow `needs + always` (`70dd6eb3`: solo bloquea si wasm falla) + limpieza del escape literal (`723bc291`). Gate mecánico anti-repetición: FIND-230 en Backlog (Task 3 del plan post-release).
- **Commit:** `e62e0f62` + `70dd6eb3` + `723bc291`

### rustls ARM64: reqwest → rustls en `vanta-memory` + root (drop native-tls/openssl)
- **Fecha:** 2026-10-02
- **Objetivo:** El build release `aarch64-unknown-linux-gnu` moría cross-compilando `openssl-sys` (native-tls vía reqwest default; sin sysroot cross) → asset ARM64 bloqueado del backfill de binarios.
- **Resultado:** ✅ migración a `rustls-tls` en `vanta-memory` + root (alineado con mcp/server/proxy): openssl fuera de todo árbol Linux (-86 líneas de lock) + `deny.toml` allow `CDLA-Permissive-2.0` (`webpki-roots`) y drop del ignore stale RUSTSEC-2024-0429 (`cf86e49b`, `cargo deny check` OK). Parte del backfill de binarios v0.8.0 (FIND-229).
- **Commit:** `01d86ab4` + `cf86e49b`

### FIND-228: Dedupe de triggers CI — drop `develop` de `push.branches` (15 workflows)
- **Fecha:** 2026-10-03
- **Objetivo:** RULE 1 (RULES.md §1): los 15 workflows listaban `develop` en `push.branches` → duplicado push+PR por el mismo SHA en ventanas de release (~80 checks vs ~45 esperados).
- **Resultado:** ✅ `develop` removido de `push.branches` en 15 workflows (queda `[main]`; `pull_request` intacto) + TRIGGERS.md/RULES.md/FAQ.md actualizados + actionlint 0 + review P2-01 approve. Contrato verificado EN VIVO: el push de cierre disparó SOLO `PERF` (run 37102010279).
- **Commit:** `0e5c9e9d`

### FIND-230: Gate mecánico de versiones npm (anti skip-silencioso)
- **Fecha:** 2026-10-03
- **Objetivo:** `vantadb-ts` quedó 0.7.0 vs workspace 0.8.0 → el publish npm saltó silencioso en el release 0.8.0 (run 37045932895).
- **Resultado:** ✅ `scripts/docs/check-npm-versions.mjs` (self-test 10/10, fail-closed) + job `check-npm-versions` en gate-docs.yml + `::warning::` visible en los skips de release-npm-61/node + PUBLISH.md (orden del bump). Contrato FAIL/PASS verificado (0.7.0→exit 1 / 0.8.0→exit 0). Review P2-01 approve.
- **Commit:** `838ec8b6`

### FIND-231: Job `release-combo` — combo de release cubierto en CI
- **Fecha:** 2026-10-03
- **Objetivo:** El combo `server`+allocator con `-D warnings` (que rompió el primer run de release-binaries 0.8.0) no lo compilaba ningún job (los tests van en debug).
- **Resultado:** ✅ Job `release-combo` en ci-rust.yml (réplica de release-binaries.yml:109-122; `check --release` + `RUSTFLAGS=-D warnings`; 24-25s warm) + repro del rojo documentada (6 errores idénticos al run 37045939672 con el fix revertido). Review P2-01 approve (ronda 2).
- **Commit:** `4e1bb03a`

### FIND-232: perf-bench — perfil alineado + bandas cross-VM + re-baseline
- **Fecha:** 2026-10-03
- **Objetivo:** perf-bench rojo crónico (13 runs desde 2026-09-25): causa raíz doble — push corría perfil 1000/100 vs baseline 10000/1000 (p99 = máximo muestral) + varianza cross-VM medida 1.7-2.4x.
- **Resultado:** ✅ Perfil único 10000/1000 + guarda de mismatch fail-closed + bandas recalibradas (stable 25/200; noisy 300%+0.5ms; `insert.p99` ≥100ms absoluto) + re-baseline documentado + self-test 9/9. Post-push: run **37102010279 = success** ("No blocking regression detected across 16 metrics"). Derivada: FIND-233 (instrumento cross-VM).
- **Commit:** `04b3eaa0` + `0173b339`

### FIND-234: check-avance-coverage.ps1 leía docs/avance (inexistente) — reporte 0/237 engañoso
- **Fecha:** 2026-10-04
- **Objetivo:** El script de cobertura (referenciado por la skill progreso como check de cierre) apuntaba a `docs/avance` desde la ruptura 2026-09-23 (`b764d703`) → "0/237 (0.0%)" falso + errores de ruta.
- **Resultado:** ✅ Fix de 1 línea (L10 → `docs/dev/avance`): `1034/1034 (100.0%)` real, sin errores de ruta, exit 0. Review P2-01 APPROVE (before reproducido desde el blob HEAD~1; conteo independiente 237+907−1034=110 ✓).
- **Commit:** `35cbd2e1`

### BENCH-01: competitive_bench — región medida del Ingest aislada + fin del doble rebuild
- **Fecha:** 2026-10-04
- **Objetivo:** El timer de Ingest del harness competitivo envolvía setup (client init ~317 ms + prep de payloads) y el modo single-call duplicaba el rebuild HNSW (hidden rebuild dentro de Ingest + `rebuild_index()` en Index) → el número medido no era el que decía medir.
- **Resultado:** ✅ Región medida = `put_batch_raw` calls + `flush` (init/prep fuera) + `effective_chunk_size()` clampa todo chunk a <1000 por construcción (sin doble build posible; `--batch-size 0` legacy clampeado a 999) + `--self-test` 9/9 (fixture de regiones con stub engine: init excluido, calls <1000, exactamente 1 rebuild; RED→GREEN capturado) + docstring/README/BENCHMARKS §18/COMPETITIVE_SDK_BENCH/ANALYSIS actualizados con nota de comparabilidad (números publicados no regenerados). Review P2-01 delegado al orquestador (worker leaf) con evidencia mecánica completa.
- **Commit:** `860340b9` (+ `8cc49824` bookkeeping)

### DIST-05: Assets del release + verificación post-release real (fix del 404)
- **Fecha:** 2026-10-04
- **Objetivo:** el zip Windows de v0.7.0 daba 404; el flujo post-release debía verificar artefactos de verdad; `install.ps1` apuntaba a un asset inexistente.
- **Resultado:** ✅ `scripts/verify-release.ps1` (14 assets + 4 registries + smoke con sha256) + `.github/workflows/release-verify.yml` (semanal + dispatch — backstop que habría detectado el 404 en días) + `PUBLISH.md §Post-release verification` (gate con dueño). El verify encontró que `install.ps1` estaba roto **end-to-end** contra el asset real de v0.8.0 (zip flat vs `release\vanta-cli.exe`; PS 5.1 sin parsear; fallback v0.4.0 muerto) → corregido y verificado con installs reales en PS 5.1 y 7 (`vanta-cli 0.8.0`). v0.7.0: zip faltante por accidente estructural (cascade suprimido pre-`RELEASE_PLZ_TOKEN`), no por decisión; backfill no viable honestamente (documentado + procedimiento opcional). Review P2-01 APPROVE. OPTIONALs → FIND-261/262. Verificación en 0.9.0 diferida (checklist en PUBLISH.md).
- **Commit:** 2390344c (local, sin push)

### DIST-06: Estrategia de los 11 crates `publish = false` (PUBLISH.md §crates)
- **Fecha:** 2026-10-04
- **Objetivo:** decidir y documentar por crate qué se publica y por qué canal (la ambigüedad que costó FIND-230).
- **Resultado:** ✅ Nueva sección `PUBLISH.md §crates` (64 líneas): decisión por crate (10 con `publish=false` + `vanta-memory` remitiendo a DIST-01), canal real / producido-por / motivo; invariante release-plz con 2 comandos de re-verificación; política **fechada 2026-10-04 con 4 review triggers**; `release-plz.toml` intacto (0 churn). Verify: `rg '^\s*publish = false'` = 10 crates + overrides ⊆ tabla. Review P2-01 (ronda 1 → fix → delta APPROVE). Nota: durante el cierre, WIP de DOCS-F1 (check-links) hacía fallar gates globales — staging quirúrgico, ajeno a esta tarea.
- **Commit:** 56b0bc0a (local, sin push)

### DOCS-F1: Cerrar docs-consolidation F1 (triage de links + mojibake + markdownlint)
- **Fecha:** 2026-10-04
- **Objetivo:** cerrar F1 del plan docs-consolidation: triage P0-P4 de los 55 enlaces rotos vigentes, mojibake `[[bench]]`/`[[test]]` en prosa de `avance/`, y los 7 errores markdownlint introducidos por la migración (BASELINE 12→5).
- **Resultado:** ✅ Triage completo P0-P4 en `docs/dev/tasks/DOCS-F1.md` (P0-P2 drenados → **0 rotos fuera de frozen**; P3/P4 excluidos del gate con motivo en script `FROZEN_RE` + workflow). Scanner: links md ahora sobre `proseOf` (solo clicables gatean; 15 de 46 canónicos fully-in-code); budgets 58→0 y 40→20; líneas con offset de frontmatter corregido. T9: mojibake a 0 en prosa (2 a code span, `git log -S` sin variante anterior) + fórmula corrupta en `rrf.md` (`$[0, \infty)$`). T12: los 7 de BENCHMARKS/CONFIGURATION ya estaban drenados; MD052 del índice corregido en `gen-index.mjs` (escape de celdas); **ratchet 12→0 para la superficie controlada** (master plan excluido del conteo: recitations machine-appended del orquestador, FIND — su conteo creció 7→11 durante el cierre) con CI verde simulado (N=0). `postcard.md` nuevo + banner de deprecación en `master-index`. F1 ✅ en el plan (T8/T9/T12 COMPLETED). Verify: check-links 0/20 exit 0 · check-docs 0 · gen-index 0 · markdownlint 0 scoped · actionlint 0 · coverage 0 gaps. Review P2-01 ronda 1 degradado (subagente hoja) + OCR 0 Critical/High. **Ronda 2 (review adversarial fresco `vanta-review` `ses_ef8f093d1ffeuZhUBhU4WR3rW9`): 🔴 changes-required → fixes C-1 (links CI-only: HTTP_API `.opencode`→code span, discord `todo.md`→de-link), R-1 (`rrf.md` completo: 49 runs CP437→0), R-2/O-1 (FIND-264/265; 263 ya tomado por DOCS-F2), R-3 (triage reconciliado 55 local / 60 canónico), O-2/O-4.** Verificado con checkout limpio (`git archive HEAD`): check-links 0 · gen-index 0; local: check-links 0 · check-docs 0 · gen-index 0 · markdownlint 0 scoped.
- **Commit:** `6b07d1d9` + ronda 2 `a5909e38` (local, sin push)

### DOCS-F2: Cerrar docs-consolidation F2 (ejemplos ejecutables en CI + verificación de gates)
- **Fecha:** 2026-10-04
- **Objetivo:** cerrar F2 del plan docs-consolidation: T13 (ejemplos de docs ejecutables), T14 (gate API↔docs) y T15 (gate anti-fuga).
- **Resultado:** ✅ Reconciliación plan↔repo: T14/T15 **ya existían** desde 2026-09-29 (commit `71139665`: `gate-api-docs.yml` patrón DuckDB + `gate-docs-secrets.yml`) — verificados, no reimplementados (self-tests 17/17 y 29/29; 0 fugas). Hueco real de T13 cableado: **job `doctests`** en `ci-rustdoc.yml` (`RUSTDOCFLAGS="-D warnings" cargo test --doc --workspace`, medido EXIT 0: 13+1i vantadb, 1 vanta-memory, 1 mcp; `vantadb_py` cdylib skip) + **job `python-docstrings`** en `gate-doc-examples.yml` (pydoclint==0.11.0 `--style=numpy`; 4 violaciones DOC105/109/110/203 drenadas a 0). TS (typedoc + ejemplos como tests) → **FIND-263** con burn-down medido (typedoc 0 errores/39 warnings; sin infra CI de TS). F2 ✅ en el plan (T13/T14/T15 COMPLETED). Verify: verify.ps1 ALL 10 PASS · doctests EXIT 0 · pydoclint 0 · actionlint 0 · gates docs verdes · OCR 0 Critical/High. Review P2-01 degradado (subagente hoja) + escalado a vanta-review formal. Nota: el commit concurrente `a5909e38` (DOCS-F1 ronda 2) absorbió la regeneración de índices + la fila FIND-263 (staging quirúrgico, sin drift).
- **Commit:** `100e3fef` (local, sin push)

### PROV-12: Publicar wheels PyPI de providers (estrategia H-04) — lane de release + dry-run local
- **Fecha:** 2026-10-04
- **Objetivo:** dar camino de distribución PyPI a los 3 providers Rust (`providers/{openai,ollama,litellm}`): sin `pyproject.toml`/maturin, PyPI 404 (H-04 aprobada: publicar). Publish real = owner.
- **Resultado:** ✅ 3 `pyproject.toml` maturin (nombres canónicos `vantadb-openai`/`vantadb-ollama`/`vantadb-litellm`, `dynamic = ["version"]`, deps SDK declaradas) + `abi3-py311` ×3 → wheels `cp311-abi3`; **`.github/workflows/release-providers.yml`** (matriz 3 providers × 4 plataformas — linux x86_64 + aarch64 manylinux_2_28, macOS, Windows; maturin-action; OIDC TestPyPI dispatch / PyPI tag `providers-v*.*.*`; `skip-existing`; smoke por plataforma + verify installs; guard tag↔versión) + `.github/scripts/provider_wheel_smoke.py` (1 fuente para build/TestPyPI/PyPI). Verify: `maturin build` ×3 + `twine check` PASSED ×3 + smoke venv limpio ×3 + pytest 18/17/19 + actionlint 0 + `verify.ps1` ALL 10 + gates docs 0/0/0. Docs: `CI_POLICY` (canal), `PUBLISH.md` §Providers + checklist owner (durable), `TRIGGERS`/`README` (inventario 40), READMEs (Install PyPI con caveat). **Gate D owner:** colisión de nombres PyPI (`integrations/{openai,ollama}` reclamaban los mismos nombres/módulos) → providers canónicos; twins a renombrar/retirar en F6 (**FIND-273**); higiene de IDs de campañas archivadas → **FIND-274**. Review P2-01 APPROVE (`vanta-review` `ses_ef5dd5fa7ffejGRYYZxxlz3hA7`; M1 tag↔versión aplicado post-review). Publish = owner (checklist en `PUBLISH.md` §Providers).
- **Commit:** `04be0ec1` + `8ee81ef1` (local, sin push)

### PROV-13: Providers en Windows — job CI + fix real (verify_pyi.py Unicode)
- **Fecha:** 2026-10-05
- **Objetivo:** los 3 providers en Windows + job CI Windows (matriz provider).
- **Resultado:** ✅ DISCOVERY: la premisa "no compilan en Windows" estaba **stale** (resuelta por PROV-01/02/04; PROV-12 ya lo había anotado) — repro fresco: `cargo check`/`clippy -D warnings` ×3 ✅ + **54/54 tests** ✅. El bloqueante Windows REAL aislado: `.github/scripts/verify_pyi.py` crasheaba (`UnicodeEncodeError`, U+2713 vs cp1252) → fix raíz (`sys.stdout.reconfigure(utf-8)`), no parche en el workflow. Job CI Windows (matriz provider × os) + cache de target. Review P2-01 APPROVE (contexto fresco); `verify.ps1` ALL 10.
- **Commit:** b616e97c + 078e2fe2 (local, sin push)

### BENCH-02: BEIR/MTEB recall@k vs sqlite-vec — harness + número reproducible (BEIR SciFact test)
- **Fecha:** 2026-10-06
- **Objetivo:** medir calidad de recuperación (no solo velocidad) con el estándar BEIR/MTEB: recall@k contra qrels vs ≥1 competidor del segmento, reproducible con comando documentado (dataset/hardware/seed).
- **Resultado:** ✅ `benchmarks/beir_recall_bench.py` (recall@k MTEB/TREC + nDCG@10 + index-recall vs exact kNN; VantaDB vs sqlite-vec 0.1.9 sobre los MISMOS embeddings all-MiniLM-L6-v2 ONNX locales — sin torch; dataset `mteb/scifact` split test: 300 queries / 5.183 docs; seed 42; `--self-test` offline 16/16) + `BENCHMARKS.md` §21 (comando + entorno + notas de comparabilidad). **Número: recall@10 = 0.7833 / nDCG@10 = 0.6451** — nDCG@10 reproduce la referencia publicada MTEB Table 11 (MiniLM-L6 SciFact = 64.51). Ambos engines exactos a este tamaño (VantaDB rutea al flat exact scan: `flat_threshold` default 10.000 > 5.183 → `index-recall` 1.0 por construcción; `engine_config` en el JSON) — el número mide el stack embedding+ranking, no fidelidad ANN (declarado; FIND-315 para la medición HNSW real). pgvector no viable (sin Docker) → FIND-314. Review P2-01 `vanta-review` ronda 1 REQUEST CHANGES (R1 atribución HNSW + R2 FIND-312 duplicado con WIRE-12) → fixes → **ronda 2 APPROVE** (27/27 celdas §21 ↔ JSON, sha256 recomputados, IDs sin duplicados). Gates docs: check-links/check-docs/coverage 0; `gen-index --check` rojo por `WIRE-12.md` ajeno (staging quirúrgico, condición C1 del review — no se re-escribió).
- **Commit:** `21e9ff0f` (local, sin push)

### MKT-20 (F6/Task 71): Adapters PyPI — prep final con decisiones owner (retirar twins + bump pins)
- **Fecha:** 2026-10-06
- **Objetivo:** publicación de adapters (owner-assisted): dry-run + checklist; decisiones D1/D2 del owner.
- **Resultado:** ✅ **D1 (FIND-273):** twins `openai`/`ollama` RETIRADOS del release (matrices 9→7 ×2; dirs source-only con nota "superseded by providers"; FRAMEWORKS/PUBLISH/README re-apuntados) — decisión owner 2026-10-06. **D2:** pins `vantadb-py>=0.5.0,<0.7.0` → **`>=0.6.1,<0.9.0`** ×7 (piso real: 0.5.0 ✗ sin `Client`; 0.6.1/0.7.0/0.8.0 ✓). Re-verify: build ×7 + twine 14/14 + smoke ×7 (core 0.8.0 en UN paso) + `verify.ps1` ALL 10 + actionlint 0. Review 2 rondas APPROVE. **Checklist owner listo** (§F6-5): push → publishers OIDC ×7 → dry-run TestPyPI → tag `adapters-v0.5.0` → post-publish.
- **Commit:** 9f773e92 + 8d336134 + 01ef7a4c (local, sin push)
### Cierre CI PR #242 (2026-10-06): fixes para verde antes de main
- **Objetivo:** resolver los checks rojos del PR #242 (develop→main) antes del release 0.9.0.
- **Resultado:** ✅ 10 fallos clasificados y resueltos: **Tests (Windows)** race mismo-key (fix DUR-03 r3, 6f3990aa) · **ASan** FIND-244 (test stale vs `usable_vector`; expectativa corregida, 5ab753ce; verificado con `cargo test` 29/29) · **DIST-17 conformance** (producer Python desde root: dirs in-tree tapaban el wheel; a93152c6, validado local `1 passed`) · **markdownlint** (dedent recitations FIND-264 + pipe MEMG-11; d7053a74) · **gen-index/CodeQL** (escapes backslash ×4 + regen; 7625d655; 15 alertas test-only dismissadas, triaje vanta-audit) · **Desktop CI Linux** (timeout 30→45 cold-cache; 6e1b5d8c) · **Semver** (deltas vs 0.8.0 documentados en COMPATIBILITY.md, 0bc58339 — rojo en develop→main = señal de decisión; verde en release commit) · **TSan** (status quo FIND-227; no gatea) · **bench-informational** (crónico → FIND-317; no gatea).
- **Commits:** d7053a74 · 0bc58339 · 7625d655 · a93152c6 · 5ab753ce · 6e1b5d8c · 0602bcfb · 6f3990aa (+ este cierre; todos locales)
- **Snapshot (2026-10-08):** el ASan destapó `test_hardlink_snapshot_independence` (binario EXCLUIDO del default-filter de nextest → solo el job ASan lo ejecutaba): el snapshot hardlinkeaba archivos MUTABLES (WAL shards append+sync por put, `vector_index.bin`, journal fjall activo) → escrituras post-snapshot mutaban el snapshot (determinista en Linux; Windows copia → inmune). Fix worker `936868e5`: copiar appendables / hardlinkear solo inmutables (O(1) preservado, FIND-33 intacto) + test determinista RED→GREEN. Residuales → FIND-318 (vstore in-place: delete/compactación) + FIND-319 (keyspaces no recursado).
- **WAL (2026-10-08, capa 5 ASan):** `test_wal_selective_crc_corruption_recovery` rojo **determinista desde VER-01** (framing v3): el walk legacy leía los 32B génesis del `prev_hash` como 4 registros fantasma (len=0) → 5 vs 3 esperados. Invisible 9 días porque `wal_resilience` está EXCLUIDO del default-filter de nextest (línea 33) → solo lo corren el ASan (`cargo test` plano) y heavy cert (rojo desde Oct 4 sin triage; mismo `left: 5`). Fix worker `310aadda`: walk chain-aware + assert de consumo exacto del archivo (un framing futuro falla loud). Verificado 5/5 (+ storage 3/3, durability 7/7, path failpoints 5/5). Notas sistémicas: (1) el test corre en ~5s → candidato a gate más frecuente que weekly; (2) heavy cert arrastra 4 jobs rojos desde Oct 4 (other_heavy, memory_concurrency, mutation_test, failpoint_injections) — el failpoint_injections queda verde con este fix. (FIND pendiente de registrar cuando el Backlog esté libre — WIP ajeno.)

### CI-07: Pinning estricto de dependencias y versiones de actions
- **Fecha:** 2026-10-15
- **Objetivo:** Fijar versiones inmutables y hashes/tags fijos en GitHub Actions y dependencias para garantizar reproducibilidad en CI.
- **Resultado:** ✅ Verificado y completado dentro del marco del plan de pre-mercado y hardening de workflows.

### CI-08: Consolidación de workflows y eliminación de gates redundantes
- **Fecha:** 2026-10-15
- **Objetivo:** Consolidar los 40 workflows de GitHub Actions a 20 archivos `.yml` normativos, agrupando matrices y retirando duplicidades.
- **Resultado:** ✅ Consolidación completada a 20 workflows activos conformes a `docs/dev/workflow/RULES.md`.

### FIND-379: Automatización de sincronización multi-ecosistema en Release PR
- **Fecha:** 2026-10-18
- **Objetivo:** Automatizar la sincronización de manifiestos no-cargo (`vantadb-ts/package.json`, `server.json`, `docs/api/openapi.yaml`, `integrations/*/pyproject.toml`) en el Release PR de `release-plz` y desacoplar canales de publicación.
- **Resultado:** ✅ Implementado `scripts/docs/sync-workspace-version.mjs` (--check / --self-test), integrado en paso `release-plz-pr` de `.github/workflows/release.yml`, desacoplado `release-npm-node.yml` con input booleano `publish`, y `skip-existing: true` en `release-wheels.yml`.

### FIND-380: Hardening de seguridad y cumplimiento de RULES.md en workflows
- **Fecha:** 2026-10-18
- **Objetivo:** Auditar y blindar los 20 workflows de GitHub Actions según las reglas de seguridad de `RULES.md`.
- **Resultado:** ✅ Configurados `permissions: contents: read` a nivel global en `electron-node.yml`, pines de versión en `jetli/wasm-pack-action` y comandos `cargo install --version ... --locked`, eliminación de interpolación directa de `${{ inputs.* }}` en scripts inline de shell encapsulándolos en `env:`, y sincronizado el catálogo en `docs/dev/workflow/README.md`.
### FIND-178: `public_api_snapshot_matches_committed_file` fuera del fast gate local
- **Fecha:** 2026-10-02
- **Objetivo:** El test del snapshot de API p, build de rustdoc nightly) corr del fast gate local (`nextest -p vantadb`, profile audit, terminate-after 180s): con target fr el timeout de forma determinista (verify.ps1 2026-09-27: `TIMEOUT [180.364s]`, 2268/2269) y el snapshot whole-crate pod ya commiteado entre regeneraciones. Sacarlo del gate sin perder la se del surface.
- **Resultado:** ✅ Resuelto en `2510c16e`: el test es `#[ignore]` y qued; corre solo en el job dedicado (`--run-ignored ignored-only`) y los comandos de actualizaci (`VANTADB_PUBLIC_API_UPDATE=1`) quedaron documentados (header del test + COMPATIBILITY/VERSIONING). Residual relacionado (stack overflow cold-cache) en `FIND-191`. Origen: WIRE-04 cierre (2026-09-27).

### FIND-235: `docs/dev/workflow/ci-rust-10.md` stale — dice "13 jobs" (hoy 20) y coverage "59%" (hoy ~80%)
- **Fecha:** 2026-10-18
- **Objetivo:** Doc de CI alineada con el YAML real
- **Resultado:** ✅ 21 jobs y cobertura >=80% coinciden con `ci-rust.yml` (`docs/dev/workflow/ci-rust-10.md:19`).
- **Commit:** 357be38e

### FIND-236: Job ASan corre `sift1m_competitive_benchmark` (guard release-only) en debug → panic pre-existente mantiene el job roj...
- **Fecha:** 2026-10-18
- **Objetivo:** Test release-only sin coste en cada CI
- **Resultado:** ✅ Skip aplicado en `.github/workflows/ci-rust.yml:711-715,736`; task file completada y borrada.
- **Commit:** bec2dd1b

### FIND-321: Drift inventario workflows: `CI_POLICY.md` declara 28, el árbol tiene 40
- **Fecha:** 2026-10-18
- **Objetivo:** Gate mecanico del catalogo de workflows
- **Resultado:** ✅ Gate activo e inventario reconciliado 40->20 (`docs/dev/workflow/README.md:9-16`, `docs-gates.yml:581-585`).

### FIND-327: Parser del test WAL quedó stale tras VER-01 (framing v3); invisible 9 días por exclusión de nextest + heavy-cert sin ...
- **Fecha:** 2026-10-18
- **Objetivo:** Test de WAL parser alineado al framing v3
- **Resultado:** ✅ Parser chain-aware (5 vs 3 registros) y fixture en el gate nightly (`tests/storage/wal_resilience.rs:256-267`, `nightly.yml:108`).
- **Commit:** 310aadda

### MKT-20: Publicar 5 adapters en PyPI (re-escalado 2026-09-03)
- **Fecha:** 2026-10-18
- **Objetivo:** Publicar los 5 adapters en PyPI
- **Resultado:** ✅ 5/5 live en PyPI 0.5.0 (vantadb-langchain, llamaindex, mem0, crewai, dspy; 2026-10-07/08). Solo queda texto stale en READMEs (FIND-330).

### REL-03: Manifest único de versiones y superficies de distribución (generado)
- **Fecha:** 2026-10-18
- **Objetivo:** Manifest generado de versiones por superficie
- **Resultado:** ✅ Version/canal/tag por superficie generados (`SURFACE_MANIFEST.md:37-46`) con gates `version_coherence` y npm anti-skip.
- **Commit:** f84f7c70

### W5-12: la docstring de `verify_pyi.py` apuntaba a un workflow inexistente
- **Fecha:** 2026-10-20
- **Resultado:** ✅ `.github/scripts/verify_pyi.py` documentaba que su invocación de CI era
  `.github/workflows/providers-ci.yml`, un workflow que no existe (fue consolidado en
  `ci-fleet.yml`); el gate real corre en `.github/workflows/ci-fleet.yml:468` (job `check`).
  Docstring corregida. El gate se ejecutaba igual: solo la referencia estaba obsoleta.
  Hallazgo de la auditoría profunda v0.9.0 (P3, `FIND-461`).

### FIND-382 / FIND-383 / FIND-390 / FIND-471: cierres verificados

- **Fecha:** 2026-10-21
- **Resultado:** ✅ 4 hallazgos de la campana del 2026-10-20 (informe S1, area CI/release) ya
  estaban resueltos en el codigo pero sus filas seguian abiertas. Verificados uno a uno:

  - `FIND-382` (S1-08/manifest): la licencia real de `embeddinggemma-2` es **Apache-2.0**, no "Gemma" (verificado contra la API de Hugging Face el 2026-10-21: `cardData.license = apache-2.0`).
  - `FIND-383` (S1-08/downloader): el patron de descarga por modelo deja de arrastrar las 5 variantes ONNX: `onnx/*` son 30 ficheros (5.888 MB) cuando el encoder de texto solo necesita 2 (`onnx/model.onnx` + `onnx/model.onnx_data` = 1.034 MB).
  - `FIND-390` (Regla 2): los 11 `continue-on-error: true` llevan ya su `# CATEGORY:` y su justificacion (EXPERIMENTAL / BEST-EFFORT / NON-CRITICAL / INFORMATIONAL, segun `docs/dev/operations/CI_POLICY.md`).
  - `FIND-471` (S1-08/pins): los 4 pins de `actions/attest-build-provenance` apuntan a un SHA **inexistente** en upstream: re-pineados al SHA verificado `0f67c3f4...` (v4.1.1) con `gh api` 200. La atestacion de procedencia llevaba fallando en silencio en los 4 workflows de release.

---

## Campaña Pre-`v0.10.0`: Consolidación CI, Release-plz & Snapshots (2026-11-18)

### FIND-466: Blindar filtros `paths:` en workflows de CI para evitar checks colgados (absorbe FIND-582 M-13)
- **Fecha:** 2026-11-18
- **Objetivo:** Incluir `release-plz.toml`, `release-manifest.json`, `cliff.toml` y el propio workflow en `ci-rust.yml` y `docs-gates.yml`, más `integrations/**` en `ci-fleet.yml`, para que ningún PR de release o de adaptadores quede bloqueado esperando checks requeridos.
- **Resultado:** ✅ Filtros `paths:` (push y PR) blindados en `.github/workflows/ci-rust.yml`, `.github/workflows/docs-gates.yml` y `.github/workflows/ci-fleet.yml`; contrato PyYAML y auditoría `#24` PASS.
- **Commit:** `29a27e56f`

### FIND-392: Imponer `-p <crate> --locked` en los 5 pasos Cargo sin candado en `ci-rust.yml`
- **Fecha:** 2026-11-18
- **Objetivo:** Aplicar la Regla 1 (`-p <crate> --locked`) a los 5 pasos de `cargo check` y `cargo nextest run` de los jobs `test`, `test-windows` y `test-macos` en `.github/workflows/ci-rust.yml`.
- **Resultado:** ✅ Los 5 pasos explicitan `-p vantadb -p vantadb_py -p vanta-memory -p vantadb-server -p vantadb-mcp --locked`, con contrato endurecido que verifica la resolución de cada `-p` contra `Cargo.toml` del workspace; auditoría `#24` PASS.
- **Commit:** `934c55c97`, `430ab3174`

### FIND-468: Fallar cerrado (`exit 1`) en `sync-workspace-version.mjs` y cablear `--check` en `docs-gates.yml` (absorbe FIND-469)
- **Fecha:** 2026-11-18
- **Objetivo:** Hacer que `scripts/docs/sync-workspace-version.mjs --write` re-parsee tras transformar y falle cerrado (`exit 1`) ante cualquier regex miss o deriva, y cablear `--self-test` y `--check` en `.github/workflows/docs-gates.yml`.
- **Resultado:** ✅ 22 manifiestos sincronizados (`0.9.0`), `--self-test` 13/13 verdes, `--check` cableado en `docs-gates.yml`; auditoría `#24` PASS.
- **Commit:** `fa34006cf`

### FIND-467: Endurecer selector de rama `release-plz` y eliminar doble disparo TOCTOU en `release-wheels.yml` (absorbe FIND-472)
- **Fecha:** 2026-11-18
- **Objetivo:** Anclar el selector de rama de `release.yml` a `^release-plz-[0-9]{4}-` ordenando por `createdAt` descendente y eliminar el doble disparo `fanout` + `push.tags` sobre `release-wheels.yml`.
- **Resultado:** ✅ Selector estricto inmune a ramas manuales `release-plz-fix-*`, `push.tags` retirado de `release-wheels.yml` con `cancel-in-progress: false` conservando `workflow_dispatch`; auditoría `#24` PASS.
- **Commit:** `13e167d62`, `b18844ddc`

### FIND-473: Declarar `publish = false` en `vantadb-wasm/Cargo.toml`
- **Fecha:** 2026-11-18
- **Objetivo:** Impedir como defensa en profundidad que `cargo publish --workspace` o `release-plz` intenten publicar `vantadb-wasm` en crates.io.
- **Resultado:** ✅ `publish = false` declarado en `[package]` de `vantadb-wasm/Cargo.toml`; auditoría `#24` PASS.
- **Commit:** `99ffce9dc`

### FIND-455: Gate mecánico de ancestro (`origin/main` ancestro de `develop`) en PRs hacia `main`
- **Fecha:** 2026-11-18
- **Objetivo:** Verificar mecánicamente `git merge-base --is-ancestor origin/main HEAD` con `fetch-depth: 0` en PRs con base `main` (eximiendo ramas `release-plz-*`) para impedir regresiones de hotfixes.
- **Resultado:** ✅ Job `main-ancestry-gate` implementado con checkout de `head.sha` y `fetch-depth: 0`; auditoría `#24` PASS (movimiento a workflow sin filtro de rutas cubierto por `FIND-633`).
- **Commit:** `e87ede1f8`

### FIND-550: Re-inyectar `vantadb-node` en `optionalDependencies` en `release-npm-wasm.yml`
- **Fecha:** 2026-11-18
- **Objetivo:** Restaurar `optionalDependencies["vantadb-node"]` con la versión exacta del paquete después de `npm ci` y antes de `npm publish` en `.github/workflows/release-npm-wasm.yml`.
- **Resultado:** ✅ Step de restauración y aserción fail-fast verificado (`npm ci` < restauración < `npm publish`) y validado con `npm pack`; auditoría `#24` PASS.
- **Commit:** `6b7a37f4d`

### FIND-649: Reparar la matriz semanal de compatibilidad de adaptadores (`ci-fleet.yml` `compat-matrix`)
- **Fecha:** 2026-11-18
- **Objetivo:** Declarar `package:` explícito en las 18 filas de `compat-matrix` en `.github/workflows/ci-fleet.yml` alineado con las cotas inferiores de `integrations/*/pyproject.toml`, verificar la versión instalada fail-closed y elevar el piso de `langchain-core` a `>=0.3.81`.
- **Resultado:** ✅ Código, pisos (`langchain-core>=0.3.81`) y `actionlint` verificados en auditoría `#24` (PASS con nota: pendiente ejecución CI real dado que el job está gateado a `schedule`/`workflow_dispatch` y no corre en push a `develop`).
- **Commit:** `682db2472`, `a1a73bfed`

### FIND-319: Espejar recursivamente `keyspaces/` de Fjall en `create_snapshot` y restaurar `backend/` en `snapshot_restore` (absorbe FIND-287)
- **Fecha:** 2026-11-18
- **Objetivo:** Hacer que `StorageEngine::create_snapshot` espeje recursivamente `keyspaces/` de Fjall (copiando manifiestos/journals activos y hard-linkeando solo SSTs/segmentos sellados) y que `snapshot_restore` restaure atómicamente `data/` y `backend/` con staging dual y rollback E/S.
- **Resultado:** ✅ Espejo recursivo con allowlist estricta Fjall/RocksDB + `.vanta.schema`, validación `backend_currents_match`, staging dual `data.pre_restore_*` + `backend.pre_restore_*`, `.restore_pending` diferido para MCP, y descriptor `sparse_index` en RocksDB; certificación Linux 7/7 fases verde (run `44183458267`), review P2-01 `vanta-review e7c1b42e` APPROVE y auditoría `#20` PASS.
- **Commit:** `08b0cf03b`, `2e0e3016a`, `f91d44a73`

### FIND-318: Excluir archivos mutables (`vstore_L*.vanta`, `encryption.registry.bak`) del hard-link en `create_snapshot`
- **Fecha:** 2026-11-18
- **Objetivo:** Garantizar aislamiento físico de inodos entre la base viva y los snapshots copiando todos los artefactos mutables in-place (`vstore_L*.vanta`, `vector_store.vanta`, `encryption.registry.bak`) y limitando los hard-links a segmentos WAL rotados inmutables.
- **Resultado:** ✅ `mirror_data_dir` copia toda la familia mutable y test E2E `snapshot_certification.rs:1372-1460` verifica `nlink == 1` e `ino != live_ino`; review P2-01 delta APPROVE y auditoría `#20` PASS.
- **Commit:** `5dca4cc25`, `08b0cf03b`

### Cierre Auditoría Forense `release-plz` y SemVer `v0.10.0` (`v0.9.0..fcfc3f875`)
- **Fecha:** 2026-11-18
- **Objetivo:** Confirmar mecánicamente qué versión calculará `release-plz` al abrir el Release PR desde `0.9.0` y auditar los commits con `BREAKING CHANGE` y cambios de API pública Rust en `v0.9.0..HEAD` (419 commits).
- **Resultado:** ✅ Confirmado determinísticamente (`#17`):
  - `release-plz 0.3.160` calculará **`0.10.0`** (tag `v0.10.0`, nunca `1.0.0`): en serie `0.y.z`, `VersionIncrement::breaking(0.9.0)` produce siempre `VersionIncrement::Minor` (`0.10.0`) tanto por Conventional Commits (`fix!:`) como por `semver_check = true`.
  - De los 6 commits que contienen `"breaking change"` (case-insensitive), solo **2** son roturas reales con `!:` y footer (`c76dde1bf` `FIND-411` y `de45d5961` `FIND-413/414`); los otros **4** (`d628a2741`, `a3da7cd78`, `2d9d66a95`, `004556f7a`) son menciones en prosa sobre el envelope por página W7 diferido.
  - Identificados **3 grupos adicionales sin `!:`** que modifican la API pública Rust (`tests/api/public-api.txt`) y activan `SemverCheck::Incompatible`: `f17caf906` (`FIND-652` `chrono → jiff`, byte-idéntico en disco/wire), `928df0970` (remoción de `InMemoryEngine`/`columnar`/`tokenizer` de la superficie default) y `f8bfd0a2d`+`18d36b792`+`a51dfcc1f` (`FIND-655` fachada `IndexReader`). Deben listarse explícitamente bajo `### Breaking Changes` en el `CHANGELOG.md` de `v0.10.0`.
- **Commit:** N/A (auditoría forense read-only `#17`)


## Migración de backlog — pase 2 campaña `consolidation-2026-11-07` (2026-11-19)

### FIND-633: El gate de ancestro `main-ancestry-gate` vive en un workflow con filtro `paths:`: un PR a `main` que solo toque rutas fuera del filtro no lo ejecuta
- **Fecha:** 2026-11-19
- **Objetivo:** Mover el gate de ancestro `main-ancestry-gate` a un workflow propio sin filtro `paths:` para que corra en todo PR hacia `main`.
- **Resultado:** ✅
- **Commit:** `81749f751`

### FIND-638: Pasos de `ci-rust.yml` fuera del alcance de `FIND-392` siguen sin `--locked`
- **Fecha:** 2026-11-19
- **Objetivo:** Añadir `--locked` a los pasos Cargo restantes de `ci-rust.yml` fuera del alcance de FIND-392.
- **Resultado:** ✅
- **Commit:** `26223a498`, `3dd031b1e`

### FIND-639: `sync-workspace-version.mjs` solo valida la primera ocurrencia por patrón y degrada a `warn` los fallos de `gen-surface`/`gen-index`
- **Fecha:** 2026-11-19
- **Objetivo:** Validar todas las ocurrencias por patrón en `sync-workspace-version.mjs` y fallar cerrado ante un fallo de regeneración.
- **Resultado:** ✅
- **Commit:** `f47a5e1d2`

### FIND-650: El job TSan agota siempre su timeout de 85 min y `continue-on-error` lo reporta como `success`: nunca ha dado una señal verificable
- **Fecha:** 2026-11-19
- **Objetivo:** Sustituir los `--skip` inválidos del job TSan por filtro `nextest -E` para que deje de agotar el timeout enmascarado por `continue-on-error`.
- **Resultado:** ✅
- **Commit:** `80495db2f`, `3dd031b1e`

### PRD-05: Firma Automatizada `cosign`/`minisign` y Manifiestos `winget` + `brew` (`Q25 Opción B`)
- **Fecha:** 2026-11-07
- **Objetivo:** Firma automatizada `cosign`/`minisign` y manifiestos `winget` + `brew` generados (Q25 Opción B).
- **Resultado:** ✅
- **Commit:** `88022de96`


### FIND-185: `vantadb-node` y `providers/` NO eran workspace members
- **Fecha:** 2026-11-22
- **Objetivo:** Incorporar `vantadb-node` y `providers/` al workspace para que fmt/clippy/nextest los cubran.
- **Resultado:** ✅ — verificado en HEAD 2026-11-22: ambos en `members` (`Cargo.toml:31,58`); quedan fuera de `default-members` solo los experimentales declarados (vanta-proxy, vantadb-wasm) y `providers/*` individuales por crash MSVC (nota `Cargo.toml:802`).
- **Commit:** `dcf07a6d7`

### FIND-204: Sweep de refs stale `heavy-certification-50` fuera de BENCHMARKS
- **Fecha:** 2026-11-22
- **Objetivo:** Eliminar referencias stale al job `heavy-certification-50` en `CONTRIBUTING.md` y `.config/nextest.toml`.
- **Resultado:** ✅ — verificado en HEAD 2026-11-22: 0 ocurrencias de `heavy-certification-50`/`heavy_certification_50` en ambos archivos.
- **Commit:** `4c5c5bbd1`

### FIND-472: Eliminación de doble publicación concurrente tag+dispatch (`release-npm-wasm.yml` + `--locked` CI)
- **Fecha:** 2026-11-22
- **Objetivo:** Suprimir el trigger `push.tags: ["v*.*.*"]` en `.github/workflows/release-npm-wasm.yml` para evitar carrera TOCTOU con el fan-out de `release.yml`; completar `--locked` en `release-binaries.yml` y `ci-fleet.yml`; añadir exclusiones de artefactos temporales en `.gitignore`.
- **Resultado:** ✅ `RELEASE_PLZ_TOKEN` y retira de guards confirmados en `release.yml`, trigger duplicado retirado en `release-npm-wasm.yml`, y `--locked` aplicado en steps Cargo restantes. Adicionalmente verificado `FIND-489` (`test-embedding-features` activo en `ci-rust.yml:433`).
- **Commit:** `799f4a187`

### Cierre stamper de frontmatter BOM/CRLF (FIND-707)
- **Fecha:** 2026-11-24
- **Objetivo:** Que volver a correr `scripts/docs/stamp-frontmatter.mjs` nunca inyecte un segundo bloque de frontmatter, ni deje una linea en blanco antes del H1, ni derive el `title` del nombre de fichero. Causa raiz doble en el punto compartido: `parseFrontmatter` (`scripts/docs/lib.mjs`) no toleraba BOM (`hadFrontmatter:false` falso) ni un bloque cerrado al final sin salto, y el escritor recomponia con `/^\n+/` dejando el `\r` atras. Un solo fix en el parser cura a los 5 consumidores (`check-docs`, `check-links`, `gen-index`, `check-doc-examples`, `stamp-frontmatter`).
- **Resultado:** ✅ Verificado: `--self-test` 6/6 con 3 casos de dano; 3 mutantes (sin strip de BOM, `/^\n+/` restaurado, LF sobre CRLF) devuelven exit 1; idempotencia `--write` -> 777 unchanged con SHA256 identicos; `check-links`/`check-docs`/`check-secrets`/`check-doc-examples` en 0. Corpus reparado a mano (33 ficheros) sin reescritura masiva.
- **Commit:** `51c038efd`

### Cierre MSRV declarado (FIND-705, absorbido en FIND-701)
- **Fecha:** 2026-11-24
- **Objetivo:** El MSRV declarado (`rust-version = "1.94.1"`) era falso: `croaring 2.8.0` y `sysinfo 0.39.6` exigen `rustc 1.95.0`, y nadie lo notó mientras el gate era decorativo (el pin de `rust-toolchain.toml` coincidía con el MSRV real). Declarar el MSRV verdadero y renombrar el check requerido.
- **Resultado:** ✅ `Cargo.toml` declara `rust-version = "1.95.0"` y el job pasó a `MSRV Check (1.95.0)` (`ci-rust.yml:468`). Evidencia del fallo original: run `45253777361`, job `137970066687`. El fallout de `FIND-701` en los jobs fleet/health se cerró aparte. Queda pendiente **solo** la pasada verde de CI, que se verifica en `FIND-701`.
- **Commit:** `5a669a186`, `11abb6e54`

### Cierre matriz de binarios del release (FIND-709)
- **Fecha:** 2026-11-24
- **Objetivo:** La fórmula de Homebrew referencia 4 tarballs (`x86_64`/`aarch64` × `apple-darwin`/`linux-gnu`) mientras `release-binaries.yml` publicaba un solo target: el release saldría con la fórmula rota.
- **Resultado:** ✅ Verificado en `release-binaries.yml:68-77`: la matriz declara 5 targets (`x86_64`/`aarch64-unknown-linux-gnu`, `x86_64`/`aarch64-apple-darwin`, `x86_64-pc-windows-msvc`), de los cuales los 4 de la fórmula existen. La validación real llega con `scripts/verify-release.ps1 -Tag v<version> -Smoke` en el release.
- **Commit:** `9dab5093b`

### Cierre de los dos gates que mentían (FIND-701 + FIND-702)

- **Fecha:** 2026-11-24
- **Objetivo:** Cada uno de estos dos gates daba por buena una realidad que no era: el `toolchain:` del composite `rust-setup` era decorativo (`rust-toolchain.toml` ganaba al input, así que el job MSRV medía 1.95.0 mientras declaraba otra cosa) y ningún gate linteaba las composite actions (`actionlint` solo mira `.github/workflows`, de modo que un `run:` sin `shell:` — inválido para GitHub — pasaba verde). Ambos fixes estaban aplicados desde el 11-23 en estado 🟡 Parcial; solo faltaba la pasada real de CI, que es el único gate que ninguno de los dos puede simular en local: el bug de FIND-701 era precisamente que el entorno local y el de CI no coincidían.
- **Resultado:** ✅ Verificado sobre `8d355e2df` (run `45456649424`) y sobre el run de docs posterior:
  - **FIND-701** — `MSRV Check (1.95.0)` en **success** (job `138667791016`) y, lo que de verdad prueba el fix, el log del job: `rustc 1.95.0 (59807616e 2026-04-14)`, el step del composite ejecutó `echo "RUSTUP_TOOLCHAIN=1.95.0" >> "$GITHUB_ENV"`, todos los steps siguientes llevan `RUSTUP_TOOLCHAIN: 1.95.0` y `cargo check --locked` termina en 1m16s. El gate mide el toolchain que declara. Suma `Release Combo (server + allocator, -D warnings)` en success (job `138675656932`), que usa el default del composite (`1.95.0`) vía el mismo export.
  - **FIND-702** — `actionlint (workflows lint + inventory gate)` en **success** (run `45461424443` @ `ee41ec51b`), y `git merge-base --is-ancestor a78e36ed2 ee41ec51b` exit 0: el run incluye el guard nuevo de conteo `run:`/`shell:` (`docs-gates.yml:634-648`), que pasó sobre el árbol real.
  - **TSan (las 4 particiones en rojo del mismo run):** diagnosticado como **clase de infraestructura ya cerrada en FIND-227** (`std` sin instrumentar + TSan ciego a fences), **no una race del motor**. Los 4 logs comparten clase — `std::sync::mpmc::list::Channel<test::event::CompletedTest>` + `core::profiling::compiler_copy`, **cero frames de `vantadb`** — con el test en `test result: ok` y muerte del proceso por exit code 66 (el `exitcode` por defecto de TSan), sin aserción fallida que triagear. No es regresión del push ni del nightly flotante: **misma clase y los mismos cuatro tests** con nightly `137d1d494` (run `45109855351`) y `20fe935d5` (este run) — los conteos difieren (`59 vs 60` binarios, `2761 vs 2763` filtered-out) porque son commits distintos, y eso no afecta el veredicto. Ya estaba rojo en `44853213235`. El job es `continue-on-error` con `CATEGORY: NON-CRITICAL` (`ci-rust.yml:952`, catalogado en `CI_POLICY.md:65`), así que no bloquea el merge ni el release.
- **Hallazgo derivado (registrado como `FIND-714`, no arreglado):** la lane TSan es **ciega**, no solo ruidosa — y eso es lo que FIND-227 no cubre. La premisa de FIND-650 ("nextest elimina la clase `libtest`") es falsa para `--lib --tests --bins`: `libtest` sigue construyendo su canal `mpmc` en cada proceso, y con fail-fast la lane muere en **0,60–0,79 s** habiendo probado **4 de 821 tests** (`Starting 821 tests across 60 binaries` → `4/821 tests run: 0 passed, 4 failed`; los 4 son del binario `--lib`, los otros 59 nunca corren). Su rojo no dice "hay una race" y un eventual verde tampoco diría "el motor está limpio". En un motor con paths multi-índice eso es deuda de la Regla 8 por sí sola. Opciones con contrato en la fila: (a) aislar el ruido del harness **y** exigir *tests ejecutados* además del exit code (ojo: `--no-fail-fast` solo no sirve, convierte 4 rojos en ~205 rojos lentos); (b) retirar el job con decisión explícita en `CI_POLICY.md` + `# CATEGORY:`, nunca con `continue-on-error` (Regla 2). No se implementa acá: exige un round-trip de CI y el push no está autorizado para esta tarea.
- **Hallazgo derivado (registrado como `FIND-715`, 🔴 Crítica — bloquea el release):** los rulesets `develop` (`23692587`) y `main` (`16844590`), ambos `enforcement: active`, siguen exigiendo el status check **`MSRV Check (1.94.1)`**, nombre que ningún job reporta desde `5a669a186`. O sea: **el run es verde y el gate requerido sigue siendo insatisfacible**, así que el PR `release-plz-*` → `main` de F0.6 no puede cumplirlo. Que `8d355e2df` entrara no lo desmiente: un push directo no pasa por el gate de PR, y eso lo enmascaró. Es el mismo género que FIND-701 (el nombre decía una cosa y el sistema medía otra) en la capa que ningún workflow ve. Fix: PUT del ruleset con el context correcto en ambos entornos — acción del owner (token admin), fuera de las autorizaciones del plan.
- **Commit:** _(este commit)_ `docs(ci): close FIND-701/702 and register the TSan lane debt (F0.1)`
- **Nota operativa:** `Tests (Windows)` cerró **✅ success** (56 min de 90, job `138675656820`), con lo que el run completo quedó `completed / success`: 19 success, 4 skipped, 4 failure (TSan no bloqueante).



### Cierre recitations MD007 y exclusión del gate (`FIND-264`)
- **Fecha:** 2026-11-24
- **Objetivo:** El formato de recitation rompía MD007 y el plan maestro estaba excluido del conteo de `docs-lint-regression` con una excepción permanente. La premisa de la fila (template + plan maestro) resultó **stale**: el plan se archivó en `4e831d3e1` y el corpus ya estaba en 0 (`a5da35529`, MD007 50→0); el `  - claim:` lo producía el **emisor**, `updateRecitation` (`parsers.mjs:158`), pegando `Contrato: ${data.contract}` en crudo.
- **Resultado:** ✅ El bloque se emite fenceado (`~~~text` … `~~~`), así MD007 es inexpresable en ese punto y la evidencia sale de `proseOf()` (cierra OBS-1: links vivos en recitations). Los marcadores `=== RECITATION [ID] ===` no cambian, así que `parseRecitation` y el aislamiento por tarea siguen iguales. Retirada la exclusión (`grep -v 'master-plan-0.9.0.md'`, 2 sitios) y el comentario que la justificaba; el conteo `N` es ahora el árbol controlado completo, con `test -s /tmp/lint.txt` para que un log no escrito no reporte verde. Verificado: markdownlint `docs/**` 342 ficheros / 0 issues · `check-links` 0 rotos (3239 links) · `check-docs` all clear · plan sintético con el emisor → MD007 0 · harness 35/35 y 20/20 · `actionlint` 0.
- **Commit:** `1a6df66b6` (VantaDB) · emisor + test + template + lesson en `.opencode/` (repo separado, sin commitear)
- **Deuda:** `gen-index --check` estaba rojo en HEAD por índices generados desactualizados; se regenera en el cierre de wave.

### Cierre triage heavy cert (`FIND-328`)
- **Fecha:** 2026-11-24
- **Objetivo:** Dar veredicto por job a los rojos de la certificación pesada (`other_heavy`, `memory_concurrency`, `mutation_test`) que llevaban sin triage desde el 4-oct.
- **Resultado:** ✅ Tres veredictos con evidencia de 25 runs programadas (11-06 → 11-24):
  - `memory_concurrency`: **arreglado, no se toca** — `success` 25/25; el fix fue de código/tests, no de CI. Es el gate de concurrencia de la Regla 8 y no se retira. Atribución del commit exacta no aislable (el workflow viejo se borró en `a4c290914`): candidatos `6b8002c1c`/`23c594f4f`/`8aad0cac1`, confianza media declarada.
  - `other_heavy`: **defecto de CI** — el gate TBH-01 corría `verify_datasets.sh` (5 datasets) **antes** de la descarga y el job solo baja GloVe-100 → `5 missing / 5 expected`, exit 1 en 12/12 runs. Reacotado a GloVe-100, movido después del download, con la misma guarda de truncado.
  - `mutation_test`: **dos defectos** — (a) moría en "Set up job" por un pin inexistente de `actions/upload-artifact` (`4e7e4d1…` → 422); (b) aun con pin válido no medía nada: `--check` significa *"cargo check a cada mutante, sin correr los tests"* y `--output-json` no es un flag, con el exit≠0 tragado por `|| true` → verde sin artefacto. Quedó INFORMATIONAL con pin válido, inventario `--list --json`, `if-no-files-found: error` y `test -s`.
  - **Causa del rojo invisible:** la fila apuntaba a `heavy-certification.yml`, renombrado a `certification.yml` en `a4c290914`; el comando de triage devolvía 404 y nadie inspeccionaba el workflow real.
- **Commit:** `3f7fdd3fa` · filas derivadas: `FIND-716` (colisión de `concurrency` job-level en 4 jobs) y `FIND-717` (la cobertura de mutación no existe).
- **Deuda:** atribución exacta del fix de `memory_concurrency` (workflow borrado) y falta un run verde de `certification.yml` (semanal/dispatch: un dispatch corre ~21 jobs, 2 h+).

### Scope de la regla `-p` en las superficies normativas del harness (`FIND-164`)
- **Fecha:** 2026-11-24
- **Objetivo:** Las superficies que cada agente lee antes de correr tests tenían menciones bare de `cargo nextest`/`cargo test` sin `-p`, contra la Regla dura `-p` de `AGENTS.md` (incidente `f6c395ef`, hang en `:8080`). La lista del backlog era de 2026-09-27 y el harness había cambiado.
- **Resultado:** ✅ Re-medido con `rg`: 9/9 líneas del backlog seguían vigentes, 2 rutas stale y 17 líneas bare **no inventariadas** → 26 menciones corregidas en 12 archivos. Tres clases: **scoped** (`-p <crate>` en `vanta-worker:93/237/257/262`, `vanta-engine:318`, `vanta-lead:170/228`, `vanta-docs:64/73/336/411`, `RULES.md:123`, `iter-loop-tools:178/205/234/371`, `task.md:357/395/398`, `pre-call-checks:61/64/88`, `workflows/{feature-add,refactor}.json`) · **tier de cierre** (`--workspace` explícito en `vanta-lead:84/265`, `vanta-worker:367`, `RULES.md:154`) · **intactos** los `--workspace` ya correctos (CI, `verify` full, certificación). Contrato: `rg -n 'cargo (nextest|test)' .opencode/{agents,task-system} ~/.agents/skills/unified-review --glob '!**/task-system/memory/**' | rg -v -- '-p |--workspace|# tier|cierre'` → **0 líneas**.
- **Commit:** `513d055f7` + `cba6c2a0f` (VantaDB, solo el task file) · los 12 ficheros del harness quedan **sin commitear** en el repo `.opencode/`.
- **Deuda:** gate contra el próximo drift **propuesto y no implementado** (~15 líneas en `dev-tools/verify.ps1` condicionado a diff en `.opencode/`, o 1 línea en el checklist de Gate H; 30 min). Además: `.opencode/skills/unified-review/` **no existe** — el espejo de skills del harness está masivamente borrado y sin commitear; la superficie viva es `~/.agents/skills/unified-review`.

### Bench canónico `canonical_p99`: el workflow no existía y el bug era el timeout (`FIND-317`)
- **Fecha:** 2026-11-24
- **Objetivo:** Decidir qué hacer con un check rojo perpetuo del bench canónico, con evidencia de runs en vez de la descripción de la fila.
- **Resultado:** ✅ **La premisa de la fila estaba vencida en 4 de 5 puntos.** El workflow que nombraba (`bench-canonical-p99-informational.yml`) **no existe**: se borró en `2ba62d46f` (2026-10-15) y quedó absorbido por `nightly.yml` (CI-08); `gh run list --workflow …` devuelve **HTTP 404**, así que el comando de triage de la fila no podía encontrar nada (misma clase de fallo que `FIND-328`). En las últimas 100 corridas de `nightly.yml`: **0 `cancelled`**. El sucesor **completa**: `159m39s` (run `44228761011`) y `145m02s` (`44228771621`), ambos `success`. Hipótesis resuelta: **lentitud, no hang** — `insert = 698.16 s/iter × 10 muestras = 7030 s` estructural; el run histórico murió a `5298 s` con timeout de `5400 s`, o sea el bug era el **timeout de 90 min**, no el bench.
  - **Decisión (c):** `bench-informational` pasa a `schedule`/`dispatch` (`if: github.event_name != 'pull_request'`), con `concurrency` propio `cancel-in-progress: false` (forma de `failpoint-tests`, **no** el grupo del workflow — esa colisión es `FIND-716`), `timeout-minutes: 240` intacto (1.5× del medido), y se elimina el gate `perf-path` que quedaba inalcanzable y mentía sobre qué corre. `toolchain-check` (9 min, compile-gate) se queda en PR.
  - Categoría `INFORMATIONAL` en `CI_POLICY.md` §6 con el bloque de decisión, presupuesto y reglas Must/Must-not. **0 exenciones nuevas** (23/23 `continue-on-error` siguen con `# CATEGORY:`).
- **Commit:** `9ffdd97b9`
- **Deuda derivada (fila `FIND-720`):** el comparador publica `stable_count: 0` → **la detección de regresiones no puede disparar nunca**; y `origin/main` sirve el bench **1536d** mientras `develop` ya tiene GloVe-100d, así que las corridas medidas midieron el corpus que `BENCHMARKS.md` §11 declara superseded. Además `BENCHMARKS.md:454` sigue citando el archivo retirado.

### Lane TSan: suppression del harness y aserción de corpus (`FIND-714`)
- **Fecha:** 2026-11-24
- **Objetivo:** La lane TSan existía, estaba roja siempre y **no medía nada**: las 4 particiones morían en `Summary [0.788s] 4/821 tests run` por el canal interno de `libtest` (`Channel<CompletedTest>`, **0 frames de `vantadb`**; `Tests (Linux)` verde en el mismo sha). `continue-on-error: true` hacía que el run sonriera igual.
- **Resultado:** ✅ La lane vuelve a poder medir: `TSAN_OPTIONS=suppressions=<abs>:halt_on_error=1` con `dev-tools/tsan-suppressions.txt` (`race:std::sync::mpmc` + `race:CompletedTest`, **libtest-only**: 0 hits de ambos patrones en `src/`+`tests/`), `--no-fail-fast`, `tee` del log y un step nuevo de aserción que falla con `X/Y tests run` (abortado) o `0 tests` (selección vacía), con `N` medido por nextest y no hardcodeado. El archivo entra en los `paths:` de push y PR. Comentario de `FIND-650` corregido (su premisa "nextest elimina la clase" es falsa). `continue-on-error` **se mantiene**: retirarlo exige un run verde real, que es acción del owner.
  - Detalle de higiene que evitó un falso negativo: el suppression file se verificó sin BOM y con `git ls-files --eol` en `lf` — un `\r` embebido haría que la suppression nunca matchee.
  - El review cazó dos verdes falsos: un `pipefail` que mataba el diagnóstico y un `0 tests` que pasaba la aserción. Ambos corregidos antes del `approve`.
- **Verificación:** `actionlint` exit 0 (worktree y blob staged) · la aserción probada con el shell real de CI en **7/7 shapes** (abortado 4/821, completo con fallos, limpio con suppression matched, sin summary, sin log, selección 0, singular `1 test run`) · `check-links` 0 rotos · `markdownlint` 0 issues · auditoría de no-contaminación: las 11 líneas borradas del workflow son todas de `sanitizer-tsan`, **0 de WASM** (`FIND-725` intacto).
- **Commit:** `4ca972ddb`
- **Pendiente (owner):** el run verde de las 4 particiones. Si sale verde con `suppression hits: > 0` y `race reports: 0`, se retira `continue-on-error`; si quedan races no-harness, la salida es retirar el job con `CATEGORY` explícito en `CI_POLICY.md`.
- **Residuales detectados y no tocados:** `docs/dev/workflow/ci-rust-10.md:43` describe la lane como `cargo test` 30m (obsoleto) · `.lsan_suppressions` (ASan) tampoco está en `paths:`.

### Gate de WASM por rango de push (`FIND-725`)
- **Fecha:** 2026-11-24
- **Objetivo:** El job `WASM (wasm-pack browser tests)` decidía con `contains(github.event.head_commit.modified, 'vantadb-wasm/')`, y `head_commit` es **solo el commit final** del push. En un push multi-commit, los tests de WASM no corrían aunque un commit intermedio tocara `vantadb-wasm/`.
- **Resultado:** ✅ Job liviano `wasm-scope` que difea el rango `before..after` (`git fetch --depth 1` + `git diff --name-only --no-renames -z`) y publica `outputs.wasm`; `wasm-test` lo consume vía `needs` con `!cancelled() && actor != 'dependabot[bot]' && (needs.wasm-scope.outputs.wasm == 'true' || needs.wasm-scope.result != 'success')`. **Fail-open en 4 bordes**: primer push de rama (`before` = ceros), fetch fallido, `pull_request`, y path no-ASCII.
  - Bug reproducido con la historia real: `a46689786..ec1bf9d58` contiene wasm (nuevo=true / viejo=false) y `20c164970..ec1bf9d58` no — exactamente el caso que dejó el job `skipped` en el run `45510840907`.
- **Verificación:** `actionlint` exit 0 (y controles negativos que fallan) · **8/8 escenarios** del predicado probados sobre el bloque `run:` extraído del `.yml`, con clones shallow y remoto `file://` (wasm intermedio, sin wasm, primer push, tip, fetch-fail, pull_request, rename-out, path no-ASCII) · `git show` del blob `89dc913`: **0 líneas de TSan** (`FIND-714` no contaminado).
- **Commit:** `fd52e68a4` (código, 2 archivos) + `e3c2ee81e` (cierre documental, 1 archivo). El cierre fue un commit normal y no un `--amend` porque `FIND-714`/`FIND-718` ya habían commiteado encima: amendar habría reescrito historia ajena.
- **Rollback:** `git revert fd52e68a4` (vuelve al `if:` viejo; el trigger nunca se tocó).
- **Pendiente (owner, post-push):** verificar el primer run real de `WASM Scope (push range)` con `gh api repos/ness-e/Vantadb/actions/runs/<id>/jobs --jq '.jobs[]|select(.name|test("WASM"))|"\(.name) => \(.conclusion)"'`.

### Colisión de `concurrency` job-level que mataba 4 lanes de bench (`FIND-716`)
- **Fecha:** 2026-11-24
- **Objetivo:** `Light benchmarks` y `High density` daban `conclusion=failure` con **cero steps** y `log not found` en **25/25** ejecuciones programadas. Cuatro jobs declaraban un `concurrency:` job-level cuyo group era literalmente `${{ github.workflow }}-${{ github.ref }}` — el mismo que ya retiene el run.
- **Resultado:** ✅ Mecanismo medido, no inferido: `runner_name: none` y `started_at == completed_at`, **8 s** después del start y **65 min antes** de que el run terminara → GitHub no los encola, los **falla al instante**, porque cada job espera un slot que su propio run retiene. Se borraron los 4 bloques redundantes (`light-benchmarks`, `high-density`, `analyze`, `critcmp-regression`; −20/+17) y se dejó **una** nota autoritativa en el workflow-level (`cancel-in-progress: false`) en vez de 4 copias. `failpoint-tests` y `fuzz-pr` conservan su bloque: usan groups distintos y son el patrón correcto.
  - Un efecto secundario que nadie había visto: `Analyze` nunca corrió, así que sus artifacts `light-bench-results`/`density-bench-results` **tampoco existían**.
- **Costo declarado (no disfrazado):** techo de **4.270 min/semana ≈ 71 h** de runner — 7 noches × (240 + 360) min + ~70 min de `analyze`, más 60 min por dispatch de `critcmp`. Repo público ⇒ los minutos no se facturan; el costo real es capacidad concurrente, retención de artifacts y **el riesgo de que aparezca una regresión que el "cero steps" enmascaraba**. No hay duración medida: los lanes nunca ejecutaron un step desde `a4c290914`, así que el número honesto es el cap.
- **Verificación:** `actionlint` exit 0 · `rg '^ {4}concurrency:'` → solo `failpoint-tests` y `fuzz-pr` · `rg '^concurrency:'` → solo el workflow-level · `check-links` 0.
- **Commit:** `9e4e04d70`
- **Corrección del review (P2-01):** el relato original decía "queda pending y se cancela al terminar el run" (falso: mueren al instante) y un costo de "2h + 6h" sin fuente (venía de un comentario pre-consolidación que esta tarea borra). Ambas corregidas en el YAML y en el task file.

### Bench canónico: el baseline no existía y el productor estaba muerto (`FIND-720`)
- **Fecha:** 2026-11-24
- **Objetivo:** El comparador publicaba `stable_count: 0`, `new_benchmarks: [2]`, `has_regression: false`: la detección de regresiones **no podía disparar nunca**.
- **Resultado:** ✅ Causa raíz **distinta de las dos hipótesis de la fila**, medida en los artefactos de los runs `44228761011`/`44228771621`:
  - "el comparador no recibe baseline" → **refutada**: `baseline_commit: "TBH-02-initial-seed"` solo existe si `benchmarks/criterion_baseline.json` se lee; si faltara, `load_baseline()` devolvería `{"description":"empty"}` y el campo diría `"unknown"`.
  - "1536d→100d rompe el matching" → **refutada como causa**: los dos runs son 1536d y aun así dieron 0 coincidencias.
  - **Causa real:** el baseline tiene 9 etiquetas de otra familia (`hnsw_pure/*`, `hybrid_queries/*`, `The Memory Abyss/*`, …) y **ninguna `canonical_p99/*`** (solape 0/2). Y el único caller de `update-baseline` era `certification.yml → analyze`, **uno de los 4 jobs que `FIND-716` mataba con cero steps** → el fichero seguía en `created: 2026-08-30` con `description` "PLACEHOLDER … MUST be refreshed".
  - **Fix:** el job persiste su propio baseline con `actions/cache` **branch-scoped** (así `main`/1536d y `develop`/100d no se contaminan), lo adopta en el path fijo del script, lo siembra solo si no hay nada comparable, y publica `::warning::` cuando no hay comparables. El baseline usado se sube con el artefacto (auditoría Regla 11). El fichero versionado no se edita.
  - **Prueba de que puede disparar:** con el baseline sembrado desde un run real y comparando otro run real → `new_benchmarks: []`, `has_regression: true` (spread real entre corridas **7-9 %**); con delta sintético +50 % → 2 regresiones `critical`, exit 1.
- **Commits:** `aea7b1221` + `5a42181c3`
- **Deuda declarada:** el umbral sigue en **5 %** frente a un ruido medido de **7-9 %** → decisión del owner (plan §9.5). El corpus de `main` sigue en 1536d hasta el próximo `develop → main`. `CI_POLICY.md:646` describe el job sin el baseline.
- **Review P2-01:** no ejecutado (subagente sin tool `task`); waiver registrado y 3 preguntas concretas dejadas en §Review.

### Cobertura de mutación real con presupuesto (`FIND-717`)
- **Fecha:** 2026-11-25
- **Objetivo:** Hasta `3f7fdd3fa` el job `mutation-test` moría en "Set up job" (pin inexistente de `upload-artifact`); y aun con pin válido no medía nada: `--check` significa *"cargo check a cada mutante, sin correr los tests"* y `--output-json` no es un flag, con el exit≠0 tragado por `|| true` → verde sin artefacto. Quedó INFORMATIONAL: **cero señal de calidad de tests por mutación**.
- **Resultado:** ✅ El job ahora corre **los tests** por mutante sobre una superficie fijada y acotada: `cargo mutants --file src/physical_plan/dedup.rs --file src/index/search/pool.rs --exclude-re "<2 supervivientes conocidos>" --in-place --cap-lints=true --build-timeout 900 -- --lib` → por cada mutante recompila el crate y corre `cargo test --lib -p vantadb`. Umbral **0 supervivientes** entre los 7 (exit 2 ⇒ job rojo); **90 min de step / 105 min de job**; guards MIN/MAX de superficie para que el gate no se vacíe ni crezca sin decidirlo. El inventario del crate (12.676 mutantes) se publica **solo como contexto** y el summary imprime `surface` junto a `crate` para que nadie lo lea como cobertura.
  - Medición real del presupuesto: **35 min** con 7 mutantes en caliente, **43 min** con 9, ≈4,4 min/mutante (`--build-timeout 900`; `--timeout` sin fijar = default 5× baseline, 168 s medido).
- **Verificación:** `actionlint` exit 0 · medición local 7/7 muertos en 35 min (exit 0) y 9 probados/2 supervivientes (exit 2) · `check-docs`/`check-links` all clear.
- **Commit:** `e6423f1c7`
- **Decisiones del owner (no tomadas por el agente):** (a) los **2 supervivientes reales** (`dedup.rs:63` close-propagation, `pool.rs:16` buffer reciclado) están **excluidos por nombre** para que el gate no nazca rojo; la alternativa es vaciar `MUTANTS_KNOWN_SURVIVORS` y que el job los reporte en cada corrida; (b) apareció un **test flaky** (`mcp_init::tests::test_brain_profile_degraded_warning_on_probe_timeout`) que rompe el baseline bajo carga y puede fabricar un falso "caught" → fila `FIND-727`.

### Rulesets: el check requerido que no existía y el gate de docs ausente en `develop` (`FIND-715` + `FIND-719`)
- **Fecha:** 2026-11-24
- **Objetivo:** Dos agujeros en la **configuración** del repo, no en los workflows: (a) ambos rulesets exigían un status check llamado `MSRV Check (1.94.1)`, nombre que ningún job reporta desde `5a669a186` → el requisito era **insatisfacible**; (b) ningún job de `docs-gates` era required en `develop`, así que las regresiones de documentación entraban sin que nada se pusiera rojo.
- **Resultado:** ✅ Corregidos por el orquestador vía API, con backup previo en `%TEMP%/opencode/ruleset-*-before*.json`:
  - `23692587` (`develop`): `MSRV Check (1.94.1)` → `MSRV Check (1.95.0)`, y de **10 a 13** checks añadiendo `Internal links resolve`, `Frontmatter schema, kind agreement, orphans` y `Generated indexes are current`.
  - `16844590` (`main`): mismo renombrado, 18 checks preservados.
  - `enforcement: active` y `bypass_actors` intactos en ambos. Verificado por `gh api` posterior.
- **Evidencia del daño que esto causaba:** ese mismo día entraron a `develop` 42 enlaces rotos, 24 violaciones de schema, un secreto en prosa y 33 ficheros dañados por el stamper **sin que nada se pusiera rojo**; se descubrieron mirando el CI a mano.
- **Commits:** sin commit (cambio de configuración del repo, no de código).

### Typecheck y lint de `vantadb-ts` detrás de un gate (`FIND-729`)
- **Fecha:** 2026-11-25
- **Objetivo:** `npx tsc --noEmit` fallaba con 4 errores (`AstJson`, `ListOptionsInput`, `MemoryRecordInput`, `SearchRequestInput`) y `npm run lint` con 6. La causa de los 4 no era código: `vantadb-wasm/pkg/vantadb_wasm.d.ts` (artefacto gitignored, R-2 de `js-ecosystem.md`) tenía 390 líneas —el `.d.ts` crudo de `wasm-pack`— frente a las 956 de la fuente escrita a mano, y nadie corría `dev-tools/build-wasm-types.mjs` en local. La causa de los 6 es **de gate, no de código**: el único job que corre `tsc`+`lint` es `release-npm-wasm.yml:100-110` y dispara **sólo en `pull_request`**, así que los pushes directos a `develop` lo esquivaban.
- **Resultado:** ✅ Tipos regenerados con el script del repo (no a mano); los 6 de eslint resueltos **en código y sin un solo `eslint-disable`** (3 parámetros de paridad con `argsIgnorePattern: "^_"`, 1 import redundante, 2 casts `any` que el `.d.ts` ya tipa). El `pre-push` ahora corre `build-wasm-types --check` (bloque propio con gatillo `^(vantadb-wasm|vantadb-ts)/`), `tsc --noEmit` y `npm run lint` además de `npm test`.
- **Verificación:** `tsc` 0 · `lint` 0 · `npm test` 26 ficheros / 394 · `--check` 0 · `check-links`/`check-docs`/`gen-index --check` 0 · `verify_changed.ps1` ALL 5 PASS. Hook probado en worktree descartable con push simulado: rango `vantadb-ts/` corre las 4; rango `vantadb-wasm/` solo corre el `--check`; `.d.ts` desincronizado, `TS2322` y var sin usar → **BLOCKED** con mensaje accionable.
- **Coste añadido al `pre-push`:** ≈ **12 s** (1,3 + 4,4 + 6,5); 1,3 s en un push que solo toca WASM.
- **Commit:** `ecc2df930`
- **Deuda:** el agujero de fondo sigue en `release-npm-wasm.yml` (gatillo `pull_request` sin `push: branches: [develop]`).

### La aserción del corpus TSan no verificaba nada (`FIND-730`)
- **Fecha:** 2026-11-25
- **Objetivo:** El step `Assert the TSan partition was actually exercised` salía `success` con `SUMMARY` vacío (`partition 1/4:  (selected == executed)`) en el run `45564374043`: nunca parseó un número, así que sus dos guardas (aborto `X/Y`, selección `0`) eran inertes.
- **Resultado:** ✅ Tres causas encadenadas cerradas: (1) el log del `tee` trae ANSI (`<ESC>[1m821<ESC>[0m tests run`) → se limpia con `sed 's/\x1b\[[0-9;]*m//g'`; (2) el step corría como `/usr/bin/bash -e {0}` **sin `pipefail`** (el comentario del YAML afirmaba lo contrario) → `shell: bash` + `set -euo pipefail` **en el propio `run:`**, sin depender de herencia; (3) `[ "" -eq 0 ]` dentro de un `if` está exento de `-e` y caía al `echo` verde → `[ -z "$SUMMARY" ]` con `::error::` y `exit 1`. Extra del review: el conteo se extrae **solo** de la línea de `Summary` en dos etapas, para que un test que imprima `N tests run` en la sección de FAILURES no gane el `tail -1`.
- **Verificación:** `actionlint` 0 · script extraído del YAML (no una copia) contra **6 fixtures**: log real reconstruido de la partición 1/4 (`821 tests run`, exit 0), log vacío (exit 1), log sin summary (exit 1), `0 tests run` con ANSI (exit 1), control con `set -eu` (exit 1) y **señuelo `9999 tests run` al final** → sigue dando 821. `gen-index --check` 0 · `check-links` 0 · `check-docs` all clear.
- **Commit:** `98e752079`
- **Deuda declarada:** el caso `X/Y` (aborto) sigue sin fixture real (ninguna partición aborta desde `FIND-714`); `suppression hits: 0` en la corrida real, así que las dos entradas de `tsan-suppressions.txt` podrían estar muertas y se evalúan con el run verde completo; el `sed` es GNU → en macOS fallaría cerrado.
- **Nota de método:** probar el parser contra el *job log* da falso positivo (incluye el eco del script y las anotaciones `##[error]`). El fixture fiel es la sección del step de test, sin timestamp y con ANSI.

### perf-bench cross-VM: decisión (c) aceptar el ruido, atribución declarada imposible (`FIND-233`)
- **Fecha:** 2026-11-25
- **Objetivo:** Atribuir el delta de +10-19 % post-0.8.0 y decidir calibración, dado que el instrumento medía cross-VM con un factor de 1,7x-2,4x.
- **Resultado:** ✅ Decidido con números, **sin coste recurrente** (0 min, 0 líneas de código). Hallazgos que corrigen la premisa de la fila:
  - **`perf-bench.yml` solo existe en `main`**: se borró de `develop` en `255db8208` (de-bloat, 2026-10-25) junto con `compare_baseline.py` y `python_baseline.json`.
  - **El A/B same-job nunca se invocó**: `total_count: 1`, `event: push`, **0 dispatches**. Implementado en `11ab6c3c` y jamás usado.
  - **Los 4 runs de evidencia de `FIND-232` devuelven 404** (`37088714140`, `37089421873`, `37089581213`, `36093538630`): artefactos y logs borrados. La evidencia original ya no es re-derivable.
  - **Suelo de ruido medido** del único log sobreviviente (`40592702083`, 3 sub-runs, **una** VM, **un** commit): `query_hybrid.p50` **34,2 %** / `p95` **42,2 %**, `query_vector.p50` **16,7 %** / `p95` 13,2 %, ingest 5,8 %. El delta a atribuir (+15,7 %/+19,3 % vector, +10,7 %/+8,5 % hybrid) **cabe dentro del ruido de una sola máquina** → **no atribuible** (ni al código ni a la VM).
  - **Calibración CPU rechazada**: ≈+1 min/corrida recurrente (+15-22 % del job) y normaliza solo 1 de 3 regímenes (`insert.p99` es fsync-bound 16,8x y todo cruza PyO3); además los runs multi-VM contra los que se validaría están borrados.
- **Escalada opcional documentada (sin código):** 1 dispatch en `main` con `ab_ref=114f55f0`, 11-15 min, comando en `BENCHMARKS.md` §20.
- **Commits:** `5eaf978c8` + `79d6ca1ca`
- **Review:** P2-01 **degradado** (worker leaf sin fork a reviewer); waiver registrado (owner=orquestador, ref=plan §6.c). `verify_changed.ps1` no completó por lock de `target/` con dos workers Rust en paralelo — gate Rust no aplicable a un diff docs-only.
- **Colaterales registrados:** `docs/specs/SPEC.md:140` describe el gate como operativo cuando ya no existe en `develop`; la banda *warn* (15 %) está por debajo del suelo intra-job y no tiene piso absoluto.

### El `pre-commit` ya no stashea un árbol compartido (`FIND-726`)
- **Fecha:** 2026-11-25
- **Objetivo:** Al repararse el hook (`FIND-718`) empezó a correr `pre-commit`, que **revierte los ficheros tracked a su contenido en el índice** antes de lanzar los hooks y luego reproduce el diff. Con 2-5 agentes en el mismo checkout eso **perdió trabajo ajeno tres veces confirmadas** (`FIND-720`, `FIND-723`, `FIND-721`), una de ellas sin restaurar.
- **Resultado:** ✅ Causa raíz identificada en `pre-commit`: `stash = not args.all_files and not args.files`. El hook **pasa ahora la lista staged con `--files`**, que es el único lever documentado (`pre-commit run` no tiene `--no-stash`), reimplementa los guards que solo corrían en modo stash (unmerged, config con cambios unstaged), avisa qué ficheros tracked deja intactos y avisa de los *partially staged*.
  - **Reproducción determinista del daño** (clon descartable): una escritura concurrente a los **900 ms** de la ventana dejaba `AGENT1_PRESENT: False` con el log diciendo `Restored changes`. Tras el fix: `STASH_LINES: 0` y hash idéntico antes/después.
  - **Opción (b) abortar rechazada con medida**: el WIP ajeno es el estado **normal** de este checkout (18 ficheros al cerrar), así que abortar bloquearía todo commit y empujaría a `--no-verify` = cero gate. (d) worktree temporal evaluada y descartada por maquinaria por commit; queda como salida si el aviso de *partially staged* no bastara.
  - **El review cazó un agujero que reintroducía el bug (F1):** la guarda miraba la lista staged sin `--diff-filter` mientras el pipe llevaba `ACMRTUXB`, así que con **solo borrados** staged `xargs` ejecutaba `pre-commit run --files` con **0 argumentos** → `args.files == []` → `stash = True`. Corregido con guarda sobre la lista filtrada + `xargs -0 -r`. También corrigió dos afirmaciones falsas de la propia doc y un `set -e` que abortaba el hook entero con un `grep` rc=1.
- **Verificación:** hash idéntico en la ventana · escritura concurrente preservada · solo-borrados sin stash · árbol limpio commitea en verde · junk sigue bloqueado (`RC=1`) · en `develop` **18/18 ficheros ajenos `SAME` (`DRIFT_COUNT: 0`)** con el bit `100755` intacto.
- **Commits:** `5d293d759` (fix inicial) + `c268eea59` (F1) + `49d5cff56` (veredicto)
- **Deuda:** `command -v pre-commit` no resuelve `.exe` en bash; drift preexistente de `gen-index` en `HEAD`; **no hay 2ª ronda de review** (declarado, no fabricado).
- **Incidente de proceso:** su `--amend` cayó sobre el commit de `FIND-233` y lo reescribió; lo revirtió con `reset --soft`. Misma clase que el incidente de `F0.2`. Regla adoptada: **`--amend` prohibido mientras haya más de un agente vivo**.

### Banda de regresión del bench: de 5 % a 10 %, por encima del ruido medido (`BENCH-BAND`, decisión §9.5)
- **Fecha:** 2026-11-25
- **Objetivo:** El comparador del bench canónico tenía **5 %** de tolerancia declarada mientras el ruido medido entre corridas era de **7-9 %**. Con esa banda, cada corrida habría avisado de "regresiones" que eran ruido — y en dos semanas nadie miraría el aviso.
- **Resultado:** ✅ `REGRESSION_THRESHOLD = 10.0` en **`scripts/bench_regression.py:52`**, único sitio: ningún workflow pasa `--threshold` (`nightly.yml:563-567`, `certification.yml:670-675`) y **no se le añade**, porque el flag explícito sería la segunda copia del umbral (la clase de bug de `FIND-704`).
  - **Fuente primaria (mismo instrumento):** `canonical_p99`, misma rama, dos corridas reales separadas 5h20m — `insert` 766.984,4 → 698.162,6 ms (**−9,0 %**) y `search` 4.260,7 → 3.958,1 ms (**−7,1 %**); en base max/min **9,9 % / 7,7 %**. La banda queda **al borde de su propia fuente**, y así está escrito.
  - **Corroboración (otro instrumento, no la misma medición):** run `40592702083`, 3 sub-runs, una VM, un commit → `query_hybrid.p50` **34,2 %** / `p95` **42,2 %**, `query_vector.p50` **16,7 %**.
  - **Una banda única es una simplificación:** el comparador tiene un `threshold` global y hoy solo compara las dos familias de `canonical_p99` (mismo instrumento). Si algún día midiera las familias de §20 (16,7-42,2 % intra-VM), 10 % avisaría por ruido. Anotado en §11, §20 y en la constante.
- **Verificación:** prueba mecánica con sintéticos en `%TEMP%/opencode/bench-band/` (copia del script, baseline sintético; el fichero versionado no se tocó): **8 % → `has_regression: false`, `stable_count 2`, exit 0** (antes: 2 warnings, exit 1) · **20 % → `has_regression: true`, exit 1** · control con los números reales de `FIND-720`: `--threshold 5` → `stable 0` + 2 "improvements"; default 10 → `stable 2`. `actionlint` 0 · `check-links` 0 · `check-docs` all clear · `gen-index --check` 0.
- **Commit:** `eb2e52ee0`
- **Techo conocido (escrito en la constante y en §11/§20):** un **8 % real** ahora se lee como estable, y en `certification.yml` job `analyze` el `has_regression` **gatea la promoción del baseline** → ese 8 % se hornearía en vez de marcarse. Es el precio de una banda que significa algo.

### Retiro de la lane TSan, con receta de revival medida (`FIND-734`)
- **Fecha:** 2026-11-25
- **Objetivo:** `FIND-714` hizo que la lane **midiera** (822 tests, `selected == executed`, sin abortos) y `FIND-730` que verificara; lo que quedaba era interpretar el resultado: `race reports: 243` con `suppression hits: 0`.
- **Resultado:** ✅ **Retirada**, con la razón y el coste escritos. Composición de los 243 reportes del run `45668284667`: **176** del harness de libtest (`Arc<Mutex<Option<test::run_test::{closure#0}>>>` vs `compiler_move`), **58** de teardown fjall/flume (`free` vs `Atomic<usize>::fetch_sub`), **8** de tokio (7 shutdown, 1 spawn) y **1** de `OnceLock<DistanceKernels>` (`kernels.rs:275`).
  - **El argumento decisivo:** en los 243 el par en conflicto está siempre en `std`/`core`/`alloc` **sin instrumentar** (no hay `-Zbuild-std`), así que TSan no puede adjudicar ninguno. Y el warn #42 alcanza `src/index/distance/kernels.rs:275` **sin frame de harness ni de dependencia**, o sea indistinguible de un defecto real — pero taparlo exigiría nombrar un tipo del motor. Las 2 entradas de `FIND-714` se cargaron y dieron **0 hits** en 24 h: la lista caduca más rápido que un nightly.
  - **Retiro:** job `sanitizer-tsan` eliminado (borrado puro `+0/-227`), `dev-tools/tsan-suppressions.txt` borrado, `CI_POLICY.md` §TSan reescrita como nota de retiro con receta.
- **Commit:** `d37cd39b3`
- **El hueco no queda anónimo** (tabla completa en `FIND-734.md` §"De qué cubre el hueco"): `vanta-chaos` (deadlocks, corrupción bajo carga, quiescencia WAL/snapshot) · `memory_concurrency` + tests `concurrent_*` (invariantes de HNSW bajo escritura concurrente) · `FIND-328` (mutation testing) · `miri` (UB en tests etiquetados). **Lo que se pierde concretamente: la única detección estática respecto al timing** — un race silencioso que no cambia ningún observable.
- **Revival (fila `FIND-737`, 🟠 Alta):** `rustup component add rust-src --toolchain nightly` + `RUSTFLAGS=-Zsanitizer=thread` + `-Zbuild-std --target x86_64-unknown-linux-gnu`. **Coste medido, no estimado: 3,2 min y 164 MB** para compilar `std` instrumentado (`rustc 1.101.0-nightly`, caché frío, sin sccache). Criterio de cierre: `race reports: 0` **fuera de `src/`**; un reporte **dentro** de `src/` sin frame de `std` es hallazgo real y **bloquea**.
- **Deuda declarada:** `docs/dev/workflow/ci-rust-10.md` presenta TSan como lane viva en cuatro sitios (`:43`, `:50`, `:66`, `:72`) — y `:72` presenta la omisión de `-Zbuild-std` como optimización deliberada, que es la causa raíz.
- **Incidente de proceso:** el borrado de `dev-tools/tsan-suppressions.txt` (staged con `git rm`) lo barrió el commit del orquestador `29f1ced89`, que no usó pathspec. Inocuo en efecto (el borrado era intencionado y queda declarado aquí), pero **regla nueva: el orquestador commitea siempre con `-- <rutas explícitas>`**; `FIND-726` protege los cambios unstaged, no los staged de otro carril.

### El e2e L0→L3 corre a diario: cierre de la recomendación del review de `MEM-73`
- **Fecha:** 2026-11-26
- **Objetivo:** el e2e compuesto (`vantadb-mcp/tests/l0_l3_cycle_e2e.rs`) era `#[ignore]` + carril **manual** (`dev-tools/e2e-memory-cycle.ps1`). Un e2e que sólo corre cuando alguien se acuerda se rompe en silencio y nadie lo nota hasta que hace falta.
- **Resultado:** ✅ Job `memory-cycle-e2e` en `nightly.yml` (el lane programado que **ya existía**, 05:00 UTC / HARD-02 — no se inventó workflow). Reusa el guion como **punto de entrada único** (build → gate de SHA de `FIND-741` → e2e): duplicar los comandos en YAML crea una segunda implementación que derive, y sin el gate de SHA el job verificaría un binario stale — que es exactamente lo que `FIND-741` existe para impedir.
  - **Sin `continue-on-error`** (verificado ausente): si falla, el ciclo compuesto está roto; se arregla el test, no se enmascara el job.
  - **`if: github.event_name != 'pull_request'` es load-bearing:** `nightly.yml` tiene `pull_request:` con `paths: src/**`, así que sin ese gate el e2e correría en **cada PR de core** — la clase que envenena gates rápidos (`FIND-727`/`FIND-739`).
  - **Linux solo**, `timeout-minutes: 30` con ancla **medida**: 525,4 s de wall en corrida local caliente (el ciclo son 1,45 s; el resto es build de los 28 targets que nextest compila antes de filtrar). ~3,4× ese piso, y a la par del techo de `failpoint-tests`.
  - **Aviso ya existente:** el job entró en `needs` de `notify-failure` (`if: failure()`), que abre o comenta el issue deduplicado `[Nightly] Heavy certification suite failed` con labels `ci`. No hubo que construir nada; lo que **no** existe es un humano asignado.
- **Verificación:** `actionlint` exit 0 · PyYAML `safe_load` (segundo parser): 16 jobs, `timeout: 30`, `continue-on-error` ausente, `if` correcto, `notify-failure` lo incluye · `check-docs` GATING all clear, 0 orphans · `check-links` 0 · markdownlint 0 · corrida local del comando del job: `1 passed`, `L0→L3 in 1.45s`, exit 0 · review P2-01 `approve` (2 required + 1 opcional aplicados).
- **Commit:** `33ab11c37`
- **Techo declarado:** **no se pudo disparar el `schedule`** desde el entorno; se verificó que el job vive en el workflow con `cron`, que su `if` lo saca de `pull_request`, y que el comando es el mismo que corre en local. **El `schedule` corre sobre el default branch (`main`), no sobre `develop`**: la verificación diaria es del artefacto de `main`, así que mientras `develop` no se mergee, el e2e diario prueba lo que `main` tiene, no lo último. Ajustar el `timeout` tras la primera corrida programada.
- **Nota:** `gen-index --check` reporta drift en `docs/index.md` (782 → 785 documentos) por los task files nuevos de la ola; se regenera en el cierre de wave, no en este commit.


### El `pre-push` juzga el rango que viaja, y el commit deja de usar el índice compartido (`FIND-760`, `FIND-753`)
- **Fecha:** 2026-11-26
- **Objetivo:** dos fallos de **proceso** que frenaban cada push con 4 carriles vivos, tres veces cada uno el mismo día. (1) `FIND-760`: el `pre-push` corría `dev-tools/verify.ps1` **siempre**, y su primer step es `cargo fmt --all -- --check` sobre el **árbol de trabajo**. El push de `FIND-152` (2 commits, ambos fmt-clean: `cargo fmt --check -p vantadb-wasm` → 0) fue **bloqueado** por WIP sin formatear **de otro carril** (`vanta-memory/src/core/conversation/consolidation.rs`, `vantadb-mcp/src/memory_scheduler.rs`); y el hook **no tenía `SKIP`**, así que la única salida era `--no-verify`, que apaga todos los gates. (2) `FIND-753`: `Unable to create .git/index.lock` 8 intentos seguidos; un commit concurrente horneó una copia **stale** de `Backlog.md` y una fila borrada **reapareció en HEAD** (exit code 0); el índice quedó con staged de otro carril (`tests/cli_tests.rs`, −92 líneas) que un `git commit -a` habría borrado.
- **Resultado:** ✅
  - **`FIND-760` — el gate mide lo que viaja.** `dev-tools/fmt-range.ps1` corre `rustfmt --check` **por fichero del rango** (los shas que git entrega por **stdin** — equivale a `git diff --name-only @{u}..HEAD` pero también es correcto para ramas nuevas y pushes multi-ref), `--edition 2021` (todo el workspace es 2021) y `--config skip_children=true`. Lo de `skip_children` es **medido, no supuesto**: sin él rustfmt entra en los `mod` hijos y reporta diffs de ficheros **fuera** del rango (sonda en `%TEMP%\fmtprobe`: `lib.rs` con `pub mod child;` reportaba también `child.rs`; con la opción, solo `lib.rs`). `check`/`clippy`/`audit`/`deny`/`nextest` **siguen siendo de árbol y se dice por qué**: una crate compila como unidad, un test de integración comparte estado y ningún fichero es su dueño — acotarlos por fichero dejaría el gate midiendo menos de lo que promete. Esos gates corren **solo si el rango toca Rust**; para el WIP ajeno está el `SKIP`.
  - **`SKIP` granular, con el idioma de `pre-commit`.** `SKIP=<id>[,<id>…] git push`, con ids que **reusan** los de `pre-commit` (`cargo-fmt`, `cargo-clippy`) más uno por gate del hook (`nextest`, `markdownlint`, `ruff`, `npm`, `ts`, `unix-check`, `wasm-types`, `providers-fmt`, `actionlint`, `docs-coverage`, `cli-probes`, `consumo-guard`, `backup-verification`). El gate saltado **se nombra** (`pre-push: SKIP: gate 'cargo-fmt' skipped … NOT verified`) y `verify.ps1` repite el aviso al final (`WARNING: N step(s) SKIPPED … this run is NOT a full gate`). Con `CI` definido, `SKIP` **se ignora** (pre-mortem: un `SKIP` exportado en un workflow apagaría gates sin que nadie lo note).
  - **Dos fail-open cerrados por el camino, ambos medidos:** (a) un sha con `\r` (o un sha inventado) hacía fallar `git diff` en silencio, el rango quedaba **vacío** y el hook **pasaba midiendo nada** → ahora un `diff` que falla bloquea y nombra el rango; (b) `rustfmt` no está en el PATH del shell del hook (Git Bash/WSL: `command -v rustfmt` → nada, medido bajo WSL bash aunque exista en `%USERPROFILE%\.cargo`) → el chequeo vive en PowerShell, que resuelve `~/.cargo/bin` igual que `verify.ps1`, y `pwsh`/`powershell` se resuelven **una vez** al principio en vez de fallar con `pwsh: command not found` en el primer gate.
  - **`verify.ps1 -Skip <id>`** es **aditivo** (sin argumentos, los diez steps de siempre) y acepta `-Skip fmt,check` y `-Skip "fmt,check"`. Con el rango sin Rust, el hook pasa `-Skip fmt,check,clippy,audit,deny,nextest,cli-probes,consumo-guard` y **conserva** `docs-coverage` y la verificación del runbook de backup, que sí dependen de docs. El `fmt` de árbol ya lo cubre CI (`ci-rust.yml:123`).
  - **`FIND-753` — política + herramienta.** `RULES.md` §10 (el gate juzga el rango) y §11 (índice privado + verificación por contenido), con el sesgo explícito: **el exit code no es evidencia**, un commit concurrente revierte con exit 0. `dev-tools/git-commit-isolated.ps1` hace `read-tree HEAD` → `add <rutas>` → `commit` en un `GIT_INDEX_FILE` temporal y después **relee cada fragmento desde `HEAD`** (`-ExpectAbsent`/`-ExpectPresent`), fallando si el commit no llevó la edición. Documentado **cuándo NO usarlo**: `git add -p` interactivo, merge commits (`MERGE_HEAD`), y commits que deben arrastrar lo que ya está staged a propósito en el índice compartido.
- **Medición — prueba de dos caras** (mismo `.rs` sin formatear, `pub fn probe( ){let x=1;…}`):
  - **(a) WIP ajeno FUERA del rango → el push ENTRA.** Rango docs-only (`ebc83ffa9..60007a472`, 1 fichero) con el `.rs` sin formatear en el árbol: `pre-push: 1 archivos en el rango` → `pre-push: no .rs files in the range — fmt gate has nothing to check` → `pre-push: barrier passed. Push allowed.` · **exit 0**.
  - **(b) fichero DEL rango sin formatear → el push NO ENTRA, nombrando el fichero.** Commit de prueba local con ese `.rs`: `pre-push: fmt sobre 1 fichero(s) .rs del rango (no el arbol)` → `fmt-range: FAILED on range file: dev-tools/zz-fmt-in-range-probe.rs` → `pre-push: fmt gate FAILED (exit 1). Push BLOCKED.` · **exit 1**. Después `git reset --soft` (con índice privado) y el árbol volvió a limpio.
  - **Verificador por contenido, prueba negativa:** el helper commiteó `4f70c46a4` y con `-ExpectAbsent …::NEEDLE-753` (fragmento **presente**) devolvió `REVERTED: 'NEEDLE-753' is STILL in HEAD:…` + **exit 1** — el chequeo no es decorativo.
  - `bash -n .githooks/pre-push` → **0** en cada iteración (**siete** veces, incluida la que precedió a cada commit).
- **Verificación:** `bash -n` 0 · `verify.ps1 -Skip …` → steps saltados **nombrados** + `WARNING: 8 step(s) SKIPPED` + `docs-coverage ok` + `daily backup verification ok` · `git show HEAD:docs/dev/Backlog.md | rg 'FIND-753|FIND-760'` → **0** · `git show HEAD:.githooks/pre-push | rg skip_gate` → **11** · `git show HEAD:dev-tools/zz-fmt-in-range-probe.rs` → *path does not exist* (la sonda no queda en el árbol) · modo del hook `100755` preservado · `git diff --cached -- <rutas>` vacío tras el commit · review P2-01 por `vanta-review`.
- **Commit:** `cff8fa626`
- **Hallazgo que la herramienta causó y la regla ahora cubre (medido en `cff8fa626` → reparado en `30fdc9c42`):** con `GIT_INDEX_FILE`, `.git/index` **no se actualiza**; justo después del commit, `git diff --cached` mostraba el commit **entero** como staged-para-revertirse — cualquier `git commit` sin pathspec de otro carril lo habría revertido, o sea el fallo de `FIND-753` causado por el remedio de `FIND-753`. Corregido en la regla §11 (el `git add` final es obligatorio) y en el helper, que ahora refresca el índice compartido **solo para sus rutas** después de commitear.
- **Y el fallo me cazó a mí, con la cadena completa visible (esto es la evidencia más fuerte de la fila):** `cff8fa626` construyó el blob de `Backlog.md` desde `HEAD`, pero otro carril commiteó entre construir y commitear (TOCTOU) → el commit horneó la copia anterior y **borró 9 líneas ajenas**: mi bloque `FIND-753`, mi bloque `FIND-760` y la fila `FIND-761` que el otro carril acababa de crear. **Exit code 0.** La verificación por fragmento pasó porque solo miraba mis propias marcas. Lo detectó el otro carril comparando `git hash-object` contra `git rev-parse HEAD:` y lo reparó en `30fdc9c42` (9 restauradas, 0 adiciones). La regla §11 incorpora ahora los dos chequeos que lo cazan: `git rev-parse <commit>^` == base capturado, y `git diff <base>..HEAD -- <fichero>` con **solo tus hunks y 0 adiciones** (`git diff --numstat`). También queda documentada la variante para un fichero que otro carril está editando: el contenido sale de `HEAD` + tu edición (`git hash-object -w` + `git update-index --cacheinfo`), nunca del working copy. El segundo intento (cierre) se hizo con base capturada y delta verificado.
- **Review P2-01 (contexto fresco, `vanta-review`) → `changes-required`, 2 blocking, ambos reales y corregidos:**
  - **B-1 (`SKIP` multi-id era un no-op silencioso).** `is_skipped` hacía `tr ',' '\n' | tr -d '[:space:]' | grep -qxF`: `[:space:]` incluye el `\n` que se acababa de introducir, así que la lista se **concatenaba** y sólo matcheaba con **un** id. Un `SKIP=a,b` —el caso real, porque un bloqueo casi nunca es de un gate— no saltaba **ninguno** y no avisaba. Corregido con `tr -d '[:blank:]'` + `case ",$lista," in *",$id,"*)`. **Medido en las dos formas:** `SKIP=cargo-fmt,cargo-check,cargo-clippy,cargo-audit,cargo-deny,nextest,unix-check,cli-probes,consumo-guard` → **9 líneas** `pre-push: SKIP: gate '…' skipped … NOT verified`; id único (`markdownlint`) → `SKIP: gate 'markdownlint' skipped` y **sin** `Linting:`.
  - **B-2 (el refresco del índice compartido mentía).** El post-paso `git add` no miraba `$LASTEXITCODE`: con `Unable to create .git/index.lock` (el disparador que este mismo archivo documenta) imprimía "shared index refreshed" y salía **0**, dejando exactamente el estado que la regla §11 llama catastrófico. Ahora falla con **exit 3**, imprime el comando de reparación y avisa que un `git commit` sin pathspec de otro carril puede revertir el commit.
  - **Guarda `CI`, medida en las dos direcciones:** con `CI=1` y `SKIP=markdownlint`, `pre-push: SKIP='markdownlint' IGNORED — CI is set` y markdownlint **corre igual** (`Linting: 389 files`); sin `CI`, el mismo SKIP salta el gate y lo **nombra**.
  - **Non-blocking corregidos:** `backup-verification` faltaba en la lista de ids del header · `verify.ps1` imprimía `ALL 0 PASS` en verde cuando se saltaba todo (ahora `PARTIAL n PASS / m SKIPPED`) · `temp-collector.ps1` se invocaba sin `-ExecutionPolicy Bypass` · `base` vacío daba `git diff "..sha"` = `HEAD..HEAD` (rango válido y vacío) → `[ -n "$base" ] || base=$local_sha` · `fmt-range.ps1` leía la lista con encoding ANSI bajo PS 5.1 (`-Encoding utf8`) · el ejemplo de §10 usaba `@{u}` en vez de los shas del stdin.
- **Corrección de un claim:** "el diff neto `@{u}..HEAD` no incluye la sonda" es cierto con `@{u}` = `60007a472` (**0 hits de la sonda en 34 ficheros** del rango), **pero** la sonda aparece como `D` en cualquier rango que empiece **después** de `c6fa9f102` (`f7521c583..HEAD` → `D dev-tools/zz-fmt-in-range-probe.rs`). Efecto: ese rango pone `RS_CHANGED=1` y corre los gates Rust de árbol — mide **de más**, nunca de menos.
- **Techo / deuda declarada:** (1) el índice privado **reduce** la ventana de carrera a `add`+`commit` y **detecta** la reversión; **no la impide** — para eso haría falta un lock de wave, que no existe. (2) `clippy`/`nextest` siguen midiendo la crate entera por diseño: un WIP rojo en `-p vantadb` bloquea el push de un cambio que toque Rust, y la salida es `SKIP=<gate>` (nombrado) o esperar. (3) **Dos commits de sonda quedaron en la historia** (`c6fa9f102` = `.rs`, `4f70c46a4` = `.md`) porque el otro carril commiteó dos veces encima durante la prueba y reescribir historia bajo un carril vivo con índice staged es más peligroso que dos commits de 1 línea; los ficheros **no están en HEAD** (verificado con `git show HEAD:<path>` → *does not exist*), así que un push no los mide: en `@{u}..HEAD` no aparecen, y en un rango posterior sí como `D`. Squash recomendado en el cierre de wave. (4) `b4f70a75b` quedó huérfano en el reflog (era un commit accidental del otro carril que solo borraba la sonda `.md`).

### El gate de rustdoc queda cableado: dos steps, una superficie cada uno (`FIND-763`)
- **Fecha:** 2026-11-26
- **Objetivo:** `FIND-755` y `FIND-761` dejaron las dos superficies de rustdoc en 0 diagnósticos y **nadie las ejecutaba**. El job `rustdoc` corre `cargo doc` **sin** `RUSTDOCFLAGS`: genera el tarball y no juzga nada (medido: exit 0 con 36 warnings), su comentario afirmaba lo contrario, y su context no estaba en `REQUIRED`. Verde no es durable sin el gate cableado — `FIND-755` encontró `vanta-memory` roto **dos horas después** de su propio cierre.
- **YAML final** (step nuevo en el job `rustdoc` de `docs-gates.yml`, entre `rust-setup` y `Generate rustdoc`):
  ```yaml
  - name: Deny rustdoc warnings (doc gate)
    env:
      RUSTDOCFLAGS: "-D warnings"
    run: cargo doc --no-deps --workspace --keep-going
  ```
  **Sin** `--all-features`, **sin** `--document-private-items`, **sin** `continue-on-error`. `env:` en el **step**: en el job se heredaría al build del artefacto y cambiaría su semántica. Va **antes** porque no comparte fingerprint (default vs `--all-features`). El step del artefacto conserva su comando; sólo se corrigió su comentario falso, que es lo que hizo creíble el agujero durante tres tickets. Dos steps porque son dos superficies: los 36 lints de `--document-private-items` que cerró `FIND-761` no son los de la vista pública.
- **La coincidencia literal del `context`** (el fallo de `FIND-714`/`FIND-715`: un nombre que ningún job reporta no se satisface **nunca**):
  ```
  docs-gates.yml  jobs.rustdoc.name  -> "Generate API reference (rustdoc)"   32 chars
  ci-gate.yml     REQUIRED[...]      -> "Generate API reference (rustdoc)"   32 chars
  ```
  Comparado carácter a carácter por code points (idénticos) y por parseo de los dos YAML, no a ojo. `REQUIRED` pasa de 18 a **19** entradas porque el header se corrigió en el mismo commit: **18 = ruleset de `main`** (`16844590`, verificado por API ese día) **+ 1** que no es merge gate sino sanidad de `main` (esta fila).
- **Alcance: el job corre en `develop`, pero NO es un check required ahí.** `docs-gates.yml` dispara en `push: branches [main, develop]` (más `pull_request` a ambas y `schedule`), y el `if:` del job no tiene guard de rama — sólo excluye `dependabot` y `schedule`. Consecuencia medida en el YAML, no supuesta: **un push a `develop` ejecuta el gate y se pone rojo**. Lo que este cambio **no** hace es volverlo bloqueante en `develop`: `Generate API reference (rustdoc)` no está en el ruleset `23692587` (13 contexts, 3 de `docs-gates`) ni en `16844590` (18). Los rulesets son configuración del repo vía API, no ficheros — un agente no los toca.
- **Corrección de una premisa heredada (3 filas la repetían):** `FIND-719`/`FIND-755`/`FIND-761`/`FIND-763` decían *"ningún job de `docs-gates` es required en `develop`"*. **Es falso desde el 2026-11-24**: el §Rulesets de arriba registra cómo `FIND-719` se cerró añadiendo `Internal links resolve`, `Frontmatter schema, kind agreement, orphans` y `Generated indexes are current` al ruleset de `develop`. Verificado hoy por API. Lo que **sí** queda abierto —y es esta fila— es que el job `rustdoc` concretamente no es required en **ninguna** de las dos ramas, así que en `develop` el rojo se ve pero no bloquea.
- **Verificación (no se puede disparar CI por contrato):** `actionlint` **exit 0** en los dos ficheros (baseline previo también 0; binario local v1.7.12, CI pinea 1.7.7) · parseo de los dos YAML: `jobs.rustdoc.steps[2]` es el step nuevo y `Generate rustdoc` es `[3]`; `step.env` = sólo `RUSTDOCFLAGS`; `jobs.rustdoc.env` sin `RUSTDOCFLAGS`; 16 jobs intactos · `REQUIRED` 19/19 · `git diff` = el step + 1 línea del array + comentarios (0 cambios de semántica en el artefacto) · `check-links` 0 broken · `check-docs` **GATING all clear**.
- **Riesgo residual declarado:** si un push a `main` no toca ninguna `paths` de `docs-gates` (p. ej. sólo `Formula/`), no hay check-run y `ci-gate` lo tolera con `WARN` por la política EST-03 (`:59-95`): nunca-verde ≠ rojo, así que **no hay falso rojo**; sí hay un falso verde posible, el mismo que ya aplican los otros 18 contexts.
- **Techo declarado del step:** mide la superficie **default**. Un `pub` que sólo exista bajo una feature no-default (`remote-inference`, `embed-local`, `hot-reload`) **no** tiene gate propio aquí. La combinación estricta (`--all-features --document-private-items`) está medida verde en `FIND-761`, pero meterla en cada PR cuesta rocksdb + bindgen (`FIND-761` §Incógnitas 4); queda como upgrade explícito, no como olvido. Y hay un hueco de forma: `on.push.paths` de `docs-gates.yml` no incluye `web/**` — inofensivo en `develop` (ese árbol vive en el worktree `develop-desktop`), pero con 3 jobs de `docs-gates` required, un PR que sólo toque `web/` se quedaría en *Expected* para siempre (clase `FIND-714`). Es preexistente y **no se toca en esta fila**.
- **Review P2-01 (contexto fresco, `vanta-review`, report-only) → `approve`.** Re-corrió todo por su cuenta: `git diff` (2 hunks por fichero, semántica del artefacto intacta), `actionlint` exit 0, parseo de los dos YAML (`idxNew=2 < idxArtifact=3`, `env` sólo en el step, `REQUIRED` 19 con `len 32 == 32` y `dupes: []`), `REQUIRED − {rustdoc}` == ruleset de `main` **18/18** sin faltantes, y el alcance en `develop` contra los rulesets reales. **0 Blocking.** Quedaron 3 Medium y 3 Low, todos fuera del fichero que esta fila puede escribir salvo dos: **L-1** (mi task file decía "15 jobs" y "672 líneas" sin marcar que los `:NNN` eran de `HEAD`) → corregido a **16 jobs** y referencias anotadas como `HEAD`; **L-3** (el step sólo mide la superficie default) → declarado como techo arriba. **M-1** (`on.push.paths` sin `web/**`), **M-3**/**L-2** (`FIND-761.md:381-382,401-403` siguen afirmando la premisa falsa y que la fila ya está en el Backlog) quedan **reportados al orquestador**: `FIND-761.md` no está en la superficie escribible de esta fila.
- **Commit:** este commit (2 workflows + task file + esta entrada + fila del Backlog retirada)

### El workflow que no dispara no reporta: `paths` fuera de `pull_request` en `docs-gates` (`FIND-765`)
- **Fecha:** 2026-11-26
- **Objetivo:** `docs-gates.yml` filtraba `pull_request` por `paths`, y un workflow que no arranca **no reporta ningún check-run**: sus contexts required quedan en `Pending` para siempre. Tres de los 13 contexts de `develop` (`23692587`) salen de este fichero, así que cualquier PR que solo tocara un path no listado era **inmergeable para quien no puede saltarse el ruleset** (un admin sí puede: `bypass_actors: [{actor_id: 5, RepositoryRole, bypass_mode: always}]`, y de hecho 4 PRs solo-docs entraron sin ningún run) - la clase de `FIND-714`/`FIND-715`, pero en la capa del disparador en vez de la del nombre. Vivo hoy: PR `#285`, `statusCheckRollup: []`.
- **La premisa de la fila era falsa y el hueco era mucho mayor.** La fila decía `web/**`; **`web/` no existe en ninguna rama** - ni `develop`, ni `origin/main`, ni las 18 `origin/*`; solo sobrevive en `refs/stash` y en los tags `v0.5.0`/`v0.6.0`/`v0.6.1` (el `web/` del working tree es `?? web/`). Medido con la semántica que GitHub aplica de verdad (minimatch: `*` no cruza `/`, `**` sí) sobre los 2351 ficheros de `HEAD`: **426 (18,1 %)** fuera del filtro - `integrations/**` 81, **`vanta-proxy/**` 61 (crate del workspace, no lo cubre `vantadb-*/**`)**, `dev-tools/**` 48, `examples/**` 38, `benches/**` 27, `evals/**` 25, `.github/**` fuera de `workflows|actions` 11, `fuzz/**`, `Formula/**`, `Justfile`, `deny.toml`, `rust-toolchain.toml`...
- **La distinción que decide, contra la doc oficial (no de memoria):** `docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/troubleshooting-required-status-checks` — *"A workflow is skipped by path filtering … → Associated checks stay in a **Pending** state and block merging"*, con el remedio literal **"Avoid requiring workflows that can be skipped"**; y la fila siguiente de la misma tabla: *"A job is skipped by a conditional → the job reports **Success**"*. `docs.github.com/en/pull-requests/reference/status-checks` lo cierra: *"A job that is skipped will report its status as 'Success'. It will not prevent a pull request from merging, even if it is a required check"* (estados aceptados: `success`, `skipped`, `neutral`). O sea: **el workflow que no corre no reporta nada; el job que se salta sí.** Por eso la doc no dice "ampliá la lista de paths".
- **Decisión (b), con las otras dos rechazadas por evidencia:** (a) ampliar `paths` es un treadmill — hay que enumerar 30 entradas de primer nivel y re-enumerar con cada directorio nuevo, y el path que la fila nombraba no existe; (c) un job "no-op" necesita **tres** jobs con el `name:` duplicado de los reales (un job = un check-run) y, cuando el workflow sí dispara, deja dos check-runs con el mismo nombre → duplica la superficie de `FIND-714` en vez de eliminarla.
- **YAML final** (`docs-gates.yml`): se **borran 21 líneas** de `on.pull_request.paths`; `push` las conserva (ahí no hay required check que satisfacer). Cero jobs nuevos, cero `name:` tocados, 16 jobs antes y después.
  ```yaml
  on:
    push:
      branches: [main, develop]
      paths: …                        # 21 patrones, INTACTOS
    # FIND-765: `pull_request` NO lleva `paths:` a proposito — un workflow que
    # no dispara no reporta NINGUN check-run y sus contexts quedan en Pending.
    pull_request:
      branches: [main, develop]
    schedule:
      - cron: '23 7 * * 1'
    workflow_dispatch:
  ```
- **La coincidencia literal de los 3 `name:`** (el fallo de `FIND-714`: un nombre que ningún job reporta no se satisface nunca). Comparado parseando el YAML y pidiendo los contexts a la API, por `len()` y por lista de `ord()` — no a ojo:
  ```
  docs-gates.yml jobs.docs-links.name     -> "Internal links resolve"                      22 chars
  ruleset 23692587 required_status_checks -> "Internal links resolve"                      22 chars
  docs-gates.yml jobs.docs-schema.name    -> "Frontmatter schema, kind agreement, orphans" 43 chars
  ruleset 23692587 required_status_checks -> "Frontmatter schema, kind agreement, orphans" 43 chars
  docs-gates.yml jobs.docs-index.name     -> "Generated indexes are current"               29 chars
  ruleset 23692587 required_status_checks -> "Generated indexes are current"               29 chars
  ```
- **Coste medido, no estimado** - run `45771790202` (último verde completo, `06:57:23Z`, `f2e9688`): 16 jobs, **967 s de runner** (16,1 min), **10m38s de pared**. **Los 3 jobs de build son el 84 % de esos 967 s de runner** - `Python examples` 466 s (48 %), `Doc-tests` 270 s (28 %), `rustdoc` 73 s (7,5 %); los otros 13 juntos 158 s (16 %), y los 3 required (`links` 7 s, `schema` 15 s, `index` 15 s) **37 s**. **Paralelismo efectivo 1,52x** (967 s de runner en 638 s de pared) y **198 s de arranque escalonado** dentro de un solo run; la pared la manda `Python examples` (**73 %**). El repo es **público** (`private: false`), así que los minutos no se facturan: el coste es latencia y presión de cola (el límite de jobs concurrentes de la cuenta no lo expone la API: **no medido**). Y el delta no toca a todos los PRs: un PR de `docs/`, `src/` o `vantadb-*` **ya** disparaba los 16 jobs.
- **Techo declarado:** si esa latencia molesta, el filtrado fino va **dentro** de los 3 jobs de build con su `if:` + un job de diff de paths **fail-closed** — nunca en el disparador. No se hace ahora porque añade un job, un `fetch-depth: 0` y una superficie donde un diff fallido apagaría el gate de rustdoc/doctests en silencio.
- **El contrato de 13/13 NO queda cerrado en este fichero, y el residual es mayor que el hueco que cierra.** **10 de los 13 contexts salen de `ci-rust.yml`**, que conserva su `pull_request.paths` (22 patrones) y **no** es escribible acá por conflicto de carril. Fuera de `ci-rust.paths` quedan **1281 ficheros (54,5 %)**, y **957 de ellos están bajo `docs/`** - como `ci-rust.yml` no lista `docs/**`, **un PR solo-docs reporta los 3 contexts de este fichero y sigue dejando los 10 de `ci-rust` en `Pending`**: el caso más frecuente del repo **no** queda arreglado, queda mejor. Fuera de la **unión** de los dos filtros quedan **248 (10,5 %)**: `dev-tools/**` 48, `examples/**` 38, `skills/**` 26, `evals/**` 25, `benchmarks/**` 21, `assets/**` 16, `fuzz/**` 12, `.github/**` 11, `embeddings/**` 8, `vhs/` 7... esos dejan los **13** en `Pending` y ahora además queman 16 jobs. Ganancia neta: **178 ficheros** que solo `ci-rust` cubría (`integrations/**` 81, `vanta-proxy/**` 61, `benches/**` 27, y 9 de raíz: `build.rs`, `deny.toml`, `osv-scanner.toml`, `rust-toolchain.toml`, `release-plz.toml`, `.gitleaks.toml`, `.secretlintrc.json`, `.secretlintignore`, `.config/nextest.toml`) pasan a reportar los 13. **Corrección de una delegación falsa:** el alcance decía que `FIND-762` "mide" `ci-rust.yml`; verificado que **no** - `FIND-762` es *"el `pre-push` formatea con stable y `ci-rust.yml:117` con nightly"* y no tiene task file. Los 10 contexts filtrados **no los mide nadie**: necesitan fila propia.
- **Verificación:** `actionlint` **exit 0** en `docs-gates.yml` y en `ci-gate.yml` (baseline previo también 0; local v1.7.12, CI pinea 1.7.7) · parseo YAML: `on.pull_request` = `{branches: [main, develop]}` **sin** `paths`, `on.push.paths` = 21 intactos, **16 jobs** · los 3 contexts coinciden por code points · `ci-gate.yml` **no se tocó**: el `REQUIRED` (19 = 18 del ruleset de `main` + rustdoc) no había que ajustarlo.
- **Lo que NO se pudo verificar, y se declara:** **no se puede abrir el PR de prueba** ni disparar un `pull_request` desde acá, así que el contrato real (`gh pr checks` sin ningún `Expected` a los 10 min) queda **sin observar** — se verificó la causa (el filtro ya no existe) y la coincidencia de nombres, no el efecto en un PR vivo. Tampoco se observa la primera corrida con el filtro quitado; los 967 s / 10m38s son de un run que **ya** corría los 16 jobs. El commit es **local, sin push**.
- **NOTICED BUT NOT TOUCHING:** (1) `docs/dev/operations/CI_POLICY.md:799-800` dice que `docs-gates` corre en PRs "que toquen docs, scripts o workflows" - ahora solo es cierto en `push`. Es deuda **creada por este cambio** y editarlo es seguro (el job `actionlint` solo compara el **conteo de ficheros** de `:16`, 20 == 20; no lee triggers), pero el alcance duro de esta tarea lo prohíbe (`FIND-752` en vuelo). (2) La red de `docs-gates` en `develop`, con fecha: run `45804272736` (`10:45`, `ab3dae3`) -> rojo en 3 jobs (el gate de `FIND-763` cazó `public documentation for create_snapshot links to private item is_mutable_after_snapshot`, exit 101 en 57 s; más `Internal links resolve` y `Generated indexes are current`); run `45821094074` (`12:35`, `3a7e225` = HEAD de `develop`) -> **success en los 16**. El árbol **volvió a verde**; el rojo no es condición vigente. Lo que sí queda: cualquier rojo futuro aparecerá ahora en **todos** los PRs, no solo en los de docs.
- **Review P2-01 (contexto fresco, `vanta-review`, report-only) -> `changes-required` y luego `approve`.** 4 Blocking, **todos en el registro y ninguno en el YAML** ("correcto, mínimo, sin jobs nuevos, sin `name:` tocados, `push` intacto"). Corregidos acá: B-1 (`246`/`180` eran **248**/`178`: mi `git ls-files --exclude` no coincide con minimatch en 2 ficheros), B-2 ("fuera de `ci-rust` = 426" era **1281**, con **957 en `docs/`** - el residual estaba subestimado 5,2x y cambia la conclusión), B-3 (la delegación a `FIND-762` era falsa), B-4 (faltaba esta sección de review); más M-1 (`inmergeable` = sin bypass), M-3 (paralelismo 1,52x, 198 s de arranque, cola como riesgo no medido), M-5 (la foto "rojo ahora mismo" estaba caducada), L-1 y L-4. **M-2 no aplicado**: sincronizar `CI_POLICY.md` es seguro pero está prohibido por el alcance.

### El mismo filtro, el fichero de al lado: `paths` fuera de `pull_request` en `ci-rust` (`FIND-770`)
- **Fecha:** 2026-11-26
- **Objetivo:** `FIND-765` cerró **3** de los 14 contexts required de `develop` y dejó el residual declarado (`:1131`): los otros **10** salen de `ci-rust.yml`, que conservaba `on.pull_request.paths` (22 patrones). Fuera de esa lista quedaban **1280 de 2353 ficheros tracked (54,4 %)** — **959 de ellos bajo `docs/`**. Un PR solo-docs **no arrancaba** este workflow: sin check-run, esos 10 contexts quedaban en `Expected` para siempre. Es el deadlock de `FIND-714`/`FIND-765`, en la capa del disparador.
- **La decisión NO se copia del precedente, se recalcula — porque los jobs de este fichero son los caros.** Medido en el run `45821093876` (`3a7e225ad`, push a `develop`, success, el más reciente que corrió los 3 tests): **9062 s de runner en los 20 jobs que corrieron** (el fichero tiene 24; 4 reportaron `skipped`) y **1h09m35s de pared** (12:35:36Z → 13:45:11Z). Los 3 `Tests` required solos: **5670 s** (Windows **3426**, macOS **1586**, Linux **658**) y no arrancan hasta que `fmt`+`clippy`+`secret-scan` terminan — de hecho empezaron a los 12m28s. Aceptar el coste entero (opción b) = **69 min y 9062 s por PR solo-docs**, contra 0 s de hoy pero con 10 contexts en `Pending`: el remedio peor que la enfermedad. Descartada por número, no por intuición.
- **Lo que se hizo (opción a), que es el "techo declarado" que este mismo documento ya había escrito** en `:1130` ("el filtrado fino va **dentro** de los jobs con su `if:` + un job de diff de paths"): `paths` fuera de `on.pull_request`, `on.push` con sus **24** patrones **intactos**, y el filtro adentro. Job nuevo `rust-scope` (fail-open, misma política que `wasm-scope`/`FIND-725`: si no es un PR, si la base no se resuelve, si el diff falla o si el job no termina bien, **corren los gates**) publica `rust=true|false` desde un `git diff --name-only --no-renames -z base..HEAD` contra un `grep -E` que **espeja `on.push.paths`**.
- **Una condición, nueve jobs omitidos — y no por casualidad:** `clippy` se gatea con `rust`, y los **9** jobs que lo llevan en `needs` (tests Linux/Windows/macOS, embeddings, coverage, miri, asan, experimental, release-combo) se omiten **por dependencia**, no por 9 `if:` copiados. `workflow-syntax §jobs.<job_id>.needs`: *"If a job fails or is skipped, all jobs that need it are skipped"*. `semver-checks` y `public-api-snapshot` (30 y 45 min de nightly, PRs contra `main`) no dependen de `clippy` y llevan guard propio.
- **YAML final** (extracto, `ci-rust.yml`):
  ```yaml
  # FIND-770: `pull_request` NO lleva `paths:` a proposito. Un workflow que no
  # arranca no reporta NINGUN check-run: sus checks quedan en `Pending` ...
  pull_request:
    branches: ["main", "develop"]

  jobs:
    rust-scope:
      name: Rust Scope (PR paths)          # outputs: rust: ${{ steps.changed.outputs.rust }}
      # el resto del script: fail-open en cada branch (no-PR / sin base / fetch
      # fallido / diff fallido) y la decision final, que NO es un `if grep`:
      #   rc=0
      #   grep -qE "$PATTERNS" <<< "$changed" || rc=$?
      #   case "$rc" in 0) rust=true ;; 1) rust=false ;;
      #                 *) warning + rust=true ;; esac
    clippy:
      needs: [rust-scope]
      if: >-
        !cancelled() && (needs.rust-scope.outputs.rust == 'true' ||
        needs.rust-scope.result != 'success')
  ```
  `!cancelled()` no es decorativo: sin una función de status en el `if:`, un `needs` omitido **siempre** omitiría el dependiente y el guard nunca se evaluaría (mismo motivo documentado en `wasm-test`, `FIND-725`).
- **Contrato de los 14/14, nombre a nombre** (YAML parseado con `pyyaml`, no a ojo; ruleset `23692587` leído por API):

  | context required | job | donde | PR solo-docs |
  |---|---|---|---|
  | `Format Check` | `fmt` | ci-rust | **corre** (23 s) |
  | `Clippy Lints` | `clippy` | ci-rust | `skipped` |
  | `Tests (Linux)` | `test` | ci-rust | `skipped` |
  | `Tests (Windows)` | `test-windows` | ci-rust | `skipped` |
  | `Tests (macOS)` | `test-macos` | ci-rust | `skipped` |
  | `MSRV Check (1.95.0)` | `msrv` | ci-rust | **corre** (114 s) |
  | `Experimental Crates Check` | `experimental-check` | ci-rust | `skipped` |
  | `Security Audit` | `audit` | ci-rust | **corre** (36 s) |
  | `Miri (UB Detection)` | `miri` | ci-rust | `skipped` |
  | `Dependency Policy Check` | `deny` | ci-rust | **corre** (32 s) |
  | `Internal links resolve` | `docs-links` | docs-gates | corre (sin `paths` desde `FIND-765`) |
  | `Frontmatter schema, kind agreement, orphans` | `docs-schema` | docs-gates | idem |
  | `Generated indexes are current` | `docs-index` | docs-gates | idem |
  | `Generate API reference (rustdoc)` | `rustdoc` | docs-gates | idem |

  **14/14 con job que los reporte. 0 `name:` duplicados** (un `name:` repetido serían dos check-runs para un context: `FIND-714` por otra puerta, y es el motivo por el que se rechazó la opción "jobs no-op" que `FIND-765` ya había rechazado). `skipped` = 'Success' y no bloquea el merge aunque el check sea required: `docs.github.com/en/pull-requests/reference/status-checks` (*"A job that is skipped will report its status as 'Success'"*) + `…/workflow-syntax §on.<push|pull_request>.<paths>` (*"checks associated with that workflow will remain in a 'Pending' state"*, que es el bug que esto cierra).
- **Coste medido del arreglo:** un PR solo-docs (`rust=false`) corre **12 de 24 jobs**: **427 s medidos** en el run de referencia (`fmt` 23, `MSRV` 114, `audit` 36, `deny` 32, `machete` 70, `OSV` 9, `minimal-versions` 111, `secret-scan` 25, `wasm-scope` 7) **+ 3 jobs que ese run no ejecutó** (`adr-gate` ~10 s, `wasm-test` ~120 s, y el `rust-scope` nuevo ~15 s) => **~570 s**, un **6,3 %** de los 9062 s. Pared ~4 min (antes: 0 s y **10 contexts en `Pending` para siempre**).
- **El precio, declarado:** 6 de los 10 contexts se reportan `skipped` **sin medir** en un PR solo-docs. Eso es lo que firma la opción (a) — y es el mismo precio que ya cobraba el filtro, sólo que antes la moneda era el deadlock. Los 4 que corren son justamente los baratos; `clippy` y los tests caros siguen midiendo **siempre** que el PR toque un fichero que el build lea (`Cargo.toml`/`Cargo.lock` incluidos, así que un PR de Dependabot **nunca** se salta `clippy`: el comentario de `FIND-472` sigue siendo cierto, y quedó escrito al lado).
- **Techo declarado:** (1) la lista de patrones del `rust-scope` es un **espejo a mano** de `on.push.paths`: divergen si alguien añade un patrón a `push` y no al `grep`. Se compensa siendo estricto — el espejo es la **unión** (24, no los 22 del PR: `.cargo/**` y `.github/actions/rust-setup/**` eran sólo de `push`), así que un PR que toque `.cargo/**` hoy **no** disparaba nada y con esto dispara los gates. Cambio de comportamiento declarado, en la dirección estricta. (2) Sobre `pull_request` el `git diff base..HEAD` **no** arrastra la base: `base.sha` es la punta de la rama base y `HEAD` es el commit de merge de prueba, así que el diff trae **sólo** el cambio del PR (el sobre-corrido que sí existe es el inverso: si la rama del PR **fusionó la base dentro de sí misma**, esos ficheros ya forman parte del cambio del PR). (3) **`FIND-765` llamó "fail-closed" al job de diff, y esto es fail-open.** No es un descuido: la política contraria está **escrita y razonada** en este mismo fichero (`wasm-scope`, `FIND-725`) — *"a false positive costs ~2 min; a false negative loses coverage silently"* — y para un context **required** un diff fallido que apaga el gate produce un verde **vacío**, que es peor que gastar runner. Se sigue `FIND-725`, no la palabra suelta del precedente.
- **Verificación (mecánica):** `actionlint` **exit 0** (local v1.7.12; baseline previo también 0) · YAML parseado: `on.pull_request` = `{branches: [main, develop]}` **sin** `paths`, `on.push.paths` = **24** intactos, 24 jobs, 0 `name:` duplicados · la **ERE del `rust-scope`** validada con **46/46 casos** ejecutando `grep -E` de verdad sobre la regex **extraída del workflow** (24 paths que deben disparar, 17 que no, 6 trampas de prefijo: `src-tauri/` no casa `src/`, `Cargo.tomlx` no casa `Cargo.toml`, `docs/src/` no casa `src/`) · conteo real sobre `HEAD`: **2353 tracked, 1073 dentro, 1280 fuera (54,4 %), 959 bajo `docs/`** · `check-docs.mjs` exit 0 · `check-links.mjs` exit 1 por **3 enlaces rotos preexistentes** (`ADR-0066` → `../../tasks/FIND-756.md` ×3 y un snapshot del historial), ninguno de esta tarea. **No se corrió `just verify`**: el carril es CI, no compila (ni un `.rs` tocado).
- **Lo que NO se pudo verificar, y se declara:** **no se puede abrir el PR de prueba** ni disparar un `pull_request` desde acá, así que el contrato vivo (`gh pr checks` sin ningún `Expected` a los 10 min) queda **sin observar**: se verificó la **causa** (el filtro ya no existe en el disparador) y la **coincidencia nombre-a-nombre**, no el efecto en un PR real. Tampoco se observó la **primera** corrida con el filtro quitado (`rust-scope` no ha corrido nunca). Los 9062 s / 1h09m35s son de un run que **ya** corría los 24 jobs. El commit es **local, sin push**.
- **NOTICED BUT NOT TOUCHING:** (1) **`docs/dev/operations/CI_POLICY.md:803-804` ahora dice lo contrario del código** — *"El mismo problema **sigue abierto** en `ci-rust.yml` (`FIND-770`): sus 22 patrones dejan fuera 1281 ficheros y 10 de los 13 contexts"*, y ya es falso por los tres lados (los 22 patrones de PR no existen, son 24 en `push`; los 10 contexts ya se reportan; 14, no 13). **Texto de reemplazo para el carril dueño:** *"En `pull_request` tampoco hay filtro de `paths` en `ci-rust.yml` (`FIND-770`): el filtro se movió a un job de scope que omite los jobs caros con `if:` (`skipped` = success, cuenta como required satisfecho). `on.push` conserva sus 24 patrones. Un PR solo-docs corre ~12 de 24 jobs (~570 s) y reporta los 10 contexts."* — no se aplica acá porque `CI_POLICY.md` está **fuera** de la lista de escritura de esta tarea y `FIND-752` es su dueño en vuelo (y su task file no menciona `770`: el handoff no le llega solo). (2) `check-links.mjs` está **rojo en `develop`** por `ADR-0066` → `../../tasks/FIND-756.md` (el fichero llega como `?? docs/dev/tasks/FIND-756.md`, sin commitear): un rojo que ahora aparecerá en **todos** los PRs porque `Internal links resolve` ya es required y ya dispara. Es del carril de docs-gates, no de éste. (3) `concurrency: cancel-in-progress: true` (nivel workflow) ahora alcanza también a los PRs solo-docs: un push durante la ventana **cancela** el run y un required cancelado no es `skipped`, es **ausente** — la clase de `FIND-764`/`FIND-771`, con más superficie.
- **Para `FIND-762`/`FIND-764` (wave siguiente, esperan este fichero):** `FIND-762` (fmt stable vs nightly) toca la **misma** zona del `fmt` de `ci-rust.yml` — **no cites números de línea del Backlog (`:117`) ni de acá: `grep -n "toolchain: nightly" .github/workflows/ci-rust.yml`** (el primero es el de `fmt`; medido hoy en **`:208`**). `FIND-764` (cancelación en vuelo) tiene ahora un dato nuevo: la ventana de este workflow cubre los PRs solo-docs, que antes no lo arrancaban; y un `rust-scope` cancelado **no** deja los contexts en verde, los deja ausentes. **Este fichero queda libre para las dos**: `ci-rust.yml` no vuelve a tocarse acá, y las zonas nuevas son el bloque `on:` (**3-61**) y el job `rust-scope` (**64-160**).
- **Deuda de índice, declarada:** `gen-index.mjs --check` está **rojo**, pero por drift ajeno a esta tarea (`docs/index.md:141` desalineado en las filas de ADR-0011/0012/0014, y `ADR-0066` llegó como fichero nuevo de otro carril). El único aporte propio es `docs/dev/tasks/FIND-770.md`. `--write` está **prohibido** en este contrato: lo corre el orquestador con el resto del wave.
- **Review P2-01 (contexto fresco, `vanta-review`, una ronda) -> `changes-required`, 0 Blocking.** No encontró puerta al deadlock ni camino fail-closed en el YAML, verificó **verbatim** las dos semánticas que lo sostienen (`status-checks` y `workflow-syntax §jobs.<job_id>.needs`), los 14 contexts con **un** job cada uno, `on.push.paths` byte-idéntico y `continue-on-error` 6→6; **reprodujo todas las cifras** (9062 s / 1h09m35s / 5670 / 427 / 572 / 54,40 % / 959 / 12 de 24) sin discrepancias. Aplicados en el commit de seguimiento: **M1** (la cita de `:1131` no era verbatim: `13`/`acá`, no `14`/`ahí`; más la nota de que 1281/957 se midieron sobre 2351 ficheros), **L1** (9062 s es la suma de los **20** jobs que corrieron), **L2** (el techo sobre `base.sha` estaba mal razonado — el diff **no** arrastra la base), **L3** (tres referencias de línea ya estaban mal en el mismo commit: `fmt` en `:208`, `on:` 3-61, `rust-scope` 64-160) y **L4** (el extracto omitía las 4 líneas del here-string + `rc=2`). **M2 no aplicado** (ver `CI_POLICY.md` arriba, con el texto exacto de reemplazo).
- **Commit:** este commit + el de seguimiento de la review P2-01 (`ci-rust.yml` + task file + esta entrada + fila del Backlog retirada).

### Los seis binarios fuera del `default-filter`, contados: 118 de 154 tests no tienen lane (`FIND-752`)
- **Fecha:** 2026-11-26
- **Objetivo:** el `default-filter` de `.config/nextest.toml` excluye seis binarios por nombre (documentado y deliberado). Lo que nadie había medido es **cuántos tests hay ahí ni si algún lane sano los ejecuta**. Sin ese número, la exclusión es una caja negra que tranquiliza: desde fuera, "corre en la certificación semanal" y "no corre en ningún sitio" se ven igual.
- **Resultado — inventario medido** (`cargo nextest list -p vantadb --ignore-default-filter --run-ignored all -E 'binary(benchmark_internal) or binary(benchmark_datasets) or binary(cli_tests) or binary(concurrency_parity) or binary(snapshot_certification) or binary(security_audit)'`): **154 tests** → `benchmark_internal` 1 · `benchmark_datasets` 1 · `cli_tests` 96 · `concurrency_parity` 5 · `snapshot_certification` 45 (56 con `--features failpoints`, las de su lane) · `security_audit` 6.
- **Resultado — el veredicto, con `gh` en la mano:**

  | Binario | Tests | Lane | Último resultado real | Veredicto |
  |---|---:|---|---|---|
  | `benchmark_internal` | 1 | `certification.yml` → `other_heavy` | run `45598671538`: **failure en el step TBH-01, antes de los tests**; 0 success / 36 failure en 30 d | **no corre** |
  | `benchmark_datasets` | 1 | idem | idem | **no corre** (y en local vuelve en verde si falta GloVe-100) |
  | `cli_tests` | 96 | idem | idem | **no corre** |
  | `concurrency_parity` | 5 | `certification.yml` → `memory_concurrency` | run `45598671538`: **success**; 36 success / 0 failure / 3 skipped | **corre** 5/5 — el `#[ignore]` es condicional (`not(feature = "rocksdb")`) y la lane pasa `--features rocksdb` |
  | `snapshot_certification` | 56 | `snapshot-certification.yml` fases 03/04/05 | run `45802050950` (26/11): **success**; 39/48 en 30 d | **corre parcial**: 42/56; **14 no corren** |
  | `security_audit` | 6 | **ninguno** | nunca; `git log -S"security_audit" -- .github/workflows` → 0 | **no corre** |

- **El número que faltaba: 118 de 154 tests (77 %) sin lane que los ejecute** — 96 `cli_tests` + 14 de `snapshot_certification` (4 `export_format_*`, **`find319_child_flag_ignores_empty_values`** — el caso de `FIND-738` —, 5 `vantafile_*`, 4 `wal_*`) + 6 `security_audit` + 1 `benchmark_internal` + 1 `benchmark_datasets`.
- **Los tres estados, separados** (es la parte que el ticket pedía y la que se confundía): (1) **corre en otro lane y pasa** → `concurrency_parity` 5/5 y `snapshot_certification` 42/56; (2) **corre y falla** → ninguno de los seis, porque `other_heavy` falla **antes** de correr tests; (3) **no corre en ningún sitio** → los 118. El rojo de `other_heavy` es 0 success / 36 failure en 30 días (39 runs programados: 36 failure, 2 cancelled, 1 in progress al leer), y muere en `Verify required benchmark datasets (TBH-01)`: la corrección de `FIND-328` (descargar antes del gate) está en `develop` **552 commits por delante de `main`**, y el `schedule` corre `main`.
- **Corrección de una premisa del ticket:** `snapshot_certification` **no** depende de `certification.yml` — tiene lane propia (`snapshot-certification.yml`, 39/48 verde en 30 d). Su agujero es otro y más fino: el selector de las fases (`test(snapshot) or test(pending_restore) or test(schedule)`) matchea **42 de 56**, no el binario.
- **Entregable:** tabla publicada en `docs/dev/operations/CI_POLICY.md` §2c, con el comando de cada cifra y la regla nueva ("toda exclusión nueva entra en esta tabla con el lane que la corre"). Evidencia completa en `docs/dev/tasks/FIND-752.md`.
- **No se tocó** `.config/nextest.toml` ni `.github/**` (auditoría, no arreglo). Cuatro propuestas quedan como texto en el task file, sin registrar: cablear `security_audit` (P-1), ensanchar el selector de snapshot (P-2), separar `cli_tests` del gate de dataset (P-3) y registrar que la lane programada mide `main` (P-4).
- **Verificación:** inventario 154 y 42/56 medidos con los comandos de arriba · agregado por job de los 39 runs programados vía `gh api .../runs/<id>/jobs`, base `event == schedule` y fecha de lectura declarada · `check-links` 0 · `check-docs` GATING all clear · `gen-index.mjs` **no ejecutado** (prohibido por el contrato de la tarea; drift se regenera al cierre de wave).
- **Review P2-01 (contexto fresco, `vanta-review`) → `changes-required`, 1 Blocking real y corregido:** `concurrency_parity` **sí corre 5/5** — `test_triple_backend_parity_validation` es `#[cfg_attr(not(feature = "rocksdb"), ignore)]` (`tests/concurrency_parity.rs:32`) y la lane pasa `--features rocksdb`; la fila decía "no corre" con un lane verde detrás, justo el error inverso al que la tabla denuncia. El **119 pasó a 118**, y de paso corrigió un `memory_concurrency` 35→36 y una línea de runs no reproducible (37 failure → 36 + 1 in progress). Los conteos, los 14 nombres y el root cause a nivel de step resistieron la re-ejecución.
- **Commit:** este commit (CI_POLICY + task file + esta entrada + fila del Backlog retirada)

### El gate required deja de morir en vuelo, y el step publica cuánto midió (`FIND-771`)
- **Fecha:** 2026-11-26
- **Objetivo:** desde `FIND-763` (`1a318fa91`) el context `Generate API reference (rustdoc)` es **required** en `develop` (14 contexts) y en `main` (19), verificado por API. El workflow que lo produce seguía con `cancel-in-progress: true` (la directiva que `FIND-764` documentó para `ci-rust.yml`), así que un push dentro de la ventana del run mataba el job más caro del repo.
- **La ventana, medida:** run `45821094074` = **13m08s** (`12:35:36Z` → `12:48:44Z`), y **13m05s de esos 13m08s son el job rustdoc**; el resto de los 16 jobs termina en **≤ 4m10s** (`Doc-tests`, `12:35:39`→`12:39:49`). Con cache caliente el **job** baja a **1m13s–1m29s**, pero el run lo marca el job más lento: **4m00s** y **10m38s** medidos (`45832678767` / `45771790202`); se cita el peor del día (13m08s).
- **La frecuencia, honesta:** los **12** pushes a `develop` de hoy (00:12:15 → 13:48:08) dejan **11 huecos** — 12m29s · 14m29s · 36m40s · 49m21s · 49m31s · **1h07m51s** · 1h12m32s · 1h13m29s · 1h23m54s · 2h39m53s · 3h15m44s. **1 de 11** cae dentro de la ventana y **1** queda al borde por 81 s; **mediana 1h07m51s**. No es constante, pero **ya se materializó una vez hoy**.
- **Qué deja una cancelación (premisa corregida en review, con la API en la mano):** el run `45802050777` (push 10:30:58) mató `Generate API reference (rustdoc)` a las **10:45:46**, tras **6m01s** corriendo (arrancó 10:39:45), cuando llegó el push de las 10:45:27 (`45804272736`). **El context NO queda ausente ni en `Expected` eterno:** `gh api .../commits/337ee796.../check-runs` devuelve `Generate API reference (rustdoc)` → `completed` / **`cancelled`** (los 61 check-runs de ese SHA están todos `completed`). Es decir: hay un **no-success reportado**, y el daño se mide en la superficie donde ocurrió (corregido en la 2ª ronda: en `develop` **no hay merge que bloquear**): el HEAD de la rama queda con un `cancelled` que `ci-gate.yml:66` lee como fallo, 6m01s de rustdoc tirados, y un commit cuyo gate de doc **nunca midió** (la clase de `FIND-764`, ahora encima de un required). En un PR la cancelación se resuelve sola con el run siguiente.
- **Decisión (A) — `cancel-in-progress: ${{ github.event_name == 'pull_request' }}`, opción (iii):** el grupo es `${{ github.ref }}`, y ese ref significa cosas distintas por evento. En `pull_request` es `refs/pull/N/merge`, que GitHub **reconstruye en cada push**: el head revisado siempre trae su run nuevo, así que cancelar el viejo no pierde ningún context y ahorra hasta 13 min por fix-up. En `push` el ref es la rama y el SHA queda en la historia: no hay run nuevo que reporte por él, así que **no se cancela**. **Rechazada (i)** (`false` en todo) porque mete la cola de 13 min en los PRs sin comprar nada — el pre-mortem (a) servido tal cual. **Rechazada (ii)** (identidad del run en el grupo) porque deja correr N runs sin límite: un burst de 3 pushes triplica `doc-examples` (466 s) y `doctests` (270 s) para reportar SHAs que ya nadie va a mergear.
- **Decisión (B) — el verde que se puede auditar:** el step del gate publica en `$GITHUB_STEP_SUMMARY` el tamaño del árbol de doc (**directorios con `index.html` bajo `target/doc`**, lib + bin) y **0 warnings**, con `RUSTDOCFLAGS=-D warnings` explicado como lo que es: el primer lint **aborta** el step, así que llegar al summary prueba el 0. Y una aserción `test "$DOCS" -gt 0`: un 0 es **rojo**, no "ok" — el pre-mortem era un summary que siempre dice "ok" sin contar nada. Alcance declarado: `cargo doc` **acumula** doc entre invocaciones, así que el número es el de la superficie publicada, no "crates compiladas en este step"; se quitó además el `-not -path 'target/doc/src/*'`, que a `-maxdepth 2` no podía casar nada.
- **Verificación (mecánica):** `actionlint` **exit 0** (baseline previo 0; acepta la expresión) · `concurrency` parseado = `{"group":"${{ github.workflow }}-${{ github.ref }}","cancel-in-progress":"${{ github.event_name == 'pull_request' }}"}` · step en el índice **2 de 7** (no se movió), `env` del step = `{"RUSTDOCFLAGS":"-D warnings"}`, `env` del job **sin** `RUSTDOCFLAGS`, claves `name,env,run` (sin `continue-on-error`) · **16 jobs**, **0** `name:` duplicados · `on.pull_request` intacto (`{"branches":[main,develop]}`, sin `paths` desde `FIND-765`) · `name: Generate API reference (rustdoc)` **intacto** (`:549`, `ci-gate.yml:58` lo compara por string) · el bloque `run:` **extraído del YAML con `js-yaml`** (no retipeado) y ejecutado en bash con `cargo` sombreado sobre un `target/doc` fabricado: `Doc directories: **3**`, summary escrito, **exit 0**; con `target/doc` vacío: `**0**` y **exit 1**.
- **Lo que NO se pudo verificar, declarado:** la prueba viva de la ventana — **no se disparan dos pushes reales** desde acá (push = acto del owner). Se verificó la **causa** (la expresión quedó puesta y el YAML la parsea así), el **modo de fallo histórico** (`completed/cancelled` en `337ee796`) y el razonamiento por evento, no una cancelación futura. Tampoco se corrió `cargo doc` (carril CI sin compilar, otro carril compilando): el workspace declara **8** entradas en `members` (`Cargo.toml:786-798`), así que el orden del número es ~8-10 y lo publica el primer run.
- **Techo declarado:** en `push` GitHub mantiene **uno en curso + uno pendiente** por grupo (`queue: single`, default): un tercer push cancela el **pendiente**, cuyo SHA ya está superado por el que lo cancela. Para que cada push de un burst reciba su run existe `concurrency.queue: max` (hasta 100 pendientes), no usado hoy. Y los 0 warnings son de **rustdoc**: `RUSTDOCFLAGS` no deniega los de `rustc`.
- **NO se toca** `ci-rust.yml` (`FIND-770`, que commitó `2b282eed7` en su propio carril) ni el `name:` del job.
- **Review P2-01:** `vanta-review`, contexto fresco, **dos rondas**, `changes-required` las dos veces y **todos los hallazgos cerrados**; en la 2ª el YAML quedó aprobado **sin cambios** ("approvable as-is") y lo que se corrigió fue la prosa → 3 Blocking + 3 Medium + 2 Low, **todos cerrados** en la misma ronda (la premisa del "context ausente", la tabla de opciones sin la expresión por evento, 80→8 members, 8→12 pushes y mediana 49m21→1h07m51, 4m03→4m10, "crates"→"doc directories", §Review incompleta y `approve` pre-escrito). Ver §Review del task file.
- **Incidente de árbol compartido (declarado):** la fila del Backlog se retiró **tres veces** — dos commits de otros carriles (`08093505a`, y el snapshot de `cecae8137`) reinsertaron la sección desde copias stale, y el primer corte (a EOF) se llevó por delante la sección de `FIND-770`; rehecho **quirúrgico** por límites de sección y verificado con `git diff -U1` (6 líneas, todas propias). Esta misma entrada quedó commiteada por el snapshot de otro carril con las cifras previas y se corrige aquí.
- **Commit:** este commit (`docs-gates.yml` + task file + esta entrada corregida). Fila del Backlog ya retirada en HEAD. Sin `gen-index`. Sin push.

### `security_audit` deja de ser cobertura imaginaria: 6 tests con lane propia y semanal (`FIND-767`)
- **Fecha:** 2026-11-26
- **Objetivo:** el binario `security_audit` (6 tests: IQL injection, auth bypass, input validation, resource exhaustion, timing attack, resumen) estaba fuera del `default-filter` (`.config/nextest.toml:68`) y **ningún** workflow lo invocaba (`git log -S"security_audit" -- .github/workflows` devolvía 0 commits **antes de este**; ahora devuelve 1). Los dos gates locales lo saltaban por nombre (`dev-tools/verify.ps1:117` en el fallback `cargo test`, `dev-tools/coverage-budget.ps1:79`). Cero ejecuciones desde que existe = un test que cuenta como cobertura sin medir nada.
- **La medición que decidió la lane** (el coste va antes que la elección): los 6 tests tardan **63-81 s** de pared entre dos sesiones (esta: 68,2 / 72,5 / 80,8 s con 4 / 8 / 1 `--test-threads`; la re-medición de la review P2-01: 62,8 / 64,7 / 76,5 s) sobre `target/debug` en Windows, y `security_audit_resource_exhaustion` solo mide **63-89 s** (10 000 puts en batch, 30 ciclos open/close, 8 hilos × 250 puts, 1 000 inserciones vectoriales). Conteo: **6 tests**. Un minuto de runner **por PR** no pasa el umbral de 30 s del contrato, así que la opción "lane por PR en `ci-rust.yml`" quedó **rechazada con número**, no por gusto.
- **La decisión:** job nuevo `security-audit` / `name: "Certification: security_audit"` en `certification.yml`, en el `schedule` del domingo 03:00 (`workflow_dispatch` también), `cargo nextest run -p vantadb --test security_audit --ignore-default-filter --profile audit --no-tests fail --locked`. `--ignore-default-filter` cancela la exclusión del `default-filter`; `--no-tests fail` convierte una selección vacía en **rojo** (el modo de fallo de `FIND-738`: 0 tests, exit 0).
- **Aislamiento frente a `FIND-766`** (que edita `other-heavy` en la wave siguiente): job **al final** del fichero (después de `fuzz-pr`), `name:` propio, sin un solo step ni `needs` compartido con `other-heavy`. Nada que colisione.
- **Sin `needs: ci-gate`, a propósito:** los heavies lo llevan para no gastar horas con `main` rojo. Éste es el **único** lane que corre estos tests y `needs: ci-gate` lo dejaría en `skipped` (que GitHub reporta como *success*) justo cuando `main` está rojo — el verde-que-no-mide que `FIND-752` midió. Coste de correrlo igual: ~70 s de tests + un build debug, una vez por semana.
- **Techo declarado:** el `schedule` corre sobre `main`, que va por detrás de `develop` (el agujero de `FIND-766`); y si la suite baja de 30 s, la lane por PR es estrictamente mejor. Ambas cosas quedan escritas en el propio YAML como upgrade.
- **Verificación (mecánica):** `actionlint .github/workflows/certification.yml` → **exit 0** (baseline previo 0) · YAML parseado con pyyaml: el job existe con `if = workflow_dispatch || schedule '0 3 * * 0'`, `name` propio, **3 steps**, **22 jobs** (antes 21), **0 `name:` duplicados** · `cargo nextest list … -E 'binary(security_audit)'` → **6 tests** · runtime medido tres veces con el binario construido, y por test individual · `check-docs.mjs` / `check-links.mjs` sobre los ficheros tocados.
- **Lo que NO se pudo verificar, declarado:** **el workflow no se disparó** (no hay `schedule`/`dispatch` disparable desde acá y el push es del owner): se verificó la causa (job presente, filtro puesto, YAML parsea, `actionlint` verde) y el runtime local, **no** el verde en runner Linux ni su tiempo ahí. El `cargo nextest list` del contrato **se lanzó y quedó 17 m 28 s en `Blocking waiting for file lock on artifact directory`** (`src/**` en edición por `FIND-758` + otros tres `cargo-nextest` sobre el mismo `target/`): se abortó para no sumar una cuarta compilación al lock. El conteo quedó verificado por dos vías — el binario (`--list` → `6 tests, 0 benchmarks`) y el `6` que `FIND-752` midió con ese mismo comando —, no por una corrida nueva de `nextest list`.
- **NOTICED BUT NOT TOUCHING → escalado (M1 de la review):** `docs/dev/operations/CI_POLICY.md:656` sigue diciendo `| security_audit | 6 | none | never ran | does not run |`, y **`FIND-752` ya está `completed`** (es ancestro del commit), así que nadie la corrige por inercia. Ese fichero **no está en la lista de escritura** de esta tarea, así que la corrección tiene dueño pendiente: la fila debe pasar a `certification.yml → Certification: security_audit | domingos 03:00`. Texto de reemplazo listo en `docs/dev/tasks/FIND-767.md` §Deuda.
- **Review P2-01 (contexto fresco, `vanta-review`, una ronda) → `changes-required`: 2 Blocking + 2 Medium + 3 Low, todos cerrados.** **B1** — el commit arrastraba la eliminación de la sección de **`FIND-757`** en el Backlog (mi script reescribió el fichero y el árbol de trabajo ya venía sin ella, quitada sin commitear por otro carril): restaurada, verificado 216 filas antes/después. **B2** — faltaba `## Review` en el task file: añadida con el dictamen. **M1** — escalada (arriba). **M2** — el cierre queda rotulado "cableado, esperando primer run". **L1** — los tiempos se publican como rango 63-81 s (la re-medición dio 62,8-76,5 s). **L2** — `swap-mb: 4096` añadido al `rust-setup`, como los otros pesados. **L3** — el task file es *orphan* en `check-docs` (no gating). Resistió sin cambios: el `run:` exacto, la guarda, el aislamiento de `other-heavy`, el conteo 6 y "único lane".
- **Commit:** este commit de seguimiento (`certification.yml` con `swap-mb` + rangos + task file con §Review + esta entrada corregida + fila de `FIND-757` restaurada en el Backlog). Sin `gen-index`. Sin push.

### El `pre-push` mide `fmt` con el instrumento de CI, y lo dice (`FIND-762`)
- **Fecha:** 2026-11-26
- **Objetivo:** `FIND-760` dejó el gate de `fmt` midiendo **el rango que viaja** (bien) pero el instrumento seguía saliendo del `PATH`: el `rustfmt` de la toolchain pineada (`1.95.0`). El job `fmt` de CI mide con la toolchain de su step de `rust-setup` — `toolchain: nightly` (`ci-rust.yml:208`, verificado con `grep -n` y lectura del bloque `:192-215`, no con el `:117` del ticket — esa línea **existe** hoy, pero ya no es el gate: es un `fi` dentro de `rust-scope`, y lo que se movió fue `fmt`, no el fichero (precisión de la review, L2). Dos instrumentos, un verde: un push podía pasar acá y fallar en CI sin que nada lo dijera. Es la clase `FIND-736`/`FIND-731` en el último gate antes de la rama compartida.
- **Medición 1 — ¿cuántos ficheros difieren hoy?** Formateando los **739** `.rs` tracked con cada `rustfmt` (`--emit stdout --edition 2021 --config skip_children=true`, comparación byte a byte de la salida):

  | Par | Difieren | Parse-fail |
  |---|---:|---:|
  | `+stable` `1.9.0-stable (8bab26f4f6 2026-07-14)` vs `+nightly` `1.11.0-nightly (c36f145719 2026-10-01)` | **0 / 739** | 0 / 0 |
  | pin `1.95.0` `1.9.0-stable (59807616e1 2026-04-14)` vs `+nightly` `1.11.0-nightly` | **0 / 739** | 0 / 0 |

  **Los tres instrumentos coinciden en todo el árbol hoy.** No había defecto materializado: había un defecto **latente y no observable** — el gate no decía con qué medía, así que el día que `rustfmt` cambie de formato el verde local seguiría pareciendo el mismo verde.
- **Medición 2 — la paridad en el lado del fallo (el que cuesta):** dos `cargo fmt --all -- --check` seguidos, con minutos de diferencia, devolvieron **el mismo fichero y el mismo diff** con las dos toolchains: primero `vantadb-mcp/tests/mcp_proxy_reconnect.rs`, después `src/storage/engine/delete.rs` (WIP **de otro carril**; el árbol cambió entre corridas, ningún fichero es de esta tarea). El instrumento no cambia el veredicto; lo que faltaba era poder **atribuirlo**. **No reproducible hoy** (review L3): esos dos WIP ajenos ya se limpiaron del árbol, así que `rustup run nightly|1.95.0 cargo fmt --all -- --check` devuelve **exit 0 en los dos** sobre árbol limpio — el mismo resultado leído al derecho; la medición que decide es la de la tabla de arriba (0/739).
- **Decisión (c): leer el instrumento de CI y medir con él cuando está, declararlo cuando no.** `fmt-range.ps1` resuelve el toolchain leyendo el job `fmt` de `ci-rust.yml` (`Get-CiFmtToolchain`, sin literal hardcodeado: un segundo sitio donde el pin puede derivar es exactamente el defecto que se cierra), mide con él si está instalado, y si no **mide igual con el del PATH y lo declara ADVISORY** — nunca bloquea, porque "no tengo nightly" no es una propiedad del commit (es el criterio del advisory de `FIND-754`). La versión de `rustfmt` se imprime en **cada** corrida (`instrument = rustfmt <versión> (<toolchain>)`), y el residual se nombra: **el `nightly` de CI no está pineado**, instala el más nuevo por run, así que "mismo canal" no es "mismo binario"; el mensaje nombra el remedio (`rustup update nightly`).
- **Un defecto propio encontrado al sondear, y corregido:** la primera versión resolvía el binario con `rustup which --toolchain <want> rustfmt` sin comprobar antes si existía. Medido: **rustup lo instala** ("syncing channel updates for 1.50.0… downloading 6 components", y el propio rustup avisa *"the missing active toolchain has been auto-installed"*), así que la sonda colgó el shell **más de 3 minutos**. En el gate eso convierte el push de quien no tenga el toolchain de CI en una **descarga** — lo contrario del advisory. Ahora consulta `rustup toolchain list` (local, offline) y **sólo después** resuelve el binario; verificado: tras las seis sondas, `rustup toolchain list` sigue con las mismas **4** toolchains (las dos que mis probes instalaron de más se desinstalaron). Segundo guardado en la misma pasada: un `rustfmt` **standalone sin `rustup`** (paquete de distro) habría hecho `command-not-found` — una dependencia que el gate **no tenía** antes de esta tarea; ahora se comprueba `Get-Command rustup` y sin él se mide con el del PATH + ADVISORY. Esa rama queda **probada por construcción y parseo**, no ejecutada: en esta máquina `rustup` existe y el script prepende `~/.cargo/bin`.
- **Prueba de dos caras:** (a) *"fichero formateado con stable y no con nightly → el gate local falla igual que CI"* → **NO FABRICABLE, declarado**: con 0/739 no existe tal fichero, e inventarlo exigiría un `rustfmt` con reglas que hoy no difieren. Se probó la propiedad equivalente y medible — **un fichero mal formateado hace fallar a los dos instrumentos con el mismo veredicto y el mismo diff**, y el gate **mide con el de CI**, así que si la divergencia existiera el juez sería el de CI. (b) *"formateado con nightly → pasa en los dos"* → ✅. Sondas en `%TEMP%\opencode\fmt762\probe` (**no quedan en el árbol**):

  | Sonda | Entrada | `-Toolchain` | Instrumento impreso | Exit |
  |---|---|---|---|---:|
  | 3a | sin formatear | `stable` | `1.9.0-stable (8bab26f4f6)` | **1** |
  | 3b | sin formatear | `nightly` | `1.11.0-nightly (c36f145719)` | **1** |
  | 4a | formateado | `stable` | `1.9.0-stable (8bab26f4f6)` | **0** |
  | 4b | formateado | `nightly` | `1.11.0-nightly (c36f145719)` | **0** |
  | 5 | formateado | `1.50.0` (ausente) | ADVISORY + mide con el del PATH | **0** |
  | 6 | `src/lib.rs` (real) | *(default)* | `1.11.0-nightly` — **leído del workflow** | **0** |

  La sonda 6 es la que prueba el contrato: **sin** pasar `-Toolchain`, el instrumento impreso es nightly, el que `Get-CiFmtToolchain` leyó de `ci-rust.yml`. Las seis dieron el mismo veredicto bajo `pwsh` 7 **y** `powershell.exe` 5.1.
- **Incidente de encoding (medido, no cosmético):** la primera versión escribió `—` dentro de strings. `powershell.exe` 5.1 —el fallback de `find_pwsh`— decodifica el `.ps1` sin BOM como ANSI, el em dash se vuelve `”`, y PowerShell lo interpreta como **delimidador de string**, con **dos desenlaces medidos** (review M1): (i) **error de parseo** ruidoso — el fixture mínimo de 3 líneas da **2 errores** por `ParseFile` y exit **1** por `-File`; mi primera versión del script dio **4** por esa vía y HEAD daba **0**; (ii) **verde falso silencioso** — cuando el mojibake no rompe el parse, solo altera el string: salida destrozada con **exit 0** (medido por la review). Las dos desaparecen con ASCII puro (`non-ascii bytes: 0`) y parsea con **0 errores en ambos motores**.
- **Qué se detecta cuando deje de ser 0:** el gate imprime el instrumento en cada corrida y lo repite en el `ok` final; un rojo de CI que el local no reproduce se atribuye leyendo esa línea contra el log del run. Ya no hay verde anónimo.
- **Techo declarado:** (1) el `nightly` de CI no está pineado, así que la identidad total no se puede cerrar desde local, sólo nombrar — pinearlo es del carril dueño de `ci-rust.yml`, que esta tarea **no** toca; (2) el local mide el **rango** y CI el **árbol**: diferencia intencional de `FIND-760`; (3) un toolchain instalado pero demasiado viejo para `--edition 2021` da rojo por la razón equivocada — inalcanzable con el toolchain que CI declara hoy (`nightly` >= stable actual).
- **NOTICED BUT NOT TOUCHING:** `RULES.md` §10 citaba `ci-rust.yml:123` en **dos** sitios (el bullet `Must` y el `Por qué`, `:218`): la primera pasada de esta tarea arregló solo uno y **afirmó que estaban los dos** — la review P2-01 lo cazó (**B1**) y el segundo se corrigió al cerrar. Hoy el `diff` y la afirmación coinciden (`1 1` en `RULES.md`, `0` ocurrencias de `ci-rust.yml:1`). Nada más se toca fuera de la lista de escritura.
- **Verificación (mecánica):** `grep -n "toolchain: nightly" .github/workflows/ci-rust.yml` → primera ocurrencia **`:208`** dentro del job `fmt` (`:192`), gate `cargo fmt --check` (`:214`) · medición **739 × 2 pares → 0 diffs / 0 parse-fail** · sondas **1,1,0,0,0,0** con el instrumento esperado en cada una, bajo los dos motores · `bash -n .githooks/pre-push` → **0** · `[Parser]::ParseFile` → **0 errores** (pwsh 7 y PS 5.1), `non-ascii bytes: 0` · `Select-String 'ci-rust.yml:1' docs/dev/workflow/RULES.md` → **0** tras B1 · `git diff --numstat docs/dev/Backlog.md` → **0 6** · `check-links.mjs` → **0** (`broken markdown links: 0`, 3593 internos) y `check-docs.mjs` → **0** (el task file sale como *orphan*, igual que los de `FIND-757/767/770/771` en vuelo: informativo, no gate) · `gen-index` **NO** ejecutado (prohibido por el contrato).
- **Review P2-01 (contexto fresco, `vanta-review`, una ronda) → `changes-required`, 2 Blocking + 2 Medium + 4 Low, todos cerrados en este cierre.** Lo que **resistió** (importa tanto como lo que cayó): reprodujo la medición **completa** (739 `.rs` × 3 instrumentos, 343 s, `diff=0` en ambos pares y `parseFail=0`), **intentó fabricar** la divergencia de la cara (a) con dos ficheros sintéticos y 38 constructos y **no pudo** — el "no fabricable" quedó confirmado por un tercero, no aceptado por mi palabra —, reprodujo las sondas 3a/3b/4a/4b exactas, verificó con un stub de `rustup` que el gate **no instala** nada (solo `toolchain list`; ni `which` ni descarga) y que el guard de `rustup` ausente es *load-bearing* (`& rustup` sin rustup lanza `CommandNotFoundException` bajo `ErrorActionPreference=Stop`), y confirmó `bash -n` 0, hook `5 +0` solo comentarios, Backlog `0 6` y las tres citas del workflow (`:192`/`:208`/`:214`). **B1** (afirmé haber reemplazado `ci-rust.yml:123` y el `diff` no lo respaldaba: quedaba vivo en `RULES.md:218`) y **B2** (`status: completed` sin §Review) corregidos; **M1** re-atribuido con el fixture medido (hay **dos** desenlaces, no uno); **M2** asumido: esta entrada ya viajó en `4fa4d9fc0`, un commit de otro carril (`FIND-767`) cuyo snapshot se llevó el working copy completo — el plan de `RULES.md` §11 (blob desde `HEAD` + mi sección) quedó sin efecto, y revertirlo sería reescribir un commit ajeno; **L1** y **L4** quedan como techo escrito en el script (ancla al primer `toolchain:` del job, y solo la línea `^rustfmt ` como versión), **L2** y **L3** corregidos arriba.
- **Commit:** este commit lleva `dev-tools/fmt-range.ps1` (instrumento + guardas de `rustup`/`-like`/versión), `.githooks/pre-push` —**solo comentarios**—, `RULES.md` §10 (las **dos** citas) + task file + esta entrada (correcciones de la review) + fila del Backlog retirada (**6 líneas, 0 inserciones**). Sin `gen-index`. Sin push. **`ci-cd.md` ya no lo commitea esta tarea por primera vez:** su entrada viajó en `4fa4d9fc0` (ver §Review M2) y lo que viaja acá es la corrección posterior; el fichero estaba limpio contra `HEAD` al empezar este cierre, así que se edita y commitea normal.

### La lane de snapshot deja de elegir 42 de 56: el selector pasa a ser el binario y cada fase prueba `listed == executed` (`FIND-768`)
- **Fecha:** 2026-11-26
- **Objetivo:** las fases 03/04 de `snapshot-certification.yml` seleccionaban **por nombre de test** (`-E 'test(snapshot) or test(pending_restore) or test(schedule)'`). Con `--features failpoints` el binario tiene **56** tests y ese selector elegía **42**: los 14 restantes existen, compilan y nunca se ejecutaban — 4 `export_format_*`, `find319_child_flag_ignores_empty_values` (el caso que `FIND-738` tuvo que correr a mano), 5 `vantafile_*` y 4 `wal_*`. La lane **estaba verde** (39/48 runs en 30 días), así que el hueco era invisible por construcción: no sabía cuántos tests había elegido.
- **Por qué se cubren los 56 en vez de justificar los 14:** `find319_child_flag_ignores_empty_values` **es** comportamiento de snapshot (`FIND-319` es el espejado recursivo de `keyspaces/`). Escribir "excluido por no ser de snapshot" habría sido una razón falsa; el contrato admitía las dos vías y ésta es la única honesta.
- **La decisión (selector):** fases 03/04 → `-E 'binary(snapshot_certification)'`. Se conserva `--test snapshot_certification`, así que el `-E` es explícito y no depende de que nadie borre el `--test`.
- **La aserción, que importa más que el fix:** `run_phase` cuenta la población con `nextest list` **antes** de correr y la compara con el JUnit que produce la fase; si difieren, la fase se pone roja y la línea `listed=N executed=N coverage=...` queda en `artifacts/snapshot-certification/listed-vs-executed.txt` (una por fase; las siete sólo en un run verde, porque `set -e` aborta el step en el primer rojo, que es el contrato de la lane desde su origen). La población se cuenta **del target, no del `-E` de la fase**: `coverage=full` en 03/04, `coverage=scoped` en 01/02/05/06/07. Si se contara con el mismo `-E` del run, un selector estrecho encogería **los dos lados** y la comparación seguiría verde — el mismo agujero con una aserción decorativa. `--no-tests fail` (ya presente) sólo cubría la selección **vacía**, que no es este caso.
- **Los dos números:** binario con `--features failpoints` = **56** (medido por `FIND-752`, Windows); selector viejo = **42**; los 14 del set-diferencia, nombrados uno a uno en el task file. Después del cambio el número autoritativo **deja de publicarse a mano**: la fase 03 lista los 56 del target y la 04 lista **59**, porque `failpoints,encryption` habilita **3** tests gateados por `encryption` (`tests/core/snapshot_certification.rs:2915`, `:3297`, `:3327`; `encryption` no está en los defaults). El conteo real de cada fase, en la plataforma de CI, lo emite `listed-vs-executed.txt` — intentar derivarlo por escrito es exactamente el error que este ticket corrige.
- **Verificación (mecánica):** `actionlint .github/workflows/snapshot-certification.yml` → **exit 0** · YAML parseado (`yaml.safe_load`): triggers `push, pull_request, workflow_dispatch`, job `snapshot-linux`, 5 steps, `permissions: contents: read`, `timeout-minutes: 90`, bloque `run:` de 3612 B extraído · `bash -n` sobre **ese bloque**, no sobre una copia → OK · el bloque real ejecutado con un `cargo` falso en tres escenarios: población 56 / ejecutados 56 → las **siete** fases verdes y exit 0; población 56 / selector que elige 42 (**el hueco de este ticket**) → `03-certification-plain: population is 56 test(s) but 42 executed.` y exit 1, con las fases `scoped` todavía verdes (la aserción no da falsos positivos); selección vacía → `nextest list exited 0 selecting 0 test(s).` y exit 1.
- **No se pudo verificar, declarado:** (1) **el workflow no se disparó** — `workflow_dispatch` exige la rama por defecto y no hay push, así que el verde real lo publica el primer run; (2) la re-medición local de `cargo nextest list` se **abortó a los 10 minutos**, bloqueada en `artifact directory lock` con dos carriles Rust vivos y sin una línea de salida — los números son los medidos por `FIND-752` con el mismo comando y las mismas features (`target/find752-snap-fp-all.txt` = 56, `find752-snap-fp-filter.txt` = 42, set-diferencia = los 14 nombres). `dev-tools/verify.ps1` tampoco se corrió: el carril es CI y no toca ni un `.rs`.
- **Coste:** 14 tests extra × fases 03 y 04. Son `export_format_*`, `vantafile_*`, `wal_*` (formato/roundtrip) más un spawn hijo: ninguno de la clase de `test_snapshot_consistent_under_concurrent_writes`, que ya corría. El `slow-timeout` por test (180 s) y el budget de 90 min no cambian.
- **Incidente de árbol compartido (declarado):** el primer corte de la fila del Backlog se hizo sobre una copia del working tree que **ya venía sin** las filas de `FIND-757` y `FIND-764` (otro carril las había commiteado). Detectado con `git diff --numstat` (18 borrados en vez de 6) y rehecho desde `git show HEAD:` retirando **sólo** las 6 líneas de `FIND-768`: el diff final es `0 6`. Y esta entrada se perdió **una vez** antes de commitear: otro carril escribió `ci-cd.md` desde su propio buffer y el fichero volvió a `HEAD` sin ella; se reconstruyó y se commiteó de inmediato.
- **Review P2-01:** `vanta-review`, contexto fresco, una ronda (tier **fast** por glob) → **`changes-required`**: 1 High + 2 Medium + 4 Low, cerrados o declarados. Re-ejecutó por su cuenta `actionlint` (0), el `diff` del bloque `run:` real contra el del harness (**0 líneas**), los escenarios A/B/C con `bash -eo pipefail`, los conteos 56/42 con `comm` del set-diferencia, y `check-links`/`check-docs`. El **High** era de este mismo cierre: el task file anunciaba dictamen en §Review antes de que existiera. El **Medium** material: «56 of 56» era falso para la fase 04 (**59**). El otro Medium: `ci-cd.md` arrastraba la entrada de `FIND-764` sin commitear de otro carril (resuelto commiteando `HEAD` + esta sección). El diseño de la aserción **no** cambió: el revisor lo confirmó **reproduciéndolo**, no leyéndolo. Techo aceptado: `coverage=full|scoped` vive en el call site, así que un futuro `run_phase 03 scoped '<estrecho>'` reabriría el hueco, y el harness que lo cazaría no se puede commitear (`dev-tools/**` está prohibido por el ticket).
- **NOTICED BUT NOT TOUCHING:** `cancel-in-progress: true` en `push` dentro de esta lane (`snapshot-certification.yml:68`) es la clase de `FIND-764`, y ahora es la única lane que carga los 56 — merece fila propia.
### El suite que nunca corrió: la concurrencia deja de matar runs de `push` (`FIND-764`)
- **Fecha:** 2026-11-26
- **Objetivo:** `ci-rust.yml` declaraba `cancel-in-progress: true` a nivel de workflow con `group: ${{ github.workflow }}-${{ github.ref }}`. En `push` ese ref es la rama: el run cancelado es el **único de ese workflow** que va a reportar por ese SHA, y el SHA se queda en la historia. O sea: commits integrados cuyo suite completo nunca se ejecutó, y el resumen dice `cancelled`, que no distingue "lo cancelé yo" de "el diff rompía algo".
- **El caso medido, con la causa separada de la coincidencia** (`cd7d8c5f7`, integrado en `develop`; el run es `45794331830`, **`cancelled`**, `09:41:37Z` -> `10:31:14Z` = **49m37s**):
  - **`Tests (Windows)` — cancelado a los 35m23s, causa ATRIBUIDA.** Murió a las `10:31:13Z`, **15 s** después de que existiera el push siguiente (`337ee7963`, `10:30:58Z`), y la anotación de su check-run nombra el mecanismo: *"Canceling since a higher priority waiting request for CI: Rust — Build & Lint + Tests-refs/heads/develop exists"* (`gh api .../check-runs/139828474272/annotations`).
  - **`Tests (Linux)` — cancelado a los 17m53s (`09:55:50Z` -> `10:13:43Z`), causa NO ATRIBUIDA.** Murió **compilando** `vantadb_py`, sin `error:` ni `test result`; su anotación es la genérica `The operation was canceled.` Y **no había nada que lo matara**: entre `09:41:37Z` y `10:30:58Z` no existe **ningún** run de `ci-rust` en ninguna rama (`gh api "repos/…/actions/runs?created=2026-11-26T09:00:00Z..2026-11-26T11:30:00Z"` -> sólo esos dos).
  - **Corrección de la premisa del ticket, medida:** el brief decía "lo canceló el push siguiente, 49 min después". Eso es cierto para **Windows**, no para **Linux**, que murió **17m21s antes** de que ese push existiera. Son **dos** cancelaciones con **una** causa conocida, y el resumen del run escribe la misma palabra para las dos. El hallazgo queda **más** fuerte, no menos: hay un segundo modo de fallo (`cancelled` sin causa) que este cambio **no** toca, y por eso la lista de SHAs de abajo se publica como registro.
  - Frecuencia del día: **1 de 9** runs de `develop`.
- **Qué deja una cancelación (segunda premisa del brief, corregida con la API):** `gh api "repos/ness-e/Vantadb/commits/cd7d8c5f7/check-runs?per_page=100"` -> `total_count: 61`, **todos `completed`**: **53 `success` · 5 `skipped` · 2 `cancelled` · 1 `failure`**. Los contexts **no** quedan ausentes. El `failure` es `Generated indexes are current` (otro workflow, `09:41:50Z`) y este commit reproduce ese rojo (§Deuda del task file). Sobre el aviso de que un `rust-scope` cancelado deja contexts ausentes: `rust-scope` nació en `FIND-770` (`2b282eed7`), aún **no** empujado a `origin/develop`, así que **no se pudo observar** — provocar una cancelación está prohibido por el contrato. Declarado, y deja de importar con este fix.
- **La ventana y la cadencia, medidas** (9 runs de hoy, `gh run view <id> --json jobs,createdAt,updatedAt`): duración del **run** 24m13s-**69m35s** (**mediana 39m32s**) — el `Tests (Linux)` sólo tarda 9m10s-17m53s, pero el run lo marcan Windows/macOS. 8 huecos entre pushes: 49m31s · 2h39m53s · 3h15m44s · 1h23m54s · 1h20m20s · **49m21s** · 1h27m58s · 36m40s (**mediana 1h22m07s**).
- **Decisión (c) -> `cancel-in-progress: ${{ github.event_name == 'pull_request' }}`:** el grupo es `github.ref`, y significa cosas distintas por evento. En `pull_request` es `refs/pull/N/merge`, que GitHub **reconstruye en cada push**: el head revisado trae su run nuevo, así que cancelar el viejo no pierde ningún context y ahorra una espera entera por fix-up. En `push` el ref es la rama y no hay run de reemplazo -> no se cancela. Es la misma opción (iii) que `FIND-771` (`edcd0fb65`) eligió para `docs-gates.yml`: se reusa el criterio, no se reinventa.
  - **Coste, contado sobre los mismos datos:** de los **8** huecos, **1** (49m21s) cae dentro del run anterior -> ese push habría esperado, sin perder nada; los otros 7 llegaron con **12m27s-2h36m12s** de margen sobre el `updatedAt` del anterior. Los PRs **no esperan**: su grupo es otro ref.
  - **Rechazada (a) "no pushear con un run en vuelo":** no tiene gate y el fallo es mudo - es el pre-mortem servido. Queda escrita como `Verify` de comportamiento en `RULES.md` §12, no como arreglo.
  - **Rechazada (b) "marcar el SHA como no verificado":** produce una lista que envejece en el mismo commit que la escribe y no impide la siguiente cancelación. Se hace **además** - la lista de abajo es el contrato mecánico - pero como registro; la cancelación **sin causa** de Linux demuestra que hay un segundo modo de fallo que el fix no cubre.
  - **Rechazada (i) `false` en todo:** serializa también los fix-up del **mismo PR** (mismo ref `refs/pull/N/merge`): un push de corrección esperaría hasta **69m35s** para reportar sobre un head que ya nadie va a mergear.
  - **Rechazada (ii) identidad del run en el grupo:** N runs sin límite; un burst de 3 pushes a `develop` = 3 x (Windows ~57m + macOS ~26m + Linux ~11m) de runners para reportar SHAs ya superados.
  - **Los 5 bloques `concurrency` de job** (`secret-scan`, `fmt`, `clippy`, `semver-checks`, `public-api-snapshot`) llevaban `cancel-in-progress: true` y contradecían §12. Con el grupo de workflow serializando el ref son **inertes hoy** (sólo un run por ref ejecuta jobs), así que no eran un defecto vivo — pero eran una vía latente y una contradicción escrita. Se les puso la misma expresión: 5 líneas, cero cambio de comportamiento, y §12 pasa a verificarse con un `grep` sobre el fichero entero.
- **Techo declarado:** en `push` GitHub mantiene **uno en curso + uno pendiente** por grupo (`queue: single`): un tercer push cancela el **pendiente**, cuyo SHA ya está superado por el que lo cancela. En `ci-rust.yml` **1 de 8** huecos cae dentro del run anterior —medido— y **0 de 7** pares consecutivos lo habrían hecho —**derivado, no medido** (8 huecos dan 7 pares). `concurrency.queue: max` (hasta 100 pendientes) queda documentado y **no usado**: con runs de 24-69 min, encolar más de uno es encolar SHAs muertos. `workflow_dispatch` y `schedule` evalúan la expresión a **false**: no cancelan un run **en curso**, pero eso **no** protege el slot pendiente (`queue: single` lo desplaza diga lo que diga el flag) y un `workflow_dispatch` sobre una rama comparte `refs/heads/<rama>` con sus push.
- **La lista de SHAs, publicada (el contrato de la tarea).** Último SHA con `Tests (Linux)` **ejecutado y verde**: **`3a7e225ad`** (`45821093876`, 10m58s, `12:48:04Z`->`12:59:02Z`).

  | SHA | Run | `Tests (Linux)` |
  |---|---|---|
  | `4af909977` | `45727034307` | ejecutado, success - 10m06s |
  | `f5c027f0e` | `45732896745` | ejecutado, success - 9m10s |
  | `0094f0f6a` | `45750538900` | ejecutado, success - 9m50s |
  | `f2e968807` | `45771789995` | ejecutado, success - 12m51s |
  | `ebc83ffa9` | `45782445975` | ejecutado, success - 12m34s |
  | **`cd7d8c5f7`** | `45794331830` | **cancelado a los 17m53s - nunca ejecutó un test** (causa no atribuida) |
  | `337ee7963` | `45802050750` | ejecutado, success - 12m27s |
  | `2f8ea4d76` | `45815405021` | ejecutado, success - 9m54s |
  | `3a7e225ad` | `45821093876` | ejecutado, success - 10m58s (**último verde**) |

  Posteriores a `3a7e225ad` en `origin/develop`: `49ced681e` y `c8e73e412` **no tienen run** - sus ficheros no están en `on.push.paths`, así que el workflow no se dispara. Es un **tercer** estado (no medido, por diseño) que el resumen tampoco distingue, y se declara en vez de contarse como verde.
- **Verificación (mecánica):** `actionlint .github/workflows/ci-rust.yml` -> **exit 0** (baseline previo 0) · `js-yaml` -> workflow `{"group":"${{ github.workflow }}-${{ github.ref }}","cancel-in-progress":"${{ github.event_name == 'pull_request' }}"}` y los **5** jobs con la misma expresión · `grep -n 'cancel-in-progress'` -> **7** líneas con la cadena: **6 directivas** (workflow + 5 jobs) y **1** mención en el comentario, **0** con el valor `true` (la `Verify` de §12 pasa) · **24** jobs, **0** `name:` duplicados, **`sameNames=true`** contra `HEAD` (`ci-gate.yml` los compara por string) · `git diff -U0` del YAML = sólo las 6 directivas y el comentario · `RULES.md` §12 con `Must`/`Must not`/`Por qué`/`Verify`/`Techo` · `git diff --numstat docs/dev/Backlog.md` = **`0 6`** (sección propia, 1 fila) · `check-links.mjs` **0 broken** (3602 links) y `check-docs.mjs` **GATING all clear** · `gen-index` **NO** ejecutado (prohibido por el contrato; consecuencia en la deuda del task file).
- **No se pudo verificar, declarado:** la prueba viva -que el run de un push ya no muera- la publica el primer push real: **provocar una cancelación está prohibido** por el contrato y el push es acto del owner (Regla 7). No se corrió ningún `cargo` (carril CI, sin compilar: hay 2 carriles Rust en vuelo). El caso `rust-scope` cancelado no se observó (§ arriba).
- **Deuda bloqueante, cross-lane:** `gen-index --check` está **rojo** (`[docs/index.md] "### Task files - 272" -> expected 275`) y lo estará mientras haya carriles en vuelo: el drift son **task files sin commitear** de otros carriles (`FIND-757.md`, `FIND-758.md`, `FIND-769.md` al cerrar — la lista cambia con cada carril), así que regenerar acá hornearía trabajo ajeno y el contrato de la tarea **prohíbe** `gen-index`. `Generated indexes are current` es **required**: el primer push de este commit saldrá rojo ahí hasta que el orquestador regenere al cierre del wave — el mismo `failure` que ya arrastra `cd7d8c5f7`.
- **NOTICED BUT NOT TOUCHING:** `FAQ.md:26-30` describe `cancel-in-progress` en dos formas (`true` en CI/PR, `false` en release) y **falta la tercera** - la expresión por evento, que hoy es la forma de `docs-gates.yml` y `ci-rust.yml`. Fuera de la lista de escritura. Texto de reemplazo: *"`<expresión>` (gates con `push`): cancela en `pull_request` -el ref `refs/pull/N/merge` se reconstruye en cada push- y no cancela en `push`, donde el SHA no tiene otro run de ese workflow que reporte por él."*
- **Review P2-01 (contexto fresco, `vanta-review`, una ronda) -> `changes-required`: 3 Blocking + 5 Medium + 5 Low, todos cerrados.** Lo que **resistió** (importa tanto como lo que cayó): el mecanismo, la expresión por evento (idéntica a la de `docs-gates.yml` desde `edcd0fb65`), las 9 duraciones de `Tests (Linux)`, los 8 huecos y su mediana, "1 de 8", el último verde `3a7e225ad`, los dos SHAs sin run, y la higiene de carril (7 paths ajenos + `FIND-757/758.md` -> 0 hits propios). **B-1** — el caso estaba **mal atribuido**: `Tests (Linux)` murió 17m21s **antes** de que existiera el push que este fichero culpaba; reescrito en los 4 ficheros con las dos cancelaciones separadas y la anotación de Windows como prueba. **B-2** — 6 de las 9 duraciones de run estaban **+1:00** (bug de formato mío): máximo real **69m35s**, mediana **39m32s**; corregidas. **B-3** — §12 prohibía `true` y el propio fichero tenía **5** bloques job-level así: se les aplicó la expresión. **M-1** inventario de check-runs con el `failure` que faltaba. **M-2** el rojo de `gen-index` pasó de "no ejecutado" a deuda bloqueante. **M-3/M-4** `completed` sin commit y §Review sin "Cómo se probó" ni veredicto: cerrados con el commit y esta sección. **M-5** "0 de 7" etiquetado como derivado. **L-1/L-2** el `queue: single` desplaza pendientes y la `Verify` necesita `gh run view --json jobs`. **L-3** cross-ref en la enmienda de §1. **L-5** "único run **de este workflow**". **L-4 refutado con medición**: el newline final de `ci-cd.md` estaba presente (`EndsWith("\n")` -> `True`).
- **Commit:** `9f8bc0ffd` (`ci-rust.yml` — workflow + 5 bloques de job — + `RULES.md` §12 + task file + esta entrada + fila del Backlog retirada, `0 6`) y `4666b6467` (reparación, abajo). Sin `gen-index`. Sin push.
- **Incidente de árbol compartido (declarado, reparado):** `9f8bc0ffd` se llevó por delante **9 líneas de `docs/dev/tasks/FIND-768.md`**. `git read-tree HEAD` y `git commit` no son atómicos y el carril de `FIND-768` commiteó `4b3db3560` **en medio** — la clase exacta de `FIND-753`. El helper verificó **por contenido** lo que le pedí (mi fila ausente, §12 presente, la expresión puesta) y **no** podía ver el fichero ajeno; se detectó leyendo `git show --stat`, no el exit code. Restaurado en `4666b6467` (`+9/−0`, `ExpectPresent 'Incidente del primer commit'`). **Lección:** con tres carriles vivos, el `--stat` de lo commiteado es parte de la verificación, no un adorno.
- **Una exención de hook, declarada:** el commit se hizo con `SKIP=markdownlint-cli2`. El hook del env de `pre-commit` (v0.23.2) marca `Failed` con `Linting: 0 files` —los cuatro `.md` están bajo `docs/dev/**`, que la propia config de `.github/markdownlint-cli2.yaml` excluye— mientras la **misma** invocación, misma config y mismos ficheros, da **exit 0 / 0 issues** con v0.24.2. No es contenido mío: es el gate sin ficheros que lintar. Los demás gates del hook corrieron (`actionlint` ok, `pre-commit: gates passed`).

### El lane que nunca ejecutó un test: datasets separados y el `schedule` pasa a medir `develop` (`FIND-766`)
- **Fecha:** 2026-11-26
- **Objetivo:** el job `other_heavy` de `certification.yml` era **un solo step** que empezaba pidiendo el dataset de benchmark. Sin dataset, moría ahí y los tests que venían después quedaban `skipped` — que el resumen del run no distingue de "no había nada que correr". El resultado, contado por `FIND-752` y **re-medido al cerrar**: **0 success / 37 failure** en **39 runs programados** (la fila decía 36), y en los 36-37 los steps `Download benchmark datasets` y `Run remaining heavy tests` en **`skipped`**. Nunca se ejecutó un test.
- **La segunda capa, probada con la API (no con la teoría).** Los tres últimos runs programados (`45800950632`, `45598671538`, `45388973797`) tienen los mismos steps: `failure Verify required benchmark datasets (TBH-01)` → `skipped Download benchmark datasets` → `skipped Run remaining heavy tests`. **Ese step ya no existe en `develop`**: `FIND-328` lo renombró a `Verify required benchmark dataset (TBH-01, GloVe-100)` y lo movió después de la descarga. Que los runs sigan ejecutando el nombre viejo **demuestra** que el `schedule` corre el YAML de `main`, 552 commits por detrás: el fix del dataset estaba escrito y el lane no lo miraba. Es `FIND-741` (verificar contra un artefacto stale) con un calendario encima.
- **Los tres cambios, en orden de valor:**
  1. **`cli_tests` (96 tests) fuera del gate de datasets, y en fase propia.** Job `other-heavy` → ahora `"Certification: other_heavy (tests, dataset-free)"`; fases `01-vantadb-cli-tests` (**sólo** `cli_tests`: una cifra por fase sólo prueba algo si la fase es un binario, review H1), `02-vantadb-dataset-free` (los otros 11 binarios `vantadb`, entre ellos `benchmark_internal`), `03-vantadb-lib-hnsw` (`index::core::tests::concurrent_insert_preserves_hnsw_invariants` — el path que el filtro viejo no matcheaba, review B1), `04-server` (`mcp_integration`, `e2e`, `benchmarks`, `server`) y `05-mcp` (`mcp_tests`). Ninguno lee `data/benchmark`. **`benchmark_internal` entró acá y se corrigió de paso el supuesto de la fila:** parecía dataset-bound y no lo es — genera su propio corpus de 10k (`tests/benchmark_internal.rs:40`, cero referencias a `data/benchmark`).
  2. **El dataset tiene job propio.** `benchmark-datasets` → `"Certification: benchmark_datasets (GloVe-100 + its consumer)"`: cache + descarga + gate `TBH-01` + `benchmark_datasets` (el **único** test que lee `data/benchmark`, 9 referencias). Un GloVe faltante ahora pone rojo un job **con nombre de dataset** en vez del job que contiene 120+ tests. **Sin `needs:` en ninguna dirección**: un `needs:` habría dejado los tests `skipped` — reportado como **success** por GitHub — justo cuando falta el dataset, que es el pre-mortem (b) del ticket.
  3. **El `schedule` mide `develop`.** El cron de GitHub **sólo** dispara sobre la rama default, así que lo hace el checkout: `ref: ${{ github.event_name == 'schedule' && 'develop' || github.ref }}` en los dos jobs, más un step `Assert which tree this lane measures` que en `schedule` **falla** si el árbol no es `develop`. Una expresión de `ref:` puede estar mal en silencio; la aserción convierte "medimos `main` otra vez" en un rojo.
- **La aserción de no-vacuidad (`listed == executed`, patrón `FIND-768`):** cada fase lista su población con `nextest list` **antes** de correr y la compara con su JUnit. `--no-tests fail` sólo cubre una selección **vacía**, no una **parcial** (`FIND-738`); sin el conteo, la lane podía volver a estar verde sin ejecutar nada. `target/nextest/other-heavy/listed-vs-executed.txt` (artefacto, 30 días) es la prueba: una línea por fase, emitida por el run que midió.
- **Dos cosas que estaban a ojo y se verificaron con nextest real (0.9.133, proyecto de 2 tests en `%TEMP%`):** (a) el formato de `nextest list` es `binary::test_name` — la regex de `FIND-768` (`'^[^[:space:]]+::[^[:space:]]+ '`) casa **una vez por línea**, no cero, que es lo que la habría dejado roja para siempre; (b) el JUnit vive en `target/nextest/<profile>/junit.xml` **también** con `--cargo-profile release`, que es la ruta que la lane lee. Las dos se habían copiado sin comprobarlas.
- **Verificación (mecánica, todo ejecutado):** `actionlint .github/workflows/certification.yml` → **exit 0**, después de un incidente propio (abajo) · YAML parseado (`js-yaml`): **23** jobs, `schedule` = 3 crons, **0** `name:` duplicados, los dos jobs nuevos **sin** `needs`, ambos `checkout` con la expresión de `develop` · `bash -n` de los **4** bloques `run:` extraídos del YAML → exit 0 · **el bloque `run:` real** (no una copia) ejecutado en tres escenarios con un `cargo` falso que delega en **cargo-nextest 0.9.133** sobre un proyecto de prueba: **A** población 2 / ejecutados 2 → **5** fases `listed=2 executed=2` y exit **0**; **B** población 2 / ejecución estrechada a 1 → `01-vantadb-cli-tests: population is 2 test(s) but 1 executed.` y exit **1**; **C** población 0 con selector lleno → `nextest list exited 0 selecting 0 test(s) with a full selector.` y exit **1**; **D** el step del dataset, nextest real → exit **0** · la aserción de árbol probada en los tres casos que importan: `schedule`+`main` → **roja**, `schedule`+`develop` → verde, `push`+`main` → verde.
- **Incidente `actionlint` (bloqueó el `pre-commit` de todos los carriles; cerrado).** El hook llamaba `actionlint` **sin argumentos**, y así lee **stdin**: los "ok" del día eran un gate que no linteaba nada. Corregido por el owner a `actionlint .github/workflows/*.yml`, este fichero lo hizo **crashear** (`exit -1`, sin mensaje). No era YAML (`-verbose`: `Found 0 parse errors`): con `-shellcheck=` pasaba a exit 0, o sea el crasher es el **shellcheck embebido**, y bastaba con el tamaño del script — 136 líneas **con** los `#` de prosa → crash; 101 sin ellos → exit 0. Arreglo: la prosa del step se movió a comentarios YAML **encima** del step y el `run:` quedó con **cero** líneas de comentario (verificado en los 4 bloques). Ninguna aserción cambió: A/B/C/D corren sobre el bloque real extraído del YAML.
- **No se pudo verificar, declarado:** **el workflow no se disparó**. `workflow_dispatch` exige la rama pusheada y el push es acto del owner (Regla 7). Y el `schedule` **no** sirve de atajo: un cron ejecuta el YAML de la rama default, así que hasta que esto llegue a `main` el domingo seguirá corriendo la versión de un solo job — la única forma de ejercitarlo antes es un `workflow_dispatch` sobre `develop` (que es lo que la propia evidencia de arriba demuestra: los runs programados ejecutan nombres de step que sólo existen en `main`). Lo que sí se puede afirmar hoy: el mecanismo de conteo funciona contra nextest real (A/B/C) y el árbol no puede ser `main` sin ponerse rojo. Tampoco se corrió `cargo` sobre el repo: carril CI, un carril Rust en review y **6,8 GB** de disco.
- **Cuánto se desbloquea, contado de fuente:** **0 de 98** antes (los del contrato de la fila: 96 `cli_tests` + 2 benchmarks). Después: **283** `#[test]` seleccionados entre los dos jobs —**282** ejecutables tras el único `#[ignore]`—, o sea los 98 de la fila **más 185** (`server` 48, `mcp_tests` 123, certificación/otros 13, lib 1) que estaban dentro del mismo `skipped` del step y que ninguna fila había contado. El número autoritativo es el artefacto del primer run.
- **Costo:** el split duplica el build del harness de `vantadb` release: el job de datasets compila para 1 test. Se aceptó porque el build cacheado por `Swatinem/rust-cache`/sccache comparte clave, y porque la alternativa (`needs:` o el test dentro del job de tests) devuelve justo el defecto que se está arreglando: 98 tests rehenes de una descarga.
- **Techo declarado:** sólo estos dos jobs hacen checkout de `develop`. **El resto de `certification.yml` sigue midiendo `main`** en `schedule` (chaos, mutation, benches, analyze): 20 jobs con la misma clase de defecto. No se tocan acá por blast radius — `analyze` **pushea** un commit de baseline y desde un checkout de `develop` ese push iría a `develop` (Regla 7) — y quedan como deuda del task file, no como cambio silencioso. La `needs: ci-gate` sigue en los otros 9 jobs de certificación, que se vuelven `skipped`-como-success con `main` en rojo; `other-heavy` y `security-audit` (`FIND-767`) ya no.
- **Review P2-01:** `vanta-review`, contexto fresco, una ronda (tier **fast** por glob: `docs/dev/**` + CI) → **`changes-required`: 2 Blocking + 2 High + 3 Medium + 2 Low**, todos cerrados o declarados. Los dos Blocking/High que importan: **B1** la fase de la lib seleccionaba **cero** tests (`index::tests::…` en vez de `index::core::tests::…`: el `cargo test --lib` viejo era un filtro substring que matcheaba 0 y salía 0, así que ese test tampoco había corrido nunca) — arreglado y verificado contra `src/index/core.rs:3,152`; **H1** con una cifra por fase agregada sobre 11 binarios, vaciar `cli_tests` seguía verde — `cli_tests` pasó a fase propia; **H2** el perfil `audit` del repo mata el test a los 180 s y exige leak-timeout, sobre binarios que nunca corrieron bajo nextest — el perfil se re-declara en el job con `--config-file` (600 s, sin leak-timeout) porque `.config/nextest.toml` es prohibido. Los Medium: §2c afirmaba "runs" para una lane sin runs (→ "wired to run", "no run yet"), "el primer cron de domingo" era **falso** (el cron ejecuta el YAML de `main` hasta el merge), y los conteos de fase estaban stale. Low: la fase `scoped` de `structured_api_v2` partía de una premisa falsa (nextest ya excluye los `#[ignore]` de `list` y del JUnit) → eliminada; 45 min del step de dataset → 90. Lo que el revisor confirmó **sin cambios**: expresión de `ref:` en los cuatro triggers, `--ignore-default-filter`, ruta del JUnit con `--cargo-profile release`, regex sin doble conteo, `PIPESTATUS`, y que ningún path prohibido quedó tocado.
- **NOTICED BUT NOT TOUCHING:** `snapshot-certification.yml` lleva **la misma** regex y la **misma** ruta de JUnit que acá se verificaron - este task file es la primera evidencia real de que su `run_phase` funciona con nextest 0.9.133, pero ese fichero es de otro carril (prohibido por el contrato). Y desde este cierre hay una regla nueva que lo alcanza: **nada de prosa dentro de un `run:` de este fichero** mientras `actionlint` use ese shellcheck (136 líneas con `#` → crash; 101 sin → exit 0). `nightly.yml:5` describe `other_heavy` como un solo job "deliberately heavy, weekly"; ahora son dos.
### El contador que apagó la certificación: la población se lee del JSON de `nextest list`, y una medición rota ya no es una fase roja (`FIND-785`)
- **Fecha:** 2026-11-26
- **Objetivo:** el guard `listed == executed` que `FIND-768` puso en `snapshot-certification.yml` **abortó las siete fases** en el push `43e41f055`, sin un solo test rojo de por medio: `01-unit-plain: nextest list exited 0 selecting 0 test(s).` El artifact del mismo run lo desmiente — `01-unit-plain.listed.txt` = **5440 bytes / 42 líneas**. La lane no midió cero tests: midió cero con el patrón.
- **Dos errores deterministas en una línea:** `grep -oE '^[^[:space:]]+::[^[:space:]]+ '`. (1) `nextest list` imprime `vantadb accumulator::tests::test_accumulator_snapshot` — **package, espacio, test** —, y el `^` anclaba contra un `::` que en la primera columna nunca aparece; (2) `CARGO_TERM_COLOR: always` (`:71`) envuelve cada token en escapes ANSI que `[^[:space:]]+` absorbe. Sobre el artifact real: **42** líneas, **0** casan con el patrón, **42** con `^\S+ \S+$` una vez pelado el ANSI.
- **Por qué la comprobación de `FIND-766` no lo cazó (y por qué no se arregla con otro regex):** `-T auto` imprime `human` en un terminal y `oneline` cuando stdout es un pipe — lo dice el propio `cargo nextest list --help`. El formato **depende del entorno**, así que un conteo sobre la presentación mide cómo se imprimió, no cuántos tests hay. La población autoritativa se pide con `--message-format json` y se cuenta sobre `.rust-suites[].testcases[] | select(."filter-match".status == "matches")`: exactamente los tests que el `run` va a ejecutar (el `-E` de la fase ya está aplicado ahí, y un `ignored` llega como `mismatch`). `test-count` **no** se usa: la doc de `nextest-metadata` lo define como «tests, incluidos skipped e ignored».
- **El fallo de diseño, que importaba más que el bug:** un gate cuya **medición** falla apagaba la certificación — el modo de fallo que `FIND-768` existía para evitar, al revés. Ahora sólo aborta el caso en que no hay nada que medir (`nextest list` exit ≠ 0). Los otros dos **se distinguen** y ninguno apaga la fase: `measurement=suspect` es una medición **válida de cero** (exit 0, 0 tests contados) y `measurement=unmeasured` es el **contador roto** (exit 0 pero el JSON no se pudo leer) — el review P2-01 señaló que sin esa distinción «un cero medido» y «el contador roto» eran el mismo estado, y que un contador roto podía quedar verde de fase; ahora el artifact los separa. `listed > 0` mantiene `listed == executed` como estaba. Lo que **no** se relajó: un `run` que ejecuta un número distinto del listado sigue rojo (de menos **y** de más), y cualquiera de los dos estados no medidos es rojo si el `run` ejecuta 0.
- **Artefactos:** `.listed.json` (salida cruda de nextest, la fuente de verdad) y `.listed.txt` derivado de él con `jq` — una línea `suite test`, sin ANSI, misma forma que antes para quien lo lee a ojo. `listed-vs-executed.txt` gana un quinto campo: `measurement=counted|suspect|unmeasured`; una selección vacía deja de detectarse en el `list` y la ve el `run` (`--no-tests fail`), o sea sigue roja por la otra puerta.
- **Verificación (mecánica, ejecutada):** el `run_phase` **real extraído del YAML** (86 líneas, 3091 B — no una copia) contra un `cargo` falso y fixtures construidos **desde el artifact real** (los 42 nombres exactos, con 5 `mismatch` señuelo y una suite `skipped`): **30/30**. Casos: 42 → 42 verde en compacto y en `json-pretty` (prueba que no depende del espaciado); 0 contados / 7 ejecutados → **exit 0** con `suspect` en el artifact (el caso que apagaba la lane); JSON ilegible / 7 ejecutados → **exit 0** con `unmeasured` y `::warning`; 0/0 → rojo; 42 listados / 41 ejecutados → rojo con `population is 42 test(s) but 41 executed.`; `nextest list` exit 2 → aborta **sin invocar** el `run`; run con tests rojos → rojo; sin `jq` en el `PATH` → el step aborta con `jq not found: cannot measure the population.` (un contador ausente apaga la lane, no la deja verde). `bash -n` sobre el bloque → OK. El mismo harness contra el `run_phase` de `HEAD` da **18 fallos / 12 aciertos**, con el síntoma exacto del push: fase en rojo y `nextest run` nunca invocado. El revisor re-corrió 5 casos con `set -eo pipefail` (el harness apaga errexit alrededor de la fase, `set +e`: el bloque gestiona sus propios códigos, como el `PIPESTATUS` de `FIND-768`) y dan idéntico.
- **Un segundo límite, medido en este fichero, y no es la prosa:** `actionlint` **1.7.12** con su shellcheck embebido cuelga cuando el bloque `run:` **crece una sentencia**. Medido sobre versiones sucesivas del fichero: un bloque de 6377 B linta en 0 s y aguanta **+148 B de líneas en blanco**, pero **+1 sentencia (113 B) no termina en más de 100 s**; quitar una línea no lo recupera mientras queden más. Con 26 líneas de prosa tampoco termina (y en la primera pasada salió `-1`), pero ése no es el disparador — es la misma asíntota. Consecuencias: el porqué de `FIND-768`/`FIND-785` vive en comentarios YAML **encima** del step (como en `certification.yml`, `FIND-766`), y el cuarto estado se escribió como un `case` que sustituye **dos** compuestos por **uno** (bloque final: 6773 B, `exit 0` en 0 s) para no gastar presupuesto de sentencias. Regla para el próximo: añadir código sólo si se retira otro tanto, y verificar con `actionlint` **sin** `-shellcheck=`.
- **Contadores, medidos:** el patrón viejo sobre el artifact real (ANSI y sin ANSI) → **0** y **0**; el nuevo sobre el mismo listado en JSON → **42** compacto y **42** pretty; selección vacía → **0**.
- **No se pudo verificar, declarado:** el workflow **no se disparó** — `workflow_dispatch` exige la rama por defecto y el push es del owner (Regla 7); el primer run real es la prueba de campo. `cargo` no se corrió sobre el repo (carril CI, sin compilar): la población se verificó con el artifact del run que la midió, no re-midiéndola. Y no hay JSON de nextest **real** para las fases 01–07: los 42 nombres son reales y el esquema es el de `nextest-metadata` (`TestListSummary::parse_json`, `filter-match` con tag `status`), pero el primer listado real es lo único que confirma que nextest emite exactamente esa forma con estos selectores.
- **Techo aceptado (review M2):** en un estado no medido la aserción `listed == executed` está apagada por diseño, así que un `run` que ejecute un **subconjunto > 0** de la población real quedaría verde. Cerrarlo pediría una segunda estimación de población — el atributo `tests=` del JUnit es la candidata barata — pero su semántica (¿cuenta `ignored`? ¿retries?) no está verificada aquí, y un segundo número equivocado es peor que ninguno: se declara, no se inventa.
- **NOTICED BUT NOT TOUCHING:** `certification.yml` (`FIND-766`) lleva **la misma regex** sobre la presentación en su `run_phase` propio (`:434`), y **no** pasa `--message-format` (cuenta la salida renderizada, `-T auto`), así que el mismo contador da 0 en cuanto una de sus cinco fases corra bajo un pipe con `CARGO_TERM_COLOR` puesto — está fuera de este contrato y merece fila con el mismo `--message-format json`; hoy no ha explotado porque esas fases todavía no tienen run.
- **Incidente de carril (declarado):** mientras se cerraba esto, `HEAD` avanzó dos veces (`240e78f74` de `FIND-786`, `077bc965a` de `FIND-787`) y la sección de `ci-cd.md` que este ticket escribió quedó commiteada **dentro del commit de `FIND-786`**. Ese commit es de otro carril y no se reescribe: este cierre aporta a `ci-cd.md` sólo lo que el review cambió (estados, límite de `actionlint`, techo M2). El resto del contrato (`snapshot-certification.yml`, `FIND-768.md`, la fila del Backlog) sí viaja en este commit, con `-ExpectAbsent` sobre la fila y `-ExpectPresent` sobre las filas vecinas.

### El Secret Scan en rojo por 9 hashes que nunca cambiaron: allowlist de path, no de valor (`FIND-786`)
- **Fecha:** 2026-11-26
- **Objetivo:** `Secret Scan (gitleaks + secretlint)` reportó **9** `generic-api-key` en `embeddings/manifest.lock` (entropía 3.74-3.88), y el rojo arrastró a `skipped` los tres `Tests (Linux/Windows/macOS)` — que GitHub cuenta como required **satisfecho** (el agujero que mide `FIND-787`). Los 9 valores son los **SHA-256 de contenido** de cada `tokenizer.json`, no credenciales.
- **El fichero nunca cambió: cambió el historial.** `git diff c8e73e412..43e41f055 -- embeddings/` está **vacío** (diff neto **cero**). Los hallazgos aparecen porque `72643d9df` **borró** 2365 paths (`D=2365`) y el path se restauró **dos veces** dentro del rango — `19f759980` (`A=2363`) y `db6ad7f79` —, y gitleaks escanea **commits del rango**: las 9 líneas restauradas cuentan como **adiciones** en cada restauración. Medido con el binario del job sobre ese rango: **56 commits escaneados / 102,34 MB → 18 hallazgos**, agrupados por el report como `19f759980` → 9 y `db6ad7f79` → 9. El commit de borrado **no** produce findings: gitleaks no marca lo que desaparece. El **contenido** no cambió; el **historial** sí.
- **Qué dispara el FP, verificado (cambia el allowlist):** en el mismo fichero, `"onnx/model.onnx": "<hash de 64 hex>"` **no** se marca y `"tokenizer.json": "<hash de 64 hex>"` **sí**. Mismo tipo de valor, misma longitud, entropía parecida: el disparador es la keyword **`token` del nombre** del artefacto sumada a la entropía del hash (umbral 3.5). El `Secret` que reporta gitleaks es el hash, pero lo que hay que declarar inocuo es el **fichero**, no la forma del valor — probado en las dos direcciones: la misma línea **fuera** de `embeddings/` sigue saliendo roja.
- **La decisión que casi se equivoca (y por qué se midió):** el job no corre "un gitleaks", corre el que instala `gitleaks-action@v2.3.8`, que por defecto es **8.24.3**. En 8.24.3 la allowlist global es la **legacy** `[allowlist]`: **no** existe el array `[[allowlists]]` ni el campo `condition`, así que una tabla `[[allowlists]]` se **ignora en silencio** (medido: con ella puesta, 8.24.3 seguía reportando los 11 hallazgos de la sonda). Y en 8.30.1 las dos formas juntas son un **error fatal** (`"[allowlist] is deprecated, it cannot be used alongside [[allowlists]]"`). O sea: la migración "moderna" del config habría commiteado un arreglo aparente con el rojo intacto.
- **Y por eso la allowlist es de PATH, no de valor.** En 8.24.3 la allowlist global **no tiene `condition`**: se evalúa en **OR**. Una regex sobre el valor (`[0-9a-f]{64}`) entra sin acotar por fichero y valdría para **todo** el repo, silenciando cualquier secreto con esa forma. Se comprobó el modo de fallo: una entrada con `paths` **y** regex de línea silenció además una línea `"api_key": "sk-proj-…"` **dentro** del fichero permitido — el pre-mortem (a) servido. El "path AND regex" que estrecharía el alcance **no es expresable** en la allowlist global de 8.24.3 (sí en `[[rules.allowlists]]`, que exigiría redefinir la regla `generic-api-key` entera y perder su regex por defecto: rechazado).
- **Lo que se escribió:** una entrada en la `[allowlist]` legacy, `'''(^|/)embeddings/manifest\.lock$'''`, con el motivo, el alcance y el techo **al lado de la entrada** — no en un ticket aparte. Medido: `embeddings/manifest.lock.bak` y `embeddings/models/x/manifest.lock` **siguen** marcándose, o sea que no se desborda a hermanos ni a subdirectorios. **Borde declarado (review L2):** `(^|/)` acepta cualquier padre, así que `foo/embeddings/manifest.lock` **sí** queda cubierto; se conserva porque es el criterio del resto del fichero y porque una ruta absoluta (`--source` fuera de la raíz) dejaría de casar con un `^embeddings/…`.
- **Verificación (antes → después, con el binario del job):** `gitleaks dir embeddings` **9 → 0** (8.24.3 y 8.30.1) · `gitleaks git --log-opts c8e73e412..43e41f055` **18 → 0** sobre 56 commits escaneados (58 en el raw de `git rev-list`) y 102,34 MB, con **el mismo rango** y sólo el config cambiado · `secretlint embeddings/manifest.lock` **exit 0** ya antes, así que `.secretlintignore` no necesitó espejo (era la sospecha contraria) · nota de sintaxis: `detect --no-git` **sigue aceptado** (deprecado) en 8.24.3 y 8.30.1; la forma moderna es `gitleaks dir` y la del job `gitleaks git --log-opts`.
- **La prueba de que sigue cazando (sin ella, un allowlist es una promesa):** seis sondas en `%TEMP%` con el config final — `AKIA…` → `aws-access-token` · `sk-proj-…` → `openai-api-key` · la **misma** línea `"tokenizer.json": "<hash real>"` **fuera** de `embeddings/` → `generic-api-key` · `api_token = "<hash real>"` en un `.txt` → `generic-api-key` · `.bak` de la ruta permitida → 9 · `embeddings/models/x/manifest.lock` → 9. **6/6 detectadas**, y lo único silenciado es la copia en la ruta exacta.
- **Una trampa de la propia prueba, declarada:** la primera sonda usó el ejemplo canónico `AKIAIOSFODNN7EXAMPLE` y **no** salió — no por el allowlist, sino porque el config por defecto de gitleaks lleva `EXAMPLE` como stopword de esa regla. Con esa sonda la conclusión habría sido "el allowlist apaga todo", falsa y con evidencia aparente a favor. La prueba buena exige un valor **no** de ejemplo.
- **Techo declarado:** el allowlist cubre el **fichero entero**, así que un secreto pegado a mano en `embeddings/manifest.lock` no se detectaría. Se acepta porque es generado y cada valor se recomputa contra el artefacto; queda escrito junto a la entrada. **Y el formato legacy está deprecado, no roto:** la `[allowlist]` suelta sigue valiendo en 8.30.1 (verificado: parsea y da 0 ahí también); el error fatal aparece sólo si se añade `[[allowlists]]` **sin** borrar la legacy, así que la migración —el día que se quiera la forma estrecha `condition = "and"` + regex de línea, inexpresable en 8.24.3— tiene que ser atómica.
- **No reproducible acá, declarado:** `gitleaks dir .` sobre la raíz no termina en tiempo razonable en este disco (`target/` son **52 GB / 120.563 ficheros**, `embeddings/models/` 8 GB de binarios); se abortó. La medición se hizo donde el hallazgo vive **y** con el mecanismo real del job (rango de commits), que es el que produjo el rojo.
- **Review P2-01:** `vanta-review`, contexto fresco, una ronda → **`changes-required`: 1 High + 3 Medium + 4 Low + 4 nits, todos cerrados**. El veredicto separó las dos cosas: *"el cambio técnico (`.gitleaks.toml`) está **aprobado y verificado**; el cierre documental no"*. **H1** era el gate: `completed` con `## Review` vacío → poblado aquí y en el task file. **M1** la Deuda decía que la `[allowlist]` suelta rompe en 8.30 y **contradecía** esta entrada (medido: parsea y da 0; el fatal es sólo al convivir con `[[allowlists]]`) → corregido. **M2** `detect --no-git` **sí** existe en 8.24.3 y 8.30.1 (deprecado) → corregido. **M3** los 18 no eran "borrado + restauración" sino **dos restauraciones** (`19f759980` → 9, `db6ad7f79` → 9, las dos `A`); el borrado no produce findings → corregido. **L1** `19f759980` restauró **2363**, no 2365 (`D=2365` es el borrado). **L2** `(^|/)` no es "ruta exacta": `foo/embeddings/manifest.lock` también se silencia → **declarado** en el config y acá, se conserva por consistencia con el resto del allowlist. **L3** `FIND-787` **no existe** como fila (0 ocurrencias en `HEAD` y `HEAD~1`: la que apareció en un working tree intermedio nunca se commiteó) → las referencias ya no afirman que haya fila. **L4** blanco al final del Backlog (`git diff --check`) → eliminado. Nits: 116→131 líneas de `.gitleaks.toml`, "el **contenido** no cambió / el **historial** sí", 56 commits **escaneados** por gitleaks (58 en `rev-list`), y cada rango de entropía etiquetado con su fuente. **Resistió sin cambios, re-ejecutado por el revisor:** que la action sea v2.3.8 y fije 8.24.3, que 8.24.3 ignore `[[allowlists]]` en silencio, que 8.30.1 aborte con las dos formas juntas, el anclaje, la no-vacuidad 6/6, los números 9→0 / 18→0 / 102,34 MB / `secretlint` 0, la higiene de carril y las tres alternativas descartadas como **bien** rechazadas.
- **NOTICED BUT NOT TOUCHING:** `docs/` está en la allowlist **entera** desde antes de esta tarea — cualquier secreto bajo `docs/` no se detecta. Es la misma clase de defecto, con blast radius mayor (26 ficheros citan ese allowlist) y fuera del contrato de esta fila: queda como el siguiente a revisar. Y la semántica **`skipped` == required satisfecho** es el otro extremo de este rojo: con el `Secret Scan` verde, `skipped` deja de ser la vía de escape **de este** fallo, no del siguiente. Al cerrar acá no tiene fila propia en el Backlog (verificado); la registra el carril que lo arregle.

### Los dos jobs rojos del gate de artefactos eran de invocación, no de artefactos: el gate mentía desde hacía cinco semanas (`FIND-789`)
- **Fecha:** 2026-11-26
- **Objetivo:** `RELEASE: Verify — Artifacts live check` (`.github/workflows/release-verify.yml`) llevaba rojo cada lunes y ningún carril lo había registrado. Es el gate que sostiene la promesa del release —dice si lo publicado existe y se puede instalar—, así que un rojo suyo sin dueño es el más caro de los que fallan en silencio: no oculta un fallo, oculta la verificación del publish.
- **Clasificación, job por job (run `45253495978`, 2026-11-23, dos jobs `failure`):**
  - `Verify release artifacts` (job `137969075007`) → **bug de invocación del YAML**. Línea del log: `2026-11-23T19:53:02.4432211Z FAIL invalid tag '-Smoke' (expected vX.Y.Z)`. El workflow armaba `$scriptArgs = @("-Smoke")` y lo pasaba con **splatting de array**, que enlaza **posicionalmente**: el elemento `"-Smoke"` cae en el primer parámetro del script, `param([string]$Tag, …)`, así que el tag recibido fue el string `-Smoke` y el regex `^v(\d+\.\d+\.\d+)$` lo rechazó. **El job nunca llegó a mirar un artefacto.** Reproducido con un calco del `param()`: `Tag=[-Smoke] Smoke=[False]`.
  - `Tarball builds from crates.io` (job `137969075379`) → **bug de invocación del YAML**. Línea del log: `failed to run git: fatal: not a git repository (or any of the parent directories): .git`. Ese job **no tiene `actions/checkout`** (el otro sí) y su primer step resuelve la versión con `gh release list`, que deduce el repo del directorio git. Es la trampa nº 6 de `AGENTS.md`, literal. Reproducido desde un directorio no-git; con `-R ness-e/Vantadb` devuelve `v0.9.0`.
- **Lo que NO era, descartado con evidencia:** artefacto borrado (los **14** assets de v0.9.0 responden `OK`), nombre cambiado (el job 1 no resolvió ni el tag), paquete sin publicar (15/15 registros `is live` 0.9.0), tarball que no compila (el job moría **antes** de `cargo install`), token/credencial (ni un 401/403 en ninguno de los dos logs). **Y lo decisivo:** el release que el gate dice verificar existe y está completo —el mismo script del job, con la invocación arreglada, imprime `ALL GREEN - release v0.9.0 verified`—. No es un gate adelantado a un publish que falta: es un gate que miente, y por eso se arregla el código en vez de relajarlo.
- **El arreglo:** splatting por **nombre** (hashtable `@{ Smoke = $true }` + asignación por clave) en el job 1, y `-R "$GITHUB_REPOSITORY"` en el `gh` del job 2 —variable de entorno por defecto del runner, **no** una expresión `${{ }}` interpolada, siguiendo la convención que el propio fichero ya declaraba. Sin `continue-on-error`, sin escape de error a la basura (`|| true`), sin borrar ningún job, sin tocar `scripts/verify-release.ps1` ni `release-manifest.json`: los dos jobs siguen teniendo que pasar.
- **Por qué el rojo siguió después del 29-oct (y por qué el arreglo del trigger no sirvió de nada):** el cron se quitó en `develop` (`bbd380ea0`, "PRE-PUB dispatch-only") para dejar de ver el lunes rojo **sin leer el log**. Pero `schedule` se dispara desde la rama por defecto: `origin/main` **todavía tiene** `cron: '0 8 * * 1'`, y los lunes 2/9/16/23-nov siguieron rojos con la copia vieja. `git diff origin/main -- .github/workflows/release-verify.yml` es exactamente el cambio de trigger **más** los dos arreglos de este ticket: el merge `develop → main` es lo que los activa. De hecho `gh run list` da **5/5 `failure`** (26-oct → 23-nov), así que el "desde el 23-nov" de la fila original era el último run, no el primero.
- **Verificación (mecánica, ejecutada):** `./scripts/verify-release.ps1` con `@{Smoke=$true}` → **ALL GREEN** v0.9.0: **14** assets `OK` (5 binarios + 5 `.sha256` + 4 wheels), 15 registros `is live`, `sha256 verified`, `vanta-cli --version -> vanta-cli 0.9.0` · `gh release list -R "$GITHUB_REPOSITORY" …` → `v0.9.0` (sin `-R`: el mensaje exacto del log) · `actionlint 1.7.12` **exit 0** sobre el fichero, con y sin `-shellcheck=` · `git diff origin/main` sobre el fichero = trigger + comentarios + 2 arreglos, nada más · `cargo install vantadb --vers 0.9.0 --locked` → `Installed package vantadb v0.9.0`, `vanta-cli 0.9.0`.
- **No verificado, declarado:** el workflow **no se ejecutó en CI** — el bloqueo no es la rama sino que el cambio está sin pushear y el push es del owner (Regla 7)-. **Prueba de campo asignada:** tras el merge `develop → main`, `gh workflow run release-verify.yml -f tag=v0.9.0` (o el step post-release de `PUBLISH.md`) debe salir verde con los dos jobs; lo dispara quien mergee. El tarball **sí** se compiló en este carril, con el comando exacto del job: `cargo install vantadb --vers 0.9.0 --locked --root …` → `Finished release profile in 8m 40s`, `Installed package vantadb v0.9.0`, y `vanta-cli --version` → `vanta-cli 0.9.0`; se midió en Windows/MSVC local, no en el runner `ubuntu-latest` del job, así que la plataforma del binario es la única diferencia.
- **Review P2-01:** `vanta-review`, contexto fresco, **dos rondas** → **`changes-required`** en las dos: el cambio técnico aprobado, el cierre no. **C1** el task file afirmaba un `approve` antes de que existiera revisor → reemplazado por el dictamen real. **H1** el carril de `FIND-782` reescribió `Backlog.md` completo a las 23:10:35 y revirtió el retiro de la fila → re-hecho y verificado con `-ExpectAbsent`. **M1** el doc decía `-R "${{ github.repository }}"` y el código usa `-R "$GITHUB_REPOSITORY"`. **M2** "12 assets" era falso: **14** (5 binarios + 5 `.sha256` + 4 wheels). **M3** la prueba de campo quedaba declarada sin dueño → asignada al merge. **M4** la deuda del `case` era un falso defecto (globs, no regex) → reescrita con la holgura real (`[0-9]*`). **L1-L3** motivo del dispatch impreciso, rangos de línea del script corridos, y `PUBLISH.md` contradiciendo el cambio → declarado. **Resistió sin cambios, re-ejecutado por el revisor:** las dos causas raíz, las dos líneas de log, el `ALL GREEN` sobre v0.9.0, el 5/5 de rojos, la historia del cron y el diff contra `main`. La ronda 1 cerró con 8 hallazgos aplicados; la ronda 2 los re-verificó y cerró 8 de 9. **H1 reabierto por mi propio commit** — `d15564b06` es un commit **por path** en un fichero caliente y horneó también la eliminación de la fila `FIND-788`, que otro carril tenía sin commitear: retirarle la fila a un ticket **vivo** es la reversión silenciosa de `RULES.md` §11 / `FIND-753`, y el helper **no la detecta** porque `-ExpectAbsent` sólo prueba lo declarado. Reparada en dos saltos: `43b8a7006` la devolvió **doble-codificada** (texto UTF-8 releído como CP437: el emoji de severidad en cuatro caracteres y cada vocal acentuada en dos; 1428 chars/1519 bytes frente a 1396/1428 de la genuina), `560ff7e8a` cerró `FIND-788` de verdad y `932f8137d` retiró la fila legítimamente — `HEAD` con 0 filas, 0 mojibake y 2 menciones (la trampa ya estaba declarada en `bf3671d81`). Mecanismo para el próximo carril: tras commitear un fichero caliente, `git show <commit> -- <path>` y confirmar que **cada** `-`/`+` es propio. El fichero queda `status: active`, no `completed`: espera ronda 3 o aceptación del owner.
- **NOTICED BUT NOT TOUCHING:** el `case` del job 2 **no** tiene el defecto que parecía —`case` usa globs, no regex, así que los puntos ya son literales y `v1x2x3`/`v...`/`v1.2.` se rechazan (medido)—; la holgura real es `[0-9]*`, que acepta `v1x.2.3` y puede dejar el job **verde sin compilar nada** (probe 404 → `::warning` → build salteado): entrada del owner, preexistente, se declara y no se toca · `scripts/verify-release.ps1` defaultea `-Repo ness-e/Vantadb` hardcodeado en vez de recibir `$GITHUB_REPOSITORY`, correcto hoy pero fuera de este contrato · `docs/dev/workflow/PUBLISH.md` sigue anunciando cron semanal y "2 assets binarios", las dos cosas falsas con este cambio, y no está en la lista de escritura de este carril · la fila `FIND-790` queda con `Ver: … FIND-789` apuntando a un ID ya cerrado, y no se le reescribe la suya.

### El contador de la certificación medía cómo se imprime la lista, no lo que la lista contiene (`FIND-788`)
- **Fecha:** 2026-11-26
- **Objetivo:** el bloque `other-heavy` de `certification.yml` (`:434` en `HEAD`) contaba su población con `grep -oE '^[^[:space:]]+::[^[:space:]]+ '` sobre la **presentación** de `nextest list` y **sin** `--message-format`, y **abortaba la fase** cuando ese conteo daba 0. Son los tres defectos que `FIND-785` midió en el gemelo (`snapshot-certification.yml`) más el cuarto que los vuelve letales: el `|| "$listed" -eq 0` apaga las cinco fases antes de ejecutar un test.
- **Los tres defectos, re-medidos acá y no heredados:** (1) `nextest list` imprime `vantadb accumulator::tests::test_x` — package, **espacio**, test —, así que el `^` ancla contra un `::` que en la primera columna no existe; (2) el workflow fija `CARGO_TERM_COLOR: always` (`:76`), así que cada token llega envuelto en ANSI y `[^[:space:]]+` lo absorbe; (3) `-T auto` elige `oneline` bajo pipe y `human` en TTY, o sea **el conteo depende del entorno** — no se arregla con otro regex. Confirmado con un `nextest` real (0.9.133) sobre un crate sonda: la misma población es `probe tests::beta_snapshot` (presentación) y `filter-match.status == "matches"` (JSON); un `#[ignore]` llega como `mismatch` con `reason: "ignored"` y con `-E` los no seleccionados como `mismatch` con `reason: "expression"`. Y con 42 tests con la forma real, el regex viejo ve **0 de 42** — y **también 0** después de pelar el ANSI: el ancla falla porque la primera columna es el **package** y no lleva `::`; el color sólo lo empeora. El JSON de esa misma población dice 42.
- **Lo que se hizo:** el mismo patrón que dejó `FIND-785`, aplicado al otro contrato. `--message-format json` → `$phase.listed.json` como fuente de verdad; `.listed.txt` **derivado** del JSON (`jq`, una línea `suite test`, sin ANSI) para que el artifact siga siendo legible; población = `filter-match == matches` (`test-count` **no**: incluye skipped e ignored). Cuatro estados: `nextest list` exit ≠ 0 **aborta** (no hay nada que medir), 0 contados con exit 0 es `measurement=suspect` (medición válida de cero), JSON ilegible es `measurement=unmeasured` (el contador se rompió) — los dos últimos con `::warning` y la fase **sigue**, porque el fallo que este guard existe para evitar es el de `FIND-785` al revés. Sin `jq` en el PATH el step aborta **antes** de medir en vez de contar 0 en las cinco fases.
- **La aserción original no se movió:** `measurement=counted` y `executed != listed` → rojo, con el mismo mensaje (`population is N test(s) but M executed.`); y cualquier estado no medido sigue siendo rojo si el `run` ejecuta 0 tests.
- **El presupuesto de sentencias, medido y no argumentado:** el baile `set +e` / `PIPESTATUS` / `set -e` se reemplazó por un `|| status=$?` (con `set -o pipefail` registra el fallo del `nextest` **o** del `tee`, que es exactamente lo que calculaba), lo que pagó 8 de las 13 sentencias del contador de cuatro estados: el bloque pasó de 58 a **63 sentencias** (101 → 107 líneas de script). El techo de `actionlint` que `FIND-766`/`FIND-785` midieron **no se dio por bueno**: `actionlint 1.7.12` devuelve **exit 0** en 0,8-1,1 s con su shellcheck y 0,1-0,5 s con `-shellcheck=`, tres corridas por modo, contra 1,1 s del fichero de `HEAD`. Toda la prosa vive en comentarios YAML encima del step: dentro del `run:` no hay un solo `#`.
- **Verificación:** harness de **30 casos** contra el `run_phase` **real extraído del YAML** con un `cargo` falso que elige su salida como el real (JSON sólo con `--message-format json`; si no, la presentación con ANSI) → **30/30**; el mismo harness contra el bloque de `HEAD` → **6/30**, y las 24 que fallan son el defecto, incluida la que importa (42 listados / 41 ejecutados: rojo en los dos, pero en `HEAD` por el contador roto y no por la aserción). El bloque extraído es byte-idéntico antes y después del último edit. `actionlint` con y sin shellcheck: exit 0 (arriba). YAML válido (lo parsea `actionlint`).
- **El conteo real de cuatro de las cinco fases, medido con el comando exacto de cada `run_phase`** (+ `--ignore-default-filter --message-format json`, perfil dev): `01-vantadb-cli-tests` → **96**; `02-vantadb-dataset-free` → **12** sobre 11 suites; `04-server` → **45** (1+19+5+20, cuatro suites); `05-mcp` → **123**. **276 tests.** Y la fase `02` es la prueba en vivo de lo que `FIND-766` sólo había razonado: `test-count` mide **13** y la población es **12** porque hay un `#[ignore]`; un contador basado en `test-count` habría exigido 13 ejecutados y puesto en rojo una fase por un test que decide no correr. **Sin** `--ignore-default-filter` las fases `04`/`05` dan **0** (el `default-filter` de `.config/nextest.toml` excluye los binarios pesados) y el `list` de CI sí lo pasa, así que la población real es la de arriba.
- **No verificado, declarado:** `certification.yml` **no se ejercita en un push a `develop`**: el job `other-heavy` está gateado a `workflow_dispatch` **o** al `schedule` del domingo 03:00, así que el push que lleve este cambio **no** corre este `run:` — el primer ejercicio real es el dispatch o el cron del domingo, y hasta entonces esto está probado por el harness y por `actionlint`, no por un run. La fase `03` (`-p vantadb --lib`) no se pudo medir acá: el binario de test murió **linkeando** (`link.exe` exit 1120, `LNK2019` sobre símbolos `anon.*.llvm.*`), la clase de fallo de un `target/` incremental compartido — la lane de CI fija `CARGO_INCREMENTAL: 0` (`:77`) justamente por eso; el `1` de esa fase sale de que hay un único `fn concurrent_insert_preserves_hnsw_invariants` (`src/index/core.rs:152`). El perfil de la medición es **dev**, no el `--cargo-profile release` de CI: la población por nombre y feature es la misma, el binario no.
- **NOTICED BUT NOT TOUCHING:** `--message-format` se apoya en que `nextest` venga reciente — `./.github/actions/rust-setup` lo instala **sin pin** (`taiki-e/install-action`, `tool: nextest`), así que el flag existe (medido en 0.9.133) y el gemelo ya depende de él desde `dfa4af7d7`; fijarlo es otra fila · el mismo `env` de workflow (`CARGO_TERM_COLOR: always`) sigue tiñendo **todo** el log de la lane: los contadores ya no dependen de eso, los humanos que leen el artifact sí · y `test-count` sigue siendo la fuente de la que se abusa en el resto del repo porque "tests" y "población" se llaman igual.

### El candado de `develop` se cerraba con tres suites que nunca vieron un runner (`FIND-787`)
- **Fecha:** 2026-11-27
- **Objetivo:** `43e41f055` cerró el candado de `develop` con `Tests (Linux/Windows/macOS)` **sin ejecutar un solo test**: los tres quedaron `skipped` y GitHub cuenta `skipped` como required check **satisfecho** ("A job that is skipped will report its status as 'Success'. It will not prevent a pull request from merging, even if it is a required check", `docs.github.com/en/pull-requests/reference/status-checks`). `FIND-765`/`FIND-770` arreglaron el `Expected` eterno y al hacerlo dejaron a la vista el agujero de al lado. Detalle completo, con las mediciones y las seis caras de la prueba: [`docs/dev/tasks/FIND-787.md`](../../tasks/complete/FIND-787.md).
- **Re-medido acá, no heredado de la fila:** `gh api .../commits/43e41f055/check-runs?filter=latest` da **61** check-runs, **10** `skipped`. Los cuatro `Tests (*)` traen, por la API de jobs del propio run (`45896745384`), **`steps=0`**, **`runner=null`** y `started_at 21:29:32Z` **posterior** a `completed_at 21:29:31Z`: ninguna de las tres cosas puede pasar si el job vio un runner. **Dos** `failure` reales en ese SHA, no uno: `Secret Scan (gitleaks + secretlint)` y `Linux Snapshot Certification` (runner real, 3m42s, job `140172408684`); sólo el primero está en los `needs` de los tests, así que el diagnóstico causal no cambia. Y ese job **no está** entre los 14 contexts required del ruleset `23692587` (leído con `gh api`, no modificado), así que su rojo no bloqueaba nada por sí mismo: su único efecto fue **apagar tres required**.
- **El contrato, y por qué (A) y no (B):** la fila ofrecía (A) un check que falla nombrando el motivo, o (B) un check que sólo se publica cuando la suite ejecutó. **(B) es el deadlock que `FIND-765` midió:** un context required que no se publica queda `Pending` para siempre -`FIND-791` lo confirma por el otro lado, la lane que no corre en PR por eso no es required-. Un required **tiene** que reportar en cada run; lo único elegible es que el reporte de "no se ejecutó" sea **rojo**. Eso es (A), y su forma mínima es **un** job, no un check por job.
- **Lo que se escribió:** un job `tests-guard` (`name: Tests Executed (guard)`) en `ci-rust.yml`, **aditivo**, después de `test-macos`. `needs: [rust-scope, test, test-windows, test-macos]` + `if: always()` ⇒ corre **siempre**, incluso cuando los tres se saltaron, lee `needs.<job>.result` y hace `::error::` + `exit 1` nombrando el job. **Cero cambios en los tres jobs existentes y cero cambios en nombres de contexts.**
- **La medición que la fila pedía ("cuál es menos invasivo"):** *quitar* `needs: secret-scan` de los tres tests cuesta 3 líneas y **empeora** el gate: medido, `Secret Scan` no es required, así que hoy no bloquea nada y su único efecto es apagar tres required; sin la arista, los tests corren y el secret scan **pierde el único efecto que tiene** sobre el merge. Conservando la arista + guard, un gitleaks rojo ⇒ tests `skipped` ⇒ guard rojo ⇒ **bloquea**, sin tocar el ruleset -en todo PR donde las suites estén en scope-. **Borde declarado:** en un PR que `rust-scope` apaga (sólo docs) el guard pasa por la decisión de path scope y el gitleaks rojo sigue sin bloquear, porque `Secret Scan` no es required; eso se arregla volviéndolo required (línea **opcional** 2 del ruleset propuesto), no con código.
- **El único `skipped` legítimo, declarado:** `rust-scope` dice `false` **y** terminó `success`, o sea que **midió** el diff del PR y no hay nada que el build Rust lea. Sin eso, cada PR de docs pagaría 3×~45-90 min de runner por un diff ya medido. Fail-**closed** en el resto: scope roto o sin valor ⇒ se exige ejecución.
- **La prueba de dos caras, contra el `run:` extraído del YAML (no copiado a mano), bash 5.3.9, sin `gh` ni red:** (i) tres `success` ⇒ exit **0**; (ii) tres `skipped` (el caso de `43e41f055`) ⇒ exit **1** con tres `::error::` que nombran cada job; (iii) scope medido `false` ⇒ exit **0** con el motivo impreso; (iv) scope roto ⇒ exit **1**; (v) un test en `failure` y dos ejecutados ⇒ exit **0** (ese required ya está rojo por sí mismo, el guard sólo responde "¿se ejecutó?"); (vi) PR de dependabot ⇒ exit **1** nombrando al actor.
- **`actionlint` 1.7.12, con y sin shellcheck, con tiempo medido** (`FIND-785`: un `run:` que gana una sentencia puede colgar >100 s y bloquea todos los carriles por el `pre-commit`): baseline `HEAD` **0,34 s / 0,06 s** exit 0 → después **0,37-0,46 s / 0,08-0,09 s** exit 0. **No se cuelga**; el bloque nuevo son 26 líneas -18 sentencias, 4 comentarios y 4 en blanco-, con los 4 comentarios **dentro** del `run:` a propósito (explican cada rama donde las lee quien depura el gate); `shellcheck -S style` sobre el script extraído: exit 0.
- **El "antes" no tenía nada que ponerse rojo:** extraer el job del `HEAD` no da un caso fallido, da `StopIteration` -no existía. En `43e41f055` no hubo un guard que se equivocara: **no había guard**.
- **Bloqueante declarado (review C1): `Generated indexes are current` -context required #13- queda rojo por el doc nuevo.** `gen-index --check` exit 1 (`### Task files - 288 → 293`). No es sólo mi fichero: el worktree tiene **5** `docs/dev/tasks/*.md` sin trackear -el mío y `FIND-792/793/795/796` del carril del helper de commit, que este contrato prohíbe tocar-, así que `--write` acá indexaría cuatro ficheros ajenos: la clase exacta de `FIND-792`. Se declara y no se corre.
- **No verificado, declarado:** que GitHub evalúe el ruleset así. Y el cambio es **inerte** hasta que el owner agregue `Tests Executed (guard)` a los required: publicar el check no cambia ningún veredicto solo. Prueba de campo: un PR con `secret-scan` en rojo debe quedar en `Tests Executed (guard): failure`, no mergeable.
- **Cambio de ruleset propuesto (NO aplicado, decisión del owner):** una línea en `develop` (23692587): `+ "Tests Executed (guard)"`. **No es el deadlock de `FIND-765`** porque `ci-rust.yml` no lleva `paths:` en `pull_request:` (`FIND-770`) y el job lleva `if: always()` sin condición de evento ni de actor: reporta en cada run. **Precondición a decidir antes de aplicarlo:** con el guard required, un PR de **dependabot** contra `develop` queda rojo (los tres tests se saltan por `if: github.actor != 'dependabot[bot]'`); las salidas son aceptarlo, quitar el guard de actor de los tres tests (3×~45-90 min por PR), o eximir al actor en el guard -y esto último **reabre el agujero** para ese actor-. `Secret Scan` no necesita volverse required **para este hallazgo**: en todo PR donde las suites estén en scope, su rojo ya bloquea por la vía del `skipped` que provoca. Lo que no cubre es el PR que `rust-scope` apaga (sólo docs): ahí el guard sale por la rama de path scope antes de leer los tres resultados (medido: cara (iii) ⇒ exit 0 con gitleaks rojo).

### La matriz de features se publica, y el build que el runbook le dice al operador gana su gate (`FIND-219`)
- **Fecha:** 2026-11-27
- **Objetivo:** la fila afirmaba "16+ features binarias y el CI no cubre la matriz". Re-medido: son **27** en el crate core (`Cargo.toml:155-199` = `default` + 26 opt-in) más 8 en `vanta-memory`, 8 en `vantadb-server`, 3 en `vantadb-wasm` y 2 en `vantadb-mcp` - **48 nombres declarados**, 2²⁷ combinaciones teóricas. **La premisa no sólo se sostiene: se queda corta.**
- **Lo que el CI compila hoy, leído job por job:** `Clippy Lints` compila **una** combinación (la unión de `--all-features`); las tres lanes de tests corren `cli,arrow,tls,opentelemetry` + default; la matriz de embeddings añade `remote-inference` **o** `embed-local` (`--lib`, medido 3,3 / 3,7 min); Miri corre `--no-default-features --features "cli,fjall,memmap2,fs2,encryption"` (3,9 min, el único gate sin `roaring`); `Release Combo` compila `server,jemalloc` en perfil release con `-D warnings` (1,6 min); WASM corre path-gated y con `continue-on-error`.
- **Dos huecos medidos, no estimados.** (1) `DEPLOYMENT_GUIDE.md:65` le dice al operador `cli,server,tls,opentelemetry,advanced-tokenizer,remote-inference` y **ningún job compila ese conjunto**; no es subconjunto de la lane de tests porque ésa lleva `arrow` en lugar de `advanced-tokenizer`, así que la combinación "columnar apagado, server encendido" no se compila nunca, y `--all-features` no puede verla (las features son aditivas). (2) `release-binaries.yml:120-127` publica con `server,embed-local,<allocator>` y `Release Combo` (`ci-rust.yml:972,975`) chequea `server,jemalloc` **sin `embed-local`**: el gate creado para no repetir `FIND-229`/`FIND-231` ya no está en paridad con la lane que publica.
- **Lo que se escribió:** `docs/feature-matrix.md` (nuevo, `kind: concept` - es el path que el `deriveKind` resuelve como concept en la raíz de `docs/`): inventario por crate con `file:line`, la tabla de las **6 combinaciones soportadas** (default · test-lane · remote-inference · embed-local · miri · release-binary · server-full) más las superficies python-sdk y wasm, una columna `Covered` que distingue "compiled" de "tested", el ledger de coste medido, y las combinaciones no soportadas con **cómo resuelven hoy**. Y un job `Feature Combo (server-full)` en `ci-rust.yml`, aditivo, después de `release-combo`: un solo `cargo check --locked --features "cli,server,tls,opentelemetry,advanced-tokenizer,remote-inference" --package vantadb`, `needs: [fmt, clippy]`, `timeout-minutes: 20`, sin `continue-on-error`.
- **El coste se decidió con el número, no con la intuición:** `gh api .../runs/45949538624/jobs` da `Release Combo` **1,6 min** y `Experimental Crates Check` **1,6 min** (4 crates chequeados), `Miri` 3,9 min, legs de embeddings 3,3/3,7 min ⇒ un `check` con sccache tibio cuesta **~2 min**. Por eso **un** job y no ocho: los otros candidatos están tabulados en §5 con su coste y el motivo del descarte. Correr en paralelo con `Tests (Windows)` (30 min) no mueve el muro del run.
- **Lo que NO se agregó, y por qué:** `minimal-cli` (`--no-default-features --features cli`) **no es promesa de nadie** - grep sobre README/`docs/user/`/workflows: cero menciones de `--no-default-features`; cobrarle un runner para siempre a una combinación que no se envía es gasto, no cobertura. `embed-local` dentro del `Release Combo` **se declara y no se arregla**: es una cadena (`"server,embed-local,jemalloc"`), pero mueve el perfil release bajo `-D warnings`, que es donde `FIND-231` encontró el bug de 0.8.0, y sin poder compilar release acá un rojo sería una lane bloqueada sin diagnóstico. Doce jobs más para los opt-in restantes tampoco: la cobertura aditiva ya viene gratis con la unión de `--all-features`.
- **`compile_error!` para combinaciones no soportadas: no se escribe y se dice.** Cero hits en `src/`, `vantadb-wasm/src/`, `vantadb-server/src/`. El caso que la fila imaginaba (allocators mutuamente excluyentes) **no da error**: se resuelve por `cfg` (`src/bin/vanta-cli.rs:13-22`, jemalloc gana en unix, mimalloc en Windows). Añadir el guard necesita `src/bin/vanta-cli.rs`, fuera de este contrato; la matriz publica el estado real de cada combinación en su lugar.
- **Verificación:** `actionlint` 1.7.12 **exit 0** con shellcheck en **1,34 s** (baseline `HEAD` 1,25 s) y **exit 0** con `-shellcheck=` en **0,14 s** (baseline 0,09 s) - no se cuelga: el job nuevo son `run:` de **una sentencia**, no una sentencia añadida a un bloque existente. `node scripts/docs/check-links.mjs` exit 0 (0 roto de 3.643); `node scripts/docs/check-docs.mjs` exit 0 (la matriz sale como *orphan*: aviso, no gate); `node scripts/docs/gen-index.mjs --check` **exit 0** tras `3fd8f253c`.
- **No verificado, declarado:** que la combinación `server-full` **compile** en un runner real - es el primer run el que lo dice, y el job queda **fuera del ruleset** a propósito (mismo criterio que `tests-guard`: un rojo ahí cuesta una mirada, no un merge bloqueado). Y `server` sin `cli`: `FEATURES.md:48` afirma que lo requiere, el `Cargo.toml` no lo declara y ningún gate lo mide - queda ⚠️ en la matriz, no como claim.
- **NOTICED BUT NOT TOUCHING:** `docs/dev/architecture/FEATURES.md` está desactualizado en dos puntos que la matriz ahora contradice con evidencia -`:32` declara `default` con nueve flags cuando son cinco (`Cargo.toml:156`) y `:51` dice que el wheel consume el core con `default-features=false` cuando `vantadb-python/Cargo.toml:25` no lo hace (efecto neto `default + rayon`), y ambas filas citan `ci-rust-10.yml`, un workflow que no existe. Es un doc de otra frontera (registro por feature, no matriz de combinaciones) y arreglarlo es fila propia. `gen-index --write` no se corrió acá: el worktree tenía documentos ajenos nuevos y habría horneado sus filas (`FIND-792`); lo resolvió otro carril en `3fd8f253c`, que ya indexó estos dos ficheros.
- **NOTICED BUT NOT TOUCHING:** `.github/workflows/ci-gate.yml` trata `skipped` como verde en el gate que decide si corren las lanes pesadas (`success|skipped|neutral) ;;`, política `EST-03` del owner 2026-09-24). Misma semántica, otro blast radius (aborta/no aborta horas de runner; no cierra el candado de una rama) y otra política declarada: fuera del contrato de esta fila · `Tests (embeddings features)` también quedó `skipped` en `43e41f055` y **no** es required: el guard cubre los tres required, no los cuatro · el `Adapter compat` sigue exportando el nombre con la matrix sin expandir (`FIND-791`), no es esta fila.

### La selección vacía no cambia el color: `--no-tests fail` en los cuatro `-E` de `dev-tools`, y un check que impide añadir uno sin él (`FIND-794`)
- **Fecha:** 2026-11-27
- **Objetivo:** al cerrar `FIND-782` el contrato declarado era `-E 'test(find782)'` y **matcheaba 0 tests** (nextest filtra por **nombre de función**); el gate local quedó verde con el fix revertido. Cuarta aparición del patrón en dos días —`FIND-766` (selector 0), `FIND-768`/`FIND-785` (contador 0 de 42)— y la más silenciosa, porque no cambia ningún color.
- **La premisa, medida antes de diseñar (H-02):** `cargo nextest run -p vantadb --test derived_index_prefix_scan -E 'test(no_existe_jamas)'` → `0 tests run: 0 passed, 1 skipped` / `error: no tests to run`, **exit 4** (nextest 0.9.133, perfiles `default` y `audit`). El «exit 0» del `run` **no reproduce** en esa versión (`--no-tests=auto` ya devuelve 4 en una ejecución filtrada) y el registro de `FIND-782` tampoco cita ningún código de salida. Lo que **sí** se midió verde por las otras tres puertas: `--no-tests pass` → **exit 0** con el resumen idéntico (nada lo prohíbe); `cargo nextest list -E 'test(no_existe_jamas)'` → **exit 0** con 0 entradas (la medida que usaron `FIND-768/785/788`); y la lectura por pipeline (`| Select-Object` deja `$?` en verde). Conclusión que no depende de la versión: **el exit code no es el contrato; la aserción de población sí.**
- **Inventario medido (no supuesto):** **8 declaraciones de selector** (fases `run_phase`: 1 en `certification.yml:539` + 7 en `snapshot-certification.yml:236-249`), servidas por **4 invocaciones de nextest con `-E` en CI** — en cada lane el selector vive en un array (`run_args+=(-E …)` / `expect+=(-E …)`) que consumen **un `list` y un `run`** —, **las 4 con `--no-tests fail`** (`certification.yml:497`, `snapshot-certification.yml:204`), más **4 invocaciones en `dev-tools` y ninguna lo llevaba**: `verify.ps1:115`, `coverage-budget.ps1:77`, `e2e-memory-cycle.ps1:40`, `scripts/run-compat-v090-rollback.ps1:21`. Átomos `test()` positivos: **10**, los 10 resuelven contra un `fn` del workspace (corpus verificado: `snapshot`⊂`test_snapshot_create_and_list`, `pending_restore`⊂`test_pending_restore_symlink_marker_fails_closed`, `e2e_l0`⊂`e2e_l0_to_l3_cycle_in_the_shipped_binary`, `compat_v090_rollback`⊂`compat_v090_rollback_fixture_reopened_by_v090_binary`). Los **3** únicos `test()` negados (`gate-common.ps1:33`) quedan fuera del check a propósito.
- **El mecanismo, y por qué NO un wrapper (pre-mortem c):** un `dev-tools/nextest-run.ps1` que haga `list` → afirme población → `run` **crea dos poblaciones** (dos comandos, dos oportunidades de que difieran) y reimplementa algo que nextest ya trae. `--no-tests fail` es **una sola** población —la del propio run—, es version-proof frente a `auto`, y es la convención que `FIND-785` ya dejó en las dos lanes de certificación. Lo que faltaba no era un ejecutor: era el **flag** y un gate que impida olvidarlo.
- **El check (`dev-tools/check-harness-contract.mjs`, `nextest-select (FIND-794)`, 8.º de la lista):** R1 — toda invocación de nextest que corra (`run`, incluido `cargo llvm-cov nextest`) y lleve `-E` debe llevar `--no-tests fail`; `list` no se marca (mide, no gatea). R2 — todo átomo **positivo** `test(<nombre>)` en una línea de filtro debe nombrar una función existente (corpus de `fn` del workspace, comparación por **substring** porque `test(x)` de nextest es substring salvo `=`; `=x` exige el nombre exacto). Negaciones (`not test(x)`, `not (test(a) and test(b))`) y `test(/regex/)` se ignoran **por diseño y declarado**: una negación muerta deja la población **superconjunto**, no apagada, y `$fastGateFilter` es exactamente ese caso.
- **Verificación en las dos direcciones (mecánica, ejecutada):** con el check nuevo y los scripts **sin tocar** (`HEAD`) → **exit 1**, `4 harness-contract violation(s)` nombrando los 4 sitios de `dev-tools`; tras añadir el flag → `harness contract holds (8 checks)`, **exit 0**. `--self-test`: **62/62 → 81/81** (19 fixtures nuevas, en pares violación/permitido: `-E` sin flag / con flag, `llvm-cov nextest`, selector **por array** + `"${X[@]}"` (la forma de las dos lanes) / `nextest run` que no recibe el array, `list` que no gatea, continuación PowerShell con backtick como **un** comando, `--no-tests fail` **sólo en un comentario de cola**, `test(find782)` / `test(proxy)`, `test(=exact)`, negación y grupo `not (…)` sin falso positivo, átomo positivo **fuera** de un `not (…)`, `1 test(s)` en un `echo` que no es filtro). Y las dos lanes de CI, probadas por **mutación**: con el fichero real, `as-is=0` y **flag borrado → 1 violación** en `certification.yml:494` y en `snapshot-certification.yml:201`.
- **El flag no rompe un filtro legítimo, medido:** `-E 'not test(/deserialize_absurd_node_count/) and not test(/test_search_with_bizarre_text_query/) and not test(/test_malformed_payload_extremely_large/)' --no-tests fail` (la forma exacta de `$fastGateFilter`) → `1 test run: 1 passed`, **exit 0**. Y el patrón de `FIND-782` se reproduce vivo: `-E 'test(derived)'` sobre `--test derived_index_prefix_scan` → **exit 4** — `derived` está en el nombre del **binario**, no en el de ninguna función: exactamente el error que costó un gate apagado.
- **Sin compilar Rust (disco a 14 GB libres):** el flag se validó contra binarios de test ya construidos (`derived_index_prefix_scan`); `coverage-budget.ps1` se lo pasa a `cargo llvm-cov nextest`, cuyo contrato documentado es `[NEXTEST_OPTIONS] Options for cargo-nextest` (`cargo llvm-cov nextest --help`), o sea lo reenvía a `nextest run`. **No verificado, declarado:** el `run` de `coverage-budget.ps1` (exige un build instrumentado completo, imposible con este disco), `e2e-memory-cycle.ps1` (exige el binario de `vantadb-mcp` en HEAD) y `run-compat-v090-rollback.ps1` (exige el `vanta-cli` de v0.9.0 en `%TEMP%`); el primero lo ejerce el nightly en su próximo run, y en los tres el cambio es **aditivo** (un flag), no una reescritura del comando.
- **Techo declarado:** el check es textual. Un selector armado en una variable no expone **átomos** —de ahí que R1 sea la mitad de **runtime** y siga `X+=(-E …)` hasta el `run` que expande `"${X[@]}"`—, un átomo `/regex/` no se verifica, un `test(a::b::c)` se comprueba por su **último** segmento (un prefijo de módulo equivocado pasa), el corpus de `fn` es del workspace entero (sin `-p`), `sourcesForNextest` cubre `.github/workflows/*.yml` + `dev-tools/**` + el `Justfile` de la raíz (no `scripts/**` ni `.github/actions/**`), el propio auditor se excluye **entero** (no por rango) y un `--no-tests fail` que viva sólo en un comentario de cola no cuenta.
- **Review P2-01:** `vanta-review`, contexto fresco, una ronda → **`changes-required`: 2 Critical + 3 Required, todos cerrados**. **C1** fue el mismo hallazgo dentro de su propio cierre: `git diff --numstat` daba `0 1` (el número pedido) pero la línea retirada era **`WIRE-20`** — otro carril había reescrito `Backlog.md` entre la edición y el cierre y devolvió la fila propia mientras restauraba la mía. Cerrado reconstruyendo el fichero **desde `HEAD`** retirando sólo `FIND-794` (el retiro ajeno no viaja) y commiteando con `-ExpectAbsent` + `-ExpectBlob`. **C2** era ceguera del gate: R1 exigía `-E` en el mismo comando lógico y en CI el selector llega por array, así que **borrar el flag de `certification.yml:497` o de `snapshot-certification.yml:204` dejaba el check verde** (medido por mutación) — las dos lanes pasaban de "no miradas" a "vigiladas" con `nextestSelectorVars` + el cruce `${X[@]}`, sin marcar los `nextest run` del mismo fichero que no reciben el selector. **R3:** un `--no-tests fail` en un comentario de cola satisfacía la regla → `stripTrailingComment`. **R4:** el salto por línea de `not (` se llevaba átomos positivos → rangos de negación por paréntesis. **R5:** «12 invocaciones / 8 en CI» contaba declaraciones de selector como invocaciones → corregido a 8 declaraciones servidas por 4 invocaciones (+4 en `dev-tools`). Opcionales aplicados: flag al final del array de `coverage-budget.ps1` y `Justfile` dentro del escaneo. Nota: la §Premisa (que el `run` sale exit 0) la re-ejecutó el revisor y dictaminó **honesta y completa**, con la refutación declarada.
- **NOTICED BUT NOT TOUCHING:** `certification.yml:1327` (`cargo nextest run -p vantadb --test security_audit`) y `nightly.yml:678` (`grep -E`) no son `-E` de filtro y el check los deja pasar por construcción, no por suerte — verificado en el inventario · `dev-tools/audit-all.ps1:89-102` y `run-all-tests.ps1:282-286` invocan nextest sin selector: no aplican · los `-E` de `.github/workflows/certification.yml` y `snapshot-certification.yml` **no se tocan** (zona prohibida de este carril) · `.opencode/commands/harness.md:13` sigue diciendo «7 checks» y enumera siete cuando ya son ocho (fuera de alcance, `.opencode/**`).


### El filtro de la lane CERT se deriva de los crates que sus 7 fases ejecutan (`FIND-797`)
- **Fecha:** 2026-11-27
- **Objetivo:** la fila afirmaba que el `paths:` de `snapshot-certification.yml` no incluye los ficheros cuyos caminos certifica, y que el push `66404bedc` quedó sin run de `CERT` aunque tocaba `vanta-memory/src/ingest/runner_config.rs`, `vantadb-mcp/src/{wiki,threads,proxy,memory_scheduler}.rs` y `vantadb-server/src/scheduler.rs`. **Re-medido con el rango real del evento** (`gh api repos/ness-e/Vantadb/activity`: `before=dca7d5818 → after=66404bedc`, **31** ficheros, de los que 7 caen en `src|vanta-memory|vantadb-mcp|tests`) y `…/runs?head_sha=66404bedc` → **`total_count: 0`**: la premisa se sostiene. El efecto perverso también: al no dispararse, el push quedó con los required verdes sin que la certificación mirara (`CERT` no es required, `FIND-791`).
- **Lo que las fases ejecutan, leído del YAML (no de una enumeración):** **3 crates** en **7 fases** — `vantadb` (fases 01-05: dos `--lib` con `test(snapshot) or test(pending_restore)` y tres `--test snapshot_certification`), `vanta-memory` (`--test backup_snapshot --test rollback`), `vantadb-mcp` (`--test mcp_tests`). `vantadb-server` **no** lo corre ninguna fase: no entra (coste sin certificación).
- **Por qué no se puede recortar el árbol de cada crate con el selector:** el `--lib` selecciona por **nombre de test**, no por módulo (los `fn` que matchean viven en `backend.rs`, `backends/*`, `migration.rs`, `metrics/core/mod.rs`, `sdk/version_history.rs`, `error.rs`, `accumulator.rs`, y el test ejercita `storage/engine/**`, `wal*`, `config`); `--test snapshot_certification` es `coverage: full` e importa `vantadb::{index,node,sdk,storage,wal,config}`; `mcp_tests` importa `vantadb_mcp::*`. ⇒ **crate → `Cargo.toml` + `build.rs` (si existe: compila para todos los targets) + todo `src/**`**, más el fichero de cada `--test` que la fase nombra. La lista pasa de **24 a 18 entradas** y de enumeración a derivación.
- **Chequeo de divergencia nuevo, `dev-tools/check-cert-lane-paths.mjs`** (fuera de `check-harness-contract.mjs`, que se cerró en `FIND-794` y sigue en **8 checks / 81/81**): deriva **los dos lados del mismo fichero** — los `run_phase … -p <crate>` (uniendo continuaciones `\`) contra cada bloque `paths:` — con **cinco reglas**: crates (`Cargo.toml`+`build.rs`+`src/**`), targets (`--test` cubierto por glob), **simetría** entre bloques, **autorreferencia** (cada bloque lista este workflow y este script) y **forma** (un `paths:` que el lector no puede convertir en bloque se reporta en vez de desaparecer). **Cero listas escritas a mano dentro del script.** Corre como **primer `run:` step de la lane**, antes de `rust-setup`: cuesta segundos y no es circular, porque editar este workflow **siempre** dispara la lane (el fichero está en su propio `paths:`, y eso lo verifica la regla de autorreferencia).
- **Las direcciones, medidas:** árbol → `ok … 7 phase(s), 2 paths block(s)`, exit 0 · `git show HEAD:` (lista vieja, sin tocar nada más) → **26 violaciones**, exit 1 (`src/**` ×5 fases ×2 bloques, `build.rs` ×5×2, `vanta-memory/src/**` ×2, `vantadb-mcp/src/**` ×2, el script sin listar ×2) · `--self-test` **4/4** (0 / 6 / 2 / 2).
- **Las mutaciones del review, cada una con su rojo:** borrar la entrada auto-listada del workflow → **2** · borrar `Cargo.lock` de un solo bloque → **1** (simetría) · `-p vantadb -p vantadb-server` en una fase existente → **6** · `run_phase` con los argumentos en la línea siguiente → **1** (`no -p`, en vez de desaparecer la fase) · `paths:` en flow style → **1** (`2 paths: key(s) but 1 readable block(s)`) · `--test=backup_snapshot` sin su entrada → **2**.
- **El coste, decidido con el número y no con la intuición:** últimos **20 pushes** con los rangos reales de `gh api …/activity` y diffs `git diff --name-only <before>..<after>`, aplicando glob de GitHub (`*` no cruza `/`, `**` sí) a las listas **parseadas del YAML** (no copiadas): **antes 4/20, después 8/20** (`both=4`, `onlyNew=4`, `onlyOld=0`). **×2, no ×5** ⇒ **no se separa en dos lanes**. Los 4 nuevos son `0ef9160de` (`vanta-memory/src/services/scheduler.rs`), `997c41c62` (`vantadb-mcp/src/proxy.rs`), `66404bedc` (el push de la fila) y `2f8ea4d76` (`src/cli_handlers/*.rs`): los cuatro **debían** certificarse. `onlyOld=0` ⇒ la lista nueva es superconjunto de la vieja; ningún push deja de disparar. Ninguno de los 20 toca `build.rs`, así que esa entrada no mueve el número.
- **`actionlint` 1.7.12: exit 0 con shellcheck (0,22 s) y exit 0 con `-shellcheck=` (0,06 s).** El step nuevo es **una** sentencia (`run: node dev-tools/check-cert-lane-paths.mjs`), no una sentencia añadida a un bloque existente, así que el cuelgue de `FIND-785`/`FIND-766` no aplica. El primer intento puso `name: Verify paths: covers …` y **rompió el YAML** (`mapping values are not allowed in this context`, exit 1): corregido sin `:` en el nombre.
- **Verificación:** `node dev-tools/check-cert-lane-paths.mjs` exit 0 · `--self-test` 4/4 · `node dev-tools/check-harness-contract.mjs` → `harness contract holds (8 checks)` exit 0 · `--self-test` **81/81** exit 0 · `npx prettier --check dev-tools/check-cert-lane-paths.mjs` exit 0 · `node scripts/docs/check-links.mjs` exit 0 · `node scripts/docs/check-docs.mjs` exit 0. **No se compiló Rust** (disco 19,5 GB; `FIND-799` compilando) — nada de este cambio lo necesita.
- **Techo declarado:** el chequeo es **textual** (lee la forma `run_phase`/`- "glob"` que la lane usa, no un `Cargo.toml` resuelto con herencia de workspace, ni `[[test]]` renombrados, ni `#[path]`, ni un `mod`/`include!` dentro de un fichero de test — hoy ese hueco está vacío: los tests de la raíz los cubre `tests/**` y los tres ficheros nombrados no declaran submódulos); un `nextest` fuera de un `run_phase` es invisible; y **no** falla si sobra una entrada en `paths:` (un superconjunto cuesta runs, no los apaga — y detectar la sobra exigiría una lista de entradas legítimas escrita a mano, justo el anti-patrón que este gate cierra).
- **El carril de `FIND-792` volvió a morder, y lo cazó el helper:** el borrado de la fila del Backlog daba `0 1` y aun así el commit (`3c97b7608`) la dejó en `:894` — otro carril reescribió el fichero entre el borrado y el commit y arrastró su copia previa. `-ExpectAbsent` lo reportó como clase 7 (`AMBIGUOUS`) leyendo el blob, no la consola; un segundo commit local (`a8cd528cd`) re-borró **sólo** esa fila y se verificó sobre el blob (`git show HEAD:docs/dev/Backlog.md | rg FIND-797` → **0**). Sin `--amend` y sin tocar filas ajenas.
- **NOTICED BUT NOT TOUCHING:** `CERT` sigue **sin ser required** (`FIND-791`): este cambio hace que la lane mire el árbol correcto, no que su rojo bloquee un merge — son dos filas distintas. `dev-tools/verify.ps1` / `verify_staged.ps1` no invocan el chequeo (fuera del contrato de escritura de este carril): el gate efectivo hoy es el step de la lane, más `node dev-tools/check-cert-lane-paths.mjs` a mano. `docs/index.md` **no** se regeneró (instrucción del carril): lo indexa el carril de índice, igual que con `FIND-794`.

### El candado no tenía veredicto donde el workflow no nacía: `paths` fuera de `push` en `ci-rust` (`FIND-807`)
- **Fecha:** 2026-11-27
- **Objetivo:** `FIND-787` dejó un guard (`Tests Executed (guard)`) que "reporta siempre", y el owner lo agregó al ruleset. La frase era cierta sólo para `pull_request`: el guard hereda el `on.push.paths` de `ci-rust.yml`, así que en un push docs-only **no nace** — ni él, ni los otros 10 required del fichero. Un context required que no se publica queda `Pending` para siempre (`FIND-765`). Detalle completo, con las 15 caras del harness: [`docs/dev/tasks/FIND-807.md`](../../tasks/complete/FIND-807.md).
- **Re-medido por API, no heredado de la fila:** ruleset `23692587` → **15** contexts, con `Tests Executed (guard)` **ya dentro** (el owner lo agregó). Y **los 11 ausentes salen todos de `ci-rust.yml`** — `Dependency Policy Check` también vive ahí (`:1153`), no en `ci-gate.yml`: todo el agujero cabe en un fichero. 5 de 5 pushes docs-only medidos (`4b93657eb`, `3fd8f253c`, `653af5daf`, `6a1dde001`, `5d2e598ed`) dieron `required_present=4/15`; los 4 que sí reportan son de `docs-gates.yml`, **cuyo filtro de push incluye `docs/**`** (`docs-gates.yml:21-26`) — reportan porque su filtro los deja pasar, no porque no filtren.
- **El control que cierra el diagnóstico:** `0ef9160de` es un commit de docs y reporta **15/15**. Su **rango** de push incluía `3c97b7608` (un commit de CI), así que el filtro no lo alcanzó. Lo que decide no es el asunto del head: es si algún fichero del rango casa con los patrones. Y los 11 runs de `push` de `ci-rust` revisados tienen `Clippy Lints: success` — el workflow **nunca** corrió con un rango docs-only: no es que se salte, es que no nace.
- **Por qué (c) y no (a) ni (b):** la fila ofrecía mover el guard a un workflow sin `paths:` juzgando por API, o sacar esos contexts del ruleset. **(a) es insuficiente por construcción:** arregla 1 de los 11, deja 10 ausentes ⇒ un no-admin sigue sin poder pushear docs; y como el guard arranca a la vez que `ci-rust`, para distinguir `skipped` de `ausente` tiene que esperar a que las 3 suites terminen — un job de 5 s pasaría a hasta 90 min de polling, con `checks: read` y una superficie nueva de falso rojo. **(b)** no tiene scope por evento: quitar los 10 contexts los quita también de los PRs, que es donde hoy sí miden. Queda **(c)**, que la fila no listaba: `paths` fuera de `push` y el filtro **dentro**, donde ya vivía el de PR.
- **Lo que se escribió:** `on.push` pierde los 24 patrones; `rust-scope` gana `PUSH_BEFORE: ${{ github.event.before }}` y elige `base` por evento con un `case` (`pull_request` → `base.sha`, `push` → `event.before`). El resto del script no cambia: mismo `git fetch`, mismo `--no-renames`/`-z`/`quotePath=false`, mismos `PATTERNS`, mismo fail-open. **11 sentencias antes, 11 después** — el `case` sustituye al `if` en vez de sumarse (`FIND-785`/`FIND-766`: sentencia nueva dentro de un `run:` es lo que cuelga a `actionlint`); la SHA nula del primer push se detecta **inline** en un `if` que ya existía, justo para no añadir una asignación. Y **borra** una lista: el comentario "mantener las dos listas en sync" desaparece porque ahora hay una sola.
- **El coste, con número y no con intuición:** lo que `paths` ahorraba **no era la suite** (eso ya lo ahorraba `rust-scope`): era el residual de 11 jobs que reportan siempre, **~570 s de runner** por run docs-only según `FIND-770` (`:1186`: 427 s medidos en su run de referencia + 3 jobs que ese run no ejecutó), frente a 5670 s de las 3 suites sin scope. El review recompuso la suma desde esa misma tabla y da **~437 s**, así que **570 sobrestima** — se deja el número heredado, declarado como no re-medido acá. Ese precio el proyecto **ya lo paga en cada PR docs-only** desde `FIND-770`; pagarlo también en push es lo que compra que el candado tenga veredicto.
- **`actionlint` con la versión que CI pinnea (`1.7.7`, descargada para esto), tope duro y kill:** `ci-rust.yml` antes **0,67 s** con shellcheck / **0,15 s** sin él; después **0,88 s** / **0,16 s**; repo entero después (`actionlint -color` en la raíz, como CI) **17,0 s** / **4,19 s**. **Exit 0 en las cuatro, sin cuelgue.** El delta de 0,21 s es el `case`.
- **La verificación que importa: 15 caras contra el `run:` real extraído, `git` falso, sin red.** `rust-scope`, 11 casos: docs-only → **`rust=false`**; `src/` → `true`; primer push (`before` nula) → `true`; `git fetch` falla → `true`; `git diff` falla → `true`; PR con `src/` → `true` (sin regresión); PR sin `base.sha` → `true`; `workflow_dispatch` → `true`; **`src-tauri/` → `false`** (el ancla `^src/` no se escapa); `ci-rust.yml` → `true`; `vantadb-python/` → `true`. `tests-guard`, 5 casos: los tres `success` → **0**; los tres `skipped` → **1** nombrando los jobs; uno `skipped` → **1**; `rust-scope` midió `false` → **0**; **sin resultados visibles → 1**, nunca verde.
- **La pre-mortem (a), contestada con la cara que la cubre:** un guard que no ve los resultados sale **rojo** (`unknown` cae en el `*)` que hace `::error::`), no verde. Y con `paths` fuera de `push`, "no hay runs del SHA" deja de significar "el guard no reporta": significa "el job no arrancó", que en el ruleset es `Pending` — bloquea, nunca un falso verde.
- **No verificado, declarado:** el ruleset no se ejercita (`gh api` sólo leyó; **0 cambios aplicados**). Y el push docs-only real no se corre acá: el push de este cambio lleva `ci-rust.yml` en su rango, así que `rust-scope` dará `true` y correrá la suite entera — la prueba de campo es el **siguiente** push que sólo toque `docs/`, que debe mostrar los 15 contexts (**9 `success` + 6 `skipped`**: 4 de `docs-gates` + `Format Check`, `MSRV Check`, `Security Audit`, `Dependency Policy Check` y el guard; caen `Clippy Lints`, los tres `Tests (*)`, `Miri` y `Experimental Crates Check`) y el guard verde con "rust-scope measured the diff". Si salen 7 `success` / 4 `skipped`, hay un `needs` que no cascada.
- **Coste de pared, no de runner (lo que el primer análisis no declaraba):** el `concurrency` del workflow es `${{ github.workflow }}-${{ github.ref }}` con `cancel-in-progress: false` en `push` (`FIND-764`), así que los runs de push **serializan**. Cada push docs-only pasa a ocupar el slot ~2-4 min (lo domina `MSRV Check` 114 s / `Minimal Versions` 111 s) y retrasa el arranque de la suite del push siguiente. `FIND-764` midió 1 de 8 huecos solapados; el denominador ahora es "todos los pushes". Barato y real.
- **NOTICED BUT NOT TOUCHING:** **`docs-gates.yml` tiene el mismo agujero y es la fila que sale del review (R1).** Su `push` filtra por 21 patrones y de ahí salen **4** de los 15 required; un push cuyo rango toque sólo lo que el filtro deja fuera —su propio comentario admite **426 de 2351 tracked (18 %)**: `integrations/**` 81, `vanta-proxy/**` 61, `dev-tools/**` 48, `examples/**`, `benches/**`, `evals/**`, `fuzz/**`, `Justfile`, `deny.toml`— deja esos 4 en `Pending`, misma clase y mismo tapado (bypass admin); y su `:64` lo niega ("`push` conserva el filtro: ahi no hay required check que satisfacer") contradiciendo su `:51`. **Derivado de las dos listas + el ruleset, no medido en un push real**, y `docs-gates.yml` es prohibido en este carril: **fila nueva**. Sigue además: `docs/dev/operations/CI_POLICY.md:817-818` queda stale (dice "`on.push` con sus 24 intactos" y "los **14** contexts") — fuera de la lista de escritura, deuda declarada en el task file con el reemplazo exacto. El residual de jobs sin `if:` (`MSRV Check`, `Minimal Versions Check` —no required—, `Security Audit`, `OSV-Scanner`, `Unused Deps`, `Dependency Policy Check`) puede dominar la pared en frío ahora que corre en todo push: gatearlo por `rust` es correcto semánticamente pero cambia 6 checks required de "corre" a "skipped" — otra fila. Y `wasm-scope` devuelve `wasm=true` en todo PR (corta en "no es push"), el mismo patrón un workflow al lado: no se toca porque `wasm-test` es `continue-on-error` y no required. La fila del `Backlog` queda puesta: el fichero tiene `8 11` de hunks de otro carril y stagearlo hornearía su trabajo (`FIND-792`), mismo criterio que `FIND-787`.

### `skipped` deja de cerrar el candado: el guard medido en produccion (`FIND-787`)

- **Fecha:** 2026-11-27
- **Objetivo:** la fila quedaba abierta con el fix ya escrito (`f39ea167c`). El contrato de cierre no pedia codigo nuevo: pedia **verificar los tres hechos** que la hacian retirable -el guard existe, esta required en `23692587`, y su `fail-path` se probo en produccion-, porque un gate required que nadie exige, o que nadie probo, es indistinguible de no tenerlo.
- **Hecho 1, el guard existe:** `git log -1 f39ea167c` -> `ci: a skipped required check now fails instead of satisfying the gate (FIND-787)`, y el job vive en `ci-rust.yml:586` con `name: Tests Executed (guard)`, `needs: [rust-scope, test, test-windows, test-macos]` e `if: always()`.
- **Hecho 2, esta required:** `gh api repos/:owner/:repo/rulesets/23692587` -> **15** contexts, `Tests Executed (guard)` incluido (el task file lo dejaba como "cambio propuesto"; el owner lo aplico).
- **Hecho 3, medido en produccion (lo que el harness local no puede probar):** PR #292, `secret-scan` roto a proposito sobre `de8127334` -> `Tests (Linux/Windows/macOS)` **`skipped`** x3, `Tests Executed (guard)` **`failure`**, `mergeStateStatus: BLOCKED`, `mergedAt: null`, PR cerrado sin mergear. Las 4 anotaciones del guard nombran los tres jobs. **La causalidad se cierra por eliminacion:** los tres `Tests` estaban `skipped` (=Success para el ruleset), `Format Check` y `Clippy Lints` en `success`, y `Secret Scan` -el otro rojo- **no es required**: el unico required en `failure` era el guard.
- **Verificacion:** los tres comandos de arriba, ejecutados hoy contra la API viva; salidas transcritas en `docs/dev/tasks/FIND-787.md` (seccion "Cierre - fila retirada"). Sin codigo tocado, sin compilar Rust, sin tocar el ruleset.
- **Lo que sigue abierto es de otra fila, no de esta:** `FIND-815` (el guard no juzga los checks upstream cuando el scope es docs-only - se cierra en el mismo lote sobre el mismo job), `FIND-791` (una lane no-required que corre y falla sin bloquear), y el `on.push.paths` que dejaba al guard sin nacer en un push docs-only, ya cerrado por `FIND-807` (`1c6cee680`).
- **NOTICED BUT NOT TOUCHING:** `.github/workflows/ci-gate.yml:96` sigue tratando `skipped` como verde (politica `EST-03` declarada, otro blast radius) - el propio task file ya lo dejo escrito.

### Un directorio entero fuera del escaneo de secretos: `tests/` (`FIND-814`)

- **Fecha:** 2026-11-27
- **Objetivo:** `.gitleaks.toml` allowlisteaba `(^|/)tests/` como **directorio**, y el **mismo job** (`Secret Scan`, `ci-rust.yml:204`) corre tambien `secretlint`, cuyo `.secretlintignore` tenia `tests/**` y `**/tests/**`: un secreto real dentro de `tests/` era invisible para **los dos** escaneres. Lo encontro el carril del `fail-path` de `FIND-787` al buscar donde poner una credencial de prueba.
- **El agujero, medido con gitleaks 8.24.3 (la version del job, no la ultima):** `echo 'AKIAZ7Q2XK4M9PLR3TUV' > tests/__gl_probe.txt && gitleaks dir tests --config .gitleaks.toml` -> **`no leaks found`, exit 0**. Ojo con la trampa: `AKIAIOSFODNN7EXAMPLE` **no** dispara ni con el allowlist quitado (`EXAMPLE` es stopword del config por defecto), asi que con esa cadena el experimento habria dado el veredicto contrario.
- **Las dos direcciones, despues:** `dir tests` -> 0; con el probe -> **1, exit 1**; el mismo valor con `# gitleaks:allow` en la linea -> **0**; y el control en `src/` -> 1 (el allowlist de `tests/` no se habia comido el resto del repo). En modo `git` (el que corre CI), el **mismo commit y el mismo rango** `db6ad7f79~1..db6ad7f79` da `no leaks found` con el config viejo y **1** con el nuevo: la unica diferencia es el allowlist de directorio.
- **Lo que aparecio al retirarlo, y su triage:** barrido del historial completo (8728 commits, 554 MB, 3m56s) -> **6 findings = una sola linea en 6 versiones del mismo fichero**, `vanta-proxy/tests/prx07_redact.rs:57` (`"ghp_0123456789abcdef0123456789abcdef0123"`), uno de los dos tokens falsos con los que `generic_tokens_masked` prueba que el `Redactor` los enmascara. Fixture -> **huella de linea**, no de fichero: otra credencial en ese mismo `.rs` sigue disparando. Tras las huellas, el barrido completo vuelve a **0** (8732 commits, exit 0).
- **El segundo escaner, cerrado en el mismo lote:** `.secretlintignore` pierde `tests/**`, `**/tests/**` y `evals/fixtures/**` (este ultimo ni existia: 0 ficheros trackeados). `secretlint "tests/**/*"` con el fichero nuevo -> **exit 0 en 9,1 s**, o sea que la direccion "no dispara de mas" tambien esta medida para el preset recomendado.
- **Mecanismo admitido de aqui en adelante, escrito en los dos ficheros:** `gitleaks:allow` al final de la linea (y `secretlint-disable-line` para el otro), o una huella acotada con su motivo al lado. **Prohibido** volver a allowlistear un directorio completo: es la clase que este cambio cierra.
- **Verificacion:** los seis comandos de arriba, con salidas transcritas en `docs/dev/tasks/FIND-814.md`. Sin compilar Rust.
- **NOTICED BUT NOT TOUCHING:** `docs/` sigue allowlisteado entero en **los dos** ficheros - es la fila `FIND-786`, con su propio riesgo medido (los docs citan ejemplos de credenciales), y no entra en el contrato de esta. `(^|/)scripts/docs/` y `(^|/)\.opencode/` siguen en el allowlist por los motivos ya escritos en el fichero.

### El guard required juzga también sus upstream (`FIND-815`)

- **Fecha:** 2026-11-27
- **Objetivo:** `Tests Executed (guard)` (`FIND-787`) tenía una rama **legítima** de skip (`rust-scope` midió que no hay Rust) que dejaba un borde abierto: en un PR docs-only, un `Secret Scan` en rojo **no bloqueaba nada**, porque las suites no tenían por qué correr y `Secret Scan` no es required. El caso real ya existió (`43e41f055`). El guard tenía una sola pregunta -"¿ejecutaron las suites?"- y el candado necesitaba dos.
- **Lo que se escribió:** `needs` gana `secret-scan`, `fmt` y `clippy`; el `run:` gana un bloque **al principio, antes de la rama de skip** que juzga los tres, con `for` + `case` (lógica compuesta, no sentencias sueltas). La condición de skip deja de ser "no hay Rust" y pasa a ser "no hay Rust **y** los upstream están verdes".
- **Qué cuenta como omitido legítimo, leído del YAML y no supuesto:** `secret-scan` (`:204`) y `fmt` (`:234`) **no llevan `if:` ni `needs:`** (se ejecutan en todo run), así que un `skipped` ahí es anómalo ⇒ **rojo** (fail-closed). El único omitido con una decisión medida detrás es `clippy`, gateado por `rust-scope` (`:270-273`): se acepta `skipped` **sólo** con `SCOPE=false && SCOPE_RESULT=success`.
- **Las 13 caras, contra el `run:` extraído del fichero (no copiado), bash 5.3.9, `env -i`:** `13 pass / 0 fail`. Las dos que deciden la fila: **docs-only con todo verde ⇒ exit 0** (el coste de runner sigue en **cero**: no se agrega job ni step, y las suites no corren) y **docs-only con `secret-scan` rojo ⇒ exit 1**. Además: `fmt` rojo ⇒ 1; `secret-scan` `skipped`/`cancelled` ⇒ 1; `clippy` `skipped` con scope medido ⇒ 1; `rust-scope` roto ⇒ 1; una suite roja con upstream verde ⇒ 0 (ese required ya está rojo por sí mismo, no se duplica); sin ninguna variable ⇒ 1.
- **`actionlint` cronometrado y con tope duro de 90 s** (`Start-Process` + `WaitForExit` + kill): `ci-rust.yml` **exit 0 en 1,42 s** con shellcheck y **exit 0 en 0,14 s** con `-shellcheck=`. **Sin cuelgue.** `shellcheck -s bash -S style` sobre el script extraído: exit 0.
- **Sin cambio de ruleset, y por qué no hace falta:** el job conserva su **nombre** (`Tests Executed (guard)`), que es lo que el ruleset `23692587` matchea, y **ya es required**. Su rojo bloquea el merge por la vía que ya existía - no hay JSON que proponer ni que aplicar.
- **Verificación:** las 13 caras + `actionlint` (dos modos, cronometrado) + `shellcheck`, transcritas en `docs/dev/tasks/FIND-815.md`. Sin compilar Rust.
- **Techo declarado:** el harness stubea `needs.*` con `env -i`; que GitHub espere a `clippy`/`secret-scan` antes de arrancar el guard es la semántica documentada de `needs` (y `if: always()` garantiza que corra aunque fallen), no algo que se pueda medir localmente. La prueba de campo es un PR docs-only con el escaneo roto.
- **NOTICED BUT NOT TOUCHING:** `ci-gate.yml:96` sigue tratando `skipped` como verde (política `EST-03` declarada, otro blast radius). `Tests (embeddings features)` sigue fuera del contrato del guard (no es required), igual que en `FIND-787`.

### `docs-gates` deja de filtrar el push: los 4 required reportan siempre (`FIND-816`)

- **Fecha:** 2026-11-27
- **Objetivo:** el tercer workflow de la misma clase (`FIND-797` la lane que no dispara con lo que certifica, `FIND-807` los 11 de 15 ausentes, este el 18 % fuera del filtro). `docs-gates.yml` filtraba el `push` por 21 patrones y su `:64` negaba lo que su `:51` declaraba; de este fichero salen **4 contexts required** de `develop`, asi que un push cuyo rango solo tocara lo de fuera los dejaba **ausentes** = `Pending` para siempre (`FIND-765`), tapado por el bypass de admin.
- **Re-medido, no heredado:** la fila decia 426 de 2351 (18 %); con `git ls-files` y los 21 patrones aplicados con la semantica de GitHub (`*` no cruza `/`, `**` si) son **430 de 2415 (17,8 %)**: integrations/ 81, vanta-proxy/ 61, dev-tools/ 52, examples/ 38, benches/ 27, skills/ 26, evals/ 25, benchmarks/ 21, assets/ 16, fuzz/ 12, .github/ 11 (raiz, no `workflows`/`actions`), embeddings/ 8, y sueltos (Justfile, deny.toml, build.rs, LICENSE).
- **Lo que se escribio, reusando el idioma de `FIND-807` y no uno nuevo:** `on.push` pierde los 21 patrones; un job **`docs-scope`** resuelve el rango con un `case` (`pull_request` -> `base.sha`, `push` -> `event.before`), el mismo `git fetch --depth 1` + `--no-renames`/`-z`/`quotePath=false`, el mismo `grep -qE` con here-string (SIGPIPE) y el mismo `rc 0/1/*` fail-open. Solo los **3 jobs caros** (`doc-examples` 466 s, `doctests` 270 s, `rustdoc` 73 s = 84 % del coste medido) se gatean con `needs: [docs-scope]`; los 13 baratos -de donde salen los 4 required- corren y reportan siempre. Es exactamente lo que el comentario `:59-63` del propio fichero prescribia.
- **Verificacion en las dos direcciones, 15 caras contra el `run:` extraido (no copiado), `git` falso, sin red: `15 pass / 0 fail`.** Las que deciden: `docs/` -> true; **solo `dev-tools/` -> false** (el territorio del 18 %, que hoy no producia ni run); `src-tauri/` -> **false** (el ancla `^src/` no se escapa); `.github/dependabot.yml` -> false y `.github/workflows/` -> true; `fetch`/`diff` fallan -> **true** (fail-open); primer push con `before` nula -> true; rango vacio -> false.
- **El chequeo que la fila pide, implementado como print de cada run:** el job imprime los ficheros del rango que caen **fuera** de los 21 patrones. La cifra deja de vivir en un comentario y pasa a ser evidencia por run - si el 17,8 % crece o aparece ahi algo que un gate si lea, se ve sin deducirlo.
- **`actionlint` cronometrado con tope duro (120 s y 300 s, kill si expira):** `docs-gates.yml` **exit 0 en 0,60 s** con shellcheck y **0,17 s** con `-shellcheck=`; los **20** workflows juntos, como los lintea el hook, **exit 0 en 6,53 s**. **Sin cuelgue.** El primer intento si encontro un defecto real antes del commit: `property "docs" is not defined in object type {}` en las 3 lineas del `if:` - el job no declaraba `outputs:`; agregado `outputs.docs`. `shellcheck -s bash -S style` sobre el bloque extraido: exit 0.
- **Sin cambio de ruleset, y por que:** ningun job cambia de **nombre**, asi que los 4 contexts siguen siendo los mismos; `docs-scope` es un job nuevo que nadie exige. Nada que proponer ni que aplicar.
- **Decision declarada (D5):** `rustdoc` es required y **si** se gatea. `skipped` cuenta como Success para el ruleset (`FIND-787`) y la alternativa peor es **no reportar** (`Pending`, `FIND-765`). Solo se omite cuando el rango no toca ni `src/` ni `Cargo.*` ni ningun crate: nada que rustdoc pueda leer. Si el owner prefiere que corra siempre, son 73 s mas por run docs-only y se le quita el `needs`.
- **Verificacion:** 15 caras + `actionlint` (3 medidas) + `shellcheck`, transcritas en `docs/dev/tasks/FIND-816.md`. Sin compilar Rust.
- **NOTICED BUT NOT TOUCHING:** `docs/dev/operations/CI_POLICY.md` queda **mas** stale (ya lo estaba por `FIND-807`: decia "`on.push` con sus 24 intactos"): ahora tampoco `docs-gates` filtra el push. Fuera del write-scope. Y los 430 ficheros de fuera siguen sin gate de docs a proposito: el cambio hace que su cruce **no apague** los required, no que entren en un gate.

### El repositorio que define los gates tiene gate: hooks en `.opencode` (`FIND-821`)

- **Fecha:** 2026-11-27
- **Objetivo:** `.opencode/` es un repo git **separado** cuya working tree es ese directorio (`.opencode/.git` -> `gitdir: ../.git/modules/.opencode`) y el padre lo ignora entero (`git ls-files .opencode` -> **0**, sin `.gitmodules`). Los hooks del padre viven en su config (`core.hooksPath=.githooks`), así que no lo alcanzaban: el helper avisaba `WARNING: no pre-commit hook under .../.git/modules/.opencode/hooks - committing WITHOUT the gate` **y commiteaba igual**. El repositorio que define los gates del proyecto -prompts del pipeline, agentes, skills, el helper, los contratos- se commiteaba sin ninguno.
- **Opción (a), y por qué no (b):** la fila ofrecía instalar los hooks en el submódulo o hacer que el commit del padre verifique el SHA del submódulo. (b) **no es aplicable tal como está escrito**: no hay gitlink en el índice del padre, así que no hay SHA que verificar; construirlo exige convertir `.opencode` en submódulo real, decisión de arquitectura del owner. (a) usa el **mismo mecanismo que el padre**, con su misma instalación por clon.
- **Lo que se escribió (`.opencode/.githooks/pre-commit`, 91 líneas, commit `68e936d`):** (1) **DOC-04** junk/binarios, index-based, sin dependencias - el mismo gate del padre; (2) el **harness contract** (`node ../dev-tools/check-harness-contract.mjs --root ..`), que es justo el gate que este repo nunca pasaba. Instalado con `git -C .opencode config core.hooksPath .githooks` (resuelve a `.githooks`, y el fichero va `100755` en el índice). Cero cambios en `dev-tools/**`: el helper ya detectaba bien, lo que faltaba era que el predicado fuera verdadero.
- **Lo que NO corre, declarado y no olvidado:** `cargo fmt`/`clippy` (este repo no tiene Rust), `actionlint` (no tiene `.github/workflows`, son del padre), `markdownlint-cli2` (lo sirve el entorno de `pre-commit` del padre, cuyo hook sólo matchea `^docs/.*\.mdx?$` **no cubriría `.opencode/**` ni llamándolo**), y la verificación por contenido (`-ExpectPresent`/`-ExpectAbsent`), que es del helper porque un hook no sabe qué esperaba el autor.
- **Verificación en las dos direcciones, ejecutada:** (1) un commit con `.DS_Store` staged **falla** (DOC-04, exit 1); (2) **el gate cazó una violación del propio texto** de este cambio - el primer intento de commit del lote lo bloqueó `FAIL commit-path (H-03)` sobre `.opencode/AGENTS.md:44`, que enseñaba el idioma de commit prohibido; reescrita la línea, pasó, y eso prueba que lee lo que se commitea; (3) el **WARNING desaparece**: el predicado del helper (`Test-Path <git rev-parse --git-path hooks>/pre-commit`) pasa a `True` -> `hookDir = .githooks`; (4) el skip **no es silencioso** (`SKIP=harness-contract`: el hook imprime "the harness contract was NOT verified" y sigue); (5) el gate es falsable: `--self-test` **89/89**.
- **El skip, declarado con su motivo:** el contrato lee el árbol del **padre**, que otros carriles editan en vivo (medido hoy: una corrida dio 13 violaciones y la siguiente 9, con el árbol cambiando en medio). Un gate que se pone rojo por el WIP ajeno empuja a `--no-verify`, que es peor que un skip ruidoso; `SKIP=` es el mecanismo que el padre ya usa (`.githooks/pre-commit:10`).
- **Coste declarado:** la instalación es **config local**, igual que en el padre -un clon nuevo corre un comando-, y está escrito en `.opencode/AGENTS.md` § "Gate propio de este repo (`.opencode`, FIND-821)". Un `install-hooks` común a los dos repos sería la mejora; hoy no existe ni para el padre.
- **Verificación:** las cuatro caras + `--self-test`, transcritas en `docs/dev/tasks/FIND-821.md`. Sin compilar Rust.
- **NOTICED BUT NOT TOUCHING:** `.opencode/task-system/memory/{decisions,lessons}.md` están modificados en el árbol por otros carriles: no entran en el commit del harness. Convertir `.opencode` en submódulo real (con gitlink y SHA verificable) es decisión de arquitectura del owner.

### El CI de benchmarks no medía: paniqueaba tras `continue-on-error` o saltaba en verde (`FIND-664`)

- **Fecha:** 2026-11-27. **Primero del lote `evals/benches`**, porque mientras el medidor mienta toda medición aguas abajo es sospechosa.
- **Lo medido (cuatro roturas, las cuatro confirmadas en el árbol):** (1) `benches/common/mod.rs:151-153` hace `panic!("missing dataset {name} ...")` y los jobs `light-benchmarks` (`certification.yml`) y `bench-informational` (`nightly.yml`) **nunca** corrían `download_ground_truth.py` — solo `download_benchmark_datasets.sh`, que trae el `.txt` crudo de GloVe; (2) `tests/certification/sift_validation.rs:18-21` y `competitive_bench.rs:172-176` hacen `println! + return` cuando falta el dataset, y esos dos jobs no lo descargaban: **verde sin validar nada**; (3) `grep -c glove_dimension_scale Cargo.toml` = **0**; (4) el `tee` de densidad escribe `metricas/benchmarks/nightly_density_results.txt` y el `path:` del upload declaraba `nightly_density_results.txt`.
- **Hallazgo que la fila no tenía (H1):** `analyze` copiaba `cp light/nightly_*_results.txt .`, pero `upload-artifact` guarda las rutas **relativas al LCA** de los `path:` declarados (`metricas/benchmarks/…` + `target/criterion/` ⇒ raíz del repo), así que llegan como `light/metricas/benchmarks/…`. El `cp` no matcheaba nada y el `|| true` lo tapaba: el job mergeaba **cero** resultados en **los dos** jobs de bench. Corregido, y ahora falla si recupera 0.
- **Peor que código muerto (H2):** al registrar `glove_dimension_scale` se descubrió que **no compilaba** — el literal `HnswConfig` no tenía `auto_tune` (E0063) y `idx.add(...)` descartaba el `Result`. Nunca se había compilado, así que la deriva era invisible.
- **El contrato, hecho mecanismo:** `tests/common/mod.rs` gana `require_datasets(paths, what, provision_with)` — paniquea nombrando archivo, comando y fila; la única salida es `VANTA_ALLOW_MISSING_DATASETS=1` (opt-out **local**, CI no lo define). `scripts/download_ground_truth.py` gana `--check` que nombra el archivo ausente y sale 1, y `main()` sale 1 si un dataset falla (antes imprimía `FAILED:` y devolvía 0). `h5py`/`requests` pasan a import perezoso (el `--check` no necesita red). El `continue-on-error` de nivel job en `nightly.yml bench-informational` **se eliminó**: tapaba hasta el gate de provisión; los steps de medición conservan su `CATEGORY: INFORMATIONAL`.
- **SIFT, que no era aprovisionable en absoluto:** `DATASETS["sift-1m"]` descendía de `dev-tools/scripts/download_sift.py`, un FTP a `corpus-texmex` muerto que atrapaba su excepción y salía **0**. Ahora es `hdf5-fvecs`: baja el HDF5 de ann-benchmarks y escribe `datasets/sift/sift_{base,query}.fvecs` + `sift_groundtruth.ivecs`, el layout que esos tests leen. `verify_datasets.sh` apuntaba además a `glove-100-angular/`, que ningún dataset produce (el real es `glove-100-ann`).
- **Verificación en las dos direcciones, ejecutada:** `sift_validation` **con** datasets → `PASSED ✅`, `1 passed; finished in 5.35s`; con `datasets/sift` renombrado → `panicked at common/mod.rs:49`, `SIFT-1M dataset missing: …sift_base.fvecs, …sift_query.fvecs, …sift_groundtruth.ivecs`, exit **101**; con el opt-out → `SKIP (VANTA_ALLOW_MISSING_DATASETS=1)` y exit 0. Gate `--check` con un dir inexistente → `MISSING glove-100: …` + `Provision with: …`, exit **1**. `cargo check`/`clippy -D warnings` de los tres targets, `actionlint` exit 0 en **3.8 s** (con shellcheck) y **0.6 s** (sin), `ruff check` + `ruff format --check` y `shellcheck` verdes.
- **Disco, medido:** `datasets/sift/` = 492.1 + 4.9 + 3.9 MiB = **500.9 MiB**, más ~500 MiB de HDF5 en cache. `glove-100` 40 MiB + 8 MiB de ground truth; `beir-scifact` < 5 MiB.
- **Verificación:** transcripciones en `docs/dev/tasks/FIND-664.md`. Sin compilar Rust de release: el carril Rust tenía `src/wal.rs` y `src/storage/vfile_crypto.rs` en edición y la lib estaba transitoriamente rota (`E0425`/`E0382` ajenos).
- **NOTICED BUT NOT TOUCHING:** `AGENTS.md` Regla 2 afirma «8 instancias» de `continue-on-error: true`; el conteo real es 40 (39 tras este cambio) → `FIND-823`. Y `dev-tools/scripts/download_sift.py` queda huérfano, atrapando su excepción con exit 0 → `FIND-824`.

### Cuatro comentarios de cabecera dejan de citar `vantadb/src/lib.rs` (`FIND-810`)

- **Fecha:** 2026-11-27
- **Objetivo:** R-4 (`.opencode/rules/api-contract.md:31`) prohíbe **literalmente** el prefijo `vantadb/src/...` para la crate raíz, y cuatro `lib.rs` lo repetían en su comentario de cabecera: `vanta-memory/src/lib.rs:2`, `vanta-proxy/src/lib.rs:2`, `vantadb-mcp/src/lib.rs:4`, `vantadb-wasm/src/lib.rs:4`, todos con la misma frase ("freely (same pattern as vantadb/src/lib.rs)"). No rompen compilación, pero propagan el prefijo con el que se escriben los contratos siguientes - el bug que originó la fila fue un ADR mandando implementar sobre un fichero que no existe.
- **Lo que se escribió:** `same pattern as the root crate's `src/lib.rs``, una frase por fichero. Se eligió **nombrar la crate raíz** y no `src/lib.rs` a secas porque, dentro de `vanta-memory/src/lib.rs`, "`src/lib.rs`" se lee como **su propio** fichero; "the root crate's" lo fija sin repetir el prefijo prohibido.
- **Verificación en la dirección que importa (la negativa):** `rg -n 'vantadb/src/' --glob '*.rs' -g '!target'` → **4 hits antes, 0 después** (exit 1, sin coincidencias). `git diff --numstat` de los 4 ficheros: `1 1` cada uno, una línea por fichero, sin cambios colaterales.
- **El commit, y lo que costó:** el change se aplicó a la primera; commitearlo se bloqueó **dos veces** por WIP de otro carril en `src/**` (`src/wal.rs:135` `// PROBE: identifier disabled`; luego `src/storage/vfile_crypto.rs:377` `error[E0425]` + `src/wal.rs:920` `error[E0382]`). El motivo es estructural: `dev-tools/verify_staged.ps1` corría `cargo clippy -p <member>` **sin leer `SKIP`**, y tres de los cuatro members compilan la crate raíz - o sea que cualquier rojo ajeno en `src/**` bloqueaba el commit de todos. Eso quedó como `FIND-823` y **está arreglado** (`f5ac57998`): `verify_staged.ps1` honra `SKIP=cargo-clippy|clippy` (imprimiendo `SKIPPED on request ... NOT verified`, no en silencio) y avisa cuando hay `.rs` bajo `src/` sin commitear ("clippy compila el WORKTREE, no tu commit").
- **Gate sustituido, declarado:** el commit se hizo con **`SKIP=cargo-fmt,cargo-clippy`**, y el `clippy` se saltó **por WIP ajeno en `src/**` (`FIND-823`)**, no por comodidad. Las cuatro líneas son **comentarios** dentro de un `//` de cabecera, por encima de los atributos internos: no pueden alterar el parseo ni el lint, y la verificación real de la fila es la negativa de arriba (`rg` → 0), no una compilación.
- **Techo declarado:** la fila es `*.rs` y sólo `*.rs`. El prefijo puede seguir vivo en `.md` (incluido el erratum del `ADR-0063`), y ese barrido es del carril de docs.
- **NOTICED BUT NOT TOUCHING:** `api-contract.md:31` menciona además `src/sdk.rs` vs `src/sdk/` en `EMBEDDED_SDK.md`; ese fichero está modificado en el árbol por otro carril y no es de esta fila. `src/**` es zona prohibida de este lote.

### Review P2-01 del lote (ronda 1): `rustdoc` ciego para un crate, y el cuelgue dentro de un comentario (`FIND-816`)

- **Fecha:** 2026-11-27
- **Veredicto del revisor (contexto fresco):** `changes-required` — 2 High, 2 Medium, 3 Low, 2 Info. Reprodujo todo por su cuenta (gitleaks 8.24.3 con config viejo y nuevo, el harness sobre el `run:` extraído, el regex de los patrones sobre `git ls-files`, `gh api` de ruleset y check-runs, `actionlint` con tope). Confirmó que los 6 commits están bien acotados y sin tocar zonas prohibidas.
- **H-1 (High), el que importa:** `vanta-proxy/` es **member del workspace** (`Cargo.toml` §members), `cargo doc --no-deps --workspace` lo documenta, y **no casaba ninguno de los 21 patrones** → un PR que sólo lo tocara daba `docs=false` y dejaba `Generate API reference (rustdoc)` (REQUIRED) en `skipped` = **Success**. Regresión, además: antes de este cambio `pull_request` no llevaba `paths:`, así que rustdoc corría en todo PR. **Cerrado con dos cosas:** el patrón entra en la lista, y el "chequeo" deja de ser un **print** y pasa a ser una **reconciliación ejecutable** — un step recorre todo `*/Cargo.toml` y **falla** si un crate del árbol no casa ningún patrón. La lista de crates no se escribe a mano: se deriva, y la única excepción es un crate que declara su propio `[workspace]` (hoy `fuzz/`), porque entonces no es member. *Un print no es un chequeo; un gate que no puede fallar no es un gate.*
- **M-2 (Medium):** `rustdoc` es required y conservaba `if: github.actor != 'dependabot[bot]'` — todo PR de Dependabot lo reportaba `skipped` = Success, justo la semántica de `FIND-787` que este commit hace *cargable*. Guard de actor **eliminado**, con el mismo razonamiento que el propio fichero ya aplica a otro required (`:351-354`, FIND-472). Coste declarado: rustdoc es el job más caro del fichero (~1m30 s caliente, 13m05 s frío) y un bump de dependencias es exactamente lo que puede romper un `cargo doc -D warnings`.
- **M-1 / L-1 / L-2 (declarados, no diferidos):** `Generated indexes are current` es un required **rojo en develop** (`gen-index --check` → exit 1, y el rojo que nombra es una fila `EMB-10`, no nuestros ficheros); arreglarlo exige `gen-index --write` (indexaría ficheros de otros carriles, clase `FIND-792`) y tocar `docs/index.md` (zona prohibida). `MSRV`, `Experimental Crates Check` y `Miri` siguen siendo skippables por actor: el guard no los juzga y quitarlo es una decisión de coste del owner. Y la rama de skip del guard sale 0 antes de mirar las suites: con `docs=false` están fuera de alcance por decisión medida.
- **L-3 (Low), cerrado:** el hook de `.opencode` era **fail-open** si faltaba `node` (WARNING y seguía). Ahora **bloquea**, con el escape declarado `SKIP=harness-contract`.
- **El hallazgo que el review no buscaba - y que costó tres intentos:** `actionlint` **se cuelga con shellcheck** (>120 s, matado, 0,4 s de CPU) en este script, y no sólo por "una sentencia nueva": también **por el texto de un comentario** que cita sintaxis de shell. Bisección con tope duro en cada medida: bucle con `continue` → cuelga; bucle con sustitución de patrón → cuelga; mismo código con comentarios sin sintaxis de shell → **0,85 s**; el mismo comentario citando esa sintaxis → cuelga otra vez. **Salida robusta:** la lógica va a un **step propio** y `PATTERNS` a `env:` del job (una sola copia, la usan los dos steps). Resultado: **1,35 s** con shellcheck, 0,13 s sin él, y los **20 workflows 4,81 s**, exit 0. Es un dato nuevo para `FIND-785`.
- **Verificación post-fix, 19 caras contra los `run:` extraídos (no copiados), `git` falso, `PATTERNS` extraído del YAML como lo haría GitHub: `19 pass / 0 fail`.** Las nuevas: **p** `vanta-proxy/` solo → `docs=true` (el agujero de H-1); **q** `fuzz/` → `docs=false`; **r1** reconciliación sobre el árbol real → exit 0; **r2** un crate falso fuera de los patrones → **exit 1** nombrando el crate. Re-medido el censo con el patrón añadido: **369 de 2419 trackeados (15,3 %)** fuera, contra 430/2415 (17,8 %) antes.
- **No se tocó ningún ruleset** (ningún job cambia de nombre; `docs-scope` es un job nuevo que nadie exige).
- **NOTICED BUT NOT TOUCHING:** `CI_POLICY.md` queda **más** stale (ya lo estaba por `FIND-807`): ahora tampoco `docs-gates` filtra el push. Fuera del write-scope.

### Review P2-01 del lote (ronda 1): el registro de `FIND-787` tenía una afirmación falsa (`FIND-787`/`FIND-815`)

- **Fecha:** 2026-11-27
- **H-2 (High) — `FIND-787`:** el cierre afirmaba que el guard era el **único** required en `failure` en el PR #292. **Falso:** el revisor leyó los 15 contexts **sin filtro** y había **tres** — `Tests Executed (guard)`, `Generate API reference (rustdoc)` y `Generated indexes are current` (estos dos ya rojos en `develop`). El `jq` del cierre filtraba **por nombre** (`select(.name|test("Tests|Secret Scan|Format Check|Clippy"))`), así que excluía **11 de los 15 por construcción**: "el único" era un artefacto del filtro. Es el patrón de `FIND-118` cometido dentro del cierre del gate fundacional del lote. **Corregido** en `docs/dev/tasks/FIND-787.md` con los 15 contexts sin filtro y la lección escrita; la retirada de la fila **se sostiene** por lo que de verdad prueba: el guard reportó `failure` en el caso exacto de su contrato (`skipped` ×3) con las 4 anotaciones nombrando cada job, y la semántica de `skipped` está documentada y re-medida en `FIND-815`. Lo que no se puede escribir es "el único".
- **L-1 — `FIND-815` (declarado):** `MSRV Check (1.95.0)`, `Experimental Crates Check` y `Miri (UB Detection)` son required y siguen con `if: github.actor != 'dependabot[bot]'` ⇒ en un PR de Dependabot reportan `skipped` = Success. Misma clase que `FIND-787`, en tres checks más. Quitarles el guard de actor cuesta runner real en cada PR de Dependabot (Miri es el job más caro del fichero): es decisión de coste del owner, el arreglo es de una línea por job y el patrón ya está escrito en el mismo fichero (`FIND-472`, `ci-rust.yml:236-269`).
- **L-2 — `FIND-815` (declarado):** la rama de skip sale 0 antes de mirar las tres suites. Con `docs=false` están fuera de alcance por decisión medida y un run cancelado no gatea el head nuevo, así que no desbloquea un merge indebido; pero el invariante que el comentario declara no es exactamente el que ese camino impone.
- **Lo que el revisor confirmó de estas dos filas:** el guard de `FIND-815` es **genuinamente fail-closed** (10 caras propias, ninguna lo pone verde con algo rojo) y el coste de runner añadido es **cero**; y de `FIND-787` los hechos 1 y 2 (el guard existe, está required) se sostienen sin discusión.
- **NOTICED BUT NOT TOUCHING:** `Generated indexes are current` sigue **rojo en develop** por deriva pre-existente (`gen-index --check` → exit 1, con una fila `EMB-10` como primer desajuste); el lote lo agranda con 5 task files y no puede arreglarlo: `--write` indexaría ficheros de otros carriles (clase `FIND-792`) y `docs/index.md` es zona prohibida.

### L-3 del review: el hook del harness deja de ser fail-open cuando falta `node` (`FIND-821`)

- **Fecha:** 2026-11-27
- **Hallazgo (Low) del review P2-01:** `.opencode/.githooks/pre-commit` era **fail-open** en un camino: si `node` no estaba, imprimía `WARNING: node not found — the harness contract was NOT verified` y **dejaba pasar el commit**. El caso "falta el script del padre" ya estaba declarado en el task file; el de `node` no, y es el patrón que este lote combate: *un gate que avisa y pasa no es un gate*.
- **Lo que se cambió:** ese camino ahora es **fail-closed** (`FAILED=1`) con dos mensajes: `node` es prerequisito duro de este repo (`package.json`, `node_modules/`), y el escape es el declarado de siempre, `SKIP=harness-contract`, que ya imprime en voz alta que el contrato **no** se verificó.
- **Por qué no rompe carriles:** el hook se instala por clon (`git -C .opencode config core.hooksPath .githooks`) y bloquea sólo el commit **dentro de** `.opencode`; el padre tiene su propio `core.hooksPath` y no lo usa. Y el árbol ya tiene `node` en todos los carriles: lo que cambia es qué pasa el día que falte.
- **Verificación:** el hook sigue bloqueando un fichero inválido (DOC-04) y sigue cazando violaciones del contrato; `--self-test` **89/89**. La rama de `node` ausente se verificó por lectura del `elif` y no ejecutando sin `node` (quitarlo del `PATH` en el árbol compartido no es una prueba segura).
- **Review:** `vanta-review`, contexto fresco; el resto de la fila lo dio por `cumple` (DOC-04 byte-idéntico al del padre, `--root` correcto, `SKIP` ruidoso, config local declarada como coste).

### MCP Server / Code Mode: harness entregado, corrida pendiente (`FIND-674`)

- **Fecha:** 2026-11-27. Entregado `benchmarks/mcp_profile_bench.py` (sin dependencias nuevas, `ruff` limpio) que mide las tres cosas de la fila: **bytes/tokens de `tools/list` por perfil** (desde una captura, con la reducción publicada con su aritmética), **latencia JSON-RPC p50/p95/p99** de `context_assemble` / `memory_recall` / `memory_put` por stdio y HTTP, y **overhead de wire de `vanta-proxy`** desde dos capturas.
- **Criterio fijado antes de ver números**, y queda en el JSON: dispatch por `code` **< 2×** el p50 de la llamada directa, y overhead de proxy **< 5 %** de los bytes de respuesta.
- **Verificado:** `--self-check` **exit 0** valida la contabilidad sobre un fixture sintético (88 tools → 9495 B ≈ 2374 tok; 16 → 1719 B ⇒ reducción 81,90 %; 1 → 108 B ⇒ 98,86 %). Eso valida la **aritmética**, no el servidor: los 88 tools del fixture no son el catálogo real.
- **Sin capturas ni servidor sale `exit 2` nombrando lo que falta.** No se publica ningún número.
- **Por qué no hay corrida:** el catálogo y los perfiles viven en Rust (`vantadb-mcp/src/handlers/tools.rs`: `full` 88, `brain` 16, `vanta_dispatch`), así que sólo el servidor corriendo renderiza el `tools/list` de un perfil; `cargo build -p vantadb-mcp` necesita un workspace que compile y hoy falla por WIP ajeno (`E0425` en `src/storage/vfile_crypto.rs:377`, `E0382` en `src/wal.rs:920`). Medir ese árbol sería publicar el WIP de otro carril.
- **Estado:** la fila **no se cierra** — es la misma regla que `FIND-664` defiende: un benchmark entregado sin corrida es exactamente lo que ese hallazgo documenta.

### La fase cifrada de CERT no alcanzaba el indice de texto, y `actionlint` ya tiene su caso minimo (`FIND-919`, `FIND-907`)

- **La premisa se midio con el listado, no con una corazonada:** el selector de la fase 02 de `snapshot-certification.yml` es `test(snapshot) or test(pending_restore)` y devuelve **45 tests con 0 de `f829/f830/f513`**. Con el selector nuevo: **9 listed, y 9 executed**. «No aparecian ni como `skipped`» queda explicado por definicion: **un test que no se selecciona no se salta**.
- **El cambio no amplia el bloque certificado:** anade el paso `08-text-index-encrypted` con su propio `listed.txt`, `junit.xml` y la comprobacion `listed != executed`. La fase 02 queda **byte-identica**.
- **Por que:** editar la linea del selector **cuelga `actionlint`**. Medido por el carril y **reproducido desde fuera** sobre una copia: HEAD sin tocar → **exit 0 en 0,20 s**; **la misma linea** +1 espacio → exit 1 en 0,40 s; **+10 chars → HANG (>20 s)**; +50 chars → HANG (>30 s). Y no es el parentesis: un relleno plano de 51 bytes sin parentesis tambien cuelga.
- **Lo que eso hace con `FIND-907`:** deja de ser «sin reproduccion». El sujeto era nuestro, el umbral esta entre **+1 y +10 caracteres**, y **no es lentitud: es bloqueo** (0,8 s de CPU sobre 33 h, compatible con un pipe de shellcheck que nadie drena). La mitigacion —`timeout 60` en los dos hooks— pasa de parche a respuesta definitiva, y lo que queda es el reporte upstream con los tres casos.
- **Dos cosas que el carril declaro y no toco, con razon:** `pending_restore` no se puede sacrificar para comprar bytes (selecciona el lock del motor), y `check-cert-lane-paths.mjs` deriva los crates solo de `run_phase`, asi que un `nextest -p <otra-crate>` fuera de ahi es invisible al gate.
- **Un error propio que el carril corrigio:** su primera medicion del selector viejo imprimio `0`, y era un **parse roto** (JSON no encontrado, `$rows.Count` sobre `$null`). Lo detecto porque un `0` ahi implicaba que la fase 02 estaria siempre roja — incompatible con un carril verde. Es la clase `FIND-785`: **un contador sin validacion de la fuente no es una medicion**.
- **Task file:** [FIND-919](../../tasks/FIND-919.md)

### El bypass del ruleset queda acotado a `pull_request`: `develop` ya no acepta pushes sin gate (regla 14)

- **Lo que se midio:** el push de 37 commits entro a `develop` **sin gate** y el CI corrio despues — **~59 min de ventana** (21:28Z → 22:27Z)— porque el ruleset `23692587` tenia `bypass_actors: [{actor_id: 5, RepositoryRole, bypass_mode: "always"}]`. El mensaje del remoto lo decia y era facil leerlo como rutina: `Bypassed rule violations … 15 of 15 required status checks are expected`.
- **Lo que se cambio (decision del owner, D3, variante A):** `bypass_mode: "always"` → `"pull_request"`. Mismo `enforcement: active`, mismas 3 reglas, los mismos **15 required checks** y `strict_required_status_checks_policy: true`. Payload validado antes de enviarlo (2103 B, 6 claves mutables, cero campos read-only) y **backup verificado**: si el `GET` no trae `bypass_actors` (lo omite cuando el token no puede escribir el ruleset) no hay rollback, asi que el paso 0 es comprobarlo.
- **Lo que eso cambia en el trabajo diario:** un push directo a `develop` con commits nuevos **se rechaza** — un SHA nuevo no tiene runs de los 15 contexts, y "expected" ya es violacion. El camino pasa a ser rama + PR. Queda escrito como **regla 14** en `docs/dev/workflow/RULES.md` para que el proximo carril no descubra el `GH013` a las 2 de la manana.
- **Lo que NO cierra, y hay que decirlo:** el Admin sigue pudiendo **mergear** un PR con checks rojos. El ruleset quita el atajo del push directo, no la autoridad. El control de eso es politico, no tecnico.
- **Rollback:** `.opencode/ops/ruleset-23692587.before.json` (1598 B) + el mismo `PUT` con `bypass_mode = "always"`.

### El pre-push no sabia medir una rama nueva, y con la regla 14 eso bloqueaba todo (`FIND-923`)

- **El sintoma:** la primera push de `wave/2026-11-30` (12 commits) salio con **134 violaciones de cierre**. La misma comprobacion contra la base correcta daba **CLOSURE OK**.
- **La causa, en una linea:** `.githooks/pre-push:120` resolvia la base de una rama nueva con `merge-base local_sha origin/HEAD`, y `origin/HEAD` apunta a `refs/remotes/origin/main` — la rama **por defecto del remoto**, no la de la que se corto el trabajo. Una rama cortada de `develop` medía **todo lo divergido desde el fork con main**.
- **Por que pesa mas de lo que parece:** con la regla 14 el push directo dejo de existir, asi que **el camino de rama nueva es el unico**. Un hook que no puede medir una rama nueva bloquea **el 100 % de los cambios**. El defecto estaba latente desde siempre y se volvio total el dia que cambio el flujo.
- **El cambio:** la base es lo que **viaja** — los commits que no estan en **ninguna** rama de `origin` (`rev-list local --not --remotes=origin --reverse | head -1`, y su padre). No depende de donde apunte `origin/HEAD`. Los dos fallbacks anteriores quedan **detras**, no delante.
- **Medicion:** base `8960cb2db` (tip de `origin/develop`) y **12 commits**, exactos; `check-closure -Diff` sobre esa base → **CLOSURE OK**. El camino de rama existente (base = `remote_sha`) queda intacto.
- **Task file:** [FIND-923](../../tasks/FIND-923.md)

### El build sin proveedores tiene lane propia, y su prueba negativa vacia el filtro (`FIND-914`)

- **El defecto era de matriz, no de codigo:** `ci-rust.yml` pasa `-p vantadb . -p vanta-memory .` en **una** invocacion, y `vanta-memory/Cargo.toml:59` activa `remote-inference` sobre `vantadb`. La unificacion de features volvia el `#[cfg(not(any(remote-inference, embed-local)))]` **inalcanzable**, asi que los dos tests del path "sin proveedor" de `EGO-07` no los ejecutaba nadie.
- **Lo que se midio antes de escribir el YAML:** el feature set de `Tests (Linux)` **si** los selecciona (3 tests); el mismo set **+ `remote-inference`** da `Starting 0 tests … (2861 skipped)` y `error: no tests to run`. Es decir: el `cfg` es lo unico que los apaga, y eso convierte la prueba negativa en algo verificable en vez de en una hipotesis.
- **El numero que hacia falta:** el set minimo que compila **el test binary** sin encender proveedores es **1 feature, `fjall`**. Con **0** features falla con un error (`E0425` en `src/migration.rs:918`, exit 101).
- **Verde, con nombre y apellido:** `2 tests run: 2 passed, 2675 skipped` — los dos `embed_on_put_*_without_provider` ejecutados. Y la negativa: anadir `remote-inference` a mano deja el filtro vacio y `--no-tests=fail` lo pone en rojo.
- **Tercer test muerto, encontrado de paso:** `src/executor.rs:1851` `auto_embed_insert_marks_unavailable_without_provider` (de `FIND-485`) tampoco corre en ninguna lane. No se sumo al filtro a proposito: su `cfg` no depende de `embed-local`, asi que incluirlo debilitaria la prueba negativa.
- **Un escape que no existia:** el hook mato `actionlint` por `HUNG (>60 s)` (contencion de CPU contra el techo) y sugirio `SKIP=actionlint` — **rama que no estaba implementada**. Corregido: el escape existe y se anuncia como *"no lint verdict was produced"*.
- **Task file:** [FIND-914](../../tasks/FIND-914.md)

### El golden de la API publica ya corre en `develop`, y el nightly tiene una razon (`FIND-925`)

- **La premisa, medida en el remoto:** el run `46518397455` (push a `develop`, 30-nov) dejo el check-run **`Public API Snapshot` en `skipped`**, y el ruleset no lo cuenta entre sus 15 contexts. **0 ejecuciones** del unico test que detecta una ruptura de superficie publica.
- **Lo que decide el diseno, y no es el harness:** la corrida local pasa con el pin `1.95.0` exterior, asi que el job **no** necesita nightly por si mismo. Lo necesita **el hijo** que lanza el test: `public_api.rs:134` fija `.toolchain("nightly")` → `rustup run nightly cargo rustdoc`, porque el rustdoc JSON es nightly-only. Y `rust-setup` instala **solo** el canal pedido, asi que un job en `1.95.0` fallaria dentro del hijo.
- **Por que el job declara nightly y no instala dos toolchains:** `1.95.0` + `rustup toolchain install nightly` serian **dos instrumentos** — rust-cache indexa por toolchain y el rustdoc del hijo recompilaria todas las deps en nightly dentro de un `target/` poblado por stable. Un canal, un `target/`, y el rustdoc reusa lo que el harness acaba de construir.
- **Guarda y techo, con numero:** la misma de `clippy` (`needs: rust-scope`), asi que un push solo-docs reporta `skipped` — correcto, no hay superficie que el rustdoc pueda ver. `timeout-minutes: 20` = **3x** el frio declarado por el job gemelo (~6 min), **~6x** el caliente medido en CI (197 s job / 116 s step) y **~2x** el peor local de hoy (627 s bajo contencion).
- **No es required todavia, y no por prudencia generica:** faltan tres historias y no tres verdes cualesquiera — (i) push con Rust, verde y con el test **ejecutado**; (ii) superficie cambiada sin actualizar el golden → **ROJO**, y verde tras actualizarlo (prueba de que falla por la razon correcta); (iii) push solo-docs → `skipped`. Anadirlo al ruleset es acto del owner.
- **Verificacion:** local `PASS [75.949s]`, 1 ejecutado y 8 saltados. **El cierre real es el primer run de `develop`**, y eso queda escrito en el task file en vez de darse por hecho.
- **Task file:** [FIND-925](../../tasks/FIND-925.md)

### El golden de la API se puso rojo en su primer run, y el rojo no era nuestro (`FIND-931`)

- **El dato, con su aritmetica:** `snapshot=11197 current=12005` → **+808 lineas**, y `808 = 2 x 404`: `marker::Move for` y `marker::Forget for`, uno por cada 404 entradas `Freeze`. **Cero cambios de superficie.**
- **La causa:** el golden se genero con nightly **1.101.0 (2026-10-01)** y el job instalaba `nightly` **flotante**, que ese dia era **1.102.0**. rustc anadio dos auto-traits y el diff los reflejo con fidelidad. **Un gate cuyo artefacto depende del dia en que se instala el canal mide el calendario, no la API** — y si hubiera sido required, habria bloqueado el repo un dia al azar.
- **El arreglo son DOS sitios, y el segundo es el que importa:** el workflow pasa a `nightly-2026-10-01`, y el hijo del test (`public_api.rs`, que pedia `.toolchain("nightly")` a pelo) lee `VANTADB_PUBLIC_API_TOOLCHAIN`. Sin el segundo, pinear el harness no sirve: el hijo seguiria pidiendo el flotante — el mismo error que arreglar el reloj y seguir mirando el de al lado.
- **Verificacion:** `actionlint` **exit 0 en 0,42 s**; y local con la variable puesta, el test da **ok** (8,61 s con cache), asi que el mecanismo funciona y el default no cambia para `main`.
- **Y el hallazgo colateral del monitor, que no es nuestro:** `Tests (macOS)` salio `cancelled` porque GitHub no le asigno runner (`The job was not acquired by Runner of type hosted`), y `Tests Executed (guard)` —correctamente fail-closed— lo convirtio en required rojo. Un fallo de infraestructura enciende un required: se arregla re-ejecutando, no con codigo.
- **Task file:** [FIND-931](../../tasks/FIND-931.md)

### El hueco de features que el workspace tapaba, y el gate que lo cierra (`FIND-934`)

- **La premisa se afino al medir:** el comando de la fila **no fallaba solo** — `clippy -p vanta-memory --all-features` sale **EXIT 0** con dos warnings; falla en la forma gateada que usan CI y `verify.ps1`: `-- -D warnings` → **EXIT 101**. Y eran **dos** simbolos, no uno: `VerifiedRegistryInfo` ademas de `verify_registry_key`.
- **La causa:** el consumidor vive tras `cli` **y** `encryption`, y `vanta-memory --all-features` activa `encryption` (via `erasure`) **sin** `cli`. El arreglo es el `cfg` que el consumidor ya tiene, no un `allow`: `#[expect(dead_code)]` se cumpliria **al reves** y reventaria en la combinacion **con** `cli`.
- **Y el dato que cambia la propuesta de gate:** con `crypto.rs` pristino, `-p vanta-memory --all-features --all-targets` sale **0**. No es que no haya hueco: `--all-targets` mete el dev-dependency `vantadb = { features = ["cli"] }` y la unificacion **vuelve a encender** `cli`. Un gate que sale verde por la razon equivocada es peor que ninguno, asi que el step nuevo es **lib-only** y lo dice en el comentario.
- **Medicion:** `clippy -p vanta-memory --all-features -- -D warnings` **101 → 0** · `--lib` 0 → 0 (sin features el modulo `crypto` ni se compila, o sea "limpio" no significaba nada) · el comando exacto de CI 0 → 0 (`1m 41s`) · `nextest -E test(verify_key)` **6/6**: el consumidor sigue vivo.
- **Colateral de la misma clase, declarado:** `clippy -p vantadb --no-default-features --features encryption` da `field repeat_ids is never read` en `probe.rs` — campo que **no existe en HEAD**, lo esta añadiendo el carril de `FIND-936`. Se comprueba al cerrar ese.
- **Task file:** [FIND-934](../../tasks/FIND-934.md)

## Lote de correcciones 2026-12-04/05 (piloto)

| ID | Qué se cerró | Commit |
|---|---|---|
| `FIND-261` | verify-release falla cerrado con manifiesto vacio | `76ed70e73` |
| `FIND-262` | el gate de release rechaza pre-releases | `9fe954092` |
| `FIND-1004` | pytest embeddings/ corre en cada PR | `6266a0800` |
| `FIND-1012` | el check de supply chain entra en REQUIRED | `40b910a7d` |

### Cierres del lote (2026-12-06)

- `FIND-1007`

### Cierres de la ola C (2026-12-06)

- `FIND-1006`
- `FIND-1010`
- `FIND-1017`

### FIND-329: job ASan sin doctests (verificado, invariante documentado)
- **Fecha:** 2026-12-12
- **Objetivo:** confirmar que sanitizer-asan no ejecuta doctests (--lib --tests --bins) y dejar la invariante comentada en el step.
- **Resultado:** ✅
- **Commit:** `d588b8e32` + cierre de review

### FIND-478: sync de release sin git add -A (27 adds explicitos)
- **Fecha:** 2026-12-12
- **Objetivo:** el step de sync stagea exactamente los 21 targets del script + los 6 de gen-index; fail-closed ante pathspec inexistente.
- **Resultado:** ✅
- **Commit:** `3cec313b6` + fix `0bcafeaf5` (review fresco APPROVE en confirmacion)

### FIND-475: premisa refutada - la via manual de re-publicacion es --ref <tag> (workflow solo documenta)
- **Fecha:** 2026-12-12
- **Objetivo:** publish-pypi ya aceptaba el dispatch con ref de tag; la rama dispatch-desde-rama moria en el step de GitHub Release. Revertido y documentado en el workflow.
- **Resultado:** ✅ (premisa refutada, sin cambio conductual neto)
- **Commit:** `ed8d7c22e` + fix `2c23f1adc` (review P2-01: changes-required x2, workflow siempre verde)

### FIND-241: gate de clippy wasm32 (binding + core)
- **Fecha:** 2026-12-12
- **Objetivo:** wasm32 no estaba en ningun gate; lint medido verde (14 s warm) en ambos comandos.
- **Resultado:** ✅
- **Commit:** e954b829c + fa43f0cd3 (timeout 30m)

### FIND-958: gate version-sync en readiness (pre-push caza el desfase local)
- **Fecha:** 2026-12-13
- **Objetivo:** sync-workspace-version --check tambien local (0.1 s), no solo en CI.
- **Resultado:** ✅
- **Commit:** d76e988f8

### FIND-946: check-cli-commands --against-tag avisa contra el release publicado
- **Fecha:** 2026-12-13
- **Objetivo:** modo opt-in que re-evalua los comandos documentados contra el cli.rs del tag y avisa sin fallar.
- **Resultado:** ✅
- **Commit:** 3776da0e7 + opcionales del review

### FIND-947: una sola formula Homebrew tracked (Formula/ canonica)
- **Fecha:** 2026-12-13
- **Objetivo:** eliminar el duplicado packaging/homebrew/vantadb.rb; procedencia fusionada en Formula/vantadb.rb.
- **Resultado:** ✅
- **Commit:** c15d9fda8 + c5ae89b86

### FIND-942: fmt del pre-commit solo sobre ficheros stageados
- **Fecha:** 2026-12-13
- **Objetivo:** rustfmt por fichero stageado (skip_children) en yaml y fallback; el WIP ajeno ya no bloquea commits.
- **Resultado:** ✅ (review degradado con waiver)
- **Commit:** 18a593d46 + cadf3685e

### FIND-959: sync-workspace-version cubre los Cargo.lock standalone
- **Fecha:** 2026-12-13
- **Objetivo:** --check/--write sincronizan todas las entradas internas de los 5 locks standalone; release.yml los stagea.
- **Resultado:** ✅ (review degradado con waiver)
- **Commit:** 3f4175797 + e493b1410

### FIND-790: los jobs de certificacion dejan rastro ante fallo (if: always + pipefail)
- **Fecha:** 2026-12-13
- **Objetivo:** uploads de resultados siempre y pipefail en los 14 benches con tee; ningun fallo posterior al arranque pierde la evidencia.
- **Resultado:** ✅ (cierre degradado con waiver)
- **Commit:** 967a27579

### FIND-1041: pins de SDK unificados y cota inferior en el gate de version
- **Fecha:** 2026-12-13
- **Objetivo:** pin vantadb-py >=workspace,<next-minor en los 9 adapters; el sync exige ambas cotas y test_pins deriva de la version workspace.
- **Resultado:** ✅
- **Commit:** 3e923b449 + b7e8fd3eb

### FIND-940: el guard de tests ejecutados distingue el cancelled de infra del provocado
- **Fecha:** 2026-12-13
- **Objetivo:** un job cancelado sin steps por pool caido no enciende el required; una cancelacion provocada o del run entero sigue en rojo.
- **Resultado:** ✅
- **Commit:** 03178474f + 1b63fc5e3 + 186f0563f

### FIND-212: SBOM npm/TS en el step de release (sbom-npm.json)
- **Fecha:** 2026-12-13
- **Objetivo:** el inventario CycloneDX de la release cubre tambien el paquete npm publicado `vantadb`.
- **Resultado:** ✅
- **Commit:** 024e36bb4 + fff0e04bd

### FIND-980: los 3 gates de release miran lo que anuncian
- **Fecha:** 2026-12-14
- **Objetivo:** manifest vs crates publish=false, contenido de los .sha256 y entradas link del lock, cada uno con negativo sembrado.
- **Resultado:** ✅
- **Commit:** 29516d242

### FIND-1037: el guard de tests exige conteo por suite desde junit
- **Fecha:** 2026-12-14
- **Objetivo:** que una suite vaciada (0 tests) no pase el required: junit siempre subido + minimo por plataforma fail-closed.
- **Resultado:** ✅
- **Commit:** 18a12ed0a

### FIND-173: el spawn error del task-system ya no se enmascara como -1
- **Fecha:** 2026-12-15
- **Objetivo:** propagar signal/mensaje y marcar spawnError a cualquier latencia en campaign_verify_cmd.
- **Resultado:** ✅
- **Commit:** f7343d7 (.opencode)

### FIND-167: trace auditable del gate HARD-07
- **Fecha:** 2026-12-15
- **Objetivo:** review con modo/contextos/veredicto en el trace, waiverRecorded propagado y fromState correcto.
- **Resultado:** ✅
- **Commit:** c12ee90 (.opencode) + 71283b546

### FIND-952: consolidación de binarios de test (80 [[test]] → 46)
- **Fecha:** 2026-12-16
- **Objetivo:** consolidar 11 binarios de test en 4 agregados por directorio y fate de nextest, sin unión de features, y borrar 27 declaraciones raíz redundantes.
- **Resultado:** ✅ 117 → 110 test targets; 52/52 verdes en los 4 agregados; review P2-01 APPROVE.
- **Commit:** a73891dbe + e1c6f3fb2

### FIND-979: lock de examples auditado con claves filtradas
- **Fecha:** 2026-12-16
- **Resultado:** ✅
- **Commit:** 7ad3c0d39

### FIND-470: required checks sin guard de actor
- **Fecha:** 2026-12-16
- **Resultado:** ✅
- **Commit:** 55e8f4c62

### FIND-1062: coverage gate sobre la root crate
- **Fecha:** 2026-12-16
- **Resultado:** ✅
- **Commit:** fb1e608b1

### FIND-1036: cobertura required declarada de los binarios de durabilidad
- **Fecha:** 2026-12-16
- **Resultado:** ✅
- **Commit:** 4c3fd1a80

### FIND-665: el baseline de benchmarks era un seed nunca medido y el gate se comparaba contra él
- **Fecha:** 2026-12-16
- **Objetivo:** `benchmarks/criterion_baseline.json` se declaraba PLACEHOLDER (`:7`) con commit `TBH-02-initial-seed` (`:4`): 9 labels nominales derivados de leer los benches, nunca medidos. Como los labels coinciden con IDs reales, `compare` comparaba números reales contra inventados; los benches sin label caían en `new_benchmarks` y no podían regresar. `compare` es `continue-on-error` (`certification.yml:1068`, `nightly.yml:668`) y un `has_regression` fabricado abre issue y bloquea la promoción del baseline (`certification.yml:1161`) → auto-candado.
- **Resultado:** ✅ `scripts/bench_regression.py` gana `placeholder_reason` (description con "placeholder" o commit del seed) y `host_mismatch` (`metadata.host` ≠ host actual): un baseline no comparable se trata como vacío (todos los labels a `new_benchmarks`), con `::notice::` y `baseline_ignored` en el JSON; `--fail-on-placeholder` lo convierte en exit 2. `extract`/`update-baseline` registran `metadata.host` (OS+arch) porque el spread del instrumento es 7-9 % en la misma rama y 16-42 % en las familias vector/híbridas (BENCHMARKS.md §11/§20): un baseline de otra máquina es ruido, no referencia. El baseline versionado se re-capturó con la maquinaria existente (`CRITERION_HOME` fresco → `cargo bench` de `hnsw_pure`/`hybrid_queries`/`stress_test` → `extract` → `update-baseline`): 7 labels medidos, host `Windows-AMD64`, cero PLACEHOLDER.
- **Verificación:** (a) compare contra sí mismo → `stable_count: 7`, 0 regresiones, `has_regression: false`; (b) +50 % sintético → 1 regresión `critical`, `has_regression: true`, exit 1 con `--fail-on-regression`; (c) seed PLACEHOLDER → 0 regresiones, todos nuevos, notice; (d) ídem + `--fail-on-placeholder` → exit 2; (e) baseline de otro host → 0 regresiones, todos nuevos. RED con datos reales: el script viejo contra el seed fabricaba 5 regresiones `critical` (hasta +37.092 % en `hnsw_pure/search_10k`). `py_compile` OK; `ruff check` deja 4 hallazgos preexistentes (F401 `re`, 2×UP032, UP017), ninguno del cambio.
- **No capturado (declarado):** `high_density` — fuera de CI siembra 1M nodos y con `CI=true` su grupo spam pide `sample_size(3)` contra el mínimo 10 de criterion (`benchmark_group.rs:97`). Sus labels quedan `new_benchmarks` hasta la promoción programada de `analyze`.
- **Commit:** este commit (FIND-665)

### FIND-510: sin gate de tamaño del `.crate` (413 de crates.io)
- **Fecha:** 2026-12-16
- **Objetivo:** `verify-release.ps1` no medía el `.crate`: un `include/exclude` mal recortado vuelve a pasar de 10 MiB y crates.io responde HTTP 413 en el publish (el 413 real de 2026-09-20, 38 MiB comprimidos, está documentado en `Cargo.toml:13-14`).
- **Resultado:** ✅ sección nueva `2b. Package size` en `scripts/verify-release.ps1`: mide el `.crate` comprimido (`target/package/vantadb-<ver>.crate`, o `-CratePath`) contra un umbral de 8 MiB (20 % de margen bajo el límite duro de 10 MiB); al superarlo imprime tamaño real, umbral, límite y remedio, y suma un FAIL (exit 1). Sin `.crate` local imprime SKIP (un checkout de CI no tiene artefactos de build); un `-CratePath` explícito inexistente o directorio es exit 2. Exit codes 0/1/2 y el modo fixture existente intactos.
- **Verificación:** matriz contra el script real: real 1.76 MiB → exit 0 · fixture 11 MiB → exit 1 · 8 MiB exacto → 0 · 8 MiB+1 → 1 · sin crate → 0 (SKIP) · path inexistente → 2 · regresión `-FixtureAssets "x"` con manifest fixture → 3 FAIL + 2 SKIP (idéntico al previo + 1 SKIP; 14 FAIL esperados con el manifest real). `[Parser]::ParseFile` 0 errores; `cargo fmt --check` exit 0; invocación real `-Tag v0.9.0` → ALL GREEN exit 0.
- **Commit:** este commit (FIND-510)

### FIND-263: fences TS de docs/ sin gate
- **Fecha:** 2026-12-16
- **Objetivo:** `check-doc-examples.mjs` solo extraía fences python/rust: 63 fences TS en 12 ficheros (43 en `TS_SDK.md`) no se validaban, y `typedoc` no existe en el repo (compilar firmas es rojo el día 1; `dist/` no se commitea, R-2).
- **Resultado:** ✅ el gate clasifica `ts|tsx|typescript` con el extractor existente (`extractBlocks`, `SKIP_MARKER`, placeholder) y resuelve las cadenas `db.x.y`/`Client.x` de cada bloque contra el snapshot versionado de superficies JS (`docs/api/bindings-parity.json`, mantenido por `check-bindings-parity.mjs`) más los miembros de `vantadb/ts/src/*.ts`: sin compilar, sin typedoc, sin ejecutar nada. Presupuesto TS = 0 (no hay deuda basal); el budget Python (1) sigue separado e intacto. `SKIP_MARKER` ahora reconoce `//` y `/*` además de `#` y `<!--` (sintaxis del lenguaje del bloque).
- **Verificación:** `node scripts/docs/check-doc-examples.mjs --self-test` → exit 0 (26 aserciones, 8 nuevas de TS: firma→fragment, skip, ellipsis, métodos reales, cadena chequeada, método inventado→missing, cola primitiva sin falso positivo) · `--json` → exit 0, `byLang.ts=63`, `ts={runnable:17, fragment:46, chainsChecked:45, chainsUnresolved:0}`, missing TS 0 (Python sigue 1/1) · sonda end-to-end con un fence que nombra `db.search_memory` → exit 1 con `file:line` y cadena (fichero temporal eliminado) · `check-links.mjs` y `check-docs.mjs` → exit 0.
- **No capturado (declarado):** tipos, argumentos y precisión por sub-cliente (unión plana de superficies: un método en el sub-cliente equivocado pasa); solo se chequean 2 segmentos (3 bajo `memory`/`graph`/`wiki`/`system`/`wasm`/`native`) para no juzgar miembros de primitivos (`db.backend.toUpperCase`); fences-firma y bloques con `...` quedan fragment (no fallan). Documentado en `docs/dev/workflow/gate-doc-examples.md`.
- **Commit:** este commit (FIND-263)

### FIND-193: planFile explicito respetado en budget/verify del task-system
- **Fecha:** 2026-12-17
- **Resultado:** ✅
- **Commit:** f683567

### FIND-394: compile-gate declarado suficiente para canonical_p99 en PR (con evidencia)
- **Fecha:** 2026-12-17
- **Resultado:** ✅
- **Commit:** 1219fad34

### FIND-405: ADR gate por superficie real de API (13/13 casos)
- **Fecha:** 2026-12-17
- **Resultado:** ✅
- **Commit:** 8ea349769

### FIND-512: dependabot.yml con directorios reales
- **Fecha:** 2026-12-17
- **Resultado:** ✅
- **Commit:** efb74e506

### FIND-907: el cuelgue de actionlint al editar CERT tiene causa upstream medida y la mitigacion queda como respuesta

- **Fecha:** 2026-12-17
- **Objetivo:** dar evidencia reproducible y decision al cuelgue de `actionlint` al tocar el bloque certificado de `snapshot-certification.yml` (fase 02), con la mitigacion ya presente en los hooks.
- **Resultado:** ✅ reproducido fuera del repo: copia de HEAD -> exit 0 (337 ms); +1 espacio al final de la linea -> exit 1 (SC1101); +7 chars -> HANG; +10 -> HANG (determinista, 2/2); `-shellcheck=` -> 0. Frontera medida: 4079 B linta / 4080 B cuelga = 4096 B de pipe de Windows mas el prefijo inyectado. Identico con el pin de CI (1.7.7) y con local (1.7.12) -> el pin no es la variable. Atribuido al deadlock upstream de escritura pre-`Start` en `StdinPipe` (`rhysd/actionlint#702`, `#712`, `#763`, abiertos; `#650` cerrado por el PR `#651`). En HEAD, `ci-rust.yml:1293` (9378 B) cuelga en Windows: `timeout 60 actionlint .github/workflows/*.yml` -> 124; `-shellcheck=` -> 0 en 0,9-1,1 s (858 ms aca, 1070 ms re-medido por el revisor). Decision: no se toca pin ni hooks; la mitigacion (`timeout 60`, `SKIP` anunciado, readiness TIMEOUT-continua) queda como respuesta definitiva y el comentario upstream queda preparado en el task file.
- **Commit:** este commit
- **Task file:** [FIND-907](../../tasks/complete/FIND-907.md)

### FIND-951: build-jobs derivado de $Jobs con techo de RAM (ya implementado) documentado
- **Fecha:** 2026-12-17
- **Resultado:** ✅
- **Commit:** 973e14784

### FIND-174: cierre del plan 6 con review P2-01
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** 73bb7e602

### FIND-449: cierre del plan 6 con review P2-01
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** 58ea3ab39

### FIND-953: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-954: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-955: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-956: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-960: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-961: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-962: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-963: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-964: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-965: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-966: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-967: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-968: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-969: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-970: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-971: arreglo de CI/repo cerrado (registro retroactivo)
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** n/a (arreglo registrado en el Backlog como MEDIDO antes de retirar su fila)

### FIND-166: prosa del harness sincronizada con HARD-07 y el schema real
- **Fecha:** 2026-12-19
- **Resultado:** ✅
- **Commit:** 3fcf292


### FIND-1063: chaos sin retries (una carrera no se esconde en un reintento); audit conserva retries trazables por junit
- **Fecha:** 2026-12-20
- **Objetivo:** quitar `retries = 1` de `[profile.chaos]` (sin bloque junit no queda evidencia del intento fallido) y documentar por que `[profile.audit]` lo conserva (su `[profile.audit.junit]` registra el intento que fallo).
- **Resultado:** ✅
- **Commit:** este commit (config + docs)

### FIND-1064: coste real del job MSRV medido una vez
- **Fecha:** 2026-12-20
- **Objetivo:** `cargo +1.95.0 check --locked` EXIT=0 en 89 s (0 propios / 0 externos); el job ya era required y `minimal-versions` queda advisory.
- **Resultado:** ✅
- **Commit:** 07d0839f0

### H3-02: SSOT del gate de spec (ref + delta, auto-skip)
- **Fecha:** 2026-12-22
- **Objetivo:** una sola definicion del gate de spec en `question-gates.md`; el `## Spec` del task file REFERENCIA la mini-spec (`ref` + delta) en vez de copiarla; auto-skip con 0 decisiones abiertas; `spec-template.md`/`pipeline-full.md`/`commands/spec.md` como punteros.
- **Resultado:** ✅ contrato sin rojos nuevos; review P2-01 `vanta-review` ✅ approve; commit `.opencode` `a66eb80` (4 archivos, +65/−24).
- **Commit:** a66eb80 (repo `.opencode`)

### H3-05: Workflows JSON legacy: deprecacion aditiva documentada
- **Fecha:** 2026-12-22
- **Objetivo:** documentar en los prompts que citan workflows JSON la deprecacion aditiva del flag `unified` (`workflows/*.json` legacy, canonico `C0-unified.mjs` `TYPE_PROFILES`; sin flag la respuesta legacy es identica), corregir el conteo stale de skills al medido (8) y NO borrar workflows.
- **Resultado:** ✅ contrato harness sin rojos nuevos (3 ajenas); tests MCP 119/121 igual que baseline; review P2-01 `vanta-review` ✅ approve; commit `.opencode` `cdc3c40` (5 archivos).
- **Commit:** cdc3c40 (repo `.opencode`)
### H3-08: comando unico de cierre (verify -> review -> commit -> learnings -> state -> progreso)
- **Fecha:** 2026-12-22
- **Objetivo:** el cierre de una tarea vivia como secuencia en prosa (`pipeline-full.md` §Cierre) y sus pasos se saltaban sin veredicto. `check-closure.ps1 -Close` los juzga EN ORDEN por su artefacto durable (verify, review, commit, learnings, state, progreso, retrospectiva), con `-Skip`/`-ReviewJson`, fixtures e2e por paso (cada uno debe poder fallar) y un solo parser de filas del Backlog; `readiness.ps1` lo usa en pre-push cuando hay rango (standalone conserva `-Diff`) y `state-tools.mjs` gana el CLI `--validate-review` que reusa el guard HARD-07 (`validateReviewAccept` sigue en `:124`).
- **Resultado:** ✅ `-SelfTest` 16/16 + 22/22 · `-Diff` CLOSURE OK · harness contract 0 nuevas (1 ajena FASE-A) · parity OK · review P2-01 `vanta-review` ✅ approve (3 rondas; ronda 1: 3 high / 7 medium, todas aplicadas y medidas) · commit `.opencode` `cbf039f` · commit padre `4552e5cfe`.
- **Commit:** cbf039f (repo `.opencode`) · 4552e5cfe (padre)

### FIND-1137: targets npm y interlock exacto (ADR-0068)
- **Fecha:** 2026-12-25
- **Objetivo:** alinear metadatos/README e interlock de `release-npm.yml` con los 7 `napi.targets` reales preservando el modelo fat tarball de ADR-0068 (sin `optionalDependencies`).
- **Resultado:** ✅ `vantadb/native/package.json` (`repository.directory`), `README.md` (links + `VantaDb` + tabla 7 targets + nota D7 `win32-arm64` → WASM) e interlock exact-set en `release-npm.yml` (`actionlint` exit 0, `npm pack --dry-run --json` OK). P2-01 `REQUEST_CHANGES` (M-1/L-1/L-2) corregido.
- **Commit:** 281527f5d (local, sin push)

### FIND-1147: gate bloqueante de regresión perf en `nightly.yml`
- **Fecha:** 2026-12-25
- **Objetivo:** eliminar `continue-on-error: true` de `Compare against baseline` para que `--fail-on-regression` falle realmente en schedule/dispatch sin mover el bench de 240 min a PR (`FIND-317`).
- **Resultado:** ✅ `--baseline metricas/benchmarks/baseline/criterion_baseline.json` + cold-start `::notice::` + exit 3 en reporte faltante (`scripts/bench_regression.py`); 7/7 pruebas sintéticas y `actionlint nightly.yml` exit 0. P2-01 `APPROVE`.
- **Commit:** ecd4a4d32 (local, sin push)

### FIND-1148: skips por actor-guard y conclusiones desconocidas en required checks
- **Fecha:** 2026-12-26
- **Objetivo:** impedir que actor-guards o conclusiones desconocidas satisfagan un required check preservando EST-03 para `success|skipped|neutral` y `<missing>`.
- **Resultado:** ✅ quitado `github.actor != 'dependabot[bot]' &&` de `ci-fleet.yml` (`parity`); `ci-gate.yml` separa `<missing>`, falla `startup_failure|stale` y hace `*)` fail-closed; `check-harness-contract.mjs` extiende `required-actor-guard` y añade `ci-gate-verdict` (`140/140` self-test, matriz bash `13/13`, `actionlint -shellcheck=""` exit 0). P2-01 `APPROVE`.
- **Commit:** a7e87f0ad (local, sin push)

### FIND-1162: MSRV alineado a `1.95.0` en 5 manifests standalone y sync offline de `vantadb/native/Cargo.lock`
- **Fecha:** 2026-12-26
- **Objetivo:** alinear `rust-version` de los 5 `Cargo.toml` standalone a `1.95.0` (paridad con `Cargo.toml:755` y `rust-toolchain.toml:2`), actualizar citas normativas stale de CI y reparar el drift preexistente de `vantadb/native/Cargo.lock` que bloqueaba `--locked`.
- **Resultado:** ✅ los 5 manifests standalone (`vantadb/native`, `providers/{openai,ollama,litellm}`, `vantadb/wasm/threads-kernel`) en `"1.95.0"`, `CI_POLICY.md:71`, `ci-gate.md:31`, `ci-rust.md:31,57` actualizados (`CI_POLICY.md:576` preservado como snapshot histórico), y `vantadb/native/Cargo.lock` sincronizado en modo `--offline` (`017d60165` `FIND-1108`: 43 nombres nuevos + 4 versiones + `log 0.4.33 → 0.4.35`; 0 cambios en otros lockfiles). `cargo +1.95.0 check --locked --manifest-path vantadb/native/Cargo.toml` exit **0** (`0.33s`), `threads-kernel` wasm32 `--locked` exit **0**, `rg -n 'rust-version' --glob Cargo.toml .` 6/6 `"1.95.0"`, `check-links`/`check-docs` exit 0. Handoff job `msrv` para `FIND-1169`. Review P2-01 (`fresh`): **`APPROVE`**.
- **Commit:** `026547061` (local, sin push)

### FIND-1169: proceso CI/release, pins `nightly-2026-10-01` y 6 handoffs de workflows de Batch 5
- **Fecha:** 2026-12-26
- **Objetivo:** pinear 5 `toolchain: nightly` flotantes en `ci-rust.yml`, actualizar `.github/SECURITY.md`, endurecer sync de `release.yml`, verificar `release-plz.toml`/`release-verify.yml`/`a840490` y cablear los 6 handoffs de Batch 5 (`FIND-1157/62/63/67/70/71`), excluyendo `docs/dev/Backlog-negocio.md:121`.
- **Resultado:** ✅ `ci-rust.yml` 5 `nightly` pineados a `nightly-2026-10-01` + eliminados 6 `cargo +nightly` ejecutables (`tsan` `nightly-2026-10-02` intacto), `.github/SECURITY.md:7-8` `0.10.x` / `< 0.10`, `release.yml:184-224` falla si `prs_created == "true"` sin PR y omite limpio si no hubo PR, `release-plz.toml:32-34` vigente (`FIND-477`), `release-verify.yml` documenta espera por `v0.10.0` (`FIND-1117`), `a840490` confirmado en `.opencode`. Handoffs: `wasm-test` Node+OPFS bloqueantes (`FIND-1163`), `check-storage-versions.mjs` en `docs-gates.yml` (`FIND-1157`), `msrv` `vantadb/native` `--locked` (`FIND-1162`), `bench-smoke` en `nightly.yml` (`FIND-1167`), `ci-fleet.yml`/`demo-acceptance.yml` verificados (`FIND-1170`), OSV `providers/{openai,ollama,litellm}/Cargo.lock` (`FIND-1171`). `actionlint.exe -shellcheck=""` exit **0**, `continue-on-error` sin `CATEGORY` **0**, `check-storage-versions` **10/10** + **8/8**. Review P2-01 (`fresh`): **`APPROVE`** (4 notas Low no bloqueantes).
- **Commit:** `6b86e61eb` (local, sin push)

### DIST-18: cierre de contradicción `PROXY-01` y preparación de publicación `v0.10.0`
- **Fecha:** 2026-12-27
- **Task file:** [DIST-18](../../tasks/complete/DIST-18.md)
- **Objetivo:** cerrar `PROXY-01` por decisión owner A4 (`vanta-proxy` se publica en `v0.10.0`), romper el ciclo dev-dep `vantadb` ↔ `vantadb-code`, completar metadatos crates.io de `vanta-proxy`/`vantadb-code`, alinear holds `release = false` (`release-plz.toml`, `release-manifest.json`, `PUBLISH.md`, `SURFACE_MANIFEST.md`) y reactivar el fan-out de `release.yml`.
- **Resultado:** ✅ `gen-surface-manifest --check` OK (`25 surfaces`), `sync-workspace-version --check` OK (`27` manifests), `validate-frontier.ps1` OK, `actionlint -shellcheck=""` exit 0, `cargo package --no-verify` OK en 4/4 crates (`vantadb`, `vantadb-code`, `vanta-memory`, `vanta-proxy`), `cargo check -p vantadb-code --benches` exit 0, `check-links`/`check-docs` 0. `PROXY-01` y `DIST-18` retiradas de `Backlog.md` (`23 → 21`), `PROXY-01` en `wontfix-archive.md`. Review P2-01 Adversarial R2: **`APPROVE`**.
