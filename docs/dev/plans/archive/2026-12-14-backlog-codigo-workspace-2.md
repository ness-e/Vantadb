---
title: "Plan de ejecución: backlog de código workspace 2 (20 tareas con Paso 0 verificado)"
kind: plan
status: completed
description: "Segundo lote de 20 tareas de código del workspace, cada una verificada por un subagente de Paso 0 (premisa medida, approach a reusar, riesgos y comando de verify). Waves ordenadas de más simple a más compleja; todas se ejecutan."
---

# Plan de Ejecución: backlog de código workspace 2 (20 tareas con Paso 0 verificado)

> **Campaign ID:** 10365a92-7ffd-420a-9a72-e0eb69b92c88
> **Inicio:** 2026-12-14
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-14) — filas `FIND-284`, `FIND-316`, `FIND-1051`, `FIND-1054`, `FIND-1044`, `FIND-529`, `FIND-403`, `FIND-980`, `FIND-266`, `FIND-189`, `FIND-215`, `FIND-704`, `FIND-1035`, `FIND-1052`, `FIND-1060`, `FIND-1056`, `FIND-1037`, `FIND-1046`, `FIND-494`, `FIND-1040` de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` · **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → base ci-cd-and-automation, doubt-driven-development, campaign-executor, progreso; skills de la sesión: spec-driven-development, writing-plans
> **Paso 0:** 20/20 tareas verificadas por subagente read-only (digests resumidos en cada bloque `Task N`; las premisas refutadas re-definen el alcance, nunca lo descartan).

> **Regla del lote (H-05):** el lote lo listó el usuario con el criterio «nada fuera del
> workspace»: cada fila es ✅ DO, ninguna requiere publicar, cuentas, servicios externos ni
> decisiones de terceros. Ningún DEFER/SKIP sin `Pregunta:` + `Respuesta:` literales del owner
> en la fila. Sin `SPEC.md` en el repo y con los contratos definidos en cada fila (más el
> digest de Paso 0): no se genera spec nueva.

## Norma transversal de referencias (aplica a TODAS las tareas)

Toda tarea de código de este plan lee, **antes de actuar**, `.opencode/references/clean-code-clean-architecture.md` (mínimo el **Apéndice V**: mapa de capas, severidades, stuttering) y **cierra exigiendo `/cleanCA`** sobre el scope tocado. Es la norma Clean del repo, no una referencia opcional.

Además, cada tarea carga las references de su tipo. Inventario de `.opencode/references/` (24 ficheros) y a quién sirve cada una:

| Reference | Quién la usa |
|---|---|
| `definition-of-done.md` · `task-system.md` · `skills-engineering.md` | **Siempre** (todo agente, toda tarea) |
| `clean-code-clean-architecture.md` | **Siempre en tareas de código** (Apéndice V mínimo; completo al auditar/implementar) |
| `mcp-tools.md` · `backlog-format.md` | **Siempre al usar tools MCP / al cerrar** (consultar, no leer enteras) |
| `security-checklist.md` · `floor-guard.md` | `vanta-audit` (y `vanta-worker` si toca auth/FFI/server) |
| `testing-patterns.md` · `test-suite.md` | `vanta-worker`, `vanta-engine`, `vanta-chaos`, `vanta-review` |
| `performance-checklist.md` · `observability-checklist.md` | `vanta-tuner`, `vanta-engine` |
| `orchestration-patterns.md` | `vanta-arch`, `vanta-lead`, `vanta-review`, `vanta-harness` |
| `architecture.md` · `build-system.md` · `dev-tools.md` | `vanta-arch`, `vanta-engine`, `vanta-worker`, `vanta-lead` (según área tocada) |
| `python-sdk.md` | `vanta-worker` (bindings), `vanta-docs` |
| `ship-runbook.md` | `vanta-lead` (`/ship`, `/rollback`) |
| `research-modules.md` | `vanta-research` |
| `understand-anything.md` | `vanta-research`, `vanta-docs`, `vanta-arch` |
| `ocr-review.md` | cierres del pipeline y `vanta-review` |
| `accessibility-checklist.md` · `frontend-web.md` | carril frontend (worktree `develop-desktop`) |
| `REFERENCE-SYNTHESIS.md` | `vanta-harness` (índice/síntesis del corpus) |

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 20 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 0 incógnitas abiertas (Paso 0 resuelto en las 20) · ⬇️ downhill = 20 tareas

**Waves:** 0 = quick wins sin solape · 1 = siguiente tanda (incluye fjall y MCP) · 2 = WAL/allocator/contrato de modelos · 3 = WAL profundo y CI · 4 = concurrencia de índices · 5 = cierre de formato del índice. Orden por recursos compartidos: un solo escritor por fichero dentro de una wave (`FIND-1054`/`FIND-1056` en fjall_backend.rs, `FIND-189`/`FIND-1035` en wal.rs, `FIND-1046`/`FIND-494` en index/graph/core.rs → waves distintas).

**Checkpoints:** tras wave 1 → gates mecánicos de las filas cerradas (rg, tests acotados); tras wave 3 → `dev-tools/verify_changed.ps1` + suite WAL; cierre del plan → `dev-tools/verify.ps1` antes de archivar.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-284 | 0 | `src/sdk/api/memory.rs` | — | `put_batch` conserva el invariante anti-deadlock DUR-03 con medición `canonical_p99` sin regresión | `docs/dev/tasks/FIND-284.md` | 1d | 🟢 2-4h | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-316 | 0 | `src/parser/grammar.rs` · `src/physical_plan/aggregate.rs` · `src/query.rs` | — | `AVG/MIN/MAX/HAVING`, `GROUP BY` multi-campo y paginación de grupos con tests y rechazos loud coherentes | `docs/dev/tasks/FIND-316.md` | 1d | 🟢 2-4h | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-1051 | 0 | `tests/security.rs` · `tests/security/security_audit.rs` | — | cada aserción tautológica pina un contrato falsable (`Err` exacto u `Ok` con invariante) | `docs/dev/tasks/FIND-1051.md` | 1d | 🟡 2-4h | 🟡 Media | 🟦 | ✅ COMPLETED |
| FIND-1044 | 0 | `src/server/middleware.rs` · `src/server/state.rs` | — | sin credenciales el server no sirve requests (salvo flag dev explícito) y un `service-id` no registrado no autentica | `docs/dev/tasks/FIND-1044.md` | 1d | 🟡 4-8h | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-1054 | 1 | `src/backends/fjall_backend.rs` | — | un panic dentro del bloque `unsafe` restaura el slot (RAII) y un test con failpoint lo demuestra | `docs/dev/tasks/FIND-1054.md` | 1d | 🟢 4-6h | 🟡 Media | 🟧 | ✅ COMPLETED |
| FIND-529 | 1 | `src/parser/mod.rs` (tests) · `tests/fuzz_proptest.rs` | — | el contrato loud de `WHERE` mal formado queda pineado a nivel `parse_statement` y (opcional) property test de no-panic | `docs/dev/tasks/FIND-529.md` | 1d | 🟡 1d | 🟡 Media | 🟦 | ✅ COMPLETED |
| FIND-403 | 1 | `src/tui` · `src/utils` · `src/shred` · `src/skills` (tests) | feature `tui` para el REPL | hay tests externos de la lógica pura de `utils` y del REPL de `tui`; humo donde ya hay inline | `docs/dev/tasks/FIND-403.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-980 | 1 | `release-manifest.json` · `scripts/verify-release.ps1` · `scripts/docs/sync-workspace-version.mjs` | — | los 3 gates miran lo que anuncian, con negativo sembrado por instancia | `docs/dev/tasks/FIND-980.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-266 | 1 | `vantadb-mcp/src/handlers/tools.rs` · `src/sdk/api/memory.rs` · `src/wal_sharded.rs` | — | la tool MCP `wal_verify` da el mismo veredicto que `vanta-cli verify`, con smoke de cadena limpia y corrompida | `docs/dev/tasks/FIND-266.md` | 1d | 🟡 1d | 🟡 P2 | 🟨 | ✅ COMPLETED |
| FIND-1056 | 2 | `src/backends/fjall_backend.rs` | — | `scan` no retiene el `RwLock` mientras materializa (snapshot clonado del keyspace) | `docs/dev/tasks/FIND-1056.md` | 1d | 🟢 1-2d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-189 | 2 | `src/wal.rs` · `benches/wal_throughput.rs` | — | el coste del hash-chain queda aislado con A/B medido y sin opt-out silencioso | `docs/dev/tasks/FIND-189.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-215 | 2 | `Cargo.toml` · `benches/canonical_p99.rs` | — | la decisión del allocator default queda documentada con medición `canonical_p99` (o se mantiene opt-in con números) | `docs/dev/tasks/FIND-215.md` | 3d | 🟡 1-2d | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-704 | 2 | `src/config.rs` · `src/llm.rs` · `src/embedding_health.rs` · `vantadb-mcp/src/handlers/tools.rs` | — | una sola `resolve_model_location` con precedencia documentada, consumida por todas las copias | `docs/dev/tasks/FIND-704.md` | 1d | 🟡 1-2d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-1035 | 3 | `src/wal.rs` · `src/storage/engine/maintenance.rs` · `src/sdk/builder.rs` | — | `engine.flush()` fsyncea el WAL antes del checkpoint y `WalWriter` sincroniza en `Drop` | `docs/dev/tasks/FIND-1035.md` | 1d | 🟠 1-2d | 🟠 Alta | 🟨 | ✅ COMPLETED |
| FIND-1052 | 3 | `src/wal_sharded.rs` | — | la política de recovery cross-shard es explícita y testeada (abort documentado o salvage opt-in), nunca replay tras hueco | `docs/dev/tasks/FIND-1052.md` | 1d | 🟢 1-2d | 🟢 Baja | 🟧 | ✅ COMPLETED |
| FIND-1060 | 3 | `src/storage/engine/insert.rs` | — | los clones completos evitables por insert eliminados, con `canonical_p99` before/after | `docs/dev/tasks/FIND-1060.md` | 2d | 🟢 1-2d | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-1037 | 3 | `.github/workflows/ci-rust.yml` (guard Tests Executed) | — | el guard exige un conteo mínimo por suite desde junit y falla si el artifact falta o está vacío | `docs/dev/tasks/FIND-1037.md` | 1d | 🟠 1-2d | 🟠 Alta | 🟨 | ✅ COMPLETED |
| FIND-1046 | 4 | `src/index/graph/core.rs` · `src/index/search/alternate.rs` · `src/index/serialize` | — | `search` no espera al rebuild (`ArcSwap` con snapshot atómico) y el test AUDREP-09 sigue verde | `docs/dev/tasks/FIND-1046.md` | 3d | 🟠 2-3d | 🟡 Media | 🟧 | ✅ COMPLETED |
| FIND-1040 | 4 | `src/index/neighbor_index.rs` · `src/storage/engine/delete.rs` · `src/storage/engine/txn.rs` | — | el índice inverso borra en O(grado) y su consistencia queda cubierta por property test | `docs/dev/tasks/FIND-1040.md` | 3d | 🟠 2-4d | 🟠 Alta | 🟧 | ✅ COMPLETED |
| FIND-494 | 5 | `src/index/graph/core.rs` · `src/index/serialize` | — | la dimensión se persiste en el formato con compat v8 y se lee sin barrido al reabrir | `docs/dev/tasks/FIND-494.md` | 3d | 🟡 2-3d | 🟡 Media | 🟨 | ✅ COMPLETED |

