---
title: "FIND-299 — indexación de código: qué existe, qué falta, dónde debe vivir y cuánto cuesta"
kind: research
status: active
description: "Auditoría medida de code_index (ejecutada contra el MCP real, no solo leída), matriz externa con CodeGraph/codebase-memory-mcp/Graphify/Aider/SCIP, veredicto de ubicación (seguir en vantadb-mcp, nunca src/code/) y de tree-sitter (adoptar: 4-6 días). Cinco defectos reproducidos, todos de contrato."
tags: [research, code-index, mcp, tree-sitter, find-299, mgr-22]
---

# FIND-299 — indexación de código: estado, hueco y decisión

**Método:** tres carriles en paralelo — research externo con fuentes fechadas, arquitectura con
`archivo:línea` y auditoría con **corridas reales** contra el servidor MCP compilado desde HEAD
(DB en `%TEMP%\opencode\probehome`, árbol intacto; guiones re-ejecutables `probe{2..6}.js`).

**Fuente de verdad del contrato:** `docs/dev/research/mgr-22-repo-map.md` (restaurado en
`7114ec20f^`; el 2026-10-24 se movió a Notion junto a otros 16 specs sin dejar mapa).

---

## §1. Qué existe hoy (medido)

`vantadb-mcp/src/code_index.rs` (1.589 L de índice + 100 de tools en `code.rs`) escribe records
`file:{rel}` y `sym:{rel}#{kind}:{name}` con aristas `defines` en un namespace de memoria, y ocho
tools read-only los consultan.

| Pieza | Estado real | Evidencia |
|---|---|---|
| Chunker Rust | scanner por líneas **con code-mask real** (comentarios, bloque anidado, strings, raw, char vs lifetime) | `code_index.rs:995-1156` |
| Chunker Python | `class`/`def`/`async def`/`import`/`from`; **sin code-mask** (solo saltea líneas que empiezan con `#`) | `:524-614` |
| Chunker TS/JS | `class`/`interface`/`type`/`function`/arrow-const/métodos; **sin máscara de bloque** y cuenta llaves dentro de strings | `:634-846` |
| Multi-idioma | **real** (tres parsers, ramas por lenguaje) pero **sin tree-sitter** (`rg tree-sitter` en `Cargo.lock` → 0) | `:514-521` |
| Aristas | `defines` (file→sym) + `references` (sym→sym, **fuera del spec**, por substring del nombre) | `:62-64`, `:310-317` |
| Incremental | hash FNV-1a del contenido **completo**; skip total; noop medido en **11 ms** vs 10.182 ms | `:194`, `:426-433` |
| Caps | 200 archivos (hard 2000), 512 KB/archivo, 300 syms, 4.000 chars/sym, 50 firmas; truncación **reportada** | `:36-56`, `:327-328` |
| Tests | 27 (14 unit + 13 integración); `13 passed` en 3,29 s | `tests/code_index_tests.rs` |
| Escala | `vantadb-mcp/src` (25 archivos/423 syms) → **10,2 s**; `src/` con 60 archivos → **timeout del server** (60 s) | probe1, probe4 |

---

## §2. Los cinco defectos reproducidos

Ninguno es teórico: cada uno tiene una corrida que lo reproduce.

**D1 · Manifiesto antes que hijos → congelamiento permanente.** El record `file` (con `hash` y
lista de símbolos) se escribe **antes** que los símbolos (`:263-265` vs `:270-306`). Si una escritura
falla, el archivo queda marcado como completo y el próximo run lo saltea por hash **para siempre**.
Reproducido con un identificador de 601 chars → key > 512 B (`src/sdk/serialization/mod.rs:270-275`):
run #1 falla con `VALIDATION_ERROR: key must be at most 512 bytes`; run #2 reporta
`skipped_unchanged:1, symbols_indexed:0` y el `fn` siguiente **nunca existe como record**, aunque el
manifiesto lo liste.

**D2 · `references` no se reconcilia y es add-only.** Borrar una llamada no borra la arista: tras
reindexar, `code_callers` sigue devolviendo el llamador viejo (probe2 paso 2). Con **dos** archivos
cambiando en la misma pasada, cada pasada agrega una copia idéntica: 1 → 2 → 3 aristas (probe3),
porque `add_edge` no deduplica (`src/sdk/api/graph.rs:192-198`).

