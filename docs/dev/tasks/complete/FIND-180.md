---
title: "FIND-180: $or no representable en filtros de bindings"
kind: task
status: completed
description: "MemoryFilter es AND-only plano y los parsers DSL no conocen $or: se malinterpreta como nombre de campo. Se agrega FilterAny (OR de cláusulas AND) aditivo con evaluación por rama, métodos list/count/delete con $or y la clave $or en los parsers Python/MCP/CLI, con cap de 64 ramas. TS/Node/WASM ausentes en este checkout → FIND documentado."
---

# FIND-180: `$or` no representable en filtros de bindings

## Metadata
- **Plan file:** docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md (Task 7, wave 2)
- **Fuente:** Backlog.md (fila FIND-180) · Spec preparada: docs/dev/research/find-180-filtros-or-spec.md (commit dd7eb3690, 11 pasos T0-T10)
- **Esfuerzo:** 🟢 1d (appetite 3d)
- **Prioridad:** 🟡 Media
- **Tipo:** Mixto (Rust core + Python + MCP + CLI)
- **Turns estimados:** 20
- **Medición:** `rg 'Or|AnyOf' src/parser src/query.rs src/sdk/types/record.rs` → 0 variantes (antes) · `(Select-String docs/dev/research/find-180-filtros-or-spec.md '^\| \`FIND-180-T').Count` → 11
  - Nota H-07 (review L-a): el patrón literal devuelve **1** en HEAD (`PartialOrd` en un doc-comment, `record.rs:15`), no 0; el claim real —0 variantes `Or`/`AnyOf` en `FilterOp`— se sostiene (`record.rs:28-45` en HEAD). Al cerrar, el patrón encuentra los `FilterAny` nuevos por diseño.
