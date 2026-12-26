---
title: "FIND-943: verify_clean_installs.py certifica instalaciones limpias sin instalar de ningún registro"
kind: task
status: completed
description: "Certificación offline real de los artefactos de distribución (wheel de pip en venv limpio --no-index; tarball npm instalado offline) y corrección de la etiqueta de FASE-A que atribuía instalaciones de registro a DX-10"
---

# FIND-943: verify_clean_installs.py certifica instalaciones limpias sin instalar de ningún registro

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md` (Task 17)
- **Fuente:** Backlog fila `FIND-943` (medida 2026-12-12; re-verificada 2026-12-15)
- **Esfuerzo:** 🟠 1-2d (appetite del plan: 3d)
- **Prioridad:** 🟠 Alta
- **Tipo:** Mixto (script Python + documentación)
- **Turns estimados:** 6
- **Medición:** `Select-String scripts/verify_clean_installs.py -Pattern 'pip install','npm install','cargo install'` → **0 hits antes** → **1 hit al cerrar** (`:970`: prosa del `scope` que documenta el smoke manual, NO una invocación; los instaladores reales son argv separados y locales); `(Get-ChildItem .github/workflows -Filter *.yml).Count` → **20** workflows y **0** referencias al script (1 mención en comentario, `docs-gates.yml:377`). Cobertura de registros públicos: `verify-release.ps1 -Smoke` (liveness de registros, NO instala) + clean-machine smoke manual de `PUBLISH.md` § Post-release verification §2 (el que instala).
- **Creado:** 2026-12-15T00:00
- **last-synced:** 2026-12-15T23:50
- **Estado (task status):** ✅ COMPLETED
  - Campo del task file; NO es el estado de ejecución C0 de la recitation.
- **Incógnitas (uphill):** 0 abiertas (el discovery midió cada canal; ver § Investigation Notes)
- **Pendientes (downhill):** 0 steps (los 5 están ✅; cierre = review + commit)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Ninguno en CI (0 referencias en los 20 workflows). Consumidores humanos: `docs/dev/FASE-A.md:21,131` (cita el reporte), `docs/dev/avance/activo/docs.md:124` (deuda), `docs/dev/Backlog.md:795` (fila). |
| Callees | `scripts/install.ps1` / `install.sh` (dry-run), `vantadb-python/` (build maturin), `vantadb/wasm/pkg/` + `vantadb/native/` (vendor del paquete TS), `vantadb/ts/dist/` (build TS), `target/{debug,release}/vanta-cli`, `target/{debug,release}/vantadb-server`, `pip` / `npm` / `node` / `python` del host. |
| Implicaciones | No hay contrato público (script de dev, sin API). El único efecto externo es el reporte JSON y la decisión del gate Fase A que lo cita. No toca el motor, no toca bindings, no requiere migración. Riesgo: **medio** (una certificación mentirosa contamina decisiones de release; el fix no puede introducir red). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `scripts/verify_clean_installs.py` (796L), `docs/dev/FASE-A.md` (133L), `docs/dev/reviews/2026-11-06-dx10-clean-installs-report.json` (220L), `vantadb-python/pyproject.toml`, `vantadb/ts/package.json`, `vantadb/native/package.json`, `vantadb/ts/scripts/smoke-pack.mjs`, `vantadb/ts/scripts/vendor-native.mjs`, `.opencode/rules/release-ci.md`, `docs/dev/workflow/PUBLISH.md` (pre-flight #8 y § Post-release verification).
- **Archivos referenciados hacia dentro (el script los importa/ejecuta):** `scripts/install.ps1`, `scripts/install.sh`, `vantadb/ts/dist/vantadb.js`, `vantadb/native/index.js`, `target/**/vanta-cli`, `target/**/vantadb-server`.
- **Archivos que referencian a los editados (grep `verify_clean_installs|dx10-clean-installs`):** `docs/dev/FASE-A.md:21,131`, `docs/dev/Backlog.md:795` (PROHIBIDO tocar), `docs/dev/avance/activo/docs.md:124` (fuera de zona), `docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md` (PROHIBIDO tocar), `.github/workflows/docs-gates.yml:377` (solo un comentario).
- **Veredicto impacto:** **medio**. Cambiar el script no rompe nada compilado; cambia qué significa "PASS" para el gate Fase A. El reporte JSON histórico no se sobreescribe (se genera uno nuevo).

## Contrato

"`python scripts/verify_clean_installs.py` sale 0 y su reporte muestra: (a) canal 1 instalado desde un wheel construido localmente en un venv limpio con `pip ... --no-index --find-links` (sin `PYTHONPATH`) y `vantadb.__file__` bajo `site-packages`; (b) canales 2-3 ejecutados desde un tarball `npm pack` instalado con npm offline (registry inalcanzable); (c) cada canal declara `registry_install: false` y su `artifact_source`; (d) `docs/dev/FASE-A.md` ya no afirma que `pip install vantadb-py` / `npm install vantadb` están certificados por DX-10."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Aislamiento del build del wheel | A: `--no-build-isolation` usando el maturin ya instalado (offline, depende del host) / B: build isolation (descarga maturin de PyPI → rompe offline) | A | ✅ decidido-por-evidencia: maturin 1.15 importable en el host (`python -c "import maturin"`); B exige red |
| 2 | Ruta del reporte | A: sobreescribir `2026-11-06-...json` (destruye la evidencia histórica, mantiene la cita) / B: nombre fechado + `--report` (no pisa historia, hay que actualizar citas) | B | ✅ B; la verificación del cierre usa `--report` a temp |
| 3 | Artefacto del canal 3 | A: `vantadb-node` (nombre npm RETIRADO, JS-01/ADR-0068) / B: subpath `vantadb/native` del tarball unificado | B | ✅ decidido-por-evidencia: `vantadb/native/README.md:3-6` declara el nombre retirado; el paquete es uno |
| 4 | Prerrequisito faltante | A: PASS con "skipped" (comportamiento viejo) / B: FAIL / C: DEGRADED explícito | C | ✅ C: no se puede certificar ≠ falló la certificación; exit 2 y mensaje accionable |
| 5 | Prueba de "sin registro" | A: confiar en flags / B: forzar registry inalcanzable (`--no-index`; `npm_config_registry=http://127.0.0.1:9` + `--offline`) | B | ✅ B: un flag se puede perder en un refactor; un registry inalcanzable falla ruidoso |
| 6 | Preparación de `vendor/` para el pack | A: escribir en el árbol (como CI) / B: copiar el paquete a temp y preparar ahí | B | ✅ B: el script no muta el working tree |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) el script NUNCA instala desde un registro público ni requiere red; (2) NUNCA reporta PASS para un canal cuyo check no corrió; (3) no muta archivos trackeados (solo escribe el reporte en la ruta indicada); (4) la cobertura de registros públicos queda fuera de este script: `verify-release.ps1 -Smoke` (assets + sha256 + liveness, no instala) + clean-machine smoke manual de `PUBLISH.md` § Post-release verification §2 (instala).
- **Comandos de verificación:** `python scripts/verify_clean_installs.py --report <tmp>\full.json` → exit 0; `node scripts/docs/check-links.mjs && node scripts/docs/check-docs.mjs` → 0 errores.
- **Deuda pendiente:** el canal 4 (instaladores one-liner) sigue siendo dry-run + binario local: descargar el release exige red y es el gate post-release. Declarado con techo `ponytail:`.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-943: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS con steps pendientes · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | Siguiente tarea del plan file |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** negativo — este cambio elimina la deuda "certificación que no certifica" (falsa evidencia del gate Fase A) sin introducir deuda nueva. El único techo declarado (canal 4 dry-run/ binario local) ya existía y queda explícito con `ponytail:` en el código.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | `python scripts/verify_clean_installs.py` exit 0 con canales 1-3 desde artefacto real offline; `docs/dev/FASE-A.md` corregido; `node scripts/docs/check-links.mjs` + `check-docs.mjs` verdes |
| **Commit** | Commit atómico, conventional (`fix:`), task ID, solo `scripts/verify_clean_installs.py` + `docs/dev/FASE-A.md` (+ task file si el pipeline lo pide) |
| **Release** | N/A justificado: script de dev y doc de research; no cambia API pública, no toca motor, no cambia semver. El gate de release (assets + liveness) sigue en `verify-release.ps1`; la instalación real de registro es el smoke manual de `PUBLISH.md` §2. |

