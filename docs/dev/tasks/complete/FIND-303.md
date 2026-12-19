---
title: "FIND-303: transporte de sync y merge (corte 3d) — endpoint HTTP de merge + tool MCP memory_merge"
kind: task
status: in-progress
description: "El merge multi-escritor se expone por HTTP (POST /api/v2/records/merge) y MCP (memory_merge) como glue sobre merge_record, con test de convergencia; transporte del event-log y vector clocks quedan en la épica"
id: FIND-303
---

# FIND-303: transporte de sync y merge (corte 3d) — endpoint HTTP de merge + tool MCP `memory_merge`

## Metadata
- **Plan file:** [2026-12-18-backlog-codigo-workspace-7.md](../plans/2026-12-18-backlog-codigo-workspace-7.md) (Task 7)
- **Fuente:** fila FIND-303 del plan (wave 2) — Backlog al inicio del lote
- **Esfuerzo:** 🔴 2-3sem (fila) · **corte de esta tarea: 3d** (Appetite)
- **Prioridad:** 🟡 Media
- **Tipo:** Mixto (Rust core/server + MCP)
- **Turns estimados:** 20-30
- **Medición:** `rg -n "fn merge_record" src/sdk/api/memory.rs` → `3292: pub fn merge_record(...)` (la fila del plan decía 3229; el símbolo existe, la línea derivó) · `rg -n "vector_clock|VectorClock|crdt" src` → 0 código
- **Creado:** 2026-12-18T00:00
- **last-synced:** 2026-12-18T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (el Paso 0 del plan las resolvió; las decisiones de shape quedan en `## Spec`)
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/server/router.rs` (registro de ruta) · `src/server/routing.rs` (fachada de re-export) · `src/server/middleware.rs` (RBAC por path/body) · `vantadb-mcp/src/handlers/tools.rs` (dispatch MCP) · `docs/api/openapi.yaml` + `docs/api/MCP.md` + `skills/vantadb-mcp/SKILL.md` (gates de paridad) |
| Callees | `Embedded::merge_record` → `merge_record_inner` → `resolve_merge` (política pura) → `put_record_exact_admitted` (transporte crudo con fsync vía `commit_record`) · `MemoryRecord` serde |
| Implicaciones | No cambia el write path `put`/import/WAL (merge es opt-in). La API pública gana `Serialize`/`Deserialize` en `MergeResult`/`MergeOutcome` (golden `tests/api/public-api.txt`). El perfil MCP `full` pasa de 88→89 tools listadas; los gates numéricos de `check_mcp_parity.mjs` y `check_openapi_parity.mjs` se mueven en el mismo PR. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos o vía codegraph verbatim):** `src/sdk/merge.rs` (152 L, codegraph verbatim) · `src/sdk/merge_tests.rs` (164 L) · `tests/multi_writer` → `tests/memory_multi_writer.rs` (337 L) · `src/server/routing.rs` (67 L) · `docs/dev/architecture/adr/ADR-0055-multi-writer-merge-lww.md` (138 L) · `.opencode/rules/api-contract.md` · `.opencode/rules/durability.md` · `.opencode/references/definition-of-done.md` · `tests/api/public_api.rs` (331 L) · Apéndice V de `clean-code-clean-architecture.md`
- **Leídos por sección + grep (grandes):** `src/sdk/api/memory.rs` (`merge_record` :3292-3399, `put` :1901, `put_one_with_frame` :1458, `insert_one_internal` :1638) · `src/server/handlers.rs` (imports :1-36, `records_put` :241, `import_v2` :888, tests CAS :1954+) · `src/server/router.rs` (:150-369) · `src/server/middleware.rs` (:225-364) · `src/server/state.rs` (:430-545, tests :656+) · `vantadb-mcp/src/handlers/tools.rs` (annotations :19-84, tools/list :89-200, perfiles :1360-1604, dispatch `memory_put` :1719, `parse_memory_input` :4430, tests :5704+) · `vantadb-mcp/src/handlers/resources.rs` (:37, :88, :91-110) · `docs/api/MCP.md` (:255-404) · `docs/api/HTTP_API.md` (:300-444) · `docs/api/openapi.yaml` (:300-479, :2115, :2366)
- **Archivos referenciados hacia dentro (imports/deps):** `src/sdk/mod.rs:28` re-exporta `MergeOutcome, MergePolicy, MergeResult`; `src/server/routing.rs:39-48` re-exporta cada handler; `vantadb-mcp/src/lib.rs:52` re-exporta `handle_tools_list`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg "merge_record" src tests docs` → `src/sdk/api/memory.rs` (def/uso), `tests/memory_multi_writer.rs` (11 tests), `docs/api/EMBEDDED_SDK.md:76,115,126,130`; `rg "records_put" src/server` → `router.rs:211`, `routing.rs:44`, handlers tests; `rg "profile_allowed_tools"` → `tools.rs` (def, `handle_tools_list`, `listed_tool_count`, tests), `scripts/check_mcp_parity.mjs`.
- **Veredicto impacto:** medio. Se agrega superficie (ruta + tool + traits serde) sin tocar la semántica existente de merge/put/WAL. Los riesgos de breaking están en los gates numéricos de paridad (docs) y en el golden de API pública, no en runtime.

