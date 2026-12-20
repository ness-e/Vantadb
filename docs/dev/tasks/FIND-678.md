---
title: "FIND-678: GraphRAG bench con Support-Recall@k de soporte oro computable"
kind: task
status: in-progress
description: "benchmarks/graphrag_bench.rs registra la adyacencia que el propio generador escribe y pregunta multi-hop con soporte oro = camino más corto X→Y, midiendo |retrieved(k) ∩ soporte| / |soporte| a hops 0/1/2/3 junto a latencia, con pin que hace fallar el bench si el recall baja."
id: FIND-678
type: feature
---

# FIND-678: GraphRAG bench con Support-Recall@k de soporte oro computable

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-20-backlog-codigo-workspace-8.md` (Task 12, wave 2)
- **Fuente:** Backlog `FIND-678` (fila del plan workspace 8; `docs/dev/Backlog.md:485`)
- **Esfuerzo:** 🟠 3-5d (Appetite 3d)
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (bench/example) + task file
- **Turns estimados:** 15-30
- **Medición:** `cargo run --release --example graphrag_bench -- 3000 100` → antes: `174.308 s / 17.2 nodos/s` y `p50 hops=2 1.418 vs 0.866 ms RAG` (`docs/user/blog/graphrag-benchmark.md:87`, `BENCHMARKS.md:4250`), sin ninguna línea de support recall · al cerrar (2026-12-20, esta máquina): `index 3.392 s (884 nodes/s)` · `rag p50 0.743 vs graphrag p50 0.936 ms` · `support_recall@20 hops0..3 = 0.2500 / 0.3025 / 0.3025 / 0.3025` (pins asserted) · `reach@100 = 0.2500 / 0.5050 / 0.7550 / 0.7550` (pins asserted) · exit 0.
- **Creado:** 2026-12-20
- **last-synced:** 2026-12-20
- **Estado:** ✅ COMPLETED COMPLETED (task status; no confundir con el estado de ejecución C0 de la recitation)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Nadie importa el example (binario `[[example]]`): `Cargo.toml:627-629` lo registra. Lo citan `benchmarks/README.md:150`, `docs/user/operations/BENCHMARKS.md:4250`, `docs/user/blog/graphrag-benchmark.md`, `docs/index.md:1302`, `docs/user/index.md:32`, `llms.txt:174`, `docs/dev/master-index.md:196`, el plan file (`:55`, `:352-374`) y `docs/dev/Backlog.md:485`. |
| Callees | `vantadb::graphrag::pipeline::GraphRagPipeline` (`src/graphrag/pipeline.rs:7`) · `vantadb::{Embedded, MemoryInput}` · `serde_json` · `tempfile`. |
| Implicaciones | Ningún contrato público cambia: es un example de bench. No toca `src/**`. Los números publicados en `BENCHMARKS.md §29` y el blog quedan desactualizados (fuera de la zona exclusiva → deuda para el orquestador). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `benchmarks/graphrag_bench.rs` (427 L) · `src/graphrag/pipeline.rs` · `src/graphrag/retrieve.rs` · `src/graphrag/expand.rs` · `src/graphrag/seed.rs` · `src/graphrag/context.rs` · `Cargo.toml:608-647` · `.opencode/references/clean-code-clean-architecture.md` (Apéndice V) · `.opencode/references/definition-of-done.md` · `docs/user/operations/BENCHMARKS.md:4248-4252`.
- **Referencias hacia dentro (imports/dependencias):** `vantadb::graphrag::pipeline::GraphRagPipeline`, `vantadb::{Embedded, MemoryInput}` (SDK), `serde_json` y `tempfile` (dev-deps del crate raíz); `std` only para el resto.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n 'graphrag_bench|graphrag-benchmark'` → `Cargo.toml:628-629` · `benchmarks/README.md:150` · `BENCHMARKS.md:4250` · `docs/user/blog/graphrag-benchmark.md:32-46` · `docs/index.md:1302` · `docs/user/index.md:32` · `llms.txt:174` · `docs/dev/master-index.md:196` · plan file · `Backlog.md:485` · snapshots históricos de avance. Ninguno importa el código.
- **Veredicto impacto:** **bajo** — único archivo de código tocado: un example de bench. Sus consumidores son documentos que citan sus números, no código.

## Contrato

"`cargo run --release --example graphrag_bench -- 3000 100` imprime y publica en el JSON (`GRAPHRAG_BENCH_OUT`) `support_recall@k` por hop 0/1/2/3 (k = `GraphRagPipeline::retrieval_top_k`, soporte oro = camino más corto X→Y calculado del mismo generador de aristas) junto a la latencia, y el proceso **falla** (exit ≠ 0) si un valor medido baja del pin; `cargo test -p vantadb --example graphrag_bench` pasa 4/4; `cargo clippy -p vantadb --all-targets -- -D warnings` y `cargo fmt --check` limpios."

## Spec (SDD — decisiones por evidencia)

La tarea agrega lógica nueva en un example (no agrega símbolo público al crate: todo es `fn` privada de `benchmarks/graphrag_bench.rs`), pero las decisiones de medición se documentan igual porque fijan qué número significa qué:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Qué es `k` | A: `retrieval_top_k` (20) / B: `seed_k` (10) / C: `max_expansion_nodes` (100) | A | ✅ decidido-por-evidencia: `@k` debe ser el contexto que recibe el modelo, y `retrieve_and_rank` trunca a `retrieval_top_k` (`src/graphrag/pipeline.rs:163`, `:98`) |
| 2 | Qué es `retrieved` | A: ids de `GraphRagResult.nodes` / B: set expandido `visited` | A | ✅ decidido-por-evidencia: `visited` no se expone (`GraphRagResult` solo tiene `nodes`, `edges`, `context_text`, `stats`: `pipeline.rs:49-54`); `nodes` es el top-k rankeado |
| 3 | Soporte oro | A: camino completo X..Y con extremos / B: sin el seed X | A | ✅ decidido-por-evidencia: soporte = documentos de evidencia necesarios; incluir X deja un piso medible en hops=0 y hace comparables los hops |
| 4 | Cómo se elige Y | A: primer nivel a profundidad 3, prefiriendo topic distinto / B: cualquier nodo a distancia ≥3 / C: y al azar | A | ✅ decidido-por-evidencia: un Y del mismo topic es vectorialmente casi idéntico a X y el seed search lo trae gratis (trivializa); B deja caminos de largo variable (recall no comparable); C es no determinista |
| 5 | De dónde sale la adyacencia | A: la registra el generador al escribir cada arista / B: re-leer del engine | A | ✅ decidido-por-evidencia: misma fuente que escribe (no se puede desincronizar), cero lecturas extra, sin cambiar la secuencia RNG |
| 6 | Query | A: texto+vector del propio seed X / B: pregunta parafraseada por LLM | A | ✅ decidido-por-evidencia: determinista, offline, y no filtra el target en el texto (B necesita modelo y puede leakear) |
| 7 | Cuándo se enforcea el pin | A: solo en la escala pineada (3000/100) / B: siempre | A | ✅ decidido-por-evidencia: el bench acepta `<nodes> <queries>` por argv y otros tamaños son otro experimento; el pin se mide en la escala de la fila del plan |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - El bench corre en un hilo de 256 MB (`benchmarks/graphrag_bench.rs:166-172`): a 3000 nodos el stack por defecto desborda (AUDIT-04). No bajar ese stack.
  - Sin red y sin RNG externo: corpus LCG determinista; las preguntas también.
  - La secuencia de llamadas al RNG del corpus no cambia: si cambia, los números de latencia/tokens dejan de ser comparables con el baseline publicado.
  - El pin no puede degradarse a `println!`: un recall por debajo del pin debe dar exit ≠ 0.
  - El soporte oro no puede contener ids ajenos al corpus y cada salto del camino debe ser una arista real del generador (test unitario).
  - Ningún cambio fuera de `benchmarks/graphrag_bench.rs` y este task file.
- **Comandos de verificación:** `cargo test -p vantadb --example graphrag_bench` → `4 passed` · `cargo run --release --example graphrag_bench -- 3000 100` → exit 0 con `support_recall` impreso y pinneado · `cargo clippy -p vantadb --all-targets -- -D warnings` → limpio · `cargo fmt --check` → limpio.
- **Deuda pendiente:** `BENCHMARKS.md §29` y `docs/user/blog/graphrag-benchmark.md` citan los números previos y no se actualizan acá (fuera de la zona exclusiva); el token counting sigue siendo un proxy por whitespace.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-678: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | Siguiente tarea del plan file (FIND-680) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | `cargo test -p vantadb --example graphrag_bench` 4/4 + corrida `3000 100` con `support_recall` por hop y pin assertado (exit 0) |
| **Commit** | Commit atómico, conventional commit, verificación mecánica re-ejecutada |
| **Release** | N/A (bench, sin release) — justificado |

## Herramientas necesarias

- Terminal Rust (`cargo check/clippy/fmt/test`, `cargo run --release --example graphrag_bench`)
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP):** `campaign-executor`, `progreso` (base) · `performance-optimization` (policy pin: la tarea es medición de performance) · `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`, `doubt-driven-development` (lifecycle BUILD). 8 cargadas, `sdpVersion: v3`.

## Investigation Notes

- **El "chain" intra-tema del generador nunca dispara con 8 topics:** `next = i + 1` solo pasa el filtro `next % n_topics == topic` si `n_topics == 1` (imposible que `i+1 ≡ i (mod 8)`). La cadena intra-tema real es el **hub** `i → i+8`, que solo existe para `i % 8 == 0` (topic 0). Medido en la corrida: `path edges: related=0`. No se corrige acá (cambiaría el corpus y invalidaría la comparación con el baseline de latencia): queda como deuda declarada.
- **Qué mide y qué no:** Support-Recall mide la cobertura del contexto top-k, no la calidad de la respuesta; no hay LLM ni juez. El token counting sigue siendo proxy por whitespace.
- **No trivialización:** Y se elige a profundidad exactamente 3 (BFS) y prefiriendo topic distinto al seed, así que ni el seed search vectorial ni un hop lo alcanzan; hops 0/1/2 quedan por debajo del largo del camino por construcción.
- **Premisa medida (Paso 0, no re-derivada):** el bench previo NO medía Support-Recall ni comparaba `vector_only` vs `hybrid_rrf` (el pipeline no tiene knob de modo: `src/graphrag/pipeline.rs:7-23`); los datasets 2Wiki/MuSiQue/GraphRAG-Bench no están en el repo.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — no aplica: example offline, sin input externo, sin red, sin datos de usuario, sin dependencias nuevas. Justificado.
- [x] **PERFORMANCE** — aplica: el archivo es un bench. Baseline = corrida pre-cambio de `cargo run --release --example graphrag_bench -- 3000 100` (registrada en `Medición`). El cambio no toca el hot path del engine (`src/**` intacto): agrega trabajo de medición al harness, acotado a `m` preguntas × 4 hops.

## Steps

### Step 1: Corpus registra su propia adyacencia
- **Archivos:** `benchmarks/graphrag_bench.rs`
- **Acción:** `build_corpus` devuelve `Corpus { ids, contents, vectors, out_edges }` registrando cada arista en el mismo punto donde se escribe al DB (misma secuencia RNG). Sin test de DB: los tests puros cubren el BFS.
- **Verify:** `cargo check -p vantadb --example graphrag_bench`
- **Estado:** ✅ COMPLETED

### Step 2: Camino dorado X→Y computable del generador
- **Archivos:** `benchmarks/graphrag_bench.rs`
- **Acción:** BFS con padres sobre `out_edges`, primer nivel a `GOLDEN_MIN_HOPS`, preferencia por topic distinto al seed; `walk_back` reconstruye camino + labels. Tests: camino real, preferencia cross-topic, determinismo.
- **Verify:** `cargo test -p vantadb --example graphrag_bench`
- **Estado:** ✅ COMPLETED

### Step 3: Support-Recall@k por hop 0..3 + latencia
- **Archivos:** `benchmarks/graphrag_bench.rs`
- **Acción:** reemplaza el sweep de latencia por hop por uno que mide, para cada hop en `[0,1,2,3]`, `support_recall(retrieved, support)` y latencia (p50/p95/media) sobre las mismas preguntas; reporta cobertura de tipos de arista (`related/hub/misc`) y soporte medio.
- **Verify:** `cargo run --release --example graphrag_bench -- 300 20`
- **Estado:** ✅ COMPLETED

### Step 4: JSON + pins + assert
- **Archivos:** `benchmarks/graphrag_bench.rs`
- **Acción:** bloque `support_recall` en el JSON (`k`, `k_source`, `by_hops`, `pins`, `pins_enforced`, `path_edge_kinds`) y `check_pins` que devuelve `Err` (exit ≠ 0) si un hop baja del pin. Test: pin igual pasa, pin con recall menor falla, hop pinneado ausente falla.
- **Verify:** `cargo test -p vantadb --example graphrag_bench`
- **Estado:** ✅ COMPLETED

### Step 5: Corrida a escala de la fila + pins finales + verificación + commit
- **Archivos:** `benchmarks/graphrag_bench.rs`, `docs/dev/tasks/FIND-678.md`
- **Acción:** correr `cargo run --release --example graphrag_bench -- 3000 100` dos veces, pinear lo medido en `SUPPORT_RECALL_PINS`, verificar fmt/clippy/tests, review P2-01 y commit local.
- **Verify:** `cargo run --release --example graphrag_bench -- 3000 100` → exit 0 con `support_recall pins (asserted): hops=0>=0.2500 hops=1>=0.3025 hops=2>=0.3025 hops=3>=0.3025` y `support_reach pins (asserted): hops=0>=0.2500 hops=1>=0.5050 hops=2>=0.7550 hops=3>=0.7550`
- **Resultado:** 4 corridas completas; las 4 coinciden exactamente en recall y reach (deterministas). Check negativo verificado: con un pin temporal en `0.9900` el bench terminó `exit code: 1` con `Support-Recall@k regressed at hops=2: measured 0.3025 < pinned 0.9900`.
- **Estado:** ✅ COMPLETED

## Dependencias

- Task 9: FIND-677 (wave 1) — no comparte fichero; ya está en progreso por otro carril.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `doubt-driven-development` **DEGRADADO** — este entorno no expone tool `subagent` ni permite lanzar `vanta-review`/`vanta-audit` desde el carril; la revisión adversarial corre en el mismo contexto con separación forzada ARTIFACT (el diff) + CONTRACT (sin pasarle mis conclusiones). Se declara **no independiente** y con waiver, no como review P2-01 completo.
- **Premisa (H-07):** **confirmada en lo estructural, refutada en el número** — `git show HEAD:benchmarks/graphrag_bench.rs | Select-String 'support_recall|Support-Recall'` → 0 hits (el bench previo no medía la métrica); la `Medición` de la fila (`174.308 s / 17.2 nodos/s`, `p50 1.418 vs 0.866 ms`) NO se reproduce en esta máquina: `index 3.392 s (884 nodes/s)` y `p50 0.743 vs 0.936 ms`. El número de la fila es histórico (blog 2026-08-05, otra máquina y otro engine).
- **Enfoque:** el soporte oro sale del mismo generador (adyacencia registrada al escribir cada arista) con BFS de camino más corto; el target se elige a profundidad 3 y cross-topic para que ni el seed search ni 1 hop lo alcancen; el pin cubre @k y reach, así que una regresión de ranking o de expansión falla.
- **Cómo se probó:** 4 unit tests puros (`cargo test -p vantadb --example graphrag_bench` → 4/4), 5 corridas completas a 3000/100 (exit 0, valores idénticos), check negativo con pin temporal 0.9900 → `exit code: 1` con el mensaje de regresión, `cargo clippy -p vantadb --all-targets -- -D warnings` y `cargo fmt --check` limpios.
- **Checklist anti-hábitos tóxicos** (contrato de comportamiento):
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (llama la atención: `validate-docs-coverage.ps1` exit 1 por gaps preexistentes ajenos al diff; OCR no ejecutable en este entorno).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Cobertura SDP: las 8 skills devueltas por `campaign_discover_skills_v2` se cargaron, incluido el `pinned` `performance-optimization`.
- **Findings de la ronda adversarial (clasificados):**
  1. **Valid + actionable (corregido):** el conteo de tipos de arista usaba `_ => misc`, que funde cualquier label nuevo en "misc" en silencio → `BTreeMap<&str, usize>` por label.
  2. **Valid + actionable (corregido):** `pins_enforced` solo miraba `n` y `m`, pero el tercer argumento (`edges_per_node`) cambia el grafo → `PINNED_EDGES_PER_NODE`.
  3. **Valid trade-off (documentado):** `support_recall@k` es plano desde hop 1 porque el ranking top-20 satura; no es un defecto del harness (es el hallazgo) y la regresión de expansión la cubre el pin de `reach`.
  4. **Valid trade-off (documentado):** los pins solo valen a la escala medida; el JSON publica `pins_enforced` y otras escalas se imprimen sin pin.
  5. **Noise:** `support_sizes: Vec<f64>` asigna de más; se reusa `mean`. Sin cambio.
- **Veredicto:** ✅ approve **degradado** (waiver: no hay revisor independiente disponible en este entorno; el orquestador debe escalar a review P2-01 real si lo exige).

## Notas

- `<k>` es `retrieval_top_k` (20 por default) y `retrieved` es el set de ids de `GraphRagResult.nodes`: el bench mide el contexto que vería el modelo, no el set interno de expansión.
- El pin se enforcea solo en `3000 nodes / 100 queries / 2 edges por nodo` (la escala de la fila del plan): otras escalas son otro experimento y se reportan sin pin.
- **Resultado medido (2026-12-20, 5 corridas idénticas):** `support_recall@20` = `0.2500 / 0.3025 / 0.3025 / 0.3025` (hops 0..3) · `reach@100` = `0.2500 / 0.5050 / 0.7550 / 0.7550`.
- **Lectura:** hay **dos techos independientes**, y el bench ahora los separa:
  1. **Ranking (`@k`):** el top-20 se llena con 10 seeds + 10 nodos expandidos (`0.6·norm_seed + 0.3·hop_boost + 0.1·degree`, `src/graphrag/retrieve.rs:83`), así que la evidencia a 2-3 hops no entra al contexto aunque se haya visitado. De ahí que `@k` quede plano desde hop 1.
  2. **Expansión (`reach`):** `max_expansion_nodes = 100` se alcanza (`nodes_expanded_avg = 100.00`) antes de visitar el nodo a 3 hops: `reach` sube hasta hop 2 y ahí se queda.
  - Con `hops=0`, `@20 == reach == 0.25 = 1/4`: solo el seed está en el soporte, que es la calibración del métrico.
- **Determinismo:** corpus LCG, preguntas LCG-free (BFS), `HashSet` solo para pertenencia → 5 corridas con los mismos valores; solo varía la latencia (máquina compartida).
- **Fixture:** `path edges: hub=60 misc=240 related=0` → el camino usa hubs reales (0.6 hub por pregunta) y aristas random; la cadena `related` no existe con 8 topics (ver Investigation Notes).
- **Baseline de índice:** hoy `884 nodes/s` vs `17.2 nodes/s` documentados → el número publicado está viejo (hardware/engine distintos). No se actualiza acá: `BENCHMARKS.md §29` y el blog están fuera de la zona exclusiva.
- **Otras escalas:** `cargo run --release --example graphrag_bench -- 300 20` imprime `support_recall pins not enforced at this scale` y no falla.
