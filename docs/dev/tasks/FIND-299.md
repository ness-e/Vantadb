---
title: "FIND-299: indexador de código - campaña R1-R13 sobre vantadb-code"
kind: task
status: completed
description: "Campaña de corrección del indexador: los defectos reproducidos, las ausencias frente al spec y las 13 recomendaciones, con el crate propio vantadb-code, tree-sitter, watcher, repo-map y ruta HTTP."
---

# FIND-299 - indexador de código

## Metadata

- **Estado:** ✅ COMPLETED
- **Fuente:** `docs/dev/Backlog.md` · spec `docs/dev/research/mgr-22-repo-map.md` · análisis `docs/dev/research/find-299-code-indexing-analysis.md`
- **Decisiones owner (2026-12-08):** crate propio `vantadb-code` (`publish=false`); `calls` reales + `references` de respaldo; `SkillStore` fuera de gobernanza (análisis en `FIND-1067`); ejecutar R1-R13.
- **Medición final:** `cargo test -p vantadb-code` → **50/50** · `cargo test -p vantadb-mcp --test code_index_tests` → **24/24** · `--test code_tests` → 9/9 · `cargo test -p vantadb-server --test server` → 24/24 · `cargo clippy -p vantadb-code -p vantadb-mcp --all-targets -D warnings` → limpio · `cargo fmt --all --check` → limpio.

## Commits

| R | Fila | Commit | Qué cerró |
|---|---|---|---|
| mudanza | FIND-1032 | `bb47e4a6c` | crate propio `vantadb-code` (`publish=false`); el MCP queda como envoltorio fino; `index_repo` devuelve `IndexReport` |
| R1 | FIND-1025 | `99ce0e819` | manifiesto + símbolos en un `put_batch` atómico (un fallo no congela el archivo) |
| R2 | FIND-1028 | `99ce0e819` | `CHUNKER_VERSION` en el hash: cambiar el chunker invalida el skip |
| R5 | FIND-1027 | `99ce0e819` | barrido de huérfanos por namespace (rename sin fantasmas) |
| R6 | FIND-1030 | `d3738ec63` | `code_files` lista los archivos indexados (ya no es stub) |
| R8 | FIND-299 | `9425d6438` | tree-sitter Rust/Py/TS/TSX con fallback al scanner |
| R3 | FIND-1026 | `12ddba351` | cada archivo es dueño de sus out-edges `references` (borra, reconstruye, sin duplicados) |
| R4 | FIND-1029 | `12ddba351` | cruce por token con mapa nombre→ids y texto capado (120 archivos: ~6 s → ~1,2 s) |
| R7 | FIND-1031 | `7e5cdfa5d` | los `sym:` son `Derived` con `derived_from=[file]` |
| R13 | FIND-1031 | `7e5cdfa5d` | `code_status` reporta frescura (`current`/`stale`/`unknown`) |
| R9 | FIND-299 | `8b31e929a` | `code_watch` (frescura + sync incremental) + hook git |
| R11 | FIND-1032 | `67a253a81` | `POST /api/v2/code/index` con auth, rate-limit y validación de path |
| R10 | FIND-299 | `4f8e9ae8e` | aristas `imports` file→file, PageRank y repo-map con budget 1k |

## R12 (parcial)

Las aristas `references` ya declaran su confianza (`REFERENCE_CONFIDENCE = 0.5`, `1.0` reservado a las resueltas) en `12ddba351`. La procedencia COMPLETA por arista (estrategia, candidatos) exige extender `add_edge` o una memoria de evidencia (spec Ficha A) y queda como slice propio.

## Deudas declaradas

- `calls` reales: hoy `references` con confianza 0.5; la resolución de llamadas con árbol es el slice siguiente.
- Repo-map como record `repo-map:summary` (`{ns}/repo-map`), no como scene: `vantadb-code` depende solo de `vantadb`; el MCP puede proyectarlo a scene.
- Accessor público del conteo WAL: `FIND-1033`.
- Logger de audit concurrente: `FIND-1034`.
- `.venv`/`site-packages` en el denylist: pendiente (parte de FIND-1030).
- Catálogo `vanta://tools/catalog` y `docs/api/MCP.md` con `code_watch` / 87 tools: pendiente.
- Un archivo sin cambios no re-resuelve imports si el target aparece en una pasada posterior (hasta que cambie su contenido o suba `CHUNKER_VERSION`).
- Validación de path duplicada entre el handler MCP y el HTTP: unificar cuando cierren los carriles.

## Invariantes

- Cada arista entre símbolos declara origen y confianza; nunca `1.0` para una heurística.
- El barrido de huérfanos solo corre con walk completo (nunca borra lo no visitado).
- El scanner por líneas se conserva como fallback si tree-sitter falla.
- Un fallo de escritura no deja un archivo marcado como indexado.
