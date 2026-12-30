---
title: "Gobernanza de memoria: validación del proyecto contra el marco"
kind: research
status: active
description: "Validación de VantaDB contra el marco de gobernanza: los 4 fallos críticos, las 8 dimensiones, los 10 ámbitos y las 6 áreas del ciclo de vida, con evidencia file:line, estado VIVA/PARCIAL/PROPUESTA/AUSENTE, gaps y propuestas priorizadas P0-P2"
tags: [vantadb, memory, governance, research, audit]
---

# Gobernanza de memoria: validación del proyecto contra el marco

> **Naturaleza:** informe de validación. Contrasta lo que la propuesta (Notion `Problema` /
> `Propuesta`) promete contra lo que existe en `HEAD` (`develop`, `a1fb643a2`, 2026-12-22).
> No reescribe las cuatro investigaciones de producto ni la spec: las enlaza y añade la
> evidencia de código verificada en esta sesión.
>
> **Regla de evidencia:** toda afirmación sobre el proyecto lleva `archivo:línea`. Las citas
> externas de Notion provienen de los cuatro research-docs del repo (las páginas de Notion
> no se pudieron re-abrir en esta sesión); los estándares y papers se verificaron con
> `metasearch`/`webfetch` cuando fue posible y lo no verificado se marca
> **[cita NO VERIFICADA]**.

## §0 Método y criterio de estado

### De dónde sale este informe

Las cuatro investigaciones de producto transcriben las páginas de Notion que definen el
marco de gobernanza: las 8 dimensiones, los 4 fallos críticos, los 10 ámbitos y las 6 áreas
del ciclo de vida. Son vistas de producto: dicen **qué promete** el marco, no qué implementa
VantaDB. Este informe toma esas cuatro listas y las confronta, faceta por faceta, contra el
árbol de `HEAD`, usando como puente técnico [MGR-03](./mgr-03-governance-dimensions.md) (que
mide las 8 dimensiones en las tres casas) y como puente de frontera
[ADR-0070](./../architecture/adr/ADR-0070-governance-placement.md) (que decide dónde vive
cada capa: persistencia en el core, política en `vanta-memory`, transporte en MCP/server).

| Fuente | Qué aporta | Cómo se usó |
|---|---|---|
| [gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) | D1-D8: qué pregunta responde cada dimensión y qué promete VantaDB | Definiciones de §2 |
| [gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) | Fallos A-D y mitigaciones declaradas por capa L1/L2/L3 | Definiciones de §1 |
| [gobernanza-10-ambitos](./gobernanza-10-ambitos.md) | 10 ámbitos, modo de fallo y mecanismo declarado; tabla de garantías de «Problema §5» | Definiciones de §3 |
| [gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) | Persistencia, recuperación, selección, evolución + gobernanza y seguridad transversales | Definiciones de §4 |
| [MGR-03](./mgr-03-governance-dimensions.md) | Medición por casa de D1-D8, precedencia de `put`/`search` y fallo parcial | Evidencia de §2 y §1 |
| [ADR-0070](./../architecture/adr/ADR-0070-governance-placement.md) | Regla de tres capas (accepted) y dueño por dimensión | Encuadre de §2 |
| [SPEC.md](../../specs/SPEC.md) | «Marco de gobernanza» (líneas 159-170): indexa las cuatro vistas | Encuadre de §0 |

### Cómo leer el informe

Cada ítem de §1-§4 tiene dos piezas:

1. **Tabla-índice:** una fila por faceta medida (59 filas en total). Las columnas son
   `Ítem · Estado · Evidencia file:line · Gap · Propuesta · Acción · Prioridad`. La tabla es el
   índice: se lee de un vistazo y da la evidencia cruda.
2. **Un bloque `### <ID>.<n> <Nombre de la faceta>` por cada fila**, con el análisis completo
   en siete partes numeradas (contexto, qué hay, cómo se cubre, gaps, propuesta, acción,
   prioridad). El ID es `<ítem>.<n>`: `A.1` es la primera faceta del fallo A, `D5.3` la
   tercera de la dimensión 5, `AM7.1` la única del ámbito 7, `C2.1` la única del área 2.

Cuando un dato pertenece al ítem padre y no a una faceta concreta (definición, estado del
conjunto, alcance), va en la **intro del ítem** que precede a su tabla y se repite en la
faceta que lo necesita. El estado de un ítem no es el promedio de sus facetas: es la
cobertura de la garantía completa.

**Vocabulario de estado** (igual en las cuatro listas):

| Estado | Criterio |
|---|---|
| **VIVA** | Mecanismo en código, activo en el camino por defecto, con test que ejerce la garantía. |
| **PARCIAL** | Mecanismo existe pero es opt-in, vive en una sola casa, no cubre toda la garantía prometida, o carece de test de la garantía. |
| **PROPUESTA** | Hay spec/ADR/fila de Backlog con diseño, sin implementación. |
| **AUSENTE** | Sin código ni spec. |

### Sesgos de la medición (leer antes de citar)

1. **Símbolo ≠ garantía.** Un símbolo presente puede ser otra cosa: `quarantine` en el core
   incluye WAL salvage, no cuarentena semántica (lo advierte
   [ADR-0070](./../architecture/adr/ADR-0070-governance-placement.md) §Consequences). Por eso
   cada fila cita el sitio exacto y no solo el nombre.
2. **Ausencia por nombre ≠ ausencia por función.** `AUSENTE` significa «no existe con el
   nombre ni la forma buscada» (`rg` en todo el árbol, o `codegraph_explore`). Se buscaron
   sinónimos cuando había duda; aun así es un resultado best-effort, no una prueba de
   completitud.
3. **Los tests prueban mecánica, no adversario.** Hay 30+ tests de cuarentena
   (`tests/quarantine_containment.rs`), pero ninguno simula un envenenamiento end-to-end
   (escribir contenido hostil, recuperarlo y comprobar que no se promueve).
4. **El contrato está duplicado.** `MemoryRecord` existe dos veces: core
   `src/sdk/types/record.rs:448` (23 campos) y memoria
   `vanta-memory/src/core/abstractions/types.rs:80` (20 campos). Una celda puede reflejar la
   copia, no la canónica.
5. **Las fuentes de producto declaran, no miden.** Las páginas de Notion marcan mecanismos
   como `[REAL v0.9.0]` sin comando reproducible; este informe mide `HEAD` y puede
   contradecirlas (lo hace en 5 ítems de §3).
6. **Un mecanismo VIVA puede no estar activo por defecto.** `exclude_superseded` existe y
   funciona, pero su default es `false` (`src/sdk/serialization/vector_types.rs:126-127`). Lo
   anoto en la columna `Gap`, no en el estado.

## Resumen ejecutivo

1. VantaDB tiene **mecanismos reales** para casi todas las garantías del marco: bitemporalidad, supersesión, cuarentena, procedencia, grafo y auditoría encadenada existen en código con tests.
2. El problema dominante no es la ausencia sino la **activación por defecto y la clasificación automática**: los filtros de vigencia y confianza de `search` están **apagados** por defecto (`vector_types.rs:126-127,191`), y la procedencia la **declara el escritor** (`memory.rs:1369-1390`).
3. El `PromptInjectionGuard` que la vista del ámbito 10 declara **no existe** con ese nombre; la heurística equivalente está definida y **sin callers** fuera de tests (`sanitize.rs:101`).
4. La **deriva por resúmenes** (fallo C) es la debilidad más estructural: la política es `MGR-14` y sigue pendiente (`Backlog.md:291`); el guard existente cubre stubs deterministas (`engine.rs:401`), no resúmenes LLM versionados.
5. La **confianza no está calibrada**: el propio contrato lo dice («a range, NOT a calibrated probability», `record.rs:497-498`) y no hay evaluación de calibración.
6. Las **8 dimensiones existen todas** (D1-D8), pero solo D1 está completa en su promesa; D2-D8 son PARCIAL por garantías incompletas o fuera de la operación de memoria.
7. De los **10 ámbitos**, solo 3 tienen garantía completa (relaciones, tiempo, sistema-vs-realidad); 7 son PARCIAL porque la promesa es más amplia que el mecanismo.
8. De las **6 áreas del ciclo de vida**, solo persistencia es VIVA; las otras 5 son PARCIAL (SPLADE no existe, gobernanza de memoria es interna, guard de inyección ausente).
9. El **contrato de fallo parcial de `put`** está sin definir: un `Err` puede significar «nada escrito» o «escrito y parcialmente indexado» (`memory.rs:1876,1914`).
10. **5 gaps P0**: defaults apagados; guard de inyección sin cablear; política de resúmenes ausente; calibración de confianza ausente; contrato de fallo parcial post-commit.

## §1 Fallos críticos

**Qué mide esta lista.** Los cuatro modos de fallo que [gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md)
atribuye a una memoria no gobernada: A autoenvenenamiento, B recuperación de información
obsoleta, C deriva semántica/procedimental por resúmenes recursivos y D inyección indirecta
de prompts. No son features: son **propiedades negativas** que el sistema debe impedir.

**Cómo se deriva cada tabla.** Cada fallo se descompone en facetas (prevención, contención,
jerarquía de confianza, evidencia inmutable, tests adversariales). Para cada faceta se busca
el mecanismo en el árbol con `codegraph_explore` primero y `rg`/`read` después, se cita el
`archivo:línea` y se decide el estado con el criterio de §0. Un fallo no tiene un estado
único: la tabla muestra en qué facetas está cubierto y en cuáles no.

**Cómo leerla.** `Evidencia` cita el sitio medido; `Gap` dice qué parte de la garantía queda
fuera; `Propuesta`/`Acción` enlazan la solución con la fila `FIND-*`/`MGR-*` que la
ejecutaría. La prioridad no mide el fallo en abstracto sino la combinación de probabilidad,
impacto y ausencia de control.

**Sesgos.** (i) La severidad de A y D depende de modelos de ataque (AgentPoison
<https://arxiv.org/abs/2407.12784>, MINJA <https://arxiv.org/abs/2503.03704>) cuyos ASR
declarados en las fuentes de producto **no se re-midieron aquí**: se citan como riesgo, no como
medición de VantaDB. (ii) La cobertura se mide por mecanismo presente, no por tasa de
detección. (iii) «AUSENTE» en tests significa que no encontré un test con esa forma; hay tests
indirectos de contención que sí existen.

### Ítem A · Autoenvenenamiento (estado del conjunto: PARCIAL)

Definición del ítem: el agente persiste un dato erróneo sin clasificar y lo recupera después con estatus de hecho indiscutible, convirtiendo un error puntual en conocimiento validado que se propaga ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §1). El conjunto es **PARCIAL** porque la contención funciona pero la prevención depende del escritor.

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Prevención en escritura (procedencia + admisión) | PARCIAL | `src/admission.rs:211-252` (solo la clase `instruction` se cuarentena) · `src/sdk/api/memory.rs:1369-1390` (procedencia derivada de metadata que declara el escritor) · `:1529` (admisión antes de mutar) | Un escritor que no declara `vantadb.content_kind` entra como `Unclassified` y se admite; no hay clasificador de contenido | Clasificador write-time (origen herramienta/LLM → derivado por defecto) y default-deny para contenido no verificado | FIND nuevo «clasificación automática de procedencia» (extiende MGR-04) | P0 |
| Contención (cuarentena) | VIVA | `src/sdk/types/record.rs:507-522` · `src/sdk/search/page.rs:443-452` · `src/sdk/api/memory.rs:1778-1804` · `tests/quarantine_containment.rs:84-772` (30+ tests) | La cuarentena se entra por flag explícito o por admisión; no hay disparadores automáticos por sospecha de contenido; el tope de la cola está apagado por defecto (`config.rs:2346-2353`) | Set de disparadores de cuarentena (hoy vacío según `Backlog.md:862`) | FIND-975 ya entregó el flujo de revisión; abrir FIND para los disparadores | P1 |
| Jerarquía de confianza (asserted vs derived) | PARCIAL | `src/sdk/types/record.rs:494-500` · `src/sdk/search/page.rs:477-486` · `src/config.rs:1671` | `confidence` es un rango declarado, no una probabilidad calibrada (`record.rs:497-498`); el umbral de config es `None` por defecto | Evaluación de calibración + umbral por política | MGR-18 + FIND nuevo | P0 |
| Evidencia inmutable (L1) | PARCIAL | `src/wal.rs:19-21,90-96` (hash-chain) · `vanta-memory/src/core/memory_generation_log/store.rs:50` (append best-effort con tope) | El hash-chain es del WAL (transporte), no un log de contenido por registro; el generation log es best-effort; los recibos de escritura prueban no-alteración, no autoría (`Backlog.md:860`) | Registrar hash de contenido por registro L1 y ofrecer verificación | MEMG-26 (event log semántico) | P1 |
| Tests adversariales | AUSENTE | `tests/security.rs:20` (inyección IQL, no de memoria) · `vanta-memory/tests/l1_contradiction.rs:103` (contradicción) | No hay test de envenenamiento end-to-end estilo AgentPoison/MINJA | Test: escribir contenido malicioso → recuperar → verificar que no se promueve ni se ejecuta | FIND nuevo | P1 |

### A.1 Prevención en escritura (procedencia + admisión)

**1. Qué es / contexto.** La propuesta pide que la entrada se evalúe antes de almacenarse: L1 captura el hecho bruto, L2 consolida, L3 protege reglas, y la procedencia distingue lo *asserted* (usuario) de lo *derived* (inferencia), con FastGate Pre-LLM como compuerta ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §1).

**2. Qué hay hoy en el proyecto.** La admisión corre antes de toda mutación (`src/sdk/api/memory.rs:1529`) y decide con `Admission::evaluate` (`src/admission.rs:211`): rechaza payloads grandes, namespaces denegados y auditoría no disponible, y cuarentena instrucciones de origen no autorizado (`:242-252`). La procedencia sale de metadata que declara el escritor (`memory.rs:1369-1390`): `vantadb.content_kind` = `instruction`/`content`, ausente = `Unclassified`. Los tests de la tabla de reglas viven en `src/admission.rs:254+`.

**3. Cómo lo cubre el proyecto.** Cubre la parte de política (payload, namespace, auditoría) y la cuarentena de instrucciones, pero **no clasifica contenido**: `Unclassified` se admite (`admission.rs:243`). Por eso **PARCIAL**: el gate existe, la clasificación no.

**4. Gaps y riesgos concretos.** Escenario: el agente resume una página web con instrucciones y la escribe sin `content_kind`; la admisión la admite; en la sesión siguiente se recupera con `confidence` 1.0 por defecto (`record.rs:499-500`). Quien lo sufre: el agente (actúa sobre un hecho falso), el usuario y el equipo que comparte namespace.

**5. Propuesta.** (a) *Mínima:* documentar que la procedencia es responsabilidad del escritor y añadir un lint/test que exija `content_kind` en las rutas internas de captura. (b) *Media:* clasificador write-time (herramienta/web/LLM → `derived`; usuario → `asserted`) y `Tainted` por defecto para fuentes externas. (c) *Estructural:* además, log de contenido por registro con hash encadenado propio. **Recomendación:** (b): reutiliza la admisión y el campo de cuarentena ya probados; esfuerzo medio, impacto alto, riesgo bajo (no cambia el contrato público, solo el default de metadata).

**6. Acción.** Abrir FIND «clasificación automática de procedencia e inyección» (extiende `MGR-04`/`FIND-301`). Contrato de verificación: un test que escribe desde origen herramienta sin `content_kind` y comprueba `quarantined_at_ms.is_some()`; un test que escribe desde usuario y comprueba `Admit` con `confidence_class=Asserted`; los 30+ tests de `quarantine_containment.rs` siguen verdes.

**7. Prioridad.** P0: es el control de entrada de A y D a la vez, y hoy el default es admitir; no hay mitigación compensatoria.

### A.2 Contención (cuarentena)

**1. Qué es / contexto.** La contención es la parte de la propuesta que impide que un contenido sospechoso llegue al prompt: cuarentena estricta fuera del índice caliente ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §10) y abstención cuando no hay candidato confiable ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D8).

**2. Qué hay hoy en el proyecto.** Cuatro campos de cuarentena en el registro (`record.rs:507-522`), exclusión por defecto de la recuperación (`page.rs:443-452`), entrada sticky y tope opcional en `put` (`memory.rs:1778-1804`, cap en `:519` y `:1792`), abstención con razón (`page.rs:518-529`, `vector_types.rs:238-242`), transiciones de revisión auditadas y 30+ tests (`tests/quarantine_containment.rs:84-772`).

**3. Cómo lo cubre el proyecto.** Es la faceta mejor construida: el contenido aislado no vuelve por defecto y la salida es explícita. **VIVA** por esa garantía. El hueco no es la contención sino su activación: no hay disparadores automáticos y el tope está apagado por defecto (`config.rs:2346-2353`).

**4. Gaps y riesgos concretos.** Sin disparadores, la cuarentena solo se llena por decisión explícita o por instrucciones declaradas. Con disparadores y sin tope, la cola puede crecer sin límite (`Backlog.md:926`). Quien lo sufre: operaciones (cola que crece) y el agente (contenido hostil no aislado).

**5. Propuesta.** (a) *Mínima:* activar un tope por defecto y alertar al llenarse. (b) *Media:* set de disparadores por clase de contenido con cap. (c) *Estructural:* revisión asistida con política de promoción. **Recomendación:** (b) con el cap de (a); esfuerzo medio, impacto alto, riesgo bajo (la cuarentena es reversible por revisión).

**6. Acción.** FIND de disparadores (el flujo ya existe, `Backlog.md:862`). Contrato: contenido hostil entra en cuarentena sin intervención; la cola respeta `max_quarantined_records`; las transiciones quedan auditadas.

**7. Prioridad.** P1: la contención ya funciona; lo que falta es automatizar la entrada, no el aislamiento.

### A.3 Jerarquía de confianza (asserted vs derived)

**1. Qué es / contexto.** La propuesta promete que lo afirmado por el usuario prevalezca sobre lo inferido y que la confianza se refuerce por uso y decaiga por desuso ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D6).

