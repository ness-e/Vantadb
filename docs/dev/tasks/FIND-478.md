---
title: "FIND-478: sync de release con adds explícitos"
kind: task
status: active
description: "El step de sync del Release PR usaba `git add -A`; se reemplaza por adds explícitos de los 23 paths que `sync-workspace-version.mjs --write` puede tocar, derivados del propio script y verificados por contrato rg + actionlint"
tags: [vantadb, release, ci]
---

# FIND-478: sync de release con adds explícitos

## Metadata
- **Plan file:** [2026-12-12-backlog-codigo-rapido.md](../plans/2026-12-12-backlog-codigo-rapido.md) (Task 3, wave 0)
- **Fuente:** plan file Task 3 / fila `FIND-478` del Backlog
- **Esfuerzo:** 🟢 1h · **Prioridad:** 🟢 · **Cynefin:** 🟦 · **Appetite:** max 1h
- **Tipo:** CI (GitHub Actions) · **Gate:** ✅ DO (lote del usuario)
- **Medición:** `rg -n 'git add -A' .github/workflows/release.yml` → `144: git add -A` (2026-12-12, antes) → sin matches (al cerrar)
- **Creado:** 2026-12-12
- **Estado:** ⏳ IN PROGRESS — implementación y verify hechos; review `vanta-review` pendiente
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | job `release-plz-pr` de `.github/workflows/release.yml` (step "Sync workspace version…") |
| Callees | `scripts/docs/sync-workspace-version.mjs` → `scripts/docs/gen-surface-manifest.mjs`, `scripts/docs/gen-index.mjs` |
| Implicaciones | Solo cambia qué se stagea en el commit de sync del Release PR. No toca schema, API ni runtime. Un pathspec inexistente aborta el step (`set -e`) — fail-closed, nunca un commit parcial silencioso |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.github/workflows/release.yml`, `scripts/docs/sync-workspace-version.mjs`, `.opencode/rules/release-ci.md`, `.opencode/references/clean-code-clean-architecture.md`, `docs/dev/plans/2026-12-12-backlog-codigo-rapido.md`
- **Archivos referenciados hacia dentro:** `release.yml` usa `./.github/actions/rust-setup` y el script de sync; el script importa `./lib.mjs` y ejecuta los dos generadores
- **Archivos que referencian a los editados:** el script de sync se invoca desde `release.yml:140`, `docs-gates.yml:356-359` (self-test + check) y `Justfile:171` (medido 2026-12-12)
- **Veredicto impacto:** bajo — el workflow es entry point de Actions (sin imports); ningún otro workflow edita este fichero

## Contrato

`rg -n 'git add -A' .github/workflows/release.yml` sin matches (adds explícitos de los targets declarados) + `actionlint .github/workflows/release.yml` exit 0.

## Spec

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Forma del add | A) Enumeración 1:1 con `buildTargetSpecs()`: auditable contra el script, drift si el script suma un target / B) globs de familia (`integrations/*/pyproject.toml`): auto-cubre altas, puede stagear un fichero que el script no sincroniza / C) `git add -u`: nunca aborta, pero stagea cualquier tracked modificado (incluido lo que release-plz dejó en el árbol) — reintroduce la clase de bug | A | ✅ decidido-por-evidencia: el propósito es acotar el stage a lo que el script escribe (`sync-workspace-version.mjs:348-441`); C se descarta por eso; el drift futuro de A se mitiga con comentario en el workflow que cita el script como fuente |

## Invariantes de dominio

- **Invariantes a preservar:** el step sigue commiteando SOLO lo escrito por el sync; el `git push` autenticado por `GH_TOKEN` queda intacto; no se toca ningún otro workflow.
- **Comandos de verificación:** `rg -n 'git add -A' .github/workflows/release.yml` → exit 1 · `actionlint .github/workflows/release.yml` → exit 0 · `node scripts/docs/check-docs.mjs` → exit 0
- **Deuda pendiente:** ninguna

## Steps

### Step 1: derivar los targets del script
- **Archivos:** `scripts/docs/sync-workspace-version.mjs` (solo lectura)
- **Acción:** leer `buildTargetSpecs()` + `runRegenerationSteps()` y listar cada path escribible por `--write`.
- **Verify:** 21 specs (5 base + 9 integrations + 3 providers + `SURFACE_MANIFEST` + `release-manifest.json` + `package-lock.json` + `Cargo.toml`) + `docs/index.md` y `llms.txt` regenerados por `gen-index.mjs` = **23 paths distintos** (`SURFACE_MANIFEST.md` es spec y además regenerado por `gen-surface-manifest.mjs`).
- **Estado:** COMPLETED

### Step 2: reemplazar el add
- **Archivos:** `.github/workflows/release.yml`
- **Acción:** sustituir `git add -A` por `git add --` con los 23 paths enumerados + comentario que declara el script como fuente.
- **Verify:** `rg -n 'git add -A' .github/workflows/release.yml` → exit 1 (sin matches).
- **Estado:** COMPLETED

### Step 3: verify mecánico final
- **Archivos:** `.github/workflows/release.yml`
- **Acción:** actionlint + cross-check de la lista contra los targets reales del script (corrida `--check`, read-only).
- **Verify:** `actionlint` exit 0 · cross-check: `script targets: 21 + 2 regenerated = 23 · OK: every sync target is in the release.yml add list`.
- **Estado:** COMPLETED

## Dependencias
- Ninguna (wave 0, fichero exclusivo).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (pendiente)
- **Premisa (H-07):** confirmada — `rg -n 'git add -A' .github/workflows/release.yml` → `144: git add -A` re-ejecutado 2026-12-12 (la fila citaba `:131`: drift de línea, la premisa "hay un add -A" se sostiene).
- **Enfoque:** pendiente.
- **Cómo se probó:** pendiente.
- **Veredicto:** ⏳ pendiente.

## Notas

- La lista se deriva del script, no de memoria: `buildTargetSpecs()` (`sync-workspace-version.mjs:348-441`) + `REGEN_SCRIPTS` (`:306-317`).
- Pre-mortem #2 (pathspec inexistente): los 23 paths existen y están trackeados en HEAD (`git ls-files`, 2026-12-12). En `origin/main` (2026-12-04) faltan `vantadb/ts/*` y `vantadb/native/Cargo.toml` porque nacieron hoy con `FIND-1101`; script y workflow viajan en el mismo commit, así que en la rama del Release PR existen juntos.
- Gate SECURITY: no aplica cambio de trust boundary (se acota el stage, no se agrega input).
- Gate PERFORMANCE: no aplica (sin hot path).
- Fase 1 (evidencia de debugging): no aplica — tipo CI, no bug de código con repro.
- DoD multi-nivel: Task ✅ contrato + actionlint · Commit ⏳ lo hace el orquestador en serie · Release N/A (sin publish en este plan).
- Gates de docs (offline): `check-links.mjs` exit 0 · `check-docs.mjs` GATING all clear (exit 0; este task file figura como orphan *report-only*, igual que `FIND-475.md` de otro carril) · `gen-index.mjs --check` exit 1 **preexistente**: espera +3 documentos (el review untracked `2026-12-11-auditoria-completa-9-agentes.md`, `FIND-475.md` y este task file); regenerar tocaría `docs/index.md`/`llms.txt` fuera de la zona exclusiva e indexaría el fichero prohibido → lo resuelve el orquestador al commitear la wave. `markdownlint-cli2` no está instalado en este entorno (no se corrió).
