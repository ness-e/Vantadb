---
title: "FIND-1075 — memoria de evidencia por arista: dónde vive, cómo reconcilia y qué se expone"
kind: research
status: active
description: "Diseño de la procedencia completa por arista del grafo (estrategia, candidatos, confianza reportada) sin extender add_edge ni codificarla en peso/label: sidecar como record de memoria en un namespace reservado, estado attached/stale/orphaned calculado contra la arista viva y barrido explícito de huérfanos."
tags: [research, graph, edge-evidence, provenance, find-1075, code-index]
---

# FIND-1075 — memoria de evidencia por arista: dónde vive, cómo reconcilia y qué se expone

**Índice:** §1 qué hay y qué falta · §2 contrato C12 · §3 opciones · §4 modelo de datos ·
§5 layout del sidecar · §6 ciclo de vida y reconciliación · §7 API · §8 límites declarados ·
§9 verificación · §10 referencias

**Premisa (medida):** `add_edge` recibe `label`/`weight`/`created_at_ms`, no un objeto de procedencia
(`src/sdk/api/graph.rs:458`), y las aristas `references` del indexador llevan peso
`REFERENCE_CONFIDENCE = 0.5` sin estrategia ni candidatos (`vantadb-code/src/lib.rs:162`,
`add_reference_edges` → `add_edge(..., Some(REFERENCE_CONFIDENCE), None)`;
`rg -n 'strategy' vantadb-code/src` → `0`). Las líneas del indexador son un blanco móvil: otra tarea
del mismo plan (`FIND-1079`) está editando ese archivo en paralelo.

**Decisión del owner (2026-12-10):** **A · memoria de evidencia asociada** — no extender `add_edge`
ni codificar la procedencia en el peso o el label. Este documento fija la representación, el ciclo de
vida y la API.

---

## §1. Qué hay hoy y qué falta

| Pieza | Estado real | Evidencia |
|---|---|---|
| Arista como dato | `Edge { target, label_id, weight, reverse, created_at_ms }` dentro de los dos nodos extremos — **sin metadata** | `src/node/edge.rs:9-23` |
| Vista SDK de la arista | `EdgeRecord { target, label, weight, reverse, created_at_ms }` | `src/sdk/serialization/graph_types.rs:9-26` |
| Escritura | `add_edge` hace read-modify-write de la lista completa de aristas de ambos nodos bajo `purge_lock` | `src/sdk/api/graph.rs:462-527` |
| Borrado | `remove_edge` borra ambas mitades; el indexador borra y re-crea cada arista de referencia por pasada (R3) | `src/sdk/api/graph.rs:221-256`; `vantadb-code/src/lib.rs:404-411,1473-1501` |
| Resolución de referencias | mención textual con máscara de comentarios/strings; peso fijo 0,5; sin estrategia, sin candidatos, sin confianza declarada | `vantadb-code/src/lib.rs:28-32,162,1441-1469` |

Lo que falta no es "otro campo en la arista": es **la memoria de por qué existe la arista** —
qué estrategia la resolvió, qué candidatos compitieron, con qué confianza reportada — legible por el
indexador (que la escribe) y por el agente (que la consulta).

## §2. Contrato canónico: C12 `CodeEvidenceImport`

`docs/dev/extraccion/transversal/CONSOLIDATED.md` §C12 define el único contrato de evidencia
code-memory:

```
identity: {repo, revision, producer, schema_version, generation}
refs:     {source, target} con relation + direction
evidence: {origin: Ast|Heuristic|Model|Unknown, span?, hash?, reported_weight?}
```

Reglas que este diseño hereda textualmente:

- **`reported_weight` es opcional y `peso ≠ confianza`** (C12:155) — la confianza reportada por el
  productor nunca se convierte en la confianza canónica del record (`MemoryRecord.confidence`).
- **Resuelto, ambiguo y externo son estados distintos** (Ficha A, `CODEBASE-MEMORY-MCP.md:75-76`):
  la ambigüedad se conserva en la lista de candidatos, no se colapsa a un peso.
- **`unresolved` no crea un destino supuesto** (Ficha A:86-87): la evidencia exige una arista real.
- **`add_edge` no acredita metadata arbitraria ni transacción de todos los extremos** (C12:154) —
  por eso la evidencia no vive en la arista.

