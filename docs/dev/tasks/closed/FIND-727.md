---
title: "FIND-727: el test de probe-timeout del brain profile no reprodujo el flake en 40 corridas bajo carga"
kind: task
status: completed
description: "El test no vive en vantadb-mcp/tests (ahí lo ubicaba la fila): está en src/cli_handlers/mcp_init.rs:1051, crate raíz. Reproducido con dos perfiles de carga — storm de spawns + churn + CPU, y 3 suites cli_handlers en paralelo — 40 corridas, 0 fallos, máximo 1042 ms. No reproducido: sin cambio de código. El mecanismo plausible y su fix determinista quedan documentados."
---

# FIND-727: `test_brain_profile_degraded_warning_on_probe_timeout` bajo carga

## Metadata

- **Fuente:** fila `FIND-727` de `docs/dev/Backlog.md:649` · plan `docs/dev/plans/2026-12-04-correcciones-lote.md:96` · origen `FIND-717` (2026-11-25)
- **Esfuerzo:** 🟢 2-3h
- **Prioridad:** 🟡 Media
- **Tipo:** test flaky (reproducción + diagnóstico) — **sin fix aplicado**
- **Creado:** 2026-12-06
- **Estado:** ✅ COMPLETED — **no reproducido**; cerrado como «no-reproducido» por decisión del owner (2026-12-07). El flake no se descarta: si reaparece, el diagnóstico y el fix determinista están abajo (§Fix determinista propuesto).
- **Medición:** 40 corridas del filtro bajo carga (2 perfiles), **0 fallos**; `elapsed` máximo 1042 ms (el assert exige < 2000 ms). Suites de control: 3 × `cli_handlers::` (42 tests c/u) en paralelo → `ok. 42 passed; 0 failed` cada una.
- **Archivos tocados:** `docs/dev/tasks/FIND-727.md` (ningún archivo de código)
- **SDP:** base + pins `ci-cd-and-automation`, `git-workflow-and-versioning`, `security-and-hardening` + lifecycle `test-driven-development` (no aplicado: no hubo cambio de código). Cargadas: `ci-cd-and-automation`, `git-workflow-and-versioning`.

## Corrección de la premisa: ubicación del test

La fila lo ubica en `vantadb-mcp/tests/` y el job `mutation-test`. Medido:

- `rg -n "test_brain_profile_degraded_warning_on_probe_timeout" src` → `src/cli_handlers/mcp_init.rs:1051`. **Código del crate raíz `vantadb`**, no del crate `vantadb-mcp` (cuyo `tests/` tiene otros ficheros y ningún `mcp_init`).
- Eso encaja con el síntoma: `certification.yml:726` fija `MUTANTS_FILES: src/physical_plan/dedup.rs src/index/search/pool.rs` y corre `cargo mutants -p vantadb`, cuyo baseline es el suite **del paquete `vantadb`**. Un test de `vantadb-mcp` no podría romper ese baseline; uno del crate raíz sí.
- Consistente con lo que reportó `FIND-717`: el exit 4 («baseline no verde») apareció bajo corpora completo y el test se contó como `caught` falso.

## Mecanismo plausible (análisis estático, no confirmado en ejecución)

`probe_binary_version` (`src/cli_handlers/mcp_init.rs:88-138`) y sus constantes (`:17-30`):

| Pieza | Valor | Lectura |
|---|---|---|
| `VERSION_PROBE_SPAWN_ATTEMPTS` | `5` (`:26`) | con backoff `10·n` ms ⇒ presupuesto total **100 ms** para reintentar un spawn "busy" |
| `is_binary_busy` | `ErrorKind::ExecutableFileBusy` o `raw_os_error` 32/33 en Windows (`:35-47`) | `ERROR_SHARING_VIOLATION`/`ERROR_LOCK_VIOLATION`: exactamente lo que produce un AV escaneando un `.cmd` recién escrito |
| `VERSION_PROBE_POLL_INTERVAL` | `20 ms` (`:23`) | granularidad del timeout de 120 ms que usa el test |

Si los 5 spawns caen en `ERROR_SHARING_VIOLATION` (escaneo del `.cmd` que el propio test acaba de crear, `write_slow_binary` `:911-931`), el probe devuelve `Unverifiable(reason)` y el warning dice **«Could not verify …»** (`:160-163`), no «Timed out» (`:156-159`) ⇒ `assert!(msg.contains("Timed out") && msg.contains("0.10.0"))` (`:1075-1078`) falla. Segundo candidato, más simple: `assert!(elapsed < Duration::from_secs(2))` (`:1070-1073`) sobre la llamada completa.

