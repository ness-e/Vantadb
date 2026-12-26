---
title: "FIND-458: audit bindings W2 - refs por símbolo y decisión proxy/dual API"
kind: task
status: completed
description: "Cierre de los 7 hallazgos W2 (bindings/SDKs) con veredicto medido: refs file:line corregidas por símbolo (AGENTS.md P2-5, R-8 de api-contract) y decisión documentada de la dual API put_batch y de la superficie pública de vanta-proxy"
tags: [bindings, audit, docs, api]
---

# FIND-458: audit bindings W2 - refs por símbolo y decisión proxy/dual API

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md` (Task 24, wave 6)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-458` · review `docs/dev/reviews/audit-deep-w2-bindings-20261020-033416.md`
- **Esfuerzo:** 🔴 1-2sem nominal (Appetite 3d) — re-definido: decisión + corrección de refs (1 sesión)
- **Prioridad:** 🟢 Baja
- **Tipo:** Docs
- **Turns estimados:** 10
- **Medición:** `rg -n 'fn put_batch' vantadb-python/src/lib.rs` → `:979`, `:1016` · `rg --no-filename -o '^\s*pub fn ' vanta-proxy/src | Measure-Object -Line` → 139 (lectura 2026-12-17; los números NO son contrato — ver "Notas". La fila del plan escribe el primer comando sin `-n`: en un único fichero `rg` omite el número de línea salvo con `-n`, por eso acá va explícito)
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T23:31
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `.opencode/AGENTS.md` Regla 4 (`:639` cita `P2-5` por ID) · regla R-8 `api-contract.md` citada por comentarios en `vantadb-python/src/lib.rs`, `vantadb/native/src/lib.rs`, `vantadb-mcp/src/skills.rs`, `vanta-memory/src/utils/backup.rs` · `docs/api/PROXY.md` / `vanta-proxy/README.md` (docs del proxy) |
| Callees | Ninguno: no hay código que dependa de estas citas |
| Implicaciones | No cambia API, comportamiento, performance ni serialización: la decisión es **conservar** `put_batch`/`put_batch_raw` y documentar la excepción del proxy. No hay migración de datos ni re-indexación. Los tests existentes no cambian. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.opencode/AGENTS.md` (sección Regla 4 + tabla P2 completa), `.opencode/rules/api-contract.md` (64 líneas), `vanta-proxy/README.md`, `vanta-proxy/Cargo.toml`, `docs/api/DEPRECATIONS.md` (216 líneas), `docs/api/PYTHON_SDK.md` (secciones `put_batch()` / `put_batch_raw()`), `docs/dev/reviews/audit-deep-w2-bindings-20261020-033416.md` (76 líneas), `docs/api/scores.md` (sección Zero-Norm, solo lectura), `docs/dev/tasks/complete/FIND-464.md` (formato), plan file Task 24.
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** ninguno (Markdown sin includes; el README del proxy enlaza `docs/api/PROXY.md` y `config.toml`).
- **Archivos que referencian a los editados (referencias entrantes):** `rg -n 'P2-5' .opencode/AGENTS.md` → Regla 4 (`:639`) + la propia fila; `rg -n 'R-8' src vantadb-python vantadb vanta-memory` → comentarios de glue en bindings (no citan la línea 58, citan la regla); `docs/api/PROXY.md` enlaza al crate proxy (no al README editado).
- **Veredicto impacto:** bajo — solo se corrigen citas y se registra una decisión; ningún enlace ni contrato se rompe.

## Contrato

Las referencias `file:line` de las reglas tocadas citan símbolos vivos y se verifican con un comando (no con una línea congelada); los 7 hallazgos W2 quedan con veredicto medido en este task file; y el gap del proxy y de la dual API `put_batch` quedan decididos con evidencia registrada (sin cambio de API pública).

## Spec (SDD)

> Hay decisiones técnicas abiertas (no es una tarea 100% docs trivial): tabla de decisiones con evidencia.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | W2-04 dual API `put_batch`/`put_batch_raw` | A) Conservar ambas y cerrar P2-5 por decisión (costo: 1 método extra que mantener; beneficio: no se pierde el path zero-copy) / B) Deprecar `put_batch_raw` con ventana en `DEPRECATIONS.md` ≥ 1 MINOR (costo: pierde la única ingesta 2D zero-copy hasta que haya reemplazo; requiere feat! y golden) | A | ✅ decidido-por-evidencia: `put_batch` acepta numpy **por registro** (`vantadb-python/tests/test_sdk.py:942`), pero solo `put_batch_raw` toma una **matriz 2D** con buffer protocol (`vantadb-python/src/lib.rs:1072`); WASM/Node solo exponen `put_batch` (`vantadb/wasm/src/lib.rs:1246`, `vantadb/native/src/lib.rs:551`); no hay medición que declare redundante la raw (Regla 9) y no hay reemplazo con igual capacidad → deprecarla sería quitar capability, no deuda |
| 2 | W2-06 superficie de `vanta-proxy` (hoy 139 `pub fn`, 33 ficheros) | A) Excepción documentada (costo: la superficie interna sigue amplia; beneficio: no se audita lo que no es contrato) / B) Wave de frontera del proxy 1-2d (costo: 1-2d sin contrato externo que proteger; beneficio: higiene interna) | A | ✅ decidido-por-evidencia: `publish = false` (`vanta-proxy/Cargo.toml`), fuera de `default-members` (EXPERIMENTAL, ADR-031, `Cargo.toml:735`), **0 crates del workspace dependen de él** (`rg 'vanta-proxy' --glob '*.toml'` solo devuelve el member list) y su contrato externo es el wire HTTP documentado en `docs/api/PROXY.md` (router como fuente) con 19 suites en `vanta-proxy/tests/` (wire, compat, features). El `pub` es intra-workspace, no un contrato versionado → la wave de frontera no tiene contrato que proteger mientras siga sin publicarse |
| 3 | Forma de citar en reglas | A) `archivo:línea` fija (costo: deriva en cada split; medido 4 veces en la fila P2-5: `:494` → `:702/:811` → `:839/:869` → `:979/:1016`) / B) símbolo + comando de medición (costo: hay que correr un `rg`; beneficio: no envejece) | B | ✅ decidido-por-evidencia: la misma fila ya derivó 4 veces; el número no se cita, se mide |
| 4 | R-8 de `api-contract.md` cita `src/sdk/search/mod.rs:106-120` (stale) | Corregir por símbolo / no tocar | Corregir | ✅ decidido: es del scope de W2-05 (ERR-028); ubicación viva hoy `rg -n 'ERR-028' src/sdk` → `search/mod.rs:247,258` + espejo `api/search.rs:26,34` |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** no fijar números de línea como verdad durable; no deprecar ni quitar `put_batch_raw` sin entrada en `docs/api/DEPRECATIONS.md` (ventana ≥ 1 MINOR + `feat!`); no cambiar la API pública en esta tarea; no tocar el wire del proxy.
- **Comandos de verificación:** `rg -n 'fn put_batch' vantadb-python/src/lib.rs` · `rg -n 'ERR-028' src/sdk` · `node scripts/docs/check-docs.mjs` · `node dev-tools/check-harness-contract.mjs` (desde la raíz del repo — el script resuelve el root por default; `--root .` desde `.opencode/` apuntaría a `.opencode/.opencode`)
- **Deuda pendiente:** ninguna. Collateral fuera de zona: `docs/api/scores.md:95` vuelve a citar líneas stale (ver Notas).

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (solo docs/decisión; P2-5 se cierra por decisión con la revalidación hecha).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato cumplido + gates de docs deterministas verdes + veredicto W2 por hallazgo |
| **Commit** | Commit atómico, conventional commit (`docs:`), verificación mecánica (nunca auto-reporte) |
| **Release** | N/A — sin cambio user-visible de producto (solo docs internos y una decisión de no cambio) |

## Herramientas necesarias
- Shell PowerShell (`rg`, `Measure-Object`, gates de docs)
- `codegraph_codegraph_explore` / CBM (blast radius)
- Harness contract de `.opencode` (Gate H) para el commit del harness

**Skills cargadas (SDP):** `campaign-executor`, `progreso` (base), `doubt-driven-development`, `documentation-and-adrs`, `api-and-interface-design` (pinned), `source-driven-development` (base), `incremental-implementation`, `test-driven-development` (lifecycle BUILD) — 8/8 del SDP, justificadas por el contrato (bindings, dual API, proxy surface, stale refs) y por la regla de docs. SDP: `campaign_discover_skills_v2` (phase=BUILD, keywords `bindings`, `dual API`, `proxy surface`, `stale refs`, maxSkills=8) → `sdpVersion: v3`.

## Investigation Notes

Veredictos W2 re-medidos 2026-12-17 (el review es del 2026-10-20). Cada fila trae el comando que la mide; los conteos leídos hoy no se fijan como verdad.

| Hallazgo | Veredicto | Evidencia de hoy | Comando |
|---|---|---|---|
| `W2-01` | **VERIFICADO** — 0 `unsafe` en los 4 bindings de usuario | el único match textual es la palabra "unsafe" en un comentario (`vantadb-python/src/convert.rs:32`), no código | `rg -n 'unsafe\s*[\{\(]|unsafe fn' vantadb-python/src vantadb/native/src vantadb/wasm/src vantadb-ffi-core/src` |
| `W2-02` | **MECANISMO VERIFICADO · EFECTIVIDAD NO EJECUTADA** (sin intérprete con la extensión construida) | `tests/test_stub_drift.py` y `vantadb_py.pyi` existen; el carril FIND-443 corrió pytest y observó `test_stub_drift` fallando (el stub no declara `code_index` nativo) → el test **detecta** drift, el stub está desactualizado | `Test-Path vantadb-python/tests/test_stub_drift.py, vantadb-python/vantadb_py/vantadb_py.pyi` → True, True |
| `W2-03` | **VERIFICADO** — leaf std-only sin dependencias | `[dependencies]` vacío en el manifest | `rg -n '^\[dependencies\]' -A3 vantadb-ffi-core/Cargo.toml` |
| `W2-04` | **DECIDIDO** (Spec #1) — se conservan `put_batch` y `put_batch_raw`; P2-5 cerrada por decisión | ambos símbolos viven en `vantadb-python/src/lib.rs`; la migración array-of-objects ya se pagó en API-02 | `rg 'fn put_batch' vantadb-python/src/lib.rs` → `:979`, `:1016` |
| `W2-05` | **VERIFICADO** — 0 fallback de zero-norm en bindings; la validación vive solo en el core | `rg 'zero-norm|ERR-028|ZeroNorm'` → 0 en python/node/wasm; en `vantadb/ts/src` solo comentarios de pass-through y tests que asertan el rechazo (sin fallback ni switch de métrica); guard core en `src/sdk/search/mod.rs` + espejo `src/sdk/api/search.rs`; cita R-8 corregida por símbolo | `rg -n 'ERR-028' src/sdk` · `rg -n 'zero-norm|ERR-028|ZeroNorm' vantadb-python/src vantadb/native/src vantadb/wasm/src vantadb/ts/src` |
| `W2-06` | **DECIDIDO** (Spec #2) — excepción documentada en `vanta-proxy/README.md`; sin wave de frontera | `publish = false`; no default-member; 0 reverse deps; wire = contrato externo (`docs/api/PROXY.md`) + 19 suites | `rg --no-filename -o '^\s*pub fn ' vanta-proxy/src \| Measure-Object -Line` → 139 · `(Get-ChildItem vanta-proxy/tests -Recurse -Filter *.rs).Count` → 19 |
| `W2-07` | **VERIFICADO** — `version_coherence` existe y se invoca en CI | `tests/version_coherence.rs` existe (autotests lo descubre; ya no hace falta `[[test]]`) e `release-wheels.yml` lo ejecuta | `Test-Path tests/version_coherence.rs` → True · `rg -n 'version_coherence' .github/workflows` → `release-wheels.yml:102` |

**Cierre:** ningún defecto de runtime. W2-01/03/05/07 VERIFICADOS; W2-02 mecanismo OK con drift del stub (no ejecutable en esta sesión); W2-04 y W2-06 DECIDIDOS con evidencia (conservar la dual API y excepción documentada del proxy). Las refs file:line que originaron la fila quedan citadas por símbolo.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: solo docs/decisión; no cambia trust boundaries ni dependencias. La opción de deprecar la raw era de API pública, no de seguridad (descartada).
- [x] **PERFORMANCE** — no aplica como cambio; la decisión **preserva** el path zero-copy de `put_batch_raw` (PERF-15) en vez de quitarlo sin medir.

## Steps

### Step 1: Discovery medido de los 7 hallazgos W2
- **Archivos:** (solo lectura) `vantadb-python/src/`, `vantadb/native/src/`, `vantadb/wasm/src/`, `vantadb-ffi-core/`, `vanta-proxy/`, `tests/version_coherence.rs`, `.github/workflows/`
- **Acción:** re-medir cada hallazgo contra el código de hoy y registrar veredicto por hallazgo
- **Verify:** cada fila de Investigation Notes tiene comando + veredicto
- **Estado:** ✅ COMPLETED

### Step 2: Decidir W2-04 y W2-06 con evidencia
- **Archivos:** `docs/dev/tasks/FIND-458.md`
- **Acción:** poblar la tabla `## Spec` con opciones, tradeoffs y la evidencia de cada decisión
- **Verify:** cada decisión cita archivo/símbolo o comando medido
- **Estado:** ✅ COMPLETED