## Contrato

`cargo nextest run --profile audit -p vantadb --test memory_multi_writer` pasa y el comportamiento específico es: `POST /api/v2/records/merge` acepta un `MemoryRecord` completo y devuelve un `MergeResult` no silencioso (`outcome`/`conflict`/`winner_updated_at_ms`), una secuencia de escrituras permutada converge al mismo registro final, y la tool MCP `memory_merge` produce el mismo resultado vía `Embedded::merge_record` (sin reimplementar la política en el binding). Gates: `node scripts/check_openapi_parity.mjs` + `node scripts/check_mcp_parity.mjs` verdes.

## Spec (SDD — feature-add: símbolos públicos nuevos)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Body HTTP del merge | A) `MemoryRecord` completo — la forma que ya acepta `import_records` (`handlers.rs:905`) y devuelve `GET /records/{ns}/{key}` / B) `MemoryInput` + `updated_at_ms` — más cómodo de escribir a mano, pero pierde campos y obliga a re-mapear | A | ✅ decidido-por-evidencia: `import_v2` ya toma `Vec<MemoryRecord>`; ADR-0055 §7 exige que el transporte lleve registros completos; sync = GET de origen → POST de destino sin transformación (ref: `handlers.rs:905`, `sdk/types/record.rs:448`) |
| 2 | Respuesta HTTP | A) `200 OK` + `MergeResult` serializado siempre — la decisión ES el payload (`inserted`/`updated`/`stale_rejected`/`already_current`) / B) `201` en insert, `200` en update, `409` en conflicto | A | ✅ decidido-por-evidencia: el conflicto es un resultado declarado, no un error HTTP (ADR-0055 §4: "nunca silencioso", el perdedor queda señalado); un 409 obligaría al cliente a parsear el body del error |
| 3 | Forma de la tool MCP | A) `record` = objeto `MemoryRecord` (misma forma que HTTP) / B) args planos tipo `memory_put` + `updated_at_ms` | A | ✅ decidido-por-evidencia: B exige un mapeo `MemoryInput → MemoryRecord` en el binding que duplicaría la construcción de `insert_one_internal` (`memory.rs:1750-1774`) y perdería campos de forma silenciosa; A es glue puro: deserializar → `merge_record` → serializar |
| 4 | Perfil MCP donde se lista | A) solo `full` (array nuevo en el brazo `Full`) / B) `memory` (25 tools: rompe el tope declarado ≤24 y propaga a `agent` 41→42 y `dev` 40→41, sobre el cap ~40 de Cursor) | A | ✅ decidido-por-evidencia: `memory_tools` alimenta los 4 perfiles restantes (`tools.rs:1392-1420`); el merge es una primitiva de sync, no CRUD diario |
| 5 | Serialización del resultado | A) derivar `Serialize`/`Deserialize` en `MergeResult`/`MergeOutcome` (`src/sdk/merge.rs`) — fuente única, ambos bindings la usan / B) structs wire locales en `handlers.rs` y `tools.rs` — sin cambio de API pública, pero duplica el mapeo de `outcome` en dos plataformas | A | ✅ decidido-por-evidencia: B viola la fuente única de la política (el mapeo outcome→string debe vivir con el enum); A agrega impls de traits al golden `public-api.txt` (deuda declarada si no corre el job nightly) |
| 6 | RBAC de la ruta nueva | A) registrar `/api/v2/records/merge` como body-namespace route y excluir `merge` de la extracción path-namespace / B) dejarla: `extract_namespace` toma `merge` como namespace (`state.rs:453-459`) y el chequeo de body nunca corre | A | ✅ decidido-por-evidencia: B es fail-open (un rol scoped de `merge` pasaría el filtro y el namespace real del body no se chequea); A es el mismo tratamiento que `batch` (`state.rs:456`) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. `resolve_merge` es la ÚNICA política de merge: el handler HTTP y la tool MCP llaman `Embedded::merge_record`; no re-deciden ni comparan contenido.
  2. No ackear antes del commit durable: la respuesta sale recién después de `merge_record` → `put_record_exact_admitted` → `commit_record` (WAL + fsync). El handler `await`ea `run_db_op`.
  3. El write path `put`/`put_batch`/import/WAL queda byte-idéntico (merge es opt-in).
  4. El perdedor de un empate NO se persiste (límite ADR-0055): la señal es `conflict=true`, nunca un descarte silencioso.
  5. Skew de reloj de pared puede invertir el orden causal (ADR-0055 límite 1) — se documenta, no se "arregla" con heurísticas en el binding.
  6. `put` concurrente vs `merge` sobre la misma clave está fuera de cobertura v1 (ADR-0055 límite 4); `merge_lock` serializa merge-vs-merge.
  7. Una DB `read_only` rechaza el merge con el error tipado (`check_read_only` en `merge_record_inner`).
  8. La ruta queda detrás de auth/RBAC/timeout como el resto de `/api/v2/records*`.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --test memory_multi_writer` · `cargo nextest run -p vantadb --lib -E 'test(server)'` · `cargo nextest run -p vantadb-mcp` · `cargo fmt --check` · `cargo clippy -p vantadb --all-targets -- -D warnings` · `cargo clippy -p vantadb-mcp --all-targets -- -D warnings` · `node scripts/check_openapi_parity.mjs` · `node scripts/check_mcp_parity.mjs`
- **Deuda pendiente:** bindings Python/WASM/TS de `merge_record` (0 hoy), transporte del event-log con receptor (`wal_shipping.rs` sigue push unidireccional), vector clocks, conflict log del perdedor, golden `public-api.txt` si no corre el job nightly.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-303: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | SIGUIENTE tarea del plan (wave 2: FIND-1107) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Deuda registrada (≤0, justificada en Notas)

- Deuda nueva: ninguna deuda de código (la ruta y la tool son aditivas y documentadas).
- Deuda registrada: los bindings Python/WASM/TS de merge quedan para la épica (FIND de la fila); `skills/vantadb-mcp` en `.opencode/` sigue con conteos viejos (drift pre-existente, requiere Gate H y commit en configOpencode); `vantadb-mcp/README.md` tiene una tabla de familias desactualizada desde antes de esta tarea (NOTICED BUT NOT TOUCHING).
- Pago: se elimina el agujero RBAC fail-open de la ruta de merge al registrarla como body-namespace route. Golden `public-api.txt` regenerado con el nightly pinneado (`VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01`): diff = 16 líneas, exactamente los 4 impls serde de `MergeOutcome`/`MergeResult` en sus dos listados (`sdk` y raíz).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable: tests de convergencia HTTP + MCP verdes; `memory_multi_writer` sigue verde; fmt/clippy/nextest del crate; gates de paridad de docs verdes |
| **Commit** | Commit atómico, conventional (`feat:`), `git diff` limpio, vía `dev-tools/git-commit-isolated.ps1` con `-ExpectPresent` |
| **Release** | N/A (sin release en esta tarea) |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest)
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP):** campaign-executor (flujo del task system) · source-driven-development (verificar contratos en código real) · security-and-hardening (frontera de confianza HTTP/MCP nueva) · incremental-implementation (slices) · test-driven-development (RED primero) · doubt-driven-development (revisión adversarial de cierre) · progreso (cierre) · context-engineering cubierta por el prompt base del worker.

## Investigation Notes
- `merge_record` ya valida namespace/key/metadata/vectores/confidence/ventana de validez y corre la admisión proof-of-write ANTES de mutar (`memory.rs:3308-3342`); el binding no debe duplicar esas validaciones, solo las de frontera del transporte.
- `MergeResult`/`MergeOutcome` hoy no son serde (`merge.rs:54-82`) → el endpoint necesita derivarlas.
- `extract_namespace` trata cualquier segmento único bajo `/api/v2/records/` como namespace salvo `batch` (`state.rs:453-459`) → `merge` sin registrar quedaría fail-open.
- `MemoryRecord` ya es `Serialize`/`Deserialize` con defaults para campos v2 (`record.rs:447-523`), y `u128_serde` acepta string decimal o número.
- El gate de OpenAPI compara paths+methods de TODOS los routers Rust contra `docs/api/openapi.yaml` (`scripts/check_openapi_parity.mjs:2-14`).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% (8/8 steps ✅) |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica: superficie HTTP/MCP nueva que acepta input de usuario y escribe en storage. Frontera: body JSON deserializado con topes de body (1 MB `DefaultBodyLimit`), validaciones del core en `merge_record`, RBAC namespace-scoped. Checklist de `security-and-hardening` aplicada en el step de RBAC; sin dependencias nuevas.
- [ ] **PERFORMANCE** — no aplica: no toca hot paths (merge es opt-in, un lock por operación, sin cambios en `resolve_merge` ni en `put`). Justificado.

## Steps

### Step 1: RED — test de convergencia del endpoint HTTP
- **Archivos:** `src/server/handlers.rs` (módulo `tests`)
- **Acción:** escribir el test que: arma `ServerState` (patrón `f685_*`), postea una write set en orden directo e inverso sobre dos DBs, llama `records_merge` y verifica (a) convergencia del registro final (payload + `updated_at_ms`), (b) que el empate temporal reportó `conflict` en ambos órdenes, (c) que una escritura stale devuelve `StaleRejected` (no silencio). Falla por compilación: `records_merge` no existe.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features server --lib -E 'test(records_merge)'` → RED estructural (E0425; ver Notas: `server` es feature-gated y el primer run del lote fue GREEN con 11/11).
- **Estado:** ✅ COMPLETED