Nota metodológica: `profile.audit` de nextest trae `retries = 1` (`.config/nextest.toml:104`), así que un rojo de este test en `just verify` **no se ve**; el baseline de `cargo-mutants` corre `cargo test` sin retries y sí lo ve. Eso explica que el flake haya emergido en el job de mutación y no en el gate normal.

## Reproducción (2 perfiles, 40 corridas)

Binario: `target/debug/deps/vantadb-51a98d257afeb4c9.exe` (build `--no-run` del propio perfil audit), filtro exacto
`cli_handlers::mcp_init::tests::test_brain_profile_degraded_warning_on_probe_timeout`.

| Perfil | Carga | Corridas | Fallos | `elapsed` máx |
|---|---|---|---|---|
| v2 | 1 storm de spawns (`cmd /c exit` en loop) + 1 churn de ficheros `.cmd` + 2 hogs de CPU + 5 carriles `cargo` ajenos compilando | 20 | **0** | 627 ms |
| v3 | 3 × suite `cli_handlers::` (42 tests, `--test-threads 4`) en paralelo + churn + 2 hogs | 20 | **0** | 1042 ms |

Logs: `%TEMP%\opencode\find727b.log`, `%TEMP%\opencode\find727c.log` (locales, no versionados).

**Veredicto: NO REPRODUCIDO.** El contrato de 20 corridas bajo carga se cumple (40, dos perfiles), pero eso **no cierra el flake**: la condición real es el baseline de `cargo-mutants` con el suite completo, que no se corrió (cuesta ~4 min de baseline en caliente más la contienda de 5 carriles; no aporta señal nueva sobre *este* test).

## Fix determinista propuesto (fuera de zona — no aplicado)

`src/**` está prohibido en esta tanda (dos carriles Rust vivos). Si el flake reaparece, el orden de arreglo:

1. **Presupuesto de spawn por tiempo, no por intentos** — `retry_while_binary_busy` (`:50-61`) con deadline total (p. ej. 2 s) en vez de 5 intentos/100 ms. Ataca la causa raíz en producción, no solo en el test.
2. **Assert sobre el contrato, no sobre el texto** — el contrato es «degradar a warning sin fallar». Aceptar `TimedOut` **o** `Unverifiable` mientras el mensaje nombre `0.10.0`; o exponer el enum `BinaryVersionProbe` al test y aseverar la variante. El texto del warning es copy, no contrato.
3. **Nada de `retries` para taparlo** (Regla 2) y **no excluirlo del baseline** salvo que 1-2 se descarten con justificación escrita: excluir el único test que ejercita el fail-path del probe deja ese camino sin guard.

## Verificación

- `rg -n "test_brain_profile_degraded_warning_on_probe_timeout" src` → `src/cli_handlers/mcp_init.rs:1051` (única definición).
- `--list` del binario → `cli_handlers::mcp_init::tests::test_brain_profile_degraded_warning_on_probe_timeout: test` (2787 tests en el binario).
- 40 corridas / 0 fallos (tabla arriba) + 3 suites de control verdes.

## Deuda declarada

| Qué | Por qué no se cierra acá |
|---|---|
| Reproducir en el baseline de `cargo-mutants` (`baseline: ok`) | Requiere correr el job de mutación (~4 min de baseline + contienda de 5 carriles) y su veredicto depende de que el suite completo pase; no aporta información nueva sobre este test y bloquea el carril mucho más de lo que la fila (🟢 2-3h) justifica. |
| Aplicar el fix determinista | `src/cli_handlers/mcp_init.rs` está en zona prohibida (carril Rust vivo). |

## Cierre (decisión owner 2026-12-07)

- **Veredicto:** no reproducido — 40 corridas bajo dos perfiles de carga, 0 fallos, `elapsed` máx 1042 ms.
- **Decisión:** cerrar la fila. Un test que no falla en 40 intentos no se arregla adivinando. Si reaparece, el diagnóstico ya apunta a `src/cli_handlers/mcp_init.rs` (§Mecanismo plausible) y el fix determinista está escrito (§Fix determinista propuesto).
- **No se aplica cambio de código.** La fila se retira del Backlog; el registro queda en `docs/dev/avance/historial/no-ops.md`.

## Steps

1. ✅ Corregir la ubicación del test (crate raíz, no `vantadb-mcp`).
2. ✅ Levantar el mecanismo estático con líneas (`:17-30`, `:44-61`, `:88-163`, `:1051-1080`) y el enmascaramiento por `retries = 1`.
3. ✅ Reproducir v2 (storm + churn + CPU): 20/20 verdes.
4. ✅ Reproducir v3 (3 suites en paralelo + storm + churn): 20/20 verdes.
5. ⛔ Fix: fuera de zona; propuesta documentada.
6. ⛔ `baseline: ok` del job de mutación: no corrido (ver deuda).
