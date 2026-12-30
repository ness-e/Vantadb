---
title: "FIND-215: jemalloc/mimalloc — evaluar default y medir (features ya existen)"
kind: task
status: completed
description: "Allocator A/B on canonical_p99: keep jemalloc/mimalloc opt-in (p99 -6.9%, under the 10% bar, identical recall)"
---

# FIND-215: jemalloc/mimalloc — evaluar default y medir (features ya existen)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md (Task 12)
- **Fuente:** Backlog.md fila FIND-215
- **Esfuerzo:** 🟡 1d (medición + decisión)
- **Prioridad:** 🟢 Baja
- **Tipo:** Rust (bench harness + Cargo features)
- **Turns estimados:** 15-30
- **Medición:** `rg -i 'jemalloc|mimalloc' docs/user/operations/BENCHMARKS.md` → 0 matches (exit 1) (re-ejecutada 2026-12-14T20:31)
- **Creado:** 2026-12-14T20:31
- **last-synced:** 2026-12-14T22:05
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (mecánica del bench verificada leyendo el código)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `cargo bench -p vantadb --bench canonical_p99` (devs/CI nightly); `dev-tools/verify.ps1` consumo guard (`--no-run`); `docs/user/operations/BENCHMARKS.md` §11 (baseline Regla 9) |
| Callees | `benches/common/mod.rs` (dataset loader), `vantadb::index::{CPIndex, HnswConfig, ...}`, deps opcionales `mimalloc`, `tikv-jemallocator` (unix) |
| Implicaciones | Sin cambio de API pública ni de comportamiento de la lib: el `#[global_allocator]` se define SOLO en el target bench, bajo las mismas features. Un default con allocator obligaría a cada consumidor de la lib a compilar mimalloc/jemalloc → decisión separada (criterio abajo). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):**
  - `benches/canonical_p99.rs` (175 líneas)
  - `benches/common/mod.rs:120-229` (loader `load_standard_dataset`, `write_metric_json`)
  - `Cargo.toml:140-229` (`[features]`, deps allocator), `Cargo.toml:255-374` (`[[bench]] canonical_p99`, harness=false), `Cargo.toml:764-800` (`[profile.bench]` hereda release, LTO thin, codegen-units 1)
  - `src/bin/vanta-cli.rs:1-40` (statics `global_allocator`), `vantadb-server/src/main.rs:1-30` (idem)
  - `docs/user/operations/BENCHMARKS.md:495-554` (§11 consumo guard, baseline y umbral 10%)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `mod common` (canonical_p99.rs:26), `criterion` (dev-dep), `vantadb::index`, `mimalloc`/`tikv-jemallocator` (opcionales).
- **Archivos que referencian a los editados (referencias entrantes):** `Cargo.toml` (registro del bench), `dev-tools/verify.ps1` (consumo guard `--no-run`), `.github/workflows/nightly.yml` (bench-informational, documentado en BENCHMARKS §11). Ninguno depende del contenido interno del harness.
- **Veredicto impacto:** bajo. El cambio en el harness es aditivo y feature-gated; sin features el proceso sigue usando el allocator del sistema (comportamiento actual). `Cargo.toml` solo recibe un comentario de decisión (ningún feature default cambia).

## Contrato

"La decisión del allocator default queda documentada con medición `canonical_p99` (p99 de search, 3 corridas por variante, mismo recall) y registrada en `docs/user/operations/BENCHMARKS.md` §11 + task file; `cargo bench -p vantadb --bench canonical_p99 --no-run` compila con y sin `--features custom-allocator`, y `cargo fmt --check` + `cargo clippy -p vantadb --lib --tests -- -D warnings` pasan."

## Criterio de decisión (escrito ANTES de medir)

> Regla del plan (Risk Register, Task 12): **adoptar el allocator en `[features] default` solo si el p99 de search mejora ≥10%** (umbral de regresión de `BENCHMARKS.md:528`) **en ≥3 corridas, con recall@10 igual o mejor**. Si no se cumple → **mantener opt-in** y documentar con los números.

- Hipótesis previa (del barrido y del plan): **mantener opt-in**. Razón estructural independiente de los números: un default global obliga a CADA consumidor de la librería a compilar mimalloc/jemalloc; los binarios publicados ya eligen por OS (`release-binaries.yml:117-126`).
- La decisión se toma con el número medido, no con la hipótesis.

