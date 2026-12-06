---
title: "FIND-188 - quarantine: 7 operaciones medidas x 3 superficies; solo se expone el loop roto"
kind: task
status: completed
description: "Medición operación por operación (7 ops x HTTP/MCP/CLI): 5 de 21 celdas ya verdes, no 0 — T1 y la vista de search viajan por serde. Faltaba el loop de revisión (apply/promote/reject) y el arg de import: expuesto en HTTP y MCP. En CLI no se agrega nada: Put no acepta quarantine, no hay consumidor. 86 tools MCP (85 antes)."
tags: [vantadb, quarantine, adr-046, mcp, http, superficie]
---

# FIND-188: qué operaciones de cuarentena faltaban de verdad en HTTP/MCP/CLI

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md:45`
- **Fuente:** `docs/dev/Backlog.md:186` (fila `FIND-188`), origen review SCH-07 §Pendientes
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** feature-add (exposición de superficie) — no fix
- **Medición:** `rg -n "quarantine" src/server/handlers.rs` → **1** hit (un comentario) · `rg -n "quarantine_apply\|quarantine_promote\|quarantine_reject" -g "!tests/**" -g "!src/sdk/**"` → **0** callers de producción · al cerrar: **3** ops expuestas en HTTP + MCP, 0 en CLI (declarado)
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ✅ COMPLETED — decisión del owner: opción A (medir primero, exponer solo lo que falte)

## Decisión del owner (2026-12-06): opción A

La fila afirmaba «quarantine ops (T2/T4) + args de import quarantine **no expuestos** en
HTTP/MCP/CLI». Se midió **operación por operación** antes de escribir una línea, porque
`tools.rs` ya menciona `quarantine` 23 veces y `handlers.rs` una: la fila podía estar
describiendo un hueco más grande o más chico de lo que es.

Resultado de la medición: **la premisa es verdadera solo para 3 de las 7 operaciones**, y
para esas 3 el hueco es real y tiene consumidor. Las otras 4 ya viajan por `serde` sin que
nadie las haya cableado a mano.

## Medición: 7 operaciones × 3 superficies

Operaciones que el core expone (`src/sdk/api/memory.rs`, `src/sdk/types/record.rs`,
`src/sdk/serialization/impl_export.rs`):

| # | Operación core | Símbolo | HTTP | MCP | CLI |
|---|---|---|---|---|---|
| 1 | T1 flag de escritura | `MemoryInput.quarantine` (`record.rs:222`) | ✅ `POST /api/v2/records[/batch]` deserializa `MemoryInput` (`handlers.rs:250,261`) | ✅ `memory_put` / `memory_put_batch` arg `quarantine` (`tools.rs:110,148`) | ❌ `Put` solo `--namespace/--key/--payload/--vector/--metadata` (`cli.rs:50-66`) |
| 2 | T3 vista en search | `MemorySearchRequest.include_quarantined` (`vector_types.rs:154`) | ✅ `POST /api/v2/search` deserializa el request completo (`handlers.rs:559`) | ✅ `memory_search` / `search_with_method` / `search_multi` (`tools.rs:428,500,545`) | ❌ hardcode `false` (`cli_handlers/search.rs:92,461,537`) |
| 3 | T3 vista en list | `MemoryListOptions.include_quarantined` (`record.rs:528`) | ❌ `ListParams` sin el campo (`handlers.rs:401-410`) | ✅ `memory_list` (`tools.rs:261`) | ❌ hardcode `true` (`cli_handlers/namespace.rs:111`, `data.rs:49`) |
| 4 | T1c arg de import | `import_records(_, quarantine)` (`impl_export.rs:448`) · `import_file(_, quarantine)` (`:530`) | ❌ hardcode `false` (`handlers.rs:836,843`) | ❌ tool `import` solo `content` (`tools.rs:1034`); dispatch hardcode `false` (`:3508`) | ❌ `Import` solo `--in` (`cli.rs:125-129`) |
| 5 | T1d apply | `quarantine_apply` (`memory.rs:2962`) | ❌ | ❌ | ❌ |
| 6 | T2 promote | `quarantine_promote` (`memory.rs:3017`) | ❌ | ❌ | ❌ |
| 7 | T4 reject | `quarantine_reject` (`memory.rs:3064`) | ❌ | ❌ | ❌ |

**Recuento:** 7 operaciones · HTTP 2/7 · MCP 3/7 · CLI 0/7. Celdas verdes: 5 de 21.

`enter_quarantine` (`memory.rs:286`) **no** cuenta como operación: es `pub(crate)`, un
helper interno de T1/T1c/T1d, no superficie.

### Lectura de la tabla (por qué no es 0)

- **T1 y T3-search ya viajan sin cableado.** `records_put` recibe `Json<MemoryInput>` y
  `records_search` recibe `Json<SearchPageRequest>` cuyo `request` es el
  `MemorySearchRequest` completo: los campos entran por deserialización. Un grep por el
  literal `quarantine` en `handlers.rs` devuelve 1 hit y **no** mide esto — medirlo así es
  el error que esta tarea evitó.
- **El loop de revisión está partido.** El motor deja entrar contenido a cuarentena
  (T1 en las 3 superficies de escritura, T1c vía SDK) pero en HTTP y MCP **no hay forma de
  sacarlo**: solo `quarantine_promote`/`quarantine_reject` la retiran (ADR-046 §D5, y
  `openapi.yaml:1153` lo dice al documentar el purge). Un registro en cuarentena no
  es enumerable ni visible en `search`/`list`/`recall` (el point-read `get` **sí** lo
  devuelve, con su estado a la vista: corregido en la ronda 2 del review) y no expira
  por TTL: sin las ops de salida queda retenido para siempre. Eso es el hueco con
  consumidor.
- **CLI no tiene punto de entrada.** `vanta-cli put` no acepta cuarentena, así que el
  operador no puede crear un registro en cuarentena desde el CLI; y `list`/`search`
  pasan el flag hardcodeado, no lo exponen. Agregar `quarantine apply/promote/reject` al
  CLI sería una escalera de 4 subcomandos para un estado que ese canal no puede producir —
  exactamente lo que `FIND-210` castigó. **No se agrega; se declara.**

## Qué se expuso (y qué no)

| Superficie | Agregado | Por qué tiene consumidor |
|---|---|---|
| **MCP** | tool `memory_quarantine` (`op: apply\|promote\|reject`, `reason?` para apply) | `memory_put` ya acepta `quarantine:true` y `memory_list`/`memory_search` ya aceptan `include_quarantined`: el agente puede crear y ver contenido en cuarentena pero no resolverlo. Un tool, tres ops (envoltorio fino sobre el SDK: validación y política viven en el core) |
| **MCP** | arg `quarantine` en el tool `import` | import masivo de contenido no confiable es el caso canónico de T1c (`reason=unreviewed_import`) |
| **HTTP** | `POST /api/v2/records/{ns}/{key}/quarantine` con `{op, reason?}` | mismo loop roto: `records_put` acepta `quarantine` y `records_search` acepta `include_quarantined` |
| **HTTP** | `ImportRequest.quarantine` | idem T1c |
| **HTTP** | `ListParams.include_quarantined` | enumerar la cola de cuarentena es el paso previo del review; `list` es el único camino de enumeración (search exige query) |
| **CLI** | **nada** | sin `--quarantine` en `put` no hay estado que resolver; agregar la escalera completa es una feature de UX del CLI, no una exposición faltante |

### Perfil `brain` (default): por dispatch, no por listado

`memory_quarantine` **no** entra en los 16 del perfil `brain`: ese número es un
contrato con test propio (`test_mcp_tool_profiles` → 16) y es la superficie
cognitiva compacta que existe para no inflar el presupuesto de tokens. El loop
igual se cierra ahí porque `brain` en modo no estricto permite `tools/call` de
cualquier tool conocido (`MCP.md:350`), y el nombre es descubrible por
`vanta://tools/catalog` — que es exactamente donde se agregó. Meter la op 17
habría roto un contrato ajeno para ganar un listado.

