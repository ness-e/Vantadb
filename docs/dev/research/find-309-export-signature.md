---
title: "FIND-309 — firma del export: esquema y gestión de clave (propuesta para Gate D)"
kind: research
status: active
description: "Propuesta para Gate D: opciones de firma del manifest de export (HMAC-SHA256 con clave del engine, Ed25519 con keypair del caller, COSE_Sign1/ML-DSA), dónde vive la clave, formato del campo, semántica de verificación y compat de exports viejos, con criterios de decisión. No implementa."
tags: [research, export, signature, gate-d]
---

# FIND-309 — firma del export: esquema y gestión de clave (propuesta para Gate D)

**Rol:** propuesta técnica. **Decide:** Gate D (`vanta-audit`). Este documento **no elige**: enumera
opciones, mide lo que hay y fija criterios para que la decisión sea informada.
**No se implementó nada:** sin cambios en `src/sdk/serialization/impl_export.rs` ni en
`src/sdk/types/record.rs`; el task file lo verifica.
**Alcance de las recomendaciones:** §5-§7 recomiendan forma y semántica (F1, payload canónico,
un `status`); el esquema de firma (§3) y la custodia de clave (§4) son de Gate D.
**Fila viva:** `FIND-309` en `docs/dev/Backlog.md:189` (*"MEMG-15 restante: firma criptográfica del export (decisión vanta-audit)"*).
**Contrato de vínculo:** `docs/api/MEMORY_INTERCHANGE_FORMAT.md:100-132` (manifest) y `:290` (COSE_Sign1 no verificado).

**Glosario mínimo:** JSONL = JSON Lines (un registro JSON por línea) · HMAC = Hash-based
Message Authentication Code · MAC = message authentication code (familia; HMAC es una
instancia) · HKDF = HMAC-based Extract-and-Expand Key Derivation Function · DEK = data
encryption key · KEK = key-encryption key · COSE = CBOR Object Signing and Encryption
(RFC 9052) · CBOR = Concise Binary Object Representation · ML-DSA =
Module-Lattice-Based Digital Signature Algorithm (FIPS 204) · PQ/PQC = post-quantum
cryptography · I-D = Internet-Draft.

## Índice