## Herramientas necesarias
- Terminal: `python` 3.14 (host), `pip`, `npm` 11.6 / `node` 26.8, `maturin` 1.15 (host), cargo cache poblado (offline build).
- Sin red: todos los checks nuevos son locales (`pip wheel`, `npm pack`, `npm install <tgz>`).

**Skills cargadas (SDP):**
- `campaign-executor` (base del task system) — el pipeline de una tarea completa.
- `writing-guidelines`, `writing-plans` (base de tipo Documentation según SDP).
- `incremental-implementation` (lifecycle BUILD) — un slice por canal, repo siempre verde.
- `test-driven-development` (lifecycle BUILD) — RED probe por canal antes del fix.
- `context-engineering` (lifecycle BUILD) — jerarquía Rules→Spec→Source→Error.
- `source-driven-development` (lifecycle BUILD) — flags de pip/npm verificados contra docs locales/`--help`, no de memoria.
- `documentation-skill` (Regla 3: se edita `docs/dev/FASE-A.md`) — frontmatter/links del repo.
- `progreso` (base) se carga al cierre.
- SDP v3: `pinned: []` (sin pins de policy en este entorno).

## Investigation Notes

**Paso 0 del plan (copiado, no re-derivado) y re-medido hoy con el árbol:**

| Canal | Qué usa hoy | Evidencia |
|-------|-------------|-----------|
| 1 Python | `PYTHONPATH=vantadb-python` (source tree) | `scripts/verify_clean_installs.py:119-124` |
| 2 TS/WASM | importa `vantadb/ts/dist/vantadb.js` local | `:173` |
| 3 Node native | importa `vantadb/native/index.js` local | `:269` |
| 4 CLI | solo `-DryRun` de `install.ps1`/`install.sh` | `:377-446` |
| 5 MCP | binarios de `target/` | `:525-531` |

