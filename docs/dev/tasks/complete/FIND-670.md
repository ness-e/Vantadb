---
title: "FIND-670: re-medición en calma de §22 y atribución de cold start/p50/flush"
kind: task
status: completed
description: "La re-medición 3+3 intercalada con la carga registrada deja el camino de lectura en paridad (medianas p50 −3,5 %, p95 −13,4 %, p99 −18,4 %; probe reads=0), cold start atribuido (epochs medidos ≈38 ms + cota ≈150 ms de AEAD/IO) y el flush bimodal de §22.5 no reproducido."
id: FIND-670
type: bug
---

# FIND-670: coste real del cifrado — re-medición en calma y atribución

## Metadata
- **Plan file:** docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md (Task 11, wave 4)
- **Fuente:** fila FIND-670 del plan / Backlog.md
- **Esfuerzo:** 🟡 1d (Appetite 3d) · **Prioridad:** 🟠 Alta · **Tipo:** Mixto (bench + docs)
- **Turns estimados:** 15-30
- **Medición:** `ENCRYPTED_P99_SCALE=25000 ENCRYPTED_P99_RUNS=1 ENCRYPTED_P99_PROBE=1 cargo bench -p vantadb --bench encrypted_p99 -j 2 [--features encryption]` (3+3 intercalado) → **medido 2026-12-19**: medianas p50 2.3414 vs 2.2602 ms (−3,47 %), p95 4.3413 vs 3.7583 (−13,43 %), p99 5.7296 vs 4.6778 (−18,36 %)
- **Creado:** 2026-11-22 · **Reabierto:** 2026-12-19 · **last-synced:** 2026-12-19
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `Cargo.toml:360` (bench target `encrypted_p99`, `harness = false`) · `docs/user/operations/BENCHMARKS.md` §22 · `docs/wiki/modules/evals.md` (cita el bench) |
| Callees | `vantadb::storage::StorageEngine` · `vantadb::storage::vfile::decrypt_probe` (feature-gated) · `vantadb::crypto` (`KeyRegistry`/`Artifact` en el probe de fsync) · `benches/common/mod.rs` |
| Implicaciones | Sin cambio de API pública ni de formato on-disk. El bench compila sin `encryption`. Cifrado intacto (invariante). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `benches/encrypted_p99.rs` (973 líneas) · `docs/user/operations/BENCHMARKS.md` §22.4-§22.9 · `docs/dev/tasks/FIND-1106.md` · `.opencode/task-system/prompts/pipeline-full.md` · `.opencode/references/definition-of-done.md` · `ADR-0057` §6 · `.opencode/rules/durability.md`
- **Archivos referenciados hacia dentro:** `benches/common/mod.rs` (`load_standard_dataset`, `apply_fixed_profile`, `write_metric_json`) · `src/storage/vfile.rs` (`decrypt_probe`, `SegmentMirror`) · `vantadb::crypto` (`KeyRegistry`, `Artifact`)
- **Archivos que referencian a los editados:** `docs/user/operations/BENCHMARKS.md` §22 · `evals/results/*` · `docs/wiki/modules/evals.md`
- **Veredicto impacto:** bajo — bench + doc; ningún consumidor de producción lee estos archivos. Cero cambios en `src/**`.

## Contrato

