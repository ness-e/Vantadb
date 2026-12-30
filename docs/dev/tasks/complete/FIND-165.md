---
title: "FIND-165: RFC 9457 problem+json en los 7 error builders del server HTTP"
kind: task
status: completed
description: "Los 7 builders de src/server/errors.rs emiten application/problem+json (type/title/status/detail/instance + code extension member) con status(e) y log_error intactos; los errores inline de handlers.rs migran al shape central; openapi.yaml/HTTP_API.md/ERROR_HANDLING.md al día. Wire breaking declarado (feat!)."
---

# FIND-165: RFC 9457 problem+json en los 7 error builders del server HTTP

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md](../plans/2026-12-17-backlog-codigo-workspace-6.md) (Task 26)
- **Fuente:** Backlog row (FIND-165) · decisión del owner 2026-09-27 (FIND-161, registrada en `ERROR_HANDLING.md:481-486`)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust + Docs (Mixto)
- **Turns estimados:** 15-25
- **Medición:** `rg -c 'problem\+json' src` → `0` (pre) / `8` (post) · `rg -n 'errors::' src/server | Measure-Object -Line` → `2` medido (el `18` del plan no reproduce bajo ningún scope; cifra stale, no load-bearing)
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-18T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 (6/6 steps)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/server/handlers.rs` (import único de `errors::` + errores inline), `src/server/routing.rs` (facade re-export), `vantadb-server/tests/server.rs` (parsing del 400 de code_index), `vantadb-server/tests/e2e.rs` (solo caminos de éxito), `src/server/router.rs` (rate-limit fallback, fuera de contrato) |
| Callees | `crate::Error` (`status`, `code`, `Display`), `crate::connection_pool::PoolError`, `axum::Json`/`IntoResponse`, `crate::metrics::record_vanta_error` (vía `log_error`) |
| Implicaciones | Wire breaking para clientes HTTP que parsean `success`/`error`/`data` (desktop, proxies) → `feat!`; `code` se conserva como extension member. `status(e)` y `log_error` no cambian. `middleware.rs`/`router.rs` (401/403/429/503) quedan legacy por estar fuera de esta zona → documentado. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/server/errors.rs`, `src/server/handlers.rs`, `src/server/middleware.rs`, `src/server/router.rs`, `src/server/routing.rs`, `src/server/mod.rs`, `docs/api/openapi.yaml`, `docs/api/HTTP_API.md`, `docs/api/ERROR_HANDLING.md`, `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 26), `.opencode/rules/server-mcp.md`, `.opencode/rules/api-contract.md`, `vantadb-server/tests/server.rs` (sección code_index), `vantadb-server/Cargo.toml`.
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `src/server/handlers.rs:18-21` importa los builders; `src/server/routing.rs:33-36` los re-exporta; `src/server/mod.rs:24` declara `pub mod errors`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg 'errors::' src/server` → `handlers.rs:18`, `routing.rs:33`; tests del envelope viejo: `errors.rs:290,319,351`, `handlers.rs` (`f685_*`, `code_index_path_errors_*`), `vantadb-server/tests/server.rs:535`.
- **Veredicto impacto:** medio — cambio de wire en errores HTTP. No toca storage/WAL/HNSW ni serialización on-disk. Se actualizan todos los tests que asertan el envelope viejo dentro de la zona + 1 assert en `vantadb-server/tests/server.rs` (fuera de zona, necesario para no dejar el workspace rojo; se declara).

## Contrato

