---
title: "FIND-665: benchmark baseline is a PLACEHOLDER seed - guard + real capture"
kind: task
status: completed
description: "criterion_baseline.json was a never-measured PLACEHOLDER seed whose labels match current bench IDs, so compare fabricated verdicts and a fabricated has_regression blocked baseline promotion. Fix: bench_regression.py treats a PLACEHOLDER or other-host baseline as empty (notice, baseline_ignored, optional --fail-on-placeholder) and records metadata.host; baseline re-captured from real runs."
---

# FIND-665: `benchmarks/criterion_baseline.json` sigue en PLACEHOLDER y omite benches

## Metadata
- **Plan file:** docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md (Task 10, wave 2)
- **Fuente:** Backlog fila FIND-665 (lote `/pipeline plan`, 2026-12-16)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** CI/CD (Python script + baseline JSON)
- **Turns estimados:** 15-30
- **Medición:** `python -c "import json;print(len(json.load(open('benchmarks/criterion_baseline.json'))['benchmarks']))"` → 9; `(Get-ChildItem benches -Filter *.rs).Count` → **27** (la fila del plan dice 28: NO reproduce, verificado también en HEAD con `git ls-tree --name-only HEAD:benches`; 29 recursivo incluyendo `common/mod.rs` y `common/gen_dataset.rs`); 15 programas únicos de bench corren en CI (13 en `certification.yml` light + `high_density` + `param_sweep` en `nightly.yml`) → **11 sin baseline** (no 10; `ingestion_concurrent` falta en la fila)
- **Creado:** 2026-12-16T00:00
- **last-synced:** 2026-12-16T19:20
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `scripts/bench_regression.py` ← `.github/workflows/certification.yml:1060-1168` (`analyze`), `.github/workflows/nightly.yml:643-696` (`bench-informational`); `benchmarks/criterion_baseline.json` ← `dev-tools/gen_metrics_dashboard.py:137,256` (solo cuenta labels) |
| Callees | `target/criterion/**/estimates.json` (extract), `benchmarks/criterion_baseline.json` (BASELINE_PATH fijo, sin flag) |
| Implicaciones | El formato JSON del baseline no cambia (`benchmarks` intacto; metadata gana `host`). `compare` cambia semántica en dos casos (placeholder, otro host): antes comparaba, ahora reporta `new_benchmarks`. Ningún workflow cambia. `gen_metrics_dashboard.py` solo lee `benchmarks`. |

Riesgos declarados (del plan): baseline de otro host no comparable (spread 7-9 % misma rama, 16-42 % vector/híbridas); baseline de `main` no comparable con `develop` (GloVe-100d vs 1536d, FIND-720); banda 10 % oculta regresiones de 8 %; la promoción pushea a `main` (CI schedule ya lo hace).

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `scripts/bench_regression.py` (329 L), `benchmarks/criterion_baseline.json` (65 L), `benches/common/mod.rs:1-100`, `benches/hnsw_pure.rs:1-90`, `benches/high_density.rs:1-130`, `benches/stress_test.rs:1-64`, `benches/hybrid_queries.rs:1-60`, `.opencode/rules/release-ci.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/clean-code-clean-architecture.md` Apéndice V
- **Referencias hacia dentro (imports/dependencias):** `argparse`, `json`, `os`, `re`, `sys`, `pathlib` (stdlib); `dev-tools/gen_metrics_dashboard.py:137` lee el baseline; los workflows lo invocan por CLI (`extract`, `compare`, `update-baseline`).
- **Referencias entrantes (grep por nombre):** `rg -n "bench_regression" --glob '!target' --glob '!*.md' .` → `benches/param_sweep.rs:11` (comentario), `benches/acorn_filtered_search.rs:8` (comentario), `scripts/bench_regression.py`; workflows en `.yml` (2) + `dev-tools/gen_metrics_dashboard.py` (baseline).
- **Veredicto impacto:** bajo. El script es un CLI de CI sin API pública; el baseline es data. Se preserva el formato de `benchmarks` y las claves que leen los workflows (`has_regression`, `new_benchmarks`, `stable_count`, `regressions`, `total`, `baseline_commit`, `threshold_pct`).

## Contrato

"El gate rechaza un baseline PLACEHOLDER y hay baseline real capturado por la maquinaria existente": `compare` sobre un baseline PLACEHOLDER → `has_regression: false` y 0 regresiones (todos `new_benchmarks`) con `::notice::`; `compare --fail-on-placeholder` sobre el mismo seed → exit 2; `compare` del reporte real contra sí mismo → 0 regresiones; delta sintético +50 % → `has_regression: true`; `benchmarks/criterion_baseline.json` contiene valores medidos (no PLACEHOLDER) con `metadata.host` declarado.

