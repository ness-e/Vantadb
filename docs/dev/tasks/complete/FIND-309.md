---
title: "FIND-309: firma del export — propuesta de esquema y gestión de clave para Gate D"
kind: task
status: completed
description: "Propuesta escrita para Gate D (vanta-audit): opciones de firma del manifest de export (HMAC-SHA256 con clave del engine, Ed25519 con keypair del caller, COSE_Sign1/ML-DSA), custodia de la clave, formato del campo, payload canónico, semántica de verificación y compat de exports viejos. No implementa: cero cambios en src/."
tags: [export, signature, gate-d, research]
---

# FIND-309: firma del export — propuesta de esquema y gestión de clave para Gate D

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 23, wave 5)
- **Fuente:** `docs/dev/Backlog.md:189` (MEMG-15 restante, decisión vanta-audit)
- **Esfuerzo:** 🟡 1d (appetite de la fila; tipo Docs)
- **Prioridad:** 🟡 Media
- **Tipo:** Docs (research proposal)
- **Turns estimados:** 6
- **Medición:** `rg -n 'no engine key and no digital signature' src/sdk/serialization/impl_export.rs` → `:34`; `rg -i 'ed25519|ML-DSA|dalek' src Cargo.lock | Measure-Object` → `0`
- **Creado:** 2026-12-17T23:01
- **last-synced:** 2026-12-17T23:12
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (el Paso 0 del plan resolvió el estado medido; la elección es de Gate D, no una incógnita de esta tarea)
- **Pendientes (downhill):** 7 steps (0 restantes al cerrar)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `vantadb-python/src/lib.rs:2104` + `convert.rs:617` · `vantadb/native/src/lib.rs:1732-1745` · `vantadb-mcp/src/handlers/tools.rs:1099,3603-3633` · CLI (`tests/cli_tests.rs:495`) · `docs/api/MEMORY_INTERCHANGE_FORMAT.md:100-132` |
| Callees | `serde_json` (manifest), `sha2` (digest), `crate::attestation::hex_lower`, `src/crypto.rs` (master key, solo si la opción elegida la usa) |
| Implicaciones | Esta corrida solo agrega docs. El diseño propuesto tocaría: contrato público del manifest, strings de `status`, 5 superficies de consumidores, `limits` y posiblemente `Cargo.toml` (feature/dep). Ninguna de esas ediciones se hace acá. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/serialization/impl_export.rs` (1154 L) · `docs/api/MEMORY_INTERCHANGE_FORMAT.md` (secciones 95-139, 283-322) · `.opencode/rules/api-contract.md` · `.opencode/rules/durability.md` · `.opencode/references/definition-of-done.md`
- **Archivos leídos (secciones):** `src/sdk/types/record.rs:700-819` · `src/attestation.rs:780-899,1590-1641` · `src/crypto.rs:1-80,215-364,800-859` · `src/text_index.rs:100-219` · `src/sdk/importers/aimem.rs:1-60` · `Cargo.toml:155-244`
- **Archivos referenciados hacia dentro (imports/dependencias):** `impl_export.rs` → `sdk/types/record.rs` (ExportManifest/Report/Verification), `sdk/serialization/mod.rs` (helpers), `crate::attestation::hex_lower`, `sha2`, `serde_json`.
- **Archivos que referencian a los editados (referencias entrantes):** `ExportManifest`/`ExportIntegrityVerification`/`verify_export_integrity` → 54 hits en `src/`, `vantadb-python/`, `vantadb/native/`, `vantadb-mcp/`, `tests/cli_tests.rs` (grep de esta corrida).
- **Veredicto impacto:** **bajo** para esta corrida (dos ficheros de documentación nuevos, cero cambios en `src/`). El cambio que la propuesta describe sería **medio-alto**: contrato público + 5 superficies + semántica de `status`.

## Contrato

"El documento `docs/dev/research/find-309-export-signature.md` existe y cubre las cinco piezas exigidas (opciones de esquema, dónde vive la clave, formato del campo, semántica de verificación, compat de exports viejos) más los criterios de decisión para Gate D, sin elegir por él; el baseline `cargo nextest run --profile audit -p vantadb -E 'test(impl_export)'` sigue verde (24/24); `check-docs` y `gen-index --check` pasan; `check-links` mantiene 1 link roto pre-existente y ajeno (`docs/dev/avance/activo/core-engine.md:2567`)."

## Spec (SDD)

> Esta corrida no agrega símbolos públicos (docs only), pero el diseño que propone sí los tocaría: la tabla registra que cada decisión está **cubierta por la propuesta** y que la elección es de Gate D.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Esquema de firma | HMAC-SHA256 (simétrico, barato) / Ed25519 (asimétrico, no-repudio) / COSE_Sign1 + ML-DSA (interop, PQ, 2 deps) | **ninguno** — Gate D | ✅ propuesta §3 (`docs/dev/research/find-309-export-signature.md`) |
| 2 | Custodia de la clave | K1 master key / K1b master→Ed25519 / K2 keypair del engine / K3 caller / K4 clave dedicada / K5 efímera (rechazada) | **ninguno** — Gate D | ✅ §4 |
| 3 | Formato del campo | F1 objeto anidado `signature` / F2 campos planos | **F1** | ✅ §5 |
| 4 | Qué se firma | sha256 solo / proyección canónica del manifest / JSONL en streaming | **proyección canónica** | ✅ §6 |
| 5 | Semántica de verificación | un `status` (`ok_signed`/`unsigned`/`bad_signature`…) / dos ejes (status + authenticity) | **un `status`**, con la alternativa de dos ejes documentada por el breaking | ✅ §7 |
| 6 | Compat de exports viejos | `unsigned` nunca `ok` | **fijo** (invariante) | ✅ §7 |
| 7 | Criterios de decisión | D1-D13 + matriz | **matriz** | ✅ §8 |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. `unsigned` nunca se reporta como `ok`.
  2. `algorithm` queda ligado al payload firmado; `none`/algoritmo desconocido se rechaza (fail-closed).
  3. La firma cubre `sha256` + `records` + `namespaces` + `format` + ambas versiones de schema + `limits`.
  4. `signer` embebido no se usa como ancla de confianza.
  5. Exports viejos siguen parseando y verificando como `unsigned`.
  6. Clave ausente → `unsigned` explícito, nunca error silencioso ni `ok`.
  7. En esta corrida: cero cambios en `src/`.
- **Comandos de verificación:**
  - `cargo nextest run --profile audit -p vantadb -E 'test(impl_export)' --build-jobs 2` → 24 tests, 24 passed.
  - `node scripts/docs/check-links.mjs` → 1 link roto pre-existente y ajeno (`core-engine.md:2567` → `../../tasks/FIND-917.md`, real en `complete/`); presupuesto del gate: 0.
  - `node scripts/docs/check-docs.mjs` → 0 violaciones.
  - `node scripts/docs/gen-index.mjs --check` → sin drift.
- **Deuda pendiente:** implementar la firma queda para la tarea que Gate D decida; `import_file` sigue sin enforcement. No hay deuda nueva en esta corrida (solo docs).

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-309: firma del export — propuesta …` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | siguiente tarea del plan (wave 5) |

