---
title: "FIND-187: abstención page-shaped por binding"
kind: task
status: completed
description: "Abstención page-shaped por binding: el core produce MemorySearchPage.abstained/abstention_reason y HTTP/MCP la transportan, pero los 4 bindings devuelven arrays. Evaluada la opción aditiva search_page/searchPage y descartada por YAGNI (sin consumidor): se mantiene la paridad declarada con decisión fechada y trigger de revisión en BINDINGS_NAMESPACES.md."
---

# FIND-187: abstención page-shaped por binding

## Metadata
- **Plan file:** [2026-12-17-backlog-codigo-workspace-5.md](../plans/2026-12-17-backlog-codigo-workspace-5.md) (Task 11, wave 4)
- **Fuente:** `docs/dev/Backlog.md:177` (fila `FIND-187`) / plan file Task 11
- **Esfuerzo:** 🟢 decisión + docs (la opción A se estimó en 1-2d y se descartó: sin consumidor)
- **Prioridad:** 🟢 Baja
- **Tipo:** Docs
- **Turns estimados:** 8
- **Medición:** `rg -c abstention_reason vantadb-python/src vantadb/ts/src vantadb/native/src vantadb/wasm/src` → sin salida, exit 1 (0 hits) · en core/HTTP/MCP sí existe: `src/sdk/search/page.rs:3` · `src/sdk/serialization/vector_types.rs:5` · `src/server/handlers.rs:5` · `vantadb-mcp/src/handlers/tools.rs:9` · `src/sdk/search/mod.rs:1`
- **Creado:** 2026-12-17T03:36
- **last-synced:** 2026-12-17T03:36
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Consumidores de la matriz: `docs/api/WASM_API.md:85` y `docs/api/TS_SDK.md:384` (remiten a `BINDINGS_NAMESPACES.md` §v2 wire parity) · `dev-tools/check-bindings-parity.mjs` (lee el snapshot; no se toca) |
| Callees | ninguno (docs-only; no se ejecuta código) |
| Implicaciones | Cero cambio de código/wire/snapshot. La fila de matriz `:163` sigue ❌ (verdad actual). `tests/api/public-api.txt` no cambia (bindings fuera del snapshot Rust). `search` sigue devolviendo array en los 4 bindings: compat intacta. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `docs/api/BINDINGS_NAMESPACES.md` (209L) · `docs/api/BINDINGS_PARITY.md` (60L) · `docs/dev/tasks/closed/SCH-07.md` (Metadata/Spec/Deuda, :36-91) · `docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md` (Task 11)
- **Archivos leídos (secciones):** `src/sdk/search/page.rs:420-530` · `src/sdk/serialization/vector_types.rs:200-269` · `src/sdk/search/mod.rs:100-179` · `vantadb-python/src/lib.rs:1600-1729` · `vantadb/native/src/lib.rs:680-769` · `vantadb/wasm/src/lib.rs:1360-1519` · `vantadb/ts/src/vantadb.ts:810-889` · `docs/api/WASM_API.md:75-95` · `docs/api/TS_SDK.md:375-392`
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** la nota de abstención cita `MemorySearchPage` (core, `src/sdk/serialization/vector_types.rs:217`) y ADR-0046 §D2; la tabla v2 cita `tests/parity/scenario.json` y `dev-tools/parity-compare.mjs`.
- **Archivos que referencian a los editados (referencias entrantes):** `docs/api/WASM_API.md:85` · `docs/api/TS_SDK.md:384` · `docs/api/BINDINGS_PARITY.md:14-16` · `docs/dev/tasks/closed/SCH-07.md:36,60,82` · `docs/dev/Backlog.md:177`.
- **Veredicto impacto:** bajo — docs-only en un fichero; sin cambio de contrato de código.

## Contrato

"la página con abstención queda expuesta por binding (o la paridad declarada se mantiene documentada con decisión)" → **opción B**: la paridad declarada se mantiene con decisión explícita (YAGNI) registrada en este task file y en `docs/api/BINDINGS_NAMESPACES.md` §v2 wire parity, con los gates de docs en verde.