## Impacto mapeado (Regla 0)

- **Archivos leídos completos:** `src/sdk/api/memory.rs` (286, 2938-3070 vía codegraph),
  `src/sdk/types/record.rs` (184-260, 493-550), `src/sdk/serialization/impl_export.rs`
  (420-540), `src/server/handlers.rs` (250-270, 401-441, 557-600, 765-860),
  `src/server/list_records.rs` (85-135), `src/server/router.rs` (170-290),
  `vantadb-mcp/src/handlers/tools.rs` (18-67, 88-160, 1004-1092, 2285-2325, 3475-3516,
  1300-1480), `vantadb-mcp/src/handlers/resources.rs` (35-115),
  `vantadb-mcp/tests/mcp_tests.rs` (5300-5600), `docs/api/openapi.yaml` (301-470, 515-630),
  `docs/dev/tasks/closed/SCH-07.md` (§Pendientes).
- **Referencias hacia dentro:** `quarantine_apply/promote/reject` tienen **0 callers de
  producción** hoy (solo `tests/quarantine_containment.rs` y `vantadb-mcp/tests/mcp_tests.rs:6973`).
  Tests que dependen de los conteos MCP: `test_mcp_tool_annotations_coverage` (85),
  `test_mcp_tool_profiles` (85/39/38/22/16), `test_initialize_tool_count_matches_tools_list`,
  `test_tool_catalog_total_matches_its_families` (deriva de las familias), y los tests
  in-module de `tools.rs:5490-5530`. El conteo de `initialize` y el `total_tools` del
  catálogo **se derivan**, no son literales (`FIND-908`).
