---
title: "FIND-1106 — atribución de fsync por epoch y Gate D de cifrado (#3/#6)"
kind: research
status: active
description: "Mide el coste del fsync por epoch del key registry con un probe del bench (persist por epoch ~3,9 ms mediana en Windows; ensure_dek no-op ~0,0001 ms) y documenta la propuesta de Gate D para #3 (Error::EncryptionUnsupported, nunca construida en producción) y #6 (EncryptionStream, deprecado y consumido solo por un test)."
tags: [research, encryption, fsync, gate-d, find-1106]
---

# FIND-1106 — atribución de fsync por epoch y Gate D de cifrado (#3/#6)

**Índice:** §0 premisa · §1 la medición del fsync por epoch · §2 #3
`Error::EncryptionUnsupported` · §3 #6 `EncryptionStream` · §4 la ceguera de
los gates de API a la superficie `encryption` · §5 §22 es de 2026-11-28 ·
§6 lo que NO se hizo · §7 verificación · §8 referencias

## §0. Premisa (medida)

| Afirmación | Medición |
|---|---|
| #3 se construye SOLO en tests | `rg -n 'EncryptionUnsupported' src/` → 4 líneas: `src/error.rs:427` (decl) y `:486` (mapeo de código), `src/crypto.rs:2275` y `:2304` (dentro de `mod tests`, `src/crypto.rs:1581`) |
| #6 no está en el golden de API | `rg -n 'EncryptionStream' src/ tests/api/public-api.txt` → 20 líneas en `src/`, 0 en `tests/api/public-api.txt` |
| #8 el cold start ya se mide, los fsync de creación no | `benches/encrypted_p99.rs` fase `cold` (reopen) · probe nuevo §1 |

Las líneas del plan envejecieron: el plan cita `init.rs:1299-1306` (hoy el loop
`ensure_dek` está en `src/storage/engine/init.rs:1324-1331`), `crypto.rs:2073,2102`
(hoy `:2275,2304`) y `crypto.rs:1115-1119` (hoy `EncryptionStream` en `:1321`,
atributo `:1317-1320`).

## §1. La medición: fsync por epoch

### Cómo se mide

Probe en `benches/encrypted_p99.rs` (`FSYNC_PROBE` / `OPEN_PROBE`, bajo
`#[cfg(feature = "encryption")]`, sin API nueva: usa `vantadb::crypto::{KeyRegistry, Artifact}`,
re-exportados en `src/crypto.rs:89`). La unidad es **un persist del registry**:

- `KeyRegistry::persist` escribe el registry atómico: tmp + `write_all` + `sync_all`
  (`src/crypto/registry.rs:899`) + `rename` (`:909`) + fsync del directorio padre
  (`:860-864`, `sync_parent_dir`).
- `ensure_dek` persiste **solo si creó** la entrada (`registry.rs:601-629`, persist
  en `:623-625`).
- `begin_epoch` persiste **siempre** (`registry.rs:641-676`, persist en `:672`):
  el epoch debe ser durable ANTES de cifrar (ADR-0057 D3).

Cada pata tiene un **self-check sobre el fichero en disco**: tras `begin_epoch` el
contenido del registry cambia (el epoch es aleatorio); tras `ensure_dek` de una
entrada existente el contenido es byte-idéntico (no hubo write). Una corrida que
deje de persistir falla en vez de publicar un número rápido.

### Números medidos

2026-12-19, Windows, caja compartida con otros carriles (sin control de carga),
una corrida, `ENCRYPTED_P99_SCALE=1000`, `ENCRYPTED_P99_RUNS=1`:

| Métrica | Valor |
|---|---|
| `begin_epoch` (1 persist) mediana / p95 | **3,9307 ms** / 5,5152 ms (n=50) |
| `ensure_dek` de entrada existente (0 persists) mediana | **0,0001 ms** (n=50) |
| `open_or_create` de registry nuevo (1 persist) | 2,6303 ms |
| Engine open **creación** (DB vacía) mediana | **409,5895 ms** |
| Engine open **reopen** (DB vacía) mediana | **61,6270 ms** |
| Delta creación − reopen | **347,9625 ms** |
| `dir_sync` | `noop` — en Windows `sync_parent_dir` es no-op (`src/utils/fs.rs:115-119`); en Unix el persist paga además el fsync del directorio |

