---
title: "Plan de ejecución: indexador de código (vantadb-code) y unificación JS"
kind: plan
status: completed
description:
  "40 tareas de las features vantadb-code y JS-01/02 en waves serializadas por zona exclusiva:
  corrección del indexador, paridad de bindings y empaquetado npm único."
---

# Plan de ejecución: indexador de código y unificación JS

> **Campaign ID:** 97782115-ee2f-4c09-9115-2cdf05a25005 **Inicio:** 2026-12-10 **Estado:** ⬜ NO
> INICIADO **Fuente:** lote del usuario (lista de IDs, 2026-12-10) +
> `docs/dev/research/find-299-code-indexing-analysis.md` +
> `docs/dev/research/js-01-unificacion-paquetes.md` **Regla del lote:** `todas se ejecutan` ·
> **Fuente del lote:** `usuario` (lista de IDs recibida en la sesión del 2026-12-10) **Autonomous:**
> true

> **Regla del lote (obligatoria — H-05):** las 40 tareas salen del lote que definió el usuario:
> todas se ejecutan. Cada fila es ✅ DO o declara su **prerrequisito** (2FA del owner, token, ADR
> firmada, análisis de arquitectura previo). El orquestador no tiene autoridad de descarte: un
> DEFER/SKIP solo existiría con `Pregunta:` + `Respuesta:` literales del usuario en la fila.
>
> **Regla de lectura obligatoria (owner 2026-12-10):** TODO sub-agente lee COMPLETO
> `.opencode/references/clean-code-clean-architecture.md` (como mínimo el **Apéndice V**) antes de
> su primer step de edición, y lo declara en `SKILLS_CARGADAS` del bloque `RESULTADO`. El
> orquestador rechaza un cierre que no lo cite (`⚠️ SIN-FORMATO`).
>
> **Cupos por recurso (pipeline-run §7.c):** `rust-compiler` ≤2 carriles · `workflow-file` ≤1 por
> path · `shared-file` (`Backlog.md`, `plans/**`) ≤1 escritor · `git-index` 1 committer por ventana
> · `feature-set` 1 combinación por wave (estas tareas usan features por defecto; nunca
> `--all-features`).
>
> **Presupuesto:** 40 tareas > `maxSubAgents = 40` (HARD STOP). Se ejecuta en **dos sesiones** de
> `/pipeline run` sobre el mismo plan: waves 0-12 y waves 13-23. El plan se reanuda por task file,
> sin repetir steps ✅.
>
> **Antes de arrancar:** archivar o marcar `superseded` el plan
> `2026-11-26-batch-parciales-y-nuevas.md` (sigue `active`; con dos planes activos
> `campaign_get_next_task` responde «Ambiguous active plan»).

## Resumen

| Resultado    | Count |
| ------------ | ----- |
| ✅ DO        | 32    |
| 🟡 DEFER     | 0     |
| ❌ SKIP      | 0     |
| 🔴 BLOQUEADO | 0     |

Status: ⬆️ uphill = 18 incógnitas abiertas · ⬇️ downhill = 32 tareas pendientes

> **plan-adjust [2026-12-11]:** los IDs `JS-01A`..`JS-01M` no son parseables por el campaign server
> (`TASK_ID_RE` exige terminar en dígitos), así que el claim los saltaba: se colapsan en la tarea
> única `JS-01` (sus pasos A-M viven en el task file) y la paridad se desglosa en las filas reales
> del Backlog `FIND-1091`..`FIND-1095`.
>
> - ⬆️ uphill antes: no se podía reclamar el carril JS · después: 2 incógnitas (CJS, tamaño).
> - ⬇️ downhill antes: 40 · después: 32.

## Tasks

| ID        | Wave | Ficheros / zona exclusiva                                                                                                                          | Prerequisito declarado                  | Contrato                                                                                         | Task file                     | Appetite | Esfuerzo | Prioridad | Cynefin | Estado         |
| --------- | ---- | -------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------- | ------------------------------------------------------------------------------------------------ | ----------------------------- | -------- | -------- | --------- | ------- | -------------- |
| FIND-1033 | 0    | `src/storage/engine/coordinators.rs` · `src/storage/engine/mod.rs` · `src/sdk/api/memory.rs`                                                       | —                                       | `cargo test -p vantadb --lib wal_accessor`                                                       | `docs/dev/tasks/FIND-1033.md` | 1d       | 🟢       | 🟢        | 🟨      | ✅ COMPLETED   |
| FIND-1034 | 0    | `src/sdk/builder.rs` · `src/audit.rs`                                                                                                              | —                                       | `cargo test -p vantadb --lib audit`                                                              | `docs/dev/tasks/FIND-1034.md` | 1d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| JS-01     | 0    | `vantadb-ts/` · `vantadb-node/` · `vantadb-wasm/` · `.github/workflows/release-npm*.yml` · `release-manifest.json` · `scripts/docs/` · `docs/api/` | ADR-0068 (accepted 2026-12-11)          | `npx tsc --noEmit` + `npm pack --dry-run` + `npx publint` + `npx @arethetypeswrong/cli --pack .` | `docs/dev/tasks/JS-01.md`     | 3d       | 🔴       | 🔴        | 🟦      | ✅ COMPLETED   |
| FIND-1091 | 1    | `vantadb-node/src/`                                                                                                                                | JS-01                                   | `cargo check -p vantadb_native`                                                                  | `docs/dev/tasks/FIND-1091.md` | 1d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1092 | 2    | `vantadb-ts/src/`                                                                                                                                  | FIND-1091                               | `npx tsc --noEmit`                                                                               | `docs/dev/tasks/FIND-1092.md` | 1d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1093 | 3    | `vantadb-ts/src/` · `vantadb-node/src/`                                                                                                            | FIND-1092                               | `npx tsc --noEmit`                                                                               | `docs/dev/tasks/FIND-1093.md` | 1d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1094 | 4    | `vantadb-node/src/`                                                                                                                                | FIND-1093                               | `cargo check -p vantadb_native`                                                                  | `docs/dev/tasks/FIND-1094.md` | 1d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1095 | 5    | `docs/api/BINDINGS_NAMESPACES.md` · `docs/api/BINDINGS_PARITY.md`                                                                                  | FIND-1091..1094                         | `node scripts/docs/check-links.mjs`                                                              | `docs/dev/tasks/FIND-1095.md` | 1d       | 🟢       | 🟢        | 🟦      | ✅ COMPLETED   |
| FIND-1088 | 1    | `vantadb-code/src/lib.rs` · `vantadb-mcp/src/code.rs`                                                                                              | —                                       | `cargo test -p vantadb-code` + test de frescura                                                  | `docs/dev/tasks/FIND-1088.md` | 3d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1073 | 2    | `src/server/` · `vantadb-code/src/watch.rs`                                                                                                        | FIND-1088                               | `cargo test -p vantadb-server --test server`                                                     | `docs/dev/tasks/FIND-1073.md` | 3d       | 🟡       | 🟢        | 🟨      | ✅ COMPLETED   |
| FIND-1075 | 3    | `src/sdk/api/graph.rs` · `docs/dev/research/`                                                                                                      | vet del owner sobre extender `add_edge` | diseño escrito + `cargo test -p vantadb --lib graph`                                             | `docs/dev/tasks/FIND-1075.md` | 3d       | 🔴       | 🟡        | 🟧      | ✅ COMPLETED   |
| FIND-1076 | 4    | `vantadb-code/src/chunker.rs` · `vantadb-code/src/lib.rs`                                                                                          | FIND-1075                               | `cargo test -p vantadb-code` con tests de call-site                                              | `docs/dev/tasks/FIND-1076.md` | 3d       | 🔴       | 🟡        | 🟧      | ✅ COMPLETED   |
| FIND-1077 | 5    | `vantadb-code/src/lib.rs`                                                                                                                          | FIND-1076                               | `cargo test -p vantadb-code` con `tested_by`                                                     | `docs/dev/tasks/FIND-1077.md` | 3d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1072 | 6    | `vantadb-mcp/src/code.rs`                                                                                                                          | FIND-1077                               | `cargo test -p vantadb-mcp --test code_index_tests`                                              | `docs/dev/tasks/FIND-1072.md` | 3d       | 🔴       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1090 | 7    | `vantadb-code/` · `Cargo.toml`                                                                                                                     | FIND-1076                               | `cargo test -p vantadb-code` con import SCIP                                                     | `docs/dev/tasks/FIND-1090.md` | 3d       | 🔴       | 🟡        | 🟧      | ✅ COMPLETED   |
| FIND-1068 | 8    | `vantadb-code/src/chunker.rs` · `Cargo.toml`                                                                                                       | —                                       | `cargo test -p vantadb-code` con gramática nueva                                                 | `docs/dev/tasks/FIND-1068.md` | 3d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1069 | 9    | `vantadb-code/src/`                                                                                                                                | FIND-1068                               | `cargo test -p vantadb-code` con nodo de ruta                                                    | `docs/dev/tasks/FIND-1069.md` | 3d       | 🔴       | 🟢        | 🟧      | ✅ COMPLETED   |
| FIND-1070 | 10   | `vantadb-code/src/`                                                                                                                                | FIND-1069                               | `cargo test -p vantadb-code` con puente documentado                                              | `docs/dev/tasks/FIND-1070.md` | 3d       | 🔴       | 🟢        | 🟧      | ✅ COMPLETED   |
| FIND-1071 | 11   | `vantadb-mcp/src/code.rs`                                                                                                                          | FIND-1068                               | `cargo test -p vantadb-mcp --test code_index_tests`                                              | `docs/dev/tasks/FIND-1071.md` | 3d       | 🟡       | 🟢        | 🟨      | ✅ COMPLETED   |
| FIND-1074 | 12   | `vantadb-code/src/repo_map.rs`                                                                                                                     | FIND-1080 (dato de coste)               | `cargo test -p vantadb-code` con budget dinámico                                                 | `docs/dev/tasks/FIND-1074.md` | 1d       | 🟡       | 🟢        | 🟨      | ✅ COMPLETED   |
| FIND-1079 | 13   | `vantadb-code/src/lib.rs`                                                                                                                          | FIND-1028                               | `cargo test -p vantadb-code` con re-resolución                                                   | `docs/dev/tasks/FIND-1079.md` | 1d       | 🟡       | 🟢        | 🟨      | ✅ COMPLETED   |
| FIND-1082 | 14   | `vantadb-mcp/src/code_index.rs` · `src/server/handlers.rs`                                                                                         | FIND-1032                               | `cargo test -p vantadb-mcp` + test HTTP                                                          | `docs/dev/tasks/FIND-1082.md` | 1d       | 🟡       | 🟢        | 🟦      | ✅ COMPLETED   |
| FIND-1078 | 15   | `vantadb-code/src/repo_map.rs`                                                                                                                     | FIND-1074                               | `cargo test -p vantadb-code`                                                                     | `docs/dev/tasks/FIND-1078.md` | 1d       | 🟡       | 🟢        | 🟨      | ✅ COMPLETED |
| FIND-1085 | 16   | `vantadb-mcp/src/scenes.rs`                                                                                                                        | FIND-1078                               | `cargo test -p vantadb-mcp` con scene                                                            | `docs/dev/tasks/FIND-1085.md` | 3d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1086 | 17   | `vanta-memory/src/core/context_engine/`                                                                                                            | FIND-1085                               | `cargo test -p vanta-memory` con provider                                                        | `docs/dev/tasks/FIND-1086.md` | 3d       | 🔴       | 🟡        | 🟧      | ✅ COMPLETED   |
| FIND-1087 | 18   | `src/sdk/api/graph.rs` · `vanta-memory/src/core/conversation/`                                                                                     | FIND-1086                               | test de enlace bidireccional                                                                     | `docs/dev/tasks/FIND-1087.md` | 3d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1080 | 19   | `benches/` (nuevo bench del indexador)                                                                                                             | R8 · R3 · R4                            | `cargo bench` con número publicado                                                               | `docs/dev/tasks/FIND-1080.md` | 3d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| FIND-1083 | 20   | `vantadb-python/Cargo.toml` · `vantadb-node/Cargo.toml`                                                                                            | FIND-1032                               | `cargo check -p vantadb-python`                                                                  | `docs/dev/tasks/FIND-1083.md` | 3d       | 🔴       | 🟡        | 🟧      | ✅ COMPLETED   |
| FIND-1084 | 21   | `skills/vantadb-mcp/assets/hooks/tests/`                                                                                                           | FIND-1073                               | `pwsh test-hooks.ps1` verde con el hook git                                                      | `docs/dev/tasks/FIND-1084.md` | 1d       | 🟢       | 🟢        | 🟦      | ✅ COMPLETED   |
| FIND-1032 | 22   | `vantadb-python/src/` · `vantadb-node/src/`                                                                                                        | FIND-1083                               | `cargo test` de ambos bindings                                                                   | `docs/dev/tasks/FIND-1032.md` | 3d       | 🟡       | 🟠        | 🟨      | ✅ COMPLETED   |
| FIND-1067 | 23   | `docs/dev/research/` (análisis) · `src/skills/` (solo lectura)                                                                                     | decisión del owner                      | análisis escrito + decisión (sin cambiar firma)                                                  | `docs/dev/tasks/FIND-1067.md` | 1d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED   |
| JS-02     | 13   | `vantadb-ts/src/` (diseño) · `docs/dev/research/`                                                                                                  | JS-01D                                  | diseño escrito + ADR propuesta                                                                   | `docs/dev/tasks/JS-02.md`     | 3d       | 🔴       | 🟡        | 🟧      | ✅ COMPLETED   |

