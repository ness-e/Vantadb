---
title: "VantaDB - Análisis profundo consolidado (informe completo)"
kind: review
status: active
description: "Análisis de 6 carriles en paralelo (arquitectura, seguridad, rendimiento, bindings, docs, tests/CI) con evidencia file:line y veredicto por área"
tags: [review, audit]
---

# VantaDB — Análisis profundo consolidado (informe completo)

Fecha: 2026-12-07
Método: 6 subagentes en paralelo, solo lectura, con digest acotado y evidencia file:line.
Áreas: arquitectura del núcleo Rust (`vanta-arch`) · seguridad/FFI (`vanta-audit`) · rendimiento/observabilidad (`vanta-tuner`) · bindings e integraciones (`vanta-worker`) · documentación/contrato API (`vanta-docs`) · tests/CI/tooling (`general`).
Límites: ninguna cita se re-verificó exhaustivamente; Miri no está disponible en este toolchain (auditoría unsafe estática); el análisis aplica al working tree, que tenía cambios locales. Nada se modificó en el repositorio.

---

# PARTE I — SÍNTESIS CONSOLIDADA

## Veredicto general

Proyecto maduro y bien construido en el núcleo (búsqueda HNSW optimizada, criptografía sólida, IQL y OpenAPI coherentes con su documentación). Los problemas no están en el código del motor sino en tres patrones transversales: **durabilidad mal cerrada en los bordes**, **gates de CI que no miran lo que importa** y **deriva de versiones entre artefactos** (docs, wheels, pins).

## Prioridad 0 — arreglar ya

| # | Hallazgo | Área | Evidencia | Por qué es P0 |
|---|---|---|---|---|
| 1 | `flush`/`close` no fsyncan el WAL; `WalWriter` no tiene `Drop` que sincronice | Arquitectura | `storage/engine/maintenance.rs:57-73`, `sdk/builder.rs:448-455`, `wal.rs:1134-1138` | Con `Periodic(N>1)` o `Never`, cerrar la BD puede perder escrituras ya confirmadas ante corte de energía |
| 2 | El carril required de CI excluye los tests de durabilidad/almacenamiento (51 binarios: WAL, crash injection, gc, mmap, property_durability…) | Tests/CI | `.config/nextest.toml:25-82`; `ci-rust.yml:858-861,1022`; `certification.yml:234-266` | Un fallo de WAL/recuperación se mergea sin que ningún gate lo vea; contradice el 80% de coverage |
| 3 | El guard "Tests Executed" valida conclusiones de job, nunca el conteo de tests | Tests/CI | `ci-rust.yml:1093-1177` | Una suite vaciada por un cambio de filtro sigue verde |
| 4 | `serde_json 1.0.154` con RUSTSEC-2026-0650 (stack overflow con JSON no confiable) y RUSTSEC-2026-0649; usado por `axum` (cuerpos HTTP), `reqwest`, `tantivy` | Seguridad | `Cargo.lock:278` | DoS por cuerpo JSON anidado en el servidor HTTP |
| 5 | `insert_lock` (FairMutex global) retenido sobre `wal.append` + `apply_insert` + drain de HNSW | Arquitectura / Rendimiento | `storage/engine/insert.rs:201-217`; `mod.rs:370` | Throughput de escritura ≈ 1/latencia-fsync bajo concurrencia; solo el batch amortiza |
| 6 | `remove_node` recorre todas las listas de vecinos (scan global) en cada delete y en recovery | Rendimiento | `index/neighbor_index.rs:231-236`; llamado desde `delete.rs:170`, `txn.rs:433`, `init.rs:871/927/1072` | O(N·M) por delete → O(N²·M) al purgar/recovery masivo |
| 7 | Wheels obsoletos en `dist/` (0.5.0) con pyproject en 0.10.0; pins de SDK inconsistentes (`>=0.6.1,<0.11.0`) | Bindings | `integrations/langchain/dist/vantadb_langchain-0.5.0-py3-none-any.whl` vs `pyproject.toml` | Riesgo de publicar un artefacto viejo |
| 8 | `EMBEDDED_SDK.md` documenta `store.scene_node_set/get/delete/list` con `SceneNodePage`, API que no existe | Docs | `docs/api/EMBEDDED_SDK.md:294-308` vs `src/entity/scene.rs:92,123,137,156` | El ejemplo no compila y la API real (`SceneNodeWrite`) queda indocumentada |

## Prioridad 1