- **Creado:** 2026-12-17T01:24
- **last-synced:** 2026-12-17T04:05
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `Embedded::list` ← server HTTP (`src/server/list_records.rs`, `handlers.rs`), MCP (`handlers/tools.rs`), CLI (`cli_handlers/*`), `vanta-memory`, `vanta-proxy`, Python binding; `count`/`delete_by_filter` ← Python (`lib.rs`), MCP (`tools.rs`), CLI (`crud.rs`) |
| Callees | `matches_advanced_filters` (`serialization/mod.rs:1073`), `MemoryFilter`/`FilterOp` (`types/record.rs:27-56`), parsers `parse_filter_ops` (MCP), `parse_filter_json` (CLI), `py_dict_to_filter_ops` (Python) |
| Implicaciones | Aditivo: `MemoryFilter` AND intacto, `MemoryListOptions` intacto (wire sin cambio → cero breaking en 122 literales de 70 archivos). Nuevos símbolos públicos (`FilterAny`, `MAX_FILTER_ANY_BRANCHES`, 3 métodos) → golden `tests/api/public-api.txt` se regenera. `$or` en `search.filters` se rechaza explícito (sigue igualdad plana). `export_namespace` no se expone con `$or` (FIND). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/types/record.rs` (:1-120, :480-719, :1090-1169) · `src/sdk/serialization/mod.rs` (:980-1099) · `src/sdk/api/namespaces.rs` (:1-399) · `vantadb-python/src/convert.rs` (:730-999) · `vantadb-python/src/lib.rs` (:470-529, :1280-1459) · `vantadb-mcp/src/validation.rs` (:300-379, :650-719) · `vantadb-mcp/src/handlers/tools.rs` (:2220-2319, :4970-5029) · `src/cli_handlers/crud.rs` (:600-930) · `src/server/handlers.rs` (:500-619) · `tests/api/public_api.rs` · `docs/dev/research/find-180-filtros-or-spec.md` · `.opencode/rules/api-contract.md` · `.opencode/rules/query-dsl.md` · `.opencode/references/clean-code-clean-architecture.md` (Apéndice V) · `.opencode/references/definition-of-done.md`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `record.rs` → `super::{u128_serde, MemoryMetadata, Value}`, `crate::admission`, `crate::node::SparseVector`; `convert.rs` → `vantadb::sdk::{FilterOp, MemoryFilter, MemoryFilterItem}`; `validation.rs` → `vantadb::sdk::*`; `crud.rs` → `crate::sdk::*`.
- **Archivos que referencian a los editados (referencias entrantes):** `MemoryListOptions` tiene **122 literales en 70 archivos** (`rg -c "MemoryListOptions \{" --glob '*.rs'`) → razón por la que NO se le agrega campo (ver Spec D1). `py_dict_to_filter_ops` → 2 call sites en `vantadb-python/src/lib.rs`; `parse_filter_ops` → 3 call sites en `vantadb-mcp/src/handlers/tools.rs`; `parse_filter_json` → 2 call sites en `src/cli_handlers/crud.rs`.
- **Veredicto impacto:** medio-alto en superficie pública (golden), bajo en comportamiento: todo es aditivo; el único cambio de semántica es que `$or` deja de leerse como campo `"$or"` (que hoy nunca matchea — silencio) y pasa a ser grupo OR, o error explícito en `search`.

## Contrato

"`cargo nextest run -p vantadb -E 'test(filter)'` pasa y el comportamiento específico es: (1) `FilterAny` evaluado por rama en `list`/`count`/`delete_by_filter` (unión OR, AND con el filtro plano, un registro nunca se cuenta/borra dos veces); (2) paridad AND↔OR: una rama sola ≡ `matches_advanced_filters`, y `Any([A,B])` ≡ `matches(A) || matches(B)`; (3) cap: 65 ramas → `Error::Validation`; (4) wire compat: `FilterAny` serde roundtrip y `MemoryListOptions` JSON legacy sigue parseando; (5) los parsers Python/MCP/CLI aceptan `$or` (array de sub-filtros planos) y rechazan anidado/vacío; (6) `search.filters` con `$or` → error explícito, nunca silencio."

## Spec (SDD)

> Feature-add (símbolos públicos nuevos: `FilterAny`, `MAX_FILTER_ANY_BRANCHES`, `Embedded::list_with_filter_any`, `count_with_filter_any`, `delete_by_filter_with_any`). Decisiones resueltas por evidencia:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| D1 | Representación del grupo OR | A) campo `filter_any` en `MemoryListOptions` (spec §4c) — rompe los literales exhaustivos del struct: **medición 2026-12-17: 127 literales en 72 archivos, ~70 usan `..Default::default()` → ~57 exhaustivos rompen** (re-medido post-review; la cifra inicial 122/70 venía de `rg -c "MemoryListOptions \{"` con un solo espacio) · B) métodos aditivos `list_with_filter_any`/`count_with_filter_any`/`delete_by_filter_with_any` — 0 breaking, misma evaluación centralizada | B | ✅ decidido-por-evidencia (medición 127/72; la spec §4c ya admite «métodos aditivos o param nuevo» para count/delete y el contrato del plan no exige el campo) |
| D2 | Anidamiento del `$or` | A) recursivo con cap de profundidad (spec §3.2 exige cap) · B) 1 nivel duro: ramas = AND plano, `$or` dentro de rama → error | B | ✅ decidido-por-evidencia: `FilterAny::Any(Vec<MemoryFilter>)` es estructuralmente no recursivo (spec §4c); error explícito > cap que nunca se usa |
| D3 | `$or` vacío / rama vacía | A) no-op · B) `Error::Validation` (espeja el guard de delete_by_filter vacío) | B | ✅ decidido-por-evidencia (spec §6 riesgo 4) |
| D4 | Cap de ramas | 64 (spec §4c) con `MAX_FILTER_ANY_BRANCHES`; 65 → Validation | 64 | ✅ decidido-por-evidencia (spec §4c + Risk Register del plan) |
| D5 | Error en bindings | Validación en core (`Error::Validation`) + guard nativo en el boundary (PyValueError / McpError::validation / Error::InvalidInput) | ambos | ✅ decidido-por-evidencia (api-contract R-8 permite guards de input en la frontera FFI) |
| D6 | `$or` en `search.filters` | A) ignorarlo · B) rechazo explícito con puntero a `memory_list` | B | ✅ decidido-por-evidencia: el modelo search es igualdad plana (`vector_types.rs:113`); el silencio es el bug que FIND-180 reporta |
| D7 | `export_namespace` con `$or` | A) método aditivo más (toca `impl_export.rs`, fuera de zona) · B) FIND documentado | B | ✅ decidido-por-evidencia (appetite; contrato no lo nombra) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `MemoryFilter` AND plano y `MemoryListOptions` no cambian (wire intacto); `$or` nunca se evalúa como nombre de campo; un registro que matchea 2 ramas se cuenta/borra UNA vez; `matches_advanced_filters` sigue siendo la única comparación (el OR la reusa, no la duplica); `delete_by_filter` sigue rechazando el filtro totalmente vacío; `search.filters` sigue siendo igualdad plana.
- **Comandos de verificación:** `cargo nextest run -p vantadb -E 'test(filter_any)'` · `cargo nextest run -p vantadb --test filter_or` · `cargo nextest run -p vantadb-mcp -E 'test(dollar_or)'` · `cargo nextest run -p vantadb --test cli_tests --ignore-default-filter -E 'test(with_or_group)'` · `vantadb-python/.venv/Scripts/python -m pytest vantadb-python/tests/test_sdk.py -k with_or` · `dev-tools/verify_changed.ps1`
- **Deuda pendiente:** FINDs derivadas: `$or` en TS/Node/WASM (bindings no presentes en este checkout) · `$or` en `export_namespace` · `$or` en HTTP `GET /api/v2/list` · `$or` en Python `memory.list` (hoy lo rechaza explícito) · `memory_forget` legacy (rechaza `$` explícito, sin capacidad `$or`) · ADR firmado por el owner (número: ADR-0068 ya tomado) · snapshot público completo (coordinación entre carriles).

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-180: ...` |
| `lastAction` | Último step ✅ |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea del plan file |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda nueva en el core. La deuda diferida (TS/Node/WASM, export, ADR) queda con FIND/Fila propia en el RESULTADO, no silenciosa.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato cumplido: tests core (evaluación por rama, paridad AND↔OR, cap, serde) + MCP + CLI + Python verdes |
| **Commit** | Commit atómico, conventional commit, índice aislado (`git-commit-isolated.ps1`), verificación por contenido |
| **Release** | N/A — feature aditiva sin release en este carril (justificado en Notas) |

