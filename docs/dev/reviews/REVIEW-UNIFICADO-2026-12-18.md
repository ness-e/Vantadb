---
title: Review unificado de VantaDB (2026-12-18)
kind: review
status: active
description: "Síntesis única de los 69 reviews de docs/dev/reviews: 1.338 afirmaciones validadas contra el código actual (HEAD 58ce7c2d3, workspace 0.10.0). Consolida duplicados y deja solo lo que sigue aplicando."
tags: [vantadb, review, audit, unificado]
---

# Review unificado de VantaDB

> **Fecha de validación:** 2026-12-18 · **HEAD:** `58ce7c2d3` · **Workspace:** `0.10.0` (`Cargo.toml`) · **Último tag:** `v0.9.0`
>
> Este es el único review vivo de `docs/dev/reviews/`. Los 69 documentos originales quedaron
> sintetizados aquí y migrados a Notion (ver §9). Cada ítem se contrastó contra el código
> actual, no contra lo que decía el review.

---

## §1 Resumen ejecutivo

**Veredicto:** el proyecto está en mejor estado del que describen los reviews antiguos: la
mayoría de los hallazgos ya se corrigieron (595 de 1.338). Pero quedan focos estructurales
reales, y varios son de durabilidad de datos, no cosméticos:

1. **Durabilidad:** el checkpoint puede avanzar por delante del fsync real del vector store
   (`mmap.flush()` no es fsync) → pérdida silenciosa ante power-loss, no ante `kill -9`.
2. **Durabilidad:** la suite de recuperación (WAL, crash injection, durability recovery) sigue
   fuera del gate de PR: una regresión de WAL mergea verde.
3. **Concurrencia:** `insert_lock` global serializa toda escritura; el read-lock del vector
   store se retiene durante toda la búsqueda HNSW (ERR-035).
4. **Motor:** actualizar un vector no recablea el grafo HNSW; las representaciones
   Binary/Turbo no se pueden puntuar en búsqueda (NaN).
5. **Validación:** el path IQL del engine no valida dimensión ni finitud de vectores (la
   validación es propiedad del SDK, no del sistema).
6. **Cifrado:** el envelope del VantaFile sigue siendo por nodo (1 AEAD por candidato); el
   p99 cifrado sigue +43,2 % sobre el gate del 15 % tras el Paso 0. La feature es opt-in
   fuera de `default`, decisión documentada en ADR-0057.
7. **Contrato publicado:** la documentación (incluido el corpus de Notion) describe
   mecanismos que no existen en el código (SPLADE, TrustGate, TemporalIndex, ProceduralStore…),
   y convive con versiones desalineadas (0.9.x en docs vs 0.10.0 en el workspace).
8. **Superficie:** los bindings no están a la par (cognitivo solo en Node; nativo ~30 métodos
   vs ~45 WASM; `index.d.ts` con `any`), y npm no tiene paquetes por plataforma.
9. **Proxy:** SSE sin tope de memoria, cache sin identidad de usuario, rate-limit keyeado por
   campos del cliente y fail-open ante tres 429.
10. **Gobernanza:** el certificado de purga no está firmado (self-hash) y la verificación Merkle
    es manual; el borrado certificado es lógico y no cubre backups/WAL.

---

## §2 Método

- Se leyeron **íntegros** los 69 `.md` de `docs/dev/reviews/` (más los JSON/TXT de baseline).
- Cada afirmación verificable se extrajo como ítem y se contrastó contra el árbol actual con
  `codegraph_explore`, `grep`, `read` y mediciones del shell. `docs/dev/Backlog.md` y
  `docs/dev/avance/` se usaron solo como pista: la evidencia final es código actual o su
  ausencia comprobada.
- Estados: **VIGENTE** (sigue en el código) · **RESUELTO** (corregido) · **OBSOLETO** (ya no
  aplica: módulo/fichero/decisión eliminada) · **NO DETERMINABLE** (requiere ejecución,
  hardware, red, API de GitHub o decisión humana).
- Veredictos sobre la afirmación: **CONFIRMADA** · **MATIZADA** · **CORREGIDA** (el review se
  equivocaba) · **NO VERIFICABLE**.
- Un mismo hallazgo citado por varios documentos aparece **una vez**, con todos sus ids de
  origen.

---

## §3 Cifras

| Grupo de origen | Ítems | VIGENTE | RESUELTO | OBSOLETO | NO DETERMINABLE |
|---|---:|---:|---:|---:|---:|
| A · Campaña auditoría 2026-10-20 (15 docs) | 262 | 63 | 143 | 15 | 41 |
| B · Subagentes 2026-10-20 (7 docs) | 187 | 57 | 118 | 6 | 6 |
| C · Huecos 2026-10-21 + cifrado (7 docs) | 143 | 28 | 90 | 8 | 17 |
| D1 · Auditorías diciembre docs/anexos/Notion (3 docs) | 142 | 95 | 13 | 5 | 29 |
| D2 · Auditorías diciembre resto (5 docs) | 163 | 98 | 40 | 1 | 24 |
| E · Históricos, certificaciones, plan unificado (10 docs) | 265 | 49 | 102 | 23 | 91 |
| F · Reviews por módulo (14 docs) | 176 | 58 | 89 | 7 | 22 |
| **Total** | **1.338** | **448** | **595** | **65** | **230** |

Lectura: ~45 % de lo auditado ya está cerrado; ~33 % sigue vivo (incluye hechos informativos,
no solo defectos); ~17 % no se puede decidir sin ejecutar o sin decisión humana.

---

## §4 Lo que sigue aplicando (lista unificada)

> Todas las filas son VIGENTES. `parcial` = hay parte corregida y parte viva. La columna
> *Origen* lista los ids de los informes originales (agrupados y deduplicados).

### §4.1 Durabilidad, almacenamiento y concurrencia

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-01 | **El checkpoint persiste `checkpoint_seq` después de `mmap.flush()`, que no es fsync**: el vector store puede no estar en disco cuando el checkpoint avanza | P0 | `src/storage/engine/maintenance.rs:60-73,96-111` · `src/storage/vfile.rs:1514-1522` · `src/storage/vfile_mmap.rs:155-157` ("this is not an fsync") | D2-065 | `sync_data()` por vector store + fsync del directorio antes del checkpoint; test con power-loss real |
| U-02 | **`SyncMode::Never/Periodic` sin aviso**: la garantía "nunca ACK antes de fsync" es condicional; `Never` no sincroniza y `Periodic(128)` admite perder lotes | P1 | `src/config.rs:508` · `src/wal.rs:1137,1140-1156` | D2-066 | Matriz de garantías en docs + `warn!` al abrir con `Never` sobre backend persistente |
| U-03 | **Compactación Fjall no crash-atómica**: swap fichero a fichero sin fsync del directorio padre; coste O(DB) en RAM bajo el write lock (la ventana de panic ya se mitigó con `SwapGuard` + `catch_unwind`) | P1 | `src/backends/fjall_backend.rs:341-410,704-714` | D2-067 (mitigación: D2-048, D2-104) | Swap por directorios completos + chaos test matando durante `compact()` |
| U-04 | **`insert_lock` global serializa toda escritura** (insert, delete, batch, flush, `compact_wal`, snapshot, vacuum). Es también el SPOF de escritura | P1 | `src/storage/engine/mod.rs:434` · `src/storage/engine/insert.rs:247-269` · `maintenance.rs:177-190,555,627,997,1021` | D2-031 · D2-068 · D2-077 · D1-107 · E-155 | Acortar la sección crítica; sharding por partición |
| U-05 | **ERR-035: el read-lock del vector store se retiene durante toda la búsqueda HNSW**; las inserciones esperan al write | P1 | `src/physical_plan/vector.rs:219-220` | D1-106 | Reducir el lock a la fase de lectura mínima |
| U-06 | **Doble implementación de recovery WAL** (`ShardedWal::recover` marcada dead-code vs `StorageEngine::recover_state`) y `read_only` no reproduce el WAL | P1 | `src/wal_sharded.rs:632-633` · `src/storage/engine/init.rs:678,628` | D2-069 | Eliminar la redundante y decidir/testear la semántica de `read_only` |
| U-07 | **El WAL rota pero nunca se purga**: crecimiento de disco indefinido con historia ya aplicada | P1 | `src/wal_sharded.rs:727-739` ("no WAL bytes are freed here") | D2-076 | Borrado post-checkpoint durable con retención |
| U-08 | **Techo de registro WAL en disputa**: un validador encuentra escritores sin tope (`postcard::to_allocvec`) y lectores con corte a 10 MB; otro no encuentra ese techo hoy | P1 · por confirmar | `src/wal.rs:983,1417` (escritura) · `:1647,2233,2529` (lectores, según B) | B-023 · A-043 (discrepan) | Unificar un `MAX_WAL_RECORD_BYTES` escritor/lector y distinguir "oversized" de "corrupto" |
| U-09 | **`scan()` materializa particiones completas** bajo el `RwLock` del backend, sin paginación | P2 | `src/backends/fjall_backend.rs:560-602` · `src/backend.rs` (trait devuelve `Vec`) | D2-050 · D2-073 | Iterador con cursor y límites duros |
| U-10 | **Núcleo monolítico y god files crecientes**: un crate con ~74 módulos; 17 ficheros de `src/` >2.000 líneas (`sdk/api/memory.rs` 7.062, `wal.rs` 4.910, `config.rs` 4.029, `executor.rs` 3.448, `vfile.rs` 3.406…) | P2 | `src/lib.rs` · `src/storage/engine/mod.rs` (29-30 campos) | D2-051 · D2-074 · D2-163 · E-149 · E-176 · E-177 · A-192 · D1-110 · F-037 | Extraer crates internos y partir por subdominio; gate `cargo modules --acyclic` |
| U-11 | **Recovery todo-o-nada**: un tail truncado en un shard aborta el open de toda la BD (fail-closed deliberado, salvage opt-in) | P2 · decisión | `src/wal_sharded.rs:74-118,288-320` | D2-046 | Decisión de producto (mantener o salvage por defecto) |
| U-12 | **Errores de backend aplanados** a `Error::Io(other(String))`; se pierde la cadena y el código tipado | P2 | `src/backends/fjall_backend.rs:564,592` | D2-070 | Mapear a `Error::Backend` con `with_source` |
| U-13 | **Recuperación de poison en locks std sin log ni métrica** | P2 | `src/sync_ext.rs:22,26,37` | D2-075 | `tracing::error!` + contador |
| U-14 | **Sin `fs2`, el lock multi-proceso desaparece en silencio** (`Ok(())`) | P1 | `src/storage/engine/init.rs:366-383` | D2-072 | Fallar con error accionable fuera de InMemory/read_only |
| U-15 | **`commit_transaction` aplica operaciones antes de escribir el marcador `Commit`**; no hay prueba universal de crash-consistency | P1 | `src/storage/engine/txn.rs:344,358-416,505-506` | E-020 · E-018 | Tests de crash por cada `SyncMode`; oracle externo |
| U-16 | **`flush()` no rota el WAL**: trunca in situ sin reiniciar ordinal/cadena (solo `compact_wal` rota) | P2 | `src/storage/engine/maintenance.rs:96-110,185-194` · `src/wal.rs:1054-1139` | C-110 | Rotar en flush al superar umbral |
| U-17 | **Rollover del epoch del nonce** en el hot path bajo lock de shard (prácticamente inalcanzable: 2^32 envelopes) | P3 | `src/crypto/registry.rs` (mecanismo documentado) | C-130 | Documentar el techo |
| U-18 | **SEC-MMAP-UB diferido sin re-evaluación**: slices mmap no reinterpretables (`MmapFull`) | P1 | `src/index/distance/mapper.rs:162,205` | D1-108 | Re-evaluar el UB antes del próximo release |
| U-19 | **`unsafe` sin invariante `// SAFETY:`** en `src/utils/confidence_metrics.rs` (producción) y en un test; el resto está bien documentado (78 bloques) | P2 | `src/utils/confidence_metrics.rs` · `src/storage/engine/tests/read_only.rs` · `src/storage/vfile.rs:887,893` (`unsafe impl Send/Sync`) | A-177 · A-188 · A-259 · D1-113 | Documentar el invariante y justificar los `unsafe impl` |
| U-20 | **Fjall `get()` copia el valor** (`slice.to_vec()`) | P2 | `src/backends/fjall_backend.rs:429-434` | D1-112 | Devolver el slice prestado si la API lo permite |
| U-21 | **La estimación de 128 B del WAL subestima los vectores** | P2 | `src/wal.rs:1052` | D1-111 | Estimar por tamaño real del payload |
| U-22 | **Lectura sin cota de `.vanta.lock` y cast de PID** | P3 | `src/storage/lock.rs:119,104` | D2-108 | `take(64 KiB)` y `i32::try_from(pid)` |
| U-23 | **`from_raw_parts` Binary sin `checked_mul`** y SAFETY que asume copia LE | P2 | `src/storage/ops.rs` (sin `checked_mul`) | D2-107 | `checked_mul` + `zerocopy` |
| U-24 | **Cap anti-OOM de postcard (128 MiB) solo en node payloads**: `text_index`, `version_history` y el length-prefix del WAL sin cap | P2 | `src/storage/ops.rs:33,41-55` · `src/text_index.rs:1071` | D2-103 | Rutear los 3 sitios por el deserializador con cap |
| U-25 | **Layout de shards inferido escaneando el directorio** (`{stem}.shard{n}{ext}`) | P2 | `src/wal_sharded.rs:34-59,199,695` | D2-078 | Sidecar firmado o layout versionado |

