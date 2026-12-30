---
title: "MGR-08 — Consolidación automática y grafo de reemplazo: el dream consolida L1, no L2→L3"
kind: research
status: active
description: "La premisa «consolidación L2→L3» no describe el código: L2 son escenas y L3 persona (stages separados del worker) y el dream consolida L1 en un namespace revisable que se promueve con quality gate. El grafo de reemplazo tiene un plano canónico (payload superseded_by) y uno derivado (aristas) que la promoción no escribe. Decisiones, slice y Cierre MGR."
tags: [vantadb, memory, dream, consolidation, supersession, l1-l2-l3]
---

# MGR-08 — Consolidación automática y grafo de reemplazo

> **Origen:** fila `MGR-08` de [`docs/dev/Backlog.md`](../Backlog.md) («Consolidación
> automática L2→L3 + grafo de reemplazo (C4)»), ejecutada en el plan
> [2026-12-21-batch-02-media-y-harness](../plans/archive/2026-12-21-batch-02-media-y-harness.md)
> Task 17. Prerequisitos: `MGR-01` ✅ (placement de gobernanza,
> [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md): persistencia/contrato →
> core, política/ciclo de vida → `vanta-memory`, transporte → MCP/server) y `MGR-14` ✅
> ([resumen terminal y promoción fuera del engine](./mgr-14-summary-versioning.md)).
>
> **Premisa de la fila (Paso 0, re-medida acá):** «no existe `consolidate(ns)` público y el
> dream opera L1, no L2→L3». **Confirmada.**

## Lo medido (2026-12-23, HEAD)

Líneas al HEAD de esta tarea (después del slice; los símbolos son estables, las líneas derivan).

| Hecho | Comando / referencia | Resultado |
|---|---|---|
| No existe `consolidate(ns)` público | `rg "pub fn consolidate\(" vanta-memory/src src` | `exit 1` — 0 hits |
| El dream lee L1 y escribe un namespace propio | `vanta-memory/src/core/dream/mod.rs:1-38` (`consolidate_session` :1349) + invariantes de `vanta-memory/tests/dreaming.rs:11-22` | `l1/<s>` byte-idéntico; toda escritura va a `dream/<s>/<run_id>` |
| La consolidación ya está cableada | `vanta-memory/src/services/pipeline_worker.rs:637` (`run_dream`), `:945` (`TaskKind::Dream`) | el worker la ejecuta en idle |
| La promoción es un diff con quality gate | `build_promotion` :861 · gate :949-990 · `promote_dream_run` :1144 | `ADD`/`UPDATE`/`DELETE`/`NOOP`, fail-closed en supersedes y TrustGuard |
| El apply NO es transaccional (declarado) | `dream/mod.rs:1135` («batch of idempotent upserts, not a global transaction») | crash a mitad ⇒ L1 parcial; re-correr converge
| **L2 = escenas** | `pipeline_worker.rs:664-738` (`run_l2_inner`) · `scene_namespace` (`core/scene/scene_index.rs:39-42`) | `scene/<s>`; al terminar **encola** `TaskKind::L3` (`:727-735`) |
| **L3 = persona** | `pipeline_worker.rs:745-783` (`run_l3_inner`) · `persona_namespace` (`core/persona/persona_generator.rs:112-115`) | `persona/<s>`; trigger + generación, no consolidación |
| La supersesión del core es idempotente y lockeada | `src/sdk/api/memory.rs:3466-3583` (`supersede`) | guard `already superseded` + `supersede_lock`; escribe campo, `invalid_at_ms` y aristas
| Aristas de reemplazo (MEMG-03) | `src/sdk/api/graph.rs:21-27` (`LABEL_SUPERSEDED_BY`, `LABEL_SUPERSEDES_EDGE`) · `memory.rs:1878-1889,3281-3292,3563-3575` | solo las crean `supersede` y los puts de registro completo |
| Filtro de recall por dos planos | `src/sdk/api/namespaces.rs:203-217` (`exclude_superseded`) · `vanta-memory/src/core/record/l1_reader.rs:81-103,131-139` (`is_active_record`) | el motor filtra nodo/ventana; el reader filtra el payload
| La promoción del dream escribe solo el payload | `l1_writer.rs:799-818` (`record_input` no lleva supersesión) · test pin nuevo `dream_promotion_writes_supersession_into_the_payload_not_the_engine_graph` | campo del nodo y aristas intactos
| El gate TEC-18 promediaba `priority/100`, no confianza | `mean_priority_score` :1320, `auto_promotion_eligible` :1334, uso :1494-1499 | renombrado y testeado en este slice |

## La escalera real (y por qué «L2→L3» está mal enunciado)