## Spec (decisión A/B con evidencia)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Abstención en bindings | (A) método page-shaped aditivo por binding (`search_page`/`searchPage` → `{hits, abstained, abstention_reason}`, reusando `Embedded::search_page`) / (B) mantener paridad declarada + decisión YAGNI documentada | (A) solo con consumidor; (B) sin consumidor | ✅ (B) decidido-por-evidencia |
| 2 | Evidencia de consumidor | buscar referencias a abstención/page en tests/examples/docs de los 4 bindings + la fila del Backlog | ninguno | ✅ 0 referencias: `rg -i 'absten\|confidence_threshold\|CONFIDENCE_THRESHOLD' vantadb-python/tests vantadb/ts/src vantadb/native vantadb/wasm/tests vantadb-python/vantadb_py` → exit 1; la fila dice «evaluar si un consumidor lo pide» |
| 3 | Coste de A | 4 superficies (método + tipos + `.pyi`/`.d.ts` + tests) + snapshot de paridad `docs/api/bindings-parity.json` + docs por binding | — | ✅ A completo no cabe en la zona declarada (`docs/api/bindings-parity.json` y `vantadb/native/index.d.ts` quedan fuera de `vantadb/*/src` + `BINDINGS_NAMESPACES.md`); un A parcial deja el gate de paridad rojo |
| 4 | Gate D | A agrega métodos públicos de binding → Gate D (pregunta al owner); B no agrega símbolos | B | ✅ B no dispara Gate D |
| 5 | Trigger de revisión | cuándo se implementaría A | consumidor que lo pida | ✅ declarado en `BINDINGS_NAMESPACES.md` |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** `search` (array) no cambia su firma ni su salida en ningún binding; la fila `:163` de la matriz sigue siendo ❌ mientras no exista API page-shaped; el snapshot `docs/api/bindings-parity.json` no se regenera (no hay métodos nuevos); los gates de paridad siguen verdes.
- **Comandos de verificación:** `rg -c abstention_reason vantadb-python/src vantadb/ts/src vantadb/native/src vantadb/wasm/src` → 0 (exit 1) · `node scripts/docs/check-links.mjs` · `node scripts/docs/check-docs.mjs` · `node scripts/docs/gen-index.mjs --check`
- **Deuda pendiente:** ninguna nueva. Gap declarado (no deuda): la señal no viaja por los 4 bindings array-shaped; se implementa si un consumidor lo pide.

## Deuda técnica (Regla 6 — MUST)

**Saldo neto: 0.** Sin código, sin dependencias, sin `unsafe`. No se introduce deuda: se documenta un gap ya declarado (SCH-07) con trigger de revisión.

## Definition of Done (3 niveles)

| Nivel | Gate |
|-------|------|
| **Task** | Decisión registrada en el task file y en `BINDINGS_NAMESPACES.md`; gates de docs **sin fallos atribuibles** a FIND-187 (los 3 rojos son pre-existentes o de otros carriles — ver §Review); sin cambios de código. |
| **Commit** | Local vía `git-commit-isolated.ps1`, 2 paths (task file + `BINDINGS_NAMESPACES.md`), convencional `docs:`. |
| **Release** | N/A (docs; sin cambio de superficie). |

## Herramientas necesarias

- Terminal (rg, node docs gates). CodeGraph/CBM no aplican a docs.
- **Skills cargadas (SDP):** `api-and-interface-design` (pin API docs) · `documentation-and-adrs` (pin API docs) · `source-driven-development` (base) · `test-driven-development` (BUILD; no aplica sin código) · `incremental-implementation` (BUILD) · `security-and-hardening` (pin trust boundary; no aplica: sin código).

## Investigation Notes

- SCH-07 decisión #3 eligió (b) paridad parcial declarada (`closed/SCH-07.md:60`); esta tarea es el follow-up "si un consumidor lo pide".
- Los 4 bindings ya son page-shaped para `list` (`next_cursor` en Python `VantaPyListResult`, WASM/TS `{records, next_cursor}`), pero `search` devuelve array en todos. La señal de abstención es de search; no hay consumidor.
- `VANTADB_CONFIDENCE_THRESHOLD` es config de proceso (`src/config.rs:2208`): un usuario de binding que la setee ve `[]` sin señal. Se declara como trigger de revisión (si alguien lo reporta).
- Los transportes page-shaped ya la llevan: HTTP `SearchPageV2` (`src/server/handlers.rs:663-719`) y MCP `structuredContent` (`vantadb-mcp/src/handlers/tools.rs:4774-4796`).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — no aplica: docs-only, sin trust boundary, sin dependencias nuevas.
- [x] **PERFORMANCE** — no aplica: sin hot path ni serialización.

## Steps

### Step 1: Re-medir la premisa
- **Archivos:** (lectura) los 4 `src` de bindings + core.
- **Acción:** re-ejecutar la medición de la fila.
- **Verify:** `rg -c abstention_reason vantadb-python/src vantadb/ts/src vantadb/native/src vantadb/wasm/src` → exit 1 (0 hits) y presencia en core/HTTP/MCP.
- **Estado:** ✅ COMPLETED
- **Evidencia:** bindings 0 (exit 1) · core `page.rs:3`, `vector_types.rs:5`, `handlers.rs:5`, `tools.rs:9`, `search/mod.rs:1`.

### Step 2: Decidir A vs B con evidencia
- **Archivos:** (lectura) `closed/SCH-07.md`, `BINDINGS_NAMESPACES.md`, `BINDINGS_PARITY.md`, `check-bindings-parity.mjs`.
- **Acción:** buscar consumidor y costear A.
- **Verify:** 0 referencias de consumidor; A toca 4 superficies + snapshot fuera de zona.
- **Estado:** ✅ COMPLETED
- **Evidencia:** `rg` sin matches; el gate de paridad se alimenta de `docs/api/bindings-parity.json` (fuera de la zona) y `vantadb/native/index.d.ts` (fuera de `src`).

