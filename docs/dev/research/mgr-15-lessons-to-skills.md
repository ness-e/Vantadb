---
title: "MGR-15 — Promoción de lecciones a skills y política de retención de reflection/"
kind: research
status: active
description: "Verifica premisas de MGR-15 (MGR-07/08 cerradas, refs snapshots/export refutadas), define el contrato determinista de promoción de lecciones a SkillStore (IDs estables, dedup vía query_bugfix, quality gate), fija la retención de reflection/ con KEEP_RECENT y documenta el slice mínimo aplicado."
tags: [vantadb, memory, reflection, skills, bugfix, retention, mgr-15]
---

# MGR-15 — Promoción de lecciones a skills y política de retención de `reflection/`

> **Origen:** fila `MGR-15` ([Backlog](../Backlog.md), programa MGR, AM9/D8) · Plan [Batch 6/6](../plans/archive/2026-12-21-batch-06-residuales-y-docs.md) Task 10 (Wave 1, waiver **B6-A4**).
> **Contexto previo:** [MGR-07](./mgr-07-skill-curation.md) (modelo único de skills y `KEEP_RECENT`), [MGR-08](./mgr-08-consolidation.md) (escalera L0→L1→dream→promoción→L2→L3), [MGR-09](./MGR-09-retention-policy.md) (retención estructural vs TTL), [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) (regla de tres capas).
> **Principio epistémico:** este documento separa hechos verificados en disco, decisiones de contrato y propuestas pendientes de Gate D / decisión del owner.

## Contenido