### Task 1: FIND-1033 - accessor público del conteo de frames WAL

- **Verificación real:** `total_records_written` es `pub(crate)` en el WalCoordinator
  (`coordinators.rs:486`) y `wal_coordinator()` también (`mod.rs:593`): benches y tests externos no
  lo alcanzan.
- **Medición:** `rg -n 'pub fn.*total_records_written' src` → 0
- **Gate Justificación:** Es superficie pública nueva (un método `pub` en `Embedded`): Gate D por
  símbolo público nuevo, con diseño aditivo y sin breaking.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. exponer internals del WAL · 2. que el número expuesto no sea el que necesita
  el bench · 3. romper el golden de API
- **Pre-mortem:** El accessor queda acoplado a un contador interno que cambia de semántica; o el
  golden de API pública se rompe y hay que regenerarlo en la misma tarea.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** rust-write-tests, test-driven-development, vantadb,
  api-and-interface-design, code-simplification
- **MCP:** codegraph_codegraph_explore · codebase-memory-mcp_detect_changes · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. exponer internals del WAL | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                                   | Respuesta (mitigación)                     | Trigger / Due |
  | ------------ | ---------------------------------------- | ------------------------------------------ | ------------- |
  | 🟡×🔴        | el accessor no refleja los frames reales | test que compara contra un append conocido | test rojo     |
  | 🟡×🟡        | golden de API desactualizado             | regenerar con nightly (comando del owner)  | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** El bench y el e2e usan proxies mientras esto falte (`FIND-1080`, task file de
  `FIND-299`).

### Task 2: FIND-1034 - loggers de audit concurrentes sobre el mismo fichero

- **Verificación real:** Cada `Embedded::from_engine` inicializa su propio `AuditLogger` sobre el
  mismo `audit.jsonl`; dos wrappers concurrentes interleavean la cadena Merkle (detectado al cerrar
  T7 del proof-of-write).
- **Medición:** `rg -n 'fn from_engine' src/sdk/builder.rs` → existe; test de T7 con un solo wrapper
  → 1 logger
- **Gate Justificación:** La corrupción de la cadena de auditoría es un defecto de corrección en un
  camino de seguridad: alta severidad, fix acotado.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. introducir un lock global que ahogue escrituras · 2. cambiar la semántica de
  estado de fallo · 3. deadlock logger↔engine
- **Pre-mortem:** Compartir el logger añade contención en el hot path; o el estado `Unavailable`
  compartido hace que un wrapper roto tumbe al sano.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** rust-write-tests, test-driven-development,
  doubt-driven-development, security-and-hardening, vantadb
- **MCP:** codegraph_codegraph_explore · codebase-memory-mcp_detect_changes · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. introducir un lock global que ahogue escrituras | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                               | Respuesta (mitigación)                               | Trigger / Due |
  | ------------ | ------------------------------------ | ---------------------------------------------------- | ------------- |
  | 🟡×🔴        | contención por un lock único         | medir con bench de escritura antes/después (Regla 9) | bench         |
  | 🟢×🔴        | el estado de fallo pasa a ser global | test de dos wrappers con un sink roto                | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Preexistente, no de T7. Dominio storage/engine: el task puede requerir review
  adversarial (P2-01).

### Task 3: FIND-1088 - frescura automática al consultar (capa 1)

- **Verificación real:** `code_status` reporta `chunker_version` pero no si el disco cambió desde el
  índice; `mtime` no se guarda (`rg mtime vantadb-code/src` → 0).
- **Medición:** `rg -n 'mtime\|modified' vantadb-code/src` → 0
- **Gate Justificación:** Cambio acotado en el crate propio con contrato claro y sin superficie
  pública nueva (metadata interna + campo de respuesta existente).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. `stat` por consulta demasiado caro en repos grandes · 2. falsos stale por
  mtime de git · 3. romper el skip por hash
- **Pre-mortem:** El stat rápido resulta lento con miles de archivos; o un checkout de git cambia
  mtimes masivamente y marca stale siempre.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** rust-write-tests, test-driven-development, vantadb,
  code-simplification
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. `stat` por consulta demasiado caro en repos grandes | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                                      | Respuesta (mitigación)                         | Trigger / Due |
  | ------------ | ------------------------------------------- | ---------------------------------------------- | ------------- |
  | 🟡×🟡        | mtime cambia sin cambiar contenido          | comparar size+mtime y avisar, nunca borrar     | test          |
  | 🟡×🔴        | el aviso stale ensucia todas las respuestas | avisar solo en code_status y no en cada search | diseño        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** La capa 2 (watcher real) es `FIND-1073` y depende de esta.

### Task 4: FIND-1073 - watcher en vivo (capa 2)

- **Verificación real:** No hay watcher de código: `notify` solo se usa en el hot-reload de config;
  el índice depende de `code_watch` on-demand + hook.
- **Medición:** `rg -n 'notify' vantadb-code src/server` → 0
- **Gate Justificación:** Feature nueva con código conocido (notify ya es dep del repo) y contrato
  claro; no toca el server MCP stdio.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. eventos de FS no fiables por editor/red · 2. bloquear el event loop · 3.
  bucles de re-index por el propio audit
- **Pre-mortem:** El watcher dispara en cada guardado parcial y reindexa sin parar; o en un network
  drive no llega ningún evento y el índice queda viejo sin aviso.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** rust-write-tests, test-driven-development, vantadb,
  performance-optimization, code-simplification
- **MCP:** codegraph_codegraph_explore · context7 (notify), webfetch (docs notify) ·
  campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. eventos de FS no fiables por editor/red | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                         | Respuesta (mitigación)                                    | Trigger / Due |
  | ------------ | ------------------------------ | --------------------------------------------------------- | ------------- |
  | 🟠×🟡        | eventos poco fiables           | debounce + reconciliación por hash (3 capas de CodeGraph) | diseño        |
  | 🟡×🔴        | se mete en el server MCP stdio | solo server HTTP o CLI dedicado                           | review        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Los docs de `notify` documentan que eventos varían por editor y que en NFS no hay
  eventos: la reconciliación por hash es obligatoria.

### Task 5: FIND-1075 - procedencia completa por arista

- **Verificación real:** `add_edge` recibe label/peso/fecha, no un objeto de procedencia; las
  `references` llevan peso 0,5 sin estrategia ni candidatos.
- **Medición:** `rg -n 'strategy' vantadb-code/src` → 0 ·
  `add_edge(src, dst, label, Some(1.0), None)` en el indexador
- **Gate Justificación:** Es cambio de contrato público (firma de `add_edge` o memoria de
  evidencia): Gate D por contrato ambiguo. Primero análisis de arquitectura, luego implementación.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. romper los ~30 call sites de add_edge · 2. inflar el grafo con records de
  evidencia · 3. golden de API
- **Pre-mortem:** Extender `add_edge` rompe todos los llamadores; o la evidencia se guarda como
  records y duplica el grafo.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 3 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** codebase-design, domain-modeling, api-and-interface-design,
  doubt-driven-development
- **MCP:** codegraph_codegraph_explore · codebase-memory-mcp_get_architecture ·
  campaign_discover_skills_v2

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. romper los ~30 call sites de add_edge | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                          | Respuesta (mitigación)                                       | Trigger / Due |
  | ------------ | ------------------------------- | ------------------------------------------------------------ | ------------- |
  | 🟠×🔴        | breaking en la API de grafo     | método aditivo nuevo, no cambiar la firma vieja              | ADR/Gate D    |
  | 🟡×🟡        | la evidencia no cabe en un edge | elegir entre peso codificado y memoria asociada con el owner | decisión      |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Su resultado de diseño alimenta `FIND-1076` y `FIND-1090`.

### Task 6: FIND-1076 - calls reales desde el árbol

- **Verificación real:** Las aristas sym→sym nacen de menciones textuales (`is_symbol_referenced`),
  no de `call_expression`; el falso positivo de comentario/string es posible.
- **Medición:** `rg -n 'call_expression' vantadb-code/src` → 0 · `REFERENCE_CONFIDENCE = 0.5`
- **Gate Justificación:** Lógica nueva en el chunker (nodos de llamada) con tests por caso:
  feature-add acotada a un crate propio.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. resolución de nombres ambigua · 2. métodos `self.foo` sin tipo · 3.
  no-determinismo del mapa
- **Pre-mortem:** El nombre resuelve a varias definiciones y se inventa una arista; o el orden del
  HashMap hace variar el resultado entre corridas.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 4 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** test-driven-development, rust-write-tests, vantadb,
  domain-modeling, code-simplification
- **MCP:** codegraph_codegraph_explore · context7/webfetch (tree-sitter rust/python/ts docs) ·
  campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. resolución de nombres ambigua | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                       | Respuesta (mitigación)                                         | Trigger / Due        |
  | ------------ | ---------------------------- | -------------------------------------------------------------- | -------------------- |
  | 🟠×🟡        | resolución ambigua inventada | sin candidato único → sin arista (o evidencia), nunca adivinar | test                 |
  | 🟡×🟡        | no determinista              | ordenar candidatos; claves estables                            | test de determinismo |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** El árbol ya distingue un sitio de llamada de un comentario por construcción; la
  dificultad es resolver el callee.

### Task 7: FIND-1077 - aristas tested_by

- **Verificación real:** `rg -n 'tested_by' vantadb-code/src` → 0; los tests se indexan como
  cualquier símbolo sin relación con el código que prueban.
- **Medición:** `rg -n 'tested_by' vantadb-code/src` → 0
- **Gate Justificación:** Feature-add pequeña sobre las aristas de R10/1076, con contrato mecánico.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. detectar tests por atributo/nombre mal · 2. aristas infladas · 3. depender
  de convenciones de framework
- **Pre-mortem:** Se marcan funciones que solo se llaman desde tests como código probado; o no se
  detecta `#[cfg(test)] mod tests`.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** test-driven-development, rust-write-tests, vantadb,
  code-simplification
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. detectar tests por atributo/nombre mal | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                | Respuesta (mitigación)                                    | Trigger / Due |
  | ------------ | --------------------- | --------------------------------------------------------- | ------------- |
  | 🟡×🟡        | falsos tested_by      | solo desde `#[test]`/`fn test_*` hacia el callee resuelto | test          |
  | 🟢×🟡        | rendimiento del cruce | reutilizar el índice de nombres de R4                     | bench         |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Habilita `FIND-1072`.

### Task 8: FIND-1072 - selección de tests por diff (affected/tests_for)

- **Verificación real:** `rg -n 'tests_for\|affected' vantadb-mcp/src/code*.rs` → 0; no hay tool que
  dado un diff devuelva tests.
- **Medición:** `rg -n 'tests_for\|affected' vantadb-mcp/src/code*.rs` → 0
- **Gate Justificación:** Superficie MCP nueva (tool) → Gate D por símbolo público nuevo; con
  `tested_by` y `imports` el algoritmo es corto.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. fail-closed hacia menos tests · 2. grafo incompleto → falsa seguridad · 3.
  nombre de tool
- **Pre-mortem:** La tool devuelve una lista corta «segura» por cobertura incompleta; debería fallar
  abierto hacia la suite amplia.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** test-driven-development, rust-write-tests, vantadb-mcp,
  api-and-interface-design
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. fail-closed hacia menos tests | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                    | Respuesta (mitigación)                          | Trigger / Due |
  | ------------ | ------------------------- | ----------------------------------------------- | ------------- |
  | 🟠×🔴        | excluir tests relevantes  | completeness explícita; fallback a suite amplia | diseño        |
  | 🟡×🟡        | contrato ambiguo del diff | definir input (lista de paths) en la Spec       | Gate D        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** CodeGraph (`affected`) y Graphify (`tests_for`) son la referencia.

### Task 9: FIND-1090 - importación SCIP opcional

- **Verificación real:** `rg -n 'scip' Cargo.toml vantadb-code/Cargo.toml` → 0; no hay camino para
  resolución exacta del compilador.
- **Medición:** `rg -n 'scip' Cargo.toml vantadb-code/Cargo.toml` → 0
- **Gate Justificación:** Feature nueva con investigación externa (formato protobuf, indexers por
  lenguaje): su primer step es research de arquitectura con stop condition.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. el output SCIP es enorme · 2. indexer pesado (rust-analyzer minutos/GBs)
  · 3. mapear símbolos externos a claves propias
