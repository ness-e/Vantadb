---
status: completed
title: "FIND-181: fusión MCP de superficie incompleta vs recomendación del informe"
kind: task
description: "Re-medir la superficie MCP real y decidir (Gate D) las 3 fusiones restantes con una recomendación por fusión (coste/beneficio, schema, alias); sin implementar sin OK del owner."
---

# FIND-181: fusión MCP de superficie incompleta vs recomendación del informe

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md` (Task 12)
- **Fuente:** Backlog fila `FIND-181` · informe `docs/dev/strategy/VantaDB-Informe-Analisis-Completo.md:211,436` (§3.6 "87 → ~65 reales… default a un perfil agent ~45") · deuda declarada de WIRE-02 (`docs/dev/tasks/closed/WIRE-02.md:47,67,126-127`: "delta a ~65 requiere tools nuevos fusionados (breaking) → Stop condition: diferir")
- **Esfuerzo:** 🟡 1d · **Prioridad:** 🟡 Media · **Tipo:** Docs / Mixto (análisis + `docs/api/MCP.md`; código solo si Gate D acepta → tarea nueva)
- **Turns estimados:** 10-15
- **Medición:** `rg -n 'full_tools.len\(\)' -A2 vantadb-mcp/tests/mcp_tests.rs` → `88` (`:5752-5753`) · `rg -c '"name":' vantadb-mcp/src/handlers/tools.rs` → `84` (métrica ruidosa: cuenta también fixtures de test y claves anidadas; el conteo real es **58 core únicos** de producción en `tools.rs` + **45 extendidas** = **103 definidas**)
- **Creado:** 2026-12-17T04:06 · **last-synced:** 2026-12-17T04:06
- **Estado (task status):** ✅ COMPLETED
  - Decisión Gate D documentada: no se implementa ninguna fusión en esta corrida; si el owner acepta alguna, nace como tarea nueva con alias dispatch-only.
- **Incógnitas (uphill):** 0 abiertas · **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `handle_tools_list` ← `vantadb-mcp/src/server.rs` (`tools/list`) y ~44 llamadas en tests del crate (codegraph: `mcp_tests`, `context_tests`, `dream_tests`, `scene_tests`, `scene_write_edit_tests` +13) · `tool_is_known`/`config_allows_call` ← `handle_tools_call` · `scripts/validate-docs-coverage.ps1` §6 lee el bloque `handle_tools_list` y lo cruza contra este `MCP.md` |
| Callees | `profile_allowed_tools`, `absorbed_canonical`, `code_tool_definitions`, `{skills,wiki,context,dreams,scenes,threads}::*_tool_definitions`, `parse_search_request`, `parse_search_method`, `Embedded::search_page`/`search_page_with_method`, `Embedded::bulk_import_file`/`bulk_import_stream` |
| Implicaciones | Esta tarea **no cambia código**: solo corrige conteos stale de `MCP.md` y documenta la decisión. Si una fusión se aceptara, cambia el contrato público de `tools` MCP (conteos pinneados en `mcp_tests.rs`, `MCP.md`, `config.rs` doc y catálogo `total_tools`), la dispatchabilidad de nombres y las annotations por tool — por eso Gate D. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/api/MCP.md` (1121 líneas) · `vantadb-mcp/src/config.rs` (340) · `.opencode/rules/server-mcp.md` (28) · `docs/dev/tasks/closed/WIRE-02.md` (127)
- **Regiones completas leídas (no archivo entero, por tamaño):** `vantadb-mcp/src/handlers/tools.rs` — header 1-180, definiciones `memory_search`/`search_with_method`/`bulk_import_*` (440-679, 1080-1309), registro de perfiles 1340-1719, dispatch 2551-2554 / 2721-2743 / 3688-3768, helpers 4754-5110 · `vantadb-mcp/src/code.rs` 1-110 y 254-373 · `vantadb-mcp/src/handlers/resources.rs` 20-144 · `vantadb-mcp/tests/mcp_tests.rs` 5738-5821 · `scripts/validate-docs-coverage.ps1` 160-186 · informe 200-225 y 425-450
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `lib.rs:33` re-exporta `McpProfile`; `server.rs` usa `listed_tool_count` para `initialize`; los tests importan `handle_tools_list`, `McpConfig`, `McpProfile`; `resources.rs` sirve `vanta://tools/catalog` con `total_tools` derivado de sus familias.
- **Archivos que referencian a los editados (referencias entrantes):** `docs/api/MCP.md` ← `.opencode/rules/server-mcp.md:12-13` (must mantener tools documentadas = implementación real) · `vantadb-mcp/src/config.rs:10-14` documenta los perfiles · `scripts/validate-docs-coverage.ps1` §6 · `skills/vantadb-mcp/**` (API reference).
- **Veredicto impacto:** **bajo** — el diff es `docs/api/MCP.md` (2 números stale) + este task file. Ningún símbolo, schema ni conteo pinneado del código se mueve; los gates de docs se re-ejecutan.

