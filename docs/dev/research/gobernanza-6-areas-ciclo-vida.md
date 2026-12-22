---
title: "Gobernanza de memoria: las 6 áreas del ciclo de vida (vista de producto)"
kind: research
status: active
description: "Ciclo de vida de la memoria en 6 áreas (persistencia, recuperación, selección, evolución; gobernanza y seguridad transversales) transcrito del cluster Notion «Las 6 áreas del ciclo de vida»: qué gobierna cada área, con qué parámetros declarados y contra qué stacks compara. La vista técnica medida está en MGR-03 y el placement en ADR-0070"
tags: [vantadb, memory, governance, research]
---

# Gobernanza de memoria: las 6 áreas del ciclo de vida (vista de producto)

> **Origen (Notion, leído completo el 2026-12-22 vía Notion MCP):** cluster
> «Las 6 áreas del ciclo de vida» (parent + 6 subpáginas). Última edición de
> las fuentes: 2026-11-03.
>
> **Naturaleza:** vista de producto/problema. Este doc transcribe lo que las
> fuentes **declaran**; las rutas de fichero, parámetros y comparativas son
> declaraciones de la fuente, no mediciones de este doc. La vista técnica
> medida en código está en [MGR-03](./mgr-03-governance-dimensions.md); el
> placement core/memoria/MCP en
> [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md)
> (`status: proposed`).

## Contenido

