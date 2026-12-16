---
title: "FIND-918: la superficie que no existe - ninguna via crea un wiki"
kind: task
status: completed
description: "wiki_ingest exigia un wiki ya creado y ninguna superficie lo creaba: la oferta 'indexar este repo' del wizard solo podia funcionar si el wiki existia de antes. Ahora wiki_ingest acepta create:true explicito y responde created; sin el flag el error 'wiki not found' sigue siendo la senal de namespace equivocado."
id: FIND-918
---

# FIND-918 — la superficie que no existe

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-918`, 🟡 Media)
- **Origen:** cierre de `FIND-120` (2026-11-30) al cablear la oferta "indexar este repo".
- **Zona:** `vantadb-mcp/src/wiki.rs`, `vantadb-mcp/tests/wiki_tests.rs`,
  `src/cli_handlers/mcp_call.rs`, `scripts/setup-embeddings.ps1`, `docs/api/MCP.md`.
- **SDP:** `incremental-implementation`, `test-driven-development`,
  `documentation-skill` (base fija: `ponytail` lite).
- **Estado:** ✅ COMPLETED

## Premisa (medida antes de tocar código)

DB limpia (`%TEMP%/find918-premise-db`) + dos fuentes markdown:

```
vanta-cli --db <tmp> mcp-call --tool wiki_ingest \
  --args '{"namespace":"repo","slug":"smoke","root":"<tmp>/find918-premise-md"}'
→ {"content":[{"text":"wiki not found: repo:smoke","type":"text"}],"isError":true}
  exit 2
```

Sostenida. No había tool MCP, ni subcomando CLI, ni método de SDK que creara un
wiki: `WikiStore::create` (`src/wiki/store.rs:68`) sólo lo llamaban tests. La
oferta del wizard probaba con `wiki_list` y se rendía para no disparar una
llamada condenada (`scripts/setup-embeddings.ps1:664`).

## Contrato

1. Una superficie de creación, la más pequeña posible.
2. Verificación = flujo del wizard en DB limpia: crear (o ingerir) y después
   ingerir, **exit 0**, con el conteo de documentos indexados.
3. Si se añade tool MCP, actualizar el conteo **derivado** de `FIND-908`, nunca a mano.

## Decisión: `create` opt-in en `wiki_ingest`, no un `wiki_create` nuevo

| Opción | Coste | Veredicto |
|---|---|---|
| **A. `begin()`-que-crea siempre** | ~3 líneas en `worker::begin` | ❌ Enmascara el namespace equivocado: `repo:my-projet` deja de fallar y nace un wiki vacío. Hoy `wiki not found` es la única señal de que escribiste en el sitio que no era. |
| **B. `wiki_create` explícito (tool MCP nueva)** | 1 tool + `profile_allowed_tools` + catálogo + `MCP.md` + 5 literales de conteo en tests (`84`→`85` en `mcp_tests.rs`) | ❌ El wiki nace `pending` y **ningún tool de query lo responde** (`with_store` exige `ready`): su única salida útil es "ahora ingesta". Una tool para un estado inconsultable es una tool de más, y mueve el conteo que `FIND-908` acababa de consolidar. |
| **C. `create: true` opt-in en `wiki_ingest`** | ~14 líneas en el handler + 2 en `inputSchema` + un campo `created` en la respuesta | ✅ Elegida |

Por qué C cumple la advertencia de la fila: la creación **no es silenciosa** —
es un flag explícito del llamador, y el default sigue estricto. Sin el flag,
`wiki_ingest` sobre un namespace inexistente devuelve `wiki not found` igual que
antes (medido abajo, paso 5), y la respuesta dice `created: true|false` para que
la verificación distinga "no existía" de "ya estaba". Lo que **ninguna** opción
puede distinguir es "namespace nuevo querido" de "namespace nuevo por typo": eso
sólo lo declara el llamador, y por eso el default no crea.

`worker::begin` **no** cambia: la creación vive en la superficie MCP
(`handle_wiki_tool`) antes de `start_ingest`. Así el scheduler (`auto_sync`)
conserva su semántica — un `tick` sobre un wiki inexistente sigue siendo
`NotFound`, que ahí es un error de configuración, no una invitación a crear.

Fuera de alcance, declarado: sin subcomando CLI (`mcp-call` ya alcanza esta
superficie; un segundo camino es código duplicado) y sin método de SDK
(`WikiStore` es la primitiva; un wrapper Python sería una tercera copia).

## Segundo defecto, misma verificación: el server que no era el que medías

Primera corrida del flujo E2E **después** del cambio: seguía dando
`wiki not found` exit 2. Causa: `resolve_server_binary()`
(`src/cli_handlers/mcp_call.rs:204`) resolvía **PATH primero** y el
`~/.cargo/bin/vantadb-server.exe` instalado (0.9.0) respondía por el
`target/debug/vanta-cli.exe` recién compilado — y su doc comment decía "Mirrors
`cmd_server_mcp` resolution", que en realidad empieza por el hermano
(`src/cli_handlers/server.rs:362-377`). Corregido a hermano-primero: 6 líneas y
el comentario dice la verdad. Medido sin prepend de PATH en el paso 0.

## Steps

1. ✅ RED: `test_wiki_ingest_create_flag_boots_a_missing_wiki` falla con
   `create:true must boot the wiki instead of refusing: wiki not found: repo:smoke`.
   Se añadió en el mismo commit el guard inverso
   `test_wiki_ingest_without_create_still_reports_missing_wiki` (pasa ya; es el
   test que fallaría bajo `begin()`-que-crea, y asserta que el wiki **no** nace).
2. ✅ GREEN: `create` en `inputSchema` + rama de creación + `created` en la respuesta.
3. ✅ `resolve_server_binary`: hermano primero (ver arriba).
4. ✅ Wizard: `create = $true` en `$indexArgs`, probe de `wiki_list` eliminado, y
   el `run_id` ahora se extrae de verdad (`wikirun-<base36>`; el regex anterior
   `"run_id":\s*"` nunca casaba porque el JSON llega escapado dentro del sobre MCP).
   La pista de seguimiento pasa a `wiki_list` (da estado + conteo); la anterior
   (`wiki_ingest_status`) no puede funcionar desde `mcp-call` — ver Deuda.