### Task 1: FIND-284 - angostar la sección crítica de put_batch (DUR-03)

- **Verificación real:** ✅ CÓDIGO-REAL — `put_batch_inner` en `src/sdk/api/memory.rs:1972`, `_batch_guard = self.purge_lock.write()` en `:2041`, guard vivo hasta el fin de la fn; comentario DUR-03 en `:2032-2040`. Las líneas de la fila (`:1486/:1542/:1533-1541`) están desfasadas.
- **Medición:** `rg -n "fn put_batch_inner|_batch_guard" src/sdk/api/memory.rs` → `:1972` / `:2041`
- **Gate Justificación:** la sección crítica sigue ancha y por decisión (DUR-03 evita el deadlock de la variante con read-guard); cualquier angostamiento debe preservar el invariante y medirse (Regla 9).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (throughput de group-commit) · appetite 1d alcanza · es ahora (wave 0).
- **Top 3 riesgos:** 1. `purge_lock` no figura en el orden global de locks documentado (`concurrency-async.md:52-61`) · 2. invertir el orden `purge_lock → insert_lock` = deadlock · 3. el split ya deadlockeó una vez (MEMG-11 r2).
- **Pre-mortem:** se angosta y reaparece el deadlock de purga inline bajo read-guard; el bench no captura la regresión de p99 por el SLOW conocido de `put_batch`.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (test de deadlock existente verde + p99 medido) · Commit ✅ · Release N/A (sin publish)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | deadlock al mover el lock | test `put_batch_mixed_live_and_expired_upserts_do_not_deadlock` (timeout 30 s) antes/después | verify de la tarea |
  | 🟡×🟡 | regresión de throughput | `cargo bench -p vantadb --bench canonical_p99` before/after | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Digest: el `*_locked` split del fichero es el approach a reusar (`resolve_existing_for_write_locked:2072`); `insert_one_internal:1603` repite el write-guard → el invariante debe preservarse en ambos paths. Sibling: FIND-1039.

### Task 2: FIND-316 - agregaciones avanzadas IQL (AVG/MIN/MAX/HAVING, multi-GROUP BY, paginación)

- **Verificación real:** ✅ CÓDIGO-REAL — hoy existen `COUNT(*)`, `COUNT(field)`, `SUM(field)` + `GROUP BY` single-field; `AggregateFunc` en `src/query.rs:208-215`; multi-field rechazado `grammar.rs:760-765`; LIMIT/OFFSET sobre grupos `:804-809`; AS OF + agregación `:798-803`.
- **Medición:** `rg -n 'AVG|MIN|MAX|HAVING' src/query.rs src/parser/grammar.rs` → solo rechazos loud, ninguna variante implementada
- **Gate Justificación:** feature-add aditiva sobre base entregada (WIRE-13), sin breaking; contrato definido en la fila + IQL.md §Aggregations.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (queries analíticas) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. orden de grupos para paginar (`FieldValue` sin `Ord`) · 2. semántica de NULLs en AVG/MIN/MAX · 3. LIMIT aplicado al input en vez de al output.
- **Pre-mortem:** AVG divide por cero con grupos nulos; HAVING se evalúa antes del aggregate; AS OF queda no-op silencioso sobre filas sintéticas.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | NULL semantics inconsistente | tabla de casos SQL (null ignorado, AVG vacío → null) en tests | verify |
  | 🟢×🟠 | paginación desordenada | orden first-seen existente documentado | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Reusar `Accumulator` (`physical_plan/aggregate.rs:54-123`), `output_name()` (`query.rs:217-227`) y el operador blocking con caps (1M grupos / bytes). Tests existentes: `aggregate.rs:247-562`, `parser/mod.rs:1772-1935`, `executor.rs:2925-3142`.

### Task 3: FIND-1051 - aserciones tautológicas en tests de seguridad

- **Verificación real:** ✅ CÓDIGO-REAL — 12 tautologías `A || !A` sobre `Result` (0 falsos positivos): 9 en `tests/security.rs` (`:104,118,142,161,178,339,546,575,678`) y 3 en `tests/security/security_audit.rs` (`:59,238,294`).
- **Medición:** `rg -n 'is_ok\(\) *\|\|.*is_err\(\)|is_err\(\) *\|\|.*is_ok\(\)' tests/security.rs tests/security/security_audit.rs` → 12
- **Gate Justificación:** tests que no pueden fallar no prueban nada; pinar el contrato real es cambio acotado y verificable.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (falsa cobertura de seguridad) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. al endurecer quedan rojos si la realidad no es la esperada (`:575` NaN sin validación) · 2. pinar el valor observado por accidente en vez del contrato · 3. límites de payload confundidos con límites de key.
- **Pre-mortem:** se pina `Ok` donde el contrato correcto era `Err`; un test rojo se "arregla" relajando la aserción de nuevo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | pin accidental del comportamiento actual | cada test se corre una vez y se decide contrato (no valor observado) | verify |
  | 🟢×🟠 | caso NaN sin validación | decidir contrato (validar y Err, u Ok con scores finitos) en el task file | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Verify: `cargo nextest run -p vantadb -E 'binary(security) or binary(security_audit)'` → 11 funciones / 12 aserciones. Extras fuera de scope: `vantadb/wasm/tests/wasm_tests.rs:1765`, `src/storage/engine/tests/ops.rs:55`.

### Task 4: FIND-1044 - auth fail-open y service-id sin registro

- **Verificación real:** ✅ CÓDIGO-REAL — `middleware.rs:73-80`: sin `api_key` ni `jwt_secret` hace `next.run(req)` tras un warn por request; `x-vanta-service-id` se acepta sin validar (`state.rs:612-623`; la fila citaba `597-608`, desfasado). Ya existen `require_auth` y `allow_insecure` (`bootstrap.rs:48-87`).
- **Medición:** `rg -n 'return next.run' src/server/middleware.rs` → `:73-80`
- **Gate Justificación:** fail-open silencioso en loopback es un agujero real de seguridad; fix acotado con flags existentes.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (seguridad) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. romper dev local y tests que corren sin key · 2. el burst del rate limiter depende de `auth_active` (`router.rs:330`) · 3. el proxy HTTP local de MCP 401ea si el server pasa a fail-closed.
- **Pre-mortem:** fail-closed naive rompe la suite y se "arregla" desactivándolo; validar service-id rompe los tests L2 existentes.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | rompe tests/dev sin credenciales | reusar `allow_insecure` como flag dev explícito; correr `auth_tests` (22/22 baseline) | verify |
  | 🟢×🟡 | service-id rompe L2 tests | default compatible documentado | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Verify: `cargo nextest run --profile audit -p vantadb --features server -E 'test(auth_tests) + test(rbac_namespace) + test(request_id) + test(server_auth_rotation)'`. Sin task files hermanos de auth en `complete/`.