## Herramientas necesarias
- shell: `cargo nextest`, `cargo check`, `cargo clippy`, `cargo fmt`, `pwsh dev-tools/verify_changed.ps1`
- Python: `maturin`/pytest del venv de `vantadb-python`
- **Skills cargadas (SDP):** campaign-executor · progreso · deprecation-and-migration (pin) · source-driven-development · incremental-implementation · test-driven-development · context-engineering · doubt-driven-development

## Investigation Notes

- **Estado medido (pre-cambio):** `MemoryFilter = Vec<MemoryFilterItem>` (`record.rs:55-56`), `FilterOp` cerrado a 6 comparadores (`:27-45`), evaluación `.all()` (`serialization/mod.rs:1077`). `Or`/`AnyOf` no existen en ningún lado (0 variantes).
- **El bug real es el silencio:** un `$or` en el dict llega como campo `"$or"` → `record.metadata.get("$or")` → `None` → `false` para todo registro. Ningún error. Igual en los 4 parsers (Python `convert.rs:823`, MCP `validation.rs:328`, CLI `crud.rs:707`, TS `metadata.ts:229`).
- **Asimetría de superficies (spec §2):** la DSL `$op` es idéntica en 4 parsers; Node/WASM hablan wire array. En este checkout solo existen core, Python, MCP y CLI (`vantadb-ts`, `vantadb-node`, `vantadb-wasm` → `Test-Path` = False).
- **`MemoryListOptions` es el bloqueador del diseño de la spec §4c:** agregarle un campo rompe los literales exhaustivos del struct (re-medido 2026-12-17 post-review: 127 literales en 72 archivos, ~57 exhaustivos tras descontar los que usan `..Default::default()`; incluye `vanta-memory`, `vanta-proxy`, `vantadb-code`, providers, tests, benches). Con el appetite de 3d y una zona exclusiva de 5 archivos se resuelve con métodos aditivos: misma semántica, cero breaking.
- **`#[non_exhaustive]`** en `FilterAny` es obligatorio por api-contract R-6 (enum público que puede crecer).
- **ADR-0068 ya está tomado** (`docs/dev/architecture/adr/`) → la spec §7 colisiona número; el ADR firmado es del owner (T10) y queda como deuda declarada.
- **Líneas stale de la spec:** los rangos `crud.rs:615-664`, `mod.rs:1043-1061`, `record.ts:544` ya no coinciden con HEAD; la ubicación real se re-midió arriba y es la que manda.
- Sin web research: el cambio es local, sin APIs externas nuevas.
- **Paginación (heredada, no introducida):** `list` solo emite `next_cursor` si la página quedó LLENA tras el post-filtro Y el scan devolvió `limit` (`namespaces.rs:230-241`, contrato publicado «a page with fewer than limit records is last»). Con un filtro selectivo (plano con operadores O `$or`) sobre un namespace mayor que `limit`, la paginación puede terminar antes y `count`/`delete_by_filter` subcontar. Nace como FIND fuera de esta zona: arreglarlo cambia el contrato de paginación de todos los clientes.
- **`tests/api/public-api.txt`:** regenerado con `nightly-2026-10-01` (pin de CI, `ci-rust.yml:507,516`) y FILTRADO a las 54 líneas de este carril: el árbol compartido tenía superficie pública sin commitear de otros carriles (`config::ModelLocation`, `sdk::importers::*`). Hornear eso habría atribuido trabajo ajeno a este commit (RULES §11). El snapshot solo quedará verde cuando cada carril regenere su parte.
- **Fallos pre-existentes de HEAD (no de este diff), medidos al correr la suite completa:** `index::core::tests::deserialize_truncated_never_panics` falla determinista («Expected Err for truncated input at 5164/5173 bytes, got Ok», `src/index/core.rs:269`); `wire_schema_parity::wire_dto_key_sets_match_canonical_schema` («MemoryInput drift: extra in Rust wire = ["expected_version"]» — el campo ya está en HEAD y `wire-schema.json` no se actualizó en su carril) y `wire_schema_parity::ts_mirror_declares_same_wire_fields` (lee `vantadb/ts/src/types.ts`, ausente en este checkout). `src/index/` y `MemoryInput` no tienen cambios de este carril. Se declaran y no se tocan (fuera de zona). Suite completa excluyendo el test de índice: 3440 passed, 2 failed (los 2 de wire_schema_parity de arriba), 5 skipped. Python `TestU128NodeIds::test_insert_get_roundtrip` (`insert_node` 384d → ValidationError) y `test_stub_drift::test_client_stub_matches_native_methods_and_properties` (`code_index` nativo sin declarar en el stub). Ninguno toca count/delete_by_filter/list/filter. `dev-tools/verify_changed.ps1` → `docs-coverage` FAIL por gaps pre-existentes en `src/config.rs` (4 campos), `src/error.rs` (`AdmissionRejected`) y drift del mirror de skills.
- **Disco:** el run completo `-p vantadb -p vantadb-mcp` abortó en link por `LLVM ERROR: no space on device` (C: a 0 GB). Se liberaron 12,2 GiB con `cargo clean -p vantadb` (solo caché de build del paquete). El contrato ya estaba verificado con las corridas dirigidas antes del incidente.
- **TS/Node/WASM:** `Test-Path vantadb-ts,vantadb-node,vantadb-wasm` → False en este checkout → T5/T6/T8 (spec §6) no ejecutables acá; quedan documentados como FIND.
- **ADR:** `ADR-0068` ya está tomado en `docs/dev/architecture/adr/` → la spec §7 colisiona número; el ADR firmado (T10) es del owner y queda como deuda.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — aplica parcialmente: el `$or` es input de usuario en 3 trust boundaries (Python/MCP/CLI). Mitigación: cap de ramas (64), rechazo de anidado, rechazo de vacío, sin `unwrap()` en parsing, errores tipados. Sin auth/deps nuevas.
- [ ] **PERFORMANCE** — no aplica hot path nuevo: la evaluación cae en el mismo post-filtro O(items × registros) con short-circuit por rama (`any` corta al primer match). Sin índice nuevo. Se documenta el coste O(ramas × items × registros) en el doc de `matches_filter_any`.