## Contrato

"La recomendación por fusión (coste/beneficio, schema, alias) está escrita con números re-medidos, `docs/api/MCP.md` no tiene conteos stale en la zona tocada, y los gates de docs de la zona están verdes: la sección `vantadb-mcp (tools)` de `validate-docs-coverage` 58/58 ok y `check-docs` exit 0 (el exit 1 global de `validate-docs-coverage`/`check-links` es solo por gaps y 1 link roto pre-existentes fuera de zona, documentados); ninguna fusión de schema se implementa sin Gate D."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿Implementar las 3 fusiones ahora? | A) no: documentar recomendación y cerrar como decisión (Gate D) / B) implementar ya | A | ✅ decidido-por-evidencia: cambia contrato público de tools MCP y el task dice explícitamente "NO las implementes sin aprobación del owner" |
| 2 | `search_with_method` → `memory_search {method}` | A) aceptar: schema ya superconjunto, alias dispatch-only / B) rechazar | A **condicionado a Gate D** | ✅ evidencia: `tools.rs:463-507` vs `:534-579` (mismas 13 props + `method`) |
| 3 | `bulk_import_file` ↔ `bulk_import_stream` | A) fusionar en `bulk_import {path|content}` / B) rechazar | B | ✅ evidencia: `openWorldHint` true vs false (`tools.rs:1116-1151`) |
| 4 | `code_*` → una primitiva con modos | A) fusionar 4 listadas + 9 absorbidas en `code {mode}` / B) rechazar | B | ✅ evidencia: `code_search/explore` read-only vs `code_index/watch` writers openWorld (`code.rs:57-95`, `code_index.rs`) |
| 5 | Conteos stale de `MCP.md` | A) corregir `:388` ("9 absorbed aliases") y `:397` ("84 tools") / B) dejarlos | A | ✅ evidencia: mediciones abajo |

## Recomendación de fusión (Gate D)

> **Números re-medidos (2026-12-17):** `full` **88** listadas (pin `mcp_tests.rs:5752-5753`), **103 definidas** = **58** core (`handle_tools_list`) + **45** extendidas (**36 listadas** + **9** `code_*` absorbidas), **94 listables** entre perfiles, **105** alcanzables por `tool_is_known`/`vanta_dispatch`, catálogo `vanta://tools/catalog` `total_tools` **97** (derivado de sus familias, `resources.rs:97-111`). Perfiles: `brain` **16** (default), `agent` **41**, `full` **88**, `dev` **40**, `memory` **24** (`MCP.md:332-336`; pins `mcp_tests.rs:5766,5785,5801,5817`).
>
> **La premisa del informe está superada:** el problema que motivaba "87 → ~65" era el coste de schema por sesión con `full` como default (`MCP.md` y WIRE-02 lo citan: ~22-25K tokens). Hoy el default es `brain` = **16** tools y `agent` = **41** (≈ el objetivo ~45); `full` es opt-in. Con las 3 candidatas restantes el techo es `full` 88 → **83** (−5,7 %: F1 −1, F2 −1, F3 −3), cero en el default. La vía para llegar a ~65 sería multiplexar familias enteras (`skill_*` 9→1, `wiki_*` 6→1, `thread_*` 6→1, `dream_*` 5→1, `scene_*` 5→1, `code_*` 4→1 ⇒ `full` ≈ 59), exactamente el "breaking" que WIRE-02 difirió (`WIRE-02.md:47`).

