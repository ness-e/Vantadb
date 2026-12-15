---
title: "FIND-189: coste del hash-chain en rutas buffered"
kind: task
status: completed
description: "A/B del coste del SHA-256 chain en el WAL buffered: mismo append path sobre v3 (chained) vs v2 legacy. Medido 127-223 ns/registro para el chain completo (2,0-3,9x menos que los +450-500 ns de la fila); el hash solo 102,5 ns. Las 3 alternativas evaluadas con evidencia y sin opt-out silencioso; de paso se corrigió la contabilidad del harness en batch>1."
---

# FIND-189: coste del hash-chain en rutas buffered (+450-500 ns/registro, SHA-256 por frame)


## Metadata
- **Plan file:** [2026-12-14-backlog-codigo-workspace-2.md](../plans/2026-12-14-backlog-codigo-workspace-2.md) — Task 11
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-189` (Origen: review VER-01 (F1))
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust (bench + test)
- **Turns estimados:** 18
- **Medición:** `rg -n 'chain_hash' src/wal.rs` → `:201-214`, `:1015`, `:1072` (rutas que la fila cita; el fichero sigue teniendo las mismas)
- **Creado:** 2026-12-14T00:00
- **last-synced:** 2026-12-14T20:40
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `append_with_frame` (`wal.rs:1015`), `batch_append` (`wal.rs:1072`), `write_frame` (`wal.rs:1381`, reescritura de redacción), `verify_wal_file` (`wal.rs:2243`), `verify_wal_file_v4` (`wal.rs:2348`), `WalCrypto::frame` (`wal.rs:592` → `chain_hash_v4`) |
| Callees | `sha2::Sha256` (dependencia directa, SHA-NI vía `cpufeatures`), `crc32c`, `postcard` |
| Implicaciones | El digest del chain es contrato con `vanta-cli verify`, `WalChainReport` y los recibos `ChainEvidence` (VER-10/FIND-307). Cambiar el algoritmo o el orden de los bytes rompe WALs y recibos existentes. El único cambio seguro es el *cómo se alimenta el hasher*, sin cambiar digest. El bench nuevo no toca producción. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `benches/wal_throughput.rs` (460 L). De `src/wal.rs` (~4200 L) se leyeron completas todas las regiones que el cambio toca o puede romper: chain/constantes `:84-214`, header `:265-392`, crypto `:394-708`, writer struct + open `:740-958`, `append`/`batch_append` `:960-1123`, `maybe_sync`/`sync`/`rotate` `:1125-1230`, `write_frame`/redacción `:1360-1480`, `verify_wal_file` `:2100-2280`, tests del chain `:3140-3200`, `:3520-3650`, byte-identidad `:3724-3847`. El resto del fichero (recovery, crypto v4 tests, helpers) no se toca; su estructura se mapeó con `codegraph_codegraph_explore`.
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `sha2` (workspace dep), `crc32c`, `postcard`, `tempfile` (bench), `criterion` (bench), `benches/common/mod.rs` (`apply_fixed_profile`).
- **Archivos que referencian a los editados (referencias entrantes):** `src/wal_sharded.rs` (`append`/`batch_append`/`flush_all`), `src/storage/engine/coordinators.rs` (`WalCoordinator`), `src/attestation.rs` (`is_chained` para `ChainEvidence`), `src/bin/vanta-cli.rs`/`cli_handlers/wal.rs` (`vanta-cli verify`), `vantadb-mcp` (`wal_verify`), `benches/canonical_p99.rs` (no mide WAL).
- **Veredicto impacto:** **bajo**. El cambio planeado es: (a) código de bench nuevo (no compila a producción), (b) un test unitario nuevo que pina el comportamiento anti-bypass, (c) opcionalmente el *interior* de `chain_hash` sin cambiar su digest. Ningún formato on-disk cambia; los golden de byte-identidad `:3754`, `:3803` y el test legacy `:3622` deben seguir verdes.

## Contrato

"`cargo bench -p vantadb --bench wal_throughput -- wal_chain` (mismo host) imprime el A/B chain-on vs chain-off de las celdas buffered (`never|periodic` × `batch_1|batch_100`) y el micro-A/B del hasher, el delta por registro queda registrado en este task file y en `docs/user/operations/BENCHMARKS.md` §22.3.3, `cargo nextest run --profile audit -p vantadb -E 'test(wal)'` pasa (incluye byte-identidad del frame y el golden del chain; el único rojo es el pre-existente `physical_erasure`, FIND-1103) y un test pinea que un writer nuevo produce frames con cola de chain (sin opt-out de configuración)."

## Spec (SDD)

> No es feature-add de API pública (solo bench + test). Las decisiones que sí se toman:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Cómo aislar el coste del chain | A: A/B en el path real abriendo un fichero v2 legacy vs v3 con el mismo bench/host (mide hash **y** los 64 B de framing) / B: micro-bench solo del hasher (subestima el framing) / C: flag en el writer (viola anti-bypass) | A, con B como micro-grupo complementario | ✅ decidido-por-evidencia: `wal_writer_keeps_legacy_framing_on_v2_file` (`wal.rs:3622`) ya prueba que un v2 existente se escribe legacy sin tocar producción; C está prohibido por la fila |
| 2 | Optimización del hasher | 4 `update` (actual) / 1 `update` con concatenación previa / BLAKE3 | medir; aplicar solo si la ganancia supera el ruido y el digest no cambia | ✅ se decide con la corrida del micro-grupo (ningún cambio de digest es aceptable) |
| 3 | Anti-bypass | test que pina que un writer nuevo emite frames con cola de chain (behavioral) | test unitario en `wal.rs` | ✅ decidido: un opt-out de configuración acortaría el frame 64 B y el test fallaría |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. El digest del chain (`prev ‖ len_le ‖ payload ‖ crc_le`, SHA-256) es contrato on-disk: NO se cambia.
  2. Un WAL v3/v5 existente debe seguir verificando (`vanta-cli verify`, `WalChainReport`).
  3. El chain NO se puede desactivar en producción: se deriva de `format_version >= WAL_CHAIN_VERSION` (3), sin flag de configuración.
  4. Un fichero legacy (v2) sigue escribiéndose legacy al abrirlo (compat documentada, no migración in-place).
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb -E 'test(wal)'` · `cargo clippy -p vantadb --lib --tests -- -D warnings` · `cargo fmt --check`.
- **Deuda pendiente:** ninguna nueva. El número que la fila afirmaba (+450-500 ns) se re-mide y se registra con su valor real.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-189: coste del hash-chain en rutas buffered` |
| `lastAction` | último step ✅ |
| `result` | `PARTIAL` ↔ ⏳ IN PROGRESS · `OK` ↔ ✅ COMPLETED |
| `nextAction` | próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-215 (siguiente de la wave 2) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda nueva (bench + test; ningún `unsafe`, ningún `unwrap` en producción).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato del task file + fmt/clippy/nextest acotados + el A/B imprime números |
| **Commit** | Commit atómico convencional con task ID vía `dev-tools/git-commit-isolated.ps1` |
| **Release** | N/A (bench interno; sin cambio de comportamiento público) |

## Herramientas necesarias
- Terminal Rust (`cargo bench`/`clippy`/`nextest`/`fmt`)
- `codegraph_codegraph_explore` (blast radius) · `codebase-memory-mcp_check_index_coverage` (cobertura)

**Skills cargadas (SDP):** `performance-optimization` (pinned, hot path de hashing), `deprecation-and-migration` (pinned, schema/formato storage), `incremental-implementation` (slices), `source-driven-development` (docs de sha2/criterion si hace falta), `doubt-driven-development` (cambio crítico de contrato), `ponytail` (mínimo diff); `progreso`/`campaign-executor` cubiertos por el pipeline en ejecución.

## Investigation Notes

- **Líneas de la fila vs realidad (2026-12-14):** `chain_hash` sigue en `:201-214`; call sites `:1015` (`append_with_frame`) y `:1072` (`batch_append`); v4 `chain_hash_v4` `:693-708` llamado desde `WalCrypto::frame` `:592`; reescritura de redacción `write_frame` `:1381`; verificaciones `:2243` (v3) y `:2348` (v4).
- **Los "golden `record_hash` :3557, :3605" del prompt están desfasados:** hoy `:3557`/`:3605` caen en `wal_chain_report_tampered_shard_is_not_ok` y en el reader legacy. Los golden reales del frame son `wal_plaintext_path_is_byte_identical_without_key` (`:3754`), `wal_sharded_plaintext_path_is_byte_identical_without_key` (`:3803`) y `wal_writer_keeps_legacy_framing_on_v2_file` (`:3622`). Ese drift es esperado: el fichero creció (estas líneas ya cambian con el test nuevo de más abajo).
- **SHA-NI:** el host es un Alder Lake i5-1235U (con SHA-NI) y `sha2 0.10.9` despacha en runtime por `cpufeatures` (`src/sha256/x86.rs:100`, `shani_cpuid` detecta `sha,sse2,ssse3,sse4.1`); el feature `asm` no está activado pero la implementación intrínseca sí existe. No hay optimización de algoritmo disponible sin cambiar el digest.
- **`is_chained` solo depende de `format_version`** (`:125-127`) y `format_version` sale del header on-disk (`open_impl` `:874`); no existe setting de configuración que lo altere (`rg 'chain' src/config.rs` → 0).
- **Plan/Paso 0:** el bench existente mide append/lote completos; las celdas `always` las domina el fsync. La A/B se corre sobre `never`/`periodic` (buffered).

### Resultados medidos (2026-12-14, i5-1235U · 31,8 GiB · Win11 Pro 26200 · rustc 1.95.0)

**A/B del chain en el path real** (`wal_chain_cost`, 10 000 registros de ~24 B por iteración, total real tras corregir la contabilidad):

| Celda | chain on | chain off | Δ por registro |
| :--- | ---: | ---: | ---: |
| `never/batch_1` (corrida 1) | 9 336 µs | 7 109 µs | **222,7 ns** |
| `never/batch_1` (corrida 2) | 8 689 µs | 6 869 µs | **182,0 ns** |
| `never/batch_1` (corrida 3) | 8 878 µs | 7 114 µs | **176,4 ns** |
| `never/batch_100` (corrida 1) | 5 209 µs | 3 942 µs | **126,7 ns** |
| `never/batch_100` (corrida 2) | 5 267 µs | 3 810 µs | **145,7 ns** |
| `never/batch_100` (corrida 3) | 5 997 µs | 3 937 µs | **206,1 ns** |
| `periodic/batch_1` | 340 836 µs | 120 960 µs | no informativo (fsync domina; CIs no comparables) |
| `periodic/batch_100` | 205 668 µs | 221 474 µs | no informativo (CIs solapados: 171,9–226,3 vs 218,5–224,3) |

Conclusión: el chain cuesta **127–223 ns/registro** en el path buffered (3 corridas). El SHA-256 solo (micro-grupo) son **102,5 ns**: **4,4–4,9× menos** que los +450–500 ns de la fila. El chain completo (hash + framing) es **2,0–3,9× menor**. Es **19–24 %** del append bufferizado de 24 B en `Never` (869 vs 687 ns/registro), un modo que no se envía (el default es `Periodic`): ahí el delta cae bajo el ruido del fsync. En el path de durabilidad es <1 %.

**Micro-A/B del hasher** (`wal_chain_hash_updates`, SHA-256 de `prev‖len‖payload‖crc`):

| Variante | tiny (24 B) | realistic (424 B) | v4 (440 B ct) |
| :--- | ---: | ---: | ---: |
| 4 `update` (código actual) | 102,5 ns | 298,9 ns | 292,7 ns |
| cabeza fusionada (3/2 `update`) | 102,8 ns (+0,3 %) | 293,7 ns (−1,8 %) | 332,4 ns (+13,6 %, CI 314–352) |
| 1 `update` con concatenación | 158,6 ns (+55 %) | 354,0 ns (+18 %) | no medido |

Decisión: **no se aplica ningún cambio** a `chain_hash`. La ganancia de fusionar la cabeza no es reproducible (y en v4 empeora); concatenar paga la copia. `Sha256` de 64 B = 102 ns en este host (2 compresiones por el padding) → el hash es el componente dominante del delta, no los `write_all`.

**Alternativas:**
1. *Un solo `update` del frame contiguo* → rechazada por medición (la copia cuesta más que los 3 `update` ahorrados).
2. *BLAKE3* → rechazada por formato: cambia el digest y rompe `vanta-cli verify`, `WalChainReport` y los recibos `ChainEvidence`; requeriría migración completa + dependencia nueva. No se agrega.
3. *Coalescing por lote* → sin ganancia adicional: el chain es secuencial (`record_hash` → `prev` del siguiente); lo único amortizable (el `write_all`) ya lo hace `batch_append`, y el A/B lo confirma: el coste por registro no desaparece (127–206 ns en `batch_100` vs 176–223 ns en `batch_1`; la tendencia a la baja no es estable).

- **Bug de contabilidad del harness (corregido):** `run_iter` empujaba `elapsed/batch_size` por lote y criterion sumaba eso → en `batch>1` el tiempo reportado era `total/batch_size` (throughput inflado ×batch_size). El histograma p50/registro NO estaba afectado. Los números de la tabla de W7 en §22.3.3 (`:2455-2464`) para `batch>1` quedan marcados como inflados en esa sección, con el ancla explícita.


## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — resueltas con la corrida (coste real, ganancia de las 3 alternativas) |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: no hay input de usuario, auth, FFI ni dependencias nuevas. El bench solo abre ficheros temporales propios y un header v2 válido.
- [x] **PERFORMANCE** — aplica: es el objeto de la tarea. `performance-optimization` cargada; baseline/impacto medidos con criterion en las celdas buffered y micro-grupo del hasher.

## Steps

### Step 1: A/B harness en el bench (chain on/off + micro update-strategy)
- **Archivos:** `benches/wal_throughput.rs`
- **Acción:** añadir `legacy: bool` a `run_iter`/`bench_one` (seed del header v2 antes de abrir) y dos grupos nuevos: `wal_chain_cost/{chain_on|chain_off}/{never|periodic}/batch_{1|100}` y `wal_chain_hash_updates/{four_updates|merged_head|one_update_concat}/tiny|realistic` (+ `v4_four_updates`/`v4_merged_head`), documentados contra `src/wal.rs:201-214` y `:693-708`. Además se corrigió la contabilidad del harness: en `batch>1` se entregaba a criterion `total/batch_size` en vez del total.
- **Verify:** `cargo bench -p vantadb --bench wal_throughput --no-run` → ✅ compila (4m 25s, perfil bench).
- **Estado:** ✅ COMPLETED

### Step 2: Test anti-bypass del chain
- **Archivos:** `src/wal.rs` (módulo `tests`, junto a `wal_writer_keeps_legacy_framing_on_v2_file`)
- **Acción:** `wal_writer_always_chains_new_segments`: abre un writer nuevo (config default, sin flags), appendea un registro y verifica sobre el fichero en disco que (a) el `format_version` del header es chained y (b) el frame mide `4 + payload + 4 + CHAIN_FRAME_EXTRA`. Un opt-out de configuración acortaría el frame 64 B y el test fallaría. La primera versión comparaba constantes entre sí (`3 >= 3`); el review P2-01 la rechazó por tautológica y se reemplazó.
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(wal_writer_always_chains_new_segments) or test(wal_plaintext_path_is_byte_identical_without_key) or test(wal_sharded_plaintext_path_is_byte_identical_without_key) or test(wal_writer_keeps_legacy_framing_on_v2_file) or test(append_with_frame_matches_the_chain_head_without_rotation)'` → ✅ 5 tests run, 5 passed.
- **Estado:** ✅ COMPLETED

