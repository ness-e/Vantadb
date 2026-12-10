---
title: "Auditoría documental: espacio Notion «VantaDB Docs» frente al código"
kind: review
status: active
description: "Auditoría de ~157 páginas de Notion contra el código, con clasificación TRUE/PARTIAL/FALSE/NOT FOUND por claim y evidencia archivo:línea"
tags: [review, docs]
---

# Auditoría documental completa: espacio Notion «VantaDB Docs» ↔ código de VantaDB

**Fecha:** 2026-12-08 · **Repo:** `C:\Users\Eros\VantaDB Proyect\VantaDB` · **Versión del árbol:** workspace `0.10.0` (sin liberar; último tag `v0.9.0`)
**Alcance:** ~157 páginas del espacio Notion «VantaDB Docs» — hub, PDR estratégico, arquitectura, storage, ADRs, DX, benchmarks, scope, 10 ámbitos, 8 dimensiones, 6 áreas del ciclo de vida, track PI, Research 2026, Reviews 2026 y espacio archivado.
**Método:** 2 tandas de lectura; 16 subagentes de verificación en paralelo; cada claim contrastado contra el código con evidencia `archivo:línea`. Los Anexos A y B reproducen los 16 informes crudos sin recortes.

**Cómo leer este documento.** El código es la fuente de verdad. Cada claim se clasifica como `TRUE` (existe tal cual), `PARTIAL` (existe con otro nombre, otra ubicación u otro número), `FALSE` (se afirma algo que no existe o es distinto) o `NOT FOUND` (no hay rastro). Las citas `archivo:línea` remiten al repo.

---

## 0. Resumen ejecutivo

**Veredicto.** El corpus de Notion es coherente como *narrativa de producto* y describe con acierto varios mecanismos reales del motor (WAL con hash-chain, group commit, RRF k=60, MMR, MemoryGovernor, Dreaming aislado, `forget()` certificado, Fellegi-Sunter, Merkle audit). Pero como *descripción del sistema* mezcla tres materiales sin etiquetar: lo que existe, lo que está diseñado y lo que se inventó. La mayoría de las páginas técnicas declara `[REAL]` sobre las tres cosas por igual.

**Cifras de la verificación (2 tandas, 16 subagentes):**

| Subárbol | Páginas | Resultado |
|---|---|---|
| 6 áreas del ciclo de vida | 6 | 6/6 con al menos una afirmación falsa |
| 8 dimensiones de la memoria | 8 | solo 1/8 coincide plenamente (D8 Meta-Memoria) |
| 10 ámbitos afectados | 10 | 10/10 con al menos una afirmación falsa |
| Track PI (MGR-22/23/24) | 3 | 3/3 parcialmente falsos; MGR-23/24 son solo especificación |
| Guía de benchmarks | 1 | `< 2 ms` híbrido contradicho por los propios benchmarks |
| Research 2026 | 21 | mayoría sostenida; varias notas describen gaps ya cerrados |
| Reviews 2026 | 45 | 5 hallazgos siguen abiertos de verdad; varios cuerpos leen como actuales sin cierre |
| Espacio archivado | 22 | 19 vacías; versión `v0.5.0` presentada como actual |

**Los 5 hallazgos que más pesan:**

1. **Contrato de storage falso en todo el corpus.** «Un solo archivo `.vanta` / `workspace.vanta`» no existe: el storage root es un **directorio** (`data/vstore_L0..L3.vanta`, `vanta.shard0..3.wal`, `vector_index.bin`, `keyspaces/`, `.vanta.lock`; `src/storage/engine/init.rs:469`). Y el WAL no es v4: es **v3 en claro / v5 cifrado**, con v4 legacy rechazado al abrir (`src/wal.rs:26,65,72`).
2. **Las latencias de cabecera están contradichas por sus propios benchmarks.** El retrieval híbrido no es `< 2 ms` p99: lo medido es 12–15 ms en el mejor caso y 2030 ms p99 en 10k×1536d (`docs/user/operations/BENCHMARKS.md:441,515`). Solo el HNSW vectorial canónico cumple (p99 1.445 ms a 100K GloVe-100d). FastGate `< 0.1 ms` no tiene medición commiteada.
3. **FastGate no es lo que dicen las páginas.** No es una compuerta pre-LLM de intención: es un **filtro de deduplicación en escritura** con bandas 0.92 / 0.78 (+Jaccard 0.85) en `src/utils/duplicate_prevention.rs:344-382`.
4. **Varios mecanismos centrales de la narrativa no existen en código.** SPLADE, cross-encoder reranking, `PromptInjectionGuard`, `TrustGate`, `TemporalIndex`, `GraphEngine`, `EntityNode`, `ProceduralStore`, `Playbook`, `EpisodicStore`, `SemanticStore`, `KnowledgeGraph`, `ConfidenceRecord`, `VantaValue`, `trust_score`, `recorded_at_ms` como campo de `MemoryRecord`, operadores de Allen, `trace_lineage()`. La resolución de entidades con fusión reversible está explícitamente en `[PROPUESTA v1.0]`.
5. **Bitemporalidad solo de valid-time.** `valid_at_ms`/`invalid_at_ms` y `AS OF` existen (`src/sdk/types/record.rs:376-386`, `src/executor.rs:501`), pero no hay eje de transaction-time consultable: `AS OF` filtra la ventana de validez y devuelve el payload actual, no un snapshot histórico.

**Lo que sí está certificado.** LongMemEval-S 500q: `recall_all@5 = 0.8872`, `recall_any@5 = 0.9787`, gate ≥ 0.85 PASS, 0 tokens LLM (`evals/results/longmemeval_ablation_all_fixed.json:105-112`; `BENCHMARKS.md:3290`). Matiz: la corrida se hizo en `develop` el 2026-11-22 con `bge-small-en-v1.5`, la versión 0.10.0 no está liberada y el dataset completo no está commiteado.

**Patrón de fondo.** La documentación se escribió desde la intención y la literatura académica, no desde el código, y no existe un paso mecánico que confronte cada claim antes de publicar. El propio corpus lo sabe: la Regla 11 prohíbe claims sin respaldo, la guía de benchmarks exige mediana de 3–5 corridas, y los reviews tienen toggles de vigencia que detectan exactamente este problema; pero esas correcciones no se propagaron hacia arriba.

---

## 1. Marco de evaluación

La documentación organiza el producto con cuatro taxonomías que se cruzan:

- **6 áreas del ciclo de vida** (persistencia, recuperación, selección, evolución, gobernanza, seguridad): qué hace el sistema con los datos a lo largo del tiempo.
- **8 dimensiones de la memoria** (trabajo, episódica, semántica, procedimental, temporal, confianza/procedencia, identidad, meta-memoria): qué necesita recordar un agente.
- **10 ámbitos afectados**: los modos de fallo que la memoria gobernable evita.
- **Capas L0→L3**: la tubería cognitiva (`vanta-memory/src/lib.rs:38-39`): L0 captura, L1 registros, L2 escenas, L3 persona.

Más el **track PI** (memoria de proyecto e ingeniería: repo-map, ADRs, bug→fix). El contraste correcto no es "¿lo dice la página?", sino "¿existe la capacidad, con qué nombre, en qué archivo, y quién la gobierna?".

---

## 2. Las 6 áreas del ciclo de vida: desarrollado, implícito y faltante

**Cuadro general**

| Área | Mecanismo real | Estado | Falsos principales |
|---|---|---|---|
| Persistencia | StorageEngine en directorio, WAL v3/v5, Fjall, VantaFile mmap, group commit | 🟢 desarrollada | "contenedor único `.vanta`", "WAL v4", snapshots COW+S3 |
| Recuperación | HNSW + BM25 + RRF k=60, GraphRAG 2-hop, `AS OF` | 🟡 parcial | SPLADE, cross-encoder, "RRF Min-Max", `< 2 ms` |
| Selección | FastGate por bandas, MMR, token budget | 🟡 parcial | λ=0.7, refuerzo Ebbinghaus +0.05, Border Reordering |
| Evolución | Dreaming aislado con dry-run y promoción idempotente | 🟢 desarrollada | fórmula Ebbinghaus con estabilidad S, criterios de poda |
| Gobernanza | MemoryGovernor, OLD-21, ForgetMode, PurgeCertificate, audit Merkle | 🟡 parcial | `ConfidenceRecord`; certificado sin raíces Merkle |
| Seguridad | AES-256-GCM + HKDF + KEK/DEK, Zeroize, AdmissionPolicy, TrustClass | 🟡 parcial | `TrustGate`, umbral 0.40, ChaCha20, "WAL v4/VFILE v3" |

### 2.1 Persistencia
- **Desarrollado:** storage root = directorio gestionado (`src/storage/engine/init.rs:469`); `VFILE_VERSION = 2` plano y `VFILE_ENCRYPTED_VERSION = 4`; sobre AEAD por nodo (`src/storage/vfile.rs:81-83`); WAL v3 con hash-chain SHA-256 (`src/wal.rs:18-21`), `CHAIN_GENESIS`, CRC32C, hash y CRC sobre ciphertext para verificación sin clave; group commit 2 ms/64 ops por defecto (`src/config.rs:219-221`); alineación 64B; backend Fjall por defecto (`src/backend.rs:134-143`), RocksDB opcional.
- **Implícito:** recuperación tras crash con replay y undo de transacciones no comprometidas (`src/storage/engine/init.rs:798-953`) — funciona, pero el código no se llama "ARIES" ni implementa su modelo completo.
- **Faltante / falso:** no hay contenedor de archivo único; no hay WAL v4 vigente; los snapshots nativos solo existen en RocksDB (`src/backend.rs:244-253`) y el MANIFEST de backup usa CRC32C, no SHA-256 (`src/cli_handlers/backup.rs:27-32`); no hay replicación S3/GCS; `recorded_at_ms` no está en `MemoryRecord`.
- **Gobernanza:** WAL como árbitro de commit, `SyncMode` configurable (puede ser `Never`, `src/config.rs:131-148`), lock `.vanta.lock`, backup/restore con marcador `.restore_pending`.
- **Investigar:** cobertura de snapshots con Fjall; PITR; comportamiento de durabilidad bajo `SyncMode::Periodic/Never`; coste real de fsync por plataforma.

### 2.2 Recuperación
- **Desarrollado:** HNSW en mmap, BM25 Okapi nativo (k1=1.2, b=0.75, `src/text_index.rs:36-39`), fusión RRF k=60 (`src/search_profile.rs:20`), `ef_search` adaptativo por selectividad (`src/cost_estimator.rs:30-37`), GraphRAG de 2 saltos con `max_degree_per_node = 128` (`src/graphrag/pipeline.rs:68`, `src/graphrag/expand.rs:13`), filtro `as_of` de valid-time en el executor (`src/executor.rs:501`), MMR determinista.
- **Implícito:** el filtro temporal por nodo es O(1) una vez elegido el candidato, pero no se empuja al índice; el operador `AND` existe solo en la gramática IQL, no como operador pleno del índice.
- **Faltante / falso:** SPLADE no existe (0 coincidencias; ADR-0011/0058 lo rechazaron); no hay cross-encoder; RRF no lleva normalización Min-Max (vive en MMR); no hay `score × trust_score`; las etiquetas `RELATES_TO`/`CAUSED_BY` no existen como tales; `< 2 ms` híbrido no se cumple.
- **Gobernanza:** `exclude_superseded`, `valid_window`, `as_of_ms`, cuotas de memoria.
- **Investigar:** latencia real del híbrido a escala; push-down del filtro temporal al índice; utilidad real de un reranker; coste de GraphRAG en grafos densos.

### 2.3 Selección
- **Desarrollado:** FastGate en `src/sdk/api/memory.rs:1323-1503` + `src/utils/duplicate_prevention.rs:341-383` (Bloom XxHash64 de 100k bits con 3 sales, Jaccard, bandas ≥0.92 / 0.78–0.92 / <0.78 con Jaccard ≥0.85); `MergePolicy::Supersede`; MMR en `src/sdk/search/mmr.rs` con `DEFAULT_FETCH_MULTIPLIER=5` y `MAX_MMR_CANDIDATES=16384`; presupuesto de tokens en el context engine.
- **Implícito:** el refuerzo por duplicado (`reinforce(Used)` → confianza +0.05) cumple parte del papel del "Ebbinghaus" que la página atribuye.
- **Faltante / falso:** λ por defecto es **0.5**, no 0.7 (`src/sdk/serialization/vector_types.rs:77-94`); no hay Border Reordering; `0.08 ms` promedio no consta en código, docs ni benches; el refuerzo no es `hit_count/trust_score`.
- **Gobernanza:** bandas de similitud, presupuesto de tokens, MMR.
- **Investigar:** medición de latencia de FastGate; si conviene un reordenamiento perimetral; calibración de λ.

### 2.4 Evolución
- **Desarrollado:** Dreaming en `vanta-memory/src/core/dream/mod.rs` (worker por idle, default 600 000 ms), aislamiento `dream/<session>/<run_id>` con `run_id` hex de 16 caracteres derivado de UUIDv7, trait `Dreamer` con degradación determinista sin LLM, `plan_promotion()` en dry-run y `promote_dream_run()` idempotente (`dream/mod.rs:936`).
- **Implícito:** la retención exponencial por tipo (`R = 2^(-edad/half_life)`, `lifecycle.rs:183-207`) y el decaimiento `heat >>= 1` cubren parte de lo que la página llama "poda sináptica".
- **Faltante / falso:** la fórmula Ebbinghaus con estabilidad S y refuerzo +0.05 no existe; la poda real es `heat <= 1`, no `R<0.15 + sin enlaces + 30 días`; `mark_contradiction` fija `superseded_by` pero no `invalid_at_ms`; la abstracción procedimental a >50 ocurrencias no está verificada.
- **Gobernanza:** namespaces aislados, dry-run, gate de calidad, promoción idempotente (`ADD/UPDATE/DELETE/NOOP`).
- **Investigar:** calidad de las promociones Dream; criterios de poda; si el `heat` entero es suficiente frente a una estabilidad real.

### 2.5 Gobernanza
- **Desarrollado:** `MemoryGovernor` (`src/memory_governor.rs:52-100`, target 0.75, low 90% del target, high 100%), guardia OLD-21 en el executor (`src/executor.rs:889-894`), `ForgetMode` Soft/Hard/Certified, `PurgeCertificate` (`src/attestation.rs:104`), `audit.jsonl` con cadena Merkle SHA-256 verificable (`src/audit.rs:463`), TTL + `purge_expired`, cuarentena, aislamiento por namespace y RBAC.
- **Implícito:** el hilo de desalojo lo aporta el llamador (`should_evict`/`try_start_eviction`), no el governor.
- **Faltante / falso:** `ConfidenceRecord` no existe; el `PurgeCertificate` no tiene raíces Merkle (campos: namespace/key/node_id/surfaces/chain/integrity.sha256) y su integridad es un self-hash SHA-256, no una firma ("does not authenticate"); el WAL deja tombstone append-only y backups/archivados quedan fuera del olvido certificado; falta `NamespaceDelete` en RBAC (FIND-301).
- **Gobernanza:** es el área que más mecanismos reales concentra (ver §6).
- **Investigar:** firma del certificado; alcance del olvido certificado más allá de los datos activos; permisos RBAC completos; fail-closed automático ante divergencia Merkle (hoy solo `vanta-cli verify` manual).

### 2.6 Seguridad
- **Desarrollado:** AES-256-GCM con HKDF-SHA256 y registro KEK/DEK (`src/crypto.rs:8,42,767-785`; `src/crypto/registry.rs:78-80`), clave maestra desde Env/File/Command (`src/crypto.rs:226-241`), HNSW imagen v9 cifrada, `kv_crypto.rs` en `backends/`, `Zeroize` obligatorio, cuarentena vía `AdmissionPolicy` (`src/admission.rs:184-189`), clases de confianza de namespace (`TrustClass`/`InjectionPolicy`, `auto_recall.rs:124-190`) y RBAC in-process (`src/rbac.rs`).
- **Implícito:** `sanitize_text` elimina tags de memoria inyectados en captura y consulta (`vanta-memory/src/utils/sanitize.rs:42-101`); el detector `looks_like_prompt_injection` existe pero no está cableado fuera de tests.
- **Faltante / falso:** no existe `TrustGate` como tipo ni la política `trust_score < 0.40`; no hay `PromptInjectionGuard`; no hay ChaCha20-Poly1305 (solo AES-256-GCM); `TenantId` no existe; las versiones cifradas citadas están desfasadas (WAL v5, VFILE v4) y el "HNSW v9" solo aplica al cifrado (plano v8).
- **Gobernanza:** cifrado por namespace, cuarentena, trusted/tainted, RBAC, límites de tamaño.
- **Investigar:** cablear el detector de inyección; modelo de amenaza de MINJA/AgentPoison con evals propias; aislamiento multi-tenant real; fail-closed ante manipulación.

---

## 3. Las 8 dimensiones de la memoria: qué existe y qué se puede representar

**Scorecard**

| # | Dimensión | Capacidad en código | Nombre propio en código | Desarrollo | Structs/nombres inventados |
|---|---|---|---|---|---|
| D1 | Trabajo | Sí, dispersa | No | 🟡 parcial | `WorkingMemory`, `ContextCompressor`, `MemoryMessage` |
| D2 | Episódica | Sí (L1 records + FastGate) | No | 🟡 parcial | `EpisodicStore`, `BloomFilter` |
| D3 | Semántica | Sí (L2 escenas + grafo + GraphRAG) | Parcial | 🟡 parcial | `SemanticStore`, `KnowledgeGraph`, `HnswIndex`, `BM25Index` |
| D4 | Procedimental | Sí (SkillStore + BugFixPattern) | Parcial | 🟡 parcial | `ProceduralStore`, `Playbook`, `SkillExtractor` (solo `SkillExtractorConfig`) |
| D5 | Temporal | Valid-time sí; transaction-time no | Parcial | 🟢 la más fiel | `recorded_at_ms` en el record, `TemporalIndex` |
| D6 | Confianza | Sí (2 clases + linaje) | No | 🟡 parcial | `trust_score`, 4 clases (0.85/0.60/1.00/0.40) |
| D7 | Identidad | Parcial (linking) | Parcial | 🔴 la más incompleta | `EntityNode`, struct `FellegiSunter`, Jaro-Winkler |
| D8 | Meta-Memoria | Sí | Sí | 🟢 plena | `memory.introspect()`, `coverage_score`, `vanta explain` |

### D1 · Memoria de Trabajo
- **Representado:** `ThreadStore` en `src/agentic/thread.rs:168` (structs `Message`, `MessageThread`; TTL a nivel de thread, no por mensaje); `vanta-memory/src/context_engine/` con `assemble` (`engine.rs:110`), estimador de tokens y compresión por umbrales `INITIAL_THRESHOLD=7` → `FLOOR_THRESHOLD=1`; `MMD` = memoria de tarea actual (`TaskMemory`), no "Memory Markdown Document" (Mermaid fue descartado, D23).
- **Falta:** los tres structs centrales no existen; no hay API de checkpoint explícita (el WAL del StorageEngine cubre la durabilidad); el test citado `tests/agentic_thread_test.rs` no existe (real: `tests/message_thread_test.rs`).
- **Cómo podría representarse:** envolver lo existente en tipos con nombre (`WorkingMemory` como façade de `ThreadStore` + `context_engine::assemble` + `TaskMemory`) en lugar de inventar un almacén nuevo. Es una capa de naming, no de arquitectura.
- **Gobernanza:** TTL del thread, presupuesto de tokens, WAL.
- **Investigar:** si el agua al 75% y la compresión MMD valen la pena como contrato público; checkpoint/reanudación tras crash a nivel de thread.

### D2 · Memoria Episódica
- **Representado:** L1 = registros (`vanta-memory/src/core/record`); FastGate como `enum FastGateDecision` + `fast_gate_classify` (`duplicate_prevention.rs:344`); Bloom dentro de `DuplicatePreventionFilter` (3 sales exactas `0x5A/0x3C/0x1E`); bandas exactas; `MergePolicy::Supersede`; `LABEL_SUPERSEDED_BY` (`src/sdk/api/graph.rs:25`).
- **Falta:** `EpisodicStore` no existe; `hit_count`/`trust_score++` no existen (el NOOP hace `reinforce(Used)` → confianza +0.05); el gate `0.85` es de `eval_longmemeval.py`, LoCoMo reporta recall@5/10 sin juez.
- **Cómo podría representarse:** un alias/vista `EpisodicStore` sobre L1 records; renombrar el refuerzo a `confidence`.
- **Gobernanza:** bandas de dedup, supersesión, TTL.
- **Investigar:** si el Bloom+Jaccard+HNSW top-5 es suficiente frente a memoria episódica larga; coste del dedup.

### D3 · Memoria Semántica
- **Representado:** L2 = escenas (`vanta-memory/src/core/scene`); grafo real `GraphTraverser` (`src/graph.rs:18`) y `GraphRagPipeline` (`src/graphrag/pipeline.rs:7`); RRF k=60 en el planner (`src/planner.rs:161-229`); en GraphRAG, el score es `0.6*norm_seed + 0.3*hop_boost + 0.1*degree_factor` (`retrieve.rs:83`) con Min-Max real (`:35-51`, FIND-608); `extract_content` con `FIELD_PAYLOAD` (GR-03).
- **Falta:** `SemanticStore`, `KnowledgeGraph`, `BM25Index`, `HnswIndex` no existen; el rango `retrieve.rs:54-65` no es la fusión RRF que la página le atribuye; el bench `canonical_p99` mide HNSW de 100K, no GraphRAG de 50k nodos.
- **Cómo podría representarse:** una fachada semántica sobre `GraphRagPipeline` + escenas + text_index, con los nombres reales (`CPIndex`, `HnswNeighborIndex`).
- **Gobernanza:** bitemporal, `max_degree_per_node`, Min-Max.
- **Investigar:** si el recall recorre el grafo de verdad (hoy el pipeline GraphRAG es una rama separada); calidad del grafo.

### D4 · Memoria Procedimental
- **Representado:** `SkillStore` (`src/skills.rs:72`) con `check_version`/`commit_new_head` (`:742,769`), `SkillRecord` en `src/sdk/types.rs:639`; `BugFixPattern`/`record_bugfix`/`query_bugfix` (`src/skills.rs:41,486`); REST `/api/v2/skills` (`src/server/router.rs:255-259`); MCP `skill_list/view/create/update/patch/files_write` (`vantadb-mcp/src/skills.rs:264-268`).
- **Falta:** `ProceduralStore` no existe (L3 real = persona, `vanta-memory/src/lib.rs:38-39`); `Playbook` no existe; `skill_get` y `skill_archive` no existen; el error de conflicto es `Error::ExecutionConflict`, no `VersionConflict`; `SkillExtractor` es solo `SkillExtractorConfig`.
- **Cómo podría representarse:** `SkillStore` **es** el almacén procedimental; bastaría documentarlo así y mover la faceta "playbook" a `BugFixPattern`.
- **Gobernanza:** control de versión optimista, owner, expiración.
- **Investigar:** si las skills deben vivir en L3 o en un namespace propio; paridad de métodos de grafo en Python (`remove_edge` ausente).

### D5 · Memoria Temporal (Bitemporal)
- **Representado:** `valid_at_ms`/`invalid_at_ms` con semántica `[valid, invalid)` (`src/sdk/types/record.rs:376-386`), `superseded_by` (`:372`), `AS OF` en IQL (`src/parser/mod.rs:1441-1511`), executor (`src/executor.rs:447-502`) y opciones `as_of_ms` de list/search (`record.rs:560-565`); `invalid_at_ms`/`superseded_by` en supersede; `src/migration.rs` con backfill v1→v2.
- **Falta:** `recorded_at_ms` no es campo del record (solo `ContradictionProvenance`, `lifecycle.rs:64`); `Edge` no tiene campos bitemporales (`src/node/edge.rs:9-22`); no existe `SearchQuery`; el filtro `as_of` se aplica en el executor, no en el plan físico; no existe `tests/temporal_test.rs`.
- **Cómo podría representarse:** añadir `recorded_at_ms` al record (la version history ya guarda versiones) y extender `AS OF` para consultar el eje de transacción; añadir `valid_at/invalid_at` a `Edge`.
- **Gobernanza:** esquema v2, migración, supersesión.
- **Investigar:** si el usuario necesita de verdad transaction-time o basta valid-time; semántica de `AS OF` con correcciones retroactivas.

### D6 · Memoria de Confianza (Procedencia)
- **Representado:** `confidence`/`confidence_class`/`derived_from` (`record.rs:389-399`), `DERIVATION_DISCOUNT=0.9`, refuerzo +0.05 / decaimiento −0.10 (`record.rs:154-159`, `memory.rs:3257`), `audit.jsonl` Merkle (`src/audit.rs:23-26,429-464`), `PurgeCertificate` + `ForgetMode::Certified`.
- **Falta:** `trust_score` no existe; solo 2 clases (`Asserted`/`Derived`), no 4 con esos valores; W3C PROV-DM solo como metadata Art. 50 opcional (`record.rs:315`); los tests citados (`audit_test.rs`, `attestation_test.rs`, `crypto_tests.rs`) no existen con ese nombre.
- **Cómo podría representarse:** `confidence` ya es el score; una calibración (ECE/temperature scaling) daría el "trust" que la página promete, y PROV-DM podría emitirse como JSON-LD opcional.
- **Gobernanza:** linaje obligatorio para `Derived` (rechazo sin padres, `src/sdk/api.rs:1400-1401`), audit chain.
- **Investigar:** calibración de confianza; si hace falta una clase `System`/`Inferred`.

### D7 · Memoria de Identidad (Entidades)
- **Representado:** Fellegi-Sunter real con pesos m/u, log-likelihood, umbrales auto-link/review y coseno (`src/entity/linking.rs:1-29,107-161,366`); `LabelIntern` persistente (`src/node/label.rs:7`; `storage/engine/mod.rs:627-633`) pero **interna etiquetas de arista** (String↔u32), no entidades u128; `src/entity/checker.rs`, `linking_tests.rs`, `checker_tests.rs` existen.
- **Falta:** `EntityNode` no existe (el nodo es `NodeRecord`); no hay Jaro-Winkler (el texto se compara por igualdad normalizada, `linking.rs:452-491`); `mark_duplicate` no existe (`ManualLink` fuerza merge); no hay `same_as` ni un-merge O(1); `entity_resolution_test.rs` no existe.
- **Cómo podría representarse:** alias `EntityId` sobre el nodo, aristas `SAME_AS` y un `unmerge` que restaure el registro original (diseñado como `auto_resolve_entities` para v1.0).
- **Gobernanza:** linking determinista + ManualLink, checker.
- **Investigar:** fusión/separación reversible; identidad persistente entre sesiones; si `LabelIntern` de entidades es necesario.

### D8 · Meta-Memoria
- **Representado:** `CostEstimator` (`src/cost_estimator.rs:132-136`), estadísticas de cardinalidad sin scans, `FilterStrategy` Pre/In/Post (cortes 0.01/0.10; `PREFILTER_THRESHOLD=0.01`, `HIGH_SELECTIVITY_THRESHOLD=0.1` en `planner.rs:71`), `IVF_NODE_THRESHOLD=10_000`, auto-ajuste de `ef_search`, `vanta status` y `vanta count --namespace` (`src/cli.rs:145,278-285`).
- **Falta:** `memory.introspect()` y `coverage_score` no existen; no hay subcomando `vanta explain`; el techo de `ef_search` no es 256 (256 es `MAX_CANDIDATE_BUDGET`); las latencias `0.4 / 1.2-3.5 / 4-8.5 ms` no tienen medición.
- **Cómo podría representarse:** `operational_metrics()` ya existe en la API de memoria; un `coverage_score` sería un cálculo sobre cardinalidades y clases de confianza.
- **Gobernanza:** presupuesto y auto-ajuste.
- **Investigar:** llevar `explain` a la CLI; métricas de huecos de conocimiento.

---

## 4. Los 10 ámbitos afectados: qué falta, dónde está y cómo se gobierna

| # | Ámbito | Dónde está en el código | Gobernanza actual | Qué falta / está incompleto | Qué investigar |
|---|---|---|---|---|---|
| 1 | Hechos y Verdades | `src/sdk/types/record.rs` (clases, confianza, `derived_from`), `src/sdk/api/memory.rs:633` (`DERIVATION_DISCOUNT`), `vanta-memory` L1 extractor/dedup/scoring | Clases `Asserted`/`Derived`; rechazo de `Derived` sin padres; `min_confidence` en MCP y SDK | Claims atómicos S-P-O e invariante «no parentless» (el extractor es una llamada LLM); `WHERE confidence >= ?` en IQL; `min_confidence` en IQL | Calibración de confianza; abstención selectiva real |
| 2 | Relaciones y Dependencias | `src/graph.rs` (`GraphTraverser`), `src/edge_index.rs`, `src/graphrag/`, `vantadb-mcp/src/code_index.rs` | `EdgeIndex` concurrente; `remove_all_for_node`; cota 128 en GraphRAG | `GraphEngine` no existe; arista `depends_on` no existe; latencia `< 1 ms` sin medir; el recall no recorre el grafo | Si el grafo debe alimentar el retrieval (hoy GraphRAG es una rama aparte) |
| 3 | Tiempo y Orden Temporal | Framing WAL, `l0_recorder.rs:70` (`timestamp_ms`), `src/index/`, `src/scalar_index.rs`, `conversation/` | Orden monotónico del WAL; CRC32C | `TemporalIndex`; `sequence_id`/`prev_episode_id`; operadores de Allen; `< 0.5 ms`; `transcript.rs` es un helper de fichero, no un log secuencial | Índice temporal dedicado; consultas de rango |
| 4 | Sistema vs Realidad | `record.rs:376-386`, `src/executor.rs:501`, parser `AS OF`, `src/migration.rs` | Esquema v2 + migración v1→v2 | `recorded_at_ms` no es campo del record; `AS OF` no consulta transaction-time; `Edge` sin campos temporales | Si se necesita de verdad el eje de transacción; semántica de correcciones retroactivas |
| 5 | Vigencia y Obsolescencia | `src/sdk/merge.rs`, `superseded_by`/`superseded_at_ms`, `supersedes_edge`, TTL, `src/storage/archive.rs` | Supersesión, TTL, `exclude_superseded` | Worker de archivo en frío (archive.rs es compactación HNSW); curva Ebbinghaus real; `supersede` en la SDK, no en `storage/engine` | Política de retención y archivo; cuándo se purga |
| 6 | Identidad y Referencia | `src/entity/linking.rs` (Fellegi-Sunter), `src/entity/checker.rs`, `src/node/label.rs`, escenas, `l1_dedup` | Linking determinista + `ManualLink` | Fusión/separación reversible; `EntityId`; correferencia multi-sesión (Centering Theory); Jaro-Winkler; `LabelIntern` interna etiquetas de arista, no entidades | `auto_resolve_entities` (v1.0); identidad entre sesiones |
| 7 | Contexto y Procedencia | `src/audit.rs`, metadata Art. 50 (`record.rs:314-336`), `memory_generation_log/`, `l1_writer.rs` | Cadena Merkle + RBAC | `model_id`/`agent_id`/`session_id`/`source_episode_ids` no son campos obligatorios del record; `trace_lineage()` no existe; Art. 50 es opcional | Linaje consultable y obligatorio |
| 8 | Consistencia y Conflictos | `src/utils/duplicate_prevention.rs:344-382`, `src/sdk/merge.rs` (LWW), `reflection/` | Bandas de dedup; ADR-0055 LWW | `detect_conflicts`/`resolve_conflict` públicos no existen; el desempate LWW es `(updated_at_ms, bytes)` no hash; FastGate no está en `l1_dedup.rs` | Detección formal de contradicciones; si la cuarentena debe cubrirlas |
| 9 | Aprendizaje Institucional | `vanta-memory/src/core/dream/mod.rs`, `skill_extractor.rs`, `src/skills.rs` | Aislamiento `dream/<session>/<run_id>`, dry-run, promoción idempotente | `ProceduralStore`; playbooks; `negative_patterns`; la función Rust es `consolidate_session`, no `memory_dream` | Calidad de lo consolidado; umbrales de promoción |
| 10 | Seguridad y Superficie de Ataque | `src/admission.rs`, `auto_recall.rs`, `src/rbac.rs`, `src/crypto.rs`, `src/audit.rs` | Cuarentena, trusted/tainted, RBAC, cifrado opcional | `PromptInjectionGuard` no existe; el detector `looks_like_prompt_injection` no está cableado; `TenantId` no existe; solo AES-256-GCM | Evals propias estilo MINJA/AgentPoison; multi-tenant real; fail-closed ante manipulación |

