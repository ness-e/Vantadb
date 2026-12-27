---
title: "MGR-02: Contrato de marcas REAL/PARCIAL/PROPUESTA formalizado in-repo"
kind: task
status: completed
description: "Sección en .github/CONTRIBUTING.md con las 3 marcas, criterios de evidencia por marca y checklist de release. Checklist como mecanismo de validación (sin gate nuevo sin self-test)"
---

# MGR-02: Contrato de marcas REAL/PARCIAL/PROPUESTA formalizado in-repo

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` (Task 7, wave 1)
- **Fuente:** `docs/dev/Backlog.md:272` (P49, Notion+auditoría 2026-09-14) · Prereq: MGR-01 ✅ (ADR-0070)
- **Esfuerzo:** 🟢 1d · **Prioridad:** 🔴 Alta · **Tipo:** planeación → docs
- **Turns estimados:** 10-20
- **Medición (baseline):** `rg -c 'REAL|PARCIAL|PROPUESTA' .github/CONTRIBUTING.md` → sin salida, exit 1 (0 líneas con marca; `-c` cuenta líneas, no marcas). Contrato hoy solo en Notion: Propuesta Anexo A
- **Creado:** 2026-12-21 (MODO DEFINICIÓN: el task file no existía al claim)
- **Estado:** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (las 3 marcas ya están definidas en `ROADMAP-v0.7.md:40-42`; no hay decisión de diseño pendiente)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Ninguno en código: docs-only. Consumidores: contributors (humanos y agentes) que escriben docs, reviewers de PR, lectores del pre-flight de release |
| Callees | Solo lectura: `docs/dev/strategy/ROADMAP-v0.7.md:40-42` (definición canónica), `docs/dev/strategy/NOTION-SYNC-2026-09-24.md:12` (Regla 11 + marcas siempre), `docs/specs/SPEC.md:19` (matriz), `docs/dev/Backlog.md:272` (fila a cerrar) |
| Implicaciones | Cero cambio de código, cero API, cero gate nuevo. 1 sección nueva (~30 L) en `.github/CONTRIBUTING.md` + este task file + regen de índices (`docs/index.md`, `llms.txt`) + fila del Backlog al cierre |

## Impacto mapeado (Regla 0) — ANTES del plan/edición

- **Qué cambia:** `.github/CONTRIBUTING.md` gana una sección `Documentation Claims` (definiciones de `[REAL]`/``[PARCIAL]`/`[PROPUESTA]`, criterios de evidencia por marca, checklist de release). Nada más se edita en la zona exclusiva.
- **Quién lo consume (inbound):** cualquier PR que toque docs — la sección es la regla de review; el checklist corre antes del release PR (`PUBLISH.md` es el runbook, pero NO se edita: zona exclusiva = CONTRIBUTING + fila Backlog).
- **Qué consume (outbound):** la sección enlaza por texto (backticks, sin links relativos — CONTRIBUTING vive en `.github/`, fuera del árbol `docs/` que resuelve `check-links.mjs`) a las fuentes canónicas.
- **Riesgo de regresión:** bajo — docs-only; el riesgo real es un gate nuevo sin dientes (lección FIND-719; hoy abierto: rustdoc no es required) o duplicar el contrato en Notion (single-source). Ambos descartados por decisión D2/D3.

## Contract

```bash
node scripts/docs/check-docs.mjs          # frontmatter/kind/orphans
node scripts/docs/check-links.mjs         # links internos
node scripts/docs/gen-index.mjs --write && node scripts/docs/gen-index.mjs --check
node scripts/docs/check-structure.mjs --budget=40 && node scripts/docs/attribute-structure.mjs
npx markdownlint-cli2 --config .github/markdownlint-cli2.yaml .github/CONTRIBUTING.md
rg -c 'REAL|PARCIAL|PROPUESTA' .github/CONTRIBUTING.md   # medición: baseline 0 líneas (exit 1) → ≥3
```

## Spec (qué exige la fila del Backlog)

