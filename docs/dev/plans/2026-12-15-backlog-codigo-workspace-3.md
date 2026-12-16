---
title: "Plan de ejecución: backlog de código workspace 3 (20 tareas con Paso 0 verificado)"
kind: plan
status: completed
description: "Tercer lote de 20 tareas de código del workspace, cada una verificada por un subagente de Paso 0 (premisa medida, approach a reusar, relaciones/dependencias, riesgos y verify). 8 waves por solape de ficheros, de más simple a más compleja; todas se ejecutan."
---

# Plan de Ejecución: backlog de código workspace 3 (20 tareas con Paso 0 verificado)

> **Campaign ID:** 60fe2dda-5129-4868-9470-7f7eda21d84b
> **Inicio:** 2026-12-15
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-15) — filas `FIND-1104`, `FIND-173`, `FIND-195`, `FIND-167`, `FIND-283`, `FIND-1042`, `FIND-1049`, `FIND-926`, `FIND-1055`, `FIND-1103`, `FIND-979`, `FIND-759`, `FIND-941`, `FIND-470`, `FIND-211`, `FIND-1062`, `FIND-943`, `FIND-1036`, `FIND-952`, `FIND-1039` de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` · **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → base ci-cd-and-automation, doubt-driven-development, campaign-executor, progreso; skills de la sesión: spec-driven-development, writing-plans, plan-batch
> **Paso 0:** 20/20 tareas verificadas por subagente read-only en tandas de 5 (Regla 10e). Dos filas quedaron fuera por ser decisión del owner (FIND-1063 retries, FIND-1064 MSRV) y se reemplazaron por FIND-1055 y FIND-470.

> **Regla del lote (H-05):** el lote lo listó el usuario con el criterio «nada fuera del
> workspace»: cada fila es ✅ DO, ninguna requiere publicar, cuentas, servicios externos ni
> decisiones de terceros. Ningún DEFER/SKIP sin `Pregunta:` + `Respuesta:` literales del owner
> en la fila. Sin `SPEC.md` en el repo y con los contratos definidos en cada fila (más el
> digest de Paso 0): no se genera spec nueva.

## Norma transversal de referencias (aplica a TODAS las tareas)

Toda tarea de código lee, **antes de actuar**, `.opencode/references/clean-code-clean-architecture.md` (mínimo el **Apéndice V**) y cierra exigiendo `/cleanCA` sobre el scope tocado. Cada tarea carga además las references de su tipo (routing en `skills/plan-batch` y Regla 10e de `task-system/RULES.md`).

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 20 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 0 incógnitas abiertas (Paso 0 resuelto en las 20) · ⬇️ downhill = 20 tareas

**Waves:** 0 = paridad CLI + server de campaña + PII proxy · 1 = gate HARD-07 + BM25 + docs de contrato · 2 = helper de commit + DiskANN + erasure · 3 = barrido unsafe (src/** ancho) + lock de examples · 4 = downstream + required checks + SDK triage · 5 = coverage + clean installs · 6 = binarios required + targets de test · 7 = insert_lock (pesada, sola). Un solo escritor por fichero dentro de una wave.

**Checkpoints:** tras wave 3 → `dev-tools/verify_changed.ps1`; tras wave 6 → suite acotada por crate de cada tarea cerrada; cierre del plan → `dev-tools/verify.ps1`.

> **Nota de disco (2026-12-15):** C: estaba al límite (~7 GB) y un `git log` murió con `No space left on device`. Antes de ejecutar el plan: limpiar artefactos de `target/` y correr una sola lane Rust por wave cuando el espacio libre sea < 10 GB.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-1104 | 0 | `src/cli_handlers/wal.rs` · `src/wal_sharded.rs` · `tests/wal_chain_verify.rs` | — | el CLI de verify usa `resolve_shard_count` y el contrato (nunca 0 shards) queda testeado | `docs/dev/tasks/FIND-1104.md` | 1d | 🟢 1-2h | 🟢 Baja | 🟦 | ✅ COMPLETED |
| FIND-173 | 0 | `.opencode/task-system/mcp/campaign-server.mjs` | — | un spawn fallido se reporta como error con signal/mensaje, nunca como exit `-1` mudo | `docs/dev/tasks/FIND-173.md` | 1d | 🟡 1-2h | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-195 | 0 | `vanta-proxy/src/mem_command.rs` · `src/crypto.rs` | — | `create-skill` redacta el prompt antes de persistirlo y las copias transitorias de clave se zeroizan | `docs/dev/tasks/FIND-195.md` | 1d | 🟢 1h | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-167 | 1 | `.opencode/task-system/mcp/campaign-server.mjs` · `parsers.mjs` | FIND-173 en wave 0 (mismo fichero) | el gate HARD-07 deja trace auditable (modo, contextos, veredicto) y no descarta el resultado del waiver | `docs/dev/tasks/FIND-167.md` | 1d | 🟢 1h | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-283 | 1 | `vanta-memory/src` · `src/text_index.rs` · `src/sdk/serialization/impl_text_index.rs` · `src/sdk/search/lexical.rs` | — | BM25 indexa texto de contenido, no el JSON entero (ruido estructural fuera), con bump de schema y rebuild declarado | `docs/dev/tasks/FIND-283.md` | 3d | 🟢 2-3h | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-1042 | 1 | `docs/api/EMBEDDED_SDK.md` | — | el ejemplo documenta la API real (`SceneNodeWrite` + `set/get/delete/list`, campo `name`), sin símbolos inexistentes | `docs/dev/tasks/FIND-1042.md` | 1d | 🟢 2-3h | 🟠 Alta | 🟦 | ✅ COMPLETED |
| FIND-1049 | 1 | `docs/user/operations/GC_TTL.md` · `docs/user/QUICKSTART.md` · `docs/user/operations/EXPERIMENTAL_FEATURES.md` | — | GC_TTL documenta `Vec<u128>` y las guías distinguen superficie del repo vs artefacto publicado | `docs/dev/tasks/FIND-1049.md` | 1d | 🟢 2-3h | 🟡 Media | 🟦 | ✅ COMPLETED |
| FIND-926 | 2 | `dev-tools/git-commit-isolated.ps1` · `dev-tools/tests/git-commit-isolated.tests.ps1` | — | una expectativa fallida no deja HEAD movido y el mensaje solo dice «rolled back» si el rollback ocurrió | `docs/dev/tasks/FIND-926.md` | 1d | 🟠 2-3h | 🟠 Alta | 🟨 | ✅ COMPLETED |
| FIND-1055 | 2 | `src/index/diskann.rs` | — | un único dueño de las 4 estructuras (actualización atómica) y lecturas concurrentes documentadas | `docs/dev/tasks/FIND-1055.md` | 3d | 🟡 2-3d | 🟢 Baja | 🟧 | ✅ COMPLETED |
| FIND-1103 | 2 | `src/storage/engine/delete.rs` (+ `src/wal.rs` solo si la causa lo exige) | FIND-1035 cerrada (sync del WAL antes del checkpoint) | re-medir primero: el test de erasure queda verde con la causa raíz identificada, no silenciado | `docs/dev/tasks/FIND-1103.md` | 1d | 🟢 2-4h | 🟡 Media | 🟧 | ✅ COMPLETED |
| FIND-759 | 3 | `src/**` (barrido ancho de unsafe) · `Cargo.toml` (lints) | — | cada sitio unsafe tiene veredicto registrado y el lint `undocumented_unsafe_blocks` queda como gate warn | `docs/dev/tasks/FIND-759.md` | 3d | 🟡 4-6h | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-979 | 3 | `scripts/docs/sync-workspace-version.mjs` · `examples/typescript/package-lock.json` | FIND-980 cerrada (check de links ya extendido) | el lock de examples entra al sync con claves filtradas (sin node_modules) y un negativo lo demuestra | `docs/dev/tasks/FIND-979.md` | 1d | 🟡 2-4h | 🟡 Alta | 🟦 | ✅ COMPLETED |
| FIND-941 | 4 | `dev-tools/verify.ps1` | — | el fallo de downstream se atribuye por fichero (drift → SKIP nombrado, veredicto si viaja) reusando los helpers existentes | `docs/dev/tasks/FIND-941.md` | 1d | 🟢 3-5h | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-470 | 4 | `.github/workflows/ci-rust.yml` · `dev-tools/check-harness-contract.mjs` | — | ningún job required queda vacuamente verde por un guard de actor; la exención es por scope medido | `docs/dev/tasks/FIND-470.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-211 | 4 | `vantadb-python/README.md` · `docs/api/PYTHON_SDK.md` | — | los helpers inexistentes quedan wontfix documentado con tabla de mapeo a la API actual | `docs/dev/tasks/FIND-211.md` | 1d | 🟢 1d | 🟡 Media | 🟦 | ✅ COMPLETED |
| FIND-1062 | 5 | `.github/workflows/ci-rust.yml` (job coverage) | FIND-470 en wave 4 (mismo workflow) | el 80 % se gatea sobre el scope que dice (root crate) o se declara el agregado; ninguna cita stale | `docs/dev/tasks/FIND-1062.md` | 1d | 🟡 1-2d | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-943 | 5 | `scripts/verify_clean_installs.py` · `docs/dev/FASE-A.md` | — | la certificación instala el paquete real (wheelhouse offline) y la etiqueta no miente sobre registries | `docs/dev/tasks/FIND-943.md` | 3d | 🟠 1-2d | 🟠 Alta | 🟨 | ✅ COMPLETED |
| FIND-1036 | 6 | `.config/nextest.toml` · `.github/workflows/ci-rust.yml` | FIND-1062 en wave 5 (mismo workflow) | los binarios de durabilidad tienen cobertura required declarada, no solo certificación | `docs/dev/tasks/FIND-1036.md` | 3d | 🟠 2-3d | 🟠 Alta | 🟨 | ✅ COMPLETED |
| FIND-952 | 6 | `Cargo.toml` (`[[test]]`) · `tests/**` | FIND-1036 en wave 6 (Cargo.toml se toca por 1036? no: 1036 es nextest.toml/ci-rust.yml) | los targets de test se consolidan por grupo de features sin unión de features (sin revivir el cuelgue :8080) | `docs/dev/tasks/FIND-952.md` | 3d | 🟡 1-2d | 🟡 Media | 🟧 | ✅ COMPLETED |
| FIND-1039 | 7 | `src/storage/engine/insert.rs` · `src/storage/engine/mod.rs` | FIND-1055 y FIND-1062 cerradas (mismo perfil de compilación/índice) | el tiempo bajo `insert_lock` queda medido y reducido sin sacar el WAL del guard (ERR-010) | `docs/dev/tasks/FIND-1039.md` | 3d | 🟠 3-5d | 🟠 Alta | 🟧 | ✅ COMPLETED |

### Task 1: FIND-1104 - el CLI de verify no usa resolve_shard_count

- **Verificación real:** ✅ CÓDIGO-REAL — `cmd_verify` resuelve shards a mano (`src/cli_handlers/wal.rs:307-311`: `detect_shard_count` → `read_shard_meta` → `unwrap_or(4)` → `.max(1)`), `cmd_salvage` lo duplica (`:188-192`); `rg 'resolve_shard_count' src/cli_handlers/wal.rs` → 0. SDK/MCP sí lo usan (`src/sdk/api/memory.rs:2724`).
- **Medición:** `rg -n 'resolve_shard_count' src/cli_handlers/wal.rs` → 0 hits (esperado 2 tras el fix)
- **Gate Justificación:** divergencia estructural con riesgo concreto de falso verde: `salvage_shard_path` devuelve el base path si `num_shards <= 1` (una resolución que baje a 1 haría que verify camine cero shards y dé exit 0).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (paridad verificable) · appetite 1d alcanza · es ahora (wave 0).
- **Top 3 riesgos:** 1. falso verde con 1 shard · 2. sidecar desincronizado del layout on-disk · 3. `detect_shard_count` devuelve 1 si existe `vanta.wal` base.
- **Pre-mortem:** el test solo siembra un shard único y no cubre la resolución multi-shard; el reemplazo cambia un `unwrap_or(4)` por otro default distinto.
- **Stop conditions:** appetite excedido | rabbit hole (2 verify mismo-error) | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (nextest `wal_chain_verify` + `wal_chain`) · Commit ✅ · Release N/A (sin publish)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟢×🔴 | falso verde con 1 shard | test multi-shard (2 shards, tamper shard1 → exit 1) | verify de la tarea |
  | 🟡×🟡 | sidecar stale | documentar la semántica de resolución en el task file | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Reemplazar ambos bloques por `crate::wal_sharded::resolve_shard_count(&wal_base)` (pub(crate), sin gate de feature) y testear el contrato una vez: layout shardeado → N; solo sidecar → meta; nada → 4; nunca 0.

### Task 2: FIND-173 - campaign_verify_cmd: el exit -1 tapa el error real

- **Verificación real:** ✅ CÓDIGO-REAL con premisa REFUTADA hoy — `campaign-server.mjs:1384` ya usa `execSync(command, {shell: "pwsh"})`; `:1377` inicializa `exitCode = -1` y `:1386` hace `exitCode = e.status ?? -1` → el -1 significa **status null** (spawn fallido o proceso matado), no un exit del script. Reproducción read-only hoy (pwsh 7.6.11, bun 1.3.14, node 26.8.1): `pwsh -NoProfile -File ./scripts/validate-frontier.ps1` vía execSync → **exit 1 con 408 bytes de stdout**, idéntico a la invocación directa. La evidencia histórica apunta a espurio/transitorio (`docs/dev/reports/dora.md:89-93`, lessons archive "retry inmediato pasa").
- **Medición:** `bun -e "execSync('pwsh -NoProfile -File ./scripts/validate-frontier.ps1',{shell:'pwsh'})"` → `EXIT 1 SIG null OUT 408 ERR 0` (hoy; la fila afirmaba -1 mudo)
- **Gate Justificación:** el defecto real y vigente es el enmascaramiento (`status null` → -1 sin diagnóstico), no la invocación.
- **Gate Result:** ✅ DO (alcance re-definido)
- **Shape Up:** problema correcto (diagnóstico del harness) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. cambiar a `execFileSync("pwsh", ["-NoProfile","-Command",...])` altera quoting/parseo · 2. generalizar a `:751`/`:1828` toca sandbox/validate · 3. no romper el branch no-Windows.
- **Pre-mortem:** se "arregla" el exit code fabricando un 0/1 sin propagar signal; el retry existente se desactiva sin querer.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (test de `spawnError` cuando status es null) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | quoting roto al cambiar de shell | smoke pwsh read-only comparando exit de ambas formas | verify |
  | 🟢×🟡 | pwsh ausente | fallback a powershell.exe o mensaje claro | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** En `catchOnce` propagar `signal`/`e.message` y marcar `spawnError` siempre que `status == null` (hoy solo si <500 ms y tras retry, `:1393-1405`), reusando el refund existente. Gate H (`/harness`) obligatorio: el cambio es en `.opencode`.

### Task 3: FIND-195 - create-skill persiste el prompt crudo

- **Verificación real:** ✅ CÓDIGO-REAL (mitad 1) — `vanta-proxy/src/mem_command.rs:146-150` arma `payload = {"session", "prompt": cmd.args}` y `:161` hace `memory.put(input)`; `execute` (`:118`) no recibe `Redactor`/`WriteGuard` y el call site (`vanta-proxy/src/server.rs:418-422`) tampoco lo pasa. El path de turns sí redacta (`vanta-proxy/src/capture.rs:88-110`). Mitad 2 PARCIAL: `Cipher.raw_key/password` son `Zeroizing` (`src/crypto.rs:709,712`, Drop `:214-218`) y el DEK del registry también (`:299`), pero las copias transitorias no (`cipher_from_raw :1035-1039`, `derive_from_password :1042-1054`, `raw_key_bytes :837-846`).
- **Medición:** `rg -n '"create-skill" =>|memory\.put' vanta-proxy/src/mem_command.rs` → `:135`, `:161`; `rg -n 'impl<T: Zeroize> Drop' src/crypto.rs` → `:214`
- **Gate Justificación:** PII directa a disco sin redacción en un comando de escritura; fix acotado con el contrato VER-03 ya existente.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto (privacidad) · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. `[redact]` está disabled por default: el masking solo aplica si el operador lo activa · 2. el test `mem_command.rs:400-402` fija el payload crudo y deberá actualizarse · 3. no sellar el original en el envelope sin decisión.
- **Pre-mortem:** se redacta solo el prompt pero no los args anidados; el guard se pasa pero se ignora.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`cargo test -p vanta-proxy mem_command` + redaction test) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | PII sigue en disco | test con RedactConfig{enabled:true, mode:Mask} y email/AWS key en el prompt | verify |
  | 🟢×🟡 | firma de execute rota | call site único + tests | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Reusar `Redactor::for_write` (`vanta-proxy/src/redact.rs:269`), `WriteGuard` (`capture.rs:31`) y el patrón `Envelope::seal` solo si hubo masking. Crypto: `key.zeroize()` tras `cipher_from_raw` en `derive_from_password` + unit test del Zeroize.

### Task 4: FIND-167 - gate HARD-07 sin trace auditable

- **Verificación real:** ✅ CÓDIGO-REAL — el handler recibe `recitation.review` (`campaign-server.mjs:1098`) pero `updateRecitation` (`parsers.mjs:351-370`) no lo escribe y `parseRecitation` (`:228-237`) tampoco lo lee; el trace `task.completed` lleva solo `{taskId,newState,taskType,traceId}` (`:1311`). El waiver sí queda (`recordReviewWaiver :1251-1258` → `memory/decisions.md`), pero su retorno se descarta (`:1332-1334`) y ambos writes son try/catch mudo. `fromState` se calcula con `parseTasks` (`:1137-1139`) mientras la existencia usa `findTaskById` (`:1141`): plan `### Task 7: HARD-99` → `fromState = null`.
- **Medición:** `rg -c review .opencode/task-system/mcp/parsers.mjs` → 0; `rg -n 'traceEmit\(' .opencode/task-system/mcp/campaign-server.mjs` → 3 eventos en completed
- **Gate Justificación:** un gate de review sin rastro no es auditable; los 3 fixes son locales y con tests herméticos existentes.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. trace sin rotación (`tracer.mjs:45` append sin cota) · 2. `waiver.ref` es prosa libre: no duplicarla en el trace · 3. romper el esquema de la recitation.
- **Pre-mortem:** se agrega el campo al trace pero no se testea; el fromState se corrige solo en un path.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`node --test review-gate.test.mjs`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | trace crece sin cota | truncar contextos (~64 chars) y no duplicar waiver.ref | verify |
  | 🟢×🟡 | esquema roto | campos opcionales (patrón TSYS-09) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix (a) trace con `review:{mode,reviewer,reviewer_context,author_context,verdict}`; (b) `result.waiverRecorded` desde el retorno; (c) `fromState = findTaskById(original, taskId)?.state ?? null`. Tests T6/T7/T8 nuevos.

### Task 5: FIND-283 - BM25 indexa el payload JSON entero

- **Verificación real:** ✅ CÓDIGO-REAL — el payload L1 es el `MemoryRecord` JSON completo (`vanta-memory/src/core/record/l1_writer.rs:11`, `:767`) y eso es lo que indexa BM25 (`src/sdk/serialization/impl_text_index.rs:299-315`); `src/text_index.rs:531-533` tokeniza todo el payload y `:444-486` separa por cualquier no-alfanumérico → se indexan claves y valores JSON (session_key, null, fechas, UUIDs). MEMG-11 ya lo registró como Low aceptado (`docs/dev/tasks/closed/MEMG-11.md:218`).
- **Medición:** `rg -n 'record_terms|posting_put_ops' src/sdk/serialization/impl_text_index.rs` → `:299-315` sobre `current.payload`
- **Gate Justificación:** el ruido estructural diluye el contenido real en el text arm del recall híbrido; hay harness de recall para probarlo.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. cambiar el campo indexado deja postings huérfanos → bump `TEXT_INDEX_SCHEMA_VERSION` (`text_index.rs:17-20`) y rebuild obligatorio (`ensure_text_index_query_ready` falla hasta rebuild) · 2. `text_query` es superficie genérica (server/MCP): no cambiar el default para records no-memory · 3. el payload es fuente de lectura: no se puede encoger.
- **Pre-mortem:** se cambia el default y se rompe la deserialización o el delete de postings (`unique_tokens(payload)` `:1116`); el rebuild masivo no se declara.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`recall_core_hybrid` + text_index/lexical) · Commit ✅ · Release N/A (rebuild documentado)

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | postings huérfanos | bump de schema + rebuild + test de delete | verify |
  | 🟡×🟡 | cambia relevancia | RED: mismo content con distinto ruido → mismo orden BM25 | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** No existe indexación por campo (`fields_to_index` → 0 hits). Approach lazy: proyección opcional de texto por registro (campo nuevo en `MemoryInput`, default = payload para compat) o filtrar ruido JSON en el analyzer. Harness: `vanta-memory/tests/recall_core_hybrid.rs` + `recall.rs:840`.

### Task 6: FIND-1042 - EMBEDDED_SDK.md documenta API inexistente

- **Verificación real:** ✅ CÓDIGO-REAL con matiz REFUTADO — `docs/api/EMBEDDED_SDK.md:289-308` documenta `store.scene_node_set/get/delete/list` (`:294,304,305,308`) y **no existen**; la API real es `SceneNodeStore::{set,get,delete,list}` (`src/entity/scene.rs:92,123,137,156`). `SceneNodePage` sí existe (`scene.rs:49`, re-export `src/entity/mod.rs:38`) — la fila decía que no. Causa: rename `scene_node_*→set/get` + `scene_name→name` en `a7343c456` (2026-09-11) que no tocó el doc.
- **Medición:** `rg -n 'scene_node_' docs/api/EMBEDDED_SDK.md` → `:294,304,305,308`; `rg -n 'pub fn (set|get|delete|list)' src/entity/scene.rs` → `:92,123,137,156`
- **Gate Justificación:** doc público = contrato; el ejemplo no compila. `check-doc-examples` no puede cazarlo (para Rust solo valida roots de `use`, gate-doc-examples.md:67-70).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. documentar de nuevo algo inexistente · 2. renombrar código (prohibido: el rename fue deliberado) · 3. el gate de doc-examples sigue sin cubrir métodos.
- **Pre-mortem:** se corrige la firma pero no el campo `name`; queda otro snippet stale en el mismo doc.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (doc + checks de links/docs) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | otro snippet stale | barrer el doc entero con rg de métodos documentados vs `pub fn` real | verify |
  | 🟢×🟡 | gate no lo detecta | registrar como FIND si el gap se quiere cerrar | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Moldes: 6 tests CRUD en `src/entity/scene_tests.rs`. Alternativa si se quiere gate: mover el ejemplo a doc-comment de `scene.rs` (doctest real, `cargo test --doc`).

### Task 7: FIND-1049 - GC_TTL u64 vs u128 y guías en v0.9.0

- **Verificación real:** ✅ CÓDIGO-REAL — `src/gc.rs:30` es `index_ttl: BTreeMap<u64, Vec<u128>>` (`register_ttl(id: u128)` `:47`, `purge_ttl_for_deleted(&HashSet<u128>)` `:116`); `GC_TTL.md` dice `Vec<u64>` (`:5,13,20,33`), `id: u64` (`:28`) y `HashSet<u64>` (`:86`). Workspace real **0.10.0** (`Cargo.toml:868`); dicen «current v0.9.0»: `QUICKSTART.md:5,11`, `EXPERIMENTAL_FEATURES.md:5,11` (+`:107,139,170`) y los índices generados.
- **Medición:** `rg -n 'u64' docs/user/operations/GC_TTL.md` → 6 menciones vs `src/gc.rs:30` u128; `rg -n '0\.9\.0' docs/user/QUICKSTART.md` → 8 líneas
- **Gate Justificación:** drift de contrato que el gate no detecta; fix barato y con matiz crítico (artefacto publicado vs superficie del repo).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. subir pins a 0.10.0 cuando PyPI/npm aún sirven 0.9.0 documenta un artefacto inexistente (`QUICKSTART.md:125,176`, `ADR-0067:14-15`) · 2. el índice generado propaga un `description` viejo · 3. tocar el sync mientras FIND-979 lo toca en wave 3 → no hacerlo en esta wave.
- **Pre-mortem:** se cambian números de versión sin distinguir pin de artefacto publicado vs superficie; el cambio de prosa se re-driftéa.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`check-docs`/`check-links`/`gen-index --check`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | pin a artefacto no publicado | distinguir «surface del repo» (0.10.0) de «artefacto publicado» (0.9.0 hasta el tag) en la prosa | verify |
  | 🟢×🟡 | re-drift | quitar el literal donde no sea pin o registrarlo como target del sync (fuera de wave) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** No hay token de versión en prosa: el único mecanismo es `sync-workspace-version.mjs`, que no cubre docs/user. Índices: `gen-index.mjs` desde frontmatter.

### Task 8: FIND-926 - el helper verifica después de commitear

- **Verificación real:** ✅ CÓDIGO-REAL con consecuencia REFUTADA — orden actual commit→verify (`commit-tree :758` → `update-ref :766` → verificación `:1131-1134`), pero desde `16aabdaee` hay rollback en ambas salidas de fallo (`update-ref HEAD $headBefore $newCommit` en `:1142` y `:1151`). Si una expectativa falla: commit huérfano (inocuo) y rama intacta. Residuales: rollback CAS fallido se ignora con `2>$null` y `:1153` imprime «HEAD was rolled back» igual (mentira); un kill entre `:766` y `:1151` deja el commit.
- **Medición:** `rg -n 'commit-tree|update-ref \$headBefore' dev-tools/git-commit-isolated.ps1` → `:758`, `:766`, `:1142`, `:1151`
- **Gate Justificación:** un mensaje que miente sobre el rollback y un reorder pendiente declarado como deuda (`FIND-926.md:42-43`).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. los mensajes del verificador asumen commit existente (`:1052,1069,1090`) · 2. los exit codes (1/7/8) deben mantenerse · 3. el test 20b (`tests/git-commit-isolated.tests.ps1:751-757`) hoy quedaría rojo con el rollback.
- **Pre-mortem:** el reorder rompe el flujo de índice privado; no hay test del rollback (grep 0).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`pwsh -NoProfile -File dev-tools/tests/git-commit-isolated.tests.ps1`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | reorder rompe índice privado | verificación lee del object db, no del índice; test 21 negativo | verify |
  | 🟢×🟡 | mensaje sigue mintiendo | solo imprimir «rolled back» si `$LASTEXITCODE` del update-ref es 0 | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix mínimo primero: (1) chequear `$LASTEXITCODE` del rollback y, si no restauró, imprimir HEAD real + comando manual; (2) reorder reusando FIND-965 (`:732-750`) contra `$treePlanned` (exige mover las funciones de `:983+` o envolver el flujo). Escenario 21 negativo: expectativa imposible → exit 1, HEAD igual, sin «OK:».

### Task 9: FIND-1055 - DiskANN con 4 Mutex independientes

- **Verificación real:** ✅ CÓDIGO-REAL — 4 `Mutex` en `src/index/diskann.rs:55-58` (graph, vectors, bitsets, medoid); `greedy_search` retiene graph+vectors todo el cómputo (`:87-88`), `search` además medoid (`:410`) y bitsets (`:425`) → dos searches se excluyen; `add` inserta bitset (`:458-465`) y luego vector (`:466`): si falla queda bitset huérfano; dentro de `insert_vector`, `vectors.insert` (`:183`) precede a `graph.insert` (`:207`) y reverse edges (`:210-244`) → un `Err` a mitad deja estado parcial. Orden actual graph→vectors→medoid (sin inverso → sin deadlock hoy, no documentado).
- **Medición:** `rg -n '\.lock\(\)' src/index/diskann.rs` → 14 matches (13 de producción + 1 test); al cerrar: un único lock documentado
- **Gate Justificación:** consistencia entre estructuras y lecturas serializadas con fix local y medición posible.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora (wave pesada).
- **Top 3 riesgos:** 1. consistencia bitset↔vector↔grafo↔medoid publicados juntos · 2. performance de lecturas · 3. 2× memoria transitoria si se elige ArcSwap.
- **Pre-mortem:** se elige ArcSwap (patrón IVF) cuando DiskANN muta por insert y copiar el snapshot por insert es caro; el lock único serializa sin medir.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`nextest -p vantadb -E 'test(diskann)'` + test de concurrencia) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | estado parcial en error | lock único o update atómico por construcción + test de fallo | verify |
  | 🟢×🟡 | contención de reads | medir primero; ArcSwap solo si la medición lo pide | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Opción lazy (rung 2/7): un `Mutex<DiskAnnInner>` con las 4 estructuras (atómico por construcción). Tests in-file `diskann.rs:493-616` (6). No existe bench de diskann.

### Task 10: FIND-1103 - erasure física roja (re-medir primero)

- **Verificación real:** ✅ CÓDIGO-REAL — `measurement_reports_where_the_deleted_payload_survives` (`src/storage/engine/delete.rs:423-441`) y su hermano `deleted_payload_is_erased_from_the_wal_segments` (`:405-415`) comparten `delete_the_canary` (`:391-401`) y la aserción `wal_hits.is_empty()` sobre `<db>/data`; ambos rojos según `FIND-1056.md:187`, `FIND-704.md:196`, `FIND-189.md:228`. **No es un test desactualizado.** Causa probable por código: `SyncMode::Periodic` (`config.rs:508`) + threshold 128 (`wal.rs:1137`, de `0c786f9b7`) dejan `Insert`/`Delete` en el `BufWriter`; `redact_erased` computa el erase set leyendo disco (`wal_sharded.rs:910-949`) antes de sincronizar, y `rotate_all` sincroniza después (`:751`) → el payload reaparece tras la redacción. FIND-1035 (`ceccfe0c3`) añadió `flush_all()` antes del checkpoint: **puede estar ya arreglado — re-medir es el step 1**.
- **Medición:** `cargo nextest run -p vantadb --lib -E 'test(physical_erasure)'` → a re-ejecutar (el 2026-12-14 no se pudo: disco lleno, os error 112)
- **Gate Justificación:** invariante de borrado de datos (GDPR) medido por un test existente que fallaba; no se silencia.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. redactar un nodo vivo = pérdida de datos · 2. no redactar = retención · 3. rename sobre archivo abierto en Windows.
- **Pre-mortem:** se "arregla" desactivando el test; se rompe el conteo de registros (`checkpoint_seq`) o la cadena VER-01.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`physical_erasure` lib + certified_delete) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | pérdida de dato vivo | solo redactar segmentos del erase set; preservar conteo y cadena | verify |
  | 🟡×🟡 | rojo ajeno por disco lleno | limpiar target antes de medir | inicio |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Step 1 obligatorio: re-medir con disco libre. Si `ceccfe0c3` ya lo arregló → cerrar con la evidencia de que era la interacción WAL-sync; si no, garantizar sync del WAL ANTES de computar el erase set (no escribir erasure nuevo). Reusar `ShardedWal::redact_erased` → `WalWriter::redact_erased` → `write_redacted_segment`.

### Task 11: FIND-759 - veredicto por sitio de los unsafe

- **Verificación real:** ✅ CÓDIGO-REAL con conteos derivados — re-medido con el comando de la fila (`rg -n 'unsafe\s*(\{|\fn |impl )' src/ -g '!**/tests/**' -g '!**/*tests.rs'`): **69** sitios (declarado 70), `// SAFETY:` **57** (declarado 54); top: `src/storage/vfile_mmap.rs` 19, `src/index/distance/kernels.rs` 12, `src/storage/vfile.rs` 7. Con ventana de 10 líneas: 18/19, 12/12, 7/7 → el hueco es sobre todo comentario compartido. Prioridad real: **4 `unsafe impl Send/Sync`** (`accumulator.rs:125-126`, `vfile_mmap.rs:563-564`, `vfile.rs:886-889`) + 8 `unsafe fn`.
- **Medición:** `rg -n 'unsafe\s*(\{|\fn |impl )' src/ -g '!**/tests/**' -g '!**/*tests.rs'` → 69; `rg -c '// SAFETY:' src/ ...` → 57
- **Gate Justificación:** hay inventario previo y un contrato heredado («un recuento no prueba nada»); la prioridad son los invariantes Send/Sync que el compilador no chequea.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. revisar 69 sitios ≠ tocar código: un cambio de unsafe exige Miri/tests y paga deuda (R-4) · 2. **Miri no está disponible** en el toolchain actual · 3. los veredictos Send/Sync dependen de invariantes no chequeados (`vfile.rs:290-316,863,886-889`; `fjall_backend.rs:613` ya conocido).
- **Pre-mortem:** se convierte en un documento de 69 filas sin gate que nadie mantiene; se toca unsafe para "limpiar" un sitio y se rompe el invariante.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (tabla con veredicto por sitio + conteo reproducible) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | tabla que envejece | gate reproducible: rg del inventario + 0 sitios sin veredicto | verify |
  | 🟢×🔴 | cambio unsafe sin Miri | no cambiar unsafe en esta tarea; dejar FIND si hace falta | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Inventario previo reutilizable: `docs/dev/reviews/2026-12-11-auditoria-completa-9-agentes.md:355-363` (con 3 huecos genuinos: `src/index/serialize/file.rs:304`, `src/hardware/mod.rs:269`, `src/storage/lock.rs:96`). Lint: `clippy::undocumented_unsafe_blocks` disponible pero no configurado (`Cargo.toml:811-825` solo unwrap/expect) → activarlo warn-first.