## Steps

### Step 1: Core tipo FilterAny + cap + serde (RED→GREEN)
- **Archivos:** `src/sdk/types/record.rs`
- **Acción:** `MAX_FILTER_ANY_BRANCHES = 64`, `#[non_exhaustive] enum FilterAny { Any(Vec<MemoryFilter>) }` con `branches()`, `validate()` (`Error::Validation` para vacío/rama vacía/65 ramas), serde untagged; tests: roundtrip + cap 64/65 + vacíos.
- **Verify:** `cargo nextest run -p vantadb -E 'test(filter_any)'` → 5 passed (record: serde + validate; serialization: 3; más `matches_list_filters` en otra corrida)
- **Estado:** ✅ COMPLETED (RED medido: 8 errores E0433 `FilterAny`/`MAX_FILTER_ANY_BRANCHES` undeclared antes de implementar)

### Step 2: Core evaluación por rama + paridad AND↔OR (RED→GREEN)
- **Archivos:** `src/sdk/serialization/mod.rs`
- **Acción:** `matches_filter_any` (reusa `matches_advanced_filters` por rama, `any`) y `matches_list_filters` (AND del plano con el grupo OR). Tests: unión de ramas, paridad `Any([A])` ≡ `matches(A)`, `Any([A,B])` ≡ `matches(A) || matches(B)`, AND plano ∩ OR.
- **Verify:** `cargo nextest run -p vantadb -E 'test(filter_any)'` + `-E 'test(matches_list_filters)'` → 4 passed
- **Estado:** ✅ COMPLETED