| # | Requisito | Fuente |
|---|-----------|--------|
| R1 | Definición de las 3 marcas (hoy solo `[REAL]` está definida: "corre hoy, con evidencia en código"; `[PARCIAL]`/`[PROPUESTA]` solo se usan) | `ROADMAP-v0.7.md:42` |
| R2 | Criterios de evidencia por marca ("qué exige cada marca para publicarse") | Backlog:272 OP |
| R3 | Checklist de release | Backlog:272 OS + DoD literal |
| R4 | Regla dura: nunca presentar PROPUESTA como REAL (Regla 11) | `ROADMAP-v0.7.md:42`, `NOTION-SYNC:12` |
| R5 | Sección **en CONTRIBUTING** (in-repo, fuente única; el contrato NO se duplica en Notion) | DoD literal: "sección en CONTRIBUTING + checklist + Cierre MGR" |
| R6 | Dónde aplican las marcas (matrices de capacidades, roadmaps, status sections) | `NOTION-SYNC:12`, uso operativo en `SPEC.md:19` |

## Decisiones (SDD)

| # | Decisión | Alternativas descartadas | Por qué la elegida |
|---|----------|--------------------------|--------------------|
| D1 | El contrato vive como sección en `.github/CONTRIBUTING.md` | (B) doc aparte en `docs/` — descartada: DoD dice literalmente "sección en CONTRIBUTING"; (C) ADR — descartada: no es una decisión costosa de revertir, es una norma de contenido | DoD literal + CONTRIBUTING es el contrato de contribución que todo PR ya lee |
| D2 | Mecanismo de validación = checklist en la sección + revisión de PR | (A) gate script nuevo — descartada: exige `--self-test` obligatorio (precedente `stamp-frontmatter.mjs:125`), semántica de detección que nadie especificó, y un gate sin dientes no muerde (FIND-719 se cerró 2026-11-24; lo abierto hoy es que el job rustdoc no es required); el DoD pide "checklist", no un script | Mínimo que cumple el DoD; cero infraestructura; enforcement por review donde ya se juzga el contenido |
| D3 | Inglés para la sección | Español — descartada: regla de proyecto, inglés es fuente de verdad para docs técnicas | Doc Language Split (regla de idioma del proyecto) |
| D4 | Referencias a fuentes en backticks (sin markdown links) | Links relativos — descartados: `.github/` queda fuera del árbol que resuelve `check-links.mjs` y un link roto en CONTRIBUTING es peor que una ruta citada | Rutas citadas = sin riesgo de link-rot en un archivo con scope de lint distinto |

## Invariantes

- **I1:** Toda marca `[REAL]` en docs exige evidencia reproducible citable (path/PR/comando) — la sección lo declara como criterio de publicación.
- **I2:** Nunca presentar `[PROPUESTA]` como `[REAL]` (hard rule, Regla 11).
- **I3:** Fuente única hacia adelante: desde este PR, los documentos marcados (SPEC, roadmaps, syncs) referencian esta sección al tocarse, no la redefinen; `ROADMAP-v0.7.md:42` y `NOTION-SYNC:12` quedan como texto histórico hasta que se toquen (fuera de la zona exclusiva). El contrato NO se replica en Notion.
- **I4:** Sin gate nuevo sin `--self-test` (FIND-719): cualquier mecanismo automatizado futuro debe venir con su propio self-test y semántica de detección especificada.

## Skills (SDP)

SDP: `campaign_discover_skills_v2` (fase BUILD, taskType "CI/CD / DevOps", 23 keywords) → base + pins.

| Skill | Por qué |
|-------|---------|
| `documentation-skill` | OBLIGATORIA — estándares de docs del repo (frontmatter, kind, links, índice) |
| `writing-plans` | bookkeeping del plan Task 7 al cierre |
| `constraint-driven-development` | ZONA EXCLUSIVA + gates como contrato de calidad del task |
| `ci-cd-and-automation` | puerta `docs-gates.yml` (workflow consolidado de gates de docs) |
| `git-workflow-and-versioning` | commit aislado convencional `docs(...)` |
| `campaign-executor` | orquestación pipeline-full |
| `progreso` | cierre: registro en el árbol `docs/avance` |

