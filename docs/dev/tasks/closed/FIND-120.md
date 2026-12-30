---
title: "FIND-120: el scan del wiki dejaba de ser .md-only - y el traversal nunca excluyó nada"
kind: task
status: closed
description: "El scan del wiki acepta el registro de ingestores, tiene denylist y ahora respeta el .gitignore del repo. El wizard ya ofrece indexar. Queda chunking por símbolo, escena, hook y la superficie de creación de wiki."
id: FIND-120
---

# FIND-120 (parcial): del filtro `.md` al registro de ingestores, y del denylist al `.gitignore`

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-120`, `PARCIAL-REAL`)
- **Origen:** análisis integral 2026-09-18 (puntos 8/13) · **Ver:** `FIND-299`
- **Esfuerzo:** fila grande (1-2 sem); los slices cerrados suman ~2 h · **Creado:** 2026-11-29
- **Estado:** ✅ CLOSED (2026-12-27 — higiene de cierre: delta acotado ya entregado y migrado a `docs/dev/avance/activo/vanta-memory.md:611`; sin fila en `Backlog.md`)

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

## Slice 1 (cerrado 2026-11-29): del filtro `.md` al registro

- `scan_local_sources` acepta por **registro** (`default_ingestors()`), no por extensión
  hardcodeada: una sola fuente de verdad para "qué formato entra".
- `walk_files` gana `SKIP_DIRS` (`.git`, `.hg`, `.svn`, `.next`, `.turbo`, `.venv`,
  `__pycache__`, `build`, `dist`, `node_modules`, `target`, `venv`, `vendor`) y `SKIP_FILES`
  (locks), comparados en minúsculas sobre el **nombre**, no sobre la ruta. Compartido por
  ambos scanners (`collect_text_files`).

## Slice 2 (cerrado 2026-11-30): `.gitignore`-aware

### Qué se eligió, y por qué no la crate

Tres opciones sobre la mesa: **(a)** la crate `ignore` (la de ripgrep), **(b)** un parser
mínimo propio, **(c)** soportar sólo patrones simples y documentarlo.

Elegido **(b)**, con lo perdido medido abajo. La razón no es "menos código" — la crate es
más correcta en sintaxis y ya trae el walker. Las razones son tres, y la tercera es la
decisiva:

1. **No hay dependencia que reusar.** `ignore`, `globset` y `walkdir` **no están** en
   `Cargo.lock` (`walkdir` sí, como transitiva de otra cosa; `ignore`/`globset` no). Es un
   árbol de dependencias nuevo en el crate raíz.
2. **El crate raíz es el que más superficies toca:** `vantadb` se linkea en `vanta-cli`,
   `vantadb-server`, `vantadb-mcp`, `vantadb-python` y `vantadb-wasm`. Una dependencia
   nueva ahí se paga en cada build y hay que re-validar el target wasm.
3. **El traversal ya existía y es compartido** (`collect_text_files`, usado también por
   `scan_ingestable_sources`). `ignore` no se enchufa: reemplaza el walker, y con él el
   guard de contención (`canonicalize` + `starts_with`) y el corte por presupuesto. Adoptar
   la crate era reescribir la función compartida, no añadir un lector.

`src/wiki/gitignore.rs` (~150 líneas + 7 tests unitarios) es, en la práctica, la opción (c)
**más** lo que se pudo cubrir sin parser de verdad.

### Qué cubre (probado)

`.gitignore` de la raíz **y de cada subdirectorio** (el stack se apila al entrar y se
trunca al salir, así que una regla sólo aplica a su subárbol):

| Sintaxis | Cubierta | Test |
|---|---|---|
| comentarios y líneas en blanco | sí | `comments_blanks_and_empty_patterns_are_dropped` |
| `!negación` (gana la última regla) | sí | `last_matching_rule_wins`, `scanner_respects_gitignore_patterns` |
| `/dir/` (sólo directorios) | sí | `directory_only_rules_skip_files` |
| `/ancla` y `a/b` (anclado) | sí | `anchored_patterns_do_not_match_deeper_basenames` |
| `**` como segmento completo | sí | `globstar_spans_zero_or_more_segments` |
| `*` y `?` dentro de un segmento | sí | `segment_globs_stop_at_separators` |
| un `.gitignore` anidado que **sobreescribe** al padre | sí | `nested_gitignore_overrides_parent` |

### Qué se pierde (medido, no supuesto)

- **Clases de caracteres `[abc]` / `[!abc]`:** se comparan literalmente, así que un patrón
  con clase **no matchea nada**. Fijado por `character_classes_are_a_documented_gap`.
  Un `.gitignore` típico de Python/JS rara vez las usa (`*.pyc`, `dist/`, `*.min.js` no las
  necesitan); una repo que las use indexará de más, nunca de menos.
- **Escapes `\#` / `\!`:** una línea que empieza con `#` es comentario aun si git la
  escaparía.
- **`**` embebido en un segmento** (`a**b`): sólo se trata como comodín el segmento `**`
  completo.
- **`.git/info/exclude` y el `core.excludesFile` global:** no se leen. Lo que no está en un
  `.gitignore` versionado, no se respeta.
- **`.gitignore` por encima de la raíz escaneada:** escanear `repo/sub` **no** ve
  `repo/.gitignore`. El repo escaneado debe pasarse por su raíz para que el filtro sea el
  suyo.

### Paridad que parece bug y no lo es

