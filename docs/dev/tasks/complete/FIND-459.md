---
title: "FIND-459: MCP tool-inventory parity gate (MCP.md + vanta-mcp SKILL.md)"
kind: task
status: completed
description: "W3-06: a mechanical gate compares the tools defined by handle_tools_list() against docs/api/MCP.md and skills/vantadb-mcp/SKILL.md (name sets, not just counts) and fails with an actionable diff."
---

# FIND-459: MCP tool-inventory parity gate (MCP.md + vanta-mcp SKILL.md)

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-17-backlog-codigo-workspace-6.md](../plans/2026-12-17-backlog-codigo-workspace-6.md) (Task 25)
- **Fuente:** Backlog FIND-459 (audit server/MCP W3) · plan file Task 25 · Paso 0 digest del plan
- **Esfuerzo:** 🔴 1-2sem (fila original) → re-definido a 1d de appetite (gate de docs)
- **Prioridad:** 🟢 Baja
- **Tipo:** Docs/CI (script node + workflow + docs)
- **Turns estimados:** 12
- **Medición:** `node scripts/check_mcp_parity.mjs --counts` → `MCP tools: 103 defined (base=58 …); profiles: brain=16 memory=24 agent=41 dev=40 full=88; absorbed=12` (sin cambio: no se tocó el código MCP) · `skills/vantadb-mcp/SKILL.md` declaraba `84 listed / 90 defined` (stale, medido en el diff) · `rg -n 'check_mcp_parity'` en contenido → 0 hits antes (no existía gate)
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps (5/5)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `.github/workflows/docs-gates.yml` (job `check-api-version` corre el gate); lectores humanos de `docs/api/MCP.md` y `skills/vantadb-mcp/SKILL.md` |
| Callees | `vantadb-mcp/src/handlers/tools.rs` (`handle_tools_list`, `profile_allowed_tools`, `absorbed_canonical`), `vantadb-mcp/src/{skills,code,code_index,wiki,context,dreams,scenes,threads}.rs` (`*_tool_definitions`), `docs/api/MCP.md`, `skills/vantadb-mcp/SKILL.md` |
| Implicaciones | Ningún cambio de código de producción: el gate SOLO lee fuentes y docs. No cambia el wire shape ni el conteo de tools. Un tool nuevo o renombrado en `vantadb-mcp` pasa a exigir actualizar MCP.md/SKILL.md en el mismo PR (intencional). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `vantadb-mcp/src/handlers/tools.rs` (zona `handle_tools_list:89-1338` + `profile_allowed_tools:1361-1607` + `absorbed_canonical:1614-1637`), `scripts/check_openapi_parity.mjs` (patrón a seguir), `.github/workflows/docs-gates.yml`, `docs/api/MCP.md` (secciones de tools + Parity), `skills/vantadb-mcp/SKILL.md` (§ Available MCP Tools)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** el script nuevo usa solo stdlib de Node (`node:fs`, `node:path`, `node:url`) — cero dependencias.
- **Archivos que referencian a los editados (referencias entrantes):** `docs-gates.yml` es consumido por el ruleset de GitHub (contexts required); `MCP.md` es enlazado desde `skills/vantadb-mcp/SKILL.md:598` y `llms.txt`; `SKILL.md` es cargado por agentes vía `skill vantadb-mcp`.
- **Veredicto impacto:** bajo. Cambios aditivos (script nuevo, step nuevo en un job existente, correcciones de conteos). El único riesgo es que el job `check-api-version` pase a rojo si el gate está mal cableado; mitigado con `--self-test` y con que el gate corre en verde al commitear.

## Contrato

"`node scripts/check_mcp_parity.mjs` extrae los nombres de tools de `handle_tools_list()` (base + familias extendidas) y de `profile_allowed_tools()`, y pasa solo si: (a) el conjunto documentado en `docs/api/MCP.md` (secciones de tools) coincide en ambas direcciones con el definido; (b) el inventario de `skills/vantadb-mcp/SKILL.md` cubre todas las tools definidas sin inventar ninguna; (c) los conteos declarados en ambos docs (perfiles, core/extended, 'N listed/M defined') coinciden con los derivados del código. Falla con un diff por nombre. Cableado en `.github/workflows/docs-gates.yml`."

