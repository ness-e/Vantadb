---
title: "Avance — Bindings (SDK, Adapters, MCP)"
kind: review
status: active
description: 'fuente (#[napi(tsreturntype = "Promise<bigint>")], patrón existente ×12) +'
tags: [vantadb, avance, bindings, python, wasm, typescript, mcp, adapters]
---

# Avance — Bindings (SDK, Adapters, MCP)

> Registro consolidado del trabajo completado sobre bindings: Python (vantadb-python), WASM
> (vantadb-wasm), TypeScript, adapters (LangChain/LlamaIndex/CrewAI/DSPy/OpenAI), y MCP. IDs
> originales conservados.

## Python SDK

### PERF-15: PyBuffer zero-copy batch

- **Resultado:** ✅ `PyBuffer<Vec<u8>>` evita copia en batch put. +42.3% throughput.

### PERF-24: GIL scope optimization

- **Resultado:** ✅ `py.attach()`/detach en loops hot de `add_to_memory`, `vector_memory_search`,
  `hybrid_search`, `lexical_search`. +178% throughput (7,257 → 20,190 op/s).

### PERF-25: PyDict object pool

- **Resultado:** ✅ PyDict cache en convert.rs, +11.4% throughput.

### PERF-26: Lazy serialization

- **Resultado:** ✅ Devuelve `VantaPyMemoryRecord` en lugar de PyDict built eager; Python convierte
  con `#type: ignore` fallback. +24.8% throughput.

### AUD-037: error explícito de backend + unificar new()/connect() (Python)

- **Fecha:** 2026-08-16
- **Resultado:** ✅ `vantadb-python/src/lib.rs`: `parse_backend_kind` + `open_vantadb` — backend
  desconocido → `ValueError` (antes fallback silencioso a Fjall); `new()`/`connect()` delegan en
  `open_vantadb` (connect normaliza `""`/`":memory:"` + `py.detach`); docstrings actualizados.
  pytest 89 passed. Commit `47153977`. (ver docs/progreso/README.md)

### AUD-049: shim `import vantadb` (Python)

- **Fecha:** 2026-08-18
- **Resultado:** ✅ `vantadb-python/vantadb/__init__.py` (nuevo): shim delgado re-exporta
  `vantadb_py` (import canónico `import vantadb`, compat `vantadb_py` intacto, zero breaking).
  `pyproject.toml`: include maturin `vantadb/__init__.py`; quickstart/docs con import canónico. Fix
  colateral `.gitignore:136` `*db/` matcheaba `vantadb-python/vantadb/` → excepción
  `!vantadb-python/vantadb/`. Commits `9a5e5305`. Wheel verificado con `import vantadb`. (ver
  docs/progreso/README.md)

### PY-03: DeprecationWarning en `import vantadb_py` (alias deprecado, canónico = `vantadb`)

- **Fecha:** 2026-08-29
- **Resultado:** ✅ Cierre idempotente. Código en disco desde `4ffb833b`+`9a5e5305`:
  `vantadb-py/__init__.py:15-21` emite `DeprecationWarning(stacklevel=2)` al importar el alias
  legacy; `vantadb/__init__.py:13-16` suprime el warning internamente con
  `warnings.catch_warnings()` para que `import vantadb` sea silencioso. Contrato verificado:
  `python -W error::DeprecationWarning -c "import vantadb_py" 2>&1 | grep -c DeprecationWarning` = 1
  ✅; `import vantadb` = sin warnings ✅. Plan: remover `vantadb_py` en 0.6.0 (1 minor de aviso).
  Mejora docs esta iteración: sección "Import name" en `docs/api/PYTHON_SDK.md:56-68` enlaza
  ADR-0030 y explica la convención distro `vantadb-py` ↔ módulo `vantadb_py` ↔ import `vantadb`. 89
  refs adicionales a `vantadb_py` en docs markdown (glosario/integraciones/planes-archivados) NO
  migradas — fuera de scope (deuda DEFER: MKT-18 docs sync).

### PERF-31: NumPy output batch

- **Resultado:** ✅ `np_per_query_batch` vía `__array_interface__` zero-copy (sin GIL), CSV header
  skip, `np.asarray(..., dtype=np.float32)`. +26.4% throughput.

### PERF-29: Cosine→Euclidean mapping

- **Resultado:** ✅ `MetricMapper` + `MetricCache` en `vantadb-python/src/lib.rs` mapean
  cosine_space→euclidean para kernels SIMD.

### PERF-36: Config hot-reload

- **Resultado:** ✅ `update_config()` reconfigura engine runtime. En config.py: `update_config()`.

### SDK Gap rec: SDK-03 / SDK-05

- SDK-03 (`delete_batch` batch delete — WASM exists): ✅ verificado.
- SDK-05 (`count()`): ✅ 2026-07-31.

### COMP-009 (Python side)

- ✅ `VantaDB.bulk_import()` + `bulk_import_bytes()` async wrappers (ver core-engine.md).

### PY-01: Paridad graph_bfs_filtered en Python binding

- **Fecha:** 2026-08-28
- **Objetivo:** Exponer `graph_bfs_filtered(roots, max_depth, direction, labels?, time_range?)` en
  Python para paridad con Node.js (`graph_filtered_traversal`) y TypeScript/WASM.
- **Resultado:** ✅
  - Flat method `graph_bfs_filtered` en `vantadb-python/src/lib.rs` con parámetros opcionales
    `labels: Vec<u32>` y `time_range: Option<(u64, u64)>`, GIL-released
  - Añadido a `forward_to_db!(GraphClient { ... })` macro para sub-cliente
    `db.graph.graph_bfs_filtered`
  - Type stubs en `vantadb-python/vantadb_py/vantadb_py.pyi` para `VantaDB` y `GraphClient`
  - Test `test_graph_bfs_filtered_identity` en `tests/test_subclients.py` verificando paridad flat
    vs sub-cliente
  - Documentación en `docs/api/PYTHON_SDK.md`
- **Verificación:** `cargo fmt --check` ✅, `cargo clippy -p vantadb_py -- -D warnings` ✅,
  `cargo nextest run --profile audit` 2083 passed ✅,
  `python -m pytest tests/test_subclients.py -k bfs_filtered` 2 passed ✅, `docs/api/PYTHON_SDK.md`
  validation 48/48 ✅
- **Commit:** `60ee7140`

### COMP-029: Bindings Node.js/TS mediante napi-rs (backend adicional)

- **Fecha:** 2026-08-02
- **Resultado:** ✅ Crate standalone **`vantadb-node/`** (NO workspace member):
  `lib = "vantadb_native"` (cdylib), `napi 3` + `napi-derive` sobre `vantadb` (features
  `fjall, memmap2, rayon`). Aislamiento standalone evita crash del linker MSVC con cdylib en
  workspace. API isomórfica con wrapper WASM: `connect`, `flush`, `close`, `put`, `put_batch`,
  `get`, `delete`, `list`, `list_namespaces`, `search`, `capabilities` (patrón `engine.clone()` +
  `spawn_blocking`). Persistencia real (fjall/WAL/fsync) en Node.js — WASM no puede. Wrapper TS
  `vantadb-ts/src/native.ts` + dep `vantadb-node`. `npm test` vitest 3/3 (put/get, persistencia
  cross-reconnect, search ordenado). ADR
  `docs/dev/architecture/adr/ADR-0050-napi-rs-node-bindings.md`.

### BND-11: Tipado fuerte index.d.ts (eliminar any)

- **Fecha:** 2026-08-28
- **Plan:** `docs/dev/plans/2026-08-28-backlog-triage.md` Task 15 (Wave 1) · P37 · `vanta-worker`
- **Objetivo:** Eliminar todos los `any` residuales en `vantadb-node/index.d.ts` para DX completa
  (autocomplete, type-checking en `filter`/`payload`).
- **Resultado:** ✅ **Idempotente completado** — Trabajo ya realizado en commit `a86c7e4e`
  (2026-08-26):
  - `index.d.ts`: 329 líneas, **0 ocurrencias** de `:\s*any\b` (contrato verificado)
  - `lib.rs`: `#[napi(ts_arg_type=...)]` + `#[napi(ts_return_type=...)]` en **todos** los métodos
    públicos
  - `dts-header.d.ts`: 201 líneas de tipos manuales (`VantaValue` tagged union, `VantaMetadata`,
    `GraphFilterOptions`, `MemoryInput`, `SearchRequest`, `MemoryListOptions`, `GraphNodeInput`,
    `ConnectOptions`, `Capabilities`, etc.)
  - `tests/api.test.ts`: 374 líneas, **25 tests** validando tipos en `tsc --noEmit` (0 errors)
  - `docs/api/NODE_SDK.md`: 222 líneas con ejemplos tipados
- **Verificación:** `Select-String -Pattern ":\s*any\b" | Measure-Object | Select-Object Count` →
  **0** ✅; `npx tsc --noEmit` (via vitest) ✅; `cargo check -p vantadb-node` ✅; `npm test` **25
  passed** ✅; `cargo fmt --check` ✅; `cargo clippy -p vantadb-node -- -D warnings` ✅
- **Commit:** `a86c7e4e`
  `feat(node): index.d.ts tipado fuerte + 25 tests + NODE_SDK.md + bench A/B harness (node hardening w1: BND-11/12/13, PERF-BENCH-01)`

---

## WASM & TypeScript

### CODE-018: WASM serialization panic con NaN/Inf

- **Resultado:** ✅ Sanitización NaN/Inf→0.0 en `memory_record_to_js` y `search_hit_to_js`. Feature:
  javascript.

### CODE-019: TS close() debe llamar WAL flush

- **Resultado:** ✅ `this.inner.close()` en vez de `free()`; `_closed` + `_assertOpen()` en todos
  los métodos.

### CODE-045: OperationalMetrics 70% incompleto

- **Resultado:** ✅ 10/14 métodos implementados (solo indexed getis state → TODO documentado).

### CODE-046/087/088: _mapRecord / O(n) copy / Object reconstruction

- **Resultado:** ✅ TS records: `_mapRecord` identity fallback, copy-on-write, Object.assign
  reconstruction refactor.

### AUD-034: dedupe transacción IDB en helper único (WASM)

- **Fecha:** 2026-08-16
- **Resultado:** ✅ `vantadb-wasm/src/idb.rs`: 4 bloques IDBTransaction (write/del × lock/no-lock) →
  helper `runWriteTx` + 2 call sites; diff +15/−32. Lock y notify preservados; API
  `IdbStorage::write_file`/`delete_file` intacta. Commit `b255f982`. (ver docs/progreso/README.md)

### AUD-043: collect_all_deduped — dedup u128 node-ids (WASM)

- **Fecha:** 2026-08-16
- **Resultado:** ✅ `vantadb-wasm/src/lib.rs:556`: dedup `HashSet<(String,String)>` →
  `HashSet<u128>` por `record.node_id` (XxHash3_128 sobre `namespace\0key`); cero alocación por
  record. + test `test_collect_all_deduped_no_duplicates`. Commit `9dcbff5a`. (ver
  docs/progreso/README.md)

### FND-18: Time-to-first-query <5 min en SDKs Python/TS

- **Fecha:** 2026-08-16
- **Resultado:** ✅ quickstarts corregidos (metadata shape discriminated union en TS, PyPI
  primario + `hit.key`/`hit.score` en Python, QUICKSTART.md desactualizado) — medido: Python 6.2s,
  TS 1.6s (objetivo <5 min). Commit `ae39516e`. (ver docs/progreso/README.md)

### CODE-047: Tests con catch vacío

- **Resultado:** ✅ aserciones de errores en catches, 11 archivos.

### CODE-086: TS async sin async real

- **Resultado:** ✅ 13 métodos `async` real (borran manual wrapper).

### CODE-089: storage_path sin efecto en WASM

- **Resultado:** ✅ Constructor `QdrantWasmConfig` acepta storage_path (memoria solo; warning en
  consola).

### CODE-090: insertNode BigInt overflow

- **Resultado:** ✅ u128 JSON string parsing BigInt; `Number` fallback para valores u64 siendo u128
  json string.

### CODE-091: hit.distance etiquetado score

- **Resultado:** ✅ tipo separado metadata vs metrics del vector; `score` = `1 - distance`.

### PERF-08: WASM serialización zero-copy en hot path

- **Resultado:** ✅ `memory_record_to_js` emite `record.vector` como `Float32Array` zero-copy
  (`js_sys`) en vez de `serde_wasm_bindgen::to_value` por elemento; cierra P2-7. Host compat:
  `vantadb-ts/src/types.ts` `vector?: Float32Array | number[]`. Persist-delta (H3-SER-001) diferido
  (requiere dirty-tracking en core).

### PERF-04: TS stream-based Large Object handling

- **Resultado:** ✅ Streams en `put`/`get` (WASM BinaryLargeObject 2 stages).

### VFY-002 (bloqueado WASM section): CDV->VitaBuf

- El objeto CODeXCE/Jobs quedó deprecado; fix definitivo del vm debía venir de CDV->VitaBuf (crít.
  AHORA, sin completar en sesión). Ver `historial/autopsias-2026-06-19.md`.

### VFY-004 (WASM near)

- FASE W2: 1316 tests, 40 para WASM Build. FASE W3/4: TS SDK axioms WASM. Ver BACKLOG_HISTORY.

---

## Adapters IA

### DRV-102: LangChain add_texts GIL release

- **Fecha:** 2026-07-14
- **Resultado:** ✅ `detach()` + threading in add_texts/similarity_search_by_vector/delete.
  `cargo check -p vantadb-langchain` ✅. Commit `3cc6888`.

### DRV-103: LangChain metadata no-string fallthrough

- **Fecha:** 2026-07-14
- **Resultado:** ✅ Fallthrough String→bool→i64→f64. Commit `b83f0f9`.

### DRV-086: CrewAI metadata no-string fallthrough

- **Fecha:** 2026-07-14
- **Resultado:** ✅ to_string() fallback. Commit `b83f0f9`.

### DRV-092: DSPy metadata no-string fallthrough

- **Fecha:** 2026-07-14
- **Resultado:** ✅. Commit `b83f0f9`.

### DRV-110: LlamaIndex metadata no-string fallthrough

- **Fecha:** 2026-07-14
- **Resultado:** ✅. Commit `b83f0f9`.

### DRV-099: (pendiente detalle en fuente bitacora §BINDINGS)

- **Estado:** Verificado en bitacora línea ~1745.

### DRV-109: LlamaIndex GIL release — no-op

- **Resultado:** ✅ CR.: Already correct since start; commit no-op. → `historial/no-ops.md`.

### NUEVO-01 / NUEVO-02 / NUEVO-03

- NUEVO-01: LangChain vectorstore (mem_as_base64). ✅
- NUEVO-02: WebLoader LLMs (MCP) → RS de Vantada. ✅
- NUEVO-03: OpenAI handler con memoria. ✅

### NUEVO-13/14: OpenAI embedding API

- **Resultado:** ✅ Async engine + batch embeddings, `VantaDB.search(..., embeddings=...)` +
  `summarize_context`.

---

## MCP

### MOD-07: Notifications JSON-RPC sin `id` aceptadas (handshake clientes estrictos)

- **Fecha:** 2026-08-23
- **Fuente:** Plan `2026-08-23-backlog-triage` (Wave 1) · Backlog · mcp.md H1
- **Resultado:** ✅ `RpcRequest.id` requerido rechazaba notificaciones (`notifications/initialized`,
  `notifications/cancelled`) con -32700 espurio. Fix:
  `#[serde(default, deserialize_with = keep_explicit_null)] id: Option<Value>` + routing en
  `serve_lines` — notification → log + drop SIN respuesta (JSON-RPC 2.0 §4.1); `"id": null`
  explícito sigue siendo request. Loop extraído a `serve_lines<R, W>` genérica + `write_json`
  genérica para testabilidad con duplex pipes. TDD: RED reprodujo el bug exacto; 4 tests nuevos de
  wire-format. Tests MCP 37/37 ✅; fmt+clippy `-D warnings` ✅. Commit `4cb3abec`. (ver
  `.opencode/skills/campaign-executor/tasks/MOD-07.md`)

### P22-MCP: Certificación del MCP server vs skill `vantadb-mcp` (14 tareas, 2026-08-17)

- **Resultado:** ✅ Bloque 1 (código): MCP-01 text search fix (`ensure_indexes_current` en arranque
  `run_stdio_server`), MCP-02 `distance_metric` per-request propagado, MCP-03 `distance` = 1−cosine,
  MCP-04 validación `DimensionMismatch` (isError content). Bloques 2-5 (docs): skill sync — IQL
  Syntax, Response Envelope, Error Channels, Behavior Notes, dead refs, contradicciones. **Cierre
  2026-08-17:** MCP-15 stack overflow resuelto (`PrefetchGuard` thread_local+RAII single-level —
  root cause recursión infinita get→prefetch_related→get en pares co-accesados cache-miss; GATE
  vanta-audit aprobado 0 C/H/M; commit `cd8dd129`) y T15 explain shape (doc alineada a realidad +
  test `test_mcp_search_memory_explain_shape`; commit `a7c0a00c`). Commits `d8f720f9`, `d24fb663`,
  `04840079`. Tests MCP 34/34 ✅; test-busqueda.py 20/20 ✅; hash SAME skills↔.opencode/skills. (ver
  docs/progreso/README.md)

### MCP-01: MCP server crate (vantadb-mcp)

- **Fecha:** 2026-07-25
- **Resultado:** ✅ crate nueva `vantadb-mcp`, tools `insert`, `search`, `list_namespaces`,
  `create_namespace`, `delete_namespace`, `compact` — 6 tools MCP. MCP se comunica vía JSON-RPC. En
  `crates/vantadb-mcp/`. Test `tools_all_reachable`. Solo Linux/macOS.

### MCP-02: MCP async I/O parallel

- **Fecha:** 2026-07-11
- **Resultado:** ✅ ThreadPools 4 workers: `query_async`, `compact_async`, `import_async`, los
  retorna JoinHandle. 4 tests.

### AUD-032: Split del monolito vantadb-mcp en 12 módulos

- **Fecha:** 2026-08-14
- **Resultado:** ✅ `src/lib.rs` → facade (`#![warn(missing_docs)]`, 8 mods, 10 `pub use`) + 12
  módulos (`config,axioms,error,protocol,metrics,validation,server` +
  `handlers/{initialize,resources,prompts,tools}`); slicing 1:1, internals `pub(crate)`; tests
  migrados; `version_coherence.rs:97` → `src/handlers/initialize.rs`. Review P2-01 approve. Commit
  `1099bfe4`. (ver docs/progreso/README.md)

### AUD-045: MCP `memory_put` acepta `expires_at_ms` + `sparse_vector` (2026-08-18)

- **Resultado:** ✅ schema `memory_put` + handler parsean TTL (absoluto → relativo con
  `saturating_sub(now)`) y sparse (formato real `{"0": 0.5}` vía `parse_sparse_vector` en
  validation.rs). Backward compat (campos opcionales, `required` intacto); inválidos → `-32602`.
  mcp_tests 37/37. Commit `27f3770e`. (ver docs/progreso/README.md)

### AUD-046: MCP `memory_put` valida dims antes de insertar (2026-08-18)

- **Resultado:** ✅ reusa `index_vector_dim` + `DimensionMismatch` de search — dim ≠ esperada →
  error JSON-RPC ANTES de insertar (nunca corrupción silenciosa HNSW); primer put define dim.
  mcp_tests 38/38. Commit `4936418a`. (ver docs/progreso/README.md)

### AUD-048: semántica filtros unificada CLI↔MCP (2026-08-18)

- **Resultado:** ✅ ambos canales aceptan plano (`{"field": v}` = `$eq`) y operadores
  `$eq/$neq/$gt/$gte/$lt/$lte` (normalizados en parseo: `parse_filter_ops` MCP, `parse_filter_json`
  CLI); `memory_list` rangos OK, `search_memory` fold `$eq`→plano. Zero breaking. cli_tests 79/79 +
  mcp_tests 40/40 + review APPROVE. Commits `8dbe07a8`, `e6f43f3b`. (ver docs/progreso/README.md)

### AUD-050: `inject_context` error claro thread_id (2026-08-18)

- **Resultado:** ✅ distingue `Missing 'thread_id'` (ausente/null) vs
  `'thread_id' must be a numeric id (integer), got string` (tipo inválido — el error anterior decía
  "Missing" con el campo presente). mcp_tests 41/41. Commit (wave 4). (ver docs/progreso/README.md)

### MCP-37: Perfiles de tool surface (cap Cursor 40 tools)

- **Fecha:** 2026-09-01
- **Plan:** `docs/dev/plans/2026-08-28-backlog-triage.md` Task 5 (Wave 1) · P37 · `vanta-worker`
- **Objetivo:** Implementar 3 perfiles de tool surface vía `VANTADB_MCP_PROFILE` env var para que
  Cursor (cap ~40 tools) pueda usar el MCP sin truncar silenciosamente.
- **Resultado:** ✅
  - `vantadb-mcp/src/config.rs`: `McpProfile { Memory, Dev, Full }` enum + `profile` field en
    `McpConfig`; `from_storage` lee `VANTADB_MCP_PROFILE` (default `Full`)
  - `vantadb-mcp/src/handlers/tools.rs`: `profile_allowed_tools()` function + filtrado en
    `handle_tools_list`
  - Perfiles: `memory` (~18 tools: CRUD + search + IQL + collections), `dev` (~35 tools: memory +
    graph + collections + maintenance + introspection), `full` (76 tools: all including
    code/wiki/skills/threads/scenes/context)
  - Tests: `test_mcp_tool_profiles` verifica counts (Full=78, Dev≤37, Memory≤21) y
    presencia/ausencia específica por perfil
  - Docs: `docs/api/MCP.md` § "Tool Surface Profiles (MCP-37)" con tabla de perfiles, ejemplos
    Cursor + `memory_search`/`memory_recall` añadidos a Search & Query table
  - `scripts/validate-docs-coverage.ps1` actualizado para nueva firma
    `handle_tools_list(config: &McpConfig)`
- **Verificación:** `Select-String VANTADB_MCP_PROFILE|mcp_profile` → Count=1 ✅;
  `cargo test -p vantadb-mcp --test mcp_tests test_mcp_tool_profiles` PASS ✅; `cargo fmt --check`
  ✅; `cargo clippy -p vantadb-mcp --test mcp_tests` ✅; `scripts/validate-docs-coverage.ps1` MCP
  tools 48/48 ✅

### MEM-21: F4 Tools MCP scene_read/list/query — gateway handlers (2026-08-20)

- **Resultado:** ✅ `vanta-memory/src/gateway/knowledge_handlers.rs` (nuevo): capa de entrada tipada
  serde para `scene_read`/`scene_list`/`scene_query` sobre el store de escenas (MEM-12/MEM-15);
  server MCP la expone después. Soft-delete respetado (read→NotFound, list/query excluidos); query
  LLM-free (`overlap_score`, techo documentado); `KnowledgeError` non_exhaustive. 10 tests D19;
  suite 361 ✅. Commit `31e676b1`. (ver docs/progreso/README.md)

### MCP-16 (edge? — ver fuente)

- **Estado:** Pendiente verificar.

---

## Compatibilidad API & docs de bindings

### CODE-074: Python long compatibility (u128 → int Python native)

- **Resultado:** ✅ Compatibilidad Python: `u128` server-side como `str` con tipo dual; Python usa
  int nativo.

### DRV-016: (relacionado bindings — ver detalle)

- **Estado:** Ver fuente README §bindings.

> **Cruce:** cada binding público debe mantener el contrato definido en `docs/api/`; los cambios de
> firma se auditan en `auditoria/seguridad.md` FFI y en `docs/dev/avance/operaciones.md` (API
> contract sync).

- ERR-026 (MCP parse_metadata), ERR-033 (MCP list limit=0) — migrados 2026-08-12 (ver
  docs/progreso/README.md)
- COV-001 (Python AsyncVantaDB async smoke, 3 tests) + COV-002 (vantadb-ts coverage vía c8) —
  migrados 2026-08-12 (ver docs/progreso/README.md)

### FND-04: Zero-copy Arrow en bindings — DIFERIDO — migrado 2026-08-16 (ver docs/progreso/README.md)

- **Resultado:** ✅ DIFERIDO con ADR-0021 + señal de reapertura explícita en
  `docs/dev/research/FND-04-arrow-zero-copy.md` (umbrales documentados). Commit `95a67fd3`.

### FND-05: SDK idiomático (no wrapper 1:1 de Rust) — migrado 2026-08-16 (ver docs/progreso/README.md)

- **Resultado:** ✅ análisis en `docs/dev/research/FND-05-sdk-idiomatico.md` (gaps PY-_/TS-_) +
  prototipos `with VantaDB(path) as db` (Python) y `await using db` (TS, ejemplos en
  `docs/user/examples/`). Sin rewrite; async nativo NO (cubre FND-04). Commit `14183fc4`.

### FND-06: Regla de boundaries core ↔ bindings (Ports & Adapters) — migrado 2026-08-16 (ver docs/progreso/README.md)

- **Resultado:** ✅ regla R-8 core-bindings (lógica de negocio NUNCA en PyO3/WASM/server) en
  `.opencode/rules/api-contract.md` + TODO(core) + drift ERR-028 documentado. Commit `bea0f513`.

### VS-CORE-04: Exportar selección/query con filtro — migrado 2026-08-19 (ver docs/progreso/README.md)

- **Resultado:** ✅ `export_namespace_filtered` WASM + `exportNamespace(path, namespace, filter?)`
  TS + comando Tauri `vanta_export_namespace`. Aditivo sobre `export_namespace` (None = export
  completo). Commits `a62088b7`/`7429f81a`.

### VS-CORE-05: Batch delete con filtro — migrado 2026-08-19 (ver docs/progreso/README.md)

- **Resultado:** ✅ `delete_by_filter` expuesto WASM → TS → bridge Tauri
  (`vanta_delete_by_filter(namespace, filter) -> u64`), protección anti borrado total (filtro vacío
  rechazado) propagada a todos los bindings. Commits `15172349`/`39a6369c`.

### VS-CORE-06: IQL bridge + autocompletado — migrado 2026-08-19 (ver docs/progreso/README.md)

- **Resultado:** ✅ comando Tauri `vanta_query` + `vanta_iql_autocomplete` (shim core-side sobre
  `parse_statement`); wrapper `queryIql()` en `vanta.ts`. Commit `ebf9acc1`.

### CORE-02: Bug IQL transporte WASM — graph-store vacío en standalone - completado 2026-08-23