### Step 3: Correr baseline y A/B
- **Archivos:** ninguno (output en `target/criterion`)
- **Acción:** `--save-baseline before` sobre las celdas buffered (pre-cambio) y `--save-baseline ab-before` sobre los grupos nuevos; segunda corrida de las celdas `never` para reproducibilidad.
- **Verify:** ✅ dos corridas con delta consistente (ver Investigation Notes).
- **Estado:** ✅ COMPLETED

### Step 4: Decidir la optimización con evidencia
- **Archivos:** `src/wal.rs` (no se tocó)
- **Acción:** el micro-grupo muestra que fusionar la cabeza no da ganancia reproducible (tiny +0,3 %, realistic −1,8 %, v4 +13,6 % con CI solapado) y que concatenar para un solo `update` es más caro (+55 % tiny, +18 % realistic). **No se aplica ninguna optimización**; la decisión queda documentada (alternativas 1/2/3 evaluadas).
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(wal)'` → 127 run, 126 passed, 1 failed PRE-EXISTENTE (`physical_erasure`, FIND-1103, ajeno).
- **Estado:** ✅ COMPLETED

### Step 5: Registrar el número
- **Archivos:** `docs/user/operations/BENCHMARKS.md` §22.3.3 + inventario del bench, este task file
- **Acción:** tabla A/B con host, comando, fecha, interpretación y decisión; aviso de inflación ×batch_size de los throughput publicados antes.
- **Verify:** revisión del diff `docs/user/operations/BENCHMARKS.md` (frontmatter intacto; sin enlaces nuevos).
- **Estado:** ✅ COMPLETED

