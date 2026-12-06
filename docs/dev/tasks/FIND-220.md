---
title: "FIND-220 - telemetria local-on / remoto-off + dump_diagnostics() allowlist"
kind: task
status: completed
description: "Decision A del owner: la recoleccion local siempre esta encendida (memoria + escritura a fichero, sin sockets) y el envio remoto sigue siendo opt-in explicito (VANTADB_TELEMETRY=1, DO_NOT_TRACK manda). dump_diagnostics() devuelve el snapshot JSON inspeccionable; el test de allowlist recorre el arbol entero y falla ante cualquier string libre, array (vector) o clave fuera de la lista blanca."
tags: [vantadb, telemetria, privacidad, diagnostics, allowlist]
---

# FIND-220: telemetría local-on, remoto-off + `dump_diagnostics()` inspeccionable

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md:48`
- **Fuente:** `docs/dev/Backlog.md:196` (fila `FIND-220`), auditoría PDFs OLD 2026-09-30 (R9)
- **Esfuerzo:** 🟢 3h (recortado de 3-5d: el snapshot se compone sobre lo que ya existe)
- **Prioridad:** 🟢 Baja
- **Tipo:** feature-add (superficie pública aditiva) — sin campo nuevo en `Config`
- **Medición:** `rg -n "fn dump_diagnostics" src/` → **0** antes · **2** (`dump_diagnostics` + `dump_diagnostics_from`) al cerrar · `rg -n "reqwest|std::net|TcpStream|UdpSocket|hyper::|ureq|curl" src/metrics/` → **0** (sin red en el módulo)
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ✅ COMPLETED — decisión del owner: opción A (local-on, remoto off)

## Spec (decisiones por ítem — Gate spec-first)

| Decisión | Elección | Evidencia / por qué |
|---|---|---|
| ¿La telemetría remota se enciende por defecto? | **No.** Queda opt-in explícito (`VANTADB_TELEMETRY=1`) y `DO_NOT_TRACK=1` la anula | `src/telemetry.rs:37-61` ya lo implementa y lo testea (`test_telemetry_honors_do_not_track`); la decisión A no cambia esa polaridad, solo la reporta |
| ¿La recolección local necesita flag? | **No.** `dump_diagnostics()` no lee flags para funcionar: opera sobre los contadores que el engine ya mantiene en memoria | `src/metrics/core/mod.rs:831` (`operational_metrics_snapshot`) y `:800` (`memory_breakdown_snapshot`) están siempre activos, sin gate de feature ni de env |
| ¿Dónde vive el dump? | `src/metrics/diagnostics.rs` | La fila apunta a `src/cli_handlers/diagnostics.rs`, **zona prohibida** en este carril (FIND-188 vivo). Además el dump es programático: la capa CLI es un consumidor, no el dueño |
| ¿Hace falta campo nuevo en `Config`? | **No.** Sin campo nuevo ⇒ sin cambio de superficie de config | La política se resuelve del entorno con los mismos `*_from` puros que ya usa `telemetry.rs`; un `Config` field obligaría a golden + plomería de CLI |
| ¿Qué contiene el snapshot? | Allowlist cerrada: `schema_version`, `engine_version`, `os`, `arch`, `policy{local_metrics_enabled, remote_upload_enabled}`, `operational`, `memory` | Los dos últimos son structs de contadores `u64`/`Option<u64>` (`src/metrics/core/snapshot.rs`); cero strings libres |
| ¿Cómo se prueba que no hay payloads/vectores/nombres de claves? | Test que **recorre el árbol JSON completo**: claves top-level y de `policy` exactas; **0 arrays** (un vector es un array); todo leaf `Number`/`Bool`/`Null` salvo las **4** constantes de metadatos; ninguna clave con `payload/namespace/secret/token/embedding/path/url/host` | Un allowlist por lista explícita de ~60 campos se queda viejo al primer campo nuevo; recorrer el árbol falla ante cualquier campo futuro con contenido libre |
| ¿Hay red por defecto? | **No.** `rg "reqwest\|std::net\|TcpStream\|UdpSocket\|hyper::\|ureq\|curl" src/metrics/` → **0** | No hay cliente HTTP en el módulo; el único envío remoto es `crate::telemetry`, apagado salvo opt-in |

## Impacto mapeado (Regla 0)
- **Archivos leídos completos:** `src/metrics/mod.rs`, `src/metrics/core/snapshot.rs`, `src/metrics/core/mod.rs` (firmas 800-920), `src/telemetry.rs` (1-149), `src/config.rs` (905-1024), `src/console.rs` (95-139), `src/cli_handlers/diagnostics.rs` (solo lectura), `src/cli.rs` (14-40, 510-547).
- **Referencias hacia dentro:** `src/lib.rs:126` (`pub mod metrics`) y `pub use core::*` (`src/metrics/mod.rs:9`) son el único punto de exposición; nadie más importa `metrics::core`.
- **Referencias salientes:** `crate::telemetry::is_telemetry_enabled_from` (puro, ya testeado), `super::core::{operational_metrics_snapshot, memory_breakdown_snapshot}`.
- **Veredicto impacto:** aditivo puro. Dos `derive(Serialize)` en structs públicas son additivos (los structs no tenían serde y nadie depende de la ausencia). Cero cambios en `Config`, cero cambios en `src/cli_handlers/**`, cero red.

## Steps

| # | Step | Estado |
|---|------|--------|
| 1 | RED: test de allowlist + política escrito antes de la API (E0425 `DIAGNOSTICS_SCHEMA_VERSION` no encontrado) | ✅ |
| 2 | GREEN: `src/metrics/diagnostics.rs` + `Serialize` en los dos snapshots + re-export | ✅ |
| 3 | VERIFY: fmt + clippy + nextest focalizado | ✅ |

## Verificación (mecánica)
- `rustfmt --edition 2021 --check src/metrics/diagnostics.rs src/metrics/mod.rs src/metrics/core/snapshot.rs` → exit 0
- `cargo clippy -p vantadb --all-targets -- -D warnings` → exit 0
- `cargo nextest run -p vantadb --lib metrics::diagnostics` → **3/3 pass**
  - `test_diagnostics_snapshot_is_allowlisted`
  - `test_local_on_remote_off_by_default`
  - `test_write_diagnostics_snapshot_roundtrips`
- `rg -n "reqwest|std::net|TcpStream|UdpSocket|hyper::|ureq|curl" src/metrics/` → **0** (sin red en el módulo)

### Nota de honestidad sobre el primer intento
El primer pase del test de allowlist usaba `vector` y `key` como substrings prohibidos en
claves; falló contra `planner_vector_only_queries`, que es vocabulario legítimo de
contador. Se reemplazó el guión por tres reglas **exactas** (arrays = 0; strings ∈ 4
constantes; keys ∈ fragmentos inequívocos), que prueban más y adivinan menos.

## Superficie pública (aviso)

`vantadb::metrics::{dump_diagnostics, dump_diagnostics_from, write_diagnostics_snapshot, DiagnosticsSnapshot, DiagnosticsPolicy, DIAGNOSTICS_SCHEMA_VERSION}` son `pub` nuevos. No hay campo nuevo en `Config`. Falta la fila en `docs/api/` (ver DEUDA del cierre): `docs/api/` no está en la zona de este carril.

## Review (GATE P2-01)
- **Tier:** fast (`src/metrics/**`). **Modo:** fresh (reviewer distinto).
- **Reviewer:** `vanta-review`, contexto fresco, sesión `ses_db540f091ffeQtzcGTDXtUyWwn`.
- **Veredicto:** ✅ **approve**.
- **Confirmado por el reviewer:** 3/3 tests pasan; `write_diagnostics_snapshot` sin
  `unwrap` (`diagnostics.rs:118-124`), sin crear directorios padre, sin fsync (correcto
  para un fichero de inspección humana); `Serialize` en los dos structs es **aditivo**
  — ningún serializador los consumía (solo `tui/monitor.rs` lee campos, y los gauges de
  Prometheus se alimentan a mano en `cache_warmer.rs:311`); sin dependencia nueva.
  La exclusión de `vector`/`key` del barrido por substring se consideró correcta por la
  regla de array/string.
- **Nits aplicados tras el veredicto (endurecen, no cambian comportamiento):**
  1. **Identificador numérico** — el allowlist no podía cazar un `node_id: u128` futuro,
     porque un número pasa el filtro de strings y el de arrays. Se agregó
     `FORBIDDEN_KEY_TOKENS` (`id, ids, key, keys, user, tenant, session, collection,
     file, dir, db, ip, uri, table, bucket, owner, actor`) evaluado como **token**
     separado por `_`, no como substring: así `hybrid_query_ms` y
     `planner_vector_only_queries` siguen pasando y un `..._id` cae. Limitación
     declarada en el código: es un tripwire de review, no una prueba de completitud.
  2. **«No egress» acotado** — el doc ahora declara el alcance real: probado para este
     módulo (sin cliente ni socket) y para el default remoto (opt-in, testeado); **no**
     es una prueba repo-wide.
  3. **`local_metrics_enabled` bajo `DO_NOT_TRACK=1`** — el doc dice por qué se queda
     `true`: DNT gobierna *tracking*, y estos son contadores en proceso que no salen
     de la máquina.
- **Verificación posterior a los nits:** `cargo nextest run -p vantadb --lib
  metrics::diagnostics` → 3/3 · `cargo clippy -p vantadb --all-targets -- -D warnings`
  → exit 0 · `rustfmt --check` → exit 0.
