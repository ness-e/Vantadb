---
title: "Gobernanza de memoria: los cuatro fallos críticos y sus mitigaciones"
kind: research
status: active
description: "Los cuatro fallos de una memoria no gobernada según Problema §4 (autoenvenenamiento, recuperación obsoleta, deriva por resúmenes, inyección indirecta) y lo que Propuesta declara para mitigarlos: capas L1/L2/L3, FastGate Pre-LLM, bitemporalidad y procedencia. Vista de producto; la medición técnica vive en MGR-03"
tags: [vantadb, memory, governance, security]
---

# Gobernanza de memoria: los cuatro fallos críticos y sus mitigaciones

> **Origen:** §4 de [Problema](https://app.notion.com/p/3d4d044597568051bbe6cbb8a876e7b7) (los cuatro fallos) y [Propuesta](https://app.notion.com/p/3d4d0445975680cf9b5ecde4dd944c7c) (las mitigaciones declaradas).
>
> **Naturaleza:** vista de producto/problema. Cada fallo se describe tal como lo formula la fuente y, separado, lo que la propuesta declara hacer al respecto. **No** re-mide código: la implementación medida por dimensión está en [MGR-03](./mgr-03-governance-dimensions.md) y el placement en [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md).
>
> Los claims de implementación proceden de las páginas de Notion y no se han re-verificado contra `HEAD`.

## §0 La tesis

Problema lo plantea así: «Implementar persistencia sin una capa formal de gobernanza introduce riesgos severos para los agentes». Y añade el caso intermedio, que es el más peligroso: cuando la capa existe pero **sin controles adecuados**, el agente puede recuperar información desactualizada, duplicada, irrelevante o incorrecta y, «en el peor de los casos, convertir errores puntuales en conocimiento validado que persiste y se propaga».

Los cuatro fallos siguientes son las formas concretas de esa propagación.

## §1 Fallo A · Autoenvenenamiento (memory poisoning)

**Qué es.** El agente alucina o genera un dato erróneo en una sesión, lo persiste en su base sin clasificar y, en sesiones futuras, lo recupera con estatus de «hecho fáctico indiscutible».

**Por qué es grave.** La fuente cita *AgentPoison* (NeurIPS 2024) y *MINJA* (NeurIPS 2025): una ratio de envenenamiento inferior al **0,1 %** basta para forzar puertas traseras persistentes con más del **80 %** de efectividad. El coste de entrada es mínimo; el de limpieza, alto.

**Qué declara Propuesta.**
- **L1** captura en un log append-only con hash inmutable: fidelidad de lo ocurrido, no promoción automática a verdad.
- **L2** consolida de forma asíncrona (*Dream Run*): extracción de hechos atómicos, deduplicación semántica y marcado bitemporal.
- **L3** guarda reglas y directivas estables con **máxima prioridad y protección contra sobreescritura**.
- La dimensión de **procedencia** distingue lo *asserted* (usuario) de lo *derived* (inferencia): en un conflicto, lo afirmado prevalece sobre lo derivado o inferido.
- **FastGate Pre-LLM** evalúa la entrada antes de almacenarla o de gastar una llamada al modelo.

## §2 Fallo B · Recuperación de información obsoleta

**Qué es.** Las bases vectoriales estándar ordenan exclusivamente por distancia coseno. Si un usuario migró de PostgreSQL a SQLite hace seis meses, el vector store recupera **ambos** fragmentos por similitud léxico-semántica e induce al agente a programar contra la tecnología descartada.

**Qué declara Propuesta.**
- Filtro **bitemporal** (`AS OF`) que descarta lo marcado como *superseded* o lo que no estaba vigente en el instante consultado.
- Marcado nativo `valid_time` vs `transaction_time`: la corrección invalida el hecho viejo sin borrarlo.

La tabla de ámbitos de Problema (§5) añade, para «Vigencia y Obsolescencia», la garantía de TTL, expiración y reemplazo por supersesión.

## §3 Fallo C · Deriva semántica y procedimental por resúmenes recursivos

**Qué es.** Sistemas ingenuos que comprimen historiales antiguos resumiéndolos repetidamente pierden condiciones de borde, causas de descarte y matices técnicos, «transformando buenas prácticas en instrucciones truncadas».

**Qué declara Propuesta.**
- La consolidación ocurre en **L2** con extracción de hechos atómicos y **grafo causal de dependencias** entre entidades y decisiones.
- El historial se captura en **L1** (append-only, hash inmutable, TTL configurable) y el eje bitemporal conserva la validez y el momento de registro de cada hecho, de modo que una decisión pasada se puede reconstruir aunque el resumen actual la omita.
- **L3** protege las reglas estables frente a la sobreescritura.

La propuesta no formula un control específico anti-deriva por resúmenes más allá de esa preservación por capas; conviene tratarlo como pregunta abierta para el owner.

## §4 Fallo D · Inyección indirecta de prompts

**Qué es.** Contenido no confiable procesado por el agente (páginas web, respuestas de APIs externas) que incluya instrucciones maliciosas puede quedar incrustado **permanentemente** en la memoria local y reactivarse en sesiones posteriores con privilegios de ejecución.

**Qué declara Propuesta.**
- **Filtros de inyección indirecta** en la capa cognitiva (`vanta-memory`), junto a la compuerta FastGate.
- Registro con **procedencia** por entrada: distinguir qué vino del usuario, de una herramienta o de una inferencia es lo que permite no tratar igual todo lo que entra.
- Aislamiento por **namespaces** y políticas anti-envenenamiento como garantía del ámbito «Superficie de Ataque» en la tabla de los diez ámbitos de Problema (§5).

## §5 El modelo de gobernanza que las mitiga

Propuesta organiza la defensa en tres capas con cadencias distintas:

| Capa | Qué captura | Función frente a los fallos |
|---|---|---|
| **L1 · Episódica** | Prompts, respuestas y ejecuciones de herramientas en log append-only con hash inmutable; TTL por sesión | Preserva el hecho bruto y su orden; no lo promueve a verdad |
| **L2 · Semántica y escenas** | Hechos atómicos, grafo causal, deduplicación y alias; marcado `valid_at` vs `transaction_time` | Consolida sin perder el linaje; permite invalidar sin borrar |
| **L3 · Procedimental y persona** | Reglas estables, directivas, skills probadas y lecciones aprendidas | Máxima prioridad; protegida contra sobreescritura |

Sobre esas capas, el pipeline de recuperación de Propuesta §3 encadena: FastGate Pre-LLM (¿hace falta memoria para esta consulta?), BM25 (identificadores exactos), HNSW (similitud semántica), fusión RRF (ranking normalizado) y filtro bitemporal final (descarta obsoleto y no vigente).

## §6 Lo que queda abierto

- Los cuatro fallos se mitigan por **combinación** de capas, no por un único control; ninguna página promete un mecanismo aislado que los cierre todos.
- La efectividad real de esas mitigaciones no se deduce de la propuesta: es exactamente lo que MGR-03 mide en el código de `HEAD` y lo que el placement de ADR-0070 ordena entre crates.
- La deriva por resúmenes (§3) es el fallo para el que las fuentes formulan menos controles específicos; una decisión explícita sobre compactación gobernada corresponde al owner.

## §7 Fuentes y relacionadas

| ID de Notion | Página | URL |
|---|---|---|
| `3d4d044597568051bbe6cbb8a876e7b7` | Problema (§4 fallos A-D, §5 ámbitos) | https://app.notion.com/p/3d4d044597568051bbe6cbb8a876e7b7 |
| `3d4d0445975680cf9b5ecde4dd944c7c` | Propuesta (§2 capas, §3 pipeline, §4 ecosistema) | https://app.notion.com/p/3d4d0445975680cf9b5ecde4dd944c7c |

Subpáginas relacionadas de Propuesta (se citan, no se copian):

- [Cómo Construir Benchmarks para VantaDB: Guía Completa 2026](https://app.notion.com/p/3d6d04459756801fad5fcf9d7560f915) (`3d6d04459756801fad5fcf9d7560f915`) — cómo se mide lo que aquí se promete.
- [Los 10 ámbitos afectados](https://app.notion.com/p/3dbd0445975681c6b800dbf7babbd2f6) (`3dbd0445975681c6b800dbf7babbd2f6`) — cada ámbito con su manifestación del fallo y su garantía.
- [Las 6 áreas del ciclo de vida](https://app.notion.com/p/3dbd044597568130b282d08c3fb83140) (`3dbd044597568130b282d08c3fb83140`) — conservar, recuperar, priorizar, actualizar, invalidar y auditar.

Documentos hermanos:

- [Las 8 dimensiones de la memoria: marco de gobernanza](./gobernanza-8-dimensiones.md) — qué dimensión responde a cada fallo.
- [MGR-03 — Las 8 dimensiones en una operación](./mgr-03-governance-dimensions.md) — implementación medida, precedencia y fallo parcial.
- [ADR-0070 — Placement de la gobernanza de memoria](../architecture/adr/ADR-0070-governance-placement.md) — qué vive en el core, en `vanta-memory` y en MCP/server.
