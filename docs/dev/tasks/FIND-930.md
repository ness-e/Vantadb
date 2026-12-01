---
title: "FIND-930: los tres sitios que mutaban variables de entorno sin serializar"
kind: task
status: active
description: "Los flaky de imagen de FIND-924 tenian una causa (VANTADB_ENCRYPTION_KEY mutada con std::env y releida en persist/load) que seguia viva en tres sitios fuera de su zona: crypto::test_from_env_not_set, backup::restore_of_an_encrypted_backup_without_a_key y los dos memory_scheduler::interval_env. Serializados y verificados con la suite completa en paralelo: 2878/0 y 64/0."
---

# FIND-930: la misma clase, fuera de la zona que la arregló

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-930`)
- **Origen:** cierre de `FIND-924` (2026-12-01) · **Ver:** `FIND-924`, `FIND-910`
- **Estado:** ✅ COMPLETED (2026-12-01)

## Los tres sitios

`FIND-924` encontró que el recurso compartido de los flaky de imagen era **`VANTADB_ENCRYPTION_KEY`**, variable de entorno de proceso escrita con `std::env` y releída en `persist`/`load`. Su zona era `src/index/**`, así que quedaron fuera:

| Fichero | Test | Variable |
|---|---|---|
`src/crypto.rs:1478` | `test_from_env_not_set` | `VANTADB_ENCRYPTION_KEY` (`remove_var` desnudo) |
`src/cli_handlers/backup.rs:677` | `restore_of_an_encrypted_backup_without_a_key_explains_the_requirement` | `VANTADB_ENCRYPTION_KEY` (y dos más en `VARS`) |
`vantadb-mcp/src/memory_scheduler.rs:304, 339` | `interval_env_*` (dos tests) | `VANTADB_SCHEDULER_INTERVAL_MS` |

El tercero lo destapó el carril de `FIND-927`: los dos `interval_env` se peleaban **entre ellos** en paralelo, sin que nadie más tuviera la culpa.

## Por qué `#[serial]` y no otra cosa

El recurso **es único de proceso** por definición — la tabla de entorno, no un objeto instanciable. `#[serial]` con su lock por defecto (global) coordina entre módulos, que es lo que el `ENV_LOCK` privado de `cli_handlers/encryption.rs` no hace. **Ninguna aserción cambió.**

## Verificación

Suite **completa en paralelo**, que es el escenario donde estos tests se peleaban:

```
cargo test -p vantadb --lib --features encryption  →  2878 passed, 0 failed (74,73 s)
cargo test -p vantadb-mcp --lib                    →    64 passed, 0 failed (7,42 s)
```

El primer número es además la re-verificación de `FIND-924`: antes de esa fila, esta misma invocación daba **2871 passed / 7 failed**.

## Lo que queda declarado

La clase **no está cerrada por completo**: un `set_var` futuro sobre una variable que el motor lea en tiempo de uso vuelve a introducirla. Lo que hay es disciplina + `#[serial]` donde ya se midió. El grep que la cerraría del todo — *ningún `set_var` sin serializar sobre `VANTADB_*` en tests* — no está en ningún gate, y decirlo es más honesto que suponerlo cubierto.
