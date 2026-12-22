---
title: "MEMG-26 — Frontera del event log semántico de memoria (spec + decisión de slice)"
kind: research
status: active
description: "Fija la frontera del log semántico de memoria contra genlog, audit, linaje y transporte; define eventos, IDs estables, actor/sesión, retención/GC y GDPR; decide el slice mínimo implementado y lo diferido"
tags: [vantadb, memory, event-log, provenance, gdpr, boundary]
---

# MEMG-26 — Frontera del event log semántico de memoria

> **Qué es este documento:** la decisión de frontera que el spec
> [docs/api/memory-events.md](../../api/memory-events.md) (`proposed`, DIST-19 S7)
> no tenía: qué corriente de datos posee qué, cómo se identifican los eventos de
> forma estable, quién es el actor cuando la base es un `Embedded` sin identidad,
> cuánto vive el log y cómo se borra. El envelope del spec previo se mantiene; acá
> se fija su semántica operativa y se decide qué parte se implementa ya.
>
> **Fila origen:** `MEMG-26` en `docs/dev/Backlog.md:108`. **Task file:**
> [MEMG-26](../tasks/complete/MEMG-26.md). **Placement heredado:**
> [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) O3
> (`accepted`): la política y el ciclo de vida de memoria viven en
> `vanta-memory`, no en el core ni en MCP.

## 0. Resumen de la decisión

```
1. El log semántico NO es un store nuevo de verdad histórica: es una CAPA de
   historia causal sobre VantaDB (el WAL sigue respondiendo durabilidad).
2. No se colapsa con genlog, audit ni linaje: cada corriente tiene dueño,
   vocabulario, identidad y retención distintos (§1).
3. event_id = content-addressed (sha256) sobre los campos semánticos: estable
   entre procesos y namespaces, sin coordinador.
4. actor se DECLARA (system | agent:<id> | user:<id>), nunca se infiere; en
   Embedded el default es `system`.
5. Retención = cap keep-recent por sesión (100) en el slice, sin TTL; metadata
   only (sin vector ni sparse) para no costar HNSW/text.
6. GDPR: el payload no lleva contenido; la erasure cascade purga las refs
   citadas en Hard/Certified y certifica sus bytes en Certified.
7. Slice implementado: envelope + event_id + store/cap/query + UN emisor
   (MemoryCaptured en el write L1) + purga en forget. Lo demás se difiere con
   triggers declarados (§7).
```

## 1. Frontera: cinco corrientes, un solo dueño por pregunta

El riesgo medido de esta tarea es tener "tres logs con vocabularios distintos".
La resolución no es unificarlos: es que cada uno responda **una** pregunta y no
pueda llevar el vocabulario del otro.

| Corriente | Dueño | Qué responde | Identidad | Retención | Borrado |
|---|---|---|---|---|---|
| **WAL** (`src/wal*.rs`, storage) | core | ¿el estado sobrevive a un crash? (durabilidad/replay) | secuencia física del journal | política del WAL | checkpoints/compaction |
| **Audit trail** (`src/audit.rs`, `AuditEvent`/`AuditLogger`) | core | ¿qué operaciones de storage ejecutó el motor? (seguridad, Art. 12) | `entry_hash` encadenado (Merkle) + `request_id` | JSONL WORM-ready con rotación | retención de auditoría |
| **Generation log** (`memory_generation_log`, MEM-41) | `vanta-memory` | ¿qué run de generación L1/L2/L3 se ejecutó y cómo terminó? (diagnóstico) | ninguna estable: `{ts:013}_{seq}` por sesión | cap 100/sesión, best-effort | hoy no participa del cascade forget |
| **Linaje** (`superseded_by`, `derived_from`, `ontology::ensure_lineage_edge`) | core + `vanta-memory` | ¿de dónde viene y qué reemplazó este registro *ahora*? (estado actual) | `memory_node_id(ns, key)` | vive con el registro | cascada del registro |
| **Event log semántico** (`memory_event_log`, este doc) | `vanta-memory` | ¿qué le pasó a la memoria, quién lo hizo, con qué refs y evidencia? (historia causal) | `event_id` content-addressed + refs `ns:key` | cap 100/sesión, metadata-only | purga en la erasure cascade |
| **Transporte de eventos** (FIND-303) | MCP/server | ¿cómo viaja un evento entre instancias? (sync) | la del mensaje | la del transporte | la del transporte |

