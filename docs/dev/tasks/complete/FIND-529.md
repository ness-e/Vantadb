---
title: "FIND-529: tests del parser que fijan silent-drops (re-definida: pinar el contrato loud a nivel statement)"
kind: task
status: completed
description: "Pinar a nivel parse_statement el contrato loud de WHERE mal formado y añadir property tests acotados del parser IQL (no-panic + profundidad)."
---

# FIND-529: tests del parser que fijan silent-drops (re-definida: pinar el contrato loud a nivel statement)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md (Task 6)
- **Fuente:** Backlog.md fila `FIND-529` + plan Task 6 (Paso 0)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (tests)
- **Turns estimados:** 15
- **Medición:** `rg -n 'remaining.trim|extra_stuff' src/parser/mod.rs` → antes `:779`, `:827`; al cerrar `:782`, `:832-833` (los 2 pins del diseño nom, re-etiquetados) + `:2100`, `:2104` (referencias del pin loud nuevo) = 5 hits, 0 silent-drops nuevos
- **Creado:** 2026-12-14T13:35
- **last-synced:** 2026-12-14T14:32
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Premisa (re-definida por evidencia del Paso 0)

La fila original afirmaba «no hay ningún test del contrato loud de `WHERE` mal formado, trailing input,
`min = nan` ni límite de profundidad» (`src/parser/mod.rs:50-1914`). **Refutado**: el contrato loud ya
existe y está testeado a nivel statement:

| Caso del audit | Test que lo pina hoy | Ancla |
|---|---|---|
| `WHERE` mal formado (`n =`, `WHERE`, `a = 1 AND b =`) | `test_parse_query_rejects_malformed_where_clause` / `test_parse_statement_rejects_malformed_where_clause` | `src/parser/mod.rs:2004-2030` |
| trailing input en toda statement | `test_parse_statement_rejects_trailing_input_on_every_statement` | `:2052-2070` |
| `min = nan` / `inf` / rango | `test_min_score_rejects_non_finite_literals` / `test_min_score_rejects_out_of_range_values` | `:2155-2187` |
| profundidad de subquery | `test_subquery_depth_within_bound_parses` / `..._beyond_bound_is_a_parse_error` / adversarial 10k | `:2210-2240` |
| `SIGUE` overflow / bounds invertidos | `test_sigue_clause_fails_loud_when_malformed_or_out_of_range` | `:2245-2263` |
| keyword minúscula | `test_lowercase_keyword_is_not_consumed_as_alias` | `:2269-2279` |
| `FROM NODE#abc` (FIND-524) | Fuera del parser: el scan resuelve el ID (`physical_plan/scan.rs`), ver comentario | `:2134-2137` |

`parse_where_clause` devuelve `Err::Failure` posicionado (`src/parser/grammar.rs:243-278`) y
`reject_trailing_input` rechaza el resto a nivel statement (`grammar.rs:950-959`, aplicado en `:983`).

Lo que queda **real**:
- (a) `src/parser/mod.rs:773-780` y `:823-828` todavía fijan el descarte tolerante a nivel `parse_query`
  (`remaining.trim() == "PROFILE bogus"`, `"extra_stuff"`) **sin** documentar que el gate de usuario
  es statement-level.
- (b) `tests/fuzz_proptest.rs` no cubre el parser IQL, aunque `proptest = "1.5"` ya es dev-dep
  (`Cargo.toml:249`) y el target está declarado (`Cargo.toml:692-693`).

El plan declaró `todas se ejecutan`: la premisa se **re-define** con esta evidencia, no se descarta.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/executor.rs:255` (`execute_hybrid` → `parse_statement`, único caller de producción), `src/cli_handlers/data.rs:373`, `tests/logic/parser.rs` (target `parser`), tests unitarios de `src/parser/mod.rs` |
| Callees | `src/parser/grammar.rs` (`parse_query`, `parse_select_depth`, `parse_where_clause`, `reject_trailing_input`, `MAX_SUBQUERY_DEPTH`), `src/parser/lexer.rs`, `tests/fuzz_proptest.rs` → `vantadb::parser::{parse_statement, MAX_SUBQUERY_DEPTH}` |
| Implicaciones | Solo tests: no cambia API pública, ni wire format, ni performance, ni datos. `parse_query` conserva su semántica nom (`(Statement, rest)`); el contrato loud se pina a nivel `parse_statement`. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/parser/mod.rs` (2280 líneas), `tests/fuzz_proptest.rs` (139),
  `tests/logic/parser.rs` (162), `src/parser/grammar.rs` (secciones 36-71, 211-299, 870-999),
  `docs/api/IQL.md:70-99`, `Cargo.toml` (dev-deps y `[[test]]` fuzz_proptest/parser).
