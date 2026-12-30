---
title: "MGR-07 — Curación de skills (D4): un registro, un buffer y una política"
kind: research
status: active
description: "El core es el único registro de skills (6 tools MCP, índice único, batch atómico) y skills_extract/* es un buffer de ingesta sin consumidor de producción; la spec decide dedup por hash de capa + nombre normalizado, competición solo en adopción, promoción con gate de calidad y aprobación desde el data plane, y poda con la misma retención KEEP_RECENT del core"
tags: [vantadb, memory, skills, curation, retention, dedup]
---

# MGR-07 — Curación de skills (D4)

> **Origen:** fila `MGR-07` ([Backlog](../Backlog.md), programa MGR, dimensión D4
> «procedimental»). El placement de D4 lo decidió el owner en
> [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md)
> §Decision outcome: **política en `vanta-memory/core/skill/`, tipo en
> `src/skills.rs`, tool en `vantadb-mcp/skills.rs`**. Este documento es la spec de
> curación que el ADR deja pendiente: cuál es el modelo único, cómo se deduplica,
> cómo compiten dos skills, qué se promueve y cuándo se poda.
>
> Task file: [MGR-07](../tasks/complete/MGR-07.md) · Dependencia: MGR-01 (ADR-0070 ✅).

## 0. Lo medido (2026-12-22, HEAD)

| Hecho | Comando | Resultado |
|---|---|---|
| El registro core está cableado en MCP; el staging apenas | `rg -n '"name": "skill' vantadb-mcp/src/skills.rs` | **7**: `skill_list`, `skill_view`, `skill_create`, `skill_update`, `skill_patch`, `skill_files_write` (core) + `skill_extract` (memoria) |
| El worker del staging no tiene consumidor de producción | `rg -n "run_skill_extract_once" --glob "*.rs" vanta-memory/src src vantadb-mcp/src vantadb-server/src` | definición (`worker.rs:42`) + re-exports (`skill/mod.rs:25`, `conversation_add/mod.rs:22`); **0 llamadas** fuera de tests |
| `existing_skills` (la única defensa anti-drift) nunca se puebla en producción | `rg -n "existing_skills" --glob "*.rs" vanta-memory/src src vantadb-mcp/src` | extractor (`skill_extractor.rs:212,228-233`), parámetro del worker (`worker.rs:47,70`), arg MCP (`vantadb-mcp/src/skills.rs:197,880,935`); los llamadores pasan `&[]` |
| El tool MCP `skill_extract` no puede devolver candidatos en producción | `vantadb-mcp/src/skills.rs:867-904` | `NoRunner` → `Err(LlmError::NotConfigured)` → `success:false`, `candidates:[]` |
| El DTO del registro tiene 12 campos; el del staging 5 + 8 | `src/sdk/types.rs:646-672` · `sink.rs:42-48,58-73` | `SkillRecord` 12 · `StoredSkill` 5 · `SkillVersion` 8 |
| Dos funciones de hash distintas por capa | `src/skills.rs:995-1002` vs `sink.rs:334-338` | FNV-1a 64 hex (`String`) vs `DefaultHasher` u64 (SipHash) |
| El historial del staging no se poda nunca | `rg -n "delete" vanta-memory/src/core/skill/conversation_add/sink.rs` | **0** borrados: `_versions` es append-only sin retención |
| La poda del core existe pero no corre en producción | `rg -n "cleanup_expired_versions" --glob "*.rs" --glob "!target/**" .` | definición (`src/skills.rs:446`) + **2 tests** (`src/skills/tests.rs:264,288`); 0 llamadores |
| `vanta-memory` no puede construir `SkillStore` | `rg -n "SkillStore" vanta-memory/src` | 2 comentarios (`sink.rs:15,25`), **0 código**: `Embedded` no expone `&StorageEngine` (`src/sdk/builder.rs:385-388`) |
| La API histórica `use_skill` / `extract_skills(ns)` tiene 0 hits | `rg -n "use_skill\|pub fn extract_skills\b" --glob "*.rs" --glob "!target/**" .` | exit 1 (0 matches); lo real es `extract_skills_with_llm` (interna) |
| La spec histórica se borró del árbol | `git cat-file -e 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` → 0 · `... HEAD:...` → 128 | vivía en `Investigacion-plan.md` (borrada en `29d1eefbe`); proponía `extract_skills(namespace)` / `use_skill(namespace, skill_id)` (`:3995`, `:3536-3567`) |
| Ninguna escritura del staging fija TTL | `rg -c "ttl_ms: None" vanta-memory/src/core/skill/conversation_add/sink.rs` | **3 de 3** |
| La defensa anti-drift es solo el prompt | `vanta-memory/src/core/skill/skill_extractor.rs:228-230` | el bloque `existing_skills` se antepone al transcript; no hay verificación posterior contra el store |

