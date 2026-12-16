---
title: "FIND-671: calidad/determinismo ANN subóptimos en tres rutas"
kind: task
status: in-progress
description: "IVF construye determinista (entries ordenadas por id antes del shuffle seeded), warn cuando la métrica de query difiere de la de build en HNSW, y knobs RECALL_M/RECALL_EFC con m=32 medido (recall@10 0.9195 vs 0.8375 de m=16, subset 10k). El partial select lexical se midió y se descartó."
tags: [vantadb, index, ann, determinism]
---

# FIND-671: calidad/determinismo ANN subóptimos en tres rutas

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md](../plans/2026-12-16-backlog-codigo-workspace-4.md) (Task 18, wave 5)
- **Fuente:** plan file task 18 (fila FIND-671) / Backlog
- **Esfuerzo:** 🟡 2-3d (appetite 3d)
- **Prioridad:** 🟡 Media
- **Tipo:** Mixto (Rust core + bench + test de determinismo)
- **Turns estimados:** 15-30
- **Medición:** `rg -n 'm: 16|ef_construction' benches/hnsw_recall_ef.rs` → `:162-172`; `rg -n 'collect_entries' src/index/ivf.rs` → `:72-86`
- **Creado:** 2026-12-16T18:09
- **last-synced:** 2026-12-16T18:09
- **Estado (task status):** ⏳ IN PROGRESS
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 4 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/index/search/{mod,alternate,nearest}.rs` → `search_nearest_with_metric` (3 callers); `src/index/ivf.rs` → `collect_entries` (2 callers: `build`, `build_with_dimension`); `src/sdk/search/{lexical,sparse}.rs` → `select_ranked_candidates` (7 callers); `src/storage/engine/coordinators.rs` → `IndexReader::distance_metric` |
| Callees | `dashmap::DashMap` (iteración), `rand::StdRng` seeded 42 (Forgy/Lloyd), `f32_slice_similarity`, `criterion` (bench) |
| Implicaciones | El sort de IVF cambia la asignación de clústeres (recall ±, formato serializado intacto); el warn no cambia semántica de scoring (la métrica de request ya se honra); los knobs del bench no afectan runtime. Índices persistidos conservan su métrica serializada (`serialize/bytes.rs:412-422`) |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/index/ivf.rs` (1393 L), `src/index/search/nearest.rs` (207 L), `src/index/port_impl.rs` (455 L), `src/index/graph/types.rs` (242 L), `benches/hnsw_recall_ef.rs` (328 L), `benches/common/mod.rs` (230 L)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `src/index/ivf.rs` usa `distance::f32_slice_similarity`, `graph::total_cmp_sim`, `node::{DistanceMetric, FilterBitset, VectorRepresentations}`, `rand::{SliceRandom, SeedableRng}`; `src/index/search/nearest.rs` usa `search::profile::SearchProfile`, `search::pool`, `index::{distance::f32_l2_norm, graph::{CPIndex, NodeSimMin}, IndexType}`
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "search_nearest_with_metric" src/` → `search/mod.rs`, `search/alternate.rs:171`, `search/nearest.rs:28`; `rg -n "collect_entries" src/` → solo `ivf.rs`; `rg -n "IvfIndex::build" src/` → `search/nearest.rs` (lazy build) + tests; `rg -n "hnsw_recall_ef" .github/ docs/ scripts/` → nightly/certification + docs §26
- **Veredicto impacto:** **bajo-medio** — cambio interno de orden determinista en IVF (contrato público intacto), un `tracing::warn!` en el path HNSW (sin cambio de scores) y knobs de entorno en un bench. Nada de wire format, nada de API pública.

## Contrato

"`cargo nextest run -p vantadb --lib -E 'test(ivf) or test(hnsw)'` pasa y el comportamiento específico es: (a) el build de IVF es determinista para un mismo conjunto de nodos sin importar el orden de inserción (test `ivf_build_is_deterministic_across_insert_orders`), (b) una query con `distance_metric` distinta de la de build emite warning y sigue puntuando con la métrica pedida, (c) el bench `hnsw_recall_ef` acepta `RECALL_M`/`RECALL_EFC` y un punto m=32 queda medido (tabla registrada en este task file)."

## Spec

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Exponer la métrica de BUILD donde hoy está fija | A: agregar campo a `Config` (`src/config.rs`) / B: warn si build≠query en `nearest.rs` | B | ✅ decidido-por-evidencia: `src/config.rs` está fuera de la zona exclusiva del carril; `HnswConfig.distance_metric` ya existe (`graph/types.rs:149`) y `IndexPort::distance_metric()` ya lo expone (`port_impl.rs:408`). El warn cubre la aceptación "(o warn si build≠query)" |
| 2 | Dónde ordenar las entries del IVF | A: sort completo en `collect_entries` / B: sort local antes del shuffle | A | ✅ decidido-por-evidencia: `collect_entries` es el único input del k-means; ordenar ahí cubre también `most_frequent_dimension`/`smallest_mismatched_dimension` y es 1 línea (evidencia BENCHMARKS §14:1200-1208) |
| 3 | Knobs del bench | A: `RECALL_M`/`RECALL_EFC` por env / B: editar constantes | A | ✅ decidido-por-evidencia: el bench ya selecciona dataset/escala por env (`RECALL_DATASET`/`RECALL_N`/`RECALL_NQ`), mismo patrón; permite correr m=32 sin tocar código |
| 4 | `select_nth_unstable_by` en `lexical.rs:523` (ex-518) | A: implementarlo / B: no, si el bench no lo justifica | B (salvo que la medición lo justifique) | ✅ decidido-por-evidencia: el bench `sparse_hot_path` mide full-sort vs top-k parcial sobre `MemorySearchHit` (elemento mucho más pesado que `(u128, f32)`); su resultado se registra abajo y decide |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el **input** del k-means es determinista (entries ordenadas por id) → centroides y asignación reproducibles; el orden de resultados del IVF sigue siendo `sort_unstable_by(total_cmp_sim(b.1, a.1))` sin tiebreak por id (gap pre-existente: el determinismo del input hace el output determinista, NO garantiza `node_id asc` en empates); wire format de IVF intacto (serializa config/centroides/listas, no el orden de iteración); scores del path HNSW bajo la métrica de request sin cambio (el warn no altera el scoring); `flat_threshold` sigue gobernando el fallback exacto.
- **Comandos de verificación:** `cargo nextest run -p vantadb --lib -E 'test(ivf) or test(hnsw)'`; `cargo clippy -p vantadb --all-targets -- -D warnings`; `cargo fmt --check`.
- **Deuda pendiente:** ningún carril puede tocar `src/config.rs` para exponer la métrica de build como campo de `Config` — el warn en `search_nearest_with_metric` es el máximo alcance de esta zona (delegar a un carril con `config.rs` si se quiere el campo).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-671: calidad/determinismo ANN subóptimos en tres rutas` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea del plan file (wave 5: FIND-685) |

    contract:
      verificacion: cargo nextest run -p vantadb --lib -E 'test(ivf) or test(hnsw)' → 62/62 pass; cargo clippy -p vantadb --all-targets -- -D warnings → limpio; cargo fmt --check → limpio
      evidencia:
        - claim: el build IVF itera DashMap sin ordenar y el seed no basta
          evidencia: src/index/ivf.rs:72-86 (pre-fix) + BENCHMARKS §14:1200-1208 + RED del test nuevo (left [0,4,22,...] vs right [0,1,2,...])
          confianza: alta
        - claim: m=32 mejora recall@10 sobre m=16 en el subset
          evidencia: 0.9195 vs 0.8375 @ ef=10 (tabla §Mediciones de este task file)
          confianza: alta
      artefactos:
        - docs/dev/tasks/FIND-671.md
      invariantes: wire format IVF intacto; orden (score desc, node_id asc) preservado
      deuda: métrica de build no expuesta en Config (fuera de zona); partial select medido y descartado
      queda_pendiente: registrar avance en docs/dev/avance/activo/core-engine.md

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | contrato del task file ✅ + `cargo nextest run -p vantadb --lib -E 'test(ivf) or test(hnsw)'` + clippy/fmt |
| **Commit** | commit atómico LOCAL vía `dev-tools/git-commit-isolated.ps1`, conventional commit, verificación mecánica |
| **Release** | N/A — sin cambio de API pública ni wire format (justificado en Notas) |

