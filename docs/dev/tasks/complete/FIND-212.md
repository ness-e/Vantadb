---
title: "FIND-212: el step de SBOM genera también el inventario npm/TS y lo sube como asset"
kind: task
status: completed
description: "El SBOM de release cubría Rust (cargo-cyclonedx) y Python (cyclonedx-bom) pero no el paquete npm `vantadb` publicado desde vantadb/ts. El step fusionado en release-binaries.yml ahora genera también sbom-npm.json con @cyclonedx/cyclonedx-npm pinneado en modo lockfile-only y lo sube como asset de la release."
---

# FIND-212

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-13-backlog-codigo-workspace.md` (Task 5, wave 0)
- **Fuente:** fila `FIND-212` del Backlog
- **Esfuerzo:** 🟢 2-4h · **Prioridad:** 🟡 Media (baja) · **Tipo:** Release/CI
- **Medición:** step «Generate SBOM (Rust + Python, ex release-sbom.yml fusionado aqui)» en `.github/workflows/release-binaries.yml:156` pre-fix, sin generación npm; el paquete publicado es `vantadb/ts/package.json` (name `vantadb`) con `package-lock.json` (2026-12-13)
- **Estado:** ✅ COMPLETED (review fresco `vanta-review` APPROVE, 2026-12-13)
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 0
- **SKILLS_CARGADAS:** campaign-executor, brainstorming, writing-plans, planning-and-task-breakdown, progreso, spec-driven-development, idea-refine, documentation-skill + Apéndice V de clean-code-clean-architecture.md (sesión). Ejecución inline; review fresco al cierre si la cuota lo permite.

## Impacto mapeado (Regla 0)

- **Referencias entrantes:** el job de `release-binaries.yml` sube assets con `gh release upload --clobber` por cada target de la matriz; `sbom-npm.json` se suma a esa lista (idéntico en los 3 jobs, mismo patrón que `sbom.json`/`sbom-python.json`).
- **El defecto:** un consumidor de seguridad del paquete npm no tenía inventario de dependencias publicado junto a la release.
- **Veredicto impacto:** aditivo y acotado al step SBOM (solo corre en releases). Sin cambios en el empaquetado npm.

## Contrato

En un evento de release, el step SBOM produce `sbom-npm.json` (CycloneDX, raíz `vantadb`) desde `vantadb/ts/package-lock.json` y el upload lo publica como asset junto a `sbom.json` y `sbom-python.json`.

## Spec

| # | Decisión | Resolución |
|---|---|---|
| 1 | ¿Generador npm oficial pinneado o script propio sobre el lockfile? | `@cyclonedx/cyclonedx-npm@7.0.1` (pin exacto, como el resto de acciones del workflow van pineadas) con `--package-lock-only --ignore-npm-errors`: no necesita `npm install` previo (los runners no lo hacen en este job) y es determinista desde el lockfile. Por evidencia (corrida local exacta del comando de CI). |
| 2 | ¿Qué manifiesto audita? | `vantadb/ts/package.json` — el paquete npm publicado `vantadb` (FIND-1101 lo mudó ahí); campus de `examples/`/`benchmarks/` no se publican. Por evidencia. |

## Invariantes de dominio

- **A preservar:** los SBOM Rust y Python y la lista de assets previa quedan intactos (solo se añade un fichero); el step sigue gateado a eventos de release.
- **Deuda pendiente:** ninguna. Al subir la major del generador habrá que re-pinnear (el pin exacto lo hace visible en el diff del workflow).

## Deuda técnica (Regla 6)

Sin deuda nueva; el inventario npm deja de ser el hueco del SBOM de release.

## Steps

1. ✅ Generación npm en el step SBOM (cd a `vantadb/ts`, generador pinneado, salida en raíz del repo) + `sbom-npm.json` en el upload de assets.
2. ✅ Verify: YAML parsea; la corrida local exacta del comando de CI produce CycloneDX válido con 211 componentes y raíz `vantadb@0.10.0` (exit 0). actionlint no corre en este host (se cuelga; escape `SKIP=actionlint` ya usado en FIND-940 — CI lo lintea).

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅ (comando de CI probado en local + YAML) · task file sync ✅ |
| **Commit** | conventional commit · fila retirada al cierre con review |
| **Release** | Gated: ningún publish en este commit (el SBOM nace en la próxima release) |

## Review (GATE P2-01)

- **Revisor:** `vanta-review` (P2-01, contexto fresco, read-only) — 2026-12-13.
- **Premisa (H-07):** CONFIRMADA re-ejecutada (step pre-fix sin línea npm; `vantadb` es el único `npm publish` de los workflows — el hueco cubre el 100% de la superficie npm).
- **Enfoque:** correcto y mínimo; el comando exacto de CI reproducido 3× por el revisor (dirty/clean-room) → CycloneDX 1.7, 211 componentes, exit 0.
- **Veredicto:** ✅ APPROVE (0 Required). Optionals registrados: drift del lockfile de `vantadb/ts` (4 devDeps de `vantadb-node` ausentes del SBOM — sin exposición: el paquete publicado tiene cero runtime deps; candidato a finding de higiene para poder retirar `--ignore-npm-errors`), pin por versión sin hash + node de la imagen del runner sin `setup-node` (coupling a anotar), y el nit del comentario «identical» corregido a «component set» (`fff0e04bd`).

## Notas

- La primera fila apuntaba a `release-sbom.yml`, inexistente: el step vive fusionado en `release-binaries.yml` desde el cierre triage §4 (el propio nombre del step lo dice).
