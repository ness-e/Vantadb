---
title: "`docs-gates.yml` — GATE: Docs"
kind: runbook
status: active
description: "Gate de documentación: links internos, frontmatter, índices generados, estructura, lint, API surface, ejemplos, rustdoc y doctests"
tags: [vantadb, ci, docs-gates]
---

# `docs-gates.yml` — GATE: Docs

## ¿Qué hace?

Quality gate de la documentación del proyecto: verifica que los archivos Markdown en `docs/` estén bien formateados, tengan frontmatter YAML válido con los campos requeridos, que sus links internos resuelvan, que los índices generados estén al día y que la API pública no cambie sin su documentación.

El workflow real es `.github/workflows/docs-gates.yml`. **No existe `gate-docs.yml`** (tampoco `gate-docs-21.yml`): eran los nombres viejos de este gate, y este runbook se llamó `gate-docs-21.md` hasta que `FIND-399` lo renombró a `docs-gates.md`.

## ¿Cómo lo hace?

Por jobs independientes. La lista viva es el fichero; contalos con `rg -n '^  [a-z][a-z0-9-]*:$' .github/workflows/docs-gates.yml`:

| Job | Check-run (`name:`) | Qué hace |
|-----|---------------------|----------|
| `docs-scope` | Docs Scope (push or PR range) | Decide si el rango del push/PR toca algo que juzgan los 3 jobs caros. El filtro vive en `env.PATTERNS` (21 patrones), no en `on.push.paths` (FIND-816); fail-open si no puede resolver la base. |
| `check-format` | Check Frontmatter | Todo `.md` de `docs/` con frontmatter tiene el campo `title:`. |
| `check-api-version` | Check API Docs Version | `docs/api/openapi.yaml` + `docs/api/MCP.md` contra `[workspace.package] version` (incluye paridad OpenAPI/router). |
| `check-npm-versions` | Check npm package versions match workspace | `vantadb/ts/package.json` y `server.json` siguen la versión del workspace (FIND-230) + sync de manifests versionados y surface manifest. |
| `packaging-and-cli-docs` | Packaging versions and documented CLI commands | Homebrew/winget/workspace/npm declaran una sola versión y todo `vanta-cli …` documentado es un comando real. |
| `check-frontier` | Check Product Frontier | Product frontier (docs vs features/routes) consistente (`scripts/validate-frontier.ps1`). |
| `docs-links` | Internal links resolve | `node scripts/docs/check-links.mjs`: 0 links internos rotos, wikilinks legacy con presupuesto; las URLs externas no gatean (barrido semanal). |
| `docs-schema` | Frontmatter schema, kind agreement, orphans | `check-docs.mjs` contra `docs/_schema/frontmatter.schema.json`: `kind` ↔ ruta, huérfanos, self-test del lector/escritor de frontmatter. |
| `docs-index` | Generated indexes are current | `gen-index.mjs --check` (`docs/index.md`, ADR index, `llms.txt`) + el claim de cifrado en reposo coincide con el estado cableado. |
| `docs-structure` | No section has lost its body | `check-structure.mjs --budget=40` (ratchet): secciones vacías, prosa stranded, headings malformados; round-trip del segmenter. |
| `docs-lint-regression` | Markdownlint does not regress | `markdownlint-cli2` sobre `docs/**` con baseline 0. Subsume al viejo job `lint-markdown` (eliminado). |
| `api-docs` | Public API surface moves only with documentation | `check-api-docs.mjs`: un cambio de superficie pública exige un cambio de doc en el mismo PR. |
| `doc-examples` | Python examples match the real SDK | Construye el wheel y verifica que cada atributo que un ejemplo ejecutable usa existe de verdad. |
| `python-docstrings` | Python docstrings match signatures (pydoclint) | `pydoclint --style=numpy` sobre el binding. |
| `docs-secrets` | No credential in published docs | `check-secrets.mjs`: formas de credencial en la prosa (self-test + scan + reporte JSON). |
| `rustdoc` | Generate API reference (rustdoc) | `cargo doc --no-deps --workspace --keep-going` con `RUSTDOCFLAGS=-D warnings` + artefacto de la referencia. |
| `doctests` | Doc-tests (RUSTDOCFLAGS=-D warnings) | `cargo test --doc --workspace`. |
| `actionlint` | actionlint (workflows lint + inventory gate) | Lint de workflows + `shell:` en composite actions + inventario (conteo de workflows vs `CI_POLICY.md`). |

Los 3 jobs caros (`doc-examples`, `doctests`, `rustdoc`) llevan `needs: [docs-scope]` + `if:` fail-closed: corren si el rango toca algo que puedan juzgar o si el scope no terminó bien.

## ¿Qué tests usa?

No usa tests propios. Usa los scripts de `scripts/docs/` (Node), **markdownlint-cli2**, **actionlint**, `cargo doc` / `cargo test --doc` y `pydoclint`.

## ¿Qué verifica?

- Formato Markdown correcto y frontmatter YAML válido, con `title` y esquema completo (`kind` ↔ ruta, sin huérfanos)
- Links internos resuelven; índices generados al día
- Estructura de secciones intacta y lint sin regresiones
- Superficie de API pública documentada en el mismo PR; ejemplos Python contra el SDK real; docstrings del binding
- Versiones de API/packaging/manifests sincronizadas con el workspace
- Sin credenciales en docs publicados
- Rustdoc sin warnings y doctests compilando

## ¿Cuándo se ejecuta?

- **Push** a `main`/`develop` — sin filtro `paths:` (FIND-816: el scope se decide dentro, en `docs-scope`)
- **Pull Request** a `main`/`develop` — sin filtro `paths:` (FIND-765)
- **Schedule** semanal (lunes 07:23 UTC) y **workflow_dispatch** manual

## Required checks (ruleset)

El ruleset de GitHub es la única fuente y **no vive en el repo**. De este workflow son required (nombres de check-run):

- **`develop`** (ruleset 23692587): Internal links resolve · Frontmatter schema, kind agreement, orphans · Generated indexes are current · Generate API reference (rustdoc)
- **`main`** (ruleset 16844590): los 4 anteriores + Check npm package versions match workspace · Check API Docs Version · actionlint (workflows lint + inventory gate)

Leerlo en vez de confiar en esta lista:

```bash
gh api repos/ness-e/Vantadb/rulesets/23692587 --jq '[.rules[]|select(.type=="required_status_checks")|.parameters.required_status_checks[].context]'
gh api repos/ness-e/Vantadb/rulesets/16844590 --jq '[.rules[]|select(.type=="required_status_checks")|.parameters.required_status_checks[].context]'
```

Agregar o quitar un required es **acción del owner** vía API/UI del ruleset; ningún agente lo toca. Un context required que el job omite por `if:` reporta `skipped`, que GitHub cuenta como Success (FIND-472); un workflow filtrado por `paths:` deja el context en `Pending` para siempre (FIND-765).

## Funcionalidad final

Mantener la documentación del proyecto consistente, bien formateada y con metadatos completos para generación de índices y navegación.
