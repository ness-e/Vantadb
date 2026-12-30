---
title: "FIND-672 — plan de medición: justicia de la comparación, perfilado y brecha vs sqlite-vec"
kind: research
status: active
description: "Auditoría de justicia de la comparación, mapa de etapas del pipeline, hipótesis de la pérdida de calidad y plan/tareas de medición con la herramienta de perfilado elegida para Windows."
tags: [research, performance, benchmarks, profiling, find-672]
---

# FIND-672 — plan de medición

> **Alcance de este documento.** Investigación y especificación, sin ejecutar optimizaciones ni benchmarks largos. Distingue **medido** (número reproducido de un artefacto del repo) de **estimado** (inferencia de lectura de código, etiquetada `potential impact`). No toca `Backlog.md` ni `plans/**`.

---

## §1 — Justicia de la comparación (auditoría de asimetrías)

### 1.1 La fila `FIND-672` tiene dos mitades con estados muy distintos

La fila (`docs/dev/Backlog.md:574`) afirma dos cosas:

1. **Brecha de latencia (§24):** VantaDB más lento en `put` puntual (`2.98` vs `0.21 ms`) y lectura híbrida pequeña (`7.05` vs `1.83 ms`). → **medido y correcto**, coincide dígito a dígito con `docs/user/operations/BENCHMARKS.md:3461-3462`.
2. **Brecha de calidad (§21):** `-2.2 pp` nDCG@10 híbrido "por tokenizador sin stemming", `0.6317` vs `0.6626` ante "FTS5 Porter". → **no reproducible con el benchmark citado** (ver §1.3).

### 1.2 Comparación §24 (latencia) — veredicto: **parcial**

El harness `benchmarks/agent_memory_vs_sqlite_lancedb.py` es honesto y documenta sus límites, pero tiene asimetrías reales que pueden inflar la brecha:

| # | Asimetría | Evidencia | Efecto sobre la brecha |
|---|---|---|---|
| A1 | **Durabilidad del `put`.** sqlite-vec usa WAL + `synchronous=NORMAL` (sin `fsync` por commit); VantaDB usa su ack por defecto (Fjall). | `agent_memory_vs_sqlite_lancedb.py:233-234` (`PRAGMA journal_mode=WAL; synchronous=NORMAL`); el propio doc lo admite: "not certified as durability-equivalent" (`BENCHMARKS.md:3438-3440`) | Favorece a sqlite-vec en `put`. **No medido** cuánto fsync/sync hace VantaDB por `put` — es el sospechoso nº 1 de los `2.98 ms`. |
| A2 | **Presupuesto de candidatos.** VantaDB usa `hybrid_candidate_budget(top_k=5)` = **32 candidatos/rama**; sqlite-vec usa exactamente **5/rama**. | VantaDB: `src/sdk/search/fusion.rs:23-31` + `src/search_profile.rs:23-30` (`CANDIDATE_MULTIPLIER=4`, `MIN=32`) → `5×4=20 → clamp(32)`. sqlite-vec: `agent_memory_vs_sqlite_lancedb.py:38-39` (`TOP_K=5`, `CANDIDATES=TOP_K=5`) | Favorece a sqlite-vec en lectura: VantaDB puntúa/fusiona 6.4× más candidatos. |
| A3 | **Materialización de resultados.** LanceDB materializa filas completas (incl. vectores); VantaDB materializa `metadata` dict. | `agent_memory_vs_sqlite_lancedb.py:711` ("LanceDB materializes full rows including vectors") | Favorece a VantaDB frente a LanceDB (no frente a sqlite-vec). |
| A4 | **Fusión RRF.** VantaDB nativa; sqlite-vec en Python (harness); LanceDB `RRFReranker`. | `agent_memory_vs_sqlite_lancedb.py:161-168`, `:321`, `:363-364` | Favorece a VantaDB (fusión nativa vs Python). |
| A5 | **Tokenizador del brazo texto.** VantaDB default `lowercase-alnum`; FTS5 default `unicode61`. **Ninguno hace stemming** (ver §1.4). | `src/text_index.rs:22,467`; `agent_memory_vs_sqlite_lancedb.py:248-250` (FTS5 **sin** `tokenize='porter'`) | Neutro para latencia; relevante para calidad (ver §3). |

**Sobre el sesgo citado en la fila.** La fila afirma "la sonda concurrente de SQLite usa `timeout=0.05s` sin WAL". **Esto es falso en el código actual:** `SQLITE_BUSY_TIMEOUT_SECONDS = 5.0` (`:43`), `timeout=5.0` (`:222`) y `PRAGMA journal_mode=WAL` (`:233`) ya están presentes, y el doc §24 ya lo documenta (`BENCHMARKS.md:3433-3434`). El "brazo adicional justo con WAL + `busy_timeout=5000`" que pide la Acción **ya existe** en HEAD. La brecha de latencia no se explica por esa configuración — se explica (o no) por A1/A2.

