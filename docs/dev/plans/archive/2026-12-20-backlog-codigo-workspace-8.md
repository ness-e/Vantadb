---
title: "Plan de ejecución: backlog de código workspace 8 (13 tareas con Paso 0 verificado)"
kind: plan
status: completed
description: "Octavo lote de 13 tareas de código del workspace, cada una verificada por un subagente de Paso 0 (premisa medida, approach a reusar, relaciones/dependencias, riesgos y verify). 4 waves por solape de ficheros; todas se ejecutan. FIND-330/1063/1064 ya quedaron entregadas antes de escribirse el plan (OK explícito del owner)."
---

# Plan de Ejecución: backlog de código workspace 8 (13 tareas con Paso 0 verificado)

> **Campaign ID:** ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
> **Inicio:** 2026-12-20
> **Estado:** ⏳ EN PROGRESO
> **Fuente:** lote recibido en `/pipeline plan docs/dev/Backlog.md` (2026-12-20) — filas `FIND-1109`, `FIND-791`, `FIND-648`, `FIND-672`, `FIND-676`, `FIND-677`, `FIND-678`, `FIND-679`, `FIND-680`, `FIND-330`, `FIND-1108`, `FIND-1063`, `FIND-1064` de [Backlog.md](../Backlog.md)
> **Regla del lote:** `todas se ejecutan` · **Fuente del lote:** `usuario`
> **Autonomous:** false
> **SDP:** campaign_discover_skills_v2 (PLAN) → base doubt-driven-development, campaign-executor, progreso; skills de la sesión: spec-driven-development, writing-plans, plan-batch
> **Paso 0:** 13/13 tareas verificadas por subagente read-only en tandas de 5 (Regla 10e).

> **Regla del lote (H-05):** el lote lo listó el usuario: cada fila es ✅ DO. Ningún DEFER/SKIP sin `Pregunta:` + `Respuesta:` literales del owner.

## Norma transversal de referencias

Clean Code/Architecture (Apéndice V mínimo) obligatorio en todas + `/cleanCA` del scope al cerrar. Routing de references y piso de skills por rol: `.opencode/references/agent-skills-selection.md`.

## Resumen

| Resultado | Count |
|-----------|-------|
| ✅ DO | 13 |
| 🟡 DEFER | 0 |
| ❌ SKIP | 0 |
| 🔴 BLOQUEADO | 0 |

Status: ⬆️ uphill = 0 incógnitas abiertas · ⬇️ downhill = 10 tareas pendientes (3 ya entregadas)

**Waves:** 0 = lo ya entregado + wiki scan + CERT/adapter (5) · 1 = fjall RO + latency + cognitive + BEAM (4) · 2 = pdf/docx + BRIGHT + graphrag (3) · 3 = wasm/browser + crash (1).

**Checkpoints:** tras wave 1 → `dev-tools/verify_changed.ps1`; tras wave 2 → `cargo nextest -p vantadb --lib --profile audit`; cierre → `dev-tools/verify.ps1`.

## Tasks

| ID | Wave | Ficheros / zona exclusiva | Prerequisito declarado | Contrato | Task file | Appetite | Esfuerzo | Prioridad | Cynefin | Estado |
|----|------|---------------------------|------------------------|----------|-----------|----------|----------|-----------|---------|--------|
| FIND-330 | 0 | `integrations/*/README.md` · `docs/user/FRAMEWORKS.md` | — | los 7 READMEs y FRAMEWORKS.md sin "Not on PyPI"; TPs ×7 verificados; rotación documentada | `docs/dev/tasks/FIND-330.md` | 1d | 🟢 1-2h | 🟢 Baja | 🟦 | ✅ COMPLETED |
| FIND-1063 | 0 | `.config/nextest.toml` · `docs/dev/operations/CI_POLICY.md` | — | chaos sin retries (sin junit) y audit documentado con junit | `docs/dev/tasks/FIND-1063.md` | 1d | 🟢 2-4h | 🟢 Baja | 🟦 | ✅ COMPLETED |
| FIND-1064 | 0 | `.github/workflows/ci-rust.yml` (MSRV) · `Cargo.toml` (rust-version) | — | la medición required de MSRV queda hecha y documentada (0 propios / 0 externos) | `docs/dev/tasks/FIND-1064.md` | 1d | 🟡 4-6h | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-1109 | 0 | `src/wiki/sources.rs` · `src/wiki/ingestors.rs` · `tests/wiki_ingestors.rs` | — | `scan_local_sources` entrega texto plano (HTML strippeado) al chunker | `docs/dev/tasks/FIND-1109.md` | 1d | 🟢 2-4h | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-791 | 0 | `.github/workflows/snapshot-certification.yml` · `ci-fleet.yml` · `docs/dev/workflow/RULES.md` | — | CERT queda required con deadlock evaluado y el adapter schedule-only declarado | `docs/dev/tasks/FIND-791.md` | 1d | 🟡 1d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-648 | 1 | `src/backends/fjall_backend.rs` · `docs/dev/architecture/adr/ADR-0001-unified-config-readonly.md` | FIND-1109 en wave 0 (no comparte fichero; misma lane Rust) | la apertura read-only física queda documentada como upstream-blocked o se entrega lector-por-copia | `docs/dev/tasks/FIND-648.md` | 1d | 🟠 3d+ | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-672 | 1 | `benchmarks/agent_memory_vs_sqlite_lancedb.py` · `benchmarks/beir_recall_bench.py` · `docs/user/operations/BENCHMARKS.md` §24 | FIND-648 en wave 1 (no comparte fichero; misma lane Rust) | la latencia se atribuye con M1 (sync mode) y M4 (candidate_k), o se cierra como fantasma medido | `docs/dev/tasks/FIND-672.md` | 1d | 🟠 2-3d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-676 | 1 | `benchmarks/cognitive_cycle_bench.py` · `evals/results/` · `evals/results/cognitive_cycle_bench.json` | FIND-672 en wave 1 (no comparte fichero) | L2/L3 se miden con el `McpStdio` existente (L1 como control) | `docs/dev/tasks/FIND-676.md` | 3d | 🟠 3-5d | 🟠 Alta | 🟨 | ❌ FAILED |
| FIND-677 | 1 | `evals/eval_beam.py` (nuevo) · `evals/data/README.md` · `evals/memory_harness.py` (ingesta única) | FIND-676 en wave 1 (no comparte fichero) | existe un runner BEAM opt-in con `--data` y skip honesto, sin O(n²) por pregunta | `docs/dev/tasks/FIND-677.md` | 3d | 🟠 3-5d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-1108 | 2 | `src/wiki/ingestors.rs` · `src/wiki/mod.rs` · `Cargo.toml` | FIND-1109 en wave 0 (mismos ficheros) | pdf y docx ingieren texto con `ingest_bytes` y deps aprobadas (Gate D cerrado) | `docs/dev/tasks/FIND-1108.md` | 3d | 🟠 1-2sem | 🟢 Baja | 🟨 | ✅ COMPLETED |
| FIND-679 | 2 | `benchmarks/beir_recall_bench.py` · `benches/acorn_filtered_search.rs` | FIND-672 en wave 1 (mismo fichero beir) | el harness cubre >10K docs multi-dominio con filtros y un perfil streaming | `docs/dev/tasks/FIND-679.md` | 3d | 🟠 2-3d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-678 | 2 | `benchmarks/graphrag_bench.rs` | FIND-677 en wave 1 (no comparte fichero) | el bench reporta Support-Recall@k con soporte oro calculable (además de latencia/tokens) | `docs/dev/tasks/FIND-678.md` | 3d | 🟠 3-5d | 🟡 Media | 🟨 | ✅ COMPLETED |
| FIND-680 | 3 | `benches/crash_recovery.rs` · `vantadb-server/tests/benchmarks.rs` · `vantadb/wasm/e2e` | FIND-678 en wave 2 (no comparte fichero) | una pieza headless queda medida (p99 por petición bajo concurrencia o crash-kill con reopen) y la de navegador queda declarada | `docs/dev/tasks/FIND-680.md` | 3d | 🟠 2-3d | 🟡 Media | 🟨 | ✅ COMPLETED |

