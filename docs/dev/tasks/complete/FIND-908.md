---
title: "FIND-908: un solo numero de tools, derivado del registro"
kind: task
status: completed
description: "initialize decia 88 tools, el perfil full lista 84, brain decia 90 y el catalogo del recurso sumaba 93. Ahora el numero sale del registro en runtime y un test falla si initialize y tools/list divergen."
id: FIND-908
---

# FIND-908 — tres números para el mismo catálogo

## Metadata

- **Estado:** ✅ COMPLETED
- **Tipo:** fix (contrato público)
- **Zona:** `vantadb-mcp/**`, `docs/api/MCP.md`

## Premisa (medida)

Medido con `cargo test -p vantadb-mcp`: `initialize` decía **88** tools
(`handlers/initialize.rs:23`, literal en el texto que **todo** cliente lee al
conectar) mientras `tools/list` devolvía **84**. El comentario del perfil
`brain` decía **90** (`tools.rs:28` de aquel momento) y el recurso
`vanta://tools/catalog` declaraba `total_tools: 88` mientras sus propias
familias sumaban **93**.

Medición al abrir (RED, test nuevo):

```
initialize claims 88 tools while tools/list returns 84
  left: 88
 right: 84
```

## Contrato

1. **Una sola fuente de verdad**: el conteo sale del registro en ejecución, no
   de un literal.
2. Si el número correcto es **84** (lo que el cliente ve en `tools/list`),
   `initialize` y el manual se corrigen.
3. Un test que compare `initialize` contra `tools/list` y **falle si divergen**.
4. `docs/api/MCP.md` y las demás referencias alineadas.

## Spec

| Decisión | Elección | Por qué |
|---|---|---|
| Dónde vive la verdad | `handlers::tools::listed_tool_count(config)` = `profile_allowed_tools(profile)` con el mismo filtro `allow_tools` que aplica `handle_tools_list` | Es literalmente lo que `tools/list` devuelve: no hay segunda definición que pueda desviarse |
| Quién lo usa | `initialize::server_instructions(config)` interpola el número; `handle_initialize` recibe `&McpConfig` | Sin config, `initialize` no puede saber el perfil activo — el número seguiría siendo el de otro cliente |
| Universo de dispatch | `~90` → **98 medidos** (90 listables + 8 absorbidos dispatch-only); se dice «every known tool» en los textos que no necesitan cifra | `tool_is_known` = `full` ∪ `brain` ∪ `absorbed_canonical`; el 90 viejo omitía los 8 absorbidos |
| Catálogo del recurso | `total_tools` se cuenta de las familias que el propio catálogo lista (**93**) y se elimina el literal `88` | Un total escrito a mano sobre un contenido escrito a mano es una divergencia esperando |
| ¿Exponer al SDK? | No | `OperationalMetrics` (SDK) es otro contrato con su propio conteo; el número es de la superficie MCP, no del motor |

## Impacto mapeado (Regla 0)

- **Leídos completos:** `vantadb-mcp/src/handlers/initialize.rs`,
  `vantadb-mcp/src/handlers/resources.rs` (§catálogo + `handle_resources_read`),
  `vantadb-mcp/src/handlers/tools.rs` (§`handle_tools_list`,
  `profile_allowed_tools`, `absorbed_canonical`, `tool_is_known`),
  `vantadb-mcp/src/config.rs`, `vantadb-mcp/src/lib.rs`,
  `vantadb-mcp/src/server.rs` (§los dos `dispatch_request*`).
- **Referencias entrantes:** `handle_initialize` — `server.rs:678`, `server.rs:804`,
  `lib.rs:40` (re-export), `tests/mcp_tests.rs` (6 llamadas).
  `SERVER_INSTRUCTIONS` — sólo `initialize.rs` (y no era alcanzable fuera de la
  crate: `mod handlers` es privado).
- **Referencias salientes:** `metadata::*`, `McpConfig`, `McpProfile`.
- **Veredicto:** el cambio de firma toca 2 call sites de producción y 6 de test,
  todos en zona. Sin impacto en `vantadb` (el motor no ve la superficie MCP).

## Steps

1. ✅ RED: `test_initialize_tool_count_matches_tools_list` (medido arriba).
2. ✅ `listed_tool_count(config)` derivado del registro.
3. ✅ `server_instructions(config)` + `handle_initialize(params, config)` + los 2 call sites.
4. ✅ Catálogo: `total_tools` contado de las familias; literal `88` eliminado.
5. ✅ Textos sin cifra (o con la cifra correcta): `vanta_dispatch` description,
   `config.rs` (2 doc comments), `MCP.md` (§Tool Families, §Profiles, tabla
   `vanta_dispatch`, nota de `FIND-159`, footer de Last sync).
6. ✅ `test_tool_catalog_total_matches_its_families` — el catálogo no puede
   mentir sobre su propio tamaño.

## Verificación

```
cargo test -p vantadb-mcp --test mcp_tests -- test_initialize_tool_count_matches_tools_list test_tool_catalog_total_matches_its_families
  → 2 passed
cargo nextest run -p vantadb-mcp --build-jobs 2
  → 206 passed, 1 skipped
```

Números medidos al cerrar (perfil → `tools/list`): `full` **84**, `brain` **16**,
`agent` **39**, `dev` **38**, `memory` **22**; catálogo **93**; alcanzable por
`vanta_dispatch` **98**.

## Deuda / fuera de alcance

- `cargo test -p vantadb-mcp --lib` (runner de proceso único) falla en
  `threads::memory_feed_tests::thread_send_captures_l0…` y
  `memory_scheduler::tests::backfill_revives…` **por contaminación de estado
  global entre esos dos tests** (cada uno pasa solo; nextest, un proceso por
  test, 206/206). No es de este cambio: ninguno de los archivos tocados
  participa. Queda como hallazgo para una fila propia.
- `benchmarks/mcp_profile_bench.py:723` imprime la etiqueta `88 tools` — fuera
  de la zona declarada de esta fila.

## Review

Tier **Fast** (paths: `vantadb-mcp/src/**`, tests, `docs/api/**`). Verify
mecánico + spot-check: los dos tests nuevos fallan si la cifra se separa, y el
resto de la suite MCP sigue verde bajo el runner del repo.

Origen: `FIND-674` (medición 2026-11-28).