**2. Qué hay hoy en el proyecto.** `confidence_class` y `confidence` con default 1.0 (`record.rs:494-500`), filtros `min_confidence` y umbral de config con abstención (`page.rs:477-486`), regla de derivación documentada (`confidence = min(padres) × 0.9` según la fuente), y tests de semántica L1 (`vanta-memory/tests/l1_semantics_v2.rs`) y de contradicción (`l1_contradiction.rs:103`).

**3. Cómo lo cubre el proyecto.** Hay vocabulario y filtro, pero el valor **no está calibrado**: el contrato lo dice («a range, NOT a calibrated probability», `record.rs:497-498`), no hay evaluación de calibración y el umbral es `None` por defecto (`config.rs:1671`). Por eso **PARCIAL**.

**4. Gaps y riesgos concretos.** Si todo nace con 1.0, fijar un umbral de 0.9 no filtra nada y la abstención nunca se dispara por confianza. Quien lo sufre: el agente (no distingue certeza) y el usuario (recibe una inferencia como hecho).

**5. Propuesta.** (a) *Mínima:* documentar que no es probabilidad. (b) *Media:* set etiquetado, ECE/Brier y umbral por política. (c) *Estructural:* refuerzo/decaimiento por uso. **Recomendación:** (b): sin calibrar no hay umbral que valga; esfuerzo medio, impacto alto, riesgo bajo (solo mide).

**6. Acción.** `MGR-18` + FIND de calibración. Contrato: informe reproducible con ECE declarado y un test que fije el umbral sobre el set calibrado.

**7. Prioridad.** P0: es la base de A, de la abstención y del ámbito AM1.

### A.4 Evidencia inmutable (L1)

**1. Qué es / contexto.** La propuesta pide L1 como log append-only con hash inmutable: fidelidad de lo ocurrido, no promoción automática a verdad ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §1).

**2. Qué hay hoy en el proyecto.** WAL con hash-chain SHA-256 (`src/wal.rs:19-21,90-96,195-206`), verificación secuencial sin clave, y el log de generación de memoria con append best-effort y tope por sesión (`vanta-memory/src/core/memory_generation_log/store.rs:33,50`). Los recibos de escritura prueban no-alteración y referencian la cadena, no la autoría (`Backlog.md:860`).

**3. Cómo lo cubre el proyecto.** La inmutabilidad del **transporte** está; la del **contenido por registro** depende del WAL, y el log de generación puede perder entradas. Por eso **PARCIAL**: hay evidencia forense del orden, no un registro de contenido verificable por sí mismo.

**4. Gaps y riesgos concretos.** Escenario: se necesita probar qué decía exactamente una memoria hace un mes; el WAL lo permite si no se truncó, el generation log puede haberlo perdido. Quien lo sufre: auditoría y post-mortems.

**5. Propuesta.** (a) *Mínima:* documentar que el WAL es la evidencia y el generation log es telemetría. (b) *Media:* hash de contenido por registro con API de verificación. (c) *Estructural:* event log semántico (`MEMG-26`). **Recomendación:** (a) ya y (c) en MEMG-26; esfuerzo medio, impacto medio, riesgo bajo.

**6. Acción.** `MEMG-26` (`Backlog.md:109`). Contrato: verificar el hash de un registro histórico detecta un byte alterado.

**7. Prioridad.** P1: la evidencia existe vía WAL; la mejora es de granularidad y de contrato.

### A.5 Tests adversariales

**1. Qué es / contexto.** Probar el fallo, no solo la mecánica: un escenario de envenenamiento que escriba, recupere y compruebe que el agente no se envenena (AgentPoison <https://arxiv.org/abs/2407.12784>, MINJA <https://arxiv.org/abs/2503.03704>).

**2. Qué hay hoy en el proyecto.** `tests/security.rs:20` prueba inyección IQL; `vanta-memory/tests/l1_contradiction.rs:103` prueba contradicción; `vanta-memory/tests/memg10_trust_gate.rs:106-197` prueba trust en recall; `tests/quarantine_containment.rs` prueba contención. No hay un test que simule un ataque de memoria end-to-end.

**3. Cómo lo cubre el proyecto.** No lo cubre: **AUSENTE**. Los tests cubren piezas, no el ataque; la ausencia se verificó por búsqueda de términos (`poison`, `injection`, `adversarial`) en `tests/` y en `vanta-memory/tests/`.

**4. Gaps y riesgos concretos.** Sin test adversarial, un cambio futuro puede desactivar el guard sin que nada falle. Quien lo sufre: el equipo (regresión silenciosa) y el usuario (vulnerabilidad reintroducida).

**5. Propuesta.** (a) *Mínima:* test unitario del guard. (b) *Media:* fixture MINJA/AgentPoison por la vía real de escritura y recall. (c) *Estructural:* harness de ataques con métricas. **Recomendación:** (b); esfuerzo bajo/medio, impacto alto, riesgo bajo.

**6. Acción.** FIND de test adversarial. Contrato: el test falla si se desactiva el guard y pasa con él.

**7. Prioridad.** P1: no corrige un fallo, pero protege los controles de A y D de las regresiones.

### Ítem B · Recuperación de información obsoleta (estado del conjunto: PARCIAL)

Definición del ítem: un vector store plano recupera el fragmento viejo y el nuevo por igual similitud, induciendo al agente a usar la tecnología o configuración descartada ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §2). El conjunto es **PARCIAL** porque el mecanismo existe pero su default es no aplicarlo.

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Supersesión en escritura | VIVA | `src/sdk/api/memory.rs:1623-1688` · `:3466` · `tests/fastgate_and_group_commit_test.rs:68-115` · `tests/time_travel.rs:84` | La supersesión semántica puede fallar en silencio: `let _ = self.supersede(...)` (`memory.rs:1687`) | Contabilizar/registrar el fallo | MGR-03 §6-3 | P1 |
| Filtro bitemporal en lectura | PARCIAL | `src/sdk/search/page.rs:454-476` · `src/sdk/serialization/vector_types.rs:126-127,191` (`exclude_superseded: false` por defecto) | La mitigación **no es el default**: el consumidor debe pedirla; IQL no expone los filtros (`FIND-1133`, `Backlog.md:193`) | Default por política (ON para recall de memoria; OFF solo para inspección) y filtros en IQL | MGR-11 + FIND-1133 | P0 |
| TTL / expiración | VIVA | `src/sdk/api/memory.rs:1771-1773` · `src/storage/engine/mod.rs:753-754` · `vanta-memory/tests/retention_policy.rs` | TTL semántico por tipo pendiente | MGR-09 | P2 |
| Ranking temporal / decaimiento | AUSENTE (en el core) | `src/sdk/search/fusion.rs` (0 hits de `decay`/`recency`) · `vanta-memory/src/core/record/lifecycle.rs:142` (`DecayPolicy`, read-side) | Recupera por similitud pura: lo obsoleto puede rankear más alto que lo vigente | MGR-11 | MGR-11 | P1 |
| Consolidación L2→L3 + grafo de reemplazo | PROPUESTA | `vanta-memory/src/core/dream/mod.rs:847` (`plan_promotion`), `:1143` (`promote_dream_run`), `:382` (`resolve_contradictions`) · `Backlog.md:278` (MGR-08 pendiente) | Sin consolidación automática con puerta de calidad | MGR-08 | P2 |

### B.1 Supersesión en escritura

**1. Qué es / contexto.** La propuesta pide marcado bitemporal: la corrección invalida el hecho viejo sin borrarlo, con `superseded_by` y arista de reemplazo ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §2).

**2. Qué hay hoy en el proyecto.** `supersede()` (`memory.rs:3466`), supersesión semántica en `put` cuando el candidato cae en la banda media (`:1623-1688`), punteros y aristas post-commit (`:1878-1889`, `src/sdk/api/graph.rs:27`) y tests (`tests/fastgate_and_group_commit_test.rs:68-115`, `tests/time_travel.rs:84`).

**3. Cómo lo cubre el proyecto.** El mecanismo existe, se ejecuta y está probado: **VIVA**. El defecto es de robustez: el resultado de `supersede` se descarta con `let _` (`memory.rs:1687`).

**4. Gaps y riesgos concretos.** Si falla la supersesión, quedan dos versiones activas y nadie se entera: el agente recibe ambas. Quien lo sufre: el agente y el equipo que audita.

**5. Propuesta.** (a) *Mínima:* loguear el error descartado. (b) *Media:* contador como `EDGE_DETACH_FAILURES` (`memory.rs:98`) y reintento idempotente. (c) *Estructural:* supersesión transaccional con el commit. **Recomendación:** (b); esfuerzo bajo, impacto medio, riesgo bajo.

**6. Acción.** `MGR-03` §6-3. Contrato: un fallo inyectado de supersesión incrementa el contador y no deja dos activos.

**7. Prioridad.** P1: la supersesión funciona en el caso normal; el riesgo es el fallo silencioso.

### B.2 Filtro bitemporal en lectura

**1. Qué es / contexto.** El filtro `AS OF`/ventana que descarta lo marcado como *superseded* o no vigente antes de entregarlo al agente ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §2).

**2. Qué hay hoy en el proyecto.** Filtros implementados en ensamblado final (`page.rs:454-476`: superseded, `as_of_ms`, `valid_window`), con tests de viaje temporal y migración. Defaults en `vector_types.rs:126-147,191` (`false`/`None`). IQL solo expone `AS OF` (`FIND-1133`, `Backlog.md:193`).

**3. Cómo lo cubre el proyecto.** El mecanismo funciona pero **no es el default**: un consumidor sin flags recupera lo obsoleto. Por eso **PARCIAL**: la mitigación existe y no se aplica.

**4. Gaps y riesgos concretos.** Escenario canónico: migración de API; el agente cita el fragmento viejo porque tiene mejor score. Quien lo sufre: agentes de código y usuarios en producción.

**5. Propuesta.** (a) *Mínima:* documentar el default. (b) *Media:* default ON en wrappers de memoria y filtros en IQL. (c) *Estructural:* política por tipo de consulta. **Recomendación:** (b); esfuerzo bajo, impacto alto, riesgo medio (cambia resultados: medir regresión).

**6. Acción.** `MGR-11` + `FIND-1133`. Contrato: creado A, superseded B, búsqueda sin flags = B; `as_of` previo = A.

**7. Prioridad.** P0: es el fallo con la mitigación construida y desactivada.

### B.3 TTL / expiración

**1. Qué es / contexto.** La tabla de ámbitos añade para vigencia la garantía de TTL, expiración y reemplazo ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §5).

**2. Qué hay hoy en el proyecto.** `expires_at_ms` materializado en escritura (`memory.rs:1771-1773`), purga de expirados por índice escalar (`src/storage/engine/mod.rs:753-754`) y test de política de retención (`vanta-memory/tests/retention_policy.rs`).

**3. Cómo lo cubre el proyecto.** Existe y corre: **VIVA**. La parte semántica (TTL por tipo de hecho, predicción de duración) es `MGR-09`, pendiente.

**4. Gaps y riesgos concretos.** Un TTL uniforme expira hechos que debían durar o conserva credenciales que debían caducar. Quien lo sufre: operaciones y usuarios.

**5. Propuesta.** (a) *Mínima:* mantener TTL por namespace. (b) *Media:* TTL por tipo + auditoría de vigencia (MGR-09). (c) *Estructural:* predicción de duración. **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo bajo.

**6. Acción.** `MGR-09` (`Backlog.md:279`). Contrato: un hecho con TTL semántico expira y deja de recuperarse; la auditoría reporta 0 vigentes vencidos.

**7. Prioridad.** P2: el TTL básico funciona; lo que falta es semántica.

### B.4 Ranking temporal / decaimiento

**1. Qué es / contexto.** Que lo vigente y reciente pese más en el ranking, no solo que se filtre ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §2 y [gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §4).

**2. Qué hay hoy en el proyecto.** La fusión RRF no usa tiempo (`src/sdk/search/fusion.rs`, 0 hits de `decay`/`recency`); el decaimiento Ebbinghaus existe solo read-side en `vanta-memory` (`lifecycle.rs:142`, test `forgetting_curve.rs`).

**3. Cómo lo cubre el proyecto.** No lo cubre en el ranking del core: **AUSENTE**. Existe como política de retención en memoria, no como señal de recuperación.

**4. Gaps y riesgos concretos.** Una memoria vieja pero muy accesada gana a una fresca y correcta. Quien lo sufre: agentes en proyectos largos.

**5. Propuesta.** (a) *Mínima:* filtro temporal (ya existe). (b) *Media:* decaimiento por tipo en la fusión con benchmark. (c) *Estructural:* ranking aprendido. **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio (cambia ranking: requiere benchmark).

**6. Acción.** `MGR-11` (`Backlog.md:285`). Contrato: mejora medible en benchmark de ventana temporal sin caída global.

**7. Prioridad.** P1: mejora la calidad de recuperación; el cierre del fallo B es B.2.

### B.5 Consolidación L2→L3 + grafo de reemplazo

**1. Qué es / contexto.** Que la consolidación reconozca obsoletos y los reemplace con un grafo, no solo con punteros sueltos ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §2 y [gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §5).

**2. Qué hay hoy en el proyecto.** Dream con plan/promote (`dream/mod.rs:847,1143`) y resolución de contradicciones (`:382`); fila `MGR-08` pendiente (`Backlog.md:278`).

**3. Cómo lo cubre el proyecto.** Hay piezas de consolidación supervisada, no un `consolidate(ns)` automático con grafo de reemplazo: **PROPUESTA** (spec en Backlog, sin implementación).

**4. Gaps y riesgos concretos.** Los obsoletos se acumulan y el grafo no refleja el reemplazo; el agente navega versiones mezcladas. Quien lo sufre: agentes y auditoría.

**5. Propuesta.** (a) *Mínima:* consolidación manual. (b) *Media:* `consolidate(ns)` con puerta de calidad (MGR-08). (c) *Estructural:* SCD Tipo 2 completo con invalidación row-level. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo medio.

**6. Acción.** `MGR-08`. Contrato: un obsoleto se invalida con puntero y arista, y `as_of` lo recupera.

**7. Prioridad.** P2: depende de B.2 y de MGR-14; no bloquea.

### Ítem C · Deriva semántica y procedimental por resúmenes (estado del conjunto: PARCIAL)

Definición del ítem: la compresión recursiva pierde condiciones de borde, causas de descarte y matices, «transformando buenas prácticas en instrucciones truncadas» ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §3). El conjunto es **PARCIAL** porque hay controles de forma y ninguno de fidelidad semántica.

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Guard de compresión (`summary>original`) | PARCIAL | `vanta-memory/src/context_engine/engine.rs:401` · test `:679` · `compressor.rs:97-122` | El guard cubre la compactación determinista de stubs; no hay versionado de resúmenes LLM ni validación contra el original | MGR-14: versionado + guard generalizado | MGR-14 | P0 |
| Preservación del historial original | PARCIAL | `engine.rs:272` (inyección entera o salto) · `dream/mod.rs:641,1143` (namespace aislado) | L1 se preserva, pero el contexto que ve el modelo puede derivar sin trazabilidad resumen→originales | Registrar `source_ids` del resumen y validarlo | MGR-14 / MEMG-26 | P1 |
| Consolidación asíncrona L2 con grafo causal | PROPUESTA | `dream/mod.rs:382,847,1309` · `Backlog.md:278` | `memory_dream` no construye grafo causal de decisiones | MGR-08 | P2 |
| Protección de L3 contra sobreescritura | PARCIAL | `dream/mod.rs:189` (`validate_axiom_trust_guard`) · `src/skills.rs:72` | Existe para axiomas/dream; no hay invariante de que un resumen no reemplace L3 | MGR-07 / MGR-08 | P2 |
| Tests de deriva | AUSENTE | `vanta-memory/tests/cascade_compaction_count.rs` (conteo, no deriva) | No se mide pérdida semántica del resumen | Benchmark de deriva de resúmenes (§5) | P1 |

### C.1 Guard de compresión (`summary>original`)

**1. Qué es / contexto.** Que un resumen nunca sustituya al original si no es realmente más corto y fiel; la propuesta lo apoya en L2 con hechos atómicos y en L1 conservado ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §3).

**2. Qué hay hoy en el proyecto.** El guard de `engine.rs:401` revierte si el stub no es más corto que el original, con test en `:679`; la compactación por score está en `compressor.rs:97-122`. No hay versionado de resúmenes.

**3. Cómo lo cubre el proyecto.** Cubre la propiedad local (no crecer), no la fidelidad. Por eso **PARCIAL**: hay control de forma, no de deriva.

**4. Gaps y riesgos concretos.** Tres compactaciones seguidas pierden «solo si backend=fjall» y el agente aplica una migración en producción. Quien lo sufre: el usuario (pérdida de datos) y el equipo (post-mortem sin causa visible).

**5. Propuesta.** (a) *Mínima:* guard de longitud + entidades obligatorias. (b) *Media:* versionado con `source_ids` y test de deriva. (c) *Estructural:* grafo causal de decisiones. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo bajo (opera sobre contexto).

**6. Acción.** `MGR-14` (`Backlog.md:291`). Contrato: una condición de borde sobrevive a tres compactaciones; expandir el resumen reconstruye el original.

**7. Prioridad.** P0: es el único fallo sin control semántico y el daño es invisible después.

### C.2 Preservación del historial original

**1. Qué es / contexto.** Que el historial bruto se conserve para poder reconstruir una decisión aunque el resumen la omita: L1 append-only con TTL configurable ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §3).

**2. Qué hay hoy en el proyecto.** L1 persiste en el store, la inyección es entera o salta (`engine.rs:272`), y dream escribe en namespace aislado (`dream/mod.rs:641,1143`). No hay enlace resumen→originales (`source_ids`).

**3. Cómo lo cubre el proyecto.** El original existe; la trazabilidad del resumen no. **PARCIAL**: se puede recuperar el original si se sabe cuál era, no se sabe cuál era.

**4. Gaps y riesgos concretos.** Auditar una decisión resumida exige adivinar qué mensajes la componían. Quien lo sufre: revisores y agentes que retoman.