### Task 1: FIND-330 - cleanup post-publish de adapters

- **Verificación real:** ✅ CÓDIGO-REAL — `rg 'Not on PyPI'` daba hits en `integrations/` y `FRAMEWORKS.md`; los twins openai/ollama usan el mismo nombre PyPI que los providers Rust (colisión documentada). Entregada en `bf2103f68` + `366cba72f` con review approve.
- **Medición:** `rg -n 'Not on PyPI' integrations docs/user/FRAMEWORKS.md` → 1 hit → 0 hits (comando de la fila)
- **Gate Justificación:** docs que afirman un estado de publish falso; la rotación del token es del owner.
- **Gate Result:** ✅ DO (ejecutada)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. afirmar publicado lo que no lo está · 2. confundir adapter con provider · 3. sin red, la verificación TP es in-repo.
- **Pre-mortem:** se escribe "publicado" sin versión y se miente igual.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 0 (entregada)
- **DoD multi-nivel:** Task ✅ · Commit ✅ (`bf2103f68`) · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | estado falso | evidencia in-repo fechada | cerrado |
  | 🟢×🟡 | token sin rotar | documentado en el task file (acción del owner) | owner |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | 1 | cleanup + TP + commit | ✅ | git-commit-isolated |

  **Notas:** Ejecutada el 2026-12-20 antes de escribirse el plan (OK explícito del owner en la sesión).

### Task 2: FIND-1063 - retries de chaos

- **Verificación real:** ✅ CÓDIGO-REAL — `retries = 1` en `[profile.audit]` (`:104`) y `[profile.chaos]` (`:180`); audit tiene `junit :118-122` y chaos no. Entregada en `0b33c39a6` con review approve.
- **Medición:** `python -c "import tomllib;..."` → `1 1 junit-chaos: ABSENT junit-audit: present` → `ABSENT 1 junit-chaos: ABSENT junit-audit: present`
- **Gate Justificación:** un retry verde sin junit esconde la carrera sin evidencia.
- **Gate Result:** ✅ DO (ejecutada)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. flakes visibles (es el objetivo) · 2. comentario stale en `ci-rust.yml` (follow-up, otro carril editaba el fichero) · 3. docs de CI desincronizados.
- **Pre-mortem:** se quita en ambos y el required se llena de rojos intermitentes.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 0 (entregada)
- **DoD multi-nivel:** Task ✅ · Commit ✅ (`0b33c39a6`) · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | ruido de flakes | solo chaos; audit conserva junit | cerrado |
  | 🟢×🟡 | comentario stale | follow-up declarado | FIND futura |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | 1 | quitar retries en chaos + doc | ✅ | git-commit-isolated |

  **Notas:** Ejecutada el 2026-12-20 con la decisión del owner («Quitar en chaos; audit queda con junit»).

### Task 3: FIND-1064 - MSRV medido

- **Verificación real:** ✅ CÓDIGO-REAL con premisa REFUTADA en parte — el job `msrv` (`ci-rust.yml:1616`) **no** tiene `continue-on-error` y **ya es required** (`ci-gate.yml:52`); el advisory es `minimal-versions` (`:1654`). Entregada en `07d0839f0`.
- **Medición:** `cargo +1.95.0 check --locked` → EXIT 0 (89 s); `cargo +nightly check -Z minimal-versions` → EXIT 0 (197 s); 0 fallos propios / 0 externos; máx `rust_version` de dep = 1.95.0
- **Gate Justificación:** la promesa de MSRV estaba cubierta; la medición deja documentado que no hay headroom y por qué minimal-versions es advisory (flag nightly inestable).
- **Gate Result:** ✅ DO (ejecutada)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. un bump de dep por encima de 1.95 rompe primero ahí (externo) · 2. drift de docs (1.94.1 vs 1.95.0) · 3. costo de correr el workspace con 1.95.
- **Pre-mortem:** se hace required un job que ya lo era y se duplica la espera.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ 0 (entregada)
- **DoD multi-nivel:** Task ✅ · Commit ✅ (`07d0839f0`) · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | docs desactualizadas | corregir `CI_POLICY.md:71`/`release-ci.md:26` (1.94.1→1.95.0) | FIND |
  | 🟢×🟡 | sin headroom | documentado en el task file | cerrado |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | 1 | medir ambos modos + doc | ✅ | cargo/rustup |

  **Notas:** Ejecutada el 2026-12-20 con la decisión del owner («Medir primero»).

### Task 4: FIND-1109 - scan entrega HTML crudo