La memoria cognitiva del repo tiene estos escalones, cada uno con dueño y artefacto:

| # | Escalón | Dueño | Lee | Escribe | ¿Muta la fuente? |
|---|---|---|---|---|---|
| 0 | Turnos L0 | `vanta-memory/core/conversation` | chat | `l0/<s>` | — (crudo) |
| 1 | Registros L1 | `vanta-memory/core/record` | L0 | `l1/<s>` | sí (es el store) |
| 2 | **Consolidación (dream)** | `vanta-memory/core/dream` | `l1/<s>` | `dream/<s>/<run_id>` | **NO** (invariante 1 del módulo) |
| 3 | **Promoción** | `vanta-memory/core/dream` | run + `l1/<s>` | `l1/<s>` | sí, revisada (gate)
| 4 | L2 escenas | `vanta-memory/core/scene` | L1 activos | `scene/<s>` | stage aparte |
| 5 | L3 persona | `vanta-memory/core/persona` | escenas + trigger | `persona/<s>` | stage aparte |
| 6 | Context assembly | `vanta-memory/context_engine` | historial + recall | `context/<s>/__assembled` | stage aparte |

La fila del Backlog pedía «consolidación automática L2→L3». Lo medido dice:

- **No existe tal consolidación**: L2 y L3 no se consolidan entre sí; el worker extrae
  escenas (L2) y, al terminar, **encola** la tarea L3 (`pipeline_worker.rs:727-735`). El
  encadenamiento es un enqueue, no un pas de consolidación.
- **La consolidación que sí existe es L1→L1′** (vista del dream) con promoción revisada
  L1′→L1. Es la que tiene dedup, contradicciones, normalización, gate de calidad y
  cuarentena de derivados.
- **«Automática» ya existe en dos formas**: (a) el dream idle del worker consolida solo
  pero **no** promueve (`DreamConfig::default`: `auto_promote_safe = false`,
  `pipeline_worker.rs:640,654`); (b) la tool MCP `memory_dream` corre con idle 0 y
  `auto_promote_safe(true)` (`vantadb-mcp/src/handlers/tools.rs:4211-4222`) y por lo tanto
  consolida, promueve y dispara la cascada de skills en una llamada. La tool `dream_promote`
  mantiene `dry_run: true` por default (`vantadb-mcp/src/dreams.rs:255-276`).

**Redefinición adoptada:** «consolidación L2→L3» se re-enuncia como **«consolidación L1
del dream + promoción con puerta de calidad + grafo de reemplazo consistente»**. No se
construye un `consolidate(ns)` nuevo: sería una segunda fuente sobre piezas que ya existen.

## El grafo de reemplazo: dos planos, no uno

La supersesión (SCD-2 / ADR-028 / ADR-046 §D3) vive en **dos planos** con dueños distintos:

| Plano | Qué es | Dónde | Quién lo escribe | Quién lo lee |
|---|---|---|---|---|
| **Payload** (canónico) | `MemoryRecord.superseded_by` dentro del JSON de L1 | payload del registro en `l1/<s>` | `mark_contradiction` (MEM-60), promoción del dream, `supersede` (vía re-put) | `is_active_record` (`l1_reader.rs:131-139`); recall `read_active_*` |
| **Motor/grafo** (derivado) | campo `superseded_by`/`superseded_at_ms`/`invalid_at_ms` del nodo + aristas `superseded_by` / `supersedes_edge` | nodo y grafo del core | `supersede` (`memory.rs:3466-3583`) y puts de registro completo (`:1878-1889`, `:3281-3292`) | `exclude_superseded` (`namespaces.rs:203-217`); queries de grafo |

El recall correcto consulta **ambos** (`vanta-memory/src/core/record/l1_reader.rs:81-103`).
El gap medido: la promoción del dream escribe por `MemoryInput`, que no lleva campo de
supersesión (`l1_writer.rs:799-818`), así que actualiza el plano canónico y deja el
derivado sin tocar. Consecuencia: `is_active_record` excluye correctamente lo promovido,
pero la navegabilidad del grafo (aristas de reemplazo) no refleja esas supersesiones hasta
que algo las reconstruya. Cerrarlo requiere API del core (ver §Cierre MGR, Gate D).

Simetría medida: la promoción **sí** crea aristas de linaje `derived_from`
(`l1_writer.rs:906-928` vía `ensure_lineage_edge`), pero **no** de reemplazo. La asimetría
es de diseño del `MemoryInput`, no del dream.

## Decisiones (spec)

