---
title: "FIND-674: benchmark de MCP Server y Code Mode medido contra el servidor real"
kind: task
status: completed
description: "Medido contra vantadb-server --mcp: full 84 tools 68643 B (17161 tok), brain 16 tools 17273 B (-74.84%), vanta_dispatch 535 B (-99.22%); dispatch 1.03x el directo (criterio <2x) y proxy +0.0000 % de bytes (criterio <5%). Los dos criterios, MET."
id: FIND-674
type: feature
---

# FIND-674 — Benchmark estándar de MCP Server y Code Mode

- **Prioridad:** 🟠 Alta · **Origen:** *ProMCP* (ACL Findings 2026), *MCP-Universe* (`arXiv:2508.14704`)
- **Creado:** 2026-11-22 · **Harness:** 2026-11-27 · **Corrida:** 2026-11-28
- **Estado:** ✅ COMPLETED — MEDIDO: los dos criterios fijados antes de ver números se cumplen, con la
  salvedad de carga declarada abajo.

## Dos premisas de la fila que había que corregir antes de medir

| La fila decía | En el árbol |
| :--- | :--- |
| «`cargo build -p vantadb-mcp` y correr `target/debug/vantadb-mcp`» | `vantadb-mcp` es una **librería**: `publish = false`, sin `src/main.rs` y sin `[[bin]]` en su `Cargo.toml`. Ese binario **no existe ni puede existir**. El servidor MCP stdio es **`vantadb-server --mcp`** (`vantadb-server/src/main.rs:26` `MCP_FLAG`; `:72` `vantadb_mcp::run_stdio_server_auto`). |
| «los tres perfiles (`full`, `brain`, `code`)» | `McpProfile` tiene **cinco** valores y ninguno es `code`: `agent`, `brain`, `full`, `dev`, `memory` (`vantadb-mcp/src/config.rs:22-39`). La superficie de *Code Mode* es **una tool**, `vanta_dispatch`, invocable sólo en `brain` (`handlers/tools.rs:5391` positivo; `:5411` negativos). |
| «JSON-RPC por stdio **y HTTP**» | El transporte MCP es **stdio**. El único endpoint HTTP es el **proxy de escritor** en loopback que abre la instancia writer para que una segunda instancia pueda reenviarle las llamadas (`server.rs:189` `spawn_writer_http`, puerto efímero). Por eso el coste de HTTP no es un segundo transporte: **es** el hop de proxy, y se mide como tal. |

## Lo que se añadió al arnés (y sólo eso)

`benchmarks/mcp_profile_bench.py` ganó el **cliente stdio JSON-RPC** que la fila dejó como
«gancho declarado»: `initialize` → `notifications/initialized` → `tools/list` → `tools/call`,
con un hilo lector y timeouts (un servidor muerto no cuelga el bench), `stderr` a fichero (el
servidor loguea ahí y una tubería sin leer lo bloquearía) y poblaciones afirmadas antes de
comparar. Cero cambios en `vantadb-mcp/**`, `vanta-proxy/**` y `src/**`.

## (1) Coste de inyección de esquema — lo que el cliente paga por sesión

Renderizado por el servidor real, `VANTADB_MCP_PROFILE=<perfil>`, una captura por perfil
(`tools/list`), bytes exactos del array `tools` y estimación de tokens a 4 B/token — la
constante está declarada y etiquetada (es una **estimación**, no un tokenizer):

| perfil | tools | bytes | tokens (est.) | reducción vs `full` | línea de wire |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `full` | **84** | **68 643** | ~17 161 | — | 68 688 B |
| `brain` | **16** | **17 273** | ~4 318 | **74.84 %** | 17 318 B |
| `code` (`vanta_dispatch` solo) | **1** | **535** | ~134 | **99.22 %** | — |

Aritmética publicada: `1 - 17273/68643 = 0.7484` y `1 - 535/68643 = 0.9922`. La superficie
`code` se extrae de **la captura real de `brain`** (no de un fixture): `vanta_dispatch` es una
de las 16 tools que ese perfil lista, y su esquema completo ocupa **535 B**.

## (2) Latencia JSON-RPC (stdio, `tools/call` directo)

30 muestras por tool y perfil, 3 de calentamiento descartadas, **0 errores** en 112 peticiones
(`full`) y 145 (`brain`); las cifras de abajo salen del informe. **Salvedad de carga:** la
corrida se hizo con un `maturin build --release` del binding Python compilando en paralelo
(5 procesos `rustc`), así que el **nivel absoluto está inflado**; los criterios de abajo son
**cocientes dentro de la misma corrida** y no dependen del nivel.