**SKILLS_CARGADAS:** documentation-skill, writing-plans, constraint-driven-development, ci-cd-and-automation, git-workflow-and-versioning, campaign-executor, progreso (7 ≤ 8)

## DoD (3 niveles)

### Task
- [ ] R1-R6 presentes en la sección de CONTRIBUTING (definiciones + criterios de evidencia + checklist de release)
- [ ] Contract verde: `check-docs`, `check-links`, `gen-index --check`, `check-structure`, `attribute-structure`, markdownlint
- [ ] Medición: `rg -c 'REAL|PARCIAL|PROPUESTA' .github/CONTRIBUTING.md` → baseline sin salida/exit 1 (0 líneas) → ≥3 líneas con marca (post)
- [ ] Review P2-01 (vanta-review, contexto fresco) sin hallazgos P0/P1
- [ ] Invariantes I1-I4 respetados (sin gate nuevo, sin duplicado en Notion)

### Commit
- [ ] Commit 1 (trabajo): `dev-tools/git-commit-isolated.ps1` con `-Paths .github/CONTRIBUTING.md docs/dev/tasks/MGR-02.md docs/index.md llms.txt` y `-ExpectPresent` fragmento de la sección nueva
- [ ] Commit 2 (cierre): move a `complete/` + fila del Backlog + plan + índice regenerado (el move cambia el índice)
- [ ] Mensajes `docs(MGR-02): ...` / `docs(MGR-02): cierre MGR` — sin `git push`
- [ ] `docs/dev/Backlog-negocio.md` (ajeno), el plan file (orquestador) y el move de MGR-01 (ajeno) FUERA de los commits

### Release (N/A) + Cierre MGR
- [ ] Docs-only → prefijo `docs:`, sin bump semver (`release_always = false`)
- [ ] **Cierre MGR obligatorio:** fila `Backlog.md:272` → ✅ Cerrada con evidencia (commits + gates) · task file movido a `docs/dev/tasks/complete/` · bloque RECITATION en el plan · `progreso` ejecutado
- [ ] Re-medición del header "25 filas" vs `rg -c '^\| \`MGR-'` (15 al inicio de la tarea)

## Steps

1. **PLAN** — este task file (Impacto mapeado ANTES de tocar el deliverable) ✅
2. **ACT** — sección `Documentation Claims` en `.github/CONTRIBUTING.md` (R1-R6)
3. **VERIFY** — contract + medición + `pwsh dev-tools/ocr-review.ps1` + review P2-01
4. **CLOSE** — commit 1 (trabajo) → move a `complete/` + fila Backlog + RECITATION en plan + `progreso` → commit 2 (cierre) → RESULTADO

## Incógnitas

- Ninguna abierta: solo `[REAL]` tiene definición explícita in-repo (`ROADMAP-v0.7.md:42`); `[PARCIAL]` y `[PROPUESTA]` se usan sin criterio escrito. Esta tarea formaliza las tres como contrato de contribución con checklist.

## Cierre

- **Commits:** `5a712ffc3` (trabajo: sección + task file + índice) · commit de cierre: bookkeeping (move a `complete/`, fila del Backlog eliminada, plan, avance `meta.md`)
- **Gates:** check-docs · check-links · gen-index --check · markdownlint · check-structure · attribute-structure · check-secrets · check-encryption-claim · check-doc-examples · check-cli-commands → todos exit 0
- **Medición:** `rg -c 'REAL|PARCIAL|PROPUESTA' .github/CONTRIBUTING.md` → baseline sin salida/exit 1 (0 líneas) → 11 líneas (20 ocurrencias de marca)
- **OCR review:** N/A — 0 archivos revisables (solo código, no Markdown)
- **DoD:** Task ✅ · Commit ✅ (local, sin push) · Release N/A (docs-only, sin bump)

## Review

- **Review P2-01:** agente distinto (`p2-review-mgr02`, explore, contexto fresco) → 0 P0/P1 · 3 P2 + 9 P3 → los 12 corregidos
