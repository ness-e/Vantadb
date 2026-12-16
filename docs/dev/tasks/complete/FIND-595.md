---
title: "FIND-595: el AEAD del backend casi nunca se ejerce — el test existe, pero no gatea"
kind: task
status: completed
description: "`backend_corrupted_value_is_detected` existe y pasa, pero solo con `--features encryption`, que no esta en default ni la activa ninguna lane de CI: 80 tests de cifrado no gatean. La premisa sigue VIVA; el cierre es el gate, no el test."
---

# FIND-595: el AEAD del backend casi nunca se ejerce — **el test existe, pero no gatea**

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-595`, core · Media · 1d)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-595` (revisión de caos `vanta-chaos`, 2026-10-21)
- **Esfuerzo:** 🟡 1 d · **Prioridad:** 🟡 Baja
- **Tipo:** re-verificación de premisa (resultado: **test presente, verificación sin gate**)
- **Creado / cerrado:** 2026-12-05
- **Estado:** ✅ COMPLETED — el test ahora GATEA: `FIND-1015` puso `--features encryption` en la lane `test` de `ci-rust.yml:777` (con `-p vantadb`), y el test esta en el conjunto feature-gated que corre esa lane. Cierre verificado 2026-12-05.
- **PROXIMO_STEP:** hacer que `--features encryption` entre en alguna lane de CI para que los 80 tests gateen → `FIND-1015`
- **GATEA:** **no** — `--features encryption` (fuera de default, sin lane en CI ni en pre-push); selector sin la feature → 0 tests
- **Medición:** `cargo nextest run --profile audit -p vantadb --features encryption --build-jobs 4 -E 'test(backend_corrupted_value_is_detected)'` → **1/1 passed en HEAD**. Sin `--features encryption`: `cargo nextest list` con el mismo selector → **lista vacía**; `cargo nextest run` → `0 tests run` + `error: no tests to run` (exit 4). `git show HEAD:src/backends/kv_crypto.rs` contiene el test y la línea `envelope[NONCE_LEN] ^= 0x01` (`src/backends/kv_crypto.rs:794-824`).
- **Dep:** `FIND-513` (contexto: envelope de backend).

## Premisa de la fila

> El AEAD del backend casi nunca se ejerce: un byte corrupto en un segmento de valores lo absorbe Fjall, no el cifrado. Fix: (a) un test que fuerce la corrupción **dentro** del envelope (después del nonce) para que el AEAD lo vea de verdad, y (b) decidir si el backend necesita su propio checksum. Verif: un byte corrupto **dentro** del envelope del backend da `EncryptionKeyRejected` (no un valor tolerado).

## Re-verificación contra HEAD

`src/backends/kv_crypto.rs:794-824`, test `backend_corrupted_value_is_detected`:

```rust
let mut envelope = f.crypto.seal_value(Default, b"k", b"payload").unwrap();
// Flip one bit inside the ciphertext.
envelope[NONCE_LEN] ^= 0x01;          // NONCE_LEN = 12 → primer byte de ciphertext
f.raw.put(Default, b"k", &envelope).unwrap();
let err = f.backend.get(Default, b"k").unwrap_err();
assert!(matches!(err, Error::EncryptionKeyRejected { .. }));
```

- El byte está **después del nonce**, dentro del ciphertext (`envelope = [12B nonce][ct ‖ 16B tag]`, `seal_value` `:165-187`).
- El valor se escribe por el backend **crudo** (lo que queda en disco) y se lee por el **decorado** (lo que ve el motor) ⇒ el AEAD recibe exactamente el byte corrupto.
- El resultado es `EncryptionKeyRejected`, que es la verificación literal que la fila pedía.
- El mismo test cubre el envelope truncado (`EncryptionCorrupt`).

Es decir: la parte **(a)** de la fila está implementada y verde en `HEAD`. La fila seguía abierta porque el hallazgo original se midió a nivel **segmento de Fjall** (`tests/encryption_chaos.rs:953-988`, un byte en un fichero de valores), y ahí el test de caos **no distingue** tolerancia de fallo cerrado: `assert_no_record_is_corrupted` acepta `Err` y `None`, así que pasaría igual si Fjall absorbe el byte o si falla cerrado. Es decir, el caso "absorbido" a nivel segmento **no se re-midió en esta pasada**; lo que sí queda demostrado es que el envelope rechaza la corrupción cuando la ve. El límite es de la capa de almacenamiento (Fjall decide qué le entrega al decorador), no del envelope.

## ¿El test gatea? — **NO** (medido 2026-12-05)

Mismo chequeo que la refutación de `FIND-500` (y la clase de `FIND-1006`/`FIND-914`/`FIND-919`/`FIND-1004`): un test que existe pero que ningún gate ejecuta no refuta nada.