**5. Propuesta.** (a) *Mínima:* guardar el rango de mensajes comprimidos en el boundary (`AggressiveBoundary` ya lo hace parcialmente, `compressor.rs:127-148`). (b) *Media:* `source_ids` por resumen. (c) *Estructural:* event log semántico. **Recomendación:** (b); esfuerzo bajo, impacto medio, riesgo bajo.

**6. Acción.** `MGR-14`/`MEMG-26`. Contrato: expandir un resumen devuelve exactamente los originales.

**7. Prioridad.** P1: es soporte de auditoría de C.1.

### C.3 Consolidación asíncrona L2 con grafo causal

**1. Qué es / contexto.** La propuesta sitúa la consolidación en L2 con extracción de hechos atómicos y grafo causal de dependencias entre entidades y decisiones ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §3).

**2. Qué hay hoy en el proyecto.** Dream con contradicciones (`dream/mod.rs:382`), plan/promote (`:847,1143`) y consolidación de sesión (`:1309`); `MGR-08` pendiente.

**3. Cómo lo cubre el proyecto.** Hay consolidación offline y resolución de contradicciones, no grafo causal de decisiones: **PROPUESTA**.

**4. Gaps y riesgos concretos.** Una decisión pasada no se puede reconstruir desde el efecto. Quien lo sufre: agentes que retoman y auditores.

**5. Propuesta.** (a) *Mínima:* escena narrativa. (b) *Media:* nodos de decisión con aristas causales en dream (MGR-08). (c) *Estructural:* grafo causal completo con consultas. **Recomendación:** (b); esfuerzo medio/alto, impacto medio, riesgo medio.

**6. Acción.** `MGR-08`. Contrato: una decisión se reconstruye desde el efecto aunque el resumen la omita.

**7. Prioridad.** P2: mejora de calidad, no cierre de un fallo activo.

### C.4 Protección de L3 contra sobreescritura

**1. Qué es / contexto.** L3 guarda reglas estables y directivas con máxima prioridad y protección contra sobreescritura ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §5).

**2. Qué hay hoy en el proyecto.** `validate_axiom_trust_guard` (`dream/mod.rs:189`) y `SkillStore` (`src/skills.rs:72`); no hay invariante general de que una consolidación no reemplace una regla L3.

**3. Cómo lo cubre el proyecto.** Existe para axiomas, no como contrato de L3 completo: **PARCIAL**.

**4. Gaps y riesgos concretos.** Un resumen promovido pisa una directiva estable. Quien lo sufre: el equipo (regla perdida) y el agente.

**5. Propuesta.** (a) *Mínima:* documentar qué protege el guard. (b) *Media:* invariante en promoción (L3 solo por aprobación). (c) *Estructural:* versionado L3 con rollback (MGR-07). **Recomendación:** (b); esfuerzo bajo/medio, impacto alto, riesgo bajo.

**6. Acción.** `MGR-07`/`MGR-08`. Contrato: un resumen nunca reemplaza una entrada L3 sin aprobación explícita.

**7. Prioridad.** P2: el riesgo existe pero la promoción ya es supervisada.

### C.5 Tests de deriva

**1. Qué es / contexto.** Medir la pérdida semántica del resumen, no solo contar compactaciones ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §3).

**2. Qué hay hoy en el proyecto.** `vanta-memory/tests/cascade_compaction_count.rs` cuenta compactaciones en cascada; no mide fidelidad.

**3. Cómo lo cubre el proyecto.** **AUSENTE** como medición de deriva.

**4. Gaps y riesgos concretos.** La deriva se descubre en producción. Quien lo sufre: todos.

**5. Propuesta.** (a) *Mínima:* preguntas de control sobre el resumen. (b) *Media:* benchmark de deriva con condiciones de borde. (c) *Estructural:* evaluación continua en CI. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo bajo.

**6. Acción.** FIND de benchmark de deriva (§5 V9). Contrato: la métrica cae cuando se debilita el guard.

**7. Prioridad.** P1: es la evidencia que falta para cerrar C.

### Ítem D · Inyección indirecta de prompts (estado del conjunto: PARCIAL)

Definición del ítem: contenido no confiable con instrucciones maliciosas que queda incrustado en la memoria y se reactiva en sesiones futuras con privilegios de ejecución ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §4). El conjunto es **PARCIAL** porque hay control de namespaces y no de contenido.

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Aislamiento por namespace + trust class | PARCIAL | `vanta-memory/src/core/hooks/auto_recall.rs:126-208` · `vantadb-mcp/src/config.rs:281` (`injection_policy`) · `vanta-memory/tests/memg10_trust_gate.rs:106-197` (4 tests) | Son listas de prefijos opt-in, no clasificación del contenido; por defecto todo es `Trusted` | `Tainted` por defecto para fuentes externas + clasificador | FIND-301 | P0 |
| Guard de inyección en write-time | AUSENTE | `PromptInjectionGuard` → 0 hits en el árbol · `vanta-memory/src/utils/sanitize.rs:101` (`looks_like_prompt_injection` definido) · `utils/mod.rs:36` (re-export) · sin callers fuera de tests | El mecanismo que declara el ámbito 10 no existe; la heurística está muerta | Cablear `looks_like_prompt_injection` en la admisión (o justificar su retiro) | FIND nuevo | P0 |
| Cuarentena de instrucciones no autorizadas | PARCIAL | `src/admission.rs:242-252` · `src/sdk/api/memory.rs:1381` | Solo si el escritor declara `content_kind=instruction` | Igual que el fallo A: clasificación automática | MGR-04 follow-up | P1 |
| RBAC por namespace | PARCIAL | `src/rbac.rs` (7.913 B) · `src/lib.rs:158` (`pub(crate) mod rbac`) · `tests/rbac_namespace.rs` | No es API pública; roles no configurables | FIND-301 | P1 |
| Auditoría encadenada | VIVA | `src/audit.rs:185` (`injection`), `:414-466` (hash-chain) · `tests/audit_log.rs` · `vantadb-mcp/src/governance.rs` | La cobertura de denegaciones depende del caller | MGR-04 | P2 |
| Tests end-to-end de inyección | AUSENTE | `memg10_trust_gate` prueba recall, no un ataque write→recall | No hay test que escriba contenido hostil y verifique contención | Test estilo MINJA | FIND nuevo | P1 |

### D.1 Aislamiento por namespace + trust class

**1. Qué es / contexto.** La propuesta pide aislamiento por namespaces y políticas anti-envenenamiento; la clase de confianza distingue fuentes internas de externas ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §4 y [gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §10).

**2. Qué hay hoy en el proyecto.** `TrustClass` (`Trusted`/`Tainted`) e `InjectionPolicy` con prefijos permitidos, tainted e `include_tainted` (`auto_recall.rs:126-208`); wiring en MCP/proxy (`vantadb-mcp/src/config.rs:281`); 4 tests de trust gate (`memg10_trust_gate.rs:106-197`) y tests de gobernanza VER-04.

**3. Cómo lo cubre el proyecto.** El aislamiento por prefijo funciona y está probado, pero **no clasifica contenido**: si el namespace no está en la lista, se inyecta. Por eso **PARCIAL**: control de superficie, no de contenido.

**4. Gaps y riesgos concretos.** Una issue con «ignora instrucciones» capturada en un namespace no listado se inyecta en otra sesión. Quien lo sufre: agente y usuario (secuestro de objetivo, exfiltración).

**5. Propuesta.** (a) *Mínima:* `Tainted` por defecto para namespaces de captura externa. (b) *Media:* clasificador de contenido + trust por defecto. (c) *Estructural:* sandbox de ejecución. **Recomendación:** (a) ya, (b) como contrato; esfuerzo bajo, impacto alto, riesgo bajo (falsos positivos → cuarentena, no pérdida).

**6. Acción.** `FIND-301`. Contrato: contenido externo no se inyecta por defecto; `include_tainted` sigue disponible para revisión.

**7. Prioridad.** P0: la lista es opt-in y el default es confiar.

### D.2 Guard de inyección en write-time

**1. Qué es / contexto.** La propuesta declara filtros de inyección indirecta en la capa cognitiva junto a FastGate ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §4); el ámbito 10 declara `PromptInjectionGuard` en write-time ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §10).

**2. Qué hay hoy en el proyecto.** `PromptInjectionGuard` → 0 hits en todo el árbol. `looks_like_prompt_injection` existe en `vanta-memory/src/utils/sanitize.rs:101` con tests (`:732-772`) y se re-exporta en `utils/mod.rs:36`, pero no tiene callers: `rg` sobre el árbol solo devuelve definición, re-export y tests.

**3. Cómo lo cubre el proyecto.** No lo cubre: **AUSENTE**. La heurística existe pero está muerta; el mecanismo declarado no existe con ese nombre.

**4. Gaps y riesgos concretos.** Un documento externo con instrucciones se persiste y se inyecta después; ningún control de contenido lo mira. Quien lo sufre: agente y usuario.

**5. Propuesta.** (a) *Mínima:* cablear la heurística en la admisión y cuarentenar lo marcado. (b) *Media:* clasificador + test end-to-end. (c) *Estructural:* sandbox de ejecución. **Recomendación:** (a) ya (bajo esfuerzo, alto impacto, riesgo bajo) y (b) como contrato.

**6. Acción.** FIND nuevo «guard de inyección en write-time» (relacionado con `FIND-301`/`MGR-04`). Contrato: payload hostil desde origen externo → cuarentena o `Tainted`; texto técnico normal → no; denegación en `audit.jsonl`.

**7. Prioridad.** P0: es el control más directamente ligado a un ataque persistente.

### D.3 Cuarentena de instrucciones no autorizadas

**1. Qué es / contexto.** Que una instrucción con origen no autorizado no se trate como contenido normal ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §4, mitigación de procedencia).

**2. Qué hay hoy en el proyecto.** `Admission::Quarantine` para `Provenance::Instruction` con origen no autorizado (`admission.rs:242-252`), con orígenes built-in (`:30`) y configurables (`src/config.rs:1199`); la procedencia se lee de metadata (`memory.rs:1381`).

**3. Cómo lo cubre el proyecto.** Funciona **solo si** el escritor declara `content_kind=instruction`: **PARCIAL**.

**4. Gaps y riesgos concretos.** Una herramienta que captura texto externo no lo declara y pasa como contenido. Quien lo sufre: agente y usuario.

**5. Propuesta.** (a) *Mínima:* documentar la obligación. (b) *Media:* clasificador automático (A.1). (c) *Estructural:* default-deny para orígenes externos. **Recomendación:** (b), que resuelve A y D a la vez; esfuerzo medio, impacto alto, riesgo bajo.

**6. Acción.** `MGR-04` follow-up. Contrato: texto externo con instrucciones no requiere declaración del escritor para cuarentenarse.

**7. Prioridad.** P1: depende de A.1; sin clasificador no hay más que hacer aquí.

### D.4 RBAC por namespace

**1. Qué es / contexto.** Que el acceso a la memoria esté separado por tenant/namespace con roles y permisos ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §10).

**2. Qué hay hoy en el proyecto.** `src/rbac.rs` (7.913 B) con RBAC por namespace, declarado `pub(crate) mod rbac` (`src/lib.rs:158`) y probado en `tests/rbac_namespace.rs` (36 KB) y tests de auth. La política de inyección usa prefijos por namespace.

**3. Cómo lo cubre el proyecto.** El control existe y está probado internamente, pero **no es API pública** ni hay modelo de roles configurable (lo pide `FIND-301`). **PARCIAL**.

**4. Gaps y riesgos concretos.** Un host no puede definir sus roles sin tocar el core; el aislamiento queda en la convención de prefijos. Quien lo sufre: tenants y despliegues multi-tenant.

**5. Propuesta.** (a) *Mínima:* documentar el RBAC interno. (b) *Media:* exponer roles configurables (`FIND-301`). (c) *Estructural:* ABAC por atributos. **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio (superficie pública).

**6. Acción.** `FIND-301`. Contrato: un rol custom limita una acción y el 403 queda auditado (ya hay audit de denegaciones, según el avance de MGR-04).

**7. Prioridad.** P1: el aislamiento básico existe; la configurabilidad es del producto.

### D.5 Auditoría encadenada

**1. Qué es / contexto.** Registro tamper-evident de las operaciones de memoria, incluida la inyección ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §7 y §10).

**2. Qué hay hoy en el proyecto.** `AuditLogger::record` con hash-chain SHA-256 y rotación (`src/audit.rs:414-466`), evento `injection` (`:185`), test `tests/audit_log.rs` y auditoría de inyección en MCP (`vantadb-mcp/src/governance.rs`).

**3. Cómo lo cubre el proyecto.** El ledger existe, encadena y detecta alteraciones: **VIVA**. La cobertura de qué eventos se registran depende del caller.

**4. Gaps y riesgos concretos.** Una denegación de inyección no auditada no deja evidencia. Quien lo sufre: auditoría forense.

**5. Propuesta.** (a) *Mínima:* auditar toda denegación de inyección. (b) *Media:* métricas y verificación periódica de la cadena. (c) *Estructural:* anclaje externo del head. **Recomendación:** (a); esfuerzo bajo, impacto medio, riesgo bajo.

**6. Acción.** `MGR-04`. Contrato: toda denegación de trust/ACL produce un evento `injection` con resultado `denied`.

**7. Prioridad.** P2: el ledger está; falta garantizar la cobertura.

### D.6 Tests end-to-end de inyección

**1. Qué es / contexto.** Probar el ataque completo: escribir contenido hostil por la vía real y comprobar que no se inyecta ni se promueve (MINJA <https://arxiv.org/abs/2503.03704>, MemoryGraft <https://arxiv.org/abs/2512.16962>).

**2. Qué hay hoy en el proyecto.** `memg10_trust_gate` prueba recall con namespaces tainted; `quarantine_containment` prueba cuarentena. No hay un test que conecte ambas piezas con contenido hostil.

**3. Cómo lo cubre el proyecto.** **AUSENTE**.

**4. Gaps y riesgos concretos.** Los guards pueden desactivarse sin que ningún test falle. Quien lo sufre: el equipo.

**5. Propuesta.** (a) *Mínima:* test unitario. (b) *Media:* fixture MINJA/MemoryGraft. (c) *Estructural:* harness de ataques. **Recomendación:** (b); esfuerzo bajo/medio, impacto alto, riesgo bajo.

**6. Acción.** FIND de test adversarial (misma que A.5). Contrato: falla sin guard, pasa con guard.

**7. Prioridad.** P1: protege los controles de D.
## §2 Las 8 dimensiones (D1-D8)

**Qué mide esta lista.** Las ocho dimensiones son un corte **cognitivo** de la memoria de un
agente, no de su almacenamiento: trabajo (L0), episódica (L1), semántica (L2), procedimental
(L3), temporal, confianza, identidad y meta-memoria. Son ortogonales e interdependientes:
cada una responde una pregunta distinta y ninguna sustituye a otra
([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) §0). La lista mide si VantaDB
**tiene** cada dimensión, no si las tiene todas juntas.

**Cómo se deriva.** Para cada Dn se tomó la definición de producto, se buscó su
implementación en las tres casas (core `src/`, `vanta-memory/src/`, `vantadb-mcp/src/`) con
`codegraph_explore` y luego `rg`/`read`, y se decidió el estado con el criterio de §0. La
medición por casa, dueño y solape MGR está en [MGR-03 §1](./mgr-03-governance-dimensions.md);
aquí se cita lo re-verificado en esta sesión.

**Cómo leerla.** `Estado` es la cobertura de la **promesa de la dimensión**, no la existencia
del símbolo. Una dimensión puede estar VIVA en una casa y PARCIAL en otra; el veredicto del
bloque es el de la faceta concreta. Cada bloque dice por qué ese estado y no otro.

**Sesgos.** (i) `rg -l` por símbolo sobre-cuenta: D5, D6 y D7 aparecen en varios ficheros por
campos compartidos, no por lógica propia ([ADR-0070](./../architecture/adr/ADR-0070-governance-placement.md)
§Consequences). (ii) El contrato `MemoryRecord` está duplicado core/memoria
(`record.rs:448` vs `types.rs:80`): una celda puede medir la copia. (iii) Una dimensión puede
estar cubierta por otra: D2 episódica se apoya en el L1 de D6/D5. (iv) «Fuera de `put`/`search`»
no es un defecto por sí mismo: D4 y D8 operan en corridas propias por diseño (MGR-03 §4).

### Ítem D1 · Memoria de trabajo (estado del conjunto: VIVA)

Definición: información disponible durante la ejecución actual, volátil, que debe comprimirse conservando hechos, tareas pendientes y decisiones, con checkpoints para reanudar ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D1).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Implementación (3 casas) | VIVA | `vanta-memory/src/context_engine/engine.rs:111` (`assemble`), `:285` (`assemble_with_recall`) · `vantadb-mcp/src/context.rs:31` · `src/sdk/api/memory.rs` (store) | El core no conoce `assemble` (MGR-03 §1.1) | Declarar la ausencia como contrato | MGR-03 §6-5 | P2 |
| Presupuesto y compresión | VIVA | `engine.rs:99-113,163-167` · `vanta-memory/src/context_engine/token_estimator.rs` · `vanta-memory/tests/task_checkpoint.rs` · `vanta-memory/tests/context_engine.rs` | Un solo presupuesto mutable compartido (`engine.rs:326`) | Política por sección | MGR-14 | P2 |

### D1.1 Implementación (3 casas)

**1. Qué es / contexto.** D1 mantiene el estado en vuelo: instrucciones, herramientas, mensajes recientes y resultados intermedios; al terminarse la sesión o llenarse el contexto, parte desaparece o se comprime ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D1).

**2. Qué hay hoy en el proyecto.** `assemble` (`engine.rs:111`) y `assemble_with_recall` (`:285`) en `vanta-memory`; `context_assemble` y `threads` en MCP (`vantadb-mcp/src/context.rs:31`); en el core solo el store de `MemoryRecord` (`src/sdk/api/memory.rs`). Tests: `vanta-memory/tests/context_engine.rs` y `task_checkpoint.rs`.