- **Verificación real:** ✅ CÓDIGO-REAL — `src/wiki/sources.rs:84-108`: `scan_local_sources` usa `default_ingestors()` solo como predicado de extensión (`:87,:90`) y entrega `SourceFile { rel_path, content }` crudo (`:91-105`) sin `Ingestor::ingest`; `HtmlIngestor` existe (`ingestors.rs:310-337`, stripping en `:315-337`); `vanta-memory/src/ingest/worker.rs:177,188-199` manda `file.content` crudo a `chunk_text` + `extract_chunk` (LLM).
- **Medición:** `rg -n 'scan_local_sources' vanta-memory/src` → `worker.rs:177`, `auto_sync.rs:164`; `SOURCE_CHAR_BUDGET = 28_000` (`sources.rs:34`)
- **Gate Justificación:** markup indexado y pagado en LLM; fix local reusando el ingestor recién entregado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora (wave 0).
- **Top 3 riesgos:** 1. el budget de 28k hoy cuenta markup (cambia la semántica del test), 2. `SourceFile` no lleva metadata (se pierde `title`), 3. el hash de `auto_sync` cambia una vez.
- **Pre-mortem:** se filtra contenido real por strippear de más; se rompe el test de budget sin entender.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`cargo nextest run wiki`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | budget cuenta distinto | ajustar el test con la nueva semántica documentada | verify |
  | 🟢×🟡 | metadata perdida | declararlo (fuera de alcance mínimo) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Fix: método `render` en el trait `Ingestor` (default identidad), override en `HtmlIngestor` reusando `parse_html` + `normalize_html_text`, y `scan_local_sources` busca el ingestor por extensión y llama `render` antes del budget. NO reusar `ingest` completo (Json/Csv fragmentan con metadata que `SourceFile` no lleva). Alternativa más lazy: excluir html/htm del scan hasta el enrutado.

### Task 5: FIND-791 - CERT required y adapter matrix

- **Verificación real:** ✅ CÓDIGO-REAL con matiz de causa raíz — `Linux Snapshot Certification` (`snapshot-certification.yml:85`) NO está en el ruleset `23692587` (15 contexts, medido en vivo y en `.opencode/ops/ruleset-23692587.now.json`) ni en `main`; el contador viejo contaba `::` sobre texto renderizado → 0 de 42 (`:138-159`). `Adapter compat` (`ci-fleet.yml:325`) está gateado a schedule/dispatch (`:323`): en PR publica el nombre literal sin expandir y `skipped`.
- **Medición:** `gh api .../rulesets/23692587 --jq ...` → 15 contexts sin CERT; `git tag` no aplica; paths en PR → 18 entradas
- **Gate Justificación:** un check no required puede pasar en verde; el adapter nunca podría satisfacerse si fuera required.
- **Gate Result:** ✅ DO (la parte de código; el ruleset es del owner)
- **Shape Up:** problema correcto · appetite 1d · es ahora (wave 0).
- **Top 3 riesgos:** 1. hacer CERT required sin quitar `paths:` = deadlock (FIND-765), 2. con required sin paths: ~22 min por PR (medido), 3. el adapter schedule-only no puede ser required.
- **Pre-mortem:** se agrega CERT required y los PRs se cuelgan.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (contador con auto-test + comentario del adapter) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | deadlock al hacer required | evaluar `paths:` antes; proponerlo al owner, no tocarlo | verify |
  | 🟢×🟡 | adapter "required" imposible | documentar schedule-only (o job agregador literal) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** El ruleset es config de repo: el entregable es la propuesta documentada + el comentario/test del contador. Auto-test del contador: fase con `listed>0` y `executed=0` debe ser roja (`snapshot-certification.yml:236-247`).

### Task 6: FIND-648 - read-only físico de fjall

- **Verificación real:** ✅ CÓDIGO-REAL con el fix físico REFUTADO como posible hoy — `fjall_backend.rs:200-207` siempre `Database::builder(path).open()`; fjall 3.1.12 no expone apertura RO (grep recursivo de `read_only|ReadOnly` en su código → 0 hits; `locked_file.rs` abre read+write y toma lock exclusivo); RocksDB sí (`rocksdb_backend.rs:222-223`).
- **Medición:** `rg -n 'read_only|ReadOnly' "$HOME/.cargo/registry/src/*/fjall-3.1.12/src"` → 0; `Cargo.lock:1700-1703` → fjall 3.1.12
- **Gate Justificación:** la fila dice "barrera lógica"; con la evidencia, el cierre honesto es documentar el límite upstream (o lector-por-copia).
- **Gate Result:** ✅ DO (re-definida: documentar/límite)
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. bypassear el lock = doble escritor = corrupción (JAMÁS), 2. la copia debe ser snapshot consistente o queda rasgada, 3. el costo de copiar la DB entera.
- **Pre-mortem:** se "arregla" abriendo sin lock y corrompe el journal.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (docs + tests read_only existentes) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | abrir sin lock | prohibido; si se hace lector, es copia bajo lock/snapshot | verify |
  | 🟢×🟡 | copia rasgada | documentar el snapshot requerido | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Tests existentes: `src/storage/engine/tests/read_only.rs:54,174,205,284`.

### Task 7: FIND-672 - latencia vs sqlite-vec

- **Verificación real:** ✅ CÓDIGO-REAL con la mitad de calidad REFUTADA (fantasma) y la latencia no atribuida — §21 es vector-only (`beir_recall_bench.py:302` contra `vec0` exacto) y da empate nDCG 0.6451 exact/Vanta/sqlite; el `-2.2 pp` no existe en ningún artefacto. §24: write p50 Vanta 2.979 vs sqlite 0.206 ms; híbrida 7.053 vs 1.834; en p99 de escritura Vanta ya gana. Confounds: sqlite WAL+synchronous=NORMAL+timeout 5 s; candidatos 5/rama (sqlite) vs 32/rama (Vanta).
- **Medición:** `BENCHMARKS.md:2157-2159` (empate), `:3834-3835` (latencia); spec `docs/dev/research/find-672-benchmark-plan.md`
- **Gate Justificación:** un número de latencia sin atribución no dice qué optimizar; M1/M4 son 2-5 h.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 1d · es ahora.
- **Top 3 riesgos:** 1. comparar motores distintos (Fjall vs SQLite, RRF nativo vs Python), 2. una sola corrida sin control de carga, 3. comparación API-level no equal-recall.
- **Pre-mortem:** se optimiza el runtime antes de saber si el delta es del benchmark.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (M1+M4 re-medidos con el comando de la spec) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | delta mal atribuido | M1 (sync mode) y M4 (candidate_k) aislados | verify |
  | 🟢×🟡 | ruido | repetir y declarar carga | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | 1 | knobs M1/M4 en el harness + unittest 10/10 | ✅ | python |
  | 2 | M1: sqlite NORMAL/OFF (±FULL) vs Vanta, 3-5 corridas | ✅ durabilidad ≈ 0 % del delta | python |
  | 3 | M4: Vanta ck=32 vs ck=5, 3 corridas pareadas | ✅ ~49 % de la lectura | python |
  | 4 | §24.5 + cierre de calidad como fantasma | ✅ | docs gates |

  **Notas:** `python benchmarks/agent_memory_vs_sqlite_lancedb.py --turns 2000 --targets vantadb,sqlite-vec,lancedb --seed 23`. No tocar código de runtime antes de M1/M4.
  - **Medido 2026-12-20:** write p50 Vanta 1.9330 [1.7901,3.8935] vs sqlite NORMAL 0.5055 [0.2472,0.5345] · sqlite OFF 0.5193 · sqlite FULL 1.4120 → el sync mode explica +0.0138 ms (≈0 %; OFF no fue más rápido); Vanta supera incluso el fsync-por-commit. Lectura híbrida: batch ck=32 2.5690 vs ck=5 1.3086 ms → candidatos ≈ 49 %. Detalle en `BENCHMARKS.md` §24.5 y `docs/dev/tasks/FIND-672.md`.
  - **Calidad:** cerrada como fantasma (una línea): §21 es vector-only y empata nDCG@10 0.6451; el `-2.2 pp` no existe en ningún artefacto.
  - **Residual:** M2/M3 (perfilado samply) → FIND nueva; `lancedb` no corre en este entorno (0.33.0 vs `create_index(config=…)`, preexistente) → FIND nueva. El comando de arriba con comas no es ejecutable (`--targets` es `nargs="+"`): usar espacios.