La identidad C12 (`repo`, `revision`, `producer`, `schema_version`, `generation`) es del **importador**
(`FIND-1090` / SCIP), no de este almacén: acá se persiste la parte que se asocia a la arista viva
(estrategia, candidatos, confianza reportada, origen, span) y su **generación de arista** observada al
escribir. El import DTO sigue siendo C12 y no se define otro.

## §3. Opciones evaluadas

### A · Evidencia como metadata de la arista

`Edge` no tiene metadata y su forma es wire format postcard con `Deserialize` manual
(`src/node/edge.rs:9-23,33-104`): añadir un campo cambia el formato on-disk (nodos `VantaFile`,
`STORAGE_VERSIONING`), rompe la compat de lectura y toca `src/node/**` (fuera de la zona de la fila).
`EdgeRecord` tampoco tiene metadata (`graph_types.rs:9-26`). **Descartada.**

### B · Record de evidencia con `derived_from` al nodo

`derived_from` es un campo de `MemoryInput`/`MemoryRecord` que crea aristas `derived_from` hacia
records padre del mismo namespace (`src/sdk/types/record.rs:225-238,396-399`; `FIELD_DERIVED_FROM`).
Dos conflictos duros: (1) exige `ConfidenceClass::Derived`, y los records derivados **prohíben**
`confidence` declarada (D4b) — exactamente el dato que C12 exige conservar sin canonizar; (2) los
padres son records, no aristas, y un nodo de grafo creado con `insert_node` puede no ser record.
Además añade aristas `derived_from` al grafo (infla el grafo: riesgo 2 de la fila). **Descartada.**

### C · Sidecar como record de memoria en un namespace reservado

La evidencia es un `MemoryRecord` normal en un namespace reservado:

- Reutiliza **todo** el stack: WAL/durabilidad, `put`/`get`/`list`/`delete`, admisión, audit,
  aislamiento por namespace, export/restore.
- No toca `Edge`/`EdgeRecord` ni `add_edge`/`remove_edge` → cero riesgo para los ~30 call sites.
- La identidad de la arista es una clave determinista → un rebuild (R3) re-escribe la misma clave
  (upsert idempotente) o deja evidencia detectable por generación.
- Precedente del proyecto: el repo-map ya vive como record `repo-map:summary` en `{namespace}/repo-map`
  (`vantadb-code/src/repo_map.rs:15-16,39-41`).

**Elegida.** Coste declarado: un namespace reservado visible en `list_namespaces`, y la evidencia
paga el camino gobernado de `put` (audit + índices derivados). Es un record más, no un segundo
motor de almacenamiento.

## §4. Modelo de datos

Todo el modelo vive en `src/sdk/api/graph.rs` (zona de la fila). Enums públicos crecientes →
`#[non_exhaustive]` (`api-contract.md` R-6); `EdgeEvidence` y `EdgeEvidenceReport` llevan `Default`
(y `serde(default)` donde se deserializan) para crecer sin romper, y `EdgeEvidenceRecord` es una
vista de salida `Serialize`-only (no es formato persistido).

```rust
/// Origen de una resolución (C12 `evidence.origin`).
#[non_exhaustive]
pub enum EvidenceOrigin { Ast, Heuristic, Model, Unknown }   // serde snake_case; Default = Unknown

/// Un target competidor considerado al resolver la arista.
pub struct EvidenceCandidate { pub target: u128, pub reason: Option<String>, pub score: Option<f32> }

/// Span de fuente (líneas 1-based, inclusivo).
pub struct EvidenceSpan { pub start_line: u64, pub end_line: u64 }

/// Evidencia de resolución reportada por un productor para UNA arista dirigida.
pub struct EdgeEvidence {
    pub origin: EvidenceOrigin,
    pub strategy: Option<String>,
    pub candidates: Vec<EvidenceCandidate>,
    pub confidence: Option<f32>,        // reportada [0,1] finita; NUNCA canónica
    pub reported_weight: Option<f32>,   // peso sugerido; ≠ confianza
    pub span: Option<EvidenceSpan>,
    pub producer: Option<String>,
}

/// Estado de adjunción calculado en lectura.
#[non_exhaustive]
pub enum EdgeEvidenceStatus { Attached, Stale, Orphaned }

/// Evidencia releída + estado contra la arista viva + generación observada.
pub struct EdgeEvidenceRecord {
    pub source: u128, pub target: u128, pub label: String,
    pub evidence: EdgeEvidence, pub status: EdgeEvidenceStatus,
    pub edge_created_at_ms: u64,   // generación para la que se escribió
    pub recorded_at_ms: u64,       // último write del record
}

/// Resultado del barrido.
pub struct EdgeEvidenceReport { pub scanned: u64, pub attached: u64, pub stale: u64,
                                pub orphaned: u64, pub deleted: u64, pub corrupt: u64,
                                pub foreign: u64, pub errors: u64 }
```

