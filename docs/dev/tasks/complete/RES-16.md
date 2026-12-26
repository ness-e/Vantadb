---
title: "RES-16: Personalización query-aware del GraphRAG (PageRank con seeds) medida"
kind: task
status: completed
description: "PPR personalizado por seeds integrado en el ranking GraphRAG, medido con graphrag_bench: recall hops 2-3 0.3025 -> 0.5075, reach intacto, pins actualizados como guard."
---

# RES-16: Personalización query-aware del GraphRAG (PageRank con seeds) medida

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md`
- **Fuente:** Backlog fila `RES-16` (Plan 2, Task 15)
- **Esfuerzo:** 🟢 1h (appetite 1d)
- **Prioridad:** 🟠 Media
- **Tipo:** Rust
- **Turns estimados:** 10
- **Medición:** `cargo run --release --example graphrag_bench -- 3000 100` → recall 0.2500/0.3025/0.3025/0.3025 (hops 0-3), reach 0.2500/0.5050/0.7550/0.7550 (2026-12-23) · al cerrar (post-RES-16): recall 0.2500/0.5025/0.5075/0.5075, reach 0.2500/0.5050/0.7550/0.7550
- **Creado:** 2026-12-23T00:00
- **last-synced:** 2026-12-23T00:00
- **Estado:** ✅ COMPLETED (review P2-01 approve; commit local)
- **Incógnitas (uphill):** 0 abiertas (resuelta por medición: PPR sí mejora el ranking)
- **Pendientes (downhill):** 0 steps
- **% completado:** 100%

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/graphrag/pipeline.rs:163` (`GraphRagPipeline::search`) → `src/sdk/builder.rs:364,375` (`graphrag_search`, `graphrag_search_with_pipeline`) → bindings `vantadb-python/src/lib.rs:1918`, `vantadb/native/src/lib.rs:1252`, `vantadb/wasm/src/lib.rs:1519`, `vantadb-mcp/src/code.rs` |
| Callees | `src/storage/StorageEngine` (`get_many`), `src/node/UnifiedNode` (edges, relational), `src/graphrag/expand.rs` (`ExpandedNodes`) |
| Implicaciones | `GraphRagResult` es contrato de paridad en 4 bindings: su **forma** (campos y tipos) no cambia. Solo cambia el **valor** de `GraphRagNode::score` si el ranking cambia de fórmula — comportamiento documentado y re-pinneado. `context_text` y orden de aristas no se tocan. Sin migración de datos, sin re-indexación. Tests existentes del harness multi-hop y del contrato del score se re-corren. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/graphrag/retrieve.rs`, `src/graphrag/pipeline.rs`, `src/graphrag/expand.rs`, `src/graphrag/seed.rs`, `src/graphrag/context.rs`, `src/graphrag/mod.rs`, `src/sdk/gds.rs`, `tests/graphrag_test.rs`, `benchmarks/graphrag_bench.rs`, `docs/dev/research/mgr-17-graphrag-multihop.md`; `src/gds.rs:1-220` (page_rank completo); `src/sdk/builder.rs:350-399`; `.opencode/rules/core-engine.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `retrieve.rs` importa `crate::error::Result`, `crate::node::FieldValue`, `crate::storage::StorageEngine`, `super::expand::ExpandedNodes`, `super::pipeline::{GraphRagEdge, GraphRagNode}`.
- **Archivos que referencian a los editados (referencias entrantes):** `src/graphrag/pipeline.rs:3,163,170` (`retrieve::{retrieve_and_rank, collect_edges}`); `rg 'retrieve_and_rank'` → único caller `pipeline.rs:163`.
- **Veredicto impacto:** **medio** — cambio interno de ranking en el hot path de búsqueda GraphRAG. La forma del wire no cambia; los valores de score sí. Pins del bench son floors: una regresión falla el bench (exit ≠ 0). Sin `unsafe`, sin dependencias nuevas, sin API pública nueva.

## Contrato

"`cargo nextest run --profile audit -p vantadb --test graphrag_test` pasa y `cargo run --release --example graphrag_bench -- 3000 100` corre con los pins sin regresión (exit 0), con el ranking query-aware medido antes/después."

## Spec (SDD)