### Step 3: Documentar la decisión en BINDINGS_NAMESPACES.md
- **Archivos:** `docs/api/BINDINGS_NAMESPACES.md` (§v2 wire parity, nota de abstención :171-177).
- **Acción:** añadir la decisión fechada (YAGNI) con evidencia y trigger de revisión; matriz `:163` intacta.
- **Verify:** `node scripts/docs/check-links.mjs` · `check-docs.mjs` · `gen-index.mjs --check`.
- **Estado:** ✅ COMPLETED
- **Evidencia:** `docs/api/BINDINGS_NAMESPACES.md` §v2 wire parity: diff de :173-183 (solo la nota; matriz :163 intacta); gates triados en §Review.

### Step 4: Gates + commit local
- **Archivos:** los 2 paths del commit.
- **Acción:** correr gates de docs y commit aislado con verificación por contenido.
- **Verify:** `git-commit-isolated.ps1 -Message "docs: FIND-187 ..." -Paths ... -ExpectPresent ...`.
- **Estado:** ✅ COMPLETED
- **Evidencia:** commit local de cierre (helper aislado) sobre los 2 paths; hash en la recitation entregada al orquestador.

## Dependencias

- Plan: FIND-180 (wave 2) precede a esta wave. No bloquea: la opción B no toca código de bindings.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** `vanta-review` (subagente, sesión `ses_d7d0d2dc3ffeK5xf0FjivsUt6s`; contexto fresco, distinto del implementador). Verdict emitido por el revisor; transcrito acá por el implementador (el revisor es read-only y no edita).
- **Modelo:** el primer intento falló con "Free usage limit reached"; reintento único con `opencode-go/subq-savant-1.4-free` (modelo de la sesión). Mismo modelo que el implementador → **review no independiente por modelo** (el contexto sí es distinto). Una segunda revisión con modelo distinto o humana queda a cargo del orquestador si la exige.
- **Premisa (H-07):** CONFIRMADA, re-ejecutada por el revisor (no heredada): `rg -c abstention_reason` en los 4 bindings → sin salida, exit 1; en core/HTTP/MCP → `tools.rs:9`, `vector_types.rs:5`, `page.rs:3`, `handlers.rs:5`, `search/mod.rs:1`; `rg -i 'absten|confidence_threshold|CONFIDENCE_THRESHOLD'` sobre los 4 árboles completos de binding → exit 1 (cero ficheros).
- **Enfoque:** B es correcta: cero consumidor en todo el árbol de bindings, un A parcial dejaría rojo el gate de paridad (`docs/api/bindings-parity.json`, fuera de zona) y A completo son 4 superficies; SCH-07 #3 ya eligió paridad declarada.
- **Cómo se probó:** mediciones re-ejecutadas por el revisor + inspección del diff (:173-183) + `git status` (solo los 2 paths declarados).
- **Gates de docs (triados, nada atribuible a FIND-187):** `check-docs` → gatea por `docs/dev/tasks/FIND-180.md` (407 chars, otro carril); `check-links` → 1 link roto pre-existente `docs/dev/avance/activo/core-engine.md:2567 → ../../tasks/FIND-917.md`; `gen-index --check` → `docs/index.md`/`llms.txt` stale por docs sin commitear de varios carriles (`llms.txt` fuera de zona). `markdownlint` sobre los 2 ficheros → 0 issues; `check-bindings-parity` → ok (wasm 68 · native 56 · ts 76).
- **Checklist anti-hábitos tóxicos:** no se inventaron salidas; no se declaró done sin medir; no se tocó fuera de zona.
- **Findings del revisor:** 🟡 refs fantasma a "RESULTADO (§7)" y veredicto pre-rellenado → corregido: refs reemplazadas por §Review/commit y esta sección transcribe el dictamen real; 🟡 "gates verdes" no literal → reformulado en DoD a "sin fallos atribuibles".
- **Veredicto:** ✅ APPROVE.

## Notas

- La decisión no reabre SCH-07: la confirma como paridad parcial declarada y le agrega el criterio de revisión explícito.
- Alternativa descartada con techo conocido: método page-shaped por binding. Upgrade path: si un consumidor lo pide, implementar `search_page`/`searchPage` reusando `Embedded::search_page` (misma ruta que HTTP/MCP), con fila de matriz y tests por binding.
- `docs/dev/Backlog.md` y `docs/dev/avance/` quedan fuera de la zona de este carril: la fila del Backlog y el registro de avance los actualiza el orquestador.
- Candidata FIND (la registra el orquestador; Backlog fuera de zona): el gate Review del task file se pre-rellena desde la plantilla con veredicto y refs fantasma a RESULTADO → afecta la integridad de P2-01 en cualquier tarea.