### §4.2 Índices y búsqueda

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-26 | **Actualizar un vector no recablea el grafo HNSW**: `validate_node` sobrescribe datos y `add` devuelve `Ok` sin tocar vecinos → recall degrada en silencio | P1 | `src/index/graph/core.rs:355-371,396-408` | D2-079 | `remove_node` + `insert_hnsw` en update, con test de recall |
| U-27 | **Binary/Turbo inalcanzables en búsqueda**: la query cuantizada nunca se pasa y `calculate_similarity` da NaN | P1 | `src/index/search/nearest.rs:22-23,50-51` · `src/index/distance/mapper.rs:174-191` | D2-080 | Cablear la query cuantizada o retirarlas del enum |
| U-28 | **Poda HNSW sin heurística de diversidad** ("Simple top-M"); el README afirma un loop que no existe | P2 | `src/index/search/neighbors.rs:9` | D2-081 · D2-091 | Implementar como opción y medir con `hnsw_recall_ef` |
| U-29 | **Layout de memoria hostil a caché**: `DashMap<(u128, usize), NeighborVec>`, ids `u128`, lookup hash por expansión | P2 | `src/index/neighbor_index.rs:18-26` | D2-082 | CSR con ids densos `u32` + tabla id→slot |
| U-30 | **`ef_search` no se expone por request** y `auto_tune` es un estático global compartido entre instancias | P2 | `src/index/search/nearest.rs:131-137` · `src/index/auto_tune.rs:3` | D2-083 | `ef_search: Option<usize>` en el request y auto-tune por instancia |
| U-31 | **IVF/SCANN: rebuild perezoso bajo Mutex** cuando cambia `node_count`; `nlist=√n`, `nprobe` fijo, sin PQ | P1 | `src/index/search/alternate.rs:30-60,89-120,47` | D2-039 · D2-084 | Build explícito o merge incremental; o marcar experimentales |
| U-32 | **Coste de `repair_orphan_links`** (~320 M checks a 10 M nodos) no medido (el delete ya usa reverse index, FIND-1040) | P2 | `src/index/neighbor_index.rs:268-303` | D2-085 | Medir si los workloads delete-heavy importan |
| U-33 | **Flat scan materializa y ordena todos los scores** (`sort_unstable_by` completo) con `flat_threshold: 10k` | P1 | `src/index/flat.rs:50,79` · `src/config.rs:517` | D2-118 · D2-087 | Heap acotado de tamaño `top_k` durante el scan |
| U-34 | **Reserva por `top_k` sin clamp en el path HNSW**: `visited.reserve(ef.max(top_k)*3)`. El clamp existe en `sdk/search/page.rs` pero no cubre esta reserva | P2 | `src/index/search/nearest.rs:163` · `src/sdk/search/mod.rs:243` | B-024 · A-044 · D2-120 | Clampar junto al check de 0 y reusar buffers |
| U-35 | **Espacio de score divergente en el path refine**: refine puntúa siempre coseno; el ANN usa la métrica del índice (negativa con Euclidean) y `min` se valida en `[0,1]` → `min` no matchea con índice euclídeo | P1 | `src/physical_plan/vector.rs:342-347` · `src/index/search/nearest.rs:214-219` · `src/parser/grammar.rs:104-110` | C-005 (la escala flat↔HNSW sí se unificó: A-041, B-021) | Unificar el espacio de score de ambos caminos o documentar `min` por métrica |
| U-36 | **Bitset de filtro = Bloom de 64 bits** (hash FNV-1a); el techo `u32` queda documentado con `debug_assert`. Ya no se usan ids de 128 bits como posición | P2 · techo documentado | `src/node/bitset.rs:74-87` · `src/sdk/serialization/mod.rs:134-144` | A-042 · B-022 · C-057 | Ampliar el espacio si el hash crece |
| U-37 | **`graphrag_bench` bloqueado por stack overflow** en la fase de query (incluso con 20 nodos/8 aristas) y registrado como `[[example]]` dentro de `benchmarks/` | P1 | `benchmarks/graphrag_bench.rs:26` · `Cargo.toml:628-629` | F-023 · F-024 | Root-cause del overflow; mover a `examples/` o registrar como bench |
| U-38 | **Contraste docs-código del motor**: el README da IVF/DiskANN/ScaNN fuera del producto hasta 1.0 pero el código los rutea (DiskANN→HNSW en `alternate.rs:171`), y afirma cosas que no existen | P2 | `src/index/search/alternate.rs:171` · `src/index/search/neighbors.rs:9` | D2-091 | Corregir README o documentar el freeze |

### §4.3 Query engine e IQL

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-39 | **El path IQL no valida dimensión ni finitud de vectores**: NaN o dim incorrecta entran al índice y la query con mismatch da 0 resultados silenciosos (la validación vive solo en el SDK) | P1 | `src/physical_plan/vector.rs:194-234` · `src/sdk/api/memory.rs:198-220` · `src/sdk/serialization/mod.rs:261` | E-140 · E-171 · E-159 | Validador canónico en el boundary del engine |
| U-40 | **El plan IQL no puede expresar los filtros del contrato del SDK** (`exclude_superseded`, `valid_window`, `min_confidence`, `include_quarantined`) → `db.query` devuelve registros que `db.list`/`db.search` ocultan | P1 | `src/query.rs:109-146` · `src/sdk/search/page.rs:420-480` · `src/executor.rs:454-472` | C-072 | Añadir sintaxis o documentar el subconjunto |
| U-41 | **`SELECT` y `FROM` divergen sobre el mismo dato**: el filtro de baja confianza de `SemanticSummary` corre en `execute_query` pero no en `execute_select` | P1 | `src/executor.rs:454-461` vs `:465-472` | C-079 | Compartir el pipeline post-plan |
| U-42 | **`PROFILE keyword/vector` descarta condiciones del WHERE en silencio** | P2 | `src/planner.rs:460-466` · `docs/api/IQL.md:362` | C-023 | Documentado; decidir si debe avisar |
| U-43 | **`LIMIT` topado por la ventana ANN**: la ventana es `4×LIMIT` clampeada a `[16,4096]`; `LIMIT > 4096` no crece | P3 | `src/planner.rs:79-85` · `src/physical_plan/vector.rs:109-112` | C-022 | Documentar el techo o subir el clamp |
| U-44 | **`AS OF` dentro de subquery se rechaza explícitamente** (los subplanes no llevan `as_of`) | P3 · decisión | `src/parser/grammar.rs:561-565` | C-021 | Funcionalidad nueva si se quiere soportar |
| U-45 | **`_owner_role` no tiene ningún escritor** en `src/`: `ROLE "user"` sobre base sin etiquetar poda todo (ahora con aviso) y la decisión A/B/C sigue siendo del owner | P1 · decisión | `src/executor.rs:293-321,987-1001,1522-1636` · `docs/api/IQL.md:119` | C-066 · C-119 | Decisión semántica del owner (A podar / B pasar / C error) |
| U-46 | **`WITH TEMPERATURE` sin efecto observable si no hay `SIGUE`**: `Traverse` se ignora en el planner (el no-op ya no es silencioso) | P3 | `src/planner.rs:440-444` · `src/executor.rs:892` · `src/governor.rs:95,268-302` | C-076 | Implementar operador `Traverse` si se quiere efecto |
| U-47 | **Agregaciones avanzadas faltantes** (paginación de grupos, agregados sobre expresiones) | P2 | `src/parser/grammar.rs:619-653` · `src/physical_plan/aggregate.rs:32-44,346` | C-025 | Deuda funcional declarada |
| U-48 | **Sin fuzz ni property tests del parser** (los tests contractuales sí existen) | P2 | `src/parser/mod.rs:2011-2210,2244` | C-014 | Añadir un target de fuzz de `parse_statement` |
| U-49 | **Cobertura de tests de operadores físicos incompleta** (`PhysicalTextFilter`, join anidado, JOIN con WHERE cualificado vía parser) | P2 | `src/physical_plan/join.rs:303` (solo subquery) | C-080 | Medir con `cargo nextest`/coverage |
| U-50 | **`IQL.md` ubica el parser en `src/parser/mod.rs`**, pero la gramática está en `grammar.rs` + `lexer.rs` | P3 | `docs/api/IQL.md:11,729` | C-024 | Corregir las rutas |
| U-51 | **`full_vector_from_bytes` es público y asume mapping plaintext**; el nombre no lo advierte | P2 | `src/index_port.rs:98-114,317` | C-054 | Renombrar a `full_vector_from_plaintext_bytes` o encapsular |