- **0 hits** de `pip install` / `npm install` / `cargo install`; **0 referencias** del script en CI (20 workflows `.yml`).
- El reporte `docs/dev/reviews/2026-11-06-dx10-clean-installs-report.json` dice `overall_status: PASS`, 5/5. `docs/dev/FASE-A.md:23-27` lo cita como si cada canal hubiera instalado del registro (`pip install vantadb-py`, `npm install vantadb`, ...).
- **Estado del árbol hoy:** `vantadb/ts/dist/` existe (build TS completo), `vantadb/ts/vendor/` está VACÍO (build output gitignored que CI puebla: `.github/workflows/ci-fleet.yml:245-246` copia `vantadb/wasm/pkg` → `vendor/wasm` y corre `vendor-native.mjs`), `vantadb/native/index.js` + `.node` existen, `vantadb/wasm/pkg/` existe, `.venv` del repo tiene `vantadb_py 0.9.0` editable, `vantadb-python/.venv` tiene `0.10.0` editable y maturin 1.13.1, cargo registry cache poblado (1877 crates) → build offline viable.
- **RED probe del canal 1:** `python -c "import sys; sys.path.insert(0,'vantadb-python'); import vantadb; print(vantadb.__file__)"` → `...\vantadb-python\vantadb\__init__.py`. La aserción nueva "`vantadb.__file__` bajo `site-packages`" FALLA contra el approach viejo → el test RED existe y prueba lo correcto.
- **npm offline probado a mano:** `npm pack` de `vantadb/native` + `npm install <tgz>` con `npm_config_registry=http://127.0.0.1:9` y `--offline` → `added 1 package`, exit 0. Instalar un tgz local no consulta el registry.
- **El reporte 5/5 ya contaminó decisiones:** `docs/dev/FASE-A.md:19-27` y `:71` marcan "Instala en limpio certificado en los 5 canales" como ✅, y `:42` construye el GO/NO-GO de Fase A sobre eso.
- **`-DryRun` no prueba URL/descarga/checksum:** `install.ps1 -DryRun` solo imprime la cadena de instalación; el canal 4 no valida ni el asset ni el hash.

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% (implementación; cierre pendiente de review + commit) |