### Step 6: Verify full + review + commit
- **Archivos:** el conjunto
- **Acción:** fmt, clippy (lib+tests+benches), nextest acotado, OCR review, review P2-01 en 3 rondas (vanta-review) y commit aislado con `dev-tools/git-commit-isolated.ps1`.
- **Verify:** `cargo fmt --check` ✅ · `cargo clippy -p vantadb --lib --tests --benches -- -D warnings` ✅ · `cargo bench -p vantadb --bench wal_throughput --no-run` (plaintext y `--features encryption`) ✅ · review P2-01: ✅ approve (no independiente)
- **Estado:** ✅ COMPLETED


## Dependencias
- Ninguna (wave 2). FIND-1035 (wave 3, también `src/wal.rs`) NO se toca aquí.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto y modelo frescos pero **mismo modelo de la sesión** → veredicto **no independiente**, declarado; requiere segunda revisión con modelo distinto o humana antes de cerrar el plan, según AGENTS.md §Fallback de modelo).
- **Premisa (H-07):** confirmada en la ubicación (`rg -n 'chain_hash' src/wal.rs` → `:201-214`, `:1015`, `:1072` siguen existiendo; re-ejecutado por el revisor) y **refutada en la magnitud**: los +450–500 ns/registro de la fila no se reproducen (SHA-256 solo = 102,5 ns; chain completo = 127–223 ns).
- **Enfoque:** A/B en el path real (v2 legacy vs v3 chained) en vez de instrumentar producción; BLAKE3 rechazado por cambiar el digest; micro-grupo para separar hash de framing. El revisor no encontró forma de que el changeset altere el digest on-disk ni desactive el chain.
- **Cómo se probó:** `cargo bench -p vantadb --bench wal_throughput -- wal_chain` (2 corridas del A/B), `cargo nextest run --profile audit -p vantadb -E 'test(wal)'` (126/127; el rojo es FIND-1103 pre-existente), goldens de byte-identidad, `vanta-cli verify` sobre el fixture v0.9.0, `cargo fmt --check`, `cargo clippy -p vantadb --lib --tests -- -D warnings`.
- **Ronda 1 (changes-required) → reconciliación:**
  - [CRITICAL] task file sin el delta → **stale**: el revisor lo leyó antes de mi sync; ya está registrado.
  - [CRITICAL] test anti-bypass tautológico → **accionable, arreglado**: reemplazado por `wal_writer_always_chains_new_segments` (behavioral sobre el frame en disco).
  - [HIGH] el Δ mezclaba hash y framing al comparar con la fila → **accionable, arreglado**: se citan por separado (102,5 ns hash-only → 4,4–4,9×; 127–223 ns chain completo → 2,0–3,9×).
  - [HIGH] convenciones de intervalo mezcladas entre filas → **accionable, arreglado**: tabla por corrida, cada Δ de la misma corrida.
  - [HIGH] la línea de latencias no distinguía el brazo A/B → **accionable, arreglado**: imprime `chain_on`/`chain_off`.
  - [MEDIUM] grupo A/B sin `MODE` y medición plaintext en build cifrado → **accionable, arreglado**: A/B gateado a `cfg(not(feature = "encryption"))`.
  - [MEDIUM] aviso de contabilidad apuntaba a la tabla equivocada → **accionable, arreglado**: ancla explícita a la tabla de W7 (`:2455-2464`).
  - [MEDIUM] celdas `periodic` no transcriptas → **accionable, arreglado**: en la tabla como no informativas.
  - [MEDIUM] claim de SHA-NI sin evidencia válida → **accionable, arreglado**: `sha2 0.10.9` `src/sha256/x86.rs:100` + CPU Alder Lake.
  - [MEDIUM] comando del doc ≠ contrato → **accionable, arreglado**: contrato y doc usan `-- wal_chain` (y se explica qué corre cada filtro).
  - [MEDIUM] 25 % en modo no-default → **accionable, arreglado**: 21–24 % en `Never`, con la nota de que el default `Periodic` queda bajo el ruido.
  - [LOW] "exact same code path" → **accionable, arreglado**: "same append body".
  - [LOW] micro-copia sin guard → **trade-off aceptado**: `chain_hash` es `pub(crate)`, el bench no puede llamarlo; se documenta contra el nombre y líneas de la función.
  - [LOW] perfil de muestreo mal descrito → **accionable, arreglado** en Notas.
  - [LOW] citas de líneas de los goldens desfasadas → **accionable, arreglado** (`:3754`, `:3803`).
  - [LOW] dependencia del seed v2 → **trade-off aceptado y documentado** en el bench.
  - [LOW] "~25 %" aritmético → **accionable, arreglado** (21–24 %).
