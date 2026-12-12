---
title: "Plan: backlog JS/indexador - 10 filas de cierre y fase 2"
kind: plan
status: completed
description:
  "Ejecuta FIND-299, MGR-24, FIND-1081, FIND-1097, FIND-1098, FIND-1096, FIND-1099, FIND-1100,
  FIND-1066 y FIND-1048 (cierre del indexador y detalles JS/core), FIND-1101 (layout
  vantadb/{ts,wasm,native}) y FIND-1102 (fase 2 del facade async) en waves."
---

# Plan: backlog JS/indexador - 12 filas

> **Campaign:** backlog-js-indexer · **Inicio:** 2026-12-12 · **Autonomous:** true **Fuente:**
> `docs/dev/Backlog.md` (lote del usuario: las 12 filas listadas en la sesión) +
> `docs/dev/research/mgr-22-repo-map.md` · **Regla del lote:** todas se ejecutan; `FIND-299` y
> `MGR-24` se re-miden y acotan antes de implementar (decisiones del owner 2026-12-12).

## Resumen

| Estado       | Cantidad |
| ------------ | -------- |
| ✅ DO        | 12       |
| 🟡 DEFER     | 0        |
| ❌ SKIP      | 0        |
| 🔴 BLOQUEADO | 0        |

⬆️ uphill = 3 incógnitas (alcance real de FIND-299, alcance real de MGR-24, coste del rename de
FIND-1101) · ⬇️ downhill = 12 tareas pendientes

## Tasks

| ID        | Wave | Ficheros / zona exclusiva                                     | Prerequisito        | Contrato                                                                      | Task file                     | Appetite | Esfuerzo | Prioridad | Cynefin | Estado       |
| --------- | ---- | ------------------------------------------------------------- | ------------------- | ----------------------------------------------------------------------------- | ----------------------------- | -------- | -------- | --------- | ------- | ------------ |
| FIND-1081 | 0    | `docs/api/MCP.md` · `vantadb-mcp/src/handlers/resources.rs`   | -                   | `node scripts/docs/check-docs.mjs` all clear                                  | `docs/dev/tasks/FIND-1081.md` | 1d       | 🟢       | 🟢        | 🟦      | ✅ COMPLETED |
| FIND-1099 | 0    | `src/` (handler wiki)                                         | -                   | `cargo test -p vantadb --lib` wiki verde                                      | `docs/dev/tasks/FIND-1099.md` | 1d       | 🟢       | 🟢        | 🟦      | ✅ COMPLETED |
| FIND-1048 | 0    | `integrations/` · `adapters/`                                 | -                   | grep sin `vantadb_py` en imports de adapters                                  | `docs/dev/tasks/FIND-1048.md` | 1d       | 🟢       | 🟡        | 🟦      | ✅ COMPLETED |
| FIND-1100 | 0    | `vanta-memory/src/services/scheduler.rs`                      | -                   | `cargo test -p vanta-memory --lib scheduler` verde 5/5                        | `docs/dev/tasks/FIND-1100.md` | 1d       | 🟢       | 🟢        | 🟨      | ✅ COMPLETED |
| FIND-1096 | 1    | `src/audit.rs`                                                | -                   | `cargo test -p vantadb --lib audit` verde                                     | `docs/dev/tasks/FIND-1096.md` | 1d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED |
| FIND-1066 | 2    | `src/` (cola de cuarentena)                                   | FIND-1096           | `cargo test -p vanta-memory` (o el crate dueño) verde                         | `docs/dev/tasks/FIND-1066.md` | 1d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED |
| FIND-1097 | 1    | `.config/nextest.toml`                                        | -                   | `self_index` no corta a 180 s en el perfil audit                              | `docs/dev/tasks/FIND-1097.md` | 1d       | 🟢       | 🟡        | 🟦      | ✅ COMPLETED |
| FIND-1098 | 2    | `vantadb-code/src/` · `vantadb-mcp/src/code.rs`               | FIND-299 (medición) | `cargo test -p vantadb-code` con aristas implements/extends                   | `docs/dev/tasks/FIND-1098.md` | 3d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED |
| FIND-299  | 2    | `vantadb-code/src/`                                           | re-medición previa  | `cargo test -p vantadb-code` + remanente acotado entregado o SKIP documentada | `docs/dev/tasks/FIND-299.md`  | 3d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED |
| MGR-24    | 3    | `vantadb-mcp/src/` · `docs/`                                  | re-medición previa  | trazabilidad y minería entregadas o acotadas                                  | `docs/dev/tasks/MGR-24.md`    | 3d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED |
| FIND-1102 | 4    | `vantadb-ts/src/client.ts`                                    | JS-02 (cerrado)     | `npx vitest run` con contrato extendido en ambos backends                     | `docs/dev/tasks/FIND-1102.md` | 1d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED |
| FIND-1101 | 5    | `vantadb-ts/` · `vantadb-wasm/` · `vantadb-node/` · workflows | todo lo anterior    | `npm pack --dry-run` + `cargo test -p vantadb-code` + harness 13/13           | `docs/dev/tasks/FIND-1101.md` | 1d       | 🟡       | 🟢        | 🟧      | ✅ COMPLETED   |

