---
title: "MGR-17: Evaluación multi-hop de GraphRAG + capa causal-LLM (spec + slice medido)"
kind: task
status: in-progress
description: "Parte residual de MGR-17: harness de evaluación multi-hop en el contrato de nextest, contrato unitario de los pesos de ranking 0.6/0.3/0.1 y spec de la capa causal-LLM (vanta-memory + MCP, gated remote-inference/embed-local) con decisión razonada de no meter LLM en el core (ADR-0070)."
id: MGR-17
---

# MGR-17: Evaluación multi-hop de GraphRAG + capa causal-LLM (spec + slice medido)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 6)
- **Fuente:** `docs/dev/Backlog.md` fila `MGR-17` (programa MGR, P49)
- **Esfuerzo:** 🟠 (appetite 5d, `develop`, commit local)
- **Prioridad:** 🟠 Media
- **Tipo:** Mixto (Rust core + Docs research)
- **Turns estimados:** 20
- **Medición:** `rg -n "pub fn search" src/graphrag/pipeline.rs` → `120` · `rg -n "pub fn graphrag_search" src/sdk/builder.rs` → `364` · `rg -c "personaliz" src/graphrag` → exit 1 (0)
- **Creado:** 2026-12-22T00:00
- **last-synced:** 2026-12-22T16:30
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (métrica multi-hop y forma de la capa causal resueltas en la spec)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/sdk/builder.rs:364,375` (`graphrag_search`, `graphrag_search_with_pipeline`) → 4 bindings (Py/Node/WASM/MCP) y `benchmarks/graphrag_bench.rs` |
| Callees | `src/graphrag/{seed,expand,retrieve,context}.rs`, `src/sdk/search` (seed search), `src/storage` (`get_many`), `src/graph.rs` (BFS/DFS) |
| Implicaciones | Sin cambio de comportamiento: `combined_score` es extracción identidad del cálculo inline (mismos pesos, mismo orden de operaciones f32). `GraphRagResult` (wire de paridad) no se toca. Tests nuevos, ninguno existente modificado. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/graphrag/{pipeline,seed,expand,retrieve,context,mod}.rs`, `tests/graphrag_test.rs`, `benchmarks/graphrag_bench.rs`, `src/sdk/builder.rs:330-409`, `src/llm.rs:1-1180`, `vantadb-mcp/src/wiki.rs:90-289`, `.opencode/rules/api-contract.md`, `docs/dev/architecture/adr/ADR-0070-governance-placement.md`, `docs/dev/research/mgr-05-entity-resolution.md:1-120`, `docs/dev/research/mgr-03-governance-dimensions.md:1-100`, `.opencode/references/clean-code-clean-architecture.md` Apéndice V.
- **Archivos referenciados hacia dentro (imports/deps):** `src/sdk/{builder,search,types,connect}`, `src/storage`, `src/node`, `src/error`.
- **Archivos que referencian a los editados:** `tests/graphrag_test.rs` (consume `GraphRagPipeline`), `benchmarks/graphrag_bench.rs` (consume el pipeline y pinea support-recall), `src/sdk/builder.rs` (métodos de conveniencia), bindings Py/Node/WASM/MCP (consume `GraphRagResult` serializado, no `retrieve` interno).
- **Veredicto impacto:** bajo. `retrieve_and_rank` es `pub` dentro del módulo pero no se re-exporta en `src/sdk` ni en bindings; `combined_score` es privado. Nada del wire cambia.

## Contrato

"`cargo nextest run --profile audit -p vantadb --test graphrag_test` pasa (13 tests) y `cargo nextest run --profile audit -p vantadb --lib graphrag` pasa (2 tests); el harness multi-hop mide Support-Recall@k = {0.25, 0.50, 0.75, 1.00} para hops 0..=3 y el score de ranking queda pinneado por unit test."

## Spec (SDD)

