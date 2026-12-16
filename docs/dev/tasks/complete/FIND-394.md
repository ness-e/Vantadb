---
title: "FIND-394: canonical_p99 nunca se mide en el gate de PR"
kind: task
status: in-progress
description: "Decidir con evidencia si canonical_p99 se mide acotado en PR o si el compile-gate se declara suficiente por escrito."
tags: [vantadb, ci, benchmark]
---

# FIND-394: canonical_p99 nunca se mide en el gate de PR

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md` (Task 12, wave 3)
- **Fuente:** fila `FIND-394` del Backlog (lote workspace 4)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Docs | CI (YAML/Markdown)
- **Turns estimados:** 6
- **Medición:** `rg -n "cargo bench" .github/workflows/ci-rust.yml` → 0 líneas; `rg -n "canonical_p99" .github/workflows/nightly.yml` → `:448` (compile-gate), `:633` (run medido)
- **Creado:** 2026-12-16T15:29
- **last-synced:** 2026-12-16T15:52
- **Estado (task status):** ✅ COMPLETED (steps ✅ + review P2-01 approve; caveat de independencia de modelo declarado en §Review)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución (review P2-01 en curso)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `nightly.yml` job `toolchain-check` (PR/dispatch, compile-gate `:444-448`) · `nightly.yml` job `bench-informational` (schedule/dispatch, medición `:628-633`) · `certification.yml` job `light-benchmarks` (`:918-919`) · `dev-tools/verify.ps1` consumo guard (`:728-736`) · `docs/user/operations/BENCHMARKS.md` §11 |
| Callees | `benches/canonical_p99.rs` (dataset GloVe-100, `CPIndex` HNSW) · `benches/common/mod.rs` (`apply_fixed_profile`) · `scripts/bench_regression.py` (comparador, banda 10 %) · `actions/cache` del baseline branch-scoped |
| Implicaciones | No cambia código ni comportamiento de CI: la decisión escrita documenta una política. No rompe contratos, no afecta performance/memoria/serialización, no requiere migración. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos o en su sección relevante):** `benches/canonical_p99.rs` (completo), `benches/common/mod.rs:30-54`, `.github/workflows/nightly.yml:400-839`, `.github/workflows/certification.yml:880-959`, `.github/workflows/ci-rust.yml` (grep `cargo bench` → 0), `docs/user/operations/BENCHMARKS.md:480-660`, `docs/dev/operations/CI_POLICY.md:1-177,390-470`, `dev-tools/verify.ps1:720-749`, `docs/dev/avance/activo/ci-cd.md:990-1045`, `.opencode/rules/release-ci.md`.
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `benches/canonical_p99.rs` → `benches/common/mod.rs` (`load_standard_dataset`, `apply_fixed_profile`, `write_metric_json`) · `nightly.yml` → `./.github/actions/rust-setup`, `scripts/download_ground_truth.py`, `scripts/bench_regression.py` · `benchmarks/criterion_baseline.json` (familia distinta).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "canonical_p99"` → 37 hits en `BENCHMARKS.md`, 26 en `nightly.yml`, 2 en `certification.yml`, 2 en `dev-tools/verify.ps1`, 1 en `benches/canonical_p99.rs` (doc), más `docs/dev/avance/activo/ci-cd.md` (§BENCH-BAND) y `llms.txt` (prohibido tocar).
- **Veredicto impacto:** bajo. Única edición de contenido: una sección de política de §11 en `BENCHMARKS.md` (English, docs/user/operations). Ningún workflow cambia de comportamiento; la Medición del cierre (líneas `:448`/`:633`) queda intacta porque `nightly.yml` no se edita.

## Contrato