| # | Decisión | Alternativa descartada | Por qué (evidencia) |
|---|---|---|---|
| 1 | No se construye `consolidate(ns)` público | wrapper nuevo sobre `consolidate_session` | las piezas existen y están cableadas (`pipeline_worker.rs:637,945`; `vantadb-mcp/src/dreams.rs:225-289`); `rg "pub fn consolidate\("` → exit 1; un `pub fn` nuevo dispararía Gate D |
| 2 | «L2→L3» se re-define como la escalera real de la tabla de arriba | mover el dream a L2→L3 | L2/L3 son stages separados (`pipeline_worker.rs:664-783`); el dream es L1 por invariante (`dream/mod.rs:1-38`) |
| 3 | El grafo de reemplazo tiene dos planos; el canónico es el payload | asumir que la promoción crea las aristas | `record_input` no lleva supersesión al nodo; la supersesión L1 vive en el payload (`l1_reader.rs:85-90`) |
| 4 | El gap del plano derivado NO se arregla en esta tarea | forzar la arista desde el dream sin el campo del nodo | `reconcile_lineage_edges` (`memory.rs:390-448`) borra aristas que el campo no declare: la arista quedaría desincronizada en el siguiente put |
| 5 | `avg_confidence` se renombra a `mean_priority_score` (score de prioridad, no confianza) | usar la confianza del motor en el gate TEC-18 | la fórmula promediaba `priority/100` y la confianza del motor ni entra al `DreamRun`; cambiarla sin medir viola Regla 9 |
| 6 | El `apply` no transaccional se declara y se queda idempotente | envolver la promoción en una transacción | el único dueño de transacciones es el core (ACID Phase 0); el re-run converge y cada fallo deja el registro previo intacto (FIND-658) |

## Slice implementado

Archivo de código: `vanta-memory/src/core/dream/mod.rs` (helpers privados, sin cambio de
comportamiento) + `vanta-memory/tests/dreaming.rs` (pins).

- `AUTO_PROMOTION_PRIORITY_BAR` (:1310), `mean_priority_score` (:1320),
  `auto_promotion_eligible` (:1334): el gate TEC-18 con nombre honesto y contrato
  documentado (score de prioridad, umbral inclusivo, vista vacía = 1.0 por decisión).
- TEC-18 (:1494-1499) re-cableado con la misma fórmula y el mismo orden de cortocircuito.

Tests:

| Test | Qué prueba |
|---|---|
| `mean_priority_score_averages_priority_and_ignores_metadata_confidence` | promedia `priority/100`; `metadata.confidence_score` no se lee |
| `mean_priority_score_of_an_empty_view_is_one` | la vista vacía no queda bajo el umbral; el guard es `inputs_scanned > 0` |
| `auto_promotion_requires_inputs_no_contradictions_and_the_priority_bar` | 0.85 inclusive, 0.84 no, contradicción no, run vacío no |
| `dream_promotion_writes_supersession_into_the_payload_not_the_engine_graph` (integración) | pin del gap de dos planos: payload con puntero, nodo sin campo ni ventana |
| `dream_consolidation_writes_no_l2_scene_or_l3_persona_namespaces` (integración) | pin de la redefinición: el dream nunca escribe `scene/` ni `persona/` |

Verificación:

```
cargo nextest run --profile audit -p vanta-memory --test dreaming              → 20/20 passed
cargo nextest run --profile audit -p vantadb-mcp --test dream_tests             → 12/12 passed
cargo nextest run --profile audit -p vanta-memory --lib                         → 506/506 passed
cargo clippy -p vanta-memory --all-targets -- -D warnings                       → 0
cargo fmt --check                                                              → limpio
```

## Invariantes de dominio

1. `consolidate_session` nunca muta `l1/<session>`: toda escritura va a
   `dream/<session>/<run_id>`.
2. La promoción es idempotente (re-promote → todo `NOOP`), con quality gate fail-closed,
   `DELETE` acotado a `input_ids` y cuarentenados nunca borrados.
3. El payload es el plano canónico de la supersesión; el campo del nodo y las aristas son
   derivados y nunca se afirman desde el payload solo.
4. El dream no escribe `scene/` ni `persona/`: L2/L3 tienen su propio stage.
5. Sin `pub fn`/tipo público nuevo: Gate D no dispara en este slice.

## Límites y deriva no cubierta

- **Dos planos del grafo:** la promoción del dream no actualiza el plano derivado (§Cierre
  MGR Q1). Hasta entonces, la navegabilidad por arista de una supersesión promovida es
  incompleta, aunque el recall por payload es correcto.
- **`apply` no transaccional:** un crash a mitad deja L1 parcialmente promovido; re-correr
  converge porque cada op es un upsert idempotente. La recuperación es un re-run, no un
  rollback automático.
- **`mean_priority_score` no es confianza calibrada:** es una media de pesos declarados por
  el host. El gate 0.85 hereda esa semántica (no se midió contra `confidence` del motor).
