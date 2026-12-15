---
title: "FIND-494: persistir vector_dim en el formato VNDX"
kind: task
status: completed
---

# FIND-494: persistir la dimensión del índice en el formato (sin barrido O(n) al reabrir)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-14-backlog-codigo-workspace-2.md` (Task 20)
- **Fuente:** Backlog FIND-494 (wave 5, sin dependencias)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust core
- **Turns estimados:** ~15
- **Medición:** `rg -n 'vector_dimension' src/index/graph/core.rs` → `core.rs:172-185` (caché o `nodes.iter().find_map`); `bytes.rs:632-635` construye con `AtomicUsize::new(0)` al deserializar. Re-ejecutar al cerrar.
- **Creado:** 2026-12-15
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/index/serialize/file.rs` (persist/load, sync_to_mmap), `src/index/port_impl.rs:186` (deserialize_payload — sin cambio necesario), `src/index/core.rs:286` (helper de test) |
| Callees | `CPIndex.vector_dim` (core.rs), `VectorRepresentations` |
| Implicaciones | Formato VNDX: campo `u64` al final del payload. Sin bump de versión (ver Spec). Tests que parchean bytes por offset desde el final (`deserialize_node_count_exceeds_remaining`) deben ajustarse. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/index/graph/core.rs`, `src/index/serialize/bytes.rs`, `src/index/serialize/file.rs`, `src/index/serialize/mod.rs`, `src/index/graph/types.rs`, `src/binary_header.rs`, `src/migration.rs` (extractos), `src/index/port_impl.rs` (extracto), `tests/compat_v090.rs` (extracto)
- **Archivos referenciados hacia dentro:** `bytes.rs` usa `graph::{HnswConfig, ENTRY_POINT_NONE}`, `IvfIndex`, `FilterBitset`
- **Archivos que referencian a los editados:** `file.rs` y `port_impl.rs` llaman a `serialize_payload`/`deserialize_payload`; `core.rs` declara `vector_dim`
- **Veredicto impacto:** medio — contrato de disco; mitigado por campo trailing sin cambio de layout previo + compat en ambas direcciones (ver Spec)

## Contrato
"La dimensión se persiste en el formato con compat v8 y se lee sin barrido al reabrir": `cargo nextest run --profile audit -p vantadb --test compat_v090` + `cargo nextest run --profile audit -p vantadb index::serialize` + `cargo nextest run --profile audit -p vantadb --lib index::graph` verdes; test RED→GREEN de roundtrip que afirma el atómico restaurado sin invocar `vector_dimension()`.

