---
title: Auditoría — Seguridad
kind: review
status: active
tags: [vantadb, avance, security, audit, fuzz, miri, ffi]
---

# Auditoría — Seguridad

> Registro consolidado de hallazgos de seguridad, auditorías de código (AUD), fuzzing, Miri, FFI/unsafe. IDs originales conservados.

## Auditoría masiva 2026-06-19 (AUD-01..44) — resumen por severidad

- 🔴 **8 críticos** — TODOS resueltos (ver tabla codefix)
- 🟡 **14 medios** — todos abordados, 1 parcial
- 🟢 **22 bajos/sugerencia** — la mayoría aplicados o documentados
- 🔵 2 no aplicables (WASM-only paths sin efectos en server)

> Detalle completo por hallazgo: `docs/historial/autopsias-2026-06-19.md`

### Hallazgos críticos resueltos (AUD)
| ID | Hallazgo | Fix |
|---|---|---|
| AUD-01 | Panic path no atrapado (unwrap en archivar reader) | `handle_panic` + tests |
| AUD-02 | Chain de retry WAL sin supresión de duplicados | dedup vía `seen` |
| AUD-03 | Sink context channel full → block | bounded channel + async |
| AUD-04 | Cast unsafe sin check de alineación (`rkyv_archives.rs:54-71`) | fix alineación |
| AUD-05 | `.ok()` silencia errores UTF-8 | `map_err` + LogError |
| AUD-06 | N+1 query en `scan_nodes()` | batch lookup |
| AUD-07 | `ensure_indexes_current` 3 scans → 1 | unify |
| AUD-08 | `memory_record_to_node_owned` clones | reduce clones |
| AUD-43 | Clippy unused variable `ns` en cli_server.rs | `_ns` underscore prefix (idempotente) |

### Resueltos medios (AUD-10..)
| ID | Hallazgo | Fix |
|---|---|---|
| AUD-10 | `mapped_file_resident_bytes()` removida | delete function |
| AUD-11 | `wal_path` asignado pero nunca leído | remove field/param |
| AUD-12 | `HybridSearchResult` `#[allow(dead_code)]` | remove promote |
| AUD-13 | `cfg(feature = "encryption")` no activo en bench | feature |
| AUD-14 | `memory_usage()` mut → const | const fn |
| AUD-15 | Deadlock `Mutex` 2 locks — pattern `lock(L1)->lock(L2)` | reorder |
| AUD-18 | manual elided lifetime | fix |
| AUD-19 | test feature-gated | cfg gating |
| AUD-20 | .gitignore legal the Fixtures | cleanup |
| AUD-21 | dead `table` module | remove |
| AUD-22 | `spin` dependency + `Mutex` manual | replace with usefrom |
| AUD-23 | `web` demo commit + `ai-string-size` | allow |
| AUD-26/27/28/29/31 | minor cleanup | done |
| AUD-30 | unused `open` in FFI | remove |
| AUD-32 | obsolete tmdb | update |
| AUD-33 | framework repo: meta | done |

### AUD-09
- `delete_by_filter`, `count`, `similar_to_key` — despect given CLI-only (removed de public SDK). Ver `2026-07-28-sdk-gap-audit.md`.

### AUD-24/25
- AUD-24: coordenadas × 3 SI (loop unroll). ✅
- AUD-25: dead cli flags → cleanup.

- AUD-010? nota — `docs/historial/autopsias-2026-06-19.md`

### AUD-020: Tests HTTP auth/RBAC/rate-limit — ✅ 2026-08-11
- `cargo test -p vantadb-server --test server` → 19/19; root cause: helpers mandaban `{"query":"test"}`/`SELECT 1` (IQL inválido → 400 correcto post-ERR-027); fix: `SELECT * FROM Node`. RBAC vía `token_role_map` ya conectado. Backlog row removido; registrado en progreso.

---

## Auditoría de bindings (IA)

- **VFY-002:** CDV->VitaBuf — objeto CODeXCE (Jobs) deprecado; fix definitivo del vm NO completado. Ver `historial/autopsias-2026-06-19.md`.

## SEC-01 / SEC-02: Security audit FFI/bindings (P8-06)
- **Fecha:** 2026-07-28
- **Resultado:** ✅ SEC-01 (auditoría de FFI del core con PyO3/WASM) y SEC-02 (supply chain: dependencias con `unsafe` no auditadas) pasan gate; fixes aplicados en batch CODE-036/056/057/058/061/062/063.

### Batch SEC (detalle)
| ID | Tarea | Commit |
|---|---|---|
| CODE-036 | TLS 1.3 only (relajado a 1.2) | `df1479a` |
| CODE-056 | Duplicate reqwest 0.12+0.13 | `df1479a` |
| CODE-057 | debug=0 en test profile | `df1479a` |
| CODE-058 | Ignored advisories sin rationale | `df1479a` |
| CODE-061 | SIGBUS handler no signal-safe | `df1479a` |
| CODE-062 | Cursor reset sin zero-fill | `df1479a` |
| CODE-063 | grow_to puede shrink | `df1479a` |

---

## UnSafe & FFI review

### INV-024: Auditoría de unsafe (2026-06-19)
- **Fecha:** 2026-06-19
- **Resultado:** ✅ Audit MISRA-like de `unsafe` blocks. Hallazgos en `docs/historial/autopsias-2026-06-19.md`.

### Fuzz (DRV-133)
- **Resultado:** Fuzz de WAL/Disk persistence (chaos) — estado en Backlog fase chaos.

