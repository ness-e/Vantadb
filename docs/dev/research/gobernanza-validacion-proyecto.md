---
title: "Gobernanza de memoria: validación del proyecto contra el marco"
kind: research
status: active
description: "Validación de VantaDB contra el marco de gobernanza: los 4 fallos críticos, las 8 dimensiones, los 10 ámbitos y las 6 áreas del ciclo de vida, con evidencia file:line, estado VIVA/PARCIAL/PROPUESTA/AUSENTE, gaps y propuestas priorizadas P0-P2"
tags: [vantadb, memory, governance, research, audit]
---

# Gobernanza de memoria: validación del proyecto contra el marco

> **Naturaleza:** informe de validación. Contrasta lo que la propuesta (Notion `Problema` /
> `Propuesta`) promete contra lo que existe en `HEAD` (`develop`, `a1fb643a2`, 2026-12-22).
> No reescribe las cuatro investigaciones de producto ni la spec: las enlaza y añade la
> evidencia de código verificada en esta sesión.
>
> **Regla de evidencia:** toda afirmación sobre el proyecto lleva `archivo:línea`. Las citas
> externas de Notion provienen de los cuatro research-docs del repo (las páginas de Notion
> no se pudieron re-abrir en esta sesión); los estándares y papers se verificaron con
> `metasearch`/`webfetch` cuando fue posible y lo no verificado se marca
> **[cita NO VERIFICADA]**.

## §0 Método y criterio de estado

**Fuentes leídas completas primero:** [gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md),
[gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md),
[gobernanza-10-ambitos](./gobernanza-10-ambitos.md),
[gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md),
[mgr-03-governance-dimensions](./mgr-03-governance-dimensions.md),
[ADR-0070](./../architecture/adr/ADR-0070-governance-placement.md) (`status: accepted`) y la
sección «Marco de gobernanza» de [SPEC.md](../../specs/SPEC.md) (líneas 159-170).

**Vocabulario de estado** (se usa igual en las cuatro listas):

| Estado | Criterio |
|---|---|
| **VIVA** | Mecanismo en código, activo en el camino por defecto, con test que ejerce la garantía. |
| **PARCIAL** | Mecanismo existe pero es opt-in, vive en una sola casa, no cubre toda la garantía prometida, o carece de test de la garantía. |
| **PROPUESTA** | Hay spec/ADR/fila de Backlog con diseño, sin implementación. |
| **AUSENTE** | Sin código ni spec. |

**Advertencias de medición:** (1) las líneas se verificaron en `HEAD`; MGR-03 puede citar líneas
ligeramente distintas por deriva (p. ej. `link_entities` es hoy `src/entity/linking.rs:581`,
MGR-03 cita `:559`). (2) MGR-03 mide símbolos por fichero: la presencia de un símbolo no prueba
que la garantía se ejerza. (3) `rg` sobre `PromptInjectionGuard` → 0 hits es una afirmación
negativa verificada con búsqueda en todo el árbol, no una impresión.

## Resumen ejecutivo

1. VantaDB tiene **mecanismos reales** para casi todas las garantías del marco: bitemporalidad, supersesión, cuarentena, procedencia, grafo y auditoría encadenada existen en código con tests.
2. El problema dominante no es la ausencia sino la **activación por defecto y la clasificación automática**: los filtros de vigencia y confianza de `search` están **apagados** por defecto (`vector_types.rs:126-127,191`), y la procedencia la **declara el escritor** (`memory.rs:1369-1390`).
3. El `PromptInjectionGuard` que la vista del ámbito 10 declara **no existe** con ese nombre; la heurística equivalente está definida y **sin callers** fuera de tests (`sanitize.rs:101`).
4. La **deriva por resúmenes** (fallo C) es la debilidad más estructural: la política es `MGR-14` y sigue pendiente (`Backlog.md:291`); el guard existente cubre stubs deterministas (`engine.rs:401`), no resúmenes LLM versionados.
5. La **confianza no está calibrada**: el propio contrato lo dice («a range, NOT a calibrated probability», `record.rs:497-498`) y no hay evaluación de calibración.
6. Las **8 dimensiones existen todas** (D1-D8), pero solo D1 está completa en su promesa; D2-D8 son PARCIAL por garantías incompletas o fuera de la operación de memoria.
7. De los **10 ámbitos**, solo 3 tienen garantía completa (relaciones, tiempo, sistema-vs-realidad); 7 son PARCIAL porque la promesa es más amplia que el mecanismo.
8. De las **6 áreas del ciclo de vida**, solo persistencia es VIVA; las otras 5 son PARCIAL (SPLADE no existe, gobernanza de memoria es interna, guard de inyección ausente).
9. El **contrato de fallo parcial de `put`** está sin definir: un `Err` puede significar «nada escrito» o «escrito y parcialmente indexado» (`memory.rs:1876,1914`).
10. **5 gaps P0**: defaults apagados; guard de inyección sin cablear; política de resúmenes ausente; calibración de confianza ausente; contrato de fallo parcial post-commit.

## §1 Fallos críticos