## Fase 1 — Evidencia de Debugging (tipo Bug/Fix)

- **Repro:** `python scripts/verify_clean_installs.py` → "5/5 CANALES PASADOS" sin ejecutar una sola instalación (0 hits de instaladores; canal 1 resuelve `vantadb` del árbol por `PYTHONPATH`).
- **Hipótesis:** los canales certifican el árbol fuente y binarios ya construidos, no los artefactos de distribución; por eso defectos de empaquetado (files/exports/metadata/prebuilts ausentes) son invisibles a la certificación.
- **1 variable controlada:** el origen del import del canal 1 (`PYTHONPATH` → wheel instalado en venv). Si con la misma DB y el mismo script de CRUD cambia el veredicto, la variable era la causa.
- **Test RED:** aserción `vantadb.__file__` contiene `site-packages` (+ `registry_install: false` en el reporte). Falla hoy (probe arriba), pasa solo con la instalación real.

## Fases explícitas — SECURITY | PERFORMANCE

- **SECURITY:** no aplica trust boundary nuevo: script local de dev, sin red, sin input de usuario más allá de rutas CLI, subprocess con argv fijo (sin shell). No agrega dependencias.
- **PERFORMANCE:** no toca hot path del motor. El build del wheel es la parte lenta (una vez, ~minutos); no hay optimización de runtime que hacer.

## Steps

### Step 1: Modelo de resultado + CLI del script
- **Archivos:** `scripts/verify_clean_installs.py`
- **Acción:** helpers (`run` argv-list, `clean_env` sin `PYTHONPATH`/`PYTHONHOME`/`PYTHONOPTIMIZE`, venv python, `LineReader` con timeout), modelo de canal con `status` PASS/FAIL/DEGRADED, `registry_install: false` y `artifact_source`; resumen con scope (`registry_installs: 0`, gate post-release) y exit codes 0/1/2; args `--only`, `--report`, `--keep`.
- **Verify:** `python -m py_compile scripts/verify_clean_installs.py; python scripts/verify_clean_installs.py --help` → ✅ (help OK)
- **Estado:** ✅ COMPLETED

### Step 2: Canal 1 — wheel real → venv limpio → `--no-index`
- **Archivos:** `scripts/verify_clean_installs.py`
- **Acción:** `pip wheel --no-deps --no-build-isolation` de `vantadb-python` con `CARGO_NET_OFFLINE=true`; `python -m venv` limpio; instalación `--no-index --find-links`; CRUD con el python del venv y env SIN `PYTHONPATH`; aserción `vantadb.__file__` en `site-packages`.
- **Verify:** `python scripts/verify_clean_installs.py --only 1 --report <tmp>\c1.json` → ✅ PASS (`local_wheel_built`, `clean_venv_created`, `installed_from_local_wheelhouse`, `sdk_crud_roundtrip`, `imported_from_venv_not_source_tree`; `vantadb.__file__=<tmp>\venv\Lib\site-packages\vantadb\__init__.py`)
- **Estado:** ✅ COMPLETED