**Lectura transversal.** De los 10 ámbitos, 1 (Hechos), 5 (Vigencia), 8 (Consistencia) y 10 (Seguridad) tienen mecanismos reales y parciales; 2 (Relaciones), 3 (Tiempo), 4 (Sistema vs Realidad) y 6 (Identidad) son los más incompletos; 9 (Aprendizaje) existe como Dreaming y skills pero no como memoria institucional destilada.

---

## 5. La Propuesta y sus soluciones: qué promete y cómo está representada

### 5.1 Promesa ↔ mecanismo real

| Promesa de la Propuesta | Mecanismo real que la cumple | Estado | Si no está representada, cómo hacerlo |
|---|---|---|---|
| Motor embebido local-first en Rust, in-process o MCP | Core + `vantadb-mcp` + bindings; cero Docker en el repo | ✅ representada | — |
| Persistencia local autocontenida («directorio `.vanta`») | StorageEngine en directorio con WAL/Fjall/VantaFile | 🟡 parcial (no es un archivo) | Corregir el contrato: es un **directorio**; si se quiere un archivo único, es un export/backup, no el motor |
| Retrieval híbrido unificado BM25+HNSW+grafo con RRF k=60 | HNSW+BM25+RRF real; grafo vía GraphRAG separado | 🟡 parcial (sin SPLADE ni cross-encoder; el grafo no entra en el recall híbrido) | Integrar la expansión de grafo como canal del planner si se quiere el «tri-modal» real |
| Gobernanza L1/L2/L3 con consolidación aislada | L0 captura → L1 records → L2 escenas → L3 persona; Dreaming aislado | 🟡 parcial (los niveles son esos, no los que describe la página; no hay store semántico/procedimental separado) | Documentar los niveles reales; si se quiere L2 semántico y L3 procedimental, son stores nuevos |
| Bitemporalidad nativa `valid_time` vs `transaction_time` + `AS OF` | Valid-time + `AS OF` reales; transaction-time no consultable | 🟡 parcial | Añadir `recorded_at_ms` al record y un modo `AS OF RECORDED` |
| FastGate pre-LLM `< 0.1 ms` | FastGate = dedup en escritura | ❌ mal representada | O renombrar a «dedup gate», o construir una compuerta de intención real y medirla |
| Embeddings ONNX locales duales (e5-small / EmbeddingGemma) | Proveedor ONNX real, SHA-256, `VANTADB_STRICT_EMBEDDINGS` | ✅ representada (con matices: ~448 MB, gemma de `onnx-community`, Matryoshka no implementado) | Corregir cifras y nombre del repo del modelo |
| Servidor MCP ligero para IDEs + SDKs | `vantadb-mcp`, `vantadb-py`, `vantadb`, `vantadb-node`, `vantadb-wasm` | ✅ representada (el MCP no es instalable vía crates.io; se lanza con `vanta-cli server --mcp`) | Corregir comandos de instalación |
| Soberanía y privacidad: cero telemetría, datos locales | Cero llamadas salientes en modo embedded | ✅ representada | Documentar que el servidor HTTP sí es opcional |

### 5.2 Las soluciones propuestas a los problemas del corpus

La documentación conceptual propone estas soluciones a los fallos que ella misma enumera. Así se representan en el proyecto:

| Solución propuesta | Representación real | Estado |
|---|---|---|
| Jerarquía de procedencia (asserted vs derived) | `ConfidenceClass` (+ `derived_from`, descuento 0.9) | ✅ implementada |
| Bitemporalidad y `AS OF` | valid-time + `AS OF` | 🟡 mitad implementada |
| Supersesión sin borrar historial | `MergePolicy::Supersede`, `superseded_by`, `supersedes_edge` | ✅ implementada |
| Cuarentena de contenido sospechoso | `AdmissionPolicy` + `quarantined_at_ms` | ✅ implementada (no por detección de inyección) |
| Gobernanza L1-L3 con Dream runs | `vanta-memory` + `dream/` aislado | ✅ implementada (con otros niveles) |
| Resolución de entidades multi-señal reversible | Fellegi-Sunter de linking | 🟡 parcial (sin fusión/separación) |
| Memoria procedimental / playbooks | `SkillStore`, `BugFixPattern` | 🟡 parcial (sin `ProceduralStore`/`Playbook`) |
| Detección de contradicciones | Supersesión por bandas + LWW | 🟡 parcial (sin API pública) |
| FastGate pre-LLM | Dedup en escritura | ❌ no representada como se describe |
| SPLADE / sparse expansion | Vectores sparse aportados por el usuario | ❌ no representada (rechazada en ADR-0011/0058) |
| Cross-encoder reranking | MMR + SCANN exacto | ❌ no representada |
| Índice temporal (Allen) | `as_of`/`valid_window` en executor | ❌ no representada |
| Prompt injection guard | `sanitize_text` + trust classes | 🟡 parcial (detector sin cablear) |

### 5.3 Lo que la Propuesta dice y el proyecto representa

- **«SQLite for AI Agents»**: es posicionamiento, no código. El símil es útil como narrativa (embebido, sin servidor, local) pero no implica compatibilidad SQL; IQL es propio.
- **«Un solo archivo `.vanta`»**: no representado. El equivalente real más cercano es el directorio de storage o un snapshot/backup.
- **«Cero demonios»**: representado (el servidor MCP/HTTP es opcional).
- **«La memoria no es un vector store»**: representado parcialmente; el ciclo de vida real existe (TTL, supersesión, cuarentena, Dreaming), pero varias piezas semánticas (entidades reversibles, conflictos) siguen pendientes.

---

## 6. Gobernanza de los datos: dónde vive y qué permite

### 6.1 Inventario de mecanismos de gobernanza (verificados)

| Mecanismo | Dónde | Qué dato gobierna | Qué permite | Qué no permite |
|---|---|---|---|---|
| Particiones/namespaces | `src/backend.rs`, prefijos en `src/text_index.rs:869,946` | Todos los registros e índices | Aislamiento lógico por namespace | No es una frontera física per se |
| RBAC | `src/rbac.rs:16-79` | Operaciones por namespace/rol | Lectura/escritura por permiso (allow-only) | `NamespaceDelete` ausente (FIND-301) |
| AdmissionPolicy | `src/admission.rs:4-11,184-189` | Escrituras | Persistir en cuarentena en vez de descartar | No detecta inyección automáticamente (`admission.rs:19-21`) |
| TrustClass / InjectionPolicy | `vanta-memory/src/core/hooks/auto_recall.rs:124-190` | Recuerdos de namespaces no confiables | Excluir `tainted` por defecto; `include_tainted` opt-in | La política es por prefijos de namespace, no por `trust_score` |
| MemoryGovernor + OLD-21 | `src/memory_governor.rs:52-100`; `src/executor.rs:889-894` | Memoria del proceso y planes de consulta | Watermarks, admisión por coste, back-pressure | El hilo de desalojo lo aporta el llamador |
| TTL + `purge_expired` | `expires_at_ms`; `src/sdk/api/memory.rs:3571` | Registros | Expiración perezosa y purga | No hay expiración automática por defecto en writes (`ttl_ms: None`) |
| Supersesión | `src/sdk/merge.rs:45-50`; campos `superseded_*` | Vigencia de hechos | Invalidar sin borrar historial | No fija `invalid_at_ms` en `mark_contradiction` |
| Olvido certificado | `ForgetMode`; `src/attestation.rs:104` | Registros, vectores, índice | Soft/Hard/Certified con recibo | Certificado no firmado; WAL tombstone; backups fuera de alcance |
| Auditoría Merkle | `src/audit.rs:23-26,463`; `vanta-cli verify` | Mutaciones y procedencia | Verificar manipulación | No hay fail-closed automático del motor; verificación manual |
| Cifrado at-rest | `src/crypto.rs`, `src/crypto/registry.rs` | WAL, VantaFile, KV, imagen HNSW | AES-256-GCM opcional con rotación KEK/DEK | No es obligatorio por defecto |
| Dream isolation | `vanta-memory/src/core/dream/mod.rs:537` | Consolidaciones | Escribir en `dream/<session>/<run_id>` con dry-run | No promueve sin gate |
| Group commit / WAL | `src/config.rs:216-225`; `src/wal.rs` | Durabilidad | fsync por lote de 2 ms/64 ops | Con `SyncMode::Never` no hay fsync |
| Clases de confianza | `record.rs:116-122`; validación en `src/sdk/api.rs:1400-1401` | Hechos | Distinguir `Asserted` de `Derived` y exigir padres | Solo 2 clases; no hay calibración |
| Cuarentena semántica | `quarantined_at_ms`, `quarantine_reason`; exclusión por defecto | Recuerdos dudosos | Default-exclude + `include_quarantined` para auditoría | Los motivos son `explicit_write/unreviewed_import/derived_promotion/policy_match`, no detección de inyección |

### 6.2 Por tipo de dato

| Dato | Dónde vive | Quién lo gobierna | Qué permite hoy |
|---|---|---|---|
| MemoryRecord (payload/metadata) | Fjall + VantaFile (`data/`) | Namespace, RBAC, TTL, supersesión, cuarentena | Leer/escribir/versionar/invalidar/olvidar |
| Vectores y HNSW | `vstore_L0..L3.vanta`, `vector_index.bin` | Cifrado opcional, cuota de memoria, `exclude_superseded` | Búsqueda semántica filtrada |
| Aristas del grafo | `EdgeIndex`, `GraphTraverser` | Namespace, peso, etiquetas internadas | BFS/DFS/topología, `supersedes_edge`, blast-radius |
| Skills | `SkillStore` (`src/skills.rs`) | Versión optimista (`check_version`), owner, TTL | Crear/actualizar/versionar, REST/MCP |
| Threads/hilos | `ThreadStore` (`src/agentic/thread.rs`) | TTL de thread | Persistir conversación |
| Auditoría | `audit.jsonl` | Cadena Merkle | Verificar integridad |
| Claves | Registro KEK/DEK | Rotación | Cifrar/descifrar por namespace |
| Cuarentena | `quarantined_at_ms` | Política default-exclude | Aislar de la búsqueda |
| Tainted | Prefijos de namespace | `InjectionPolicy` | Excluir de recall |
| Dream runs | `dream/<session>/<run_id>` | Dry-run + gate | Consolidar sin tocar L1 |
| Snapshots/backups | Manifiesto CRC32C; snapshot nativo solo RocksDB | Backup/restore | Copiar y restaurar |
| Outputs de herramientas | `vanta-proxy` / MCP | Proxy interceptor (solo SSE), sanitización | Filtrar e inyectar memoria |

### 6.3 Qué permite la gobernanza hoy, en una frase por capacidad

- **Aislar**: sí, por namespace y prefijos, con RBAC allow-only.
- **Confiar**: clases `Asserted`/`Derived` y namespaces trusted/tainted.
- **Vigilar**: TTL, supersesión, `exclude_superseded`.
- **Olvidar**: Soft/Hard/Certified con certificado de purga (no firmado).
- **Auditar**: cadena Merkle verificable con `vanta-cli verify`.
- **Proteger**: cifrado AES-256-GCM opcional, cuarentena, límites de memoria.
- **Evolucionar**: Dreaming aislado con promoción controlada.
- **Lo que no permite**: demostrar integridad sin clave (el certificado es self-hash), borrar de backups/archivos WAL, borrar namespaces completos por RBAC, detección automática de inyección, reconstruir el estado de creencia por transaction-time, y multi-tenant con identidad de tenant explícita.

---

## 7. Análisis de las páginas principales (conceptualización y desarrollo)

| Página | Lo que sí representa bien | Lo que no está representado / no está desarrollado |
|---|---|---|
| Hub «VantaDB Docs» | Definición canónica, mapa de secciones, modelo R/S/Q/U | «Archivo único workspace.vanta», WAL v4, `< 2 ms`, FastGate pre-LLM, «87+ herramientas», cuarentena de contradicciones, certificado v0.10.0 |
| Product Vision & Strategy (PDR) | Visión, tesis, 8 dimensiones, 6 áreas, 10 ámbitos, roadmap | Claims de latencia/recall sin fecha de medición; «Certificado en v0.10.0»; L2 semántica / L3 procedural (real: L2 escenas, L3 persona) |
| Problema | Diagnóstico correcto (amnesia, contexto, envenenamiento, Lost in the Middle) | Las 8 dimensiones y 10 ámbitos se presentan como arquitectura implementada; son marco conceptual |
| Propuesta | Promesa, tabla «SÍ/NO es», L1-L3, pipeline híbrido | SPLADE no existe; FastGate no es pre-LLM; `recorded_at_ms` no es campo; «un solo archivo»; `MemoryRecord` con `Value` (real: `String`) |
| Propuesta de Valor | Moat real (in-process, bitemporal, embeddings locales, Dream runs), modelo comercial | «500–800x», «40% tokens», precios/diferenciadores sin validar; contradicción con $79 único de Studio |
| Usuario principal | Perfiles A/B bien delimitados, momento «Aha» | `cargo install vantadb-mcp` (imposible: `publish=false`), `pip install vantadb-python` (real: `vantadb-py`), Goose no soportado |
| Casos de uso | 3 tracks coherentes con lo existente | `memory_store` (real: `memory_put`); «40% menos tokens»; `AS OF` en SQL (real: IQL); «olvido certificado» sin matiz de límites |
| Panorama del Mercado | Taxonomía competitiva y comparativa | Columnas de competidores sin fuente; `< 2 ms` propio; `sqlite-vec < 1 ms`; VantaDB «categoría única» es marketing |
| Posicionamiento Estratégico | Postura Open Core, matriz de diferenciación | Números de competidores; «87+»; $9.99 vs $79; Apache-2.0 vs MIT/Apache |
| Scope / Límites / Anti-casos | Fronteras honestas y bien razonadas | «un solo archivo `.vanta`»; anti-caso serverless sin matizar que el motor embedded sí funciona en edge con FS |
| ADR Log + CDA + ADRs + Decisiones | Criterios CDA reales, 70 ADRs en disco, decisiones de descarte (loom, dhat, Arrow, Tantivy, S3) | ADR Log dice 62 ficheros ADR-0000…0061 (hoy 70, hasta 0067); «Regla 11» se cita pero el corpus la incumple; `Decisiones` mezcla estados `IMPLEMENTADO` con `STRAT-07` que contradice la tabla de precios |
| System Architecture & Internals | Índice a fuentes reales del repo, StorageEngine descompuesto | «L0→L3» descrito como pipeline de 4 capas con nombres distintos según la página; «SCH-05» se cita como mecanismo de inyección |
| Storage Engine hub + Contrato operativo + Modelo de datos + Durabilidad + Seguridad | La página del hub **sí corrige** el mito: storage root es directorio; contrato on-disk con versiones; durabilidad real (WAL, CRC, group commit); descomposición StorageEngine | `recorded_at_ms` no está en el record; «ACID» depende de `SyncMode`; `PurgeCertificate` sin raíces Merkle; `TrustGate` no existe; cuarentena por inyección no está cableada |
| Arquitectura de Memoria + Núcleo Funcional + Retrieval + Módulos + Gobernanza | Tubería L0-L3 real, 7 primitivas irrenunciables, RRF real, módulos por crate | SPLADE, cross-encoder, `TemporalIndex`, normalización RRF Min-Max, `trust_score`, Allen, `memory_dream()` como función |
| DX + SDKs + Referencia API | La API verificada es la página más honesta: separa `[REAL v0.10.0]` de `[PROPUESTA v1.0]` | Nombres de paquetes (`vantadb-python` vs `vantadb-py`), `cargo install`, «87 tools» vs 84; el ejemplo Python usa `ttl_ms` top-level (correcto) pero `confidence` solo Python (matiz real) |
| Benchmarks hub + Observabilidad + Guía | Números certificados con harness citado (LongMemEval 0.8872; HNSW 1.445 ms; group commit 5.92x) | `< 2 ms` híbrido; FastGate sin medición; e5 ~118 MB; `google/embeddinggemma-300m`; LoCoMo con juez; tabla comparativa de competidores |
| Investigaciones + Research 2026 + Reviews DB | Índice de evidencia y revisiones; los reviews tienen toggles de vigencia con evidencia `archivo:línea` | Research contiene notas con gaps ya cerrados; reviews con cuerpos sin cierre y rutas muertas |

---

## 8. Páginas archivadas, de investigación y reviews: implementado, descartado, eliminable

### 8.1 Espacio archivado «VantaDB Docs (1)»

22 páginas, **19 vacías o plantilla**. Veredicto: **compactar todo a 1 página histórica** (o eliminar). Lo único que conserva valor es el ensayo de Problema y la Propuesta, y ya están superados por el hub actual. Las afirmaciones falsas hoy (v0.5.0 como estado actual, «7 crates», «~40.000 líneas», «1.773 tests») deben ir con banner histórico o no ir.

### 8.2 Research 2026: qué se implementó, qué se descartó, qué se mantiene

| Nota | Estado | Veredicto |
|---|---|---|
| concurrency-testing (loom) | Descartado razonadamente | **Compactar** a 1 línea; corregir `lru 0.16→0.18` y el test inexistente |
| dhat-evaluation | Descartado razonadamente | **Compactar** (decisión ya registrada) |
| product-definition-gap | Activo; marco de versión obsoleto | **Mantener + actualizar** versión y estado |
| manual-estrategico-validacion | Investigación de negocio vigente | **Mantener** |
| mgr-19-benchmarks | Metodología de benchmarks | **Mantener** (es la base del protocolo) |
| mgr-23-24-memoria-proyecto | Especificación de PI-2/PI-3 | **Mantener como PROPUESTA**, no como REAL |
| PLAN-ACCION-RESEARCH | Histórico | **Archivar** |
| mgr-04-policy-engine | Implementado (trust gate real) | **Archivar** con nota de lo implementado |
| mgr-22-repo-map | Implementado v0 (scanner por líneas) | **Mantener** como spec y corregir Tree-sitter |
| strat-05-object-storage | Decidido y registrado en ADR-0056 | **Archivar** |
| memg-18-multimodalidad | Decisión de diseño (sin 9ª dimensión) | **Archivar** |
| memg-19-prospectiva-descartes | Descartes registrados | **Archivar** |
| strat-06-licencias-acv | Decidido (open-core) | **Archivar** |
| memg-14-marco-2.0 | Marco conceptual | **Archivar** |
| mgr-10-bitemporalidad | Implementado (valid-time) | **Archivar**; su sección de gap es falsa hoy |
| mgr-13-cuarentena | Implementado (SCH-05) | **Archivar**; su gap es falso hoy |
| mgr-12-confianza | Implementado (clases v2) | **Archivar**; su gap es falso hoy |
| 2026-08-10-agent-engineering | Histórico | **Archivar** |
| human-facing-db-ui | Stale (`VantaMemoryRecord` no existe) | **Archivar** |
| validacion | Sin contenido de código | **Archivar** |
| archive | Archivo | **Mantener** como archivo |

Reducción: de 21 notas a ~6 activas + archivo. El ahorro no es solo de páginas: es que desaparecen 10 documentos que hoy afirman como pendiente lo que ya está hecho.

### 8.3 Reviews 2026 (45 páginas)

| Grupo | Reviews | Veredicto |
|---|---|---|
| Hallazgos realmente abiertos | `research-bindings-synthesis-20260825`, `2026-08-22-auditoria-integracion-final`, `audit-full-2026-08-04T174544`, `audit-full-20260808-002617`, `errors-found` | **Mantener** (5) con el hallazgo vivo actualizado |
| Añadir banner de cierre | `stabilization-report`, `review-certify-2026-08-05-2025`, `review.md`, `audit-full-2025-07-27`, `mcp-research-20260825` | **Mantener con banner** o archivar tras cerrarlos |
| Resto (35) | ya con toggle de vigencia correcto | **Compactar en 1 página «Histórico de auditorías 2026»** con tabla de veredictos |

Patrón: el mecanismo «cada hallazgo → ticket» funcionó cuando se aplicó; los 5 abiertos son justamente los que nunca recibieron ticket o lo perdieron.

### 8.4 Cifra de compactación propuesta

| Subárbol | Hoy | Después |
|---|---|---|
| Espacio archivado | 22 | 1 |
| Research 2026 | 21 | ~6 + archivo |
| Reviews 2026 | 45 | 6 + 1 histórico |
| **Total** | **~88** | **~15** |

---

## 9. Qué falta y qué investigar

### 9.1 Faltantes por las 6 áreas del ciclo de vida

- **Persistencia:** snapshots con Fjall; PITR; semántica de `SyncMode`; manifiesto de backup con SHA-256; contrato único de storage en todo el corpus.
- **Recuperación:** latencia híbrida real y gate p99; push-down del filtro temporal; decisión sobre SPLADE y reranker; canal de grafo dentro del planner.
- **Selección:** medición de FastGate; Border Reordering; calibración de λ; presupuesto de tokens verificable.
- **Evolución:** curva de decaimiento real; criterios de poda; `mark_contradiction` que fije `invalid_at_ms`; abstracción procedimental.
- **Gobernanza:** certificado firmado; `NamespaceDelete` en RBAC; fail-closed automático ante divergencia; alcance del olvido sobre backups/WAL archivado.
- **Seguridad:** cablear el detector de inyección; identidad de tenant; fail-closed ante manipulación; evals propias de envenenamiento.

### 9.2 Faltantes por las 8 dimensiones

- **D1 Trabajo:** façade con nombre (`WorkingMemory`), API de checkpoint, TTL por mensaje si se quiere.
- **D2 Episódica:** vista `EpisodicStore` sobre L1; renombrar el refuerzo a confianza.
- **D3 Semántica:** fachada semántica; meter el grafo en el recall; medir GraphRAG.
- **D4 Procedimental:** reconocer `SkillStore` como el store; concepto `Playbook`; paridad de métodos de grafo en Python.
- **D5 Temporal:** `recorded_at_ms`, bitemporalidad de aristas, `AS OF` de transacción, índice temporal.
- **D6 Confianza:** calibración, PROV-DM, decisión sobre clases `System`/`Inferred`.
- **D7 Identidad:** `EntityId`, merge/split `SAME_AS`, correferencia, decisión sobre Jaro-Winkler.
- **D8 Meta:** `introspect()`, `coverage_score`, `vanta explain` en CLI.

### 9.3 Faltantes por los 10 ámbitos

Unión de §4: claims atómicos e invariante de linaje; `depends_on` y grafo en el recall; índice temporal y operadores de intervalo; eje de transaction-time; worker de archivo en frío; fusión/separación de entidades; procedencia obligatoria y `trace_lineage`; detección pública de conflictos; `ProceduralStore`/playbooks/patrones negativos; detector de inyección cableado y tenancy real.

### 9.4 Agenda de investigación priorizada

- **P1 (bloquea la veracidad de los claims):** medición de latencia del híbrido y de FastGate; eje transaction-time (o rebajar el claim a valid-time); resolución de entidades reversible; certificado de purga firmado; RBAC completo; contrato de storage único.
- **P2:** grafo dentro del recall; cablear el detector de inyección; calibración de confianza; corrida real de LoCoMo; paridad MCP/Python (`remove_edge`); Matryoshka.
- **P3:** evaluar cross-encoder; reconsiderar SPLADE; cifrado de backups; multi-tenant; MemoryPanel remoto.

---

## 10. Hallazgos principales

| # | Hallazgo | Evidencia clave |
|---|---|---|
| F1 | El corpus mezcla `[REAL]`, `[PROPUESTA]` e inventado sin etiquetar | 10/10 ámbitos, 6/6 áreas, 3/3 PI con al menos una falsedad |
| F2 | El contrato de storage es falso en la mayoría de páginas | `src/storage/engine/init.rs:469`; `src/wal.rs:26,65,72` |
| F3 | Las latencias de cabecera las contradicen los propios benchmarks | `BENCHMARKS.md:441,515` (2030 ms p99; mejor caso 12–15 ms) |
| F4 | FastGate está mal caracterizado (no es pre-LLM de intención) | `duplicate_prevention.rs:344-382` |
| F5 | Mecanismos centrales inexistentes como se describen | SPLADE, cross-encoder, `PromptInjectionGuard`, `TrustGate`, `TemporalIndex`, `GraphEngine`, `ProceduralStore`, `VantaValue`, `ConfidenceRecord` |
| F6 | Las tablas de las 8 dimensiones son en su mayoría inventadas | 1/8 coincide (D8); D3 y D4 las peores |
| F7 | El track PI presenta especificación como implementación | `adr_propose`/`adr_approve` sin código; `code_index.rs` es scanner por líneas |
| F8 | La procedencia obligatoria no existe como tal | `MemoryRecord` no tiene `model_id`/`agent_id`/`session_id`/`source_episode_ids`; Art. 50 es metadata opcional |
| F9 | «Bitemporal» es solo valid-time | `record.rs:376-386`; `src/executor.rs:501` |
| F10 | La superficie MCP está mal descrita | ~84 tools; `memory_store` no existe (es `memory_put`); `cargo install vantadb-mcp` imposible |
| F11 | Los datos de embeddings son inexactos | e5-small 448 MB ONNX; repo `onnx-community/embeddinggemma-2-ONNX`; Matryoshka no implementado (FUT-02) |
| F12 | LoCoMo con juez estricto no se midió y v0.10.0 no está liberada | `BENCHMARKS.md:3323-3325`; `CHANGELOG.md:14-18`; tag `v0.9.0` |
| F13 | Material archivado e histórico que se lee como actual | Espacio archivado v0.5.0; reviews sin banner; research con gaps cerrados |
| F14 | El modelo de negocio está sin unificar | $9.99/mes vs $79 único; Apache-2.0 vs MIT/Apache |
| F15 | La gobernanza es real pero incompleta | Certificado self-hash; sin `NamespaceDelete`; sin fail-closed; detector sin cablear |
| F16 | Lo que sí está certificado | LongMemEval-S 0.8872 (PASS); HNSW p99 1.445 ms; group commit 5.92x; WAL hash-chain; RRF k=60; MMR; Dreaming; `forget()` 3 modos; Merkle audit; Fellegi-Sunter |

---

## 11. Recomendaciones

1. **Taxonomía de estado obligatoria** en cada página: `[REAL con evidencia] · [PROPUESTA] · [NO MEDIDO] · [DESCARTADO] · [HISTÓRICO]`, con fecha y commit de verificación.
2. **Gate mecánico antes de publicar:** un verificador como el de esta auditoría recorre los claims contra el código; ningún número entra sin `archivo:línea`.
3. **Corregir primero lo comprobable en 5 minutos:** `pip install vantadb-py`, `vanta-cli server --mcp`, `memory_put`, 84 tools, WAL v3/v5, storage = directorio.
4. **Retirar todos los números no medidos:** `< 2 ms`, `< 0.1 ms`, 0.08 ms, 500–800x, 40% tokens, 118 MB.
5. **Reescribir las tablas de 8 dimensiones y 10 ámbitos** con nombres reales y estado (`existe`, `implícita`, `faltante`), en lugar de structs inventados.
6. **Separar `[REAL]` de `[PROPUESTA]`** en ámbitos, dimensiones, áreas y PI, replicando la «Referencia API verificada», que es la página más honesta.
7. **Cerrar los reviews:** banner de cierre o archivo; los 5 hallazgos abiertos con ticket.
8. **Compactar Research 2026** a ~6 notas activas + archivo; **compactar el espacio archivado** a 1 página.
9. **Unificar el contrato de storage** en todo el corpus: directorio, WAL v3/v5, VFILE v2/v4, HNSW v8/v9.
10. **Unificar el modelo de negocio:** un precio para Studio y una licencia.
11. **Endurecer la gobernanza:** firmar el certificado de purga, cablear el detector de inyección, añadir `NamespaceDelete`, fail-closed automático y alcance real del olvido certificado.
12. **Roadmap de capacidades faltantes:** transaction-time, resolución de entidades reversible, calibración de confianza, índice temporal, paridad de bindings.

---

## 12. Estado actual del proyecto (revisión consolidada)

Esta sección condensa el estado verificado del repo tras las dos tandas, en cinco categorías. Es la lectura «¿dónde estamos hoy?» sin anexos.

### 12.1 Implementado y verificado

- **Motor embebido Rust** con `StorageEngine` unificado: WAL con CRC32C + hash-chain SHA-256, group commit 2 ms/64 ops por defecto, backend **Fjall** (RocksDB opcional), segmentos `VantaFile` mmap alineados a 64B, imagen HNSW, cifrado at-rest **AES-256-GCM** opcional con KEK/DEK.
- **Retrieval híbrido** HNSW + BM25 (k1=1.2, b=0.75) fusionados con **RRF k=60**, degradación limpia a BM25 sin vector, MMR determinista (`fetch×5`, máx. 16 384 candidatos), GraphRAG 2-hop con cota de grado 128, `ef_search` adaptativo.
- **Gobernanza**: valid-time bitemporal, `AS OF` (sobre ventana de validez), supersesión (`superseded_by`, `supersedes_edge`, `exclude_superseded`), TTL + `purge_expired`, cuarentena default-exclude, procedencia `Asserted/Derived` con `derived_from` y descuento 0.9, `forget()` en 3 modos con `PurgeCertificate`, cadena Merkle en `audit.jsonl` verificable con `vanta-cli verify`, `MemoryGovernor` + guardia OLD-21, RBAC por namespace (allow-only).
- **Capa cognitiva**: L0 captura → L1 registros → L2 escenas → L3 persona; Dreaming aislado (`dream/<session>/<run_id>`) con dry-run y promoción idempotente; `SkillStore` versionado; `BugFixPattern`; Fellegi-Sunter para linking; `LabelIntern` de etiquetas de arista.
- **Superficies**: `vanta-cli`, `vantadb-server`, `vantadb-mcp` (~84 tools), `vantadb-py` (PyPI), `vantadb` (npm TS/WASM), `vantadb-node`, `vantadb-wasm`.
- **Evaluación**: LongMemEval-S 500q con `recall_all@5 = 0.8872` (PASS ≥0.85, 0 tokens LLM); ablaciones 0.8830 / 0.8000 / 0.8489; HNSW canónico 100K GloVe p99 1.445 ms; group commit 5.92x.