### Task 12: FIND-979 - lock de examples con paquete vecino viejo

- **Verificación real:** ✅ CÓDIGO-REAL con premisa REFUTADA/OBSOLETA — FIND-980 (`29516d242`) ya extendió `nodeLockOwnVersions` a claves `..*` (`sync-workspace-version.mjs:314-318`) y `--check` sale exit 0 (`ok vantadb/ts/package-lock.json: 0.10.0`). **Queda un residuo real fuera del target:** `examples/typescript/package-lock.json` tiene `../../vantadb/wasm/pkg-node` = **0.9.0** (referenciado en `examples/typescript/package.json:16` como `file:`) mientras el resto está en 0.10.0; el sync solo audita `vantadb/ts/package-lock.json` (`:546-552`).
- **Medición:** `node scripts/docs/sync-workspace-version.mjs --check` → exit 0 hoy; `rg -n 'vantadb/wasm/pkg-node' examples/typescript/package-lock.json` → versión 0.9.0
- **Gate Justificación:** la fila original ya está resuelta; el residuo es la misma clase de drift en otro lock, con fix acotado y negativo posible.
- **Gate Result:** ✅ DO (alcance re-definido)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. `key.startsWith("..")` clasificaría cientos de `node_modules/<dep>` de examples como propias → drift falso masivo · 2. `--write` re-serializa y podría reescribir versiones de terceros · 3. otros locks no juzgables (`benchmarks` sin entradas propias).
- **Pre-mortem:** se agrega el lock sin filtro y el gate revienta con falsos positivos; se "arregla" excluyendo el lock entero.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`--self-test` + `--check` + negativo sembrado) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | falsos positivos masivos | filtrar `^\.\.(/[^/]+)*$` (sin `node_modules`) o por set de nombres internos | verify |
  | 🟢×🟡 | reescritura de terceros | solo tocar claves propias en el transform | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Reusar el spec pattern del sync; self-test 9c (`:699-716`) ya cubre una entrada linkada vieja. Negativo nuevo: sembrar `pkg-node` viejo en examples → `--check` exit 1.