- **ref:** `docs/dev/research/mgr-17-graphrag-multihop.md` §3 (contrato del score 0.6/0.3/0.1) + §2.1 (métricas) + `src/graphrag/retrieve.rs:27-45`.
- **delta:**

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Señal query-aware | A. PPR sobre el subgrafo expandido con teleport = seeds calibradas (HippoRAG) / B. similitud vectorial por candidato (requiere pasar el query vector y re-medir) | A (el mandato de la fila pide PageRank con seeds) | ✅ decidido (contrato de la fila) |
| 2 | Dónde vive el PPR | A. privado en `src/graphrag/retrieve.rs` sobre los nodos ya cargados por `get_many` / B. reusar `src/gds.rs::page_rank` | A | ✅ decidido-por-evidencia: `gds.rs:56` usa `Vec::contains` O(n²) y `:48` descubre con `usize::MAX` (research MGR-17 §0; plan Task 15 Gate Justificación) |
| 3 | Fórmula del score | A. reemplazar `hop` por `ppr`: `0.6·seed + 0.3·ppr + 0.1·degree` / B. sumar `ppr`: `0.5·seed + 0.2·hop + 0.2·ppr + 0.1·degree` / C. mantener baseline sin PPR | se decide **por medición** (Regla 9): gana la variante con mayor recall@k sin bajar pins |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `GraphRagResult`/`GraphRagNode`/`GraphRagEdge`/`GraphRagStats`: forma y serialización intactas (paridad 4 bindings).
  - `context_text` determinista: aristas ordenadas por `(source, target, label)`.
  - Ranking determinista: sin iteración de `HashMap` para sumas con orden variable; mismo input → mismo output.
  - Pins del bench son **floors**: nunca se bajan para hacer pasar una regresión.
  - Sin `unsafe`, sin dependencias nuevas, sin símbolos públicos nuevos (`GraphRagPipeline` sigue con 7 campos `pub`).
  - Sin O(n²) escondido: el PPR es O(iteraciones · (V+E)) sobre ≤ `max_expansion_nodes` nodos.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --test graphrag_test`; `cargo nextest run --profile audit -p vantadb --lib graphrag`; `cargo run --release --example graphrag_bench -- 3000 100`; `cargo fmt --check`; `cargo clippy -p vantadb --all-targets -- -D warnings`.
- **Deuda pendiente:** ninguna al iniciar.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# RES-16: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | OK ↔ ✅ COMPLETED · PARTIAL ↔ ⏳ IN PROGRESS · FAILED ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea del plan |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (0 nuevo: el PPR es O(V+E) y no toca wire).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Contrato (graphrag_test + bench exit 0) + fmt/clippy + tests del cambio | ⬜ |
| **Commit** | Commit atómico, conventional commit, `git-commit-isolated.ps1` con `-ExpectPresent` | ⬜ |
| **Release** | N/A — no toca artefactos de release (justificar en Notas) | N/A |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest) — MCP de Rust deshabilitados por default
- `graphify`/CodeGraph para blast radius

**Skills cargadas (SDP):** `brainstorming` (diseño de la integración), `writing-plans` (task file), `campaign-executor` (pipeline), `ponytail` (modo activo del entorno). `campaign_discover_skills_v2` no disponible en esta sesión → inferidas del catálogo, como declara el plan file.

## Investigation Notes
- HippoRAG: Personalized PageRank sobre el KG con teleport restringido a las entidades de la query (query-aware). Referencia externa: [NO VERIFICADA] en esta sesión si no hay red; se cita el concepto de MGR-17 §11.
- El bench mide support-recall del camino golden BFS: el soporte no es discriminable por estructura (caminos alternativos equivalentes), lo que acota la mejora esperada del PPR. Se decide con números.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — resuelta: PPR mejora recall@k medido |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — no aplica: sin input nuevo de usuario, sin auth, sin FFI, sin dependencias, sin red. El ranking opera sobre datos ya validados por el boundary del engine.
- [x] **PERFORMANCE** — aplica: hot path de búsqueda. Baseline medido (bench 2026-12-23, pins exactos). Budget: el PPR agrega O(iters·(V+E)) sobre ≤ 100 nodos por query; no debe subir la latencia media del bench de forma visible (se reporta p50/p95). Sin regresión de recall.

## Steps

### Step 1: Baseline medido + contrato re-confirmado
- **Archivos:** `benchmarks/graphrag_bench.rs` (solo lectura)
- **Acción:** correr el bench canónico antes de tocar código y registrar la salida.
- **Verify:** `cargo run --release --example graphrag_bench -- 3000 100` → exit 0 con pins.
- **Estado:** ✅ DONE (2026-12-23: recall 0.2500/0.3025/0.3025/0.3025, reach 0.2500/0.5050/0.7550/0.7550)

### Step 2: PPR personalizado (privado, O(V+E)) en `src/graphrag/retrieve.rs`
- **Archivos:** `src/graphrag/retrieve.rs`
- **Acción:** `personalized_page_rank(...)` sobre el subgrafo inducido por los candidatos ya cargados: teleport = distribución de seeds (calibrada), damping 0.85, 30 iteraciones, L1 < 1e-6, masa colgante redistribuida al teleport, índices `Vec` (sin HashMap en el orden de suma), 4 unit tests de invariantes (distribución, decaimiento por cadena, nodo inalcanzable = 0, determinismo, fallback uniforme).
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib graphrag`
- **Estado:** ✅ DONE (6/6 lib graphrag)

### Step 3: Integrar en el ranking y re-pinnear el contrato
- **Archivos:** `src/graphrag/retrieve.rs`, `tests/graphrag_test.rs`
- **Acción:** `combined_score` pasa a `0.6·seed + 0.3·ppr + 0.1·degree` (PPR reemplaza el heurístico de hop, que era ciego a la multiplicidad de caminos; `hop_distance` sigue en el wire). Contrato unitario re-pinneado a conciencia; test estructural nuevo `query_aware_ppr_breaks_the_equal_hop_tie` (dos candidatos a igual hop, uno alcanzable desde ambos seeds: antes empataban exacto, ahora el multi-camino gana).
- **Verify:** `cargo nextest run --profile audit -p vantadb --test graphrag_test` → 14/14 passed
- **Estado:** ✅ DONE

