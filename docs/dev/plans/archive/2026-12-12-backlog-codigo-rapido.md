---
title: "Plan de ejecución: backlog de código rápido (10 tareas 🟢)"
kind: plan
status: completed
description: "Diez tareas de código de esfuerzo 🟢 del Backlog: CI/release, tests huérfanos, guard UB, pool de búsqueda y métricas de conexiones. Lote del usuario: todas se ejecutan."
---

# Plan de Ejecución: backlog de código rápido (10 tareas 🟢)

> **Campaign ID:** 9248d713-7ca8-422d-9ce1-cdad590f776a
> **Inicio:** 2026-12-12
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-12) — filas `FIND-404`, `FIND-475`, `FIND-478`, `FIND-329`, `FIND-913`, `FIND-1050`, `FIND-241`, `FIND-1053`, `FIND-1059`, `FIND-1061` de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` — **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → ci-cd-and-automation, doubt-driven-development, campaign-executor, progreso, planning-and-task-breakdown, git-workflow-and-versioning, observability-and-instrumentation, performance-optimization, systematic-debugging (cargadas); base del comando: brainstorming, writing-plans, idea-refine, spec-driven-development, documentation-skill

> **Regla del lote (H-05):** el lote lo listó el usuario — cada fila es ✅ DO o un
> prerequisito declarado. Ningún DEFER/SKIP sin `Pregunta:` + `Respuesta:` literales
> del owner en la fila. Sin SPEC.md en el repo y sin tareas feature-add: el Paso 0 de
> spec no aplica (las 10 son fixes/CI/tests/perf con contrato ya definido en la fila).

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 10 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 2 incógnitas abiertas · ⬇️ downhill = 10 tareas (steps por definir en DISCOVERY de cada task file)

**Waves:** 0 = CI/release (4 ficheros exclusivos, sin solape) · 1 = tests/lint · 2 = core (`vfile_mmap`, `nearest`, `connection_pool`). Sin dependencias entre tareas: el orden de waves respeta el orden del lote y la regla de ≤1 escritor por fichero de workflow.

**Checkpoints:** tras wave 0 → contratos rg + actionlint; tras wave 1 → `cargo check -p vantadb` + tests afectados; tras wave 2 → verify del área tocada (`dev-tools/verify_changed.ps1`) antes de cerrar el plan.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-404 | 0 | `.gitignore`, `fuzz/Cargo.lock` | — | `git ls-files --error-unmatch fuzz/Cargo.lock` exit 0 y `git check-ignore fuzz/Cargo.lock` exit 1 | `docs/dev/tasks/FIND-404.md` | max 1h | 🟢 1h | 🟠 | 🟦 | ✅ COMPLETED |
| FIND-475 | 0 | `.github/workflows/release-wheels.yml` | — | premisa refutada: `if` tag-only + vía `--ref <tag>` documentada en el workflow; `actionlint` exit 0 (plan-adjust 2026-12-12) | `docs/dev/tasks/FIND-475.md` | max 1h | 🟢 1h | 🟢 | 🟦 | ✅ COMPLETED |
| FIND-478 | 0 | `.github/workflows/release.yml` | — | `rg -n 'git add -A' .github/workflows/release.yml` sin matches (adds explícitos) | `docs/dev/tasks/FIND-478.md` | max 1h | 🟢 1h | 🟢 | 🟦 | ✅ COMPLETED |
| FIND-329 | 0 | `.github/workflows/ci-rust.yml` (job `sanitizer-asan`) | — | ningún step del job ASan ejecuta doctests (sin `--doc`; `--lib --tests --bins` vigente) | `docs/dev/tasks/FIND-329.md` | max 1h | 🟢 30min | 🔴 | 🟦 | ✅ COMPLETED |
| FIND-913 | 1 | tests en `src/sdk/types/search.rs`, `src/sdk/types.rs`, `src/index/search/tests.rs`, `src/cli_handlers/crud.rs`, `src/cli_handlers/data.rs`, `src/storage/engine/txn.rs` | — | conteo de secuencias CP437 en `src/` = **0** con el comando de la fila + suite afectada verde | `docs/dev/tasks/FIND-913.md` | max 1h | 🟢 1h | 🟢 | 🟦 | ✅ COMPLETED |
| FIND-1050 | 1 | `Cargo.toml`, `tests/storage/cache_warming.rs` | — | `cargo nextest run -p vantadb --test cache_warming` exit 0 | `docs/dev/tasks/FIND-1050.md` | 1d | 🟢 1-2h | 🟡 | 🟦 | ✅ COMPLETED |
| FIND-241 | 1 | `src/index/serialize/file.rs`, gate clippy en CI | — | `cargo clippy -p vantadb --target wasm32-unknown-unknown` exit 0, o target en el gate con allowlist declarada | `docs/dev/tasks/FIND-241.md` | 1d | 🟢 1-2h | 🟢 | 🟨 | ✅ COMPLETED |
| FIND-1053 | 2 | `src/storage/vfile_mmap.rs` | — | `zeroed(0)` retorna sin `alloc_zeroed` (early-return) + test del guard verde | `docs/dev/tasks/FIND-1053.md` | 1d | 🟢 2-4h | 🟡 | 🟨 | ✅ COMPLETED |
| FIND-1059 | 2 | `src/index/search/nearest.rs` | benchmark before/after (Regla 9) | `HashSet` tomado del pool (rg) + `canonical_p99` before/after registrado en el task file | `docs/dev/tasks/FIND-1059.md` | 1d | 🟢 2-4h | 🟢 | 🟨 | ✅ COMPLETED |
| FIND-1061 | 2 | `src/connection_pool.rs`, `src/bootstrap.rs` | — | contadores wait/timeout/rejects registrados en el registry existente (rg) + test verde | `docs/dev/tasks/FIND-1061.md` | 1d | 🟢 2-4h | 🟢 | 🟦 | ✅ COMPLETED |

### Task 1: FIND-404 — `fuzz/Cargo.lock` versionado y reproducible

- **Verificación real:** ✅ CÓDIGO-REAL — `git check-ignore fuzz/Cargo.lock` → exit 0 (ignorado) y `git ls-files fuzz/Cargo.lock` → vacío, medido 2026-12-12; los 4 targets corren en `certification.yml` con `cargo +nightly fuzz run` (fila).
- **Medición:** `git check-ignore fuzz/Cargo.lock` → `fuzz/Cargo.lock` (exit 0); `git ls-files fuzz/Cargo.lock` → sin salida (2026-12-12)
- **Gate Justificación:** gap real confirmado, fix mecánico de 1 fichero de ignore + lock generado; lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (reproducibilidad de fuzz) · appetite alcanza (max 1h ≥ 🟢 1h) · es ahora (cierra la fila más barata del lote).
- **Top 3 riesgos:** 1. generar el lock con toolchain estable difiere del nightly de CI · 2. el lock arrastra versiones nunca probadas por el harness · 3. la regla de ignore vive en otro patrón amplio y reaparece.
- **Pre-mortem:** el lock no resuelve con `cargo +nightly` y hay que regenerarlo en CI; un `*Cargo.lock` global sigue ignorándolo tras el fix puntual.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ conventional + verify del área · Release N/A (sin publish)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | lock generado con stable ≠ nightly de certification | generar/verificar con el mismo canal que CI declara | DISCOVERY de la tarea |
  | 🟢×🟡 | otro patrón de `.gitignore` vuelve a ignorar el lock | `git check-ignore -v` tras el fix, no solo quitar la línea | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 2: FIND-475 — `publish-pypi` acepta `workflow_dispatch`

- **Verificación real:** ✅ CÓDIGO-REAL — job `publish-pypi` en `release-wheels.yml:233`, su `if` en `:238` es solo `startsWith(github.ref, 'refs/tags/v')`; el job TestPyPI sí tiene rama dispatch (`:295`) y los hermanos `release-adapters.yml:135-138` / `release-providers.yml:247-250` la aceptan (fila).
- **Medición:** `rg -n 'if:' .github/workflows/release-wheels.yml` → `:238 startsWith(github.ref, 'refs/tags/v')` sin `workflow_dispatch` (2026-12-12)
- **Gate Justificación:** asimetría confirmada contra el código; fix = copiar la condición de los hermanos. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (palanca manual de re-publicación en release en vuelo) · appetite alcanza · es ahora (ola 0, fichero exclusivo).
- **Top 3 riesgos:** 1. copiar la condición sin sus `inputs` rompe el dispatch · 2. `actionlint`/yamllint rechaza el formato · 3. el TestPyPI job (`:295`) queda desalineado en sentido contrario.
- **Pre-mortem:** la condición copiada referencia inputs que `release-wheels.yml` no declara; el job corre en dispatch pero publica a TestPyPI por el otro `if`.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico + actionlint · Commit ✅ · Release N/A (sin publish en este plan)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | condición con inputs inexistentes en este workflow | espejar literalmente los hermanos y declarar el input si falta | DISCOVERY de la tarea |
  | 🟢×🟡 | yamllint/actionlint rompe el gate de workflows | correr actionlint local antes del commit | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 3: FIND-478 — sync de release sin `git add -A`

- **Verificación real:** ✅ CÓDIGO-REAL — `rg -n 'git add -A' .github/workflows/release.yml` → `:144` (la fila citaba `:131`, drift +13); el script stagea además `SURFACE_MANIFEST.md`, `docs/index.md` y `llms.txt` regenerados (fila).
- **Medición:** `rg -n 'git add -A' .github/workflows/release.yml` → `144: git add -A` (2026-12-12)
- **Gate Justificación:** defecto confirmado en el workflow; fix acotado a adds explícitos de los targets declarados. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (un fichero stray en el commit de release es irreversible) · appetite alcanza · es ahora (ola 0).
- **Top 3 riesgos:** 1. la lista explícita omite un target real y el sync deja de commitear algo · 2. los `gen-*-write` reescriben ficheros fuera de la lista · 3. renames futuros dejan adds muertos.
- **Pre-mortem:** la lista explícita diverge de los 22 targets del script de sync; un fichero generado nuevo queda fuera y CI lo caza recién en el release.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A (sin publish en este plan)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | add explícito omite un target del sync | derivar la lista de los 22 targets del propio script, no de memoria | DISCOVERY de la tarea |
  | 🟢×🟡 | `git add` de fichero inexistente aborta el step en CI | verificar existencia o usar pathspec de directorio generado | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 4: FIND-329 — ASan sin doctests que no linkean

- **Verificación real:** ✅ CÓDIGO-REAL — job `sanitizer-asan` en `ci-rust.yml:1855`; steps `run:` en `:1907`, `:1918` y `:1949-1951` (`cargo +nightly test --lib --tests --bins`). La fila midió 11 doctests cayendo bajo ASan (2026-10-10) y el job Doc-tests ya los cubre en verde.
- **Medición:** `rg -n 'sanitizer-asan' -A 30 .github/workflows/ci-rust.yml` → steps cargo en `:1949-1951` (2026-12-12); caída de doctests medida en la fila (2026-10-10)
- **Gate Justificación:** ruido de CI confirmado y acotado; fix de 1 línea según la fila. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (ASan rojo por doctests que no pueden linkear apaga la señal del job) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. queda un step `--doc` vivo en otro bloque del job · 2. el fix excluye tests reales además de doctests · 3. ASan sigue rojo por otra causa y se confunde con esta.
- **Pre-mortem:** el step que rompe no es el de `:1949` sino uno de los bloques `run:` previos; la exclusión de doctests deja de correr tests que sí deben correr bajo ASan.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (qué step exacto ejecuta doctests hoy — se resuelve en DISCOVERY) · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | step doctest en otro bloque `run:` del job | auditar los tres bloques del job en DISCOVERY, no solo `:1949` | DISCOVERY de la tarea |
  | 🟢×🟡 | excluir de más y perder cobertura ASan real | diff mínimo: solo doctests, `--lib --tests --bins` intactos | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 5: FIND-913 — mojibake CP437 fuera de tests de `src/`

- **Verificación real:** ✅ CÓDIGO-REAL — la fila midió **34** coincidencias en 6 ficheros (2026-11-30); scan propio 2026-12-12 con otro set de secuencias halló **30** hits en `src/storage/engine/*`, así que el residual sigue vivo (el conteo exacto lo fija el comando de la fila en DISCOVERY).
- **Medición:** `rg -c <secuencias CP437 típicas> src/**/*.rs` → **34** en 6 ficheros (fila, 2026-11-30); scan 2026-12-12 → 30 hits en `src/storage/engine/` con set parcial
- **Gate Justificación:** corrupción de encoding confirmada y mecánica; la fila trae el comando de conteo re-ejecutable. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (tests con mojibake degradan mensajes y pueden ocultar aserciones) · appetite alcanza · es ahora (ola 1).
- **Top 3 riesgos:** 1. el reemplazo toca un literal donde el mojibake es el valor esperado del test · 2. aparecen secuencias en ficheros no listados · 3. el conteo cambia por usar otro set de secuencias que el de la fila.
- **Pre-mortem:** un test aserta sobre el string corrupto y el «fix» lo rompe; el set de secuencias usado en el cierre no coincide con el de la medición.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ conteo 0 + suite afectada verde · Commit ✅ sin deuda neta · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | test que aserta el literal corrupto | correr la suite de cada fichero tocado antes de cerrar | verify de la tarea |
  | 🟢×🟢 | set de secuencias divergente entre medición y cierre | reusar el comando exacto de la fila del Backlog | DISCOVERY de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 6: FIND-1050 — test `cache_warming` registrado y verde

- **Verificación real:** ✅ CÓDIGO-REAL — `tests/storage/cache_warming.rs` existe y `rg -n cache_warming Cargo.toml` → sin matches (exit 1, 2026-12-12): Cargo no lo auto-descubre.
- **Medición:** `rg -n cache_warming Cargo.toml` → sin salida; fichero presente en disco (2026-12-12)
- **Gate Justificación:** cobertura fantasma confirmada; fix = `[[test]]` (o mover a path auto-descubierto) y comprobar que pasa. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (un test que nunca corre es peor que ninguno) · appetite alcanza (1d ≥ 1-2h) · es ahora.
- **Top 3 riesgos:** 1. el test nunca corrió: al registrarlo, puede fallar y abrir otro frente · 2. el nombre del target colisiona con otro `[[test]]` · 3. el test depende de estado que el harness no provee.
- **Pre-mortem:** al registrarlo falla por bit-rot (no corría desde que se escribió) y la tarea se convierte en arreglar el test, no solo registrarlo.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ test registrado y verde · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | el test huérfano está podrido y falla al correr | correrlo en DISCOVERY antes de darlo por fix de registro | DISCOVERY de la tarea |
  | 🟢×🟢 | colisión de nombre de target | revisar los `[[test]]` existentes de `Cargo.toml` | DISCOVERY de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 7: FIND-241 — clippy wasm32 gateado o lint corregido

- **Verificación real:** 🟡 VERIFICAR — la fila midió (2026-11-27) que ningún paso de clippy en `ci-rust.yml` usa `--target wasm32`; en HEAD la línea citada driftó (`file.rs:146` hoy es el cierre de un `match`, el `unsafe` está en `:140`): el lint concreto se identifica corriendo clippy en DISCOVERY.
- **Medición:** `rg -n "cargo clippy" .github/workflows/ci-rust.yml` → 3 pasos, ninguno con `--target wasm32` (fila, 2026-11-27)
- **Gate Justificación:** el gap (target sin gate) sigue declarado y es barato de cerrar; la decisión fix-vs-allowlist se toma con el lint real a la vista. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (wasm32 es superficie de producto sin lint) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. el lint es un falso positivo del target y «corregirlo» toca código correcto · 2. agregar el target al gate vuelve lento el job · 3. hay más de un lint y el contrato de 1 línea no alcanza.
- **Pre-mortem:** clippy wasm32 tira una cascada de lints preexistentes y la tarea de 1-2h se convierte en limpieza del target entero.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (lint concreto y si es fix o allowlist) · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ clippy wasm32 exit 0 o gate con allowlist declarada · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | cascada de lints wasm32 preexistentes | medir el conteo exacto en DISCOVERY; si explota, allowlist acotada con deuda declarada | DISCOVERY de la tarea |
  | 🟢×🟡 | el target en el gate alarga el job de clippy | añadir como paso separado acotado, no dentro del clippy principal | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 8: FIND-1053 — guard `len == 0` en `AlignedBytes::zeroed`

- **Verificación real:** ✅ CÓDIGO-REAL — `src/storage/vfile_mmap.rs:467-485` leído en HEAD: `zeroed` construye el layout y llama `alloc_zeroed` sin rama para `len == 0`; la invariante `len >= STORAGE_ALIGNMENT` es solo un comentario (`:468`).
- **Medición:** lectura `vfile_mmap.rs:467-485` → sin early-return para 0 (2026-12-12)
- **Gate Justificación:** UB latente confirmado por lectura; fix = early-return + test, patrón conocido y acotado a 1 función.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (UB latente en path de storage) · appetite alcanza (1d ≥ 2-4h) · es ahora.
- **Top 3 riesgos:** 1. callers que pasen 0 esperan un buffer válido y el early-return cambia el contrato · 2. el `Drop` con layout 0 también toca el path · 3. Miri no está disponible y el test queda solo unitario.
- **Pre-mortem:** un caller pasa 0 y usa el slice resultante asumiendo puntero no-nulo; el guard protege el alloc pero no el uso posterior.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ guard + test verde · Commit ✅ SAFETY comentado · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | caller con 0 asume buffer válido | auditar callers de `zeroed` en DISCOVERY (blast radius) | DISCOVERY de la tarea |
  | 🟢×🟡 | `Drop` libera layout que nunca se alocó | el early-return debe dejar estado coherente con el `Drop` existente | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 9: FIND-1059 — `HashSet` de visitados desde el pool

- **Verificación real:** ✅ CÓDIGO-REAL — `nearest.rs:145-146` crea `HashSet::with_capacity_and_hasher` por llamada (hay `clear()` en `:154`/`:174` dentro de la función, pero el set nace nuevo en cada consulta); los `NeighborVec` sí salen del pool (`pool::take_nl`, fila).
- **Medición:** `rg -n 'HashSet|take_nl|visited' src/index/search/nearest.rs` → `:145 HashSet::with_capacity_and_hasher` por query (2026-12-12)
- **Gate Justificación:** alloc en hot path confirmado por lectura; el patrón pool ya existe en el mismo módulo. Regla 9: el cierre exige bench before/after.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (hot path de búsqueda) · appetite alcanza · es ahora (ola 2, último por medir bien, no por dudar).
- **Top 3 riesgos:** 1. el pool devuelve el set sucio y `visited` contamina la consulta siguiente · 2. la ganancia no se mide (ruido entre corridas) · 3. el hasher con estado (RandomState) no es reutilizable tal cual.
- **Pre-mortem:** el set pooleado no se limpia en un camino de retorno temprano y la búsqueda devuelve resultados de otra consulta; o el bench no muestra diferencia y el cambio queda sin evidencia.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ pool + bench registrado · Commit ✅ sin regresión de recall · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | set pooleado sin limpiar en algún retorno | `clear()` garantizado al devolver al pool, en el único punto de salida | DISCOVERY de la tarea |
  | 🟡×🟡 | ganancia dentro del ruido del bench | before/after con el bench canónico y mismos parámetros, registrado en el task file | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 10: FIND-1061 — métricas de espera/timeout/rechazos del pool

- **Verificación real:** ✅ CÓDIGO-REAL — `rg metricas en connection_pool.rs` (2026-12-12): solo aparece la config de timeout (`acquire_timeout`, `:22-63`); cero contadores. El registry existente está en `src/bootstrap.rs:101-104` (fila).
- **Medición:** `rg -n 'metric|counter|register' src/connection_pool.rs` → sin contadores, solo config de timeout (2026-12-12)
- **Gate Justificación:** control sin observación confirmado; fix = contadores en el registry existente, sin infraestructura nueva (YAGNI).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (la contención se vuelve visible antes del `Timeout`) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. los contadores se incrementan fuera del camino real (timeout del `tokio::time::timeout`) · 2. cardinalidad mal puesta (labels por usuario/endpoint) · 3. el registry de `bootstrap.rs` no expone lectura para test.
- **Pre-mortem:** el contador de timeouts nunca incrementa porque el error se mapea antes; o se expone con labels de alta cardinalidad y el registry lo rechaza.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contadores registrados + test verde · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | contador en rama muerta (el timeout se mapea antes) | test que fuerza timeout real del pool y aserta el contador | DISCOVERY de la tarea |
  | 🟢×🟡 | labels de alta cardinalidad | solo dimensiones fijas del pool (sin ids ni endpoints) | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

## Cierre del plan

Al completar la última tarea, el server escribe `status: completed` — no se cierra a mano. Archivado vía skill `progreso` (Trigger 1 + D2) con su `.budget.json`.

```
/pipeline run docs/dev/plans/2026-12-12-backlog-codigo-rapido.md
```

~~~text
=== RECITATION FIND-404 ===
Campaign ID: 9248d713-7ca8-422d-9ce1-cdad590f776a
Objetivo activo: FIND-404: fuzz/Cargo.lock versionado y reproducible
Estado: completed
Última acción: Review fresco vanta-review APPROVE (ses_d9401c129ffeWqOc8giB67SFIp); implementacion inline 9fffa2b2b; dictamen 1ef31a4fe; verify passed.
Resultado: OK
Próxima acción: Cierre FIND-475/478/329 segun reviews frescos; luego waves 1-2
Contrato: verificacion: campaign_verify_cmd ls-files passed=true; review fresh APPROVE reviewer_context+author_context registrados
evidencia: vanta-review APPROVE + metadata --locked 0
artefactos: .gitignore, fuzz/Cargo.lock, docs/dev/tasks/FIND-404.md
invariantes: resto de .gitignore intacto
deuda: ninguna
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-329 ===
Campaign ID: 9248d713-7ca8-422d-9ce1-cdad590f776a
Objetivo activo: FIND-329: ASan sin doctests que no linkean
Estado: completed
Última acción: Review fresco APPROVE; nits corregidos (docs-gates ref, fecha 3584023c0, prefijo docs(ci)); cierre b93c377fb. Premisa: el job ya excluia doctests; el fix fue documentar la invariante.
Resultado: OK
Próxima acción: Fixes FIND-478 (4 paths + evidencia) y FIND-475 (premisa refutada, fix a) con re-review; luego waves 1-2
Contrato: verificacion: rg --doc ci-rust.yml exit 1 (0 matches); review fresco APPROVE
evidencia: vanta-review confirmo job :1855-1979, comando identico al padre, cobertura en docs-gates.yml:900-931
artefactos: .github/workflows/ci-rust.yml, docs/dev/tasks/FIND-329.md
invariantes: --lib --tests --bins intacto; sin cambio conductual
deuda: ninguna
Próxima tarea si completa: 
=== END RECITATION ===
~~~

## Plan-adjusts

- plan-adjust 2026-12-12: FIND-475 — contrato ajustado post-review: la rama dispatch resulto inerte (premisa refutada en lo operativo); resolucion = revertir a tag-only y documentar la via --ref <tag> en el workflow. El resto del plan no cambia.

~~~text
=== RECITATION FIND-478 ===
Campaign ID: 9248d713-7ca8-422d-9ce1-cdad590f776a
Objetivo activo: FIND-478: sync de release sin git add -A
Estado: completed
Última acción: Review confirmacion APPROVE (ses_d93fc2a19ffeUA1ae76epsROqG); nit description 23->27 corregido; cierre 8e3065d12; implementacion 3cec313b6 + fix 0bcafeaf5 (27 targets).
Resultado: OK
Próxima acción: Bookkeeping FIND-475 (fix a aplicado, re-review pide solo docs) y cierre; luego waves 1-2
Contrato: verificacion: rg git add -A exit 1; actionlint 0; re-review APPROVE con 27 paths recontados
evidencia: lista 21 specs + 6 gen-index derivados del script en vivo
artefactos: .github/workflows/release.yml, docs/dev/tasks/FIND-478.md
invariantes: fail-closed ante pathspec inexistente (set -e)
deuda: ninguna; drift futuro de la lista mitigado por comentario-fuente en el workflow
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-475 ===
Campaign ID: 9248d713-7ca8-422d-9ce1-cdad590f776a
Objetivo activo: FIND-475: re-publicacion manual de wheels (premisa refutada)
Estado: completed
Última acción: Fix (a) aplicado (2c23f1adc) + bookkeeping corregido (beacc07bd); re-review confirmo workflow APPROVE y pre-aprobo el cierre tras corregir lineas :31/:38 (ya aplicadas). Plan restaurado desde HEAD tras corrupcion por restart (archivo en NULs, recuperado de beacc07bd).
Resultado: OK
Próxima acción: Waves 1-2: FIND-913, FIND-1050, FIND-241 (wave 1) y FIND-1053, FIND-1059, FIND-1061 (wave 2) con subagentes + review fresco
Contrato: verificacion: rg publish_pypi exit 1; actionlint 0; re-review workflow + bookkeeping OK
evidencia: premisa refutada - la via --ref <tag> ya existia (release.yml, PUBLISH.md); rama dispatch moria en Attach
artefactos: .github/workflows/release-wheels.yml, docs/dev/tasks/FIND-475.md
invariantes: tag path intacto; verify-pypi-install tag-gated sin cambios
deuda: ninguna; cierre honesto = premisa refutada documentada
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1050 ===
Campaign ID: 9248d713-7ca8-422d-9ce1-cdad590f776a
Objetivo activo: FIND-1050: test cache_warming registrado y verde
Estado: completed
Última acción: Registrado [[test]]; 2 supuestos podridos corregidos (vector cero id 0; cache 10 no 11); review fresco CHANGES-REQUIRED solo por bookkeeping (codigo aprobado) y bookkeeping aplicado; verify_cmd del server exit 0 (265s).
Resultado: OK
Próxima acción: FIND-913 en curso inline (fix aplicado, tests de modulos afectados corriendo); luego FIND-241 y wave 2
Contrato: verificacion: cargo nextest -p vantadb --test cache_warming exit 0 (server verify passed, 9/9)
evidencia: review fresco confirmo 10 correcto contra src/cache_warmer.rs:293-309 y src/storage/engine/insert.rs:688-695
artefactos: Cargo.toml, tests/storage/cache_warming.rs, docs/dev/tasks/FIND-1050.md
invariantes: API publica intacta; engine no relajado
deuda: supuestos vacuous de otros 3 tests del fichero (hnsw_top_layer no testea warmup, cache_hit no mide cache, eviction vacuo) -> FIND aparte
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-913 ===
Campaign ID: 9248d713-7ca8-422d-9ce1-cdad590f776a
Objetivo activo: FIND-913: mojibake CP437 eliminado de src/
Estado: completed
Última acción: Ronda 1 CHANGES-REQUIRED (R1 cierre, R2 linea fuera de gate); R2 corregida (你好, detector universal 0) y verificada por ronda 2; R1 = este ACCEPT (mueve task file, fila se retira, avance registrado). Reviewer pidio re-invocacion para APPROVE final post-cierre.
Resultado: OK
Próxima acción: Tras este cierre: ronda 3 de confirmacion del reviewer sobre el estado post-cierre; luego FIND-241 (review en curso) y wave 2
Contrato: verificacion: check913.py exit 0 (0 lineas mojibake, roundtrip universal); cargo check -p vantadb --tests exit 0
evidencia:
  - claim: 116 lineas decodificadas, ninguna legitima tocada; evidencia: 115/115 del diff roundtrip validado por el reviewer + 1 linea R2; confianza: alta
artefactos: 12 ficheros src/, docs/dev/tasks/FIND-913.md
invariantes: solo texto (comentarios y 2 mensajes de assert)
deuda: ninguna
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-241 ===
Campaign ID: 9248d713-7ca8-422d-9ce1-cdad590f776a
Objetivo activo: FIND-241: wasm32 entra al gate de clippy
Estado: completed
Última acción: Gate agregado (e954b829c) y timeout 15->30 tras medir 180s frios del core (fa43f0cd3). Review: ronda 1 REQUEST CHANGES (timeout corto + bookkeeping), ronda 2 REQUEST CHANGES (20 seguia corto segun su medicion), fix exacto prescrito aplicado. verify_cmd clippy wasm32 passed (14s).
Resultado: OK
Próxima acción: FIND-1053 (implementada, falta commit+review) y FIND-1061/FIND-1059 en wave 2
Contrato: verificacion: cargo clippy -p vantadb-wasm --target wasm32-unknown-unknown -D warnings exit 0 (server verify passed); actionlint 0
evidencia:
  - claim: wasm32 sin gate y lint verde; evidencia: reviewer re-ejecuto ambos comandos exit 0 (warm y cold) y confirmo feature set exacto; confianza: alta
artefactos: .github/workflows/ci-rust.yml, docs/dev/tasks/FIND-241.md
invariantes: pasos de clippy existentes intactos; step aditivo
deuda: estimacion de duracion del job en CI (el step nunca corrio alli) - se ajustara con la primera corrida real
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1053 ===
Campaign ID: 9248d713-7ca8-422d-9ce1-cdad590f776a
Objetivo activo: FIND-1053: guard len==0 en AlignedBytes::zeroed
Estado: completed
Última acción: Guard + Drop skip + test (47cd5338d); review fresco APPROVE con red-team (ses_d93c0b723ffeJ4OpQvlWna1uhR); nit del test aplicado (ec366884c).
Resultado: OK
Próxima acción: FIND-1059 (bench baseline en curso) y FIND-1061 (patch listo)
Contrato: verificacion: nextest -E test(storage::vfile_mmap) 3 passed; clippy -D warnings 0; fmt 0; review fresh APPROVE
evidencia:
  - claim: from_raw_parts len 0 con dangling 4-alineado es sound y Drop skip no rompe B2b; evidencia: red-team del reviewer contra docs de std; confianza: alta
artefactos: src/storage/vfile_mmap.rs, docs/dev/tasks/FIND-1053.md
invariantes: len>0 sin cambios; grow_zeroed 0->8 cubierto
deuda: Miri no disponible en el host (declarada en la fila)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1059 ===
Campaign ID: 9248d713-7ca8-422d-9ce1-cdad590f776a
Objetivo activo: FIND-1059: HashSet de visitados reciclado del pool
Estado: completed
Última acción: Ronda 1 CHANGES-REQUIRED (test integracion, Regla 9, cierre) -> fixes 030bc6e57; ronda 2: codigo/tests aprobados, solo doc del delta p99 no reproducible -> corregido b8a1b5f97; con esa edicion el cierre procede.
Resultado: OK
Próxima acción: FIND-1061 (fixes de ronda 1 commiteados, confirmacion en curso) y cierre del plan
Contrato: verificacion: nextest -E test(test_search_nearest_returns_visited_set_to_pool) exit 0; 42/42 index::search
evidencia:
  - claim: la devolucion al pool ocurre y se reutiliza la capacidad; evidencia: test de integracion no vacuo + test del pool + canonical recall identico 0.9046; confianza: alta
  - claim: sin regresion de comportamiento; evidencia: recall@10 identico en la corrida canonica; confianza: alta
artefactos: src/index/search/{nearest,pool,tests}.rs, docs/dev/tasks/FIND-1059.md
invariantes: clear por capa intacto; pool acotado a MAX_POOL_CAPACITY
deuda: delta p99 no reproducible (ruido >2x) - documentado, no vendido como mejora
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1061 ===
Campaign ID: 9248d713-7ca8-422d-9ce1-cdad590f776a
Objetivo activo: FIND-1061: metricas del pool y del rate limiter
Estado: completed
Última acción: Ronda 1 CHANGES-REQUIRED (governor sin cubrir, review pre-rellenada, contador muerto, histograma sin test) -> a580d779a; ronda 2 APPROVE -> optional del inc acotado + nits en 6c08638fb.
Resultado: OK
Próxima acción: Ultima tarea del plan: cierre completo y archivo del plan 10/10
Contrato: verificacion: nextest --features server,prometheus -E test(connection_pool) 5 passed; check en default/server/server+prometheus 0; fmt 0; review ronda 2 APPROVE
evidencia:
  - claim: los contadores incrementan en ramas reales y el 429 cubre ambos productores; evidencia: tests no vacuos del contador y del histograma + revision fresca; confianza: alta
artefactos: src/metrics/core/registry.rs, src/connection_pool.rs, src/server/{middleware,router}.rs, docs/dev/tasks/FIND-1061.md
invariantes: sin labels (cardinalidad acotada); no-op sin feature; semantica de PoolError intacta
deuda: ninguna
Próxima tarea si completa: 
=== END RECITATION ===
~~~