| Hallazgo | Área |
|---|---|
| `bulk_import_file` acepta rutas absolutas y lee sin límite de tamaño → lectura arbitraria del host + OOM | Seguridad (`vantadb-mcp/src/validation.rs:80-91`) |
| Auth fail-open si faltan `api_key`/`jwt_secret`; `x-vanta-service-id` aceptado sin registro | Seguridad (`src/server/middleware.rs:73-80`, `state.rs:597-608`) |
| `SyncMode::Periodic` por defecto usa threshold=1 → equivale a `Always` y es el modo más lento | Arquitectura (`wal.rs:1112`) |
| Rebuild perezoso de IVF/SCANN bajo `Mutex` bloquea el search | Arquitectura (`index/graph/core.rs:41-51`) |
| `QUERY_LATENCY` solo se registra en el handler HTTP; path SDK/embebido ciego | Rendimiento (`src/server/handlers.rs:131`) |
| Adapters importan el alias deprecado `vantadb_py`; dos APIs JS distintas (WASM sync vs napi async) | Bindings |
| `GC_TTL.md` documenta `Vec<u64>` donde el código usa `Vec<u128>`; guías dicen "current v0.9.0" | Docs (`docs/user/operations/GC_TTL.md:20,33` vs `src/gc.rs:30`) |
| Test huérfano `tests/storage/cache_warming.rs` (sin `[[test]]`, nunca compila) | Tests (`Cargo.toml`) |
| Aserciones tautológicas `is_ok() \|\| is_err()` en tests de seguridad | Tests (`tests/security.rs:104,118,142…`) |

## Prioridad 2

- Recovery todo-o-nada: un tail truncado en un shard aborta el open de toda la BD (`wal_sharded.rs:82-105`).
- `AlignedBytes::zeroed` sin guard de `len == 0` → UB latente (`vfile_mmap.rs:467-484`).
- `ptr::read`/`ptr::write` manuales en fjall con restauración solo en el camino feliz (`fjall_backend.rs:604-627`).
- DiskANN con 4 mutex independientes: lecturas serializadas y actualización no atómica (`index/diskann.rs:55-58`).
- `scan` materializa la partición entera bajo el RwLock del backend (`fjall_backend.rs:173,415-425`).
- Descomponer `StorageEngine` (29 campos, god-object; `engine/mod.rs` 101 KB).
- `DEPRECATIONS.md` con ventanas vencidas; `public-api.txt` validado solo en test `#[ignore]`.
- Sin gate de rendimiento (benches solo nightly, comparación informativa).
- `.env.tokens` con un token vivo en claro (gitignored).

## Lo que está sano (no tocar)

- Búsqueda HNSW muy optimizada: pool de buffers, cero clones en `search_layer`, p99 2.41 ms / recall@10 0.9046 (`metricas/benchmarks/canonical_summary.json`).
- `unsafe` muestreado sin UB demostrable: comentarios SAFETY completos, cero unsafe en bindings Python/Node/WASM.
- Criptografía bien construida: AES-256-GCM, nonce por época persistida, JWT pineado a HS256.
- `IQL.md`, `scores.md`, `openapi.yaml` coinciden con el código real en los puntos muestreados.
- Docs con índices en sync y 0 enlaces internos rotos.

## Plan en 3 fases

**Fase 1 (esta semana)**
1. `wal.sync()` en `flush_locked`/close + test de crash por cada `SyncMode`.
2. `cargo update -p serde_json` (≥1.0.157) y `cargo deny check` verde.
3. Guard de CI por conteo de tests (parsear resumen de nextest/JUnit) + check de que todo `tests/**/*.rs` esté registrado en `Cargo.toml`.
4. Borrar wheels obsoletos de `dist/` y gate de versión antes de publicar.

**Fase 2**
5. Carril required (aunque sea parcial) para los binarios de durabilidad/almacenamiento.
6. Índice inverso de referencias para `remove_node`.
7. Endurecer `bulk_import_file` (rutas relativas + cap) y auth fail-closed.
8. Corregir `EMBEDDED_SDK.md` (SceneNodeWrite), `GC_TTL.md` (u128) y menciones a 0.9.0.

**Fase 3**
9. Descomponer `StorageEngine` y sacar rebuilds IVF/SCANN del lock.
10. Contrato JS único y paridad documentada; unificar pins de adapters a `>=0.10,<0.11`.
11. Gate de rendimiento con baseline bloqueante.

---

# PARTE II — INFORMES ORIGINALES DE CADA SUBAGENTE

## 1. Arquitectura del núcleo Rust (`vanta-arch`)

### 1) Resumen del diseño

Motor embebido monolítico: `StorageEngine` (fachada de 29 campos) coordina `StorageBackend` (Fjall default, RocksDB fallback, InMemory), `ShardedWal` (fsync configurable, replay con `checkpoint_seq`) e HNSW (`CPIndex`: DashMap shardeado + `ArcSwap` en el engine + orden de locks documentado), con IVF/SCANN perezosos. Encima: parser IQL → planner → physical_plan → executor → SDK. Formatos on-disk versionados con header, CRC y cadena de hashes; cifrado por artefacto. La corrección se apoya en failpoints, fuzz y tests de concurrencia.

### 2) Hallazgos

