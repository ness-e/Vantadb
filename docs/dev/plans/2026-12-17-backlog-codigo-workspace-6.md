---
title: "Plan de ejecución: backlog de código workspace 6 (30 tareas con Paso 0 verificado)"
kind: plan
status: active
description: "Sexto lote de 30 tareas de código del workspace, cada una verificada por un subagente de Paso 0 (premisa medida, approach a reusar, relaciones/dependencias, riesgos y verify). 9 waves por solape de ficheros; todas se ejecutan. Muchas premisas del Backlog son stale: los digests fijan el alcance real."
---

# Plan de Ejecución: backlog de código workspace 6 (30 tareas con Paso 0 verificado)

> **Inicio:** 2026-12-17
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-17) — 30 filas de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` · **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → base doubt-driven-development, campaign-executor, progreso; skills de la sesión: spec-driven-development, writing-plans, plan-batch
> **Paso 0:** 30/30 tareas verificadas por subagente read-only en tandas de 5 (Regla 10e).

> **Regla del lote (H-05):** el lote lo listó el usuario con el criterio «nada fuera del
> workspace»: cada fila es ✅ DO, ninguna requiere publicar, cuentas, servicios externos ni
> decisiones de terceros. Ningún DEFER/SKIP sin `Pregunta:` + `Respuesta:` literales del owner
> en la fila. Sin `SPEC.md` en el repo y con los contratos definidos en cada fila (más el
> digest de Paso 0): no se genera spec nueva.

## Norma transversal de referencias (aplica a TODAS las tareas)

Toda tarea de código lee, **antes de actuar**, `.opencode/references/clean-code-clean-architecture.md` (mínimo el **Apéndice V**) y cierra exigiendo `/cleanCA` sobre el scope tocado. Routing por tipo de tarea y piso de skills por rol: `.opencode/references/agent-skills-selection.md`.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 30 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 0 incógnitas abiertas (Paso 0 resuelto en las 30) · ⬇️ downhill = 30 tareas

**Waves:** 0 = docs/CI de harness · 1 = evals + tests + core audit · 2 = evals + methodology + resultados · 3 = evals + bindings + embeddings · 4 = MCP/CI/harness/packaging · 5 = harness + benchmarks + re-verificación + export · 6 = bindings + MCP + HTTP + rename · 7 = cifrado + batching · 8 = BIP-39 (dep nueva). Un solo escritor por fichero dentro de una wave.

**Checkpoints:** tras wave 3 → `dev-tools/verify_changed.ps1`; tras wave 6 → suite acotada; cierre → `dev-tools/verify.ps1`.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-174 | 0 | `docs-gates.yml` · `gate-docs-21.md` · `CI_POLICY.md` | — | los docs del gate dicen los jobs reales y el ruleset queda declarado como acción del owner | `docs/dev/tasks/FIND-174.md` | 1d | 🟢 1d | 🟢 Baja | 🟨 | ⬜ PENDING |
| FIND-395 | 0 | `docs/user/operations/BENCHMARKS.md` §26 | — | cada bench tiene clase declarada (Fast/Heavy/local-only/no mantenido) con su razón | `docs/dev/tasks/FIND-395.md` | 1d | 🟠 1-2d | 🟡 Media | 🟦 | ⬜ PENDING |
| FIND-464 | 0 | `dev-tools` · `scripts` · `examples` (doc de cierre) | — | los hallazgos W8 quedan cerrados con veredicto medido (stale/arreglado/refutado), sin fijar números que envejecen | `docs/dev/tasks/FIND-464.md` | 1d | 🟢 1-2d | 🟢 Baja | 🟦 | ⬜ PENDING |
| FIND-465 | 0 | `.github/workflows/ci-rust.yml` · `docs/dev/workflow/PUBLISH.md` | — | el bench `scores_semantics` corre en el gate y las 3 filas faltantes de verificación quedan en PUBLISH | `docs/dev/tasks/FIND-465.md` | 1d | 🟠 1-2d | 🟢 Baja | 🟨 | ⬜ PENDING |
| FIND-198 | 1 | `evals/runners/adapters.py` | — | `beam` queda como sistema documentado-skip con motivo y tamaño, reusando `RunnerSkipped` | `docs/dev/tasks/FIND-198.md` | 1d | 🟢 1d | 🟢 Baja | 🟦 | ⬜ PENDING |
| FIND-462 | 1 | `src/index/core.rs` · `tests/api/public_api.rs` | — | el docstring apunta al ignore real y la barrera de 1 s usa notify, no sleep | `docs/dev/tasks/FIND-462.md` | 1d | 🟠 1-2d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-463 | 1 | `docs/user/operations/BENCHMARKS.md` | FIND-395 en wave 0 (mismo fichero) | el texto stale del baseline (`:3970`) desaparece y W7-06 se deduplica en FIND-393 | `docs/dev/tasks/FIND-463.md` | 1d | 🟠 2-3d | 🟢 Baja | 🟦 | ⬜ PENDING |
| FIND-442 | 1 | Core Rust según ledger (vivos: bitset, txn, delete, top_k clamp) | — | los 4 vivos quedan arreglados o documentados con test falsable; los stale se cierran | `docs/dev/tasks/FIND-442.md` | 3d | 🟠 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-205 | 2 | `evals/runners/adapters.py` | FIND-198 en wave 1 (mismo fichero) | el claim «verificado» de Zep queda fechado y su límite (needs key/créditos) documentado | `docs/dev/tasks/FIND-205.md` | 1d | 🟡 1d | 🟡 Media | 🟦 | ⬜ PENDING |
| FIND-666 | 2 | harnesses de bench (10 ficheros) · `Cargo.toml` (required-features) | — | cada defecto metodológico corregido y los números publicados re-medidos con fecha | `docs/dev/tasks/FIND-666.md` | 3d | 🟠 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-393 | 2 | `evals/results/` · scripts de bench | — | un JSON resumen fechado con máquina/comandos/celdas deterministas queda versionado (o se declara BENCHMARKS como artefacto) | `docs/dev/tasks/FIND-393.md` | 3d | 🟠 1-2d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-206 | 3 | `evals/runners/adapters.py` | FIND-205 en wave 2 (mismo fichero) | el skip de Letta queda documentado y, si se agrega cobertura, es con fake runner sin claim de métricas | `docs/dev/tasks/FIND-206.md` | 1d | 🟢 1d | 🟢 Baja | 🟦 | ⬜ PENDING |
| FIND-443 | 3 | Bindings según ledger (vivos: wasm sparse query, gap Node) | — | los vivos quedan arreglados o documentados con evidencia; los arreglados se cierran | `docs/dev/tasks/FIND-443.md` | 3d | 🟠 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-444 | 3 | Embeddings/providers según ledger (vivos: B6, B14, B7 residual) | — | los vivos quedan arreglados (B6+B14 <1h) y los parciales documentados | `docs/dev/tasks/FIND-444.md` | 3d | 🟠 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-335 | 3 | commits EGO-01..04 (reviews) · `docs/dev/avance/activo/bindings.md` | — | los 4 diffs de la Ola 1 tienen review P2-01 registrada (o decisión documentada de no hacerlo) | `docs/dev/tasks/FIND-335.md` | 1d | 🟢 1 tarde | 🟡 Media | 🟦 | ⬜ PENDING |
| FIND-446 | 4 | `openapi.yaml` · `vantadb-mcp/src/server.rs` · `MCP_REGISTRY.md` | — | A8 (parity del proxy), A13 (panic→error JSON-RPC) y A11 (doc) resueltos con evidencia | `docs/dev/tasks/FIND-446.md` | 3d | 🟠 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-449 | 4 | `scripts/validate-docs-coverage.ps1` · `.github/workflows/release.yml` · `check-npm-versions.mjs` | — | AUD-07 cubre el SDK real, AUD-13 no sale exit 0 mudo y la rama muerta se borra | `docs/dev/tasks/FIND-449.md` | 3d | 🟠 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-450 | 4 | `.opencode/AGENTS.md` · `.opencode/SKILLS-MANIFEST.md` · `rules/release-ci.md` | — | las citas de conteo se reemplazan por el comando de medición y las refs de fichero son exactas | `docs/dev/tasks/FIND-450.md` | 1d | 🟠 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-451 | 4 | `integrations/*/pyproject.toml` · `integrations/test_pins.py` | — | los twins no declaran el nombre canónico de los providers y un assert lo impide | `docs/dev/tasks/FIND-451.md` | 3d | 🟠 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-456 | 5 | `.opencode/AGENTS.md` · `.opencode/SKILLS-MANIFEST.md` | FIND-450 en wave 4 (mismos ficheros) | la regla release-ci ya no cita «8 instancias» congelado y los entry points listan los commands reales | `docs/dev/tasks/FIND-456.md` | 1d | 🟠 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-460 | 5 | `embeddings/download.py` (comentarios) | — | los comentarios sobre modelos/lock coinciden con el manifest de 10 y el lock de 9 | `docs/dev/tasks/FIND-460.md` | 1d | 🔴 1-2sem | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-452 | 5 | muestra de hallazgos del audit (re-verificación con cargo) | FIND-442..465 en waves previas | una muestra medible de hallazgos queda re-verificada en runtime con veredicto por hallazgo | `docs/dev/tasks/FIND-452.md` | 3d | 🟠 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-309 | 5 | `src/sdk/serialization/impl_export.rs` · `src/sdk/types/record.rs` | — | propuesta de esquema y gestión de clave escrita para Gate D (firma del export), sin implementar a ciegas | `docs/dev/tasks/FIND-309.md` | 1d | 🟡 1-2d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-458 | 6 | `.opencode/AGENTS.md` · `vanta-proxy` superficie · dual API `put_batch` | FIND-456 en wave 5 (AGENTS.md) | las referencias file:line de reglas quedan correctas y el gap del proxy/dual API decidido | `docs/dev/tasks/FIND-458.md` | 3d | 🔴 1-2sem | 🟢 Baja | 🟨 | ⬜ PENDING |
| FIND-459 | 6 | `docs/api/MCP.md` · `scripts/check_mcp_parity.mjs` · `.github/workflows/docs-gates.yml` | — | un gate compara las tools listadas por MCP con MCP.md y el SKILL.md de vanta-mcp | `docs/dev/tasks/FIND-459.md` | 1d | 🔴 1-2sem | 🟢 Baja | 🟨 | ⬜ PENDING |
| FIND-165 | 6 | `src/server/errors.rs` · `handlers.rs` · `docs/api/openapi.yaml` | FIND-446 en wave 4 (openapi.yaml) | los 7 builders emiten `application/problem+json` con `code` como extension member, openapi al día | `docs/dev/tasks/FIND-165.md` | 3d | 🟡 1d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-511 | 6 | `feature-freez/` en el worktree de `main` + refs activas | — | el directorio se llama `feature-freeze` y las 34 refs activas de main apuntan al nuevo nombre | `docs/dev/tasks/FIND-511.md` | 1d | 🟡 1d | 🟢 Baja | 🟨 | ⬜ PENDING |
| FIND-593 | 7 | `src/crypto/` · `src/crypto.rs` | — | los quick wins (persist-before-install, doc, allow por función, AEAD en CLI) quedan; las decisiones van a Gate D y el refactor a FIND | `docs/dev/tasks/FIND-593.md` | 3d | 🟠 1-2sem | 🟡 Media | 🟧 | ⬜ PENDING |
| FIND-182 | 7 | `src/ingestion.rs` · `src/storage/engine/insert.rs` · `src/wal.rs` | FIND-1039 cerrada (midió que HNSW = 97.8% del hold) | la pata (a)/(b) queda decidida con medición (o re-define a la palanca real `CPIndex::insert_hnsw`) sin ack-antes-de-fsync | `docs/dev/tasks/FIND-182.md` | 3d | 🔴 1sem | 🟡 Media | 🟧 | ⬜ PENDING |
| FIND-647 | 8 | `src/crypto.rs` · `Cargo.toml` (dep `bip39`) | FIND-593 en wave 7 (crypto.rs) | el material de clave acepta mnemonic BIP-39 además de hex, decodificado a entropía (nunca passphrase), con vectores oficiales | `docs/dev/tasks/FIND-647.md` | 1d | 🟡 1d | 🟢 Baja | 🟨 | ⬜ PENDING |

### Task 1: FIND-174 - gate de docs: jobs reales y ruleset

- **Verificación real:** ✅ CÓDIGO-REAL con correcciones — ruleset `main` (19 contexts, 7 de docs-gates) y `develop` (15, 4); `docs-gates.yml` tiene **18 jobs** (no 5 como dice `gate-docs-21.md:17`, que además cita `lint-markdown` eliminado y un título con `gate-docs.yml` inexistente); `CI_POLICY.md` §3 stale (dice 3 required en develop, son 4; dice que el push filter se conserva, FIND-816 lo quitó).
- **Medición:** `gh api repos/ness-e/Vantadb/rulesets/23692587 --jq '[.rules[]|select(.type=="required_status_checks")|.parameters.required_status_checks[].context]|length'` → 15 en develop / 19 en main; jobs de docs-gates → 18
- **Gate Justificación:** docs del gate que no coinciden con el gate real entrenan a ignorarlo; el ruleset es acción del owner (no fichero).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. solape con FIND-399 (ya citada por el triage como duplicada) · 2. añadir un job con `if:`/paths al ruleset crea Pending eterno · 3. el ruleset no es un fichero.
- **Pre-mortem:** se corrige la doc y se vuelve a desincronizar; se toca el ruleset desde un agente (prohibido).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (docs gates) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | doc re-drift | citar el comando de medición en vez de números fijos | verify |
  | 🟢×🟠 | tocar ruleset | solo proponerlo en el task file (owner vía API) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Plegable en FIND-399 salvo la parte de ruleset. Verify: `node scripts/docs/check-docs.mjs`, `markdownlint-cli2`, `check-links`, `gen-index --check`.

### Task 2: FIND-395 - clasificar los benches sin workflow

- **Verificación real:** ✅ CÓDIGO-REAL con números refutados — hoy **12 de 27** benches no corren en ningún workflow (la fila decía 13 de 23); corren 15 (14 en certification + `param_sweep` en nightly). Los ejemplos citados por la fila (`wal_throughput`, `param_sweep`) ya corren; `list_window` no existe.
- **Medición:** `$all = Get-ChildItem benches -Filter *.rs | % BaseName; $ci = rg -o --no-filename -- '--bench [a-z0-9_]+' .github/workflows | % { ($_ -split ' ')[1] } | Sort-Object -Unique; "$($all.Count)/$($ci.Count)"` → `27/15`
- **Gate Justificación:** no agregar al CI lo que cuesta horas sin señal (hnsw_recall_ef ~12 h, encrypted_p99 dos builds); lo barato es clasificar.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. tiempo de CI si se agregan; 2. datasets requeridos; 3. benches no capturables por baseline (`bench_concurrent` con main propio).
- **Pre-mortem:** se agrega un bench de 12 h al CI; se clasifica sin criterio y nadie lo mantiene.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (docs gates) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | CI inflado | clasificar, no agregar | verify |
  | 🟢×🟡 | tabla incompleta | 27 benches cubiertos (comparación contra el comando) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** §26 ya clasifica 7 como local-only; faltan `code_index` (§32), `encrypted_p99` (§22), `memory_governance` (§31), `hnsw_delete`, `hnsw_recall_ef`. Tabla `bench | clase | razón`.

### Task 3: FIND-464 - hallazgos W8 (tooling)

- **Verificación real:** ✅ CÓDIGO-REAL sin defecto vivo — W8-05 STALE (dev-tools 39 / scripts 29 / examples 9), W8-06 VERIFICADO y su excepción `fuzz/Cargo.lock` ya arreglada (FIND-404), W8-07 VERIFICADO, W8-08 parcialmente stale (3 pares sh/ps1), W8-09 VERIFICADO (0 `uses:` externos sin SHA, todos con permissions), W8-10 REFUTADA (`update_markdown.py` no existe: borrado en `4b39c1d25`).
- **Medición:** `(Get-ChildItem dev-tools -File).Count` → 39; `(Get-ChildItem .github/workflows -File).Count` → 20; 0 `uses:` externos sin SHA
- **Gate Justificación:** no hay defecto vivo; cerrar con veredicto medido evita re-auditarlo.
- **Gate Result:** ✅ DO (re-definida: cierre documental)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. cerrar sin re-medir oculta drift futuro · 2. conteos que envejecen · 3. severidad: nada de runtime.
- **Pre-mortem:** se fijan números nuevos y vuelven a envejecer.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (docs gates) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | drift futuro | cerrar como "Info, sin acción" sin fijar números | verify |
  | 🟢×🟡 | citas muertas | corregir `perf-bench-40.md:23,34` y `metricas/README.md:14` | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** El review dijo "Info" para todos: el cierre es con veredicto, sin task file de implementación.

### Task 4: FIND-465 - cross-cutting W9

- **Verificación real:** ✅ CÓDIGO-REAL con drift — W9-03 STALE (63 bloques unsafe en 17 ficheros hoy vs 83/24; `txn.rs` ya sin unsafe), W9-04 VERIFICADO (Miri corre, fuzz en certification), **W9-05 VIVO** (`scores_semantics` declarado en `Cargo.toml:381-382` y ningún workflow lo ejecuta), W9-06 VERIFICADO con drift (35 `#[non_exhaustive]`), W9-07 PARCIAL (la lección general está en `PUBLISH.md:35,174`; faltan 3 filas), W9-08 ARREGLADO (doc de toolchain).
- **Medición:** `rg scores_semantics .github/workflows` → 0; `rg -o "unsafe\s*\{" src | Measure-Object -Line` → 63
- **Gate Justificación:** 2 vivos baratos (una línea de CI + 3 filas de docs).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. el bench toca el contrato de scoring (debe correr, no cambiar) · 2. `scores_semantics` puede necesitar features · 3. ruido ns en el bench.
- **Pre-mortem:** se agrega el bench y flakea por jitter; se documenta sin gate.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`--no-run`/run del bench + docs) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | bench flaky en gate | `--no-run` como mínimo (compila) o banda amplia | verify |
  | 🟢×🟡 | PUBLISH incompleto | agregar las 3 filas de la trampa de verificación | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `cargo bench -p vantadb --bench scores_semantics --no-run` en el job de benches; `PUBLISH.md:41-44` documenta la colisión de toolchain.

### Task 5: FIND-198 - runner BEAM

- **Verificación real:** ✅ CÓDIGO-REAL — `evals/data/README.md:33-41` documenta BEAM (MIT verificado, ~4,6 MB/conv), `adapters.py:95` `SYSTEMS` sin beam, `build_store:507-517` no lo conoce. Solapada con FIND-677 (runner completo, pendiente).
- **Medición:** `rg -n 'SYSTEMS' evals/runners/adapters.py` → `("vantadb","mem0","zep","letta")`; `rg -c beam evals/runners/adapters.py` → 0
- **Gate Justificación:** no escribir un runner nuevo cuando el dataset externo no es ejecutable offline; el skip documentado cierra la fila sin duplicar 677.
- **Gate Result:** ✅ DO (re-definida: `beam` documentado como no ejecutable offline, sin runner nuevo)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. duplicar 677 · 2. dataset externo (no committeable) · 3. evaluador upstream con pickle/torch.
- **Pre-mortem:** se implementa dos veces con 677; se commitea un dataset de 4,6 MB.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`head_to_head --self-test` + `--check` lista beam skip) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | duplicación con 677 | skip documentado y nota cruzada | verify |
  | 🟢×🟡 | dataset en repo | nunca commitear; solo doc |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `RunnerSkipped("beam", "dataset externo MIT 4.6 MB/conv; descarga local; nunca CI")`.

### Task 6: FIND-462 - tests W6

- **Verificación real:** ✅ CÓDIGO-REAL con stale/arreglados — W6-03 VIVO parcial (3 `#[ignore]` justificados), W6-04 STALE (844 `#[test]`, 46 `[[test]]` tras FIND-952; coverage ya existe), W6-05 VIVO (0 should_panic), W6-06 STALE/SUPERADO, W6-07 ARREGLADO (ffi-core 4 tests), W6-08 VIVO (docstring desactualizado en `public_api.rs:9`), W6-09 VIVO parcial (`src/index/core.rs:141` sleep 1 s de barrera).
- **Medición:** `Select-String tests Cargo.toml -Pattern '#\[test\]|^\[\[test\]\]'` → 844 / 46; `rg -n 'thread::sleep' src/index/core.rs` → `:141`
- **Gate Justificación:** 2 vivos baratos (1 docstring + 1 sleep de barrera); el resto se cierra con veredicto.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. tocar la barrera es concurrencia (debe mantener el test) · 2. re-medir números que envejecen · 3. closes sin acción.
- **Pre-mortem:** se reemplaza el sleep por condvar y el test flakea; se "arregla" borrando el test.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`vantadb --lib --profile audit`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | flake tras notify | correr el test 10× antes/después | verify |
  | 🟢×🟡 | docstring | gate de docs |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `tests/api/public_api.rs:9` → apuntar a `:210`; `src/index/core.rs:141` sleep → notify/condvar (dejar el spin de 10 µs).

### Task 7: FIND-463 - benches W7

- **Verificación real:** ✅ CÓDIGO-REAL con corrección — W7-04 VERIFICADA hoy y arreglada por FIND-665 (`37a13253b`, baseline de 7 labels medido), queda stale `BENCHMARKS.md:3970` ("seed pending nightly refresh"); W7-05 VERIFICADA (stale: `verify_datasets` ya no es pre-step de CI, FIND-328); W7-06 VIVA (reportes gitignored; deduplicar en FIND-393); W7-07 STALE (`update_markdown.py` borrado el 2026-10-30).
- **Medición:** `python -c "import json;b=json.load(open('benchmarks/criterion_baseline.json'));print(len(b['benchmarks']), b['metadata']['host'])"` → `7 Windows-AMD64`
- **Gate Justificación:** 5 min de docs para eliminar una contradicción directa; el resto se cierra/deduplica.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. el baseline de un host puede bloquear la promoción por ruido · 2. claims de recall no reproducibles hasta FIND-393 · 3. datasets locales.
- **Pre-mortem:** se edita BENCHMARKS y se pisa la tabla de otro carril; se hace trabajo duplicado de FIND-393.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (docs gates) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | pisar otro carril | wave propia (FIND-395 va en wave 0) | verify |
  | 🟢×🟡 | duplicar 393 | anotar la deduplicación y no tocar evals |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Quitar "seed pending nightly refresh" de `:3970`; cerrar W7-05/07; W7-06 → FIND-393.

### Task 8: FIND-442 - audit Core Rust

- **Verificación real:** ✅ CÓDIGO-REAL por hallazgo — VDB-02 REFUTADA (FIND-411 unificó Euclidean a `-d`), VDB-03 VIVO sobredimensionado (cast u32 en `node/bitset.rs:75-77` pero todos los productores usan `% 64`), VDB-04 STALE (techo 10 MB ya no existe; queda cast `payload.len() as u32`), VDB-05 VIVO (MAX_K solo en HTTP, SDK no clampa: `sdk/search/vector.rs:484`), VDB-06 VIVO (`commit_transaction` de tx desconocida devuelve Ok, `txn.rs:298-309`), VDB-07 NO VERIFICADO, VDB-08 VIVO (`let pre_delete_node = self.get(id).ok().flatten()` viola R-3, `delete.rs:38`).
- **Medición:** `rg -c 'VDB-0[2-8]' docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0-ledger.md` → 7 (4 vivos)
- **Gate Justificación:** 3 vivos son fixes triviales y uno es violación de regla propia; el lote es acotado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. VDB-03 real implicaría cambiar el header on-disk · 2. VDB-06 el fallback "Phase 1" puede ser intencional (revisar callers) · 3. VDB-05 el clamp cambia resultados para top_k>10k.
- **Pre-mortem:** se cambia el header por un riesgo teórico; el clamp rompe tests sin documentar.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (nextest por módulo + test falsable por fix) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | cambio de formato por VDB-03 | no tocar el formato: comentario + debug_assert | verify |
  | 🟢×🟡 | clamp cambia resultados | documentar el umbral en el task file | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fixes: VDB-05 clamp + warn; VDB-06 `take()` → Err/Ok sin append; VDB-08 `self.get(id)?`; VDB-03 comentario ponytail + debug_assert.

### Task 9: FIND-205 - runner Zep

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — el adapter existe (`adapters.py:353-439`), pin 3.30.0 (`:88`), skip sin key (`:369-375`), self-test con SDK fake (`head_to_head.py:270-323`): `--self-test` → OK (10 checks), `--check` → `zep | skip | 3.30.0 | needs ZEP_API_KEY`. "Verificado" = importable + contrato con mock, sin fecha; requiere servicio externo (key + créditos).
- **Medición:** `python evals/runners/head_to_head.py --check` → `zep | skip | 3.30.0`
- **Gate Justificación:** el alcance offline es fechar el claim y documentar el límite; la corrida viva es del owner.
- **Gate Result:** ✅ DO (re-definida)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. estimación de créditos no medida · 2. límites duros hardcodeados (4000 chars, 400-char query, 30 msgs/call) pueden driftear · 3. unidades de ingesta por chunks ≠ sesión.
- **Pre-mortem:** se declara "verificado" sin fecha otra vez; se intenta correr sin key.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`--self-test` + `--check` + doc fechada) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | claim sin fecha | "verificado por contrato mock el <fecha>; corrida viva pendiente de key" | verify |
  | 🟢×🟡 | límites stale | comentar los supuestos duros junto al código |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** El 790k de créditos no tiene comando de re-cómputo: es orden de magnitud estimado (declararlo).

### Task 10: FIND-666 - metodología de 10 harnesses

- **Verificación real:** ✅ CÓDIGO-REAL (vivo) — los 10 ficheros conservan sus defectos (ningún commit de 665/917/1040 los tocó): `prefetch_comparison.py:222-223` OFF/OFF + `:296` escribe a `docs/BENCHMARKS.md` inexistente; `tests/prefetch_benchmark.rs:125-142` OnceLock one-shot y env set después del open; `benches/stress_test.rs:46` clave fija 500; `backend_compare.rs:8` sin required-features y sin vectores; `evals/memory_harness.py:384-390` short-circuit `_raw_sessions` con confidence 1.0; `precompute_embeddings.py` caché sin modo; `benchmark_datasets.rs` solo inserta; `benchmark_internal.rs` reporte en TempDir; `hnsw_pure.rs:59` clone dentro del timer; `incremental_bench.rs` recall con queries de entrenamiento.
- **Medición:** `rg -n "storage.get\(500\)|VANTADB_PREFETCH|_raw_sessions|vec.clone\(\)" benches/stress_test.rs benchmarks/prefetch_comparison.py evals/memory_harness.py benches/hnsw_pure.rs` → los defectos citados presentes
- **Gate Justificación:** defectos metodológicos que invalidan comparaciones publicadas; PR sin código de producción.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. cambian números publicados (re-medir y anotar fecha) · 2. caché LongMemEval regenerado · 3. no tocar el baseline canonical_p99.
- **Pre-mortem:** se rompe un bench que corre en CI; se "arregla" cambiando el número en vez del método.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`verify_changed` + `cargo check --benches` + `--tests --features rocksdb`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | bench de CI roto | `cargo check --benches` antes del commit | verify |
  | 🟢×🟡 | números publicados | re-medir y fechar; nunca editar el número a mano | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Es 1 PR de metodología: env `VANTADB_PREFETCH=enabled` en Test B, warmup, ruta canónica, 2 procesos para A/B, claves Zipf, required-features+vectores, `get` siempre contra `db.memory.get`, `(modo, sha256)` en caché, `search`+recall, reporte a metrics/, clone fuera del timer, queries held-out.

### Task 11: FIND-393 - artefacto versionado de recall

- **Verificación real:** ✅ CÓDIGO-REAL con matices — los 4 JSON no existen y están gitignored (`benchmarks/beir_recall_report*.json :159`, `evals/memory_*_report.json :161-162`); los scripts escriben en `metricas/` (ignorado `:171`): `beir_recall_bench.py:501`, `memory_bench.py:37`, `memory_harness.py:80`. Existe `evals/results/` versionado (78 archivos) pero ninguno contiene las cifras publicadas. BENCHMARKS.md ya declara el artefacto regenerable (§21 `:2091`). La fila cita `benchmarks/python_baseline.json` como versionado: no existe (stale).
- **Medición:** `git check-ignore -v benchmarks/beir_recall_report.json evals/memory_bench_report.json` → ignorados por .gitignore; `Test-Path` → False
- **Gate Justificación:** cierra el gap Regla 11 con un JSON chico y determinista en el carril ya versionado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. el reporte BEIR completo trae rutas absolutas y latencias no deterministas → versionar solo recall/nDCG · 2. datasets/cache no versionables · 3. drift si el resumen no se regenera.
- **Pre-mortem:** se commitea el JSON completo con rutas del host; el resumen queda stale.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (self-test de bench + diff de celdas) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | reporte completo en git | extraer solo celdas deterministas con `--summary-out` | verify |
  | 🟢×🟡 | drift | el verify re-corre y compara exacto | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `{fecha, máquina, commit, comandos, celdas}` para BEIR SciFact (recall@k/nDCG@10) y north-star (recall_all@5/any@5); `.gitignore` solo ignora `*.npz/*.err/*.log` en evals/results.

### Task 12: FIND-206 - runner Letta

- **Verificación real:** ✅ CÓDIGO-REAL — `adapters.py:445-464` LettaStore solo lanza `RunnerSkipped`, `:502-503` availability siempre skip, docs `evals/runners/README.md:52,95-96`, VER-09 `:64,159`; el self-test exige que Letta skipee (`head_to_head.py:399-403,414`). QA-level necesita LLM sí o sí (juez), offline solo plumbing con fake runner.
- **Medición:** `python evals/runners/head_to_head.py --check` → `letta | skip`; `python -c "import importlib.util as u; print(bool(u.find_spec('letta')))"` → False
- **Gate Justificación:** el skip ya está implementado y testeado; el residual real es lane owner.
- **Gate Result:** ✅ DO (re-definida: cierre documental; fake opcional)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. un harness fake certifica nada (pase vacuo) · 2. varianza/costo del juez LLM · 3. comparabilidad inválida (memoria agente-gestionada ≠ store).
- **Pre-mortem:** se construye el harness QA completo sin keys; se declara métrica con fake.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`--self-test` 10 checks + `--check`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | claim vacuo | documentar el límite; sin métricas de Letta | verify |
  | 🟢×🟡 | fake sin valor | solo si se extiende `_selftest`, nunca como certificación |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Si se quiere cobertura: fake de agente Letta + juez determinista fake en `_selftest`, sin claim de números.

### Task 13: FIND-443 - audit bindings

- **Verificación real:** ✅ CÓDIGO-REAL (paths adaptados FIND-1101) — S3-A2 ARREGLADO (`__all__` 22 en ambos), S3-A3 NO VERIFICADO, S3-A4 ARREGLADO (jerarquía 1:1 documentada), S3-A5/A6 ARREGLADOS (FIND-536/539: NOT_SUPPORTED explícito), **S3-A7 VIVO** (`SearchRequest` deserializa `sparse_vector` pero los builders pasan `query_sparse: None`, `wasm/src/lib.rs:1419,1558,1722`), S3-A8 PARCIAL (3 napi faltan; doc "Python-only" falsa para degree-centrality).
- **Medición:** `rg -n 'query_sparse: None' vantadb/wasm/src/lib.rs` → 3; `rg -n 'degree_centrality' docs/api/BINDINGS_NAMESPACES.md` → "Python-only"
- **Gate Justificación:** 2 vivos con fix barato; el resto se cierra con evidencia.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. wiring de `query_sparse` cambia ranking WASM existente (behavior change) · 2. fix solo-doc de A8 oculta una feature pedida · 3. A3 sin verificar.
- **Pre-mortem:** se rompe el search WASM por habilitar sparse; se documenta un gap como resuelto.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`cargo nextest -p vantadb-wasm` + npm test native + pytest) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | ranking WASM cambia | test sparse-query que fija el score antes/después | verify |
  | 🟢×🟡 | doc-only de A8 | declarar el gap como decisión, no como fix | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** A7: `query_sparse: req.sparse_vector.clone()` + sección sparse en `WASM_API.md`; A8: exportar las 3 napi o corregir `:352` y documentar.

### Task 14: FIND-444 - audit embeddings

- **Verificación real:** ✅ CÓDIGO-REAL por hallazgo — S3-B3 ARREGLADO (FIND-414), S3-B5 VIVO intencional (EMB-17), **S3-B6 VIVO** (`tools.rs:3865` hardcodea "multilingual-e5-small"), **S3-B7 PARCIAL** (sniffing FIND-703/704 pero no valida identidad; fallback acepta cualquier `*.onnx`), S3-B8 ARREGLADO, S3-B9 ARREGLADO (FIND-313/568), **S3-B14 VIVO** (`embeddings/sanity_embed.py:24-25` rutas al CWD), S3-B17 VIVO deliberado (P3).
- **Medición:** `rg -n 'multilingual-e5-small' vantadb-mcp/src/handlers/tools.rs` → `:3865`; `rg -n 'Path\(' embeddings/sanity_embed.py` → `:24-25`
- **Gate Justificación:** B6+B14 son <1h; B7 residual y B5 doc acotan el resto.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. B6 rompe tests que asertan el nombre · 2. B14 cambia la base y puede romper invocaciones desde repo root · 3. B7 desalinearse del loader otra vez (FIND-703).
- **Pre-mortem:** B14 se arregla con `__file__` y se rompe el uso desde la raíz; B6 devuelve otro id y cambia el manifest.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (nextest + `python embeddings/sanity_embed.py` desde otro CWD) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | B14 rompe invocación desde raíz | anclar con fallback a CWD si el path del repo no existe | verify |
  | 🟢×🟡 | B7 desalineado | test que compare contra el loader | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** B6: devolver el id resuelto por `embed_texts_via_provider`; B14: `pathlib.Path(__file__).resolve().parent`; B7: restringir a nombres candidatos del id o cruzar `dim` del manifest; B5: documentar la asimetría en la descripción de la tool.

### Task 15: FIND-335 - backfill de reviews EGO

- **Verificación real:** ✅ CÓDIGO-REAL con matices — los 4 task files tienen §Review degradado (self-review del implementador, "sin subagente disponible"): commits de la Ola 1 (`4fcafa30b`, `16fe0c0b0`, `7006c4580`, `62b355ece`, 2026-10-08, en develop y main, tag v0.9.0). `avance/activo/bindings.md:2273-2302` los registra sin veredicto. 0 menciones EGO en docs/dev/reviews/. Matices: las filas EGO-01..04 ya no existen en el Backlog (recrearlas o registrar en FIND-335) y el merge a main ya ocurrió (retrospectivo).
- **Medición:** `git show 4fcafa30b:docs/dev/tasks/EGO-01.md | Select-String 'Revisor'` → self-review degradado; `git tag --contains 4fcafa30b` → v0.9.0
- **Gate Justificación:** gate P2-01 pendiente declarado en la fila; el backfill es solo revisión + registro.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. reviews de commits viejos no certifican HEAD (EGO-03 siguió en `1a1d8b08a`) · 2. mismo modelo que implementó = no independiente · 3. task files inmutables en historia.
- **Pre-mortem:** se registra el veredicto en un task file histórico (no debe) o se da por bueno un review degradado.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (4 veredictos en FIND-335 + bindings) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | review no independiente | declararlo en cada veredicto | verify |
  | 🟢×🟡 | registro en sitio inmutable | solo avance/Backlog | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** 4 diffs: ~100/44/156/42 líneas. Si el appetite no permite 4 reviews completas: 1 completa + 3 con veredicto "no re-revisado, justificación".

### Task 16: FIND-446 - audit MCP/registry

- **Verificación real:** ✅ CÓDIGO-REAL por hallazgo — S5-A8 PARCIAL (`HTTP_API.md:776-798` ya documenta; vivo: `openapi.yaml` sin la ruta y `check_openapi_parity.mjs:16` fija solo `router.rs`), S5-A11 PARCIAL (websiteUrl ok; `0 packages, 0 remotes` justificado en `MCP_REGISTRY.md:42-51`, `:39-41` stale 0.8.0), **S5-A13 VIVO** (panics inline sin catch_unwind en dispatch local/proxy; JoinError descartado `:677`).
- **Medición:** `rg mcp/proxy docs/api/openapi.yaml` → 0; `rg -c catch_unwind vantadb-mcp/src` → 1 (test)
- **Gate Justificación:** A13 es un riesgo real de panic en servidor; A8 es un gate incompleto.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. merge de dos routers en el parity check · 2. `server.json` compartido con sync/check-npm · 3. `catch_unwind` no protege con `panic=abort`.
- **Pre-mortem:** el test de panic no se puede inyectar; se rompe el parity check.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`check_openapi_parity` + `nextest -p vantadb-mcp`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | parity de 2 routers | script acepta lista de fuentes con test | verify |
  | 🟢×🟡 | panic hook stderr | documentarlo | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** A8: parity a `[router.rs, vantadb-mcp/src/server.rs]` + path `x-internal` en openapi; A13: helper `catch_unwind(AssertUnwindSafe(..))` → `McpError::internal_error` + log del JoinError; A11: corregir `MCP_REGISTRY.md:39-41`.

### Task 17: FIND-449 - audit CI/release

- **Verificación real:** ✅ CÓDIGO-REAL por hallazgo — AUD-03 REFUTADA (release.yml con Trusted Publishing, sin `CARGO_REGISTRY_TOKEN`), AUD-05 REFUTADA en lo principal (`check-npm-versions.mjs:16-17` sin "NEVER published"; `TARGETS :42-54` sin vantadb-node) pero **vivo** la rama `never-published` muerta (`:116-121`), **AUD-07 VIVA** (`validate-docs-coverage.ps1:64-65` escanea 4 de 54 `.rs` de `src/sdk`: 38 de 176 `pub fn`; `:176-181` solo el bloque estático de 58 tools, no las 9 fuentes `tools.extend()`), **AUD-13 VIVA** (`release.yml:133-137`: sin PR de release-plz imprime y `exit 0`).
- **Medición:** `rg '^    pub .*fn ' src/sdk/builder.rs,... | Measure-Object` → 38 de 176; `(Get-ChildItem src/sdk -Recurse -Filter *.rs).Count` → 54
- **Gate Justificación:** un gate de cobertura que escanea el 7 % del SDK es un gate que no gatea; release exit 0 mudo lo mismo.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. AUD-07 ampliado puede ponerse rojo de golpe (exige baseline/excludes) · 2. AUD-13 fail-closed rompería runs legítimos → warning · 3. AUD-05 residual cosmético.
- **Pre-mortem:** ampliar el scan rompe el gate y se revierte; el retry de release agrega minutos.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`validate-docs-coverage` + actionlint) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | gate rojo masivo al ampliar | baseline/excludes declarados y medidos | verify |
  | 🟢×🟡 | release warning | 3×10 s retry + ::warning::, no exit 1 | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** AUD-05: borrar rama + fixture; AUD-07: `$sdkAll` a `src/sdk/**/*.rs` + módulos extendidos; AUD-13: retry + warning.

### Task 18: FIND-450 - audit harness W0

- **Verificación real:** ✅ CÓDIGO-REAL por hallazgo — AUD-04 ARREGLADO (AGENTS.md:760-774 documenta tokens reales; residuo `:772` omite la trampa del token vs OIDC), **AUD-10 VIVO** (`AGENTS.md:109,113` citan `CONSTRAINTS.md` a secas; el real es `docs/specs/CONSTRAINTS.md`), S5-A12 STALE (opencode.jsonc brain 16, config.rs confirma), AUD-08 PARCIAL (`SKILLS-MANIFEST.md:13-16` cita 196/197 y 160 global; hoy 7 proyecto y 341/326 global), AUD-09 STALE.
- **Medición:** `Test-Path .opencode/CONSTRAINTS.md` → False; `Test-Path docs/specs/CONSTRAINTS.md` → True; `(Get-ChildItem ~/.agents/skills -Directory).Count` → 341
- **Gate Justificación:** 2 citas rotas/desactualizadas, fix de 30-60 min.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. `.opencode` tiene cambios sin commitear de otro carril (no mezclar) · 2. números que vuelven a envejecer · 3. Gate H.
- **Pre-mortem:** se fijan números nuevos que envejecen otra vez; se mezcla WIP ajeno en el commit del harness.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`harness contract` en `.opencode`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | números que envejecen | citar el comando de medición (lección FIND-825) | verify |
  | 🟢×🟡 | WIP ajeno | commit solo de los 2-3 ficheros propios | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** AUD-10: `docs/specs/CONSTRAINTS.md`; AUD-08: conteos medidos o comando.

### Task 19: FIND-451 - audit packaging

- **Verificación real:** ✅ CÓDIGO-REAL con re-definición — AUD-11 ya no es riesgo de release (los twins openai/ollama salieron del release, FIND-273, `PUBLISH.md:319-321`), pero **vivo** la colisión de nombres PyPI entre `integrations/{openai,ollama}/pyproject.toml:6` y `providers/{openai,ollama}/pyproject.toml:6`; S3-B15 ARREGLADO (FIND-641: `setup-embeddings.ps1:502` strict_embeddings=true).
- **Medición:** `rg -n 'name = "vantadb-(openai|ollama)"' integrations/*/pyproject.toml providers/*/pyproject.toml` → 4 hits (colisión)
- **Gate Justificación:** colisión de nombres en un publish manual = riesgo real y fix de 3 líneas + test.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. renombrar la distribución (no el módulo) · 2. reintroducir el claim de fallback en docs · 3. romper test_pins.
- **Pre-mortem:** se renombra el módulo en vez de la distribución; se rompe el import.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`pytest integrations/test_pins.py` + rg) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | módulo renombrado | solo `name` de la distribución | verify |
  | 🟢×🟡 | docs stale | no reintroducir "falls back to dummy" |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Renombrar a p.ej. `vantadb-openai-adapter` + assert en `test_pins.py`.

### Task 20: FIND-456 - audit harness W0 wave

- **Verificación real:** ✅ CÓDIGO-REAL con correcciones — W0-03 PARCIAL (`release-ci.md:40` sigue "hoy hay 8 instancias"; AGENTS.md ya manda medir; lectura fechada caduca: hoy 36/0), W0-04 REFUTADA como defecto con drift nuevo (15 commands vs 13 en la tabla), W0-05 ARREGLADA en forma (fórmula única; números driftan: 341/326 vs 340/325 citado), W0-06 STALE.
- **Medición:** `(Select-String -Path .github/workflows/*.yml -Pattern '^\s*continue-on-error:').Count` → 36; `(Get-ChildItem .opencode/commands -File).Count` → 15
- **Gate Justificación:** 1 vivo residual (regla con número congelado) + 2 lecturas fechadas a refrescar.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. `.opencode` con WIP ajeno (ahead 6) · 2. números que envejecen · 3. Gate H.
- **Pre-mortem:** se mezcla WIP ajeno en el commit del harness; se reemplaza un número por otro.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (harness contract) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | WIP mezclado | commit por paths propios | verify |
  | 🟢×🟡 | número congelado | "el número no se cita: se mide" + comando | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `release-ci.md:40` → redacción de AGENTS.md:597 + comando; Entry Points: 2 filas telemetry; conteos de skills: lecturas fechadas o comando.

### Task 21: FIND-460 - audit embeddings W4

- **Verificación real:** ✅ CÓDIGO-REAL con correcciones — W4-05 STALE (lock tiene 9 de 10 ONNX, `download.py:504-541` exige 1:1; merge_lock acumulativo por diseño), W4-06 ARREGLADO/MEJORADO (FIND-1041 deriva piso y techo), W4-07 VERIFICADO sin acción (`verify_pyi.py` 8 métodos), W4-08 PARCIAL (comentarios `download.py:71` y `:380` dudosos: qwen exento, manifest de 10), W4-09 artefacto local `_embed_scratch` (basura gitignored, ningún script lo referencia), W4-10 VERIFICADO sin acción.
- **Medición:** `python -c "import json;print(len(json.load(open('embeddings/manifest.lock'))['models']))"` → 9; `Test-Path embeddings/_embed_scratch` → True
- **Gate Justificación:** 2 comentarios stale (15 min) + limpieza local; el resto se cierra.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. el lock fail-closed rompe a propósito ante un modelo nuevo sin pin · 2. `_embed_scratch` puede ensuciar el skip de descarga · 3. descripción del Backlog desactualizada (4→9).
- **Pre-mortem:** se toca el lock y se rompe `--check`; se borra un directorio que alguien usa.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`download.py --check` offline + `pytest test_pins`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | lock tocado | no tocar el lock; solo comentarios | verify |
  | 🟢×🟡 | scratch en uso | verificar que ningún script lo referencia antes del rm | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Corregir/borrar los claims de `download.py:71,380`; `rm` del `_embed_scratch` local; actualizar la descripción del Backlog (no el lock).

### Task 22: FIND-452 - re-verificación runtime del audit

- **Verificación real:** ✅ CÓDIGO-REAL con el bloqueo REFUTADO — el gap está documentado (`audit-deep-sintesis…:36-46`: "BLOCKED: no se pudo ejecutar codigo Rust"), pero hoy cargo 1.95.0 y nextest 0.9.133 existen y el perfil audit está configurado. Sigue sin segundo autor. El "141" de la fila no es §1 (es el ledger); la síntesis cuenta 84.
- **Medición:** `cargo --version` → 1.95.0; `cargo nextest --version` → 0.9.133; `rg -n 'global-timeout' .config/nextest.toml` → `:124`
- **Gate Justificación:** la re-verificación runtime de una muestra es posible hoy y cierra el gap declarado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. correr sobre working tree sucio repite la trampa HEAD vs árbol · 2. audit con 2 hilos oculta flakes de contención · 3. timeout 30m.
- **Pre-mortem:** se corre con el árbol sucio y los veredictos no son sobre HEAD; se re-verifica lo trivial.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (veredicto por hallazgo en el task file) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | árbol sucio | worktree limpio a HEAD para la muestra | verify |
  | 🟢×🟡 | flakes ocultos | declarar el perfil (audit 2 hilos) y que chaos/stress son aparte |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Muestra: `cargo nextest run --profile audit -p vantadb` + `--run-ignored ignored-only` de los 5 justificados + `cargo bench --bench scores_semantics` + gates de docs. Anotar CONFIRMADO-EN-RUNTIME / NO-EJECUTABLE / SIGUE-ESTÁTICO por hallazgo.

### Task 23: FIND-309 - firma del export (propuesta Gate D)

- **Verificación real:** ✅ CÓDIGO-REAL — `impl_export.rs:34` `limits` declara literal "there is no engine key and no digital signature"; `ExportManifest` (`record.rs:749-764`) sin campo de firma; `verify_export_integrity` (`:392-445`) solo compara sha256; `attestation.rs:827` repite el contrato (test pin `:1633`; el `:731` de la fila es stale). Cero firmas en el árbol (`rg -i 'ed25519|ML-DSA|dalek' src Cargo.lock` → 0); disponibles `ring` (opcional bajo encryption) y `hmac` bajo server.
- **Medición:** `rg -n 'no engine key and no digital signature' src/sdk/serialization/impl_export.rs` → `:34`; `rg -i 'ed25519|ML-DSA|dalek' src Cargo.lock | Measure-Object` → 0
- **Gate Justificación:** la fila dice «vanta-audit decide primero»: el entregable correcto es la propuesta, no la implementación.
- **Gate Result:** ✅ DO (propuesta de decisión)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. exports viejos (sin campo → `unsigned`, nunca `ok`) · 2. no hay clave de firma hoy (el master key es AES simétrico) · 3. implementar antes de la decisión viola el orden.
- **Pre-mortem:** se elige esquema y clave sin decisión y se rompe compat de import.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (doc de propuesta + task file; sin cambio de formato) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | esquema equivocado | propuesta con alternativas y criterios, decide Gate D | verify |
  | 🟢×🟡 | compat de exports | status `unsigned` explícito en el diseño | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Diseño propuesto: firma del manifest canónico (`serde_json::to_vec_pretty` `:87`) con `signature`+`signer`/`algorithm` `#[serde(default)]` y `ExportIntegrityVerification.status` (`ok_signed`/`unsigned`/`bad_signature`). Alternativas: ring HMAC vs Ed25519, engine key vs caller-provided.

### Task 24: FIND-458 - audit bindings W2

- **Verificación real:** ✅ CÓDIGO-REAL (paths adaptados) — 7 hallazgos W2-01..07 todos vivos pero 5 sin acción de código: W2-01/02/03/05/07 verificados (0 unsafe en 4 crates, stub drift existe, ffi-core zero-deps, zero-norm paralelo, target version_coherence existe y se invoca). Accionables: **W2-04** (`put_batch`/`put_batch_raw` en `vantadb-python/src/lib.rs:979/1016`; `AGENTS.md:678` cita `:702/:811` = 3ª deriva) y **W2-06** (`vanta-proxy/src`: 33 ficheros, 139 `pub fn`).
- **Medición:** `rg 'fn put_batch' vantadb-python/src/lib.rs` → `:979`, `:1016`; `rg -c '^\s*pub fn ' vanta-proxy/src` → 139
- **Gate Justificación:** el riesgo real es la erosión de referencias file:line; el resto es veredicto.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. AGENTS.md compartido con 450/456 (waves distintas), 2. decidir deprecar `put_batch_raw` toca API, 3. FIND-443 se solapa.
- **Pre-mortem:** se actualiza la línea y vuelve a derivar; se depreca la raw sin aviso.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (docs gates + nextest python) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | línea stale otra vez | citar por símbolo, no por línea donde se pueda | verify |
  | 🟢×🟡 | deprecación raw | ventana + DEPRECATIONS, no borrado | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** AGENTS.md:678 a `:979/:1016`; API-02 o deprecar raw con ventana; W2-06: excepción documentada o wave de frontera del proxy.

### Task 25: FIND-459 - audit server/MCP W3

- **Verificación real:** ✅ CÓDIGO-REAL con números stale — de 6 IDs (W3-02..07), 5 son Info verificados sin acción (parity OpenAPI OK 40 paths, auth sólida con FIND-1044, rate limit con FIND-1061, proxy 1:1, separación por dominio) y **W3-06 VIVO**: no existe gate del conteo de tools de `MCP.md`/`SKILL.md` (solo se valida su versión en `docs-gates.yml:317-321`).
- **Medición:** `rg -n 'handle_tools_list|check_mcp_parity' vantadb-mcp/src scripts` → no hay `check_mcp_parity`; parity OpenAPI re-corrido: 40 paths → `Parity OK`
- **Gate Justificación:** 1 vivo de 2-4h (un gate de docs) vs 1-2sem estimado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d (re-definido) · es ahora.
- **Top 3 riesgos:** 1. el conteo de tools cambia por carriles (pin 88), 2. MCP.md/SKILL.md divergen (84 listed/90 defined en SKILL.md), 3. el gate puede ser frágil.
- **Pre-mortem:** el gate compara contra un número pinneado que envejece; se bloquea el merge por un tool nuevo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`node scripts/check_mcp_parity.mjs` + docs gates) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | gate frágil | comparar conjuntos (nombres) no solo conteo; mensaje con diff | verify |
  | 🟢×🟡 | divergencia MCP.md/SKILL.md | incluirlos ambos en el gate | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `scripts/check_mcp_parity.mjs`: extraer tools de `handle_tools_list` y contrastar con `MCP.md` + `skills/vantadb-mcp/SKILL.md`; cablear en `docs-gates.yml`.

### Task 26: FIND-165 - RFC 9457 problem+json

- **Verificación real:** ✅ CÓDIGO-REAL — `rg -c 'problem+json' src` → 0; `src/server/errors.rs` (416 L) centraliza `status(e)` `:39`, `log_error` `:83` y 7 builders (`:20,122,149,169,189,199,211`) que emiten `{success:false, error|data, code}` como `application/json`; `ERROR_HANDLING.md:481-486` ya documenta la decisión; `openapi.yaml` define `ErrorResponse` (`:2798`) con 71 usos de `application/json`; 18 call sites de `errors::` en `src/server`.
- **Medición:** `rg -c 'problem\+json' src` → 0; `rg -n 'errors::' src/server | Measure-Object` → 18
- **Gate Justificación:** decisión del owner ya tomada (2026-09-27, FIND-161): es ejecutable sin Gate D.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. breaking para clientes HTTP (desktop/proxy) que parsean `success/error/data` · 2. el campo `data` vs `error` ya diverge · 3. openapi deriva (dice 0.4.0 vs workspace 0.7.0→hoy 0.10.0).
- **Pre-mortem:** se cambia el envelope sin transición y rompe consumidores; openapi queda desactualizado.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`cargo test --features server` + header assert) · Commit ✅ · Release N/A (breaking declarado para el lead)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | clientes rotos | mantener `code` como extension member y actualizar todos los tests; `feat!` | verify |
  | 🟢×🟡 | openapi stale | actualizar `ErrorResponse`+responses en el mismo commit | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `ProblemDetails` central con `type`/`title`/`status`/`detail`/`instance` + `code` flatten; reusar `status(e)` y `log_error` como único choke point; actualizar openapi, `HTTP_API.md` §Error responses y `ERROR_HANDLING.md` §7; tests `:290,:319,:351` a assert header y code.

### Task 27: FIND-511 - rename feature-freez (en main)

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — el directorio `feature-freez/` **existe solo en `main`** (`git ls-tree main --name-only | Select-String feature-fre`), no en este worktree de develop (`Test-Path` False). Refs: en develop 8 (todas en `plans/archive`), en main 44 ficheros con 34 activas (CI, Cargo.toml, dependabot, osv-scanner, release-plz, opencode.jsonc, docs vivas) y 10 históricas.
- **Medición:** `git grep -l 'feature-freez' main | Measure-Object` → 44; `rg -n 'feature-freez' .github/workflows docs/dev/plans .gitignore Cargo.toml` (develop) → 8
- **Gate Justificación:** typo en nombre de carpeta que entra en paths de CI; rename acotado con refs medibles.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. `main` compartido: conflictos de merge con develop y con ramas/PRs abiertas · 2. worktrees con checkout viejo · 3. case-insensitivity de Windows NO aplica (freez→freeze difiere en letra).
- **Pre-mortem:** se renombra solo en un worktree y las refs de otros quedan rotas.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`rg` filtrado a paths activos → 0) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | conflicto en main | hacerlo en un worktree sobre main y actualizar refs activas en el mismo commit | verify |
  | 🟢×🟡 | ramas viejas | anotar excepción en la fila | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Si el orquestador no puede crear un worktree sobre main en esta corrida, entregar el mapeo de refs activas + el comando exacto y marcar INCOMPLETO con el motivo (no tocar main desde develop).

### Task 28: FIND-593 - cifrado P3 (quick wins)

- **Verificación real:** ✅ CÓDIGO-REAL por hallazgo (8) — #1 VIVO (allocator instalado antes de `persist()`, `registry.rs:641-669`), #2 PARCIAL (tabla global con purga RAII; falta EncryptionContext), #3 VERIFICADO (variant solo en tests), #4 PARCIAL (caveat AEAD solo en WalChainReport; el CLI sigue diciendo "tamper-evident"), #5 VIVO (doc sobrevende, `serialize/crypto.rs:328-346`), #6 PARCIAL (deprecada, sigue `pub`), #7 VERIFICADO (`#![allow]` a nivel crate), #8 VERIFICADO en coste (4 artifacts fsync) y REFUTADA la mitad read-only (open_existing nunca persiste, test `:1194`).
- **Medición:** `rg -n 'persist\(\)' src/crypto/registry.rs` y `rg -n 'begin_epoch\(' src` → 8 sitios; `rg -n 'impl Drop for' src/crypto/registry.rs` → purge RAII
- **Gate Justificación:** quick wins acotados con test de failpoint existente; el resto requiere Gate D o FIND propia.
- **Gate Result:** ✅ DO (subdividida: A quick wins)
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. #1 toca persistencia de epoch (durabilidad crítica: epoch durable antes de cifrar), 2. #2 toca los 4 write paths, 3. #7 puede destapar expects reales.
- **Pre-mortem:** un cambio en el orden allocator/persist deja un epoch sin persistir o un allocator huérfano.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`nextest -E 'test(crypto) or test(registry)'` + failpoints) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | epoch no durable | failpoint `registry_persist_before_rename` + test de rollback existente | verify |
  | 🟢×🟡 | expects reales | `cargo clippy -D warnings` con el allow por función | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** 593A (esta): #1 persist-before-install o rollback en Err, #4 texto AEAD en CLI + limits en JSON, #5 reescribir doc, #7 allow por función. 593B (Gate D): #3 variant, #6 quitar API, #8 bench W7. 593C (FIND propia): #2 EncryptionContext.

### Task 29: FIND-182 - batching patas diferidas

- **Verificación real:** ✅ CÓDIGO-REAL — entregado: `InsertBatchConfig` (`config.rs:205-229`, default `enabled: true` por ACT-03), worker group-commit (`ingestion.rs:53,263-308`), `batch_insert_with_opts` (`insert.rs:979`)/`insert_batch` (`:1248`). FALTAN las 2 patas: (a) segmentos appendables (solo infra de compactación; ADR-0037 (d) mantiene el lock) y (b) variant engine-level (sin coordinator/watermark: `WalBatchConfig`/`wal_group_commit` no existen). ADR-0038 sigue `proposed` (`:219-263`).
- **Medición:** `rg -n 'WalBatchConfig|wal_group_commit|group_commit_loss_window' src` → 0; `rg -n 'segment_optimizer' src/config.rs` → `:349` (presupuesto de compactación, no segmentos)
- **Gate Justificación:** la evidencia nueva (FIND-1039: batching 1.05× pareado, HNSW 97.8 % del hold) obliga a decidir con medición antes de construir.
- **Gate Result:** ✅ DO (con re-definición esperada por medición)
- **Shape Up:** problema correcto · appetite 3d (no 1sem) · es ahora.
- **Top 3 riesgos:** 1. ack-antes-de-fsync = mentira de pérdida, 2. ERR-010 (WAL y HNSW comparten guard con flush), 3. deadlock: insert_lock no reentrante, orden global MUST.
- **Pre-mortem:** se implementa el watermark y se ackea antes del sync; se rompe el orden de locks.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (bench before/after + tests de deadlock/reopen) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | ack sin fsync | ack solo post-sync; watermark SeqCst; test de reopen | verify |
  | 🟡×🔴 | deadlock | respetar orden global; nunca re-adquirir bajo guard | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Medir primero: `ingestion_concurrent --features async-ingestion -- "wire06_paired_ab"` y `"find1039_hold"` + `wal_throughput`. La pata (b) no sube el techo mientras HNSW domine: la palanca real es `CPIndex::insert_hnsw` (candidato de perfilado). Si no entra: decisión documentada + FIND.

### Task 30: FIND-647 - mnemonic BIP-39

- **Verificación real:** ✅ CÓDIGO-REAL — `resolve_master_key_material_strict` (`src/crypto.rs:343-358`): env→`decode_hex` (`:349`), fichero (`:570`), comando (`:596`); sin dep mnemonic (`rg -i 'mnemonic|bip39' Cargo.toml` → 0); contrato público "hex 32-byte" (`KEY_RUNBOOK.md:62-64`, `CONFIGURATION.md:83-85`); la master key nunca se persiste → mnemonic es entrada aditiva, la **dep nueva es Gate D**.
- **Medición:** `rg -c 'mnemonic|bip39' Cargo.toml` → 0; `rg -n 'fn decode_hex' src/crypto.rs` → `:1200`
- **Gate Justificación:** mejora de UX de clave con riesgo bajo de formato; la dep se decide en Gate D con evidencia (cargo bloat, licencia).
- **Gate Result:** ✅ DO (con Gate D para la dep)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. pasar la frase a `Cipher::new` como passphrase (PBKDF2 → otra clave) en vez de decodificar a entropía, 2. mnemonic válido distinto = clave equivocada silenciosa, 3. passphrase BIP-39 opcional.
- **Pre-mortem:** se implementa PBKDF2 y las bases existentes no abren; se ignora una passphrase.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (vectores Trezor + round-trip + error sin frase) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | clave distinta por mnemonic | `to_entropy()` (24 palabras = 256 bits), test round-trip hex vs mnemonic | verify |
  | 🟢×🟡 | passphrase ignorada | rechazo explícito si viene |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Helper único `decode_key_material(&str) -> Result<Zeroizing<Vec<u8>>>`: hex primero, si falla BIP-39 (`to_entropy`), reusado en las 3 fuentes y `cli_handlers/encryption.rs:106`. Dep `bip39` con `zeroize`, Gate D + `deny.toml` + feature-gate bajo `encryption`.

## Notas del run

- **Paso 0 (2026-12-17):** 30/30 digests por subagente read-only en tandas de 5 (Regla 10e). Re-definidas con evidencia: FIND-174, FIND-395, FIND-464, FIND-465, FIND-198, FIND-462, FIND-463, FIND-442, FIND-205, FIND-666, FIND-393, FIND-206, FIND-443, FIND-444, FIND-335, FIND-446, FIND-449, FIND-450, FIND-451, FIND-456, FIND-460, FIND-452, FIND-309, FIND-458, FIND-459, FIND-165, FIND-511, FIND-593, FIND-182, FIND-647. Muchas filas del Backlog resultaron stale (arregladas o sobredimensionadas): el digest fija el alcance real.
- **plan-adjust [2026-12-17]:** las 30 filas pasan a ✅ DO; FIND-593 se subdivide (A quick wins en este plan, B/C a Gate D/FIND) y FIND-182 se re-define a decisión medida.
