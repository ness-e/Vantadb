---
title: "MGR-11 - Señal temporal en el ranking de búsqueda: filtro hoy, decay solo con fórmula canónica"
kind: research
status: active
description: "El SDK rankea por relevancia (RRF) y aplica el tiempo como post-filtro; el decay por tipo ya existe opt-in en vanta-memory (MEMG-07/21). Este doc especifica la señal temporal del ranking, propone la fórmula para N-09, declara que el decay en el core espera GO (ADR-0028/0070) y mide el slice implementable sin fórmula: tie-break ordinal por valid_at bajo vista temporal explícita."
tags: [vantadb, memory, ranking, temporal, decay]
---

# MGR-11 - Señal temporal en el ranking de búsqueda

> **Origen:** fila `MGR-11` de `docs/dev/Backlog.md` (programa MGR, P49; AM3/AM5;
> «diseñar ranking temporal (no solo filtro `valid_at`), decaimiento por tipo con
> beta, ventanas/conteos/frecuencia. OS: evaluar REMem/Zep»). N-08 (ranking
> temporalmente consciente) y N-09 (fórmula de decaimiento) apuntan a este doc.

**Tesis del documento:** el core `vantadb` **ya tiene** la semántica temporal
correcta para lo que puede decidir sin política (filtros de vigencia + un
desempate ordinal determinista); el **decay con recencia** es política, ya vive
opt-in en `vanta-memory`, y moverlo al core antes de que N-09 tenga fórmula
canónica sería reabrir ADR-0028 con pesos inventados. El slice que sí se
implementa acá no necesita fórmula: ante scores iguales en una vista temporal
explícita, primero el estado que empezó a valer más tarde.

## 1. Premisa, re-medida

| Afirmación de la fila | Medición (2026-12-22) | Veredicto |
|---|---|---|
| `fusion.rs` rankea sin señal temporal | `rg -n "pub fn sort_hits" src/sdk/search/fusion.rs` → `537`; `rg -n "recency" src/sdk/search` → 0 | ✅ confirmada |
| El tiempo es post-filtro | `rg -n "is_valid_at" src/sdk/search` → `page.rs:471` (+ test `tests.rs:2860`); ventana en `page.rs:473-476`; supersesión en `:454-467` | ✅ confirmada |
| `beta` como parámetro de decay en search | `rg -n "prior_beta\|beta.*decay\|decay.*beta" src/sdk/search` → 0 (el literal `beta` aparece en payloads de test) | ✅ confirmada (con la salvedad del literal) |
| El core no reusa la política de memoria | `rg -n "retention_factor\|DecayPolicy" src` → 0 | ✅ confirmada |

## 2. Estado medido de la superficie temporal

| Superficie | Qué hace | Dónde |
|---|---|---|
| Filtros del request | `as_of_ms` (punto), `valid_window` (solape), `exclude_superseded`, `min_confidence`, cuarentena | `src/sdk/serialization/vector_types.rs:122-154`; aplicación `src/sdk/search/page.rs:443-486` |
| Predicado de vigencia | `valid_at_ms <= t < invalid_at_ms` (fin abierto = `None`) | `src/sdk/types/record.rs:559-565` (`is_valid_at`), `:570-572` (`validity_overlaps`) |
| Campos temporales del record | `created_at_ms`, `updated_at_ms`, `expires_at_ms`, `superseded_at_ms`, `valid_at_ms`, `invalid_at_ms`, `last_validated_at_ms`, cuarentena | `src/sdk/types/record.rs:448-523` |
| Ranking del core | RRF por rank + pesos por modalidad + boost de entidad; desempate `key` → `node_id` | `src/sdk/search/fusion.rs:187-220,254-267,537-545` |
| Dilución por post-filtro | la ventana de fetch se duplica (hasta `MAX_PAGE_WINDOW`) cuando un selector puede acortar la página | `src/sdk/search/page.rs:413-427,436-519` |
| Decay por tipo (política) | `R = 2^(−age/half_life)` por `MemoryType`, semi-vidas declaradas | `vanta-memory/src/core/record/lifecycle.rs:125-208` |
| Ranking compuesto (política) | `w_rel·rel + w_rec·R + w_imp·importance`, opt-in, pesos 500/300/200‰ | `vanta-memory/src/core/record/scoring.rs:1-145` |
| Consumidor del compuesto | auto-recall opt-in con `now_ms` inyectado | `vanta-memory/src/core/hooks/auto_recall.rs:470-503,974-983` |
| Decay Bayesiano (eviction, no search) | `α/(α+β)` con `α=α₀+hits`, `β=β₀+segundos` | `src/eviction.rs:78-154` (feature `bayesian_decay`, no default) |