- **ref:** [mgr-17-graphrag-multihop.md](../research/mgr-17-graphrag-multihop.md) §2-§8 + [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) §Decision outcome
- **delta:**

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde medir multi-hop | (A) solo bench release / (B) bench + guard nextest | B: el bench mide, nextest guarda en CI | ✅ decidido-por-evidencia (bench no corre en CI: `Cargo.toml:633-634` es `[[example]]`) |
| 2 | Métrica primaria | (A) Support-Recall@k / (B) answer-F1 con juez | A offline; B solo con LLM+gold | ✅ decidido-por-evidencia (§2.2: sin dataset crudo ni juez no hay B) |
| 3 | Pesos 0.6/0.3/0.1 | pinneados por test vs comentario | pinneados: RES-16 los va a tocar | ✅ decidido-por-evidencia (§3) |
| 4 | Dónde vive la capa causal-LLM | (A) core `src/graphrag/` / (B) `vanta-memory` + MCP | B | ✅ decidido-por-evidencia (ADR-0070 accepted; `rg -c "LlmRunner" src` → 0) |
| 5 | Slice LLM en esta tarea | (A) implementar / (B) spec + preguntas al owner | B | ✅ decidido-por-evidencia (§8: zona exclusiva `src/graphrag/`, MGR-08 dueño del dream) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `GraphRagResult`/`GraphRagNode`/`GraphRagEdge`/`GraphRagStats` no cambian de forma (paridad 4 bindings); el orden de `context_text` sigue determinista por `(source, target, label)`; el score sigue siendo `0.6·seed + 0.3·hop + 0.1·degree`; `src/graphrag/` no llama a `src/llm.rs` ni depende de `vanta-memory`.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --test graphrag_test` · `cargo nextest run --profile audit -p vantadb --lib graphrag` · `cargo fmt --check` · `cargo clippy -p vantadb --all-targets -- -D warnings`.
- **Deuda pendiente:** drift de `api-contract.md:13` (dice que ningún binding expone GraphRAG; 4 lo exponen) — corregir en la tarea de docs del próximo batch. Extracción LLM causal: especificada, no construida (§8).

## Recitation (canónico)

| Campo recitation (MCP) | Valor |
|------------------------|-------|
| `activeGoal` | MGR-17: evaluación multi-hop de GraphRAG + capa causal-LLM (spec + slice medido) |
| `lastAction` | Harness multi-hop + contrato de score + spec escritos y verificados |
| `result` | OK |
| `nextAction` | ninguno — tarea cerrada; RES-16 depende de esta |
| `contract` | ver §Contrato + §Invariantes |
| `nextTask` | RES-16 |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (el slice solo agrega tests y un doc; la extracción LLM queda especificada, no construida).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Contrato verificado (ambos nextest) + harness multi-hop medido + spec causal | ✅ |
| **Commit** | Local, atómico, conventional con ID, índice aislado + `-ExpectPresent` | ✅ commit local de cierre (hash en el RESULTADO; `git-commit-isolated.ps1`) |
| **Release** | N/A — sin cambio de wire ni de API pública | N/A |

## Herramientas necesarias
- Terminal Rust (nextest, cargo check/clippy/fmt) — MCPs de Rust deshabilitados por default
- codegraph_codegraph_explore (blast radius)

**Skills cargadas (SDP):** `spec-driven-development`, `documentation-and-adrs`, `source-driven-development` (base fija del prompt de la tarea; SDP sin candidatas adicionales porque no se agregan símbolos públicos). `brainstorming`/`writing-plans` no aportan en la fase de ejecución de una tarea ya planificada.

## Investigation Notes
- La fila cita `pipeline.rs:55` (hoy línea en blanco) y `builder.rs:156` (doc de `open_readonly`): líneas obsoletas, la query real es `pipeline.rs:120` / `builder.rs:364`.
- La fila dice «8 campos pub» en `GraphRagPipeline`: medido, son 7 (`seed_k`, `expansion_hops`, `max_expansion_nodes`, `retrieval_top_k`, `max_degree_per_node`, `min_edge_weight`, `group_by`).
- Bench a 3000/100: el recall se satura en hops=2 (0.3025) mientras reach sigue subiendo (0.7550) → el cuello es el ranking (mandato de RES-16), no la expansión. Costo determinístico: 894.8 tokens avg vs 210.2 del baseline (token reduction −325.58%): GraphRAG compra reach con 4,26× contexto en este corpus. (Latencia: dependiente de la máquina, no se reporta como cifra.)
- LongMemEval-S con brazos GraphRAG: hybrid_rrf 0.8872 (gate PASS), hybrid_graphrag 0.8489 (run 2026-11-22; el run official 2026-11-21 registra 0.1383, sin reconciliar), native_graphrag sin resultado registrado.
- LoCoMo multi-hop (100 q): recall@10 0.7583, MRR 0.6199, nDCG@5 0.4893; dataset crudo ausente del repo.
- Web search no disponible en la sesión (HTTP 402): referencias externas `[NO VERIFICADO]`.
- `evals/` SÍ tiene brazos GraphRAG (`rg -l graphrag evals` → 5 ficheros): `eval_longmemeval.py` expone `hybrid_graphrag` (recall_all@5 0.8489, run 2026-11-22; 0.1383 en el run official 2026-11-21, sin reconciliar) y `native_graphrag` (sin resultado registrado); `hybrid_rrf` pasa el gate con 0.8872.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — resueltas: métrica multi-hop (§2 de la spec), placement/gating causal (§5-§7) |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica solo a la spec de §7 (prompt injection, red, autoridad del LLM). No hay código nuevo que toque trust boundaries; el diseño sigue el modelo de MGR-05 §4 y `security-and-hardening` (LLM01). Sin dependencias nuevas.
- [x] **PERFORMANCE** — `retrieve.rs` es hot path, pero el cambio es extracción identidad (mismos pesos y mismo orden f32, sin branches nuevos). No es una optimización: no se requiere bench before/after (Regla 9 aplica a optimizar, no a preservar comportamiento). Cobertura: tests existentes + contrato unitario nuevo.

## Steps

### Step 1: Harness multi-hop en el contrato de nextest
- **Archivos:** `tests/graphrag_test.rs`
- **Acción:** cadena determinística seed→t1→t2→target, Support-Recall@k por hop (0..=3), pins estructurales, orden rankeado y bookkeeping de hops.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test graphrag_test`
- **Estado:** ✅ COMPLETED