[§0 El ciclo de vida (parent)](#0-el-ciclo-de-vida-parent) ·
[§1 Persistencia](#1-persistencia) ·
[§2 Recuperación](#2-recuperación) ·
[§3 Selección](#3-selección) ·
[§4 Evolución](#4-evolución) ·
[§5 Gobernanza (área)](#5-gobernanza-área) ·
[§6 Seguridad (área)](#6-seguridad-área) ·
[§7 Puente con la vista técnica](#7-puente-con-la-vista-técnica) ·
[§8 Fuentes](#8-fuentes)

## §0 El ciclo de vida (parent)

Fuente: [Las 6 áreas del ciclo de vida](https://app.notion.com/p/3dbd044597568130b282d08c3fb83140?pvs=204)

La fuente define la memoria como «organismo dinámico y transaccional» que transita un ciclo cerrado de 6 áreas: 4 operativas en secuencia (persistencia → recuperación → selección → evolución) y 2 transversales (gobernanza y seguridad zero-trust).

```mermaid
flowchart LR
  I[Ingesta de evento / episodio] --> P[1. Persistencia]
  P --> R[2. Recuperación]
  R --> S[3. Selección]
  S --> E[4. Evolución]
  E --> P
  G[5. Gobernanza] -. transversal .-> P & R & S & E
  X[6. Seguridad] -. transversal .-> P & R & S & E
```

**Matriz cruzada ciclo de vida × las 8 dimensiones de memoria** (de la fuente; las dimensiones son el corte de [§3 de «Problema»](https://app.notion.com/p/3d4d044597568051bbe6cbb8a876e7b7?pvs=204), no la tabla D1-D8 medida en MGR-03):

| Área | Dimensiones principales afectadas | Mecanismo central declarado |
|---|---|---|
| 1. Persistencia | Todas (1 a 8) | Contenedor único `.vanta`, WAL v4 CRC32C, Group Commit y tolerancia a caídas ARIES. |
| 2. Recuperación | Semántica (3), Temporal (5), Identidad (7) | Hybrid Search cuádruple: HNSW + BM25 + SPLADE + GraphRAG 2-hop con fusión RRF normalizada. |
| 3. Selección | Trabajo (1), Episódica (2), Meta-Memoria (8) | `FastGate` pre-LLM, deduplicación en 0.08 ms, filtrado MMR y presupuesto de tokens. |
| 4. Evolución | Episódica (2), Semántica (3), Procedimental (4) | Consolidación nocturna (`memory_dream()`), poda sináptica REMem y absorción de patrones a playbooks. |
| 5. Gobernanza | Confianza (6), Temporal (5) | Cuotas multinivel, cripto-olvido formal (Soft/Hard/Certified) y linaje bitemporal inmutable. |
| 6. Seguridad | Confianza (6), Identidad (7), Trabajo (1) | Cifrado AES-256-GCM, cuarentena de inyecciones (`TrustGate`) y aislamiento estricto de namespaces. |

**Comparativa declarada del parent** (VantaDB vs. stack fragmentado Pinecone + Neo4j + Redis + SQLite):

| Parámetro | VantaDB | Stack fragmentado |
|---|---|---|
| Consistencia transaccional | ACID end-to-end, WAL unificado, contenedor `.vanta` | Eventual; riesgo de desincronización grafo/vectores |
| Latencia del pipeline | `< 15 ms` en recuperación híbrida + selección | `> 120 ms` (saltos de red entre servicios) |
| Consolidación | `memory_dream()` nativo en background, coste 0 en hot-path | Scripts cron externos en Python |
| Cripto-olvido / GDPR | Purga en cascada simultánea (WAL, HNSW, BM25, grafo) | Scripts manuales por servicio, sin garantía sobre WALs externos |
| Huella de infraestructura | Binario único en Rust | 4-6 contenedores Docker orquestados |

## §1 Persistencia

Fuente: [Persistencia](https://app.notion.com/p/3dbd0445975681c5a6a1e621be45f717?pvs=204)

**Qué gobierna:** el contenedor `.vanta` y el Write-Ahead Log; la durabilidad ACID del resto del ciclo.

- **Contenedor único** (`src/storage/vfile.rs`): nodos, metadatos, vectores e índices en un solo espacio direccionable con mmap alineado a 64 bytes. `VFILE_VERSION = 2`; cada registro de nodo se encapsula en su propio sobre AEAD (ADR-0057 W3): `[u32 blob_len][12B nonce][ciphertext ‖ 16B auth_tag]`.
- **WAL v4** (`src/wal.rs`): v1 = operaciones base (Insert/Update/Delete/Checkpoint/Begin/Commit/Abort); v2 = two-phase commit con `Prepare { txn_id, op_count }` (RES-01); v3 = hash-chain tamper-evident (`prev_hash ‖ record_hash` SHA-256 desde `CHAIN_GENESIS = [0u8; 32]`, con `record_hash = SHA-256(prev_hash ‖ len ‖ payload ‖ crc32c)`); v4 cifrado: `[u32 ct_len][u32 crc32c(ct)][12B nonce][ct ‖ 16B tag][32B prev_hash][32B record_hash]`.
- **Auditoría sin clave:** CRC32C y hash-chain se computan sobre el texto cifrado, así `vanta-cli verify` comprueba la integridad secuencial del WAL sin la clave de descifrado.
- **Group Commit** (tabla de la fuente):

| Parámetro | Valor por defecto | Justificación declarada |
|---|---|---|
| Ventana temporal | 2 ms | Cota máxima de espera para acumular commits concurrentes |
| Tamaño de lote | 64 operaciones | Dispara `fsync` inmediato antes de agotar la ventana |
| Throughput con fsync | `> 500 ops/s` | Escalabilidad en NVMe local sin comprometer durabilidad |
| Modo single-op sync | opcional | Latencia síncrona `< 3 ms` por operación |

- **Recuperación ARIES** (verificada por la fuente en `tests/wal_resilience.rs`): análisis desde el último checkpoint, redo «repeating history» validado por CRC32C y hash-chain, undo atómico de transacciones no comprometidas → estado consistente garantizado.
- **Snapshots atómicos:** copy-on-write sin bloquear lecturas; manifest con SHA-256 y marca `recorded_at_ms` para backup/replicación a S3/GCS.
- **Comparativa declarada** contra SQLite/libSQL y Chroma/LanceDB: archivo único (vs. directorio fragmentado), hash-chain nativo (vs. WAL sin él), auditoría sobre ciphertext, mmap SIMD de 64 bytes (vs. páginas genéricas de 4 KB / chunked column storage).

**Puente técnico:** D5 durabilidad y el punto de commit de `put`. Véase [MGR-03](./mgr-03-governance-dimensions.md) §2.1 (etapa 19 `commit_record` → WAL + KV + HNSW) y §3 (fallo parcial pre/post-commit). Cifrado: [ADR-0057](../architecture/adr/ADR-0057-encryption-at-rest.md).

## §2 Recuperación

Fuente: [Recuperación](https://app.notion.com/p/3dbd04459756811380acf01a819d379b?pvs=204)

**Qué gobierna:** cómo se trae evidencia de vuelta (4-way retrieval) y cómo se fusiona.

- **Denso HNSW:** grafos multicapa en memoria mapeada con SIMD (AVX2/NEON), `ef_search` adaptativo, poda heurística y bitmask dinámico para filtrado en caliente (`InFilter`); dimensiones 384d/768d.
- **Léxico BM25:** implementación nativa en `src/text_index.rs` sin Lucene/JVM; tokenización multilingüe, índice invertido persistido en `.vanta`, operadores booleanos exactos (`AND`, `OR`, `NOT`, frases).
- **Disperso SPLADE:** expansión de términos para jerga técnica, acrónimos y entidades que se diluyen en denso.
- **Asociativo GraphRAG 2-hop** (`src/graphrag/retrieve.rs`): expande candidatos por `RELATES_TO`, `CAUSED_BY`, `DERIVED_FROM` hasta 2 saltos, cota `max_degree_per_node = 128` contra supernodos y eliminación de N+1 consultas agrupando vecinos en una pasada.
- **Fusión RRF normalizada:** `RRF(d) = Σ_m w_m / (k + r_m(d))`, `k = 60`; normalización Min-Max a `[0.0, 1.0]` que permite modular por el `trust_score` de procedencia (D6) y penalizar matemáticamente lo no verificado o en cuarentena. Después, cross-encoder reranking.
- **Bitemporal nativo `AS OF`:** la cláusula baja al optimizador físico (`src/planner.rs`), no es post-procesado; el escaneo descarta en O(1) nodos fuera de `[valid_at_ms, invalid_at_ms)`.
- **Comparativa declarada** vs. Pinecone/Qdrant (solo denso + metadatos) y LlamaIndex/LangChain (RAG ingenuo con scripting): pipeline integrado de 4 vías, RRF compatible con trust, grafo 2-hop nativo, `AS OF` en índice.

**Puente técnico:** D3 ranking + filtros D5/D6. Véase [MGR-03](./mgr-03-governance-dimensions.md) §2.2 (filtros de `search` y asimetría de ranking), §1.3 (GraphRAG como pipeline aparte) y §1.6 (umbral de confianza).

## §3 Selección

Fuente: [Selección](https://app.notion.com/p/3dbd0445975681e9bba1c548108d8d0e?pvs=204)

**Qué gobierna:** qué entra al prompt (admisión, diversidad, presupuesto) antes de invocar al LLM.

- **`FastGate`** (`src/sdk/api/memory.rs`, `src/utils/duplicate_prevention.rs`): filtro Bloom con XxHash64 O(1) (`< 10 µs`) + banding por similitud coseno, latencia total `< 0.1 ms` (promedio 0.08 ms):

| Banda coseno | Acción declarada |
|---|---|
| `≥ 0.92` | Duplicado semántico → `NOOP`: no crea nodo; incrementa `access_count` y refuerza retención Ebbinghaus (`+0.05`). |
| `0.78 .. 0.92` | Evolución incremental → `MergePolicy::Supersede`: registra el nuevo y apunta el anterior con `superseded_by` (trazabilidad bitemporal). |
| `< 0.78` | Novedad semántica → `ADD` a L1 EpisodicStore. |

- **MMR** (`src/sdk/search/mmr.rs`, norma WIRE-08): `MMR(d) = argmax_{d_i ∈ R∖S} [ λ·Rel_norm(d_i) − (1−λ)·max_{d_j ∈ S} Sim_cos(d_i, d_j) ]`, con `DEFAULT_FETCH_MULTIPLIER = 5` (5×–10×), techo `MAX_MMR_CANDIDATES = 16.384` contra cálculos O(K×N) patológicos, `λ = 0.7` por defecto y normalización Min-Max previa que homogeneiza RRF (~1/60) con coseno (~1.0).
- **Presupuesto de tokens:** límite estricto por sección (ejemplo de la fuente: 2.048 tokens), corte en frontera de memoria atómica, «jamás truncando un texto a mitad de frase».
- **Reordenamiento perimetral** contra *Lost-in-the-Middle*: los más relevantes en los bordes, `Top1 → Top3 → … → Top4 → Top2`.
- **Comparativa declarada** vs. Mem0 y LangChain/LlamaIndex: gating pre-LLM en Rust (vs. llamada a LLM `> 800 ms` / inexistente), banding tripartito (vs. umbral binario o `top_k` simple), MMR determinista nativo, reordenamiento perimetral nativo.

**Puente técnico:** D6 admisión + D1 contexto. Véase [MGR-03](./mgr-03-governance-dimensions.md) §2.2 (MMR como selector de ranking *después* de los filtros de dimensión), §1.1 (D1 trabajo) y §1.6. La misma banda `0.78..0.92` aparece en el ámbito 8 de [DOC 1](./gobernanza-10-ambitos.md) como zona de conflicto.

## §4 Evolución

Fuente: [Evolución](https://app.notion.com/p/3dbd04459756810e8d2ce0d498415dfe?pvs=204)

**Qué gobierna:** consolidación en reposo (dreaming), resolución de contradicciones y olvido selectivo.

- **Dreaming Engine (MEM-61)** en `vanta-memory/src/core/dream/mod.rs`, worker en segundo plano (*sleep-time tiering*, inspirado en MemGPT 2.0/Letta) que corre con `idle >= idle_threshold_ms`.
- **Invariantes declarados:** (1) jamás muta `l1/<session>` en caliente; escribe en el namespace aislado `dream/<session>/<run_id>`; (2) `run_id` = hex truncado de 16 caracteres de UUIDv7; (3) degradación determinista sin LLM (trait `Dreamer`): dedup por hash, contradicciones por prioridad temporal y tablas de fechas relativas.
- **Promoción en dos fases:** `plan_promotion()` (dry-run, `dry_run: true`) y `promote_dream_run()` idempotente, solo tras gate de calidad o aprobación del supervisor.
- **Contradicciones:** SCD Type 2 (`invalid_at_ms = now`, `superseded_by = new_record_id`) más `mark_contradiction()` con `ContradictionProvenance`, para que el agente no oscile entre respuestas opuestas.
- **Poda sináptica (REMem):** `R(t) = e^(−t / (S · (1 + 0.1 · access_count)))`; cada acceso suma `+0.05` a `S`; se archiva o purga lo que tiene `R(t) < 0.15`, sin enlaces entrantes y más de 30 días de inactividad.
- **Comparativa declarada** vs. Mem0, Letta/MemGPT y LangChain Memory: aislamiento en `dream/` (vs. mutación in-place), dry-run obligatorio, degradación sin LLM, poda Ebbinghaus con refuerzo.

**Puente técnico:** D8 meta + D5 supersesión + D3 consolidación. Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.8 (D8 corre offline, fuera de `put`/`search`), §1.5 y [MGR-09](./MGR-09-retention-policy.md) (retención). Placement: la política es de `vanta-memory` según [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md).

## §5 Gobernanza (área)

Fuente: [Gobernanza (área)](https://app.notion.com/p/3dbd04459756818d8ac9c9b683545adb?pvs=204)

**Qué gobierna:** aislamiento multi-tenant, recursos, derecho al olvido y cumplimiento normativo.

- **Namespaces:** cada agente/tenant opera en su `Namespace`; el planificador inyecta el prefijo como predicado invariable de partición, así HNSW y KV filtran datos ajenos en tiempo de ejecución.
- **`MemoryGovernor`** (`src/memory_governor.rs`): `memory_limit` (techo en bytes), `target_ratio = 0.75`, `low_water_mark = 90% de target` (~67.5%, escrituras a máxima velocidad), `high_water_mark = 100% de target` (75%, dispara evicción en background) y guardia de admisión `OLD-21` en `src/executor.rs` que rechaza planes cuyo `estimated_bytes` exceda la cuota.
- **Cripto-olvido `forget()`** en tres modos:

| Modo | Efecto declarado |
|---|---|
| `SOFT` | `invalid_at_ms = now`: invisible para consultas, preserva la traza para auditoría. |
| `HARD` | Poda en KV-Store, tombstone en HNSW y BM25, frame tombstone en WAL. |
| `CERTIFIED` | Erradicación 100% en L1/L2/L3, grafo y sobreescritura en `.vanta`; emite `PurgeCertificate` SHA-256. |

- **`PurgeCertificate`:** `purged_record_id`, `merkle_root_before`, `merkle_root_after`, `timestamp_utc`; la fuente lo presenta como prueba legal ante auditorías GDPR/CCPA/HIPAA.
- **EU AI Act:**

| Artículo | Requisito | Implementación declarada |
|---|---|---|
| Art. 12 (logging) | Trazabilidad ininterrumpida | `audit.jsonl` append-only con Merkle y SHA-256 por acción (inserción, actualización, consolidación, borrado). |
| Art. 50 (transparencia) | Explicabilidad y etiquetado | `ConfidenceRecord` por nodo con `source`, `source_model` y `trust_score`. |

- **Comparativa declarada** vs. Weaviate/Qdrant y Redis Stack/Mem0: watermarks duales + guardia CBO (vs. límites de Docker/OS o TTL/LRU), olvido tripartito auditable (vs. `DELETE` simple), certificado Merkle nativo, cumplimiento EU AI Act nativo (vs. logging externo).

**Puente técnico:** D5/D6 más las cuotas de namespace. Véase [MGR-03](./mgr-03-governance-dimensions.md) §2.1 (etapa 10, cuota de namespace) y §1.6; placement de la política en [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md); cifrado y shredding en [ADR-0057](../architecture/adr/ADR-0057-encryption-at-rest.md).

## §6 Seguridad (área)

Fuente: [Seguridad (área)](https://app.notion.com/p/3dbd04459756811fa25afc3bb6e4211e?pvs=204)

**Qué gobierna:** confidencialidad en reposo y contención de ataques de inyección de memoria.

- **Cifrado granular ADR-0057** (`src/crypto.rs`, `src/storage/vfile_crypto.rs`): master key (Env | File | Command) → HKDF-SHA256 con salt → KEK → registry de DEKs → 4 caminos cifrados con sobres AEAD: WAL v4, segmentos VantaFile v3 (`VFILE_ENCRYPTED_VERSION = 3`), imagen HNSW v9 y KV (`kv_crypto.rs`, incluido el índice invertido BM25). Todos los buffers y claves implementan `Zeroize` (cero residuo en RAM al salir de scope).
- **TrustGate & Quarantine** (verificado por la fuente en `vanta-memory/tests/memg10_trust_gate.rs`): un canal verificado/interno entra como `TrustClass::Trusted`; una fuente externa (web, chat, documento) entra como `TrustClass::Tainted` directo a cuarentena, donde la `InjectionPolicy` aplica `trust_score < 0.40`, prohíbe ejecución de tools, prohíbe promoción a L2/L3 y exige validación de supervisor.
- **Defensas declaradas contra vectores SOTA:**

| Vector | Mecánica (fuente) | Contramedida declarada |
|---|---|---|
| MINJA | Inyección oculta en transcripciones/documentos recuperados por RAG | `TrustGate` marca `Tainted`; envoltorios de aislamiento; no puede activar disparadores procedimentales. |
| AgentPoison | Corrupción gradual de la base semántica con recuerdos sintéticos | `FastGate` detecta desviaciones; `memory_dream()` exige dry-run (`plan_promotion`) antes de promover a L2/L3. |
| MemoryGraft | Sustitución fraudulenta de entidades/credenciales | Verificación de firma criptográfica en el linaje de entidades (`LABEL_DERIVED_FROM`) y marcas bitemporales inmutables con SHA-256 encadenado. |

- **Comparativa declarada** vs. Pinecone/Qdrant Enterprise y Mem0/LlamaIndex: cifrado at-rest granular de 4 caminos con `epoch ‖ cnt` (vs. cifrado de volumen cloud o genérico), auditoría sin clave privada, `Zeroize` obligatorio (vs. GC de Python con fugas en RAM), cuarentena nativa `Trusted`/`Tainted` (vs. almacén pasivo).

**Puente técnico:** D6 confianza/cuarentena. Véase [MGR-03](./mgr-03-governance-dimensions.md) §1.6 (campos de cuarentena, `TrustClass`, `InjectionPolicy` en `auto_recall.rs`, `AbstentionReason::AllQuarantined`) y §2.1 (etapas 2, 14, 18). Cifrado: [ADR-0057](../architecture/adr/ADR-0057-encryption-at-rest.md).

## §7 Puente con la vista técnica

La vista técnica por dimensión (qué implementa hoy cada D1-D8, precedencia medida en `put`/`search`, fallo parcial) está en [MGR-03](./mgr-03-governance-dimensions.md); el placement core/memoria/MCP en [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md). Esta tabla es una **correspondencia editorial de este doc**, no una tabla de las fuentes:

| Área del ciclo de vida | Dimensiones más cercanas en MGR-03 | Secciones de MGR-03 |
|---|---|---|
| 1. Persistencia | D5 (durabilidad/commit), todas | §2.1, §3.1 |
| 2. Recuperación | D3 ranking, D5/D6 filtros | §2.2, §1.3, §1.6 |
| 3. Selección | D1 contexto, D6 admisión | §2.2, §1.1, §1.6 |
| 4. Evolución | D8 meta, D5 supersesión, D3 | §1.8, §1.5, §1.3 |
| 5. Gobernanza | D5/D6, cuotas de namespace | §2.1, §1.5, §1.6 |
| 6. Seguridad | D6 confianza/cuarentena | §1.6, §2.1 |

## §8 Fuentes

Todas leídas completas el 2026-12-22 vía Notion MCP:

| ID | Título | URL |
|---|---|---|
| `3dbd044597568130b282d08c3fb83140` | Las 6 áreas del ciclo de vida (parent) | https://app.notion.com/p/3dbd044597568130b282d08c3fb83140 |
| `3dbd0445975681c5a6a1e621be45f717` | Persistencia | https://app.notion.com/p/3dbd0445975681c5a6a1e621be45f717 |
| `3dbd04459756811380acf01a819d379b` | Recuperación | https://app.notion.com/p/3dbd04459756811380acf01a819d379b |
| `3dbd0445975681e9bba1c548108d8d0e` | Selección | https://app.notion.com/p/3dbd0445975681e9bba1c548108d8d0e |
| `3dbd04459756810e8d2ce0d498415dfe` | Evolución | https://app.notion.com/p/3dbd04459756810e8d2ce0d498415dfe |
| `3dbd04459756818d8ac9c9b683545adb` | Gobernanza (área) | https://app.notion.com/p/3dbd04459756818d8ac9c9b683545adb |
| `3dbd04459756811fa25afc3bb6e4211e` | Seguridad (área) | https://app.notion.com/p/3dbd04459756811fa25afc3bb6e4211e |

Páginas inaccesibles: ninguna.
