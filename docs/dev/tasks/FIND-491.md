---
title: "FIND-491 - los tests que mutan el entorno de proceso no estaban aislados del resto de la suite"
kind: task
status: completed
description: "`#[serial_test::serial]` solo serializaba a los tests marcados entre si: cualquier otro test que leyera el entorno (Config::default lee ~40 claves) podia ver el valor que un test marcado acababa de poner. Se anade un lock proceso-global (escritura para quien muta, lectura para Config::default) + snapshot de TODAS las claves del provider. Baja de `EnvGuard` duplicado."
tags: [vantadb, tests, flakiness, environment, config]
---

# FIND-491: tests que mutan el entorno de proceso sin protección

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-491`, sección `core (src/)`)
- **Fuente:** `docs/dev/Backlog.md:386` (fila `FIND-491`), auditoría profunda v0.9.0 + review FIND-413/414
- **Esfuerzo:** 🟢 3h
- **Prioridad:** 🟡 Media
- **Tipo:** Rust core (tests + config)
- **Medición:** `rg -c 'std::env::(set_var|remove_var)' src/config.rs src/llm.rs` → **11** en HEAD
  (3 tipos de guard duplicados: `EnvGuard` ×2 + `KeyGuard`), y esos tests son los únicos que
  mutan el entorno mientras `Config::default()` (`src/config.rs:1445-1990`) lo lee **sin**
  coordinarse con ellos.
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ✅ COMPLETED

## Premisa verificada (H-07)

| # | Afirmación de la fila | Evidencia en HEAD | Veredicto |
|---|---|---|---|
| 1 | `serial_test::serial` solo protege a los marcados | `src/config.rs:3096`, `src/llm.rs:2088,2119,…`: 41 atributos; el lock de `serial_test` lo toman solo esos tests | **confirmada** |
| 2 | El resto de la suite lee el entorno vía `Config::default()` | `src/config.rs:1445-1990`: ~40 `env::var` / `parse_env_or` dentro de `impl Default for Config` (comentario en `:2857`: «`from_env()` delegates to `default()`, which reads env vars») | **confirmada** |
| 3 | Un test que fija solo su clave hereda las demás de la máquina | `EnvGuard::set` guardaba/restauraba **una** clave; `VANTADB_ALLOW_DUMMY_EMBEDDINGS` + una `VANTADB_STRICT_EMBEDDINGS` exportada por la máquina = resultado distinto (la propia fila lo describe) | **confirmada** |
| 4 | Hoy la suite es verde por casualidad, no por diseño | `Config::default()` no toma ningún lock frente a los tests marcados ⇒ el interleaving depende del scheduler | **confirmada** |

**Causa raíz (una):** el entorno es estado global mutable y el runner corre los tests en
hilos paralelos. Se serializó **a los escritores entre sí** y se dejó a los **lectores**
fuera del protocolo: no había nada que impidiera leer en medio de una mutación.

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/test_env.rs` (nuevo), `src/config.rs:1445-1544 ·
  3055-3136 · 3250-3294`, `src/llm.rs:1830-2075 · 2087-2460`, `src/lib.rs:150-175`.
- **Referencias entrantes:** `EnvGuard` (2 copias: `config.rs` y `llm.rs`) solo lo usan
  tests de esos módulos; `Config::default()` es el embudo de lectura del entorno para toda
  la crate y para los bindings.
- **Referencias salientes:** `test_env` no depende de nada del crate salvo `Config`
  (`crate::Config::default`) en su propio test.
- **Veredicto impacto:** **medio-bajo** — el código de producción gana **dos líneas**
  `#[cfg(test)]` (en `Config::default`); el resto es test-only. Sin cambio de contrato
  público, sin dependencias nuevas (`parking_lot` no hizo falta: `std::sync::RwLock` const-init).

## Contrato