## Spec (SDD)

> Phase 1b: el cambio agrega un flag CLI nuevo (`--fail-on-placeholder`) y una clave nueva de metadata (`host`) → feature-add para efectos de SDD.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo detectar el baseline inventado | A) `"placeholder" in description.lower()` OR `commit == "TBH-02-initial-seed"` (dos señales, heurística declarada) / B) hash del fichero (frágil: cualquier edición lo invalida) | A | ✅ decidido-por-evidencia: `criterion_baseline.json:4,7` (commit y description) |
| 2 | Qué hace el guard por defecto | A) tratar el baseline como vacío (todos los labels → `new_benchmarks`) + `::notice::` / B) abortar siempre | A | ✅ decidido-por-el-plan ("tratar como vacío"); B queda para el flag opcional |
| 3 | Cómo se comporta el flag `--fail-on-placeholder` | A) exit 2 (error de precondición, distinto del 1 de regresión) / B) exit 1 | A | ✅ decidido-por-evidencia: `--fail-on-regression` ya usa 1 (`bench_regression.py:254`) |
| 4 | Comparabilidad por host | A) registrar `metadata.host` en `update-baseline`/`extract` y tratar como vacío si no coincide con el host actual / B) solo documentar el host (no mitiga nada) | A | ✅ decidido-por-evidencia: BENCHMARKS.md §11/§20 y el pre-mortem del plan ("baseline de ruido") |
| 5 | Banda de regresión | A) dejarla en 10 % / B) banda por familia | A | ✅ decidido-por-el-plan ("no cambiar la banda sin medición") |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - El formato de `benchmarks` del baseline (`{mean_ms, median_ms, std_ms, unit}` por label) y las claves del JSON de `compare` que consumen los workflows (`has_regression`, `new_benchmarks`, `stable_count`, `regressions`, `total`, `baseline_commit`, `threshold_pct`).
  - `REGRESSION_THRESHOLD = 10.0` es la única copia del umbral; ningún workflow pasa `--threshold`.
  - `BASELINE_PATH` sigue siendo el path fijo (`benchmarks/criterion_baseline.json`): `nightly.yml:647-658` copia su baseline ahí para el compare.
  - Un baseline real capturado en otro host NUNCA se compara como si fuera de este.
- **Comandos de verificación:** `python scripts/bench_regression.py compare <reporte> --format json` · `python scripts/bench_regression.py compare <seed-placeholder> --fail-on-placeholder` (exit 2) · `pwsh dev-tools/verify.ps1` (sin Rust tocado: `-Skip fmt,check,clippy,audit,deny,nextest,cli-probes,consumo-guard` cubre docs); `python -m ruff check scripts/bench_regression.py` si ruff está disponible.
- **Deuda pendiente:** ninguna. `docs/user/operations/BENCHMARKS.md` §11 se actualizó con el guard y la comparabilidad por host (FIND-394 puede seguir editando esa sección para `canonical_p99` sin conflicto: waves secuenciales).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-665: …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea del plan file (Task 11, FIND-394) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** sin deuda (los cambios son aditivos: guard + metadata + captura real; no se deja ningún shortcut nuevo).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato cumplido + matriz de verificación (self-compare 0 regresiones, +50 % → `has_regression`, PLACEHOLDER → 0/rechazo, host mismatch → new) + `ruff` si disponible |
| **Commit** | Atómico, conventional commit, índice aislado (`dev-tools/git-commit-isolated.ps1`), verificación por contenido |
| **Release** | N/A: no toca Rust ni cambia API de usuario final; `verify.ps1` completo no aplica (bench capture es local, no gate de release). Justificado en Notas. |

## Herramientas necesarias
- Terminal (Python, cargo bench) + `codegraph_codegraph_explore` (blast radius)
- **Skills cargadas (SDP):** `campaign-executor`, `progreso`, `ci-cd-and-automation` (pinned CI/release), `git-workflow-and-versioning` (pinned), `performance-optimization` (pinned performance), `doubt-driven-development`, `incremental-implementation`, `test-driven-development`

## Investigation Notes

