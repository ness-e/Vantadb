---
title: Avance — Vanta Proxy
kind: review
status: active
tags: [vantadb, avance, vanta-proxy, proxy, gateway, knowledge, wiki, rate-limit]
---

# Avance — Vanta Proxy

> Registro consolidado del trabajo completado sobre el crate `vanta-proxy/` y la superficie Knowledge (F7): protocolos wire verbatim (OpenAI/Anthropic/Responses), ciclo auth→session→inject, rate-limit, y el store/wiki de conocimiento consultable desde MCP. **IDs originales conservados.** Catch-up por campaña (no commit-por-commit).

## Cobertura rápida

- **F6 (proxy):** crate `vanta-proxy` con 3 protocolos wire verbatim + SSE passthrough; auth fail-closed → sesión → inyección de contexto system-prompt-only; rate-limit sliding window + write-back retry + mem-command.
- **F7 (knowledge):** wiki store con state machine pending→ready, fuentes locales con chunker 12k/400, ingest worker serial + polling de progreso, tools MCP query-only code_\*/wiki_\*.

---

## Campaña P30 — Vanta Proxy + Knowledge (F6+F7)

### F6: MEM-25..27 — Proxy LLM
- **Fecha:** 2026-08-21
- **MEM-25** (`eb354c0d`): crate nuevo `vanta-proxy` con 3 protocolos wire verbatim (OpenAI / Anthropic / Responses, subset), passthrough SSE sin re-buffering.
- **MEM-26** (`df9f6dc0`): ciclo completo auth→session→inject: D34 fail-closed (sin auth no hay request), 5 aliases de sessionKey, D29 inyección solo vía system prompt.
- **MEM-27** (`11d443cd`): rate-limit sliding window + write-back retry + mem-command (comando TDAM embebido) + reporting de uso. Cierra F6.
- **Resultado:** ✅ F6 completa.

### F7: MEM-28..33 — Knowledge (wiki store + ingest + tools)
- **Fecha:** 2026-08-21
- **MEM-28** (`0c3a9dcf`): wiki store en core (`vantadb`) con state machine pending→ready sobre InternalMetadata, CAS optimista.
- **MEM-29** (`e4767c0a`): fuentes locales wiki + chunker 12k tokens / overlap 400, guard path traversal, decisión D36.
- **MEM-30** (`2542498d`): ingest worker serial + merge por página + fallback P4 (STRUCTURAL_FILES, ensureSources).
- **MEM-31** (`efa12bab`): progreso de ingest por canal interno + polling run_id (throttle 500ms, P4 best-effort).
- **MEM-32** (`70048abf`): tools MCP `code_*` query-only sobre graphrag propio (D28).
- **MEM-33** (`02c87177`): tools MCP `wiki_*` query-only con BM25 propio título×5, BFS cap 200, guard require_ready.
- **Resultado:** ✅ F7 completa. Campaña 9/9 cerrada (`b316e3eb`, plan archivado). Roadmap TDAM F1-F7 al 100%.

- PRX-01 (worker, cierre lead): wiring advance+classifier+mem-commands+degraded - Resultado: (1) POST /session/advance + header x-vanta-session disparan SessionStore::advance; (2) classify_cc_request consume routing Main/Fork/Sidequery; (3) mem:sync/create-skill ejecutan pipeline real (create-skill persiste record en SKILLS_NAMESPACE); (4) UpstreamHealth::observe: DEGRADED_ENTER_FAILURES=3 (429/5xx) -> set_degraded(true), DEGRADED_EXIT_SUCCESSES=5 -> sale; suite 111/111 (86 lib + 5 pipeline + 10 proxy_wire + 5 prx01_wiring + 5 tool_loop) + clippy -D warnings + fmt limpios. Commit a4f63290 (2026-09-07).