## Herramientas necesarias
- Terminal Rust (`cargo check/clippy/nextest/bench`)
- `codegraph_codegraph_explore` + `codebase-memory-mcp_check_index_coverage` (blast radius)

**Skills cargadas (SDP):** `campaign-executor` (base), `progreso` (base), `performance-optimization` (pinned: performance), `source-driven-development` (base), `incremental-implementation` (BUILD), `test-driven-development` (BUILD), `context-engineering` (BUILD), `doubt-driven-development` (BUILD, stakes de review)

## Investigation Notes

- **Premisa por ruta (Paso 0, re-verificada a HEAD):**
  1. **Métrica build vs query — PARCIAL.** La métrica de query existe: `parse_distance_metric` (`vantadb-python/src/lib.rs:214-222`) → `MemorySearchRequest.distance_metric` (`:1649`) → `VecIndex::search` → `search_nearest_with_metric` (`src/index/search/nearest.rs:45`). La de BUILD está fija: `new_in_memory_port` → `CPIndex::new()` → `HnswConfig::default()` → `DistanceMetric::Cosine` (`src/index/graph/types.rs:177`). `Config` no tiene campo de métrica (`rg -n "metric" src/config.rs` → 0 relevante). IVF/SCANN ya avisan si difieren (`nearest.rs:76-82,90-96`); HNSW no.
  2. **GloVe m=32 — VERIFICADA.** `benches/hnsw_recall_ef.rs:162-172` fija `m: 16`, `m_max0: 32`, `ef_construction: 100`; el sweep de `ef_construction` (`:187-206`) solo corre con `RECALL_FULL_EFC=1`; BENCHMARKS §26 (`docs/user/operations/BENCHMARKS.md:3848`) declara que m=32/ef_c 200-400 no está medido.
  3. **IVF determinismo — VERIFICADA.** `collect_entries` itera `DashMap` (`src/index/ivf.rs:72-86`); el shuffle Forgy sembrado (`:214-223`) opera sobre ese orden; `seed=42` no basta (el seed garantiza el stream RNG, no el input). Ya documentado como hallazgo en `BENCHMARKS.md` §14:1200-1208 (con el fix candidato exacto).
  4. **sort sparse/fusion REFUTADA como citada.** Hoy `sparse.rs:70` es early-return y el sort de la pata lexical vive en `select_ranked_candidates` (`src/sdk/search/lexical.rs:523`), no en el path sparse (FIND-668 movió el código). Solo se toca si el bench lo justifica.
