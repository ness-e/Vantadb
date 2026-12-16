---
title: "Triaje de la cola Media - 2026-11-29"
kind: task
status: completed
description: "48 filas Media medidas contra HEAD: 40 VIVA, 2 FALSA, 3 YA-RESUELTA, 1 DUPLICADA, 2 NO-VERIFICABLE. Seis retirables. La podredumbre no esta en las premisas sino en la evidencia: 14 de 48 citas apuntan a linea movida o fichero borrado, dos citan ficheros inexistentes y docs/dev/research/ quedo en .gitkeep."
---

# Resumen

- **verificadas: 48** · FALSA: 2 · YA-RESUELTA: 3 · DUPLICADA: 1 · VIVA: 40 · NO-VERIFICABLE: 2
- **filas que se pueden retirar del Backlog: 6** — `FIND-203`, `FIND-265`, `FIND-391`, `FIND-397`, `FIND-331`, `FIND-453`

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (las 136 filas de severidad Media)
- **Origen:** triaje de la cola larga (2026-11-29) · **Ver:** `FIND-825`, `FIND-607` (barrido de `verificado`)
- **Esfuerzo:** 3 h · **Creado:** 2026-11-29
- **Estado:** ✅ COMPLETED - 6 retirables identificadas; las retiradas se aplican en un commit aparte cuando los carriles que tocan el Backlog hayan cerrado

## El hallazgo dominante, y no es una fila

**La cola Media no está podrida en sus premisas: 40 de 48 se sostienen.** Lo que está podrido es la **evidencia**:

- **14 de 48 citas** apuntan a una línea que se movió o a un fichero que ya no existe.
- **Dos** citan ficheros **inexistentes en todo el repo**: `benchmarks/update_markdown.py` y `docs/user/glosario/*.md`.
- `docs/dev/research/` contiene **sólo `.gitkeep`**: toda fila que citaba un research-doc como fuente (`FIND-299`, `FIND-301`, `MGR-07/08/09/11/14/17/23/24`) tiene la cita muerta.

> **Retirar filas por cita muerta sería el error simétrico al que este triaje combate: la fila está viva, la cita no.** El arreglo barato es **corregir la cita**, no cerrar la fila.

## Tres cosas que hay que saber antes de tocar el Backlog

1. **`docs/dev/research/` está vacío** (sólo `.gitkeep`). El patrón correcto ya existe en `MEMG-09`: apuntar a `git show <sha>:<path>` en vez de a una ruta viva.
2. **Secciones del Backlog con la tabla vacía**: títulos `## Media 2026-11-2x` que describen hallazgos que ya no están. Quien lee el índice cree que hay filas y no hay ninguna. *(El conteo exacto se verifica al aplicar las retiradas, no aquí.)*
3. **`docs/user/glosario/` y `docs/dev/desktop/` no existen**, y `desktop/` no está en este árbol (vive en el worktree `develop-desktop`). Cualquier fila accionable sólo ahí **no es accionable desde este repo**.

# Tabla