- **Archivos referenciados hacia dentro (imports/dependencias):** `src/parser/grammar.rs`, `src/parser/lexer.rs`,
  `src/query.rs`, `src/node.rs`, `src/sdk/` (SearchProfileMode), `proptest` (dev-dep).
- **Archivos que referencian a los editados (referencias entrantes):** `src/executor.rs:255`,
  `src/cli_handlers/data.rs:373`, `tests/logic/parser.rs`, `tests/api/openapi_yaml_parity.rs`.
- **Veredicto impacto:** bajo — los cambios son funciones `#[test]` nuevas y comentarios/etiquetas en
  tests existentes; cero símbolos públicos nuevos, cero cambios de producción.

## Contrato

"`cargo nextest run --profile audit -p vantadb --lib parser` y
`cargo nextest run --profile audit -p vantadb --test fuzz_proptest` pasan; cada caso del audit IQL tiene un
assert `parse_statement(...).is_err()` en la tabla `test_audit_iql_cases_are_loud_at_statement_level` de
`src/parser/mod.rs`; los dos tests de `parse_query` documentan el diseño nom (rest unconsumed) y el gate
statement-level; el proptest acotado (≤120 chars, profundidad ≤ `MAX_SUBQUERY_DEPTH+3`) no flakea."

## Spec (SDD)

Phase 1b: **no** es feature-add (solo se agregan funciones `#[test]`; ningún `pub fn`, tool, endpoint ni
binding nuevo). Aun así se registran las decisiones con su evidencia:

