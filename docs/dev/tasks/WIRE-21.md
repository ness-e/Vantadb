---
title: "WIRE-21: el call site del MCP delega la degradacion P4 en el dueno"
kind: task
status: complete
description: "El dueno unico ya existe (IngestRunnerCfg::runner_factory, runner_config.rs:317-323) y el server ya delega. Falta el call site del MCP: memory_scheduler.rs:94-100 mantiene la segunda copia. BLOQUEADA: vantadb-mcp/** lo tiene el carril FIND-804/806/910. Delta exacto escrito abajo."
id: WIRE-21
---

# WIRE-21: la degradación P4 de la fábrica de runner, escrita dos veces

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (fila `WIRE-21`)
- **Origen:** `WIRE-19` (partida 2026-11-27) · **Ver:** `WIRE-19`, `WIRE-20`, `WIRE-22`, `WIRE-23`, `ADR-0063`
- **Esfuerzo:** 🟢 0.5 h · **Creado:** 2026-12-01
- **Estado:** ✅ COMPLETED - el call site del MCP delega en IngestRunnerCfg::runner_factory

## Premisa (re-medida en HEAD)

El invariante P4 — *sin engine real ⇒ `None` ⇒ el pase se saltea observable, sin
quemar tareas por retry/dead-letter* — estaba escrito a mano dos veces, con
formas distintas:

```
rg -n "fn runner_factory" --glob "!target" -g "*.rs"   → 1  (vanta-memory/src/ingest/runner_config.rs:317)
rg -n "Some\(ConcreteRunner::None\) => None" -g "*.rs" → 2  (el dueño :320 + la copia del MCP :97)
```

La mitad del server está cerrada: `vantadb-server/src/scheduler.rs:78-82` es
`cfg.runner_factory()`. La mitad del MCP sigue con su `match` propio, que además
es **una forma distinta** del mismo invariante (`None | Some(ConcreteRunner::None)`
en vez del `match` de dos brazos), que es exactamente la clase de drift que la
tarea existe para cerrar.

## Lo que ya está hecho (no re-derivar)

`IngestRunnerCfg::runner_factory` vive en el dueño de la config
(`vanta-memory/src/ingest/runner_config.rs:305-323`):

```rust
pub fn runner_factory(&self) -> impl Fn() -> Option<ConcreteRunner> + Send + Sync + 'static {
    let cfg = self.clone();          // el closure es 'static: no puede prestar &self
    move || match cfg.build_runner() {
        Some(ConcreteRunner::None) => None,
        other => other,
    }
}
```

Test RED→GREEN:
`ingest_runner_cfg_runner_factory_degrades_to_none_and_builds_when_configured`
(`:496`) — `defaults()` ⇒ `None`, provider configurado ⇒ `Some`.

## Bloqueo (histórico) y aplicación

El delta quedó escrito el 2026-12-01 porque `vantadb-mcp/src/memory_scheduler.rs`
estaba **modificado y en vuelo** por el carril `FIND-804/806/910` (`git status`:
` M vantadb-mcp/src/memory_scheduler.rs`). Editarlo desde otro carril era la
colisión que la ola declaró prohibida.

**Aplicado:** ese carril cerró y la zona quedó libre (`git status --short` sobre
`vantadb-mcp/**`: limpio). El delta se aplicó tal cual, sin desviaciones.

## Aplicado — verificación

| Check | Comando | Resultado |
|---|---|---|
| Dueño único, cero copias | `rg -n 'Some\(ConcreteRunner::None\) => None' --glob '!target' -g '*.rs'` | **1** (`runner_config.rs:320`, el dueño) — la copia del MCP desapareció |
| Import sin nombres muertos | `cargo clippy -p vantadb-mcp --all-targets -- -D warnings` | ✅ (sin `unused_imports`) |
| Módulo MCP | `cargo nextest run -p vantadb-mcp --profile audit --build-jobs 2` | ✅ 332 passed, 1 skipped |
| Dueño de la config | `cargo test -p vanta-memory --lib ingest::runner_config` | ✅ 8 passed |
| Shim del server (mitad ya cerrada) | `cargo test -p vantadb-server --lib scheduler` | ✅ 4 passed |
| Doctrina WIRE-23 intacta | `interval_ms_from_env` (`:77-79`) y su doc (`:66-76`) | sin tocar |


## Delta exacto (2 sitios, un fichero)

### 1. `vantadb-mcp/src/memory_scheduler.rs:34` — imports

```diff
-use vanta_memory::ingest::runner_config::{build_ingest_runner, ConcreteRunner, IngestRunnerCfg};
+use vanta_memory::ingest::runner_config::IngestRunnerCfg;
```

Ambos nombres dejan de usarse en el fichero (verificado: `build_ingest_runner` y
`ConcreteRunner` aparecen **sólo** en `:34` y `:95-98`; los otros hits del árbol
son `wiki.rs:36,294`, `tests/wiki_ingest_runner.rs` — ninguno de este módulo).
Dejar el import intacto = `unused_imports` ⇒ clippy rojo con `-D warnings`.

### 2. `vantadb-mcp/src/memory_scheduler.rs:93-100` — el call site

```diff
     let cfg = IngestRunnerCfg::from_storage(storage);
-    start_with(storage, interval_ms, move || {
-        match build_ingest_runner(&cfg) {
-            // `None` == no engine: skip the pass, leave the queue untouched.
-            None | Some(ConcreteRunner::None) => None,
-            other => other,
-        }
-    })
+    start_with(
+        storage,
+        interval_ms,
+        IngestRunnerCfg::from_storage(storage).runner_factory(),
+    )
 }
```

Conservar el doc comment de `start` (`:81-87`) tal cual: ya nombra P4 y MEM-72 y
sigue siendo cierto. `runner_factory()` clona la config adentro, así que el
binding `let cfg = …` desaparece; `R: LlmRunner + Send` se satisface con
`ConcreteRunner` (el closure devuelve `Option<ConcreteRunner>`, igual que hoy).

## Doctrina WIRE-23 — no tocar

`interval_ms_from_env` (`:77-79`) y su doc (`:66-76`) **no se tocan** en este
delta: *basura ⇒ 60 000 / sin definir ⇒ 5 000 / `0` ⇒ off*. Este cambio no toca
el intervalo — si alguien lo toca por arrastre, la tercera doctrina es drift.

## Verificación al aplicar

```
cargo nextest run --profile audit -p vantadb-mcp --build-jobs 2 --lib memory_scheduler
rg -n "Some\(ConcreteRunner::None\) => None" --glob "!target" -g "*.rs"   → 1  (sólo el dueño)
```

## Deuda declarada

No se edita `vantadb-mcp/src/wiki.rs:294`: ahí `build_ingest_runner` es el
constructor **per-call** (el path de ingesta de wiki), donde
`Some(ConcreteRunner::None)` es un valor significativo que consume el worker, no
la degradación de la fábrica del host. Cambiarlo sería otra tarea, no esta.