### Step 3: Canales 2-3 — `npm pack` → instalación npm offline
- **Archivos:** `scripts/verify_clean_installs.py`
- **Acción:** copia temp de `vantadb/ts` (sin `node_modules`), `vendor/wasm` desde `vantadb/wasm/pkg`, `vendor/native` vía `vendor-native.mjs`, `npm pack`; app temp; `npm install <tgz>` con `npm_config_registry=http://127.0.0.1:9` + `--offline`; quickstarts WASM (`Client.open({backend:"wasm"})`) y native (`NativeVantaDB.connect`) con `import.meta.resolve` bajo `node_modules`.
- **Verify:** `python scripts/verify_clean_installs.py --only 2,3 --report <tmp>\c23.json` → ✅ ambos PASS (`npm_install_tarball_offline` exit 0 con registry inalcanzable; roundtrips OK)
- **Estado:** ✅ COMPLETED

### Step 4: Canales 4-5 — etiquetas honestas + DEGRADED
- **Archivos:** `scripts/verify_clean_installs.py`
- **Acción:** aserciones renombradas a lo que prueban (`install_ps1_dry_run_chain_parse`, ...), `artifact_source` declarado; sh ausente o binario ausente → DEGRADED (no PASS inventado); MCP por `LineReader` con timeout, stderr a archivo (un PIPE sin leer bloquea al server) y requests secuenciales.
- **Verify:** `python scripts/verify_clean_installs.py --only 4,5 --report <tmp>\c45.json` → ✅ ambos PASS (4: dry-run chain + `vanta-cli 0.10.0` CRUD; 5: initialize/tools-list/put/search/forget certificado con SHA-256)
- **Estado:** ✅ COMPLETED

### Step 5: Reporte con scope + etiqueta FASE-A + gates de docs
- **Archivos:** `scripts/verify_clean_installs.py`, `docs/dev/FASE-A.md`
- **Acción:** bloque `scope` en el reporte; `FASE-A.md` §Estado item 1, checklist y handoff corregidos (certificación offline de artefactos; registry real post-release); gates de docs.
- **Verify:** `python scripts/verify_clean_installs.py --report <tmp>\full.json` → ✅ exit 0, 5/5 PASS; `node scripts/docs/check-links.mjs` → ✅ 0 broken; `node scripts/docs/check-docs.mjs` → ❌ solo por `docs/dev/tasks/complete/FIND-173.md` (WIP ajeno, no se toca; mi task file quedó con frontmatter válido)
- **Estado:** ✅ COMPLETED

## Verification (medida al cerrar)

```
python scripts/verify_clean_installs.py --report %TEMP%\find943\full2.json
→ RESUMEN DX-10 (offline): 5/5 canales PASS (PASS)   exit 0
→ Canal 1  PASS  19.8s  wheel local → venv → --no-index → CRUD (site-packages)
→ Canal 2  PASS   6.4s  npm pack → install offline → WASM quickstart
→ Canal 3  PASS   6.5s  mismo tarball → native quickstart
→ Canal 4  PASS   1.7s  install.ps1/sh -DryRun + vanta-cli local
→ Canal 5  PASS   2.0s  MCP brain local (put/search/forget certificado)

Select-String scripts/verify_clean_installs.py -Pattern 'pip install','npm install','cargo install' → 1 hit
(:970, prosa del scope que documenta el smoke manual; 0 invocaciones de registro)
(Get-ChildItem .github/workflows -Filter *.yml).Count → 20; referencias al script en CI → 0 (1 comentario)

campaign_verify_cmd → exit -1 sin salida (bug del server, intermitente): el verify se corrió
por shell y pasó (arriba); se declara.
```