### 12.2 Implementado parcialmente (existe, con otro nombre o alcance)

| Capacidad | Lo que hay | Lo que falta |
|---|---|---|
| Bitemporalidad | valid-time + `AS OF` | eje transaction-time consultable; `recorded_at_ms` en el record; aristas bitemporales |
| Dream / consolidación | L1 → copia dream → L1 con gate | consolidación por niveles L1→L2→L3 |
| FastGate | dedup en escritura por bandas | compuerta pre-LLM de intención; medición de latencia |
| Identidad | linking Fellegi-Sunter + `ManualLink` | fusión/separación reversible, `SAME_AS`, correferencia |
| Procedimental | `SkillStore` + `BugFixPattern` | `ProceduralStore`, playbooks, patrones negativos |
| Confianza | 2 clases + `confidence` | calibración, `trust_score`, PROV-DM |
| Purga certificada | certificado + residuos medidos | certificado firmado, cobertura de backups/WAL archivado |
| Grafo | BFS/DFS/topología + GraphRAG aparte | grafo como canal del recall híbrido |
| Meta-memoria | `CostEstimator`, auto-tune | `introspect()`, `coverage_score`, `vanta explain` |
| Seguridad | cuarentena, trusted/tainted, AES-GCM | detector de inyección cableado, multi-tenant, fail-closed ante tamper |

### 12.3 Diseñado o propuesto (documentado, sin código)

`auto_resolve_entities` (fusión reversible), `detect_conflicts`/`resolve_conflict` públicos, `consolidate(namespace)`, decaimiento `heat` formal, MGR-23 (ADRs automáticas `adr_propose`/`adr_approve`), MGR-24 (destilación de playbooks negativos), Matryoshka 768→256 (FUT-02), Ebbinghaus completo (FUT-10), Studio Pro, Team Sync Cloud.

### 12.4 Presente en la documentación pero falso en código (lista maestra)

| # | Claim | Dónde aparece | Realidad |
|---|---|---|---|
| 1 | Archivo único `.vanta` / `workspace.vanta` | Hub, Propuesta, Posicionamiento, 6 áreas | Directorio de storage |
| 2 | WAL v4 | Hub, Alcance, 6 áreas, archivados | v3 en claro / v5 cifrado |
| 3 | FastGate pre-LLM de intención `< 0.1 ms` | Hub, 10 ámbitos, 8 dimensiones, 6 áreas | Dedup en escritura, sin medición |
| 4 | Retrieval híbrido `< 2 ms` p99 | Hub, Alcance, benchmarks | 12–15 ms mejor caso; 2030 ms peor caso |
| 5 | SPLADE | 6 áreas, 8 dimensiones | No existe (rechazado ADR-0011/0058) |
| 6 | Cross-encoder reranking | 6 áreas | No existe |
| 7 | Resolución de entidades / merge reversible | Hub, 10 ámbitos, 8 dimensiones | No implementado |
| 8 | `VantaValue` enum | MGR-25 | No existe (el enum real es `Value`) |
| 9 | `PromptInjectionGuard` | 10 ámbitos | No existe |
| 10 | `TrustGate` + umbral 0.40 | Hub, Seguridad | No existe; política real por namespaces |
| 11 | `TemporalIndex` | Hub, 10 ámbitos, 8 dimensiones | No existe |
| 12 | `GraphEngine` | 10 ámbitos | Es `GraphTraverser` |
| 13 | `EpisodicStore`/`SemanticStore`/`ProceduralStore`/`KnowledgeGraph` | 8 dimensiones, 10 ámbitos | No existen |
| 14 | `recorded_at_ms` en MemoryRecord | 10 ámbitos, 8 dimensiones | No es campo; solo `created_at_ms`/`updated_at_ms` |
| 15 | `trust_score` | 8 dimensiones, 6 áreas | No existe (es `confidence`) |
| 16 | `ConfidenceClass` de 4 clases (0.85/0.60/1.00/0.40) | 8 dimensiones | Solo 2 (Asserted/Derived) |
| 17 | `ConfidenceRecord` | 6 áreas | No existe |
| 18 | `PurgeCertificate` con raíces Merkle | 6 áreas | Tiene surfaces/chain/integrity.sha256 |
| 19 | MMR λ=0.7 | 6 áreas | 0.5 por defecto |
| 20 | Border Reordering | 6 áreas | No existe |
| 21 | Ebbinghaus con estabilidad S y +0.05 | 6 áreas, 8 dimensiones | `heat` entero; retención por half-life |
| 22 | Tree-sitter en code_index | PI-1, 10 ámbitos | Scanner por líneas |
| 23 | `adr_propose`/`adr_approve` | PI-2 | Solo especificación |
| 24 | `negative_patterns` / `retrieve_negative_patterns` | PI-3, 10 ámbitos | No existe |
| 25 | 87+ herramientas MCP | DX, Módulos | ~84 |
| 26 | `cargo install vantadb-mcp` | Usuario principal | `publish = false`; usar `vanta-cli server --mcp` |
| 27 | `pip install vantadb-python` | Usuario principal, SDKs | `pip install vantadb-py` |
| 28 | Goose como cliente soportado | Usuario, Casos de uso | No aparece en el repo |
| 29 | e5-small ~118 MB | Hub, SDKs, benchmarks | ~448 MB ONNX |
| 30 | Matryoshka 768→256 implementado | Hub, SDKs | No implementado (FUT-02) |
| 31 | LoCoMo con juez estricto | Hub, Propuesta, benchmarks | NOT MEASURED |
| 32 | «Certificado en v0.10.0» | Hub, Propuesta, Alcance | v0.10.0 no está liberado (tag: v0.9.0) |
| 33 | `memory_store` | Casos de uso | Es `memory_put` |
| 34 | Cuarentena de contradicciones | Hub | Se resuelve por supersesión |
| 35 | `trace_lineage()` | 10 ámbitos | No existe |
| 36 | Operadores de Allen | 10 ámbitos | No existen |

### 12.5 Descartado explícitamente (decisión registrada)

SPLADE (ADR-0011/0058) · Tantivy (INV-009) · Arrow en FFI (ADR-0025) · `loom` y `dhat` (TBH-17/18) · object storage como backend nativo, solo snapshots (ADR-0056) · memoria sensorial/emocional (MEMG-19) · multimodalidad como 9ª dimensión (MEMG-18) · capa de sesiones Cognee (res03) · dead-letter queue externa (TIR-04) · layout BFS en disco (INV-012 WONTFIX) · 2PC en WAL pendiente de benchmarks (res01) · PITR por ahora (res02).

### 12.6 Estado por superficie

| Superficie | Estado | Evidencia |
|---|---|---|
| Core Rust (`vantadb`) | Maduro; versión de árbol 0.10.0 sin liberar (último tag v0.9.0) | `Cargo.toml:850`; `CHANGELOG.md:14-18` |
| Python SDK | Publicado como `vantadb-py`; import `vantadb` | `vantadb-python/pyproject.toml:6` |
| TS/WASM SDK | Publicado como `vantadb` en npm | `vantadb-ts/package.json:2` |
| Node binding | `vantadb-node` separado | `vantadb-node/package.json:2` |
| MCP | Librería, `publish = false`, ~84 tools; se lanza con `vanta-cli server --mcp` | `vantadb-mcp/Cargo.toml:8` |
| Desktop / Studio | Código en worktree `develop-desktop`, no en `develop`; precios contradictorios ($9.99/mes vs $79 único) | `Backlog-negocio.md:113`; STRAT-07 |
| Team Sync | Waitlist GTM-05 + base FIND-303/MEMG-05 | `docs/dev/Backlog.md:525,209,61` |
| Docs Notion | Este informe: ~157 páginas auditadas; triage propuesto §8 | — |

---

## Anexo A: Resultados crudos de subagentes (ronda 1)

### A.1 Storage y durabilidad

| Claim | Verdict | Evidence (file:line; root `C:\Users\Eros\VantaDB Proyect\VantaDB`) | Reality in code |
|---|---|---|---|
| 1. "Durable self-contained directory `.vanta` with WAL v4 + SST Fjall + mmap + optional AES-256-GCM encryption" | PARTIAL | `src/storage/engine/init.rs:469` (`data_dir = base_path.join("data")`); `src/cli.rs:20` (default path `./db`); `src/wal.rs:26,65` (WAL v3 plaintext / v5 encrypted); `Cargo.toml:156` (fjall+memmap2 default); `Cargo.toml:181` (encryption feature) | A durable self-contained directory using Fjall, mmap and optional AES-256-GCM — but it is not named `.vanta` (that is the segment extension and `~/.vanta` config dir), and the WAL is v3/v5, not v4. |
| 2. "Single file `workspace.vanta`" / "single file `.vanta`" | FALSE | `src/lsm.rs:61-67` (`vstore_L0..L3.vanta`); `src/storage/engine/init.rs:469,499,526` (`data/`, `vanta.wal`, `vector_index.bin`); `src/wal_sharded.rs:30` (single-file layout is only the WAL); `docs/dev/avance/activo/operaciones.md:809` ("un solo archivo `.vanta`" is wrong: it is a directory) | The database is a directory with `data/`, WAL shards, 4 vector segments, `vector_index.bin`, backend keyspaces and `.vanta.lock`. `workspace.vanta` has zero matches in the repo. Only the WAL can be single-file (`wal_shards=1`, legacy). |
| 3. "WAL v4 with hash-chain" | PARTIAL | `src/wal.rs:26` (`WAL_FORMAT_VERSION: u16 = 3`); `src/wal.rs:18-21` (v3 adds SHA-256 hash-chain); `src/wal.rs:65` (encrypted WAL v5); `src/wal.rs:72` (v4 legacy, never written, refused on open); `tests/wal_chain_verify.rs:4` | Hash-chain is real, but v4 is not current: plaintext WAL is v3, encrypted WAL is v5, and v4 is an unreleased legacy layout rejected with `IncompatibleFormat`. `README.md:316` still says "WAL v4" (stale). |
| 4. "SST Fjall" and elsewhere "Fjall/RocksDB" | PARTIAL | `src/backend.rs:134-143` (`#[default] Fjall`); `Cargo.toml:88-89,156,160-161` (fjall default feature; rocksdb optional); `src/backends/registry.rs:94-96`; `src/backends/fjall_backend.rs:469,499` (memtables → SST segments) | Fjall is the default LSM/SST backend. RocksDB exists only as an opt-in Cargo feature plus runtime backend choice, so "Fjall/RocksDB" is half right. |
| 5. "mmap segments `vfile` + HNSW image" | PARTIAL | `src/storage/vfile.rs:4` (memory-mapped vector store); `src/storage/vfile_mmap.rs:25-26` (memmap2); `src/storage/vfile.rs:1053-1055` (`map_readonly`/`map_readwrite`); `src/storage/engine/init.rs:526,535-538` (`vector_index.bin`; `use_mmap` conditional); `src/index/serialize/file.rs:140` (`MmapMut::map_mut`) | Vector segments are mmap-backed under the default `memmap2` feature. The HNSW image is mmap'd only when `mmap_hnsw` is on (default true) AND (force_mmap OR LowResource OR <16 GiB RAM); otherwise it is read into RAM. |
| 6. "AES-256-GCM optional encryption" | TRUE | `Cargo.toml:148` (`aes-gcm` optional); `Cargo.toml:181` (`encryption = ["dep:aes-gcm","dep:ring"]`); `src/crypto.rs:79-81,696` (`Aes256Gcm`, 12-byte nonce); `src/lib.rs:27,53` | At-rest encryption is AES-256-GCM behind the non-default `encryption` feature; WAL, VantaFile, backend KV and HNSW image all have encrypted paths. |
| 7. "ACID guarantees" and fsync/durability | PARTIAL | `src/storage/engine/txn.rs:287,294-296,343,503-505` (conflict check, atomic WAL batch, Commit marker = durability point); `src/wal.rs:1130-1152` (SyncMode-driven fsync); `src/config.rs:131-148` (default Periodic; `Never` disables sync; ACID claim stated only for `Always`); `src/storage/engine/delete.rs:13-17` (no compensation; full saga/2PC deferred) | Transactions, MVCC, write-write conflict detection and WAL-before-apply exist, but durability depends on `SyncMode` (can be `Never`) and deletes are documented as not fully saga/2PC ACID. Default Periodic with threshold 1 does fsync each append. |
| 8. "Zero daemons, zero docker, zero cloud; runs in-process via FFI or as lightweight MCP/HTTP binary" | TRUE | `README.md:292` ("No separate cluster, daemon, or external service is required... runs in-process"); `Cargo.toml:816-828` (workspace: Python/Node/WASM bindings, server, MCP); `vantadb-server/Cargo.toml:8` ("Optional local server wrapper and MCP interface"); `vantadb-mcp/Cargo.toml:7`; `vantadb-node/Cargo.toml:16-17` (cdylib via napi) | Embedded in-process core with optional MCP/HTTP server binaries; no Dockerfile or docker-compose exists anywhere in the repo, and no cloud service is required (object storage is only a future ADR-0056). |

### A.2 Rendimiento

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| 1. Latency < 2 ms p99 in HNSW core retrieval | PARTIAL | `docs/user/operations/BENCHMARKS.md:515` (1.4446 ms), `:132` (3.329 ms), `:229-233` (441µs–1.23 ms) | 100K GloVe-100d canonical: p99 1.4446 ms ✓. But 10K×128d vector p99 3.329 ms ✗, stress-protocol 10K p50 1.2 ms / 50K p50 6.1 ms ✗. SIFT1M 100K subset: 441µs–1.23 ms p99 ✓. Only true at 100K scale, shape-dependent |
| 2. Hybrid retrieval (BM25+HNSW+RRF) < 2 ms p99, 100K, consumer hw | FALSE | `BENCHMARKS.md:93` (hybrid p99 968.987 ms @5K), `:88` (209.991 ms @2K); `docs/user/COMPARISON.md:124` (hybrid_rrf 33.79 ms); `:441` (search_hybrid p99 2030.11 ms @10k×1536d) | Measured hybrid p99 is 2–3 orders of magnitude above 2 ms. The <2 ms hybrid figure appears nowhere committed |
| 3. FastGate Pre-LLM < 0.1 ms | NOT VERIFIABLE FROM CODE | Target only in plans: `docs/dev/plans/archive/2026-11-03-master-execution-plan.md:157,170,89`; impl `src/utils/duplicate_prevention.rs:344-378`; runtime log only `src/sdk/api/memory.rs:1388-1403` | It's a planned target, not a measurement. No committed bench of FastGate (`benches/` has none). Code logs its latency at runtime but publishes no number |
| 4. RRF k=60 | TRUE | `src/search_profile.rs:20` (`pub const RRF_K: f32 = 60.0;`), `:54` | Constant is 60 in code |
| 5. 500x–800x lower latency vs Mem0/Zep | NOT VERIFIABLE FROM CODE | Only comparable measurement: `docs/user/blog/head_to_head_mem0_zep_letta.md:95-97` (≈850× query, 0.65 ms vs 550 ms; ≈187× ingest); `COMPARISON.md:15,17` | No 500x/800x figure anywhere. The one committed run shows ~850× vs Mem0-raw on a 60-question slice, and Mem0 won recall (`:88`). Zep never run (no key). No 500–1200 ms cloud-API measurement exists |
| 6. Up to 40% token reduction due to FastGate | NOT VERIFIABLE FROM CODE | FastGate = write-side dedup `src/utils/duplicate_prevention.rs:341-354`; only token-reduction metric is GraphRAG-vs-RAG `benchmarks/graphrag_bench.rs:309-345` | No 40% figure tied to FastGate anywhere. FastGate avoids LLM calls on dup writes (0 tokens), but no measured reduction is committed |
| 7. 100K records benchmark dataset | TRUE | `benches/canonical_p99.rs:5,84-89` (100k GloVe-100d); `BENCHMARKS.md:31` (100K vectors stress protocol); `:225-233` (SIFT1M 100K subset) | 100K is a real, committed benchmark scale in multiple harnesses |

### A.3 Capa cognitiva

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| 1. L0→L3 lifecycle (L0 working, L1 episodic, L2 semantic/scenes, L3 persona/procedural) | PARTIAL | `vanta-memory/src/core/conversation/l0_recorder.rs:241`; `vanta-memory/src/core/abstractions/types.rs:34-48`; `vanta-memory/src/core/scene/scene_index.rs:40`; `vanta-memory/src/core/persona/persona_generator.rs:113`; `vanta-memory/src/core/skill/conversation_add/sink.rs:97` | All four layers exist (L0 capture, L1 records, L2 scenes, L3 persona). But L1 is not just episodic: 7 MemoryTypes incl. persona/instruction/work_*; procedural skills live in `skills_extract/{scope}`, not L3. |
| 2. Dream: deterministic consolidation L1→L2→L3, isolated | PARTIAL | `vanta-memory/src/core/dream/mod.rs:11,15-21,304,318,361,936-942,1043`; `vanta-memory/src/services/pipeline_worker.rs:637,945` | Deterministic LLM-free primitives (idle detect, hash dedup, priority+timestamp contradiction, relative dates) and isolation (writes `dream/<session>/<run_id>`, L1 byte-identical) are real. It is L1→dream-copy→L1 promotion, not L1→L2→L3 tiering; L2/L3 are separate pipeline tasks. |
| 3. Bitemporal native: valid_time vs transaction_time, AS OF | PARTIAL | `src/sdk/types/record.rs:376-403`; `src/executor.rs:501`; `vanta-memory/src/core/ontology/mod.rs:121`; `vanta-memory/src/core/query.rs:34-35` | Valid time (`valid_at_ms`/`invalid_at_ms`) + system fields/version history exist, and AS OF is implemented (core IQL, ontology triplets). No explicit transaction-time axis is queryable AS OF; AS OF filters the valid window and returns current payload, not a historical snapshot. |
| 4. Supersession/invalidation, TTL expiry, quarantine of contradictions, auto-dedup | PARTIAL | `src/sdk/types/record.rs:364-375`; `src/sdk/serialization/mod.rs:644-647`; `src/sdk/api/memory.rs:234-235`; `vanta-memory/src/core/record/lifecycle.rs:16-18,96`; `src/utils/duplicate_prevention.rs:344-382` | Supersession/invalidation TRUE (`superseded_by`, `invalid_at_ms`); TTL TRUE (lazy eviction on `expires_at_ms`, though memory writes default `ttl_ms: None`); auto-dedup TRUE (FastGate + L1 LLM dedup + dream hash dedup). Quarantine of contradictions FALSE: contradiction uses supersession; quarantine reasons are `explicit_write/unreviewed_import/derived_promotion/policy_match`. |
| 5. Typed provenance: asserted vs derived | TRUE | `src/sdk/types/record.rs:110-122,387-399`; `src/sdk/api.rs:1400-1401,1461` | `ConfidenceClass::{Asserted, Derived}` with `derived_from` parents; a Derived record without valid parents is rejected. Persisted and round-tripped in vanta-memory. |
| 6. Entity resolution/alias merge, reversible merge/split | NOT IMPLEMENTED | Repo-wide grep: no `entity_resolution`/`alias_merge`/`merge_entities`; nearest: `src/sdk/api/memory.rs:2985` (`merge_record` = metadata upsert); `vanta-memory/src/core/record/rollback.rs:78` | No entity resolution or alias merging anywhere; no split operation. Per-record version rollback exists but gives no merge/split semantics. |
| 7. GraphRAG / causal graph with typed edges | PARTIAL | `vanta-memory/src/core/ontology/mod.rs:238,274`; `src/sdk/serialization/graph_types.rs:9-26` | Typed edges TRUE (label string: triplet predicate, `derived_from`, `supersedes_by`) in the unified graph. No GraphRAG retrieval (recall never traverses the graph) and no causal graph — "causal" appears only in an LLM prompt. |
| 8. FastGate pre-LLM intent filter | FALSE | `src/utils/duplicate_prevention.rs:344-382`; `src/sdk/api/memory.rs:1323,1460-1486` | FastGate exists but is a write-time dedup gate (exact match, then cosine ≥0.92/jaccard ≥0.85 → NoopReinforce, 0.78-0.92 → Supersede, else Add). No intent classification or intent routing exists in the codebase. |
| 9. Indirect prompt injection filters | PARTIAL | `vanta-memory/src/utils/sanitize.rs:42-76,92-101`; `vanta-memory/src/utils/mod.rs:36`; `vanta-memory/src/core/hooks/auto_recall.rs:136-205` | `sanitize_text` strips injected memory tags/untrusted metadata at capture and query time, and `InjectionPolicy` trust-gates namespaces at recall. The `looks_like_prompt_injection` detector (subset of 16 patterns) is exported but never wired outside tests; no content filter runs on recalled text. |
| 10. Memory poisoning defenses (AgentPoison/MINJA) | PARTIAL | `vanta-memory/src/core/hooks/auto_recall.rs:130,184-205`; `vanta-memory/src/core/record/l1_reader.rs:232`; `vanta-memory/src/core/record/approval.rs:1`; `vanta-memory/src/core/dream/mod.rs:167-175` | Generic hardening only: tainted-namespace trust gate, sticky quarantine + hard recall gate, optional capture-approval queue, TrustGuard (L3 axiom needs ≥2 corroborating episodes). No AgentPoison/MINJA-specific detection, filtering, or evaluation exists (no mention in code). |

### A.4 Mecanismos detallados

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| 1. `max_degree_per_node = 128` | TRUE | `src/graphrag/expand.rs:13`; `src/graphrag/pipeline.rs:14,71` | `DEFAULT_MAX_DEGREE_PER_NODE: usize = 128` is the pipeline default cap on edges followed per node. |
| 2. FastGate range `0.78..0.92` | TRUE | `src/utils/duplicate_prevention.rs:349-374` | Band is a decision threshold, not a calibration: `>=0.92` or jaccard `>=0.85` → NoopReinforce; `0.78..0.92` → Supersede; `<0.78` → Add. |
| 3. ADR-0055 deterministic LWW bitemporal | PARTIAL | `docs/dev/architecture/adr/ADR-0055-multi-writer-merge-lww.md:48-67`; `src/sdk/merge.rs:1-36,110-146` | LWW is explicit and deterministic over `(updated_at_ms, content bytes)` with conflict detection. Not bitemporal: validity window (`valid_at_ms`/`invalid_at_ms`) is explicitly excluded from the conflict fingerprint and is store-local, not convergent (`merge.rs:18-26`). |
| 4. Hybrid search includes SPLADE | FALSE | `docs/dev/architecture/adr/ADR-0011-sparse-vectors-native.md:52,97`; `ADR-0058-sparse-vectors-native-verified.md:75` | No SPLADE anywhere in code. Sparse vectors are user-supplied; SPLADE-style text→sparse derivation was explicitly rejected. Hybrid = HNSW + BM25 fused by RRF (`src/sdk/search/fusion.rs:77`); GraphRAG is a separate pipeline. |
| 5. MMR diversity filtering | TRUE | `src/sdk/search/mmr.rs:1-54`; `src/sdk/types/search.rs:20-26` | Core-owned deterministic MMR (WIRE-08/TEC-16), exposed via `with_mmr_lambda`. |
| 6. Ebbinghaus exponential decay | PARTIAL | `vanta-memory/src/core/record/lifecycle.rs:183-207`; `docs/dev/backlog-futuro.md:24` | `retention_factor` implements simple exponential half-life decay `R = 2^(-age/half_life)` as a declared policy. Full Ebbinghaus model (access frequency, importance, spacing) is FUT-10, not implemented. |
| 7. `MergePolicy::Supersede`, `superseded_by`, `supersedes_edge` | TRUE | `src/sdk/merge.rs:45-51`; `src/sdk/api/graph.rs:26`; `src/sdk/version_history.rs:95` | Enum variant, record pointer field, and graph edge label `supersedes_edge` all exist and are wired (test `tests/fastgate_and_group_commit_test.rs:88-115`). |
| 8. Merkle-chained `audit.jsonl` | TRUE | `src/audit.rs:23,63,463-464`; `src/cli_handlers/verify.rs:3-21` | SHA-256 `prev_hash` Merkle trail per entry, verified by `verify_merkle_trail` and `vanta-cli verify`. |
| 9. `PurgeCertificate` + `forget()` cryptographic shredding across WAL/HNSW/BM25/graph | PARTIAL | `src/attestation.rs:1-20,104,335-389`; `src/sdk/api/memory.rs:2639-2648,2658,2743-2762` | Certificate and `ForgetMode::Certified` exist; WAL and vector store are rewritten before the cert, with measured residues for store/shred/HNSW/vector_store/derived/text/sparse/version/wal. But integrity is a SHA-256 self-hash, not a signature ("does not authenticate"); WAL surface is a tombstone in an append-only log; graph edges are detached at delete, not certified as a surface; backups/archived WAL are declared out of scope. |
| 10. `FellegiSunter` in `src/entity/`, `LabelIntern` | TRUE | `src/entity/linking.rs:1-30,107,161`; `src/node/label.rs:7-33` | Classic Fellegi-Sunter log-likelihood scoring is implemented in `src/entity/linking.rs`. `LabelIntern` is a bidirectional `String↔u32` interner in `src/node/label.rs`. |
| 11. Group commit: `true`, `2 ms` / `64 ops max` | TRUE | `src/config.rs:216-225` | Defaults: `enabled: true`, `max_batch_records: 64`, `max_wait_ms: 2`, `max_queued_records: 1024`. |
| 12. RRF with Min-Max normalization to [0,1] | PARTIAL | `src/sdk/search/fusion.rs:77-87`; `src/sdk/search/mmr.rs:11-13`; `vhs/hero-run.json:24` | RRF is rank-based `1/(k+rank+1)`; its scores are native (~0.03) and explicitly "not a probability", not min-max normalized. Min-max normalization applies only to relevance inside MMR's candidate window. |
| 13. `TemporalIndex` exists | NOT FOUND | Repo-wide grep: 0 matches | No such type. Temporal capability exists as validity windows and graph BFS time filtering (`src/graph.rs:48`). |
| 14. `memory_dream()` / dream consolidation | TRUE | `vantadb-mcp/src/handlers/tools.rs:409,4023`; `vanta-memory/src/core/dream/mod.rs` | MCP tool `memory_dream` is registered and dispatched; the core dream consolidation module exists. |
| 15. `TrustGate` quarantine | NOT FOUND | Repo-wide grep: 0 matches; quarantine in `src/admission.rs:4,187` | No `TrustGate` symbol. A quarantine mechanism does exist via `AdmissionPolicy` (records persisted but held for review). |
| 16. WASM binding `vantadb-wasm` | TRUE | `vantadb-wasm/Cargo.toml:2`; `Cargo.lock:5835` | Crate `vantadb-wasm` exists with TS typings and wasm tests. |

### A.5 SDK y embeddings

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| 1. Crates exist: `vantadb`, `vanta-memory`, `vanta-proxy`, `vantadb-python`, `vantadb-ts`, `vantadb-node`, `vantadb-mcp` | TRUE | `Cargo.toml:2` (vantadb), `Cargo.toml:816-828` (members incl. vanta-memory, vanta-proxy, vantadb-python, vantadb-mcp); dirs `vantadb-ts/`, `vantadb-node/` exist | All present. `vantadb-ts` and `vantadb-node` are separate npm packages; only `vanta-memory`/`vanta-proxy` are workspace members besides core bindings |
| 2a. `cargo install vantadb-mcp` | FALSE | `vantadb-mcp/Cargo.toml:8` (`publish = false`); `vantadb-mcp/README.md:10-12`; `docs/dev/tasks/closed/MCP-40.md:86` ("no hay `cargo install vantadb-mcp` porque `publish = false`") | Not installable from crates.io. Canonical launcher is `vanta-cli server --mcp` |
| 2b. `pip install vantadb-python` | FALSE | `vantadb-python/pyproject.toml:6` (`name = "vantadb-py"`); `docs/dev/strategy/DISTRIBUTION.md` uses `pip install vantadb-py` | Wrong package name; the PyPI name is `vantadb-py` (import name `vantadb`) |
| 2c. `npm install vantadb` | TRUE | `vantadb-ts/package.json:2` (`"name": "vantadb"`); `docs/api/TS_SDK.md`; Node native bindings are the separate `vantadb-node` (`vantadb-node/package.json:2`) | Correct for the TS/WASM SDK; native Node addon is `npm install vantadb-node` |
| 3. Dual local ONNX: e5-small 384d ~118 MB; embeddinggemma 768d Matryoshka 768→256 | PARTIAL | `embeddings/manifest.json:95-100` (multilingual-e5-small, dim 384, size_onnx_mb 448); `manifest.json:144-148` (embeddinggemma-2, dim 768); `src/llm.rs:649-653`, `src/llm.rs:458` | 384d and 768d confirmed. ~118 MB is FALSE (448 MB ONNX / 471 MB HF; 120 MB is bge-small). Repo is `onnx-community/embeddinggemma-2-ONNX`, not `google/embeddinggemma-300m`. Matryoshka 768→256 NOT FOUND in code/manifest — docs cite Matryoshka only for Qwen 4096→1024, and `docs/dev/backlog-futuro.md:17` (FUT-02) lists dynamic truncation as future |
| 4. SHA-256 verification of ONNX models, downloaded via `scripts/setup-embeddings.ps1` | TRUE | `embeddings/verify.py:46-117` (sha256 vs lock), `embeddings/manifest.lock:5-9` (per-file sha256), `embeddings/download.py:268,309`, `scripts/setup-embeddings.ps1:86-99` (download.py/verify.py --check/--only), `:133-134` (Invoke-DownloadModel) | Pinned repo/rev + per-file SHA-256 verified after download; setup script drives both download and verify |
| 5. `VANTADB_STRICT_EMBEDDINGS=true` fail-closed prevents persisting synthetic vectors | TRUE | `src/config.rs:1598-1607` (parsed, default true); `src/llm.rs:112-115` (strict + not real → error); `src/executor.rs:592-608`, `:814-827` (synthetic never stored as vector); `src/embedding_health.rs:17,282` | Strict mode errors instead of serving dummy vectors; even non-strict never persists a synthetic vector (node stored without vector) |
| 6. MCP over stdio for Claude Code, Cursor, OpenCode, Goose | PARTIAL | `vantadb-mcp/src/server.rs:374` (`run_stdio_server`), `vantadb-mcp/README.md:5-8`; clients at `README.md:30-31` (Claude Desktop, Cursor, OpenCode) | stdio transport TRUE; Claude/Cursor/OpenCode documented. Goose NOT FOUND anywhere in MCP docs/source |
| 7. Tools: `memory_store`, `memory_recall`, `context_assemble`, `thread_send`, `vanta_dispatch`, etc. | PARTIAL | `vantadb-mcp/src/handlers/tools.rs:385` (memory_recall), `:1240` (vanta_dispatch), `src/context.rs:31`, `src/threads.rs:50`; `memory_store` NOT FOUND | `memory_store` does not exist — the write tool is `memory_put` (`handlers/resources.rs:59`); the other four are real, plus ~82 listed tools |

