---
title: "`nightly.yml` — NIGHTLY: Heavy Certification Subset"
kind: runbook
status: active
description: "Subset diario de certificación sobre los caminos críticos de fallo (crash recovery, durabilidad, HNSW, text-index) más lanes informativas: coverage budget, release dry-run, arch-metrics, toolchain, bench canónico p99 y OCR"
tags: [vantadb, ci, nightly]
---

# `nightly.yml` — NIGHTLY: Heavy Certification Subset

> Este runbook se llamó `heavy-bench-nightly-51.md` (FIND-399). El workflow `heavy-bench-nightly.yml` no existe: la suite de benches vive en `certification.yml` (`light-benchmarks`, `high-density`, `analyze`, `critcmp-regression`) y la serie canónica p99 en el job `bench-informational` de este fichero.

## ¿Qué hace?

Red de seguridad **diaria** sobre el subset de certificación crítico para fallos (crash recovery, durabilidad, correctitud HNSW, recuperación de text-index): una regresión aparece en ≤24 h en vez de esperar la certificación semanal. También es el punto de recepción designado de los gates lentos (>5 min) movidos del fast gate, y aloja las lanes informativas que no deben bloquear un PR.

## ¿Cómo lo hace?

Jobs (la lista viva es el fichero: `rg -n '^  [a-z][a-z0-9_-]*:$' .github/workflows/nightly.yml`):

| Familia | Jobs | Nota |
|---------|------|------|
| Gate | `ci-gate` | Reusable `ci-gate.yml`; solo en schedule/dispatch |
| Certificación (subset) | `failpoint-tests`, `storage-persistence`, `hnsw-validation`, `hnsw-recall`, `text-index`, `memory-cycle-e2e` | Solo schedule/dispatch; comandos idénticos a sus contrapartes de `certification.yml` (si cambia la lista de test binaries, cambiar ambos) |
| Cobertura | `coverage-budget` | Reporte + budget por directorio (`dev-tools/coverage-budget.ps1`) |
| Packaging | `release-dry-run` | `cargo publish --dry-run`: verifica empaquetabilidad, **nunca publica** (release-plz sigue siendo el único publisher) |
| Informativas | `arch-metrics`, `toolchain-check`, `completions-freshness`, `bench-informational`, `ocr-delegate` | Solo en PR/dispatch (excepto `bench-informational`: schedule/dispatch, FIND-317) |
| Aviso | `notify-failure` | Auto-issue deduplicado si un run programmes falla |

Los jobs pesados llevan `concurrency` propio con `cancel-in-progress: false`: un push no mata una certificación de horas ya en curso.

## ¿Qué verifica?

- Recuperación ante fallos (failpoints, WAL, crash injection), persistencia de storage y recuperación de índices
- Correctitud y recall de HNSW, recuperación de text-index
- Ciclo de memoria L0 → L3 end-to-end (`vanta-memory-cycle-e2e`, schedule-only)
- Budget de cobertura por directorio + el gate canónico de cobertura (ADR-0018, `ci-rust.yml`)
- Que el workspace sea empaquetable y publicable (`cargo publish --dry-run`)
- Bench canónico `canonical_p99` + `param_sweep` contra baseline (informational: una regresión abre issue, no un PR rojo)
- Golden-case del agente offline (`evals/agent/run_eval.py --offline`)

## ¿Cuándo se ejecuta?

- **Schedule** diario 05:00 UTC (desfasado de benches 02:00, certificación domingo 03:00 y OCR 04:00)
- **Pull Request** con cambios en `src/**`, `Cargo.toml`, `Cargo.lock`, `.opencode/**`, `evals/agent/**` o el propio workflow — solo corren las lanes informativas; los jobs pesados se saltan por `if:`
- **Workflow dispatch** manual
