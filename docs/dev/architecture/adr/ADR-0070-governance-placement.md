---
title: "ADR-0070: Placement de la gobernanza de memoria — qué vive en el core, en vanta-memory y en MCP/server"
kind: adr
status: accepted
description: "Las 8 dimensiones de gobernanza tienen lógica fuera del core (D1-D6 en tres crates): este ADR mide la duplicación y fija la regla de tres capas aprobada por el owner (persistencia→core, política→vanta-memory, transporte→MCP/server)"
tags: [vantadb, architecture, adr, governance, vanta-memory, mcp, crate-boundary]
---

# ADR-0070: Placement de la gobernanza de memoria

> **DECISIÓN TOMADA POR EL OWNER (2026-12-22) — O3.** Regla 5 (`AGENTS.md`): el ADR lo articula el autor humano; la IA aportó la medición (§Context, §Considered options) y el owner eligió entre las opciones. Ver §Decision outcome.
>
> Evidencia completa y comandos reproducibles:
> [docs/dev/research/mgr-01-governance-placement.md](../../research/mgr-01-governance-placement.md).
> Fila origen: `MGR-01` en `docs/dev/Backlog.md`.

## Context and problem statement

VantaDB tiene **tres casas** donde vive gobernanza de memoria:

| Casa | Qué es | Tamaño medido |
|---|---|---|
| `vantadb` (core, `src/`) | motor + API pública + wire | 298 ficheros / 194.444 L |
| `vanta-memory` | context engine, dream, persona, skills, score | 122 ficheros / 37.627 L |
| `vantadb-mcp` + `vantadb-server` | tools MCP, threads, scenes, wiki, auditoría de inyección | 18.241 L + 407 L |

El grafo real de dependencias (medido, `cargo tree -p … --depth 1`):

```
vantadb (core)  <-  vanta-memory  <-  { vantadb-mcp, vantadb-server }
                                        vantadb-server  ->  vantadb-mcp
```

El core **no** depende de `vanta-memory` (la fila del plan citaba
`Cargo.toml:760` como esa arista, pero `:760` es `[workspace.dependencies]`; el
crate core no la declara en ninguna feature). La dirección es uphill y hoy no hay
ciclo: el que documenta [ADR-0063](./ADR-0063-host-wiring-home-vanta-memory.md)
(`:98-100`) es la arista **hipotética** `vantadb-mcp → vantadb-server`.

### El problema no es el grafo: es la duplicación

Midiendo la presencia de cada dimensión D1-D8 en cada crate (`rg -l` por
símbolo), el resultado es que **las 8 dimensiones tienen lógica fuera del core**
y **D1-D6 la tienen en tres crates**:

| Dimensión | Casas | Ejemplo medido |
|---|---|---|
| D1 trabajo | 3 | `context_engine/` (memoria) · `threads.rs`+`context.rs`+`memory_scheduler.rs` (MCP) |
| D2 episódica | 3 | `SceneMeta`: core 1 fichero · memoria 9 · `scenes.rs` 31.4 KB en MCP |
| D3 semántica | 3 | `graphrag/` (core) · `core/dream/`+`core/ontology/` (memoria) · `wiki.rs` 30.1 KB (MCP) |
| **D4 procedimental** | **3** | skills: **1.096 L** core (`src/skills.rs`) + **1.652 L** memoria (`core/skill/`) + **960 L** MCP (`skills.rs`) |
| D5 temporal | 3 | `superseded_by`: core 18 ficheros · memoria 17 · MCP 1 |
| D6 confianza | 3 | `confidence`: core 48 · memoria 10 · MCP 4 · `quarantine`: core 32 (WAL salvage) · memoria 8 · MCP 4 |
| D7 identidad | 2 | `entity/` (core) · `core/persona/`+`core/profile/` (memoria) |
| D8 meta | 2 (+core tangencial) | `dream`: core 4 · memoria 8 · MCP 6 · `axiom`: memoria 7 · MCP 6 |