### Step 2: GREEN wire — serde en `MergeResult`/`MergeOutcome`
- **Archivos:** `src/sdk/merge.rs`, `src/sdk/merge_tests.rs`
- **Acción:** derivar `Serialize`/`Deserialize` en `MergeOutcome` (con `#[serde(rename_all = "snake_case")]`) y `MergeResult`; test unitario de round-trip JSON y del nombre snake_case de cada variante.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge_result_wire)'` → ✅ en el lote
- **Estado:** ✅ COMPLETED

### Step 3: GREEN HTTP — handler + ruta
- **Archivos:** `src/server/handlers.rs`, `src/server/router.rs`, `src/server/routing.rs`
- **Acción:** `records_merge(State, Json<MemoryRecord>) -> Response` que llama `run_db_op(.. db.merge_record(record))` y responde `Json(MergeResult)`; ruta `POST /api/v2/records/merge` en el grupo protegido; re-export en la fachada.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features server --lib -E 'test(records_merge)'` → ✅ 3/3 (incluye convergencia por permutación, conflicto bimodal y stale no silencioso)
- **Estado:** ✅ COMPLETED

### Step 4: RBAC fail-closed de la ruta
- **Archivos:** `src/server/state.rs` (tests incluidos)
- **Acción:** excluir `merge` de la extracción path-namespace; registrar la ruta en `is_body_namespace_route` y leer `namespace` top-level en `body_namespaces_for_route`; tests de ambos.
- **Verify:** `cargo nextest run -p vantadb --features server --lib -E 'test(body_namespaces) or test(extract_namespace)'` → ✅ en el lote
- **Estado:** ✅ COMPLETED

### Step 5: docs HTTP (paridad)
- **Archivos:** `docs/api/openapi.yaml`, `docs/api/HTTP_API.md`
- **Acción:** path `/api/v2/records/merge` (post, request `MergeRecordInput`, response `MergeResult` schema) + sección, tabla RBAC y fila de ruta en HTTP_API.md.
- **Verify:** `node scripts/check_openapi_parity.mjs` → ✅ `Parity OK` (42 paths); YAML completo parseado con PyYAML.
- **Estado:** ✅ COMPLETED

### Step 6: MCP `memory_merge`
- **Archivos:** `vantadb-mcp/src/handlers/tools.rs`, `vantadb-mcp/src/handlers/resources.rs`, `vantadb-mcp/tests/{mcp_tests,adr_bugfix_mcp_tests}.rs`
- **Acción:** definición del tool (`record` objeto requerido, annotations, `additionalProperties:false` top-level), dispatch → `Embedded::merge_record` con guards de frontera (identifier/payload/vector-dim), perfil `full` (array `sync_tools` en el brazo Full), catálogo `vanta://tools/catalog`; test de dispatch (insert + stale + conflicto).
- **Verify:** `cargo nextest run --profile audit -p vantadb-mcp` → ✅ 382 passed, 1 skipped
- **Estado:** ✅ COMPLETED