- **No se toca `docs/user/operations/BENCHMARKS.md`:** está modificado en el working tree por otro carril (`git status` → `MM`); commitearlo hornearía su copia stale (FIND-753, RULES §11). La medición queda registrada acá.
- **FIND-937 ya cerró sobre `lexical.rs`** (`1b65776c4`, verificado en `git log`).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 4 |
| % completado | 0% |

## Fase 1 — Evidencia de Debugging (tipo Bug: determinismo IVF)

- **Repro:** `cargo nextest run -p vantadb --lib -E 'test(ivf_build_is_deterministic)'` con dos `DashMap` del mismo conjunto insertado en órdenes opuestos → sin el sort, `collect_entries` devuelve ids en orden de hash (no ascendente) y el shuffle Forgy elige centroides distintos; recall@10 varía entre corridas (medido en BENCHMARKS §14: `(100,1): 0.0630 vs 0.0590`).
- **Hipótesis:** el orden no determinista de `DashMap::iter` es el único input no determinista del k-means (el RNG está seeded y el resto de los helpers ya desempata por valor mínimo).
- **1 variable controlada:** el orden de las `entries` que entran a `build_entries` (mismo conjunto de nodos, mismo seed, misma config).
- **Test RED:** `ivf_build_is_deterministic_across_insert_orders` (falla antes del sort por la aserción de ids ascendentes / centroides distintos; pasa después).

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — N/A: no toca trust boundaries, input de usuario, auth ni dependencias; solo comparaciones f32 internas y knobs de entorno de un bench.
- [x] **PERFORMANCE** — aplica (índices ANN): skill `performance-optimization` cargada. Baseline: recall m=16/ef_c=100 §26 (1.18M: 0.5446 @ ef=100); impacto esperado: 0 en runtime (sort O(n log n) una vez por build de IVF, no por query; warn O(1); knobs solo en bench). Se mide m=32 en subset en este task file.

## Steps