- **Pre-mortem:** El import de Rust no compila en Windows sin el indexer; o los ids de SCIP no
  mapean a nuestras claves.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 3 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** source-driven-development, codebase-design,
  domain-modeling, rust-write-tests
- **MCP:** metasearch/webfetch (SCIP docs, rust-analyzer), codegraph_codegraph_explore ·
  campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. el output SCIP es enorme | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                      | Respuesta (mitigación)                                 | Trigger / Due  |
  | ------------ | --------------------------- | ------------------------------------------------------ | -------------- |
  | 🟠×🟡        | indexer no disponible en CI | paso offline opcional, nunca en el camino de escritura | diseño         |
  | 🟡×🟡        | mapeo de símbolos           | spike con un index.scip pequeño antes de generalizar   | stop condition |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Indexers verificados 2026-12-08: rust-analyzer, scip-python, scip-typescript, etc.

### Task 10: FIND-1068 - más lenguajes con tree-sitter

- **Verificación real:** `rg -n 'LANGUAGE' vantadb-code/src/chunker.rs` → 4 lenguajes (Rust, Python,
  TS, TSX); CodeGraph soporta 20+.
- **Medición:** `rg -n 'LANGUAGE' vantadb-code/src/chunker.rs` → 4
- **Gate Justificación:** Aditivo y aislado: una gramática nueva por vez con su test; no cambia las
  existentes.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. peso de build por gramática C · 2. queries incorrectas · 3. lenguajes sin
  gramática oficial
- **Pre-mortem:** La gramática nueva no compila en Windows o añade minutos al build; o el test de
  strings/comentarios falla porque las queries son pobres.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** test-driven-development, rust-write-tests, vantadb,
  source-driven-development
- **MCP:** metasearch.search_code (crates.io/tree-sitter grammars) · codegraph_codegraph_explore ·
  campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. peso de build por gramática C | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo              | Respuesta (mitigación)                                  | Trigger / Due |
  | ------------ | ------------------- | ------------------------------------------------------- | ------------- |
  | 🟡×🟡        | build más lento     | medir tiempo de compilación por gramática antes/después | medición      |
  | 🟢×🟡        | queries incompletas | test discriminante string/comentario por lenguaje       | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Decidir la lista por uso real (filas de Backlog) antes de añadir; Go, Java o C son
  candidatos.

### Task 11: FIND-1069 - nodos de ruta por framework

- **Verificación real:** `rg -n -i 'route' vantadb-code/src` → 0 nodos de ruta; CodeGraph detecta
  Django, Express, Axum, etc.
- **Medición:** `rg -n -i 'route' vantadb-code/src` → 0
- **Gate Justificación:** Feature grande y abierta (muchos frameworks): DO solo con contrato acotado
  a los frameworks que el repo usa de verdad (Axum, Express, Django).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. alcance infinito · 2. rutas no resolubles · 3. ruido de nodos
- **Pre-mortem:** Se intenta cubrir 20 frameworks y ninguno bien; se acota a Axum + Express + Django
  con test por framework.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 4 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** test-driven-development, rust-write-tests, vantadb,
  domain-modeling
- **MCP:** codegraph_codegraph_explore · context7 (frameworks), campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. alcance infinito | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo              | Respuesta (mitigación)                            | Trigger / Due |
  | ------------ | ------------------- | ------------------------------------------------- | ------------- |
  | 🟠×🟡        | alcance inabarcable | acotar a los frameworks del repo en la Spec       | Gate D        |
  | 🟡×🟡        | handler no resuelto | sin resolución determinista → sin arista supuesta | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Se apoya en las aristas imports de R10.

### Task 12: FIND-1070 - puentes entre lenguajes

- **Verificación real:** El grafo no cruza lenguajes: solo `imports` por archivo y `references` por
  nombre dentro del namespace.
- **Medición:** No hay resolución cross-language (`rg -n 'swift\|objc\|expo' vantadb-code/src` → 0)
- **Gate Justificación:** Altamente específico de plataforma (Swift↔ObjC, RN, Expo, Tauri): DO solo
  con un caso concreto y verificable; el resto queda documentado.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. heurísticas sin evidencia · 2. plataformas no testeables en Windows · 3.
  alcance
- **Pre-mortem:** No se puede probar un puente ObjC en esta máquina; se implementa a ciegas y rompe.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 3 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** domain-modeling, rust-write-tests, test-driven-development,
  vantadb
- **MCP:** codegraph_codegraph_explore · metasearch (bridges de CodeGraph) · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. heurísticas sin evidencia | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                | Respuesta (mitigación)                 | Trigger / Due |
  | ------------ | --------------------- | -------------------------------------- | ------------- |
  | 🟠×🟡        | sin entorno de prueba | empezar por Tauri (Rust+TS, testeable) | alcance       |
  | 🟡×🟡        | falsos puentes        | procedencia y confianza por arista     | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** CodeGraph documenta los puentes que resuelve; se puede empezar por el caso Tauri.

### Task 13: FIND-1071 - tools implementations y cycles

- **Verificación real:** `rg -n 'implementations\|cycles' vantadb-mcp/src/code*.rs` → 0; CodeGraph
  las tiene.
- **Medición:** `rg -n 'implementations\|cycles' vantadb-mcp/src/code*.rs` → 0
- **Gate Justificación:** Superficie MCP nueva (2 tools) → Gate D; `cycles` es casi gratis con las
  aristas imports de R10, `implementations` necesita aristas de herencia.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. inflar la superficie de tools · 2. implementaciones incompletas sin aristas
  de tipo
- **Pre-mortem:** `implementations` devuelve vacío siempre porque no hay aristas `implements`; se
  declara o se añade en la misma tarea.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** test-driven-development, rust-write-tests, vantadb-mcp,
  api-and-interface-design
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. inflar la superficie de tools | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                      | Respuesta (mitigación)                             | Trigger / Due |
  | ------------ | --------------------------- | -------------------------------------------------- | ------------- |
  | 🟡×🟡        | tool que no puede responder | verificar antes que existan las aristas necesarias | discovery     |
  | 🟢×🟡        | más superficie que mantener | 2 tools acotadas, no un catálogo                   | diseño        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Profile full; actualizar conteos de tools si se listan.

### Task 14: FIND-1074 - repo-map con presupuesto dinámico

- **Verificación real:** `REPO_MAP_MAX_TOKENS = 1000` es la constante; Aider ajusta el mapa según el
  chat.
- **Medición:** `rg -n 'REPO_MAP_MAX_TOKENS: usize' vantadb-code/src/repo_map.rs` → 1000 (sin
  cambio; `budget_for` es aditivo)
- **Gate Justificación:** Cambio pequeño y local con contrato medible (el documento sigue bajo
  budget).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. crecer sin control · 2. cambiar el output determinista del test
- **Pre-mortem:** El budget dinámico hace variable la salida y rompe el determinismo del test; se
  fija con un parámetro explícito.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** rust-write-tests, vantadb, performance-optimization,
  code-simplification
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. crecer sin control | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                  | Respuesta (mitigación)                  | Trigger / Due |
  | ------------ | ----------------------- | --------------------------------------- | ------------- |
  | 🟢×🟡        | salida no determinista  | budget como parámetro, default fijo     | test          |
  | 🟡×🟡        | más tokens sin ganancia | medir con recall del mapa antes/después | medición      |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Depende del bench de `FIND-1080` para justificar el número.

### Task 15: FIND-1079 - re-resolución de imports en archivos sin cambios

- **Verificación real:** El skip por hash evita re-procesar un archivo, así que una arista no
  resuelta sigue sin resolver hasta que cambie el contenido o la versión de chunker.
- **Medición:** Documentado en `index_imports`; test de imports solo sobre archivos cambiados
- **Gate Justificación:** Límite declarado, no silencioso: el fix es acotado si se resuelve por
  targets nuevos.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. re-escanear todo anula el incremental · 2. índice viejo que parece fresco
- **Pre-mortem:** Para resolverlo se re-indexa todo y se pierde la idempotencia; o se marca fresco
  sin haberlo hecho.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** rust-write-tests, vantadb, code-simplification
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. re-escanear todo anula el incremental | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                 | Respuesta (mitigación)                                     | Trigger / Due |
  | ------------ | ---------------------- | ---------------------------------------------------------- | ------------- |
  | 🟡×🟡        | perder incrementalidad | re-resolver solo el archivo cuando aparece un target nuevo | diseño        |
  | 🟢×🟡        | arista doble           | borrar antes de añadir (R3)                                | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Su alternativa es documentar el límite y cerrar; decidir en discovery.

### Task 16: FIND-1082 - unificar validación de path MCP/HTTP

- **Verificación real:** Los dos handlers validan lo mismo por separado (R11 lo dejó declarado como
  deuda).
- **Medición:** `rg -n 'ParentDir' vantadb-mcp/src/code_index.rs src/server/handlers.rs` → 2 sitios
- **Gate Justificación:** Refactor pequeño con test que fija el contrato común; no cambia
  comportamiento.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. divergir la validación al unificar · 2. cambiar el código de error de la API
- **Pre-mortem:** El helper común cambia el mensaje de error y rompe un test de contrato HTTP.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** test-driven-development, rust-write-tests, vantadb-mcp,
  code-simplification
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. divergir la validación al unificar | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                                        | Respuesta (mitigación)                    | Trigger / Due |
  | ------------ | --------------------------------------------- | ----------------------------------------- | ------------- |
  | 🟢×🟡        | mensaje de error distinto                     | test por superficie antes de unificar     | test          |
  | 🟢×🟡        | registrar en is_body_namespace_route sin auth | dejarlo fuera hasta decidir multi-tenancy | nota          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** La ruta HTTP no está en `is_body_namespace_route`: credenciales namespace-scoped usan
  el chequeo global (fail-closed).

### Task 17: FIND-1078 - repo-map como scene

- **Verificación real:** El documento se escribe como record `repo-map:summary` en
  `{namespace}/repo-map`, no como scene (razón de layering documentada en `repo_map.rs`).
- **Medición:** `rg -n 'repo-map' vantadb-mcp/src/scenes.rs` → 0
- **Gate Justificación:** Decisión de layering ya tomada: la proyección va en el MCP, que depende de
  ambos. Cambio pequeño en el consumidor.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. invertir el layering desde el indexador · 2. duplicar el documento
- **Pre-mortem:** Se implementa la scene dentro de `vantadb-code` y se invierte la dependencia; o se
  mantienen record y scene divergentes.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** rust-write-tests, vantadb, domain-modeling
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. invertir el layering desde el indexador | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                | Respuesta (mitigación)                               | Trigger / Due |
  | ------------ | --------------------- | ---------------------------------------------------- | ------------- |
  | 🟠×🟡        | invertir dependencias | la proyección solo en `vantadb-mcp`                  | review        |
  | 🟡×🟡        | dos fuentes del mapa  | scene generada desde el record, nunca escrita a mano | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Se confunde fácil con `FIND-1085` (su consecuencia en context assembly).

### Task 18: FIND-1085 - proyectar el repo-map a scene

- **Verificación real:** No hay scene `repo-map`: el agente solo lo lee con `memory_get`.
- **Medición:** `rg -n 'repo-map' vantadb-mcp/src/scenes.rs` → 0
- **Gate Justificación:** Feature acotada en el consumidor con contrato claro (existe la scene y el
  agente la recibe).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. scene enorme en contexto · 2. contenido desactualizado respecto al índice
- **Pre-mortem:** La scene inyecta 1k tokens siempre y encarece cada turno; o queda vieja porque no
  se regenera al re-indexar.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** rust-write-tests, vantadb, domain-modeling,
  code-simplification
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. scene enorme en contexto | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                   | Respuesta (mitigación)                             | Trigger / Due |
  | ------------ | ------------------------ | -------------------------------------------------- | ------------- |
  | 🟡×🟡        | contexto permanente caro | budget 1k y regeneración en cada index             | diseño        |
  | 🟢×🟡        | scene sin frescura       | marcar generación o versión de chunker en la scene | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:**

### Task 19: FIND-1086 - provider de contexto sobre el namespace de código

- **Verificación real:** El recall del agente no consulta el índice de código
  (`rg repo-map|code: vanta-memory/src/core/context_engine` → 0).
- **Medición:** `rg -n 'repo-map\|code_index\|code:' vanta-memory/src/core/context_engine` → 0
- **Gate Justificación:** Lógica nueva en el pipeline L0→L3: Gate D de diseño de contexto (qué
  entra, cuánto cuesta, cómo se marca).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. inflar el contexto por turno · 2. mezclar recuperación de código con memoria
  conversacional · 3. latencia
- **Pre-mortem:** Cada recall busca en el código y duplica tokens; o el resultado de código desplaza
  a la memoria relevante en el ranking.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 4 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** codebase-design, domain-modeling, api-and-interface-design,
  doubt-driven-development