5. ✅ `docs/api/MCP.md`: fila de `wiki_ingest` con `create`/`created` y el
   significado del default. **Sin cambios de conteo** (no se añadió tool).
6. ✅ Verificación por CLI en DB limpia (abajo).
7. ✅ Commit.

## Verificación

```
# 0. resolve, sin prepend de PATH (PATH server = ~/.cargo/bin/vantadb-server.exe)
vanta-cli mcp-call --tool wiki_ingest --args '{"namespace":"repo","slug":"smoke","root":"<tmp>","create":true}'
→ {"created":true,"run_id":"wikirun-mjbduly0n5","state":"pending"}   exit 0

# flujo del wizard en DB limpia
1. wiki_ingest create:true      → {"created":true,"run_id":"wikirun-mi7ng7gria","state":"pending"}  exit 0
2. wiki_list                    → {"count":0,"pages":[]}                                          exit 0
3. wiki_ingest (sin create)     → {"created":false,"run_id":"wikirun-mi7qurozs3","state":"pending"} exit 0
4. wiki_list                    → {"count":0,"pages":[]}                                          exit 0
5. wiki_ingest sin create, slug con typo (`my-projet`)
                                → {"text":"wiki not found: repo:my-projet","isError":true}         exit 2
6. wiki_list del typo           → wiki not found: repo:my-projet (no nació)                        exit 2
```

`count:0` es el número honesto: sin LLM configurado el build completa en modo
degradado (P4) y `sources_skipped` == nº de fuentes, así que no escribe páginas.
Que el wiki es consultable (y no `pending|processing`) lo prueba que `wiki_list`
responda en vez de `wiki not ready`. El camino con páginas ya está cubierto por
`vantadb-mcp/tests/wiki_async_ingest.rs::d19_…` (runner scripted → `wiki_read`
devuelve la página).

```
cargo nextest run -p vantadb-mcp --test wiki_tests            → 9 passed
cargo nextest run -p vantadb-mcp --build-jobs 2               → 334 passed, 1 skipped
cargo clippy -p vantadb-mcp --all-targets -- -D warnings      → ok
cargo clippy -p vantadb --bin vanta-cli -- -D warnings        → ok
rustfmt --check (los 3 .rs tocados)                           → ok
node scripts/docs/check-links.mjs                             → 0 broken (exit 0)
node scripts/docs/check-docs.mjs                              → 0 violaciones (exit 0)
```

`dev-tools/verify_changed.ps1` → **fmt/check/clippy ok, clippy-tests FAIL por
`src/metrics/core/mod.rs:923-924`** (`clippy::int_plus_one`), archivo modificado
por otro carril en paralelo (48 líneas sin commitear, no es de esta fila).

## Deuda / fuera de alcance

- **`wiki_ingest_status` no se puede pollear desde `mcp-call`** (medido:
  `Unknown run_id` exit 2 en proceso nuevo — el registro de runs es un estático
  de proceso, `vantadb-mcp/src/wiki.rs:400`). El hook del wizard ya apunta a
  `wiki_list` en su lugar. Es un defecto de la fachada async sobre un proceso
  efímero, no de la superficie de creación: fila propia.
- **`docs/index.md` desactualizado**: `gen-index.mjs --check` → 8 filas, de las
  cuales 2 no son de esta fila (`FIND-921`, `FIND-922`, carriles vivos). No se
  regeneró a propósito: hornearía filas ajenas en un fichero generado compartido.
- **`count` de páginas no se puede leer tras el build desde `wiki_ingest_status`**:
  la última instantánea es `done` (1/1) y el `IngestReport` se dropea (P4). El
  conteo de páginas se lee con `wiki_list`.

## Review

Tier **Fast** (paths: `vantadb-mcp/src/**`, `vantadb-mcp/tests/**`,
`src/cli_handlers/mcp_call.rs`, `scripts/**`, `docs/api/**`). Verificación
mecánica arriba + medición por CLI. Los dos tests nuevos fallan si la creación
se vuelve implícita (el guard inverso assertea que un ingest rechazado no crea
nada).
