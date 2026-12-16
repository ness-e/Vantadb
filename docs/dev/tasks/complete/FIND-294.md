---
title: El spill ahora captura lo que descartan aggressive y emergency
kind: task
description: "El sink de spill solo recibía los reemplazos del cascade mild; los mensajes borrados por la pasada aggressive y los truncados/descartados por emergency se perdían sin copia. Ambos pasos reportan el payload antes de perderlo, sin re-reportar los stubs ya capturados."
id: FIND-294
status: completed
plan: docs/dev/plans/2026-12-04-correcciones-lote.md
---

# FIND-294 — spill v1: captura completa en las tres pasadas

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** captura desactivada (`units[..0]` / truncación sin spill) → **2 tests fallan** (`message dropped by the aggressive pass was not spilled: "m10 yyyy"` · `message lost by the emergency pass was not spilled`); captura activa → **23/23** en `-E 'test(spill) or test(emergency) or test(compaction) or test(aggressive)'` y **787/787** en la suite `-p vanta-memory`
- **Contrato:** `cargo nextest run --profile audit -p vanta-memory -E 'test(spill) or test(emergency) or test(compaction) or test(aggressive)' --build-jobs 4` → **23/23** ✅ · el filtro corto `-E 'test(spill) or test(emergency)'` da **17/17**
- **Origen:** Backlog `FIND-294` (MEMG-06, Task 51 · §Spec #8, 2026-10-05)
- **SDP:** base-only (Rust core/memory) + `systematic-debugging`, `test-driven-development`, `incremental-implementation`

## Premisa verificada contra HEAD

| Pasada | Antes | Después |
|---|---|---|
| mild (`stub_message`) | reporta cada reemplazo al sink antes del stub | igual (sin cambios) |
| aggressive (`aggressive_one_shot`) | descartaba `units[..cut_unit]` sin avisar: contenido perdido si el host no tiene otra copia | reporta cada mensaje descartado **intacto**; los stubs ya fueron reportados por mild |
| emergency (`emergency_truncate`) | descartaba unidades líderes y truncaba el mayor a `MAX_CONTENT_CHARS` sin avisar | reporta ambos: el payload completo va al sink antes del borrado/truncado |

La fila citaba `:407-461` para `aggressive_one_shot`; el cuerpo real vive en
`:510-577` (el fix lo deja en `:510-586`). El defecto era real en los dos pasos.

## Spec

| Decisión | Valor | Justificación |
|---|---|---|
| ¿Dónde capturar? | dentro de cada pasada, antes de perder el dato | Unificar a nivel de `assemble_inner` exigía diffear vectores y distinguir stubs de intactos: más código y más frágil |
| Distinguir stubs | `is_compaction_stub()` (formato exacto `[compacted N chars]`) | Evita guardar el placeholder como si fuera contenido; mild ya guardó el original bajo esa key |
| Firma pública | `emergency_truncate` **intacta**; nueva `emergency_truncate_with_spill` | No rompe API pública ni golden; el camino sin sink es byte-idéntico |
| Genéricos `<S: SpillSink + ?Sized>` en las helpers privadas | sí | Permite reusar un único `Option<&mut S>` en tres pasadas; `as_sink` es el reborrow explícito (`match`) que clippy acepta (con `S` genérico, `as_deref_mut()` es la identidad y clippy lo marca `needless_option_as_deref`; `.as_mut().map(..)` lo marca `option_as_ref_deref`) |
| Sink ausente | cero cambio de comportamiento | Todo el wiring es `Option`; `assemble`/`assemble_with_recall(spill=None)` no cambian |

## Impacto mapeado (Regla 0)

- **Leídos completos:** `context_engine/engine.rs` (compaction completa + tests),
  `context_engine/token_estimator.rs` (`truncate_content`, `emergency_truncate` + tests),
  `context_engine/spill.rs` (contrato `SpillSink::spill` y dedup por key),
  `context_engine/compressor.rs` (`score_message`, `AggressiveBoundary`).
- **Referencias entrantes:** `assemble_inner` (1 caller: `assemble`), `assemble_with_recall`
  (público, firma intacta), `emergency_truncate` (5 callers: engine + `mod.rs` re-export +
  tests) — todos siguen compilando sin cambios.
- **Veredicto:** blast radius = `engine.rs` + `token_estimator.rs`. Sin cambios de
  formato on-disk, sin API nueva pública, sin migración.

## Steps

- [x] DISCOVERY: trazar las 3 pasadas y el contrato `SpillSink::spill`
- [x] RED: 2 tests nuevos fallan con la captura desactivada (probado por ejecución, no por razonamiento)
- [x] GREEN: captura en `aggressive_one_shot` + `emergency_truncate_with_spill`; `as_sink` para reusar el sink; `is_compaction_stub` para no duplicar
- [x] VERIFY: 23/23 del contrato (4 términos) · 787/787 suite · clippy 0 · fmt OK
- [x] Review P2-01 (`vanta-review`, contexto fresco)
- [x] Cierre: task file (sin commit: H-03)

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (contexto fresco, P2-01).
- **Enfoque:** ¿la captura ocurre siempre *antes* de la pérdida y exactamente una
  vez por payload? ¿el contrato público del sink sigue diciendo la verdad?
  ¿el test discrimina o es tautológico?
- **Cómo se probó:** `-E 'test(spill) or test(emergency) or test(compaction) or test(aggressive)'`
  → **23/23** (re-ejecutado por el revisor); clippy `--all-targets -D warnings` 0;
  `cargo fmt -- --check` OK; premisa re-verificada contra `git show HEAD:` (sin
  parámetro de sink en ambos pases) — el defecto era real.
- **Veredicto:** ✅ **APPROVE** de la lógica: el reporte es pre-mutación en las
  tres pasadas, los sets son disjuntos (aggressive borra, emergency recibe sólo
  supervivientes, los stubs ya reportados se saltan) y `emergency_truncate`
  queda byte-idéntica sin sink.
- **Ronda 1 — 🔴 changes-required:**
  1. *(crítico)* el cambio dejó un intra-doc link roto (`[`emergency_truncate`]`
     en `assemble`) — el gate de rustdoc es bloqueante → reescrito;
  2. el contrato público de `SpillSink` describía sólo el caso «reemplazado» →
     reescrito con los tres casos (reemplazado / borrado / truncado) en
     `engine.rs`, `spill.rs` y `docs/api/VANTA_MEMORY.md`;
  3. la justificación de `as_sink` afirmaba un límite del lenguaje inexistente →
     corregida a la razón real (clippy rechaza las otras dos formas);
  4. §Review era un puntero → poblada aquí. `emergency_truncate_with_spill` pasa
     a `pub(crate)` (no es superficie pública).
- **Lows aplicados:** el test aggressive ahora asserta que el sink **nunca**
  recibe un `[compacted N chars]`; el mensaje de fallo ya no indexa bytes.
- **Ronda 2 — 🔴 changes-required:** el caso «truncado» del contrato describía lo
  contrario del código (el engine reporta *antes* de mutar, así que
  `message.content` sigue siendo el original) → corregido en `engine.rs` y
  `spill.rs`; y esta línea estaba pre-escrita → reemplazada por el resultado real.
- **Ronda 3 — ✅ APPROVE** (medición 17/17 reproducida por el revisor; los tres
  enunciados del contrato verificados contra el orden de llamada de
  `token_estimator.rs:192-201`).
- **No verificado por el revisor:** mitad RED de la `Medición` (no re-ejecutada
  sin editar el código bajo review; validada por construcción); suite completa
  787/787 y `fmt` (auto-reporte); el rustdoc del workspace sigue rojo por un
  `[`MemoryRecord`]` de `core/query.rs` ajeno a este cambio.

## Deuda / fuera de alcance

- `# ponytail` heredado: si el prefijo protegido por sí solo excede el budget, el
  resultado vuelve por encima del budget (garantía del cursor > budget). No se toca.
- Un mensaje cuyo contenido literal sea `[compacted 42 chars]` se trataría como stub y
  no se re-reportaría: lo único que se pierde es ese texto de ~20 chars, que el
  propio mensaje ya no aporta como payload.