- **MCP:** codegraph_codegraph_explore · codebase-memory-mcp_get_architecture · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. inflar el contexto por turno | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                      | Respuesta (mitigación)                     | Trigger / Due |
  | ------------ | --------------------------- | ------------------------------------------ | ------------- |
  | 🟠×🟡        | coste por turno             | opt-in por flag + budget medido            | bench         |
  | 🟡×🟡        | dos recuperaciones compiten | fusión RRF con pesos y explicación por hit | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Es la tarea B de la integración memoria↔código; la de mayor valor de producto.

### Task 20: FIND-1087 - enlace memoria ↔ símbolo de código

- **Verificación real:** No hay arista `about` ni enlace inverso: el único linaje es símbolo→archivo
  (`LABEL_DERIVED_FROM`).
- **Medición:** `rg -n '"about"' src/ vanta-memory/src/` → 0
- **Gate Justificación:** Añade un label de arista y escritura en captura: Gate D por contrato de
  datos nuevo.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. aristas huérfanas al borrar memoria o código · 2. enlace por nombre ambiguo
- **Pre-mortem:** El recuerdo se enlaza al símbolo equivocado por homónimos, o queda colgando cuando
  se reindexa el archivo.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** domain-modeling, codebase-design, rust-write-tests,
  api-and-interface-design
- **MCP:** codegraph_codegraph_explore · codebase-memory-mcp_detect_changes · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. aristas huérfanas al borrar memoria o código | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                | Respuesta (mitigación)                              | Trigger / Due |
  | ------------ | --------------------- | --------------------------------------------------- | ------------- |
  | 🟠×🟡        | enlace ambiguo        | solo con candidato único; si no, guardar candidatos | test          |
  | 🟡×🟡        | huérfanas tras rename | el barrido de R5 las limpia                         | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Es la tarea C de la integración.

### Task 21: FIND-1080 - benchmark del indexador

- **Verificación real:** La campaña midió 294 archivos / 8.797 símbolos / 1.042 imports → 434 s en
  la primera pasada debug; no hay bench release ni línea base publicada.
- **Medición:** `cargo test -p vantadb-code --test self_index -- --nocapture` → `elapsed_ms`;
  re-index `skipped=294` en 242 ms
- **Gate Justificación:** Es medición pura necesaria para Regla 9: sin número no se puede afirmar
  mejora del primer pase.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. bench inestable por disco/CPU · 2. medir debug y no release
- **Pre-mortem:** El bench tarda 7 minutos en debug y varía por máquina; se corre en release y se
  publica entorno como los demás.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** performance-optimization,
  observability-and-instrumentation, vantadb
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. bench inestable por disco/CPU | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                    | Respuesta (mitigación)                         | Trigger / Due |
  | ------------ | ------------------------- | ---------------------------------------------- | ------------- |
  | 🟡×🟡        | resultado no reproducible | documentar entorno, comando y fecha (Regla 11) | cierre        |
  | 🟢×🟢        | optimizar sin datos       | primero medir, después decidir                 | orden         |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** El 434 s está dominado por la heurística de references (ya reemplazada por R4):
  re-medir con el código actual.

### Task 22: FIND-1083 - indexación local desde Python/Node

- **Verificación real:** `rg -n 'vantadb-code' vantadb-python/Cargo.toml vantadb-node/Cargo.toml` →
  0: solo MCP y server pueden indexar.
- **Medición:** `rg -n 'vantadb-code' vantadb-python/Cargo.toml vantadb-node/Cargo.toml` → 0
- **Gate Justificación:** Añade dependencias y superficie a dos bindings: Gate D por símbolo público
  nuevo en PyO3 y napi.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. meter `vantadb-mcp` (axum/tokio) en el wheel · 2. FFI boundary de errores
  · 3. peso del paquete
- **Pre-mortem:** Se enlaza el MCP entero y el wheel crece; o el error de `IndexError` cruza mal la
  frontera FFI.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** test-driven-development, rust-write-tests,
  security-and-hardening, api-and-interface-design
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. meter `vantadb-mcp` (axum/tokio) en el wheel | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo             | Respuesta (mitigación)                                   | Trigger / Due |
  | ------------ | ------------------ | -------------------------------------------------------- | ------------- |
  | 🟠×🟡        | dependencia pesada | depender solo de `vantadb-code`, nunca de `vantadb-mcp`  | review        |
  | 🟡×🟡        | panic en FFI       | mapear `IndexError` a excepción tipada; test de frontera | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Node es crate standalone: su check es aparte.

### Task 23: FIND-1084 - cablear el test del hook git al runner pwsh

- **Verificación real:** `test-git-hook.sh` existe y corre 6/6 vía sh; no hay equivalente `.ps1` en
  el runner de hooks.
- **Medición:** `Get-ChildItem skills/vantadb-mcp/assets/hooks/tests -Filter '*git-hook*'` → solo
  `.sh`
- **Gate Justificación:** Test-only, mecánico y de bajo riesgo.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. duplicar la lógica del hook en dos lenguajes · 2. tests divergentes
- **Pre-mortem:** El `.ps1` y el `.sh` prueban cosas distintas y uno pasa mientras el otro no.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** rust-write-tests (concepto aplicado a shell),
  test-driven-development
- **MCP:** campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. duplicar la lógica del hook en dos lenguajes | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                      | Respuesta (mitigación)                     | Trigger / Due |
  | ------------ | --------------------------- | ------------------------------------------ | ------------- |
  | 🟢×🟢        | divergencia de tests        | portar el mismo caso una a una             | test          |
  | 🟢×🟢        | sh no disponible en Windows | el `.ps1` es el gate, el `.sh` informativo | nota          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:**

### Task 24: FIND-1032 - cierre de la fila parcial de superficie

- **Verificación real:** Crate creado (`bb47e4a6c`) y ruta HTTP (`67a253a81`) hechos; la indexación
  desde Py/Node quedaba en `FIND-1083`.
- **Medición:** `rg -n 'code_index' vantadb-python/src/lib.rs vantadb-node/src/lib.rs` → 0 hoy
- **Gate Justificación:** Cierre de una fila parcial ya justificada; no reabre el perímetro.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. cerrar antes de la paridad de bindings · 2. doc desactualizada
- **Pre-mortem:** Se cierra la fila y luego aparece que los bindings no exponen las operaciones que
  dice.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** rust-write-tests, vantadb, code-simplification
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. cerrar antes de la paridad de bindings | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo           | Respuesta (mitigación)                               | Trigger / Due |
  | ------------ | ---------------- | ---------------------------------------------------- | ------------- |
  | 🟡×🟡        | cierre prematuro | cerrar solo con `FIND-1083` y la paridad de `JS-01N` | dependencia   |
  | 🟢×🟡        | docs             | actualizar `BINDINGS_NAMESPACES` al cerrar           | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** El cierre formal exige `Medición:` del resultado en la fila.

### Task 25: FIND-1067 - SkillStore fuera de la gobernanza de escrituras

- **Verificación real:** `SkillStore` se construye sobre `StorageEngine` (`src/skills/tests.rs:37`,
  `vantadb-mcp/src/skills.rs:262`) y no pasa por `Embedded::put`: no paga admisión ni audit.
- **Medición:** `rg -n 'SkillStore' src/skills/ vanta-memory/src/ vantadb-mcp/src/` → el store sobre
  el engine, sin `Embedded::put`
- **Gate Justificación:** Es una decisión de arquitectura (gobernar o no): el entregable es el
  análisis y la recomendación, no código. El owner ya decidió dejarlo fuera por ahora.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. gobernarlo mete coste en un camino rápido · 2. dejarlo fuera deja un bypass
  declarado
- **Pre-mortem:** Se implementa gobernanza sin análisis y se cuadruplica el coste de escritura de
  skills; o el análisis no concluye nada accionable.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnitas · ⬇️ 1 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** codebase-design, domain-modeling, doubt-driven-development
- **MCP:** codegraph_codegraph_explore · codebase-memory-mcp_get_architecture · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. gobernarlo mete coste en un camino rápido | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                        | Respuesta (mitigación)                              | Trigger / Due |
  | ------------ | ----------------------------- | --------------------------------------------------- | ------------- |
  | 🟡×🟡        | análisis sin evidencia        | medir qué escribe y cuánto cuesta antes de proponer | discovery     |
  | 🟢×🟢        | cambiar la firma sin decisión | solo lectura en esta tarea                          | scope         |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Decisión owner 2026-12-08: dejarlo fuera y planificar su análisis (esta tarea).

### Task 26: JS-01 - Unificar la distribucion JS/TS en un unico paquete publico

- **Verificación real:** 3 paquetes npm vivos (vantadb, vantadb-wasm, vantadb-node) en 0.10.0;
  `vantadb-ts/package.json:11-27` sin condiciones browser/node y `:65` con dependencia dura del
  nativo.
- **Medición:** `npm view vantadb-wasm version` -> 0.10.0 · `npx publint` en vantadb-ts -> 2 errores
  (deps file:) · `npx @arethetypeswrong/cli --pack .` -> node10 falla, node16-CJS avisa ESM.
- **Gate Justificación:** decisión arquitectónica del owner registrada en ADR-0068 (accepted
  2026-12-11): un paquete, dos backends internos, tipos TS como fuente unica, paridad obligatoria
  (D4).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** publish npm roto (3 incidentes del 0.9.0) · `.node` en asar de Electron ·
  require/CJS contra engines.
- **Pre-mortem:** el workflow unico publica sin todos los `.node`; el bundle de navegador intenta
  cargar el binario nativo; el tarball hereda `os`/`cpu` y no instala en edge.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas (engines/CJS, tamano real) · ⬇️ 9 steps (A-M de la spec, sin
  N que va a FIND-1091..1095)
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release gated (publish npm)
- **Skills (SDP, revisar al ejecutar):** git-workflow-and-versioning, shipping-and-launch,
  incremental-implementation, doubt-driven-development, source-driven-development,
  api-and-interface-design, security-and-hardening
- **MCP:** campaign_verify_cmd · metasearch/webfetch (npm docs) · playwright (smoke browser)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | publish npm roto (3 incidentes del 0.9.0) | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                                           | Respuesta (mitigación)                              | Trigger / Due |
  | ------------ | ------------------------------------------------ | --------------------------------------------------- | ------------- |
  | 🟠×🔴        | publish sin todos los `.node`                    | portar el gate `Verify all targets present`         | JS-01E        |
  | 🟡×🔴        | bundle de browser con el binario nativo          | condición `browser` PRIMERO en exports + smoke Vite | JS-01C        |
  | 🟡×🟡        | tarball que no instala fuera de win/darwin/linux | no heredar `os`/`cpu` (D5)                          | JS-01C        |

  **Iteraciones:**

  | #   | Acción                                                                       | Resultado                                                     | Herramienta                                 |
  | --- | ---------------------------------------------------------------------------- | ------------------------------------------------------------- | ------------------------------------------- |
  | B   | Vendor del wasm en `vendor/wasm/` + files/exports + scripts al destino nuevo | pack incluye .wasm/.d.ts/snippets; tsc 0 errores              | npm pack --dry-run                          |
  | C   | Vendor del nativo + exports (browser:null) + patch-exports                   | nativo carga en Node; publint 0 errores                       | node vendor/native/index.cjs + publint      |
  | D   | Tipos: NativeVantaDB re-exportado desde top-level                            | dist/vantadb.d.ts lo re-exporta; tsc 0 errores                | npx tsc --noEmit                            |
  | J   | ESM-only: sin condicion require                                              | require(esm) OK en node 26; engines >=22.19                   | node -e require                             |
  | K   | Smoke Electron/asar sobre vendor/native                                      | ok:true, .node desempacado y cargado                          | npm run test:electron:asar                  |
  | I   | Smoke integral: Node (ambos backends) + browser (Vite)                       | ambos verdes desde el tarball                                 | node scripts/smoke-{pack,browser}.mjs       |
  | M   | Tamano real del tarball                                                      | 4.6 MB packed / 13.1 MB unpacked con 1 .node; ADR actualizada | npm pack --dry-run                          |
  | E   | Workflow npm unico (wasm + nativo 7x + un publish)                           | release-npm.yml reemplaza los dos; fan-out actualizado        | prettier parse + gate portado               |
  | F   | Manifest y gates a 1 paquete npm                                             | 1 entrada npm; gates verdes                                   | check-npm-versions + sync-workspace-version |
  | G   | Docs: un solo paquete y backend nativo                                       | check-docs all clear; check-links 0                           | node scripts/docs/check-docs.mjs            |

  **Notas:** steps A-M de `docs/dev/research/js-01-unificacion-paquetes.md` §6 (A ADR ✅, B vendor
  wasm, C vendor nativo+exports, D tipos, E workflow, F manifest, G docs, H retiro owner, I smoke, J
  require/CJS, K Electron, L matriz, M tamano). El paso N (paridad) se desglosa en FIND-1091..1095.
  H-02: la fila se re-mide al cerrar.

### Task 27: FIND-1091 - search_vector en el binding nativo