Lectura de conjunto: **hay un registro y un buffer, no dos modelos con el mismo peso.**
El registro (core) tiene identidad única, batch atómico, lock optimista y 6 tools; el
buffer (staging) no tiene consumidor, su extractor siempre degrada en producción, su
única defensa anti-drift nunca se puebla y su historial crece sin límite.

## 1. Los dos modelos, campo a campo

| Concepto | Registro core (`src/skills.rs` + `src/sdk/types.rs`) | Buffer staging (`core/skill/conversation_add/`) | Proyectable |
|---|---|---|---|
| Identidad | `(owner_agent, name)` índice único parcial `WHERE is_head` + `skill_id` inmutable | `(scope, name)` derivado del namespace `skills_extract/{scope}` | sí — `scope` ≡ `owner_agent` |
| Versión | `version: u64`, fila inmutable `skill_id~v{N}`, `is_head` | `version_seq: u64`, `prev_version_seq`, puntero «latest» implícito | sí |
| Contenido | `content` + `content_hash: String` (FNV-1a hex) | `content` + `content_hash: u64` (SipHash) | campo sí, **hash no comparable** |
| Metadata | `BTreeMap<String, String>` libre | solo keys de admission (`kind`, `name`, `version_seq`, origin) | subconjunto |
| Retención | `expires_at: Option<u64>` + `KEEP_RECENT = 3` | ninguna | **falta** |
| Cabeza | fila `is_head` + índice `(owner,name)` + puntero `skill_head_id` | el registro `{name}` = último contenido; `_versions` = histórico | sí |
| Escritura | batch atómico `write_backend_batch` + lock optimista (`expected_version`) | upsert por key; cursor escrito al final (at-least-once) | staging más débil |
| Lectura | `get_head`, `get_version`, `list`, `list_versions` | `read_skill`, `list_skill_versions` | sí |

Proyección: **7 de 8 filas** son proyectables; el hash diverge por algoritmo y la
retención no existe. Eso es la base de la decisión D1: el staging es una
*proyección parcial* del registro, no un segundo modelo con vida propia.

## 2. Decisiones

Cada decisión sigue el formato del ADR: opciones con su precio, evidencia medida y
consecuencia. Los números de política (ventanas, gates) son **defaults provisionales**
a calibrar con la métrica de §3, no hechos.

### D1. Modelo único: el registro es el core; el staging es un buffer proyectado

**Decisión.** `SkillRecord`/`SkillStore` (core) es el **único sistema de registro**
de skills. `skills_extract/{scope}` es un **buffer de ingesta** escrito solo por
`SkillCoreSink`; no tiene identidad propia ni puede divergir del registro en campos
que el registro no tenga.

**Reglas que se derivan (contrato del buffer):**

- **B1.** Un campo nuevo en `StoredSkill`/`SkillVersion` exige primero existir en
  `SkillRecord` (el buffer proyecta; no inventa). Los campos de admission
  (`kind`, `name`, origin) son metadata operativa del host, no del modelo.
- **B2.** Ningún código del core referencia el layout del staging (ADR-0070: la
  arista `vantadb → vanta-memory` está prohibida de forma permanente).
- **B3.** Los hashes son **locales a su capa**: el FNV hex del core y el SipHash u64
  del buffer no se comparan ni se migran entre sí.
- **B4.** Una sola constante de retención (`vantadb::skills::KEEP_RECENT`) gobierna
  las dos capas (D5).
- **B5.** La única vía del buffer al registro es la promoción (D4), unidireccional.
- **B6.** Si el buffer no gana consumidor en el horizonte que fije el owner, se
  retira (borrar escritores + namespace) en vez de conservarse como segundo modelo.