| perfil | tool | n | p50 (ms) | p95 (ms) | p99 (ms) |
| :--- | :--- | ---: | ---: | ---: | ---: |
| `full` | `memory_put` | 30 | 6.130 | 6.480 | 6.498 |
| `full` | `memory_recall` | 30 | 0.663 | 0.847 | 0.895 |
| `full` | `context_assemble` | 30 | 0.488 | 0.885 | 1.076 |
| `brain` | `memory_put` | 30 | 6.357 | 7.719 | 8.259 |
| `brain` | `memory_recall` | 30 | 0.755 | 1.430 | 1.491 |
| `brain` | `context_assemble` | 30 | 0.520 | 0.734 | 0.998 |

## (3) Dispatch por `code` y overhead de proxy — los dos criterios

Criterio fijado **antes** de ver números y escrito en el JSON (`criterion`):

```
dispatch p50 < 2x el p50 de la llamada directa  ->  medida 1.0278x   -> MET
overhead de proxy < 5 % de los bytes            ->  medida +0.0000 % -> MET
```

- **Dispatch:** `memory_recall` directo p50 **0.755 ms** → a través de `vanta_dispatch`
  **0.776 ms** (×1.0278). El meta-tool añade **21 µs** de sobrecoste: el sobrecoste de la
  superficie de 1 tool es despreciable frente a los 17 000 tokens que ahorra.
- **Proxy:** segunda instancia sobre el **mismo** `VANTADB_STORAGE_PATH` → `DatabaseBusy` →
  fallback a proxy sobre el endpoint loopback de la writer (MCP-35). La misma `tools/call`
  medida en las dos: **432 B → 432 B**, `+0.0000 %` (el proxy reenvía el payload sin envolverlo).
  Coste declarado y no juzgado por el criterio: el **p50 pasa de 0.741 a 1.626 ms** (×2.1943) por el
  hop extra — en absoluto, +0.885 ms por llamada.

## Qué queda fuera (declarado, no oculto)

- **Latencia HTTP de MCP**: no existe como transporte (ver la tabla de premisas); el hop de proxy
  es lo único con HTTP y está medido arriba.
- **`WriteBack::track` de `vanta-proxy`**: el proxy de la fila (el crate `vanta-proxy`, proxy de
  LLM con write-back) es otra pieza: exige un upstream y capturas proxied/directo sobre
  respuestas de chat, no sobre `tools/call`. No se midió aquí y el JSON lo declara en
  `not_measured`. Lo que **sí** está medido es el proxy del servidor MCP, que es el que un
  cliente MCP atraviesa.

## Drift medido de paso (no se toca: fuera de zona)

El `initialize` anuncia «access all **88** tools via `vanta_dispatch`»
(`vantadb-mcp/src/handlers/initialize.rs:23`) mientras el perfil `full` **lista 84** y el
comentario de `brain` habla de 90 invocables. Son tres números distintos para el mismo catálogo,
y sólo el 84 está medido. Va como fila aparte (`FIND-908`): es una cadena de Rust en
`vantadb-mcp/**`.

## Impacto mapeado (Regla 0)

- **Leídos completos:** `benchmarks/mcp_profile_bench.py` (231 líneas, reescrito con el cliente),
  `vantadb-server/src/main.rs`, `vantadb-mcp/src/handlers/initialize.rs`,
  `vantadb-mcp/src/config.rs` (§`McpProfile`), `vantadb-mcp/src/handlers/tools.rs`
  (§`handle_tools_list`, §`profile_allowed_tools`, §`profile_allows_call`, §`vanta_dispatch`),
  `vantadb-mcp/src/server.rs` (§`dispatch_request`, §`spawn_writer_http`, §`run_stdio_server_auto`).
- **Referencias hacia dentro:** ninguna — el arnés vive en `benchmarks/`.
- **Veredicto:** se tocaron `benchmarks/mcp_profile_bench.py`, sus capturas y su artefacto.
  **Cero cambios** en `vantadb-mcp/**`, `vanta-proxy/**` y `src/**`.

## Verificación

- `cargo build -p vantadb-mcp -j 2` → OK (14m 38s); `cargo build -p vantadb-server -j 2` → OK (6m 24s).
- `target/debug/vantadb-server.exe --version` → `vantadb-server 0.9.0 (commit c73e5787b, worktree dirty)`.
- `python benchmarks/mcp_profile_bench.py --server-cmd "target/debug/vantadb-server.exe --mcp"
  --samples 30 --warmup 3 --captures-dir evals/results/mcp_captures
  --json evals/results/mcp_profile_bench.json` → **exit 0**, ambos criterios MET, `errors=0`.
- `--self-check` → OK (la contabilidad del fixture sintético no cambió) y el evaluador de criterio
  se prueba en las dos direcciones (1.5× MET / 2.5× VIOLATED).
- `ruff check` + `ruff format --check` → limpios.
- `node scripts/docs/check-docs.mjs` → `GATING: all clear`.

## Review (P2-01)

Tier: **Fast**. Verify: corrida real con poblaciones afirmadas (84 tools, 30 muestras/tool,
0 errores), criterios evaluados y con exit code que puede fallar (1 si se viola), capturas
versionadas para que la contabilidad sea reproducible sin servidor. **approve**.