## Spec (decisiones con evidencia)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Gate de versión del campo nuevo | A) Bump plaintext 8→10 conservando 9=cifrado: rompe los checks `v >= 9` de `file.rs:96,103,354` e `init.rs:1494` (v10 plaintext se clasificaría cifrado), exige tocar `graph/types.rs` + `storage/engine/init.rs` (fuera de la zona exclusiva) y contradice ADR-0060 D5 (rollback v0.9.0). B) Sin bump: campo trailing tras IVF; el lector viejo ignora bytes finales (no hay assert `pos==len` en `deserialize_payload`) y el nuevo lee ausencia como 0 (patrón `pos < len` de v7/v8 `bytes.rs:416-432`) | B | ✅ decidido-por-evidencia (`bytes.rs:579-602` fin del payload sin assert de fin; `binary_header.rs:133` validate_compat; zona exclusiva) |
| 2 | Fuente al serializar | A) Llamar `vector_dimension()` (mueve el barrido O(N) al flush: prohibido por el detalle). B) Atómico cacheado tal cual (`load(Relaxed)`) | B | ✅ decidido-por-evidencia (detalle §8; `note_vector_dimension` core.rs:192-200 ya puebla el atómico en el write path) |
| 3 | Dimensión persistida stale | A) Gana siempre la persistida: un índice vaciado (`forget_vector_dimension_if_empty` core.rs:288-292 solo actúa si pasa por `remove_node`) quedaría clavado. B) Persistida solo si `node_count > 0`; vacío → 0 (FIND-411) | B | ✅ decidido-por-evidencia (riesgo del plan: "ignorar el campo si node_count == 0") |
| 4 | Confianza en el campo persistido (enmienda post-review R1+R2) | A) Tal cual: un byte corrupto en la cola plaintext (sin checksum) envenena la dimensión para siempre sin rebuild. B) Validar contra la dimensión parseada de los nodos (capturada gratis en el bucle de parseo): si hay ground truth gana la parseada; el campo persistido es load-bearing solo cuando ningún nodo lleva vector (único caso sin ground truth) y el índice no está vacío | B | ✅ review round 1 (REQUEST CHANGES R1/R2) → corregido; round 2 objetó tautología (campo inerte con validación pura) → load-bearing acotado + test discriminante (sin campo: 0; con campo: 4) |
| 5 | Invariante ADR-0057 D1 en types.rs (review R3) | A) Dejar deuda para el lead: HEAD queda autocontradictorio ("exact byte layout, forever" falso tras +8 bytes). B) Rewording en el mismo commit: trailing appends como único crecimiento permitido de una versión congelada | B | ✅ `graph/types.rs` (fichero clave del detalle §2, ruta corregida) + doc primaria del test en file.rs. `docs/api/STORAGE_FORMATS.md` queda como deuda documental para el lead |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** un índice v8 viejo (sin campo) abre y deriva la dimensión lazy (comportamiento actual intacto); un índice vaciado adopta dimensión nueva (FIND-411); el marcador cifrado v9 y su payload plaintext no cambian de versión; ningún barrido nuevo en flush ni en apertura.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --test compat_v090` · `cargo nextest run --profile audit -p vantadb index::serialize` · `cargo nextest run --profile audit -p vantadb --lib index::graph` · `cargo clippy -p vantadb --lib --tests -- -D warnings` · `cargo fmt --check`
- **Deuda pendiente:** (1) progreso no elimina la fila del Backlog (fichero prohibido en esta tarea); queda para el lead. (2) `docs/api/STORAGE_FORMATS.md` aún documenta el layout v8 sin el campo trailing FIND-494 (fuera de la zona exclusiva; el invariante en código `graph/types.rs` ya está corregido).

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda — se paga la deuda "dimensión no persistida" (FIND-494).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato de arriba + fmt/clippy/nextest acotados |
| **Commit** | Commit local aislado con task ID, rutas de la zona exclusiva + task file + avance |
| **Release** | N/A (infra de formato aditiva; release-plz) |

## Herramientas necesarias
- Terminal Rust (cargo nextest/clippy/fmt)

**Skills cargadas (SDP):** campaign-executor, progreso, ponytail, source-driven-development, doubt-driven-development (base); incremental-implementation, test-driven-development, context-engineering (lifecycle BUILD); rust-write-tests (base esperada del detalle). `SDP: campaign-executor, progreso, ponytail, source-driven-development, doubt-driven-development, incremental-implementation, test-driven-development, context-engineering`

## Investigation Notes
- Sin bump de versión: el campo va al final (tras el bloque IVF, `bytes.rs:225-241` serializar / `:579-602` deserializar). Lector viejo: ignora el trailing (no hay assert de fin). Lector nuevo + fichero v8: `remaining < 8` → 0 → derivación lazy intacta.
- `sync_to_mmap` (`file.rs:300-301`) copia solo `nodes`+`entry_point` del índice reconstruido: debe copiar también `vector_dim` para no perder la dimensión restaurada tras un flush mmap.
- `deserialize_node_count_exceeds_remaining` parchea "los últimos 8 bytes" como node_count; con el campo nuevo pasan a ser `vector_dim`: ajustar el offset a `len - 17` (node_count 8 + ivf_present 1 + vector_dim 8, índice vacío).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fase 1 — Evidencia de Debugging (GATE — solo tipo Bug)

- **Repro:** roundtrip serialize→deserialize deja `vector_dim == 0`; la primera `vector_dimension()` barre `nodes.iter().find_map` (worst case O(N), una vez por apertura).
- **Hipótesis:** el formato no persiste la dimensión (verificado en código: `bytes.rs:632-635`).
- **1 variable controlada:** persistir el atómico cacheado como `u64` trailing y leerlo sin barrido.
- **Test RED:** `vector_dimension_persisted_roundtrip_without_sweep` (Step 1).

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — toca formato de persistencia (trust boundary disco→memoria): un `vector_dim` corrupto en un fichero manipulado se acepta como el resto de campos del payload (mismo nivel de confianza que `config.m`). Sin dependencias nuevas. `cargo audit` no aplica (sin cambios de deps).
- [ ] **PERFORMANCE** — toca serialización (hot path de flush): +8 bytes por índice; elimina el barrido O(N) de la primera llamada tras reabrir. Sin bench before/after: el cambio es aditivo en tamaño y sustractivo en trabajo; baseline no aplica (no es optimización especulativa, es el contrato).

## Steps

### Step 1: RED — tests de persistencia de dimensión en bytes.rs
- **Archivos:** `src/index/serialize/bytes.rs`
- **Acción:** test roundtrip (atómico restaurado sin llamar a `vector_dimension()`), test payload v8 sin campo (truncar los últimos 8 bytes del roundtrip futuro simulando fichero viejo — en RED el truncado rompe la carga: evidencia), test índice vacío ignora dimensión persistida
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib index::serialize::bytes::tests::vector_dimension` → RED esperado
- **Estado:** ✅ COMPLETED (RED: roundtrip atómico 0≠4; legacy truncado UnexpectedEof)