### Task 1: FIND-1081 - docs y catálogo MCP

- **Verificación real:** `code_watch` no está en el catálogo de recursos del MCP y `docs/api/MCP.md`
  cita 86 tools.
- **Medición:** `rg -n 'code_watch' vantadb-mcp/src/handlers/resources.rs` → 0 ·
  `rg -n '86 tools' docs/api/MCP.md`.
- **Gate Justificación:** la doc desactualizada de tools es un defecto verificable, no cosmético: un
  consumidor lee un catálogo falso.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** citar un conteo que vuelva a desincronizarse
- **Pre-mortem:** se suma `code_watch` al catálogo pero el conteo de tools sigue siendo el viejo.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ 1 step pendiente
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** documentation-skill
- **MCP:** campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                          | Respuesta (mitigación)                                    | Trigger / Due |
  | ------------ | ------------------------------- | --------------------------------------------------------- | ------------- |
  | 🟢×🟡        | el conteo vuelve a quedar viejo | derivarlo del registro real de tools, no de una constante | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 0, sin dependencias.

### Task 2: FIND-1099 - validación de path en wiki.rs

- **Verificación real:** `wiki.rs` repite el patrón de validación de path que `FIND-1082` unificó en
  `validate_index_root`.
- **Medición:** `rg -n 'ParentDir\|\.\.' src/` en el handler wiki → patrón local presente.
- **Gate Justificación:** tres copias del mismo guard de seguridad divergen; la consistente es la
  del validador compartido.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** cambiar el error que un test espera
- **Pre-mortem:** el refactor silencia un caso de path traversal que el patrón local sí bloqueaba.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ 1 step pendiente
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** security-and-hardening, test-driven-development
- **MCP:** campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                          | Respuesta (mitigación)                     | Trigger / Due |
  | ------------ | ------------------------------- | ------------------------------------------ | ------------- |
  | 🟢×🔴        | se flexibiliza el guard de path | test de traversal antes/después del cambio | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 0.

### Task 3: FIND-1048 - adapters con el alias deprecado

- **Verificación real:** los adapters importan `vantadb_py` (alias deprecado) en vez de `vantadb`.
- **Medición:** `rg -nl 'vantadb_py' integrations adapters` → ficheros con el alias.
- **Gate Justificación:** un alias deprecado en los ejemplos oficiales enseña el camino equivocado.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** romper un adapter que dependía del alias
- **Pre-mortem:** se renombra el import pero el paquete publicado no expone el nombre nuevo en esa
  versión.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** test-driven-development
- **MCP:** campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                    | Respuesta (mitigación)                 | Trigger / Due |
  | ------------ | ------------------------- | -------------------------------------- | ------------- |
  | 🟢×🟡        | import nuevo no resoluble | test de importación por adapter tocado | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 0.