| Sev | Hallazgo | Evidencia | Por qué importa |
|---|---|---|---|
| ALTO | `flush`/`close` no fsyncan el WAL (solo backend y vfile); `WalWriter` no tiene `Drop` que sincronice | `storage/engine/maintenance.rs:57-73`, `sdk/builder.rs:448-455`, `wal.rs:1134-1138` | Con `Periodic`(N>1) o `Never`, cerrar la BD puede perder escrituras ya confirmadas ante corte de energía |
| ALTO | `SyncMode::Periodic` por defecto usa threshold=1 → fsync por registro, equivalente a `Always` | `wal.rs:1112`, `config.rs:141-148` | El default documentado como "alto throughput" es el modo más lento (10-100×), no el intermedio |
| ALTO | Escrituras serializadas por un `FairMutex` global que cubre WAL+store+cola HNSW | `storage/engine/mod.rs:370`, `storage/engine/insert.rs:202` | Ingesta multi-hilo limitada a un escritor; el batch amortiza pero no paraleliza |
| MEDIO | Búsqueda puede bloquearse en el rebuild perezoso de IVF/SCANN bajo `Mutex<Option<…>>` | `index/graph/core.rs:41-51` | Latencia de query impredecible: un rebuild completo serializado dentro del search |
| MEDIO | `scan` materializa la partición entera en `Vec` bajo el `RwLock` de lectura del backend | `backends/fjall_backend.rs:173,415-425` | Memoria O(partición) y bloqueo del backend durante el escaneo |
| MEDIO | DiskANN con 4 `Mutex` independientes (graph/vectors/bitsets/medoid) | `index/diskann.rs:55-58` | Lecturas serializadas y actualización no atómica entre estructuras si falla a mitad |
| MEDIO | Cifrado: fallback `Mutex<DecryptCache>` en el read path y espejo plaintext por segmento hasta 256 MiB en RAM; `unsafe impl Send/Sync for File` manual | `storage/vfile.rs:290-316,863,886-889` | Amplificación de memoria con clave activa; la corrección de concurrencia depende de invariantes no verificados por el compilador |
| MEDIO | Recuperación todo-o-nada: un tail truncado en un shard aborta el open de toda la BD (salvage destructivo) | `wal_sharded.rs:82-105` | Disponibilidad: un shard corrupto impide abrir; la elección evita pérdida silenciosa |

### 3) Riesgos arquitectónicos

- **Acoplamiento:** `StorageEngine` es un god-object (29 campos; `engine/mod.rs` 101 KB, `init.rs` 78 KB, `parser/mod.rs` 86 KB): un cambio de persistencia toca init/insert/maintenance a la vez.
- **Consistencia:** el WAL es la fuente de verdad; scalar/edge/text viven en RAM, se reconstruyen al abrir (`init.rs:313-318`) pero se actualizan fuera de `insert_lock` (`insert.rs:220-223`). La ventana es tolerable solo porque el open repara.
- **Escalabilidad:** escritura serializada + fsync por registro por defecto; lectura escala vía `ArcSwap` salvo rebuilds perezosos y locks de backend.

### 4) Recomendaciones

1. **Cerrar el hueco de durabilidad:** `wal.sync()` en `flush_locked` antes del checkpoint (o `Drop` que sincronice), y un test de crash por cada `SyncMode`.
2. **Hacer explícita la política por defecto:** `Periodic` con threshold > 1 o `Always` explícito; justificar con benches.
3. **Descomponer:** extraer `PersistenceCoordinator` (WAL+vector store+checkpoint) y `SecondaryIndexes`, y pasar los rebuilds IVF/SCANN a `ArcSwap`/build fuera de lock para que el search nunca bloquee.

SKILLS_CARGADAS: api-and-interface-design, database-design, documentation-and-adrs (aplicadas como criterio; sesión de solo lectura, sin carga vía tool).

---

## 2. Seguridad y FFI (`vanta-audit`)

### 1) Veredicto general

Sin UB demostrable en los `unsafe` muestreados: comentarios `SAFETY` completos, criptografía bien construida (AES-256-GCM, nonce por época persistida, JWT pineado a HS256) y cero `unsafe` en bindings Python/Node/WASM/FFI. Los riesgos reales son de cadena de suministro y de superficie de confianza, no de memoria.

### 2) Hallazgos

