---
title: "FIND-301: RBAC por acción (NamespaceDelete) y trust en retrieval HTTP"
kind: task
status: completed
description: "AccessMode::Delete + Permission::NamespaceDelete con fallback a namespace_write (compat), RbacRoleCfg.namespace_delete aditivo, y trust en retrieval HTTP declarado vía ADR-propuesta"
id: FIND-301
---

# FIND-301: RBAC por acción (NamespaceDelete) y trust en retrieval HTTP

## Metadata
- **Plan file:** docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md (Task 14, wave 5)
- **Fuente:** Backlog fila `FIND-301` (lote 2026-12-18)
- **Esfuerzo:** 🟠 1-2sem (Appetite 3d)
- **Prioridad:** 🟠 Media
- **Tipo:** Rust (core/server)
- **Turns estimados:** 20
- **Medición:** `rg -n NamespaceDelete src` → 0; `rg -n "strict per-action separation is FIND-301" src/server/middleware.rs` → `:286`
- **Creado:** 2026-12-19
- **last-synced:** 2026-12-19
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/server/middleware.rs::auth_middleware` → `Rbac::can_access_namespace`; `src/server/router.rs::app_with_extra` → `Rbac::add_role` desde `state.rbac_config`; `ServerState`/`AuthState::new` (config → middleware) |
| Callees | `src/rbac.rs` (Permission/AccessMode/Rbac); `src/config.rs` (`RbacCfg`, `RbacRoleCfg`); `parking_lot::RwLock`; `axum` middleware |
| Implicaciones | Contrato público `RbacRoleCfg` gana un campo (`pub`) → `tests/api/public-api.txt` (snapshot) debe regenerarse al cierre de la wave. Doc `docs/api/HTTP_API.md:64` y `docs/user/operations/CONFIGURATION.md:90-91` quedan desactualizados (ver Deuda). Semántica de auth: DELETE deja de mapear a write a nivel namespace, pero conserva fallback → ninguna credencial pierde capacidades (monotónico). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/rbac.rs` (170L), `src/server/middleware.rs` (583L), `src/server/router.rs` (484L), `src/config.rs` (4029L), `tests/rbac_namespace.rs` (853L), `src/server/state.rs` (secciones AuthState/identity/extract_namespace/body_namespaces), `src/server/handlers.rs` (records_list 500-604, records_search 640-699), `vanta-memory/src/core/hooks/auto_recall.rs` (InjectionPolicy/TrustClass), `vantadb-mcp/src/config.rs` (injection_* 150-170), `docs/dev/architecture/adr/ADR-0046-schema-v2-migracion-unica.md` (D1 tabla, línea 112).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `src/rbac.rs` ← `src/server/middleware.rs` (`use crate::rbac::{AccessMode, Permission}`) y `src/server/router.rs` (`use crate::rbac::{Permission, Rbac}`); `src/config.rs::RbacRoleCfg` ← `src/server/router.rs`, `src/server/state.rs` (`RbacConfig`), `tests/rbac_namespace.rs`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n "namespace_write|namespace_read"` → `src/config.rs:311,314`, `src/server/router.rs:176,182`, `tests/rbac_namespace.rs:409-417,807-809`, `docs/api/HTTP_API.md:64,92`, `docs/user/operations/CONFIGURATION.md:90-91`, `tests/api/public-api.txt:2244-2245`. `rg -n "AccessMode::"` → `src/rbac.rs` (7), `src/server/middleware.rs:290,293,294,297`, `tests/rbac_namespace.rs:189,207` (solo comentarios).
- **Veredicto impacto:** medio. Auth es un trust boundary: el fallback obligatorio preserva capacidades; el riesgo real es que DELETE pierda el coarse check de write (mitigado: `is_write` incluye Delete) o que un rol sin grants pueda borrar (mitigado: se mantiene fail-closed).

## Contrato

`cargo nextest run --profile audit -p vantadb --test rbac_namespace` (26+), `-p vantadb --lib rbac` (9+), `-p vantadb --test cli_server_auth_tests` (27) pasan, clippy/fmt verdes, y se cumple: `AccessMode::Delete` mapea a `Permission::NamespaceDelete(ns)` con **fallback a `NamespaceWrite(ns)`** cuando el rol no declara delete; `RbacRoleCfg.namespace_delete` es aditivo (default vacío); el retrieval HTTP (`records_search`/`records_list`) no filtra trust y la decisión queda declarada en una ADR-propuesta (sección `## ADR-propuesta`).

