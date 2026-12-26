---
title: "FIND-305: sharing en server/MCP y recall por grant"
kind: task
status: completed
description: "Gate por asset en records get/put/batch/merge y post-filtro de search para identidades User, superficie de gestión /api/v2/sharing/* con gate admin RBAC, y RecallConfig::enforce_grants opt-in en read_scoped_records; EXE-07 post-1.0 documentado"
id: FIND-305
---

# FIND-305: sharing en server/MCP y recall por grant

## Metadata
- **Plan file:** docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md (Task 16, wave 6)
- **Fuente:** Backlog.md fila `FIND-305` (origen MEMG-16, stop L1676 2026-10-05)
- **Esfuerzo:** 🟠 1-2sem (Appetite 3d)
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (SDK + server HTTP + vanta-memory)
- **Turns estimados:** 20-30
- **Medición:** `rg -n "check_access|PermissionChecker" vanta-memory` → **0 matches** (exit 1, medido 2026-12-19) · `rg -n "EXE-07" --hidden -g '!.git'` → **10 líneas, todas referencias** (sin fila/tarea propia; medido 2026-12-19)
- **Creado:** 2026-12-19
- **last-synced:** 2026-12-19
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/server/router.rs` (rutas records/search/sharing), `vanta-memory` recall (MCP `memory_recall`, `pipeline_worker`), consumidores del SDK `Embedded::{share_asset,…}` |
| Callees | `PermissionChecker`/`EntityStore` (`src/entity/`), `StorageEngine`, `run_db_op` (`src/server/handlers.rs`), `problem_response` (`src/server/errors.rs`) |
| Implicaciones | Sin cambio de wire para `Transport`/`Service`: el gate por asset aplica SOLO a `AuthIdentity::User`. Rutas nuevas `/api/v2/sharing/*` (aditivas). `RecallConfig` gana un campo con `..Default` en todos los constructores existentes. `docs/api/{SHARING,HTTP_API}.md` requieren actualización (fuera de la zona exclusiva de esta tarea). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/api/sharing.rs` (505L), `src/server/state.rs` (780L), `src/server/router.rs` (493L), `vanta-memory/src/core/hooks/auto_recall.rs` (2149L), `src/entity/checker.rs` (343L), `src/server/middleware.rs` (591L), `src/server/errors.rs` (553L), `src/rbac.rs` (224L), `docs/api/SHARING.md` (166L), `.opencode/rules/{server-mcp,api-contract}.md`, `.opencode/references/{clean-code-clean-architecture.md §V,definition-of-done.md}`, `tests/rbac_namespace.rs` (914L), `src/server/cli_server_auth_tests.rs` (819L).
- **Archivos referenciados hacia dentro (imports/deps):** `sharing.rs` → `entity/checker.rs`, `entity/mod.rs`, `error.rs`; `router.rs` → `state.rs`, `handlers.rs`, `middleware.rs`, `errors.rs`, `rbac.rs`; `auto_recall.rs` → `vantadb::sdk::{Embedded, …}`, `l1_reader.rs`, `profile_sync.rs`.
- **Archivos que referencian a los editados (referencias entrantes):** `src/sdk/mod.rs` re-exporta sharing; `src/server/routing.rs` re-exporta router; `src/server/mod.rs` re-exporta state/router; `vanta-memory/src/core/hooks/mod.rs` re-exporta recall; `benchmarks/find928_recall_breakdown.rs`, `vantadb-python/src/lib.rs`, `vantadb/native/src/lib.rs` construyen `RecallConfig`.
- **Veredicto impacto:** **medio** — API pública aditiva (predicado + campo opt-in), rutas nuevas, sin cambio de comportamiento por defecto; el gate por asset solo se activa para identidades `User`.

## Contrato

"`cargo nextest run --profile audit -p vantadb --features server --lib sharing` y `-p vanta-memory recall` pasan; `cli_server_auth_tests` y `rbac_namespace` siguen verdes; y:
(a) `GET /api/v2/records/{ns}/{key}` y `POST /api/v2/records` bajo `AuthIdentity::User` responden 403 cuando `check_access` devuelve deny sobre un asset existente, y pasan cuando el asset no existe (no compartido) o el id no es compartible; `POST /api/v2/search` no devuelve records denegados;
(b) la gestión (`/api/v2/sharing/*`) exige gate admin (`User{is_system_admin}` o rol RBAC `Admin` del token, o el modo dev-insecure documentado) y expone share/member/grant/revoke/check;
(c) `RecallConfig::enforce_grants` (default `false`, byte-idéntico) filtra en `read_scoped_records` los records cuyo asset existente deniega `check_access`."

## Spec

> Decisiones resueltas por el prompt del orquestador + evidencia del código (question-gates.md §"Contenido válido", opción 2).

| # | Decisión | Alternativas (tradeoff) | Resuelto |
|---|----------|-------------------------|----------|
| D1 | ¿Qué identidades reciben el gate por asset en records? | A) todas (rompe `Transport`, clientes sin `user_id`) / B) solo `User` | ✅ B — `AuthIdentity::Transport` no porta principal; el prompt lo declara como mitigación del riesgo "deny por defecto rompe clientes" y `docs/api/SHARING.md:138-143` dice que el server ya resuelve `AuthIdentity` para `check_access` |
| D2 | Semántica cuando el asset no existe / id no compartible | A) deny (el recall/records se vacía: todo record no compartido desaparece) / B) "no compartido" = permitir | ✅ B — `check_access` devuelve `asset_not_available` (`checker.rs:136-141`) o `Error::Validation` (`sharing.rs:487-501`); el prompt exige "tratar Validation como 'no compartido', nunca romper el recall" y un deny de asset inexistente haría inútil el opt-in |
| D3 | Gate admin de la gestión | A) sin gate = auto-grant / B) `is_system_admin` para `User` + rol RBAC `Admin` para `Transport` + dev-insecure documentado | ✅ B — reusa el RBAC existente (`rbac.rs:64-75`), el modo dev-insecure es el override ya documentado en `middleware.rs:69-105` (FIND-1044); A está prohibido por el riesgo "gestión sin gate admin = auto-grant" |
| D4 | Forma de la respuesta 403 | A) reusar el reason del checker (oráculo de existencia: `not_team_member` vs `asset_not_available`) / B) 403 genérico + reason solo en audit | ✅ B — `SHARING.md:96-99` prohíbe el oráculo de existencia; `AuditEvent` ya es el canal server-side (`state.rs:386-392`) |
| D5 | Principal del gate en recall | A) identidad del caller (no existe: `AutoRecallParams` no la porta) / B) `record.user_id` (el único principal en el payload) | ✅ B — `MemoryRecord.user_id` viene del scoping del payload (`l1_reader.rs:312-322`); sin `user_id` no hay principal → no se chequea (documentado). La identidad del caller es EXE-07, post-1.0 |
| D6 | Coste del gate en recall | A) siempre / B) opt-in | ✅ B — "coste por record → opt-in"; precedente `core_search`/`min_confidence` (`auto_recall.rs:321-336`) |
| D7 | Cascada multi-agente EXE-07 | A) implementarla ahora / B) solo documentar | ✅ B — MGR-13.md:29 la declara post-1.0; el prompt: "post-1.0 → solo documentar" |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `RecallConfig::default()` sigue produciendo un recall **byte-idéntico** (el gate es `false` por defecto).
  - `Transport`/`Service` nunca reciben 403 por sharing en records/search (contrato HTTP pre-existente intacto).
  - Un deny por asset nunca devuelve ni escribe el record (sin oráculo de existencia).
  - La gestión de sharing nunca es alcanzable sin gate admin.
  - `read_scoped_records` nunca falla por un id no compartible (Validation = "no compartido").
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --features server --lib sharing` · `cargo nextest run --profile audit -p vantadb --features server --test rbac_namespace` · `cargo nextest run --profile audit -p vanta-memory recall` · `cargo fmt --check` · `cargo clippy -p vantadb --features server --all-targets -- -D warnings`
- **Deuda pendiente:** docs/api (SHARING/HTTP_API/MCP) y los tools MCP de gestión de sharing quedan fuera de la zona exclusiva → delegar; ADR formal de la política 403 pendiente (redactado en §Notas).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente |
|------------------------|-----------|
| `activeGoal` | FIND-305: server/MCP exponen sharing con gate admin y el recall opt-in respeta grants |
| `lastAction` | (se actualiza por step) |
| `result` | PARTIAL → OK al cerrar |
| `nextAction` | Step 1: predicado de política en sharing.rs |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea del plan (wave 6: FIND-304) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Deuda registrada (≤0, justificada en Notas) | Sin deuda
→ Sin deuda nueva: el gate es opt-in y no cambia defaults; el seaming de middleware en `router.rs` (en vez de `middleware.rs`/`handlers.rs`) queda documentado como decisión de zona.

**Residual declarado (nit del review R2, no blocking):** `record_path_target` no tiene test directo del camino negativo (el pre-check de segmentos que deja fuera `/records`, `/batch`, `/merge`, `/versions`, `/quarantine`); el camino positivo (decode idéntico al handler) sí está cubierto e2e (`record_get_gate_decodes_like_the_handler`). Upgrade: un test por cada path no gateado cuando se amplíe el slice.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable + `sharing` / `rbac_namespace` / `cli_server_auth_tests` / `vanta-memory recall` verdes + fmt/clippy |
| **Commit** | Commit atómico local vía `dev-tools/git-commit-isolated.ps1` con `-ExpectPresent`, conventional commit, sin push |
| **Release** | N/A (no publica; el plan lo declara `Release N/A`) |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest) — MCP de Rust deshabilitados por default
- `codegraph_codegraph_explore` / `codebase-memory-mcp_*` (blast radius; hecho en DISCOVERY)

**Skills cargadas (SDP v3):** `campaign-executor` (base), `progreso` (base), `ponytail` (base, activo), `source-driven-development` (verificar APIs antes de implementar), `doubt-driven-development` (trust boundary), `incremental-implementation` (BUILD), `test-driven-development` (BUILD), `context-engineering` (BUILD). `pinned: []`.

## Investigation Notes

- **Paso 0 del prompt re-medido:** sharing solo SDK (`sharing.rs:162-462`, 8 ops, 10 tests en `sharing_tests.rs`); 0 exposición server/MCP (`rg` sin hits fuera de tests/docs); `AuthIdentity` resuelto en `state.rs:328-346` e insertado en extensions por `middleware.rs:405` pero ningún consumidor de records/search lo lee; recall sin ACL (`auto_recall.rs:776-816` filtra scope labels + `InjectionPolicy`); `RecallConfig` (`auto_recall.rs:306`) sin campo de grant; la fila `EXE-07` no existe (10 referencias, ninguna fila).
- **Punteros stale confirmados:** `state.rs:294-311` hoy es `AuthState.audit` (no el resolve); `middleware.rs:178-180` es el 401 genérico (la "intención" de autorizar vive en `router.rs:197-207` + `middleware.rs:405`).
- **Restricción de zona:** `handlers.rs` y `middleware.rs` NO están en la zona exclusiva (este último es de FIND-304, misma wave). Por eso el gate se implementa como `route_layer` en `router.rs` (dueño de la topología) reusando `run_db_op` (`pub(crate)` en `handlers.rs`) y `problem_response` (`errors.rs`) sin editarlos.
- **MCP:** los tools MCP de gestión viven en `vantadb-mcp` (fuera de zona). La parte MCP del contrato queda cubierta por el camino de recall de vanta-memory (que es el que consumen los tools MCP) y la exposición de tools se delega/documenta como pendiente.
- **EXE-07:** post-1.0 (`MGR-13.md:29`); esta tarea solo documenta la frontera (contención mínima = revocación next-access, ya existente).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 6 steps |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — toca trust boundary (auth/ACL, HTTP). Checklist `security-and-hardening`: input validado en la frontera (ids/DTOs parseados con 422), sin oráculo de existencia (403 genérico), fail-closed en gestión, sin secretos en audit, `check_access` corre el checker allow-only existente (sin reimplementar). Riesgo residual: TOCTOU check→read (ineliminable en proceso único; la revocación es next-access).
- [x] **PERFORMANCE** — el coste por record existe solo con identidad `User` (gate por asset) y en recall solo con `enforce_grants=true`; batches en un único `spawn_blocking` para search. Sin regresión en el camino por defecto (0 llamadas nuevas). Baseline: no aplica bench formal (sin cambio de hot path por defecto).

## Steps

### Step 1: Predicado de política en sharing.rs (TDD) ✅
- **Archivos:** `src/sdk/api/sharing.rs`
- **Acción:** `pub fn recall_visible(&PermDecision) -> bool` (allow o `asset_not_available`), docs de módulo actualizadas (superficie server, recall, EXE-07 post-1.0), módulo inline de tests (no se toca `sharing_tests.rs`, fuera de zona).
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib sharing` → 14/14 ✅
- **Estado:** ✅ COMPLETED

### Step 2: Gate opt-in en read_scoped_records (TDD) ✅
- **Archivos:** `vanta-memory/src/core/hooks/auto_recall.rs`
- **Acción:** `RecallConfig::enforce_grants: bool` default `false`; `read_scoped_records` recibe el flag y filtra con `check_access` por record (principal `record.user_id`, `agent_id` opcional); `Validation`/`asset_not_available` = no compartido; tests inline end-to-end.
- **Verify:** `cargo nextest run --profile audit -p vanta-memory enforce_grants` → 3/3 ✅
- **Estado:** ✅ COMPLETED

### Step 3: DTOs + predicado admin en state.rs (TDD) ✅
- **Archivos:** `src/server/state.rs`
- **Acción:** DTOs owned de las 6 operaciones de gestión + `sharing_admin_allowed(identity, auth, bearer)`; tests inline.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features server --lib sharing_admin` → 4/4 ✅
- **Estado:** ✅ COMPLETED

### Step 4: Endpoints de gestión con gate admin (TDD) ✅
- **Archivos:** `src/server/router.rs`
- **Acción:** 6 rutas `POST /api/v2/sharing/*` + `sharing_admin_middleware` + handlers thin sobre `run_db_op`; deny auditado; tests inline con `tower::ServiceExt::oneshot`.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features server --lib server::router` → 16/16 ✅ (los 9 nuevos cubren gate admin, endpoint access, gate por asset en get/put/batch, post-filtro de search, parsers y path target)
- **Estado:** ✅ COMPLETED

### Step 5: Gate por asset en records get/put + post-filtro de search (TDD)
- **Archivos:** `src/server/router.rs`
- **Acción:** `record_access_middleware` (solo `User` no-admin): GET record → `check_access(read)`, PUT/batch/merge → body buffer/restore + `check_access(write)` all-or-nothing, deny → 403 genérico + audit; POST search → post-filtro de la respuesta JSON por record. Tests inline.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features server --lib server::router` → 16/16 ✅ (mismo binario que el step 4: `record_get_is_gated_for_user_identities`, `record_put_is_gated_for_user_identities`, `record_search_post_filters_denied_hits`)
- **Estado:** ✅ COMPLETED

### Step 6: Verify full + cierre
- **Archivos:** todos los de la zona
- **Acción:** fmt/clippy/nextest de los 4 targets del DoD, re-medición H-02, DoD checklist, review por agente distinto (P2-01), commit local aislado.
- **Verify:** fmt ✅ · clippy (vantadb+server / vanta-memory) ✅ · `server::` 134/134 ✅ · `rbac_namespace` 28/28 ✅ · `sharing` 14/14 ✅ · `vanta-memory` 835/835 (2 skipped pre-existentes) ✅ · review P2-01 R2 ✅ APPROVE
- **Estado:** ✅ COMPLETED

## Verificación ejecutada (2026-12-19)

| Comando | Resultado |
|---------|-----------|
| `cargo fmt --check` | ✅ 0 diffs |
| `cargo clippy -p vantadb --features server --all-targets -- -D warnings` | ✅ 0 warnings |
| `cargo clippy -p vanta-memory --all-targets -- -D warnings` | ✅ 0 warnings |
| `cargo nextest run --profile audit -p vantadb --features server --lib server::` | ✅ 133/133 (incluye `server::routing::auth_tests` = cli_server_auth_tests, state, router, ttl, quarantine) |
| `cargo nextest run --profile audit -p vantadb --features server --test rbac_namespace` | ✅ 28/28 |
| `cargo nextest run --profile audit -p vantadb --lib sharing` | ✅ 14/14 |
| `cargo nextest run --profile audit -p vanta-memory` | ✅ 835/835 (2 skipped pre-existentes) |
| `pwsh scripts/validate-docs-coverage.ps1` | ❌ fuera de zona: gaps pre-existentes de `src/config.rs` (campos de otro carril), `src/error.rs` (`AdmissionRejected`) y drift del espejo de skills. `src/sdk/api/sharing.rs` no reporta gaps nuevos. |
| `pwsh dev-tools/ocr-review.ps1 -Format json` | ✅ advisory generado (input del reviewer) |

**H-02 re-medición (premisa):** `rg -n "check_access|PermissionChecker" vanta-memory` → 0 al inicio → **2 al cerrar** (doc de `enforce_grants` + la llamada `db.check_access` en `grant_allows`) = el delta es la entrega de esta tarea, no una premisa refutada. `rg -n "EXE-07"` → 10 líneas al inicio → 19 al cerrar, todas referencias (plan, docs, avance, task files) y ninguna fila/tarea propia: sigue sin existir EXE-07 como tarea → post-1.0, solo documentado.

## Dependencias
- FIND-301 (wave 5, `router.rs`) — cerrada (`4b14a1af2`).

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** vanta-review (subagente, sesión distinta; contexto ≠ autor)
- **Premisa (H-07):** confirmada — `git grep check_access|PermissionChecker HEAD -- vanta-memory` → 0 (baseline intacto en HEAD); árbol actual: 2 hits = entrega de esta tarea. `rg EXE-07` → solo referencias, sin fila.
- **Enfoque:** aceptado el gate por asset en middleware para `User`, la gestión `/api/v2/sharing/*` con gate admin y `enforce_grants` opt-in. Rondas: **R1 ❌ REQUEST CHANGES** (2 blocking) → corregido → **R2** (ver abajo).
- **Cómo se probó:** R1 re-corrió fmt/clippy (0), `server::` 134, `rbac_namespace` 28, `sharing` 22, `auth_tests` 27, `vanta-memory` 835 — todo verde, y verificó que los tests nuevos discriminan salvo para los hallazgos 1/2/3/7.
- **R1 blocking resueltos:**
  1. ✅ Decode del path: el gate ahora usa el extractor `Path` de axum sobre la request (mismo decoder por construcción que el handler) en vez de `simple_url_decode` (query-param: `+`→espacio, Latin-1). Tests nuevos `record_get_gate_decodes_like_the_handler` (`a+b`, `caf%C3%A9` → 403).
  2. ✅ `dev_insecure` ahora exige `token_role_map.is_empty()` (misma condición que `auth_middleware`). Tests nuevos en `sharing_admin_follows_the_documented_dev_insecure_mode_only`.
- **Non-blocking reconciliados:** (4) aplicado `sanitize_key(&record.id)` en el gate de recall · (5) pool permit en `asset_gate`/`filter_search_page` (R-2) · (6) cap de respuesta 64 MB documentado · (7) `json_str` ya no trimea (valor crudo, solo rechaza blank) · (3) **declinado con razón**: un principal no-compartible no puede poseer grants (todas las claves de sharing rechazan el mismo charset) → "no compartido" es la única semántica representable; en server el principal lo genera el core ([a-z0-9-]) · (8) `/list`, `/export`, `/import`, `/versions`, `/quarantine`, delete documentados como fuera del slice · (9) MCP wiring pendiente (fuera de zona) · (10) archived = no compartido documentado en `permits_bulk_read` · (11) admin de `User` = `is_system_admin` (declarado) · (12) magic string documentado.
- **Veredicto:** ✅ R2 APPROVE (R1: REQUEST CHANGES → 2 blocking corregidos y re-verificados). Nit residual declarado en `## Deuda técnica`.

## Notas

- **Pendiente fuera de zona (delegar al orquestador):**
  1. `docs/api/{SHARING,HTTP_API,MCP}.md` (Regla 3: la superficie nueva `/api/v2/sharing/*`, la política 403 y `enforce_grants` deben documentarse en el mismo PR lógico; `docs/` no está en la zona de esta tarea).
  2. Tools MCP de gestión de sharing (`vantadb-mcp/src/handlers/tools.rs` + `handle_tools_list` + `docs/api/MCP.md`, R-5) y el wiring del flag `enforce_grants` en el handler MCP de recall: `vantadb-mcp` queda fuera de la zona.
  3. Regenerar `tests/api/public-api.txt` (HARD-01): `PermDecision::permits_bulk_read` es una adición de API pública que el job `public-api-snapshot` verá; regenerarlo AHORA contaminaría el golden con los cambios sin commitear de otros carriles (worktree compartido), así que debe hacerse cuando la wave cierre: `$env:VANTADB_PUBLIC_API_UPDATE="1"; cargo nextest run -p vantadb --test public_api --run-ignored ignored-only`.
  4. ADR de la política 403 (texto redactado abajo) en `docs/dev/architecture/adr/`.
  5. Fila `FIND-305` del Backlog y estado del plan file (los maneja `campaign_update_task_state` / `progreso`).
- **ADR pendiente (política 403, redactada para el owner):**
  - *Contexto:* `GET/POST /api/v2/records*` y `POST /api/v2/search` no evaluaban el ACL de sharing; `AuthIdentity` ya se resuelve para cada request.
  - *Decisión:* el gate por asset aplica solo a `AuthIdentity::User` (el único principal con `user_id`); `Transport`/`Service` conservan el contrato previo. Un deny sobre asset existente → 403 genérico; asset ausente o id no compartible → permitir. En recall el gate es opt-in (`enforce_grants`) y usa `record.user_id` como principal.
  - *Consecuencias:* clientes con user-key ven 403 donde antes veían datos si el ACL los deniega; sin user-key nada cambia. El recall no puede enforcar grants del caller hasta EXE-07 (post-1.0).
- **EXE-07 (cascada multi-agente):** post-1.0. Contención mínima actual: revocación next-access (ACL/membership) + frontera en `SHARING.md` §Containment. No se implementa aquí.
