---
title: "Plan de ejecución: backlog de código rápido II (10 tareas ≤2h)"
kind: plan
status: active
description: "Diez tareas de código de hasta 2 h del Backlog: harness y hooks, versionado, CLI, tipos TS y CI. Lote del usuario: todas se ejecutan."
---

# Plan de Ejecución: backlog de código rápido II (10 tareas ≤2h)

> **Inicio:** 2026-12-13
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-13) — filas `FIND-949`, `FIND-958`, `FIND-946`, `FIND-1038`, `FIND-947`, `FIND-959`, `FIND-942`, `FIND-944`, `FIND-790`, `FIND-1024` de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` — **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → base ci-cd-and-automation, doubt-driven-development, campaign-executor, progreso; cargadas además brainstorming, writing-plans, planning-and-task-breakdown, spec-driven-development, idea-refine, documentation-skill

> **Regla del lote (H-05):** el lote lo listó el usuario — cada fila es ✅ DO o un
> prerequisito declarado. Ningún DEFER/SKIP sin `Pregunta:` + `Respuesta:` literales
> del owner en la fila. Sin `SPEC.md` en el repo y con los contratos ya definidos en
> cada fila (incl. el modo `--against-tag` de FIND-946, que avisa y no falla): no se
> genera spec nueva; las 3 incógnitas menores quedan como uphill abajo.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 10 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 3 incógnitas abiertas · ⬇️ downhill = 10 tareas (steps por definir en DISCOVERY de cada task file)

**Waves:** 0 = harness, hooks, scripts de versión y packaging (zonas disjuntas) · 1 = CLI Rust, CI de certificación y tipos TS. Sin dependencias entre tareas: el orden de waves respeta el orden del lote y la regla de ≤1 escritor por fichero compartido y ≤1 por workflow.

**Checkpoints:** tras wave 0 → contratos `rg` de cada fila + sintaxis de hooks/scripts; tras wave 1 → tests afectados (`cargo nextest` acotado, `tsc --noEmit`) y `dev-tools/verify_changed.ps1` antes de cerrar el plan.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-949 | 0 | `docs/api/MCP.md`, `vantadb-mcp/src/handlers/tools.rs` | — | los totales derivados de MCP.md coinciden con el conteo de profile_allowed_tools y absorbed_canonical | `docs/dev/tasks/FIND-949.md` | max 1h | 🟡 30min | 🟡 | 🟦 | ⬜ PENDING |
| FIND-958 | 0 | `.githooks/pre-push` | — | rg de sync-workspace-version --check en .githooks/pre-push con match | `docs/dev/tasks/FIND-958.md` | max 1h | 🟡 30min | 🟠 | 🟦 | ⬜ PENDING |
| FIND-946 | 0 | `scripts/docs/check-cli-commands.mjs` | — | el modo --against-tag avisa sin fallar cuando un comando documentado no existe en el último tag | `docs/dev/tasks/FIND-946.md` | max 1h | 🟡 30-60min | 🟡 | 🟨 | ⬜ PENDING |
| FIND-1038 | 0 | `Cargo.lock` | — | serde_json en Cargo.lock al menos 1.0.157 y cargo deny check verde | `docs/dev/tasks/FIND-1038.md` | max 1h | 🟢 1h | 🟠 | 🟦 | ⬜ PENDING |
| FIND-947 | 0 | `Formula/vantadb.rb`, `packaging/homebrew/vantadb.rb` | — | una sola fórmula Homebrew tracked para el producto | `docs/dev/tasks/FIND-947.md` | max 1h | 🟡 1h | 🟡 | 🟦 | ⬜ PENDING |
| FIND-959 | 0 | `scripts/docs/sync-workspace-version.mjs`, locks standalone | — | sync-workspace-version --check cubre los Cargo.lock standalone tras un bump | `docs/dev/tasks/FIND-959.md` | max 1h | 🟡 1h | 🟠 | 🟨 | ⬜ PENDING |
| FIND-942 | 0 | `.githooks/pre-commit` | — | pre-commit sin fmt de árbol completo, fmt acotado a lo stageado | `docs/dev/tasks/FIND-942.md` | 1d | 🟡 1-2h | 🟠 | 🟦 | ⬜ PENDING |
| FIND-944 | 1 | `src/cli_handlers/mcp_init.rs` | — | la resolución de opencode devuelve la ruta real del cliente con tests verdes | `docs/dev/tasks/FIND-944.md` | 1d | 🟡 1-2h | 🟠 | 🟦 | ⬜ PENDING |
| FIND-790 | 1 | `.github/workflows/certification.yml` | — | los jobs afectados dejan log o artefacto ante fallo | `docs/dev/tasks/FIND-790.md` | 1d | 🟢 1-2h | 🟡 | 🟧 | ⬜ PENDING |
| FIND-1024 | 1 | `vantadb/ts/src/types.ts`, mapeo nativo TS | — | fields tipado acorde al cable real y tsc --noEmit verde | `docs/dev/tasks/FIND-1024.md` | 1d | 🟡 2h | 🟡 | 🟨 | ⬜ PENDING |

### Task 1: FIND-949 — la aritmética del catálogo MCP no cuadra

- **Verificación real:** ✅ CÓDIGO-REAL — `docs/api/MCP.md:261,283,399` afirma 6 `brain`-exclusive; la fila contó 5 sobre `profile_allowed_tools`/`absorbed_canonical`; `tools.rs:1449` dice 86 listed y su propio test en `:5602` espera 87 (inconsistencia interna viva).
- **Medición:** `rg -n 'brain.*exclusive' docs/api/MCP.md` → 3 hits con `6 brain-exclusive` · `rg -n 'Full profile' vantadb-mcp/src/handlers/tools.rs` → `:1449` 86 listed, `:5602` test espera 87 (2026-12-13)
- **Gate Justificación:** divergencia confirmada contra HEAD; fix acotado a derivados + literal. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (un catálogo cuyos totales no cuadran es la puerta de entrada del cliente) · appetite alcanza · es ahora (ola 0, 30 min).
- **Top 3 riesgos:** 1. corregir literales sin derivar de la fuente y volver a driftear · 2. tocar el conteo que alimenta a `listed_tool_count` · 3. la fila desactualizada corrige contra números ya cambiados.
- **Pre-mortem:** se parchean los números de hoy y el próximo tool vuelve a descuadrar; se corrige contra el conteo viejo de la fila en vez de recontar en DISCOVERY.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A (sin publish)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | parchear literales que vuelven a driftear | derivar de la misma fuente que `listed_tool_count` o citar sin totales (contrato de la fila) | DISCOVERY de la tarea |
  | 🟢×🟡 | recontar con el estado viejo de la fila | recontar en DISCOVERY sobre el HEAD actual | DISCOVERY de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 2: FIND-958 — sync-workspace-version --check también en el pre-push

- **Verificación real:** ✅ CÓDIGO-REAL — el gate existe en CI (`.github/workflows/docs-gates.yml:359`) y el pre-push local no lo incluye (0 hits); la fila trae la medición del PR #295 (10 rojos por la misma causa).
- **Medición:** `rg -n 'sync-workspace-version' .githooks/pre-push` → exit 1, sin matches · `rg -n 'sync-workspace-version.mjs --check' .github/workflows/docs-gates.yml` → `:359` (2026-12-13)
- **Gate Justificación:** hueco local confirmado; fix = una invocación en el hook con el mismo mensaje de arreglo que CI. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (el desfase se caza local o revienta 10 checks en CI) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. el hook se vuelve lento y se saltea · 2. el mensaje local no dice cómo arreglar · 3. duplicar la lógica en vez de invocar el script único.
- **Pre-mortem:** el pre-push corre el check pero con cwd distinto y falla siempre; o el hook queda tan lento que el equipo lo desactiva.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | check lento en cada push | invocar el `--check` existente (medido rápido) sin pasos nuevos | DISCOVERY de la tarea |
  | 🟢×🟡 | cwd del hook rompe rutas relativas | anclar al root del repo como hace el resto del hook | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 3: FIND-946 — Gate 1 contra el tag publicado, no contra el árbol

- **Verificación real:** ✅ CÓDIGO-REAL — el script valida contra `HEAD`; la fila reprodujo que `vanta-cli mcp init` no existe en `v0.9.0` y el gate lo aprueba igual. Sin modo `--against-tag` hoy.
- **Medición:** `rg -n 'against-tag' scripts/docs/check-cli-commands.mjs` → exit 1, sin matches (2026-12-13)
- **Gate Justificación:** gap confirmado y acotado al script del gate; contrato de la fila: modo que avisa y no falla. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (aprobar comandos no publicables es el defecto que el gate vino a cerrar) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. el modo nuevo falla en vez de avisar y bloquea docs válidos · 2. resolver el tag equivocado (último release vs HEAD) · 3. duplicar la extracción de comandos en vez de reusar la del gate.
- **Pre-mortem:** `--against-tag` marca como ausentes los comandos que el tag sí tiene por una extracción distinta; el aviso se ignora porque sale como error.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | extracción divergente marca falsos ausentes | reusar la misma extracción del gate sobre el árbol del tag | DISCOVERY de la tarea |
  | 🟢×🔴 | el modo avisa pero sale con exit 1 | contrato explícito: aviso con exit 0, probado con el caso `mcp init` | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 4: FIND-1038 — bump de serde_json fuera de las versiones con RUSTSEC

- **Verificación real:** ✅ CÓDIGO-REAL — `Cargo.lock:4396-4397` fija `serde_json 1.0.154`; la fila cita RUSTSEC-2026-0650 y RUSTSEC-2026-0649 con fix a ≥1.0.157.
- **Medición:** `rg -n -A1 'name = "serde_json"' Cargo.lock` → `4396:name = "serde_json"` + `4397-version = "1.0.154"` (2026-12-13)
- **Gate Justificación:** vulnerabilidad confirmada en el lock; fix mecánico de una dependencia. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (DoS por JSON anidado en el servidor HTTP) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. `cargo update -p serde_json` arrastra cambios de otros paquetes · 2. el bump exige subir crates dependientes · 3. `cargo deny` marca otro advisory no relacionado.
- **Pre-mortem:** el update mueve medio grafo y rompe un build pinneado `--locked` en otra lane; el advisory persiste por un lock standalone no tocado.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A (el bump viaja en el próximo release normal)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | update arrastra paquetes no relacionados | `cargo update -p serde_json` acotado y diff del lock revisado línea a línea | DISCOVERY de la tarea |
  | 🟢×🟡 | `cargo deny` expone otro advisory | distinguirlo en el reporte; no mezclar fixes | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 5: FIND-947 — una sola fórmula Homebrew para el producto

- **Verificación real:** ✅ CÓDIGO-REAL — ambas fórmulas están tracked hoy (`git ls-files` las lista a las dos); la fila registra que ya no driftean en silencio gracias al Gate 2, pero siguen siendo dos fuentes de verdad.
- **Medición:** `git ls-files Formula/vantadb.rb packaging/homebrew/vantadb.rb` → ambas rutas listadas (2026-12-13)
- **Gate Justificación:** duplicación confirmada; contrato de la fila: una sola fórmula o symlink y la otra eliminada con nota de canónica. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (dos fuentes ya divergieron una vez y fue un P0) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. elegir la fórmula equivocada como canónica y romper el tap · 2. dejar referencias colgadas en CI o docs · 3. el symlink no sobrevive en Windows.
- **Pre-mortem:** se elimina la que el tap sirve en la práctica y `brew install` queda roto; queda una referencia en un workflow apuntando al path muerto.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (cuál es la canónica) · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | eliminar la fórmula que sirve el tap | confirmar en DISCOVERY cuál referencian el tap y el gate de packaging | DISCOVERY de la tarea |
  | 🟢×🟡 | referencias al path eliminado | `rg` del path viejo en todo el repo antes del commit | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 6: FIND-959 — el sync de versión cubre los Cargo.lock standalone

- **Verificación real:** ✅ CÓDIGO-REAL — el script sincroniza manifiestos y no menciona ningún lock (0 hits); los locks de `providers/openai` y `vantadb/native` existen en disco y CI los compila con `--locked`.
- **Medición:** `rg -n 'Cargo\.lock' scripts/docs/sync-workspace-version.mjs` → exit 1, sin matches · locks standalone presentes en disco (2026-12-13)
- **Gate Justificación:** hueco confirmado con medición del PR #295 en la fila (7 rojos por esta causa); fix acotado al script. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (bump a mano deja required rojos) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. regenerar locks cambia versiones de terceros más allá del bump · 2. un lock standalone no se puede regenerar sin red o toolchain · 3. el `--check` nuevo falla por locks ajenos al bump.
- **Pre-mortem:** al extender el sync, los locks se regeneran a latest y el diff mezcla el bump con upgrades no pedidos; un crate sin red en CI no resuelve.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | regeneración que sube versiones de terceros | actualizar solo la versión del crate propio en cada lock, con diff revisado | DISCOVERY de la tarea |
  | 🟢×🔴 | `--check` rojo en CI por un lock no sincronizable | el check debe fallar con mensaje accionable, nunca silencioso | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 7: FIND-942 — el fmt del pre-commit no juzga el árbol entero

- **Verificación real:** ✅ CÓDIGO-REAL — `.githooks/pre-commit:123` corre `cargo fmt --all -- --check` sobre todo el árbol; el pre-push ya acotó su fmt por fichero/rango (`:509`). La fila mide 6 intentos bloqueados por WIP ajeno sin formatear.
- **Medición:** `rg -n 'cargo fmt --all' .githooks/pre-commit` → `:123 cargo fmt --all -- --check` (2026-12-13)
- **Gate Justificación:** comportamiento confirmado en el hook actual; fix = acotar al rango staged reusando el mecanismo del pre-push. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (ningún carril debería poder bloquear el commit de otro) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. acotar mal y dejar de formatear lo propio · 2. romper el fallback cuando rustfmt no está · 3. divergencia con el mecanismo del pre-push.
- **Pre-mortem:** el filtro por staged deja pasar un fichero renombrado sin formatear; o el hook nuevo falla en la máquina de otro y el commit no sale nunca.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | el filtro staged no detecta renames | derivar la lista de `git diff --cached --name-only` y probarla | DISCOVERY de la tarea |
  | 🟢×🟡 | rustfmt ausente rompe el hook | fallback existente intacto para ese caso | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 8: FIND-944 — mcp init escribe donde OpenCode no lee

- **Verificación real:** ✅ CÓDIGO-REAL — `src/cli_handlers/mcp_init.rs:215` resuelve opencode como `.opencode/opencode.json` relativo al CWD; el test en `:616` asserta esa misma ruta relativa, así que el defecto está fijado por el test.
- **Medición:** `rg -n 'opencode\.json' src/cli_handlers/mcp_init.rs` → `:215 PathBuf::from(".opencode").join("opencode.json")` (2026-12-13)
- **Gate Justificación:** bug confirmado con medición en la fila; contrato: resolver la ruta real por SO o `--project`/`--out` explícito. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (`mcp init` inyecta en un fichero que nadie lee) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. cambiar el default rompe a quien sí usa config de proyecto · 2. HOME vacío reproduce la clase FIND-751 · 3. el test actual fija el comportamiento roto y hay que reescribirlo.
- **Pre-mortem:** la ruta real por SO queda mal en Windows y se escribe en otro sitio igual de equivocado; el fix solo funciona en la máquina del autor.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | HOME vacío genera ruta relativa (clase FIND-751) | cubrir ese camino en el test junto al caso normal | DISCOVERY de la tarea |
  | 🟢×🟡 | usuarios con config de proyecto pierden el default | mantener `--project` como opt-in explícito documentado | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 9: FIND-790 — High density y Light benchmarks fallan sin dejar log

- **Verificación real:** ✅ CÓDIGO-REAL — los jobs existen en `certification.yml:839` (Light benchmarks) y `:950` (High density); la fila registra el run `45800950632` con `log not found` en ambos, sin rastro para diagnosticar.
- **Medición:** `rg -n 'name: (Light benchmarks|High density)' .github/workflows/certification.yml` → `:839`, `:950` (2026-12-13); el `log not found` es la medición de la fila sobre el run citado
- **Gate Justificación:** jobs vivos y fallo sin observabilidad confirmado por la fila; primer paso = diagnóstico, fix = dejar rastro siempre. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (un job ciego bloquea la certificación sin evidencia) · appetite alcanza con diagnóstico primero · es ahora.
- **Top 3 riesgos:** 1. la causa es expiración de logs de GitHub y no del job (otro arreglo) · 2. el job muere antes del primer step y ni el artefacto se produce · 3. el ruido tapa la causa real de fondo.
- **Pre-mortem:** se agrega upload de artefactos y el job sigue muriendo antes de generar nada: el log sigue sin existir y ahora hay dos problemas.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (causa del log not found) · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | la causa es retención de GitHub, no el job | diagnóstico con logs del run antes de tocar el workflow | DISCOVERY de la tarea |
  | 🟢×🔴 | el job muere antes de producir artefacto | step temprano de diagnóstico y artefacto `if: always()` | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

### Task 10: FIND-1024 — fields tipado Record pero el cable es un Map

- **Verificación real:** ✅ CÓDIGO-REAL — `vantadb/ts/src/types.ts:338,343` declara `fields: Record<...>` mientras el `.d.ts` del wasm (`:341`) declara `Map`; la fila midió en runtime que `fields.get("n")` funciona y `Object.keys(fields)` da vacío.
- **Medición:** `rg -n 'fields:' vantadb/ts/src/types.ts vantadb/wasm/src/vantadb_wasm.d.ts` → types.ts Record en `:338,:343`, wasm Map en `:341` (2026-12-13)
- **Gate Justificación:** mentira de tipos confirmada contra el cable; la decisión (Map en ambas o normalizar en el mapeo, por la ruta napi) se cierra en DISCOVERY con evidencia. Lote del usuario.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (la mitad tipada del SDK es inalcanzable tal cual) · appetite alcanza · es ahora.
- **Top 3 riesgos:** 1. tipar Map y romper a quien consume objeto plano por la ruta napi · 2. normalizar en el mapeo y cambiar runtime observable · 3. `importRecords` devuelve el problema en la reescritura (Null convertido en String).
- **Pre-mortem:** se cambia el tipo a Map sin tocar runtime y los consumidores napi quedan mintiendo al revés; o la normalización rompe el roundtrip de records leídos.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 1 incógnita (Map en ambas vs normalizar) · ⬇️ steps en DISCOVERY del task file
- **DoD multi-nivel:** Task ✅ contrato mecánico + tsc · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | la ruta napi devuelve objeto plano y el tipo Map miente al revés | medir ambas rutas en DISCOVERY antes de decidir la forma | DISCOVERY de la tarea |
  | 🟢×🟡 | roundtrip de importRecords corrompe Null | test de ida y vuelta con un record leído por get_node | verify de la tarea |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|

  **Notas:** Branch / Commit / decisiones tomadas durante la ejecución.

## Cierre del plan

Al completar la última tarea, el server escribe `status: completed` — no se cierra a mano. Archivado vía skill `progreso` (Trigger 1 + D2) con su `.budget.json`.

```
/pipeline run docs/dev/plans/2026-12-13-backlog-codigo-rapido-2.md
```