### AUDIT-01: Fix UAF PyO3 `__array_interface__` (release-blocker)
- **Fecha:** 2026-08-05
- **Resultado:** ✅ Fix de use-after-free en `__array_interface__` Python (release-blocker). Detalle en snapshot-2026-08-07.

### AUDIT-02: Sparse hot-path micro-opt (gate de medición) — WONTFIX
- **Fecha:** 2026-08-06
- **Resultado:** ✅ Declarado WONTFIX — gate de medición. Ver `decisiones/wontfix.md`.

### P13 Audit Report: AUDREP-01, AUDREP-04, AUDIT-03
- **Fecha:** 2026-08-05
- **Resultado:** ✅ Reporte de auditoría (Miri/correctness). Detalle en snapshot-2026-08-07.

### AUD-020: Tests HTTP auth/RBAC/rate-limit en vantadb-server
- **Fecha:** 2026-08-11
- **Resultado:** ✅ 9 tests rotos por ERR-027 arreglados (query inválido → 400; fix: `SELECT * FROM Node`) + 4 tests RBAC HTTP nuevos (reader 403, writer/admin 200, reader GET /metrics 200). `cargo test -p vantadb-server --test server` = 19/19. Commits `90f85d9f`, `24a15cdf` (fmt drift).

### AUD-031: Panic-hardening engine embebido (unwrap/expect alcanzables)
- **Fecha:** 2026-08-13
- **Resultado:** ✅ 5/5 unwraps `active.iter().next().unwrap()` en `src/storage/engine/ops.rs` convertidos a propagación de error (`ok_or_else` en insert/get/delete; `if let Some` en helpers con comentario de decisión). `parser/mod.rs` no-test = 0 unwraps (151 en tests). No se tocaron los 1381−5 restantes (tests/benches/paths internos ya hardened). Contrato ✅: check, nextest 1885 passed, clippy all-targets/all-features, fmt. Review vanta-review approve post-fix. Commit `c7185d25`.

### AUD-023: Validar dims de sparse vector en decode (P2-7)
- **Fecha:** 2026-08-13
- **Resultado:** ✅ `sparse_vector_from_field` valida dims (`is_finite`, >= 0, <= u32::MAX, entera) y devuelve `None` en vez de saturar silencioso via `as u32`. Test de rechazo TDD (NaN/+inf/negativa/out-of-range/no-entera). Warning corrupto actualizado. Contrato ✅: check, fmt, clippy workspace -D warnings, nextest 1913 passed, validate-docs-coverage 0 gaps. Commit `(AUD-023)`.

### AUD-024: Eliminar heap clones por op en drain_hnsw_batch_locked
- **Fecha:** 2026-08-13
- **Resultado:** ✅ Refactor de ownership en `src/storage/engine/ops.rs`: `for op in ops` (consumir la Vec tomada vía `mem::take`) + pasar `op.bitset`/`op.vector` por valor (HnswGraph::add ya los toma por valor) → 0 heap clones por insert en el drain. Mismo fix en `try_push_pending_hnsw` (drain opportunista). Perf bench_concurrent 10k inserts: 178.11s → 137.95s (-22.5%). Contrato ✅: check, fmt, clippy -D warnings, nextest 1913 passed, docs-coverage 0 gaps. Commit `e4c2ff8e`.

### AUD-039: LRU eviction O(1) con crate `lru` en python bindings (P2-3)
- **Fecha:** 2026-08-13
- **Resultado:** ✅ Reemplazo del LRU hand-rolled en `vantadb-python/src/convert.rs` (evicción O(n) `min_by_key`) por `lru::LruCache` (O(1), hash + lista doble); `const CACHE_CAPACITY: NonZeroUsize = 64`; call sites `.cloned()` y `let _ = put(...)`. Dep `lru = "0.16"` en vantadb-python (ya resuelta 0.16.4 en lockfile por el core). Colateral: fix test_load.py (query vectors non-zero; core rechaza zero-norm desde ERR-028). Perf: O(1) vs O(64), microbench 78-80 ops/s sin regresión. Contrato ✅: check -p vantadb_py, fmt, clippy -D warnings, nextest 1913 passed, pytest 85 passed, docs-coverage 0 gaps. Commit `af905c65`.

### AUD-022: Pin SHA sccache-action (supply-chain CI)
- **Fecha:** 2026-08-13
- **Resultado:** ✅ `.github/actions/rust-setup/action.yml:73` — única acción externa sin pin SHA: `mozilla-actions/sccache-action@v0.0.11` → `@fd02668681acd5f960e1372061bee5e3e987195c # v0.0.11` (SHA verificada vía GitHub API 2026-08-13). Anotación alineada a AUD-028. YAML OK. Commit `(AUD-022)`.