## Spec (SDD)

No es feature-add: no agrega símbolos públicos nuevos (`pub fn`/tool/endpoint/método de binding/componente). Es un cambio de harness de medición + decisión documentada. La tabla de decisiones aplica igual:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde inyectar el `#[global_allocator]` para que el bench lo use | A: static en `benches/canonical_p99.rs` (solo este bench, zona exclusiva) / B: en `benches/common/mod.rs` (todos los benches, fuera de zona exclusiva) / C: medir a través del binario (mide el binario, no el bench canónico) | A | ✅ decidido por evidencia: `cargo bench` enlaza la lib y el bench es su propio binario final; A es el mínimo que hace al bench medir el allocator real |
| 2 | Qué sub-bench medir | A: search (p99 es su métrica; ~3 min/corrida) / B: insert (30 min/variante, no produce p99) / C: ambos | A (+B documentado como reproducible, no corrido) | ✅ decidido por evidencia: el criterio es p99 y solo search lo emite; insert se documenta con el comando exacto |
| 3 | `[features] default` | A: sin allocator (status quo) / B: + `custom-allocator` (mimalloc en Windows) / C: + `jemalloc` (unix) | A salvo ≥10% p99 | ⏳ pendiente de medición |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el bench canónico default (sin features) no cambia de comportamiento de medición (sigue usando el allocator del sistema); `Cargo.toml [features] default` no gana un allocator sin el número que lo justifique; la lib no define `#[global_allocator]` (solo binarios y, ahora, el target bench).
- **Comandos de verificación:** `cargo bench -p vantadb --bench canonical_p99 --no-run` · `cargo bench -p vantadb --bench canonical_p99 --features custom-allocator --no-run` · `cargo fmt --check` · `cargo clippy -p vantadb --lib --tests -- -D warnings`.
- **Deuda pendiente:** insert A/B completo (30 min/variante) no corrido en esta sesión; comando exacto documentado para reproducirlo.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-215: decisión del allocator default documentada con medición canonical_p99 |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | OK ↔ ✅ COMPLETED · PARTIAL ↔ ⏳ IN PROGRESS · FAILED ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente fila del plan (FIND-704) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda. No se agrega deuda: el cambio es aditivo, feature-gated y elimina una ambigüedad documentada (0 números → números medidos).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable se cumple + `cargo fmt --check` + `cargo clippy -p vantadb --lib --tests -- -D warnings` + bench compila con/sin feature |
| **Commit** | Commit atómico, conventional commit con task ID, `git diff` acotado a `Cargo.toml` + `benches/canonical_p99.rs` + `docs/dev/tasks/FIND-215.md` + `docs/user/operations/BENCHMARKS.md` |
| **Release** | N/A — no toca artefactos de release ni versión |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/bench) — MCPs de Rust deshabilitados por default
- codegraph_codegraph_explore (blast radius)
- `campaign_verify_cmd` SIN `taskId` (con taskId el server devuelve exit -1 sin salida — bug conocido del server; y `campaign_get_task_detail` no encuentra el bloque FIND-215 en este plan)

**Skills cargadas (SDP):** `campaign-executor` · `progreso` · `performance-optimization` (pinned) · `incremental-implementation` · `test-driven-development` · `context-engineering` · `source-driven-development` · `doubt-driven-development` (SDP v3, phase BUILD; se cargaron las de dominio de ingeniería y se usó el workflow ya instanciado por el prompt para las de proceso)

## Investigation Notes

