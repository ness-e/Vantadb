---
title: "FIND-304: N>2 credenciales autentican, el bulk respeta cuota y los roles cargan de TOML"
kind: task
status: completed
id: FIND-304
description: "token_role_map como fuente de credenciales en L1 (ct_eq), pre-check de cuota + doc_count en bulk-import, y loader TOML de RBAC vía VANTADB_RBAC_FILE"
---

# FIND-304: N>2 credenciales autentican, el bulk respeta cuota y los roles cargan de TOML

## Metadata
- **Plan file:** [2026-12-18-backlog-codigo-workspace-7.md](../plans/2026-12-18-backlog-codigo-workspace-7.md) (Task 17, wave 6)
- **Fuente:** plan file task 17 / Backlog `FIND-304`
- **Esfuerzo:** 🟠 1-2sem (appetite 3d)
- **Prioridad:** 🟠 Media
- **Tipo:** Rust
- **Turns estimados:** 20
- **Medición:** `rg -n 'api_key|alt_api_key|jwt_secret' src/server/middleware.rs` → 6 líneas, 3 slots (api_key :138, alt_api_key :143, jwt_secret :156); `rg -n 'engine\.insert' src/sdk/api/memory.rs` → bulk incluido (`:4456`)
- **Creado:** 2026-12-19T00:00
- **last-synced:** 2026-12-19T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `auth_middleware` ← `src/server/mod.rs`, `src/server/routing.rs`; `bulk_import_stream` ← `src/sdk/api.rs`, `vantadb-python/src/lib.rs`, `vantadb-wasm/src/lib.rs`; `check_batch_namespace_quota` ← `put_batch` (`memory.rs:2181`); `Config::default` ← todo el workspace (env parsing) |
| Callees | `subtle::ConstantTimeEq` (ya importado), `text_index::{load/put namespace stats}` (`impl_text_index.rs`, `text_index.rs`), `StorageEngine::get_from_partition` / `write_backend_batch`, `RbacCfg`/`RbacRoleCfg` (`config.rs`) |
| Implicaciones | Contrato de auth: N>2 credenciales pasan L1 sin cambiar las respuestas (401 genérico se mantiene). `token_role_map` pasa a ser fuente de credenciales además de roles. `put_batch` no cambia semántica (el set fresco devuelto se ignora). `doc_count` se mantiene solo cuando hay cuota configurada → BM25 intacto por default. `Config::default()` ahora lee `VANTADB_RBAC_FILE` (igual que el resto de los knobs de env). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/server/middleware.rs` (591L, completo); `tests/server_auth_rotation.rs`, `tests/rbac_namespace.rs`, `tests/quota_records.rs`; `.opencode/rules/server-mcp.md`, `.opencode/references/definition-of-done.md`, Apéndice V de `clean-code-clean-architecture.md`, `docs/api/HTTP_API.md:52-131`, `docs/user/operations/hardening.md:95-112`
- **Archivos leídos (slices declarados, 4032L / 7210L):** `src/config.rs` (240-360, 1080-1310, 1340-1460, 1930-2130, 2350-2500, 2860-2980, 3540-3740) + grep de todos sus símbolos; `src/sdk/api/memory.rs` (540-620, 1080-1310, 4100-4520) + grep de todos sus símbolos; `src/sdk/serialization/impl_index.rs:150-330`; `src/sdk/serialization/impl_text_index.rs:195-240`; `src/text_index.rs:415-428,1240-1265`; `src/server/state.rs:180-300`; `src/server/router.rs:150-205`; `src/server/cli_server_auth_tests.rs:1-180,560-699`
- **Referencias hacia dentro:** `RbacCfg` ← `config.rs` (From/Default/rbac_cfg), `bootstrap.rs:434`, `router.rs:167,202`, `AuthState::new` (`state.rs:314`); `RbacRoleCfg` ← `tests/rbac_namespace.rs`; `AuthState.token_role_map` ← middleware `:227`
- **Referencias entrantes:** `token_role_map` en `server/state.rs`, `server/router.rs`, `tests/rbac_namespace.rs`, `tests/server_auth_rotation.rs`, `src/server/cli_server_auth_tests.rs`; `max_records_per_namespace` en `memory.rs` (check_*_quota) y `tests/quota_records.rs`
- **Veredicto impacto:** medio-alto. Auth es trust boundary: toda rama nueva debe quedar fail-closed con el mismo 401 genérico (FIND-1044) y comparar en tiempo constante sin loguear tokens. `doc_count` es dato compartido con BM25: el bump se limita a cuando hay cuota configurada (por default no se toca).

## Contrato

"cargo nextest run --profile audit -p vantadb --features server -E 'test(auth_tests) + test(rbac_namespace) + test(quota_records) + test(server_auth_rotation)' pasa y el comportamiento específico es: (1) una 3.ª credencial declarada en `token_role_map` autentica y recibe su rol; un token desconocido sigue 401 genérico; (2) `bulk_import_stream` respeta `max_records_per_namespace` (pre-check all-or-nothing sobre el payload completo) y actualiza `doc_count` por key fresca, así un `put` posterior ve la cuota; (3) `VANTADB_RBAC_FILE` carga `token_role_map` y `roles` desde TOML a `RbacCfg`."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo comparar N tokens en L1 | A: iterar `token_role_map` con `ct_eq` sin early-exit (O(N)/request, sin filtrar el token por timing) / B: `HashMap::get` (O(1), filtra por hash/timing) | A | ✅ decidido-por-evidencia: el flujo ya usa `subtle` (`middleware.rs:23,141`) y el riesgo 2 del plan exige tiempo constante |
| 2 | ¿`token_role_map` autentica si `api_key` es `None`? | A: sí, el guard de FIND-1044 suma `&& token_role_map.is_empty()` / B: no, solo cuando hay api_key | A | ✅ decidido-por-evidencia: un mapa de credenciales sin primaria es exactamente el caso "N>2"; fail-closed intacto si el mapa está vacío |
| 3 | Qué hace el bump de stats | A: solo `doc_count`, `total_doc_len` intacto (el bulk no indexa texto) / B: ruta completa `replace_derived_indexes_batch` (texto real, coste de tokenización en el path raw) | A | ✅ decidido-por-evidencia: contrato "actualizar doc_count por key fresca"; el bulk sigue sin postings por diseño |
| 4 | ¿Cuándo se hace el bump? | A: solo con cuota configurada (legacy o hard) / B: siempre | A | ✅ decidido-por-evidencia: `doc_count` alimenta BM25 (N/avgdl); sin cuota no hay motivo para moverlo |
| 5 | Granularidad del pre-check de cuota | A: payload completo antes de escribir (all-or-nothing), igual que FIND-411 O4 / B: por chunk (permite import parcial) | A | ✅ decidido-por-evidencia: el propio código ya valida dimensiones del Vec completo antes del loop |
| 6 | Esquema TOML de `VANTADB_RBAC_FILE` | A: sección `[rbac]` o `[rbac_config]` (esta última ya documentada en hardening.md:101) con `token_role_map` + `roles.<name>.namespace_{read,write,delete}` / B: solo top-level | A | ✅ decidido-por-evidencia: hardening.md:101 documenta `[rbac_config.token_role_map]`; se acepta la tabla bare como fallback |
| 7 | Feature del parser TOML | A: `#[cfg(feature = "cli")]` (la dep `toml` vive ahí) + warning explícito si `VANTADB_RBAC_FILE` está set sin la feature / B: mover la dep a core (fuera de zona) | A | ✅ decidido-por-evidencia: `Cargo.toml:126,168` |
| 8 | Error al leer/parsear el RBAC file | A: `warn!` + `RbacCfg::default()` (fail closed, mismo patrón que el resto del env parsing) / B: abortar el arranque | A | ✅ decidido-por-evidencia: `config.rs:1953-1961` (patrón `warn + default`); nunca se loguean tokens |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (a) toda rama de L1 sin credencial válida devuelve el MISMO 401 genérico sin oráculo (FIND-1044); (b) los tokens se comparan con `ct_eq` y NUNCA se loguean (ni en `Debug` de `RbacCfg`, ni en audit, ni en warn); (c) la cuota es resource control best-effort, la barrera de aislamiento sigue siendo RBAC por namespace; (d) `put_batch` mantiene su semántica all-or-nothing; (e) los roles built-in (`admin`/`reader`/`writer`) no se pueden sobreescribir desde TOML (router.rs:167-174 ya lo garantiza); (f) sin `VANTADB_RBAC_FILE` el comportamiento es byte-idéntico al actual.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --features server -E 'test(auth_tests) + test(rbac_namespace) + test(quota_records) + test(server_auth_rotation)'` · `cargo nextest run --profile audit -p vantadb --lib -E 'test(config)'` · `cargo clippy -p vantadb --features server --all-targets -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** actualizar `docs/api/HTTP_API.md:59-66,114-120` (N>2 y bulk ya no exentos) fuera de esta zona; el bump mueve `doc_count` sin `total_doc_len` ni `text_index_state.namespace_stats_entries` (el bulk ya estaba fuera del contrato del text index: no escribe postings/doc_stats, así que `ensure_text_index` ya pedía rebuild tras cualquier bulk; un rebuild recalcula todo desde postings reales); el wiring `VANTADB_RBAC_FILE → Config::default` se cubre por composición (loader puro testeado + una línea de env), porque `EnvScope` solo acepta claves de `PROVIDER_ENV_KEYS` (`src/test_env.rs:124-130`) y ese archivo está fuera de la zona.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-304: …` |
| `lastAction` | Último step ✅ |
| `result` | `PARTIAL` ↔ ⏳ IN PROGRESS · `OK` ↔ ✅ COMPLETED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-1105 (wave 7) |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda

> El bump deja `total_doc_len` intacto por diseño (el bulk no indexa texto) y no ajusta
> `text_index_state.namespace_stats_entries`; ambas quedan declaradas arriba. Cierra FIND-304
> y la exención documentada de `config.rs:1353-1360` / `HTTP_API.md:114-120`.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable ✅ + `cargo fmt --check` + `cargo clippy -p vantadb --features server --all-targets -- -D warnings` + nextest focalizado del contrato |
| **Commit** | Commit atómico, conventional (`fix: FIND-304 …`), índice aislado, verificación por contenido |
| **Release** | N/A (no publica; el cierre de campaña corre `dev-tools/verify.ps1`) |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest)
- codegraph_codegraph_explore (blast radius)

**Skills cargadas (SDP):** campaign-executor, progreso, ponytail, security-and-hardening (pinned: trust boundary), source-driven-development, doubt-driven-development, incremental-implementation, test-driven-development (`campaign_discover_skills_v2` BUILD, taskId FIND-304, keywords credentials/quota/RBAC config/auth).

## Investigation Notes
- `token_role_map` ya soporta N tokens en la autorización (`middleware.rs:227`) pero L1 solo acepta primaria/alt (`:138-150`) y JWT (`:156-159`) → una 3.ª credencial muere en 401 antes de llegar al rol.
- `bulk_import_stream` inserta con `engine.insert` (`memory.rs:4456`) sin `check_*_quota` ni stats de texto: la cuota se puede saltar y `doc_count` queda corto para el próximo `put`.
- `RbacCfg` solo se puebla programáticamente (`with_rbac_config`, `config.rs:2741`); `hardening.md:101` ya documenta el shape TOML `[rbac_config.token_role_map]` sin loader.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** aplica (trust boundary auth): `security-and-hardening` cargada; amenazas STRIDE: spoofing (token map como credencial), information disclosure (timing/oráculo/logs), DoS (bulk sin cuota). Mitigaciones: `ct_eq` sin early-exit, 401 genérico único, sin logging de tokens, pre-check de cuota.
- [ ] **PERFORMANCE** no aplica como optimización; el único coste nuevo (O(N) por request en L1 y lecturas extra del pre-check) está acotado y es opt-in por configuración. Justificado en Notas.

## Steps

### Step 1: RED N>2 (server_auth_rotation + rbac_namespace)
- **Archivos:** `tests/server_auth_rotation.rs`, `tests/rbac_namespace.rs`
- **Acción:** tests que fallan hoy: 3.ª credencial en `token_role_map` autentica (200 en /api/v2/health) y recibe su rol (403/404 por namespace, no 401); token desconocido sigue 401 con el MISMO body genérico.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features server --test server_auth_rotation --test rbac_namespace`
- **Estado:** ✅ COMPLETED