### Step 7: docs MCP (paridad)
- **Archivos:** `docs/api/MCP.md`, `skills/vantadb-mcp/SKILL.md`, `scripts/check_mcp_parity.mjs`, `docs/api/EMBEDDED_SDK.md`
- **Acción:** fila `memory_merge` en Core Tools + conteos derivados (89 listed / 104 defined / 95 listable / 106 reachable, Core 59/53/6) y lo mismo en SKILL.md (incluida la tabla de grupos); `computeProfiles` del gate modela el array `sync_tools`; sección de merge de EMBEDDED_SDK cita las superficies HTTP/MCP.
- **Verify:** `node scripts/check_mcp_parity.mjs` → ✅ `Parity OK` (--self-test 11 assertions OK)
- **Estado:** ✅ COMPLETED

### Step 8: verify + review + commit
- **Acción:** verify full del contrato; review adversarial por `vanta-review` (agente distinto, P2-01); Gate D/V/C; commit local por `git-commit-isolated.ps1`.
- **Verify:** los comandos de `## Invariantes de dominio` + `## Contrato`.
- **Estado:** ✅ COMPLETED

## Dependencias
- FIND-280 (wave 1, `src/sdk/api/memory.rs`) — completada.
- FIND-301 (wave 5, `src/server/router.rs`) — corre después; esta tarea no toca RBAC de acciones (solo registra la ruta nueva en el path/body de namespace).

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador.