### §4.4 Cifrado, gobernanza y seguridad

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-52 | **Coste del cifrado**: envelope del VantaFile por nodo (1 AEAD por candidato); p99 +43,2 % post-Paso 0 (gate 15 % superado); cold start +23,6 %; flush reescribe la imagen HNSW entera (un AEAD sobre todo el índice). El diseño de páginas de 64 KiB no se implementó | P1 · decisión | `src/storage/vfile.rs:126-128,93-105` · `src/storage/engine/maintenance.rs:57-73` · medición en `docs/dev/reviews/2026-10-21-w7-cifrado-coste.md:654` | C-103 · C-107 · C-134 · C-135 · C-136 · C-137 · C-140 · C-141 | Decisión del owner: implementar páginas o aceptar el coste documentado |
| U-53 | **Postura del cifrado en reposo**: `encryption` fuera de `default` (opt-in, ADR-0057 accepted). Los docs condicionan correctamente el claim (`.github/SECURITY.md` y `docs/user/operations/SECURITY.md:45-47`), pero `STORAGE_FORMATS.md` publica VantaFile cifrado v3/WAL v4 cuando el código es v4/v5 | P2 | `Cargo.toml:161,195` · `src/wal.rs:26,65,72` · `src/storage/vfile.rs:98` · `docs/api/STORAGE_FORMATS.md:27,44-45` | E-144 · E-173 · A-001 · B-122 · C-127 · D2-134 · D1-072 · D1-099 | Corregir `STORAGE_FORMATS.md` y pinear doc↔constantes con un test |
| U-54 | **WAL shipping rechaza bases cifradas**: la replicación de una base cifrada no funciona (rechazo explícito y testeado; enviar la clave por red quedó fuera de alcance) | P2 · decisión | `src/wal_shipping.rs:28-48,144-152,397-427` | C-131 | Diseño de clave en destino si se quiere replicación cifrada |
| U-55 | **El `PurgeCertificate` no está firmado**: `integrity` es un SHA-256 de sus propios campos, sin raíces Merkle; la verificación es manual (`vanta-cli verify`), sin fail-closed en el motor | P1 · gobernanza | `src/attestation.rs:104-130` · `src/cli_handlers/verify.rs:3,11` · `src/sdk/builder.rs:797,849` | D1-079 · D1-136 · D1-131 | Decidir firma + raíces Merkle y si el motor debe detenerse ante manipulación |
| U-56 | **El borrado certificado es lógico**: no prueba secure erase ni GDPR integral, y no cubre backups ni WAL archivado | P1 | `src/sdk/api/memory.rs:2988` (comentario) · `src/attestation.rs:104-130` | E-013 · D1-132 | Límite explícito en docs; decisión de producto sobre backups |
| U-57 | **El corpus documental describe mecanismos inexistentes**: SPLADE, cross-encoder, TrustGate, TemporalIndex, EntityNode, ProceduralStore, Playbook, EpisodicStore, SemanticStore, KnowledgeGraph, ConfidenceRecord, VantaValue, trust_score, recorded_at_ms, trace_lineage, PromptInjectionGuard, WorkingMemory, ContextCompressor, HnswIndex, BM25Index, BloomFilter, MemoryMessage | P1 · docs | grep sin coincidencias en `src/` y `vanta-memory/src`; reales: `ThreadStore` (`src/agentic/thread.rs:168`), `GraphRagPipeline` (`src/graphrag/pipeline.rs:7`), `SkillStore` (`src/skills.rs:72`), `assemble` (`vanta-memory/src/context_engine/engine.rs:110`) | D1-076 · D1-105 | Reescribir el corpus con nombres reales y estado existe/implícito/faltante |
| U-58 | **"Bitemporal nativo" es solo valid-time**: `valid_at_ms`/`invalid_at_ms` + `AS OF`; no hay eje transaction-time consultable | P2 · docs | `src/sdk/types/record.rs:468,473` · `src/executor.rs:455-471` | D1-077 | Añadir transaction-time o rebajar el claim |
| U-59 | **`mark_contradiction` fija `superseded_by` pero no `invalid_at_ms`** | P2 | `vanta-memory/src/core/record/lifecycle.rs:96-108` | D1-082 | Decidir si debe cerrar la ventana de validez |
| U-60 | **"Certificado en v0.10.0" es engañoso**: el workspace es 0.10.0 pero el tag más reciente es v0.9.0; el perfil `brain` exige ≥0.10.0 mientras lo publicado es 0.9.0 | P2 | `Cargo.toml` (workspace) · `docs/api/MCP.md:12,332` · `README.md:104` | D1-098 · D1-015 | Publicar 0.10.0 o mantener la nota de versión |