- **Ronda 2 (changes-required) → reconciliación:**
  - [MEDIUM] los números `never` publicados no coincidían con el artefacto persistido (solo guarda la última corrida) y la frase de amortización contradecía esa corrida → **accionable, arreglado**: corrida 3 corregida a los valores persistidos (176,4 / 206,1 ns), procedencia aclarada (A/B = `mean`, micro = `slope`; `new/` = última corrida) y la amortización pasa a "tendencia, no mecanismo estable".
  - [LOW] citas de goldens desfasadas 4 líneas y longitud del bench → **accionable, arreglado**: `:3754`/`:3803`, 425 L.
  - [NIT] "78 syncs" solo aplica a `batch_1` → **accionable, arreglado**: 78 / 50.
  - [NIT] docstring "default config" y prefijo `wal_throughput/` en la línea A/B → **accionable, arreglado**: docstring reformulado; la línea usa el prefijo del grupo (`wal_chain_cost` para la A/B).
- **Ronda 3 (approve) → nits residuales:** longitud del bench (`425 L` → 460 L) y rango `batch_1` (`170–223` → `176–223`) → **arreglados**. Los 4 items de la ronda 2 quedaron `confirmed-fixed`.
- **Veredicto:** ✅ **approve** (ronda 3; no independiente por modelo compartido). Rondas: 1 ❌ (16 findings: 12 arreglados, 2 trade-offs, 2 stale) · 2 ❌ (4 findings, todos arreglados) · 3 ✅ approve.