### Step 1: Build IVF determinista
- **Archivos:** `src/index/ivf.rs`
- **Acción:** `entries.sort_unstable_by_key(|(id, _, _)| *id);` en `collect_entries` + test `ivf_build_is_deterministic_across_insert_orders` (assert ids ascendentes y centroides/listas idénticos entre dos órdenes de inserción).
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(ivf)'` → 32/32 pass (incluye el test nuevo).
- **RED probado:** sin el sort, el test falla con `left: [0, 4, 22, 15, ...]` vs `right: [0, 1, 2, ...]` (orden de hash del DashMap).
- **Estado:** ✅ COMPLETED

### Step 2: Warn de métrica build≠query en HNSW
- **Archivos:** `src/index/search/nearest.rs`
- **Acción:** `tracing::warn!` cuando `metric != self.config.distance_metric` en el path HNSW (después del check flat, antes del entry point) + doc + test inline `hnsw_search_honors_request_metric`.
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(hnsw_search_honors_request_metric)'` → 1/1 pass.
- **Estado:** ✅ COMPLETED

### Step 3: Knobs RECALL_M/RECALL_EFC + medición m=32
- **Archivos:** `benches/hnsw_recall_ef.rs`
- **Acción:** `env_usize("RECALL_M", 16).max(2)` / `env_usize("RECALL_EFC", 100).max(1)` en la config base (`m_max0 = 2m`, `ml = 1/ln(m)`) + print de la config; correr `RECALL_M=32`.
- **Verify:** `cargo bench -p vantadb --bench hnsw_recall_ef -- --nocapture` con `RECALL_M=32` → tabla abajo.
- **Estado:** ✅ COMPLETED

### Step 4: Medir el sort lexical (decide si hay partial select)
- **Archivos:** `src/sdk/search/lexical.rs` (condicional), medición con `benches/sparse_hot_path.rs`
- **Acción:** medido el sort de 10k `(u128, f32)`: full 272.5 µs vs `select_nth_unstable_by(256)` + sort de ventana 36.6 µs (ahorro 235.9 µs). **NO se implementa:** la versión exacta debe ordenar la cola en el tie-check (el walk puede pasar de la ventana cuando `keep`/filtros descartan candidatos), +25 líneas de invariante sutil en el contrato público de ties `(score, key, node_id)`; el ahorro es sub-milisegundo y el propio plan marca ese orden como el riesgo #3. Queda medido y documentado.
- **Verify:** `cargo bench -p vantadb --bench sparse_hot_path -- "sort_"` → full 2.165 ms · top-k 734.9 µs (tipo real `MemorySearchHit`, 5000 candidatos).
- **Estado:** ✅ COMPLETED
- **Nota:** medido; sin cambio de código, justificado

## Mediciones (m=32)

Subset `glove-100` (10.000 × 100d, 200 queries held-out, GT exacta, cosine, `flat_threshold: None`), Windows 11, `cargo bench -p vantadb --bench hnsw_recall_ef`, 2026-12-16. Ambas columnas de la misma sesión/máquina, corridas consecutivas (m=32 primero, m=16 después); el insert HNSW está seeded, así que el perfil es reproducible.

| ef_search | Recall@10 m=16 | Recall@10 m=32 | p50 µs m=32 | QPS m=32 |
|---|---|---|---|---|
| 10 | 0.8375 | 0.9195 | 282.9 | 3310 |
| 20 | 0.9090 | 0.9615 | 451.5 | 2142 |
| 50 | 0.9640 | 0.9930 | 1012.8 | 934 |
| 100 | 0.9880 | 0.9990 | 1866.1 | 514 |
| 200 | 0.9970 | 1.0000 | 3634.1 | 269 |
| 400 | 1.0000 | 1.0000 | 7175.5 | 137 |

Build: m=16 → 19.999 s · m=32 → 52.123 s (ef_construction=100 en ambos). Reproducir: `RECALL_M=32 cargo bench -p vantadb --bench hnsw_recall_ef -- --nocapture`. El subset es el default del bench (`RECALL_N=10000 RECALL_NQ=200`), NO comparable con la curva §26 (1.18M).

## Context Save Point