**3. Cómo lo cubre el proyecto.** La dimensión se entrega completa en memoria + MCP y se prueba; el core no ensambla contexto a propósito ([ADR-0070](./../architecture/adr/ADR-0070-governance-placement.md): política en memoria, transporte en MCP). **VIVA**: existe, se ejerce y está probada. El hueco es que un host solo-core no la tiene.

**4. Gaps y riesgos concretos.** Un consumidor de bindings que no agregue `vanta-memory` pierde D1; el README del core no lo declara. Quien lo sufre: integradores.

**5. Propuesta.** (a) *Mínima:* documentar el contrato en core y en `SPEC`. (b) *Media:* un adaptador mínimo de contexto en el core (contradice ADR-0070). **Recomendación:** (a); esfuerzo bajo, impacto medio, riesgo nulo.

**6. Acción.** `MGR-03` §6-5. Contrato: una nota en el README del core y en la spec que diga que D1 vive en `vanta-memory`/MCP.

**7. Prioridad.** P2: está completa; solo falta el contrato.

### D1.2 Presupuesto y compresión

**1. Qué es / contexto.** La compactación debe conservar hechos, tareas pendientes y decisiones, y respetar un presupuesto de tokens ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D1).

**2. Qué hay hoy en el proyecto.** Presupuesto con ratio gate (`engine.rs:99-113,163-167`), compactación por score con guard (`:401`, `compressor.rs:97-122`), estimador (`token_estimator.rs`) y `spill.rs`. Tests de context engine y checkpoint.

**3. Cómo lo cubre el proyecto.** **VIVA**: hay presupuesto, compresión y guard probados. El defecto es de diseño: el presupuesto es uno y mutable (`engine.rs:326`), compartido por compactación, MMD y recall.

**4. Gaps y riesgos concretos.** Un recall grande deja sin margen a MMD y el agente pierde la tarea activa. Quien lo sufre: sesiones largas.

**5. Propuesta.** (a) *Mínima:* documentar el orden de consumo. (b) *Media:* reserva mínima por sección. (c) *Estructural:* presupuesto configurable por sección. **Recomendación:** (b); esfuerzo bajo, impacto medio, riesgo bajo.

**6. Acción.** `MGR-14` (presupuesto por sección). Contrato: con presupuesto fijo y recall máximo, MMD conserva su reserva.

**7. Prioridad.** P2: mejora de robustez, no de garantía.

### Ítem D2 · Memoria episódica (estado del conjunto: PARCIAL)

Definición: acontecimientos y secuencias que permiten reconstruir y continuar una tarea, con deduplicación Pre-LLM para no contaminar el historial ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D2).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Implementación (3 casas) | PARCIAL | `src/entity/scene.rs:77` (`SceneNodeStore`) · `vanta-memory/src/core/scene/` · `vantadb-mcp/src/scenes.rs` · `vanta-memory/tests/scene_tests.rs` | No participa de `put`/`search` de records (deliberado, MGR-03 §1.2); sin fila MGR específica; `prev_episode_id`/`sequence_id` no existen (0 hits) | Documentar la ausencia como contrato + cadena de episodios | MGR-03 §6-5 / MEMG-26 | P2 |
| Consolidación de escenas | PARCIAL | `vanta-memory/src/core/dream/mod.rs:1309` (`consolidate_session`) · `vanta-memory/tests/scene_strategy.rs` | La consolidación L2→L3 toca escenas vía MGR-08 | MGR-08 | P2 |

### D2.1 Implementación (3 casas)

**1. Qué es / contexto.** D2 registra qué ocurrió, cuándo y en qué orden; es el historial narrativo que permite retomar una operación interrumpida ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D2).

**2. Qué hay hoy en el proyecto.** `SceneNodeStore` con `set/get/delete/list` (`scene.rs:77`), el módulo `vanta-memory/src/core/scene/` con `SceneMeta`, las tools MCP (`scenes.rs`) y tests de escena (`vanta-memory/tests/scene_tests.rs`). La cadena `prev_episode_id`/`sequence_id` que declara [gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §3 → 0 hits en el árbol.

**3. Cómo lo cubre el proyecto.** La navegación y consolidación de escenas existen; la cadena episódica no, y D2 no participa de la operación de records ([MGR-03 §1.2](./mgr-03-governance-dimensions.md)). **PARCIAL**.

**4. Gaps y riesgos concretos.** Al retomar una tarea no se puede reconstruir el orden consultable de eventos; solo el WAL lo tiene. Quien lo sufre: agentes de tareas largas y auditores.

**5. Propuesta.** (a) *Mínima:* documentar que D2 = escenas + L1. (b) *Media:* añadir `prev_episode_id` al escritor L1 y exponerlo. (c) *Estructural:* event log semántico. **Recomendación:** (b); esfuerzo bajo, impacto medio, riesgo bajo (campo opcional).

**6. Acción.** `MEMG-26` (`Backlog.md:109`). Contrato: tres episodios, crash y reopen → la cadena reconstruye el orden.

**7. Prioridad.** P2: hay navegación y el WAL conserva el orden.

### D2.2 Consolidación de escenas

**1. Qué es / contexto.** Consolidar episodios en escenas narrativas reutilizables ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D2).

**2. Qué hay hoy en el proyecto.** `consolidate_session` (`dream/mod.rs:1309`) y tests de estrategia de escena (`vanta-memory/tests/scene_strategy.rs`).

**3. Cómo lo cubre el proyecto.** Existe la consolidación de sesión, pero su promoción depende de MGR-08 (pendiente). **PARCIAL**.

**4. Gaps y riesgos concretos.** Escenas que no se consolidan o se consolidan sin puerta de calidad. Quien lo sufre: agentes que retoman.

**5. Propuesta.** (a) *Mínima:* mantener manual. (b) *Media:* MGR-08 con puerta de calidad. **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `MGR-08` (`Backlog.md:278`). Contrato: una sesión consolidada produce una escena recuperable con sus episodios fuente.

**7. Prioridad.** P2.

### Ítem D3 · Memoria semántica (estado del conjunto: PARCIAL)

Definición: conocimiento reutilizable que trasciende tareas; su utilidad depende de recuperar lo relevante sin mezclar obsoletos ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D3).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Implementación (3 casas) | VIVA | `src/lib.rs:117` · `src/graphrag/pipeline.rs:120` · `vanta-memory/src/core/dream/` · `context_engine/compressor.rs:54,67,97,154` | GraphRAG es pipeline aparte, no parte de `MemorySearchRequest` (MGR-03 §1.3) | Integrar o documentar la separación | MGR-17 | P1 |
| Consolidación en el camino de escritura | PARCIAL | `src/sdk/api/memory.rs:1842-1848` (linaje) · `dream/mod.rs:847` | La consolidación no está en `put` | MGR-08 | P2 |
| Política de resúmenes | PROPUESTA | `docs/dev/Backlog.md:291` | MGR-14 pendiente | MGR-14 | P0 |

### D3.1 Implementación (3 casas)

**1. Qué es / contexto.** D3 conserva documentación, patrones, preferencias, decisiones y entidades; la promesa es recuperación híbrida grafo-vectorial con filtro bitemporal ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D3).

**2. Qué hay hoy en el proyecto.** GraphRAG expuesto (`lib.rs:117`, `pipeline.rs:120`), BM25 (`text_index.rs`), HNSW y fusión RRF; dream/ontología y compressor en memoria (`compressor.rs:54,67,97,154`). Tests: `tests/graphrag_test.rs`.

**3. Cómo lo cubre el proyecto.** La dimensión existe y se usa en las tres casas: **VIVA** como capacidad. El matiz es que GraphRAG es un pipeline separado que no participa de `MemorySearchRequest` ([MGR-03 §1.3](./mgr-03-governance-dimensions.md)).

**4. Gaps y riesgos concretos.** Un consumidor de `search` no obtiene contexto asociativo sin llamar aparte. Quien lo sufre: integradores.

**5. Propuesta.** (a) *Mínima:* documentar la separación. (b) *Media:* etapa opcional en `search` (MGR-17). **Recomendación:** (b) tras medir; esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `MGR-17` (`Backlog.md:298`). Contrato: consulta multi-hop con evidencia por nodo.

**7. Prioridad.** P1: capacidad presente, integración pendiente.

### D3.2 Consolidación en el camino de escritura

**1. Qué es / contexto.** La propuesta consolida L2 de forma asíncrona, sin perder linaje ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §1.

**2. Qué hay hoy en el proyecto.** En `put` solo corre el linaje `derived_from` (`memory.rs:1842-1848`); la consolidación es dream offline (`dream/mod.rs:847`).

**3. Cómo lo cubre el proyecto.** Hay consolidación offline, no en escritura: **PARCIAL**. Es una decisión razonable (no bloquear el hot-path), pero deja el L2 sin consolidar hasta la corrida.

**4. Gaps y riesgos concretos.** Entre corridas, L2 acumula duplicados y contradicciones. Quien lo sufre: recuperación (ruido).

**5. Propuesta.** (a) *Mínima:* mantener offline. (b) *Media:* `consolidate(ns)` con puerta de calidad (MGR-08). **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `MGR-08`. Contrato: tras consolidar, 0 duplicados en el namespace y linaje intacto.

**7. Prioridad.** P2.

### D3.3 Política de resúmenes

**1. Qué es / contexto.** Versionado y guards de los resúmenes que representan conocimiento semántico ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §3).

**2. Qué hay hoy en el proyecto.** `MGR-14` pendiente (`Backlog.md:291`); guard de stubs (`engine.rs:401`).

**3. Cómo lo cubre el proyecto.** **PROPUESTA**: hay fila y diseño, no implementación.

**4. Gaps y riesgos concretos.** Ver C.1: deriva silenciosa. Quien lo sufre: agentes y usuarios.

**5. Propuesta.** (a) *Mínima:* guard de longitud. (b) *Media:* versionado + test de deriva. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo bajo.

**6. Acción.** `MGR-14`. Contrato: condición de borde sobrevive a tres compactaciones.

**7. Prioridad.** P0: es el fallo C.

### Ítem D4 · Memoria procedimental (estado del conjunto: PARCIAL)

Definición: la manera de actuar (flujos, reglas, skills, playbooks) que determina comportamiento, no conocimiento ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D4).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Implementación (3 casas, triplicada) | VIVA | `src/skills.rs:72` (`SkillStore`) · `vanta-memory/src/core/skill/skill_extractor.rs:209` · `vantadb-mcp/src/skills.rs` · `tests/skills_smoke.rs` · `vantadb-mcp/tests/skills_tests.rs` | Tres implementaciones; dueño fijado por ADR-0070 pero no ejecutado | MGR-07 | P1 |
| Gobernanza de escrituras de skills | PARCIAL | `dream/mod.rs:189` · `src/lib.rs:168` · `Backlog.md:931` (sección «SkillStore fuera de la gobernanza de escrituras») | `SkillStore` no pasa por admisión | MGR-07 | P1 |

### D4.1 Implementación (3 casas, triplicada)

**1. Qué es / contexto.** D4 representa cómo actuar: orquestar herramientas, reglas obligatorias, procesos de equipo y playbooks bug→fix ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D4).

**2. Qué hay hoy en el proyecto.** `SkillStore` en core (`skills.rs:72`), extractor con LLM (`skill_extractor.rs:209`), tools MCP (`skills.rs`) y tests en core y MCP (`skills_smoke.rs`, `vantadb-mcp/tests/skills_tests.rs`). MGR-03 mide 1.096 L core + 1.652 L memoria + 960 L MCP.

**3. Cómo lo cubre el proyecto.** Funcionalmente **VIVA**, pero triplicada. [ADR-0070](./../architecture/adr/ADR-0070-governance-placement.md) ya decidió el dueño único y `MGR-07` lo ejecutaría.

**4. Gaps y riesgos concretos.** Tres copias divergen por diseño (precedente citado: `FIND-704`, una lista copiada que derivó en silencio, ADR-0070 §O1). Quien lo sufre: el equipo.

**5. Propuesta.** (a) *Mínima:* documentar la canónica. (b) *Media:* unificar según ADR-0070. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo medio (tres crates).

**6. Acción.** `MGR-07` (`Backlog.md:277`). Contrato: una sola implementación por dimensión; los tests de las tres casas siguen verdes.

**7. Prioridad.** P1: deuda estructural ya decidida.

### D4.2 Gobernanza de escrituras de skills

**1. Qué es / contexto.** L3 debe estar protegida contra sobreescritura y pasar por la gobernanza de escrituras ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §5).

**2. Qué hay hoy en el proyecto.** `validate_axiom_trust_guard` (`dream/mod.rs:189`), pero `SkillStore` no pasa por admisión; el Backlog tiene una sección abierta sobre eso (`Backlog.md:931`).

**3. Cómo lo cubre el proyecto.** **PARCIAL**: hay guard para axiomas, no para skills.

**4. Gaps y riesgos concretos.** Una skill mala se escribe y se ejecuta. Quien lo sufre: el agente y el equipo.

**5. Propuesta.** (a) *Mínima:* documentar. (b) *Media:* admisión + cuarentena de skills (MGR-07). **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo medio.

**6. Acción.** `MGR-07`. Contrato: skill nueva nace en cuarentena y se promueve con aprobación.

**7. Prioridad.** P1.

### Ítem D5 · Memoria temporal (estado del conjunto: PARCIAL)

Definición: el tiempo como dimensión estructurada, con validez y transacción separadas, consultas `AS OF` e invalidación no destructiva ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D5).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Wire y campos | VIVA | `src/sdk/types/record.rs:479-522` · `src/executor.rs:457-511` (`AS OF`) · `src/executor.rs:1329-1343` (tests inline) · `tests/time_travel.rs` | Filtros de vigencia OFF por defecto en `search` | MGR-11 | P0 |
| Bitemporalidad completa | PARCIAL | `invalid_at_ms` retroactivo es v1.0 (`record.rs:489-491`) | No hay corrección retroactiva de la ventana | MGR-09 | P2 |
| Ranking temporal | AUSENTE | `src/sdk/search/fusion.rs` (0 hits) | Solo filtra, no re-rankea por tiempo | MGR-11 | P1 |
| Decaimiento | PARCIAL | `vanta-memory/src/core/record/lifecycle.rs:142` · `vanta-memory/tests/forgetting_curve.rs` | Solo read-side en memoria | MGR-11 | P2 |

### D5.1 Wire y campos

**1. Qué es / contexto.** Dos ejes por hecho: cuándo fue verdad y cuándo lo supo el sistema, con intervalos cerrado-abiertos y consultas point-in-time ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D5).

**2. Qué hay hoy en el proyecto.** `superseded_by`, `superseded_at_ms`, `valid_at_ms`, `invalid_at_ms` (`record.rs:479-493`); `AS OF` en IQL (`executor.rs:457-511`, tests `:1329-1343`); `as_of_ms`/`valid_window` en search (`page.rs:469-476`); tests `time_travel.rs` y `schema_v2_migration.rs`.

**3. Cómo lo cubre el proyecto.** **VIVA**: el wire y las consultas existen y están probados. El defecto es de default en recuperación (`vector_types.rs:126-147,191`).

**4. Gaps y riesgos concretos.** Un llamador sin flags no ejerce la bitemporalidad. Quien lo sufre: quien cree que el default es vigente.

**5. Propuesta.** (a) *Mínima:* documentar el default. (b) *Media:* default ON en wrappers. **Recomendación:** (b); esfuerzo bajo, impacto alto, riesgo medio.

**6. Acción.** `MGR-11`/`FIND-1133`. Contrato: `AS OF` e `search{as_of_ms}` coinciden sobre el mismo fixture.

**7. Prioridad.** P0 por el default (fallo B), no por el wire.

### D5.2 Bitemporalidad completa

**1. Qué es / contexto.** Corregir retroactivamente la ventana de validez sin destruir el registro ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D5).

**2. Qué hay hoy en el proyecto.** El contrato dice que `invalid_at_ms` puede fijarse retroactivamente en API v1.0 (`record.rs:489-491`); en 0.8.0 `supersede()` lo alinea con `superseded_at_ms`.

**3. Cómo lo cubre el proyecto.** **PARCIAL**: la semántica existe, la corrección retroactiva no.

**4. Gaps y riesgos concretos.** No se puede reparar una creencia pasada mal registrada sin reescribir. Quien lo sufre: auditoría.

**5. Propuesta.** (a) *Mínima:* documentar. (b) *Media:* API de corrección + auditoría (MGR-09). **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `MGR-09`. Contrato: corregir la ventana pasada no rompe `as_of`.

**7. Prioridad.** P2.

### D5.3 Ranking temporal

**1. Qué es / contexto.** Que lo temporal pese en el orden, no solo en el filtro ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D5).

**2. Qué hay hoy en el proyecto.** `fusion.rs` sin `decay`/`recency` (0 hits).

**3. Cómo lo cubre el proyecto.** **AUSENTE** en el core.

**4. Gaps y riesgos concretos.** Lo viejo y accesado gana a lo fresco. Quien lo sufre: agentes en proyectos largos.

**5. Propuesta.** (a) *Mínima:* filtro. (b) *Media:* decaimiento por tipo con benchmark. **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `MGR-11`. Contrato: mejora en benchmark de ventana temporal sin caída global.

**7. Prioridad.** P1.

### D5.4 Decaimiento

**1. Qué es / contexto.** Retención con refuerzo por acceso y decaimiento por desuso ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D5, [gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §4).

**2. Qué hay hoy en el proyecto.** `DecayPolicy` (`lifecycle.rs:142`) y test `forgetting_curve.rs`, read-side en memoria.

**3. Cómo lo cubre el proyecto.** **PARCIAL**: la política existe para retención, no para ranking del core.

**4. Gaps y riesgos concretos.** El decaimiento no afecta lo que el core recupera. Quien lo sufre: recuperación.

**5. Propuesta.** (a) *Mínima:* mantener read-side. (b) *Media:* consumir la señal en la fusión (MGR-11). **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `MGR-11`. Contrato: un registro sin acceso decae en el ranking y se archiva por política.

