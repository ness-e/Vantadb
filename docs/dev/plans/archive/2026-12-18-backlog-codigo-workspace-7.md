---
title: "Plan de ejecución: backlog de código workspace 7 (19 tareas con Paso 0 verificado)"
kind: plan
status: completed
description: "Séptimo lote de 19 tareas de código del workspace, cada una verificada por un subagente de Paso 0 (premisa medida, approach a reusar, relaciones/dependencias, riesgos y verify). 8 waves por solape de ficheros; todas se ejecutan. FIND-917 se retiró (techo declarado con evidencia)."
---

# Plan de Ejecución: backlog de código workspace 7 (19 tareas con Paso 0 verificado)

> **Campaign ID:** a4fdf7b8-93de-47bd-88b8-95e544d235c7
> **Inicio:** 2026-12-18
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-18) — filas `FIND-217`, `FIND-166`, `FIND-670`, `FIND-122`, `FIND-399`, `FIND-1106`, `FIND-280`, `FIND-255`, `FIND-298`, `FIND-301`, `FIND-302`, `FIND-305`, `FIND-304`, `FIND-303`, `FIND-656`, `FIND-1107`, `FIND-1057`, `FIND-1105`, `FIND-691` de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` · **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → base doubt-driven-development, campaign-executor, progreso; skills de la sesión: spec-driven-development, writing-plans, plan-batch
> **Paso 0:** 20/20 tareas verificadas por subagente read-only en tandas de 5 (Regla 10e). FIND-917 se retiró del plan: su fila ya no existe en el Backlog y el techo quedó declarado con evidencia en su cierre previo.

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
| ✅ DO | 19 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 0 incógnitas abiertas (Paso 0 resuelto en las 19) · ⬇️ downhill = 19 tareas

**Waves:** 0 = docs/README + engine + graphrag · 1 = harness + dream + wiki · 2 = merge + crypto registry · 3 = crypto bench + erasure L1 · 4 = cifrado bench + wasm · 5 = router de perfiles + RBAC + docs sweep · 6 = sharing + tenant · 7 = HNSW insert + épicas. Un solo escritor por fichero dentro de una wave.

**Checkpoints:** tras wave 2 → `dev-tools/verify_changed.ps1`; tras wave 4 → `cargo nextest -p vantadb --lib --profile audit`; tras wave 6 → `cargo nextest -p vanta-memory --profile audit`; cierre → `dev-tools/verify.ps1`.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-217 | 0 | `README.md` · `.github/SECURITY.md` · `docs/user/operations/SECURITY.md` | — | el runbook de desastres queda enlazado desde README y SECURITY.md | `docs/dev/tasks/FIND-217.md` | 1d | 🟢 1h | 🟢 Baja | 🟦 | ✅ COMPLETED |
| FIND-1057 | 0 | `src/storage/engine/mod.rs` | — | el god-object se parte en sub-structs cohesivos por fases, compilando entre fases | `docs/dev/tasks/FIND-1057.md` | 3d | 🟠 1-2sem | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-656 | 0 | `evals/eval_longmemeval.py` · `vantadb-python/src/lib.rs` · `src/sdk/graphrag/` · `src/sdk/serialization/vector_types.rs` | — | `group_by` expuesto en el binding y una ablación graphrag nativa sin tocar el brazo certificado | `docs/dev/tasks/FIND-656.md` | 3d | 🟠 3-5d | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-166 | 1 | `.opencode/task-system/C0-unified.md` · `.opencode/task-system/prompts/recitation-template.md` | — | la prosa del harness coincide con el schema real (review en recitación, guard HARD-07 documentado) | `docs/dev/tasks/FIND-166.md` | 1d | 🟢 1d | 🟢 Baja | 🟦 | ✅ COMPLETED |
| FIND-280 | 1 | `vanta-memory/src/core/dream/mod.rs` · `vanta-memory/src/core/abstractions/types.rs` · `vanta-memory/src/core/record/l1_writer.rs` · `src/sdk/api/memory.rs` · `src/sdk/types/record.rs` | — | una promoción de sueño puede salir `Derived` con `derived_from` y la cuarentena T1b es configurable y auditable | `docs/dev/tasks/FIND-280.md` | 3d | 🟠 3-5d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-298 | 1 | `src/wiki/ingestors.rs` · `src/wiki/sources.rs` · `src/wiki/mod.rs` · `Cargo.toml` | — | html entra sin dep nueva y pdf/docx tienen decisión (Gate D o FIND) con registry y tests | `docs/dev/tasks/FIND-298.md` | 3d | 🟠 1-2sem | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-303 | 2 | `src/sdk/merge.rs` · `src/sdk/api/memory.rs` · `src/wal_shipping.rs` · `src/server/router.rs` | FIND-280 en wave 1 (`memory.rs`) · FIND-301 en wave 5 (`router.rs`) | existe un endpoint HTTP de merge + tool MCP `memory_merge` (corte de 3d) con test de convergencia | `docs/dev/tasks/FIND-303.md` | 3d | 🔴 2-3sem | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-1107 | 2 | `src/crypto.rs` · `src/crypto/registry.rs` | FIND-1106 en wave 3 (`crypto.rs`) | la tabla global de claves queda con un `EncryptionContext` tipado con generación y purga acotada | `docs/dev/tasks/FIND-1107.md` | 3d | 🟠 1-2sem | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-1106 | 3 | `src/crypto.rs` · `benches/encrypted_p99.rs` · `docs/dev/research/` | FIND-1107 en wave 2 (`crypto.rs`) | la atribución de fsync por epoch queda medida y #3/#6 documentados para Gate D | `docs/dev/tasks/FIND-1106.md` | 1d | 🟡 1-2d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-302 | 3 | `vanta-memory/src/core/record/l1_writer.rs` · `vanta-memory/src/utils/erasure.rs` · `vanta-memory/src/core/record/cascade_forget.rs` | FIND-280 en wave 1 (`l1_writer.rs`) | el payload L1 se sella con el DEK del registry, los recibos de rollback son verificables y la firma queda declarada | `docs/dev/tasks/FIND-302.md` | 3d | 🟠 1-2sem | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-670 | 4 | `benches/encrypted_p99.rs` · `evals/results/` · `docs/user/operations/BENCHMARKS.md` | FIND-1106 en wave 3 (`encrypted_p99.rs`) | la re-medición en máquina calma decide si queda algo, y cold start/p50 tienen atribución | `docs/dev/tasks/FIND-670.md` | 3d | 🟠 3-5d | 🟠 Alta | 🟨 | ✅ COMPLETED |
| FIND-255 | 4 | `vanta-memory/Cargo.toml` · `vanta-memory/src/utils/managed_timer.rs` · `vanta-memory/src/adapters/standalone/llm_runner.rs` · `src/llm.rs` · `vanta-memory/src/seed/` | FIND-280 en wave 1 (`md_import.rs`) | `cargo check -p vanta-memory --target wasm32 --features wasm` pasa con time/fs/reqwest gateados | `docs/dev/tasks/FIND-255.md` | 3d | 🟠 3-5d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-122 | 5 | `src/search_profile.rs` · `src/planner.rs` · `src/sdk/search/fusion.rs` | — | existe una tabla features→ruta pura y testeada, opt-in, con el default Hybrid intacto | `docs/dev/tasks/FIND-122.md` | 3d | 🟡 3-4d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-301 | 5 | `src/rbac.rs` · `src/server/middleware.rs` · `src/server/router.rs` · `src/config.rs` | FIND-122 en wave 5 (no comparte ficheros) | `NamespaceDelete` existe con fallback a write, y el retrieval HTTP filtra trust o lo declara con ADR | `docs/dev/tasks/FIND-301.md` | 3d | 🟠 1-2sem | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-399 | 5 | `docs/**` (24 docs citados por la fila, hoy 19) · índices generados | FIND-301 en wave 5 (no comparte ficheros) | los nombres viejos de workflow quedan solo en la allowlist histórica y los runbooks renombrados con sus inbound links | `docs/dev/tasks/FIND-399.md` | 3d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-305 | 6 | `src/sdk/api/sharing.rs` · `src/server/state.rs` · `src/server/router.rs` · `vanta-memory/src/core/hooks/auto_recall.rs` | FIND-301 en wave 5 (`router.rs`) | server/MCP exponen sharing con gate admin y el recall opt-in respeta grants | `docs/dev/tasks/FIND-305.md` | 3d | 🟠 1-2sem | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-304 | 6 | `src/server/middleware.rs` · `src/config.rs` · `src/sdk/api/memory.rs` | FIND-301 en wave 5 (`middleware.rs`, `config.rs`) · FIND-303 en wave 2 (`memory.rs`) | N>2 credenciales autentican, el bulk respeta cuota y los roles cargan de TOML | `docs/dev/tasks/FIND-304.md` | 3d | 🟠 1-2sem | 🟠 Media | 🟨 | ✅ COMPLETED |
| FIND-1105 | 7 | `src/index/graph/core.rs` · `src/index/search/layer.rs` · `src/storage/engine/insert.rs` | FIND-1057 en wave 0 (`engine/mod.rs`) | el hold de `insert_hnsw` baja con una mejora medida (menos lookups/locks) sin mover el recall | `docs/dev/tasks/FIND-1105.md` | 3d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-691 | 7 | `vanta-memory/src/context_engine/` · `vanta-memory/src/ingest/merge.rs` | ADV-1057 en wave 0 (`vanta-memory` core) | uno de los 3 cortes ejecutables (DiscardReason, DeliveryLedger mínimo o MergeOp cerrado) queda entregado con tests | `docs/dev/tasks/FIND-691.md` | 3d | 🔴 2-4sem | 🟡 Media | 🟨 | ✅ COMPLETED |

### Task 1: FIND-217 - runbook de desastres sin enlazar

- **Verificación real:** ✅ CÓDIGO-REAL — el runbook cubre lo que dice la fila (severidades `:19-27`, escalación `:438-445`, post-incident `:410-423`); el residual real: `README.md` no lo enlaza (la tabla Documentation `:597-609` lista 11 operaciones sin DR/BACKUP; `:164` enlaza SECURITY.md pero no el runbook), `.github/SECURITY.md` (27 líneas) no lo menciona, y la divulgación solo apunta a GitHub Advisories.
- **Medición:** `grep -c 'DISASTER_RECOVERY_RUNBOOK' README.md .github/SECURITY.md` → 0 y 0
- **Gate Justificación:** un runbook que nadie encuentra en una emergencia no sirve; fix docs-only de 3 líneas.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. markdownlint en la fila de tabla; 2. URLs con case inconsistente (VantaDB vs Vantadb); 3. `.github/SECURITY.md` tiene la tabla de versiones stale (no tocarla sin medir).
- **Pre-mortem:** se agrega el link en un sitio y no en el que se lee en una urgencia.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (check-docs/check-links) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | link en el sitio equivocado | README tabla + SECURITY.md + operations/SECURITY.md | verify |
  | 🟢×🟡 | markdownlint | correr el gate antes del commit | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fila en `README.md:597-609`, línea en `.github/SECURITY.md` tras `:17`, y opcional en `docs/user/operations/SECURITY.md:504`.

### Task 2: FIND-1057 - StorageEngine de 29 campos

- **Verificación real:** ✅ CÓDIGO-REAL — `src/storage/engine/mod.rs:330-494`: **29 campos** (incluye `_crypto_guard` bajo `encryption`). Grupos: persistencia 7, índices 6, locks 7, config/gobernadores 4, cache 1, txn 1, runtime 3. Ya extraídos `CacheLayer`, `TxnManager` y facades (`IndexCoordinator`/`IndexReader`/`VectorStoreService`/`WalCoordinator`); `hnsw` tras `ArcSwap` y `wal` tras `Arc<ShardedWal>`. Accesos en `engine/`: hnsw 55, backend 42, cache 40, vector_store 28, wal 14.
- **Medición:** `$l = Get-Content src/storage/engine/mod.rs; ($l[329..493] | Select-String '^\s{4}(pub(\(crate\))? )?[a-z_]+:').Count` → 29
- **Gate Justificación:** un cambio de persistencia toca init/insert/maintenance a la vez; extraer por fases reduce el radio sin cambiar comportamiento.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. 2 sitios de construcción (`init.rs:250,1224`) + `Drop` (`mod.rs:2291`); 2. el orden de locks se cita por nombre de campo; 3. accessors pueden ocultar errores de compilación.
- **Pre-mortem:** el refactor rompe el hot path o el orden de locks; se hace de una sola vez.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`nextest -p vantadb -E 'test(storage::engine)'` + clippy) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | hot path regresado | accessors `#[inline]`; sin cambio de comportamiento | verify |
  | 🟢×🟡 | locks desordenados | no tocar `insert_lock` ni `sdk_*` | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fase 1 `PersistenceState { wal, vector_store, segment_registry, data_dir }`; Fase 2 `SecondaryIndexes { hnsw, pending_hnsw_batch, edge_index, scalar_index, label_intern, tag_key }`; compilar entre fases.

### Task 3: FIND-656 - group_by en bindings y graphrag nativo

- **Verificación real:** ✅ CÓDIGO-REAL con matices — `graphrag_search` YA está expuesto en PyO3 (`vantadb-python/src/lib.rs:1841`, firma `:1834-1840`); falta `group_by`: `search` (`:1613`) y `search_multi` (`:1722`) lo hardcodean a `None` (`:1662`, `:1768`) aunque el core lo soporta (`MemorySearchRequest.group_by: Option<GroupByConfig>`, `vector_types.rs:164`; `GroupByConfig{field, group_size}` `:44`). El eval usa una heurística Python (`eval_longmemeval.py:17-20,501-552`) en vez de la API. El pipeline nativo no expone `group_by` ni filters en sus semillas (`graphrag/seed.rs:22-29`).
- **Medición:** `rg -n 'group_by: None' vantadb-python/src/lib.rs` → 2; `rg -c 'hybrid_graphrag' evals/eval_longmemeval.py` → varios
- **Gate Justificación:** el binding falta aunque el core ya lo tiene: exponerlo es aditivo y desbloquea la ablación nativa.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. cambiar la ablación mueve cifras publicadas (§23.3 certificadas) → brazo NUEVO, no reemplazo; 2. no tunear contra el holdout 500q; 3. coste 500q × 23867 sesiones.
- **Pre-mortem:** se reemplaza el brazo certificado y se pierde comparabilidad; el group_by no llega al pipeline y el dedup sigue en Python.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`eval_longmemeval --self-test` + tests PyO3) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | cifras certificadas movidas | ablación aditiva con su JSON propio | verify |
  | 🟢×🟡 | group_by inútil en graphrag | dedupe post-hoc o añadir al pipeline, documentado | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Colisión de ID: `core-engine.md:1512` registra OTRO FIND-656 (campos pub de StorageEngine). Matiz: `md`

### Task 4: FIND-166 - prosa del harness post-HARD-07

- **Verificación real:** ✅ CÓDIGO-REAL en 2 de 3 puntos, REFUTADO el tercero — `C0-unified.md:49` dice `REVIEW → ACCEPT` sin la nota de mecanización: `rg -c 'validateReviewAccept|MECANIZADO' C0-unified.md` → 0 (el `.mjs:25-27,75` sí la tiene; `parity-check.mjs:1-9` no compara texto de guardas). `recitation-template.md:6,57-64` lista **6** claves MCP y el schema real tiene **7** (`campaign-server.mjs:1358-1373`, incluida `review :1365`). `iter-loop-tools.md:335` hoy no tiene HARD-07 (0 hits): se retira el sub-ítem. El `.md` nunca se sincronizó tras `4546478`.
- **Medición:** `rg -c 'validateReviewAccept|MECANIZADO' .opencode/task-system/C0-unified.md` → 0; `rg -n 'review' .opencode/task-system/prompts/recitation-template.md` → 0 en la tabla
- **Gate Justificación:** la prosa del harness enseña un contrato anterior al gate real; fix de 3 líneas.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. Gate H hoy rojo por otro carril (15 violaciones H-08 ajenas) → `SKIP=harness-contract` solo con eso declarado; 2. números fijos que vuelven a envejecer; 3. `iter-loop` sin prosa a re-anclar.
- **Pre-mortem:** se fija 7 y vuelve a envejecer; se rompe el harness por tocar el `.md` equivocado.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`harness contract`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | número que envejece | quitar el número fijo: citar el schema por comando | verify |
  | 🟢×🟡 | Gate H ajeno | declarar el rojo ajeno en el commit | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** (1) nota HARD-07 en `C0-unified.md:49`; (2) tabla de recitación: 6→comando + fila `review`; (3) `iter-loop-tools.md`: anotar retiro.

### Task 5: FIND-280 - dream-promote derived y cuarentena

- **Verificación real:** ✅ CÓDIGO-REAL (3/3) con líneas corregidas — `Dreamer::consolidate` devuelve `Vec<MemoryRecord>` (`dream/mod.rs:288`) del tipo de `core/abstractions` que **no tiene** `confidence_class`/`derived_from` (`types.rs:80-139`); `record_input` escribe `Asserted` + `derived_from: None` salvo `Update` (`l1_writer.rs:753-763,656`) → un `Add` de sueño nunca sale `Derived`. `MemoryInput.quarantine: bool` (`record.rs:317-322`) con `by` hardcodeado (`memory.rs:1690,3614-3645`); no hay gate en `DreamConfig` ni `MemoryGovernanceCfg`; `derived_promotion` valida la razón pero ningún path lo emite. `import_md_dir` llama `import_records(changed, false)` (`md_import.rs:446`).
- **Medición:** `rg -n "derived_promotion" --glob "*.rs"` → 6 hits, 0 emisores; `rg -n "quarantine" vanta-memory/src/core/dream/mod.rs` → 0
- **Gate Justificación:** la semántica de confianza derivada es contrato de recall (V1/V4) y hoy no se expresa.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. `run.json` cambia de formato → serde-default y excluir los campos de `canonical_payload`; 2. cuarentena excluye de recall → default ON oculta promociones hasta revisión; 3. cap FIND-1066 puede rechazar.
- **Pre-mortem:** se rompe el replay de `run.json`; los padres borrados hacen fallar la promoción en vez de degradar.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`dreaming` + `l1_semantics_v2` + `quarantine_containment` + `importers`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | run.json incompatible | `#[serde(default)]` + test de lectura vieja | verify |
  | 🟢×🟡 | recall vacío por cuarentena | gate configurable con default documentado | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Brazo `Add` de `promote_dream_run` construye `StoredConfidence{class: Derived, score: None, derived_from}` (ya lo acepta `put_record_with_options`); T1b: `quarantine_reason/by` en `MemoryInput` + `DreamConfig.quarantine_derived_promotions`; T1c: parámetro en `import_md_dir`.

### Task 6: FIND-298 - ingestores html/pdf/docx

- **Verificación real:** ✅ CÓDIGO-REAL con una fila stale — `default_ingestors()` registra 4: txt, json/jsonl, csv, md (`src/wiki/ingestors.rs:599-606`); dispatch por extensión exacta (`:631-636`) vía `collect_text_files` (`sources.rs:130-149`): html/pdf/docx se descartan EN SILENCIO en `accept` (ni error ni warning). La fila dice "txt/json/csv" pero md entró después (`c7be87532`).
- **Medición:** `rg -ni 'html|pdf|docx' src/wiki/ingestors.rs` → 6 hits, todos doc-comments, 0 impl; `rg -n 'html2text|pdf-extract|docx|quick-xml|flate2' Cargo.lock` → vacío
- **Gate Justificación:** html no exige dep nueva (nom ya presente) y el silencio del descarte es peor que un warning; pdf/docx sí exigen dep → Gate D.
- **Gate Result:** ✅ DO (html ahora; pdf/docx con decisión)
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. dep nueva = Gate D + licencia en deny + superficie wasm; 2. html malicioso (entity expansion antes del budget) y zip-bomb en docx/pdf; 3. `public-api.txt` cambia al re-exportar.
- **Pre-mortem:** se infla el presupuesto de memoria con un html grande; un panic del parser tumba el proceso (los Err se saltean, los panics no).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`nextest -p vantadb wiki` + `wiki_ingestors` + public-api) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | parser panic con input corrupto | catch_unwind en el ingestor y budget antes del parseo | verify |
  | 🟢×🟡 | dep no aprobada | html nativo primero; pdf/docx quedan FIND | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `HtmlIngestor{ext:[html,htm]}` con state machine std/nom → delega en `TxtIngestor.ingest`; pdf/docx exigen `pdf-extract`/`zip+quick-xml` (Gate D). Registrar en `default_ingestors()`, re-exportar en `src/wiki/mod.rs:27-29`.

### Task 7: FIND-303 - transporte de sync y merge (corte 3d)

- **Verificación real:** ✅ CÓDIGO-REAL parcialmente cubierta por el corte propuesto — hay `merge_record` en Rust (`src/sdk/api/memory.rs:3229`, `merge_lock :3287`, `put_record_exact_admitted :3324`) con política pura `resolve_merge` (`src/sdk/merge.rs:110-146`, orden total `(updated_at_ms, content_bytes)`) y 21 tests (`merge_tests.rs` 10 + `memory_multi_writer.rs` 11); ADR-0055 accepted. FALTAN: bindings (0), HTTP (sin ruta), transporte con receptor (`wal_shipping.rs:149-189` es push unidireccional) y vector clock (0 código).
- **Medición:** `rg -n "fn merge_record" src/sdk/api/memory.rs` → 3229; `rg -n "vector_clock|VectorClock|crdt" src` → 0 código
- **Gate Justificación:** el corte de mayor valor (endpoint + MCP) es prerequisito de cualquier transporte y cabe en 3d.
- **Gate Result:** ✅ DO (corte único de 3d; el resto queda en la fila)
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. skew de reloj invierte orden causal (ADR-0055 límite 1); 2. el perdedor del conflicto no se persiste (sin conflict log); 3. `put` vs merge no serializa y el endpoint no debe ackear antes del sync.
- **Pre-mortem:** se ackea antes del fsync; se reimplementa merge en el binding en vez de llamar al SDK.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`memory_multi_writer` + server router/ttl + mcp) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | reloj invertido | documentar límite y usar el orden total actual como fallback | verify |
  | 🟢×🟡 | perdedor perdido | registrar conflict log si se decide (FIND) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Corte: `POST /api/v2/records/merge` (patrón `records_put` `handlers.rs:241`/`import_v2`) + tool MCP `memory_merge` que llame `merge_record` y devuelva `MergeResult`. Vector clocks y receptor del event-log quedan para la épica.

### Task 8: FIND-1107 - EncryptionContext tipado

- **Verificación real:** ✅ CÓDIGO-REAL — `PROCESS_KEYS: OnceLock<Mutex<HashMap<PathBuf, Option<Arc<Zeroizing<Vec<u8>>>>>>>` (`src/crypto.rs:359-370`) + tablas paralelas `DETECTED_MODES :415-423` y refcount `ACTIVE_CRYPTO_HANDLES :441-449`, purga RAII `ProcessCryptoGuard::acquire :465`/`Drop :474-495` con orden de locks fijo `:489-492`. Falta: contexto tipado (scope/op/epoch); `process_decision :502-510` cae en silencio a fuentes si hay >1 base.
- **Medición:** `rg -n 'EncryptionContext' src/` → 0; `rg -n 'register_process_key' src` → 6 call sites
- **Gate Justificación:** sin generación, un guard viejo puede evictar el registro nuevo de la misma raíz.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. doble liberación/fuga del material; 2. purga cruzada entre handles del mismo root; 3. tocar los 4 write paths sin romper FIND-593 (epoch durable antes de cifrar) ni la barrera read-only.
- **Pre-mortem:** el `Drop` purga la entrada equivocada y aparece un panic de clave ausente; se retiene el lock durante fsync.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`crypto` + `registry` con `--features encryption,failpoints` + clippy) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | fuga/doble free | Arc + Zeroizing; test de refcount existente `crypto.rs:2143` | verify |
  | 🟢×🟡 | purga cruzada | generación por root con test | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `EncryptionContext { root, generation: u64, material: Option<Arc<Zeroizing<Vec<u8>>>>, detected: Option<bool> }` propiedad de `DbEncryption` (`init.rs:1123-1150`) pasado a los 4 artefactos; `Drop` purga solo su generación.

### Task 9: FIND-1106 - atribución de fsync y decisiones de cifrado

- **Verificación real:** ✅ CÓDIGO-REAL con #8 REFUTADO tal cual — #3 `EncryptionUnsupported` (`error.rs:427`, mapeada `:486`) SOLO se construye en tests (`crypto.rs:2073,2102` en `mod tests :1379`); #6 `EncryptionStream` `#[deprecated(since="0.9.1")] pub` (`crypto.rs:1115-1119`, consumidor único `vfile.rs:17,1582`, 0 líneas en el golden porque corre con features default); #8 el cold start YA se mide (`encrypted_p99.rs:675-680`, §22.5) pero los fsync del path de creación (`init.rs:1299-1306`: `ensure_dek` ×4 → `persist` con `sync_all` `registry.rs:899` + fsync de dir `:861`) no quedan atribuidos.
- **Medición:** `rg -n 'EncryptionUnsupported' src/` → 4 líneas (2 de tests); `rg -n 'EncryptionStream' src/ tests/api/public-api.txt` → 20 en src, 0 en golden
- **Gate Justificación:** la atribución es medición pura sin API nueva; #3/#6 son Gate D.
- **Gate Result:** ✅ DO (medición; Gate D para #3/#6)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. gates de API ciegos a la superficie `encryption` (corren con default features); 2. §22 es de 2026-11-28, anterior a FIND-593; 3. fsync por epoch en el path de escritura.
- **Pre-mortem:** se mide el reopen (que no persiste) y se concluye que los fsync no cuestan.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (medición + propuesta para Gate D) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | medir el path equivocado | medir creación (ensure_dek), no reopen | verify |
  | 🟢×🟡 | retirar API sin señal | proponer un gate de features en el task file | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** #3/#6 → Gate D (contrato de error público y retiro de API); la atribución de fsync es el trabajo ejecutable.

### Task 10: FIND-302 - erasure L1 end-to-end

- **Verificación real:** ✅ CÓDIGO-REAL (las 3 piezas abiertas) — el write path L1 serializa el payload en claro (`l1_writer.rs:768`) y hace `db.put` sin sellar (`:815`); `seal` solo produce blobs caller-held (`erasure.rs:148-156`, límite `:424`) y `erase_scope` destruye solo el registro DEK (`:191-197`); el registry de `erasure.rs:41-141` es aparte del `KeyRegistry` (`src/crypto/registry.rs`, que sí persiste epoch antes de cifrar pero su `Artifact` no tiene variante de scope de memoria `:75-84`). `RollbackReport` es plano (`rollback.rs:45-61`): sin recibo verificable. Firma fuera de alcance (`erasure.rs:426`). Extra: `cascade_forget.rs:554-565` emite recibo con scope `session_id` que nadie creó → recibo `not_found` desacoplado del borrado real.
- **Medición:** `rg -n 'seal|open' vanta-memory/src/core/record/l1_writer.rs` → 0; `rg -n 'RollbackReport' vanta-memory/src` → solo su definición/uso de reporte
- **Gate Justificación:** erasure es un invariante GDPR y hoy el payload L1 vive en claro fuera del scope del DEK.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. erasure = datos ilegibles irreversiblemente (merge targets, linaje, rollback fallan); 2. embeddings e índices text/sparse derivan del plaintext y no quedan cubiertos → erasure incompleta salvo que se declaren; 3. copias fuera del store (backups/WAL/snapshots).
- **Pre-mortem:** se sella y se pierde la clave de un registro vivo; el recibo dice borrado cuando no lo está.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`erasure` + `rollback` + `gdpr_cascade_forget` + e2e write→erase→recall vacío) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | pérdida de datos vivos | scope por registro y e2e write→erase→vacío | verify |
  | 🟡×🟡 | erasure incompleta | declarar índices/copias fuera de cobertura en el task file | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | 1 | Envelope sellado en `record_input` + opener en `l1_reader`; recibo de rollback (sha256 + re-scan); cascade con scope real; review P2-01 ronda 1 (❌ R1) → ronda 2 (✅ APPROVE) | `erasure` 11 · `erasure_l1` 1 · `rollback` 12 · `gdpr_cascade_forget` 1/2 · lib 471 · `dreaming` 18; clippy/fmt verdes | cargo nextest · vanta-review |

  **Notas:** Sellar en el único punto de escritura `record_input` (`l1_writer.rs:705-780`) y abrir en `l1_reader`; envelope `{scope, blob}` reusando `seal`/`open`; recibo sha256 canónico + re-scan (patrón `finalize`/`verify` de `erasure.rs`); firma → vanta-audit.

### Task 11: FIND-670 - coste real del cifrado

- **Verificación real:** ✅ CÓDIGO-REAL con premisa REFUTADA para HEAD — los +31/+50/+92 % existieron (2026-11-28) pero FIND-598 se cerró el 2026-11-30 (`1db483a3f`): `SegmentMirror` deja la indirección de lectura en 0 % (`reads=0`) y el gate de §22.8 da mediana −2,5 %/+0,4 %/−6,0 % ⇒ cumple el ≤15 % (no certificable: la caja estaba al 3-97 % de carga ajena). La corrida original era ruidosa (otro carril compilando) y su gate salió INCONCLUSO. Queda: techo del espejo a ~1M nodos, cold start +31,34 % sin re-medir post-espejo, p50 y flush bimodal sin atribuir.
- **Medición:** `ENCRYPTED_P99_SCALE=25000 ENCRYPTED_P99_RUNS=1 cargo bench -p vantadb --bench encrypted_p99 -j 2` (intercalado) → a re-correr en máquina calma
- **Gate Justificación:** la fila publica un número que ya no aplica; re-medir en calma decide si queda algo.
- **Gate Result:** ✅ DO (re-definida: re-medición y atribución)
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. ruido de la máquina → conclusión falsa; 2. el techo del espejo (256 MiB) es real a ~1M nodos; 3. nunca debilitar el cifrado por velocidad.
- **Pre-mortem:** se "optimiza" un coste que ya no existe; se cuantiza y se rompe la exactitud sin test de recall.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (re-medición registrada + decisión) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | ruido | 3+3 intercalado en calma; declarar la carga | verify |
  | 🟢×🟡 | cuantización insegura | re-ranking AEAD exacto + test de recall que falle antes | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Before: `evals/results/encrypted_p99_2026-11-28.json`; after: `evals/results/encrypted_p99_2026-11-30_find598_step4.json` + `find598_step4_gate.ps1`. Contador hits/misses solo para la ruta de caché (cuando el espejo se rechaza).

### Task 12: FIND-255 - port wasm de la capa cognitiva

- **Verificación real:** ✅ CÓDIGO-REAL con líneas envejecidas — `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features` falla en `getrandom 0.3.4` ("wasm_js backend requires the wasm_js feature", por ahash/rand_core de vantadb); con `--features vantadb/wasm` **pasa** (27,7 s). Gaps re-medidos: (4) `llm-driver` → `E0433 cannot find blocking in reqwest` (`adapters/standalone/llm_runner.rs:127`); (5) `embeddings` → `E0432 unresolved import reqwest::blocking` (`src/llm.rs:24`); (2) `SystemTime::now()` compila pero paniquea en wasm32-unknown-unknown sin web-time (`managed_timer.rs:26`, `offload/reclaimer.rs:63`, `core/record/lifecycle.rs:287`, `core/conversation/l0_recorder.rs:719`, `context_engine/spill.rs:174`); (3) `std::fs` en `seed/mod.rs:81`, `seed/md_import.rs:123`, `ingest/runner_config.rs:263`; extras: `jiff::Timestamp::now()` (`cascade_forget.rs:136`, `erasure.rs:499`) y `Instant::now()` (`pipeline_worker.rs:149`).
- **Medición:** `cargo check -p vanta-memory --target wasm32-unknown-unknown --no-default-features --features wasm --locked` → a re-correr al cerrar
- **Gate Justificación:** es un contrato de portabilidad medible con check reproducible.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. cfg drift rompe el build nativo; 2. dev-deps contaminando el check wasm de tests; 3. `http-server` usa tokio spawn_blocking (no en wasm).
- **Pre-mortem:** se agregan cfgs y el build nativo se rompe; el check pasa solo con flags mágicos externos.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`cargo check` nativo + wasm32 + tests) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | build nativo roto | correr ambos checks en cada step | verify |
  | 🟢×🟡 | flags externos | feature propia `wasm` en vanta-memory/Cargo.toml | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | 1 | wasm feature + web-time/jiff js + gates fs/llm + helper now_ms portable | contrato wasm ✅ · nativo ✅ · 832 tests ✅ · clippy/fmt ✅ · review ✅ approve | cargo check / nextest / vanta-review |

  **Notas:** feature propia `wasm = ["vantadb/wasm"]`; `web-time` bajo target wasm + helper `now_ms()`; `#[cfg(not(wasm32))]` + stub con error explícito para fs (precedente `utils/fs.rs:71`); reqwest target-specific o `compile_error!` → LLM-free/keyword-only en wasm.

### Task 13: FIND-122 - router determinista de retrieval

- **Verificación real:** ✅ CÓDIGO-REAL con lectura original REFUTADA — el storage del perfil existe (`SearchProfileMode { Keyword, Vector, Hybrid }` `search_profile.rs:35-43`, pesos `:73-91`), pero es una perilla EXPLÍCITA: `fusion::search_mode` (`src/sdk/search/fusion.rs:58-60`) solo lee `request.search_profile` (default Hybrid). El único "router" es `planner::classify(text?, has_vector?)` (`planner.rs:147-156`): determinista pero trivial (presencia de inputs), sin features de query ni brazo grafo/temporal/sparse, y **sin caller de producción** (`SearchRoute` solo en tests `:742-767`).
- **Medición:** `rg -n 'SearchProfileMode|RRF_K|CANDIDATE_MULTIPLIER' src/search_profile.rs` → las constantes; `rg -n 'classify(' src --glob '!*tests*'` → 0 callers de producción
- **Gate Justificación:** un router real es el contrato que la fila pide, y puede ser puro y opt-in.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. cambiar el default mueve `(key, score)` y recall publicados (baseline `09029e78e3467e6d`); 2. un clasificador por heurísticas es difícil de testear exhaustivamente; 3. puede degradar queries que hoy funcionan.
- **Pre-mortem:** se activa por default y los números de recall cambian; la tabla de features es ambigua.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`nextest -p vantadb -E 'test(search)'` + tabla de routing) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | recall movido | opt-in (solo sin `search_profile` + flag) y default Hybrid intacto | verify |
  | 🟢×🟡 | heurística mala | tabla de casos con locomo (si corre) o unit tests por feature | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Clasificador puro `features → SearchProfileMode` en `search_profile.rs`, usado como fallback en `search_mode` cuando el caller no pasa mode. Reusar `SearchRoute`/`classify` como semilla.

### Task 14: FIND-301 - RBAC por acción

- **Verificación real:** ✅ CÓDIGO-REAL — `rbac.rs:17-27` tiene `NamespaceRead/Write` pero **no `NamespaceDelete`** (rg → 0); `middleware.rs:293` mapea DELETE a `AccessMode::Write` (comentarios `:286,:300-301` dicen "strict per-action ... is FIND-301"); `router.rs:161-163` roles hardcodeados y `:167-187` solo registra `namespace_read/write`; `config.rs:309-315` `RbacRoleCfg` sin delete ("write covers delete in v0.9.0"). Trust: `records_search`/`records_list` (`handlers.rs:487,625`) no filtran trust.
- **Medición:** `rg -n NamespaceDelete src` → 0; `rg -n "strict per-action separation is FIND-301" src/server/middleware.rs` → `:286`
- **Gate Justificación:** hoy un rol writer borra sin permiso de borrado y el retrieval HTTP ignora trust.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. romper credenciales existentes si delete pasa a estricto de golpe → fallback a write; 2. cambio de semántica de auth = ADR; 3. trust en retrieval requiere store de clasificación + decisión de wire.
- **Pre-mortem:** se exige delete estricto y los `writer` actuales dejan de borrar; el filtro de trust oculta resultados legítimos.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`rbac_namespace` 26 + `lib rbac` 9 + `cli_server_auth_tests` 27) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | credenciales rotas | fallback a write si el rol no declara namespace_delete | verify |
  | 🟢×🟡 | trust oculta hits | opt-in o solo `User`, con ADR | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `AccessMode::Delete` + `Permission::NamespaceDelete(String)`; fallback a write; `RbacRoleCfg.namespace_delete` aditivo; trust en search/list → ADR.

### Task 15: FIND-399 - nombres de workflow viejos en docs

- **Verificación real:** ✅ CÓDIGO-REAL con conteos matizados — **99 ocurrencias en 19 `.md`** (no 100/24; varios docs citados desaparecieron en `255db8208`) con 9 nombres viejos. Workflows reales: `certification.yml`, `docs-gates.yml`, `platform-ops.yml`, `ci-rust.yml` (fuzz y heavy-bench viven dentro). Focos: `TEST_MAP.md` 23, `index.md` 16, `master-index.md` 14, `CI_POLICY.md` 10, `ADR-0030` 9.
- **Medición:** el one-liner de la fila (docs vivos sin archive/plans/tasks/avance/reviews/research) → 99 matches
- **Gate Justificación**: los runbooks nombran workflows inexistentes; el barrido es mecánico con allowlist histórica.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. un sed ciego pisa menciones históricas legítimas (`CI_POLICY.md:671,701-703,1085`, `gate-docs-21.md:15`); 2. `ADR-0030` es accepted (errata, no edición); 3. renombrar runbooks rompe inbound links (`master-index.md`, `gate-docs-links.md:7`, `gate-docs-secrets.md:7`).
- **Pre-mortem:** se borra una referencia histórica y se pierde el registro; se rompen links al renombrar.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`check-docs` + `check-links` + `gen-index --check` + markdownlint) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | histórico pisado | allowlist histórica y test final con rg | verify |
  | 🟢×🟡 | links rotos al renombrar | tocar runbooks + inbound juntos | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Mapeo: `heavy-certification(-50)`→`certification.yml`, `gate-docs(-21)`→`docs-gates.yml`, `sec-codeql(-30)`→`platform-ops.yml`, `ci-rust-10`→`ci-rust.yml`, `fuzz-40`/`heavy-bench-nightly-51`→`nightly.yml`. Reusar `complete/FIND-174.md` (73bb7e602) como precedente.

### Task 16: FIND-305 - sharing en server/MCP y recall por grant

- **Verificación real:** ✅ CÓDIGO-REAL con punteros obsoletos — sharing solo SDK (`src/sdk/api/sharing.rs:162-462`, 8 ops, 10 tests); server/MCP: 0 exposición (`rg share_asset|grant_access|check_access|get_shared|put_shared` en mcp/server/vanta-memory/proxy → sin hits; `AuthIdentity` se resuelve `state.rs:329-346` pero ningún handler de records/search lo consume `router.rs:210-230`); recall sin ACL (`auto_recall.rs:772-812` filtra labels y policy, `RecallConfig :306` sin grant); la fila `EXE-07` no existe (solo referencias). Punteros stale: `state.rs:294-311` es AuditState.
- **Medición:** `rg -n "check_access|PermissionChecker" vanta-memory` → 0; `rg -n "EXE-07" --hidden -g '!.git'` → solo referencias
- **Gate Justificación:** sharing sin superficie server/MCP no sirve a los consumidores reales y el recall ignora permisos.
- **Gate Result:** ✅ DO (corte: exposición server con gate admin + recall opt-in)
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. `Transport`/`Service` sin `user_id` → política explícita (deny por defecto rompe clientes); 2. 403 sobre records cambia el contrato HTTP → ADR; 3. coste de `check_access` por record → solo opt-in.
- **Pre-mortem:** se rompe el HTTP de records para todos los no-usuario; el recall se vuelve lento.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`sharing` + `cli_server_auth_tests` + `rbac_namespace` + vanta-memory) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | HTTP roto para no-usuario | opt-in / solo `User` y ADR | verify |
  | 🟢×🟡 | recall lento | check solo con opción activa | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Server: `Extension<AuthIdentity>` en records get/put (`router.rs:210-222`), `db.check_access` (`sharing.rs:396-412`), deny→403; search post-filtrado; gestión detrás del RBAC admin. vanta-memory: campo opt-in en `RecallConfig` (default byte-idéntico) + `check_access` por record en `read_scoped_records`. Cascada EXE-07: post-1.0 (`MGR-13.md:29`).

### Task 17: FIND-304 - N>2 credenciales y cuota bulk

- **Verificación real:** ✅ CÓDIGO-REAL — L1 solo acepta `api_key`+`alt_api_key` (`middleware.rs:138-150`) y JWT (`:156-159`); `token_role_map` ya soporta N tokens (`:227`) pero se consulta DESPUÉS de L1 → una 3.ª credencial nunca autentica. Config: 3 slots (`config.rs:1416-1432`, env `:2074-2088`). Roles solo programáticos (`RbacCfg` `:264-275`, `with_rbac_config :2738`), sin loader env/TOML (`HTTP_API.md:59-63`). Cuota `max_records_per_namespace` (`config.rs:1358`) se aplica en `check_*_quota` pero `bulk_import_stream` inserta directo con `engine.insert` (`memory.rs:4393`), saltándose check y `doc_count`.
- **Medición:** `rg -n 'api_key|alt_api_key|jwt_secret' src/server/middleware.rs` → 3 slots; `rg -n 'engine\.insert' src/sdk/api/memory.rs` → bulk incluido
- **Gate Justificación:** un `token_role_map` que no autentica es una trampa de config; el bulk sin cuota es un OOM esperable.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. romper el fail-closed de FIND-1044 (toda rama nueva de L1 debe devolver 401 genérico sin oráculo); 2. comparar tokens en tiempo constante sin loguearlos; 3. pre-check all-or-nothing del bulk cambia la semántica por chunk.
- **Pre-mortem:** una rama nueva de autenticación acepta sin credencial; el bulk se vuelve no atómico.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`auth_tests` + `rbac_namespace` + `quota_records` + `server_auth_rotation`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | fail-open nuevo | test de 401 genérico por rama | verify |
  | 🟢×🟡 | bulk no atómico | pre-check all-or-nothing documentado | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** (1) en `key_ok`, si el token no es primaria/alt, buscar en `token_role_map` con `ct_eq` (fail-closed); (2) `check_batch_namespace_quota` tras validar dimensiones (`memory.rs:4259-4269`) y actualizar `doc_count` por key fresca; (3) parsear `rbac` de TOML a `RbacCfg` + env `VANTADB_RBAC_FILE`.

### Task 18: FIND-1105 - insert_hnsw domina el hold

- **Verificación real:** ✅ CÓDIGO-REAL (hipótesis de dónde, medida la dominancia) — `insert_hnsw` (`src/index/graph/core.rs:433-610`) es el add completo: `search_layer` 2× por capa (`:545,567`), `select_neighbors` (`:589`), `connect_layer_neighbors` (`:593`), `set_neighbors` (`:598`). El camino batch (`insert_hnsw_leveled`, `insert.rs:578-594`) solo precalcula niveles → un add por nodo bajo el mismo `insert_lock`. El tiempo va a miles de accesos DashMap (`layer.rs:143,230`), mantenimiento inverso (`try_add_and_get_if_full` + `shrink_neighbors`, `core.rs:796-825`), allocs por insert (`visited` HashSet, heaps, `inline_cache.clone`). El mutex RNG es µs. Sin flamegraph: el desglose fino es hipótesis.
- **Medición:** `cargo bench -p vantadb --bench ingestion_concurrent --features async-ingestion -- find1039_hold` → `b1_full` 3.355 vs `b1_no_hnsw` 0.0566 ms/op (98,3 %)
- **Gate Justificación:** es el cuello dominante del write path y hay bench para medirlo.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. recall/calidad HNSW; 2. determinismo (semilla 42; cambiar orden altera grafos golden); 3. formato HNSW v9 si cambia el layout de nodo.
- **Pre-mortem:** se micro-optimiza sin mover el número; se cambia el layout y se rompe el formato.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`nextest hnsw/index` + `storage --ignore-default-filter` + `snapshot_quiesce` 8/8 + bench before/after) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | recall baja | medir recall antes/después con el mismo dataset | verify |
  | 🟢×🟡 | formato tocado | no cambiar el layout en esta tarea | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Hipótesis priorizadas: (1) quitar lookups DashMap por vecino y reducir locks en shrink; (2) poolear visited/heaps (pool `take_nl` ya existe); (3) kernels SOA/batch si la distancia pesa a alta dim; (4) prefetch existe pero insert pasa `vector_store=None`; (5) bajar `ef_construction` como experimento recall/latencia. Medición: `find1039_hold` + flamegraph (samply/perf) sobre ~1k inserts.

### Task 19: FIND-691 - épicas post-0.10 (corte)

- **Verificación real:** ✅ CÓDIGO-REAL — las 5 épicas del corpus son gaps reales: `rg "DeliveryLedger|ContextBudget|DiscardReason|MergeOp|ContextId" --glob "*.rs"` → **0 matches**. `IntegratedContext { messages, report, mmd_injected, recall_injected }` (`context_engine/engine.rs:252-259`) sin estado de entrega; `CompactionReport` (`types.rs:62-69`) sin cuotas ni motivo de descarte; `RecallScope` solo `Session|Agent|Team` (`auto_recall.rs:288-298`); `put_page` sin revisión esperada; `MergeDecision` solo `Write|Skip` (`ingest/merge.rs:27-32`).
- **Medición:** `rg -c "DeliveryLedger|ContextBudget|DiscardReason|MergeOp|ContextId" --glob "*.rs"` → 0 (5/5 abiertas)
- **Gate Justificación:** el owner las sacó de v0.11.0 y son 2-4sem; un corte de 3d con una pieza aditiva tiene valor y riesgo bajo.
- **Gate Result:** ✅ DO (corte único de 3d: la pieza más valiosa)
- **Shape Up:** problema correcto · appetite 3d · es ahora (última wave).
- **Top 3 riesgos:** 1. son épicas de arquitectura (1/3/4 requieren spec antes); 2. CAS/publicación toca rutas destructivas; 3. sin owner que valide el diseño.
- **Pre-mortem:** se elige una pieza que exige spec y se queda a medias; se rompe el checkpoint JSON.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`cargo test -p vanta-memory context_engine` / `ingest::merge`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | corte que exige spec | elegir la pieza aditiva (DiscardReason o MergeOp) | verify |
  | 🟢×🟡 | checkpoint roto | no tocar el JSON global del checkpoint | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Las 3 más valiosas: (a) `DiscardReason` en `CompactionReport` (1-2d, aditivo); (b) `DeliveryLedger` mínimo (2-3d, namespace dedicado); (c) `MergeOp` cerrado con anti-replay (2-3d). Las 5 son épicas declaradas por el owner fuera de v0.11.0: el corte debe ser una y documentar el resto.

## Notas del run

- **Paso 0 (2026-12-18):** 20/20 digests por subagente read-only en tandas de 5 (Regla 10e). Re-definidas con evidencia: 217, 166, 670, 122, 399, 1106, 280, 255, 298, 301, 302, 305, 304, 303, 656, 1107, 1057, 691. **FIND-917 fuera del lote**: su fila ya estaba retirada y el techo quedó declarado con evidencia. **FIND-1105** queda como tarea (verificada).
- **plan-adjust [2026-12-18]:** 19 filas pasan a ✅ DO con alcance ajustado; ninguna se descarta. Tres tareas tienen Gate D declarado en su contrato (298 pdf/docx, 1106 #3/#6, 691 piezas de arquitectura) → si el Gate D no se aprueba en la corrida, se entrega la parte ejecutable + propuesta, como en FIND-309.
- **Backlog**: 41 filas al inicio del lote; las 19 de este plan se retiran al cerrarse.

~~~text
=== RECITATION FIND-1057 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-1057: parte StorageEngine (29 campos) en PersistenceState + SecondaryIndexes por fases, compilando entre fases
Estado: completed
Última acción: Refactor completo + verify (464 tests storage::engine) + review P2-01 approve + commit local 4ef580b57
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --lib -E 'test(storage::engine)' → 464 passed; cargo clippy -p vantadb --all-targets -- -D warnings OK; cargo fmt OK en archivos de la tarea
evidencia:
- claim: StorageEngine pasa de 29 a 21 campos directos (10 movidos, 0 perdidos, 0 duplicados) | evidencia: docs/dev/tasks/FIND-1057.md + commit 4ef580b57 | confianza: alta
- claim: Suite storage::engine verde en el árbol principal | evidencia: cargo nextest ... 464 passed | confianza: alta
artefactos: docs/dev/tasks/FIND-1057.md
invariantes: insert_lock y sdk_* siguen directos en StorageEngine; Drop intacto; orden global de locks válido por nombre
deuda: la fila 49 del plan subdeclara la zona real (24 archivos); follow-ups: guard de locks, seam de tag_key, sub-módulos para olas 2+
queda_pendiente: anotar la zona real en la fila del plan al marcar COMPLETED
Próxima tarea si completa: ninguna (wave 0)
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-280 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-280: dream-promote Derived + parents (MGR-12 §3.4/V1) y cuarentena T1b configurable
Estado: completed
Última acción: Commit local a8bdc976f: MemoryInput.quarantine_reason/by consumidos por put/put_batch; StoredConfidence derivado en el brazo Add de promote_dream_run con gate DreamConfig.quarantine_derived_promotions (default ON) y cuarentena derived_promotion/system:dream_promote; import md con MdImportOptions; 3 rondas de review P2-01 (final approve).
Resultado: OK
Próxima acción: ninguna: tarea cerrada; el orquestador actualiza la fila del plan y corre progreso
Contrato: verificacion: cargo nextest run --profile audit -p vanta-memory --lib --test dreaming --test l1_semantics_v2 --test md_roundtrip (827 passed) + -p vantadb --lib (3010 passed) + --test quarantine_containment --test importers (63 passed) + -p vantadb-mcp --test dream_tests (12 passed) + cargo fmt --check + clippy -D warnings; evidencia: docs/dev/tasks/FIND-280.md; artefactos: 5 archivos de código + task file; invariantes: run.json replay intacto, consolidación no muta L1, default sin linaje sigue Asserted; deuda: wire-schema.json sin los campos nuevos, SeedCounts.quarantined, re-export seed, flag CLI, gate en tool MCP; queda_pendiente: lane de docs para wire-schema.json; nextest --workspace bloqueado por disco lleno del entorno compartido
Próxima tarea si completa: FIND-298
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-298 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-298: ingestores html/pdf/docx
Estado: completed
Última acción: HtmlIngestor nativo (sin dep nueva), FIND-1108/1109, tests unit+integracion, snapshot public-api; review vanta-review ronda 2 APPROVE; commits 9b95b1db7 + 520129364
Resultado: OK
Próxima acción: ninguna: tarea completa; orquestador actualiza plan file
Contrato: verificacion: cargo nextest run -p vantadb wiki -> 60/60 passed | cargo nextest run -p vantadb --test wiki_ingestors -> 5/5 | public_api snapshot verificado con VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01 | cargo clippy -p vantadb --all-targets -- -D warnings -> clean | cargo fmt --check -> clean. evidencia: html en default_ingestors (src/wiki/ingestors.rs:989) sin dep nueva (git diff --stat Cargo.toml Cargo.lock -> vacio); pdf/docx con decision registrada (docs/dev/Backlog.md:191-192); review por agente distinto (docs/dev/tasks/FIND-298.md seccion Review). invariantes: proveniencia source/page/chunk via TxtIngestor; default_ingestors unica fuente de aceptacion; SOURCE_CHAR_BUDGET intacto; sin deps nuevas. deuda: FIND-1108 (pdf/docx parser deps), FIND-1109 (scan_local_sources entrega html crudo a vanta-memory). queda_pendiente: orquestador actualiza plan file y migracion avance/Backlog al cierre de campana.
Próxima tarea si completa: FIND-301
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-303 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-303: transporte de sync y merge (corte 3d) - endpoint HTTP de merge + tool MCP memory_merge
Estado: completed
Última acción: Commit local af0928aa1: POST /api/v2/records/merge + memory_merge MCP como glue sobre merge_record, con tests de convergencia; review P2-01 ronda 2 approve.
Resultado: OK
Próxima acción: ninguna: tarea cerrada; el orquestador actualiza la fila del plan y corre progreso
Contrato: verificacion: nextest --features server --lib (records_merge 3/3 + body_namespaces 6/6 + extract_namespace 1/1 + merge_result_wire 1/1 = 11/11) + memory_multi_writer 11/11 + vantadb-mcp 382 passed/1 skipped + clippy -D warnings limpio en ambos crates + check_openapi_parity/check_mcp_parity exit 0 + gen-index --check exit 0; invariantes: resolve_merge es la unica politica, no ack antes del commit durable, write path put/import intacto; deuda: bindings Python/WASM/TS, receptor del event-log, vector clocks, normalizacion de version en merge (core), references/api-reference.md stale
Próxima tarea si completa: FIND-1107
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1106 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-1106: atribución de fsync por epoch medida + #3/#6 documentados para Gate D
Estado: completed
Última acción: Probe FSYNC_PROBE/OPEN_PROBE en benches/encrypted_p99.rs (cfg-gated, self-check de disco) + doc de propuesta #3/#6 en docs/dev/research/find-1106-fsync-attribution-gate-d.md; review P2-01 vanta-review APPROVE
Resultado: OK
Próxima acción: ninguno (el orquestador actualiza gen-index/Backlog y archiva)
Contrato: verificacion: cargo bench -p vantadb --bench encrypted_p99 -j 2 --features encryption (escala 1000, runs 1) imprime FSYNC_PROBE epoch_persist_med_ms=3.9307 ensure_dek_noop_med_ms=0.0001 y OPEN_PROBE create_med_ms=409.5895 reopen_empty_med_ms=61.6270 delta_ms=347.9625; cargo check --benches con y sin encryption OK; clippy --all-targets --features encryption -D warnings OK; nextest --lib --features encryption,failpoints -E 'test(crypto) or test(registry)' -> 122 passed; nextest --lib (default) -> 3021 passed
evidencia:
- claim: el fsync por epoch es ~3,9 ms de mediana y no domina el coste de creación | evidencia: FSYNC_PROBE/OPEN_PROBE (benches/encrypted_p99.rs) + docs/dev/research/find-1106-fsync-attribution-gate-d.md §1 | confianza: alta (1 corrida, caja compartida)
- claim: #3 nunca se construye en producción y #6 solo lo usa un test | evidencia: rg (4 líneas / 20 vs 0 golden) + vfile.rs:1582,2712,2735 | confianza: alta
artefactos: docs/dev/tasks/FIND-1106.md · docs/dev/research/find-1106-fsync-attribution-gate-d.md · benches/encrypted_p99.rs
invariantes: no se debilita el cifrado; epoch durable antes de cifrar (ADR-0057 D3) intacto; sin API nueva; bench compila sin la feature
deuda: re-medición de §22 (FIND-670); gate de API para la superficie encryption (propuesto §4 del doc)
queda_pendiente: gen-index --write (orphan del doc/task file) y retiro de la fila del Backlog al cierre de campaña; campaign_update_task_state no se llamó (WIP del server inflado por task files archivados, bug conocido)
Próxima tarea si completa: FIND-302 (wave 3)
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-670 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-670: re-medicion en calma de BENCHMARKS 22 y atribucion de cold start/p50/flush
Estado: completed
Última acción: 3+3 intercalado medido (P1 E1 P2 E2 P3 E3, probe on, carga muestreada por corrida), 22.10 publicada con numeros/veredicto/atribucion, artefacto consolidado, review P2-01 ronda 1 (cambios) -> ronda 2 (approve), commit local 725f9637a
Resultado: OK
Próxima acción: ninguno: tarea cerrada; el orquestador actualiza la fila del plan, retira la fila del Backlog y corre progreso
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --lib --features encryption -E 'test(encrypted_read_path_copies_are_pinned) or test(mirror_reflects_writes_and_appends)' -> 2 passed; cargo clippy -p vantadb --bench encrypted_p99 --features encryption -- -D warnings -> limpio; cargo fmt --check -> rojo AJENO (vanta-memory/src/adapters/standalone/llm_runner.rs, sin relacion); node scripts/docs/check-links.mjs / check-docs.mjs -> mis archivos limpios (rojos preexistentes ajenos)
evidencia:
- claim: paridad del camino de lectura cifrado (medianas p50 -3.47 %, p95 -13.43 %, p99 -18.36 %, 3+3 con carga declarada) | evidencia: BENCHMARKS.md 22.10.1 + evals/results/encrypted_p99_2026-12-19_find670.json | confianza: media (banda no concluyente por carga ajena; el probe si es determinista)
- claim: el probe determinista atribuye 0 al camino cifrado por lectura (reads=0, aead/copy/mat/indirection 0.00 % de la pasada en las 3 corridas cifradas) | evidencia: evals/results/find670_{E1,E2,E3}.results.txt | confianza: alta
- claim: cold start +17.92 % mediano (~191 ms) = ~38 ms de 4 epochs de registry medidos (9.29-9.96 ms) + cota ~150 ms de AEAD/IO del reopen | evidencia: BENCHMARKS.md 22.10.3 + FSYNC_PROBE/OPEN_PROBE | confianza: media (resto no desglosado)
- claim: el flush bimodal de 22.5 no se reprodujo (6 corridas 0.174-0.354 s) | evidencia: MEDIAN de las 6 corridas | confianza: alta (dentro de la sesion)
artefactos: docs/user/operations/BENCHMARKS.md 22.10 · docs/dev/tasks/FIND-670.md · evals/results/encrypted_p99_2026-12-19_find670.json · evals/results/find670_run.ps1 · evals/results/find670_consolidate.mjs · evals/results/find670_load.txt · evals/results/find670_{P1,E1,P2,E2,P3,E3}.{results,log}.txt
invariantes: el cifrado NO se debilita por velocidad (AEAD y orden epoch-antes-de-cifrar intactos); cero cambios en src/**; el bench compila sin la feature encryption; todo numero con comando+entorno+fecha
deuda: techo del espejo = limite declarado (512 B/nodo a 100d => 256 MiB ~ 524k nodos); contador hits/misses del DecryptCache y desglose fino del reopen (~150 ms) quedan en src/** (fuera de zona)
queda_pendiente: Plan file: fila FIND-670 -> COMPLETED; Backlog: retirar la fila; progreso/avance: entrada de dominio (archivos compartidos fuera de la zona exclusiva de este carril)
Próxima tarea si completa: FIND-122
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-301 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-301: RBAC por acción (NamespaceDelete) y trust en retrieval HTTP
Estado: completed
Última acción: 6 steps ✅; commit local 27d1c2590 (índice aislado, verificado por contenido); review P2-01 de vanta-review: approve.
Resultado: OK
Próxima acción: Handoff: FIND-399 (wave 5) o próximo carril del orquestador.
Contrato: verificacion: `cargo nextest run --profile audit -p vantadb --features server --test rbac_namespace` 27/27 ✅ · `-p vantadb --lib rbac` 13/13 ✅ · `-p vantadb --features server --lib "server::routing::auth_tests"` 27/27 ✅ · `cargo fmt --check` ✅ · `cargo clippy -p vantadb --features server --all-targets -- -D warnings` ✅ | evidencia: NamespaceDelete mapea con fallback a NamespaceWrite (src/rbac.rs:91-108); RbacRoleCfg.namespace_delete aditivo (src/config.rs:316-320) registrado en router (src/server/router.rs:187-195); DELETE→AccessMode::Delete con coarse write intacto (src/server/middleware.rs:288-320) | artefactos: docs/dev/tasks/FIND-301.md | invariantes: toda credencial que borraba antes sigue borrando; sin write ni delete no se borra; admin bypassa; Bearer nunca al audit | deuda: regenerar tests/api/public-api.txt al cierre de la wave (golden compartido, job nightly) | queda_pendiente: fila del Backlog y entrada en docs/dev/avance (los maneja el orquestador/plan close)
Próxima tarea si completa: FIND-399
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-305 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-305: server/MCP exponen sharing con gate admin y el recall opt-in respeta grants
Estado: completed
Última acción: Steps 1-6 completos: PermDecision::permits_bulk_read, RecallConfig::enforce_grants + gate en read_scoped_records, DTOs + gate admin, /api/v2/sharing/*, gate por asset en records get/put/batch/merge + post-filtro de search. Verify full verde y review P2-01 R2 APPROVE. Commit local 89c9f7c6e.
Resultado: OK
Próxima acción: ninguno (tarea cerrada); el orquestador delega progreso/Backlog/docs
Contrato: verificacion: cargo nextest --profile audit -p vantadb --features server --lib server:: 134/134; --test rbac_namespace 28/28; -p vantadb --lib sharing 14/14; -p vanta-memory 835/835 (2 skipped); fmt/clippy 0. evidencia: [claim: gate por asset solo para User y 403 sin oraculo, evidencia: src/server/router.rs record_access_middleware + tests server::router, confianza: alta], [claim: recall opt-in por grant, evidencia: vanta-memory/src/core/hooks/auto_recall.rs enforce_grants + 3 tests, confianza: alta], [claim: gestion con gate admin RBAC, evidencia: src/server/state.rs sharing_admin_allowed + 4 tests, confianza: alta]. artefactos: [docs/dev/tasks/FIND-305.md, commit 89c9f7c6e]. invariantes: Transport/Service sin cambio; default recall byte-identico; gestion nunca sin admin. deuda: nit no-blocking de cobertura negativa de record_path_target. queda_pendiente: docs/api (SHARING/HTTP_API/MCP), tools MCP de sharing, snapshot public-api.txt, ADR 403, fila Backlog/avance/plan file.
Próxima tarea si completa: FIND-1105
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-304 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-304: N>2 credenciales autentican, el bulk respeta cuota y los roles cargan de TOML
Estado: completed
Última acción: 7 steps ✅: RED/GREEN de las 3 piezas (credencial N>2 con ct_eq, cuota+doc_count del bulk, loader RBAC TOML), verify (43/43 integración, 3198/3198 lib server, clippy y fmt del scope limpios), review P2-01 ronda 1 (❌ blocking: token en warn del error TOML) → fixes → ronda 2 (✅ approve), commit local 89bd7f582.
Resultado: OK
Próxima acción: ninguno: tarea cerrada; el orquestador actualiza la fila del plan, retira la fila del Backlog y corre progreso
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --features server -E 'test(auth_tests) + test(rbac_namespace) + test(quota_records) + test(server_auth_rotation)' -> 27/27; --test server_auth_rotation --test rbac_namespace --test quota_records -> 43/43; --lib --features server -> 3198/3198; cargo clippy -p vantadb --features server --all-targets -- -D warnings -> limpio; cargo fmt -> limpio en los 6 archivos | evidencia: - claim: 3.ª credencial de token_role_map autentica y recibe su rol; token desconocido -> 401 genérico idéntico | evidencia: tests/server_auth_rotation.rs (rotation_third_credential..., rotation_unconfigured_token_stays_generic_401, rotation_token_role_map_disables_insecure_shortcut) + tests/rbac_namespace.rs::third_credential... | confianza: alta; - claim: bulk respeta max_records_per_namespace (all-or-nothing) y actualiza doc_count | evidencia: tests/quota_records.rs::quota_bulk_import_over_limit... + quota_counts_bulk... | confianza: alta; - claim: VANTADB_RBAC_FILE carga token_role_map y roles de TOML | evidencia: src/config.rs::tests rbac_toml_* (8 passed) | confianza: alta | artefactos: docs/dev/tasks/FIND-304.md + 6 archivos de código | invariantes: 401 genérico sin oráculo; tokens nunca logueados y comparados con ct_eq; put_batch conserva semántica; roles built-in no overrideables; sin VANTADB_RBAC_FILE el comportamiento es byte-idéntico | deuda: docs/api/HTTP_API.md:59-66,114-120 sin actualizar (fuera de zona); bump de doc_count no ajusta total_doc_len/namespace_stats_entries (rebuild lo sana); wiring de env cubierto por composición (EnvScope fuera de zona) | queda_pendiente: plan file row, Backlog, docs de avance y progreso (archivos compartidos del orquestador); acción de actionlint skipeada por instrumento (SKIP=actionlint declarado)
Próxima tarea si completa: FIND-1105
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1105 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-1105: insert_hnsw y su hold, con techo declarado
Estado: completed
Última acción: Review P2-01 independiente APPROVE sobre la conclusion y el techo (0 criticos). Commit ca635065a (solo task file; src identico a HEAD). E1 dentro del ruido, E2 recall 0.995->0.945 -> revertidas.
Resultado: OK (techo declarado)
Próxima acción: Cierre del plan 19/19 y archivado
Contrato: verificacion: 453 tests lib del area durante el intento; recall snapshot como contrato; bench find1039_hold before/after
evidencia: search_layer 73%, shrink 25%, try_add 2%; 97-99% del hold confirmado 2 veces
artefactos: docs/dev/tasks/FIND-1105.md (sin cambio de codigo)
invariantes: recall no baja (E2 rechazado); formato HNSW v9 intacto
deuda: cambio de layout (slot array + SoA + ahash) como tarea de arquitectura futura
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-656 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-656: group_by en PyO3 + GraphRAG nativo aditivo
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan (bug del server). Commit 19559ed27.
Resultado: OK
Próxima acción: Cerrar el plan 19/19 y archivarlo
Contrato: trabajo commiteado y revisado antes de la reversion
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-122 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-122: router opt-in de perfiles, default intacto
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan (bug del server). Commit fc20e8a63.
Resultado: OK
Próxima acción: Cerrar el plan 19/19 y archivarlo
Contrato: trabajo commiteado y revisado antes de la reversion
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-399 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-399: nombres de workflow reales en docs (allowlist historica)
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan (bug del server). Commit 57a4bf705.
Resultado: OK
Próxima acción: Cerrar el plan 19/19 y archivarlo
Contrato: trabajo commiteado y revisado antes de la reversion
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-691 ===
Campaign ID: a4fdf7b8-93de-47bd-88b8-95e544d235c7
Objetivo activo: FIND-691: DiscardReason en CompactionReport (corte a)
Estado: completed
Última acción: Re-cierre tras reversion de la tabla del plan (bug del server). Commit 2d4357eaf.
Resultado: OK
Próxima acción: Cerrar el plan 19/19 y archivarlo
Contrato: trabajo commiteado y revisado antes de la reversion
Próxima tarea si completa: 
=== END RECITATION ===
~~~