El dato más duro es el modelo de datos: `MemoryRecord` existe **dos veces** como
`pub struct` distinta, con `superseded_by` propio en cada una — core
`src/sdk/types/record.rs:448` (**23 campos**) y memoria
`vanta-memory/src/core/abstractions/types.rs:80` (**20 campos**).

### La norma heredada no existe como norma

No hay ninguna regla vigente de placement:

- `.opencode/rules/` tiene 14 reglas + README; ninguna cubre governance/placement
  (`rg -il 'governance|placement|core.{0,4}server' .opencode/rules` → 0 hits).
- La «regla core/server» procede de la auditoría `INV-011` (2026-08-03), que solo
  sobrevive como **task cerrado** (`docs/dev/tasks/closed/INV-011.md`). Su
  veredicto medía **deps de features** (`server = [...]`), no placement de
  lógica.
- El research que `INV-011` cita (`docs/dev/research/INV-011-core-server-separation.md`)
  **no existe** en el árbol, aunque `docs/dev/avance/investigaciones.md:54,105`
  lo enlacen.
- No hay ADR de placement: `rg -il "partici|governance" docs/dev/architecture/adr`
  → 6 ADRs previos + README (0009 comunidad, 0016 tiers, 0023 compaction, 0053
  review guide, 0055 multi-writer, 0057 encryption), ninguno decide placement;
  último ADR `ADR-0069` → este es el `0070`.

## Considered options

Cada opción se precia con lo medido. Los pros/cons son hechos, no preferencias.

### O1 — Mantener las tres casas y escribir la frontera (status quo documentado)

- **Qué:** ninguna lógica se mueve; este ADR fija qué es de cada crate y los dueños por dimensión.
- **Pros:** coste 0, reversible, no rompe a nadie; el grafo actual es acíclico.
- **Cons:** la duplicación medida sigue (D4 = 3 implementaciones, `MemoryRecord` ×2); dos copias divergen por diseño (precedente `FIND-704`, una lista copiada que derivó en silencio, citado en ADR-0063 §O6).
- **Coste:** 0 LOC. **Riesgo:** divergencia futura sin gate.

### O2 — Colapsar la política de gobernanza en el core (`vantadb`)

- **Qué:** dream, persona, skill extractor, cuarentena y scoring se mudan a `src/`.
- **Pros:** una sola casa; todo consumidor del core (bindings, wasm) la recibe; `MemoryRecord` único.
- **Cons:** el core ya pesa 194k L y crece ~37k más; el core es la superficie Apache-2.0 publicada en crates.io, así que cada pieza nueva es contrato semver permanente; y contradice [ADR-0054](./ADR-0054-scheduler-host-vantadb-server.md) constraint 3 («el core **no puede** alojar el pipeline», `ADR-0054:53-56`) y la dirección de [ADR-0063](./ADR-0063-host-wiring-home-vanta-memory.md) (que movió superficie **hacia** memoria). Además obligaría a que el core dependa de LLM/TOML/tokio de las features de memoria.
- **Coste:** mover ~37k L y reescribir ADR-0054/0063. **Riesgo:** romper el contrato público del core.

### O3 — Política en `vanta-memory`; core solo datos/wire; MCP solo tools

- **Qué:** regla explícita: **persistencia/contrato → core**, **política/ciclo de vida → vanta-memory**, **transporte/exposición → MCP/server**.
- **Pros:** coincide con lo medido (§3 del research): la política ya vive mayormente ahí (`core/dream/`, `core/persona/`, `core/skill/`, `core/scene/`); respeta ADR-0054/0063; el core queda neutral para bindings que no quieren gobernanza; el registry de claves sigue en el core (ADR-0057 `:229`, «One hierarchy, not two»).
- **Cons:** `vanta-memory` es un crate publicable (`vanta-memory/Cargo.toml`, DIST-01) → su superficie es contrato (ADR-0063 §O1 ya registró este coste al añadir 7 items); cualquier host que quiera gobernanza debe depender de memoria (MCP y server ya lo hacen); no elimina las copias por sí sola (habría que decidir cuál se borra en cada dimensión).
- **Coste:** medio: definir dueño único por dimensión y borrar las copias que no lo sean. **Riesgo:** romper el pipeline de memoria si se mueve de más.

