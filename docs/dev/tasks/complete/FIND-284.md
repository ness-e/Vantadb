---
title: "FIND-284: angostar la sección crítica de put_batch (DUR-03) con medición"
kind: task
status: completed
description: "Decisión por evidencia: el purge_lock write-guard único de put_batch_inner no es angostable sin romper DUR-03 (purga inline en Stage A, RMW de stats en Stage C); orden de locks documentado en Regla 8 y wiki."
---

# FIND-284: angostar la sección crítica de put_batch (DUR-03) con medición

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md` (Task 1, wave 0)
- **Fuente:** Backlog FIND-284 / digest Paso 0 del lote (Task 1 del plan)
- **Esfuerzo:** 🟢 2-4h (appetite 1d)
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (análisis de concurrencia + docs) — sin símbolo público nuevo
- **Turns estimados:** 8
- **Medición:** `rg -n -e 'fn put_batch_inner' -e 'let _batch_guard' src/sdk/api/memory.rs` → `:1972` / `:2041` (re-medición al cierre: misma salida, sin cambio; la variante sin `-e` devuelve 3 hits — el tercero es el comentario `:2070`)
- **Creado:** 2026-12-14T00:00
- **last-synced:** 2026-12-14T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de edición (Step 4 = cierre: review R2 + commit)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `Embedded::put_batch` (`memory.rs:1950`, único caller de `put_batch_inner`); bindings Python/WASM/MCP vía SDK |
| Callees | `resolve_existing_for_write_locked:940`, `purge_expired_record_locked:1002`, `commit_batch` → `batch_insert_with_opts` (engine, `insert_lock`), `replace_derived_indexes_batch` (`serialization/impl_index.rs:288`), `rebuild_vector_index`, `audit_commit` (`builder.rs:283`) |
| Implicaciones | **Sin cambio de código en `memory.rs`**: el análisis concluye que el guard único no es angostable (ver Investigation Notes). Único cambio: regla de orden de locks en `.opencode/rules/concurrency-async.md` (repo separado). Sin cambios de API, serialización ni comportamiento público |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/api/memory.rs` secciones `:860-1041` (resolvers/purge locked), `:1578-1717` (`insert_one_internal`), `:1947-2331` (`put_batch`+`put_batch_inner` completos vía codegraph), `:3655-3714` (`purge_expired`); `tests/edge_cases.rs:584-679`; `.opencode/rules/concurrency-async.md` completo; `.opencode/rules/api-contract.md` completo; `benches/canonical_p99.rs:1-160`
- **Archivos referenciados hacia dentro:** `purge_lock` = `engine.sdk_purge_lock` (`storage/engine/mod.rs:383`, init `init.rs:256`), `Arc<RwLock<()>>` parking_lot compartido por todos los `Embedded` del engine (FIND-651, `builder.rs:48-52,107,237`)
- **Archivos que referencian a los editados:** `concurrency-async.md` lo referencia todo `src/sdk/**` que toca locks; el único fichero a editar es esa regla (repo `.opencode`, commit propio con Gate H)
- **Veredicto impacto:** bajo — 0 líneas de Rust modificadas; docs-only. El riesgo de la tarea era de CORRECTITUD (mover el lock), no de superficie

## Contrato
"`put_batch` conserva el invariante anti-deadlock DUR-03 con medición `canonical_p99` sin regresión" — operacionalizado: test `put_batch_mixed_live_and_expired_upserts_do_not_deadlock` verde + suite `put_batch` (lib + integration) verde + bench `canonical_p99` sin regresión. **Comandos exactos** (el perfil `audit` excluye `binary(edge_cases)` por default-filter y el `-E` se intersecta — sin el flag corre 0 tests, exit 1; ver `.config/nextest.toml`):
- `cargo nextest run --profile audit -p vantadb --test edge_cases --ignore-default-filter -E 'test(put_batch)'` → `2 tests run: 2 passed, 27 skipped` (worktree limpio HEAD `493fc7385`)
- `cargo nextest run --profile audit -p vantadb --lib -E 'test(put_batch)'` → `15 tests run: 15 passed, 2894 skipped`