**F1 · `search_with_method` → `memory_search {method}`**
- **Schema:** `search_with_method` es hoy un superconjunto exacto de `memory_search` (mismas 13 propiedades + `method`; `tools.rs:473-494` vs `:544-566`). La fusión es **aditiva**: agregar `method` (enum `hnsw|ivf|flat|diskann|scann`, ya validado por `parse_search_method`, `tools.rs:5070-5086`) a `memory_search` y eliminar la definición duplicada.
- **Handler:** `dispatch_search_memory` (`tools.rs:4754-4777`) parsea `method` y elige `search_page_with_method` vs `search_page` (hoy dos arms: `:2723-2743` y `:2551-2554`). Sin lógica nueva: reusa el parser y la envelope compartida (`search_page_envelope`, `:4783`).
- **Alias:** `absorbed_canonical("search_with_method") → Some("memory_search")` (precedente exacto API-04/WIRE-02, `tools.rs:1614-1637`). Los clientes que llaman por nombre siguen funcionando en los 5 perfiles (`memory_search` está listado en todos) y `tool_is_known`/el universo (105) no cambia.
- **Coste:** BAJO (~10 líneas de código + 4 pins de test: full 88→87, agent 41→40, dev 40→39, memory 24→23; brain sin cambio) + `MCP.md` + `config.rs` doc + catálogo 97→96 (si se elimina de sus familias).
- **Beneficio:** BAJO-MEDIO: −1 tool en 4 de 5 perfiles; una primitiva menos que mantener (hoy dos descripciones y dos arms que ya comparten parsing y envelope). En `dev` baja a 39, justo bajo el cap ~40 de Cursor.
- **Riesgo:** clientes que construyen su UI desde `tools/list` pierden el schema de `search_with_method` (el call por nombre sigue); en `brain` estricto el alias pasa a ser despachable (hoy no) — cambio de comportamiento a documentar.
- **Veredicto:** ✅ **ACEPTAR si el owner quiere el último −1 barato** (única con coste bajo y sin degradar annotations). Requiere Gate D.

**F2 · `bulk_import_file` ↔ `bulk_import_stream`**
- **Schema:** `file` = `{path}` (host, sin cap MCP) con `openWorldHint: true`; `stream` = `{content}` (inline, cap 10 MB, framing NDJSON/`.vdbdump`) con `openWorldHint: false` (`tools.rs:1117-1151`, `MAX_TRANSFER_BYTES:17`). Una fusión `bulk_import {source, path?, content?}` obliga a `oneOf`/`if-then` y a validación condicional.
- **Alias:** 2 absorbidas (`bulk_import_file`, `bulk_import_stream` → `bulk_import`); universo 105 invariante (`full` −2, absorbidas +2).
- **Coste:** MEDIO (schema unión + validación condicional + pins + docs).
- **Beneficio:** BAJO: −1 tool, solo en `full` (el resto de perfiles no las lista; cero en el default).
- **Riesgo:** las annotations son por tool, no por modo: el fusionado debe declarar `openWorldHint: true` (honesto para `path`, sobre-broad para `content`) o mentir; clientes que bloquean openWorld en sandbox perderían el import inline seguro. La distinción file/inline es información de trust boundary real.
- **Veredicto:** ❌ **RECHAZAR** (el ahorro es 1 tool en un perfil opt-in; el coste es degradar la señal de seguridad).

**F3 · `code_*` → una primitiva con modos**
- **Situación:** 4 listadas (`code_search`, `code_explore`, `code_index`, `code_watch`) solo en `full`; 9 absorbidas dispatch-only.
- **Schema:** `code {mode}` con unión de 4 schemas y required condicional. `code_search`/`code_explore` son read-only; `code_index`/`code_watch` son writers que tocan el filesystem (`openWorldHint: true`). El fusionado tendría que declarar `readOnlyHint: false` + `openWorldHint: true` para todo → un agente que decide por hints no distingue una búsqueda de una escritura.
- **Alias:** 4 absorbidas extra; universo invariante (`full` −3, absorbidas +3).
- **Coste:** ALTO (schema unión, dispatch por modo, annotations degradadas, 4 aliases, tests de perfiles, docs).
- **Beneficio:** BAJO: −3, solo en `full`; cero en el default `brain`.
- **Veredicto:** ❌ **RECHAZAR**.