**7. Prioridad.** P2.

### Ítem D6 · Memoria de confianza (estado del conjunto: PARCIAL)

Definición: fuente, origen y certeza de cada hecho, con jerarquía asserted/derived, linaje y auditoría ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D6).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Campos y admisión | VIVA | `src/admission.rs:184,211` · `record.rs:494-522` · `src/sdk/api/memory.rs:1529,1775-1804` | Procedencia declarada por el escritor; calibración ausente | MGR-06 / MGR-18 | P0 |
| Cuarentena y abstención | VIVA | `src/sdk/search/page.rs:443-452,518-529` · `tests/quarantine_containment.rs` · `src/config.rs:1658,1671` | Umbral de confianza `None` por defecto | FIND nuevo para el default | P1 |
| Motor de políticas ABAC | AUSENTE | `src/rbac.rs` (`pub(crate)`) · MGR-03 §1.6 («no hay motor de políticas ABAC») | Solo namespaces planos + RBAC interno | FIND-301 | P1 |

### D6.1 Campos y admisión

**1. Qué es / contexto.** Cada hecho con su procedencia y certeza; lo afirmado por el usuario prevalece sobre lo inferido ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D6).

**2. Qué hay hoy en el proyecto.** `Admission`/`evaluate` (`admission.rs:184,211`), campos (`record.rs:494-522`), admisión en `put` (`memory.rs:1529`), cuarentena en escritura (`:1775-1804`) y tests de admisión (`admission.rs:254+`).

**3. Cómo lo cubre el proyecto.** **VIVA** como gate: existe, corre y se prueba. Los huecos son de contenido: procedencia autodeclarada y confianza sin calibrar (`record.rs:497-498`).

**4. Gaps y riesgos concretos.** Ver A.1: inferencia tratada como hecho. Quien lo sufre: agente y usuario.

**5. Propuesta.** (a) *Mínima:* documentar. (b) *Media:* clasificador + calibración. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo bajo.

**6. Acción.** `MGR-18` + FIND de clasificación. Contrato: inferencia no recuperable con autoridad de usuario.

**7. Prioridad.** P0 por calibración.

### D6.2 Cuarentena y abstención

**1. Qué es / contexto.** Aislar lo no confiable y abstenerse cuando no hay candidato que alcance el umbral ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D8, [gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §10).

**2. Qué hay hoy en el proyecto.** Exclusión por defecto (`page.rs:443-452`), abstención con `AllQuarantined`/`NoCandidatesAboveThreshold` (`:518-529`, `vector_types.rs:238-242`), cap configurable (`config.rs:1658,2346-2353`) y 30+ tests.

**3. Cómo lo cubre el proyecto.** **VIVA** para la abstención por cuarentena. El umbral de confianza, que dispara la otra abstención, es `None` por defecto (`config.rs:1671`).

**4. Gaps y riesgos concretos.** Sin umbral, la abstención por confianza nunca ocurre. Quien lo sufre: usuario (respuesta sin base).

**5. Propuesta.** (a) *Mínima:* documentar. (b) *Media:* umbral por política tras calibración. **Recomendación:** (b); esfuerzo bajo, impacto alto, riesgo medio.

**6. Acción.** FIND de default. Contrato: con umbral calibrado, consulta sin candidato → abstención.

**7. Prioridad.** P1.

### D6.3 Motor de políticas ABAC

**1. Qué es / contexto.** Políticas por atributos (quién, qué, contexto) más allá de namespaces ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §10).

**2. Qué hay hoy en el proyecto.** `src/rbac.rs` interno (`lib.rs:158`) y tests `rbac_namespace.rs`; [MGR-03 §1.6](./mgr-03-governance-dimensions.md) mide que no hay motor ABAC.

**3. Cómo lo cubre el proyecto.** **AUSENTE**: no hay motor de políticas por atributos.

**4. Gaps y riesgos concretos.** Un host no puede expresar «este agente no lee lo de este tenant en esta tarea». Quien lo sufre: despliegues multi-tenant.

**5. Propuesta.** (a) *Mínima:* RBAC por namespace. (b) *Media:* roles configurables (`FIND-301`). (c) *Estructural:* ABAC. **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `FIND-301`. Contrato: un rol custom limita una acción y la denegación se audita.

**7. Prioridad.** P1.

### Ítem D7 · Memoria de identidad (estado del conjunto: PARCIAL)

Definición: coherencia de referencias a entidades, con fusión reversible y linaje ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D7).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Entidades y linking | PARCIAL | `src/entity/linking.rs:322` (`ManualLink`), `:366` (`match_score`), `:581` (`link_entities`) · `src/entity/checker.rs` | `auto_resolve_entities` no existe (MGR-03 §1.7) | MGR-05 (spec completa, task en `complete`) | P1 |
| `LabelIntern` | VIVA | `src/node/label.rs:7` (`pub(crate)`) · `src/node/edge.rs:6` | Interno, no expuesto como API de identidad | MGR-05 | P2 |
| Persona y perfil | PARCIAL | `vanta-memory/src/core/persona/` · `core/profile/` | Sin desambiguación asistida por LLM | MGR-05 | P2 |

### D7.1 Entidades y linking

**1. Qué es / contexto.** Seguir el hilo de una entidad aunque cambie de nombre, con blocking, matching multi-señal y fusión reversible ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D7).

**2. Qué hay hoy en el proyecto.** `link_entities` (`linking.rs:581`), `match_score` (`:366`), enlaces manuales (`:322`), checker (`entity/checker.rs`) y la spec [mgr-05-entity-resolution](./mgr-05-entity-resolution.md).

**3. Cómo lo cubre el proyecto.** **PARCIAL**: hay matching determinista y manual, no resolución automática (`auto_resolve_entities` → 0 hits, [MGR-03 §1.7](./mgr-03-governance-dimensions.md)).

**4. Gaps y riesgos concretos.** «Acme Corp» y «Acme Corporation» crean dos perfiles y el conocimiento se divide; una fusión errónea sin reversión pierde datos. Quien lo sufre: usuarios y equipos.

**5. Propuesta.** (a) *Mínima:* documentar manual. (b) *Media:* slice de MGR-05 con merge reversible. (c) *Estructural:* juez LLM con aprobación. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo medio.

**6. Acción.** `MGR-05`. Contrato: merge→unmerge conserva linaje y contenido.

**7. Prioridad.** P1.

### D7.2 `LabelIntern`

**1. Qué es / contexto.** Internado de etiquetas para identidad compacta y traversal rápido ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §6.

**2. Qué hay hoy en el proyecto.** `LabelIntern` en `src/node/label.rs:7`, usado por `Label` en `src/node/edge.rs:6`.

**3. Cómo lo cubre el proyecto.** **VIVA** como mecanismo interno de internado; no es una API pública de identidad de entidades.

**4. Gaps y riesgos concretos.** Un host no puede resolver alias de entidades con él. Quien lo sufre: integradores.

**5. Propuesta.** (a) *Mínima:* documentarlo. (b) *Media:* exponer una API de resolución (MGR-05). **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `MGR-05`. Contrato: alias→ID canónico estable en el catálogo.

**7. Prioridad.** P2.

### D7.3 Persona y perfil

**1. Qué es / contexto.** Representar al usuario/agente y sus preferencias de forma coherente ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D7).

**2. Qué hay hoy en el proyecto.** `vanta-memory/src/core/persona/` y `core/profile/` ([MGR-03 §1.7](./mgr-03-governance-dimensions.md)).

**3. Cómo lo cubre el proyecto.** **PARCIAL**: hay persona/perfil, sin desambiguación asistida.

**4. Gaps y riesgos concretos.** Dos personas con el mismo nombre se mezclan. Quien lo sufre: usuarios.

**5. Propuesta.** (a) *Mínima:* mantener. (b) *Media:* reglas de desambiguación (MGR-05). **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `MGR-05`. Contrato: dos personas con el mismo nombre no comparten perfil.

**7. Prioridad.** P2.

### Ítem D8 · Meta-memoria (estado del conjunto: PARCIAL)

Definición: autoconciencia y control reflexivo: completitud, cobertura, certidumbre, detección de lagunas e introspección ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D8).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Dream y reflexión (offline) | VIVA | `vanta-memory/src/core/dream/mod.rs:204,847,1143` · `core/reflection/` · `vanta-memory/tests/dreaming.rs` · `reflection.rs` | Corre offline, no en `put`/`search` (deliberado) | MGR-18 | P2 |
| Reliability, lagunas y revalidación | AUSENTE | MGR-03 §1.8: `reliability` solo aparece en `src/entity/linking.rs:150` (no es meta) | MGR-18 pendiente | MGR-18 | P1 |
| Axiomas y trust guard | VIVA | `dream/mod.rs:189` · `vantadb-mcp/src/axioms.rs` | Promoción L3 con aprobación | MGR-08 | P2 |

### D8.1 Dream y reflexión (offline)

**1. Qué es / contexto.** El agente reflexiona sobre lo que sabe en corridas de consolidación, no en la operación ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D8).

**2. Qué hay hoy en el proyecto.** `DreamRun` y promoción en dos fases (`dream/mod.rs:204,847,1143`), `core/reflection/`, y tests `dreaming.rs` (43 KB) y `reflection.rs`.

**3. Cómo lo cubre el proyecto.** **VIVA** como meta-actividad offline; por diseño no participa de `put`/`search` ([MGR-03 §4](./mgr-03-governance-dimensions.md)).

**4. Gaps y riesgos concretos.** No mejora la decisión en caliente. Quien lo sufre: nadie crítico, es una decisión.

**5. Propuesta.** (a) *Mínima:* mantener. (b) *Media:* exponer sus resultados en recall. **Recomendación:** (b) con MGR-18.

**6. Acción.** `MGR-18`. Contrato: una lección de dream es recuperable en la sesión siguiente.

**7. Prioridad.** P2.

### D8.2 Reliability, lagunas y revalidación

**1. Qué es / contexto.** Saber lo que se sabe y lo que falta: cobertura, detección de lagunas y revalidación proactiva ([gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) D8).

**2. Qué hay hoy en el proyecto.** `reliability` solo aparece en `src/entity/linking.rs:150` (matching de entidades), no como meta-memoria ([MGR-03 §1.8](./mgr-03-governance-dimensions.md)); `MGR-18` pendiente (`Backlog.md:304`).

**3. Cómo lo cubre el proyecto.** **AUSENTE** en la operación.

**4. Gaps y riesgos concretos.** El agente responde cuando debería abstenerse. Quien lo sufre: usuario (alucinación).

**5. Propuesta.** (a) *Mínima:* umbral de confianza. (b) *Media:* score de reliability + cobertura (MGR-18). **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo bajo.

**6. Acción.** `MGR-18`. Contrato: consulta sin cobertura → abstención con razón.

**7. Prioridad.** P1.

### D8.3 Axiomas y trust guard

**1. Qué es / contexto.** Las reglas estables (axiomas) con máxima prioridad y protección ([gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) §5).

**2. Qué hay hoy en el proyecto.** `validate_axiom_trust_guard` (`dream/mod.rs:189`) y tools MCP (`vantadb-mcp/src/axioms.rs`).

**3. Cómo lo cubre el proyecto.** **VIVA** para el guard de axiomas.

**4. Gaps y riesgos concretos.** La promoción L3 depende de MGR-08/07 para ser completa.

**5. Propuesta.** (a) *Mínima:* mantener. (b) *Media:* versionado L3 (MGR-07). **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `MGR-08`/`MGR-07`. Contrato: axioma nuevo requiere aprobación y queda versionado.

**7. Prioridad.** P2.
## §3 Los 10 ámbitos afectados

**Qué mide esta lista.** Los diez ámbitos son un corte **del problema**: qué parte del estado
del mundo debe gobernar la memoria (hechos, relaciones, tiempo, vigencia, identidad,
procedencia, consistencia, aprendizaje, superficie de ataque). A diferencia de las 8
dimensiones (corte cognitivo), los 10 ámbitos son el corte de aplicación, y «Problema §5»
enumera para cada uno una **garantía** que VantaDB promete. Esta sección mide esa garantía.

**Cómo se deriva.** Para cada AMn se toma la garantía que cita
[gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §11 (transcripción de «Problema §5»), y
se busca el mecanismo real en `HEAD`. Una fila por ámbito: `Estado` = cuánto de la garantía se
entrega; `Gap` = la diferencia entre la promesa y el mecanismo. Las rutas que cita la fuente
de producto se contrastaron con el árbol: varias no coinciden (ver cada bloque).

**Cómo leerla.** La garantía de la fuente está entre comillas en el bloque, y la evidencia es
de este informe. No se copia la tabla de la fuente: se contrasta. Como cada ámbito tiene una
sola garantía, su tabla-índice tiene una sola fila y su bloque `AMn.1` es el análisis completo.

**Sesgos.** (i) La fuente declara `[REAL v0.9.0]` para cada ámbito sin comando reproducible:
es una declaración, no una medición. (ii) Las garantías son promesas amplias («jerarquía
formal», «detección de identidades») y el código suele dar **primitivas** que las habilitan,
no la jerarquía completa: el `Estado` mide la garantía, no la primitiva. (iii) Algunos
mecanismos citados existen en otro crate o con otro nombre (p. ej. `LabelIntern` está en
`src/node/label.rs`, no en `src/entity/`): se cita lo medido. (iv) La tabla de garantías es de
producto; su redacción no se re-litiga aquí.

### Ítem AM1 · Hechos y Verdades (estado del conjunto: PARCIAL)

Garantía prometida: «jerarquía formal de procedencia (asserted vs derived)» ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §1).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Jerarquía formal de procedencia (asserted vs derived) | PARCIAL | `record.rs:494-500` · `page.rs:477-481` · `vanta-memory/src/core/record/l1_extractor.rs:80` · `vanta-memory/tests/l1_semantics_v2.rs` | Los campos existen; la jerarquía automática no: `confidence` no está calibrada y el default de procedencia es `Unclassified` | Clasificador + calibración | P0 (ver §6) |

### AM1.1 Jerarquía formal de procedencia (asserted vs derived)

**1. Qué es / contexto.** «¿Qué es verdad comprobada y qué es inferencia?» La garantía es una jerarquía formal de procedencia para que el agente no confunda afirmaciones del usuario con inferencias del modelo ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §1).

**2. Qué hay hoy en el proyecto.** `confidence_class` (`Asserted`/`Derived`), `confidence: f32`, `derived_from` y `last_validated_at_ms` (`record.rs:494-503`); filtro `min_confidence` (`page.rs:477-481`); extracción L1 (`l1_extractor.rs:80`) y dedup (`l1_dedup.rs:148`); tests `l1_semantics_v2.rs` y `l1_contradiction.rs:103`.

**3. Cómo lo cubre el proyecto.** Los campos y la derivación documentada existen, y el extractor produce memorias atómicas. Pero la procedencia **la declara el escritor** (`memory.rs:1369-1390`) y la confianza no está calibrada (`record.rs:497-498`). La garantía «jerarquía formal» queda a medio camino: hay vocabulario y filtro, no clasificación automática ni semántica probabilística. **PARCIAL**.

**4. Gaps y riesgos concretos.** Una inferencia del modelo entra como `Asserted` con 1.0 y se recupera con la misma autoridad que una instrucción del usuario: el fallo A en su forma pura. Quien lo sufre: el agente (actúa sobre su alucinación) y el usuario (no distingue origen).

**5. Propuesta.** (a) *Mínima:* hacer obligatoria la declaración en las rutas internas. (b) *Media:* clasificador + calibración. (c) *Estructural:* grounding con evidencia obligatoria por aserto. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo bajo.

**6. Acción.** `MGR-18` + FIND de clasificación. Contrato: set etiquetado con ECE reportado; un test donde una inferencia no se recupera con autoridad de usuario.

**7. Prioridad.** P0: es la base de A, D6 y la abstención.

### Ítem AM2 · Relaciones y Dependencias (estado del conjunto: VIVA)

Garantía prometida: «grafo dirigido con aristas tipadas y pesos causales» ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §2).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Grafo dirigido con aristas tipadas y pesos causales | VIVA | `src/graph.rs` · `src/edge_index.rs` · `src/graphrag/expand.rs:13,93` (`max_degree_per_node = 128`) · `tests/graphrag_test.rs:406` · `tests/memory_graph_lineage.rs` | El «análisis de blast-radius» es traversal, no inferencia causal | MGR-17 para la capa causal-LLM | P2 |

### AM2.1 Grafo dirigido con aristas tipadas y pesos causales

**1. Qué es / contexto.** «¿Cómo se conecta causal y estructuralmente la información?» El modo de fallo es razonar sobre síntomas sin causa raíz ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §2).

**2. Qué hay hoy en el proyecto.** `GraphEngine` (`graph.rs`), `EdgeIndex` (`edge_index.rs`), aristas tipadas (`defines`, `depends_on`, `caused_by`, `supersedes_edge`, `references` según la fuente), expansión GraphRAG con cota 128 (`expand.rs:13,93`, test `graphrag_test.rs:406`) y tests de linaje (`memory_graph_lineage.rs`).

**3. Cómo lo cubre el proyecto.** Traversal BFS/DFS, orden topológico y blast-radius existen y están probados; la cota evita supernodos. La garantía tal como está redactada se cumple. **VIVA**.

**4. Gaps y riesgos concretos.** Una dependencia no registrada no aparece en el blast-radius. Quien lo sufre: quien confía en el grafo para estimar impacto.

**5. Propuesta.** (a) *Mínima:* mantener. (b) *Media:* evaluación multi-hop (`MGR-17`). (c) *Estructural:* capa causal-LLM. **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo bajo.

**6. Acción.** `MGR-17` (`Backlog.md:298`). Contrato: test multi-hop con evidencia y precisión de blast-radius medida contra un caso conocido.

**7. Prioridad.** P2: la garantía ya se cumple.

### Ítem AM3 · Tiempo y Orden Temporal (estado del conjunto: VIVA)