Mapeo C12 → Vanta: `refs.source/target` = `(source, target)` de la identidad + `label` como
`relation` y la dirección implícita en el orden; `evidence.origin` → `origin`; `evidence.span` →
`span`; `reported_weight` → `reported_weight`; estrategia y candidatos → `strategy`/`candidates`;
`identity.generation` → `edge_created_at_ms` (la generación observable de la arista). `identity.repo/
revision/producer` quedan del importador; `producer` se conserva opcional en la evidencia.

`u128` en JSON usa `u128_serde` (string decimal) porque serde_json no representa u128 completo
(precedente: `EdgeRecord`, `graph_types.rs:11-12`).

## §5. Layout del sidecar

| Pieza | Valor |
|---|---|
| Namespace | `__vanta_edge_evidence` (reservado, interno; `validate_namespace` lo admite: `serialization/mod.rs:238-261`) |
| Clave | `{source:032x}:{target:032x}:{label}` — reversible, se parsea con `splitn(3, ':')`; `validate_key` admite cualquier byte no-NUL ≤512 (`:263-283`); label con NUL o clave >512 → `Error::Validation` |
| Payload | JSON de `EdgeEvidence` (fuente de verdad de la evidencia) |
| Metadata mirror | `edge_source` (String, **decimal**), `edge_target` (String, decimal), `edge_label` (String), `edge_created_at_ms` (String decimal — full `u64`; `Value::Int` es `i64` y un cast envuelve por encima de `i64::MAX`), `evidence_origin` (String), `evidence_strategy` (String, si hay), `evidence_confidence` (Float, si hay) |

Los mirrors permiten `list` filtrando por extremo/estrategia sin abrir el payload; **no** son
autoridad (la clave y el payload lo son). Los mirrors de id son decimales (el id numérico que
maneja el productor) mientras la clave es hex: la trampa está declarada, la clave manda.
Los metadata keys evitan el prefijo reservado `__vanta_`
(`RESERVED_PREFIX`, `serialization/mod.rs:14,285-299`). Ejemplo:

```
namespace: __vanta_edge_evidence
key:       00000000000000000000000000003a2f:00000000000000000000000000004b10:references
payload:   {"origin":"heuristic","strategy":"textual_mention","candidates":[{"target":"19216",...}],
           "confidence":0.5,"reported_weight":0.5}
metadata:  edge_source=15023, edge_target=19216, edge_label=references,
           edge_created_at_ms=1765000000000, evidence_origin=heuristic,
           evidence_strategy=textual_mention, evidence_confidence=0.5
```

## §6. Ciclo de vida y reconciliación (R3)

**Escribir** (`put_edge_evidence`): valida la evidencia, exige que **ambos extremos** estén vivos y
que la mitad forward exista en `source`, captura su `created_at_ms` como generación y hace upsert de
la clave determinista con `dedup_policy: Off` explícito (la política configurada `exact`/`semantic`
podría reforzar o superseder otro record con payload idéntico y perder éste en silencio). Dos imports
de la misma evidencia → un solo record (idempotente). Nunca se crea evidencia sin arista.

**Leer** (`get_edge_evidence`): relee el record, valida el payload (mismo contrato que en escritura)
y compara la generación guardada contra la arista viva:

| Arista viva | Estado |
|---|---|
| ambos extremos vivos y `created_at_ms == generación guardada` | `attached` |
| ambos extremos vivos y `created_at_ms != generación guardada` (re-creada) | `stale` |
| no existe (borrada, o un extremo borrado) | `orphaned` |