### §4.5 Bindings, FFI y paridad de SDKs

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-61 | **Paridad cognitiva rota**: `consolidate/checkpoint/vacuum/versions` existen solo en Node; Python un subconjunto; WASM nada | P1 | `vantadb/native/index.d.ts:808` · ausentes en `vantadb-python/src/lib.rs` y `vantadb/wasm/src/lib.rs` | E-143 · E-170 · F-047 · F-135 · D2-095 | Portar o declarar el subset por plataforma |
| U-62 | **Superficie nativa Node (~30 métodos) por debajo de WASM (~45)**: faltan métodos y la matriz de paridad no tiene columna Node | P2 | `vantadb/native/src/lib.rs` · `docs/api/BINDINGS_NAMESPACES.md` | F-117 · A-051 · B-035 | Continuar por olas y publicar la matriz |
| U-63 | **`index.d.ts` de Node lleno de `any`** en options y retornos | P2 | `vantadb/native/index.d.ts:780-836` | F-120 · D1-120 · E-234 | Tipar copiando de `vantadb/ts/src/types.ts` |
| U-64 | **Distribución npm multiplataforma incompleta**: sin `optionalDependencies` por plataforma pese a declarar varios targets (el binario `.node` ya no se commitea) | P1 | `vantadb/native/package.json` · `.gitignore:57` | F-055 · F-118 | Paquetes por plataforma + CI de publicación |
| U-65 | **Parseo divergente de `distance_metric`**: Node acepta `"Euclidean"`/`"euclidean"` y cae a Cosine; WASM solo `"Euclidean"` exacto | P2 | `vantadb/native/src/lib.rs:2276-2281` · `vantadb/wasm/src/lib.rs:249` | F-122 | Parseo único en el core |
| U-66 | **Taxonomía de errores FFI no unificada**: Node aplana a string (`napi::Error::from_reason`) y pierde el código `VANTADB_*` en `JoinError`; WASM adjunta código numérico parcial; Python tiene jerarquía tipada | P2 | `vantadb/native/src/lib.rs:316-318` · `vantadb/wasm/src/lib.rs:2291-2308` · `vantadb-python/src/convert.rs:959-1009` | F-044 · D2-101 · F-164 | Shape común `{code, message, hint}` |
| U-67 | **Mapeo Python diverge del contrato**: `Serialization` → `CorruptError` (el contrato dice que Serialization nunca es Corrupt) y `NodeIdCollision`/`Wal` también caen en `CorruptError` | P1 | `vantadb-python/src/convert.rs:992-999` | D2-094 · B-031 | Alinear con la tabla canónica o corregir la tabla |
| U-68 | **Suite Python con 2 fallos residuales** (de 277 passed): roundtrip u128 y drift de stub (`code_index` no declarado). La causa raíz de RSS ya está resuelta | P1 · medido 2026-12-18 | `vantadb-python/tests/test_sdk.py` · `tests/test_stub_drift.py` | F-054 · F-129 | Arreglar ambos |
| U-69 | **Pánico en WASM = trap/abort**: solo `console_error_panic_hook` (registra, no captura); wasm32 no tiene unwind | P1 | `vantadb/wasm/src/lib.rs:2219` | D2-093 | Fuzzing wasm y documentar panic=trap |
| U-70 | **WASM: cuotas sin manejar**: no consulta `navigator.storage.estimate()` ni pide `persist()` (el `QuotaExceededError` sí se mapea) | P2 | `vantadb/wasm/src/idb.rs:6-30,188-202` | F-169 | Consultar estimate y persist al conectar |
| U-71 | **WASM: auto-save deshabilitado** por defecto; sin hook `beforeunload`/`visibilitychange` | P2 | `vantadb/wasm/src/lib.rs:668-669` | F-177 | Auto-save opt-in u hook de descarga |
| U-72 | **WASM: `connect_worker` exige inyectar `globalThis.spawnOpfsWorker`** a mano | P3 | `vantadb/wasm/src/lib.rs:705-727` | F-174 | Exponer el helper desde el glue |
| U-73 | **WASM: duplicación `opfs.rs` ↔ `opfs_bridge.js`** (dos fuentes de verdad) | P3 | `vantadb/wasm/src/opfs.rs` · `.../opfs_bridge.js` | F-175 | Una sola fuente |
| U-74 | **WASM y Node fuera del gate por defecto**: `default-members` excluye `vantadb-wasm` (EXPERIMENTAL) y `vanta-proxy`; `vantadb/native` tiene workspace propio | P2 | `Cargo.toml:720-740` | D2-100 | `cargo check -p vantadb-wasm --target wasm32` + check de node en el gate |
| U-75 | **Stubs `.pyi` con drift**: `code_index` no declarado; providers incompletos; dos `.pyi` Python casi idénticos | P2 | `vantadb-python/vantadb_py/*.pyi` · `providers/*/vantadb_*.pyi` | F-129 · F-075 · F-045 | Regenerar y extender el test de drift a providers |
| U-76 | **`rust-version` del native (1.94.1) vs workspace (1.95.0)**: MSRV nominal, no ejercitado | P2 | `vantadb/native/Cargo.toml:5` · `Cargo.toml:750` · `rust-toolchain.toml:2` | D2-097 · D2-149 · E-147 · E-175 | Alinear y añadir un job que compile el MSRV |
| U-77 | **TS solo ESM** (`"type": "module"`, solo condición `import`): consumidores CJS fallan | P3 | `vantadb/ts/package.json:5,11-29` | F-157 | Documentar o añadir export CJS |
| U-78 | **Artefactos de build vendorizados** (`vendor/wasm`, `vendor/native`) sin check de versión vendor↔src | P3 | `vantadb/ts/package.json:21-29` | F-158 · F-059 | Check de coherencia |
| U-79 | **Dos APIs JS distintas**: `Client` síncrono sobre WASM vs `NativeVantaDB` async sobre napi | P2 | `vantadb/ts/src/vantadb.ts:76` · `.../native.ts` | D2-042 | Contrato único y matriz de paridad |
| U-80 | **`NativeVantaDB` sin tests dentro del paquete TS** y cobertura parcial | P3 | `vantadb/ts/tests/` (7 ficheros, ninguno native) | F-160 | Tests de `NativeVantaDB` |
| U-81 | **`vantadb-ffi-core` sin suite dedicada** (solo tests inline de `clamp_top_k`): es el contrato de durabilidad de los 3 transports | P2 | `vantadb-ffi-core/src/lib.rs:349-355` | A-237 | Tests de `OpGate::try_enter/drain` |
| U-82 | **`query()` de Python devuelve string formateado**; `query_structured` existe como alternativa | P3 | `vantadb-python/src/lib.rs:2507-2515,2533` | F-134 | Documentar `query_structured` |
| U-83 | **Cliente sync sin context manager** (`__enter__`/`__exit__`) | P3 | `vantadb-python/vantadb_py/__init__.py` (grep sin matches) | F-142 | Añadirlo |
| U-84 | **Cache LRU de metadatos por repr** (CODE-014): complejidad por un win acotado | P3 | `vantadb-python/src/convert.rs:4,50-51` | F-140 | Medir y borrar si no hay win |
| U-85 | **`remove_edge` no existe en el SDK Python**: grep en `vantadb-python/src` → 0 coincidencias (los reviews que lo daban por expuesto se equivocaban) | P2 | `vantadb-python/src/` (sin `remove_edge`) | D1-138 (correcto) vs F-047/F-135 (incorrectos) | Añadir el binding o documentar la ausencia |
| U-86 | **`AsyncClient` no expone 6 métodos que `PYTHON_SDK.md:1487` da por presentes** (`forget`, `parse`, `verify_export_integrity`, `embed_texts`, `embedding_health`, `recover_archived_nodes`) | P2 | `vantadb-python/vantadb_py/__init__.py` (grep sin matches) | D2-129 · D2-095 | Implementarlos o corregir la frase |

### §4.6 MCP y servidor HTTP

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-87 | **Conteos de tools MCP divergentes entre fuentes**: `full` 84 listadas en `config.rs`/`test-mcp.py` vs 88 en `MCP.md`/test Rust; `brain` 15 vs 16; `agent` 39 vs 41 | P1 | `vantadb-mcp/src/config.rs:11-37` · `vantadb-mcp/tests/mcp_tests.rs:5740-5784` · `skills/vantadb-mcp/scripts/test-mcp.py:62-68` · `docs/api/MCP.md:332,1068` | A-007 · B-107 · B-108 · B-111 · B-147 · D2-135 · D1-075 | Derivar todos los conteos de `handle_tools_list` y que el gate `check_mcp_parity.mjs` cubra docs y skill |
| U-88 | **`vanta_dispatch` se anuncia `destructiveHint: false`** siendo el meta-tool de privilegios totales | P1 | `vantadb-mcp/src/handlers/tools.rs:1274-1281` | E-148 · E-169 · E-223 | Poner `true` o propagar el hint delegado |
| U-89 | **Perfiles MCP cosméticos**: el listado corto (`brain` 16) no es frontera real sin `strict_profile` (default `false`) | P1 | `vantadb-mcp/src/config.rs:173,209` · `handlers/tools.rs:1659` | E-150 · E-178 | `strict_profile` por defecto en `brain` |
| U-90 | **Gate de cobertura documental MCP incompleto**: cubre las 49 tools base, no las extendidas | P2 | `scripts/validate-docs-coverage.ps1:232-270` | B-101 | Extender a los módulos extendidos |
| U-91 | **`server.json` no es instalable**: sin `packages[]`/`remotes[]` (el `websiteUrl` ya apunta a `main`) | P3 | `server.json:1-22` | B-102 · A-125 | Añadir package/remote o retirar el registro |
| U-92 | **Lectura stdio del MCP sin límite de tamaño**: `lines()`/`next_line()` acumulan sin cota | P2 | `vantadb-mcp/src/server.rs:532,542,1002,1006` | D2-105 | Lector acotado (`take(MAX_LINE)`) |
| U-93 | **El timeout del MCP no cancela el trabajo**: `spawn_blocking` sigue corriendo y retiene el permit | P2 · techo documentado | `vantadb-mcp/src/server.rs:821,829-830,854-855` | F-107 | Instrumentar duración excedida o aceptarlo |
| U-94 | **`similar_to_key` no está expuesto como tool MCP** (el resto de gaps: versions, supersede, vacuum, remove_edge ya existen) | P2 | `vantadb-mcp/src/handlers/tools.rs` (listas) | F-115 · F-047 | Añadir la tool |
| U-95 | **MCP silencia tool calls malformadas** con `unwrap_or("")` (17 sitios hoy, antes 35) | P2 | `vantadb-mcp/src` (17 coincidencias) | D1-109 | Propagar el error |
| U-96 | **MCP sin benchmark reproducible** (`vantadb-mcp/benches` no existe) | P3 | `vantadb-mcp/benches` (Test-Path False) | D1-119 | Añadir un bench mínimo |
| U-97 | **Feature `sysinfo` vacía y sin consumidor** en el server | P3 | `vantadb-server/Cargo.toml:29` · `src/server/` (0 matches) | F-148 · F-050 | Borrarla o cablearla |
| U-98 | **Server sin streaming/SSE**: todo es JSON request/response (YAGNI aceptado para local) | P3 · decisión | `src/server/` | F-150 | Revisar si export/import justifican chunking |
| U-99 | **Test e2e de rate limit débil**: acepta `200 || 429` | P2 | `vantadb-server/tests/e2e.rs:302` | F-146 · F-046 | Exigir al menos un 429 con burst conocido |
| U-100 | **`total_bytes` de `collection_stats`** usa la longitud de `Debug` (estimación deliberada, documentada) | P3 | `vantadb-mcp/src/handlers/tools.rs:3085-3096` | F-108 | Reflejar el caveat o medir en serio |
| U-101 | **Recurso `namespace://` con límite fijo**: usa `default_list_limit` y expone `next_cursor` (mejorado; documentar) | P3 | `vantadb-mcp/src/handlers/resources.rs:190-211` | F-109 | Documentar |
| U-102 | **`bulk_import_file`/`wiki_ingest` aceptan rutas arbitrarias del host** (LLM06): documentado en §Security, sin allowlist | P2 · aceptado | `skills/vantadb-mcp/SKILL.md:648-663` | F-110 | Allowlist/root-cap si se quiere |
| U-103 | **Tool calls del cliente mezcladas con las nuestras se descartan** en la misma ronda (techo documentado) | P2 · techo | `vanta-proxy/src/memory_tools.rs:277,298` | F-095 | Mitigación opcional |