## Spec (SDD)

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Fuente de verdad del inventario | A: parsear el código Rust estático (sin build; puede driftar si cambia el formato del array) / B: ejecutar el server MCP y pedir `tools/list` (exacto pero exige binario + DB) | A | ✅ decidido-por-evidencia: el precedente del repo es estático (`check_openapi_parity.mjs` parsea `router.rs`); el formato de definición es estable (`"name": "..."` como clave de objeto) y el `--self-test` lo pinea |
| 2 | Alcance del set | A: tools definidas (103, incluye dispatch-only) / B: solo las listadas en `full` (88) | A para MCP.md; A para SKILL.md (el SKILL documenta la superficie disponible; las dispatch-only ya aparecen en su tabla) | ✅ decidido-por-evidencia: MCP.md documenta hoy exactamente las 103; el SKILL promete 'Available MCP Tools' |
| 3 | Verificación de conteos | A: solo sets / B: sets + conteos declarados | B | ✅ decidido-por-evidencia: la fila W3-06 es específicamente un gate del CONTEO; los sets solos no cazan '84 listed' |
| 4 | Manejo de filas no-tool en MCP.md | A: allowlist estática documentada (`openai`, estados de health) / B: heurística por sección | A | ✅ decidido-por-evidencia: 6 filas medidas; una heurística por heading es más frágil. Una tabla nueva no-tool falla el gate con mensaje que dice cómo tratarla |
| 5 | Salida cuando falla | A: exit 1 + diff por nombre (faltantes/sobrantes) + conteo esperado vs real / B: solo el primer error | A | ✅ decidido-por-evidencia: el Risk Register exige 'mensaje con diff' |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** el gate no modifica fuentes ni docs (solo lee); no cambia el wire shape MCP; los conteos de los docs deben derivarse del código, nunca pinneares literales nuevos en el script.
- **Comandos de verificación:** `node scripts/check_mcp_parity.mjs --self-test && node scripts/check_mcp_parity.mjs` → exit 0; `node scripts/docs/check-docs.mjs` → exit 0.
- **Deuda pendiente:** (a) el guard de SKILL es global, no por sitio (reescribir SOLO el heading no se caza mientras otra línea conserve el total válido; la pérdida total sí se caza); (b) `references/api-reference.md` del skill dice `87/93` y está fuera de zona; (c) `vantadb-mcp/src/config.rs:12,31` y `vantadb-mcp/tests/mcp_tests.rs` citan conteos viejos (comentarios, fuera de zona); (d) el `97` del catalog `total_tools` no se deriva en el gate (el texto lo declara "not the profile universe").

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | FIND-459: MCP tool-inventory parity gate |
| `lastAction` | Steps 1-5 ✅; review P2-01 ronda 1 changes-required → 4 fixes aplicados → ronda 2 ✅ approve; verificación local verde |
| `result` | OK |
| `nextAction` | Commit aislado y cierre; sin push (solo el lead con instrucción del owner) |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | FIND-165 (siguiente fila de la wave 6) |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Sin deuda (script nuevo con self-test; no se toca código de producción).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | `node scripts/check_mcp_parity.mjs --self-test` OK + `node scripts/check_mcp_parity.mjs` exit 0 + `node scripts/docs/check-docs.mjs` exit 0 + `node scripts/docs/check-links.mjs` sin links rotos NUEVOS (hoy falla por uno pre-existente en `docs/dev/avance/activo/core-engine.md:2567`, fuera de zona) + markdownlint sin errores nuevos |
| **Commit** | Commit atómico por `dev-tools/git-commit-isolated.ps1` con `-ExpectPresent`; conventional commit `docs:`/`test:` |
| **Release** | N/A — no hay cambio user-visible de producto (el workflow entra en el push/PR estándar) |

## Herramientas necesarias
- `node` (stdlib only) · `rg` · terminal para `campaign_verify_cmd`
- codegraph_codegraph_explore (blast radius) ✅ usado en discovery