**Lectura:** hay tres modelos de «olvido» en el repo (semi-vida por tipo,
Beta-Binomial de eviction, filtros de vigencia) y ninguno corre en el ranking
del SDK. El core decide *qué es válido*; `vanta-memory` decide *qué es vigente*
(ADR-0070).

## 3. Qué falta (gap real)

1. **Orden dentro de la vista temporal.** Cuando dos hits empatan en score bajo
   `as_of_ms`/`valid_window`, el orden actual es alfabético por key: no expresa
   nada temporal. Es el único hueco que se puede cerrar sin fórmula ni pesos.
2. **Decay con recencia en el core.** Bloqueado por N-09 (fórmula), ADR-0028
   (rechazado en core) y ADR-0070 (política en `vanta-memory`, donde ya existe).
3. **Pre-filtro en el índice.** El índice vectorial no conoce `valid_at`; un ANN
   con filtro es un cambio de índice, no de ranking (fuera de esta tarea).
4. **Medición de relevancia temporal.** No hay qrels con juicios por instante.

## 4. Evidencia externa (verificada con fetch directo)

| Fuente | Lo que sostiene | URL |
|---|---|---|
| Zep / Graphiti | Grafo de conocimiento temporalmente consciente que sintetiza datos manteniendo relaciones históricas; supera a MemGPT en DMR (94.8% vs 93.4%) y mejora LongMemEval hasta 18.5% con −90% latencia | <https://arxiv.org/abs/2501.13956> |
| REMem (ICLR 2026) | Índice offline en grafo híbrido que enlaza «gists» y hechos con conciencia de tiempo + recuperación agentica online; +3.4% recolección episódica y +13.4% razonamiento vs Mem0/HippoRAG 2 | <https://arxiv.org/abs/2602.13530> |
| MemGPT | Memoria jerárquica gestionada como SO: el contexto es una política de movimiento entre niveles, no un score único | <https://arxiv.org/abs/2310.08560> |
| Generative Agents (Park et al.) | Recuperación = combinación ponderada de recencia + importancia + relevancia con normalización min-max | <https://arxiv.org/abs/2304.03442> |
| Mem0 | Memoria productiva con extracción/consolidación/recuperación; evalúa categorías temporales en LOCOMO | <https://arxiv.org/abs/2504.19413> |
| CrewAI Memory | `composite = sem·sim + rec·0.5^(age_days/half_life_days) + imp·importance`; defaults 0.5/0.3/0.2 y half-life 30d | <https://docs.crewai.com/en/concepts/memory> |

**No verificado:** N-08 afirma «R@10 80%→37.5% en reasoning» por dilución del
post-filtro temporal (`docs/dev/backlog-notion.md:27`) sin cita en el repo; no se
pudo localizar la fuente. **[NO VERIFICADO]** — no se usa como evidencia acá.

**Qué sostiene y qué no la evidencia externa:** sostiene que la recencia es una
señal estándar del ranking de memoria (Park, CrewAI, Zep, REMem) y que el
pre-filtro importa; **no** sostiene que decaer en el core del SDK sea correcto
para VantaDB, donde la política ya vive en `vanta-memory` (ADR-0070).

## 5. Fórmulas candidatas

Notación: `s(h)` = score fusionado (RRF, positivo y libre de escala) ·
`t(h)` = `max(0, now_ms − updated_at_ms)` (fallback `created_at_ms`; timestamp
`0`/ilesible ⇒ `R=1`, «lo que no se puede envejecer no se olvida», precedente
`lifecycle.rs:192-195`) · `H` = semi-vida en ms (`H > 0`; validada en el boundary) · `R(h) = 2^(−t/H) ∈ (0,1]` ·
`w ∈ [0,1]`.

**(A) Gate multiplicativo (recomendada):**

```
s'(h) = s(h) · (1 − w + w·R(h))
```

- El factor vive en `[1−w, 1]`: solo **penaliza** antigüedad, nunca premia.
- Máxima promoción posible: `1/(1−w)` (con `w=0.3`, 1.43×): no puede invertir un
  orden de relevancia arbitrario, acota el daño de una recencia mal calibrada.
- `w=0` ⇒ identidad exacta (default apagado, byte-idéntico).
- O(n), un pass, determinista, no depende del conjunto (a diferencia del
  min-max): agregar un hit no cambia el score de los demás.
