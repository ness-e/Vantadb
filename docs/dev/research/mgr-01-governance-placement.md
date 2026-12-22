---
title: "MGR-01 — Placement de la gobernanza: las tres casas y la duplicación por dimensión"
kind: research
status: active
description: "El core no depende de vanta-memory; la cadena es core <- vanta-memory <- {mcp, server} con server -> mcp. Medida la presencia de cada dimensión D1-D8 en cada crate, el resultado es 8/8 dimensiones fuera del core y 3 casas para D1-D6. ADR-0070 queda proposed: la decisión la articula el owner"
tags: [vantadb, memory, governance, architecture, placement]
---

# MGR-01 — Placement de la gobernanza

> **Origen:** `docs/dev/Backlog.md:272` (P49, Fase 0) · plan
> `docs/dev/plans/2026-12-21-batch-01-prioridad-alta.md` Task 5 · contrato:
> los tres gates de docs.
>
> **Naturaleza:** análisis. Este documento aporta **evidencia y preguntas**;
> **no decide**. La decisión la articula el owner en
> [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) (Regla 5).

## Contenido

[§0 Lo medido](#0-lo-medido) ·
[§1 Las tres casas](#1-las-tres-casas-y-el-grafo-real) ·
[§2 Duplicación por dimensión](#2-duplicación-por-dimensión-d1-d8) ·
[§3 Qué es de cada capa](#3-qué-le-corresponde-a-cada-capa) ·
[§4 La regla core/server](#4-la-regla-coreserver-qué-existe-y-qué-no) ·
[§5 Dependencias](#5-dependencias-permitidas-candidatos-sin-decidir) ·
[§6 Riesgos](#6-riesgos-medibles) ·
[§7 Preguntas al owner](#7-preguntas-al-owner-cierre-mgr) ·
[§8 Plan de implementación](#8-plan-de-implementación-cierre-mgr) ·
[§9 Fuentes](#9-fuentes)

## §0 Lo medido

Todo lo de abajo se corrió en `HEAD`, 2026-12-21, desde la raíz del repo.

| Hecho | Comando | Resultado |
|---|---|---|
| El core no depende de `vanta-memory` | `cargo tree -p vantadb --no-default-features --depth 1` | no aparece `vanta-memory` (solo crates de terceros) |
| `vanta-memory` sí depende del core | `cargo tree -p vanta-memory --depth 1` | `vantadb v0.10.0` |
| MCP depende de ambos | `cargo tree -p vantadb-mcp --depth 1` | `vanta-memory`, `vantadb`, `vantadb-code` |
| Server depende de MCP y de memoria | `cargo tree -p vantadb-server --depth 1` | `vanta-memory`, `vantadb`, `vantadb-mcp` |
| La arista `Cargo.toml:760` es de workspace, no del core | `rg -n 'vanta-memory' Cargo.toml` | `:728`/`:741` members/default-members, `:760` `[workspace.dependencies]`, `:53` `exclude` (docs.rs) |
| Tamaño de cada casa | conteo `*.rs` + líneas | core 298 files/194.444 L · vanta-memory 122/37.627 · vantadb-mcp 25/18.241 · vantadb-server 4/407 · vantadb-code 6/10.128 |
| No hay ADR de placement | `rg -il "partici|governance" docs/dev/architecture/adr` | 6 ADRs previos + README (8 ficheros contando este ADR y su índice): ADR-0009 (community governance), 0016 (adapter tiers), 0023 (compaction), 0053 (review guide), 0055 (multi-writer), 0057 (encryption). **Ninguno decide placement** |
| El siguiente número está libre | `(Get-ChildItem docs/dev/architecture/adr -Filter 'ADR-*.md').Count` | 70 (0000-0069) → siguiente `0070` |
| No hay regla de placement vigente | `rg -il 'governance|placement|core.{0,4}server' .opencode/rules` | 0 hits en los 15 ficheros (14 reglas + README) |

## §1 Las tres casas y el grafo real

La premisa «las tres casas existen» se sostiene, con una corrección: el plan
cita `Cargo.toml:760` como «core → vanta-memory», pero `:760` es la
**declaración de `[workspace.dependencies]`**, no una arista del crate core. El
core (`vantadb`) **no** depende de `vanta-memory` en ninguna feature.

```
vantadb (core, 194k L)                       <- raíz
  ^
  +-- vanta-memory (122 files, 37.6k L)      <- depende del core
        ^
        +-- vantadb-mcp (25 files, 18.2k L)  <- depende de memoria + core + vantadb-code
        +-- vantadb-server (4 files, 407 L)  <- depende de mcp + memoria + core
```

- La dirección es **uphill**: el core no ve hacia arriba; memoria/MCP/server sí
  ven hacia abajo.
- El «ciclo» que documenta [ADR-0063](../architecture/adr/ADR-0063-host-wiring-home-vanta-memory.md)
  (`:98-100`) es la arista **hipotética** `vantadb-mcp → vantadb-server` (que
  cerraría ciclo porque el server ya depende del MCP). **Hoy no hay ciclo**: la
  cadena es un DAG.
- Las features mantienen la dirección: `vanta-memory/Cargo.toml` declara
  `http-server` que reenvía a `vantadb/server`; `vantadb-mcp/Cargo.toml:33` y
  `vantadb-server/Cargo.toml:37` la activan. El core no conoce a sus
  consumidores.

**Consecuencia medible:** cualquier lógica de gobernanza que viva en
`vanta-memory` es invisible para `vantadb` y para cualquier consumidor del core
que no la agregue (bindings, wasm). Y al revés: lo que vive en el core es
obligatorio para todos.

## §2 Duplicación por dimensión D1-D8

Método idéntico en cada fila: `rg -l -g '*.rs' <símbolo> <crate>/src` cuenta
**ficheros con al menos una coincidencia**, no ocurrencias. Un símbolo en dos
crates = dos definiciones o consumo cruzado; la columna «Evidencia» dice cuál.

| Dimensión | Concepto | core `src/` | `vanta-memory/src/` | `vantadb-mcp/src/` | Casas | Evidencia |
|---|---|---|---|---|---|---|
| **D1 trabajo** | contexto activo, MMD, threads | `sdk/api/memory.rs` (store) | `context_engine/` (compressor, mmd, token_estimator) | `threads.rs` 28.5 KB · `context.rs` 8.4 KB · `memory_scheduler.rs` 31.0 KB | 3 | directorios + tamaños |
| **D2 episódica** | escenas / episodios | `entity/scene.rs` 7.3 KB | `core/scene/` | `scenes.rs` 31.4 KB | 3 | `SceneMeta`: core 1 · memory 9 |
| **D3 semántica** | consolidación, resúmenes, knowledge | `graphrag/`, `graph.rs` | `core/dream/`, `core/ontology/`, `context_engine/compressor.rs` | `wiki.rs` 30.1 KB · `code.rs` 63.6 KB | 3 | módulos de `lib.rs` de cada crate |
| **D4 procedimental** | skills | `skills.rs` **1.096 L** | `core/skill/` **1.652 L** (11 ficheros) | `skills.rs` **960 L** | **3, ~3.7k L** | `SkillStore`: core 7 · memory 1 · mcp 2 |
| **D5 temporal** | vigencia, supersede, historial | `sdk/types/record.rs`, `sdk/version_history.rs` | `core/abstractions/types.rs:138`, `core/record/` | `temporal.rs` 16.8 KB | 3 | `superseded_by`: core 18 · memory 17 · mcp 1 · `valid_at`: core 18 · memory 6 · mcp 1 |
| **D6 confianza** | trust, cuarentena, ACL | `admission.rs`, `governor.rs`, `error.rs` | `core/record/scoring.rs`, `TrustClass`/`InjectionPolicy` | `validation.rs` 48.5 KB · `governance.rs` 3.7 KB | 3 | `confidence`: core 48 · memory 10 · mcp 4 · `quarantine`: core 32 · memory 8 · mcp 4 |
| **D7 identidad** | entidades y persona | `entity/` (`linking.rs` 25.7 KB, `checker.rs` 12.7 KB) | `core/persona/`, `core/profile/` | — | 2 | `Persona`: core 3 · memory 25 |
| **D8 meta** | dream, reflexión, axiomas | 4 ficheros mencionan `dream` | `core/dream/` (`DreamRun`), `core/reflection/`, `core/memory_generation_log/` | `dreams.rs` 13.2 KB · `axioms.rs` 3.3 KB | 2 (+core tangencial) | `dream`: core 4 · memory 8 · mcp 6 · `axiom`: core 0 · memory 7 · mcp 6 · `reflection`: core 0 · memory 2 |

### Lo que la tabla dice y lo que no dice

- **Dice:** las 8 dimensiones tienen lógica **fuera del core**; D1-D6 tienen
  lógica en **tres** crates; D4 es la más cara (tres implementaciones de skills,
  ~3.700 líneas sumadas).
- **Dice:** el modelo de datos también está duplicado. `MemoryRecord` existe
  **dos veces** como `pub struct` distinta (core `src/sdk/types/record.rs:448`,
  **23 campos**; memoria `core/abstractions/types.rs:80`, **20 campos**), cada
  una con su propio `superseded_by: Option<String>`.
- **NO dice:** que todo hit sea duplicación de *lógica*. `quarantine` en el core
  es mayoritariamente WAL salvage (`src/wal.rs:924`, `src/error.rs:540-545`),
  no cuarentena semántica (esa vive en `vanta-memory`, MGR-13). `Persona` en el
  core son 3 ficheros de tipos/parser/métricas (`sdk/types.rs`,
  `parser/mod.rs`, `metrics/core/snapshot.rs`), no el generador de persona.
- **NO dice:** que duplicar sea incorrecto. Un tipo de wire en el core y un
  payload L1 en memoria pueden ser dos vistas legítimas del mismo dato. Lo que
  la tabla sí prueba es que **nadie puede afirmar hoy «esto vive en un solo
  sitio»** sin excepciones por dimensión.

## §3 Qué le corresponde a cada capa

La evidencia de §1 y §2 sugiere tres criterios, que el ADR usa como ejes y el
owner acepta o rechaza:

| Criterio | Candidato | Evidencia |
|---|---|---|
| **Persistencia y contrato de datos** | core | es la única casa que todos consumen (memoria, MCP, server, bindings); el wire es del core (`sdk/serialization/`) |
| **Política y ciclo de vida** (gobernanza: qué entra, qué se promueve, qué se olvida) | `vanta-memory` | ahí viven dream, persona, skill extractor, cuarentena, scoring; el core no depende de ella, así que la política no puede colgar del core sin obligar a todos |
| **Transporte y exposición** (tools, stdio, HTTP, auditoría de inyección) | `vantadb-mcp` / `vantadb-server` | `governance.rs` (audit de inyección), `threads.rs`, `scenes.rs`; el server solo compone (`scheduler.rs`, 407 L en total) |

Este es exactamente el eje que el owner tiene que fijar: si acepta estos tres
criterios, D4 (tres casas) se resuelve moviendo la política a memoria y dejando
en el core solo el tipo de datos y en MCP solo la tool.

## §4 La «regla core/server»: qué existe y qué no

- El único producto de la auditoría INV-011 es un **task cerrado**:
  `docs/dev/tasks/closed/INV-011.md`. Su veredicto (2026-08-03) fue
  «separación YA limpia, cero cambios de código» sobre las **deps de features**
  (`server = [...]` en el `Cargo.toml`), no sobre qué lógica vive en cada crate.
- Su research citado (`docs/dev/research/INV-011-core-server-separation.md`)
  **no existe** en el árbol, aunque `docs/dev/avance/investigaciones.md:54` y
  `:105` lo citan. Un lector que lo busca no lo encuentra.
- `.opencode/rules/server-mcp.md` cita `INV-011` como fuente, pero sus 3 reglas
  son sobre versiones de `serverInfo`, concurrencia de handlers y métricas
  reales en `/metrics` — **ninguna** decide placement entre crates.
- Las 14 reglas de `.opencode/rules/` cubren áreas (durabilidad, índices,
  concurrencia, API, bindings, JS, web, release, memoria, licensing) y ninguna
  es la regla de governance/placement.

**Conclusión:** la premisa del Paso 0 se confirma. La «regla core/server» es
una costumbre heredada de una auditoría de 2026-08-03 cuyo documento de
evidencia se perdió; este ADR es la primera norma escrita de placement.

## §5 Dependencias permitidas (candidatos, sin decidir)

Lo que la evidencia sostiene hoy, y lo que choca:

| Arista | Estado medido | ¿Riesgo? |
|---|---|---|
| `vanta-memory → vantadb` | existe | ninguno: es la dirección correcta (uphill) |
| `vantadb-mcp → vanta-memory` | existe | ninguno medido; `ADR-0063` movió superficie acá a propósito |
| `vantadb-server → vantadb-mcp` | existe | crea la *posibilidad* de ciclo si MCP importa server (ADR-0063 `:98-100`) |
| `vantadb → vanta-memory` | **no existe** | si se creara, invertiría la cadena y haría que el core dependa de la gobernanza |
| `vantadb-mcp → vantadb-server` | **no existe** | la que cerraría ciclo |
| `vanta-memory → vantadb-mcp/server` | **no existe** | si se creara, la política dependería del transporte |

**Registry de claves (ADR-0057 `:229`):** el ADR de encriptación define el
registry de DEKs **en el core** para que `vanta-memory` lo consuma «instead of
keeping a second, parallel key hierarchy» (*«One hierarchy, not two»*,
One-Version Rule). Es el precedente más cercano a este problema: un recurso
compartido que se resolvió poniendo la **primitive** en el core y la **política**
en memoria. Cualquier opción de placement que mueva el registry fuera del core
contradice ese ADR.

## §6 Riesgos medibles

| Riesgo | Evidencia | Mitigación propuesta (no decidida) |
|---|---|---|
| Divergencia de tipos de datos entre casas | `MemoryRecord` 23 vs 20 campos, ambos con `superseded_by` | un tipo canónico + vistas derivadas; One-Version Rule |
| Tres implementaciones de una dimensión | D4: 1.096 + 1.652 + 960 L | declarar dueño único por dimensión en el ADR |
| Inversión de dependencia | `vantadb → vanta-memory` no existe hoy | regla explícita: el core nunca depende de un consumidor |
| Pérdida de gobernanza fuera del core | `RecallScope` core=0 (vive en memoria+MCP) | el ADR declara dónde se aplica el scope |
| Evidencia perdida | research INV-011 inexistente | no citar documentos que no existen; este research es el nuevo cimiento |
| Segundo key hierarchy | ADR-0057 `:229` | el registry se queda en el core |

## §7 Preguntas al owner (Cierre MGR)

Cada pregunta con una recomendación basada en la evidencia de arriba. Las
respuestas se articulan en ADR-0070, no acá.

1. **¿Aceptás los tres criterios de §3 (persistencia→core, política→memoria,
   transporte→MCP/server) como regla de placement?** *Recomendado: sí* — es el
   criterio que ya siguen ADR-0054 (host = server) y ADR-0063 (config surface →
   memoria).
2. **D4 (skills): ¿dueño único?** *Recomendado: la política en `vanta-memory`
   (`core/skill/`), el tipo de persistencia en el core (`src/skills.rs`), la tool
   en MCP (`skills.rs`)*, eliminando definiciones paralelas.
3. **¿El core puede depender de `vanta-memory` alguna vez?** *Recomendado: no*
   (invertiría la cadena; hoy no existe la arista).
4. **¿Se permite `vantadb-mcp → vantadb-server`?** *Recomendado: no* (cierra el
   ciclo que ADR-0063 evitó).
5. **D7 (identidad): ¿entidades en el core y persona en memoria es la división
   correcta?** *Recomendado: sí* (el core resuelve identidad de nodos; la persona
   es política de L3).
6. **¿Este ADR reemplaza la «regla core/server» heredada de INV-011 o la
   revive?** *Recomendado: la reemplaza* (INV-011 medía features, no placement, y
   su research no existe).

## §8 Plan de implementación (Cierre MGR)

Una vez el owner responda §7, el trabajo se parte en tareas que ya existen como
filas del programa MGR:

| # | Tarea | Qué haría | Depende de |
|---|---|---|---|
| 1 | MGR-03 | interacción entre las 8 dimensiones en una operación (precedencia, fallo parcial) | este ADR |
| 2 | MGR-05 | entity resolution spec | este ADR |
| 3 | MGR-06 | conflict detection/resolution | este ADR |
| 4 | MGR-07 | skills extract/use (dueño único de D4) | este ADR + plan de D4 |
| 5 | MGR-08/14 | consolidación y política de resúmenes | este ADR |
| 6 | MGR-02 | contrato de marcas REAL/PARCIAL/PROPUESTA | este ADR |

El único paso que no existe como fila propia es **unificar D4 (tres
implementaciones de skills)**; si el owner acepta §7-2, nace como tarea nueva o
se absorbe en MGR-07.

## §9 Fuentes

Internas (todas leídas en `HEAD`, 2026-12-21):

- [ADR-0063](../architecture/adr/ADR-0063-host-wiring-home-vanta-memory.md) — el ciclo `:98-100` y el precedente de mover superficie a memoria.
- [ADR-0057](../architecture/adr/ADR-0057-encryption-at-rest.md) `:216-235` — el registry de claves y «One hierarchy, not two» (`:229`).
- [ADR-0029](../architecture/adr/ADR-0029-vanta-memory-context-engine.md) — el crate de memoria como context engine.
- [ADR-0034](../architecture/adr/ADR-0034-no-src-to-agents-skills-boundary.md) / [ADR-0035](../architecture/adr/ADR-0035-src-cluster-fragmentation.md) — boundaries del core.
- [ADR-0054](../architecture/adr/ADR-0054-scheduler-host-vantadb-server.md) — el host del scheduler.
- `docs/dev/tasks/closed/INV-011.md` · `.opencode/rules/README.md` · `.opencode/rules/server-mcp.md` · `docs/_schema/frontmatter.schema.json`.

Comandos: los de §0, todos reproducibles desde la raíz del repo.
