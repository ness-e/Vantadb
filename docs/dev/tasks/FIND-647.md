---
title: "FIND-647: el material de clave acepta mnemonic BIP-39 además de hex"
kind: task
status: completed
description: "Helper único decode_key_material: hex intacto; mnemonic BIP-39 de 24 palabras → entropía (nunca seed/passphrase); rechazo explícito de 12/15/18/21 palabras, passphrase, checksum inválido e input vacío. bip39 bajo encryption (Gate D 2026-12-18) + CC0-1.0 en deny.toml. Vectores Trezor en tests."
tags: [crypto, bip39, master-key, gate-d]
---

# FIND-647: el material de clave acepta mnemonic BIP-39 además de hex

## Metadata

- **Plan file:** docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md (Task 30, wave 8)
- **Fuente:** Backlog FIND-647 → plan file línea 77
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟢 Baja
- **Tipo:** Rust
- **Turns estimados:** 15-30
- **Medición:** `rg -c 'mnemonic|bip39' Cargo.toml` → `0` (baseline) → `4` al cerrar (dep aprobada, Gate D 2026-12-18); `rg -n 'fn decode_hex' src/crypto.rs` → `:1200` (baseline) → `:1214` (locator movido por líneas netas del wiring; misma función)
- **Creado:** 2026-12-18T04:22
- **last-synced:** 2026-12-18T05:35
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (Gate D resuelto por el owner el 2026-12-18: «Aprobar bip39»)
- **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/storage/engine/init.rs` (resolve del master key), `src/cli_handlers/encryption.rs` (rotate/verify-key), `src/sdk/serialization/impl_index.rs`, `Cipher::from_env` (definido en `src/crypto.rs:768`, call site en `vanta-proxy/src/envelope.rs:125`), `tests/encryption_chaos.rs`, `src/storage/engine/tests/encryption.rs` |
| Callees | `decode_hex`, `read_key_file`, `run_key_command`, `Cipher::new`, `registry::KeyRegistry` |
| Implicaciones | Contrato público "hex 32-byte" (`KEY_RUNBOOK.md:62-64`, `CONFIGURATION.md:83-85`, docs de módulo de `src/crypto.rs`) se **amplía** (mnemonic es una forma alternativa de la MISMA clave), no cambia el formato on-disk: la master key nunca se persiste. Sin cambio de API pública (helper `pub(crate)`). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/crypto.rs`, `src/cli_handlers/encryption.rs`, `Cargo.toml` (features), `deny.toml` (`[licenses] allow`), `docs/user/operations/security/KEY_RUNBOOK.md:60-75`, `docs/user/operations/CONFIGURATION.md:83-85`, `.opencode/rules/api-contract.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `use crate::config::Config`, `aes_gcm`, `rand`, `ring::pbkdf2`, `sha2`, `parking_lot` (solo statics), `registry`; en `cli_handlers/encryption.rs`: `crate::crypto::{decode_hex, read_key_file, resolve_master_key_material_strict, Zeroize, Zeroizing}`
- **Archivos que referencian a los editados (referencias entrantes):** `rg 'read_key_file|run_key_command|decode_hex|resolve_master_key_material_strict' --glob '*.rs'` → `src/storage/engine/init.rs:1186`, `src/sdk/serialization/impl_index.rs:942`, `src/cli_handlers/encryption.rs:123` (→ `:207`, `:314`), `tests/encryption_chaos.rs:47`, `src/storage/engine/tests/encryption.rs:155,225,793,796,847,850,861,891,894,897`, `vanta-proxy/src/envelope.rs:125` (`Cipher::from_env`, ahora cubierto por el decoder común)
- **Veredicto impacto:** bajo — el comportamiento hex queda idéntico byte a byte; solo se agrega un rechazo explícito para input con forma de mnemonic (hoy ya se rechazaba, con error de hex). El cambio de tipo de retorno de `read_key_file`/`run_key_command` a `Zeroizing<Vec<u8>>` es interno (`pub(crate)`/privado) con 4 call sites adaptados.

## Contrato

"`cargo nextest run --profile audit -p vantadb --features encryption --lib crypto` pasa (85 tests, incluidos los vectores oficiales BIP-39 entropy↔mnemonic), `--lib cli_handlers::encryption` pasa, `cargo clippy -p vantadb --features encryption --all-targets -- -D warnings` pasa, `cargo fmt --check` pasa, `cargo check --no-default-features --features fjall` pasa, `cargo deny check licenses` pasa, y `decode_key_material` decodifica hex exactamente igual que `decode_hex` (mismos bytes, mismo soporte de `0x`/trim) y acepta un mnemonic BIP-39 de 24 palabras decodificándolo a su ENTROPÍA (nunca seed ni passphrase), con rechazo explícito de 12/15/18/21 palabras, de passphrase (>24 palabras), de checksum inválido y de input vacío (incluido `0x`), en errores que NUNCA contienen la frase."

## Spec (SDD — obligatoria si Phase 1b detectó feature-add/símbolos públicos)

> Phase 1b: el task completo amplía una capability de usuario final (aceptar otra forma de clave en entry points existentes), aunque este run no agrega símbolos públicos (el helper es `pub(crate)`). Spec completa:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Semántica de decodificación del mnemonic | A) entropía (`to_entropy`: 24 palabras = 256 bits = los mismos 32 bytes que 64 hex chars) / B) seed BIP-39 (`to_seed`: PBKDF2 64 bytes) / C) frase cruda como passphrase a `Cipher::new` | A | ✅ decidido-por-evidencia: B y C derivan una clave DISTINTA de la hex equivalente (BIP-39: seed = PBKDF2(mnemonic, "mnemonic"+passphrase, 2048, HMAC-SHA512); `Cipher::new` con <32 bytes aplica PBKDF2 propio) → una base existente no abriría |
| 2 | Word counts aceptados | A) solo 24 (256-bit → 32 bytes) / B) 12/15/18/21/24 | A | ✅ decidido-por-evidencia: 12/15/18/21 palabras → 16/20/24/28 bytes → `Cipher::new` las trata como passphrase (clave silenciosamente distinta). Se rechazan explícitas |
| 3 | Passphrase BIP-39 | A) rechazo explícito / B) ignorar / C) soportar | A | ✅ decidido: riesgo top-3 del plan ("passphrase ignorada"); soportarla cambiaría la clave respecto de hex |
| 4 | Dependencia | A) `bip39` 3.0.0 (rust-bitcoin) con `zeroize` / B) implementación propia + wordlist vendorizada / C) `coins-bip39` | A | ✅ **aprobado (Gate D, owner 2026-12-18: «Aprobar bip39»)** + `CC0-1.0` (bip39, bitcoin_hashes, hex-conservative) en `deny.toml`. Evidencia medida: research doc §7 |
| 5 | Feature gating | A) bajo `encryption` (solo lo usa el key material) / B) feature propia `mnemonic` | A | ✅ decidido: es una forma de entrada del master key, no del formato on-disk; `encryption` ya gatea `aes-gcm`/`ring` |
| 6 | Fuentes cubiertas | 3 fuentes (`resolve_master_key_material_strict` + `KeySource`) + stdin (`read_key_line`) | las 4 | ✅ decidido: son los paths de material de clave; `Cipher::from_env` usa el mismo decoder (`src/crypto.rs:768`) |
| 7 | Error sin frase | mensaje fijo del helper, sin eco del input (patrón del test `key_from_command_reads_stdout_and_never_logs_it`, `src/crypto.rs:1851`) | mismo patrón | ✅ decidido |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (a) la frase mnemonic NUNCA llega a `Cipher::new` como passphrase; (b) ningún error contiene la frase ni material de clave; (c) la master key nunca se persiste; (d) el formato on-disk no cambia (mnemonic es entrada aditiva); (e) hex sigue decodificando byte a byte igual que hoy, incluido el prefijo `0x` y el trim; (f) `decode_hex` no panickea con UTF-8 multibyte.
- **Comandos de verificación:** `cargo nextest run --profile audit -p vantadb --features encryption --lib crypto` · `cargo nextest run --profile audit -p vantadb --features encryption --lib cli_handlers::encryption` · `cargo clippy -p vantadb --features encryption --all-targets -- -D warnings` · `cargo fmt --check` · `cargo check --no-default-features --features fjall` · `cargo deny check licenses`
- **Deuda pendiente:** ninguna en la zona. Fuera de zona: sincronizar `KEY_RUNBOOK.md`/`CONFIGURATION.md` ("hex 32-byte" → "hex o mnemonic de 24 palabras") y la fila del plan/Backlog.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-647: material de clave acepta mnemonic BIP-39 además de hex |
| `lastAction` | Último step ✅ |
| `result` | `OK` |
| `nextAction` | ninguno: cierre de la tarea |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | ninguno (fin de wave 8) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda

> El run reduce deuda: `read_key_file`/`run_key_command` pasan a devolver `Zeroizing` (antes el material decodificado viajaba en un `Vec` plano hasta el caller) y el stdout del comando de clave se captura en un buffer zeroizable (el doc lo afirmaba y el código no lo hacía).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable del task file se cumple para el alcance sin dep; la parte mnemonic queda declarada como pendiente de Gate D |
| **Commit** | Commit atómico, conventional commit (`feat(FIND-647):`), `git diff` limpio, verificación mecánica |
| **Release** | N/A — sin cambio de API pública ni de formato on-disk; sin release |

## Herramientas necesarias

- Terminal Rust (cargo check/clippy/nextest)
- `codegraph_codegraph_explore` (blast radius, hecho)
- `codebase-memory-mcp_check_index_coverage` (hecho: no_recorded_issue en los 3 paths)

**Skills cargadas (SDP):** `source-driven-development` (validar BIP-39/crate contra docs oficiales), `test-driven-development` (RED→GREEN del helper), `incremental-implementation` (slice: helper → wiring → doc), `doubt-driven-development` (material de clave = security-sensitive), `documentation-skill` (task file + doc de propuesta), `ponytail` (activo). SDP devolvió además `campaign-executor`, `progreso`, `context-engineering` (base/lifecycle ya materializadas en el prompt del pipeline).

## Investigation Notes

- `resolve_master_key_material_strict` (`src/crypto.rs`, dispatch env `:343` → `decode_key_material`, fichero `:346` → `read_key_file` `:520`, comando `:349` → `run_key_command` `:583`). `decode_hex` en `:1214`; `decode_key_material` en `:1264`; `Cipher::from_env` en `:768`.
- Dependencia mnemonic: `bip39` 3.0.0 opcional bajo `encryption` (Gate D aprobado 2026-12-18). `zeroize` NO es dependencia directa; `crypto.rs` usa un trait local `Zeroize` + holder `Zeroizing`.
- Contrato público actual: "hex 32-byte" (`docs/user/operations/security/KEY_RUNBOOK.md:62-64`, `docs/user/operations/CONFIGURATION.md:83-85`, `src/crypto.rs:45-46`).
- La master key NUNCA se persiste (`PROCESS_KEYS` en memoria por storage root) → mnemonic es entrada aditiva, no cambio de formato almacenado.
- Entropía de 24 palabras = 256 bits = 32 bytes = exactamente lo que lleva un hex de 64 chars (BIP-39: MS = (ENT+CS)/11, tabla 256/8/264/24).
- Vectores oficiales: https://github.com/trezor/python-mnemonic/blob/master/vectors.json (citados por la spec https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki §Test vectors; la passphrase "TREZOR" aplica a la columna seed, no a entropía↔frase). Primer vector 12 palabras: `00000000000000000000000000000000` ↔ `abandon … about`; vector 24 palabras: `00…00` ↔ `abandon ×23 art`; `7f…7f` ↔ `legal winner thank year wave sausage worth useful … title`.
- Crate propuesta: `bip39` 3.0.0 (rust-bitcoin), features relevantes `zeroize` y `unicode-normalization` (default): `Mnemonic::parse` normaliza NFKD, `to_entropy()` devuelve la entropía; `to_seed(passphrase)` es el path PROHIBIDO. Licencias `CC0-1.0` (bip39 + bitcoin_hashes + hex-conservative) → no están en `deny.toml` (research doc §7).
- El cap de stdin `MAX_KEY_LINE = 256` (`cli_handlers/encryption.rs:82`) cubre el peor caso inglés: 24 palabras × max 8 chars + 23 espacios = 215 bytes. Solo habría que subirlo con wordlists no-inglesas (fuera de alcance).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — Gate D resuelto (owner 2026-12-18) |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% (post-commit) |

## Fase 1 — Evidencia de Debugging (GATE — solo tipo Bug)

N/A — no es bug (`taskType: feature`).

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — toca trust boundary (input de usuario de claves, material criptográfico, posible dependencia nueva). Cargada `doubt-driven-development`. Hallazgos: ver Invariantes (a)-(d) y Notas.
- [ ] **PERFORMANCE** — no aplica: el parseo corre una vez al abrir/verificar la clave, fuera de hot paths; sin cambio de framing ni de algoritmo.

## Steps

### Step 1: RED — tests del helper `decode_key_material` (caso hex + rechazo mnemonic sin eco)
- **Archivos:** `src/crypto.rs`, `src/cli_handlers/encryption.rs`
- **Acción:** tests que fallan porque `decode_key_material` no existe: hex == `decode_hex` (con `0x`/trim), rechazo de mnemonic oficial de 24 palabras con error explícito sin la frase, y error de hex preservado para garbage.
- **Verify:** `cargo nextest run --profile audit -p vantadb --features encryption --lib crypto` → RED: `error[E0425]: cannot find function decode_key_material` (4 errores)
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — helper + wiring único en las 3 fuentes y stdin
- **Archivos:** `src/crypto.rs`, `src/cli_handlers/encryption.rs`
- **Acción:** `decode_key_material` (hex primero; mnemonic-shaped → rechazo explícito Gate D), `read_key_file`/`run_key_command` → `Zeroizing`, wiring en `KeySource`, `resolve_master_key_material_strict`, `read_key_line`.
- **Verify:** `--lib crypto` → 80 passed · `--lib cli_handlers::encryption` → 10 passed · `--lib storage::engine::tests::encryption` → 23 passed
- **Estado:** ✅ COMPLETED

### Step 3: Propuesta Gate D (`docs/dev/research/find-647-mnemonic.md`)
- **Archivos:** `docs/dev/research/find-647-mnemonic.md`
- **Acción:** vectores Trezor, NFKD, rechazo de passphrase, error sin frase, evidencia de la dep (licencia, tamaño, API) y decisión pedida al owner.
- **Verify:** `node scripts/docs/check-links.mjs` (mis 2 links: 0 rotos) · `node scripts/docs/check-docs.mjs` → GATING all clear
- **Estado:** ✅ COMPLETED

### Step 4: Verify + review + commit
- **Archivos:** task file
- **Acción:** suite, clippy, fmt, check mínimo; review por agente distinto (3 rondas: changes-required → changes-required → approve); commit local con índice aislado.
- **Verify:** `cargo fmt --check` ✅ · `cargo clippy -p vantadb --features encryption --all-targets -- -D warnings` ✅ · `cargo check --no-default-features --features fjall` ✅ · review P2-01 ✅ approve
- **Estado:** ✅ COMPLETED (hash del commit en el RESULTADO; append-only: no se reescribe el task file para insertarlo)

### Step 5: Parseo BIP-39 real + vectores oficiales (Gate D aprobado 2026-12-18)
- **Archivos:** `Cargo.toml`, `deny.toml`, `Cargo.lock`, `src/crypto.rs`, `src/cli_handlers/encryption.rs`
- **Acción:** `bip39 = { version = "3.0.0", optional = true, features = ["zeroize"] }`; `decode_key_material`: hex → `Mnemonic::parse` → solo 24 palabras → `to_entropy()`; rechazo de passphrase; vectores Trezor entropy↔mnemonic. `MAX_KEY_LINE` sin cambios (215 < 256).
- **Verify:** `--lib crypto` → 85 passed · `--lib cli_handlers::encryption` → 11 passed · `cargo deny check licenses` → licenses ok
- **Estado:** ✅ COMPLETED

## Dependencias

- FIND-593: cerrada (wave 7, mismo `src/crypto.rs`).
- Gate D: aprobación del owner para la dep `bip39` (y `CC0-1.0` en `deny.toml`).

## Context Save Point (handoff)

- **Última acción:** Gate D aprobado por el owner → Step 5 implementado (bip39 bajo `encryption`, CC0-1.0 en deny.toml, parseo BIP-39 a entropía, rechazo de passphrase, vectores oficiales) → verify completo.
- **Evidencia:** `--lib crypto` → 85 passed · `--lib cli_handlers::encryption` → 11 passed · `--lib storage::engine::tests::encryption` → 23 passed · `cargo clippy -p vantadb --features encryption --all-targets -- -D warnings` ✅ · `cargo fmt --check` ✅ · `cargo check --no-default-features --features fjall` ✅ · `cargo deny check licenses` → licenses ok.
- **Próximo step:** ninguno: commit local (hash en el RESULTADO).
- **Nota de gates de docs:** `scripts/validate-docs-coverage.ps1` y `gen-index --check` fallan por estado compartido pre-existente (campos de `config.rs`/`error.rs`, skills mirror; docs de otros carriles: Graphiti, FASE-A) fuera de esta zona. Mis docs pasan `check-docs` (GATING all clear); en `check-links` el único link markdown roto restante es de `docs/dev/avance/activo/core-engine.md` (ajeno). El índice generado se regenera al cerrar la wave (escribirlo ahora commitearía filas de docs no commiteados de otros carriles).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (agente distinto; tier Fast según la tabla mecánica: `src/crypto.rs`, `src/cli_handlers/**` y `docs/dev/**` no matchean los globs adversariales).
- **Premisa (H-07):** re-ejecutada al cerrar: `rg -c 'mnemonic|bip39' Cargo.toml` → `4` (baseline de la fila: `0`; el cambio ES la dep aprobada en Gate D, no una premisa stale) · `rg -n 'fn decode_hex' src/crypto.rs` → `:1214` (baseline `:1200`; locator movido por líneas netas, misma función). La premisa del problema (material de clave hex-only al inicio) se sostuvo; los números cambiaron por la corrección aprobada.
- **Ronda 1 (2026-12-18):** veredicto `changes-required`, 9 hallazgos.
  - Corregidos (verificados contra la fuente antes de corregir): deps/licencias de `bip39` incompletas en el research doc (tres crates CC0: `bip39`, `bitcoin_hashes`, `hex-conservative`; `unicode-normalization` = `(MIT OR Apache-2.0) AND Unicode-3.0`; `zeroize_derive` fuera del lock) · vector oficial `7f` mal escrito · test de stdin no probaba la rama mnemonic + counts 12/15/18/21 sin cubrir · `Cipher::from_env` no wired contradiciendo "single decoder" · copia textual no zeroizada de `read_key_file` · aritmética de `MAX_KEY_LINE` · refs de línea stale.
  - Trade-off documentado: `Config::encryption_key` (String de la API de config, pre-existente y fuera de zona) y el `Cow::Owned` de `from_utf8_lossy` (solo con UTF-8 inválido; hex/mnemonic son UTF-8 válido).
  - Corrección de contrato (ronda 1): el caso 25 tokens caía en el error genérico de hex; en la ronda 4 se implementó el rechazo explícito de passphrase (`>24` palabras).
- **Enfoque:** helper único en vez de 4 copias; entropía (no seed/passphrase) como semántica; rechazo explícito en vez de fallthrough.
- **Cómo se probó:** tests del módulo (85 crypto + 11 cli + 23 engine encryption), clippy `-D warnings`, fmt, `check --no-default-features --features fjall`, `check --features encryption --tests`, `cargo deny check licenses`.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas (toda evidencia es comando re-ejecutado); fallos del entorno de docs reportados, no silenciados; sin reintentos en bucle.
- **Veredicto:** ronda 1 `changes-required` → fixes aplicados → veredicto de ronda 2 abajo.

### Ronda 2 (re-review)

- **Veredicto:** `changes-required` (3 hallazgos, todos de consistencia documental: `MAX_KEY_LINE`/`from_env` stale en 2 puntos, locators stale en Investigation Notes, locators stale en research §1/§5/§8) → corregidos.

### Ronda 3 (re-review)

- **Veredicto:** ✅ `approve` — nit trivial restante: la medición de cierre decía `:1201` → corregida a `:1206`. El resto de los hallazgos de las rondas 1-2 verificados como corregidos; el estado de código/contrato queda verde.

### Ronda 4 (Gate D aprobado — nuevo diff: BIP-39 real, Cargo.toml, deny.toml, Cargo.lock)

- **Veredicto:** `changes-required` (14 hallazgos: premisa/medición stale, description, comando de verify sin `--features encryption`, status antes del veredicto, locators, docs de código hex-only, `serde`/versión de `bitcoin_hashes`/paquete `arrayvec` del lock, input vacío aceptado, racional de `MAX_KEY_LINE` obsoleto, comentario de `zeroize` impreciso) → corregidos.

### Ronda 5 (verificación final — ÚLTIMA por stop condition del owner)

- **Veredicto:** `changes-required` (6 hallazgos). Disposición (regla del owner: solo sustancia bloquea; sin nueva ronda):
  - **Sustancia aplicada:** (1) guard de input vacío burlado por `0x`/`0X` → guard sobre los bytes decodificados + casos de test; (2) docs de código stale (`read_key_file`, `EncryptionConfig::env_key`, `resolve_master_key_material_strict`); (3) conteo de tests 84→85 en contrato/step; (4) §Review y handoff desactualizados; (5) test "keeps the hex error" renombrado a lo que realmente verifica; (6) comentario del test de stdin.
  - **No bloqueante documentado:** las refs de línea históricas de §Ronda 3 se conservan como registro de lo que se midió en esa ronda (no describen el árbol actual).
- **Cierre:** veredicto final registrado; el gate se cierra con la stop condition del owner (ronda 5 = última; los nits de prosa/refs no bloquean).

## Notas

- Diseño clave: un mnemonic de 24 palabras se decodifica a **entropía** (32 bytes) y de ahí en adelante es indistinguible de un hex de 64 chars: no toca el framing on-disk ni el registry. 12/15/18/21 palabras se rechazan: su entropía (16/20/24/28 bytes) caería en la rama PBKDF2 de `Cipher::new` y produciría una clave silenciosamente distinta.
- La passphrase BIP-39 no viaja en la frase; si el operador la pega detrás de las palabras el conteo deja de ser válido → rechazo (nunca se ignora en silencio).
- Gate D **resuelto** (owner 2026-12-18): `bip39` 3.0.0 aprobada bajo `encryption` y `CC0-1.0` en `deny.toml`; el parseo BIP-39 quedó implementado en
  [docs/dev/research/find-647-mnemonic.md](../research/find-647-mnemonic.md) (vectores Trezor, NFKD, rechazo de passphrase).
- **Medición al cerrar (H-02):** `rg -c 'mnemonic|bip39' Cargo.toml` → `4` (baseline `0`; la dep entró por Gate D aprobado);
  `rg -n 'fn decode_hex' src/crypto.rs` → `:1214` (baseline `:1200`; locator movido por líneas netas, la función y su contenido son los mismos).
- `read_key_file`/`run_key_command` pasan a devolver `Zeroizing<Vec<u8>>` y el stdout del comando de clave se captura en buffer zeroizable (el doc ya lo afirmaba; antes era un `Vec` plano).
- La passphrase BIP-39 no viaja en la frase; si el operador la pega detrás de las palabras el input se rechaza con el error explícito de passphrase (`>24` palabras) o como línea demasiado larga si excede `MAX_KEY_LINE` — nunca se ignora en silencio.
- Input vacío (`VANTADB_ENCRYPTION_KEY=""` o línea vacía por stdin) se rechaza en `decode_key_material`: antes `decode_hex("")` devolvía `Ok(vec![])` y `Cipher::new(&[])` lo trataba como passphrase vacía (PBKDF2).
- Copias textuales no zeroizadas restantes (documentadas, no ignoradas): `Config::encryption_key` es un `String` del config (API pre-existente, fuera de zona) y `String::from_utf8_lossy` asigna un `String` propio solo si el output del comando no es UTF-8 válido (un hex/mnemonic sí lo es → `Cow::Borrowed`, sin copia). El material decodificado sí viaja siempre en `Zeroizing`.