## Spec (SDD — feature-add: campo público nuevo en `RbacRoleCfg`)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Semántica del fallback write→delete | A: por namespace (`delete(ns) \|\| write(ns)`) — nunca quita un grant existente / B: estricto si el rol declara delete en cualquier ns — un grant nuevo de delete degradaría en silencio otros ns | A | ✅ decidido-por-evidencia: compatibilidad obligatoria (plan row "fallback a write si el rol no declara namespace_delete"; Risk Register 🟡×🟠 "credenciales rotas") |
| 2 | Check coarse (global) de DELETE | A: sigue pidiendo `Permission::Write` (status quo) / B: `Delete \|\| Write` — honra `Permission::Delete` pero amplía privilegios | A | ✅ decidido-por-evidencia: B es un cambio de auth no pedido; `Permission::Delete` global queda como hoy (sin uso fuera de Admin), documentado |
| 3 | Label `enforced` del audit | A: por modo (`delete`) / B: legado (`write`) | A | ✅ decidido: el label nombra el modo de la check; el fallback es interno a `can_access_namespace`. El test existente que fija `enforced=write` se actualiza |
| 4 | Trust en retrieval HTTP | A: implementar filtro (requiere store de clasificación en `ServerState` + decisión de wire + tocar handlers/state fuera de zona) / B: declararlo con ADR-propuesta en el task file | B | ✅ decidido-por-evidencia: instrucción del orquestador ("si no cabe, documentalo con ADR-propuesta, no lo improvises") + Risk Register 🟢×🟡 "trust oculta hits" |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. Toda credencial que podía borrar antes (rol con `namespace_write` del ns, o write global en el coarse check) sigue pudiendo borrar después (fallback obligatorio).
  2. Un rol namespace-scoped sin `namespace_write` ni `namespace_delete` del ns NO puede borrar (403, fail closed).
  3. `admin` sigue bypasseando (`Permission::Admin` short-circuit).
  4. DELETE sigue exigiendo token autorizado (L1) y el Bearer nunca llega al audit.
  5. `Permission::Delete` global no cambia de semántica.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --test rbac_namespace` · `-p vantadb --lib rbac` · `-p vantadb --test cli_server_auth_tests` · `cargo clippy -p vantadb --all-targets -- -D warnings` · `cargo fmt --check`.
- **Deuda pendiente:** regenerar `tests/api/public-api.txt` (campo público nuevo; job `public-api-snapshot` con nightly, golden compartido con los demás carriles de la wave → se regenera al cierre de la wave, no por carril). `docs/api/HTTP_API.md` y `docs/user/operations/CONFIGURATION.md` SÍ se actualizaron (fuera de la zona declarada) porque `scripts/validate-docs-coverage.ps1` falla si un campo público nuevo no está documentado.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-301: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `PARTIAL` ↔ ⏳ IN PROGRESS |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | FIND-399 (wave 5, docs sweep) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Deuda registrada (≤0, justificada en Notas) — la deuda nueva (public-api.txt + docs sin actualizar) se compensa cerrando el gap de auth por acción que la propia fila declara (`NamespaceDelete` inexistente); sin cambios de dependencias ni `unsafe`.

> Regla 6 (AGENTS.md): toda deuda nueva introducida debe compensar deuda
> existente — el saldo neto por PR es 0 o negativo.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable del task file se cumple + capa determinista (fmt, clippy, nextest de los 3 targets) + tests del cambio pasan |
| **Commit** | Commit atómico, conventional commit, `git diff` limpio, verificación mecánica |
| **Release** | N/A (sin cambio de packaging; el snapshot público se regenera al cierre de la wave) |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest)
- codegraph_codegraph_explore (blast radius)
- campaign_verify_cmd (puede devolver -1 en Windows: correr por shell)

**Skills cargadas (SDP):** campaign-executor (base), progreso (base), ponytail (base, plugin), security-and-hardening (pin trust boundary), source-driven-development (base Rust core), doubt-driven-development (base Rust core), incremental-implementation (lifecycle BUILD), test-driven-development (lifecycle BUILD)

## Investigation Notes
- `Permission` y `AccessMode` son `pub(crate)`: el cambio de enum NO toca la API pública. `RbacRoleCfg` es `pub` (re-exportado por `vantadb::config`): el campo nuevo sí lo es.
- El middleware solo aplica el RBAC namespace-scoped a `AuthIdentity::Transport` con rol en `token_role_map`; identidades L2/L3 autorizan aguas abajo.
- `is_body_namespace_route` solo cubre POST: los DELETE con namespace en query/path ya se extraen; un `DELETE /api/v2/records` sin namespace cae al coarse check (write) → un rol solo-delete no puede borrar "todo" (fail closed, correcto).
- Trust hoy: `TrustClass::{Trusted,Tainted}` vive en `vanta-memory/src/core/hooks/auto_recall.rs:124-131` con `InjectionPolicy` (`:136-142`); el server HTTP no tiene store de clasificación (`rg -n "TrustClass|tainted" src/server src/config.rs` → 0). `vantadb-mcp/src/config.rs:158-166` sí expone `injection_tainted` (MCP, no HTTP). ADR-0046:112 declara "namespaces trusted/tainted (MGR-04)" como capacidad diferida a v1.0.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — (1) fallback por-namespace vs rol: resuelto por compatibilidad; (2) trust: resuelto → ADR-propuesta |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Context Save Point

- `cargo nextest run --profile audit -p vantadb --lib rbac` → **13/13** (baseline real 10, el plan decía 9).
- `cargo nextest run --profile audit -p vantadb --features server --test rbac_namespace` → **27/27** (baseline 26, +1 nuevo).
- `cargo nextest run --profile audit -p vantadb --features server --lib "server::routing::auth_tests"` → **27/27** (el target `cli_server_auth_tests` es el módulo `src/server/cli_server_auth_tests.rs` dentro de la lib, no un target de integración; requiere `--features server`).
- `cargo fmt --check` → OK · `cargo clippy -p vantadb --features server --all-targets -- -D warnings` → OK.
- `rg -n NamespaceDelete src` → 0 (fila) → 10 al cerrar (el gap se cerró por diseño). `rg -n "strict per-action separation is FIND-301" src/server/middleware.rs` → `:286` (fila) → 0 al cerrar (comentario retirado).

## Fase 1 — Evidencia de Debugging (GATE — solo tipo Bug)

No aplica: tarea de feature/hardening (`feat:`), no bug con causa raíz desconocida.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica (auth/RBAC, trust boundary): se cargó `security-and-hardening`. Hallazgos → Notas: el cambio es monotónico (solo agrega capacidad con grant explícito), el coarse check no se amplía, y el filtro de trust NO se implementa sin decisión de wire (ADR-propuesta).
- [ ] **PERFORMANCE** — no aplica: el cambio agrega un match de enum en el path de auth (O(1) por request, sin allocs nuevas: `namespace.to_string()` ya existía en Read/Write); no toca hot paths de búsqueda/ingesta.

## Steps

### Step 1: RED unitario en `src/rbac.rs` (delete explícito, fallback, denegación, admin)
- **Archivos:** `src/rbac.rs`
- **Acción:** agregar tests: `test_rbac_can_access_namespace_delete_explicit_grant`, `test_rbac_can_access_namespace_delete_falls_back_to_write`, `test_rbac_can_access_namespace_delete_denied_for_read_only`, extender `test_rbac_admin_can_access_any_namespace` con `AccessMode::Delete`.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib rbac` → falla por compilación (variantes inexistentes).
- **Estado:** ✅ COMPLETED