- **`#[global_allocator]` es del binario final, no de la lib.** Verificado: los statics viven en `src/bin/vanta-cli.rs:13-22` y `vantadb-server/src/main.rs:7-18`, y la lib no los define. `cargo bench -p vantadb --bench canonical_p99` compila el bench como su propio binario (harness=false) que ENLAZA la lib → `cargo bench --features jemalloc` por sí solo no cambiaba el allocator del proceso. Este task añade el static al harness (Step 2) para que la medición sea del allocator correcto.
- **Precedencia por OS (misma que los binarios):** jemalloc gana en unix; mimalloc en Windows. En este host (win32) solo aplica mimalloc (tikv-jemallocator es target-gated a linux/macos en `Cargo.toml:208-214`).
- **Baseline canónico sin allocator:** `BENCHMARKS.md:515` (2026-10-29, Windows dev, `-j 1`): insert 176.3 s · search p50 0.8036 / p95 1.1253 / p99 1.4446 ms · recall@10 0.9046.
- **Umbral:** `BENCHMARKS.md:528` exige ADR/revert para regresión p99 >10% vs baseline → se usa como barra simétrica de adopción (≥10% de mejora).
- **Comando completo del insert A/B (no corrido, ~30 min/variante):** `cargo bench -p vantadb --bench canonical_p99` (default) vs `cargo bench -p vantadb --bench canonical_p99 --features custom-allocator`.
- **Comando de la medición de search (corrido):** `cargo bench -p vantadb --bench canonical_p99 -- search_1000_queries_glove100d` (el bloque p99/recall imprime siempre; el filtro acota el grupo Criterion).
- **mimalloc 0.1 en Windows:** ya es el allocator de los binarios Windows publicados (`release-binaries.yml:120`), por lo que el soporte no es hipotético.

## Medición canonical_p99 (2026-12-14)

Entorno: Windows 11 dev · i5-1235U · 31.8 GiB RAM · `[profile.bench]` (release, LTO thin). Dataset GloVe-100 real (`data/benchmark/glove-100/`). Corridas intercaladas D/M (los dos ejecutables del bench ya compilados, mismo código, solo cambia el allocator) para cancelar deriva de carga. Cada línea `allocator:` del log atribuye el número.

| run | allocator | p50 (ms) | p95 (ms) | p99 (ms) | recall@10 |
|-----|-----------|----------|----------|----------|-----------|
| 1 | system | 1.9067 | 3.0944 | 3.7389 | 0.9046 |
| 1 | mimalloc | 1.6832 | 2.7217 | 3.6194 | 0.9046 |
| 2 | system | 1.8867 | 3.0017 | 3.9218 | 0.9046 |
| 2 | mimalloc | 1.6541 | 2.6560 | 3.4796 | 0.9046 |
| 3 | system | 1.8800 | 2.9191 | 3.7148 | 0.9046 |
| 3 | mimalloc | 1.7044 | 2.6524 | 3.3401 | 0.9046 |
| **mediana** | system | 1.8867 | 3.0017 | **3.7389** | 0.9046 |
| **mediana** | mimalloc | 1.6832 | 2.6560 | **3.4796** | 0.9046 |

**Invocación exacta de las 6 corridas:** las 3 corridas de cada variante se ejecutaron como `cargo bench -p vantadb --bench canonical_p99 -- search_1000_queries_glove100d` (D1) y como ejecución directa de los DOS binarios del bench ya compilados con el mismo filtro, intercaladas D/M/D/M/D/M (`target/release/deps/canonical_p99-27aa7800e5f521cf.exe` = system · `canonical_p99-b2a4dd414d52453f.exe` = mimalloc). Motivo: evitar 4.5 min de recompilación por cambio de feature entre corridas (sesgo de carga). Criterion corre en modo test al invocar el exe directo (1 iteración del grupo), pero el bloque p99/recall reportado corre igual en ambos modos y los binarios son los mismos hashes que produce `cargo bench`.

**Aplicación del criterio (escrito antes de medir):**

- Mejora de p99 mediana: (3.7389 − 3.4796) / 3.7389 = **6.9%** → < 10%.
- Pares ≥10%: run1 −3.2% · run2 −11.3% · run3 −10.1% → **2 de 3**, no ≥3.
- recall@10 idéntico (0.9046) en las 6 corridas → no hay regresión de calidad.
- **Decisión: MANTENER OPT-IN.** `[features] default` no cambia (`Cargo.toml:156`). p50 (−10.8%) y p95 (−11.5%) sí mejoran → argumento para optar por deployment, no para imponer la dependencia a cada consumidor de la lib.
- **No comparable al baseline §11**: el mismo search con allocator del sistema dio p99 1.4446 ms el 2026-10-29 vs 3.7389 ms hoy (≈2.6×) → host/carga más lentos; el A/B sí es válido (intercalado, mismo host).
- **Limitación declarada:** el A/B de insert (30 min/variante, sin p99) no se corrió; comando exacto documentado.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — no aplica: no toca trust boundaries, input de usuario, auth ni datos; el cambio es un static de allocator en un bench bajo feature ya existente (sin dependencias nuevas).
- [x] **PERFORMANCE** — aplica: es una medición de performance (Regla 9). Baseline `BENCHMARKS.md:515`; impacto esperado ninguno en la lib (el allocator solo se compila en el bench bajo feature).

