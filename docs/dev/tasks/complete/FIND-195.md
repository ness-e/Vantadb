---
title: "FIND-195: create-skill persiste el prompt sin redactar y copias transitorias de clave sin zeroizar"
kind: task
status: completed
description: "Completado = create-skill aplica la redacción on-write (VER-03) al prompt antes de persistirlo (test de masking con email + AWS key), las copias transitorias de clave se zeroizan y raw_key_bytes devuelve un holder que se limpia al dropear."
---

# FIND-195: create-skill persiste el prompt sin redactar y copias transitorias de clave sin zeroizar

## Metadata

- **Plan file:** [2026-12-15-backlog-codigo-workspace-3.md](../plans/2026-12-15-backlog-codigo-workspace-3.md) (Task 3, Wave 0)
- **Fuente:** plan file task 3 (fila `FIND-195` del lote 2026-12-15)
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Bug de privacidad + hardening criptográfico (Rust: `vanta-proxy` + core `src/crypto.rs`)
- **Turns estimados:** 8
- **Medición (re-ejecutada al cierre):**
  - `rg -n '"create-skill" =>|memory\.put' vanta-proxy/src/mem_command.rs` → `:142`, `:181` (pre-fix: `:135`, `:161`)
  - `rg -n 'impl<T: Zeroize> Drop' src/crypto.rs` → `:214`
  - `rg -n 'zeroize\(\)' src/crypto.rs` → impls `:175,181,216` + key paths `:743` (`Cipher::new`), `:765` (`from_env`), `:799` (`derive_namespace`), `:834` (`derive_kek`), `:1039` (legacy SHA-256 fallback), `:1066` (`derive_from_password`)
  - `cargo test -p vanta-proxy --lib mem_command` → **12 passed** (incluye `create_skill_redacts_prompt_before_persisting`, `create_skill_seals_original_only_when_masked` y `create_skill_persists_a_real_record`)
  - `cargo test -p vantadb --lib --features encryption crypto` → **77 passed** (incluye `zeroize_wipes_transient_key_material`)
  - `cargo test -p vanta-proxy --test icp02_privacy_demo` → 1 ignored (demo E2E, `#[ignore]` por diseño; sin cambios)
- **Creado:** 2026-12-15T00:00
- **last-synced:** 2026-12-15T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 (steps 1-3 abajo)

### Premisa re-definida (Paso 0, con evidencia)

La fila del plan se verificó contra el código real, mitad por mitad:

| Mitad | Premisa | Evidencia (pre-fix) |
|---|---|---|
| 1 — privacidad | `create-skill` persiste el prompt crudo | `vanta-proxy/src/mem_command.rs:146-150` arma `payload = {"session", "prompt": cmd.args}`, `:161` `memory.put(input)`; `execute` (`:118`) no recibe `Redactor`/`WriteGuard` y el call site `vanta-proxy/src/server.rs:418-422` tampoco los pasa. El path de turns sí redacta (`capture.rs:88-110`) |
| 2 — crypto | copias transitorias de clave sin wipe | `Cipher.raw_key/password` son `Zeroizing` (`src/crypto.rs:709,712`, Drop `:214-218`) y el DEK del registry también (`src/crypto/registry.rs:299`), pero `cipher_from_raw`, `derive_from_password` y `raw_key_bytes` dejaban copias en stack/heap sin zeroizar |

**Hallazgo extra durante la implementación (misma zona, mismo contrato):** además de los tres
puntos nombrados, `Cipher::new` (`k` stack), `Cipher::from_env` (`Vec` decodificado),
`derive_namespace`, `derive_kek` y el fallback legacy SHA-256 de `try_decrypt` también dejaban
copias transitorias. Se zeroízan todas las copias que el crate posee (ver Contrato).

**Límites conocidos (documentados, no deuda oculta):**
- `aes-gcm 0.11.1` no depende de `zeroize` (Cargo.lock: deps `aead/aes/cipher/ctr/ghash/polyval/universal-hash`), así que su copia interna de la clave expandida no se puede limpiar desde acá.
- `ring` mantiene internamente el `Prk`/`OKM` de HKDF en `derive_namespace`/`derive_kek`: se zeroiza la copia que el crate posee, no lo interno de la dependencia.
- `from_env` (`src/crypto.rs:760-762`): el `String` hex y la variable de entorno quedan en memoria del proceso (el propio módulo documenta que la master vive en memoria mientras la DB está abierta); se zeroiza el `Vec<u8>` decodificado.