### Step 3: Corregir las refs por símbolo en las reglas
- **Archivos:** `.opencode/AGENTS.md` (fila P2-5), `.opencode/rules/api-contract.md` (R-8)
- **Acción:** reemplazar las citas `archivo:línea` stale por símbolo + comando de medición
- **Verify:** `rg -n 'lib.rs:702|lib.rs:811|search/mod.rs:106-120' .opencode/AGENTS.md .opencode/rules/api-contract.md` → 0 hits
- **Estado:** ✅ COMPLETED

### Step 4: Documentar la excepción W2-06 en el crate proxy
- **Archivos:** `vanta-proxy/README.md`
- **Acción:** añadir la sección con la evidencia (publish=false, no default-member, 0 reverse deps, wire como contrato, tests) y la decisión
- **Verify:** `rg -n 'FIND-458' vanta-proxy/README.md` → 1 hit
- **Estado:** ✅ COMPLETED

### Step 5: Gates de docs + harness contract
- **Archivos:** `docs/`, `.opencode/`
- **Acción:** correr los gates deterministas y declarar los rojos pre-existentes
- **Verify:** `node scripts/docs/check-docs.mjs` · `node scripts/docs/check-links.mjs` · `pwsh scripts/validate-docs-coverage.ps1` · `node dev-tools/check-harness-contract.mjs` (desde la raíz del repo)
- **Estado:** ✅ COMPLETED con rojos pre-existentes declarados (ver Notas)