### Step 2: Contrato del score de ranking
- **Archivos:** `src/graphrag/retrieve.rs`
- **Acción:** extraer `combined_score` (privado) con la justificación de 0.6/0.3/0.1 y unit tests de dominancia, decaimiento, saturación y cota.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib graphrag`
- **Estado:** ✅ COMPLETED

### Step 3: Spec multi-hop + causal-LLM
- **Archivos:** `docs/dev/research/mgr-17-graphrag-multihop.md`
- **Acción:** métricas, datasets, resultados medidos, placement, gating, invariantes, decisión de slice y preguntas al owner.
- **Verify:** `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs && pwsh scripts/validate-docs-coverage.ps1`
- **Estado:** ✅ COMPLETED

### Step 4: Cierre
- **Archivos:** este task file
- **Acción:** verify full scoped, review P2-01 por agente distinto, commit local con índice aislado.
- **Verify:** `dev-tools/verify_changed.ps1` (scoped) + `git log -1`
- **Estado:** ✅ COMPLETED

## Dependencias
- MGR-01 (`ADR-0070`, accepted) y MGR-05 (entity resolution) — ambas ✅.
- RES-16 depende de esta tarea (wave 2).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto fresco; sesión `ses_d609f8556ffeXQAg5xjTNWL3V8`).
- **Premisa (H-07):** confirmada en sustancia (`pipeline.rs` → 120, `builder.rs` → 364; el grep `personaliz` daba 1 por un comentario propio → corregido a 0 en código). `<Medición: rg -n "pub fn search" src/graphrag/pipeline.rs → 120; rg -n "pub fn graphrag_search" src/sdk/builder.rs → 364; rg -c "personaliz" src/graphrag → exit 1>` re-ejecutada por el revisor, no auto-reportada.
- **Enfoque:** evaluación en dos niveles (bench release + guard nextest) sin tocar el wire; capa causal especificada en su casa real (`vanta-memory`/MCP) porque el core es LLM-free (ADR-0070).
- **Cómo se probó:** el revisor re-corrió ambos comandos del contrato (13/13 y 2/2), `fmt` y `clippy`, el bench y contrastó cada cifra del doc contra su fuente.
- **Ronda 1 (vanta-review):** ❌ cambios requeridos — 4 filas numéricas no reproducibles (línea `combined_score` 39→40, fórmula 43→44; `src/graph.rs` 6→5 hits; grep `personaliz` contaminado por el propio comentario; tabla de latencias dependiente de la máquina), DoD Commit prematuro y 2 nits (grado del test, subconjunto multi-session). Todos corregidos: comentario sin «personaliz», latencias removidas, cifras re-medidas, nits.
- **Ronda 2 (vanta-review):** ✅ APPROVE sobre el snapshot `017FD2…`/`D3CCD6…`/`DB8644…`/`11FB4…`: los 8 fixes verificados uno por uno, contrato re-corrido (13/13 y 2/2), `fmt` exit 0, premisa re-medida (120/364/0). Dos nits residuales no bloqueantes aplicados después del ✅, solo texto: comentario del test precisado (spread de grado ≤ 0.0091 < salto mínimo de hop 0.025) y latencia quitada de las notas. Las aserciones no cambiaron.
- **Veredicto:** ✅ approve (ronda 2; el commit local se hace con índice aislado).
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos.
  - [x] No saltarse la clarificación: la spec §9 pregunta al owner lo que no se puede decidir.
  - [x] No declarar done sin verificar contra acceptance criteria.
  - [x] No ignorar fallos.
  - [x] Búsqueda multi-hop resuelta por más de una vía (bench + harness + LoCoMo declarado).
  - [x] Supuestos propios (ActMem/MAGMA/DRIFT) marcados `[NO VERIFICADO]`.
  - [x] Sin reintentos en bucle.
  - [x] Cada step conectado al objetivo.
  - [x] Sin degradar chequeos en paths sensibles.
  - [x] Paradas explícitas (decisión de no implementar el LLM, con razón).
  - [x] Cobertura SDP: skills base del prompt de la tarea cargadas.
- **Veredicto:** ✅ approve (vanta-review, ronda 2).

## Notas
- El slice del core no agrega símbolos públicos; la capa causal-LLM se especifica, no se construye (§8 de la spec).
- Backlog/plan/avance: bookkeeping serializado por el orquestador; esta tarea no edita ficheros compartidos.