### Task 4: FIND-1100 - flake de memory_scheduler

- **Verificación real:** el test del scheduler pasa aislado y falla en la corrida paralela completa.
- **Medición:** `cargo test -p vanta-memory --lib scheduler` aislado → verde; corrida completa →
  falló 1 vez en `FIND-1085`.
- **Gate Justificación:** un flake en la suite paralela erosiona la confianza en todo el gate.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** aislar el test perdiendo cobertura real
- **Pre-mortem:** se serializa el test y el flake sigue, ahora escondido.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (reloj vs lock) · ⬇️ 1 step pendiente
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** rust-write-tests, test-driven-development
- **MCP:** campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                                  | Respuesta (mitigación)                          | Trigger / Due |
  | ------------ | --------------------------------------- | ----------------------------------------------- | ------------- |
  | 🟡×🟡        | el flake era de producción, no del test | reproducir 5 corridas paralelas antes de aislar | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 0.

### Task 5: FIND-1096 - rotación del audit

- **Verificación real:** `record()` calcula `prev_entry_hash` antes de `rotate_locked`: una entrada
  puede quedar fuera de cadena tras rotar.
- **Medición:** `cargo test -p vantadb --lib audit` → el test de rotación existente.
- **Gate Justificación:** la cadena Merkle del audit es la garantía de integridad; un hueco en la
  rotación la invalida.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** tocar el orden rompe la cadena histórica verificable
- **Pre-mortem:** se corrige el orden pero los logs ya rotados dejan de verificar.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** security-and-hardening, test-driven-development
- **MCP:** campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                             | Respuesta (mitigación)                  | Trigger / Due |
  | ------------ | ---------------------------------- | --------------------------------------- | ------------- |
  | 🟡×🔴        | logs históricos dejan de verificar | test con log pre-rotación antes del fix | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 1, zona de audit exclusiva (`src/audit.rs`).

### Task 6: FIND-1066 - tope de la cola de cuarentena

- **Verificación real:** la cola de cuarentena no tiene tope ni retención y `purge_expired` la
  salta.
- **Medición:** búsqueda del tope en el código de cuarentena → ausente.
- **Gate Justificación:** memoria no acotada en un sistema de memoria es un defecto, no una
  preferencia.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** el tope descarta registros que debían retenerse
- **Pre-mortem:** se pone un cap arbitrario que pierde datos bajo carga real.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (tamaño del cap) · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** performance-optimization, test-driven-development
- **MCP:** campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                          | Respuesta (mitigación)                       | Trigger / Due |
  | ------------ | ------------------------------- | -------------------------------------------- | ------------- |
  | 🟡×🟡        | el cap pierde cuarentena válida | retener por antigüedad con test de retención | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 1.

### Task 7: FIND-1097 - timeout del perfil audit

- **Verificación real:** el perfil `audit` de nextest corta a 180 s y `self_index` tarda 365-820 s.
- **Medición:** `.config/nextest.toml` → `slow-timeout` del perfil; duración de `self_index` medida
  en las campañas.
- **Gate Justificación:** un test correcto que el runner mata es un falso rojo permanente.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** subir el timeout esconde un test colgado de verdad
- **Pre-mortem:** se sube el timeout y `self_index` sigue sin caber en CI.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita · ⬇️ 1 step pendiente
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** ci-cd-and-automation
- **MCP:** campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                       | Respuesta (mitigación)      | Trigger / Due |
  | ------------ | ---------------------------- | --------------------------- | ------------- |
  | 🟡×🟡        | timeout tapando un hang real | timeout por test, no global | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 1. Config de runner, sin código de producto.

### Task 8: FIND-1098 - aristas implements/extends

- **Verificación real:** el grafo no emite aristas de herencia; `code_implementations` no puede
  responder sin ellas.