### Step 6: Review P2-01 por agente distinto + commit local
- **Archivos:** `docs/dev/tasks/FIND-458.md`, `docs/dev/...`
- **Acción:** review por `vanta-review` (contexto fresco), registrar veredicto acá y commitear con índice aislado
- **Verify:** `./dev-tools/git-commit-isolated.ps1 -Message "docs: FIND-458 ..." -Paths ... -ExpectPresent "..."`
- **Estado:** ✅ COMPLETED

## Dependencias
- FIND-456 (wave 5, mismo `AGENTS.md` en `.opencode`) — cerrada antes (commit `8abcbdd` del repo `.opencode`).

## Review (GATE — agente distinto, P2-01)

- **Tier (HARD-02):** **Fast** — paths tocados: `docs/dev/tasks/**`, `.opencode/AGENTS.md`, `.opencode/rules/api-contract.md`, `vanta-proxy/README.md`; ninguno matchea los globs adversariales (`src/sdk/**`, `src/storage/**`, `docs/api/**` de wire, etc.). Nota: `docs/api/DEPRECATIONS.md` NO se toca (decisión: no deprecar).
- **Revisor:** `vanta-review` (subagente distinto, contexto fresco, sesión `ses_d78cfe489ffepHVImXP6pp1aq1`) vía `subagent` tool. Dos rondas: `❌ cambios requeridos` (3 Required) → fixes → `✅ approve`.
- **Premisa (H-07):** confirmada — `MEDICION: rg -n 'fn put_batch' vantadb-python/src/lib.rs → :979, :1016 · rg -c '^\s*pub fn ' vanta-proxy/src (suma) → 139` re-ejecutada por el **revisor** (no el auto-reporte del implementador), más `rg -n 'ERR-028' src/sdk` → `search/mod.rs:247,258` · `api/search.rs:26,34` y zero-norm en bindings → 0 hits: sin cambio respecto de la fila.
- **Enfoque:** cerrar con decisión + refs por símbolo en vez de perseguir líneas que derivan (4 drifts medidos); alternativas evaluadas: deprecar la raw (descartada: pierde capability sin reemplazo medido) y wave de frontera del proxy (descartada: no hay contrato externo que proteger mientras no se publique). El revisor confirmó ambas decisiones (A sobre B).
- **Cómo se probó:** re-ejecución de los comandos de la tabla W2 + gates de docs (Step 5) + harness contract 16/16; no hay cambio de código que testear. Rojos de gates declarados como pre-existentes en Notas y re-verificados por el revisor.
- **Checklist anti-hábitos tóxicos:** sin salidas inventadas (el revisor re-ejecutó todas) · sin done sin verificar · sin reintentos en bucle · sin supuestos propios presentados como evidencia · checks degradados solo donde no hay ejecución posible (pytest sin venv), declarados · SDP 8/8.
- **Veredicto:** ✅ approve (Fast tier, spot-check de premisa + gates + evidencia W2; no es review independiente completo por el tier).

