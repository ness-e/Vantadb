---
title: "FIND-443: wasm sparse query forwarded; gap Node documentado"
kind: task
status: completed
description: "S3-A7 vivo: SearchRequest no aceptaba query_sparse y los 3 builders WASM pasaban query_sparse: None; ahora un único into_memory_search_request mapea el campo y 2 tests host fijan el score. S3-A8: el gap de 3 métodos del addon napi queda documentado (decisión) y las citas 'Python-only' de degree centrality corregidas. A2/A3/A4/A5/A6 cerrados con evidencia."
---

# FIND-443: audit bindings (S3-A2..A8)

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 13, wave 3)
- **Fuente:** fila `FIND-443` del plan; origen auditoría profunda v0.9.0 (ledger `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md:67-73`)
- **Esfuerzo:** 🟠 2-3d (appetite del plan: 3d)
- **Prioridad:** 🟡 Media
- **Tipo:** Mixto (Rust WASM binding + docs de API)
- **Turns estimados:** 8
- **Medición:** `rg -n 'query_sparse: None' vantadb/wasm/src/lib.rs` → **3** → **0** al cerrar · `rg -n 'graph_degree_centrality.*Python-only' docs/api/BINDINGS_NAMESPACES.md` → **2** (`:352`, `:378`) → **0** al cerrar · `rg -n 'generate_snippet|operational_metrics|graph_page_rank' vantadb/native/src/lib.rs` → **0** (exit 1)
- **Creado:** 2026-12-17T20:00
- **last-synced:** 2026-12-17T20:45
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Paso 0 (medido, del orquestador)