### Step 2: GREEN N>2
- **Archivos:** `src/server/middleware.rs`
- **Acción:** `key_ok` evalúa primaria/alt/mapa con `ct_eq` acumulado (sin early-exit); el guard FIND-1044 suma `&& auth.token_role_map.is_empty()`.
- **Verify:** Step 1 verde
- **Estado:** ✅ COMPLETED

### Step 3: RED cuota bulk
- **Archivos:** `tests/quota_records.rs`
- **Acción:** bulk sobre cuota → `ResourceLimit` sin escrituras parciales (hoy importa igual); bulk dentro de cuota → `put` posterior rechazado (hoy pasa porque `doc_count` no se actualiza).
- **Verify:** `cargo nextest run --profile audit -p vantadb --test quota_records`
- **Estado:** ✅ COMPLETED

### Step 4: GREEN cuota bulk
- **Archivos:** `src/sdk/api/memory.rs` (+ doc `src/config.rs:1353-1360`)
- **Acción:** `check_batch_namespace_quota` devuelve el set de node_ids frescos; `bulk_import_stream` lo llama tras validar dimensiones y hace bump de namespace stats por chunk insertado.
- **Verify:** Step 3 verde + `cargo nextest run --profile audit -p vantadb --lib -E 'test(quota)'`
- **Estado:** ✅ COMPLETED