| # | Decisión | Opciones (+tradeoff) | Resuelto |
|---|----------|----------------------|----------|
| 1 | ¿Endurecer `parse_query`? | A: no (mantiene nom `(ast, rest)`) / B: sí (rompe subqueries y el diseño documentado) | ✅ decidido-por-evidencia: A — `parse_query` devuelve el resto por diseño (`grammar.rs:281`), el único caller de producción consume vía `parse_statement` (`executor.rs:255`) que ya rechaza el resto (`grammar.rs:983`) |
| 2 | ¿Borrar los 2 asserts de `parse_query`? | A: re-etiquetar (conserva cobertura del diseño nom) / B: borrar (pierde el contraste) | ✅ decidido-por-evidencia: A — el contraste `parse_query.is_ok()` vs `parse_statement.is_err()` es la prueba de falsabilidad del pin |
| 3 | ¿Property test? | A: proptest acotado en `tests/fuzz_proptest.rs` (no-panic + profundidad) / B: nada (deja el hueco) | ✅ decidido-por-evidencia: A — `proptest` ya es dev-dep (`Cargo.toml:249`) y el target existe (`:692-693`); pre-mortem del plan: acotar para no flakear |
| 4 | ¿Dónde vive la tabla del audit? | A: `src/parser/mod.rs` tests (junto al contrato) / B: `tests/logic/parser.rs` | ✅ decidido-por-evidencia: A — la zona exclusiva de la fila es `src/parser/mod.rs` (tests); `tests/logic/parser.rs` es de otro scope |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `parse_query` sigue devolviendo `(Query, rest)` sin rechazar el resto; el
  contrato loud se aplica SOLO en `parse_statement`; `FROM Doc garbage` sigue siendo válido (alias
  documentado); `FROM Doc LIMIT 5;` sigue tolerando el `;`; las subqueries siguen parseando.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --lib parser` ✅ ·
  `cargo nextest run --profile audit -p vantadb --test fuzz_proptest` ✅ ·
  `cargo nextest run --profile audit -p vantadb --test parser` ✅ · `cargo clippy -p vantadb --tests -- -D warnings` ✅ ·
  `cargo fmt --check` ✅.
- **Deuda pendiente:** ninguna (tarea de tests; no se toca deuda adyacente).

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-529: pinar statement-level el contrato loud del parser IQL |
| `lastAction` | Steps 1-2 ✅: tabla del audit con `ErrorKind` pineado, 2 tests de `parse_query` re-etiquetados, 2 proptests acotados; `--lib parser` 184 ✅, `--test fuzz_proptest` 11 ✅, clippy ✅; review ronda 1 `changes-required` corregida, re-review en curso |
| `result` | OK |
| `nextAction` | ninguno — tarea cerrada; commit local en curso vía `git-commit-isolated.ps1` |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-403 |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (solo tests; no se introduce deuda nueva).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato del task file se cumple + `cargo fmt --check` + `cargo clippy -p vantadb --tests -- -D warnings` + nextest de `parser` y `fuzz_proptest` verdes |
| **Commit** | Commit atómico, conventional (`test:`), vía `dev-tools/git-commit-isolated.ps1` con `-Paths` acotado y `-ExpectPresent` |
| **Release** | N/A (sin cambio de producción ni publish) — justificado en Notas |

## Herramientas necesarias
- Terminal Rust: `cargo nextest run --profile audit -p vantadb --lib parser` ·
  `cargo nextest run --profile audit -p vantadb --test fuzz_proptest` ·
  `cargo nextest run --profile audit -p vantadb --test parser` ·
  `cargo clippy -p vantadb --tests -- -D warnings` · `cargo fmt --check`
- `codegraph_codegraph_explore` / `codebase-memory-mcp_check_index_coverage` (blast radius)
- `campaign_verify_cmd` (verify mecánico por step)
- `pwsh dev-tools/ocr-review.ps1` (OCR delegation, advisory)
- `subagent` → `vanta-review` (review P2-01 adversarial por ser `src/parser/**`)

**Skills cargadas (SDP):**
`SDP: campaign-executor, progreso, ponytail, test-driven-development, systematic-debugging, source-driven-development, doubt-driven-development, incremental-implementation`
- `campaign-executor` / `progreso` — base del task-system (lifecycle de la tarea).
- `ponytail` — siempre activo; mínimo diff que pinza.
- `test-driven-development` / `incremental-implementation` — pin con contraste falsable y slices de ≤100 líneas.
- `source-driven-development` / `doubt-driven-development` / `systematic-debugging` — pins de policy del SDP para tests/fix.

## Investigation Notes

- `parse_query` es nom puro: devuelve `(Query, &str rest)`; el `rest` lo consume el caller
  (`src/executor.rs:255` → `parse_statement`, que aplica `reject_trailing_input`, `grammar.rs:983`).
- `PROFILE bogus` no consume la cláusula: `parse_query` la deja en `rest` (mode inválido) y `search_profile`
  queda `None`; `parse_statement` rechaza ese resto. Igual para `extra_stuff` detrás de un alias explícito.
- El alias de `FROM`/`MATCH` es una feature documentada (`docs/api/IQL.md:94`): `FROM Doc garbage` es válido
  con alias `garbage` (`:2077-2083`) — no es un silent-drop.
- `FROM NODE#abc` (FIND-524): `#` es legal en un ident (ej: `Usuario#usr45`), el parser lo acepta como
  entidad; el rechazo es del scan al resolver el ID. No se puede pinar como `is_err()` del parser sin
  romper la sintaxis `Entidad#id`.
- Profundidad: `MAX_SUBQUERY_DEPTH = 8` (`grammar.rs:39`), contador por valor (`depth + 1`), rechazo en
  `grammar.rs:726`.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — premisa re-definida por el Paso 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** — N/A: solo se agregan tests y comentarios en `src/parser/mod.rs` y
      `tests/fuzz_proptest.rs`; sin input nuevo de usuario, sin FFI, sin auth, sin dependencias nuevas.
- [x] **PERFORMANCE** — N/A: `parse_query`/`parse_statement` no cambian; el proptest acotado corre en ms.

## Steps

### Step 1: Re-etiquetar el diseño nom y pinar la tabla del audit a nivel statement
- **Archivos:** `src/parser/mod.rs` (solo la sección `mod tests`)
- **Acción:** (a) Comentario en `test_parse_query_profile_invalid_mode_unconsumed` y
  `test_parse_query_extra_tokens_remain` explicando que fijan el diseño nom (`rest` unconsumed) y que el
  contrato de usuario se pina en `parse_statement`; (b) nueva tabla
  `test_audit_iql_cases_are_loud_at_statement_level` con, por caso del audit, el contraste
  `parse_query(...).is_ok()` (diseño) + `parse_statement(...).is_err()` (contrato loud).
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib parser`
- **Estado:** ✅ COMPLETED
- **Resultado:** 184 passed (incluye `test_audit_iql_cases_are_loud_at_statement_level`)

### Step 2: Property test acotado del parser IQL
- **Archivos:** `tests/fuzz_proptest.rs`
- **Acción:** (a) `test_iql_parse_arbitrary_input_never_panics` (input regex ≤120 chars; si `Ok`, el resto
  debe ser vacío o solo `;` — pina `reject_trailing_input` y la ausencia de panic);
  (b) `test_iql_subquery_depth_is_bounded` (profundidad 0..=`MAX_SUBQUERY_DEPTH+3`: `Ok` sii
  `depth <= MAX_SUBQUERY_DEPTH`).
- **Verify:** `cargo nextest run --profile audit -p vantadb --test fuzz_proptest`
- **Estado:** ✅ COMPLETED
- **Resultado:** 11 passed (`--ignore-default-filter`: el `audit` hereda el default-filter que excluye este binario, `.config/nextest.toml`)

### Step 3: Cierre
- **Archivos:** `docs/dev/tasks/FIND-529.md`, `src/parser/mod.rs`, `tests/fuzz_proptest.rs`
- **Acción:** re-medición de la premisa (`rg`), verify full acotado (fmt, clippy, nextest parser + fuzz_proptest),
  OCR delegation, review P2-01 (`vanta-review`), commit local con task ID vía `git-commit-isolated.ps1`.
- **Verify:** `campaign_verify_cmd` de los comandos de cierre
- **Estado:** ✅ COMPLETED
- **Resultado:** verify acotado verde (ver Review); commit local vía `git-commit-isolated.ps1` (hash en el RESULTADO de la sesión; el plan file lo cierra el orquestador)

## Dependencias
- Ninguna (wave 1, sin bloqueantes).

## Review (GATE — agente distinto, P2-01)

> Tier **adversarial** obligatorio: el diff toca `src/parser/**` (tabla de tiering de `pipeline-full.md` §Cierre).

- **Revisor:** `vanta-review` (subagente, sesión propia). Sin cuota/disponible → `doubt-driven-development` degradado declarado.
- **Premisa (H-07):** confirmada (re-definida) — `rg -n 'remaining.trim|extra_stuff' src/parser/mod.rs` → los 2 pins del diseño nom siguen en `:782`/`:832-833` y el pin loud nuevo los referencia (`:2100`, `:2104`); `cargo nextest run --profile audit -p vantadb --lib parser` → 184 ✅.
- **Enfoque:** pinar a nivel statement sin endurecer `parse_query` (evidencia: `src/executor.rs:255` es el único caller de producción; `grammar.rs:983` ya rechaza el resto). Alternativa descartada: borrar los 2 asserts de `parse_query` (perdería la cobertura del diseño nom).
- **Cómo se probó:** `--lib parser` 184 ✅ · `--test fuzz_proptest --ignore-default-filter` 11 ✅ · `--test parser` 5 ✅ · `cargo clippy -p vantadb --tests -- -D warnings` ✅ · `rustfmt --check` de los 2 ficheros ✅ (el `cargo fmt --check` global falla por WIP ajeno, ver Notas).
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas (cada número de este task file se ejecutó), sin done sin verificar, sin scope creep (solo 2 ficheros de la zona), sin reintentos ciegos.
- **Veredicto:** ronda 1 `changes-required` (3 required + 4 opcionales) → corregidos los 3 required → **ronda 2 `approve`** (`vanta-review`, misma sesión). Opcionales de la ronda 2 no bloqueantes, aceptados como trade-off: (i) pinar además el prefijo de `inner.input` para WHERE/SIGUE/min — el `ErrorKind` ya distingue la rama y el mensaje exacto se cubre en `src/executor.rs`; (ii) `FROM Doc` sin espacio + sufijo random se funde con el ident, pero el `Ok` sigue ejerciéndose (el sufijo con espacio cubre el trailing junk). El nit de «10 tests» ya no aplica: el task file dice 11 en todas sus menciones (`rg "10 tests"` → 0 hits).

## Notas
- El `;` final y el alias documentado son parte del contrato y tienen control positivo en los tests existentes.
- Release N/A: cambio solo de tests, sin efecto user-visible ni publish.
- No se llama `campaign_update_task_state` sobre el plan file: esta wave corre en paralelo y el plan es WIP
  del orquestador (zona prohibida); el RESULTADO lleva el estado.
- `campaign_verify_cmd` no ejecuta comandos en este entorno (probado con `echo hi`: `exitCode -1`, stdout/stderr
  vacíos) → la verificación mecánica se hizo con el mismo comando vía terminal.
- `cargo fmt --check` global falla por WIP ajeno en `src/server/cli_server_auth_tests.rs:66` (otro carril lo
  tiene modificado; el contenido de HEAD estaba formateado: `git show HEAD:... | rustfmt --check` → exit 0).
  Los 2 ficheros de esta tarea pasan `rustfmt --check` (exit 0).
- `scripts/validate-docs-coverage.ps1` falla por gaps pre-existentes sin relación con este diff
  (`src/config.rs`, `src/error.rs`, skills mirror FIND-83): un cambio de tests del parser no toca docs
  (Trigger 1.A de `progreso` no lista `src/parser/`).
- `--test fuzz_proptest` necesita `--ignore-default-filter`: el perfil `audit` hereda el `default-filter`
  de `.config/nextest.toml`, que excluye ese binario del run por defecto.