### 1.3 Comparación §21 (calidad) — veredicto: **justa, pero la afirmación de la fila no proviene de ella**

`benchmarks/beir_recall_bench.py` **es vector-only**: mide `db.search(query_vector=...)` (`beir_recall_bench.py:302`) contra `vec0` exacto (`:340-343`). No hay `text_query`, no hay BM25, no hay tokenizer, no hay stemming. Por tanto **la tokenización no puede producir ningún delta en este benchmark.**

El resultado publicado es **empate exacto dígito a dígito**:

| Engine | recall@10 | nDCG@10 |
|---|---|---|
| exact kNN (numpy) | 0.7833 | 0.6451 |
| **VantaDB** | **0.7833** | **0.6451** |
| sqlite-vec 0.1.9 | 0.7833 | 0.6451 |

Fuente: `BENCHMARKS.md:1967-1971`. Los tres son exactos a 5 183 docs (`flat_threshold=10 000`), así que el empate es por construcción (`BENCHMARKS.md:1959,1973`).

**Conclusión:** los números `0.6317` / `0.6626` y "FTS5 Porter" **no aparecen en ningún benchmark ni resultado del repo** (grep exhaustivo de `0.6317`, `0.6626`, `Porter`, `fts5` → solo la propia fila de Backlog). La hipótesis "tokenizador sin stemming" es **una atribución errónea**: el benchmark citado es vector-only y reporta igualdad. La pérdida de `-2.2 pp` nDCG@10 híbrido **no está respaldada por medición alguna en el repo**.

> **`potential impact`:** o bien la afirmación se originó en un benchmark híbrido que ya no existe, o se confundió `0.6451` (nDCG@10 medido) con `0.6626` y se inventó el `0.6317`. No hay evidencia de una comparación híbrida BEIR SciFact vs sqlite-vec en el árbol actual.

### 1.4 La realidad de la tokenización (para §3)

- **VantaDB default:** `lowercase-alnum` — lowercase + tokens alfanuméricos, **sin stemming, sin stopwords** (`src/text_index.rs:22,444-470`).
- **VantaDB `advanced-tokenizer`:** tantivy `SimpleTokenizer + LowerCaser + AsciiFolding + Stemmer + StopWordFilter` — stemming Porter + stopwords **por defecto** (`src/tokenizer.rs:29-37,47-57`). Feature opcional (`Cargo.toml:171`).
- **sqlite-vec FTS5 en el harness:** `CREATE VIRTUAL TABLE terms USING fts5(...)` **sin** `tokenize='porter'` → tokenizer default `unicode61`, **sin stemming** (`agent_memory_vs_sqlite_lancedb.py:248-250`).

Ergo, en la configuración real de ambos harnesses **ninguno aplica stemming**. Si existiera un delta de calidad por tokenización, habría que medirlo con `advanced-tokenizer` activo **y** con FTS5 `tokenize='porter'` — nada de eso está en los benchmarks actuales.

---

## §2 — Mapa de etapas del pipeline y puntos de medición

El hot path de búsqueda híbrida es `search_impl` (`src/sdk/search/mod.rs:206`). Ruta live `(Some(text), true, _)` en `mod.rs:442-492`:

```
search_impl (mod.rs:206)
├─ validate_namespace / validate_metadata / validate_vector (mod.rs:212-217)   [etapa 0, overhead fijo]
├─ resolve_search_profile / resolve_weights / search_mode / trimmed_text_query  [etapa 1, planner]
├─ hybrid_candidate_budget(top_k, candidate_k)  → 32/rama (fusion.rs:23-31)
├─ lexical_search (BM25)        → record_text_lexical_query_measured          [etapa 2]
├─ vector_memory_search (HNSW/FLAT)  → (sin histograma por rama hoy)          [etapa 3]
├─ fuse_rrf_impl_weighted (RRF) → solo `tracing::debug!`                      [etapa 4]
└─ hits.truncate(top_k)         → record_hybrid_query_measured(started.elapsed) [etapa 5, total]
```

### Instrumentación ya existente (`src/metrics/core/mod.rs`)