- **Medición:** `rg -n 'implements|extends' vantadb-code/src` → sin emisión de aristas.
- **Gate Justificación:** sin esas aristas la tool `code_implementations` es letra muerta.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** inferir herencia donde no la hay (falsos positivos)
- **Pre-mortem:** se emiten aristas desde comentarios y el grafo miente.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** test-driven-development, doubt-driven-development
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                         | Respuesta (mitigación)                                         | Trigger / Due |
  | ------------ | ------------------------------ | -------------------------------------------------------------- | ------------- |
  | 🟡×🟡        | aristas inventadas desde texto | solo desde el AST, con evidencia por arista (patrón FIND-1075) | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 2, después de la medición de FIND-299.

### Task 9: FIND-299 - MGR-22 restante v1 (re-medición)

- **Verificación real:** la fila pide tree-sitter multi-idioma + watcher + scene; la campaña
  2026-12-10 entregó lenguajes (FIND-1068), watcher (FIND-1073) y scene (FIND-1078/1085).
- **Medición:** `rg -n 'code_watch|repo-map|tree-sitter' vantadb-code/src vantadb-mcp/src` contra
  HEAD antes de implementar.
- **Gate Justificación:** ejecutar un lote sin re-medir repite trabajo ya hecho (decisión del owner
  2026-12-12).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** reimplementar lo que ya existe
- **Pre-mortem:** se declara SKIP sin haber medido el remanente.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** codebase-design, test-driven-development
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo             | Respuesta (mitigación)                                   | Trigger / Due |
  | ------------ | ------------------ | -------------------------------------------------------- | ------------- |
  | 🟡×🟡        | SKIP injustificado | la medición queda en el task file con comandos y salidas | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 2. Si el remanente es real, se implementa; si no, se cierra con la medición como
  evidencia.

### Task 10: MGR-24 - PI-3 trazabilidad bugfix y minería

- **Verificación real:** PI-3 pide trazabilidad bug→fix y minería de patrones de ingeniería.
- **Medición:** `rg -n 'PI-3|TODO' docs/dev/Backlog.md vantadb-mcp/src` antes de implementar.
- **Gate Justificación:** fila del lote del owner; se acota por re-medición igual que FIND-299.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** alcance abierto sin cota
- **Pre-mortem:** se construye una herramienta de minería que nadie usa.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 2 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** codebase-design
- **MCP:** codegraph_codegraph_explore

  **Risk Register:**

  | Prob×Impacto | Riesgo           | Respuesta (mitigación)                            | Trigger / Due |
  | ------------ | ---------------- | ------------------------------------------------- | ------------- |
  | 🟡×🟡        | alcance sin cota | contracto verificable antes de codificar (Gate D) | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 3. Si la re-medición muestra que ya existe, se cierra con evidencia.

### Task 11: FIND-1102 - fase 2 del facade async

- **Verificación real:** `Client` (ADR-0069) delega 12 métodos comunes; grafo/sistema/wiki van por
  `db.wasm`/`db.native`.
- **Medición:** `rg -c '^  async ' vantadb-ts/src/client.ts` → 12 ·
  `node dev-tools/check-bindings-parity.mjs` → ts 76.
- **Gate Justificación:** es la deuda declarada al cerrar JS-02; sin ella el escape hatch es el
  contrato real.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** duplicar firmas que divergen entre backends
- **Pre-mortem:** se delega un método cuyo shape difiere entre backends y el test de contrato pasa
  por casualidad.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** api-and-interface-design, test-driven-development
- **MCP:** campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                            | Respuesta (mitigación)                                                 | Trigger / Due |
  | ------------ | --------------------------------- | ---------------------------------------------------------------------- | ------------- |
  | 🟡×🟡        | shapes divergentes entre backends | el test de contrato corre el método en ambos antes de declararlo común | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 4. Grepo/sistema/wiki; lo que no tenga shape común queda en el escape hatch con
  `NOT_SUPPORTED` documentado.

### Task 12: FIND-1101 - layout vantadb/{ts,wasm,native}

- **Verificación real:** el paquete publicado se llama `vantadb` pero su manifiesto vive en
  `vantadb-ts/` y los runtimes en directorios hermanos.