### Fallo A · Autoenvenenamiento (memory poisoning)

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Prevención en escritura (procedencia + admisión) | PARCIAL | `src/admission.rs:211-252` (solo la clase `instruction` se cuarentena) · `src/sdk/api/memory.rs:1369-1390` (procedencia derivada de metadata que declara el escritor) · `:1529` (admisión antes de mutar) | Un escritor que no declara `vantadb.content_kind` entra como `Unclassified` y se admite; no hay clasificador de contenido | Clasificador write-time (origen herramienta/LLM → derivado por defecto) y default-deny para contenido no verificado | FIND nuevo «clasificación automática de procedencia» (extiende MGR-04) | P0 |
| Contención (cuarentena) | VIVA | `src/sdk/types/record.rs:507-522` · `src/sdk/search/page.rs:443-452` · `src/sdk/api/memory.rs:1778-1804` · `tests/quarantine_containment.rs:84-772` (30+ tests) | La cuarentena se entra por flag explícito o por admisión; no hay disparadores automáticos por sospecha de contenido | Set de disparadores de cuarentena (hoy vacío según `Backlog.md:862`) | FIND-975 ya entregó el flujo de revisión; abrir FIND para los disparadores | P1 |
| Jerarquía de confianza (asserted vs derived) | PARCIAL | `src/sdk/types/record.rs:494-500` · `src/sdk/search/page.rs:477-486` · `src/config.rs:1671` | `confidence` es un rango declarado, no una probabilidad calibrada (`record.rs:497-498`); el umbral de config es `None` por defecto | Evaluación de calibración + umbral por política | MGR-18 + FIND nuevo | P0 |
| Evidencia inmutable (L1) | PARCIAL | `src/wal.rs:19-21,90-96` (hash-chain) · `vanta-memory/src/core/memory_generation_log/store.rs:50` (append best-effort con tope) | El hash-chain es del WAL (transporte), no un log de contenido por registro; el generation log es best-effort | Registrar hash de contenido por registro L1 y ofrecer verificación | MEMG-26 (event log semántico) | P1 |
| Tests adversariales | AUSENTE | `tests/security.rs:20` (inyección IQL, no de memoria) · `vanta-memory/tests/l1_contradiction.rs:103` (contradicción) | No hay test de envenenamiento end-to-end estilo AgentPoison/MINJA | Test: escribir contenido malicioso → recuperar → verificar que no se promueve ni se ejecuta | FIND nuevo | P1 |

Lectura: la contención (cuarentena) está bien construida y probada, pero la **prevención** depende de que el escritor se autodeclare. El fallo A queda mitigado solo para quien usa la API con metadata de procedencia correcta.

### Fallo B · Recuperación de información obsoleta

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Supersesión en escritura | VIVA | `src/sdk/api/memory.rs:1623-1688` · `:3466` · `tests/fastgate_and_group_commit_test.rs:68-115` · `tests/time_travel.rs:84` | La supersesión semántica puede fallar en silencio: `let _ = self.supersede(...)` (`memory.rs:1687`) | Contabilizar/registrar el fallo | MGR-03 §6-3 | P1 |
| Filtro bitemporal en lectura | PARCIAL | `src/sdk/search/page.rs:454-476` · `src/sdk/serialization/vector_types.rs:126-127,191` (`exclude_superseded: false` por defecto) | La mitigación **no es el default**: el consumidor debe pedirla; IQL no expone los filtros (`FIND-1133`, `Backlog.md:193`) | Default por política (ON para recall de memoria; OFF solo para inspección) y filtros en IQL | MGR-11 + FIND-1133 | P0 |
| TTL / expiración | VIVA | `src/sdk/api/memory.rs:1771-1773` · `src/storage/engine/mod.rs:753-754` · `vanta-memory/tests/retention_policy.rs` | TTL semántico por tipo pendiente | MGR-09 | P2 |
| Ranking temporal / decaimiento | AUSENTE (en el core) | `src/sdk/search/fusion.rs` (0 hits de `decay`/`recency`) · `vanta-memory/src/core/record/lifecycle.rs:142` (`DecayPolicy`, read-side) | Recupera por similitud pura: lo obsoleto puede rankear más alto que lo vigente | MGR-11 | MGR-11 | P1 |
| Consolidación L2→L3 + grafo de reemplazo | PROPUESTA | `vanta-memory/src/core/dream/mod.rs:847` (`plan_promotion`), `:1143` (`promote_dream_run`), `:382` (`resolve_contradictions`) · `Backlog.md:278` (MGR-08 pendiente) | Sin consolidación automática con puerta de calidad | MGR-08 | P2 |

Lectura: el mecanismo existe y es correcto, pero **el default lo desactiva**. Un consumidor que no configure `exclude_superseded=true` recupera lo superseded igual que un vector store plano: el fallo B persiste por defecto.