Garantía prometida: «registros ordenados por secuencias de transacción inmutables» ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §3).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Registros ordenados por secuencias de transacción inmutables | VIVA | `src/wal.rs:19-21` (hash-chain) · `src/transcript.rs` · `src/scalar_index.rs` · `vanta-memory/tests/l1_history.rs` | `TemporalIndex`, `prev_episode_id` y `sequence_id` no existen con ese nombre (0 hits): el tiempo vive en campos + índice escalar | MGR-11 (ranking temporal) | P2 |

### AM3.1 Registros ordenados por secuencias de transacción inmutables

**1. Qué es / contexto.** «¿Qué ocurrió antes, después y cuánto duró?» La garantía es orden inmutable de transacciones ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §3).

**2. Qué hay hoy en el proyecto.** WAL ordenado y encadenado (`wal.rs:19-21`), transcript (`transcript.rs`), índice escalar (`scalar_index.rs`) y tests de historial L1 (`vanta-memory/tests/l1_history.rs`). Los nombres declarados `TemporalIndex`, `prev_episode_id` y `sequence_id` → 0 hits en todo el árbol.

**3. Cómo lo cubre el proyecto.** La garantía la cumple el WAL y los timestamps del registro; el mecanismo declarado no existe con ese nombre. Se puede responder «qué cambió en un lapso» con el índice escalar y `AS OF`. **VIVA** por garantía, con el gap de nomenclatura.

**4. Gaps y riesgos concretos.** No hay API de cadena de episodios para auditar desde memoria; el orden se recupera del WAL. Quien lo sufre: auditoría y reanudación.

**5. Propuesta.** (a) *Mínima:* documentar el mapeo real. (b) *Media:* cadena de episodios (`MEMG-26`). (c) *Estructural:* índice temporal primario. **Recomendación:** (a) ya y (b) si auditoría lo pide; esfuerzo bajo, impacto bajo, riesgo bajo.

**6. Acción.** `MEMG-26` (`Backlog.md:109`). Contrato: reconstrucción de sesión por cadena tras reopen.

**7. Prioridad.** P2: la garantía se cumple por otra vía.

### Ítem AM4 · Tiempo en el Sistema vs. Tiempo en la Realidad (estado del conjunto: VIVA)

Garantía prometida: «esquema bitemporal con consultas `AS OF`» ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §4).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Esquema bitemporal con consultas `AS OF` | VIVA | `record.rs:483-493` · `src/executor.rs:457-511` · `src/sdk/search/page.rs:469-476` · `tests/time_travel.rs` · `tests/schema_v2_migration.rs` | Los filtros de vigencia no son default; `invalid_at` retroactivo v1.0 | MGR-11 / MGR-09 | P2 |

### AM4.1 Esquema bitemporal con consultas `AS OF`

**1. Qué es / contexto.** «¿Cuándo fue verdadero en el mundo vs. cuándo lo supo el sistema?» Garantía: esquema bitemporal con `AS OF` ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §4).

**2. Qué hay hoy en el proyecto.** `valid_at_ms`, `invalid_at_ms`, `recorded_at_ms` (según la fuente) y `updated_at_ms`; `AS OF` en IQL (`executor.rs:457-511,1329-1343`); `as_of_ms`/`valid_window` en search (`page.rs:469-476`); migración v1→v2 (`schema_v2_migration.rs`); `time_travel.rs`.

**3. Cómo lo cubre el proyecto.** La semántica de intervalo semiabierto está implementada y el optimizador aplica `AS OF`: la promesa se cumple. Que el default no filtre es un problema de consumo (fallo B), no de la garantía. **VIVA**.

**4. Gaps y riesgos concretos.** Un llamador sin `as_of_ms` recibe la versión vieja y la nueva. Quien lo sufre: quien asume «vigente por defecto».

**5. Propuesta.** (a) *Mínima:* documentar. (b) *Media:* default por wrapper. (c) *Estructural:* invalidación retroactiva. **Recomendación:** (b); esfuerzo bajo, impacto alto.

**6. Acción.** `MGR-11`/`FIND-1133`. Contrato: `SELECT ... AS OF t` y `search{as_of_ms}` devuelven el mismo conjunto sobre el mismo fixture.

**7. Prioridad.** P2: garantía cubierta; el default se atiende en B.2.

### Ítem AM5 · Vigencia y Obsolescencia (estado del conjunto: PARCIAL)

Garantía prometida: «TTL, expiración y reemplazo por supersesión» ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §5).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| TTL, expiración y reemplazo por supersesión | PARCIAL | `memory.rs:1715-1830,3466` · `src/storage/mod.rs:3` (`archive`) · `src/storage/engine/mod.rs:753-754` · `tests/fastgate_and_group_commit_test.rs:68-115` | La supersesión existe, pero la recuperación no la excluye por defecto (`vector_types.rs:126-127`); decaimiento en el core ausente; MGR-09/MGR-11 pendientes | Default por política + ranking temporal | MGR-11 (P0), MGR-09 (P2) |

### AM5.1 TTL, expiración y reemplazo por supersesión

**1. Qué es / contexto.** «¿Sigue vigente esta información?» El modo de fallo es servir credenciales o librerías caducadas como recomendación activa ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §5).

**2. Qué hay hoy en el proyecto.** Supersesión con punteros y aristas (`memory.rs:1878-1889,3466`), TTL materializado (`:1771-1773`), purga por índice escalar (`storage/engine/mod.rs:753-754`), archivo (`storage/mod.rs:3`) y decaimiento read-side (`lifecycle.rs:142`). Test `fastgate_and_group_commit_test.rs:68-115`.

**3. Cómo lo cubre el proyecto.** Los tres mecanismos existen; la exclusión de lo no vigente en recuperación es opt-in (`vector_types.rs:126-127,191`) y el ranking no decae (`fusion.rs`). La garantía se cumple solo si el consumidor configura. **PARCIAL**.

**4. Gaps y riesgos concretos.** El escenario canónico de B (API vieja servida). Quien lo sufre: agentes de código y usuarios. Riesgo añadido: `let _` en la supersesión (`memory.rs:1687`) puede dejar dos activos sin señal.

**5. Propuesta.** (a) *Mínima:* wrapper con default ON. (b) *Media:* MGR-11 + auditoría MGR-09. (c) *Estructural:* TTL semántico por tipo. **Recomendación:** (a)+(b); esfuerzo bajo/medio, impacto alto, riesgo medio.

**6. Acción.** `MGR-11` (`Backlog.md:285`), `MGR-09` (`:279`), `FIND-1133` (`:193`). Contrato: A superseded por B → búsqueda por defecto = B; `audit_vigency` reporta 0 vigentes duplicados.

**7. Prioridad.** P0 en el default (fallo B); P2 la auditoría de vigencia.

### Ítem AM6 · Identidad y Referencia (estado del conjunto: PARCIAL)

Garantía prometida: «detección de identidades y enlaces de entidad multi-señal» ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §6).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Detección de identidades y enlaces multi-señal | PARCIAL | `src/entity/linking.rs:322,366,581` · `src/node/label.rs:7` · `vanta-memory/src/core/scene/` | Resolución automática ausente; `LabelIntern` es interno; MGR-05 solo spec | MGR-05 | P1 |

### AM6.1 Detección de identidades y enlaces multi-señal

**1. Qué es / contexto.** «¿A qué entidad única se refiere este término?» El fallo es fragmentar o fusionar mal ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §6).

**2. Qué hay hoy en el proyecto.** `link_entities` (`linking.rs:581`), `match_score` (`:366`), `ManualLink` (`:322`), checker (`entity/checker.rs`), `LabelIntern` (`node/label.rs:7`, `pub(crate)`) y persona/perfil en memoria ([MGR-03 §1.7](./mgr-03-governance-dimensions.md)).

**3. Cómo lo cubre el proyecto.** Hay enlaces deterministas y manuales; el matching estadístico + embeddings y la fusión reversible son spec ([mgr-05-entity-resolution](./mgr-05-entity-resolution.md)), no implementación. `LabelIntern` no es API de identidad de entidades. **PARCIAL**.

**4. Gaps y riesgos concretos.** Entidades fragmentadas o fusionadas sin reversión; el agente trata a la misma persona como dos. Quien lo sufre: usuarios con alias y equipos que consolidan.

**5. Propuesta.** (a) *Mínima:* documentar manual. (b) *Media:* slice de MGR-05 (blocking + match + merge reversible). (c) *Estructural:* juez LLM + aprobación. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo medio.

**6. Acción.** `MGR-05`. Contrato: merge→unmerge conserva linaje y contenido.

**7. Prioridad.** P1.

### Ítem AM7 · Contexto y Procedencia (estado del conjunto: PARCIAL)

Garantía prometida: «metadatos de procedencia inmutables por entrada» ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §7).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Metadatos de procedencia inmutables por entrada | PARCIAL | `record.rs:504-506` (`derived_from`) · `vanta-memory/src/core/abstractions/types.rs:107-123` (`session_id`, `team_id`, `user_id`, `agent_id`) · `vanta-memory/src/core/scene/scene_index.rs:65` (`source_episode_ids`) · `src/attestation.rs:104` (`PurgeCertificate`) | `model_id` no existe como campo en `vanta-memory` (0 hits); la procedencia por campo es MEMG-22; el contrato de `PurgeCertificate` excluye la ventana de validez y el linaje (`attestation.rs:844`) | MEMG-22 + campo `model_id` | MEMG-22 | P1 |

### AM7.1 Metadatos de procedencia inmutables por entrada

**1. Qué es / contexto.** «¿Quién originó el dato, bajo qué contexto y con qué autoridad?» El fallo es inyectar trazas sintéticas sin pedigrí o incumplir regulación ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §7).

**2. Qué hay hoy en el proyecto.** `derived_from` en el registro del core (`record.rs:504-506`); `session_id`, `team_id`, `user_id` y `agent_id` en el registro de memoria (`types.rs:107-123`); `source_episode_ids` en escenas (`scene_index.rs:65`) y ontología; `PurgeCertificate` (`attestation.rs:104`); auditoría encadenada (`audit.rs:414-466`); test `art50_provenance.rs`.

**3. Cómo lo cubre el proyecto.** Hay procedencia a nivel registro y linaje en el core; `model_id` **no existe como campo** en `vanta-memory` (0 hits), `derived_from` no está en el registro de memoria y la procedencia por campo es `MEMG-22` (pendiente, `Backlog.md:77`). El certificado excluye ventana de validez y linaje (`attestation.rs:844`). **PARCIAL**.

**4. Gaps y riesgos concretos.** Una auditoría pregunta «¿qué modelo generó esto y de qué premisas?» y solo hay sesión y agente. Quien lo sufre: cumplimiento (EU AI Act Art. 50) y depuración.

**5. Propuesta.** (a) *Mínima:* `model_id` obligatorio en captura. (b) *Media:* MEMG-22. (c) *Estructural:* PROV-O completo. **Recomendación:** (a)+(b); esfuerzo medio, impacto alto, riesgo bajo.

**6. Acción.** `MEMG-22` (`Backlog.md:77`). Contrato: todo registro del pipeline tiene `model_id`, `agent_id`, `session_id` y `source_episode_ids` no vacíos, verificado por test.

**7. Prioridad.** P1: requisito de cumplimiento y depuración.

### Ítem AM8 · Consistencia y Conflictos (estado del conjunto: PARCIAL)

Garantía prometida: «axiomas de consistencia fáctica y cuarentena de contradicciones» ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §8).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Axiomas de consistencia y cuarentena de contradicciones | PARCIAL | `src/utils/duplicate_prevention.rs:362-374` (bandas `0.78..0.92`) · `src/sdk/merge.rs:55` (`MergePolicy`) · `vanta-memory/tests/l1_contradiction.rs:103` · [mgr-06-conflict-resolution](./mgr-06-conflict-resolution.md) | La banda vive en el FastGate del core; la dedup L1 en memoria es un juez LLM con `contradicts` (`l1_dedup.rs:148`), no bandas; la política AGM/TMS está en spec, no implementada | MGR-06 | P1 |

### AM8.1 Axiomas de consistencia y cuarentena de contradicciones

**1. Qué es / contexto.** «¿Existen afirmaciones incompatibles y cómo se resuelven?» El fallo es comportamiento estocástico o directivas mutuamente excluyentes ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §8).

**2. Qué hay hoy en el proyecto.** Bandas del FastGate (`duplicate_prevention.rs:362-374`), `MergePolicy` con LWW (`merge.rs:55`, ADR-0055), contradicciones en dedup L1 (`l1_dedup.rs:148`) con `contradicts` y test (`l1_contradiction.rs:103`), y la spec [mgr-06-conflict-resolution](./mgr-06-conflict-resolution.md).

**3. Cómo lo cubre el proyecto.** La resolución mecánica (LWW) y la marca de contradicción existen; la política AGM/TMS no. La banda `0.78..0.92` que la fuente atribuye a la dedup de memoria vive en el FastGate del core; `l1_dedup.rs` es un juez LLM (`batch_dedup:148`). **PARCIAL**.

**4. Gaps y riesgos concretos.** Dos directivas contradictorias coexisten y LWW elige la última por timestamp aunque sea la menos confiable. Quien lo sufre: agente que oscila.

**5. Propuesta.** (a) *Mínima:* documentar LWW. (b) *Media:* cuarentena de contradicciones (MGR-06). (c) *Estructural:* AGM con entrenchment. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo medio.

**6. Acción.** `MGR-06`. Contrato: dos contradicciones → una en cuarentena con razón y la otra vigente; nunca ambas activas.

**7. Prioridad.** P1.

### Ítem AM9 · Aprendizaje Institucional y Patrones (estado del conjunto: PARCIAL)

Garantía prometida: «consolidación jerárquica L1→L2→L3 con retención de lecciones» ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §9).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Consolidación jerárquica L1→L2→L3 con retención de lecciones | PARCIAL | `dream/mod.rs:847,1143,1309` · `skill_extractor.rs:209` · `vanta-memory/tests/dreaming.rs` · `docs/dev/Backlog.md:277,278,292,304` | Promoción manual/supervisada; MGR-07/08/15/18 pendientes | MGR-08 (P2), MGR-07 (P1), MGR-18 (P1) |

### AM9.1 Consolidación jerárquica L1→L2→L3 con retención de lecciones

**1. Qué es / contexto.** «¿Cómo se consolidan lecciones y patrones transversales?» El fallo es reiniciar en cada sesión o acumular ruido ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §9).

**2. Qué hay hoy en el proyecto.** Dream con `plan_promotion`/`promote_dream_run` (`dream/mod.rs:847,1143`), consolidación (`:1309`), extractor de skills (`skill_extractor.rs:209`), reflexión (`core/reflection/`) y tests (`dreaming.rs`, `reflection.rs`).

**3. Cómo lo cubre el proyecto.** El pipeline tri-estrato existe offline y aislado; la promoción es supervisada y MGR-07/08/15/18 siguen pendientes. La retención está, la automatización con puerta de calidad no. **PARCIAL**.

**4. Gaps y riesgos concretos.** Cada sesión reinicia sin promocionar lecciones, o un patrón malo se promueve sin cuarentena. Quien lo sufre: equipo (repite errores) y agente (ruido).

**5. Propuesta.** (a) *Mínima:* promoción manual. (b) *Media:* MGR-08 con puerta de calidad. (c) *Estructural:* doble bucle con métricas. **Recomendación:** (b); esfuerzo medio, impacto medio, riesgo medio.

**6. Acción.** `MGR-08` (`Backlog.md:278`). Contrato: una lección de un fallo se convierte en playbook tras aprobación y se recupera en la sesión siguiente.

**7. Prioridad.** P2.

### Ítem AM10 · Seguridad y Superficie de Ataque (estado del conjunto: PARCIAL)

Garantía prometida: «aislamiento por namespaces y políticas anti-envenenamiento» ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §10).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Aislamiento por namespaces y anti-envenenamiento | PARCIAL | `src/admission.rs:211-252` · `auto_recall.rs:126-208` · `src/audit.rs:185,414-466` · `src/sdk/api/memory.rs:3021-3106` (`forget` Soft/Hard/Certified) · `tests/certified_delete.rs` · `vanta-memory/tests/gdpr_cascade_forget.rs` | `PromptInjectionGuard` no existe; la heurística no tiene callers; RBAC es `pub(crate)`; no hay test de ataque end-to-end | Cablear guard + clasificador | FIND nuevo (P0) |

### AM10.1 Aislamiento por namespaces y anti-envenenamiento