### Atribución

- **El coste es el write durable, no el bookkeeping:** no-op (`0,0001 ms`) vs persist
  (`3,9307 ms`) ⇒ ~4 órdenes de magnitud. La entrada en memoria no cuesta; el fsync sí.
- **Persists por open (analítico, por call sites):** cada open escribible paga 4
  `begin_epoch` (Wal `src/wal.rs:540`, VantaFile `src/storage/vfile_crypto.rs:107`,
  BackendKv `src/backends/kv_crypto.rs:101`, HnswImage `src/index/serialize/crypto.rs:145`).
  La **creación** paga 5 más: 1 `open_or_create` fresh (`registry.rs:466-468`) + 4
  `ensure_dek` (`src/storage/engine/init.rs:1324-1331`).
- **Cuentas:** 5 × 3,93 ms ≈ **19,7 ms** ≈ **5,6 %** del delta de creación medido
  (347,96 ms); los 9 persists de creación ≈ 35,4 ms ≈ 8,6 % del open de creación.
  El reopen de una DB vacía ya paga sus 4 epochs (≈15,7 ms ≈ 25 % de sus 61,6 ms).
- **Conclusión:** el fsync por epoch es **medible y real** (~3,9 ms por epoch en esta
  caja), pero **no domina** el coste de creación: la mayor parte del delta es
  creación de backend/vstore/WAL/imagen, no registry. Cualquier propuesta futura de
  batchear persists debe medir contra este baseline, no asumir que el fsync es el
  cuello.

### Límites declarados

1. El conteo de persists es **analítico** (call sites citados), no contado en runtime:
   no hay contador en el registry y no se añadió uno (sin API nueva). La cota se
   sostiene: el reopen vacío (61,6 ms) acota los epochs por open a ≤ ~15.
2. No se aísla el syscall `fsync` puro: el "persist" incluye encode, lock, write y
   rename (`note=epoch_persist_includes_write_rename`).
3. Una corrida, caja compartida: los valores absolutos son de esta máquina y este
   día; la comparación relativa es la que informa. La proporción reopen/epoch es la
   más sensible a la contención de disco: una re-corrida en la misma caja más cargada
   (review P2-01) dio epoch ≈15 ms, reopen ≈86 ms y delta ≈940 ms (epoch ×3,8,
   reopen ×1,4) — la proporción sube, la conclusión se mantiene (5 epochs ≈8 % del delta).
4. El coste por persist se midió en un registry de 1 entrada; el del engine tiene 4-5
   (fichero de ~1 KiB, efecto declarado como despreciable, no medido).

## §2. #3 `Error::EncryptionUnsupported`

### Qué hay (evidencia)

| Pieza | Estado | Evidencia |
|---|---|---|
| Variante | `{ artifact, found_version }`, feature-gated `encryption` | `src/error.rs:425-432` |
| Código de wire | `VANTADB_VALIDATION_ERROR` | `src/error.rs:483-486` |
| Constructor en producción | **ninguno** | `rg -n 'EncryptionUnsupported' src/` → solo tests |
| Constructor en tests | 2 | `src/crypto.rs:2275,2304` (`mod tests` `:1581`) |
| Superficie pública | invisible al golden (default features) | `rg -n 'EncryptionUnsupported' tests/api/public-api.txt` → 0 |
| Doc | `Error::EncryptionUnsupported(String)` — "encrypted database opened by a build compiled without `--features encryption`" | `docs/api/EMBEDDED_SDK.md:1086` |

### Qué pasa hoy en cada caso de versión (evidencia)