### §4.7 vanta-proxy

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-104 | **El interceptor SSE bufferiza el stream completo sin tope** de bytes | P1 | `vanta-proxy/src/sse_intercept.rs:60-69` · `server.rs:790` | B-066 · F-093 | `MAX_SSE_CAPTURE_BYTES` + replay parcial |
| U-105 | **La cache no incluye identidad**: `Key { protocol, path, body }` → respuestas de un usuario servidas a otro | P1 · seguridad | `vanta-proxy/src/cache.rs:54-57` | B-070 | Añadir `user_id` o hash del Authorization |
| U-106 | **Rate-limit keyeado por campos del cliente** (`space_id` de la URL, `model` del body) → evadible; y 3×429 del upstream lo desactivan (fail-open) | P1 | `vanta-proxy/src/server.rs:397` · `rate_limit.rs:54,114-118,195` | B-068 · B-069 · F-098 | Incluir identidad autenticada; sacar 429 del disparador de degradación |
| U-107 | **El guard de self-forwarding solo mira `config.upstream`**, no la lista `[[upstreams]]` que se usa realmente | P2 | `vanta-proxy/src/server.rs:131,219` · `config.rs:75-81,364` | B-067 | Iterar la lista resuelta + test |
| U-108 | **Sin `DefaultBodyLimit` explícito**: axum aplica 2 MB → 413 silencioso con conversaciones largas | P2 | `vanta-proxy/src/server.rs:869-899` (grep 0 matches) | F-092 | Límite explícito + test |
| U-109 | **Timeout de forward total** (cubre el stream) sin split connect/read; backoff sin jitter y retry de POST no idempotentes | P2 | `vanta-proxy/src/forward.rs:32-34,152-154,314` | B-075 · B-076 | Separar timeouts, añadir jitter, limitar replay a idempotentes |
| U-110 | **`PROXY.md` desalineado**: dice que toda ruta exige auth (excepto `/health`), omite `VANTADB_ENCRYPTION_KEY` en la tabla de env y sus referencias `file:line` están obsoletas | P3 | `docs/api/PROXY.md:33,47,63,281,321` · `vanta-proxy/src/config.rs:364` | B-072 · B-073 · B-074 | Corregir o añadir checker |
| U-111 | **Comentario dice comparación en tiempo constante, implementación usa `HashMap`** | P3 | `vanta-proxy/src/auth.rs:124` vs `:47,143` | B-071 | Corregir el comentario o implementar `ConstantTimeEq` |
| U-112 | **`vanta-proxy` congelado pero en el path crítico de captura L0→L3**, fuera de `default-members` | P1 · decisión | `Cargo.toml:720-726` | E-145 · E-172 · E-067 | Decisión: descongelar o aislar |
| U-113 | **Falta un test de wire** que afirme que `x-vanta-user-key` no llega al upstream | P2 | `vanta-proxy/src/forward.rs:101` (strip list) · `tests/` | F-096 | Test de contrato |
| U-114 | **Sin validación de esquema https** del upstream | P3 | `vanta-proxy/src/config.rs:287-291,375-376,417-429` | F-097 | Warn si el esquema no es https |

### §4.8 vanta-memory

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-115 | **Tres orquestadores de pipeline solapados** (`MemoryPipelineManager`, `StatefulPipelineManager`, `pipeline_factory`) sin marcar el canónico | P2 | `vanta-memory/src/utils/mod.rs:15-18,35-37` | F-084 | Consolidar o marcar uno canónico |
| U-116 | **Race teórica del cursor L0** (read-cursor → puts → write-cursor): mitigada por lock de sesión y documentada | P2 · mitigado | `vanta-memory/src/core/conversation/l0_recorder.rs:136,571-572` | F-083 | Documentar single-writer-per-session como contrato |
| U-117 | **`IngestConfig::global_llm_concurrency` (clamp 1..=20) regula un worker serial**: configuración potencialmente muerta | P3 | `vanta-memory/src/ingest/mod.rs:9,63,73,84` | F-089 | Eliminar si no habrá extracción concurrente |
| U-118 | **`utils/sanitize.rs` es 50 % re-exports** con `#[allow(unused_imports)]` | P3 | `vanta-memory/src/utils/sanitize.rs:19-28` | F-090 | Colapsar cuando migren los callers |

### §4.9 Adaptadores, providers e integraciones

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-119 | **8-9 README de adapters prometen BM25 "out of the box"** y ninguno lo cumple por defecto (algunos lo matizan) | P2 | `integrations/{crewai,dspy,haystack,langchain,letta,mem0,ollama,openai}/README.md` · `integrations/crewai/README.md:68-69` | C-090 | Ajustar README o pasar `text_query` por defecto |
| U-120 | **Falta la matriz mínima común de adapters**: no exponen `exclude_superseded`/`supersede`/`delete_by_filter` | P2 | `integrations/*/vantadb_*/vectorstore.py` | C-092 · F-047 | Propuesta C: superficie mínima común |
| U-121 | **haystack: `count_documents()` no acepta `filters`** aunque la capacidad se documentaba (el README ya se corrigió) | P3 | `integrations/haystack/vantadb_haystack/vectorstore.py:384` | B-084 · B-171 · A-088 | Implementar filtros o dejar documentado |
| U-122 | **mem0: el README usa `delete(key)`** cuando la implementación recibe `vector_id` | P3 | `integrations/mem0/README.md:59` | B-085 | Corregir el README |
| U-123 | **mem0 depende de `update_memory`/`delete_namespace` inexistentes en el SDK** (fallback documentado) | P2 · decisión | `integrations/mem0/vantadb_mem0/vectorstore.py:426,478` | F-066 | Exponerlos en el SDK o aceptar el fallback |
| U-124 | **Solo 1 de 9 adapters expone `__version__`** | P3 | `integrations/langchain/vantadb_langchain/__init__.py:16-24` | B-083 | Añadirlo a los otros 8 |
| U-125 | **langchain exporta `None`** para superficies opcionales pero las mantiene en `__all__` | P3 | `integrations/langchain/vantadb_langchain/__init__.py:7-13,20-25` | B-082 | ImportError descriptivo o quitarlas |
| U-126 | **crewai importa `pydantic` sin declararlo** (con fallback) | P3 | `integrations/crewai/vantadb_crewai/vectorstore.py:15-17` | B-080 | Declarar la dependencia |
| U-127 | **letta**: `letta-client` declarado y nunca importado; el adapter no implementa contrato oficial de framework | P3 | `integrations/letta/pyproject.toml:27` · `.../vectorstore.py:12` | B-079 · F-069 | Quitar la dep o implementar; decidir experimental/retirar |
| U-128 | **Matriz de compatibilidad**: las filas "latest" no instalan nada (no-op), no corre en PR/push, y 5 techos excluyen el major actual del upstream | P2 | `.github/workflows/ci-fleet.yml:322-323,463-465` · `integrations/README.md:41-49` | B-088 · B-089 · B-090 | Invertir la condición, añadir job por PR y re-medir techos |
| U-129 | **`demo-acceptance` instala `langgraph>=1,<2`**, fuera del rango declarado del adapter | P3 | `.github/workflows/demo-acceptance.yml:146-147` | B-091 | Pinear al rango declarado |
| U-130 | **Frontera de providers sin defensas**: `api_key` no se valida al construir; LiteLLM resuelve credenciales del entorno sin documentarlo; sin redacción de API keys; sin budget/allow-list/audit; timeout único sin retries | P2 | `providers/openai/src/python.rs:89,102` · `providers/litellm/src/python.rs:46-47,114` | B-056 · B-057 · B-058 · B-059 · B-060 | Validar keys, redactar, exponer timeouts/retries |
| U-131 | **Key auto-generada = timestamp en ns**: una colisión hace upsert silencioso | P3 | `providers/{openai,litellm,ollama}/src/python.rs` (`as_nanos()`) | B-063 | Sufijo monótono |
| U-132 | **Lockfiles de providers fuera de todo escaneo** de advisories/licenses | P2 | `.github/workflows/ci-rust.yml:1887-1892` | B-064 | `cargo audit --file providers/<p>/Cargo.lock` |
| U-133 | **~85 % de duplicación entre los 3 crates de provider**; falta `providers/common` | P2 | `providers/` (solo litellm, ollama, openai) | F-078 | Extraer crate común |
| U-134 | **Stubs y README de providers incompletos** | P3 | `providers/ollama/vantadb_ollama.pyi:12-15` · `providers/openai/README.md:34-37` | F-075 · F-080 | Regenerar stubs y listar métodos |
| U-135 | **`.env.tokens.example` cita rutas inexistentes** (`vantadb-openai/src/python.rs`) | P3 | `.env.tokens.example:28` | B-065 | Corregir a `providers/openai/src/python.rs` |

### §4.10 Rendimiento, benchmarks y observabilidad

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-136 | **Sin gate de regresión de performance bloqueante**: `canonical_p99` solo se compila en PR, `critcmp-regression` apagado por defecto y la comparación es informativa | P1 | `.github/workflows/nightly.yml:444-448,726,744-746` · `certification.yml:1182-1183` | E-141 · E-174 · D2-053 · A-169 · A-241 | Baseline bloqueante en PRs que toquen `src/index/` |
| U-137 | **12 de 27 benches Rust no se ejecutan en ningún workflow** (varios `local-only` por diseño) | P2 | `benches/` · inventario en `BENCHMARKS.md:3853-3879` | A-170 · A-242 | Clasificar los 12 (Heavy/Fast/retirar) |
| U-138 | **Observabilidad incompleta**: label `route` con path crudo (cardinalidad), Prometheus no default en server, buckets HTTP saturan a ~1 s, `SearchProfile` no-op en release, hot paths sin span | P2 | `src/server/middleware.rs:459,470` · `vantadb-server/Cargo.toml:68-80` · `src/index/search/profile.rs:5,67` | D2-125 | `MatchedPath`, feature default, buckets alineados, spans |
| U-139 | **`hybrid_queries` mide con 1.000 docs** (antes 96) y no valida recall de la fusión RRF (solo la pata textual) | P2 | `benches/hybrid_queries.rs:22,146-175` | F-004 | Subir a ≥10k y añadir recall de fusión |
| U-140 | **`generate_vectors` duplicado 6 veces** en `benches/*.rs` | P3 | `benches/acorn_filtered_search.rs:28` y 5 más | F-006 | Mover a `benches/common/mod.rs` |
| U-141 | **`stress_test` no estresa**: dos point lookups con perfil fijo | P3 | `benches/stress_test.rs:33,71-74` | F-008 | Renombrar o ampliar a carga real |
| U-142 | **Sin micro-bench de graph traversal** (BFS/DFS) pese a ser feature vendida | P3 | `benches/` (0 matches) | F-011 | Añadirlo cuando GraphRAG esté desbloqueado |
| U-143 | **`canonical_p99` sin nota de memoria/RAM** (~600 MB por build 100k×1536d) | P3 | `benches/canonical_p99.rs` (0 matches de RAM) | F-012 | Documentar requisitos |
| U-144 | **`param_sweep` requiere datos no versionados** y no avisa amigablemente | P3 | `benches/param_sweep.rs:7` | F-015 | Detección temprana con mensaje accionable |
| U-145 | **Reporte WASM con claims sin JSON crudo enlazado** (el JSON existe en `metricas/`) | P3 | `benchmarks/WASM_BENCHMARK_REPORT.md` · `metricas/benchmarks/wasm_benchmark_results.json` | F-027 | Enlazar reporte ↔ JSON |
| U-146 | **Co-access cuadrático en `cache_warmer`** (doble loop sobre todos los pares) | P2 | `src/cache_warmer.rs:157-171` | D2-123 | Cortar cuando `hits` pase un umbral |
| U-147 | **Read path materializa**: `id.to_le_bytes().to_vec()` por id y `node.clone()` por cache-hit | P2 | `src/storage/engine/get.rs:755,783,800` | D2-122 | Claves `[u8;16]`, `Arc<UnifiedNode>`/Cow |
| U-148 | **Artefactos BEIR y north-star sin versionar** (gitignored) | P2 | `.gitignore:159,161` | A-171 · A-240 · A-245 | Versionar subconjunto determinista |
| U-149 | **Propuestas de benchmarks P0/P1/P2 no implementadas** (`sdk_score_parity`, `hybrid_fusion_quality`, TCO, north-star, WASM cold start, WAL recovery…) | P2 | `benches/` (no existen) | A-247 · A-179 | Priorizar `sdk_score_parity` y `hybrid_fusion_quality` |