**Recomendación global:** cerrar la fila como **decisión documentada**: el objetivo ~65 del informe está superado por los perfiles; aceptar como máximo F1 (P3, Gate D) y rechazar F2/F3. Si el owner acepta F1, es **tarea nueva** con alias dispatch-only.

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `tools/list` = `full` 88 · `brain` 16 · `agent` 41 · `dev` 40 · `memory` 24; 103 definidas; 94 listables; 105 conocidas por `tool_is_known`; catálogo `total_tools` 97; todo nombre absorbido sigue siendo dispatchable cuando su canónico está listado; `initialize` interpola `listed_tool_count()` (nunca un literal).
- **Comandos de verificación:** `rg -n 'full_tools.len\(\)' -A2 vantadb-mcp/tests/mcp_tests.rs` → 88 · `cargo nextest run -p vantadb-mcp --test mcp_tests -E 'test(test_mcp_tool_profiles)'` → 1/1 PASS · `pwsh scripts/validate-docs-coverage.ps1` → sección MCP 58/58 ok (el exit 1 global es por gaps pre-existentes fuera de zona) · `node scripts/docs/check-docs.mjs` → exit 0 · `node scripts/docs/check-links.mjs` → exit 1 por 1 link roto pre-existente fuera de zona.
- **Deuda pendiente:** `vantadb-mcp/src/config.rs:10-14` tiene conteos stale (agent 39 · full 84 · dev 38 · memory 22) y `:16-17` dice "2 API-04 aliases plus 6 `code_*`" (8) cuando `absorbed_canonical` tiene 12 entradas hoy; ambos fuera de la zona de esta tarea → proponer fila `FIND-*`; la tabla de familias extendidas de `MCP.md` se mantiene a mano (FIND-159).

## Recitation (canónico)

```
=== RECITATION FIND-181 ===
Campaign ID: e92ee982-963e-40e4-9e35-3a7f07b317b4 (plan 2026-12-17-backlog-codigo-workspace-5)
Objetivo activo: FIND-181: fusión MCP de superficie vs recomendación del informe
Estado: completed (decisión Gate D documentada; sin implementación)
Última acción: re-medición de la superficie (88/16/41/40/24 · 103 definidas · 105 conocidas · catálogo 97) + recomendación por fusión en el task file + MCP.md :388/:397 corregidos
Resultado: OK
Próxima acción: ninguno - si el owner acepta F1 (search_with_method→memory_search{method}) nace tarea nueva; el orquestador decide
Contrato: verificacion: rg full_tools.len -> 88; rg -c '"name":' -> 84 (ruidoso); core únicos de producción -> 58; pwsh scripts/validate-docs-coverage.ps1 -> exit 1 SOLO por gaps pre-existentes fuera de zona (sección MCP: 58 items ok); check-docs -> exit 0; check-links -> exit 1 por 1 link roto pre-existente fuera de zona; nextest mcp_tests::test_mcp_tool_profiles -> 1/1 PASS
evidencia:
  - claim: full lista 88 y brain 16 (default), agent 41, dev 40, memory 24 | evidencia: mcp_tests.rs:5752,5766,5785,5801,5817 + MCP.md:332-336 | confianza: alta
  - claim: 103 definidas = 58 core (tools.rs) + 45 extendidas (36 listadas + 9 code_* absorbidas) | evidencia: conteo rg por módulo (10+2+9+6+1+5+6+6=45) + bloque handle_tools_list | confianza: alta
  - claim: search_with_method es superconjunto exacto de memory_search (+ method) | evidencia: tools.rs:473-494 vs 544-566 | confianza: alta
  - claim: bulk_import_file y bulk_import_stream difieren en openWorldHint | evidencia: tools.rs:1117-1151 | confianza: alta
artefactos: docs/dev/tasks/FIND-181.md; docs/api/MCP.md (en HEAD vía commit ajeno b6e4f2a40, documentado)
invariantes: conteos pinneados intactos; sin código tocado; ningún nombre deja de despachar
deuda: config.rs:10-14 conteos stale (fuera de zona) -> FIND; familia extendida del doc a mano (FIND-159)
queda_pendiente: decisión del owner sobre F1 (Gate D); actualización de estado del plan por el orquestador
Próxima tarea si completa: ninguna (wave 4: el orquestador decide)
=== END RECITATION ===
```

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva (no se toca código; el diff es documental). Deuda existente detectada y no pagada en esta zona: conteos stale en `config.rs:10-14` → se propone fila `FIND-*` (fuera de zona, no se edita acá).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato ✅: recomendación por fusión escrita + números re-medidos + `MCP.md` sin conteos stale en la zona + gates de docs en zona verdes (los exit 1 globales son pre-existentes fuera de zona, documentados) |
| **Commit** | ✅ Commit local atómico (docs), conventional commit, sin push |
| **Release** | N/A — sin cambio de código ni de contrato; nada que versionar |

