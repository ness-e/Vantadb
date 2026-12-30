---
title: "FIND-186 - guard ERR-011: diagnostico accionable sin auto-salvage"
kind: task
status: completed
description: "Decision B del owner: el guard mantiene el fail-loud y no auto-repara; el mensaje suma tipo de incoherencia, shard y comando de salvage. El witness CH-06 estaba mal armado (1*off->return gastaba el off en Begin y dejaba un residuo coherente); re-apuntado a 2*off->return alcanza el guard y el RED/GREEN queda medido."
tags: [vantadb, wal, durabilidad, err-011, salvage]
---

# FIND-186: el guard ERR-011 nombra el shard, el tipo de incoherencia y el comando

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md:44`
- **Fuente:** `docs/dev/Backlog.md:184` (fila `FIND-186`), review SCH-06 (H1)
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟡 Media
- **Tipo:** fix (diagnóstico) — no feature
- **Medición:** `rg -n "vanta-cli wal salvage" src/wal_sharded.rs` → **1** antes (un comentario preexistente; NO 0, corregido en la 2.ª pasada del review) · **4** al cerrar (Δ+3: `SALVAGE_HINT` + 2 asserts de test; la emisión del guard sigue siendo **una**). RED/GREEN del witness: `cargo nextest run --profile chaos -p vantadb --features failpoints` → **FAILED** con el guard neutralizado (`ERR-011 witness moved: … recovered automatically`) → **2/2 pass** con el guard en pie
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ✅ COMPLETED — entregable (mensaje accionable) + witness re-apuntado que **alcanza** el guard, con RED y GREEN medidos

## Decisión del owner (2026-12-06): opción B

| Opción | Qué implica | Coste | Veredicto |
|---|---|---|---|
| **A) Auto-salvage** | El open dispara `salvage()` solo: trunca shards a un prefijo coherente y replaya sin preguntar | Cambia durabilidad fail-loud por un drop silencioso decidido por el motor; el operador no ve que perdió el tail | **Descartada** por el owner |
| **B) Mensaje accionable** | El guard sigue abortando; el mensaje nombra shard + tipo + comando y deja el salvage opt-in donde ya vive (`vanta-cli wal salvage`, FIND-109) | ~10 líneas; conserva el contrato fail-loud | **Elegida** |

## Impacto mapeado (Regla 0)
- **Archivos leídos completos:** `src/wal_sharded.rs` (1-130, 600-660, 1015-1095), `src/cli.rs` (14-40, 510-547), `src/storage/engine/init.rs` (676-735, 780-809, solo lectura).
- **Referencias hacia dentro:** `verify_shard_counts` tiene 2 callers de producción — `src/wal_sharded.rs:641` (recovery de `ShardedWal`) y `src/storage/engine/init.rs:787` (recovery del engine) — y los dos quedan cubiertos porque el texto nace en la misma función. Tests que dependen del texto: `src/wal_sharded.rs:1036` (`test_verify_shard_counts_shapes`, asserts `shard {n}`) y `tests/chaos_migration.rs:277-296` (witness: asserts de shard + tipo + comando + aviso destructivo).
- **Referencias salientes:** `salvage_shard_counts`/`salvage_preview`/`salvage` (`src/wal_sharded.rs:169-327`) y el subcomando `WalCommand::Salvage` (`src/cli.rs:542-546`; flag global `--db` en `src/cli.rs:21-23`).
- **Veredicto impacto:** solo texto de diagnóstico. La detección (`Option<String>` cuando los counts son incoherentes) y el punto de aborto no cambian; `init.rs` no se toca. Los tres asserts existentes siguen satisfechos porque el prefijo del mensaje es byte-idéntico.

## Steps

| # | Step | Estado |
|---|------|--------|
| 1 | RED: test del mensaje (shard + tipo + comando) en `mod tests` | ✅ |
| 2 | GREEN: `SALVAGE_HINT` + las dos ramas de `verify_shard_counts` | ✅ |
| 3 | VERIFY: fmt + clippy + nextest focalizado | ✅ |
| 4 | Re-medición de la premisa (H-02) contra el witness designado | ✅ (witness re-apuntado, ver §Re-apuntado) |
| 5 | Re-apuntar el witness + RED/GREEN medidos | ✅ |

## Por qué el path no va en el mensaje

`verify_shard_counts` recibe **solo counts** (`&[u64]`) — no tiene la ruta. Meter `base_path` en la firma obligaría a tocar `src/storage/engine/init.rs` (carril de otro dueño) para ganar un path que el operador ya conoce: es el `--db` que acaba de usar. El hint nombra el comando y su global, no una ruta inventada.

## Verificación (mecánica)
- `rustfmt --edition 2021 --check src/wal_sharded.rs` → exit 0
- `cargo clippy -p vantadb --all-targets -- -D warnings` → exit 0 (re-ejecutado tras el fix del review)
- `cargo nextest run -p vantadb --lib wal_sharded::tests` → **42/42 pass** (incluye el test nuevo, `test_verify_shard_counts_shapes` y los dos de salvage)
- **Re-apuntado del witness:** `cargo fmt --check` → exit 0 · `cargo clippy -p vantadb --features failpoints --all-targets -- -D warnings` → exit 0 ·
  `cargo nextest run --profile chaos -p vantadb --features failpoints --build-jobs 4` → **2/2 pass** ·
  `cargo nextest run --profile audit -p vantadb --features failpoints -E 'test(wal_sharded)'` → **40/40 pass**

## H-02 — El witness no alcanzaba el guard (RESUELTO: re-apuntado y medido)

El witness designado de la fila es `tests/chaos_migration.rs` escenario 3 (SCH-06),
que abre con `open_engine(dir_c)` y exige un `Err` del guard ERR-011.

**Medido en HEAD antes del re-apuntado (2026-12-06):** el escenario **no producía el
`Err`** — `open_engine` devolvía `Ok`.

**Mecanismo (estático, confirmado por el reviewer; corregido por medición):**

| # | Hecho | Evidencia |
|---|---|---|
| 1 | El failpoint del escenario era `1*off->return`: gasta el «off» en la **primera** escritura al WAL | `tests/chaos_migration.rs:253` |
| 2 | Esa primera escritura es el `Begin(txn)` del batch, **no** una group-write | `src/storage/engine/insert.rs:994-995` |
| 3 | El `batch_append` de shard 0 falla **antes** de escribir, así que ningún grupo aterriza | `src/wal.rs:1023` (failpoint en la cabecera de `batch_append`, antes de `src/wal_sharded.rs:572-577`) |
| 4 | El residuo medido es `[3, 3, 2, 2]` — **shape aceptada**, el guard no dispara | volcado por shard con `WalReader`, ver §Re-apuntado |
| 5 | `[3, 3, 2, 2]` es coherente (`max - min = 1`, no creciente) | `verify_shard_counts`, `src/wal_sharded.rs:82-107` |

Es decir: con `1*off->return` el escenario nunca escribía «entre grupos de shard».

**Corrección de dos inferencias previas (declaradas para que nadie las reutilice):**

1. El residuo **no** era `[1, 0, 0, 0]`; era `[3, 3, 2, 2]` (los 9 registros del fixture
   v1 más el `Begin` del batch). La conclusión —«shape aceptada, guard inalcanzable»—
   se sostenía, el número no.
2. El candidato propuesto en la fila, `put_batch_wal_chunk_fail`
   (`src/storage/engine/insert.rs:1002-1005`), **no** sirve: (a) con `SMALL_RECORDS = 8`
   hay un solo chunk, y el hook exige `chunk_idx > 0`, así que ni dispara; (b) con ≥2
   chunks el hook falla **antes** de `append_batch_wal` del chunk 1, dejando el chunk 0
   completo — un residuo **balanceado** (`[251, 250, 250, 250]`), otra vez aceptado.

## Re-apuntado del witness (2026-12-06)

El fallo «entre grupos» se consigue con el **mismo** failpoint y un token distinto:
`2*off->return` gasta los dos primeros hits en el `Begin` y en el grupo de shard 0, y
falla el grupo de shard 1. Residuos medidos (4 shards, `SMALL_RECORDS = 8`):

| Arm | Residuo por shard | `open_engine` |
|---|---|---|
| `1*off->return` (anterior) | `[3, 3, 2, 2]` | `Ok` — guard no alcanzado |
| **`2*off->return` (nuevo)** | **`[5, 3, 2, 2]`** | **`Err`** — `WAL shard 1 is truncated: 3 durable records, but round-robin requires at least 4; aborting recovery …` |
| `3*off->return` | `[5, 5, 2, 2]` | `Err` — nombra `shard 2` |

El arm nuevo es el mínimo: dos registros del batch aterrizan en shard 0 y ninguno en
shards 1-3, que es exactamente la incoherencia que el guard previene.

### RED / GREEN medidos

- **RED:** neutralizando el guard en sus **dos** invocaciones (`src/wal_sharded.rs:653` y
  `src/storage/engine/init.rs:786`; el open del engine usa la de `init.rs`), el escenario
  **recupera automáticamente** el layout incoherente y el test falla donde debe:
  `panicked at tests/chaos_migration.rs:267: ERR-011 witness moved: the incoherent shard
  layout was recovered automatically`. Ambas neutralizaciones fueron revertidas
  byte a byte (`git diff src/wal_sharded.rs src/storage/engine/init.rs` → vacío).
- **GREEN:** `cargo nextest run --profile chaos -p vantadb --features failpoints
  --build-jobs 4` → **2 tests run: 2 passed** (`chaos_migration_failpoint_…` 3.7 s,
  `chaos_integrity_failpoints_certification` 0.4 s).

### Aserciones del witness (lo que ahora queda clavado)

El guard aborta (no repara), así que el mensaje es el único sitio donde el operador
aprende que hay un camino de reparación. El test exige, cada cláusula con su motivo:
`WAL shard 1` (el shard ofensor), `truncated` (el tipo de incoherencia),
`aborting recovery` (fail-loud), `vanta-cli wal salvage` (el comando), `--dry-run`
(el paso de inspección), `on a copy` (el comando es destructivo) y `quarantin`
(la cola descartada se cuarentena, no se borra).

### ⚠️ El comando de verify del brief NO ejecuta este witness

`--profile audit` hereda el `default-filter` de `.config/nextest.toml`, que **excluye**
`binary(chaos_migration)` (`:68-69`). Cualquier `-E` se ANDea con ese filtro, así que
`cargo nextest … --profile audit -E 'test(chaos_migration)'` reporta **0 tests** y
**exit 4** (`error: no tests to run`) — no ejecuta nada (corregido en la 2.ª pasada del
review: NO es un verde vacío con exit 0; medido `Summary 0 tests run` + exit 4). La
exclusión es deliberada (test pesado: el job `certification.yml` lo corre semanalmente),
así que no es el defecto de `FIND-908` (aquel guard no corría en **ningún** perfil). El
witness vive en `[profile.chaos]`
(`:146-147`, `default-filter = "test(chaos_integrity_failpoints) or test(chaos_migration)"`).
**Comando correcto:** `cargo nextest run --profile chaos -p vantadb --features failpoints`.

## Review (GATE P2-01)

- **Tier:** adversarial (`src/wal*.rs` en la primera pasada; esta pasada solo toca `tests/`). **Modo:** fresh (reviewer distinto).
- **Reviewer (1.ª pasada):** `vanta-review`, contexto fresco, sesión `ses_db540f091ffeQtzcGTDXtUyWwn`.
- **Veredicto:** 🔴 **changes-required** en la primera pasada.
- **Hallazgo required (aplicado):** el hint llamaba «repair» a un comando **destructivo**
  (`salvage` trunca cada shard al prefijo coherente, `src/wal_sharded.rs:313-334`) y
  omitía la advertencia canónica «on a copy» de `src/error.rs:523`. Reescrito:
  «Inspect first with `vanta-cli wal salvage --dry-run` **on a copy**, with the same
  --db; the non-dry run truncates each shard to the coherent prefix (the discarded tail
  is **quarantined** next to the shard, not deleted).» El test ahora lo fija
  (`truncated.contains("on a copy")` y `.contains("quarantin")`), así que no puede
  regresar a un «repair» a secas.
- **Nit opcional (no aplicado, declarado):** si el render del error incluye
  `Error::recovery_hint()`, la guía puede imprimirse dos veces. Cosmético.
- **Estado tras la corrección:** el cambio required está aplicado y verificado
  (`cargo nextest run -p vantadb --lib wal_sharded::tests` → 42/42).

### Segunda pasada (witness re-apuntado) — `ses_db3853871ffeJHJuvwIxOV92FC`

- **Reviewer:** `vanta-review`, contexto fresco.
- **Veredicto:** 🔴 **changes-required** sobre el **artefacto** (dos afirmaciones
  medidas falsas en este task file); el cambio de código/test se declaró `sound`.
- **R1 (aplicado):** la Medición decía «0 antes»; el baseline real era **1**
  (`git show 2a80b044f^:src/wal_sharded.rs` → 1 match, el comentario preexistente).
  Corregido a «1 antes · 4 al cerrar (Δ+3)».
- **R2 (aplicado):** decía que `--profile audit -E 'test(chaos_migration)'` sale con
  **exit 0**. Medido: **exit 4** (`error: no tests to run`). Corregido. La conclusión
  operativa no cambia: el witness sólo corre bajo `--profile chaos`.
- **O1 (aplicado):** el comentario fijaba el residuo `[5, 3, 2, 2]` pero las aserciones
  no lo comprobaban; añadidos `"3 durable records"` y `"requires at least 4"`.
- **Nits (aplicados):** citas a `tests/chaos_migration.rs:269` → `:277-296` y a
  `src/wal_sharded.rs:1023` → `:1036`.
- **O2 (NO aplicado — fuera de zona, y la premisa del reviewer es inexacta):** el
  reviewer afirma que el comentario de `src/wal_sharded.rs:69-71` sobre el paridad con
  `Error::recovery_hint` «ya no es cierto». No es así: `src/error.rs:523` **sí** dice
  «on a copy». La única deriva real es que `error.rs:523` todavía llama «repair» al
  comando destructivo (la palabra que la 1.ª pasada rechazó en nuestro hint). Es
  preexistente, vive en `src/error.rs` (fuera de zona y de esta fila) → **queda para
  una fila `FIND-*` propia**, no se cuela en este changeset.
- **Determinismo (adjudicado por el reviewer):** estructural, no suerte — fixture 9
  registros WAL → `next_shard = 9 % 4 = 1` → `Begin` a shard 1 → `batch_append` desde
  `10 % 4 = 2`; hits 1=`Begin`, 2=grupo shard 0 (aterriza), 3=grupo shard 1 (`return`).
  `[profile.chaos]` corre `test-threads = 1` y el frame entero se toma bajo
  `insert_lock`, así que es estable entre runs.
- **Cierre:** con R1/R2/O1/nits aplicados y re-verificado
  (`cargo nextest run --profile chaos -p vantadb --features failpoints` → 2/2), la fila
  queda `✅ COMPLETED`. **No se auto-aprueba la 3.ª pasada:** el orquestador decide si
  la corre o acepta este registro.