> Nota de seguimiento del subagente: la búsqueda de fondo confirma que no existe ninguna referencia a "Goose" en docs/JSON/TOML del repo fuera de coincidencias incidentales (tokenizer, dataset, `node_modules`); `vantadb-mcp/README.md:30` documenta solo Claude Desktop, Cursor y OpenCode. También se confirma que `vantadb-mcp/src` no tiene `main.rs` (solo librería), coherente con `publish = false` y el lanzador `vanta-cli server --mcp`.

### A.6 Benchmarks

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| LongMemEval-S: recall_all@5 = 0.8872 | ✅ Verified | `evals/results/longmemeval_ablation_all_fixed.json:105-112`; `docs/user/operations/BENCHMARKS.md:3284,3290` | hybrid_rrf arm, 500 questions, artifact timestamp 2026-11-22 |
| recall_any@5 = 0.9787 | ✅ Verified | `evals/results/longmemeval_ablation_all_fixed.json:112`; `BENCHMARKS.md:1565` | Same artifact |
| Gate >= 0.85 PASS | ✅ Verified | `BENCHMARKS.md:3223,3290`; `evals/eval_longmemeval.py:848` | Gate is `recall_all@5 >= 0.85`; 0.8872 passes |
| 500 official questions | ✅ Verified (with caveat) | `evals/results/longmemeval_ablation_all_fixed.json:5`; `BENCHMARKS.md:3362` | 500 = 470 non-abstention + 30 abstention from `xiaowu0162/longmemeval-cleaned`; full dataset is NOT committed (lives in `datasets/`), only a small subset is (`evals/data/longmemeval_s_subset.json.meta.json:21` says subset is not leaderboard-comparable) |
| hybrid_rrf native path | ✅ Verified | `BENCHMARKS.md:1565,3290`; `evals/README.md:7` | Native HNSW+BM25+RRF; `hybrid_graphrag` (0.8489) is a Python harness heuristic, kept as experimental ablation |
| 0 LLM tokens | ✅ Verified | `evals/results/longmemeval_ablation_all_fixed.json:106`; `BENCHMARKS.md:3284` | `llm_tokens_consumed = 0`, $0.00 |
| "certified in v0.10.0" | ⚠️ Misleading version label | `BENCHMARKS.md:1563`; `Cargo.toml:850`; git tags | Tree version is 0.10.0 but it is unreleased (`CHANGELOG.md:14-18` [Unreleased]); latest git tag is `v0.9.0`. Certification ran 2026-11-22 on `develop`, not on a released v0.10.0 |
| LoCoMo benchmark with strict judge audit | ❌ Not supported | `BENCHMARKS.md:3323-3325` (NOT MEASURED); `evals/eval_locomo.py:2,1172`; `evals/README.md:8` | Harness exists (`eval_locomo.py`, MEM0-05, official schema adapter FIND-667, `--strict-embeddings`) but: no judge/audit code in repo (grep `judge` finds none), only synthetic smoke runs, real corpus never run. The "audit" cited (`BENCHMARKS.md:3215`) is an external independent audit of LoCoMo (6.4% answer-key error, judge accepts up to 63% wrong) used as context, not something this repo performed |
| Current version | ℹ️ Mixed | `Cargo.toml:850` (0.10.0); `Cargo.lock:5702` (0.10.0); `CHANGELOG.md:14-18`; `git tag` → v0.9.0 | Working tree: 0.10.0 (unreleased). Latest release/tag: v0.9.0. "v0.9.0+" headers (`README.md:309`) refer to the published release; "certified in v0.10.0" and "post-v0.10.0 roadmap" refer to the unreleased tree version |
| Eval harness for LongMemEval-S / LoCoMo | ✅ Exists | `evals/eval_longmemeval.py`; `evals/eval_locomo.py`; `evals/memory_harness.py`; `evals/calibration.py`; `evals/memory_bench.py`; `evals/data/precompute_embeddings.py`; `evals/runners/head_to_head.py` | LongMemEval harness is real and produced the certified artifact; LoCoMo harness works but has only synthetic smoke results |

### A.7 Negocio y roadmap

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| 1. Studio Pro desktop has no code in `develop`; lives in `develop-desktop` worktree, referenced at Backlog-negocio.md:113 | ✅ Supported | `docs/dev/Backlog-negocio.md:113`; `git worktree list` → `C:\Users\Eros\VantaDB Proyect\develop-desktop  0ad38c542 [develop-desktop]`; `git ls-tree develop` has no desktop/studio dir | Line 113 exists and says exactly that. Branch `develop-desktop` exists (also remote `origin/develop`/`main`; no remote develop-desktop listed). Desktop code (`feature-freez/desktop/`, Tauri+frontend) is in the worktree, not in `develop`. |
| 2. Team Sync Cloud only has the waitlist GTM-05 in Backlog.md | ⚠️ Partially supported | `docs/dev/Backlog.md:525` (GTM-05); `:209` (FIND-303); `:61` (MEMG-05) | GTM-05 exists and is the only row mentioning the `teamsync` waitlist track. But underlying Team Sync sync work exists as `FIND-303` (event-log transport, vector clocks) and `MEMG-05` (multi-writer) — not branded "Team Sync Cloud". |
| 3. License is Apache-2.0 | ✅ Supported | `LICENSE:1-2`; `Cargo.toml:853`; 13 other crate `Cargo.toml` license fields | LICENSE is Apache 2.0; every crate checked declares `license = "Apache-2.0"`. |
| 4. Pricing: Core+MCP free, Studio Pro $9.99/mo, Team Sync $12/user/mo, Enterprise from $750/mo (~$1000 typical) | ✅ Supported as documented pricing | `docs/dev/Backlog-negocio.md:93-96`; `docs/dev/plans/archive/2026-11-03-master-execution-plan.md:66,83,876-877`; `docs/dev/strategy/OEM_ONE_PAGER.md:86` ($750–$1,000) | All four figures match exactly ($0, $9.99/mes, $12/usuario/mes, $750–$1,000/mes). This is internal approved pricing; the public `/licensing` page is still pending (`BIZ-15`) and `vantadb.dev` does not resolve (GTM-05, NXDOMAIN 2026-11-27). |
| 5. `vantadb` executable / CLI exists (open source) | ⚠️ Mostly supported | `Cargo.toml:2,367-371`; `vantadb-server/Cargo.toml:10-12`; `README.md:43,74,363` | CLI exists and is Apache-2.0 open source, but the binary is named `vanta-cli` (`src/bin/vanta-cli.rs`), plus `vantadb-server`. There is no executable literally named `vantadb`; `vantadb` is the crate/package name (`vantadb = "0.9"` on crates.io). |
| 6. Exportable to Markdown, git-friendly | ✅ Supported | `src/cli.rs:104-106`, `:115-119`, `:638-647` | `export --format md` writes one Markdown file per record under `<out>/<namespace>/<key>.md` with JSON frontmatter; the code's own doc comment calls it "git-friendly" and says it round-trips with `vanta-seed import-md`. Default format is jsonl. |

### A.8 Las 8 dimensiones: rutas y structs

| Dimension | Path status | Struct status | Evidence |
|---|---|---|---|
| D1 Trabajo | TRUE 2/2 | PARTIAL 1/4: `ThreadStore` ✓; `WorkingMemory` ✗, `ContextCompressor` ✗, `MemoryMessage` ✗ | `src/agentic/thread.rs:168`; `vanta-memory/src/context_engine/mod.rs` (has `ChatMessage`, `TokenEstimator`, `AggressiveBoundary`; 0 hits for the 3 names) |
| D2 Episódica | TRUE 3/3 | PARTIAL 1/4: `DuplicatePreventionFilter` ✓; `FastGate` only as enum `FastGateDecision`; `BloomFilter` ✗; `EpisodicStore` ✗ | `src/utils/duplicate_prevention.rs:87`, `:344`, `:26` (`BloomSaturation`); `vanta-memory/src/core/mod.rs` |
| D3 Semántica | TRUE 3/3 | PARTIAL 0/5 exact: `GraphRAGPipeline` is `GraphRagPipeline`; `HnswIndex` ✗; `BM25Index` ✗; `SemanticStore` ✗; `KnowledgeGraph` ✗ | `src/graphrag/pipeline.rs:7`; `src/index/neighbor_index.rs:15` (`HnswNeighborIndex`), `src/index/graph/core.rs:15` (`CPIndex`); `src/text_index.rs:37` (BM25 consts only) |
| D4 Procedimental | TRUE 2/2 | PARTIAL 2/5: `SkillRecord` ✓, `SkillVersion` ✓; `SkillExtractor` ✗ as struct; `ProceduralStore` ✗; `Playbook` ✗ | `src/sdk/types.rs:639`; `vanta-memory/src/core/skill/conversation_add/sink.rs:58`; `vanta-memory/src/core/skill/skill_extractor.rs:67` (`SkillExtractorConfig`); `src/skills.rs:72` (`SkillStore`) |
| D5 Temporal | TRUE 2/2 | PARTIAL 3/5 in claimed files: `valid_at_ms` ✓, `invalid_at_ms` ✓, `superseded_by` ✓; `recorded_at_ms` elsewhere; `as_of` ✗ | `src/sdk/types/record.rs:224,386,372`; `recorded_at_ms` at `vanta-memory/src/core/record/lifecycle.rs:64`; `as_of_ms` at `src/query.rs:136`; `src/node/edge.rs:22` only `created_at_ms` |
| D6 Confianza | TRUE 2/2 | PARTIAL 2/4: `PurgeCertificate` ✓, Merkle `audit.jsonl` ✓; `ConfidenceClass` ✓ but other module; `trust_score` ✗ | `src/attestation.rs:104`; `src/audit.rs:463` (`verify_merkle_trail`), `:6`; `src/sdk/types/record.rs:116`; 0 hits `trust_score` |
| D7 Identidad | TRUE 3/3 | PARTIAL 1/4: `LabelIntern` ✓; `EntityNode` ✗, `FellegiSunter` ✗, `mark_duplicate` ✗ | `src/node/label.rs:7`; `src/entity/mod.rs:47,113` (`Entity`, `EntityStore`); `src/entity/linking.rs:28` (Fellegi-Sunter URL only), `:322` (`ManualLink`), `mark_duplicate` in comments only |
| D8 Meta-Memoria | TRUE 3/3 | TRUE 4/4 names present: `CostEstimator` ✓, `auto_tune` ✓ (module + field), `exact_scan` ✓ (fn), `ef_search` ✓ (field) | `src/cost_estimator.rs:136`; `src/index/auto_tune.rs:5` (`AutoTune`), `src/index/graph/types.rs:159,143`; `src/sdk/search/vector.rs:218`; `src/telemetry.rs:17` |

Layering: L0–L3 exists (`vanta-memory/src/lib.rs:4,38-39`; `docs/api/VANTA_MEMORY.md:265-268`) but the claimed mapping is PARTIAL: code is L0 capture, L1 episodic extraction, L2 scenes, L3 persona; "L2 semantic / L3 procedural" appears only in the plan doc (`docs/dev/plans/archive/2026-11-03-master-execution-plan.md:624`).

**1/8 dimensions fully match.**

### A.9 MGR-25 (formatos e ingestores) y track PI

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| 1. `vanta-memory/src/ingest/` with native ingestors (MD, JSON/JSONL, chat, source) | PARTIAL | `vanta-memory/src/ingest/mod.rs:19-25`, `:1-4` | Dir exists but is a **wiki-ingest pipeline** (scan→chunk→LLM extract→merge→persist), not format ingestors. Native ingestors live in core: `src/wiki/ingestors.rs:93,99,104,109` (Txt/Json/Csv/Md). Chat turns: `vanta-memory/src/core/skill/skill_extractor.rs:97`. Source code: `vantadb-mcp/src/code_index.rs` |
| 2. `seed/md_import.rs` (Markdown + YAML frontmatter) | TRUE | `vanta-memory/src/seed/md_import.rs:120-136`, `:315` | Markdown importer; frontmatter split, JSON first then `parse_yaml_frontmatter` fallback |
| 3. `src/wiki/sources.rs` (recursive doc ingestion) | TRUE | `src/wiki/sources.rs:84` (`scan_local_sources`), `:116` (`collect_text_files`) | Recursive walk of registered extensions, gitignore-aware, traversal-guarded |
| 4. `src/transcript.rs` (chat turn chunker) | PARTIAL | `src/transcript.rs:69` (`segment_transcript`) | File exists but is transcript file I/O (read/write/append) + line segmentation, not a chat-turn chunker. Turn handling is in `vanta-memory/src/core/skill/skill_extractor.rs:24,97` |
| 5. `SOURCE_CHAR_BUDGET = 28_000` | TRUE | `src/wiki/sources.rs:34` | Exact constant, re-exported `src/wiki/mod.rs:31` |
| 6. `VantaValue` enum with the 10 listed variants | FALSE | `src/sdk/types.rs:124` | No `VantaValue` in any `.rs` (only doc/.d.ts references). Actual enum is `Value`: String, Int, Float, Bool, DateTime, ListString/Int/Float/Bool/DateTime, Null — none of Boolean/Integer/Text/Bytes/Array/Object/DenseVector/SparseVector |
| 7. `MemoryRecord` with key/content/embedding + nested bitemporal/epistemic/governance | PARTIAL | `src/sdk/types/record.rs:341-416` | Fields exist but **flat, not nested**: `key:345`, `payload` (not content), `vector` (not embedding), `valid_at_ms:381`/`invalid_at_ms:386` (no `recorded_at_ms`; that lives in `vanta-memory/src/core/record/lifecycle.rs:64` Provenance), `confidence_class:389`/`confidence:393`/`derived_from:399`, `quarantined_at_ms:403`/`quarantine_reason:409` |
| 8. `code_index.rs` (tree-sitter AST, file-per-node, FNV-1a, defines) | PARTIAL | `vantadb-mcp/src/code_index.rs:19-22`, `:14`, `:426`, `:62` | Exists; file-per-node ✓ (:58-60), FNV-1a ✓ (:426), `defines` edge ✓ (:62). NOT tree-sitter/AST: line-based Rust-only scanner, "no new dependencies"; tree-sitter chunker deferred to FIND-299 |
| 9. MGR-22/23/24 implemented (repo-map, adr_propose/approve, bug→fix linker) | PARTIAL | `code_index.rs:1-2`; `docs/dev/research/mgr-23-24-memoria-proyecto.md:110-111` | MGR-22: only v0 code-index (incremental by hash); repo-map scene deferred. MGR-23/24: **spec only, impl pending** — `adr_propose`/`adr_approve` appear only in docs, zero code |
| 10. `src/graph.rs` (graph engine) | PARTIAL | `src/graph.rs:6-9,18` | Exists as `GraphTraverser` (BFS/DFS/topo sort), but header states it is a "Local graph traversal helper" and v0.1.x "does not claim to be a full-featured graph database or graph query engine" |
| 11. `PromptInjectionGuard` in write path | NOT FOUND | `src/admission.rs:19-21` | No such symbol anywhere in repo (case-insensitive). The write path has an admission policy that explicitly states "No automatic prompt-injection detection" |

## Anexo B: Resultados crudos de subagentes (ronda 2)

### B.1 Las 8 dimensiones (verificación detallada)

**1. Memoria de Trabajo**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| struct `WorkingMemory` | FALSE | no match repo-wide | No existe. Contexto real: `assemble`/`AggressiveBoundary`/`TokenEstimator` en `vanta-memory/src/context_engine/` |
| struct `ContextCompressor` | FALSE | `vanta-memory/src/context_engine/compressor.rs` | No existe tipo; hay funciones `score_message`, `apply_boundary`, `INITIAL_THRESHOLD=7`/`FLOOR_THRESHOLD=1` (:26-28) |
| `ContextEngine` monitorea tokens, watermark ≥75% | FALSE | `engine.rs:110` (`fn assemble`) | No existe `ContextEngine` ni watermark 75%; la cascada va de threshold 7 a 1 |
| MMD = Memory Markdown Document | PARTIAL | `vanta-memory/src/context_engine/mmd.rs:1-12` | MMD = "current-task memory", `TaskMemory`; Mermaid fue explícitamente descartado (D23) |
| `ThreadStore` + checkpoints + WAL; `MemoryMessage` con TTL | PARTIAL | `src/agentic/thread.rs:39,48,80-81,168` | `ThreadStore` real; structs son `Message{role,content,timestamp,metadata}` y `MessageThread`; TTL a nivel thread (`ttl_secs`), no por mensaje; sin API de checkpoint (WAL del StorageEngine) |
| Promoción a `EpisodicStore` (L1) vía `pipeline_worker.rs` | FALSE | `vanta-memory/src/services/pipeline_worker.rs` | `pipeline_worker` existe; `EpisodicStore` no. L1 = records (`core/record`) |
| tests `agentic_thread_test.rs` / `context_engine.rs` | PARTIAL | `tests/message_thread_test.rs`; `vanta-memory/tests/context_engine.rs` | El primero no existe con ese nombre; el segundo sí |

⚠ Inconsistencia: los tres structs centrales del "[REAL]" no existen; la funcionalidad está repartida en funciones libres.

**2. Memoria Episódica**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `EpisodicStore` L1 | FALSE | no match | L1 = records (`vanta-memory/src/core/record`); no hay store episódico |
| `FastGate` en `src/sdk/api/memory.rs` | PARTIAL | `src/utils/duplicate_prevention.rs:344-381`; `memory.rs:1460` | No es struct: `enum FastGateDecision` + `fast_gate_classify`; se invoca desde memory.rs |
| Bloom XxHash64 + 3 sales `0x5A/0x3C/0x1E` | TRUE | `duplicate_prevention.rs:11,18,87` | `K_SALTS` exactos; el bloom vive dentro de `DuplicatePreventionFilter` (no struct `BloomFilter`) |
| Jaccard léxico + HNSW Top-5 + bandas 0.92/0.78 | TRUE | `duplicate_prevention.rs:358-374`; `memory.rs:1436-1460` | Top-k=5 vía `search`; clasificación `>=0.92`/`0.78..0.92`/`<0.78` confirmada |
| `hit_count`, `trust_score++` en NOOP | FALSE | no match repo-wide | No existen; el NOOP hace `reinforce(Used)` → confidence +0.05 (`record.rs:154-159`) |
| `MergePolicy::Supersede` + `LABEL_SUPERSEDED_BY` | TRUE | `src/sdk/merge.rs:45-50`; `src/sdk/api/graph.rs:25` | Confirmado |
| `ConfidenceClass`, `valid_at_ms`, `transcript.rs`, `Embedded::search` valid_window | TRUE | `record.rs:116,381`; `src/transcript.rs`; `record.rs:560-565` | Confirmado |
| LongMemEval 500 y `eval_locomo.py` con `recall_all@5 >= 0.85` | PARTIAL | `evals/eval_longmemeval.py:6`; `evals/eval_locomo.py:19` | El gate 0.85 es de eval_longmemeval.py; locomo reporta recall@5/10 |

⚠ Inconsistencia: el refuerzo por duplicado se describe con campos inexistentes (`trust_score`, `hit_count`).

**3. Memoria Semántica**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `SemanticStore` L2 + `KnowledgeGraph` | FALSE | no match | L2 = scenes (`vanta-memory/src/core/scene`); grafo real = `GraphTraverser` (`src/graph.rs:18`) y `GraphRagPipeline` (`src/graphrag/pipeline.rs:7`) |
| `BM25Index` + `HnswIndex` | FALSE | `src/sdk/types/search.rs:132`; `src/index/graph/types.rs:139` | No existen esos structs; BM25 vive en text_index/planner, HNSW = `CPIndex`/`HnswConfig` |
| RRF con k=60 | TRUE | `src/search_profile.rs:20` | `RRF_K = 60.0`, pero en el planner (`src/planner.rs:161-229`), no en graphrag |
| RRF en `retrieve.rs:54-65`; `degree_boost` | FALSE | `src/graphrag/retrieve.rs:53-83` | Ese rango es fetch de nodos; el score es `0.6*norm_seed + 0.3*hop_boost + 0.1*degree_factor` (:83) |
| Min-Max a [0,1] | TRUE | `retrieve.rs:35-51,64-72` | Confirmado (FIND-608) |
| `max_degree_per_node = 128` en `pipeline.rs:70` | PARTIAL | `src/graphrag/expand.rs:13`; `pipeline.rs:71` | Valor correcto; constante en expand.rs y default en pipeline.rs:71 (no :70) |
| `extract_content` con `FIELD_PAYLOAD` | TRUE | `retrieve.rs:10-25` | Confirmado (GR-03) |
| `LabelIntern` persistente (`FIND-609`) | TRUE | `src/node/label.rs:7`; `src/storage/engine/mod.rs:627-633` | Confirmado |
| tests `graphrag_test.rs`; bench `canonical_p99.rs` con 50k nodos y sub-5ms | PARTIAL | `tests/graphrag_test.rs`; `benches/canonical_p99.rs:5-20` | Test sí; el bench mide 100k vectores GloVe HNSW, no GraphRAG de 50k nodos; la latencia sub-5ms no está respaldada |

⚠ Inconsistencia: se atribuye a `retrieve.rs` una fusión RRF que allí no existe.

**4. Memoria Procedimental**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `ProceduralStore` L3 | FALSE | `vanta-memory/src/lib.rs:38-39` | L3 = persona (`core/persona`), no procedimental |
| `src/skills.rs` + `check_version`/`commit_new_head` (`SK-02..03`) | TRUE / PARTIAL | `src/skills.rs:72,742,769`; `SK-02` en :63,110,928 | Métodos reales (privados); `SK-02` citado, `SK-03` no aparece |
| `Playbook` + playbooks bug→fix | FALSE / PARTIAL | `src/skills.rs:41,486` | No existe `Playbook`; la minería bug→fix es real con `BugFixPattern`/`record_bugfix`/`query_bugfix` |
| REST `/api/v2/skills` | TRUE | `src/server/router.rs:255-259`; `vantadb-server/tests/e2e.rs:476` | Confirmado |
| MCP `skill_get`, `skill_archive`, etc. | PARTIAL | `vantadb-mcp/src/skills.rs:264-268` | Reales: `skill_list`, `skill_view`, `skill_create`, `skill_update`, `skill_patch`, `skill_files_write`; no `skill_get` ni `skill_archive` |
| `SkillRecord` con id/name/description/version/preconditions/postconditions/playbook | PARTIAL | `src/sdk/types.rs:639-665` | Existe en sdk/types.rs (no skills.rs): `skill_id, version, is_head, owner_agent, name, description, content, content_hash, metadata, created_at, updated_at, expires_at`; sin pre/postconditions ni playbook |
| `VersionConflict` | FALSE | `src/skills.rs:744` | El error real es `Error::ExecutionConflict` |
| `FIND-605` anti-race | TRUE | `skills.rs:76`; `src/skills/tests.rs:519` | Confirmado |
| `SkillExtractor` + `vanta-memory/src/core/skill/` | PARTIAL | `skill_extractor.rs:67`; `conversation_add/sink.rs:58,87` | Solo existe `SkillExtractorConfig` (no `SkillExtractor`); `SkillVersion` y `SkillCoreSink` sí existen |
| tests `skills_test.rs` / `skill_extract.rs` | PARTIAL | `src/skills/tests.rs`; `vanta-memory/tests/skill_extract.rs` | El primero está inline, no en tests/; el segundo existe |

⚠ Inconsistencia: el "almacén procedimental L3" choca con la capa real L3 = persona.

**5. Memoria Temporal (Bitemporal)**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `MemoryRecord` con `valid_at_ms`, `invalid_at_ms`, `recorded_at_ms`, `superseded_by` | PARTIAL | `src/sdk/types/record.rs:341-415` | Validez y supersesión sí (:372,375,381,386); NO hay `recorded_at_ms` en MemoryRecord (solo en `ContradictionProvenance`, `vanta-memory/src/core/record/lifecycle.rs:64`); `payload` es `String` (:347), no `Value` |
| `EdgeRecord` bitemporal en `src/node/edge.rs` | FALSE | `src/node/edge.rs:9-22` | El struct es `Edge {target,label_id,weight,reverse,created_at_ms}`; sin `valid_at_ms`/`invalid_at_ms` |
| `AS OF` / `valid_window` nativos | TRUE | `src/parser/mod.rs:1441-1511`; `src/executor.rs:447-502`; `record.rs:560-565` | Confirmado en IQL, executor y opciones de list/search |
| `SearchQuery::text(...).as_of(...).execute()` | FALSE | no match | No existe `SearchQuery`; la API real es `MemorySearchRequest`/`MemoryListOptions` con `as_of_ms` |
| Filtro temporal de primer orden en `src/physical_plan/` | PARTIAL | `src/physical_plan/` existe; `executor.rs:501-502` | El filtro `as_of` real se aplica en executor (`filter_valid_at`), no en el plan físico |
| `supersede` no destructivo | TRUE | `src/sdk/api/memory.rs:3159,1669` | Sella `superseded_by`/`invalid_at_ms` y crea arista |
| tests `temporal_test.rs` + migración bitemporal en `src/migration.rs` | PARTIAL | `src/migration.rs`; `tests/cli_tests.rs:1739-1752`; `tests/fastgate_and_group_commit_test.rs:83-86`; `tests/importers.rs` | `migration.rs` existe con backfill bitemporal; NO existe `tests/temporal_test.rs` (cobertura dispersa) |

⚠ Inconsistencia: el snippet de `MemoryRecord` incluye un campo (`recorded_at_ms`) y un tipo (`Value`) que el struct real no tiene.

**6. Memoria de Confianza (Procedencia)**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `trust_score` en [0,1] | FALSE | no match repo-wide | No existe; el score real es `confidence: f32` |
| `confidence`, `confidence_class`, `derived_from: Vec<String>` | TRUE | `record.rs:389,393,399` | Confirmado |
| `ConfidenceClass` con Asserted 0.85 / Derived 0.60 / System 1.00 / Inferred 0.40 | FALSE | `record.rs:116-122,75,82` | Solo `Asserted` y `Derived` (`#[non_exhaustive]`); `default_confidence()=1.0`; `DERIVATION_DISCOUNT=0.9` |
| Refuerzo +0.05 / decaimiento -0.10 | TRUE | `record.rs:154-159`; `memory.rs:3257` | Documentado e implementado vía `ReinforceOutcome` (no se llama "Ebbinghaus" en core) |
| Asserted prevalece sobre Derived | PARTIAL | `memory.rs:603-625` | Hay validación de clases (Asserted sin parents, Derived con parents); regla explícita de precedencia en contradicciones no encontrada |
| W3C PROV | PARTIAL | `record.rs:315` (`with_art50_provenance`) | Hay metadatos de procedencia Art. 50; no estructuras PROV-DM |
| `audit.jsonl` con cadena Merkle SHA-256 | TRUE | `src/audit.rs:23-26,429-464` | `verify_merkle_trail` real |
| `PurgeCertificate` + `ForgetMode::Certified` | TRUE | `src/attestation.rs:104`; `src/sdk/api/memory.rs:102-105` | Confirmado |
| tests `audit_test.rs`, `attestation_test.rs`, `crypto_tests.rs` | FALSE | `tests/audit_log.rs`; inline en `attestation.rs` (23), `crypto.rs` (32) | Ninguno de los tres nombres existe; la cobertura está inline + audit_log.rs |

⚠ Inconsistencia: el diagrama 0.85/0.60 con 4 clases contradice el enum real de 2 variantes.

**7. Memoria de Identidad (Entidades)**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `EntityNode` | FALSE | no match | No existe; el nodo real es `NodeRecord` (`src/sdk/serialization/graph_types.rs:56`) |
| Fellegi-Sunter + embeddings en `src/entity/linking.rs` | TRUE | `linking.rs:1-29,107-161,366` | Algoritmo real (pesos m/u, log-likelihood, umbrales auto_link/review, coseno); no struct `FellegiSunter` |
| Jaro-Winkler | FALSE | `linking.rs:452-491` | El texto se compara por igualdad tras normalización (`normalize_text`); no hay Jaro-Winkler |
| `LabelIntern` persistente (`FIND-609`) | TRUE | `src/node/label.rs:7`; `storage/engine/mod.rs:627-633` | Confirmado |
| `mark_duplicate` | PARTIAL | `linking.rs:310-316` | Concepto real (`ManualLink` fuerza merge); no existe `fn mark_duplicate` |
| Fusión reversible con `same_as` / un-merge O(1) | PARTIAL | `src/sdk/api/graph.rs:25` | `LABEL_DERIVED_FROM` existe; `same_as` no; operación de desvinculación O(1) no encontrada |
| `src/entity/checker.rs`, `linking_tests.rs`, `checker_tests.rs` | TRUE | rutas existentes | Confirmado |
| tests `entity_resolution_test.rs` | FALSE | no existe | Cobertura real: linking_tests.rs, checker_tests.rs, entity/tests.rs |

⚠ Inconsistencia: se describe "Jaro-Winkler" donde el código usa igualdad normalizada, y un `EntityNode` inexistente.

**8. Meta-Memoria**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `CostEstimator` (COMP-028) | TRUE | `src/cost_estimator.rs:132-136` | Confirmado |
| `cardinality_stats` sin scans | TRUE | `cost_estimator.rs:6,165` | Confirmado |
| FIND-554/FIND-560 y `hnsw.node_count()` | TRUE | `cost_estimator.rs:74-76,152-165,284` | Bugs documentados en comentarios y cubiertos por tests |
| `FilterStrategy` Pre/In/Post con cortes 0.01/0.10 | TRUE | `cost_estimator.rs:119-129,246-251`; `PREFILTER_THRESHOLD=0.01` (:23); `HIGH_SELECTIVITY_THRESHOLD=0.1` (`planner.rs:71`) | Umbrales exactos |
| `IVF_NODE_THRESHOLD = 10_000` | TRUE | `cost_estimator.rs:70,406` | Confirmado |
| Auto-ajuste `ef_search` 16..256 | PARTIAL | `cost_estimator.rs:37-49`; `src/search_profile.rs:30` | Piso `top_k.max(16)` real; techo = `base_ef.max(top_k)`, no 256 (256 es `MAX_CANDIDATE_BUDGET`) |
| `memory.introspect()` / `coverage_score` | FALSE | no match | No existen; el único "introspection" es de features de backend (`src/backend.rs:168`) |
| CLI `vanta status`, `vanta count --namespace` | TRUE | `src/cli.rs:145,278-285` | Confirmado |
| CLI `vanta explain "SELECT ... trust_score > 0.8"` | FALSE | no match | No hay subcomando `Explain`; existe explain de búsqueda (`src/sdk/search/explain.rs`) y `trust_score` no existe |
| Latencias 0.4 / 1.2-3.5 / 4-8.5 ms | NOT FOUND | sin medición en repo | Números sin respaldo medible en el código/benches |

⚠ Inconsistencia: la "introspección epistémica" y `vanta explain` son superficie inventada; el resto del CBO es real y sólido.

**Global:** de las 8 dimensiones, la capa de fundamentos teóricos es plausible, pero la capa "[REAL]" de las dimensiones 1-4 y 6-7 mapea structs inexistentes (`WorkingMemory`, `ContextCompressor`, `EpisodicStore`, `SemanticStore`, `KnowledgeGraph`, `ProceduralStore`, `EntityNode`, `trust_score`) a un sistema cuya arquitectura real es: L0 capture → L1 records → L2 scenes → L3 persona (`vanta-memory/src/lib.rs:38-39`), con `Embedded`/`ThreadStore`/`SkillStore`/`CostEstimator` como piezas verificables. Las dimensiones 5 y 8 son las más fieles; la 3 y la 4 las más desalineadas.