- Reusa la familia exponencial de MEMG-07 sin copiar `DecayPolicy`.

**(B) Aditivo normalizado (Park/CrewAI):**

```
s'(h) = (1−w)·norm(s(h)) + w·R(h)      norm = min-max sobre el conjunto
```

- Es el precedente más citado, pero exige min-max por query: el score de cada
  hit depende de todo el conjunto (no local) y en RRF (valores ~1/61) el rango
  se comprime: con `w` alto la recencia puede dominar la relevancia.
- Requiere segundo pass y un `norm` que hay que documentar como contrato.

**(C) Beta-Binomial (`eviction.rs`):**

```
score = (α₀ + hits) / (α₀ + hits + β₀ + segundos)
```

- Mezcla **frecuencia de acceso** con recencia; el record de search no tiene
  `hits` (el contador vive en `UnifiedNode.last_accessed`, no en el hit) →
  exigiría escribir por hit: exactamente la amplificación que ADR-0028 rechazó
  (`ADR-0028:62-71,107-112`). Es un modelo de *eviction* (quedarse o irse), no de
  ordenamiento. No aplicable hoy. Es el único `beta` de decaimiento del repo
  (`prior_beta`, `eviction.rs:93-100`; el literal «beta» solo aparece en textos
  de test): `DecayPolicy` no tiene beta, así que «decaimiento por tipo con
  beta» de la fila se especifica acá como esta opción.

**(D) Sin fórmula (status quo):** solo filtros. Pierde la capacidad de expresar
«entre dos relevantes, el reciente».

**Comparación:**

| Criterio | A | B | C | D |
|---|---|---|---|---|
| Determinista y local | ✅ | ❌ (depende del conjunto) | ✅ | ✅ |
| `w=0` identidad | ✅ | ❌ identidad de score (el orden se preserva) | ❌ | ✅ |
| Acota la inversión de relevancia | ✅ `1/(1−w)` | ❌ | ❌ | n/a |
| Datos que exige | timestamps | timestamps | hits + writes por hit | ninguno |
| Precedente | familia MEMG-07 | Park/CrewAI | eviction | filtros |

## 6. Recomendación para N-09 (decisión del owner)

**A** con `w = 0.3` (penalidad máxima 30%, promoción máxima 1.43×) y `H` de la
tabla de `DecayPolicy` cuando el caller sea la capa de memoria; el SDK recibiría
`half_life_ms` explícito (sin tipo de memoria en el record: `record.rs:448-523`).
`w` y `H` son política declarada, no calibración: N-09 sigue siendo el dueño de
la fórmula y el default solo aplica cuando el caller la habilita.

Por qué no B: normalizar por query rompe la localidad del ranking y hace que un
hit nuevo reordene a todos; en RRF la escala es arbitraria y el min-max amplifica
outliers. Por qué no C: exige contadores de acceso por hit (writes en el read
path) y mide otra cosa.

## 7. Decisión de esta tarea (ADR-0028 y ADR-0070 declarados)

**Se reabre ADR-0028 explícitamente y se decide NO cambiarlo.** ADR-0028 rechazó
el decay automático en el core y lo dejó como follow-up del cliente
(`ADR-0028:107-112`). ADR-0070 fija que la política va en `vanta-memory`, donde
MEMG-07/21 ya la implementan opt-in. Por lo tanto:

1. **No se agrega decay al ranking del SDK** en esta tarea. Hacerlo requeriría:
   ADR nuevo que supersede a ADR-0028 + GO del owner (Gate D si agrega `pub`) +
   fórmula de N-09.
2. **Sí se agrega la señal temporal ordinal**: bajo una vista temporal explícita
   (`as_of_ms` o `valid_window`, el caller ya optó), los empates de score se
   ordenan por `valid_at_ms` descendente (el estado que empezó a valer más tarde
   es la creencia más reciente), luego `key`, luego `node_id` (determinismo).
   No hay pesos, no hay fórmula, no cambia scores.
3. **Se corrige el orden total** de `sort_hits` para scores no finitos: un NaN
   hoy compara «igual» contra todo y puede quedar primero (`fusion.rs:525-544`).
   Cualquier decay futuro multiplica scores; si un factor saliera no finito,
   jamás debe ganar el ranking. Es precondición, no feature.
4. **Techo del tie-break:** reordena dentro de la ventana de fetch (`top_k`, o
   más si un selector acorta la página); con `top_k` chico la ventana es chica y
   el desempate tiene poco margen. No amplía recall ni la ventana.