### O4 — Un crate intermedio nuevo (`vanta-governance`)

- **Qué:** la política entera en un crate que core/memoria/MCP consumen.
- **Pros:** nombre explícito; superficie separada de `vanta-memory`.
- **Cons:** exactamente el precio que ADR-0063 §O3 rechazó para 40 líneas: miembro de workspace (`Cargo.toml:718-731`), versión, license/description/keywords, docs.rs, `cargo-deny` y `cargo-machete`, página de docs y orden de release. Con ~37k L el precio es mayor, no menor; y crearía una cuarta casa antes de haber fijado la regla de las tres.
- **Coste:** alto. **Riesgo:** sobre-diseño (ponytail rung 1: YAGNI).

### O5 — Placement por dimensión, sin regla global

- **Qué:** una tabla D1-D8 dueño-por-dimensión, sin criterio general.
- **Pros:** máxima flexibilidad; cada dimensión se decide por evidencia.
- **Cons:** 8 decisiones incompatibles entre sí sin un criterio que las resuelva; el próximo feature reabre el debate; no da respuesta a MGR-02/03/05/06 (que esperan una regla, no 8 casos).
- **Coste:** bajo por dimensión, alto acumulado. **Riesgo:** inconsistencia.

### Precio comparado

| Opción | Coste en LOC | Rompe | Mantiene ADR-0054/0063 | Registry en core (ADR-0057) | Evidencia a favor | Evidencia en contra |
|---|---|---|---|---|---|---|
| O1 | 0 | nada | sí | sí | el DAG ya es sano | duplicación medida sigue |
| O2 | ~37k movidos | core público | **no** | sí | una casa | ADR-0054 `:53-56` |
| O3 | medio | superficie de memoria | sí | sí | §3 research: la política ya vive ahí | `vanta-memory` es publicable |
| O4 | alto (crate nuevo) | nada | sí | sí | nombre explícito | precio ADR-0063 §O3 |
| O5 | bajo | nada | sí | sí | flexibilidad | sin regla para MGR-02/03/05/06 |

## Decision outcome

```
Se adopta O3 con dos añadidos explícitos.

Regla de tres capas:
  1. Persistencia y contrato de datos  -> core (vantadb)
  2. Política y ciclo de vida          -> vanta-memory
  3. Transporte (tools, recursos)      -> MCP / server

Añadidos:
  - D4 (skills) tiene dueño único: política en vanta-memory/core/skill/,
    tipo en src/skills.rs, tool en vantadb-mcp/skills.rs.
  - La arista vantadb -> vanta-memory queda PROHIBIDA de forma permanente.

Decidido por el owner (Eros) el 2026-12-22, sobre la recomendación del
análisis de evidencia (§7 del research).
```

**Respuestas a las 6 preguntas de articulación:**

| # | Pregunta | Decisión (owner, 2026-12-22) |
|---|---|---|
| 1 | ¿Se adopta el criterio de tres capas de O3? | **Sí** |
| 2 | D4: ¿dueño único? | Política en `vanta-memory/core/skill/`, tipo en `src/skills.rs`, tool en `vantadb-mcp/skills.rs` |
| 3 | ¿La arista `vantadb → vanta-memory` es admisible? | **No, nunca** (prohibición permanente) |
| 4 | ¿Se admite `vantadb-mcp → vantadb-server`? | No (se mantiene la dirección actual server → mcp) |
| 5 | D7: ¿identidad de nodos en el core y persona en memoria? | Sí (core: tipos/parser/métricas; persona en memoria) |
| 6 | ¿Este ADR reemplaza la «regla core/server» de INV-011 o la revive? | La reemplaza como regla de tres capas |