- [§1 Estado medido](#1-estado-medido)
- [§2 Qué agrega una firma (y qué no)](#2-qué-agrega-una-firma-y-qué-no)
- [§3 Opciones de esquema](#3-opciones-de-esquema)
- [§4 Dónde vive la clave](#4-dónde-vive-la-clave)
- [§5 Formato del campo en el manifest](#5-formato-del-campo-en-el-manifest)
- [§6 Qué se firma exactamente](#6-qué-se-firma-exactamente)
- [§7 Semántica de verificación y compatibilidad](#7-semántica-de-verificación-y-compatibilidad)
- [§8 Criterios de decisión y matriz](#8-criterios-de-decisión-y-matriz)
- [§9 Preguntas abiertas para vanta-audit](#9-preguntas-abiertas-para-vanta-audit)
- [§10 Superficie de implementación si Gate D elige](#10-superficie-de-implementación-si-gate-d-elige)
- [§11 Fuentes](#11-fuentes)

## §1 Estado medido

### 1.1 El manifest hoy

`ExportManifest` (`src/sdk/types/record.rs:749-764`) tiene 7 campos, todos obligatorios y sin
firma: `schema_version`, `format`, `export_schema_version`, `records`, `namespaces`, `sha256`,
`limits`. `EXPORT_MANIFEST_SCHEMA_VERSION = 1` (`record.rs:736`) y
`EXPORT_MANIFEST_FORMAT = "vantadb-memory-jsonl"` (`record.rs:739`).

- `write_export_manifest` (`src/sdk/serialization/impl_export.rs:68-90`) serializa con
  `serde_json::to_vec_pretty` (`:87`). El manifest es **determinista por construcción**: sin
  campos de reloj y `namespaces` ordenado/deduplicado.
- `sha256` es un **self-hash de integridad** sobre los bytes exactos del JSONL
  (`impl_export.rs:50-63,324-369`), no una firma.
- `verify_export_integrity` (`impl_export.rs:392-445`) solo recomputa el sha256 y compara
  (`:430-434`): estados `ok` / `mismatch` / `no_manifest` (`:404-413`).
- `limits` lo declara literal (`impl_export.rs:34`): *"integrity, not authenticity … there is
  no engine key and no digital signature … cryptographic signing is a vanta-audit decision"*.
- El mismo contrato se repite en `src/attestation.rs:827` (certificados VER-02), con test pin
  en `attestation.rs:1633` (`"no digital signature"` debe estar declarado).

### 1.2 Criptografía disponible en el árbol

- **Cero firmas hoy:** `rg -i 'ed25519|ML-DSA|dalek' src Cargo.lock` → 0 resultados (medición de la fila).
- `ring = "0.17"` es **opcional bajo `encryption`** (`Cargo.toml:151,190`). ring 0.17 provee
  HMAC-SHA256 (`ring::hmac`, ya usado en `src/text_index.rs:108-188` para los tags ciegos) y
  Ed25519 de firma y verificación (`Ed25519KeyPair`, `signature::ED25519`).
- `hmac = "0.12"` es **opcional bajo `server`** (`Cargo.toml:113,193-202`); hoy solo lo usa el
  JWT del server (`src/server/jwt.rs:21,105`).
- `sha2` está siempre disponible (`Cargo.toml:140`). `aes-gcm` solo bajo `encryption`.

### 1.3 Material de clave hoy: solo simétrico

- La **master key es una clave simétrica de 256 bits para AES-GCM** (o una passphrase
  estirada con PBKDF2; `src/crypto.rs:1-76,731-754`), resuelta de
  `environment → key file → key command` (`KeySource`, `crypto.rs:226-241`; precedencia
  `crypto.rs:286-358`). No existe keypair asimétrico en el engine.
- `KEK = HKDF-SHA256(master, db_salt, "vanta-kek-v1" ‖ key_version)` (`crypto.rs:803-836`) y el
  registry deriva DEKs por artefacto (`src/crypto/registry.rs`).
- **Precedente directo de subclaves HMAC con separación de dominio:** el text index deriva
  cinco subclaves de HMAC desde el DEK con `"vanta:index-blind:v1" ‖ familia`
  (`text_index.rs:131-188`). Una subclave de firma seguiría el mismo patrón.
- Sin master key (build default, base plana) **no hay clave alguna**: cualquier opción que
  dependa del master key deja el export `unsigned` en el caso más común.

### 1.4 Superficies que consumen el resultado

| Superficie | Punto de contacto |
|---|---|
| Rust SDK | `Embedded::verify_export_integrity` (`impl_export.rs:392`) |
| Python | `vantadb-python/src/lib.rs:2104`, conversión en `convert.rs:617` |
| Node (napi) | `vantadb/native/src/lib.rs:1732-1745` |
| MCP | tool `verify_export_integrity` (`vantadb-mcp/src/handlers/tools.rs:1099,3603-3633`) |
| CLI | `tests/cli_tests.rs:495` |
| Docs | `docs/api/MEMORY_INTERCHANGE_FORMAT.md:100-132` |

## §2 Qué agrega una firma (y qué no)

Una firma no reemplaza al sha256: lo **autentica**. El sha256 detecta corrupción; la firma
detecta modificación deliberada por quien no tiene la clave.

| # | Escenario | Hoy | Con firma |
|---|---|---|---|
| T1 | Corrupción de bytes | detectado (`mismatch`) | detectado |
| T2 | Edición maliciosa del JSONL | detectada si no se rehace el manifest | detectada |
| T3 | Edición + re-cómputo del manifest por quien no tiene la clave | **NO detectado** | detectado |
| T4 | Reemplazo completo de manifest *y* firma por un atacante | NO detectado | **solo detectado si el verificador fija la clave esperada** (`signer` embebido no es confiable) |
| T5 | Export válido de otra base reutilizado (replay/swap) | NO detectado | NO detectado salvo que el payload firmado ligue la instancia (hoy el manifest no la liga) |
| T6 | Fuga de la clave de firma | n/a | forja total (HMAC) o mixed (asimétrico) |

**Consecuencia de diseño (aplicable a toda opción):** una firma sin **ancla de confianza**
out-of-band no agrega seguridad contra T4. Si el verificador acepta el `signer` que viene en el
manifest, el atacante reescribe ambos. Por eso `signer` es informativo y la verificación debe
poder comparar contra una clave esperada provista por el caller/config.

## §3 Opciones de esquema

### 0. No firmar (mantener el contrato actual)

Cubre T1/T2 (integridad sha256); deja T3/T4 abiertos. Costo cero, compatibilidad total, ninguna
dependencia. Si Gate D concluye que el modelo de amenaza no exige autenticidad, es la opción
correcta y A/B/C se difieren con su criterio escrito.

### A. HMAC-SHA256 con clave del engine

**Cómo:** subclave derivada del master key existente (o de una clave dedicada) con separación de
dominio, p. ej. `k_sig = HKDF-SHA256(master, db_salt, "vanta:export-sign:v1")`, y
`signature = HMAC-SHA256(k_sig, canonical_payload)`.

**Dependencias/feature:** `ring` ya está bajo `encryption`; si se quiere en builds sin
`encryption`, usar el crate `hmac` (ya en el lock, hoy solo bajo `server`) o moverlo a
dependencia común. No requiere dependencia nueva.

**Clave:** K1/K1b/K4 (§4). **Límite de K1:** exige master key cruda de 32 bytes; con una master
passphrase (PBKDF2) no se pueden derivar subclaves (`crypto.rs:738-754`, test `:1786-1798`) →
el export queda `unsigned`.

- **Pros:** cero gestión de clave nueva si se reusa una master key cruda de 32 bytes; barato;
  verificación en tiempo constante con librería vetada; el manifest sigue determinista.
- **Contras:** simétrico → **quien verifica puede forjar**; sin no-repudio; export a un tercero
  exige compartir la clave (y con ella el poder de forjar); rotar la clave invalida exports
  viejos salvo que se retengan claves anteriores; el master key es de cifrado, no una identidad
  de firma (la separación de dominio es obligatoria, no opcional).
- **Cuándo gana:** el verificador es el mismo operador/proceso (backup/restore, auditoría
  interna) y se busca el mínimo costo.

### B. Ed25519 con keypair del caller

**Cómo:** el caller provee una clave privada (PKCS#8) al exportar; el manifest lleva la clave
pública del firmante; la verificación usa la clave pública fijada por el caller.

**Dependencias/feature:** `ring` (ya opcional) provee Ed25519 de firma y verificación; requiere
un feature nuevo (p. ej. `export-signing = ["dep:ring"]`) o una dependencia alternativa
(`ed25519-dalek`, pure Rust, a evaluar para wasm32). Sin dependencia nueva si se reusa `ring`.

**Clave:** K2/K3 (§4).

- **Pros:** asimétrico → verificación por terceros sin el secreto; no-repudio; el verificador
  solo necesita la clave pública; estándar RFC 8032 con vectores de test.
- **Contras:** gestión de clave real (generación, custodia, rotación, backup, recovery);
  superficie nueva de config/API; la clave privada en disco es un activo a proteger; `signer`
  embebido no es confiable sin pinning.
- **Cuándo gana:** el export sale de la máquina del operador y un tercero debe verificarlo.

### C. COSE_Sign1 (RFC 9052) sobre CBOR / ML-DSA-65 (FIPS 204)

**Cómo:** estructura COSE_Sign1 (tag CBOR 18; RFC 9052 §4.2) con payload detached (el manifest
canónico) y algoritmo Ed25519 o ML-DSA-65. AIMEM §5.3 (`draft-vu-aimem-bundle`, hoy I-D
expirado) usa COSE_Sign1 detached. SAIHM (`draft-saihm-memory-protocol-03` §2.3) **no usa COSE**:
firma mapas CBOR deterministas con ML-DSA-65 puro más un context string.

**Dependencias/feature:** COSE requiere un codec CBOR (`coset`/`ciborium`; `ciborium` ya aparece
en el lock vía dev-deps, no como runtime) y ML-DSA requiere crate nueva (`ml-dsa` de RustCrypto u
otra) — ninguna en el árbol.

- **Pros:** interop con AIMEM (COSE_Sign1; la dirección SAIHM sería CBOR determinista + ML-DSA
  puro, no COSE); agilidad de algoritmo y headers protegidos; PQ-ready si se elige ML-DSA;
  formato estándar para terceros.
- **Contras:** dos dependencias nuevas (CBOR + PQC), firmas y claves mucho más grandes que
  Ed25519 (tamaños exactos en FIPS 204), madurez de implementaciones, riesgo wasm32 (getrandom),
  y **no resuelve la gestión de clave** ni el ancla de confianza: es un contenedor.
  La variante hedged de ML-DSA puede ser aleatorizada → rompe la estabilidad byte a byte del
  manifest (ver §8, D7).
- **Cuándo gana:** interop con el ecosistema de memoria agentic es requisito de producto, o se
  exige resistencia cuántica ahora.

> Las tres opciones son **ortogonales al dónde**: A y B necesitan una decisión de custodia de
> clave igual de explícita (§4), y C no la elimina.

## §4 Dónde vive la clave

| # | Custodia | Quién verifica | Quién puede forjar | Rotación | Disponible en build default (sin `encryption`) | Costo de gestión |
|---|---|---|---|---|---|---|
| **K1** | Master key existente (env/file/command) → subclave HMAC | Solo quien tenga el master key | Quien tenga el master key (incl. verificador) | Rotar el master key invalida exports viejos (salvo retener versiones) | ❌ (no hay master key) | Nulo con key cruda de 32 bytes; una master passphrase no es derivable (`crypto.rs:738-754`) → `unsigned` |
| **K1b** | Master key → Ed25519 determinístico vía HKDF | Cualquiera con la clave pública | Quien tenga el master key | Idem K1: la identidad cambia con la rotación | ❌ | Bajo, pero la identidad es de la base, no del firmante humano |
| **K2** | Keypair generado por el engine y persistido en el storage root (cifrado bajo master si hay) | Terceros con la pública | Quien robe el storage root | Rotación con re-firma; requiere keystore nuevo | ⚠️ persistible en claro si no hay master | Alto: nuevo keystore, recovery, migración |
| **K3** | Caller-provided en export (config/env/path), pública fijada en verify | Terceros con la pública | El caller | Del caller | ✅ | Medio: no hay custodia, hay contrato |
| **K4** | Clave dedicada en config/env (`VANTADB_EXPORT_SIGNING_KEY`) | Quien reciba la clave (HMAC) o la pública | Quien lea el env | Manual | ✅ | Bajo-medio |
| **K5** | Efímera por export | Nadie estable | Nadie estable | n/a | ✅ | Nulo pero **inútil**: no hay ancla |

**Rechazada:** K5. Una firma cuya clave se genera por export no prueba nada (el atacante genera otra).

**Observaciones para Gate D:**
- K1 es la más barata y la más limitada: sin master key no hay firma, y el verificador puede forjar.
- K3 es la única que da no-repudio real y funciona en build default, pero traslada la custodia al caller.
- K2 es la que más se parece a "el engine firma", y la que más superficie de seguridad/durabilidad agrega
  (keystore, recovery, rotación) → tocaría `durability.md` y una fase SECURITY completa.
- Cualquier opción debe declarar qué pasa **cuando no hay clave**: status `unsigned`, nunca `ok` (§7).

## §5 Formato del campo en el manifest

### F1 (recomendada): objeto anidado `signature`

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportSignature {
    /// `hmac-sha256` | `ed25519` | `ml-dsa-65` — never `none`.
    pub algorithm: String,
    /// `engine` (K1/K4) or lowercase hex public key (K2/K3).
    pub signer: String,
    /// Lowercase hex of the signature over the canonical payload (§6).
    pub value: String,
}

pub struct ExportManifest {
    // … campos actuales …
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<ExportSignature>,
}
```

- `#[serde(default)]` hace que manifests viejos parseen; `skip_serializing_if` mantiene el
  manifest sin firma **byte-idéntico** al de hoy (determinismo y compat de re-export).
- Un objeto anidado hace imposible el estado parcial (`signer` sin `value`, etc.) que permiten
  tres campos planos.
- `algorithm` es obligatorio dentro del objeto y **nunca** acepta `none` (confusión de algoritmo).
- Un lector viejo ignora el campo desconocido (serde no tiene `deny_unknown_fields`).

### F2: campos planos `signature` / `signer` / `algorithm`

Es la forma que anota el plan (`docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md`, Task 23).
Ventaja: JSON mínimo. Desventaja: tres `Option` que deben estar juntos; cada combinación parcial
necesita una regla. Se documenta como alternativa, no como recomendación.

### `schema_version` del manifest

Hoy `1` (`record.rs:736`). La política documentada (`MEMORY_INTERCHANGE_FORMAT.md:313-315`)
dice que los campos nuevos son aditivos. Propuesta: **bump a 2 solo si cambia la semántica de
`status`** (§7); si la firma es puramente aditiva y `status` conserva `ok`, mantener 1.
Gate D lo decide junto con §7.

## §6 Qué se firma exactamente

**Recomendación:** firmar una **proyección canónica explícita** del manifest, no los bytes pretty
del archivo ni el sha256 solo.

```text
payload = "vanta:export-manifest:v1\0" ‖ serde_json::to_vec(proyección)
```

con

```rust
#[derive(Serialize)]
struct ExportSigningProjection<'a> {
    schema_version: u32,
    format: &'a str,
    export_schema_version: u32,
    records: u64,
    namespaces: &'a [String],
    sha256: &'a str,
    limits: &'a [String],
    algorithm: &'a str,   // liga el algoritmo: evita downgrade
    signer: &'a str,      // liga el firmante declarado
}
```

**Por qué no firmar solo el sha256:** `records`, `namespaces`, `limits` y `format` quedarían
editables sin detección; el manifest es un contrato, no solo un digest.

**Por qué no firmar los bytes pretty del archivo:** el espaciado de `to_vec_pretty` depende de
la versión de `serde_json`; una actualización de dependencia invalidaría firmas históricas. La
proyección usa una struct con orden de campos fijo → determinista entre versiones.

**Por qué el prefijo de dominio:** separa esta firma de cualquier otra firma del sistema
(VER-02, JWT, tags de text index). Una firma de otro contexto no puede presentarse como firma de
export.

**Alternativa considerada:** firmar el JSONL en streaming (firma por bloques, Merkle-DAG de
content-addressing al estilo *Portable Agent Memory*). Ventaja: no requiere materializar el manifest;
desventaja: complejidad y formato de firma propio por bloques. Hoy el export ya streamea el sha256
(`impl_export.rs:50-63`), así que firmar el manifest cubre el mismo contenido con mucha menos
superficie.

**Alternativa registrada (no evaluada a fondo):** sidecar detached `<file>.sig` (la forma de
AIMEM §5.3) en vez de embeber la firma en el manifest. Embeber es más simple y el manifest ya
es determinista; el sidecar separaría la firma del contrato y permitiría firmar sin reescribir
el manifest, a costa de un artefacto más que transportar.

## §7 Semántica de verificación y compatibilidad

### Modelo de un solo `status` (recomendado por el plan)

`ExportIntegrityVerification.status` es `String` hoy (`record.rs:770-775`). Valores propuestos:

| `status` | Digest | Firma | Significado |
|---|---|---|---|
| `no_manifest` | n/a | n/a | Export pre-manifest (sin cambio) |
| `mismatch` | ✗ | no evaluada | El contenido diverge; no tiene sentido evaluar la firma |
| `unsigned` | ✓ | ausente | Export viejo o sin clave — **nunca `ok`** |
| `ok_signed` | ✓ | verifica contra la clave esperada | Único estado "ok" |
| `bad_signature` | ✓ | presente, no verifica | Tamper o clave equivocada |
| `unsupported_algorithm` | ✓ | algoritmo desconocido | Fail-closed |
| `signer_mismatch` | ✓ | verifica con `signer` embebido pero no con la clave fijada | Posible sustitución de firmante |

**Compat:**
1. **Exports viejos** (sin `signature`) → `unsigned`. Nunca `ok`.
2. **Lectores viejos** (binario previo): ignoran el campo nuevo y siguen reportando `ok` por digest.
   No se puede arreglar desde el escritor; se documenta la limitación. Un `schema_version` 2 y una
   línea de `limits` del tipo *"this export is signed; a pre-signature reader reports digest-ok only"*
   la hacen visible sin romper parsing.
3. **`import_file` no la aplica** (sigue sin enforcement, igual que hoy).
4. **Cambiar `ok` → `ok_signed` es breaking** para Python/Node/MCP/CLI que comparan strings.
   Ver la alternativa de dos ejes abajo.

### Alternativa de dos ejes (compatibilidad total)

Mantener `status` intacto (`ok`/`mismatch`/`no_manifest`) y agregar
`authenticity: signed_ok | unsigned | bad_signature | unsupported_algorithm | signer_mismatch`.
Ventaja: cero ruptura de consumidores; desventaja: `ok` + `unsigned` convive y hay que educar
que `ok` no es autenticidad. **Tradeoff a decidir por Gate D.**

### Requisitos mínimos de verificación (cualquier opción)

- Verificar MAC/firma en **tiempo constante** con la librería (ring lo hace), nunca `==` de bytes.
- Rechazar `algorithm` desconocido o `none` (fail-closed), nunca degradar a digest-only.
- La clave esperada (o pública) se provee por parámetro/config; el `signer` del manifest es informativo. La forma exacta (parámetro nuevo vs config vs método nuevo) es D13/Q11.
- Un manifest firmado con clave que no corresponde → `bad_signature`/`signer_mismatch`, nunca error genérico ni `ok`.
- Un manifest sin firma → `unsigned`, nunca `ok`.

## §8 Criterios de decisión y matriz

| # | Criterio | Pregunta que responde Gate D | A (HMAC) | B (Ed25519) | C (COSE/ML-DSA) |
|---|---|---|---|---|---|
| D1 | Verificador | ¿Verifica el mismo operador o un tercero? | ✅ mismo | ✅ tercero | ✅ tercero |
| D2 | No-repudio | ¿Se necesita probar autoría ante terceros? | ❌ | ✅ | ✅ |
| D3 | Ancla de confianza | ¿Hay canal out-of-band para fijar la clave? | ⚠️ requiere compartir secreto | ✅ pública | ✅ pública |
| D4 | Build default sin clave | ¿Funciona sin `encryption`/master key? | ❌ salvo K4 | ✅ con K3 | ✅ con K3 |
| D5 | Costo de custodia | ¿Quién crea/guarda/rota/recovery la clave? | ✅ nulo (K1) | ⚠️ medio (K2/K3) | ❌ alto (K2 + PQC) |
| D6 | Dependencias | ¿Cuántas deps nuevas? | 0 | 0 (`ring`) o 1 | 2 (CBOR + PQC) |
| D7 | Determinismo | ¿El re-export sin cambios sigue byte-idéntico? | ✅ | ✅ (Ed25519 determinista) | ⚠️ ML-DSA hedged puede ser aleatorio |
| D8 | Interop | ¿AIMEM/SAIHM/terceros entienden el formato? | ❌ (propietario) | ⚠️ (firma estándar, contenedor propio) | ⚠️ AIMEM sí (COSE_Sign1); SAIHM no usa COSE |
| D9 | PQ | ¿Resiste un adversario cuántico? | ❌ | ❌ | ✅ con ML-DSA |
| D10 | Compat de consumidores | ¿Rompe `status`? | depende de §7 | depende de §7 | depende de §7 |
| D11 | Rotación | ¿Qué pasa con exports viejos al rotar? | ⚠️ dejan de verificar salvo retener key | ✅ retener pública | ✅ retener pública |
| D12 | Multi-firma | ¿Se necesita más de un firmante? | ❌ | ⚠️ (una firma por manifest) | ✅ (COSE_Sign) |
| D13 | Forma de la API | ¿Cómo llega la clave esperada a `verify_export_integrity`: parámetro nuevo, config o método nuevo? | config o método nuevo | parámetro nuevo | parámetro nuevo |

**Mínimo aceptable para cualquier elección (invariantes):**
1. `unsigned` nunca se reporta como `ok`.
2. `algorithm` está ligado al payload firmado; `none` rechazado.
3. La firma cubre `sha256` + `records` + `namespaces` + `format` + ambas versiones de schema + `limits`.
4. `signer` no se usa como ancla de confianza.
5. Exports viejos siguen parseando y verificando como `unsigned`.
6. Clave ausente → `unsigned` explícito, nunca error silencioso ni `ok`.
7. Tests obligatorios: tamper, clave equivocada, unsigned, swap de algoritmo, manifest viejo roundtrip, determinismo del manifest sin firma.

## §9 Preguntas abiertas para vanta-audit

1. **Modelo de amenaza:** ¿la firma protege contra un tercero que recibe el export, o contra el
   operador mismo? Es la pregunta que decide A vs B.
2. **No-repudio:** ¿es requisito? Si no, HMAC es suficiente y más barato.
3. **PQ:** ¿se exige resistencia cuántica ahora o se diseña el campo para migrar después?
4. **Custodia:** ¿la clave debe vivir en el engine (K1/K2) o en el caller (K3)?
5. **Clave por defecto:** ¿qué pasa en una base sin master key? ¿Se firma con K4 o queda `unsigned`?
6. **Enforcement:** ¿`import_file` debe rechazar un export firmado inválido en algún momento, o
   la verificación sigue siendo explícita?
7. **Granularidad:** ¿se firma el manifest o también el JSONL por bloques?
8. **Multi-firma / countersign:** ¿AIMEM/SAIHM lo exigen para interop?
9. **Determinismo:** ¿se mantiene la propiedad git-friendly del manifest?
10. **Rotación:** ¿se conservan claves viejas para verificar exports históricos?
11. **API de verificación:** ¿cómo llega la clave esperada (parámetro nuevo, config o método
    nuevo)? Fija la ruptura de aridad en Rust y el costo por binding (Python, Node, MCP, CLI).

## §10 Superficie de implementación si Gate D elige

Mapa de impacto (sin implementar) para que la tarea que decida no arranque a ciegas:

- `src/sdk/types/record.rs` — `ExportManifest` + `ExportSignature` (§5), `ExportIntegrityVerification` (§7).
- `src/config.rs` + `docs/user/operations/CONFIGURATION.md` si K3/K4 agrega una fuente de clave
  (patrón real: `encryption_key`/`_file`/`_cmd` en `config.rs:335-341,1586-1601`, redacción en
  `Debug` `:365-367`, `EncryptionConfig` `:1085-1087`).
- `src/sdk/serialization/impl_export.rs` — `write_export_manifest` gana contexto de clave;
  `verify_export_integrity` gana clave esperada; `limits` deja de decir "no digital signature".
- `src/sdk/mod.rs:44` / `src/sdk/types.rs:15-16` — re-exports públicos.
- `vantadb-python/src/lib.rs:2104` + `convert.rs:617`; `vantadb/native/src/lib.rs:1732-1745`;
  `vantadb-mcp/src/handlers/tools.rs:3603-3633` + schema `:1099`; CLI (`tests/cli_tests.rs:495`).
- `docs/api/MEMORY_INTERCHANGE_FORMAT.md:100-132` y `docs/api/EMBEDDED_SDK.md` (paridad R-5).
- `Cargo.toml` si hace falta feature/dep (§3).
- Tests en `impl_export.rs` (`tests` mod) + un test por binding donde exista paridad.

## §11 Fuentes

**Internas (medidas):**
- `src/sdk/serialization/impl_export.rs:32-90,392-445`
- `src/sdk/types/record.rs:735-786`
- `src/attestation.rs:820-834,1625-1640`
- `src/crypto.rs:1-76,220-358,803-856`; `src/crypto/registry.rs`
- `src/text_index.rs:108-210`
- `Cargo.toml:113,140,151,190-202`
- `src/sdk/importers/aimem.rs:1-26`; `src/sdk/importers/mod.rs:15`
- `docs/api/MEMORY_INTERCHANGE_FORMAT.md:100-132,290,313-318,330-336`

**Externas (validadas por fetch, 2026-12-17):**
- RFC 9052 (COSE, `COSE_Sign1` §4.2): https://www.rfc-editor.org/rfc/rfc9052.html
- RFC 8032 (Ed25519): https://www.rfc-editor.org/rfc/rfc8032.txt
- FIPS 204 (ML-DSA, publicado 2024-08-13): https://csrc.nist.gov/pubs/fips/204/final
- `ring` 0.17 signature (Ed25519 sign/verify): https://docs.rs/ring/0.17.14/ring/signature/index.html
- AIMEM (I-D expirado, rev 00): https://datatracker.ietf.org/doc/draft-vu-aimem-bundle/
- SAIHM (draft-03, ML-DSA-65): https://datatracker.ietf.org/doc/draft-saihm-memory-protocol/
