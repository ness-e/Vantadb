---
title: "FIND-647 — mnemonic BIP-39 como material de clave (propuesta para Gate D)"
kind: research
status: active
description: "Propuesta para Gate D: aceptar un mnemonic BIP-39 además de hex decodificándolo a entropía (nunca seed ni passphrase), con vectores oficiales Trezor, normalización NFKD, rechazo explícito de passphrase y evidencia de la dependencia bip39 (licencia CC0-1.0 no permitida hoy por deny.toml)."
tags: [research, crypto, bip39, master-key, gate-d]
---

# FIND-647 — mnemonic BIP-39 como material de clave (propuesta para Gate D)

**Rol:** propuesta técnica. **Decide:** Gate D (owner). Este documento **no elige** la
dependencia: enumera opciones, mide lo que hay y fija criterios para que la decisión sea
informada.
**Implementado en este run (sin dep):** el helper único `decode_key_material`
(`src/crypto.rs`, junto a `decode_hex`) con el caso hex intacto y el rechazo explícito de
input con forma de mnemonic; wiring en las tres fuentes y stdin. **No implementado:**
parseo BIP-39 real, vectores oficiales y rechazo de passphrase con la crate.
**Fila viva:** `FIND-647` en el plan [2026-12-17-backlog-codigo-workspace-6](../plans/2026-12-17-backlog-codigo-workspace-6.md) (Task 30, wave 8).
**Task file:** [FIND-647](../tasks/FIND-647.md).
**Contrato de vínculo:** [KEY_RUNBOOK](../../user/operations/security/KEY_RUNBOOK.md) (líneas 60-75: fuentes y reglas de higiene) y
[CONFIGURATION](../../user/operations/CONFIGURATION.md) (líneas 83-85: `encryption_key`/`_file`/`_cmd`, hoy "hex 32-byte").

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

| Punto | Medición (2026-12-18, al cerrar este run) |
|---|---|
| Decoder único | `decode_hex` en `src/crypto.rs:1206`; `decode_key_material` en `:1255`; acepta `0x` y trim, opera sobre BYTES |
| Fuentes | `resolve_master_key_material_strict` despacha en `:337/:340/:343`; `read_key_file` (`:515`) → `run_key_command` (`:578`); `KeySource::{Environment,File,Command}`; `Cipher::from_env` (`:760`); stdin en `src/cli_handlers/encryption.rs:107` |
| Dependencia mnemonic | `rg -c 'mnemonic\|bip39' Cargo.toml` → `0` |
| `zeroize` | NO es dependencia directa; `src/crypto.rs:147-211` define `Zeroize`/`Zeroizing` locales (`fill(0)` + `black_box`) |
| Clave corta | `Cipher::new` (`src/crypto.rs:737`): 32 bytes = clave AES cruda; cualquier otra longitud = passphrase → PBKDF2-HMAC-SHA256 210 000 iteraciones |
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
Hoy (sin dep) el caso de 25 tokens (24 palabras + passphrase) cae en el error genérico de hex,
que tampoco hace eco del input; el rechazo explícito de passphrase llega con la crate.
El mensaje de error es fijo y **no contiene el input** (patrón ya testeado
`key_from_command_reads_stdout_and_never_logs_it`, `src/crypto.rs:1746`): un mnemonic es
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
  `bitcoin_hashes` 0.14.0 = `CC0-1.0`; `hex-conservative` 0.2.3 = `CC0-1.0`;
  `unicode-normalization` 0.1.26 = `(MIT OR Apache-2.0) AND Unicode-3.0`.
  **`deny.toml` hoy no permite `CC0-1.0`** (`allow = ["MIT", "Apache-2.0", ...]`): Gate D debe
  decidir entre añadirla a la allow-list del owner (es permissiva, sin copyleft) o descartar la
  crate. Son **tres** crates CC0, no una.
- **Deps normales (crates.io API):** `bitcoin_hashes >=0.12,<0.15` es **obligatoria**;
  `bitcoin_hashes` 0.14.0 arrastra `hex-conservative ^0.2` obligatoria. Opcionales que
  activaríamos: `zeroize ^1.5` (feature `zeroize`, que además pide `zeroize_derive`) y
  `unicode-normalization ^0.1.22` (feature default; NFKD). `serde`/`rand`/`rand_core` NO se activan.
- **Lock actual:** solo `zeroize` 1.9.0 está en `Cargo.lock`; `unicode-normalization`,
  `bitcoin_hashes`, `hex-conservative` y `zeroize_derive` **no** están en ningún lock del
  workspace. `cargo tree`/`cargo bloat` se corren al aprobar (Regla 9).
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
licencia, features y API arriba.

## §8 Plan de implementación si Gate D aprueba

Tarea corta sobre el helper ya existente:

1. `Cargo.toml`: `bip39 = { version = "3", optional = true, features = ["zeroize"] }`;
   `encryption = ["dep:aes-gcm", "dep:ring", "dep:bip39"]`.
2. `deny.toml`: `CC0-1.0` en `[licenses] allow` (si el owner lo aprueba).
3. `decode_key_material` (`src/crypto.rs`): hex primero; si falla, `Mnemonic::parse(trimmed)` →
   solo `word_count() == 24` → `to_entropy()` → `Zeroizing`. Passphrase extra → rechazo (§5).
   `to_seed` nunca se llama.
4. `MAX_KEY_LINE` de stdin (`src/cli_handlers/encryption.rs:82`): **no hace falta subirlo para
   inglés.** Medido: el wordlist inglés tiene max 8 chars por palabra → 24 × 8 + 23 espacios = 215
   bytes < 256. Solo se subiría si se habilitan wordlists no-ingleses (fuera de alcance).
5. `Cipher::from_env` (`src/crypto.rs:760`): ya usa `decode_key_material` (hecho en este run); sin paso pendiente.
6. Tests: vectores Trezor (§3) en ambas direcciones, 12 palabras rechazado, passphrase rechazada,
   error sin frase, hex == mnemonic para la misma entropía.

## §9 Criterios de aceptación

- [ ] Para cada vector oficial: `decode_key_material(mnemonic)? == entropy_bytes` (solo columna entropy).
- [ ] Un mnemonic de 24 palabras produce `Cipher::new` con clave cruda (no PBKDF2): `raw_key_bytes()` es `Ok`.
- [ ] 12/15/18/21 palabras → error explícito (nunca un `Cipher` por passphrase).
- [ ] 24 palabras + passphrase → error explícito.
- [ ] Ningún error contiene la frase (assert sobre todas las palabras del vector).
- [ ] Hex sigue decodificando igual (test existente + nuevo de equivalencia).

## §10 Follow-ups

- `Cipher::from_env` (`src/crypto.rs:760`) ya usa `decode_key_material` (mismo decoder que las fuentes); el call site de `vanta-proxy` queda cubierto.
- Wordlists no-ingleses (japonés + NFKD pesado): feature aparte, no pedida; si se habilita, subir `MAX_KEY_LINE` (24 × max-word + espacios).

## Referencias

- BIP-39 spec oficial: https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki
- Vectores Trezor: https://github.com/trezor/python-mnemonic/blob/master/vectors.json
- Vectores japoneses: https://github.com/bip32JP/bip32JP.github.io/blob/master/test_JP_BIP39.json
- Crate `bip39` 3.0.0: https://docs.rs/bip39/latest/bip39/ · https://crates.io/api/v1/crates/bip39
- `Mnemonic` API: https://docs.rs/bip39/latest/bip39/struct.Mnemonic.html
- Features de la crate: https://docs.rs/crate/bip39/latest/features