## Herramientas necesarias
- Terminal (rg, git, PowerShell) — sin MCPs de Rust
- `codegraph_codegraph_explore` (blast radius) · `codebase-memory-mcp_check_index_coverage`
- `scripts/validate-docs-coverage.ps1`, `scripts/docs/check-docs.mjs`, `check-links.mjs`

**Skills cargadas (SDP):** SDP v3 BUILD → `campaign-executor`, `progreso`, `documentation-and-adrs` (pinned), `api-and-interface-design` (pinned), `source-driven-development`, `security-and-hardening`, `incremental-implementation`, `test-driven-development`; + `documentation-skill` (mandato AGENTS.md para editar `docs/**`). Cargadas en contexto: documentation-and-adrs, api-and-interface-design, incremental-implementation, test-driven-development, source-driven-development, documentation-skill. `campaign-executor`/`progreso` son mecánica del pipeline ya embebida en `pipeline-full.md`; `security-and-hardening` no aplica (sin cambio de código ni trust boundary).

## Investigation Notes

### Números de la superficie (re-medidos 2026-12-17)
- `full` = 88 (`mcp_tests.rs:5752-5753`) · `brain` = 16 · `agent` = 41 · `dev` = 40 · `memory` = 24 (`:5766, :5785, :5801, :5817`). `brain` es el default (`config.rs:29-30`).
- Definidas: **58** core únicas en el bloque `handle_tools_list` (PowerShell sobre el bloque: `[regex]::Matches(...'"name":\s*"(\w+)"') | Sort-Object -Unique` → 58) + **45** extendidas: `code.rs` 10, `code_index.rs` 2, `skills.rs` 9, `wiki.rs` 6, `context.rs` 1, `dreams.rs` 5, `scenes.rs` 6, `threads.rs` 6 = 45.
- Listables 94 = 88 + 6 brain-exclusivas; conocidas 105 = 94 + 11 absorbidas no listadas en ningún perfil (`absorbed_canonical` tiene 12 entradas, `memory_forget` está listada en `brain`).
- Catálogo `vanta://tools/catalog`: 97 nombres en sus familias (derivado en `resources.rs:97-111`).
- El pin que el plan citaba como `mcp_tests.rs:5618-5623` hoy está en `:5750-5756` (el valor 88 no cambió; la línea sí).

### Por qué la métrica `rg -c '"name":'` es ruidosa
Cuenta claves `"name":` de fixtures de test del mismo archivo y objetos anidados: da 84 mientras las definiciones de producción son 74 (58 con nombre único) y el total definido es 103. Se reporta para H-02 (misma métrica que la fila), no como conteo real.

### Análisis de las 3 candidatas
Ver §Recomendación de fusión. Resumen: F1 coste bajo/beneficio bajo-medio (aceptar solo con Gate D); F2 y F3 rechazadas por degradación de annotations y beneficio limitado al perfil `full` opt-in.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — números y schemas verificados contra el código |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [ ] **SECURITY** — no aplica: el diff es documental (`MCP.md` + task file); no hay input de usuario, auth, dependencias, storage, FFI ni red nuevos. La recomendación F2/F3 usa como argumento la semántica de `openWorldHint`, pero no cambia código.
- [ ] **PERFORMANCE** — no aplica: sin hot path ni serialización; el "beneficio" de las fusiones se mide en schema tokens de `tools/list`, no en runtime, y no hay baseline que comparar sin implementar.

