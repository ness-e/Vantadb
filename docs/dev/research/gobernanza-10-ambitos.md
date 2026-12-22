---
title: "Gobernanza de memoria: los 10 ámbitos afectados (vista de producto)"
kind: research
status: active
description: "Taxonomía de producto de los 10 ámbitos que una memoria de agente debe gobernar, transcrita del cluster Notion «Los 10 ámbitos afectados» y de §5 de «Problema»: pregunta fundamental, modo de fallo y mecanismo declarado por ámbito. La vista técnica medida por dimensión D1-D8 está en MGR-03 y el placement en ADR-0070"
tags: [vantadb, memory, governance, research]
---

# Gobernanza de memoria: los 10 ámbitos afectados (vista de producto)

> **Origen (Notion, leído completo el 2026-12-22 vía Notion MCP):** cluster
> «Los 10 ámbitos afectados» (parent + 10 subpáginas) y §5 de «Problema».
> Última edición de las fuentes: 2026-11-03.
>
> **Naturaleza:** vista de producto/problema. Este doc transcribe lo que las
> fuentes **declaran**; sus marcas `[REAL v0.9.0]` y las rutas de fichero que
> citan son declaraciones de la fuente, no mediciones de este doc. La vista
> técnica medida en código, dimensión por dimensión, está en
> [MGR-03](./mgr-03-governance-dimensions.md); el placement
> core/memoria/MCP en
> [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md)
> (`status: proposed`).

## Contenido