### Step 3: Core métodos aditivos list/count/delete
- **Archivos:** `src/sdk/api/namespaces.rs`
- **Acción:** `list` → wrapper de `list_with_filter_any` (valida `FilterAny` y aplica `matches_list_filters` en los 2 paths: indexado y full-scan); `count` → wrapper de `count_with_filter_any`; `delete_by_filter` → wrapper de `delete_by_filter_with_any` (guard vacío solo si no hay `$or`).
- **Verify:** `cargo check -p vantadb` ✅ · `cargo clippy -p vantadb --all-targets -- -D warnings` ✅
- **Estado:** ✅ COMPLETED

### Step 4: Test de integración de paridad AND↔OR sobre list/count/delete
- **Archivos:** `tests/filter_or.rs` (nuevo)
- **Acción:** con `Embedded` real (tempdir): registros con `kind`/`lang`; `list_with_filter_any` = unión sin duplicados; `count` no cuenta doble; `delete` borra la unión; AND plano ∩ OR; 65 ramas → `Error::Validation`; grupo vacío → Validation; `$or` deja de ser campo.
- **Verify:** `cargo nextest run -p vantadb --test filter_or` → 8 passed
- **Estado:** ✅ COMPLETED

### Step 5: Parser MCP + wiring tools.rs
- **Archivos:** `vantadb-mcp/src/validation.rs` · `vantadb-mcp/src/handlers/tools.rs`
- **Acción:** `parse_filter_ops` devuelve `(MemoryFilter, Option<FilterAny>)`; `$or` = array de objetos planos; anidado/vacío/65 → error; `memory_delete_by_filter` → `delete_by_filter_with_any`; `memory_list` → `list_with_filter_any`; `search.filters` con `$or` → rechazo explícito. Tests en `mcp_tests.rs`.
- **Verify:** `cargo nextest run -p vantadb-mcp -E 'test(dollar_or) or test(search_filters)'` → 2 passed
- **Estado:** ✅ COMPLETED