`contract` (sub-campos §12.3):

    contract:
      verificacion: cargo nextest run --profile audit -p vantadb -E 'test(impl_export)' --build-jobs 2 → 24/24 passed; check-docs → exit 0; gen-index --check → exit 0; check-links → exit 1 por 1 roto pre-existente ajeno (core-engine.md:2567)
      evidencia:
        - claim: el manifest no tiene campo de firma
          evidencia: src/sdk/types/record.rs:749-764
          confianza: alta
        - claim: verify_export_integrity solo compara sha256
          evidencia: src/sdk/serialization/impl_export.rs:392-445
          confianza: alta
        - claim: cero firmas en el árbol
          evidencia: rg -i 'ed25519|ML-DSA|dalek' src Cargo.lock → 0
          confianza: alta
        - claim: ring (HMAC + Ed25519) disponible bajo encryption; hmac bajo server
          evidencia: Cargo.toml:113,151,190-202 · src/text_index.rs:108-188 · src/server/jwt.rs:21,105
          confianza: alta
      artefactos:
        - docs/dev/research/find-309-export-signature.md
        - docs/dev/tasks/FIND-309.md
      invariantes: unsigned nunca ok · algorithm ligado al payload · none rechazado · exports viejos parsean · cero cambios en src/
      deuda: ninguna en esta corrida; la implementación queda para la tarea que Gate D decida
      queda_pendiente: Gate D (vanta-audit) elige esquema y custodia de clave

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (solo documentación; no se introduce código ni deuda nueva).

## Definition of Done (contrato multi-nivel — P2-08)