| Caso | Error real hoy | Evidencia |
|---|---|---|
| WAL con versión > máxima legible | `IncompatibleFormat` (con `found_version`) → `VANTADB_CORRUPT` | `src/binary_header.rs:133-144` vía `src/wal.rs:359` |
| WAL cifrado abierto sin la feature `encryption` | `wal_error` (Io) con mensaje explícito | `src/wal.rs:345-352` |
| VantaFile cifrado sin feature | `IncompatibleFormat` con hint | `src/storage/vfile.rs:1079-1093` |
| VantaFile cifrado sin clave | `EncryptionKeyRequired` (con feature) | `src/storage/vfile.rs:1094-1110` |
| Registry con formato > actual | `RegistryInvalid("unsupported registry format …")` | `src/crypto/registry.rs:1093-1097` |

### La doc es imposible de cumplir

`EncryptionUnsupported` está feature-gated: un build **sin** `--features encryption`
no tiene la variante compilada, así que no puede devolverla. La semántica que
publica `EMBEDDED_SDK.md:1086` ("opened by a build compiled without the feature")
la cumple hoy `IncompatibleFormat`/`wal_error`. La variante, si vive, solo puede
significar lo que dicen sus campos: **versión de formato más nueva que este build**.

### Opciones (Gate D)

| Opción | Qué implica | Tradeoff |
|---|---|---|
| **A. Cablearla** en `validate_compat` (artefacto cifrado con `format_version > max`) y en `registry::decode` | El caso "upgrade pendiente" deja de reportarse como corrupción (`VANTADB_CORRUPT`) y pasa a `VANTADB_VALIDATION_ERROR` con `found_version`; tests con header sintético; doc a corregir; ADR de contrato de error | Alinea con el principio ya escrito "an encrypted database must never be reported as corrupt" (ADR-0057 D7); más superficie a tocar (`wal`, `vfile`, `index/serialize`, `registry`) y el mismo fichero cambia de variante según features |
| **B. Retirarla** | Borra variante + brazo de código + tests; corrige la doc; el caso sigue como `IncompatibleFormat` | Mínimo código y cero contrato muerto; el error de upgrade queda como "corrupt" (menos accionable) |
| **C. Dejarla y documentar reachability** | Solo corrige `EMBEDDED_SDK.md` | Lo más barato; deja API pública muerta (peor de los dos mundos) |

**Recomendación:** **A** si el owner quiere la distinción de upgrade (es la única variante que
lleva `found_version` a la capa de error y D7 ya declara el principio); **B** si prefiere
menos superficie. **C no** debería aprobarse: mantener código muerto no es neutral.

**Preguntas para Gate D:** ¿el caso "versión más nueva" debe distinguirse de "corrupto" en el
contrato de error público? Si sí → A (y ADR). Si no → B (y la doc se corrige igual).

## §3. #6 `EncryptionStream`

### Qué hay (evidencia)

| Pieza | Estado | Evidencia |
|---|---|---|
| Tipo | `#[deprecated(since = "0.9.1")]` `pub struct EncryptionStream<S>` | `src/crypto.rs:1317-1326` |
| Razón de la deprecación | el framing no expresa AAD/slot/epoch (ADR-0057 C-6) | `src/crypto.rs:1308-1316` |
| `since = 0.9.1` | **v0.9.1 nunca se publicó** (solo existe `v0.9.0`) | `docs/api/DEPRECATIONS.md:49-52` |
| Consumidor de producción | **ninguno**: `storage::vfile::encryption_stream` es `pub(crate)` y solo lo llama un test | `src/storage/vfile.rs:17,1582`; test `:2693-2739` (`encryption_stream` en `:2712,2735`) |
| Allow de la deprecación | `#[allow(deprecated)]` sobre `pub mod storage` | `src/lib.rs:176-181` |
| Superficie pública | invisible al golden (default features) | `rg -n 'EncryptionStream' tests/api/public-api.txt` → 0 |
| Registro de deprecación | removal target "the VantaFile wave (unscheduled)" | `docs/api/DEPRECATIONS.md:45-67` (cita `src/crypto.rs:1101`: línea envejecida) |

### Opciones (Gate D)