- **Revisor:** `vanta-review` (tier adversarial: el diff toca `src/sdk/**` + `src/server/**` + `vantadb-mcp/**`) — sub-agente en sesión fresca, contexto distinto al implementador.
- **Premisa (H-07):** `rg -n "fn merge_record" src/sdk/api/memory.rs` → `3292` (existe; la fila decía 3229, línea derivada) · `rg -n "vector_clock|VectorClock|crdt" src` → 0 hits. Re-ejecutada por el revisor.
- **Enfoque:** correcto para el corte: el endpoint HTTP y la tool MCP son adapters delgados sobre `Embedded::merge_record` (la política `resolve_merge` no se reimplementa), el registro viaja completo como `MemoryRecord` (coherente con import/GET) y el perfil `full`-only respeta el tope ≤24 de `memory`. Alternativas evaluadas por el revisor: ninguna mejor propuesta dentro del corte.
- **Cómo se probó:** el revisor re-ejecutó (no auto-reporte): premisa H-07 (`fn merge_record` → 3292; `vector_clock|VectorClock|crdt` → 0; bindings → 0; ruta ausente en HEAD) · `memory_multi_writer` 11/11 · server lib `records_merge` 3/3, `body_namespaces` 6/6, `extract_namespace` 1/1 corridos directo sobre el binario compilado · `vantadb-mcp --lib memory_merge` 2/2 · `check_mcp_parity.mjs` y `check_openapi_parity.mjs` exit 0 · `gen-index.mjs --check` (rojo en ronda 1 → exit 0 tras regenerar). No re-corrió: suite completa `vantadb-mcp`, clippy/fmt completos, ni el nightly del golden.
- **Checklist anti-hábitos tóxicos:** ✅ no inventó salidas (todo lo citado lo re-midió) · ✅ no se saltó clarificación (surfaceó 2 bloqueantes con evidencia) · ✅ no declaró done sin verificar · ✅ no ignoró fallos (gen-index rojo lo reportó como bloqueante) · ✅ no hizo un solo intento de búsqueda · ✅ no presentó supuestos como evidencia · ✅ no reintentó en bucle · ✅ pasos conectados al objetivo · ✅ no degradó chequeos de seguridad (revisó RBAC de la ruta) · ✅ paradas explícitas · ✅ cobertura SDP razonable (Rust+MCP+docs).
- **Ronda 1 (2026-12-19):** ❌ cambios requeridos por `vanta-review` (sesión fresca). Disposición:
  1. `docs-index` rojo por el task file nuevo → **arreglado**: `gen-index --write` (docs/index.md + llms.txt al commit), `--check` exit 0.
  2. `record` schema MCP insuficiente vs serde → **arreglado**: properties + `required` de los 10 campos que serde exige + test mecánico `memory_merge_record_schema_matches_serde_requirements`.
  3. Afirmaciones "created_at_ms/version se re-derivan" → **arreglado**: solo `node_id` se re-deriva; el resto es bookkeeping del store (docs y descripción del tool corregidas). Normalizar `version` en insert/update queda como follow-up de core (no en este corte).
  4. `skills/vantadb-mcp/references/api-reference.md` stale → **mitigado**: se deja de llamar "single source of truth" en SKILL.md; completar la referencia es deuda (estaba 1 listed/10 defined atrás antes de esta tarea).
  5. Wording "full profile only" → **arreglado**: "listed only in `full`; callable in `brain` via `tools/call`".
  6. Bookkeeping del task file → **arreglado** (contadores + este registro).