- **Task:** ✅ Contrato verificable + gates de docs + baseline de tests verde.
- **Commit:** ✅ Commit atómico de 2 ficheros de docs, mensaje convencional, verificado por contenido.
- **Release:** N/A — no hay cambio user-visible de producto; la firma es una decisión futura (justificado acá).

## Herramientas necesarias

- `rg` (evidencia), terminal (PowerShell), `cargo nextest` (baseline), `node scripts/docs/*` (gates de docs).
- `codegraph_codegraph_explore` / grep para el mapa de referencias.

**Skills cargadas (SDP):** `documentation-skill` (obligatoria del área `docs/**`), `writing-guidelines` (SDP v3). El SDP v3 devolvió además `campaign-executor`, `progreso`, `writing-plans`, `incremental-implementation`, `test-driven-development`, `context-engineering`, `source-driven-development`; en esta corrida docs-only se aplicaron como disciplina (slice único, baseline medido, contexto jerárquico, fuentes externas validadas) sin cargarlas todas al contexto.

## Investigation Notes

- El manifest es un self-hash sha256 determinista; la firma autentica, no reemplaza el digest.
- Una firma sin ancla de confianza out-of-band no protege contra el reemplazo completo de manifest+firma: el campo `signer` es informativo.
- `ring` ya provee HMAC-SHA256 y Ed25519 (firma/verificación) en 0.17.14; está bajo `encryption`. `hmac` está bajo `server`. `sha2` siempre disponible.
- El master key es una clave simétrica de 256 bits para AES-GCM o una passphrase estirada con PBKDF2 (solo la key cruda de 32 bytes permite derivar subclaves; `crypto.rs:738-754`), resuelta env → file → command; KEK = HKDF-SHA256(master, db_salt, "vanta-kek-v1" ‖ versión); el text index ya deriva subclaves HMAC del DEK con dominio propio (precedente FIND-829).
- Sin master key (build default, base plana) no hay clave: HMAC con clave del engine deja el export `unsigned` en el caso más común.
- Estándares validados por fetch el 2026-12-17: RFC 9052 (COSE_Sign1 §4.2), RFC 8032 (Ed25519), FIPS 204 (ML-DSA), AIMEM I-D (expirado), SAIHM I-D draft-03 (ML-DSA-65), docs.rs de ring 0.17.14.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica: firma y gestión de clave son trust boundary. Esta propuesta **es** el análisis de seguridad previo; la implementación futura exige `vanta-audit` (Gate D), `doubt-driven-development` y una fase SECURITY completa.
- [ ] **PERFORMANCE** — no aplica: no hay hot path; el manifest se escribe una vez por export y el payload firmado es de pocos cientos de bytes. Justificado en Notas.

## Steps

### Step 1: Discovery y medición del estado real
- **Archivos:** `src/sdk/serialization/impl_export.rs`, `src/sdk/types/record.rs`, `src/attestation.rs`, `src/crypto.rs`, `src/text_index.rs`, `Cargo.toml`, `docs/api/MEMORY_INTERCHANGE_FORMAT.md`
- **Acción:** confirmar las líneas del Paso 0 (limits :34, ExportManifest :749-764, verify :392-445, pin :1633) y las primitivas disponibles.
- **Verify:** `rg -n 'no engine key and no digital signature' src/sdk/serialization/impl_export.rs` → `:34`
- **Estado:** ✅ COMPLETED

### Step 2: Baseline de tests del módulo
- **Archivos:** `src/sdk/serialization/impl_export.rs`
- **Acción:** correr el filtro del contrato para confirmar que el módulo está verde antes de tocar nada.
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(impl_export)' --build-jobs 2` → 24/24 passed
- **Estado:** ✅ COMPLETED

### Step 3: Escribir la propuesta (esquema, clave, formato, semántica, compat, criterios)
- **Archivos:** `docs/dev/research/find-309-export-signature.md`
- **Acción:** §1-§11 con Opción 0 + A/B/C, tabla de custodia K1-K5, F1/F2, payload canónico, statuses, invariantes y matriz D1-D13.
- **Verify:** revisión de contenido contra el contrato (5 piezas + criterios).
- **Estado:** ✅ COMPLETED

### Step 4: Validar estándares externos citados
- **Archivos:** `docs/dev/research/find-309-export-signature.md` §11
- **Acción:** fetch de RFC 9052, RFC 8032, FIPS 204, AIMEM, SAIHM y docs.rs de ring; citar URL.
- **Verify:** cada URL de §11 resuelve (fetch 2026-12-17).
- **Estado:** ✅ COMPLETED

