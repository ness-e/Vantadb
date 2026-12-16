---
title: MGR-09 escrita — no hay horizonte de borrado por tipo, y ahora está documentado
kind: task
description: "No existía research-doc de retención por tipo (MGR-09): la ausencia de TTL por tipo en los 32 sitios que declaran el campo era un hueco, no una política. Se escribe la política por tipo y por capa con mecanismos medidos, y se pinea la mitad ejecutable sobre los paths de escritura de producción."
id: FIND-279
status: completed
plan: docs/dev/plans/2026-12-04-correcciones-lote.md
---

# FIND-279 — TTL semántico por tipo: la política es «sin TTL» y ahora está escrita

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `rg -n "ttl_ms: None" vanta-memory/src` → **32** hits (de los sitios que declaran el campo) · `rg -n "ttl_ms: Some" vanta-memory/src` → **0** · `rg -n "purge_expired" vanta-memory/src` → **0**. **Corregido por el review:** `ttl_ms: None` no significa «nunca expira» — `Config::memory_default_ttl_ms` (`src/config.rs:1104`) + `effective_ttl_ms` (`src/sdk/api/memory.rs:449-450`) + sweep del server (`src/server/bootstrap.rs:452-462`) permiten al **operador** expirar por namespace, sin tocar esta crate
- **Contrato:** `cargo nextest run --profile audit -p vanta-memory -E 'binary(retention_policy)' --build-jobs 4` → **2/2** ✅ · suite completa 787/787
- **Origen:** Backlog `FIND-279` (MEMG-12 · master-plan 0.9.0, Task 40 · 2026-10-05)
- **SDP:** base-only (Rust core/memory + docs) + `systematic-debugging`, `documentation-skill`

## Premisa verificada contra HEAD

La fila citaba `l0_recorder.rs:243`, `pipeline_worker.rs:775` y `dream/mod.rs:537`
como «los 3 sitios»: **los tres números de línea estaban obsoletos** (las
escrituras reales viven en `l0_recorder.rs:373/485/551`,
`pipeline_worker.rs:910`, `dream/mod.rs:566`). Lo que sí se sostiene es el
defecto: **no había documento de política** (`rg MGR-09 docs/` → solo Backlog,
plan y avance) y la ausencia de TTL por tipo en los 32 sitios que declaran el
campo era indistinguible de un
olvido.

## Spec