### B.2 Los 10 ámbitos (verificación detallada)

**1. Hechos y Verdades**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| Schema v2 activo, `CURRENT_SCHEMA_VERSION = 2`, ADR-0046 | TRUE | `src/schema.rs:17`; `docs/dev/architecture/adr/ADR-0046-schema-v2-migracion-unica.md` | v2 with v1→v2 migration |
| `MemoryRecord` has `confidence_class`, `confidence: f32`, `last_validated_at_ms`, `derived_from`; `ConfidenceClass::{Asserted,Derived}`; D_a=1.0 | TRUE | `src/sdk/types/record.rs:116-122,341,389-399` | all present and serde-serialized |
| Derived confidence = min(parents)×0.9 | TRUE | `src/sdk/api/memory.rs:633-653` (`DERIVATION_DISCOUNT`), test `src/sdk/api.rs:1407-1424` | exactly 0.5×0.9=0.45 in test |
| `min_confidence` in `memory_search`, `search_with_method`, IQL | PARTIAL | `vantadb-mcp/src/handlers/tools.rs:450`; `src/sdk/serialization/vector_types.rs:128-134`; `src/sdk/types/record.rs:571-575` | true for MCP search + SDK search/list; IQL has no `min_confidence` (no match in `src/parser/`) |
| `WHERE confidence >= ?` in executor/planner optimizer | FALSE | `src/planner.rs` (no match); `src/executor.rs:468-484` | only a hard-coded drop of `SemanticSummary` nodes with score <0.4; no confidence predicate in IQL |
| `l1_extractor.rs` yields atomic subject/predicate/object claims + "no parentless claims" invariant | FALSE | `vanta-memory/src/core/record/l1_extractor.rs:1-14,80-92`; `vanta-memory/src/core/abstractions/types.rs:56-71` | one LLM call producing memories with `content/memory_type/priority/source_message_ids`; no S-P-O tuples, no invariant enforced |
| `l1_extractor.rs`/`l1_dedup.rs`/`scoring.rs` exist; selective abstention | TRUE | `vanta-memory/src/core/record/`; abstention `tools.rs:432,465`, `vector_types.rs:242` | l1_dedup is 2-phase LLM dedup (`l1_dedup.rs:1-15`); scoring is relevance composite, not epistemic |

**2. Relaciones y Dependencias**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `GraphEngine` in `src/graph.rs` | FALSE | `src/graph.rs:17` | struct is `GraphTraverser`; no `GraphEngine` symbol anywhere |
| `EdgeIndex` + `remove_all_for_node` | TRUE | `src/edge_index.rs:7,37` | concurrent adjacency index |
| GraphEngine caps `max_degree_per_node = 128` | PARTIAL | `src/graphrag/expand.rs:13,33-36`; `src/graphrag/pipeline.rs:71` | value 128 is real but in GraphRAG expansion, not graph.rs; follows storage order + `min_edge_weight`, no weight/recency pruning |
| `TraversalDirection`; BFS with `get_many`, DFS, topo sort, `in_time_range` | TRUE | `src/graph.rs:29-42,49,66,96,239,263` | all present |
| Typed edges `defines`, `references`, `caused_by`, `supersedes_edge`; `depends_on`; `weight: f32` | PARTIAL | `vantadb-mcp/src/code_index.rs:62-64`; `src/skills.rs:554`; `src/sdk/api/graph.rs:26`; `src/node/edge.rs:15` | defines/references/caused_by/supersedes_edge/weight TRUE; `depends_on` NOT FOUND |
| Traversal latency `< 1 ms` | NOT VERIFIED | none | no benchmark evidence in repo output |
| `code_index.rs` builds edges from AST Tree-sitter | FALSE | `vantadb-mcp/src/code_index.rs:19-22` | line-based declaration scanner, "no new dependencies"; tree-sitter explicitly deferred (FIND-299) |
| `vanta-memory/src/core/abstractions/` has causal-linking abstractions | PARTIAL | `vanta-memory/src/core/abstractions/mod.rs` | dir exists (`llm_runner`, `types`) but no causal linking there |

**3. Tiempo y Orden Temporal**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `TemporalIndex` as primary index on Fjall | NOT FOUND | no symbol in `src` or `vanta-memory` | does not exist |
| `sequence_id: u64` assigned by WAL; `prev_episode_id` chain | NOT FOUND | no `sequence_id`/`prev_episode_id` in `src` | WAL has no such sequencing; `timestamp_ms: u64` does exist (`vanta-memory/src/core/conversation/l0_recorder.rs:70`) |
| Allen interval operators (`before/after/during/overlaps`) | NOT FOUND | `src/parser/` (no matches) | no interval algebra; only `as_of_ms`/`valid_window` |
| Temporal queries `< 0.5 ms` | NOT VERIFIED | none | no index, no benchmark |
| `src/transcript.rs` = transactional turn log with monotonic numbering | FALSE | `src/transcript.rs:17-78` | plain file read/write/append/segment/word_count helpers |
| `src/index/` + `src/scalar_index.rs`; `wal.rs` CRC32C; `conversation/` dir | TRUE | `src/index/`; `src/scalar_index.rs`; `src/wal.rs:104-118`; `vanta-memory/src/core/conversation/` | WAL versions: v3 plaintext `wal.rs:26`, v5 encrypted `:65`, v4 legacy `:72` |

**4. Tiempo en el Sistema vs. Realidad**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `valid_at_ms: u64`, `invalid_at_ms: Option<u64>`, half-open `[valid, invalid)` | TRUE | `src/sdk/types/record.rs:376-386,456-458` | default valid=created_at; `is_valid_at` exact |
| `recorded_at_ms: u64` (WAL-confirmed, immutable) | NOT FOUND | `src/sdk/types/record.rs:351-353` | only `created_at_ms` and `updated_at_ms` |
| `updated_at_ms` = last mutation | TRUE | `record.rs:353` | present |
| Supersession sets `invalid_at_ms` + `superseded_by` | TRUE | `record.rs:367-375`; `src/sdk/merge.rs:20-21` | preserved |
| IQL `AS OF`; `as_of_ms` in memory_search/search_with_method/memory_list | TRUE | `src/query.rs:136`; `src/parser/grammar.rs:353,786`; `tools.rs:451`; `vector_types.rs:141`; `record.rs:560` | parser tests confirm `AS OF`; exact `WHERE AS OF` form not verified |
| `src/storage/engine/get.rs` evaluates temporal predicates | PARTIAL | `src/executor.rs:501-503` | filtering is in executor (`filter_valid_at`); no temporal logic in engine/get.rs |
| ADR-0046 | TRUE | `docs/dev/architecture/adr/ADR-0046-schema-v2-migracion-unica.md` | exists |

**5. Vigencia y Obsolescencia**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `MergePolicy::Supersede`, `superseded_by`, `superseded_at_ms`, `supersedes_edge`, `exclude_superseded` | TRUE | `src/sdk/merge.rs:45-50`; `src/sdk/types/record.rs:372-375,549-554`; `src/sdk/api/graph.rs:26` | all present |
| `src/storage/archive.rs` archives expired records to cold storage with Merkle audit chain | FALSE | `src/storage/archive.rs:1,35,145,418` | it is HNSW rebuild/layout compaction/reindex utilities, no archival worker or hash chain |
| `supersede(ns, old_key, new_key)` in `delete.rs` & `ops.rs` | FALSE | `src/sdk/api/memory.rs:3103` | implemented in SDK memory API; no match in storage/engine |
| Ebbinghaus decay R=e^(−t/S) | PARTIAL | `vanta-memory/src/core/record/scoring.rs:16-18`; `vanta-memory/src/core/record/lifecycle.rs:12` | exponential half-life retention `2^(−age/half_life)` per memory type; no Ebbinghaus formula or stability term |
| ADR-0028 | TRUE | `docs/dev/architecture/adr/ADR-0028-core-decay-supersession.md` | exists |

**6. Identidad y Referencia**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `LabelIntern` in `src/entity/`, maps to `u128`/`EntityId` | FALSE | `src/node/label.rs:7-29` | `LabelIntern` interns **edge labels** as String↔u32; `src/entity/` holds EntityStore/linking/scene; `EntityId` NOT FOUND |
| LabelIntern persisted on disk + cached | TRUE | `src/storage/engine/init.rs:293`; `src/storage/engine/mod.rs:487` | JSON blob persisted, mutex-cached |
| Canonical entity resolution / cross-session coreference | PARTIAL | `src/entity/linking.rs:1-25` | deterministic Fellegi-Sunter record linkage (+ embeddings), no LLM judge; no Centering Theory (NOT FOUND) and no pronoun resolver |
| `src/node/unified.rs`; `vanta-memory/src/core/scene/`; `l1_dedup.rs` | TRUE | `src/node/unified.rs`; `vanta-memory/src/core/scene/mod.rs`; `vanta-memory/src/core/record/l1_dedup.rs` | files exist |

**7. Contexto y Procedencia**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `model_id`, `agent_id`, `session_id`, `source_episode_ids` obligatory in `MemoryRecord` | FALSE | `src/sdk/types/record.rs:341-416`; `vanta-memory/src/core/abstractions/types.rs:111-123,256` | none are MemoryRecord fields: session/agent/team/user ids live on the vanta-memory record type; `source_episode_ids` in SceneMeta/metadata; `model_id` only in MCP manifest validation (`tools.rs:3714`) |
| EU AI Act Art. 50 provenance | PARTIAL | `src/sdk/types/record.rs:314-336,467-505` | optional metadata helpers (ai_generated, synthesizer_model, confidence_score, prompt_hash), not mandatory |
| `src/audit.rs` Merkle ledger + `audit.jsonl` | TRUE | `src/audit.rs:362,463-464` | SHA-256 hash chain ("Merkle trail") |
| `trace_lineage(record_id)` | NOT FOUND | no match in repo | does not exist |
| `memory_generation_log/`; `l1_writer.rs` | TRUE | `vanta-memory/src/core/memory_generation_log/mod.rs`; `vanta-memory/src/core/record/l1_writer.rs` | modules exist |

**8. Consistencia y Conflictos**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| FastGate calibrated at [0.78, 0.92] | TRUE | `src/utils/duplicate_prevention.rs:344-367` | ≥0.92 or jaccard≥0.85 → NoopReinforce; 0.78..0.92 → Supersede; <0.78 → Add |
| FastGate implemented in `l1_dedup.rs` | FALSE | `src/utils/duplicate_prevention.rs:344`; `src/sdk/api/memory.rs:1460-1486` | `l1_dedup.rs:1-15` is the LLM two-phase dedup; FastGate is a write-time dedup gate in core SDK |
| Write-time, `< 0.1 ms` | PARTIAL | `src/sdk/types/record.rs:248-266`; `src/sdk/api/memory.rs:1393-1398` | write-time TRUE; latency is traced, no <0.1 ms bound claimed or proven |
| ADR-0055 LWW | TRUE | `docs/dev/architecture/adr/ADR-0055-multi-writer-merge-lww.md`; `src/sdk/merge.rs:7-21` | exists |
| Winner = `max(updated_at_ms, hash(canonical_content))`, FNV-1a/SHA-256 tiebreak | FALSE | `src/sdk/merge.rs:9-14,106-131`; `src/utils/duplicate_prevention.rs:391-395` | order key is `(updated_at_ms, content bytes)` lexicographic; no hash tiebreak (hash_content is XxHash64) |
| Loser preserved (`invalid_at_ms`, `superseded_by`) | TRUE | `src/sdk/merge.rs:20-21` | documented merge fields |
| `vanta-memory/src/core/reflection/` | TRUE | `vanta-memory/src/core/reflection/mod.rs` | exists |

**9. Aprendizaje Institucional**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `memory_dream()` engine function in `dream/mod.rs` | PARTIAL | `vantadb-mcp/src/handlers/tools.rs:409`; `vanta-memory/src/core/dream/mod.rs:1043` | MCP tool is named `memory_dream`; the Rust entry is `consolidate_session` — no `memory_dream` fn |
| Isolated namespace `dream/<run_id>` | PARTIAL | `vanta-memory/src/core/dream/mod.rs:537-540` | actual is `dream/<session>/<run_id>` |
| `skill_extractor.rs`; `src/skills.rs`; `SkillRecord` | TRUE | `vanta-memory/src/core/skill/skill_extractor.rs`; `src/skills.rs:72`; `src/sdk/types.rs:639` | SkillStore with versioned SkillRecord |
| `ProceduralStore` | NOT FOUND | no symbol | closest is `SkillStore` (`skills.rs:72`) |
| Playbooks enter `Quarantined`; `negative_pattern` blocks actions | NOT FOUND | no matches | no such states/tags; quarantine exists only on MemoryRecord (explicit-write flag) |
| Promotion after validation | PARTIAL | `dream/mod.rs:161,755,936` | explicit promotion plan with dry-run/quality gate and `with_auto_promote_safe`; isolation replaces a "Quarantined" state |
| `reflection/` | TRUE | `vanta-memory/src/core/reflection/mod.rs` | exists |

**10. Seguridad y Superficie de Ataque**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `PromptInjectionGuard` (write-time, `< 0.1 ms`) | NOT FOUND | no symbol in repo; hooks only `vanta-memory/src/core/hooks/auto_capture.rs:144-163` and `auto_recall.rs:111-140` | no injection pattern scanner; capture only trims/strips code fences; recall has trust/ACL classification |
| Injection sets `quarantined_at_ms = Some(t)` | PARTIAL | `src/sdk/types/record.rs:400-415` | field exists, but it is set by explicit write/unreviewed import/derived promotion, never by an injection detector |
| `forget()` crypto-shredding in `vfile_crypto.rs` | FALSE | `src/sdk/api/memory.rs:2658-2663`; `src/crypto/registry.rs:709` | `forget` is a Soft/Hard/Certified purge (WAL+vector compaction, certificate) in the SDK; KeyRegistry exposes `rotate`, no key deletion |
| AES-256-GCM / ChaCha20-Poly1305 | PARTIAL | `src/crypto.rs:8,79,696` | AES-256-GCM only; ChaCha20 NOT FOUND |
| `src/rbac.rs` namespace RBAC; `TenantId` | PARTIAL | `src/rbac.rs:16-79` | in-process role/permission manager with namespace read/write; `TenantId` NOT FOUND |
| Merkle audit; engine stops fail-closed on divergence | PARTIAL | `src/audit.rs:463-464`; `src/cli_handlers/verify.rs:3-11` | chain + explicit `verify_merkle_trail`; no automatic engine fail-closed on tamper |

**Top inconsistencies**
- Do not exist at all: `TemporalIndex`, `GraphEngine`, `PromptInjectionGuard`, `EntityId`, `TenantId`, `ProceduralStore`, `sequence_id`, `prev_episode_id`, `recorded_at_ms`, `depends_on`, `trace_lineage`, Allen operators, Centering Theory, `Quarantined` playbooks, `negative_pattern`.
- `LabelIntern` is edge-label interning (u32) in `src/node/label.rs`, not entity interning (u128) in `src/entity/`.
- FastGate thresholds are real but live in `src/utils/duplicate_prevention.rs` + `src/sdk/api/memory.rs`, not `l1_dedup.rs`; `max_degree_per_node=128` is real in `graphrag`, not `graph.rs`.
- `forget()` is a certified purge, not crypto-shredding, and is in the SDK, not `vfile_crypto.rs`; ChaCha20-Poly1305 is absent.
- `archive.rs` is HNSW rebuild/compaction, not cold archival; `transcript.rs` is a plain file helper, not a sequenced log.
- Provenance fields (`model_id`, `agent_id`, `session_id`, `source_episode_ids`) are not `MemoryRecord` fields; Art. 50 support is optional metadata.
- Decay is half-life exponential retention, not the Ebbinghaus stability curve; LWW tiebreak is content bytes, not FNV/SHA.
- `memory_dream` is an MCP tool name; the Rust entry point is `consolidate_session`, and runs live in `dream/<session>/<run_id>`.

### B.3 Las 6 áreas del ciclo de vida (verificación detallada)

**Persistencia**

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| Contenedor único `.vanta` para todo | FALSE | src/lsm.rs:63-66; src/config.rs:512; vantadb_data/ | Directorio: `data/vstore_L0..L3.vanta`, `vanta.shard0..3.wal` (+`vanta.wal.shards`), `vector_index.bin`, `keyspaces/0..10`, `0.jnl` |
| `VFILE_VERSION = 2` (plaintext) | TRUE | src/storage/vfile.rs:74 | v2 plano; el cifrado es `VFILE_ENCRYPTED_VERSION` (v4) |
| Sobre AEAD por nodo `[u32 blob_len][12B nonce][ct‖16B tag]` | TRUE | src/storage/vfile.rs:81-83 | Envelope por registro, AAD con identidad de segmento desde v4 |
| "WAL v4" / `WAL_ENCRYPTED_FORMAT_VERSION = 4` | FALSE | src/wal.rs:65, 72 | v5 es el vigente (AAD liga identidad de segmento); v4 es legacy y se rechaza al abrir (wal.rs:46-50) |
| Historia WAL v1/v2/v3 (Prepare, hash-chain) | TRUE | src/wal.rs:13-25 | v3 = hash-chain; v2 = two-phase `Prepare` |
| Cadena `prev_hash‖record_hash` 32B SHA-256, `CHAIN_GENESIS`, fórmula `SHA-256(prev‖len‖payload‖crc)` | TRUE | src/wal.rs:18-21, 90, 96 | Coincide exactamente |
| Layout frame cifrado `[ct_len][crc32c(ct)][12B nonce][ct‖tag][prev][record]` | TRUE (layout) | src/wal.rs:32-34 | El layout es correcto pero la versión del encabezado es v5, no v4 |
| CRC/hash sobre ciphertext → `vanta-cli verify` sin clave | TRUE | src/wal.rs:36-38 | Documentado y soportado |
| Group commit: ventana 2 ms, lote 64 | TRUE | src/config.rs:219-221 | `max_wait_ms: 2`, `max_batch_records: 64`, enabled por defecto |
| Throughput con fsync >500 ops/s; single-op <3 ms | UNVERIFIED | docs/user/operations/BENCHMARKS.md:79-98 | Benchmarks publican 152-168 ops/s de ingesta con fsync; bench `wal_throughput` existe pero sin cifras publicadas |
| ARIES verificado en `tests/wal_resilience.rs` | PARTIAL | tests/storage/wal_resilience.rs:1-9; src/storage/engine/init.rs:628, 798-953 | El test existe (otra ruta); hay replay redo y undo de txns no comprometidas, pero el código no se llama ARIES ni implementa su modelo completo |
| Snapshots COW + manifiesto SHA-256 + `recorded_at_ms` + S3/GCS | FALSE | src/backend.rs:244-253; src/cli_handlers/backup.rs:27-32; vanta-memory/src/core/record/lifecycle.rs:64 | Snapshot nativo solo en RocksDB; MANIFEST de backup usa CRC32C; `recorded_at_ms` solo en Provenance de vanta-memory; sin S3/GCS |
| mmap alineado 64B | TRUE | src/lsm.rs:17-20; src/node/disk.rs:9; src/storage/vfile.rs:1260 | `STORAGE_ALIGNMENT` = 64 |

Top: "single-file container" y "WAL v4" son los fallos de fondo; la cadena criptográfica y el group commit sí coinciden.

**Recuperación**

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| Híbrido cuádruple Dense+BM25+SPLADE+GraphRAG | PARTIAL | src/text_index.rs:37-39; src/graphrag/pipeline.rs:68 | HNSW y BM25 existen; SPLADE no existe (0 matches en el repo) |
| 384d/768d | TRUE | src/llm.rs:650-653 | e5-small 384d; EmbeddingGemma 768d |
| `ef_search` adaptativo | TRUE | src/cost_estimator.rs:30-37 | TEC-11, tres regímenes por selectividad |
| `InFilter` / bitmask | TRUE (estrategia) | src/cost_estimator.rs:126, 249 | Estrategia de filtro por selectividad; no es un bitmask de índice per se |
| BM25 Okapi nativo en `text_index.rs` | TRUE | src/text_index.rs:36-39 | k1=1.2, b=0.75 |
| Operadores booleanos exactos AND/OR/NOT en texto | PARTIAL | src/text_index.rs:433-439, 620-683; src/parser/grammar.rs:263 | El índice textual soporta términos + frases; AND existe en la gramática IQL de WHERE, OR/NOT no como operadores del índice |
| GraphRAG 2-hop, `max_degree_per_node = 128` | TRUE | src/graphrag/pipeline.rs:68; src/graphrag/expand.rs:13 | Defaults exactos |
| Etiquetas RELATES_TO/CAUSED_BY/DERIVED_FROM | PARTIAL | src/sdk/api/graph.rs:27 | `derived_from` existe; las otras no aparecen |
| RRF `k = 60` | TRUE | src/search_profile.rs:20 | `RRF_K = 60.0` |
| RRF con normalización Min-Max [0,1] | FALSE | src/sdk/search/fusion.rs:112-145; src/planner.rs:556-564 | RRF es puro por rangos (con pesos); Min-Max vive solo dentro de MMR (mmr.rs:86-100) |
| Puntuación RRF × `trust_score` | FALSE | grep sin resultados en src/ y vanta-memory/ | No hay `trust_score` en el pipeline de recuperación |
| Cross-encoder reranking | FALSE | src/sdk/search/mmr.rs; src/index/scann.rs:296 | Solo MMR y reordenamiento exacto de SCANN; no hay cross-encoder |
| `AS OF` en `planner.rs`, O(1) por nodo | PARTIAL | src/executor.rs:447-451, 1246-1257 | Se aplica como filtro de valid-time en el executor, no descenso al índice; el chequeo por nodo es O(1) |

Top: SPLADE y cross-encoder no existen; la "normalización Min-Max del RRF" es en realidad del MMR.

**Selección**

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| FastGate en `sdk/api/memory.rs` + `utils/duplicate_prevention.rs` | TRUE | src/sdk/api/memory.rs:1323-1503; src/utils/duplicate_prevention.rs:341-383 | Gate pre-LLM real |
| Latencia <0.1 ms, promedio 0.08 ms | UNVERIFIED | docs/dev/avance/activo/vanta-memory.md:358; docs/dev/strategy/OEM_ONE_PAGER.md:64 | <0.1 ms es objetivo declarado; 0.08 ms no consta en código, docs ni benches |
| Filtro Bloom con XxHash64 | TRUE | src/utils/duplicate_prevention.rs:11, 13-18 | Bloom de 100k bits, 3 sales |
| Bandas ≥0.92 / 0.78-0.92 / <0.78 | TRUE | src/utils/duplicate_prevention.rs:356-369 | Además jaccard ≥0.85 dispara NoopReinforce |
| Refuerzo Ebbinghaus +0.05 en NOOP | FALSE | vanta-memory/src/core/record/lifecycle.rs:72-75 | El acceso hace `bump_heat(+n)` (entero), no +0.05 de estabilidad |
| `MergePolicy::Supersede` | TRUE | src/sdk/merge.rs:45-50 | Existe y marca `superseded_by` |
| MMR en `src/sdk/search/mmr.rs` | TRUE | src/sdk/search/mmr.rs:1-134 | Implementado en core |
| `DEFAULT_FETCH_MULTIPLIER = 5`, `MAX_MMR_CANDIDATES = 16384` | TRUE | src/sdk/search/mmr.rs:19, 23 | Exactos |
| λ = 0.7 por defecto | FALSE | src/sdk/serialization/vector_types.rs:77-94 | Default 0.5; 0.7 solo aparece en un test (línea 362) |
| Min-Max de relevancia antes de λ | TRUE | src/sdk/search/mmr.rs:86-100 | Solo dentro de MMR |
| Token budget | TRUE | vanta-memory/src/context_engine/engine.rs:98-226 | Corte por presupuesto con estimador |
| Border Reordering (lost-in-the-middle) | FALSE | grep sin resultados | No hay implementación de reordenamiento perimetral |

Top: λ=0.7 y el refuerzo +0.05 no existen; FastGate y MMR sí, con otros números.

**Evolución**

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| Dreaming MEM-61 en `vanta-memory/src/core/dream/mod.rs` | TRUE | vanta-memory/src/core/dream/mod.rs:1-30 | Módulo único `mod.rs` |
| Worker por idle ≥ `idle_threshold_ms` | TRUE | dream/mod.rs:3, 133 | Default 600 000 ms (10 min) |
| Namespace `dream/<session>/<run_id>`, run_id 16 hex UUIDv7 truncado | TRUE | dream/mod.rs:19-20, 537-542 | Exacto |
| Trait `Dreamer` y degradación determinista sin LLM | TRUE | dream/mod.rs:22-28, 279 | Dedup por hash, contradicciones, fechas relativas |
| `plan_promotion()` dry-run y `promote_dream_run()` | TRUE | dream/mod.rs:28, 755, 936 | El tool MCP usa dry_run por defecto |
| `mark_contradiction` + SCD2 (`invalid_at_ms = now`, `superseded_by`) | PARTIAL | lifecycle.rs:96-118 | `mark_contradiction` solo fija `superseded_by`; no fija `invalid_at_ms` |
| Ebbinghaus `R(t)=e^{-t/(S(1+0.1·access_count))}` | FALSE | lifecycle.rs:82-86, 125-155 | Decay real = `heat >>= 1`; la curva de retención es `2^(-edad/half_life)` por tipo (episódico 7d) |
| Acceso incrementa estabilidad S (+0.05) | FALSE | lifecycle.rs:72-75 | Incrementa `heat` en 1 (saturante) |
| Poda si R<0.15, sin enlaces entrantes, >30 días | FALSE | lifecycle.rs:50, 121-123 | Poda = `heat <= 1`; sin criterio de enlaces ni 30 días |
| Abstracción procedimental L3 a >50 ocurrencias | UNVERIFIED | vantadb-mcp/src/handlers/tools.rs:4721 | El único ">50" es un aviso de episodios L1 sin consolidar, no un umbral de playbooks |

Top: la narrativa Ebbinghaus (fórmula, +0.05, poda) no corresponde al código; Dreaming sí está bien descrito.

**Gobernanza**

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| `MemoryGovernor` en `src/memory_governor.rs` | TRUE | src/memory_governor.rs:52-100 | Existe |
| `target_ratio` 0.75, low = 90% target, high = target | TRUE | src/memory_governor.rs:76, 86-87 | Valores exactos |
| Hilo de desalojo en segundo plano | PARTIAL | src/memory_governor.rs:146-182 | El governor expone `should_evict`/`try_start_eviction`; el hilo lo aporta el llamador, no este módulo |
| Guardia OLD-21 en `executor.rs` sobre `estimated_bytes` | TRUE | src/executor.rs:889-894, 2734; src/cost_estimator.rs:98-103 | Admisión por coste COMP-028 |
| `forget()` Soft/Hard/Certified | TRUE | vantadb-node/src/lib.rs:540-557; tests/certified_delete.rs:603 | Enum `ForgetMode` real |
| `PurgeCertificate` con `merkle_root_before`/`after` | PARTIAL | src/attestation.rs:104-128 | El certificado existe pero sus campos son namespace/key/node_id/surfaces/chain/integrity.sha256; no hay raíces Merkle |
| `audit.jsonl` con Merkle SHA-256 (Art. 12) | TRUE | src/audit.rs:463 | Cadena Merkle verificable |
| `ConfidenceRecord` (source/source_model/trust_score, Art. 50) | FALSE | grep sin resultados | No existe el tipo |
| Aislamiento de namespace como predicado de partición | PARTIAL | src/text_index.rs:869, 946-950; src/backend.rs:53 | Postings e índices van prefijados por namespace; no es literalmente una inyección del planificador |

Top: MemoryGovernor y OLD-21 son ciertos; PurgeCertificate no tiene pruebas Merkle y ConfidenceRecord no existe.

**Seguridad**

| Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|
| AES-256-GCM + HKDF-SHA256 + KEK/DEK registry | TRUE | src/crypto.rs:8, 42, 767-785; src/crypto/registry.rs:78-80 | ADR-0057 real |
| Clave maestra desde Env/File/Command | TRUE | src/crypto.rs:226-241 | `KeySource::{Environment, File, Command}` |
| WAL cifrado v4 | FALSE | src/wal.rs:65, 72 | v5 (v4 legacy nunca escrito, rechazado al abrir) |
| VantaFile cifrado v3 | FALSE | src/storage/vfile.rs:98-105 | v4 es el vigente; v3 legacy nunca publicado, rechazado |
| Imagen HNSW v9 | TRUE (solo cifrada) | src/index/graph/types.rs:27-44 | Plano v8; cifrado v9 |
| `kv_crypto.rs` | TRUE | src/backends/kv_crypto.rs:1 | Existe en `backends/` |
| Zeroize obligatorio | TRUE | src/storage/vfile.rs:19; src/crypto.rs | Trait usado en claves y buffers |
| `TrustGate` verificado en `memg10_trust_gate.rs` | PARTIAL | vanta-memory/tests/memg10_trust_gate.rs:1-12; auto_recall.rs:124-190 | El test existe y hay `TrustClass`/`InjectionPolicy`, pero no existe ningún tipo `TrustGate`; la cuarentena real es `AdmissionPolicy` (src/admission.rs:184-189, 246) |
| Política `trust_score < 0.40`, prohíbe tools y promoción L2/L3 | FALSE | auto_recall.rs (sin 0.40 ni trust_score) | La política es por prefijos de namespace allow/tainted + opt-in `include_tainted` |
| Contramedidas MINJA/AgentPoison/MemoryGraft | PARTIAL | auto_recall.rs:120-121; sdk/api/graph.rs:27; dream/mod.rs:28 | Tainted no se inyecta por defecto, hay dry-run de promoción y `derived_from`; no hay verificación de firmas ni disparadores procedimentales |
| Cuarentena nativa | TRUE (vía AdmissionPolicy) | src/admission.rs:4-11, 184-189 | Escritura persistida en cuarentena, no descartada |

Top: "TrustGate" no existe como tal y el umbral 0.40 es inventado; las versiones cifradas citadas (WAL v4, VFILE v3) están desactualizadas frente a v5/v4.

### B.4 Track PI (MGR-22/23/24) y guía de benchmarks