- **Verificación real:** ver el bloque de JS-01 y la spec `js-01-unificacion-paquetes.md`.
- **Medición:** la de la fila FIND-1091 en `docs/dev/Backlog.md`.
- **Gate Justificación:** paridad obligatoria (D4 de la ADR-0068): cierra un gap declarado antes de
  unificar.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** el nativo no expone la busqueda ANN cruda
- **Pre-mortem:** el gap se declara cerrado sin test de paridad que lo fije.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** test-driven-development, source-driven-development,
  api-and-interface-design, security-and-hardening
- **MCP:** campaign_verify_cmd · codegraph_codegraph_explore

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | el nativo no expone la busqueda ANN cruda | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                                  | Respuesta (mitigación)                            | Trigger / Due |
  | ------------ | --------------------------------------- | ------------------------------------------------- | ------------- |
  | 🟡×🟡        | cambio de superficie pública sin golden | regenerar public-api con el comando del task file | cierre        |
  | 🟢×🟡        | paridad declarada sin test              | test de paridad en la matriz (JS-01L)             | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** paso `FIND-1091` de la matriz de paridad (JS-01L en la spec). Sin commit hasta verify.

### Task 28: FIND-1092 - capa cognitiva envuelta en TS

- **Verificación real:** ver el bloque de JS-01 y la spec `js-01-unificacion-paquetes.md`.
- **Medición:** la de la fila FIND-1092 en `docs/dev/Backlog.md`.
- **Gate Justificación:** paridad obligatoria (D4 de la ADR-0068): cierra un gap declarado antes de
  unificar.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** memory_recall/context_assemble/consolidate/reinforce solo en nativo
- **Pre-mortem:** el gap se declara cerrado sin test de paridad que lo fije.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** test-driven-development, source-driven-development,
  api-and-interface-design, security-and-hardening
- **MCP:** campaign_verify_cmd · codegraph_codegraph_explore

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | memory_recall/context_assemble/consolidate/reinforce solo en nativo | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                                  | Respuesta (mitigación)                            | Trigger / Due |
  | ------------ | --------------------------------------- | ------------------------------------------------- | ------------- |
  | 🟡×🟡        | cambio de superficie pública sin golden | regenerar public-api con el comando del task file | cierre        |
  | 🟢×🟡        | paridad declarada sin test              | test de paridad en la matriz (JS-01L)             | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** paso `FIND-1092` de la matriz de paridad (JS-01L en la spec). Sin commit hasta verify.

### Task 29: FIND-1093 - embed_texts y verify_export_integrity en ambas rutas

- **Verificación real:** ver el bloque de JS-01 y la spec `js-01-unificacion-paquetes.md`.
- **Medición:** la de la fila FIND-1093 en `docs/dev/Backlog.md`.
- **Gate Justificación:** paridad obligatoria (D4 de la ADR-0068): cierra un gap declarado antes de
  unificar.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** la doc los promete y no existen
- **Pre-mortem:** el gap se declara cerrado sin test de paridad que lo fije.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** test-driven-development, source-driven-development,
  api-and-interface-design, security-and-hardening
- **MCP:** campaign_verify_cmd · codegraph_codegraph_explore

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | la doc los promete y no existen | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                                  | Respuesta (mitigación)                            | Trigger / Due |
  | ------------ | --------------------------------------- | ------------------------------------------------- | ------------- |
  | 🟡×🟡        | cambio de superficie pública sin golden | regenerar public-api con el comando del task file | cierre        |
  | 🟢×🟡        | paridad declarada sin test              | test de paridad en la matriz (JS-01L)             | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** paso `FIND-1093` de la matriz de paridad (JS-01L en la spec). Sin commit hasta verify.

### Task 30: FIND-1094 - export/import y audit/repair en nativo

- **Verificación real:** ver el bloque de JS-01 y la spec `js-01-unificacion-paquetes.md`.
- **Medición:** la de la fila FIND-1094 en `docs/dev/Backlog.md`.
- **Gate Justificación:** paridad obligatoria (D4 de la ADR-0068): cierra un gap declarado antes de
  unificar.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** solo existen en wasm
- **Pre-mortem:** el gap se declara cerrado sin test de paridad que lo fije.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** test-driven-development, source-driven-development,
  api-and-interface-design, security-and-hardening
- **MCP:** campaign_verify_cmd · codegraph_codegraph_explore

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | solo existen en wasm | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                                  | Respuesta (mitigación)                            | Trigger / Due |
  | ------------ | --------------------------------------- | ------------------------------------------------- | ------------- |
  | 🟡×🟡        | cambio de superficie pública sin golden | regenerar public-api con el comando del task file | cierre        |
  | 🟢×🟡        | paridad declarada sin test              | test de paridad en la matriz (JS-01L)             | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** paso `FIND-1094` de la matriz de paridad (JS-01L en la spec). Sin commit hasta verify.

### Task 31: FIND-1095 - deriva de la documentacion de bindings

- **Verificación real:** ver el bloque de JS-01 y la spec `js-01-unificacion-paquetes.md`.
- **Medición:** la de la fila FIND-1095 en `docs/dev/Backlog.md`.
- **Gate Justificación:** paridad obligatoria (D4 de la ADR-0068): cierra un gap declarado antes de
  unificar.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** conteos y citas que no cuadran
- **Pre-mortem:** el gap se declara cerrado sin test de paridad que lo fije.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** test-driven-development, source-driven-development,
  api-and-interface-design, security-and-hardening
- **MCP:** campaign_verify_cmd · codegraph_codegraph_explore

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | conteos y citas que no cuadran | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                                  | Respuesta (mitigación)                            | Trigger / Due |
  | ------------ | --------------------------------------- | ------------------------------------------------- | ------------- |
  | 🟡×🟡        | cambio de superficie pública sin golden | regenerar public-api con el comando del task file | cierre        |
  | 🟢×🟡        | paridad declarada sin test              | test de paridad en la matriz (JS-01L)             | test          |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** paso `FIND-1095` de la matriz de paridad (JS-01L en la spec). Sin commit hasta verify.

### Task 32: JS-02 - contrato único de runtime JS

- **Verificación real:** `vantadb` es sync (WASM) y `vantadb-node` async (napi): dos APIs sobre el
  mismo núcleo (`native.ts` vs `vantadb.ts`).
- **Medición:** `rg -n 'Promise' vantadb-ts/src/native.ts vantadb-ts/src/vantadb.ts` → dos modelos
  coexisten
- **Gate Justificación:** Es un rediseño de API: Gate D obligatorio, y en este plan solo se entrega
  el diseño.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** 1. romper consumidores con una API Promise; 2. doble implementación
- **Pre-mortem:** Se elige una API Promise y el backend sync de WASM no puede cumplirla sin wrappers
  que cambian la semántica.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 3 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (justificar en Notas)
- **Skills (SDP, revisar al ejecutar):** codebase-design, domain-modeling, api-and-interface-design,
  doubt-driven-development
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  | ------------ | ------ | ---------------------- | ------------- |
  | 🟡×🟡 | 1. romper consumidores con una API Promise | gate del contrato + review P2-01 | cierre |


  | Prob×Impacto | Riesgo                      | Respuesta (mitigación)                           | Trigger / Due |
  | ------------ | --------------------------- | ------------------------------------------------ | ------------- |
  | 🟠🔴         | rediseño breaking           | diseño antes de código; ADR separada             | Gate D        |
  | 🟡🟡         | diseño irrealizable en sync | mapear cada método a ambos backends en la matriz | JS-01L        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | —   | —      | —         | —           |

  **Notas:** Solo diseño en este plan; la implementación sería un plan nuevo.

```text
=== RECITATION FIND-1033 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1033: accessor público del conteo de frames WAL
Estado: completed
Última acción: Embedded::wal_records_written + test (RED E0599 -> GREEN 1 passed), doc del SDK con límites declarados, golden public-api regenerado (toolchain pinneado, +2 líneas); review adversarial r1 changes-required (semántica del reset por rotación) -> corregido -> r2 approve; commit local 471820e38.
Resultado: OK
Próxima acción: Ninguno en esta tarea: el orquestador hace el cierre shared-file (Backlog.md, fila del plan) y sigue con FIND-1034.
Contrato: verificacion: cargo test -p vantadb --lib wal_accessor ✅ (1 passed) | cargo fmt --check ✅ | cargo clippy -p vantadb --all-targets -- -D warnings ✅ | public_api regenerado con nightly-2026-10-01 ✅. evidencia: (1) accessor = contador real del coordinador -> test wal_accessor_reports_frames_written_by_this_engine: assert_eq contra engine.wal_coordinator().total_records_written() tras un put, 0 sin WAL y 0 tras close (confianza alta). (2) superficie aditiva -> tests/api/public-api.txt +2 líneas idénticas y nada más; commit 471820e38 verificado por contenido (confianza alta). (3) límites declarados -> docs/api/EMBEDDED_SDK.md:631 + doc comment memory.rs:4177-4194; review r2 approve (ses_da112ed5dfferSoPHj9s8uGjJB) (confianza alta). invariantes: WalCoordinator::total_records_written y StorageEngine::wal_coordinator siguen pub(crate); accessor de solo lectura; nunca panica; checkpoint_seq sigue siendo el número de frames aplicados. deuda: ninguna. queda_pendiente: quitar la fila FIND-1033 de docs/dev/Backlog.md y marcar la fila del plan (shared files, fuera de mi zona exclusiva); FIND-1080 consumirá el accessor en el bench del indexador.
Próxima tarea si completa: FIND-1034
=== END RECITATION ===
```

```text
=== RECITATION FIND-1034 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1034: loggers de audit concurrentes sobre el mismo fichero
Estado: completed
Última acción: Un AuditLogger por fichero de audit en el proceso (registry Weak por path canónico) compartido por todos los Embedded wrappers; tests RED→GREEN, contract/fmt/clippy/nextest verdes, review adversarial aprobado en ciclo 2, commit 83671dd68.
Resultado: OK
Próxima acción: Ninguno: tarea cerrada. Siguiente del plan: FIND-1088 (Wave 1) vía orquestador.
Contrato: verificacion: cargo test -p vantadb --lib audit -> 50 passed, 0 failed (campaign_verify_cmd exit 0); cargo nextest run --profile audit -p vantadb --lib -> 2868 passed, 2 skipped; cargo fmt --check -> 0; cargo clippy -p vantadb --all-targets -- -D warnings -> 0
evidencia:
  - claim: La premisa se sostiene: cada from_engine creaba su propio AuditLogger sobre el mismo fichero, cada uno con su head Merkle
    evidencia: rg -n 'fn from_engine' src/sdk/builder.rs -> 100; RED: test_audit_chain_verifies_with_interleaved_wrappers falla en linea 2 'prev_entry_hash broken chain'; review H-07 confirmo la premisa con git show HEAD:src/sdk/builder.rs
    confianza: alta
  - claim: Los wrappers comparten un solo logger y la cadena interleaveada/concurrente verifica
    evidencia: test_audit_from_engine_shares_logger_across_wrappers, test_audit_chain_verifies_with_interleaved_wrappers, test_audit_chain_verifies_under_concurrent_wrappers, audit::tests::test_shared_logger_is_one_per_canonical_path -> ok
    confianza: alta
  - claim: La semantica T7 se preserva (fail-closed con sink roto; valvulas best_effort y strict=false)
    evidencia: test_audit_broken_sink_stays_fail_closed_across_wrappers + tests T7 existentes de sdk::api::memory::tests -> ok
    confianza: alta
  - claim: Review adversarial P2-01 por agente distinto
    evidencia: vanta-review ses_da0e0282cffe4mtysSabLZXA2Z: ciclo 1 cambios requeridos (sin Critical), ciclo 2 VEREDICTO: approve
    confianza: alta
artefactos: src/audit.rs, src/sdk/builder.rs, docs/dev/tasks/FIND-1034.md, commit 83671dd68
invariantes: Un solo head Merkle por fichero; fail-closed en audit Required; valvulas best_effort/strict=false; sin deadlock (registry solo en open, orden registry -> ninguno); record() intacto (hot path sin cambios).
deuda: Ninguna del cambio. Colateral preexistente reportado: tras rotacion verify_merkle_trail falla en la linea 1 del fichero nuevo (orden rotate/hash en record()); requiere fila FIND-* propia que el orquestador debe crear (Backlog.md esta fuera de la zona de esta tarea).
queda_pendiente: Orquestador: crear la fila FIND-* del corte de cadena por rotacion (preexistente) y archivar el task file si el server no lo mueve.
Próxima tarea si completa: FIND-1088
=== END RECITATION ===
```

```text
=== RECITATION FIND-1088 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1088: frescura automática al consultar (capa 1)
Estado: completed
Última acción: 4/4 steps: stamp size+mtime en metadata de los file records, check_disk_freshness (DiskCheck: Unknown/Checked/Unreachable) y code_status.disk/stale en el MCP; review P2-01 r2 approve
Resultado: OK
Próxima acción: commit local aislado (git-commit-isolated.ps1) con lib.rs, code.rs, code_index_tests.rs y el task file
Contrato: cargo test -p vantadb-code ✅ (58 lib + self_index 1 passed en 277s) · cargo test -p vantadb-mcp --test code_index_tests ✅ 26 · cargo fmt --check ✅ · cargo clippy -p vantadb-code -p vantadb-mcp --all-targets -- -D warnings ✅
Próxima tarea si completa: FIND-1073
=== END RECITATION ===
```