### Step 2: GREEN en `src/rbac.rs` (`NamespaceDelete` + `AccessMode::Delete` + fallback)
- **Archivos:** `src/rbac.rs`
- **Acción:** agregar `Permission::NamespaceDelete(String)`, `AccessMode::Delete`, y el mapeo con fallback a `NamespaceWrite`.
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib rbac` → verde.
- **Estado:** ✅ COMPLETED (13/13: baseline real 10, no 9)

### Step 3: RED integración `tests/rbac_namespace.rs` (rol delete-only borra su ns, no el ajeno, no escribe)
- **Archivos:** `tests/rbac_namespace.rs`
- **Acción:** test `delete_only_scoped_role_can_delete_own_namespace_but_not_write` (rol con `namespace_delete: ["alpha"]` sin write → DELETE alpha ≠ 401/403; DELETE beta 403; POST alpha 403) usando `RbacRoleCfg` con el campo nuevo (falla por compilación hasta Step 4).
- **Verify:** `cargo nextest run --profile audit -p vantadb --features server --test rbac_namespace` → 4× E0560 (campo inexistente).
- **Estado:** ✅ COMPLETED

### Step 4: GREEN `src/config.rs` + `src/server/router.rs` (`namespace_delete` aditivo y registrado)
- **Archivos:** `src/config.rs`, `src/server/router.rs`
- **Acción:** campo `pub namespace_delete: Vec<String>` con doc (default vacío por `Default`), mapeo a `Permission::NamespaceDelete` en `app_with_extra`.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features server --test rbac_namespace` → 26/27 (el nuevo test aún falla: el middleware todavía mapea DELETE a write).
- **Estado:** ✅ COMPLETED