| Etapa | Métrica / counter | Dónde se registra | Cobertura |
|---|---|---|---|
| Total híbrido | `record_hybrid_query_measured` → histograma `HYBRID_QUERY_LATENCY_MS` + `hybrid_candidates_fused` | `mod.rs:490` | ✅ medido (sub-ms correcto, FIND-1007) |
| Léxica | `record_text_lexical_query_measured` → `TEXT_LEXICAL_QUERY_LATENCY_MS` + `text_candidates_scored` | `src/metrics/core/mod.rs:235-245` | ✅ medido |
| Postings cache | `record_text_postings_cache_probe` (hit/miss/invalidación) | `src/metrics/core/mod.rs:253-265` | ✅ contadores |
| Routing vector | `record_vector_index_routing` (Flat/IVF/HNSW) | `src/metrics/core/mod.rs:372-382` | ✅ contador |
| **Vector (rama densa)** | **sin histograma propio** | — | ❌ hueco |
| **RRF (fusión)** | **solo `tracing::debug!`** (`fusion.rs:120,137`) | — | ❌ hueco |
| **Put single-record** | **sin histograma por-record** (solo rebuilds: `record_ann_rebuild`, `record_text_index_rebuild`) | `src/metrics/core/mod.rs:160-177` | ❌ hueco (clave para el `2.98 ms` de §24) |

### Puntos de medición propuestos (por etapa)

| ID | Etapa | Instrumento propuesto | Tipo |
|---|---|---|---|
| P0 | Overhead de validación + planner | `#[tracing::instrument]` ya en `search_impl` (`mod.rs:205`); span hijo para validación | span |
| P1 | BM25 lexical | ya existe; añadir label `candidates_scored` | histograma existente |
| P2 | Vector (HNSW/FLAT) | **nuevo** `record_vector_query_measured` (análogo al léxico) | histograma |
| P3 | RRF fusión | **nuevo** `record_rrf_fusion_measured` (duración + nº candidatos) | histograma |
| P4 | Put single-record | **nuevo** `record_put_measured` con desglose `index_update` vs `fsync` vs `serialization` | histograma |
| P5 | Overhead PyO3 (conversión de argumentos) | en el harness Python: temporizar `put`/`search` ya lo incluye; aislar el coste del binding con una llamada no-op | bench Python |

**Nota (FIND-1007):** todo histograma nuevo debe usar la variante `_measured` (duración `Duration`), no `as_millis()`, para no publicar ceros sintéticos.

---

## §3 — Hipótesis de la pérdida de calidad y experimentos A/B

### 3.1 Hipótesis primaria: **la pérdida de calidad es un fantasma de atribución**

- El benchmark citado (`beir_recall_bench.py`) es vector-only y reporta **empate** (`BENCHMARKS.md:1970-1971`).
- Los números `0.6317`/`0.6626` no existen en ningún artefacto.
- **Antes de tocar el tokenizer, hay que reproducir (o refutar) la afirmación.** Es el experimento A/B nº 0 y bloquea todo lo demás.

### 3.2 Si el objetivo real es medir un híbrido BEIR SciFact (que hoy no existe)

Un híbrido justo exige simetría de tokenización y fusión:

| Vara | VantaDB | sqlite-vec |
|---|---|---|
| Brazo denso | `query_vector` (mismo embedding all-MiniLM-L6-v2) | `vec0` KNN |
| Brazo texto | BM25 con tokenizer configurable | FTS5 BM25 con `tokenize` configurable |
| Fusión | RRF nativa (k=60) | RRF en harness (k=60) |
| `top_k` | 100 (BEIR) | 100 |
| Candidatos/rama | 32 (o pin a un valor común) | pin a un valor común |

### 3.3 Experimentos A/B para aislar el delta de tokenización (solo si 3.1 no lo refuta)

Cada experimento fija **una** variable; el resto queda en default:

| # | Variable | VantaDB | sqlite-vec | Predicción si el delta es real |
|---|---|---|---|---|
| E1 | Basal híbrido | default `lowercase-alnum` | FTS5 default `unicode61` | ~0 delta (ambos sin stemming) |
| E2 | Stemming | `advanced-tokenizer` (Porter+stopwords, `src/tokenizer.rs:29-37`) | FTS5 `tokenize='porter'` | delta por stemming medible |
| E3 | Stopwords | `advanced-tokenizer` `remove_stopwords=false` | FTS5 `tokenize='porter unicode61 remove_diacritics 0'`… (aislar stopwords) | delta por stopwords |
| E4 | Folding/case | `AsciiFoldingFilter` on/off | FTS5 `tokenchars`/`separators` | delta por normalización |
| E5 | HNSW vs FLAT | `VANTADB_FLAT_THRESHOLD=0` (HNSW real) | n/a (vec0 exacto) | mide ANN fidelity, **no** tokenización |