Reglas de frontera (invariantes):

1. **Ninguna corriente lleva el vocabulario de otra.** El audit no gana
   `event_type`; genlog no gana `causal_parent`; el event log no lleva op names,
   hashes de query, prompts ni contenido; el WAL no sabe de eventos semánticos.
2. **Una proyección unidireccional es lo único permitido:** un evento puede
   *citar* un artefacto de otra corriente en `evidence` (por ejemplo un
   `run_id` de dream o un id de genlog), pero nunca embebe su registro entero.
   La cita es un puntero, no una copia.
3. **El significado viaja con el evento; la transferencia es del transporte.**
   FIND-303 puede mover bytes de evento sin reinterpretarlos.
4. **El estado actual no se duplica:** `superseded_by`/`derived_from` siguen
   siendo la verdad vigente del registro; el log guarda la *transición*, no el
   estado (un lector no reconstruye el grafo leyendo el log).

## 2. Eventos

### 2.1 Vocabulario

El log semántico de memoria adopta **solo las transiciones de estado de
memoria** del spec previo, con `MemoryEventType` (`#[non_exhaustive]`, wire
`PascalCase`, rechazo de token desconocido — nunca se infiere):

| Tipo | Se emite cuando | `evidence` lleva |
|---|---|---|
| `MemoryCaptured` | un write L1 persiste (store/update/merge) | refs `l1/<sesión>:<id>`, sesión |
| `MemoryDerived` | un registro se deriva de padres | parents (`derived_from`) |
| `MemorySuperseded` | un registro reemplaza a otro | old → new (`superseded_by`) |
| `MemoryValidated` | se afirma confianza/validez | confianza nueva, validador |
| `MemoryQuarantined` | contenido en cuarentena | reason code |
| `MemoryPromoted` | dream aplica una promoción | `DreamRun.run_id` |

Los eventos de host del spec previo (`Decision*`, `Task*`,
`ArtifactChanged`, `SourceObserved`) **no** son eventos de memoria: pertenecen al
task-system/host, que ya registra sus transiciones en `docs/dev/tasks/`
(evidencia: ADR-0070 limita la política de memoria a `vanta-memory`; duplicarlas
crearía otro log con vocabulario ajeno). El envelope queda genérico para que un
host los use si lo necesita, no este crate.

### 2.2 Reglas

- **Un evento = una transición de un anchor.** Nunca un resumen de batch.
- **Sin edición retroactiva:** una corrección es un evento nuevo
  (`MemorySuperseded` o un evento con `causal_parent` al erróneo).
- `result` ∈ `ok | failed | superseded` (`failed` lleva el error en `evidence`).
- **`evidence` es JSON, no contenido:** hashes, ids, conteos, run ids, reason
  codes. Nunca texto de la memoria, prompts completos, embeddings ni key
  material.
- Envelope: `event_id, event_type, timestamp_ms, actor, project, session, task,
  source, input_refs, output_refs, decision_refs, causal_parent, confidence,
  result, evidence` (el del spec previo, sin cambios de campo).

## 3. IDs estables

### 3.1 `event_id`

`event_id = "evt-" + hex(sha256(encoding de los campos de identidad))[:32]`.

- Se codifica **cada campo** con prefijo de longitud + representación serde
  determinista: los escalares y listas por su forma serde, `confidence` por sus
  4 bytes `to_bits`, y `evidence` canonicalizado (claves de objeto ordenadas en
  toda profundidad). No se hashea un objeto JSON dependiente del orden de
  claves ni del feature `preserve_order` de `serde_json`.
- Propiedades: mismo *envelope* (mismos campos) → mismo id en cualquier
  proceso/máquina/namespace; un campo distinto → id distinto; sin reloj global
  ni coordinador. Un hecho re-observado más tarde tiene otro `timestamp_ms` y
  por tanto otro id: dos capturas en tiempos distintos son dos eventos.
- Tradeoff aceptado: ids largos y **toda corrección cambia el id** (por diseño:
  las correcciones son eventos nuevos).
