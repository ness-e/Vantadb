---
title: Puente IQL en vanta-memory (delegar en el core, sin duplicar el parser)
kind: task
description: "`vanta-memory` no podía consultar con IQL aunque el core ya lo expone (`Embedded::query`, tablas IQL por namespace vía MCP-29). Se añade `core::query::iql`, un puente que delega parse y ejecución en el core y devuelve `MemoryRecord` con scope de namespace y sólo lectura, con 9 tests unitarios."
id: FIND-285
status: completed
plan: docs/dev/plans/2026-12-04-correcciones-lote.md
---

# FIND-285 - IQL no consumido desde `vanta-memory`

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `rg -ci "query_iql|\biql\b" vanta-memory/src/core/` → **0** antes / **26** después (`core/query.rs:25` + `core/mod.rs:1`); `rg -c "pub fn iql" vanta-memory/src/core/` → **0** antes / **1** después
- **Contrato:** `cargo nextest run --profile audit -p vanta-memory -E 'test(iql) or test(query)' --build-jobs 4` → **18/18** ✅ (`-E 'test(iql)'` solo = **9/9**, todos del puente)
- **Regresión:** `cargo nextest run --profile audit -p vanta-memory --build-jobs 4` → **780/780** (2 skipped pre-existentes) ✅
- **Lint:** `cargo clippy -p vanta-memory --all-targets -- -D warnings` → 0 · `cargo fmt -p vanta-memory -- --check` → OK
- **Origen:** Backlog `FIND-285` (MEMG-13, Task 41 — stop L1187, 2026-10-05)
- **SDP:** base-only (Rust core) + `systematic-debugging`, `test-driven-development`, `incremental-implementation`

## Objetivo

Que la capa de memoria pueda ejecutar IQL **delegando en el core** — sin
segunda gramática (`query-dsl.md` R-4) y sin duplicar serialización (R-8).

## Premisa verificada (campo por campo, contra HEAD)

| Afirmación de la fila | Medición en HEAD | Veredicto |
|---|---|---|
| "0 hits de `query_iql`/IQL en `vanta-memory/src/core/`" | `rg -ci "query_iql|\biql\b" vanta-memory/src/core/` → **0** (y 0 en todo `vanta-memory/src/`) | ✅ confirmada |
| "el core expone IQL (`Embedded::query`)" | `src/sdk/api/graph.rs:385` (`pub fn query` → `Executor::execute_hybrid`) | ✅ confirmada (la fila cita `:244`; la línea real en HEAD es **:385** — número desplazado, símbolo correcto) |
| "`vanta-memory` resuelve sus queries por otro camino" | `db.list` 20 llamadas (`MemoryListOptions`), `db.search` 1 (`auto_recall.rs:1180`), `db.get` (`l1_reader.rs:365`); 0 IQL | ✅ confirmada |
| "el puente ya existe con otro nombre" | `rg -n "query_iql"` → 0 hits en `vanta-memory/`; el único consumidor IQL del core es MCP (`vantadb-mcp/src/handlers/tools.rs`) | ❌ refutada: no hay puente |

**Lo que cambia el diseño** (medido, no asumido): MCP-29
(`src/physical_plan/scan.rs:98-107`) expone **cada namespace de memoria como
tabla IQL sanitizada** (`l1/a` → `l1_a`), y `AS OF` funciona sobre ese scan
(`src/executor.rs:1217`). Es decir: IQL **sí alcanza** los registros de memoria
sin migración. Lo que falta es la capa memory-side que traduzca el resultado a
`MemoryRecord` con scope.

**Límites medidos que quedan documentados (no arreglados acá):**

- `Embedded::query` devuelve `QueryResult::Read(Vec<NodeRecord>)`
  (`src/sdk/types/graph.rs:14-16`) — nodos crudos con campos `__vanta_*`, **no**
  `MemoryRecord`. Por eso el puente relee con `db.get`: la conversión
  `NodeRecord → MemoryRecord` no existe en el core (`record_from_node` toma
  `&UnifiedNode`) y reimplementarla sería duplicar serialización (R-8).
- Las agregaciones (`COUNT(*)`, `GROUP BY`) producen filas sintéticas **sin**
  campo de namespace (`src/physical_plan/aggregate.rs:176-189`), así que el
  puente las **rechaza** en vez de devolver una lista vacía engañosa.