```
cargo nextest run --profile audit -p vantadb -E 'test(find491) or test(f414) or test(f100) or test(test_strict_embeddings_policy) or test(find179) or test(onnx_budget)' --build-jobs 4
```
pasa, y:
1. un lector concurrente **no** puede completar `Config::default()` mientras un test tiene el
   entorno mutado (test `find491_reader_never_observes_another_tests_environment`, falsable:
   sin el lock de lectura completa en <250 ms y falla);
2. `EnvScope::new()` deja **todas** las claves del provider en estado prístino y las restaura
   byte a byte al salir, incluso si la máquina las exportaba
   (`find491_env_vars_restored_cleanly`);
3. ningún test que muta el entorno queda fuera del protocolo en `src/config.rs` ni `src/llm.rs`
   — predicado mecánico: `rg -n 'std::env::(set_var|remove_var)' src/config.rs src/llm.rs` → **0**
   (la mutación vive solo en `src/test_env.rs`).

## Invariantes de dominio (handoff)

1. **El código de producción no paga nada:** el lock de lectura vive bajo `#[cfg(test)]`;
   `src/test_env.rs` entero es `#[cfg(test)]`.
2. **Reentrancia explícita:** el hilo que sostiene un `EnvScope` es el dueño del entorno y
   sus lecturas **no** toman el lock de lectura (un `RwLock` no es reentrante; sin esto los
   tests que se leen a sí mismos se colgarían).
3. **Un `EnvScope` por test, no anidable** (`debug_assert` en `new`).
4. **`VANTADB_MEMORY_LIMIT` y `ORT_DYLIB_PATH` también están en el snapshot**: son claves que
   los tests de `llm.rs` mutan y que `Config::default()` lee.

## Steps atómicos

1. ✅ **RED (observado).** `find491_reader_never_observes_another_tests_environment`
   (`src/test_env.rs`): un hilo lector anuncia que arranca y construye `Config::default()`
   mientras el hilo principal sostiene un `EnvScope` con
   `VANTADB_EMBEDDING_PROVIDER=bogus-find491`; el test exige que el lector **no** complete
   en 250 ms. Rojo obtenido dejando `read_guard()` en `None` (build temporal):
   `panicked at src\test_env.rs:188: a reader must not read the environment while another
   test has it mutated` · `1 failed`. Restaurado el hook: verde.
2. ✅ **GREEN.** `src/test_env.rs`: `RwLock<()>` estático, thread-local de propiedad,
   `EnvScope` (write lock + snapshot de `PROVIDER_ENV_KEYS` + limpieza + restore) y
   `read_guard()` (no-op para el dueño). Hook `#[cfg(test)]` en `Config::default()`.
3. ✅ **Migración.** `EnvGuard` de `config.rs` (3 tests) y de `llm.rs` (8 tests) reemplazado
   por el `EnvScope` compartido, más `missing_api_key_is_error_not_panic`
   (`llm.rs` módulo `remote-inference`, que traía su propio `KeyGuard`): **3 structs
   duplicados borrados**, 15 tests con `EnvScope::new()`.
   `rg -n 'std::env::(set_var|remove_var)' src/config.rs src/llm.rs` → **0**.
4. ✅ **VERIFY + review.** fmt 0 · clippy `--all-targets -D warnings` 0 · nextest acotado
   (238 tests, incluye `f414_*`, `f100_*`, `find179_*`, `test_strict_embeddings_policy`,
   `onnx_budget_*`) → 238/238 · re-medición H-02 · review adversarial (ver §Review).

## Definition of Done

| Nivel | Criterio | Estado |
|---|---|---|
| 1 · Unit | `find491_*` (2 tests) verdes · `f414_*`, `f100_*`, `find179_*`, `test_strict_embeddings_policy`, `onnx_budget_*` verdes | ✅ |
| 2 · Integración | `cargo nextest run --profile audit -p vantadb --features encryption -E 'test(find515) or test(find492) or test(find805) or test(find491) or test(f414) or test(f100) or test(find179) or test(test_strict_embeddings_policy) or test(onnx_budget) or test(duplicate) or test(namespace) or test(rebuild) or test(text_index) or test(sparse) or test(graph_nodes)'` → **238/238** (sin cuelgues: la reentrancia está probada por esos mismos tests) | ✅ |
| 3 · Gate | fmt 0 · clippy 0 · review adversarial `approve` | ✅ |