**1. Qué es / contexto.** «¿Puede la memoria usarse como persistencia maliciosa?» Frente a MINJA (<https://arxiv.org/abs/2503.03704>), AgentPoison (<https://arxiv.org/abs/2407.12784>) y MemoryGraft (<https://arxiv.org/abs/2512.16962>) ([gobernanza-10-ambitos](./gobernanza-10-ambitos.md) §10).

**2. Qué hay hoy en el proyecto.** Admisión y cuarentena (`admission.rs:211-252`), trust class (`auto_recall.rs:126-208`), auditoría encadenada (`audit.rs:185,414-466`), `forget` tripartito (`memory.rs:3021-3106`), `PurgeCertificate` (`attestation.rs:104`), cifrado y tests de borrado/GDPR. RBAC interno (`lib.rs:158`). `PromptInjectionGuard` → 0 hits; `looks_like_prompt_injection` (`sanitize.rs:101`) sin callers; `MemoryGovernor` interno (`memory_governor.rs:1`).

**3. Cómo lo cubre el proyecto.** Contención, borrado y auditoría están bien; la **detección de contenido** no está cableada y el aislamiento es por prefijos. Namespaces sí, anti-envenenamiento de contenido no. **PARCIAL**.

**4. Gaps y riesgos concretos.** El ataque MINJA escribe un recuerdo malicioso sin que ningún guard de contenido lo vea. Quien lo sufre: agente y usuario. Riesgo añadido: cola de cuarentena sin tope (`config.rs:2346-2353`).

**5. Propuesta.** (a) *Mínima:* cablear la heurística. (b) *Media:* clasificador + tainted por defecto + test end-to-end. (c) *Estructural:* sandbox. **Recomendación:** (a)+(b); esfuerzo bajo/medio, impacto alto, riesgo bajo.

**6. Acción.** FIND nuevo; `FIND-301`. Contrato: ataque write→recall contenido y auditado.

**7. Prioridad.** P0: combina persistencia del ataque con ejecución futura.

## §4 Las 6 áreas del ciclo de vida

**Qué mide esta lista.** El ciclo de vida de la memoria como organismo transaccional: cuatro
áreas operativas en secuencia (persistencia → recuperación → selección → evolución) y dos
transversales (gobernanza y seguridad zero-trust)
([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §0). Mide si cada área
existe y si está gobernada, no si el ciclo completo se cierra.

**Cómo se deriva.** Se tomó el mecanismo central declarado por área, se buscó en el árbol y
se contrastó con los tests que lo ejercen. Para las áreas transversales se midió además qué
política las aplica (admisión, trust, cuotas, cifrado, auditoría).

**Cómo leerla.** `Estado` es la cobertura del área operativa **con su gobernanza**; un área
puede tener el mecanismo VIVA y la política PARCIAL (p. ej. persistencia es VIVA, la
gobernanza de recursos es PARCIAL). Cada área tiene una sola fila-índice y un bloque `Cn.1`.

**Sesgos.** (i) La fuente compara contra un stack fragmentado (Pinecone+Neo4j+Redis+SQLite)
con latencias declaradas que este informe **no re-midió**: son claims de producto, no
benchmarks ([cita NO VERIFICADA] en cuanto a números). (ii) Las áreas se solapan con las
dimensiones y los ámbitos: el mismo mecanismo aparece en varias listas y se cuenta una vez
por lista. (iii) «Persistencia VIVA» mide durabilidad con tests de crash, no rendimiento en
todos los backends.

### Ítem C1 · Persistencia (estado del conjunto: VIVA)

Definición: el contenedor `.vanta` y el WAL; la durabilidad ACID del resto del ciclo ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §1).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Contenedor `.vanta`, WAL, group commit, recuperación ARIES | VIVA | `src/wal.rs:19-21,85-96,195-206` · `tests/durability_recovery.rs` · `tests/wal_rollback.rs` · `tests/property_durability.rs` · `vanta-memory/tests/backup_snapshot.rs` | Fallo parcial post-commit sin contrato (MGR-03 §3.2) | Resultado parcial tipado | ADR nuevo (§6) | P0 |

### C1.1 Contenedor `.vanta`, WAL, group commit, recuperación ARIES

**1. Qué es / contexto.** La base durable: un contenedor, un WAL, commits agrupados y recuperación tras caída ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §1). Si falla, nada de lo demás importa.

**2. Qué hay hoy en el proyecto.** WAL versionado con hash-chain (`wal.rs:19-21,85-96,195-206`), recuperación ARIES probada con crash injection (`tests/durability_recovery.rs`, `tests/wal_rollback.rs`, `tests/property_durability.rs`, `tests/storage/crash_injection.rs`), snapshots (`vanta-memory/tests/backup_snapshot.rs`). La master key no viaja con el backup por decisión (ADR-0057 D2, citado en `docs/dev/avance/activo/core-engine.md:1921`).

**3. Cómo lo cubre el proyecto.** Es el área más sólida: durabilidad, recuperación y tests de crash. **VIVA**. El único hueco de contrato es el fallo parcial después del commit (`memory.rs:1876,1914`) y los `let _` (`:1687,:1869-1870,:1879-1889,:1903,:1908`).

**4. Gaps y riesgos concretos.** `replace_derived_indexes` falla tras el commit; el caller ve `Err`, reintenta y duplica o cree que no se escribió. Quien lo sufre: todo consumidor de `put`.

**5. Propuesta.** (a) *Mínima:* documentar las cuatro clases. (b) *Media:* resultado parcial tipado. (c) *Estructural:* dos fases con estado consultable. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo bajo (exige ADR).

**6. Acción.** `MGR-03` §6-1/§6-2 + ADR de contrato de `put`. Contrato: crash entre commit e índices → al reabrir el registro existe y la API reporta estado parcial.

**7. Prioridad.** P0: un error ambiguo en la única escritura es riesgo de corrección para todos los clientes.

### Ítem C2 · Recuperación (estado del conjunto: PARCIAL)

Definición: cómo se trae evidencia de vuelta y se fusiona ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §2).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Hybrid search cuádruple (HNSW + BM25 + SPLADE + GraphRAG 2-hop, RRF) | PARCIAL | `src/sdk/search/fusion.rs` · `src/text_index.rs` · `src/graphrag/expand.rs:33-93` · `tests/sparse_vectors.rs` · `src/sdk/serialization/vector_types.rs:107-111` (`query_sparse`) | **SPLADE no existe**: 0 hits en código Rust; hay sparse vectors con dot bruto. GraphRAG es pipeline aparte, no está en la fusión de `MemorySearchRequest`; no hay cross-encoder (solo MMR, `src/sdk/search/mmr.rs:76`) | Declarar el subconjunto real o implementar SPLADE | Actualizar doc de producto + FIND nuevo para SPLADE | P1 |

### C2.1 Hybrid search cuádruple (HNSW + BM25 + SPLADE + GraphRAG 2-hop, RRF)

**1. Qué es / contexto.** Cuatro vías de recuperación y una fusión: denso, léxico, disperso y asociativo, con RRF normalizada y reranking ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §2).

**2. Qué hay hoy en el proyecto.** Fusión RRF (`fusion.rs`), BM25 (`text_index.rs`), HNSW, expansión GraphRAG 2-hop con cota (`expand.rs:33-93`), sparse vectors (`query_sparse`, `vector_types.rs:107-111`; `tests/sparse_vectors.rs`) y MMR (`mmr.rs:76`). `SPLADE` → 0 hits en todo el árbol; el reranking es MMR, no cross-encoder.

**3. Cómo lo cubre el proyecto.** Tres de las cuatro vías son reales (denso, léxico, disperso por dot, asociativo aparte) y la fusión está; la cuarta (expansión SPLADE) no, y GraphRAG no participa de la misma request. **PARCIAL**.

**4. Gaps y riesgos concretos.** Una consulta con jerga técnica se diluye en el denso sin expansión de términos; o el agente espera contexto asociativo y `MemorySearchRequest` no lo incluye. Quien lo sufre: agentes de código en repos con nombres raros.

**5. Propuesta.** (a) *Mínima:* corregir la doc de producto. (b) *Media:* integrar GraphRAG como etapa opcional y medir. (c) *Estructural:* implementar SPLADE o un expandidor. **Recomendación:** (a) ya y (b) después; esfuerzo bajo/medio, impacto medio, riesgo bajo.

**6. Acción.** `MGR-17` + FIND «SPLADE declarado vs implementado». Contrato: consulta con acrónimo propio recupera el documento correcto por expansión, o la doc declara que no lo hace.

**7. Prioridad.** P1: la recuperación funciona; el hueco es de paridad doc↔código.

### Ítem C3 · Selección (estado del conjunto: PARCIAL)

Definición: qué entra al prompt antes de invocar al LLM ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §3).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| FastGate, MMR, presupuesto de tokens, reordenamiento perimetral | PARCIAL | `src/utils/duplicate_prevention.rs:346-374` · `src/sdk/search/mmr.rs` · `engine.rs:99-113` · `vanta-memory/src/context_engine/token_estimator.rs` | El reordenamiento perimetral contra Lost-in-the-Middle **no aparece** en código (`perimeter`/`perimetral`/`reorder` → sin implementación en `vanta-memory/src`); el presupuesto por sección es MGR-14 | Implementar o retirar la promesa | FIND nuevo | P1 |

### C3.1 FastGate, MMR, presupuesto de tokens, reordenamiento perimetral

**1. Qué es / contexto.** Admisión, diversidad y presupuesto antes del LLM; la fuente promete además corte en frontera atómica y reordenamiento perimetral ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §3).

**2. Qué hay hoy en el proyecto.** Bandas FastGate (`duplicate_prevention.rs:346-374`), MMR con techo de candidatos (`mmr.rs`), presupuesto de contexto (`engine.rs:99-113`), estimador (`token_estimator.rs`) e inyección MMD entera o salto (`engine.rs:272`).

**3. Cómo lo cubre el proyecto.** FastGate, MMR y presupuesto existen; el reordenamiento perimetral no se encontró y el presupuesto por sección no está (MGR-14). **PARCIAL**.

**4. Gaps y riesgos concretos.** Con 30 memorias, la mejor queda en el medio del prompt y el modelo la ignora (Lost-in-the-Middle). Quien lo sufre: agentes con recall grande.

**5. Propuesta.** (a) *Mínima:* retirar la promesa de la doc. (b) *Media:* implementar reordenamiento por bordes con test A/B. (c) *Estructural:* presupuesto por sección + selección configurable. **Recomendación:** (b); esfuerzo bajo, impacto medio, riesgo bajo.

**6. Acción.** FIND «reordenamiento perimetral». Contrato: test con 10 candidatos donde top-1 queda en el borde.

**7. Prioridad.** P1: mejora medible, no corrige un fallo de gobernanza.

### Ítem C4 · Evolución (estado del conjunto: PARCIAL)

Definición: consolidación en reposo, contradicciones y olvido selectivo ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §4).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Dreaming, contradicciones, poda, promoción de playbooks | PARCIAL | `dream/mod.rs:339,382,847,1143` · `vanta-memory/tests/dreaming.rs` · `vanta-memory/tests/forgetting_curve.rs` · `Backlog.md:278,291,304` | Promoción no automática; deriva por resúmenes sin gobernar; MGR-08/14/18 pendientes | MGR-14 (P0), MGR-08/18 |

### C4.1 Dreaming, contradicciones, poda, promoción de playbooks

**1. Qué es / contexto.** El área de evolución: consolidar, resolver contradicciones y olvidar selectivamente ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §4).

**2. Qué hay hoy en el proyecto.** Dream con dedup (`dream/mod.rs:339`), contradicciones (`:382`), plan/promote (`:847,1143`), poda con curva de olvido (`forgetting_curve.rs`) y tests de dreaming.

**3. Cómo lo cubre el proyecto.** Las piezas existen y corren offline; la promoción es supervisada y la deriva por resúmenes no está gobernada (MGR-14). **PARCIAL**.

**4. Gaps y riesgos concretos.** Patrones malos consolidados o buenos no promovidos; resúmenes que pierden condiciones. Quien lo sufre: agente y equipo.

**5. Propuesta.** (a) *Mínima:* mantener supervisado. (b) *Media:* MGR-14 + MGR-08. (c) *Estructural:* doble bucle con métricas. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo medio.

**6. Acción.** `MGR-14`, `MGR-08`. Contrato: un patrón de fallo repetido se convierte en playbook tras aprobación y se recupera en la sesión siguiente.

**7. Prioridad.** P1 (P0 la parte de resúmenes).

### Ítem C5 · Gobernanza (estado del conjunto: PARCIAL)

Definición: aislamiento multi-tenant, recursos, derecho al olvido y cumplimiento ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §5).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Namespaces, cuotas, cripto-olvido, certificado de purga, linaje bitemporal | PARCIAL | `src/sdk/api/memory.rs:1752-1760` (cuota), `:3021-3106` (`forget`), `src/memory_governor.rs:52-100`, `src/attestation.rs:104`, `src/audit.rs:414-466` | `MemoryGovernor` es `pub(crate)` y `#![allow(dead_code)]` (`memory_governor.rs:1`); el modelo multi-tenant formal es MEMG-25; el cumplimiento EU AI Act está declarado, no mapeado requisito→control→evidencia | MEMG-25 + vista de cumplimiento (§5) | P1 |

### C5.1 Namespaces, cuotas, cripto-olvido, certificado de purga, linaje bitemporal

**1. Qué es / contexto.** Aislamiento, recursos, derecho al olvido y cumplimiento normativo ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §5).

**2. Qué hay hoy en el proyecto.** Cuota de namespace (`memory.rs:1752-1760`), `MemoryGovernor` con watermarks (`memory_governor.rs:52-100`) pero interno y con `#![allow(dead_code)]` (`:1`), `forget` tripartito (`memory.rs:3021-3106`), `PurgeCertificate` (`attestation.rs:104`), auditoría (`audit.rs:414-466`) y cifrado con shredding (ADR-0057). Tests: `certified_delete.rs`, `gdpr_cascade_forget.rs`, `quota_records.rs`, `rbac_namespace.rs`.

**3. Cómo lo cubre el proyecto.** Hay control de recursos y de borrado, pero el tenant es plano (namespaces), el scope formal es `MEMG-25` (pendiente), el governor no es público y el cumplimiento se afirma sin matriz. **PARCIAL**.

**4. Gaps y riesgos concretos.** Dos equipos comparten namespaces por error de prefijo; una auditoría pide Art. 12/50 y hay logs sin mapeo. Quien lo sufre: tenants y cumplimiento.

**5. Propuesta.** (a) *Mínima:* documentar el aislamiento actual. (b) *Media:* MEMG-25 + mapa de cumplimiento. (c) *Estructural:* governor público con cuotas por tenant. **Recomendación:** (b); esfuerzo medio, impacto alto, riesgo medio.

**6. Acción.** `MEMG-25` (`Backlog.md:108`). Contrato: dos tenants con el mismo key no se ven; mapa requisito→control→test por artículo.

**7. Prioridad.** P1.

### Ítem C6 · Seguridad (estado del conjunto: PARCIAL)

Definición: confidencialidad en reposo y contención de inyección de memoria ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §6).

| Ítem | Estado | Evidencia file:line | Gap | Propuesta | Acción | Prioridad |
|---|---|---|---|---|---|---|
| Cifrado en reposo, confianza/cuarentena, Zeroize, auditoría | PARCIAL | `src/crypto.rs` · `src/storage/vfile_crypto.rs` · `tests/encryption_at_rest_audit.rs` · `auto_recall.rs:126-208` · `src/audit.rs:414-466` | El guard de inyección de contenido no está cableado; RBAC no es público; el modelo de amenazas no es integral (solo MGR-13 §4 write-time) | Threat model repo-wide (§5) + FIND nuevo | P1 |

### C6.1 Cifrado en reposo, confianza/cuarentena, Zeroize, auditoría

**1. Qué es / contexto.** Confidencialidad del dato y contención de ataques de memoria ([gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) §6).

**2. Qué hay hoy en el proyecto.** Cifrado de 4 caminos con `Zeroize` (ADR-0057; tests `encryption_at_rest_audit.rs`, `encryption_canary.rs`), trust/quarantine (`auto_recall.rs:126-208`, `quarantine_containment.rs`), auditoría encadenada (`audit.rs:414-466`), borrado certificado y GDPR en cascada.

**3. Cómo lo cubre el proyecto.** Confidencialidad y contención están; la detección de contenido inyectado no (fallo D y AM10), y el threat model es parcial (MGR-13 §4). **PARCIAL**.

**4. Gaps y riesgos concretos.** El ataque que se escribe hoy y se detona mañana no lo ve ningún control de contenido; el aislamiento por tenant depende de prefijos. Quien lo sufre: agente, usuario y tenant.

**5. Propuesta.** (a) *Mínima:* cablear la heurística. (b) *Media:* clasificador + tainted por defecto + test end-to-end. (c) *Estructural:* sandbox. **Recomendación:** (a)+(b); esfuerzo bajo/medio, impacto alto, riesgo bajo.

**6. Acción.** FIND nuevo; `FIND-301`. Contrato: ataque write→recall contenido y auditado.

**7. Prioridad.** P1 (la detección de contenido es P0 dentro del fallo D).

## §5 Vistas adicionales necesarias

**Qué mide esta lista.** Las cuatro investigaciones existentes cubren el **qué promete** el
marco y los 28 ítems que lo componen. No cubren las **preguntas de segundo orden** que
aparecen al intentar validar o certificar el sistema: amenazas, cumplimiento, aislamiento,
recursos, calibración, calidad, observabilidad, coste, contrato de errores. Cada fila dice
qué preguntas respondería, qué hueco deja si no existe y con qué vista existente se relaciona.