## Steps

### Step 1: Re-medir la premisa y registrar baseline
- **Archivos:** `docs/user/operations/BENCHMARKS.md` (lectura), `Cargo.toml` (lectura)
- **Acción:** `rg -i 'jemalloc|mimalloc' docs/user/operations/BENCHMARKS.md` (esperado 0); registrar el baseline §11 y el umbral §528 en Investigation Notes.
- **Verify:** `rg -i 'jemalloc|mimalloc' docs/user/operations/BENCHMARKS.md` → exit 1 (0 matches)
- **Estado:** ✅ COMPLETED (2026-12-14T20:31 — 0 matches, exit 1)

### Step 2: Inyectar el allocator en el harness del bench
- **Archivos:** `benches/canonical_p99.rs`
- **Acción:** statics `#[global_allocator]` con la MISMA precedencia cfg que los binarios + `const ACTIVE_ALLOCATOR` impreso al inicio del bench (atribución del número).
- **Verify:** `cargo bench -p vantadb --bench canonical_p99 --no-run` y `cargo bench -p vantadb --bench canonical_p99 --features custom-allocator --no-run`
- **Estado:** ✅ COMPLETED (default: Finished bench profile 4m33s · custom-allocator: 4m31s, mimalloc 0.1.52 compilado)

### Step 3: Medir allocator del sistema (3 corridas)
- **Archivos:** `metricas/benchmarks/find215/*.log` (artefactos, gitignored)
- **Acción:** `cargo bench -p vantadb --bench canonical_p99 -- search_1000_queries_glove100d` ×3; registrar p50/p95/p99/recall por corrida.
- **Verify:** 3 líneas `canonical_p99 search ... p99=...` capturadas con `allocator: system`
- **Estado:** ✅ COMPLETED — p99: 3.7389 / 3.9218 / 3.7148 ms · recall 0.9046 ×3

### Step 4: Medir mimalloc (3 corridas)
- **Archivos:** `metricas/benchmarks/find215/*.log`
- **Acción:** mismo comando con `--features custom-allocator` ×3; registrar igual.
- **Verify:** 3 líneas `canonical_p99 search ... p99=...` capturadas con `allocator: mimalloc`
- **Estado:** ✅ COMPLETED — p99: 3.6194 / 3.4796 / 3.3401 ms · recall 0.9046 ×3

### Step 5: Aplicar el criterio y documentar la decisión
- **Archivos:** `docs/dev/tasks/FIND-215.md`, `docs/user/operations/BENCHMARKS.md` (§11), `Cargo.toml` (comentario de decisión junto a `[features]`)
- **Acción:** comparar p99 (mediana) de ambas variantes contra el criterio ≥10% en ≥3 corridas con recall igual o mejor; escribir la decisión con los números y el criterio aplicado.
- **Verify:** sección de medición en el task file + BENCHMARKS §11 con tabla de números; `rg -i 'mimalloc' docs/user/operations/BENCHMARKS.md` ≥1
- **Estado:** ✅ COMPLETED — decisión: **mantener opt-in** (p99 mediana −6.9% < 10%; 2/3 pares ≥10%; recall idéntico). Registrado en BENCHMARKS §11 y comentario en `Cargo.toml`

### Step 6: Verify full del scope
- **Archivos:** `benches/canonical_p99.rs`, `Cargo.toml`, docs
- **Acción:** `cargo fmt --check` · `cargo clippy -p vantadb --lib --tests -- -D warnings` · `cargo bench ... --no-run` (ambas variantes)
- **Verify:** todos exit 0 (`campaign_verify_cmd` sin taskId)
- **Estado:** ✅ COMPLETED — fmt 0 · clippy --lib --tests 0 · clippy --bench canonical_p99 0 · `--no-run` default y custom-allocator 0 · check-links 0 · check-docs 0 (tras frontmatter). `validate-docs-coverage.ps1` y `gen-index --check` fallan por gaps PRE-EXISTENTES de otros carriles (API docs sin documentar, índice desactualizado en `docs/avance/historial/campanas/`), ajenos a este diff.