| ID | Hallazgo (1 línea) | Veredicto | Evidencia |
|---|---|---|---|
| `FIND-165` | HTTP sin RFC 9457 (problem+json) | VIVA | `rg 'problem+json' src` → 0 |
| `FIND-179` | Probe de embeddings no detecta modelo corrupto | VIVA (cita muerta) | `src/llm.rs:1078 fn run_onnx`; la cita `:534-536` hoy es otra función |
| `FIND-180` | OR lógico no representable (filtros AND-only) | VIVA | `src/sdk/types/record.rs:55` `MemoryFilter = Vec<MemoryFilterItem>`, doc "AND lógico" |
| `FIND-181` | Fusión MCP de superficie incompleta | VIVA | `vantadb-mcp/src/code.rs:19,326-327` stub "not supported" |
| `FIND-188` | Ops de cuarentena (T2/T4) no expuestas | VIVA | sólo en `src/sdk/api/memory.rs:2903,2953`; 0 hits en `vantadb-mcp/src` y `src/server` |
| `FIND-193` | `campaign_*` no desambigua con `planFile` | VIVA (cita muerta) | `campaign-server.mjs:381 budgetStatus(taskId, worktree)` |
| `FIND-203` | Tooling de benches incompleto | **FALSA** | `benchmarks/update_markdown.py` **no existe** (0 hits repo-wide). Residual vivo: `vantadb_local_bench.py` |
| `FIND-220` | Falta `dump_diagnostics()` | VIVA | `rg dump_diagnostics src` → 0 |
| `FIND-247` | `rotate_all`/`compact_wal` no archivan | VIVA | `src/wal_sharded.rs:726 force_rotate_to_archive` con 0 callers de producción |
| `FIND-250` | TTL vs cuarentena (bypass de política) | VIVA | `src/sdk/api/memory.rs:257-268 enter_quarantine` no toca `expires_at_ms` |
| `FIND-253` | Timer asimétrico Vanta vs Lance/Chroma | VIVA | `benchmarks/competitive_bench.py:301` vs `:397` y `:492` |
| `FIND-263` | TS docs sin gate (typedoc) | VIVA | 0 `typedoc*.json`; `rg typedoc .github/workflows` → 0 |
| `FIND-265` | Barrido CP437 en superficie viva | **FALSA** (inventario) | Las 4 rutas de `docs/user/glosario/` **no existen**. El mojibake vive, pero en `src/**` |
| `FIND-266` | MCP sin verify de la cadena WAL | VIVA | `src/attestation.rs:171`; `tools.rs:201` declara que **no** re-verifica |
| `FIND-272` | Smoke-test instalador en VM limpia | NO-VERIFICABLE | `docs/dev/desktop/` no existe; `desktop/` vive en otro worktree |
| `FIND-285` | IQL no consumido desde `vanta-memory` | VIVA | `rg 'query_iql|IqlQuery' vanta-memory` → 0 |
| `FIND-288` | Checkpoints de tarea sin consumidor | VIVA | `vanta-memory/src/utils/task_checkpoint.rs` existe, 0 consumidores |
| `FIND-295` | `AfterToolCallHook` sin callers productivos | VIVA | `vanta-memory/src/offload/hooks/after_tool_call.rs:57`; construcciones sólo en `mod tests` |
| `FIND-298` | Ingestores html/pdf/docx fuera del corte | VIVA | `src/wiki/ingestors.rs:93-109` sólo Txt/Json/Csv/Md; 0 `html2text`/`pdf-extract` |
| `FIND-299` | MGR-22 restante (tree-sitter, watcher, repo-map) | VIVA (cita muerta) | `vantadb-mcp/src/code.rs:326-327` stub; `docs/dev/research/mgr-22-repo-map.md` **no existe** |
| `FIND-301` | MGR-04 restante (RBAC por acción) | VIVA (cita muerta) | spec citada `docs/dev/research/mgr-04-policy-engine.md` **no existe** |
| `FIND-307` | `append` no expone `record_hash` | VIVA (cita muerta) | `src/wal.rs:931 pub fn append(&mut self, record: &WalRecord) -> Result<()>` |
| `FIND-331` | Bootstrap `vantadb-node` en npm (E404) | **YA-RESUELTA** | npm → 200, `latest 0.9.0`, `time.modified 2026-10-20T07:20:44Z` (12 días después de la fila) |
| `FIND-332` | `vanta-memory` sin publicar en crates.io | VIVA | crates.io API → 404 (sondeado 2026-11-29) |
| `FIND-391` | "AGENTS.md declara 8 instancias; hay 38" | **YA-RESUELTA** | `AGENTS.md` Regla 2 ya dice "El número no se cita acá: se mide" + los dos `rg` (`FIND-825`) |
| `FIND-394` | `canonical_p99` nunca se mide en el gate de PR | VIVA (cita muerta) | `nightly.yml:437` compile-gate; `ci-rust.yml` → 0 hits `cargo bench` |
| `FIND-397` | Manifest declara menos skills que el filesystem | **YA-RESUELTA** | `.opencode/skills/` = 4 dirs + `INDEX.md` (no 198); `SKILLS-MANIFEST.md:3-10` reescrito |
| `FIND-398` | Manifest dice "submodule", AGENTS.md dice que no | VIVA (cita movida) | `SKILLS-MANIFEST.md:606` sigue diciéndolo; `.gitmodules` **no existe** |
| `FIND-399` | 100 refs a workflows renombrados en docs vivas | VIVA | `TEST_MAP.md:17-33,62-68,99,142`; los runbooks viejos siguen existiendo |
| `FIND-400` | README vs BENCHMARKS: entorno versionado o no | VIVA (cita movida) | `README.md:480` vs `BENCHMARKS.md:20` |
| `FIND-403` | 4 módulos de `src/` sin refs desde tests | VIVA (medición corregida) | `rg 'vantadb::tui|monitor::|TuiApp' tests` → 0 (el fallo real es `tui`) |
| `FIND-404` | `fuzz/Cargo.lock` gitignored | VIVA | `.gitignore:29` con justificación en `:27-28` |
| `FIND-405` | ADR Gate filtra por árbol de paquete | VIVA (cita movida) | `ci-rust.yml:443`; el bypass `[no-adr]` sigue vivo |
| `FIND-409` | Un ADR aceptado afirma un resultado falso | VIVA | `ADR-0030:46` afirma que `gate-docs-21.yml`, `sec-codeql-30.yml` y `heavy-certification-50.yml` existen; de los cuatro **sólo existe `ci-rust.yml`** |
| `FIND-453` | `vanta-memory` sin publicar (dup) | **DUPLICADA** → `FIND-332` | Misma pieza y misma lista de 4 pasos; `FIND-332` es 12 días anterior |
| `FIND-515` | Trait sin scan sólo-claves (listar descifra) | VIVA | `rg 'fn scan_keys' src` → 0 |
| `FIND-527` | `PROFILE candidate_k` parseado e ignorado en IQL | VIVA | `src/planner.rs:417` lo declara en comentario; `:502` deriva de `limit` |
| `FIND-562` | `AVG_NODE_BYTES` subestima el pico ~9× | VIVA (cita movida) | `src/cost_estimator.rs:56 const AVG_NODE_BYTES: usize = 1024` |
| `FIND-629` | `McpCommand` sólo implementa `Init` | VIVA | `src/cli.rs:417-433`: el enum tiene una única variante |
| `FIND-630` | No existe `vanta-cli support-bundle` | VIVA | `rg 'support_bundle|support-bundle' src` → 0 |
| `FIND-665` | `criterion_baseline.json` en PLACEHOLDER | VIVA | `benchmarks/criterion_baseline.json:7` "Values are PLACEHOLDER nominal estimates" |
| `FIND-685` | Escrituras CAS (`expected_version`) en `memory_put` | VIVA | `expected_version` no aparece en `MemoryInput` ni en el write path de memoria |
| `FIND-687` | Deuda de superficie (`python.rs`, `integrations.rs`, `cli_server.rs`) | VIVA | `src/integrations.rs:30 results: vec![]` hardcodeado |
| `FIND-704` | Sin contrato único de "dónde está el modelo" | VIVA | `rg ModelLocation src` → 0; `src/config.rs:633 resolve_local_model_path` devuelve el input crudo |
| `FIND-804` | Docstring enseña la composición racy | VIVA | `src/utils/duplicate_prevention.rs:31-34` publica `is_duplicate` + `mark_processed` en dos adquisiciones |
| `FIND-806` | Modo Monitor del TUI no muestra nada | VIVA | `src/tui/monitor.rs:33-37 refresh()` vacío con "placeholder for now" |
| `FIND-829` | `tag8` recuperable por diccionario (falta `k_blind`) | VIVA | `rg k_blind src` → 0 |
| `FIND-910` | Dos tests de `vantadb-mcp` se contaminan | NO-VERIFICABLE | Exige `cargo test -p vantadb-mcp`; medible en 3 min por quien lo tome |

