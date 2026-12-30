---
title: "MGR-17 - GraphRAG multi-hop: evaluación medida y capa causal-LLM (spec)"
kind: research
status: active
description: "Spec de la parte residual de MGR-17: métricas y harness de evaluación multi-hop del GraphRAG (medidas en nextest + bench), contrato de los pesos de ranking 0.6/0.3/0.1, y especificación de la capa causal-LLM (qué es, dónde vive según ADR-0070, gating remote-inference/embed-local) con la decisión razonada de no meter LLM en el core"
tags: [vantadb, graphrag, multi-hop, causal, memory, evaluation]
---

# MGR-17 - GraphRAG multi-hop: evaluación medida y capa causal-LLM

> **Estado:** spec de la parte residual de la fila `MGR-17` («residual =
> evaluación multi-hop + capa causal-LLM»). La query GraphRAG ya existía
> (§1); esta tarea mide su calidad multi-hop y especifica la capa causal.
> **Prerequisitos:** MGR-01 (`ADR-0070`, hoy `status: accepted`) y MGR-05
> (entity resolution, [mgr-05](mgr-05-entity-resolution.md)) — ambos cerrados.
> **Slice medido en esta tarea:** harness multi-hop en el contrato de nextest,
> contrato unitario de los pesos de ranking, y esta spec. La extracción LLM de
> aristas causales **no** se implementa acá: §8 razona por qué y §9 la deja
> como preguntas al owner.

## Contenido