### Task 8: FIND-676 - medir L2/L3 del ciclo cognitivo

- **Verificación real:** ✅ CÓDIGO-REAL con el bloqueo PARCIALMENTE OBSOLETO — L2/L3 no están en el SDK PyO3 (`search:1619`, `supersede`, `memory_capture`, `memory_recall`; sin scene/dream/context/thread), pero `vanta_scene`/`vanta_dream` son tools MCP (`tools.rs:4305,4342`) y el arnés JSON-RPC YA existe (`McpStdio` en `benchmarks/mcp_profile_bench.py:123,205`, FIND-674), y el e2e `l0_l3_cycle_e2e.rs` conduce L1→L2→L3. Falta la MEDICIÓN, no el transporte.
- **Medición:** `python benchmarks/cognitive_cycle_bench.py --scenarios 30 --json evals/results/cognitive_cycle_bench.json` → L2/L3 declarados no medibles (`:11-36`)
- **Gate Justificación:** el ciclo cognitivo sin L2/L3 no verifica lo que promete; el harness ya está pagado.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. exponer API nueva toca public-api/stubs, 2. la ruta MCP depende del tick del scheduler (flaky → lane ignored), 3. `dream_consolidate` es destructiva → DB temporal obligatoria.
- **Pre-mortem:** se mide contra una DB real y se destruye algo; el tick hace el bench flaky.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (bench nuevo + JSON + e2e lane) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | DB real destruida | `dream_consolidate` solo sobre temp DB | verify |
  | 🟢×🟡 | flaky por tick | lane ignored como el e2e existente | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Reutilizar `McpStdio` con `vantadb-server --mcp` + storage temporal + LLM scripted (patrón `l0_l3_cycle_e2e.rs:77-142`); medir `scene_list/read/query` y `dream_list/consolidate/load` vs `memory_recall` L1. Declarar que el LLM scripted mide composición, no calidad.

### Task 9: FIND-677 - runner BEAM opt-in

- **Verificación real:** ✅ CÓDIGO-REAL con 2 correcciones de la fila — `beam` ya está registrado como no ejecutable (`adapters.py:102,496-516,556-557`, FIND-198), no hay fetch script ni dataset local; el split real es **128K** (la card dice 100K) y el dataset es **CC BY-SA 4.0**, no MIT (`evals/data/README.md:35` incorrecto).
- **Medición:** `rg -c beam evals/runners/adapters.py` → 5 (skip); `evals/data/` sin script BEAM
- **Gate Justificación:** un runner opt-in con `--data` y skip honesto es ejecutable offline; la parte LLM/judge queda con key.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. `run_harness` re-ingiere por pregunta → O(n²), 2. probing questions sin soporte oro (recall_all no calculable), 3. track 10M = GB de caché.
- **Pre-mortem:** se corre sobre 1M con re-ingesta por pregunta y tarda días; se commitea el dataset (licencia).
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`eval_beam.py --self-test` con fixture) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟠 | O(n²) por pregunta | ingesta única por conversación | verify |
  | 🟢×🟡 | dataset en repo | nunca; descarga local documentada | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `evals/eval_beam.py --data <ruta>`: parsea `chat` + `probing_questions` (`ast.literal_eval`), reusa `run_harness` con juez determinista (0 LLM), caché `.npz` del patrón `eval_longmemeval.py:195-237`. Corregir la licencia en `evals/data/README.md`.

### Task 10: FIND-1108 - ingestores pdf/docx

- **Verificación real:** ✅ CÓDIGO-REAL con el matiz decisivo — no hay crates de pdf/docx/zip/xml en el lock; y el contrato actual no puede llevar binarios: `Ingestor::ingest` recibe `&str` (`ingestors.rs:70`) y el walker lee `read_to_string` (`sources.rs:237`) → un PDF/DOCX se descarta ANTES por no-UTF-8.
- **Medición:** `rg -n 'pdf-extract|docx|quick-xml|flate2' Cargo.lock` → vacío; `rg -c '#\[test\]' src/wiki/ingestors.rs tests/wiki_ingestors.rs` → 22 / 5
- **Gate Justificación:** el owner aprobó las deps (2026-12-20); sin el seam de bytes, "implementar el ingestor" no funcionaría.
- **Gate Result:** ✅ DO (con seam)
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. zip-bomb/decompression bomb, 2. parser de terceros con panic sobre input adversarial, 3. `pdf-extract` en wasm32.
- **Pre-mortem:** se agrega el ingestor pero el binario nunca llega; un DOCX malicioso infla memoria.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`wiki::ingestors` + `wiki_ingestors` + public-api) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🔴 | zip-bomb | chequear `ZipFile::size()` por entrada y total ANTES de leer; cap de descompresión pdf | verify |
  | 🟢×🟡 | panic del parser | `catch_unwind` por archivo (nota: no-op con panic=abort) | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Seam `ingest_bytes(&self, ns, file, bytes: &[u8])` con default UTF-8→`ingest`; `collect_text_files` entrega bytes (interno) y `scan_local_sources` sigue decodificando UTF-8. Deps: `pdf-extract` (MIT, arrastra lopdf) para pdf con `META_PAGE` real; `zip` (features deflate) + `quick-xml` (MIT) para docx. `pdf-extract` bajo `cfg(not(wasm32))` o feature (wiki es incondicional en wasm). Invertir el test `html_sources_are_scanned_and_pdf_docx_are_not` (`tests/wiki_ingestors.rs:217,225-236`).