- Una **proyección nombrada** (`SELECT <campo>`, `FETCH`) emite `Project`, que
  conserva sólo los campos proyectados + `SYSTEM_METADATA_FIELDS`
  (`src/physical_plan/project.rs:28-34,58-90`) — sin `__vanta_namespace` ni
  `__vanta_key`. Sin guard, esas filas caían en el filtro de scope y el puente
  devolvía `[]` en silencio. Hoy también se rechazan (hallazgo del review).
- `AS OF` filtra por ventana de validez, pero el payload devuelto es el
  **actual** (`get`), no el histórico; y un salto de traversal (`SIGUE`) que
  caiga fuera del namespace se descarta. Ambas cosas se documentan en el doc
  comment (el review desmontó la justificación original que las listaba como
  valor entregado).

## Spec

| Decisión | Valor | Justificación |
|---|---|---|
| ¿Consumir IQL o WONTFIX? | **Consumir**, con puente delgado | Lo que `list` no tiene y el puente **sí** entrega: condiciones IQL completas sobre la tabla del namespace (comparaciones, operador `~`), `JOIN` y `AS OF`. Lo que **no** entrega (rechazado o descartado, medido): agregados, proyecciones nombradas, traversal fuera del namespace, contenido histórico de `AS OF`. Coste: ~90 líneas sin lógica nueva |
| Módulo | `vanta-memory/src/core/query.rs` (1 archivo) | Zona exclusiva de la tarea; naming sin stuttering (Apéndice V.3): `query::iql` |
| Firma | `pub fn iql(db: &Embedded, namespace: &str, statement: &str) -> Result<Vec<MemoryRecord>, IqlError>` | "Puente que recibe la query" (enunciado). Devuelve el **registro de persistencia del SDK** (`vantadb::sdk::MemoryRecord`), **no** el `core::abstractions::MemoryRecord` (envelope L1 parseado) que usa el resto de `core/`: la fila que devuelve el motor es la del SDK y convertirla exigiría duplicar `record_from_node` (R-8). Excepción de capa documentada en el doc comment |
| ¿Quién parsea/ejecuta? | el **core** (`vantadb::executor::parse_iql` + `Embedded::query`) | `query-dsl.md` R-4: una sola gramática; el puente no tokeniza nada |
| Read-only | se rechaza todo `Statement` que no sea `Select`/`Query`, **antes** de ejecutar | Un `INSERT/UPDATE/DELETE` por IQL saltaría el writer L1 (dedup/scoring/provenance) y los invariantes de la capa |
| Forma de la sentencia | se rechaza `Select` con `projections`/`aggregates` y `Query` con `fetch` (`IqlError::UnsupportedShape`), **antes** de ejecutar | Esas filas pierden los campos de direccionamiento (`project.rs:28-34`) o son sintéticas (`aggregate.rs:176-189`): sin guard el puente devolvía `[]` en silencio |
| Scope de namespace | se filtra por `FIELD_NAMESPACE == namespace` **después** del query | Sin esto un `FROM *` de la capa de memoria devolvería `dream/*`, `skill/*`, etc. — fuga entre namespaces. Ojo: `db.get` ya descarta una key que no existe en el namespace pedido, así que el filtro sólo es load-bearing cuando la **misma key** vive en dos namespaces que colisionan en la tabla (`l1/a` + `l1_a`); ése es el caso que fija el test (verificado con mutation probe: sin el filtro devuelve 2 filas) |
| Resultado | `Vec<MemoryRecord>` releído con `db.get` | Aplica la semántica de lectura del core (TTL, live-only) sin duplicar `record_from_node` |
| Agregaciones | **rechazadas** (`UnsupportedShape`) | Medido: `aggregate.rs:176-189`; quien las necesite usa `Embedded::query` directo |
| Supersesión/cuarentena | **no** aplicadas | `list` es la superficie semántica; IQL es la de bajo nivel. Se documenta en el doc comment y lo fija un test |
| `public-api.txt` | **no** se toca | El snapshot es del crate `vantadb` (`tests/api/public-api.txt:1`), no de `vanta-memory` |

## Impacto mapeado (Regla 0)