### Step 6: Parser CLI + wiring crud.rs
- **Archivos:** `src/cli_handlers/crud.rs`
- **Acción:** `parse_filter_json` devuelve `(MemoryFilter, Option<FilterAny>)`; `cmd_delete_by_filter` y `cmd_count` usan los métodos `_with_filter_any`; unit tests del parser + e2e CLI.
- **Verify:** `cargo nextest run -p vantadb -E 'test(parse_filter_json)'` → 5 passed · `cargo nextest run -p vantadb --test cli_tests --ignore-default-filter -E 'test(count) or test(delete_by_filter) or test(with_or_group)'` → 9 passed
- **Estado:** ✅ COMPLETED

### Step 7: Parser Python + wiring lib.rs + tests
- **Archivos:** `vantadb-python/src/convert.rs` · `vantadb-python/src/lib.rs` · `vantadb-python/tests/test_sdk.py`
- **Acción:** `py_dict_to_filter_ops` devuelve `(MemoryFilter, Option<FilterAny>)`; `$or` = lista de dicts; anidado/vacío/65 → `ValueError`; `count`/`delete_by_filter` usan los métodos `_with_filter_any`. Tests: count `$or`, delete `$or`, 65 ramas, `$or` anidado.
- **Verify:** `maturin develop` ✅ · `pytest test_sdk.py -k with_or` → 1 passed · suite tocada → 115 passed, 2 fallos pre-existentes de HEAD (`InsertU128`, stub drift `code_index`), ajenos a este diff
- **Estado:** ✅ COMPLETED

### Step 8: Golden de API pública + gates
- **Archivos:** `tests/api/public-api.txt`
- **Acción:** regenerado con `nightly-2026-10-01` (pin de CI) y filtrado a SOLO las 54 líneas de este carril (`FilterAny`, `MAX_FILTER_ANY_BRANCHES`, 3 métodos) porque el árbol compartido tenía superficie pública de otros carriles sin commitear; `dev-tools/verify_changed.ps1` corrido.
- **Verify:** `dev-tools/verify_changed.ps1` → fmt/check/clippy/clippy-tests OK; docs-coverage FAIL por gaps pre-existentes en `src/config.rs` (4), `src/error.rs` (`AdmissionRejected`) y mirror de skills — ninguno de este diff
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna en wave 2 (FIND-187 y FIND-181 dependen de esta en wave 4).

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** `vanta-review` (subagente, contexto fresco). Tier: **Adversarial** (el diff toca `src/sdk/**`). El pin del modelo del reviewer falló por cuota (`Free usage limit reached`) → protocolo de fallback: 1 reintento con `opencode-go/subq-savant-1.4-free` (el modelo de esta sesión). Veredicto **no independiente de modelo** (mismo modelo que implementó): requiere segunda revisión con modelo distinto o humana antes del merge final.
- **Premisa (H-07):** parcialmente confirmada. El comando exacto de la fila `rg 'Or|AnyOf' src/parser src/query.rs src/sdk/types/record.rs` devuelve **1** en HEAD (`PartialOrd` en un doc-comment, `record.rs:15`), no 0: la premisa (no existe Or/AnyOf real) se sostiene, la medición escrita no se reproducía tal cual. Al cerrar el comando devuelve los `FilterAny` nuevos por diseño.
- **Enfoque:** aditivo (métodos) en vez del campo de la spec §4c por blast radius medido (127 literales / 72 archivos). El reviewer lo consideró defendible pero pidió no sobre-declarar el número (M3, corregido en el task file).
- **Cómo se probó:** ver Steps 1-8 con comandos y salidas; el reviewer re-corrió `nextest -p vantadb -E 'test(filter)'` (137 passed), `test(filter_any)` (5), `--test filter_or` (8), `-p vantadb-mcp` (2) y `pytest -k with_or` (1), además de sondas en vivo para H1/H2.

### Ronda 1 (CHANGES-REQUIRED) → correcciones