**D3 · Rename de archivo deja fantasmas permanentes.** `a.rs`→`a2.rs`: el run reporta
`indexed_files:1, skipped_unchanged:1` y quedan `file:a.rs` y `sym:a.rs#fn:...` vivos junto a los
nuevos. `index_repo` solo itera lo que el walk encuentra (`:175`): no hay barrido de huérfanos.

**D4 · Sin versión de esquema.** El metadata guarda `hash`/`language`/`symbols`, no una
`chunker_version`. Cambiar el extractor (p. ej. al adoptar tree-sitter) **no invalida nada**,
porque el contenido no cambió: el namespace queda estructuralmente viejo y miente en silencio.

**D5 · O(S²) sobre textos completos en RAM.** `all_indexed_symbols` clona el span entero (hasta
512 KB por símbolo) y el cruce compara cada símbolo con cada símbolo (`:304-317`). A 60 archivos
revienta el `request_timeout_ms=60000` del propio server → **los caps declarados (200/2000) son
inalcanzables**. Además `sym.text` no está capado en memoria (el cap de 4.000 es solo de payload).

**Menores:** `.venv`/`venv`/`site-packages` ausentes del denylist (`:48-56`) → en un repo Python el
`max_files` se llena con terceros; y el `description` de la tool sigue diciendo *«Rust files
only»* (`:70`, `:82`, también `skills/vantadb-mcp/references/api-reference.md:109`), así que un
agente que lea `tools/list` no va a intentar Python/TS.

---

## §3. Hueco contra el spec

| Ítem del spec (`mgr-22-repo-map.md`) | Estado | Qué implica |
|---|---|---|
| Chunker tree-sitter (§3.2/§3.7 v1) | **no** | spans exactos, imports y calls reales |
| Aristas `imports` file→file (§3.1 v1) | **no** | los `import` se emiten como símbolo huérfano |
| Aristas `calls` sym→sym | **no** | `references` es el sustituto heurístico |
| `tested_by` (§3.1 v1) | **no** | — |
| Doc-comments / resumen por chunk (§3.2 v1) | **no** | el payload es texto crudo y los doc-comments se descartan |
| `code_watch` (§3.3/3.4 v2) | **no** | 86 tools en `tools/list`, ninguna `code_watch` |
| Git hooks post-commit/merge/checkout (§3.3) | **no** | ningún asset de hook menciona `code_index` |
| Scene `repo-map` (§3.7 v3) | **no** | — |
| Ranking PageRank + budget 1k (§3.5 v3) | **no** | `code_search` usa el graphrag de core sin ranking nuevo |
| `code_files` (§3.4 v4) | **stub** «not supported» | no hay forma de auditar cobertura del índice |

**La promesa central es un rediseño, no un fix.** «Quién llama a esto» hoy responde con el
**archivo dueño** + los símbolos que **mencionan el nombre**. No hay dueño de aristas: `references`
se deriva de un cruce global que solo ve la pasada actual (`:173`, `:310-317`), no se borra, se
duplica, y no puede reconciliarse porque **ninguna arista pertenece a ningún archivo**. Medido
(probe6): un archivo sin cambios que llama a un símbolo declarado después en otro archivo **no**
aparece como caller.

---

## §4. Decisión de ubicación: no promover al core

| | (a) `src/code/` | (b) seguir en `vantadb-mcp` | (c) crate `vantadb-code` `publish=false` |
|---|---|---|---|
| Consumidores que gana | Py/Node; **no** WASM (usa `std::fs`) | ninguno | Py/Node/server/mcp; no WASM |
| Golden de API | crece `tests/api/public-api.txt` | 0 | 0 (el snapshot es `-p vantadb`) |
| Semver | congela `sym:{rel}#{kind}:{name}` y `SymbolChunk` justo antes de que tree-sitter los reemplace → 2 breaking seguidos | 0 | 0 |
| Peso | entra al default build; necesita `cfg(not(wasm32))` | ya está | +1 crate opt-in |