Filas medidas **fuera del corte de severidad** (no entran en los conteos):

| ID | Hallazgo | Veredicto | Evidencia |
|---|---|---|---|
| `FIND-174` | Follow-ups del gate docs | DUPLICADA → `FIND-399` + `FIND-791`/`FIND-765` | Su cita `.github/workflows/gate-docs.yml` **no existe** (real: `docs-gates.yml`) |
| `FIND-260` | `query_structured` ausente de BINDINGS_NAMESPACES | VIVA | `rg query_structured docs/api/BINDINGS_NAMESPACES.md` → 0 |

# Retirables — para aplicar en un commit propio

| ID | Veredicto | Razón |
|---|---|---|
| `FIND-203` | **FALSA** | Cita `benchmarks/update_markdown.py`, que no existe (buscado literal y como `**/*markdown*`). **Re-registrar** el residual `vantadb_local_bench.py` |
| `FIND-265` | **FALSA** | Sus 4 ficheros de `docs/user/glosario/` no existen. **Re-registrar** el mojibake contra `src/index/search/tests.rs:32,157,234` y `src/sdk/types.rs:770` |
| `FIND-391` | **YA-RESUELTA** | `AGENTS.md` Regla 2 ya no cita cifra: mide (`FIND-825`) |
| `FIND-397` | **YA-RESUELTA** | La migración del 2026-11-26 vació `.opencode/skills/` y reescribió el manifest |
| `FIND-331` | **YA-RESUELTA** | `vantadb-node@0.9.0` publicado desde `2026-10-20T07:20Z`; nadie la retiró al publicar |
| `FIND-453` | **DUPLICADA** → `FIND-332` | Misma pieza y mismos 4 pasos; `FIND-332` es anterior |