### §4.11 CI/CD, gates y release

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-150 | **Job omitido por `if:` reporta Success**: los guards de Dependabot cubren jobs required y un check `skipped` satisface el required check | P1 | `.github/workflows/ci-rust.yml:430` · `ci-fleet.yml:80,118,203,499` · `certification.yml:95` · `ci-gate.yml:103` (`success|skipped`) | B-007 · D1-049 · D1-051 | Job agregador "Dependabot gate" y tratar skipped como indeterminado |
| U-151 | **`publish-pypi` de `release-wheels.yml` no acepta `workflow_dispatch`** (a diferencia de adapters/providers) | P3 | `.github/workflows/release-wheels.yml:242` vs `:204,299` | B-013 | Añadir la condición de dispatch |
| U-152 | **Cabecera de `release.yml` declara OIDC** mientras el secret de token sigue existiendo para el bootstrap de `vanta-memory`; el texto no lo menciona | P3 | `.github/workflows/release.yml:2-3,56-70` | A-105 | Alinear la cabecera con la explicación |
| U-153 | **Sync de manifiestos sin PR de release-plz**: emite warning y `exit 0` | P3 | `.github/workflows/release.yml:148-150` | A-111 | Convertir el warning en fallo |
| U-154 | **`release-plz.toml` cita rutas del upstream que ya no existen** (`version.rs`, `version_increment.rs`) | P3 | `release-plz.toml:32-34` | B-015 | Actualizar a los módulos actuales |
| U-155 | **Dependabot de GitHub Actions en solo-alertas** (`open-pull-requests-limit: 0`): los pins SHA se bumpan a mano | P3 | `.github/dependabot.yml:235` | B-019 · D2-151 | Subir el límite o aceptar revisión periódica |
| U-156 | **`release-verify` solo `workflow_dispatch`**: el post-publish nunca se verifica automáticamente | P2 | `.github/workflows/release-verify.yml:9-12` | D1-057 · D2-144 | Reactivar cron o job tras `release: published` |
| U-157 | **Toolchain nightly flotante** en 2 sitios de la lane de UB | P2 | `.github/workflows/ci-rust.yml:291,443` | D1-056 | Fijar por fecha |
| U-158 | **El plan del release excluye el único P0 de FASE-A** por choque de vocabulario (`P0` vs `Critica`) | P2 | `docs/dev/plans/backlog-release-v0.10.0.md:15,22` | D1-058 | Filtrar por `{Critica, P0}` |
| U-159 | **Censo del Backlog sin cuadrar**: el encabezado declara 279/284 filas, el conteo real no las reproduce; solo 3 filas tienen `Medicion:` | P2 | `docs/dev/Backlog.md:18` | D1-039 · D1-059 · D1-062 | Generar el censo o borrar los números |
| U-160 | **Estado de task files inconsistente**: 71 con `active`+`COMPLETED`, 25 con doble frontmatter, 57 sin `status:`, `check-closure` avisa pero imprime OK; reviews sin `veredicto:` máquina-legible | P2 | `docs/dev/tasks/**` · `dev-tools/check-closure.ps1` · `docs/dev/reviews/` | D1-025 · D1-035 · D1-036 · D1-037 · D1-043 · A-134 · B-144 · E-033 · E-034 | Voltear frontmatter, regla de discrepancia y `veredicto:` en reviews |
| U-161 | **Tabla de "métodos de verificación que mienten" del postmortem no está en el runbook** | P2 | `docs/dev/reviews/2026-10-20-release-v0.9.0-postmortem.md:200-210` · `docs/dev/workflow/PUBLISH.md` (no encontrada) | A-150 · A-263 | Incorporarla a PUBLISH.md |
| U-162 | **Checklist de pre-flight del postmortem sin ejecutar** para 0.10.0 (secrets, token direct-capable, RUSTUP_TOOLCHAIN, backoff, `-R`, rama release-plz, token verificado con publish real, sync develop, verify-release) | P2 · tarea | `docs/dev/reviews/2026-10-20-release-v0.9.0-postmortem.md` §6 · `release.yml:59` | A-149 · A-151 | Ejecutarla en el próximo release |
| U-163 | **`Formula/vantadb.rb` sirve 0.9.0** con el workspace en 0.10.0; el bump es manual aunque ya hay gate de packaging que detecta la divergencia | P2 | `Formula/vantadb.rb:28` · `scripts/docs/check-packaging-versions.mjs` | A-174 · A-250 · E-130 · E-157 · D2-146 | Bump post-release y verificar con `verify-release` |
| U-164 | **Canal winget inexistente**: el manifiesto sigue `NOT PUBLISHED` | P2 | `packaging/winget/ness-e.VantaDB.yaml` | E-139 · E-166 | Publicar o retirar el manifiesto |
| U-165 | **Tabla de versiones soportadas de SECURITY** un minor por detrás (0.9.x con workspace 0.10.0) | P3 | `.github/SECURITY.md:5-8` | A-023 · A-159 · A-221 · A-269 | Derivarla del workspace |
| U-166 | **`Backlog-negocio.md:121` (DX-10) sigue con conteos de tools stale** ("80 listadas - 86 definidas", cita `MCP.md:198`) | P3 | `docs/dev/Backlog-negocio.md:121` | B-130 (A-019 lo dio por obsoleto: incorrecto) | Actualizar o derivar del test |
| U-167 | **Hash `a840490` citado como evidencia no resuelve** | P3 | `git cat-file -e a840490` → fatal | D1-044 | Localizar el commit real |
| U-168 | **`CI_POLICY.md` conserva nombres viejos de workflows** (~37 referencias en docs vivas, muchas históricas legítimas) | P3 | `docs/dev/operations/CI_POLICY.md:671,701-712,1052` | A-163 · A-223 (FIND-399) | Separar históricas de operativas muertas |
| U-169 | **Mapeo inconsistente en el ledger**: la fila D-01 dice `FIND-410 (cerrado)` pero el claim de cifrado es `FIND-407` | P3 | `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md:16` | A-141 | Corregir el mapeo |
| U-170 | **Historia git inflada**: pack de 447,49 MiB con binarios que entraron y se borraron | P2 · decisión | `git count-objects -vH` | D1-010 | `git filter-repo` con ventana de freeze (decisión humana) |
| U-171 | **27 ficheros de `.obsidian` versionados** (vault vendorizado) | P2 | `git ls-files docs/.obsidian` → 27 | D1-028 · D2-159 | `git rm -r --cached` + `.gitignore` |
| U-172 | **`docs/wiki/` es una tercera capa** (38 `.md`) que duplica `docs/api/` y `docs/user/` | P2 · decisión | `docs/wiki` (38 md) | D1-029 | Decidir dueño o eliminar |
| U-173 | **`docs/CHANGELOG.md` citado por el runbook de release no existe** (el real está en la raíz) | P2 | `docs/dev/workflow/PUBLISH.md:422` | D1-030 | Corregir la cita |
| U-174 | **Notas operativas personales dentro de `docs/`** (`docs/user/discord/todo.md`) | P2 | Test-Path → True | D1-031 | Mover fuera o borrar |
| U-175 | **4 secciones de `docs/` vacías** (`_schema`, `diagrams`, `plans`, `dev/metrics`) | P2 | conteo de `.md` → 0 | D1-032 | Colapsar/borrar |
| U-176 | **Claves de frontmatter desconocidas sin gate de frescura** (el mecanismo sigue; el número no re-censado) | P2 | `scripts/docs/check-docs.mjs:224,254` | D1-034 | Promover a canónicas o renombrar a `x-*` |
| U-177 | **`getting-started.md` no es ejecutable**: `Client.open` no existe y `put(..., text=...)` no es un kwarg real (P0 de docs) | P0 · docs | `docs/user/guide/getting-started.md:42,45-46,70,85` · `vantadb-python/src/lib.rs:861-863,1234,1321` | D1-026 · D2-126 | Reescribir desde la API real y bajar el budget de `check-doc-examples` a 0 |
| U-178 | **`progreso/SKILL.md:10` apunta a `docs/avance`**, que no existe (el real es `docs/dev/avance/`) | P3 | `.opencode/skills/progreso/SKILL.md:10` · `:18-21` | D1-040 | Corregir la línea 10 |
| U-179 | **Gate de estructura verde por presupuesto** (`--budget=40`), no por árbol limpio | P1 | `.github/workflows/docs-gates.yml:531` | D1-022 | Bajar el budget a 0 tras arreglar |
| U-180 | **`MALFORMED_HEADING` no exige espacio**: lee `#6665` (referencia a issue) como heading | P1 | `scripts/docs/check-structure.mjs:41` | D1-023 | Exigir `/^#{1,6}\s/` |
| U-181 | **`status:` con dos grafías** (`in-progress` 28 vs `in_progress` 1) | P3 | `docs/dev/tasks/*.md` | A-134 · B-144 | Unificar o validar en schema |
| U-182 | **`llms.txt` sin generador**: se mantiene a mano y no hay gate de drift | P3 | `scripts/` (0 matches de llms) | A-135 · B-145 | Generador + gate, o declararlo manual |
| U-183 | **ADR-0011 §Decision sigue citando `src/node.rs`** (el propio ADR lo corrige en otra sección y está superseded por ADR-0058) | P3 | `docs/dev/architecture/adr/ADR-0011-sparse-vectors-native.md:58` | B-142 (A-132 solo verificó :27-29) | Corregir §Decision |
| U-184 | **`CONFIGURATION.md:260` usa `rate_limit_rpm: 100`** contra el default real 600 (`:53`) | P3 | `docs/user/operations/CONFIGURATION.md:260` | E-232 · E-262 | Corregir el ejemplo JSON |
| U-185 | **SDK Python sin configuración de mypy** | P2 | `vantadb-python/pyproject.toml` (0 matches) | D1-115 | Añadir config o quitar la expectativa |
| U-186 | **Ignore de `paste` (RUSTSEC-2024-0436) en `.cargo/audit.toml`** a revisar (el fichero SÍ existe; el subagente que lo dio por eliminado se equivocó) | P2 | `.cargo/audit.toml:15-18` | D1-114 (correcto) · D2-023 (incorrecto) | Comprobar si el advisory sigue aplicando |
| U-187 | **`VantaConfig` residual** en 3 docs (`EDITOR_INTEGRATIONS.md:352`, `GRAFANA_SETUP.md:55`, `hardening.md:100`); `CONFIGURATION.md` ya está limpio | P2 | ver rutas | A-012 | Renombrar a `Config` |
| U-188 | **`ARCHITECTURE.md` sellada v0.8.0** con el workspace en 0.10.0 | P2 | `docs/dev/architecture/ARCHITECTURE.md:5,11` | D2-138 · D2-071 | Re-sellar a 0.10.0 |
| U-189 | **`COMPATIBILITY.md:29` sigue diciendo "latest crates.io release (0.8.0)"** aunque `:52` ya usa 0.9.0 | P2 | `docs/api/COMPATIBILITY.md:29` | D1-006 | Corregir a 0.9.0 |
| U-190 | **README recomienda GraphRAG en 50k-500k y 14 líneas después lo declara `Frozen`** | P2 | `README.md:330,344` | D1-017 | Quitar la fila o anotar "(Lab, frozen)" |
| U-191 | **Bloque JSON compartido usa `mcpServers` para OpenCode**, que espera `mcp` | P2 | `README.md:106-121` · `src/cli_handlers/mcp_init.rs:320` | D1-019 | Partir el bloque en dos |
| U-192 | **`.github/SECURITY.md` con 2 enlaces relativos 404** (sin `../`) | P2 | `.github/SECURITY.md:27` | D1-020 | Prefijar `../docs/...` |
| U-193 | **`DEPRECATIONS.md` manual**: ventanas vencidas posibles, y el snapshot de API pública se valida solo en un test `#[ignore]` | P2 | `docs/api/DEPRECATIONS.md:69-83` · `tests/api/public_api.rs:213` | D2-052 | Mantener el re-fechado con gate |
| U-194 | **Crate raíz sin `missing_docs`**: la superficie Rust pública no tiene enforcement de docstrings | P3 | `src/lib.rs:1` | D2-139 | Añadir el lint |
| U-195 | **Claims de marketing contradicen los benchmarks del repo**: híbrido `<2 ms` p99 vs 2.030,11 ms medidos; `118 MB` de e5-small, `500-800x`, `40 % tokens` sin medición | P2 · docs | `docs/user/operations/BENCHMARKS.md:438,444` · corpus Notion | D1-073 · D1-141 · D1-086 | Retirar o matizar los números sin medición |
| U-196 | **Correcciones menores al corpus de Notion** (una fila por afirmación): `ConfidenceClass` tiene 2 clases (no 4) · MMR λ=0.5 (no 0.7) · namespace Dream `dream/<session>/<run_id>` · el error de conflicto de skills es `ExecutionConflict` · el linking normaliza texto (no Jaro-Winkler) · `LabelIntern` interna etiquetas de arista · `archive.rs` es rebuild HNSW · `transcript.rs` es helper de fichero · desempate LWW `(updated_at_ms, content bytes)` · la tool es `memory_put` (no `memory_store`) · `cargo install vantadb-mcp` imposible (`publish = false`) · `pip install vantadb-python` incorrecto (es `vantadb-py`) · Goose no es cliente soportado · repo canónico `onnx-community/embeddinggemma-2-ONNX` · Matryoshka no implementado · `max_degree_per_node` vive en GraphRAG · Dream es `consolidate_session` · el almacén es `SkillStore` (no `Playbook`) · RRF no lleva Min-Max · score GraphRAG `0.6·norm_seed+0.3·hop+0.1·degree` | P3 · docs | cada afirmación con su evidencia en el grupo D1 (D1-080…D1-104) | D1-080 · D1-081 · D1-083 · D1-084 · D1-085 · D1-086 · D1-087 · D1-088 · D1-089 · D1-090 · D1-091 · D1-092 · D1-093 · D1-095 · D1-096 · D1-100 · D1-101 · D1-102 · D1-103 · D1-104 | Corregir las páginas de Notion |