Steps 1-4 ejecutados. Cambios: `src/index/ivf.rs` (sort + test), `src/index/search/nearest.rs` (warn + test inline), `benches/hnsw_recall_ef.rs` (knobs). Verificado: nextest `test(ivf) or test(hnsw)` 62/62, clippy `-D warnings` limpio, fmt limpio. Pendiente: review P2-01, commit aislado.


## Dependencias
- Task FIND-937 (wave 3, `lexical.rs`) — ✅ cerrada en `1b65776c4`.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente en sesión fresca `ses_d7eefdbe8ffed1bFe4pevE79Bu`)
- **Premisa (H-07):** confirmada — `rg -n 'collect_entries' src/index/ivf.rs` → `:79` (def) · `:153` (build) · `:177` (build_with_dimension); `rg -n 'RECALL_M|RECALL_EFC' benches/hnsw_recall_ef.rs` → `:36,174,177,178`; `BENCHMARKS.md:1200-1208` (§14 drift IVF) y `:3848` (§26 m=16/ef_c=100, m=32/ef_c 200-400 no medido); `HnswConfig::default` cosine `graph/types.rs:177`. Matiz: la `Medición:` original (`rg 'm: 16'`) ya no matchea por el fix aplicado — consecuencia esperada, no refutación.
- **Enfoque:** ✅ correcto. Alternativas evaluadas por el revisor: `BTreeMap` (pierde concurrencia), exponer métrica en `Config` (fuera de zona; warn es el mínimo), warn-once (diferible, sin precedente).
- **Cómo se probó:** contrato re-ejecutado por el revisor → `62 tests run: 62 passed`; `cargo fmt --check` exit 0; `cargo clippy -p vantadb --all-targets -- -D warnings` limpio; `cargo check -p vantadb --benches` ✅. El test de determinismo fue validado de forma independiente contra `DashMap` real (orden no ascendente y distinto entre forward/reverse) → RED real, no casualidad.
- **Modelo:** fallback declarado a `opencode-go/subq-savant-1.4-free` (el pin del rol devolvió "Free usage limit reached") → **review NO independiente de modelo**; requiere segunda revisión con modelo distinto o revisión humana antes de cerrar (AGENTS.md §Fallback protocolo paso 4). El dictamen sí proviene de un contexto fresco (sesión separada del implementador).
- **Opcionales:** invariante de ties corregido (el IVF no desempata por id — gap pre-existente, no se cambia el sort del search sin medición); Step 3 sincronizado; warn-once diferido (precedente IVF/SCANN per-query); test del warn no agregado (rama directa, verificado por inspección).
- **Veredicto:** ✅ approve (review no independiente de modelo declarada)

## Notas
- Se descarta `select_nth_unstable_by` en `lexical.rs:523`: medido (272.5 µs → 36.6 µs para 10k `(u128, f32)`) pero la versión exacta debe ordenar la cola en el tie-check para no cambiar el contrato de ties; ahorro sub-ms no justifica el invariante extra (detalle en Step 4).
- El warn es per-query (mismo patrón que IVF/SCANN); no se cambia el default de métrica (previsto en el pre-mortem: rompería curvas publicadas).
- **WIP gate:** `campaign_update_task_state(in-progress)` fue rechazado por el server (6 tareas en progreso en el workspace, límite WIP=3 — estado compartido de otros carriles). La ejecución siguió por instrucción explícita del orquestador; se reintenta el update al cierre.
- **Recurso disco:** `C:` llegó a 0 bytes libres durante el build (`rustc-LLVM ERROR: IO failure on output stream`). Se liberaron 12.18 GB borrando `target/debug/deps/*.pdb` (símbolos de debug, regenerables; ningún artefacto de compilación ni código).
- **`BENCHMARKS.md` no se tocó:** está sucio en el working tree por otro carril (`MM` en `git status`); commitearlo hornearía su copia stale (FIND-753).
- **Hallazgo colateral (PRE-EXISTENTE, fuera de zona):** `index::core::tests::deserialize_truncated_never_panics` falla determinista en HEAD: `Expected Err for truncated input at 5164/5173 bytes, got Ok` (`src/index/core.rs:269`). `src/index/core.rs` no está modificado y el diff de este carril no toca deserialización (repro: `cargo nextest run -p vantadb --lib -E 'test(deserialize_truncated_never_panics)'`). Candidato a fila `FIND-*` del orquestador; no se arregla acá (fuera de la zona exclusiva).

