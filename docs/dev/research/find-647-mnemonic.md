---
title: "FIND-647 — mnemonic BIP-39 como material de clave (propuesta para Gate D)"
kind: research
status: active
description: "Registro de FIND-647: aceptar un mnemonic BIP-39 además de hex decodificándolo a entropía (nunca seed ni passphrase), con vectores oficiales Trezor, normalización NFKD, rechazo explícito de passphrase y evidencia de la dependencia bip39. Gate D aprobado por el owner el 2026-12-18 (CC0-1.0 permitida en deny.toml)."
tags: [research, crypto, bip39, master-key, gate-d]
---

# FIND-647 — mnemonic BIP-39 como material de clave (propuesta para Gate D)

**Rol:** propuesta técnica + registro de la implementación. **Decide:** Gate D (owner).
**Estado 2026-12-18:** Gate D **aprobado** por el owner («Aprobar bip39»): `bip39` 3.0.0
(features `zeroize` + default) como dep opcional bajo `encryption`, y `CC0-1.0` en
`deny.toml`. Implementado: `decode_key_material` acepta hex o mnemonic de 24 palabras
(decodificado a **entropía**), rechaza passphrase y word counts ≠ 24, con los vectores
oficiales Trezor en tests. La passphrase BIP-39 sigue sin soportarse por diseño.
**Fila viva:** `FIND-647` en el plan [2026-12-17-backlog-codigo-workspace-6](../plans/archive/2026-12-17-backlog-codigo-workspace-6.md) (Task 30, wave 8).
**Task file:** [FIND-647](../tasks/complete/FIND-647.md).
**Contrato de vínculo:** [KEY_RUNBOOK](../../user/operations/security/KEY_RUNBOOK.md) (líneas 60-75: fuentes y reglas de higiene) y
[CONFIGURATION](../../user/operations/CONFIGURATION.md) (líneas 83-85: `encryption_key`/`_file`/`_cmd`, hoy "hex 32-byte" — su actualización a "hex o mnemonic" queda fuera de la zona de esta tarea).

## Índice