- **Ronda 2 (2026-12-19):** ✅ **approve** por `vanta-review` (misma sesión fresca, re-ejecutó `gen-index --check` exit 0, `check_mcp_parity` exit 0, `check_openapi_parity` exit 0 y `nextest -p vantadb-mcp --lib -E 'test(memory_merge)'` 2/2; los 6 hallazgos de ronda 1 quedaron cerrados). Residual no bloqueante (suggestion) cerrado en este changeset: el test del schema ahora asserta `required` == exactamente los 10 campos (bidireccional).
- **Veredicto:** ✅ approve

## Notas
- Corte único de 3d: endpoint + tool MCP. **Fuera de alcance (épica):** receptor del event-log (`wal_shipping.rs:149-189` es push unidireccional), vector clocks (0 código), conflict log del perdedor, bindings Python/WASM/TS. En `wal_shipping.rs` no se escribe nada: el receptor del event-log es exactamente lo que queda fuera.
- La fila del plan y el Backlog los actualiza el orquestador al cerrar la wave (no se tocan acá: ficheros compartidos entre carriles, FIND-792/FIND-753).
- `MergeResult`/`MergeOutcome` ganan impls serde: golden `tests/api/public-api.txt` regenerado con el nightly pinneado (diff revisado: solo los impls serde).
- **RED estructural:** `src/server` está gateado por `#[cfg(feature = "server")]` (`src/lib.rs:163-164`) y el perfil audit no activa esa feature, así que el test de convergencia no compila hasta correr con `--features server`. No puede pasar sin el endpoint (llama `records_merge` directamente): el primer run ejecutable es el del verify del cierre.
- **Context Save Point (2026-12-19):** steps 1-7 ✅. Verify del lote: server lib 11/11 (convergencia HTTP incluida), `memory_multi_writer` 11/11, `vantadb-mcp` 382 passed/1 skipped, clippy limpio ambos crates, gates de paridad OpenAPI/MCP verdes, golden `public-api.txt` regenerado con el nightly pinneado (diff = solo impls serde). Review P2-01 #1 devolvió cambios requeridos (2 bloqueantes + 2 deudas + 2 sugerencias) y los fixes ya están aplicados: índice de docs regenerado, `record` schema completo contra serde con test mecánico, afirmaciones `created_at_ms`/`version` corregidas, referencia stale desmarcada como "single source of truth", wording `full`-listed, contadores. Pendiente: re-run del test filtrado de MCP + re-review + commit.