Métrica de cierre de cada experimento: `nDCG@10` (y `recall@10`) con qrels SciFact, `top-k=100`, seed 42, mismas 300 queries, embeddings idénticos. Registrar tokenizer efectivo en el JSON.

**Decisión concreta que puede explicar el delta (si existiera):** el default VantaDB no hace stemming mientras FTS5-Porter sí. Pero como el harness actual **no** usa FTS5-Porter (`:248-250`), el delta atribuido "sin stemming" no se sostiene con el código vigente. La decisión real a evaluar es **si activar `advanced-tokenizer` por defecto para el brazo texto** — y eso es un cambio de calidad con coste de rebuild, no una "pérdida" medida.

---

## §4 — Herramienta de perfilado elegida + instalación en Windows

### 4.1 Matriz de opciones

| Herramienta | Windows nativo | Sin admin | Coste instalación | Uso |
|---|---|---|---|---|
| **samply** | ✅ (ETW) | ✅ | `cargo install --locked samply` (~min) | **CPU flamegraph + off-CPU (locks), Firefox Profiler UI** |
| cargo-flamegraph | ❌ (necesita `perf`/`dtrace`) | — | — | descartado en Windows |
| criterion / `cargo bench` | ✅ | ✅ | 0 (ya en repo `benches/`) | micro-benchmark estable, sin flamegraph |
| tracing-flame (spans) | ✅ | ✅ | añadir dep | flamegraph por spans (necesita feature) |
| VTune (Intel) | ✅ | ⚠️ instalador pesado | grande | hot-loop / SIMD fino |
| WPR/xperf (Windows ADK) | ✅ | ⚠️ (kernel events requieren admin; user-mode CPU no) | mediano | profiling sistema completo |
| `perf` vía WSL2 | ❌ (solo procesos Linux dentro de WSL) | — | WSL2 completo | **no** sirve para el binario nativo Windows/PyO3 |

### 4.2 Recomendación para esta máquina

**`samply`** — es el único profiler de CPU que (a) funciona nativo en Windows, (b) no requiere admin, (c) resuelve símbolos Windows (Microsoft Symbol Server preconfigurado), y (d) captura muestras off-CPU (imprescindible para ver si el `2.98 ms` del `put` es un `fsync`/lock, no CPU).

Fuente (verificado): README oficial `github.com/mstange/samply` — "samply works on macOS, Linux, and Windows", "On Windows, you can use `samply record -a`", Microsoft Symbol Server preconfigurado.

### 4.3 Secuencia de instalación exacta (sin admin)

```powershell
# Opción A — binario precompilado (más rápido):
powershell -ExecutionPolicy Bypass -c "irm https://github.com/mstange/samply/releases/download/samply-v0.13.1/samply-installer.ps1 | iex"

# Opción B — desde crates.io (requiere toolchain Rust, ya presente):
cargo install --locked samply
```

Perfil de build con símbolos (sin tocar código de producción — es config local del usuario `~/.cargo/config.toml`, o flag puntual):

```toml
# ~/.cargo/config.toml
[profile.profiling]
inherits = "release"
debug = true
```

Uso sobre el hot path Rust/PyO3 (el binario a perfilar es el build `release`+`debug` del binding):

```powershell
# 1. Perfilar la ruta put/search vía el harness (proceso Python → nativa PyO3):
samply record python benchmarks/agent_memory_vs_sqlite_lancedb.py --turns 1000 --targets vantadb --seed 23

# 2. Perfilar un test/bench Rust aislado (más limpio que pasar por Python):
cargo build --profile profiling -p vantadb
samply record cargo test -p vantadb --lib search -- --nocapture
```

`samply` abre el perfil en `profiler.firefox.com` (todo local hasta que decidas subirlo).

**Herramienta de micro-benchmark de respaldo (portable, sin C):** `criterion` vía `cargo bench` — ya existe infraestructura en `benches/` y es el baseline canónico (`docs/user/operations/BENCHMARKS.md` § Canonical P99 Baseline). Úsese para el A/B de candidatos (§5 M3) y para el before/after de cualquier optimización posterior (Regla 1: medir antes de optimizar).

---

## §5 — Tareas atómicas

Orden de ejecución = orden de dependencias (primero la puerta de justicia, luego perfilado, luego calidad).