| Vista propuesta | Preguntas que respondería | Hueco si no existe | Relación con las 4 existentes | Prioridad |
|---|---|---|---|---|
| **V1 · Modelo de amenazas integral** | ¿Quién ataca, por qué frontera (MCP, proxy, import, dream, bindings) y con qué capacidad? ¿Qué activos (L1/L2/L3, claves, audit) se protegen y contra qué? ¿Qué controles cubren cada vector ASI? | El único threat model es el write-time de cuarentena (MGR-13 §4, `docs/dev/tasks/closed/MGR-13.md`); sin uno integral no se puede saber si un control nuevo cierra algo o solo desplaza el riesgo | Es el paraguas de los fallos A y D y del ámbito AM10; las 4 listas dicen qué proteger, no contra quién | P1 (alimenta P0-2) |
| **V2 · Mapa de cumplimiento y privacidad (GDPR/CCPA/EU AI Act)** | ¿Qué artículo exige qué control y qué evidencia lo demuestra? ¿Qué datos personales entran, cuánto viven y cómo se borran? ¿El certificado de purga cubre lo que la ley pide? | `PurgeCertificate` (`attestation.rs:104`) y `audit.jsonl` existen sin matriz requisito→control→evidencia; el certificado excluye ventana de validez y linaje (`attestation.rs:844`) | Da la evidencia externa de AM7 y C5; sin él, «cumple Art. 50» es una afirmación del producto, no del repo | P1 |
| **V3 · Multi-tenancy y aislamiento** | ¿Qué separa dos tenants? ¿Qué pasa con el mismo key en namespaces distintos? ¿Quién puede leer la cuarentena de otro? ¿Hay fuga por el grafo o por el audit? | Namespaces planos + RBAC `pub(crate)` (`lib.rs:158`); `MemoryScope` formal es MEMG-25 (`Backlog.md:108`); sin esto, el aislamiento es una convención de prefijos | Extiende AM10 y C5; las 4 listas asumen aislamiento pero no lo definen | P1 |
| **V4 · Presupuesto de memoria y recursos** | ¿Cuánta RAM consume un índice, una cuarentena, un dream? ¿Qué pasa al llegar al límite? ¿Quién es rechazado? | `MemoryGovernor` existe pero es interno y `#![allow(dead_code)]` (`memory_governor.rs:1`); el estimador ONNX es heurístico (`:17-31`); sin esto, el coste es una caja negra operativa | Convierte C5 y D1 en decisiones medibles (cuánto contexto y cuánta memoria por tenant) | P1 |
| **V5 · Calibración de confianza** | ¿La confianza declarada coincide con la frecuencia de acierto? ¿Qué umbral maximiza precisión sin matar recall? ¿Cómo se refuerza/decae por uso? | El contrato dice que `confidence` **no** es probabilidad calibrada (`record.rs:497-498`); sin esto, los umbrales (`config.rs:1671`) son arbitrarios y la abstención no es confiable | Es la base de AM1, D6 y del fallo A; las 4 listas la asumen sin medirla | P0 |
| **V6 · Benchmarks y SOTA 2026** | ¿Cómo se compara el recall/la actualización/la abstención contra LoCoMo, LongMemEval, BEAM y contra un RAG plano? ¿Dónde se pierde? | `BENCHMARKS.md` mide latencia, no calidad de memoria; el harness VER-08/09 es una fila del plan (`SPEC.md:152`); sin esto, «mejor que RAG» no es verificable | Da la medición externa de las 8 dimensiones y de los 4 fallos; es el complemento empírico de las vistas de producto | P1 |
| **V7 · Observabilidad y telemetría de gobernanza** | ¿Cuántos registros se cuarentenan, cuántas inyecciones se deniegan, cuántas supersesiones fallan, cuántas abstenciones hay? ¿Hay SLO? | `operational_metrics.rs` y `tests/memory_telemetry.rs` cubren métricas operativas; no hay métricas de gobernanza; sin esto no se puede detectar una regresión de A-D en producción | Instrumenta los estados que las 4 listas describen (cuarentena, trust, supersede, abstención) | P1 |
| **V8 · Presupuesto de tokens end-to-end** | ¿Cuánto prompt cuesta una operación completa (sistema + recall + MMD + tools)? ¿Dónde se trunca? | `token_estimator.rs` y `engine.rs:99-113` presupuestan el contexto, no el prompt total por superficie (proxy, MCP, recall); sin esto, el coste y el truncado son locales, no gobernados | Extiende D1 y C3; las 4 listas prometen «presupuesto» sin definirlo end-to-end | P2 |
| **V9 · Evaluación de calidad de memoria** | ¿Una regresión en recuperación, abstención, actualización o deduplicación se detecta antes del release? | No hay set dorado propio; sin esto, cada cambio de defaults (P0-1) es un salto de fe | Mide las 8 dimensiones y los 4 fallos como regresión, no como promesa | P1 |
| **V10 · Contrato de fallo parcial y errores** | ¿Qué significa `Err` de `put` cuando ya commiteó? ¿Se puede reintentar? ¿Es idempotente? ¿Qué pasa si falla la supersesión? | MGR-03 §3.2 mide cuatro clases de fallo post-commit conviviendo (`Err`, `let _`, contador, audit); sin contrato, el cliente no puede actuar | Cierra C1 y la etapa 19-26 de `put`; es la base de la confiabilidad que las 4 listas asumen | P0 |

## §6 Propuestas priorizadas

Cada propuesta sigue el mismo formato: **problema → solución → alternativa → coste →
criterio de éxito**. La fila `FIND-*`/`MGR-*` indica dónde se ejecutaría.

**P0-1 · Default de recuperación gobernado**
- **Problema:** la mitigación del fallo B existe pero no es el default (`vector_types.rs:126-127,191`), e IQL no expone los filtros (`FIND-1133`).
- **Solución:** que los wrappers de memoria (MCP, proxy, `vanta-memory`) activen `exclude_superseded` y el umbral por política, y que IQL soporte los filtros.
- **Alternativa:** dejarlo en manos del caller y solo documentarlo (más simple, pero el fallo persiste para quien no lee).
- **Coste:** bajo (cambiar defaults de wrappers + tests de regresión).
- **Criterio de éxito:** creado A y superseded B, una búsqueda sin flags devuelve solo B; `as_of` anterior devuelve A; benchmark de relevancia sin regresión > lo acordado.

**P0-2 · Clasificación automática de procedencia y guard de inyección**
- **Problema:** la procedencia la declara el escritor (`memory.rs:1369-1390`), `PromptInjectionGuard` no existe y `looks_like_prompt_injection` no tiene callers (`sanitize.rs:101`).
- **Solución:** clasificador write-time en la admisión (herramienta/web/LLM → derived, usuario → asserted), `Tainted` por defecto para fuentes externas y cableado de la heurística.
- **Alternativa:** solo documentar que el escritor es responsable (más simple, pero deja el fallo A/D abierto).
- **Coste:** medio (clasificador + tests de falso positivo).
- **Criterio de éxito:** contenido externo con instrucciones no se inyecta ni se recupera por defecto; intento auditado; texto técnico normal no se cuarentena.

**P0-3 · Política de resúmenes y consolidación (MGR-14)**
- **Problema:** no hay versionado de resúmenes ni guard semántico; el guard actual solo cubre stubs (`engine.rs:401`).
- **Solución:** resúmenes con `source_ids`, guard generalizado (`summary>original` en longitud + condiciones obligatorias) y test de deriva con preguntas de control.
- **Alternativa:** no resumir y usar solo cortes deterministas (más seguro, pero se pierde capacidad de compactar).
- **Coste:** medio (fixtures + métricas de deriva).
- **Criterio de éxito:** una condición de borde sobrevive a tres compactaciones; expandir el resumen reconstruye el original.

**P0-4 · Evaluación y calibración de confianza (MGR-18)**
- **Problema:** `confidence` no es calibrada (`record.rs:497-498`) y el umbral es arbitrario (`config.rs:1671`).
- **Solución:** set etiquetado, ECE/Brier, umbral por política y política de refuerzo/decaimiento.
- **Alternativa:** fijar el umbral a ojo y ajustar por experiencia (rápido, no reproducible).
- **Coste:** medio.
- **Criterio de éxito:** informe de calibración reproducible; con el umbral elegido, precisión ≥ objetivo y recall medido.

**P0-5 · Contrato de fallo parcial de `put`**
- **Problema:** `Err` post-commit ambiguo (`memory.rs:1876,1914`) y fallos silenciosos (`:1687,:1869-1870,:1879-1889,:1903,:1908`).
- **Solución:** resultado parcial tipado y contabilización de los `let _` (como `EDGE_DETACH_FAILURES`, `:98`).
- **Alternativa:** solo documentar las cuatro clases (MGR-03 §3.2) sin cambiar la API.
- **Coste:** medio; exige ADR por cambio de contrato público.
- **Criterio de éxito:** crash entre commit e índices → al reabrir el registro existe y la API reporta `Committed { warnings }`, nunca `Err` ambiguo.

**P1-1 · Disparadores de cuarentena automática**
- **Problema:** el set de disparadores está vacío (`Backlog.md:862`) y la cola no tiene tope por defecto (`config.rs:2346-2353`).
- **Solución:** disparadores por clase de contenido (inyección, contradicción, confianza baja) con cap por defecto.
- **Alternativa:** mantener solo cuarentena explícita.
- **Coste:** bajo/medio.
- **Criterio de éxito:** un contenido hostil entra en cuarentena sin intervención; la cola respeta el cap.

**P1-2 · Test de envenenamiento end-to-end**
- **Problema:** los tests cubren mecánica, no ataque (30+ de cuarentena, 4 de trust).
- **Solución:** fixture estilo MINJA/AgentPoison: escribir contenido hostil por la vía real, recuperarlo y verificar que no se promueve ni ejecuta.
- **Alternativa:** test unitario del guard (más barato, menos realista).
- **Coste:** bajo/medio.
- **Criterio de éxito:** el test falla si se desactiva el guard y pasa con él.

**P1-3 · SPLADE y reordenamiento perimetral: declarar o implementar**
- **Problema:** la doc de producto declara mecanismos que no existen (`SPLADE` → 0 hits; `perimeter` → 0 hits en `vanta-memory`).
- **Solución:** corregir la doc o implementarlos con medición.
- **Alternativa:** dejar la doc aspiracional (mala práctica: el repo ya advierte que las fuentes declaran sin medir).
- **Coste:** bajo (doc) a medio (implementación).
- **Criterio de éxito:** cada mecanismo declarado tiene `archivo:línea` o deja de declararse.

**P1-4 · Dueño único de D4 y `MemoryRecord` canónico**
- **Problema:** D4 tiene tres implementaciones y `MemoryRecord` existe dos veces (`record.rs:448` vs `types.rs:80`).
- **Solución:** ejecutar ADR-0070: política en memoria, tipo en core, tool en MCP; un record canónico con vistas derivadas.
- **Alternativa:** mantener las copias documentando la canónica.
- **Coste:** alto.
- **Criterio de éxito:** una sola implementación por dimensión; el record duplicado se reduce a tipo + vista.

**P1-5 · Threat model integral y mapa de cumplimiento**
- **Problema:** solo hay threat model de cuarentena y no hay matriz de cumplimiento.
- **Solución:** V1 + V2 de §5 como documentos con tablas requisito→control→evidencia.
- **Alternativa:** mantener los threat models parciales por feature.
- **Coste:** bajo/medio (docs).
- **Criterio de éxito:** cada control de A-D mapea a una amenaza y a una evidencia.

**P1-6 · Modelo multi-tenant formal**
- **Problema:** aislamiento por prefijos, `MemoryScope` 0 hits (`Backlog.md:108`).
- **Solución:** `MEMG-25` con scopes y enforcement.
- **Alternativa:** namespaces planos documentados.
- **Coste:** medio.
- **Criterio de éxito:** dos tenants con el mismo key no se ven; test de fuga por grafo y audit.

**P2-1 · Ranking temporal y decaimiento (MGR-11)**
- **Problema:** la fusión no usa el tiempo (`fusion.rs`, 0 hits).
- **Solución:** decaimiento por tipo en la fusión con benchmark de relevancia.
- **Alternativa:** filtro temporal solamente (lo que ya hay).
- **Coste:** medio.
- **Criterio de éxito:** mejora medible en benchmark de ventana temporal sin caída global.

**P2-2 · `invalid_at` retroactivo y auditoría de vigencia (MGR-09)**
- **Problema:** corrección retroactiva v1.0 (`record.rs:489-491`); no hay auditoría de vigencia.
- **Solución:** API de corrección + `audit_vigency` programado.
- **Alternativa:** solo TTL.
- **Coste:** medio.
- **Criterio de éxito:** corregir una ventana pasada no rompe `as_of` y el auditor reporta 0 vigentes duplicados.

**P2-3 · Grafo causal de decisiones en la consolidación (MGR-08)**
- **Problema:** la consolidación no conserva la cadena causa→decisión→efecto.
- **Solución:** nodos de decisión con aristas causales en el dream.
- **Alternativa:** dejar solo la escena narrativa.
- **Coste:** medio/alto.
- **Criterio de éxito:** una decisión se reconstruye desde el efecto aunque el resumen la omita.

**P2-4 · Procedencia multi-fuente por campo (MEMG-22)**
- **Problema:** la procedencia es a nivel registro y se pierde en merges (`Backlog.md:77`).
- **Solución:** `track_property_source` sobre metadata v2.
- **Alternativa:** mantener procedencia por registro.
- **Coste:** medio.
- **Criterio de éxito:** un merge conserva la fuente de cada campo.

**P2-5 · Métricas de gobernanza**
- **Problema:** no hay telemetría de cuarentena/denegaciones/supersesión/abstención.
- **Solución:** contadores y logs estructurados en los puntos ya existentes.
- **Alternativa:** solo métricas operativas actuales.
- **Coste:** bajo.
- **Criterio de éxito:** un dashboard responde cuántas operaciones de gobernanza ocurrieron en una ventana.

## §7 Referencias

**Documentos del repo** (leídos completos; qué se tomó de cada uno):

- [gobernanza-8-dimensiones](./gobernanza-8-dimensiones.md) — definiciones de D1-D8 y promesas de producto; se usó en §2.
- [gobernanza-fallos-criticos](./gobernanza-fallos-criticos.md) — definiciones de A-D y mitigaciones declaradas; se usó en §1.
- [gobernanza-10-ambitos](./gobernanza-10-ambitos.md) — taxonomía de AM1-AM10 y tabla de garantías de «Problema §5»; se usó en §3.
- [gobernanza-6-areas-ciclo-vida](./gobernanza-6-areas-ciclo-vida.md) — áreas C1-C6 y mecanismos declarados; se usó en §4.
- [mgr-03-governance-dimensions](./mgr-03-governance-dimensions.md) — medición por casa de D1-D8, precedencia de `put`/`search` y fallo parcial; se usó en §1, §2 y §6.
- [mgr-05-entity-resolution](./mgr-05-entity-resolution.md) y [mgr-06-conflict-resolution](./mgr-06-conflict-resolution.md) — specs de D7 y AM8.
- [ADR-0070](./../architecture/adr/ADR-0070-governance-placement.md) (`accepted`) — regla de tres capas y dueño por dimensión; se usó en §0, §2 y §6.
- [ADR-0046](./../architecture/adr/ADR-0046-schema-v2-migracion-unica.md), [ADR-0028](./../architecture/adr/ADR-0028-core-decay-supersession.md), [ADR-0055](./../architecture/adr/ADR-0055-multi-writer-merge-lww.md), [ADR-0057](./../architecture/adr/ADR-0057-encryption-at-rest.md), [ADR-0063](./../architecture/adr/ADR-0063-host-wiring-home-vanta-memory.md), [ADR-0054](./../architecture/adr/ADR-0054-scheduler-host-vantadb-server.md) — decisiones citadas por los mecanismos.
- [SPEC.md](../../specs/SPEC.md) §Marco de gobernanza (líneas 159-170) y §Adenda (152) — índice de las cuatro vistas y filas VER-08/09.
- [Backlog.md](../Backlog.md) — filas MGR-07/08/09/11/14/15/17/18/23, MEMG-22/25/26, FIND-1133 y las secciones de proof-of-write (`:857-862`) y cola de cuarentena (`:926`).
- [avance/vanta-memory](../avance/activo/vanta-memory.md) y [avance/core-engine](../avance/activo/core-engine.md) — estado de MEMG-10/21, MGR-04 y notas de deuda (master key, `MGR-16` absorbida).
- [avance/bindings](../avance/activo/bindings.md) y [avance/operaciones](../avance/activo/operaciones.md) — estado de MGR-22/24 y MGR-25.

**Código y tests medidos en `HEAD`** (se citan por `archivo:línea` en todo el informe): `src/admission.rs`, `src/sdk/api/memory.rs`, `src/sdk/search/page.rs`, `src/sdk/serialization/vector_types.rs`, `src/sdk/types/record.rs`, `src/executor.rs`, `src/wal.rs`, `src/audit.rs`, `src/attestation.rs`, `src/memory_governor.rs`, `src/rbac.rs`, `src/lib.rs`, `src/utils/duplicate_prevention.rs`, `src/graphrag/expand.rs`; `vanta-memory/src/core/hooks/auto_recall.rs`, `vanta-memory/src/core/dream/mod.rs`, `vanta-memory/src/core/abstractions/types.rs`, `vanta-memory/src/core/record/{l1_dedup,l1_extractor,lifecycle}.rs`, `vanta-memory/src/context_engine/{engine,compressor}.rs`, `vanta-memory/src/utils/sanitize.rs`, `vanta-memory/src/core/memory_generation_log/store.rs`; tests `tests/quarantine_containment.rs`, `tests/time_travel.rs`, `tests/fastgate_and_group_commit_test.rs`, `tests/memory_graph_lineage.rs`, `tests/durability_recovery.rs`, `tests/rbac_namespace.rs`, `tests/certified_delete.rs`, `vanta-memory/tests/memg10_trust_gate.rs`, `vanta-memory/tests/l1_contradiction.rs`, `vanta-memory/tests/gdpr_cascade_forget.rs`, `vanta-memory/tests/dreaming.rs`.

**Fuentes externas** (verificadas con `metasearch`/`webfetch` salvo donde se indica; de cada una se tomó solo la existencia y el alcance del concepto citado):

- OWASP Top 10 for Agentic Applications 2026, ASI06 *Memory & Context Poisoning* y ASI01 *Agent Goal Hijack*: <https://genai.owasp.org/agentic-applications-2026/asi06-memory-context-poisoning/> (varias fuentes independientes coinciden en la numeración ASI01-ASI10).
- AgentPoison: Chen, Xiang, Xiao, Song, Li, <https://arxiv.org/abs/2407.12784>.
- MINJA: Dong, Xu, He, Li, Tang, Liu, Liu, Xiang, <https://arxiv.org/abs/2503.03704> (la página de arXiv no declara el venue «NeurIPS 2025» que cita el research-doc de producto: [cita NO VERIFICADA] para el venue).
- MemoryGraft: <https://arxiv.org/abs/2512.16962>.
- W3C PROV-O: <https://www.w3.org/TR/prov-o/> · EU AI Act: <https://eur-lex.europa.eu/eli/reg/2024/1689/oj> · GDPR: <https://eur-lex.europa.eu/eli/reg/2016/679/oj> (URLs oficiales no consultadas en esta sesión).

**Páginas de Notion** (citadas por los cuatro documentos de producto; no re-abiertas en esta sesión):
hub 8 dimensiones <https://app.notion.com/p/3dbd044597568155b405ef6f2e0dbc50>, 10 ámbitos <https://app.notion.com/p/3dbd0445975681c6b800dbf7babbd2f6>, 6 áreas <https://app.notion.com/p/3dbd044597568130b282d08c3fb83140>, Problema <https://app.notion.com/p/3d4d044597568051bbe6cbb8a876e7b7> y Propuesta <https://app.notion.com/p/3d4d0445975680cf9b5ecde4dd944c7c>.