### Task 13: FIND-941 - downstream sin atribución por fichero

- **Verificación real:** ✅ CÓDIGO-REAL parcialmente arreglada — `verify.ps1:512-628` ya distingue infra vs veredicto (`16aabdaee`) y clasifica contra `$allOut` completo (`b3d0659e2`, FIND-970). Pero no hay atribución por fichero: el bloque downstream no usa `Get-TreeDrift`, `Get-ErrorLocations` ni `Get-NextestVerdict` (grep: `Get-ErrorLocations` solo en `:154`). Un `E0599` por WIP ajeno en un consumidor cae en `$realFailures` y lanza (`:588-593`); el rojo de ejecución (`:611-615`) también. El task file lo declara (`FIND-941.md:42-43`).
- **Medición:** `rg -n 'IncludeDownstream' dev-tools/verify.ps1` → `:10,34,373,517` (bloque `:512-628`; la fila citaba `:497+`)
- **Gate Justificación:** un rojo ajeno atribuido bloquea el carril propio; los helpers ya existen.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. junit compartido entre invocaciones (guard de frescura `:139` lo cubre) · 2. relajar el fail-closed de `$consumers=0` (`:531`) o de ubicación sin mapear · 3. fallos propios preexistentes de tests de un consumidor seguirían bloqueando (hoy igual).
- **Pre-mortem:** se clasifica un rojo propio como drift y se saltea; el camino rojo real (push con src/**) no se puede probar local.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`pwsh dev-tools/verify.ps1 -ScopeSelfTest` + AST parse) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | saltea un rojo propio | solo SKIP si el fichero está en el drift set (Get-TreeDrift); si viaja o no mapea → veredicto | verify |
  | 🟢×🟡 | sin fixture downstream | extender -ScopeSelfTest con caso downstream | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Reusar `Get-ErrorLocations -Output $lout` (`:93`), `Get-TreeDrift -Tip $ScopeTip` (`:125`) y `Classify-NextestFailure` (`:104-116`). Para `:611`: pasar `$out2` + junit + RunStart a `Get-NextestVerdict` como `:478`.

### Task 14: FIND-470 - required checks vacíos por el guard de Dependabot

- **Verificación real:** ✅ CÓDIGO-REAL con magnitud REFUTADA — el vacío no viene de `paths:` (`ci-rust.yml:35-53`) ni de `rust-scope` (`:99`, `:118-122`) sino del `if: github.actor != 'dependabot[bot]'` a nivel de job. Hoy quedan **3 required así en develop** (ruleset `23692587`, 15 contexts): `MSRV Check` (`ci-rust.yml:1473`), `Experimental Crates Check` (`:1702`), `Miri (UB Detection)` (`:1906`); en `main` (19): los 3 + `Cross-language conformance` (`ci-fleet.yml:203`). GitHub confirma que un check skipped reporta success y no bloquea el merge (docs oficiales de status checks) → el «no se puede mergear solo» de la fila es falso (ya consta en `avance/activo/ci-cd.md:1593`).
- **Medición:** `rg -c "dependabot\[bot\]" .github/workflows -g "*.yml"` + parse YAML → 48 jobs con guard hoy (la fila decía 68/21/18)
- **Gate Justificación:** un required que se satisface por omisión es exactamente lo que el guard de tests acaba de cerrar; la exención debe ser por scope medido.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. un stub `echo && exit 0` reproduce el verde por omisión · 2. Miri (90 min) es decisión de coste del owner · 3. bumps de Cargo.lock son justo cuando MSRV/Miri rompen.
- **Pre-mortem:** se borra el guard de Miri y el coste de CI se dispara; se reemplaza por un stub.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (regla estática + parseo YAML + actionlint) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | verde por omisión | exención solo por `rust-scope=false` medida, nunca por actor | verify |
  | 🟢×🟡 | coste Miri | condicionar a rust-scope; owner decide si Miri required | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `FIND-472` (`98a10ea2b`) ya quitó el guard de los baratos (patrón en `ci-rust.yml:274-310`). Regla estática propuesta en `check-harness-contract.mjs`: «ningún job cuyo name sea context required puede tener `github.actor` en su `if:`».

### Task 15: FIND-211 - helpers cognitivos que no existen

- **Verificación real:** ✅ CÓDIGO-REAL con matiz — los 7 nombres (`ask/chat/query_ollama/knowledge/from_documents/from_url/split_text`) no existen como helpers en `vantadb-python/` (solo 2 strings de ejemplo en `README.md:65,118`); el tag más viejo v0.5.0 tampoco los tiene. Superficie real: `vantadb/__init__.py:23-46` (`__all__`, 21 nombres), contrato `docs/api/BINDINGS_NAMESPACES.md:353`, stubs pinneados por `tests/test_stub_drift.py`.
- **Medición:** `rg -n '\b(ask|chat|query_ollama|knowledge|from_documents|from_url|split_text)\b' vantadb-python -g '*.{py,pyi,rs,md,toml}'` → 2 hits (strings de README), 0 definiciones
- **Gate Justificación:** no hay símbolo que deprecar; el trabajo real es documentar el mapeo y cerrar la fila sin tocar código.
- **Gate Result:** ✅ DO (re-definida a wontfix documentado)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. re-exponer nombres viejos como atajo de compatibilidad · 2. doc de mapeo que envejece · 3. breaking accidental al tocar `__all__`.
- **Pre-mortem:** se implementan wrappers nuevos "por compatibilidad" cuando ningún usuario los tiene; se toca el stub golden.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (doc + `check-links`/`check-docs`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟢×🟡 | wrapper innecesario | wontfix documentado, sin código | verify |
  | 🟢×🟡 | `__all__` tocado | no tocar bindings en esta tarea | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Tabla de mapeo viejo→actual: `query`/`query_structured`, `graphrag_search`, `memory_capture`/`memory_recall`, `search`, `embed_texts`. Precedente FIND-210 solo aplica si el símbolo existiera.

### Task 16: FIND-1062 - coverage medido sobre un subconjunto

- **Verificación real:** ✅ CÓDIGO-REAL con cita STALE — el job `coverage` (`ci-rust.yml:1510-1585`) corre `cargo llvm-cov nextest --profile audit --workspace --features "cli,arrow,tls,opentelemetry"` excluyendo wasm/server/mcp (`:1543-1554`) y gatea `pct >= 80.0` sobre el **agregado** (`:1559-1578`); `profile.audit` hereda el default-filter que excluye **55 binarios** (`.config/nextest.toml:25-82,90-116`). La cita de la fila `:1383-1393` hoy es otra lane (embeddings). ADR-0018 exige gatear la root crate; el agregado da 72.76 % vs root 81.40 % (medido 2026-08-12 en el ADR).
- **Medición:** `(Select-String .config\nextest.toml 'and not \(package\(').Count` → 55 binarios excluidos del perfil audit
- **Gate Justificación:** el número publicado (80 %) no corresponde al scope que se anuncia; fix barato (declarar antes que ampliar).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. correr los 55 binarios en PR no entra (2 h, timeout 60 m, global-timeout 30 m) → va a certification/nightly (FIND-1036) · 2. al ampliar el set el % baja y el 80 rompe · 3. budgets con revisión vencida el 2026-12-26.
- **Pre-mortem:** se extiende el scope al PR y el job se cuelga; se renombra el step sin cambiar nada.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (parseo YAML + comparación de list nextest) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | umbral roto al ampliar | ratchet existente (`coverage-budget.ps1`, budget = baseline −1) en vez de 80 global | verify |
  | 🟢×🟡 | tiempo de CI | ampliar solo en certification/nightly | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix lite: gatear `-p vantadb` (ADR-0018:105-110) y renombrar el step «(≥80%, root crate, fast-gate subset)»; el agregado queda como report. La medición completa es FIND-1036.

### Task 17: FIND-943 - verify_clean_installs certifica sin registrar

- **Verificación real:** ✅ CÓDIGO-REAL — canal 1 corre con `PYTHONPATH=vantadb-python` (`scripts/verify_clean_installs.py:119-124`), canal 2 importa `vantadb/ts/dist` local (`:173`), canal 3 `vantadb/native/index.js` local (`:269`), canal 4 solo `-DryRun` de install.ps1/sh (`:377-446`), canal 5 binarios de `target/` (`:525-531`); 0 hits de `pip install`/`npm install`/`cargo install`. El reporte dice `overall_status: PASS` 5/5 (`docs/dev/reviews/2026-11-06-dx10-clean-installs-report.json`) y `docs/dev/FASE-A.md:21-23` lo cita como si instalara del registro.
- **Medición:** `Select-String scripts/verify_clean_installs.py -Pattern 'pip install','npm install','cargo install'` → 0; workflows `.yml` hoy → 20
- **Gate Justificación:** una certificación que no instala el paquete real contamina decisiones del gate; el fix offline es factible con wheelhouse.
- **Gate Result:** ✅ DO (re-definida: wheelhouse offline + etiqueta honesta)
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. registry real requiere red y credenciales (fuera del workspace) · 2. `PYTHONPATH`/dist local enmascaran defectos de empaquetado · 3. el reporte 5/5 ya contaminó FASE-A.
- **Pre-mortem:** se agrega `pip install` desde red y el run se rompe sin token; se renombra el script sin cambiar la certificación.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`python scripts/verify_clean_installs.py` + canales nuevos) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | falsa certificación | `pip wheel` → venv limpio → `pip install --no-index --find-links wheelhouse` + import/CRUD; `npm pack`/`npm install <tgz>` | verify |
  | 🟢×🟡 | claim de FASE-A | corregir la etiqueta (smoke del árbol fuente) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** El registry real ya vive en el gate post-release (`pwsh scripts/verify-release.ps1 -Tag v<ver> -Smoke`, PUBLISH.md pre-flight #8). Ojo: correr el script escribe el reporte bajo `docs/dev/reviews/`.

### Task 18: FIND-1036 - binarios de durabilidad fuera del required

- **Verificación real:** ✅ CÓDIGO-REAL con números corregidos — el `default-filter` (`.config/nextest.toml:25-82`) excluye hoy **56 binarios** (la fila dice 51); de esos, **20 son de durabilidad/almacenamiento** (`wal_resilience`, `crash_injection`, `gc`, `mmap_index`, `storage`, `mutations`, `property_durability`, `chaos_integrity`, `chaos_migration`, `durability_recovery`, `derived_index_recovery`, `index_reconstruction`, `fjall_cold_copy_restore`, `file_locking_stress`, `schema_evolution`, `text_index_recovery`, `antilocality_layout`, `backend_tests`, `multi_process_lock`, `tombstone_ann_vstore`). La cobertura existe pero fuera del required: `certification.yml` los corre semanal/dispatch (`:216,:239`, failpoints `:233-235`, storage `:255-271`) y `nightly.yml` las mismas listas a diario (`:123-183`). **2 excluidos no corren en ningún workflow** (`concurrency_primitives`, `regression_certification`). Las líneas de la fila (`ci-rust.yml:858-861,1022`) derivaron.
- **Medición:** `(Select-String .config\nextest.toml 'and not \(package\(').Count` → 55 líneas (56 exclusiones); `rg -n 'wal_resilience|crash_injection' .config/nextest.toml` → `:46,:70`
- **Gate Justificación:** el carril required no ejercita el camino de durabilidad; la cobertura existe solo en certificación (manual/scheduled).
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. tiempo de CI (estos binarios son lentos y de crash injection) · 2. flakiness que ensucie el required · 3. recursos de la máquina del runner.
- **Pre-mortem:** se mueven todos al required y el PR tarda 2 h; se mueven y el required se vuelve flaky.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (parseo del toml + comparación de listas) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | required flaky | mover un subconjunto estable primero, con retries declarados | verify |
  | 🟡×🟡 | tiempo de CI | medir el pase antes/después | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Ruta lazy (no mover 20 binarios al required: el precedente `mcp_tests` costó 184.6 s contra el techo de ~3 min y se revirtió su exclusión con coste medido): (1) declarar el contrato de cobertura junto al filtro y en CI_POLICY (qué binario cubre qué lane y cuándo); (2) cablear o des-excluir los 2 huérfanos; (3) promover UNO barato al required midiendo antes. Reusar el patrón `listed == executed` de FIND-768 y la regla de CI_POLICY (todo excluido se tabla). Riesgos medidos: `storage-persistence` timeout 90 min, `retries = 1` en chaos por flaky-prone (`certification.yml:1233`), `os error 1455` → `test-threads = 2`. Verify: `cargo nextest list -p vantadb --profile audit --ignore-default-filter --run-ignored all -E 'binary(<candidato>)'` + wall-time del binario vs techo.

### Task 19: FIND-952 - 80 targets de test en un solo paquete

- **Verificación real:** ✅ CÓDIGO-REAL con números desactualizados — re-medido hoy: **80** `[[test]]` (fila 79), **120** `.rs` en `tests/` (fila 114), **27** `[[bench]]`; `cargo metadata --no-deps` → **117 targets de test en `vantadb`, 231 en el workspace**. `autotests` no está desactivado: están explícitos porque los ficheros en subdirectorio no se auto-descubren y **15 necesitan `required-features`** (cli ×7, server ×3, failpoints ×2, arrow, rayon, advanced-tokenizer).
- **Medición:** `(Select-String Cargo.toml '^\[\[test\]\]').Count` → 80; `cargo metadata --no-deps` → 117/231 targets
- **Gate Justificación:** reducir binarios de test es un win de build medible, con un riesgo documentado y bien acotado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora (wave pesada).
- **Top 3 riesgos:** 1. unión de features revive el cuelgue de `:8080` (mitigación `#[cfg(not(feature="server"))]` por binario) · 2. `.config/nextest.toml` filtra por nombre de binario y docs usan `--test <name>` → consolidar rompe filtros en silencio · 3. un error de compilación tumba toda la suite.
- **Pre-mortem:** se hace un `tests/it/main.rs` único y revive el incidente; se consolidan tests con features distintas y compilan de más.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (medición de `--no-run` antes/después + conteo de exes) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | unión de features (:8080) | agrupar por feature, nunca un binario con union de todas | verify |
  | 🟡×🟡 | filtros nextest rotos | mapear `binary(<name>)` afectados antes de consolidar | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Approach: consolidar por directorio de origen (7 crates) reusando `tests/common` como módulo; los 15 gated no comparten binario con los no gated. Baseline: `Measure-Command { cargo nextest run --profile audit -p vantadb --no-run --build-jobs 4 }` + tamaño de `target/debug/deps` (hoy 459 exe / 4.89 GB acumulados).

### Task 20: FIND-1039 - insert_lock retenido sobre WAL + HNSW

- **Verificación real:** ✅ CÓDIGO-REAL con líneas desfasadas — el guard se toma en `src/storage/engine/insert.rs:247` y se retiene hasta `:271` cubriendo `wal.append_with_frame` (`:248-261`), `apply_insert` (`:263`) = metadata (`:682`) + vstore (`:686`) + drain HNSW (`:697-704`) + `backend.put` (`:710-712`) + cache (`:728-762`) + auto-flush (`:780-788`); stats fuera (`:276`). Campo en `mod.rs:370`. La fila cita `insert.rs:201-217` → hoy `:246-271`.
- **Medición:** `rg -n 'insert_lock' src/storage/engine/insert.rs` → primer guard `:247` (la fila decía `:214`)
- **Gate Justificación:** lock global sobre el write path completo; el batching ya existe y la decisión de durabilidad está en FUT-12.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora (última wave, pesada).
- **Top 3 riesgos:** 1. ERR-010: WAL y mutación HNSW bajo el mismo guard frente a `flush()` (`maintenance.rs:57-113`) → sacar `wal.append` no es seguro sin un protocolo de conteo nuevo · 2. atomicidad de topología HNSW (ADR-0037 invariante 2) · 3. deadlock: orden `purge_lock → cardinality_stats → insert_lock` (Regla 8) y MEMG-11 r2.
- **Pre-mortem:** se saca el WAL del lock y reaparecen records invisibles/duplicados en replay; se rompe el orden de locks.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (bench de ingesta before/after + deadlock tests) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | ERR-010 (record perdido/duplicado) | no mover WAL fuera del guard salvo protocolo nuevo; tests `snapshot_quiesce`, `edge_cases` | verify |
  | 🟡×🔴 | deadlock | respetar orden Regla 8; split `*_locked` estilo FIND-284 | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Approach reutilizable: anatomía por segmento como FIND-284 (decisión por evidencia). `canonical_p99` NO ejerce `insert.rs` (mide `CPIndex::add` puro) → medir con `cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion` (baseline §13: 111.5 ops/s p1/w1, −43 % w4) y `wal_throughput`. Pensar primero en batching (ya existe `batch_insert_with_opts`, gateado por FUT-12) antes de splitear.

## Notas del run

- **Paso 0 (2026-12-15):** 20/20 digests por subagente read-only en tandas de 5. Re-definidas con evidencia: FIND-173 (el `-1` = spawn error), FIND-529 n/a, FIND-979 (ya resuelta por FIND-980; residuo en examples), FIND-759 (conteos derivados 69/57), FIND-926 (rollback ya existe), FIND-941 (parcial), FIND-470 (magnitud refutada), FIND-211 (helpers inexistentes → wontfix), FIND-943 (certificación local), FIND-1062 (cita stale), FIND-1042 (SceneNodePage sí existe), FIND-1103 (causa probable: interacción WAL-sync; re-medir). El resto: VERIFICADAS.
- **plan-adjust [2026-12-15]:** FIND-1063 (retries) y FIND-1064 (MSRV) quedaron fuera por ser decisiones del owner; entraron FIND-1055 y FIND-470. Las 20 filas restantes pasan a ✅ DO.
- **Referencias:** norma Clean obligatoria en todas las tareas (`clean-code-clean-architecture.md`, Apéndice V mínimo) + `/cleanCA` del scope al cerrar; routing por tipo en `skills/plan-batch`.

~~~text
=== RECITATION FIND-173 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: campaign_verify_cmd: un status null se reporta con su causa (signal/mensaje), nunca como exit -1 mudo
Estado: completed
Última acción: classifyExecError + catchOnce + respuesta (spawnSignal/spawnMessage) + 5 tests (3 comportamiento, 2 wiring-locks); commit f7343d7 en .opencode
Resultado: ✅ hardening.test.mjs 23/23 · dir 104/106 (2 fallos pre-existentes ajenos) · Gate H 15/15 ok
Próxima acción: Carril del plan: alinear 2026-12-15-backlog-codigo-workspace-3.md:123 con la decisión 3 (NOTICED BUT NOT TOUCHING)
Contrato: spawn fallido se reporta como error con signal/mensaje, nunca como exit -1 mudo
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1104 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-1104: CLI de verify con resolve_shard_count y contrato testeado
Estado: completed
Última acción: Review fresco APPROVE (0 Critical/Required) tras fixes; commit 279da9ab4. Mutacion num_shards=1 reprodujo el falso verde antes del fix.
Resultado: OK
Próxima acción: Ola 0 restante: FIND-195 en curso; FIND-167 en cola
Contrato: verificacion: wal_chain_verify 6/6, wal_sharded 46/46, wal_chain 12/12; fmt/clippy 0
evidencia: rg resolve_shard_count en cli_handlers/wal.rs -> 2 (antes 0); mutacion -> shards:[] exit 0
artefactos: src/cli_handlers/wal.rs, src/wal_sharded.rs, tests/wal_chain_verify.rs, docs/dev/tasks/FIND-1104.md
invariantes: precedencia y default sin cambio; zona prohibida intacta
deuda: 3 opcionales/nits documentados en el task file
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-195 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-195: create-skill redacta el prompt antes de persistirlo y se zeroizan las copias transitorias de clave
Estado: completed
Última acción: TDD (RED observado), verify multi-crate, cleanCA inline, review APPROVE, commit local aislado e6ac987fe
Resultado: ✅
Próxima acción: Ninguna: tarea cerrada; push/tag quedan a instrucción explícita del owner
Contrato: Con [redact] enabled+Mask el prompt persistido lleva [REDACTED_EMAIL]/[REDACTED_AWS_KEY] y labels, sin crudos; el original solo se sella si hubo masking; copias transitorias zeroizadas y raw_key_bytes devuelve Zeroizing<[u8;32]>
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-167 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-167: trace auditable del gate HARD-07
Estado: completed
Última acción: Cerrada: commit .opencode c12ee90 + docs 71283b546; review P2-01 approve en 2a pasada (contexto distinto).
Resultado: OK
Próxima acción: Continuar ola 1: FIND-283 en curso; FIND-1042 en cola
Contrato: verificacion: review-gate 8/8, suite mcp 109/107/2 (2 preexistentes), Gate H 14/14
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-283 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-283: BM25 sobre payload JSON — revisar el campo indexado (calidad del recall híbrido)
Estado: completed
Última acción: 4/4 steps ✅; review P2-01 en contexto fresco APPROVE; commits locales fdc4e703b + 5efcd8cb1
Resultado: OK
Próxima acción: ninguna (tarea cerrada)
Contrato: verificacion: cargo nextest run -p vanta-memory --test recall_core_hybrid → 8/8 ✅ · text_index 77/77 ✅ · lexical 15/15 ✅ · vanta-memory 807/807 ✅ · clippy -p vantadb/-p vanta-memory 0 ✅ · fmt ✅ | evidencia: claim: el text arm indexa solo el content declarado y put/delete derivan lo mismo; evidencia: src/text_index.rs:563 indexable_text + f283_delete_removes_exactly_the_put_postings; confianza: alta | artefactos: docs/dev/tasks/FIND-283.md, src/text_index.rs, vanta-memory/tests/recall_core_hybrid.rs | invariantes: payload almacenado intacto; put y delete con la misma función pura; payload sin content byte-idéntico | deuda: opcional 1 (reusar terms en el path de mutación, mitad fuera de zona), opcional 2 (nota de usuario en docs/user/tutorials, fuera de zona) | queda_pendiente: eliminar la fila FIND-283 de docs/dev/Backlog.md (fuera de mi zona) y segunda revisión con modelo distinto si el owner la exige
Próxima tarea si completa: ninguna
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1042 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-1042: EMBEDDED_SDK.md con la API real de scene
Estado: completed
Última acción: Review r1 CHANGES-REQUIRED (indice perdia filas, llms 606, evidencia) -> fixes 800fe9c66 -> r2 APPROVE (vanta-review, contexto distinto).
Resultado: OK
Próxima acción: Ola 1: FIND-283 en curso; FIND-1049 siguiente
Contrato: verificacion: gen-index --check 0; check-links 0; entity::scene 7/7
evidencia: rg scene_node_ en el doc -> 4 hits antes, 0 despues; todos los metodos del doc resuelven a pub fn real
artefactos: docs/api/EMBEDDED_SDK.md, docs/index.md, llms.txt, docs/dev/tasks/FIND-1042.md
invariantes: sin cambios en src/; SceneNodePage sigue pinneado y re-exportado
deuda: code() 'pending' stale en el mismo doc (fuera de scope)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1049 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-1049: GC_TTL documenta Vec<u64> donde el código usa Vec<u128>; guías dicen current v0.9.0
Estado: completed
Última acción: 5/5 steps: tipos u128 en GC_TTL, versión repo 0.10.0 vs publicado 0.9.0 en QUICKSTART/EXPERIMENTAL, índices regenerados, gates medidos. Commits b32315376 + 2245c0bf7. Review APPROVE (vanta-review, contexto distinto).
Resultado: OK
Próxima acción: ninguna (handoff): siguiente tarea de la wave 1 la toma el orquestador
Contrato: GC_TTL documenta Vec<u128> y las guías distinguen superficie del repo vs artefacto publicado. verificacion: rg 'Vec<u64>|HashSet<u64>|id: u64' GC_TTL.md -> 0; rg 'current v0.9.0' QUICKSTART+EXPERIMENTAL -> 0; check-links exit 0. evidencia: src/gc.rs:30,47,116 (u128); Cargo.toml:868 (0.10.0); git tag v0.10* vacío; ADR-0067. artefactos: docs/user/operations/GC_TTL.md, docs/user/QUICKSTART.md, docs/user/operations/EXPERIMENTAL_FEATURES.md, docs/user/index.md, docs/index.md, llms.txt, docs/dev/tasks/FIND-1049.md. invariantes: pins vantadb-py==0.9.0 intactos. deuda: Cargo.toml:<linea> de EXPERIMENTAL_FEATURES desactualizadas (colateral a FIND-*). queda_pendiente: ninguna.
Próxima tarea si completa: siguiente tarea de wave 1 en el plan
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1055 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-1055: DiskANN con un dueño atómico de sus 4 estructuras
Estado: completed
Última acción: Review P2-01 approve (Medium de test-strength corregido y confirmado). Commit 72ba42e96: RwLock<DiskAnnInner>, lecturas concurrentes, escritura atómica, poison documentado.
Resultado: OK
Próxima acción: FIND-1039 (última) y cierre de FIND-952
Contrato: verificacion: nextest diskann 11/11; clippy/fmt limpios
evidencia: rg '.lock()' en diskann.rs -> 13 antes -> 0; único lock RwLock<DiskAnnInner> :92
artefactos: src/index/diskann.rs, docs/dev/tasks/complete/FIND-1055.md
invariantes: bitset+vector+grafo+medoid se publican juntos o nada; poison recuperable en reads
deuda: lectores esperan a un writer en vuelo (sin snapshot isolation), documentado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-926 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-926: el mensaje del rollback se imprime solo si el rollback ocurrió
Estado: completed
Última acción: Undo-CommitRef mide el exit del CAS y relee HEAD antes de afirmar el rollback; índice compartido re-refrescado; escenario 21 nuevo y 20b actualizado; suite 147/147; commit 63b896e24 verificado por contenido
Resultado: OK
Próxima acción: ninguna: deuda del reorder (verificar contra $treePlanned antes de commit-tree) declarada en docs/dev/tasks/FIND-926.md
Contrato: verificacion: pwsh -NoProfile -File dev-tools/tests/git-commit-isolated.tests.ps1 -> exit 0, 147 PASS / 0 FAIL (campaign_verify_cmd devolvió exitCode -1 sin salida: bug intermitente del server)
evidencia:
  - claim: sin el refresh del índice post-rollback la assertion nueva falla
    evidencia: FIND780_HELPER=<variante sin refresh> -> 146 PASS / 1 FAIL ('the shared index does not stage the rejected commit')
    confianza: alta
  - claim: contra el helper de HEAD los escenarios nuevos fallan (defecto declarado)
    evidencia: vanta-review corrió la suite con 16aabdaee -> 142 PASS / 5 FAIL ('never claims the branch was restored', 'exit 5 = the restore itself failed (got 1)')
    confianza: alta
  - claim: review P2-01 APPROVE sobre el contenido final BA03B3D8 (helper) / EAC821 (tests)
    evidencia: sesión de subagente ses_d83e90f66ffe7BkGHhXbp0Y4q8, rondas 1 (CHANGES-REQUIRED) -> 2 (APPROVE) -> 3 (APPROVE del delta de nits)
    confianza: media (independiente en contexto, no en modelo: mismo modelo por fallback de límite de uso)
artefactos: dev-tools/git-commit-isolated.ps1, dev-tools/tests/git-commit-isolated.tests.ps1, docs/dev/tasks/FIND-926.md
invariantes: exit codes 0-9 conservados (5 = restore/rollback fallido); índice privado intacto; nunca amend/rewrite/push; el índice compartido describe HEAD tras el rollback
deuda: reorder verify-before-commit y la ventana de kill entre update-ref y la verificación (declarados en el task file)
queda_pendiente: segunda revisión P2-01 con otro modelo o humana (independencia de modelo); archivado del task file si el server lo mueve a complete/
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1036 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-1036: binarios de durabilidad con cobertura required declarada
Estado: completed
Última acción: Review P2-01 approve (vanta-review, contexto distinto). Commits 4c3fd1a80 + 7fc991006: 55 exclusiones con lane, 0 huerfanos, guard extraido, concurrency_primitives promovido (6 tests, 1.9 s).
Resultado: OK
Próxima acción: FIND-952 en curso; FIND-1039 ultima
Contrato: verificacion: guard extraido exit 0; nextest list de concurrency_primitives 6/6; YAML/TOML parseados
evidencia: 56 -> 55 atomos; huerfanos 2 -> 0; promocion medida 0.18-0.44 s
artefactos: .config/nextest.toml, ci-rust.yml, certification.yml, nightly.yml, CI_POLICY.md, docs/dev/tasks/FIND-1036.md
invariantes: ninguna suite required nueva de durabilidad pesada sin medir; certificacion/nightly intactos
deuda: incidente Git-C (checkout -- . revirtio WIP ajeno; restaurado y declarado)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-952 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-952: consolidar targets de test por directorio y fate sin union de features
Estado: completed
Última acción: 7/7: 4 agregados verdes (52/52), 80->46 [[test]], 117->110 targets, review P2-01 APPROVE, commits a73891dbe/49434233d/e1c6f3fb2
Resultado: OK
Próxima acción: Ninguna: tarea cerrada; push/tag a instruccion del owner. FIND del resto propuesto en el task file.
Contrato: 110 test targets (<=110) sin union de features, 0 tests perdidos, 52/52 verdes, clippy scoped 0, fmt 0
Próxima tarea si completa: FIND-1039
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1103 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-1103: erasure fisica re-medida
Estado: completed
Última acción: Re-cierre: el estado se revirtio a PENDING en una reescritura del plan. Trabajo ya commiteado (89bb79a3a) y revisado (3 rondas, approve).
Resultado: OK
Próxima acción: FIND-1039 ultima
Contrato: verificacion: physical_erasure 2/2 x3; causa raiz ceccfe0c3 (FIND-1035)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-759 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-759: unsafe con veredicto por sitio + lint
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan.
Resultado: OK
Próxima acción: FIND-1039 ultima
Contrato: trabajo commiteado y revisado antes del reinicio de estado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-979 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-979: lock de examples auditado con claves filtradas
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan.
Resultado: OK
Próxima acción: FIND-1039 ultima
Contrato: trabajo commiteado y revisado antes del reinicio de estado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-941 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-941: downstream con atribucion por fichero
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan.
Resultado: OK
Próxima acción: FIND-1039 ultima
Contrato: trabajo commiteado y revisado antes del reinicio de estado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-470 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-470: required checks sin guard de actor
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan.
Resultado: OK
Próxima acción: FIND-1039 ultima
Contrato: trabajo commiteado y revisado antes del reinicio de estado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-211 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-211: triage wontfix de helpers inexistentes
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan.
Resultado: OK
Próxima acción: FIND-1039 ultima
Contrato: trabajo commiteado y revisado antes del reinicio de estado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1062 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-1062: coverage gate sobre root crate
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan.
Resultado: OK
Próxima acción: FIND-1039 ultima
Contrato: trabajo commiteado y revisado antes del reinicio de estado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-943 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-943: certificacion offline real del paquete
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan.
Resultado: OK
Próxima acción: FIND-1039 ultima
Contrato: trabajo commiteado y revisado antes del reinicio de estado
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1039 ===
Campaign ID: 60fe2dda-5129-4868-9470-7f7eda21d84b
Objetivo activo: FIND-1039: medir el hold de insert_lock y reducirlo sin sacar el WAL del guard (medido: HNSW ≈97.8%; sin reducción segura → mantener lock)
Estado: completed
Última acción: Steps 1-6 ✅; review P2-01 APPROVE (vanta-review, contexto fresco); commit local 8c6f85bd5 vía git-commit-isolated.ps1
Resultado: OK
Próxima acción: ninguna (última del plan); el orquestador cierra el plan
Contrato: verificacion: nextest lib snapshot_quiesce 8/8 + edge_cases 29/29 + storage 3/3; fmt/clippy 0; hold medido con benches/ingestion_concurrent.rs (grupo find1039_hold) y decisión por segmento documentada; invariantes ERR-010/FIND-651/ERR-014/ADR-0037 inv2 preservados sin cambio de producción
Próxima tarea si completa: 
=== END RECITATION ===
~~~