"`canonical_p99` tiene medición acotada en PR **o** el compile-gate se declara suficiente por escrito." → Se cumple la segunda opción: decisión escrita en `docs/user/operations/BENCHMARKS.md` §11 con evidencia y techo declarado, verificable por `Select-String -Path docs/user/operations/BENCHMARKS.md -Pattern "FIND-394"` ≥ 1, más `node dev-tools/check-harness-contract.mjs --root .` ✅ y `actionlint .github/workflows/nightly.yml` ✅ (sin cambios de YAML).

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Medir `canonical_p99` acotado en el PR gate o declarar el compile-gate suficiente? | **A) medir acotado** en `toolchain-check` con `-- search_1000_queries_glove100d`: da un número, pero el filtro de criterion NO evita el build del índice de 100k (`canonical_p99.rs:140`, incondicional) ni la carga del dataset GloVe (gitignored, sin provisioning en el job de PR); piso ≈ 3 min de build (insert 176,3 s en dev, `BENCHMARKS.md:515`) + provisioning + search (warmup 3 s + measure 5 s, `common/mod.rs:43-49`) sobre un Fast Gate objetivo <5 min (`CI_POLICY.md:41`), sin baseline disponible en PR (el cache branch-scoped solo se restaura en `bench-informational`, `nightly.yml:581-586`) y con ruido mismo-host 7-9 % (max/min 9,9 %) contra banda 10 % (`BENCHMARKS.md:577-590`; 16,7-42,2 % en familias vector/híbridas, §20). **B) declarar el compile-gate suficiente**: determinista, barato, y es lo único que un PR puede juzgar sin baseline; el número temporal vive en el nightly con su corpus y su baseline. | **B** | ✅ decidido-por-evidencia (refs: `canonical_p99.rs:140`, `BENCHMARKS.md:515,577-590`, `CI_POLICY.md:41`, `verify.ps1:728-736`, `nightly.yml:535,543-547,581-586`) |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** Fast Gate <5 min (`CI_POLICY.md` §1) · la banda 10 % y su techo documentado NO se tocan (`BENCH-BAND`, decisión owner) · la única medición temporal de `canonical_p99` sigue siendo el nightly con baseline branch-scoped · ningún `continue-on-error` nuevo sin `# CATEGORY:` (AGENTS.md Regla 2).
- **Comandos de verificación:** `node dev-tools/check-harness-contract.mjs --root .` → exit 0 · `actionlint .github/workflows/nightly.yml` → exit 0 · `node scripts/docs/check-links.mjs` + `node scripts/docs/check-docs.mjs` → 0 · `pwsh scripts/validate-docs-coverage.ps1` → exit 0.
- **Deuda pendiente:** ninguna.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-394: canonical_p99 nunca se mide en el gate de PR` |
| `lastAction` | Step N ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | siguiente tarea del plan file |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda. No se introduce deuda nueva; la decisión elimina la ambigüedad documental de Q5 (deuda de documentación).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Decisión escrita en `BENCHMARKS.md` §11 (evidencia + techo) + `check-harness-contract` ✅ + `actionlint` ✅ + docs checks ✅ |
| **Commit** | Commit atómico (1 archivo de contenido + task file), conventional commit, verificación mecánica |
| **Release** | N/A — cambio docs/CI sin efecto user-visible de release; justificado en Notas |

## Herramientas necesarias
- Terminal (pwsh, rg, node, actionlint, python/PyYAML)
- codegraph (blast radius del bench)

**Skills cargadas (SDP):** `campaign-executor` (base del tipo CI/CD) · `progreso` (base del tipo CI/CD) · `ci-cd-and-automation` (pinned policy CI/release) · `git-workflow-and-versioning` (pinned policy CI/release) · `performance-optimization` (pinned policy performance) · `doubt-driven-development` (base del tipo) · `incremental-implementation` (lifecycle BUILD) · `test-driven-development` (lifecycle BUILD)

## Investigation Notes

- `ci-rust.yml`: **0** `cargo bench` → el Fast Gate no ejecuta ni compila benches de criterion (el consumo guard vive en `verify.ps1` local).
- `nightly.yml` PR lane (`toolchain-check`, `:412-500`): compila en release `--no-run` (`:448`) bajo `continue-on-error` (`# CATEGORY: INFORMATIONAL`) y abre issue HALLAZGO si falla (`:450-491`). Tiene un gate de path (`:432-442`) que salta el compile si no cambiaron `src/index/`, `src/storage/`, `benches/canonical_p99`, `benchmarks/`.
- `nightly.yml` medición real (`bench-informational`, `:526-809`): `if: github.event_name != 'pull_request'` (`:535`), timeout 240 min con ancla medida (`:543-548`, "on develop the GloVe-100d bench needs ~29 min of sampling"), baseline propio branch-scoped (`:566-586`), comparación informativa (`:665-676`), issue en regresión (`:744-796`).
- `certification.yml:918-919`: corre `canonical_p99` en la serie semanal `light-benchmarks` sin comparación contra baseline canónico.
- El filtro `-- search_1000_queries_glove100d` solo selecciona las funciones de criterion: `let index = build_index(&vectors)` (`canonical_p99.rs:140`) y el bloque manual de recall/latencias (`:142-192`) corren igual. No es "search-only" en costo.
- `dev-tools/verify.ps1:728-736` ya había bajado el consumo guard de `cargo bench --no-run` a `cargo check --benches` por costo de recursos (R4, 2026-11-27): precedente del propio repo de que el bench profile no pertenece a un carril rápido.
- `benchmarks/criterion_baseline.json` es el baseline de `certification.yml`/`analyze` (`hnsw_pure`/`hybrid_queries`/`high_density_search`), 0/2 labels solapan con `canonical_p99` (`BENCHMARKS.md:528` + §11 "Where the versioned file fits"): nunca es el comparador de este bench.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 steps (solo falta el veredicto P2-01) |
| % completado | 100 % de ejecución (review pendiente) |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — no aplica: solo cambia documentación de política; no toca trust boundaries, input de usuario, auth, datos ni dependencias.
- [x] **PERFORMANCE** — aplica como *sujeto* de la decisión (se decide no meter carga en el Fast Gate), no como cambio de hot path: no se modifica código que corra en producción.