### Task 5: FIND-1054 - restauración del slot fjall solo en el camino feliz

- **Verificación real:** ✅ CÓDIGO-REAL con premisa re-definida — los 4 brazos `Err` SÍ restauran (`restore_or_panic!`, `fjall_backend.rs:620-638`); el hueco real es **unwinding**: un panic entre `ptr::read` (`:615`) y `ptr::write` (`:628`) deja el storage no inicializado y, sin poison en parking_lot, el próximo read o el Drop es doble free (**UB**). El SAFETY `:604-612` solo cubre error arms.
- **Medición:** `rg -n 'restore_or_panic|ptr::read|ptr::write' src/backends/fjall_backend.rs` → `:615`, `:628`, `:708`, macro `:620-638`
- **Gate Justificación:** UB real demostrable con failpoint; fix acotado con patrón RAII ya usado en el repo.
- **Gate Result:** ✅ DO (alcance re-definido: unwinding, no error arms)
- **Shape Up:** problema correcto (UB) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. el guard RAII debe reabrir el path en Drop si está armado · 2. `abort()` del restore final es DoS, no UB, y no es testeable in-process · 3. Miri no puede correr fjall (I/O real).
- **Pre-mortem:** el guard se desarma antes de tiempo; el test con failpoint no se puede forzar hoy (bloqueante de tmp falla antes).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | guard mal armado deja UB | test `fail::cfg("fjall_compact_after_read","1*panic")` + catch_unwind + put/get/flush/drop | verify |
  | 🟢×🟡 | abort en brazo final | documentar como DoS aceptado | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Approach: guard RAII `slot/armed/commit` (patrón `PrefetchGuard`, `get.rs:52-62`) o `RwLock<Option<FjallInner>>` sin unsafe (más diff). Verify: `cargo nextest run --profile audit -p vantadb --features failpoints --lib -E 'test(backends::fjall)'`; gate normal sin failpoints (18 tests hoy).

### Task 6: FIND-529 - tests del parser que fijan silent-drops

- **Verificación real:** ✅ CÓDIGO-REAL con premisa re-definida — el contrato loud de `WHERE` mal formado YA existe y está testeado (`src/parser/mod.rs:1952-1977`, trailing `:2000-2016`); el parser ya no descarta (`parse_where_clause` → `Err::Failure` posicionado, `grammar.rs:243-278`; `reject_trailing_input` `:877-886`). Restos reales: asserts a nivel `parse_query` que fijan el descarte (`:779`, `:827`) y ausencia de property/fuzz test de IQL (`proptest` ya es dev-dep).
- **Medición:** `rg -n 'remaining.trim|extra_stuff' src/parser/mod.rs` → `:779`, `:827`
- **Gate Justificación:** cobertura contractual parcial; lo que falta es acotado y barato.
- **Gate Result:** ✅ DO (alcance re-definido)
- **Shape Up:** problema correcto (fijar el contrato correcto) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. cambiar `:779/:827` a `is_err()` choca con el diseño nom de `parse_query` (devuelve `rest`) · 2. el gate debe ir a nivel `parse_statement` · 3. alias documentado `FROM Doc garbage` es válido a propósito.
- **Pre-mortem:** se endurece `parse_query` y se rompen subqueries; un proptest nuevo flakea por profundidad.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | rompe tests de parse_query | gate a nivel statement, no cambiar la semántica de parse_query | verify |
  | 🟢×🟡 | proptest flaky | caso acotado (no-panic + profundidad) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Verify: `cargo nextest run --profile audit -p vantadb --lib parser` + `--test parser`. Tests existentes que podrían cambiar: `test_parse_query_extra_tokens_remain`, `test_parse_query_profile_invalid_mode_unconsumed`, `test_parse_statement_keeps_the_documented_alias`.

### Task 7: FIND-403 - módulos sin referencia desde la suite de tests

- **Verificación real:** ✅ CÓDIGO-REAL con premisa parcialmente re-definida — re-medido: `tui` 0 refs en `tests/` (único realmente sin cobertura externa; inline 17), `utils` 4, `shred` 0 externas pero 31 inline, `skills` 0 externas pero 15 inline (+ usos en `vantadb-mcp/tests/skills_tests.rs` y `vantadb-server/tests/e2e.rs`). `docs/dev/avance/activo/core-engine.md:1272-1273` ya lo declara parcialmente invalidado.
- **Medición:** `rg -c 'tui::' tests` → 0; `rg -c 'utils::' tests` → 4
- **Gate Justificación:** cobertura de producción testeable barato para `utils` y REPL; el resto ya tiene inline.
- **Gate Result:** ✅ DO (alcance re-definido)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. `tui` está feature-gated (`Cargo.toml:198`): el test debe correr con `--features tui` · 2. nada de `ratatui::init`/raw mode en tests · 3. `shred` requiere fixture de backend/partición.
- **Pre-mortem:** el test de tui no compila en default y se silencia con cfg, perdiendo valor; el humo de shred necesita demasiado fixture.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | test tui no compila en default | `--features tui` explícito en el comando de verify | verify |
  | 🟢×🟡 | fixture shred pesado | motor in-memory |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Prioridad de lógica pura: `utils` (`env_chain`, `token_jaccard_similarity`, `normalize_content`, `confidence_metrics`), REPL de `tui` (`repl.rs`, harness `inmemory_engine(read_only)` ya existe), humo `shred` (`filter_verdict`), humo `skills` (patrón `vantadb-mcp/tests/skills_tests.rs`).

### Task 8: FIND-980 - gates que miran menos de lo que anuncian

- **Verificación real:** ✅ CÓDIGO-REAL (3/3 instancias) — (1) `release-manifest.json:76-85` declara 2 `documented_only` vs **13** crates `publish = false` hoy, y ningún gate cruza manifest contra realidad; (2) `verify-release.ps1:126-131` solo chequea presencia de los `.sha256`, el contenido solo en `-Smoke` para la plataforma del runner; (3) `sync-workspace-version.mjs:291-303` lee solo `lock.version` y `packages[""]`, ignora las 4 entradas linkadas.
- **Medición:** `rg -n 'documented_only' release-manifest.json` → 2 filas; `rg -n 'nodeLockOwnVersions' scripts/docs/sync-workspace-version.mjs` → `:291-303`
- **Gate Justificación:** gates que no gatean dan falsa confianza en release; los 3 fixes son offline y verificables con negativos sembrados.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora (release).
- **Top 3 riesgos:** 1. falsos positivos si un crate `publish=false` se publica por otra vía → arrancar warn-only · 2. descargas extra en release-verify (rate limit) · 3. `npm install/prune` reescribe entradas extraneous del lock.
- **Pre-mortem:** el assert del manifest bloquea un release legítimo; el check del lock se rompe cuando npm regenera.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (gate nuevo; el SBOM/asset nace en la próxima release)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | gate nuevo bloquea release | warn-only primero, negativo sembrado decide | verify |
  | 🟢×🟡 | lock reescrito por npm | documentar y tolerar entradas extraneous | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Consumidores del sync: `release-verify.yml:46`, `release.yml:140-152`, `docs-gates.yml:352-359`, `.githooks/pre-push`. Hermano que lo demostró: FIND-979. Verify: `--self-test`, `--check`, `verify-release -FixtureAssets` offline.

### Task 9: FIND-266 - MCP sin verify del WAL hash-chain

- **Verificación real:** ✅ CÓDIGO-REAL — no existe tool MCP que verifique la cadena WAL (`rg 'wal_verify|verify_wal' vantadb-mcp/src` → 0); el certificado cita `verify_command: "vanta-cli verify"` (`attestation.rs:172`) y la descripción de `memory_verify_certificate` lo declara (`tools.rs:202`). El CLI sí lo ejecuta (`cli_handlers/wal.rs:286`).
- **Medición:** `rg -n 'wal_verify' vantadb-mcp/src` → 0 hits
- **Gate Justificación:** un agente no puede cerrar el loop del certificado; fix aditivo (tool read-only + función SDK pública).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. `verify_wal_file`/`verify_shards` son `pub(crate)` gated por `cli` y MCP no compila esa feature → hace falta función pública del SDK con report `Serialize` · 2. DB viva: tail a medias se reporta `IncompleteTail` (no tamper) → documentar · 3. conteos de tools pinneados en tests/docs → actualizar todos.
- **Pre-mortem:** se duplica la lógica de verificación en MCP en vez de reusar el core; el output crece sin cota.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | duplicar el verify | exponer `Embedded::verify_wal_chain()` y wrapper fino | verify |
  | 🟡×🟡 | conteos de tools desactualizados | rg de conteos en tests/MCP.md y actualizarlos | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Reusar `wal_sharded::verify_shards` (`:350`) desde una función pública del SDK junto a `verify_purge_certificate` (`sdk/api/memory.rs:2684`). Harness: `write_chain_wal` (`wal.rs:3276-3282`) para cadena limpia/tampered; MCP nuevo `tests/test_wal_verify.rs` espejo de `test_verify_export_integrity.rs`.

### Task 10: FIND-1056 - scan materializa la partición bajo el RwLock