**PI-1 / MGR-22 — Repo-map e indexación incremental**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| Chunker AST Tree-sitter para Rust/TS/JS/Python | FALSE | `vantadb-mcp/src/code_index.rs:19-22,489` | "v0: line-based Rust declaration scanner"; no tree-sitter dependency (0 matches in Cargo.toml). Multi-language support exists but heuristic (extract_symbols_python/typescript, :524,:634) |
| file-per-node, claves deterministas, FNV-1a, aristas `defines` | TRUE | code_index.rs:12-17,193-235,293-302,426-433 | Implemented (`file:{rel}` / `sym:{rel}#{kind}:{name}`) |
| Reconciliación: `remove_edge` antes de borrar el símbolo | TRUE | code_index.rs:225-235 | Exactly as described |
| Skip por `mtime` / content-hash | PARTIAL | code_index.rs:194-203 | Content hash only; no mtime |
| `memory_node_id` como id determinista | TRUE | `src/sdk/api/memory.rs:349,805`; `docs/dev/research/mgr-22-repo-map.md:31,56` | Node id derived from `(namespace,key)` in the SDK |
| `carry_graph_state` (MEMG-03) | TRUE | `src/sdk/api/memory.rs:263,1624` | Exists in the SDK, not in code_index.rs |
| Latencia grafo `< 1 ms`; verificación de repo `< 50 ms` | NOT FOUND | `docs/user/operations/BENCHMARKS.md:3741` | No such measurement; GraphRAG p50 1.418 ms (hops=2), 0.866 ms (hops=0) |
| Herramientas MCP `code_index`, `code_search`, `code_callers`, `code_callees`, `code_impact` | TRUE | code_index.rs:67-89; `vantadb-mcp/src/code.rs:42,61,79,97,115` | Also `code_explore`, `code_node`, `code_status`, `code_files` |
| `handlers/tools.rs`; `src/edge_index.rs` | TRUE | `vantadb-mcp/src/handlers/tools.rs`; `src/edge_index.rs` | Both exist |
| `tests/code_index_test.rs` | PARTIAL | Test-Path → False; `vantadb-mcp/tests/code_index_tests.rs` exists | Wrong path; tests exist under the MCP crate |

**PI-2 / MGR-23 — ADRs automáticas y convenciones**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| Ciclo `adr_propose`/`adr_approve` con aprobación humana en `approval.rs` | FALSE | `vanta-memory/src/core/record/approval.rs:1-9` | File is MEM-68 capture-approval queue (Cursor pattern) for L1 extracted memories; no ADR lifecycle |
| Símbolos `adr_propose` / `adr_approve` en código | NOT FOUND | `docs/dev/Backlog.md:321` | Only the backlog spec mentions them |
| `MergePolicy::Supersede`, `superseded_by`, `supersedes_edge` | PARTIAL | `src/sdk/merge.rs:45-50`; `src/sdk/types/record.rs:368`; `vhs/demo-transcript.txt:51` | Generic memory supersession (ADR-028) exists; no ADR-specific flow |
| `quarantined_reason: "unreviewed_proposal"` + `ConfidenceClass::Derived` | PARTIAL | `vantadb-mcp/src/handlers/tools.rs:4464`; grep 0 matches for `unreviewed_proposal`/`quarantined_reason` | Derived class exists; the quarantine reason string does not |
| `docs/dev/architecture/adr/` con ADR-0000 a ADR-0059 | PARTIAL | Directory listing | 70 files: ADR-0000 through ADR-0067 (+ README, DECISIONS-NOT-TAKEN) |
| Directivas en `ProceduralStore` L3; `vanta-memory/src/core/skill/` | PARTIAL | `vanta-memory/src/core/skill/mod.rs`; grep 0 matches for `ProceduralStore` | Skill module exists; no `ProceduralStore` type |
| ADR-0046 consolida ADR-0028 y MGR-10 | PARTIAL | ADR-0046-schema-v2-migracion-unica.md:13,34,387-414 | Consolidates MGR-10/12/13; ADR-0028 is cited, not superseded |

**PI-3 / MGR-24 — Trazabilidad bug→fix**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `src/graph.rs` & `src/edge_index.rs` soportan aristas `caused_by` y root-cause | FALSE | `src/skills.rs:483-588` | `caused_by`/`resolved_by` are created in `record_bugfix` in skills.rs; graph.rs/edge_index.rs contain no `caused_by` |
| `ErrorNode`, `CommitNode`, `TestNode`, `verifies_fix` | NOT FOUND | grep: only `TestNode` as an IQL example string (`skills/vantadb-mcp/SKILL.md:219`) | Actual model: symptom/root_cause/fix nodes + `caused_by`/`resolved_by` edges |
| `memory_dream()` + analizador de post-mortems en `reflection/` | PARTIAL | tools.rs:409; `vanta-memory/src/core/reflection/mod.rs:1-35` | `memory_dream` exists; reflection is MEMG-21 episodic-reflection pass, not post-mortem bug consolidation |
| `negative_patterns` / `ProceduralStore` | NOT FOUND | grep 0 matches | Not implemented |
| Consulta pre-flight `retrieve_negative_patterns(subsystem=...)` | NOT FOUND | grep 0 matches | `bugfix_query` exists instead (`skills/vantadb-mcp/SKILL.md:132`) |
| `docs/dev/reviews/2026-10-20-release-v0.9.0-postmortem.md` | TRUE | Test-Path → True | Exists |

**Guía de Benchmarks 2026**

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| LongMemEval-S: 500 preguntas, gate `recall_all@5 >= 0.85` | TRUE | `evals/calibration.py:50,264`; `evals/eval_longmemeval.py:6` | Certificado en 0.8872 (hybrid_rrf), BENCHMARKS.md:1563 |
| e5-small 384d, "~118 MB" | FALSE | `embeddings/manifest.json:98-99`; `embeddings/README.md:32` | 384d correct; 448 MB ONNX (471 MB HF) |
| `google/embeddinggemma-300m` (EmbeddingGemma 2, Matryoshka 768→256d) | PARTIAL | `embeddings/download.py:66`; manifest.json:144-150 | Name is accepted as an alias, but the canonical repo is `onnx-community/embeddinggemma-2-ONNX`, dim 768, 1034 MB ONNX; no 768→256 Matryoshka documented |
| LoCoMo: juez LLM calibrado aplicado con ground truth | FALSE | BENCHMARKS.md:1520,3325; `evals/eval_locomo.py` (no judge) | QA-level GPT-4o judge deliberately NOT used; VantaDB LoCoMo cells are `NOT MEASURED` |
| FastGate pre-LLM `< 0.1 ms` | NOT FOUND | `docs/dev/plans/archive/2026-11-03-master-execution-plan.md:89` | Only a plan target; no measurement in BENCHMARKS.md |
| Retrieval híbrido `< 2 ms` p99 sobre 100k | FALSE | BENCHMARKS.md:441,447,1295,1350,515 | Measured hybrid p99 2030.11 ms (10k×1536d); best re-measured 12.49–15.45 ms; canonical vector-only p99 1.4446 ms at 100k GloVe-100d |
| Tabla comparativa: VantaDB `< 2 ms` p99; Mem0 550–1200; Zep 400–900; Letta 600–1500; sqlite-vec `< 1 ms`; LanceDB `< 3 ms` | FALSE / NOT FOUND | README.md:312; BENCHMARKS.md:280,1763 | VantaDB retrieval claim contradicted (above); Zep/Letta not run; Mem0 550 ms is write p50; LanceDB measured p50 3.657 / p99 5.838 ms |
| Bitemporalidad `valid_time` vs `transaction_time` | PARTIAL | `src/schema.rs:12` | Model uses `valid_at`/`invalid_at` (+ created/updated); no `valid_time`/`transaction_time` symbols |

**Top inconsistencies**
1. MGR-23 is presented as `[REAL v0.9.0 / v1.0]`, but `adr_propose`/`adr_approve` and `ProceduralStore` have zero code; `approval.rs` is an unrelated L1 capture-approval gate.
2. PI-1 claims a Tree-sitter AST chunker; `code_index.rs` explicitly declares itself a line-based scanner (FIND-299 ceiling).
3. MGR-24's graph model (`ErrorNode`/`CommitNode`/`TestNode`/`verifies_fix`, `negative_patterns`) does not exist; the real implementation is `BugFixPattern` + `caused_by`/`resolved_by` in `src/skills.rs`.
4. Benchmark guide's `< 2 ms` p99 hybrid retrieval is contradicted by measured 2030.11 ms (and 12.49–15.45 ms best case).
5. Embedding facts drift from the repo: e5-small is 448 MB ONNX (not ~118 MB); EmbeddingGemma's canonical repo is `onnx-community/embeddinggemma-2-ONNX` (the `google/embeddinggemma-300m` name is only an alias); LoCoMo judge is claimed as applied while the repo marks it NOT MEASURED.

### B.5 Research 2026

**Concurrency Testing — loom Evaluation (2026-08-30)** — "no loom" decision stands; suite, crates and chaos tests verified, two stale details.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `test_wal_multishard_concurrent_appends` exists | FALSE | tests/concurrency_parity.rs (only :34, :93, :138, :209) | test not present anywhere in repo |
| `tests/concurrency_parity.rs` = 304 lines | PARTIAL | 266 lines today | drifted |
| `lru = "0.16"` | FALSE | Cargo.toml:876 | workspace pins `lru = "0.18"` |

**dhat 0.3.3 Evaluation (2026-08-30)** — consistent: dhat absent from Cargo.toml/lock, memory tests + benches/memory_budget.rs exist, allocator wiring matches (src/bin/vanta-cli.rs:13-22, vantadb-server/src/main.rs:6-18).

**Product-definition gap (2026-09-24)** — repo claims verified except its version frame.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| Definition/changelog at 0.7.0 | FALSE today | Cargo.toml:850 | workspace is 0.10.0 |
| `VANTADB_BACKEND` only rocksdb/memory | TRUE | src/config.rs:1686-1692 | |
| `/api/v2/query` alive | TRUE | src/server/router.rs:180 | |
| `scripts/validate-docs-coverage.ps1` exists | TRUE | scripts/ | |

**Manual Estratégico validation (2026-09-14)** — external business research; only checkable technical correction matches: 24.5% GloVe recall appears in BENCHMARKS.md:300 (24.50%). No code claims.

**MGR-19 Benchmarks baseline (2026-09-25)** — bench files exist; its canonical numbers were superseded.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| canonical_p99 = synthetic 1536d seed-42; p99 4.9987 ms | PARTIAL | BENCHMARKS.md:515 | since 2026-10-29 GloVe-100d real: insert 176.3 s, p99 1.4446 ms, recall@10 0.9046 |
| `benches/canonical_p99.rs`, `evals/memory_bench.py`, `benchmarks/vantadb_local_bench.py` exist | TRUE | glob | |

**MGR-23/24 Project memory spec (2026-10-05)** — spec-only, fine; two concrete anchors stale.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| 56 ADRs in docs/dev/architecture/adr/ | FALSE | 70 ADR `*.md` today | count grew |
| `dream_promote` = read-only preview `{preview_count, mutated:false}` | PARTIAL | `vantadb-mcp/src/dreams.rs:115,280` | apply path exists: `readOnlyHint:false`, `mutated` from real writes |

**Plan de Acción Research (2026-08-26)** — consolidated audit; several "pending" items shipped since.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `WAL_FORMAT_VERSION=1`, no Prepare | FALSE today | src/wal.rs:26 (v3), :253 | `WalRecord::Prepare` shipped (RES-01) |
| `crash_kill_recovery.rs` / `chaos_failpoints.rs` missing | TRUE | absent under tests/ | |
| Python `VantaDB` lacks `__enter__`/`__exit__` | FALSE today | `vantadb-python/src/lib.rs:2799,2810` | implemented |
| `DEFAULT_RSS_THRESHOLD=0.80` | TRUE | src/config.rs:26 | |
| `DEFAULT_PERIODIC_THRESHOLD=1` at wal.rs:340 | PARTIAL | src/wal.rs:1128 | value holds, line drifted |
| bincode 0 matches | TRUE | Cargo.lock | |
| `src/physical_plan.rs` eliminated | TRUE | absent | |

**MGR-04 Policy engine (2026-10-05)** — implemented slice verified; anchors moved, FIND-301 still open.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| TrustClass/InjectionPolicy trust gate implemented | TRUE | auto_recall.rs:126,136,195 | |
| middleware.rs:194-197 `DELETE -> Write` | PARTIAL | src/server/middleware.rs:243-251 | same semantics, moved |
| `NamespaceDelete` absent | TRUE | src/rbac.rs:7-24 | FIND-301 open |
| Proxy/MCP tainted knobs at config.rs:109-116 / 119-128,195-207 | PARTIAL | vanta-proxy/src/config.rs:113,116; vantadb-mcp/src/config.rs:161-165,244-251 | fields exist, lines moved |
| rbac_namespace / memg10_trust_gate tests | TRUE | tests/rbac_namespace.rs; vanta-memory/tests/memg10_trust_gate.rs | |

**MGR-22 Repo-map (2026-10-05)** — slice v0 delivered as claimed.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `code_index`/`code_watch` = 0 hits (2026-10-05) | PARTIAL | `vantadb-mcp/src/code_index.rs` exists | `code_index` shipped; `code_watch` still absent |
| 8 `code_*` tools; `code_files` stub | TRUE | `vantadb-mcp/src/code.rs:42-165,327` | |

**STRAT-05 Object storage (2026-10-06)** — decision content matches; line anchors drift.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| `BackendKind` at backend.rs:105-132 | PARTIAL | src/backend.rs:135-142 | same 3 variants, moved |
| snapshot APIs at engine/mod.rs:647,697,795 | PARTIAL | src/storage/engine/mod.rs:1625,1800 | moved |
| ADR-0056 exists | TRUE | docs/dev/architecture/adr/ADR-0056-object-storage-path.md | |
| `wal_archiver.rs` no longer exists | TRUE | absent | |

**MEMG-18 Multimodalidad (2026-10-06)** — spec holds; all record/types/ingestor anchors pre-date schema v2.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| record.rs:178 / :252 / :562 | PARTIAL | src/sdk/types/record.rs:201,341,722 | symbols exist, anchors stale |
| types.rs:150 `MemoryMetadata` | PARTIAL | src/sdk/types.rs:510 | moved |
| ingestors.rs:125 `default_ingestors` | PARTIAL | src/wiki/ingestors.rs:599 | moved |
| abstractions/types.rs:25 `MemoryType` | PARTIAL | vanta-memory/.../types.rs:34 | moved |

**MEMG-19 Prospectiva (2026-10-06)** — spec holds; temporal/type anchors stale.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| record.rs:287-297 valid_at/invalid_at | PARTIAL | src/sdk/types/record.rs:376-386 | moved |
| record.rs:402-406 `as_of_ms` | PARTIAL | :556-560 | moved |
| abstractions/types.rs:31,35,37 | PARTIAL | :40,44,46 | moved |
| mmd / task_checkpoint / scheduler / timer_scanner files | TRUE | all exist | |

**STRAT-06 Licencias/ACV (2026-10-06)** — external research; internal anchors mostly hold.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| Core Apache-2.0 | TRUE | LICENSE | |
| open-core licensing rule | TRUE | .opencode/rules/open-core-licensing.md | |
| FUNDING.yml de VantaDB | NOT FOUND | no project FUNDING.yml | only in .opencode/node_modules |

**MEMG-14 Marco 2.0 (2026-10-05)** — core claims verified.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| Bitemporalidad implemented (valid_at/invalid_at + AS OF) | TRUE | record.rs:381-386,560 | |
| ADR-0054 scheduler host | TRUE | ADR file exists | |
| README.md:37,229 anchor | PARTIAL | README.md:37 | line 37 is a div — drift |

**MGR-10 Bitemporalidad (2026-09-28)** — design doc whose gap section is now obsolete.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| "VantaDB no tiene valid-time" (0 hits) | FALSE today | record.rs:381-386,560 | SCH-02/03 shipped |
| `CURRENT_SCHEMA_VERSION=1` | FALSE today | src/schema.rs:17 | now 2 |
| `EXPORT_SCHEMA_VERSION=1` | FALSE today | src/sdk/serialization/mod.rs:87 | now 2 |
| version_history / supersede infra | TRUE | src/sdk/version_history.rs | |

**MGR-13 Cuarentena (2026-09-28)** — design doc; its declared gaps are now implemented.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| "No existe cuarentena de contenido" | FALSE today | record.rs:403 `quarantined_at_ms`; tests/quarantine_containment.rs | SCH-05 shipped |
| `dream_promote` = preview stub, `mutated:false` | FALSE today | `vanta-memory/.../dream/mod.rs:936`; `vantadb-mcp/src/dreams.rs:115,280` | real apply path exists |
| `MemoryRecord` = 13 fields | FALSE today | record.rs:341+ | v2 fields added |

**MGR-12 Confianza (2026-09-28)** — design doc; model fully shipped in schema v2.

| Claim | Verdict | Evidence | Reality |
|---|---|---|---|
| MemoryRecord without confidence/last_validated | FALSE today | record.rs:389 | SCH-02/04 shipped |
| `CURRENT_SCHEMA_VERSION` 1→2 pending | FALSE today | schema.rs:17 | now 2 |
| `StaleContext` at executor.rs:33 | PARTIAL | src/executor.rs:83 | moved |
| `confidence_score` at unified.rs:41-42 | TRUE | src/node/unified.rs:42 | |

**Human-Facing DB UI (Vanta Studio) index (2026-08-18)** — index page; its data-model note is stale: `VantaMemoryRecord` no longer exists in Rust (0 hits; now `MemoryRecord`), though `.vdbdump` and the Tauri v2 stack are still present.

Skipped (index pages, no code claims): 2026-08-10-agent-engineering, validacion, archive.

### B.6 Reviews 2026 (45 páginas)

45 review pages read (23 in reviews-1.md, 22 in reviews-2.md); 45 have a vigencia toggle (2026-10-22 HEAD verification).

| Finding / Review | Claim (self-declared vigencia) | Verdict | Evidence |
|---|---|---|---|
| P1 desktop L0→L1 · 2026-08-22-auditoria-integracion-final + research-desktop-prod | "Embedded Tauri host runs no scheduler/worker L0→L1; only vantadb-server wires it" | STALE | No `desktop/` or `feature-freez/` left: `git ls-files '^(desktop\|feature-freez)/'` = 0, `**/src-tauri` = 0. Only live wiring: `vantadb-server/src/scheduler.rs:104` |
| H2 residual · 2026-08-22-auditoria-integracion-final | "JSON (non-streaming) tool_call returned verbatim, never executed" | STILL PRESENT | `vanta-proxy/src/server.rs:781` `if !parts.status.is_success() \|\| !is_sse { return … }` |
| unwrap_or("") MCP · audit-full-2026-07-18 | "Silences malformed tool calls in MCP" | STILL PRESENT | `vantadb-mcp/src/context.rs:88`, `server.rs:137`, `code_index.rs:548` (35 hits total) |
| ERR-035 · errors-found | "Vector-store read lock held through whole HNSW search; inserts wait on write" | STILL PRESENT | `src/physical_plan/vector.rs:219-220` (`l0.read()` + search_nearest); `src/storage/engine/insert.rs:519` (`vstore0()` = write guard) |
| clippy excludes · audit-full-20260808-002617 | "CI clippy gate excludes mcp/wasm/server" | STILL PRESENT | `.github/workflows/ci-rust.yml:964-965,1015-1016,1388-1390` |
| Miri PyO3 · audit-full-2026-08-04T174544 | "Miri job does not cover the Python/PyO3 boundary" | STILL PRESENT | `.github/workflows/ci-rust.yml:1775` (`-p vantadb`), `:1802` (`-p vanta-memory`); no vantadb-python job |
| clippy --all-features · audit-full-20260825-031011 | "ort 2.0.0-rc.14 breaks --all-features (src/llm.rs:424,490,502,511)" | FIXED | `Cargo.toml:94` pins `=2.0.0-rc.15`; Cargo.lock:3289 rc.15; `src/llm.rs:29` `ORT_ENV` and `:1084` `Session::builder(env)` |
| remove_edge Python · research-bindings-synthesis | "remove_edge absent from Python SDK" | STILL PRESENT | 0 hits in `vantadb-python/src`; `docs/api/BINDINGS_NAMESPACES.md:188` "not exposed in Python" |
| native dep TS · research-vantadb-ts | "npm pkg vantadb does not depend on vantadb-node; publish strips it" | FIXED | `vantadb-ts/package.json:65`; `release-npm-wasm.yml:246-271` strips `file:` then restores optionalDependency (FIND-550) |
| 27 broken links · task-files-verification + auditoria-documentacion | "docs/index.md links to purged task files; gate red" | FIXED | `node scripts/docs/check-links.mjs` → broken markdown links 0 (budget 0), EXIT=0; only 1 budgeted wikilink in snapshot-2026-08-03 |

| Review | Problem | Evidence |
|---|---|---|
| audit-full-2026-07-18 | Body still says "Re-Audit 2026-07-21 … ⚠️ AÚN VÁLIDO — ~14/25 hallazgos persisten" and FAIL blockers; no closure banner in the document itself | reviews-1.md:711 (vs its own vigencia: most now closed) |
| stabilization-report | Body declares "Zero-Bug Status: 0 remaining", "main: sealed", tag v0.3.0-stable; archived header, no supersession note | reviews-2.md:11053-11075; tags today reach v0.9.0; P1-2 SEC-MMAP-UB still open per vigencia |
| errors-found | Header archived but body says "Estado: ⚠️ EN CURSO" and severity counts don't match the 51 IDs listed | reviews-1.md:10229, 11472-11541 |
| mcp-research-20260825 | Header says "Estado: active" (inverse problem) and §6/§8 read as open P0 gaps; all P0-A..P0-C are now closed | reviews-1.md:12644; its vigencia says only the benchmark remains |
| review-certify-2026-08-05-2025 | Body concludes "listo para publicar" (9.4/10 PASS) with no closure; TS npm-audit gate and deny/audit drift remain open | reviews-2.md:6700; its vigencia §4 |
| audit-full-2025-07-27 | Presents 11 CRITICAL + 15 HIGH as live data-loss/build risks; no closure banner despite all CRIT/ALTO being closed today | reviews-1.md:1776-1853; its vigencia §3 |
| review.md | 2026-07-21 evaluation (7.8/10) with roadmap written as current guidance; much is superseded | reviews-2.md:10807-10991 |

| Stale path / claim | Today | Evidence |
|---|---|---|
| `desktop/…` and `feature-freez/desktop/src-tauri/…` (10+ pages) | Directory does not exist at all | `git ls-files` = 0 for both; no `**/src-tauri/tauri.conf.json` |
| `web/` claims (Next.js build, npm audit, code-playground.tsx, ci-web-11) | `web/` extracted out of this repo | No `web/` in repo root; vigencia notes commit 82317140 → ness-e/Vantadb-web |
| "workspace 0.5.0 / vantadb-py v0.5.0" | Workspace is 0.10.0 (latest tag v0.9.0) | `Cargo.toml:850`; `git tag` ends at v0.9.0 |
| `src/cli_server.rs` god-file ~4k lines (:1302, :215-260) | 14-line re-export shim; server lives in src/server/ | `src/cli_server.rs:1-14` |
| `vantadb-mcp/src/lib.rs` ~1245 lines, monolith | lib.rs = 77 lines, 25 modules | `vantadb-mcp/src/lib.rs` (77 lines) |
| "providers all 0.5.0", "integrations pin vantadb-py>=0.5.0,<0.6.0" | providers 0.10.0; integration pin >=0.6.1,<0.11.0 | `providers/openai/Cargo.toml:3`; `integrations/langchain/pyproject.toml:26` |
| `release-npm-61.yml` (e.g. ":307 deletes dep"), `ci-rust-10.yml` | Workflows renamed/split | `.github/workflows/release-npm-wasm.yml`, `release-npm-node.yml`, `ci-rust.yml` |
| `docs/progreso/README.md` as live registry | Deleted; canonical tree is docs/dev/avance/ | Vigencia cites commit cd22b55a; `docs/dev/avance/README.md` |
| "WAL v4", "single-file .vanta", "<2ms hybrid" | Not claimed anywhere in the 45 pages (grep = 0); nothing to flag on those | — |

### B.7 Espacio archivado «VantaDB Docs (1)»

1) **Inventory**: 22 pages (Plantilla, Problema, Propuesta, Alcance, Límites, Usuario principal, Casos de uso, Panorama, CDA, Núcleo Funcional, Criterios de Aceptación, Cuándo no es la solución, Contrato Operativo, Módulos, Modelo de Datos, Arquitectura de Memoria, DX, Durabilidad, ADRs, Posicionamiento, Propuesta de Valor, Preguntas sin sección) — only 3 carry real content (Plantilla guide, Problema essay, Propuesta + ~4,500 appended research lines); the other 19 are empty or question templates.

2) **Inconsistencies that matter today**

| Page | Claim | Verdict | Evidence (file:line) | Reality |
|---|---|---|---|---|
| Propuesta | "Implementado hoy (v0.5.0)" | FALSE | `Cargo.toml:849-850` | Workspace is **0.10.0**; tags v0.5.0→v0.9.0 exist, so v0.5.0 is five minors old |
| Plantilla | "~40.000 líneas de los 7 crates" | FALSE | src/ alone = 162,958 lines; repo = 321,822 .rs lines | Roughly 4-8× larger |
| Plantilla | "1.773 tests" | PARTIAL | 2,061 `#[test]` attrs in `src/` alone | Only a floor now; exact suite count differs |
| Módulos / ADRs | 7 crates | PARTIAL | `Cargo.toml:815-828` | 8 workspace members (`vantadb-ffi-core` added); Módulos table lists 7 |
| Propuesta | "VantaDB no es… proxy LLM" | PARTIAL | `Cargo.toml:827,842` | `vanta-proxy` is a workspace member (experimental, not in default-members) |
| Plantilla | `src/index/graph.rs` = HNSW | PARTIAL | `src/index/graph/types.rs:139` | Now a module dir `src/index/graph/`, not a file |
| Plantilla | `src/text_index.rs` = BM25; `src/graphrag/`; `src/storage/engine/txn.rs` | TRUE | all exist; graphrag has 6 files | Paths still valid |
| Plantilla | vanta-memory `l0_recorder.rs`/`l1_writer.rs`, proxy `sse_intercept.rs`, python/wasm/mcp `src/lib.rs` | TRUE | all glob-resolved | Paths still valid |
| Propuesta | RRF k=60 | TRUE | `src/search_profile.rs:20` | `RRF_K = 60.0` |
| Propuesta | Fjall default backend | TRUE | `src/backend.rs:138-140` | `BackendKind::Fjall` documented default |
| ADRs template | "WAL sharded" | TRUE | `src/config.rs:338,512` | `wal_shards`, default 4 |
| Propuesta | HNSW/IVF hybrid | TRUE | `src/index/ivf.rs`, `src/index/graph/` | Both index families present |
| Propuesta | L0 idempotente cursor `l0_cursor/<session>` | TRUE | `docs/api/VANTA_MEMORY.md:265`; vanta-memory l0_recorder | Still the mechanism |
| Propuesta | `MemoryState`/`Origin`/`Links` unified types don't exist | TRUE (still open) | no `enum MemoryState` anywhere; only `OriginCollisionTracker`, `src/utils/confidence_metrics.rs:49` | Debt remains unpaid |
| Propuesta | supersession durable ADR-028; `purge_expired`; RBAC allow-only | TRUE | `superseded_by` in `src/cli_handlers/export_md.rs:87`; `src/sdk/api/memory.rs:3571`; `src/rbac.rs:31` | All still present |
| Propuesta | dedup 2 fases / quality gate | TRUE (per docs) | `docs/dev/avance/historial/campanas/p27-memory-engine.md:19` (MEM-11); `apply_dedup_batch` in vanta-memory tests | Exists, naming dispersed as the doc itself admits |
| Propuesta | `pip install vantadb-py`, `vanta-cli` | TRUE | `vantadb-python/pyproject.toml` name; `Cargo.toml:368` | Names unchanged |
| Propuesta | "9 integraciones" | TRUE | `integrations/` has 9 dirs (crewai, dspy, haystack, langchain, letta, llamaindex, mem0, ollama, openai) | Matches |
| Propuesta | GraphRAG "-40/-60% tokens" | NOT VERIFIED | `docs/dev/strategy/GO_TO_MARKET.md:343,384`; `BLOG_SERIES_PLAN.md:186` | Marketing/blog phrasing ("declarado"), no measured evidence |
| Propuesta | "Get por clave exacta sub-milisegundo" | NOT VERIFIED | benchmarks exist only | Perf claim, not statically provable |
| Propuesta | "Crash-recovery validada con chaos testing" | TRUE | `chaos_integrity`, `crash_injection`, `crash_recovery` bench in Cargo.toml | Harnesses exist |
| Propuesta | `InMemoryEngine` | NOT FOUND | not in archive; not in code | Only `BackendKind::InMemory`, `src/backend.rs:142` |
| (none) | WAL version | NOT FOUND | `src/wal.rs:26` | Archive never states one; current `WAL_FORMAT_VERSION = 3` |

3) **Archive safety**: The space is marked `[ARCHIVED 2026-09-30]`, but the v0.5.0 status table and the benchmark/marketing numbers inside the Propuesta page read as current fact with no historical banner — a reader could easily take them as true today; the version and size/crate-count claims are the misleading ones.

---

## 13. Tercera tanda: investigación profunda (2026-12-09)

Siete subagentes respondieron las 5 preguntas del owner contra el código, leyendo el material completo de Notion en disco. Nota: la página «Roadmap & Release Engineering» del PDR ya no existe en Notion (la búsqueda por ID devuelve `object_not_found`).

### 13.1 Respuestas consolidadas

#### 1. ¿Están presentes las 6 áreas del ciclo de vida?

**Sí como capacidad: 5/6 presentes, 1 parcial, 0 ausentes.** Ninguna está completa respecto a lo que la documentación describe.

| Área | Veredicto | Mecanismos reales | Lo que falta |
|---|---|---|---|
| Persistencia | 🟢 Presente | WAL con hash-chain (`src/wal.rs:18-21`), group commit (`config.rs:219-221`), replay redo/undo (`storage/engine/init.rs:798-953`), snapshots/restore (`engine/mod.rs:1800`), vacuum/compact (`maintenance.rs:922,1258`), MVCC (`txn.rs:89`) | Replicación S3/GCS; contenedor único `.vanta` |
| Recuperación | 🟢 Presente | RRF k=60 (`search_profile.rs:20`), BM25 (`text_index.rs:36-39`), GraphRAG 2-hop (`graphrag/pipeline.rs:68`), filtro `as_of` (`executor.rs:501`), `ef_search` adaptativo (`cost_estimator.rs:30-37`), fallback a fuerza bruta (`auto_tune.rs:37`) | Cross-encoder; SPLADE; `score × trust` por defecto |
| Selección | 🟢 Presente | FastGate por bandas (`duplicate_prevention.rs:381`), MMR λ=0.5 (`vector_types.rs:75-94`), token budget (`context_engine/engine.rs:110`), Supersede (`merge.rs:45-50`) | Border Reordering; λ=0.7 |
| Evolución | 🟢 Presente | Dream worker/promote (`dream/mod.rs:936,1050`), retención half-life (`lifecycle.rs:196-207`), decay+poda programados (`services/scheduler.rs:217-259`), `mark_contradiction` (`lifecycle.rs:96-118`) | Estabilidad estilo Ebbinghaus; poda por enlaces/30 días |
| Gobernanza | 🟢 Presente | MemoryGovernor (`memory_governor.rs:52-100`), OLD-21 (`executor.rs:889-894`), ForgetMode+certificado (`attestation.rs:104`), Merkle audit (`audit.rs:463`), TTL/cuotas (`memory.rs:1016,3571`), RBAC (`rbac.rs:37`) | Certificado firmado o con raíces Merkle; `NamespaceDelete` (FIND-301); `ConfidenceRecord` |
| Seguridad | 🟡 Parcial | AES-256-GCM+HKDF+KEK/DEK (`crypto.rs:767-785`), Zeroize (`vfile.rs:19`), cuarentena (`memory.rs:3370-3472`), TrustClass (`auto_recall.rs:126-195`), tenant por namespace (`tests/rbac_namespace.rs:388`), `sanitize_text` (`sanitize.rs:42`) | El detector de inyección **no está cableado** (`sanitize.rs:101`); sin `TrustGate`/umbral 0.40; cifrado opcional |