- Alternativas rechazadas: ULID/secuencia (no reproducible entre procesos),
  `memory_node_id` solo (identifica el registro, no el evento: dos eventos del
  mismo registro colisionarían).

### 3.2 Refs y anchors

- Toda referencia a un registro es `ns:key` (`l1/<sesión>:<id>`), nunca un id
  desnudo: un id suelto es ambiguo entre sesiones y entre niveles.
- `memory_node_id(namespace, key)` es la dirección canónica del registro
  (u128 determinista, `lineage_graph.rs:8-11`) y puede viajar en `evidence`
  como anchor; no reemplaza a `event_id`.
- `causal_parent` es **advisory**: un padre ausente (crash entre escrituras)
  nunca invalida al hijo.
- `decision_refs`: ids opacos del sistema de decisiones (registry de claves,
  ADR-0057) o del task-system; el log no los interpreta.
- Un id no se reutiliza; el key de storage (`{ts:013}_{event_id}`) es una
  dirección ordenada, **no** la identidad: un lector deduplica por `event_id`.

## 4. Actor y sesión

- `actor` es una **declaración** del host, no una autenticación:
  `system` (default del pipeline embedido) · `agent:<id>` · `user:<id>`. Un kind
  desconocido se rechaza en parse; nunca se adivina desde el contenido.
- Un `Embedded` no tiene identidad de usuario: el pipeline pasa `system` salvo
  que el host declare otra. `MemoryRecord` ya modela `user_id`/`agent_id` como
  `Option<String>` con default de tenancy (`l1_writer.rs:210,236-237`) — el
  actor sigue el mismo principio: campo declarado, nunca inferido.
- `session` = session key del pipeline (la misma de los namespaces `l1/` y
  `genlog/`); vacía se rechaza. `project`/`task` son coordenadas opcionales
  (`""` = sin scope).
- Sin firma ni atribución criptográfica en este crate: eso es transporte
  (FIND-303) o audit del core.

## 5. Retención, GC y presupuesto

- **Namespace propio:** `memevt/<sesión sanitizada>`; **key:**
  `{ts_ms:013}_{event_id}` (orden lexicográfico = cronológico, sin colisión en el
  mismo ms; la key se repite solo si el envelope es idéntico, mismo ms — una
  re-emisión posterior es un evento nuevo).
- **Cap keep-recent por sesión: 100** (`MAX_EVENTS_PER_SESSION`), aplicado en
  cada write sobre una página acotada. Precedente exacto: MEM-41
  (`store.rs:17`). Techo declarado (`ponytail:`): el desalojo es por timestamp,
  no por antigüedad de escritura (un reloj que retrocede puede desalojar el
  evento recién escrito); si el cap supera la página, la convergencia es por
  writes sucesivos. Upgrade: contador amortizado por sesión + orden de
  inserción.
- **Sin TTL en el slice:** expirar historia sin decisión de producto sería
  borrar el dato que el log existe para guardar; cuando un host lo pida, se
  agrega con `ttl_ms` (el GC existente lo purga).
- **Metadata-only:** sin `vector`, sin `sparse_vector` → 0 coste HNSW/text y el
  log no aparece en búsquedas semánticas.
- **Presupuesto:** 1 evento por write L1 persistido, acotado por cap:
  `sesiones × 100 × ~500 B`. Cualquier emisor nuevo (recall, dream, skill) debe
  traer su línea de presupuesto y default off si es alto volumen.
- **Best-effort:** el write del log nunca falla la operación de memoria
  (Principio 4); el store acotado garantiza que tampoco crece sin límite.

## 6. GDPR

- **Minimización:** el payload no contiene contenido personal, solo refs, ids
  seudónimos, actor, ts, result y evidencia no sensible.
- **Erasure (Art. 17):** un evento que cita un id borrado no puede sobrevivir al
  borrado de ese dato. `forget` (cascade) incluye el namespace de eventos:
  - matching por la parte `key` de cada ref `ns:key` contra los ids efímeros del
    receipt (`primary_keys ∪ cascaded_ids`);
  - `Soft`: **no** purga (el registro sigue existiendo como tombstone
    invalidado);
  - `Hard`: borra los eventos que matchean;
  - `Certified`: suma sus claves al **único** rewrite de bytes (FIND-826 D3) y
    emite certificado por par, igual que el resto de la cascada;
  - cada evento purgado queda en `details` del receipt con `layer = "EVLOG"`
    (trazabilidad).
