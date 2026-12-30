---
title: "FIND-462: 7 hallazgos P2/P3 de la wave W6 (Tests)"
kind: task
status: completed
description: "El docstring de tests/api/public_api.rs apunta al #[ignore] real (por símbolo, no por línea) y la barrera de 1 s del stress test de src/index/core.rs usa Condvar::wait_timeout_while en vez de sleep fijo; los 5 hallazgos W6 restantes quedan cerrados con veredicto medido."
---

# FIND-462: 7 hallazgos P2/P3 de la wave W6 (Tests)

## Metadata
- **Plan file:** docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md (Task 6)
- **Fuente:** docs/dev/Backlog.md (fila `FIND-462`, línea 354) · wave W6 de `docs/dev/reviews/audit-deep-w6-tests-20261020-033416.md`
- **Esfuerzo:** 🟠 1-2d (appetite 1d)
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (tests)
- **Turns estimados:** 8
- **Medición:** `Select-String tests Cargo.toml -Pattern '#\[test\]|^\[\[test\]\]'` → 844 `#[test]` / 46 `[[test]]` (sin cambio al cerrar); `rg -n 'thread::sleep' src/index/core.rs` → antes `:136` (spin 10 µs) + `:141` (barrera 1000 ms) → al cerrar solo el spin (ver §Verificación H-02)
- **Creado:** 2026-12-17
- **last-synced:** 2026-12-17
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/index/mod.rs:5` (`pub(crate) mod core; // tests only`) — el fichero es un módulo de tests; `Cargo.toml:551-553` declara el target `public_api` |
| Callees | `crate::index::*` (`CPIndex`, `HnswConfig`, distance helpers), `crate::node` (`DistanceMetric`, `ALL_BITSET`), `rand`, `tempfile`, `serial_test` |
| Implicaciones | Sin cambio de API pública (todo el cambio vive en `#[cfg(test)]` y en comentarios); sin migración; el stress test sigue pasando 10/10 |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/index/core.rs`, `tests/api/public_api.rs`, `src/index/mod.rs`, `src/index/serialize/bytes.rs` (§v8 IVF + FIND-494), `.opencode/rules/core-engine.md`, `.opencode/rules/concurrency-async.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/testing-patterns.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `src/index/mod.rs:5` incluye `core` como módulo `#[cfg(test)]`; `Cargo.toml:551-553` (`[[test]] name = "public_api"`); el stress test usa `CPIndex`/`HnswConfig`/`DistanceMetric`/`FilterBitset`/`VectorRepresentations`
- **Archivos que referencian a los editados (referencias entrantes):** `src/index/mod.rs` (único `mod core`); `tests/api/public_api.rs` solo lo compila su target `public_api` (no hay `mod public_api` en otro fichero)
- **Veredicto impacto:** bajo — test-only. Nada de producción cambia; el riesgo de que la barrera nueva flakee se controló corriendo el stress 10× antes/después.

## Contrato

"cargo nextest run -p vantadb --lib --profile audit pasa, el docstring de `tests/api/public_api.rs` apunta al `#[ignore]` real (con su motivo) y la barrera del stress test deja de ser un `sleep` fijo: usa notify/condvar con el mismo tope de 1 s, conservando el spin de 10 µs."

## Spec (SDD)

N/A — no es feature-add: no agrega símbolos públicos (`pub fn`/tool/endpoint/binding); el helper nuevo es privado de un módulo `#[cfg(test)]` y no toca la superficie del crate (golden `tests/api/public-api.txt` sin regenerar).

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - `concurrent_search_during_insert` sigue pasando 10/10 (el cambio de barrera no puede flakear ni colgarse).
  - El spin de 10 µs del thread de búsqueda se conserva.
  - La API pública no cambia: `tests/api/public-api.txt` no se regenera.
  - La barrera mantiene el tope de 1 s (nunca más lenta que el sleep anterior).
