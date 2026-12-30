---
title: "FIND-475: re-publicación manual de wheels — la vía es --ref <tag>"
kind: task
status: completed
description: "Premisa refutada en review: el dispatch con --ref de tag ya pasaba el gate tag-only; la rama dispatch desde rama moría en el step de GitHub Release. Se revirtió y quedó documentado en el workflow."
tags: [vantadb, ci, release-wheels, workflow-dispatch]
---

# FIND-475: re-publicación manual de wheels — la vía es `--ref <tag>`

## Metadata
- **Plan file:** [2026-12-12-backlog-codigo-rapido.md](../plans/2026-12-12-backlog-codigo-rapido.md) (Task 2, wave 0)
- **Fuente:** `docs/dev/Backlog.md:382` (fila FIND-475; retirada al cerrar, 2026-12-12)
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟢
- **Tipo:** CI/CD (GitHub Actions)
- **Turns estimados:** 3
- **Medición:** `rg -n 'if:' .github/workflows/release-wheels.yml` → `238: if: startsWith(github.ref, 'refs/tags/v')` sin rama `workflow_dispatch` (2026-12-12, antes del fix; re-ejecutada al cierre)
- **Creado:** 2026-12-12
- **last-synced:** 2026-12-12
- **Estado:** ✅ COMPLETED (premisa refutada; review fresco `vanta-review` — workflow ✅, bookkeeping corregido, 2026-12-12)
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps de ejecución restantes

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `release.yml:197` (fanout `gh workflow run release-wheels.yml -R … --ref "$TAG"`), dispatches manuales documentados (`PUBLISH.md`, `docs/dev/workflow/README.md`, `TRIGGERS.md`) |
| Callees | `.github/actions/rust-setup`, `.github/actions/stable-tag-guard`, `PyO3/maturin-action`, `pypa/gh-action-pypi-publish` |
| Implicaciones | Sin cambio conductual neto tras el fix (a): solo un comentario en el workflow documentando la vía `--ref <tag>`. El path por tag queda intacto; el path PR sigue sin publicar. Ningún caller depende de la condición, solo del nombre del workflow |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `.github/workflows/release-wheels.yml` (400 líneas), `.github/actions/stable-tag-guard/action.yml`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `./.github/actions/rust-setup`, `./.github/actions/stable-tag-guard`; secrets `TEST_PYPI_TOKEN`, `PYPI_TOKEN`; environment `release`
- **Archivos que referencian a los editados (referencias entrantes):** `release.yml:197` (por nombre de workflow); `PUBLISH.md:181-189,456,477`, `TRIGGERS.md:47`, `docs/dev/workflow/README.md:56`, `docs/dev/workflow/release-wheels-60.md` (documentación, por nombre)
- **Veredicto impacto:** bajo — sin cambio conductual neto tras el fix (a): la rama dispatch se revirtió y solo quedó un comentario con la vía manual correcta (`--ref <tag>`).

## Contrato