### §4.12 Harness y proceso

| ID | Hallazgo | Sev | Evidencia (código actual) | Origen | Acción |
|---|---|---|---|---|---|
| U-197 | **`AGENTS.md` raíz gitignored** (`.gitignore:217`): el shim de compatibilidad no viaja a clones | P2 | `.gitignore:217` · `git ls-files AGENTS.md` vacío | E-158 · E-180 | Decidir si se trackea el shim |
| U-198 | **Harness local-only no reproducible desde un clon limpio** (`.opencode/` fuera de git) y gates fragmentados entre `.githooks/`, `dev-tools/*.ps1`, `scripts/docs/*.mjs` | P2 | `.opencode/AGENTS.md` (C-01) | D2-162 | Documentar o mover el harness a tooling versionado |
| U-199 | **Duplicación en disco**: `.agents/skills/` es segunda copia de `.opencode/skills/`; DBs repetidas (`db/`, `vantadb_data/`, `.vantadb-mcp/`) | P2 | listado de la raíz | D2-160 | Eliminar la copia y consolidar DBs |
| U-200 | **Strays en la raíz** (`vector_index.bin`, `test-red-*.log`, `verify-f278.log`) y 12 ficheros trackeados-ignorados | P2 | `git ls-files -ci --exclude-standard` → 12 | D2-161 | Limpiar y alinear `.gitignore`/tracking |
| U-201 | **Nombres inconsistentes y monstruos de fichero único** (`vanta-memory`/`vanta-proxy` vs `vantadb-*`; `vantadb-code/src/lib.rs` 6.168 líneas, `tools.rs` 5.993…) | P2 | listado de la raíz | D2-163 | Renombrar y partir |

> Nota: el fichero reservado `nul` en `.opencode/` (E-156/E-180) **ya no existe** (medido hoy: 0). Ese hallazgo pasó a cerrado.

---

## §5 Pendiente de ejecución, red o decisión (NO DETERMINABLE)

230 ítems no se pueden decidir leyendo código. Se agrupan por lo que hace falta:

| Qué hace falta | Ejemplos representativos | Por qué no se pudo |
|---|---|---|
| **Ejecutar la suite / gates** | cobertura de tests, `check-docs`, `gen-index --check`, `check-links`, conteos de `#[test]`, clippy, `cargo deny`, benchmarks | Requiere compilar/ejecutar; esta síntesis es de solo lectura |
| **Medir rendimiento / memoria** | p99 cifrado, cold start, RSS, LoCoMo completo, hashes de benchmark, `repair_orphan_links` | Requiere hardware dedicado y builds |
| **API de GitHub** | rulesets (required checks, bypass, approvals), alertas Dependabot, runs de certification, presencia en npm/PyPI | Sin red/credenciales en esta sesión |
| **Decisión del owner** | envelope por página vs aceptar coste, `ROLE` A/B/C, proxy descongelar o aislar, winget publicar o retirar, history rewrite, PITR, retención WAL, firma del certificado | Son decisiones de producto, no hechos de código |
| **Rotación de secretos** | tokens del postmortem, `.env.tokens`, tokens AKIA en docs de tareas | Requiere acceso al owner |
| **Hechos históricos de sesión** | conteos de commits de una sesión, scores de reviews, proyecciones de mercado | No reproducibles desde el repo |

> Cada ítem no determinable conserva su detalle en el informe original (Notion) con el comando exacto que haría falta para cerrarlo.

---

## §6 Cerrado (595 ítems RESUELTO)

Lo más relevante ya confirmado como corregido en el código actual:

- **Correctitud de vectores:** dimensión validada (NaN en mismatch), `DimensionMismatch` construido, escala Euclidean unificada flat/HNSW (`FIND-411`).
- **WAL y transacciones:** crash-atomico del batch (`Begin/Commit/Abort` buffereados en recovery), `commit_transaction` de txn desconocida rechazado, `Drop` del `WalWriter` con sync final, `fuzz/Cargo.lock` trackeado, `Drop` de `WalWriter`.
- **Motor:** `InMemoryEngine` eliminado; compaction real (`merge_segments`); purge por índice escalar; grafo WASM persistente; `remove_node` con reverse index; diskann con un solo `RwLock`; `SwapGuard`/`catch_unwind` en fjall; guard `len == 0` en `AlignedBytes`.
- **Seguridad:** auth fail-closed sin credenciales (salvo `--allow-insecure`), path traversal de `/export`/`/import` HTTP y de `manifest.lock`, `x-vanta-service-id` validado, `serde_json` 1.0.157, redacción de secretos en `Debug`, master key sin argv, lock de rotación, AAD atado al fichero (VantaFile v4 / WAL v5 / imagen con identifier), backups con registro de cifrado.
- **Gates:** semver-checks bloqueante, ADR Gate sobre la superficie real, `continue-on-error` con `CATEGORY`, `dependabot` sin guard en msrv/miri/experimental, integración de `integrations/**` en `ci-fleet`, `main-ancestry` en main.
- **Docs:** badges de CI reales, versiones legacy (0.5.0/0.8.0) barridas de README/QUICKSTART/MCP, `VECTOR_SEARCH` retirado, `VantaConfig` limpio en `CONFIGURATION.md`, `--allow-dummy-embeddings` corregido, `vantadb-mcp/README.md` creado.
- **Bindings:** stubs TS de grafo corregidos, errores explícitos en lugar de datos fabricados (`metricsPrometheus`, `graphShortestPath`, `findNodesByLabel`), `exclude_superseded` en Node, `MAX_K`/`MAX_VEC_DIM` compartidos desde el core, `OpGate` único en `vantadb-ffi-core`, `clamp_top_k` centralizado.
- **vanta-memory / proxy:** merge L1 atómico, scene handlers cableados a MCP, `mem:` commands reales, session eviction con cap, `spawn_blocking` en el proxy, hook de reporter registrado.