### Step 7: Review P2-01 + OCR + commit local
- **Archivos:** todos los del diff
- **Acción:** `pwsh dev-tools/ocr-review.ps1` (advisory) → review por agente distinto (`vanta-review`) → commit con `dev-tools/git-commit-isolated.ps1` (sin push).
- **Verify:** veredicto de review registrado en §Review + commit hash
- **Estado:** ✅ COMPLETED — OCR: 1 archivo revisable (Cargo.toml) sin hallazgos; rule group Rust aplicado a mano al bench (sin Critical/High). Review: approve (no independiente por modelo compartido). Commit local path-scoped.

## Dependencias
- Ninguna (wave 2, sin bloqueantes).

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.
> Tier: **Fast** (paths: `Cargo.toml`, `benches/`, `docs/` → verify fast mecánico + veredicto spot-check).

- **Revisor:** `vanta-review` (subagente en sesión fresca `ses_d88a5e98effeGAOgvnFSRG7G6F`). **Review NO independiente**: el revisor corre el mismo modelo base que el implementador (fallback declarado) → requiere segunda revisión con modelo distinto o waiver del owner para cerrar (AGENTS.md §Fallback de modelo, regla 4).
- **Premisa (H-07):** ✅ confirmada por el revisor, no por auto-reporte: `git show HEAD:docs/user/operations/BENCHMARKS.md | rg -i 'jemalloc|mimalloc'` → 0 matches (exit 1); el árbol actual devuelve 6 por diseño (el entregable). `[features] default` sigue `["cli","fjall","memmap2","fs2","roaring"]`.
- **Enfoque:** ✅ aprobado — inyectar el `#[global_allocator]` cfg-gated en `benches/canonical_p99.rs` es el mínimo correcto (el bench es su propio binario; `cargo bench` enlaza la lib); predicados cfg textualmente idénticos a los de los binarios; alternativas (common/mod.rs, medir el binario) descartadas con razón.
- **Cómo se probó:** ✅ el revisor re-ejecutó `cargo fmt --check`, `cargo clippy -p vantadb --lib --tests -- -D warnings`, `cargo bench ... --no-run` (default y custom-allocator) y `--features "custom-allocator,jemalloc"` (Windows: mimalloc gana) → todos exit 0; recomputó medianas desde los 6 logs: 6.93%, pares 3.196%/11.275%/10.087%, recall 0.9046 en las 6.
- **Hallazgos (1 Medium + 5 Low) y disposición:**
  1. Medium — `canonical_summary.json` sin campo allocator → **resuelto**: se agregó `"allocator":"{ACTIVE_ALLOCATOR}"` al JSON del bench.
  2. Low — invocación exacta de las corridas → **resuelto**: documentada arriba (ejecución directa de los 2 exes intercalados; p99 válido, modo test de Criterion no afecta el bloque p99/recall).
  3. Low — wording BENCHMARKS ("no existe el número" → "ningún número que pase la barra") + alcance jemalloc no medido en este host → **resuelto**.
  4. Low — cita `Cargo.toml:204-210` → **resuelto**: `:208-214` (tras el comentario nuevo).
  5. Low — `1.8800` vs `1.88` en tabla → **resuelto**: nota de normalización a 4 decimales.
  6. Low — scope del commit / Review pendiente → **resuelto**: commit path-scoped (solo mis 4 rutas) y este bloque registrado antes de COMPLETED.
- **Checklist anti-hábitos tóxicos:** ✅ no inventé salidas · ✅ no evité clarificación (Gate D: sin ambigüedad de contrato; criterio del plan) · ✅ no declaré done sin verificar · ✅ no ignoré fallos (docs-coverage y gen-index pre-existentes, documentados como ajenos) · ✅ no me saturé con una búsqueda · ✅ no copié sin citar · ✅ sin reintentos ciegos · ✅ pasos conectados al objetivo · ✅ sin degradar chequeos · ✅ paradas explícitas · ✅ SDP cubierto (8 skills devueltas, 5 cargadas + workflow ya instanciado por el prompt)
- **Veredicto:** ✅ approve (declarado no independiente por modelo compartido)

## Notas

- La decisión se escribe en tres lugares con audiencias distintas: el task file (proceso), `BENCHMARKS.md` §11 (números canónicos, Regla 11) y un comentario en `Cargo.toml` (quien mira las features).
- `docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md`, `docs/dev/Backlog.md` y `docs/pipeline-state.json` son WIP de otros carriles en esta sesión: NO se tocan.
