---
title: "Las 8 dimensiones de la memoria: marco de gobernanza (vista de producto)"
kind: research
status: active
description: "Las 8 dimensiones de la memoria agéntica como marco de producto: qué pregunta responde cada una, qué falla sin gobernanza y qué promete VantaDB. Síntesis de las páginas de Notion; la implementación medida vive en MGR-03 y el placement entre crates en ADR-0070"
tags: [vantadb, memory, governance, dimensions]
---

# Las 8 dimensiones de la memoria: marco de gobernanza (vista de producto)

> **Origen:** hub de Notion [Las 8 dimensiones de la memoria](https://app.notion.com/p/3dbd044597568155b405ef6f2e0dbc50), sus ocho subpáginas y §3 de [Problema](https://app.notion.com/p/3d4d044597568051bbe6cbb8a876e7b7).
>
> **Naturaleza:** vista de producto/problema. Explica qué es cada dimensión y qué fallo cubre; **no** re-mide implementación. La vista técnica medida (D1-D8 en las tres casas, precedencia y fallo parcial) está en [MGR-03](./mgr-03-governance-dimensions.md); el placement entre crates, en [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) (`status: proposed`).
>
> Los claims de implementación de este documento proceden de las páginas fuente de Notion y no se han re-verificado contra `HEAD`.

## §0 El marco

La memoria de un agente autónomo de código no es un buffer vectorial plano ni una lista desestructurada de mensajes: es un sistema cognitivo multicapa. Las ocho dimensiones son **ortogonales e interdependientes**: cada una responde a una pregunta distinta y ninguna sustituye a otra.

| # | Dimensión | Capa | La pregunta que responde |
|---|---|---|---|
| D1 | Trabajo | L0 | ¿Qué tiene «en mente» el agente ahora mismo? |
| D2 | Episódica | L1 | ¿Qué ocurrió, cuándo y en qué orden? |
| D3 | Semántica | L2 | ¿Qué conocimiento reutilizable trasciende esta tarea? |
| D4 | Procedimental | L3 | ¿Cómo debe actuar, no qué sabe? |
| D5 | Temporal (bitemporal) | Ortogonal | ¿Cuándo fue verdad y cuándo lo supimos? |
| D6 | Confianza (procedencia) | Ortogonal | ¿De dónde viene y cuánto vale este hecho? |
| D7 | Identidad (entidades) | Ortogonal | ¿Es la misma entidad bajo otro nombre? |
| D8 | Meta-memoria | Gobernanza | ¿Sabe el agente lo que sabe y lo que le falta? |

## §1 Las ocho dimensiones

Cada ficha sigue el mismo patrón: qué es, característica clave, fallo típico y qué promete VantaDB a nivel de producto. La evidencia de código, latencias y dueños por dimensión está en [MGR-03](./mgr-03-governance-dimensions.md).

### D1 · Memoria de trabajo (L0)

Es la información disponible **durante la ejecución actual**: instrucciones de sistema, herramientas de la sesión, mensajes recientes, resultados intermedios y estado inmediato de la tarea.

- **Característica clave:** rápida y útil, pero **volátil**. Al terminar la sesión o llenarse el contexto, parte de esa información desaparece o debe comprimirse en un resumen.
- **Fallo típico:** el agente se interrumpe a mitad de una operación y, al retomarla, no recuerda en qué paso quedó ni qué resultados parciales ya tenía (*Lost in the Middle* y pérdida por compactación no gobernada).
- **Qué promete VantaDB:** una memoria de trabajo respaldada por el motor, con compactación que conserva hechos, tareas pendientes y decisiones, y checkpoints que permiten reanudar la sesión sin recalcular.

Fuente: [1. Memoria de Trabajo](https://app.notion.com/p/3dbd0445975681acb4e6d24d90e67160).

### D2 · Memoria episódica (L1)

Registra **acontecimientos y secuencias de ejecución**: qué ocurrió, cuándo y en qué orden. Es el historial narrativo del agente: tareas, herramientas usadas, errores y cómo se resolvieron, decisiones y su contexto, y el punto donde quedó una operación interrumpida.

- **Característica clave:** permite **reconstruir el estado de una tarea y continuarla** tras una interrupción. Sin ella, cada sesión empieza de cero aunque el agente ya haya trabajado en el proyecto.
- **Fallo típico:** retomar un proyecto dos días después sin recordar la arquitectura elegida, los bugs corregidos ni las decisiones previas; o auto-envenenarse al ingerir eventos duplicados y ruido no filtrado.
- **Qué promete VantaDB:** una puerta de deduplicación Pre-LLM de microsegundos antes de almacenar, con bandas de similitud que distinguen duplicado (refuerzo), corrección (supersesión) y novedad (alta), de modo que el historial no se contamine.

Fuente: [2. Memoria Episódica](https://app.notion.com/p/3dbd0445975681a984a3d5a463881a38).

### D3 · Memoria semántica (L2)

Conserva **conocimiento reutilizable** que trasciende tareas y sesiones: documentación, patrones validados, preferencias del usuario, decisiones de arquitectura, entidades y relaciones, y hechos persistentes del proyecto.

- **Característica clave:** su utilidad depende de **recuperar lo relevante sin mezclarlo con datos obsoletos, duplicados o irrelevantes**. Mal gobernada, se convierte en ruido que diluye la señal.
- **Fallo típico:** recuperar una versión antigua de una API porque es semánticamente similar a la consulta, aunque el proyecto ya migró (deriva semántica por falta de grafo y reemplazo).
- **Qué promete VantaDB:** recuperación híbrida grafo-vectorial que combina señal densa, léxica y relacional, y un filtro bitemporal que excluye lo reemplazado o expirado antes de entregarlo al agente.

Fuente: [3. Memoria Semántica](https://app.notion.com/p/3dbd044597568126a32ec1b5019de680).

### D4 · Memoria procedimental (L3)

Representa **la manera de actuar**: flujos de trabajo, reglas de ejecución y habilidades reutilizables. Incluye cómo orquestar herramientas, reglas obligatorias, procesos del equipo, secuencias deterministas y playbooks aprendidos de resoluciones (bug → fix).

- **Característica clave:** determina el **comportamiento**, no solo el conocimiento. Bien diseñada, el agente actúa de forma consistente con las expectativas del equipo.
- **Fallo típico:** ignorar convenciones (no escribir tests, commits desordenados, repetir bugs ya resueltos) porque nunca internalizó los flujos como reglas procedimentales compiladas.
- **Qué promete VantaDB:** un almacén versionado de habilidades con control de concurrencia optimista, para que dos agentes no se sobreescriban en silencio, y playbooks indexados para sesiones futuras.

Fuente: [4. Memoria Procedimental](https://app.notion.com/p/3dbd04459756816fbebcf3ff6c7b7f6e).

### D5 · Memoria temporal (bitemporal)

Modela **el tiempo como dimensión estructurada**. Distingue dos ejes ortogonales por hecho: **tiempo de validez** (cuándo fue verdad en el mundo) y **tiempo de transacción** (cuándo el sistema lo registró).

- **Característica clave:** permite consultas de *time-travel* («¿qué creíamos y considerábamos vigente el 15 de marzo?») y auditar decisiones pasadas reconstruyendo qué información estaba disponible entonces.
- **Fallo típico:** no poder explicar una decisión de hace dos semanas por falta de registro de vigencia; o peor, sobreescribir información antigua sin preservar el historial.
- **Qué promete VantaDB:** bitemporalidad nativa de primera clase con intervalos cerrado-abiertos, consultas `AS OF` / `valid_window` e invalidación no destructiva (`supersede`) que conserva trazabilidad forense.

Fuente: [5. Memoria Temporal (Bitemporal)](https://app.notion.com/p/3dbd0445975681a0968be64ea755059e).

### D6 · Memoria de confianza (procedencia)

Codifica **fuente, origen y certeza** de cada hecho: quién lo dijo, con qué confianza calibrada, si es *asserted* (afirmado) o *derived* (inferido) y su linaje de derivación.

- **Característica clave:** una **jerarquía de confianza determinista** donde lo afirmado por el usuario prevalece de inmediato sobre lo inferido en caso de conflicto.
- **Fallo típico:** recuperar una afirmación que el propio agente alucinó en una sesión anterior y tratarla como hecho confirmado porque tiene la misma autoridad que una instrucción del usuario (auto-envenenamiento).
- **Qué promete VantaDB:** procedencia W3C PROV, confianza calibrada con refuerzo por uso y decaimiento por desuso, linaje `derived_from` y un log de auditoría encadenado que soporta los requisitos de trazabilidad del EU AI Act (Art. 12/50) y certificados de purga para el derecho al olvido.

Fuente: [6. Memoria de Confianza (Procedencia)](https://app.notion.com/p/3dbd0445975681a8b469dfea8810bc5d).

### D7 · Memoria de identidad (entidades)

Mantiene la **coherencia de referencias a entidades** a través de sesiones, documentos, agentes y cambios temporales: alias léxicos, fusión de duplicados con múltiples señales, grafos de referencias cruzadas y capacidad de revertir fusiones erróneas conservando linaje.

- **Característica clave:** permite **seguir el hilo de conversaciones sobre entidades concretas** aunque aparezcan con nombres, abreviaturas o formas distintas.
- **Fallo típico:** crear dos perfiles para «Acme Corp» y «Acme Corporation» sin poder consolidar la información del mismo cliente; o tratar a la misma persona o repositorio como dos entidades y dividir el conocimiento.
- **Qué promete VantaDB:** resolución de entidades con blocking, matching estadístico más embeddings y fusión **reversible**: una fusión errónea se deshace conservando el linaje de los registros originales.

Fuente: [7. Memoria de Identidad (Entidades)](https://app.notion.com/p/3dbd0445975681289259c323d021376c).

### D8 · Meta-memoria

Es la **autoconciencia y el control reflexivo** del agente, formalizada sobre el modelo de Nelson y Narens: un meta-nivel que monitorea completitud del conocimiento, latencia esperada, cobertura y certidumbre antes de ejecutar llamadas costosas, y un nivel-objeto que adapta estrategias de búsqueda y parámetros.

- **Qué aporta:** estimación de coste y selectividad en memoria (sin escanear disco), elección adaptativa de estrategia de filtrado, auto-ajuste de parámetros de búsqueda vectorial, transición de índice al crecer el corpus, detección de **brechas de conocimiento** (no responder alucinando cuando la cobertura es baja) e introspección por CLI.
- **Por qué importa:** sin esta dimensión el agente no distingue «no lo sé» de «lo recuperé mal» y gasta presupuesto de cómputo en búsquedas que no pueden responder la pregunta.

Fuente: [8. Meta-Memoria](https://app.notion.com/p/3dbd04459756817cb8cdf96adbb14f94).

## §2 Cómo cooperan en una operación

El hub de las 8 dimensiones describe un ciclo único: D1 mantiene el estado en vuelo; D2 registra el evento con timestamping estricto y filtra duplicados; D3 aporta hechos consolidados con recuperación híbrida; D4 guía el comportamiento con skills y playbooks versionados; D5 aplica *time-slicing* bitemporal para consultas `AS OF`; D6 verifica procedencia y calibración; D7 desambigua menciones; D8 evalúa confiabilidad y auto-ajusta parámetros físicos.

La **precedencia real** entre esas etapas y qué ocurre si una falla no está escrita en el hub: MGR-03 la midió desde el orden de branches de `put`/`search` y la documenta en su §2-§3. Este documento no la repite.

Fuente: [Las 8 dimensiones de la memoria §2](https://app.notion.com/p/3dbd044597568155b405ef6f2e0dbc50).

## §3 Las ocho dimensiones según «Problema»

El documento [Problema](https://app.notion.com/p/3d4d044597568051bbe6cbb8a876e7b7) plantea las mismas ocho dimensiones desde el problema, no desde la solución: «La memoria de un agente autónomo no es una única colección monolítica de vectores. Está compuesta por ocho dimensiones complementarias que deben coexistir». Su lista (trabajo, episódica, semántica, procedimental, temporal bitemporal, confianza y procedencia, identidad y resolución de entidades, meta-memoria) es 1:1 con §1 de este documento; allí se describen en clave de qué falta cuando no existen, aquí en clave de qué es cada una y qué fallo cubre.

## §4 Fuentes

| ID de Notion | Título | URL |
|---|---|---|
| `3dbd044597568155b405ef6f2e0dbc50` | Las 8 dimensiones de la memoria (hub) | https://app.notion.com/p/3dbd044597568155b405ef6f2e0dbc50 |
| `3dbd0445975681acb4e6d24d90e67160` | 1. Memoria de Trabajo | https://app.notion.com/p/3dbd0445975681acb4e6d24d90e67160 |
| `3dbd0445975681a984a3d5a463881a38` | 2. Memoria Episódica | https://app.notion.com/p/3dbd0445975681a984a3d5a463881a38 |
| `3dbd044597568126a32ec1b5019de680` | 3. Memoria Semántica | https://app.notion.com/p/3dbd044597568126a32ec1b5019de680 |
| `3dbd04459756816fbebcf3ff6c7b7f6e` | 4. Memoria Procedimental | https://app.notion.com/p/3dbd04459756816fbebcf3ff6c7b7f6e |
| `3dbd0445975681a0968be64ea755059e` | 5. Memoria Temporal (Bitemporal) | https://app.notion.com/p/3dbd0445975681a0968be64ea755059e |
| `3dbd0445975681a8b469dfea8810bc5d` | 6. Memoria de Confianza (Procedencia) | https://app.notion.com/p/3dbd0445975681a8b469dfea8810bc5d |
| `3dbd0445975681289259c323d021376c` | 7. Memoria de Identidad (Entidades) | https://app.notion.com/p/3dbd0445975681289259c323d021376c |
| `3dbd04459756817cb8cdf96adbb14f94` | 8. Meta-Memoria | https://app.notion.com/p/3dbd04459756817cb8cdf96adbb14f94 |
| `3d4d044597568051bbe6cbb8a876e7b7` | Problema (§3) | https://app.notion.com/p/3d4d044597568051bbe6cbb8a876e7b7 |

## §5 Documentos hermanos

- [MGR-03 — Las 8 dimensiones en una operación](./mgr-03-governance-dimensions.md): implementación medida, precedencia y fallo parcial.
- [ADR-0070 — Placement de la gobernanza de memoria](../architecture/adr/ADR-0070-governance-placement.md): qué vive en el core, en `vanta-memory` y en MCP/server.
- [Gobernanza de memoria: fallos críticos](./gobernanza-fallos-criticos.md): los cuatro fallos de una memoria no gobernada y sus mitigaciones.