| Sev | Hallazgo | Evidencia | Impacto |
|---|---|---|---|
| ALTO | `serde_json 1.0.154` con RUSTSEC-2026-0650 (stack overflow al parsear JSON no confiable) y RUSTSEC-2026-0649 (RawValue sin validar); lo usa `axum` (cuerpos HTTP), `reqwest`, `tantivy` | `Cargo.lock:278`; `cargo audit`/`cargo deny` fallan | DoS por cuerpo JSON anidado en el servidor HTTP |
| MEDIO | `bulk_import_file` valida ruta solo contra `..`, `\` y NUL: **acepta rutas absolutas** y luego `read_to_string` sin límite de tamaño | `vantadb-mcp/src/validation.rs:80-91`, `handlers/tools.rs:3613-3625`, `src/sdk/importers/mod.rs:111-117` | Lectura arbitraria de ficheros del host hacia la BD consultable + agotamiento de memoria |
| MEDIO | Auth fail-open: sin `api_key` ni `jwt_secret` se sirve todo sin autenticar (solo warning) | `src/server/middleware.rs:73-80` | Una mala configuración expone la API entera |
| MEDIO | `x-vanta-service-id` se acepta como identidad `Service` sin validar contra registro alguno | `src/server/state.rs:597-608` | Cualquiera con el bearer compartido suplanta cualquier servicio |
| MEDIO | `AlignedBytes::zeroed` no guarda `len == 0`; `alloc_zeroed` con layout de tamaño 0 es UB, invariante solo documentada | `src/storage/vfile_mmap.rs:467-484` | UB latente si un llamador pasa 0 |
| MEDIO | `unsafe` de `ptr::read`/`ptr::write` sobre valor bloqueado con drop manual: un brazo de error sin restauración = doble free | `src/backends/fjall_backend.rs:604-627` | UB en el camino de error; requiere Miri/Loom |
| BAJO | `chrono 0.4.45` sin mantenimiento (RUSTSEC-2026-0543) listado como ignore pero no detectado por deny; `pin-project-lite 0.2.17` yanked | `deny.toml:21`, `Cargo.lock:222` | Deriva de configuración / higiene |
| BAJO | `.env.tokens` con token de Discord vivo en claro en el workspace | `.env.tokens:2` (gitignored, no trackeado) | Exposición local del secreto |

### 3) Qué NO pude verificar

- **Miri no disponible** en el toolchain `1.95.0-x86_64-pc-windows-msvc` → los ~85 `unsafe` fueron revisados estáticamente, no validados dinámicamente. Loom tampoco se ejecutó.
- Gate ast-grep/semgrep no ejecutado (configs en `.opencode` fuera de este árbol).
- Escaneo de secretos limitado al working tree; no se recorrió el historial git.
- No leí los 85 sitios `unsafe` línea a línea: muestreé los de mayor riesgo (mmap/SIGBUS, alloc, kernel SIMD, FFI wasm, `index_port`).
- El árbol está sucio (`src/config.rs`, `error.rs`, `lib.rs` modificados, `src/admission.rs` nuevo): el dictamen aplica al working tree, no a un tag.

### 4) Top 3 acciones inmediatas

1. `cargo update -p serde_json` a ≥1.0.157 y re-ejecutar `cargo deny check` hasta verde.
2. Endurecer `bulk_import_file`: rechazar rutas absolutas y cap de tamaño antes de leer (o documentarlo explícitamente como frontera local de confianza).
3. Hacer la auth fail-closed (exigir flag explícito de dev-insecure) y validar `x-vanta-service-id` contra un registro de servicios configurado.

---

## 3. Rendimiento y observabilidad (`vanta-tuner`)

### 1) Situación

El núcleo de búsqueda HNSW está muy optimizado (pool de buffers, cero clones en `search_layer`, métricas Prometheus + OTEL + `/metrics`). El baseline canónico medido es sano: **p99 2.41 ms, recall@10 0.9046** (`metricas/benchmarks/canonical_summary.json`). Los problemas reales no están en el loop de búsqueda sino en **borrado** (scan global por nodo), **serialización de escrituras** (un único `insert_lock` sobre WAL) y **asignaciones por consulta**.

### 2) Hallazgos

| Sev | Hallazgo | Evidencia | Coste esperado |
|---|---|---|---|
| **ALTO** | `remove_node` recorre TODAS las listas de vecinos de la capa al borrar un nodo (iter global DashMap + `contains`). Se invoca en cada delete y en recovery/startup. | `src/index/neighbor_index.rs:231-236`; llamados `delete.rs:170`, `txn.rs:433`, `init.rs:871/927/1072` | O(N·M) por delete → O(N²·M) al purgar/recovery masivo; bloquea shards globales |
| **ALTO** | `insert_lock` (FairMutex único) se retiene sobre `wal.append` + `apply_insert` + `drain_hnsw_batch`. Todo insert individual se serializa con la durabilidad del WAL. | `src/storage/engine/insert.rs:201-217`; `mod.rs:370,1503-1516` | Write throughput ≈ 1/latencia-fsync bajo concurrencia; solo `batch` lo amortiza |
| **MEDIO** | `HashSet` de visitados asignado por consulta, no reutilizado del pool (a diferencia de los `NeighborVec`). | `src/index/search/nearest.rs:145-149` | 1 alloc/query en hot path de búsqueda |
| **MEDIO** | `QUERY_LATENCY` solo se registra en el handler HTTP; el path SDK/embebido no emite latencia de query. | `src/server/handlers.rs:131` (único call site real) | Ceguera de p99 en despliegues embebidos/MCP |
| **MEDIO** | Clones de `UnifiedNode` por insert (`node.clone()` ×2 en el path y ×1 en WAL). | `insert.rs:164,204`; `insert.rs:358` | Alloc + copia de payload por escritura |
| **BAJO** | Sin métrica de espera/timeout del pool de conexiones ni de rechazos por rate limit (hay control, no observación). | `src/connection_pool.rs:63`; `bootstrap.rs:101-104` | Contención invisible hasta que aparece `Timeout` |
| **BAJO** | `get_neighbors` (variante que clona) sigue siendo API pública usada por consumidores no-search. | `neighbor_index.rs:75-77` | O(M) alloc por acceso si se usa en ruta caliente |

### 3) Huecos de medición

`canonical_p99` mide solo `CPIndex` puramente en memoria con `FilterBitset::all_set()`. **No** cubre: búsqueda filtrada (ACORN), híbrida (BM25+vector), path en disco/vfile, concurrencia/contención del `insert_lock`, throughput sostenido de escritura, memoria RSS ni tamaño de binario. No hay profile de flamegraph versionado para el delete path.

### 4) Top 3 optimizaciones

1. **Índice inverso de referencias para `remove_node`**: mantener `id → [(owner,layer)]` (o reusar `inbound`) y tocar solo los shards afectados en vez de iterar todo el mapa. Convierte O(N·M) en O(grado entrante).
2. **Amortizar el `insert_lock`**: agrupar `wal.append` en lote y sacar `apply_insert`/stats de la sección crítica (ya parcialmente hecho para stats), o WAL por shard. Benchmark: `wal_throughput` + `ingestion_concurrent`.
3. **Pool del `HashSet` de visitados** (igual que `pool::take_nl`) y métrica de latencia en el path SDK, para cerrar el alloc por query y la ceguera de p99 embebido.

> Artefactos usados: `canonical_summary.json`, `encrypted_summary.json`, `hybrid_recall.json`, `src/index/search/*`, `src/index/neighbor_index.rs`, `src/storage/engine/insert.rs`, `src/metrics/core/registry.rs`. Memoria/binario/throughput: **not measured**.

---

## 4. Bindings e integraciones (`vanta-worker`)

### 1) Mapa de piezas y estado

- **Rust nativo**: `vantadb-ffi-core` (409 líneas) + núcleo en `src/`.
- **Python (PyO3/maturin)**: `vantadb-python` (4.9k líneas Rust) → módulo nativo `vantadb_py`, alias `vantadb`.
- **JS triple**: `vantadb-wasm` (wasm-bindgen, 5.5k), `vantadb-ts` (wrapper npm, 9.2k, sync), `vantadb-node` (napi-rs, 7k, async).
- **Servicios**: `vantadb-mcp` (31k), `vanta-proxy` (17.5k, *frozen* hasta 1.0.0), `vanta-memory` (47k), `vantadb-server`.
- **Integraciones**: 8 adapters Python (langchain, llamaindex, crewai, dspy, haystack, letta, mem0, ollama, openai) sobre `vantadb_py`.
- Estado general: maduro y testeado, pero con **drift de versiones y paridad API desigual entre plataformas**.

### 2) Hallazgos

| Sev | Hallazgo | Evidencia | Impacto |
|---|---|---|---|
| ALTO | Wheels `dist/` obsoletos (0.5.0) mientras pyproject declara 0.10.0 | `integrations/langchain/dist/vantadb_langchain-0.5.0-py3-none-any.whl` vs `integrations/langchain/pyproject.toml` | Riesgo de publicar artefacto viejo |
| ALTO | Pins inconsistentes y techo `<0.11.0` con SDK 0.10.0 | `integrations/*/pyproject.toml` (`>=0.6.1,<0.11.0`; ollama/openai `>=0.5.0`) | Rompe en el próximo minor; bases distintas |
| ALTO | Todos los adapters importan el nombre **deprecado** | `integrations/langchain/vantadb_langchain/vectorstore.py:8` (`import vantadb_py`); `vantadb-python/pyproject.toml:44` `module-name="vantadb_py"` | DeprecationWarning en cada import; deuda hacia 1.0.0 |
| ALTO | Dos APIs JS distintas: `vantadb` (WASM, sync) vs `vantadb-node` (napi, async) | `vantadb-node/index.d.ts:651-803` (versions, getVersion, vacuum, memoryRecall, checkpoint*) vs `vantadb-ts/src/vantadb.ts:58-148` | Usuario elige runtime y obtiene API diferente |
| MEDIO | `search` Python es posicional largo; TS/WASM/node usan objeto `SearchRequest` | `vantadb-python/src/lib.rs:1552` | Portar código entre lenguajes no es trivial |
| MEDIO | `search_vector` devuelve tuplas `(u128,f32)` en Python vs `{node_id:string,distance}` en TS | `vantadb-python/src/lib.rs:2315-2332`; `vantadb-ts/src/vantadb.ts:1039` | `node_id` int vs string; consumidores divergen |
| MEDIO | WASM no expone features del núcleo que Python sí | `vantadb-wasm/src/lib.rs` (sin `memory_capture/recall`, `query_structured`, `search_batch`, `embed_texts`, `verify_export_integrity`) | Feature parity incompleta en browser |
| BAJO | `expect` en código de producción MCP | `vantadb-mcp/src/server.rs:97` `.expect("ServerInfo serializes")` | Pánico teórico en arranque |

### 3) Inconsistencias entre bindings

- **API**: requests como objeto (TS/WASM/node) vs argumentos posicionales (Python, `count`, `search`, `delete_by_filter`).
- **Ids**: `u128` nativo en Python; `string`/`bigint` en JS (limitación real de JS, pero obliga a conversión).
- **Errores**: Python usa jerarquía tipada de 11 clases; WASM prefija `[ERR_CODE:...]` y añade `.code`/`vanta_code`; TS remapea en `errors.ts`; node usa `napi::Error`. Tres modelos de error distintos sobre el mismo núcleo.
- **Semántica**: `forget` presente en WASM/TS/node, ausente en la superficie Python visible del mismo nombre.
- **Cobertura**: node > Python > WASM en número de operaciones.

### 4) Top 3 mejoras

1. **Gate de artefactos**: borrar `dist/` obsoletos y CI que compare versión de wheel/tarball contra `pyproject`/`Cargo` antes de publicar.
2. **Unificar el pin de SDK** de todos los adapters (`>=0.10,<0.11`) y migrarlos a `import vantadb`, eliminando el uso del alias deprecado.
3. **Contrato JS único**: extraer una interfaz canónica (objeto-request, async) compartida por `vantadb` (WASM) y `vantadb-node`, con matriz de paridad documentada y testeada.

> Nota: `vanta-proxy` está congelado por diseño; `vanta-memory` es el mayor consumidor de la API del núcleo y concentra adapters/gateway/context_engine.

---

## 5. Documentación y contrato API (`vanta-docs`)

### 1) Veredicto

Documentación por encima de la media: índices generados en sync, 0 enlaces internos rotos, `openapi.yaml` coincide con el router (39 paths), `IQL.md` coincide con el parser real (`IQL_VERSION=4`, `iql_supports`, `parse_iql` presentes en el golden) y `scores.md` cita constantes que existen en las líneas indicadas. Los fallos son derivas puntuales: un ejemplo que no compila, tipos/versiones desactualizados y ventanas de deprecación vencidas.

### 2) Hallazgos

| Sev | Problema | Evidencia | Consecuencia |
|---|---|---|---|
| **ALTO** | `EMBEDDED_SDK.md` documenta `store.scene_node_set/get/delete/list` con `SceneNodePage`, métodos que no existen | `docs/api/EMBEDDED_SDK.md:294-308` vs `src/entity/scene.rs:92` (`set(SceneNodeWrite)`), `:123` (`get`), `:137` (`delete`), `:156` (`list`) | El ejemplo no compila; la API real (`SceneNodeWrite`) queda indocumentada |
| **MEDIO** | `GC_TTL.md` documenta `index_ttl: BTreeMap<u64, Vec<u64>>` | `docs/user/operations/GC_TTL.md:20,33` vs `src/gc.rs:30` (`BTreeMap<u64, Vec<u128>>`) | Lectores asumen IDs de 64 bits; un cast a `u64` truncaría el node id |
| **MEDIO** | `DEPRECATIONS.md` tiene objetivos de remoción vencidos o contradictorios | `docs/api/DEPRECATIONS.md:65` (`VantaHeader` → v0.9.0, aún público en 0.10.0: `tests/api/public-api.txt`); `:49` (`EncryptionStream` → v0.10.0, pero el propio texto dice que se conserva) | El registro deja de servir para planear migraciones |
| **MEDIO** | Guías de usuario afirman "current v0.9.0" con el workspace en 0.10.0 | `docs/user/QUICKSTART.md:5,11` (y pin `vantadb-py==0.9.0`); `docs/user/operations/EXPERIMENTAL_FEATURES.md:5,11` vs `Cargo.toml:841` | El quickstart instala una versión anterior a la actual |
| **BAJO** | `HTTP_API.md` declara `openapi.yaml` "single source of truth" con excepciones fuera del parity script | `docs/api/HTTP_API.md:13-18`, `:792-815` | Divergencia silenciosa posible en MCP proxy y rutas experimentales |
| **BAJO** | El contrato congelado `public-api.txt` solo se valida en un test `#[ignore]` con nightly | `tests/api/public_api.rs` | La deriva del contrato público se detecta solo en el job dedicado |

