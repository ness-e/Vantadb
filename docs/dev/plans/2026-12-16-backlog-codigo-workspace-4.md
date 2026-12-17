---
title: "Plan de ejecución: backlog de código workspace 4 (20 tareas con Paso 0 verificado)"
kind: plan
status: completed
description: "Cuarto lote de 20 tareas de código del workspace, cada una verificada por un subagente de Paso 0 (premisa medida, approach a reusar, relaciones/dependencias, riesgos y verify). 7 waves por solape de ficheros; todas se ejecutan. FIND-756 se reemplazó por FIND-937 (ya estaba resuelta en HEAD)."
---

# Plan de Ejecución: backlog de código workspace 4 (20 tareas con Paso 0 verificado)

> **Campaign ID:** 0b59adf2-b558-4068-a550-c3b17203ab3d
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
| FIND-193 | 0 | `.opencode/task-system/mcp/campaign-server.mjs` · `parsers.mjs` | — | `budgetStatus`/`consumeBudget`/`campaign_verify_cmd` dejan de re-resolver el plan y respetan un `planFile` explícito | `docs/dev/tasks/FIND-193.md` | 1d | 🟡 1h | 🟡 P2 | 🟨 | ✅ COMPLETED |
| FIND-274 | 0 | `dev-tools/check-harness-contract.mjs` · `docs/dev/tasks/**` | — | el contrato rechaza task files completed en la raíz, basenames duplicados entre raíz/complete/closed e ID reusado | `docs/dev/tasks/FIND-274.md` | 1d | 🟢 1-2h | 🟢 Baja | 🟦 | ✅ COMPLETED |
| FIND-476 | 0 | `release-plz.toml` · `vanta-memory/Cargo.toml` · `vanta-memory/README.md` · `docs/api/VANTA_MEMORY.md` | — | las 4 referencias a `docs/dev/tasks/DIST-01.md` apuntan a docs existentes (no se recrea el task file) | `docs/dev/tasks/FIND-476.md` | 1d | 🟢 1h | 🟢 Baja | 🟦 | ✅ COMPLETED |
| FIND-1011 | 0 | `.git/config` del padre (sección submodule stale) | — | la sección `submodule..opencode` stale se retira sin tocar el gitdir vivo de `.opencode` | `docs/dev/tasks/FIND-1011.md` | 1d | 🟢 1h | 🟢 Baja | 🟦 | ✅ COMPLETED |
| FIND-1058 | 1 | `docs/api/DEPRECATIONS.md` | — | la tabla refleja ventanas vigentes (sin vencidas/contradictorias) y los deprecados públicos registrados o exentos | `docs/dev/tasks/FIND-1058.md` | 1d | 🟡 2-3h | 🟡 Media | 🟦 | ✅ COMPLETED |
| FIND-311 | 1 | `src/sdk/importers/` · `docs/api/MEMORY_INTERCHANGE_FORMAT.md` · `Cargo.toml` | — | existen conversores de los formatos de frontera documentados con tests sobre fixtures | `docs/dev/tasks/FIND-311.md` | 3d | 🟢 2-4h | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-917 | 1 | `src/sdk/search/{vector,mod,hybrid,lexical}.rs` · `evals/` | — | el soak queda ≤2× o el techo alcanzado se declara con evidencia y el sha256 de recall no empeora | `docs/dev/tasks/FIND-917.md` | 3d | 🟡 4-8h | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-512 | 1 | `.github/dependabot.yml` | — | los directorios de dependabot existen en el árbol actual (sin paths muertos tras FIND-1101) | `docs/dev/tasks/FIND-512.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-687 | 2 | `src/python.rs` · `src/integrations.rs` · `src/cli_server.rs` · `Cargo.toml` · `DEPRECATIONS.md` | FIND-1058 en wave 1 (DEPRECATIONS.md) | la superficie muerta queda deprecada con ventana y `cli_server` conservado como shim hasta migrar sus 29 consumidores | `docs/dev/tasks/FIND-687.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-665 | 2 | `benchmarks/criterion_baseline.json` · `scripts/bench_regression.py` | — | el gate rechaza un baseline PLACEHOLDER y hay baseline real capturado por la maquinaria existente | `docs/dev/tasks/FIND-665.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-405 | 2 | `.github/workflows/ci-rust.yml` (adr-gate) | — | el ADR Gate usa la superficie real de API (`check-api-docs.mjs --changed`) en vez del árbol de paquete | `docs/dev/tasks/FIND-405.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-394 | 3 | `.github/workflows/nightly.yml` · `docs/user/operations/BENCHMARKS.md` | FIND-665 en wave 2 (BENCHMARKS.md) | `canonical_p99` tiene medición acotada en PR o el compile-gate se declara suficiente por escrito | `docs/dev/tasks/FIND-394.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-937 | 3 | `src/storage/engine/get.rs` · `src/sdk/search/lexical.rs` · `src/sdk/serialization/` | FIND-917 en wave 1 (lexical.rs) | el gate relacional corre ANTES del decode de metadata (máscara por filtros) con digest de recall intacto | `docs/dev/tasks/FIND-937.md` | 3d | 🟡 1-2d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-308 | 3 | `src/sdk/api/memory.rs` · `src/cli.rs` · `src/cli_handlers/crud.rs` · `vantadb-mcp/src/handlers/tools.rs` | FIND-685 en wave 5 (memory.rs/tools.rs) | `put_batch_certified` emite un recibo verificable por registro y CLI/MCP lo exponen | `docs/dev/tasks/FIND-308.md` | 3d | 🟡 1-2d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-510 | 3 | `scripts/verify-release.ps1` | FIND-687 en wave 2 (Cargo.toml) | un umbral de tamaño del `.crate` gatea el release con fixture grande → FAIL | `docs/dev/tasks/FIND-510.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-772 | 4 | `vanta-memory/src/core/{scene,profile}/` · `vanta-memory/src/core/record/l1_writer.rs` · `vanta-memory/examples/lineage_audit.rs` | FIND-756 ya resuelta (5a206d93f) | existe un pase de backfill idempotente (o la decisión escrita de no hacerlo) con evidencia medida | `docs/dev/tasks/FIND-772.md` | 3d | 🟡 no medido | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-263 | 4 | `scripts/docs/check-doc-examples.mjs` · `docs/api/TS_SDK.md` | FIND-917 en wave 1 (docs de search si los toca) | los fences TS de docs/ se validan con el extractor existente (sin typedoc) | `docs/dev/tasks/FIND-263.md` | 3d | 🟡 1-2d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-671 | 5 | `src/index/{port_impl,graph/core,graph/types,search/nearest,ivf}.rs` · `benches/hnsw_recall_ef.rs` · `vantadb-python/src/lib.rs` · `src/sdk/search/lexical.rs` | FIND-937 en wave 3 (lexical.rs) | métrica de build y query coinciden (o warn), IVF construye determinista y el sweep m=32 queda medido | `docs/dev/tasks/FIND-671.md` | 3d | 🟡 2-3d | 🟡 Media | 🟧 | ✅ COMPLETED |
| FIND-685 | 5 | `src/sdk/types/record.rs` · `src/sdk/api/memory.rs` · `vantadb-mcp/src/handlers/tools.rs` · `src/server/handlers.rs` | FIND-308 en wave 3 (memory.rs/tools.rs) | `expected_version` opcional en put/batch/MCP con conflicto tipado (409) y all-or-nothing en batch | `docs/dev/tasks/FIND-685.md` | 3d | 🟡 2-3d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-320 | 6 | `vanta-memory/src/core/hooks/auto_recall.rs` · `src/rbac.rs` | FIND-772 en wave 4 (vanta-memory) | existe un `retrieve()` unico que compone trust + conflicto + abstención, opt-in y byte-idéntico por default | `docs/dev/tasks/FIND-320.md` | 3d | 🟡 3-5d | 🟡 Media | 🟧 | ✅ COMPLETED |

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