- **Verificación real:** ✅ CÓDIGO-REAL — `fjall_backend.rs:415-426`: `scan()` toma `self.inner.read()` (`:416`) y copia la partición entera a un `Vec` (`:418-425`); `scan_prefix_iter` igual (`:428-458`). El read lock no excluye put/get (también read), pero cuando `compact()` encola su write guard, todo el backend queda detrás del scan largo.
- **Medición:** `rg -n 'fn scan|self.inner.read' src/backends/fjall_backend.rs` → `:415-426`, `:173`
- **Gate Justificación:** un scan de ~0,9 GB por `SELECT *` sobre 100k nodos retiene el lock; el fix es local y semánticamente conservador.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. si se suelta el lock, el scan puede leer pre-`compact` (stale) durante el swap · 2. Windows: `compact` borra/renombra el dir viejo y un iterador vivo mantiene handles SST → «Acceso denegado» · 3. callers que necesitan narrativa completa.
- **Pre-mortem:** soltar el lock cambia la semántica de snapshot sin documentarlo; el iterador clonado no es Send y rompe un caller async.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | stale pre-compact | documentar semántica; reintento en compact | verify |
  | 🟢×🟠 | handle Windows | chunks que sueltan el iterador entre lotes | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `fjall::Keyspace` es `Clone` y sus iteradores retienen `SnapshotNonce`: clonar bajo guard, soltar, iterar. Tests existentes: `test_fjall_scan` (:845-851), `test_fjall_scan_prefix` (:863-884).

### Task 11: FIND-189 - coste del hash-chain en rutas buffered

- **Verificación real:** ✅ CÓDIGO-REAL con matices — `chain_hash` (`wal.rs:201-214`) se llama en `append` (`:1015`) y `batch_append` (`:1072`); v4 cifrado `:693-708`. `sha2 0.10` ya detecta SHA-NI en runtime (`cpufeatures`): no hay optimización disponible ahí; 0 hits de `blake3`/`compress256`. El bench actual mide append completo, no aísla el hash.
- **Medición:** `rg -n 'chain_hash' src/wal.rs` → `:201-214`, `:1015`, `:1072`
- **Gate Justificación:** el número de la fila no es reproducible sin A/B; la política anti-bypass exige no desactivar el chain.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (perf medible) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. cambiar digest (BLAKE3) rompe `vanta-cli verify` y recibos existentes → rechazado salvo migración · 2. la ganancia real es marginal (SHA-NI ya activo) · 3. medir mal (celda `always` dominada por fsync).
- **Pre-mortem:** se "optimiza" sin A/B y se rompe la verificación legacy; el cambio no mueve el número.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | incompat del chain | verificar WAL pre-cambio con `vanta-cli verify` (byte-identidad) | verify |
  | 🟡×🟡 | ganancia nula | A/B con criterion antes de tocar | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Alternativas: (1) hashear el frame contiguo en un `update` (4 → 1), (2) BLAKE3 (rechazada por formato salvo migración), (3) coalescing por lote (el chain es secuencial: solo amortiza updates). Medición: `cargo bench -p vantadb --bench wal_throughput -- --save-baseline before` y después `--baseline before` sobre `periodic|never/batch_1` y `batch_100`. Golden de `record_hash` en `wal.rs:3557,3605`.

### Task 12: FIND-215 - allocator default y medición

- **Verificación real:** ✅ CÓDIGO-REAL con matiz crítico — features opt-in (`Cargo.toml:168-169`, deps `:200-210`), default sin allocator (`:156`), exclusividad solo por `cfg` (no `compile_error!`), binarios publicados ya eligen por OS (`release-binaries.yml:117-126`), y `rg -i 'jemalloc|mimalloc' BENCHMARKS.md` → **0 números**. Matiz: `#[global_allocator]` vive solo en binarios → `cargo bench --features jemalloc` NO cambia el allocator del bench.
- **Medición:** `rg -i 'jemalloc|mimalloc' docs/user/operations/BENCHMARKS.md` → 0
- **Gate Justificación:** decisión pendiente con evidencia faltante; la medición es posible en este host (dataset glove-100 presente).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d (bench ~30 min por variante) · es ahora.
- **Top 3 riesgos:** 1. el bench enlaza la lib, no el bin → hay que medir en el binario o añadir el allocator al harness (parte explícita de la tarea) · 2. ~1 h de bench + compilación · 3. un default global obliga a todos los consumidores a compilar el allocator.
- **Pre-mortem:** se mide el allocator equivocado y se decide con números inválidos; un default global rompe consumidores.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | medir allocator equivocado | allocator en el harness del bench o medir el binario | verify |
  | 🟡×🟡 | decisión sin números | criterio escrito: adoptar en default solo con p99 ≥10% mejor en ≥3 corridas y recall igual | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Baseline canónico sin allocator: `BENCHMARKS.md:515` (insert 176.3 s · search p99 1.4446 ms · recall@10 0.9046, Windows dev, `-j 1`). Recomendación de cierre esperada: mantener opt-in y documentar.

### Task 13: FIND-704 - contrato único de ubicación del modelo local

- **Verificación real:** ✅ CÓDIGO-REAL en esencia, con una parte refutada — 5 raíces reales: R1 resuelta cwd→exe→`~/.vantadb` (`config.rs:637`), R2 cwd crudo (`config.rs:586`, `llm.rs:890/920`), R3 `~/.vantadb`, R4 `CARGO_MANIFEST_DIR` (MCP `tools.rs:5155`), R5 cadena del dylib ORT (`llm.rs:727`, copia literal `embedding_health.rs:463`). **HF cache refutado** (0 matches).
- **Medición:** `rg -n 'fn resolve_local_model_path|fn model_path_candidates|fn resolve_ort_dylib_path' src/config.rs src/llm.rs src/embedding_health.rs` → 5 funciones, 3+ raíces
- **Gate Justificación:** múltiples respuestas a la misma pregunta = modelos cargados distintos según el path de entrada; contrato único acotado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. cambiar la precedencia cambia qué modelo carga en instalaciones existentes · 2. tests que asumen raíz cwd · 3. Windows `HOME` vs `USERPROFILE` (FIND-751).
- **Pre-mortem:** el contrato nuevo rompe descargas existentes y se revierte; la copia de MCP sigue divergiendo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | cambia modelo cargado | tabla de precedencia por caso en tests + strict/lenient | verify |
  | 🟢×🟡 | casos Windows | tests con env aislado (patrón config.rs:3466) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Contrato propuesto: `ModelLocation { Resolved | ConfiguredMissing | Unset }`, precedencia absoluta→tal cual; relativa→cwd, exe dir, `~/.vantadb` (primer existente); discovery solo en Unset. MCP importa la función y borra su copia. Verify: `cargo nextest run --features embed-local -p vantadb --lib model_location` + `-p vantadb-mcp --features embed-local`.

### Task 14: FIND-1035 - flush/close no fsyncan el WAL

- **Verificación real:** ✅ CÓDIGO-REAL — `flush_locked` (`maintenance.rs:57-101`) nunca toca el WAL; `ShardedWal::flush_all` existe pero `#[allow(dead_code)]` (`wal_sharded.rs:689-694`); `WalWriter` sin `Drop` (0 impls en `src/wal.rs`); `Embedded::close` llama `flush()` y suelta el handle → `BufWriter` vuelca a page cache sin fsync. El `checkpoint_seq` puede avanzar sobre registros no fsyncados → pérdida tras corte. FIND-1045 agrandó la ventana.
- **Medición:** `rg -n 'fn flush_locked|impl Drop' src/storage/engine/maintenance.rs src/wal.rs` → flush en `:57-101`, 0 Drop
- **Gate Justificación:** pérdida de datos confirmada en el camino normal de cierre; fix pequeño reusando métodos existentes.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (durabilidad) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. fsync de más en cada flush (coste) · 2. Drop no puede fallar → solo warn · 3. los crash tests actuales usan SIGKILL (no descartan page cache) y no detectan el bug.
- **Pre-mortem:** doble fsync por flush_all + Drop; el checkpoint sigue avanzando antes del fsync.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | orden checkpoint/fsync incorrecto | fsync antes de leer `current_wal_seq` (`maintenance.rs:84`) + failpoint `wal_sync_fail` | verify |
  | 🟢×🟡 | fsync doble | flag `records_since_sync` | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix: `wal.flush_all()?` bajo `insert_lock` antes del checkpoint + `impl Drop for WalWriter` con sync condicional. Docs: `DURABILITY_GUARANTEES.md` §3/§5 prometen más de lo que hace hoy el diagrama (omite el WAL).

