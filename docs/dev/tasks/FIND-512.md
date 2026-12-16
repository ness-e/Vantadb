---
title: "FIND-512: dependabot.yml apunta a paths muertos"
kind: task
status: in-progress
description: "Retarget de las 2 entradas npm de dependabot (/vantadb-ts, /vantadb-node) a los directorios reales tras FIND-1101 (vantadb/ts, vantadb/native); todos los directory: del fichero deben existir con su manifiesto del tipo esperado"
tags: [dependabot, ci, dependencies, config]
---

# FIND-512: dependabot.yml apunta a paths muertos

## Metadata
- **Plan file:** [2026-12-16-backlog-codigo-workspace-4.md](../plans/2026-12-16-backlog-codigo-workspace-4.md) (Task 8)
- **Fuente:** fila `FIND-512` del plan (Backlog.md)
- **Esfuerzo:** 🟡 1d (Appetite 1d)
- **Prioridad:** 🟡 Media
- **Tipo:** CI config (YAML)
- **Turns estimados:** 6
- **Medición:** `rg -n 'vantadb-node|vantadb-ts' .github/dependabot.yml` → 3 matches (2 `directory:` + 1 comentario); `Test-Path vantadb-ts` / `Test-Path vantadb-node` → False
- **Creado:** 2026-12-16T12:27
- **last-synced:** 2026-12-16T12:35
- **Estado:** ⏳ IN PROGRESS (task status; no confundir con el estado de ejecución C0)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 1 step (cierre)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | GitHub Dependabot service (lee `.github/dependabot.yml` de la rama default); nada en el repo importa este fichero. Docs históricas que lo citan: `docs/dev/avance/auditoria/dependencias.md`, `docs/dev/avance/activo/ci-cd.md`, reviews/tasks de auditoría de deps (solo lectura). |
| Callees | Los directorios/manifiestos a los que apunta: `/` (`Cargo.toml`, `.github/workflows/`), `/vantadb-python/pyproject.toml`, `/vantadb/ts/package.json`+lock, `/vantadb/native/package.json`+lock, `/vantadb/ts/examples/{langchain,llamaindex,vercel-ai}/package.json`, `/providers/{ollama,openai,litellm}/{Cargo.toml,pyproject.toml}` |
| Implicaciones | Sin cambio de contrato público, performance, memoria ni serialización. Sin migración de datos. Efecto único: Dependabot vuelve a poder abrir PRs en los directorios correctos. GitHub lee la config de la rama default (`main`): el fix surte efecto al llegar a `main` vía PR `develop → main` (Regla 7). No se mergean los PRs viejos (#254/#271 CLOSED, sin merge): sus bumps ya están en los locks. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.github/dependabot.yml` (267 L), `docs/dev/plans/2026-12-16-backlog-codigo-workspace-4.md` (Task 8), `.opencode/task-system/prompts/pipeline-full.md`, `.opencode/rules/release-ci.md`, `.opencode/references/definition-of-done.md`, `.opencode/references/clean-code-clean-architecture.md` (Apéndice V)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** GitHub Dependabot service (consumidor externo); `target-branch: develop` y los manifiestos por entrada (`Cargo.toml` raíz, `vantadb-python/pyproject.toml`, `vantadb/ts/package.json`, `vantadb/native/package.json`, `vantadb/ts/examples/*/package.json`, `providers/*/{Cargo.toml,pyproject.toml}`)
- **Archivos que referencian a los editados (referencias entrantes):** `rg -l 'dependabot\.yml'` → solo docs históricos (avance, reviews, plans, task files). Ningún workflow ni script depende de las líneas `directory:`.
- **Veredicto impacto:** bajo — 2 líneas de path + 1 comentario en config; ningún consumidor interno; la verificación es Test-Path de cada directorio + parse YAML.

## Contrato

"cada `directory:` de `.github/dependabot.yml` existe en el árbol actual (`Test-Path` → True, con manifiesto del tipo esperado) y `rg -n 'vantadb-node|vantadb-ts' .github/dependabot.yml` → 0; el YAML parsea (`yaml.safe_load`, 14 updates)"

## Spec (SDD)

No es feature-add (Phase 1b): no agrega símbolos/contratos públicos nuevos ni capabilities; corrige paths de config existentes. Decisiones técnicas del slice, resueltas por evidencia:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Destino de la entrada npm de TS | A: `/vantadb/ts` (dir real, `package.json` name `vantadb`) / B: quitar la entrada | A | ✅ decidido-por-evidencia (`Test-Path vantadb/ts/package.json` → True; el lock con deps vive ahí) |
| 2 | Destino de la entrada npm native | A: `/vantadb/native` (dir real, `package.json` name `vantadb-node`) / B: quitar la entrada | A | ✅ decidido-por-evidencia (`Test-Path vantadb/native/package.json` → True) |
| 3 | Comentario `:73` con los paths viejos | A: actualizarlo a los nuevos / B: dejarlo | A | ✅ decidido-por-evidencia (acceptance exige `rg` → 0; el comentario es el tercer match) |
| 4 | PRs #254/#271 | A: no tocarlos (CLOSED, bumps ya en locks) / B: reabrir/mergear | A | ✅ decidido-por-evidencia (`gh pr view` → CLOSED/null; vite 8.3.8 ≥ 8.3.4 en el lock; mergear ramas de octubre = downgrades) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** ningún `directory:` puede apuntar a un path inexistente o sin manifiesto del tipo esperado (`npm` → `package.json`, `cargo` → `Cargo.toml`, `pip` → `pyproject.toml`); no se agregan ni quitan entradas ni se cambian limits/target-branch en esta tarea; el YAML debe seguir parseando.
- **Comandos de verificación:** `rg -n 'vantadb-node|vantadb-ts' .github/dependabot.yml` → 0; loop `Test-Path` de cada `directory:` → todos True; `python -c "import yaml; yaml.safe_load(open('.github/dependabot.yml', encoding='utf-8'))"` → OK (14 updates); `node dev-tools/check-harness-contract.mjs --root .` → harness contract holds.
- **Deuda pendiente:** ninguna.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado `# FIND-512: ...` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia |
| `nextTask` | Siguiente tarea del plan file |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda (corrección de config; no se introduce deuda nueva y no hay deuda existente que pagar en este scope).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅: `rg` → 0 + `Test-Path` de cada directory + YAML parsea. Capa determinista no aplica (no hay código Rust/Python tocado) — justificado en Notas. |
| **Commit** | Commit atómico (2 paths: `.github/dependabot.yml` + task file), conventional `fix(ci):`, diff limpio, verificación mecánica registrada. |
| **Release** | N/A — config de Dependabot; surte efecto cuando la config llega a la rama default. Sin changelog user-visible (no cambia API ni comportamiento del producto). |

## Herramientas necesarias
- Shell (PowerShell): `rg`, `Test-Path`, `python` (yaml), `node`
- No hay MCP de Rust involucrado (config YAML)

**Skills cargadas (SDP):** campaign-executor (base), progreso (base), ci-cd-and-automation (policy pin CI/release), git-workflow-and-versioning (policy pin CI/release), doubt-driven-development (base), incremental-implementation (lifecycle BUILD), test-driven-development (lifecycle BUILD), context-engineering (lifecycle BUILD)

## Investigation Notes
- Paso 0 del plan (2026-12-16): `#254` y `#271` CLOSED desde 2026-10-21 sin mergear; bumps ya en los locks; el diagnóstico «bloqueados» se corrigió en FIND-470. Re-medido acá: `gh pr view 254/271 --json state,mergedAt` → `CLOSED`/`null`; `vantadb/ts/package-lock.json` → vite 8.3.8 (≥ 8.3.4).
- FIND-1101 movió los paquetes JS a `vantadb/{ts,native,wasm}`; `vantadb/ts/package.json` se llama `vantadb` y `vantadb/native/package.json` se llama `vantadb-node` (nombre de PAQUETE, no de directorio) — por eso el match de `rg` sobre el nombre de paquete no es el criterio: el criterio es el `directory:`.
- `python -c "import yaml; yaml.safe_load(open('.github/dependabot.yml'))"` falla en Windows por encoding default cp1252 (UnicodeDecodeError), no por el YAML: con `encoding='utf-8'` parsea (14 updates). Se declara sobre la variante utf-8.
- GitHub lee `dependabot.yml` de la rama default del repo; `target-branch: develop` solo controla dónde se abren los PRs.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 3 steps |
| % completado | 0% |

## Fase 1 — Evidencia de Debugging (solo tipo Bug)

No aplica: no es bug de código; es config con paths muertos verificados mecánicamente (Test-Path) y con acceptance definition explícita.

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — no aplica: config de Dependabot sin input de usuario, sin auth, sin datos, sin dependencias nuevas ni FFI. Superficie de supply chain: solo se retargetea el monitoreo; no se cambia ningún límite.
- [ ] **PERFORMANCE** — no aplica: no hay hot path ni código ejecutado; el cambio es metadata de config leída por un servicio externo.

## Steps

### Step 1: Retarget de las 2 entradas npm + comentario
- **Archivos:** `.github/dependabot.yml`
- **Acción:** `directory: "/vantadb-ts"` → `"/vantadb/ts"` (:80); `directory: "/vantadb-node"` → `"/vantadb/native"` (:96); comentario `:73` con los paths viejos → paths nuevos.
- **Verify:** `rg -n 'vantadb-node|vantadb-ts' .github/dependabot.yml` → 0
- **Step status:** ✅ DONE — `rg` exit 1 (0 matches).

### Step 2: Verificación mecánica completa (YAML + directorios + harness)
- **Archivos:** ninguno (solo lectura)
- **Acción:** parse YAML (utf-8); loop `Test-Path` de cada `directory:` con manifiesto esperado por ecosystem; `node dev-tools/check-harness-contract.mjs --root .`.
- **Verify:** todos los checks en verde (ver `## Contrato`)
- **Step status:** ✅ DONE — 14/14 directories con manifiesto OK; `yaml.safe_load` (utf-8) → 14 updates; harness contract holds (16 checks).

### Step 3: Cierre (DoD, review distinto, commit local, progreso)
- **Archivos:** `docs/dev/tasks/FIND-512.md`
- **Acción:** DoD 3 niveles; review P2-01 por agente distinto (vanta-review); commit local vía `dev-tools/git-commit-isolated.ps1`; `skill progreso`.
- **Verify:** commit local creado y verificado por contenido; sin push.
- **Step status:** ✅ DONE — review APPROVE registrado en §Review; commit local de este step (hash en RESULTADO/recitation); push NO ejecutado (Regla 7).

## Dependencias
- Ninguna (wave 1, sin bloqueantes).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente, contexto fresco; sesión `ses_d804d70adffeluhyirGvwQ3ZwO`)
- **Premisa (H-07):** confirmada — re-ejecutada por el revisor: `git show HEAD:.github/dependabot.yml | rg 'vantadb-node|vantadb-ts'` → 3 matches vs working tree 0; `Test-Path vantadb-ts`/`vantadb-node` → False; `gh pr view 254/271 --json state,mergedAt` → CLOSED/null; `vantadb/ts/package-lock.json` → vite 8.3.8 ≥ 8.3.4.
- **Enfoque:** retargetear (no quitar) es lo mínimo correcto: ambos directorios existen con manifiesto y lock; quitar dejaría los paquetes sin monitoreo. Actualizar el comentario era necesario porque el acceptance es `rg` → 0 y era el tercer match.
- **Cómo se probó:** el revisor re-ejecutó los 4 comandos del contrato (rg → 0; 14/14 directories+manifiestos; YAML 14 updates; harness contract holds 16 checks) sin confiar en el auto-reporte.
- **Modelo del revisor:** pin original sin cuota → fallback al modelo de la sesión (subq-savant-1.4-free) por el protocolo AGENTS.md §Fallback. El CONTEXTO es independiente (subagente fresco, reviewer_context ≠ author_context) pero el MODELO coincide con el ejecutor: por regla 4 del protocolo, el veredicto se marca **review no independiente a nivel modelo**; queda pendiente una segunda revisión con modelo distinto o revisión humana (la humana precede al push/merge del owner).
- **Checklist anti-hábitos tóxicos** (verificado por el revisor):
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial.
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Verificar cobertura SDP (v3): `SKILLS_CARGADAS` cubre el dominio (CI config).
- **Veredicto:** ✅ approve (0 hallazgos Critical/Required; 1 observation fuera de scope: `vantadb/wasm/pkg*` con `package.json` sin entrada en dependabot → no se toca acá)

## Notas
- La capa determinista (clippy/fmt/nextest) no aplica a este diff: no toca código Rust/Python/TS, solo YAML de config. Se corre igual `node dev-tools/check-harness-contract.mjs --root .` como gate del área.
- Los PRs abiertos/cerrados de Dependabot en GitHub (cerrar/mergear) son acción del owner: esta tarea NO los toca.
- NOTICED BUT NOT TOUCHING: `vantadb/wasm/pkg*/README.md` y docs históricas citan `vantadb-ts/README.md` (path muerto tras FIND-1101); `llms.txt:87,412` cita dirs viejos (off-limits en esta tarea). No se tocan: fuera de la zona exclusiva.
- `python -c "...open('.github/dependabot.yml')"` sin `encoding='utf-8'` falla por cp1252 en Windows; se usa la variante utf-8 y se declara.
