---
title: "WIRE-22: el server conserva la superficie, no las reglas"
kind: task
status: completed
description: "vantadb-server/src/scheduler.rs quedo como superficie: 5 re-exports + 2 shims de una linea que delegan en vanta-memory. La fila pedia borrar definiciones; ya no habia ninguna. Trabajo real: CONFIGURATION.md 137-138 al dueno y el test de compilacion que nombra los 7 nombres."
id: WIRE-22
---

# WIRE-22: el `vantadb-server` conserva el bloque ya mudado

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (fila `WIRE-22`)
- **Origen:** `WIRE-19` (partida 2026-11-27) · **Ver:** `WIRE-19`, `WIRE-20`, `WIRE-21`, `ADR-0063`, `FIND-783`
- **Esfuerzo:** 🟢 1 h · **Creado / cerrado:** 2026-12-01
- **Estado:** ✅ COMPLETED

## Premisa (re-medida en HEAD)

La fila nace de "el server se queda con el bloque ya mudado: borrar las
definiciones, dejar los 6 nombres como re-export + 2 shims".

```
rg -n "fn runner_factory" --glob "!target" -g "*.rs"     → 1   (el dueño: runner_config.rs:317)
rg -c "fn ingest_runner_cfg\(" --glob "!target" -g "*.rs" → 1   (un solo shim, sin copia)
rg -c "fn ingest_toml_path" --glob "!target" -g "*.rs"    → 2   en runner_config.rs: 1 def (:143) + 1 nombre de test (:516)
```

**Hallazgo:** las **definiciones duplicadas ya no estaban**. El carril de
`WIRE-19` borró el `match` de dos brazos del server, así que
`scheduler.rs:78-82` es hoy `cfg.runner_factory()` — una línea de delegación,
cero reglas re-escritas. No había lógica que borrar, y borrar el shim habría
roto al consumidor para el que existe.

Lo que sí faltaba del contrato eran las otras dos cláusulas de la fila: **docs
obsoletos** y **cero guarda de la superficie**.

## Decisión: los 2 shims se quedan

`vantadb-pro` (repo privado, no inspeccionable desde acá) importa
`vantadb_server::scheduler::{ingest_runner_cfg, ingest_runner_factory}`. Un shim
de una línea que delega **no es una segunda regla**: el invariante P4
(`Some(ConcreteRunner::None) → None`) vive sólo en
`IngestRunnerCfg::runner_factory` (`runner_config.rs:317-323`). Sin
`#[deprecated]` — el motivo está en `docs/dev/tasks/WIRE-19-impl.md` §3.1.

`wire_memory` (`scheduler.rs:91-113`) se queda: es composición, no
configuración (ADR-0063 D2).

## Cambio

- `docs/user/operations/CONFIGURATION.md:137` — `VANTADB_SCHEDULER_INTERVAL_MS`
  pasa a apuntar a `vanta-memory/src/services/scheduler.rs` (dejó de estar en el
  server el 2026-11-27, `WIRE-20`).
- `docs/user/operations/CONFIGURATION.md:138` — `VANTADB_INGEST_CONFIG` pasa a
  `vanta-memory/src/ingest/runner_config.rs`. No era deuda de esta fila: `:138`
  era **falso desde `FIND-783`** (el dueño del env era `runner_config.rs:145`,
  no el server).
- `vantadb-server/tests/scheduler_e2e.rs` — test
  `wire22_scheduler_surface_names_every_re_export`: nombra los **7** nombres de
  la superficie (5 `pub use` + 2 shims) y afirma la degradación P4 sobre el
  shim. Antes el binario sólo importaba `wire_memory` (`:28`), así que un
  tidy-up que borrara un `pub use` no rompía nada y el consumidor se enteraba en
  la siguiente release.

## Verificación

```
cargo test -p vantadb-server --lib scheduler                              → 4 passed  (4/4)
cargo test -p vantadb-server --test scheduler_e2e wire22                  → 1 passed
RED probado: ingest_toml_path → ingest_toml_path_REMOVED                  → error[E0425] cannot find value in module `vantadb_server::scheduler`
cargo test -p vanta-memory --lib ingest::runner_config                     → 8 passed  (8/8)
```

## Deuda declarada

- `WIRE-21` (el call site del MCP) queda **bloqueada por zona**: el delta exacto
  vive en `docs/dev/tasks/WIRE-21.md` y se aplica cuando cierre el carril
  `FIND-804/806/910`.
- La fila decía "los **6** nombres"; la superficie real es **7** (4 del
  intervalo + `ingest_toml_path` + 2 shims). El test los nombra todos.
