---
title: "FIND-180 — filtros $or: cómo están por dentro, diseño del cambio y tareas atómicas"
kind: research
status: active
description: "Análisis medido del filtrado de búsqueda actual, evaluación del rediseño para $or (DSL vs estructura anidada vs or acotado) y desglose en tareas atómicas sin implementar."
tags: [research, search, filters, find-180]
---

# FIND-180 — filtros `$or`: estado, diseño y tareas atómicas

**Rol:** arquitecto. **Entregable:** análisis + recomendación + draft de ADR (el ADR firmado lo escribe el owner).
**Fila viva:** `FIND-180` en `docs/dev/Backlog.md:179` — *"`$or` no representable en filtros de bindings"*.

> **Hallazgo de alcance (importante, leer antes de nada).** "Filtro de búsqueda" en VantaDB
> son **dos modelos distintos**, no uno:
>
> | Modelo | Tipo | Superficies | Operadores |
> |---|---|---|---|
> | **Búsqueda** (`search`) | `MemorySearchRequest.filters: MemoryMetadata` | `src/sdk/serialization/vector_types.rs:113` | **solo igualdad plana** (`==`). Sin operadores, sin `$or` |
> | **Lista/recuento/borrado/export** | `MemoryListOptions.filter_ops: Option<MemoryFilter>` = `Vec<MemoryFilterItem>` | `src/sdk/types/record.rs:501,55` | 6 operadores (`Eq..Lte`), **AND-only** |
>
> `FIND-180` apunta al **segundo** modelo (`MemoryFilter`, `record.rs:55`). El primero ni siquiera
> tiene operadores (limitación documentada en `docs/api/BINDINGS_NAMESPACES.md:193`: *"`filter_ops`
> on `search()` ❌ (core limitation: flat `filters` only)"*). Ver §4 "decisión de alcance".

---

## §1. Estado actual (medido)

### 1.1 El modelo tipado core

El filtro con operadores vive en `src/sdk/types/record.rs`:

- `FilterOp` — `src/sdk/types/record.rs:27-44` — 6 variantes: `Eq`, `Neq`, `Gt`, `Lt`, `Gte`, `Lte`.
- `MemoryFilterItem { field: String, op: FilterOp, value: Value }` — `record.rs:48-52`.
- `MemoryFilter = Vec<MemoryFilterItem>` — `record.rs:55`, doc literal *"Lista de filtros combinados con AND lógico"*.

No existe ningún operador `Or`/`Not`, ni un wrapper `And`, ni un nodo anidado. El AND es **implícito**
en el `Vec`. No hay semántica de `or`/`not`/anidado latente: el `FilterOp` enum está cerrado a 6
comparadores (ningún variante booleano).

### 1.2 Cómo se evalúa contra el registro

Tres funciones de decisión, todas en `src/sdk/serialization/mod.rs`:

- `matches_advanced_filters(record, filter_ops)` — `mod.rs:1043-1061`. Es el corazón:
  ```rust
  filter_ops.iter().all(|op_item| { ... match op_item.op { Eq => a==v, ... } })
  ```
  `.all()` = AND; por cada item hace `record.metadata.get(&op_item.field)` (BTreeMap, O(log m));
  campo ausente → `false` (`mod.rs:1057-1059`). Short-circuit: el primer item que falla corta la
  iteración.
- `matches_memory_filters(record, filters)` — `mod.rs:1007-1009` — igualdad plana (modelo search y legacy).
- `memory_filters_match_with` — `mod.rs:998-1005` — la decisión de igualdad compartida (FIND-932).
- `relational_passes_memory_gate` — `mod.rs:1025-1041` — gate **crudo** sobre el mapa relacional del
  nodo (sin materializar `MemoryRecord`), usado en la ventana de búsqueda.

### 1.3 Dónde se aplica (camino caliente vs índice)

**Camino lista/count/delete/export** (`src/sdk/api/namespaces.rs`):

- Ruta indexada: `get_many(&window_ids)` **primero**, luego `matches_advanced_filters` por registro
  en memoria — `namespaces.rs:145-156` (línea 147-151 el branch `filter_ops`). **Post-filtro**: el
  registro se materializa antes de filtrar.
- Fallback full-scan: `engine.scan_nodes()` + `matches_advanced_filters` por nodo — `namespaces.rs:162-181`.
- Índice derivado de igualdad escalar existe (`indexed_ids_by_filter`, `namespaces.rs:120`;
  `is_scalar_indexable`, `mod.rs:342-351`) pero **solo sirve para `Eq` escalar**. Los operadores
  (`Gt`/`Lt`/`Gte`/`Lte`) y los valores listas **siempre** van por post-filtro o full-scan.

**Camino búsqueda** (no toca `filter_ops`): usa `filters: MemoryMetadata` como Bloom-bitset de
pre-filtro en la pata léxica (`bitset_from_filters`, `src/sdk/search/lexical.rs:448-462`) + igualdad
exacta tras hidratar (`matches_memory_filters`, `src/sdk/search/vector.rs:526-528`). La pata vectorial
selecciona estrategia pre/post filtro según selectividad (`select_filter_strategy` en
`src/sdk/search/tests.rs:866-950`; `filter_probe_is_wasteful` `vector.rs:146-158`;
`rank_by_filter_membership` `vector.rs:181-200`).

**Coste medido (forma, no cifra):** el filtro con operadores es **O(items × registros)** con
short-circuit por registro. No hay pre-cálculo por índice para OR ni para operadores de rango.

---

## §2. Las superficies de exposición y la paridad

Hay **6 superficies** que consumen el filtro. No reusan un solo parser: cada binding tiene su propio
normalizador, y dos de ellas hablan un *wire* distinto.

| # | Superficie | Forma del filtro | Parser | Archivo:línea |
|---|---|---|---|---|
| 0 | Core Rust | `MemoryFilter = Vec<MemoryFilterItem>` tipado | — | `src/sdk/types/record.rs:55` |
| 1 | Python | dict `{campo: valor \| {"$op": v}}` | `py_dict_to_filter_ops` | `vantadb-python/src/convert.rs:823-865` |
| 2 | TS (`vantadb-ts`) | DSL `$op` → normaliza a `FilterItem[]` | `normalizeFilterInput` / `toFilterItems` | `vantadb-ts/src/metadata.ts:229-273` |
| 3 | Node nativo (`vantadb-node`) | **wire array** `[{field, op:"Eq"\|.., value}]` | `parse_filter_items` | `vantadb-node/src/lib.rs:2286-2334` |
| 4 | MCP | JSON DSL `$op` | `parse_filter_ops` | `vantadb-mcp/src/validation.rs:318-358` |
| 5 | CLI | JSON DSL `$op` | `parse_filter_json` | `src/cli_handlers/crud.rs:615-664` |
| 6 | WASM | **wire array** `MetadataFilterItem[]` | `from_js` | `vantadb-wasm/src/lib.rs:1607` · d.ts `vantadb_wasm.d.ts:184-197` |

**Asimetría clave para la paridad:**

- La **DSL canónica `$op`** (flat + operadores `$eq/$neq/$gt/$gte/$lt/$lte`, AND implícito) es idéntica
  en **4 parsers**: Python (`convert.rs:823`), TS (`metadata.ts:229`), MCP (`validation.rs:318`),
  CLI (`crud.rs:615`). Todos rechazan operador desconocido explícitamente (nunca silencian) — contrato
  de error compartido.
- **Node nativo y WASM NO hablan la DSL**: hablan el *wire* array tipado (`{field, op, value}` con
  `op` PascalCase). El TS de alto nivel normaliza DSL→wire antes de llamar al nativo.
- Cualquier `$or` nuevo debe añadirse a **los 4 parsers DSL** (una clave `$or`) **y** a **los 2 wire
  array** (Node/WASM, una representación anidada del array), o la paridad Py/TS/Node/MCP/CLI se rompe.

Guarda adicional: `delete_by_filter` rechaza filtro vacío en core (`docs/api/EMBEDDED_SDK.md:81`) y
lo espeja Node (`lib.rs:2290-2294`).

---

## §3. Reglas, limitaciones y coste

### 3.1 Gramática documentada

**No hay gramática formal del DSL de filtros.** La forma se documenta ad hoc:

- `docs/api/TS_SDK.md:291` — `{field: value}` = `$eq` implícito, `{field: {"$gte": v, "$lt": v2}}` = rango.
- `docs/api/PYTHON_SDK.md:397-398` — lista de operadores soportados.
- `docs/api/EMBEDDED_SDK.md:705` — campo `filter_ops`.
- `docs/api/wire-schema.json:399` — `MemoryFilterItem` en el esquema de wire.

(Contraste: IQL **sí** tiene gramática versionada — `src/parser/grammar.rs`, `IQL_VERSION = 4` en
`docs/api/VERSIONING.md:44` — pero IQL es el lenguaje de consulta SQL-like, **otro** sistema. El DSL de
filtros no hereda esa gramática.)

### 3.2 Límites contra filtros maliciosos/exponenciales

**No hay límite de profundidad ni de tamaño** sobre el filtro hoy. Es seguro *de facto* porque el
modelo es **plano** (un `Vec` de items): no hay anidamiento, ergo no hay explosión exponencial posible.
El único guard es: filtro vacío rechazado en `delete_by_filter` (core `EMBEDDED_SDK.md:81` + Node
`lib.rs:2290`).

**Consecuencia directa del cambio:** introducir `$or`/`$and` anidados crea por primera vez la
posibilidad de anidamiento profundo. El rediseño **debe** añadir un cap de profundidad (p. ej. `MAX_FILTER_DEPTH = 8`)
y de nodos totales, validados en el boundary (mismo lugar que hoy se valida el operador desconocido).
Sin ese cap, un payload `{"$or":[{"$or":[...]}]}` anidado N niveles fuerza evaluación O(N·registros·items)
con backtracking — deuda nueva que el cambio debe no introducir.

### 3.3 Camino caliente vs pre-filtrado

- **Lista/count/delete/export:** post-filtro por registro tras `get_many` (`namespaces.rs:147-151`) o
  full-scan (`namespaces.rs:164-168`). Los operadores de rango y las listas **nunca** usan índice.
- **Búsqueda:** igualdad plana pre-filtrada por Bloom (léxica) + exacta post-hidratación; la pata
  vectorial elige pre/post según selectividad medida.
- **Implicación para `$or`:** si `$or` se añade al modelo `filter_ops` (lista/count/delete/export),
  la evaluación cae en el **mismo post-filtro** de hoy — coste lineal O(ramas × items × registros),
  sin cambio de índice para que sea correcto. El riesgo de coste es solo el fan-out de ramas.

---

## §4. Opciones de diseño comparadas

### Opción (a) — DSL textual extendido (`and`/`or`/paréntesis)

Nueva gramática de texto + parser propio, p. ej. `field == "A" or (score > 50 and lang == "en")`.

| Dimensión | Valoración |
|---|---|
| Coste implementación | **Alto**: parser nuevo (tokenizer + Pratt/recursive descent + errores) en core, y reescritura de 4 parsers DSL + 2 wire para emitir texto. |
| Coste de paridad | **Muy alto**: 6 superficies reescritas de dict/array tipado → string, con sus propios errores de sintaxis. Rompe la forma existente. |
| Semver | Breaking (cambia la forma del filtro en todos lados). |
| Riesgo DSL ambiguo | **Alto**: precedencia de `and`/`or`, paréntesis, escaping de valores con espacios — toda una clase nueva de bugs. |
| Veredicto | **Rechazada.** Rompe el modelo tipado ya establecido y la paridad sin beneficio proporcional. |

### Opción (b) — estructura tipada anidada completa (estilo Mongo `{"$or": [...]}`)

`MemoryFilter` deja de ser `Vec<MemoryFilterItem>` y pasa a un enum recursivo:

```rust
#[non_exhaustive]
pub enum MemoryFilterGroup {
    Item(MemoryFilterItem),
    And(Vec<MemoryFilterGroup>),
    Or(Vec<MemoryFilterGroup>),
}
```

| Dimensión | Valoración |
|---|---|
| Coste implementación | **Medio-alto**: enum recursivo + evaluación recursiva + serde (untagged vs tagged) + caps de profundidad/tamaño. |
| Coste de paridad | **Alto**: 4 parsers DSL aprenden `$or`/`$and` con recursión; 2 wire array cambian su forma (Node/WASM). |
| Semver | **Breaking** si reemplaza `MemoryFilter` (el alias `Vec<..>` es público en `count`/`delete_by_filter`/`export`/`filter_ops`); **aditivo** si es un tipo *nuevo* al lado del existente (ver §4 recomendación). |
| Riesgo | Bajo si se caps la profundidad; medio en serde (ambigüedad untagged entre `Item` y `And([Item])`). |
| Veredicto | Potente, pero excede el caso de uso. Postergable. |

### Opción (c) — `or` acotado, sin anidado completo (RECOMENDADA)

Solo "OR de cláusulas AND planas": cada rama del `$or` es la **forma plana actual** (lista de items),
y el `$or` no anida dentro de sí (o anida con cap duro de 1 nivel).

```rust
/// OR de cláusulas AND-planas. Aditivo: convive con `MemoryFilter` (AND) sin tocarlo.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FilterAny {
    /// OR de cláusulas; cada cláusula es la lista AND actual.
    Any(Vec<Vec<MemoryFilterItem>>),
}
```

DSL resultante (idéntico en los 4 parsers + 2 wire):

```json
{ "$or": [ {"kind": "note"}, {"kind": "message", "lang": "en"} ] }
```

| Dimensión | Valoración |
|---|---|
| Coste implementación | **Bajo-medio**: un tipo nuevo + `matches_filter_any` (reusa `matches_advanced_filters` por rama) + un campo opcional. |
| Coste de paridad | **Bajo-medio**: cada parser DSL añade **una** clave `$or` cuyo valor es un array de sub-filtros (reusa el parseo plano existente por rama); Node/WASM añaden un wire anidado de un nivel. |
| Semver | **Aditivo (minor)**: `MemoryFilter` AND intacto; `$or` llega como campo/tipo nuevo. Cero breaking a consumidores existentes. |
| Riesgo | Mínimo: un nivel de anidado, fan-out acotado; cap de nº de ramas (p. ej. 64) evita abuso. |
| Veredicto | **Cubre el caso de uso ("tipo A o tipo B") con la mitad del coste y sin breaking.** Es un escalón natural hacia (b) si más adelante se pide `$and`/`$not`. |

**Comparación agregada:**

| | (a) DSL textual | (b) anidado completo | (c) `or` acotado |
|---|---|---|---|
| Coste implementación | Alto | Medio-alto | **Bajo-medio** |
| Coste paridad (6 superficies) | Muy alto | Alto | **Bajo-medio** |
| Semver | Breaking | Breaking (o aditivo con tipo nuevo) | **Aditivo** |
| Riesgo DSL ambiguo | Alto | Medio | **Bajo** |
| Cubre "tipo A o B" | Sí | Sí | **Sí** |

### Decisión de alcance (para el owner)

El `$or` del caso de uso vive en el modelo **`filter_ops`** (lista/count/delete/export), no en el
modelo **`search.filters`** (igualdad plana, sin operadores). Hay dos interpretaciones de "filtros de
búsqueda":

1. **Mínima (recomendada):** `$or` en `filter_ops` → lista/count/delete/export. Coste (c). No toca la pata de búsqueda.
2. **Amplia:** además, dar operadores + `$or` a `search.filters` (hoy `MemoryMetadata`). Es un cambio
   mayor y ortogonal (`BINDINGS_NAMESPACES.md:193`), que conviene tratar como fila aparte, no dentro de FIND-180.

La recomendación es (1): entregar `$or` en el modelo de operadores, y dejar `search` para un FIND futuro.

---

## §5. Casos de uso que justifican el cambio

Extraídos de usos reales de metadatos tipados en el árbol:

1. **Filtrar por clase de registro (`type`/`kind`).** Los docs ya modelan `"type": "Note"`/`"note"`
   (`docs/api/HTTP_API.md:282`, `docs/api/IQL.md:401`) y la memoria MCP usa `kind` (`docs/api/MCP.md:947`,
   `docs/api/PROXY.md:207`). Caso concreto: *"dame todas las `note` **o** `task`"* — hoy exige dos llamadas y unión manual.
2. **Filtrar por idioma (`lang`).** *"recuperar documentos en `en` **o** `es`"* — un `$or` de dos `Eq` sobre el mismo campo.
3. **Recuento/borrado segmentado.** `count(ns, $or[...])` y `delete_by_filter(ns, $or[...])` hoy son
   imposibles sin N llamadas (no atómicas, no idempotentes). El `$or` devuelve atomicidad a estas dos superficies.

Estos tres son todos **OR de igualdades o de cláusulas AND simples** — exactamente lo que (c) cubre. No
encontré en el árbol un caso real que exija `$and` anidado o `$not` (eso refuerza (c) sobre (b)).

---

## §6. Tareas atómicas (sin implementar)

Esfuerzo: 🟢 S (<½ día) · 🟡 M (½–1 día) · 🔴 L (1–2 días). Todas las medidas son **estimadas**.

| ID | Título | Zona | Esfuerzo | Depende de | Contrato / medición de cierre |
|---|---|---|---|---|---|
| `FIND-180-T0` | **Decisión de contrato** (owner): alcance (1) vs (2) de §4, caps de profundidad/ramas, nombre del tipo | spec | 🟢 | — | Draft de ADR firmado en `docs/dev/architecture/adr/ADR-0068_*.md` |
| `FIND-180-T1` | Core: tipo `FilterAny`/`MemoryFilterGroup` + `matches_filter_any` recursivo + caps (depth ≤ N, ramas ≤ 64) + serde + tests | `src/sdk/types/record.rs` + `src/sdk/serialization/mod.rs` | 🟡 | T0 | `cargo test -p vantadb` verde; test de cap: `$or` de 65 ramas → `Error::Validation` |
| `FIND-180-T2` | Core: campo aditivo `filter_any: Option<FilterAny>` en `MemoryListOptions` + cableado en `list()` (post-filtro `namespaces.rs:147-151/164-168`) | `src/sdk/types/record.rs` + `src/sdk/api/namespaces.rs` | 🟡 | T1 | `list` con `$or` retorna unión; test de paridad AND↔OR |
| `FIND-180-T3` | Core: exponer `$or` en `count`/`delete_by_filter`/`export_namespace` (métodos aditivos o param nuevo) | `src/sdk/api/namespaces.rs` + `src/sdk/serialization/impl_export.rs` | 🟡 | T1 | `count(ns, or)` = suma de ramas sin duplicados; `delete_by_filter` atómico |
| `FIND-180-T4` | Python: `py_dict_to_filter_ops` aprende `$or` (array de sub-dicts) + `.pyi` stub + tests espejo | `vantadb-python/src/convert.rs` + stubs + tests | 🟡 | T1 | `test_stub_drift.py` verde; test `count` con `$or` |
| `FIND-180-T5` | TS: `normalizeFilterInput`/`toFilterItems` aprenden `$or` + `types.ts` + `d.ts` + tests | `vantadb-ts/src/metadata.ts` + `types.ts` | 🟡 | T1 | `tsc` + vitest verde; DSL `$or` normaliza a wire anidado |
| `FIND-180-T6` | Node nativo: `parse_filter_items` aprende wire `$or` anidado + `index.d.ts` + tests | `vantadb-node/src/lib.rs` | 🟡 | T1 | `cargo test -p vantadb-node`; `parse_filter_items` acepta `{or: [...]}` |
| `FIND-180-T7` | MCP + CLI: `parse_filter_ops`/`parse_filter_json` aprenden `$or` + cap de profundidad | `vantadb-mcp/src/validation.rs` + `src/cli_handlers/crud.rs` | 🟡 | T1 | mcp_tests + cli_tests verdes; operador desconocido sigue rechazándose |
| `FIND-180-T8` | WASM: `MetadataFilter` d.ts + `from_js` aprenden `$or` (o **deferir** si fuera de scope) | `vantadb-wasm/src/lib.rs` + `vantadb_wasm.d.ts` | 🟢/— | T1 | d.ts coherente; si se difiere, documentar en la fila |
| `FIND-180-T9` | Docs: `TS_SDK.md`/`PYTHON_SDK.md`/`NODE_SDK.md`/`EMBEDDED_SDK.md` + `wire-schema.json:399` + `openapi.yaml:616` | docs | 🟡 | T2-T8 | `$or` documentado en las 3 superficies + schema de wire regenerado |
| `FIND-180-T10` | ADR firmado (owner) + `CHANGELOG.md` (release-plz) | docs/ADR | 🟢 | T0 | ADR aceptado; changelog registra feature additivo |

**Notas de dependencias:** T1 es el habilitador de las 4 paridades (T4-T7) que pueden correr en
paralelo entre sí. T2/T3 dependen de T1 (core) y son independientes de las paridades. T9 cierra después
de T2-T8. T0 (decisión de contrato) es el gate de entrada de todo.

**Riesgos identificados:**

1. **Asimetría Node/WASM vs DSL** (§2): si T6/T8 se olvidan, la paridad Py/TS/Node se rompe silenciosamente.
2. **Serde del enum recursivo** (si se elige (b)): untagged ambiguo entre `Item` y `And([Item])` — mitigar con representación adjunta/tagged.
3. **Sin cap de profundidad** → payload anidado exponencial (§3.2). Obligatorio en T1.
4. **`delete_by_filter` vacío/`$or` vacío**: definir si `{"$or": []}` es error (recomendado, espejando el guard actual) o no-op.

---

## §7. Draft de ADR (lo firma el owner — no es el ADR firmado)

> Plantilla abreviada; el owner decide número (`ADR-0068`), status y redacción final.

```markdown
---
title: "ADR-0068: $or acotado en filtros de operadores (aditivo, sin anidado completo)"
kind: adr
status: proposed
description: "FIND-180. Añadir OR de cláusulas AND-planas al modelo filter_ops sin tocar el
  MemoryFilter AND actual: tipo nuevo + campo opcional + clave $or en los 4 parsers DSL y 2 wire.
  Cubre 'tipo A o tipo B' con semver aditivo; $and/$not anidados quedan fuera."
tags: [vantadb, architecture, adr, api, filters, find-180]
created: "2026-12-07"
---

## Contexto

`MemoryFilter = Vec<MemoryFilterItem>` (src/sdk/types/record.rs:55) es AND-only plano. Los bindings
Py/TS/Node/MCP/CLI no pueden expresar OR lógico (FIND-180). El caso de uso es "tipo A o tipo B" en
filtros de operadores (list/count/delete/export), no en search.filters (igualdad plana, sin operadores).

## Decisión

Añadir, de forma aditiva:

1. Tipo nuevo `FilterAny` (OR de cláusulas AND-planas) con caps (profundidad y nº de ramas).
2. Evaluador `matches_filter_any` que reusa `matches_advanced_filters` por rama.
3. Campo opcional `filter_any: Option<FilterAny>` en MemoryListOptions + exposición en
   count/delete_by_filter/export.
4. Clave `$or` (array de sub-filtros planos) en los 4 parsers DSL (Python/TS/MCP/CLI) y wire
   anidado en Node/WASM.

`MemoryFilter` (AND) queda intacto. Sin breaking: semver minor.

## Alternativas rechazadas

- DSL textual `and`/`or`/paréntesis: rompe el modelo tipado y la paridad; nuevo parser; ambiguo.
- Anidado completo `$and`/`$or`/`$not` (Mongo): excede el caso de uso; serde recursivo ambiguo;
  coste mayor. Queda como evolución futura si se pide `$not`/`$and` explícito.

## Consecuencias

- Paridad Py/TS/Node/MCP/CLI/WASM se mantiene añadiendo una clave, no reescribiendo.
- Nuevo requisito de cap de profundidad (inexistente hoy, seguro por planaridad).
- search.filters sigue sin operadores (limitación ortogonal documentada, FIND futuro).
```

---

## Referencias (archivo:línea)

- Fila viva: `docs/dev/Backlog.md:179` · origen WIRE-03: `docs/dev/tasks/closed/WIRE-03.md:29,53`
- Modelo core: `src/sdk/types/record.rs:27-55` · evaluación: `src/sdk/serialization/mod.rs:998-1061`
- Lista: `src/sdk/api/namespaces.rs:120-181,254,330` · search: `src/sdk/serialization/vector_types.rs:113`,
  `src/sdk/search/mod.rs:269-333`, `src/sdk/search/lexical.rs:448-462`, `src/sdk/search/vector.rs:146-200`
- Parsers: `vantadb-python/src/convert.rs:823` · `vantadb-ts/src/metadata.ts:229` ·
  `vantadb-node/src/lib.rs:2286` · `vantadb-mcp/src/validation.rs:318` · `src/cli_handlers/crud.rs:615` ·
  `vantadb-wasm/src/lib.rs:1607` / `vantadb_wasm.d.ts:184-197`
- Docs: `BINDINGS_NAMESPACES.md:193` · `TS_SDK.md:291` · `PYTHON_SDK.md:397` · `EMBEDDED_SDK.md:81,705` ·
  `wire-schema.json:399` · `openapi.yaml:616`