## SECURITY / PERFORMANCE

- **Security:** ninguno de los caminos nuevos toca datos de usuario; `test_env` es
  `#[cfg(test)]` y no se compila en release.
- **Performance:** cero en producción (`#[cfg(test)]`). En tests, una lectura de env por
  `Config::default()` toma un `RwLock` incontendido.

## Review (P2-01, agente distinto)

- **Tier:** **adversarial** (`src/sdk/**` está en la tabla de tiers; el diff además toca el
  entorno global del proceso). Revisor: `vanta-review`, sesión
  `ses_db62373f5fferrZhf6w3jYsJ67` (contexto fresco ≠ autor).
- **Ronda 1 — `changes-required`** (sin hallazgos bloqueantes en este task: los 4 must del
  dictamen fueron de FIND-515/805 y de proceso). Lo que verificó del bloque de entorno:
  - `rg 'std::env::(set_var|remove_var)' src/config.rs src/llm.rs` → **0** (antes 20) ✅;
  - **deadlocks (Regla 8): sin hallazgos.** Barrido real: `EnvScope` aparece en 2 módulos de
    test, ninguno hace `spawn`/`join`; el único `thread::spawn` de esos archivos es producción
    (`config.rs:2397`, hot-reload); `RwLockWriteGuard` es `!Send`, así que el scope no puede
    moverse a otro hilo; sin scopes anidados; el lector bloqueante suelta el scope antes del
    `join`; poisoning tolerado con `into_inner()`;
  - **reentrancia probada empíricamente**: `f414_local_model_cfg_*` sostiene el scope y llega a
    `Config::default()` vía `LocalOnnxProvider::new → LlmCfg::for_local_model`, y pasan sin
    colgarse;
  - **alternativa evaluada**: marcar `serial` a los ~78 módulos que leen `Config::default()`
    habría secuencializado la suite; el lock de lectura es la opción barata y cuesta cero en
    release.
- **Hallazgo aceptado como deuda (#6 del dictamen):** los lectores **directos** de entorno
  fuera de `Config::default()` (`resolve_ort_dylib_path` → `ORT_DYLIB_PATH`, `llm.rs:728`;
  lectores de `:1778`, `:2580`) no toman `read_guard`. Declarado en §"Deuda declarada".
- **Nit aplicado:** `saturation()` ya no puede observarse con `hits > checks` (se lee
  `duplicate_hits` primero) — ver FIND-805.

## Deuda declarada

- **`src/executor.rs`** — 5 tests que mutan el entorno con su propia
  `ProviderEnvGuard` (`find485_*`). **No se tocaron**: ese archivo está fuera de la zona de
  este lote (prohibido explícitamente por el orquestador). Mientras muten sin el `EnvScope`,
  esos 5 tests conservan el agujero mutador∥lector que este task cierra para
  `config.rs`/`llm.rs`. Migrarlos es mecánico (1 línea por test).
- **Lectores directos de entorno fuera de `Config::default()`** (hallazgo del review):
  `src/llm.rs:728` (`resolve_ort_dylib_path` → `ORT_DYLIB_PATH`) y otros `std::env::var`
  puntuales (`:1778`, `:2580`) no toman `read_guard`. Un test no-`serial` que construya un
  provider mientras `f100_resolve_ort_dylib_path_honors_env` sostiene el scope todavía puede
  ver su valor. Cerrarlo exige enrutar **cada** lectura de entorno de `llm.rs` por el guard
  (no solo `Config::default`): mismo patrón, ~6 líneas, pero fuera del mínimo de este task.