**Qué pasa ahora:** las tareas de §8 del research (unificación de D4, `MemoryRecord` canónico con vistas derivadas) se abren como filas MGR y las 10 filas MGR dependientes dejan de re-litigar la frontera. Caveat de O3 declarado en §Considered options: la regla no borra las copias por sí sola.

### Lo que este ADR sí fija aunque no haya decisión

Estos invariantes se sostienen con lo medido y no dependen de qué opción gane:

1. **El core no depende de sus consumidores.** `vantadb → vanta-memory` no
   existe hoy; cualquier opción que la cree tiene que justificarlo explícitamente.
2. **No se duplica el registry de claves.** ADR-0057 (`:229`, «One hierarchy,
   not two») ya decidió que el registry vive en el core y `vanta-memory` lo
   consume. Ninguna opción puede moverlo a memoria sin superseder ADR-0057.
3. **La evidencia se cita por comando.** Ninguna fila de la tabla de duplicación
   es una impresión: todas salen de §0 del research.

## Consequences

Las consecuencias comunes a cualquier opción (las específicas dependen de la
decisión):

### Positive consequences

- Por primera vez existe un documento que mide el placement en vez de asumirlo:
  la próxima discusión parte de la tabla, no de la memoria de cada agente.
- Las 10 filas MGR que dependen de este ADR (MGR-02/03/05/06/07/08/09/14/17/23)
  dejan de re-litigar la frontera en cada una.
- El ADR hace visible que la «regla core/server» heredada no tiene documento de
  evidencia: quien la cite ahora sabe qué hay detrás.

### Negative consequences

- Mientras el ADR esté `proposed`, el programa MGR sigue sin regla escrita: es
  un documento más, no un gate.
- Un ADR de 200 líneas sobre placement puede leerse como decisión cuando no lo
  es; el banner y la §Decision outcome entre corchetes son la mitigación.
- Mide símbolos por fichero (`rg -l`), no lógica: `quarantine` en el core es WAL
  salvage, no cuarentena semántica. La tabla sobre-cuenta algunas celdas a
  propósito (mejor una lista completa que una curada a ojo).

## Verification

```bash
node scripts/docs/check-links.mjs      # exit 0
node scripts/docs/check-docs.mjs       # exit 0
pwsh scripts/validate-docs-coverage.ps1 # exit 0, 0 gaps
# this ADR is proposed, not accepted:
rg -n '^status: proposed$' docs/dev/architecture/adr/ADR-0070-governance-placement.md   # 1
# the evidence table is reproducible:
cargo tree -p vantadb --no-default-features --depth 1   # no vanta-memory
```

## References

- Research con toda la evidencia y comandos: [docs/dev/research/mgr-01-governance-placement.md](../../research/mgr-01-governance-placement.md)
- Task file: [docs/dev/tasks/MGR-01.md](../../tasks/complete/MGR-01.md)
- [ADR-0063](./ADR-0063-host-wiring-home-vanta-memory.md) — precedente de mover superficie de host a memoria y el ciclo documentado (`:98-100`).
- [ADR-0054](./ADR-0054-scheduler-host-vantadb-server.md) — constraint 3: el core no aloja el pipeline (`:53-56`).
- [ADR-0057](./ADR-0057-encryption-at-rest.md) — registry de claves en el core, «One hierarchy, not two» (`:229`).
- [ADR-0029](./ADR-0029-vanta-memory-context-engine.md) — `vanta-memory` como context engine (LLM-driven, host-neutral).
- `docs/dev/tasks/closed/INV-011.md` · `.opencode/rules/server-mcp.md` · `Cargo.toml` · `vantadb-mcp/Cargo.toml` · `vantadb-server/Cargo.toml`