**Re-review P2-01 (ronda 1): ❌ cambios requeridos → aplicado.** El Required era real: la
certificación delegaba "instalación desde registros públicos" en `verify-release.ps1 -Smoke`,
que solo prueba **liveness** (GET a las URLs de metadata de los registros), baja el asset de
GitHub y valida sha256 + `vanta-cli --version`; **no instala** de PyPI/npm (esa instalación es
el clean-machine smoke manual de `PUBLISH.md` § Post-release verification §2). Corregido en 4
sitios (docstring del script, `scope.post_release`, y 3 de `FASE-A.md`). Además se adoptó el
opcional estructural: `clean_env()` apunta todos los proxies a `127.0.0.1:9` → cualquier llamada
de red accidental falla ruidosa aunque un refactor pierda `--no-index`/`--offline`. Full run
post-fix: **5/5 PASS, exit 0** con proxies envenenados. Declarado y NO tocado: `FASE-A.md:104`
(`vantadb-node`, nombre npm retirado → JS-01/FIND-454) y `FASE-A.md:122` (15 vs 16 tools →
FIND-949).

## Context Save Point
Nada pendiente: los 5 steps están ✅ y verificados, el review P2-01 aprobó (ronda 1 con
Required corregido) y queda el commit local.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (contexto fresco) — ronda 1: ❌ cambios requeridos; re-review: ✅ approve.
- **Premisa (H-07):** confirmada, re-ejecutada por el revisor (2026-12-15/16) — `Select-String ...` → **1 hit** (`:970`, prosa del scope, no invocación); workflows **20**, refs CI **0** (1 comentario). Sustancia: **0 instaladores de registro**; gate real = `verify-release.ps1 -Smoke` (assets + sha256 + liveness, **no instala**) + `PUBLISH.md § Post-release verification §2` (manual, **el que instala**).
- **Enfoque:** certificación offline del artefacto real (wheel local; tarball npm), etiquetas honestas por canal y `DEGRADED` ≠ `PASS`. Es el approach correcto frente a instalar del registro (exige red y credenciales).
- **Cómo se probó:** el revisor corrió el script completo dos veces (exit 0, 5/5), forzó el camino degradado (PATH sin npm → `DEGRADED`, exit 2, 0 PASS), re-corrió `check-links` (exit 0) y `check-docs` (rojo sólo por `FIND-173.md`, ajeno), y verificó que el working tree no se muta.
- **Checklist anti-hábitos tóxicos:** todos ✅; el único hallazgo (Required #1) fue wording que acreditaba a `-Smoke` una instalación que no hace → corregido en 4 sitios. 🟡 de cierre aplicados: Medición/Verification actualizadas (1 hit) y vendor determinista (siempre desde `vantadb/wasm/pkg`, excluyendo el `.gitignore` de wasm-pack, que npm pack honra y borraría todo el directorio).
- **Veredicto:** ✅ approve

## Dependencias
- Ninguna activa (wave 5). `FIND-906` figura como dep en el Backlog pero el plan la ejecuta standalone (`Uphill/Downhill: ⬆️ 0`).

## Notas

- **Premisa re-definida (no descartada):** el plan y el orquestador fijan que la certificación sea offline del artefacto real. La cobertura de registros públicos es post-release y doble: `scripts/verify-release.ps1 -Tag v<ver> -Smoke` (assets + checksums + liveness, **no instala**) + el clean-machine smoke manual de `PUBLISH.md` § Post-release verification §2 (**instala** de PyPI/npm). La fila original del Backlog pedía "un canal por registro real + gate en CI"; eso es el gate post-release y `FIND-906` (CI), fuera de esta zona.
- **El reporte histórico no se pisa:** se genera `<fecha>-dx10-clean-installs-report.json` (o `--report`). La verificación del cierre escribe en temp.
- **`-DryRun` del canal 4** sigue sin probar URL/descarga/checksum: techo declarado.
- **Zona exclusiva:** solo `scripts/verify_clean_installs.py` y `docs/dev/FASE-A.md` (+ este task file). No se toca `Backlog.md`, `llms.txt`, `docs/pipeline-state.json`, el plan ni el reporte de auditoría 2026-12-11.