- **Leídos completos:** `vanta-memory/src/core/mod.rs`, `vanta-memory/src/lib.rs:1-90`,
  `vanta-memory/Cargo.toml`, `src/sdk/api/graph.rs:330-412`,
  `src/sdk/types/graph.rs:1-70`, `src/sdk/serialization/mod.rs:527-570,690-809`,
  `src/physical_plan/scan.rs:90-210`, `src/physical_plan/aggregate.rs:85-125`,
  `src/sdk/api/namespaces.rs:45-230`, `src/sdk/types.rs:124-153,505-516`,
  `src/sdk/types/record.rs:184-270`, `src/executor.rs:214-368`,
  `.opencode/rules/query-dsl.md`, `.opencode/rules/api-contract.md`,
  `.opencode/references/clean-code-clean-architecture.md` (Apéndice V).
- **Referencias hacia dentro:** `vantadb::sdk::{Embedded, Fields, MemoryRecord,
  QueryResult, Value, FIELD_KEY, FIELD_NAMESPACE}` y
  `vantadb::executor::parse_iql` / `vantadb::query::Statement` — todos ya
  públicos (`tests/api/public-api.txt:2992,5140`). **No** se requiere cambio en
  el core (zona prohibida): la tarea sólo lee.
- **Referencias entrantes:** el módulo es nuevo → 0 llamadores. `core/mod.rs` gana
  una línea (`pub mod query;`). Ningún fichero existente de `vanta-memory`
  cambia de firma.
- **Veredicto:** blast radius = `core/query.rs` (nuevo) + `core/mod.rs` (+2 líneas
  de doc/registro) + `docs/dev/tasks/FIND-285.md`. Sin cambios en `src/`
  (core), `auto_recall.rs` (FIND-286 intacto), `public-api.txt` ni
  `Backlog.md`.
- **API pública nueva:** `vanta_memory::core::query::{iql, IqlError}`. Como el
  snapshot `public-api.txt` es de `vantadb`, **el commit no lleva `!`**.

## Steps

- [x] DISCOVERY: premisa campo por campo, límites medidos, blast radius, task file
- [x] RED: `core/query.rs` con el contrato y cuerpo `unimplemented!()` → `iql_rejects_write_statements_before_executing_them` falla con `not implemented: FIND-285 RED` (la ruta se ejerce de verdad)
- [x] GREEN: implementación mínima (guard read-only pre-ejecución, `parse_iql` + `Embedded::query` del core, filtro de scope por `FIELD_NAMESPACE`, relectura con `Embedded::get`)
- [x] REFACTOR: `cargo fmt` (sólo `query.rs`); `ponytail:` del N+1 con el techo real (sin `LIMIT` el fan-out es el namespace)
- [x] Review P2-01 ronda 1 (`vanta-review`, contexto fresco) → **changes-required**: 2 HIGH + 4 MEDIUM + nits
- [x] Fixes ronda 1: guard de forma (`UnsupportedShape`) para proyección/FETCH/agregados; `#[non_exhaustive]` en `IqlError`; tipo de retorno y techo de `LIMIT`/`JOIN` documentados; `TODO(core)` de `QueryResult`; test de supersesión; números del task file corregidos
- [x] Review P2-01 ronda 2 → **changes-required**: el test de colisión seguía pasando sin el filtro (claves distintas ⇒ `db.get` ya scopeaba) + `Medición` desactualizada
- [x] Fixes ronda 2: test de colisión con la **misma key** en ambos namespaces + **mutation probe** (filtro comentado → `assert 2 == 1` falla; restaurado); `Medición` re-medida (26); caveats `JOIN`/`LIMIT` documentados; test de `FETCH`
- [x] VERIFY final: contrato 18/18 · `-E 'test(iql)'` 9/9 · suite `-p vanta-memory` 780/780 (2 skipped) · clippy `-D warnings` 0 · fmt `--check` OK
- [x] Review P2-01 ronda 3 → **approve**
- [x] Cierre: task file + RESULTADO (sin commit: H-03)

## Review (GATE - agente distinto, P2-01)