5. **Deuda adyacente declarada, no tocada:** `search_multi` mergea con
   `partial_cmp().unwrap_or(Equal)` (`multi.rs:124-128`) y conserva a propósito
   el merge estable por namespace documentado; el invariante «un NaN nunca
   gana» vale para `sort_hits`/`sort_hits_temporal`, no para ese merge. Se
   reporta al orquestador para fila FIND (fuera de la zona de esta tarea).

## 8. Diseño del decay futuro (cuando N-09 + owner lo habiliten)

- **Forma del contrato (Gate D):** `TemporalDecayConfig { half_life_ms: u64,
  weight: f32 }` en `src/search_profile.rs` (opcional, `#[serde(default)]`,
  dentro de `SearchProfileConfig`), validado en el boundary: `half_life_ms > 0`,
  `weight` finito en `[0,1]` (rechazar, no clampear).
- **Punto de inserción:** `page.rs`, después de los filtros temporales y antes de
  `range`/`mmr`/`group_by`/cursor (mismo lugar que el tie-break): no se decae lo
  que se va a descartar y el ancla del cursor sigue siendo identidad.
- **Invariantes:** `s ≥ 0` (score fusionado positivo: el gate multiplicativo
  preserva monotonía solo en ese dominio) y `H > 0`; factor siempre finito en
  `[1−w, 1]`; `w=0` ⇒ no-op exacto;
  el config entra en `plan_fingerprint` (un cursor de otro decay se rechaza);
  el ranking se reordena dentro de la ventana, no amplía recall; el `explain`
  reporta el score base (la procedencia del decay es deuda declarada).
- **Lo que NO se hace:** no se reusa `DecayPolicy` (tipo de otra crate y con
  `MemoryType` que el core no tiene); no se escribe `last_accessed` por hit; no
  se toca el índice.

## 9. Medición

**Protocolo (Regla 9/11):** `cargo bench -p vantadb --bench hybrid_queries`
antes y después del slice. El bench mide recall textual@10 contra qrels de
SciFact y escribe `metricas/benchmarks/hybrid_recall.json`; **no** tiene juicios
temporales (todos los docs se escriben con el mismo reloj), así que su rol es
no-regresión, no ganancia. La ganancia del tie-break se mide en tests unitarios
deterministas (orden exacto antes/después).

[medición al cierre]

**Medido (2026-12-22, AVX2 · 12 cores · 31 GB RAM):**

| Qué | Antes | Después | Lectura |
|---|---|---|---|
| `cargo bench -p vantadb --bench hybrid_queries` (recall textual@10 vs qrels) | — | `0.9400` (47/50) · 1000 docs · 50 queries · `metricas/benchmarks/hybrid_recall.json` (gitignored) | no-regresión: los requests del bench no llevan `as_of_ms`/`valid_window`, así que la rama temporal no se ejerce |
| Orden de un empate de score en vista temporal (`temporal_view_orders_equal_scores_by_valid_at_desc`) | `["a","b"]` (default) | `["b","a"]` (as_of=2500; `b` empezó a valer en 2000 > `a` 1000) | la señal temporal reordena solo empates |
| Score NaN en `sort_hits` (`sort_hits_puts_nan_last`) | `["a"(NaN), "b"(0.9), "c"(∞)]` → `a` primero | `c`, `b`, `a` | un NaN nunca gana el ranking |
| Suite de búsqueda | — | 336/336 (`-E 'test(search)'`) | sin regresión |
| Suite `vanta-memory` | — | 866 passed, 2 skipped | sin regresión (no se tocó) |

La columna «Antes» del bench es «—» porque la fila no traía un número previo: el
«sin regresión» descansa en que la rama temporal no se ejerce en el bench
(`benches/hybrid_queries.rs` no setea `as_of_ms`/`valid_window`), más que en una
medición previa. El antes/después del orden sí está medido en el test.

**Cota analítica del post-filtro:** la ventana se duplica hasta llenar la página; la
serie geométrica acota el total fetcheado a ≤ 2× la ventana mínima necesaria, así
que una heurística adaptativa tendría como máximo 2× de margen: no se implementa
hasta que un perfil muestre el costo (ponytail rung 1).

**Qué haría falta para medir ganancia temporal:** un qrels por instante
(consulta + `as_of` + docs juzgados) construido por juicio humano o LLM-judge
sobre un corpus con ventanas de validez reales; sin eso, cualquier «mejora»
temporal sería tautológica (definir relevancia = recencia y medir recencia).
Eso es una decisión de costo del owner, no un default silencioso.

## 10. Partición de dueños