~~~text
=== RECITATION FIND-476 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-476: refs a DIST-01.md reapuntadas
Estado: completed
Última acción: Review P2-01 approve no independiente de modelo (fallback); waiver del owner del run. Commit 0c64465f2: 4 refs a docs existentes, task file no recreado, hold intacto.
Resultado: OK
Próxima acción: Wave 0: FIND-193 y FIND-274 en curso; FIND-1011 siguiente
Contrato: verificacion: rg de DIST-01.md en release-plz/vanta-memory/docs/api -> 0; check-docs 0
evidencia: 4 refs vivas (no 2), doc borrado a proposito en 2cbe9fe9f
artefactos: release-plz.toml, vanta-memory/Cargo.toml, vanta-memory/README.md, docs/api/VANTA_MEMORY.md, docs/dev/tasks/complete/FIND-476.md
invariantes: release=false de wasm y vanta-memory intacto
deuda: review no independiente de modelo
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-193 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-193: budgetStatus/consumeBudget/campaign_verify_cmd respetan un planFile explícito
Estado: completed
Última acción: Commit f683567 en .opencode (3 files, +190/-32): planPath hilado en budget/verify, planFile opcional en verify_cmd, tests RED→GREEN y review P2-01 approve (ronda 3)
Resultado: OK
Próxima acción: Ninguna: handoff al orquestador (skill progreso no ejecutable en este carril por zona exclusiva)
Contrato: verificacion: node --test 3 test files → 87/87 pass; harness contract → 16 checks; review P2-01 → approve. invariantes: findPlanFile sigue loud sin planFile (MEM-51), budget RMW bajo withPlanLock, firmas 2-args compatibles, 36 tools MCP. deuda: resolvePlan mantiene su fallback pre-existente (verify valida localmente); follow-ups low declarados en el task file.
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-274 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-274: task files completed en raiz + duplicados + IDs reusados
Estado: completed
Última acción: Review r1 changes-required (task file + baseline) -> resuelto -> cierre fijado por el revisor. Modelo fallback declarado. Commits f33d231e0 + 6b76e565d.
Resultado: OK
Próxima acción: Wave 0: FIND-193 y FIND-1011 en review; wave 1 siguiente
Contrato: verificacion: check-harness-contract 16 checks (ok task-tree), self-test 131/131, check-links 0, check-staged-frontmatter 9/9
evidencia: 233 completed en raiz -> 0; 8 pares duplicados -> 0; 2 IDs reusados -> 0 (243 violaciones del guard antes)
artefactos: dev-tools/check-harness-contract.mjs, docs/dev/tasks/**, 12 docs con links reapuntados
invariantes: resolvers tasks/<ID> con fallback intactos; refs verificadas antes de mover
deuda: review no independiente de modelo
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1011 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-1011: seccion submodule stale retirada sin tocar el gitdir vivo
Estado: completed
Última acción: Review 2 rondas -> approve (modelo fallback declarado, no independiente). Commit 8fe00c759. git config submodule: 2 claves -> 0; .opencode intacto (132 commits, ahead 5).
Resultado: OK
Próxima acción: Wave 1: FIND-1058 en curso; FIND-311 siguiente
Contrato: verificacion: git config --get-regexp '^submodule' -> exit 1; git -C .opencode rev-list --count main -> 132 antes y despues
evidencia: el gitdir .git/modules/.opencode es el repo VIVO (no residuo); lo stale era la config del padre
artefactos: docs/dev/tasks/complete/FIND-1011.md (el .git/config no es versionable)
invariantes: 0 commits perdidos; .opencode/.git y .git/modules/.opencode intocados
deuda: review no independiente de modelo
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1058 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-1058: ventanas de deprecacion consistentes
Estado: completed
Última acción: Review independiente lanzado por el orquestador: APPROVE (contexto fresco, mismo modelo declarado). Commit 7ccff16fe: VantaHeader -> v0.11.0 con proceso breaking, EncryptionStream -> gate VantaFile, fechas 0.8.0/0.9.0 corregidas, 12 markers reconciliados (3 activos + 9 legacy/exentos).
Resultado: OK
Próxima acción: Wave 1: FIND-311 y FIND-917 en curso; FIND-512 siguiente
Contrato: verificacion: check-docs 0, check-links 0, markdownlint 0; version 0.10.0, VantaHeader en golden 2, 12 markers
evidencia: v0.9.1 no existe (tag ni CHANGELOG); 0.8.0 y 0.9.0 fechados en CHANGELOG
artefactos: docs/api/DEPRECATIONS.md, docs/dev/tasks/FIND-1058.md
invariantes: ningun Removal target < v0.11.0 salvo gate justificado; no se remueve API desde docs
deuda: nit opcional de Context Save Point (frase del delta del indice)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-512 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-512: paths de dependabot existentes
Estado: completed
Última acción: Review fresh approve; commit efb74e506; 14/14 directory existen.
Resultado: OK
Próxima acción: Wave 2: FIND-687
Contrato: verificacion: rg vantadb-node|vantadb-ts en dependabot.yml -> 0; contrato 16 checks
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-917 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-917: el soak ANN baja a ~4,5x pero no llega a 2x (ventana ANN particionada)
Estado: completed
Última acción: 4a vuelta: re-medicion (3 soak: factor 5,198/5,626/6,715x, per-key 1,733/1,875/2,238x), recall 09029e78e3467e6d (500) y 910a83e19f35d36b (100) reproducidos, techo declarado con evidencia (Flat O(N) bajo flat_threshold=10000), review P2-01 approve, commit 8c155b682
Resultado: OK
Próxima acción: ninguna en este carril: archivar task file; registrar la fila follow-up propuesta en el Backlog desde el orquestador
Contrato: verificacion: `cargo nextest run --profile audit -p vantadb -E 'test(sdk::search)'` -> 162/162 OK; `rustfmt --check` de los 4 ficheros de la zona -> limpio. evidencia: soak 300 turnos -> 5,198/5,626/6,715x (per-key 1,733/1,875/2,238x) con la vara <=2x NO alcanzada; recall `find906_equivalence_probe --keys 500` -> 09029e78e3467e6d y `--keys 100` -> 910a83e19f35d36b, identicos al baseline; a 315 claves el indice es Flat (flat_threshold=10000, config.rs:517) -> O(N) por consulta, y para factor <=2x el per-key tendria que ser <=0,667 (medido 1,73-2,24). artefactos: docs/dev/tasks/FIND-917.md, evals/results/soak_300t_find917_fourth{,_run2,_run3}.json, evals/results/find917_round4_{residue,recall_500,recall_100}.json. invariantes: el recall no empeora (digests identicos); no se toca la conmutacion exact_scan (vector.rs:421) sin re-basar el recall; la particion por pertenencia solo reordena trabajo, el tail mantiene falsos positivos para evitar falsos negativos. deuda: el rojo de fmt/clippy en src/sdk/importers (carril FIND-311) y los gaps de validate-docs-coverage son de otros carriles, no de esta tarea. queda_pendiente: registrar la fila follow-up 're-basar la vara a per-key <=2x o declararla no-aplicable a 300 turnos'.
Próxima tarea si completa: FIND-311 (si sigue pendiente)
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-687 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-687 - deprecar python/integrations con ventana y documentar el shim cli_server
Estado: completed
Última acción: Commit 86a24f717: markers item-level (integrations) y module-level (python), shim cli_server documentado, DEPRECATIONS actualizado. R1 changes-required -> R2 approve.
Resultado: OK
Próxima acción: Ninguna: tarea completa. Antes del merge: segunda revision humana o de otro modelo (independencia P2-01 por modelo no satisfecha).
Contrato: verificacion: cargo clippy -p vantadb --lib --tests -- -D warnings OK; cargo fmt --check OK; cargo nextest run --profile experimental -p vantadb --test integration 1/1; cargo check -p vantadb --features python_sdk OK; cargo check -p vantadb-server -p vanta-memory OK; git diff --stat -- tests/api/public-api.txt vacio
evidencia:
  - claim: integrations tiene 57 lineas en el golden y 1 consumidor de codigo | evidencia: tests/api/public-api.txt:4090-4146; tests/logic/integration.rs:11 | confianza: alta
  - claim: cli_server es shim vivo con 29 ficheros non-md | evidencia: rg -l 'cli_server' --glob '!target' --glob '!*.md' . -> 29 | confianza: alta
  - claim: python no tiene consumidores | evidencia: rg -l 'vantadb::python|crate::python' --glob '*.rs' . -> 0 | confianza: alta
  - claim: 17 markers de deprecacion contabilizados | evidencia: rg -o '#\[deprecated' src/ -> 17; docs/api/DEPRECATIONS.md History | confianza: alta
artefactos: docs/api/DEPRECATIONS.md; docs/dev/tasks/FIND-687.md; src/lib.rs; src/integrations.rs; src/python.rs; src/cli_server.rs; Cargo.toml; tests/logic/integration.rs
invariantes: integrations sigue funcional durante la ventana (test de certificacion verde); cli_server sigue re-exportando crate::server sin cambios de superficie; public-api.txt intacto; python_sdk sigue declarada mientras exista src/python.rs; default = [cli, fjall, memmap2, fs2, roaring] no se toca
deuda: remocion fisica de integrations/python y de la feature python_sdk agendada a v0.12.0; migracion de los 29 consumidores de cli_server planificada sin agendar; segunda revision independiente por modelo pendiente antes del merge
queda_pendiente: el orquestador debe validar el commit 86a24f717 y archivar el task file; push/tag/release es del owner
Próxima tarea si completa: siguiente tarea de la wave (la maneja el orquestador)
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-665 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-665: baseline criterion PLACEHOLDER -> guard + captura real
Estado: completed
Última acción: Steps 1-5 completos: RED reproducido (sintetico y con datos reales), guard placeholder/host implementado, captura real de hnsw_pure/hybrid_queries/stress_test, matriz a-g verificada, review P2-01 approve, commit 37a13253b
Resultado: OK
Próxima acción: ninguno (tarea cerrada; proxima Task 11 FIND-394)
Contrato: verificacion: matriz a-g por shell (campaign_verify_cmd devuelve -1): self-compare 7 stable/0 regresiones; +50% -> has_regression true (exit 1); PLACEHOLDER -> 0 regresiones + exit 2 con --fail-on-placeholder; host ajeno -> new_benchmarks; legacy sin host -> compara
evidencia:
  - claim: el seed fabricaba veredictos | evidencia: script de HEAD contra el reporte real -> 5 regresiones critical, max +37092.69% | confianza: alta
  - claim: baseline real capturado con extract+update-baseline | evidencia: benchmarks/criterion_baseline.json (7 labels, host Windows-AMD64, sin PLACEHOLDER) | confianza: alta
  - claim: review P2-01 approve por agente distinto | evidencia: ses_d7fcc841effeRgsMJMiy9fXJ3P | confianza: media (mismo modelo por fallback de cuota)
artefactos: benchmarks/criterion_baseline.json, scripts/bench_regression.py, docs/dev/tasks/FIND-665.md
invariantes: formato benchmarks del baseline y claves del JSON de compare que consumen los workflows; REGRESSION_THRESHOLD=10 unica copia; BASELINE_PATH fijo
deuda: ninguna
queda_pendiente: segunda revision con modelo distinto o humana (el fallback de modelo dejo el review no independiente por modelo); actualizar la fila del plan (el server esta WIP-bloqueado)
Próxima tarea si completa: FIND-394
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-394 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-394: canonical_p99 nunca se mide en el gate de PR
Estado: completed
Última acción: Decisión escrita y aplicada en BENCHMARKS §11 (Q5 resuelto: PR enforcement = compile-gate), review P2-01 approve, commit local 1219fad34
Resultado: OK
Próxima acción: ninguno — orquestador: registrar en Backlog/avance y cerrar la fila del plan
Contrato: canonical_p99 tiene medición acotada en PR o el compile-gate se declara suficiente por escrito: BENCHMARKS.md §11 (:529-533) + actionlint 0 + check-links 0
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-510 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-510: gate de tamaño del .crate en verify-release.ps1 (413 de crates.io)
Estado: completed
Última acción: Implementado, verificado y commiteado (0b6c64693): -CratePath + sección 2b con umbral 8 MiB; matriz real 1.76 MiB->0, 11 MiB->1, 8 MiB->0, 8 MiB+1->1, sin crate->0 (SKIP), path inexistente->2; review P2-01 APPROVE.
Resultado: OK
Próxima acción: ninguna - tarea cerrada; el orquestador decide la próxima
Contrato: verificacion: pwsh -NoProfile -File scripts/verify-release.ps1 -Tag v0.9.0 (real) -> ALL GREEN exit 0; matriz de fixtures -> contrato cumplido. evidencia: scripts/verify-release.ps1:338-369, docs/dev/tasks/FIND-510.md. invariantes: exit codes 0/1/2 conservados; include/exclude de Cargo.toml intactos; el modo fixture existente no cambia. deuda: ninguna. queda_pendiente: registro en plan/Backlog lo hace el orquestador; el gate SKIPea en CI porque release-verify.yml solo hace checkout (seguimiento no bloqueante).
Próxima tarea si completa: ninguna
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-263 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-263: fences TS validados por el gate de doc-examples
Estado: completed
Última acción: Review independiente lanzado por el orquestador: APPROVE (26 self-tests, byLang.ts 63, missing TS 0, sonda de metodo inventado -> exit 1). Commit 14749b605.
Resultado: OK
Próxima acción: En curso: FIND-308, FIND-772; pendiente FIND-937 (review); luego 671, 685, 320
Contrato: verificacion: check-doc-examples --json exit 0 (ts 63, missing 0), --self-test 26 PASS, check-links/check-docs 0
evidencia: script padre vs HEAD sobre arboles identicos: Python/Rust identicos, solo ts:63 nuevo
artefactos: scripts/docs/check-doc-examples.mjs, docs/dev/workflow/gate-doc-examples.md, docs/dev/tasks/complete/FIND-263.md
invariantes: budget Python 1 intacto; budget TS 0 como ratchet; fences-firma fragment sin fallar
deuda: runbook con numeros viejos (253/307 vs 238/277) y budget TS sin override CLI
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-308 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-308: VER-10 restante - write receipts en batches + superficies CLI/MCP
Estado: completed
Última acción: Implementado put_batch_certified (+ guards), CLI put --attest [--out], flag attest en memory_put/memory_put_batch, tests SDK/MCP/CLI-out, docs y golden de API. Commit local 5080333a8.
Resultado: OK
Próxima acción: ninguna - tarea cerrada; el plan continua con la wave 3 (FIND-394, FIND-937, FIND-510)
Contrato: verificacion: cargo nextest run -p vantadb --test write_receipts (19/19) + cargo nextest run -p vantadb-mcp -E 'test(receipt)' (2/2) + cargo clippy -p vantadb -p vantadb-mcp --all-targets -- -D warnings + cargo fmt --check -> todos OK. evidencia: claim=put_batch_certified emite un recibo verificable por registro / evidencia=src/sdk/api/memory.rs:2032 + tests/write_receipts.rs:498 / confianza=alta; claim=el wal surface del batch es no-frame honesto (frame compartido, sin hash por registro) / evidencia=src/attestation.rs:1027 / confianza=alta; claim=CLI y MCP exponen attest / evidencia=src/cli.rs Put{attest,out} + vantadb-mcp/src/handlers/tools.rs:2086 / confianza=alta. artefactos: docs/dev/tasks/FIND-308.md, tests/api/public-api.txt. invariantes: WriteReceipt schema v1 intacto; put_batch/put_batch_inner sin cambios de contrato; firma del engine intocada. deuda: bindings Python/WASM/TS sin certificacion (pre-existente, declarada); golden de API editado a mano (validacion final en job nightly). queda_pendiente: remove Backlog row + archive task file (server), push (owner).
Próxima tarea si completa: FIND-394
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-772 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-772: backfill idempotente de linaje + auditoria medible
Estado: completed
Última acción: Review r1 changes-required (2) -> fixes -> approve no independiente de modelo (fallback); waiver del owner del run. Commit 838803d1d: lineage_audit + backfill_lineage, probe 2000 ~128 us/arista.
Resultado: OK
Próxima acción: En vuelo: FIND-671; siguientes FIND-685, FIND-320; pendiente review de FIND-937
Contrato: verificacion: lineage_graph 14/14, vanta-memory 812/812 audit, clippy/fmt limpios
evidencia: probe 2000 records -> backfill 1999 aristas en 255 ms; 2a pasada 0 creadas; audit post without=0 duplicated=0
artefactos: vanta-memory/src/core/record/l1_writer.rs, examples/lineage_audit.rs, tests/lineage_graph.rs, docs/dev/tasks/FIND-772.md
invariantes: no backfill en reads; idempotencia probada en 2 pasadas
deuda: duplicated puede sobre-reportar arista colgante (declarado); review no independiente de modelo
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-671 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-671: ANN quality/determinism — metric warn, IVF determinista, sweep m=32 medido
Estado: completed
Última acción: 4 steps completados: sort determinista en collect_entries (+test RED/GREEN), warn build!=query en HNSW (+test), knobs RECALL_M/RECALL_EFC con m=32 medido (0.9195 vs 0.8375 @ ef=10), partial select lexical medido y descartado. Commit local 7945e4c20.
Resultado: OK
Próxima acción: ninguna: handoff al orquestador (plan wave 5 sigue con FIND-685)
Contrato: verificacion: cargo nextest run -p vantadb --lib -E 'test(ivf) or test(hnsw)' → 62/62 pass; cargo nextest run -p vantadb --lib --no-fail-fast → 2963/2964 (1 fallo PRE-EXISTENTE: index::core::tests::deserialize_truncated_never_panics, archivo no modificado); clippy --all-targets -D warnings → limpio; fmt --check → limpio. evidencia: claim=el build IVF itera DashMap sin ordenar y seed=42 no basta / evidencia=src/index/ivf.rs:72-86 + BENCHMARKS §14:1200-1208 + RED del test / confianza=alta; claim=m=32 mejora recall / evidencia=0.9195 vs 0.8375 @ ef=10 (docs/dev/tasks/FIND-671.md §Mediciones) / confianza=alta. artefactos: src/index/ivf.rs, src/index/search/nearest.rs, benches/hnsw_recall_ef.rs, docs/dev/tasks/FIND-671.md, docs/index.md. invariantes: wire format IVF intacto; scoring HNSW sin cambio; flat_threshold intacto. deuda: métrica de build no expuesta en Config (fuera de zona); partial select descartado con medición; warn-once diferido. queda_pendiente: review no independiente de modelo (fallback) → segunda revisión con modelo distinto o humana; avance en core-engine.md lo registra el orquestador.
Próxima tarea si completa: FIND-685
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-937 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-937: gate relacional antes del decode de metadata
Estado: completed
Última acción: Review 3 rondas (2 hits perdidos reales corregidos: bitset stale en IQL UPDATE y proyeccion vacia) -> approve no independiente de modelo; waiver del owner del run. Commits 1b65776c4 -> 3296780aa -> 5f93106b7 -> b82d363a9.
Resultado: OK
Próxima acción: Pendientes: FIND-685 y FIND-320 (rate limit del proveedor)
Contrato: verificacion: nextest find937 + sdk::search verdes; clippy/fmt
evidencia: payloads decodificados 4725 -> 330 (-93%), decode 84.3 -> 12.9 us/pata, header +23 us, recall 09029e78e3467e6d sin cambio
artefactos: src/storage/engine/get.rs, src/sdk/search/lexical.rs, src/sdk/serialization/mod.rs, src/executor.rs, tests/find937_bitset_coverage.rs, docs/dev/tasks/FIND-937.md
invariantes: orden de get_many intacto; almacenes con bitset 0 nunca rechazan
deuda: review no independiente de modelo; residuo Optional declarado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-311 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-311: 3 conversores de frontera nuevos (agents_md/amp/aimem), 32/32 tests
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan (bug del server). Commits: e0d95a2f9 + 0923d564d.
Resultado: OK
Próxima acción: Cerrar el plan 20/20 y archivarlo
Contrato: trabajo commiteado y revisado antes de la reversion
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-405 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-405: ADR gate por superficie real (13/13 casos vs 1/13)
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan (bug del server). Commits: 8ea349769.
Resultado: OK
Próxima acción: Cerrar el plan 20/20 y archivarlo
Contrato: trabajo commiteado y revisado antes de la reversion
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-685 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-685: CAS expected_version con 409/envelope MCP y all-or-nothing en batch (8+4+2 tests)
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan (bug del server). Commits: d96b51db7.
Resultado: OK
Próxima acción: Cerrar el plan 20/20 y archivarlo
Contrato: trabajo commiteado y revisado antes de la reversion
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-320 ===
Campaign ID: 0b59adf2-b558-4068-a550-c3b17203ab3d
Objetivo activo: FIND-320: retrieve() unificado trust-aware, opt-in y default byte-identico (5 tests nuevos)
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan (bug del server). Commits: 4c0cb1059.
Resultado: OK
Próxima acción: Cerrar el plan 20/20 y archivarlo
Contrato: trabajo commiteado y revisado antes de la reversion
Próxima tarea si completa: 
=== END RECITATION ===
~~~