- **Referencias salientes:** `MemoryListOptions.include_quarantined` (`record.rs:528`),
  `Embedded::quarantine_*` (público, sin cambios), `scripts/check_openapi_parity.mjs`
  (compara `router.rs` ↔ `openapi.yaml`).
- **Veredicto impacto:** no toca `src/sdk/**` (los 3 símbolos ya son públicos: la tarea
  **no agrega API Rust nueva**), ni `wal.rs`/`vector/`/`storage/`. Lo wire-adyacente es
  `openapi.yaml` (tier adversarial → review por agente distinto) pero es aditivo: un path
  nuevo y dos campos opcionales. Los conteos MCP suben 1 en 4 perfiles; los tres tests que
  los fijan se actualizan y uno nuevo los prueba end-to-end.

## Steps

| # | Step | Estado |
|---|------|--------|
| 1 | RED: test MCP de loop completo (put quarantine → oculto → promote → visible; reject → borrado) + assert de `memory_quarantine` en el catálogo | ✅ |
| 2 | GREEN MCP: schema + dispatch + `memory_tools` + catálogo + arg de import | ✅ |
| 3 | GREEN HTTP: endpoint `/quarantine` + `ImportRequest.quarantine` + `ListParams.include_quarantined` | ✅ |
| 4 | `openapi.yaml` + parity; conteos MCP; docs `MCP.md`/`HTTP_API.md` | ✅ |
| 5 | VERIFY: fmt + clippy + nextest (`vantadb` con `--features server`, `vantadb-mcp`) + parity | ✅ |

## Verificación
- `cargo fmt --check` → OK
- `cargo clippy -p vantadb --features server --all-targets -- -D warnings` → OK
- `cargo clippy -p vantadb-mcp --all-targets -- -D warnings` → OK
- `cargo nextest run -p vantadb-mcp` → **337/337** (incluye `test_mcp_quarantine_lifecycle_ops_and_import_flag` y los 5 de conteo: annotations, profiles, initialize, catalog, api04)
- `cargo nextest run -p vantadb --features server --lib quarantine_ops_close_the_review_loop_over_http` → **PASS**
- `cargo nextest run -p vantadb --features server --test openapi_yaml_parity` → **11/11**
- `node scripts/check_openapi_parity.mjs` → `39 paths, 46 operations` · `Parity OK` (antes: 38 / 45)
- `node scripts/docs/gen-index.mjs --check` → exit 0
- `pwsh scripts/validate-docs-coverage.ps1` → **exit 1 SOLO por drift pre-existente del espejo de skills** (`skills\vantadb-mcp\SKILL.md`, FIND-83): las 7 líneas de cobertura dicen `ok` (57 items MCP incluido) y `git status` muestra `skills/` sin tocar.

### Nota de entorno (no es deuda de esta tarea)
La primera corrida de `cargo nextest -p vantadb-mcp` falló en **11 tests** con
`StorageFull` (`Io(Os { code: 112 })`) y `cargo nextest -p vantadb --features server`
no podía linkear: el volumen `C:` llegó a **0 MB libres** por los artefactos de otros
carriles. Se liberaron dos directorios de `target/` **fríos y regenerables**
(`target/wasm32-unknown-unknown`, mtime 2026-12-05 23:38, y `target/debug/examples`)
y las suites pasaron completas. Ningún artefacto nativo de un carril vivo se tocó.