- **Export:** los eventos son registros normales del namespace, así que
  cualquier export por namespace los incluye; el export por sesión de MEMG-15
  debe confirmarlo cuando aterrice (no verificado en este árbol).
- **Retención:** el cap es también el techo de exposición.
- **El recibo de erasure es la evidencia legal** (ErasureReceipt / receipt de
  cascada), no el event log: el log purgado no puede ser prueba de lo borrado.
- **Audit:** la operación de borrado queda en el audit trail del core (Art. 12),
  que no guarda contenido.

## 7. Decisión de implementación (slice mínimo)

**Implementado en este slice** (`vanta-memory/src/core/memory_event_log/`):

1. Envelope tipado con rechazo en parse (`MemoryEventType`, `EventActor`,
   `EventResult`).
2. `event_id` content-addressed + `to_line`/`from_line` (round-trip estable).
3. Store: namespace, key, cap, `query_session` (orden + filtro por tipo),
   `record_best_effort`.
4. Emisor único: `MemoryCaptured` en `log_and_mark` (write individual y batch).
5. Purga GDPR en `forget` (`Hard`/`Certified`) con detalle `EVLOG`.

**Diferido, con trigger:**

| Diferido | Trigger para implementarlo |
|---|---|
| Emisores `Derived`/`Superseded`/`Validated`/`Quarantined`/`Promoted` | MEMG-03 (query de linaje con scope) o el lifecycle que los produzca |
| Tool MCP / transporte de eventos | FIND-303 o un consumidor que los pida por MCP |
| Query por `event_id`/`causal_parent` (índice secundario) | primer caso de replay/debug que lo necesite |
| TTL configurable y métrica de tamaño | host con presupuesto propio o evidencia de cap insuficiente |
| Purga GDPR del genlog (MEM-41) y de `dream/`/`reflection/` (hoy no participan del cascade forget) | cuando se toque genlog o un host los exponga con datos personales (hallazgo M2 del review de MEMG-26) |
| Alinear `docs/api/memory-events.md` con esta frontera | cuando el spec deje de ser `proposed` (fuera de zona en esta tarea) |

## 8. Delta pendiente contra `docs/api/memory-events.md`

El spec previo sigue siendo el contrato del envelope; esta frontera agrega o
precisa:

1. Vocabulario: el log de memoria solo lleva `Memory*`; los `Task*`/`Decision*`/
   `ArtifactChanged`/`SourceObserved` son de host (no de este crate).
2. `event_id`: pasa de "host-generated" a content-addressed (reproducible).
3. Retención: se agrega cap por sesión, metadata-only, sin TTL en el slice.
4. GDPR: se agrega la purga en la erasure cascade y la regla de `Soft`.
5. Actor: se fija el default `system` para Embedded y el rechazo de kinds.

## 9. Evidencia

```bash
rg -c "MemoryCaptured|event_id" src vanta-memory        # 0 (premisa H-02)
(Get-ChildItem vanta-memory/src/core -Directory).Count  # 15 (16 al cerrar: memory_event_log)
rg -n "MAX_ENTRIES_PER_SESSION" vanta-memory/src/core/memory_generation_log/store.rs  # cap 100
rg -n "pub struct AuditEvent" src/audit.rs               # :29 (op/namespace/key/outcome/request_id/Merkle)
rg -n "fn ensure_lineage_edge" vanta-memory/src/core/ontology/mod.rs  # :274
cargo nextest run --profile audit -p vanta-memory --test generation_log --build-jobs 2
cargo nextest run --profile audit -p vanta-memory --test semantic_event_log --build-jobs 2
```

## 10. Referencias

- [docs/api/memory-events.md](../../api/memory-events.md) — envelope del spec previo (`proposed`).
- [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) — placement: política → `vanta-memory`.
- [MEMG-26 task file](../tasks/complete/MEMG-26.md).
- `vanta-memory/src/core/memory_generation_log/` (MEM-41) · `src/audit.rs` · `vanta-memory/src/core/ontology/mod.rs` · `docs/dev/tasks/complete/FIND-303.md`