**Evidencia.** §0: 6 tools sobre el core vs 1 que degrada siempre; 0 consumidores del
worker; 0 usos de `SkillStore` en `vanta-memory`; ADR-0070 D4 («tipo en
`src/skills.rs`»); `api-contract.md` R-8 (la lógica de negocio vive en el core).

**Consecuencias.** El buffer no puede mejorarse en paralelo al registro: cada mejora
del buffer debe declarar a qué concepto del registro proyecta. `StoredSkill` no es
un DTO par: es la forma serializada de la proyección, y su reemplazo por una vista
de `SkillRecord` en el data plane es deuda con dueño (no se toca en esta tarea).

**Alternativas rechazadas.**

- *Staging canónico*: perdería índice único, batch atómico, lock optimista y los 6
  tools ya cableados; el historial `_versions` no tiene poda ni gate.
- *Dos modelos sincronizados*: un tercer escritor y drift bidireccional; el sink
  ya es el único escritor del buffer y no hay nada que sincronizar.

### D2. Dedup: hash exacto por capa + nombre normalizado como clave secundaria

**Decisión.**

- **Exacto (merge automático):** igualdad de `content_hash` **dentro de la misma
  capa** y del mismo `(owner|scope, name)`. El sink ya lo hace (upsert por hash);
  el registro ya lo hace (`create`/`update` idempotentes).
- **Secundario (detección, no merge):** nombre normalizado (minúsculas, trim,
  colapsar `-`/`_`/espacios) agrupa candidatos para la competición (D3).
- **Fuzzy semántico:** prohibido sin métrica de similitud medida; hoy no existe
  (la única señal sería embeddings, que el staging no guarda: `vector: None`).

**Evidencia.** §0: dos algoritmos de hash distintos (no comparables entre capas);
`content_hash` es el único dedup automático en ambos lados; el extractor no ve el
store (D1/B3), así que el dedup semántico hoy depende del prompt.

**Consecuencias.** El dedup exacto es necesario y no suficiente: no caza
`k8s-crash-triage` vs `kubernetes-crashloop-debug` con el mismo cuerpo. Ese caso lo
resuelve la competición en adopción (D3), no un merge automático.

### D3. Competición: aislada por owner en el registro; resuelta solo en adopción

**Decisión.**

- **En el registro:** mismo `name` con `owner` distinto = **skills distintas**
  (invariante existente, `unique_index_allows_same_name_different_owner`). No hay
  ganador cross-owner: cada agente tiene su biblioteca.
- **Dentro de un owner:** un solo ganador por contenido. Regla determinística:
  1. si existe cabeza `(owner, name)` con el mismo hash → idempotente (gana);
  2. si el mismo owner ya tiene el mismo contenido bajo **otro** nombre → gana el
     nombre canónico, que es **el primero adoptado** y nunca se renombra;
  3. si no hay contenido igual → se crea versión 1.
- **El perdedor nunca se borra automáticamente:** la competición decide a quién se
  *devuelve* y a quién se le *suma versión*, no destruye (el `delete` del registro
  es físico y explícito, `src/skills.rs:413-440`).
- **En el buffer:** la competición se *mide* (nombres distintos con el mismo hash
  de cabeza) y se reporta; el merge es la promoción (D4) del ganador.

**Evidencia.** §0 + `src/skills.rs:264-283` (create: idempotente por hash, conflicto
por nombre ocupado); `src/skills/tests.rs:396-416` (índice único por owner).

**Consecuencias.** Un `adopt` que recibe contenido ya existente devuelve el registro
canónico (posiblemente con otro `name` que el pedido): el contrato lo declara
explícitamente. La alternativa (crear un duplicado por nombre) es exactamente el
library drift que esta tarea ataca.

### D4. Promoción: unidireccional, con gate de calidad y aprobación, desde el data plane

**Decisión.** Promover = copiar la cabeza de un nombre del buffer al registro vía
`SkillStore`. Criterios (todos deben cumplirse; `force` explícito puede saltear G3/G4):

- **G1 Consumida:** la tarea que produjo la cabeza está `done` (el cursor se escribe
  al final, `sink.rs:239-240`).
- **G2 Canónica:** no hay otro nombre del scope con el mismo hash y nombre
  lexicográficamente menor (ganador de D3).