**Veredicto: (b) ahora; (c) si aparece el 2º consumidor; nunca (a).** Razones: (1) el indexador solo
usa `Embedded::{get,put,delete,add_edge,remove_edge}`, es decir **la API pública** — un módulo que
solo consume tu API pública no vive dentro del crate que la expone; (2) `grep code_index` en `src/`
y `vanta-memory/src/` → **0 hits**, y la spec ya fijó la regla «promoción solo con 2º consumidor»
(`mgr-22-repo-map.md:121`); (3) la scene `repo-map` que la spec anticipa **solo lee** records
`kind=file` y sus `defines` (`vanta-memory/src/core/scene/scene_index.rs:48-59`), y leer no exige
promover.

**Si el objetivo es «que Python/Node indexen»**, el camino barato es (c): crate path-only que
`vantadb-python`/`vantadb-node` linkean sin arrastrar `vanta-memory`+`axum`+`reqwest`+`tokio`.
**Si el objetivo es un `/code/index` HTTP**, ya cae de su peso: `vantadb-server` linkea el MCP
(`vantadb-server/Cargo.toml:31`) y `handle_tools_call` es `pub` (`vantadb-mcp/src/lib.rs:38`) —
30 líneas de ruta axum, no mover 1.696.

---

## §5. Decisión tree-sitter: adoptar, acotado

Medido en crates.io (2026-12-07): `tree-sitter` 0.27.2 = **MIT**, 230 KB, 23.485 L (14k C + 4,9k
headers + 4,5k Rust), `rust_version 1.90`, build-dep `cc` → **compila C, no C++**. `tree-sitter-rust`
0.24.2 = MIT, 206k L de C generado; py/ts del mismo orden.

```
coste    engine + 3 gramáticas + queries ............ 4-6 días
         lenguaje nuevo después ................... 0,5-1 día
scanner  a mano ................................... 1,5-3 días/lenguaje
         y aun así no produce imports ni calls (Python = 210 L, TS = 92 L ya escritas)
```

- **Riesgo Windows: bajo.** El repo ya compila `librocksdb-sys` (C++ + bindgen): tree-sitter es un
  subconjunto estricto de lo que ya exige.
- **MSRV 1.90 ≤ 1.95.0** del workspace (`Cargo.toml:842-843`) → no bloquea.
- **Mantener el scanner como fallback** (CodeGraph también conserva un motor portátil de respaldo).
- **No adoptar** LSP/SCIP (un indexer por lenguaje, precisión máxima a coste desproporcionado) ni
  `syn`/`oxc` como reemplazo (Rust-only y JS/TS-only: 2 deps para 2 lenguajes en vez de 1 para 3).
- **Arreglar D5 antes**: con mejor recall, el O(S²) escala peor.

---

## §6. Reutilización: lo que ya existe y nadie usa

| Pieza de `vantadb` | Qué aporta aquí | `archivo:línea` |
|---|---|---|
| `put_batch` | hoy un `put` por record → N frames WAL por archivo y namespace a medio reconstruir | `src/sdk/api/memory.rs:1622` |
| `carry_graph_state` | el rewrite preserva edges: la idempotencia ya está resuelta | `src/sdk/api/memory.rs:204` |
| `graph_bfs` / `bfs_traverse` | lo que usan `code_callers/callees/impact` | `src/sdk/graph.rs:50`, `src/graph.rs:66` |
| GraphRAG (seed→expand→retrieve) | `code_search` entero, con hop-boost ya calibrado | `src/graphrag/pipeline.rs:106` |
| Híbrida BM25+vector+RRF | ranking sin escribir nada; `resolve_search_profile` da los knobs | `src/sdk/search/mod.rs:80`, `fusion.rs:82` |
| `ConfidenceClass::Derived` + `derived_from` | **el índice deja de mentir**: cada `sym:` es derivado del `file:` y V1 exige padre no vacío | `src/sdk/types/record.rs:99-104`, `:221` |
| `updated_at_ms` / `valid_at_ms` / version history | «¿cuándo se indexó esto?» sin campos nuevos | `src/sdk/version_history.rs` |
| `scan_local_sources` + denylist con `.gitignore` **real** | el walk actual tiene 7 nombres hardcodeados | `src/wiki/sources.rs:84`, `src/wiki/gitignore.rs` |
| Scenes (`SceneBlock` + `upsert_scene`) | `repo-map` como proyección regenerable = exactamente el patrón PROJECTMEM | `vanta-memory/src/core/scene/scene_format.rs:28` |
| `src/sdk/search/snippet.rs` | el snippet existe y hoy devuelve `content` vacío (FIND-300) | — |

