---
title: "MGR-01: Placement de la gobernanza — dónde vive cada dimensión D1-D8"
kind: task
status: completed
description: "Research-doc con la tabla de duplicación por dimensión (evidencia cargo tree + rg) y ADR-0070 en status proposed: la decisión de placement la articula el owner, la IA solo aporta evidencia y preguntas"
---

# MGR-01: Placement de la gobernanza — dónde vive cada dimensión D1-D8

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` (Task 5, wave 0)
- **Fuente:** `docs/dev/Backlog.md:272` (P49, Fase 0) + Notion Propuesta §1/§7 + Anexo C (no accesible desde el repo)
- **Esfuerzo:** 🟡 3d · **Prioridad:** 🔴 Alta · **Tipo:** Docs (research + ADR)
- **Turns estimados:** 15-30
- **Medición:** `rg -il "partici|governance" docs/dev/architecture/adr` → 6 ADRs previos + README (ninguno decide placement de las dimensiones) y último ADR `ADR-0069` → el siguiente es `0070`
- **Creado:** 2026-12-21T22:43
- **last-synced:** 2026-12-21T23:10
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 1 abierta (decisión final del owner: qué casa conserva cada dimensión)
- **Pendientes (downhill):** 0 steps (el owner articula en ADR-0070)

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | Ninguno en código: el ADR es contrato de gobernanza para el programa MGR entero (bloquea MGR-02/03/05/06/07/08/09/14/17/23 por dependencia declarada) |
| Callees | Solo lectura: `Cargo.toml`, `vantadb-mcp/Cargo.toml`, `vantadb-server/Cargo.toml`, `vanta-memory/Cargo.toml`, `src/lib.rs`, `vanta-memory/src/lib.rs`, `vantadb-mcp/src/lib.rs`, ADR-0029/0034/0035/0054/0057/0063 |
| Implicaciones | Cero cambio de código, cero cambio de API. Crea 2 ficheros nuevos (`ADR-0070`, research-doc) + este task file + la fila del Backlog. El ADR queda `proposed`: no obliga a nadie hasta que el owner lo articule |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos o regiones citadas):** `ADR-0063-host-wiring-home-vanta-memory.md` (completo, 669 L), `ADR-0029-vanta-memory-context-engine.md` (190 L), `ADR-0034-no-src-to-agents-skills-boundary.md` (290 L), `ADR-0035-src-cluster-fragmentation.md` (64 L), `ADR-0057-encryption-at-rest.md` (:210-249), `ADR-0059-storage-path-env-unification.md` (:1-40), `ADR-0069-js-runtime-contract.md` (:1-30), `docs/dev/architecture/adr/README.md` (89 L), `Cargo.toml` (:40-64, :700-805), `vantadb-mcp/Cargo.toml` (:1-60), `vantadb-server/Cargo.toml` (completo), `docs/dev/Backlog.md` (:240-299), `docs/dev/avance/investigaciones.md` (:30-69), `.opencode/rules/README.md` (completo), `.opencode/rules/server-mcp.md` (:1-28), `docs/dev/tasks/closed/INV-011.md` (completo), `docs/dev/tasks/closed/MGR-10.md` (:1-163), `docs/dev/tasks/closed/MGR-13.md` (:1-120), `docs/dev/tasks/complete/MGR-24.md` (:1-76), `vantadb-mcp/src/governance.rs` (completo), `docs/_schema/frontmatter.schema.json` (completo).
- **Archivos referenciados hacia dentro (imports/dependencias):** ninguno nuevo. El ADR referencia por path: `Cargo.toml`, `vantadb-mcp/Cargo.toml`, `vantadb-server/Cargo.toml`, `vanta-memory/Cargo.toml`, `src/lib.rs`, `vanta-memory/src/lib.rs`, `ADR-0029/0034/0035/0054/0057/0063`, `docs/dev/research/mgr-01-governance-placement.md`.
- **Archivos que referencian a los editados (referencias entrantes):** `docs/dev/architecture/adr/README.md` (generado: se regenera con `gen-index.mjs --write`), `docs/index.md` y `llms.txt` (generados), `docs/dev/avance/investigaciones.md` (:54 cita un research INV-011 que no existe), `docs/dev/Backlog.md:272` (la fila).
- **Veredicto impacto:** **bajo en código, alto en proceso** — nada se rompe, pero el ADR es la dependencia declarada de 10 filas MGR.

## Contrato

"`node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; pwsh scripts/validate-docs-coverage.ps1` pasa (exit 0 los tres), y existe `docs/dev/architecture/adr/ADR-0070-governance-placement.md` con `status: proposed` + preguntas al owner, más el research-doc con la tabla de duplicación por dimensión"

## Spec (SDD)

> Docs-only con decisiones técnicas: el "spec" son las decisiones de qué se mide y qué se deja al owner. `N/A` no aplica porque hay decisiones reales.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | ¿El ADR decide placement? | A: decide la IA / B: `proposed` + preguntas al owner | B | ✅ por-evidencia (Regla 5, `.opencode/AGENTS.md`: el autor humano articula; MGR-10/MGR-13 mismo patrón) |
| 2 | Éxito del ADR | A: `status: proposed` (MADR, schema-valid) / B: `accepted-pending-owner-review` (ADR-0034, fuera del enum del schema) | A | ✅ por-evidencia (`docs/_schema/frontmatter.schema.json:39-49` no admite B) |
| 3 | Nombre del fichero | A: `ADR-0070-governance-placement.md` / B: `0070_governance-placement.md` (DoD literal de la fila) | A | ✅ por-evidencia (70/70 ADRs usan `ADR-NNNN-kebab-slug.md`) |
| 4 | ¿Research-doc separado del ADR? | A: sí (`docs/dev/research/mgr-01-*.md`) / B: evidencia embebida en el ADR | A | ✅ por-evidencia (Cierre MGR = research-doc + preguntas + plan; `Backlog.md:265`) |
| 5 | Qué casa conserva cada dimensión | A-O: ver `ADR-0070` §Considered options | — | ⬜ pregunta owner (§7 del research-doc) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - Cero cambio de código y cero cambio de API en esta tarea.
  - El ADR **no** puede quedar `accepted`: la decisión es del owner (Regla 5).
  - El ADR no puede sacar del core el registry de claves (ADR-0057 «One hierarchy, not two», `:229`) sin nombrarlo explícitamente como riesgo.
  - No se toca `.opencode/` (repo separado, Gate H) ni WIP ajeno.
- **Comandos de verificación:** contrato de docs (arriba) + `node scripts/docs/gen-index.mjs --check` + `npx markdownlint-cli2 --config .github/markdownlint-cli2.yaml <ficheros nuevos>` (con la config del repo; sin ella MD013/MD022/MD032 saltan también en task files existentes).
- **Deuda pendiente:** la articulación del owner (decisión D1-D8) y el plan de implementación que la siga.

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | Encabezado + Contrato |
| `lastAction` | Step 4 ✅ |
| `result` | `OK` |
| `nextAction` | MGR-02 (depende de este ADR) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + §0/§2 del research-doc |
| `nextTask` | MGR-02 |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** sin deuda (docs-only, cero código). La deuda *documental* que el research-doc registra (research INV-011 inexistente, `docs/dev/avance/investigaciones.md:54`) queda como fila propuesta, no como deuda nueva.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate | Estado |
|-------|------|--------|
| **Task** | Research-doc con evidencia medible + ADR-0070 `proposed` con preguntas al owner + contrato de docs exit 0 | ✅ |
| **Commit** | Commit local `docs: MGR-01 — …` vía `git-commit-isolated.ps1` con `-ExpectPresent` (el commit que incluye este fichero) | ✅ |
| **Release** | N/A — sin cambio de código ni de superficies publicadas | N/A |

## Herramientas necesarias

- Shell (cargo tree, rg, gates de docs), Read, Write/Edit.
- `campaign` MCP no disponible en esta sesión (declarado por el plan: «SDP: `campaign_discover_skills_v2` no disponible en esta sesión»).

**Skills cargadas (SDP):** `documentation-skill` (obligatoria: crea `.md` bajo `docs/`) · `documentation-and-adrs` (ADR MADR) · `writing-plans` (Cierre MGR = plan de implementación) · `brainstorming` (preguntas al owner) · `api-and-interface-module-design` equivalente aplicado como `api-and-interface-design` (boundaries de módulo: Contract First, Hyrum, One-Version Rule).

## Investigation Notes

- Las tres casas existen, pero **el core no depende de `vanta-memory`**: `cargo tree -p vantadb --no-default-features --depth 1` no lista `vanta-memory`. La fila del plan cita `Cargo.toml:760`, que es la *declaración de workspace dependency*, no una arista del crate core. Cadena real: `core ← vanta-memory ← {vantadb-mcp, vantadb-server}`, y `vantadb-server → vantadb-mcp`.
- El "ciclo" de `ADR-0063:98-100` es la arista **hipotética** `vantadb-mcp → vantadb-server` (que cerraría ciclo porque server ya depende de mcp), no un ciclo existente.
- La «regla core/server» no existe como norma vigente: `.opencode/rules/` tiene 15 ficheros (14 reglas + README) y ninguno decide placement entre crates; `server-mcp.md` tiene 3 reglas (serverInfo, concurrencia, métricas) y cita `INV-011` como fuente, pero `INV-011` solo sobrevive como task cerrado (`docs/dev/tasks/closed/INV-011.md`) y su research (`docs/dev/research/INV-011-core-server-separation.md`) **no existe** aunque `docs/dev/avance/investigaciones.md:54,105` lo citen.

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 1 — decisión del owner sobre placement por dimensión |
| Pendientes de ejecución (downhill) | 0 — los 4 steps del agente cerrados; el owner articula en ADR-0070 |
| % completado | 100% de lo que el agente puede hacer sin el owner |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — N/A: docs-only; no toca trust boundaries ni input de usuario; no agrega dependencias. El threat model no aplica, pero el ADR sí registra el riesgo de seguridad del registry de claves (ADR-0057).
- [x] **PERFORMANCE** — N/A: docs-only; cero hot paths.

## Steps

### Step 1: DISCOVERY — evidencia de casas y duplicación
- **Archivos:** `Cargo.toml`, `vantadb-mcp/Cargo.toml`, `vantadb-server/Cargo.toml`, `src/`, `vanta-memory/src/`, `vantadb-mcp/src/`
- **Acción:** medir el grafo real (`cargo tree -p … --depth 1`), LOC por crate, y presencia de símbolos de dominio por crate (`rg -l`).
- **Verify:** cada número con su comando (research-doc §0).
- **Estado:** ✅ COMPLETED

### Step 2: Research-doc
- **Archivos:** `docs/dev/research/mgr-01-governance-placement.md`
- **Acción:** §1 grafo, §2 tabla de duplicación D1-D8, §3 capas, §4 la regla core/server, §5 candidatos, §6 riesgos, §7 preguntas owner, §8 plan, §9 fuentes.
- **Verify:** cada fila de la tabla tiene comando reproducible; §7 con preguntas cerradas y recomendación.
- **Estado:** ✅ COMPLETED

### Step 3: ADR-0070 (`proposed`)
- **Archivos:** `docs/dev/architecture/adr/ADR-0070-governance-placement.md`
- **Acción:** MADR con contexto medido, O1-O5 preciados, y `## Decision outcome` = `[PENDIENTE DE ARTICULACIÓN DEL OWNER]` + preguntas.
- **Verify:** `node scripts/docs/check-docs.mjs` exit 0; `rg -n '^status: proposed$' ADR-0070` → 1.
- **Estado:** ✅ COMPLETED