| Tema | Dueño | Evidencia |
|---|---|---|
| Ejes de vigencia persistidos, auditoría read-only (`audit_vigency`) | **MGR-09** | `MGR-09-retention-policy.md` §Partición |
| Decay por tipo, `beta`, fórmula y ranking temporal | **MGR-11** (este doc) / N-09 | fila MGR-11; `lifecycle.rs:142-164` |
| Consolidación L2→L3, grafo de reemplazo, reparación de obsoletos | **MGR-08** | fila MGR-08 |
| Decay de **confianza** (`confidence`, no tiempo) | **SCH-04** | ADR-046 §D2; reusa la familia exponencial, no el dueño |
| Política de recall (heat/freshness) | **vanta-memory** | ADR-0070 §O3 |

## 11. §6 Preguntas al owner (Cierre MGR)

1. **N-09 — fórmula canónica:** ¿A (gate multiplicativo, recomendada), B
   (aditivo normalizado), C (Beta-Binomial) o D (sin fórmula)? *Recomendado: A*.
2. **¿Dónde se habilita el decay?** (A) solo en `vanta-memory` (política, hoy)
   · (B) también en `SearchProfileConfig` del SDK (Gate D). *Recomendado: A
   hasta que un caller lo pida*; si es B, la forma está en §8.
3. **Parámetros default al habilitar:** ¿`w=0.3` y half-lives de `DecayPolicy`?
   *Recomendado: sí, declarados como política* (no calibración).
4. **Tie-break temporal:** ¿`valid_at_ms` desc como default de las vistas
   temporales (implementado) o debe ser opt-in? *Recomendado: default bajo vista
   temporal* (el request ya es explícito).
5. **¿Se construyen qrels temporales** (humano o LLM-judge) para medir
   relevancia por ventana? *Recomendado: diferir hasta que N-09 tenga fórmula*.

## 12. §7 Plan de implementación (Cierre MGR)

| # | Tarea | Qué haría | Criterio de éxito | Depende de |
|---|---|---|---|---|
| 1 | Respuestas §6 | Resolver N-09 y el scope (1-3) | §6 sin preguntas abiertas | — |
| 2 | Contrato Gate D | `TemporalDecayConfig` en `search_profile.rs` + validación | `cargo check -p vantadb` | 1 |
| 3 | Aplicación | Decay en `page.rs` post-filtros + `plan_fingerprint` | tests de orden y cursor | 2 |
| 4 | Procedencia | `explain` reporta factor y `R` (o se declara la deuda) | test de explain | 3 |
| 5 | Medición | qrels temporales + bench antes/después | recall temporal medido | 1, 5 |
| 6 | No-regresión | default apagado byte-idéntico | `cargo nextest run --profile audit -p vantadb -E 'test(search)'` | 3 |

## 13. §8 Fuentes

**Internas (leídas en HEAD, 2026-12-22):** `src/sdk/search/fusion.rs:187-220,254-267,537-545` ·
`src/sdk/search/page.rs:413-519` · `src/sdk/types/record.rs:448-572` ·
`src/sdk/serialization/vector_types.rs:100-203` · `src/search_profile.rs:17-92` ·
`src/eviction.rs:78-154` · `vanta-memory/src/core/record/lifecycle.rs:125-208` ·
`vanta-memory/src/core/record/scoring.rs:1-145` · `vanta-memory/src/core/hooks/auto_recall.rs:470-503` ·
`benches/hybrid_queries.rs:22-186` · [ADR-0028](../architecture/adr/ADR-0028-core-decay-supersession.md) ·
[ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) ·
[MGR-09-retention-policy.md](./MGR-09-retention-policy.md) · `docs/dev/backlog-notion.md:27-28`.

**Externas (fetch directo, 2026-12-22):** <https://arxiv.org/abs/2501.13956> ·
<https://arxiv.org/abs/2602.13530> · <https://arxiv.org/abs/2310.08560> ·
<https://arxiv.org/abs/2304.03442> · <https://arxiv.org/abs/2504.19413> ·
<https://docs.crewai.com/en/concepts/memory>.

**Comandos:** `rg -n "is_valid_at" src/sdk/search` → `page.rs:471` ·
`rg -n "prior_beta|beta.*decay|decay.*beta" src/sdk/search` → 0 ·
`rg -n "pub fn sort_hits" src/sdk/search/fusion.rs` → `537` ·
`rg -n "retention_factor|DecayPolicy" src` → 0 ·
`cargo bench -p vantadb --bench hybrid_queries`.