### Step 5: Gates de docs
- **Archivos:** `docs/dev/research/find-309-export-signature.md`, `docs/dev/tasks/FIND-309.md`
- **Acción:** correr los checks de documentación y regenerar el índice si corresponde.
- **Verify:** `node scripts/docs/check-docs.mjs` → all clear · `node scripts/docs/gen-index.mjs --check` → sin drift · `check-links.mjs` → 1 link roto **pre-existente** (ver Notas) · markdownlint → N/A (ambos paths están en `ignores` de `.github/markdownlint-cli2.yaml`)
- **Estado:** ✅ COMPLETED

### Step 6: Review P2-01 por agente distinto
- **Archivos:** `docs/dev/research/find-309-export-signature.md`, `docs/dev/tasks/FIND-309.md`
- **Acción:** `vanta-review` revisa premisa (Medición re-ejecutada), enfoque y evidencia.
- **Verify:** veredicto registrado en `## Review` → ✅ approve (ronda 2).
- **Estado:** ✅ COMPLETED

### Step 7: Cierre: recitation, progreso y commit local
- **Archivos:** task file + recitation
- **Acción:** actualizar estado, `skill progreso`, commit con `dev-tools/git-commit-isolated.ps1`.
- **Verify:** commit con `-ExpectPresent` verificado por contenido.
- **Estado:** ✅ COMPLETED

## Dependencias

- Ninguna previa dentro de la wave 5 (la tarea es docs-only y no comparte ficheros con FIND-456/FIND-460/FIND-452).
- Relacionadas: FIND-310 (superficies del export), FIND-829 (precedente de subclaves HMAC), VER-02 (contrato de certificados), MEMG-15.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (agente distinto al implementador; sesión `ses_d78e47c1bffetPJD8fWpJFDNT7`)
- **Premisa (H-07):** ✅ confirmada por el revisor, re-ejecutada: `rg -n 'no engine key and no digital signature' src/sdk/serialization/impl_export.rs` → `:34`; `rg -i 'ed25519|ML-DSA|dalek' src Cargo.lock` → 0 matches.
- **Enfoque:** ronda 1: 🔴 cambios requeridos (R1 SAIHM no usa COSE · R2 K1 exige master key cruda · R3 falta config.rs/CONFIGURATION.md en §10 · R4 falta la fila de forma de API de la clave esperada · R5 Contrato afirmaba check-links verde). Los 5 aplicados el 2026-12-17; ronda 2 verificó R1-R5 uno por uno.
- **Cómo se probó:** nextest 24/24 ✓; check-docs ✓; gen-index --check ✓; check-links ✗ (1 roto pre-existente ajeno, ver Notas); 15+ citas internas verificadas por el revisor contra el archivo real, 0 discrepancias.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas (toda medición re-ejecutada); sin "done" sin verificar; fallos parciales reportados (check-links); sin búsqueda única; citas con fuente; sin reintentos a ciegas.
- **Veredicto:** ✅ approve (ronda 2, 2026-12-17) tras ❌ cambios requeridos en ronda 1.

## Notas

- **No se elige esquema ni clave:** es la decisión de Gate D (`vanta-audit`). La propuesta fija invariantes mínimos y criterios; no implementa.
- **Alternativa de dos ejes** para `status` documentada por si Gate D prefiere cero breaking en consumidores.
- **AIMEM** está expirado como I-D (rev 00, 2026-06-14); **SAIHM** va por draft-03 (activo, ML-DSA-65). Se citan como dirección, no como estándar aprobado.
- **ML-DSA hedged** puede romper el determinismo byte a byte del manifest (criterio D7).
- **Gates pre-existentes, no causados por esta corrida (no se tocan: fuera de zona):**
  - `check-links.mjs`: 1 link markdown roto en `docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md`; el fichero real está en `docs/dev/tasks/complete/FIND-917.md` (verificado con `Test-Path`). El archivo no lo modifica esta tarea.
  - `validate-docs-coverage.ps1` exit 1: gaps de `src/config.rs` (4), `src/error.rs` (1) y drift del espejo de skills (2) ya presentes en HEAD, sin relación con docs nuevos.
- **Medición del baseline:** `cargo nextest run --profile audit -p vantadb -E 'test(impl_export)' --build-jobs 2` → 24 tests run, 24 passed, 3428 skipped (2026-12-17).