### Step 4: Gates + review + commit
- **Archivos:** los 3 ficheros + `docs/dev/architecture/adr/README.md` (regenerado) + `docs/dev/Backlog.md` + `docs/dev/avance/investigaciones.md`
- **Acción:** correr el contrato de docs, `gen-index --write`, markdownlint de los ficheros nuevos, review P2-01 por agente distinto, commit local.
- **Verify:** `node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs; pwsh scripts/validate-docs-coverage.ps1` → exit 0 los tres.
- **Estado:** ✅ COMPLETED

## Dependencias

- **Entrada:** ninguna (wave 0, prerequisito declarado: ninguno).
- **Salida:** bloquea MGR-02/03/05/06/07/08/09/14/17/23. En este plan, MGR-02/03/05/06.

## Review (GATE — agente distinto, P2-01)

> Ejecutado por `vanta-review` en contexto fresco (sesión `ses_d64588380ffeH3MGc7qynpKain`,
> ≠ autor). Tier **Fast** (`docs/dev/**`). Dos rondas; el texto de abajo es el
> resumen de su salida, no una autoevaluación.

- **Ronda 1 (2026-12-21): ❌ CAMBIOS REQUERIDOS.** Required: R1 el DoD/Step 4 afirmaban un commit que aún no existía; R2 la §Review estaba pre-rellenada antes del veredicto (auto-reporte en el gate P2-01); R3 `docs/dev/Backlog-negocio.md` es un cambio ajeno en el working tree y no debe entrar al commit. Optional: markdownlint sin la config del repo. Nit: «7 ficheros» → 6 ADRs previos + README.
- **Fixes aplicados:** R1 (DoD sin hash: «el commit que incluye este fichero») · R2 (esta sección, redactada desde la salida del revisor) · R3 (fuera de `-Paths`; tampoco se stagea el plan file, dirty por el orquestador) · Optional (`--config .github/markdownlint-cli2.yaml`) · Nit (ADR-0070, research y Metadata).
- **Ronda 2 (2026-12-21): ✅ APPROVE.** Frase citable del revisor:
  > **Veredicto:** ✅ APPROVE — premisa H-07 confirmada (`rg -il "partici|governance" docs/dev/architecture/adr` → 6 ADRs previos + README + ADR-0070, ninguno decide placement; último ADR previo `ADR-0069`); los 3 gates de docs y markdownlint con config dan exit 0; el ADR-0070 queda `proposed` con `Decision outcome = [PENDIENTE DE ARTICULACIÓN DEL OWNER]` y 6 preguntas; `cargo tree -p vantadb --no-default-features --depth 1` no lista `vanta-memory`; spot-check `SkillStore` 7/1/2 y `superseded_by` 18/17/1 reproducen la tabla; commit y §Review se completan post-veredicto con los paths declarados.
- **Condición del APPROVE:** el commit debe existir antes de marcar la tarea COMPLETED (se hace a continuación, con los paths declarados).

## Notas

- El DoD de la fila cita `NNN_governance-placement.md`; la convención real (70/70 ADRs) es `ADR-NNNN-kebab-slug.md`, así que el fichero es `ADR-0070-governance-placement.md`.
- `docs/dev/_templates/adr.md` está citado por ADR-0034 pero **no existe** en el árbol; el formato se tomó de ADR-0029/0034/0059/0063/0069.
- La fila del Backlog se cierra como research (precedente MGR-10/MGR-13/MGR-24): el ADR queda `proposed` y la decisión del owner se sigue en el propio ADR, no en el Backlog.