## Steps

### Step 1: Re-medir superficie y conteos
- **Archivos:** `vantadb-mcp/src/handlers/tools.rs`, `vantadb-mcp/tests/mcp_tests.rs`, `vantadb-mcp/src/handlers/resources.rs`
- **Acción:** re-ejecutar la Medición de la fila y reconciliar 88/16/41/40/24, 58+45=103, 94, 105, catálogo 97
- **Verify:** `rg -n 'full_tools.len\(\)' -A2 vantadb-mcp/tests/mcp_tests.rs` → 88
- **Estado:** ✅ COMPLETED

### Step 2: Analizar las 3 fusiones candidatas
- **Archivos:** `tools.rs` (defs+dispatch), `code.rs`, `code_index.rs`
- **Acción:** schema/diff de propiedades, annotations, alias, coste/beneficio por fusión
- **Verify:** lectura de `tools.rs:463-507/534-579/1117-1151/2723-2743/3690-3768/4754-4777`
- **Estado:** ✅ COMPLETED

### Step 3: Corregir conteos stale en `MCP.md`
- **Archivos:** `docs/api/MCP.md`
- **Acción:** `:388` "9 absorbed aliases" → conteo real de absorbidas no listadas (11); `:397` "84 tools" → 88
- **Verify:** `rg -n '\b(84|9 absorbed)\b' docs/api/MCP.md` → 0 en esas frases
- **Resultado:** las 2 correcciones están en HEAD (`MCP.md:388,397`), pero viajaron dentro del commit **b6e4f2a40** (FIND-180): ese carril commiteó `MCP.md` completo mientras esta tarea lo tenía editado sin commitear (árbol compartido, FIND-753). Historia append-only: no se reescribe; se documenta.
- **Estado:** ✅ COMPLETED (en HEAD vía b6e4f2a40)

### Step 4: Gates de docs
- **Archivos:** `docs/api/MCP.md`, `docs/dev/tasks/FIND-181.md`
- **Acción:** correr cobertura tool↔doc y validadores de documentación
- **Verify:** `pwsh scripts/validate-docs-coverage.ps1` · `node scripts/docs/check-docs.mjs` · `node scripts/docs/check-links.mjs`
- **Resultado:** `vantadb-mcp (tools) — 58 items ok en MCP.md`; `check-docs` exit 0; `check-links` exit 1 por **1 link roto pre-existente fuera de zona** (`docs/dev/avance/activo/core-engine.md:2567 → ../../tasks/FIND-917.md`, ya declarado en FIND-400); `validate-docs-coverage` exit 1 por gaps **pre-existentes fuera de zona** (`src/config.rs` 4/92, `src/error.rs` 1/42 en otros docs, skills mirror 2/10). Nada atribuible a este diff.
- **Estado:** ✅ COMPLETED (en zona; rojos ajenos documentados)

### Step 5: Review P2-01 por agente distinto
- **Archivos:** este task file
- **Acción:** `vanta-review` (contexto fresco) revisa premisa/enfoque/evidencia y emite veredicto
- **Verify:** veredicto registrado en §Review
- **Estado:** ✅ COMPLETED

### Step 6: Commit local
- **Archivos:** `docs/dev/tasks/FIND-181.md` (único path pendiente; `MCP.md` ya está en HEAD vía b6e4f2a40)
- **Acción:** commit con `dev-tools/git-commit-isolated.ps1` (índice privado + verificación por contenido); nunca push
- **Verify:** relectura del blob en HEAD con el fragmento escrito
- **Estado:** ✅ COMPLETED (commit local de cierre; el hash no es autoconocible desde el propio contenido)