## Notas

- El bench `wal_throughput` declara el perfil fijo (`apply_fixed_profile`: warm-up 3 s, medición 5 s, confianza 95 %, ruido 5 %); el `sample_size(10)` lo fija cada grupo de `bench_one` — el micro-grupo `wal_chain_hash_updates` corre con el default de criterion (100 muestras), por eso sus estimaciones son más estrechas.
- `ponytail:` el A/B v2-vs-v3 mide el chain completo (hash + 64 B de framing); el micro-grupo separa el hasher. No se instrumenta producción.
- **Reproducir:** `cargo bench -p vantadb --bench wal_throughput -- wal_chain` (grupos `wal_chain_cost` y `wal_chain_hash_updates`). Estimadores: A/B = `mean`; micro = `slope`. `target/criterion` conserva solo la ÚLTIMA corrida (`new/estimates.json`); las anteriores se transcribieron de su salida impresa (cada Δ es de una misma corrida).
- **Fail pre-existente (NO tocado):** `storage::engine::delete::physical_erasure::deleted_payload_is_erased_from_the_wal_segments` (FIND-1103; ya documentado en `docs/dev/tasks/complete/FIND-1056.md`). El filtro `test(wal)` lo captura por su nombre. 126/127 del filtro pasan.
- **Re-medición del bench existente:** `never/batch_1` re-corrido contra el baseline `before` → −13,4 % (p=0,03) y `periodic/batch_1` sin cambio. El path de producción no cambió (diff solo de tests/bench): la deriva entra en la banda de ruido del host (las dos corridas A/B difieren ±6 %). Las celdas `batch>1` no son comparables contra `before` porque el fix de contabilidad cambia su unidad (×batch_size).
- **Paridad de verificación (WAL pre-cambio):** `target\debug\vanta-cli.exe --db tests/fixtures/v0.9.0/db verify --json` → `ok: true`, 4 shards `format_version: 3`, 1 record cada uno, `status: "verified"`, exit 0. El fixture commiteado de v0.9.0 (escrito por código anterior) sigue verificando byte-idéntico.
- **Regla 9 / `canonical_p99`:** no aplica — no hay cambio en el hot path de producción (`chain_hash`, `append`, `batch_append` y el formato on-disk quedan intactos; el diff de `src/wal.rs` es un `#[test]`). El bench medido es el específico del WAL, no el canónico de insert/search.
- **OCR delegation:** `pwsh dev-tools/ocr-review.ps1 -Format json` → Rule Group 1 (Rust + durability) sobre `src/wal.rs`. Self-review contra el grupo: sin `unwrap`/`expect` nuevo en producción (solo `assert!` en test), sin `unsafe`, sin locks, sin cambio de crypto/digest, sin cambio de config de backend, sin solapamiento de área (durabilidad leída). Sin Critical/High. `docs/pipeline-state.json` (grupo 2) es WIP de otro carril.
- **/cleanCA sobre el scope (Apéndice V):** 🔴 0 · 🟡 0 · 🟢 0. El cambio en `wal.rs` es un test de 25 líneas sin producción nueva; el bench crece con un enum implícito `Option<bool>` (2 modos: A/B + serie normal) y helpers existentes reusados. Sin stuttering nuevo (`chain_hash_micro`, `wal_chain_cost`). Deuda neta: **negativa** (bench más honesto: contabilidad corregida y coste aislado).
- **Review P2-01:** ver §Review.

