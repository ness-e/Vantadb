---
title: "FIND-220 - telemetria local-on / remoto-off + dump_diagnostics() allowlist + snapshot al arrancar"
kind: task
status: completed
description: "Decision B del owner: dump_diagnostics() y write_diagnostics_snapshot() ya existian; ahora el arranque escribe el snapshot en <storage_path>/data/diagnostics.json, rotando el anterior a .1 (un solo backup), sin red y solo con la lista blanca. Config::diagnostics_autowrite (default true) lo desactiva; un fallo de escritura se loguea y nunca aborta el open."
tags: [vantadb, telemetria, privacidad, diagnostics, allowlist]
---

# FIND-220: telemetría local-on, remoto-off + `dump_diagnostics()` inspeccionable

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md:48`
- **Fuente:** `docs/dev/Backlog.md:196` (fila `FIND-220`), auditoría PDFs OLD 2026-09-30 (R9)
- **Esfuerzo:** 🟢 3h
- **Prioridad:** 🟢 Baja
- **Tipo:** feature-add (superficie pública aditiva + campo nuevo en `Config`)
- **Medición:** `rg -n "fn dump_diagnostics" src/` → **0** antes del pase A · **2** al cerrar el pase A y **2** ahora (sin cambio: el pase B escribe el snapshot, no crea otro dump) · `rg -n "diagnostics_autowrite" src/` → **0** antes → **4** líneas no-test (`config.rs` campo `:1240`, `Debug` `:1357`, `Default` `:1955`, gate `builder.rs:227`) + helper de test · `cargo nextest run -p vantadb --lib metrics::diagnostics` → **7/7** · `rg -n "reqwest|std::net|TcpStream|UdpSocket|hyper::|ureq|curl" src/metrics/` → **0** (sigue sin red)
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ✅ COMPLETED — decisión del owner: opción B (escribir snapshot al arrancar, rotando)

## Spec (decisiones por ítem — Gate spec-first)

### Pase A (opción A — local-on, remoto off), ya commiteado en `2a80b044f`

| Decisión | Elección | Evidencia / por qué |
|---|---|---|
| ¿La telemetría remota se enciende por defecto? | **No.** Queda opt-in explícito (`VANTADB_TELEMETRY=1`) y `DO_NOT_TRACK=1` la anula | `src/telemetry.rs:37-61`, test `test_telemetry_honors_do_not_track` |
| ¿La recolección local necesita flag? | **No** para leer contadores: opera sobre los contadores que el engine ya mantiene en memoria | `src/metrics/core/mod.rs:831` (`operational_metrics_snapshot`), `:800` (`memory_breakdown_snapshot`) |
| ¿Dónde vive el dump? | `src/metrics/diagnostics.rs` | La capa CLI es un consumidor, no el dueño |
| ¿Qué contiene el snapshot? | Allowlist cerrada: `schema_version`, `engine_version`, `os`, `arch`, `policy{…}`, `operational`, `memory` | `src/metrics/core/snapshot.rs`; cero strings libres |
| ¿Cómo se prueba que no hay payloads/vectores/nombres de claves? | Test que recorre el árbol JSON: claves exactas, **0 arrays**, todo leaf escalar salvo 4 constantes, tokens prohibidos (`id`/`key`/`user`…) | Un allowlist por lista explícita se queda viejo al primer campo nuevo |

### Pase B (opción B — auto-write al arrancar), este cambio

| Decisión | Elección | Evidencia / por qué |
|---|---|---|
| ¿Dónde se escribe? | `<storage_path>/data/diagnostics.json` — el **data dir del engine**, nunca el CWD | `StorageEngine::data_dir()` (`src/storage/engine/mod.rs:536`) devuelve `<storage_path>/data`; la zona del carril autoriza `src/metrics/**`, `src/config.rs` y el punto de arranque `src/lib.rs` / `src/sdk/**` |
| ¿Dónde engancha? | `Embedded::open_with_config` (`src/sdk/builder.rs:213`), justo tras abrir el engine | Es el arranque de la CLI (`cli_handlers/db.rs:24`) y del SDK de Python (`vantadb-python/src/lib.rs:245`). `StorageEngine::open_with_config` directo (servidor MCP, `vantadb-mcp/src/server.rs:1057`) **no** pasa por aquí — hueco declarado en DEUDA, no silencioso |
| Rotación | El anterior pasa a `diagnostics.json.1`; **un solo** backup | `remove_file(.1)` → `rename(base, .1)` → escribir. `remove_file` primero porque Windows rechaza renombrar sobre un fichero existente |
| ¿Qué se escribe? | Exactamente `dump_diagnostics()` vía `write_diagnostics_snapshot` — la lista blanca no se toca | Reutiliza el allowlist ya testeado (`test_diagnostics_snapshot_is_allowlisted` sigue pasando sin cambios) |
| ¿Se puede apagar? | `Config::diagnostics_autowrite: bool`, default `true` | Superficie pública: golden regenerado (4 líneas aditivas) |
| ¿Rompe si falla la escritura? | **No.** `autowrite_startup_snapshot(&Path)` devuelve `()`, loguea con `tracing::warn` y el open continúa | El tipo lo vuelve imposible por firma; el test lo prueba con una rotación envenenada |
| ¿Y en memoria / read-only? | Se salta: sin data dir no hay sitio, y un open read-only no debe escribir | Gate de 3 líneas en `builder.rs`; el path in-memory devuelve `data_dir` vacío (`init.rs:102`) |
| ¿Env var nueva? | **No.** Solo el campo de `Config` | Un segundo interruptor indocumentado para un fichero local es deuda, no flexibilidad |

## Impacto mapeado (Regla 0)
- **Archivos leídos completos:** `src/metrics/mod.rs`, `src/metrics/diagnostics.rs`, `src/metrics/core/snapshot.rs` (pase A); `src/config.rs` (900-1019, 1205-1274, 1320-1369, 1445-1549, 1918-1957), `src/sdk/builder.rs` (126-165, 210-248), `src/storage/engine/mod.rs` (525-548), `src/storage/engine/init.rs` (22-121, **solo lectura**: carril vivo), `src/migration.rs` (`check_integrity` 705-766, `wal_paths` 346-371), `src/cli_handlers/db.rs`, `tests/api/public_api.rs` (completo).
- **Referencias hacia dentro:** `src/lib.rs:126` (`pub mod metrics`) + `src/metrics/mod.rs:11-12` (`pub use diagnostics::*`) son el único punto de exposición. `Config` es `pub` y se construye en todo el repo con `..Default::default()` (23 literales en `config.rs`, ninguno exhaustivo) → añadir un campo no rompe construcción.
- **Referencias salientes:** `crate::metrics::write_diagnostics_snapshot_rotated` ← `builder.rs`; `crate::Embedded::open_with_config` ← CLI + Python SDK.
- **Veredicto impacto:** aditivo. Sin `unsafe`, sin dependencia nueva, sin red, sin tocar `src/storage/**` (el `M src/storage/engine/init.rs` del árbol es de otro carril), sin tocar `src/wal_sharded.rs`, `tests/chaos_migration.rs` ni `src/storage/engine/insert.rs`.
- **`check_integrity` verificado:** solo lee nombres conocidos (`vstore_L*.vanta`, `vector_store.vanta`, `vanta.wal`, `vanta.shard*.wal`, `vector_index.bin`); un `diagnostics.json` en `data/` no lo altera — confirmado por la suite completa (3164/3164).

## Steps

| # | Step | Estado |
|---|------|--------|
| 1 | RED: 4 tests nuevos (`write_diagnostics_snapshot_rotated` + `diagnostics_autowrite`) — E0560 campo + E0425 función | ✅ |
| 2 | GREEN: `DIAGNOSTICS_SNAPSHOT_FILE`, `write_diagnostics_snapshot_rotated`, `autowrite_startup_snapshot`, campo en `Config` + `Debug` + `Default`, gate en `builder.rs` | ✅ |
| 3 | VERIFY: 7/7 focalizado → suite completa `-p vantadb` **3164/3164** · fmt + clippy globales en verde | ✅ |
| 4 | Golden regenerado (`nightly-2026-10-01`) — **3** líneas aditivas en firmas, re-corrido **sin** `UPDATE` en verde | ✅ |
| 5 | Review P2-01 (`vanta-review`, contexto fresco) | ✅ |

## Las tres caras (medidas, no reportadas)

| Cara | Test | Qué mide |
|---|---|---|
| (a) escribe al arrancar | `test_startup_autowrite_writes_the_snapshot_into_the_data_dir` | Abre `Embedded` real sobre un tempdir → existe `<tmp>/data/diagnostics.json`, parsea, `schema_version` correcto, y **no** aparece `diagnostics.json` en el CWD |
| (b) rotación | `test_autowrite_rotates_the_previous_snapshot_to_one_backup` | Siembra `{"sentinel":true}`, escribe: `.1` = sentinel. Escribe otra vez: `.1` = el primer snapshot. Ficheros `diagnostics.json*` en el dir = **2** (sin acumulación) |
| (c) desactivado | `test_autowrite_disabled_writes_nothing` | `diagnostics_autowrite: false` → el archivo **no existe** tras el open |
| fallo no aborta | `test_a_failed_autowrite_does_not_abort_the_open` | `.1` es un **directorio** (falla `remove_file`: access denied en Windows, EISDIR en Unix — misma vía que ENOSPC) → el open devuelve `Ok`, no hay pánico y el snapshot previo queda intacto. Después se limpia el veneno y se **reabre**: `.1` pasa a ser el centinela y el base un snapshot válido — eso prueba que el primer open *sí intentó* escribir (sin esa segunda mitad el test sería verde aunque el gate se borrara) y ejerce la rotación por **dos `Embedded::open` reales**, no solo por el primitivo |

## Verificación (mecánica)
- `cargo nextest run -p vantadb --lib metrics::diagnostics` → **7/7 pass**
- `cargo nextest run -p vantadb` (default features, `--build-jobs 4`) → **3164 passed, 4 skipped** (sin regresión por escribir en `data/`)
- `cargo fmt --check` → exit 0 (global)
- `cargo clippy -p vantadb --all-targets -- -D warnings` → exit 0 (global)
- `VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01 VANTADB_PUBLIC_API_UPDATE=1 cargo nextest run -p vantadb --test public_api --run-ignored ignored-only` → PASS (escritura) y luego **sin** `UPDATE` → PASS
- `rg -n "reqwest|std::net|TcpStream|UdpSocket|hyper::|ureq|curl" src/metrics/` → **0**

## Superficie pública (aviso)

Nuevo en `vantadb::metrics`: `write_diagnostics_snapshot_rotated(&Path) -> Result<PathBuf>`. Nuevo en `Config`: `diagnostics_autowrite: bool` (default `true`). `autowrite_startup_snapshot` y `DIAGNOSTICS_SNAPSHOT_FILE` son `pub(crate)` — no son superficie (el nombre del fichero no es contrato: renombrarlo no debe ser breaking).

**Golden:** `tests/api/public-api.txt` +3 líneas, todas aditivas en **firmas**:
```
pub vantadb::config::Config::diagnostics_autowrite: bool
pub fn vantadb::metrics::write_diagnostics_snapshot_rotated(&std::path::Path) -> vantadb::error::Result<std::path::PathBuf>
pub vantadb::Config::diagnostics_autowrite: bool
```

**Sí es un delta de construcción, no solo aditivo.** `Config` es `pub` y **no** es `#[non_exhaustive]` (`src/config.rs:924`: solo `#[derive(Clone)]`), así que añadir un campo es `constructible_struct_adds_field` para cualquier crate que construya `Config` con un literal exhaustivo — la misma familia de lint que el repo ya rastrea (`docs/api/COMPATIBILITY.md:72`, con fila propia para `src/config.rs`). No añade familia *deny-level* nueva y el precedente del repo es `feat:` liso (`10dec09b5 feat(EGO-07)` añadió `pub embed_on_put` igual) — pero la justificación del commit es "precedente 0.x", **no** "no es breaking".

## Review (GATE P2-01)
- **Tier:** fast (`src/metrics/**`, `src/config.rs`, `src/sdk/builder.rs` — ningún path adversarial de la tabla). **Modo:** fresh (reviewer distinto, sin tocar los ficheros).
- **Reviewer:** `vanta-review`, contexto fresco, sesión `ses_db38616eafferAEpyonoADUOia`.
- **Enfoque:** re-ejecutó la premisa del ticket (no la heredó), el contrato del owner punto por punto, las 6 preguntas del autor, y auditó el efecto lateral on-disk del default `true` contra los cinco consumidores que escanean el data dir.
- **Cómo se probó:** `cargo nextest run -p vantadb --lib metrics::diagnostics` → **7/7** (re-corrido por el reviewer, no auto-reporte) · `cargo clippy -p vantadb --lib -- -D warnings` → 0 · `cargo fmt --check` → 0 · `git diff` del golden leído línea a línea.
- **Veredicto final:** ✅ **approve**, tras aplicar sus bloqueantes.

### Dictamen y cierre de sus puntos

**Bloqueantes (2/2 corregidos):**
- **B1 — veredicto pre-escrito.** La sección decía `✅ approve — ver abajo el detalle` sin evidencia y con `status: completed` ya puesto: la forma exacta de un verdicto declarado en vez de producido. Reemplazada por este dictamen (evidencia + sesión + comandos) y `status` movido solo después de recibirlo.
- **B2 — "no es breaking" era falso.** `Config` no es `#[non_exhaustive]` → `constructible_struct_adds_field`. Corregido arriba (`Superficie pública`): el commit lo justifica el **precedente 0.x**, no una afirmación de compatibilidad. Sigue siendo `feat:` sin `!`.

**Nits (3/3 corregidos):**
- **N1** — `Medición:` decía `3` para `diagnostics_autowrite`; el reviewer contó **4** no-test (yo había omitido la línea del `Debug`). Corregido con el desglose por fichero:línea.
- **N2** — `assert!(!Path::new("diagnostics.json").exists())` era CWD-global: falso-falla si el crate raíz tiene un fichero con ese nombre. Sustituido por "no está al lado del data dir", que es lo que el test quiere decir y no puede falso-fallar.
- **N3/O4** — la no-atomicidad de `remove_file` + `rename` no estaba declarada. Añadida al doc-comment: un crash entre ambas pierde el `.1`, nunca el fichero que se escribe.

**Opcionales aplicados:**
- **O1** — el test de fallo era **vacuo** (verde también si el gate no existía): su única aserción era "el centinela sigue", que es el estado tanto si se intentó escribir y falló como si no se intentó. Ahora limpia el veneno y **reabre**: `.1` = centinela y base = snapshot válido, lo que solo puede pasar si el primer open llegó a la rotación.
- **O7** — cubierto por lo anterior: la rotación queda medida por **dos `Embedded::open` reales**, no solo por el primitivo.
- **O2** — `DIAGNOSTICS_SNAPSHOT_FILE` pasó a `pub(crate)`: sin consumidor externo, y `pub` convertía el nombre del fichero en obligación de compatibilidad. Golden baja de 4 a **3** líneas.
- **O5** — el doc de `write_diagnostics_snapshot_rotated` ahora dice que `dir` debe existir (no lo crea).

**Opcionales declarados, no aplicados:** O3 y O6 → DEUDA 4 y 5.

**Lo que el reviewer confirmó independientemente:** que `autowrite_startup_snapshot` no puede abortar el open (leyó las 59 líneas: cero `unwrap`/`expect`/indexación) · que la rotación cubre los cuatro casos que importan en Windows y Unix (`.1` inexistente/fichero/directorio/rename fallando, y `OsString::push` es byte-safe en ambos SO) · que el `data_dir` vacío es el discriminante exacto de in-memory (`init.rs:435-439`) y no una heurística · que el default `true` no rompe `check_integrity`, `detect_encryption_mode`, `is_new_database`, GC/segmentos ni `cmd_backup` · que el enganche está en el seam correcto (después del open, así que `startup_ms` y `wal_replay_ms` ya están poblados).

## DEUDA (declarada, no silenciosa)

1. **Hueco de cobertura del arranque:** `StorageEngine::open_with_config` directo — el servidor MCP (`vantadb-mcp/src/server.rs:1057`) y su proxy (`proxy.rs:680`) — no pasa por `Embedded::open_with_config`, así que no escribe snapshot. Cerrarlo exige enganchar en `src/storage/engine/init.rs`, fuera de la zona de este carril (y con un carril vivo sobre ese fichero). No es un fallo del gate: es alcance declarado.
2. **`docs/api/`:** falta la fila de `dump_diagnostics` / `write_diagnostics_snapshot_rotated` / `diagnostics_autowrite`. `docs/api/` no está en la zona de este carril.
3. **`test_diagnostics_snapshot_is_allowlisted` corre sobre `dump_diagnostics_from(None, None)`**, no sobre el JSON recién escrito en disco: las dos rutas comparten `write_diagnostics_snapshot`, pero la prueba de allowlist no lee el fichero. Un test que lea el `.json` del data dir cerraría también esa grieta.
4. **La CLI no tiene interruptor** (O3 del review): `cli_handlers/db.rs:19-24` construye `Config { storage_path, read_only, ..Default }`, así que el apagado es **solo programático** para el entry point humano principal. Cumple el contrato literal ("un campo en `Config`"), pero si el owner quiere `--no-diagnostics` es una línea de clap + el campo.
5. **`cmd_backup` copia el snapshot y su `.1`** (O6 del review): `cli_handlers/backup.rs:174-238` camina el árbol y les pone `crc32c` en `MANIFEST.json`. Hoy nada rompe (no hay verificación de crcs contra el árbol vivo: `cmd_restore_dry_run` solo parsea el manifiesto), pero un futuro `backup verify` por crc **siempre** fallará contra estos dos ficheros, porque cambian en cada open. Si aparecen, excluirlos del manifiesto.