- **Medición:** `Get-ChildItem -Directory -Filter 'vantadb-*'` → 3 directorios hermanos; rename toca
  workflows, scripts, docs y deps `file:`.
- **Gate Justificación:** es el ordenamiento que el owner pidió evaluar; va último, con todo lo
  demás verde, para que un rojo sea atribuible.
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** romper CI/release por un path olvidado · romper installs locales cacheados
- **Pre-mortem:** un workflow sigue apuntando a `vantadb/ts` viejo y el release publica un tarball
  vacío.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (superficie real del rename) · ⬇️ 4 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release gated (todo verde antes de cualquier publish)
- **Skills (SDP, revisar al ejecutar):** git-workflow-and-versioning, shipping-and-launch,
  incremental-implementation
- **MCP:** campaign_verify_cmd · codegraph_codegraph_explore

  **Risk Register:**

  | Prob×Impacto | Riesgo                            | Respuesta (mitigación)                                                                               | Trigger / Due |
  | ------------ | --------------------------------- | ---------------------------------------------------------------------------------------------------- | ------------- |
  | 🟠×🔴        | paths olvidados rompen el release | `rg -l 'vantadb-ts\|vantadb-wasm\|vantadb-node'` exhaustivo antes del move + gates completos después | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** Wave 5 (última). Si el coste medido supera el appetite, se para y se renegocia con el
  owner.