| # | Pregunta | Evidencia |
|---|---|---|
| 1 | ¿Requiere `--features encryption`? | **Sí.** `src/backends/mod.rs:6-7`: `#[cfg(feature = "encryption")] pub(crate) mod kv_crypto;` — el fichero que contiene el test no se compila sin la feature (el `mod` es el gate; el fichero no tiene `#[cfg]` internos). |
| 2 | ¿Está la feature en default? | **No.** `Cargo.toml:156`: `default = ["cli", "fjall", "memmap2", "fs2", "roaring"]`. |
| 3 | ¿Corre sin la feature? | **No: 0 tests.** `cargo nextest list --profile audit -p vantadb -E 'test(backend_corrupted_value_is_detected)'` → lista **vacía** (exit 0). `cargo nextest run` con el selector → `0 tests run: 0 passed, 3137 skipped` · `error: no tests to run` · **exit 4** (nextest 0.9.133 no deja pasar un selector vacío, pero nadie lo ejecuta). |
| 4 | ¿Cuánta cobertura vive solo tras la feature? | **80 tests** en el slice `test(vfile) or test(encrypted) or test(wal) or test(backend)`: **240** sin la feature vs **320** con ella (`320/320 passed`). |
| 5 | ¿Alguna lane de CI la activa? | **Ninguna que seleccione este test.** `rg -n 'features.*encryption' .github/workflows/` → sólo `ci-rust.yml:1581,1623` (Miri con filtro de nombre `-- miri`) y `snapshot-certification.yml:259,264,266,313,321` (selector `test(snapshot) or test(pending_restore)`). Las lanes de test principales usan `--features "cli,arrow,tls,opentelemetry"` **sin** `encryption` (`ci-rust.yml:749,793,844,1209,1755,1853`). |
| 5b | ¿Y el gate local (pre-push)? | **Tampoco.** `dev-tools/verify.ps1:380-382` usa `--no-default-features --features cli,fjall,memmap2,fs2,roaring`; `rg -n encryption dev-tools/verify.ps1 dev-tools/verify_changed.ps1 .githooks/pre-push` → 0 hits. |
| 6 | ¿`--all-features` lo corre? | **No: sólo compila.** `cargo clippy --workspace --all-targets --all-features` (`ci-rust.yml:334,786,837`) y `cargo doc --all-features` (`docs-gates.yml:858`). |
| 7 | Vector latente (no es gate hoy) | `vanta-proxy/Cargo.toml:33` fija `vantadb = { features = ["encryption"] }` incondicionalmente, pero `vanta-proxy` está fuera de `default-members` (`Cargo.toml:826-832`) y ninguna lane corre tests `--workspace`. |

**Conclusión:** el comportamiento que la fila pedía probar **está probado y pasa**, pero **no gatea**. La fila no se cierra por esta vía: lo que queda vivo es **"el test no gatea"**, no "falta el test".

## Qué NO se hizo (y por qué)

- **La mitad (b)** —"decidir si el backend necesita su propio checksum"— es una **decisión de diseño** (¿defensa en profundidad redundante con el CRC de Fjall?), no una corrección: añadir un checksum al envelope duplica lo que ya hace el AEAD y no cambia el caso del byte absorbido (si Fjall no se lo entrega al decorador, ningún checksum dentro del envelope se ejecuta). Queda como deuda con su Gate D propio.
- No se añadió un segundo test equivalente: duplicaría `backend_corrupted_value_is_detected` (DAMP en tests, pero no dos copias del mismo caso).

## Contrato de verificación

