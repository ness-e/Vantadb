---
title: "FIND-186 - guard ERR-011: diagnostico accionable sin auto-salvage"
kind: task
status: in-progress
description: "Decision B del owner: el guard mantiene el fail-loud y no auto-repara; el mensaje suma tipo de incoherencia, shard y comando de salvage. Entregado y verificado. El witness CH-06 no se reproduce en HEAD: tras el abort no queda ningun fichero WAL, asi que el guard nunca se alcanza. Premisa refutada, re-triage."
tags: [vantadb, wal, durabilidad, err-011, salvage]
---

# FIND-186: el guard ERR-011 nombra el shard, el tipo de incoherencia y el comando

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md:44`
- **Fuente:** `docs/dev/Backlog.md:184` (fila `FIND-186`), review SCH-06 (H1)
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟡 Media
- **Tipo:** fix (diagnóstico) — no feature
- **Medición:** `rg -n "vanta-cli wal salvage" src/wal_sharded.rs` → **0** antes · **1** (`SALVAGE_HINT`) al cerrar
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ⏳ IN PROGRESS — entregable COMPLETO y verificado; el witness designado no alcanza el guard por construccion (ver H-02), asi que la fila no puede cerrarse

## Decisión del owner (2026-12-06): opción B

| Opción | Qué implica | Coste | Veredicto |
|---|---|---|---|
| **A) Auto-salvage** | El open dispara `salvage()` solo: trunca shards a un prefijo coherente y replaya sin preguntar | Cambia durabilidad fail-loud por un drop silencioso decidido por el motor; el operador no ve que perdió el tail | **Descartada** por el owner |
| **B) Mensaje accionable** | El guard sigue abortando; el mensaje nombra shard + tipo + comando y deja el salvage opt-in donde ya vive (`vanta-cli wal salvage`, FIND-109) | ~10 líneas; conserva el contrato fail-loud | **Elegida** |

## Impacto mapeado (Regla 0)
- **Archivos leídos completos:** `src/wal_sharded.rs` (1-130, 600-660, 1015-1095), `src/cli.rs` (14-40, 510-547), `src/storage/engine/init.rs` (676-735, 780-809, solo lectura).
- **Referencias hacia dentro:** `verify_shard_counts` tiene 2 callers de producción — `src/wal_sharded.rs:641` (recovery de `ShardedWal`) y `src/storage/engine/init.rs:787` (recovery del engine) — y los dos quedan cubiertos porque el texto nace en la misma función. Tests que dependen del texto: `src/wal_sharded.rs:1023` (`test_verify_shard_counts_shapes`, asserts `shard {n}`) y `tests/chaos_migration.rs:269` (asserts `WAL shard` + `aborting recovery`).
- **Referencias salientes:** `salvage_shard_counts`/`salvage_preview`/`salvage` (`src/wal_sharded.rs:169-327`) y el subcomando `WalCommand::Salvage` (`src/cli.rs:542-546`; flag global `--db` en `src/cli.rs:21-23`).
- **Veredicto impacto:** solo texto de diagnóstico. La detección (`Option<String>` cuando los counts son incoherentes) y el punto de aborto no cambian; `init.rs` no se toca. Los tres asserts existentes siguen satisfechos porque el prefijo del mensaje es byte-idéntico.

## Steps

| # | Step | Estado |
|---|------|--------|
| 1 | RED: test del mensaje (shard + tipo + comando) en `mod tests` | ✅ |
| 2 | GREEN: `SALVAGE_HINT` + las dos ramas de `verify_shard_counts` | ✅ |
| 3 | VERIFY: fmt + clippy + nextest focalizado | ✅ |
| 4 | Re-medición de la premisa (H-02) contra el witness designado | ❌ **refutada** |

## Por qué el path no va en el mensaje

`verify_shard_counts` recibe **solo counts** (`&[u64]`) — no tiene la ruta. Meter `base_path` en la firma obligaría a tocar `src/storage/engine/init.rs` (carril de otro dueño) para ganar un path que el operador ya conoce: es el `--db` que acaba de usar. El hint nombra el comando y su global, no una ruta inventada.

## Verificación (mecánica)
- `rustfmt --edition 2021 --check src/wal_sharded.rs` → exit 0
- `cargo clippy -p vantadb --all-targets -- -D warnings` → exit 0 (re-ejecutado tras el fix del review)
- `cargo nextest run -p vantadb --lib wal_sharded::tests` → **42/42 pass** (incluye el test nuevo, `test_verify_shard_counts_shapes` y los dos de salvage)

## ⚠️ H-02 — El witness no alcanza el guard (por construcción)

El witness designado de la fila es `tests/chaos_migration.rs` escenario 3 (SCH-06),
que abre con `open_engine(dir_c)` y exige un `Err` del guard ERR-011.

**Medido en HEAD (2026-12-06):** el escenario **no produce el `Err`** — `open_engine`
devuelve `Ok`. `cargo test -p vantadb --features failpoints --test chaos_migration`
falla en la rama `Ok(_)` **pre-existente** (`tests/chaos_migration.rs:261-265`), no en
una aserción mía.

**Mecanismo (estático, confirmado por el reviewer y verificado en el código):**

| # | Hecho | Evidencia |
|---|---|---|
| 1 | El failpoint del escenario es `1*off->return`: gasta el «off» en la **primera** escritura al WAL | `tests/chaos_migration.rs:253` |
| 2 | Esa primera escritura es el `Begin(txn)` del batch, **no** una group-write | `src/storage/engine/insert.rs:994-995` |
| 3 | El `batch_append` del chunk 0 es la segunda llamada → `return` → Err **antes** del loop de shards | `src/wal.rs:1023` (el failpoint está en la cabecera de `batch_append`, antes de `src/wal_sharded.rs:572-577`) |
| 4 | El residuo es `[1, 0, 0, 0]` (un solo `Begin` en shard 0) | corolario de 1-3 |
| 5 | `[1, 0, 0, 0]` es un **shape aceptado** por el guard | lista `accepted` en `src/wal_sharded.rs:1036` |

Es decir: el escenario nunca escribe «entre grupos de shard». No hay forma de que
produzca counts incoherentes, porque el `batch_append` completo falla antes de que
ningún grupo aterrice. El comentario del test («lets shard 0's group land and fails
shard 1's», `:245-247`) describe algo que el código no hace.

**Corrección de una medición previa mía (se declara para que nadie la reutilice):** un
volcado del directorio del abort dio `data=0` y lo leí como «no hay ficheros WAL». Es
el **tamaño de la entrada de directorio**, no su contenido: el WAL vive en
`<db>/data/vanta.wal` (`src/storage/engine/init.rs:469,499,670`). Ese claim queda
retirado.

**Lo que NO queda probado (evidencia faltante, declarada):** el conteo de los 8 records
tras el reopen correcto, y la versión del header. No se midió: el disco del workspace
estaba a 0.53 GB (el reviewer no pudo ni enlazar el binario) y no corresponde gastar el
presupuesto de otro carril en eso. El argumento de que **no hay pérdida silenciosa** sí
se sostiene en el contrato: `migrate_records()` devolvió `Err`, así que nada fue
prometido como commiteado, y el escenario 2 del mismo test ya prueba que el re-run
completa.

**Consecuencia (regla única de H-02):** el `✅ COMPLETO` no aplica. El entregable de la
decisión B está hecho y verificado —el guard, cuando detecta, ahora dice qué hacer y
advierte que el comando es destructivo—, pero la fila que lo justifica no puede
cerrarse: `PROXIMO_STEP: re-triagear la premisa`. Dos salidas para el owner:
(a) re-apuntar el witness a un fallo **entre** grupos (p. ej. `put_batch_wal_chunk_fail`,
`src/storage/engine/insert.rs:1002-1005`, que sí apunta a chunks ≥ 2), o
(b) aceptar que el defecto de la fila vive en el lado Fjall y que el guard ERR-011 es
defensa en profundidad.

`tests/chaos_migration.rs` quedó **revertido a HEAD** (`git checkout`): no se deja una
aserción nueva dentro de una rama inalcanzable.

## Review (GATE P2-01)

- **Tier:** adversarial (`src/wal*.rs`). **Modo:** fresh (reviewer distinto).
- **Reviewer:** `vanta-review`, contexto fresco, sesión `ses_db540f091ffeQtzcGTDXtUyWwn`.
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
  (`cargo nextest run -p vantadb --lib wal_sharded::tests` → 42/42). Requiere una
  segunda pasada del reviewer o aceptación explícita del orquestador: **no se
  auto-aprueba**.