- `criterion_baseline.json:7` (description) se declara PLACEHOLDER y manda refrescar en el primer nightly; `:4` commit `TBH-02-initial-seed`. Nunca se refrescó: el único escritor era `certification.yml analyze` → `update-baseline` (`:1163`) y ese job estuvo muerto hasta FIND-716; después, `compare` (`:1068`, `continue-on-error`) no podía fallar el job y `has_regression` solo abre issue (`:1090`) y bloquea la promoción (`:1161`) → auto-candado.
- **7 de 9 labels coinciden con IDs reales** (`hnsw_pure/insert_10k`, `search_10k`, 3 de `hybrid_queries`, `high_density_search/knn_search_768d`; los 2 de `The Memory Abyss` NO podían matchear, ver más abajo) → `compare` compara números reales contra inventados; los benches sin label caen en `new_benchmarks` y no pueden disparar regresión.
- `compare` es `continue-on-error` en los dos call sites (`certification.yml:1068`, `nightly.yml:668`); `has_regression` gatea la promoción del baseline (`certification.yml:1161`).
- `nightly.yml` (FIND-720) tiene su PROPIO baseline branch-scoped en cache; copia `metricas/benchmarks/baseline/criterion_baseline.json` sobre el path fijo antes del compare (`:656-658`). El fichero versionado pertenece a `certification analyze`.
- `CRITERION_HOME` es soportado por criterion 0.8.2 (`~/.cargo/registry/.../criterion-0.8.2/src/lib.rs:146`) → la captura se aísla de `target/criterion/` (que hoy tiene dirs de otras corridas) en `target/criterion-find665/`.
- Datasets presentes en `data/benchmark/` (glove-100, beir-scifact) → `hnsw_pure` y `hybrid_queries` corren; `stress_test` no necesita dataset; `high_density` siembra 1M nodos fuera de CI (250k con `CI=true`) → coste a medir antes de incluirlo.
- `bench_concurrent` usa `main()` propio y no produce `estimates.json` (TBH-10) → no es capturable por `extract`.
- **Doble conteo `base/`+`new/`:** criterion escribe las dos variantes por label; `extract` las cuenta dos veces (`Extracted 14 benchmarks` para 7 labels) y el dict final deja la última leída. En una corrida fresca `base == new` (verificado label por label), pero con corridas sucesivas en el mismo `CRITERION_HOME` podrían diferir → por eso la captura usa un `CRITERION_HOME` nuevo. NOTICED BUT NOT TOUCHING: es semántica preexistente de `extract`, fuera del contrato de esta fila.
- **Labels del seed que nunca podían matchear:** criterion lowercasea los directorios (`the memory abyss/point lookup valido`) mientras el seed decía `The Memory Abyss/Point Lookup Valido` → esos 2 labels del seed siempre caían en `new_benchmarks` aunque "parecieran" cubiertos.
- **Discrepancia del 2026-12-16:** `hnsw_pure/search_10k` se imprime como 172,06 ms en consola pero el `estimates.json` en disco (y por tanto `extract`) dice 156,209 ms. Causa no determinada; el baseline guarda lo que `extract` leyó, que es exactamente lo que el comparador verá en la próxima corrida. Se declara en vez de elegir el número que suena mejor.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — resuelta: `hnsw_pure/insert_10k` medido ~21,8 s en este host (el seed decía 1,85 s: 12x); `high_density` sembra 1M nodos fuera de CI (250k con `CI=true`) y con `CI=true` su `sample_size(3)` del grupo spam viola el `assert!(n >= 10)` de criterion (`benchmark_group.rs:97`) → no capturable fielmente; se excluye y sus labels quedan `new_benchmarks` hasta la promoción programada de CI |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no toca trust boundaries, auth, datos de usuario ni dependencias. Escribe JSON en un path fijo del repo (sin input de usuario en el path); `platform.system()` es info, no credencial. No aplica.
- [x] **PERFORMANCE** — el cambio es O(n) sobre labels (n≤50) en un script de CI; no toca hot paths del motor. El capture ejecuta benches (medición), no los optimiza. No aplica optimización; se registra el baseline.

## Steps

