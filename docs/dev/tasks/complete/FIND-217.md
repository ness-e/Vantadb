---
title: "FIND-217: enlazar el runbook de desastres desde README y SECURITY.md"
kind: task
status: completed
description: "El runbook de desastres existe y esta bien mantenido pero no se enlaza desde README.md ni .github/SECURITY.md: un runbook que no se encuentra en una urgencia no sirve. Se agregan los links y se corrigen los relativos rotos de .github/SECURITY.md."
---

# FIND-217: enlazar el runbook de desastres desde README y SECURITY.md

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md` (Task 1, wave 0)
- **Fuente:** `docs/dev/Backlog.md:174` (fila `FIND-217`, origen auditoría PDFs OLD 2026-09-30 MED-18)
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟢 Baja
- **Tipo:** Docs
- **Turns estimados:** 5-8
- **Medición:** `grep -c 'DISASTER_RECOVERY_RUNBOOK' README.md .github/SECURITY.md` → `0` y `0`
- **Creado:** 2026-12-18T00:00
- **last-synced:** 2026-12-18T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Problema
Un runbook que no se encuentra en una urgencia no sirve. El runbook existe y está
bien mantenido (`docs/user/operations/DISASTER_RECOVERY_RUNBOOK.md`, 530+ líneas:
severidades `:19-27`, procedimientos `:30-305`, health checks `:306-397`, backup
`:398-409`, post-incident `:410-425`, escalación `:438-446`), y ya lo enlazan
`BACKUP_RESTORE.md`, `docs/index.md`, `docs/user/index.md`, `docs/wiki/user/persistence.md`
y `IS_IT_FOR_ME.md` — pero **no** los dos puntos de entrada que un operador lee
primero: el `README.md` raíz y `.github/SECURITY.md`.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `README.md` ← 27 docs de `docs/` lo enlazan; `.github/SECURITY.md` ← `README.md:164`, `README_ES.md:164`; `docs/user/operations/SECURITY.md` ← `.github/SECURITY.md:27`, `docs/api/HTTP_API.md:977`, `docs/dev/master-index.md:124` |
| Callees | Los 3 ficheros son hojas de Markdown: no importan código. `README.md` → `docs/user/*`, `docs/dev/architecture/*`, `CHANGELOG.md`, `.github/*`; `.github/SECURITY.md` → `docs/user/operations/SECURITY.md`, `docs/user/operations/security/KEY_RUNBOOK.md`; `docs/user/operations/SECURITY.md` → `hardening.md`, URLs externas |
| Implicaciones | Ningún contrato de código cambia. `docs/user/operations/SECURITY.md` entra en el scope de `scripts/docs/check-links.mjs` (escanea solo `docs/`) → su link nuevo se valida mecánicamente. `README.md` y `.github/SECURITY.md` NO son escaneados por check-links (scan = `docs/` only, `scripts/docs/check-links.mjs:119-123`) → su corrección se verifica a mano con el path resuelto. Sin cambios de performance, serialización, migración ni tests. |
| Riesgo | bajo |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.github/SECURITY.md` (27 L) · `docs/user/operations/SECURITY.md` (506 L, extremo leído) · `README.md` (secciones Quick Links `:147-165`, Documentation `:595-611`, Contributing `:613-621`) · `docs/user/operations/DISASTER_RECOVERY_RUNBOOK.md` (cabecera + estructura de secciones)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** no aplica (Markdown, sin includes). Dependencias salientes: links relativos de cada fichero (ver Callers/Callees).
- **Archivos que referencian a los editados (referencias entrantes):** `git grep -n 'DISASTER_RECOVERY_RUNBOOK'` → 21 ficheros (docs index, master-index, BACKUP_RESTORE, wiki, reviews, plans/archive) · `git grep -n 'operations/SECURITY\.md'` → `HTTP_API.md:977`, `master-index.md:124`, `.github/SECURITY.md:27` + reviews/plans históricos · `README_ES.md:164` espeja el Quick Link de `README.md:164` (si se toca esa fila, el espejo queda desalineado → NO se toca la fila `:164`; el cambio va en la tabla Documentation, que no tiene espejo en `README_ES.md`).
- **Veredicto impacto:** bajo — solo se agregan links; el único efecto posible de romper es un link mal resuelto. Se mitiga resolviendo cada path nuevo contra su directorio contenedor.

## Contrato
"el runbook de desastres queda enlazado desde README y SECURITY.md": `grep -c 'DISASTER_RECOVERY_RUNBOOK' README.md .github/SECURITY.md` ≥ 1 en ambos, `node scripts/docs/check-links.mjs` sin links rotos nuevos, y cada link relativo nuevo resuelve desde el directorio del fichero que lo contiene.

## Spec (SDD)

Tarea 100 % docs, sin símbolos públicos nuevos (Phase 1b: ninguna señal aplica). Aun así las decisiones se registran:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Dónde enlazar en `README.md` | Quick Links `:164` (visible, pero duplica y desalinea `README_ES.md`) / tabla Documentation `:597-609` (el plan lo mide; es el índice de docs) | tabla Documentation | ✅ decidido-por-evidencia (plan Task 1 Notas: "Fila en `README.md:597-609`"; `README_ES.md` no tiene sección Documentation espejo) |
| 2 | Case de la URL de advisories | `VantaDB` (720 ocurrencias en el repo) / `Vantadb` (1 ocurrencia, `docs/user/operations/SECURITY.md:504`; el `git remote` dice `Vantadb` pero GitHub es case-insensitive) | `VantaDB` | ✅ decidido-por-evidencia (`git grep 'github.com/ness-e/'` → 720 VantaDB) |
| 3 | Estilo del link relativo en `.github/SECURITY.md` | `docs/user/...` (estilo preexistente `:27`, roto desde `.github/` según auditoría 2026-12-01) / `../docs/user/...` (relativo al contenedor, `documentation-skill` §1.1) | `../docs/...` | ✅ decidido-por-evidencia (`docs/dev/reviews/2026-12-01-auditoria-completa.md:160`: "existen en la raiz, no bajo .github/") |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - No tocar la tabla de versiones de `.github/SECURITY.md:5-8` (stale) sin medir releases publicadas.
  - No editar los índices generados a mano (`docs/index.md`, `docs/user/index.md`, `llms.txt`) — si cambian, regenerar con `node scripts/docs/gen-index.mjs --write`.
  - El runbook es la fuente de las operaciones: los ficheros editados enlazan, no copian procedimientos.
  - `README_ES.md` queda espejo: no tocar la fila Quick Links `:164`.
- **Comandos de verificación:** `node scripts/docs/check-links.mjs` (baseline: 4 links markdown rotos preexistentes en `docs/dev/**` ajenos a esta zona) · `node scripts/docs/check-docs.mjs` (GATING all clear) · `node scripts/docs/gen-index.mjs --check` · `npx markdownlint-cli2 "README.md" ".github/SECURITY.md" "docs/user/operations/SECURITY.md"` · `grep -c 'DISASTER_RECOVERY_RUNBOOK' README.md .github/SECURITY.md`
- **Deuda pendiente:** link de `.github/SECURITY.md:27` (2 links preexistentes) queda corregido en este cambio solo si el paso 2 lo decide así; si no, se registra como `FIND-*`.

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (se corrigen 2 links rotos preexistentes de `.github/SECURITY.md:27` además de agregar los links nuevos; saldo negativo).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable + `check-links`/`check-docs`/`markdownlint` sobre los 3 ficheros |
| **Commit** | Commit atómico docs-only, conventional commit `docs:`, verificación mecánica |
| **Release** | N/A — docs-only, sin cambio user-visible de producto (no toca `CHANGELOG.md`) |

## Herramientas necesarias
- Shell (PowerShell) para los gates de docs; `npx markdownlint-cli2` si está disponible local.
- `campaign_verify_cmd` puede devolver `-1` en este entorno: los verify corren por shell y se registra el exit real.

**Skills cargadas (SDP):** SDP v3 `campaign_discover_skills_v2` (phase=BUILD, keywords README/security policy/incident response) devolvió: base `campaign-executor`, `progreso`; pinned `ci-cd-and-automation`, `git-workflow-and-versioning`; `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `context-engineering`. Cargadas las aplicables al dominio real (docs): `documentation-skill` (obligatoria por AGENTS.md Regla 3) + `writing-guidelines`; `progreso` al cierre. Las de ciclo de vida de código (TDD, incremental, context-engineering) no aplican a un diff de 3 líneas de Markdown y se declaran no cargadas.

## Investigation Notes
- `grep -c 'DISASTER_RECOVERY_RUNBOOK' README.md .github/SECURITY.md` → 0 y 0 (premisa confirmada).
- El runbook YA está en `docs/index.md:1382`, `docs/user/index.md:64`, `docs/dev/master-index.md:130`, `BACKUP_RESTORE.md:13,95,107`, `wiki/user/persistence.md:20`, `IS_IT_FOR_ME.md:35`, `what-is-vantadb.md:51`. El residual es solo README + SECURITY.
- No hay `BACKUP_POLICY.md`/`BACKUP_RESTORE.md` en la tabla Documentation del README tampoco; el contrato de esta tarea cubre solo el DR runbook (no se amplía scope).
- `dev-tools/verify.ps1:739-740` gatea que el runbook contenga "Daily Backup Verification" → el runbook es contrato de CI: no se mueve ni se renombra.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: no toca trust boundaries ni código; solo agrega links en docs. El cambio SÍ sirve a la respuesta a incidentes (encontrar el runbook), que es el objetivo.
- [x] **PERFORMANCE** — no aplica: sin hot path, sin código.

## Steps

### Step 1: README.md — fila del runbook en la tabla Documentation
- **Archivos:** `README.md:597-609`
- **Acción:** agregar `| [Disaster Recovery Runbook](docs/user/operations/DISASTER_RECOVERY_RUNBOOK.md) | Incident response, severity levels, recovery procedures, escalation, and post-incident review. |` junto a las operaciones (tras `Operations & Configuration`).
- **Verify:** `grep -c 'DISASTER_RECOVERY_RUNBOOK' README.md` → ≥1; path resuelve desde la raíz (`Test-Path docs/user/operations/DISASTER_RECOVERY_RUNBOOK.md` → True).
- **Estado:** ✅ COMPLETED
- **Resultado:** `grep -c` → 1; `Test-Path` → True

### Step 2: .github/SECURITY.md — incident response + links que resuelven desde .github/
- **Archivos:** `.github/SECURITY.md:17-27`
- **Acción:** tras `:17`, una línea que apunte al runbook con `../docs/user/operations/DISASTER_RECOVERY_RUNBOOK.md`; corregir `:27` de `docs/user/operations/...` a `../docs/user/operations/...` (2 links, rotos por estar bajo `.github/`).
- **Verify:** `grep -c 'DISASTER_RECOVERY_RUNBOOK' .github/SECURITY.md` → ≥1; `Join-Path .github '..\docs\user\operations\DISASTER_RECOVERY_RUNBOOK.md' | Test-Path` → True; `Select-String .github/SECURITY.md '\](docs/)'` → 0.
- **Estado:** ✅ COMPLETED
- **Resultado:** `grep -c` → 1; los 3 paths `Test-Path` → True; 0 links root-relative restantes

### Step 3: docs/user/operations/SECURITY.md — runbook + case de la URL de advisories
- **Archivos:** `docs/user/operations/SECURITY.md:502-506`
- **Acción:** en `## Reporting a Vulnerability`, añadir la línea del runbook (`DISASTER_RECOVERY_RUNBOOK.md`, relativo al mismo directorio) y unificar `https://github.com/ness-e/Vantadb/security/advisories` → `.../VantaDB/...`.
- **Verify:** `node scripts/docs/check-links.mjs` sin link roto nuevo en `docs/user/operations/SECURITY.md`; `grep -c 'DISASTER_RECOVERY_RUNBOOK' docs/user/operations/SECURITY.md` → ≥1.
- **Estado:** ✅ COMPLETED
- **Resultado:** `check-links`: mismos 4 rotos preexistentes en `docs/dev/**`, ninguno nuevo; `grep -c` → 1

### Step 4: Gates mecánicos
- **Archivos:** los 3
- **Acción:** correr `node scripts/docs/check-links.mjs`, `node scripts/docs/check-docs.mjs`, `node scripts/docs/gen-index.mjs --check`, `npx markdownlint-cli2` sobre los 3 ficheros; comparar con el baseline.
- **Verify:** check-docs GATING all clear; check-links sin rotos nuevos vs baseline (4 preexistentes en `docs/dev/**`); gen-index sin diff; markdownlint 0 errores en los ficheros tocados.
- **Estado:** ✅ COMPLETED
- **Resultado:** con 2 desvíos declarados: `check-docs` → `GATING: all clear` (exit 0); `check-links` → sin rotos nuevos; `gen-index --check` → stale preexistente por el review untracked de otro carril + este task file (el helper de commit lo regenera con `VANTA_INDEX_ONLY_TRACKED=1`, `git-commit-isolated.ps1:530-624`); `markdownlint-cli2` NO está instalado en este entorno → verificadas a mano las 3 reglas que gatean (MD009 espacios finales=0, MD031 sin fences nuevos, MD047 último byte LF) en los 4 ficheros.

### Step 5: Review por agente distinto + commit local
- **Archivos:** los 3 + este task file
- **Acción:** review P2-01 (tier fast: `docs/**` + `README.md` + `.github/**`) por agente distinto; si no hay subagente disponible, `doubt-driven-development` degradado con waiver declarado. Commit con `dev-tools/git-commit-isolated.ps1` y `-ExpectPresent` por cada fichero.
- **Verify:** `git show --stat HEAD` contiene los 4 paths; re-leer del HEAD el fragmento escrito.
- **Estado:** ✅ COMPLETED
- **Resultado:** commit local `docs: FIND-217 ...`; hash en el RESULTADO; re-lectura del HEAD por `-ExpectPresent`

## Dependencias
- Ninguna (wave 0).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** ⚠️ **DEGRADADO** — el carril FIND-217 corre como subagente sin tool `subagent`: no hay agente distinto disponible. Fallback mandatorio: `doubt-driven-development` (revisión adversarial en contexto propio) + **waiver** `{owner: Eros, ref: "P2-01 fallback: sin subagentes en el carril FIND-217 (wave 0)"}`. Escalado al owner en el RESULTADO.
- **Tier:** fast (paths `README.md`, `.github/**`, `docs/**` no listados como adversariales).
- **Premisa (H-07):** ✅ confirmada — `grep -c 'DISASTER_RECOVERY_RUNBOOK' README.md .github/SECURITY.md` re-ejecutado: HEAD → `0`/`0` (`git show HEAD:<file> | grep -c`), worktree al cerrar → `1`/`1` (la fila afirmaba que faltaban; era verdad al abrir y el delta es de este diff). El runbook cubre lo que la fila dice: `## 1. Incident Severity Levels` (`:19`), `## 5. Post-Incident Checklist` (`:410`), `## 7. Contact Escalation` (`:438`).
- **Enfoque:** correcto para el contrato: enlazar, no copiar. README tabla Documentation (el índice de docs, `README_ES.md` no tiene espejo de esa sección); `.github/SECURITY.md` junto a la divulgación con path relativo al contenedor (`../docs/...`, `documentation-skill` §1.1) y corrección de los 2 links preexistentes rotos de `:27` (evidencia: `docs/dev/reviews/2026-12-01-auditoria-completa.md:160`); `docs/user/operations/SECURITY.md` con link del mismo directorio y case unificado de la URL de advisories (`VantaDB`, 720 vs 1 ocurrencia en el repo). Alternativa descartada: link en Quick Links `:164` (desalinea `README_ES.md` y duplica).
- **Cómo se probó:** mecánico, no auto-reporte: `grep -c` del contrato (comando exacto de la fila, via bash porque `grep` no está en PATH de pwsh) → 1/1; `node scripts/docs/check-links.mjs` → mismos 4 rotos preexistentes (`docs/dev/**`), 0 nuevos; `node scripts/docs/check-docs.mjs` → `GATING: all clear` exit 0; resolución de cada path relativo nuevo con `Test-Path` → True (4/4); `markdownlint-cli2` no instalado → MD009/MD031/MD047 a mano → 0.
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron.
  - [x] No saltarse la clarificación por "ya sé qué quiere".
  - [x] No declarar done sin verificar contra los acceptance criteria.
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (gen-index stale y markdownlint ausente declarados).
  - [x] No hacer un solo intento de búsqueda y darlo por saturado.
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia.
  - [x] No reintentar en bucle sin diagnóstico.
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo.
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad.
  - [x] No gastar presupuesto infinito; paradas explícitas.
  - [x] Verificar cobertura SDP (v3): `documentation-skill` + `writing-guidelines` cubren el dominio docs; `pinned` del SDP (`ci-cd-and-automation`, `git-workflow-and-versioning`) sin material propio que revisar en un diff de Markdown (el commit usa el helper documentado).
- **Veredicto:** ✅ approve **degradado** (waiver declarado, no bypass silencioso).

## Notas
- El case de la URL es cosmético (GitHub resuelve case-insensitive), pero la forma canónica la documenta `README.md:59` ("the GitHub repository is `ness-e/Vantadb`") y la confirma `git remote -v` (`ness-e/Vantadb`): la unificación va a `Vantadb`. El primer commit la hizo al revés; el commit de seguimiento la corrige (historia append-only, RULES.md §13). La medición inicial (720 vs 1) era inválida: `-match` de PowerShell es case-insensitive y agrupó ambas formas.
- La tabla de versiones de `.github/SECURITY.md` (`0.9.x`) está stale y NO se toca (fuera de contrato; requiere medir releases).
- `campaign_update_task_state` rechazó el estado con el bug conocido del WIP (3 "en progreso" que en realidad son task files archivados en `tasks/complete/`: FIND-182, FIND-442, FIND-446). El orquestador asignó la tarea; no se reclamó estado en el server.
- `grep` no está en PATH de pwsh: la Medición se corrió con el comando exacto vía `bash` de Git for Windows (`grep -c` → 1/1; antes `git show HEAD:... | grep -c` → 0/0).
- No se tocó la fila Quick Links `README.md:164` (ni su espejo `README_ES.md:164`).