```text
=== RECITATION FIND-1073 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1073: watcher en vivo (capa 2) del indexador de código
Estado: completed
Última acción: Implementado src/server/code_watch.rs (Debounce + filtro + watcher notify con shutdown limpio), wiring en bootstrap.rs, task file con Spec/Review; contrato 24 passed, tests del watcher 8 passed, review P2-01 approve, commit 9156d96d2
Resultado: OK
Próxima acción: Ninguna: el próximo task del plan es FIND-1075 (Wave 3)
Contrato: verificacion: cargo test -p vantadb-server --test server ✅ 24 passed | cargo test -p vantadb --lib --features "server,hot-reload" server::code_watch ✅ 8 passed | cargo fmt --check ✅ | clippy ambos feature sets ✅; invariantes: stdio sin watcher, sin hot-reload no cambia nada, sin auto-disparo por escrituras propias, shutdown limpio, skip por hash intacto; deuda: activar hot-reload en vantadb-server/Cargo.toml + job de CI (fuera de zona)
Próxima tarea si completa: FIND-1075
=== END RECITATION ===
```

```text
=== RECITATION FIND-1079 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1079: re-resolución de imports en archivos sin cambios
Estado: completed
Última acción: Step 4 ✅: review P2-01 approve (vanta-review, sesión fresca), O1/O3/O4-parcial aplicados, gates re-corridos verdes y commit local 7c441186a por git-commit-isolated.ps1 con verificación por contenido.
Resultado: OK
Próxima acción: Ninguno: tarea completa. Siguiente del plan: FIND-1082 (Wave 14).
Contrato: verificacion: cargo test -p vantadb-code --lib → 60 passed ✅ | cargo test -p vantadb-code --doc → 0 passed ✅ | cargo test -p vantadb-code --test self_index → 1 passed ✅ (verificado por el revisor, 1166 s) | cargo fmt --check → 0 ✅ | cargo clippy -p vantadb-code --all-targets -- -D warnings → 0 ✅. evidencia: [claim: un import sin resolver se guarda en el file record y se reintenta en la pasada siguiente, evidencia: test imports_re_resolve_when_the_target_appears_in_a_later_pass, confianza: alta; claim: el reintento no re-indexa a los importadores, evidencia: test unresolved_imports_retry_stays_incremental_at_scale (120 skipped, 120 aristas en 258 ms), confianza: alta]. artefactos: [docs/dev/tasks/FIND-1079.md]. invariantes: el skip por hash no cambia; pase sin cambios = no-op; sin aristas duplicadas; sin adivinar; lista recalculada al re-indexar. deuda: techo declarado (un target borrado no se re-enlaza hasta que el importador cambie). queda_pendiente: ninguno.
Próxima tarea si completa: FIND-1082
=== END RECITATION ===
```

```text
=== RECITATION FIND-1075 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1075: procedencia completa por arista (memoria de evidencia)
Estado: completed
Última acción: Cerrada la resume: tipos re-exportados en src/sdk/mod.rs (probe rustc externo exit 0), golden public-api regenerado (+185/-0, solo simbolos de evidencia), docs/api/EMBEDDED_SDK.md documentado; review final P2-01 approve; commits locales cd01a44a9, 3f93b142c, 09b49bff8
Resultado: OK
Próxima acción: Ninguno: tarea cerrada. Siguiente del plan: FIND-1076 (wave 4).
Contrato: verificacion: cargo test -p vantadb --lib graph -> 87 passed, 0 failed; cargo fmt --check -> 0; cargo clippy -p vantadb --all-targets -- -D warnings -> 0; public_api_snapshot_matches_committed_file -> PASS (toolchain pinneado nightly-2026-10-01). evidencia: sidecar como record en __vanta_edge_evidence con clave reversible; estado attached/stale/orphaned calculado contra la arista viva; barrido que solo borra huerfanos propios; tipos nombrables desde otro crate. invariantes: add_edge/remove_edge y Edge/EdgeRecord sin cambio; peso != confianza; estado nunca persistido como verdad. deuda: ninguna del cambio; declarados export_all incluye el sidecar y embed_on_put interactua con el put. queda_pendiente: ninguno.
Próxima tarea si completa: FIND-1076
=== END RECITATION ===
```

```text
=== RECITATION FIND-1076 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1076: calls reales desde el árbol (aristas calls del AST de tree-sitter)
Estado: completed
Última acción: 6/6 steps: call sites del AST (Rust/Py/TS), asignación por span, resolución determinista (self/Type/nombre único) con índice cualificado, aristas calls peso 0.8 + evidencia en el sidecar, ambigüedad preservada como evidencia, ownership de aristas; verify full verde y commit 3caebaeee.
Resultado: OK
Próxima acción: ninguno: la tarea cierra; siguiente del plan FIND-1077 (tested_by)
Contrato: verificacion: cargo test -p vantadb-code ✅ exit 0 (360.9 s) | cargo fmt --check ✅ | cargo clippy -p vantadb-code --all-targets -- -D warnings ✅ | cargo test -p vantadb-mcp --test code_index_tests ✅ 26/26 (advisory, fuera de zona)
evidencias:
- claim: las aristas calls nacen de call sites reales del AST, nunca de comentarios/strings/macros
evidencias: vantadb-code/src/chunker.rs fn collect_calls + tests de call-site en vantadb-code/src/lib.rs
confianza: alta
- claim: nombre ambiguo no inventa arista; los candidatos quedan en la evidencia de las references existentes
evidencias: test ambiguous_names_create_no_calls_edge_and_keep_their_candidates
confianza: alta
- claim: el coste del indexado no regresiona de orden de magnitud
evidencias: self_index 337,52 s (baseline) → 362,19 s (+7,3%); re-index sin cambios 252 ms
confianza: alta
artefactos: vantadb-code/src/chunker.rs, vantadb-code/src/lib.rs, docs/dev/tasks/FIND-1076.md
invariantes: references intacto (peso 0.5); nunca 1.0 para una heurística; la ambigüedad nunca se colapsa en una arista; cada símbolo es dueño de sus out-edges; orden determinista (BTreeMap + sort/dedup)
deuda: alias de use/import como pista de resolución; la evidencia del sidecar se reconcilia solo con reconcile_edge_evidence explícito
queda_pendiente: corregir la fila obsoleta de Backlog/plan (medición call_expression = 1 en HEAD, fuera de zona); skill progreso/archivado del plan lo hace el orquestador (Backlog fuera de zona); el reviewer no re-corrió self_index (medición registrada)
Próxima tarea si completa: FIND-1077
=== END RECITATION ===
```

```text
=== RECITATION FIND-1077 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1077: aristas tested_by (test → código)
Estado: completed
Última acción: 3/3 steps: detector de tests (atributo #[test]/#[tokio::test], nombre test_*/it_*, contexto de mod #[cfg(test)], call sites it(/test( en TS), proyección de 1 salto de las calls resueltas a tested_by con evidencia, propiedad multi-label de aristas; review P2-01 r1 approve (hallazgos opcionales 2-4 aplicados) + r2 approve; contrato cargo test -p vantadb-code 74 passed (373 s); commit 211c958e7.
Resultado: OK
Próxima acción: Ninguna: tarea cerrada. Siguiente del plan: FIND-1072 (wave 6), que consume tested_by en affected/tests_for.
Contrato: verificacion: cargo test -p vantadb-code ✅ exit 0 (74 passed, 373,0 s) | cargo fmt --check ✅ | cargo clippy -p vantadb-code --all-targets -- -D warnings ✅. evidencia: (1) tested_by solo nace de calls resueltas de 1 salto desde un test detectado -> tests tested_by_edges_link_tests_to_called_symbols (Rust #[cfg(test)] con atributo, #[tokio::test], contexto de mod cfg(test), Python def test_) y tested_by_edges_are_rebuilt_not_accumulated (confianza alta). (2) premisa re-medida: rg tested_by vantadb-code/src -> 0 antes (git show HEAD~1) -> 39 al cerrar (confianza alta). (3) review P2-01 por agente distinto en contexto fresco: r1 approve + r2 approve sobre el delta (confianza alta). invariantes: references/calls intactos; direccion test->codigo; out-edges por dueno; determinista (BTreeSet); nunca 1.0. deuda: (a) archivo sin cambios no re-resuelve; (b) it/test TS solo dentro de un simbolo; (c) evidencia sin span. queda_pendiente: fila del plan/Backlog (shared files, fuera de zona); docs/index.md y llms.txt regenerados por el helper de commit.
Próxima tarea si completa: FIND-1072
=== END RECITATION ===
```

```text
=== RECITATION FIND-1072 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1072: selección de tests por diff (affected/tests_for)
Estado: completed
Última acción: 4/4 steps: modo `files` en code_files (walk reverso de imports + selección tested_by, fail-open con complete/fallback_reason/recommendation), 8 tests nuevos RED→GREEN, review P2-01 r1 changes-required -> correcciones -> r2 approve, commit local 68d920898.
Resultado: OK
Próxima acción: Ninguno: tarea cerrada. El orquestador actualiza la fila del plan (shared file, fuera de zona) y sigue con FIND-1090.
Contrato: verificacion: cargo test -p vantadb-mcp --test code_index_tests -> 34 passed (campaign_verify_cmd exit 0) | cargo fmt --check -> 0 (mcp) | cargo clippy -p vantadb-mcp --all-targets --no-deps -- -D warnings -> 0. evidencia: [claim: dado un diff la tool devuelve los tests de los importadores transitivos, evidencia: test code_files_affected_selects_tests_of_transitive_importers (a.py <- b.py <- test_b.py), confianza: alta; claim: sin cobertura suficiente complete=false + suite amplia, evidencia: tests de fail-open por archivo no indexado / arbol cambiado en disco / walk capado / generacion de chunker stale, confianza: alta; claim: review P2-01 por agente distinto, evidencia: vanta-review sesion ses_d9e090eb7ffecLbJvLCGrzhSoo r1 changes-required -> r2 approve, confianza: alta]. artefactos: vantadb-mcp/src/code.rs, vantadb-mcp/tests/code_index_tests.rs, docs/dev/tasks/FIND-1072.md, commit 68d920898. invariantes: modo lista intacto; read-only; fail-open (nunca lista corta 'segura'); direccion imports reversa + tested_by test->codigo; determinista; sin adivinar paths. deuda: (a) tested_by solo proyecta calls resueltas; (b) unresolved_imports no es senal (candidato a miembro); (c) truncado de simbolos no persistido; (d) otro root no detectable; (e) contador de nodos inaccesibles defensivo sin test. queda_pendiente: fila del plan (shared file); api-reference/MCP.md describen code_files como 'not supported' (pre-R6) y deberian sincronizarse.
Próxima tarea si completa: FIND-1090
=== END RECITATION ===
```

```text
=== RECITATION FIND-1090 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1090: importacion SCIP opcional
Estado: completed
Última acción: Import SCIP con el crate oficial scip 0.10 y mapeo por rango; review r1 (8 hallazgos) -> r2 approve; commit 34e432c4b
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test -p vantadb-code (pasa) + fmt + clippy -D warnings
evidencia:
  - claim: index.scip importado crea aristas con evidencia scip; evidencia: vantadb-code/tests/scip_import.rs; confianza: alta
  - claim: sin fichero SCIP no cambia nada; evidencia: scip_import solo corre con VANTADB_SCIP_INDEX; confianza: alta
artefactos: vantadb-code/src/scip_import.rs, vantadb-code/src/scip_import_tests.rs, vantadb-code/tests/scip_import.rs
invariantes: el import es offline y opcional; nunca corre en el write path ni cambia el indice sin env configurada
deuda: suite workspace con 4 rojos ajenos al crate (2 por WIP de FIND-1072, 1 stamp viejo del server, 1 timeout de self_index bajo perfil nextest)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1068 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1068: más lenguajes con tree-sitter (Go)
Estado: completed
Última acción: Go añadido a vantadb-code: Family::Go + tree-sitter-go 0.25.0, visit_go/go_receiver_type/go_type_name/collect_calls_go, 4 tests RED→GREEN; contrato 89 lib (incl. 4 Go) + 4 scip_import + self_index 395.97s verdes; fmt/clippy verdes; review vanta-review approve; commit efea4fdc6
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test -p vantadb-code OK | cargo fmt --check OK | cargo clippy -p vantadb-code --all-targets -- -D warnings OK | premisa rg LANGUAGE 4→5 (gramática Go) | grammar-only build 5.5s | invariantes: gramáticas existentes intactas, fallback intacto, sin imports Go inventados, spans exactos
Próxima tarea si completa: FIND-1069
=== END RECITATION ===
```