### AUD-030: Gate de regresión bench en PRs + baseline auto-commiteado
- **Fecha:** 2026-08-13
- **Resultado:** ✅ `heavy-bench-nightly-51.yml`: (1) trigger `pull_request` con paths filter (benches/**, benchmarks/**, scripts/bench_regression.py, Cargo.toml) — el gate corre en PRs que tocan el sistema de bench sin que el resto pague 2hrs; (2) step "Update and commit baseline (nightly only)" en analyze — `update-baseline` + commit/push, solo en schedule y solo si no hay regresión (`has_regression != 'True'`); `permissions.contents: write`. El modo `update-baseline` de bench_regression.py ya existía pero no tenía caller → baseline nunca se promovía. YAML OK. Commit `(AUD-030)`.

### AUD-028: Anotar 78 SHA pins con versión (# vX.Y.Z) en GitHub Actions
- **Fecha:** 2026-08-13
- **Resultado:** ✅ 78 líneas `uses: repo@sha` sin anotar (74 del audit + 4 `pypa/gh-action-pypi-publish` omitidas del primer map de edición) → `# vX.Y.Z` en 11 archivos de `.github/**`. Versiones resueltas contra tags reales upstream (`git ls-remote --tags` para tags exactos; `git clone --filter=blob:none` + `git describe --tags` para commits intermedios: rust-cache v2.9.1, install-action v2.83.4, attest-build-provenance v4.1.1). dtolnay/rust-toolchain → `# v1` (único tag del repo). SHAs intactos (diff aditivo). Grep pins sin anotar = 0; actionlint 10/10; YAML 23/23. Review vanta-audit approve (16/16 correspondencias verificadas independientemente). Commit `8e9f5eb1`.

### AUD-035: Split megafiles core (patrón REVIEW-05)
- **Fecha:** 2026-08-16
- **Resultado:** ✅ 3 splits. **Split 1** `src/sdk/search/mod.rs` 2521L → 8 submódulos (`lexical.rs` 225L, `vector.rs` 216L, `sparse.rs` 74L, `hybrid.rs` 47L, `explain.rs` 196L, `audit.rs` 52L, `debug_ops.rs` 380L, `multi.rs` 89L) + `tests.rs` (53 tests), mod.rs orquestador 330L. Commit `5d96b536`. **Split 2** `src/storage/engine/ops.rs` 2131L → orquestador 331L + `delete.rs/get.rs/insert.rs/txn.rs` (mod.rs cableado + doc-comments). **Split 3** `src/index/search.rs` 2054L → `search/mod.rs` 52L (orquestador + `impl VecIndex for CPIndex` verbatim) + `pool.rs` 16L + `profile.rs` 80L + `layer.rs` 393L + `neighbors.rs` 63L + `nearest.rs` 163L + `alternate.rs` 116L + `tests.rs` 1379L. Signaturas públicas intactas (`search_nearest` pub, `search_layer`/`select_neighbors`/`search_ivf`/`search_scann`/`search_with_method` pub(crate), `BatchInsertOptions`/`InsertMode` re-exportados); visibilidad `pub(crate)`/`pub(super)` mínima. Contrato ✅: check, clippy -D warnings, fmt, nextest 1886 passed (0 failures, 1 skipped). Commits `5d96b536` + `552f08a8`.

### AUD-038: remover `#![allow(unused_unsafe)]` obsoleto
- **Fecha:** 2026-08-16
- **Resultado:** ✅ Removido de `src/lib.rs:3`. Los 22 usos de `unsafe` del crate son todos genuinos (mmap vfile_mmap.rs, `from_raw_parts`, `mem::zeroed` PSAPI, `unsafe impl Send/Sync` vfile.rs/accumulator.rs, bloques FFI) — el allow era config obsoleta, no enmascarador. 0 warnings unused_unsafe tras removerlo. Commit `1e610225`. (ver docs/progreso/README.md)

### FND-19: Auditoría Arc<Mutex<>> en todo el core (Fase 0) — migrado 2026-08-16 (ver docs/progreso/README.md)
- **Resultado:** ✅ inventario en `docs/dev/research/FND-19-arc-mutex-inventario.md`: 2 instancias `Arc<Mutex<>>` en core, 1 acción recomendada (ingestion canal). Commit `5df79635`.

### FIND-07: refuse-to-start en host no-loopback sin API key
- **Fecha:** 2026-08-23
- **Resultado:** ✅ Política REFUSE-TO-START implementada. El server HTTP rechaza arrancar si bind host no-loopback (`0.0.0.0`, IPs externas, hostnames no-loopback; unresolvable → fail closed) sin `VANTADB_API_KEY`, con error accionable (3 vías de fix). Override dev explícito: flag CLI `--allow-insecure` loguea WARNING prominente y arranca igual. Loopback (`127.0.0.1`/`localhost`/`::1`) sigue arrancando en modo dev. Implementación: `is_loopback_host()` + extensión de `validate_auth_config()` (`src/cli_server.rs`), campo `VantaConfig.allow_insecure`, flag `Commands::Server --allow-insecure`. Tests: 8/8 en `cli_server::tests` (refuse/bypass/loopback + clasificación + regresión auth existente); módulo completo 54/54. Docs: `docs/api/HTTP_API.md` §Starting the Server. Contrato: cargo check ✅, clippy -D warnings ✅, nextest ✅.

### AUD-046: fan-out all-namespaces en list HTTP trunca silenciosamente a NS_CAP
- **Fecha:** 2026-08-25
- **Resultado:** ✅ Señal aditiva `truncated_namespaces` en la respuesta del fan-out de `GET /api/v2/list` sin namespace (`src/cli_server.rs`, struct local `AllNamespacesListPage`; wire format SDK intacto — nunca breaking). Helper puro `merge_all_namespaces_pages()` marca namespace truncado cuando su página trae `next_cursor`. Tests: unit de semántica NS_CAP (páginas sintéticas) + assertion del campo en e2e aggregate; suite cli_server 59/59; fmt/clippy/check ✅. Hallazgo colateral **FIND-24** en Backlog: `db.list` ventana 10k ≈ 60-70s debug excede REQUEST_TIMEOUT=30s → e2e HTTP >10k inviable; requiere cursor cross-ns + perf. Docs: `docs/api/HTTP_API.md` §list. Commit pendiente del lead.

### AUD-043: clippy `unused variable: ns` en closure `options_for` (arqueológico)
- **Fecha:** 2026-08-31
- **Resultado:** ✅ Target arqueológico ya aplicado post-REVIEW-10 (`cf2ecc50`). El plan AUD-043 referenciaba `src/cli_server.rs:1302` pre-split; tras REVIEW-10 el código se mudó a `src/server/routing.rs:1166` con `_ns: String` aplicado. `cargo check -p vantadb` pasa (3.53s). Cero código editado. Hallazgo colateral nuevo (lint cascade — 5 unused imports en routing.rs:11/12/13/17/42/57 + `clippy::assertions_on_constants` en config.rs:1767) registrado como **FIND-035** en Backlog (NO scope-creep a AUD-043; lint cascade es tarea separada). Lección: planes arqueológicos requieren verificar el estado actual del archivo antes de editar — el target puede haber sido resuelto por un refactor posterior. Sub-agent `vanta-worker` 402 Insufficient Balance → SARL absorbido inline por lead (tarea trivial de lint, ≤5 min).

---


## Prevención de breaking changes

- `cargo semver-checks` como gate pre-publish obligatorio (vanta-lead).

## Fuentes
- `docs/dev/Backlog.md` fases security/audit.
- `docs/historial/autopsias-2026-06-19.md` (AUD-01..44).

### FIND-80: seed corpus + crash upload + fuzz-pr (fuzz decorativo → real)
- **Fecha:** 2026-09-15
- **Objetivo:** 4 seeds mínimos (59B, resto por cache) + upload corpus/crashes en `fuzz-40.yml` + doc fuzz-pr aditiva; ci-gate existente intacto.
- **Resultado:** ✅ `cargo check --bins` 0 + actionlint 0 + diff-check + review approve.
- **Commit:** e3260652
### FIND-149: Harness L7 SAST versionado (semgrep + MCP + ast-grep)
- **Fecha:** 2026-09-24
- **Objetivo:** checks SAST versionados en L7 (unwrap/unsafe/expect) + MCP semgrep, warn-first
- **Resultado:** ✅ gate exit 0 + negativa 3+2 (falla->fix->pasa) + dictamen con output real (1515 warnings semgrep + 14 ast-grep; residual -> FIND-152)
- **Commit:** 53186ca5 (host) + 36f6e1b (configOpencode)
### WIRE-09: Seguridad P0 — sandbox paths + refuse-to-start proxy
- **Fecha:** 2026-09-25
- **Objetivo:** cerrar escritura/lectura arbitraria vía HTTP + startup keyless en 0.0.0.0
- **Resultado:** ✅ RED→GREEN por slice (snapshot-name traversal+DoS, bulk_import 4ª ruta, refuse-to-start paridad FIND-07); verify lead 4/4+6/6; P2-01 vanta-audit approve con re-ejecución propia
- **Commit:** 6a0f6934
- **Observación:** `mirror_data_dir` dest-dentro-de-src inalcanzable vía API (validate_snapshot_name); `:`/espacios en nombres sin PoC → no findings

### FIND-225: CodeQL — triage de 48 alertas (6 critical + 42 high)
- **Fecha:** 2026-10-03
- **Objetivo:** 48 alertas open en la pestaña Security (todas en tests/scripts de docs; 0 en `src/`).
- **Resultado:** ✅ 48/48 resueltas vía API con justificación por alerta: 40× `used in tests` (6 salt fixtures no-criptográficos — `DefaultHasher` — + 34 assert-messages) + 8× `false positive` (tooling docs sin sink de seguridad). Contrato `open=0` + review P2-01 approve con spot-check adversarial (9 alertas, 4 grupos).
- **Commit:** `c8c3e0fe` (task file)

### FIND-226: ASan — símbolos (llvm-symbolizer) + fix de leaks reales (1.81 GB)
- **Fecha:** 2026-10-03
- **Objetivo:** Job ASan sin símbolos (intriageable) + dominante 28×64MB de engines in-memory no liberados al salir los tests.
- **Resultado:** ✅ Causa raíz: `Box::leak(Box::new(storage))` innecesario en tests de `src/graph.rs` (21) + `src/gds.rs` (7) — reemplazado por `&storage` (los constructores ya tomaban `&'a StorageEngine`; test-only, asserts intactos). Job con `llvm` + `ASAN_SYMBOLIZER_PATH` fail-loud. Decisión: fix en fuente, SIN supresión LSAN (no enmascarar leaks futuros). actionlint/fmt/clippy/nextest 55/55 verdes. Review P2-01 approve.
- **Commit:** `7ea9ab3e`

### FIND-227: TSan — decisión "status quo (best-effort)" documentada
- **Fecha:** 2026-10-03
- **Objetivo:** Job TSan crónico-rojo; la premisa del plan ("race 100% mpmc/libtest") resultó parcial al analizar los logs crudos.
- **Resultado:** ✅ Análisis de 565 reports: mpmc/libtest/compiler_* = solo 17/565; el resto allocator-op/rayon/fjall (una supresión convergente exigiría blanket `free`/`__tsan_memcpy` = sobre-supresión que ocultaría races reales). Decisión documentada in-place (comment-only) + causa raíz contra fuentes oficiales: std sin instrumentar + fences no soportados por TSan (rust-lang/rust#39608/#65097). Follow-up: evaluar `-Zbuild-std` (costo owner). Review P2-01 approve (ronda 2).
- **Commit:** `a63c9d00`

### DUR-02: Auditoría cobertura AES (`encryption`) — WAL / text_index / HNSW / edge_index / snapshots
- **Fecha:** 2026-10-04
- **Objetivo:** mapa artefacto→cifrado con evidencia de código o test con tmpdir + gaps clasificados (fix/FIND/wontfix); si hay gap accionable pequeño: fix + test.
- **Resultado:** ✅ Contrato completo — mapa **0/6 artefactos cifrados** (evidencia file:línea por artefacto + probe tmpdir: canary plaintext en `vanta.shard0.wal` y `0.jnl` con feature `encryption` + key válida) · fix pequeño aplicado: `File::encryption_stream` usa el cipher adjunto (`with_cipher`) — RED→GREEN, nextest scoped 42/42 · gap grande → **FIND-249** (wiring vs primitivas-only; decisión de diseño) · `edge_index` OK-justificado (derivado sin artefacto) · docs corregidos (CONFIGURATION.md, FEATURES.md; HTTP_API.md ya era honesto) · gates: fmt/clippy(feature)/nextest 42/42/check-links/check-docs/gen-index/validate-docs-coverage 0 · OCR sin Critical/High · review P2-01 vanta-review ✅ APPROVE (H1-H4 incorporados).
- **Commit:** `16afd036` (local, sin push)

### ENC-01: Cifrado honesto — aviso al activar + docs (FIND-249 parte 1)
- **Fecha:** 2026-10-04
- **Objetivo:** Warning explícito y accionable al activar `encryption` (feature + `VANTADB_ENCRYPTION_KEY`) — el cifrado no protege ningún artefacto on-disk (0/6, DUR-02) — + docs/rustdoc sin ambigüedad (FIND-249) + tests que lo fijan. Cableado completo diferido por el owner (FIND-249).
- **Resultado:** ✅ Contrato completo — `StorageEngine::open_with_config` emite el aviso (punto de activación; gating por entorno; excluye InMemory) · RED→GREEN 3/3 · scoped hermético en 4 escenarios de env (limpio / key / `VANTADB_BACKEND=memory` / ambas) · suites completas 2575/2575 (con feature) + 2549/2549 (sin) · fmt/clippy 0 · gates docs 0 · OCR 0 Critical/High · review P2-01 adversarial R1 changes-required (hermeticidad de tests) → fix → R2 APPROVE. Docs: `CONFIGURATION.md` (:73 + §7) + `FEATURES.md:47` + rustdoc `config.rs`/`lib.rs`. Nota "key sin feature compilada no avisa" registrada en FIND-249.
- **Commit:** `b02b1609` (local, sin push)

### Auditoría Integral Pre-Mercado (2026-10-18 — FIND-345..378)
- **Fecha:** 2026-10-18
- **Objetivo:** Remediación integral de los 34 hallazgos de la auditoría multi-agente en 5 dominios (`docs/dev/reviews/audit-full-20261017-multiagent.md`) previo al lanzamiento del tren 0.9.0.
- **Resultado:** ✅ 34/34 hallazgos resueltos, verificados y testeados sin regresiones.

| ID | Severidad | Área / Módulo | Descripción / Solución | Estado |
|---|---|---|---|---|
| `FIND-345` | 🔴 CRITICAL | `src/storage/engine/txn.rs` | Deadlock AB-BA en commit_transaction: insert_lock liberado antes de actualizar cardinality_stats | ✅ RESUELTO |
| `FIND-346` | 🔴 CRITICAL | `src/server/middleware.rs` | Bypass auth HTTP cuando se configuraba solo JWT sin api_key: dev-mode condicionado a ambos None | ✅ RESUELTO |
| `FIND-347` | 🔴 CRITICAL | `src/server/handlers.rs` | Traversal y escritura arbitraria de archivos en /api/v2/export e import: confinamiento y rechazo de rutas absolutas | ✅ RESUELTO |
| `FIND-348` | 🔴 CRITICAL | `vantadb-python/src/lib.rs` | Deadlock GIL en py.detach y par_iter Rayon: desacoplado mapeo de errores fuera de closures | ✅ RESUELTO |
| `FIND-349` | 🔴 CRITICAL | `desktop/src-tauri/Cargo.toml` | Rutas relativas rotas en Cargo.toml tras mover a feature-freez: ../../.. corregido | ✅ RESUELTO |
| `FIND-350` | 🔴 CRITICAL | `vantadb-ts/package.json` | Protocolo file:../vantadb-node en dependencies npm: movido a devDependencies | ✅ RESUELTO |
| `FIND-351` | 🟠 HIGH | `Cargo.lock` / `deny.toml` | Advisories rustls y unsafe-libyaml en cargo deny check: actualización rustls y remediación | ✅ RESUELTO |
| `FIND-352` | 🟠 HIGH | `src/storage/maintenance.rs` | Corrupción HNSW en nodos cuantizados (SQ8/Binary/Turbo/MmapFull): preservación de vectores en reindex | ✅ RESUELTO |
| `FIND-353` | 🟠 HIGH | `src/engine.rs` | Truncamiento u128->u64 de next_id tras recuperación WAL: acotado seguro saturating_add | ✅ RESUELTO |
| `FIND-354` | 🟠 HIGH | `src/wal_sharded.rs` | Replay causal desordenado entre shards: ordenamiento global por seq antes de callback | ✅ RESUELTO |
| `FIND-355` | 🟠 HIGH | `src/server/list_records.rs` | Doble offset de cursor en paginación multi-namespace: corte global único [start..end] | ✅ RESUELTO |
| `FIND-356` | 🟠 HIGH | `vanta-proxy/src/` | Operaciones síncronas bloqueando workers Tokio: delegación en tokio::task::spawn_blocking | ✅ RESUELTO |
| `FIND-357` | 🟠 HIGH | `vantadb-python/src/convert.rs` | Buffers multidimensionales / NaN / Inf en extract_vector: validación estricta 1D y finitud | ✅ RESUELTO |
| `FIND-358` | 🟠 HIGH | `vantadb-wasm/src/lib.rs` | Truncamiento silencioso de top_k: uso de clamp_top_k de ffi-core con warning en consola | ✅ RESUELTO |
| `FIND-359` | 🟠 HIGH | `vantadb-ts/src/native.ts` | Brecha de paridad NativeVantaDB frente a métodos de vantadb-node: wrappers agregados | ✅ RESUELTO |
| `FIND-360` | 🟠 HIGH | `vantadb-python/src/lib.rs` | query_vector posicional sin default None en search: firma actualizada con default None y .pyi | ✅ RESUELTO |
| `FIND-361` | 🟠 HIGH | `docs/dev/reports/INDEX.md` | Tabla Markdown corrupta en reports/INDEX.md: normalización de filas a 7 columnas | ✅ RESUELTO |
| `FIND-362` | 🟡 MEDIUM | `src/storage/engine/txn.rs` | Bloques unsafe sin // SAFETY: y chequeo de alineación f32: decodificación segura chunks_exact | ✅ RESUELTO |
| `FIND-363` | 🟡 MEDIUM | `src/storage/insert.rs` | Mutación de índices secundarios previa a WAL append: movida post-confirmación y post-lock | ✅ RESUELTO |
| `FIND-364` | 🟡 MEDIUM | `scripts/docs/check-docs.mjs` | Frontmatter faltante en borrada-2026-10-10.md y claves legacy: saneamiento YAML | ✅ RESUELTO |
| `FIND-365` | 🟡 MEDIUM | `vanta-proxy` / `vantadb-mcp` | Memoria sin cota en WritebackBuffer y wiki::RUNS: límites máximos y desalojo FIFO | ✅ RESUELTO |
| `FIND-366` | 🟡 MEDIUM | `vantadb-mcp/src/` | Falta de validate_safe_path en code_index y wiki_ingest: validación previa de traversal | ✅ RESUELTO |
| `FIND-367` | 🟡 MEDIUM | `vantadb-python/stubs` | Stub duplicado search_vector y métodos faltantes en AsyncClient: stubs unificados | ✅ RESUELTO |
| `FIND-368` | 🟡 MEDIUM | `integrations/` / `providers/` | Cotas <0.7.0 y versiones desfasadas en manifiestos: ampliación a <0.9.0 y alineación | ✅ RESUELTO |
| `FIND-369` | 🟡 MEDIUM | `tests/version_coherence.rs` | Rutas obsoletas packages/langchain en tests: re-apuntadas a integrations/* | ✅ RESUELTO |
| `FIND-370` | 🟡 MEDIUM | Manifiestos Cargo | Features tls/opentelemetry incompletas y licencias faltantes: saneamiento Cargo.toml | ✅ RESUELTO |
| `FIND-371` | 🟡 MEDIUM | `docs/api/VANTA_MEMORY.md` | Texto en español en documentación técnica en inglés: traducción conforme a Regla 3 | ✅ RESUELTO |
| `FIND-372` | 🟡 MEDIUM | `CONTRIBUTING.md` / `QUICKSTART`| Workflows con nombres obsoletos referenciados en docs: actualizados a nombres vigentes | ✅ RESUELTO |
| `FIND-373` | 🟢 LOW | `src/hardware/mod.rs` | Sufijo GBGB duplicado y desalineación en banner ASCII: formateo limpio | ✅ RESUELTO |
| `FIND-374` | 🟢 LOW | `src/index/flat.rs` | Nodos duplicados en FlatIndex::add: actualización in-place si el ID ya existe | ✅ RESUELTO |
| `FIND-375` | 🟢 LOW | `vanta-memory/pipeline_worker` | unreachable!() ante kind desconocido en LayerTelemetry::emit: warn + early return | ✅ RESUELTO |
| `FIND-376` | 🟢 LOW | `vanta-proxy/src/langfuse.rs` | reqwest::blocking en runtime Tokio: migración a reqwest asíncrono y retiro de feature | ✅ RESUELTO |
| `FIND-377` | 🟢 LOW | `src/lib.rs` / `Cargo.toml` | html_root_url en 0.3.0 y exclusión estrecha de feature-freez: alineados a 0.8.0 y raíz | ✅ RESUELTO |
| `FIND-378` | 🟢 LOW | `README.md` | Comandos verify y certificate verify omitidos en bloque CLI: documentados | ✅ RESUELTO |

---

## Campaña Pre-`v0.10.0`: Hardening de Cifrado en Reposo, Redacción y Miri (2026-11-18)

### FIND-585: Unificar predicado `is_new_database` y fallar cerrado ante modo mixto o pérdida de `encryption.registry` (absorbe FIND-590)
- **Fecha:** 2026-11-18
- **Objetivo:** Unificar la detección de base nueva entre `StorageEngine::init` (`src/storage/engine/init.rs`) y `backend_kv_crypto_from_config` (`src/backends/kv_crypto.rs`) para impedir apertura en modo mixto o reinicialización silenciosa si desaparece `encryption.registry`.
- **Resultado:** ✅ Predicado autoritativo `is_new_database` compartido vía `register_detected_mode`/`encryption_decision_for` y guardas fail-closed ante pérdida de `encryption.registry` (59/59 tests encryption); auditoría `#18` PASS (residuos TOCTOU y purga de tablas rastreados en `FIND-634`).
- **Commit:** `a59e7927e`

### FIND-588: Redactar secretos en `Debug` de `Config` y sub-structs
- **Fecha:** 2026-11-18
- **Objetivo:** Implementar `fmt::Debug` manual en `Config`, `RbacCfg`, `StorageCfg`, `ServerCfg` y `LlmCfg` (`src/config.rs`) para redactar `api_key`, `alt_api_key`, `jwt_secret`, `openai_api_key`, `encryption_key`, `encryption_key_cmd`, llaves de `token_role_map` y credenciales en userinfo de URLs.
- **Resultado:** ✅ Cero exposición de secretos en `{:?}` y `{:#?}` (71/71 tests de `config`); auditoría `#18` PASS.
- **Commit:** `960420853`, `1e3abcce9`

### FIND-508: Impedir escritura de `encryption.registry` en aperturas `read_only` (`ADR-0001`)
- **Fecha:** 2026-11-18
- **Objetivo:** Separar `KeyRegistry::open_existing` para que ninguna ruta de apertura o lectura en modo `read_only` (`init.rs`, `vfile_crypto.rs`, `kv_crypto.rs`, `index/serialize/crypto.rs`, `wal.rs`) cree ni modifique `encryption.registry` en disco.
- **Resultado:** ✅ Barrera `read_only` verificada en los 5 subsistemas criptográficos (77/77 tests); auditoría `#18` PASS.
- **Commit:** `cba4cf96c`, `848e3c731`

### FIND-591: Eliminar casts desalineados en decodificación de vectores y habilitar `encryption` en Miri CI (absorbe FIND-396)
- **Fecha:** 2026-11-18
- **Objetivo:** Reemplazar todos los casts `from_raw_parts(.. as *const f32)` y `align_to::<u64>` sobre buffers de nodo en `archive.rs`, `txn.rs`, `get.rs` y `ops.rs` por decodificadores seguros sin `unsafe`, y activar la feature `encryption` en los jobs Miri de `.github/workflows/ci-rust.yml`.
- **Resultado:** ✅ Decodificadores `f32s_from_le_bytes` y `u64s_from_le_bytes` centralizados en `src/storage/engine/get.rs`, 0 casts desalineados en los 4 módulos, tests `miri_vector_decode_*` y `miri_aead_envelope_roundtrip` verdes, y Miri CI ejecutando con `--features "cli,fjall,memmap2,fs2,encryption"`; auditorías `#16` y `#18` PASS.
- **Commit:** `e806614d3`, `3f34c2325`, `c8b438f59`

### FIND-592: Canario vectorial flotante de alta entropía en `tests/encryption_canary.rs` para `vstore` y `vector_index.bin`
- **Fecha:** 2026-11-18
- **Objetivo:** Verificar con un vector canario L2-normalizado de 16 floats (64 bytes IEEE-754 LE) que los bytes vectoriales son visibles en una base plaintext (control positivo) e indetectables en claro en todos los artefactos y snapshots de una base cifrada (control negativo).
- **Resultado:** ✅ Controles positivo y negativo más read-back bit-exacto implementados en `tests/encryption_canary.rs:35-304`; auditorías `#16` y `#18` PASS.
- **Commit:** `ebda11821`



## Migración de backlog — pase 2 campaña `consolidation-2026-11-07` (2026-11-19)

### FIND-587: La rotacion no comprueba que la base este cerrada: se pierde en silencio si lo esta (el otro proceso reescribe el registro con el wrapping viejo)
- **Fecha:** 2026-11-19
- **Objetivo:** Adquirir `.vanta.lock`, hacer `fsync` de `.bak` y retirar `--new-key <hex>` inseguro en `encryption rotate` (absorbía FIND-589).
- **Resultado:** ✅
- **Commit:** `c6603b658`, `ccd8122d5`

### FIND-634: La rama TOCTOU de `kv_crypto` devuelve `EncryptionCorrupt` donde ADR-0057 prescribe `EncryptionKeyRequired`
- **Fecha:** 2026-11-19
- **Objetivo:** Alinear la rama TOCTOU de `kv_crypto` con ADR-0057 (`EncryptionKeyRequired`), purgar tablas de proceso y corregir el rollback de `rotate` (absorbía FIND-635..637).
- **Resultado:** ✅
- **Commit:** `f6e429db3`, `292b27d25`

### FIND-646: No existe `vanta-cli encryption verify-key`: una clave maestra incorrecta solo se descubre al abrir la base
- **Fecha:** 2026-11-19
- **Objetivo:** Añadir `vanta-cli encryption verify-key` para comprobar una clave maestra contra el registry sin abrir la base.
- **Resultado:** ✅
- **Commit:** `3d5f27462`

### FFI-02: Matriz de Códigos de Error Canónicos (`VantaErrorCode`) y Flush Asíncrono en WASM
- **Fecha:** 2026-11-07
- **Objetivo:** Matriz de códigos de error canónicos (`VantaErrorCode` numérico) y `closeAsync` (flush asíncrono) en WASM.
- **Resultado:** ✅
- **Commit:** `211d9d6bd`

### TEC-10: Escaneo Obligatorio de Secretos en CI (`gitleaks` + `secretlint`) (`Q27 Opción B`)
- **Fecha:** 2026-11-07
- **Objetivo:** Escaneo obligatorio de secretos en CI (`gitleaks` + `secretlint`) integrado en `ci-rust` (Q27 Opción B).
- **Resultado:** ✅
- **Commit:** `5bbb54235`

### FIND-615: El `unsafe` nuevo del Paso 0 (`align_to::<f32>()`) esta fuera de la cobertura de Miri: el gate de certificacion no se puede cerrar
- **Fecha:** 2026-11-07
- **Objetivo:** Cobertura Miri del `unsafe` del Paso 0 (`align_to::<f32>()`): gate Miri ejecutando con la feature `encryption` (SKIP verificado).
- **Resultado:** ✅
- **Commit:** `3f34c2325`

### FIND-616: El cap declarado de la cache de descifrado puede superar el `memory_limit` del operador: el suelo de 16 MiB por segmento ignora el limite
- **Fecha:** 2026-11-07
- **Objetivo:** Cap de la caché de descifrado frente a `memory_limit`: excepción `INV-012` para `DecryptCache` ratificada en ADR-0057 (SKIP verificado).
- **Resultado:** ✅
- **Commit:** `bd89e845c`

### FIND-617: El Paso 0 reintroduce un buffer cache en el path de lectura del vstore sin la medición que INV-012 exige
- **Fecha:** 2026-11-07
- **Objetivo:** Buffer cache del path de lectura vstore sin medición en el governor: excepción `INV-012` documentada en ADR-0057 (SKIP verificado).
- **Resultado:** ✅
- **Commit:** `d7991b5e8`, `bd89e845c`

### TEC-05: Wiring de Cifrado en Reposo (`ADR-0057` / `Q1 Opción C`) en Todos los Artefactos
- **Fecha:** 2026-11-07
- **Objetivo:** Wiring del cifrado en reposo (ADR-0057 / Q1 Opción C) en todos los artefactos: registro único, rotación de clave y endurecimiento AES-256-GCM + vacuum físico HNSW.
- **Resultado:** ✅
- **Commit:** `b693a2bf5`, `4eb5d5d99`

### FIND-619: El `align_to` cambio la semantica de endianness del path cifrado: de little-endian explicito a endianness nativa
- **Fecha:** 2026-11-07
- **Objetivo:** Semántica de endianness del path cifrado tras `align_to`: paridad de decodificación `vfile` restaurada (SKIP verificado).
- **Resultado:** ✅
- **Commit:** `7bbb5246b`

### FIND-620: `read_record_bytes`: la aritmetica `usize` desborda en objetivos de 32 bits (wasm32) con un fichero manipulado
- **Fecha:** 2026-11-07
- **Objetivo:** Overflow `usize` en `read_record_bytes` en objetivos de 32 bits corregido en la ola de endurecimiento del cifrado (SKIP verificado).
- **Resultado:** ✅
- **Commit:** `4eb5d5d99`

### FIND-621: `File::write_header` es `pub` y no tiene guarda de segmento cifrado: escribiria en claro sobre un segmento cifrado y dejaria una entrada obsoleta en la cache
- **Fecha:** 2026-11-07
- **Objetivo:** Guarda de segmento cifrado en `File::write_header` vía helper `set_tombstone` con re-sellado al borrar (SKIP verificado).
- **Resultado:** ✅
- **Commit:** `b7550140e`, `8e08939ff`

### FIND-622: `read_full_vector` no despacha por `vector_kind`: para un nodo persistido como BINARY leeria la mitad de los bytes y los reinterpretaria como `f32`
- **Fecha:** 2026-11-07
- **Objetivo:** Dispatch por `vector_kind` en `read_full_vector` restaurado (paridad de decodificación de vectores completos) (SKIP verificado).
- **Resultado:** ✅
- **Commit:** `7bbb5246b`


### FIND-404: fuzz/Cargo.lock versionado (fuera de .gitignore)
- **Fecha:** 2026-12-12
- **Objetivo:** fuzzing reproducible: lock regenerado (181 paquetes) y commiteado; regla de .gitignore retirada.
- **Resultado:** ✅
- **Commit:** (este commit)

### FIND-1038: serde_json 1.0.157 en los 6 locks (RUSTSEC-2026-0650/0649)
- **Fecha:** 2026-12-13
- **Objetivo:** bump acotado de serde_json en raiz, providers x3, native y fuzz ya estaba; deny advisories verde.
- **Resultado:** ✅
- **Commit:** 38855ff52 + 1b81a2239 + fc518b3d4

### FIND-1044: auth fail-closed y service-id sin registro no autentica
- **Fecha:** 2026-12-14
- **Objetivo:** sin credenciales el server responde 401 salvo `--allow-insecure` explicito; `x-vanta-service-id` solo autentica si el servicio esta registrado.
- **Resultado:** ✅
- **Commit:** 9fcc07a93

### FIND-1126: MmapFull f32 - revision de alineacion, ciclo de vida y cobertura Miri
- **Fecha:** 2026-12-24
- **Objetivo:** Re-evaluar el UB de `MmapFull`/`as_f32_slice`: invariante documentada (alineacion garantizada por `align_to`, validez de valores vacua), imposibilidad de cobertura Miri evidenciada (fuente de Miri + probe reproducible), ciclo de vida `Arc<Mmap>` vs contenido estable, y `dimensions()` alineado con el cap de `as_f32_slice` via `mmap_f32_len`.
- **Resultado:** ✅
- **Commit:** (este commit)