- S3-A2 **ARREGLADO** (`__all__` 22 en ambos paquetes).
- S3-A3 **NO VERIFICADO** en el Paso 0 (fuera de presupuesto) → verificado en esta tarea (§Notas).
- S3-A4 **ARREGLADO** (jerarquía 1:1 documentada).
- S3-A5/A6 **ARREGLADOS** (FIND-536/539: NOT_SUPPORTED explícito).
- S3-A7 **VIVO** (sparse descartado en WASM; doc sin sparse).
- S3-A8 **PARCIAL** (3 napi faltan; doc "Python-only" falsa para degree-centrality).

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | JS/TS que llaman `Client.search`/`explain_memory_search`/`search_multi` del binding WASM; lectores de `docs/api/WASM_API.md` y `docs/api/BINDINGS_NAMESPACES.md` |
| Callees | core `Embedded::search`/`explain_memory_search`/`search_multi` (`src/sdk/search/`, `src/sdk/api/memory.rs`), `SparseVector` (`src/node/`), `vantadb-ffi-core` (clamp/gate) |
| Implicaciones | Contrato de request aditivo: `query_sparse` opcional; sin el campo el comportamiento es idéntico (los 3 builds previos pasaban `None`). No cambia serialización on-disk, ni API del core, ni el addon nativo |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vantadb/wasm/src/lib.rs` (secciones relevantes: 1-270, 425-624, 1150-1250, 1380-1590, 1670-1780, 2235-2330, 2970-3462) · `vantadb/wasm/src/vantadb_wasm.d.ts` (140-280) · `docs/api/WASM_API.md` (completo) · `docs/api/BINDINGS_NAMESPACES.md` (1-40, 150-400) · `vantadb/native/src/lib.rs` (900-970, `parse_search_request` y exports) · `src/sdk/search/mod.rs` (190-430) · `src/sdk/search/sparse.rs` (28-212) · `vantadb-python/vantadb/__init__.py` + `vantadb_py/__init__.py` + `__init__.pyi` · `vantadb/ts/src/types.ts` (sparse shapes) · `vantadb/ts/src/vantadb.ts` (782-793 guard) · `vantadb/ts/src/native.ts` (NOT_SUPPORTED) · `docs/api/ERROR_HANDLING.md` (300-330) · `docs/api/bindings-parity.json` · `dev-tools/check-bindings-parity.mjs`
- **Archivos referenciados hacia dentro:** `use vantadb::sdk::*` (MemorySearchRequest, Embedded), `use vantadb::{BackendKind, Error, SparseVector, ...}`, `deserialize_sparse_vector` (mismo crate), `wasm_bindgen_test` (dev-dep).
- **Archivos que referencian a los editados:** `dev-tools/check-bindings-parity.mjs` lee `vantadb/wasm/src/vantadb_wasm.d.ts` (clase `Client`, solo nombres de método — el campo nuevo no altera el set); `vantadb/ts/src/vantadb.ts` consume el artefacto wasm (no el source); `docs/api/WASM_API.md` es entry point enlazado desde `BINDINGS_NAMESPACES.md` y `docs/api/index.md` (generado).
- **Veredicto impacto:** medio para el binding (campo público aditivo en un request shape), bajo para docs. Sin el campo, byte-idéntico al comportamiento previo; el refactor a `into_memory_search_request` conserva `force_explain` (explain siempre `true`) y `namespace.clear()` en `search_multi`.

## Contrato

"`cargo nextest run -p vantadb-wasm` pasa incluyendo un test host que fija el score sparse (`2.5` para query `{1:1.0, 2:0.5}` sobre doc `{1:2.0, 2:1.0}`) y otro que prueba el forwarding de `query_sparse`; `cargo clippy -p vantadb-wasm --all-targets -- -D warnings` y `cargo fmt --check` limpios; `node dev-tools/check-bindings-parity.mjs` ok; y los dos vivos del ledger quedan resueltos: `rg -n 'query_sparse: None' vantadb/wasm/src/lib.rs` → 0 y `rg -n 'graph_degree_centrality.*Python-only' docs/api/BINDINGS_NAMESPACES.md` → 0."

## Spec (SDD)

Phase 1b: el fix agrega un campo público al request del binding WASM → feature-add para SDD.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Nombre del campo en `SearchRequest` | A `query_sparse` (consistente con core `MemorySearchRequest`, `vantadb/native parse_search_request` y `vantadb/ts types.ts`) / B `sparse_vector` (consistente con `put`'s `MemoryInput`) | A | ✅ decidido-por-evidencia: mismo nombre que el resto de transportes de search (`vantadb/native/src/lib.rs:2272`, `vantadb/ts/src/types.ts:281`); `sparse_vector` es el de ingesta |
| 2 | Ruta A8: exportar 3 napi vs documentar | A documentar (ledger pide "la diferencia no está documentada"; sin consumidor; export exige rebuild del addon + `index.d.ts` generado + snapshot + tests, fuera de la zona) / B exportar (surface completa) | A | ✅ decidido-por-evidencia: el defecto del ledger es la falta de doc; 0 pedidos de consumidores; `npm test` 89 passed valida el estado actual |
| 3 | Ubicación del test de score | A `#[cfg(test)] mod tests` del lib (host, corre en `cargo nextest -p vantadb-wasm`) / B `tests/wasm_tests.rs` (browser, `wasm-pack test --chrome`) | A | ✅ decidido-por-evidencia: el score se fija en host con `Embedded::open_with_config(InMemory)`; los tests de browser del repo no corren en este entorno |

## Invariantes de dominio (handoff)

- **Invariantes a preservar:** sin `query_sparse` el request produce exactamente el mismo `MemorySearchRequest` que antes (dense + text); `explain_memory_search` siempre explica; `search_multi` ignora el namespace del request; el binding no implementa lógica de negocio (R-8: solo mapea al core).
- **Comandos de verificación:** `cargo nextest run -p vantadb-wasm --build-jobs 2` (8 passed) · `node dev-tools/check-bindings-parity.mjs` (wasm 68 · native 56 · ts 76) · `rg -n 'query_sparse: None' vantadb/wasm/src/lib.rs` → 0.
- **Deuda pendiente:** el guard client-side de `vantadb-ts` (`vantadb/ts/src/vantadb.ts:782-793`) sigue rechazando `query_sparse` antes de llegar al WASM (fuera de la zona de esta tarea, declarado en `WASM_API.md`); A3 verificado solo estáticamente (no hay corrida viva del binding Python en esta tarea).

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda. El refactor elimina triplicación (3 literales → 1 helper) y no agrega campos obligatorios ni paths nuevos en el core.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (nextest 8/8, clippy, fmt, parity gate) + tests del cambio (2 host); pytest del plan con 2 fallos pre-existentes ajenos (ver Notas) |
| **Commit** | Commit atómico/local con `git-commit-isolated.ps1` + verificación por contenido |
| **Release** | N/A (binding `publish = false`; no hay release en esta tarea) |