### 3) Docs que prometen lo que el código no hace

- `EMBEDDED_SDK.md` promete una API de scene-nodes inexistente (métodos posicionales `scene_node_*`).
- `GC_TTL.md` promete IDs de 64 bits donde el código usa `u128`.
- `DEPRECATIONS.md` promete remociones en v0.9.0/v0.10.0 que no ocurrieron.
- `QUICKSTART.md` promete validar "el boundary actual v0.9.0".
- En sentido inverso no encontré casos: `IQL.md`, `scores.md`, `ERROR_HANDLING.md`, `PYTHON_SDK.md` y `NODE_SDK.md` coinciden con el código en los puntos muestreados.

### 4) Top 3 arreglos

1. Reescribir el ejemplo Scene Nodes de `EMBEDDED_SDK.md` con `SceneNodeWrite` + `set/get/delete/list`, y cubrirlo con el gate de doc-examples.
2. Corregir `GC_TTL.md`: `Vec<u64>` → `Vec<u128>`.
3. Purgar `DEPRECATIONS.md` y actualizar a 0.10.0 las menciones "current v0.9.0" (`QUICKSTART.md`, `EXPERIMENTAL_FEATURES.md`) y el pin de ejemplo.

### Nota final del subagente

Confirmado por el escaneo en background: `VANTADB_INGEST_CONFIG` y `VANTADB_SCHEDULER_INTERVAL_MS` existen en `vanta-memory` (la guía de configuración es correcta ahí). `VANTADB_DIAGNOSTICS_AUTOWRITE` no aparece como literal fuera de docs, pero `diagnostics_autowrite` sí es un campo real de `Config` (`src/config.rs:1307`) y la carga de env puede ser genérica por prefijo — sin evidencia concluyente no se eleva a hallazgo. No cambia el veredicto: 6 hallazgos (1 ALTO, 3 MEDIO, 2 BAJO) y los mismos top 3 arreglos.

