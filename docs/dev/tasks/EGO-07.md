---
title: "EGO-07: embed_on_put existe - flag en Config, inferencia en put/put_batch y feature en el binding"
kind: task
status: in-progress
description: "Config.embed_on_put (default false) con inferencia perezosa en put/put_batch y error que nombra la feature cuando no hay proveedor. La feature embed-local entra en vantadb-node como opt-in y compila. Queda el default del binding y el prebuilt."
id: EGO-07
---

# EGO-07 (parcial): `embed_on_put` deja de ser una promesa de la doc

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (fila `EGO-07`)
- **Origen:** Ego `VDB-INC-01` (2026-10-07) · **Ver:** `FIND-325` (misma puerta, Python), `FIND-326` (TS)
- **Esfuerzo:** 🔴 1-2 sem la fila completa; este slice 🟡 2 h · **Creado:** 2026-11-29
- **Estado:** ✅ COMPLETED (2026-11-30) — el owner decidió el default **apagado**, aceptar la cobertura sin proveedor real y **declararla**. Lo que queda abajo son límites del producto, no trabajo abierto.

## Premisa (medida en HEAD antes de tocar)

```
rg -c "embed_on_put" src/config.rs          -> 0 match (exit 1)
rg -n "embed-local" vantadb-node/Cargo.toml -> 0 match (la feature existe, Cargo.toml:166)
rg -l "\bort::" src/                        -> src/embedding_health.rs, src/llm.rs
```

`put_one` (`src/sdk/api/memory.rs:971`) filtraba `input.vector` sin inferir: un `put` sin
vector guardaba el registro **vectorless** en silencio. Con la flag encendida eso es un
dato que el llamador cree buscable por significado y no lo es.

## Lo implementado

- **`Config.embed_on_put: bool`** — default `false`, env `VANTADB_EMBED_ON_PUT`, builder
  `Config::with_embed_on_put`, campo en el `Debug` (sin secretos).
- **`MemoryService::embed_missing_vectors`** (`src/sdk/api/memory.rs`): rellena el vector de
  cada input que no traiga uno usable, en dos únicas puertas — `put_one` (antes del dedup
  semántico, para que la etapa vea el mismo vector que se guarda) y `put_batch_inner` (antes
  de la validación de dimensión, all-or-nothing).
  - Con `embed-local`/`remote-inference` compilados: `llm::get_embedding_provider()` (la
    sesión ONNX es perezosa y compartida por proceso — FIND-706). Si el proveedor es
    sintético se avisa con `warn!` y se guarda igual (Q5: nunca error duro, nunca silencio).
  - Sin ninguno de los dos: `Error::InvalidInput` que **nombra `embed-local`** y el wizard
    `scripts/setup-embeddings.ps1`. Un put rechazado no deja registro.
- **`vantadb-node`**: `build_config` acepta `embed_on_put` del objeto de opciones (validado
  como booleano) y `[features] embed-local = ["vantadb/embed-local"]`. **No** va en el build
  por defecto: `ort`+`tokenizers` meten un runtime nativo por plataforma en el cdylib y los
  pesos (~470 MB) no se empaquetan en npm — se bajan con el wizard.

## Medición

- RED (probing `embed_missing_vectors` neutro): `embed_on_put_without_provider_fails_loudly`
  y `embed_on_put_batch_rejects_the_whole_batch_without_provider` **FAILED**; el default-off
  pasaba. Verde con la implementación: 3/3.
- `cargo check --manifest-path vantadb-node/Cargo.toml --features embed-local` → **Finished**
  (la feature del binding compila de verdad, no sólo está declarada).

### Cobertura declarada (pérdida aceptada por el owner, 2026-11-30)

Los dos tests del path "sin proveedor" —`embed_on_put_without_provider_fails_loudly`
(`src/sdk/api/memory.rs:3548-3549`) y
`embed_on_put_batch_rejects_the_whole_batch_without_provider` (`:3586-3587`)— **no corren
en CI, y no van a correr**. El motivo es estructural, no un olvido:

- El comportamiento que prueban —«un put sin proveedor falla y **nombra** la feature»— sólo
  existe en un build **sin** proveedores, y CI nunca produce uno: `ci-rust.yml` corre
  `-p vantadb … -p vanta-memory …` en **una** invocación y `vanta-memory/Cargo.toml`
  enciende `remote-inference` sobre `vantadb`, así que la **unificación de features**
  vuelve la rama del `#[cfg(not(any(…)))]` inalcanzable. El test habría asertado contra
  el path de Ollama (`localhost:11434`) y habría fallado por red, no por comportamiento.
  Ese es el `#[cfg]` que lo deja honesto en ambos mundos: no se ejecuta donde mediría
  otra cosa.
- Verde medido donde sí es alcanzable: `cargo test -p vantadb --lib embed_on_put` sin
  features de inferencia (3/3, ver Medición arriba).

**Deuda declarada, si algún día se quiere esa cobertura:** una lane que compile
`--no-default-features` **sin** `remote-inference`/`embed-local` y corra sólo ese filtro.
Hoy no está en ningún gate (`profile.audit` hereda la unificación de CI); el `#[cfg]` es
la decisión del owner (2026-11-30), no un pendiente abierto.

## Delta declarado (la fila cierra con estos límites — decisión del owner, 2026-11-30)

1. **El default del binding.** Compilar `embed-local` por defecto en `vantadb-node` exige
   decidir el coste: runtime nativo por plataforma + tamaño del prebuilt. Dueño: release
   (`vanta-lead`) con el owner; hoy se enciende con `npm run build -- --features embed-local`.
2. **Provisión del modelo en el flujo npm**: reusar `scripts/setup-embeddings.ps1` y un
   mensaje de primer uso. El error del path sin feature ya nombra la feature; falta el
   análogo para "feature sí, modelo no" (lo emite el proveedor; verificar con el modelo real).
3. **Test del path con proveedor real**: `cargo test -p vantadb --features embed-local --lib
   embed_on_put` — requiere el modelo en `VANTADB_LOCAL_MODEL` (~470 MB), por eso vive en CI,
   no en el gate local.