| # | Sev | Hallazgo | Corrección aplicada |
|---|-----|----------|---------------------|
| H1 | High | `$or` nunca se acelera por índice y `next_cursor` seguía exigiendo página llena: `list`/`count`/`delete` se cortaban en la primera página corta (repro en vivo: 1100 registros, `count($or)`=0) | `next_cursor = scan_returned_full.then_some(end_cursor)` (`namespaces.rs`): el cursor sigue el agotamiento del scan, no el post-filtro. Test de regresión `selective_or_is_complete_beyond_one_scan_window` (1100 registros) |
| H2 | High | Python `memory.list`/`search` seguían leyendo `$or` como campo de metadata (silencio) | Guard de claves `$` en fronteras de filtro del core: `validate_filter_metadata` (list legacy, search ×4, forget) y `validate_filter_ops` (filter_ops + ramas `$or`); los 3 parsers DSL rechazan `$` desconocidos. Tests core + Python |
| M1 | Medium | Python `memory.list` no puede expresar `$or` | Ahora falla explícito (no silencio); la capacidad queda como FIND documentada (D7 extendida) |
| M2 | Medium | Schemas de tools MCP stale | Descripciones de `memory_delete_by_filter`/`memory_list` actualizadas con `$or` |
| M3 | Medium | Cifra de literales sobre-declarada | Re-medido: 127 literales/72 archivos, ~57 exhaustivos (corregido en Spec D1 y Notas) |
| M4 | Medium | Gaps de test (`$or` en delete MCP, valor de count CLI, frontera de página) | Test `$or` dentro de `test_memory_delete_by_filter_round_trip`; test de frontera de página (H1); el valor del count CLI queda cubierto por `filter_or` (el CLI solo imprime) |
| L1 | Low | Grupo anidado descartado con `_` | Los 3 parsers erroran si la rama devuelve grupo anidado (se quitó el pre-check redundante) |
| L2 | Low | Doc prometía `ValidationError` donde el parser Python lanza `ValueError` | `EMBEDDED_SDK.md` §FilterAny reescrito con el mapeo real por binding |
| L4 | Low | `TempDir` dropeado en el helper de test | `open_in_memory_db` devuelve `(TempDir, Embedded)` |
| L7 | Low | `untagged` + `non_exhaustive` ambiguo a futuro | Nota en el doc de `FilterAny`: una segunda variante exige wire tagged (breaking) |
| L5/L6 | Low | HTTP list y `memory_forget` legacy sin `$or` | Documentados como FIND (fuera de la zona); `memory_forget` ahora rechaza `$` explícito |
| L3 | Low | Medición H-07 no reproducible | Registrada arriba como premisa parcialmente confirmada |

- **Veredicto ronda 1:** ❌ cambios requeridos → corregidos.
- **Veredicto ronda 2:** ✅ **APPROVE** (re-verificación independiente del reviewer: H1 y H2 corregidos y probados con sondas en vivo + comandos dirigidos). Lows restantes: L-a (la medición H-07 con el patrón literal da 1 por un `PartialOrd` en doc-comment; la premisa real —0 variantes Or/AnyOf— se sostiene), L-b (el valor del count CLI no se captura; el valor sí se assertea en `filter_or`), L-c (comentario de `namespaces.rs` ajustado sobre el fallback legacy).

## Notas
- Release N/A: feature aditiva; el release lo orquesta `vanta-lead`/release-plz fuera de este carril.
- La spec es un draft de arquitecto: el ADR firmado (T10) es del owner y queda como deuda; la spec colisiona con ADR-0068 ya tomado.
- `$or` en `search.filters` NO se implementa (modelo ortogonal, spec §4 decisión (1)); se rechaza explícito.
- `export_namespace` no recibe `$or` en este carril (D7).
- `docs/api/wire-schema.json` no se toca: `FilterAny` es un array untagged de cláusulas de `MemoryFilterItem` (ya documentado) y ningún DTO objeto cambió de forma; el campo de `MemoryListOptions` no cambia (D1).
- Progreso/avance: no se registra en `docs/dev/avance/` ni se elimina la fila del Backlog en este carril — ambos están fuera de zona/son del orquestador; registrarlo acá crearía la doble existencia que la skill `progreso` prohíbe.
- H1 (paginación) se arregló de raíz: `next_cursor` sigue el agotamiento del scan. El RED fue la sonda en vivo del reviewer (1100 registros: `count($or)`=0, `delete($or)`=0) antes del fix; el test de regresión lo cubre a partir de ahora.