## Review (GATE P2-01)
- **Tier:** adversarial (`docs/api/**` en el diff).
- **Reviewer:** `vanta-review` (contexto fresco, sesión `ses_db51cb726ffeMgKp3qbV6p8In6`; autor en `ses_*` del carril web).
- **Veredicto 1:** 🔴 **changes-required** — 2 Required, 0 Critical, 7 Optional, 4 nits.
- **Lo que el reviewer re-ejecutó contra `HEAD`** (no contra el árbol cambiado): las 3 mediciones de la fila se sostienen; **1 sub-afirmación refutada** («ilegible por default» — `Embedded::get` no filtra).
- **Required aplicados:**
  - **R1** `format:"bulk"` + `quarantine:true` era un **no-op silencioso** con 200 sobre un control de confianza. Ahora **fail-closed**: `400` con el mensaje que nombra la combinación (`handlers.rs`, guard antes de `run_db_op`), + assert en `quarantine_tests.rs` + openapi/HTTP_API.
  - **R2** la doc pública decía «excluded from default retrieval» y el `GET` por key devuelve el registro con estado visible (ADR-0046 §D5, `memory.rs:1920`). Corregido en los 4 sitios a «excluded from default **search/list/recall**» + frase explícita sobre el point-read.
- **Optional/nits aplicados (baratos y correctos):** O1 (normalización de `op` en HTTP eliminada → igual que MCP, case-sensitive), O3 (el tally derivado 91/99 no cerraba: reemplazado por la definición `tool_is_knowed` = `full` 86 ∪ `brain` 16 ∪ 9 absorbed, sin total de prosa), O4 (`docs/api/mcp/index.md` 84 → 86), O6 (`reject` vs `DELETE` genérico: guard + camino del vencido), N1 (comentario 22+6+5+1+5=39 → 23…=40).
- **Optional declinadas:** O2 (DTO compartido `MemoryRecord::quarantine_state()` — hoy dos serializadores, sin test que los ate; refactor de 3 archivos para un riesgo nulo mientras los campos no crezcan → `ponytail`), O5 (asimetría `brain`: documentada, el loop se cierra por `tool_is_known` en no-strict), O7 (test RBAC del path nuevo — el claim se verificó por lectura del código: `starts_with("/api/v2/records")` → `extract_namespace` → `AccessMode::Write`; el harness e2e corre sin auth).
- **Riesgo residual declarado por el reviewer:** ninguno en HTTP/MCP; el único hueco que esta tarea deja es el ya conocido del CLI (`put` no produce el estado).
- **Nits de la ronda 2 aplicados** (todos de exactitud literal, sin cambio de runtime): N1 (ledger de `MCP.md`: «default retrieval» → search/list/recall), N2 (`FIND-188.md`: «ilegible» → «no enumerable ni visible en search/list/recall; el point-read `get` sí lo devuelve»), N3 (`docs/api/mcp/index.md:22`: `Full` 84 → 86, defecto pre-existente), N4 (`quarantine_state_json`: el doc comment afirmaba paridad absoluta con MCP; ahora dice que es convención sin invariante testeado y nombra el follow-up), N5 (rustdoc de `ImportRequest.quarantine`: «Ignored for bulk» → «Rejected with 400», el último resto de R1).
- **Veredicto 2:** ✅ **APPROVE** — `vanta-review`, ronda 2, contexto fresco. 0 Required abiertos; R1/R2 verificados por ejecución y lectura por el propio revisor (337/337, 11/11, PASS, parity 39/46, fmt/clippy 0). Riesgo residual declarado: **N6** (el árbol lleva archivos de otros carriles — `src/sdk/search/tests.rs` de FIND-1007 y `docs/dev/workflow/PUBLISH.md`; se stagea por tarea al commitear).
- **Deuda declarada al cerrar:** (a) O2 — unificar la forma de respuesta de los dos transports en un accessor de `MemoryRecord`; (b) O7 — test RBAC del path nuevo con un rol namespace-scoped; (c) el hueco del CLI que la fila nombraba y que esta tarea **no** cubre por falta de punto de entrada.