```text
=== RECITATION FIND-1069 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1069: nodos de ruta por framework (Axum/Express/Django) como símbolos kind=route con arista handles al handler
Estado: completed
Última acción: 4/4 steps: collect_routes en el AST, símbolo route con metadata url, resolve_handlers determinista, review P2-01 ronda 2 APPROVE, commit 00c92c105
Resultado: OK
Próxima acción: ninguno (tarea completa); siguiente del plan: FIND-1070
Contrato: verificacion: cargo test -p vantadb-code (campaign_verify_cmd) exit 0 · cargo fmt --check -p vantadb-code 0 · cargo clippy -p vantadb-code --all-targets -- -D warnings 0 | evidencia: 13 tests de ruta (Axum/Express/Django, ambiguo, literal-only, propiedad, cap) RED→GREEN capturados; self_index E2E pasa | invariantes: references/calls intactos, literal-only, ambiguo sin arista, out-edges por dueño, orden determinista | deuda: solo 3 frameworks; Express middleware chain toma el primer handler; path() solo en urls.py | queda_pendiente: corregir en Backlog/plan los conteos de tools preexistentes de vantadb-mcp (86 vs 87) y el timeout del perfil audit para self_index
Próxima tarea si completa: FIND-1070
=== END RECITATION ===
```

```text
=== RECITATION FIND-1070 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1070: puentes entre lenguajes (puente Tauri Rust #[tauri::command] <-> TS invoke('nombre') literal)
Estado: completed
Última acción: Implementado el puente Tauri en vantadb-code (colecta AST en chunker.rs, registro namespace-wide por metadata tauri_command y arista invokes en lib.rs), con review P2-01 aprobado y commit local 58a0f0c04.
Resultado: OK
Próxima acción: ninguna: tarea cerrada; siguiente del plan es FIND-1071
Contrato: verificacion: cargo test -p vantadb-code OK (self_index 408.32s, doc-tests 0; --lib 111/111) | cargo fmt --check OK | cargo clippy -p vantadb-code --all-targets -- -D warnings OK
evidencia: [claim: el puente nace del AST (atributo tauri::command y invoke con string literal), evidencia: vantadb-code/src/chunker.rs collect_tauri + tests; confianza: alta] [claim: arista invokes simbolo TS invocador -> simbolo Rust comando con nombre unico y evidencia tauri_invoke, evidencia: vantadb-code/src/lib.rs resolve_tauri_invokes + 5 tests de integracion; confianza: alta]
invariantes: references/calls/handles intactos; literal-only; ambiguo sin arista; out-edges por dueño; orden determinista
deuda: solo Tauri (Swift/ObjC/RN/Expo no testeables en Windows); forma global de invoke no detectada; #[command] importado no detectado; invoke por nombre sin origen Tauri (F3); sin retry para invocador saltado por hash ni barrido entrante (F4)
Próxima tarea si completa: FIND-1071
=== END RECITATION ===
```

```text
=== RECITATION FIND-1071 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1071: tools implementations y cycles
Estado: completed
Última acción: code_cycles (Tarjan iterativo sobre imports) implementada, registrada en el dispatch y absorbida bajo code_search; code_implementations bloqueada por FIND-1098; review r1->r3 approve; commits 010980c9a + fixes
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test -p vantadb-mcp --test code_index_tests -> 39/39; cargo test -p vantadb-mcp --lib code::tests -> 6/6; cargo test -p vantadb-mcp --test mcp_tests test_mcp_profile_enforcement_dispatch -> 1/1; fmt y clippy -D warnings limpios
evidencia:
  - claim: code_cycles detecta SCCs de Tarjan iterativo sobre imports con orden determinista; evidencia: vantadb-mcp/src/code.rs (cycles_payload) + 4 tests de integracion; confianza: alta
  - claim: el gate de perfiles la cubre como absorbed de code_search; evidencia: handlers/tools.rs:1594 + mcp_tests; confianza: alta
  - claim: code_implementations no era implementable sin aristas implements/extends; evidencia: rg -> 0 + FIND-1098; confianza: alta
artefactos: vantadb-mcp/src/code.rs, vantadb-mcp/src/handlers/tools.rs, vantadb-mcp/tests/code_index_tests.rs, vantadb-mcp/tests/mcp_tests.rs, docs/dev/tasks/FIND-1071.md
invariantes: cycles solo reporta SCCs de 2+ archivos; read-only; no inventa ciclos
deuda: code_implementations bloqueada por FIND-1098 (aristas de herencia)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1074 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1074: repo-map con presupuesto dinamico (budget como parametro + budget_for(chat_files) con caps 256-4096)
Estado: completed
Última acción: Implementado budget_for como const fn pura con saturating math, invariantes en const _ (compile-time), 3 tests nuevos (orden/caps, respeto del budget en render_repo_map, determinismo), review P2-01 approve por vanta-review y commit local 0806e95e9 verificado por contenido.
Resultado: OK
Próxima acción: ninguno en esta tarea; el cableado de budget_for al writer/context assembly es de FIND-1078/FIND-1085 y la medicion del numero final de FIND-1080
Contrato: verificacion: campaign_verify_cmd 'cargo test -p vantadb-code' -> passed (exit 0, 114 passed, 0 failed, 605s) | cargo fmt --check OK | cargo clippy -p vantadb-code --all-targets -- -D warnings OK. evidencia: (1) budget_for(0)=4096 > budget_for(N) para N>0, floor 256 verificado en test y en compile-time (confianza alta). (2) render_repo_map respeta el budget dado: token_estimate <= budget_for(0) y <= budget_for(5), mas budget conserva mas chars, truncacion declarada (confianza alta). (3) mismo (root, files, max_tokens) -> mismo documento, assert de igualdad (confianza alta). (4) REPO_MAP_MAX_TOKENS sigue 1000: el writer de lib.rs:1786 y sus tests no cambian; repo_map es modulo privado, sin superficie publica (confianza alta). invariantes: render_repo_map determinista para el mismo input; truncacion siempre declarada; REPO_MAP_MAX_TOKENS == 1000; modulo privado sin re-export. deuda: ninguna. queda_pendiente: el verify full del workspace tiene 2 fallos pre-existentes ajenos al cambio (vantadb-mcp tool-count 87 vs 86, y self_index_end_to_end timeout 180s bajo nextest cuando bajo cargo test tarda 462s y pasa) y docs-coverage falla por gaps pre-existentes (src/error.rs, skills mirror); la Medicion de la fila del plan (linea 450) cita DEFAULT_MAX_TOKENS, que no existe (el nombre real es REPO_MAP_MAX_TOKENS) - corregirla es del orquestador (plan file fuera de zona).
Próxima tarea si completa: FIND-1078
=== END RECITATION ===
```

```text
=== RECITATION FIND-1082 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1082: unificar validación de path MCP/HTTP
Estado: completed
Última acción: Validador único validate_index_root en el core; MCP y HTTP lo usan; golden +1; review P2-01 approve; commit b6713952f
Resultado: OK
Próxima acción: ninguno (tarea cerrada); siguiente del plan: FIND-1078
Contrato: cargo test -p vantadb-mcp exit 0; cargo test -p vantadb-server --test server 24/24; fmt/clippy limpios; rg ParentDir en los 2 handlers -> 0
Próxima tarea si completa: FIND-1078
=== END RECITATION ===
```

```text
=== RECITATION FIND-1085 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1085: consumo de la scene repo-map (scene_list/scene_query/scene_read con frescura del chunker y documento bajo budget)
Estado: completed
Última acción: Añadidos 2 tests de integración en vantadb-mcp/tests/code_index_tests.rs (helper project_repo_map_scene + constants de budget). Contrato cargo test -p vantadb-mcp → exit 0. Review P2-01 por vanta-review: ronda 1 changes-required (conteo de archivos), aplicado, ronda 2 approve. Commit local abe1ee4a2.
Resultado: OK
Próxima acción: ninguna: tarea completa; siguiente del plan es FIND-1086 (provider de contexto sobre el namespace de código)
Contrato: verificacion: cargo test -p vantadb-mcp → exit 0 (campaign_verify_cmd passed:true, summary 63/0 lib + todos los targets) · fmt --check y clippy -D warnings limpios · evidencia: docs/dev/tasks/FIND-1085.md §Review (approve ronda 2) · invariantes: la proyección no se duplica, scene/<namespace> es la dirección de la scene, el documento se embebe verbatim · deuda: ninguna · queda_pendiente: regenerar docs/index.md/llms.txt (ya incluido por el helper en el commit)
Próxima tarea si completa: FIND-1086
=== END RECITATION ===
```