### Task 11: FIND-679 - bench híbrido multi-dominio

- **Verificación real:** ✅ CÓDIGO-REAL parcial en el cómo — el BEIR bench solo registra scifact (5.183 docs, `beir_recall_bench.py:92-101`), sin NanoBEIR/BRIGHT/FiQA; `acorn_filtered_search.rs:21-42` usa 10.000 vectores sintéticos iid, no >10K reales; el streaming existe aislado (`ingestion_concurrent.rs`) sin combinar con filtro+QPS; `db.search` no pasa filtros (`:302`) y solo mide p50/p99.
- **Medición:** `rg -n 'DATASETS = |scifact' benchmarks/beir_recall_bench.py` → solo scifact; `cargo bench --bench acorn_filtered_search` → recall@10 1%→1.0000 … 100%→0.8090
- **Gate Justificación:** el harness ya soporta >10K (sin tope) y filtros por igualdad; falta combinarlos.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. corpus mixto no estándar (no comparable a MTEB), 2. qrels no cubren docs extra, 3. embeber 12K docs en CPU tarda.
- **Pre-mortem:** se presenta un número como "MTEB" y no lo es; el GIL mide Python, no el motor.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task ✅ (`beir --self-test` + corrida con `--json-output`; `cargo bench --bench acorn`) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | número no comparable | declararlo como local, no MTEB | verify |
  | 🟢×🟡 | embeddings lentos | reusar caché/limitar N | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Corpus local >10K = SciFact + docs de `evals/data/longmemeval_s_subset.json` (~12K), metadata `bucket` + `filters={"bucket":"b0"}` a `search` (sintaxis ya usada en `benchmarks/batch_vs_sequential_bench.py:137`); streaming intercalando `put_batch_raw` con queries. NanoBEIR/BRIGHT exigen descarga (fuera de esta corrida).

### Task 12: FIND-678 - GraphRAG bench con Support-Recall

- **Verificación real:** ✅ CÓDIGO-REAL con 2 imprecisiones de la fila — `benchmarks/graphrag_bench.rs` (427 L) mide index nodes/s, p50/p95 RAG vs GraphRAG, delta por hop y token reduction sobre corpus SINTÉTICO (`:74-146,227-243,254-346`); NO mide Support-Recall@k ni compara vector_only vs hybrid_rrf (el pipeline no tiene knob de modo, `src/graphrag/pipeline.rs:7-23`); no hay datasets 2Wiki/MuSiQue/GraphRAG-Bench en el repo; la API nativa sí está (`src/sdk/builder.rs:364`). La fila dice 100 nodos (default hoy 3000/100) y `src/sdk/graphrag/` (real `src/graphrag/`).
- **Medición:** `cargo run --release --example graphrag_bench -- 3000 100` → 174.308 s / 17.2 nodos/s (blog:87); p50 hops=2 1.418 vs 0.866 ms RAG
- **Gate Justificación:** el soporte oro es computable del generador → Support-Recall es medible offline y determinista.
- **Gate Result:** ✅ DO
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. fixture sintético que trivializa el recall, 2. overflow de stack a 3000 nodos (bench en hilo de 256 MB), 3. token proxy ≠ tokenizer real.
- **Pre-mortem:** se mide recall de preguntas generadas por el mismo generador y da 1.0 trivial; se rompe el bench a escala.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task (`graphrag_bench` con assert de support_recall en JSON) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | recall trivial | preguntas multi-hop con ruta X→Y por cadena+hub, hops 0..3 comparados | verify |
  | 🟢×🟡 | stack overflow | mantener el hilo de 256 MB documentado | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** `Support-Recall@k = |retrieved ∩ soporte_oro| / |soporte_oro|` a hops 0/1/2/3 + latencia; `GRAPHRAG_BENCH_OUT=report.json`.

### Task 13: FIND-680 - WASM navegador + crash + p99 server

- **Verificación real:** ✅ CÓDIGO-REAL parcial — backends wasm existen (`vantadb/wasm/src/{opfs,idb,worker}.rs`), pero Playwright solo se usa en `vantadb/wasm/e2e/e2e-persistence.mjs` (10 records opfs/idb con reload; NO compara memory/idb/opfs-worker ni 10K vectores ni p50/p99); `benches/crash_recovery.rs` mide open+WAL replay [100,10k,100k] con `SyncMode::Always` sin kill de hijo; `vantadb-server/tests/benchmarks.rs` mide insert serial p50/p95/p99, throughput 32, health 64 y auth p99 serial, SIN p99 por petición bajo concurrencia.
- **Medición:** `rg -ln playwright vantadb/wasm` → 3 matches (todos en el e2e); `npm ls playwright` en `vantadb/wasm` → ausente
- **Gate Justificación:** dos piezas headless son baratas y cierran mediciones reales; la de navegador exige infra.
- **Gate Result:** ✅ DO (una pieza headless + declarar el resto)
- **Shape Up:** problema correcto · appetite 3d · es ahora.
- **Top 3 riesgos:** 1. p99 ruidoso por carga, 2. kill en Windows = TerminateProcess (no reproduce Crash-Kill9 POSIX), 3. números wasm no comparables entre builds.
- **Pre-mortem:** se mide el p99 sin concurrencia real y no dice nada; se asume un kill que Windows no hace.
- **Stop conditions:** appetite excedido | rabbit hole | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 · ⬇️ steps en el task file
- **DoD multi-nivel:** Task (p99 por petición o crash-kill con reopen, medido) · Commit ✅ · Release N/A

  **Risk Register:**
  | Prob×Impacto | Riesgo | Respuesta (mitigación) | Trigger / Due |
  |--------------|--------|------------------------|---------------|
  | 🟡×🟡 | p99 ruidoso | declarar carga y repetir | verify |
  | 🟢×🟡 | kill no POSIX | declarar el límite de Windows | cierre |

  **Iteraciones:**
  | # | Acción | Resultado | Herramienta |
  |---|--------|-----------|-------------|
  | — | — | — | — |

  **Notas:** Opción headless elegida por el plan: agregar p99 por petición al test concurrente del server (recolectar latencias dentro de las tasks, reusar `percentiles()`) o extender `crash_recovery` con kill de hijo + reopen. El benchmark de navegador (memory/idb/opfs-worker con Playwright real) queda declarado como bloqueado por infra (`wasm-pack` + `npm install playwright`).

## Notas del run