### Task 15: FIND-1052 - recovery cross-shard todo-o-nada

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — `verify_shard_counts` (`wal_sharded.rs:82-107`) hace fallar todo el open (`init.rs:786-790`); el abort es no destructivo (replay después) y la recuperación por shard ya existe (`wal.rs:2340-2434` scan-forward). Pero el guard no detecta todo truncado: `[5,4]` se acepta → replay corto silencioso.
- **Medición:** `rg -n 'fn verify_shard_counts' src/wal_sharded.rs` → `:82-107`
- **Gate Justificación:** la política (abort documentado vs salvage opt-in) es una decisión de producto durable, no un bug trivial; salvage ya existe y está testeado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. replay tras hueco reordena/salta registros (`global_seq = shard + N*local_pos`) → **nunca** · 2. el salvage puede perder datos (quarantine + warn) · 3. `checkpoint_seq` vs prefijo coherente: bytes ya aplicados descartados.
- **Pre-mortem:** el auto-salvage se activa por default y oculta pérdida; se "arregla" aceptando la unión de shards.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | replay tras hueco | regla explícita: abort default; salvage opt-in con quarantine | verify |
  | 🟢×🟡 | salvage descarta bytes aplicados | documentar interacción con checkpoint | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Entregable: política documentada en `DURABILITY_GUARANTEES.md` (hoy no menciona el abort cross-shard) + test que pinee el replay corto actual (para que un cambio sea deliberado) + salvage opt-in si se decide. Harness: truncar medio registro (patrón `wal_sharded.rs:1805-1825`), `tests/chaos_migration.rs:266-304`.

### Task 16: FIND-1060 - clones de UnifiedNode por insert

- **Verificación real:** ✅ CÓDIGO-REAL con premisa re-definida — las líneas de la fila están desfasadas; hoy en la ruta no-txn: 1 clone completo para el WAL (`insert.rs:216`), 4 parciales (`:637-638` relational+edges, `:659-660` bitset+vector), y otros solo condicionales (`:176` txn, `:373` batch, `:695` tier Hot). No son «3 clones completos».
- **Medición:** `rg -n 'clone\(\)' src/storage/engine/insert.rs` → `:176, :216, :373, :499, :637-638, :659-660, :695`
- **Gate Justificación:** los parciales evitables son un win medible sin cambiar el formato WAL; los completos no valen su riesgo.
- **Gate Result:** ✅ DO (alcance re-definido)
- **Shape Up:** problema correcto · appetite 2d · es ahora.
- **Top 3 riesgos:** 1. cambiar `WalRecord` rompe replay de WAL viejo → no tocar el completo · 2. alterar el orden WAL→vstore→KV · 3. Regla 9: sin medición no hay claim.
- **Pre-mortem:** se persigue el clone del WAL y se rompe compat; la medición no muestra ganancia.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | rompe formato WAL | dejar el clone del WAL, solo serialización prestada en los parciales | verify |
  | 🟡×🟡 | sin ganancia | `canonical_p99 insert_100k_glove100d` before/after | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix priorizado: serializar un struct prestado en `:637-638`/`:473-474`; `Arc<UnifiedNode>` en el volatile `:695` (ya documentado como diferido en `:696-700`); documentar que el clone del WAL es del contrato. Baseline: insert 176.3 s/100k GloVe-100d.

### Task 17: FIND-1037 - el guard de tests no mira conteos

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — el guard solo lee `needs.*.result` (`ci-rust.yml:1133-1140`, bucle `:1205-1231`); `failure` cuenta como ejecutado y `rust-scope=false` sale antes. Una suite vaciada del todo suele quedar roja por nextest (`--no-tests=auto` → exit 4, `:925-928`), pero siguen verdes: el vaciado parcial (default-filter excluye 51 binarios), un filtro que mata un módulo, y `NEXTEST_NO_TESTS=pass` (las 3 suites required no llevan `--no-tests=fail` explícito). `junit.xml` ya se produce (`nextest.toml:118-122`) pero el artifact se sube solo `if: failure()` (`:952-958`, `:995-1001`, `:1045-1051`).
- **Medición:** `rg -n 'needs\.\*\.result|junit' .github/workflows/ci-rust.yml` → guard sin junit; uploads con `if: failure()`
- **Gate Justificación:** el conteo ya se produce: el fix es subirlo con `always()` y exigir mínimos por suite; reglas estáticas FIND-794 también aplicables.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (un required que puede pasar con 0 tests) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. cambio de formato de nextest → parsear junit y fail-closed si falta artifact (un upload roto bloquea merge: coste = re-run) · 2. mínimos distintos por plataforma (Windows hereda audit; macOS no corre encryption) · 3. un conteo alto no prueba que sean los tests correctos (es piso, no cobertura).
- **Pre-mortem:** el guard nuevo bloquea merges por un artifact ausente y se desactiva; los mínimos se fijan por accidente del primer run.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | artifact ausente bloquea merge | fail-closed deliberado + mensaje claro de re-run | verify |
  | 🟡×🟡 | mínimos mal calibrados | mínimos medidos por suite y documentados junto al guard | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Sin run real: mismo harness de simulación que FIND-787/940 (extraer el `run:` del YAML, `needs.*` como env, `gh`/artifacts stubbeados; casos: N≥mínimo→0, N<mínimo→1, artifact ausente→1, XML malformado→1, skipped→1, rust-scope=false→0). Verify: actionlint + `node dev-tools/check-harness-contract.mjs --root .` + parseo YAML.

### Task 18: FIND-1046 - rebuild perezoso de IVF/SCANN bloquea el search

- **Verificación real:** ✅ CÓDIGO-REAL — `search_ivf` toma `ivf_index.lock()` (`search/alternate.rs:22`) y lo retiene durante rebuild (`:37-41`) y search (`:46`); `search_scann` igual (`:59-95`). El rebuild es el k-means completo (`ivf.rs:203+`) en el hilo que consulta; el trigger es divergencia de node count → en carga write-heavy casi cada search rebuilda. `ArcSwap` ya es dependencia (`Cargo.toml:78`) y el patrón existe en HNSW (`engine/mod.rs:355`).
- **Medición:** `rg -n 'ivf_index.lock|scann' src/index/search/alternate.rs` → `:22, :37-41, :46, :59-95`
- **Gate Justificación:** contiene el bloqueo dentro de su propia semántica (readers frescos sin lock) sin cambiar el contrato AUDREP-09.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora (wave pesada al final).
- **Top 3 riesgos:** 1. memoria 2× durante el swap (IVF copia los f32 completos) · 2. coherencia si quedan atómicos separados · 3. `ArcSwap` exige `T: Send+Sync` (`ScannIndex = Mutex<...>` a verificar).
- **Pre-mortem:** el snapshot atómico se parte en dos campos y se desincroniza; el test de concurrencia flakea.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | 2× memoria en swap | snapshot único `{index, built_at}` y drop temprano | verify |
  | 🟡×🟡 | AUDREP-09 rompe | readers stale esperan el gate de rebuild | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Test AUDREP-09: `src/index/search/tests.rs:367-407`. Migrar sites: `serialize/bytes.rs:226`, `:584-595`, `:624-626`, `serialize/mod.rs:65-68`. Test de concurrencia siguiendo `tests/concurrency_parity.rs:208-287`.

### Task 19: FIND-1040 - remove_node O(N·M) por delete

- **Verificación real:** ✅ CÓDIGO-REAL — `remove_node` (`neighbor_index.rs:218-241`) itera TODO el DashMap (`:232`) con `contains` O(M) por entrada: O(N·L·M) por delete. Llamado por `delete.rs:170`, `:255` (batch → O(K·N·M)), `txn.rs:433` (rollback), `init.rs:871,927,1072` (replay → O(N²·M)). El comentario `:229-230` admite los shard locks retenidos.
- **Medición:** `rg -n 'fn remove_node' src/index/neighbor_index.rs` → `:218-241`
- **Gate Justificación:** complejidad cuadrática en el arranque y en deletes masivos con fix local bien definido.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora (wave pesada).
- **Top 3 riesgos:** 1. consistencia del índice inverso en los 5 mutadores (`add_neighbor:135`, `try_add_and_get_if_full:167`, `set_neighbors:189-202`, `remove_neighbor:251`, `retain_neighbors:277`) · 2. deadlock: no sostener el shard lock del target mientras se lockea otro shard (clonar owners antes) · 3. property test existente cubre solo el contador.
- **Pre-mortem:** el inverso se desincroniza y el grafo queda corrupto en recovery; el fix introduce un lock-order nuevo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | inverso inconsistente | extender `property_inbound_consistent_after_mixed_ops:546` al set de owners | verify |
  | 🟢×🟠 | deadlock | clonar lista de owners antes de mutar; orden de locks fijo | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Approach: `DashMap<u128, SmallVec<[(u128, usize); 4]>>` (target → listas que lo contienen); `inbound_count` = len del set. Alternativa lazier: tombstone + compactación en rebuild (más contaminación). No existe bench de delete HNSW → crear `benches/hnsw_delete.rs` (criterion, N=10k/50k, K=500-1000 deletes) para before/after.

### Task 20: FIND-494 - dimensión del índice no persistida