### Step 1: Evidencia RED — el baseline inventado fabrica veredictos
- **Archivos:** ninguno (solo lectura/ejecución)
- **Acción:** correr el `compare` actual contra el baseline PLACEHOLDER con un reporte de valores medidos (o el que produzca el capture del Step 3); transcribir salida: labels coincidentes → `regressions`/`improvements` falsos y `has_regression` posible. Esto prueba el defecto antes de tocar código.
- **Verify:** `python scripts/bench_regression.py compare <reporte-real> --format json` → `has_regression: true` (o regressions/improvements ≠ 0) contra valores que nadie midió.
- **Estado:** ✅ COMPLETED
- **Evidencia (RED, antes del guard):** reporte sintético con los 9 labels del seed, `hnsw_pure/insert_10k` a +50 % → `{"baseline_commit":"TBH-02-initial-seed","regressions":[{"label":"hnsw_pure/insert_10k","prev_ms":1850.0,"current_ms":2775.0,"change_pct":50.0,"severity":"critical"}],"stable_count":8,"total":9,"has_regression":true}` — un veredicto `critical` fabricado contra números que nunca se midieron.
- **Evidencia (RED con datos REALES, script de HEAD en un árbol temporal):** contra el reporte medido del Step 3 → `regressions: 5` todas `critical`, hasta `+37092.69 %` en `hnsw_pure/search_10k` (0,42 ms inventado vs 156,209 ms medido), `has_regression: true`. Es el veredicto que el seed fabricaba y que bloqueaba la promoción.

### Step 2: Guard en `scripts/bench_regression.py` (placeholder + host + flag)
- **Archivos:** `scripts/bench_regression.py`
- **Acción:** `host_id()` (platform.system + machine); `placeholder_reason(metadata)` (description contiene "placeholder" case-insensitive OR commit `TBH-02-initial-seed`); `host_mismatch(metadata)`; en `compare_command`: si placeholder u host distinto → baseline vacío + `::notice::` + `baseline_ignored` en el JSON; `--fail-on-placeholder` → exit 2 ante placeholder. `extract`/`update-baseline` registran `host` en metadata (update-baseline hereda el del reporte o lo computa).
- **Verify:** `python -m py_compile scripts/bench_regression.py` + `python scripts/bench_regression.py compare --help` muestra el flag.
- **Estado:** ✅ COMPLETED
- **Evidencia (GREEN):** mismo reporte sintético → `::notice::Ignoring baseline … PLACEHOLDER …`, `regressions: []`, `new_benchmarks: 9`, `has_regression: false`, `baseline_ignored` en el JSON; con `--fail-on-placeholder` → `::error::…` + `EXIT=2`. `py_compile` OK. `ruff check` → 4 hallazgos, los 4 preexistentes (ver Notas).

### Step 3: Captura real con la maquinaria existente
- **Archivos:** `benchmarks/criterion_baseline.json` (vía `update-baseline`, nunca a mano)
- **Acción:** `$env:CRITERION_HOME="target/criterion-find665"` → `cargo bench -p vantadb --bench hnsw_pure --bench hybrid_queries --bench stress_test` → `python scripts/bench_regression.py extract --criterion-root target/criterion-find665 --output metricas/benchmarks/benchmark_report_find665.json --commit 86a24f717` → `update-baseline` del mismo reporte.
- **Verify:** `python -c "import json;b=json.load(open('benchmarks/criterion_baseline.json'));print(len(b['benchmarks']), b['metadata'])"` → 7 labels, `host: Windows-AMD64`, sin PLACEHOLDER.
- **Estado:** ✅ COMPLETED
- **Evidencia (medido, Windows 11 / i5-1235U / 31,8 GB):** `hnsw_pure/insert_10k` 21.787,5 ms (seed: 1.850) · `hnsw_pure/search_10k` 156,209 ms (seed: 0,42) · `hybrid_queries/memory text-only bm25 filtered` 12,821 ms (seed: 1,8) · `hybrid_queries/memory vector-only filtered` 31,294 ms (seed: 0,95) · `hybrid_queries/memory hybrid rrf filtered` 137,506 ms (seed: 2,6) · `the memory abyss/point lookup valido` 1,566 µs (seed: 50 µs) · `the memory abyss/point lookup spurious (bloom filter reject)` 0,640 µs (seed: 3,5 µs). Los 7 labels tienen valores medidos; `high_density` no se capturó (ver Incógnitas).