**Skills cargadas (SDP):** campaign-executor, progreso, ci-cd-and-automation (pin CI), git-workflow-and-versioning (pin CI), documentation-and-adrs (pin API docs), api-and-interface-design (pin API docs), doubt-driven-development, incremental-implementation · + documentation-skill (Regla 3: edición de docs)

## Investigation Notes
- `handle_tools_list()` define 58 tools en el literal `json!([...])` y extiende 45 de las familias `*_tool_definitions()` → 103 definidas (medido, no deducido).
- `profile_allowed_tools()`: `brain` = 16; `full` = 88 (unión de sus 9 arrays: memory 24 ∪ dev-full 29 ∪ code 4 ∪ wiki 6 ∪ skill 9 ∪ thread 6 ∪ scene 5 ∪ context 1 ∪ dream 5 — la suma ingenua da 89 porque `embed_texts` está en memory y en dev-full); `agent` = 41; `dev` = 40; `memory` = 24.
- `MCP.md` documenta hoy las 103 en sus tablas (§Core Tools→§Threads) — sus números corrientes son correctos; `SKILL.md` declara `84 listed / 90 defined` y omite 18 tools del inventario → stale.
- La fila original estimaba 1-2sem; el Paso 0 la re-definió a 1 vivo de 2-4h (gate de docs).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 0 |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — N/A: no toca trust boundaries de producción; el gate lee archivos del repo y corre en CI con `contents: read`. No procesa input de usuario.
- [x] **PERFORMANCE** — N/A: script de CI de milisegundos; no toca hot paths.

## Steps

### Step 1: self-test RED del gate (TDD)
- **Archivos:** `scripts/check_mcp_parity.mjs`
- **Acción:** esqueleto del script con extractores puros y `--self-test` con fixtures sintéticos (tool JSON, arm de perfil, tabla de doc) que deben FALLAR antes de implementar los extractores.
- **Verify:** `node scripts/check_mcp_parity.mjs --self-test` → falla (RED)
- **Estado:** ✅ COMPLETED

### Step 2: extractores del código fuente
- **Archivos:** `scripts/check_mcp_parity.mjs`
- **Acción:** `extractDefinedTools()` (base scoped a `handle_tools_list` + familias scoped a `*_tool_definitions`), `extractProfiles()` (arrays de `profile_allowed_tools`), `extractAbsorbed()`.
- **Verify:** `node scripts/check_mcp_parity.mjs --self-test` → pasa; `--counts` imprime full=88 defined=103 brain=16
- **Estado:** ✅ COMPLETED

### Step 3: chequeos de docs (MCP.md + SKILL.md) con diff
- **Archivos:** `scripts/check_mcp_parity.mjs`
- **Acción:** inventarios de ambos docs, comparación bidireccional, claims de conteo anclados, mensaje con diff por nombre.
- **Verify:** `node scripts/check_mcp_parity.mjs` → rojo con el diff real (SKILL stale)
- **Estado:** ✅ COMPLETED

### Step 4: corregir SKILL.md/MCP.md hasta GREEN
- **Archivos:** `skills/vantadb-mcp/SKILL.md`, `docs/api/MCP.md`
- **Acción:** contar desde el código (88/103), completar el inventario faltante del SKILL, actualizar el párrafo §Parity de MCP.md que dice que la cobertura es parcial.
- **Verify:** `node scripts/check_mcp_parity.mjs` → exit 0
- **Estado:** ✅ COMPLETED