**Matices medidos:** (a) `canonical_p99` mide `CPIndex` puro (`benches/canonical_p99.rs:8,44`) — nunca toca `Embedded`/`put_batch`/`purge_lock`, así que un A/B timed no puede detectar ni beneficio ni regresión del guard (ver Spec #3); (b) la política >10% de `docs/user/operations/BENCHMARKS.md:528` es **informativa** (`:529`: abre issue vía job `bench-informational`, no bloquea el PR) — el texto "exige ADR o revert" de la fila sobredeclara el gate; (c) el r3 (doble decremento de stats) **no tiene pin en el path batch** — solo el deadlock (MEMG-11 r2) está pineado (ver Spec #1).

## Spec (decisiones por evidencia — sin símbolo público nuevo)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Angostar el guard entre Stage A y Stage B? | A) Soltar tras Stage A, readquirir en B — reabre la race DUR-03 r3: dos writers snapshotan la misma generación (`previous`) y ambos aplican el decremento de stats en Stage C → df negativo (observable: `impl_text_index.rs:252` `"text index {label} would go negative"` → `Err`). B) Mantener guard único (decisión DUR-03) | **B** | ✅ decidido-por-evidencia — **con evidencia separada por mitad del invariante**: deadlock pineado por `edge_cases.rs:589` (MEMG-11 r2, single-thread, no asserta stats); r3 stats **sin pin en batch** (el race test `edge_cases.rs:642` cubre `put`, no `put_batch`) → candidato FIND-284-B (abajo). El rationale r3 vive en comentarios (`memory.rs:1595-1602`, `:2032-2040`) |
| 2 | ¿Angostar Stage C (soltar tras `commit_batch`)? | A) Soltar tras el commit WAL — `replace_derived_indexes_batch` es RMW sobre stats df (`impl_index.rs:396-418`) contra el RMW homólogo de `purge_expired`; una purga/upsert intercalado duplica el decremento. `remove_edge_locked`/`ensure_edge_locked` además ASUMEN el guard retenido (`graph.rs:548,600`). B) Mantener | **B** | ✅ decidido-por-evidencia (`impl_index.rs:288-506`, `memory.rs:2239-2248`) |
| 3 | ¿Medir con `canonical_p99` before/after? | A) Corrida timed ×2 (~30 min c/u) — el bench no ejerce el path del guard: mediría ruido sobre `CPIndex`. B) Gate `--no-run` de compilación + baseline citado (`docs/user/operations/BENCHMARKS.md:515`: insert 176.3 s · p99 1.4446 ms) + justificación escrita (Regla 9: sin path compartido no hay claim que medir) | **B** | ✅ decidido-por-evidencia (`benches/canonical_p99.rs:8,30-54,85-108`) |
| 4 | ¿Mover `audit_commit` (:2182) fuera del guard? | A) Mover antes de Stage A — journaliza "accepted" un lote que Stage A puede rechazar (cambia semántica proof-of-write). B) Soltar/re-adquirir solo para el append — ventana de race nueva + churn de orden de locks por un `logger.record`. C) Dejarlo (está entre Stage A y B, ya es el mínimo) | **C** | ✅ decidido-por-evidencia (`builder.rs:283-307`, `memory.rs:2165-2188`) |
| 5 | ¿Documentar `purge_lock` en la regla de orden global? | A) `.opencode/rules/concurrency-async.md` Regla 8 como lock más externo — invisible en clone limpio (repo `configOpencode`, gitignored por el padre). B) Solo en este task file. C) `docs/wiki/architecture/concurrency.md` (tracked; su sección "Qué NO está verificado" dejaba el orden de locks como pregunta abierta) — sobrevive a clone/CI | **A + C** | ✅ decidido-por-evidencia (orden real: `memory.rs:2041` retiene purge mientras `commit_batch:2225` toma `insert_lock`; `purge_expired_record_locked:1036` llama `engine.delete` bajo purge). Ejecutado: A = commit `17e67f7` (repo `.opencode`); C = párrafo `[HECHO]` en la wiki |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** DUR-03 — un único `purge_lock.write()` cubre resolve + insert + reemplazo de índices en `put_batch_inner` (`:2041`→fin) y en `insert_one_internal` (`:1603`); orden `purge_lock → insert_lock` nunca invertido; ninguna key expirada se purga bajo read-guard (deadlock MEMG-11 r2). parking_lot `RwLock` no reentrante: todo purge inline usa variantes `*_locked` (`:940`, `:1002`).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --test edge_cases --ignore-default-filter -E 'test(put_batch)'` · `cargo nextest run --profile audit -p vantadb --lib -E 'test(put_batch)'` · `cargo fmt --check` · `cargo clippy -p vantadb --lib --tests -- -D warnings`
- **Deuda pendiente:** ninguna de código. Candidata FIND (colateral, para el orquestador — Backlog.md es WIP ajeno en esta wave): `canonical_p99` no cubre el path SDK `put_batch`/`purge_lock`; un claim de perf sobre el guard necesitaría un bench SDK-level nuevo.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-284: angostar sección crítica de put_batch (DUR-03) con medición |
| `lastAction` | Steps 1-3 ✅ + correcciones R1 de review aplicadas (Steps 1-3, wiki) |
| `result` | `PARTIAL` (pendiente review R2 + commit) |
| `nextAction` | Step 4: review R2 → commit local aislado (task file + wiki + avance) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-316 (wave 0, siguiente del plan) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda introducida. Deuda **registrada como candidata** (filas propuestas para el orquestador — `docs/dev/Backlog.md` y el plan file los escribe el server en esta wave, prohibidos para este carril; ver Notas):
- **FIND-284-A** (bench SDK-level): `canonical_p99` no ejerce `put_batch`/`purge_lock` — un claim de perf sobre el guard necesita bench a nivel SDK. Moneda: bench nuevo en `benches/`.
- **FIND-284-B** (pin r3 batch): test concurrente `put_batch` + `purge_expired` que asserte `Ok` y stats `df ≥ 0` — hoy el r3 batch no tiene pin (solo comentarios). Moneda: `tests/edge_cases.rs`.
- **FIND-284-C** (liberar audit loop): el loop de auditoría post-Stage-C (`memory.rs:2263-2271`) es el único segmento liberable en aislamiento; hacerlo con seguridad exige reordenar shred/version-history fuera de la ventana — fuera del scope docs-only. Moneda: refactor acotado en `put_batch_inner`.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Tests `put_batch` verdes + análisis por segmento con evidencia + regla de locks actualizada |
| **Commit** | Commit local atómico conventional vía `git-commit-isolated.ps1` (task file + avance); regla en repo `.opencode` con su hook |
| **Release** | N/A — sin publish, sin cambio de comportamiento |

## Herramientas necesarias
- Terminal Rust (cargo nextest/clippy/fmt) — MCPs de Rust deshabilitados por default
- `codegraph_codegraph_explore` (blast radius)
- `campaign_verify_cmd` (contrato mecánico antes del commit)

**Skills cargadas (SDP):** `campaign_discover_skills_v2 phase=BUILD keywords=[put_batch,purge_lock,lock ordering,group-commit]` → campaign-executor, progreso, ponytail (full, ya activo), source-driven-development, doubt-driven-development, incremental-implementation, test-driven-development, context-engineering. Todas cargadas con `skill <nombre>` en esta sesión (salidas de carga en el transcript; TDD/incremental gobiernan el proceso, no el artifact docs-only).

## Investigation Notes

**Anatomía del guard** (`put_batch_inner:1972-2331`, guard `:2041` retenido hasta el fin de la fn):
- **Fuera del guard (ya angosto):** `check_read_only`, admisión, validaciones de shape/finitud, `embed_missing_vectors`, validación de dimensión, quota pre-check (`:1980-2021`). Acotación (review R1 #3): NO es cierto que todo lo no-vivo esté fuera — el loop de auditoría de cuarentenas (`:2263-2271`) corre dentro del guard, después del RMW de stats de Stage C (`:2257`), y es liberable en aislamiento (`self.audit` = logger best-effort `builder.rs:270-276`, inputs = `Vec` local `:2109`). No se libera en esta tarea: soltar el guard ahí dejaría también fuera a shred/version-history/rebuild, cuyos hazards sí son reales y concretos — filas shred huérfanas si una purga intercalada borra el nodo recién commiteado antes de que `write_backend_batch` (`:2309`) aterrice, reaparición de snapshot de versión para una key purgada (`:2316`), y entrada fantasma en el índice reconstruido si la purga cae a mitad del snapshot de `rebuild_vector_index` (`:2324`). Liberar SOLO el loop de auditoría exigiría soltar/re-adquirir con una ventana de race nueva entre el RMW de Stage C y shred — candidato FIND-284-C, fuera del scope docs-only de esta tarea.
- **Stage A (`:2061-2163`):** `resolve_existing_for_write_locked` — para keys expiradas PURGA inline (`engine.delete` + `replace_derived_indexes`, `:1036-1037`): mutación bajo el lock, no angostable. Para keys vivas/frescas el resolve es lectura, pero el snapshot (`previous`, versión, quarantine, created_at) alimenta el RMW de Stage C: soltar el guard aquí reabre DUR-03 r3 (dos writers, misma generación, doble decremento → df negativo; `insert_one_internal:1595-1602` documenta el incidente gemelo en `put`). Lo puro de Stage A (`materialize_confidence:661` lee solo input+`seen`; `materialize_valid_at`; clones) no retiene el guard por sí mismo: se ejecuta intercalado con el resolve, y aislarlo no acorta el hold total sin soltar el lock entre medias.
- **Stage B (`:2225`):** `commit_batch` = UNA transacción WAL bajo un solo `insert_lock` (Begin→Insert→Prepare→Apply→Commit). Es el coste dominante (fsync de grupo). Angostar `purge_lock` aquí no reduce fsync (digest Paso 0) y rompería la atomicidad snapshot→commit.
- **Stage C (`:2228-2325`):** `remove_edge_locked`/`ensure_edge_locked` asumen el guard (`graph.rs:548,600`); `replace_derived_indexes_batch` hace RMW de stats (`df`, `doc_count`) contra snapshots `previous` — el homólogo exacto del RMW de `purge_expired` (`:3670+`). `rebuild_vector_index` bajo guard: soltarlo arriesga entrada fantasma (purga a mitad de rebuild → el índice reconstruido resucita el nodo). Shred/version-history son best-effort post-commit pero su estado deriva de la misma generación.
- **Precedente empírico:** el split ya se intentó y deadlockeó (MEMG-11 r2; el test `tests/edge_cases.rs:589` con timeout 30 s es el pin). DUR-03 r3 extendió el guard único a `put_one` por la race de stats. La premisa "angostar" ya fue refutada dos veces por el código; esta tarea la re-verifica por segmento y la cierra con decisión.
- **Limpieza `/cleanCA` sobre el scope:** sin cambios de código; la estructura Stage A/B/C ya cumple SLAP (staging / commit / post-commit como secciones nombradas). Sin símbolos nuevos, sin stuttering nuevo. Informe: limpio.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — la angostabilidad quedó resuelta por segmento con evidencia de código |
| Pendientes de ejecución (downhill) | 0 steps de edición (cierre Step 4: review R2 + commit) |
| % completado | 90% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — no aplica: sin cambios de código, sin input nuevo, sin dependencias. Justificación: el diff es docs-only (task file + regla de locks).
- [x] **PERFORMANCE** — toca un hot path POR ANÁLISIS (no por edición): el baseline canónico es `docs/user/operations/BENCHMARKS.md:515` (insert 176.3 s · search p99 1.4446 ms, Windows dev `-j 1`). Como `canonical_p99` no ejerce `purge_lock`, un A/B timed no mediría el guard: se documenta y se usa el compile-gate `--no-run` citado en `:520`. La política >10% (`:528`) es informativa (`:529`, job `bench-informational`) — no bloquea PRs. Sin regresión posible: 0 líneas de Rust tocadas.

## Steps

### Step 1: Baseline — tests put_batch verdes antes de tocar nada
- **Archivos:** ninguno (lectura/ejecución)
- **Acción:** `cargo nextest run --profile audit -p vantadb --test edge_cases --ignore-default-filter -E 'test(put_batch)'` + `--lib -E 'test(put_batch)'`. Ejecutado en worktree limpio a HEAD `493fc7385` (el árbol compartido estaba roto por el carril FIND-316 en edición activa — WIP ajeno, no tocado): edge_cases `2 tests run: 2 passed, 27 skipped`; lib `15 tests run: 15 passed, 2894 skipped`; `cargo fmt --check` exit 0; `cargo clippy -p vantadb --lib --tests -- -D warnings` exit 0. **Trampa medida:** el comando sin `--ignore-default-filter` corre 0 tests y sale 1 (default-filter del perfil `audit` excluye `binary(edge_cases)`) — falso verde si se lee solo el exit del primer intento.
- **Verify:** ambos exit 0 (incluye `put_batch_mixed_live_and_expired_upserts_do_not_deadlock`)
- **Estado:** ✅ COMPLETED

### Step 2: Análisis de angostabilidad por segmento (hecho en DISCOVERY)
- **Archivos:** `src/sdk/api/memory.rs` (lectura completa de las secciones calientes)
- **Acción:** veredicto por Stage A/B/C + `audit_commit` + medición `canonical_p99` (Spec #1-4)
- **Verify:** evidencia citada por segmento en Investigation Notes
- **Estado:** ✅ COMPLETED (documentado arriba)

### Step 3: Documentar purge_lock en la regla de orden de locks
- **Archivos:** `.opencode/rules/concurrency-async.md` (repo configOpencode) + `docs/wiki/architecture/concurrency.md` (espejo tracked, Spec #5 opción C)
- **Acción:** añadir `purge_lock` como lock más externo en la Regla 8 (orden `purge_lock → cardinality_stats → insert_lock → …`), con su guard único DUR-03 y las variantes `*_locked` asociadas; párrafo `[HECHO]` equivalente en la wiki
- **Verify:** edición aplicada + commit `17e67f7` en repo `.opencode` (hook pre-commit: harness-contract 13 checks OK — Gate H); wiki en el commit de esta tarea
- **Estado:** ✅ COMPLETED

### Step 4: Verify full + OCR + review P2-01 + commit local
- **Archivos:** `docs/dev/tasks/FIND-284.md`, avance, wiki
- **Acción:** verify mecánico (fmt + clippy acotado + nextest acotado en worktree limpio — evidencia en Step 1; `campaign_verify_cmd` en el árbol compartido queda contaminado por WIP ajeno de FIND-316, declarado), `pwsh dev-tools/ocr-review.ps1` (preview de delegación sin API key: sin Critical/High sobre paths propios; paths ajenos `operator_registry.rs`/`pipeline-state.json` fuera de scope), review `vanta-review` contexto fresco, commit vía `git-commit-isolated.ps1`
- **Verify:** todo verde; `rg -n -e 'fn put_batch_inner' -e 'let _batch_guard' src/sdk/api/memory.rs` → `:1972` / `:2041` (sin cambio)
- **Estado:** ✅ COMPLETED (review R3 ✅ approve; commit local aislado al cierre)

## Dependencias
- Ninguna (wave 0). Hermana futura FIND-266 toca este fichero — no implementada aquí.

## Review (GATE — agente distinto, P2-01)

> Ronda 1 (vanta-review, contexto fresco, sesión `ses_d8c97bc9dffe5Fve0ZaSqHHBi7`): 🔴 REQUEST CHANGES — 1 Critical + 7 Required + 3 Optional (detalle en el dictamen R1/R2/R3 del revisor).
> Ronda 2 (vanta-review, mismo revisor): 🔴 REQUEST CHANGES — 1 Required abierto: contradicción interna en `docs/wiki/architecture/concurrency.md:20` y `:34`, que seguían declarando "no verificado" el orden de locks ya afirmado como [HECHO] en `:22`. Resto de R1 cerrado y verificado (comando del contrato con `--ignore-default-filter`, separación deadlock/r3 con candidatos FIND-284-A/B/C, segmento `:2263-2271` acotado, estados sincronizados, espejo wiki tracked, BENCHMARKS con path y matiz informativo). Premisa re-medida: `1972`/`2041`.

- **Revisor:** vanta-review (R1-R3; contexto fresco, distinto del autor)
- **Premisa (H-07):** confirmada — el angostamiento rompería DUR-03 (deadlock MEMG-11 r2 + doble decremento r3); medición en forma `-e` → `:1972`/`2041`
- **Enfoque:** anatomía por segmento A/B/C correcta; huecos nombrados con artefacto (FIND-284-A bench SDK, FIND-284-B pin r3 batch, FIND-284-C liberar audit loop)
- **Cómo se probó:** nextest lib `put_batch` 15/15 + edge_cases 2/2 **con** `--ignore-default-filter` (sin el flag: 0 tests, exit 1); espejo wiki `concurrency.md:20,34` corregido y verificado coherente contra `:22`
- **Checklist anti-hábitos tóxicos:** [x] sin salidas inventadas · [x] aceptación contra comandos exactos · [x] SDP cubierto
- **Veredicto R3:** ✅ approve (R2 → R3: fix de 2 cláusulas verificado por lectura; sin hallazgos nuevos)

## Notas
- Decisión de cierre: **no tocar el lock**. La tarea se cierra con la decisión + evidencia (premisa "no tocar" autorizada por el texto de la tarea y el digest: "la premisa puede ser no tocar").
- Colaterales registrados con ID propuesto en `## Deuda técnica` (FIND-284-A bench SDK, FIND-284-B pin r3 batch, FIND-284-C liberar audit loop). No se escriben en `docs/dev/Backlog.md` ni se edita la fila del plan (`plan:100` "p99 medido" → texto propuesto: "p99 N/A — 0 líneas de Rust; bench no ejerce `purge_lock`") porque ambos ficheros los escribe el server en esta wave (instrucción de lane del orquestador; verificado por el revisor: `git status --porcelain docs/dev/Backlog.md` vacío — la prohibición es de propiedad, no de suciedad). El orquestador decide el registro.
- Proceso: la corrida inicial del contrato sin `--ignore-default-filter` dio 0 tests/exit 1 (falso verde evitable); la verificación válida corrió en worktree limpio `wt-find284` a HEAD `493fc7385` porque el árbol compartido estaba siendo editado por el carril FIND-316 (WIP ajeno roto a mitad — no tocado, R1 worktree). `campaign_verify_cmd` en el árbol compartido heredaría ese breakage ajeno; la evidencia mecánica equivalente (mismos comandos, mismo HEAD) quedó en el worktree.
- `MEMG-11 r2` y `DUR-03 r3` son el precedente: dos intentos de angostar/split, dos regresiones (deadlock / df negativo). Tercera vez = documentar, no reintentar sin rediseño de validación por generación.