#### 2. ¿Están presentes las 8 dimensiones?

**Sí como capacidad: 6/8 presentes, 2 parciales (Temporal e Identidad), 0 ausentes.** Pero el mapeo `L0→L3` documentado no coincide con el real: el código es L0 captura → L1 registros/dedup → L2 escenas → L3 persona, y las skills viven en un namespace aparte (`vanta-memory/src/lib.rs:38-39`).

| Dimensión | Veredicto | Código real | Lo que falta |
|---|---|---|---|
| D1 Trabajo | 🟢 | `ThreadStore` (`thread.rs:168`), `assemble` (`context_engine/engine.rs:110`), compresión 7→1 | Checkpoint/reanudación explícita, TTL por mensaje, watermark 75% |
| D2 Episódica | 🟢 | `L0Recorder` (`l0_recorder.rs:273`), `FastGateDecision` (`duplicate_prevention.rs:344`), Supersede, L1 records | Store episódico dedicado, `hit_count`, replay por episodio |
| D3 Semántica | 🟢 | Escenas L2, `GraphTraverser` (`graph.rs:18`), `GraphRagPipeline`, RRF k=60 + BM25 | `SemanticStore`; el grafo no entra en el recall híbrido |
| D4 Procedimental | 🟢 | `SkillStore` (`skills.rs:72`), `BugFixPattern` (`:41,486`), REST skills (`router.rs:255`), Dream | `Playbook`; pre/postcondiciones; L3 real no es procedimental |
| D5 Temporal | 🟡 | Ventana `[valid_at, invalid_at)` (`record.rs:376-386`), `AS OF` (`executor.rs:501`), `version_history.rs`, `migration.rs` | `recorded_at_ms` como campo, bitemporalidad en `Edge`, índice temporal |
| D6 Confianza | 🟢 | `confidence_class`/`derived_from`/descuento 0.9 (`record.rs:82,389,399`), Merkle audit (`audit.rs:464`), `PurgeCertificate` (`attestation.rs:104`) | `trust_score`, más de 2 clases, calibración, PROV-DM |
| D7 Identidad | 🟡 | `link_entities` Fellegi-Sunter (`linking.rs:559`), `PermissionChecker` (`checker.rs:78`), `LabelIntern` (`label.rs:7`) | **El linking solo se invoca desde tests**, no del pipeline; sin `EntityId`, `same_as` ni un-merge; `LabelIntern` interna etiquetas de arista |
| D8 Meta-Memoria | 🟢 | `adaptive_ef_search` (`cost_estimator.rs:37`), estimación de plan (`executor.rs:893`), `operational_metrics` (`admin.rs:154`), `explain_memory_search` (`search/explain.rs:12`) | `introspect()`/`coverage_score`; subcomando `vanta explain` |

#### 3. ¿Están presentes los 10 ámbitos?

**Sí como gobernanza: 8/10 con gobernanza real, 2 parciales (Sistema-vs-Realidad e Identidad), 0 ausentes.**

| Ámbito | Veredicto | Gap principal |
|---|---|---|
| 1 Hechos y Verdades | 🟢 | Sin `min_confidence` en IQL; sin claims atómicos S-P-O |
| 2 Relaciones y Dependencias | 🟢 | No existe arista `depends_on`; el grafo no entra en el recall |
| 3 Tiempo y Orden Temporal | 🟢 | Sin índice temporal dedicado ni álgebra de Allen; historial best-effort |
| 4 Tiempo Sistema vs Realidad | 🟡 | `recorded_at_ms` no vive en `MemoryRecord`; sin transaction-time consultable |
| 5 Vigencia y Obsolescencia | 🟢 | Sin worker de archivo en frío; TTL por defecto no expira |
| 6 Identidad y Referencia | 🟡 | Sin `EntityId` persistente ni split/merge reversible |
| 7 Contexto y Procedencia | 🟢 | Procedencia no obligatoria en el record; no existe `trace_lineage` |
| 8 Consistencia y Conflictos | 🟢 | `mark_contradiction` no fija `invalid_at_ms`; LWW por bytes |
| 9 Aprendizaje Institucional | 🟢 | Sin `ProceduralStore`/playbooks/patrones negativos; umbrales sin calibrar |
| 10 Seguridad y Superficie de Ataque | 🟢 | Detector de inyección sin cablear; sin `TenantId`; cifrado opcional |

#### 4. Del "Problema": ¿qué tenemos solucionado?

**Estrictamente: 0 solucionado del todo, 20 mitigados, 2 no solucionados, 1 solo diseñado.** Matiz: varios "mitigados" son mitigaciones fuertes y verificables (durabilidad, auditoría, supersesión); la clasificación estricta refleja que ninguna falla desaparece por completo.

| Falla del Problema | Veredicto | Evidencia |
|---|---|---|
| Amnesia de sesión | 🟡 Mitigado | L0→L3 persistente + recall automático (`l0_recorder.rs:241`, `thread.rs:168`); sin checkpoint de tarea |
| Repetición y coste | 🟡 Mitigado | Token budget y recall sin LLM; pero el híbrido llega a p99 2030 ms |
| Pérdida de estado operativo | 🟡 Mitigado | WAL/txns duras (`txn.rs:287-505`); sin reanudación a nivel de agente |
| Inconsistencia entre agentes | 🔴 No solucionado | Solo LWW de storage; sin identidad de agente ni memoria compartida |
| Autoenvenenamiento | 🟡 Mitigado | Asserted/Derived + linaje obligatorio + cuarentena; sin calibración |
| Información obsoleta | 🟡 Mitigado | Ventana de validez + `AS OF` + supersede; sin transaction-time |
| Duplicación y ruido | 🟡 Mitigado | Dedup Bloom+coseno+Jaccard + MMR |
| Anclaje en soluciones fallidas | ⚪ Solo diseñado | `negative_patterns` solo en especificación (MGR-24/PI-3) |
| Deriva de comportamiento | 🔴 No solucionado | TTL y decaimiento off por defecto; nada separa preferencia temporal de regla |
| Inyección indirecta | 🟡 Mitigado | `sanitize_text` + trust classes; detector sin cablear, admission declara no detectar |
| Fragmentación/conflicto de evidencia | 🟡 Mitigado | Supersesión + LWW con flag; sin API pública de conflictos |
| Cascada de alucinaciones | 🟡 Mitigado | Procedencia + Dream aislado; sin identidad multi-agente |
| Deriva por resúmenes | 🟡 Mitigado | Compresión con guarda y promoción con gate; resúmenes sin versionado |
| Los 10 ámbitos | 🟡 Mitigados (10/10) | Ver §3 |

**Top 3 sin resolver:** memoria compartida multi-agente · anclaje en soluciones fallidas · deriva de comportamiento (preferencia temporal vs regla permanente).

#### 5. ¿Qué planeamos conceptualmente y nos falta o se nos olvidó?

Se cruzaron las tres fuentes (páginas núcleo, Research/archivo, reviews) contra el repo y el backlog. Definición de "olvidado": sin código **y** sin fila en `Backlog.md`/`backlog-futuro.md`.

| Fuente | Implementado | Descartado | Tracked | **Olvidado** |
|---|---|---|---|---|
| Ámbitos, dimensiones, áreas | resumen (RRF, MMR, bandas, supersede, Merkle, ForgetMode, MemoryGovernor, Dreaming, Fellegi-Sunter, `AS OF`, SkillStore, group commit, WAL chain, AES-GCM, GraphTraverser) | SPLADE, ChaCha20 (ADR) | 12 | **13** |
| Research 2026 + archivo | 13 | 6 | 5 | **9** |
| Reviews 2026 (45) | 14 cerrados | wontfix | ≥20 con ticket | **~32** |

**Los olvidos consolidados, por importancia:**

1. **Detector de inyección sin cablear** (`looks_like_prompt_injection` solo en tests): la memoria sigue siendo vector de persistencia maliciosa.
2. **Fail-closed ante divergencia Merkle + alcance del olvido certificado** sobre backups y WAL archivado: el recibo GDPR no cubre copias y el motor no se detiene ante manipulación.
3. **Eje transaction-time** (`recorded_at_ms` en el record, `AS OF RECORDED`): hoy `AS OF` solo filtra valid-time (`executor.rs:501`); sin fila en backlog (SCH-09 cubre solo aristas).
4. **`TemporalIndex` + operadores de Allen + secuencia de episodios** (`sequence_id`/`prev_episode_id`): cero código, cero fila.
5. **Calibración de confianza** (ECE/temperature, clases `System`/`Inferred`, `ConfidenceRecord`): cero código, cero fila.
6. **`WorkingMemory` + checkpoint/reanudación**: hoy la promesa descansa en el WAL genérico.
7. **Snapshots COW + réplica S3/GCS + manifiesto SHA-256**: backup CRC32C y snapshot nativo solo en RocksDB.
8. **FastGate pre-LLM**: o se mide, o se renombra a "dedup gate"; hoy no hay número ni fila.
9. **`PurgeCertificate` con raíces Merkle**: la firma se decidió en contra (`Backlog.md:951`); las raíces no tienen fila.
10. **Deuda técnica viva de los reviews**: ERR-035 (read-lock en HNSW, `physical_plan/vector.rs:219-220`), SEC-MMAP-UB (`mapper.rs:205`), `insert_lock` global (`storage/engine/mod.rs:370`), `remove_edge` en Python, `unwrap_or("")` en MCP (35 sitios), `docs/index.md` desfasado.
11. **LoCoMo con juez estricto**: `BENCHMARKS.md:3323` NOT MEASURED; EXE-02 desapareció del backlog.
12. **RBAC en IQL, convención sessión↔thread↔namespace, consolidación documental** (68 ADRs frente al objetivo ≤15, sin glosario y con `VISION.md` ausente).

**Ya tracked en backlog (no olvidado, pero viejo):** fusión reversible de entidades (MGR-05), conflictos públicos (MGR-06), post-mortems→L3 (MGR-07/15), Ebbinghaus completo (FUT-10/MGR-09/11), aristas bitemporales (SCH-09), multi-tenant (MEMG-25/FIND-304), abstención selectiva (FIND-320), `introspect`/coverage (MGR-18), canal de grafo en recall (MGR-17). Varios `MGR-*` fueron re-diferidos el 2026-11-27: están "tracked" pero llevan meses parados.

**Descartado con decisión registrada (no es olvido):** SPLADE, Tantivy, Arrow en FFI, `loom`, `dhat`, object storage como backend nativo, multimodalidad como 9ª dimensión, memoria sensorial/emocional, cognee session layer, DLQ externa, layout BFS, PITR por ahora.

## Anexo C: Resultados crudos de subagentes (ronda 3)

### C.1 Las 6 áreas como capacidad

**Persistencia** → VERDICT: PRESENT
- Mecanismos: C:\Users\Eros\VantaDB Proyect\VantaDB\src\wal.rs:18-21 (hash-chain SHA-256 v3/v5); C:\Users\Eros\VantaDB Proyect\VantaDB\src\config.rs:219-221 (group commit 2 ms/64 ops); C:\Users\Eros\VantaDB Proyect\VantaDB\src\storage\engine\init.rs:798-953 (replay redo + undo de txns no comprometidas); C:\Users\Eros\VantaDB Proyect\VantaDB\src\storage\engine\mod.rs:1800 (snapshot_restore); C:\Users\Eros\VantaDB Proyect\VantaDB\src\storage\engine\maintenance.rs:922 (vacuum), :1258 (compact_level), :166 (compact_wal); C:\Users\Eros\VantaDB Proyect\VantaDB\src\storage\engine\txn.rs:89 (MVCC snapshot id)
- Implícitos: backup/restore CLI con MANIFEST CRC32C (C:\Users\Eros\VantaDB Proyect\VantaDB\src\cli_handlers\backup.rs:17-70); snapshots HTTP (C:\Users\Eros\VantaDB Proyect\VantaDB\src\server\handlers.rs:1779); auto-vacuum en idle (C:\Users\Eros\VantaDB Proyect\VantaDB\src\server\bootstrap.rs:467); .vanta.lock con metadata+PID liveness (C:\Users\Eros\VantaDB Proyect\VantaDB\src\storage\lock.rs:19); Fjall por defecto (C:\Users\Eros\VantaDB Proyect\VantaDB\src\backend.rs:134-143)
- Ausentes: replicación S3/GCS; contenedor único `.vanta`
- Justificación: durabilidad WAL, crash-recovery, snapshots/restore, compactación, vacuum y MVCC existen y están cableados; solo faltan replicación remota y el contenedor único.

**Recuperación** → VERDICT: PRESENT
- Mecanismos: C:\Users\Eros\VantaDB Proyect\VantaDB\src\search_profile.rs:20 (RRF k=60); C:\Users\Eros\VantaDB Proyect\VantaDB\src\text_index.rs:36-39 (BM25 Okapi); C:\Users\Eros\VantaDB Proyect\VantaDB\src\graphrag\pipeline.rs:68 (GraphRAG 2-hop); C:\Users\Eros\VantaDB Proyect\VantaDB\src\executor.rs:501 (filtro as_of/valid-time); C:\Users\Eros\VantaDB Proyect\VantaDB\src\cost_estimator.rs:30-37 (ef_search adaptativo); C:\Users\Eros\VantaDB Proyect\VantaDB\src\sdk\search\vector.rs:551-553 + C:\Users\Eros\VantaDB Proyect\VantaDB\src\index\auto_tune.rs:37 (degradación a fuerza bruta + autotune)
- Implícitos: re-rank compuesto trust-aware opt-in (C:\Users\Eros\VantaDB Proyect\VantaDB\vantadb-node\src\lib.rs:1267; C:\Users\Eros\VantaDB Proyect\VantaDB\vanta-memory\src\core\record\scoring.rs:3); MMR como reranker (C:\Users\Eros\VantaDB Proyect\VantaDB\src\sdk\search\mmr.rs:76)
- Ausentes: cross-encoder; SPLADE; score × trust_score en el pipeline por defecto
- Justificación: híbrido, filtros, grafo, degradación a fuerza bruta y reranker opt-in son reales; no hay reranker neuronal.

**Selección** → VERDICT: PRESENT
- Mecanismos: C:\Users\Eros\VantaDB Proyect\VantaDB\src\utils\duplicate_prevention.rs:381 (FastGate por bandas + Bloom/Jaccard); C:\Users\Eros\VantaDB Proyect\VantaDB\src\sdk\search\mmr.rs:76 + C:\Users\Eros\VantaDB Proyect\VantaDB\src\sdk\serialization\vector_types.rs:75-94 (MMR λ=0.5 por defecto), aplicado en C:\Users\Eros\VantaDB Proyect\VantaDB\src\sdk\search\page.rs:466; C:\Users\Eros\VantaDB Proyect\VantaDB\vanta-memory\src\context_engine\engine.rs:110 (token budget + cascada de compactación); C:\Users\Eros\VantaDB Proyect\VantaDB\src\sdk\merge.rs:45-50 (MergePolicy::Supersede)
- Implícitos: dedup L1 por hash/embedding en vanta-memory; refuerzo por duplicado (reinforce(Used) → confianza +0.05)
- Ausentes: Border Reordering; λ=0.7
- Justificación: gate de duplicados, MMR y presupuesto de tokens están implementados y cableados; falta el reordenamiento perimetral.

**Evolución** → VERDICT: PRESENT
- Mecanismos: C:\Users\Eros\VantaDB Proyect\VantaDB\vanta-memory\src\core\dream\mod.rs:1050 (dream worker por idle) y :936 (promote_dream_run idempotente); C:\Users\Eros\VantaDB Proyect\VantaDB\vanta-memory\src\core\record\lifecycle.rs:196-207 (retención R=2^(−edad/half_life)); :213 (effective_heat/DecayPolicy); C:\Users\Eros\VantaDB Proyect\VantaDB\vanta-memory\src\services\scheduler.rs:217-259 (pase de decay + poda → ForgetMode::Soft); C:\Users\Eros\VantaDB Proyect\VantaDB\vanta-memory\src\core\record\lifecycle.rs:96-118 (mark_contradiction → superseded_by)
- Implícitos: consolidación de sesión (vanta-memory\src\core\conversation\consolidation.rs); bump_heat en acceso (lifecycle.rs:72)
- Ausentes: estabilidad S estilo Ebbinghaus; poda por enlaces entrantes/30 días
- Justificación: dream, promoción, decaimiento y poda corren en un scheduler real; la curva es half-life, no Ebbinghaus con estabilidad.

**Gobernanza** → VERDICT: PRESENT
- Mecanismos: C:\Users\Eros\VantaDB Proyect\VantaDB\src\memory_governor.rs:52-100 (target 0.75); C:\Users\Eros\VantaDB Proyect\VantaDB\src\executor.rs:889-894 (guardia OLD-21); C:\Users\Eros\VantaDB Proyect\VantaDB\vantadb-node\src\lib.rs:540-557 (ForgetMode Soft/Hard/Certified) + C:\Users\Eros\VantaDB Proyect\VantaDB\src\attestation.rs:104 (PurgeCertificate); C:\Users\Eros\VantaDB Proyect\VantaDB\src\audit.rs:463 (verify_merkle_trail); C:\Users\Eros\VantaDB Proyect\VantaDB\src\sdk\api\memory.rs:3571 (purge_expired/TTL) y :1016-1051 (cuota por namespace); C:\Users\Eros\VantaDB Proyect\VantaDB\src\rbac.rs:37 (RBAC)
- Implícitos: cuarentena con review deadline (C:\Users\Eros\VantaDB Proyect\VantaDB\src\sdk\api\memory.rs:3370-3472); namespace como predicado de partición
- Ausentes: firma o raíces Merkle en el certificado; NamespaceDelete en RBAC (FIND-301); ConfidenceRecord
- Justificación: cuota, RBAC, TTL, purge, certificado y audit existen; el certificado no autentica criptográficamente.

**Seguridad** → VERDICT: PARTIAL
- Mecanismos: C:\Users\Eros\VantaDB Proyect\VantaDB\src\crypto.rs:8,42,767-785 + C:\Users\Eros\VantaDB Proyect\VantaDB\src\crypto\registry.rs:358 (AES-256-GCM + HKDF + KEK/DEK); C:\Users\Eros\VantaDB Proyect\VantaDB\src\storage\vfile.rs:19 (Zeroize); C:\Users\Eros\VantaDB Proyect\VantaDB\src\sdk\api\memory.rs:3370-3472 (cuarentena apply/promote/reject); C:\Users\Eros\VantaDB Proyect\VantaDB\vanta-memory\src\core\hooks\auto_recall.rs:126-195 (TrustClass Trusted/Tainted + ACL); C:\Users\Eros\VantaDB Proyect\VantaDB\src\rbac.rs:70 + C:\Users\Eros\VantaDB Proyect\VantaDB\tests\rbac_namespace.rs:388 (aislamiento tenant por namespace); C:\Users\Eros\VantaDB Proyect\VantaDB\vanta-memory\src\utils\sanitize.rs:42 (sanitize_text)
- Implícitos: aislamiento multi-tenant = namespace + roles MEMG-04 (no existe el tipo `TenantId`)
- Ausentes: detector de inyección cableado (looks_like_prompt_injection solo en tests, sanitize.rs:101); TrustGate/umbral 0.40; ChaCha20
- Justificación: cifrado, cuarentena, clases de confianza y aislamiento multi-tenant son operativos; la defensa ante inyección es solo sanitización, sin detector en producción.

5/6 áreas presentes como capacidad; 1 parciales; 0 ausentes

### C.2 Las 8 dimensiones como capacidad

**D1 · Trabajo** — PRESENT
- `C:\Users\Eros\VantaDB Proyect\VantaDB\src\agentic\thread.rs:168` (`ThreadStore`, TTL por thread :67), `...\vanta-memory\src\context_engine\engine.rs:110` (`assemble`), `...\context_engine\compressor.rs` (umbrales 7→1)
- Falta: checkpoint/reanudación explícita, TTL por mensaje, watermark 75 %
- Justificación: el contexto de la tarea actual se mantiene, presupuesta en tokens, comprime y persiste; la capacidad existe dispersa en funciones.

