---
title: "MGR-14 — Versionado de resúmenes del context engine: el resumen es terminal en el engine y se promueve fuera"
kind: research
status: active
description: "El resumen de compactación no tenía versión ni era terminal: re-resumirlo degradaba la longitud original (900→21 chars) y doble-contaba pérdida ya reportada al spill. Spec: qué se versiona (generación del resumen, legacy = v1), cuándo se promueve (fuera del engine: dream + quality gate + MemoryRecord.version) y cómo se descarta (con el mensaje o por retención del spill). Slice con tests."
tags: [vantadb, memory, context-engine, summary-versioning, compaction]
---

# MGR-14 — Versionado de resúmenes del context engine

> **Origen:** fila `MGR-14` de `docs/dev/Backlog.md` («Política de resúmenes y
> consolidación semántica (D3)»), ejecutada en el plan
> [`2026-12-21-batch-02-media-y-harness.md`](../plans/archive/2026-12-21-batch-02-media-y-harness.md)
> Task 13. Prerequisito MGR-01 ✅ (placement de gobernanza,
> [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md)).

## Lo medido (2026-12-22, HEAD)

| Hecho | Comando | Resultado |
|---|---|---|
| No existe ningún campo de versión de resúmenes | `rg -n "summary.*version\|version.*summary" vanta-memory/src` | `exit 1` — 0 hits |
| El único guard es de longitud, no de fidelidad | `engine.rs:410-424` (`stub_message`): revierte si `stub.chars().count() >= original_chars` | mide cuántos chars pierde, no si el resumen los representa |
| Un resumen **se re-resume** (deriva acumulativa) | test RED `mild_cascade_never_restubs_existing_summaries`: `[compacted 900 chars]` → `[compacted 21 chars]` | la longitud original registrada se pierde |
| `stub_message` sobre un stub existente no revierte | test RED `summary_is_terminal_never_restubbed`: `stub_message("[compacted 300 chars]")` → `Some(...)` | el stub nuevo (`[compacted 20 chars]`, 19) es más corto que el original (20) → el guard no lo frena |
| Un solo parser del stub | `engine.rs:453` `summary_version` (nuevo; antes el inline de `is_compaction_stub`) | fuente única para spill y descarte |
| El quality gate de promoción existe fuera del engine | `dream/mod.rs:949-990` (supersedes deben resolver; TrustGuard L3) | la promoción L1 ya es fail-closed |
| L1 es inmutable desde el dream | `dream/mod.rs:15-18` + `vanta-memory/tests/dreaming.rs:11-22` | la consolidación escribe en `dream/<s>/<run>` y promueve por API explícita |
| El registro L1 ya está versionado | `vanta-memory/src/core/abstractions/types.rs:104-106` (`version: u32`, monotónica desde 1) | la promoción de una memoria consolidada ya tiene versión |

> El detalle del primer stub: `[compacted 300 chars]` mide 20 chars; el stub
> que lo reemplaza, `[compacted 20 chars]`, mide 19 — más corto, así que el
> guard de longitud **no** lo frena. El número 300 (el payload real) se
> pierde y el reporte cuenta 20 chars como pérdida nueva aunque el payload ya
> se había reportado al spill.

## Modelo de versionado (spec)

### Qué se versiona

| Artefacto | Versión | Dueño | Dónde vive |
|---|---|---|---|
| Resumen de compactación de UN mensaje (stub) | `vN` en el propio texto: `[compacted vN M chars]` (`M` = chars del original al momento de resumir) | `vanta-memory/src/context_engine/` | contenido del `ChatMessage`, persistido en `context/<session>/__assembled` y en los reportes append-only (`report_store.rs`) |
| Memoria consolidada L1 | `MemoryRecord.version: u32` (monotónica) | `vanta-memory/src/core/dream/` + `record/` | registro L1 |

La versión **no** es un contador de recompresiones: nombra la *generación del
resumen*. `v1` = resumen escrito por la cascada mild a partir del contenido
original. El formato legacy sin tag (`[compacted M chars]`, ya persistido) se
interpreta como `v1` — compatibilidad hacia atrás obligatoria porque
`__assembled` guarda el texto tal cual.

### Reglas

1. **Terminalidad:** un contenido que ya es resumen no se vuelve a resumir
   in-place. `stub_message` (engine.rs:410) devuelve `None` y la cascada mild
   busca otra unidad. La versión se *usa* acá: es el gate de recompresión.
2. **No auto-promoción:** el engine nunca incrementa la versión. Solo puede
   escribir `v1` (`COMPACTION_STUB_VERSION`, engine.rs:444).
3. **Longitud registrada inmutable:** una vez escrito `M`, ningún pase lo
   reescribe.
4. **Spill intacto:** un stub (cualquier versión) nunca llega al `SpillSink`
   como payload (`is_compaction_stub`, engine.rs:477; consumido por
   `engine.rs` y `token_estimator.rs`).

### Cuándo se promueve

Fuera del engine, en el ciclo L0→L3 (el engine es store-free por diseño,
`engine.rs:16-20`):

1. La cascada compacta y reporta el original al spill (`spill/<session>`,
   `spill.rs:84-114`, dedup first-wins por id).
2. El dream consolida (`consolidate_session`) leyendo L1 y escribiendo
   `dream/<session>/<run_id>` sin mutar L1 (`dream/mod.rs:15-31`).
3. `plan_promotion` (dry-run) + quality gate: todo `superseded_by` debe
   resolver en la vista post-apply y las personas L3 necesitan ≥2 episodios
   corroborantes o procedencia verificada (`dream/mod.rs:949-990`).