- **Verificación real:** ✅ CÓDIGO-REAL — `vector_dimension()` (`core.rs:138-151`) barre `nodes.iter().find_map` si `vector_dim` es 0 y lo cachea; al deserializar se construye con 0 y el comentario lo declara (`bytes.rs:627-630`). Nadie la llama al abrir (`init.rs:540`); la primera llamada viene del primer put/search. Coste: peor caso O(N), una vez por apertura. Formato plaintext v8 / marcador cifrado v9.
- **Medición:** `rg -n 'vector_dimension' src/index/graph/core.rs` → `:138-151`
- **Gate Justificación:** cambio de formato con gate de versión: la fila ya exige su propia fila y gate (es esta).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora (última wave: comparte core.rs con 1046).
- **Top 3 riesgos:** 1. `compat_v090.rs:371-375` fija `format_version == VECTOR_INDEX_VERSION` → el bump rompe la suite a propósito · 2. dimensión persistida vs derivada: quién gana; `forget_vector_dimension_if_empty` puede resetear el atómico · 3. índice vaciado debe seguir adoptando nueva dimensión (FIND-411).
- **Pre-mortem:** se rompe compat v8 sin test de apertura vieja; un índice vaciado queda clavado en la dimensión vieja.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | compat v8 rota | campo opcional con guard `pos < data.len()` (patrón v7/v8) + fixture viejo en test | verify |
  | 🟢×🟡 | dimensión stale tras vaciar | ignorar el campo si `node_count == 0` | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix: `vector_dim: u64` al final del payload (tras IVF, `bytes.rs:577-595`), escrito desde el atómico cacheado **sin** llamar a `vector_dimension()`; al leer, `if version >= N && pos < len`. Gate: subir plaintext a 10 conservando 9 como marcador cifrado. Verify: `cargo nextest run --profile audit -p vantadb --test compat_v090` + `-p vantadb index::serialize`.

## Notas del run

- **Paso 0 (2026-12-14):** 20/20 digests por subagente read-only. Premisas **refutadas o re-definidas**: FIND-529 (contrato loud ya existe → queda fijar 2 asserts + property test), FIND-403 (solo `tui` sin cobertura externa), FIND-1054 (error arms sí restauran → el hueco es unwinding), FIND-1060 (no son 3 clones completos), FIND-215 (el bench no enlaza el binario), FIND-704 (HF cache refutado), FIND-1052 (abort no destructivo y salvage ya existe → decisión de política). El resto: VERIFICADAS.
- **plan-adjust [2026-12-14]:** las 20 filas pasan a ✅ DO con alcance ajustado por evidencia; ninguna se descarta (regla del lote).
- **Waves por solape de fichero:** FIND-1054→FIND-1056 (fjall_backend.rs), FIND-189→FIND-1035 (wal.rs), FIND-1046→FIND-494 (index/graph/core.rs), FIND-284→FIND-266 (sdk/api/memory.rs).