El estado **se calcula, no se persiste**: no puede quedar desactualizado. La mitad forward es la
identidad canónica (add/remove escriben/borran ambas mitades en una llamada); una mitad reverse
colgando queda como límite declarado. El estado es un snapshot no atómico (dos lecturas): una
eliminación concurrente puede devolver `attached` por última vez; la siguiente lectura lo corrige.

**Rebuild del índice (R3):** el indexador borra la arista (la evidencia queda `orphaned`), la
re-crea (queda `stale` si no se re-escribió) y la pasada de referencias vuelve a escribir la
evidencia (upsert → `attached`). Un crash entre pasos deja `orphaned`/`stale` = huérfana detectable,
nunca una evidencia mintiendo `attached`.

**Barrer** (`reconcile_edge_evidence`): fase 1 pagina el namespace (con `include_quarantined` para
que un record en cuarentena no acorte la página y corte el barrido) y clasifica; fase 2 borra solo
los `orphaned` (arista ausente). Las `stale` (arista viva) se conservan y reportan; los registros
ajenos (`foreign`, clave no parseable), corruptos con arista viva (`corrupt`) y los no clasificables
por error de lectura (`errors`) se conservan y reportan. El barrido no borra mientras pagina: el
cursor de `list` es un offset sobre el índice de namespace (`namespaces.rs:50-98`) y borrar en el
medio salta registros. Antes de borrar re-verifica la arista: el TOCTOU residual (re-creación entre
el re-check y el delete) queda declarado, sin delete condicional disponible.

## §7. Contrato de API

```rust
impl Embedded {
    /// Upsert de la evidencia de la arista dirigida (source → target, label).
    /// Error: NodeNotFound si falta source o target; Validation si no hay arista, si la
    /// evidencia es inválida o si la clave excede 512 bytes.
    pub fn put_edge_evidence(&self, source: u128, target: u128, label: &str,
                             evidence: EdgeEvidence) -> Result<()>;

    /// Evidencia de la arista + estado contra la arista viva. None si no hay record.
    pub fn get_edge_evidence(&self, source: u128, target: u128, label: &str)
                             -> Result<Option<EdgeEvidenceRecord>>;

    /// Borra la evidencia huérfana y reporta el inventario. O(evidencia) paginado.
    pub fn reconcile_edge_evidence(&self) -> Result<EdgeEvidenceReport>;
}
```

Invariantes:

1. `add_edge`/`remove_edge`/`ensure_edge` sin cambio de firma ni semántica (`add_edge` no se toca).
2. `Edge`/`EdgeRecord` sin cambio de campo ni de wire format.
3. `confidence` reportada es un eje distinto del peso y de `MemoryRecord.confidence`; nunca se
   propaga al record canónico.
4. Estado calculado contra la arista viva; el único dato persistido es la generación observada.
5. Errores: `NodeNotFound` (nodo faltante), `Validation` (arista inexistente, campos no finitos,
   confianza fuera de `[0,1]`, span invertido, clave inválida, record corrupto). Nada de panics
   (`core-engine.md` R-3).
6. Concurrencia: entre la validación de la arista y el `put` puede colarse un `remove_edge` →
   queda `orphaned`, que el barrido limpia. No se toma `purge_lock` por fuera: `put` ya lo toma y
   `parking_lot::RwLock` no es reentrante (`concurrency-async.md` §8).
7. La escritura del sidecar es un upsert por clave: `dedup_policy: Off` explícito, sin depender de la
   política configurada.
8. El payload persistido es tolerante a orígenes futuros (`origin` desconocido → `Unknown`) y se
   valida al leer con el mismo contrato que al escribir.

## §8. Límites declarados

- Un record por identidad de arista: dos productores con estrategias distintas se pisan
  (last-writer-wins). Salida: añadir la estrategia a la clave (requiere API de lectura múltiple).
- La generación es el `created_at_ms` de la arista, **suministrado por el caller** y no único: una
  re-creación con el mismo timestamp (mismo milisegundo o un valor explícito repetido) es
  indistinguible de la original. Una generación real exige un campo nuevo en `Edge` (wire format,
  fuera del contrato).