El crate mantiene su wrapper local de `Zeroize` (ADR-0057 C-5) en vez de agregar una
dependencia nueva.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `mem_command::execute`: 1 call site de producción (`vanta-proxy/src/server.rs:418`) + 9 llamadas de test en `mem_command.rs` (ahora vía `GuardFixture`). `raw_key_bytes`: solo tests de `src/crypto.rs` en el repo |
| Callees | `Redactor::for_write` (`redact.rs:269`), `Envelope::seal` (`envelope.rs:196`), `memory.put`; en crypto: `cipher_from_raw`, `derive_from_password`, HKDF/PBKDF2 |
| Implicaciones | `execute` cambia de firma (parámetro `&WriteGuard<'_>`) → solo afecta al call site único + tests. `raw_key_bytes` cambia su retorno `[u8; 32]` → `Zeroizing<[u8; 32]>`: cambio de API pública en 0.x (rompe solo a un caller externo que asigne el retorno directo a `[u8; 32]`; `Deref` mantiene `*x` funcionando). `derive_namespace`/`derive_kek`/`derive_from_password` no cambian firma |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vanta-proxy/src/mem_command.rs`, `vanta-proxy/src/redact.rs`, `vanta-proxy/src/capture.rs`, `vanta-proxy/src/envelope.rs`, `vanta-proxy/tests/icp02_privacy_demo.rs`; regiones completas de `vanta-proxy/src/server.rs` (state + call site + capture guard) y `src/crypto.rs` (key material, `Cipher`, derivaciones, tests).
- **Archivos referenciados hacia dentro:** `server.rs` construye `Redactor`/`Envelope` (`:166-196`); `capture::turn_job` es el patrón canónico de guard; `src/crypto/registry.rs` usa `Cipher::derive_kek` y `Zeroizing<[u8; 32]>` para DEKs.
- **Archivos que referencian a los editados:** tests de `mem_command.rs` (9 llamadas), tests de `src/crypto.rs` (3 usos de `raw_key_bytes`), `capture.rs` (usa `WriteGuard`), `server.rs`.
- **Veredicto impacto:** **bajo-medio**. El riesgo real es (a) redactar el prompt pero no los args anidados / pasar el guard y ignorarlo (pre-mortem del plan), cubierto por el test de masking + assert de ausencia de valores crudos; (b) romper la firma de `execute` (call site único + compilación); (c) romper el descifrado legacy al zeroizar copias (cubierto por la suite crypto 77/77).
- **Fuera de scope (evidencia, no se toca):** la copia interna de `aes-gcm` (límite documentado arriba); el envelope del original queda deshabilitado por default (`EnvelopeConfig::default`).

## Contrato

1. **Mitad 1:** con `RedactConfig { enabled: true, mode: Mask }`, un `mem:create-skill` cuyo prompt contiene un email y una AWS key persiste en `proxy-skills` un payload con `[REDACTED_EMAIL]` y `[REDACTED_AWS_KEY]`, las etiquetas de `kinds` en `redacted`, **sin** los valores crudos; la respuesta tampoco ecoa los valores crudos. Con `[redact]` deshabilitado (default), el texto se persiste sin cambios (el test existente fija ese comportamiento).
2. **Envelope:** solo se sella el original si hubo masking (`write.masked`) y el envelope está activo — el mismo invariante de `capture::turn_job:103-110`. Nunca se persiste el original en claro como fallback.
3. **Mitad 2:** toda copia transitoria de clave que el crate posee se zeroiza tras usarse; `raw_key_bytes` devuelve `Zeroizing<[u8; 32]>` (se limpia al dropear). Hay un unit test del `Zeroize` local y de que los ciphers derivados siguen funcionando tras el wipe.

## Spec (SDD — decisiones por evidencia)

> Gate P/D: **no dispara**. El plan ya trae `Gate Result: ✅ DO`; no hay símbolo público de producto nuevo ni tool/endpoint nuevo. `raw_key_bytes` sí cambia su tipo de retorno (declarado en Blast Radius como cambio 0.x).

| # | Decisión | Opciones (+tradeoff) | Resuelto |
|---|----------|----------------------|----------|
| 1 | ¿Cómo recibe la política `execute`? | A: construir `Redactor` dentro de `mem_command` / B: recibir el `WriteGuard` ya compilado del server | ✅ **B** — una sola fuente de política (la misma `[redact]` del egress y del capture); A duplicaría la compilación por request |
| 2 | ¿Sellar el original en el envelope? | A: siempre / B: solo si `masked` / C: nunca | ✅ **B** — patrón probado de `turn_job`; con el envelope deshabilitado por default no se persiste original. A contradice el risk register («no sellar sin decisión»), C pierde la trazabilidad cuando el operador sí lo habilita |
| 3 | ¿Qué ecoa la respuesta? | A: `cmd.args` crudo / B: el texto redactado | ✅ **B** — la respuesta va a la conversación y al log del cliente; ecoar el crudo fugaba lo que la persistencia ya no guarda |
| 4 | ¿Cómo se arregla `raw_key_bytes`? | A: dejar la firma y documentar / B: devolver `Zeroizing<[u8; 32]>` / C: método nuevo + deprecar | ✅ **B** — A deja la deuda; C deja dos caminos para lo mismo. `Deref` preserva `*x` para los callers actuales |
| 5 | ¿Agregar la dependencia `zeroize`? | A: sí (Cargo.lock ya la trae transitiva) / B: no, wrapper local | ✅ **B** — ADR-0057 C-5 ya define el wrapper local con `black_box`; una dependencia nueva no aporta comportamiento |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. `[redact]` deshabilitado (default) → el payload persisted es idéntico al prompt original.
  2. Un turno nunca se bloquea ni se dropea por redacción (VER-03/D47): `create-skill` siempre guarda o devuelve error de storage, nunca error de redacción.
  3. El original pre-redacción solo se persiste dentro del envelope sealed (nunca en claro), salvo los dos casos de paridad con un turno: `mode = Log` (observa sin enmascarar) y texto sobre el scan cap (fail-open explícito, `redact.rs:272-284`).
  4. `Cipher` sigue siendo inmutable/estadeless: el wipe es sobre copias, no sobre el holder.
  5. Los formatos legacy de descifrado (`[nonce][ct+tag]`, PBKDF2-framed) siguen autenticando.
- **Comandos de verificación:** `cargo test -p vanta-proxy --lib mem_command` · `cargo test -p vanta-proxy --test icp02_privacy_demo` · `cargo test -p vantadb --lib --features encryption crypto` · `cargo clippy -p vanta-proxy --all-targets -- -D warnings` · `cargo clippy -p vantadb --features encryption --all-targets -- -D warnings` · `cargo fmt -p vanta-proxy -p vantadb -- --check`
- **Deuda pendiente:** la copia interna de clave de `aes-gcm 0.11.1` (dependencia sin `zeroize`) queda como límite documentado, a revisar si upstream la adopta.

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** **negativo** — elimina deuda existente (PII a disco sin redactar; copias de clave sin wipe). No introduce `unsafe`, no agrega dependencias, no agrega `unwrap` nuevos (los `expect` existentes son invariantes ya documentados).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅: `mem_command` 11/11 · crypto 77/77 · `icp02_privacy_demo` sin fallos (1 ignored por diseño) · clippy y fmt verdes en ambos crates |
| **Commit** | Commit atómico local en VantaDB (`develop`) vía `dev-tools/git-commit-isolated.ps1`, conventional `fix:`, sin `Co-Authored-By` |
| **Release** | N/A — sin cambio de versión ni publish |

## Herramientas necesarias

- Terminal Rust (`cargo test`, `cargo clippy`, `cargo fmt`), `rg`
- `campaign_verify_cmd` (MCP) para la verificación mecánica por step

**Skills cargadas (SDP):** `security-and-hardening` (superficie de PII + key material) · `test-driven-development` (RED observado antes del GREEN) · `source-driven-development` (semántica de `aes-gcm`/`zeroize` verificada contra Cargo.lock y el código) · `incremental-implementation` + `context-engineering` (embebidas en el prompt del worker) · `campaign-executor` (flujo PLAN→ACT→VERIFY) · `documentation-skill` (task file en `docs/`). Excluidas: skills de UI/frontend (sin UI en el scope).

## Investigation Notes

- `RedactConfig::default()` = `enabled: false, mode: Mask`; los patrones built-in maskan email → `[REDACTED_EMAIL]` y AWS key `AKIA...` → `[REDACTED_AWS_KEY]`.
- `Redactor::for_write` es fail-open sobre el cap de scan (`redact.rs:269-284`): un prompt gigante persiste sin escanear y sin envelope, igual que un turno.
- `Envelope::seal` devuelve `None` cuando el envelope está inactivo (`envelope.rs:196-197`): el caller conserva solo la copia redactada.
- El `mem:` reply actual (`:163-164` pre-fix) ecoaba `cmd.args`; ahora ecoa `write.text`.
- `impl<T: Zeroize> Drop for Zeroizing<T>` (`src/crypto.rs:214`) usa el trait local; el `Deref` (`:206-212`) es lo que mantiene compatibles los callers de `raw_key_bytes`.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — el core del cambio: PII a disco sin redactar (mitad 1) y key material residual en memoria (mitad 2). Sin input nuevo de usuario, sin auth nueva, sin dependencias nuevas.
- [x] **PERFORMANCE** — no aplica: una regex scan por `create-skill` (mismo costo que un turno capturado) y unos memsets en paths de apertura/derivación. Sin bench.

## Steps

### Step 1: RED — test de masking del prompt persistido
- **Archivos:** `vanta-proxy/src/mem_command.rs`
- **Acción:** nuevo `create_skill_redacts_prompt_before_persisting` con `RedactConfig { enabled: true, mode: Mask }`, email + AWS key en el prompt, asserts sobre reply y payload persistido (placeholders presentes, crudos ausentes, `redacted` presente). `GuardFixture` (redactor + envelope + `guard()`) reemplaza la construcción repetida en los tests existentes.
- **Verify:** RED observado con el payload crudo restaurado a propósito: `test mem_command::tests::create_skill_redacts_prompt_before_persisting ... FAILED` en `mem_command.rs:498:9` («reply must not echo the raw email»); GREEN tras restaurar el fix: 11/11.
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — guard aplicado en `execute` + wiring del call site
- **Archivos:** `vanta-proxy/src/mem_command.rs`, `vanta-proxy/src/server.rs`
- **Acción:** `execute(..., guard: &WriteGuard<'_>)`; `let write = guard.redactor.for_write(&cmd.args)`; payload con `write.text`; `redacted` = `write.kinds` si el redactor está habilitado; `Envelope::seal(SKILLS_NAMESPACE, &cmd.args)` solo si `write.masked`; reply con `write.text`; el call site único (`server.rs:418-427`) arma el `WriteGuard` con `self.redactor`/`self.envelope`.
- **Verify:** `cargo test -p vanta-proxy --lib mem_command` → **11 passed**; `cargo test -p vanta-proxy --test icp02_privacy_demo` → ok (1 ignored por diseño).
- **Estado:** ✅ COMPLETED

### Step 3: GREEN crypto — zeroizar copias transitorias + holder en `raw_key_bytes`
- **Archivos:** `src/crypto.rs`
- **Acción:** `key.zeroize()` tras copiar en `derive_namespace`, `derive_kek`, `derive_from_password`, `Cipher::new`, `from_env` y el fallback legacy de `try_decrypt`; `raw_key_bytes` devuelve `Zeroizing<[u8; 32]>`; unit test `zeroize_wipes_transient_key_material` (wipe de `[u8; 32]`/`Vec<u8>`, `Debug` redactado del holder y ciphers derivados funcionales tras el wipe); tests existentes de `raw_key_bytes` adaptados con `*`.
- **Verify:** `cargo test -p vantadb --lib --features encryption crypto` → **77 passed**.
- **Estado:** ✅ COMPLETED

### Step 4: VERIFY + cierre
- **Archivos:** scope completo
- **Acción:** fmt/clippy de ambos crates + suites enfocadas + `campaign_verify_cmd` + `/cleanCA` del scope + OCR review + review `vanta-review` (agente distinto, P2-01) + commit local.
- **Verify (evidencia):**
  - `cargo fmt -p vanta-proxy -p vantadb -- --check` → exit 0
  - `cargo clippy -p vanta-proxy --all-targets -- -D warnings` → exit 0
  - `cargo clippy -p vantadb --features encryption --all-targets -- -D warnings` → exit 0
  - `cargo test -p vanta-proxy --lib mem_command` → 12 passed · `cargo test -p vanta-proxy --lib` → 193 passed · `cargo test -p vantadb --lib --features encryption crypto` → 77 passed · `icp02_privacy_demo` → 1 ignored
  - `campaign_verify_cmd` (MCP) → `{passed:false, exitCode:-1, stdout:"", stderr:""}` sin output (bug conocido del harness: FIND-173 / `spawnError:false`); el mismo comando por shell pasó (declarado, no oculto)
  - `node scripts/docs/check-links.mjs` → exit 0 (0 broken markdown) · `node scripts/docs/check-docs.mjs` → exit 1 **solo** por `missingFrontmatter` en `docs/dev/tasks/complete/FIND-173.md` (archivo de otro carril, prohibido tocar); `FIND-195.md` tiene frontmatter válido y no aparece en los gating
  - `pwsh dev-tools/ocr-review.ps1` → spec de delegación generado (exit 0); reglas Rust de OCR aplicadas al diff en la auditoría de abajo
- **Estado:** ✅ COMPLETED

## Auditoría cleanCA (scope: los 3 archivos de código)

> Ejecutada al cierre. El roster de perspectivas se aplicó **inline** (declarado); sin runtime de 11 subagentes para un scope de 3 archivos. Cruce mínimo audit+review: sin hallazgos 🔴/🟡 de seguridad que lo requieran; el 🟡 listado se acepta como deuda declarada.

| # | Regla | Hallazgo | Severidad | Estado |
|---|-------|----------|-----------|--------|
| 1 | F2 (args ≤3) | `mem_command::execute` pasa a 4 parámetros (`memory`, `session_key`, `cmd`, `guard`). Pre-existente con 3; el fix exige el 4º. Agrupar en context struct hoy sería más código para 1 call site | 🟡 | Aceptado (declarado, no fixeado) |
| 2 | G1 (duplicación) | El literal `WriteGuard { redactor, envelope }` aparece 2 veces en `server.rs` (capture + mem_command) → candidato `ServerState::write_guard()` | 🟢 | Sugerencia (no aplicada: 2 ocurrencias) |

- **Veredicto cleanCA:** **PASS** con 1 🟡 aceptado. Sin 🔴 (sin `unwrap` nuevos en producción, sin violación de dependency rule, sin ciclos, nombres intent-revealing, tests FIRST/AAA). Saldo de deuda neto negativo (ver §Deuda técnica).

## Dependencias

- Ninguna (Wave 0).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (contexto distinto al implementador). **Fallback declarado:** el pin del revisor agotó cuota («Free usage limit reached») en el primer lanzamiento; se relanzó **una sola vez** con el modelo de la sesión orquestadora (`opencode-go/subq-savant-1.4-free`), como manda el protocolo de fallback de AGENTS.md. Veredicto con el mismo modelo del ejecutor → se declara **review no independiente por modelo**; el dictamen se apoya en evidencia re-ejecutable (comandos) y el owner decide si exige una segunda revisión humana/distinta antes de mergear a main.
- **Premisa (H-07):** **CONFIRMADA** por el revisor, re-ejecutando las mediciones: `:142`/`:181`, Drop `:214`, zeroize `:743,765,799,834,1039,1066`, 11/11 → 12/12 mem_command, 77/77 crypto, 192/192 → 193/193 lib del proxy, clippy/fmt exit 0, `check-links` 0, `check-docs` 1 solo por `missingFrontmatter` de `FIND-173.md` (otro carril).
- **Contrato:** 1 ✅ (`mem_command.rs:149,155-162,184` + tests), 2 ✅ (`:170-180`: seal solo bajo `write.masked`; con envelope inactivo devuelve `None` → nunca original en claro como fallback), 3 ✅ (`crypto.rs:847-856` + test).
- **Veredicto:** ✅ **APPROVE** (ronda 1) con 6 opcionales y 2 nits; sin Critical ni Required.
- **Opcionales aplicados:**
  - **O1** (envelope activo sin test dedicado): nuevo `create_skill_seals_original_only_when_masked` con `GuardFixture::with_active_envelope` (master real) — «sin máscara → sin `original_envelope`» / «con máscara → el blob abre al original». **Mutación verificada:** cambiando `if write.masked` por `if true` el test **falla** («exactly the masked record carries an envelope»); restaurado.
  - **O2** (asserts débiles): el test de masking ahora exige placeholders en el reply y las etiquetas `email` + `aws_key` parseadas del array `redacted`.
  - **O4** (invariante 3 absoluto): matizado con los casos de paridad (`mode=Log`, scan cap).
  - **O3/O6** (copias residuales de `from_env` y de `ring`): declaradas en «límites conocidos».
- **Opcionales no aplicados:** **O5** (el test de zeroize no puede detectar una regresión de cada wipe de producción — es inobservable sin `unsafe`; el contrato pide el unit test del primitivo, que existe).
- **Nits:** el de la línea del assert RED (`:498`) **no aplica**: el assert está hoy en `mem_command.rs:498`, la misma línea del output RED. El `if` anidado sí se corrigió: ahora espeja `turn_job` (`let original_envelope = if write.masked { … } else { None }`).
- **Delegación cleanCA:** roster aplicado inline (declarado en §Auditoría cleanCA); sin hallazgos 🔴.

## Notas

- **`NOTICED BUT NOT TOUCHING:`** `aes-gcm` mantiene una copia interna de la clave expandida que no se puede zeroizar desde el consumidor (dependencia sin `zeroize`) → límite documentado, no deuda oculta.
- **`ponytail:`** se reusa el wrapper local de `Zeroize` (ADR-0057 C-5) en vez de agregar la dependencia `zeroize`, que ya es transitiva pero no aporta nada al contrato.