## Dependencias
- FIND-180 (wave 2, superficie MCP) — ✅ completada en `b6e4f2a40`. Incidente de árbol compartido: ese commit horneó también las 2 correcciones de `MCP.md` de esta tarea (estaban sin commitear). Historia append-only → documentado, no reescrito.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente, contexto fresco). Fallback declarado: el pin del subagente agotó cuota ("Free usage limit reached") y se relanzó una vez con el modelo de la sesión (`opencode-go/subq-savant-1.4-free`) → **review no independiente de modelo**; exige segunda revisión con modelo distinto o humana antes de un cierre definitivo.
- **Premisa (H-07):** ✅ confirmada por el revisor, re-ejecutada contra el código: `rg -n 'full_tools.len\(\)' -A2 vantadb-mcp/tests/mcp_tests.rs` → 88 (`:5752-5753`); pins 16/41/40/24; `rg -c '"name":'` → 84 (ruidosa); 58 core únicos + 45 extendidas; catálogo 97; `absorbed_canonical` 12 entradas.
- **Ronda 1 (2026-12-17):** ❌ cambios requeridos (3 bloqueantes + 2 menores) → **aplicados**:
  1. Aritmética de la recomendación global: `full` 88 → **83** (−5,7 %), no 85 (F1 −1 + F2 −1 + F3 −3).
  2. Contrato y DoD reescritos al gate real: `validate-docs-coverage` exit 1 SOLO por gaps pre-existentes fuera de zona (sección MCP 58/58 ok); `check-links` exit 1 por 1 link roto pre-existente; `check-docs` exit 0.
  3. Atribución del commit: las 2 correcciones de `MCP.md` están en HEAD dentro de `b6e4f2a40` (FIND-180, árbol compartido) — documentado; Step 6 queda ⏳ hasta el commit de cierre.
  4. Menores: referencias `MCP.md:388/:397`; deuda de `config.rs:16-17` agregada.
- **Enfoque:** ✅ correcto cerrar con recomendación sin implementar (contrato público + Gate D sin responder; WIRE-02 ya difirió el ~65). Veredictos F1/F2/F3 verificados contra el código por el revisor.
- **Cómo se probó:** mediciones `rg`/PowerShell sobre código real + `test_mcp_tool_profiles` 1/1 PASS + gates de docs offline (no auto-reporte).
- **Checklist anti-hábitos tóxicos:** el revisor no marcó ninguno en la ronda 1 (los 3 bloqueantes eran estado/aritmética, no invención de salidas); en la re-review se confirma.
- **Veredicto ronda 2:** ✅ **approve** (condicionado por el revisor a corregir 2 líneas residuales — `:221` 88→85 y `:97` `:389/:396` — que quedaron corregidas con los mismos valores ya aprobados en `:55` y `:177`). El revisor declara además que el árbol no tiene cambios de código y que los números de superficie de la ronda 1 siguen vigentes sin re-medición.
- **Nota de independencia:** por el fallback de cuota, esta revisión corrió en el mismo modelo que la implementación; una segunda revisión con modelo distinto o humana queda pendiente para un cierre definitivo.

## Notas
- **Incidente de árbol compartido (documentado):** el carril FIND-180 commiteó `docs/api/MCP.md` completo (`b6e4f2a40`) mientras esta tarea tenía 2 correcciones sin commitear en ese mismo fichero; viajaron en su commit. No se reescribe historia (RULES §13); el commit de esta tarea lleva el task file y cita el hash. Es la clase de incidente que el índice privado del helper detecta pero no previene (`docs/dev/workflow/RULES.md` §11).
- **Gate D:** las fusiones cambian el contrato público de tools MCP. En esta corrida no hay respuesta del owner, así que el contrato se cumple con la rama "no acepta": recomendación escrita con números actuales y fila cerrada como decisión documentada. Si el owner acepta F1, es tarea nueva con alias dispatch-only (precedente API-04/WIRE-02).
- El informe (`:211`, `:436`) recomendaba 87→~65 y default `agent` ~45: la parte de perfil ya se hizo (y mejoró a `brain` 16 default); la de fusión restante vale, como máximo, 88→83 con las 3 candidatas.
- `ponytail:` no se fusiona nada: la superficie por perfil ya resuelve el presupuesto de contexto; fusionar más es optimización especulativa sobre un perfil opt-in.