"cargo nextest run -p vantadb --features server pasa y los 7 builders de `src/server/errors.rs` emiten `Content-Type: application/problem+json` con `code` como extension member (RFC 9457), con `openapi.yaml`/`HTTP_API.md`/`ERROR_HANDLING.md` describiendo el shape nuevo."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Nombre/forma del mensaje | `detail` único (RFC 9457) / conservar `error`+`data` legacy como extension members | `detail` | ✅ decidido por el contrato: "problem+json con code como extension member", breaking declarado |
| 2 | `type` | `about:blank` (default RFC, title = status phrase) / URIs propios por error | `about:blank` | ✅ decidido-por-evidencia (prompt: "type URIs bajo about:blank por defecto", RFC 9457 §4.2.1) |
| 3 | `instance` | omitido hoy / generar id por request | omitido (`skip_serializing_if`) | ✅ decidido-por-evidencia: no hay id de ocurrencia en el builder; el campo existe para el contrato |
| 4 | Respuestas de middleware (401/403/429/503 circuit) | convertir (fuera de zona) / documentar legacy | documentar legacy en openapi | ✅ decidido-por-evidencia: zona exclusiva = errors.rs/handlers.rs/docs |
| 5 | Errores inline de `handlers.rs` | convertir a problem+json / dejar legacy | convertir (mismo surface, simplifica código) | ✅ decidido-por-evidencia: openapi documenta esos 4xx/5xx compartidos |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `status(e)` mapea igual que hoy (400/404/409/422/500); `log_error` sigue siendo el único choke point de métricas+tracing; 5xx nunca filtra el `Display` interno (FIND-55); `code` (`VANTADB_*`) siempre presente en errores derivados de `Error`; `Retry-After: 1` en el 503 del pool.
- **Comandos de verificación:** `cargo nextest run -p vantadb --features server -E 'test(server)'` → 119/119 ✅ · `cargo clippy -p vantadb --features server --all-targets -- -D warnings` → ✅ · `cargo fmt --check` → ✅ · `node scripts/check_openapi_parity.mjs` → Parity OK · `node scripts/docs/check-docs.mjs` → GATING all clear.
- **Deuda pendiente:** (1) `middleware.rs`/`router.rs` siguen emitiendo el envelope legacy `{success,error}` en 400/401/403/413/429/503 (fuera de zona) → documentado en openapi (`LegacyErrorResponse`), HTTP_API.md y ERROR_HANDLING.md; merece fila FIND propia. (2) `vantadb-mcp/src/server.rs` y `vanta-proxy` tienen envelopes propios (otra superficie). (3) 2 fallas preexistentes de `wire_schema_parity` (FIND-685 vs `docs/api/wire-schema.json`), ajenas a esta tarea. (4) Nits del review sin bloqueo: rama `Closed` del pool sin test directo; `dashboard_disabled`/`metrics_endpoint` responden texto plano (preexistente, fuera de zona).

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (net negativo: se eliminan bloques `json!` inline duplicados en handlers y se centraliza el error body).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable se cumple; fmt, clippy, nextest verdes; tests del cambio pasan |
| **Commit** | Commit atómico, conventional `feat!`, verificación mecánica por contenido |
| **Release** | N/A (la tarea no publica; `feat!` se declara para el lead) |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest)
- `node scripts/check_openapi_parity.mjs` + gates de docs (`scripts/docs/*.mjs`)

**Skills cargadas (SDP):** campaign-executor, progreso, documentation-and-adrs (pinned API docs), api-and-interface-design (pinned API docs), writing-guidelines, writing-plans, incremental-implementation, test-driven-development.

## Investigation Notes
- RFC 9457 (obsoleta RFC 7807): media type `application/problem+json`; members `type` (default `about:blank`), `title`, `status` (advisory, debe coincidir con el HTTP real), `detail`, `instance`; extension members permitidos (§3.2). `about:blank` exige title = status phrase (§4.2.1). Fuente: https://www.rfc-editor.org/rfc/rfc9457.html
- `openapi.yaml` ya está en `0.10.0` (el riesgo "deriva 0.4.0" del plan está stale).
- El 401/403/429/503 de `middleware.rs`/`router.rs` no pasa por `errors.rs`: queda legacy documentado.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica: superficie HTTP (trust boundary). El cambio preserva la sanitización de 5xx (FIND-55) y no agrega input parsing; `detail` de 4xx sigue siendo input del usuario.
- [ ] **PERFORMANCE** — no aplica: no toca hot paths de búsqueda/indexación; el body de error es un objeto JSON chico por request fallida.

## Steps

### Step 1: tests RED en `errors.rs` (problem+json + content-type)
- **Archivos:** `src/server/errors.rs`
- **Acción:** reescribir los 3 tests del envelope a `application/problem+json` (`type`/`title`/`status`/`detail`/`code`) + test que cubre los 7 builders con header.
- **Verify:** `cargo nextest run -p vantadb --features server -E 'test(server::errors)'` → falla (RED)
- **Estado:** ✅ COMPLETED
- **Resultado:** RED confirmado — 5 tests fallan con `left: "application/json"` / `status` ausente, la razón correcta.