### Step 2: GREEN — escribir/leer `vector_dim: u64` trailing en bytes.rs
- **Archivos:** `src/index/serialize/bytes.rs`
- **Acción:** al serializar, tras el bloque IVF, escribir `self.vector_dim.load(Relaxed) as u64` sin llamar a `vector_dimension()`; al deserializar, si quedan ≥8 bytes y `node_count > 0`, leer y restaurar el atómico; actualizar comentario derived y el offset de `deserialize_node_count_exceeds_remaining`
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib index::serialize` verde
- **Estado:** ✅ COMPLETED (24/24; warning pos corregido)

### Step 3: file.rs — sync_to_mmap conserva vector_dim + test reopen
- **Archivos:** `src/index/serialize/file.rs`
- **Acción:** copiar `vector_dim` en `sync_to_mmap`; test `persist_and_load_restores_vector_dimension` (persist_to_file → load_from_file, atómico restaurado)
- **Verify:** `cargo nextest run --profile audit -p vantadb --lib index::serialize` verde
- **Estado:** ✅ COMPLETED (25/25)

### Step 4: Verify full acotado + OCR + cierre
- **Archivos:** —
- **Acción:** fmt/clippy/nextest (compat_v090 + serialize + graph), `pwsh dev-tools/ocr-review.ps1`, review P2-01, /cleanCA sobre el scope, commit aislado, registro en avance
- **Verify:** comandos del Contrato
- **Estado:** ✅ COMPLETED (serialize 30/30, encryption 43/43, compat_v090 9/9, graph 16/16, clippy -D warnings limpio, fmt OK; campaign_verify_cmd exit -1 sin salida → shell, declarado. OCR preview sin Critical/High. Review round 3 ✅ approve)

## Dependencias
- Ninguna (wave 5; FIND-1046 cerrada, se parte de HEAD)

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (tier adversarial: toca `src/index/serialize/**`); pin original sin cuota → fallback 1 intento con el modelo de la sesión (muse-ember-1.1-free) → **review no independiente** (mismo modelo), declarado.
- **Premisa (H-07):** confirmada con matiz por el revisor — `rg vector_dimension core.rs` → `:172` def, `:177-180` find_map solo si atómico 0; matiz: `find_map` corta en el primer nodo con dim>0 (worst-case, no caso común). Re-medición del implementador al cerrar: mismo comando, `:172-185` intactos.
- **Enfoque:** round 1 REQUEST CHANGES (5 Required). Cerrados en código: R1 validación contra parseado + test corrupto; R2 heal al cargar + comentario; R4 test IVF presente; R5 test sync_to_mmap. R3 (invariante "exact byte layout forever" en `graph/types.rs:23-27`) fuera de la zona exclusiva → escalado al lead como deuda (ver Deuda pendiente); el test byte-identical ahora declara su alcance real.
- **Cómo se probó:** revisor re-ejecutó los comandos del contrato (serialize 25/25 → tras fixes 29/29; encryption 42/42; compat_v090 9/9) e inspeccionó el reader v0.9.0 real (`git show v0.9.0:...bytes.rs` sin assert de fin) para la dirección old-reader→new-file.
- **Veredicto:** ✅ approve (round 3, contexto fresco ses_d86029175ffe6m4qC3MiptjEfN; mismo modelo que el autor → no independiente, declarado en RESULTADO). Round 1 REQUEST CHANGES (5 Required) → round 2 REQUEST CHANGES (campo inerte) → opción B aplicada → round 3 approve sin Critical/Required. Premisa re-medida por el revisor: `rg vector_dimension core.rs` → `:172-185` intacto; `git show HEAD:...bytes.rs` → atómico 0 pre-cambio.

## Notas
- Rollback: `git revert` del commit (formato aditivo: revertir deja de escribir el campo; los ficheros con campo siguen abriendo en el lector anterior).