"3+3 intercalado en máquina calma (carga registrada por corrida) publicado en §22 con sus medianas, deltas por par y veredicto de banda; cold start, p50 y flush atribuidos con evidencia instrumental (PROBE/OPEN_PROBE/FSYNC_PROBE) o declarados no-atribuibles; los pins `encrypted_read_path_copies_are_pinned` y `mirror_reflects_writes_and_appends` pasan con `--features encryption`."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Protocolo de la re-medición | A: 3+3 intercalado, 1 run por invocación / B: 2+2 ABBA | A | ✅ decidido-por-evidencia: es el protocolo de §22.4/§22.5 y permite bandas |
| 2 | Probe | A: `ENCRYPTED_P99_PROBE=1` en todas / B: solo cifradas | A | ✅ decidido-por-evidencia: con el espejo `reads=0`, el overhead es simétrico |
| 3 | Carga de la caja | A: muestrear CPU + procesos de build ajenos antes/después de cada corrida / B: no declarar | A | ✅ decidido-por-evidencia: §22.5 quedó INCONCLUSO por no declararla |
| 4 | Si la caja se contamina a mitad | A: repetir el par en calma / B: publicar con la carga anotada | A con banda; B declarado si no hay calma | ✅ aplicado B: la caja nunca estuvo silenciosa (19-46 % CPU ambiente, builds ajenos en E2/P3/E3) → se publica con la carga anotada y la banda declarada no concluyente |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (a) el cifrado NO se debilita por velocidad (AEAD y orden "epoch durable ANTES de cifrar" intactos, ADR-0057 D3); (b) este carril no edita `src/**`; (c) el bench compila sin la feature `encryption`; (d) todo número publicado lleva comando + entorno + fecha (Regla 11).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --lib --features encryption -E 'test(encrypted_read_path_copies_are_pinned) or test(mirror_reflects_writes_and_appends)'` → **2 passed** · `cargo clippy -p vantadb --bench encrypted_p99 --features encryption -- -D warnings` → limpio · `cargo fmt --check` → rojo AJENO (`vanta-memory/src/adapters/standalone/llm_runner.rs`, carril ajeno; mi diff no tiene Rust) · `node scripts/docs/check-links.mjs` / `check-docs.mjs` → mis archivos limpios, rojos preexistentes ajenos.
- **Deuda pendiente:** techo del espejo = límite declarado (512 B/nodo a 100d ⇒ 256 MiB ≈ 524k nodos); el contador hits/misses del `DecryptCache` y el desglose fino del reopen (≈150 ms) quedan en `src/**` (fuera de zona).

## Deuda técnica (Regla 6)

Sin deuda nueva: medición + documentación. Saldo neto: 0.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | 6 corridas publicadas con carga ✅ · §22.10 con números/veredicto/atribución ✅ · pins verdes ✅ |
| **Commit** | Commit atómico convencional, verificación mecánica |
| **Release** | N/A (bench + docs, no user-visible) |

## Herramientas necesarias
- Terminal Rust (cargo bench / nextest / clippy / fmt)
- codegraph_codegraph_explore (blast radius)

**Skills cargadas (SDP):** `performance-optimization` (pinned), `incremental-implementation`, `test-driven-development`, `context-engineering`, `writing-guidelines`, `documentation-skill` (Regla 3) · base `campaign-executor`/`progreso`/`writing-plans` cubiertas por el prompt de pipeline cargado.

## Investigation Notes

- **PASO 0 medido (no se re-deriva):** los +31/+50/+92 % existían el 2026-11-28; FIND-598 cerró el 2026-11-30 (`1db483a3f`) con `SegmentMirror` (indirección 0 %, `reads=0`) y gate de §22.8 −2,5/+0,4/−6,0 % (no certificable, caja a 3-97 %).
- FIND-1106 (cerrada) midió el fsync por epoch: **3,93 ms** de mediana en su sesión; **esta sesión lo midió a 9,29-9,96 ms** (caja ~2,4× más lenta para fsync: create 781-827 ms vs 409,6). Los absolutos solo se comparan dentro de la sesión.
- **Ventana de medición:** 2026-12-19 02:57 → ~03:25 (−04:00), rustc 1.95.0, i5-1235U, 31,78 GB, GloVe-100 25k × 100d, commit `731bfdb04`.
- **Binarios:** plaintext `sha256 AAABDA09…` · encrypted `2103B519…` (copiados a `evals/results/find670_{plain,enc}.exe`: alternar features hacía que cargo recompilara en cada invocación).
- **Carga por corrida (antes → después):** P1 0→27 % · E1 28→36 % · P2 19→46 % · E2 29→31 % (aparecen 2 procesos de build) · P3 24→26 % (2) · E3 23→54 % (4). Nunca silenciosa.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- **SECURITY:** no aplica (no se toca lógica de cifrado; clave publicada de tempdir; no se loguea material de clave).
- **PERFORMANCE:** aplica — medición con baseline §22.5/§22.8; sin optimización.

## Steps

### Step 1: Preparar binarios y entorno
- **Archivos:** `target/release/deps/encrypted_p99*`
- **Acción:** `cargo bench -p vantadb --bench encrypted_p99 -j 2 --no-run` (claro) y con `--features encryption`; registrar toolchain, commit, RAM/CPU/OS.
- **Verify:** ambos `--no-run` exit 0.
- **Estado:** ✅ COMPLETED (5m28s + 4m51s; binarios `e552416091ad4f4b` y `029a2238616f7381`)

### Step 2: P1 (claro, probe)
- **Archivos:** `evals/results/find670_P1.*`
- **Acción:** 3+3 intercalado; carga antes/después.
- **Verify:** `mode=plaintext`, `ram_bound=ok`.
- **Estado:** ✅ COMPLETED (p50 2.3414 / p95 4.2952 / p99 5.6107 ms; hits=10)

### Step 3: E1 (cifrado, probe)
- **Archivos:** `evals/results/find670_E1.*`
- **Acción:** misma invocación con `--features encryption`.
- **Verify:** `mode=encrypted`, `hits>0`, PROBE con `reads`, MIRROR con `plaintext_bytes`.
- **Estado:** ✅ COMPLETED (p50 2.2602 / p95 3.6840 / p99 4.6778; reads=0; MIRROR 12 800 016 B / 25 000 nodos / 21,95 ms)

### Step 4: P2/E2, P3/E3
- **Archivos:** `evals/results/find670_{P2,E2,P3,E3}.*`
- **Acción:** repetir el ciclo intercalado; declarar contaminación.
- **Verify:** 6 corridas con exit 0 y carga registrada.
- **Estado:** ✅ COMPLETED (6/6 exit 0; E2/P3/E3 con builds ajenos concurrentes)

### Step 5: Consolidar artefacto y deltas
- **Archivos:** `evals/results/encrypted_p99_2026-12-19_find670.json`
- **Acción:** parsear las 6 corridas, afirmar 3+3, deltas por par, medianas y bandas; carga incluida.
- **Verify:** `node evals/results/find670_consolidate.mjs` → `wrote … (6 runs)`.
- **Estado:** ✅ COMPLETED (bandas A y B falsas en p50/p95/p99: la dispersión intra-variante supera el efecto)

### Step 6: Atribuir cold start / p50 / flush
- **Archivos:** `BENCHMARKS.md` §22.10
- **Acción:** con OPEN_PROBE/FSYNC_PROBE + PROBE MIRROR + los números nuevos, atribuir o declarar no-atribuible.
- **Verify:** cada afirmación con su evidencia.
- **Estado:** ✅ COMPLETED

  - **p50:** paridad (−3,47 %). El probe asigna el 100 % de la pasada a `residual` (recorrido + distancia, que el claro también paga); no queda bucket del camino cifrado.
  - **cold start:** +17,92 % (1,066 → 1,257 s ≈ +191 ms) = 4 epochs de registry × 9,29-9,96 ms ≈ **38 ms** (FSYNC_PROBE, medido; un reopen vacío cuesta 70,9-78,7 ms según OPEN_PROBE) + ≈150 ms de AEAD + I/O del reopen poblado (no desglosado sin instrumentación nueva).
  - **flush:** el bimodal de §22.5 (−82,4 %) **no se reprodujo**: las seis corridas 0,174-0,354 s. Fue artefacto de máquina, no AEAD. El +17,65 % de mediana queda dentro del spread ×2: no separable del ruido.
  - **insert:** sin coste medible (−10,78 %): el AEAD de escritura se amortiza contra el fsync del WAL.

### Step 7: Actualizar §22 y verificar
- **Archivos:** `docs/user/operations/BENCHMARKS.md`
- **Acción:** §22.10 con comando, entorno, carga, tabla 3+3, deltas por par, bandas, veredicto y atribución; enlace al artefacto.
- **Verify:** pins verdes · clippy bench limpio · docs checks de mis archivos limpios.
- **Estado:** ✅ COMPLETED

## Dependencias
- FIND-1106 (wave 3) — cerrada; su probe de fsync es input de la atribución.
- FIND-598 (steps 3/4) — cerrada; el espejo es el estado medido.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (tier Fast: docs + bench, sin paths de la tabla adversarial) · lanzamiento fallback: el modelo pinned del revisor agotó cuota; corre en el modelo de la sesión del orquestador (independencia de contexto, no de modelo)
- **Premisa (H-07):** confirmada (con una discrepancia de transcripción, corregida) — `node evals/results/find670_consolidate.mjs` reproduce §22.10.1 (medianas, pares, bandas, cold/flush) desde los 6 raw; los +31/+50/+92 de §22.5 están en `encrypted_p99_2026-11-28.json`. El mínimo cifrado de `insert` estaba transcrito como 79.348 (la mediana) y es 76.581 (E1): corregido en §22.10.1.
- **Enfoque:** correcto — protocolo 3+3 de §22.4/§22.5 con carga muestreada por corrida; atribución por probe determinista (`reads=0`, buckets 0.00 %) y banda declarada no concluyente; §22.5 se conserva y se supersede por referencia.
- **Cómo se probó:** re-derivación desde los 6 `.results.txt` + artefacto (determinista salvo `timestamp`); spot-check de MEDIAN P1/E1; self-checks `hits=10`, `ram_bound=ok`, `mode`/`wal_version`, `PROBE INDIRECTION reads=0` en las 3 cifradas; hashes de binarios AAABDA09/2103B519; `731bfdb04` es ancestro del HEAD; `benches/` y `src/storage/vfile.rs` sin cambios; §22.8 (−2.5/+0.4/−6.0) citado correcto. No re-ejecutados: el 3+3 (~25 min) ni los pins nextest.
- **Ronda 1:** 🔴 cambios requeridos — `insert` min cifrado (corregido) y resolver los `.exe` (borrados); opcionales aplicados: wording del presupuesto + criterion, aclaración del +31,34 % y de la cota de cold start, rango de carga, comando de P3/E3, hardening del consolidador, `ValidatePattern`.
- **Veredicto (ronda 2):** ✅ approve — los 8 ítems verificados en los archivos; consolidación re-corrida limpia (mismos números, 6 líneas de carga embebidas).

## Notas
- `cargo fmt --check` falla por `vanta-memory/src/adapters/standalone/llm_runner.rs` (carril ajeno sin commitear); mi diff no contiene Rust.
- `check-links`/`check-docs` fallan por 10 links rotos preexistentes ajenos + un kind mismatch; ninguno en mis archivos (filtrado por nombre).
