---
title: "FIND-446: audit MCP/registry — A8 parity del proxy, A13 panic→error JSON-RPC, A11 doc"
kind: task
status: in-progress
description: "A8 PARCIAL: /api/v2/mcp/proxy vive en vantadb-mcp/src/server.rs:297 y el parity script solo escaneaba src/server/router.rs (openapi sin la ruta). A11 PARCIAL: MCP_REGISTRY.md:39-41 stale 0.8.0/develop; server.json ya es 0.10.0/main. A13 VIVO: dispatch inline sin catch_unwind y JoinError descartado en el drain."
---

# FIND-446: audit MCP/registry — A8 (parity del proxy), A13 (panic→error JSON-RPC), A11 (doc)

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md](../plans/2026-12-17-backlog-codigo-workspace-6.md) (Task 16)
- **Fuente:** plan file task 16 / Backlog fila FIND-446
- **Esfuerzo:** 🟠 2-3d · **Prioridad:** 🟡 Media · **Tipo:** Mixto (Rust + JS + Docs)
- **Turns estimados:** 20
- **Medición:** `rg mcp/proxy docs/api/openapi.yaml` → 0 (antes) · `rg -c catch_unwind vantadb-mcp/src` → 2 hits, solo tests de `metrics.rs` (antes) · `node scripts/check_openapi_parity.mjs` → OK con 40 paths escaneando SOLO `src/server/router.rs` (antes)
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T00:00
- **Estado (task status):** ✅ COMPLETED (el estado del plan lo actualiza el orquestador: `campaign_update_task_state` está bloqueado por el bug WIP=3 con task files archivados)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | CI `docs-gates` (job de parity), `scripts/validate-mcp-server.py` (server.json), `vantadb-mcp` stdio loop (`serve_lines`, `serve_lines_proxy`), docs de `docs/api/HTTP_API.md` § MCP proxy |
| Callees | `vantadb-mcp/src/handlers/*` (initialize, tools, prompts, resources), `WriterProxy::call`, `McpError::internal_error`, `src/server/router.rs` (base router del writer listener) |
| Implicaciones | No cambia el contrato público del core. `openapi.yaml` suma un path `x-internal` (el gate de parity pasa a cubrir 2 fuentes). `server.rs` gana contención de panics en los handlers inline síncronos: pasan de "request sin respuesta" a "error JSON-RPC -32603"; el await-side (`proxy.call`, escritura de respuesta) queda con el `JoinError` logueado por el drain (ceiling declarado). `MCP_REGISTRY.md` corrige 3 celdas stale. Sin migración de datos. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vantadb-mcp/src/server.rs` (1455L) · `docs/api/openapi.yaml` (3178L) · `docs/user/operations/MCP_REGISTRY.md` (128L) · `scripts/check_openapi_parity.mjs` (175L) · `vantadb-mcp/src/error.rs` (170L) · `.opencode/rules/server-mcp.md`
- **Archivos referenciados hacia dentro:** `server.rs` → `handlers::{initialize,tools,prompts,resources}`, `error::McpError`, `metrics`, `protocol`, `config`, `proxy::WriterProxy`; `openapi.yaml` → `components/schemas|responses|parameters`; `MCP_REGISTRY.md` → `server.json`, `scripts/validate-mcp-server.py`, `scripts/docs/check-npm-versions.mjs`, `.github/workflows/publish-mcp-registry.yml`
- **Archivos que referencian a los editados (referencias entrantes):** `docs/api/HTTP_API.md:776-798` y `:1083` (documentan el proxy; hoy dicen que openapi no lo cubre → se debe actualizar la nota de scope al quedar cubierto) · `vantadb-mcp/src/proxy.rs` (POST del proxy) · `server.json:7` (websiteUrl main) · workflows `docs-gates.yml`/`publish-mcp-registry.yml` · `scripts/docs/sync-workspace-version.mjs` (server.json version)
- **Veredicto impacto:** medio. El path nuevo en `openapi.yaml` debe coincidir EXACTO con lo que registra `vantadb-mcp/src/server.rs:297` o el gate se pone rojo. `server.json` es compartido con sync/check-npm: NO se toca (ya está en 0.10.0/main). El cambio de panic handling está en el loop del server: si se rompe, se rompen todos los tests de `vantadb-mcp` (los existentes en `server.rs` y `tests/mcp_tests.rs` son la red).

## Contrato

"`node scripts/check_openapi_parity.mjs` pasa escaneando `[src/server/router.rs, vantadb-mcp/src/server.rs]` y `docs/api/openapi.yaml` documenta `/api/v2/mcp/proxy` con `x-internal: true`; `cargo nextest run --profile audit -p vantadb-mcp` pasa con un test que inyecta un panic en la rama `tools/list` y recibe error JSON-RPC -32603 (no hang); `MCP_REGISTRY.md:39-41` dice 0.10.0/main y `python scripts/validate-mcp-server.py` sigue VALID."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Semántica del merge de 2 routers en el parity check | A: unión de path→métodos (cada ruta registrada en CUALQUIER fuente debe estar documentada) / B: chequeo por fuente con secciones separadas en el YAML (duplica el path si ambos lo registran) | A | ✅ decidido-por-evidencia: los dos routers se MERGEAN en el mismo listener (`server.rs:299` `base_router.merge(proxy_router)`), así que la unión es el contrato real de ese surface |
| 2 | Marca del path del proxy en openapi | A: `x-internal: true` (loopback-only, auth parity, no es superficie pública) / B: `x-experimental: true` (implica inestabilidad de contrato que no es el caso) | A | ✅ decidido por el plan (zona/notas: "path `x-internal` en openapi") |
| 3 | Alcance del catch_unwind | A: solo ramas inline síncronas (handlers) + JoinError logueado en el drain para lo await-side / B: agregar dep `futures` para `FutureExt::catch_unwind` y cubrir awaits | A | ✅ decidido-por-evidencia: sin dep nueva (Ponytail); el `JoinError` del drain ya es el camino para el await-side (`:677`) |
| 4 | Inyección del panic en el test | A: seam `cfg(test)` one-shot thread-scoped en el dispatch (cero código en builds de producción) / B: failpoint en `handlers/tools.rs` (fuera de zona exclusiva) | A | ✅ decidido-por-evidencia: la zona exclusiva es `server.rs`; el seam thread-scoped evita races entre tests paralelos del mismo binario |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) `server.json` no se toca: version 0.10.0 y websiteUrl main ya son correctos y `check-npm-versions` los gatea. (2) El path registrado en `server.rs:297` es `/api/v2/mcp/proxy` con POST: el YAML debe coincidir byte a byte con el template normalizado. (3) Toda respuesta JSON-RPC sigue llevando `id` del request y `jsonrpc: "2.0"`; el panic containment no puede cambiar el shape de la respuesta feliz. (4) `catch_unwind` no reemplaza validación de input ni el mapeo de errores de dominio.
- **Comandos de verificación:** `node scripts/check_openapi_parity.mjs` · `python scripts/validate-mcp-server.py` · `cargo nextest run --profile audit -p vantadb-mcp` · `cargo fmt --check` · `cargo clippy -p vantadb-mcp --all-targets -- -D warnings`
- **Deuda pendiente:** `MCP_REGISTRY.md:74` sigue citando "release-plz ships 0.5.0" (drift de la misma clase, fuera del alcance :39-41) → anotado, no tocado. El panic hook por defecto sigue escribiendo el panic a stderr antes de que `catch_unwind` lo atrape (ceiling documentado en Notas). El await-side (proxy.call / escritura de respuesta) no responde ante panic: JoinError logueado por el drain (ceiling).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-446: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | FIND-449 (wave 4, siguiente del plan) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** sin deuda nueva (se documenta un ceiling de panic hook/stderr y se deja `:74` como hallazgo colateral anotado). Deuda pagada: parity gate ahora cubre el router del MCP (antes 1 de 2 fuentes) y el JoinError del drain deja de descartarse en silencio.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de arriba + `check_openapi_parity` + `nextest -p vantadb-mcp` + `validate-mcp-server.py` |
| **Commit** | Commit atómico por concern lógico vía `git-commit-isolated.ps1` con `-ExpectPresent`; conventional commit |
| **Release** | N/A: no toca versiones ni artefactos publicables (justificado en Notas) |

## Herramientas necesarias
- Terminal Rust (`cargo nextest/clippy/fmt -p vantadb-mcp`), Node (`check_openapi_parity.mjs`), Python (`validate-mcp-server.py`), docs gates (`scripts/validate-docs-coverage.ps1`).

**Skills cargadas (SDP):** campaign-executor · progreso · documentation-and-adrs (pinned API docs) · api-and-interface-design (pinned API docs) · source-driven-development · security-and-hardening · incremental-implementation · test-driven-development

## Investigation Notes

Evidencia del Paso 0 (re-medida en esta sesión, no re-derivada):
- **A8 PARCIAL:** `docs/api/HTTP_API.md:776-798` ya documenta el proxy (incluida la nota de que el parity script no lo cubre); `rg mcp/proxy docs/api/openapi.yaml` → sin match; `scripts/check_openapi_parity.mjs:16` fija `RS_FILE = src/server/router.rs`; la ruta vive en `vantadb-mcp/src/server.rs:297`.
- **A11 PARCIAL:** `server.json:6` version 0.10.0 (= `[workspace.package].version`), `:7` websiteUrl a `main`. `MCP_REGISTRY.md:39` dice `0.8.0` y `:41` dice "develop branch" → stale. `0 packages, 0 remotes` está justificado (`:42-51`) y lo asserta `validate-mcp-server.py` ("0 packages, 0 remotes") + `publish-mcp-registry.yml`.
- **A13 VIVO:** dispatch inline sin `catch_unwind` en `server.rs:712-713,780-781` (local) y `:838-839,869-870` (proxy); `:677` (y `:1009` en proxy) descartan el `JoinError` del `JoinSet` con `is_some()`. Un panic en un handler inline mata la task, nadie escribe la respuesta y el cliente queda esperando por el id.
- `[profile.*]` de `Cargo.toml` no declara `panic = "abort"` → `catch_unwind` es efectivo en test/dev/release actuales (riesgo declarado del plan cubierto por esta medición).

Fase 1 — Evidencia de Debugging (A13):
- **Repro:** inyectar panic one-shot en la rama `tools/list` y enviar `{"jsonrpc":"2.0","id":11,"method":"tools/list"}` por `serve_lines` (duplex en memoria) → sin fix: `out` vacío (task muerta, JoinError descartado); con fix: respuesta `error.code = -32603`.
- **Hipótesis:** el panic desenrolla la task del `JoinSet` antes de escribir; el drain solo espera, no reporta ni responde.
- **1 variable controlada:** el fix agrega `catch_unwind(AssertUnwindSafe(..))` SOLO a las ramas inline síncronas; no toca handlers ni el contrato de errores.
- **Test RED:** `panicking_tools_list_answering_internal_error` (en `server.rs::tests`) verificado como fallo antes del fix.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 4 steps |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — el cambio toca un servidor (trust boundary de disponibilidad: un panic de handler no debe colgar ni tumbar requests) y autenticación del proxy (solo lectura). Se aplica el threat model STRIDE acotado: DoS por panic → contención (`catch_unwind` + error JSON-RPC); information disclosure → el mensaje del panic va al error JSON-RPC (mismo dato que ya daba `Task panicked: {e}` en el path blocking, consistente). No se agregan dependencias.
- [ ] **PERFORMANCE** — N/A: no hay hot path tocado; `catch_unwind` es zero-cost en el camino feliz y las ramas envueltas son setup/handlers síncronos de baja frecuencia.

## Steps

### Step 1: A8 — parity check multi-fuente + path `x-internal` en openapi
- **Archivos:** `scripts/check_openapi_parity.mjs`, `docs/api/openapi.yaml`, `docs/api/HTTP_API.md` (nota de scope)
- **Acción:** RED: extender el script a `[src/server/router.rs, vantadb-mcp/src/server.rs]` (unión de rutas, mensajes por fuente) → falla por `/api/v2/mcp/proxy` faltante. GREEN: agregar el path a `openapi.yaml` con `x-internal: true`, post, body `{method, params}`, respuestas 200/401, y actualizar la nota de `HTTP_API.md:793-798` que dice que no hay cobertura.
- **Verify:** `node scripts/check_openapi_parity.mjs`
- **Estado:** ✅ COMPLETED
- **Resultado:** RED verificado (`FAIL: routes registered in a Rust router missing from openapi.yaml: - /api/v2/mcp/proxy`), GREEN tras agregar el path: `Parity OK` con `Routers (union): 41 paths, 48 operations` y `OpenAPI: 41 paths`. `HTTP_API.md` § MCP proxy actualizado (la nota decía que el gate no lo cubría).

### Step 2: A13 RED — seam de inyección + test que demuestra el hang
- **Archivos:** `vantadb-mcp/src/server.rs`
- **Acción:** agregar el seam `cfg(test)` one-shot thread-scoped y el test `panicking_tools_list_answering_internal_error` que arma el panic en `tools/list` y exige respuesta -32603 por `serve_lines`. Correrlo: debe FALLAR (out vacío) antes del fix.
- **Verify:** `cargo nextest run --profile audit -p vantadb-mcp --lib panicking_tools_list`
- **Estado:** ✅ COMPLETED
- **Resultado:** RED medido: `got ""` (la task del JoinSet muere, no se escribe respuesta). Seam one-shot thread-scoped en `server.rs` (cfg(test), no existe en builds de producción).

### Step 3: A13 GREEN — helper `catch_panic` + wiring + JoinError logueado
- **Archivos:** `vantadb-mcp/src/server.rs`
- **Acción:** helper `catch_panic` (`catch_unwind(AssertUnwindSafe(..))` → `McpError::internal_error` + `error!`), aplicado a las ramas inline síncronas de `dispatch_request` y `dispatch_request_proxy` (initialize, tools/list, prompts/list, prompts/get). Drain de ambos `serve_lines` loguea el `JoinError` con contador de errores. El test de Step 2 pasa a GREEN.
- **Verify:** `cargo nextest run --profile audit -p vantadb-mcp --lib panicking_tools_list` + `cargo nextest run --profile audit -p vantadb-mcp`
- **Estado:** ✅ COMPLETED
- **Resultado:** GREEN: test `panicking_tools_list_answers_internal_error` pasa (error -32603 con `data.code = VANTADB_INTERNAL_ERROR`). Suite completa: `381 tests run: 381 passed, 1 skipped` en 397 s. `cargo fmt --check` limpio; `cargo clippy -p vantadb-mcp --all-targets -- -D warnings` sin warnings.

### Step 4: A11 + verificación full + review + commit
- **Archivos:** `docs/user/operations/MCP_REGISTRY.md`, `docs/dev/tasks/FIND-446.md`
- **Acción:** `:39` 0.8.0→0.10.0 (comando de medición en vez de número congelado si aplica), `:41` develop→main. Correr verify full (`fmt`, `clippy -p vantadb-mcp`, `nextest -p vantadb-mcp`, `validate-docs-coverage`, parity, validate-mcp-server, docs gates), review P2-01 por agente distinto (`vanta-review`), y commit local con `git-commit-isolated.ps1` solo de las rutas propias.
- **Verify:** `campaign_verify_cmd` (o por shell) + veredicto del reviewer en §Review
- **Estado:** ⏳ IN PROGRESS
- **Resultado:** A11 aplicado: `MCP_REGISTRY.md:39` → `0.10.0` (con el gate `check-npm-versions` citado), `:41` → `main`. `python scripts/validate-mcp-server.py` → `VALID server.json (... 0 packages, 0 remotes)` (server.json NO se tocó). Pendiente: review P2-01 + commit.

## Dependencias
- Wave 4 del plan. FIND-165 (wave 6) toca `docs/api/openapi.yaml` DESPUÉS de esta tarea: no hay conflicto si este path queda bien formado.
- Otras tareas wave 4 tocando `vantadb-mcp`/`.opencode`: FIND-449, FIND-450, FIND-451 (sin solape de ficheros con esta zona).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente distinto, sesión `ses_d792f5f15ffeM8jQaw3hvO8ynS`; no es el contexto que implementó)
- **Premisa (H-07):** confirmada por el revisor, re-ejecutada (no heredada): `rg -n "mcp/proxy" docs/api/openapi.yaml` → `1997: /api/v2/mcp/proxy:` (antes 0) · `node scripts/check_openapi_parity.mjs` → `Parity OK`, 41 paths, 2 fuentes · `python scripts/validate-mcp-server.py` → `VALID ... 0 packages, 0 remotes` · `cargo nextest run --profile audit -p vantadb-mcp --lib panicking_tools_list_answers_internal_error` → `1 passed` · `git diff -- server.json` → vacío · `rg -n catch_unwind vantadb-mcp/src` → `server.rs:757` + tests de `metrics.rs`.
- **Enfoque:** ✅ APPROVE. Union-merge correcto (el listener MCP mergea base+proxy en `vantadb-mcp/src/server.rs:299`); `x-internal` correcto (loopback, no inestable); `catch_unwind` bien ubicado en ramas inline síncronas; `AssertUnwindSafe` justificado (los handlers solo leen config/params y lo compartido es panic-safe); drain simétrico; seam `cfg(test)` thread-scoped y poison-safe; `panic = "abort"` no declarado hoy.
- **Cómo se probó (re-verificado, no auto-reporte):** los comandos del contrato + `cargo fmt --all -- --check` (0) · `cargo nextest run --profile audit -p vantadb --test openapi_yaml_parity` (11 passed) · `cargo check -p vantadb-mcp --lib --profile test` (compila sin seam en producción) · `yaml.safe_load` (post + `x-internal: True`).
- **Checklist anti-hábitos tóxicos:** sin output inventado (comandos reproducidos palabra por palabra), sin done sin verify, sin failures ignorados, sin retry sin diagnóstico, sin steps huérfanos. Único sobrealcance: la frase de Implicaciones (corregida post-veredicto).
- **Hallazgos aplicados:** Optional de `Implicaciones` corregido; nits: `resources/list` envuelto en ambos dispatch, comentario del parity acotado a "VantaDB HTTP API router", `opCount` sin doble reduce, `method` ya no `required` (fallback `tools/call` documentado), descripción del 200 distingue `-32601` sin `data`. **No aplicado:** seam de inyección en `dispatch_request_proxy` (requiere un `WriterProxy` vivo; el helper `catch_panic` es compartido).
- **Follow-ups propuestos (no bloquean, no se crean filas desde este carril):** ceiling del await-side (`proxy.call`/escritura de respuesta → JoinError logueado sin respuesta); `MCP_REGISTRY.md:74` sigue con `0.5.0`/`develop`; `mcp_proxy_handler` default silencioso de `method` a `tools/call`.
- **Veredicto:** ✅ approve

## Notas
- **Ceiling documentado (panic hook):** el hook por defecto de Rust escribe el panic a stderr ANTES de que `catch_unwind` lo atrape; en un server stdio stderr no es el canal JSON-RPC, así que no corrompe el protocolo. No se instala un hook global (cambiaría el comportamiento de todo el proceso y de otros tests).
- **`panic = "abort"`:** si un perfil futuro declara abort, `catch_unwind` no protege (el proceso muere). Hoy no está declarado (medido en `Cargo.toml` §profile).
- **`MCP_REGISTRY.md:74`** cita "ships 0.5.0" — drift de la misma clase fuera del alcance declarado (:39-41). NOTICED BUT NOT TOUCHING → no se corrige en este commit.
- **Release N/A:** no hay cambio de versión, artefacto ni publish en este diff.