### Step 4: Matriz de verificación del contrato
- **Archivos:** ninguno (temporales en `%TEMP%`)
- **Acción:** (a) compare del reporte contra sí mismo → 0 regresiones; (b) copia sintética +50 % en un label → `has_regression: true`; (c) seed PLACEHOLDER → 0 regresiones + notice; (d) seed PLACEHOLDER + `--fail-on-placeholder` → exit 2; (e) baseline con `host` distinto → todos `new_benchmarks`. Restaurar el baseline real al final.
- **Verify:** salidas transcritas en el task file.
- **Estado:** ✅ COMPLETED
- **Evidencia:** (a) `regressions: [] · stable_count: 7 · has_regression: false` · (b) `regressions: [hnsw_pure/search_10k 156.209 → 234.314, +50 %, critical] · has_regression: true · EXIT=1` (con `--fail-on-regression`) · (c) `regressions: [] · new_benchmarks: 7 · has_regression: false · baseline_ignored: "PLACEHOLDER baseline …"` · (d) `::error::--fail-on-placeholder …` `EXIT=2` · (e) `regressions: [] · new_benchmarks: 7 · baseline_ignored: "baseline captured on 'Linux-x86_64', this host is 'Windows-AMD64'"` · (f) baseline legacy SIN `host` → compara normal: `7 stable / 7`, `ignored: None` · (g) `update-baseline` de un reporte sin `metadata.host` → escribe `host: Windows-AMD64` (fallback). Baseline real restaurado (7 labels, host Windows-AMD64, sin PLACEHOLDER).

### Step 5: Cierre documental + commit
- **Archivos:** `docs/dev/tasks/FIND-665.md`, `docs/dev/avance/activo/ci-cd.md`, `docs/user/operations/BENCHMARKS.md`, `benchmarks/criterion_baseline.json`, `scripts/bench_regression.py`
- **Acción:** actualizar avance (dominio ci-cd) y BENCHMARKS.md §11, DoD y commit con `dev-tools/git-commit-isolated.ps1 -Paths <rutas> -ExpectPresent`. El plan file lo actualiza el server (`campaign_update_task_state`), no a mano.
- **Verify:** `git log -1 --stat` muestra solo los archivos de la tarea; `node scripts/docs/check-docs.mjs` + `check-links.mjs` verdes; `scripts/validate-docs-coverage.ps1` sigue rojo por gaps AJENOS de `src/**`/skills (declarado en Notas).
- **Estado:** ✅ COMPLETED
- **Cierre:** review P2-01 `approve` (ver §Review); commit local en este mismo cierre.

## Dependencias
- Ninguna tarea previa: wave 2, sin prerequisito. `FIND-664` ya resuelto (no blocker).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (agente distinto; tier Fast: paths `scripts/**`, `benchmarks/**`, `docs/**` no matchean la lista Adversarial). Sesión de review `ses_d7fcc841effeRgsMJMiy9fXJ3P`, distinta de la del implementador (`ses_d7fec0585ffet3tOrca38l8o9B`).
- **Fallback de modelo declarado:** el pin del revisor falló por cuota ("Free usage limit reached") → se relanzó UNA vez con el modelo de esta sesión (`opencode-go/subq-savant-1.4-free`, AGENTS.md §"Fallback de modelo"). Consecuencia declarada: el contexto es fresco (P2-01 de contexto ✅) pero el modelo es el mismo → veredicto **no independiente por modelo**; el orquestador/owner debe pedir una segunda revisión con modelo distinto o revisión humana antes de cerrar del todo.
- **Premisa (H-07):** **confirmada en sustancia** con una sub-medición refutada. Confirmado por el revisor: el seed era PLACEHOLDER (9 labels, `TBH-02-initial-seed`) y el script viejo contra el reporte real fabricaba 5 regresiones `critical` (máx +37.092,69 % en `hnsw_pure/search_10k`, `has_regression: true`); 15 programas únicos en CI; `compare` `continue-on-error` (`certification.yml:1068`, `nightly.yml:668`); `has_regression` gatea la promoción (`:1161`). Refutado: `(Get-ChildItem benches -Filter *.rs).Count` → **27**, no 28 (la fila del plan no reproduce; corregido en Metadata).
- **Enfoque:** aprobado. Tratar el baseline no comparable como vacío es lo correcto porque `compare` es `continue-on-error` (abortar no cambiaría nada y perdería el JSON de comparación); el host scoping está justificado por el Risk Register, §11/§20 y el pre-mortem; las heurísticas de PLACEHOLDER (dos señales independientes) son sound en los dos sentidos.
- **Cómo se probó:** el revisor re-ejecutó la matriz completa por su cuenta en una copia temporal (self-compare, +50 %, +50 % con `--fail-on-regression`, seed PLACEHOLDER, seed + `--fail-on-placeholder`, host ajeno, host ajeno + flag, legacy sin host, señales de placeholder por separado, sin baseline) y reprodujo el baseline **byte a byte** desde `target/criterion-find665` con `extract` + `update-baseline`. Contrato: **passed**.
- **Checklist anti-hábitos tóxicos:** no se inventaron salidas (todo lo transcrito se ejecutó y el revisor lo reprodujo) · no se saltó clarificación (Gate D evaluado: spec con decisiones resueltas por evidencia) · no se declaró done sin verificar (matriz + re-ejecución) · no se ignoraron fallos (`validate-docs-coverage` rojo ajeno, ruff preexistente, `campaign_verify_cmd` -1: los tres declarados) · no hubo búsqueda única (codegraph + codebase-memory + grep) · supuestos propios citados como tales (la discrepancia 172/156 ms se declara sin causa) · sin reintentos en bucle · cada step conectado al contrato · sin degradar chequeos de errores · paradas explícitas · SDP cubierto con 8 skills.
- **Veredicto:** ✅ **approve** (0 H). M1 documentado en BENCHMARKS.md §11 y Notas; L1-L3 corregidos; L4-L10/O1 aceptados como trade-offs/nits declarados.