### Step 5: cablear en docs-gates.yml + verificación de cierre
- **Archivos:** `.github/workflows/docs-gates.yml`
- **Acción:** self-test + gate como steps del job `check-api-version` (node ya disponible, corre en cada run).
- **Verify:** `node scripts/check_mcp_parity.mjs --self-test && node scripts/check_mcp_parity.mjs && node scripts/docs/check-docs.mjs` → exit 0; revisión P2-01 por agente distinto.
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna (wave 6, zona exclusiva).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente distinto, contexto fresco; su pin de modelo dio límite de uso y se relanzó UNA vez con el modelo de la sesión invocante `opencode-go/subq-savant-1.4-free`, declarado como fallback)
- **Premisa (H-07):** confirmada por el revisor re-ejecutando `node scripts/check_mcp_parity.mjs --counts` → `103 defined … full=88 … brain=16`; el `84 listed / 90 defined` viejo del SKILL es visible en el diff; `tools.rs` conserva sus hits de `handle_tools_list`.
- **Enfoque:** estático sobre el código (mismo patrón que `check_openapi_parity.mjs`), sets bidireccionales + conteos anclados derivados, nunca literales. El revisor no encontró Critical; 4 cambios requeridos, todos aplicados:
  1. R1 — el link a `references/api-reference.md` decía `§ "MCP Tools (88 listed / 103 defined)"` pero ese archivo dice `87/93`: se quitó el conteo del texto del link (el destino está fuera de zona).
  2. R2 — los loops de conteo con `matchAll` crudo podían desaparecer en silencio: enrutados por `claim()` o con guarda de cero-match.
  3. R3 — `allowExtra` aceptaba cualquier nombre marcado "legacy alias": ahora exige `absorbed_canonical` conocido **y** marca; la tabla Legacy de MCP.md se contrasta contra `absorbed_canonical()`.
  4. R4 — la frase de §Parity prometía "every count": se agregó el chequeo de la tabla de familias, la fila Code del SKILL y la línea de §Parity, y la frase se acotó a lo realmente chequeado.
  Opcionales aplicados: anclaje a `pub fn` en familias, offsets de línea reales, invariante perfiles ⊆ full, catch de `main` con mensaje accionable, conteo exacto del self-test y un self-test que prueba que el marcador solo no whitelistea un nombre inventado. 11 mutaciones sobre los docs verificadas como cazadas (base 0 errores).
- **Cómo se probó:** `node scripts/check_mcp_parity.mjs --self-test` → 11 assertions OK; `node scripts/check_mcp_parity.mjs` → exit 0; `node scripts/docs/check-docs.mjs` → GATING all clear; markdownlint → 0 issues; `node scripts/check_openapi_parity.mjs` → 40 paths, Parity OK; mutaciones: conteo stale, patrón reescrito, tool inventada marcada legacy, fila legacy renombrada, familia 58→57, code 13→12, §Parity 52→51 → todas reportadas.
- **Checklist anti-hábitos tóxicos:** ✅ sin salidas inventadas; ✅ sin saltarse clarificación (0 incógnitas, sin Gate D: no agrega símbolos públicos); ✅ done verificado contra el contrato; ✅ fallos parciales reportados (check-links/gen-index/validate-docs pre-existentes), no "todo OK"; ✅ búsqueda con codegraph + CBM antes de grep; ✅ fuentes citadas (código real, no supuestos); ✅ sin retries en bucle; ✅ pasos conectados al objetivo; ✅ error checks no degradados con `|| true`; ✅ presupuesto con paradas explícitas; ✅ SDP cubierto.
- **Veredicto:** ✅ approve (ronda 2; ronda 1 fue changes-required y los 4 cambios se aplicaron y re-verificaron). Residuales no bloqueantes registrados en `deuda`. ⚠️ **Review NO independiente a nivel de modelo**: el pin del revisor dio límite de uso y se relanzó con el modelo de la sesión invocante (fallback declarado, AGENTS.md §Fallback) → el owner exige una segunda revisión con modelo distinto o revisión humana antes de mergear.

## Notas
- El gate no pinnea conteos: los deriva del código en cada run (misma doctrina que FIND-825 "el número no se cita: se mide").
- Techo declarado del parseo estático: un `"name":` multi-línea o una propiedad de schema escrita como string suelto (`"name": "string",`) no se distingue de una tool; hoy todas las definiciones usan la forma objeto en una línea y el `--self-test` pinea esa forma. Un cambio de formato pone el gate rojo, no lo apaga.
- `FAMILY_FILES` es una lista fija: una familia nueva con tools solo dispatch-only sería invisible (las listadas en `full` sí se cazan por el check de perfiles).
- Fuera de zona, NOTICED BUT NOT TOUCHING: `vantadb-mcp/src/config.rs:12,31` todavía dicen "84 listed tools"; `vantadb-mcp/tests/mcp_tests.rs` cita conteos viejos ("95 in handle_tools_list() − 7 WIRE-02 absorbed"). Son comentarios, no gates; van a `deuda` para que el orquestador los rutee.