- **Revisor:** `vanta-review`, contexto fresco, **3 rondas** (r1 changes-required → r2 changes-required → r3 approve). Verificó premisa en HEAD, contrato y DoD por su cuenta.
- **Ronda 1 — 🔴 changes-required** (2 HIGH, 4 MEDIUM, 3 LOW, 2 NIT). Los dos bloqueantes:
  1. *(HIGH)* una proyección nombrada (`SELECT payload …`) pasaba el guard y el puente devolvía `[]` **en silencio**, porque `Project` se queda sólo con `SYSTEM_METADATA_FIELDS` (`src/physical_plan/project.rs:28-34,58-90`) y pierde `__vanta_namespace`/`__vanta_key`. → guard `UnsupportedShape` + test.
  2. *(HIGH)* el test de scope pasaba **por la razón equivocada**: `FROM l1_alpha` ya aísla el namespace en el scan (`src/physical_plan/scan.rs:98-109`), así que borrar el filtro no rompía nada. → primera versión: dos tests nuevos (colisión de sanitización y unión `type`+namespace). **Ronda 2 los rechazó con razón:** con claves **distintas** `db.get` ya descarta la extranjera, así que el test seguía pasando sin el filtro; y el nodo de grafo caía por `FIELD_KEY`, no por namespace. → versión final: **misma key** en los dos namespaces + **mutation probe** ejecutado (filtro comentado → `left: 2, right: 1`, falla; restaurado).
  3. *(MEDIUM)* `IqlError` sin `#[non_exhaustive]` (api-contract.md R-6) → añadido.
  4. *(MEDIUM)* match exhaustivo sobre `QueryResult` sin `_` (enum de otra crate) → `TODO(core)` + deuda (el fix real es `#[non_exhaustive]` en el core, zona prohibida).
  5. *(MEDIUM)* la justificación del tipo de retorno en el task file era **falsa** ("el tipo que el crate usa en todas partes") → corregida: es el registro del SDK, excepción documentada.
  6. *(MEDIUM)* el comentario "LIMIT acota el fan-out" era falso para `FROM` sin `LIMIT` → comentario y doc comment reescritos con el techo real.
  7. *(MEDIUM)* números del task file no reproducían → corregidos con los medidos.
- **Ronda 2 — 🔴 changes-required** (1 HIGH + 1 MEDIUM de evidencia sobre 13 hallazgos: 11 cerrados, 2 abiertos). El HIGH: el test de colisión usaba claves distintas, y con claves distintas `db.get` ya descarta la fila del otro namespace (`memory_node_id` incluye el namespace), así que el test pasaba sin el filtro. Cerrado en ronda 3 con misma key + mutation probe. El MEDIUM: `Medición` (17) no reproducía (25/26) porque el doc comment creció.
- **Ronda 3 — ✅ approve** (sin bloqueantes; confirmó el mutation probe, la no-regresión de los 11 cerrados y que la evidencia del task file reproduce: `Medición` 26, contrato 18/18, 9/9, suite 780/780, `mod.rs` +4).
- **Afirmaciones que el revisor NO pudo verificar:** semántica histórica de `AS OF` sobre keys reescritas, MCP-29 end-to-end con MCP real (sólo por lectura de `scan.rs`), y los 8 archivos sucios de otros carriles del working tree (fuera de alcance).

## Deuda / fuera de alcance

- **Deuda de core detectada por el review (zona prohibida — proponer `FIND`):**
  1. `QueryResult` (`src/sdk/types/graph.rs:14`) **no** es `#[non_exhaustive]`,
     así que `vanta-memory` hace un match exhaustivo sin `_` sobre un enum de
     otra crate (api-contract.md R-6). Añadir `_` acá dispararía
     `unreachable_patterns` con `-D warnings`: el fix es en el core.
  2. `SYSTEM_METADATA_FIELDS` (`src/physical_plan/project.rs:28-34`) no incluye
     `FIELD_NAMESPACE`/`FIELD_KEY`. Añadirlos haría viable un puente que acepte
     proyecciones nombradas (y eliminaría el `UnsupportedShape` de este módulo).
  3. `Statement` (`src/query.rs:17-33`) tampoco es `#[non_exhaustive]`: el `_`
     del guard clasificaría una lectura futura como escritura (fail-closed pero
     con mensaje equivocado).
- La documentación pública de la crate (`docs/api/VANTA_MEMORY.md`) no registra
  `core::query` — está fuera de la zona exclusiva de esta tarea.
- `skill progreso` NO ejecutada: remueve la fila de `docs/dev/Backlog.md`, que es
  WIP compartido y está **fuera** de la zona exclusiva. Lo hace el orquestador
  al cerrar la wave.
- Commit de cierre: **no** ejecutado (H-03 de la orden de ejecución).
