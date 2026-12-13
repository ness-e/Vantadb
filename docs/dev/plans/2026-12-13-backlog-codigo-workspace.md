---
title: "Plan de ejecución: backlog de código workspace (10 tareas sin salir del repo)"
kind: plan
status: active
description: "Diez tareas de código ejecutables y verificables dentro del workspace, sin publicar, sin cuentas y sin servicios externos. Lote del usuario: todas se ejecutan."
---

# Plan de Ejecución: backlog de código workspace (10 tareas sin salir del repo)

> **Inicio:** 2026-12-13
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-13) — filas `FIND-253`, `FIND-940`, `FIND-1041`, `FIND-1045`, `FIND-212`, `FIND-293`, `FIND-315`, `FIND-629`, `FIND-1043`, `FIND-1047` de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` — **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → base ci-cd-and-automation, doubt-driven-development, campaign-executor, progreso; skills del pipeline ya cargadas en esta sesión (brainstorming, writing-plans, planning-and-task-breakdown, spec-driven-development, idea-refine, documentation-skill)

> **Regla del lote (H-05):** el lote lo listó el usuario con el criterio «nada fuera del
> workspace»: cada fila es ✅ DO o un prerequisito declarado, y ninguna requiere publicar,
> cuentas, servicios externos ni decisiones de terceros. Ningún DEFER/SKIP sin
> `Pregunta:` + `Respuesta:` literales del owner en la fila. Sin `SPEC.md` en el repo y
> con los contratos definidos en cada fila: no se genera spec nueva.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 10 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 3 incógnitas abiertas · ⬇️ downhill = 10 tareas (steps por definir en DISCOVERY de cada task file)

**Waves:** 0 = benchmarks, CI y packaging (zonas disjuntas, ≤1 escritor por workflow) · 1 = código Rust y MCP (≤2 carriles de compilador por ventana). Sin dependencias entre tareas.

**Checkpoints:** tras wave 0 → contratos mecánicos de cada fila (rg, gates locales, dry-runs); tras wave 1 → tests acotados por crate + `dev-tools/verify_changed.ps1` antes de cerrar el plan.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|-----------|-----------|---------|--------|
| FIND-253 | 0 | `benchmarks/competitive_bench.py` | — | el reporte separa setup e ingest por engine con el mismo criterio | `docs/dev/tasks/FIND-253.md` | 1d | 🟢 2-3h | 🟡 | 🟨 | ⬜ PENDING |
| FIND-940 | 0 | `.github/workflows/ci-rust.yml` (guard Tests Executed) | — | una suite cancelada por infraestructura se distingue del skip y del failure en el veredicto del guard | `docs/dev/tasks/FIND-940.md` | 1d | 🟡 2-3h | 🟠 | 🟨 | ⬜ PENDING |
| FIND-1041 | 0 | `integrations/*/pyproject.toml`, `integrations/langchain/dist/` | — | sin artefactos 0.5.0 versionados y pins unificados con gate previo verde | `docs/dev/tasks/FIND-1041.md` | 1d | 🟢 2-4h | 🟠 | 🟦 | ⬜ PENDING |
| FIND-212 | 0 | `.github/workflows/release-binaries.yml` (step SBOM) | — | el step de SBOM genera también el inventario npm y lo sube como asset | `docs/dev/tasks/FIND-212.md` | 1d | 🟢 2-4h | 🟡 | 🟦 | ⬜ PENDING |
| FIND-315 | 0 | `benchmarks/beir_recall_bench.py` | — | el número de SciFact se produce forzando HNSW o declarando el modo exacto en el reporte | `docs/dev/tasks/FIND-315.md` | 1d | 🟢 2-4h | 🟡 | 🟦 | ⬜ PENDING |
| FIND-1045 | 1 | `src/wal.rs`, `src/config.rs` | — | el default Periodic ya no equivale a Always, con bench before/after registrado | `docs/dev/tasks/FIND-1045.md` | 1d | 🟡 2-4h | 🟡 | 🟨 | ⬜ PENDING |
| FIND-293 | 1 | `vanta-memory/src/services/scheduler.rs`, `vanta-memory/tests/scheduler_crash.rs` | — | test del loop completo: un panic en el pass no mata el loop y el tick siguiente reclama | `docs/dev/tasks/FIND-293.md` | 1d | 🟢 2-4h | 🟢 | 🟨 | ⬜ PENDING |
| FIND-629 | 1 | `src/cli.rs` (McpCommand), `src/cli_handlers/mcp_init.rs` | — | `mcp remove` y `mcp list` existen, parsean y operan sobre la config inyectada | `docs/dev/tasks/FIND-629.md` | 1d | 🟡 4h | 🟡 | 🟨 | ⬜ PENDING |
| FIND-1043 | 1 | `vantadb-mcp/src/validation.rs`, `vantadb-mcp/src/handlers/tools.rs`, `src/sdk/importers/mod.rs` | — | rutas absolutas rechazadas y cap de tamaño aplicado antes de leer, con tests | `docs/dev/tasks/FIND-1043.md` | 1d | 🟡 4-6h | 🟠 | 🟨 | ⬜ PENDING |
| FIND-1047 | 1 | `src/server/handlers.rs`, path de query del SDK | — | la latencia de query se registra también en el path SDK embebido, una sola vez | `docs/dev/tasks/FIND-1047.md` | 1d | 🟡 4-6h | 🟡 | 🟨 | ⬜ PENDING |

### Task 1: FIND-253 — la región Ingest se mide asimétrica entre engines

- **Verificación real:** ✅ CÓDIGO-REAL — en `benchmarks/competitive_bench.py` el timer de Vanta arranca tras el setup (`:301`) mientras Lance/Chroma incluyen connect/collection+prep en el suyo (medido por la fila, viva 2026-11-27).
- **Medición:** `rg -n 'start_time = time.perf_counter' benchmarks/competitive_bench.py` → Vanta `:301` tras el setup (fila, 2026-11-27)
- **Gate Justificación:** asimetría confirmada; opción (b) de la fila (medir setup aparte para todos) es la que cumple el criterio «solo código» del lote. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (comparación publicada despareja) · appetite alcanza · es ahora (ola 0).
- **Top 3 riesgos:** 1. tocar timers rompe la comparabilidad histórica · 2. Lance/Chroma no están en todo entorno (debe degradar claro) · 3. el setup de Vanta queda fuera del reporte sin notarlo.
- **Pre-mortem:** se separa mal y ahora Vanta mide de más; el reporte suma setup+ingest en vez de compararlos lado a lado.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A (sin publish)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | el split setup/ingest no suma igual en los 3 engines | el reporte muestra setup e ingest por separado para todos, sin total mezclado | DISCOVERY de la tarea |
  | 🟢×🟡 | engine ausente deja el bench a medias | ausencia nominal en el reporte, nunca crash silencioso | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 2: FIND-940 — un cancelled de infraestructura enciende el required

- **Verificación real:** ✅ CÓDIGO-REAL — el guard `Tests Executed (guard)` (`ci-rust.yml:1112`) cuenta `success|failure` como ejecutado (`:1186`) y todo lo demás (incl. `cancelled`) lo manda a la lista de fallo del required.
- **Medición:** `rg -n 'Tests Executed' .github/workflows/ci-rust.yml` → job en `:1112`, lógica `success|failure` en `:1186` (2026-12-13); el `cancelled` de infra es la medición de la fila sobre el run `f7adc6166`
- **Gate Justificación:** comportamiento confirmado en el YAML actual; fix acotado a la lógica del guard sin debilitar el propósito FIND-787 (un skip no debe satisfacer el required). Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (un required rojo por runner caído bloquea merges sin medir nada) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. tratar cancelled como ejecutado y abrir el hueco que FIND-787 cerró · 2. distinguir mal cancelación provocada de la de infra · 3. el mensaje deja de decir qué reintentar.
- **Pre-mortem:** el guard pasa a aceptar cancelled y un suite que nunca corrió satisface el required en verde.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico + actionlint · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | aceptar cancelled reabre el hueco del skip | cancelled se reporta como categoría propia (infra), nunca como ejecutado | DISCOVERY de la tarea |
  | 🟢×🟡 | el veredicto deja de nombrar suite y estado | el mensaje conserva suite + estado por nombre | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 3: FIND-1041 — wheels obsoletos en dist/ y pins de SDK inconsistentes

- **Verificación real:** ✅ CÓDIGO-REAL — `integrations/langchain/dist/` contiene `vantadb_langchain-0.5.0` (whl + tar.gz) con el workspace en 0.10.0, y los pins dicen `>=0.6.1,<0.11.0` (langchain y llamaindex medidos).
- **Medición:** `Get-ChildItem integrations/langchain/dist` → `vantadb_langchain-0.5.0-py3-none-any.whl` + `.tar.gz` · `rg -n 'vantadb-py>=' integrations/langchain/pyproject.toml` → `>=0.6.1,<0.11.0` (2026-12-13)
- **Gate Justificación:** artefacto viejo y pins divergentes confirmados en disco; fix = borrado + unificación + gate previo. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (riesgo de publicar un artefacto equivocado) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. borrar un dist que algo trackea como fuente · 2. unificar pins y romper un adapter con base distinta a propósito · 3. el gate nuevo bloquea releases legítimos.
- **Pre-mortem:** se borra el dist pero otro adapter tiene el suyo; el pin unificado deja a un adapter sin resolver en el próximo minor.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A (sin publish en esta tarea)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | quedan dists viejos en otros adapters | inventario completo de `integrations/*/dist` antes de borrar | DISCOVERY de la tarea |
  | 🟢×🔴 | el gate de versión bloquea un release sano | el gate compara contra el workspace actual, no contra un literal | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 4: FIND-1045 — SyncMode::Periodic por defecto equivale a Always

- **Verificación real:** ✅ CÓDIGO-REAL — `src/wal.rs:1126` documenta el default `threshold = 1` (sync por escritura) para `Periodic`.
- **Medición:** `rg -n 'Default threshold for.*Periodic' src/wal.rs` → `:1126 threshold = 1 (sync every write)` (2026-12-13)
- **Gate Justificación:** default medido en el código; el cambio va con bench local antes/después (Regla 9). Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (el modo «intermedio» documentado es el más lento) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. subir el umbral cambia durabilidad percibida sin medir · 2. tests que fijan counter=0 con threshold 1 · 3. el default viejo estaba elegido por una razón no escrita.
- **Pre-mortem:** se sube el umbral sin bench y la durabilidad queda peor que antes sin que nadie lo mida.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato + bench registrado · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | cambio de default sin evidencia de durabilidad | bench before/after en el task file antes de fijar el valor | DISCOVERY de la tarea |
  | 🟢×🟡 | tests del WAL asumen threshold 1 | actualizarlos con el nuevo default y su justificación | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 5: FIND-212 — SBOM TS/npm faltante

- **Verificación real:** ✅ CÓDIGO-REAL — el step SBOM vive hoy en `release-binaries.yml:156` («Rust + Python, ex release-sbom.yml fusionado aqui»): genera `sbom.json` (cargo) y `sbom-python.json` (cyclonedx_py), sin parte npm.
- **Medición:** `rg -n 'Generate SBOM' .github/workflows/release-binaries.yml` → `:156` con cargo-cyclonedx + cyclonedx_py únicamente (2026-12-13)
- **Gate Justificación:** hueco confirmado en el workflow actual (la fila citaba el archivo viejo ya fusionado); fix = paso npm en el mismo step. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (el inventario de release queda incompleto) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. la tool npm elegida no existe en el runner y rompe el release · 2. el SBOM npm no se sube como asset junto a los otros dos · 3. duplica el paso en vez de extenderlo.
- **Pre-mortem:** se genera el SBOM npm pero el upload de assets no lo incluye y nadie lo ve.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico + actionlint · Commit ✅ · Release N/A (sin publish en esta tarea)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | tool npm ausente en el runner | usar la misma familia cyclonedx ya instalada en el paso | DISCOVERY de la tarea |
  | 🟢×🟡 | el asset nuevo no se sube | agregarlo a la misma lista de upload existente | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 6: FIND-293 — crash del loop completo del scheduler sin test

- **Verificación real:** ✅ CÓDIGO-REAL — el loop corre el pass vía `spawn_blocking` (`vanta-memory/src/services/scheduler.rs:391`); el test existente fuerza el crash sobre `run_pass` (la unidad), no sobre el loop que debe seguir vivo.
- **Medición:** `rg -n 'spawn_blocking' vanta-memory/src/services/scheduler.rs` → `:391` (loop) y `:433` (otra ruta) (2026-12-13); cobertura actual del loop documentada en la fila
- **Gate Justificación:** hueco de cobertura confirmado por la fila (WIRE-18); fix = test nuevo del loop, sin tocar producción salvo defecto que el test destape. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (la resiliencia del proceso no está probada de punta a punta) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. el test del loop es flaky por tiempos · 2. el loop no expone un seam testeable sin refactor · 3. el reclaim del tick siguiente depende de estado no determinista.
- **Pre-mortem:** el test pasa por timing casual y no prueba la rama JoinError; o el loop sí muere y el arreglo de producción se sale del alcance.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | test flaky por sincronización con el loop | waits por condición (nunca sleeps fijos), mismo idioma que la suite del scheduler | DISCOVERY de la tarea |
  | 🟢×🔴 | el loop muere con el panic (defecto real) | si aparece, fix mínimo en la rama JoinError dentro de esta tarea | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 7: FIND-315 — el número de SciFact mide el flat scan, no el HNSW

- **Verificación real:** ✅ CÓDIGO-REAL — el corpus SciFact (5.183 nodos) queda bajo el `flat_threshold` default 10000 (`src/config.rs:513`); el banco ya lee y reporta el modo (`beir_recall_bench.py:594-602,638`) pero no lo fuerza.
- **Medición:** `rg -n 'flat_threshold|FLAT_THRESHOLD' benchmarks/beir_recall_bench.py` → lee env/default y reporta `search_mode` (`:594-602`), sin fijarlo (2026-12-13)
- **Gate Justificación:** el reporte actual declara el modo pero el número publicado sigue siendo el del barrido exacto; fix = forzar HNSW en la corrida del banco (o declararlo en el resultado). Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (recall@10 = 1.0 por construcción no dice nada del grafo) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. forzar HNSW cambia el número y parece regresión sin contexto · 2. el umbral por env no llega al proceso del bench · 3. el reporte mezcla corridas flat y hnsw.
- **Pre-mortem:** se fija el env en el lugar equivocado y la corrida sigue en flat con el reporte diciendo hnsw.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | el env no llega al subproceso correcto | verificar `search_mode` en la salida misma de la corrida | verify de la tarea |
  | 🟢×🟡 | el recall baja y parece regresión | el reporte declara el modo junto al número, sin mezclar corridas | DISCOVERY de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 8: FIND-629 — McpCommand solo implementa Init

- **Verificación real:** ✅ CÓDIGO-REAL — `enum McpCommand` (`src/cli.rs:426`) solo tiene la variante `Init`; no existe forma de desvincular ni auditar lo inyectado.
- **Medición:** `rg -n 'enum McpCommand' -A 6 src/cli.rs` → único variant `Init` en `:426-428` (2026-12-13)
- **Gate Justificación:** asimetría confirmada; fix simétrico a `init` reusing su misma lógica de lectura/escritura de config. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (dejar configs apuntando a un binario inexistente sin salida) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. `remove` borra la config entera del usuario en vez de solo la clave `vantadb` · 2. `list` inventa estado que no está en disco · 3. los clientes con formatos distintos divergen.
- **Pre-mortem:** remove deja el JSON inválido o se come claves ajenas del mismo fichero.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (semántica de remove: clave vs fichero) · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico + tests · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | remove destruye claves ajenas del mismo fichero | quitar solo la entrada `vantadb`, con test de preservación como el de inject | DISCOVERY de la tarea |
  | 🟢×🟡 | list lee de un sitio distinto al que init escribió | ambas operaciones comparten el resolver de ruta existente | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 9: FIND-1043 — bulk_import_file acepta rutas absolutas sin límite de tamaño

- **Verificación real:** ✅ CÓDIGO-REAL — `validate_safe_path` (`vantadb-mcp/src/validation.rs:80-91`) solo rechaza `..`, backslash y NUL (una ruta absoluta pasa), y la lectura es `read_to_string` sin cap (`src/sdk/importers/mod.rs:111-117`).
- **Medición:** lectura de `validation.rs:80-91` (sin rechazo de absolutas) e `importers/mod.rs:111-117` (`read_to_string` directo) (2026-12-13)
- **Gate Justificación:** frontera de confianza confirmada en el código; fix = rechazar absolutas + cap pre-lectura + tests, todo interno. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (lectura arbitraria del host volcable a la BD consultable + OOM) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. rechazar absolutas rompe flujos legítimos locales documentados · 2. el cap se aplica tras leer (inútil) · 3. la decisión de frontera (¿local confiable?) queda sin escribir.
- **Pre-mortem:** se pone el cap después de `read_to_string` y el OOM sigue vivo; o se rechazan absolutas y el MCP embebido deja de importar exports válidos.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (frontera de confianza local documentada vs rechazo duro) · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico + tests · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | el cap no frena la lectura completa en memoria | leer con límite (take cap+1) antes de parsear | DISCOVERY de la tarea |
  | 🟢×🟡 | rutas relativas con `..` escapado por symlinks | la validación semántica se suma a la de forma, sin prometer sandbox total | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 10: FIND-1047 — QUERY_LATENCY solo se registra en el handler HTTP

- **Verificación real:** ✅ CÓDIGO-REAL — el único call site real de `record_query_latency` está en el handler HTTP (`src/server/handlers.rs:131-133`); el registry define el histograma (`registry.rs:37`) y un uso en shutdown (`:1004`).
- **Medición:** `rg -n 'QUERY_LATENCY|record_query_latency' src/server/handlers.rs` → único sitio `:131-133` (2026-12-13)
- **Gate Justificación:** ceguera de métrica confirmada; fix = registrar una sola vez en el path SDK compartido por HTTP/MCP/embebido, sin duplicar en bindings. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (sin p99 de query en los despliegues mayoritarios) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. doble registro (SDK + handler) inflando el histograma · 2. registrar rutas que no son query · 3. costo por llamada en el path caliente sin medir.
- **Pre-mortem:** se registra en cada binding y el histograma cuenta 3×; o se registra en un sitio que el HTTP no usa y el camino HTTP queda ciego.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (punto único de registro en el path SDK) · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico + test · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | doble conteo SDK+handler | un solo punto de registro en el path compartido; el handler deja de registrar | DISCOVERY de la tarea |
  | 🟢×🟡 | conteo de rutas no-query | el registro vive donde la query ya resolvió | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

## Cierre del plan

Al completar la última tarea, el server escribe `status: completed` — no se cierra a mano. Archivado vía skill `progreso` (Trigger 1 + D2) con su `.budget.json`.

```
/pipeline run docs/dev/plans/2026-12-13-backlog-codigo-workspace.md
```