### Step 2: `ProblemDetails` + 7 builders
- **Archivos:** `src/server/errors.rs`
- **Acción:** struct central con `type`/`title`/`status`/`detail`/`instance` + `code` flatten; `IntoResponse` con `application/problem+json`; los 7 builders lo construyen; `status`/`log_error` intactos.
- **Verify:** `cargo nextest run -p vantadb --features server -E 'test(server::errors)'` → verde
- **Estado:** ✅ COMPLETED
- **Resultado:** 7/7 tests verdes.

### Step 3: errores inline de `handlers.rs` al shape central
- **Archivos:** `src/server/handlers.rs`
- **Acción:** reemplazar los 11 envelopes inline por `bad_request_response`/`problem_response`/`pool_error_response`; actualizar los 3 tests del handler que asertan el envelope viejo.
- **Verify:** `cargo nextest run -p vantadb --features server -E 'test(server::handlers)'` → verde
- **Estado:** ✅ COMPLETED
- **Resultado:** 13/13 (handlers + errors) verdes; el diff de handlers elimina ~90 líneas netas.

### Step 4: openapi al día
- **Archivos:** `docs/api/openapi.yaml`
- **Acción:** `ErrorResponse` = Problem Details (+`code`), `LegacyErrorResponse` para middleware; responses de builders a `application/problem+json`; /audit 404; ejemplos.
- **Verify:** `node scripts/check_openapi_parity.mjs`
- **Estado:** ✅ COMPLETED
- **Resultado:** `Parity OK: openapi.yaml matches the registered routers exactly.` + 11/11 tests de `openapi_yaml_parity`.

### Step 5: HTTP_API.md + ERROR_HANDLING.md
- **Archivos:** `docs/api/HTTP_API.md`, `docs/api/ERROR_HANDLING.md`
- **Acción:** §Error responses / §Response conventions / §7 + changelog al shape problem+json.
- **Verify:** `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs`
- **Estado:** ✅ COMPLETED
- **Resultado:** `check-docs`: GATING all clear. `check-links`: 1 link markdown roto **preexistente** (`docs/dev/avance/activo/core-engine.md:2567 -> ../../tasks/FIND-917.md`, fuera de zona). `gen-index --check`: rojo por `docs/index.md`/`llms.txt` desactualizados — ficheros generados compartidos, ya rojos por los docs sin indexar de otros carriles; regenerarlos hornearía sus entradas.

### Step 6: verify full + review P2-01 + commit
- **Archivos:** todos
- **Acción:** fmt/clippy/nextest + docs gates + review por agente distinto + commit local.
- **Verify:** `cargo fmt --check` · `cargo clippy -p vantadb --features server --all-targets -- -D warnings` · `cargo nextest run -p vantadb --features server` · `git-commit-isolated.ps1`
- **Estado:** ✅ COMPLETED
- **Resultado:** fmt ✅ · clippy ✅ · suite completa del crate `3606 run: 3604 passed, 2 failed` (las 2 fallas son `sdk_serialization::wire_schema_parity::*`, preexistentes: FIND-685 agregó `expected_version` a `MemoryInput` sin actualizar `docs/api/wire-schema.json`) · `cargo doc -p vantadb --features server --no-deps` → 10 warnings, **0 en `src/server/{errors,handlers}.rs`** (preexistentes en `telemetry.rs`/`config.rs`/`sdk/api/graph.rs`); `RUSTDOCFLAGS=-D warnings` ya fallaba en HEAD por `MAX_TELEMETRY_EVENTS_BYTES` · review P2-01: ❌ 1ª ronda → 6/6 corregidos → ✅ APPROVE · commit local hecho con `git-commit-isolated.ps1`.