- La mitad reverse no se inspecciona: una mitad corrupta a mano no se detecta (add/remove
  mantienen ambas mitades).
- El namespace reservado no está protegido contra escrituras del usuario y es visible en
  `list_namespaces`, en el audit log y en `export_all` (el sidecar viaja en los backups). El
  barrido solo borra registros reconocidos como propios (clave parseable **y** mirror de
  generación presente; un payload JSON cualquiera no prueba ownership porque `EdgeEvidence` tiene
  todos los campos opcionales); un usuario que escriba la clave y el mirror con la forma exacta de
  la evidencia puede impersonarla.
- Con `Config::embed_on_put = true` la escritura del sidecar pasa por `embed_missing_vectors`
  (`memory.rs:1349-1350`): sin provider la escritura falla; con provider paga un embedding por
  evidencia y la mete en el índice vectorial. Es una interacción del `put` genérico, no del
  sidecar; su salida es un opt-out interno en `memory.rs` (fuera de esta zona).
- `stale` no lo borra ninguna API (solo se reporta): en rebuilds donde el productor no reescribe,
  el sidecar crece. El operador puede borrar la evidencia con `delete` sobre el namespace.
- El barrido no cachea nodos: O(2 × evidencia × get). Mejora si algún día mide mal: memoizar por
  `source`.
- El estado es un snapshot no atómico de dos lecturas (ver §6) y el delete del barrido tiene un
  TOCTOU residual declarado.
- Un error de lectura de un ítem no aborta el barrido: se cuenta en `errors` y se conserva.
- La evidencia no se hereda al nodo: si el nodo extremo se borra, la evidencia queda `orphaned`.
- **Cierre fuera de esta zona (CERRADO en la resume del 2026-12-10):** los tipos se re-exportan
  desde `src/sdk/mod.rs` (nombrables como `vantadb::sdk::*`), el golden
  `tests/api/public-api.txt` se regeneró (+185 líneas, solo símbolos de evidencia) y
  `docs/api/EMBEDDED_SDK.md` documenta la API. Pendiente solo el filtrado de `export_all` y el
  opt-out de `embed_on_put` en `memory.rs` si el owner los prioriza.

## §9. Verificación (contrato de la fila)

`cargo test -p vantadb --lib graph` con, como mínimo:

1. Roundtrip: crear evidencia → releerla con todos sus campos y `attached`.
2. Al borrar la arista: la evidencia **queda marcada** `orphaned` (no desaparece sola).
3. `reconcile_edge_evidence`: borra la huérfana, conserva la `attached`, reporte correcto.
4. Re-crear la arista con otra generación → `stale`.
5. `put` rechaza arista inexistente (nunca huérfana por construcción) y nodo inexistente.
6. Upsert: dos escrituras → un solo record (idempotencia).
7. Validación: confianza no finita o fuera de `[0,1]` rechazada en escritura y en lectura.
8. Borrar el extremo target → `orphaned` (la mitad forward sola no es arista) y `put` rechazado.
9. Bajo `DedupPolicy::Exact`, dos aristas con evidencia idéntica conservan dos records.
10. Generación `u64::MAX` → roundtrip exacto y el barrido no la borra.
11. Origen desconocido (de una versión futura) → `Unknown`, no error.
12. El barrido conserva y reporta `foreign` y `corrupt` con arista viva.
13. La evidencia no toca el peso/label de la arista ni la confianza canónica del record.

## §10. Referencias

- `docs/dev/extraccion/codebase-memory-mcp/CODEBASE-MEMORY-MCP.md` §Ficha A (línea 61) y §3 riesgo C3.
- `docs/dev/extraccion/transversal/CONSOLIDATED.md` §C12 (línea 151).
- `src/sdk/api/graph.rs` (`add_edge`/`remove_edge`), `src/node/edge.rs`, `src/sdk/types/record.rs`.
- `vantadb-code/src/lib.rs` (productor actual de las aristas `references`).
- `.opencode/rules/api-contract.md`, `.opencode/rules/core-engine.md`.
- `FIND-1076` (calls reales) y `FIND-1090` (SCIP) consumen este diseño.