---

## 6. Tests, CI y tooling (`general`)

### 1) Diagnóstico

El harness es maduro en supply-chain, Miri, API pública y pins, pero **la suite que bloquea merges no ejecuta los tests de durabilidad/almacenamiento**: el `default-filter` de nextest excluye 51 binarios y el carril required de Linux hereda ese filtro. El guard llamado "Tests Executed" sólo mira la conclusión del *job*, no cuántos tests corrieron, así que una suite vaciada sigue verde. Además hay un fichero de test huérfano que Cargo nunca compila y aserciones de seguridad tautológicas que no pueden fallar.

### 2) Hallazgos

| Sev | Hallazgo | Evidencia | Consecuencia |
|---|---|---|---|
| CRÍTICO | El carril required excluye `storage`, `mutations`, `wal_resilience`, `durability_recovery`, `crash_injection`, `gc`, `mmap_index`, `schema_evolution`, `property_durability`… sólo corren en cert (semanal) / nightly | `.config/nextest.toml:25-82`; `ci-rust.yml:858-861`, `:1022`; `certification.yml:234-266` | Un fallo de WAL/recuperación/crash se mergea a develop/main sin que ningún gate lo vea |
| ALTO | `Tests Executed (guard)` valida resultados de jobs, nunca conteo de tests; un cambio de filtro que vacíe una suite queda verde | `ci-rust.yml:1093-1177` | Ejecución silenciosa de cero tests con el candado cerrado |
| ALTO | Test huérfano: `tests/storage/cache_warming.rs` existe pero no tiene `[[test]]` y Cargo no auto-descubre subdirectorios | `tests/storage/cache_warming.rs:1-14`; ausente en `Cargo.toml` | Cobertura aparente: el cache-warmer no se verifica nunca y el fichero no puede fallar |
| MEDIO | Aserciones tautológicas `result.is_ok() \|\| result.is_err()` en tests de seguridad | `tests/security.rs:104,118,142,161,178,339,546,575,678`; `tests/security/security_audit.rs:59,238,294` | Tests de seguridad que siempre pasan: no prueban nada |
| MEDIO | Coverage 80% medido sobre el mismo subconjunto reducido (perfil audit) y excluyendo server/mcp/wasm | `ci-rust.yml:1383-1393` | El porcentaje sobreestima la cobertura real: módulos sin test no cuentan |
| MEDIO | `retries = 1` en audit y chaos: una carrera pasa al reintento | `.config/nextest.toml:104,169` | Data races tratadas como "flake", merge verde |
| MEDIO | MSRV/minimal-versions es advisory (`continue-on-error`) con `rust-version = 1.95.0` | `ci-rust.yml:1335`; `Cargo.toml:843` | Un bump de dependencia puede subir el MSRV real sin bloquear |
| BAJO | Sin gate de rendimiento: benches sólo nightly y la comparación de baseline es informativa | `certification.yml:1060` | Regresiones de p99/throughput llegan a producción sin señal |