[§0 Marco general](#0-marco-general-parent) ·
[§1](#1-ámbito-1-hechos-y-verdades) [§2](#2-ámbito-2-relaciones-y-dependencias) [§3](#3-ámbito-3-tiempo-y-orden-temporal) [§4](#4-ámbito-4-tiempo-en-el-sistema-vs-tiempo-en-la-realidad) [§5](#5-ámbito-5-vigencia-y-obsolescencia) ·
[§6](#6-ámbito-6-identidad-y-referencia) [§7](#7-ámbito-7-contexto-y-procedencia) [§8](#8-ámbito-8-consistencia-y-conflictos) [§9](#9-ámbito-9-aprendizaje-institucional-y-patrones) [§10](#10-ámbito-10-seguridad-y-superficie-de-ataque) ·
[§11 §5 de «Problema»](#11-5-de-problema-la-tabla-de-garantías) ·
[§12 Estándares](#12-estándares-externos-que-cita-el-parent) ·
[§13 Puente con la vista técnica](#13-puente-con-la-vista-técnica) ·
[§14 Fuentes](#14-fuentes)

## §0 Marco general (parent)

Fuente: [Los 10 ámbitos afectados](https://app.notion.com/p/3dbd0445975681c6b800dbf7babbd2f6?pvs=204) · última edición 2026-11-03.

Tesis de la fuente, citada: «La ausencia de una memoria gobernable no produce meramente pérdida de información: induce degradación cognitiva irreversible en agentes autónomos, colapsando su capacidad de razonamiento causal, temporal, epistémico y de seguridad sobre el estado del mundo».

Contra el RAG plano (que la fuente describe como «repositorio vectorial pasivo donde fragmentos no estructurados compiten únicamente por similitud de coseno»), el parent declara tres estratos jerárquicos:

| Estrato | Contenido declarado |
|---|---|
| **L1 Episódica / ingesta cruda** | Traza inmutable de interacciones, tool outputs y turnos, con secuenciación monotónica y procedencia criptográfica. |
| **L2 Semántica / grafo de hechos** | Entidades canónicas interningadas (`LabelIntern`), proposiciones atómicas con certeza, aristas tipadas con pesos y ventanas bitemporales `[valid_at, invalid_at)`. |
| **L3 Procedural / síntesis operativa** | Playbooks ejecutables, directivas invariantes, ADRs y patrones bug→fix consolidados por `memory_dream()`. |

Transversalmente declara «FastGate, Bitemporal Engine y Merkle Audit» como engines compartidos. La vista técnica de estas piezas por dimensión D1-D8 está en [MGR-03](./mgr-03-governance-dimensions.md).

**Matriz de los 10 ámbitos (del parent):**

| # | Ámbito | Pregunta fundamental | Modo de fallo sin gobierno | Mecanismo declarado |
|---|---|---|---|---|
| 1 | Hechos y Verdades | ¿Qué es verdad comprobada y qué es inferencia? | Alucinaciones pasadas recuperadas con autoridad idéntica a hechos verificados. | Extracción atómica de proposiciones, jerarquía `ConfidenceClass` (Asserted/Derived), `confidence: f32`, almacenamiento en L2 semántica. |
| 2 | Relaciones y Dependencias | ¿Cómo se conecta causal y estructuralmente la información? | Razonamiento sobre síntomas superficiales sin conexión con causas raíz; ceguera ante efectos secundarios. | `GraphEngine` con aristas dirigidas tipadas, pesos, cota de fan-out `max_degree_per_node = 128` y análisis de blast-radius. |
| 3 | Tiempo y Orden Temporal | ¿Qué ocurrió antes, qué después y qué duración tuvo? | Pérdida de secuencias causales; incapacidad de responder qué cambió en un lapso. | Secuenciación monotónica, timestamps ISO-8601/epoch ms, `TemporalIndex`, reconstrucción cronológica determinista. |
| 4 | Tiempo en el Sistema vs. Realidad | ¿Cuándo fue verdadero en el mundo vs. cuándo lo supo el sistema? | Incapacidad de auditar creencias pasadas (as-of queries) o registrar conocimiento retroactivo sin corromper el histórico. | Modelo bitemporal estricto (ADR-0046): `recorded_at_ms` vs. `valid_at_ms`/`invalid_at_ms`. |
| 5 | Vigencia y Obsolescencia | ¿Sigue vigente esta información o ya expiró? | Configuraciones, credenciales o librerías obsoletas servidas como recomendaciones activas. | `MergePolicy::Supersede`, puntero `superseded_by`, arista `supersedes_edge`, decaimiento Ebbinghaus, archivo en `storage/archive.rs`. |
| 6 | Identidad y Referencia | ¿A qué entidad única e invariante se refiere este término? | Fragmentación de entidades idénticas o fusión espuria por deriva nominal. | Resolución canónica de entidades, correferencia multi-sesión, interning `LabelIntern`, UUIDs deterministas. |
| 7 | Contexto y Procedencia | ¿Quién originó el dato, bajo qué contexto y con qué autoridad? | Inyección de trazas sintéticas sin pedigrí; incumplimiento regulatorio. | Metadatos obligatorios: `model_id`, `agent_id`, `session_id`, `source_episode_ids`, `derived_from`; EU AI Act Art. 50. |
| 8 | Consistencia y Conflictos | ¿Existen afirmaciones incompatibles y cómo se resuelven? | Comportamiento estocástico según la posición del chunk; directivas mutuamente excluyentes. | Puerta de inferencia `FastGate` calibrada en `0.78..0.92`, resolución determinista LWW bitemporal (ADR-0055). |
| 9 | Aprendizaje Institucional | ¿Cómo se consolidan lecciones y patrones transversales? | Reinicio cognitivo en cada sesión; acumulación de ruido en lugar de sabiduría operativa. | Destilación tri-tier L1→L2→L3 vía `memory_dream()`, playbooks en `skill_extractor.rs`, post-mortems en L3. |
| 10 | Seguridad y Superficie de Ataque | ¿Puede la memoria usarse como persistencia maliciosa? | Persistencia de ataques RAG (MINJA, AgentPoison, MemoryGraft); envenenamiento de directivas y fuga cross-tenant. | `PromptInjectionGuard` en write-time, RBAC por namespace, `forget()` con shredding, log Merkle `audit.jsonl`. |

## §1 Ámbito 1: Hechos y Verdades

Fuente: [1. Hechos y Verdades](https://app.notion.com/p/3dbd0445975681fa8d0dd397ca99a472?pvs=204)

**Estado declarado en la fuente:** `[REAL v0.9.0]` (Schema v2 bajo ADR-0046, `ConfidenceClass`, `l1_extractor.rs`, deduplicación L1/L2 y filtrado `min_confidence`).

**Detalle declarado:**

- El extractor (`core/record/l1_extractor.rs` y `l1_dedup.rs`) fragmenta la interacción en asertos atómicos verificables (sujeto, predicado, objeto normalizado); invariante «no parentless claims»: ningún aserto derivado existe sin referencia a sus premisas.
- Campos del `MemoryRecord`: `confidence_class` (`Asserted` | `Derived`), `confidence: f32` en `[0.0, 1.0]` (Asserted por defecto 1.0), `derived_from: Vec<String>` con regla `confidence = min(padres) × 0.9`, y `last_validated_at_ms: Option<u64>` (`None` si nunca se re-validó; los fallos no lo alteran).
- En consulta, `min_confidence` excluye registros por debajo del umbral y se declara abstención selectiva: si la evidencia no alcanza, el agente se abstiene en vez de alucinar.

**Fundamento citado por la fuente (2025-2026):** FActScore & ProvenanceGuard (Alvarez et al., 2026) contra el *cross-source conflation*; protocolo multi-juez FACTS Grounding / FaithJudge; TruthfulQA & HaluLens (ACL 2025) sobre factualidad vs. alucinación.

**Implementación declarada:** `src/schema.rs` (`CURRENT_SCHEMA_VERSION = 2`), `src/sdk/types/record.rs`, `src/executor.rs`/`src/planner.rs` (`WHERE confidence >= ?` en IQL), y en `vanta-memory` `core/record/{l1_extractor,l1_dedup,scoring}.rs`.

**Puente técnico:** D6 confianza + D3 semántica. Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.6 (D6: `confidence_class`, `confidence`, umbrales en `config.rs`) y §1.3 (D3).

## §2 Ámbito 2: Relaciones y Dependencias

Fuente: [2. Relaciones y Dependencias](https://app.notion.com/p/3dbd0445975681048215e365a9019c93?pvs=204)

**Estado declarado en la fuente:** `[REAL v0.9.0]` (`GraphEngine` en `src/graph.rs`, `src/edge_index.rs`, aristas tipadas con peso, cota 128 y blast-radius).

**Detalle declarado:**

- Tipos de arista: `defines` (módulo → struct → método), `depends_on`, `caused_by` (post-mortems, trazas), `supersedes_edge` (reemplazo histórico), `references`; cada arista lleva `weight: f32` que atenúa el impacto en traversals y ranking RRF.
- Mitigación de supernodos: `max_degree_per_node = 128`; por encima, el motor prioriza por peso y recencia y poda/particiona conexiones secundarias para acotar latencia de recorrido (`< 1 ms` declarado).
- Traversal bidireccional (`TraversalDirection`): forward = blast-radius de un cambio; reverse = causa raíz de un fallo; ordenación topológica para dependencias.

**Fundamento citado:** Judea Pearl (SCM y do-calculus, correlación vs. intervención); MAGMA (ACL 2026, grafos ortogonales, LoCoMo 0.70); ActMem (2026) & KGCompass (89.7% de localización en SWE-bench Lite).

**Implementación declarada:** `src/edge_index.rs` (`EdgeIndex`, `remove_all_for_node`), `src/graph.rs` (`GraphTraverser`: BFS con `get_many`, DFS, topo sort, `in_time_range`), `vantadb-mcp/src/code_index.rs` (aristas `defines` desde AST Tree-sitter) y abstracciones de linking causal en `vanta-memory/core/abstractions/`.

**Puente técnico:** D7 identidad/grafo (aristas, linaje) + D3 semántica. Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.7 y §2.1 (etapas `carry_graph_state`, `reconcile_lineage_edges`).

## §3 Ámbito 3: Tiempo y Orden Temporal

Fuente: [3. Tiempo y Orden Temporal](https://app.notion.com/p/3dbd0445975681388ed2d8ce02eb5fe2?pvs=204)

**Estado declarado en la fuente:** `[REAL v0.9.0]` (secuenciación monotónica, `TemporalIndex`, ISO-8601/epoch ms, reconstrucción cronológica en `src/transcript.rs` y `vanta-memory/core/conversation/`).

**Detalle declarado:**

- Cada turno, comando o tool call recibe `sequence_id: u64` monotónico asignado por el WAL (inmune a clock drift), `timestamp_ms: u64` UTC y `prev_episode_id` formando una cadena no bifurcable en el namespace de sesión.
- `TemporalIndex` como índice primario sobre Fjall LSM: range scans, vecindad temporal y operadores del Álgebra de Intervalos de Allen (`before`, `after`, `during`, `overlaps`); consultas analíticas `< 0.5 ms` declaradas.
- Reconstrucción cronológica determinista de sesiones y *temporal gists* que anclan las respuestas del LLM a fechas absolutas.

**Fundamento citado:** Allen (1983, 13 relaciones); benchmarks TRAM, TimeBench & TIME (NeurIPS 2025 spotlight); REMem (ICLR 2026) & Zep LongMemEval (+38% de precisión temporal frente a RAG plano). La fuente afirma que los LLMs tienen un gap «superior al 25%» frente a humanos en razonamiento temporal incluso con documentos relevantes recuperados.

**Implementación declarada:** `src/transcript.rs`, `src/index/` & `src/scalar_index.rs`, `src/wal.rs` (CRC32C) y `vanta-memory/src/core/conversation/`.

**Puente técnico:** D5 temporal (parte de secuencia/registro) + D1 trabajo. Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.5 y §2.2.

## §4 Ámbito 4: Tiempo en el Sistema vs. Tiempo en la Realidad

Fuente: [4. Tiempo en el Sistema vs. Tiempo en la Realidad](https://app.notion.com/p/3dbd0445975681f39c69e2cd07be6df0?pvs=204)

**Estado declarado en la fuente:** `[REAL v0.9.0]` (Schema v2 / ADR-0046, campos bitemporales en `MemoryRecord`, consultas `AS OF` en IQL/SDK).

**Detalle declarado:**

- Dos líneas ortogonales: *valid time* (cuándo fue verdad en el mundo) y *transaction time* (cuándo lo registró el sistema).
- Campos: `valid_at_ms: u64` (default `created_at_ms`), `invalid_at_ms: Option<u64>` (`None` = intervalo abierto), `recorded_at_ms: u64` (frame confirmado en WAL, inmutable) y `updated_at_ms: u64` (última mutación física).
- Semántica de intervalo semiabierto: `Vigente(t) ⇔ valid_at_ms ≤ t < invalid_at_ms.unwrap_or(∞)`. La supersesión fija `invalid_at_ms = t_sucesor` y enlaza `superseded_by`, sin destruir el registro previo.
- Consultas point-in-time: `as_of_ms` en `memory_search`, `search_with_method` y `memory_list`; en IQL `SELECT * FROM memory WHERE AS OF 1714521600000`.

**Fundamento citado:** Snodgrass & BCDM (`Valid × Transaction`); Martin Fowler (bitemporal history, historia de registro append-only); MemTX (2026) & Eywa con el principio «Evidence before Belief».

**Implementación declarada:** `src/schema.rs` (v2 y normalización v1→v2), `src/sdk/types/record.rs`, `src/storage/engine/get.rs` & `src/executor.rs`, y [ADR-0046](../architecture/adr/ADR-0046-schema-v2-migracion-unica.md) como decisión canónica.

**Puente técnico:** D5 temporal. Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.5 y §2.2 (filtros `as_of_ms` y `valid_window`).

## §5 Ámbito 5: Vigencia y Obsolescencia

Fuente: [5. Vigencia y Obsolescencia](https://app.notion.com/p/3dbd04459756811486dbe50acd53d596?pvs=204)

**Estado declarado en la fuente:** `[REAL v0.9.0]` (supersesión durable bajo ADR-0028, `MergePolicy::Supersede`, `superseded_by`, `supersedes_edge`, decaimiento Ebbinghaus y archivo).

**Detalle declarado:**

- Punteros canónicos: `superseded_by: Option<String>` y `superseded_at_ms: Option<u64>` en el registro antiguo; arista `supersedes_edge` de B hacia A en el `GraphEngine`.
- El registro superseded queda *soft-dead*: no se destruye, sigue accesible vía `as_of_ms` para auditoría y se excluye de la búsqueda estándar con `exclude_superseded = true`.
- Decaimiento de retención Ebbinghaus en `vanta-memory`: `R(t) = e^(−t/S)`, donde `S` (estabilidad) crece con el acceso; los nodos aislados decaen y son candidatos a consolidación o archivo.
- Archivo automático de registros expirados o superseded más allá de la ventana de retención hacia `storage/archive.rs`, preservando integridad referencial y cadenas Merkle.

**Fundamento citado:** MemStrata (2026) afirma que la similitud coseno no distingue duplicado benigno de contradicción (AUROC 0.59) y que la supersesión determinista baja la tasa de hechos obsoletos del 15–40% a ~0% con 2.1 ms frente a 18 s de re-rankers LLM; Chronofy (2026) & FreshCache sobre decaimiento por tipo de hecho; curva de Ebbinghaus.

**Implementación declarada:** `src/sdk/types/record.rs`, `src/storage/archive.rs`, `src/storage/engine/delete.rs` & `ops.rs` (`supersede(ns, old_key, new_key)`), y [ADR-0028](../architecture/adr/ADR-0028-core-decay-supersession.md).

**Puente técnico:** D5 temporal. Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.5 y [MGR-09](./MGR-09-retention-policy.md) (retención).

## §6 Ámbito 6: Identidad y Referencia

Fuente: [6. Identidad y Referencia](https://app.notion.com/p/3dbd04459756818197c0eec4f088dd41?pvs=204)

**Estado declarado en la fuente:** `[REAL v0.9.0]` (resolución canónica, `LabelIntern` en `src/entity/`, correferencia cross-sesión).

**Detalle declarado:**

- `LabelIntern`: mapeo bidireccional cadena/alias → identificador entero compacto (`u128` / `EntityId`), persistido en disco y cacheado en memoria concurrente; una mención reconocida resuelve siempre al mismo id, acelerando traversals y eliminando duplicación léxica.
- Resolución en dos fases: (1) normalización y enlace contra el catálogo y grafos de sinónimos/alias; (2) desambiguación contextual con *Centering Theory* y centros prospectivos (`C_f`) de las interacciones recientes.
- En L2 las proposiciones son tuplas formalizadas centradas en el `EntityId` canónico: un hecho sobre una entidad sigue asociado a su nodo aunque cambie el nombre o pasen sesiones.

**Fundamento citado:** Centering Theory (Grosz, Joshi & Weinstein, 1995); Kehler (coherencia y coreferencia); LoCoMo & LongMemEval (ICLR 2025). La fuente afirma degradación de precisión referencial «superior al 30%» en LLMs comerciales sobre LoCoMo (600 turnos, 32 sesiones) y LongMemEval.

**Implementación declarada:** `src/entity/`, `src/node/unified.rs` (`UnifiedNode`), `vanta-memory/src/core/scene/` y `core/record/l1_dedup.rs`.

**Puente técnico:** D7 identidad (dueña de la spec: MGR-05). Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.7.

## §7 Ámbito 7: Contexto y Procedencia

Fuente: [7. Contexto y Procedencia](https://app.notion.com/p/3dbd044597568128bd97e9b336688f6f?pvs=204)

**Estado declarado en la fuente:** `[REAL v0.9.0]` (metadatos obligatorios de procedencia en `MemoryRecord`, log Merkle en `src/audit.rs`, EU AI Act Art. 50).

**Detalle declarado:**

- Bloque de procedencia obligatorio por registro: `model_id` (p. ej. `claude-3-5-sonnet`, `human:user`), `agent_id`, `session_id` (UUID del hilo), `source_episode_ids: Vec<String>` (turnos L1 que fundamentan) y `derived_from: Vec<String>`.
- Cumplimiento del Art. 50: etiquetado de contenido sintético vs. humano y rastreo causal inverso `trace_lineage(record_id)` hasta las fuentes primarias.
- Ledger tamper-evident: `audit.jsonl` append-only con encadenamiento SHA-256 / raíz Merkle; una alteración o eliminación retrospectiva rompe la validación del árbol.

**Fundamento citado:** W3C PROV-O (`wasDerivedFrom`, `wasAttributedTo`); AuditWeave (2026, hash-chain con detección del 100% de mutaciones no autorizadas); AI Provenance Protocol v1.0-draft & NovaFabric (2026, run capsules y atestación de linaje).

**Implementación declarada:** `src/audit.rs`, `src/sdk/types/record.rs`, `vanta-memory/src/core/memory_generation_log/` y `core/record/l1_writer.rs` (validación previa a inserción).

**Puente técnico:** D6 confianza/procedencia + D3 linaje. Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.6 y §2.1 (etapas de auditoría y linaje).

## §8 Ámbito 8: Consistencia y Conflictos

Fuente: [8. Consistencia y Conflictos](https://app.notion.com/p/3dbd04459756818a9a63c296747f4cdf?pvs=204)

**Estado declarado en la fuente:** `[REAL v0.9.0]` (`FastGate` en `[0.78, 0.92]`, LWW determinista bajo ADR-0055, preservación de versiones).

**Detalle declarado:**

- Bandas de similitud coseno de `FastGate` (write-time, `< 0.1 ms`): `< 0.78` = concepto distinto, admisión directa; `> 0.92` = paráfrasis, deduplicación (`l1_dedup.rs`) actualizando timestamps; `0.78..0.92` = zona crítica de tensión/contradicción → evaluador de conflicto y protocolo de resolución.
- LWW bitemporal multi-escritor: ganador `= max(updated_at_ms, hash(canonical_content))`; desempate criptográfico (`FNV-1a`/`SHA-256`) determinista en todos los nodos contra split-brain.
- La versión perdedora nunca se destruye: `invalid_at_ms = t_now`, `superseded_by = ganador.id` y archivo en la cadena histórica.

**Fundamento citado:** Teoría AGM de revisión de creencias (Alchourrón, Gärdenfors & Makinson, 1985); Jon Doyle (Truth Maintenance Systems); Knowledge Conflicts in LLMs (CARE / ConflictQA / Knowledgeable-R1, ICLR 2026).

**Implementación declarada:** `src/storage/engine/` & `src/lsm.rs`, [ADR-0055](../architecture/adr/ADR-0055-multi-writer-merge-lww.md), `vanta-memory/src/core/record/l1_dedup.rs` (bandas `0.78..0.92`) y `core/reflection/`.

**Puente técnico:** D6 confianza + D5 temporal (dueña de la spec: MGR-06; MGR-12/13 cerradas). Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.6 y §1.5. La banda `0.78..0.92` es la misma que la página «Selección» asocia a `MergePolicy::Supersede` (ver [DOC 2](./gobernanza-6-areas-ciclo-vida.md) §3).

## §9 Ámbito 9: Aprendizaje Institucional y Patrones

Fuente: [9. Aprendizaje Institucional y Patrones](https://app.notion.com/p/3dbd04459756811c8cb3c109bdf99176?pvs=204)

**Estado declarado en la fuente:** `[REAL v0.9.0]` (destilación L1→L2→L3 vía `memory_dream()`, `skill_extractor.rs`, playbooks en `ProceduralStore`).

**Detalle declarado:**

- Pipeline tri-estrato L1 (episodios) → L2 (hechos y grafo) → L3 (`SkillRecord`, playbooks y directivas invariantes).
- `memory_dream()` corre en segundo plano en namespace aislado `dream/<run_id>` sin bloquear lecturas/escrituras calientes; agrupa episodios y contrasta secuencias exitosas contra caminos que fallaron.
- `skill_extractor.rs` destila playbooks con precondiciones, pasos parametrizados y asertos de verificación post-ejecución. Todo playbook nuevo nace `Quarantined`; solo se promueve a L3 global tras validación automática o aprobación humana.
- Doble bucle: un fallo/corrección genera un registro `negative_pattern` en `ProceduralStore`; antes de comandos de alto riesgo el motor consulta L3 y bloquea acciones que coincidan con fallos históricos.

**Fundamento citado:** Argyris & Schön (double-loop learning); Nonaka (SECI); Voyager (2024) & Reflexion (2023), que la fuente cita como mejoras de hasta 15× en velocidad de resolución.

**Implementación declarada:** `vanta-memory/src/core/dream/mod.rs`, `core/skill/skill_extractor.rs`, `core/reflection/` y `src/skills.rs`.

**Puente técnico:** D8 meta + D4 procedimental + D3 semántica (dueñas: MGR-18, MGR-07, MGR-08). Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.8, §1.4, §1.3.

## §10 Ámbito 10: Seguridad y Superficie de Ataque

Fuente: [10. Seguridad y Superficie de Ataque](https://app.notion.com/p/3dbd0445975681d5ab5ec836df8177a8?pvs=204)

**Estado declarado en la fuente:** `[REAL v0.9.0]` (defensa OWASP ASI06, `PromptInjectionGuard`, `forget()` en `src/storage/vfile_crypto.rs`, ledger Merkle).

**Detalle declarado:**

- Modelo de amenaza: el envenenamiento de memoria es un **ataque en tiempo de escritura** que se detona en sesiones futuras; vectores citados: MINJA (inyección indirecta vía RAG, >95% de éxito en sistemas vulnerables), AgentPoison (NeurIPS 2024, >80% ASR con <0.1% de contaminación), MemoryGraft / sleeper poisoning.
- `PromptInjectionGuard` (write-time, `< 0.1 ms`) analiza patrones instruccionales antes de persistir; lo sospechoso se bloquea o queda en cuarentena estricta (`quarantined_at_ms = Some(t)`) fuera del índice caliente.
- Aislamiento RBAC por namespace/tenant y borrado criptográfico `forget(namespace, key)`: destruye las claves del registro/tenant en `vfile_crypto.rs` (crypto-shredding, GDPR Art. 17), en vez de soft delete.
- `audit.jsonl` Merkle: si un atacante altera el log o el `.vanta`, la raíz diverge y el motor para en modo fail-closed.

**Fundamento citado:** OWASP Top 10 for Agentic Applications (2026), ASI06 y ASI01; AgentPoison (NeurIPS 2024) & sleeper memory poisoning (2026); crypto-shredding como única vía técnica de borrado en SSTables inmutables (GDPR Art. 17).

**Implementación declarada:** `src/crypto.rs` & `src/storage/vfile_crypto.rs` (AES-256-GCM / ChaCha20-Poly1305), `src/audit.rs`, `src/rbac.rs` y `vanta-memory/src/core/hooks/`.

**Puente técnico:** D6 confianza/cuarentena en la admisión. Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.6 (campos de cuarentena, `Admission::evaluate`) y §2.1 (etapas 2, 14, 18).

## §11 §5 de «Problema»: la tabla de garantías

Fuente: [Problema](https://app.notion.com/p/3d4d044597568051bbe6cbb8a876e7b7?pvs=204) §5 «Los Diez Ámbitos Afectados por la Falta de Gobernanza». La página sitúa los 10 ámbitos dentro de un argumento mayor: la ventana de contexto no es un sistema de memoria y la gobernanza es gestión del ciclo de vida (qué conservar, recuperar, priorizar, invalidar sin borrar, archivar, no guardar y exponer sin violar privacidad).

| Ámbito afectado | Manifestación del fallo (fuente) | Garantía de VantaDB (fuente) |
|---|---|---|
| 1. Hechos y Verdades | El agente confunde afirmaciones del usuario con inferencias del modelo. | Jerarquía formal de procedencia (asserted vs derived). |
| 2. Relaciones y Causalidad | No conecta por qué una decisión causó un bug o descarte. | Grafo dirigido con aristas tipadas y pesos causales. |
| 3. Orden Temporal | Incapaz de reconstruir la cronología de un proyecto. | Registros ordenados por secuencias de transacción inmutables. |
| 4. Sistema vs Realidad | Confunde cuándo se enteró de un hecho con cuándo ocurrió. | Esquema bitemporal con consultas `AS OF`. |
| 5. Vigencia y Obsolescencia | Usa credenciales, APIs o librerías caducadas. | TTL, expiración y reemplazo por supersession. |
| 6. Identidad y Referencia | Perfiles fragmentados y duplicados del mismo concepto. | Detección de identidades y enlaces de entidad multi-señal. |
| 7. Procedencia y Auditoría | Incapaz de responder «¿quién dijo esto y bajo qué evidencia?». | Metadatos de procedencia inmutables por entrada. |
| 8. Consistencia y Conflictos | Dos directivas contradictorias coexisten sin criterio. | Axiomas de consistencia fáctica y cuarentena de contradicciones. |
| 9. Aprendizaje Institucional | Cada sesión arranca de cero. | Consolidación jerárquica L1→L2→L3 con retención de lecciones. |
| 10. Superficie de Ataque | Vulnerable a inyecciones de memoria y filtraciones entre tenants. | Aislamiento por namespaces y políticas anti-envenenamiento. |

La misma página enumera 8 dimensiones de la memoria agéntica (trabajo, episódica, semántica, procedimental, temporal/bitemporal, confianza y procedencia, identidad, meta-memoria). Son un corte distinto del de los 10 ámbitos: se complementan, no coinciden 1:1 (ver §13).

## §12 Estándares externos que cita el parent

Del parent (§4):

- **OWASP Top 10 for Agentic Applications (2026):** ASI06 (memory and context poisoning) cubierto por los ámbitos 7, 8 y 10; ASI01 (goal hijack / excessive agency) por validación de procedencia y guardias de escritura.
- **HaluMem & MAST (Multi-Agent Safety Testing):** evaluación de deriva epistémica y contaminación cross-agente (ámbitos 1, 6, 8).
- **EU AI Act (Art. 50):** trazabilidad técnica y linaje verificable (ámbito 7).
- **Taxonomía de supersesión y consistencia distribuida:** convergencia con modelos bitemporales estándar (SQL:2011 temporal tables / Snodgrass BCDM).

## §13 Puente con la vista técnica

La vista técnica por dimensión (qué implementa hoy cada D1-D8, precedencia medida en `put`/`search`, fallo parcial) está en [MGR-03](./mgr-03-governance-dimensions.md); el placement core/memoria/MCP en [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md). Esta tabla es una **correspondencia editorial de este doc**, no una tabla de las fuentes:

| Ámbito (10) | Dimensión(es) más cercana(s) en MGR-03 | Sección de MGR-03 |
|---|---|---|
| 1 Hechos y Verdades | D6 confianza + D3 semántica | §1.6, §1.3 |
| 2 Relaciones y Dependencias | D7 identidad/grafo + D3 linaje | §1.7, §2.1 |
| 3 Tiempo y Orden | D5 temporal + D1 trabajo | §1.5, §1.1 |
| 4 Sistema vs. Realidad | D5 temporal | §1.5, §2.2 |
| 5 Vigencia y Obsolescencia | D5 temporal | §1.5 |
| 6 Identidad y Referencia | D7 identidad | §1.7 |
| 7 Contexto y Procedencia | D6 confianza/procedencia + D3 | §1.6, §2.1 |
| 8 Consistencia y Conflictos | D6 confianza + D5 temporal | §1.6, §1.5 |
| 9 Aprendizaje Institucional | D8 meta + D4 procedimental + D3 | §1.8, §1.4, §1.3 |
| 10 Seguridad y Superficie de Ataque | D6 confianza (admisión/cuarentena) | §1.6, §2.1 |

## §14 Fuentes

Todas leídas completas el 2026-12-22 vía Notion MCP:

| ID | Título | URL |
|---|---|---|
| `3dbd0445975681c6b800dbf7babbd2f6` | Los 10 ámbitos afectados (parent) | https://app.notion.com/p/3dbd0445975681c6b800dbf7babbd2f6 |
| `3dbd0445975681fa8d0dd397ca99a472` | 1. Hechos y Verdades | https://app.notion.com/p/3dbd0445975681fa8d0dd397ca99a472 |
| `3dbd0445975681048215e365a9019c93` | 2. Relaciones y Dependencias | https://app.notion.com/p/3dbd0445975681048215e365a9019c93 |
| `3dbd0445975681388ed2d8ce02eb5fe2` | 3. Tiempo y Orden Temporal | https://app.notion.com/p/3dbd0445975681388ed2d8ce02eb5fe2 |
| `3dbd0445975681f39c69e2cd07be6df0` | 4. Tiempo en el Sistema vs. Tiempo en la Realidad | https://app.notion.com/p/3dbd0445975681f39c69e2cd07be6df0 |
| `3dbd04459756811486dbe50acd53d596` | 5. Vigencia y Obsolescencia | https://app.notion.com/p/3dbd04459756811486dbe50acd53d596 |
| `3dbd04459756818197c0eec4f088dd41` | 6. Identidad y Referencia | https://app.notion.com/p/3dbd04459756818197c0eec4f088dd41 |
| `3dbd044597568128bd97e9b336688f6f` | 7. Contexto y Procedencia | https://app.notion.com/p/3dbd044597568128bd97e9b336688f6f |
| `3dbd04459756818a9a63c296747f4cdf` | 8. Consistencia y Conflictos | https://app.notion.com/p/3dbd04459756818a9a63c296747f4cdf |
| `3dbd04459756811c8cb3c109bdf99176` | 9. Aprendizaje Institucional y Patrones | https://app.notion.com/p/3dbd04459756811c8cb3c109bdf99176 |
| `3dbd0445975681d5ab5ec836df8177a8` | 10. Seguridad y Superficie de Ataque | https://app.notion.com/p/3dbd0445975681d5ab5ec836df8177a8 |
| `3d4d044597568051bbe6cbb8a876e7b7` | Problema (§5) | https://app.notion.com/p/3d4d044597568051bbe6cbb8a876e7b7 |

Páginas inaccesibles: ninguna.