- [§1 Estado medido](#1-estado-medido)
- [§2 Semántica: entropía, nunca seed ni passphrase](#2-semántica-entropía-nunca-seed-ni-passphrase)
- [§3 Vectores oficiales](#3-vectores-oficiales)
- [§4 Normalización NFKD](#4-normalización-nfkd)
- [§5 Passphrase BIP-39: rechazo explícito](#5-passphrase-bip-39-rechazo-explícito)
- [§6 Word counts aceptados: solo 24](#6-word-counts-aceptados-solo-24)
- [§7 Dependencia: evidencia para Gate D](#7-dependencia-evidencia-para-gate-d)
- [§8 Plan de implementación si Gate D aprueba](#8-plan-de-implementación-si-gate-d-aprueba)
- [§9 Criterios de aceptación](#9-criterios-de-aceptación)
- [§10 Follow-ups](#10-follow-ups)
- [Referencias](#referencias)

## §1 Estado medido

| Punto | Medición (2026-12-18, estado final del run) |
|---|---|
| Decoder único | `decode_hex` en `src/crypto.rs:1214`; `decode_key_material` en `:1264`; acepta `0x` y trim, opera sobre BYTES |
| Fuentes | `resolve_master_key_material_strict` despacha en `:343/:346/:349`; `read_key_file` (`:520`) → `run_key_command` (`:583`); `KeySource::{Environment,File,Command}`; `Cipher::from_env` (`:768`); stdin en `src/cli_handlers/encryption.rs:107` |
| Dependencia mnemonic | `bip39 = { version = "3.0.0", optional = true, features = ["zeroize"] }` bajo `encryption`; `rg -c 'mnemonic\|bip39' Cargo.toml` → `4` (baseline de la fila: `0`) |
| `zeroize` | NO es dependencia directa; `src/crypto.rs` define `Zeroize`/`Zeroizing` locales (`fill(0)` + `black_box`) |
| Clave corta | `Cipher::new` (`src/crypto.rs:745`): 32 bytes = clave AES cruda; cualquier otra longitud = passphrase → PBKDF2-HMAC-SHA256 210 000 iteraciones |
| Persistencia | La master key NUNCA se persiste (vive en memoria por storage root) → el mnemonic es entrada aditiva, no cambia el formato on-disk |

## §2 Semántica: entropía, nunca seed ni passphrase

BIP-39 define **dos** conversiones distintas (spec, §"Generating the mnemonic" y §"From mnemonic to seed"):

1. `entropy ↔ mnemonic`: la frase codifica la entropía original (con checksum). 24 palabras = 256 bits
   = **los mismos 32 bytes** que un hex de 64 caracteres. `Mnemonic::to_entropy()` devuelve esto.
2. `mnemonic + passphrase → seed`: PBKDF2-HMAC-SHA512, 2048 iteraciones, 64 bytes.
   `Mnemonic::to_seed(passphrase)` devuelve esto.

**La única conversión correcta para VantaDB es (1):** un mnemonic es otra *ortografía* de la misma
clave de 32 bytes. Usar (2) o pasar la frase cruda a `Cipher::new` (que aplicaría PBKDF2 propio)
deriva una clave **distinta** de la hex equivalente: una base existente no abriría, sin error de
formato visible. Es el riesgo top-1 del plan ("pasar la frase a `Cipher::new` como passphrase").

Regla de diseño: `decode_key_material` devuelve **bytes de clave**, nunca texto de frase; el
mnemonic y su seed no salen nunca de esa función.

## §3 Vectores oficiales

Los vectores de la spec son los de Trezor (`vectors.json`): cada fila trae
`[entropy, mnemonic, seed, xprv]`. La passphrase `"TREZOR"` de la spec aplica **solo a la columna
seed** (PBKDF2); la relación entropía↔frase es independiente de la passphrase.

**Dirección que usamos:** `mnemonic → to_entropy() == entropy` (y round-trip
`from_entropy(entropy) == mnemonic`), con el wordlist inglés.

Vectores concretos (descargados de `vectors.json` el 2026-12-18; 24 entradas en inglés):

| # | Entropy (hex) | Mnemonic |
|---|---|---|
| 12 palabras | `00000000000000000000000000000000` | `abandon` ×11 + `about` |
| 24 palabras | `0000000000000000000000000000000000000000000000000000000000000000` | `abandon` ×23 + `art` |
| 24 palabras | `7f7f…7f` (32 × `7f`) | `legal winner thank year wave sausage worth useful legal winner thank year wave sausage worth useful legal winner thank year wave sausage worth title` (24 palabras, textual) |

**Regla:** nunca comparar contra la columna seed (es PBKDF2 con passphrase). Un test que lo haga validaría la semántica equivocada.

## §4 Normalización NFKD

La spec exige NFKD para el wordlist y para `mnemonic → seed` ("must be encoded in UTF-8 using
Normalization Form Compatibility Decomposition (NFKD)"). Para entropía↔frase la normalización
importa con wordlists no-ingleses (japonés, con ideográficos y dakuten) y con frases tecleadas con
composición distinta. La crate `bip39` normaliza con `unicode-normalization` cuando está la feature
(default): `Mnemonic::parse` y `parse_normalized` documentan la variante. Decisión: usar
`Mnemonic::parse` (normaliza) y **no** `parse_in_normalized_without_checksum_check` (sin checksum).
Vectores de normalización pesada: `test_JP_BIP39.json` (citado por la spec) queda como referencia
para cuando se habilite japonés — hoy solo inglés.

## §5 Passphrase BIP-39: rechazo explícito

La passphrase no viaja dentro de la frase: es un segundo argumento. En nuestra entrada (una línea
de texto) solo puede llegar como palabras extra detrás de la frase:

- 25 tokens = 24 palabras + passphrase.
- Cualquier texto que no parsee como mnemonic válido.

Diseño: parsear estrictamente y, si el input *contiene* una frase válida seguida de tokens extra,
rechazar con un error que diga que la passphrase no está soportada (nunca ignorarla en silencio).
Implementado: `>24` palabras → error explícito de passphrase; una passphrase que haga exceder
`MAX_KEY_LINE` se rechaza como línea demasiado larga (sigue siendo un rechazo, nunca un uso).
El mensaje de error es fijo y **no contiene el input** (patrón ya testeado
`key_from_command_reads_stdout_and_never_logs_it`, `src/crypto.rs:1851`): un mnemonic es
material de clave igual que la salida de un KMS.

## §6 Word counts aceptados: solo 24

| Palabras | Entropía | Bytes | Qué haría `Cipher::new` hoy |
|---|---|---|---|
| 12 | 128 bits | 16 | passphrase → PBKDF2 (clave distinta, silenciosa) |
| 15 | 160 bits | 20 | passphrase → PBKDF2 |
| 18 | 192 bits | 24 | passphrase → PBKDF2 |
| 21 | 224 bits | 28 | passphrase → PBKDF2 |
| **24** | **256 bits** | **32** | **clave AES cruda — la misma que el hex equivalente** |

Solo 24 palabras produce material de 32 bytes. Las demás se rechazan explícitas: aceptarlas
convertiría "mnemonic" en "passphrase" sin avisar (riesgo top-2 del plan). Si se quisiera
soportarlas habría que definir un KDF canónico con sal versionada y rompería la equivalencia con
hex — fuera de alcance.

## §7 Dependencia: evidencia para Gate D

**Opción A (recomendada por evidencia): `bip39` 3.0.0** (rust-bitcoin), https://docs.rs/bip39.

- **Licencias (medido 2026-12-18 vía crates.io API):** `bip39` 3.0.0 = `CC0-1.0`;
  `bitcoin_hashes` 0.14.101 = `CC0-1.0`; `hex-conservative` 0.2.3 = `CC0-1.0`;
  `unicode-normalization` 0.1.26 = `(MIT OR Apache-2.0) AND Unicode-3.0`; `arrayvec` 0.7.9
  (transitiva de `hex-conservative`) = MIT/Apache-2.0 (ya permitida).
  **`deny.toml` no permitía `CC0-1.0`** (`allow = ["MIT", "Apache-2.0", ...]`): Gate D debía
  decidir entre añadirla a la allow-list del owner (es permissiva, sin copyleft) o descartar la
  crate. Son **tres** crates CC0, no una.
- **RESUELTO 2026-12-18 (Gate D):** el owner aprobó A y las licencias `CC0-1.0` en `deny.toml`
  («Aprobar bip39», question del orquestador). `cargo deny check licenses` → `licenses ok`.
- **Deps normales (crates.io API):** `bitcoin_hashes >=0.12,<0.15` es **obligatoria**;
  `bitcoin_hashes` arrastra `hex-conservative ^0.2` obligatoria. Opcionales que
  activamos: `zeroize ^1.5` (feature `zeroize`, que además pide `zeroize_derive`) y
  `unicode-normalization ^0.1.22` (feature default; NFKD). `serde` SÍ se activa (la feature
  default `std` de bip39 es `serde/std`); `rand`/`rand_core` NO.
- **Lock (baseline pre-aprobación):** solo `zeroize` 1.9.0 estaba en `Cargo.lock`; `unicode-normalization`,
  `bitcoin_hashes`, `hex-conservative`, `zeroize_derive` y `arrayvec` **no** estaban en ningún lock del
  workspace. Tras la aprobación entran al lock vía `cargo check --features encryption` (6 paquetes nuevos:
  `arrayvec`, `bip39`, `bitcoin_hashes`, `hex-conservative`, `unicode-normalization`, `zeroize_derive`).
- **Features relevantes:** `zeroize` (impl `Zeroize` + `Drop` para `Mnemonic`),
  `unicode-normalization` (default; NFKD), `std`/`alloc` (default; `to_entropy`). Inglés siempre
  incluido; otros wordlists son features. `rand` NO se necesita (no generamos frases).
- **API:** `Mnemonic::parse(&str)` → `Mnemonic`; `to_entropy() -> Vec<u8>`;
  `to_seed(passphrase)` (PROHIBIDO por §2); `Mnemonic::from_entropy(&[u8])`.
- **Tamaño:** crate de 107 901 bytes publicada (incluye 9 wordlists); con solo inglés el impacto compilado es menor. `cargo bloat`/`cargo tree` es parte del verify post-aprobación (Regla 9: medir antes/después si se declara mejora).

**Opción B: implementación propia** (SHA-256 del checksum + wordlist inglesa vendorizada).
Costo: wordlist (2048 palabras) + checksum + tests contra vectores; más código de seguridad propio
que mantener. La wordlist de la spec es distribuible bajo la licencia MIT de la BIP. Solo se justifica
si el owner rechaza `CC0-1.0`.

**Opción C: otra crate** (`coins-bip39`, etc.). Mismo análisis de licencia/mantenimiento; sin ventaja
medida sobre A.

**Recomendación:** aprobar A + `CC0-1.0` en `deny.toml` (decisión del owner, Gate D). Evidence de
licencia, features y API arriba. **Aprobado por el owner el 2026-12-18.**

## §8 Plan de implementación si Gate D aprueba

Ejecutado el 2026-12-18 (Gate D aprobado):

1. ✅ `Cargo.toml`: `bip39 = { version = "3.0.0", optional = true, features = ["zeroize"] }`;
   `encryption = ["dep:aes-gcm", "dep:ring", "dep:bip39"]`.
2. ✅ `deny.toml`: `CC0-1.0` en `[licenses] allow` (`cargo deny check licenses` → ok).
3. ✅ `decode_key_material` (`src/crypto.rs`): hex primero; si falla, word count ≠ 24 →
   rechazo explícito; 24 → `Mnemonic::parse` → `to_entropy()` → `Zeroizing`. Passphrase extra
   (>24 palabras) → rechazo (§5). `to_seed` nunca se llama.
4. ✅ `MAX_KEY_LINE` de stdin (`src/cli_handlers/encryption.rs:82`): **no hace falta subirlo para
   inglés.** Medido: el wordlist inglés tiene max 8 chars por palabra → 24 × 8 + 23 espacios = 215
   bytes < 256. Solo se subiría si se habilitan wordlists no-ingleses (fuera de alcance).
5. ✅ `Cipher::from_env` (`src/crypto.rs:768`): usa `decode_key_material`.
6. ✅ Tests (`src/crypto.rs`, `src/cli_handlers/encryption.rs`): vectores Trezor (§3) en ambas
   direcciones, 12/15/18/21 palabras rechazadas, passphrase rechazada, checksum inválido, error
   sin frase, hex == mnemonic para la misma entropía, stdin decodifica y rechaza passphrase.

## §9 Criterios de aceptación

Cubiertos por tests (medido 2026-12-18):

- [x] Para cada vector oficial: `decode_key_material(mnemonic)? == entropy_bytes` (solo columna entropy) — `decode_key_material_matches_official_bip39_vectors`.
- [x] Un mnemonic de 24 palabras produce `Cipher::new` con clave cruda (no PBKDF2): la entropía es de 32 bytes → `raw_key_bytes()` es `Ok` (la equivalencia hex == mnemonic lo prueba).
- [x] 12/15/18/21 palabras → error explícito (nunca un `Cipher` por passphrase) — `decode_key_material_rejects_non_24_word_phrases`.
- [x] 24 palabras + passphrase → error explícito — `decode_key_material_rejects_a_bip39_passphrase`.
- [x] Ningún error contiene la frase (assert sobre palabras del vector).
- [x] Hex sigue decodificando igual (test existente + `decode_key_material_hex_matches_decode_hex`).

## §10 Follow-ups

- `Cipher::from_env` (`src/crypto.rs:768`) usa `decode_key_material` (mismo decoder que las fuentes); el call site de `vanta-proxy` queda cubierto.
- Wordlists no-ingleses (japonés + NFKD pesado): feature aparte, no pedida; si se habilita, subir `MAX_KEY_LINE` (24 × max-word + espacios).
- Sincronizar `KEY_RUNBOOK.md`/`CONFIGURATION.md` ("hex 32-byte" → "hex o mnemonic de 24 palabras"): fuera de la zona de esta tarea.

## Referencias

- BIP-39 spec oficial: https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki
- Vectores Trezor: https://github.com/trezor/python-mnemonic/blob/master/vectors.json
- Vectores japoneses: https://github.com/bip32JP/bip32JP.github.io/blob/master/test_JP_BIP39.json
- Crate `bip39` 3.0.0: https://docs.rs/bip39/latest/bip39/ · https://crates.io/api/v1/crates/bip39
- `Mnemonic` API: https://docs.rs/bip39/latest/bip39/struct.Mnemonic.html
- Features de la crate: https://docs.rs/crate/bip39/latest/features