### 3) Áreas sin cobertura que más duelen

- **Durabilidad y recuperación**: WAL, crash injection, rollback, reconstrucción de índices.
- **Concurrencia real**: `multi_process_lock`, `concurrency_parity`, multi-writer (sólo 2 hilos en CI además).
- **Backends de almacenamiento**: fjall/rocksdb (`backend_tests`), mmap.
- **Fuzz**: el corpus está fuera del workspace y no se ejecuta en PRs.
- **server/mcp/wasm**: excluidos de coverage y de los tests required.

### 4) Top 3 mejoras del harness

1. **Meter un carril required (o sharding required) para los binarios de durabilidad/almacenamiento**, aunque sea una porción por PR y el resto nightly bloqueante. Sin esto, el 80% de cobertura descansa sobre la mitad fácil.
2. **Que `tests-guard` mida conteos, no sólo conclusiones**: parsear el resumen de nextest/JUnit y exigir un mínimo por suite; añadir un check de integridad del repo que falle si algún `tests/**/*.rs` no está registrado en `Cargo.toml`.
3. **Prohibir aserciones tautológicas** (lint propio o gate grep sobre `is_ok() || is_err()` y equivalentes) y calcular coverage sobre el conjunto completo de binarios, no sobre el filtro reducido.

*Sólo lectura: no se modificó nada.*