| # | ID sugerido | Título | Zona | Esfuerzo | Depende de | Contrato de cierre |
|---|---|---|---|---|---|---|
| 1 | FIND-672-A | **Reproducir/refutar el `-2.2 pp` nDCG@10.** Re-run `beir_recall_bench.py` (vector-only) y confirmar empate; verificar que no existe ningún harness híbrido BEIR en el árbol. | calidad | 🟢 S (1-2h) | — | tabla nDCG@10 exact/vanta/sqlite-vec + veredicto "fantasma o real" |
| 2 | FIND-672-M1 | **Cuantificar el sesgo de durabilidad del `put` (§24).** Medir si VantaDB `put` hace `fsync`; añadir brazo sqlite `synchronous=OFF` y re-medir `put` p50/p95/p99. | benchmark | 🟢 S (2-3h) | — | tabla put p50/p95/p99: Vanta vs sqlite(WAL/NORMAL) vs sqlite(WAL/OFF) + bool "Vanta put fsyncs?" |
| 3 | FIND-672-M2 | **Perfilar la ruta corta single-record `put`** (los `2.98 ms`) con `samply`. | perfilado | 🟠 M (0.5d) | M1, §4 | flamegraph con desglose fsync / index-update / serialización |
| 4 | FIND-672-M3 | **Perfilar la lectura híbrida** (los `7.05 ms`) y desglosar por etapa lexical/vector/RRF/materialización (P0–P5). | perfilado | 🟠 M (0.5d) | M2 | desglose por etapa con % del total |
| 5 | FIND-672-M4 | **A/B de presupuesto de candidatos.** Re-run §24 con `candidate_k` pin a 5 (Vanta) y a 32 (sqlite) para aislar la asimetría A2. | benchmark | 🟢 S (2h) | — | delta de latencia atribuible al presupuesto |
| 6 | FIND-672-Q1 | **Construir (si M1/A no refutan) un brazo híbrido BEIR SciFact** denso+BM25+RRF simétrico vs sqlite-vec vec0+FTS5. | calidad | 🔴 L (1-2d) | A | nDCG@10 híbrido Vanta vs sqlite, tokenizer registrado |
| 7 | FIND-672-Q2 | **A/B de tokenización (E1–E4).** default vs `advanced-tokenizer` vs FTS5-porter, una variable por vez. | calidad | 🟠 M (0.5-1d) | Q1 | delta nDCG@10 por decisión de tokenizer |

**Notas de esfuerzo/prioridad:** M1 y M4 son baratos y no requieren perfilado — son la vía rápida para saber si la brecha de latencia es real o es durabilidad+presupuesto. M2/M3 son los que producen el flamegraph que pide el owner. A y Q1/Q2 son la puerta de la calidad: si A confirma el empate, Q1/Q2 solo se ejecutan si el owner decide *añadir* una evaluación híbrida nueva (decisión de alcance, ver §6).

---

## §6 — Qué se decide según el resultado

### Si la brecha de latencia (§24) es real (tras M1+M2)

- **Es durabilidad (A1):** VantaDB paga `fsync` por `put` mientras sqlite-vec no. Decisión: alinear el contrato (o ambos `fsync`, o documentar que §24 mide ack de API, no durabilidad) — **no es una regresión de CPU**. Mover a `vanta-arch` (política de durabilidad) y re-documentar §24.
- **Es presupuesto de candidatos (A2, M4):** decisión de producto sobre `MIN_CANDIDATE_BUDGET=32` para `top_k=5`; posible tuning del clamp. No es "pérdida" sino configuración.
- **Es CPU real en `put`/`search` (M2/M3):** recién ahí se perfilan hot loops y se proponen `#[inline]`/SIMD (delegar implementación a la fase siguiente; este doc solo lo habilita).

### Si la brecha de calidad (§21) es real (solo si A **no** refuta, o tras Q1)

- **El delta aparece solo con stemming (Q2-E2):** la decisión concreta es activar `advanced-tokenizer` por defecto. Conlleva rebuild de índice de texto (`v3→v4`, `CHANGELOG.md:1337`) — decisión de arquitectura/release, no de tuning. Delegar a `vanta-arch` + `vanta-lead`.
- **El delta no aparece:** cerrar la mitad de calidad de FIND-672 como fantasma de atribución (corrección de la fila del Backlog, trabajo del owner).

### Si la comparación es injusta (§1)

- Corregir el harness para simetría (candidatos, durabilidad, tokenizer registrado en el JSON) **antes** de volver a publicar números. La corrección de `BENCHMARKS.md` §24 es manual (precedente documentado en `competitive_bench.py:1143-1150`).

---

## Anexo — Verificaciones

- `cargo test -p vantadb --lib search 2>&1 | tail` — no ejecutado en esta fase (fase siguiente); la lectura de código es la única base de este documento.
- Fuentes citadas con `archivo:línea` en cada afirmación; los números de §24/§21 provienen de `BENCHMARKS.md` (artefacto publicado), los de configuración de lectura directa del código HEAD.