---

## §7 Reviews corregidos (afirmaciones que ya no eran ciertas o eran erróneas)

- **P0 falsos:** "sin branch protection" (existe: ruleset active con 19 required en main) · "harness destruido, 982 skills borradas" (migración completada y documentada) · "cifrado declarado activo" (los docs lo condicionan a feature + clave; el P0 de texto quedó corregido).
- **Números que cambiaron:** 395/1.040 docs (hoy 12 %), 47 secciones vacías del Backlog (hoy 2), 13 commands/8 instancias de `continue-on-error` (hoy 36 y 0 sin tag), 196 skills (el catálogo se mide, no se cita).
- **Correcciones técnicas:** el breaking change del trait `VectorStoreRef` no era inevitable (método aditivo `read_full_vector_shared`) · `exclude_superseded` del `.cjs` de Node no era un bug (loader puro) · el `1.0 - score/2.0` duplicado ya no existe · el `align_to` de `txn.rs` ya no existe · el `InMemoryEngine` ya no existe · `remove_edge` **no** está en Python (los reviews que lo daban por expuesto se equivocan) · `.cargo/audit.toml` **sí** existe (el que lo dio por eliminado se equivoca) · `Backlog-negocio.md:121` **sí** conserva los conteos stale (el que lo dio por obsoleto se equivoca) · `with_cipher` en `vfile.rs:2707` está dentro de un `#[test]` (la afirmación de "call site de producción" no es exacta), aunque el cifrado del WAL/imagen sí es real.
- **Obsoletos por borrado:** `CITATION.cff`, `CONTRIBUTING.md` raíz, `SECURITY.md` raíz, `opencode.jsonc`, `packaging/homebrew/`, `feature-freez/desktop` (worktree aparte), `SKILLS-MANIFEST.md`, `benchmarks/update_markdown.py`.

---

## §8 Baselines JSON/TXT

| Fichero | Qué es | Referencias | Veredicto |
|---|---|---|---|
| `acyclic-baseline.txt` | Salida de `cargo modules --acyclic` (4 líneas): el self-edge `GraphAccumulator ↔ new` | Citado por `docs/dev/architecture/BOUNDARIES.md:104-106` (excepción BND-03X firmada) | **Conservar** |
| `acyclic-post-fase2.txt` | Re-medición post-Fase 2 del mismo self-edge | Citado por `BOUNDARIES.md:106` | **Conservar** |
| `coupling-baseline.json` | Baseline de acoplamiento (2,3 MB, grade C, 240 módulos, 6.207 couplings) | Citado en `BOUNDARIES.md:278-279`; ninguna herramienta del repo lo consume | **Conservar** (evidencia histórica citada) |
| `dsm-baseline-slim.json` | DSM pre-Fase 2 (352 módulos, 13 ciclos) | **Sin referencias** | **Eliminado** (git history lo conserva) |
| `dsm-post-fase2-slim.json` | DSM post-Fase 2 (364 módulos, 19 ciclos) | **Sin referencias** (`BOUNDARIES.md` cita `dsm-baseline.json`, que ya no existe) | **Eliminado** |
| `2026-11-06-dx10-clean-installs-report.json` | Smoke de artefactos locales (PASS 5/5), superseded por `scripts/verify_clean_installs.py` | Citado por `docs/dev/FASE-A.md:21,132` y `FIND-943` como evidencia histórica | **Conservar** (superseded pero citado) |

---

## §9 Fuentes y migración

Los 69 `.md` originales se migran a **Notion › «Reviews 2026»** (`app.notion.com/p/401d04459756803ab32bc3af85dcdecd`), una página por review con su contenido íntegro, y se retiran del repo (el historial queda en git), igual que se hizo con los 45 anteriores. `INDEX.md` pasa a apuntar a Notion + este documento.

Mapa de grupos usados en esta síntesis:

| Grupo | Documentos |
|---|---|
| A | `2026-10-20-auditoria-profunda-v0.9.0.md` (+ledger), `2026-10-20-release-v0.9.0-postmortem.md`, `audit-deep-sintesis-…`, `audit-deep-w0…w10…` |
| B | `audit-subagent-s1…s7-…20261020-033416.md` |
| C | `audit-grammar-iql`, `audit-ffi-bindings`, `audit-physical-plan`, `audit-adapters-skills` (20261021), `2026-10-21-encryption-envelope-por-pagina.md`, `2026-10-21-w6-encryption-activation.md`, `2026-10-21-w7-cifrado-coste.md` |
| D1 | `2026-12-01-auditoria-anexos.md`, `2026-12-01-auditoria-completa.md`, `2026-12-08-auditoria-notion-vantadb-docs.md` |
| D2 | `2026-12-05-auditoria-embeddings-y-wizard.md`, `2026-12-06-dependabot-vs-cargo-deny.md`, `2026-12-07-analisis-profundo-6-agentes.md`, `2026-12-08-locomo-benchmark-vantadb.md`, `2026-12-11-auditoria-completa-9-agentes.md` |
| E | `2026-10-18-full-system-audit.md`, `2026-11-03-forensic-verification-external-claims.md`, `2026-11-26-harness-hardening.md`, `analisis-externo-2026-10-01.md`, `audit-full-20261017-multiagent.md`, `audit-quick-20260916-061609.md`, `review-certify-20261123-154221.md`, `review-full-multiagente-20261126.md`, `validacion-v0100-20261120.md`, `PLAN-ACCION-UNIFICADO.md` |
| F | `modulos/{benches,benchmarks,core,cross-modulos,integrations,providers,vanta-memory,vanta-proxy,vantadb-mcp,vantadb-node,vantadb-python,vantadb-server,vantadb-ts,vantadb-wasm}.md` |

---

## Verificación 2026-12-21 contra HEAD `5923ee35b`

> Verificación **estática** (sin suites ni gates) de los 201 ítems `U-01..U-201` contra HEAD, 79 commits después del `58ce7c2d3` que revisó el documento. Resultado: **25 ya no son tareas** (abajo), **13 son decisiones de owner** (`Backlog-negocio.md`), y **163 se consolidaron en 57 tareas técnicas** `FIND-1118..FIND-1174` (`Backlog.md`). Los ítems que dependen de ejecución quedan marcados "verificar al tomar la tarea" en cada fila.

### Descartados (25) — no entran al backlog

| ID | Motivo verificado |
|---|---|
| U-19 | Ya corregido: SAFETY añadido en `read_only.rs` (commit `7611c14a0`); `confidence_metrics.rs` no tiene `unsafe`; `vfile.rs` ya documenta `unsafe impl`. |
| U-36 | Techo documentado en `bitset.rs` con `debug_assert`; sin acción. |
| U-37 | Stack overflow resuelto (nota en `benchmarks/graphrag_bench.rs:38-39`); ya registrado como `[[example]]`. |
| U-62 | Cubierto por `BINDINGS_PARITY.md`, gate `check-bindings-parity.mjs` y `FIND-1095`; la matriz ya tiene columna native. |
| U-72 | `opfs_bridge.js:179-185` auto-registra `globalThis.spawnOpfsWorker`; la inyección manual es backwards-compat. |
| U-81 | `vantadb-ffi-core/src/lib.rs:358+` ya tiene test de `OpGate::try_enter/drain`. |
| U-90 | `validate-docs-coverage.ps1:243-267` ya recorre `tools.extend()` de módulos extendidos (commit `58ea3ab39`). Verificar ejecutándolo, no es tarea nueva. |
| U-98 | Sin SSE en el server: YAGNI aceptado para local. |
| U-99 | El test ya exige `>=1` respuesta 429 (`vantadb-server/tests/e2e.rs:310-315`). |
| U-101 | `skills/vantadb-mcp/SKILL.md:482` ya documenta primera página + `next_cursor` de `namespace://`. |
| U-102 | Riesgo LLM06 aceptado y documentado en `SKILL.md:660+`. |
| U-103 | Techo documentado en `memory_tools.rs:270-280` (warn + drop en turnos mixtos). |
| U-113 | Test de contrato ya existe en `vanta-proxy/tests/pipeline.rs:244-255` (assert `x-vanta-user-key` ausente upstream). |
| U-145 | El reporte ya enlaza `metricas/benchmarks/wasm_benchmark_results.json` (línea 7). |
| U-151 | `FIND-475` resuelto: dispatch manual con `--ref <tag>` documentado en `release-wheels.yml:238-242`. |
| U-152 | `release.yml:56-71` ya explica OIDC + token bootstrap de `vanta-memory`; no hay contradicción. |
| U-155 | Dependabot Actions en solo-alertas es decisión documentada (`open-pull-requests-limit: 0`). |
| U-158 | Plan `backlog-release-v0.10.0.md` está `status: superseded`; histórico. |
| U-161 | La tabla "métodos de verificación que mienten" YA está en `PUBLISH.md:178-179` (`FIND-465`). |
| U-168 | Commit `57a4bf705` barrió nombres viejos; la única mención restante aclara que `gate-docs.yml` no existe. |
| U-169 | El ledger fue migrado a Notion y eliminado del repo (`Test-Path = False`). |
| U-182 | `llms.txt` existe y `check-api-docs.mjs` lo genera/verifica contra drift. |
| U-186 | `paste` sigue en `Cargo.lock:3596`; el ignore está justificado y fechado en `.cargo/audit.toml` / `deny.toml`. |
| U-192 | Corregido después del review en commit `637777939` (enlaces `../docs/...` en `.github/SECURITY.md`). |
| U-193 | El test `#[ignore]` de API pública corre en el job `public-api-snapshot` con `--run-ignored ignored-only` (`ci-rust.yml:518`). |