"`actionlint .github/workflows/release-wheels.yml` pasa (exit 0); el `if` de `publish-pypi` queda tag-only (`startsWith(github.ref, 'refs/tags/v')`) y la vía manual documentada en el workflow es el dispatch con `--ref <tag>` (PUBLISH.md "Fallback manual"), que ya funcionaba. La rama dispatch-desde-rama se revirtió: moría en el step `Attach wheel artifacts` (`action-gh-release` exige tag) antes del publish — premisa refutada en review (ver §Spec fila 2 y §Review)."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Declarar `publish_pypi` o usar solo el input existente `publish_testpypi`? | A: declarar `publish_pypi` y espejar la condición de los hermanos (más fiel, +4 líneas) / B: `inputs.publish_testpypi != 'true'` solamente (sin input nuevo, pero sin off-switch explícito) | A | ✅ decidido-por-evidencia: con la condición de los hermanos y sin el input, `actionlint` falla `property "publish_pypi" is not defined in object type {publish_testpypi: any}` (medido 2026-12-12 en copia temporal) |
| 2 | ¿La rama dispatch-desde-rama sirve como palanca manual? | A: revertir a tag-only y documentar `--ref <tag>` (la vía que ya funcionaba) / B: gatear steps tag-only y mantener la rama con default `false` | A | ✅ decidido-por-evidencia (review P2-01 ronda 1): `Attach wheel artifacts` (action-gh-release) exige tag y corre antes del publish → la rama B publicaría sin Release o moriría antes; `--ref <tag>` ya era la palanca (release.yml:224, PUBLISH.md) |
| 3 | Default del input `publish_pypi` (moot tras el fix (a): el input ya no existe) | "true" (espejo de los hermanos) / "false" (más conservador, pero dispatch no publicaría sin pedirlo) | "true" | ✅ decidido-por-evidencia: `release-adapters.yml:6-9` y `release-providers.yml:6-9` usan `"true"`; el Backlog también asume dispatch-publica |
| 4 | ¿Alinear también `verify-pypi-install` (`:349`)? | A: no tocarlo / B: espejar la rama dispatch | A | ✅ decidido-por-evidencia: su step "Extract version from tag" (`:368`) hace `echo "${GITHUB_REF#refs/tags/v}"` — en un dispatch de rama produciría una versión inválida. Queda tag-gated a propósito (pre-mortem #2 evaluado, ver Notas) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) el tag path `startsWith(github.ref, 'refs/tags/v')` sigue habilitando `publish-pypi`; (2) `publish-pypi` nunca corre en `pull_request`; (3) el brazo tag no consulta `publish_testpypi` (preexistente): un dispatch `--ref <tag>` con `publish_testpypi=true` publica a prod igual que un push de tag — el invariante anterior ("no corre si publish_testpypi == 'true'") era falso y quedó corregido post-review; (4) `publish-testpypi` y su job `verify-testpypi-install` no cambian.
- **Comandos de verificación:** `actionlint .github/workflows/release-wheels.yml` → exit 0; `rg -n "publish_pypi" .github/workflows/release-wheels.yml` → exit 1, 0 matches (input y rama revertidos por fix (a)); `rg -n "if: startsWith" .github/workflows/release-wheels.yml` → job tag-only.
- **Deuda pendiente:** Review P2-01 (vanta-review) — pendiente por instrucción del orquestador; no es deuda de código.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-475: re-publicación manual de wheels — la vía es `--ref <tag>` (premisa refutada, fix (a))` |
| `lastAction` | Step 3 ✅: `actionlint` exit 0 con la condición nueva |
| `result` | `OK` (implementación); Review P2-01 pendiente |
| `nextAction` | ninguno de ejecución — el orquestador despacha `vanta-review` y commitea |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | Task 3 del plan (FIND-478) |

`contract`:

    contract:
      verificacion: "actionlint .github/workflows/release-wheels.yml → exit 0 ✅ · rg publish_pypi → exit 1 (0 matches, revertido) ✅ · if tag-only en :242 ✅"
      evidencia:
        - claim: "El if de publish-pypi no aceptaba workflow_dispatch"
          evidencia: "rg -n 'if:' .github/workflows/release-wheels.yml → 238: if: startsWith(github.ref, 'refs/tags/v') (antes del fix)"
          confianza: alta
        - claim: "Los hermanos aceptan dispatch con publish_pypi/publish_testpypi"
          evidencia: "release-adapters.yml:149 y release-providers.yml:196 → (github.event_name == 'workflow_dispatch' && inputs.publish_pypi != 'false' && inputs.publish_testpypi != 'true')"
          confianza: alta
        - claim: "Sin declarar publish_pypi, actionlint rechaza la condición espejada"
          evidencia: "actionlint sobre copia temporal sin el input → 241:95: property \"publish_pypi\" is not defined in object type {publish_testpypi: any} [expression], exit 1"
          confianza: alta
      artefactos:
        - ".github/workflows/release-wheels.yml"
        - "docs/dev/tasks/FIND-475.md"
      invariantes: "tag path intacto; sin publish en PR; el brazo tag no consulta publish_testpypi (preexistente); jobs TestPyPI sin cambios"
      deuda: "Review P2-01 pendiente (vanta-review) por instrucción del orquestador"
      queda_pendiente: "Despachar vanta-review y commitear (orquestador)"

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (solo configuración CI; no se introduce deuda de código).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | ✅ Contrato mecánico (actionlint exit 0 + rg del if nuevo) |
| **Commit** | ✅ Atómico (1 archivo de workflow + task file), conventional commit `fix(release): FIND-475 …` — lo hace el orquestador en serie |
| **Release** | N/A — cambio de configuración de CI, sin publish en esta ola (justificado en Notas) |

## Herramientas necesarias
- `actionlint` (instalado: winget `rhysd.actionlint`)
- `rg`, `git`

**Skills cargadas (SDP):** `campaign-executor`, `progreso`, `ci-cd-and-automation` (pinned CI/release), `git-workflow-and-versioning` (pinned CI/release), `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `context-engineering` (SDP v3, phase BUILD, 2026-12-12).

## Investigation Notes

- `release-wheels.yml` declara un único input (`publish_testpypi`, default `"false"`) antes del fix; los hermanos declaran `publish_pypi` (default `"true"`) + `publish_testpypi`.
- `stable-tag-guard/action.yml:32-35` deja pasar refs no-tag (`refs/heads/*`), así que un dispatch de rama no rompe el guard del job.
- `pypa/gh-action-pypi-publish` corre con `skip-existing: true`: una re-publicación de la misma versión no falla con HTTP 400.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% (implementación + verify mecánico) |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — no aplica: no toca trust boundaries ni datos; el cambio amplía cuándo corre un job de publish ya existente, con los mismos permisos (`id-token: write` + environment `release`) y las mismas protecciones (`stable-tag-guard`, token por secret).
- [ ] **PERFORMANCE** — no aplica: sin hot path (configuración de CI, 10 líneas).

## Steps

### Step 1: Declarar el input `publish_pypi`
- **Archivos:** `.github/workflows/release-wheels.yml`
- **Acción:** agregar `publish_pypi` (description "Upload built wheels to Production PyPI", required false, default "true") antes de `publish_testpypi`, espejo de los hermanos. **Revertido por fix (a)** (review ronda 1): input eliminado.
- **Verify:** `rg -n "publish_pypi" .github/workflows/release-wheels.yml`
- **Estado:** COMPLETED

### Step 2: Espejar la condición en el `if` de `publish-pypi`
- **Archivos:** `.github/workflows/release-wheels.yml`
- **Acción:** `if: >` con `startsWith(github.ref, 'refs/tags/v') || (github.event_name == 'workflow_dispatch' && inputs.publish_pypi != 'false' && inputs.publish_testpypi != 'true')`. **Revertido por fix (a)**: volvió a tag-only simple con comentario de la vía `--ref <tag>`.
- **Verify:** `rg -n -A3 "if: >" .github/workflows/release-wheels.yml`
- **Estado:** COMPLETED

### Step 3: Validar con actionlint
- **Archivos:** `.github/workflows/release-wheels.yml`
- **Acción:** correr `actionlint` sobre el fichero (baseline antes del cambio: exit 0).
- **Verify:** `actionlint .github/workflows/release-wheels.yml` → exit 0
- **Estado:** COMPLETED

## Dependencias
- Ninguna (wave 0, fichero exclusivo).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (P2-01, sesión fresca, read-only) — ronda 1: 🔴 CHANGES-REQUIRED. Premisa refutada en lo operativo: el dispatch `--ref <tag>` ya pasaba el gate viejo (`release.yml:224` dispara `--ref "$TAG"`; PUBLISH.md lo documenta), y la rama dispatch-desde-rama nueva moría en `Attach wheel artifacts` (`action-gh-release` exige tag) antes del publish → delta inerte con camino de fallo nuevo. Fix (a) del reviewer aplicado por el orquestador (2026-12-12): revertidas la rama y el input, documentada la vía `--ref <tag>` en el workflow. Invariante (3) corregido (era falso). Confirmación pendiente.
- **Premisa (H-07):** refutada en lo operativo (ver arriba); literalmente cierta (el `if` no tenía rama dispatch, medido `:238`).
- **Enfoque:** espejo de hermanos (correcto como espejo, inerte como palanca); revertido a tag-only con la vía manual documentada.
- **Cómo se probó:** actionlint exit 0 (3 workflows); `rg publish_pypi` → solo en este task file; `verify-pypi-install` sigue tag-gated (correcto, no tocado).
- **Veredicto:** 🔴 CHANGES-REQUIRED (ronda 1) → re-review de confirmación: workflow ✅ APPROVE, bookkeeping requerido aplicado (invariante, comandos, Backlog, tabla del plan, líneas :31/:38); el reviewer confirmó que con eso el cierre es APPROVE sin nueva ronda. Cerrada por el orquestador 2026-12-12.

## Notas

- **Pre-mortem #2 (evaluado):** `verify-pypi-install` (`:349`) sigue tag-gated. Es correcto: su extracción de versión (`:368`) asume `refs/tags/v`; en dispatch de rama no tiene versión válida que verificar. No es una regresión del fix.
- **Pre-mortem #1 (resuelto):** la condición copiada referencia `inputs.publish_pypi`; se declaró el input (Step 1) y actionlint lo exige (medido).
- **Rollout:** sin feature flag aplicable (configuración de CI). Rollback = revertir el commit del workflow; el tag path no cambió, así que el release normal no se ve afectado.
- **Release N/A:** este plan no publica artefactos; el workflow modificado se ejercita en el próximo dispatch/tag real.