| Opción | Qué implica | Tradeoff |
|---|---|---|
| **A. Retirarla en el próximo MINOR** (`feat!:`) | Borrar el tipo + impls + tests de `crypto.rs`, el método `encryption_stream` de `vfile` (y el test que lo usa o migrarlo al envelope), el `allow(deprecated)` de `lib.rs`, y actualizar `DEPRECATIONS.md` | Cierra una API que no expresa AAD (invita a mal uso); el ÚNICO consumidor es un test ⇒ el "VantaFile wave" no es requisito real; rompe a un usuario externo de la feature (deprecado desde 0.9.x, ADR-0067 permite el minor) |
| **B. Conservarla** hasta la wave VantaFile | Nada | Mantiene framing inseguro público y un `allow(deprecated)` global |

**Recomendación:** **A**. La premisa "hay que esperar la wave VantaFile" no se sostiene:
el consumidor es un test. Retirar en el próximo MINOR con `feat!:`, re-bless del golden
(no cambia con default features) y `DEPRECATIONS.md` actualizado.

## §4. Los gates de API son ciegos a la superficie `encryption`

El golden público se genera con **default features** (`tests/api/public_api.rs:36-38`:
"features: default"), y `encryption` no está en default. Medido: 0 líneas de
`EncryptionStream`, `with_cipher`, `encryption_stream` o `EncryptionUnsupported` en
`tests/api/public-api.txt`. Consecuencia: #3/#6 pueden añadirse, retirarse o
documentarse mal sin que ningún gate lo note (la doc de `EMBEDDED_SDK.md:1086` ya
está desalineada y nada lo detectó).

**Propuesta (para el mismo Gate D):** al ejecutar A/B en #3/#6, añadir una corrida del
snapshot con `--features encryption` (job o golden adicional `public-api-encryption.txt`).
Sin eso, el "sin señal" del Risk Register se repite.

## §5. §22 es de 2026-11-28

Los números de coste de cifrado que cita la fila vienen de §22.5
(`docs/user/operations/BENCHMARKS.md:3031`, 2026-11-28), anteriores a los fixes de
cifrado posteriores (FIND-593 epoch-before-encrypt, FIND-598 espejo/decrypt cache
§22.8 del 2026-11-30) y medidos en una caja con carga ajena (declarado en §22.5).
Esta tarea **no** re-mide §22: eso es FIND-670. Los números del §1 son del probe nuevo
de esta corrida y no se comparan con §22.

## §6. Lo que NO se hizo

- #3/#6 **no se implementaron**: son Gate D (contrato de error público y retiro de API).
  Este documento es la propuesta; la decisión es del owner.
- No se tocó `src/crypto.rs` (solo lectura).
- No se re-midió §22 (FIND-670).

## §7. Verificación

```
cargo check -p vantadb --benches                       # sin encryption: el probe es no-op
cargo check -p vantadb --benches --features encryption # con el probe
cargo bench -p vantadb --bench encrypted_p99 -j 2 --features encryption  # FSYNC_PROBE/OPEN_PROBE
cargo nextest run --profile audit -p vantadb --lib --features encryption,failpoints -E 'test(crypto) or test(registry)'
node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs
```

## §8. Referencias

- [ADR-0057: encryption at rest](../architecture/adr/ADR-0057-encryption-at-rest.md) (D3 epoch, D6 error surface, D7 activación, C-6 deprecación)
- [ADR-0067: pre-1.0 minor carries breaking](../architecture/adr/ADR-0067-pre-1.0-minor-carries-breaking.md)
- [BENCHMARKS.md §22](../../user/operations/BENCHMARKS.md) (§22.5 2026-11-28, §22.8 2026-11-30)
- [DEPRECATIONS.md](../../api/DEPRECATIONS.md) (#6)
- [EMBEDDED_SDK.md](../../api/EMBEDDED_SDK.md) (tabla de errores, `:1086`)
- Código: `src/crypto/registry.rs` (persist `:837-917`), `src/storage/engine/init.rs:1324-1331`, `benches/encrypted_p99.rs` (probe)