- **Calidad de L2/L3 (escenas/persona) no se evalúa acá**: este documento solo fija la
  frontera entre stages.
- **Métrica de fidelidad de resúmenes** sigue en el dominio de MGR-14/FIND futuro.

## Cierre MGR

### Preguntas al owner (Gate D potencial)

1. **¿Se cierra el plano derivado del grafo?** Opciones:
   (A) agregar `superseded_by` a `MemoryInput` del core y que el put path asegure las
   aristas (un solo camino, pero cambia el wire/contrato del SDK);
   (B) exponer un helper del core `ensure_replacement_edge(ns, old, new)` que `vanta-memory`
   llame best-effort después de promover (superficie mínima, sin wire nuevo, pero dos
   escrituras);
   (C) un sweep/backfill periódico que reconstruya aristas desde el payload (no toca el
   camino de escritura, pero la ventana de inconsistencia queda);
   (D) dejarlo documentado y no hacer nada.
   *Recomendado: B* (mínimo costo con el dueño correcto del dato), o C si se prefiere
   no ampliar la API del core. Cualquier opción A/B/C necesita ADR y tests del core.
2. **¿El gate TEC-18 debe usar la confianza del motor en vez de la prioridad?**
   *Recomendado: medir primero* (bench `canonical_p99` no aplica; hace falta una tabla
   de casos con runs reales) y recién después cambiar la fórmula. Hoy queda documentado
   como proxy de prioridad.
3. **¿La promoción necesita journaling/2PC ahora?** *Recomendado: no* — el re-run
   converge y es el modelo documentado; 2PC es de ACID Phase 0 (core).
4. **¿`memory_dream` (auto_promote_safe + idle 0) sigue siendo la vía automática sin
   review?** *Recomendado: sí, explícita*, con `dream_promote` en dry-run por default;
   si querés review obligatorio, se apaga `auto_promote_safe` en esa tool.
5. **¿MGR-15 hereda `DreamRun` como único input de minería de patrones?** *Recomendado:
   sí*, junto con `contradicted_ids`/`merged_ids` (ya persistidos).

### Plan de implementación

| # | Tarea | Qué haría | Criterio de éxito | Depende de |
|---|---|---|---|---|
| 1 | Respuestas §Cierre MGR | Resolver Q1-Q5 | §Cierre sin preguntas abiertas | — |
| 2 | (si GO Q1) API del core | `MemoryInput` o helper de arista + tests en `src/sdk` | `cargo nextest run --profile audit -p vantadb --lib` verde | 1 |
| 3 | (si GO Q1) dream | Llamar el camino elegido tras `promote_dream_run` + test de arista | contrato MGR-08 + test nuevo verde | 2 |
| 4 | (si GO Q2) gate TEC-18 | Medir prioridad vs confianza y recién entonces cambiar | tabla de medición + decisión | 1 |
| 5 | Handoff MGR-15 | Pasar `DreamRun` como input de minería | MGR-15 arranca sin preguntar | 3 |

## Handoff

**MGR-15** (minería de patrones y post-mortems, depende de MGR-07 y MGR-08) hereda: la
escalera de stages de este doc, la distinción prioridad-vs-confianza del gate, y el
`DreamRun` (`consolidated`, `merged_ids`, `contradicted_ids`) como input de minería. No
hereda trabajo de L2/L3: esos stages son del worker, no del dream.

## Fuentes

Internas (leídas en HEAD, 2026-12-23): `vanta-memory/src/core/dream/mod.rs` ·
`vanta-memory/tests/dreaming.rs` · `vanta-memory/src/services/pipeline_worker.rs` ·
`vanta-memory/src/core/record/{l1_writer,l1_reader}.rs` ·
`src/sdk/api/{memory,graph,namespaces}.rs` · `vantadb-mcp/src/{dreams.rs,handlers/tools.rs}` ·
`vantadb-mcp/tests/dream_tests.rs` ·
[ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) ·
[mgr-14-summary-versioning](./mgr-14-summary-versioning.md) ·
[MGR-09-retention-policy](./MGR-09-retention-policy.md) · task file `docs/dev/tasks/MGR-08.md`
(archivado a `complete/` al cerrar).

Comandos: `rg "pub fn consolidate\(" vanta-memory/src src` → exit 1 (sin cambio al cerrar) ·
`rg -c "" vanta-memory/src/core/dream/mod.rs` → 2276 al kickoff (2380 al cerrar: +104 del
slice propio) · `cargo nextest run --profile audit -p vanta-memory --test dreaming` → 20/20 ·
`cargo nextest run --profile audit -p vantadb-mcp --test dream_tests` → 12/12.