### Step 4: Medir después, decidir y verificar full
- **Archivos:** `benchmarks/graphrag_bench.rs` (pins), `src/graphrag/retrieve.rs`, `tests/graphrag_test.rs`
- **Acción:** bench después: recall 0.2500/0.5025/0.5075/0.5075 vs baseline 0.2500/0.3025/0.3025/0.3025 (+66.1% en hop 1, +67.8% en hops 2-3); reach intacto 0.2500/0.5050/0.7550/0.7550; latencia hops=3 mean 1.608 ms vs 1.393 ms (+0.215 ms, dentro del budget ≤5 ms). Se conserva la variante A. Pins actualizados a los nuevos floors (GUARD Regla 9) y bench re-corrido: exit 0.
- **Verify:** `cargo run --release --example graphrag_bench -- 3000 100` → exit 0 con pins nuevos + `cargo nextest run --profile audit -p vantadb --test graphrag_test` + `cargo clippy -p vantadb --all-targets -- -D warnings` + `cargo fmt --check`
- **Estado:** ✅ DONE (bench re-corrido 2026-12-23: exit 0; fmt/clippy limpios)

## Dependencias
- Task MGR-17: evaluación multi-hop de GraphRAG — ✅ COMPLETED (Plan 2)

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (contexto fresco, sin implementar; leaf node).
- **Tier:** **Fast** (paths tocados: `src/graphrag/**`, `tests/**`, `benchmarks/**`, `docs/dev/**` → no matchean la lista adversarial de `pipeline-full.md` §Cierre) → veredicto registrado + spot-check del revisor sobre el verify mecánico.
- **Premisa (H-07):** CONFIRMADA por el revisor (2026-12-23) con el comando de la fila: `target\release\examples\graphrag_bench.exe 3000 100` → recall 0.2500/0.5025/0.5075/0.5075, reach 0.2500/0.5050/0.7550/0.7550, exit 0. Idéntico a lo reportado. Límite declarado: el baseline pre-RES-16 (0.3025) no se re-ejecutó (exigiría revertir el cambio); consta en el pin previo del diff y en Step 1.
- **Enfoque:** OK. PPR personalizado sobre el subgrafo inducido por los candidatos ya cargados por `get_many`. Reusar `gds::page_rank` no es viable (verificado): descubre con `usize::MAX` (`src/gds.rs:48`) y usa `Vec::contains` O(n²) (`src/gds.rs:56`). El teleport es la masa de seed scores normalizada → realmente query-aware. La fórmula `0.6·seed + 0.3·ppr + 0.1·degree` está pinneada por assertions exactas de cada peso. Observación: la variante B del Spec no se midió; A es el mandato de la fila y mejoró recall sin bajar pins.
- **Cómo se probó:** OK (re-verificado por el revisor). `graphrag_test` 14/14, `--lib graphrag` 6/6, `cargo fmt --check` limpio, `cargo clippy -p vantadb --all-targets -- -D warnings` limpio. El GUARD de pins es real: `check_pins` devuelve `Err` y `main` propaga → exit ≠ 0 (con unit test del guard). Pins de recall subidos (0.3025 → 0.5025/0.5075), reach intacto, ninguno bajado. Límite declarado: corpus sintético (3000 nodos, 8 topics, dim=32) → mejora medida ahí, no generalizada a corpus real; latencia no pinneada (mi corrida: hops=3 mean 2.246 ms bajo carga, ruidosa; el costo PPR es O(30·(V+E)) con V ≤ 100).
- **Invariantes:** OK. Wire intacto (mismos 4 campos de `GraphRagNode`; `pipeline.rs` no tocado → paridad 4 bindings); `context_text`/orden de aristas sin tocar; PPR determinista (HashMap solo lookup, sumas en orden de índice, vecinos sort+dedup); sin `unsafe`, sin deps nuevas (`Cargo.toml` no tocado), sin símbolos públicos nuevos (`personalized_page_rank` y consts privadas).
- **Veredicto:** ✅ APPROVE. Nits: el task file dice «8 campos pub» en `GraphRagPipeline` y son 7 (pipeline.rs no se tocó); «+66%» corresponde a hop 1 (hops 2-3: +67.8%); hay dos líneas `Estado` contradictorias (IN PROGRESS y COMPLETED).

## Notas
- La cifra «+20%» de la fila del Backlog está **refutada**: sin fuente en el repo; `docs/user/blog/graphrag-benchmark.md:25,128` dice «+15-20%: NOT measured». Por eso todo claim de mejora sale del bench canónico, no de la fila.
- `Release` N/A: el cambio no toca versiones, changelog ni artefactos de publicación.
- Context Save Point: (se actualiza al cortar).
