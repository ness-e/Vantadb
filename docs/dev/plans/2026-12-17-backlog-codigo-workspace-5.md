---
title: "Plan de ejecución: backlog de código workspace 5 (12 tareas con Paso 0 verificado)"
kind: plan
status: active
description: "Quinto lote de 12 tareas de código del workspace, cada una verificada por un subagente de Paso 0 (premisa medida, approach a reusar, relaciones/dependencias, riesgos y verify). 5 waves por solape de ficheros; todas se ejecutan."
---

# Plan de Ejecución: backlog de código workspace 5 (12 tareas con Paso 0 verificado)

> **Inicio:** 2026-12-17
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-17) — filas `FIND-781`, `FIND-400`, `FIND-907`, `FIND-292`, `FIND-951`, `FIND-948`, `FIND-180`, `FIND-409`, `FIND-981`, `FIND-175`, `FIND-187`, `FIND-181` de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` · **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → base doubt-driven-development, campaign-executor, progreso; skills de la sesión: spec-driven-development, writing-plans, plan-batch
> **Paso 0:** 12/12 tareas verificadas por subagente read-only en tandas de 5 (Regla 10e).

> **Regla del lote (H-05):** el lote lo listó el usuario con el criterio «nada fuera del
> workspace»: cada fila es ✅ DO, ninguna requiere publicar, cuentas, servicios externos ni
> decisiones de terceros. Ningún DEFER/SKIP sin `Pregunta:` + `Respuesta:` literales del owner
> en la fila. Sin `SPEC.md` en el repo y con los contratos definidos en cada fila (más el
> digest de Paso 0): no se genera spec nueva.

## Norma transversal de referencias (aplica a TODAS las tareas)

Toda tarea de código lee, **antes de actuar**, `.opencode/references/clean-code-clean-architecture.md` (mínimo el **Apéndice V**) y cierra exigiendo `/cleanCA` sobre el scope tocado. Routing por tipo de tarea y piso de skills por rol: `.opencode/references/agent-skills-selection.md`; el área de reglas dura del fichero tocado (`.opencode/rules/<area>.md`) es obligatoria y lazy.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 12 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 0 incógnitas abiertas (Paso 0 resuelto en las 12) · ⬇️ downhill = 12 tareas

**Waves:** 0 = harness docs + README + hooks · 1 = strategy docs + verify.ps1 · 2 = winget docs + filtros `$or` + ADR-0030 · 3 = docs de publicación + telemetría · 4 = bindings + fusión MCP. Un solo escritor por fichero dentro de una wave.

**Checkpoints:** tras wave 2 → `dev-tools/verify_changed.ps1`; tras wave 4 → suite acotada por crate; cierre → `dev-tools/verify.ps1`.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-781 | 0 | `docs/dev/tasks/complete/H-02-H-07.md` · `docs/dev/reviews/2026-11-26-harness-hardening.md` | — | las cifras en disputa quedan corregidas con su comando al lado y la sonda de MEMG-03 es re-ejecutable | `docs/dev/tasks/FIND-781.md` | 1d | 🟢 30min | 🟢 Baja | 🟦 | ⬜ PENDING |
| FIND-400 | 0 | `README.md` | — | el README dice que se versionan harness y comando, no el entorno del runner | `docs/dev/tasks/FIND-400.md` | 1d | 🟢 2h | 🟡 Media | 🟦 | ⬜ PENDING |
| FIND-907 | 0 | `.githooks/pre-commit` · `.githooks/pre-push` · doc del hallazgo | — | el cuelgue de actionlint queda documentado con evidencia y decisión (reporte upstream o mitigación como respuesta) | `docs/dev/tasks/FIND-907.md` | 1d | 🟢 2-4h | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-292 | 1 | `docs/dev/strategy/VantaDB-Analisis-Arquitectura-Producto-Competencia.md` · `docs/dev/strategy/VantaDB-Informe-Analisis-Completo.md` | — | las citas quedan anotadas como superadas por WIRE-16/ADR-0054 (nota fechada, sin reescribir el análisis) | `docs/dev/tasks/FIND-292.md` | 1d | 🟢 1h | 🟢 Baja | 🟦 | ⬜ PENDING |
| FIND-951 | 1 | `dev-tools/verify.ps1` (doc) · `docs/dev/operations/CI_POLICY.md` | — | la fila se cierra como ya implementada (`$Jobs` con techo de RAM) y los comandos de CI_POLICY se alinean | `docs/dev/tasks/FIND-951.md` | 1d | 🟢 30min | 🟡 Media | 🟦 | ⬜ PENDING |
| FIND-948 | 2 | `docs/dev/strategy/OEM_ONE_PAGER.md` · `docs/dev/strategy/VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md` · `docs/dev/strategy/ROADMAP.md` | FIND-292 en wave 1 (mismos docs de estrategia) | los docs marcan el canal winget como planeado/no disponible (404 confirmado), sin tocar el manifest | `docs/dev/tasks/FIND-948.md` | 1d | 🟡 2-4h | 🟢 Baja | 🟦 | ⬜ PENDING |
| FIND-180 | 2 | `src/sdk/types/record.rs` · `src/sdk/serialization/mod.rs` · parsers de bindings (`vantadb-python/src/convert.rs`, `vantadb-mcp/src/validation.rs`, `src/cli_handlers/crud.rs`) | — | existe un filtro `$or` aditivo (grupo anidado) evaluado por rama, con wire compat y tests de paridad AND↔OR | `docs/dev/tasks/FIND-180.md` | 3d | 🟢 1d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-409 | 2 | `docs/dev/architecture/adr/ADR-0030-brand-identity-naming-convention.md` | — | el ADR propuesto lleva una enmienda fechada con los workflow names reales (sin borrar el texto original) | `docs/dev/tasks/FIND-409.md` | 1d | 🟡 1d | 🟡 Media | 🟦 | ⬜ PENDING |
| FIND-981 | 3 | `gate-docs-21.md` · `ADR-0045` · `ADR-0030` · `avance/activo/ci-cd.md` · `bnd-08-publish-checklist.md` · `COMPARISON.md` | FIND-409 en wave 2 (ADR-0030) | los 6 docs dicen el hecho real (`vantadb-node` 0.9.0 publicado 2026-10-20, 0.10.0 no) y los 2 números sin fuente quedan medidos | `docs/dev/tasks/FIND-981.md` | 3d | 🟡 1d | 🟡 Media | 🟦 | ⬜ PENDING |
| FIND-175 | 3 | `src/telemetry.rs` · `src/llm.rs` · `scripts/install.ps1` · `scripts/install.sh` | — | existe logging local JSONL (opt-in de red, sin contenido de usuario) para los 3 eventos con campos whitelisted | `docs/dev/tasks/FIND-175.md` | 3d | 🟡 1d | 🟡 Media | 🟨 | ⬜ PENDING |
| FIND-187 | 4 | `vantadb-python/src` · `vantadb/ts/src` · `vantadb/native/src` · `vantadb/wasm/src` · `docs/api/BINDINGS_NAMESPACES.md` | FIND-180 en wave 2 (bindings) | la página con abstención queda expuesta por binding (o la paridad declarada se mantiene documentada con decisión) | `docs/dev/tasks/FIND-187.md` | 3d | 🟡 1-2d | 🟢 Baja | 🟨 | ⬜ PENDING |
| FIND-181 | 4 | `vantadb-mcp/src/handlers/tools.rs` · `vantadb-mcp/src/code.rs` · `docs/api/MCP.md` | FIND-180 en wave 2 (superficie MCP) | la fusión restante queda decidida con Gate D (owner) y, si se acepta, hecha con alias dispatch-only | `docs/dev/tasks/FIND-181.md` | 3d | 🟡 1d | 🟡 Media | 🟨 | ⬜ PENDING |

### Task 1: FIND-781 - cifras del informe del harness no coinciden

- **Verificación real:** ✅ CÓDIGO-REAL — `H-02-H-07.md:167` publica 11/11 y el informe §D.2 (`:666`) publica 12/12 para la misma ronda; ninguna cifra cuadra con su enumeración (task file 8+2+1+1=12 para un claim de 11; informe 8+5=13 para 12). `MEMG-03.md` no existe (borrado 2026-10-22 en `2d9d66a`; reconstruible de `83ef556f7`).
- **Medición:** `rg -n "11/11" docs/dev/tasks/complete/H-02-H-07.md` → `:167`; `rg -c "12/12" docs/dev/reviews/2026-11-26-harness-hardening.md` → 2; `git cat-file -e HEAD:docs/dev/tasks/MEMG-03.md` → falla
- **Gate Justificación:** cifras publicadas no reproducibles en el sistema de tareas; fix documental acotado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d alcanza · es ahora (wave 0).
- **Top 3 riesgos:** 1. editar cifras históricas crea una tercera versión; 2. el task file está en `complete/` y otras filas (FIND-779) lo referencian; 3. los self-tests no se re-correrán.
- **Pre-mortem:** se corrigen unas cifras y se rompe otra referencia; no queda claro cuál es la buena.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (sondas rg citadas) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | tercera versión de la cifra | una cifra por corrida con su comando, sin renumerar | verify |
  | 🟢×🟡 | sonda no re-ejecutable | agregar la línea `git show 83ef556f7:…` a §D.4 | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Patrón ronda 4: «comando → número, sin redondear».

### Task 2: FIND-400 - README afirma entorno de benchmark versionado

- **Verificación real:** ✅ CÓDIGO-REAL con línea desactualizada — la frase vive en `README.md:534` (no `:480`): «environment versioned in-repo»; la contraria en `BENCHMARKS.md:20`: runner hardware rotativo, run-scoped. Miente el README: el job corre en `ubuntu-latest` (`certification.yml:107`) y `/data/*` está gitignored (`.gitignore:70`).
- **Medición:** `rg -n "environment versioned in-repo" README.md` → `:534`
- **Gate Justificación:** contradicción directa entre dos docs canónicos; fix de 1 línea.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. prometer reproducibilidad que el CI no da; 2. los reportes de recall ya están gitignored (FIND-393); 3. tocar BENCHMARKS (no hace falta).
- **Pre-mortem:** se cambia el README y queda otra frase equivalente en otro doc.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (check-links/check-docs) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | reproducibilidad prometida | redactar «harness y comando versionados; runner CI-hosted» | verify |
  | 🟢×🟡 | frase gemela | rg de 'versioned in-repo' al cerrar | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Alternativa cara: versionar un JSON de entorno de referencia (caduca igual porque ubuntu-latest rota).

### Task 3: FIND-907 - actionlint cuelga con el bloque certificado

- **Verificación real:** ✅ CÓDIGO-REAL (estática; la reproducción dinámica exige editar el workflow, prohibido en read-only) — el sujeto es `snapshot-certification.yml:258` (`run_phase 02-unit-encrypted scoped 'test(snapshot) or test(pending_restore)'`); pin CI 1.7.7 (`docs-gates.yml:946-949`) vs local **1.7.12**; el hook ya lee el pin y nombra el mismatch (`pre-commit:265-275`), con techo de 60 s (`:277-288`) y escape SKIP (`:243-246`).
- **Medición:** `actionlint --version` → 1.7.12; `grep -oE 'actionlint_[0-9.]+_linux' .github/workflows/docs-gates.yml` → pin 1.7.7
- **Gate Justificación:** el repo ya tiene la mitigación; lo que falta es la decisión con evidencia (reportar upstream o cerrar).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. veredictos divergentes 1.7.12 local vs 1.7.7 CI; 2. umbral impredecible (+1 espacio = error, +10 = cuelgue); 3. editar el bloque certificado sigue prohibido.
- **Pre-mortem:** se "arregla" subiendo el pin local y se rompe el pin de CI; se reporta sin evidencia mínima reproducible.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (documento con evidencia + decisión) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | pin local ≠ CI | documentar la divergencia y el SKIP dirigido como respuesta | verify |
  | 🟢×🟡 | reporte sin repro | copia del workflow fuera del repo con +10 chars → timeout 124 | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `readiness.ps1` ya trata TIMEOUT como defecto del instrumento y continúa; en pre-commit el HANG sí bloquea.

### Task 4: FIND-292 - informes dicen que el pipeline L1→L3 no corre

- **Verificación real:** ✅ CÓDIGO-REAL con premisa REFUTADA (era cierta en el snapshot) — el pipeline automático L1→L3 sí corre en binarios shipped: `vantadb-server/src/main.rs:89-100` inyecta `wire_memory`; `scheduler.rs:102` pone `conversation_trigger` y `:104` spawnea `spawn_memory_scheduler`; `vantadb-mcp/src/server.rs:1098,1154` → `memory_scheduler::start`; prueba e2e `vantadb-mcp/tests/l0_l3_cycle_e2e.rs`. Cita obsoleta: `bootstrap.rs:332` hoy es TLS.
- **Medición:** `rg -n "spawn_memory_scheduler" vantadb-server/src vanta-memory/src` → call sites shipped; LOC re-medido: 1.709 LOC ≈ 5 % del crate (la fila decía 40 %)
- **Gate Justificación:** los informes de estrategia afirman algo falso que puede decidir roadmap; nota fechada es el fix mínimo.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. reescribir el análisis histórico; 2. ocultar matices reales (`vanta-cli server` no hospeda el scheduler; skip sin LLM); 3. derivar a GOV-05 sin decidir.
- **Pre-mortem:** se marca "resuelto" el informe sin matices y se pierde el matiz verdadero.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (notas datadas + gates de docs) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | falsificación histórica | nota datada, no reescritura | verify |
  | 🟢×🟡 | matiz perdido | incluir «vanta-cli server no, --mcp writer sí, skip sin LLM» | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Alternativa de la fila: plegar en GOV-05.

### Task 5: FIND-951 - build-jobs del pre-push

- **Verificación real:** ✅ CÓDIGO-REAL con premisa REFUTADA en HEAD (fix aplicado) — no queda ningún `--build-jobs 1` en `verify.ps1`: los 5 sitios usan `$Jobs` (`:525,563,578,679,705`), con techo por RAM libre (`:380,390`; <6 GB→1, <10 GB→2) y justificación escrita (`:382-387,520-524`). Quedan 2 `--build-jobs 1` en CI_POLICY (`:371` coste medido de mcp_tests, `:958` coverage) y un `-j 1` fijo con razón R4 (`:736`).
- **Medición:** `rg -n -- '--build-jobs' dev-tools/verify.ps1` → 0 con valor 1 en ejecución; 11,9 GB libres → `$Jobs`=4
- **Gate Justificación:** la fila sigue 🟠 PARCIAL; el cierre honesto es documentar y alinear los 2 comandos de CI_POLICY.
- **Gate Result:** ✅ DO (re-definida)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. FreeRAM es una foto, no el commit limit (FIND-956 ya materializó el abort); 2. ningún gate caza una regresión a 1 fijo; 3. los conteos de binarios cambiaron (46 [[test]]).
- **Pre-mortem:** se reabre el incidente de RAM por asumir que el techo alcanza.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (AST + docs) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | pico de enlaces 4 tras la foto | dejar el techo y documentar el límite; no subir cupo | verify |
  | 🟢×🟡 | regresión silenciosa | proponer check estático (no en esta tarea) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** La medición real (push con nextest) queda pendiente fuera del workspace.

### Task 6: FIND-948 - winget vendido en docs pero no publicado

- **Verificación real:** ✅ CÓDIGO-REAL — 404 confirmado en vivo vía API de GitHub (`microsoft/winget-pkgs` manifests `n/ness-e/VantaDB`); 3 hits de comando en docs (`OEM_ONE_PAGER.md:127`, `VANTADB_DEV_LANDING_AND_ENTERPRISE_SPEC.md:56,130`, `ROADMAP.md:121` sin comando); `packaging/winget/ness-e.VantaDB.yaml:7-11` ya dice "STATUS: NOT PUBLISHED", YAML válido y sha256 coincide con el sidecar real de v0.9.0.
- **Medición:** `rg -n 'winget install ness-e.VantaDB' docs/ README.md packaging/` → 3 hits; API → 404
- **Gate Justificación:** docs que venden un canal inexistente; fix documental in-workspace mientras publicar es del owner.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. material orientado a cliente: "planned" conserva la intención; 2. si se publica el canal, revertir en el mismo cambio; 3. sin riesgo de código.
- **Pre-mortem:** se elimina la promesa y se lee como regresión de mensaje.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (check-links/check-docs/check-packaging-versions) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | mensaje regresivo | nota "planned, not yet available" (patrón FAQ:42-46) | verify |
  | 🟢×🟡 | publish futuro | dejar el TODO de revert en el mismo hunk | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** El manifest no se toca (válido y veraz).

### Task 7: FIND-180 - filtros `$or` en bindings

- **Verificación real:** ✅ CÓDIGO-REAL — filtro AND-only plano: `MemoryFilter = Vec<MemoryFilterItem>` (`src/sdk/types/record.rs:55-56`), `FilterOp` cerrado a 6 comparadores (`:27-45`), evaluación `.all()` (`src/sdk/serialization/mod.rs:1077`); `Or`/`AnyOf` no existen en ningún lado. Spec preparada: `docs/dev/research/find-180-filtros-or-spec.md` (commit `dd7eb3690`, 11 pasos T0-T10). Hoy `$or` se malinterpreta en silencio como nombre de campo (peor que error).
- **Medición:** `rg 'Or|AnyOf' src/parser src/query.rs src/sdk/types/record.rs` → 0 variantes; `(Select-String docs/dev/research/find-180-filtros-or-spec.md '^\| \`FIND-180-T').Count` → 11
- **Gate Justificación:** funcionalidad ausente con spec y wire compat posible; el malinterpretar silencioso es un bug de contrato.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. compat de wire (campo nuevo con `#[serde(default)]`) y goldens (`wire-schema.json:399`, `openapi.yaml`) · 2. colisión de número de ADR con ADR-0068 ya tomado · 3. `vantadb-ts/node/wasm` no existen en este checkout: T5/T6/T8 no se pueden hacer acá.
- **Pre-mortem:** se implementa el parser pero no la evaluación por rama; se rompe el golden sin declararlo.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (nextest -p vantadb + tests de paridad AND↔OR) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | wire incompat | `#[serde(default)]` + test legacy | verify |
  | 🟡×🟡 | cap no aplicado | test: `$or` con 65 ramas → Validation error | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Opción c de la spec §4: `#[non_exhaustive] enum FilterAny { Any(Vec<Vec<MemoryFilterItem>>) }` + `filter_any: Option<FilterAny>` en `MemoryListOptions` (`record.ts:544`) + evaluador por rama (`mod.rs:1073`) + `$or` en los 4 parsers (Python `convert.rs:823`, MCP `validation.rs:328`, CLI `crud.rs:707`, TS). Si no entra en appetite: entregar core + Python/MCP y dejar TS/Node/WASM como FIND documentado.

### Task 8: FIND-409 - ADR afirma una verificación falsa

- **Verificación real:** ✅ CÓDIGO-REAL con calificativo REFUTADO — `ADR-0030:46` afirma que los 4 workflows del README existen; solo `ci-rust.yml` existe: `gate-docs-21.yml`, `sec-codeql-30.yml` y `heavy-certification-50.yml` no. Además el ADR está **`proposed`** (`:4`), no aceptado como dice el Backlog.
- **Medición:** `Get-ChildItem .github/workflows -Name | Select-String 'gate-docs-21|sec-codeql-30|heavy-certification-50'` → 0; `… 'ci-rust.yml'` → 1
- **Gate Justificación:** un ADR con un claim falso envenena decisiones futuras; enmienda fechada es mínimo.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. si el owner la considera aceptada, editar viola §4 → supersesión; 2. los índices de ADR son generados; 3. coordinar con FIND-399 (barrido de nombres viejos de workflow).
- **Pre-mortem:** se corrige el ADR y se reintroducen los nombres viejos en otros runbooks.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (check-harness-contract + verificación manual) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | editar un ADR aceptado | verificado `proposed`; si cambia, usar supersesión | verify |
  | 🟢×🟡 | nombres viejos reintroducidos | coordinar con FIND-399 | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Mapeo real: `gate-docs-21.yml`→`docs-gates.yml`, `sec-codeql-30.yml`→`platform-ops.yml`, `heavy-certification-50.yml`→`certification.yml`.

### Task 9: FIND-981 - docs dicen que vantadb-node nunca se publicó

- **Verificación real:** ✅ CÓDIGO-REAL con el hecho REFUTADO y la mentira VERIFICADA — `vantadb-node` sí está publicado en npm: `0.9.0`, `latest`, desde `2026-10-20T07:20:44Z` (evidencia in-repo: `PUBLISH.md:544`, `complete/FIND-474.md:18`, `SURFACE_MANIFEST.md:32,55`); `0.10.0` no está (E404) y queda el placeholder `0.0.0-stage` (FIND-454). Mienten: `gate-docs-21.md:22`, `ADR-0045:40,125,136`, `ADR-0030:34,40,60,85`, `avance/activo/ci-cd.md:476`, `bnd-08-publish-checklist.md:18`, `Informe-Analisis-Completo.md:485`. Números sin fuente: `COMPARISON.md:150` dice MAX_K=1_000 (real `src/config.rs:96` → 10_000) y `:65` etiqueta Recall@10 0.9560 como 10K (es 50K, `BENCHMARKS.md:28`).
- **Medición:** `npm view vantadb-node version dist-tags --json` → 0.9.0/latest (red); in-repo `rg -n 'vantadb-node' PUBLISH.md docs/api/SURFACE_MANIFEST.md` → mediciones fechadas
- **Gate Justificación:** docs que contradicen un hecho publicado y números sin fuente; fix documental acotado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. editar ADRs aceptados → nota de errata/supersesión; 2. "publicado" es ambiguo (0.9.0 sí, 0.10.0 no) → redactar preciso; 3. la re-verificación npm exige red.
- **Pre-mortem:** se escribe "publicado" sin versión y se miente igual.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (check-links/check-docs) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | edición de ADR aceptado | errata fechada o ADR nuevo | verify |
  | 🟢×🟡 | ambigüedad de versión | «0.9.0 publicada el 2026-10-20; 0.10.0 aún no» | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Precedente de redacción: `docs/wiki/api/node.md` (citado en `FIND-474.md:68`).

### Task 10: FIND-175 - telemetría local del install-loop

- **Verificación real:** ✅ CÓDIGO-REAL — `DISTRIBUTION.md:204-206` dice "spec only … nothing transmits today"; los 3 eventos (`install_completed`/`first_recall`/`fallback_used`) → 0 matches en src/, bindings, web y scripts. Existe `src/telemetry.rs:1-90` (TEC-09, opt-in `VANTADB_TELEMETRY`, respeta `DO_NOT_TRACK`, solo construye payload, consumido por `src/metrics/diagnostics.rs:101`); los install scripts no emiten eventos; el fallback solo hace `tracing::warn!` (`src/llm.rs:752`).
- **Medición:** `rg -c 'install_completed|first_recall|fallback_used' src/` → 0; `rg -n 'VANTADB_TELEMETRY' src/telemetry.rs` → `:5,58-59,87-88`
- **Gate Justificación:** item de spec sin implementar con hogar existente y deny-list definida.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. privacidad: deny list (`DISTRIBUTION.md:228-231`) exige enum cerrado, nunca `String` libre; 2. correlación: nonce per-run no persistido; 3. crecimiento del JSONL sin tope.
- **Pre-mortem:** un campo libre filtra contenido de memoria; el envío por red queda ON por accidente.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`cargo test --lib telemetry` + clippy) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | leak de PII | enum cerrado + deny-list test + sin IDs estables | verify |
  | 🟢×🟡 | red ON por default | test: default OFF de red | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Reusar `src/telemetry.rs`: enum cerrado de 3 variantes + escritor JSONL local (`~/.vantadb/telemetry-events.jsonl`), append best-effort, sin red. Antes de implementar hay que resolver O2/O3 del spec (consent/revocación/retención y correlación server-side). Si no se resuelven, entregar el logging local con los defaults del spec y dejar O2/O3 como FIND.

### Task 11: FIND-187 - abstención page-shaped por binding

- **Verificación real:** ✅ CÓDIGO-REAL — el core produce la página con abstención (`src/sdk/search/page.rs:493-504`: `abstained` solo si `confidence_threshold` configurado y sin hits; `AllQuarantined` vs `NoCandidatesAboveThreshold`; campos `vector_types.rs:225-228`; `Embedded::search_page` `src/sdk/search/mod.rs:144-147`) y HTTP/MCP la transportan (`handlers.rs:663-719`, `tools.rs:4774-4796`). Los 4 bindings la pierden (`rg -c abstention_reason` en los 4 → 0). Ya declarado: `BINDINGS_NAMESPACES.md:163,171-177` y SCH-07 eligió paridad parcial declarada (`closed/SCH-07.md:60,82`).
- **Medición:** `rg -c abstention_reason vantadb-python/src vantadb/ts/src vantadb/native/src vantadb/wasm/src` → 0
- **Gate Justificación:** gap declarado, pero la fila pide «evaluar si un consumidor lo pide»: el Paso 0 confirma que no hay consumidor.
- **Gate Result:** ✅ DO (con decisión: implementar el método page-shaped aditivo o mantener la paridad declarada; YAGNI manda si no hay consumidor)
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. tocar el `search` actual que devuelve array (debe ser aditivo, minor); 2. gates de paridad de bindings y `.pyi`/`.d.ts`; 3. escenarios de paridad no lo cubren.
- **Pre-mortem:** se cambia la firma existente y se rompe compat; se implementa en 4 bindings sin consumidor.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (paridad de bindings + tests por binding) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | breaking del search actual | método ADITIVO (`search_page`), no cambiar el existente | verify |
  | 🟢×🟡 | sin consumidor | decisión explícita YAGNI documentada en el task file | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Wire canónico: `abstained`, `abstention_reason`. Si se implementa: reusar `Embedded::search_page` (misma ruta que HTTP/MCP), fila de matriz en `BINDINGS_PARITY.md`, paso en `tests/parity/scenario.json`.

### Task 12: FIND-181 - fusión MCP de superficie

- **Verificación real:** ✅ CÓDIGO-REAL con números REFUTADOS — el informe recomienda 87→~65 (agent ~45); hoy full 88 listadas (pin `mcp_tests.rs:5618-5623`), 103 definidas, brain 16 (default), agent 41, dev 40, memory 24 (`MCP.md:332-341`). La fila decía 85→65 y 79/37: obsoleto (WIRE-02 2026-09-27 y crecimiento posterior). Fusiones ya hechas: aliases API-04, WIRE-02 (`code_*`→`code_explore`/`code_search`, `memory_forget`→`memory_delete`, dispatch-only `tools.rs:1614-1637`), `vanta_dispatch`, perfiles. **Faltan** las 3 de la fila: `search_with_method`→`memory_search {method}`, `code_*`→una primitiva con modos, `bulk_import_file`↔`bulk_import_stream`.
- **Medición:** `rg -c '"name":' vantadb-mcp/src/handlers/tools.rs` → 84 base (+extendidas); `rg -n 'full_tools.len\(\)' -A2 vantadb-mcp/tests/mcp_tests.rs` → 88
- **Gate Justificación:** la fusión restante cambia schemas de tools MCP = contrato público → **Gate D (decisión del owner)** antes de implementar.
- **Gate Result:** ✅ DO (con Gate D obligatorio en DISCOVERY)
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. romper clientes que llaman por nombre (mitigable con alias dispatch-only); 2. conteos pinneados en tests/docs/`config.rs:10-14` (ya stale)/catálogo `total_tools` 97/`validate-docs-coverage.ps1` §6; 3. `MCP.md` debe reflejar la implementación real (regla `server-mcp.md:12-13`).
- **Pre-mortem:** se fusiona sin alias y se rompe el perfil agent; se actualizan los tests pinneando mal.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (mcp_tests de perfiles + conteos + MCP.md) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | clientes rotos | alias dispatch-only (precedente API-04/WIRE-02) | verify |
  | 🟡×🟡 | conteos desincronizados | actualizar todos en el mismo commit con rg | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Gate D: si el owner no acepta las fusiones en esta corrida, el entregable es la recomendación escrita con números actuales y la fila se re-define. La más barata si acepta: `search_with_method` (schema ya superconjunto de `memory_search`).

## Notas del run

- **Paso 0 (2026-12-17):** 12/12 digests por subagente read-only en tandas de 5 (Regla 10e). Re-definidas con evidencia: FIND-400 (línea :534, miente el README), FIND-907 (fix del repo ya hecho; falta decisión upstream), FIND-292 (REFUTADA: el pipeline sí corre en shipped), FIND-951 (REFUTADA: ya usa $Jobs), FIND-948 (404 vivo + 4 sitios), FIND-180 (verificada, spec de 11 pasos y colisión de ADR), FIND-409 (3 de 4 workflows no existen; ADR proposed), FIND-981 (hecho refutado: vantadb-node SÍ publicado 0.9.0; los docs mienten), FIND-175 (verificado), FIND-187 (verificado, sin consumidor), FIND-181 (números refutados; fusión restante = Gate D), FIND-781 (verificado).
- **plan-adjust [2026-12-17]:** las 12 filas pasan a ✅ DO con alcance ajustado; ninguna se descarta.