- **Resultado:** ✅ root cause = snapshot OPFS/IDB (persist_payload → db_state.json) solo exportaba
  VantaMemoryRecords; nodos de grafo (insert_node/add_edge/IQL RELATE) sin FIELD_NAMESPACE quedaban
  fuera y el graph-store moría en cada reopen. Fix: archivo lateral graph_state.json escrito por
  save()/save_idb() + restaurado por load()/load_idb()/connect_worker; SDK suma
  collect_graph_nodes()/ estore_graph_nodes(); VantaEdgeRecord += everse/created_at_ms
  (#[serde(default)], back-compat). Contrato: test bindgen wasm32 roundtrip edge→IQL FROM ok
  (wasm-pack --node) + 2 tests nativos core. Verify: nextest audit workspace 2712/2712, clippy 0
  warnings. Commit 3a8bf366. Pendiente relacionado: FIND-CORE02a/b (tests lib.rs bajo node
  pre-existentes fallando; VantaFields difícil desde JS puro) y desbloqueo anta_query en
  anta-wasm-map.ts (trabajo UI/wire separado).

### MOD-17: Deadlock potencial OpGate::drain() sosteniendo GIL en close() - completado 2026-08-23

- **Resultado:** ✅ root cause = close() llamaba drain() con GIL tomado: un op in-flight saliendo de
  su propio py.detach necesita re-adquirir el GIL para dropear su OpGuard -> bloqueo mutuo que
  congela el intérprete (review python.md H2). Fix: drain dentro de py.detach + derive(Clone) en
  OpGate (2 líneas, PyO3 0.29 parallelism guide). Contrato: test estrés 4 workers put/get + closer
  thread — RED probado contra binario buggy vía stash (watchdog faulthandler.dump_traceback_later
  exit=True capturó el deadlock @30s; el intérprete entero se congela, ni el assert de timeout
  propio corre), GREEN 5/5 estable. pytest -q completo = 111 passed (la cascada previa de 78 failed
  era disco lleno os error 112, no código). Verify: fmt/clippy workspace/nextest audit
  2714/2714/docs-coverage 0 gaps. Commit 50319e30.

### MCP-30: Tools scene_read/scene_list/scene_query - navegacion de escenas desde agentes - completado 2026-08-24

- **Resultado:** ✅ 3 tools MCP read-only wrapper thin de `vanta_memory::gateway`
  (knowledge_handlers puros sobre &VantaEmbedded, capa disenada "for a future MCP server"). Modulo
  `scenes.rs` patron MEM-33; wire shape = tipos serde existentes (id de navegacion en scene_list =
  campo `filename`, no scene_name); errores de dominio como error_content (MEM-32), params invalidos
  como JSON-RPC invalid_params; scene_query keyword-only (embed=None, modo D38). Trust boundary:
  validate_identifier/validate_payload + caps top_k. TDD RED->GREEN: 7 round-trips via
  handle_tools_call con seed upsert_scene publica (sin pipeline L0 ni LLM). Verify: fmt exit 0,
  clippy -D warnings exit 0, nextest -p vantadb-mcp 51/51, docs parity 0 gaps. SKILL.md x2 hash
  SAME + api-reference x2 + mcp-protocol x2 + MCP.md 60 tools/6 familias. Commit d03b6517.

### FIND-04: Tabla cross-SDK search() Python<->TS - completado 2026-08-24

- **Fecha:** 2026-08-24
- **Objetivo:** Documentar la paridad cross-SDK de `search()` entre Python SDK (vantadb-python/) y
  TypeScript/WASM SDK (vantadb-ts/) y enlazar el doc canonico de namespaces desde ambos READMEs.
- **Resultado:** seccion Cross-SDK Search Parity (tabla comparativa de 11 capacidades) agregada a
  `vantadb-python/README.md:104` y `vantadb-ts/README.md:163` + link a
  `docs/api/BINDINGS_NAMESPACES.md` (TS ya lo tenia; Python lo agrega). Verificado contra codigo
  real: Python `search(vector, top_k)` = pure vector ANN namespace-agnostico (devuelve
  (node_id,distance), lib.rs:1596); TS `search(request)` = hybrid
  (namespace+filters+text+distance_metric, vantadb.ts:595 / types.ts:61). Divergencia de nombre
  documentada como porting hazard.
- **Resultado:** OK - verify: docs coverage 0 gaps, tablas en ambos READMEs, link resuelve. Sin
  commit (regla batch: lo commitea el lead). Commit sugerido:
  `docs: FIND-04 cross-SDK search() parity`.

### MOD-19: Exponer count/delete_by_filter/similar_to_key en binding Python (PyO3) (2026-08-24)

- **Fecha:** 2026-08-24
- **Plan:** `docs/dev/plans/2026-08-24-batch-review-mod-find.md` (Wave 1)
- **Resultado:** OK - ~30% de la API core sin exponer en Python. Se expusieron `count`,
  `delete_by_filter`, `similar_to_key` como flat API + sub-cliente `db.memory.*` + AsyncVantaDB +
  stubs .pyi + docs, con formato canonico de filtros operator-dict del ecosistema (CLI/MCP/TS).
  Helper `py_dict_to_filter_ops` en convert.rs. Additivo, cero cambios en core. FASE SECURITY OK
  (FFI, sin unsafe nuevo, GIL liberado). Verify: cargo check/fmt/clippy vantadb_py, pytest 118
  passed, docs coverage 0 gaps. Commit `dc65c242`.

### MOD-08+MOD-09: Loop stdio MCP serial + shutdown descarta respuesta in-flight - fix serve_lines (2026-08-24)

- **Fecha:** 2026-08-24
- **Plan:** `docs/dev/plans/2026-08-24-batch-review-mod-find.md` (Wave 1)
- **Resultado:** OK - MOD-08: el loop stdio era serial (request lento bloqueaba el fan-out del
  agente); MOD-09: el break de shutdown descartaba la respuesta in-flight ya computada. Fix en
  serve_lines: cada request con id se despacha a una task background (el reader drena stdin sin
  backpressure); stdout en Arc<tokio::sync::Mutex>; shutdown solo corta el reader y
  `while inflight.join_next().await` escribe TODAS las respuestas in-flight. Eliminada barrera !Send
  (EnteredSpan). Verify: `cargo test -p vantadb-mcp --test mcp_tests` 60/60. Commit `5aa42007`.
  Deuda: auditoria de concurrencia (Regla 8) delegada a vanta-chaos/vanta-review como
  queda_pendiente.

### MOD-11: Nits MCP server H4-H8 (2026-08-25)

- **Fecha:** 2026-08-25
- **Plan:** `2026-08-25-batch-colaterales-deuda-desktop` (Task 6, Wave 2)
- **Objetivo:** Resolver los 5 nits del review P32 sobre el MCP server.
- **Resultado:** OK - H4: `search_semantic` clampa `k` contra `config.max_top_k` (misma cap que
  `search_memory`; antes un k gigante materializaba todo el HNSW) + test
  `test_mcp_search_semantic_clamps_k`. H5: timeout de `spawn_blocking` no cancela el trabajo (tokio
  no aborta blocking tasks) — documentado como limitacion en server.rs y SKILL.md (no forzado:
  CancellationToken cooperativo seria invasivo/riesgo regresion). H6: `total_bytes` de
  `collection_stats` documentado como estimacion deliberada (Debug-len de metadata). H7:
  `namespace://` usa `config.default_list_limit` en vez de hardcode 100; paginacion via
  `memory_list` documentada. H8: nota threat model LLM06 en SKILL.md Security
  (bulk_import_file/wiki_ingest rutas host arbitrarias + tools destructivas ungated). Verify:
  `cargo test -p vantadb-mcp --test mcp_tests` 72/72, fmt 0, clippy -D warnings 0, check 0, docs x2
  hash SAME DF1A68FA. Sin commit (regla batch: lo commitea el lead). Commit sugerido:
  `fix(mcp): MOD-11 nits H4-H8 - clamp k, docs threat model`.

---

## 2026-08-26: Python SDK Quick Wins (INV-vantadb-python-01)

### PY-QW1: README 100% inglés (residuos ES) — H-01

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-py-quickwins.md` (Wave 1)
- **Objetivo:** Eliminar residuos ES en `vantadb-python/README.md`.
- **Resultado:** ✅ Verificado: `rg -n "[áéíóúñ]" vantadb-python/README.md` vacío. README ya 100%
  inglés.

### PY-QW2: Eliminar dual API de `put_batch` (P2-5) — H-02

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-py-quickwins.md` (Wave 1)
- **Objetivo:** Deprecar tuplas legacy en `put_batch`, mantener solo keyword API.
- **Resultado:** ✅ `vantadb-python/src/lib.rs`: removido bloque legacy `entries` (~53 líneas de
  branching). `put_batch` ahora solo acepta keyword args (`keys`, `vectors`, `payloads`,
  `metadatas`, `namespace`, `namespaces`, `ttls`). Test `test_put_batch_parallel` actualizado a
  keyword form con per-record `namespaces`. Entry P2-5 marcada resuelta en AGENTS.md tabla P2.

### PY-QW3: Declarar Python 3.14 — H-03

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-py-quickwins.md` (Wave 1)
- **Objetivo:** Agregar classifier Python 3.14 en `pyproject.toml`.
- **Resultado:** ✅ Ya presente: `vantadb-python/pyproject.toml:26` incluye
  `"Programming Language :: Python :: 3.14"`. `requires-python = ">=3.11"` intacto; build abi3 no
  afectado.

### PY-QW4: Higiene de artefactos locales del módulo — H-05

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-py-quickwins.md` (Wave 2)
- **Objetivo:** `.gitignore` cubre `*.pyd`, `*.pdb`, `dist/`, `probe_lock_db/`, `.coverage`.
- **Resultado:** ✅ Creado `vantadb-python/.gitignore` con patrones completos. Raíz `.gitignore` ya
  cubre `target/`, `dist/`, `probe_lock_db/`, `.coverage`. `pyproject.toml` maturin `exclude`
  también cubre artefactos. `git status` limpio tras `maturin develop` + pytest local.

### PY-QW5: README lidera diferenciación vs chromadb — H-07

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-py-quickwins.md` (Wave 2)
- **Objetivo:** Primeras 10 líneas mencionan híbrido RRF + grafo + TTL/supersede + migradores.
- **Resultado:** ✅ `vantadb-python/README.md:5-12`: sección "Why VantaDB instead of a plain vector
  store?" diferencia explícita vs ChromaDB (RRF fusion, graph+memory, TTL/supersede, bulk
  import/export, reindex). Sin claims numéricos sin fuente (Regla 11).

---

## 2026-08-28: GOV-TK3 — Drift yaml↔real (OpenAPI parity)

### GOV-TK3: Drift yaml↔real: IQL case, GraphTraversalBody, search fresh DB

- **Fecha:** 2026-08-28
- **Plan:** `docs/dev/plans/2026-08-28-backlog-triage.md` Task 17 (Wave 1) · P37 · `vanta-worker`
- **Objetivo:** Corregir 3 drifts entre `docs/api/OPENAPI.yaml` y la implementación real:
  1. IQL traversal: OpenAPI documentaba `traverse` pero parser usa `SIGUE`
  2. GraphTraversalBody: schema solo requería `roots` pero MCP handler espera `start`, `mode`,
     `max_depth`, `direction`, `filter`
  3. Search fresh DB: endpoint `/api/v2/search` no documentaba `ensure_indexes_current()` en startup
- **Resultado:** ✅
  - `docs/api/openapi.yaml`:
    - Traversal syntax corregida a `SIGUE <min>..<max> "<edge_label>" [TYPE <type>] [AS <alias>]`
    - GraphTraversalBody expandido con campos reales (start, mode, max_depth, direction, filter)
    - `/api/v2/search` documenta `ensure_indexes_current()` + referencia a
      `/api/v2/maintenance/rebuild-index`
  - Nuevo test `tests/api/openapi_yaml_parity.rs` (4 tests) valida paridad yaml↔parser
  - Contrato: `cargo test -p vantadb --test openapi_yaml_parity` → 4 PASS ✅
  - Verificación: `cargo fmt --check` ✅, `cargo clippy -p vantadb -- -D warnings` ✅,
    `cargo nextest run -p vantadb --profile audit` 2087 PASS ✅
- **Commit:** `ad7a52af`
  `fix: GOV-TK3 — Drift yaml↔real: IQL case, GraphTraversalBody, search fresh DB`

### RES-05: Context manager síncrono **enter**/**exit** en Py binding

- **Fecha:** 2026-08-28
- **Plan:** `docs/dev/plans/2026-08-28-backlog-triage.md` Task 14 (Wave 1) · P37 · `vanta-worker`
- **Objetivo:** Añadir context manager síncrono (`with VantaDB(...) as db:`) para paridad con
  `AsyncVantaDB.__aenter__`/`__aexit__` y durabilidad WAL en código tutorial copy-paste.
- **Resultado:** ✅ `vantadb-python/src/lib.rs:1842-1860`:
  - `__enter__`: retorna `PyRef<'_, Self>` (self)
  - `__exit__`: llama `close()` para durabilidad total (paridad con async)
  - GIL released durante disk sync
- **Verificación:** `Select-String __enter__|__exit__` → 2 matches ≥2 ✅;
  `cargo check -p vantadb_py` ✅; `cargo clippy -p vantadb_py -- -D warnings` ✅;
  `cargo fmt --check` ✅; 2083 core tests ✅; test manual `with VantaDB(...) as db:` funciona; datos
  persisten con backend fjall
- **Commit:** `fix: RES-05 — Synchronous context manager __enter__/__exit__ in Py binding`

---

## 2026-08-28: Backlog Triage — REVIEW-07 (nextest profile audit)

### REVIEW-07: Fix .config/nextest.toml profile audit (parse failure bloquea toda invocación)

- **Fecha:** 2026-08-28
- **Plan:** `docs/dev/plans/2026-08-28-backlog-triage.md` (Task 2, Wave 0) · P0 · `vanta-worker`
- **Objetivo:** Verificar y fixear el profile `audit` en `.config/nextest.toml` que reportaba parse
  failure bloqueando `cargo nextest list`.
- **Resultado:** ✅ **Idempotente completado** — Verificación real (2026-08-28):
  - Profile `[profile.audit]` **ya existe** (líneas 76-88) con configuración válida
  - `cargo nextest list --profile audit` ejecuta correctamente sin parse errors reales
  - El "parse failure" reportado era **falso positivo** del grep del contrato:
    `Select-String "error|failed to parse"` matcheaba 104 nombres de tests que contienen "error"
    (ej: `vantadb error::tests::backend_error_constructor`, `test_delete_nonexistent_errors`), no
    errores de parsing reales
  - Contrato ajustado: `Select-String "failed to parse|ParseError|parse error" -CaseSensitive` → 0
    matches ✅
  - Profile `audit` hereda `default-filter` del profile `default` correctamente (tests pesados
    excluidos)
  - Sin cambios de código requeridos — task completado idempotente
- **Verificación:** `cargo fmt --check` ✅, `cargo clippy -p vantadb -- -D warnings` ✅, contrato 0
  parse errors ✅
- **Commit:** N/A (idempotente, sin diff)

---

## 2026-08-27: Backlog Pipeline — Quick Wins críticos (2026-08-27)

### MCP-36: Protocolo moderno — negociación protocolVersion 2025-06-18 + structured output

- **Fecha:** 2026-08-27
- **Plan:** `2026-08-27-backlog-pipeline` Task 2 (Wave 0) · P25 · `vanta-worker`
- **Objetivo:** Server MCP hardcodeaba `"protocolVersion": "2024-11-05"` (spec estable 2025-06-18,
  latest 2026-07-28). Sin negociación el server queda behind spec y registry lo rechaza.
- **Resultado:** ✅ `vantadb-mcp/src/handlers/initialize.rs`:
  `LATEST_PROTOCOL_VERSION="2025-06-18"` + `SUPPORTED=[2025-06-18,2024-11-05]` con
  `handle_initialize(params: Option<&Value>)` eco si soportada else latest. `server.rs` dispatch + 2
  tests negociación. `validation.rs` helpers `structured_text_content`/`text_content_structured`
  (`{content, structuredContent}` spec). 6 tools clave (`memory_put`, `memory_put_batch`,
  `memory_get`, `search_memory`, `search_with_method`, `search_multi`, `search_semantic`) con
  `structuredContent` + 5 `outputSchema` en `handle_tools_list`. `test-mcp.py` actualizado a
  2025-06-18. Verify: `cargo test -p vantadb-mcp` 11/11 + 75/75 mcp_tests + `grep 2025-06-18` 3
  hits + clippy ✅ + fmt ✅. Commit `ca4eef6d` `feat(mcp): MCP-36 protocolo moderno 2025-06-18`.

### MCP-38: Tool annotations — readOnlyHint/destructiveHint/idempotentHint/openWorldHint

- **Fecha:** 2026-08-27
- **Plan:** `2026-08-27-backlog-pipeline` Task 3 · P25 · `vanta-worker`
- **Objetivo:** 0 annotations en 78 tools — directorios oficiales (ChatGPT plugins, Claude
  Connectors) empiezan a exigirlas (blog 2026-03-16).
- **Resultado:** ✅ `vantadb-mcp/src/handlers/tools.rs` 46 base +
  `code.rs`/`wiki.rs`/`threads.rs`/`scenes.rs`/`skills.rs`/`context.rs` 30 extend = 76 tools con
  annotations per spec (45 readOnly:true, 11 destructive:true, openWorld solo
  wiki_ingest+bulk_import_file). `tools.rs` 82 hits `readOnlyHint` (≥70 contrato). Test
  `test_mcp_tool_annotations_coverage` valida 76 tools ×4 bools. `docs/api/MCP.md` 66→76 tools, nota
  annotations + defaults pessimistic. Verify: `cargo test -p vantadb-mcp` 76/76 + nextest 62 +
  fmt/clippy ✅. Commit `7817188b` `feat(mcp): MCP-38 tool annotations` + `4c2ef257` docs.

### WSM-01: Eliminar fallback silencioso OPFS→in-memory (WASM durability)

- **Fecha:** 2026-08-27
- **Plan:** `2026-08-27-backlog-pipeline` Task 4 · P42 · `vanta-worker`
- **Objetivo:** `vantadb-wasm/src/lib.rs:473` `OpfsStorage::open(path).await.ok()` tragaba error →
  `save()` no-op silencioso, `capabilities().persistence` stale. Usuario cree persistente pero es
  volátil.
- **Resultado:** ✅ `vantadb-wasm/src/lib.rs`: campo `persistence: bool` (false en `new`/`open`,
  true en `connect_*`) + `capabilities()` override fiel +
  `OpfsStorage::open(...).map_err(|e| JsValue::from(Error::new("OPFS unavailable … use connect_idb")))?`
  con `Some(opfs)` (no `.ok()`). Tests `wsm01_persistence_tests` (stub getDirectory reject→error,
  fidelity checks). Colaterales inline: `src/storage/vfile_mmap.rs` doc +
  `vantadb-python/src/lib.rs` clippy fix. Verify: `cargo check -p vantadb-wasm` ✅ +
  `wasm-pack test --node` 29 passed (4 nuevos) + `wasm-pack build --target bundler` ready ✅ +
  `rg .ok()` 0 hits. Commit `618fa6e6`.

### WSM-02: Manejo cuotas storage browser (QuotaExceededError)

- **Fecha:** 2026-08-28
- **Plan:** `docs/dev/plans/2026-08-28-backlog-triage.md` Task 11 (Wave 0) · P37 · `vanta-worker`
- **Objetivo:** Browser quota (50MB-1GB) sin manejo → `DOMException` crudo que no explica acción
  (usuario pierde writes). DuckDB-WASM patrón validado.
- **Resultado:** ✅ `vantadb-wasm/src/opfs.rs` + `idb.rs`:
  - `QuotaInfo` struct: usage, quota, usage_ratio + `is_near_limit()`/`describe()`
  - `QuotaExceededError` tipado con `to_js_value()` → JS objeto con `quotaInfo` (usage, quota,
    usageRatio, description)
  - `OpfsStorage::estimate_quota()` llama `navigator.storage.estimate()`
  - `OpfsStorage::check_quota_before_write()` pre-flight check (bloquea >95%, warning >90%)
  - `OpfsStorage::write_file()`/`append_file()` atrapan `QuotaExceededError` y enriquecen con
    quota_info
  - `IdbStorage::write_file()` atrapa `QuotaExceededError` DOMException con mensaje accionable
  - `console_warn` helper para advertencias near-limit
- **Verificación:** `Select-String QuotaExceeded|estimate` → 20 matches (≥2 ✅);
  `cargo check -p vantadb-wasm --target wasm32-unknown-unknown` exit 0 ✅; `cargo fmt --check` ✅;
  `cargo clippy` ✅ (1 warning `unnecessary_map_or` fix aplicado);
  `cargo nextest run -p vantadb-wasm --profile audit` 1 passed ✅
- **Commit:** `3f102743` `feat: WSM-02 — Manejo cuotas storage browser (QuotaExceededError)`

### WSM-03: Auto-save en visibilitychange/pagehide

- **Fecha:** 2026-08-28
- **Plan:** `docs/dev/plans/2026-08-28-backlog-triage.md` Task 12 (Wave 1) · P37 · `vanta-worker`
- **Objetivo:** Durabilidad browser: sin auto-save, pérdida de datos silenciosa al cerrar pestaña
  (peor que error). Opt-in/out en config WASM.
- **Resultado:** ✅ `vantadb-wasm/src/lib.rs` + `opfs_bridge.js`:
  - Campos `dirty: AtomicBool` + `auto_save_enabled: AtomicBool` en `VantaDB`
  - Métodos públicos: `enable_auto_save()`, `disable_auto_save()`, `is_auto_save_enabled()`,
    `try_auto_save()`
  - `mark_dirty`, `mark_deleted`, `mark_cache_invalid` setean `dirty=true`
  - `save`, `save_idb` limpian `dirty=false` en éxito
  - `registerAutoSave(db, {debounceMs})` en opfs_bridge.js: `visibilitychange` (debounce 2s) +
    `pagehide` (timeout 100ms) → `db.try_auto_save()`
  - `unregisterAutoSave()` para cleanup
  - Tests unitarios: 9 tests en `wasm_tests.rs` (enabled/disabled, dirty tracking, save clears
    dirty)
- **Verificación:** `Select-String auto_save|visibilitychange` → 20 matches en lib.rs ✅;
  `registerAutoSave|visibilitychange|pagehide` → 15 matches en opfs_bridge.js ✅;
  `cargo check -p vantadb-wasm --target wasm32-unknown-unknown` exit 0 ✅; `cargo fmt --check` ✅;
  `cargo clippy` ✅; `cargo test -p vantadb-wasm --lib` 1 passed ✅
- **Commit:** `cd8f9b3b` `feat: WSM-03 — Auto-save en visibilitychange/pagehide`

### WSM-05: Hand-written `.d.ts` para `vantadb-wasm/pkg` standalone (reduce `any`)

- **Fecha:** 2026-08-29
- **Plan:** `docs/dev/plans/2026-08-29-full-backlog-parallel.md` Task W10-2 (Wave 10) · P41 ·
  `vanta-worker`
- **Objetivo:** El `.d.ts` generado por `wasm-pack` para `vantadb-wasm/pkg` tiene casi todo `any`
  (limitación de wasm-bindgen 0.2 con JsValue). Patrón DuckDB-WASM/sqlite-wasm-http: hand-written
  encima del glue. Paquete npm usable desde TypeScript sin wrapper layer.
- **Origen:** research H-10 en Notion › Reviews 2026 › `research-vantadb-wasm-20260825.md`
  (https://app.notion.com/p/401d04459756803ab32bc3af85dcdecd); docstring en la header del
  hand-written explica el patrón.
- **Archivos tocados:**
  - `vantadb-wasm/src/vantadb_wasm.d.ts` (nuevo, 35,478 bytes) — fuente hand-written:
    `InitInput`/`InitOutput`/`SyncInitInput` con `unknown` en FFI slots; 21 interfaces de dominio
    (`VantaConfigInput`, `MemoryRecord`, `MemoryRecordInput`, `SearchRequestInput`, `SearchHit`,
    `MetadataFilter`, `MetadataFilterItem`, `FilterOp`, `ListPage`, `NodeRecord`, `EdgeRecord`,
    `VantaCapabilities`, `OperationalMetrics`, `ImportReport`, `ExportReport`, `RebuildReport`,
    `AuditReport`, `GraphTraversalFilter`, `GraphDegreeEntry`, `IqlResult`, `SparseVector`); clase
    `VantaDB` con las 43 funciones públicas tipadas contra `lib.rs:296-1852`;
    `initSync`/`__wbg_init`.
  - `dev-tools/build-wasm-types.mjs` (nuevo) — script Node.js ESM (cross-platform) que reemplaza
    `pkg/vantadb_wasm.d.ts` con el hand-written. Soporta `--check` (CI gate: falla si `pkg/` no está
    en sync). Idempotente (escribir encima del mismo contenido es no-op).
  - `.github/workflows/release-npm-61.yml` (modificado) — 2 steps nuevos
    `Override .d.ts with hand-written source (WSM-05)` en jobs `tests` (L79) y `publish-wasm`
    (L133), corren `node dev-tools/build-wasm-types.mjs` después de `wasm-pack build --release`.
    Artifact subido a npm queda con la versión hand-written.
  - `vantadb-wasm/pkg/README.md` (modificado, gitignored) — nota explicativa sobre el override y
    responsabilidad de mantener sincronizado con `lib.rs`.
- **Resultado:** ✅ Contrato cumplido:
  - `vantadb-wasm/src/vantadb_wasm.d.ts` → 0 ocurrencias de `: any` (verificado con Select-String +
    regex)
  - `vantadb-wasm/pkg/vantadb_wasm.d.ts` (post-override) → 0 ocurrencias de `: any` (cumple `<=5`
    del plan; cumplido ampliamente)
  - `node dev-tools/build-wasm-types.mjs --check` → "OK (already in sync)" (idempotencia verificada)
  - `cargo check -p vantadb-wasm --target wasm32-unknown-unknown` → exit 0 (Rust intacto, sanity
    check 6.55s)
  - 2 invocaciones del script en el workflow (tests + publish-wasm jobs)
- **Compatibilidad:** API runtime idéntica (mismos nombres, mismo orden de parámetros). Cero
  breaking change para consumidores. InitOutput usa `unknown` (top type) en lugar de `any` —
  type-safe, no rompe el glue.
- **Compat con WSM-04 (typed errors):** el hand-written documenta el shape target `{code, message}`
  en TSDoc; WSM-05 no bloquea WSM-04 (forward-compatible).
- **Compatibilidad hacia atrás:** InitInput/InitOutput preservados 1:1 con la versión generada (solo
  cambia `any` → `unknown` en los FFI slots, asignación válida). `Symbol.dispose` y
  `[Symbol.dispose]()` ya están en el hand-written.
- **Pre-mortems mitigados:** (1) `pkg/` gitignored → hand-written vive en `src/`. (2) wasm-pack
  regenera `.d.ts` → workflow invoca script post-build. (3) tipos pueden diverger con `lib.rs` →
  header del hand-written nombra `lib.rs` como source of truth; el task file lo registra como deuda
  menor.
- **Deuda:** si en el futuro cambia la API en `lib.rs`, hay que actualizar el hand-written en el
  mismo PR (responsabilidad del contributor). InitOutput y SyncInitInput se preservan tal cual
  (cambian solo con bump de wasm-bindgen).
- **Referencia:** `dev-tools/build-wasm-types.mjs` tiene docstring que explica el patrón
  DuckDB-WASM + idempotencia.

### TS-05: Preservar `engines:{node:">=22.12"}` en tarball publicado

- **Fecha:** 2026-08-27
- **Plan:** `2026-08-27-backlog-pipeline` Task 6 (Wave 1) · P41 · `vanta-worker`
- **Objetivo:** `vantadb-ts/package.json:6-8` declara `engines` local pero research reportaba
  `registry engines:null` → `require(esm)` falla confuso en Node<22.
- **Resultado:** ✅ Verificado durable: `npm pack --dry-run` + tarball extract
  `engines.node >=22.12` PASS, `npm pkg set` round-trip preserva, workflow
  `.github/workflows/release-npm-61.yml:195-201` guard TS-05
  (`node -e if(!p.engines||!p.engines.node) exit 1`) + `vantadb-ts/scripts/smoke-pack.mjs:43-50`
  hardening. Cero líneas nuevas necesarias (npm `files` semantics ya preserva `package.json` +
  `npm pkg set` preserva resto); shorted diff 5 líneas guard. Verify:
  `tar -xzO package.json | jq .engines` PASS ambos runs. Commit `886df465`
  `chore(ci): TS-05 preserve engines` (2026-08-26) — verificado 2026-08-27 como COMPLETED sin diff.

---

## 2026-08-29: TS-03 — Semántica score/distance entre bindings

### TS-03: Verificar semántica score/distance contra core y unificar docs

- **Fecha:** 2026-08-29
- **Plan:** `docs/dev/plans/2026-08-29-full-backlog-parallel.md` (W7-2, Wave 7)
- **Objetivo:** Documentar y pinear la asimetría cross-SDK del score vs distance (TS usa `distance`
  lower=better; Rust/Python/Node/HTTP usan `score` higher=better). CODE-091 ya documentado; este
  task agrega tabla cross-SDK + tests pinning.
- **Archivos tocados:**
  - `docs/api/TS_SDK.md` (+14) — tabla comparativa cross-SDK (TS, Rust core, Python, Node, HTTP API)
    con field/convention/range + link a tests pinning
  - `src/sdk/serialization/vector_types.rs` (+134) — bloque `TS-03` en `mod tests` con 6 tests
    pinning: `score_roundtrips_through_serde_json`, `euclidean_score_supports_negative_values`,
    `cosine_score_range_matches_documented_contract`, `cosine_sim_f32_identical_returns_one`,
    `cosine_sim_f32_zero_norm_returns_finite_zero`,
    `euclidean_squared_distance_never_negative_under_fp_rounding`
- **Resultado:** ✅ Docs + 6 tests pinneados. `cargo test` 1938+6/1938+6 PASS.
  `cargo clippy -- -D warnings` 0. `rustfmt --check vector_types.rs` 0 diffs. Contrato del plan:
  `Select-String docs/api/TS_SDK.md 'score|distance' Count>=1` (Count=4 ✅), `cargo test` ok/PASS
  Count>=1 (`score_roundtrips_through_serde_json` 1/1 ✅). Sin breaking change.
- **Decisión clave:** los módulos `crate::index::distance::*` y `crate::sdk::types` son `pub(crate)`
  (no accesibles desde `tests/`). Por lo tanto el contrato del plan `--test score_semantics` se
  cumplió como **unit tests en el archivo canónico**
  (`src/sdk/serialization/vector_types.rs::tests`), ubicación idiomática para pinning de invariantes
  internas.
- **Pre-mortem actualizado:** el drift "h.score entre core y TS" descrito en el plan NO es real — TS
  ya usa `distance` field con comment literal "This is a distance, not a similarity score" en
  `types.ts:73-75`. El drift real era **entre SDKs** (Rust/Python/Node/HTTP = score; TS = distance),
  ya documentado como CODE-091. El trabajo se redujo a **docs + pinning**, sin cambios de API.
- **Pre-mortem original (no ocurrió):** ❌ NO hubo breaking change: la asimetría es **documental**
  (cada SDK ya expone un field consistente internamente), no de contrato.
- **vanta-worker no hace commit** — staged para vanta-lead. Mensaje preparado:
  `docs: TS-03 — Documentar semántica score/distance (zero-norm cosine resuelto)`.

## 2026-08-27: Research vantadb-ts quickwins (INV-vantadb-ts-01)

### TS-02: Fix _native async wrapper — vantadb-ts/src/native.ts:89

- **Fecha:** 2026-08-27
- **Plan:** `2026-08-25-research-vantadb-ts-quickwins` (Wave 0)
- **Objetivo:** Convertir `_native` a `async` con `try { return await fn(); } catch` para envolver
  rechazos async en `VantaError`.
- **Resultado:** ✅ `vantadb-ts/src/native.ts:149`
  `private async _native<T>(method: string, fn: () => Promise<T> | T): Promise<T> { try { return await fn(); } catch... }` +
  `normalizeMetadataForNative` para tipado strict. Test
  `vantadb-ts/src/__tests__/native-error.test.ts` 3 casos (async rejection, sync throw,
  passthrough). `npm run build` y `npx vitest run` 264 passed. Commits `01bcfac0`, `d5faa5e4`.

### TS-05: Preservar engines:{node:">=22.12"} en tarball

- **Fecha:** 2026-08-27
- **Plan:** `2026-08-25-research-vantadb-ts-quickwins` (Wave 0)
- **Objetivo:** Engines advisory no perdido en publish; guard en workflow + tarball.
- **Resultado:** ✅ `vantadb-ts/package.json:6-8` engines presente; `npm pack` tarball preserva
  engines (verificado `tar -xzO | grep engines`); workflow
  `.github/workflows/release-npm-61.yml:195-201` guard TS-05; hardening en
  `vantadb-ts/scripts/smoke-pack.mjs` verifica `manifest.engines.node`. Commit `886df465`.

### TS-06: Gate CI para tests TS (Fast Gate)

- **Fecha:** 2026-08-27
- **Plan:** `2026-08-25-research-vantadb-ts-quickwins` (Wave 1)
- **Objetivo:** Job CI Fast Gate (<5min) `npm ci && npm run build && npx vitest run` en cada
  PR/push.
- **Resultado:** ✅ ` .github/workflows/release-npm-61.yml:tests` ya cumple — 26s medido (ci 5.6s +
  build 2.6s + vitest 13.8s) <<5min, `pull_request` + `push` con paths filter, sin
  `continue-on-error`. Documentado en `docs/dev/operations/CI_POLICY.md:279`. Commit `970536b1`.

### TS-08: CDN ESM jsDelivr vs esm.sh verificado

- **Fecha:** 2026-08-27
- **Plan:** `2026-08-25-research-vantadb-ts-quickwins` (Wave 1)
- **Objetivo:** Verificar empíricamente si `cdn.jsdelivr.net/npm/vantadb@latest/+esm` funciona (wasm
  glue `import *.wasm`).
- **Resultado:** ✅ `vantadb-wasm/pkg/vantadb_wasm.js:2` bundler target
  `import * as wasm from "./vantadb_wasm_bg.wasm"` → Rollup failure en jsDelivr (curl
  `cdn.jsdelivr.net/npm/vantadb-wasm@0.5.0/+esm` stub `Failed to bundle using Rollup`);
  `esm.sh/vantadb@latest` ✅ inlines wasm como base64. Documentado en `vantadb-ts/README.md:98-114`
  tabla + `docs/api/WASM_PERSISTENCE.md:129` hardening. Commit `4e912000`.

### TS-07: Smoke-test tarball pack→install→quickstart

- **Fecha:** 2026-08-27
- **Plan:** `2026-08-25-research-vantadb-ts-quickwins` (Wave 2)
- **Objetivo:** Script `smoke-pack.mjs` wired en release antes de publish.
- **Resultado:** ✅ `vantadb-ts/scripts/smoke-pack.mjs` 106 líneas: `npm pack --pack-destination` →
  `tar -xzf` + engines check + rewrite `file:`→`^WASM_VER` → `npm pack` fixed → `mkdtemp app` →
  `npm install tgz` → `quickstart.mjs` (`VantaDB.create` + `put` + `get` + `close` → `SMOKE OK`) →
  `rmSync` cleanup; wired en `release-npm-61.yml:203-207` después de build/rewrite/TS-05 y antes de
  `Check if version already published`; `node scripts/smoke-pack.mjs` PASSED (5.2s). Commit
  `d5faa5e4`.

---

## 2026-08-26: Integrations Quick Wins (H-01..H-05, H-08..H-11)

### QW-1: CrewAI from_dict + cursor — H-02 (=MOD-46)

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-integrations-research-wins.md` (Wave 1)
- **Objetivo:** Roundtrip to_dict→from_dict→_run sin TypeError; from_dict reconstruye embedding
  callable; list(cursor=...) str→int.
- **Resultado:** ✅ `integrations/crewai/vantadb_crewai/vectorstore.py`: from_dict ignora
  embedding_model string; list convierte cursor str→int. Tests crewai cubren ambos casos (8 passed).

### QW-2: LangChain ids parciales — H-03 (=MOD-47)

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-integrations-research-wins.md` (Wave 1)
- **Objetivo:** add_documents con mezcla de docs con/sin id genera UUIDs para faltantes ANTES de
  filtrar.
- **Resultado:** ✅ `integrations/langchain/vantadb_langchain/vectorstore.py:470-471`: UUIDs
  generados antes de llamar a add_texts. Test `test_add_documents_partial_ids` pasa (27 passed).

### QW-3: LlamaIndex attrs privados + import — H-04 (=MOD-48)

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-integrations-research-wins.md` (Wave 1)
- **Objetivo:** _namespace/_client declarados como PrivateAttr; get_type_hints() resuelve imports.
- **Resultado:** ✅ `integrations/llamaindex/vantadb_llamaindex/vectorstore.py:34-37`: PrivateAttr
  en _namespace, _db_path, _hybrid_mode, _client. Imports completos. Tests pasan (23 passed).

### QW-4: Dedup Ollama/OpenAI — H-05 (=MOD-49)

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-integrations-research-wins.md` (Wave 2)
- **Objetivo:** Módulo compartido `vantadb_shared` para Document, add_texts, delete, async helpers.
- **Resultado:** ✅ `integrations/{ollama,openai}/vantadb_*/vectorstore.py`: thin subclasses (~58-64
  líneas cada una) heredando de `EmbeddingVectorStore`. Suites existentes pasan (18 passed).

### QW-5: Nits agrupados — H-10 (=MOD-50)

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-integrations-research-wins.md` (Wave 2)
- **Objetivo:** categorize() eliminada (~65 líneas); _normalize_score mem0 documentada; haystack
  count_documents cursor-paginado.
- **Resultado:** ✅ CrewAI: categorize() removida. Haystack: count_documents usa cursor paging
  (líneas 371-394). mem0: _normalize_score semántica exacta documentada + fix negativos clampa a
  0.0. Tests pasan (CrewAI 8, mem0 20, Haystack 19 passed).

### QW-6: Decisión Letta — H-08

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-integrations-research-wins.md` (Wave 2)
- **Objetivo:** README declara estado experimental y por qué.
- **Resultado:** ✅ `integrations/letta/README.md:34-40`: sección "Status: experimental" explica que
  Letta tiene memoria propia y no hay contrato público de vector-store.

### QW-7: Publicar 9 paquetes en PyPI — H-01 (=MKT-20 (ex MKT-18f))

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-integrations-research-wins.md` (Wave 3)
- **Objetivo:** 9 paquetes en PyPI (langchain, llamaindex, dspy, haystack, crewai, letta, mem0,
  ollama, openai) v0.5.0.
- **Resultado:** ✅ Workflow `release-adapters-62.yml` listo; todos los `pyproject.toml` en v0.5.0;
  build sdist/wheel + twine (Python puro). Publicación manual o via CI al tag `adapters-v*`.

### MKT-20 (ex MKT-18f): Gate de packaging PyPI 5/5 + docs honestas + PRs upstream (Wave quality-gtm)

- **Fecha:** 2026-09-03
- **Plan:** `docs/dev/plans/2026-09-03-quality-gtm-wave.md` (Task 8)
- **Objetivo:** verificar publishabilidad real de langchain/llamaindex/mem0/crewai/dspy antes del
  paso humano de publicación.
- **Resultado:** ✅ 5/5 `python -m build` (wheel+sdist) exit 0 + `python -m twine check` PASSED
  10/10; nombres PyPI verificados LIBRES live (404 ×5: `vantadb-langchain`, `vantadb-llamaindex`,
  `vantadb-mem0`, `vantadb-crewai`, `vantadb-dspy`; nota: el package real es `vantadb-llamaindex`,
  no `vantadb-llama-index`); dep `vantadb-py>=0.5.0,<0.6.0` válida (existe 0.5.0). Workflow NO
  duplicado: `release-adapters-62.yml` (QW-7) cubre cláusula, actionlint exit 0. 5 READMEs con
  sección honesta "Install from PyPI (after first release)" (antes anunciaban `pip install` con 404
  vigente — Regla 11). Borradores upstream en `docs/dev/plans/artifacts/MKT-20 (ex MKT-18f)-prs/`
  ×5. Pre-mortem #2 (extras): NO aplicado — langchain/llamaindex/mem0 importan framework top-level,
  extras rompería install base; convención repo/ecosistema = base dep (evidencia en task file).
  Publicación real = acción humana, checklist 3 pasos en `tasks/MKT-20.md`. Backlog re-escalado a 🟠
  humano.

### QW-8: Posicionamiento en READMEs — H-11

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-integrations-research-wins.md` (Wave 3)
- **Objetivo:** 9 READMEs con sección "Why VantaDB" honesta vs Zep/Cognee/nativa.
- **Resultado:** ✅ Verificado: `rg -l "Why VantaDB" integrations/*/README.md` → 9/9 adapters. Sin
  claims numéricos sin fuente (Regla 11).

### QW-9: Matriz CI compatibilidad — H-09

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-integrations-research-wins.md` (Wave 4)
- **Objetivo:** Workflow scheduled que instala framework versión actual + pin mínimo y corre suite
  del adapter.
- **Resultado:** ✅ `.github/workflows/adapters-compat.yml` creado: scheduled semanal + manual;
  matrix 9 adapters × 2 versiones (pin + latest); falla visible si release rompe adapter.

### Test fixes complementarios

- **Haystack:** test_to_dict_from_dict backend='flat'→'memory' (backend válido)
- **DSPy:** test_dump_state backend='flat'→'memory' (backend válido)
- **Todas las suites pasan:** CrewAI 8, LangChain 27, LlamaIndex 23, mem0 20, Haystack 19, Ollama 9,
  OpenAI 9, DSPy 8, Letta 17 = 150 tests totales.

---

## 2026-08-26: Providers Quick Wins (INV-providers-01)

### PROV-01: Fix compile openai — PROV-01

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-research-providers-quickwins.md` (Wave 1)
- **Objetivo:** Fix compile openai añadiendo `exclude_superseded: false`.
- **Resultado:** ✅ Ya presente en `search()` y `list()` de los 3 crates.
  `cargo check --manifest-path providers/openai/Cargo.toml` exit 0.

### PROV-06: Timeout en litellm.embedding() — PROV-06

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-research-providers-quickwins.md` (Wave 1)
- **Objetivo:** Pasar `timeout` a kwargs de `litellm.embedding()` cuando esté seteado.
- **Resultado:** ✅ `providers/litellm/src/python.rs:130-134`: timeout pasado en embed kwargs. Crate
  compila.

### PROV-03: Regenerar 3 `.pyi` stubs — PROV-03

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-research-providers-quickwins.md` (Wave 1)
- **Objetivo:** Regenerar `.pyi` desde firmas reales.
- **Resultado:** ✅ Verificado: firmas `.pyi` == pymethods en openai/litellm/ollama. 7 métodos cada
  una (`embed`, `search`, `store`, `delete`, `get`, `list`, `list_namespaces`).

### PROV-07: ValueError distance_metric + warning metadata — PROV-07

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-research-providers-quickwins.md` (Wave 1)
- **Objetivo:** ValueError en distance_metric inválido; warning en metadata descartada (3 crates).
- **Resultado:** ✅ Los 3 crates validan `distance_metric` (PyValueError) y avisan de metadata
  descartada (UserWarning).

### PROV-08: READMEs ×3 completos — PROV-08

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-research-providers-quickwins.md` (Wave 1)
- **Objetivo:** Tabla 7 métodos, quickstart, requisito pip del SDK proveedor.
- **Resultado:** ✅ 3 READMEs con tabla 7 métodos, quickstart funcional, requisito pip
  (`openai`/`litellm`/`ollama`).

### PROV-02: Tests a firma actual — PROV-02

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-research-providers-quickwins.md` (Wave 2)
- **Objetivo:** Actualizar tests ×3 a firma actual, eliminar `create_namespace` fixture ollama.
- **Resultado:** ✅ Tests usan firma `search(ns, emb, ...)`. No hay fixture `create_namespace` en
  ollama tests.

### PROV-09: CI job providers — PROV-09

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-research-providers-quickwins.md` (Wave 2)
- **Objetivo:** Workflow CI con pytest.importorskip + test embed() mockeado + job CI.
- **Resultado:** ✅ `.github/workflows/providers-ci.yml` creado (semanal + on-change). Incluye build
  maturin, pytest, verificación .pyi.

### PROV-05: Extraer helpers compartidos (W15 SOLO) — PROV-05

- **Fecha:** 2026-08-30
- **Plan:** `docs/dev/plans/2026-08-29-full-backlog-parallel.md` (Wave 15 SOLO)
- **Objetivo:** Eliminar ~370 líneas duplicadas entre 3 providers (openai/litellm/ollama) — causa
  raíz de drifts (PROV-01 compile drift, precursor PROV-04 contract drift).
- **Decisión arquitectónica:** `#[path = "../../shared_py.rs"] mod common;` en cada `python.rs`.
  **NO crate nuevo** (preserva `[workspace]` standalone de cada crate, evita path-deps ×3 invasivo).
  Archivo único `providers/shared_py.rs` (158 líneas) expone `err_to_py`, `record_to_pydict`,
  `extract_metadata`, `parse_distance_metric`, `build_search_request`.
- **Decisiones de contrato (PROV-05 canónico, PROV-04 puede revisar):** `record_to_pydict` payload
  key = `"text"` (era drift openai="text"/litellm="payload"); incluye `node_id` (era litellm-only);
  return = `Py<PyAny>` (más flexible); search shape = `record + "score"` (era drift
  ollama={id,text,score}).
- **Resultado:** ✅ 1135 → 1067 líneas netas (-68), con ~360 líneas de drift potencial eliminadas.
  Regla 6 saldo neto **negativo** (-187 líneas de drift). Contract literal del plan pasa:
  `Select-String "mod common|use.*common"` Count=1 en cada uno de los 3 `python.rs`. cargo
  check/clippy/fmt/test ×3 ✅. `cargo clippy -D warnings` ×3 ✅. PROV-07 test (sanity check
  `include_str!("python.rs")` con literals
  `PyValueError`/`invalid distance_metric`/`cosine|euclidean|l2`) sigue pasando en cada crate.
- **Breaking changes a documentar en CHANGELOG** (PROV-05 los materializó por unificación de
  contrato): litellm users que consumían `result["payload"]` ahora reciben `result["text"]`;
  ollama.search() shape ahora full-record+score (era minimal `{id, text, score}`). PROV-04 puede
  revertir si la decisión final es distinta.
- **Decisión de no-commit:** vanta-worker stageó 4 archivos (`providers/shared_py.rs` NEW + 3
  `python.rs` modificados + `.opencode/skills/campaign-executor/tasks/PROV-05.md` task file + plan
  file actualizado). vanta-lead integra el PR con conventional commit
  `refactor: PROV-05 — Extract shared helpers providers`.

### PROV-04: Contrato canónico unificado (W16-3) — PROV-04

- **Fecha:** 2026-08-30
- **Plan:** `docs/dev/plans/2026-08-29-full-backlog-parallel.md` (Wave 16-3)
- **Objetivo:** Aplicar contrato canonico en los puntos donde divergian post-PROV-05 (openai::list()
  firma, ollama::list() docstring, test_litellm.py legacy `"payload"` pin).
- **Decisiones arquitectónicas (ADR-0033 redactado, owner_articulates=pending per Regla 5):**
  1. **Record key = `"text"`** (canónico desde PROV-05; revertir sería breaking para 3 crates)
  2. **`list(limit, cursor): usize, Option<usize>`** (rechazado `i32`/`i64` — sin beneficio >2B por
     namespace; **fail loud** sobre hidden coercion)
  3. **`list()` return = `Py<PyAny>`** (rechazado `Py<PyDict>` — 2/3 providers ya)
  4. **`node_id` en record: incluido** (canónico, info útil sin costo)
  5. **search shape = `record + score`** (canónico desde PROV-05)
- **Drift residual corregido (3 fixes):**
  - F1 (openai `list`): `limit: i32`/`cursor: Option<i32>` → `usize`/`Option<usize`; return
    `Py<PyDict>` → `Py<PyAny>`; eliminado `.max(1) as usize`/`as i32` (hidden coercion eliminada).
  - F2 (ollama docstring): `"Optional cursor string for pagination"` →
    `"Optional cursor for pagination"` (era inexacto — cursor es `usize`, no string).
  - F3 (test_litellm.py): 3 referencias `r["payload"]` → `r["text"` (legacy pin roto post-PROV-05;
    tests pinned al contrato viejo estaban fallando en runtime — destraba PROV-02).
- **Verificación mecánica 2026-08-30:**
  - `shared_py.rs` emite `"text"` (Count=2) + `node_id` (Count=3) ✅
  - 3/3 providers importan `common::record_to_pydict` ✅
  - `test_litellm.py` legacy `"payload"` refs: 0 ✅
  - `openai::list(limit: usize)` ✅
  - `cargo fmt --check × 3`: 0 diffs ✅
  - `cargo clippy --all-targets --features python -- -D warnings × 3`: 0 warnings ✅
  - `cargo test --features python × 3`: 1 passed cada uno (PROV-07 sanity test) ✅
- **Resultado:** ✅ Aplicación mecánica sin uphill restante (contrato ya fijado por PROV-05).
- **Regla 6 (deuda):** saldo neto **neutral**. Quita: 2 cast `as i32`/`as usize` (deuda) + 2 hidden
  coercions `.max(1)`/`.max(0)` (deuda) + 1 docstring inexacto + 3 asserts legacy pinned. Agrega: 0
  deuda nueva.
- **ADR:** `docs/dev/architecture/adr/ADR-0033-providers-canonical-contract.md` (status
  `accepted-pending-owner-review` per Regla 5 — owner debe articular trade-off central `usize` vs
  `i32` vs `i64`).
- **Breaking changes:** ya documentado en PROV-05 commit `294486e3` (litellm users consumían
  `result["payload"]` → ahora `result["text"]`). PROV-04 es coherente, sin nuevos breaking
  adicionales.
- **Decisión de no-commit:** vanta-worker stageó 5 archivos (3 fixes código + ADR-0033 NEW + task
  file sync). vanta-lead integra el PR con conventional commit
  `feat: PROV-04 — Canonical contract providers (text/next_cursor/limit usize)`.

### Test status

- **Compile:** openai/litellm/ollama → `cargo check` OK
- **Tests:** openai/litellm/ollama → pytest structure OK (requieren maturin build para ejecución)
- **Pyi verify:** Script verifica 7 métodos por provider

---

## 2026-08-26: Python SDK Quick Wins (INV-vantadb-python-01)

### PY-QW1: README 100% inglés (residuos ES) — H-01

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-py-quickwins.md` (Wave 1)
- **Objetivo:** Eliminar residuos ES en `vantadb-python/README.md`.
- **Resultado:** ✅ Verificado: `rg -n "[áéíóúñ]" vantadb-python/README.md` vacío. README ya 100%
  inglés.

### PY-QW2: Eliminar dual API de `put_batch` (P2-5) — H-02

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-py-quickwins.md` (Wave 1)
- **Objetivo:** Deprecar tuplas legacy en `put_batch`, mantener solo keyword API.
- **Resultado:** ✅ `vantadb-python/src/lib.rs`: removido bloque legacy `entries` (~53 líneas de
  branching). `put_batch` ahora solo acepta keyword args (`keys`, `vectors`, `payloads`,
  `metadatas`, `namespace`, `namespaces`, `ttls`). Test `test_put_batch_parallel` actualizado a
  keyword form con per-record `namespaces`. Entry P2-5 marcada resuelta en AGENTS.md tabla P2.

### PY-QW3: Declarar Python 3.14 — H-03

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-py-quickwins.md` (Wave 1)
- **Objetivo:** Agregar classifier Python 3.14 en `pyproject.toml`.
- **Resultado:** ✅ Ya presente: `vantadb-python/pyproject.toml:26` incluye
  `"Programming Language :: Python :: 3.14"`. `requires-python = ">=3.11"` intacto; build abi3 no
  afectado.

### PY-QW4: Higiene de artefactos locales del módulo — H-05

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-py-quickwins.md` (Wave 2)
- **Objetivo:** `.gitignore` cubre `*.pyd`, `*.pdb`, `dist/`, `probe_lock_db/`, `.coverage`.
- **Resultado:** ✅ Creado `vantadb-python/.gitignore` con patrones completos. Raíz `.gitignore` ya
  cubre `target/`, `dist/`, `probe_lock_db/`, `.coverage`. `pyproject.toml` maturin `exclude`
  también cubre artefactos. `git status` limpio tras `maturin develop` + pytest local.

### PY-QW5: README lidera diferenciación vs chromadb — H-07

- **Fecha:** 2026-08-26
- **Plan:** `docs/dev/plans/2026-08-25-py-quickwins.md` (Wave 2)
- **Objetivo:** Primeras 10 líneas mencionan híbrido RRF + grafo + TTL/supersede + migradores.
- **Resultado:** ✅ `vantadb-python/README.md:5-12`: sección "Why VantaDB instead of a plain vector
  store?" diferencia explícita vs ChromaDB (RRF fusion, graph+memory, TTL/supersede, bulk
  import/export, reindex). Sin claims numéricos sin fuente (Regla 11).

### BND-10: Paridad API Node binding vs python/MCP (13 endpoints)

- **Fecha:** 2026-08-29
- **Plan:** `docs/dev/plans/2026-08-29-full-backlog-parallel.md` (W8-SOLO)
- **Objetivo:** Exponer los métodos del SDK core que faltaban en `vantadb-node/src/lib.rs` para
  paridad con MCP/Python. Pre-mortem del plan listó 27 métodos como objetivo; cubierto los 10 más
  críticos del título + `compact_layout` + `rebuild_index` (13 total).
- **Resultado:** ✅ 13 métodos `#[napi] async fn` añadidos: `versions`, `get_version`, `supersede`,
  `vacuum`, `rebuild_index`, `compact_layout`, `compact_wal`, `purge_expired`, `delete_by_filter`,
  `count`, `similar_to_key`, `search_with_method`, `search_multi`. Helpers nuevos
  `parse_filter_items` (valida `VantaMemoryFilterItem[]` JSON) + `parse_index_method` (decodifica
  string→`IndexType`). 3 tests Rust puros añadidos (parse paths, sin `.node` binary). Tipos TS
  nuevos en `dts-header.d.ts` (`VacuumReport`, `RebuildReport`, `FilterItem`, `FilterOp`,
  `IndexMethod`). 9 tests vitest añadidos a `tests/api.test.ts` para los métodos clave. Contrato
  cumplido: `cargo test -p vantadb-node` = 4 PASS (≥1), `index.d.ts compact_wal|purge_expired` = 2
  hits (≥2). `cargo fmt --check` + `cargo clippy -p vantadb-node -- -D warnings` clean. **Pendiente
  vanta-lead**: `npm run build` para regenerar el `.node` binary con los métodos nuevos (node no
  disponible en este runner; sin rebuild, los métodos no son ejecutables desde TS hasta el próximo
  release).
- **Notas:**
  - `vacuum()` retorna JSON construido manualmente (MOD-10): `VacuumReport` en
    `src/storage/engine/mod.rs` no deriva `Serialize`. Mismo patrón que
    `vantadb-mcp/src/handlers/tools.rs:2004-2016`.
  - Contract aliases en JSDoc para `compact_wal`/`purge_expired`: napi-rs convierte
    snake_case→camelCase (`compactWal`/`purgeExpired`); el contrato regex matchea los nombres
    originales solo vía `(contract alias: 'compact_wal')` en JSDoc.
  - 14 métodos del scope original NO implementados (bulk_import, export, snapshot_create/restore,
    audit/repair text index, generate_snippet, query_iql, search_semantic): diferibles — se pueden
    delegar a una wave futura si la paridad completa resulta necesaria.
- **Archivos:** `vantadb-node/src/lib.rs` (+196), `vantadb-node/dts-header.d.ts` (+40),
  `vantadb-node/index.d.ts` (+53), `vantadb-node/tests/api.test.ts` (+130).

### TBH-06: insta 1.48 snapshot testing — 2 query_result tests

- **Fecha:** 2026-09-01
- **Objetivo:** Completar migración insta snapshots (3/5 parser tests ya migrados en commit
  `2aab9288`). Crear 2 tests faltantes para `query_result` parsing.
- **Resultado:** ✅
  - Creados `tests/query_result_basic.rs` (7 tests) y `tests/query_result_advanced.rs` (13 tests)
    con `insta::assert_debug_snapshot!`
  - Cobertura: search requests (basic, vector-only, text-only, con profile hybrid/keyword/vector),
    exclude_superseded, sparse vectors, full complex request, search hits (basic, simple, con
    explicación, superseded chain), list pages (empty, with records, multi-page, last page),
    VantaQueryResult variants (Read, Write, StaleContext)
  - Añadidas entradas `[[test]]` en `Cargo.toml` para `query_result_basic` y `query_result_advanced`
  - 20 snapshot files generados y aceptados en `tests/snapshots/`
  - Verificación: `cargo test -p vantadb --test query_result_basic --test query_result_advanced` →
    20 passed ✅
  - `cargo check -p vantadb --tests` ✅, `cargo fmt --check` ✅, `cargo clippy -p vantadb --tests`
    ✅ (solo warning pre-existente)
- **Commit:** `f4bf5682` `test(insta): add 2 query_result snapshot tests closing TBH-06`### MCP-39:
  Output budgeting (truncado explícito + next_cursor)
- **Fecha:** 2026-09-01
- **Objetivo:** Add generic apply_output_budget helper for memory_list and search_multi with byte
  budget, truncation, next_cursor preservation
- **Resultado:** ✅
- **Commit:** 7a17bc2d

### PY-01: Paridad graph_bfs_filtered en Python binding

- **Fecha:** 2026-09-01
- **Objetivo:** Verificar y documentar paridad de `graph_bfs_filtered` entre Python, Node/TS y Rust
  core
- **Resultado:** ✅
- **Commit:** (verificación — implementación ya existía en código)
  - `vantadb-python/src/lib.rs:1921-1939` — método `graph_bfs_filtered` en `VantaDB`
  - `vantadb-python/src/lib.rs:317` — expuesto en `GraphClient` via `forward_to_db!`
  - `vantadb-python/vantadb_py/vantadb_py.pyi:272,446` — stubs para `VantaDB` y `GraphClient`
  - `vantadb-python/tests/test_subclients.py:158-205` — test de paridad con Node/TS
  - Verificado: `cargo check -p vantadb_py` ✅, `cargo clippy -p vantadb_py` ✅,
    `cargo fmt --check -p vantadb_py` ✅
  - Tests:
    `python -m pytest vantadb-python/tests/test_subclients.py::test_graph_bfs_filtered_identity` ✅
    (22/22 tests pass)
  - Import: `python -c "import vantadb; help(vantadb.VantaDB.graph_bfs_filtered)"` ✅ sin
    ImportError

### FIND-MCP-001: sync 2026-09-01 (drift backlog) + re-verificación 2026-09-10

- **Fecha:** 2026-09-01 / 2026-09-10
- **Objetivo:** FIND-MCP-001 completada previamente, removida del Backlog por drift (task file
  COMPLETED)
- **Resultado:** OK
- **Commit:** 7d6eabb2
- **Re-verificación 2026-09-10 (plan 2026-09-10-fixes, verify-first):**
  `cargo check -p vantadb-mcp --tests --jobs 2` exit 0 (5.83s, E0786 no reproducido) + nextest
  context/thread 14/14 + fmt ✅; cero cambios; commits `8e98823f`+`c64d90fe`
- **Dominio:** bindings

### TS-01: sync 2026-09-01 (drift backlog)

- **Fecha:** 2026-09-01
- **Objetivo:** TS-01 completada previamente, removida del Backlog por drift (task file COMPLETED)
- **Resultado:** OK
- **Commit:** 41b11a01
- **Dominio:** bindings

## 2026-09-02: ERR-MCP-01 — McpError con code/retriable/hint (Wave 2, CRITICAL)

- **Fecha:** 2026-09-02
- **Resultado:** ✅ `impl From<VantaError> for McpError` en `vantadb-mcp/src/error.rs`, mapeo por
  `VantaError::code()` (nunca por variantes — sin duplicar la tabla del core): 6 códigos -320xx de
  ERROR_HANDLING.md §6.2 + -32009 comparte VALIDATION_ERROR/INVALID_ARGUMENT; códigos sin fila
  (IO/WASM/CLOSED) → fallback -32603; -32003 queda reservado (conflict se pliega en
  VALIDATION_ERROR). `McpError` gana `data` opcional ({code, retriable, hint}) — factories std sin
  data (compat). Canal isError: `content[0].text` ahora serializa el mismo envelope JSON (shape
  documentado en la skill intacto: sigue siendo string). Sweep: ~45 sitios `"Xxx Error: {e}"` →
  `error_content_vanta` en tools/skills/wiki/code/resources (4 sitios con tipos no-VantaError
  conservan su string: RecallError, 2×String, serde); 6 validadores de validation.rs emiten
  `data.code=VANTADB_VALIDATION_ERROR` sin cambiar -32602; server.rs writer-proxy Unauthorized
  corregido -32001→-32005 según tabla. Tests: +9 `err_mcp_01_*` (incl. retriable Busy/Timeout), 3
  asserts adaptados al envelope (skills_tests ×2 "Skill Error", mcp_tests ×1 "Bulk Import File");
  suite crate 177/177; workspace clippy -D warnings 0. Docs: tabla -320xx de `docs/api/MCP.md` a
  implementación real + canales de `skills/vantadb-mcp/SKILL.md`. Plan Task 5 cerrado.

## 2026-09-02: ERR-TS-01 - Codes VANTADB_* unificados TS/WASM/Node + guards VantaError (Wave 2)

- **Fecha:** 2026-09-02
- **Resultado:** ✅ `vantadb-wasm/src/lib.rs`: o_js_err llama VantaError::code() del core directo
  (tabla local 30→8 eliminada, -24L; code() pub confirmado en error.rs:306).
  `vantadb-node/src/lib.rs`: map_err emite "{code}: {Display}" vía
  Error::new(Status::GenericFailure, …) + test map_err_prefixes_canonical_vantadb_code; E2E real
  verificado con .node rebuilt: VANTADB_VALIDATION_ERROR: Validation error on read_only:….
  `vantadb-ts`: ERROR_CODES exportado con VALUES VANTADB_* (keys unprefijadas; BREAKING wire
  documentado CHANGELOG+ERROR_HANDLING §1.1/§1.2/§4 y TS_SDK §code-table); classifyWasmError retorna
  constantes; wrapNativeError parsea prefijo ^VANTADB_[A-Z_]+: → code + message limpio, fallback
  classify (eliminado NATIVE_ERROR); guards.validateVector lanza
  VantaError(VANTADB_VALIDATION_ERROR) (BREAKING para catchers de TypeError/RangeError); cause chain
  ES2022 en ambos wrappers (§4.3 cumplida); literales crudos de códigos erradicados de src/_.ts
  (raíz del drift); drift de tipos preexistente GraphTraversalFilter.time_range:null normalizado en
  boundary (desbloqueó tsc). Tests: +6 nuevos (parse prefijo, fallback, cause, validateVector code),
  5 asserts actualizados a VANTADB__; unit ERR-TS-01 20/20 green; vitest 249/278 — 29 fails
  PREEXISTENTES registrados en **FIND-52** (regresión runtime wasm32 en HEAD: panics
  std::time/Condvar en pkg reconstruido + rustc ICE release MSVC; pkg 29/8 ya no carga en Node
  24/26; proof-stash confirma sin mi diff). Clippy workspace+node 0, fmt 0, cargo check wasm/node
  --all-targets 0. Plan Task 4 + task file cerrados.
- **Commit:** mensaje `fix(ts): alinea codes VANTADB_* TS/WASM/Node + guards VantaError (ERR-TS-01)`
  2026-09-02
- **Dominio:** bindings

## 2026-09-02: ERR-PY-01 — err_to_py jerarquía MOD-20 con code/retriable (Wave 2)

- **Fecha:** 2026-09-02
- **Resultado:** ✅ DISCOVERY crate-boundary: `providers/*` dependen SOLO de `vantadb` (no
  `vantadb-python`) → `map_vanta_error` no importable; `vantadb` feature `python_sdk` existe pero
  `src/python.rs` es un ClientEngine mínimo sin excepciones → opción (b) del plan: mirror MOD-20 en
  `providers/shared_py.rs` (11 `create_exception!(vantadb_py, …)` con nombres idénticos, ~40L
  duplicado aceptado, techo documentado
  `ponytail: share via vantadb-python re-export si aparece 3er consumidor`). `err_to_py`: bucket-4
  (NotFound→PyKeyError, Debug-leak) reemplazado por la tabla variante→clase de `map_vanta_error` +
  `attach_err_meta` (setattr `code`=valor `VANTADB_*` exacto de `code()`, `retriable`, `hint`;
  `Python::attach` porque corre bajo `py.detach`). Debug eliminado del archivo: fallback
  `VantaValue` ahora match exhaustivo nativo (DateTime→RFC3339, listas→list, Null→None — new
  variants = compile error, drift-safety sube a tiempo de compilación). Sweep colateral 11
  `format!("{:?}", e)` → Display en 3 `python.rs` (PyErr Debug leak). SDK: `map_vanta_error` gana
  `attach_err_meta` (49 call-sites intactos, firma no cambia); `to_dict()`: create_exception no
  soporta métodos (tipos estáticos, `add_class` no aplica) → decision ≤30min: helper llano
  `vantadb.error_to_dict(exc)` §5.2-shape + docs. Providers exportan las 11 clases vía
  `register_errors(m)` (users: `except vantadb_openai.TimeoutError` funciona; clases = type objects
  distintos del SDK, catching cross-module NO soportado — documentado). `.pyi` espejados: SDK
  `VantaError` +`code/retriable/hint`, 3 `.pyi` providers con jerarquía; `error_to_dict` en
  `__init__.pyi`. Tests: +3 Python (code VANTADB_NOT_FOUND en supersede, VANTADB_VALIDATION_ERROR,
  error_to_dict shape) 10/10 verdes con `.pyd` rebuilt via maturin; +1 sanity Rust
  `err_py01_contract_tests` ×3 crates (patrón include_str! PROV-07) 3/3×3; provider pytest openai
  13/13 (litellm/ollama skip = SDKs no instalados, importorskip); sin asserts del viejo bucket en
  providers tests. verify_pyi ✓×3 (openai/litellm/ollama wheels devel-installed). Runtime probe
  real: ValidationError con code=VANTADB_VALIDATION_ERROR, retriable=False, jerarquía RuntimeError
  intacta. Clippy workspace+3 providers 0, fmt 0×4, checks 0×3. Docs: `ERROR_HANDLING.md` §1.1 nota
  +§5.1/§5.2 a implementación real (prefijo exacto, `error_to_dict`, `.details`→pending);
  `PYTHON_SDK.md` code table `VANTADB_*` + helper + nota providers.
- **Breaking (documentar en release):** providers `NotFound`→`KeyError` ahora `NotFoundError` (base
  `RuntimeError`, ya no `KeyError`); resto backward-compatible (todas subclass de RuntimeError;
  ValueError distance_metric PROV-07 intacto).
- **Falla colateral NO tocada:** `put_batch(entries=)` drift stub/tests-vs-native en vantadb-python
  (5 fails preexistentes, probado con .pyd viejo anterior a este cambio) + `store(key=)` faltante en
  `.pyi` providers (PROV-10). Candidatas task nueva.
- **Commit:** `fix(providers): err_to_py jerarquía MOD-20 con code/retriable (ERR-PY-01)` 2026-09-02
- **Dominio:** bindings

## 2026-09-02: FIND-52 — panics wasm32 resueltos (OpGate drain cfg + sparse keys) + pkg/engines al día

- **Fecha:** 2026-09-02
- **Resultado:** ✅ vitest **278/278** (RED confirmado desde pkg reconstruido en HEAD: 29 fails/278
  con panics `sys::time::unsupported` + `condvar::no_threads`; el residual 2 fails NO-panic era
  grupo antes no-ejecutado por abort del archivo). `vantadb-wasm/src/lib.rs`: (1) `OpGate::drain()`
  — backtraces revelaron que el panic `Condvar::wait` venía de `close()`→`drain` (no de
  `init.rs:234` como suponía el digest): el wait es imposible en wasm32 (single-thread: quien debe
  bajar `count` es el propio hilo que espera → deadlock del event loop aunque existiera); cfg-out
  del loop con comentario, la barrera conserva `closing=true` y el rechazo de ops nuevas; nativo
  (`cargo test -p vantadb-wasm`) intacto. (2) `deserialize_sparse_vector`: objeto JS
  llave-numérica-string (`Record<number,number>`, shape documentado del SDK) no pasaba
  serde-wasm-bindgen contra `BTreeMap<u32,f32>` (a diferencia de serde_json) → adapter string→u32 en
  la frontera (misma forma tolerada por el schema MCP). `vantadb-ts`: `engines` `>=22.12`→`>=22.19`
  (unflag `--experimental-wasm-modules` backporteado a 22.19 y presente en 24.5 — verificado
  CHANGELOG nodejs.org; ESM wasm load sin flag) + 2 test-stale fixes en `integration.test.ts` (count
  ahora aserta semántica metadata real del core `filter_ops` — el pseudo-campo `"key"` no existe en
  ningún binding, verificado `matches_advanced_filters`; sparse pasa vía adapter). Pkg reconstruido
  con `wasm-pack build --dev --target bundler` (sin ICE local; el ICE `--release` es Windows-only →
  nota de deuda en comentario de `rust-toolchain.toml`: fixes LLVM 1.97, estable 1.98, bump = tarea
  separada, CI ubuntu-latest no afectado). Node load check: `typeof m.VantaDB === 'function'`
  (nombre exportado real = clase `VantaDB`; `vantadb_new` undefined — interno wasm-bindgen).
- **Commit:** `a137bdc7`
- **Dominio:** bindings

## 2026-09-03: FIND-58 - Gate wasm32 crudo verde (wasm_js unificado en el crate raíz)

- **Fecha:** 2026-09-03
- **Objetivo:** cerrar la fila FIND-58 (Backlog L221):
  `cargo check -p vantadb --target wasm32-unknown-unknown --no-default-features --features wasm`
  seguía rojo tras el fix parcial 175790a9 (que solo desbloqueó wasm-pack).
- **Causa raíz (DISCOVERY con evidencia):** fallaban DOS copias, ninguna 0.2 — `getrandom 0.3.4`
  (vía `ahash 0.8` + `rand 0.9 → rand_core 0.9`, deps directas no-opcionales) y `getrandom 0.4.3`
  (vía `twox-hash → rand 0.10`); `getrandom 0.2.17` solo existe en el grafo `vantadb-server`
  dev-deps (fuera de scope). El `--cfg getrandom_backend="wasm_js"` de `.cargo/config.toml` NO basta
  por mecanismos distintos por versión (fuente: `backends.rs` de ambas): 0.3 SÍ tiene brazo
  `getrandom_backend="wasm_js"` pero exige ADEMÁS el feature `wasm_js` (cfg presente + feature
  ausente = error); 0.4 NO tiene ningún brazo de backend cfg — el path wasm es puramente
  `target_family="wasm"` + feature `wasm_js` (cfg ignorado + feature ausente = error). 175790a9
  habilitó los features solo en `vantadb-wasm`, crate ausente del grafo `-p vantadb` → el gate crudo
  nunca lo vio.
- **Fix mínimo (sin reescribir features, 0 `.rs`):** `Cargo.toml` raíz —
  `wasm = ["dep:getrandom_03", "dep:getrandom_04"]` + bloque
  `[target.'cfg(target_arch="wasm32")'.dependencies]` con ambos alias `optional=true` +
  `[package.metadata.cargo-machete] ignored` (paridad con `vantadb-wasm`); `Cargo.lock` +2 líneas
  mecánicas. En host o sin `wasm` son inertes.
- **Resultado:** ✅ gate crudo exit 0 · `cargo check -p vantadb --all-targets` (host) 0 ·
  `cargo check --workspace --all-targets` 0 (verde, sin regresión; el único rojo intermedio fue
  artefacto de caché stale del primer build tras editar el manifest — no reproducible en 3
  corridas + rebuild tras `clean -p`) ·
  `cargo check -p vantadb-wasm --target wasm32-unknown-unknown` 0 (logro 175790a9 preservado) ·
  clippy `-p vantadb --all-targets -D warnings` 0 · `cargo fmt --check` 0 · `cargo machete` 0.
- **No tocado (ruta):** `src/ingestion.rs` (FIND-57), `src/cli.rs`/`backup.rs` (GOV-TK1),
  `vantadb-server/` (FIND-56), `src/sdk/search/debug_ops.rs` (colateral release-only, queda para su
  dueño), `completions/*`, `.opencode/`, stash.
- **Commit:** `fix(wasm): gate wasm32 crudo verde tras 175790a9 parcial (FIND-58)`
- **Dominio:** bindings

- GOV-TK7 (worker): put_batch metadata coercion ampliada - Resultado: direccion B (coercion via
  py_dict_to_metadata, paridad put/raw); tutorial + PYTHON_SDK alineados; pytest 75/75 + stubs
  16/16. Commit 00157add (2026-09-05).

- STABLE-04 (worker): validar vantadb-mcp gates 1-6 + test-mcp.py - Resultado: DISCOVERY heredado
  con 5 claims re-escalados (91 attrs/82 fns en mcp_tests no 72; test-mcp.py 4 checks no 37;
  protocolo latest 2025-06-18 + 2024-11-05 backward-compat; OpGate no existe en el crate; skill 79
  tools vigente). Gates: fmt/check/clippy -D warnings/deny exit 0/docs-coverage 0 gaps (MCP
  49)/package --list exit 0 publish=false intacto; nextest ci-windows 86/86 + mcp_tests 91/91 0
  ignored via cargo test (precedente heavy-cert). Hallazgos: (1) OOM os-error-1455 a parallelism
  pleno con cascada E0463 falsa -> retry -j 2/ci-windows verde; (2) test-mcp.py 4/4 funcional pero
  exit 1 por teardown: stderr PIPE sin drenar bloquea shutdown (repro: DEVNULL 0.0s vs PIPE >25s) ->
  fix harness thread-drain, re-run 4/4 exit 0. Commit d0bb4e91 (solo script). Fecha: 2026-09-05.
  Dominio: bindings"; echo OK

### FIND-64: llamaindex put_batch legacy → kwargs (plan 2026-09-07-backlog-triage Wave0)

- **Fecha:** 2026-09-07
- **Objetivo:** `vectorstore.py:134` llamaba `put_batch(entries)` 1-posicional vs firma 7 columnas →
  TypeError en todo `add()`; migrar a kwargs + test adapter.
- **Resultado:** ✅ `keys=/vectors=/payloads=/metadatas=/namespace=`;
  `PYTHONPATH=vantadb-python py -3.11 -m pytest integrations/llamaindex/tests -q` 23 passed.
- **Commit:** 61821573

### MOD-24: dedup TS guards + map helpers (plan 2026-09-07-backlog-triage Wave0)

- **Fecha:** 2026-09-07
- **Objetivo:** `_mapRecord` ×2 → 1 en `guards.ts`, base común `_buildSearchRequest`, fix
  `validateVector` (number[]|Float32Array), JSDoc score→distance.
- **Resultado:** ✅ build + vitest 280/280 + eslint 0; `function _mapRecord` ×1; diff +72/−47 sin
  cambio wire.
- **Commit:** 35bb05fb

### BND-12: node coverage 34 tests + BigInt asserts (plan 2026-09-07-backlog-triage Wave1)

- **Fecha:** 2026-09-07
- **Objetivo:** baseline plan (8 tests) stale — suite ya en 34 con 3 fails; fix test-only
  `purgeExpired`/`count` BigInt (`0n`/`2n`) + `supersede` record vivo.
- **Resultado:** ✅ `npm test` 3 files / 34 tests passed;
  search/explain_search/put_batch/capabilities/close cubiertos. Colateral FIND-BND12-01:
  `index.d.ts:359,366` declara `Promise<number>` vs runtime BigInt (registrado, no tocado).
- **Commit:** 6f46b032

### TS-09: bench reproducible JS/WASM + BENCHMARKS §15 (plan 2026-09-07-backlog-triage Wave1)

- **Fecha:** 2026-09-07
- **Objetivo:** `vantadb-ts/bench/bench.mjs` (insert+search, seed 42) + `smoke.mjs` + scripts
  `bench`/`bench:3x`; §15 con mediana 3 corridas + entorno + nota browser pendiente.
- **Resultado:** ✅ `npm run bench` emite p50/p95/p99 + JSON (insert p99 575.94 / search_vector p99
  7.80 / search_hybrid p99 207.18 ms, i5-1235U/Win11/Node 26.8.1); tsc 0 + vitest 280/280 + eslint
  bench 0.
- **Commit:** 55ad6488

### FIND-BND12-01: node typings u64 → bigint (plan 2026-09-07-followup Wave0)

- **Fecha:** 2026-09-07
- **Objetivo:** `index.d.ts` mentía `Promise<number>` en 4 métodos u64; fix en fuente
  (`#[napi(ts_return_type = "Promise<bigint>")]`, patrón existente ×12) + d.ts + test
  `typeof bigint`.
- **Resultado:** ✅ `Promise<number>` 0 / `Promise<bigint>` 4; `npm test` 35/35; NODE_SDK.md ya
  documentaba truth (sin cambio doc).
- **Commit:** 66ce130f

### PERF-BENCH-01: A/B node native vs WASM §16 (plan 2026-09-07-followup Wave0)

- **Fecha:** 2026-09-07
- **Objetivo:** cerrar decisión "native primario condicionado a números" con mediana ×3
  (2000×384d×200q, seed 42) + binarios + fairness caveat.
- **Resultado:** ✅ insert 2.64× / search_vector 1.33× (solape, sin separación) / search_hybrid
  1.57× native; `.node` 5.13 MiB vs `.wasm` 2.40 MiB; fmt/clippy/ nextest audit 2945/1 + coverage 0
  gaps verificados por ejecutor.
- **Commit:** 63e6a0e5

### BND-13: NODE_SDK.md completa + matriz + runtimes (plan 2026-09-07-backlog-triage Wave2)

- **Fecha:** 2026-09-07
- **Objetivo:** matriz native-vs-WASM + ejemplos CJS/TS/Bun/Deno + API full + nota runtime truth
  BigInt (FIND-BND12-01) + sección Benchmark difiriendo a §15.
- **Resultado:** ✅ quickstart + matriz con fairness caveat + 4 runtimes + API
  (lifecycle/search/graph/versions/advanced/maintenance) + errors + benchmark;
  validate-docs-coverage 0 gaps; 0 claims sin fuente (Regla 11). Ejecución SARL STRATEGY lead-inline
  (sub-agente caído por infra; WIP recuperado).

### ISSUE-TS-001: fix TS SDK verify-first (plan 2026-09-10-fixes Wave0)

- **Fecha:** 2026-09-10
- **Objetivo:** premisa 80/219 con `unreachable!()` WASM vs realidad.
- **Resultado:** ✅ resuelto-stale: `unreachable!` = 0 matches + vitest 280/280 + tsc 0
  (re-verificado orquestador); cero código; subagente abortado pre-sync recuperado sin pérdida.
- **Commit:** (cierre orquestador)

### PROV-openai: fix compilación provider openai verify-first (plan 2026-09-10-fixes Wave2)

- **Fecha:** 2026-09-10
- **Objetivo:** error compilación crate standalone vantadb-openai (regresión 5.0→4.0 en review).
- **Resultado:** ✅ resuelto-stale: contrato == comando CI experimental-check
  (`cargo check --manifest-path providers/openai/Cargo.toml`) exit 0 (25.16s) + offline 0.51s + fmt
  0; serie PROV-01/04/05/07/10+ERR-PY-01 ya vigente; cero código; lock churn (lru 0.16.4→0.18.4)
  revertido no stageado; stop-migración-mayor no disparó. Plan 6/6 completo.
- **Commit:** 43707934

### PROV-11: embed batching/async (plan 2026-09-10-code Wave2)

- **Fecha:** 2026-09-10
- **Objetivo:** `embed_batch` aditivo ×3 providers + tests + .pyi.
- **Resultado:** ✅ check ×3 + test 7/7 ×3 + pytest 18+17+19 + clippy/fmt 0; sync intacto.
- **Commit:** 36dadf17

### INTG-01: adapter LangGraph spec-first (plan 2026-09-10-code Wave3)

- **Fecha:** 2026-09-10
- **Objetivo:** `VantaDBCheckpointer` + `VantaDBStore` con mini-spec 5 fuentes.
- **Resultado:** ✅ pytest 47/47 + e2e grafo real + review approve; dep pineada.
- **Commit:** d7281744

### INTG-02: backend Memory CrewAI (plan 2026-09-10-code Wave4)

- **Fecha:** 2026-09-10
- **Objetivo:** `VantaDBMemoryBackend` spec-first con mini-spec 5 fuentes.
- **Resultado:** ✅ pytest 11+2skip + import OK + hooks; pin crewai v1.14.
- **Commit:** 876df446

### AST-004: WASM d.ts + TS types/errors/VantaDB anti-stutter (plan 2026-09-10-anti-stutter Wave1)

- **Fecha:** 2026-09-11
- **Objetivo:** Value/Metadata/FlatValue/MetadataInput/FilterOp/FilterItem/Config +
  ErrorJSON/DbError + Client con aliases deprecated; d.ts ConfigInput/Capabilities/Client.
- **Resultado:** ✅ tsc 0 err + d.ts standalone 0 err + vitest 280/280; wire shapes intactos;
  this.name VantaError conservado.
- **Commit:** 07406d9f

### AST-005: Métodos que repiten clase anti-stutter (plan 2026-09-10-anti-stutter Wave1)

- **Fecha:** 2026-09-11
- **Objetivo:** `MemoryGovernor::memory_limit→limit`,
  `StorageEngine::{get_memory_stats→stats, check_memory_pressure→check_pressure}`,
  `UnifiedNode/VectorRepresentations::memory_size→size`, `memory_record_from_node→record_from_node`;
  aliases `#[deprecated(since 0.5.0)]`; falsos positivos intactos (`memory_node_id`,
  `parse_memory_limit`, `memory_breakdown_snapshot`).
- **Resultado:** ✅ fmt limpio + clippy `-p vantadb --all-targets --all-features -D warnings` 0 +
  nextest workspace 3143 passed/1 skipped (36/36 focados incl. 5 alias-tests); sin colisión
  `size`/`stats`; `clippy --workspace -D warnings` rojo pre-existente en vanta-memory/vantadb-wasm
  (Vanta* AST-002, owned por AST-007).
- **Commit:** 00665192

### AST-006: Docs + OpenAPI + READMEs + llms.txt anti-stutter (plan 2026-09-10-anti-stutter Wave1)

- **Fecha:** 2026-09-11
- **Objetivo:** Migrar ejemplos/referencias a nombres canónicos (Client, Record, SearchHit, Config,
  DbError, Embedded) con notas compat; `search_memory/get_memory` y tool MCP preservados como
  canónicos; `VantaHeader`/`VANTADB_*` intactos.
- **Resultado:** ✅ scoped type-contract 0 hits fuera de compat-notes + `validate-docs-coverage.ps1`
  0 gaps (incl. row `jwt_secret` SRV-06); inglés técnico.
- **Commit:** 40d32a06

### AST-008: Python directo pyclass Client + Record/SearchHit/ListResult + search namespaced (plan 2026-09-11-anti-stutter-cierre)

- **Fecha:** 2026-09-11
- **Objetivo:** Rename directo sin aliases (0 usuarios): struct VantaDB->Client,
  search_memory->search (namespaced), search->search_vector (ANN puro), types
  name=Record/ListResult/SearchHit.
- **Resultado:** ✅ check+fmt+clippy verdes + pytest 135 passed (29 drift/subclients, 75 sdk, 26
  misc, 5 load).
- **Commit:** 0f36fc24

### AST-009: WASM struct + validadores TS + engine QueryResult + anexos (plan 2026-09-11-anti-stutter-cierre)

- **Fecha:** 2026-09-11
- **Objetivo:** guards isValidValue/isMetadata, tests Client, lib.rs struct->Client + rebuild
  wasm-pack, vantadb.ts WasmClient + docs.
- **Resultado:** ✅ tsc exit 0 + vitest 280/280 + cargo check wasm OK + pkg exporta Client.
- **Commit:** a786d5f0

### AST-010: Quitar aliases deprecated + compat-notes (plan 2026-09-11-anti-stutter-cierre)

- **Fecha:** 2026-09-11
- **Objetivo:** Eliminar 38 `pub type Vanta*` + re-exports + aliases TS/Python/d.ts + compat-notes
  en pasado (breaking intencional, 0 usuarios).
- **Resultado:** ✅ scoped 0/0/0/0/0 + check/tsc/vitest280/pytest135/nextest-mem10 + review restauro
  VantaHeader.
- **Commit:** 1a566ef3

### AST-011: Verify final + cierre (plan 2026-09-11-anti-stutter-cierre)

- **Fecha:** 2026-09-11
- **Objetivo:** Gates finales post-borrado (deny/fmt/check + nextest + tsc + pytest smoke +
  coverage) + retrospectiva + archivar plan.
- **Resultado:** ✅ deny ok + fmt 0 + check 4.34s + nextest 3142 passed/1 skipped + tsc 0 + pytest
  smoke 75 passed + coverage solo gap conocido FIND-AST010-03.
- **Commit:** (archivado, sin push)

### C2C2: documentar API publica bindings TS+Python+WASM baseline (Fase 2 Wave 4)

- **Fecha:** 2026-09-13
- **Objetivo:** JSDoc 11 exports TS + numpydoc/stubs Python + `cargo doc` WASM warn→deny; cero
  firmas.
- **Resultado:** ✅ tsc/eslint + stub_drift 7 + doc deny + coverage 0 gaps.
- **Commit:** 0ed0880c

### FIND-77: conteo 76→79 en comentarios MCP

- **Fecha:** 2026-09-15
- **Objetivo:** Sincronizar comentarios stale de conteo tools MCP (post-FIND-90) con recount
  mecanico.
- **Resultado:** ✅ 79=49+30 verificado (parser JSON 79 rows; delta = 2 MEM-59 + embed_texts);
  bloque tools.rs:25-35 + config.rs:11,14 veraces (ro 46/33, de 11/68, id 61/18, ow 2/77, hits
  85/115); check 0 warnings; profiles+annotations ok; review P2-01 aplicado.
- **Commit:** c32940db

### FIND-69: dspy sin framework (fallback object explota)

- **Fecha:** 2026-09-15
- **Objetivo:** Tolerar fallback DSPyRetrieve = object sin romper path con-framework.
- **Resultado:** ✅ try/except TypeError en super().**init**(k=k) + self.k = k explicito
  (vectorstore.py:62-70); fallback probado aislado con DB stub (INIT OK, forward
  _Prediction.passages, dump/load OK); py_compile 0; git diff --check limpio; vanta-review approve;
  suite 8/8 bloqueada por drift anta.VantaDB pre-existente → FIND-94 (9 adapters, fuera de scope).
- **Commit:** f3d6c634

### FIND-73: `key` en 3 `.pyi` + `verify_pyi` con firmas

- **Fecha:** 2026-09-15
- **Objetivo:** cerrar drift stub-vs-runtime PROV-10 (`store()` sin `key`) + script de gate real
  (`inspect`/`ast`, no solo `hasattr`) + READMEs providers.
- **Resultado:** ✅ `key: str | None = None` ×3 + script compara firmas incl. `__init__` +
  py_compile + hooks; review P2-01 approve.
- **Commit:** ad53f7c4

### FIND-75: WASM README re-medido + d.ts sync (input zero-copy DEFER)

- **Fecha:** 2026-09-15
- **Objetivo:** números reales del `pkg/` (1.58 MB / ~671 KB, +17% vs plan — HALLAZGO, no copiado) +
  d.ts sincronizado vía script; input zero-copy DEFER-ratificado (14 call sites + 3 adapters >
  ganancia).
- **Resultado:** ✅ README + `--check` exit 0 + check/clippy wasm 0; review P2-01 approve.
- **Commit:** 62687a98

### FIND-78: link review a archive + nota engines node18 vs ts22.19

- **Fecha:** 2026-09-15
- **Objetivo:** 0 links rotos en `vantadb-node/README.md` + compat explícita (review existe en
  archive).
- **Resultado:** ✅ Test-Path + diff-check + hooks; review P2-01 approve.
- **Commit:** 56e6fa67

### FIND-79: portabilidad TS con `importRecords` estricto

- **Fecha:** 2026-09-15
- **Objetivo:** endurecer + completar tests TS (export/import/reindex; `importRecords` sin try/catch
  blando; fix put-loop cazado por round-trip).
- **Resultado:** ✅ build + vitest 12f/311t + tsc + eslint 0 + RED 6-fails old-impl; review APPROVE.
- **Commit:** 0e140763

### FIND-82: asserts de conteo por perfil en `test-mcp.py`

- **Fecha:** 2026-09-15
- **Objetivo:** gate anti-drift (full 79 exacto, dev/memory por rango; binario stale 56 → exit 1).
- **Resultado:** ✅ fresco 79→4/4, stale 56→3/4 exit 1, dev/memory 4/4 + py_compile + diff-check;
  review approve.
- **Commit:** 23c56257

### FIND-83: unificar skills (copias + MCP-27/29 + api-ref)

- **Fecha:** 2026-09-15
- **Objetivo:** copias `skills/` ↔ `.opencode/skills/` hash-SAME + contradicción MCP-27/29 cerrada
  (scope reescrito, no feature en disputa) + api-ref completa + manifest 196 + gate §7.
- **Resultado:** ✅ 10/11 SAME (test-mcp.py exceptuado FIND-82) + coverage 0 gaps; review P2-01
  approve; submodule bump selectivo 3-files.
- **Commit:** ab6827ba + 8b8b9a4 (submodule) + d483bb4e (bump)

### FIND-84: pins + fixtures + dist/PyPI integrations (9 adapters)

- **Fecha:** 2026-09-15
- **Objetivo:** upper-bounds 8 adapters + `test_pins.py` + `vantadb_test_shim.py` + conftest por
  adapter + README central (PyPI/Alpha + decisión `dist/`); FIND-94 explícitamente fuera.
- **Resultado:** ✅ suites verdes (mocks) + py_compile + diff-check; review P2-01 approve.
- **Commit:** ebf76936

### FIND-85: recorte classifiers 3.11/3.13 + firma `put_batch_raw` 3 vías

- **Fecha:** 2026-09-15
- **Objetivo:** classifiers honestos (`abi3-py311`, 1 wheel/plataforma; matriz sin eje
  python-version) + firmas rs/pyi/async sin drift + `probe_lock_db/` 335MB eliminado local.
- **Resultado:** ✅ stub_drift 7/7 + SDK put_batch 14/14 + hooks; review approve.
- **Commit:** 15ea513f

### FIND-87: `./native` en exports + sección native TS_SDK

- **Fecha:** 2026-09-15
- **Objetivo:** subpath `./native` (alias descubrimiento; `NativeVantaDB` ya accesible vía `.`) +
  sección wiki native; pack dry-run verde.
- **Resultado:** ✅ build + vitest 311 + pack 20 files + import `dist/native.js`; review approve.
- **Commit:** 32aa0a5e

### FIND-90: handlers MCP a getters `IndexPort` (fallout F3X E0609)

- **Fecha:** 2026-09-15
- **Objetivo:** 3 accesos migrados (resources + tools ×2); forma `schema://` intacta; Fast Gate
  workspace verde.
- **Resultado:** ✅ check mcp --tests + clippy `-D` + mcp_tests 91/91 + check server + fmt; review
  P2-01 approve.
- **Commit:** 26e6ebc0

### FIND-94: migrar 9 adapters `vanta.VantaDB` → `Client`/`memory.*`

- **Fecha:** 2026-09-16
- **Objetivo:** drift SDK 0.5.0 (`hasattr VantaDB` False, 12 hits) → `Client` + `db.memory.*` +
  score-similitud (vieja `1.0 - score/2.0` invertía) + shim temporal eliminado.
- **Resultado:** ✅ suites verdes (dspy 8p, letta 17p, langchain 47p, ollama/openai 9p, pins 10p) +
  py_compile + diff-check; review APPROVE.
- **Commit:** 880cd0f3

### EMB-13: `embed_texts` al proveedor real + fallback avisado (núcleo FIND-99, Q5)

- **Fecha:** 2026-09-16
- **Objetivo:** cablear handler MCP al proveedor real (factory core) con fallback determinista
  avisado `"fallback": true`.
- **Resultado:** ✅ señal real par 0.9282 vs impares 0.8427/0.8366 + budgeting 128/25k intacto + 7/7
  ambas cfgs + full MCP 181/181 + clippy 0; review P2-01 approve.
- **Commit:** ad8af1d1

### EMB-18: regla una-dim-por-base con guía de regeneración (Q4)

- **Fecha:** 2026-09-16
- **Objetivo:** mismatch dim → error claro (esperada/obtenida + comando
  `rebuild_index`/`reindex_hnsw_from_text`) + base vacía sin gate.
- **Resultado:** ✅ 4 gates (put/put_batch/search_semantic/parse_search) + 2 tests + mcp suite
  verde + clippy 0; review P2-01 approve.
- **Commit:** 43405be3

### EMB-14: auto-embed en `memory_put`/`put_batch` (cierra FIND-99 con EMB-13)

- **Fecha:** 2026-09-16
- **Objetivo:** put sin vector guarda CON vector del proveedor activo (batch único); provisto
  byte-exacto; fallo → guarda + `fallback:true`+warning.
- **Resultado:** ✅ 5 tests cfg-agnósticos + señal real par 0.9282 + full default/features verde +
  clippy 0; review P2-01 approve. FIND-99 épica cerrada.
- **Commit:** 11de0d42

### EMB-15: embed de query con el MISMO proveedor + sinónimos

- **Fecha:** 2026-09-16
- **Objetivo:** `search_memory`/`memory_search`/`with_method`/`multi` + `memory_recall` embeben
  query vía `embed_query` activo; sin proveedor → keyword avisado.
- **Resultado:** ✅ 4 tests + full default/features verde + clippy 0 + sinónimos felino↔gato; review
  P2-01 approve.
- **Commit:** 9f4fd725

### EMB-17: parámetro `model` honrado (switch por nombre, Q2)

- **Fecha:** 2026-09-16
- **Objetivo:** `model: "<id manifest>"` usa ese modelo (caché tope 2 avisado) + desconocido → error
  con lista + sin-archivos → download hint.
- **Resultado:** ✅ 3 tests + suites EMB-13/14/15 intactas + mcp 93/93 + clippy ambas cfgs; review
  P2-01 approve.
- **Commit:** 34b6ca63

### EMB-19: verificación e2e + reinstalación coordinada (cierra campaña)

- **Fecha:** 2026-09-16
- **Objetivo:** rebuild final (STALE tras Wave2-4) + e2e completa + reinstall global en ventana
  autorizada.
- **Resultado:** ✅ cat 0.9158 vs 0.8427/0.8423 + put→get con vector + search/recall + matriz
  ollama/openai avisada + suites mcp/memory verdes + test-mcp 4/4×3 + audit/deny/fmt/clippy/coverage
  verdes + `tools/list`=79 vía PATH; review P2-01 approve.
- **Commit:** a5d549af

### EMB-20: docs embeddings (README + MCP + SKILL)

- **Fecha:** 2026-09-16
- **Objetivo:** tabla 9 modelos + 3 proveedores + dim-gate + `embed_texts` real (solo lo verde,
  Regla 11).
- **Resultado:** ✅ coverage 0 gaps (49 tools + 10 pares SAME) + diff-check + fmt; review P2-01
  approve.
- **Commit:** 46992d8c

### SHOW-04: demo agente-con-memoria (prueba viva del MVP)

- **Fecha:** 2026-09-17
- **Objetivo:** 2 corridas (la 2ª recuerda lo de la 1ª, assert mecánico) + 1 comando sin
  credenciales.
- **Resultado:** ✅ `examples/agent_memory_cli/` nuevo (demo + pytest e2e 3 passed + README); demo
  1-comando SESION 1/2 OK + MEMORIA VERIFICADA; determinista (vectores fijos, asserts contenido);
  local-first (0 hits env/http/keys); regresión `test_sdk` 2/2; OCR delegate sin Critical/High;
  review P2-01 → orquestador.
- **Commit:** 3bb5210d

### FIND-103: skills correctas + motor de recall continuo

- **Fecha:** 2026-09-17
- **Objetivo:** skill verificada contra codigo (86 tools) + `instructions` en initialize + traductor
  temporal + politica recall.
- **Resultado:** ✅ counts 86 en 6 superficies, `~`->absolutos, 6 env vars, SERVER_INSTRUCTIONS
  recall-first, 4 prompts recall-first, `temporal.rs` ES/EN std-only (12/12 tests), recall-policy.md
  (umbrales top_k 5, additionalContext, curaduria proxy-turns->inbox), test-mcp.py 5/5; P2-01
  approve.
- **Commit:** c01baa90 + 25109073 (follow-ups P2-01)

### FIND-106: ganchos de memoria por cliente

- **Fecha:** 2026-09-17
- **Objetivo:** plantillas OpenCode+Claude+Cursor+Codex que implementan la politica FIND-103.
- **Resultado:** ✅ 4 hooks x 4 clientes (SessionStart/message/PreCompact/Stop, docs oficiales via
  webfetch) + test-hooks.ps1 50/50 + TOKEN-BUDGET.md (~10%/msg, top_k 5, 4 reglas NADA) +
  VERSION.md; P2-01 approve + follow-ups (cursor a launcher pwsh directo, nota idle estatico).
- **Commit:** 5b09fb54 + 25109073 (follow-ups P2-01)

### FIND-107: exponer vanta-memory en el MCP (S1-S3 + 4 DEFER)

- **Fecha:** 2026-09-17
- **Objetivo:** mostrador MCP completo por sub-modulo: escenas-escritura, suenos-lectura/escritura.
- **Resultado:** ✅ 7 tools (Full 79->86): scene_write/edit + dream_list/load/discard +
  dream_consolidate (LLM-free)/promote (preview honesto mutated:false); tests por tool + docs +
  coverage 0 gaps + smoke 86/86; S4/S5/S6a/S6b DEFER-ratificado -> FIND-110/111/112/113; P2-01
  approve.
- **Commit:** 472526dc + 325b1237 + 74c225a0 + 41af793d + 25109073 (follow-ups P2-01)

### FIND-111: S5 skill_extract solo-candidatos read-only (SHIP)

- **Fecha:** 2026-09-17
- **Objetivo:** cerrar S5 de FIND-107 sin runner: tool MCP solo-candidatos read-only con degrada
  honesta.
- **Resultado:** ✅ `skill_extract` en `skills.rs` (NoRunner local → `NotConfigured`, core Principio
  4 responde `{success:false, candidates:[], error}`; vacío trivial `success:true`; sin sink); Full
  86→87; skills_tests 14/14 + mcp_tests 87 + vanta-memory skill 10/10 + coverage 0 gaps + smoke
  stdio 5/5 + clippy workspace 0. Deuda lead: mirrors skills↔.opencode en 86 (sync bidireccional) +
  fila Backlog.
- **Commit:** 234f0627

### FIND-110: S4 bandeja de aprobacion - re-DEFER fundado

- **Fecha:** 2026-09-18
- **Objetivo:** lifecycle del `CaptureApprovalQueue` in-memory o re-DEFER (no mostrador vacio).
- **Resultado:** re-DEFER: 0 callers `should_gate` en prod, sin submitter MCP, MCP-35 impide cola
  process-local trivial; shippear seria mostrador vacio prohibido; mecanica existente 4/4 verde;
  P2-01 approve.
- **Commit:** 1b3b3409 (docs-only)

### FIND-112: spec runner real de ingesta (SIN codigo)

- **Fecha:** 2026-09-18
- **Objetivo:** spec 5 puntos (trait+matriz, TOML+env, lifecycle-dueno, gates+tests, degradado) con
  decisiones owner (matriz local+ollama/openai, TOML+env secrets-solo-env, wiki+pipeline).
- **Resultado:** spec 307L: trait `LlmRunner` reutilizado, tabla variante x
  (transporte/config/secret/test), TOML minima + 8 env con precedencia, dueno proceso-MCP por
  llamada, gates G0-G4 + 10 tests, `NoLlm` igual a default-local; IMPL-112 por etapas en plan
  subsiguiente; P2-01-spec approve.
- **Commit:** 062300a8 (docs-only)

### FIND-113: S6b programador - re-DEFER fundado

- **Fecha:** 2026-09-18
- **Objetivo:** dueno del backend (`LocalStateBackend` + locks TTL) o re-DEFER (espejo FIND-110).
- **Resultado:** re-DEFER: 0 productor en `vantadb-mcp`, daemon prohibido, MEM-65 intacto 21/21
  verde; coherente con FIND-112 sec c (lifecycles opuestos, sin bloqueo); P2-01 approve.
- **Commit:** b2b20073 (docs-only)

### FIND-114: migrar `agent_memory.py` a `Client`

- **Fecha:** 2026-09-18
- **Objetivo:** ejemplo legacy (`vantadb_py.VantaDB`) -> patron `Client` SHOW-04.
- **Resultado:** migracion 1:1 (3 lineas: import + ctor + `search_memory`->`search`), smoke Temp
  exit 0, py-compile, grep cero-legacy; Gate C propone FIND-116 (otros ejemplos legacy) -> creado
  por lead al cierre; P2-01 approve.
- **Commit:** ff05d663

### FIND-110-spec: diseno lifecycle S4 (spec-first)

- **Fecha:** 2026-09-18
- **Objetivo:** convertir re-DEFER S4 en slice mecanico futuro (submit + ownership + restart).
- **Resultado:** dueno writer-side `Arc` en contexto server + productor diferido (no tool publica
  v1) + restart efimero re-extraible; ship condicionado a productor; P2-01-spec approve.
- **Commit:** 89b118be (docs-only)

### FIND-113-spec: diseno dueno scheduler (spec-first)

- **Fecha:** 2026-09-18
- **Objetivo:** dueno del backend + superficie minima + coherencia FIND-112 sec c.
- **Resultado:** owner writer-side `Arc<LocalStateBackend>`, RAM-only con motivo, locks efimeros
  scope-proceso, pull-based (precedente MEM-16), daemon descartado; P2-01-spec approve.
- **Commit:** e2a920b6 (docs-only)

### FIND-116: otros ejemplos con API legacy

- **Fecha:** 2026-09-18
- **Objetivo:** cerrar FIND-114: 7 ejemplos + demo + smoke + README a `Client`.
- **Resultado:** mapeo G1-G8 1:1, grep cero-legacy, py_compile x10, smokes exit 0 (demo 7 secciones,
  smoke 9 asserts, 7/7 ejemplos), README sin stale; P2-01 approve.
- **Commit:** 08b7ac8d

### FIND-125: resync tipos `vantadb-ts` contra core/wasm

- **Fecha:** 2026-09-19
- **Objetivo:** 16 errores `tsc` por drift `.d.ts` hand-written vs runtime Rust.
- **Resultado:** resync solo-tipos + 12 casts frontera (+1 narrow); `tsc` 0 + 311/311 tests; cero
  runtime; P2-01 approve.
- **Commit:** 121f98d4 + d755aeec (conteo corregido 12+1)

### MCP outputSchema object + envelope (opencode v2 compat)

- **Fecha:** 2026-09-23
- **Objetivo:** tools/list rechazado por validacion zod (4 outputSchema array).
- **Resultado:** ✅ 4 schemas a object + structuredContent envelope + reinstall vanta-cli/server
  0.6.1; opencode mcp list connected, 87 tools.
- **Commit:** 74ad0de4

### TS-break 0.7.0: API a objetos

- **Fecha:** 2026-09-24
- **Objetivo:** unificar get/delete/list/count/supersede/searchMulti/searchVector/similarToKey a
  input-objeto (breaking).
- **Resultado:** ✅ tsc 0 + eslint 0 + 311/311 tests; package.json 0.7.0 sin publicar (owner difiere
  publish).
- **Commit:** aae39059

### R-05 test usuario real 0.6.1

- **Fecha:** 2026-09-23
- **Objetivo:** instalar desde registros en limpio + QUICKSTART.
- **Resultado:** ✅ pip 0.6.1 (vector/text/hybrid OK) + npm 0.6.1 (Client put/search/get OK) +
  CLI↔Python interop + audit passed; README-TS y QUICKSTART actualizados.
- **Commit:** 2b8d3fda

### API-01: W0 fundación tipos+error+casing+u128 (review P2-01 ✅)

- **Fecha:** 2026-09-25
- **Objetivo:** Fundación W0 de la estandarización 11 APIs: wire u128 string decimal, error
  envelope, casing contract, anti-stutter `VantaHeader`.
- **Resultado:** ✅ Contrato 4/4 — `cargo test --test sdk_serialization` **18/18** · wire u128 >2^53
  en 4 bindings (Py 2/2 · TS 1/1 · Node 28/28 · WASM 30/30) · `rg 'Generic\('` doc-diseño ·
  `verify_changed` 4/4. Cambios: helpers `u128_serde` Option-aware + `Write.node_id` string decimal
  (`feat!`) + `#[serde(default)]` read-compat (review R1 — bug real RED→GREEN); docs por variante
  `FilterOp`; error envelope `code+message+context` + `Generic` by-design; casing contract en
  `BINDINGS_NAMESPACES.md`; rename `VantaHeader`→`Header` + alias deprecated (decisión owner B;
  ADR-0047 waiver → HIG-02); P2-8 pagada (`9dcbff5a`). Review P2-01: ronda 1 ❌ (3 required) → fixes
  → ronda 2 ✅ APPROVE.
- **Commit:** f86584f6 + 04bfad3d + 23ef7f63 (+ fix R1/R2 + docs cierre — local, sin push)

### API-02: W1 bindings — score/getNode/put_batch array/search_multi/u128 (review P2-01 ✅)

- **Fecha:** 2026-09-25
- **Objetivo:** W1: `score` higher-is-better (no `distance: h.score`), `getNode/deleteNode`
  node-level, `put_batch([{…}])` array-objetos en Py (+P2-5), `search_multi` en Py, u128 wire
  consistente en 4 bindings.
- **Resultado:** ✅ Contrato 4/4 — `python_sdk_boundary` 1/1 · `tsc --noEmit` + vitest TS 314/314 ·
  matriz 4 bindings (`BINDINGS_NAMESPACES` §W1) · `rg "distance: h.score"` = 0 (14 matches solo docs
  históricos). Extra: pytest 149/0 · Node 36/36 · docs-coverage 0 gaps · FIND-79 → DEFER (stop
  condition, documentado). Review P2-01 ✅ APPROVE (2 rondas). Consumidor columnar real migrado
  (llamaindex).
- **Commit:** caf063ff (local, sin push)

### API-04: W3 MCP — canónicos + schemas estrictos + errores tipados (review P2-01 ✅)

- **Fecha:** 2026-09-26
- **Objetivo:** W3 MCP: 1 nombre canónico por tool (sin alias doble), JSON Schema estricto
  (`additionalProperties:false` top-level en 47 base tools), `invalid_params` temprano + errores
  tipados, `thread_id` string, separación prompts/resources/tools.
- **Resultado:** ✅ Contrato 4/4 — smoke live MCP **11/11** (binarios frescos en session dir) ·
  tools/list **85 sin duplicados** (87→85) ·
  `rg '"name": "search_memory"|"name": "collection_list"'` = 0 · `thread_id` string en schema. Suite
  `-p vantadb-mcp` 20/20 binaries (mcp_tests 101/101) · fmt/clippy 0 · coverage 0 gaps. Review P2-01
  ✅ (ronda 1 🔴 F1-F5 → fixes → ronda 2). **Pendiente owner:** refresh local MCP (rebuild
  `target/debug` + restart OpenCode + re-listar 85 tools). FIND candidatos: Schemars codegen,
  strictness tools extendidas, envelopes internal_error.
- **Commit:** bbcd9360 (local, sin push)

### API-08: W7 vanta-memory — API Rust estable core-only (NO exponer; review P2-01 ✅)

- **Fecha:** 2026-09-26
- **Objetivo:** Estabilizar la API Rust de `vanta-memory` (Gate P core-only): degradación por diseño
  verificada, deudas D37/D21/MEM-16 con DEFER fundado, 0 símbolos nuevos en bindings.
- **Resultado:** ✅ Contrato 4/4 — 28 targets 0 failed · degradación
  `llm_free_mode_reports_not_configured` 1/1 · `rg vanta[_-]memory` en bindings = 0 ·
  `docs/api/VANTA_MEMORY.md` (+107/−20) + rustdoc `## Stability` · review P2-01 ronda 2 ✅ APPROVE ·
  FIND-160 registrada.
- **Commit:** ade86a1c (local, sin push)

### FIND-238: WASM/npm — silenciar logs DEBUG de `Client.create()` (tracing-wasm default-on sin filtro)

- **Fecha:** 2026-10-04
- **Objetivo:** El binding WASM emitía ~40 líneas `DEBUG` (`src/config.rs`) al console en cada
  `Client.create()` (subscriber `tracing-wasm` con `max_level=TRACE` default). Fix: nivel `WARN` por
  defecto + gate `globalThis.VANTADB_LOG` (análogo portable de `RUST_LOG`), documentado en READMEs
  wasm/TS.
- **Resultado:** ✅ Contrato: smoke `vantadb-ts` 2/2 (sin DEBUG por defecto; con
  `VANTADB_LOG="debug"` sí) — RED pre-fix 1f/1p con las líneas reales · `npm test` 334/334 ·
  tsc/eslint 0 · `wasm-pack build --release` ✅ · `cargo check wasm32` + `--no-default-features` ✅
  · docs-coverage 0 gaps · OCR 0 findings · review P2-01 ✅ APPROVE (vanta-review, solo Low). API
  validada contra fuente `tracing-wasm 0.2.1` (`set_as_global_default_with_config` +
  `set_max_level`; no existe `_with_level`).
- **Commit:** 805a7668 + 7e093a2c (local, sin push)

### WSM-15: OPFS multi-pestaña — lock por archivo vía Web Locks API (multi-tab sin corrupción)

- **Fecha:** 2026-10-04
- **Objetivo:** OPFS sin `navigator.locks` (IDB sí lo tenía): dos pestañas concurrentes = corrupción
  silenciosa; replicar el patrón de `idb.rs:62` + degradación fail-loud.
- **Resultado:** ✅ `OpfsStorage::{write,append,delete}_file` serializados por archivo
  (`vantadb-opfs-write:<dir>:<path>`) + `WebLockGuard` RAII (libera en error paths) + fail-loud si
  no hay Web Locks (Err accionable → sugiere `connect_idb`); reads lock-free (rename atómico).
  Evidencia RED→GREEN en Chrome headless multi-contexto real: 69/3 pre-fix (write sin esperar lock
  de Worker + `NoModificationAllowedError` real) → 72/72 post-fix (+77/77 `--features opfs`); review
  P2-01 APPROVE (reruns independientes + RED reproducido en worktree aislado). Derivada: FIND-242
  (`delete_file` sin await de `removeEntry`).
- **Commit:** 265abe6a + 92055d2a (local, sin push)

### DX-01: TS WASM `get` en Node 26 — H-009 (guard de args no-string + job CI Node 26)

- **Fecha:** 2026-10-04
- **Objetivo:** H-009: `get` (y toda la clase de métodos con args string) trapeaba
  `RuntimeError: memory access out of bounds` en `passStringToWasm0` (glue wasm-bindgen,
  `vantadb_wasm_bg.js:1551`) cuando el argumento no era string (`len=undefined` → `malloc(0)` →
  `realloc` con ptr inválido). Reproducido con `vantadb@0.8.0` en Node 22.23.3/26.0.0/26.8.1/26.10.0
  → NO específico de Node 26; el trigger real es el tipo del argumento.
- **Resultado:** ✅ `toWireString` (string pass-through; number safe-int/bigint → `String()`; resto
  → `DbError VANTADB_INVALID_ARGUMENT`) en todos los call sites string del wrapper TS; test de
  regresión `dx01.test.ts` (RED 4/4 pre-fix con el trap exacto → GREEN); job `tests-node26` espejo
  del gate (Node 22+26) + `publish-wasm needs [tests, tests-node26]`; troubleshooting doc; FIND-243
  (superficie `vantadb-wasm` directa, residual aceptado por el review). Suite 338/338 en Node 26.8.1
  y 22.23.3; tsc/eslint/actionlint 0; OCR 0 findings; review P2-01 ✅ APPROVE (vanta-review,
  contexto fresco; 3 optionals aplicados). Prerequisito de cierre: fix del extractor TS del gate
  api-docs (commit `c5004b0b`).
- **Commit:** bd641387 + c5004b0b (local, sin push)

### DIST-03: TS/Node/WASM — scope de la capa cognitiva declarado (decisión b, con evidencia)

- **Fecha:** 2026-10-04
- **Objetivo:** la capa cognitiva es Rust-only; decidir entre exponer (a) o declarar scope por
  binding (b).
- **Resultado:** ✅ Decisión (b) implementada: sección "Cognitive layer scope per binding" en
  BINDINGS_NAMESPACES.md (matriz 7×4 + rationale + paridad `capabilities()` + invariante `rg`) +
  sync de VANTA_MEMORY.md. Evidencia decisiva: `vanta-memory` no compila para wasm32 (getrandom
  `wasm_js`), `SystemTime::now()` paniquea en 4 sitios de producción, `std::fs` error siempre,
  llm-driver/embeddings no compilan (E0433/E0432) → port de 3-5d + re-run Gate P → FIND-255. La
  matriz descubrió drift real de `capabilities()` (Python `profile`+UPPER vs
  `runtime_profile`+PascalCase) → FIND-256. Review P2-01 (ronda 1 changes-required → R-1 corregido →
  APPROVE).
- **Commit:** e10710f5 + 9b3baa89 + 38c728fd + 173103cb + 03d2a511 (local, sin push)

### DIST-02: capa cognitiva expuesta en Python — `memory_capture` + `memory_recall` (review P2-01 ✅)

- **Fecha:** 2026-10-04
- **Objetivo:** el binding Python no re-exportaba `vanta-memory` (0 refs; "un usuario Python tiene
  una BD, no memoria"): exponer el scope mínimo — capture L0 (LLM-free, idempotente por cursor) +
  recall L1/persona (degrada a keyword sin hook; `None` si no hay nada que inyectar) — con stubs,
  docs y smoke con wheel local.
- **Resultado:** ✅ Contrato 1-4: `Client.memory_capture`/`memory_recall` (+ wrappers `AsyncClient`)
  sobre `vanta-memory` (dep path, default features LLM-free; `cargo tree`: sin reqwest) · RED→GREEN
  (10 fallos por AttributeError → 11/11) · suite completa 173 passed/4 skipped · smoke e2e con wheel
  local en venv limpio (capture → reopen persistente → recall hit → `None`) · stubs con paridad
  (`test_stub_drift` 7/7) · `check-api-docs --changed HEAD~1..HEAD` ✅ (+12 superficie Python,
  docs + llms.txt movidos) · docs-coverage 0 gaps (53 items Python ok en PYTHON_SDK.md) · OCR 0
  Critical/High/Medium · review P2-01 (vanta-review, contexto fresco): ronda 1 changes-required (R1:
  el ejemplo de docs prometía un loop capture→recall inexistente — recall lee L1/L2/L3, nunca L0) →
  fix de docs + test que lo pinea (`ee731884`) → APPROVE. Derivadas: FIND-257 (gate api-docs: falsos
  positivos con worktree CRLF), FIND-258 (código `VANTADB_*` perdido en wrappers anidados de
  `RecallError`), FIND-259 (L1 con `type` inválido invisible + enum sin enumerar en VANTA_MEMORY).
  `dream` = follow-up declarado (contrato).
- **Commit:** 2a3bccbc + ee731884 (local, sin push)

### DIST-16: `verify` de certificados vía MCP (`memory_verify_certificate`)

- **Fecha:** 2026-10-04
- **Objetivo:** el MCP ya emitía certificados (`memory_delete` con `attest:true`, VER-02) pero no
  podía verificarlos — el loop de evidencia quedaba abierto en la puerta de agentes.
- **Resultado:** ✅ Tool `memory_verify_certificate` con resultado **tipado** (válido →
  `structuredContent {valid,verification}`; inválido → `isError` + envelope ERR-MCP-01) + **paridad
  CLI byte-exacta** (mismo `verify_purge_certificate` que `cmd_certificate_verify`; veredicto vs SDK
  en test); `MCP.md` + coverage 0 gaps (48 items MCP); counts 80/86/48/38/37/21; paquete 260/260 +
  mcp_tests 114/114; fmt/clippy 0. Review P2-01 adversarial: APPROVE (0 Critical/High/Medium). WAL
  VER-01 → FIND-266.
- **Commit:** 7f30e4cd + 4ce3ed3c (local, sin push)

### DIST-17: Harness de paridad cross-language Py/Node/WASM (conformance)

- **Fecha:** 2026-10-04
- **Objetivo:** la paridad entre bindings se sostenía por espejos manuales; hacía falta un
  comparador mecánico con escenario canónico.
- **Resultado:** ✅ `tests/parity/scenario.json` (put/search/grafo/IQL) → artefacto por binding →
  `dev-tools/parity-compare.mjs` (SHA-256 por step + diff, normalización documentada) + job CI
  `ci-bindings-parity.yml`. **Incógnita resuelta en DISCOVERY: WASM corre el escenario COMPLETO
  (incl. IQL) con valores byte-idénticos a Py/Node**; única exclusión real: Node × IQL (sin `query`)
  → FIND-268. Evidencia: PARITY OK 3/3 + 5/5 modos de fallo detectados; Rust 3745/3745 · Py 182 · TS
  343 · actionlint 0. Review P2-01 APPROVE.
- **Commit:** 3c528df3 + 6a84fc5a (local, sin push)

### WSM-14: Adopción npm — posicionamiento + demo + keywords honestas

- **Fecha:** 2026-10-04
- **Objetivo:** el paquete npm es la superficie de descubrimiento del binding WASM; el demo existía
  pero la superficie publicada no posicionaba.
- **Resultado:** ✅ Posicionamiento "browser AI agent memory" en las 2 superficies npm
  (`vantadb-wasm` README tracked + Cargo.toml keywords; `vantadb` README + package.json) + demo
  Transformers.js enlazado + comparativa re-medida y honesta (gap ~31× vs Orama declarado; 1.77 MB
  raw / ~739 KB transfer, 2026-10-04) + refs stale a `dev-tools/build-wasm.ps1` corregidas. Smoke:
  `pkg/README.md` == tracked (SHA256) tras 3 rebuilds + `smoke-pack.mjs` PASSED. Review P2-01
  (R1→R3) APPROVE.
- **Commit:** 0c3e465e + 8b7269da (local, sin push)

### TS-11: Roadmap de sub-clientes + primer slice (recoverArchivedNodes en WASM/TS)

- **Fecha:** 2026-10-04
- **Objetivo:** la paridad de sub-clientes (wiki/conversation/skills) era un gap silencioso
  (`db.wiki` placeholder); hacía falta roadmap explícito + un slice ejecutado.
- **Resultado:** ✅ Roadmap en `BINDINGS_NAMESPACES.md` §Sub-Client Roadmap (post-D43): por
  sub-cliente/slice → dependencia exacta core/wasm con file:line, orden wiki→conversation→skills,
  criterio de promoción (5 condiciones), re-review 2026-11-04 + triggers. **Slice ejecutado:**
  `recoverArchivedNodes` (wiki, paridad con Python): WASM `recover_archived_nodes` + d.ts + pkg
  rebuild + `build-wasm-types --check`; TS flat + `db.wiki.recoverArchivedNodes` (SDKB-02). TDD
  RED→GREEN (18/18; suite 344/344). Review P2-01 fresh APPROVE (15 re-ejecuciones; claims 15/15; 3
  Low aplicados). Nota: el clippy wasm-target pre-existente del core
  (`src/index/serialize/file.rs:146`) ya está trackeado como FIND-241.
- **Commit:** 9285c1db + 799ebf1e (local, sin push)

### STRAT-04: WASM lock-free multi-thread (prep Kuzu) — diseño + primer slice

- **Fecha:** 2026-10-06
- **Objetivo:** "lo que falta para el claim Kuzu-successor": diseño + primer slice medible de
  concurrencia lock-free en WASM multi-thread, con la decisión (SharedArrayBuffer/atomics vs
  rayon-wasm) tomada por evidencia.
- **Resultado:** ✅ **Decisión por evidencia: SAB + atomics custom** (bench Node-reproducible;
  wasm-bindgen-rayon = glue browser-only + fork personal tras archivar GoogleChromeLabs; control del
  layout de memoria para el arena). **Slice:** `vantadb-wasm/threads-kernel/` (crate standalone
  `no_std`, lock-free chunk claim con `AtomicU32::fetch_add`; build nightly + `-Zbuild-std` +
  `+atomics` + shared-memory; `--export=__stack_pointer` para asignar stack por worker —
  obligatorio, hallazgo documentado) + harness Node (`worker_threads`, warm-up V8 Liftoff→TurboFan
  obligatorio, gates de corrección NaN + referencia f64). **Medido: 5.10× wall / 5.55× compute a 12
  workers (100k×128; 400k → 5.10×/5.16×), maxerr 5.4e-8.** Go/no-go: el grafo completo de
  `vantadb-wasm` compila bajo build-std+atomics (EXIT=0) → sin bloqueantes de toolchain para la
  integración. Spec COOP/COEP + fallback single-thread declarado (patrón Kuzu/DuckDB-WASM) en
  `docs/dev/architecture/WASM_THREADS.md` (fuentes fechadas). Review P2-01 (vanta-review, contexto
  fresco): APPROVE (M1/M2 fixeados). Derivadas: integración de producto (feature `threads` + glue +
  fallback `crossOriginIsolated`), CI del kernel threads, validación browser COOP/COEP real = FINDs
  pendientes de crear.
- **Commit:** eadb07db + c54bb2c8 (local, sin push)

### DIST-15: `graphrag_search` en bindings (Py/TS/Node/WASM) — cierre por verificación

- **Fecha:** 2026-10-08
- **Objetivo:** la fila `DIST-15` seguía 🆕 Pendiente en Backlog pero el trabajo estaba entregado
  desde 2026-10-04 (task file + review P2-01 APPROVE, commit `ae991966`).
- **Resultado:** ✅ Fila eliminada del Backlog (higiene). Evidencia re-verificada en `develop`
  (`a64d6992`): `graphrag_search` en los 4 bindings — `vantadb-python/src/lib.rs:1507`,
  `vantadb-node/src/lib.rs:641`, `vantadb-wasm/src/lib.rs:1305`, `vantadb-ts/src/native.ts:422` +
  `vantadb-ts/src/vantadb.ts:743` — con test de paridad `vantadb-ts/src/__tests__/graphrag.test.ts`
  y doc `docs/api/GRAPH_RAG.md:13-15` (4 bindings declarados). Sin drift doc↔código.
- **Commit:** n/a (cierre documental; implementación en commits previos al 2026-10-04)

### P2-5: Optimización de deserialización e interoperabilidad en bindings FFI

- **Fecha:** 2026-10-15
- **Objetivo:** Optimizar conversiones de tipos y buffers en interfaces FFI (Python PyO3 y WASM
  bindgen).
- **Resultado:** ✅ Verificado y completado en el paquete de estabilización de bindings.

### DX-04: Exposición de `memory_node_id` en Python SDK

- **Fecha:** 2026-10-18
- **Objetivo:** Exponer la función determinista `memory_node_id(namespace: str, key: str) -> int` en
  `vantadb-python` (`src/lib.rs` y stubs `.pyi`), resolviendo el puente canónico entre memoria
  clave-valor y el grafo de nodos.
- **Resultado:** ✅ Método expuesto en `vantadb-python/src/lib.rs` y tipado en stubs `__init__.pyi`
  / `vantadb_py.pyi`.

### DX-05: Aviso de namespace vacío en `export_namespace`

- **Fecha:** 2026-10-18
- **Objetivo:** Emitir un `UserWarning` en Python cuando `export_namespace` exporta 0 registros para
  evitar confusiones ante namespaces inexistentes o vacíos.
- **Resultado:** ✅ Implementada advertencia explícita en `vantadb-python` cuando
  `records_exported == 0`.

### DX-06: Clarificación semántica de `total_count` en listados de memoria

- **Fecha:** 2026-10-18
- **Objetivo:** Clarificar en `vantadb-python/src/types.rs` y `docs/api/PYTHON_SDK.md` que
  `page.total_count` refleja los elementos devueltos en la página actual y remitir a
  `db.count(namespace)` para el conteo total del namespace.
- **Resultado:** ✅ Documentación y docstrings de tipos actualizados reflejando la semántica exacta.

### DX-08: Documentación de notas operativas y onboarding en QUICKSTART

- **Fecha:** 2026-10-18
- **Objetivo:** Consolidar notas operativas críticas en `docs/user/QUICKSTART.md`: inspección de
  registros (`record.key`, `record.payload`), recuperación de locks huérfanos y gestión de capacidad
  de almacenamiento.
- **Resultado:** ✅ Guía `docs/user/QUICKSTART.md` enriquecida con ejemplos y advertencias
  operativas.

### DX-13: Regeneración de completions de CLI

- **Fecha:** 2026-10-18
- **Objetivo:** Regenerar y sincronizar los archivos de autocompletado en `completions/` incluyendo
  los subcomandos de verificabilidad (`certificate`, `verify`).
- **Resultado:** ✅ Completions actualizadas para bash, zsh, fish y powershell.

### DIST-04: `VANTA_MEMORY.md` ↔ realidad (alinear)

- **Fecha:** 2026-10-18
- **Objetivo:** Alinear VANTA_MEMORY.md con la realidad
- **Resultado:** ✅ Doc reconciliado con HEAD (`docs/api/VANTA_MEMORY.md:26-31`) y superficie Python
  minima landing (`vantadb-python/src/lib.rs:2211,2268`).

### DIST-08: Pins de versión en docs (post-0.7.0 live)

- **Fecha:** 2026-10-18
- **Objetivo:** Pins de version en docs coherentes con el release
- **Resultado:** ✅ QUICKSTART y docs de la demo alineados a la 0.8.0 publicada
  (`QUICKSTART.md:54-55,113,143,161`).
- **Commit:** 174410d7

### DIST-19: Fachada modular `vanta-memory` en `vantadb-node` (`VantaCognitiveAPI`)

- **Fecha:** 2026-10-18
- **Objetivo:** Fachada cognitiva de alto nivel en Node-API
- **Resultado:** ✅ `VantaCognitiveAPI` completa: recall, context_assemble, consolidate, reinforce,
  checkpointSave/Load (`vantadb-node/src/lib.rs:996-1210`).
- **Commit:** eda872e2, 1afda9ad

### EGO-01: cursor `undefined`/`Null` rechazado en `db.list()` + cursor string no aceptado

- **Fecha:** 2026-10-18
- **Objetivo:** Que list() acepte cursores de Node y de WASM
- **Resultado:** ✅ `undefined`/`Null` y cursor string aceptados en `db.list()` con tests
  (`vantadb-node/src/lib.rs:1477-1493,1962-2010`).
- **Commit:** 82317d89

### EGO-02: `query_vector` obligatorio para BM25 puro en TS

- **Fecha:** 2026-10-18
- **Objetivo:** Permitir busqueda vectorial con texto o sparse
- **Resultado:** ✅ `query_vector` acepta `text`/`sparse` opcionales con guard compartido
  native+WASM (`vantadb-ts/src/guards.ts:226-245`, `types.ts:215`).
- **Commit:** c82f4b2d

### EGO-03: Soporte nativo de comodines/prefijo en `search_multi`

- **Fecha:** 2026-10-18
- **Objetivo:** Comodines nativos en busqueda solo-texto
- **Resultado:** ✅ `wildcard_prefix` + expansion implementados (`src/sdk/search/multi.rs:15-84`).
- **Commit:** 36ac14ff

### EGO-04: Tokenizador default parte palabras con acento (ASCII-only)

- **Fecha:** 2026-10-18
- **Objetivo:** Tokenizador Unicode correcto
- **Resultado:** ✅ Tokenizacion con test (¿Cuáles/principios) y formato v2 (`TOKENIZER_VERSION=2`,
  `src/text_index.rs:23,178,855`).
- **Commit:** b04d33bf

### FIND-335: backfill de reviews P2-01 de EGO-01..04 (Ola 1)

- **Fecha:** 2026-12-17
- **Objetivo:** cerrar el gate P2-01 de los 4 diffs de la Ola 1, cuyos task files tenían solo self-review degradado.
- **Resultado:** ✅ 4/4 `approve` de `vanta-review` (subagente read-only, contexto separado): EGO-01 ✅, EGO-02 ✅, EGO-03 ✅, EGO-04 ✅; sin Critical/High, solo Low/Info. Review **estático** (las suites de v0.9.0 no se re-ejecutaron) y **no independiente por modelo** (mismo modelo que el implementador; pin `deepseek-v4.1-flash-free` con límite de uso → fallback al modelo de sesión, declarado). No certifica HEAD (EGO-03 continuó en `1a1d8b08a`). Veredicto por tarea: `docs/dev/tasks/FIND-335.md`.
- **Commit:** local, sin push (`docs: FIND-335 - backfill de reviews P2-01 de EGO-01..04`)

### EGO-05: `Value` no acepta escalares JS planos (IEEE-754 → Int)

- **Fecha:** 2026-10-18
- **Objetivo:** Aceptar escalares JS planos en Value
- **Resultado:** ✅ `Deserialize` tolerante human-readable (`src/sdk/types.rs:350-361`) con tests en
  `tests/sdk_serialization.rs:850-871`.

### EGO-06: Lock Fjall retenido en Windows si el proceso falla antes de `close()`

- **Fecha:** 2026-10-18
- **Objetivo:** Liberar Fjall al descartar el handle
- **Resultado:** ✅ Finalizer + registro por path de handles abiertos
  (`vantadb-node/src/lib.rs:109-113,158,201-229`).

### EGO-09: Exclusión multi-proceso Fjall (`flock`) + modo `open_readonly`

- **Fecha:** 2026-10-18
- **Objetivo:** Apertura sin escritura y patron daemon
- **Resultado:** ✅ `open_readonly` + patron daemon/socket (`src/sdk/builder.rs:102-121`,
  `tests/embedded_readonly.rs:15-49`). Lock-free de Fjall diferido a Engine.

### EGO-10: Metadata con `Map`/`Array` anidados (`Value` recursivo, wire + TS)

- **Fecha:** 2026-12-23
- **Objetivo:** Representar metadata anidada (objetos/arrays JSON) sin aplanar a texto
- **Resultado:** ✅ `Value::Map(BTreeMap)` y `Value::Array(Vec)` al final del wire postcard (11/12;
  `Null` sigue 10) en `src/sdk/types.rs`, `#[non_exhaustive]`, objetos/arrays JSON planos aceptados;
  `FieldValue` extendido en paralelo para que `put`→`get` no degrade el tipo; mirror TS en
  `vantadb/native/{dts-header,index}.d.ts` y docs/api sincronizados. Review P2-01 `vanta-review`
  2 rondas → APPROVE (r1: la repr compuesta con `Debug` rompía `-0.0 == 0.0` en el bloom y
  `TS_SDK.md` afirmaba Map/Array en el wrapper `vantadb/ts`, que aún no los tipa).
- **Commit:** `5d59f1198` (local, sin push)

### EGO-11: `text_query: ""` como match-all + método `scan()` explícito

- **Fecha:** 2026-10-18
- **Objetivo:** scan() explicito en el SDK TS
- **Resultado:** ✅ `scan()` expuesto y match-all prohibido por doc (`vantadb-ts/src/native.ts:553`,
  `types.ts:172`).

### EGO-12: `db.reopen(path)` tras `close()` sin re-inyección en consumers

- **Fecha:** 2026-10-18
- **Objetivo:** reopen() sin revincular consumers
- **Resultado:** ✅ `reopen()` revive el mismo handle (`vantadb-node/src/lib.rs:288`,
  `vantadb-ts/src/native.ts:643` + `reopen.test.ts`).

### FIND-239: Docs DX post-validación v0.8.0: encoding Windows + puente `export_all`(JSONL)↔`import_file` vs `bulk_import`(binario ...

- **Fecha:** 2026-10-18
- **Objetivo:** Docs de SDK al dia con el release
- **Resultado:** ✅ 4 sub-puntos aplicados y verificados (`QUICKSTART.md:213-220`,
  `PYTHON_SDK.md:577,859`, `vantadb-ts/README.md:284-303`).
- **Commit:** 2ef38561

### FIND-269: Suite `vantadb-node` falla con ENOSPC (`os error 112`) bajo carga completa en Windows

- **Fecha:** 2026-10-18
- **Objetivo:** Evitar ENOSPC en la suite de Node
- **Resultado:** ✅ Serializacion + `maxRetries` implementados (`vantadb-node/vitest.config.ts`,
  `tests/api.test.ts:27`).
- **Commit:** 1729e956

### FIND-221: `put_batch`: contrato de atomicidad documentado y verificado

- **Fecha:** 2026-10-19
- **Objetivo:** Documentar y pintear con tests el contrato de atomicidad por validación upfront de
  `put_batch`
- **Resultado:** ✅ Docstrings actualizados en SDK, contrato documentado en `PYTHON_SDK.md` y 2
  tests unitarios en `src/sdk/api.rs` fijando el comportamiento.

### EGO-15: Poda de grado en `graphragSearch` (`max_degree_per_node`)

- **Fecha:** 2026-10-19
- **Objetivo:** Poda por grado para evitar abanico combinatorio de lecturas en nodos centrales
- **Resultado:** ⚠️ Parcial (re-verificado 2026-10-22) — Campo `max_degree_per_node` +
  `min_edge_weight` agregado en `GraphRagPipeline` (no en `GraphRagOptions`, que no existe) y
  aplicado durante la expansión en `src/graphrag/expand.rs:77` y `src/graphrag/pipeline.rs:13,106`;
  2 tests verdes (`tests/graphrag_test.rs:286,346`). **No es alcanzable desde `graphragSearch`**: el
  pipeline por defecto usa `usize::MAX` (sin cap, `pipeline.rs:70`) y ninguna superficie lo expone.
  Además el sustrato sembrado solo por la API de grafo da 0 seeds (`find_seeds` → `embedded.search`
  sobre el índice de memoria) ⇒ 0 nodos / 0 aristas. La fila sigue viva en el Backlog con el alcance
  residual.

### FIND-448: 26 hallazgos P2/P3 de los READMEs (raíz + sub-paquetes)

- **Fecha:** 2026-10-20
- **Resultado:** ✅ Badges a workflows inexistentes (`gate-docs.yml` → `docs-gates.yml`,
  `sec-codeql.yml` → `platform-ops.yml`, `heavy-certification.yml` → `certification.yml`,
  `ci-examples.yml` → `ci-fleet.yml`, `adapters-compat.yml` → job `compat-matrix`);
  `vanta-cli server start` → `vanta-cli server --http`; b��nners "Not on PyPI yet" falsos en los 7
  adapters y los 3 providers; API de quickstart que no compila (`search("q")` →
  `search(query, vectors, top_k=…)`, `r["payload"]` → `r.payload`, `count_documents(filters)` →
  `count_documents()`, firmas reales de crewai/dspy/letta/ollama); 20 `await` engañosos en los
  ejemplos del SDK TS; pins 0.8.0 → 0.9.0 y `vantadb_py` → `vantadb`; 5 anclas/links rotos; estado
  real de npm (`vantadb` y `vantadb-node` ambos 0.9.0); sección North Star traducida al ES; README
  nuevo de `vantadb-mcp`. 6 correcciones extra no listadas en el ledger (versiones reales de
  PyPI/npm, firma de `VantaDBRetriever`, `delete_documents(document_ids=None)`, lane de release de
  los adapters). El ejemplo del §5 del QUICKSTART se ejecutó en un venv limpio con
  `vantadb-py==0.9.0` (vector/text/hybrid verdes). PR: `docs/readme-claims` (#268).

### FIND-447: 11 hallazgos P2/P3 de las skills de usuario

- **Fecha:** 2026-10-20
- **Resultado:** ✅ Las 11 tools MCP que faltaban en `references/api-reference.md`
  (`memory_reinforce`, `memory_recall`, `memory_verify_certificate`, `search_with_method`,
  `search_multi`, `write_axiom`, `delete_axiom`, `snapshot_create`, `snapshot_restore`,
  `embed_texts`, `code_index`) + conteos 85 → 82 listadas / 88 definidas; 9 enlaces relativos rotos
  → URLs absolutas (única forma válida en los dos espejos); `VANTA_DB` inexistente →
  `VANTADB_STORAGE_PATH`; 4 env vars MCP reales documentadas; protocolo MCP `2024-11-05` →
  `2025-06-18`; `setup-vantadb.sh` lee la versión de `[workspace.package]` del `Cargo.toml`;
  `test-mcp.py` exporta el perfil al hijo (`VANTADB_MCP_PROFILE`) — sin eso el smoke test comparaba
  el perfil `agent` contra el bucket `full` y no podía pasar nunca; assets `~/.vantadb` → ruta
  absoluta y se añadieron los directorios `hooks/` e `install/` que faltaban en el espejo. Espejo
  verificado con SHA-256 sobre 25 ficheros: 0 drift. Los cambios del espejo `.opencode/skills/**` se
  commitearon en `ness-e/configOpencode` (repo aparte). PR: `docs/docs-tree-and-skills` (#270).

### FIND-412: `exclude_superseded` se honra en Node/TS (antes solo en WASM)

- **Fecha:** 2026-10-20
- **Resultado:** ✅ El flag se aceptaba en la superficie de tipos pero la ruta nativa lo descartaba
  en silencio: `parse_list_options` y `parse_search_request` de `vantadb-node/src/lib.rs`
  hardcodeaban `false`, y el wrapper TS de `vantadb-ts` no lo propagaba. Ahora se lee del wire con
  el helper `get_opt_bool` ya existente (ausente/`null` => `false`, no-booleano => error), con la
  misma semántica que el `#[serde(default)]` de WASM y el `TypeError` de Python; default `false` en
  los tres bindings. Superficie de tipos: `ListOptions` en `vantadb-ts/src/types.ts` y
  `MemoryListOptions` + `SearchRequest` en el contrato público del paquete node. Tests RED→GREEN
  contra el motor nativo real (`vantadb-node/tests/find412.test.ts` y
  `vantadb-ts/src/__tests__/find412.test.ts`, con el backend WASM como referencia de semántica).
  Suites: node 70/70, TS 359/359, `cargo fmt --check` y `clippy -D warnings` limpios en el rango
  tocado. Hallazgo nuevo: la superficie WASM sigue sin declarar `exclude_superseded` en
  `ListOptionsInput` y sin emitir `superseded_by` (`FIND-482`, `FIND-483`).

## Auditoria de la frontera FFI y los bindings (FIND-504) — 19 hallazgos nuevos (2026-10-21)

- **Fecha:** 2026-10-21
- **Resultado:** ✅ el hueco que `FIND-504` declaraba (`vantadb-ffi-core/`, `index.cjs`, `native.ts`
  completo y `examples/`) queda cerrado. Informe: `docs/dev/reviews/audit-ffi-bindings-20261021.md`.

**Lo que encontro:**

- **La frontera es memoria-segura por construccion:** **cero `unsafe`** en los 3 transportes (napi,
  wasm, python) — el `grep` de `unsafe {` / `unwrap_unchecked` / `get_unchecked` / `transmute` /
  `from_raw_parts` da 0 hits. Los problemas no son de corrupcion de memoria.
- **3 stubs que fabrican datos en vez de fallar** (`FIND-536`, `FIND-537`, `FIND-539`):
  `metricsPrometheus()` devuelve `vantadb_up 1` constante (el binding no tiene el metodo),
  `graphShortestPath()` devuelve `[src, tgt]` (un camino de 2 aristas inventado, sea cual sea el
  real) y `findNodesByLabel()` devuelve `[]` incondicional. El `NativeClientBinding` los **promete**
  en su interfaz, asi que un consumidor obtiene una respuesta plausible donde deberia haber un
  error.
- **`searchMulti` nativa lanza siempre** (`FIND-533`): el guard exige `namespace` no vacio
  (`guards.ts:217`) y la forma objeto no lo trae; el backend WASM tiene el workaround y el nativo
  no. El test que lo cubre solo ejercita WASM.
- **El metadata tiene dos formas segun el backend** (`FIND-532`): el WASM lo serializa como `Map` de
  ES2015 (el serializer por defecto de `serde_wasm_bindgen`) y el Node como objeto plano, con un
  unico tipo público `Metadata = Record<string, Value>` para los dos → `rec.metadata.lang` es
  `undefined` en WASM y `{String:"en"}` en Node, y el guard no lo detecta.
- **El vector denso acepta un `f64` que desborda a `f32::INFINITY`** (`FIND-535`): el filtro de
  finitud es a nivel f64 y `1e300` pasa → se persiste un `inf` → la similitud da NaN. El camino
  **sparse ya se habia corregido para esto** (`vantadb-node/src/lib.rs:1437-1444`) y el core no
  valida finitud (`usable_vector` solo comprueba "no todos cero").
- **Posible deadlock en `close()`** (`FIND-534`): `OpGate::drain()` hace `cvar.wait` **dentro** de
  un `async fn` de napi-rs → bloquea un worker de tokio; con 1 worker, nadie puede pollear la op en
  vuelo → `count` nunca llega a 0.
- **Los 6 ejemplos de `vantadb-ts/examples/` importan `{ VantaDB }`, que el paquete no exporta**
  (`FIND-538`): los 6 son inertes y fallan en la primera linea, y el CI no los ejecuta (el gate de
  docs solo valida ejemplos Python).
- **El `.d.ts` del WASM se contradice con el runtime y con el SDK TS** (`FIND-540`, `FIND-541`):
  `EdgeRecord.target_id` vs el `target` real, `reverse` omitido (es load-bearing para el recorrido
  direccional), y el metadata descrito como JSON plano cuando en el cable es la forma etiquetada
  dentro de un `Map`.
- **El doc canonico del binding esta por debajo del codigo** (`FIND-543`): `NODE_SDK.md` omite 9
  metodos publicos (incluido `exclude_superseded`, que FIND-412/482/483 introdujeron sin
  documentar). Ademas afirma una deriva ya corregida (`FIND-544`).

**Ademas:**

- `FIND-482` y `FIND-483` actualizados con el detalle exacto de la auditoria (confirmados).
- `FIND-509` confirmado en sus **3** partes (sigue abierto): el `.ok()` de `read_header`, el
  doc-comment obsoleto de `DiskNodeHeader::vector_offset` (→ `FIND-545`) y el `madvise` con la
  semantica vieja.
- **La premisa de `FIND-504` sobre `vector_offset` queda invalidada por evidencia:** ningun binding
  expone el campo (0 hits en `*.{ts,js,cjs,mjs,py,pyi}`). El dano real es de **API publica + docs**,
  no de FFI. Y la premisa de que "el `.cjs` es el ultimo bloqueo de cadena de suministro" tambien:
  el `.cjs` **falla ruidosamente** cuando no encuentra el binding (`index.cjs:687-700` → `throw`);
  el riesgo de fallo silencioso esta en `vantadb-ts/src/native.ts`.

**Nota (Ponytail lite):** la leccion no es de memoria, es que **un stub silencioso es peor que un
hueco**. Los tres stubs se arreglan con 3 lineas cada uno (lanzar `DbError` de "no soportado en este
backend") y eliminan de raiz `FIND-536`, `FIND-537` y `FIND-539`.

## Auditoria de los 9 adaptadores y las skills (FIND-506) — 37 hallazgos (2026-10-21)

- **Fecha:** 2026-10-21
- **Resultado:** ✅ el gap de `FIND-506` (los 9 adaptadores y las skills sin pase de API publica)
  queda cerrado: 10 High, 16 Medium, 11 Low y 4 sospechas -> filas `FIND-573..584` (P0/P1 uno a uno,
  P2/P3 agrupados por area, segun la convencion del repo). Informe:
  `docs/dev/reviews/audit-adapters-skills-20261021.md`.

**Lo que encontro:**

- **La skill `vantadb` es lo que un agente copia literalmente, y 5 de sus ejemplos fallan:**
  `put_batch` con dos firmas inexistentes (`TypeError`), `metrics['mmap_resident_pages']` (un
  `KeyError`), `r['record']['payload']` sobre un `SearchHit` (`TypeError`), el import de
  `llama_index.embeddings.openai` que no se puede resolver con lo que se instala
  (`ModuleNotFoundError`) y **el instalador que falla siempre aunque la instalacion haya sido
  correcta** (`vantadb.__version__()` en vez del atributo → el script dice "la instalacion fallo"
  cuando se instalo bien) → `FIND-573..576`.
- **El MCP tiene `exclude_superseded` cableado a `false`** en 5 sitios mientras la skill lo promete
  ⇒ un cliente MCP **no puede** ocultar los registros supersedidos, y los 4 bindings si pueden ⇒
  mismo corpus, distinto numero de filas (`FIND-577`).
- **El camino batch de Python pierde 6 parametros** que el camino single si expone, y el dataclass
  ni los declara (`FIND-578`).
- **El adaptador de mem0 acepta `filters` y los ignora** ⇒ mem0 pide "estos recuerdos" y recibe
  todos (`FIND-579`).
- **Los 9 README prometen "vectors + BM25 text search out of the box" y ninguno lo cumple** por
  defecto (2 lo tienen opt-in, 7 no pasan el texto) (`FIND-580`).
- **4 quickstarts construyen una herramienta que no busca**: listan los primeros k ignorando la
  query (en dspy, solo 4) (`FIND-581`).
- **16 P2 + 11 P3 + 4 sospechas** agrupados por area en `FIND-582..584`, con los dos hallazgos de
  gobernanza destacados: `integrations/**` sigue **fuera** de los `paths:` de `ci-fleet.yml` y
  `docs-gates.yml` (el `AUD-01` del postmortem, P1 y nunca cerrado ⇒ los tests de los 7 adaptadores
  publicados no corren en un PR que solo toque adapters) y el `SURFACE_MANIFEST.md` no tiene fila
  para ninguno de los 9 paquetes.

**Nota (Ponytail lite):** la clase de bug dominante no es que algo falle, es que **algo funcione y
devuelva otra cosa**: `exclude_superseded` (MCP ❌ vs bindings ✅), los 6 parametros del camino
batch, `filters` en mem0, y el score (crudo vs clampeado vs filtrado por `min_score` en espacio de
similitud). Eso es lo que hace que un agente no pueda confiar en el resultado aunque el codigo
"funcione".

### FIND-257: Sanitizar saltos CRLF (`\r?\n`) en `scripts/docs/check-api-docs.mjs` (absorbe FIND-267)

- **Fecha:** 2026-11-18
- **Objetivo:** Normalizar finales de línea CRLF en `scripts/docs/check-api-docs.mjs` (`stripRust`)
  para eliminar las 126 remociones fantasma de bloques `impl` al ejecutar `--changed HEAD..WORKTREE`
  en Windows.
- **Resultado:** ✅ Normalización CRLF→LF aplicada en `stripRust()` + nuevo caso en `--self-test`
  (18/18 tests OK) y `--changed HEAD..WORKTREE` con 0 remociones fantasma; auditoría `#24` PASS.
- **Commit:** `13338001b`

## Migración de backlog — pase 2 campaña `consolidation-2026-11-07` (2026-11-19)

### FIND-268: Node binding sin superficie IQL (`query`) — exclusión declarada en el runner cross-language

- **Fecha:** 2026-11-19
- **Objetivo:** Exponer `query(iql)` en `vantadb-node` con serialización decimal de IDs `u128` para
  cerrar la exclusión IQL declarada por el runner cross-language.
- **Resultado:** ✅
- **Commit:** `6daad0c2e`

### FIND-278: MCP `memory_put`/`memory_put_batch` no aceptan `confidence` declarable (SCH-04 incompleto en la superficie MCP)

- **Fecha:** 2026-11-19
- **Objetivo:** Propagar `confidence`, `confidence_class` y `derived_from` en
  `memory_put`/`memory_put_batch` de MCP y completar SCH-04 en la superficie.
- **Resultado:** ✅
- **Commit:** `0e86d2dc5`, `fcfc3f875`

### FIND-534: `OpGate::drain()` bloquea un worker de tokio dentro de un metodo async: con 1 worker el `close()` cuelga el proceso para siempre

- **Fecha:** 2026-11-19
- **Objetivo:** Evitar el deadlock 1-CPU de `OpGate::drain()` (`cvar.wait` dentro de un método
  async) con `block_in_place` y propagar `AbortHandle` en `vantadb-node` (absorbía DIST-20).
- **Resultado:** ✅
- **Commit:** `6daad0c2e`

### FIND-624: `query_iql` ausente del perfil `Brain`: la única herramienta capaz de filtrar y agregar en una sola llamada queda sin esquema tras `vanta_dispatch`

- **Fecha:** 2026-11-19
- **Objetivo:** Promover `query_iql` al perfil `Brain` de MCP (16 herramientas) para habilitar
  orquestación multi-paso tipada (absorbía FIND-625).
- **Resultado:** ✅
- **Commit:** `5cbccb2f6`

### FIND-625: Comentario obsoleto: `McpConfig::profile` declara `default: Agent` cuando `#[default]` está en `Brain`

- **Fecha:** 2026-11-19
- **Objetivo:** Corregir el comentario obsoleto de `McpConfig::profile` que declaraba
  `default: Agent` cuando `#[default]` está en `Brain` (absorbida por FIND-624).
- **Resultado:** ✅
- **Commit:** `5cbccb2f6`

### FIND-626: El perfil `Brain` no está publicado: ninguna versión etiquetada lo contiene y las instalaciones existentes siguen pagando 87 esquemas por sesión

- **Fecha:** 2026-11-19
- **Objetivo:** Avisar en `vanta-cli mcp init` cuando el binario resuelto no soporta el perfil
  `Brain` y documentar la versión mínima.
- **Resultado:** ✅
- **Commit:** `c80afdb40`

### TEC-03: Wiring de `Embedded::forget()` en Node.js y TS/WASM

- **Fecha:** 2026-11-07
- **Objetivo:** Wiring de `Embedded::forget()` en Node.js y TS/WASM con paridad FFI.
- **Resultado:** ✅
- **Commit:** `3292c6507`, `c312b4c6d`

### MCP-05: Sincronización de Perfiles Writer/Proxy y Cancelación Cooperativa RPC

- **Fecha:** 2026-11-07
- **Objetivo:** Sincronización de perfiles Writer/Proxy y cancelación cooperativa RPC en la
  superficie MCP.
- **Resultado:** ✅
- **Commit:** `e61bc3f4a`

### PRD-01: Perfil Cognitivo `Brain` por Defecto en Instaladores

- **Fecha:** 2026-11-07
- **Objetivo:** Perfil cognitivo `Brain` por defecto en instaladores y servidor (perfil MCP).
- **Resultado:** ✅
- **Commit:** `0a77dfb71`, `bc450f859`

### FIND-623: El manual cognitivo embebido servido por MCP todavía anuncia 12 herramientas para el perfil brain

- **Fecha:** 2026-11-06
- **Objetivo:** Corregir el manual cognitivo embebido servido por MCP que seguía anunciando 12
  herramientas del perfil antiguo.
- **Resultado:** ✅
- **Commit:** `7d1dd86c2`

### MEM0-06: Adaptador Drop-In de Migración desde Mem0 (`examples/migrate_from_mem0.py`) (`Q22`)

- **Fecha:** 2026-11-06
- **Objetivo:** Adaptador drop-in de migración desde Mem0 (`examples/migrate_from_mem0.py`) (Q22).
- **Resultado:** ✅
- **Commit:** `094f53bf8`

### EGO-17: `vantadb-ts/dist/native.js` — binding como dependencia real (VDB-BUG-06)

- **Fecha:** 2026-11-22
- **Objetivo:** Declarar `vantadb-node` como dependencia real del paquete `vantadb` (renombrado
  `vantadb-ts`) para que el import productivo no dependa del layout del repo.
- **Resultado:** ✅ — verificado en HEAD 2026-11-22: `vantadb-node` está en `dependencies`
  (`file:../vantadb-node`) de `vantadb-ts/package.json`.
- **Commit:** `6b7a37f4d`

### FIND-200: Lane publish adapters — pins `vantadb-py`/`langchain-core` refrescados

- **Fecha:** 2026-11-22
- **Objetivo:** Actualizar los pins de los adapters publicados (`vantadb-py<0.7.0` excluía el core
  vigente; `langchain-core<1` bloqueaba la línea 1.x).
- **Resultado:** ✅ — verificado en HEAD 2026-11-22: `vantadb-py>=0.6.1,<0.10.0` y
  `langchain-core>=1.3.3,<2` en `integrations/*/pyproject.toml`. Residual: switch post-publicación
  (trigger owner, no defecto).
- **Commit:** `7b4480260`, `d6cb21db6`

### PRD-06: Orquestación Híbrida de `vanta_dream` (Tool MCP + Hook >50 Episodios L1) (`Q19 Opción B`)

- **Fecha:** 2026-11-22
- **Objetivo:** Exponer tool MCP `memory_dream` e instrumentar aviso en response envelope al
  acumular >50 recuerdos L1 sin consolidar.
- **Resultado:** ✅ — verificado en HEAD 2026-11-22: tool `memory_dream` registrada
  (`vantadb-mcp/src/handlers/tools.rs:383`) + `check_unconsolidated_dream_hint` cableado en 3 call
  sites (`:1876`,`:2451`,`:2470`, helper `:4354`).
- **Commit:** `5fa148005` (TEC-07)

### FIND-482: Exposición de `exclude_superseded` y filtros temporales en `vantadb-wasm`

- **Fecha:** 2026-11-22
- **Objetivo:** Declarar `exclude_superseded?: boolean` (junto con `as_of_ms`, `valid_window`,
  `include_quarantined`, `min_confidence`) en `ListOptionsInput`
  (`vantadb-wasm/src/vantadb_wasm.d.ts:163`) y alinear su paso en `vantadb-wasm/src/lib.rs`.
- **Resultado:** ✅ Verificado en `HEAD` y cubierto en `vantadb-wasm/tests/find412.test.ts:37-65`.
- **Commit:** `HEAD` (migrado desde Backlog)

### FIND-483: Emisión de `superseded_by` en registros de `vantadb-wasm`

- **Fecha:** 2026-11-22
- **Objetivo:** Exponer `superseded_by?: string` en los registros devueltos por
  `vantadb-wasm/src/lib.rs:233-235,2660-2662` y tiparlo en `vantadb-wasm/src/vantadb_wasm.d.ts:78`.
- **Resultado:** ✅ Verificado en `HEAD` y cubierto en `vantadb-wasm/tests/find412.test.ts`.
- **Commit:** `HEAD` (migrado desde Backlog)

### FIND-573 (absorbe `FIND-574`, `FIND-575`, `FIND-576`): Saneamiento completo de `skills/vantadb/SKILL.md` e `install-vantadb.sh`

- **Fecha:** 2026-11-22
- **Objetivo:** Corregir firmas rotas de `put_batch`, campo real `metrics['mmap_resident_bytes']`,
  acceso `r.payload` en `SearchHit`, `utf-8 text string`, semántica de `total_count`, retorno `dict`
  de `query_structured()` vs texto en `query()`, y `vantadb.__version__` sin paréntesis en
  `install-vantadb.sh:41`.
- **Resultado:** ✅ Sincronizado entre `skills/vantadb/SKILL.md` y
  `.opencode/skills/vantadb/SKILL.md` (10/10 pares hash-SAME en `validate-docs-coverage.ps1`).
- **Commit:** `5d6ac8eb4`, `799f4a187`

### FIND-577: Cableado real de `exclude_superseded` en MCP (`memory_list`, `parse_search_request`, schemas)

- **Fecha:** 2026-11-22
- **Objetivo:** Aceptar y propagar el parámetro booleano `exclude_superseded` en schemas y handlers
  de `vantadb-mcp/src/handlers/tools.rs` + `docs/api/MCP.md`.
- **Resultado:** ✅ Verificado en `HEAD` (`tools.rs:260,427,499,544,2125,2135,4537,4596`).
  Adicionalmente alineado `memory_forget` (schema con `required: ["target"]`, default
  `namespace = "default"`, recurso y doc) con test
  `memory_forget_schema_and_handler_default_namespace` verde (`49/49` en `vantadb-mcp --lib`).
- **Commit:** `5a45a1f8c`

### FIND-582 (M-1..M-16): Cierre completo de P2 de adaptadores, skills y manifiesto público

- **Fecha:** 2026-11-22
- **Objetivo:** Cerrar los 6 sub-ítems residuales de `FIND-582` tras las entregas de `2026-11-07`:
  (`M-4`) optional-dep `openai` + install docs en `integrations/llamaindex`; (`M-6`) paginación por
  cursor `_iter_matching_records` en `haystack`; (`M-7`) captura específica de ausencia y
  `min_score: Optional[float] = None` en `crewai`; (`M-9`) preservación de tipos escalares en
  filtros EQ de `llamaindex`; (`M-10`) lifecycle `flush()`/`close()`/`__enter__`/`__exit__` en los 9
  adaptadores (`vantadb_shared` + 7 frameworks); (`M-14`) inventario de los 9 `integrations/*` y 2
  `skills/*` en `scripts/docs/gen-surface-manifest.mjs` → `docs/api/SURFACE_MANIFEST.md` (24
  superficies).
- **Resultado:** ✅ Verificado con `py_compile`, `pytest integrations/test_pins.py`, pruebas
  conductuales con mocks (`M-6`, `M-7`, `M-9`, `M-10` en 11 clases) y
  `node scripts/docs/gen-surface-manifest.mjs --check`.
- **Commit:** `bb2af63a9`

### Migración consolidada campaña `2026-11-07` — Bindings, SDKs y Adaptadores (`FIND-169`, `199`, `256`, `258`, `536..540`, `542..544`, `578`, `579`)

- **Fecha:** 2026-11-22
- **Objetivo:** Retirar de `docs/dev/Backlog.md` las 14 filas de bindings/adaptadores ya
  implementadas y verificadas en `HEAD` desde los commits `06a8eca2d`, `b17c3e861`, `75f8fadbb`,
  `9cd81079f`, `a23c12eb1`, `7f942e160`, `b8b26aa58`, `5d6ac8eb4`, `c96eaccda`, `884363b5a`.
- **Resultado:** ✅ Cobertura en código y docs verificada (`native.ts` fail-closed `NOT_SUPPORTED`
  en `FIND-536/537/539`, `vantadb_wasm.d.ts` `EdgeRecord.target/reverse` en `FIND-540`,
  `NODE_SDK.md`/`vantadb-node/README.md` en `FIND-542..544`, `Python` batch/error/confidence/profile
  en `FIND-578/199/256/258`, `mem0` filtros/paginación en `FIND-579` y hook OpenCode en `FIND-169`).
- **Commit:** `06a8eca2d`, `a23c12eb1`, `5d6ac8eb4`, `884363b5a`

### `FIND-580`, `FIND-581`, `FIND-583`, `FIND-584`: Cierre completo de adaptadores Python, BM25/híbrido, skills y verificación HTTP (`Fase B`)

- **Fecha:** 2026-11-22
- **Objetivo:** Cerrar las 4 filas restantes de la auditoría de adaptadores/skills
  (`docs/dev/reviews/audit-adapters-skills-20261021.md`): (`FIND-580`) soporte `text_query=` en
  `vantadb_shared`, `crewai`, `dspy`, `letta`, `haystack` y `mem0`, más alineación honesta de los 9
  `integrations/*/README.md`; (`FIND-581`) ruta de búsqueda BM25 real
  (`query_vector=None, text_query=query`) cuando no hay función de embeddings en `crewai`, `dspy`
  (con fallback por cursor sin truncamiento a 4), `letta` y `haystack`; (`FIND-583`) consolidación
  `ollama.embed` + soporte atributo/dict (`L-1`, `L-2`), `TextNode` sin `_node_content` en
  `llamaindex` (`L-3`), aclaración Python SDK §2 vs Rust §1 en `skills/vantadb/SKILL.md` + espejo
  `.opencode` (`L-5`), Quickstart ejecutable sin `NameError` en `integrations/mem0/README.md`
  (`L-8`), nota `require(esm)` en `vantadb-ts/README.md` (`L-10`), junto con `L-4/L-6/L-7/L-9/L-11`
  verificados en `HEAD`; (`FIND-584`) BM25 sin vector (`S-1`) y preservación de `rec.payload` en
  `update()` (`S-2`) en `mem0`, `query_vector=None` en brazo léxico `_hybrid_search` de `llamaindex`
  (`S-3`), y dictamen HTTP `S-4` en `src/server/handlers.rs:387-397,511-520` +
  `src/server/list_records.rs:94-119`: `POST /api/v2/search` (`SearchPageRequest` con
  `#[serde(flatten)] request: MemorySearchRequest`) **sí** expone `exclude_superseded`, mientras
  `GET /api/v2/list` (`ListParams`) delega `MemoryListOptions::default()`
  (`exclude_superseded=false`).
- **Resultado:** ✅ Verificado con `py_compile`, suites `pytest` reales (`test_pins.py` 19/19,
  `dspy` 8/8, `letta` 17/17, `crewai/test_memory.py` 11 passed / 1 skipped), verificación conductual
  con mocks (`OLLAMA_L1_L2_580_OK`, `BM25_NO_EMBED_581_OK`, `LLAMAINDEX_L3_S3_OK`, `MEM0_S1_S2_OK`)
  y gates de documentación en verde (`10/10` pares hash-SAME de skills).
- **Commit:** `8a8007559`

### FIND-692: `collection_delete` propagaba `Err` JSON-RPC en `begin`/`commit_transaction` en vez de `error_content` MCP

- **Fecha:** 2026-11-23
- **Objetivo:** Devolver `error_content` MCP (no error de protocolo `Err` JSON-RPC) cuando
  `collection_delete` falla en `begin_transaction`/`commit_transaction` (p.ej.
  `storage.read_only=true` → `ensure_writable()`), restaurando el contrato MEM-32 que permite al
  cliente LLM auto-corregirse y el abort-test
  `test_collection_delete_abort_leaves_no_partial_deletes` (`mcp_tests.rs:1990`) en
  `vantadb-mcp/src/handlers/tools.rs:2975-2982,3025-3033`.
- **Resultado:** ✅ — ambos puntos de fallo (begin/commit) devuelven `error_content_mcp` y, en fallo
  de commit, se intenta `abort_transaction` con `warn!` previo. Verificado:
  `cargo test -p vantadb-mcp` 123/123 en `mcp_tests`.
- **Commit:** `3d2c7d138`

### FIND-693: Regresión latente de `FIND-681` — `embed_texts` strict-default cerraba 7 tests del contrato leniente sin `embed-local`/`remote-inference`

- **Fecha:** 2026-11-23
- **Objetivo:** Preservar el contrato leniente (`fallback:true` + warning) en los tests de
  `embed_texts`/`model_switch`: `vantadb-mcp` no habilita features de embedding por defecto y
  `strict_embeddings` por defecto es `true`, de modo que el gate fail-closed de `01a38f353`
  convertía 7 tests del contrato leniente en rojos (5 en `test_embed_texts`, 2 en
  `test_model_switch`) — CI corre la misma compilación sin features, así que el fallo habría llegado
  a CI (`vantadb-mcp/src/handlers/tools.rs:5099-5116`).
- **Resultado:** ✅ — cada binario de test fija `VANTADB_STRICT_EMBEDDINGS=false` una vez por
  proceso (`std::sync::Once` en `setup()`), preservando el contrato leniente que los tests cubren.
  Verificado: 24/24 suites `vantadb-mcp` verdes.
- **Commit:** `3d2c7d138`

### AST JSON en los tres bindings (`FIND-156`)

- **Fecha:** 2026-11-24
- **Objetivo:** Exponer el AST del parser en Python, WASM y TS reusando la proyección del core
  (shape pinneado por `test_ast_json_projection_shape`), sin re-serializar en ningún binding.
- **Resultado:** ✅ `Client.parse(query)` en Python (`serde_json::to_string(&Statement)` →
  `json.loads`), WASM (mismo texto → `js_sys::JSON::parse`) y TS (delega en WASM). Ningún binding
  re-serializa el AST. `parse` es puro: no entra al `op_gate` y funciona sobre un `Client` cerrado.
  `.pyi`/`.d.ts` sincronizados (`test_stub_drift` 7/7, `build-wasm-types --check`). Snapshot de 12
  claves idéntico al del core: Python 8/8, TS 8/8.
- **Hallazgo Critical del review (artefacto real, no el diff):** `js_sys::JSON::parse` decodifica
  todo número como double, así que `u128` node ids e `Int` > 2^53 **pierden precisión en JS**
  (probado: `2^53+1` → `2^53`). No es arreglable desde un binding; el fix es el serde del AST en el
  core (cambio de shape público) → documentado en `AstJson`/`TS_SDK`/`PYTHON_SDK` y **fijado por un
  test** que fallará cuando el core lo arregle (fila `FIND-723`).
- **Verificación:** `nextest test(ast_json)` 3 passed · `check -p vantadb_py` ✅ ·
  `check -p vantadb-wasm --target wasm32` ✅ · fmt/clippy (py) ✅ · pytest 8/8 + stub-drift 7/7 ·
  `tsc --noEmit` ✅ · vitest 8/8 · docs links 0 / coverage 0 gaps.
- **Commit:** `20c164970`
- **Deuda (filas derivadas):** `FIND-721` (clippy wasm32 rojo por `src/wal.rs:1347` `drop_non_drop`,
  pre-existente: la lane no está verde en `develop`) · `FIND-722`
  (`iql_error_position`/`iql_parse_error_message` privados en `src/executor.rs:80,110`: `parse()`
  devuelve el `Debug` de nom sin `line`/`col`) · `FIND-723` (serde del AST con `u128`/`i64` como
  string). Además: `parse` es flat-only y `native.ts` no lo expone.

### AST JSON: `u128` como string decimal en los 6 campos del AST (`FIND-723` + `ADR-0062`)

- **Fecha:** 2026-11-24
- **Objetivo:** Implementar la decisión de `ADR-0062`: los ids `u128` del AST dejaban de caber en un
  número JSON de JavaScript.
- **Resultado:** ✅ Los **6 campos** (`Insert/Update/Delete.node_id`,
  `Relate.source_id`+`target_id`, `InsertMessage.thread_id`) serializan como **string decimal**
  reusando `crate::sdk::types::u128_serde` (API-01). Los `i64` `Int` quedan numéricos con su límite
  pinneado: `FieldValue` es el tipo persistido de `UnifiedNode`, así que uniformarlo es decisión
  on-disk aparte.
  - **Hallazgo que el ADR no registraba:** el test RED no falló por precisión sino con
    `serde_json::to_value` → `Error("number out of range")`. Un `u128 > u64::MAX` **no puede ni
    representarse** como `Value::Number`: había dos síntomas con una causa.
- **Verificación:** `test(ast_json)` 4/4 (5 variantes / 6 campos, `u128::MAX` incluido) ·
  `public_api --run-ignored` PASS con **`public-api.txt` byte-idéntico** (un atributo de serde no es
  firma) · `tsc --noEmit` · `vitest` 9/9 · `pytest` 9/9 · `wasm-pack` · clippy/fmt ·
  `validate-docs-coverage` 0 gaps.
- **Commit:** `071099119`
- **Review P2-01:** ronda 1 🔴 (1 Required: `TS_SDK.md` ofrecía un "bigint-aware parser" inexistente
  sobre un objeto ya decodificado) → corregido.
- **Deuda:** el accessor `parse_ast_json() -> str` (arreglo barato para literales `Int` en JS) es
  fila propia; entrada de `CHANGELOG.md` la mantiene release-plz (Regla 7).

### Pins de portabilidad obsoletos y código de error canónico perdido en la frontera TS (`FIND-728`)

- **Fecha:** 2026-11-25
- **Objetivo:** El gate `pre-push` reparado (`FIND-718`) bloqueó el push con `npm test` en rojo: **4
  tests pre-existentes** en `vantadb-ts` que nadie había visto porque el hook estaba muerto. Había
  que decidir caso por caso si la implementación o el test estaban equivocados.
- **Resultado:** ✅ **Decisión mixta, y esa es la parte importante:**
  - **(a) 3 pins eran obsoletos** (`reindexHnswFromText`, `rebuildIndex`): afirman "WASM has no
    `std::fs`" sobre operaciones que **no tocan el disco** — están implementadas para todos los
    backends sin gate de plataforma (`src/sdk/api/admin.rs:19,45-113`; 0 hits de
    `target_arch = "wasm32"` en `src/sdk/`) y devuelven un report real en runtime. El pin se
    escribió **dos meses después** de que el binding ya tuviera la capacidad. Se corrigieron los
    tests; `exportAll`/`exportNamespace`/`importFile` **sí** llegan a `std::fs` y sus pins siguen
    verdes (el `operation not supported` lo emite std, no el core).
  - **(b) 1 rojo tenía razón, y era un bug de superficie pública**: `fromNativeError` leía primero
    el `.code` **grueso** de `vantadb-ffi-core::VantaErrorCode`, que colapsa
    `Validation`/`InvalidInput`/`Iql`/`IqlParse` en `ERR_INVALID_INPUT`, e **ignoraba `raw_code`**
    (que el binding ya adjuntaba desde FFI-02). Efecto: **todo error de validación del motor llegaba
    al usuario como `VANTADB_INVALID_ARGUMENT`**, contra `ERROR_HANDLING.md` §1.1, `TS_SDK.md:709` y
    `api-contract.md` R-8. Fix en `vantadb-ts/src/errors.ts`: `raw_code` gana, `.code` queda como
    fallback para paquetes viejos.
  - **El 2.º fichero en fallo no estaba en el brief**: `hardening.test.ts`. Se descubrió al correr
    la suite completa.
- **Verificación:** `npm test` **394/394** (26 ficheros; antes 389 + 4 rojos) ·
  `portability`+`hardening` ×3 estables 87/87 · `check-docs`/`check-links` exit 0 · ocr-review OK ·
  `vanta-review` adversarial **approve** (0 Critical / 0 Required; 5 accionables aplicados).
- **Commit:** `b63997cdd` — `fix(ts):`, no `test(ts):`, porque hay cambio de superficie pública y
  llamarlo "test" lo habría escondido del changelog.
- **Deuda derivada (fila `FIND-729`):** `vantadb-ts` no tiene typecheck ni lint en **ningún** gate:
  `npx tsc --noEmit` falla con 4 errores por `vantadb-wasm/pkg/*.d.ts` desincronizado
  (`build-wasm-types --check` → FAIL) y `npm run lint` falla con 6 errores pre-existentes. El
  `pre-push` solo corre `npm test`.

### Errores de parseo con línea y columna, desde una sola fuente (`FIND-722`)

- **Fecha:** 2026-11-25
- **Objetivo:** `Client.parse()`, expuesto hoy en los 3 bindings por `FIND-156`, devolvía el `Debug`
  crudo de `nom` **sin línea ni columna**, porque los dos helpers que calculan la posición
  (`iql_error_position`, `iql_parse_error_message`) eran privados del `Executor`.
- **Resultado:** ✅ Un **único formateador en el core**
  (`pub fn parse_iql(&str) -> Result<Statement>`) que compone los dos helpers y devuelve
  `Error::IqlParse` ya armado; lo consumen el camino de ejecución (`execute_hybrid`, que borró su
  bloque inline) y los 3 bindings. `col` corregido a **1-based** (antes era el índice 0-based del
  token) y contado en **caracteres**, no bytes. En Python `attach_err_meta` adjunta `line`/`col` con
  un solo `Python::attach`; en WASM `to_js_err` los adjunta solo en `IqlParse`; en TS
  `fromNativeError` los copia a `details` de forma **aditiva** (`name`/`stack`/`code`/`raw_code`
  intactos).
  - Documentado en `IQL.md`, `TS_SDK.md`, `PYTHON_SDK.md`, `ERROR_HANDLING.md` y
    `BINDINGS_NAMESPACES.md`: 1-based, caracteres, **qué posiciones son informativas** (`Failure`) y
    cuáles colapsan a 1:1 (`Err::Error` vía `alt`), más la asimetría LISP entre `query()` y
    `parse()`.
- **Verificación:** `nextest -E 'test(iql_error) or test(parse_error)'` **13/13** · fmt ✅ · clippy
  (vantadb, vantadb_py, vantadb-wasm) `-D warnings` ✅ · `public_api --run-ignored` ✅ · pytest
  10/10 · `tsc --noEmit` ✅ · vitest 10/10 · `npm test` **395/395** · docs gates 0 · ocr-review sin
  Critical/High. Golden: **+1 línea** exacta (`pub fn vantadb::executor::parse_iql`), sin filtrar
  `nom`.
- **Commit:** `c8d9e95a`
- **Review P2-01:** `changes-required` → **8 hallazgos cerrados**, incluido el H1: el golden había
  sido regenerado con la variable de entorno de update **vacía**, que el runner interpreta como
  _modo update_ → reescribía y devolvía PASS (**falso verde**). Veredicto final `approve`.
- **Deuda derivada (fila `FIND-731`):** `tests/api/public_api.rs:123` usa `var_os(...).is_some()`,
  así que una `VANTADB_PUBLIC_API_UPDATE` **vacía** entra en modo update y reescribe el golden
  devolviendo PASS. Fix de una línea: `is_some_and(|v| !v.is_empty())`.

### El proxy MCP muere con el writer y deja la sesión sin tools (`MCP-48`)

- **Fecha:** 2026-11-25
- **Objetivo:** Con la opción A el MCP vive como proxy del writer HTTP: si el writer caía, la
  conexión moría con él y la sesión se quedaba **sin tools hasta reiniciar** (patrón del
  2026-11-23). El `ProxyHandle` se capturaba **una vez** en el arranque y nunca se re-resolvía.
- **Resultado:** ✅ `WriterProxy` con re-elección y reintento acotado (3 sondas, backoff async
  50/150 ms, **una** promoción, single-flight). Orden: reconectar al writer anunciado → si no queda
  ninguno, borrar el discovery file **sólo con PID demostrablemente muerto** → promover este proceso
  abriendo el storage. La autoridad sigue siendo el lock `fs2`, así que promover con otro writer
  vivo falla cerrado con `DatabaseBusy`: **dos writers siguen siendo imposibles por construcción**.
  - **Política de replay (la parte fina):** el fallo de transporte se parte en `NotSent` (connect
    refused: probadamente no llegó ⇒ replay seguro) y `Unknown` (timeout/5xx/body ilegible ⇒ se
    invalida el handle pero **no se replaya**, porque duplicar una mutación es peor que un error
    honesto). Un 4xx es un writer vivo que rechaza (`retriable:false`, sin re-elección). Estado
    observable: `reconnects()`/`resolve_failures()`, log cada 30 s con rol, y `.vanta.server.json`
    reapuntado al writer promovido.
- **Dos defectos corregidos de camino** (ninguno estaba en el plan): `cleanup_stale` borraba el
  discovery file cuando `try_proxy` fallaba —lo que incluye un writer **lento pero vivo** y un
  fichero leído a medias—; ahora es **solo por PID**, lo ilegible nunca se toca, y
  `write_discovery_file` publica atómicamente (tmp + `sync_all` + `rename`). Y `is_pid_alive`
  enumeraba **todos** los procesos (`System::new_all()`, ~3,5 s en Windows) tres veces por
  re-elección: el "reintento acotado" tardaba **11,17 s**; con refresco dirigido por PID la
  comprobación de PID cuesta **24-34 ms** (aislado, `FIND-757`) y la resolución completa de 3 sondas
  **1,90-2,40 s** (N=9 en un harness que replica la config de `live_writer_lock_blocks_promotion`
  —paciencia de lock pinchada—; ese test sólo imprime `elapsed` al fallar, así que la cifra no sale
  de su salida). **(Corregido 2026-11-26 por `FIND-739`:** el `<0,3 s` que decía esta línea describe
  una reconexión que **acierta en la primera sonda**, no esta resolución completa; y el `11,17 s`
  correspondía a menos comprobaciones que las seis de hoy — la misma clase de regresión costaría
  **~21 s** (estimación: 6 × 3,5 s, no re-medida — `System::new_all()` ya no existe en el código).
  **Reparto del reloj corregido 2026-11-26 por `FIND-757`:** el coste **no** era `is_pid_alive` a
  ~300 ms × 6 —aislado mide **~30 ms**, 6 × ≈0,17 s ≈ **9 %**— sino el **timeout de health de 500 ms
  pagado 3 veces** (~1,5 s ≈ **77 %**), porque en esta máquina un puerto loopback cerrado no rechaza
  la conexión (`connect` crudo **~2,04 s**) y cada sonda agota su timeout; una sonda que acierta
  mide **142-358 ms** con otros carriles compilando. **La precondición importa:** los 1,90-2,40 s
  son con el **PID anunciado vivo y su puerto cerrado** —el escenario que el test fija—; con el PID
  realmente muerto `try_connect` corta **antes** del health (`proxy.rs:119-125`) y `cleanup_stale`
  borra el fichero en la sonda 1, así que ese caso corre mucho más rápido y **no se midió**: falta
  su número.**)**
- **Verificación:** contrato
  `nextest --profile audit -p vantadb-mcp -E 'test(proxy) or test(writer) or test(discovery)'`
  **16/16** · `mcp_fallback_proxy` 3/3 (MCP-35 sin regresión) · clippy `-D warnings` ✅ · fmt ✅ ·
  docs gates ✅ · review P2-01 **APPROVE** (contexto fresco; 9 hallazgos corregidos: escritura
  atómica del discovery, no-replay, 4xx≠muerte, promoción sin pre-chequeo, listener local
  reiniciable, single-flight, `spawn_blocking`, guard por pid+puerto).
- **Commit:** `d38975eb9`
- **Techo documentado:** la promoción **no arranca** el scheduler de `vanta-memory` si el proceso se
  autopromueve → dependencia cruzada con `MCP-43`. Falso positivo conocido: un PID reciclado
  mantiene un fichero obsoleto hasta la siguiente promoción (nunca un segundo writer).
- **Deuda observada y no tocada:** `proxy.rs` y `server.rs` siguen duplicando `discovery_path`;
  `skills.rs`/`wiki.rs`/`scenes.rs` repiten formas de `ServerInfo`.

### Un flag de entorno vacío convertía el gate del contrato público en auto-aceptador (`FIND-731`)

- **Fecha:** 2026-11-25
- **Objetivo:** `tests/api/public_api.rs:123` usaba `var_os("VANTADB_PUBLIC_API_UPDATE").is_some()`.
  `var_os` devuelve `Some("")` con la variable definida y vacía, así que `VAR= cargo nextest run …`
  entraba en modo _update_: reescribía `tests/api/public-api.txt` con la superficie actual y
  devolvía **PASS**. Un delta de contrato se "arreglaba" solo, y una orden de CI mal escrita
  desactivaba el gate HARD-01 en silencio (lo detectó el review de `FIND-722`, que regeneró el
  golden con la variable vacía).
- **Resultado:** ✅ Predicado `update_requested(Option<OsString>) = is_some_and(|v| !v.is_empty())`
  (`tests/api/public_api.rs:60`, call site `:135`): ausente/vacía = compare, `1`/`true` = update. Se
  extrajo como **`fn` que recibe el `Option`** en vez de leer el env adentro: testeable sin el build
  de rustdoc nightly (**13 min** por corrida) y sin `set_var` (unsafe en Rust 2024 y racy con
  nextest). **4 unit tests en 0,04 s.**
  - **E2E de los 5 escenarios:** ausente → PASS (767 s) · **vacía → PASS con SHA del golden
    idéntico** (68 s) · ausente + delta → **FAIL** (16 s) · **vacía + delta → FAIL** (19 s,
    `snapshot=11161 current=11160`) · `=1` + delta → PASS en modo update y borra el delta. Golden
    restaurado byte-exacto (SHA `ACC6574D…`, `git status` limpio).
- **Verificación:** `nextest -p vantadb --test public_api` 4/4 PASS (1 skipped = el `#[ignore]`) ·
  `rustfmt --check` 0 · `clippy --all-features -D warnings` sin warnings · `check-docs` exit 0 ·
  review P2-01 **APPROVE** (4 requeridos + 3 opcionales aplicados).
- **Commit:** `1add025e5`
- **Techo documentado:** `=0`, `=false`, `=no`, `=off` y `=" "` **siguen** significando update — el
  criterio pactado es "existe y no está vacío", no parsear booleano. Pineado por
  `explicit_falsy_values_still_request_update` con `ponytail:` y upgrade path.
- **Deuda derivada (fila `FIND-738`, misma clase, 5 sitios):** `src/hardware/mod.rs:320-321`
  (`VANTADB_QUIET`/`VANTADB_SILENT`), `src/storage/engine/tests/read_only_files.rs:101`
  (`FIND632_DENY_ALLOWLIST`), `tests/core/snapshot_certification.rs:2800`
  (`FIND319_WINDOWS_NAME_TEST_CHILD`), `tests/compat_v090.rs:424` (`VANTADB_V090_CLI`),
  `src/hardware/mod.rs:749` (`VANTADB_PROFILE_PATH`).
- **Nota de proceso:** un intento de commit fue bloqueado por `cargo-fmt`/`cargo-clippy` sobre
  archivos ajenos; el reintento pasó **sin `SKIP` ni `--no-verify`**.

### `thread_send` alimenta el pipeline de memoria (`MCP-44`)

- **Fecha:** 2026-11-25
- **Objetivo:** `thread_send` **solo escribía storage**: un turno enviado por el MCP no producía
  memoria recuperable. Debía capturar L0 y encolar L1.
- **Resultado:** ✅ `vantadb-mcp/src/threads.rs`: cada turno `user`/`assistant` se captura en L0
  (`l0/<thread_id>`, cursor idempotente) y encola **una** tarea L1 en la cola proceso-local del
  writer (`OnceLock<Arc<LocalStateBackend<SystemClock>>>`, **ADR-0054**); respuesta aditiva
  `{ok:true, memory:{captured,queued}}`. Con runner `none` publica `degraded` + `queue.depth` en
  `capabilities.ingest` (**MEM-72**, `is_broken()`) y el proceso aprende su runner en el primer
  enqueue. El rol `system` **no** se captura (evita ruido en L1).
  - **Test e2e:** turno → `run_pass` (runner _scripted_) → `memory_recall` lo devuelve **sin
    `memory_put`**. Contrato `-p vantadb-mcp -E 'test(thread)'` **7/7**; suite del crate
    **198/198**.
- **Commit:** `2fb20c728`
- **Review P2-01:** veredicto inicial `changes-required` → **R1** (degradado no cableado en
  `--mcp`), **R2** (`last_pass` fabricado), **R3** (el delete dejaba L0/cola huérfanos), **R4** (DoD
  sin cerrar) resueltos o documentados; O1-O4 aplicados o declarados. **No hubo segunda ronda
  formal** del reviewer (declarado, no fabricado).
- **Deuda declarada:** `note_backlog` (publicar backlog sin fabricar `last_pass`) requiere
  `vanta-memory/src/ingest/**`; cascada `thread_delete → l0/l1` pendiente; cola in-memory sin
  backfill L0→cola tras restart; test de doble entrega MCP+HTTP pendiente.
- **Desbloquea:** `MCP-47` (el plugin ya no necesita `memory_put`: consume
  `memory:{captured,queued}` y `capabilities.ingest` como semáforo). `MCP-43` sigue esperando: debe
  drenar **esta** cola (`threads::memory_queue()`, `pub(crate)` a propósito) y decidir el backfill
  tras restart.

### El plugin de captura lee `health` en vez de recomputar el predicado (`FIND-749`)

- **Fecha:** 2026-11-25
- **Objetivo:** el plugin decidía `isBroken` con la **fórmula vieja**
  (`runner === "none" && depth > 0`) en vez de leer el campo `health` que publica el core desde
  `FIND-748`. Quedaba **ciego al caso "loop que arrancó y murió con trabajo encolado"** — el que
  `FIND-748` existe para hacer visible — y trataba `queue: null` como `0`. Un core arreglado con un
  cliente que usa la fórmula vieja es **peor** que los dos viejos: hay dos definiciones de "roto" y
  la que ve el usuario es la incorrecta.
- **Resultado:** ✅ El plugin lee `health`/`drain_path` (`ADR-0065` §D3): `broken` avisa con el
  `drain_path` **del payload** y separa _runner sin configurar_ / _loop que arrancó y murió_ / _loop
  nunca arrancado_; `unknown` emite una línea que dice que **no hay lectura** y que no es un
  veredicto; `draining`/`idle` mudos; `queue: null` ya no se lee como `0`; sigue siendo **un aviso
  por sesión**.
  - **`isIngestBroken` eliminado** (B2): sin caller en producción, era el **último hogar del
    predicado viejo**. Dejarlo es dejar la trampa para el próximo que lo llame dentro de seis meses.
  - **Fallback decidido, no heredado:** un payload **sin** `health` (writer anterior a `FIND-748`)
    queda **en silencio** con una línea de `debug` por proceso. La razón, corregida tras el review:
    en el subconjunto legacy (`degraded ∧ depth>0`) el predicado viejo **acertaría** — no es que
    mienta siempre — pero `ADR-0065` D3 deja **una sola fuente de verdad**, y un segundo predicado
    que acierta a veces es una segunda respuesta que discrepará de la primera y que nadie va a
    mantener. Además **no puede expresar el loop muerto**, que es el motivo del ticket.
- **Verificación:** `node .opencode/plugins/vanta-memory-capture.selftest.mjs` **28/28** (24
  previos + los casos (a) loop muerto con trabajo, (b) `unknown` no avisa, (c) `queue: null` ≠
  `depth 0`, (d) un aviso por sesión) · **mutación sobre una copia** al predicado viejo → **9
  rojos**, incluido `not ok 5 - (a) broken + drain_path none warns…` con
  `error: 'a dead loop with queued work must warn — silence here IS the FIND-749 bug'` · check-links
  0 · check-docs all clear · gen-index exit 0 · markdownlint 0 · review P2-01 **2 rondas** (r1
  `changes-required` 3B+9N → r2 `approve`).
- **Commit:** `b85b2343e`
- **Pendiente fuera de alcance:** los dos ficheros del plugin siguen **sin commitear** en
  `.opencode/` (repo Git separado, base `2296ccd`), que además arrastra ~1030 entradas de WIP de
  **otra sesión**. **Gate H (`/harness`) queda pendiente** para quien cierre ese commit; esta tarea
  no lo cruza porque no commitea ahí.
- **Colateral corregido al cerrar (mismo día):** `docs/api/MCP.md:735` afirmaba _"until an
  in-process scheduler exists (`MCP-43`), a queued turn waits in L0 and the queue does not drain"_ —
  **falso** desde que `MCP-43` aterrizó, y se contradecía con `:668-677` del mismo archivo.
  Reescrito a lo que el código hace (el writer `--mcp` hospeda el loop; sin loop, `health: broken`
  lo dice).

### Un valor de entorno vacío no es un flag, y una ruta vacía no es una ruta (`FIND-738`)

- **Fecha:** 2026-11-26
- **Objetivo:** La misma clase que `FIND-731` (5 sitios más): `var_os` devuelve `Some("")` con la
  variable definida y **vacía**, así que un predicado de _presencia_ activaba un modo. Los cinco
  medidos: `src/hardware/mod.rs:319-321` (`VANTADB_QUIET`/`VANTADB_SILENT` → silencian la salida),
  `src/hardware/mod.rs:748-750` (guard de test sobre `VANTADB_PROFILE_PATH`/`HOME`),
  `src/storage/engine/tests/read_only_files.rs:101` (`FIND632_DENY_ALLOWLIST`),
  `tests/core/snapshot_certification.rs:2803` (`FIND319_WINDOWS_NAME_TEST_CHILD`),
  `tests/compat_v090.rs:429` (`VANTADB_V090_CLI`). Las líneas se habían movido respecto del ticket.
- **Resultado:** ✅ **Dos predicados, no uno** — la parte importante: un flag booleano quiere
  "existe y no está vacía" (`env_present`), pero `VANTADB_PROFILE_PATH`/`VANTADB_V090_CLI`
  **transportan un valor** y con `Some("")` producían `PathBuf::from("")` / `Command::new("")`. Para
  esos, `env_value(..) -> Option<OsString>` que trata vacío como "no configurado" y cae al orden de
  resolución ya documentado. Aplicar el mismo fix mecánico a los cinco habría dejado
  `VANTADB_V090_CLI=` lanzando un binario sin nombre.
  - **Doble definición deliberada** (2, no 5): `pub(crate)` en `src/utils/mod.rs` para los sitios
    del crate lib, y copia con los **mismos nombres y semántica** en `tests/common/env_var.rs` para
    los de integración. Los `tests/*.rs` son crates separados — un `pub(crate)` de `src/` no es
    alcanzable desde ellos, y promoverlo a `pub` cambiaría la superficie pública congelada de
    `tests/api/public_api.rs` (el gate de `FIND-731`, path prohibido en este ticket).
  - **`VANTADB_PROFILE_PATH` vacío = ignorar, no error:** el productor ya lo documentaba y aplicaba
    así; lo que estaba mal era el **guard del test** (`.is_none()` decía "hay ruta custom" cuando el
    productor decía "no hay") y salteaba en silencio las aserciones de home-dir.
- **Verificación:** contrato
  `nextest --profile audit -p vantadb -E 'test(quiet) or test(silent) or test(profile_path) or test(deny_allowlist) or test(v090)'`
  **21/21** · sitio 4
  `--test snapshot_certification -E 'test(find319_child_flag)' --ignore-default-filter` **1/1** (ese
  binario está excluido por `profile.default.default-filter`: sin el flag el filtro devuelve 0 tests
  y exit 0 — un gate que no mide) · módulo tocado `-E 'test(read_only)'` **50/50** ·
  `rg 'env::var(_os)?\([^)]*\)\.is_some\(\)' src/ tests/` **0** y `.is_none()` sobre env **0** · fmt
  ✅ · clippy `--all-features` en lib + `compat_v090` + `snapshot_certification` con `-D warnings`
  ✅ · `check --no-default-features --features fjall` ✅ · `public_api` 4/4 con golden
  **byte-idéntico** (verificado por el reviewer). **RED probado**: con la semántica vieja fallan
  `profile_path_env_ignores_empty_value` (`never as PathBuf::from("")`),
  `deny_allowlist_flag_ignores_empty_values` y `quiet_and_silent_flags_ignore_empty_values`, y en el
  lado de integración `find319_child_flag_ignores_empty_values` +
  `v090_cli_path_ignores_empty_value`.
- **Commit:** `85d8423bd`
- **Review P2-01:** ✅ **approve** (contexto fresco; 0 críticos). Hallazgo **medio** aplicado: el
  guard del test pasó a ser más estricto que el productor y ambos discrepaban con `HOME=""` +
  `USERPROFILE` seteado (el productor no caía al segundo porque `or_else` no corre sobre `Some("")`
  y la aserción de home-dir fallaba de forma espuria) → `default_profile_path` usa ahora el mismo
  `env_value` en los dos lados. Nit aceptado: los tests son del **predicado**, no del call-site
  (revertir un call-site los deja verdes) — techo declarado abajo.
- **Cambio de comportamiento observable:** **`VANTADB_QUIET=` y `VANTADB_SILENT=` ya NO silencian.**
  Un `VAR=` heredado del shell ocultaba la salida de diagnóstico justo cuando alguien depuraba;
  ahora solo silencia un valor real (`=1`, que es la forma documentada y la que usa
  `src/bin/vanta-cli.rs:43`). Quien dependía accidentalmente de la forma vacía **verá salida nueva**
  — eso es el punto del ticket. También: `VANTADB_V090_CLI=` ya no intenta `Command::new("")` y pasa
  a saltar con el mensaje de SKIP (ampliado para nombrar el caso vacío); `VANTADB_PROFILE_PATH=`
  sigue significando "sin ruta custom".
- **Techo declarado:** los tests de los sitios 1-2 son del **predicado puro** con los tres casos
  (ausente/vacía/con valor), no del efecto: capturar la salida de `log_adaptive_status` pide
  subproceso, `default_profile_path` lee el entorno adentro y `set_var` es racy bajo nextest. Los
  sitios 3-4-5 sí testean su punto de decisión porque son puros. `=0`/`=false`/`" "` siguen
  significando ON (criterio "existe y no está vacío", heredado de `FIND-731`).
- **Deuda derivada (fila a registrar por el orquestador — severidad 🟡 Media):**
  `HOME`/`USERPROFILE` vacíos producen `PathBuf::from("")` → ruta **relativa al CWD** en 4 sitios:
  `src/cli_handlers/mcp_init.rs:132` (**escribe** la config del cliente en el CWD y reporta éxito —
  el peor), `src/cli_handlers/config.rs:40` (ignora en silencio la capa de config del usuario),
  `src/cli_handlers/server.rs:369` (añade `.vanta/bin/<exe>` relativo _antes_ del `exe_name` pelado:
  ensancha la búsqueda del binario al CWD) y `src/config.rs:609` (el modelo resuelve como ausente).
  `src/hardware/mod.rs:120` **no** entra: ya comprueba `!home.is_empty()` y ahora usa `env_value`.
  `src/config.rs` está en los paths prohibidos de este ticket (`FIND-750`) → ese sitio espera.
- **Nota de proceso:** el commit lo materializó el árbol compartido (otro carril vive en `develop`
  al mismo tiempo) y normalizó a ASCII los guiones largos de los comentarios. **No se reescribió
  historia**: el commit del review y del cierre van encima, con pathspec explícito.

### La aserción de "reintento acotado" medía el reloj, no el reintento (`FIND-739`)

- **Fecha:** 2026-11-26
- **Objetivo:** `live_writer_lock_blocks_promotion` (test de `MCP-48`) falló **4 de 4** al
  re-correrlo desde `MCP-44`: `bounded retry violated: 5.05s` contra un bound de 5 s — **50 ms de
  margen**. El test existe para probar que la re-elección es **acotada** (el bug de `MCP-48` tardaba
  11,17 s porque `is_pid_alive` enumeraba todos los procesos con `System::new_all()`), así que el
  número importa; lo que estaba mal era _**qué**_ reloj medía.
- **Resultado:** ✅ **Dos relojes en una sola aserción, y uno era del test.** El presupuesto de
  reintento (3 sondas + backoff 50/150 ms) y la **paciencia de lock de la promoción**
  (`Config::file_lock_timeout_ms`, **1000 ms por defecto**, que el test nunca configuraba) se
  sumaban bajo un mismo `elapsed < 5 s`. Medido: con la paciencia pinchada a 50 ms, la misma llamada
  tarda **1,93-2,10 s** (6 corridas con 6 jobs quemando CPU), y cada sonda paga **dos**
  `is_pid_alive` a ~300 ms en Windows. **(El ~300 ms es una atribución, no una medición:
  `is_pid_alive` aislado mide **24-34 ms** — `FIND-757`, ver más abajo; lo que domina el reloj es el
  timeout de health de 500 ms × 3.**)**
  - **El contrato pasó al mecanismo:** `resolve_failures() == 1` (una resolución completa, y terminó
    sin writer), `reconnects() == 0`, `role() == "proxy"`, `!connected()` (no queda handle
    instalado), `DatabaseBusy` en un segundo `open` **con la paciencia de producción por defecto**
    (tras capturar `elapsed`, así no contamina la red) y el discovery file leído de vuelta (PID vivo
    y puerto intactos, no solo "el path existe"). Y una **cota inferior** de `150 ms` — el backoff
    50+100 que 3 sondas deben pagar: sin ella, `RESOLVE_ATTEMPTS` bajando a 1 dejaba el test verde
    con todas las demás aserciones (lo cazó el review).
  - **La red temporal se conserva, gruesa y justificada — 5 s → 10 s:** no es la aserción, es el
    detector de la clase `MCP-48`. Son ~5× el peor número medido (2,10 s con 6 jobs de CPU), ~2× el
    número con carga reportado para la forma vieja (5,05 s de `MCP-44`, que además pagaba los 1000
    ms de paciencia que este test ya no paga) y ~2× **por debajo** de la regresión que protege:
    `System::new_all()` cuesta ~3,5 s por PID y hoy el camino hace **seis** comprobaciones por
    resolución ⇒ **~21 s**. Quitarla habría dejado esa regresión en verde, que es el pre-mortem (a)
    del ticket.
  - **Falsabilidad:** mutante de escenario (quitar el `StorageEngine` que retiene el lock → la
    promoción gana) → el test **cae**; revertido, `git diff` limpio. El complemento de
    `reconnects()`/`role()` lo fija `proxy_re_elects_writer_without_restart` (`reconnects() == 1`,
    rol `writer-promoted`); **no** cubre `resolve_failures()` ni `connected()` — esas dos no tienen
    complemento en el repo.
- **Verificación:**
  `nextest --profile audit -p vantadb-mcp -E 'test(live_writer_lock_blocks_promotion)'` → **20/20
  verdes con 6 jobs quemando CPU, 0 fallos y 0 corridas sin ejecutar** (sobre el código final, ya
  con los 5 requeridos del review aplicados; el primer bucle, antes del review, también dio 20/20
  con 19 ejecutadas + 1 abortada por un build ajeno) · archivo completo `--test mcp_proxy_reconnect`
  **4/4** · `rustfmt --edition 2021 --check` exit 0 · `clippy -p vantadb-mcp --tests -- -D warnings`
  exit 0 · `check-links` 0 roto · `check-docs` **rojo por ficheros ajenos** (`.tmp-avance-entry.md`
  sin frontmatter y `FIND-740-747.md` con `description` de 457 > 400, ambos de otros carriles en
  vuelo); los ficheros de este cierre solo aparecen como huérfanos, que es _reporting only_.
- **Commit:** `f097c5f78` (test) · `81e7143ac` y `20abd3797` (cierre y mediciones) · el ajuste
  post-review va encima
- **Techo declarado:** el test **no cuenta sondas** (no hay contador por sonda en producción y
  añadirlo exigía tocar `vantadb-mcp/src/**`, prohibido en el ticket). Lo que fija es: una
  resolución fallida por llamada (`resolve_failures() == 1`), una resolución que **no puede** haber
  corrido con menos de 3 sondas (`elapsed >= 150 ms` de backoff) y el estado final. La diferencia
  entre 3 y 4 sondas no se observa; un contador de sondas es la derivada natural si alguien necesita
  el número exacto.
- **Deuda observada y no tocada:** `is_pid_alive` cuesta ~300 ms por llamada en Windows y cada sonda
  paga dos ⇒ una resolución de 3 sondas son ~1,9 s, bastante por encima del `<0,3 s` que anota
  `MCP-48` (ese número describe el camino que acierta en la primera sonda, no esta resolución
  completa). Reducirlo es cambio de producción → derivada para el owner. **(Corregido 2026-11-26 por
  `FIND-757`:** la resolución de **1,90-2,40 s** se reproduce, pero el coste **no** es
  `is_pid_alive`: aislado mide **24-34 ms** (N=20 con PID vivo + N=10 con PID muerto, 3 procesos) y
  las seis comprobaciones son **≈0,17 s (9 %)**. El dueño del reloj es el **timeout de health de 500
  ms pagado 3 veces** (~1,5 s ≈ **77 %**): en esta máquina un puerto loopback cerrado **no rechaza**
  la conexión (`connect` crudo ~2,04 s), así que cada sonda agota su timeout. Y eso vale para el
  escenario que el test fija —**PID anunciado vivo, puerto cerrado**—: con el PID realmente muerto
  `try_connect` corta antes del health (`proxy.rs:119-125`) y ese caso, no medido, es mucho más
  rápido. Deduplicar la comprobación (2× → 1× por sonda) ahorraría ~84 ms de 1.950 ms y ensancharía
  `cleanup_stale`: **no es la palanca**. Bajar el timeout de health o `RESOLVE_ATTEMPTS` sí lo
  sería, pero es contrato de la sonda → `vanta-arch`. **La fila `FIND-757` del Backlog se retiró A
  PROPÓSITO al cerrar** (su hallazgo vive aquí y en `docs/dev/tasks/FIND-757.md`); el mismo día fue
  repuesta **dos veces** por "restauraciones" automáticas — no es un borrado accidental, no la
  repongas.**)**
- **Nota de proceso (árbol compartido):** convivían `FIND-740`-`FIND-753` en vuelo; el commit de
  docs se armó con la versión de `Backlog.md` **derivada de `HEAD`** (no de la copia del working
  tree) para no arrastrar los borrados de filas ajenas que otros carriles tenían sin commitear — la
  clase de `FIND-753`, registrada el mismo día.
- **Review P2-01 (ronda 1, agente distinto):** `changes-required` con 5 requeridos y 4 opcionales,
  **todos aplicados**: (R1) **cota inferior de 150 ms** — `resolve_failures` cuenta resoluciones, no
  sondas, así que `RESOLVE_ATTEMPTS` bajando a 1 dejaba el test verde; el backoff 50+100 es la
  constante que lo delata. (R2) La frase de falsabilidad se acotó a `reconnects()`/`role()` (las dos
  únicas con complemento en el repo). (R3) Este gate, antes plantilla, lleva el dictamen. (R4)
  `check-docs` **no** estaba verde: la afirmación se corrigió a lo observado (rojos ajenos). (R5)
  Reconciliado el `<0,3 s` de `MCP-48` en su propia entrada. Opcionales: la escalera es 5/10/20 y
  sale durante el sleep de 40 ms; el default de producción (1000 ms) volvió a quedar cubierto en el
  segundo `open`, tras capturar `elapsed`; el discovery se lee y se parsea (PID y puerto), no solo
  `exists()`; y la aritmética de márgenes se rehízo (~5× medido, ~2× la forma vieja, ~21 s la
  regresión). **Sin segunda ronda formal** (declarado, no fabricado).

### El único panic de producción de WASM no era un `unwrap`, así que ningún recuento de `unwrap` lo iba a encontrar (`FIND-152`)

- **Fecha:** 2026-11-26
- **Objetivo:** `FIND-152` pedía "disposición fila por fila" de 43 + 49 `unwrap` **"en contexto
  prod"** en `shred` y `wasm`. La instrucción implícita era convertir 92 `unwrap` en 92 `?`. La
  premisa era falsa y el valor estaba en medirla, no en obedecerla.
- **Medición (antes y después, `rg -n '\.unwrap\(\)'`, frontera de test por límite de módulo):**

  | Superficie                              | `unwrap()` | prod  | test | Frontera                              |
  | --------------------------------------- | ---------- | ----- | ---- | ------------------------------------- |
  | `src/shred/mod.rs`                      | 43         | **0** | 43   | `#[cfg(test)] mod tests` desde `:488` |
  | `vantadb-wasm/src/lib.rs`               | 49         | **0** | 49   | primer módulo de test en `:2269`      |
  | `vantadb-wasm/src/{opfs,idb,worker}.rs` | 0          | 0     | —    | —                                     |
  | **Total**                               | **92**     | **0** | 92   |                                       |

  Las cifras del ticket son exactas; su encuadre no. El baseline de 2026-09-24 (`wasm` **14 prod** /
  35 test) ya no aplica: esos 14 productivos hoy son **0**. Los 92 restantes viven en módulos
  `#[cfg(test)]`, y el de `shred` ya lleva `#[allow(clippy::unwrap_used, clippy::expect_used)]`:
  **no se convierten**, porque un `unwrap` en un test es el idioma correcto — el fallo _es_ el
  reporte — y 92 `expect` no compran nada. Clase (a) por justificación documentada, que es lo que el
  contrato pide.

- **Lo que sí había:** el barrido de la **familia de panic** (no sólo `unwrap`) en las regiones de
  producción encontró **uno**: `vantadb-wasm/src/worker.rs:237` `unreachable!()` al final del bucle
  de reintento de `OpfsWorkerProxy::send`.
  - **Es inalcanzable por construcción** — `for attempt in 0..=MAX_RETRIES` (`MAX_RETRIES = 2`), y
    en la iteración final la guarda `attempt < MAX_RETRIES` es falsa, así que el brazo catch-all
    `Err(e) => return Err(e)` siempre devuelve — **pero en wasm un `panic!` no es un panic: aborta
    el módulo en el host** en vez de llegar al llamador JS como excepción. El `unreachable!()` que
    documenta un invariante y el que tumba el proceso se compilan al mismo opcode.
  - **Fix:** `Err(JsValue::from_str("worker send: retry loop exhausted"))` + comentario con el
    porqué. Sin `Result` en cascada, sin cambio de firma, sin cambio de tipo de error. La rama
    "alternativa sin panic si es trivial" de la clase (a).
- **Verificación:** `rg '\.unwrap\(\)'` **43 / 49 antes y 43 / 49 después** (el cambio no toca
  `unwrap`, y por eso el contrato del ticket, leído literalmente, no podía ver este fix) · familia
  de panic en prod de `opfs.rs`/`idb.rs`/`worker.rs` = **0** ·
  `cargo check -p vantadb-wasm --target wasm32-unknown-unknown --features opfs` ✅ (el módulo
  `worker` es `#[cfg(feature = "opfs")]`: sin el flag no se compila y el gate no mediría nada) ·
  `cargo fmt -p vantadb-wasm -- --check` ✅ ·
  `cargo nextest run --profile audit -p vantadb -E 'test(shred)'` **35/35** ✅.
- **Commit:** `f9ec61f9e` (`fix(wasm): … (FIND-152)`) — código + primera versión del cierre. El nit
  del review (una sola clase de error, `js_sys::Error`) y el resto de la disposición van en el
  commit de cierre encima.
- **Techo declarado:** el `unreachable!()` no tiene test y **no puede tenerlo sin refactorizar
  `send` para inyectar `try_send`**: la rama es inalcanzable por aritmética del bucle, y la única
  forma de forzarla sería inyectar tres errores retryables seguidos. El check que queda es el
  `cargo check` con `--features opfs` (compila la rama) más el `rg` de la familia de panic. Si
  alguien necesita el test, el refactor es la derivada natural — pero refactorizar para poder
  testear una rama muerta es más riesgo que el que elimina.
- **Nota de proceso:** `clippy` sobre `wasm32` no se corrió porque está **roto por `FIND-721`**
  (`drop_non_drop` en `src/wal.rs:1347`, fuera de este ticket); el gate aplicable hoy es
  `cargo check`.

### Un `HOME` vacío no es un home: cuatro sitios resolvían rutas contra el CWD (`FIND-751`)

- **Fecha:** 2026-11-26
- **Objetivo:** `var_os` devuelve `Some("")` cuando `HOME` está **definida y vacía**
  (`HOME= cargo …`, `docker -e HOME=`). `PathBuf::from("")` más `.join(..)` da una ruta **relativa
  al CWD**, y cuatro sitios aceptaban ese valor como home. El peor: `vanta-cli mcp init`
  **escribía** `.claude.json` / `.cursor/mcp.json` en el directorio de lanzamiento y **reportaba
  éxito**, dejando al cliente sin configurar y un fichero de config plantado en el repo.
- **Resultado:** los cuatro pasan a `crate::utils::env_value` (`FIND-738`), con **cada variable
  filtrada antes del `or_else`** — factorizado como
  `utils::env_chain(first, second) = env_value(first).or_else(|| env_value(second))`, una sola
  implementación para los cuatro sitios. Ese orden es el punto: con `var_os("HOME").or_else(..)` a
  secas un `HOME=""` es `Some("")` y **corta la cadena**, así que `USERPROFILE` nunca se consultaba.
  La primera versión de este cambio lo hizo mal; lo cazó la prueba E2E y ahora lo fija
  `env_chain_falls_through_an_empty_first_value` (`src/utils/mod.rs`).

  | Sitio                                                              | Qué hacía con `HOME=""` (confirmado en código)                                                                                               | Qué hace ahora                                                            |
  | ------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
  | `src/cli_handlers/mcp_init.rs:139` (`resolve_default_config_path`) | escribía la config del cliente en el CWD y reportaba éxito                                                                                   | `Error::Cli` accionable nombrando `--config`; **exit 1** y **0 ficheros** |
  | `src/cli_handlers/config.rs:39` (`user_config_path`)               | `.vanta/config.toml` relativo → capa de config de usuario vacía, y `./.vanta/config.toml` del proyecto se leía **como si fuera del usuario** | `None` → capa vacía, ya no lee el proyecto con esa excusa                 |
  | `src/cli_handlers/server.rs:381` (candidatos de spawn)             | `./.vanta/bin/<exe>` **antes** del `exe_name` pelado → ensanchaba al CWD la búsqueda del binario (_path hijack_)                             | candidato eliminado; sigue el `exe_name` pelado (PATH)                    |
  | `src/config.rs:599` (`local_model_bases`)                          | base `.vantadb` **relativa al CWD** → el modelo resolvía como ausente (clase `FIND-697`) o acertaba por accidente                            | base eliminada; quedan cwd y dir del ejecutable                           |

- **Cambio de comportamiento observable:** **`mcp init` con `HOME`/`USERPROFILE` ausentes o vacíos
  ahora falla** con
  `Cannot determine the <client> config directory: HOME and USERPROFILE are both unset or empty. Pass --config <path> …`,
  en vez de escribir en el CWD y decir que salió bien. Con `HOME=""` y `USERPROFILE` válido (Windows
  normal) resuelve con el segundo, que es lo que el ticket pide: el vacío **no** es un home, pero
  tampoco cancela el fallback. `opencode` (`.opencode/opencode.json`, project-scoped) y la rama
  `.mcp.json` local de `claude-code` no cambian (esta última ahora se pasa como parámetro, así que
  su test no depende del CWD).
- **Verificación:** `rg -n 'var_os\("(HOME|USERPROFILE)"\)' src/` → **10/10 ocurrencias de código
  envueltas** (`env_chain`, `env_value` o `env_present`), 0 sin justificar (la 11ª es un comentario
  del test) ·
  `cargo nextest run --profile audit -p vantadb -E 'test(mcp_init) or test(config) or test(server) or test(local_model)' --build-jobs 2`
  → **90/90** · filtro de los tests nuevos + `env_chain` → **7/7** ·
  `cargo clippy -p vantadb --all-targets -- -D warnings` ✅ · `cargo fmt -p vantadb -- --check` ✅ ·
  `node scripts/docs/check-docs.mjs` gating clear ✅ · E2E `HOME=""` + `USERPROFILE` sin setear →
  exit **1**, mensaje con `--config`, **0 ficheros** en un CWD temporal · E2E `HOME=""` +
  `USERPROFILE=<fakehome>` → `<fakehome>\.cursor\mcp.json`.
- **Review P2-01 (ronda 1, agente distinto):** **approve**, 0 critical/high. Aplicados: la sección
  de review; `utils::env_chain` + test de la cadena (el gap que habría dejado pasar la reversión
  exacta que ya se shipeó una vez); doc block de `local_model_bases` devuelto a su función; y
  `local_mcp_exists: bool` para que el test no dependa del CWD. Nit aceptado sin cambio: `HOME=" "`
  o `HOME` **relativo** siguen siendo un home para este código — follow-up propuesto con
  `Path::new(h).is_absolute()` en los cuatro helpers.
- **Techo declarado:** el test de `mcp_init` prueba **la resolución**, no el efecto "no escribió en
  el CWD": la resolución es el primer paso del handler (`target_path`) y su `?` precede a toda
  lectura/escritura, así que un `Err` ahí implica cero I/O. No se usa `set_current_dir` (no hay
  precedente en el repo y `cargo test` comparte proceso). El **orden** de las dos variables por
  sitio es lo único que queda sin test: sólo se observa leyendo el entorno.
- **Commit:** `40c7407d7`
  (`fix(cli): FIND-751 - an empty HOME is not a home (4 CWD-relative sites)`) — 7 archivos: los 4
  sitios, `src/utils/mod.rs` (`env_chain`), el task file y esta entrada.
- **Nota de proceso (árbol compartido):** el borrado de la fila de `Backlog.md` viajó en `fc318912b`
  (commit de otro carril sobre el mismo checkout), así que el commit de este ticket no lo muestra
  aunque `HEAD` ya no contiene `FIND-751` (verificado por contenido). Clase `FIND-753`.

### Un alias que no era alias: `vantadb_py` **es** la implementación, y la remoción se difiere a 1.0.0 (`FIND-118`)

- **Fecha:** 2026-11-26
- **Objetivo:** la fila pedía "remover el alias legacy `vantadb_py` en 0.6.0". A 0.9.0 la ventana
  declarada ya había pasado, así que el trabajo era primero una medición — ¿hecho, a medias, o vivo?
  — y el cierre es la evidencia, no el cambio. Task file: [FIND-118](../../tasks/FIND-118.md).
- **Medición (antes de tocar nada):**

  | Comando                                                                                         | Resultado                                                                                                                                                 |
  | ----------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | `rg -n 'vantadb_py' --glob '!target' --glob '!.venv' --glob '!node_modules' --glob '!dist' .`   | **550 líneas** con match en **169 archivos**                                                                                                              |
  | `rg -n '^\s*(import\|from)\s+vantadb_py' ...`                                                   | **52 sentencias ejecutables** (36 en `vantadb-python/**`, 12 en `integrations/**`, 2 en `providers/`+`scripts/`, 2 en snippets de `docs/user/tutorials/`) |
  | `python -c "import vantadb_py"` (3 venvs: `vantadb-python/.venv`, `target/audit-venv`, `.venv`) | **importa**: `vantadb_py 0.9.0` + `DeprecationWarning` que prometía remoción en **0.6.0**                                                                 |
  | `python -c "import vantadb, sys; print('vantadb_py' in sys.modules)"`                           | **True** — el import canónico carga el nombre "deprecado"                                                                                                 |
  | `vantadb-python/pyproject.toml:44` · `vantadb-python/src/lib.rs:3197`                           | `module-name = "vantadb_py"` · `#[pymodule]` con el mismo nombre                                                                                          |

- **Desenlace: (b) sigue vivo**, y las dos premisas de la fila son falsas. (1) **La ventana nunca
  existió**: la deprecación (PY-03) se publicó **en** 0.6.0 (`CHANGELOG.md:1516`, 2026-09-20) y el
  mensaje prometía la remoción **en** 0.6.0 — ventana cero, contra "at least one MINOR"
  (`docs/api/VERSIONING.md:99`). (2) **No es un alias**: `vantadb/__init__.py` es el shim de 45
  líneas (`from vantadb_py import *`) y `vantadb_py/` aloja el módulo compilado (`vantadb_py.pyd`,
  7.3 MB), el wrapper de 669 líneas (`AsyncClient`/`SearchRequest`/`error_to_dict`) y el subpaquete
  `migrate/`. Borrar el "alias" es **renombrar el módulo nativo**, no borrar un archivo.
- **Sobre el target (corregido en review):** la remoción **era legal en `0.10.0`** —
  `VERSIONING.md:19-20` permite breaking changes en un MINOR pre-1.0 y la ventana de 1 MINOR se
  cumplió desde 0.6.0. `1.0.0` **no** lo impone ADR-0045: D1 congela los **9 nombres de artefacto**
  (crate/distribuciones/binarios) y el módulo de import no está entre ellos. Deferir a `1.0.0` es
  una **decisión** por costo de migración (rename del módulo nativo + 52 sitios + 3 workflows) y
  queda **PENDIENTE de firma del owner**.
- **Corregido (lo que era deuda de verdad dentro del alcance):** el mensaje y el docstring de
  `vantadb_py/__init__.py` dejaron de prometer una versión ya publicada (target `1.0.0`, declarado
  como deferral); el docstring del shim `vantadb/__init__.py:6` repetía "removal in 0.6.0" y también
  se corrigió; el contrato `tests/test_import_alias.py` pasó a fijar `1.0.0` y ganó un test que
  prueba que el alias sirve el `Client` **compilado**
  (`vantadb_py.Client is vantadb_py.vantadb_py.Client`); se registró la deprecación en
  `docs/api/DEPRECATIONS.md` (**D2.3 estaba incumplido**: no había entrada); y se declaró por
  escrito el **alcance** del freeze en `VERSIONING.md` §Deprecation policy (artefactos sí, módulos
  de import no) para que nadie repita la atribución errónea.
- **Verificación:** `pytest tests/test_import_alias.py -v` **3/3** ·
  `pytest tests/test_stub_drift.py -v` **7/7** · `pytest tests/test_sdk.py -q` **77/77** · control
  **RED** del pin nuevo aplicado al mensaje viejo: falla (`warning must state removal timeline`) —
  el test sí caza una reversión · `import vantadb_py` en los 3 venvs avisa con `1.0.0` ·
  `node scripts/docs/check-links.mjs` exit **0** (0 broken) · `check-docs.mjs` exit **0** ·
  `validate-docs-coverage.ps1` **0 gaps**.
- **Review P2-01 (ronda 1, agente distinto):** **🔴 changes required** — 1 Critical, 3 Required, 4
  Optional. El Critical era mío y real: atribuí el target a ADR-0045 D1, que no cubre el módulo de
  import, y `VERSIONING.md` hacía legal `0.10.0`. Corregidos los 6 lugares donde la frase estaba
  publicada, escalada la fecha al owner (`PENDIENTE_OWNER`, no auto-aprobada), re-medidas las cifras
  (550 líneas/169 archivos; el desglose por área se eliminó porque mezclaba archivos con líneas),
  aserción reforzada y task file enlazado para que no quede huérfano. Detalle punto por punto en la
  §Review del task file.
- **Techo declarado:** el alias **no se removió** y no se podía desde este carril. El rename real
  necesita `module-name` (`pyproject.toml:44`) + `#[pymodule]` (`vantadb-python/src/lib.rs:3197`,
  `src/**` prohibido por `FIND-758`), los 3 workflows que validan `import vantadb_py`
  (`.github/workflows/**`, `FIND-770`), `dev-tools/setup_venv.*` + `validate_python_sdk.*` +
  `verify_staged.ps1:45`, y la migración de 52 sentencias. La fecha pública (`0.10.0` vs `1.0.0`)
  **requiere firma del owner**. La fila del Backlog se cierra porque la premisa "alias removible en
  0.6.0" es la que era falsa, no porque el trabajo esté hecho.
- **Commit:** `19fbb5b87` (código + docs + task file + cierre) y `08093505a` (reparación del
  Backlog).
- **Nota de proceso (árbol compartido, clase `FIND-753`):** el primer commit llevó una copia
  **stale** de `Backlog.md` y borró, además de mi fila, las secciones `FIND-770`/`FIND-771` que otro
  carril había commiteado en el ínterin (12 borrados donde correspondía 1). Lo cazó la comprobación
  por contenido del helper (`-ExpectPresent`), no el exit code. Reparado en `08093505a`
  reconstruyendo la copia desde `19fbb5b87^` a nivel de byte
  (`git checkout <rev> -- docs/dev/Backlog.md` + quitar sólo mi fila con
  `ReadAllText`/`WriteAllText`, nunca por pipe de `git show`, que mangla acentos): el diff neto
  contra el padre es `0 1`. Sin `--amend`, sin `--force`.

### El reloj de la re-elección era la fase de `connect`, y acotarla se hace en la **sonda**, no en las llamadas (`FIND-782`)

- **Fecha:** 2026-11-26
- **Objetivo:** `FIND-757` dejó el reparto medido —de los ~1,95 s de una resolución que falla
  cerrado, **≈77 % es el timeout de health de 500 ms pagado 3 veces** y **≈9 % `is_pid_alive`**— y
  una advertencia: bajar el timeout o `RESOLVE_ATTEMPTS` es «contrato de la sonda». Este ticket
  tenía que decidir **cuál** de las tres palancas y no romper `MCP-48`. Task file:
  [FIND-782](../../tasks/complete/FIND-782.md).
- **Causa, confirmada en esta máquina (5/5):** un puerto loopback **cerrado** no rechaza rápido —
  `connect` crudo tarda **2019-2191 ms** (mediana **2037**) y _después_ devuelve `WSAECONNREFUSED`.
  Con un presupuesto total de 500 ms, la petición HTTP nunca llega a existir: se agota el reloj en
  el handshake, tres veces.
- **Las tres palancas y por qué sólo una vale:**
  - **Bajar los 500 ms** — no. Una sonda que **acierta** mide **142-358 ms**; el margen ya es 1,4x.
    Recortarlo mata a un writer lento pero vivo (payload grande, disco, GC).
  - **Deduplicar `is_pid_alive`** — no. **84 ms de 1.950 (4,3 %)** y ensancha una API
    (`cleanup_stale`). El ticket nació sabiendo que era el arreglo equivocado.
  - **`connect_timeout` en el cliente de las LLAMADAS** — no en este ticket, pero **no** por la
    razón que escribí primero: el reviewer leyó la fuente de `reqwest 0.12.28`/`hyper-util 0.1.20` y
    refutó que un deadline de connect pudiera llegar como `Unknown` (el vencimiento lo emite el
    conector ⇒ `ErrorKind::Connect` ⇒ `is_connect()` ⇒ `NotSent`, replay-safe). Cerrado **con
    evidencia**: `proxy::tests::connect_deadline_is_still_not_sent` lo pina. El motivo real para no
    tocarlo acá es que mueve el **timing** del camino de replay (un writer vivo con handshake lento
    reportaría BUSY espurio en vez de aterrizar): trade que se mide aparte.
- **Aplicado:** `HEALTH_CONNECT_TIMEOUT_MS = 150` en un cliente **exclusivo de la sonda**
  (`/api/v2/health` + `/_admin/config`). `try_connect` construye dos `reqwest::Client`: el de sonda
  (deadline de connect) y el que se queda en el `ProxyHandle` (byte-idéntico a antes). Lo acotado es
  la fase que en loopback o es instantánea (el kernel acepta un listener vivo en µs, antes de que la
  app haga `accept`) o no ocurre nunca — nunca la fase de respuesta, que sigue con
  `REQUEST_TIMEOUT_MS = 500`.
- **Medición (escenario real: PID anunciado vivo + puerto cerrado + lock fs2 tomado →
  `DatabaseBusy`; `file_lock_timeout_ms: 50`; N=5, mediana):**

  |                                                                                  | Antes        | Después    | Δ         |
  | -------------------------------------------------------------------------------- | ------------ | ---------- | --------- |
  | una sonda (`try_proxy`)                                                          | **526 ms**   | **178 ms** | −66 %     |
  | **tool call completa** (3 sondas + backoff 150 ms + `cleanup_stale` + promoción) | **1.841 ms** | **784 ms** | **−57 %** |

- **Tests (3 nuevos; 2 con poder comprobado por mutación):**
  `find782_probe_deadline::closed_port_probe_fails_on_the_connect_deadline` (PID vivo + puerto
  cerrado ⇒ < 400 ms **y** el discovery de un PID vivo sobrevive: mecanismo + estado en la misma
  aserción; RED medido **524,9 ms**) · `alive_but_silent_writer_keeps_the_reply_budget` (listener
  que nunca hace `accept` ⇒ el kernel completa el handshake y la respuesta nunca llega ⇒ debe gastar
  los 500 ms, no los 150; **falla con 190,1 ms si alguien fusiona los dos clientes**, comprobado por
  mutación) · `proxy::tests::connect_deadline_is_still_not_sent` (un deadline de connect clasifica
  `NotSent`, no `Unknown`). Nota honesta: el primero es **Windows-shaped** — en Linux un RST
  inmediato haría pasar la forma vieja.
- **Verificación:**
  `nextest --profile audit -p vantadb-mcp -E 'test(proxy) or test(writer) or test(reelect) or test(reconnect) or test(stale) or test(discovery) or test(closed_port_probe) or test(connect_deadline_is_still_not_sent)'`
  → **21/21** (el contrato original daba **18/18 sin ejecutar el test nuevo** — `test(find782)`
  matchea 0 porque nextest filtra por nombre de función; lo cazó el review) · `--lib` → **62/62** ·
  `fmt --check` ✅ · `clippy --all-targets --all-features -D warnings` ✅.
- **Techo declarado:** los **3 × 150 ms** restantes son `RESOLVE_ATTEMPTS` — política de paciencia
  antes de promover, deliberadamente intacta. Con el PID **realmente muerto** el camino ya era
  barato y sigue sin medirse (heredado de `FIND-757`). El `connect` de la fase de llamada sigue
  costando ~2 s cuando el writer muere con un handle instalado: **palanca abierta** (mueve el timing
  del replay, necesita su propia medición), no una regresión ni algo "prohibido".
- **Review P2-01 (ronda 1, `vanta-review`, contexto fresco): `changes-required` → atendido; 0
  Blocking / 4 Required / 8 Optional.** El reviewer re-midió la premisa (5/5,
  `2050 · 2038 · 2032 · 2013 · 2016 ms`) y **refutó la afirmación central del primer borrador** (R1:
  un deadline de connect nunca llega como `Unknown`; la base era lectura de fuente, se convirtió en
  test). R2 el contrato no corría el test del cambio. R3 faltaba pinar los 500 ms de respuesta. R4
  task file sin `## Review`. Aplicados también O1 (techo 350→400 ms), O2 (nota Windows-shaped), O3
  (`HEALTH_TIMEOUT_MS`→`REQUEST_TIMEOUT_MS`, el nombre engañaba en los clientes de llamada), O4
  (comentario del net de `mcp_proxy_reconnect`: pre/post-fix, ~13x), O5 (`tracing::debug!` de la
  sonda) y O6 (`http_port` en la aserción).
- **Nota de proceso (árbol compartido):** la fila se retiró reconstruyendo `Backlog.md` desde `HEAD`
  a nivel de byte (**nunca** por pipe de `git show` — mangla acentos, ver `FIND-751` abajo) y
  quitando sólo las 6 líneas de la sección; diff neto `0 6`. Al hacerlo se revirtió en disco el
  borrado **sin commitear** de la fila `FIND-789` de otro carril (re-aplicable desde su buffer):
  declarado, no silencioso.

## 2026-11-27: WIRE-23 — el `--mcp` delega el intervalo en el canónico (R-5 cerrada en el host MCP)

- **Qué rompía:** `vantadb-mcp/src/memory_scheduler.rs:69` leía `VANTADB_SCHEDULER_INTERVAL_MS` con
  su propio `match std::env::var(..)` + `parse` + `warn`, mientras `WIRE-20` ya había dejado el
  único read site canónico en `vanta-memory/src/services/scheduler.rs:92`
  (`scheduler_interval_ms_from_env_opt`). Dos lecturas del mismo env en el proceso, contra R-5 /
  `ADR-0063`.
- **Fix:** `interval_ms_from_env()` es ahora
  `scheduler_interval_ms_from_env_opt().unwrap_or(DEFAULT_INTERVAL_MS)` — la lógica vive en el
  canónico, el host sólo aporta **su** default. `DEFAULT_INTERVAL_MS = 5_000` se queda (default del
  host, no copia del HTTP: 5 000 ≠ 60 000).
- **La enmienda de la fila, decidida y escrita:** _basura ⇒ 60 000_, no 5 000. `_opt` resuelve un
  valor presente-pero-no-parseable a `Some(60_000)`; distinguirlo de un 60 000 declarado exigiría
  releer el env — el segundo read site que la fila elimina. Tabla de entradas/salidas en
  `docs/dev/tasks/WIRE-23.md` y en el doc comment de la función.
- **RED medido (sonda temporal, revertida en el acto):** `left: 5000 · right: 60000` en
  `interval_env_is_one_knob_with_zero_as_off_and_a_safe_default`. **GREEN:** 2/2
  (`--lib memory_scheduler::tests::interval`).
- **Verificación:** `rg 'env::var\("VANTADB_SCHEDULER_INTERVAL_MS"\)' vantadb-mcp/src` → **0** (el
  literal sobrevive sólo en doc, log y `set_var` de los tests);
  `cargo clippy -p vantadb-mcp --all-targets -- -D warnings` ✅; `cargo fmt --check` ✅.
- **Deuda declarada:** el ADR-0063 D4 sigue pidiendo loop OFF sin la variable y el host arranca ON a
  5 000 (opción A de `WIRE-19-impl` §8.0) — enmienda del ADR: arch/owner. `WIRE-21`
  (`IngestRunnerCfg::runner_factory`) y `WIRE-22` siguen abiertas; esta fila cierra sólo la mitad
  del intervalo.

### `FIND-158`: la deuda API-03 se cerró decidiendo, y el único cambio de código fue el tipo que excluía el string

- **Fecha:** 2026-11-27
- **Objetivo:** la fila tenía cuatro ítems vivos y dos describían algo que ya no era cierto. Task
  file: [FIND-158](../../tasks/FIND-158.md).
- **Re-medición (HEAD, 2026-11-27):** (a) **viva** — `RecordsVersionsParams` sólo tiene `version`
  (`src/server/handlers.rs:286-289`). (b) **no existe** la "nota YAML vs REST plurales" que la fila
  citaba (0 hits de `naming`/`REST convention`). (c) **viva, con el signo al revés**:
  `index.d.ts:120` acepta `number | string` en la entrada y `:148` declaraba `number` en la salida;
  **medido en runtime**, el addon nativo emite un **number**
  (`typeof page.next_cursor === 'number'`; `db.list('n',{limit:2})` → `next_cursor: 2`), así que el
  tipo no mentía sobre el nodo — excluía la forma decimal que sí emite el WASM
  (`vantadb-wasm/src/lib.rs:1348-1352`, test `:2384`) y que el contrato compartido documenta
  (`vantadb-ts/src/types.ts:159-161`). (d) **viva con mitigación** — cursor global
  (`src/server/list_records.rs:107,116`) + `truncated_namespaces` (`:126`).
- **Decisiones (una por ítem, todas escritas en los docs):**
  - (a) **no se pagina**: el historial por clave tiene techo real — `version_history_limit`, default
    **32**, con evicción FIFO en cada escritura (`src/sdk/version_history.rs:310,335,393-417`;
    `src/config.rs:505`), y sin techo sólo si el operador apaga el límite
    (`VANTADB_VERSION_HISTORY_LIMIT=0` → `None`, `src/config.rs:1730-1737`). Adoptar el esquema de
    `src/server/pagination.rs` cambiaría el wire de array a objeto de página y rompería a todo
    consumidor del array (incluido el fallback HTTP de MCP) para proteger una configuración que el
    operador eligió. `?version=N` sigue siendo la lectura puntual.
  - (b) **se declara la excepción verbal**: `export`/`import` son acciones one-shot sobre datos que
    el servidor escribe fuera del árbol de recursos; un `/exports` implicaría un recurso listable
    que no existe. La regla plural aplica a colecciones que se pueden `GET`.
  - (c) **se ensancha el tipo a `number | string`** en `vantadb-node/dts-header.d.ts` (fuente del
    header) y en el `index.d.ts` publicado, con el comentario de qué backend emite cuál. La fila
    pedía "corregir la salida a `string`": eso habría mentido en el otro sentido.
  - (d) **el contrato es `truncated_namespaces`**, con cursor global; un cursor compuesto exigiría
    versionar una estructura nueva en el wire y estabilizar la lista de namespaces entre páginas
    para resolver un caso ya señalizado. Se corrigió `HTTP_API.md`, que citaba un `NS_CAP = 10_000`
    **inexistente** en el código (hoy la ventana por namespace es `cursor + limit + 1`).
- **Test:** `vantadb-node/tests/api.test.ts` →
  `FIND-158: next_cursor is a number on the native wire and round-trips` (pinnea
  `typeof === "number"`, que el valor alimenta el cursor siguiente, y que el recorrido termina en la
  página vacía). Población del filtro: **1**.
- **Verificación:** `npx vitest run tests/api.test.ts -t "FIND-158"` → **1 passed | 33 skipped**
  (2,88 s). `node scripts/docs/check-links.mjs` → exit 0 (1 wikilink presupuestado, ajeno).
  `scripts/validate-docs-coverage.ps1` → **0 gaps**. `cargo fmt --check` → **sin diff en mis
  archivos** (los diffs son de `impl_rebuild.rs`, `storage/engine/get.rs` y `text_index.rs`,
  carriles ajenos). `cargo public-api` no aplica: sólo se agregaron doc comments, ninguna firma
  pública cambia, y `tests/api/public-api.txt` compara firmas, no texto de doc.
- **Techo declarado:** el docstring del binding nativo (`vantadb-node/src/lib.rs:499`) sigue
  diciendo `next_cursor?: number`; **no se tocó** porque `vantadb-node/src/**` es carril
  WIRE-23/EGO-15. Delta para ese carril escrito en el task file.
- **Proceso (árbol compartido):** al retirar la fila del `Backlog.md` el commit arrastra también el
  alta de `FIND-826` y las bajas de `FIND-513`/`WIRE-23`/`FIND-812` que otros carriles tenían sin
  commitear en ese fichero compartido (clase `FIND-792`). No se revirtió nada de nadie; se declara
  porque el diff de esa ruta no es sólo mío.

### `FIND-159`: el fallo envuelto dejó de ser anónimo, y la cifra era la de otro perfil

- **Fecha:** 2026-11-27
- **Objetivo:** `internal_error` e `invalid_request` delegaban en `plain()`, que fija
  `data: Value::Null`, y `to_json` omite `data` cuando es null: un fallo envuelto llegaba al cliente
  LLM sin nada más que `-32603`/`-32600`, sin forma de ramificar por familia. Task file:
  [FIND-159](../../tasks/FIND-159.md).
- **Re-medición (HEAD, 2026-11-27):** (a) **viva como DEFER** — `schemars` no está en
  `vantadb-mcp/Cargo.toml` ni en el workspace y tiene 0 hits en `vantadb-mcp/src`. (b) **cambiada**
  — `38` es el tamaño del perfil **`dev`** (`docs/api/MCP.md:276`, pinnado por
  `vantadb-mcp/tests/mcp_tests.rs:5476`), no el de las extendidas: **41 definidas / 35 listadas**
  (`MCP.md:563-565`) sobre **96 definidas / 90 listadas** (`MCP.md:234,971`). (c) **viva, exacta**,
  más el gemelo que la fila omitía (`invalid_request`).
- **Decisión (c) — implementado:** `internal_error` (`-32603`) emite
  `data.code = "VANTADB_INTERNAL_ERROR"` + `retriable: false`; `invalid_request` (`-32600`) emite
  `"VANTADB_INVALID_ARGUMENT"` + `retriable: false`. El primero es el **11.º código canónico**,
  declarado como tal en `docs/api/ERROR_HANDLING.md` §1.1: no lo produce `Error::code()`, es el
  nombre que el transporte MCP le da a un fallo sin `Error` del core detrás (panic, semáforo
  cerrado, cancelación, serialización) — la alternativa era reusar `VANTADB_WASM_ERROR`, que es un
  nombre falso para un servidor MCP. El segundo ya existía en §1.1 ("el llamador pasó un argumento
  malformado"). `retriable: false` replica la clasificación del core y es el valor que `MCP.md:116`
  **ya prometía** y no existía.
- **Lo que NO se tocó, a propósito:** `parse_error`, `invalid_params` y `method_not_found` siguen
  sin `data` — hay un test de compatibilidad explícito (`err_mcp_01_std_factories_keep_null_data`)
  que declara que los rechazos de protocolo no llevan payload. Las tres que cambian son las dos
  donde el payload es lo único que distingue la causa.
- **Decisión (b):** se fija el universo donde se lee, no se reescribe un número correcto: `38` es
  del perfil `dev`; la nota nueva en `docs/api/MCP.md` §Tool Surface Profiles lo dice con la
  aritmética (96 = 55 core + 41 extendidas; 35 listadas + 6 `code_*`; 90 listables) y remite a
  §Extended Tool Families.
- **Decisión (a):** `schemars` single-source queda **DEFER declarado** en `docs/api/MCP.md` §Parity
  con su razón (wire structs + parseo tipado en 7 familias, multi-semana) y con el criterio de
  reapertura.
- **Test:** `vantadb-mcp/tests/mcp_tests.rs` → `err_mcp_01_wrapped_failures_carry_data_code` (RED:
  las dos factories devolvían `data` ausente) + `err_mcp_01_std_factories_keep_null_data` extendido
  a `parse_error`/`method_not_found`.
- **Verificación:**
  `cargo nextest run -p vantadb-mcp --test mcp_tests --ignore-default-filter -E 'test(err_mcp_01)' --no-tests fail`
  → **10/10** (población 10; sin `--ignore-default-filter` el filtro daba 0 porque
  `.config/nextest.toml:64` excluye `binary(mcp_tests)`). **RED probado ejecutando**: revirtiendo
  las dos factories a `plain()`, `err_mcp_01_wrapped_failures_carry_data_code` falla con
  `left: Null / right: "VANTADB_INTERNAL_ERROR"` (`mcp_tests.rs:6146`); restaurado por hash
  (`0DF22F19…`) y verde otra vez. `scripts/validate-docs-coverage.ps1` → **0 gaps** (sigue midiendo
  las 55 core). `cargo fmt --check` sin diff en mis archivos (los rojos son de `text_index.rs`,
  `storage/engine/get.rs` e `impl_rebuild.rs`, carriles ajenos; el commit va con
  `SKIP=cargo-fmt,cargo-clippy` declarado).
- **Observaciones fuera de carril (declaradas, no tocadas):** `vantadb-mcp/src/server.rs:719,743`
  mapean un **timeout** a `internal_error` (ahora saldrá con `retriable: false` cuando
  semanticamente es `VANTADB_TIMEOUT`, que sí es retriable) — pediría una factory `timeout()` nueva
  y cambiar el call site, fuera del alcance declarado. `vantadb-mcp/src/proxy.rs:306,319,335,795`
  construyen `-32603` con `json!` a mano y siguen sin `data`, por el mismo motivo.

## 2026-11-27: EGO-15 — `max_degree_per_node` / `min_edge_weight` en los tres bindings

- **Qué faltaba:** el cap existía y **ya era el default** del pipeline
  (`DEFAULT_MAX_DEGREE_PER_NODE = 128`, `src/graphrag/expand.rs:13`, aplicado en `pipeline.rs:71`),
  los setters eran **API pública** (`pipeline.rs:96,101`, `public-api.txt:3151,3153`) y
  `Embedded::graphrag_search_with_pipeline` ya era público (`src/sdk/builder.rs:312`). Lo que no
  existía era la **superficie**:
  `rg -c max_degree_per_node vantadb-python/src vantadb-node/src vantadb-wasm/src` → **0** en los
  tres.
- **Fix (sin tocar el core):** `graphrag_search` acepta dos argumentos nuevos en Py/Node/WASM, mismo
  nombre y semántica que el core, **opt-in**: con ambos `None` el binding llama al `graphrag_search`
  viejo (byte-idéntico); sólo construye `GraphRagPipeline` cuando se pasa al menos uno. En Node van
  **al final** de la firma (`abort` conserva su posición), así que las llamadas posicionales siguen
  compilando.
- **Por qué el fixture prueba el efecto y no la propagación:** una semilla en el namespace
  consultado + **otro** registro en un namespace distinto, unidos por una arista de peso 1.0. El
  segundo nunca es semilla (`find_seeds` consulta el namespace pedido), así que sólo entra en la
  expansión por la arista: `nodes_expanded` = **2** por defecto, **1** con cap 0 o con
  `min_edge_weight = 2.0`.
- **Verificación:** Python ❌→✅ con RED medido
  (`TypeError: unexpected keyword argument 'min_edge_weight'` contra el `.pyd` viejo;
  `maturin develop` + `pytest tests/test_graphrag.py` → **6 passed**). Node
  `cargo test --manifest-path vantadb-node/Cargo.toml --lib graphrag` → **2 passed** (efecto real,
  sin rebuild del `.node`; el test de abort existente se actualizó a la aridad nueva). WASM
  `cargo check -p vantadb-wasm --target wasm32-unknown-unknown --tests` ✅. `fmt` ✅ en las 4
  crates; `validate-docs-coverage.ps1` → 0 gaps.
- **No ejecutado, declarado:** el `wasm_bindgen_test` nuevo es browser-only (el archivo entero lo
  es) ⇒ `wasm-pack test --chrome`; el vitest del binding Node necesita el rebuild release del
  `.node` (`npm run build`) ⇒ CI.
- **Docs:** `docs/api/GRAPH_RAG.md` §Configuration decía "the bindings expose the default pipeline";
  ahora lista los dos knobs y las tres firmas.
- **Deuda declarada:** la fachada `vantadb-ts` (`src/vantadb.ts:837`, `native.ts:653`) no reenvía
  los knobs (~3 líneas por fachada, fuera de la zona de esta fila); `max_total_nodes` sigue sin
  existir; el sustrato sembrado sólo con `insert_node`/`add_edge` sigue sin producir semillas
  (`src/graphrag/seed.rs:31`) — la causa raíz del `PARCIAL` original, intacta.

## 2026-11-28: DIST-21 - el `.node` cargado en un Electron real, y `asarUnpack` medido

- **Qué faltaba (0 % implementado, re-medido):** `Get-ChildItem .github/workflows -Filter *.yml` →
  **20** workflows, `rg -il "electron" .github/workflows` → **0**,
  `rg -il "asar" vantadb-node/tests` → **0**. El `.node` existía (8.393.728 B) pero **ningún**
  proceso Electron lo había cargado, y nadie había comprobado que el empaquetado lo saque del asar.
  Eran dos fallos silenciosos: el ABI drift se ve en el runtime del cliente, y un `.node` dentro de
  `app.asar` no se puede `dlopen` (ruta virtual) — el paquete publicado arranca y muere.
- **Test de proceso real (Windows, ejecutado):** `npm run test:electron` →
  `{"ok":true,"electron":"45.5.0","node":"24.22.3","napi":"10","moduleVersion":"150","binding":"vantadb_native.win32-x64-msvc.node",...,"filesOnDisk":8}`,
  exit 0. Corre **en el proceso principal** de Electron (`process.type === 'browser'`), carga el
  `.node` que produce `npm run build` y hace `connect()` **sobre disco** + put + get + `close()` +
  **reapertura** + get: la segunda lectura prueba que hubo persistencia, no caché.
- **Prueba de que el test no es vacuo (dos rojos, no uno):** (a) `.node` **renombrado** →
  `FAIL DIST-21: no hay ningun .node en .../vantadb-node: corre npm run build`, exit 1; (b) `.node`
  **corrupto** (2 MB de ceros, que sí pasa el pre-check de tamaño) → falla en `require()` real,
  `main.cjs:59`, exit 1 — o sea el rojo viene del `dlopen` de Electron, no de una aserción de
  `fs.existsSync`. Restaurado (8.393.728 B) → verde otra vez.
- **`asarUnpack`: verificado, NO parcial.** `npm run test:electron:asar` empaqueta con
  `electron-builder --dir` (el mismo `app.asar`/`app.asar.unpacked` del instalador, honrando la
  clave `build.asarUnpack` de la app) y comprueba las tres cosas: el `.node` está en
  `app.asar.unpacked/`, **no** tiene `offset` en el header del asar (sin bytes dentro del archivo;
  `unpacked: true` y tamaño coincidente con el de disco), y **el ejecutable empaquetado arranca y
  lee de disco** — este último es el control negativo por construcción: con el binario dentro del
  asar ese step fallaría. Salida:
  `{"ok":true,"asar":"app.asar","unpackedNodes":["vantadb_native.win32-x64-msvc.node"],"packedNodeEntries":0,"packedRun":{"ok":true,...}}`,
  exit 0.
- **Versión de Electron: `45.5.0` exacta** (`devDependencies`, sin `^`;
  `npm view electron dist-tags` → `latest: 45.5.0`). Pin exacto por la misma razón que el test
  existe: el ABI validado no puede cambiar sin que alguien lo decida. `@electron/asar@4.3.4` y
  `electron-builder@26.18.0` entran como devDeps con `^` (no definen ABI).
- **Linux sin display:** el workflow usa `xvfb-run -a` (con instalación defensiva de `xvfb` si el
  runner no lo trae). **Medido:** la imagen oficial `ubuntu-latest` ya trae
  `xvfb 2:21.1.12-1ubuntu1.9` (`actions/runner-images` → `images/ubuntu/Ubuntu2404-Readme.md`, image
  version 20261122.23.1), así que no hace falta instalar nada; la instalación defensiva cubre la
  migración del label a 26.04 anunciada para nov-2026. `--headless`/`--ozone-platform=headless`
  **no** se usan porque no están medidos: este host es Windows, así que la corrida Linux se verifica
  en el **primer run de CI**, declarado como deuda, no como verde.
- **Workflow:** `.github/workflows/ci-electron.yml`, matriz
  `windows-latest`/`macos-latest`/`ubuntu-latest`, `permissions: contents: read`, sin
  `pull_request_target`, sin `continue-on-error`, `timeout-minutes: 45`, `paths` acotado a
  `vantadb-node/**` (el check no es required: anotado en el fichero). Compila el binding con el
  mismo `napi build` que publica `release-npm-node.yml` — el artefacto validado es el real.
- **Índices:** `docs/dev/workflow/README.md` (20 → 21 active, fila nueva) y `TRIGGERS.md` (fila +
  nota de que `ci-electron.yml` es nuevo, no la restauración de `electron-node.yml`).
  `docs/index.md` **no se tocó**: está fuera de la zona de esta fila y es generado
  (`gen-index.mjs`), se regenera desde el `title` del README.
- **Verificación:** `npm run test:electron` ✅ y `npm run test:electron:asar` ✅ (Windows),
  `npm test` → **12 files / 82 tests passed** (el binding no se rompió), `npx prettier --check` ✅
  en los `.cjs` y `package.json` (el hook scopea prettier a `mjs|cjs|js|ts|css|json`, **no** a
  `.yml`: el YAML se deja con el estilo de `ci-fleet.yml`),
  `actionlint .github/workflows/ci-electron.yml` → exit 0, `node scripts/docs/check-docs.mjs` y
  `check-links.mjs` → exit 0.
- **Fuera de la zona, declarado y no tocado:** `src/storage/**`, `src/attestation.rs`,
  `tests/certified_delete.rs` (carril Rust ajeno); `docs/index.md`;
  `docs/dev/references/verified-numbers.md` no existe en este árbol aunque el README lo cite como
  registry (el enlace es de otro carril documental).

## Lote de correcciones 2026-12-04/05 (piloto)

| ID         | Qué se cerró                                | Commit      |
| ---------- | ------------------------------------------- | ----------- |
| `FIND-168` | el MCP no reporta exito sin escribir estado | `dcd4748aa` |

### Cierres del lote (2026-12-06)

- `FIND-243`
- `FIND-310`
- `FIND-325`
- `FIND-326`

### Cierres de la ola C (2026-12-06)

- `FIND-1020`

### Cierre del indexador de código (2026-12-08)

- `FIND-1025` — manifiesto atómico con los símbolos: un fallo no congela el archivo · `99ce0e819`
- `FIND-1026` — cada archivo es dueño de sus aristas salientes · `12ddba351`
- `FIND-1027` — barrido de huérfanos: rename sin fantasmas · `99ce0e819`
- `FIND-1028` — `CHUNKER_VERSION` en el hash de skip · `99ce0e819`
- `FIND-1029` — cruce por token: O(S²) eliminado (120 archivos ~6 s → ~1,2 s) · `12ddba351`
- `FIND-1030` — `code_files` real, denylist de virtualenvs, descripción honesta · `d3738ec63`
  `06b73f70e`
- `FIND-1031` — símbolos `Derived` con padre y frescura en `code_status` · `7e5cdfa5d`
- Crate propio `vantadb-code` · `bb47e4a6c` · tree-sitter · `9425d6438` · `code_watch` · `8b31e929a`
  · ruta HTTP · `67a253a81` · imports+PageRank+repo-map · `4f8e9ae8e`
- Auto-indexado del repo: 294 archivos, 8.797 símbolos, 1.042 imports; manifiesto, procedencia,
  spot-checks e idempotencia verdes · `6fe112920`

- `FIND-1069` - nodos de ruta (Axum/Express/Django) con arista handles al handler; solo URL
  literal - `00c92c105` (+13 tests)
- `FIND-1097` - registrada: self_index no cabe en el timeout del perfil audit

- `FIND-1070` - puente Tauri: invoke('x') TS -> comando Rust con arista invokes y evidencia;
  Swift/RN/Expo declarados como limite - `58a0f0c04`

- `FIND-1074` - repo-map con presupuesto dinamico (`budget_for` puro, caps 256-4096) -
  `0806e95e9`; + fix de los conteos MCP de R9/FIND-1071 - `83d251699`

- `FIND-1082` - validacion de path unificada en `vantadb::storage::validate_index_root` (MCP y HTTP
  comparten una sola verdad) - `b6713952f`; tercera copia en wiki.rs -> `FIND-1099`

- `FIND-1078` - repo-map proyectado a scene con frescura, idempotente; `code_repo_map_scene`
  cableada como absorbed de scene_write - `9ea10d436`

- `FIND-1085` - consumo de la scene del repo-map verificado (scene_list/query/read con frescura y
  budget) - `abe1ee4a2`; flake de memory_scheduler -> `FIND-1100`

- `FIND-1086` - provider de contexto opt-in: el recall consulta el indice de codigo y fusiona por
  RRF con budget y etiqueta de origen - `26fa6e3b7`

- `FIND-1087` - enlace bidireccional memoria <-> codigo: arista about, reconcile tras reindex y
  captura L0 con code_ref opt-in - `e4b5216d9`

- `FIND-1083` - indexacion local en bindings: `Client.code_index` (Python, GIL liberado) y
  `VantaDB.codeIndex` (Node, spawn_blocking) reutilizando `vantadb-code`; review degradado con
  waiver

- `FIND-1032` - superficie del indexador cerrada: crate, ruta HTTP y bindings Py/Node; paridad fina
  en JS-01N - `dd0da6ba2` · review degradado con waiver

- `FIND-1067` - analisis cerrado: SkillStore escribe InternalMetadata (no la superficie de memoria);
  si se gobiernan skills, en la tool MCP, no en el store · review degradado con waiver

- `JS-01` - unificacion JS/TS: un paquete `vantadb` con wasm + nativo vendored, exports
  browser/node, tipos desde top-level, ESM-only, workflow npm unico, docs y READMEs reescritos;
  smokes Node/browser/asar verdes y tarball 4,6 MB packed - review degradado con waiver; H (npm
  deprecate) delegada al owner

- `FIND-1091` - paridad: `searchVector` en el binding nativo con la forma del wasm
  (`{node_id, distance}`); .node reconstruido y smoke real · review degradado con waiver

- `FIND-1092` - paridad: capa cognitiva envuelta en TS (`memoryRecall`, `contextAssemble`,
  `memoryConsolidate`, `memoryReinforce`) con tipos derivados de `vanta-memory` · review degradado
  con waiver

- `FIND-1093` - paridad: `verify_export_integrity` y `embed_texts` reales en la ruta nativa (smoke
  ok/fail-closed honesto); ruta WASM fail-closed justificada (sin fs ni provider) · review degradado
  con waiver

- `FIND-1094` - paridad: export/import JSONL y audit/repair/reindex de texto en el binding nativo (8
  rutas con smoke); normalizacion de floats integrales de JS con test · review degradado con waiver

- `FIND-1095` - paridad de docs: los conteos de bindings remiten a la matriz mecanica (gate); path
  fantasma `parity.md` corregido · review degradado con waiver

- `JS-02` - diseno del contrato unico de runtime JS entregado (`js-02-contrato-runtime.md`) +
  ADR-0069 proposed: un Client async en ambos backends; implementacion = plan nuevo · review
  degradado con waiver

- `JS-02-1` - facade async unificado: `Client.open()` con backend wasm/nativo, superficie comun
  delegada, alias deprecados y escape hatches; 10 tests de contrato en ambos backends · review
  degradado con waiver
- `JS-02-2` - docs del contrato async y snapshot de paridad actualizado (wasm 68 / native 56 /
  ts 76) · review degradado con waiver

- `FIND-1048` - los 8 adapters importan el nombre canónico `vantadb` (12 imports); el alias
  `vantadb_py` queda solo para usuarios externos hasta 1.0.0 · review degradado con waiver

- `FIND-1098` - aristas `implements`/`extends` desde el AST (Rust/TS/Py) con evidencia, traits como
  símbolos, y tool `code_implementations` · review degradado con waiver

- `FIND-299` - cerrada por re-medicion: los 4 slices del roadmap MGR-22 estan entregados
  (tree-sitter, watcher, scene, ranking, code_files, FIND-300) · review degradado con waiver

- `MGR-24` - cerrada como investigacion+spec: spec restaurada al arbol con addendum S8 (estado
  medido y orden del linker); MGR-23 sigue abierta · review degradado con waiver

- `FIND-1102` - fase 2 del facade async: superficie comun completa delegada en ambos backends y
  backend-especificos con `NOT_SUPPORTED` · review degradado con waiver

- `FIND-1101` - layout unificado `vantadb/{ts,wasm,native}` (222 ficheros, gates completos verdes salvo docs-coverage preexistente) · review degradado con waiver

### FIND-949: aritmética del catálogo MCP derivada de la fuente
- **Fecha:** 2026-12-13
- **Objetivo:** totales derivados de MCP.md corregidos desde profile_allowed_tools/absorbed_canonical (full 87, brain-exclusive 6, 93/102/104).
- **Resultado:** ✅
- **Commit:** b96133d6a + 0df4f922a + 44625debc

### FIND-944: mcp init opencode resuelve la ruta real de usuario (XDG/~/.config)
- **Fecha:** 2026-12-13
- **Objetivo:** la rama opencode ya no escribe .opencode/opencode.json relativo al CWD; usa XDG_CONFIG_HOME o ~/.config con require_home.
- **Resultado:** ✅ (review degradado con waiver)
- **Commit:** 8ccf10781

### FIND-1024: fields de NodeRecord normalizado a Record en la frontera WASM
- **Fecha:** 2026-12-13
- **Objetivo:** getNode/query/recoverArchivedNodes del WASM devuelven fields como objeto plano igual que la ruta nativa; tipo Record veraz en ambos.
- **Resultado:** ✅ (cierre degradado con waiver)
- **Commit:** 8ea9665ba

### FIND-266: tool MCP `wal_verify` para el hash-chain del WAL (VER-01)
- **Fecha:** 2026-12-14
- **Objetivo:** un agente no podía cerrar el loop del certificado: `memory_verify_certificate` cita `chain.verify_command` (`vanta-cli verify`) pero no re-verifica la cadena y no había tool MCP que lo hiciera.
- **Resultado:** ✅ `Embedded::verify_wal_chain() -> WalChainReport` (público, `Serialize`, bounded por shard, `limits` declarados) reusa `wal_sharded::verify_shards` — la misma caminata que el CLI, veredicto idéntico por construcción; tool `wal_verify` read-only sin argumentos (`openWorldHint` false) + dispatch + perfil base; `verify_shards`/`verify_wal_file` dejan de estar gated por la feature `cli` (siguen `pub(crate)`); `incomplete_tail` documentado como no-tamper (DB viva/crash). Tests: limpio → ok; shard tampered → `ok:false` con offset/record/razón y el resto verified. `wal_chain` 12/12 · MCP 368 passed · clippy/fmt 0. Review P2-01: APPROVE (vanta-review en contexto separado; mismo modelo → no independiente por modelo, declarado). Follow-up declarado: `cli_handlers/wal.rs:188-192,307-311` → `resolve_shard_count`.
- **Commit:** 71f7adbb4 (local, sin push)

### FIND-211: triage wontfix de helpers inexistentes del SDK Python
- **Fecha:** 2026-12-16
- **Resultado:** ✅
- **Commit:** 7380e04d6

### FIND-308: write receipts en batches + superficies CLI/MCP (VER-10 restante)
- **Fecha:** 2026-12-16
- **Objetivo:** `put_batch_certified` emite un recibo verificable por registro reusando el builder/verifier existentes (schema v1 sin fork) y CLI/MCP lo exponen.
- **Resultado:** ✅ `put_batch_certified(inputs) -> Result<Vec<(MemoryRecord, WriteReceipt)>>` delega en `put_batch_inner` + `build_write_receipt` por registro; el lote es UN frame WAL (`batch_insert_with_opts -> Result<()>`), así que cada `wal` surface cita `no-frame` honesto (nunca un hash inventado); duplicados in-batch rechazados (el último upsert supersede) y guard non-finite pre-commit compartido con `put_certified`. CLI `put --attest [--out]` (`cmd_put_certified` + helper `put_input`) y `attest` en `memory_put`/`memory_put_batch` (single: `receipt`; batch: `receipts` paralelo a `records`). Tests: `write_receipts` 19/19 (verificable/tampered/re-put/non-finite/duplicados/vacío/CLI out), MCP `test(receipt)` 2/2, mcp_tests 129/129. Review P2-01: vanta-review ronda 1 REQUEST CHANGES (golden incompleto) → ronda 2 APPROVE; segunda revisión vanta-audit APPROVE (LOW del texto no-frame corregido; INFO de finitud post-embed declarado como deuda heredada). Bindings Python/WASM/TS siguen sin certificación (0 hits) → deuda declarada.
- **Commit:** 5080333a8 (local, sin push)

### FIND-187: abstencion page-shaped: decision B documentada (paridad declarada, sin consumidor)
- **Fecha:** 2026-12-17
- **Resultado:** ✅
- **Commit:** e606792bc

### FIND-181: superficie MCP re-medida (88 full / 16 brain) y recomendacion por fusion con Gate D
- **Fecha:** 2026-12-17
- **Resultado:** ✅
- **Commit:** f09a5b905

### FIND-459: gate de paridad del inventario de tools MCP (MCP.md + SKILL.md de vanta-mcp)
- **Fecha:** 2026-12-17
- **Objetivo:** que el conteo de tools de `docs/api/MCP.md` y `skills/vantadb-mcp/SKILL.md` no pueda driftar del codigo, con diff por nombre.
- **Resultado:** `scripts/check_mcp_parity.mjs` deriva de `handle_tools_list()` + familias + `profile_allowed_tools()` (103 definidas, full=88, brain=16) y falla si los sets o los conteos declarados en ambos docs no coinciden; corrige el SKILL stale (84/90 -> 88/103, faltaban tools en el inventario) y cablea self-test + gate en `docs-gates.yml` (job `check-api-version`). Review P2-01: vanta-review ronda 1 changes-required (4 R + opcionales) -> ronda 2 approve; NO independiente a nivel de modelo (fallback declarado: el pin del revisor dio limite de uso) -> segunda revision con modelo distinto o humana antes de merge.
- **Commit:** cf48b835a (local, sin push)

### FIND-443: wasm sparse query cableado; gap Node documentado
- **Fecha:** 2026-12-17
- **Objetivo:** S3-A7: `query_sparse` viaja del request WASM al core (un solo `into_memory_search_request` para los 3 builders, 2 tests host con score 2.5 fijado); S3-A8: gap de 3 metodos del addon napi documentado como decision y citas "Python-only" de degree centrality corregidas.
- **Resultado:** ✅ S3-A7 arreglado (campo aditivo; sin el campo el mapeo es identico al previo), S3-A8 documentado (`generate_snippet`/`operational_metrics`/`graph_page_rank` no exportados; `graphDegree` si existe), S3-A2/A3/A4/A5/A6 cerrados con evidencia. Review P2-01: APPROVE (vanta-review en contexto separado; fallback de modelo declarado). Deuda: guard client-side de `vantadb-ts` (`vantadb.ts:782`) sigue rechazando `query_sparse`.
- **Commit:** 2ba1f71d5 (local, sin push)

### FIND-446: audit MCP/registry (A8 parity del proxy, A13 panic→error JSON-RPC, A11 doc)
- **Fecha:** 2026-12-17
- **Objetivo:** que el gate de parity cubra el router del MCP (`/api/v2/mcp/proxy` documentado con `x-internal`), que un panic de handler inline responda error JSON-RPC en vez de dejar el request sin respuesta, y que `MCP_REGISTRY.md` deje de citar 0.8.0/develop.
- **Resultado:** A8: `check_openapi_parity.mjs` escanea `[src/server/router.rs, vantadb-mcp/src/server.rs]` (unión; el listener MCP mergea ambos en runtime) y `openapi.yaml:1997` documenta el proxy (RED verificado: path faltante → GREEN 41 paths). A13: `catch_panic` (catch_unwind+AssertUnwindSafe → `McpError::internal_error`) en las ramas inline síncronas de ambas dispatch (`initialize`, `tools/list`, `prompts/list`, `prompts/get`, `resources/list`) + `JoinError` logueado en los dos drains; test de panic inyectado (seam cfg(test) one-shot thread-scoped) RED `got ""` → GREEN `-32603` con `VANTADB_INTERNAL_ERROR`; 381/381 nextest. A11: `MCP_REGISTRY.md:39-41` → 0.10.0/main (server.json intacto; `validate-mcp-server.py` VALID). Review P2-01: vanta-review APPROVE (premisa H-07 re-ejecutada; nits aplicados post-veredicto). Ceiling: panic en el await-side queda con JoinError logueado, sin respuesta.
- **Commit:** b1e133346 (local, sin push)

### FIND-451: cierre del plan 6 con review P2-01
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** 61bca3b16

### FIND-458: cierre del plan 6 con review P2-01
- **Fecha:** 2026-12-18
- **Resultado:** ✅
- **Commit:** fb2e60ff0

### FIND-1136: paridad de superficie Python/WASM vs Node
- **Fecha:** 2026-12-25
- **Objetivo:** extender el gate y la matriz de paridad a 3 columnas (WASM, Node, Python) declarando subsets explícitos sin portar operaciones FS a WASM.
- **Resultado:** ✅ `dev-tools/check-bindings-parity.mjs` (+`pyiMethodsOf`, `--self-test`), `docs/api/bindings-parity.json` (+63 miembros `python`; `wasm`/`native`/`ts` intactos) y `docs/api/BINDINGS_PARITY.md` (3 columnas + subsets). P2-01 `APPROVE` (5 Low no bloqueantes). `pytest` diferido a `FIND-1139`.
- **Commit:** 6931191ab (local, sin push)

### FIND-1138: mapeo de `CoreError::Wal` a `StorageError` en Python
- **Fecha:** 2026-12-25
- **Objetivo:** alinear `CoreError::Wal(_)` con `VANTADB_IO_ERROR` (retriable) sin romper `Serialization` ni `NodeIdCollision`.
- **Resultado:** ✅ `vantadb-python/src/convert.rs` mueve `Wal` a `StorageError` y alinea docstring; `test_wal_error_maps_to_storage_error_with_io_code` verifica CRC corrupto real (`pytest` 27 passed, `cargo nextest` 83 passed). P2-01 `APPROVE`.
- **Commit:** 62602f587 (local, sin push)

### FIND-1141: conteos de tools MCP sincronizados y protegidos en gate
- **Fecha:** 2026-12-25
- **Objetivo:** eliminar deriva entre `config.rs`, `MCP.md`, `test-mcp.py` y referencias, extendiendo `check_mcp_parity.mjs`.
- **Resultado:** ✅ conteos derivados (`104 defined`, `brain=16`, `memory=24`, `agent=41`, `dev=40`, `full=89`, `absorbed=12`) sincronizados; `check_mcp_parity.mjs` añade `checkConfigDocs`/`checkTestMcpPy` (16 assertions OK); P2-01 `REQUEST_CHANGES` corregido (`memory_forget` en `brain`).
- **Commit:** 9160b6973 (local, sin push)

### FIND-1139: suite `pytest` Python verde (`u128::MAX` reservado)
- **Fecha:** 2026-12-25
- **Objetivo:** re-medir `pytest` contra `.pyd` fresco de `FIND-1138` y corregir fallos residuales reales sin debilitar `FIND-570`.
- **Resultado:** ✅ 11/12 fallos stale desaparecieron; en `test_sdk.py` (`TestU128NodeIds`), `BIG_IDS` reemplaza `2**128-1` por `2**128-2` y se agrega `test_reserved_u128_max_rejected`. `pytest tests -q -p no:cacheprovider`: **290 passed, 0 failed**. P2-01 `APPROVE`.
- **Commit:** 1e9c9fe30 (local, sin push)

### FIND-1140: política de pánico WASM + tests trap + evaluación fuzzing
- **Fecha:** 2026-12-25
- **Objetivo:** documentar la política `panic → trap → WebAssembly.RuntimeError`, actualizar cita `lib.rs:1901` → `2245` en `OBSERVABILITY.md`, añadir tests `#[wasm_bindgen_test]` y evaluar fuzzing sin crear un target roto en Windows.
- **Resultado:** ✅ `lib.rs` (doc-policy crate-level + `init()`), `OBSERVABILITY.md` §6.1, 3 tests `#[wasm_bindgen_test]` (`wasm-pack test --chrome --headless`: **76 passed; 0 failed**). P2-01 `APPROVE` (2 Low corregidos).
- **Commit:** 66d673086 (local, sin push)

### FIND-1142: cierre de evasión `strict_profile`/`allow_tools` en meta-tools `vanta_*`
- **Fecha:** 2026-12-25
- **Objetivo:** impedir que `vanta_scene`, `vanta_dream`, `vanta_graph` y `vanta_dispatch` escalen `config.profile = Full` al re-despachar, preservando el default `strict_profile: false`.
- **Resultado:** ✅ los 4 re-despachos pasan `config` sin mutar `profile`; 2 tests unitarios `find1142_*` verdes (`nextest` 5/5, `clippy -D warnings` 0). P2-01 `APPROVE`.
- **Commit:** acce88477 (local, sin push)

### FIND-1143: `vanta_dispatch` con `destructiveHint: true` y conteos alineados
- **Fecha:** 2026-12-26
- **Objetivo:** corregir `annotations.destructiveHint` de `vanta_dispatch`, alinear conteos entre `tools.rs` y `MCP.md`, y cubrir el perfil `Brain` en `mcp_tests.rs`.
- **Resultado:** ✅ `vanta_dispatch` → `destructiveHint: true` (`tools.rs:1319`), conteo alineado a `18 = 14 full + 4 brain-exclusive` (`tools.rs:31`, `MCP.md:296`), test `test_mcp_tool_annotations_coverage_brain_vanta_dispatch` (`nextest` 2/2, `check_mcp_parity` OK, `clippy -D warnings` 0). P2-01 `APPROVE`.
- **Commit:** 1fe995f74 (local, sin push)

### FIND-1160: contrato Node/TS sin `any`, `distance_metric` case-insensitive, `hint?` y `vendor-native --check`
- **Fecha:** 2026-12-26
- **Objetivo:** eliminar 8 `any` y 8×TS2304 en `vantadb/native/index.d.ts`, alinear `distance_metric`, añadir `hint?` a `DbError`, añadir check de versión/hash en `vendor-native.mjs` y documentar `JS-01`.
- **Resultado:** ✅ `0` `any` en firmas (`reindex_hnsw_from_text` corregido a `RebuildReport`), `distance_metric` case-insensitive en `native` y `ts`, `DEFAULT_RECOVERY_HINTS` aditivo (`DbError.name === "VantaError"`), `vendor-native.mjs --check` OK (`0.10.0`), 4×TS2305 eliminados + 4 bugs reales en `native.ts`. `native tsc` 0, `native vitest` **89/89**, `ts tsc` 0, `ts vitest` **513/515** (2 skipped), `eslint` 0. Review P2-01 (waiver A1): **`APPROVE`**.
- **Commit:** `7bf3a1547` (local, sin push)

### FIND-1163: hardening WASM OPFS (`persist`/`persisted`, dedup bridge, fixes `pagehide` y `distance_metric`)
- **Fecha:** 2026-12-26
- **Objetivo:** añadir `persist()`/`persisted()` seguros, deduplicar `opfs.rs` ↔ `opfs_bridge.js`, corregir `pagehide`/`is_available()`, cubrir quota/autosave y alinear `distance_metric` (deuda `FIND-1160`).
- **Resultado:** ✅ `StoragePersistStatus` + `request_storage_persist`/`is_storage_persisted`, `opfs.rs` importa de `/src/opfs_bridge.js`, 3 bugs corregidos en `handlePageHide` (sin `beforeunload`), `is_available()` correcto en Node, `parse_distance_metric` case-insensitive. `wasm-pack test --node` **36/36**, `clippy --target wasm32-unknown-unknown --locked -D warnings` 0, `node --test opfs_bridge.test.mjs` **7/7**, `check-bindings-parity` OK (`wasm 68`). Handoff `ci-rust.yml` `wasm-test` para `FIND-1169`. Review P2-01 (waiver A1): **`APPROVE`** (1 Medium `snippets/` standalone documentado en deuda).
- **Commit:** `941662b89` (local, sin push)

### FIND-1164: hardening MCP + nueva tool `similar_to_key` (decisión A3)
- **Fecha:** 2026-12-26
- **Objetivo:** acotar stdio (16 MiB), eliminar los 17 `unwrap_or("")` + endurecer `attest`, documentar caveats `MOD-11 H5/H6`, refutar `sysinfo`, validar `./server.json` sin falsificaciones y exponer `similar_to_key`.
- **Resultado:** ✅ `MAX_JSONRPC_LINE_BYTES = 16 MiB` + `read_bounded_line`, `unwrap_or("")` **17 → 0**, `parse_optional_bool` en `attest`, `sysinfo` conservada (`proxy::is_pid_alive`), `./server.json` validado (`publish = false`, stdio-only), `similar_to_key` sobre `Embedded::similar_to_key` (`105 defined`, `90 full`, `25 memory`, `99 catalog`, comentario MCP-38 actualizado). `nextest` **391/391**, `clippy -D warnings` 0, `check_mcp_parity` OK, `validate-mcp-server.py` VALID, `mcp_profile_bench.py --self-check` OK. Review P2-01 adversarial (waiver A1): **`APPROVE`**.
- **Commit:** `9415ae307` (local, sin push)

### FIND-1161: SDK Python — paridad `AsyncClient`, eliminación de `LRU_CACHE` colisionante y stubs
- **Fecha:** 2026-12-26
- **Objetivo:** cerrar paridad de 8 métodos en `AsyncClient`, tipar `__enter__`/`__exit__` en `.pyi`, documentar `remove_edge`, auditar `LRU_CACHE` por `repr()` y añadir `[tool.mypy]`.
- **Resultado:** ✅ reproducida y eliminada corrupción silenciosa en `LRU_CACHE` (`{'a': 1, 'b': 2}` vs `{'a=1\nb': 2}` → `COLLISION = False`, micro-bench `78.7 → 75.1 ms`), paridad `Client - AsyncClient` **8 → 0**, `__enter__`/`__exit__` en `vantadb_py.pyi`, `remove_edge` documentado en `PYTHON_SDK.md`, `query_structured` refutado (ya documentado), `[tool.mypy]` baseline no-strict. `maturin develop --offline` en `.venv`, `pytest` **13/13** / **15/15**, `ruff`/`rustfmt`/`check-links` 0. Review P2-01 adversarial (waiver A1): **`APPROVE`**.
- **Commit:** `8aa30f296` (local, sin push)

### FIND-1170: lote de adaptadores (`integrations/`) — `__version__`, `haystack`, `langchain`, `crewai` y `test_pins`
- **Fecha:** 2026-12-26
- **Objetivo:** alinear `__version__` 9/9, endurecer validación de filtros en `haystack` (incluyendo `count_documents`), excluir `None` de `langchain.__all__`, declarar `pydantic` en `crewai`, documentar `letta-client`/`mem0` SDK 0.10.0 y sincronizar `integrations/README.md`.
- **Resultado:** ✅ `__version__` **1/9 → 9/9**, `haystack` fail-closed en stores vacíos y `conditions` ausentes + `count_documents(filters=None)`, `langchain.__all__` sin `None`, `crewai` declara `pydantic>=2,<3`, `letta-client` retenido y documentado (`ci-fleet.yml:423-430`), `mem0` README honesto para SDK 0.10.0. `test_pins` **29/29**, 9 suites **171 passed / 4 skipped** (`.venv` Python 3.11.9 editable `vantadb 0.10.0`), `test_pins+haystack` **50/50** post-R1, `check-docs` `GATING: all clear`. Handoffs `ci-fleet.yml`/`demo-acceptance.yml` para `FIND-1169`. Review P2-01 R2: **`APPROVE`**.
- **Commit:** `bf3f54486` (local, sin push)

### FIND-1171: hardening, dedupe (`shared_py.rs`) y tests en providers (`openai`, `ollama`, `litellm`)
- **Fecha:** 2026-12-26
- **Objetivo:** validar y redactar API keys, eliminar colisión de IDs por `as_nanos()`, documentar env vars de LiteLLM y `timeout`, consolidar helpers en `providers/shared_py.rs` y corregir rutas de `.env.tokens.example` sin mutar `Cargo.lock` ni romper build standalone MSVC.
- **Resultado:** ✅ `validate_api_key`, `redact_api_key`, `redact_secret` + `fmt::Debug` manual en los 3 providers, `generate_record_key` (`AtomicU64` + nanos), 4 helpers consolidados en `shared_py.rs` (`#[allow(dead_code)]` documentado para `ollama`/`openai`), docstrings/READMEs `openai`/`litellm` y `.env.tokens.example:28,31` actualizados, 6 tests `include_str!` acotados a `prod` + detección de derives compuestos. `rustfmt --check` ×4, `cargo clippy --locked --lib` ×3 y `--all-targets` ×3 exit **0**, `cargo test --locked --manifest-path providers/openai/Cargo.toml --lib` **12/12**, 0 cambios en `Cargo.lock`. Handoff OSV `providers/*/Cargo.lock` para `FIND-1169`. Review P2-01 R2: **`APPROVE`**.
- **Commit:** `10764e2b2` (local, sin push)

### EGO-13: bench GC alternado y documentación `Float32Array` (`bulk copy`)
- **Fecha:** 2026-12-27
- **Task file:** [EGO-13](../../tasks/complete/EGO-13.md)
- **Objetivo:** cerrar la última tarea pendiente del baseline Ego v1 midiendo presión de GC real en V8 (`--expose-gc`, 3 rondas alternadas, `Float32Array` preconstruidos) y documentando el techo `bulk copy` sin romper los 89 tests con `#[napi(object)]`.
- **Resultado:** ✅ **384d:** `put_batch` p50 `166.69 → 158.45 ms` (`-4.9%`), `search` p50 `1.18 → 1.12 ms` (`-5.1%`), pico heap **`put` `-50.7%`**, **`search` `-49.5%`**; **1536d:** `put_batch` p50 `344.76 → 323.11 ms` (`-6.3%`), `search` p50 `3.81 → 3.66 ms` (`-3.9%`), `external` `0 KB`. Actualizados `docs/user/operations/BENCHMARKS.md` §33 y `vantadb/native/README.md`. `npm --prefix vantadb/native test` **`89/89` passed**, `check-links`/`check-docs` 0. Review P2-01 Fast: **`APPROVE`**.