```
# 1) el test prueba lo que la fila pedía (requiere la feature)
cargo nextest run --profile audit -p vantadb --features encryption --build-jobs 4 \
  -E 'test(backend_corrupted_value_is_detected)'                # 1/1 (en HEAD, sin cambio)

# 2) y NO corre sin ella: 0 tests (la mitad que faltaba)
cargo nextest list --profile audit -p vantadb \
  -E 'test(backend_corrupted_value_is_detected)'                # lista vacía (exit 0)
cargo nextest run  --profile audit -p vantadb \
  -E 'test(backend_corrupted_value_is_detected)'                # 0 tests run · exit 4

# 3) cobertura que sólo existe tras la feature
cargo nextest list --profile audit -p vantadb \
  -E 'test(vfile) or test(encrypted) or test(wal) or test(backend)'          # 240
cargo nextest list --profile audit -p vantadb --features encryption \
  -E 'test(vfile) or test(encrypted) or test(wal) or test(backend)'          # 320

# 4) el gate que FALTA (delegado a vanta-lead): una lane `-p vantadb --lib
#    --features encryption` que seleccione estos módulos, o un selector explícito
#    como el de FIND-919 en snapshot-certification.yml.
```

## Gate D — evaluado, no disparado

Sin código nuevo; la mitad (b) sería Gate D y **no** se ejecuta aquí.

## Deuda declarada

- **`FIND-1015` (parte viva de la fila, la abre el orquestador):** hacer que `--features encryption` entre en alguna lane de CI para que los **80 tests** cifrados gateen (`vfile_crypto`, `vfile` cifrado, `kv_crypto`, `wal::encryption_tests`). Territorio de `vanta-lead` (`.github/workflows/**` fuera de la zona de G2).
- **Decisión (b) sin sitio durable:** "¿checksum propio del envelope, o se acepta que la garantía 'el valor corrupto falla cerrado' descanse en el CRC/formato de Fjall?" necesita quedar escrita en `ADR-0057` (**D9**, o una **enmienda §12** según la convención del propio ADR — ya llega a D8 y usa enmienda para cambios post-publicación — o un ADR propio) con la decisión y su razón; hoy solo vive en este task file. El ID de la fila lo asigna el orquestador (no se inventa acá).
- **Cierre pendiente:** **no** retirar `docs/dev/Backlog.md:515` hasta que `FIND-1015` cierre; `Backlog.md` está congelado para este grupo (un solo escritor: el orquestador).
- **El caso del byte absorbido a nivel segmento no se re-midió** en esta pasada: el test de caos no distingue tolerancia de fallo cerrado (ver §Re-verificación). Queda como límite declarado, no como verificación.

## Review

### P2-01 (contexto fresco, `vanta-review`) — ✅ APPROVE (ronda 2, 2026-12-05)

- **Revisor:** `vanta-review` (sesión distinta a la implementación).
- **Enfoque:** deltas M1 (§Deuda: D nuevo en ADR-0057 + cierre pendiente), L2 (prosa del caos), L3 (título/description "mitad ejecutable").
- **Cómo se probó:** inspección de fuente en `HEAD`: test y flip en `src/backends/kv_crypto.rs:794,801` (dentro de `:794-824`), envelope `[nonce][ct‖tag]` en `:165-187`, mapeo a `EncryptionKeyRejected` en `:218-222`; troncado → `EncryptionCorrupt` (`:812-823`); `tests/encryption_chaos.rs:953-988` pertenece a `a_single_corrupted_byte_never_yields_a_valid_plaintext_record` (inicio `:799`) y `assert_no_record_is_corrupted` (`:270-299`) acepta `Ok(None)` y `Err` ⇒ **no distingue** fallo cerrado de tolerancia, como ahora declara la prosa. **`cargo` no se re-ejecutó** (lock del artefacto del build del autor).
- **Veredicto:** ✅ APPROVE. La prosa corregida coincide con el código; no se presenta la medición como verificada por el revisor.
- **Optional:** ADR-0057 ya tiene D1–D8 y usa una enmienda (§11) para cambios post-publicación; "D nuevo" sería D9. Para consistencia, conviene decir "D9 **o** §12 Amendment (o ADR propio)". La decisión en sí (checksum propio vs. confiar en el CRC de Fjall) sigue siendo deuda válida.

### Nota post-review (2026-12-05, gate-check de la wave)

La ronda 2 aprobó la **lectura del código** (el fix está y el test prueba lo que dice). Queda **superseded como cierre**: el chequeo posterior de gating (§¿El test gatea?) midió que el test corre **0 veces** sin `--features encryption` y que **ninguna lane de CI** activa la feature. El veredicto de código sigue en pie; el cierre `COMPLETED` **no**.

### P2-01 (ronda 3, gate-check) — APPROVE del claim `GATEA: no` (2026-12-05)

- **Revisor:** `vanta-review` (contexto fresco, agente distinto). Re-corrió la premisa: `cargo nextest list --profile audit -p vantadb -E 'test(vfile_v3_node_blob_cannot_be_moved_to_another_segment) or test(backend_corrupted_value_is_detected)'` → **lista vacía, exit 0**; control anti-confundido `-E 'test(vfile)'` → 43 listados (35 de `storage::vfile::tests`, 0 de `vfile_crypto`): el selector funciona y el módulo cifrado aporta cero.
- **Verificado para esta fila:** `src/backends/mod.rs:6-7` es el gate del `mod` y el fichero `kv_crypto.rs` **no** tiene `#[cfg]` internos → sin la feature el test ni se compila. La cita de la tabla #1 es correcta.
- **Añadió al inventario:** el Miri de `ci-rust.yml:1618-1619` es además `continue-on-error: true`; `--all-features` sólo compila (`ci-rust.yml:334,786,837`, `docs-gates.yml:858`); vector latente `vanta-proxy/Cargo.toml:33` (feature forzada, fuera de `default-members`, ninguna lane corre `--workspace`).
- **Sugerencia registrada, no ejecutada:** `docs-gates.yml:486-487` corre `check-encryption-claim.mjs`; es el sitio natural para que `GATEA: no` deje de ser prosa y pase a check (fuera de la zona de G2).