**Dos «no» explícitos:** **TTL** haría *expirar el repo* y `code_search` mentiría en silencio (el
índice no caduca: declara frescura). **Cuarentena** es revisión humana de afirmaciones (ADR-046 D5);
un símbolo derivado no se revisa, se re-indexa.

---

## §7. Lo que hace «llamativo» al módulo, sin inventar

Graphify (el competidor más cercano: grafo + memoria + review en un server) expone `recall`/
`remember`, `review_status`, `tests_for` y `rank_files`. Traducido a nuestras piezas:

| Capacidad | Cómo se consigue aquí | Coste |
|---|---|---|
| `tests_for` | aristas `tested_by` desde `#[test]`/`fn test_*` — con tree-sitter son queries | 1-2 días tras §5 |
| `rank_files` | PageRank sobre el grafo de importadas (patrón Aider, 1k tokens) | 2-3 días |
| frescura honesta | `updated_at_ms` + hash + `chunker_version` en la respuesta | con D4 |
| memoria por repo | la scene `repo-map` ya es eso | 2-3 días |
| procesa un diff | `code_index` sobre `git diff --name-only` (lo que CodeGraph llama `affected`) | 1 día |

---

## §8. Plan recomendado, por fases

**Fase 0 — cerrar las mentiras (4-5 días, alto valor, bajo riesgo).** D1 manifiesto al final ·
D2 reconciliar `references` por dueño de archivo · D3 barrido de huérfanos en el walk · D4
`chunker_version` en el hash · D5 capar el texto en memoria y acotar el cruce · `.venv` en el
denylist · `description` de la tool sin «Rust only» · `code_files` real.

**Fase 1 — tree-sitter (4-6 días).** Engine + rs/py/ts, `imports` file→file, `calls` sym→sym,
doc-comments al payload. Scanner como fallback. Aquí `code_callers` empieza a decir la verdad por
construcción, no por heurística.

**Fase 2 — watcher (2-3 días).** `code_watch` sin daemon dentro del MCP (el server es stdio y
bloquearía el event loop): tool que reporta frescura y hook post-commit que invoca `code_index`.

**Fase 3 — repo-map scene + ranking (4-6 días).** Scene `repo-map` sobre los records existentes,
PageRank sobre `imports`, budget 1k tokens para el mapa inyectable.

**Fase 4 — superficie (opcional).** `/code/index` HTTP (30 L) y crate `vantadb-code` si aparece el
2º consumidor real.

**Total: 3-4 semanas de una persona, o 1,5-2 con carriles paralelos** (Fase 0 y 1 son independientes
salvo D5→Fase 1).

**Lo que no recomiendo:** promover a `src/code/` antes de que tree-sitter estabilice el contrato;
comprar precisión con LSP/SCIP; y seguir alimentando `references` por substring en vez de
reemplazarlo.

---

## §9. Convenciones MCP vigentes (2026)

`MAX_MCP_OUTPUT_TOKENS=25.000` sigue vigente (warning a 10k, persist-to-file >50k chars), pero la
práctica nueva es `_meta["anthropic/maxResultSizeChars"]` **por tool** (hasta 500.000), que sube el
techo sin tocar la variable global — justo lo que `code_index` necesita al devolver un reporte. MCP
revisión **2026-07-28**: `resultType` obligatorio, `structuredContent` abierto, `ttlMs`/`cacheScope`
en resultados cacheables. Del otro lado del budget: CodeGraph reporta **+80 % de contexto residual**
con respuestas densas — refuerza capar el repo-map inyectado a ~1k tokens.

## §10. Fuentes

Verificadas 2026-12-07: npm registry (`@colbymchenry/codegraph`), README `colbymchenry/codegraph`,
graphify.com/mcp, aider.chat/docs/repomap.html, crates.io (`tree-sitter` 0.27.2, `tree-sitter-rust`,
`syn` 2.0.90), api.github.com (`oxc-project/oxc`, `potpie-ai/potpie`, `scip-code/scip`),
docs.claude.com MCP, modelcontextprotocol.io spec 2026-07-28, arXiv 2509.16112 (CodeRAG).
Confianza media: dossier interno `docs/dev/extraccion/codebase-memory-mcp/`.
No verificadas: `rustpython-parser` (licencia/MSRV); cifras de benchmark de CodeGraph
(auto-reportadas por el vendor).
