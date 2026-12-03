---
title: "FIND-922: el probe de `mcp init` falla 1 de 4 veces bajo ASan por ETXTBSY - el reintento acotado"
kind: task
status: active
description: "ASan (required desde 3ae7fd37e) atrapo el 2026-11-30 un rojo real: test_brain_profile_no_warning_when_binary_meets_minimum_version panicaba con 'Text file busy (os error 26)'. No es memoria: el fixture escribe un binario y lo ejecuta de inmediato, y bajo la tormenta de fork de ASan otro proceso hereda el fd de escritura, asi que exec falla. Reintento acotado con backoff en el spawn del probe."
---

# FIND-922: el probe de versión falla con el binario ocupado, y el reintento es acotado

## Metadata
- **Fuente:** monitor del push `8960cb2db` (run 46517041646, job `ASan`)
- **Origen:** `3ae7fd37e` quitó la tolerancia de ASan ⇒ el primer push que atrapó un rojo preexistente fue éste
- **Prioridad:** 🟠 Alta (rompía el gate required de forma intermitente, no el motor)
- **Estado:** ✅ COMPLETED - reintento acotado en `probe_binary_version`, con los dos caminos pinchados por test (2026-11-30)

## El síntoma, y por qué no era del motor

```
2851 passed; 1 failed
FAILED: cli_handlers::mcp_init::tests::test_brain_profile_no_warning_when_binary_meets_minimum_version
panicked at src/cli_handlers/mcp_init.rs:712
got: Some("Could not verify '/tmp/.tmpZuW9pw/vanta_0100' version
          (Text file busy (os error 26)); …")
```

`ETXTBSY` no es un fallo del binario ni del probe: **cualquier proceso que herede un fd escribible del fichero hace fallar el `exec`**. Bajo ASan, cada test lanza procesos a la vez, y el fixture (`write_fake_version_binary`) escribe un script y lo ejecuta en la línea siguiente. La prueba de que es carrera del test y no del motor: el mismo commit pasa ese mismo test en Linux, Windows y macOS.

## Premisa (medida antes de tocar código)

El código ejecutaba el spawn **una sola vez** y convertía cualquier error en `Unverifiable`, sin distinguir "el binario no está" de "el binario está ocupado un instante":

```rust
Err(e) => return BinaryVersionProbe::Unverifiable(e.to_string()),
```

⇒ el test assertaba `warning.is_none()` y recibía el texto de `ETXTBSY`. Confirmado por el propio mensaje del run.

## El cambio

- `is_binary_busy(&io::Error)`: `ErrorKind::ExecutableFileBusy` (Unix: `ETXTBSY`) o, en Windows, `ERROR_SHARING_VIOLATION`/`ERROR_LOCK_VIOLATION` (**32**/**33**, el antivirus bloqueando un binario recién creado).
- `retry_while_binary_busy(op)`: **5 intentos** con backoff 10/20/30/40 ms — **≤150 ms** de techo, muy por debajo del `VERSION_PROBE_TIMEOUT` de 2 s. Cualquier otro error **no se reintenta**.
- El spawn del probe pasa por esa función. El producto gana lo mismo que el test: hoy un binario recién instalado con el antivirus encima devolvía "no se pudo verificar la versión" y el usuario veía un `warning` de perfil `brain` en vez de la versión real.

## Medición

| | antes | después |
|---|---|---|
`cargo test -p vantadb --lib -- cli_handlers::mcp_init::tests` | 13 tests, el de versión **rojo 1 de 4** corridas bajo ASan | **14 tests, 14 passed** |
Los dos caminos del reintento | no existían | `test_busy_binary_is_retried_but_other_errors_are_not`: 2 busy → **3 intentos**; `NotFound` → **1 intento** (no reintenta); busy perpetuo → **5 intentos** y error |

El test nuevo no simula el `ETXTBSY` real (no es reproducible de forma determinista): pincha **la lógica del reintento**, que es la rama que se agregó. Un `assert` sobre "el test de versión pasa" habría vuelto a ser una aserción que sólo falla 1 de 4 veces.

## Lo que queda declarado

- **No se tocó el fixture.** El `write_fake_version_binary` sigue escribiendo y ejecutando de inmediato: es el input del defecto, y arreglarlo en el fixture habría escondido que el **producto** tenía el mismo problema con un binario recién instalado.
- **5 intentos** es un número elegido, no medido: cubre el backoff de un escaneo de antivirus corto. Si aparece un caso que necesite más, el techo está en una constante (`VERSION_PROBE_SPAWN_ATTEMPTS`).