4. `promote_dream_run` aplica el plan a L1; la memoria resultante lleva su
   `MemoryRecord.version` monotónica. **Esa** es la promoción versionada; el
   stub del contexto no cambia.

Si un host regenera el resumen desde el original spilleado (mejor resumen),
la única vía correcta es escribir una **nueva generación** (`v2`) en el
mensaje y actualizar el registro L1 asociado por su API de versión. El engine
no lo hace solo; queda como extensión declarada (ver §Preguntas abiertas).

### Cómo se descarta

| Camino | Qué pasa | Código |
|---|---|---|
| Aggressive / emergency delete | el mensaje (y su resumen) sale del historial; el original sigue en spill | `engine.rs:567-645`, `token_estimator.rs:131-243` |
| GC del spill | el payload se borra por retención (`MIN_RETENTION_DAYS` mínimo), nunca por debajo, entradas sin fecha nunca | `spill.rs:188-222` |
| Linaje L1 | la memoria consolidada se marca `superseded_by` (SCD-2) y el decay por tipo la prioriza (Ebbinghaus) | `dream/mod.rs:949-967`, `record/lifecycle.rs` |

No hay borrado "solo del resumen" que deje el stub huérfano: el resumen muere
con el mensaje o con el payload del spill.

## Decisiones

| # | Decisión | Alternativa descartada | Por qué (evidencia) |
|---|---|---|---|
| 1 | Versión en el texto del stub | campo en `ChatMessage` / `CompactionReport` | el stub es lo único que cruza corridas (`__assembled` persiste `messages`); `ChatMessage` no tiene campo de versión (`types.rs:24-32`) y el reporte es un evento por pase, no estado por mensaje |
| 2 | `v1` = resumen del original | contador que sube al recomprimir | `stub_message` no resume contenido: lo sustituye por un puntero + longitud; el payload vive en spill |
| 3 | Promoción fuera del engine | regenerar el stub in-place desde spill | el engine no accede al store (`engine.rs:16-20`); el dream ya tiene el quality gate y L1 inmutable |
| 4 | Descarte con el mensaje o por retención del spill | TTL propio del resumen | `reclaim_as_of` ya es el único GC (`spill.rs:184-222`); duplicarlo crearía dos fuentes de borrado |
| 5 | Resumen terminal | re-resumir (comportamiento previo) | medido: pierde `M` y doble-cuenta pérdida (`DiscardedUnit.chars_lost`) |

## Slice implementado

Archivos: `vanta-memory/src/context_engine/engine.rs` (único archivo de código).

- `summary_version(content) -> Option<u32>` (engine.rs:453): `vN` explícito, legacy = v1, no-stub = `None`.
- `is_compaction_stub` delega en ella (engine.rs:477) — mismo contrato para spill/descarte, ahora version-aware.
- `stub_message` (engine.rs:410): rechaza resumir un resumen y escribe `[compacted v1 M chars]`.

Tests (dentro de `engine.rs`, módulo `tests`):

| Test | Qué prueba |
|---|---|
| `summary_is_terminal_never_restubbed` | RED→GREEN: un stub legacy y uno v2 no se re-resumen ni mutan |
| `mild_cascade_never_restubs_existing_summaries` | RED→GREEN: la cascada real usa la versión al recomprimir; los resúmenes sobreviven y otra unidad se stubea |
| `summary_version_parses_legacy_and_versioned_stubs` | compatibilidad: legacy → v1, vN → N, basura → None |

Verificación:

```
cargo nextest run --profile audit -p vanta-memory --lib          → 503 passed
cargo nextest run --profile audit -p vanta-memory --test context_engine --test dreaming → 27 passed
cargo clippy -p vanta-memory --all-targets -- -D warnings        → 0 warnings
cargo fmt --check                                               → limpio
```

## Invariantes de dominio

1. Un resumen nunca es más largo que el original que reemplaza (guard heredado).
2. Un resumen nunca se re-resume in-place; su longitud registrada no cambia.
3. El formato legacy sigue parseando como v1 (payloads persistidos).
4. Un stub nunca se reporta al spill como pérdida nueva.
5. El engine no incrementa versiones (sin auto-promoción) y sigue LLM-free/store-free.

## Límites y deriva no cubierta

- **El guard mide longitud, no fidelidad semántica.** Que un resumen represente el original no está medido; la versión da trazabilidad para medirlo, no la métrica. Extensión: puntaje de fidelidad por generación (embedding o recall de entidades) contra el original spilleado.
- **Deriva acumulativa multi-corrida:** cubierta solo en el caso de re-resumen in-place (ahora imposible dentro del engine). La deriva por consolidación L1→L3 queda en el dominio de MGR-08.
- **`millis_to_iso8601` duplicada** en `dream/mod.rs:505` (copia privada de `record/lifecycle`) queda fuera de esta zona; no se tocó.

## Preguntas abiertas para el owner

1. ¿La generación `v2` la escribe el dream al promover, o el host al recuperar del spill? (hoy: ninguno; el engine se queda en v1)
2. ¿Se quiere una métrica de fidelidad por generación como gate de promoción, o alcanza el quality gate de supersedes del dream?
3. ¿El formato versionado debe exponerse en la API pública (`is_compaction_stub`/`summary_version`) o queda interno como hoy?

## Handoff

**MGR-08** (consolidación automática y grafo de reemplazo, wave 3, depende de
esta tarea): hereda la política de que el resumen del contexto es terminal y
la promoción ocurre en el dream con quality gate; su alcance es L1
(consolidación) y el grafo de reemplazo, no re-resumir el stub. Cierre MGR
(DoD de la fila): esta spec + el slice con tests + review P2-01.