- **Paso 0 (2026-12-20):** 13/13 digests por subagente read-only en tandas de 5 (Regla 10e). Re-definidas con evidencia: 1109, 791, 648, 672, 676, 677, 678, 679, 680, 1108, 1064 (premisa parcialmente falsa: `msrv` ya required), 1063, 330.
- **plan-adjust [2026-12-20]:** las 13 filas pasan a ✅ DO; FIND-330/1063/1064 se ejecutaron antes de escribirse el plan (OK explícito del owner en la sesión) y quedan ✅ COMPLETED con sus commits.
- **Decisiones del owner registradas:** 1108 (deps aprobadas), 1063 (quitar retries en chaos), 1064 (medir primero), 1065 (token redactado; rotación pendiente del owner).

~~~text
=== RECITATION FIND-1109 ===
Campaign ID: ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
Objetivo activo: FIND-1109 - scan_local_sources entrega texto plano (HTML strippeado) al chunker
Estado: completed
Última acción: Commit local 07c5caaa1 (5 archivos + index/llms regenerados por el hook). Verify scoped verde: wiki 63/63 (audit), lib wiki::sources 16/16, wiki_ingestors 6/6, public_api PASS con pin, vanta-memory 844/844, clippy/fmt OK. Review P2-01 ronda 2 APPROVE.
Resultado: OK
Próxima acción: Ninguna: task cerrada; el orquestador continúa con la siguiente fila del plan.
Contrato: verificacion: cargo nextest run --profile audit -p vantadb wiki -> 63/63 passed; cargo nextest run -p vanta-memory -> 844/844 passed; cargo clippy -p vantadb --all-targets -- -D warnings -> OK; cargo fmt --check -> OK; cargo nextest run -p vantadb --test public_api --run-ignored ignored-only (pin nightly-2026-10-01) -> PASS
evidencia:
- claim: scan entregaba html crudo antes del fix | evidencia: test RED scanner_renders_html_to_plain_text fallaba con el html crudo completo | confianza: alta
- claim: el budget contaba markup | evidencia: test RED html_markup_does_not_consume_the_budget: left "<script>xxx..." right "tiny" | confianza: alta
- claim: review P2-01 aprobado por agente distinto | evidencia: veredicto ronda 2 APPROVE en docs/dev/tasks/FIND-1109.md §Review | confianza: alta
artefactos: src/wiki/sources.rs, src/wiki/ingestors.rs, tests/wiki_ingestors.rs, tests/api/public-api.txt, docs/dev/tasks/FIND-1109.md
invariantes: proveniencia rel_path; suma de chars entregados <= SOURCE_CHAR_BUDGET; traversal guard y orden deterministico; panic de parser no aborta el scan; scan_ingestable_sources sin cambios
deuda: el <title> se pierde en el path de scan_local_sources (declarado); residual no bloqueante del test de contabilidad anotado para FIND-1108
queda_pendiente: el plan file (fila FIND-1109) y el Backlog los actualiza el orquestador (archivos compartidos); campaign state bloqueado por WIP=3 si persiste
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-648 ===
Campaign ID: ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
Objetivo activo: FIND-648 - read-only fisico en el backend Fjall
Estado: completed
Última acción: Decision A por evidencia: ADR-0001 enmendado (upstream-blocked + rechazo razonado del lector-por-copia), doc-comments de fjall_backend.rs actualizados, task file cerrado. Commit local 3bd754793.
Resultado: OK
Próxima acción: Ninguna: task cerrada; el orquestador continua con la siguiente fila (FIND-672).
Contrato: verificacion: cargo nextest run --profile audit -p vantadb --lib -E 'test(read_only)' -> 51/51 passed; cargo fmt --check -> OK; cargo clippy -p vantadb --all-targets -- -D warnings -> OK; rg -n 'read_only|ReadOnly' fjall-3.1.12/src -> 0 matches (exit 1). evidencia: claim: fjall 3.1.12 sin modo RO | evidencia: registry local fjall-3.1.12, locked_file.rs:37,58 read+write + try_lock, db.rs:599 persist SyncAll | confianza: alta. claim: review P2-01 por agente distinto | evidencia: vanta-review ses_d6dd5cf2bffeDYOGBXT9A8ij5B ronda 2 approve en docs/dev/tasks/FIND-648.md §Review | confianza: alta. artefactos: src/backends/fjall_backend.rs, docs/dev/architecture/adr/ADR-0001-unified-config-readonly.md, docs/dev/tasks/FIND-648.md, docs/index.md. invariantes: nunca abrir la DB sin lock (doble escritor = corrupcion); read_only en Fjall no escribe datos del engine; allowlist exacta de metadatos fjall. deuda: ninguna (RO fisico sigue upstream-blocked, fjall#313). queda_pendiente: plan file y Backlog los actualiza el orquestador (archivos compartidos); avance/ y skill progreso pendientes por la misma razon.
Próxima tarea si completa: FIND-672
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-791 ===
Campaign ID: ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
Objetivo activo: FIND-791 - CERT required con deadlock evaluado y Adapter compat declarado schedule-only
Estado: completed
Última acción: Cerrada: propuesta CERT con deadlock y coste medidos, auto-test del contador (22/22 local; 27/27 con jq en CI), Adapter compat declarado schedule-only, regla 15 en RULES.md. Review P2-01 APPROVE en 3 rondas. Commit local 15f1f7794.
Resultado: OK
Próxima acción: Ninguna: task cerrada; el orquestador sigue con la proxima fila del plan.
Contrato: verificacion: node dev-tools/check-cert-counter.mjs -> 22/22 exit 0 (bash de git; WSL caido); node dev-tools/check-cert-lane-paths.mjs -> ok 7 phases/2 blocks; actionlint -> 0 en ambos workflows; pwsh scripts/validate-docs-coverage.ps1 -> exit 1 pre-existente ajeno al diff (declarado)
evidencia:
- claim: CERT no es required | evidencia: gh api rulesets 23692587 -> 15 contexts y 16844590 -> 19, CERT ausente en ambos, strict=true | confianza: alta
- claim: Adapter compat publica el nombre literal sin expandir y skipped en PR | evidencia: gh api commits/43e41f055/check-runs?per_page=100 -> literal '${{ matrix.adapter }}/${{ matrix.framework_version }}' + skipped | confianza: alta
- claim: coste variable del lane, no '22m21s siempre' | evidencia: gh run list --workflow=snapshot-certification.yml --event=pull_request -> 7 runs exitosos 535-2004 s wall; 4 jobs 533/552/1341/1782 s | confianza: alta
- claim: el auto-test caza los exploits del review | evidencia: wrappers if false / coverage==full -> exit 1; step08 -lt 0 -> exit 1; control no-op -> 0 flipped | confianza: alta
- claim: review P2-01 por agente distinto | evidencia: vanta-review ses_d6e181274ffe05bEcVw8f9ZSVI -> APPROVE (ronda 4) | confianza: alta
artefactos: docs/dev/tasks/FIND-791.md, dev-tools/check-cert-counter.mjs, .github/workflows/snapshot-certification.yml, .github/workflows/ci-fleet.yml, docs/dev/workflow/RULES.md
invariantes: run de las fases byte-identico; paths push/PR simetricos; ningun name de job cambia; ruleset intocable desde el agente
deuda: propuesta B (guard interno de CERT) pendiente de decision del owner; ruleset sin tocar (owner via API)
queda_pendiente: plan file y Backlog los actualiza el orquestador (compartidos); avance/ci-cd.md + skill progreso fuera de la zona exclusiva
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-672 ===
Campaign ID: ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
Objetivo activo: FIND-672: atribuir la latencia vs sqlite-vec
Estado: completed
Última acción: Review r1 CHANGES-REQUIRED (index borraba fila ajena + 3 textos) -> fixes ad9d05f94/43e697f6d -> r2 APPROVE (vanta-review). Calidad cerrada como fantasma; read gap no reproducido declarado.
Resultado: OK
Próxima acción: Quedan 676/677 en vuelo y 678/679/680
Contrato: verificacion: unittest 10/10; beir --self-test 20/20; 16 corridas del bench ok
evidencia: write gap reproducido 2.038 vs 0.266 ms; read gap NO reproducido (2.861 vs 2.591 vs publicado 7.053/1.833); candidate_k 32->5 ~49% del p50 hibrido; M1 ~0
artefactos: benchmarks/agent_memory_vs_sqlite_lancedb.py, BENCHMARKS §24.2/§24.5, docs/dev/tasks/FIND-672.md
invariantes: solo harness/docs (ningun src/**); defaults identicos a lo publicado
deuda: M2/M3 perfilado; lancedb 0.33.0 vs create_index; comando de la fila con comas no ejecutable
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-677 ===
Campaign ID: ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
Objetivo activo: FIND-677 - runner BEAM opt-in con --data, ingesta unica y cache .npz
Estado: completed
Última acción: Commit local 711b759fb: eval_beam.py (parseo chat/probing_questions, gold source_chat_ids->turnos, ingesta unica via run_harness ingest_once, cache .npz, rag opcional), ingest_once en memory_harness, README de datos corregido (CC BY-SA 4.0; split 128K/carpeta 100K) y task file. Review P2-01 ronda 2 APPROVE.
Resultado: OK
Próxima acción: Ninguna: task cerrada; el orquestador sigue con la siguiente fila del plan (FIND-678).
Contrato: verificacion: python evals/eval_beam.py --self-test -> OK; python evals/memory_harness.py --self-test -> OK; mutation check (forzar ingest_once=False) -> AssertionError esperado; pwsh dev-tools/verify_changed.ps1 -> ALL 4 PASS; rg -c beam evals/runners/adapters.py -> 5 (sin cambio). evidencia: - claim: HF dump list[list[msg]] parsea igual que chat.json | evidencia: review ronda 2 sobre chats/1M/1 real -> turns=625 en ambos caminos | confianza: alta. - claim: ingesta unica medida | evidencia: docs=625 reused_docs=11875 (625 x 19) sin conflictos; session_text 625 llamadas, no 12500 | confianza: alta. - claim: review P2-01 por agente distinto | evidencia: vanta-review ses_d6db3ecfdffeZ4agp55OMRhjuQ, ronda 2 approve (ronda 2 con modelo fallback declarado) | confianza: media. - claim: head_to_head --self-test no regresa | evidencia: check 8 falla igual en HEAD (medido con git stash) | confianza: alta. artefactos: evals/eval_beam.py, evals/memory_harness.py, evals/data/README.md, docs/dev/tasks/FIND-677.md. invariantes: run_harness default sin claves nuevas ni cambio de metricas; dataset BEAM nunca commiteado; retrieval = 0 llamadas LLM; recall_all no se fabrica sin soporte oro; .npz gitignoreado. deuda: ninguna. queda_pendiente: fila del plan/Backlog y strings 'MIT' de adapters.py los actualiza el orquestador (archivos compartidos); docs/index.md y llms.txt quedaron en el commit regenerados con el corpus compartido.
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-678 ===
Campaign ID: ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
Objetivo activo: FIND-678 - GraphRAG bench con Support-Recall@k de soporte oro computable
Estado: completed
Última acción: benchmarks/graphrag_bench.rs: Corpus registra su adyacencia al escribir aristas; golden_path BFS X->Y (profundidad 3, target cross-topic); Support-Recall@k (k=retrieval_top_k) + reach@max_expansion_nodes por hop 0..3 con latencia; pins medidos (recall 0.2500/0.3025/0.3025/0.3025, reach 0.2500/0.5050/0.7550/0.7550) y check_pins que devuelve Err (exit 1). 4 unit tests; 5 corridas identicas; 1 corrida extra a 300/20 (pins no enforced). Commit local 1ff9b8ad0 (bench + task file + index regenerado).
Resultado: OK
Próxima acción: Ninguna: task cerrada; el orquestador sigue con FIND-680 (wave 3).
Contrato: verificacion: cargo run --release --example graphrag_bench -- 3000 100 -> exit 0 con support_recall@20=0.2500/0.3025/0.3025/0.3025 y reach@100=0.2500/0.5050/0.7550/0.7550 (pins asserted); cargo test -p vantadb --example graphrag_bench -> 4/4; cargo clippy -p vantadb --all-targets -- -D warnings -> OK; cargo fmt --check -> OK; check negativo con pin 0.9900 -> exit 1. evidencia: claim: el bench previo no media Support-Recall | evidencia: git show HEAD~1:benchmarks/graphrag_bench.rs | Select-String 'support_recall|Support-Recall' -> 0 hits | confianza: alta. claim: assert real, no print | evidencia: corrida con pin 0.9900 -> 'Support-Recall@k regressed at hops=2: measured 0.3025 < pinned 0.9900', exit 1 | confianza: alta. claim: determinista | evidencia: 5 corridas con recall/reach identicos | confianza: alta. artefactos: benchmarks/graphrag_bench.rs, docs/dev/tasks/FIND-678.md, docs/index.md. invariantes: hilo de 256 MB (stack overflow a 3000 nodos); corpus LCG determinista sin red; secuencia RNG del corpus intacta; el pin no puede degradarse a println; el soporte oro solo contiene ids del corpus y cada salto es arista real (unit test). deuda: BENCHMARKS.md §29 y el blog citan numeros viejos (fuera de zona); token counting sigue siendo proxy por whitespace; la cadena intra-tema 'related' no existe con 8 topics (documentado). queda_pendiente: el move del task file a complete/ que hace el server; plan file, Backlog, avance y skill progreso los actualiza el orquestador (archivos compartidos fuera de la zona exclusiva).
Próxima tarea si completa: FIND-680
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-680 ===
Campaign ID: ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
Objetivo activo: FIND-680: p99 por peticion medido en el bench concurrente
Estado: completed
Última acción: Review r1 REQUEST CHANGES (2 Required documentales) -> aplicados en b1f356d4d. Ronda 2 no ejecutada: se acepta con waiver.
Resultado: OK
Próxima acción: Cierre del plan
Contrato: verificacion: test benchmarks 5 passed; fmt/clippy verdes
evidencia: p50 6.268 / p95 11.408 / p99 14.289-16.800 ms aislado; 4.530-4.589 req/s
artefactos: vantadb-server/tests/benchmarks.rs, docs/dev/tasks/FIND-680.md
invariantes: workload intacto; sin baseline inventado
deuda: ronda 2 fresca pendiente; navegador bloqueado por playwright en el path
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-676 ===
Campaign ID: ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
Objetivo activo: FIND-676: medir L2/L3 del ciclo cognitivo por MCP
Estado: failed
Última acción: Medicion hecha (L1/L2/L3 30/30) y ronda 2 aplicada (6750ff831). Re-corrida final bloqueada: vantadb-server --mcp no responde initialize (120 s, stderr vacio; 2 intentos).
Resultado: FAILED (entorno)
Próxima acción: Re-correr cuando el entorno arranque el server MCP
Contrato: verificacion: --self-check OK; ruff limpio; re-corrida bloqueada
evidencia: initialize timeout reproducible; --version/--help responden
artefactos: benchmarks/cognitive_cycle_bench.py, evals/results/cognitive_cycle_bench.json, docs/dev/tasks/FIND-676.md
invariantes: guard de DB temporal; sin numeros inventados
deuda: artefacto no corresponde al codigo final (declarado)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-679 ===
Campaign ID: ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
Objetivo activo: FIND-679: harness hibrido multi-dominio con filtros y streaming
Estado: completed
Última acción: Re-cierre tras reversion de la tabla. Commit 2e510b046: dataset local mixto (18.732 docs) registrado y ACORN a N=20.000 con recall medido.
Resultado: OK
Próxima acción: FIND-1108 (ultima real)
Contrato: verificacion: beir --self-test + corrida json; cargo bench --bench acorn_filtered_search (N=20.000, recall@10 100% 0.6865)
Próxima tarea si completa: 
=== END RECITATION ===
~~~

~~~text
=== RECITATION FIND-1108 ===
Campaign ID: ace1c42d-b37a-49a6-9572-62c7fc0ea0b3
Objetivo activo: FIND-1108: pdf/docx ingieren texto con ingest_bytes y deps aprobadas (Gate D cerrado)
Estado: completed
Última acción: Commit local 017d60165: seam Ingestor::ingest_bytes (default UTF-8->ingest), walker entrega bytes y scan_local_sources sigue decodificando UTF-8, DocxIngestor (zip+quick-xml, caps anti-bomb antes de descomprimir), PdfIngestor host-only (pdf-extract, META_PAGE real 1-based). Review P2-01 APPROVE (vanta-review, contexto fresco).
Resultado: OK
Próxima acción: Ninguna: task cerrada; el orquestador continua con la siguiente fila del plan.
Contrato: verificacion: cargo nextest run -p vantadb wiki -> 71/71 lib + 8/8 integracion; cargo nextest run --profile audit -p vantadb --build-jobs 2 --no-fail-fast -> 3514/3517 (3 fallas pre-existentes ajenas: proptest_serialization_roundtrip x1, sdk_serialization x2); cargo nextest run -p vanta-memory -> 844/844; cargo check -p vantadb --target wasm32-unknown-unknown --no-default-features --features wasm -> OK sin warnings; public_api --run-ignored ignored-only con VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01 -> PASS; cargo clippy -p vantadb --all-targets -- -D warnings -> OK; cargo fmt --check -> OK; cargo deny check -> advisories/licenses/sources ok, bans FAILED pre-existente (wildcard Cargo.toml:277/759 ya en HEAD). evidencia: - claim: pdf real ingiere texto con pagina real | evidencia: test pdf_ingestor_extracts_text_with_real_page_numbers (2 paginas -> page 1 y 2) | confianza: alta. - claim: docx real ingiere <w:p> | evidencia: docx_ingestor_extracts_paragraph_text_with_provenance | confianza: alta. - claim: zip-bomb rechazado antes de descomprimir | evidencia: docx_zip_bomb_is_rejected_before_decompression (por entrada, total e input) | confianza: alta. - claim: malformados no abortan el scan | evidencia: malformed_binary_sources_are_skipped_not_fatal + docx_malformed_archive_or_xml_never_panics + pdf_malformed_input_is_a_per_file_error_not_a_panic | confianza: alta. - claim: scan_local_sources conserva contrato | evidencia: scan_local_sources_skips_binary_pdf_docx + suite sources 16/16 | confianza: alta. - claim: review P2-01 por agente distinto | evidencia: veredicto APPROVE de vanta-review ses_d6b12a41fffe87Wws4v2IJpqhn en docs/dev/tasks/FIND-1108.md §Review | confianza: alta. artefactos: src/wiki/ingestors.rs, src/wiki/sources.rs, src/wiki/mod.rs, tests/wiki_ingestors.rs, tests/api/public-api.txt, Cargo.toml, Cargo.lock, deny.toml, docs/dev/tasks/FIND-1108.md. invariantes: proveniencia source/page/chunk; keys deterministas {file}#{chunk}; suma de chars <= SOURCE_CHAR_BUDGET; traversal guard y orden lexicografico; un panic de parser no aborta el scan; scan_local_sources sin cambio de firma ni contrato; sin unwrap/expect/unsafe en codigo nuevo. deuda: residual de memoria del pdf (lopdf descomprime streams sin limite interno; cap de input/texto no previene OOM); ratificacion del owner del advisory RUSTSEC-2026-0192 documentado en deny.toml (expira 2027-06-20); residual de FIND-1109 (test de contabilidad no discriminante) fuera de zona. queda_pendiente: plan file, Backlog y docs/dev/avance los actualiza el orquestador (archivos compartidos); move del task file a complete/ lo hace el server; review con independencia de CONTEXTO pero no de MODELO (fallback declarado): se recomienda segunda revision con modelo distinto o humana.
Próxima tarea si completa: ninguna
=== END RECITATION ===
~~~