### Fallo C · Deriva semántica y procedimental por resúmenes

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Guard de compresión (`summary>original`) | PARCIAL | `vanta-memory/src/context_engine/engine.rs:401` · test `:679` · `compressor.rs:97-122` | El guard cubre la compactación determinista de stubs; no hay versionado de resúmenes LLM ni validación contra el original | MGR-14: versionado + guard generalizado | MGR-14 | P0 |
| Preservación del historial original | PARCIAL | `engine.rs:272` (inyección entera o salto) · `dream/mod.rs:641,1143` (namespace aislado) | L1 se preserva, pero el contexto que ve el modelo puede derivar sin trazabilidad resumen→originales | Registrar `source_ids` del resumen y validarlo | MGR-14 / MEMG-26 | P1 |
| Consolidación asíncrona L2 con grafo causal | PROPUESTA | `dream/mod.rs:382,847,1309` · `Backlog.md:278` | `memory_dream` no construye grafo causal de decisiones | MGR-08 | P2 |
| Protección de L3 contra sobreescritura | PARCIAL | `dream/mod.rs:189` (`validate_axiom_trust_guard`) · `src/skills.rs:72` | Existe para axiomas/dream; no hay invariante de que un resumen no reemplace L3 | MGR-07 / MGR-08 | P2 |
| Tests de deriva | AUSENTE | `vanta-memory/tests/cascade_compaction_count.rs` (conteo, no deriva) | No se mide pérdida semántica del resumen | Benchmark de deriva de resúmenes (§5) | P1 |