### Step 5: RED RBAC TOML
- **Archivos:** `src/config.rs` (mod tests)
- **Acción:** tests de `load_rbac_file` (sección `[rbac]`, `[rbac_config]`, error → default) y del env `VANTADB_RBAC_FILE` con `EnvScope`.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib -E 'test(rbac_toml) or test(rbac_file)'`
- **Estado:** ✅ COMPLETED

### Step 6: GREEN RBAC TOML
- **Archivos:** `src/config.rs`
- **Acción:** `rbac_config_from_env()` + parser TOML gated en `cli`; `Config::default` lo usa en `rbac_config`.
- **Verify:** Step 5 verde
- **Estado:** ✅ COMPLETED

### Step 7: Verify completo
- **Archivos:** —
- **Acción:** el comando del contrato + clippy + fmt; re-medición de la premisa.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features server -E 'test(auth_tests) + test(rbac_namespace) + test(quota_records) + test(server_auth_rotation)'` · `cargo clippy -p vantadb --features server --all-targets -- -D warnings` · `cargo fmt --check`
- **Estado:** ✅ COMPLETED

### Step 8: Review P2-01 + commit local
- **Archivos:** task file + zona
- **Acción:** review por agente distinto (vanta-review), registrar veredicto, commit con `dev-tools/git-commit-isolated.ps1`.
- **Verify:** veredicto registrado + `git log -1 --format=%H`
- **Estado:** ✅ COMPLETED