[§0 Evidencia](#0-evidencia-comandos-reproducidos-el-2026-12-22) ·
[§1 Qué existe hoy](#1-qué-existe-hoy) ·
[§2 Evaluación multi-hop](#2-evaluación-multi-hop) ·
[§3 Contrato del score](#3-contrato-del-score-de-ranking) ·
[§4 Capa causal-LLM: qué es](#4-capa-causal-llm-qué-es) ·
[§5 Placement](#5-placement-dónde-vive-cada-pieza) ·
[§6 Gating](#6-gating-features-y-config) ·
[§7 Contrato e invariantes](#7-contrato-e-invariantes-de-la-capa-causal) ·
[§8 Slice de esta tarea / decisión razonada](#8-slice-de-esta-tarea--decisión-razonada) ·
[§9 Preguntas al owner](#9-preguntas-al-owner-cierre-mgr) ·
[§10 Verificación](#10-verificación) ·
[§11 Fuentes](#11-fuentes)

## 0. Evidencia (comandos reproducidos el 2026-12-22)

Todo corrido en `HEAD` + el slice de esta tarea, desde la raíz del repo.
Cada claim de las secciones siguientes cita una fila de esta tabla.

| Afirmación | Comando | Salida |
|---|---|---|
| La query existe y no es el residual | `rg -n "pub fn search" src/graphrag/pipeline.rs` | `120` (5 args, 66 líneas: `:120-185`) |
| La conveniencia SDK existe | `rg -n "pub fn graphrag_search" src/sdk/builder.rs` | `364` y `375` (`graphrag_search_with_pipeline`) |
| No hay personalización query-aware (es RES-16, no esta tarea) | `rg -c "personaliz" src/graphrag` | exit 1 (0 matches) |
| El pipeline tiene 7 campos `pub` (la fila decía 8) | `rg -n "^    pub \w+:" src/graphrag/pipeline.rs` | `:8-11,14,17,23` (7 campos) |
| `expand_nodes_capped` sigue en 6 args / 84 líneas | `rg -n "pub fn expand_nodes_capped" src/graphrag/expand.rs` | `37` → `:37-120` |
| Pesos de ranking en un solo lugar (tras el slice) | `rg -n "fn combined_score" src/graphrag/retrieve.rs` | `40`; fórmula en `:44` |
| El core no depende de `vanta-memory` | `cargo tree -p vantadb --no-default-features --depth 1 \| Select-String vanta-memory` | 0 hits |
| El core no tiene `LlmRunner` (el trait vive en memoria) | `rg -c "LlmRunner" src` | exit 1 (0); `rg -n "pub trait LlmRunner" vanta-memory` → `llm_runner.rs:91` |
| El módulo LLM del core está gateado | `rg -n "mod llm" src/lib.rs` | `129-130`: `#[cfg(any(feature = "remote-inference", feature = "embed-local"))] pub mod llm;` |
| Las features del gate son las dos declaradas | `rg -n "remote-inference = \|embed-local = " Cargo.toml` | `172`: `["dep:reqwest"]` · `173`: `["dep:ort", "dep:tokenizers"]` |
| El harness de `evals/` **sí** tiene brazos GraphRAG | `rg -l "graphrag" evals` | 5 ficheros: `eval_longmemeval.py`, `README.md` y 3 JSON de resultados |
| El bench multi-hop existe y está pinneado | `rg -n "SUPPORT_RECALL_PINS\|SUPPORT_REACH_PINS" benchmarks/graphrag_bench.rs` | `315`, `317` (pins), `579-580` (assert) |
| El bench re-corre con los pins intactos | `target\release\examples\graphrag_bench.exe 3000 100` | exit 0; 0.2500/0.3025/0.3025/0.3025 y reach 0.2500/0.5050/0.7550/0.7550 (2026-12-22) |
| El bench está declarado como example | `rg -n "graphrag_bench" Cargo.toml` | `633-634` (`[[example]]`, `benchmarks/graphrag_bench.rs`) |
| Tests de integración del contrato | `(Select-String -Path tests/graphrag_test.rs -Pattern '#\[test\]').Count` | 13 (12 previos + el harness de §2.4) |
| Tests lib de `graphrag` | `Get-ChildItem src/graphrag/*.rs \| ForEach-Object { Select-String ... '#\[test\]' }` | 2 (pipeline 1 + retrieve 1) |
| BFS multi-hop reutilizable en MCP | `rg -n "fn bfs_graph" vantadb-mcp/src/wiki.rs` | `663` (tool `wiki_graph` en `:120`, handler `:253`) |
| BFS/DFS/topo del core | `rg -n "pub fn (bfs\|dfs\|topo)" src/graph.rs` | `66`, `121`, `215`, `239`, `263` |
| El campo causal existente es advisory | `rg -n "causal_parent" vanta-memory/src/core/memory_event_log/mod.rs` | `:183` (campo), `:139` del research MEMG-26 lo declara advisory |
| Drift de `api-contract.md` (fuera de esta zona) | `rg -n "graphrag" vantadb-python/src/lib.rs vantadb/native/src/lib.rs vantadb/wasm/src/lib.rs vantadb-mcp/src/code.rs` | expuesto en 4 bindings (p.ej. `wasm/src/lib.rs:1486`, `native/src/lib.rs:1197`, `mcp/src/code.rs:268`); la regla `api-contract.md:13` dice que ninguno lo expone |
| `ADR-0070` ya decidió el placement | `rg -n "^status:" docs/dev/architecture/adr/ADR-0070-governance-placement.md` | `status: accepted` (decisión del owner 2026-12-22) |

## 1. Qué existe hoy

### 1.1 Pipeline (core, LLM-free)

`src/graphrag/` son 5 módulos y 688 líneas:

| Módulo | Rol |
|---|---|
| `pipeline.rs` | `GraphRagPipeline` (7 campos `pub`), `search` (`:120`), wire types `GraphRagResult`/`GraphRagNode`/`GraphRagEdge`/`GraphRagStats` |
| `seed.rs` | búsqueda de seeds con la métrica del índice (`find_seeds_with_group_by`, `:17`) |
| `expand.rs` | BFS multi-hop con cotas de grado y peso (`expand_nodes_capped`, `:37`) |
| `retrieve.rs` | ranking y recolección de aristas (`retrieve_and_rank`, `collect_edges`) |
| `context.rs` | `generate_context` (`:5`): contexto textual determinista |

El pipeline es determinista: nodos por id, aristas ordenadas por
`(source, target, label)` (`retrieve.rs`, DIST-15) para paridad de
`context_text` entre bindings.

### 1.2 Superficies

`GraphRagResult` es contrato de paridad en 4 bindings (Python, Node/TS,
WASM y el MCP). El SDK de Rust lo expone en `Embedded::graphrag_search`
(`src/sdk/builder.rs:364`) y `graphrag_search_with_pipeline` (`:375`).
La regla `api-contract.md:13` afirma que «ningún binding lo expone»: es
**drift documental** (medido en §0). Corregirla toca `docs/api/` y
`.opencode/rules/`, fuera de la zona exclusiva de esta tarea → queda como
deuda declarada (§8).

### 1.3 Evaluación existente

- **Bench reproducible** (`benchmarks/graphrag_bench.rs`, MKT-16/FIND-678):
  corpus sintético determinístico (LCG propio, sin RNG externo), support
  golden = camino BFS más corto del propio generador (sin qrels externos),
  métrica `Support-Recall@k` y `reach` (k = `max_expansion_nodes`),
  pinneadas con assert a 3000 nodos / 100 queries. Re-corrido en esta sesión
  (`target\release\examples\graphrag_bench.exe 3000 100`, 2026-12-22,
  Windows x86_64, 12 CPUs): mismas cifras, exit 0.

  | hops | Support-Recall@k | reach |
  |---|---|---|
  | 0 | 0.2500 | 0.2500 |
  | 1 | 0.3025 | 0.5050 |
  | 2 | 0.3025 | 0.7550 |
  | 3 | 0.3025 | 0.7550 |

  Lectura medida: **la expansión sigue alcanzando soporte nuevo (reach sube
  0,25 → 0,755) pero el ranking se satura a partir de hops=2** (recall plano
  0,3025). El cuello es el ranking, no el BFS → eso es exactamente el mandato
  de RES-16 (personalización query-aware), que depende de esta tarea.

  Costo medido en la misma corrida (pipeline hops=2 vs baseline hops=0; solo
  métricas determinísticas — la latencia depende de la máquina y no se reporta
  como cifra):

  | Métrica | valor |
  |---|---|
  | tokens de contexto avg | 894.8 (baseline 210.2) |
  | token reduction | **−3.256 (−325.58 %)** |
  | seeds / nodos expandidos avg | 10.00 / 100.00 |

  Es decir: a este corpus, GraphRAG compra reach (0,755) con **4,26×** el
  contexto del baseline — la métrica «token reduction» es un costo, no un
  ahorro, en esta configuración. El codo está en hops=2 (reach ya no sube en
  hops=3); bajar `retrieval_top_k` o mejorar el ranking (RES-16) es la palanca
  para conservar reach con menos tokens.

- **LongMemEval-S con brazos GraphRAG** (`evals/eval_longmemeval.py`, 500
  preguntas, top_k=5, `recall_all@5`, 0 tokens de LLM). El harness expone
  `vector_only`, `bm25_only`, `hybrid_rrf` (gate bloqueante ≥ 0.85),
  `hybrid_graphrag` (heurística experimental del harness) y
  `native_graphrag` (el `db.graphrag_search` del engine con `group_by`):

  | Brazo | recall_all@5 | Fuente |
  |---|---|---|
  | vector_only | 0.883 | `evals/results/longmemeval_ablation_all_fixed.json:21` |
  | bm25_only | 0.800 | `:66` |
  | hybrid_rrf (gate ≥ 0.85) | **0.8872 PASS** | `:111` |
  | hybrid_graphrag | 0.8489 | `:156` (run 2026-11-22) |
  | hybrid_graphrag | **0.1383** | `evals/results/longmemeval_v0100_official.json` (run 2026-11-21) |
  | native_graphrag | sin resultado registrado | el brazo existe (`eval_longmemeval.py:21`), no hay JSON |

  Dos runs registrados del mismo brazo `hybrid_graphrag` discrepan
  (0.1383 vs 0.8489) y no están reconciliados: el doc reporta ambos, no elige.
  En el run más reciente GraphRAG queda **por debajo** de RRF en recall_all@5
  (0.8489 < 0.8872) y de `vector_only` (0.883) — consistente con el cuello de
  ranking medido en el bench. `native_graphrag` nunca se registró.

- **LoCoMo-fixed multi-hop** (`evals/results/locomo_official_fixed_multi_hop.json`,
  100 preguntas, embedder fastembed `bge-small-en-v1.5` 384d, 0 tokens de LLM):

  | Métrica | Valor |
  |---|---|
  | recall@5 | 0.5502 |
  | recall@10 | 0.7583 |
  | MRR | 0.6199 |
  | nDCG@5 | 0.4893 |
  | f1 (solape de tokens, sin juez) | 0.92 |

  No es GraphRAG: mide la búsqueda de memoria sobre sesiones de LoCoMo con
  gold `session_id`. El dataset crudo de LoCoMo **no está en el repo**
  (`evals/data/` solo tiene el subset de LongMemEval) y la corrida necesita
  embedder + datos externos → no es re-ejecutable en esta tarea (§2.2).

### 1.4 Tests

`tests/graphrag_test.rs` cubre wire shape, orden de aristas, calibración
min-max, cotas de grado/peso, persistencia de labels, group-by y (nuevo)
la evaluación multi-hop. `--lib graphrag` cubre el group-by del pipeline y
(nuevo) el contrato del score.

## 2. Evaluación multi-hop

### 2.1 Métricas (definiciones operativas)

Con `support` = conjunto de ids del camino golden y `retrieved(k)` = ids de
`GraphRagResult.nodes` (el contexto que ve el modelo):

| Métrica | Fórmula | Qué decide |
|---|---|---|
| **Support-Recall@k** | `\|retrieved(k) ∩ support\| / \|support\|` | calidad del contexto con el `k` real |
| **Reach** | igual con `k = max_expansion_nodes` | alcance del BFS, independiente del ranking |
| **Hop-lift** | `recall(h) − recall(0)` | cuánto aporta cada hop |
| **MRR / nDCG@k sobre support** | ranking de los nodos de soporte | posición, no solo presencia |
| **Token budget** | `context_text.split_whitespace().count()` | costo del contexto (proxy, no tokenizer) |
| **Latencia** | p50/p95 por hop | presupuesto de búsqueda |
| **Answer-F1 / juez** | respuesta vs gold, con LLM | utilidad final (requiere LLM + gold answers) |
| **Edge precision (causal)** | aristas adjudicadas / propuestas | fidelidad de la capa causal (§7) |
| **Path fidelity (causal)** | cadena devuelta ⊆ aristas persistidas | que el LLM no invente el camino |

Umbrales propuestos para el bench (a 3000/100): reach(3) ≥ 0.75 (hoy 0.7550),
recall(3) ≥ el pin vigente (0.3025), hop-lift(3) > 0, y ninguna regresión > 5 %
sin justificar (Regla 9/11). Los pins son la fuente; este doc no los duplica.

### 2.2 Datasets: qué hay y qué falta

| Dataset | Disponibilidad | Qué mide | Decisión |
|---|---|---|---|
| Generador sintético del bench | ✅ en repo, offline, determinístico | plumbing multi-hop + ranking | **usado** (§2.4) |
| LongMemEval-S | ✅ subset en `evals/data/longmemeval_s_subset.json` + cache `evals/results/lme_bge_cache.npz`; el harness tiene brazos GraphRAG | recall multi-sesión (en el subconjunto `multi-session` por tipo: 0.8347 GraphRAG vs 0.7934 RRF; el recall_all global es 0.8489 vs 0.8872) | **registrado**; re-correrlo es caro (ingesta de 23.867 docs) |
| LoCoMo-fixed | 🟡 resultados sí; dataset crudo no; requiere embedder | relevancia semántica multi-hop de memoria | **declarado**, no re-ejecutable acá |
| GraphRAG-Bench (`arXiv:2506.02404`, citado en `Backlog.md:517`) | ❌ externo | calidad extremo a extremo de GraphRAG | **[NO VERIFICADO]**, fuera de alcance |
| BEAM / MemoryAgentBench | ❌ externo | memoria de largo plazo | **[NO VERIFICADO]**, fuera de alcance |

Regla de honestidad: medir el plumbing del GraphRAG con un golden support
generado por el mismo generador que escribe las aristas mide el pipeline,
**no** relevancia semántica. Para eso hace falta un dataset con qrels
humanos (LoCoMo lo tiene para memoria, no para GraphRAG) y un juez LLM.

### 2.3 Qué se mide en esta tarea

1. **Harness de nextest** (`tests/graphrag_test.rs::multihop_support_recall_grows_with_expansion_hops`):
   cadena `seed → t1 → t2 → target` determinística; el target no comparte
   ningún token con la query, así que todo recall por encima del seed viene
   de la expansión. Mide Support-Recall@k (k default 20) en hops 0..=3 y
   pinnea la curva estructural.
2. **Contrato unitario del score** (`src/graphrag/retrieve.rs`): §3.
3. **Bench pinneado**: ya existía; se cita como baseline y se re-corre en la
   verificación si el entorno lo permite (§10).

### 2.4 Resultado medido (harness de nextest)

| hops | Support-Recall@k | nodos expandidos | hop usado |
|---|---|---|---|
| 0 | 0.25 | 1 | 0 |
| 1 | 0.50 | 2 | 1 |
| 2 | 0.75 | 3 | 2 |
| 3 | 1.00 | 4 | 3 |

Pins estructurales (exactos, no estadísticos): cada hop agrega exactamente un
nodo de soporte. Se asertan además el orden rankeado en hops=3
(`[seed, t1, t2, target]`: el hop boost decrece con la distancia y el grado de
la cadena es 0..1, así que su spread ≤ 0.0091 no puede invertir el menor salto
de hop, 0.025) y `seeds_found == 1`. Una regresión de expansión, de bookkeeping
de hops o del orden de ranking rompe el test en CI sin correr el bench de
release.

### 2.5 Límites honestos

- El harness de nextest usa una cadena pura: mide alcance/orden, no dilución
  por hubs ni calidad de ranking sobre corpus ancho (eso lo cubre el bench).
- El bench usa golden support del generador, no qrels humanos: mide plumbing.
- LoCoMo mide memoria, no GraphRAG; su f1 no tiene juez (`llm_tokens_consumed: 0`).
- Los dos runs registrados de `hybrid_graphrag` en LongMemEval-S discrepan
  (0.1383 vs 0.8489) y no están reconciliados; `native_graphrag` no tiene
  resultado. Antes de citar cualquiera como baseline hay que re-correr el brazo.
- Sin red (§11), las referencias externas quedan `[NO VERIFICADO]`.

## 3. Contrato del score de ranking

`retrieve_and_rank` combina tres señales (`combined_score`,
`src/graphrag/retrieve.rs:40`, fórmula en `:44`):

```
score = 0.6·seed_norm + 0.3·hop_boost + 0.1·degree_factor
seed_norm     = min-max de los scores de seed   ∈ [0, 1]
hop_boost     = 1 / (1 + hop_dist)              ∈ (0, 1]  (hop 0 → 1.0)
degree_factor = degree / (degree + 10)          ∈ [0, 1]  (1 solo por redondeo f32)
```

Por qué cada peso (pinneado por el test unitario):

| Término | Peso | Invariante que fija |
|---|---|---|
| `seed_norm` | 0.6 | única señal query-dependente; domina sobre la topología |
| `hop_boost` | 0.3 | a igual seed, hop 0 > hop 1 > hop 3 (decaimiento 1/(1+h)) |
| `degree_factor` | 0.1 | un hub reordena vecinos pero nunca supera a un seed que matchea |

`degree_factor` es < 1 salvo redondeo f32 en grados extremos, así que
`score ∈ [0, 1]`. La calibración min-max existe para que RRF crudo (~0.016)
no sea aplastado por `hop_boost` (MEM0-02/FIND-608). El test
`combined_score_pins_seed_dominance_hop_decay_and_degree_saturation` fija los
valores exactos de esquina, la saturación por grado, la dominancia del seed
(un seed a 10 hops vence a un hub de 1M de aristas en hop 0) y la cota.
Cambiar los pesos (p.ej. RES-16) obliga a re-pinnear el contrato a conciencia.

## 4. Capa causal-LLM: qué es

### 4.1 Definición

Una capa que trata la memoria como un **grafo causal de decisiones**, no solo
como un grafo de similitud:

1. **Extracción:** un LLM propone aristas causales tipadas entre registros
   (`decision → consecuencia`, `bug → fix`, `supersede → motivo`) con
   evidencia textual.
2. **Persistencia:** cada arista guarda procedencia (`source`, `target`,
   `relation`, `confidence`, `evidence`, `model`, `prompt_hash`, `ts`).
3. **Consulta:** el recorrido del grafo responde `why(node)` (cadena de
   causas ordenada), `consequences(node)` y `counterfactual(node, removed)`
   («qué depende de esto si se elimina»), y opcionalmente el LLM verbaliza la
   cadena recuperada.

Es **explicabilidad y procedencia**, no inferencia causal estadística: no
hay `do()`-calculus ni ajuste de un SCM. El veredicto de una arista es de un
adjudicador (humano o regla), el LLM solo propone y redacta.

### 4.2 Qué NO es

- No es reemplazo del linaje existente (`derived_from`, `superseded_by`): lo
  complementa con semántica de causa.
- No es autoridad: una arista propuesta sin adjudicar no debe filtrarse como
  contexto causal.
- No es un motor de causalidad: la dirección y la fuerza son afirmaciones
  registradas, con evidencia y fecha.

### 4.3 Lo que ya existe (medido)

| Pieza | Dónde | Estado |
|---|---|---|
| Campo causal del event log | `vanta-memory/src/core/memory_event_log/mod.rs:183` (`causal_parent: Option<String>`) | ✅ existe, **advisory** (MEMG-26) |
| Traversal BFS/DFS/topo/ventana | `src/graph.rs:66,121,215,239,263` (`traverse_with_accumulator` en `:300`) | ✅ core, determinista |
| Expansión multi-hop con cotas | `src/graphrag/expand.rs:37` | ✅ core |
| BFS multi-hop de wiki | `vantadb-mcp/src/wiki.rs:663` (tool `wiki_graph` `:120`) | ✅ MCP |
| Runner LLM host-neutral | `vanta-memory/src/core/abstractions/llm_runner.rs:91` + `MockLlmRunner` (`adapters/mock.rs:20`) | ✅ vanta-memory |
| Extracción/consolidación del dream | `vanta-memory/src/core/dream/mod.rs:1309` (`consolidate_session`) | ✅ vanta-memory (MGR-08) |
| Juez LLM en el core | — | ❌ y no debe vivir ahí: es política (§5) |

## 5. Placement (dónde vive cada pieza)

Regla vigente de `ADR-0070` (`accepted`, tres capas): **persistencia/contrato
→ core**, **política/ciclo de vida → vanta-memory**, **transporte →
MCP/server**. La arista `vantadb → vanta-memory` está **prohibida**.

| Pieza de la capa causal | Casa | Por qué |
|---|---|---|
| Tipos de arista/consulta deterministas, validación, traversal causal ordenado | core (`src/graphrag/`, `src/graph.rs`) | es contrato de datos/wire y algoritmo puro; el core ya tiene el traversal |
| Extracción LLM, prompt, adjudicación, confianza, replay | `vanta-memory` | es política; el único `LlmRunner` host-neutral vive ahí (`llm_runner.rs:91`) y el core no puede depender de esa crate |
| Tool de consulta (`memory_causal_query` / `causal_explain`) | `vantadb-mcp` | transporte, igual que `wiki_graph` |
| Endpoint HTTP, si alguna vez | `vantadb-server` | transporte |

No se crea crate nuevo: la regla de tres capas ya tiene casa para cada pieza
(ponytail rung 1: YAGNI).

## 6. Gating (features y config)

| Nivel | Mecanismo | Sin él |
|---|---|---|
| Cargo (core) | `remote-inference` (HTTP, `Cargo.toml:172`) / `embed-local` (ONNX, `:173`); `llm` existe solo con una de las dos (`src/lib.rs:129-130`) | core LLM-free: solo traversal determinista |
| Cargo (memoria) | el runner LLM se inyecta desde el host (`LlmRunner`), sin red propia en tests (`MockLlmRunner`) | extracción pendiente, no bloquea |
| Runtime | config explícita de provider/model; default **OFF** | sin extracción |
| Red | solo si se configura un provider remoto; nunca en tests | tests offline |
| Coste | la extracción corre en consolidación/consulta explícita, acotada por número de candidatos; timeout con degradación a «pendiente» | nunca bloquea el write path |
| Fallo | error/timeout del LLM → arista queda pendiente (degradación, nunca bloqueo) | idem |

Regla dura: ningún código de `src/graphrag/` puede llamar a `src/llm.rs`. El
gate de features no es permiso de diseño; es la frontera de compilación que
ADR-0070 ya fijó.

## 7. Contrato e invariantes de la capa causal

1. **Propuesta, no autoridad.** El LLM solo propone aristas; la adjudicación
   (regla o humano) decide cuáles entran al grafo consultable.
2. **Estructura validada.** La salida del LLM es JSON por par candidato
   (`{source, target, relation, confidence, evidence}`), validado contra un
   enum cerrado de relaciones; texto libre nunca es una arista.
3. **Prompt injection.** El contenido de memoria es **dato**: se delimita en
   el prompt y el modelo solo devuelve veredictos por par (mismo modelo que
   MGR-05 §4 para el juez de entidades).
4. **Replay.** Cada veredicto se persiste `{edge, model, prompt_hash, ts}`;
   con los mismos veredictos el grafo es el mismo (determinismo).
5. **Recorrido determinista.** La cadena causal se ordena por
   `(hop, confidence, source, target)`; dos corridas sobre el mismo grafo
   devuelven la misma cadena.
6. **Idempotencia.** Re-extraer el mismo input no duplica aristas (dedupe por
   hash de contenido + endpoints).
7. **Gobierno heredado.** Las aristas heredan namespace, TTL, supersesión y
   borrado de sus extremos; una arista a un nodo purgado no se sirve.
8. **Sin red en tests.** `MockLlmRunner`; ningún test abre sockets.
9. **El core no gana dependencias.** `vantadb → vanta-memory` sigue
   prohibida; el core no conoce el LLM.

## 8. Slice de esta tarea / decisión razonada

**Implementado en esta tarea (medido, dentro de `src/graphrag/`):**

- Harness de evaluación multi-hop en el contrato de nextest (§2.4).
- `combined_score` extraído y pinneado por unit test (§3) — mismo
  comportamiento bit a bit, sin símbolos públicos nuevos.
- Esta spec.

**Deliberadamente no implementado, con razón por evidencia:**

1. **Extracción LLM de aristas causales en el core: no puede vivir ahí.**
   `ADR-0070` está `accepted` (owner, 2026-12-22): política → `vanta-memory`,
   y `vantadb → vanta-memory` está prohibida. El único `LlmRunner`
   host-neutral está en `vanta-memory` (`llm_runner.rs:91`); el core no tiene
   ninguno (`rg -c "LlmRunner" src` → 0). Meterlo acá violaría el ADR.
2. **El slice natural del grafo causal (dream) es de MGR-08**, no de esta
   fila: `consolidate_session` vive en `vanta-memory/src/core/dream/mod.rs:1309`
   y MGR-08 está en este mismo batch con su propia zona exclusiva. Duplicarlo
   acá sería WIP ajeno.
3. **Un slice in-core de extracción requeriría API pública nueva**
   (`GraphRagPipeline` con campos de causa, o un tipo de consulta causal) sin
   consumidor todavía → Gate D y deuda neta positiva (Regla 6). El contrato de
   datos ya está especificado (§5, §7); se tipa cuando haya consumidor.
4. **ActMem/MAGMA y DRIFT** (que la fila pide evaluar): sin red en esta sesión
   (web search devuelve 402, §11) no se pueden leer sus papers →
   **[NO VERIFICADO]**. Criterio de adopción propuesto: solo si aportan una
   métrica multi-hop ejecutable offline que bata el support-recall medido en
   el mismo corpus; hasta entonces no se adoptan.

**Siguiente slice propuesto (fuera de esta tarea):** en `vanta-memory`, una
fase de extracción sobre `consolidate_session` que emita aristas
`{relation: caused|enabled|prevented, confidence, evidence}` con adjudicación y
la tool MCP de consulta causal. Dueño: una fila MGR nueva o MGR-08 ampliado.

## 9. Preguntas al owner (Cierre MGR)

1. ¿Las aristas causales se persisten como edges del grafo (label
   `caused_by`) o como `causal_parent` del event log (que ya existe y es
   advisory)? ¿O ambas?
2. ¿La adjudicación de aristas propuestas es humana obligatoria o hay una
   banda de auto-aceptación por confianza (como `AutoLink` de MGR-05)?
3. ¿El default del flag de extracción es OFF hasta que haya dataset de
   evaluación con qrels, o se habilita antes?
4. ¿El extractor causal puede ser el mismo modelo del juez de entidades de
   MGR-05 o se separan por costo/privacidad?
5. ¿La consulta causal expone `counterfactual` en la v1 o solo
   `why`/`consequences`?
6. ¿Se corrige el drift de `api-contract.md:13` (dice que ningún binding
   expone GraphRAG; 4 lo exponen) en la tarea de docs del próximo batch?

## 10. Verificación

```bash
cargo nextest run --profile audit -p vantadb --test graphrag_test  # 13 passed
cargo nextest run --profile audit -p vantadb --lib graphrag         # 2 passed
cargo fmt --check                                                  # exit 0
cargo clippy -p vantadb --all-targets -- -D warnings                # exit 0
node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs  # 0 rotos / all clear
pwsh scripts/validate-docs-coverage.ps1                             # 0 gaps
target\release\examples\graphrag_bench.exe 3000 100                 # pins asserted, exit 0 (2026-12-22)
```

El bench es la medición de release: sus pins son la referencia y no se
re-pinnean acá (la corrida de esta sesión los reprodujo sin cambios).

## 11. Fuentes

Verificadas en el repo (2026-12-22): `src/graphrag/*`, `src/sdk/builder.rs`,
`tests/graphrag_test.rs`, `benchmarks/graphrag_bench.rs`,
`docs/dev/architecture/adr/ADR-0070-governance-placement.md`,
`docs/dev/research/mgr-05-entity-resolution.md`,
`docs/dev/research/gobernanza-validacion-proyecto.md` (AM2.1),
`vanta-memory/src/core/memory_event_log/mod.rs`,
`evals/results/locomo_official_fixed_multi_hop.json`,
`.opencode/rules/api-contract.md`.

Externas — **[NO VERIFICADO: sin red en esta sesión]** (web search 402):
LoCoMo (`arXiv:2504.19413` es la referencia que cita el propio JSON de
resultados; el paper es de Mem0), GraphRAG-Bench (`arXiv:2506.02404`, citado
en `Backlog.md:517`), HippoRAG, ActMem, MAGMA y DRIFT. No se afirma nada
sobre su contenido; la decisión de §8 no depende de ellas.