### PRX-05: Model discovery + endpoints auxiliares
- **Fecha:** 2026-09-09
- **Objetivo:** `GET /v1/models` (picker /model Claude Code), `count_tokens`, beta headers sin 404s (litellm#13252)
- **Resultado:** ✅
- **Commit:** a1855dd6 (11 files: `handlers/auxiliary.rs` nuevo + `UpstreamConfig.models` + 4 rutas + `tests/prx05_aux.rs` + fix 1-línea `models: Vec::new()` en 4 suites existentes)
- **Contrato:** `cargo test -p vanta-proxy` 134 passed 0 failed + clippy `-D warnings` 0 + fmt 0. Modelos derivados de `[upstream] models` (nunca hardcodeados); `count_tokens` estimación local `ceil(chars/4)`; beta headers passthrough verbatim + idempotencia PRX-04 byte-estable; auth D34 en las 4 rutas.

### PRX-12: Compat suite contra releases de coding agents
- **Fecha:** 2026-09-09
- **Objetivo:** escudo regresión barato contra releases que rompen proxies sin aviso (pain estructural #3, litellm#11358)
- **Resultado:** ✅
- **Commit:** 3b5ac241 (9 files: 6 fixtures JSON + `fixtures/README.md` proveniencia/sanitización/actualización + `tests/prx12_compat.rs` + task file)
- **Contrato:** `cargo test -p vanta-proxy` 148 passed 0 failed (142 PRX-09 sin regresión + 6 nuevos) + clippy 0 + fmt 0 + grep secrets 0 hits. 3 pares req/resp (Messages/Claude Code, Responses/Codex, Chat/OpenCode) como shapes protocolares representativos (NO capturas live — stop condition); 3 round-trip verbatim + 3 contratos de campos. Sin cambios CI (job `test` ci-rust-10 ya corre el binario en cada PR). Hallazgo S3: `}` extra en fixture Codex diagnosticado con bracket-matching.

### FIND-68: `docs/api/PROXY.md` + config/env documentados
- **Fecha:** 2026-09-15
- **Objetivo:** doc dedicada proxy (8 endpoints lógicos = 10 route regs + 8 opt-in + defaults + env) con fuente ruta:línea + enlace master-index; scope sin tutorial.
- **Resultado:** ✅ PROXY.md 148L + enlace + diff-check limpio; review P2-01 approve.
- **Commit:** c9a38972

### FIND-88: `record_response_usage` al SSE drain (DEFER-ratificado)
- **Fecha:** 2026-09-15
- **Objetivo:** cablear coste output-side o ratificar DEFER con evidencia.
- **Resultado:** ✅ DEFER-ratificado: sin punto de buffer general (forward + drain gated inútil para usage, 0 callers prod, sin doble conteo); suite proxy 163/163 + clippy 0.
### MKT-22: North Star publicado en README — metodología + comando, número pendiente (master plan 0.9.0, Task 36)
- **Fecha:** 2026-10-05
- **Objetivo:** la métrica principal (sesiones con put + search en ventana de 7 días, computada del proxy store) existía pero nadie la veía; publicarla como evidencia externa.
- **Resultado:** ✅ Sección `### North Star` en `README.md` (definición + comando reproducible `python scripts/north_star_metric.py --db <proxy-db-path>` + estado "first measurement pending") + fila Agent (MCP) alineada. **Sin datos reales** (5 probes de stores → `proxy-turns` vacío; proxy frozen) → stop condition aplicada: 0 números inventados (Regla 11). Gates docs 5/5 + `--self-test` ✅. Review P2-01 APPROVE.
- **Commit:** 68781ec6 (principal: README + task file + índices)

### FIND-1144: cap de captura SSE en `vanta-proxy` (`MAX_SSE_CAPTURE_BYTES`)
- **Fecha:** 2026-12-25
- **Objetivo:** acotar la memoria de `sse_intercept::drain` (4 MiB), eliminar la doble copia `full`/`chunks` e impedir ejecución de tool calls parciales.
- **Resultado:** ✅ `Bytes` único refcounted compartido, `drain_with_cap`, `truncated: bool` + `full` vacío al exceder cap, terminador `\n\n` exigido en `data_events`; `cargo nextest` 332 passed / 4 skipped, `clippy -D warnings` 0. P2-01 `APPROVE` (acotado a `sse_intercept.rs`). **Seguimiento High (release):** `server.rs:790-810` aún no lee `truncated` ni hace pass-through de la cola (ver `docs/dev/tasks/complete/FIND-1144.md`).
- **Commit:** 7594b7c63 (local, sin push)

### FIND-1145: aislamiento cross-tenant/space/upstream en `ExactCache`
- **Fecha:** 2026-12-25
- **Objetivo:** incluir identidad autenticada (`user_id` sin credenciales crudas), `space_id` y upstream en `cache::Key`, `lookup`, `lookup_similar` (embed + léxico) y `store`.
- **Resultado:** ✅ `CacheScope<'a>` + deduplicación de `authenticate(headers)` en `process_inner` + 5 unit tests y 3 tests integración (`prx09_cache` 9/9, lib `cache` 24/24, `clippy -D warnings` 0). P2-01 `APPROVE`.
- **Commit:** 9a0ff7e3c (local, sin push)

### FIND-1146: rate-limit por identidad autenticada y sin fail-open por `429`
- **Fecha:** 2026-12-26
- **Objetivo:** aislar buckets de `RateLimiter` por `user_id` autenticado y evitar que `429` del upstream degrade el limiter a allow-all (manteniendo fail-open solo para `5xx`).
- **Resultado:** ✅ `BucketKey { user_id, space_id, model }` + `status == 429` neutral en `UpstreamHealth::observe`; 4 unit tests + 2 E2E nuevos (`rate_limit` 17/17, `prx01_wiring` 7/7, `clippy -D warnings` 0). P2-01 `APPROVE`.
- **Commit:** 8b56c8415 (local, sin push)

### Post-Batch-4 Fix 1: passthrough streaming de cola SSE > 4 MiB
- **Fecha:** 2026-12-26
- **Objetivo:** cerrar la deuda High de `FIND-1144` en `vanta-proxy/src/server.rs:790-810` para que streams >4 MiB entreguen el 100 % de los bytes sin ejecutar tool calls parciales.
- **Resultado:** ✅ `StreamTail` + `replay_capture` (`sse_intercept.rs`), rama `if captured.truncated` (`server.rs:814`), E2E `sse_over_capture_cap_streams_verbatim_without_tool_loop` (`tool_loop.rs`). `cargo fmt`, `clippy -D warnings`, `nextest` **346/346** (4 skipped). P2-01 `APPROVE`.
- **Commit:** 1b2e0f906 (local, sin push)

### FIND-1165: hardening de `vanta-proxy` (self-loop, body limit, timeouts/jitter, `POST` no-retry y redacción)
- **Fecha:** 2026-12-26
- **Objetivo:** resolver los 6 ítems del Paso 0 en `vanta-proxy/` y `docs/api/PROXY.md`.
- **Resultado:** ✅ `points_at_self` sobre todo `upstreams_resolved()` (cubre `0.0.0.0`, `::`, `127.0.0.0/8`, `::ffff:127.0.0.0/8`, `localhost.`, delimitadores y puertos `80`/`443`), `DefaultBodyLimit::max(16 MiB)`, `connect_timeout` (10 s) + `read_timeout` (SSE-safe), jitter ±25%, `POST`/`PATCH` sin retry ante `429`/`5xx` (sí `is_connect()`), `redact_url_for_log` (`userinfo@`/`?query`/`#fragment`/sin esquema + `server.rs:136`), comentario `HashMap` en `auth.rs`, warn no-https con `\`, y `PROXY.md` con `VANTADB_ENCRYPTION_KEY`. `nextest` **357/357**, `clippy -D warnings` 0, `fmt` 0. Review P2-01 adversarial (waiver A1): R1 `REQUEST_CHANGES` (2 Medium, 4 Low) → R2 **`APPROVE`**.
- **Commit:** `a8770b565` (local, sin push)