## Notas
- **Por qué no se fijan números:** la fila P2-5 derivó 4 veces (`:494` → `:702/:811` → `:839/:869` → `:979/:1016`). La cita por símbolo + comando termina la clase de defecto, no una instancia.
- **Collateral fuera de zona (no se toca):** `docs/api/scores.md:95` cita `src/sdk/search/mod.rs:234-245` y `src/sdk/api/search.rs:23-31`; la ubicación viva es `search/mod.rs:247,258` / `api/search.rs:26,34` (`rg -n 'ERR-028' src/sdk`). La sección Zero-Norm es de FIND-387 (cerrada) y el fichero no está en esta zona.
- **Collateral en la misma tabla P2 (fuera del paréntesis "refs de put_batch", no se toca):** medido hoy: P2-1 cita `opfs.rs:101-104` y el `delete()` real está en `opfs.rs:200`; P2-3 cita `convert.rs:699-700` y `LruCache` se usa en `convert.rs:50-51`; P2-6 cita `convert.rs:818` y `map_vanta_error` está en `convert.rs:981`; P2-8 cita `lib.rs:752-784` y hoy el HashSet del dedup está en `lib.rs:525-536` (aproximado). Recomendación: una pasada de "citar por símbolo" en toda la tabla P2 (misma clase).
- **Gates en rojo PRE-EXISTENTES (declarados, no causados por esta tarea):** `check-links` → 1 enlace markdown gating roto (`docs/dev/avance/activo/core-engine.md:2567` → `../../tasks/FIND-917.md`, que hoy vive en `complete/`) · `gen-index --check` → `docs/index.md`/`llms.txt` stale por ficheros nuevos de otros carriles (review 2026-12-11 y task files sin commitear) · `validate-docs-coverage` → 4 gaps de `src/config.rs` + 1 de `src/error.rs` + drift del espejo de skills. `check-docs` → GATING all clear (exit 0) y `check-avance-coverage` → 100% (exit 0).
- **Compartidos:** la fila del Backlog, el estado del plan file y la entrada de avance quedan al orquestador (contador WIP inflado por task files archivados; no hay claim posible en esta sesión).
- **Gate D/V/C:** D no disparado (no hay símbolo público nuevo: la decisión es conservar); V no disparado (sin fallas de verify); C evaluado (collateral arriba).
