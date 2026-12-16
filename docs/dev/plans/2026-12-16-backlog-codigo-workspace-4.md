---
title: "Plan de ejecución: backlog de código workspace 4 (20 tareas con Paso 0 verificado)"
kind: plan
status: active
description: "Cuarto lote de 20 tareas de código del workspace, cada una verificada por un subagente de Paso 0 (premisa medida, approach a reusar, relaciones/dependencias, riesgos y verify). 7 waves por solape de ficheros; todas se ejecutan. FIND-756 se reemplazó por FIND-937 (ya estaba resuelta en HEAD)."
---

# Plan de Ejecución: backlog de código workspace 4 (20 tareas con Paso 0 verificado)

> **Inicio:** 2026-12-16
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-16) — filas `FIND-193`, `FIND-274`, `FIND-476`, `FIND-1011`, `FIND-1058`, `FIND-311`, `FIND-917`, `FIND-512`, `FIND-687`, `FIND-665`, `FIND-405`, `FIND-394`, `FIND-937`, `FIND-308`, `FIND-510`, `FIND-772`, `FIND-263`, `FIND-671`, `FIND-685`, `FIND-320` de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` · **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → base ci-cd-and-automation, doubt-driven-development, campaign-executor, progreso; skills de la sesión: spec-driven-development, writing-plans, plan-batch
> **Paso 0:** 20/20 tareas verificadas por subagente read-only en tandas de 5 (Regla 10e). FIND-756 se reemplazó por FIND-937: su premisa quedó refutada a HEAD (ya arreglada en `5a206d93f`, 9/9 tests de linaje).

> **Regla del lote (H-05):** el lote lo listó el usuario con el criterio «nada fuera del
> workspace»: cada fila es ✅ DO, ninguna requiere publicar, cuentas, servicios externos ni
> decisiones de terceros. Ningún DEFER/SKIP sin `Pregunta:` + `Respuesta:` literales del owner
> en la fila. Sin `SPEC.md` en el repo y con los contratos definidos en cada fila (más el
> digest de Paso 0): no se genera spec nueva.

## Norma transversal de referencias (aplica a TODAS las tareas)

Toda tarea de código lee, **antes de actuar**, `.opencode/references/clean-code-clean-architecture.md` (mínimo el **Apéndice V**) y cierra exigiendo `/cleanCA` sobre el scope tocado. Las references por tipo de tarea y el piso de skills por rol están en `.opencode/references/agent-skills-selection.md`; el área de reglas dura del fichero tocado (`.opencode/rules/<area>.md`) es obligatoria y lazy.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 20 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 0 incógnitas abiertas (Paso 0 resuelto en las 20) · ⬇️ downhill = 20 tareas

**Waves:** 0 = quick wins de harness/task-system · 1 = importers + search + deps · 2 = retiro de superficie + benches + ADR gate · 4 = payload + receipts + tamaño + nightly · 5 = linaje + docs TS · 6 = ANN + CAS · 7 = contrato de recall (pesada, sola). Un solo escritor por fichero dentro de una wave.

**Checkpoints:** tras wave 2 → `dev-tools/verify_changed.ps1`; tras wave 4 → suite acotada por crate; cierre → `dev-tools/verify.ps1`.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-193 | 0 | `.opencode/task-system/mcp/campaign-server.mjs` · `parsers.mjs` | — | `budgetStatus`/`consumeBudget`/`campaign_verify_cmd` dejan de re-resolver el plan y respetan un `planFile` explícito | `docs/dev/tasks/FIND-193.md` | 1d | 🟡 1h | 🟡 P2 | 🟨 | ⬜ PENDING |
| FIND-274 | 0 | `dev-tools/check-harness-contract.mjs` · `docs/dev/tasks/**` | — | el contrato rechaza task files completed en la raíz, basenames duplicados entre raíz/complete/closed e ID reusado | `docs/dev/tasks/FIND-274.md` | 1d | 🟢 1-2h | 🟢 Baja | 🟦 | ⬜ PENDING |
| FIND-476 | 0 | `release-plz.toml` · `vanta-memory/Cargo.toml` · `vanta-memory/README.md` · `docs/api/VANTA_MEMORY.md` | — | las 4 referencias a `docs/dev/tasks/DIST-01.md` apuntan a docs existentes (no se recrea el task file) | `docs/dev/tasks/FIND-476.md` | 1d | 🟢 1h | 🟢 Baja | 🟦 | ⬜ PENDING |
| FIND-1011 | 0 | `.git/config` del padre (sección submodule stale) | — | la sección `submodule..opencode` stale se retira sin tocar el gitdir vivo de `.opencode` | `docs/dev/tasks/FIND-1011.md` | 1d | 🟢 1h | 🟢 Baja | 🟦 | ⬜ PENDING |
| FIND-1058 | 1 | `docs/api/DEPRECATIONS.md` | — | la tabla refleja ventanas vigentes (sin vencidas/contradictorias) y los deprecados públicos registrados o exentos | `docs/dev/tasks/FIND-1058.md` | 1d | 🟡 2-3h | 🟡 Media | 🟦 | ⬜ PENDING |
| FIND-311 | 1 | `src/sdk/importers/` · `docs/api/MEMORY_INTERCHANGE_FORMAT.md` · `Cargo.toml` | — | existen conversores de los formatos de frontera documentados con tests sobre fixtures | `docs/dev/tasks/FIND-311.md` | 3d | 🟢 2-4h | 🟢 Baja | 🟨 | ⬜ PENDING |
| FIND-917 | 1 | `src/sdk/search/{vector,mod,hybrid,lexical}.rs` · `evals/` | — | el soak queda ≤2× o el techo alcanzado se declara con evidencia y el sha256 de recall no empeora | `docs/dev/tasks/FIND-917.md` | 3d | 🟡 4-8h | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-512 | 1 | `.github/dependabot.yml` | — | los directorios de dependabot existen en el árbol actual (sin paths muertos tras FIND-1101) | `docs/dev/tasks/FIND-512.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-687 | 2 | `src/python.rs` · `src/integrations.rs` · `src/cli_server.rs` · `Cargo.toml` · `DEPRECATIONS.md` | FIND-1058 en wave 1 (DEPRECATIONS.md) | la superficie muerta queda deprecada con ventana y `cli_server` conservado como shim hasta migrar sus 29 consumidores | `docs/dev/tasks/FIND-687.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-665 | 2 | `benchmarks/criterion_baseline.json` · `scripts/bench_regression.py` | — | el gate rechaza un baseline PLACEHOLDER y hay baseline real capturado por la maquinaria existente | `docs/dev/tasks/FIND-665.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-405 | 2 | `.github/workflows/ci-rust.yml` (adr-gate) | — | el ADR Gate usa la superficie real de API (`check-api-docs.mjs --changed`) en vez del árbol de paquete | `docs/dev/tasks/FIND-405.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-394 | 3 | `.github/workflows/nightly.yml` · `docs/user/operations/BENCHMARKS.md` | FIND-665 en wave 2 (BENCHMARKS.md) | `canonical_p99` tiene medición acotada en PR o el compile-gate se declara suficiente por escrito | `docs/dev/tasks/FIND-394.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-937 | 3 | `src/storage/engine/get.rs` · `src/sdk/search/lexical.rs` · `src/sdk/serialization/` | FIND-917 en wave 1 (lexical.rs) | el gate relacional corre ANTES del decode de metadata (máscara por filtros) con digest de recall intacto | `docs/dev/tasks/FIND-937.md` | 3d | 🟡 1-2d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-308 | 3 | `src/sdk/api/memory.rs` · `src/cli.rs` · `src/cli_handlers/crud.rs` · `vantadb-mcp/src/handlers/tools.rs` | FIND-685 en wave 5 (memory.rs/tools.rs) | `put_batch_certified` emite un recibo verificable por registro y CLI/MCP lo exponen | `docs/dev/tasks/FIND-308.md` | 3d | 🟡 1-2d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-510 | 3 | `scripts/verify-release.ps1` | FIND-687 en wave 2 (Cargo.toml) | un umbral de tamaño del `.crate` gatea el release con fixture grande → FAIL | `docs/dev/tasks/FIND-510.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-772 | 4 | `vanta-memory/src/core/{scene,profile}/` · `vanta-memory/src/core/record/l1_writer.rs` · `vanta-memory/examples/lineage_audit.rs` | FIND-756 ya resuelta (5a206d93f) | existe un pase de backfill idempotente (o la decisión escrita de no hacerlo) con evidencia medida | `docs/dev/tasks/FIND-772.md` | 3d | 🟡 no medido | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-263 | 4 | `scripts/docs/check-doc-examples.mjs` · `docs/api/TS_SDK.md` | FIND-917 en wave 1 (docs de search si los toca) | los fences TS de docs/ se validan con el extractor existente (sin typedoc) | `docs/dev/tasks/FIND-263.md` | 3d | 🟡 1-2d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-671 | 5 | `src/index/{port_impl,graph/core,graph/types,search/nearest,ivf}.rs` · `benches/hnsw_recall_ef.rs` · `vantadb-python/src/lib.rs` · `src/sdk/search/lexical.rs` | FIND-937 en wave 3 (lexical.rs) | métrica de build y query coinciden (o warn), IVF construye determinista y el sweep m=32 queda medido | `docs/dev/tasks/FIND-671.md` | 3d | 🟡 2-3d | 🟡 Media | 🟧 | ⬜ PENDING |
| FIND-685 | 5 | `src/sdk/types/record.rs` · `src/sdk/api/memory.rs` · `vantadb-mcp/src/handlers/tools.rs` · `src/server/handlers.rs` | FIND-308 en wave 3 (memory.rs/tools.rs) | `expected_version` opcional en put/batch/MCP con conflicto tipado (409) y all-or-nothing en batch | `docs/dev/tasks/FIND-685.md` | 3d | 🟡 2-3d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-320 | 6 | `vanta-memory/src/core/hooks/auto_recall.rs` · `src/rbac.rs` | FIND-772 en wave 4 (vanta-memory) | existe un `retrieve()` unico que compone trust + conflicto + abstención, opt-in y byte-idéntico por default | `docs/dev/tasks/FIND-320.md` | 3d | 🟡 3-5d | 🟡 Media | 🟧 | ⬜ PENDING |

### Task 1: FIND-193 - ambiguity de planFile en budgetStatus/verify_cmd

- **Verificación real:** ✅ CÓDIGO-REAL — `budgetStatus` (`campaign-server.mjs:380-381`) re-resuelve con `findPlanFile` descartando el `planFile` del caller; `findPlanFile` (`:69-83`) lanza `Ambiguous active plan` con 2+ planes recientes; `campaign_get_next_task` acepta `planFile` (`:555`) pero `:638` vuelve a caer; `campaign_verify_cmd` (`:1423-1431`) no tiene parámetro `planFile`; mismo defecto en `campaign_budget_status`/`budget_reset`.
- **Medición:** `rg -n "function budgetStatus" .opencode/task-system/mcp/campaign-server.mjs` → `:380`; `rg -n "findPlanFile\(" …` → 10 call sites; `rg -n "planFile: z\.string" …` → 12 tools (verify_cmd no está)
- **Gate Justificación:** la ambigüedad revienta incluso pasando `planFile` explícito, y el bug ya bloqueó runs (`exit -1` mudo repetido en este workspace).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (multi-plan real) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. el throw con 0 `planFile` es intencional (MEM-51) y debe seguir loud · 2. compat de firmas (`hardening.test.mjs:128`, `state-persistence.test.mjs:96`) · 3. `:1491,:1503,:1551` deben hilar el mismo planPath o divergen.
- **Pre-mortem:** se relaja el error en vez de resolver la ambigüedad; un planFile inválido se acepta sin validar.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`node --test` + contrato) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | se pierde el error loud | test: 2 planes sin planFile → sigue lanzando | verify |
  | 🟢×🟡 | firmas rotas | compat en tests existentes | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix: pasar el `planPath` ya resuelto a `budgetStatus`/`consumeBudget`/`refundBudget`/`budgetReset`; agregar `planFile` opcional a `campaign_verify_cmd` y mapear ambigüedad a `budgetUnavailable` (`:1441-1443`). Reusar `resolvePlan` + `withPlanLock`.

### Task 2: FIND-274 - task files completed en la raíz

- **Verificación real:** ✅ CÓDIGO-REAL re-definida — los 12 PROV-01..12 ya no existen (purgados `85cbe5579`, `2cbe9fe9f`); persiste el problema general: **233 task files en la raíz con `status: completed`**, **8 pares raíz∩complete idénticos**, **2 IDs reusados** (FIND-98, FIND-343).
- **Medición:** `(Get-ChildItem docs/dev/tasks -File | ? { Select-String $_ "^status:\s*completed" -Quiet }).Count` → 233; pares duplicados → 8
- **Gate Justificación:** un ID reusado rompe el grep por ID; el guard es barato y mecánico.
- **Gate Result:** ✅ DO (re-definida a guard)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. mover completed a complete/ no rompe resolvers (fallback documentado) pero renombrar IDs sí · 2. la purga ya borró contenido (solo por git) · 3. el guard puede romper por allowlist.
- **Pre-mortem:** el guard bloquea commits legítimos; se mueven ficheros referenciados.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`node dev-tools/check-harness-contract.mjs --root .`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | guard con falsos positivos | allowlist declarada y mensaje que diga cómo salir | verify |
  | 🟢×🟠 | mover fichero referenciado | verificar refs antes de mover (Regla 0) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix: mover los completed a `complete/` en lote, borrar los 8 duplicados de raíz y resolver los 2 IDs reusados con prefijo de campaña; guard en `check-harness-contract.mjs` (basenames raíz ∩ complete/closed = 0; raíz completed = 0 o allowlist). La fila del Backlog cita paths inexistentes (`PROV-12.md`): al cerrar, se retira.

### Task 3: FIND-476 - DIST-01.md referenciado y borrado

- **Verificación real:** ✅ CÓDIGO-REAL con refs ampliadas — el doc no existe (`Test-Path` False en tasks/, complete/, closed/); existió (169 líneas) y se borró a propósito (`2cbe9fe9f`, purga de 508 COMPLETED pedida por el owner). Hoy hay **4 refs vivas**, no 2: `release-plz.toml:83`, `vanta-memory/Cargo.toml:16`, `vanta-memory/README.md:7`, `docs/api/VANTA_MEMORY.md:37`.
- **Medición:** `rg -n "docs/dev/tasks/DIST-01\.md" release-plz.toml vanta-memory/ docs/api/` → 4 matches
- **Gate Justificación:** referencias normativas a un fantasma; check-links no ve comentarios TOML ni texto plano.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. números de línea drift (ya pasó 2 veces) · 2. `VANTA_MEMORY.md:37` cita una §Decision que no existe · 3. recrear el task file lo hace reaparecer en la purga.
- **Pre-mortem:** se recrea el doc en vez de reapuntar; el contenido real no se encuentra en su lugar nuevo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`rg` → 0 + check-docs) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | ref a contenido inexistente | cada ref apunta a un doc EXISTENTE que cubre el tema (FIND-332, PUBLISH.md, avance) | verify |
  | 🟢×🟡 | líneas drift | citar por sección, no por número | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Recuperable: `git show 2cbe9fe9f^:docs/dev/tasks/DIST-01.md`.

### Task 4: FIND-1011 - gitdir de .opencode es el repo vivo

- **Verificación real:** ✅ CÓDIGO-REAL con premisa REFUTADA en su calificación — `.opencode/.git` es un fichero `gitdir: ../.git/modules/.opencode`, y ese dir es el **git dir vivo** (132 commits, 5 sin pushear, remote configOpencode, worktree configurado). Lo único stale es la sección `submodule..opencode` del `.git/config` del padre.
- **Medición:** `git -C .opencode rev-parse --git-dir` → `.git/modules/.opencode`; `git -C .opencode rev-list --count main` → 132; `git config --get-regexp '^submodule'` → 1 sección
- **Gate Justificación:** limpiar la ambigüedad sin tocar la historia viva del harness.
- **Gate Result:** ✅ DO (re-definida: solo config stale)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. borrar `.git/modules/.opencode` = perder 5 commits locales · 2. `git submodule` invocado por un agente que lea «submodule» · 3. mover el gitdir sin backup.
- **Pre-mortem:** se "limpia" el gitdir-file y `.opencode` queda sin repo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`git -C .opencode status` intacto) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟢×🔴 | pérdida de historia | nunca borrar `.git/modules/.opencode`; solo `git config --remove-section submodule..opencode` | verify |
  | 🟢×🟡 | malentendido submodule | documentar el hallazgo en el task file | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Ya documentado en `.opencode/AGENTS.md` como repo separado. Si se quisiera normalizar: con `.opencode` limpio/pusheado y backup, mover el gitdir a `.opencode/.git` (fuera de appetite por defecto).

### Task 5: FIND-1058 - ventanas de deprecación vencidas

- **Verificación real:** ✅ CÓDIGO-REAL (2 de 4 entradas rotas) — `VantaHeader → v0.9.0` VENCIDA (0.9.0 salió 2026-10-20; alias público en `public-api.txt:788,11806`; `:64` dice "v0.8.0 (pending release)" y 0.8.0 salió 2026-10-02); `EncryptionStream → v0.10.0` VENCIDA/CONTRADICTORIA (0.10.0 es la actual, "kept (not removed)"); vigentes: OriginCollisionTracker v0.11.0, alias Python v1.0.0. Drift extra: 12 `#[deprecated]` en src/ vs 4 registradas.
- **Medición:** `rg -n '^version' Cargo.toml` → `:737` 0.10.0; `rg -n 'VantaHeader' tests/api/public-api.txt` → 2; `rg -c '#\[deprecated' src/` → 12
- **Gate Justificación:** ventanas vencidas = o se rompe la promesa o se rompe la API sin aviso.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. remover VantaHeader es breaking (MINOR legal en 0.x, exige `feat!` + golden + semver-checks) · 2. el golden solo se valida con nightly en CI · 3. corregir "pending release" puede tocar docs de compat.
- **Pre-mortem:** se marca "removed" algo que sigue público; se fecha de nuevo sin justificar.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (check-docs + public-api) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | breaking sin proceso | si se remueve: `feat!` + golden bentito + semver-checks; si no, re-datar con justificación | verify |
  | 🟢×🟡 | tabla inconsistente | cruzar public-api.txt con cada entrada al cerrar | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** No tocar código por defecto: la tabla primero. Patrón de deprecación: FIND-210 (`7bff912b0`).

### Task 6: FIND-311 - conversores de frontera AIMEM

- **Verificación real:** ✅ CÓDIGO-REAL — solo existen 3 conversores (`src/sdk/importers/mod.rs:20-22`); faltan AGENTS.md (`MEMORY_INTERCHANGE_FORMAT.md:257`), ALF (`:261`), AMP (`:262`), AIMEM (`:260`); frontera declarada `:268-270`. Lane markdown hermana: `vanta-memory/src/seed/md_import.rs` + CLI `vanta-seed import-md`.
- **Medición:** `rg -n "pub mod" src/sdk/importers/mod.rs` → 3; `rg -n 'AGENTS.md|AMP|ALF|AIMEM' docs/api/MEMORY_INTERCHANGE_FORMAT.md` → 4 formatos
- **Gate Justificación:** la frontera está documentada como "mapped, not implemented": implementar los que no exigen deps nuevas.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. formatos no versionados (AMP draft, ALF rc, AIMEM IETF expira 2026-12-16) · 2. ALF es ZIP binario y no hay dep `zip` (si requiere dep nueva: Gate D) · 3. firmas COSE diferidas (FIND-309).
- **Pre-mortem:** se parsea un formato draft que cambia; el conversor rompe roundtrip.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`cargo nextest -p vantadb --test importers`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | formato draft | preservar campos desconocidos (`preserve_unknown`) | verify |
  | 🟢×🟡 | dep nueva para ZIP | Gate D; si no se aprueba, ALF queda FIND | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Reusar `convert_str`/`convert_file`, `base_line`, `scoped_namespace`, `content_key`, `timestamp_ms`, `read_source_file` (cap 64 MiB) y `ConversionStats`.

### Task 7: FIND-917 - soak ANN a ~4,5x

- **Verificación real:** ✅ CÓDIGO-REAL con mecanismo REFUTADO — la partición es real y es el arreglo (`rank_by_filter_membership`, `vector.rs:181-210`, aplicado `:506-508`; hidratación por chunks `:504-540`); el mecanismo culpado (`records_for_namespace` O(namespace)) se refutó midiendo: 1,299 ms = O(matches). Residuo: pata vectorial 71-75 %, léxica 22 %, RRF 2-7,8 %.
- **Medición:** soak antes 10,34/9,06/9,46 → después 4,29/4,77/4,72 (per-key 3,45/3,02/3,15 → 1,43/1,59/1,57); vara ≤2× NO alcanzada
- **Gate Justificación:** el residuo restante es medible y está acotado; el sha256 de recall es el guard.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. hidratar entero vs memoria de página · 2. conmutación a `exact_scan` (`vector.rs:421`) cambia el hash de recall · 3. tail con falsos positivos (diseño).
- **Pre-mortem:** se rompe el recall por mejorar el soak; se optimiza una ruta que no domina.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`evals/soak_test.py --turns 300 --max-slope-factor 2.0` + sha256 + nextest) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | recall empeora | sha256 `09029e78e3467e6d` como gate | verify |
  | 🟡×🟡 | no llega a 2× | techo declarado con evidencia, no número inventado | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** El probe `evals/find917_residue_probe.py` y las salidas `evals/results/find917_*.json` son el harness.

### Task 8: FIND-512 - dependabot apunta a paths muertos

- **Verificación real:** ✅ CÓDIGO-REAL con premisa mayormente OBSOLETA — `#254`/`#271` están CLOSED desde 2026-10-21 sin merge; los bumps ya están en los locks (vite 8.3.8 ≥ 8.3.4); el diagnóstico «bloqueados» ya se corrigió en FIND-470. El defecto vivo: `.github/dependabot.yml:80,96` apunta a `/vantadb-ts` y `/vantadb-node`, directorios que FIND-1101 movió a `vantadb/{ts,native}`.
- **Medición:** `rg -n 'vantadb-node|vantadb-ts' .github/dependabot.yml` → 2 paths muertos; `gh pr view 254 --json state,mergedAt` → CLOSED/null
- **Gate Justificación:** config de dependabot apuntando a directorios inexistentes = PRs que fallan; fix de 2 líneas.
- **Gate Result:** ✅ DO (re-definida)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. mergear ramas de octubre contra develop = downgrades · 2. auto-merge sin distinción · 3. PRs abiertos restantes son acción del owner en GitHub.
- **Pre-mortem:** se "arregla" mergeando PRs viejos y se downgradea el lock.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`rg` → 0 + contrato) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | downgrade al mergear ramas viejas | no mergear; solo corregir paths · verificar locks ≥ | verify |
  | 🟢×🟡 | otro path muerto | rg de todos los directorios de dependabot al cerrar | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Lo que queda fuera del workspace (cerrar/mergear PRs en GitHub) es del owner.

### Task 9: FIND-687 - retirar superficie muerta

- **Verificación real:** ✅ CÓDIGO-REAL parcialmente refutada — `src/python.rs` (72 L) muerto de uso (feature `python_sdk` no default, 0 callers, `vantadb-python` no lo usa); `src/integrations.rs` (188 L) vivo solo como superficie (57 líneas del golden, handler simulado); `src/cli_server.rs` (14 L) **REFUTADO**: shim `pub use crate::server::*` con 29 ficheros consumiéndolo (vantadb-server, vanta-memory, tests, vanta-proxy).
- **Medición:** `rg -c 'vantadb::integrations' tests/api/public-api.txt` → 57; `rg -l 'cli_server' --glob '!target' --glob '!*.md' . | Measure-Object` → 29 archivos
- **Gate Justificación:** superficie sin dueño multiplica el coste de cada cambio; el retiro es por fases.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. romper el golden de integrations · 2. romper el build de vantadb-server/vanta-memory si se borra cli_server antes de migrar · 3. `python_sdk` declarado sin módulo (lo marca `validate-frontier.ps1`).
- **Pre-mortem:** se borra de golpe y se rompe el workspace; se dejan deprecaciones sin ventana.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`cargo check` con features + golden + DEPRECATIONS) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | build roto de otro crate | migrar consumidores de cli_server ANTES de retirarlo | verify |
  | 🟢×🟡 | golden drift | regenerar con VANTADB_PUBLIC_API_UPDATE y declararlo | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fase 1: `#[deprecated]` + entrada en DEPRECATIONS con removal ≥1 MINOR (patrón FIND-210). `cli_server`: conservar shim, migrar a `vantadb::server::*` y después retirar. La revisión de `default = ["cli", ...]` es decisión aparte del owner.

### Task 10: FIND-665 - baseline de criterion PLACEHOLDER

- **Verificación real:** ✅ CÓDIGO-REAL con matices — `criterion_baseline.json:7` se declara PLACEHOLDER, 9 labels / 5 grupos, nunca refrescado (solo creación y commits repo-integrity). No es no-op puro: los labels coinciden con IDs actuales, así que compara real vs inventado; los benches sin label caen en `new_benchmarks`. `compare` es `continue-on-error` (`certification.yml:1068`, `nightly.yml:668`); `has_regression` solo abre issue y bloquea la promoción del baseline (`certification.yml:1161`): auto-candado.
- **Medición:** `python -c "import json;print(len(json.load(open('benchmarks/criterion_baseline.json'))['benchmarks']))"` → 9; `(Get-ChildItem benches -Filter *.rs).Count` → 28; 15 programas únicos corren en CI → **11 sin baseline** (no 10; `ingestion_concurrent` falta en la fila)
- **Gate Justificación:** un baseline inventado puede disparar falsos positivos y bloquea su propia promoción.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. host distinto: spread 7-9 % misma rama, 16-42 % vector/híbridas · 2. baseline de main no comparable con develop · 3. la promoción pushea a main.
- **Pre-mortem:** se promueve un baseline de ruido y el gate se vuelve inútil; se sigue comparando contra el placeholder.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`compare` contra sí mismo = 0 regresiones; seed PLACEHOLDER → 0 o rechazo explícito) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | baseline ruidoso | bandas por familia + self-test + declarar host | verify |
  | 🟢×🟡 | push a main en la promoción | dejar la promoción a CI schedule (ya lo hace) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix mínimo: guard en `bench_regression.py` (metadata PLACEHOLDER o commit `TBH-02-initial-seed` → tratar como vacío + `::notice::`, opcional `--fail-on-placeholder`); captura real con `extract` (`:97`) + `update-baseline` (`:258`). FIND-664 ya resuelto (no blocker).

### Task 11: FIND-405 - ADR gate por árbol de paquete

- **Verificación real:** ✅ CÓDIGO-REAL — el gate vive en `ci-rust.yml:737-799` y el filtro (`:765-770`) marca API si CUALQUIER fichero cae bajo `src/`, `vantadb-python/`, `vantadb/ts/`, `vantadb-server/`, `vantadb/wasm/`: ejemplos reales no-API (`vantadb/ts/scripts/smoke-pack.mjs`, tests de binding). Postmortem 0.9.0 F7 lo documenta; el único test del gate: ninguno.
- **Medición:** `rg -n "for p in src/" .github/workflows/ci-rust.yml` → `:765` (la fila citaba `:443`, movido)
- **Gate Justificación:** un gate que exige ADR a cambios no-API entrena a usar el bypass `[no-adr]`; ya existe la herramienta correcta.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. falso verde si `--changed` no detecta semántica/firma, 2. base irresoluble debe ser rojo (exit 2), 3. `[no-adr]` debe seguir disponible para revisión humana.
- **Pre-mortem:** se cambia el filtro y se deja pasar un cambio de API real.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (simulación del YAML + self-test del script) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | cambio de API que se cuela | ADR si (`--changed`=1) OR (`check-api-delta` breaking) | verify |
  | 🟢×🟡 | base irresoluble | exit 2 → rojo | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Reemplazar el bucle por `scripts/docs/check-api-docs.mjs --changed BASE..HEAD` (existe, con `--self-test`); `check-api-delta.mjs` como segunda señal. Simulación de casos como FIND-940/1037.

### Task 12: FIND-394 - canonical_p99 nunca medido en PR

- **Verificación real:** ✅ CÓDIGO-REAL con matices — 0 `cargo bench` en `ci-rust.yml`; en `nightly.yml` solo compile-gate (`:444-448`, `continue-on-error`, abre issue) y la medición (`:628-633`) corre diaria fuera de PR; `certification.yml:918-919` semanal sin comparación.
- **Medición:** `rg -n "cargo bench" .github/workflows/ci-rust.yml` → 0; `rg -n "canonical_p99" .github/workflows/nightly.yml` → `:448` compile, `:633` run
- **Gate Justificación:** decidir entre medir acotado o declarar suficiente, con números (29 min de sampling vs Fast Gate <5 min).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. insert 176 s × 10 samples ≈ 29 min viola Fast Gate · 2. ruido 7-10 % casi iguala el umbral 10 % → falsos positivos · 3. comparabilidad entre hosts nula.
- **Pre-mortem:** se agrega la medición al PR y el gate se vuelve inútil por ruido; se "resuelve" apuntando a un baseline de otra familia (0/2 labels solapan).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (YAML + decisión escrita) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | ruido = falsos positivos | techo absoluto o cache rolling; nunca banda 10 % en PR | verify |
  | 🟢×🟡 | bench de otra familia | descartado con medición (0/2 labels) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Opción 1: en `toolchain-check` cambiar `--no-run` por `-- search_1000_queries_glove100d` (3-12 min). Opción 2 (lazy): declarar el compile-gate suficiente y cerrar Q5 en `BENCHMARKS.md:529`. Recomendación: medir ruido primero y decidir; nunca comparar contra `criterion_baseline.json` (familia distinta).

### Task 13: FIND-937 - gate relacional después del decode

- **Verificación real:** ✅ CÓDIGO-REAL (medición real, fix NO implementado) — el decode desperdiciado es `NodeMetadata` en `get_many_where` (`get.rs:821-828`) y el gate rechaza DESPUÉS (`:831-834`); el header con `bitset` se lee aún más tarde (`:851`, decode vectorial `:880`). 93,3 % = 4410/4725 payloads decodificados y tirados. Con `bitset == 0` (builds viejos) nunca puede rechazar.
- **Medición:** `docs/dev/tasks/FIND-937.md:77-79` → 4410 de 4725; ahorro estimado ~78 µs/pata (−21 % hidratación, −16,6 % pata)
- **Gate Justificación**: decode de 18 % de la pata desperdiciado con fix local y digest de recall como guard.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. almacenes publicados con `bitset == 0` rechazados → hits perdidos (regla: solo rechazar si `mask != 0 && bitset != 0`) · 2. el digest de recall puede moverse si cambia el orden de batches · 3. contrato de orden de `get_many` (FIND-936).
- **Pre-mortem:** se rechaza un nodo que no debía y el recall cae; se pre-hidrata una máscara incorrecta.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`find937_bitset_coverage` + digest `09029e78e3467e6d`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | hits perdidos | rechazar solo con `mask != 0 && bitset != 0 && (bitset & mask) != mask` | verify |
  | 🟡×🟡 | recall movido | digest antes/después | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Approach (§4 del task file): `get_many_where(ids, mask, gate)`; adelantar `hnsw.node_view` + `read_header` antes del decode; máscara = `bitset_from_filters(ns, filters).to_u128()` una vez por pata (`lexical.rs:448-462`). OJO: el frontmatter de `FIND-937.md` dice `status: active` y el cuerpo COMPLETED: sincronizarlo al abrir.

### Task 14: FIND-308 - recibos en batches y superficies

- **Verificación real:** ✅ CÓDIGO-REAL — recibo por escritura individual existe (`put_certified`, `memory.rs:1871`; verifier `:2748`; schema v1 `attestation.rs:751,772,1017,1078`); `put_batch` (`memory.rs:1950`) no los emite; CLI solo `delete --attest` (`cli.rs:250-254`, `crud.rs:466`); MCP solo `memory_delete {attest}` (`tools.rs:2116-2138`) + verify (`:2149`); 0 bindings.
- **Medición:** `rg -c 'attest' src/cli.rs src/cli_handlers/crud.rs vantadb-mcp/src/handlers/tools.rs`; `rg 'put_certified|verify_write_receipt' --glob '!docs/**' --glob '!target/**'` → 2 métodos SDK, 0 fuera de Rust
- **Gate Justificación:** el contrato ya existe por registro; extenderlo es aditivo y verificable.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. el lote es UN frame WAL (`batch_insert_with_opts` → `Result<()>`): hoy no hay `record_hash` que citar (el surface ya admite `no-frame`, `attestation.rs:1027,1046`) · 2. cambiar la firma del engine toca recuperación/skip_wal (FIND-307-adyacente) · 3. no cambiar campos de `WriteReceipt` (schema rígido, golden).
- **Pre-mortem:** se inventa un hash de lote que no corresponde al WAL; se rompe el schema del recibo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`write_receipts` + MCP mirror) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | hash de lote falso | citar `no-frame` honesto o el hash real del commit | verify |
  | 🟢×🟡 | schema drift | no tocar campos; golden en el mismo commit | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `put_batch_certified(inputs) -> Result<Vec<(MemoryRecord, WriteReceipt)>>` delegando en `put_batch_inner` + `build_write_receipt` por registro; CLI `put --attest [--out]` reusando `cmd_delete_certified`; MCP flag `attest` en `memory_put`/`memory_put_batch`. `docs/api/WRITE_RECEIPTS.md:18` ya lo declara follow-up.

### Task 15: FIND-510 - gate de tamaño del tarball

- **Verificación real:** ✅ CÓDIGO-REAL con premisa parcialmente REFUTADA — el 413 SÍ ocurrió y se arregló (`9a1140420`, 2026-09-20: exclude no-runtime, 287 files 833 KB < 10 MB; `Cargo.toml:13-14` documenta `4930 files / 38 MiB → 413`). Hoy: `cargo package -p vantadb --no-verify` → 323 files, `.crate` = 1.834.851 bytes (1,75 MiB) vs límite 10 MB (~17 %). No hay gate de tamaño (`verify-release.ps1` no lo chequea; solo `cargo publish --dry-run` en `nightly.yml:353`).
- **Medición:** `cargo package -p vantadb --list | Measure-Object -Line` → 323; `.crate` → 1.75 MiB
- **Gate Justificación:** el límite fue real una vez; el gate evita repetirlo con un umbral con margen.
- **Gate Result:** ✅ DO (re-definida)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. excluir de más rompe el verify-build · 2. umbral ajustado bloquea crecimiento legítimo · 3. medir sin comprimir = falsos negativos.
- **Pre-mortem:** el gate bloquea un release legítimo por un umbral sin margen; se mide el tamaño equivocado.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (fixture grande → FAIL; paquete real → OK) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | umbral sin margen | 8 MB sobre límite 10 MB, documentado | verify |
  | 🟢×🟡 | falso negativo | medir el `.crate` comprimido, no el dir | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** No tocar `include/exclude` (ya funciona). Seam `-FixturePackageSize <bytes>` como el resto de fixtures de `verify-release.ps1`.

### Task 16: FIND-772 - backfill de linaje

- **Verificación real:** ✅ CÓDIGO-REAL — las aristas se crean solo en el write path (`scene_index.rs:238-254`, `persona_generator.rs:481-512`, `profile_sync.rs:177-192`, `l1_writer.rs:822-844`, batch `:552-583`, vía `ontology/mod.rs:274-331`); no hay backfill (solo migración de schema y barrido L0→cola); ADR-0066 lo declara (`:326-332,387-388,415-418`). Quedan sin aristas lo escrito antes de `5a206d93f` y lo que evita los 6 sitios.
- **Medición:** `rg backfill` en `*.rs` → solo migración y consolidación; `cargo nextest run -p vanta-memory --test lineage_graph` → 9/9 (el path nuevo); sin medición del universo histórico
- **Gate Justificación:** el linaje es reconstruible sin LLM desde la metadata de procedencia: backfill idempotente acotado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. duplicar aristas (D7 check-then-act), 2. coste O(records×fuentes) bajo lock global no medido, 3. orden: correr con el fix desplegado y escritor único (`.vanta.lock`).
- **Pre-mortem:** backfill perezoso al leer escribe bajo el lock en reads de recall (mala idea); se duplican aristas cross-namespace.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`lineage_graph -E 'test(backfill)'` + idempotencia) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | duplicados | ensure_lineage_edge idempotente + correr 2× en test | verify |
  | 🟡×🟡 | coste no medido | ejemplo `lineage_audit --json` antes de migrar | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Pase único reusando el barrido de `consolidation.rs:128-140` (`list_namespaces`) + `memory_node_id(ns, sanitize_key(key))` + `ensure_lineage_edge`; para L1, `provenance_ids` (`l1_writer.rs:856`). Medición: `vanta-memory/examples/lineage_audit.rs` read-only (`diagnostics.rs:617`) → `{records, with_derived, without, by_namespace}`.

### Task 17: FIND-263 - fences TS sin gate

- **Verificación real:** ✅ CÓDIGO-REAL con números REFUTADOS — typedoc no existe en el repo; `check-doc-examples.mjs:629` solo filtra python/rust (TS se ignora, la extracción es agnóstica); hoy **12 ficheros / 63 fences** TS (no 16/84); `ci-fleet.yml:275-277` ya corre `tsc --noEmit` en PRs de `vantadb/ts/**`.
- **Medición:** `rg -c '^\s*```(ts|tsx|typescript)' docs -g '*.md'` → 63; `rg typedoc` → solo prosa
- **Gate Justificación:** fences TS sin verificar = docs que no compilan; el extractor existente lo cubre sin mecanismo nuevo.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. mayoría de fences son firmas, no programas (rojo el día 1 si se compilan), 2. tsc/typedoc requieren build+vendor (dist no se commitea).
- **Pre-mortem:** se instala typedoc y se agrega deuda con 39 warnings; el gate compila firmas y falla siempre.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`check-doc-examples --self-test` + `--json` con `byLang.ts`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | fences-firma rojas | clasificar runnable vs fragment (ya existe) y validar identificadores contra la superficie | verify |
  | 🟢×🟡 | build TS requerido | si se usa tsc, colgarlo del job TS existente | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Preferido: extender `check-doc-examples` (reusar `extractBlocks`, `SKIP_MARKER`, clasificación) validando `db.<m>`/`Client.<m>` contra la superficie real (`vantadb/ts/src/vantadb.ts` o el snapshot de `check-bindings-parity.mjs`), en vez de instalar typedoc.

### Task 18: FIND-671 - ANN quality y determinismo

- **Verificación real:** ✅ CÓDIGO-REAL por ruta — (1) L2 wrapper PARCIAL: la métrica de query existe (`vantadb-python/src/lib.rs:214-217`) pero la de BUILD está fija en Cosine (`src/index/port_impl.rs:55` → `graph/types.rs:177`); el `0.592` es de §18 sintético 2K y hoy ese corpus cae bajo flat_threshold; (2) GloVe m=32 VERIFICADA: el bench fija m=16 (`benches/hnsw_recall_ef.rs:162-172`) y BENCHMARKS declara m=32/ef_c 200-400 no medido; (3) IVF determinismo VERIFICADA: `collect_entries` itera DashMap (`src/index/ivf.rs:72-86`) → orden inestable; (4) sort sparse/fusion REFUTADA como citada (código movido por FIND-668 a `lexical.rs:518`, `fusion.rs:446`).
- **Medición:** `rg -n 'm: 16|ef_construction' benches/hnsw_recall_ef.rs` → `:162-172`; `rg -n 'collect_entries' src/index/ivf.rs` → `:72-86`
- **Gate Justificación:** 3 de 4 rutas verificadas; el determinismo de IVF es 1 línea y la métrica de build es 1 campo.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. cambiar la métrica de build cambia scores y curvas publicadas (§7 GloVe es cosine) · 2. el sort de IVF cambia clústeres (recall ±, sin cambio de formato) · 3. un partial select mal hecho rompe el orden de ties `(score, key, node_id)`.
- **Pre-mortem:** se cambia la métrica default y se rompen índices persistidos (conservan la métrica serializada); el sweep m=32 no termina en el appetite.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (tests nuevos de determinismo + bench + recall) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | métrica build/query divergente | exponer `distance_metric` en Config/HnswConfig o warn; test | verify |
  | 🟡×🟡 | sweep no termina | correr solo un punto m=32 y declararlo | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix priorizado: (1) exponer `distance_metric` en build (o warn si difieren), (2) `entries.sort_unstable_by_key(|e| e.0)` en `collect_entries` (una línea) + test `ivf_build_is_deterministic_across_insert_orders`, (3) env knobs `RECALL_M`/`RECALL_EFC` para el sweep, (4) solo si el bench lo justifica: `select_nth_unstable_by` en `lexical.rs:518`.

### Task 19: FIND-685 - CAS en memoria

- **Verificación real:** ✅ CÓDIGO-REAL — `MemoryInput` sin `expected_version` (`src/sdk/types/record.rs:201-251`); `put_one_with_frame` computa `version+1` sin comparar (`memory.rs:1634-1637`) y el batch igual (`:2066-2087`); MCP `memory_put` no declara el campo (`tools.rs:92-123`, dispatch `:1715`); HTTP deserializa `MemoryInput` directo (`handlers.rs:251-267`); motor sin CAS. Único CAS: `SkillStore` (`src/skills.rs:325-336,370-375,411-418`, `Error::ExecutionConflict`, HTTP skills `handlers.rs:1733-1833`, doc `EMBEDDED_SDK.md:650-652`).
- **Medición:** `rg -n 'expected_version' src/sdk/api/memory.rs vantadb-mcp/src/handlers/tools.rs` → 0; `rg -c expected_version src/skills.rs` → 10
- **Gate Justificación:** el patrón CAS ya existe en skills; llevarlo a memoria es aditivo con conflicto tipado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. campo `pub` nuevo rompe struct literals externos (MemoryInput no es `#[non_exhaustive]` → `feat!`) · 2. dedup corta antes del insert (exact-match → reinforce sin bump) → chequear CAS antes o desactivar dedup con expected_version · 3. `purge_lock` es por proceso (multi-proceso sin protección, igual que SkillStore).
- **Pre-mortem:** el CAS se chequea después del dedup y nunca conflica; dos hilos con el mismo expected ambos pasan.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (tests inline + MCP + openapi parity + semver-checks) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | race no detectada | test: 2 hilos mismo expected → exactamente un Ok | verify |
  | 🟢×🟡 | breaking de struct literal | `feat!` + migración documentada | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `#[serde(default)] pub expected_version: Option<u64>` en `MemoryInput`; comparar dentro del `purge_lock.write()` ya tomado (`memory.rs:1603`) contra `existing.version` (`Some(0)` = debe no existir); batch all-or-nothing en Stage A (`prev_version` de seen ∪ store); reusar `Error::ExecutionConflict` (`error.rs:265`) → 409/envelope MCP.

### Task 20: FIND-320 - contrato retrieve trust-aware

- **Verificación real:** ✅ CÓDIGO-REAL con parte REFUTADA — no hay `retrieve()` unificado (`rg "fn retrieve" vanta-memory/src` → 0); conviven 4 entry points (`auto_recall.rs:430,441,463,477`). Trust: solo namespace-level (`InjectionPolicy::trust_class :184`, `allows :195`, cableado `vantadb-mcp/src/config.rs:281`). Conflicto: en escritura (`l1_dedup.rs:170`), no recall. Abstención: solo MCP (`validation.rs:449-453`, `tools.rs:4727`, ADR-0046 §D2). **Freshness REFUTADA como ausente**: FIND-286 ya aplica `min_confidence/as_of_ms/valid_window/filters` (`RecallConfig :336-357`, `recall_list_filters :756`).
- **Medición:** `rg -n "fn retrieve" vanta-memory/src` → 0; `rg -n "fn perform_auto_recall" …` → `:430/:441/:463` (fila citaba `:391/:402/:424`, stale)
- **Gate Justificación:** el contrato es la pieza que unifica trust+conflicto+abstención en recall con defaults intactos.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora (wave final).
- **Top 3 riesgos:** 1. cambiar la abstención altera recall publicado → default intacto + tests existentes · 2. trust namespace-level no sustituye RBAC per-namespace (`src/rbac.rs` es pub(crate) server-only) · 3. no resucitar superseded (FIND-277).
- **Pre-mortem:** se cambia el default y se mueven los números de recall; se duplica la lógica en vez de componer.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (suites de recall verdes + test de composición y default byte-idéntico) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | recall publicado cambia | opt-in y byte-idéntico por default (precedente MEMG-21) | verify |
  | 🟢×🟡 | duplicar lógica | componer `_inner` + `InjectionPolicy` + `RecallConfig` existentes | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `retrieve()` en vanta-memory envolviendo `_inner`, componiendo trust (`InjectionPolicy`) + filtros (`RecallConfig`, FIND-286) + conflicto (`is_active_record`/`is_adr_superseded`/`superseded_by`) + abstención con la forma de SCH-07 (`abstained`+`abstention_reason`, ADR-0046). Exponerlo por `memory_recall` (native) y el envelope MCP. Suites: `recall` (29 fns), `recall_filters` (12), `composite_scoring` (10), `memg10_trust_gate` (7), `ver04_governance`.

## Notas del run

- **Paso 0 (2026-12-16):** 20/20 digests por subagente read-only en tandas de 5 (Regla 10e). Re-definidas con evidencia: FIND-274, FIND-476 (4 refs), FIND-1011 (calificación refutada: el gitdir es el repo vivo), FIND-1058, FIND-917, FIND-512 (obsoleta en parte), FIND-687 (cli_server refutado), FIND-665, FIND-510, FIND-308, FIND-263, FIND-671, FIND-772, FIND-685, FIND-320. **FIND-756 reemplazada por FIND-937** (ya resuelta en HEAD). El resto: VERIFICADAS.
- **plan-adjust [2026-12-16]:** FIND-756 → SKIP verificado (implementada en `5a206d93f`; fila del Backlog a retirar al cerrar este plan) y FIND-937 entra en el lote. Las 19 restantes pasan a ✅ DO.