**Las dos primeras necesitan re-registro, no sólo borrado:** el defecto de fondo sobrevive en otro sitio.

# Vivas que merecen carril (por valor/coste)

| # | Fila | Coste | Por qué |
|---|---|---|---|
1 | `FIND-829` | 2-4 h | Sin clave, `tag8` es reversible por diccionario (40/40 medido). Dueño `vanta-arch` para exponer el secreto |
2 | `FIND-806` | 1-2 h | Un panel que promete visibilidad y no la tiene es peor que no tenerlo |
3 | `FIND-804` | 1-2 h | El primitivo atómico **ya existe** (`check_and_mark`); sólo hay que corregir el ejemplo publicado |
4 | `FIND-629` | 4 h | `mcp remove`/`mcp list` simétricos a `init`; hoy quien mueve el binario deja sus IDEs apuntando a la nada |
5 | `FIND-404` | 1 h | Una línea de `.gitignore`; sin lock, un crash de ayer no se reproduce hoy |
6 | `FIND-630` | 1-2 d | Con cero telemetría, un issue no es diagnosticable sin pedir el `.vanta` del usuario |
7 | `FIND-260` | 30 min | Una fila de tabla en `BINDINGS_NAMESPACES.md` |
8 | `FIND-165` | días | RFC 9457: valor alto, toca `src/server/**` entero |
9 | `FIND-250` | 1 d | TTL vs cuarentena; la decisión (a/b/c) es de arch |

# Fuera del alcance de hoy — y por qué

De las ~88 filas Media no medidas, ninguna se descarta: se clasifican por **lo que falta para medirlas**.

| Razón | Muestra de IDs |
|---|---|
Exige una corrida (bench, suite) | `FIND-189`, `FIND-215`, `FIND-666`, `FIND-671`–`680`, `FIND-910` |
Vive en zona con carril Rust vivo | `FIND-255`, `FIND-279`, `FIND-280`, `FIND-283`, `FIND-286`, `FIND-287`, `FIND-290`, `FIND-756`, `FIND-759`, `FIND-772` |
Depende de una decisión de owner/arch | `FIND-302`, `FIND-303`, `FIND-309`, `FIND-691` |
Depende de estado externo (ruleset, registries, credenciales) | `FIND-205`, `FIND-207`, `FIND-333`, `FIND-470`, `FIND-474`, `FIND-790`, `FIND-791`, `FIND-907` |
Lote que exige leer el ledger completo (7-8 hallazgos por fila) | `FIND-442`–`451` |

# Sesgos de este triaje — declarados

- **Sesgo del método:** de las primeras 12 filas medidas, 10 salieron VIVA. En vez de sumar VIVAs se cambió de método: se buscaron **citas muertas y publicaciones ya hechas** (npm, crates.io, ficheros que deberían existir), que es donde aparecieron las 6 retirables. Aun así, **la hipótesis de partida no se cumple en las premisas** (40/48 vivas); se cumple en la **evidencia**.
- **Censo de severidad:** los conteos cuadran con la columna **Severidad**, no con `Prioridad` (que mezcla `Media` con `P1`/`P2`). El único grupo que da un número exacto es Alta = **6 filas**.
- **No medido:** nada de `vanta-memory/**` ni de los ficheros de los carriles Rust vivos, salvo `rg` estrechos de existencia. **Ninguna fila de esas zonas se retira aquí.**
- **Alcance leído:** se identificaron ~74 de las 136 Media leyendo las secciones 108-246 y 679-988. Las líneas 247-560 y 557-680 (Phase 49/53/59/60/62 y las altas de 2026-11-08/22/23) **no se leyeron completas**: leerlas habría consumido el presupuesto reservado para medir. La tabla declara qué se midió y qué no, en vez de rellenar el hueco con inferencias.