**D2 · Episódica** — PRESENT
- `...\vanta-memory\src\core\conversation\l0_recorder.rs:273` (`L0Recorder`), `...\src\utils\duplicate_prevention.rs:344` (`FastGateDecision`), `...\src\sdk\merge.rs` (Supersede), `...\vanta-memory\src\core\record\` (L1)
- Falta: store episódico dedicado (`EpisodicStore` no existe), `hit_count`, replay por episodio
- Justificación: las conversaciones y eventos se capturan como registros L1 deduplicados y supersedidos; es memoria episódica sin nombre propio.

**D3 · Semántica** — PRESENT
- `...\vanta-memory\src\core\scene\` (L2 escenas), `...\src\graph.rs:18` (`GraphTraverser`), `...\src\graphrag\pipeline.rs:7`, `...\src\search_profile.rs:20` (`RRF_K=60`) + text_index BM25
- Falta: `SemanticStore`; el grafo no entra en el recall híbrido (GraphRAG es rama aparte)
- Justificación: escenas consolidadas, grafo navegable, BM25/HNSW con RRF real.

**D4 · Procedimental** — PRESENT
- `...\src\skills.rs:72` (`SkillStore`), `...\src\skills.rs:41,486,598` (`BugFixPattern`/`record_bugfix`/`query_bugfix`), `...\src\server\router.rs:255` (REST skills), `...\vanta-memory\src\core\dream\mod.rs` (promoción aislada)
- Falta: `Playbook`, pre/postcondiciones en `SkillRecord`; L3 real no es procedimental
- Justificación: el aprendizaje de procedimientos (skills versionadas y patrones bug→fix) existe como store propio, fuera de L0-L3.

**D5 · Temporal** — PARTIAL
- `...\src\sdk\types\record.rs:376-386` (`[valid_at, invalid_at)`), `...\src\parser\mod.rs:1441` (`AS OF`), `...\src\executor.rs:501` (`filter_valid_at`), `...\src\sdk\version_history.rs` + `...\src\migration.rs`
- Falta: `recorded_at_ms` como campo del record (transaction-time), bitemporalidad en `Edge` (`...\src\node\edge.rs:9-22`), índice temporal dedicado
- Justificación: valid-time y viaje en el tiempo reales; el eje de transacción es historia de versiones, no consultable por `AS OF`.

**D6 · Confianza/Procedencia** — PRESENT
- `...\src\sdk\types\record.rs:82,389,399` (`DERIVATION_DISCOUNT=0.9`, `confidence_class`, `derived_from`), `...\src\audit.rs:464` (`verify_merkle_trail`), `...\src\attestation.rs:104` (`PurgeCertificate`)
- Falta: `trust_score`, más de 2 clases, calibración, PROV-DM estructurado
- Justificación: confianza numérica con linaje obligatorio y cadena de auditoría Merkle verificable.

**D7 · Identidad** — PARTIAL
- `...\src\entity\linking.rs:559` (`link_entities`, Fellegi-Sunter + embeddings), `...\src\entity\checker.rs:78` (`PermissionChecker`), `...\src\node\label.rs:7` (`LabelIntern`, `pub(crate)`)
- Falta: el linking solo se invoca desde tests (`linking_tests.rs`), no está cableado al pipeline; no hay `EntityId`, ni `same_as`, ni un-merge; `LabelIntern` interna etiquetas de arista, no entidades
- Justificación: el algoritmo de resolución de entidades existe como biblioteca, pero nadie lo usa en producción.

**D8 · Meta-Memoria** — PRESENT
- `...\src\cost_estimator.rs:37` (`adaptive_ef_search`), `...\src\governor.rs:121` + `...\src\executor.rs:893` (`estimate_plan_cost`), `...\src\sdk\api\admin.rs:154` (`operational_metrics`), `...\src\sdk\search\explain.rs:12` (`explain_memory_search`)
- Falta: `memory.introspect()`/`coverage_score` (huecos de conocimiento), subcomando `vanta explain`
- Justificación: el sistema estima coste, auto-ajusta `ef_search`, expone métricas y explica búsquedas.

**Mapeo L0→L3:** no coincide con "L1 episodic, L2 semantic, L3 procedural". El real es L0 captura → L1 extracción/dedup (records) → L2 escenas → L3 persona (`...\vanta-memory\src\lib.rs:38-39`, `...\core\persona\`), y las skills/procedimientos viven en un namespace aparte (`SkillStore`), no en L3.

**6/8 dimensiones presentes como capacidad; 2 parciales (Temporal, Identidad); 0 ausentes.**

### C.3 Los 10 ámbitos como gobernanza

**1. Hechos y Verdades** — PRESENT · `src/sdk/types/record.rs:116-122` (clases Asserted/Derived) · `src/sdk/api/memory.rs:600-653` (Derived exige padres; `min(padres)×0.9`) · `src/sdk/types/record.rs:571-575` + `vantadb-mcp/src/handlers/tools.rs:450` (`min_confidence`) · `src/sdk/api/memory.rs:332-347` (reconciliación de linaje). Gap: sin `min_confidence` en IQL y sin claims atómicos S-P-O (el extractor es una llamada LLM).

**2. Relaciones y Dependencias** — PRESENT · `src/graph.rs:18,66,239,263` (GraphTraverser BFS/DFS/toposort) · `src/edge_index.rs:13-37` (EdgeIndex concurrente + `remove_all_for_node`) · `src/sdk/api/graph.rs:146,221` (add/remove edge, arista `supersedes`) · `src/graphrag/expand.rs:13,93` (cota 128 real). Gap: no existe arista `depends_on` y el grafo no entra en el recall híbrido.

**3. Tiempo y Orden Temporal** — PRESENT · `src/wal.rs:19-21,96` (cadena SHA-256 monotónica por segmento) · `src/sdk/version_history.rs:1-14,393` (historial versionado por clave con tope y evicción) · `src/executor.rs:501` + `src/parser/grammar.rs:144` (AS OF / valid-time) · `vanta-memory/src/core/conversation/l0_recorder.rs:70,382,427` (timestamp y cursor L0 monotónico). Gap: sin índice temporal dedicado ni álgebra de intervalos (Allen); el historial es best-effort, no crash-exact.

**4. Tiempo Sistema vs Realidad** — PARTIAL · `src/sdk/types/record.rs:351-353,376-386,454-464` (created/updated vs ventana `[valid_at, invalid_at)`) · `src/executor.rs:501-508` (filtro AS OF) · `src/migration.rs` (schema v2 + migración v1→v2) · `vanta-memory/src/core/record/lifecycle.rs:64,108` (`recorded_at_ms` solo en Provenance de contradicción). Gap: `recorded_at_ms` no vive en `MemoryRecord`, no hay eje transaction-time consultable ni aristas con tiempo.

**5. Vigencia y Obsolescencia** — PRESENT · `src/sdk/merge.rs:45-50` + `src/sdk/types/record.rs:372-375,549-554` (supersesión, `exclude_superseded`) · `src/sdk/api/memory.rs:3103` (`supersede`) · `src/sdk/api/memory.rs:3571` + `record.rs:366` (TTL + `purge_expired`) · `src/sdk/api/memory.rs:2658` + `src/attestation.rs:104` (ForgetMode + certificado de purga). Gap: sin worker de archivo en frío (`archive.rs` es compactación HNSW) y TTL por defecto no expira.

**6. Identidad y Referencia** — PARTIAL · `src/entity/linking.rs:559,288,322` (Fellegi-Sunter, banda Review, ManualLink) · `src/entity/mod.rs:113` (EntityStore) · `vanta-memory/src/core/scene/scene_index.rs:48` (escenas con fuentes) · `vanta-memory/src/core/record/l1_dedup.rs` (dedup LLM). Gap: sin `EntityId` canónico persistente ni split/merge reversible; `LabelIntern` (`src/node/label.rs:7-29`) interna etiquetas de arista, no entidades.

**7. Contexto y Procedencia** — PRESENT · `src/audit.rs:28,464` (evento audit + verificación Merkle) · `vanta-memory/src/core/abstractions/types.rs:111-123,256` (session/agent/team/user + `source_episode_ids`) · `vanta-memory/src/core/memory_generation_log/mod.rs:49` + `record/l1_writer.rs:132` · `src/admission.rs:75` (origen Content/Instruction) · `src/sdk/types/record.rs:314-336,467-505` (Art. 50). Gap: procedencia no obligatoria en `MemoryRecord` y no existe `trace_lineage`.

**8. Consistencia y Conflictos** — PRESENT · `src/utils/duplicate_prevention.rs:344-382` (bandas FastGate) · `src/sdk/merge.rs:14-16,74-82` (conflicto detectado + LWW, ADR-0055) · `vanta-memory/src/core/dream/mod.rs:361` + `vanta-memory/src/core/record/lifecycle.rs:96` (contradicciones) · `src/sdk/api/memory.rs:408-425` (cuarentena sticky). Gap: `mark_contradiction` no fija `invalid_at_ms`; desempate LWW por bytes, no semántico.

**9. Aprendizaje Institucional** — PRESENT · `vanta-memory/src/core/dream/mod.rs:537,755,936` (aislamiento `dream/<session>/<run_id>`, plan y promoción) · `dream/mod.rs:161,1177` (auto-promote-safe con gate 0.85) · `src/skills.rs:72,486,742` (SkillStore versionado optimista + BugFixPattern) · `vanta-memory/src/core/reflection/mod.rs:213` + `skill/skill_extractor.rs:209`. Gap: sin ProceduralStore/Playbooks/negative_patterns; umbrales de promoción sin calibrar.

**10. Seguridad y Superficie de Ataque** — PRESENT · `src/admission.rs:75-246` + `src/sdk/api/memory.rs:1255-1262` (admisión cableada: rechazo/cuarentena) · `vanta-memory/src/core/hooks/auto_recall.rs:126-196` (TrustClass, tainted opt-in) · `src/rbac.rs:42-70`; `src/crypto/registry.rs:709` (RBAC + AES-256-GCM con rotación KEK/DEK) · `src/audit.rs:464`; `src/attestation.rs:104` (verificación Merkle + certificado de purga). Gap: `looks_like_prompt_injection` (`vanta-memory/src/utils/sanitize.rs:101`) no está cableado, sin `TenantId` y cifrado opcional.

8/10 ámbitos con gobernanza real; 2 parciales; 0 ausentes

### C.4 Mapeo del Problema a soluciones

| Falla | Veredicto | Evidencia | Por qué |
|---|---|---|---|
| Amnesia de sesión | MITIGADO | `vanta-memory/src/core/conversation/l0_recorder.rs:241`; `src/agentic/thread.rs:168`; `auto_recall.rs:184-190` | L0→L1/L2/L3 persistente + recall automático inyectado, pero sin API de checkpoint y la extracción depende de un LLM (D1 parcial) |
| Repetición y aumento de costes | MITIGADO | `vanta-memory/src/context_engine/engine.rs:261-263`; LongMemEval 0 LLM tokens | Presupuesto de tokens y recall sin LLM evitan reenviar historia, pero el híbrido llega a p99 2030 ms (`BENCHMARKS.md:441`) |
| Pérdida de estado operativo | MITIGADO | `src/storage/engine/txn.rs:287-505`; `src/wal.rs:18-21`; `src/agentic/thread.rs:168` | Transacciones/WAL duras y threads persistidos; no existe checkpoint/reanudación de tarea a nivel agente |
| Inconsistencia entre agentes | NO SOLUCIONADO | `src/sdk/merge.rs:7-16`; `src/utils/confidence_metrics.rs:46` | Solo LWW a nivel storage (convergencia, no memoria compartida); sin identidad de agente ni mensajería; el tracker multi-agente está deprecado y sin consumidor |
| Autoenvenenamiento | MITIGADO | `src/sdk/api.rs:1400-1401`; `src/sdk/types/record.rs:389-399`; `src/admission.rs:184-189` | Asserted/Derived + `derived_from` obligatorio + cuarentena default-exclude; una alucinación escrita como Asserted conserva autoridad plena (sin calibración) |
| Recuperación de información obsoleta | MITIGADO | `src/sdk/types/record.rs:376-386`; `src/executor.rs:501`; `src/sdk/api/memory.rs:3103-3164` | Ventana de validez + `AS OF` + supersede/`exclude_superseded`; sin transaction-time y `mark_contradiction` no fija `invalid_at_ms` (`lifecycle.rs:96-102`) |
| Duplicación y ruido | MITIGADO | `src/utils/duplicate_prevention.rs:344-382`; `src/sdk/search/mmr.rs:1-54`; `vanta-memory/src/core/dream/mod.rs` | Dedup real en escritura (Bloom+coseno+Jaccard) y MMR; no hay peso/importancia que separe ruido conversacional de decisión |
| Anclaje en soluciones fallidas | SOLO DISEÑADO | 0 matches de `negative_patterns` en `*.rs`; especificado en `docs/dev/research/mgr-23-24-memoria-proyecto.md` | El mecanismo de patrones negativos (MGR-24/PI-3) existe solo como especificación |
| Deriva de comportamiento | NO SOLUCIONADO | `src/sdk/api/memory.rs:565-572`; `vanta-memory/src/core/record/lifecycle.rs:143-158` | TTL y decaimiento existen pero off por defecto, y nada clasifica preferencia temporal vs regla permanente |
| Inyección indirecta de instrucciones | MITIGADO | `vanta-memory/src/utils/sanitize.rs:42-101`; `auto_recall.rs:126-205`; `src/admission.rs:19-21` | `sanitize_text` + trust classes por namespace; el detector `looks_like_prompt_injection` no está cableado y admission declara no detectar inyección |
| Fragmentación y conflicto de evidencia | MITIGADO | `src/sdk/merge.rs:78-88`; `src/sdk/api/memory.rs:3103-3164` | Supersesión + LWW con flag de conflicto; sin API pública `detect_conflicts`/`resolve_conflict` ni agregación de evidencia |
| Cascada de alucinaciones multiagente | MITIGADO | `src/sdk/types/record.rs:389-399`; `vanta-memory/src/core/dream/mod.rs:19-28` | Procedencia y Dream aislado frenan la propagación; sin identidad multi-agente la cascada sigue posible |
| Deriva semántica/procedimental por resúmenes | MITIGADO | `vanta-memory/src/context_engine/engine.rs:483`; `compressor.rs:25-28`; `dream/mod.rs:26-28` | Compresión por cascada con guarda y promoción con gate; los resúmenes no llevan versionado ni señales de confianza |
| Ámbito 1 · Hechos y verdades | MITIGADO | `src/sdk/api.rs:1400-1401`; `record.rs:389-399` | Clases de confianza + linaje; sin calibración ni abstención selectiva |
| Ámbito 2 · Relaciones y dependencias | MITIGADO | `src/graph.rs:18`; `src/graphrag/pipeline.rs:7` | Grafo real BFS/DFS + GraphRAG; sin aristas causales y el recall híbrido no recorre el grafo |
| Ámbito 3 · Tiempo y orden temporal | MITIGADO | `src/sdk/types/record.rs:376-386`; `src/wal.rs:18-21` | Ventanas de validez y orden WAL; sin `TemporalIndex`, `sequence_id` ni operadores de Allen |
| Ámbito 4 · Tiempo en sistema vs realidad | MITIGADO | `record.rs:376-386`; `executor.rs:501` | Valid-time + `AS OF`; no hay eje transaction-time ni `recorded_at_ms` en el record (solo `lifecycle.rs:64`) |
| Ámbito 5 · Vigencia y obsolescencia | MITIGADO | `src/sdk/api/memory.rs:3103-3164,3571`; `lifecycle.rs:183-207` | TTL + supersesión + half-life por tipo; falta worker de archivo en frío y curva completa |
| Ámbito 6 · Identidad y referencia | MITIGADO | `src/entity/linking.rs:107-161,322` | Fellegi-Sunter + ManualLink; sin fusión/separación reversible ni `EntityId` (0 matches `auto_resolve_entities`) |
| Ámbito 7 · Contexto y procedencia | MITIGADO | `record.rs:389-399`; `src/audit.rs:463-464` | Linaje + audit Merkle; `agent_id`/`session_id` no son campos obligatorios y `trace_lineage()` no existe |
| Ámbito 8 · Consistencia y conflictos | MITIGADO | `duplicate_prevention.rs:344-382`; `src/sdk/merge.rs:7-16` | Dedup + LWW determinista; sin detección pública de contradicciones |
| Ámbito 9 · Aprendizaje institucional | MITIGADO | `dream/mod.rs:19-28`; `src/skills.rs:41,72,486,598` | Dream aislado + `SkillStore` + `BugFixPattern`; sin patrones negativos ni playbooks |
| Ámbito 10 · Seguridad y superficie de ataque | MITIGADO | `src/admission.rs:19-21,184-189`; `auto_recall.rs:126-205`; `sanitize.rs:42-101` | Cuarentena, trust classes, RBAC, AES-GCM; detector de inyección sin cablear y sin `TenantId` |

Solucionado: 0 · Mitigado: 20 · No solucionado: 2 · Solo diseñado: 1
Top 3 sin resolver: inconsistencia entre agentes (memoria compartida multi-agente) · anclaje en soluciones fallidas (patrones negativos solo en docs) · deriva de comportamiento (preferencia temporal vs regla permanente)

### C.5 Conceptos olvidados en las páginas núcleo

**Ámbitos (10 páginas)**

| Item conceptual | Página | Estado | Evidencia |
|---|---|---|---|
| `recorded_at_ms` en el record + `AS OF` de transaction-time | AM4 / D5 | TRACKED | `backlog-futuro.md:29` FUT-16 (PITR/"AS OF", trigger VantaDB Pro) |
| `TemporalIndex`, operadores de Allen, `sequence_id`/`prev_episode_id` | AM3 / D5 | FORGOTTEN | sin fila en Backlog/backlog-futuro; 0 hits en `src/` |
| `Edge.valid_at_ms/invalid_at_ms` (grafo bitemporal) | AM2-AM3 / D5 | TRACKED | `Backlog.md:332` SCH-09 |
| Fusión reversible de entidades (`same_as`, unmerge, `auto_resolve_entities`) | AM6 / D7 | TRACKED | `Backlog.md:280` MGR-05 (hoy solo `ManualLink`, `linking.rs:316`) |
| Arista `depends_on` | AM2 | FORGOTTEN | 0 hits en `src/`; blast-radius sí existe (`src/graph.rs`) |
| Procedencia obligatoria (`model_id/agent_id/session_id/source_episode_ids`) + `trace_lineage()` | AM7 / D6 | TRACKED | `Backlog.md:109` MEMG-26, `:77` MEMG-22 |
| `detect_conflicts`/`resolve_conflict` públicos (AGM/TMS) | AM8 / D6 | TRACKED | `Backlog.md:281` MGR-06 |
| Patrones negativos + post-mortems→L3 (doble bucle) | AM9 | TRACKED | `Backlog.md:297` MGR-15, `:282` MGR-07 |
| `PromptInjectionGuard` + cableado del detector + evals MINJA/AgentPoison | AM10 | FORGOTTEN | detector existe sin cablear (auditoría §2.6); sin fila |
| `TenantId` / aislamiento multi-tenant | AM10 / D6 | TRACKED | `Backlog.md:108` MEMG-25, `:210` FIND-304 |
| `min_confidence` en IQL (`WHERE confidence >= ?`) | AM1 | FORGOTTEN | existe en MCP/SDK, no en IQL; sin fila |
| Abstención selectiva en recall | AM1 / D8 | TRACKED | `Backlog.md:110` FIND-320 |

**Dimensiones (8 páginas)**

| Item conceptual | Página | Estado | Evidencia |
|---|---|---|---|
| `WorkingMemory` + API de checkpoint + TTL por mensaje | D1 | FORGOTTEN | 0 hits `WorkingMemory/ContextCompressor` en `src/`; sin fila |
| FastGate pre-LLM (`<0.1 ms`) y su medición | D2 / C3 | FORGOTTEN | FastGate real = dedup de escritura (`duplicate_prevention.rs:344`); sin fila |
| Canal de grafo en el recall + evaluación multi-hop | D3 / AM2 | TRACKED | `Backlog.md:303` MGR-17, `:172` FIND-122 |
| `Playbook`/`ProceduralStore`/`negative_patterns` | D4 | IMPLEMENTED DIFFERENTLY | `SkillStore`+`BugFixPattern` (`src/skills.rs`); resto MGR-07/15 |
| Calibración de confianza (ECE/temperature), `ConfidenceRecord`, clases `System`/`Inferred` | D6 | FORGOTTEN | 0 hits `ConfidenceRecord`; sin fila; MGR-12 cerrado (MGR-18 solo roza reliability) |
| `TrustGate` como tipo + política `trust_score < 0.40` | D6 / C6 | IMPLEMENTED DIFFERENTLY | `TrustClass`/`InjectionPolicy` (`auto_recall.rs:124-190`) |
| `memory.introspect()`, `coverage_score`, `vanta explain` | D8 | TRACKED | `Backlog.md:309` MGR-18; `vanta explain` sigue sin subcomando |

**Áreas del ciclo de vida (6 páginas)**

| Item conceptual | Página | Estado | Evidencia |
|---|---|---|---|
| Contenedor único `.vanta` | C1 Persistencia | IMPLEMENTED DIFFERENTLY | storage root = directorio (`storage/engine/init.rs:469`) |
| WAL v4 | C1 | IMPLEMENTED DIFFERENTLY | WAL v3 claro / v5 cifrado (`src/wal.rs:26,65,72`) |
| Snapshots COW + réplica S3/GCS + manifiesto SHA-256 | C1 | FORGOTTEN | solo RocksDB (`backend.rs:244-253`); backup CRC32C (`cli_handlers/backup.rs:27-32`); FIND-685 solo roza |
| Cross-encoder reranking | C2 Recuperación | FORGOTTEN | 0 hits en `src/`; sin fila |
| RRF Min-Max + `score × trust_score` | C2 | IMPLEMENTED DIFFERENTLY | Min-Max vive en MMR/GraphRAG (`retrieve.rs:35-51`); trust en FIND-320 |
| Border Reordering + λ=0.7 por defecto | C3 Selección | FORGOTTEN | λ real 0.5 (`vector_types.rs:77-94`); sin fila |
| Fórmula Ebbinghaus con estabilidad S + criterios de poda | C4 Evolución | TRACKED | `backlog-futuro.md:24` FUT-10, `Backlog.md:290` MGR-11, `:284` MGR-09, `backlog-notion.md:28` N-09 |
| `mark_contradiction` fija `invalid_at_ms` | C4 / AM5 | FORGOTTEN | sin fila (0 menciones en Backlog) |
| `NamespaceDelete` en RBAC | C5 Gobernanza | TRACKED | `Backlog.md:206` FIND-301 |
| `PurgeCertificate` con raíces Merkle | C5 / D6 | FORGOTTEN | `attestation.rs:104`; firma decidida en contra (`Backlog.md:951`), raíces sin fila |
| Fail-closed ante divergencia Merkle + olvido certificado sobre backups/WAL | C5 | FORGOTTEN | sin fila; hoy verificación manual (`vanta-cli verify`) |

**Top 10 realmente olvidados**
1. Detector de inyección sin cablear / `PromptInjectionGuard` (AM10) — la memoria sigue siendo vector de persistencia maliciosa.
2. Fail-closed Merkle + alcance del olvido certificado sobre backups/WAL (C5) — el recibo GDPR no cubre copias ni cierra el motor.
3. `TemporalIndex` + Allen + secuencia de episodios (AM3/D5) — el "tiempo estructurado" es hoy solo filtro valid-time en el executor.
4. Calibración de confianza (D6) — `confidence` existe, pero sin ECE ni clases `System`/`Inferred`.
5. `WorkingMemory` + checkpoint/reanudación (D1) — la promesa "retomar tras crash" descansa en el WAL genérico.
6. Snapshots COW + réplica S3/GCS + manifiesto SHA-256 (C1) — backup CRC32C y snapshots nativos solo en RocksDB.
7. FastGate pre-LLM: medición y decisión renombrar/construir (D2/C3) — no hay número ni rediseño.
8. `PurgeCertificate` sin raíces Merkle (C5/D6) — el recibo legal no prueba lo que declara.
9. `mark_contradiction` no fija `invalid_at_ms` (AM5/C4) — deja ventanas de validez abiertas tras superseder.
10. Arista `depends_on` (AM2) — el grafo no modela dependencias estructurales como relación propia.

**Conteos**
- TRACKED: **12** (11 en `Backlog.md`, 1 en `backlog-futuro.md`; varios `MGR-*` del 2026-09-14 re-diferidos el 2026-11-27 = viejos).
- FORGOTTEN: **13**.
- IMPLEMENTED DIFFERENTLY: **5**.
- IMPLEMENTED (resumen, no listados): RRF k=60, MMR, bandas FastGate, supersede/`superseded_by`, Merkle audit, ForgetMode Soft/Hard/Certified, MemoryGovernor/OLD-21, Dreaming con dry-run, Fellegi-Sunter, `AS OF` valid-time, SkillStore versionado, group commit, WAL hash-chain, AES-256-GCM de ADR-0057, GraphTraverser/blast-radius/topología.
- Fuera de las 4 categorías: SPLADE (rechazado, ADR-0011/0058) y ChaCha20 (rechazado, ADR-0057) no son olvidos; la firma de recibos es decisión del owner sin fila (`Backlog.md:951`).

### C.6 Research 2026 y espacio archivado: implementado, descartado, olvidado

| Item planeado | Fuente (página) | Estado | Evidencia |
|---|---|---|---|
| Evaluar `loom`/`shuttle` para concurrencia | concurrency-testing-2026-08-30 | DISCARDED | Decisión "no action" (TBH-17); `Cargo.toml` sin `loom`/`shuttle` |
| Evaluar `dhat` para heap profiling | dhat-evaluation-2026-08-30 | DISCARDED | Decisión "no action" (TBH-18); sin `dhat` en `Cargo.toml` |
| DEF-01..08 frontera de producto | product-definition-gap-2026-09-24 | IMPLEMENTED | Cerrados (`docs/dev/avance/historial/backlog-history.md:324`); North Star `docs/specs/SPEC.md:114`; ADR-0045; telemetría residual `FIND-175` |
| BIZ-02..08, LEG-01 (pagos/IP/ToS/pricing/ICP) | manual-estrategico-validacion | TRACKED | `docs/dev/Backlog-negocio.md`: BIZ-04/05/06/07 y LEG-01 pendientes; BIZ-02/03 reservados sin fila (:72) |
| VER-08/VER-09 harness de memoria + head-to-head | mgr-19-benchmarks | IMPLEMENTED (parcial) | VER-01..09 cerrados; `evals/memory_harness.py`; restos `FIND-198/205/206/207`, `N-28` |
| LoCoMo con juez estricto / EXE-02 | mgr-19-benchmarks | FORGOTTEN | `docs/user/operations/BENCHMARKS.md:3323` NOT MEASURED; `FIND-122` dice que EXE-02 ya no está en Backlog |
| MGR-23 ADRs automáticas + MGR-24 linker bug→fix | mgr-23-24-memoria-proyecto | TRACKED (spec only) | `docs/dev/Backlog.md:321-322` Pendiente; `adr_propose` sin código; spec fuera del árbol (`7114ec20f`, respaldo Notion) |
| RES-01 WAL v2 `Prepare` / truthful-error | PLAN-ACCION-RESEARCH | IMPLEMENTED | ADR-0061 "implemented end-to-end (RES-01/TXN-01)"; `src/storage/engine/txn.rs:348` |
| PHRASE-01/02 sintaxis y highlight de frase IQL | PLAN-ACCION-RESEARCH | IMPLEMENTED | `src/parser/grammar.rs:118-121`; `src/sdk/search/phrase.rs`; `src/sdk/search/snippet.rs:157` |
| BATCH-Q `search_batch_requests` Python | PLAN-ACCION-RESEARCH | IMPLEMENTED | `vantadb-python/src/lib.rs:2404`; `vantadb-python/tests/test_find578_parity.py` |
| DOCS-RUSTDOC job CI | PLAN-ACCION-RESEARCH | IMPLEMENTED | `.github/workflows/docs-gates.yml:840` |
| PY-CM context manager | PLAN-ACCION-RESEARCH | IMPLEMENTED | `vantadb-python/src/lib.rs:2799` (`__enter__`) |
| VECTARA-1 tutorial + comparativa Chroma | PLAN-ACCION-RESEARCH | IMPLEMENTED | `docs/user/tutorials/migrate-from-vectara.md` (+ `03-migrating-from-chromadb.md`) |
| CRASH-KILL kill real a mitad de escritura | PLAN-ACCION-RESEARCH | IMPLEMENTED | `tests/storage/crash_injection.rs:4,103` (SIGKILL/TerminateProcess); split de failpoints no verificado |
| MEM-GUARD: validar RSS 0.80 + bench full-scale | PLAN-ACCION-RESEARCH | FORGOTTEN | `src/config.rs:26` existe el umbral; 0 fila en Backlog para F2/F3 |
| TS-DISPOSE + salida TypedArray napi | PLAN-ACCION-RESEARCH | FORGOTTEN | 0 hits `asyncDispose` en `vantadb-ts`; sin `searchBatch` en `vantadb-node`; sin fila |
| IQL-RBAC (RBAC en parser IQL) | PLAN-ACCION-RESEARCH | FORGOTTEN | 0 hits RBAC en `src/parser`; `FIND-301` cubre solo middleware HTTP |
| SESS-DOCS (session↔thread_id↔namespace) | PLAN-ACCION-RESEARCH | FORGOTTEN | Guía Claude Code existe (`docs/user/blog/claude_code_mcp_memory.md`); página de convención no |
| DESK-ADAPT adaptadores desktop | PLAN-ACCION-RESEARCH | DISCARDED | YAGNI explícito (reabrir con demanda); adapters mcp/node/python/wasm/jsonrpc inexistentes |
| SIGN-WIN Authenticode | PLAN-ACCION-RESEARCH | TRACKED | `docs/dev/Backlog-negocio.md` BIZ-16 pendiente |
| BENCH-RAG benchmarks RAG reales + tabla web | PLAN-ACCION-RESEARCH | TRACKED | `benchmarks/competitive_bench.py` existe; `FIND-253`, `FIND-314` pendientes |
| Object storage como backend nativo | strat-05-object-storage | DISCARDED | ADR-0056 (solo snapshots); offsite = BIZ-14 Futuro |
| Multimodalidad como 9ª dimensión | memg-18-multimodalidad | DISCARDED | Decisión: extensión transversal; MEMG-18 cerrado; trigger FUT-15 (`docs/dev/backlog-futuro.md:28`) |
| Memoria sensorial/emocional | memg-19-prospectiva-descartes | DISCARDED | MEMG-19 cerrado con descartes y fecha de re-revisión |
| MCP-41 auto-consolidación conversacional | Propuesta (archivado) | IMPLEMENTED | ADR-0040; task MCP-41 cerrada 2026-09-10 |
| Tipos unificados `MemoryState`/`Origin`/`Links` | Propuesta (archivado) | FORGOTTEN | 0 hits `MemoryState`/`struct Origin`; schema v2 cubre parte (valid/invalid, `superseded_by`, cuarentena, `confidence_class`) |
| Ecosistema VantaCLI Tools/VantaHub/VantaCloud/VantaAcademy | Propuesta (archivado) | FORGOTTEN | 0 hits en `docs`, `src`, `.opencode` |
| Roadmap FUT-02..14 | Propuesta (archivado) | TRACKED | `docs/dev/backlog-futuro.md` FUT-02..; FUT-07 promovido a P28; FUT-09/11 hechos |
| Consolidar ADRs a ≤15 + glosario + VISION | Plantilla (archivado, Parte H) | FORGOTTEN | 68 ADRs en `docs/dev/architecture/adr`; `docs/dev/vision/VISION.md` no existe (enlace roto en FIND-700); `docs/user/glosario/` ausente |
| Eje transaction-time (`recorded_at_ms`, `AS OF RECORDED`) | mgr-10-bitemporalidad / D5 | FORGOTTEN | `recorded_at_ms` solo en `vanta-memory/src/core/record/lifecycle.rs:64`; `AS OF` solo valid-time (`src/executor.rs:501`); SCH-09 solo aristas; 0 fila en Backlog |
| Migración única bitemporalidad/confianza/cuarentena | mgr-10 / mgr-12 / mgr-13 | IMPLEMENTED | SCH-01..08 cerrados; residuales `FIND-280`, MGR-11, N-09, SCH-09 |
| Trust gate trusted/tainted (MGR-04) | mgr-04-policy-engine | IMPLEMENTED (slice) | `vanta-memory/src/core/hooks/auto_recall.rs` (`TrustClass`, `InjectionPolicy`); resto `FIND-301` |
| Repo-map `code_index` v0 (MGR-22) | mgr-22-repo-map | IMPLEMENTED (v0) | `vantadb-mcp/src/code_index.rs`; v1 tree-sitter/watcher/scene/ranking `FIND-299` |

**Top 8 olvidados o solo-conceptuales**
1. **Eje transaction-time** — `C:\Users\Eros\VantaDB Proyect\VantaDB\src\sdk\types\record.rs` no tiene `recorded_at_ms`; `C:\Users\Eros\VantaDB Proyect\VantaDB\src\executor.rs:501` filtra solo valid-time; sin fila en Backlog (SCH-09 cubre solo aristas).
2. **Tipos unificados `MemoryState`/`Origin`/`Links`** — Propuesta archivada; 0 código y 0 fila; parcialmente absorbido por el schema v2.
3. **MEM-GUARD F2/F3** — validar `DEFAULT_RSS_THRESHOLD=0.80` con RSS real y bench full-scale en CI heavy; sin fila.
4. **LoCoMo con juez estricto** — `C:\Users\Eros\VantaDB Proyect\VantaDB\docs\user\operations\BENCHMARKS.md:3323` NOT MEASURED; EXE-02 desapareció del Backlog (`FIND-122`).
5. **IQL-RBAC** — el parser IQL no tiene RBAC; solo roles por método HTTP en middleware.
6. **SESS-DOCS** — convención session↔thread_id↔namespace sin página propia.
7. **Ecosistema Vanta** (CLI Tools, Hub, Cloud, Academy) — visión de la Propuesta archivada sin ninguna fila.
8. **Consolidación documental Parte H** — 68 ADRs (objetivo ≤15), sin glosario y con `VISION.md` ausente/enlace roto.

33 ítems: 13 implementados · 6 descartados · 5 tracked · 9 olvidados/solo-conceptuales.

### C.7 Reviews: pendientes reales y olvidados

`S` = sigue presente (medido hoy; `(r)` = solo verificado por la propia revisión) · `F` = cerrado · `U` = no re-verificado

| Hallazgo | Review | Código | ¿Ticket? | Evidencia |
|---|---|---|---|---|
| ERR-035: read-lock del vstore retenido durante HNSW search | errors-found | **S** | **OLVIDADO** | `src/physical_plan/vector.rs:219-220` |
| `insert_lock` global serializa escrituras | audit-full-2026-07-24 | **S** | **OLVIDADO** | `src/storage/engine/mod.rs:370` |
| P1-2 SEC-MMAP-UB diferido sin re-evaluación | stabilization-report | **S** | **OLVIDADO** | `src/index/distance/mapper.rs:205` (`MmapFull`); 0 filas |
| `remove_edge` ausente en Python | research-bindings-synthesis | **S** | **OLVIDADO** | `BINDINGS_NAMESPACES.md:188`; 0 hits en `vantadb-python/src` |
| Matriz de paridad stale (`sparse_vector`) | research-bindings-synthesis | **S** | **OLVIDADO** | `BINDINGS_NAMESPACES.md:190` |
| H9: contrato «sin sesión → sin memoria» sin documentar | 2026-08-22-auditoria-integracion-final | **S** | **OLVIDADO** | `docs/api/PROXY.md` sin sección de session header |
| H2-subcamino: tool_call JSON (no-SSE) sin ejecutor | idem | **S (r)** | **OLVIDADO** (MEM-51 cerró el loop SSE) | `vanta-proxy/src/server.rs` |
| H4: scheduler L0→L1 no corre en host embebido | idem / research-desktop | **S** | **TRACKED** | `WIRE-19`, `MEM-71..73` (Backlog) |
| Embeddings: provider existe, ningún host lo activa | research-desktop / research-integrations | **S** | **OLVIDADO** | `src/executor.rs:630` |
| MCP `unwrap_or("")` silencia tool calls | audit-full-2026-07-18 | **S** | **OLVIDADO** | 35 hits en `vantadb-mcp/src` |
| God files `config.rs`/`vfile.rs`/`memory.rs`/`tools.rs` | 4 reviews | **S (peor)** | **OLVIDADO** | 3264 / 3154 / 6085 / 5707 líneas |
| WAL estimate 128 B subestima vectores | audit-full-2026-07-18 | **S** | **OLVIDADO** | `src/wal.rs:1052` |
| Planner RRF clona 2 Strings por hit | idem | **S** | **OLVIDADO** | `src/sdk/search/fusion.rs:225,428` |
| Fjall `get()` copia el valor | idem | **S** | **OLVIDADO** | `src/backends/fjall_backend.rs:287` |
| `unsafe impl Send/Sync` propio en vfile | idem | **S** | **OLVIDADO** | `src/storage/vfile.rs:886,889` |
| tmp filename predecible en `compact_layout` | audit-full-2025-07-27 / 20260825-031011 | **S** | **OLVIDADO** | `src/storage/archive.rs:60,204,341` |
| Ignore de `paste` stale en `.cargo/audit.toml` | inv-001-rustsec | **S** | **OLVIDADO** | `.cargo/audit.toml:23` |
| mypy sin config en SDK Python | audit-full-2026-07-24 | **S** | **OLVIDADO** | `vantadb-python/pyproject.toml` sin `[tool.mypy]` |
| `validate_namespace` admite `/` | idem | **S** | **OLVIDADO** | `src/sdk/serialization/mod.rs:253` |
| Clones en insert/batch e IVF centroids | errors-found | **S** | **OLVIDADO** | `insert.rs:216-219`; `ivf.rs:221,268` |
| Mmap sin validar NaN/inf | inv-024-unsafe | **S** | **OLVIDADO** | `mapper.rs:205`; `vector_data.rs:140` |
| MCP sin benchmark reproducible | mcp-research | **S** | **OLVIDADO** | no existe `vantadb-mcp/benches/` |
| Manual Estratégico con cifras v0.4.0/1.075 commits/v0.1.4 | auditoria-zonas-intocadas | **S** | **TRACKED** `GOV-05` | `Manual:357,1035,1067` |
| Runbooks de CI desalineados | idem | **S** | **TRACKED** `FIND-399` | 100 refs a nombres viejos |
| `docs/index.md` desfasado (1109 vs 1165 .md) | auditoria-documentacion / task-files | **S** | **OLVIDADO** | `docs/index.md:15`; gate `docs-gates.yml:439,467` |
| 4 métodos node con `any` | research-vantadb-node | **S** | **OLVIDADO** | `vantadb-node/index.d.ts:767-791` |
| JSON anidado no soportado | process-backlog-validation | **S** | **OLVIDADO** (OLD-01 sí tiene fila) | `src/shred/mod.rs:32-38` |
| Rework DORA, dead-letter, compaction, feature flags | audit-agent-engineering | **S (r)** | **OLVIDADO** | solo research/plan |
| `lru` 0.16.4 vía tantivy | review-certify-20260903 | **F** | TRACKED `FIND-550`→cerrado | `Cargo.lock`: lru 0.18.5 |
| `clippy --all-features` no compila (ort rc.14) | audit-full-20260825-010607/031011 | **F** | — | `src/llm.rs:1084` (`builder(env)`); ort rc.15 |
| CI clippy excluye mcp/wasm/server | audit-full-20260808-002617 | **F** | — | `ci-rust.yml:334` `--workspace --all-features` |
| `remove_node` deja inbound desincronizado | idem | **F** | — | `neighbor_index.rs:218-241` limpia referencias |
| Archive sin fsync antes de rename | audit-full-2026-07-18 | **F** | — | `archive.rs:85-87,294-296` |
| Sparse search O(N) + top-k sin heap | audit-full-2026-08-04T174544 | **F** | — | `sparse.rs:55-116` (postings v2 + `select_ranked_candidates`) |
| `atomic-polyfill` en el grafo | inv-001-rustsec | **F** | — | 0 hits en `Cargo.lock` |
| `PYTHON_RELEASE_POLICY` dice «no publica» | auditoria-documentacion | **F** | — | `PYTHON_RELEASE_POLICY.md:124-138` |
| npm `vantadb` sin dep de `vantadb-node` | research-vantadb-ts | **F** | `FIND-550` | `release-npm-wasm.yml:258-271` |
| Pin langchain-core obsoleto | research-integrations | **F** | `FIND-200` | `integrations/langchain/pyproject.toml:43` (`>=1.3.3,<2`) |
| Emails sobre dominio sin DNS | auditoria-raiz-publica | **F** | — | `docs/user/operations/SECURITY.md` sin `vantadb.dev` |

**Top 10 pendientes reales** (prioridad)
1. ERR-035 read-lock en search (P1, contención global) · 2. SEC-MMAP-UB (P1, UB en release) · 3. `remove_edge` Python + matriz de paridad (P1) · 4. `insert_lock` global (P1, techo de writes) · 5. `unwrap_or("")` en MCP (P1) · 6. `docs/index.md`/gate de links (P1) · 7. H9 contrato de sesión del proxy (P2 doc) · 8. H2 subcamino JSON (P2) · 9. God files `config`/`vfile`/`memory` (P2-P3) · 10. Perf sin medir: WAL 128 B, planner clones, fjall get (P2).

**Cerrados 14 / abiertos con ticket ≥20 / abiertos olvidados (sin ticket) ~32** (resto: `wontfix` o no re-medido).

*Fin del informe. Los anexos A, B y C reproducen los 23 informes de subagentes de las tres tandas; las secciones 0-13 son la síntesis y el análisis.*