| Decisión | Valor | Justificación |
|---|---|---|
| ¿Cablear TTL por tipo? | **No** | No existe fórmula de **borrado** en ninguna spec; elegir horizontes de eliminación sobre datos de usuario es decisión de producto (pre-mortem #1: no inventar la fórmula). Las semi-vidas del decaimiento (tabla §tipo del research-doc) ya existen y **no** sirven como horizontes: priorizan, no borran |
| Qué se entrega | research-doc (por capa **y** por tipo) + comentarios de política en los 3 sitios + test de política | Convierte la ausencia en decisión escrita y verificable |
| Mecanismo real de retención | cursor L0 + `l0_consolidated/`, supersesión, heat decay (MEMG-07, `DecayPolicy`), upsert por key | Medido por capa y por tipo en el documento |
| Única ventana temporal de la crate | offload/spill (`MIN_RETENTION_DAYS = 3`), invocada por el host | Es el único contenido duplicado; ya está especificado. Fuera de la crate, el operador tiene `memory_default_ttl_ms` (WIRE-04) |
| Upgrade path | `semantic_ttl_ms(MemoryType)` + wiring en los 3 sitios + ADR si cambia el contrato de olvido | Deja el próximo paso concreto sin adelantarlo |

## Impacto mapeado (Regla 0)

- **Leídos completos:** `context_engine` no aplica; `core/conversation/l0_recorder.rs`
  (escrituras + cursores), `services/pipeline_worker.rs:880-980` (upsert `__assembled`),
  `core/dream/mod.rs:530-575` (`run.json`), `offload/reclaimer.rs:31-118`,
  `core/record/lifecycle.rs` (doc de `retention_factor`), `docs/api/VANTA_MEMORY.md`.
- **Referencias entrantes:** ninguna API cambia. Los 3 sitios reciben un comentario
  de política, sin efecto en runtime.
- **Blast radius:** 1 documento nuevo, 3 comentarios, 1 archivo de tests.

## Steps

- [x] DISCOVERY: re-medir los 3 sitios (líneas obsoletas), contar `ttl_ms`, buscar MGR-09
- [x] `docs/dev/research/MGR-09-retention-policy.md`: tabla por capa + porqué + upgrade path + invariantes
- [x] Comentarios de política en `l0_recorder.rs`, `pipeline_worker.rs`, `dream/mod.rs`
- [x] RED/GREEN-equivalente: `tests/retention_policy.rs` pinea la mitad ejecutable **sobre los paths de producción** (`L0Recorder::record_turn` y `write_dream_run`, no `MemoryInput` a mano): un TTL cableado en cualquiera de los dos rompe el test; pasa en HEAD porque la política es la actual
- [x] VERIFY: `binary(retention_policy)` 2/2 · suite 787/787 · clippy 0 · fmt OK · `check-docs`/`check-links` sin errores nuevos
- [x] Review P2-01 (`vanta-review`, contexto fresco)
- [x] Cierre: task file (sin commit: H-03)

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (contexto fresco, P2-01).
- **Enfoque:** ¿reproducen las mediciones? ¿la política documentada es la real?
  ¿los tests discriminan algo? ¿el cierre es legítimo o una excusa para no cablear?
- **Cómo se probó:** `binary(retention_policy)` → **2/2** (re-ejecutado);
  `check-docs.mjs` y `check-links.mjs` → exit 0; re-medición propia de 32/0/0.
- **Veredicto:** ✅ **APPROVE** de negarse a cablear (correcto: no hay fórmula de
  borrado y elegirla sería borrar datos de usuario a ciegas; coincide con el
  pre-mortem #1 de la fila).
- **Ronda 1 — 🔴 changes-required (5 required + opcionales):**
  1. *(el más importante)* la tesis «nada expira» era **falsa**: existe
     `Config::memory_default_ttl_ms` + `effective_ttl_ms` + sweep del server →
     documentado como knob del operador;
  2. faltaba la mitad «por tipo» que la fila pide literalmente → tabla por
     `MemoryType` con las semi-vidas de `DecayPolicy::default` (y se aclara que
     son priorización, no borrado);
  3. el test de L1 era **tautológico** (construía su propio `MemoryInput`) →
     rebasado sobre `L0Recorder::record_turn` y `write_dream_run`;
  4. anclas desplazadas +3 por mis propios comentarios → 373/485/551, 910, 566,
     `ASSEMBLED_KEY:976`;
  5. §Review era un puntero → poblada aquí.
- **Opcionales aplicados:** 32 de los sitios que declaran el campo (no «32
  escrituras» del crate); se declara que la fila queda **Pendiente para el
  wiring** y este task cierra sólo la mitad documental.
- **Ronda 2 — ✅ approve.**
- **No verificado por el revisor:** suite 787/787, clippy y fmt (auto-reporte);
  que la prosa del research-doc cumpla el estándar editorial (delegado);
  `docs/dev/Backlog.md` fuera de alcance.

## Deuda / fuera de alcance

- **El wiring de TTL por tipo queda abierto y la fila sigue viva en el Backlog**:
  exige **decisión del owner** (qué tipos, qué horizonte de borrado, qué pasa con
  superseded y con la cuarentena ADR-046). Este task cierra la mitad documental;
  no marca MGR-09 como completo.
- El research-doc queda huérfano de enlaces entrantes (`check-docs` lo reporta,
  no lo gatea): se enlazará desde el índice al cerrar la wave.