- **G3 Calidad:** `content` ≥ 200 chars, `description` no vacía y distinta del
  contenido, sin marcadores de error del extractor. *Default provisional.*
- **G4 Estable:** `now_ms - updated_at_ms ≥ 24 h` (sin churn reciente).
  *Default provisional.*

**Dónde vive.** En el **data plane** (tool MCP / server), no en `vanta-memory`:
`vanta-memory` solo tiene `Embedded` y el registro exige `&StorageEngine`
(`sink.rs:24-28`, `src/sdk/builder.rs:385-388`). La política (criterios) sí vive en
`vanta-memory/core/skill/`; el transporte en MCP (ADR-0070).

**Idempotencia.** Por `content_hash` del registro: re-promover el mismo contenido →
`idempotent: true`; contenido mejorado → nueva versión (nunca se pisa la cabeza).

**Aprobación.** Manual (humano en el loop) hasta que G3/G4 estén calibrados contra
una métrica de precisión (skills promovidas que sobreviven N días sin corrección).
Promoción automática es una decisión posterior del owner, no un default.

**Nunca.** Promoción automática desde `consolidate_session` en esta tarea: la
cascada TEC-18 archiva conversación, no promueve skills, y el registro no es
escribible desde `vanta-memory` (G4 arriba).

### D5. Poda: una sola constante de retención; nunca la cabeza

**Decisión.**

- **Registro:** `cleanup_expired_versions` conserva cabeza + `KEEP_RECENT` no-cabeza
  (existe, `src/skills.rs:446-481`) pero **no tiene llamador**: se debe cablear un
  sweep (dueño: follow-up en el data plane o el pase de mantenimiento). La cabeza
  jamás se poda por TTL.
- **Buffer:** el último snapshot duplica la cabeza (`sink.rs:179-233` escribe la
  cabeza y el snapshot juntos), así que la ventana equivalente es
  `KEEP_RECENT + 1` snapshots: el de cabeza + `KEEP_RECENT` históricos (la misma
  forma cabeza + 3 del registro). La cabeza (`skills_extract/{scope}/{name}`)
  nunca se borra. Idempotente.
- **Cursors:** una entrada de cursor por tarea; se poda cuando la tarea está
  `done`/`dropped` y supera la edad de retención (default provisional: 30 días).
  *No implementado en el slice* (deuda con dueño, junto con el puente de promoción).
- **Nunca se poda:** una cabeza, el snapshot más nuevo de cada nombre, un snapshot
  citado por una promoción pendiente (guard a agregar con el puente: hoy es vacuo),
  ni ninguna capa `l1/`, `l2/`, `l3/`, `dream/`.
- **Solo borrado físico:** el staging no tiene tombstones y no los gana.
- **Techo declarado:** la poda acota el historial, así que el `prev_version_seq`
  del snapshot más viejo retenido puede apuntar a uno borrado: la promesa de
  `SkillVersion` («reconstruir todo estado») pasa a best-effort tras una poda. Si
  hay que preservar la cadena, el que poda reescribe el `prev` del borde (deuda).

**Evidencia.** §0: el buffer no poda (0 deletes); el core poda pero nadie lo llama;
`KEEP_RECENT = 3` ya es el contrato del registro (`src/skills/tests.rs:516`).

**Consecuencias.** El slice de esta tarea implementa la poda del buffer con la
constante del core (§3). El sweep del registro queda como deuda con dueño.

## 3. El slice implementado (mínimo)

Implementado en `vanta-memory/src/core/dream/mod.rs` (zona exclusiva de la fila),
llamado al final de `consolidate_session`:

```rust
struct StagedSkillCuration {
    skills_scanned: usize,   // nombres del scope
    pruned_versions: usize,  // snapshots borrados (fuera de la ventana)
    duplicate_names: usize,  // nombres extra que comparten hash de cabeza
}

fn curate_staged_skills(
    db: &vantadb::sdk::Embedded,
    scope: &str,
    keep_recent: usize,
) -> Result<StagedSkillCuration, SkillArchiveError>
```

- **Poda:** por cada nombre del scope, se listan sus `_versions`, se ordenan por
  `version_seq` descendente y se borran las que exceden `keep_recent + 1` (el
  snapshot de cabeza + `keep_recent` históricos).