```text
=== RECITATION FIND-1086 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1086: provider de contexto sobre el namespace de codigo
Estado: completed
Última acción: Provider opt-in que consulta el indice de codigo y fusiona por RRF con budget, etiquetando el origen; review P2-01 approve; commits 26fa6e3b7 + 0059edb40
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test -p vanta-memory -> exit 0 (450 lib tests incl. 5 nuevos + integracion + doc-tests); fmt --check 0; clippy -D warnings 0
evidencia:
  - claim: el provider busca en el namespace de codigo y fusiona por RRF con etiqueta de origen; evidencia: vanta-memory/src/context_engine/code_provider.rs + 5 tests; confianza: alta
  - claim: es opt-in (sin namespace configurado no cambia nada); evidencia: config del provider + test; confianza: alta
artefactos: vanta-memory/src/context_engine/code_provider.rs, vanta-memory/src/context_engine/mod.rs
invariantes: sin namespace de codigo el recall es identico al previo; hits deduplicados por key; budget 1k
deuda: la fila citaba vanta-memory/src/core/context_engine/ (no existe); el modulo real es vanta-memory/src/context_engine/
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1087 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1087: enlace bidireccional memoria <-> simbolo de codigo
Estado: completed
Última acción: Label about + link_memory_to_code + reconcile_code_links en el core; captura L0 con code_ref opt-in; review r1 (F1 Critical) -> r2 approve; docs y re-export cerrados por el orquestador; commit e4b5216d9
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test -p vantadb --lib about -> 6/6; cargo test -p vanta-memory -> lib 455 + integracion; nextest workspace 5253/5253; fmt/clippy 0; public_api PASS (+6, luego +33 por el re-export)
evidencia:
  - claim: existe la arista about memoria->codigo con resolucion determinista (path acota, simbolo unico); evidencia: src/sdk/api/graph.rs + 6 tests about; confianza: alta
  - claim: reconcile re-liga tras reindex y poda huerfanas; evidencia: CodeLinkReconcileReport + test; confianza: alta
  - claim: la captura L0 expone code_ref opt-in sin cambiar L0Message/L0Capture; evidencia: record_turn_with_options + Default; confianza: alta
artefactos: src/sdk/api/graph.rs, src/sdk/mod.rs, vanta-memory/src/core/conversation, docs/api/EMBEDDED_SDK.md, docs/api/VANTA_MEMORY.md, tests/api/public-api.txt
invariantes: sin code_namespace configurado el enlace no corre; ambiguo -> sin arista; un fallo de enlace nunca pierde la captura
deuda: ninguna
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1080 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1080: benchmark del indexador
Estado: completed
Última acción: Bench release con arbol sintetico determinista (100 archivos): primer pase 36,28 s, re-index 149,7 ms; publicado en BENCHMARKS.md 32; commit 1437a6900
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo bench -p vantadb --bench code_index -> corre y publica numeros (criterion 10 muestras + 5 reps manuales)
evidencia:
  - claim: el re-index sin cambios es ~240x mas barato que el primer pase; evidencia: 36,28 s vs 149,7 ms; confianza: alta
  - claim: el bench es determinista (arbol sintetico, no src/sdk); evidencia: benches/code_index.rs; confianza: alta
artefactos: benches/code_index.rs, docs/user/operations/BENCHMARKS.md 32
invariantes: no modifica vantadb-code; solo bench y docs
deuda: review P2-01 no ejecutado (limite del proveedor); cierre por waiver del owner via question 2026-12-10
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1083 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1083: indexacion local desde Python/Node
Estado: completed
Última acción: vantadb-code como dep de ambos bindings; Client.code_index (Python) y VantaDB.codeIndex (Node) implementados y compilando; docs actualizados
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo check -p vantadb_py -> Finished; cargo check --lib (vantadb-node) -> Finished
evidencia:
  - claim: ambos bindings exponen la indexacion local reutilizando el pipeline; evidencia: vantadb-python/src/lib.rs (code_index) + vantadb-node/src/lib.rs (codeIndex); confianza: alta
  - claim: el path pasa por el validador compartido; evidencia: vantadb::storage::validate_index_root; confianza: alta
artefactos: vantadb-python/src/lib.rs, vantadb-node/src/lib.rs, docs/api/PYTHON_SDK.md, docs/api/NODE_SDK.md, docs/api/BINDINGS_NAMESPACES.md
invariantes: path no confiable validado; GIL liberado en Python; spawn_blocking en Node
deuda: sin test a nivel de lenguaje (requiere wheel y .node); review P2-01 no ejecutado por limite del proveedor
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1084 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1084: cablear el test del hook git al runner pwsh
Estado: completed
Última acción: test-git-hook.ps1 escrito (port fiel de 6 casos, sh resuelto desde Git, stub via VANTADB_CLI) y cableado a test-hooks.ps1: PASS=66 FAIL=0
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: pwsh test-hooks.ps1 -> PASS=66 FAIL=0; pwsh test-git-hook.ps1 -> PASS=6 FAIL=0
evidencia:
  - claim: el comportamiento del hook git se prueba desde pwsh; evidencia: 6 casos PASS; confianza: alta
  - claim: queda cableado al runner; evidencia: check z/git-hook-behavior PASS; confianza: alta
artefactos: skills/vantadb-mcp/assets/hooks/tests/test-git-hook.ps1, test-hooks.ps1
invariantes: mismos 6 casos que el .sh; sin sh el test falla en vez de dar falso verde
deuda: review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1032 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1032: superficie del indexador (crate, HTTP, bindings)
Estado: completed
Última acción: Cierre de alcance: crate vantadb-code (bb47e4a6c), ruta POST /api/v2/code/index (67a253a81) y code_index en Python/Node (dd0da6ba2) entregados; paridad fina en JS-01N y FIND-1091..1095
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: rg -c 'vantadb-code' Cargo.toml -> 3; rg -c 'code/index' src/server/router.rs -> 2; rg -c 'fn code_index' vantadb-python/src/lib.rs -> 1; rg -c 'pub async fn code_index' vantadb-node/src/lib.rs -> 1
evidencia:
  - claim: las 3 piezas de la superficie existen; evidencia: los 4 comandos con sus conteos; confianza: alta
  - claim: el crate no se publica; evidencia: publish = false en vantadb-code/Cargo.toml; confianza: alta
artefactos: Cargo.toml, src/server/router.rs, vantadb-python/src/lib.rs, vantadb-node/src/lib.rs
invariantes: path validado con el validador compartido; crate publish=false
deuda: paridad de las superficies JS en JS-01N / FIND-1091..1095
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1067 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005
Objetivo activo: FIND-1067: SkillStore fuera de la gobernanza (analisis)
Estado: completed
Última acción: Analisis cerrado: SkillStore escribe InternalMetadata con write_backend_batch, no la superficie de memoria; recomendacion: dejar el store fuera y gobernar en la tool MCP skill_* si se quiere
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: rg -n 'write_backend_batch' src/skills.rs -> :804-805; rg -ln 'SkillStore::new' src vantadb-mcp vantadb-server -> 7 ficheros
evidencia:
  - claim: SkillStore no escribe records de memoria de usuario; evidencia: BackendPartition::InternalMetadata (src/skills.rs:816); confianza: alta
  - claim: gobernar en la tool MCP es el lugar correcto si se decide; evidencia: vantadb-mcp/src/handlers/tools.rs (skill_*) con origen y audit; confianza: media-alta
artefactos: docs/dev/tasks/FIND-1067.md (analisis y decision)
invariantes: no se cambia ninguna firma; la decision del owner se mantiene y se precisa
deuda: ninguna
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION JS-01 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005 **Inicio:** 2026-12-10 **Estado:** ⬜ NO
Objetivo activo: JS-01: unificar la distribucion JS/TS en un unico paquete publico
Estado: completed
Última acción: Paquete unico `vantadb`: wasm y nativo vendored, exports condicionales (browser/node), tipos desde top-level, ESM-only, workflow npm unico, manifest y gates a 1 paquete, docs y READMEs reescritos, smokes Node/browser/asar y tamano medido. H (npm deprecate) delegada al owner.
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cd vantadb-ts && npx tsc --noEmit (0) + npm pack --dry-run (4.6 MB / 13.1 MB, 49 files) + npx publint (0 errores) + node ../dev-tools/check-bindings-parity.mjs (ok) + npx vitest run (490 passed)
evidencia:
  - claim: el paquete unico carga ambos backends desde el tarball; evidencia: smoke-pack SMOKE OK (wasm + nativo); confianza: alta
  - claim: el bundle de navegador no lleva el loader nativo; evidencia: smoke-browser wasm bundle ok + native -> stub; confianza: alta
  - claim: los .node vendored se desempacan y cargan desde un .asar; evidencia: asar-check ok:true; confianza: alta
artefactos: vantadb-ts/{package.json,src/index.ts,src/browser.ts,src/native.browser.ts,scripts/vendor-native.mjs,scripts/smoke-pack.mjs,scripts/smoke-browser.mjs}, .github/workflows/release-npm.yml, release-manifest.json, docs/api/{BINDINGS_PARITY,NODE_SDK,TS_SDK,BINDINGS_NAMESPACES}.md
invariantes: un solo paquete npm; sin os/cpu heredados; .node fuera del bundle de navegador; API TS sin cambio de forma (JS-02)
deuda: H (npm deprecate/unpublish, owner con 2FA); attw sigue marcando node16-CJS por ESM-only (documentado en J); paridad de superficies en FIND-1091..1095
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1091 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005 **Inicio:** 2026-12-10 **Estado:** ⬜ NO
Objetivo activo: FIND-1091: search_vector en el binding nativo
Estado: completed
Última acción: searchVector(vector, topK) agregado a VantaDB (napi), tipo SearchVectorHit en dts-header; .node release reconstruido, smoke real OK y re-vendorizado en vantadb-ts
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo check --lib -> Finished; node searchVector -> [{distance:1,node_id:"1"}]; cd vantadb-ts && npx tsc --noEmit -> 0
evidencia:
  - claim: el nativo expone la busqueda ANN cruda con la forma del wasm; evidencia: smoke con hits [{node_id:string, distance:number}]; confianza: alta
  - claim: el id u128 viaja como string; evidencia: SearchHit usa u128_serde; confianza: alta
artefactos: vantadb-node/src/lib.rs, vantadb-node/dts-header.d.ts, vantadb-node/index.d.ts
invariantes: validacion del vector en el core; operacion en spawn_blocking; top_k con clamp compartido
deuda: review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1092 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005 **Inicio:** 2026-12-10 **Estado:** ⬜ NO
Objetivo activo: FIND-1092: capa cognitiva envuelta en TS
Estado: completed
Última acción: NativeVantaDB.memoryRecall/contextAssemble/memoryConsolidate/memoryReinforce con tipos derivados de vanta-memory; tsc 0 y smoke runtime de las 4 rutas
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cd vantadb-ts && npx tsc --noEmit -> 0; smoke: contextAssemble {mode:None,3 msgs}; memoryRecall null; consolidate not-idle; reinforce sin identidad
evidencia:
  - claim: las 4 APIs cognitivas del nativo quedan envueltas y tipadas; evidencia: src/native.ts (interfaces + metodos) y smoke; confianza: alta
  - claim: contextAssemble no exige DB abierta (funcion pura); evidencia: docstring nativo + ausencia de _assertOpen; confianza: alta
artefactos: vantadb-ts/src/native.ts
invariantes: recall null nunca bloque vacio; consolidate fail-closed; reinforce rechaza tokens/hits invalidos; el nativo no entra al bundle browser
deuda: review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1093 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005 **Inicio:** 2026-12-10 **Estado:** ⬜ NO
Objetivo activo: FIND-1093: embed_texts y verify_export_integrity en ambas rutas
Estado: completed
Última acción: Ruta nativa implementada: verify_export_integrity (ok real con manifest) y embed_texts (EMB-13, fail-closed sin provider) en vantadb-node; NativeVantaDB llama directo; ruta WASM queda fail-closed justificada y documentada
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo check --lib (y --features embed-local) -> Finished; smoke verify -> ok records 1 ns [n]; embed -> fail-closed con remedio; cd vantadb-ts && npx tsc --noEmit -> 0; npx vitest run -> 490 passed
evidencia:
  - claim: la ruta nativa verifica un export real contra su manifest; evidencia: checkpointSave + verifyExportIntegrity -> status ok, expected==actual; confianza: alta
  - claim: la ruta wasm no puede implementarlos; evidencia: wasm sin fs ni embed-local (vantadb-wasm/Cargo.toml); confianza: alta
artefactos: vantadb-node/src/lib.rs, vantadb-node/index.d.ts, vantadb-ts/src/native.ts, vantadb-ts/src/vantadb.ts, docs/api/BINDINGS_PARITY.md, docs/api/BINDINGS_NAMESPACES.md
invariantes: no_manifest nunca ok; sin vectores dummy; lote validado; inferencia sin OpGate
deuda: embeddingHealth sigue fail-closed en el nativo (fuera de alcance); review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1094 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005 **Inicio:** 2026-12-10 **Estado:** ⬜ NO
Objetivo activo: FIND-1094: export/import JSONL y audit/repair/reindex de texto en nativo
Estado: completed
Última acción: 6 metodos napi nuevos (exportNamespace, importRecords, reindexHnswFromText, auditTextIndex(Deep), repairTextIndex) + 8 wrappers en NativeVantaDB; normalizacion de floats integrales con test; smoke de las 8 rutas
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo check --lib -> Finished; cargo test --lib normalize_integral_numbers -> 1 passed; smoke 8 rutas OK; cd vantadb-ts && npx tsc --noEmit -> 0; npx vitest run -> 490 passed
evidencia:
  - claim: la ruta nativa exporta/importa JSONL y audita/repara/reindexa texto; evidencia: smoke contra el .node real; confianza: alta
  - claim: un record que round-trip por JS se puede re-importar; evidencia: normalize_integral_numbers + test + importRecords errors 0; confianza: alta
artefactos: vantadb-node/src/lib.rs, vantadb-node/index.d.ts, vantadb-ts/src/native.ts, vantadb-ts/src/types.ts
invariantes: checkpointLoad sigue cuarentenando por default; audit read-only
deuda: review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1095 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005 **Inicio:** 2026-12-10 **Estado:** ⬜ NO
Objetivo activo: FIND-1095: deriva de la documentacion de bindings
Estado: completed
Última acción: BINDINGS_NAMESPACES.md remite a BINDINGS_PARITY.md en sus conteos (se quito el 54 pub fns que contradecia su propio 55); el plan ya no cita docs/api/parity.md (no existia); check-links 0 y check-docs all clear
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: node scripts/docs/check-links.mjs -> 0 broken markdown (exit 0); node scripts/docs/check-docs.mjs -> GATING all clear
evidencia:
  - claim: los conteos a mano ya no compiten con la verdad mecanica; evidencia: BINDINGS_NAMESPACES remite al gate; confianza: alta
  - claim: el path docs/api/parity.md era fantasma; evidencia: Test-Path False + plan corregido; confianza: alta
artefactos: docs/api/BINDINGS_NAMESPACES.md, docs/dev/plans/2026-12-10-indexer-y-js.md
invariantes: ningun conteo documentado contradice el gate; enlaces resuelven
deuda: wikilink presupuestado ajeno; review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION JS-02 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005 **Inicio:** 2026-12-10 **Estado:** ⬜ NO
Objetivo activo: JS-02: contrato unico de runtime JS
Estado: completed
Última acción: Diseno entregado (docs/dev/research/js-02-contrato-runtime.md) + ADR-0069 proposed: un Client con Client.open() async, metodos async en ambos backends, errores como rechazo, backend auto/wasm/native y NOT_SUPPORTED para capacidades ausentes; implementacion = plan nuevo
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: diseno escrito con tabla de decision y 4 opciones evaluadas; ADR-0069 proposed; node dev-tools/check-bindings-parity.mjs -> ok (wasm 68 / native 46 / ts 70)
evidencia:
  - claim: el mismo codigo no es correcto en ambos backends hoy; evidencia: await sobre WASM es identidad y no esperar rompe en nativo; confianza: alta
  - claim: async unico es la unica forma que el nativo puede cumplir; evidencia: I/O de disco no puede ser sync sin bloquear el event loop; confianza: alta
artefactos: docs/dev/research/js-02-contrato-runtime.md, docs/dev/architecture/adr/ADR-0069-js-runtime-contract.md
invariantes: DbError + codigo estable; .node fuera del bundle browser; u128 como string
deuda: implementacion (plan nuevo); paridad de superficies FIND-1091..1095; review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

~~~text
=== RECITATION FIND-1078 ===
Campaign ID: 97782115-ee2f-4c09-9115-2cdf05a25005 **Inicio:** 2026-12-10 **Estado:** ⬜ NO
Objetivo activo: FIND-1078: repo-map como scene
Estado: completed
Última acción: Implementacion commiteada (9ea10d436) con review independiente de vanta-review aprobado en el task file; cierre formal completado ahora (sin sesion registrada, contexto descrito desde el task file)
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test -p vantadb-code + cargo test -p vantadb-mcp | review independiente aprobado en docs/dev/tasks/FIND-1078.md
Próxima tarea si completa: 
=== END RECITATION ===
~~~