## Herramientas necesarias

- Terminal Rust (`cargo nextest`, `cargo clippy`, `cargo fmt`)
- Node (`dev-tools/check-bindings-parity.mjs`, `npm test` en `vantadb/native`)
- `codegraph_codegraph_explore` (blast radius) / rg

**Skills cargadas (SDP):** campaign-executor (base), progreso (base), security-and-hardening (pinned: trust boundary FFI), documentation-and-adrs (pinned: API docs), api-and-interface-design (pinned: API docs), writing-guidelines (base), writing-plans (base), incremental-implementation (lifecycle BUILD).

## Investigation Notes

- El ledger dice "SearchRequest deserializa `sparse_vector` (`:152-155`)" pero `:152-155` es `WasmMemoryInput` (put/put_batch), no `SearchRequest`: el `SearchRequest` actual **no tenía** campo sparse (medido por lectura completa del struct). El vivo real es: sparse descartado en search/explain/search_multi + doc sin sparse. El fix cubre eso.
- `vantadb/ts/src/vantadb.ts:782-793` ya falla en voz alta para `query_sparse` en el backend WASM ("use the native backend"), y `types.ts:279` lo documenta: la limitación estaba declarada en la fachada pero no en `WASM_API.md` ni en el binding crudo (que la ignoraba en silencio vía serde).
- `vantadb/native/src/lib.rs:2272` (`parse_search_request`) ya lee `query_sparse` → el nombre del campo (Spec #1) no es una elección nueva, es la del wire existente.
- A3 (ledger): en `v0.9.0` `memory_node_id` era un `#[pyfunction]` no re-exportado (`git show v0.9.0:vantadb-python/src/lib.rs` → `:2854-2857`); hoy está en `__all__` de `vantadb/__init__.py` y `vantadb_py/__init__.py` y declarado en `__init__.pyi` (FIND-582 M-1). **Cerrado.**

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica: frontera FFI (input JS untrusted). El campo nuevo pasa por el mismo adapter que `put` (`deserialize_sparse_vector`: claves string→u32 con error explícito) y el core valida finitud de pesos (`validate_sparse_vector_finiteness`, `src/sdk/search/mod.rs:215-217`) devolviendo `InvalidInput` por el path de error existente. No se agregan dependencias ni secretos. Sin hallazgos.
- [x] **PERFORMANCE** — no aplica: el cambio no toca hot paths del core (bindings solo mapean; el sparse leg del core no se modifica). Sin benchmark requerido (Regla 9 aplica a optimizaciones, no a wiring de un parámetro ya soportado).

## Steps

### Step 1: Re-verificar el ledger (A2..A8) contra el código actual
- **Archivos:** ledger `2026-10-20-auditoria-profunda-v0.9.0-ledger.md`, `vantadb-python/vantadb*/__init__.py*`, `vantadb-python/src/convert.rs`, `vantadb/ts/src/native.ts`, `vantadb/wasm/src/lib.rs`, `vantadb/native/src/lib.rs`
- **Acción:** medir cada hallazgo: A2 `__all__`; A3 `git show v0.9.0` + estado actual; A4 `create_exception!` vs `ERROR_HANDLING.md`; A5/A6 `NOT_SUPPORTED`; A7 `rg query_sparse`; A8 `rg` de los 3 métodos en native
- **Verify:** salidas registradas en §Notas
- **Estado:** ✅ COMPLETED

### Step 2: WASM `SearchRequest.query_sparse` + helper único
- **Archivos:** `vantadb/wasm/src/lib.rs`
- **Acción:** campo opcional con `deserialize_sparse_vector`; extraer `into_memory_search_request(force_explain)`; reemplazar los 3 literales duplicados (`search`, `explain_memory_search`, `search_multi` con `namespace.clear()`)
- **Verify:** `cargo check -p vantadb-wasm`
- **Estado:** ✅ COMPLETED

### Step 3: Tests host (forwarding + score fijado)
- **Archivos:** `vantadb/wasm/src/lib.rs` (`#[cfg(test)] mod tests`)
- **Acción:** `search_request_forwards_query_sparse` y `sparse_query_pins_dot_product_score` (score `2.5`)
- **Verify:** `cargo nextest run -p vantadb-wasm` → 8 passed
- **Estado:** ✅ COMPLETED

### Step 4: Superficie TS + doc WASM
- **Archivos:** `vantadb/wasm/src/vantadb_wasm.d.ts`, `docs/api/WASM_API.md`
- **Acción:** declarar `query_sparse?: SparseVector | null`; sección "Sparse queries (S3-A7)" con semántica hybrid/sparse-only, convención de score, guard de TS pendiente y tests que lo fijan
- **Verify:** `node dev-tools/check-bindings-parity.mjs` → ok
- **Estado:** ✅ COMPLETED

### Step 5: A8 documentado + citas corregidas
- **Archivos:** `docs/api/BINDINGS_NAMESPACES.md`
- **Acción:** nueva sección "Native backend" con el gap de 3 métodos como decisión (evidencia: `rg` 0 hits + sin pedido de consumidores + `index.d.ts` generado/parity fuera de zona); corregir `:352` y `:378` (degree centrality existe en todos como `graph_degree`/`graphDegree`)
- **Verify:** `rg -n 'graph_degree_centrality.*Python-only' docs/api/BINDINGS_NAMESPACES.md` → 0
- **Estado:** ✅ COMPLETED

### Step 6: Verify full del stack tocado
- **Archivos:** —
- **Acción:** `cargo fmt --check` · `cargo clippy -p vantadb-wasm --all-targets -- -D warnings` · `cargo nextest run -p vantadb-wasm` · parity gate · `npm test` (native) · `dev-tools/verify_changed.ps1`
- **Verify:** ver §Review / RESULTADO
- **Estado:** ✅ COMPLETED

### Step 7: Review P2-01 por agente distinto
- **Archivos:** este task file
- **Acción:** subagente `vanta-review` (contexto fresco) con la premisa y la evidencia
- **Verify:** veredicto registrado en §Review
- **Estado:** ✅ COMPLETED (ver §Review)

## Dependencias

- Wave 3; sin prerequisitos declarados. Ninguna otra tarea toca los ficheros de esta zona.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador.

- **Revisor:** `vanta-review` (subagente, contexto fresco; fallback de modelo declarado: el pin falló por límite de uso → mismo subagente relanzado UNA vez con el modelo de la sesión invocante, `opencode-go/subq-savant-1.4-free`, según AGENTS.md §Fallback de modelo).
- **Premisa (H-07):** confirmada — re-ejecutada por el implementador y por el revisor (`rg -n 'query_sparse: None' vantadb/wasm/src/lib.rs` → 3 antes / 0 al cerrar; `rg -n 'graph_degree_centrality.*Python-only' docs/api/BINDINGS_NAMESPACES.md` → 2 antes / 0 al cerrar).
- **Enfoque:** wire en el binding WASM (única fuente: helper) en vez de solo documentar; A8 doc-only en vez de exportar 3 napi (ver Spec #1/#2).
- **Cómo se probó:** tests host end-to-end contra el core in-memory (`score == 2.5` exacto), nextest 8/8, clippy/fmt, parity gate, `npm test` 89/89.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere" (el plan fijaba la decisión A7; A8 se resolvió con evidencia y se declaró).
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos: `validate-docs-coverage` y `check-links` fallan por deuda pre-existente ajena, declarada.
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al contrato del ledger.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Cobertura SDP: SKILLS_CARGADAS cubre el dominio (bindings + docs + seguridad de frontera).
- **Veredicto:** ✅ approve (vanta-review, sesión `ses_d797e1d86ffelu1JzAFwpsghSO`; 0 critical, 0 required atribuibles, 1 optional + 1 nit).
- **Resultado del revisor:** premisa confirmada (`rg -c 'query_sparse: None'` sobre HEAD → 3; ahora 0 en código), nextest wasm 8/8, parity ok (68·56·76), fmt exit 0, `npm test` native 13/89 pass. `pytest vantadb-python` → 269 passed, 8 skipped, **2 failed pre-existentes** (`test_stub_drift`, `TestU128NodeIds::test_insert_get_roundtrip`) no atribuibles (Python no se toca en este diff).
- **Optional del revisor (deuda declarada):** `vantadb/ts/src/vantadb.ts:782-795` todavía lanza "query_sparse is not supported by the WASM backend" (ahora falso en el binding) y cita `lib.rs:152-168` stale → levantar/reescribir el guard con test TS en un follow-up (fuera de zona).
- **Nit aplicado:** `WASM_API.md` ahora cita `SparseVector = Record<string, number>` como el `.d.ts` del binding.

## Notas

- **S3-A2 cerrado:** `__all__` idéntico en `vantadb/__init__.py` y `vantadb_py/__init__.py` (22 nombres cada uno, incluidos `error_to_dict` y `memory_node_id`).
- **S3-A3 cerrado:** `memory_node_id` (el fn nativo citado por el ledger en `v0.9.0`) está hoy re-exportado en ambos `__all__` y declarado en `__init__.pyi` (FIND-582 M-1).
- **S3-A4 cerrado:** `convert.rs:37-47` declara `Error(PyRuntimeError)` + 10 subclases, exactamente la jerarquía de `ERROR_HANDLING.md:311-323`.
- **S3-A5/A6 cerrados:** `vantadb/ts/src/native.ts` lanza `NOT_SUPPORTED` explícito en `findNodesByLabel:1383`, `graphShortestPath:1472`, `metricsPrometheus:1701`, `query:1741` (FIND-536/539).
- **S3-A7 arreglado:** 3 builders → 1 helper; `query_sparse` viaja al core; `WASM_API.md` documenta; score `2.5` fijado.
- **S3-A8 documentado:** gap de `generate_snippet`/`operational_metrics`/`graph_page_rank` en el addon nativo declarado en `BINDINGS_NAMESPACES.md` §Native backend; `graphDegree` existe (`:935`); sin exportar por YAGNI/evidencia.
- **Fallos pre-existentes del árbol compartido (no causados por esta tarea):** `scripts/validate-docs-coverage.ps1` (config.rs 4 gaps, error.rs `AdmissionRejected`, skills mirror FIND-83); `scripts/docs/check-links.mjs` (1 link roto `docs/dev/avance/activo/core-engine.md:2567 → tasks/FIND-917.md`); `scripts/docs/gen-index.mjs --check` stale (docs de otros carriles). `dev-tools/verify_changed.ps1`: fmt/check/clippy/clippy-tests ok, docs-coverage FAIL por lo anterior.
- **ponytail:** el guard de `vantadb-ts` se deja como está (fuera de zona) y se declara en `WASM_API.md`; se resuelve cuando esa lane lo toque.
- **pytest (DoD del plan):** `python -m pytest vantadb-python/tests` (revisor) → 269 passed, 8 skipped, 2 failed **pre-existentes** (`test_stub_drift`: el stub no declara `code_index` nativo; `TestU128NodeIds::test_insert_get_roundtrip`). Este diff no toca Python: no se declara un DoD verde de pytest, se citan como ajenos. No hay venv del repo en el árbol (`target/audit-venv` no existe; el `python` del PATH importa vantadb 0.9.0 instalado, no el fuente 0.10.0), por lo que el cierre se apoya en la corrida del revisor.