```text
=== RECITATION FIND-1081 ===
Campaign ID: 4e099ca4-0972-46fa-8816-e856c272053f
Objetivo activo: FIND-1081: docs y catalogo MCP desactualizados
Estado: completed
Última acción: code_watch agregado a la familia code del catalogo (95->96 contado) y MCP.md actualizado al conteo derivado; cargo test --lib 63 passed; check-docs all clear; check-links 0
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: parseo del literal -> code_watch presente True, total 96; cargo test --lib (vantadb-mcp) -> 63 passed; check-docs -> all clear
evidencia:
  - claim: el catalogo servido lista code_watch; evidencia: salida del parser sobre get_tools_catalog_json; confianza: alta
  - claim: el total_tools sigue derivado; evidencia: tools_catalog() cuenta las familias (sin literal); confianza: alta
artefactos: vantadb-mcp/src/handlers/resources.rs, docs/api/MCP.md
invariantes: total_tools derivado de las familias; required coincide con el schema real
deuda: review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1099 ===
Campaign ID: 88d9260a-2bd3-415d-80af-53217b4758bb
Objetivo activo: FIND-1099: validacion de path compartida en wiki.rs
Estado: completed
Última acción: wiki_ingest usa validate_index_root del core (sin ParentDir local); test nuevo de refusos; wiki_tests 10 passed + wiki_async_ingest 3 passed; fmt 0
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test --test wiki_tests (10 passed) + --test wiki_async_ingest (3 passed) + cargo fmt --check (0)
evidencia:
  - claim: una sola copia del guard; evidencia: rg ParentDir en wiki.rs -> 0; confianza: alta
  - claim: las refusos se conservan; evidencia: test_wiki_ingest_rejects_unsafe_roots_via_shared_validator; confianza: alta
artefactos: vantadb-mcp/src/wiki.rs, vantadb-mcp/tests/wiki_tests.rs
invariantes: traversal/vacio/no-directorio siguen rechazados con mensaje accionable
deuda: review P2-01 no ejecutado (limite del proveedor); flake memory_scheduler observado es FIND-1100
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1048 ===
Campaign ID: b0fd99d1-5617-4874-8d4e-45f2e255fffb
Objetivo activo: FIND-1048: adapters con el nombre canonico vantadb
Estado: completed
Última acción: 12 imports migrados a `import vantadb as vanta` (8 adapters + test); rg import vantadb_py = 0; AST OK en 53 ficheros de integrations
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: rg -c 'import vantadb_py' integrations -> 0; python ast.parse sobre integrations/**/*.py -> OK (53)
evidencia:
  - claim: ningun adapter importa el alias deprecado; evidencia: grep exhaustivo antes/despues; confianza: alta
  - claim: el paquete canonico expone la superficie completa; evidencia: vantadb/__init__.py re-exporta todo con warning suprimido; confianza: alta
artefactos: integrations/{vantadb_shared,letta,mem0,haystack,dspy,llamaindex,crewai,langchain}/ (12 ficheros)
invariantes: el alias vantadb_py sigue existiendo hasta 1.0.0; sin DeprecationWarning al importar los adapters
deuda: review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1100 ===
Campaign ID: 6d6376de-f3a3-4070-ba8f-3e33f878557b
Objetivo activo: FIND-1100: flake de memory_scheduler bajo corrida paralela
Estado: completed
Última acción: ENV_LOCK local en el test que muta VANTADB_SCHEDULER_INTERVAL_MS (std::env es global y los tests corren en paralelo); 5/5 aisladas y 3/3 completas verdes; fmt 0
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test -p vanta-memory --lib scheduler x5 -> exit 0; cargo test -p vanta-memory --lib x3 -> 455 passed; cargo fmt --check -> 0
evidencia:
  - claim: el flake era la carrera sobre la env var compartida; evidencia: reproducido 1 vez en FIND-1099 y 5+3 corridas verdes tras el lock; confianza: alta
  - claim: el nombre citado en la fila ya no existe; evidencia: grep scheduler_tick -> 0 en HEAD; confianza: alta
artefactos: vanta-memory/src/services/scheduler.rs
invariantes: la semantica R-5 del test no cambia; el resto de la suite sigue en paralelo
deuda: review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1096 ===
Campaign ID: 0ffdf566-0a9a-4c54-8119-c66662d79429
Objetivo activo: FIND-1096: la rotacion del audit rompe la cadena Merkle
Estado: completed
Última acción: record() rota antes de encadenar (la entrada cita GENESIS en el segmento nuevo); test test_merkle_chain_survives_rotation; suite audit 51 passed; fmt 0
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test -p vantadb --lib audit::tests::test_merkle_chain_survives_rotation -> 1 passed; cargo test -p vantadb --lib audit -> 51 passed; cargo fmt --check -> 0
evidencia:
  - claim: la primera entrada tras rotar cita GENESIS y su segmento verifica; evidencia: test nuevo verde (RED antes del fix); confianza: alta
  - claim: la cadena historica no se rompe mas; evidencia: suite audit completa 51 passed; confianza: alta
artefactos: src/audit.rs
invariantes: sin lineas rotas; head en memoria = ultimo escrito; verificacion por fichero intacta
deuda: review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1066 ===
Campaign ID: 28dede67-b56e-4c7c-acdd-a3bf6b35256c
Objetivo activo: FIND-1066: tope y metricas de la cola de cuarentena
Estado: completed
Última acción: max_quarantined_records (None por defecto) enforceado en los puntos de entrada a cuarentena de put/put_batch/quarantine_apply con tally por lote; gauges vivos en operational_metrics; tests de cap y de conteos verdes; clippy/fmt limpios; golden +6 aditivo
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test -p vantadb --test quarantine_containment -> 31 passed; --lib quarantine_counts_reports -> 1 passed; --test sdk_serialization -> 28 passed; clippy -D warnings limpio; public_api regen PASS (+6)
evidencia:
  - claim: la entrada nueva se rechaza al llenar el cupo y el batch no deja parciales; evidencia: 3 tests de cap verdes tras mover el check de admision al punto de entrada; confianza: alta
  - claim: sin cap no cambia nada; evidencia: check cortocircuita en None + test disabled_by_default; confianza: alta
artefactos: src/config.rs, src/sdk/api/memory.rs, src/sdk/api/admin.rs, src/sdk/types.rs, src/sdk/serialization/conversions.rs, tests/quarantine_containment.rs, tests/api/public-api.txt, docs/user/operations/CONFIGURATION.md
invariantes: re-sellado sticky nunca capado; purge sigue saltando cuarentena; default sin cambio
deuda: conteo depende del indice escalar (ponytail en codigo); import no enforceado; review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1097 ===
Campaign ID: aec36d6a-7578-4f9f-9090-7d770aebdfed
Objetivo activo: FIND-1097: self_index no cabe en el timeout del perfil audit
Estado: completed
Última acción: Override por test en nextest.toml (240s x5) + vantadb-code en la lane Linux audit de ci-rust; verificado: cargo nextest run --profile audit -p vantadb-code -> 1 passed en 705s
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo nextest run --profile audit -p vantadb-code -E test(self_index_end_to_end) -> 1 passed (705.022s, slow); list selecciona el test; harness 13/13
evidencia:
  - claim: el E2E ya no muere a los 180s y corre en CI; evidencia: corrida real bajo el perfil audit + -p vantadb-code en la lane test; confianza: alta
  - claim: el techo cubre la varianza medida; evidencia: 705s local < 1200s de techo; confianza: alta
artefactos: .config/nextest.toml, .github/workflows/ci-rust.yml
invariantes: techo global de 180s intacto para el resto; override solo por nombre de test
deuda: review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1098 ===
Campaign ID: 465d6af0-c71e-416a-91da-c10b03d00c46
Objetivo activo: FIND-1098: aristas implements/extends y tool code_implementations
Estado: completed
Última acción: Colectores de herencia (Rust impl/super-traits, TS extends/implements, Py bases) + traits como simbolos + resolucion unico-o-nada con evidencia + tool code_implementations absorbed; vantadb-code lib 121 passed, code_index_tests 43 passed, conteos MCP actualizados (87 listadas intactas)
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo test -p vantadb-code --lib -> 121 passed; cargo test -p vantadb-mcp --test code_index_tests -> 43 passed; clippy -D warnings limpio; fmt 0; check-docs all clear
evidencia:
  - claim: las declaraciones reales producen aristas con evidencia y las ambiguas ninguna; evidencia: 6 tests nuevos de herencia + 2 de tool, verdes; confianza: alta
  - claim: la tool responde en las 4 direcciones; evidencia: test forwarding Foo->traits y reverse Greet->{Foo,Friendly}; confianza: alta
artefactos: vantadb-code/src/{chunker,lib}.rs, vantadb-mcp/src/code.rs, vantadb-mcp/src/handlers/tools.rs, vantadb-mcp/tests/{code_index_tests,mcp_tests}.rs, docs/api/MCP.md
invariantes: unico-o-nada (sin aristas inventadas); ownership sin duplicados; conteos contratados 87/96 intactos
deuda: code_implementations fuera del catalogo (espejo de code_cycles); review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-299 ===
Campaign ID: 6739dc85-271b-4d18-b284-7c4007c51634
Objetivo activo: FIND-299: MGR-22 restante v1 (re-medicion y cierre)
Estado: completed
Última acción: Re-medicion completa contra HEAD: los 4 slices del roadmap 3.7 estan entregados (tree-sitter 5 gramaticas, code_watch+hook+watcher, scene repo-map con stack/comandos/owners, PageRank+budget, code_files) y FIND-300/FIND-120 cerradas; cierre sin codigo
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: tabla de evidencia por slice con comandos sobre HEAD (grammar() chunker.rs:26-42, secciones repo_map.rs:121-130, hook presente, page_rank/budget_for/code_files presentes)
evidencia:
  - claim: no queda trabajo implementable bajo la fila; evidencia: cada item del roadmap 3.7 verificado o cerrado en fila hermana; confianza: alta
artefactos: docs/dev/tasks/FIND-299.md (tabla de evidencia)
invariantes: ninguna superficie cambia (cierre sin codigo)
deuda: review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION MGR-24 ===
Campaign ID: 7aaecc97-4a6f-438e-ae96-5951f4bfa957
Objetivo activo: MGR-24: PI-3 trazabilidad bug-fix + mineria de patrones (cierre)
Estado: completed
Última acción: Spec restaurada desde 542b352a0 + addendum S8 con re-medicion contra HEAD y evaluacion LinkFormer/LinkAnchor/KGCompass/EALink; MGR-23 queda abierta aparte; docs gates verdes
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: spec en arbol (132 lineas restauradas + addendum); check-docs all clear; check-links 0; estado medido (bugfix tools en skills.rs:203, sin linker en src/)
evidencia:
  - claim: el diseno S3 esta en el arbol con su cierre; evidencia: docs/dev/research/mgr-23-24-memoria-proyecto.md S8; confianza: alta
  - claim: tested_by y bugfix ya existen (parcial del diseno); evidencia: FIND-1077 + tools en skills.rs; confianza: alta
artefactos: docs/dev/research/mgr-23-24-memoria-proyecto.md
invariantes: MGR-23 sigue abierta; sin codigo nuevo
deuda: implementacion del linker = plan nuevo (orden en S8.3); review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION FIND-1102 ===
Campaign ID: e8f145cb-684f-4e7f-8b57-b5108a0a095c
Objetivo activo: FIND-1102: fase 2 del facade async (superficie comun completa)
Estado: completed
Última acción: Delegacion de la interseccion completa (memoria/grafo basico/sistema/export-import) + searchVector en el wrapper nativo + backend-especificos con NOT_SUPPORTED; 6 exclusiones por shape divergente documentadas; vitest 506 passed, smokes verdes, parity sin deriva
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cd vantadb-ts && npx tsc --noEmit -> 0; npx vitest run -> 506 passed; eslint 0; smoke-pack PASSED; smoke-browser PASSED; parity ok (68/56/76)
evidencia:
  - claim: el mismo codigo async corre en ambos backends mas alla de memoria; evidencia: tests de contrato 16 passed (grafo, explain, searchVector, gates NOT_SUPPORTED); confianza: alta
  - claim: el bundle de navegador sigue sin loader; evidencia: smoke-browser PASSED con el facade crecido; confianza: alta
artefactos: vantadb-ts/src/{client,native}.ts, vantadb-ts/src/__tests__/client-contract.test.ts, vantadb-ts/scripts/smoke-pack.mjs, docs/api/TS_SDK.md
invariantes: NOT_SUPPORTED accionable; sin loader en browser; alias deprecados vivos
deuda: 6 metodos por shape divergente solo via escape hatches (declarado); review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

~~~text
=== RECITATION FIND-1101 ===
Campaign ID: 79b57d37-4f55-4971-ad2b-81b76d99535b
Objetivo activo: FIND-1101: layout vantadb/{ts,wasm,native} del monorepo JS
Estado: completed
Última acción: Move completo ejecutado (222 ficheros): paths, profundidades relativas, regex corruptos y junctions regeneradas; colaterales sanados (gate rename-blind, superficie vantadb-code declarada, ejemplos async). Suites ts 506 / native 89 / examples 7 verdes, pack+publint+smokes verdes, harness 13/13
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo metadata (workspace+native) 0; tsc 0; vitest ts 506 passed; native 89 passed; examples 7 passed; npm pack 5.5MB; publint 0; smoke-pack/browser PASSED; cargo check code/mcp/wasm/native 0; fmt 0; parity ok; check-docs all clear; check-links 0; harness 13/13; sync 21 OK; verify-surface OK
evidencia:
  - claim: el paquete se construye y empaqueta igual desde la ruta nueva; evidencia: pack+smokes verdes desde vantadb/ts; confianza: alta
  - claim: la unica falla restante es preexistente; evidencia: verify_changed docs-coverage con 0 menciones ya en HEAD (config 4 items, AdmissionRejected, skills mirror); confianza: alta
artefactos: vantadb/{ts,wasm,native}/ (move), Cargo.toml, .github/workflows/*, scripts/docs/*, dev-tools/check-harness-contract.mjs, examples/typescript/*
invariantes: artefacto npm sin cambio; nombres de paquete intactos; historico de docs no reescrito
deuda: package-stats.json snapshot viejo hasta su regen; review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa: 
=== END RECITATION ===
~~~
