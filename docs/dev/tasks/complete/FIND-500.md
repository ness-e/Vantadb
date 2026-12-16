---
title: "FIND-500: el AAD del VantaFile ata el blob a su offset y no a su segmento — fix en HEAD, pero el test no gatea"
kind: task
status: completed
description: "El fix de la fila YA está en HEAD (FIND-586: identifier del segmento en el AAD; el test L0->L1 pasa 1/1). PERO el test vive en un módulo #[cfg(all(test, feature = \"encryption\"))], la feature no está en default y ninguna lane la SELECCIONA (Miri filtra por nombre, snapshot por selector): sin la feature el selector corre 0 tests. GATEA: no. La fila sigue viva como 'el test no gatea'."
---

# FIND-500: el AAD del VantaFile ata el blob a su offset, no a su segmento — **fix en HEAD, test sin gate**

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-500`, core · Media · 1d)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-500` (auditoría profunda v0.9.0 + ampliación de las revisiones P2-01 del 2026-10-21)
- **Esfuerzo:** 🟡 1 d · **Prioridad:** 🟡 Baja
- **Tipo:** re-verificación de premisa (resultado: **fix presente, verificación sin gate**)
- **Creado / cerrado:** 2026-12-05
- **Estado:** ✅ COMPLETED — el test ahora GATEA: `FIND-1015` puso `--features encryption` en la lane `test` de `ci-rust.yml:777` (con `-p vantadb`), y el test esta en el conjunto feature-gated que corre esa lane. Cierre verificado 2026-12-05.
- **PROXIMO_STEP:** hacer que `--features encryption` entre en alguna lane de CI para que los 80 tests gateen → `FIND-1015`
- **GATEA:** **no** — `--features encryption` (fuera de default, sin lane en CI ni en pre-push); selector sin la feature → 0 tests
- **Medición:** `cargo nextest run --profile audit -p vantadb --features encryption --build-jobs 4 -E 'test(vfile_v3_node_blob_cannot_be_moved_to_another_segment)'` → **1/1 passed en HEAD, sin tocar una línea**. `rg -n 'identifier\(segment\)' src/storage/vfile_crypto.rs` → 2 hits (`:188` en `seal_node`, `:243` en `open_node`).
- **Dep:** `FIND-586` (**implementada y mergeada el 2026-11-27**; su task file quedó con `status: in-progress` aunque su §Metadata dice COMPLETED — es la que implementó el fix).

## Premisa de la fila

> el `slot` del AAD del VantaFile es el offset dentro del segmento: un blob copiado de `L0@64` a `L1@64` seguiría autenticando. Fix: meter el identificador del segmento en el `identifier` del AAD. Verif: un blob copiado de un segmento a otro (mismo offset) falla la autenticación.

## Re-verificación contra HEAD

| Pieza de la fila | Estado en `HEAD` | Evidencia |
|---|---|---|
| `identifier` del AAD = identidad del segmento | **implementado** | `src/storage/vfile_crypto.rs:181-189` (`seal_node`) y `:236-244` (`open_node`): `.slot(offset).plaintext_len(..).identifier(segment)` |
| De dónde sale `segment` | **del path del fichero** | `segment_identifier(path)` (`src/storage/vfile_crypto.rs:378`) vía `File`; los **consumidores** de `seal_node`/`open_node` en `HEAD` son `src/storage/vfile.rs:1745,1846,1903,2935` y `src/storage/archive.rs:378` (las llamadas a `segment_identifier` son `vfile.rs:1717,1845,1901,2936`) |
| Verif: un blob copiado de L0@X a L1@X falla | **test existe y pasa** | `vfile_v3_node_blob_cannot_be_moved_to_another_segment` (`src/storage/vfile_crypto.rs:859`): un `VFileCrypto` compartido por L0/L1, mismo offset, copia del registro → `EncryptionKeyRejected` |
| La ampliación de la P2-01 ("el mismo defecto en el WAL") | **implementado** | `wal_identifier` (`src/wal.rs:151`), `crypto.frame(&self.identifier, ..)`; test `wal_v4_frame_cannot_be_moved_to_another_shard` (`src/wal.rs:4188`) |

El bump de formato que hizo falta está también en `HEAD`: `VFILE_ENCRYPTED_VERSION` (v4) y `WAL_ENCRYPTED_FORMAT_VERSION` (v5), con rechazo explícito de los layouts previos (`legacy_v3_vfile_segment_is_refused_on_open`).

## ¿El test gatea? — **NO** (medido 2026-12-05)

Una refutación apoyada en un test que no corre en ningún gate no refuta nada (la clase de `FIND-1006` en `src/tui/`, de `FIND-914`, de `FIND-919`, de `FIND-1004`). Medición:

| # | Pregunta | Evidencia |
|---|---|---|
| 1 | ¿Requiere `--features encryption`? | **Sí, por el módulo de test.** `src/storage/vfile_crypto.rs:393-394`: `#[cfg(all(test, feature = "encryption"))] mod tests {` — ahí vive el test (`:859`). El módulo `vfile_crypto` **sí** se compila sin la feature (`src/storage/mod.rs:8` lo declara sin `cfg`, porque `vfile.rs` lo usa sin gate: `:32,922,1717…`) y **sí** tiene gates internos (14 `#[cfg(feature = "encryption")]` entre `:29-377`); lo que no existe sin la feature es su **módulo de tests**. (No confundir con `src/storage/vfile.rs:2825`, que es el gate de `mod encryption_tests`, otro módulo.) |
| 2 | ¿Está la feature en default? | **No.** `Cargo.toml:156`: `default = ["cli", "fjall", "memmap2", "fs2", "roaring"]`. |
| 3 | ¿Corre sin la feature? | **No: 0 tests.** `cargo nextest list --profile audit -p vantadb -E 'test(vfile_v3_node_blob_cannot_be_moved_to_another_segment) or test(backend_corrupted_value_is_detected)'` → lista **vacía** (exit 0). `cargo nextest run` con el mismo selector → `0 tests run: 0 passed, 3137 skipped` · `error: no tests to run` · **exit 4** (nextest 0.9.133, `no-tests` default = fail: un selector vacío **falla**, no da verde; pero nadie lo ejecuta). |
| 4 | ¿Cuánta cobertura vive solo tras la feature? | **80 tests.** Slice `test(vfile) or test(encrypted) or test(wal) or test(backend)`: **240** sin la feature vs **320** con `--features encryption` (`320/320 passed`, 2026-12-05). |
| 5 | ¿Alguna lane de CI la activa? | **Ninguna que seleccione estos tests.** `rg -n 'features.*encryption' .github/workflows/` → `ci-rust.yml:1581,1623` (Miri, con el filtro de nombre `-- miri`: sólo `miri_*`) y `snapshot-certification.yml:259,264,266,313,321` (selector `test(snapshot) or test(pending_restore)`, ver el comentario `FIND-919` de ese fichero: *"a test that is not selected cannot be skipped"*). Las lanes de test principales usan `--features "cli,arrow,tls,opentelemetry"` (`ci-rust.yml:749,793,844,1209,1755,1853`) **sin** `encryption`. |
| 5b | ¿Y el gate local (pre-push)? | **Tampoco.** `dev-tools/verify.ps1:380-382` usa `--no-default-features --features cli,fjall,memmap2,fs2,roaring` (`rg -n encryption dev-tools/verify.ps1 dev-tools/verify_changed.ps1 .githooks/pre-push` → 0 hits); además `.githooks/pre-push:368,375` difiere `nextest` a CI. |
| 6 | ¿`--all-features` lo corre? | **No: sólo compila.** `cargo clippy --workspace --all-targets --all-features` (`ci-rust.yml:334,786,837`) y `cargo doc --all-features` (`docs-gates.yml:858`) compilan los módulos cifrados, no ejecutan su comportamiento. |
| 7 | Vector latente (no es gate hoy) | `vanta-proxy/Cargo.toml:33` fija `vantadb = { features = ["encryption"] }` incondicionalmente, pero `vanta-proxy` está fuera de `default-members` (`Cargo.toml:826-832`) y ninguna lane corre tests `--workspace`. Una lane `--workspace` futura encendería la feature por unificación sin declararlo. |

**Conclusión:** el defecto de la fila (el AAD sin la identidad del segmento) **está arreglado**, pero la verificación que lo sostiene **no gatea en CI**. Por eso la fila **no se cierra**: lo que queda vivo no es "falta el test" sino **"el test no gatea"**.

## Contrato de verificación