- [§0 Evidencia medida y refs corregidas](#0-evidencia-medida-y-refs-corregidas)
- [§1 Estado real de dependencias y piezas reutilizables](#1-estado-real-de-dependencias-y-piezas-reutilizables)
- [§2 Contrato de promoción determinista (lecciones → skills)](#2-contrato-de-promoción-determinista-lecciones--skills)
- [§3 Política de retención y poda de `reflection/`](#3-política-de-retención-y-poda-de-reflection)
- [§4 Slice mínimo implementado](#4-slice-mínimo-implementado)
- [§5 Invariantes y riesgos](#5-invariantes-y-riesgos)
- [§6 Cierre MGR](#6-cierre-mgr)

## 0. Evidencia medida y refs corregidas

Verificación directa sobre el árbol en disco (2026-12-26). Se corrigen las citas desfasadas o refutadas del Backlog y del plan.

| Afirmación / cita previa | Veredicto | Ubicación real verificada |
|---|---|---|
| `MGR-07` y `MGR-08` «pendientes» (riesgo 1 del plan) | **Superado en disco** | `MGR-07`: `docs/dev/tasks/MGR-07.md` (`Estado: ✅ COMPLETED`, commit `818f67d0c`, `docs/dev/avance/activo/vanta-memory.md:748`) y [mgr-07-skill-curation.md](./mgr-07-skill-curation.md). `MGR-08`: `docs/dev/tasks/complete/MGR-08.md` (`status: completed`) y [mgr-08-consolidation.md](./mgr-08-consolidation.md). |
| «Refs código: `snapshots`, `export`» (Backlog `MGR-15`) | **Refutado** | No pertenecen al subsistema de lecciones/skills: viven en `src/cli_handlers/snapshot.rs:8` (`cmd_snapshot_create`), `src/cli_handlers/snapshot.rs:38` (`cmd_snapshot_list`), `src/sdk/builder.rs:520,526`, y `src/cli_handlers/export_md.rs:262` (`cmd_export_md`). |
| `utils/backup.rs:39` (plan Task 10) | **Ruta inexistente** | `utils/backup.rs` no existe; el handler real es `src/cli_handlers/backup.rs` (backup/restore con `MANIFEST.json`, ajeno a promoción de lecciones). |
| `SkillRecord` en `src/sdk/types.rs:644` (plan Task 10) | **Línea desfasada** | `SkillRecord` vive en `src/sdk/types.rs:674` (12 campos). |
| `SkillStore`, `BugFixPattern`, `record_bugfix`, `query_bugfix` | **Confirmado** | `src/skills.rs`: `BugFixPattern:41`, `KEEP_RECENT:69`, `SkillStore:72`, `record_bugfix:495`, `query_bugfix:617`, `query_bugfix_by_file:688`, `fnv1a_64:1007`. |
| `DreamRun` y promoción con quality gate | **Confirmado** | `vanta-memory/src/core/dream/mod.rs`: `DreamRun:205`, `plan_promotion:848`, `promote_dream_run:1144`, `consolidate_session:1349`, `curate_staged_skills:1586`, `generate_run_id:1648`. |
| `reflection/` escribe sin promoción ni poda | **Confirmado (pre-slice)** | `vanta-memory/src/core/reflection/mod.rs`: invariante 4 (`:31-37`), `lesson_id:289` (`DefaultHasher`), `reflection_namespace:300`, `write_reflection_run:312` (`ttl_ms: None`), `load_reflection_run:334`, `reflect_session:424`. **0** callers de producción (`vanta-memory/tests/reflection.rs` es el único llamador). |
| `vantadb-mcp` genera IDs no deterministas en `bugfix_record` | **Confirmado (gap)** | `vantadb-mcp/src/skills.rs:291-299`: si falta `id`, usa `bf_{unix_ms}`. |
| `record_bugfix` duplicaba nodos causales en reintento idempotente | **Confirmado y corregido (§4)** | `src/skills.rs:530-599`: aunque `self.create(input)?` devolvía `idempotent == true`, seguía generando 3 nodos con `rand::random::<u128>()`. |
| `vanta-memory` no puede instanciar `SkillStore` | **Confirmado** | `src/sdk/builder.rs:385-388`: `Embedded::skill_store` requiere `&StorageEngine`, que `Embedded` no expone hacia `vanta-memory`. |

> **Descarte explícito:** las referencias `snapshots`, `export` y `backup` quedan fuera de `MGR-15`. Copiar o exportar registros no constituye promoción de lecciones a conocimiento operativo ni minería de patrones.

## 1. Estado real de dependencias y piezas reutilizables

La arquitectura actual ya provee tres piezas complementarias que no deben duplicarse:

1. **Registro canónico de skills (`vantadb::skills::SkillStore`):**
   - Persiste versiones inmutables con índice único parcial `(owner_agent, name) WHERE is_head`, batch atómico y lock optimista (`src/skills.rs:1-22`).
   - `BugFixPattern` + `record_bugfix` / `query_bugfix` / `query_bugfix_by_file` ya cubren la minería de patrones bug→fix con grafo causal (`caused_by` y `resolved_by`) bajo `owner_agent = "bugfix"`.
   - `KEEP_RECENT = 3` (`src/skills.rs:69`) es la única constante compartida de retención (MGR-07 B4/D5).
2. **Consolidación revisable (`vanta_memory::core::dream`):**
   - `consolidate_session` nunca muta `l1/<session>`; persiste `DreamRun` (`consolidated`, `merged_ids`, `contradicted_ids`) en `dream/<session>/<run_id>`.
   - `plan_promotion` (dry-run por defecto en MCP `dream_promote`) y `promote_dream_run` aplican un quality gate fail-closed y cuarentena T1b para registros derivados.
   - `curate_staged_skills` (`dream/mod.rs:1566`) ya demuestra el patrón de mantenimiento acotado al final de `consolidate_session` usando `vantadb::skills::KEEP_RECENT`.
3. **Reflexión sobre episódica (`vanta_memory::core::reflection`):**
   - `reflect_session` lee solo episodios activos (`read_active_session_records`, `FIND-659`), exige `min_episodic = 3` (`NotEnoughMaterial`), y produce lecciones `WorkMethod` deterministas con `metadata.reflection.source_ids` (o mediante `Reflector` opcional).
   - Escribe exclusivamente en `reflection/<sanitized_session>/<run_id>/run.json` con `ttl_ms: None`.
   - Sigue sin consumidor productivo ni scheduler (`FIND-290` residuales (b) y (c)).

## 2. Contrato de promoción determinista (lecciones → skills)

Esta sección especifica cómo una lección de `reflection/` (o un post-mortem estructurado de `DreamRun`) se promueve a `SkillStore` sin duplicar `query_bugfix`, sin inventar un segundo registro y respetando [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md).

### 2.1 Ubicación (ADR-0070 y MGR-07 D4)

- **Política y selección de candidatos:** `vanta-memory` (lee `ReflectionRun` / `DreamRun`, aplica filtros y gates, nunca toca `StorageEngine`).
- **Persistencia canónica:** `vantadb::skills::SkillStore` (único sistema de registro, `MGR-07` D1).
- **Puente / ejecución de la promoción:** **data plane** (`vantadb-mcp` o `vantadb-server`), porque posee `Arc<StorageEngine>` y construye `SkillStore`. No se añade un puente directo `vanta-memory → SkillStore` porque `Embedded` no expone `&StorageEngine` (exponerlo exigiría Gate D).

### 2.2 IDs deterministas (prohibidos reloj y `DefaultHasher` para el registro)

| Capa | Estado actual | Regla de contrato para promoción |
|---|---|---|
| `reflection::lesson_id` (`reflection/mod.rs:289`) | `std::collections::hash_map::DefaultHasher` (`reflect-{:016x}`) | Estable solo dentro del proceso/versión de Rust. **No** usar su salida como ID permanente en `SkillStore` sin re-hash estable. |
| `vantadb-mcp/src/skills.rs:291-299` | Fallback `bf_{unix_ms}` cuando se omite `id` | **No determinista.** Dos ejecuciones sobre el mismo bug crean entradas distintas. |
| `SkillStore` (`src/skills.rs:995`) | `fnv1a_64` hex sobre `content` | Hash local de idempotencia (`MGR-07` B3). **No comparable** contra el `DefaultHasher` u64 del buffer `skills_extract/*`. |

**Contrato propuesto para el puente de promoción (sin cambiar firmas de `vantadb`):**

1. **Promoción como `BugFixPattern` (post-mortems / incidentes con causa raíz):**
   - Clave canónica normalizada: `trim().to_lowercase()` + colapso de whitespace de `(symptom, root_cause, fix_summary)`.
   - `id` determinista: `bf_<hex16>` calculado con hash estable cross-plataforma (FNV-1a 64-bit o SHA-256 truncado a 64 bits; **nunca** timestamp ni `DefaultHasher`).
2. **Promoción como skill procedimental general (`SkillCreateInput`):**
   - `owner_agent`: agente o ámbito destino explícito (nunca vacío; aislado por owner según `MGR-07` D3).
   - `name` determinista: `lesson_<scene_slug>_<hex16>` derivado del hash estable de `(scene_name, source_ids ordenados)`.
   - `metadata` obligatoria de procedencia: `category = "lesson"`, `reflection_run_id`, `session_id`, `source_ids` (JSON array ordenado), `runner_label` (`"none"` o modelo sintetizador).

### 2.3 Deduplicación contra `query_bugfix` (sin duplicar búsqueda)

Antes de invocar `SkillStore::record_bugfix` o `SkillStore::create`, el puente del data plane **reutiliza** la superficie existente:

1. **Exacta por `(owner_agent, name)` + `content_hash`:** ya resuelta de forma atómica por `SkillStore::create` (`idempotent = true`). Con el fix de §4, `record_bugfix` tampoco duplica los 3 nodos del grafo causal en reintentos idempotentes.
2. **Semántica/estructural básica para `BugFixPattern`:** llamar a `SkillStore::query_bugfix(&symptom)` (sin reimplementar otro matcher). Si existe un patrón existente cuya tupla normalizada `(symptom, root_cause, fix_summary)` coincide (o cuyos `files_touched` coinciden con la misma causa raíz), **no** se crea un registro nuevo: se devuelve el patrón canónico existente (el primero adoptado, `MGR-07` D3) o se exige revisión humana.
3. **Resolución de conflictos de nombre:** si `SkillStore::create` devuelve `Error::ExecutionConflict` (mismo `(owner_agent, name)` con distinto contenido), la promoción **no** pisa la cabeza; se propone `update` versionado solo tras aprobación explícita (o se rechaza en modo automático).

### 2.4 Quality gate y aprobación (dry-run por defecto)

Adoptando el contrato de `MGR-07` D4 y `dream_promote` (`vantadb-mcp/src/dreams.rs:255-276`):

| Gate | Regla | Fallo |
|---|---|---|
| **G1 — Procedencia activa** | `source_ids` no vacío; todos los episodios citados proceden de `read_active_session_records` (sin `superseded_by`, `FIND-659`). | Rechaza la promoción (`skipped_reason = "missing_or_superseded_provenance"`). |
| **G2 — Material mínimo** | `episodes_scanned >= ReflectionConfig::min_episodic` (default `3`); para `BugFixPattern`, `symptom`, `root_cause` y `fix_summary` no vacíos. | Rechaza (evita lecciones vacías o ruido de un solo turno). |
| **G3 — Calidad de contenido** | `content` ≥ 200 chars y `description` distinta del cuerpo (hereda default provisional de `MGR-07` D4 hasta calibrar). | Marca como candidato no apto (`dry_run` lo reporta; `force` explícito reservado al operador). |
| **G4 — Anti-duplicación** | Pasa verificación contra `query_bugfix` / `content_hash` (§2.3) y, si proviene de `DreamRun`, sin contradicciones abiertas en la escena (`contradicted_ids`). | Devuelve `NOOP`/`DUPLICATE` en vez de crear copia. |
| **G5 — Aprobación explícita** | El futuro tool MCP/server opera con `dry_run: true` por defecto (modelo `dream_promote`). La promoción automática queda apagada hasta medir precisión (skills promovidas que sobreviven sin reversión ni corrección). | Sin `dry_run: false`, cero mutaciones en `SkillStore`. |

### 2.5 Reflexión de doble bucle (SECI / ba)

- **Bucle simple (operativo):** `L0 → L1 → dream (dry-run/promote) → recall`.
- **Bucle doble (procedural):** `L1 episódica activa → reflection/<session>/<run_id> (lecciones con source_ids) → gate G1–G5 + dedup query_bugfix → SkillStore (registro único versionado) → consulta operativa`.
- Ningún paso del bucle doble modifica `l1/<session>` ni borra registros fuente; la trazabilidad se preserva en `metadata.reflection.source_ids` y en las aristas `caused_by`/`resolved_by` de `record_bugfix`.

## 3. Política de retención y poda de `reflection/`

### 3.1 Problema medido

`reflect_session` genera un namespace nuevo `reflection/<sanitized_session>/<run_id>` en cada invocación (`reflection/mod.rs:300,314`), con `ttl_ms: None`. Como `run.json` se escribe por corrida y ningún worker ni scheduler lee o poda ese prefijo, el almacenamiento crece proporcionalmente a `sesiones × pases`, no al uso real (`reflection/mod.rs:31-37`).

### 3.2 Regla de retención adoptada

| Parámetro | Valor / decisión | Justificación |
|---|---|---|
| **Mecanismo** | Poda por conteo por sesión (`prune_reflection_runs`) | Consistente con [MGR-09](./MGR-09-retention-policy.md): `ttl_ms: None` evita expiración silenciosa por reloj cuando una sesión pasa semanas inactiva. |
| **Ventana retenida** | `vantadb::skills::KEEP_RECENT` (`3` corridas más recientes por sesión) | Una sola constante de retención para artefactos derivados de skills y lecciones (`MGR-07` B4/D5). |
| **Criterio de ordenamiento** | `(ended_at_ms DESC, run_id DESC)` leído desde `run.json` | **Crítico:** `generate_run_id` (`dream/mod.rs:1648`) trunca `now_ms` a 32 bits (`now_ms & 0xFFFF_FFFF`), que da la vuelta cada ~49,7 días. Ordenar por `run_id` solo borraría corridas más nuevas tras un wrap-around. |
| **Aislamiento de prefijo** | `format!("reflection/{}/", sanitize_component(session_id, 128, false))` y rechazo de sufijos vacíos o con `/` | Evita colisiones entre sesiones con prefijo común (p. ej. `sess-1` vs `sess-10`) y sub-namespaces inesperados. |
| **Entradas corruptas / vacías** | Se omiten sin borrar (best-effort) | Espeja `list_dream_runs` (`dream/mod.rs:679`): no destruye auditoría ilegible y tolera namespaces vacíos cuya clave `run.json` ya fue borrada. |
| **Idempotencia** | Segunda corrida inmediata devuelve `Ok(0)` | `list_namespaces` puede seguir listando namespaces vacíos; el `get("run.json")` retorna `None` y los ignora. |
| **Frontera de borrado** | Solo borra `run.json` dentro de `reflection/<session>/<run_id>` | Nunca toca `l1/`, `dream/`, `skills_extract/`, ni otras sesiones. |
| **Dónde corre** | Al final de `consolidate_session` (`vanta-memory/src/core/dream/mod.rs`), junto a `curate_staged_skills` | `reflect_session` no poda al escribir (evita sorpresas dentro de una misma sesión). `consolidate_session` ejecuta la poda en modo best-effort: `Ok` se registra en `tracing::debug!` y `Err` en `tracing::warn!` (nunca hace fallar el dream). |

### 3.3 Techo declarado de esta política

- Si un host invoca `reflect_session` de forma periódica **sin** ejecutar nunca `consolidate_session` (ni el futuro scheduler `WIRE-15`), `reflection/` seguirá creciendo hasta que corra un dream o el host llame a la poda.
- El borrado es `db.delete(&ns, "run.json")` (mismo patrón que `discard_dream_run` en `dream/mod.rs:736`): el contenido queda eliminado y un namespace vacío puede permanecer en `list_namespaces()` sin coste de payload.
- Si una sesión tiene menos o igual corridas que `KEEP_RECENT`, no se elimina nada.
- Si un futuro puente mantiene una referencia a un `run_id` pendiente de promoción, deberá excluir ese `run_id` antes de podar (hoy vacuo mientras no exista dicho puente, análogo a `MGR-07` D5).

## 4. Slice mínimo implementado

Cambios estrictamente aditivos y sin alterar ninguna firma pública (`tests/api/public-api.txt` intacto; cero `pub fn` nuevas en `vanta-memory`; cero `unwrap()`/`expect()` en código de producción):

1. **`src/skills.rs` (`record_bugfix`):**
   - Retorno temprano `if result.idempotent { return Ok(result); }` tras `self.create(input)?`.
   - Evita crear 3 nodos aleatorios huérfanos (`sym_node`, `root_node`, `fix_node`) y 4 aristas duplicadas en cada reintento idempotente.
2. **`vanta-memory/src/core/reflection/mod.rs` (`prune_reflection_runs`):**
   - Nueva función `pub(crate) fn prune_reflection_runs(db: &vantadb::sdk::Embedded, session_id: &str, keep_recent: usize) -> Result<usize, ReflectionError>`.
   - Ordena por `(ended_at_ms, run_id)` descendente (inmune al wrap de 32 bits de `generate_run_id`), aísla prefijo exacto, omite corruptos y namespaces vacíos, y es idempotente.
   - Actualiza el comentario de invariante 4 y el doc de `reflect_session` para reflejar el mantenimiento en `consolidate_session`.
3. **`vanta-memory/src/core/dream/mod.rs` (`consolidate_session`):**
   - Invoca `crate::core::reflection::prune_reflection_runs(db, session_id, vantadb::skills::KEEP_RECENT)` inmediatamente después de `curate_staged_skills`, logueando `pruned_reflection_runs` en `tracing::debug!` y sin fallar el pase de dream ante errores.
4. **Tests añadidos:**
   - `vanta-memory/tests/adr_bugfix_tests.rs`: `test_record_bugfix_idempotent_retry_does_not_duplicate_graph_nodes` (1ra llamada crea 3 nodos; 2da retorna `idempotent == true` y mantiene exactamente 3 nodos).
   - `vanta-memory/src/core/reflection/mod.rs` (`mod tests`): prueba de retención con `KEEP_RECENT`, wrap-around de 32 bits en `now_ms`, omisión de `run.json` corrupto, aislamiento `sess-1` vs `sess-10`, omisión de sub-namespaces anidados, `session_id` vacío e idempotencia.
   - `vanta-memory/tests/dreaming.rs`: integración verificando que `consolidate_session` poda `reflection/<session>/*` a `KEEP_RECENT` sin tocar `l1/<session>` ni otras sesiones.

## 5. Invariantes y riesgos

| Riesgo | Estado / Mitigación |
|---|---|
| `DefaultHasher` usado en `reflection::lesson_id` no es estable entre versiones de Rust | Documentado en §2.2; el contrato de promoción exige FNV-1a 64 o SHA-256 truncado para el ID en `SkillStore`. No se cambió `lesson_id` aquí para evitar churn ajeno. |
| `vantadb-mcp/src/skills.rs:291-299` usa `bf_{unix_ms}` cuando falta `id` | Documentado en §2.2; pendiente de follow-up en el MCP (fuera de zona de este slice). |
| Reintento de `record_bugfix` duplicaba nodos de grafo | **Corregido** en `src/skills.rs` y fijado por test. **Techo declarado (R2):** si `create()` confirma y un `engine.insert()` posterior falla/crashea, el reintento devuelve `Ok(result)` sin reparar los nodos faltantes (`query_bugfix` lee metadata de `SkillStore`, no nodos); reparación completa requiere IDs deterministas derivados de `pattern.id` + batch upsert. |
| `prune_reflection_runs` con `keep_recent == 0` | **Protegido en runtime (R2):** devuelve `Ok(0)` con `tracing::warn!` en vez de borrar todas las corridas en builds `release`. |
| Crecimiento `sesiones × pases` en `reflection/` | **Mitigado** cuando corre `consolidate_session` (`KEEP_RECENT = 3`); sigue pendiente el wiring de `reflect_session` en scheduler (`FIND-290` / `WIRE-15`). |
| Gate D por puente `vanta-memory → SkillStore` | **Respetado y frenado:** no se expuso `&StorageEngine` en `Embedded` ni se añadió `pub fn` nueva. El puente pertenece al data plane (`vantadb-mcp` / server). |
| Duplicar `query_bugfix` | **Evitado:** el contrato (§2.3) reutiliza `SkillStore::query_bugfix` directamente. |

## 6. Cierre MGR

### Resumen de alcance

- **Cerrado en `MGR-15`:** verificación de premisas en disco (MGR-07/08 cerradas, descarte de refs refutadas `snapshots`/`export`/`utils/backup.rs`), especificación de promoción determinista (IDs estables, dedup contra `query_bugfix`, gates G1–G5, `dry_run` por defecto), política explícita de retención de `reflection/` con `KEEP_RECENT`, fix idempotente en `src/skills.rs::record_bugfix`, implementación de `prune_reflection_runs` wired en `consolidate_session`, y tests.
- **No implementado (bloqueado por Gate D / fuera de alcance):** tool MCP de promoción `reflection → SkillStore`, reemplazo del fallback `bf_{unix_ms}` en `vantadb-mcp/src/skills.rs`, cambio de `lesson_id` a hash estable cross-versión, y wiring de `reflect_session` en `PipelineWorker` (`FIND-290`).

### Preguntas al owner (Gate D potencial)

1. **Q1 — ¿Exponer un tool MCP de promoción (`lesson_promote`) en el data plane?** *Recomendado: sí*, con `dry_run: true` por defecto (espejo de `dream_promote`), reutilizando `SkillStore::query_bugfix` y `record_bugfix`/`create`. No requiere romper `Embedded` en `vantadb`.
2. **Q2 — ¿Reemplazar el fallback `bf_{unix_ms}` de `vantadb-mcp/src/skills.rs:291-299` por `bf_<fnv1a64>` determinista?** *Recomendado: sí*, en un PR separado de `vantadb-mcp`.
3. **Q3 — ¿Migrar `reflection::lesson_id` de `DefaultHasher` a FNV-1a 64-bit o SHA-256 truncado?** *Recomendado: sí antes de promover lecciones reales*, si se quiere que el ID de `ReflectionRun` coincida entre versiones de Rust y sea la semilla directa del nombre en `SkillStore`.
4. **Q4 — ¿Cablear `reflect_session` en `PipelineWorker` / scheduler (`FIND-290` / `WIRE-15`)?** *Recomendado: solo después de Q1*, o manteniendo `consolidate_session` como ejecutor de la poda para que la retención nunca quede huérfana.
5. **Q5 — ¿Se confirma `KEEP_RECENT = 3` como ventana definitiva para `reflection/` o se prefiere un límite mayor / configurable?** *Recomendado: mantener `KEEP_RECENT` compartido hasta medir volumen real en sesiones activas.*

### Follow-ups propuestos

| # | Follow-up | Qué entrega | Depende de |
|---|---|---|---|
| 1 | `vantadb-mcp`: `bugfix_record` determinista | Reemplazar fallback `bf_{unix_ms}` por hash FNV-1a 64-bit de `(symptom, root_cause, fix_summary)` normalizados + test de idempotencia MCP. | Q2 |
| 2 | `vanta-memory`: hash estable en `lesson_id` | Cambiar `DefaultHasher` por hash estable cross-plataforma (`fnv1a` o `sha2`) en `reflection/mod.rs`. | Q3 |
| 3 | Data plane: tool `lesson_promote` (dry-run por defecto) | Leer `ReflectionRun`, aplicar gates G1–G5 y dedup `query_bugfix`, promover a `SkillStore` solo con `dry_run: false`. | Q1, 2 |
| 4 | Guard de retención para corridas pendientes | Excluir `run_id`s citados por una promoción pendiente en `prune_reflection_runs`. | 3 |
| 5 | Scheduler `reflect_session` (`FIND-290` / `WIRE-15`) | Encolar reflexión periódica respetando `min_episodic` y la poda en `consolidate_session`. | Q4 |

## Fuentes

- Código verificado (2026-12-26): `src/skills.rs`, `src/sdk/types.rs:674`, `src/sdk/builder.rs:385-388,520,526`, `src/cli_handlers/snapshot.rs`, `src/cli_handlers/export_md.rs:262`, `src/cli_handlers/backup.rs`, `vanta-memory/src/core/reflection/mod.rs`, `vanta-memory/src/core/dream/mod.rs`, `vanta-memory/src/services/pipeline_worker.rs:630-665`, `vantadb-mcp/src/skills.rs:280-360`, `vantadb-mcp/src/handlers/tools.rs:2010-2045`, `vantadb-mcp/src/dreams.rs`.
- Docs internos: [mgr-07-skill-curation.md](./mgr-07-skill-curation.md), [mgr-08-consolidation.md](./mgr-08-consolidation.md), [MGR-09-retention-policy.md](./MGR-09-retention-policy.md), [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md), `docs/dev/tasks/MGR-07.md`, `docs/dev/tasks/complete/MGR-08.md`.
