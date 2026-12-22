---
title: "MGR-03 — Las 8 dimensiones en una operación: qué implementa cada una, precedencia medida y fallo parcial"
kind: research
status: active
description: "D1-D8 medidas en las tres casas: cada dimensión tiene implementación real hoy, con dueño distinto por dimensión, y ninguna tiene una tabla de precedencia escrita. La precedencia existe, pero es el orden de branches de put/search: este doc la transcribe del código, caracteriza qué pasa si una etapa falla (todo-o-nada pre-commit; post-commit best-effort) y abre las preguntas al owner"
tags: [vantadb, memory, governance, dimensions, precedence]
---

# MGR-03 — Las 8 dimensiones en una operación

> **Origen:** fila `MGR-03` del programa MGR (P49, Fase 0) · plan
> `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` Task 8 · contrato: los
> tres gates de docs.
>
> **Naturaleza:** análisis + diseño. Aporta **evidencia y preguntas**; no decide
> placement (eso es [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md),
> `status: proposed`) ni implementa dimensiones (cada una tiene su fila MGR dueña).

## Contenido

[§0 Lo medido](#0-lo-medido) ·
[§1 Las 8 dimensiones](#1-las-8-dimensiones-d1-d8) ·
[§2 Precedencia medida](#2-precedencia-medida-en-una-operación) ·
[§3 Fallo parcial](#3-fallo-parcial-qué-pasa-si-una-etapa-falla) ·
[§4 Diagrama](#4-diagrama) ·
[§5 Modos degradados](#5-modos-degradados-medidos) ·
[§6 Preguntas al owner](#6-preguntas-al-owner-cierre-mgr) ·
[§7 Plan de implementación](#7-plan-de-implementación-cierre-mgr) ·
[§8 Fuentes](#8-fuentes)

## §0 Lo medido

Todo corrido en `HEAD`, 2026-12-22, desde la raíz del repo. Cada claim de §1
cita un comando de esta tabla (o uno de la misma forma).

| Hecho | Comando | Resultado |
|---|---|---|
| No hay research-doc previo de MGR-03 | `Get-ChildItem docs/dev/research \| ? Name -match 'mgr-03'` | 0 |
| No hay tabla de precedencia escrita | `rg -n -i 'precedencia\|precedence' docs/dev -g '*.md'` | solo la propia fila `Backlog.md:272` y usos ajenos (ADR-0065 health, CLI args); ninguna tabla D1-D8 |
| Las 8 dimensiones se nombran en la spec | `docs/specs/SPEC.md:17` | trabajo, episódica, semántica, procedimental, temporal, confianza, identidad, meta-memoria |
| El hub «Cómo cooperan» y sus hijas son Notion-only | `rg -n 'Cómo cooperan' docs -g '*.md'` | solo `docs/dev/Backlog.md:272` (la fila MGR-03) y este task file/doc; contenido del hub: 0; refs de repo: `docs/dev/strategy/NOTION-SYNC-2026-09-24.md:46,138` |
| Las tres casas (placement) ya están medidas | `docs/dev/research/mgr-01-governance-placement.md` §0-§2 | core 298 ficheros · memoria 122 · MCP 25 · server 4 |
| Tamaños de las casas de gobernanza (bytes) | `Get-ChildItem <crate>/src -File \| Select Length` | `vantadb-mcp/src`: `server.rs` 66.086 · `code.rs` 63.582 · `validation.rs` 48.479 · `proxy.rs` 41.292 · `skills.rs` 39.884 · `scenes.rs` 31.367 · `memory_scheduler.rs` 31.003 · `wiki.rs` 30.130 · `threads.rs` 28.535 · `temporal.rs` 16.783 · `dreams.rs` 13.218 |
| `vanta-memory` tiene 15 submódulos de core | `Get-ChildItem vanta-memory/src/core -Directory` | abstractions, conversation, dream, hooks, memory_generation_log, memory_prompt, ontology, persona, profile, prompts, record, reflection, scene, skill, state |
| D4: `SkillStore` se usa en las 3 casas | `rg -ln 'SkillStore' src vanta-memory/src vantadb-mcp/src -g '*.rs'` | 10 ficheros (core 7 · memoria 1 · MCP 2) |
| Baseline de los gates | contrato del plan | check-links 0 roto (4 wikilinks de budget) · check-docs 0 gating · coverage 0 gaps |

## §1 Las 8 dimensiones D1-D8

**Cómo leer cada ficha.** *Implementa hoy* = archivo:línea re-medido. *Dueño* =
(a) dónde vive hoy medido y (b) qué fila MGR tiene la spec de la dimensión. El
criterio de placement de tres capas (`persistencia → core`, `política →
vanta-memory`, `transporte → MCP/server`) está en `ADR-0070:104` y sigue
**propuesto**: aquí solo se cita como criterio, no como decisión.

### 1.1 D1 trabajo (working memory, contexto activo, MMD, threads)

| Casa | Implementa hoy |
|---|---|
| `vanta-memory` | `context_engine/engine.rs:111` (`assemble`) · `:285` (`assemble_with_recall`) · `mmd.rs` + `mmd_injector.rs:22` (`inject_mmd`) · `token_estimator.rs` · `compressor.rs` · `spill.rs` |
| `vantadb-mcp` | `threads.rs` 28.535 B (`thread_create:31`, `thread_send:50`, `thread_get:70`) · `context.rs:31` (`context_assemble`) · `memory_scheduler.rs` 31.003 B |
| `vantadb` (core) | `sdk/api/memory.rs` (store de `MemoryRecord`, no el ensamblado del contexto) |

- **No implementa:** el presupuesto de contexto y el ensamblado no son del core;
  el core no conoce `assemble` (no existe en `src/` fuera de `storage/engine/get.rs:587`,
  que es otro `assemble_node` de lectura de nodo).
- **Dueño:** hoy la política vive en `vanta-memory` + transporte en MCP
  (medido). No hay fila MGR específica de D1: lo cubre el par `MEMG-*` de
  context engine.
- **Solapes:** `MEMG-25` (tipos SDK de scopes), `MEMG-26` (event log), MGR-03
  (esta tabla).

### 1.2 D2 episódica (escenas, episodios)

| Casa | Implementa hoy |
|---|---|
| `vantadb` (core) | `src/entity/scene.rs` 7.321 B: `SceneNodeStore:77`, `set:92`, `get:123`, `delete:137`, `list:156` |
| `vanta-memory` | `core/scene/` · `SceneMeta` `core/abstractions/types.rs:245` · `SceneIndexEntry:265` · consumido en `persona/persona_generator.rs:259` (y en el test `mmd_injector.rs:86`, dentro de `mod tests:64`) |
| `vantadb-mcp` | `scenes.rs` 31.367 B (`scene_read`, `scene_list`, `scene_query`, `scene_write`) |

- **No implementa:** D2 **no participa** de `put`/`search` de `MemoryRecord`:
  `SceneNodeStore` es un store aparte (`src/entity/scene.rs:77`).
- **Dueño:** persistencia de escena en core (`scene.rs`), índice/metadata en
  memoria, tools en MCP.
- **Solapes:** ninguna fila MGR viva específica; la consolidación L2→L3 toca
  escenas vía `MGR-08`.

### 1.3 D3 semántica (consolidación, resúmenes, knowledge)

| Casa | Implementa hoy |
|---|---|
| `vantadb` (core) | `src/lib.rs:117` (`pub mod graphrag`) · `src/graphrag/pipeline.rs:120` (`GraphRagPipeline::search`) · `graph.rs` |
| `vanta-memory` | `core/mod.rs:57` (`dream`) · `:67` (`ontology`) · `context_engine/compressor.rs:54` (`msg_fingerprint`), `:67` (`build_memory_scores`), `:97` (`score_message`), `:154` (`apply_boundary`) |
| `vantadb-mcp` | `wiki.rs` 30.130 B · `code.rs` 63.582 B |

- **No implementa:** la consolidación semántica **no** está en el camino de
  `put`: lo que sí está es el linaje `derived_from` (`src/sdk/api/memory.rs:1842`,
  `:1871-1877`). La query GraphRAG es un pipeline aparte, no parte de
  `MemorySearchRequest` (`src/sdk/serialization/vector_types.rs:102-178`).
- **Dueño:** política de consolidación en memoria (`core/dream/`,
  `core/ontology/`), query en core (`graphrag/`), exposición en MCP.
- **Solapes:** `MGR-14` (política de resúmenes, D3) · `MGR-08` (consolidación
  L2→L3) · `MGR-17` (GraphRAG query).

### 1.4 D4 procedimental (skills)

| Casa | Implementa hoy |
|---|---|
| `vantadb` (core) | `src/skills.rs` **1.096 L**, `SkillStore:72` |
| `vanta-memory` | `core/skill/` **11 ficheros / 1.652 L** (medido: suma de `(Get-Content).Count`): `skill_extractor.rs:209` (`extract_skills_with_llm`) · `conversation_add/{sink,archive,oversize,worker,compressor}.rs` · `prompts/` |
| `vantadb-mcp` | `skills.rs` **960 L**: `skill_tool_definitions:47`, `handle_skill_tool:256`, `bugfix_record:277`, `bugfix_query:322` |

- **No implementa:** D4 **no participa** de `put`/`search` de records. Los
  índices de skill son stores propios (`src/storage/engine/init.rs`,
  `src/server/pagination.rs` usan `SkillStore`).
- **Dueño:** la evidencia de `ADR-0070:149` (pregunta 2, sin respuesta) propone
  política en memoria, tipo en core, tool en MCP. Dueña de la spec: **MGR-07**.
- **Solapes:** `MGR-07` (dueño único de D4) · `MGR-23` (ADRs automáticas usa
  skills).

### 1.5 D5 temporal (vigencia, supersede, historial)

| Casa | Implementa hoy |
|---|---|
| `vantadb` (core) | `sdk/types/record.rs:479` (`superseded_by`), `:488` (`valid_at_ms`), `:493` (`invalid_at_ms`), `:640-683` (`MemoryListOptions`), `vector_types.rs:122-147` (`MemorySearchRequest`), `search/page.rs:454-476`, `sdk/version_history.rs` |
| `vanta-memory` | `core/abstractions/types.rs:138` (`superseded_by`) · `core/record/` (11 ficheros, incl. `lifecycle.rs:142` `DecayPolicy`) |
| `vantadb-mcp` | `temporal.rs` 16.783 B (`parse_temporal_expression:49`) |

- **No implementa:** *ranking* temporal (decay en la fusión): `rg -n -i 'decay|temporal|recency' src/sdk/search/fusion.rs` → 0 hits. El decaimiento por tipo existe en la memoria como priorización read-side (`lifecycle.rs:142`), no en el ranking del core.
- **Dueño:** wire/campos en core, política de decaimiento en memoria, parser NL en MCP. Dueñas: `MGR-10` (cerrada) → SCH-01/02/03 · `MGR-11` (ranking).
- **Solapes:** `MGR-11` (ranking/decaimiento) · `MGR-08`/`MGR-09` (vigencia/retention).

### 1.6 D6 confianza (trust, cuarentena, abstención)

| Casa | Implementa hoy |
|---|---|
| `vantadb` (core) | `admission.rs:184` (`Admission`), `:211` (`evaluate`), `record.rs:496` (`confidence_class`), `:500` (`confidence`), `:510` (`quarantined_at_ms`), `config.rs:1658` (`max_quarantined_records`), `:1671` (`confidence_threshold`), `search/page.rs:443-452` y `:477-486` |
| `vanta-memory` | `core/hooks/auto_recall.rs:126` (`TrustClass`), `:136` (`InjectionPolicy`), `:397` (`RecallError`), `core/record/scoring.rs` |
| `vantadb-mcp` | `validation.rs` 48.479 B · `governance.rs` (audit de inyección: `record:44`) |

- **No implementa:** no hay motor de políticas ABAC; la abstención existe solo como señal de página (`vector_types.rs:238` `AbstentionReason`, con `AllQuarantined` y `NoCandidatesAboveThreshold`).
- **Dueño:** admission y campos en core; scoring/trust en memoria; auditoría en MCP. Cerradas: `MGR-12` · `MGR-13`.
- **Solapes:** `MGR-06` (conflictos entre axiomas) · `MGR-23`.

### 1.7 D7 identidad (entidades, persona)

| Casa | Implementa hoy |
|---|---|
| `vantadb` (core) | `src/entity/linking.rs`: `ManualLink:322`, `match_score:366`, `link_entities:559` · `src/entity/checker.rs` |
| `vanta-memory` | `core/persona/` (`mod.rs`, `persona_generator.rs`, `persona_trigger.rs`) · `core/profile/` |
| `vantadb-mcp` | — (no es casa de D7 según la medición de `mgr-01` §2: 2 casas) |

- **No implementa:** `auto_resolve_entities` → 0 hits en `src`, `vanta-memory/src`, `vantadb-mcp/src` (medido). El LLM-juez no existe.
- **Dueño:** identidad de nodos en core; persona en memoria. Dueña: **MGR-05**.
- **Solapes:** `MGR-05` (entity resolution) · `MGR-17` (GraphRAG usa entidades).

### 1.8 D8 meta (dream, reflexión, axiomas)

| Casa | Implementa hoy |
|---|---|
| `vanta-memory` | `core/dream/mod.rs:189` (`validate_axiom_trust_guard`), `:204` (`DreamRun`), `:243` (`DreamRunMeta`) · `core/reflection/` · `core/memory_generation_log/` |
| `vantadb-mcp` | `dreams.rs` 13.218 B · `axioms.rs` |
| `vantadb` (core) | solo tangencial: `admission.rs:32` (origen `"vanta-memory:dream"`), `record.rs:334,1379,1386` (`system:dream_promote`) |

- **No implementa:** D8 **no participa** de `put`/`search`: corre en corridas de dream (offline). `reliability` → 1 hit en `src` (`entity/linking.rs`, no meta).
- **Dueño:** política en memoria, tools en MCP, core solo como origen/actor de cuarentena. Dueña: **MGR-18**.
- **Solapes:** `MGR-18` (auto-evaluación) · `MGR-15` (patrones/post-mortems) · `MGR-08`.

### 1.9 Resumen de dueños medidos

| Dim | Casas | Fila MGR dueña de la spec | Estado |
|---|---|---|---|
| D1 trabajo | 3 | `MEMG-25`/`MEMG-26` (no MGR) | vivas |
| D2 episódica | 3 | `MGR-08` (consolidación) | viva |
| D3 semántica | 3 | `MGR-14` · `MGR-17` · `MGR-08` | vivas |
| D4 procedimental | 3 | `MGR-07` | viva |
| D5 temporal | 3 | `MGR-11` (`MGR-10` cerrada) | viva |
| D6 confianza | 3 | `MGR-06` (`MGR-12`/`MGR-13` cerradas) | viva |
| D7 identidad | 2 | `MGR-05` | viva |
| D8 meta | 2 (+core tangencial) | `MGR-18` · `MGR-15` | vivas |

## §2 Precedencia medida en una operación

No hay política escrita: la precedencia **es** el orden de los branches. Se
transcribe del código, con su línea.

### 2.1 `put` (`src/sdk/api/memory.rs`)

| # | Etapa | Dimensión | Línea | Si falla |
|---|---|---|---|---|
| 1 | `check_read_only` | — | `:1523` | `Err` antes de tocar estado |
| 2 | `admit_write` (admission) | **D6** | `:1529` | `Err` (Reject) o marca de cuarentena (Quarantine) |
| 3 | `embed_missing_vectors` | D3 (embedding) | `:1532` | `Err` |
| 4 | Dedup exacto (bloom + match) → `reinforce` y retorno | D5/D3 | `:1542-1621` | corta el put (no inserta) |
| 5 | Dedup semántico → `supersede_target` (`:1624` decl, `:1673` asignación, `:1686-1687` supersede) | D5/D3 | `:1623-1687` | continúa con supersede |
| 6 | Validación de forma (`namespace`, `key`, `metadata`, declaración de cuarentena, finitud vectorial) | D6 | `:1700-1708` | `Err` |
| 7 | `purge_lock.write()` + `resolve_existing_for_write` (purga TTL perezoso) | D5 | `:1720-1722` | `Err` |
| 8 | CAS `expected_version` | D5 | `:1728-1738` | `ExecutionConflict` |
| 9 | Dimensión del vector | D3 | `:1747-1750` | `Err` |
| 10 | Cuota de namespace | D6 | `:1752-1760` | `Err` |
| 11 | `created_at`/`version`/TTL | **D5** | `:1762-1773` | `Err` |
| 12 | `materialize_confidence` | **D6** | `:1775-1776` | `Err` |
| 13 | `materialize_valid_at` | **D5** | `:1777` (impl `:883-892`) | `Err` (`Some(0)`) |
| 14 | Estado de cuarentena (T1 sticky) + cap | **D6** | `:1778-1804` | `Err` (cap) |
| 15 | Construcción del record | — | `:1806-1830` | — |
| 16 | `carry_graph_state` | **D7** | `:1836-1838` | `Err` |
| 17 | `reconcile_lineage_edges` | **D3/D7** | `:1842-1848` | `Err` |
| 18 | `audit_commit` (pre-WAL) | **D6** | `:1853-1859` | `Err` (si audit es requerido) |
| 19 | **`commit_record`** → WAL + KV + HNSW | D5 (durabilidad) | `:1864` | `Err` — punto de commit |
| 20 | Limpieza de linaje obsoleto | D7/D3 | `:1868-1870` | **descartado** (`let _`) |
| 21 | Edges `derived_from` | D7/D3 | `:1871-1877` | **`Err` post-commit** (`?`) |
| 22 | Edges `superseded_by`/`supersedes` | D5/D7 | `:1878-1889` | **descartado** (`let _`) |
| 23 | Shredding JSON | D3 | `:1894-1904` | **descartado** (`let _`) |
| 24 | Snapshot de historial | D5 | `:1908-1912` | **descartado** (`let _`) |
| 25 | `replace_derived_indexes` | D3 | `:1914` | **`Err` post-commit** (`?`) |
| 26 | Auditoría de cuarentena | D6 | `:1916-1924` | — |

### 2.2 `search` (`src/sdk/search/page.rs`)

Ranking primero (`db.search_impl` `:440` → fusión RRF), **filtros después**: todas las dimensiones siguientes solo *descartan*, no re-rankean.

| # | Filtro | Dimensión | Línea | Default |
|---|---|---|---|---|
| 1 | Excluir cuarentenados | **D6** | `:443-452` | ON (`include_quarantined=false`) |
| 2 | Excluir superseded + ventana cerrada | **D5** | `:454-468` | OFF (`exclude_superseded=false`) |
| 3 | `as_of_ms` | **D5** | `:469-472` | OFF |
| 4 | `valid_window` | **D5** | `:473-476` | OFF |
| 5 | `min_confidence` | **D6** | `:477-481` | OFF |
| 6 | `confidence_threshold` (config) + abstención | **D6** | `:482-486`, `:518-525` | OFF (`config.rs:1671`) |
| 7 | `range` | ranking | `:487-489` | OFF |
| 8 | MMR | ranking | `:490-492` | OFF |
| 9 | `group_by` | ranking | `:493-495` | OFF |
| 10 | cursor | D1 (paginación) | `:496-503` | OFF |

**Asimetría medida:** el único punto donde una **dimensión** *re-rankea* es el entity boost de **D7** (`src/sdk/search/mod.rs:192` `search_with_entity_boost` → `:294` `fusion::fuse_rrf_many_weighted_with_entity_boost`), y es opt-in por el caller. D5/D6 solo filtran; D1 solo participa por el cursor de paginación; D2/D4/D8 no participan de `search` de records. Aparte de las dimensiones, tres selectores de ranking (no dimensiones de gobernanza) re-ordenan o recortan **después** de los filtros: `range` (`:487-489`, descarta por score), MMR (`:490-492`, re-ordena) y `group_by` (`:493-495`, selecciona).

### 2.3 Ensamblado de contexto (`vanta-memory/src/context_engine/engine.rs`)

`assemble_with_recall:285` ordena: (1) `assemble_inner` (compactación/compresión: D3+D1, `:317`) → (2) `inject_mmd` (MMD: D1, `:330`) → (3) bloque de recall prepend (`:334-342`) → (4) bloque de recall append — persona + navegación de escena (D7/D2, `:343-350`), todo contra **un solo** presupuesto mutable (`:326`). Retorna `recall_injected` (`:265-266`, `:357`).

### 2.4 Búsqueda multi-namespace (`src/sdk/search/multi.rs`)

Orden: validación de opciones (`:71`) → expansión de comodines (`:77-98`) → por namespace: salto silencioso si el namespace es inválido (`:112-114`) y **fail-fast** si el engine falla (`:118`) → merge estable por score descendente y truncado global (`:124-129`).

## §3 Fallo parcial: qué pasa si una etapa falla

### 3.1 Pre-commit: todo-o-nada

Todo lo de §2.1 #1-#18 valida y construye **antes** del commit (`:1864`). Un fallo ahí no persiste nada: el doc de `put_batch` lo formaliza como *staged commit* (`memory.rs:2043-2053`, FIND-640): *Stage A* (validación, cuota, resolución, materialización) sobre el lote entero → *Stage B* (commit por una sola llamada `batch_insert_with_opts`, crash-atómico) → *Stage C*. Un fallo en A deja **cero** records.

### 3.2 Post-commit: cuatro clases distintas conviviendo

| Clase | Sitios | Consecuencia |
|---|---|---|
| `Err` propagado tras el commit | `:1876` (`derived_from` edges), `:1914` (`replace_derived_indexes`) | el caller ve error **aunque el record ya es durable**: el reintento ve el record existente |
| Descartado con `let _` | `:1687` (supersede), `:1869-1870`, `:1879-1884`, `:1903`, `:1908` | fallo silencioso: supersede/edges/shred/historial pueden faltar sin que nadie lo sepa |
| Contador observable | `EDGE_DETACH_FAILURES` (`:98`, `AtomicU64`) | único caso de fallo best-effort con visibilidad |
| Audit post-commit | `:1916-1924` (`self.audit`, no `audit_commit`) | la entrada de cuarentena se audita sin gate |

**Hueco medido:** no hay un invariante que diga qué hace el caller ante un `Err` de `put` cuando el record ya está durable. `Err` significa hoy dos cosas distintas (nada escrito / escrito y parcialmente indexado).

### 3.3 Search

- Filtros de §2.2: un fallo de predicado no existe (son `retain` puros sobre datos ya leídos) → no hay fallo parcial por dimensión; el peor caso es página vacía, que la abstención distingue (`page.rs:518-525`).
- `search_multi`: un namespace inválido se salta **en silencio** (`multi.rs:112-114`); un error del engine aborta **todo** (`:118`). No hay resultado parcial con aviso.

### 3.4 Recall de contexto

`assemble_with_recall` puede fallar con `ContextError` (`engine.rs:297` → `:298-300`, `:317`). Los errores de las capas de recall son un enum tipado (`auto_recall.rs:397-409`: `Vanta`, `Persona`, `Scene`, `Profile`), así que un fallo de D7 o D2 es distinguible de un fallo de storage; lo que no está medido es qué hace cada caller con él.

## §4 Diagrama

```mermaid
flowchart LR
  subgraph put[put]
    A1[D6 admission] --> A2[D3 embed]
    A2 --> A3[D5/D3 dedup<br/>exacto → reinforce / semántico → supersede]
    A3 --> A4[validación D6]
    A4 --> A5[D5 resolve<br/>purge TTL · CAS · TTL · valid_at]
    A5 --> A6[D6 confidence<br/>+ cuarentena sticky]
    A6 --> A7[D7 graph state<br/>D3/D7 linaje]
    A7 --> A8[D6 audit pre-WAL]
    A8 --> C[(COMMIT<br/>WAL+KV+HNSW)]
    C --> A9[D7/D3 edges<br/>D5 historial<br/>D3 índices · D6 audit]
  end
  subgraph search[search]
    S0[fusión RRF<br/>D3 ranking] --> S1[D6 cuarentena]
    S1 --> S2[D5 supersede / ventana]
    S2 --> S3[D5 as_of / valid_window]
    S3 --> S4[D6 min_confidence / threshold]
    S4 --> S5[D3 range / MMR / group_by]
    S5 --> S6[D1 cursor]
    S6 --> S7{abstención?}
  end
  subgraph ctx[context_assemble · vanta-memory]
    K1[D3/D1 compresión] --> K2[D1 MMD]
    K2 --> K3[D7/D2 recall<br/>persona + escena]
    K3 --> K4[presupuesto único]
  end
```

Lectura: **las dimensiones que escriben** (D5, D6, D7, D3) se ordenan en `put`;
**las que filtran** (D6, D5) se ordenan en `search`; **las que ensamblan**
(D1, D3, D7, D2) se ordenan en `context_assemble`. D4 y D8 operan en stores y
corridas propias, fuera de las tres columnas.

## §5 Modos degradados medidos

| Modo | Cómo se activa | Efecto medido |
|---|---|---|
| Recuperación sin cuarentena | `include_quarantined: true` (`record.rs:673-677`) | inspecciona la cola; default excluye |
| Recuperación con superseded | `exclude_superseded: false` (default, `record.rs:656-661`) | superseded y ventanas cerradas siguen visibles |
| Recuperación sin filtros temporales | `as_of_ms`/`valid_window` = `None` (`vector_types.rs:135-147`) | comportamiento previo intacto |
| Recuperación sin confianza | `min_confidence` = `None` y `confidence_threshold` = `None` | sin umbral ni abstención por confianza |
| Memoria sin recall | `recall_prepend`/`recall_append` = `None` (`engine.rs:292-293`) | `recall_injected = false`, el ensamblado sigue |
| MMD sin tarea activa | `active_mmd: Option<TaskMemory>` = `None` (`engine.rs:291`) | se salta la inyección MMD |
| Búsqueda multi con namespace inválido | `multi.rs:112-114` | namespace saltado en silencio (sin aviso al caller) |
| Bindings sin gobernanza | `vantadb → vanta-memory` no existe (`mgr-01` §0) | un consumidor del core que no agregue memoria no tiene dream/persona/skills |

No hay modo degradado **declarado** para: fallo de índices derivados post-commit
(§3.2), ni para un fallo de `commit` a mitad de WAL (eso lo cubre la recuperación
del WAL, no una dimensión).

## §6 Preguntas al owner (Cierre MGR)

Cada pregunta con la recomendación que la evidencia sostiene.

1. **¿La precedencia de `put` (§2.1) se congela como contrato, o se declara
   incidental?** *Recomendado: declararla contrato para las etapas 1-18
   (pre-commit) y documentar las post-commit como best-effort.* Evidencia: hoy
   hay cuatro clases de fallo conviviendo (§3.2).
2. **Un `Err` de `put` que ya commiteó (`:1876`, `:1914`): ¿se mantiene, se
   convierte en advertencia, o se devuelve un resultado parcial tipado?**
   *Recomendado: resultado parcial tipado* (el record existe y el caller necesita
   saberlo). Es cambio de contrato público → requiere ADR.
3. **Los `let _` post-commit (`:1869`, `:1879-1884`, `:1903`, `:1908`): ¿se
   contabilizan como `EDGE_DETACH_FAILURES` hace, o alcanza con el log?**
   *Recomendado: contabilizar* (un fallo silencioso es peor que uno contado).
4. **`search_multi`: un namespace inválido ¿sigue saltándose en silencio?**
   *Recomendado: devolver el aviso en el resultado* (hoy el caller no puede
   distinguir «sin hits» de «namespace saltado»).
5. **¿D1/D2/D4/D8 deben participar de `search` de records, o su ausencia es
   deliberada?** *Recomendado: deliberada, y documentarla*: tienen APIs propias
   (context assemble, scene store, skills, dream).
6. **¿La regla de placement de ADR-0070 (§3) aplica a esta tabla de dueños
   (§1.9)?** *Recomendado: sí*, y ADR-0070 sigue `proposed`: ninguna fila de §1.9
   decide placement, solo atribuye la spec.
7. **El hub Notion «Cómo cooperan» y sus 8 hijas: ¿se exportan al repo o se
   acepta que este doc es la única fuente in-repo?** *Recomendado: exportar un
   extracto*, porque hoy el contenido no es verificable desde el repo
   (`NOTION-SYNC-2026-09-24.md:46,138` son las únicas refs).

## §7 Plan de implementación (Cierre MGR)

| # | Tarea | Qué haría | Depende de |
|---|---|---|---|
| 1 | ADR de contrato de `put` | Congelar §2.1 y decidir §6-2 (resultado parcial tipado) | respuesta a §6-1/2 |
| 2 | `MGR-05` | entity resolution (D7) | ADR-0070 |
| 3 | `MGR-07` | dueño único de D4 | ADR-0070 + este doc |
| 4 | `MGR-11` | ranking temporal (D5) | este doc |
| 5 | `MGR-14` | política de resúmenes (D3) | este doc |
| 6 | `MGR-18` | auto-evaluación (D8) | este doc |
| 7 | `MGR-06` | conflictos (D6) | este doc |
| 8 | Contabilizar fallos post-commit | §6-3 (si se acepta) | respuesta |

## §8 Fuentes

Internas (leídas en `HEAD`, 2026-12-22):

- [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) — placement (`proposed`) y el criterio de tres capas (`:104`).
- [MGR-01 research](./mgr-01-governance-placement.md) — medición de casas y duplicación por dimensión (§2).
- [MGR-09 research](./MGR-09-retention-policy.md) — formato de research-doc y retención (D5).
- `docs/specs/SPEC.md:17` — las 8 dimensiones · `docs/dev/Backlog.md:261-272` (P49) · `docs/dev/strategy/NOTION-SYNC-2026-09-24.md:46,138` (refs Notion).
- Task files cerrados: `docs/dev/tasks/closed/MGR-10.md`, `MGR-13.md`.

**Declarado no verificable:** el contenido del hub Notion «Cómo cooperan» y de sus 8 páginas hijas no está en el repo. `[cita NO VERIFICADA]` para cualquier afirmación sobre su contenido; este documento se construyó solo con código y documentos del repo.

Comandos: los de §0 y los citados por dimensión, reproducibles desde la raíz.