~~~text
=== RECITATION FIND-284 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-284: angostar la sección crítica de put_batch (DUR-03) con medición
Estado: completed
Última acción: Decisión documentada (no tocar el lock) + orden purge_lock en Regla 8 (.opencode 17e67f7) y wiki tracked; review R3 approve; commit local c0631772a
Resultado: OK
Próxima acción: Orquestador: registrar FIND-284-A/B/C en Backlog y texto propuesto en fila plan:100 (server-owned); siguiente tarea FIND-316
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --test edge_cases --ignore-default-filter -E 'test(put_batch)' -> 2 passed; --lib -E 'test(put_batch)' -> 15 passed; cargo fmt --check OK; clippy -p vantadb --lib --tests -- -D warnings OK (worktree limpio HEAD 493fc7385). evidencia: claim 'guard no angostable sin romper DUR-03' evidencia src/sdk/api/memory.rs:2032-2041 + impl_text_index.rs:252 confianza alta; claim 'canonical_p99 no ejerce purge_lock' evidencia benches/canonical_p99.rs:8,44 confianza alta. artefactos: docs/dev/tasks/FIND-284.md, docs/wiki/architecture/concurrency.md. invariantes: DUR-03 guard único :2041->fin; orden purge_lock->insert_lock. deuda: FIND-284-A bench SDK, FIND-284-B pin r3 batch, FIND-284-C liberar audit loop :2263 (registrar en Backlog = server). queda_pendiente: registro server de A/B/C y fila plan:100.
Próxima tarea si completa: FIND-316
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1051 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-1051: aserciones tautologicas is_ok()||is_err() en tests de seguridad pinan contratos falsables
Estado: completed
Última acción: Commit local 481dad01 (tests/security.rs, tests/security/security_audit.rs, task file, docs/index.md regenerado); review P2-01 approve; rg tautologias -> 0.
Resultado: OK
Próxima acción: Orquestador: barrer rename docs/dev/tasks/FIND-1051.md -> complete/ si el server lo movio; candidatos FIND: nextest audit excluye security_audit (.config/nextest.toml:81), finitud solo-batch en vectores, tautologias wasm_tests.rs:1765 y ops.rs:55.
Contrato: verificacion: campaign_verify_cmd cargo clippy -p vantadb --tests -D warnings PASS (38.9s); campaign_verify_cmd cargo nextest run --profile audit -p vantadb --ignore-default-filter -E 'binary(security) or binary(security_audit)' PASS 37 tests; rg tautologias -> 0 matches (exit 1). evidencia: claim=12 tautologias pineadas con Err exacto u Ok invariante; evidencia=tests/security.rs+tests/security/security_audit.rs en HEAD 481dad01 + sondeo previo descartado; confianza=alta. artefactos: docs/dev/tasks/FIND-1051.md. invariantes: ningun test condicional que omita asserts; WIP ajeno (src/parser, planner) intacto. deuda: mensaje zero-norm para NaN/Inf caracterizado con DEBT en codigo (FIND candidato, sin cambio de produccion). queda_pendiente: barrido rename task file por orquestador (precedente FIND-284).
Próxima tarea si completa: FIND-1044
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-316 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-316 — agregaciones avanzadas IQL (AVG/MIN/MAX/HAVING, multi-field GROUP BY, paginación de grupos)
Estado: completed
Última acción: Implementadas AVG/MIN/MAX/HAVING/GROUP BY compuesto/paginación de grupos + fix planner Limit tras Aggregate; review adversarial 3 rondas approve degradado; commit local 980643e69
Resultado: OK
Próxima acción: Orquestador: segunda revisión independiente (modelo distinto) antes de PR a main por review degradada mismo-modelo; FIND-316d (AS OF pre-agregación) queda como deuda loud documentada
Contrato: verificacion: cargo nextest --profile audit -p vantadb --lib -E 'test(parser) or test(aggregate) or test(aggregation) or test(avg) or test(having) or test(multi_group) or test(planner)' 253 passed; --test parser 5 + joins 21 + public_api 8 passed; clippy -p vantadb --lib --tests -D warnings OK; fmt --check OK; workspace check OK. evidencia: claim=premisa confirmada en HEAD (0 AVG/HAVING) evidencia=rg en HEAD + review H-07 confianza=alta; claim=contrato AVG/MIN/MAX/HAVING/multi/paginación evidencia=tests executor+aggregate nuevos confianza=alta. artefactos: docs/dev/tasks/FIND-316.md, commit 980643e69. invariantes: queries WIRE-13 idénticas; AS OF+agg error estable; caps FIND-561 intactos. deuda: FIND-316d AS OF pre-agregación rechazado loud (documentado en IQL.md y task file). queda_pendiente: revisión independiente pre-merge (review degradada).
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-529 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-529: contrato loud del parser pineado a nivel statement
Estado: completed
Última acción: Premisa re-definida por Paso 0 (el contrato loud ya existia); pin a nivel parse_statement + proptest acotado, review r1 changes-required -> r2 approve (commit 69135a6ed).
Resultado: OK
Próxima acción: En curso: FIND-403, FIND-980; cola de cierres de 529/1044/1054 + fila FIND-1103
Contrato: verificacion: nextest lib parser 184 passed + fuzz_proptest 11 passed
evidencia: 2 pins de parse_query conservados re-etiquetados; 0 silent-drops nuevos
artefactos: src/parser/mod.rs, tests/fuzz_proptest.rs, docs/dev/tasks/FIND-529.md
invariantes: parse_query mantiene su diseno nom; el gate loud es statement-level
deuda: ninguna
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1044 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-1044: auth fail-closed sin credenciales y service-id sin registro no autentica
Estado: completed
Última acción: Review P2-01 fresh approve (5 notas no bloqueantes); fail-closed con --allow-insecure explicito y 401 unregistered_service_id; commit 9fcc07a93.
Resultado: OK
Próxima acción: En curso: FIND-403, FIND-980; cola de cierres + fila FIND-1103 (hallazgo colateral de 1044)
Contrato: verificacion: auth_tests 27/27, contrato 32/32, lib server 114/114, mcp 366, server 16/16, clippy/fmt verdes
evidencia: rg 'return next.run' -> solo /health y la rama allow_insecure; 5 tests nuevos de la matriz api_key x jwt
artefactos: src/server/{middleware,state,bootstrap,router}.rs, docs/api/HTTP_API.md, docs/user/operations/*, docs/dev/tasks/FIND-1044.md
invariantes: /health publico; fixtures preservadas con allow_insecure:true; identidad L2/L3 simetrica
deuda: test ajeno rojo delete.rs:437 registrado como FIND-1103
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1054 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-1054: unwinding del slot fjall sin UB (guard RAII)
Estado: completed
Última acción: Review degradada (doubt-driven, mismo contexto/modelo) approve declarando no independencia; waiver del owner registrado (question 2026-12-14). Commit 961e9c239.
Resultado: OK
Próxima acción: En curso: FIND-403, FIND-980 (fallback); cola de cierres + FIND-1103; segunda revision independiente de 1054 recomendada antes de merge a main
Contrato: verificacion: nextest backends::fjall 17/17 con failpoints, 16/16 sin; clippy -D warnings y fmt verdes
evidencia: test failpoint RED con slot sin guard -> GREEN con SwapGuard; bloque unsafe y macro eliminados
artefactos: src/backends/fjall_backend.rs, docs/dev/tasks/FIND-1054.md
invariantes: mismo contrato de traits; brazos Err y camino feliz iguales; RwLock<Option<FjallInner>> con read_inner() mapeado
deuda: review no independiente (waiver owner); segunda revision recomendada
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-980 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-980: los 3 gates miran lo que anuncian (manifest, sha256, lock links)
Estado: completed
Última acción: Review vanta-review ronda 2 approve (mismo modelo, no independiente por modelo, declarado; waiver del owner del run). Commit 29516d242; self-test 21/21, --check 26/26, harness 14/14.
Resultado: OK
Próxima acción: En curso: FIND-403, FIND-266; cola de cierres (980) y del plan
Contrato: verificacion: self-test 21/21, --check 26/26, matriz de 7 fixtures, verify-release real v0.9.0 en vivo (revisor)
evidencia: 13 crates publish=false vs documented_only 2; sidecars solo presencia; lock leia 2 de 6 entradas propias
artefactos: scripts/verify-release.ps1, scripts/docs/sync-workspace-version.mjs, docs/dev/workflow/PUBLISH.md, docs/dev/tasks/FIND-980.md
invariantes: positivos verdes (manifiesto real, harness 14/14, PowerShell 5.1); workflow de release sin cambios
deuda: follow-ups opcionales en Notas del task file (declarar todo crate publicable; fixtures en docs-gates.yml)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-266 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-266: MCP sin verify del WAL hash-chain (tool read-only `wal_verify`)
Estado: completed
Última acción: Cerrada: commits locales 71f7adbb4 (tool+SDK+tests+docs) y 0a30752cf (avance). Review P2-01 APPROVE tras aplicar 2 changes required (catálogo 96→97 medido; contrato a `wal_chain`).
Resultado: OK
Próxima acción: ninguna — tarea cerrada; handoff a FIND-189
Contrato: verificacion: cargo nextest run -p vantadb wal_chain -> 12 passed; -p vantadb-mcp --test test_wal_verify -> 2 passed; -p vantadb-mcp --test mcp_tests -> 127 passed; -p vantadb-mcp --no-fail-fast -> 368 passed; cargo clippy -p vantadb -p vantadb-mcp --tests -- -D warnings -> 0; cargo fmt --check -> 0; cargo check -p vantadb --no-default-features --features fjall -> 0 (verificado por el reviewer). evidencia: claim 'tool MCP wal_verify con paridad de veredicto al CLI' evidencia vantadb-mcp/src/handlers/tools.rs:225,2194 + src/wal.rs:1982 confianza alta; claim 'premisa real (0 hits en HEAD)' evidencia git grep wal_verify HEAD -- vantadb-mcp/src (exit 1) confianza alta. artefactos: docs/dev/tasks/FIND-266.md, docs/api/MCP.md, docs/api/WAL_INTEGRITY.md, docs/api/EMBEDDED_SDK.md. invariantes: verify read-only; veredicto del core (verify_shards); sin unwrap/expect en prod; formato on-disk y replay intactos. deuda: follow-up cli_handlers/wal.rs:188-192,307-311 -> resolve_shard_count (fuera de zona, reportado al orquestador).
Próxima tarea si completa: FIND-189
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1056 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-1056: scan de fjall sin retener el RwLock durante la materializacion
Estado: completed
Última acción: Review no independiente (mismo modelo, fallback declarado) approve; waiver del owner del run (question 2026-12-14). Commit c063993c5.
Resultado: OK
Próxima acción: En curso: FIND-403, FIND-189; cola de cierres (1056)
Contrato: verificacion: nextest backends::fjall 19/19 con failpoints (RED->GREEN del test del guard); 16/16 sin
evidencia: try_write()==None bajo el guard antes, Some despues; iterador creado bajo guard (SnapshotNonce) y consumido fuera
artefactos: src/backends/fjall_backend.rs, docs/dev/tasks/FIND-1056.md
invariantes: semantica snapshot igual (mismo punto de creacion del iter); compact convive con iterador vivo en Windows (pin)
deuda: review no independiente (waiver owner)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-189 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-189: coste del hash-chain aislado con A/B medido y sin opt-out silencioso
Estado: completed
Última acción: Review 3 rondas, approve final (mismo modelo, no independiente, declarado); waiver del owner del run. Commit c40900a3b; magnitud de la fila refutada por medicion (102.5 ns SHA-256, chain 127-223 ns).
Resultado: OK
Próxima acción: En curso: FIND-403; siguiente: FIND-215, FIND-704; cola de cierres (189)
Contrato: verificacion: nextest wal (golden record_hash) + bench A/B criterion con baseline guardada; verify de vanta-cli sobre WAL pre-cambio
evidencia: A/B v2/v3 x3 corridas: SHA-256 102.5 ns, chain 127-223 ns vs claim +450-500 ns (refutado)
artefactos: src/wal.rs, benches/wal_throughput.rs, docs/user/operations/BENCHMARKS.md, docs/dev/tasks/FIND-189.md
invariantes: chain obligatorio (sin opt-out), digest/formato compatibles con verify y recibos existentes
deuda: review no independiente (waiver owner)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-215 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-215: decision del allocator default con medicion canonical_p99
Estado: completed
Última acción: Review approve (mismo modelo, no independiente, declarado); waiver del owner del run. Commit 1ec5da1e0: mimalloc p99 -6.9% (<10%) -> keep opt-in, documentado en BENCHMARKS §11, Cargo.toml y task file.
Resultado: OK
Próxima acción: En curso: FIND-403; siguiente: FIND-704; cola de cierres (215)
Contrato: verificacion: 6 corridas intercaladas canonical_p99 search GloVe-100; fmt/clippy/bench --no-run con y sin custom-allocator verdes
evidencia: p99 mediano system 3.7389 ms vs mimalloc 3.4796 ms (-6.9%), recall igual 0.9046 -> criterio >=10% no cumplido
artefactos: Cargo.toml, benches/canonical_p99.rs, docs/user/operations/BENCHMARKS.md, docs/dev/tasks/FIND-215.md
invariantes: default sin allocator; features opt-in intactas; binarios publicados siguen eligiendo por OS
deuda: review no independiente (waiver owner); segunda revision recomendada
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-403 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-403: modulos de src con cobertura externa de tests
Estado: completed
Última acción: Review approve con findings corregidos (mismo modelo, no independiente, declarado); waiver del owner del run. Commit dd54b2d5c: 4 suites externas (utils 15, shred 7, skills 5, tui REPL 12) + inline fmt_bytes.
Resultado: OK
Próxima acción: En curso: FIND-704; siguiente: FIND-1035; cola de cierres (403)
Contrato: verificacion: nextest utils_logic/shred_smoke/skills_smoke + tui_repl (--features tui) verdes; fmt/clippy limpios
evidencia: rg -c 'tui::' tests 0 -> 1 fichero (unico modulo sin cobertura externa); utils real 109 lineas/3 ficheros
artefactos: src/tui/mod.rs, src/tui/repl.rs, tests/{tui_repl,utils_logic,shred_smoke,skills_smoke}.rs, docs/dev/tasks/FIND-403.md
invariantes: gate default compila; tests de tui solo con --features tui; sin ratatui::init en tests
deuda: cablear --features tui en un job de CI (hoy bajo demanda); review no independiente (waiver owner); nits de review no bloqueantes
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-704 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-704: contrato único de ubicación del modelo local (ModelLocation/resolve_model_location) consumido por todas las copias
Estado: completed
Última acción: Implementado y commiteado abd40541b: ModelLocation + resolve_model_location en config.rs, listas de candidatos y resolve_ort_dylib_path unificadas, MCP consume el core; verify acotado verde.
Resultado: OK
Próxima acción: Archivar task file y continuar con la siguiente tarea de la wave
Contrato: verificacion: model_location 3/3 · config 84/84 · MCP 368/371 (3 fallos pre-existentes reproducidos en HEAD prístino) · fmt/clippy -D warnings limpios. invariantes: resolve_local_model_path preserva su salida histórica; discovery hardcodeado solo en Unset (FIND-698); HOME vacío no produce base cwd (FIND-751); ORT_DYLIB_PATH primero. artefactos: commit abd40541b; docs/dev/tasks/FIND-704.md. deuda: CONFIGURATION.md (otro carril) sin tabla de precedencia; 3+2 tests pre-existentes sin triage (Backlog es WIP ajeno).
Próxima tarea si completa: FIND-1035
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1035 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-1035: flush/close no fsyncan el WAL y WalWriter no tiene Drop que sincronice
Estado: completed
Última acción: Commit local ceccfe0c3: fsync del WAL en flush_locked antes de leer checkpoint_seq, Drop condicional en WalWriter, failpoint wal_sync_fail + 2 tests. WAL suite 133/133, clippy 0, rustfmt propio 0. Review P2-01 approve (3 rondas).
Resultado: OK
Próxima acción: ninguno (tarea cerrada). Siguiente del plan: FIND-1052
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --features failpoints -E 'test(flush_syncs_wal_before_advancing_checkpoint) or test(wal_writer_drop_syncs_unsynced_records)' -> 2 passed; -E 'test(wal)' -> 133 passed; cargo clippy -p vantadb --lib --tests -- -D warnings -> exit 0; rustfmt --check (3 archivos) -> exit 0. evidencia: claim 'checkpoint_seq no avanza si el fsync del WAL reporta error' evidencia 'failpoint wal_sync_fail + assert after == before en src/storage/engine/tests/maintenance.rs' confianza alta; claim 'WalWriter sincroniza al dropearse con registros pendientes' evidencia 'failpoint wal_sync_fail panic capturado por catch_unwind en src/wal.rs' confianza alta; claim 'sin regresiones en la suite WAL' evidencia '133 tests run: 133 passed' confianza alta. artefactos: docs/dev/tasks/FIND-1035.md. invariantes: checkpoint_seq <= registros WAL fsynceados; Drop sin panic; insert_lock -> shard lock. deuda: docs DURABILITY_GUARANTEES 3/5 -> zona FIND-1052; #[allow(dead_code)] de flush_all -> zona FIND-1052. queda_pendiente: sin test para un EIO real de sync_data (NEW-3); tarea de robustez de try_auto_rotate (ventana post-rename, observación del reviewer); fila FIND para que total_record_count sume segmentos archivados; registro en Backlog/avance que hace el server.
Próxima tarea si completa: FIND-1052
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1052 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-1052: recovery todo-o-nada — política cross-shard explícita y testeada
Estado: completed
Última acción: Commit local a32e22473 (wal_sharded tests+doc, DURABILITY §6.8, task file); review adversarial v7 APPROVE tras 7 rondas de prosa
Resultado: OK
Próxima acción: Ninguna en esta tarea; triage FIND-* futuros: verify_shards cuenta sólo live (≠ recovery), borrado de segmento rotado desplaza global_seq
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --lib wal_sharded (44 passed) + cargo nextest run --profile chaos -p vantadb --features failpoints --test chaos_migration (1 passed) + clippy/fmt limpios en el lane | evidencia: claim política fijada con tests; evidencia src/wal_sharded.rs test_find1052_* (4) + DURABILITY_GUARANTEES §6.8; confianza alta | artefactos: docs/dev/tasks/FIND-1052.md, src/wal_sharded.rs, docs/user/operations/DURABILITY_GUARANTEES.md | invariantes: nunca replay tras hueco detectable (0 callbacks); salvage opt-in CLI con quarantine, nunca automático; abort no destructivo | deuda: NOTICED verify_shards live-only y borrado de rotado desplaza seqs (documentados, sin fila por zona Backlog prohibida) | queda_pendiente: segunda revisión con modelo distinto si el owner la exige (waiver de este run)
Próxima tarea si completa: FIND-1060
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1037 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-1037: guard Tests Executed exige conteo minimo desde junit
Estado: completed
Última acción: Guard cuenta tests por suite (2200/2000/2000) fail-closed; uploads always(); --no-tests=fail x3. Simulacion 8/8 + review 18/18 APPROVE. Commit local 18a12ed0a.
Resultado: OK
Próxima acción: Recalibrar minimos tras primer run verde en GitHub; segunda review con modelo distinto (no independiente: fallback mismo modelo)
Contrato: verificacion: simulacion bash 8/8 PASS + review vanta-review 18/18 APPROVE + YAML OK + harness-contract 14/14 + pre-commit hook passed (actionlint SKIP por hang del host) | evidencia: .github/workflows/ci-rust.yml:1267 conteo FIND-1037; commit 18a12ed0a verificado por contenido | artefactos: docs/dev/tasks/FIND-1037.md, .github/workflows/ci-rust.yml | invariantes: FIND-787/815/940 intactos | deuda: recalibracion de minimos tras primer run verde; review NO independiente (fallback mismo modelo, pin cayo por cuota) - segunda revision pendiente | queda_pendiente: push/PR solo por vanta-lead con instruccion del owner
Próxima tarea si completa: siguiente tarea wave 3 del plan
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1046 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-1046: rebuild perezoso IVF/SCANN bajo Mutex bloquea el search
Estado: completed
Última acción: Completado: ArcSwap snapshot atomico en core/alternate/serialize, AUDREP-09 verde, tests nuevos de gate/concurrencia, golden -4 lineas, review approve, commit local 0c3c5cfff
Resultado: OK
Próxima acción: ninguno (siguiente tarea wave 4 segun orquestador)
Contrato: verificacion: nextest ivf/scann/concurrency 51/51 + search 44/44 + serialize 21/21 + lib 2938/2938 + clippy -D warnings + fmt OK (shell; campaign_verify_cmd no usado por bug -1 conocido) | evidencia: claim=premisa locks alternate.rs:22,59+bytes:226 evidencia=git show HEAD + rg 0 matches pre/post confianza=alta; claim=reader fresco no espera gate evidencia=test_ivf_fresh_reader_does_not_wait_for_rebuild_gate verde confianza=alta; claim=bench sin regresion evidencia=ivf_bench search_nlist_100_nprobe_10 20.47ms->20.79ms p=0.24 ns confianza=media | artefactos: docs/dev/tasks/FIND-1046.md, commit 0c3c5cfff | invariantes: AUDREP-09 stale rebuilda antes de responder; par indice+built_at en un solo ArcSwap store; formato on-disk intacto | deuda: ninguna (follow-ups opcionales: test gate SCANN espejo; ABA por conteo preexistente) | queda_pendiente: push/release = lead+owner; review no independiente de modelo (fallback por cuota) declarado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-494 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-494: dimension del indice persistida y leida sin barrido
Estado: completed
Última acción: Review round 3 approve (no independiente, mismo modelo declarado); waiver del owner. Commit bad0b1e70: vector_dim trailing tras IVF sin bump de version; parseada gana si hay nodos; load-bearing solo sin vectores; FIND-411 intacto.
Resultado: OK
Próxima acción: Archivar el plan 20/20 con su budget
Contrato: verificacion: serialize 30/30, encryption 43/43, compat_v090 9/9 (incl. binario v0.9.0 real), graph 16/16; clippy/fmt limpios
evidencia: deserialize restaura restored_dim sin barrido; campo corrupto degrada a derivacion
artefactos: src/index/serialize/bytes.rs, src/index/serialize/file.rs, src/index/graph/types.rs, docs/dev/tasks/FIND-494.md
invariantes: v8 viejo abre y cura en carga; lector viejo ignora la cola; sync_to_mmap conserva el atomico; FIND-411 con test e2e
deuda: STORAGE_FORMATS.md sin documentar el campo; fila del Backlog la retira el orquestador
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1060 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-1060: clones evitables por insert eliminados con medicion
Estado: completed
Última acción: Review approve no independiente (mismo modelo, declarado); waiver del owner. Commit 2d9f2503f: metadata serializada prestada + mem::take en HNSW; batch 54.9s -> ~28-30s indicativo.
Resultado: OK
Próxima acción: Cerrar FIND-494 y archivar el plan 20/20
Contrato: verificacion: nextest 126/126 + 2/2; clippy -D warnings; fmt; canonical_p99 --no-run
evidencia: premisa original desfasada; parciales :473-474/:637-638 evitados; WAL owned documentado
artefactos: src/storage/engine/insert.rs, src/storage/engine/tests/engine.rs, docs/dev/tasks/FIND-1060.md
invariantes: orden WAL->vstore->KV; formato WAL intacto; bytes postcard identicos probados
deuda: volatile->Arc diferido; review no independiente (waiver owner)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1040 ===
Campaign ID: 10365a92-7ffd-420a-9a72-e0eb69b92c88
Objetivo activo: FIND-1040: remove_node del grafo en O(grado) con indice inverso
Estado: completed
Última acción: Review R1 changes-required -> fixes -> R2 approve acotado (no independiente, mismo modelo declarado); waiver del owner. Commit 0cfe18f11: owners DashMap como fuente unica, 6 mutadores + allocate, remove_if, dedup; bench 472.93->26.216 ms (18x) y 4703.8->63.187 ms (74x).
Resultado: OK
Próxima acción: Archivar el plan 20/20 con su budget
Contrato: verificacion: nextest neighbor_index+graph 23/23, storage delete/txn/rollback/replay 128/128; clippy/fmt; OCR sin Critical/High
evidencia: rg 'self.lists.iter' en prod -> 0 hits; property test extendido verifica owners == aristas reales
artefactos: src/index/neighbor_index.rs, benches/hnsw_delete.rs, Cargo.toml (registro del bench), docs/dev/tasks/FIND-1040.md
invariantes: delete.rs/txn.rs sin cambios (firma identica, 128/128); WIP ajeno intacto
deuda: colateral C1 (IndexPort::remove_node bypassea el neighbor index en port_impl.rs:425) para FIND-494/sucesora; review no independiente (waiver owner)
Próxima tarea si completa: 
=== END RECITATION ===
~~~