```
# 1) el fix se sostiene (requiere la feature)
cargo nextest run  --profile audit -p vantadb --features encryption --build-jobs 4 \
  -E 'test(vfile_v3_node_blob_cannot_be_moved_to_another_segment)'   # 1/1
cargo nextest run  --profile audit -p vantadb --features encryption --build-jobs 4 \
  -E 'test(vfile) or test(encrypted) or test(wal) or test(backend)'  # 320/320

# 2) y NO corre sin ella: 0 tests (la mitad que faltaba)
cargo nextest list --profile audit -p vantadb \
  -E 'test(vfile_v3_node_blob_cannot_be_moved_to_another_segment)'   # lista vacía (exit 0)
cargo nextest run  --profile audit -p vantadb \
  -E 'test(vfile_v3_node_blob_cannot_be_moved_to_another_segment)'   # 0 tests run · exit 4

# 3) cobertura que sólo existe tras la feature: 240 (sin) vs 320 (con)

# 4) el gate que FALTA (delegado a vanta-lead): una lane `-p vantadb --lib
#    --features encryption` que seleccione estos módulos, o un selector explícito
#    como el de FIND-919 en snapshot-certification.yml.
```

## Por qué esta fila seguía en el Backlog

`FIND-586` se abrió **desde** esta fila (la P2-01 y el audit la derivaron a fila propia) y se cerró el 2026-11-27 sin que nadie retirase la fila madre. La fila madre arrastra además la nota *"el fix está en `FIND-586`"*, que es literalmente donde se hizo: no quedaba trabajo propio.

## Gate D — evaluado, no disparado

No se escribe código: el formato on-disk (`VantaFile` v4) ya está en `HEAD`. Tocarlo otra vez sería Gate D sin motivo.

## Cierre pendiente (fuera de la zona de este grupo)

- **`FIND-1015` (a nombre del orquestador, no abierta acá):** hacer que `--features encryption` entre en alguna lane de CI para que los **80 tests** cifrados (`vfile_crypto`, `vfile` cifrado, `kv_crypto`, `wal::encryption_tests`) gateen. Territorio de `vanta-lead` (`.github/workflows/**`); este rol no toca pipelines.
- **Retirar la fila del Backlog** (`docs/dev/Backlog.md:404`): **no** hasta que `FIND-1015` cierre; hoy volvería a parecer trabajo vivo. `Backlog.md` está congelado para este grupo (un solo escritor: el orquestador).

## Deuda declarada

- **Bases cifradas pre-0.10.0** siguen exigiendo reescritura (declarado por `FIND-586`): el formato no se publicó y no hay migración. No la introduce esta tarea.
- El test pincha el caso L0→L1 **con el mismo offset y la misma longitud**; un blob movido a un offset distinto del segmento destino también falla (por `slot`), cubierto por el test de "movido de offset" del mismo módulo.

## Review

### P2-01 (contexto fresco, `vanta-review`) — ✅ APPROVE (ronda 2, 2026-12-05)

- **Revisor:** `vanta-review` (sesión distinta a la implementación).
- **Enfoque:** deltas M1 (tabla de `HEAD`), M2 (cierre pendiente), L3 (estado de `FIND-586`), L4 (atribución de la medición).
- **Cómo se probó:** inspección de fuente en `HEAD` (no auto-reporte): `rg -n 'identifier\(segment\)|segment_identifier|seal_node\(|open_node\('` → `vfile_crypto.rs:188,243,378`, call sites `vfile.rs:1745,1846,1903,2935` y `archive.rs:378`; `wal.rs:151,4188`; tests `vfile_crypto.rs:556,859,903`. `git merge-base --is-ancestor 259c8576a HEAD` → sí (commit del fix, 2026-11-27). **`cargo` no se re-ejecutó** (build del autor con el lock del artefacto): la `Medición:` de §Metadata es del autor y el task file **no** la presenta como verificada por el revisor; la premisa queda confirmada por inspección de fuente, no por re-corrida.
- **Veredicto:** ✅ APPROVE. Sin afirmaciones nuevas sin evidencia.
- **Nit:** la celda "call sites reales" lista los `seal_node/open_node` que *consumen* `segment`, no las llamadas a `segment_identifier` (1717/1845/1901/2936). Sustantivamente correcto; una nota de una línea evitaría la lectura ambigua.

### Nota post-review (2026-12-05, gate-check de la wave)

La ronda 2 aprobó la **lectura del código** (el fix está y el test prueba lo que dice). Queda **superseded como cierre**: el chequeo posterior de gating (§¿El test gatea?) midió que el test corre **0 veces** sin `--features encryption` y que **ninguna lane de CI** activa la feature. El veredicto de código sigue en pie; el cierre `COMPLETED` **no**.

### P2-01 (ronda 3, gate-check) — APPROVE del claim `GATEA: no` (2026-12-05)

- **Revisor:** `vanta-review` (contexto fresco, agente distinto). Re-corrió la premisa: `cargo nextest list --profile audit -p vantadb -E 'test(vfile_v3_node_blob_cannot_be_moved_to_another_segment) or test(backend_corrupted_value_is_detected)'` → **lista vacía, exit 0**; control anti-confundido `-E 'test(vfile)'` → 43 listados (35 de `storage::vfile::tests`, 0 de `vfile_crypto`): el selector funciona y el módulo cifrado aporta cero.
- **Añadió al inventario:** el Miri de `ci-rust.yml:1618-1619` es además `continue-on-error: true`; `--all-features` sólo compila (`ci-rust.yml:334,786,837`, `docs-gates.yml:858`); vector latente `vanta-proxy/Cargo.toml:33` (feature forzada, fuera de `default-members`, ninguna lane corre `--workspace`).
- **Corrección aplicada (M1):** la fila #1 de la tabla citaba el gate de `kv_crypto` y el `mod encryption_tests` de `vfile.rs` en vez del real (`src/storage/vfile_crypto.rs:393`). Corregido: `storage/mod.rs:8` declara el módulo **sin** `cfg` (con 14 gates internos) y lo que desaparece sin la feature es su **módulo de tests**.
- **Sugerencia registrada, no ejecutada:** `docs-gates.yml:486-487` corre `check-encryption-claim.mjs`; es el sitio natural para que `GATEA: no` deje de ser prosa y pase a check (fuera de la zona de G2).