- **Competición (medida):** se agrupa la cabeza de cada nombre por `content_hash`;
  cada grupo de tamaño `n` aporta `n − 1` duplicados. **No borra nada.**
- **Métrica:** los tres contadores se loguean (`tracing::debug`) desde
  `consolidate_session`; es la métrica que el pre-mortem del plan exige («curación
  sin competición ni métrica»).
- **No falla el pase:** `Err` → log y `0` podados; un dream nunca falla por curaduría.
- **Invariantes:** no toca la cabeza, no escribe skills (no duplica el sink), no
  cruza capas, es idempotente (segunda corrida → `pruned_versions = 0`).
- **Por qué esto y no más:** la promoción requiere el data plane (D4) y la
  competición destructiva requiere la decisión del owner (D3). La poda es la única
  pata que puede ejecutarse hoy sobre la única ruta de producción que toca el
  staging (TEC-18), sin API nueva y sin decisión abierta.
- **Por qué vive en `dream/` y no en `core/skill/`:** ADR-0070 fija `core/skill/`
  como casa de la política D4; esto es un pase de mantenimiento de consolidación
  (D8) sobre artefactos derivados, con un solo call site. Si la política crece más
  allá de la retención, se mueve a `core/skill/` con `pub(crate)`.

Tests inline (`mod tests` de `dream/mod.rs`): poda 6 → 4 con cabeza intacta;
segunda corrida 0; duplicado detectado sin borrar; scope vacío → ceros; wiring por
`consolidate_session`.

## 4. Invariantes que este documento fija

1. **Un solo registro.** Ningún componente trata `skills_extract/*` como fuente de
   verdad de skills (B1-B6 de D1).
2. **Sin DTO nuevo.** `StoredSkill`/`SkillVersion` solo pueden proyectar campos de
   `SkillRecord` (B1); un DTO de segunda generación exige ADR.
3. **Hashes locales.** Nunca se compara ni migra un hash entre capas (B3).
4. **Una retención.** `KEEP_RECENT` es la única ventana de versiones de skills (B4).
5. **Promoción unidireccional y aprobada** con gate de calidad (D4); nunca automática
   sin métrica.
6. **Nada se borra sin decisión explícita:** la competición devuelve ganadores, no
   destruye perdedores; la poda solo borra historial fuera de ventana.
7. **El core no sabe del staging** (ADR-0070, prohibición permanente).

## 5. Preguntas al owner (Cierre MGR)

1. **¿Buffer vivo o retirado?** El worker de extracción no tiene consumidor de
   producción. ¿Se cablea al `PipelineWorker` o se retira el staging (B6)?
   *Recomendado: retirar los escritores hasta que exista consumidor; el registro ya
   cubre D4.*
2. **¿Promoción automática o aprobada?** *Recomendado: aprobada hasta medir precisión;
   después, automática solo con gate de calidad estilo `DreamConfig`.*
3. **¿`existing_skills` completo o top-k?** Alimentar el bloque del extractor desde
   el registro del owner: lista completa (hoy ≤ decenas) o búsqueda por relevancia.
   *Recomendado: completo con el límite existente (`prefix_skills_limit = 20`).*
4. **¿Dónde corre el sweep de TTL del registro?** Hoy `cleanup_expired_versions` no
   tiene llamador. *Recomendado: en el mismo pase de mantenimiento del dream vía
   data plane, no en el core por timer.*
5. **¿La familia `BugFixPattern` entra a la curación?** Se guarda como skills de
   `owner="bugfix"` con nodos de grafo por registro. *Recomendado: sí, dedup por
   identidad semántica (síntoma+causa+fix normalizados) en MGR-24.*

## 6. Handoff

- **MGR-15** (minería de patrones, depende de esta): la promoción de lecciones usa
  D4 tal cual (`metadata.reflection.source_ids` es la procedencia; el registro es
  el destino vía data plane).
- **MGR-23** (ADRs automáticas, depende de esta): las convenciones promovidas son
  skills del registro; aplican B1 y D4.
- **MGR-08** (consolidación): la curaduría corre en el pase de dream; si MGR-08
  cambia el contrato de `consolidate_session`, esta llamada es un punto de merge
  conocido (3 líneas + log).
- **MGR-24**: la familia bugfix queda con la pregunta 5.