Lectura: es el fallo con **menos controles específicos**, como ya advertía [gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §3. La preservación por capas existe; la gobernanza del resumen, no.

### Fallo D · Inyección indirecta de prompts

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Aislamiento por namespace + trust class | PARCIAL | `vanta-memory/src/core/hooks/auto_recall.rs:126-208` · `vantadb-mcp/src/config.rs:281` (`injection_policy`) · `vanta-memory/tests/memg10_trust_gate.rs:106-197` (4 tests) | Son listas de prefijos opt-in, no clasificación del contenido; por defecto todo es `Trusted` | `Tainted` por defecto para fuentes externas + clasificador | FIND-301 | P0 |
| Guard de inyección en write-time | AUSENTE | `PromptInjectionGuard` → 0 hits en el árbol · `vanta-memory/src/utils/sanitize.rs:101` (`looks_like_prompt_injection` definido) · `utils/mod.rs:36` (re-export) · sin callers fuera de tests | El mecanismo que declara el ámbito 10 no existe; la heurística está muerta | Cablear `looks_like_prompt_injection` en la admisión (o justificar su retiro) | FIND nuevo | P0 |
| Cuarentena de instrucciones no autorizadas | PARCIAL | `src/admission.rs:242-252` · `src/sdk/api/memory.rs:1381` | Solo si el escritor declara `content_kind=instruction` | Igual que el fallo A: clasificación automática | MGR-04 follow-up | P1 |
| RBAC por namespace | PARCIAL | `src/rbac.rs` (7.913 B) · `src/lib.rs:158` (`pub(crate) mod rbac`) · `tests/rbac_namespace.rs` | No es API pública; roles no configurables | FIND-301 | P1 |
| Auditoría encadenada | VIVA | `src/audit.rs:185` (`injection`), `:414-466` (hash-chain) · `tests/audit_log.rs` · `vantadb-mcp/src/governance.rs` | La cobertura de denegaciones depende del caller | MGR-04 | P2 |
| Tests end-to-end de inyección | AUSENTE | `memg10_trust_gate` prueba recall, no un ataque write→recall | No hay test que escriba contenido hostil y verifique contención | Test estilo MINJA | FIND nuevo | P1 |

Lectura: la defensa **existe a nivel de política de namespaces** (bien probada), pero no a nivel de contenido. Es el fallo donde la diferencia entre lo declarado y lo medido es mayor.

## §2 Las 8 dimensiones (D1-D8)

> La medición completa por casa, dueño y solapes está en [MGR-03](./mgr-03-governance-dimensions.md) §1. Aquí se resume el estado con criterio y se añade evidencia puntual.

### D1 · Memoria de trabajo (L0)

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Implementación (3 casas) | VIVA | `vanta-memory/src/context_engine/engine.rs:111` (`assemble`), `:285` (`assemble_with_recall`) · `vantadb-mcp/src/context.rs:31` · `src/sdk/api/memory.rs` (store) | El core no conoce `assemble` (MGR-03 §1.1) | Declarar la ausencia como contrato | MGR-03 §6-5 | P2 |
| Presupuesto y compresión | VIVA | `engine.rs:99-113,163-167` · `token_estimator.rs` · `vanta-memory/tests/task_checkpoint.rs` · `context_engine.rs` | Un solo presupuesto mutable compartido (`engine.rs:326`) | Política por sección | MGR-14 | P2 |

Véase [MGR-03 §1.1](./mgr-03-governance-dimensions.md).

### D2 · Memoria episódica (L1)

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Implementación (3 casas) | PARCIAL | `src/entity/scene.rs:77` (`SceneNodeStore`) · `vanta-memory/src/core/scene/` · `vantadb-mcp/src/scenes.rs` · `vanta-memory/tests/scene_tests.rs` | No participa de `put`/`search` de records (deliberado, MGR-03 §1.2); sin fila MGR específica | Documentar la ausencia como contrato | MGR-03 §6-5 | P2 |
| Consolidación de escenas | PARCIAL | `vanta-memory/src/core/dream/mod.rs:1309` (`consolidate_session`) · `vanta-memory/tests/scene_strategy.rs` | La consolidación L2→L3 toca escenas vía MGR-08 | MGR-08 | P2 |

Véase [MGR-03 §1.2](./mgr-03-governance-dimensions.md).

### D3 · Memoria semántica (L2)

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Implementación (3 casas) | VIVA | `src/lib.rs:117` · `src/graphrag/pipeline.rs:120` · `vanta-memory/src/core/dream/` · `context_engine/compressor.rs:54,67,97,154` | GraphRAG es pipeline aparte, no parte de `MemorySearchRequest` (MGR-03 §1.3) | Integrar o documentar la separación | MGR-17 | P1 |
| Consolidación en el camino de escritura | PARCIAL | `src/sdk/api/memory.rs:1842-1848` (linaje) · `dream/mod.rs:847` | La consolidación no está en `put` | MGR-08 | P2 |
| Política de resúmenes | PROPUESTA | `docs/dev/Backlog.md:291` | MGR-14 pendiente | MGR-14 | P0 |

Véase [MGR-03 §1.3](./mgr-03-governance-dimensions.md).

### D4 · Memoria procedimental (L3)

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Implementación (3 casas, triplicada) | VIVA | `src/skills.rs:72` (`SkillStore`) · `vanta-memory/src/core/skill/skill_extractor.rs:209` · `vantadb-mcp/src/skills.rs` · `tests/skills_smoke.rs` · `vantadb-mcp/tests/skills_tests.rs` | Tres implementaciones; dueño fijado por ADR-0070 pero no ejecutado | MGR-07 | P1 |
| Gobernanza de escrituras de skills | PARCIAL | `dream/mod.rs:189` · `src/lib.rs:168` · `Backlog.md:931` (sección «SkillStore fuera de la gobernanza de escrituras») | `SkillStore` no pasa por admisión | MGR-07 | P1 |

Véase [MGR-03 §1.4](./mgr-03-governance-dimensions.md).

### D5 · Memoria temporal (bitemporal)

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Wire y campos | VIVA | `src/sdk/types/record.rs:479-522` · `src/executor.rs:457-511` (`AS OF`) · `tests/executor.rs` `:1329-1343` · `tests/time_travel.rs` | Filtros de vigencia OFF por defecto en `search` | MGR-11 | P0 |
| Bitemporalidad completa | PARCIAL | `invalid_at_ms` retroactivo es v1.0 (`record.rs:489-491`) | No hay corrección retroactiva de la ventana | MGR-09 | P2 |
| Ranking temporal | AUSENTE | `src/sdk/search/fusion.rs` (0 hits) | Solo filtra, no re-rankea por tiempo | MGR-11 | P1 |
| Decaimiento | PARCIAL | `vanta-memory/src/core/record/lifecycle.rs:142` · `vanta-memory/tests/forgetting_curve.rs` | Solo read-side en memoria | MGR-11 | P2 |

Véase [MGR-03 §1.5](./mgr-03-governance-dimensions.md).

### D6 · Memoria de confianza (procedencia)

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Campos y admisión | VIVA | `src/admission.rs:184,211` · `record.rs:494-522` · `src/sdk/api/memory.rs:1529,1775-1804` | Procedencia declarada por el escritor; calibración ausente | MGR-06 / MGR-18 | P0 |
| Cuarentena y abstención | VIVA | `src/sdk/search/page.rs:443-452,518-529` · `tests/quarantine_containment.rs` · `src/config.rs:1658,1671` | Umbral de confianza `None` por defecto | FIND nuevo para el default | P1 |
| Motor de políticas ABAC | AUSENTE | `src/rbac.rs` (`pub(crate)`) · MGR-03 §1.6 («no hay motor de políticas ABAC») | Solo namespaces planos + RBAC interno | FIND-301 | P1 |

Véase [MGR-03 §1.6](./mgr-03-governance-dimensions.md).

### D7 · Memoria de identidad (entidades)

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Entidades y linking | PARCIAL | `src/entity/linking.rs:322` (`ManualLink`), `:366` (`match_score`), `:581` (`link_entities`) · `src/entity/checker.rs` | `auto_resolve_entities` no existe (MGR-03 §1.7) | MGR-05 (spec completa, task en `complete`) | P1 |
| `LabelIntern` | VIVA | `src/node/label.rs:7` (`pub(crate)`) · `src/node/edge.rs:6` | Interno, no expuesto como API de identidad | MGR-05 | P2 |
| Persona y perfil | PARCIAL | `vanta-memory/src/core/persona/` · `core/profile/` | Sin desambiguación asistida por LLM | MGR-05 | P2 |

Véase [MGR-03 §1.7](./mgr-03-governance-dimensions.md) y [mgr-05-entity-resolution](./mgr-05-entity-resolution.md).

### D8 · Meta-memoria

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Dream y reflexión (offline) | VIVA | `vanta-memory/src/core/dream/mod.rs:204,847,1143` · `core/reflection/` · `vanta-memory/tests/dreaming.rs` · `reflection.rs` | Corre offline, no en `put`/`search` (deliberado) | MGR-18 | P2 |
| Reliability, lagunas y revalidación | AUSENTE | MGR-03 §1.8: `reliability` solo aparece en `src/entity/linking.rs:150` (no es meta) | MGR-18 pendiente | MGR-18 | P1 |
| Axiomas y trust guard | VIVA | `dream/mod.rs:189` · `vantadb-mcp/src/axioms.rs` | Promoción L3 con aprobación | MGR-08 | P2 |

Véase [MGR-03 §1.8](./mgr-03-governance-dimensions.md).

## §3 Los 10 ámbitos afectados

> La taxonomía completa y las citas de Notion están en [gobernanza-10-ambitos](./gobernanza-10-ambitos.md). Cada tabla contrasta la garantía de la tabla «Problema §5» con lo que existe en `HEAD`.

### AM1 · Hechos y Verdades

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Jerarquía formal de procedencia (asserted vs derived) | PARCIAL | `record.rs:494-500` · `page.rs:477-481` · `vanta-memory/src/core/record/l1_extractor.rs:80` · `vanta-memory/tests/l1_semantics_v2.rs` | Los campos existen; la jerarquía automática no: `confidence` no está calibrada y el default de procedencia es `Unclassified` | Clasificador + calibración | P0 (ver §6) |

### AM2 · Relaciones y Dependencias

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Grafo dirigido con aristas tipadas y pesos causales | VIVA | `src/graph.rs` · `src/edge_index.rs` · `src/graphrag/expand.rs:13,93` (`max_degree_per_node = 128`) · `tests/graphrag_test.rs:406` · `tests/memory_graph_lineage.rs` | El «análisis de blast-radius» es traversal, no inferencia causal | MGR-17 para la capa causal-LLM | P2 |

### AM3 · Tiempo y Orden Temporal

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Registros ordenados por secuencias de transacción inmutables | VIVA | `src/wal.rs:19-21` (hash-chain) · `src/transcript.rs` · `src/scalar_index.rs` · `vanta-memory/tests/l1_history.rs` | `TemporalIndex` como índice primario es más modesto que lo declarado: el tiempo vive en campos + escalar index | MGR-11 (ranking temporal) | P2 |

### AM4 · Tiempo en el Sistema vs. Tiempo en la Realidad

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Esquema bitemporal con consultas `AS OF` | VIVA | `record.rs:483-493` · `src/executor.rs:457-511` · `src/sdk/search/page.rs:469-476` · `tests/time_travel.rs` · `tests/schema_v2_migration.rs` | Los filtros de vigencia no son default; `invalid_at` retroactivo v1.0 | MGR-11 / MGR-09 | P2 |

### AM5 · Vigencia y Obsolescencia

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| TTL, expiración y reemplazo por supersesión | PARCIAL | `memory.rs:1715-1830,3466` · `src/storage/mod.rs:3` (`archive`) · `src/storage/engine/mod.rs:753-754` · `tests/fastgate_and_group_commit_test.rs:68-115` | La supersesión existe, pero la recuperación no la excluye por defecto (`vector_types.rs:126-127`); decaimiento en el core ausente; MGR-09/MGR-11 pendientes | Default por política + ranking temporal | MGR-11 (P0), MGR-09 (P2) |

### AM6 · Identidad y Referencia

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Detección de identidades y enlaces multi-señal | PARCIAL | `src/entity/linking.rs:322,366,581` · `src/node/label.rs:7` · `vanta-memory/src/core/scene/` | Resolución automática ausente; `LabelIntern` es interno; MGR-05 solo spec | MGR-05 | P1 |

### AM7 · Contexto y Procedencia

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Metadatos de procedencia inmutables por entrada | PARCIAL | `record.rs:504-506` (`derived_from`) · `vanta-memory/src/core/abstractions/types.rs:107-123` (`session_id`, `team_id`, `user_id`, `agent_id`) · `vanta-memory/src/core/scene/scene_index.rs:65` (`source_episode_ids`) · `src/attestation.rs:104` (`PurgeCertificate`) | `model_id` no existe como campo en `vanta-memory` (0 hits); la procedencia por campo es MEMG-22; el contrato de `PurgeCertificate` excluye la ventana de validez y el linaje (`attestation.rs:844`) | MEMG-22 + campo `model_id` | MEMG-22 | P1 |

### AM8 · Consistencia y Conflictos

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Axiomas de consistencia y cuarentena de contradicciones | PARCIAL | `src/utils/duplicate_prevention.rs:362-374` (bandas `0.78..0.92`) · `src/sdk/merge.rs:55` (`MergePolicy`) · `vanta-memory/tests/l1_contradiction.rs:103` · `docs/dev/research/mgr-06-conflict-resolution.md` | La banda vive en el FastGate del core; la dedup L1 en memoria es un juez LLM con `contradicts` (`l1_dedup.rs:148`), no bandas; la política AGM/TMS está en spec, no implementada | MGR-06 | P1 |

### AM9 · Aprendizaje Institucional y Patrones

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Consolidación jerárquica L1→L2→L3 con retención de lecciones | PARCIAL | `dream/mod.rs:847,1143,1309` · `skill_extractor.rs:209` · `vanta-memory/tests/dreaming.rs` · `docs/dev/Backlog.md:277,278,292,304` | Promoción manual/supervisada; MGR-07/08/15/18 pendientes | MGR-08 (P2), MGR-07 (P1), MGR-18 (P1) |

### AM10 · Seguridad y Superficie de Ataque

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Aislamiento por namespaces y anti-envenenamiento | PARCIAL | `src/admission.rs:211-252` · `auto_recall.rs:126-208` · `src/audit.rs:185,414-466` · `src/sdk/api/memory.rs:3021-3106` (`forget` Soft/Hard/Certified) · `tests/certified_delete.rs` · `vanta-memory/tests/gdpr_cascade_forget.rs` | `PromptInjectionGuard` no existe; la heurística no tiene callers; RBAC es `pub(crate)`; no hay test de ataque end-to-end | Cablear guard + clasificador | FIND nuevo (P0) |

## §4 Las 6 áreas del ciclo de vida

> La transcripción de la fuente está en [gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md).

### C1 · Persistencia

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Contenedor `.vanta`, WAL, group commit, recuperación ARIES | VIVA | `src/wal.rs:19-21,85-96,195-206` · `tests/durability_recovery.rs` · `tests/wal_rollback.rs` · `tests/property_durability.rs` · `tests/backup_snapshot` (`vanta-memory/tests/backup_snapshot.rs`) | Fallo parcial post-commit sin contrato (MGR-03 §3.2) | Resultado parcial tipado | ADR nuevo (§6) | P0 |

### C2 · Recuperación

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Hybrid search cuádruple (HNSW + BM25 + SPLADE + GraphRAG 2-hop, RRF) | PARCIAL | `src/sdk/search/fusion.rs` · `src/text_index.rs` · `src/graphrag/expand.rs:33-93` · `tests/sparse_vectors.rs` · `src/sdk/serialization/vector_types.rs:107-111` (`query_sparse`) | **SPLADE no existe**: 0 hits en código Rust; hay sparse vectors con dot bruto. GraphRAG es pipeline aparte, no está en la fusión de `MemorySearchRequest` | Declarar el subconjunto real o implementar SPLADE | Actualizar doc de producto + FIND nuevo para SPLADE | P1 |

### C3 · Selección

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| FastGate, MMR, presupuesto de tokens, reordenamiento perimetral | PARCIAL | `src/utils/duplicate_prevention.rs:346-374` · `src/sdk/search/mmr.rs` · `engine.rs:99-113` · `vanta-memory/src/context_engine/token_estimator.rs` | El reordenamiento perimetral contra Lost-in-the-Middle **no aparece** en código (`perimeter`/`perimetral`/`reorder` → sin implementación en `vanta-memory/src`); el presupuesto por sección es MGR-14 | Implementar o retirar la promesa | FIND nuevo | P1 |

### C4 · Evolución

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Dreaming, contradicciones, poda, promoción de playbooks | PARCIAL | `dream/mod.rs:339,382,847,1143` · `vanta-memory/tests/dreaming.rs` · `vanta-memory/tests/forgetting_curve.rs` · `Backlog.md:278,291,304` | Promoción no automática; deriva por resúmenes sin gobernar; MGR-08/14/18 pendientes | MGR-14 (P0), MGR-08/18 |

### C5 · Gobernanza

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Namespaces, cuotas, cripto-olvido, certificado de purga, linaje bitemporal | PARCIAL | `src/sdk/api/memory.rs:1752-1760` (cuota), `:3021-3106` (`forget`), `src/memory_governor.rs:52-100`, `src/attestation.rs:104`, `src/audit.rs:414-466` | `MemoryGovernor` es `pub(crate)` y `#![allow(dead_code)]` (`memory_governor.rs:1`); el modelo multi-tenant formal es MEMG-25; el cumplimiento EU AI Act está declarado, no mapeado requisito→control→evidencia | MEMG-25 + vista de cumplimiento (§5) | P1 |

### C6 · Seguridad

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Cifrado en reposo, confianza/cuarentena, Zeroize, auditoría | PARCIAL | `src/crypto.rs` · `src/storage/vfile_crypto.rs` · `tests/encryption_at_rest_audit.rs` · `auto_recall.rs:126-208` · `src/audit.rs:414-466` | El guard de inyección de contenido no está cableado; RBAC no es público; el modelo de amenazas no es integral (solo MGR-13 §4 write-time) | Threat model repo-wide (§5) + FIND nuevo | P1 |

## §5 Vistas adicionales necesarias

Estas vistas no están cubiertas por las cuatro investigaciones y son necesarias para cerrar la validación.

| Vista propuesta | Por qué | Qué cubre | Prioridad |
|---|---|---|---|
| **Modelo de amenazas integral** | Hoy solo existe el write-time threat model de cuarentena (MGR-13 §4, `docs/dev/tasks/closed/MGR-13.md`); no hay STRIDE/MITRE ATLAS por frontera (MCP, proxy, import, dream, bindings) | Fallos A y D, superficie de ataque, confianza en el origen, activos y adversarios | P1 (alimenta P0-2 de §6) |
| **Mapa de cumplimiento y privacidad (GDPR/CCPA/EU AI Act)** | `PurgeCertificate` (`attestation.rs:104`) y `audit.jsonl` existen, pero no hay matriz requisito→control→evidencia; el certificado excluye la ventana de validez y el linaje (`attestation.rs:844`) | Art. 17, Art. 12/50, retención, base legal, transferencia | P1 |
| **Multi-tenancy y aislamiento** | Namespaces planos + RBAC `pub(crate)` (`lib.rs:158`); `MemoryScope` formal es MEMG-25 (`Backlog.md:108`) | Aislamiento por tenant, cuotas, fuga cross-tenant | P1 |
| **Presupuesto de memoria y recursos** | `MemoryGovernor` existe pero es interno y tiene `#![allow(dead_code)]` (`memory_governor.rs:1`); el estimador ONNX es heurístico (`:17-31`) | Cuota por namespace, backpressure, OOM, límites de índice vectorial | P1 |
| **Calibración de confianza** | El contrato declara que `confidence` **no** es una probabilidad calibrada (`record.rs:497-498`); no hay ECE/Brier ni política de refuerzo/decaimiento por uso | Fallo A, D6, abstención | P0 |
| **Benchmarks y SOTA 2026** | `docs/user/operations/BENCHMARKS.md` mide latencia, no calidad de memoria; VER-08/09 son filas del plan (`SPEC.md:152`) | Comparación head-to-head (LoCoMo/LongMemEval/BEAM) y recall/precisión/actualización | P1 |
| **Observabilidad y telemetría de gobernanza** | `tests/memory_telemetry.rs` y `operational_metrics.rs` cubren métricas operativas; no hay métricas de gobernanza (tasa de cuarentena, denegaciones de inyección, supersesión, abstención) | SLOs, alertas, diagnóstico de fallos A-D | P1 |
| **Presupuesto de tokens end-to-end** | `token_estimator.rs` y `engine.rs:99-113` presupuestan el contexto, pero no hay contabilidad del prompt total por superficie (proxy, MCP, recall) | Coste y truncado gobernado | P2 |
| **Evaluación de calidad de memoria** | No hay set dorado propio para medir regresiones de memoria (recuperación, abstención, actualización, deduplicación) | Regresiones de las 8 dimensiones y de los 4 fallos | P1 |
| **Contrato de fallo parcial y errores** | MGR-03 §3.2 mide cuatro clases de fallo post-commit conviviendo; `Err` significa hoy dos cosas distintas | Semántica de `put`, reintentos, idempotencia | P0 |

## §6 Propuestas priorizadas

| # | Prioridad | Propuesta | Qué resuelve | Fila que abriría / referencia |
|---|---|---|---|---|
| P0-1 | P0 | Default de recuperación gobernado: activar `exclude_superseded` (y umbral de confianza) por política, no por caller; exponer los filtros en IQL | Fallo B por defecto | `MGR-11` + `FIND-1133` (`Backlog.md:193`) |
| P0-2 | P0 | Cablear clasificación de contenido y guard de inyección: `looks_like_prompt_injection` en admisión, procedencia automática (herramienta/LLM → derived), `Tainted` por defecto para fuentes externas | Fallos A y D | FIND nuevo «clasificación automática de procedencia e inyección» (extiende `MGR-04`/`FIND-301`) |
| P0-3 | P0 | Política de resúmenes: versionado, guard generalizado `summary>original`, `source_ids` trazables | Fallo C | `MGR-14` (`Backlog.md:291`) |
| P0-4 | P0 | Evaluación y calibración de confianza: medir ECE/Brier, definir refuerzo/decaimiento por uso y umbral por política | Fallo A / D6 | `MGR-18` (`Backlog.md:304`) + FIND nuevo de calibración |
| P0-5 | P0 | Contrato de fallo parcial de `put`: resultado parcial tipado y contabilización de los `let _` post-commit | Ambigüedad `Err`/durable | `MGR-03` §6-2/§6-3 + ADR nuevo |
| P1-1 | P1 | Set de disparadores de cuarentena automática | Contención proactiva | FIND nuevo (el flujo ya existe, `Backlog.md:862`) |
| P1-2 | P1 | Test de envenenamiento end-to-end (write→recall→no promoción) | Fallos A y D | FIND nuevo |
| P1-3 | P1 | Declarar o implementar SPLADE y el reordenamiento perimetral | Paridad doc↔código | FIND nuevo (C2/C3) |
| P1-4 | P1 | Ejecutar ADR-0070: dueño único de D4 y `MemoryRecord` canónico con vistas derivadas | Duplicación de contrato | `MGR-07` + fila derivada de ADR-0070 |
| P1-5 | P1 | Threat model repo-wide + mapa de cumplimiento | Ordena P0-2 y la evidencia legal | FIND nuevo (docs) |
| P1-6 | P1 | Modelo multi-tenant formal | Aislamiento | `MEMG-25` (`Backlog.md:108`) |
| P2-1 | P2 | Ranking temporal y decaimiento en la fusión | Relevancia temporal | `MGR-11` |
| P2-2 | P2 | `invalid_at_ms` retroactivo y auditoría de vigencia | Bitemporalidad completa | `MGR-09` (`Backlog.md:279`) |
| P2-3 | P2 | Grafo causal de decisiones en la consolidación | Ámbito 9 | `MGR-08` (`Backlog.md:278`) |
| P2-4 | P2 | Procedencia multi-fuente por campo (`track_property_source`) | Ámbito 7 | `MEMG-22` (`Backlog.md:77`) |
| P2-5 | P2 | Exponer métricas de gobernanza (cuarentena, denegaciones, abstención) | Observabilidad | FIND nuevo |

## §7 Referencias

**Investigaciones de producto (fuente de este informe):**

- [gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) — las 8 dimensiones como marco de producto.
- [gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) — los 4 fallos críticos y sus mitigaciones declaradas.
- [gobernanza-10-ambitos](./gobernanza-10-ambitos.md) — los 10 ámbitos afectados y la tabla de garantías de «Problema §5».
- [gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) — las 6 áreas del ciclo de vida.

**Vistas técnicas y de placement:**

- [mgr-03-governance-dimensions](./mgr-03-governance-dimensions.md) — D1-D8 medidas, precedencia y fallo parcial.
- [mgr-05-entity-resolution](./mgr-05-entity-resolution.md) · [mgr-06-conflict-resolution](./mgr-06-conflict-resolution.md) · [MGR-09-retention-policy](./MGR-09-retention-policy.md).
- [ADR-0070](./../architecture/adr/ADR-0070-governance-placement.md) (`accepted`) · [ADR-0046](./../architecture/adr/ADR-0046-schema-v2-migracion-unica.md) · [ADR-0028](./../architecture/adr/ADR-0028-core-decay-supersession.md) · [ADR-0055](./../architecture/adr/ADR-0055-multi-writer-merge-lww.md) · [ADR-0057](./../architecture/adr/ADR-0057-encryption-at-rest.md) · [ADR-0063](./../architecture/adr/ADR-0063-host-wiring-home-vanta-memory.md) · [ADR-0054](./../architecture/adr/ADR-0054-scheduler-host-vantadb-server.md).
- [SPEC.md](../../specs/SPEC.md) · §Marco de gobernanza (líneas 159-170) · [Backlog.md](../Backlog.md) · [avance/vanta-memory](../avance/activo/vanta-memory.md) · [avance/core-engine](../avance/activo/core-engine.md).

**Fuentes externas citadas por los cuatro documentos de producto** (leídas originalmente vía Notion MCP; no re-verificables en esta sesión):

- Hub 8 dimensiones: <https://app.notion.com/p/3dbd044597568155b405ef6f2e0dbc50>.
- 10 ámbitos (parent): <https://app.notion.com/p/3dbd0445975681c6b800dbf7babbd2f6>.
- 6 áreas del ciclo de vida (parent): <https://app.notion.com/p/3dbd044597568130b282d08c3fb83140>.
- Problema: <https://app.notion.com/p/3d4d044597568051bbe6cbb8a876e7b7> · Propuesta: <https://app.notion.com/p/3d4d0445975680cf9b5ecde4dd944c7c>.
**Estándares y ataques citados por los cuatro documentos de producto** (verificados en esta sesión con `metasearch`/`webfetch` salvo donde se indica):

- OWASP Top 10 for Agentic Applications 2026, ASI06 *Memory & Context Poisoning* y ASI01 *Agent Goal Hijack*: <https://genai.owasp.org/agentic-applications-2026/asi06-memory-context-poisoning/> (varias fuentes independientes coinciden en la numeración ASI01-ASI10).
- AgentPoison: Chen, Xiang, Xiao, Song, Li, *AgentPoison: Red-teaming LLM Agents via Poisoning Memory or Knowledge Bases*, <https://arxiv.org/abs/2407.12784>.
- MINJA: Dong, Xu, He, Li, Tang, Liu, Liu, Xiang, *Memory Injection Attacks on LLM Agents via Query-Only Interaction*, <https://arxiv.org/abs/2503.03704> (la página de arXiv no declara el venue «NeurIPS 2025» que cita el research-doc de producto: [cita NO VERIFICADA] para el venue).
- MemoryGraft: <https://arxiv.org/abs/2512.16962>.
- W3C PROV-O: <https://www.w3.org/TR/prov-o/> · EU AI Act: <https://eur-lex.europa.eu/eli/reg/2024/1689/oj> · GDPR: <https://eur-lex.europa.eu/eli/reg/2016/679/oj> (URLs oficiales no consultadas en esta sesión).