## Dependencias
- FIND-446 (wave 4) — openapi.yaml: ✅ COMPLETED (no tocar la ruta `mcp/proxy` que agregó).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente en contexto fresco, sesión `ses_d78914cbbffegd0DT0xqkoyq3I`; no participó en la implementación).
- **Premisa (H-07):** confirmada con una corrección — `rg -c 'problem\+json' src` `0`→`8` ✅ · `cargo nextest … -E 'test(server::errors)'` 7/7 ✅ · `node scripts/check_openapi_parity.mjs` Parity OK ✅ · la cifra `18` de call sites `errors::` **no reproduce**: medido `2` en HEAD y ahora → corregida en Metadata/Blast Radius (no load-bearing).
- **Enfoque:** aprobado el `ProblemDetails` central (`about:blank` + status phrase §4.2.1, `status` numérico §3.1.2, `code` extension member §3.2, `instance` omitido); alternativas (conservar `error`/`data` como extension members, URIs propias por error, `code` fallback inventado) evaluadas y descartadas — la decisión del owner (FIND-161) manda.
- **Cómo se probó:** el revisor re-ejecutó los comandos (no heredó auto-reporte): `test(server)` 119/119, `vantadb-server` 16/16, fmt/clippy verdes, suite completa 3487 passed + 2 fallas preexistentes ajenas (`wire_schema_parity`).
- **Checklist anti-hábitos tóxicos:** ✅ ninguno incurrido (salidas de comandos reales, sin done auto-declarado, fallas parciales reportadas).
- **Veredicto:** ❌ cambios requeridos en la 1ª ronda → corregidos 6/6:
  1. `code` en 5/7 builders faltante → ahora los 7 llevan el código canónico que aplica; `problem_response` genérico queda sin code por diseño (documentado en openapi `ErrorResponse.code`).
  2. Doc comments stale de `handlers.rs` → actualizados a problem+json.
  3. Enumeración legacy incompleta → `400/413` del body gate agregados (openapi `LegacyErrorResponse`, HTTP_API.md, ERROR_HANDLING.md) + scope en `BadRequest`.
  4. Fuga 5xx del audit log → `response(&Error::Io(e))`: loguea la cadena, body sanitizado, `code: VANTADB_IO_ERROR`.
  5. Métrica premisa `18` → `2` medido.
  6. `problem_response` sin test → agregado a `all_error_builders_emit_problem_json` (`code = None`).
  - **Re-review (misma sesión de review, contexto fresco del implementador): ✅ APPROVE.** Re-ejecutó: `test(server)` 119/119 · `test(server::errors) or test(server::handlers)` 13/13 · `--features "server prometheus"` `test(server::errors)` 8/8 · `vantadb-server` 16/16 · parity OK · fmt/clippy ✅. Los 6 required verificados archivo:línea; las 2 fallas `wire_schema_parity` confirmadas preexistentes y ajenas. Nits opcionales sin bloqueo (enumeración legacy del changelog/deuda, 503 de code_index sin code, rama `Closed` del pool sin test directo, `dashboard_disabled`/`metrics_endpoint` en texto plano preexistentes).

## Notas
- `feat!` por el cambio de wire del envelope de errores.
- Los headers `Retry-After` (503 pool) y la sanitización de 5xx se preservan.
- `middleware.rs` (401/403/429/503) y el fallback de rate-limit en `router.rs` quedan legacy: fuera de la zona exclusiva; documentado como deuda.
- **Fuera de zona tocado (declarado):** `vantadb-server/tests/server.rs:535` — un assert `body["error"]` → `body["detail"]` en `code_index_route_rejects_parent_traversal_path`; sin él el workspace quedaba rojo. Verificado: `cargo nextest run -p vantadb-server --test server -E 'test(code_index_route_rejects_parent_traversal_path)' --ignore-default-filter` → 1 passed.
- **NOTICED BUT NOT TOUCHING (fuera de zona):** `docs/user/operations/OBSERVABILITY.md:81` y `src/metrics/core/registry.rs:660` citan `vanta_error_response`, nombre que ya no existe (hoy es `errors::response`). Merece su FIND de doc.
- **Gates docs preexistentes rojos:** `check-links` (link roto en `avance/activo/core-engine.md`), `gen-index --check` (`docs/index.md`/`llms.txt` compartidos sin regenerar por otros carriles), `validate-docs-coverage.ps1` (gaps de `config.rs`/`error.rs`/skills mirror). Ninguno lo causa este cambio; el único gate que mi cambio agregó (frontmatter del task file) quedó verde.
- Sin `unwrap()`/`expect()` nuevos en código de producción; el `unwrap_or` del title es el fallback documentado.
