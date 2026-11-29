---
title: "FIND-120: el scan del wiki dejaba de ser .md-only - y el traversal nunca excluyó nada"
kind: task
status: in-progress
description: "scan_local_sources acepta ahora lo que declara el registro de ingestores, con denylist de directorios y locks. Queda la mitad gitignore-aware y las fases (b)-(e) del onboarding."
id: FIND-120
---

# FIND-120 (parcial): del filtro `.md` al registro de ingestores

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-120`, `PARCIAL-REAL`)
- **Origen:** análisis integral 2026-09-18 (puntos 8/13) · **Ver:** `FIND-299`
- **Esfuerzo:** fila grande (1-2 sem); este slice 🟡 1 h · **Creado:** 2026-11-29
- **Estado:** ⏳ IN PROGRESS — el delta acotado por el owner está cerrado; la fila sigue PARCIAL
  en el Backlog con el resto escrito (D4).

## Premisa (medida en HEAD)

`src/wiki/sources.rs:39` filtraba `ext == "md"` aunque desde `42fb7c86a` existe
`ingestors::default_ingestors()` (`src/wiki/ingestors.rs:599-606`) y
`scan_ingestable_sources` ya decide por registro (`:631`). Dos mediciones sobre HEAD:

```
cargo test -p vantadb --lib wiki::sources
scanner_accepts_every_registry_format ... FAILED
  left: ["a.md"]   right: ["a.md","b.txt","c.json","d.csv","e.markdown","f.jsonl"]
scanner_skips_dependency_noise ... FAILED
  left: ["keep.md","node_modules/pkg/readme.md"]   right: ["keep.md"]
```

La segunda es la que importa: **el traversal nunca excluyó nada** — `node_modules` se
recorría ya con el filtro `.md` (el `readme.md` de un paquete entraba al wiki). Con el
filtro ampliado al registro, además entraría `package-lock.json` (es `json`).

## Formato que promete el wizard: 0

`rg -n "formato|\.md|\.txt|\.json|\.csv|ingest" scripts/setup-embeddings.ps1` → el wizard
sólo trata **modelos ONNX + bloques MCP** (`embeddings/manifest.json`, `tokenizer.json`,
`mcp-*.json`); no promete ningún formato de documento. La oferta "indexar este repo" es la
fase (e), todavía pendiente. El registro cubre md/markdown/txt/json/jsonl/csv.

## Lo implementado

- `scan_local_sources` acepta por **registro** (`default_ingestors()`), no por extensión
  hardcodeada: una sola fuente de verdad para "qué formato entra".
- `walk_files` gana `SKIP_DIRS` (`.git`, `.hg`, `.svn`, `.next`, `.turbo`, `.venv`,
  `__pycache__`, `build`, `dist`, `node_modules`, `target`, `venv`, `vendor`) y `SKIP_FILES`
  (`cargo.lock`, `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `poetry.lock`,
  `pipfile.lock`, `composer.lock`, `gemfile.lock`), comparados en minúsculas sobre el
  **nombre**, no sobre la ruta. Compartido por ambos scanners (`collect_text_files`).
- `ponytail:` denylist hardcodeada, no lector de `.gitignore`. Cubre el ruido que produce
  todo repo JS/Rust/Python sin parsear nada; un `.gitignore` de usuario (p. ej. `scratch/`)
  no se respeta todavía — ése es el delta que queda en la fila.

## Steps

1. ✅ RED: `scanner_accepts_every_registry_format` + `scanner_skips_dependency_noise`.
2. ✅ GREEN: registro en el `accept` + denylist en `walk_files`.
3. ✅ `scanner_filters_non_md_and_empty_files` → `scanner_filters_non_registry_and_empty_files`
   (`.txt` ya es válido; el rechazo se prueba con `.png`).
4. ✅ Verify: `wiki::*` 38/38 · `tests/wiki_ingestors.rs` 4/4 · `cargo test -p vanta-memory -j 2`
   exit 0 (es el consumidor de `scan_local_sources`).

## Delta que queda (la fila NO se cierra)

- (a) **gitignore-aware**: respetar el `.gitignore` del repo escaneado (0 hits de
  `gitignore`/`WalkBuilder` en `src/`). Dueño: quien tome `FIND-120` completo.
- (b) chunking por símbolo (tree-sitter) — hoy por caracteres (`src/wiki/chunker.rs:19`).
- (c) escena `repo-map`; (d) hook de re-indexación incremental; (e) oferta "indexar este
  repo" en el wizard.