## Steps

### Step 1: Escribir la decisión en BENCHMARKS §11
- **Archivos:** `docs/user/operations/BENCHMARKS.md` (`:529-533`)
- **Acción:** reemplazar el bullet `Enforcement status (Q5, owner-open)` por la decisión resuelta: PR enforcement = compile-gate; medición temporal solo nightly; evidencia (costo del filtro, ruido vs banda, ausencia de baseline PR) y techo declarado.
- **Verify:** `Select-String -Path docs/user/operations/BENCHMARKS.md -Pattern "FIND-394" | Measure-Object Count` ≥ 1
- **Estado:** ✅ COMPLETED

### Step 2: Verificación mecánica de cierre
- **Archivos:** ninguno (verificación)
- **Acción:** `actionlint .github/workflows/nightly.yml` · `python -c "import yaml;yaml.safe_load(open('.github/workflows/nightly.yml',encoding='utf-8'))"` · `node dev-tools/check-harness-contract.mjs --root .` · `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `pwsh scripts/validate-docs-coverage.ps1` · re-medición del contrato.
- **Verify:** todos exit 0 + `rg -n "canonical_p99" .github/workflows/nightly.yml` → `:448`/`:633` sin cambios
- **Estado:** ✅ COMPLETED
- **Resultado (Context Save Point):**
  - `actionlint .github/workflows/nightly.yml` → exit 0
  - `python -c "yaml.safe_load(...)"` → `jobs: 16`, exit 0
  - `rg -n "cargo bench" .github/workflows/ci-rust.yml` → 0 hits (premisa sin cambio)
  - `rg -n "canonical_p99" .github/workflows/nightly.yml` → `448:` compile-gate, `633:` run (sin cambio)
  - `(Select-String -Path docs/user/operations/BENCHMARKS.md -Pattern 'FIND-394' | Measure-Object).Count` → 1
  - `node dev-tools/check-harness-contract.mjs --root . --task-allow FIND-311 --task-allow FIND-405` → `harness contract holds (16 checks)`; sin allowlist falla `task-tree` por `FIND-311.md`/`FIND-405.md` de OTROS carriles (mi `FIND-394.md` no aparece en violaciones)
  - `node scripts/docs/check-links.mjs` → exit 0 · `node scripts/docs/check-docs.mjs` → GATING all clear, exit 0
  - `node scripts/docs/gen-index.mjs --check` → exit 1 por drift PREEXISTENTE (9 docs sin commitear de otros carriles: `2026-12-11-auditoria-completa-9-agentes.md` y task files archivados); `llms.txt` está en PROHIBIDOS para este carril → NOTICED BUT NOT TOUCHING
  - `pwsh scripts/validate-docs-coverage.ps1` → exit 1 por gaps PREEXISTENTES ajenos (`src/config.rs` 4/92, `src/error.rs` 1/42, skills mirror FIND-83); nada de `BENCHMARKS.md`
  - `campaign_verify_cmd` → `exitCode: -1` (WIP bug conocido); verificado por shell
  - `dev-tools/verify_changed.ps1` → `fmt ok`, `check ok`, `clippy FAIL` por un cambio EN VUELO de OTRO carril (`FIND-937`: `get_many_where` con 2 args en `src/sdk/search/lexical.rs:344` vs la firma de 3 en `src/storage/engine/get.rs:703`); nada de este carril (diff docs-only)

## Dependencias
- Task 10: FIND-665 (wave 2) — baseline de criterion PLACEHOLDER ✅ COMPLETED (cerró BENCHMARKS.md antes de este carril).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente, contexto fresco, sesión `ses_d7fa3ec55ffejUVJPWsMvm8bLh`)
- **Independencia de modelo (AGENTS.md §fallback, regla 4):** el pin del revisor falló por cuota (`Free usage limit reached`) y se relanzó UNA vez con el modelo de la sesión (`opencode-go/subq-savant-1.4-free`) → el veredicto se marca **review no independiente a nivel modelo**: para el juez hace falta una segunda revisión con modelo distinto o revisión humana. El contexto SÍ es distinto (sesión nueva, sin el razonamiento del autor).
- **Premisa (H-07):** ✅ confirmada por el revisor, re-ejecutada: `rg -n "cargo bench" .github/workflows/ci-rust.yml` → sin matches (0 hits) · `rg -n "canonical_p99" .github/workflows/nightly.yml` → `448:` compile-gate, `633:` run medido.
- **Enfoque:** ✅ correcto. La opción 1 no es acotable bajo el presupuesto de PR por construcción (`canonical_p99.rs:140` corre antes de cualquier filtro de criterion) y no tendría comparador; la opción 2 está documentada con evidencia verificada cita por cita y techo declarado, sin tocar YAML.
- **Cómo se probó:** el revisor re-verificó las salidas reclamadas (`yaml.safe_load` → `jobs: 16`, `actionlint` → 0, `Select-String FIND-394` → 1, `check-links` → 0, `check-docs` → GATING all clear, harness con allowlist → 16 checks) y confirmó que no hay salidas inventadas.
- **Hallazgos aplicados (sugerencias no bloqueantes):** (1) rango de cita del 9,9 % corregido a `BENCHMARKS.md:577-590`; (2) redacción del argumento de costo: "Cost eats the PR budget for no PR signal" + piso ~3 min en dev y más en runner de CI (el argumento decisivo sigue siendo la ausencia de comparador); (3) línea del Step 1 corregida a `:529-533`.
- **Hallazgos no bloqueantes dejados como deuda ajena:** `BENCHMARKS.md:513,519-523,534` aún dicen `cargo bench --no-run` mientras `verify.ps1:736` usa `cargo check --benches` (inconsistencia pre-existente, no introducida por este cambio; fuera de scope).
- **Veredicto:** ✅ approve (con la salvedad de independencia de modelo arriba)

## Notas
- Se elige la opción 2 (declarar) con la evidencia del Paso 0, no por pereza: la opción 1 no es acotable bajo el Fast Gate por construcción (`:140` corre antes de cualquier filtro de criterion) y no tendría comparador válido en PR.
- No se toca `nightly.yml`: su comentario `:409-411` ya declara el compile-gate, y no editarlo mantiene intacta la Medición (`:448`/`:633`) y el blast radius en un solo archivo.
- Techo declarado: la señal fina de regresión sigue siendo diaria e informativa; un PR que degrade p99 solo se ve tras el nightly (o por el issue de regresión), no en el PR.