- **Comandos de verificación:** `cargo nextest run -p vantadb --lib --profile audit` · `cargo nextest run -p vantadb --lib --profile audit --run-ignored all -E 'test(concurrent_search_during_insert)'` 10× · `cargo nextest run -p vantadb --test public_api` · `cargo fmt --check` · `cargo clippy -p vantadb --all-targets -- -D warnings`
- **Deuda pendiente:** ninguna

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-462: 7 hallazgos P2/P3 de la wave W6 (Tests)` |
| `lastAction` | Step 6 ✅: verify final + review P2-01 registrada |
| `result` | `OK` ↔ ✅ COMPLETED |
| `nextAction` | ninguno |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | siguiente tarea de wave 1 del plan |

## Deuda técnica (Regla 6)

Sin deuda neta nueva: se elimina un `sleep` fijo (patrón flaky) y se corrige una aserción stale; el único agregado es un rail de test de ~40 líneas para la espera condicional.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| Task | `cargo nextest run -p vantadb --lib --profile audit` ✅ (3000 tests run: 3000 passed, 2 skipped) + stress test 10/10 + `--test public_api` ✅ (8 passed, 1 skipped) |
| Commit | commit atómico, conventional (`test:`), paths de la zona exclusiva |
| Release | N/A — test-only, sin cambio user-visible |

## Herramientas necesarias
- Terminal Rust: `cargo nextest`, `cargo clippy`, `cargo fmt`
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP):** campaign-executor, progreso, ponytail, test-driven-development (pinned tests/fix), systematic-debugging (pinned tests/fix), source-driven-development, doubt-driven-development, incremental-implementation · `rust-write-tests` cargada tras el veredicto (sugerencia SDP del revisor; autochequeo: nombres `subject_scenario_outcome`, sin mutación de entorno, sin `unsafe`; la aserción temporal del rail tiene margen 900 ms vs 1000 ms)

## Investigation Notes

- **PASO 0 (medido, no re-derivado):** W6-03 VIVO parcial; W6-04 STALE; W6-05 VIVO; W6-06 STALE/SUPERADO; W6-07 ARREGLADO; W6-08 VIVO; W6-09 VIVO parcial.
- **W6-08 (raíz):** el `#[ignore]` real vive en `public_api_snapshot_matches_committed_file` (con motivo `requires nightly rustdoc JSON; runs in the public-api-snapshot CI job`). La cabecera decía "The test is `#[ignore]`d" sin decir cuál ni dónde → un lector puede creer que todo el fichero está ignorado (los módulos `update_flag` y `child_stack` sí corren). Fix: apuntar por nombre de símbolo + motivo, no por número de línea (el audit lo vio en `:118`, tras FIND-931 estaba en `:210`, y tras esta edición el atributo está en `:213` — un número habría envejecido en el mismo PR).
- **W6-09 (raíz):** el `sleep(1000ms)` era la barrera del stress test: siempre quema el segundo completo aunque los inserts terminen antes. Fix: `Condvar::wait_timeout_while` con predicado (`*done < expected`) y el mismo tope de 1 s; los insert threads incrementan el contador y `notify_all()` al terminar.
- **Colateral pre-existente (no causado por este task):** `deserialize_truncated_never_panics` fallaba en HEAD (verificado stasheando el diff: mismo panic `Expected Err ... at 5164/5173`). Causa: la ventana opcional de cola es de 9 bytes (1 flag IVF + u64 de dimensión persistida, FIND-494) y el test solo saltaba 1. Fix: saltar la ventana real y verificar "nunca panic" dentro de ella.
- **`scripts/validate-docs-coverage.ps1`:** sale 1 por gaps pre-existentes en `src/config.rs` (4), `src/error.rs` (1) y el espejo de skills (2) — ninguno en archivos de este diff; fuera de zona.
- **OCR delegation:** Rule Group 1 (project/src/index/**). Sin Critical/High: todo el código tocado es `#[cfg(test)]`, sin `unsafe` ni paths de producción; `unwrap` permitido en tests.

## Resultado de la verificación W6-03 … W6-09

| ID | Veredicto | Evidencia |
|----|-----------|-----------|
| W6-03 | Verificado (sin acción) | Los ignores citados tienen motivo explícito: `tests/api/public_api.rs:213`, `tests/api/structured_api_v2.rs:60`, `tests/wal_chain_verify.rs:233`; los de Miri/croaring también. |
| W6-04 | Stale | `Select-String tests Cargo.toml …` → 844 `#[test]` / 46 `[[test]]` (la fila original decía 677/77); jobs de coverage existen (`ci-rust.yml`, `certification.yml`, `nightly.yml`, `snapshot-certification.yml`). Sin acción: es un número congelado, se re-mide. |
| W6-05 | Verificado (sin acción) | `rg -c should_panic tests src` → 0; los `#[ignore]` tienen motivo explícito. |
| W6-06 | Stale/superado | Sin defecto accionable; el target `public_api` está declarado en `Cargo.toml:551-553`. |
| W6-07 | Arreglado | ffi-core con 4 tests (Paso 0); nada que hacer. |
| W6-08 | **Arreglado acá** | Docstring `tests/api/public_api.rs:9-14` apunta a `public_api_snapshot_matches_committed_file` y a su atributo con motivo. |
| W6-09 | **Arreglado acá (parcial)** | Barrera del stress test → `wait_for_inserts` (condvar). El otro sleep citado (`tests/message_thread_test.rs:187`, TTL 2 s) está fuera de zona y es un test de TTL (necesita reloj inyectable, no notify); no tocado. |

## Verificación H-02 (re-medición de la fila)

- `rg -n 'thread::sleep' src/index/core.rs` → antes `136: from_micros(10)` + `141: from_millis(1000)`; al cerrar `189: from_micros(10)` (spin conservado, línea corrida) + `91: from_millis(50)` (delay del worker del rail nuevo, NO barrera). La línea de 1000 ms de barrera ya no existe.
- `Select-String tests Cargo.toml -Pattern '#\[test\]|^\[\[test\]\]'` → 844 / 46 (sin cambio: el rail nuevo vive en `src/`, no en `tests/`).
- Stress test: baseline 10/10 (~1.04–1.21 s) → después 10/10 (~1.03–1.04 s).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Steps

### Step 1: Docstring de public_api.rs apunta al ignore real
- **Archivos:** `tests/api/public_api.rs`
- **Acción:** cabecera `:9-14`: un test (no el fichero) está `#[ignore]`d — `public_api_snapshot_matches_committed_file`, cuyo atributo lleva el motivo; el resto corre en la suite normal.
- **Verify:** `cargo nextest run -p vantadb --test public_api` → 8 passed, 1 skipped
- **Estado:** ✅ COMPLETED

### Step 2: RED — barrera extraída con el comportamiento viejo (sleep) + test que exige notify
- **Archivos:** `src/index/core.rs`
- **Acción:** `wait_for_inserts` con `thread::sleep(timeout)` + test `wait_for_inserts_wakes_on_completion_before_timeout`.
- **Verify:** `cargo nextest run -p vantadb --lib --profile audit -E 'test(wait_for_inserts_wakes)'` → **FAIL** medido: `the barrier must wake on notify, not burn the full timeout: 1.0004451s`
- **Estado:** ✅ COMPLETED

### Step 3: GREEN — `Condvar::wait_timeout_while`
- **Archivos:** `src/index/core.rs`
- **Acción:** espera condicional con predicado y mismo tope de 1 s.
- **Verify:** mismo comando → **PASS** en 0.078 s
- **Estado:** ✅ COMPLETED

### Step 4: Cablear el stress test a la barrera de notify
- **Archivos:** `src/index/core.rs`
- **Acción:** insert threads cuentan y notifican; el main espera con `wait_for_inserts(&inserts_done, INSERT_THREADS, 1000ms)`; spin de 10 µs intacto.
- **Verify:** `rg -n 'thread::sleep' src/index/core.rs` → sin `from_millis(1000)`
- **Estado:** ✅ COMPLETED

### Step 5: Stress test 10× después
- **Archivos:** `src/index/core.rs`
- **Acción:** 10 corridas y comparación con el baseline.
- **Verify:** 10/10 PASS (~1.03–1.04 s)
- **Estado:** ✅ COMPLETED

### Step 6: Verify final + cierre de los 7 veredictos
- **Archivos:** task file
- **Acción:** fmt/clippy/suite lib/public_api, re-medición H-02, OCR, review P2-01 por agente distinto, veredictos W6-03..09.
- **Verify:** `cargo fmt --check` ✅ · `cargo clippy -p vantadb --all-targets -- -D warnings` ✅ · `cargo nextest run -p vantadb --lib --profile audit` ✅ 3000/3000
- **Estado:** ✅ COMPLETED

## Context Save Point
Todo el trabajo está commiteado localmente; no hay pendientes. El stress test queda `#[ignore]` (sigue siendo stress, no Fast Gate).

## Dependencias
- Wave 1 del plan; sin prerequisito de otra tarea (único carril sobre la zona).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (agente distinto, read-only; fallback de modelo declarado: su pin no estaba disponible → reintento único con el modelo de la sesión invocante)
- **Premisa (H-07):** confirmada — el revisor re-ejecutó la Medición: `git show HEAD:src/index/core.rs | rg -n 'thread::sleep'` → `:136` spin 10 µs + `:141` `from_millis(1000)`; working tree → `:189` spin 10 µs + `:91` `from_millis(50)` (worker del rail, no barrera), sin `from_millis(1000)`; conteo 844 `#[test]` / 46 `[[test]]`; `#[ignore]` real en `tests/api/public_api.rs:213` sobre `public_api_snapshot_matches_committed_file`.
- **Enfoque:** ok — `wait_timeout_while` con predicado y tope de 1000 ms es correcto (guard liberado al esperar, wakeups espurios absorbidos, sin orden de locks invertido, sin deadlock). La alternativa de `join()` de los insert sin helper se consideró y se descartó: pierde la vía de escape de 1 s ante un cuelgue.
- **Cómo se probó:** el revisor corrió `wait_for_inserts_wakes` (PASS 0.076 s), `concurrent_search_during_insert` 1× (PASS 1.025 s), `--test public_api` (8 passed, 1 skipped) y `deserialize_truncated_never_panics` (PASS 0.097 s). Colateral aceptado: mismo zona, test-only, bloqueaba el contrato `--lib`; `OPTIONAL_TAIL = 1 + 8` coincide con `src/index/serialize/bytes.rs:606,649` y con la nota de `:1223`.
- **Veredicto:** ✅ approve (nits: citar el conteo medido de la suite en vez de "3000/3000"; el rail cubre la vía notify y el tope queda cubierto por el stress; `rust-write-tests` cargada después del veredicto por su sugerencia SDP).

## Notas
- El `#[ignore]` del stress test se mantiene: con la barrera de notify la duración ya no es fija, pero el test sigue siendo stress (no Fast Gate).
- `ponytail:` el helper es mínimo (una espera condicional); upgrade path si el stress necesita una ventana mínima garantizada: `wait_timeout` a secas (siempre 1 s) en vez de `wait_timeout_while`.
- El rail cubre la vía notify (despierta antes del tope); el caso "predicado nunca satisfecho → tope de 1 s" lo cubre el stress test (`#[ignore]`), no el rail (nit del review, aceptado por ponytail).