Se poda el directorio ignorado, así que una negación **dentro** de él nunca resucita un
archivo. Es exactamente la regla de git ("no se puede re-incluir un archivo si un
directorio padre está excluido"), fijada por
`negation_inside_an_ignored_directory_does_not_resurrect` para que nadie la "arregle".

### `.gitignore` del test de población

`scanner_respects_gitignore_patterns` usa éste, con las cuatro cosas que el hallazgo pedía
—negación, directorio ignorado, `**` y un caso que **debe** indexarse cerca de un patrón:

```gitignore
# build output

generated/
*.draft.md
!keep.draft.md
**/logs/**
docs/*.tmp.md
```

Archivos plantados y resultado esperado (`assert_eq!` sobre la lista completa):

| Archivo | Regla | Entra |
|---|---|---|
| `keep.md` | ninguna | sí |
| `keep.draft.md` | `!keep.draft.md` (anula a `*.draft.md`) | **sí** (negación) |
| `other.draft.md` | `*.draft.md` | no |
| `generated/out.md` | `generated/` | no (dir podado) |
| `sub/logs/today.md` | `**/logs/**` | no |
| `docs/today.tmp.md` | `docs/*.tmp.md` (anclado) | no |
| `docs/today.md` | **ninguna** — vecino de un patrón que no lo toca | **sí** (near-miss) |

La negación está al mismo nivel que su regla a propósito: dentro de `generated/` git
tampoco la honraría.

## Slice 3 (cerrado 2026-11-30): fase (e), la oferta del wizard

`scripts/setup-embeddings.ps1` no mencionaba indexado (`rg -n "formato|\.md|\.txt|\.json|\.csv|ingest"`
→ sólo modelos ONNX y bloques MCP). Se añade el bloque `S1c`:

- Pregunta interactiva, **default No** (la primera indexación puede tardar; sin LLM el
  build completa en modo degradado P4). En `-NonInteractive` imprime el comando equivalente.
- Llama a **lo que ya existe**, sin pipeline nuevo:
  `vanta-cli --db <db> mcp-call --tool wiki_ingest --args '{"namespace":"repo","slug":"<repo>","root":"<cwd>"}'`
  (`src/bin/vanta-cli.rs:367` → `cmd_mcp_call` → `vanta-mcp/src/wiki.rs:267`, que arranca el
  build async y devuelve `run_id`; el wizard imprime cómo pollear `wiki_ingest_status`).
- Reusa `Get-VantaCli` (extraída de la prueba viva, que ahora delega) y un `Get-RepoWikiSlug`
  que sanea el nombre del directorio a `[a-z0-9-]`.

### Bloqueo medido: no hay superficie que cree un wiki

`wiki_ingest` exige un wiki **ya creado** (`vanta-memory/src/ingest/worker.rs:75-80` →
`IngestError::NotFound`) y **ningún producto lo crea**: no hay tool MCP (`wiki_*` son
search/read/list/graph/ingest/ingest_status), ni subcomando CLI, ni método de SDK. Sólo
existe `WikiStore::create` en Rust, y lo usan los tests (`vantadb-mcp/tests/wiki_roundtrip_e2e.rs:82`).

Medido contra un DB limpio:

```
vanta-cli --db <tmp> mcp-call --tool wiki_ingest --args '{"namespace":"repo","slug":"smoke","root":"<dir>"}'
{"content":[{"text":"wiki not found: repo:smoke","type":"text"}],"isError":true}      exit=2
```

Por eso la oferta **prueba primero** (`wiki_list`) y, si el wiki no existe, lo dice y deja
el comando para cuando exista, en vez de disparar una llamada condenada. Sin ese probe la
oferta parecía un bug del wizard.

**El arreglo correcto no está en esta zona:** es "crear el wiki si falta" en
`vanta-memory/src/ingest` (carril `WIRE-21/22`) o un `wiki_create` en `vantadb-mcp/src/wiki.rs`
(ninguno de los dos es zona de esta fila). Queda como delta con dueño, abajo.

## Verificación (2026-11-30)

```
cargo test -p vantadb --lib -- wiki                       50/50 ✅ (incluye 4 tests nuevos de scanner
                                                          y 7 unitarios del matcher)
cargo test -p vantadb --test wiki_ingestors                 4/4 ✅
cargo test -p vanta-memory -j 2                            exit 0 ✅ (consumidor de scan_local_sources)
cargo nextest run -p vantadb --profile audit --build-jobs 2 3077 passed, 4 skipped ✅
cargo clippy -p vantadb --lib --all-features -- -D warnings  limpio ✅
RUSTDOCFLAGS=-D warnings cargo doc -p vantadb --no-deps --lib 0 ✅
cargo fmt --all -- --check                                 limpio ✅
```

Nota: `-p vanta-memory --test wiki_ingestors` (como pedía el encargo) no existe — ese
target vive en el paquete `vantadb`. Corrido donde está.

## Delta que queda (la fila NO se cierra)

- (b) **chunking por símbolo** (tree-sitter) — hoy por caracteres (`src/wiki/chunker.rs:19`).
  Ojo: para **Rust** ya existe un chunker por símbolo (`vantadb-mcp/src/code_index.rs:19-22`,
  scanner de declaraciones por líneas, sin tree-sitter) que escribe a un namespace de memoria
  en vez de al wiki; unificarlos es la decisión de diseño pendiente.
- (c) **escena `repo-map`**.
- (d) **hook de re-indexación incremental** (`skills/vantadb-mcp/assets/hooks/`).
- (e2) **superficie de creación de wiki** — bloquea que la oferta del wizard funcione en un
  install limpio. Dueño natural: carril `WIRE-21/22` (`vanta-memory/src/ingest`) o el dueño
  de `vantadb-mcp/src/wiki.rs`. La alternativa mínima, si se prefiere no dar tool nueva: que
  `begin()` cree el wiki cuando falta, con el mismo `last-write-wins` que ya usa
  `request_ingest`.
- Clases de caracteres en el lector de `.gitignore` (ver arriba): se cambia a `ignore`/`globset`
  el día que un repo real las necesite; hoy no hay evidencia de que las necesite.