## Notas
- El `host` es identidad gruesa (OS + arch): no distingue dos runners del mismo OS ni dos máquinas del mismo OS. La banda de 10 % sigue siendo una simplificación declarada (`REGRESSION_THRESHOLD` comentario) y no se toca.
- Release N/A: no hay cambio de API pública del producto ni artefacto publicado; el "gate" es el verify del contrato.
- **`ruff check scripts/bench_regression.py`** → 4 hallazgos, los 4 **preexistentes** y ajenos al cambio: `F401 re` sin usar, 2× `UP032` (`.format` en el markdown), `UP017` (`timezone.utc`). NOTICED BUT NOT TOUCHING (scope discipline; no hay gate de ruff para `scripts/`).
- **`high_density` fuera de la captura:** fuera de CI siembra 1M nodos (250k con `CI=true`) y con `CI=true` el grupo spam pide `sample_size(3)`, que viola `assert!(n >= 10)` de criterion (`benchmark_group.rs:97`) → el bench de CI no puede producir ese label. Medido: `hnsw_pure/insert_10k` ya cuesta 21,8 s por iteración en este host; 250k nodos 768d no entran en el appetite. Sus 2 labels del seed quedan como `new_benchmarks` hasta la promoción programada de `analyze`.
- **`validate-docs-coverage.ps1` → exit 1 por rojo AJENO:** el output nombra gaps de `src/error.rs`/`src/config.rs` etc. en `EMBEDDED_SDK.md` y drift del espejo de skills, ninguno de esta tarea (no toco `src/` ni skills). No se silencia ni se arregla acá.
- **`campaign_verify_cmd` devuelve exitCode -1** (sin stdout/stderr) en esta sesión, como anticipó el orquestador → verificación por shell (matriz del Step 4 transcrita) y `py_compile`.
- **WIP del server:** `campaign_update_task_state(in-progress)` fue rechazado por `WIP=3` con 5 tareas "en progreso" que incluyen task files archivados en `tasks/complete/` (bug conocido) → no se pudo reclamar; el orquestador asignó la tarea y el único carril sobre esta zona es este.
- **M1 del review (Medium, documentado):** el `std/mean` del capture va de 8,1 % a 23,7 %; 5 de 7 labels superan la banda de 10 % (`hnsw_pure/search_10k` 23,72 %, vector-only 20,33 %, rrf 16,98 %, bm25 16,25 %, abyss válido 11,72 %; insert 3,49 %, bloom reject 8,08 %) y `search_10k` tiene mean 156,2 < median 167,5. Es una propiedad del instrumento, no del guard: en este host esos labels pueden reportar su propio ruido como `warning`/`critical` y un `has_regression` de ellos bloquea la promoción. Documentado en `BENCHMARKS.md` §11; banda por familia o labels informativos = decisión del owner (Q5/`BENCH-BAND`), fuera de esta fila.
- **Trade-offs/nits aceptados del review (L4-L10, O1):** no se valida el `host` del REPORTE (solo el del baseline; los reportes no viajan entre hosts en ningún flujo real) · un baseline sin `host` sigue siendo legacy por compat · `::notice::` en stdout convive con `--format json` sin `--output` (los workflows usan `--output`) · `--fail-on-placeholder` sale antes de escribir `--output` · exit 2 se solapa con el de argparse · CRLF del writer en Windows (git normaliza) · el flag solo mira placeholder, no host · `baseline_ignored` no se muestra en el step summary (exigiría tocar `certification.yml`, fuera de alcance).