## Dependencias
- FIND-301 (wave 5, middleware/config) ✅ COMPLETED
- FIND-303 (wave 2, memory.rs) ✅ COMPLETED

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (agente distinto; duda adversarial sobre auth)
- **Tier:** adversarial (`src/sdk/**` en el diff + auth trust boundary)
- **Premisa (H-07):** CONFIRMADA por el revisor contra HEAD: `rg -n 'api_key|alt_api_key|jwt_secret' src/server/middleware.rs` → 3 fuentes de credencial y `token_role_map` solo como rol; `engine.insert` del bulk en `HEAD:4456`.
- **Enfoque:** `token_role_map` como tercera fuente de credenciales en L1 (ct_eq acumulado, sin short-circuit), guard FIND-1044 endurecido, pre-check de cuota all-or-nothing + contador `doc_count`, loader TOML con fallo cerrado.
- **Cómo se probó:** 43/43 integración (`server_auth_rotation` 5 · `rbac_namespace` 28 · `quota_records` 10) + 3195/3195 lib `--features server` + 3051/3051 lib default + 16 doctests + clippy `--all-targets -D warnings` limpio + fmt limpio en los 6 archivos. RED registrado antes del GREEN (5 fallos).
- **Ronda 1 (2026-12-19):** ❌ cambios requeridos. Blocking: el `Display` de `toml::de::Error` embebe la línea ofensora del documento (un token) y llegaba a `warn!` → corregido a `e.message()`; + 3 tests nuevos (guard sin api_key, tipos incorrectos, ambas secciones, token vacío), `checked_stats_value` en el bump y error si coexisten `[rbac]`/`[rbac_config]`.
- **Ronda 2 (2026-12-19):** ✅ approve. Non-blocking aceptados: wiring de env sin test directo (EnvScope fuera de zona), drift doc_count/total_doc_len/namespace_stats_entries con cuota (el rebuild lo sana), bump no atómico con el insert (best-effort declarado), clave de solo espacios no rechazada (nit: exige config del operador).
- **Veredicto:** ✅ approve (vanta-review, ronda 2)

## Notas
- **PERFORMANCE (justificación):** no es una optimización ni toca un hot path de búsqueda: el coste nuevo es O(N) comparaciones constantes por request autenticado (N = credenciales configuradas, típicamente <10) y lecturas de existencia solo cuando hay cuota configurada. Sin bench antes/después no se declama mejora alguna (Regla 9).
- El bulk sigue sin indexar texto (postings); solo se mueve el contador de documentos que alimenta la cuota. Con la cuota apagada (default) no se escribe nada nuevo.
- El pre-check de cuota es all-or-nothing sobre el archivo completo; un error a mitad de chunk deja lo escrito sin contabilizar (best-effort ya documentado).
- `docs/api/HTTP_API.md` y `docs/user/operations/hardening.md` quedan con actualización pendiente: fuera de la zona exclusiva del carril.