---

# PARTE III — HANDOFF PARA EL SIGUIENTE SUBAGENTE

## Contexto

- Repo: `C:\Users\Eros\VantaDB Proyect\VantaDB`
- Informe: `C:\Users\Eros\AppData\Local\Temp\opencode\vantadb-analisis\INFORME.md` (esta carpeta temp es volátil: si el informe importa, cópialo antes de limpiar temp).
- El working tree tiene 4 cambios locales PREEXISTENTES que NO son de este análisis y NO debes tocar: `M src/config.rs`, `M src/error.rs`, `M src/lib.rs`, `?? src/admission.rs`.
- Las severidades son de los subagentes. Ninguna cita se re-auditó una a una: **verifica la evidencia antes de actuar**.

## Cómo retomar

1. Lee la Parte I y elige UN hallazgo P0.
2. Abre cada `file:line` citado y confirma que el problema existe tal cual. Si no se reproduce, márcalo como "no confirmado" en vez de "arreglarlo" a ciegas.
3. Trabaja en una copia aislada o worktree (`git clone` a temp, `CARGO_TARGET_DIR` fuera del repo) hasta que el dueño autorice cambios en el árbol principal.
4. Para cada hallazgo, exige el contrato completo: **reproducir → test RED → fix → test GREEN → sin tocar áreas sanas**.

## Comandos útiles

```powershell
cd "C:\Users\Eros\VantaDB Proyect\VantaDB"
cargo test -p vantadb --test joins          # tests de físico/join
cargo nextest run -p vantadb               # suite por binario
cargo deny check                          # RUSTSEC / licencias (falla hoy por serde_json)
cargo audit                               # advisories
git status --short                        # confirmar que no se tocó nada ajeno
```

## Definición de hecho (por hallazgo)

- [ ] El hallazgo se reprodujo (comando o test concreto anotado).
- [ ] Test que falla por la razón correcta (no por compilación).
- [ ] Fix en la causa raíz, no en el síntoma.
- [ ] Test que pasa + suite del área sin regresiones.
- [ ] `git diff` acotado: no incluye los 4 cambios locales preexistentes ni refactors oportunistas.
- [ ] Evidencia file:line actualizada en el informe.

## Orden recomendado (Fase 1)

1. **P0-1** fsync del WAL en `flush`/close + test de crash por cada `SyncMode` (arquitectura).
2. **P0-4** `cargo update -p serde_json` a ≥1.0.157 y `cargo deny check` verde (seguridad).
3. **P0-3** guard de CI por conteo de tests + check de tests huérfanos (tests/CI).
4. **P0-7** wheels obsoletos de `dist/` y gate de versión antes de publicar (bindings).

P0-2 (carril required de durabilidad) y P0-5/6 (insert_lock, remove_node) son cambios de mayor riesgo: plan separado y revisión independiente antes de merge.

## Guardarraíles

- No refactorizar de paso. Un hallazgo por cambio.
- No tocar `vanta-proxy` (congelado por diseño hasta 1.0.0).
- No descomponer `StorageEngine` en la misma tanda que un fix funcional.
- Áreas sanas (HNSW search, criptografía, IQL/OpenAPI): solo se tocan si un hallazgo lo exige con evidencia.
- Si el fix cambia el default de `SyncMode` o el formato en disco, es una decisión de dueño: propón, no apliques.