### Step 5: `src/server/middleware.rs` (DELETE → AccessMode::Delete; coarse write intacto; audit `enforced=delete`)
- **Archivos:** `src/server/middleware.rs`, `tests/rbac_namespace.rs`
- **Acción:** mapear DELETE a `AccessMode::Delete`, `is_write` incluye Delete (coarse check sin cambio), label `enforced` por modo, comentarios actualizados; actualizar `rbac_delete_denial_is_audited_with_action_delete` a `enforced=delete` y el comentario de `tenant_delete_is_namespace_scoped` (prueba el fallback).
- **Verify:** `cargo nextest run --profile audit -p vantadb --features server --test rbac_namespace` → 27/27 · `--lib "server::routing::auth_tests"` → 27/27.
- **Estado:** ✅ COMPLETED

### Step 6: Trust en retrieval HTTP → ADR-propuesta (sin código)
- **Archivos:** `docs/dev/tasks/FIND-301.md`
- **Acción:** documentar la propuesta (§ `## ADR-propuesta`), la medición (0 hits de trust en `src/server`/`src/config.rs`) y las opciones; registrar deuda de docs/public-api.
- **Verify:** `rg -n "TrustClass|tainted" src/server src/config.rs` → 0 (medición re-ejecutable).
- **Estado:** ✅ COMPLETED

