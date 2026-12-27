---
title: "MKT-19: Crear docs/user/AWESOME.md (lista curada awesome-vantadb)"
kind: task
status: completed
description: "Creado docs/user/AWESOME.md listando exclusivamente SDKs, runtimes, 7 adapters PyPI, 3 providers Rust, 2 skills, demos, benchmarks y guías verificadas en el repositorio."
id: MKT-19
---

# MKT-19 — Crear `docs/user/AWESOME.md` (`awesome-vantadb`)

## Metadata

- **Plan:** `docs/dev/plans/2026-12-26-final-v0.10.0-cierre.md` (Wave 1, Task 7)
- **Prioridad:** 🟡 Baja · **Esfuerzo:** 🟢 1d
- **Zona exclusiva:** `docs/user/AWESOME.md`, `docs/index.md`, `docs/user/index.md`, `llms.txt`
- **Review tier:** Fast
- **Estado:** ✅ COMPLETED (2026-12-27)

## Impacto mapeado (Regla 0)

- **Fuentes leídas:** `docs/user/FRAMEWORKS.md`, `examples/README.md`, `docs/api/SURFACE_MANIFEST.md`.
- **Veredicto:** solo artefactos verificados en disco; omitidos `integrations/{openai,ollama}` (`RETIRED`, `FIND-273`); `vanta-proxy` reflejado como activo para `v0.10.0` (decisión A4).

## Verificación mecánica

- `node scripts/docs/gen-index.mjs --write` → exit `0`
- `node scripts/docs/check-docs.mjs` → `GATING: all clear` (`orphans=0/1365`)
- `node scripts/docs/check-links.mjs` → `broken markdown links: 0 (budget 0)` (33 enlaces internos verificados en `AWESOME.md`, tras ajustar `SERVER.md` → `HTTP_API.md`)
- `node scripts/docs/gen-index.mjs --check` → exit `0`

## Review (GATE - agente distinto, P2-01)

- **Tier:** Fast
- **Revisor:** subagente `research` independiente (`fa6fe8df-353e-4970-b9a9-47082dbb7ced`)
- **Veredicto:** **`APPROVE`** — frontmatter válido, sin integraciones retiradas ni proyectos inventados, decisión A4 reflejada, enlaces verificados.