## Dependencias
- FIND-122 (wave 5, no comparte ficheros) — su edición concurrente de `src/search_profile.rs` puede romper la compilación del árbol compartido mientras corre; reintentar el verify.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (agente distinto; sesión `ses_d7273eacfffeYwri6HdNEC0IIE`, lanzada 2026-12-19; retry con el modelo de la sesión por cuota del pin original)
- **Premisa (H-07):** confirmada — re-ejecutada por el revisor: `rg -n NamespaceDelete src` → 0 → 10 hits (el 0 era "el gap existe": cierre legítimo del contrato, no invalidación); `rg -n "strict per-action separation is FIND-301" src/server/middleware.rs` → :286 → 0; `rg -n "TrustClass|tainted" src/server src/config.rs` → 0.
- **Enfoque:** aprobado. Fallback por-namespace monotónico (nunca quita un grant); coarse check intacto; `Permission::Delete` global con semántica sin cambios. Nit no bloqueante: la fila decía "si el rol no declara namespace_delete" (lectura role-level) vs la implementación per-namespace (Spec #1 documenta el porqué).
- **Cómo se probó:** el revisor corrió `--test rbac_namespace` 27/27 · `--lib rbac` 13/13 · `--lib "server::routing::auth_tests"` 27/27 · `cargo fmt --check` exit 0. TDD verificado: el test de integración falla de verdad sin el cambio de middleware; los unitarios son RED por compilación. (clippy no re-corrido por el revisor; el autor lo reportó verde.)
- **Checklist anti-hábitos tóxicos** (contrato de comportamiento — el revisor verifica que el implementador NO haya incurrido en ninguno antes de aprobar; fuente: contrato de `prompts/recitation-template.md`):
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial.
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Verificar cobertura SDP (v3): `SKILLS_CARGADAS` cubre el dominio (auth/RBAC Rust core).
- **Veredicto:** ✅ approve

## ADR-propuesta (trust en retrieval HTTP) — decisión declarada, no implementada

**Contexto (medido):**
- `TrustClass::{Trusted,Tainted}` y `InjectionPolicy` viven en `vanta-memory/src/core/hooks/auto_recall.rs:124-190`; clasifican un namespace por prefijo y gobiernan la inyección a prompts, no el retrieval HTTP.
- `vantadb-mcp/src/config.rs:158-166` expone `injection_tainted`/`injection_include_tainted` para MCP; el server HTTP no tiene equivalente: `rg -n "TrustClass|tainted" src/server src/config.rs` → 0.
- `records_search` (`src/server/handlers.rs:644`) y `records_list` (`:506`) devuelven `MemoryRecord`s sin ninguna noción de trust; `search_all`/list-all cruzan todos los namespaces.
- ADR-0046:112 ya declara "namespaces trusted/tainted (MGR-04)" como capacidad diferida a v1.0.

**Opciones:**
- **A. Filtro opt-in en el server (recomendado a futuro):** campo `Config.retrieval_tainted: Vec<String>` (+ `include_tainted: bool`, default `false` = sin cambio de comportamiento) reusando la normalización boundary-aware de `InjectionPolicy`. El filtro se aplica post-recall en `records_search`/`records_list` sobre `record.namespace`, y las denegaciones se reportan (campo `filtered_tainted: usize` en la respuesta) en vez de ocultarse. Tradeoff: +1 campo de config, +2 puntos de filtro, respuesta con señal nueva.
- **B. Solo para `AuthIdentity::User`:** filtrar únicamente cuando la identidad es L3 User (un agente que consume contexto), dejando Transport/Service intactos. Tradeoff: depende de la resolución L3 y deja el caso transport sin cubrir.
- **C. No filtrar; documentar que trust es responsabilidad del host:** tradeoff: el server entrega todo y el host (MCP/agent) filtra; es el status quo y no cierra el contrato de la fila.

**Recomendación:** A, con default off y señal explícita en la respuesta; requiere decisión del owner (cambio de wire + semántica de auth/retrieval) y una ADR humana. **No se implementa en esta tarea**: el store de clasificación viviría en `ServerState`/`Config` (`src/server/state.rs`) y los puntos de filtro en `src/server/handlers.rs`, ambos fuera de la zona exclusiva de esta wave, y una decisión de wire improvisada violaría la Regla 5/7.

## Notas
- `AccessMode::Delete` es `pub(crate)`: no cambia la API pública; solo `RbacRoleCfg.namespace_delete` lo es.
- El fallback se implementa por namespace (no por rol) para que un grant nuevo de delete nunca reduzca capabilities existentes (monotónico).
- `enforced=delete` en el audit: el fallback queda dentro de `can_access_namespace`; `scope=namespace` indica que el check corrió.
- NOTICED BUT NOT TOUCHING: `Permission::Delete` global sigue sin uso en el coarse check (status quo, documentado en Spec #2).
- **Post-review P2-01 (no bloqueantes, dispuestos):**
  1. `tests/api/public-api.txt` sin `namespace_delete` → declarado como deuda: golden compartido, se regenera al cierre de la wave con el job nightly (`public-api-snapshot`).
  2. El assert `write == 403` del test de integración no aísla el check de write por namespace (también lo deniega `require_coarse`) → aceptado: el path write-quedó cubierto por el unitario `test_rbac_can_access_namespace_delete_explicit_grant` (`!can_access_namespace(..., Write)`), que sí aísla el predicado.
  3. `enforced=delete` con coarse write-class puede confundir → aceptado: `scope=namespace` en el mismo reason lo aclara y el significado quedó documentado en `HTTP_API.md`.
