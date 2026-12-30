---
title: "Proof-of-write: admisión de escrituras y gobernanza de la memoria"
kind: plan
status: archived
description: "Diseño de implementación del milestone proof-of-write: contrato de admisión, clasificación contenido/instrucción, disparadores de cuarentena, strict mode y audit por defecto en la superficie de memoria, benchmark y ejemplo end-to-end público. Da forma a FIND-972..FIND-976."
tags: [vantadb, plan, proof-of-write, write-governance, memory-lifecycle, receipts, quarantine]
---

# Proof-of-write: admisión de escrituras y gobernanza de la memoria

> **Inicio:** 2026-12-04
> **Estado:** ✅ T1-T11 completadas (2026-12-08) — FIND-972..976 y FIND-307 cerradas con `Medición:`; bench publicado en BENCHMARKS.md §31; harness contract 13/13.
> **Filas:** [`FIND-972`](../Backlog.md) … [`FIND-976`](../Backlog.md)
> **Origen:** revisión de gobernanza de escrituras del 2026-12-04 + decisiones del owner del mismo día.

**Regla del lote:** **todas las tareas (T1–T11) se ejecutan** en el orden de §9.1, sin triage diferido: ninguna se descarta por criterio del orquestador. Esta sesión entrega el diseño y la verificación de premisas contra `HEAD` (no ejecuta builds ni tests); los comandos de §11 los corre el owner. Cada tarea cierra solo con su criterio binario y la medición correspondiente — nada se marca completo por "parece que funciona".

## Decisiones del owner (inputs, no se reabren)

| # | Decisión | Consecuencia en esta spec |
|---|---|---|
| D1 | Sin firma criptográfica en receipts. | El contrato declara: el receipt prueba **no-alteración** (integridad + referencia a la cadena WAL), **no autoría**. Sin claves, sin firmas, sin identidad. |
| D2 | Gobernanza obligatoria **solo** en la superficie de memoria (`db.memory.*` + escrituras internas del pipeline vanta-memory L0→L3). El engine crudo queda opt-in por rendimiento. | El perímetro se define por punto de entrada, no por backend. Los benchmarks son promesa pública. |
| D3 | Admisión v1 por reglas declaradas: aceptar / rechazar / cuarentenar con razones tipadas. Clasificación declarada por el escritor (`content`/`instruction`/`unclassified`), instrucciones solo desde orígenes en allowlist, disparadores automáticos de cuarentena. **No-goal:** detección automática de prompt injection. | La política es determinista y pura. Nada de LLM en el camino de escritura. El límite se publica, no se presenta como trabajo pendiente. |
| D4 | El milestone público se llama **proof-of-write**. | Ningún documento de esta campaña usa taxonomía interna. |

Si una tarea de esta spec entra en conflicto con D1–D4, la tarea está mal diseñada.

---

## 0. Resumen

El claim público queda partido en dos, porque son dos garantías distintas:

1. **Integridad del dato escrito** — un `put_certified` emite un recibo que liga el contenido del registro con sha256 y referencia la cadena WAL. Verificable con `verify_write_receipt`. No prueba autoría (D1).
2. **Gobernanza de la escritura** — toda mutación de la superficie de memoria pasa por una decisión de admisión (`admit` / `reject` / `quarantine`), auditada antes del commit, con política declarada y razones estables. El engine crudo no paga este coste.

Lo que sigue sin ser cierto y el contrato debe decirlo con esas palabras: **nada autentica al escritor**. Un actor con acceso al almacenamiento puede reescribir y recomputar hashes. La gobernanza evita rutas accidentales y hace el linaje auditable; no es un control de acceso adversarial.

---

## 1. Estado medido (por qué existe esta spec)

| Hueco | Evidencia medida | Consecuencia |
|---|---|---|
| Audit opcional por construcción | `src/sdk/builder.rs:256-264`: *"Record an audit event if an audit log is configured; no-op otherwise. Audit failures are logged and never fail the business operation"*; `init_audit` (`:506-525`) devuelve `None` sin `audit_log_path` y degrada a `warn!` si el fichero no abre (`:520`); `Config::default().audit_log_path = None` (`src/config.rs:539`). | Una escritura sin audit es indistinguible de una auditada. |
| No existe strict mode de escritura | `rg -n strict src/config.rs` → solo `strict_embeddings` (`:442`, embeddings). | No hay forma de pedir "rechaza en vez de aceptar y degradar". |
| No existe política de admisión de escrituras | `rg -i admission src` → `src/governor.rs:4` (presupuesto de *query*), `src/executor.rs:386` (presión de memoria), `src/cost_estimator.rs:99`, `src/utils/duplicate_prevention.rs:38`. Ninguno es el write path. | El único filtro es validación de forma, no de política. |
| No hay clasificación contenido/instrucción | `MemoryInput` (`src/sdk/types/record.rs:184`) y `MemoryRecord` (`:324`) no tienen campo ni metadato reservado de clase; `rg -n 'content_kind\|record_kind' src/sdk/types/record.rs` → 0. | Una instrucción y un dato se persisten igual. |
| Cuarentena solo por petición explícita | El write path entra a cuarentena solo con `input.quarantine == true` (`src/sdk/api/memory.rs:1255-1261`, `reason=explicit_write`; batch `:1653`, `system:put_batch`). `enter_quarantine(` tiene 2 call sites fuera de su definición: `:2926` (`quarantine_apply`) y `src/sdk/serialization/impl_export.rs:498` (import masivo). | No hay disparador automático desde una decisión de política. |
| Sin número del coste de gobernar | `rg -l -i 'receipt\|attestation' benches/` → 0 de 24 ficheros. | El default no se puede mover sin medir. |
| Sin evidencia pública reproducible | `examples/rust/` tiene 4 ejemplos (`basic`, `concurrent`, `graphrag`, `hybrid`), ninguno de recibos/cuarentena; el ejemplo de `docs/api/WRITE_RECEIPTS.md:84-119` usa hashes `"…64 hex chars…"`. | El claim no se puede ejecutar en 10 minutos. |

### 1.1 Traza crítica: ¿el pipeline L0→L3 pasa por `db.memory.put`?

**Sí, en todos los escritores del pipeline.** `db.put(...)` sobre `Embedded` resuelve a `Embedded::put` (`src/sdk/api/memory.rs:1401`), que es la superficie gobernada. Evidencia por etapa:

| Etapa | Escritor | Camino medido | ¿Superficie? |
|---|---|---|---|
| L0 capture | `vanta-memory/src/core/conversation/l0_recorder.rs:363,475,541` | `self.db.put(MemoryInput { … })` | Sí |
| L1 write | `vanta-memory/src/core/record/l1_writer.rs:748 → 767 → 781` | `put_record` → `put_record_with_options` → `db.put(record_input(…))` | Sí |
| Scenes | `vanta-memory/src/core/scene/scene_index.rs:218` | `db.put(MemoryInput { … })` | Sí |
| Dream / promoción | `vanta-memory/src/core/dream/mod.rs:556` y `:991` | `db.put(…)` / `put_record_with_options(…)` | Sí |
| Persona | `vanta-memory/src/core/persona/persona_generator.rs:462` | `db.put(MemoryInput { … })` | Sí |
| Skills (pipeline) | `vanta-memory/src/core/skill/conversation_add/sink.rs:132,233,278` | `self.db.put(MemoryInput { … })` | Sí |
| L3 axiom | `vanta-memory/src/core/record/cascade_forget.rs:129 → 162` | `put_l3_axiom` → `put_record` → `db.put` | Sí |
| Resto (seed, reflexión, profile sync, offload, context/spill, checkpoint, erasure, ontología, generation log) | `seed/mod.rs:240,286`; `reflection/mod.rs:313`; `profile_sync.rs:164`; `offload/storage.rs:48,155`; `offload/state_manager.rs:65,173`; `context_engine/spill.rs:102,315,426`; `utils/checkpoint.rs:141`; `utils/erasure.rs:133`; `ontology/mod.rs:169,205`; `memory_generation_log/store.rs:37` | `db.put(MemoryInput { … })` | Sí |

**Bypass real, medido:** no está en el pipeline, está en la superficie pública de skills. `vantadb::skills::SkillStore::new(&StorageEngine)` escribe con el engine crudo y se usa en `vantadb-mcp/src/skills.rs:262`, `vantadb-server` (p. ej. `vantadb-server/tests/e2e.rs:486`) y `src/skills/tests.rs:37`. No pasa por `db.memory.*`.

**Cierre:** no se puede afirmar "todos los skills están gobernados". Se declara `vantadb::skills` como superficie engine-raw opt-in en el contrato, y se deja como trabajo posterior (fila aparte si el owner quiere gobernarla). El pipeline de vanta-memory sí queda gobernado porque usa el sink de `sink.rs`, que ya escribe por `db.put`.

### 1.2 Trampa 1: `put` y `put_batch` no comparten camino

El comentario de `put_one` dice *"Used by both `put()` and `put_batch()`"* (`src/sdk/api/memory.rs:1020-1021`), pero la medición lo desmiente: `rg -n 'put_one\(' src/sdk/api/memory.rs` devuelve la definición (`:1022`) y un único call site, `:1403`, dentro de `put`. `put_batch` (`:1518`) llama a `put_batch_inner` (`:1540`), que valida y luego llama a `engine.batch_insert_with_opts` (`:1743`) sin pasar por `put_one`.

Consecuencia: **un hook solo en `put_one` deja `put_batch` abierto**. La spec exige gate en ambos y corrige el comentario.

### 1.3 Trampa 2: un rechazo puede devolver `Ok`

`put_one` documenta el modo de fallo histórico en `:1023-1027`: si el bloom de dedup se marca antes de la comprobación de rechazo, el fallback exact-match → `reinforce` puede *"return `Ok` on a rejected write"*. Hoy la guarda de `read_only` precede a `check_and_mark` (`:1028` vs `:1047`) y hay un test que lo fija (`:3716-3743`). La admisión debe conservar ese orden, y el test debe probarlo para **admisión**, no solo para `read_only`.

---

## 2. Perímetro de gobernanza

### 2.1 Definición

- **Superficie de memoria (gobernada, obligatoria):** toda mutación que crea o modifica un `MemoryRecord` en `src/sdk/api/memory.rs` y el import de exportaciones, más las escrituras del pipeline vanta-memory que entran por `Embedded::put`.
- **Engine crudo (opt-in):** `StorageEngine::insert`, `batch_insert_with_opts`, KV de aplicación, bulk loads vectoriales y `vantadb::skills::SkillStore`. No pagan admisión ni audit por defecto.

### 2.2 Mutaciones y tratamiento

| Mutación | Entrada | Admisión | Audit | Motivo |
|---|---|---|---|---|
| `put` | `memory.rs:1401` → `put_one:1022` → `insert_one_internal:1185` → `engine.insert:1308` | Sí | Sí (pre-commit) | Crea/actualiza contenido |
| `put_certified` | `:1439` → `self.put:1453` → `build_write_receipt:1454` | Sí, una vez (hereda de `put`) | Sí | Misma escritura + recibo |
| `put_batch` | `:1518` → `put_batch_inner:1540` → `engine.batch_insert_with_opts:1743` | Sí, all-or-nothing | Sí (un evento por lote) | Crea/actualiza contenido |
| `merge_record` | `:2553` → `merge_record_inner:2569` → `put_record_exact:2643` | Sí | Sí | Actualiza contenido |
| `supersede` | `:2666` → `engine.insert:2747` | Sí | Sí | Marca ciclo de vida de contenido |
| `reinforce` | `:2808` → `engine.insert:2871` | No | Sí | Solo cambia score/validación; rechazarlo dejaría estado a medias sin ganancia de política |
| `quarantine_apply` / `promote` / `reject` | `:2902` / `:2952` / `:2995` | No | Sí (ya existe) | Transiciones administrativas sobre un registro ya admitido |
| `forget` | `:2251` | Política de borrado | Sí | No hay payload que clasificar; el borrado no se "admite" como escritura |
| Import | `src/sdk/serialization/impl_export.rs:506` → `put_record_exact:2380` | Sí | Sí | Entrada de datos externos |
| Pipeline vanta-memory | §1.1 | Sí (vía `db.put`) | Sí | D2 |
| Engine crudo / `SkillStore` | — | Opt-in | Opt-in | D2 |

---

## 3. Contrato de admisión

### 3.1 Entrada

La evaluación es una función pura, sin I/O, para poder ejecutarla antes de cualquier mutación:

```rust
pub struct WriteIntent<'a> {
    pub op: WriteOp,                 // put | put_batch | put_certified | merge | supersede | import
    pub namespace: &'a str,
    pub key: &'a str,
    pub provenance: Provenance,      // content | instruction(origin) | unclassified
    pub payload_len: usize,
}

pub enum Admission {
    Admit,
    Quarantine { reason: &'static str, by: &'static str }, // reason = policy_match; by = system:admission
    Reject(AdmissionRejection),
}

pub struct AdmissionRejection {
    pub code: RejectionCode,
    pub field: Option<&'static str>,
    pub detail: String,
}

pub enum RejectionCode {
    PayloadTooLarge,
    NamespaceDenied,
    GovernanceUnavailable,
}
```

`provenance` se construye en el call site a partir de los metadatos reservados de §4: `vantadb.content_kind` + `vantadb.origin`; metadato ausente = `unclassified`. La función de admisión no lee el `MemoryRecord` ni el almacenamiento.

`RejectionCode` serializa a `snake_case` estable (`payload_too_large`, `namespace_denied`, `governance_unavailable`). Es contrato público: añadir códigos es aditivo; renombrarlos es breaking.

`Error` ya es `#[non_exhaustive]` (`src/error.rs:134-137`), así que se añade una variante sin romper matches externos:

```rust
#[error("write rejected: {code} ({detail})")]
AdmissionRejected { code: RejectionCode, field: Option<String>, detail: String },
```

### 3.2 Reglas v1

| Condición | Resultado | Razón |
|---|---|---|
| `provenance = content` o `unclassified` | `Admit` | Sin clasificar es un estado válido, no una violación |
| `provenance = instruction(origin)` y `origin ∈ instruction_origins` | `Admit` | Origen declarado y autorizado |
| `provenance = instruction(origin)` y `origin ∉ allowlist` o ausente | `Quarantine` | `policy_match` + `system:admission`; nunca se guarda como contenido |
| `payload_len > max_payload_bytes` | `Reject(PayloadTooLarge)` | Límite declarado, determinista |
| `namespace ∈ denied_namespaces` | `Reject(NamespaceDenied)` | Denegación explícita |
| Audit requerido y sink no disponible | `Reject(GovernanceUnavailable)` | Fail-closed antes del commit |
| Cualquier otra combinación | `Admit` | Default permisivo; la política es aditiva |

**Nota de honestidad (D1/D3):** `origin` es una declaración del escritor, no una identidad autenticada. La allowlist evita la ingesta accidental de instrucciones desde fuentes de datos; no detiene a un escritor local malicioso. Esta frase va en `docs/api/` junto al contrato.

### 3.3 Invariantes (binarios, cada uno con test)

| ID | Invariante | Cómo se verifica |
|---|---|---|
| IA-1 | Un `Reject` **nunca** devuelve `Ok` | `assert!(matches!(res, Err(Error::AdmissionRejected { .. })))` |
| IA-2 | Un `Reject` **no appendea WAL** | `engine.total_records_written()` (`src/storage/engine/coordinators.rs:484-488`, `pub(crate)`) igual antes/después |
| IA-3 | Un `Reject` **no muta estado**: ni KV/HNSW, ni índices derivados, ni bloom de dedup | `dedup_filter.check_and_mark` (`memory.rs:1047`) no se llama; el registro no existe; un `put` posterior con política permisiva funciona y reporta "nuevo" |
| IA-4 | Un `Reject` en lote rechaza el lote completo | `put_batch` devuelve `Err` y `total_records_written()` no cambia |
| IA-5 | La evaluación es determinista y sin efectos | Misma `WriteIntent` + misma política ⇒ mismo `Admission`; unit test de tabla |
| IA-6 | La admisión precede a toda mutación, embedding y purga | Gate antes de `check_and_mark` (`:1047`), `embed_missing_vectors` (`:1031`, `:1565`) y `resolve_existing_for_write` (que puede purgar expirados en Stage A) |
| IA-7 | `Quarantine` escribe el registro en cuarentena, no lo descarta | `quarantined_at_ms`, `quarantine_reason`, `quarantined_by`, `quarantine_review_due_ms` vía `enter_quarantine` (`memory.rs:256-267`) |
| IA-8 | La cuarentena es sticky y no se auto-promueve | Reescritura preserva estado; ni TTL ni deadline promueven (ADR-046 §D5, `:297-313`) |

### 3.4 Cierre del bypass en compilación

Para que "un hook en el sitio de hoy" no se quede corto cuando mañana alguien añada una mutación:

1. La evaluación vive en un módulo nuevo `src/admission.rs` (pura, sin `use crate::storage`).
2. Los helpers que persisten un `MemoryRecord` reciben un `AdmissionToken` privado que **solo** puede construir `admit_write`. El token no es `Clone` ni `Default`.
3. `engine.insert` / `batch_insert_with_opts` de `src/sdk/api/memory.rs` solo se llaman desde helpers que exigen `&AdmissionToken`. Añadir una mutación sin pasar por admisión deja de compilar.

Coste medido del cierre: 8 call sites de `engine.insert`/`batch_insert_with_opts` en `memory.rs` (`:1308`, `:1743`, `:2472`, `:2747`, `:2871`, `:2932`, `:2977`, y el de `forget`). El token es ~20 líneas, sin macros ni codegen.

### 3.5 Lotes

- La decisión se toma por registro, pero el resultado es **all-or-nothing**: cualquier `Reject` cancela el lote entero antes de Stage A (misma semántica que la validación de dimensión, `memory.rs:1568-1571`).
- Un `Quarantine` en un lote no cancela el lote: ese registro se escribe cuarentenado y el resto sigue.
- Audit: un evento por lote con `reason` = `admitted:<n>` / `rejected:<code>:<key>` / `quarantined:<n>`. El detalle por registro es la fila del propio registro (estado visible), no una línea de audit por elemento (coste).

---

## 4. Clasificación contenido / instrucción

### 4.1 Representación

**Decisión de diseño: metadato reservado tipado, no campo nuevo de struct.** Medición que la justifica: añadir un campo a `MemoryInput` rompe ~60 literales `MemoryInput { … }`, y añadir otro a `MemoryRecord` rompe 166 literales en 59 ficheros (`rg -c 'MemoryRecord \{' src vanta-memory`). Ese coste no compra seguridad: la clase es declarada por el escritor, igual que el metadato.

- Claves reservadas: `vantadb.content_kind` (`content` | `instruction` | `unclassified`) y `vantadb.origin` (string opcional).
- `MemoryInput::new` no las escribe: ausencia = `unclassified`.
- Accesores tipados en `MemoryRecord` (`content_kind()`, `origin()`) leen el metadato; nunca se indexan como texto de usuario.
- Export/import ya transporta `metadata`; no hay migración ni cambio de schema. Un registro viejo se lee como `unclassified` y se admite.
- Si en v1.0 se necesita invariante de tipo (no string), el upgrade es un campo `provenance` en `MemoryRecord` con `#[serde(default)]`; se decidirá con datos de uso, no ahora.

### 4.2 Origen y allowlist

- Config: `memory_governance.instruction_origins: Vec<String>`. La config **extiende, nunca reemplaza**: la allowlist efectiva es `BUILTIN ∪ config`. Los built-ins del pipeline — `vanta-memory:capture`, `vanta-memory:dream`, `vanta-memory:persona`, `vanta-memory:skills`, `vanta-memory:seed` — son **inamovibles**: ninguna config de usuario puede quitarlos ni hacer que el propio pipeline caiga en cuarentena. `instruction_origins` solo añade orígenes externos de confianza.
- Matching exacto; sin wildcards (un `*` convierte la allowlist en una lista de deseos). Un origen de la config que colisione con un built-in es redundante, no sustitutivo.
- El pipeline declara su origen en cada escritura: capture/dream/persona/scenes → `content`; skills y seed → `instruction` con su origen. Cambiar la declaración de una etapa es una decisión de producto, no un detalle de implementación.
- Un `instruction` sin origen o con origen desconocido → `Quarantine(policy_match)`, no `Reject`, porque puede ser un error honesto y la revisión humana recupera el dato.
- **Test obligatorio (T2):** una config que declare `instruction_origins = []` (o cualquier lista sin los built-ins) sigue admitiendo `vanta-memory:skills` y `vanta-memory:seed`; el override no puede cuarentenar al pipeline.

### 4.3 No-goal

**No hay detección automática de prompt injection.** No hay clasificador, ni LLM, ni heurística de contenido. El campo describe procedencia declarada. La spec no lo lista como "pendiente": es un límite del contrato, y se publica en `docs/api/` con la misma frase que el límite de firmas.

---

## 5. Cuarentena

### 5.1 Lo que ya existe (no se reconstruye)

- Estado binario `active` / `quarantined` con `quarantined_at_ms`, `quarantine_reason`, `quarantined_by`, `quarantine_review_due_ms` (`src/sdk/types/record.rs:383-398`).
- Entrada write-time por flag (`memory.rs:1255-1261`, `:1653`), import (`impl_export.rs:498`) y `quarantine_apply` (`:2902`).
- Flujo de revisión `quarantine_promote` (`:2952`) / `quarantine_reject` (`:2995`), con audit (`:2978`, `:3014`) y test `tests/quarantine_containment.rs:487` (`quarantine_transitions_are_audited`; 27 tests en el fichero).
- Deadline de revisión calculado por `quarantine_review_due_ms` (`memory.rs:247-250`, días configurables; 30 por defecto en ADR-046 §D5d).

### 5.2 Set de disparadores v1

| # | Disparador | `quarantine_reason` | Actor | Estado |
|---|---|---|---|---|
| Q1 | `instruction` sin origen autorizado | `policy_match` (reservado en `record.rs:388`) | `system:admission` | **Nuevo** (`FIND-975`) |
| Q2 | Flag explícito del cliente (`quarantine: true`) | `explicit_write` | `system:put` / `system:put_batch` | Ya existe |
| Q3 | Import masivo de datos no gobernados | `unreviewed_import` | `system:import` | Ya existe |
| Q4 | Promoción derivada de dream | `derived_promotion` | `system:dream` | Ya existe |

**Lo que no es un disparador:** el vencimiento de la ventana de revisión. ADR-046 §D5d (`:311-313`) lo define como señal (`quarantine_overdue`) y **prohíbe** la auto-promoción (I1). La spec respeta ese contrato: `quarantine_review_due_ms` se estampa al entrar (reutiliza `enter_quarantine`), pero no cambia el estado.

**Tampoco:** un `Reject` de admisión. Un rechazo no crea registro, así que no hay nada que cuarentenar. Mezclar ambos convertiría un límite duro en un estado revisable y rompería IA-2/IA-3.

---

## 6. Strict mode y audit por defecto

### 6.1 Configuración

Se añade un bloque `memory_governance` a `Config` (`src/config.rs:925`) y a la configuración de fichero/entorno que la alimenta (`src/config.rs:1213-1222`), con conversión en `:731`:

| Clave | Default | Efecto |
|---|---|---|
| `strict` | `true` | Un rechazo es `Err`; si el audit requerido no está disponible, la escritura falla antes del commit |
| `audit` | `required` | Append síncrono antes del commit; nunca no-op silencioso |
| `instruction_origins` | `[]` (built-ins de §4.2 son inamovibles) | Orígenes externos que **extienden** la allowlist; nunca la reemplazan |
| `max_payload_bytes` | `None` | Sin límite (la política puede subirlo) |
| `denied_namespaces` | `[]` | Sin denegaciones |

`strict=false` es la única válvula de rollback; mantiene el audit. No se documenta como "modo sin gobernanza".

### 6.2 Path efectivo del audit

1. `audit_log_path` si está configurado.
2. Si no, `<storage_path>/audit.jsonl` cuando el backend es de fichero (`Config::storage_path`, `config.rs:927`).
3. Si el backend es `:memory:`, sink en memoria de vida del proceso, declarado no durable.

La rotación existente (`AuditLogger::with_rotation`, `src/audit.rs:231-249`) se reutiliza sin cambios.

### 6.3 Orden y semántica de fallo

- El evento se escribe **antes** de `engine.insert` / `batch_insert_with_opts`, con `outcome: "accepted"` (vocabulario nuevo, string; `AuditEvent.outcome` no es enum).
- `record()` hace `flush()` por entrada pero **no fsync** (`src/audit.rs:251-288`): la durabilidad ante caída queda acotada por la page cache. Se declara.
- Si `record()` falla: `Reject(GovernanceUnavailable)` y no se escribe. Si el proceso cae después del evento y antes del insert, queda un `accepted` sin registro; ese es el precio de "no hay escritura sin audit" y se documenta como journal de admisión. El commit lo prueba el WAL/recibo, no el audit.
- Eventos de lectura (`search`, `recall`) siguen el comportamiento actual: se registran si el logger existe. No son parte del claim de gobernanza de escrituras.

### 6.4 Por qué esto no toca el engine crudo

`init_audit` vive en `Embedded` (`src/sdk/builder.rs:506-525`). `StorageEngine::insert` no llama a `Embedded::audit`; los bulk loads y `vantadb::skills` siguen sin logger. El bench de §7 lo mide como línea base.

### 6.5 `open` no se vuelve fallible

Un fallo al abrir el audit no bloquea `Embedded::open` (las lecturas deben funcionar). El fallo se guarda como estado del logger y las **escrituras** en modo `required` fallan con `GovernanceUnavailable`. Test: abrir con un path no escribible, leer OK, `put` → `Err`, `total_records_written()` sin cambios.

### 6.6 Migración para usuarios existentes

El default cambia el comportamiento observable, así que se documenta como migración, no como detalle:

1. **Aparece un fichero nuevo:** al abrir una DB de fichero sin `audit_log_path`, se crea `<storage_path>/audit.jsonl`. No se borra ni se rota solo; la rotación existente se configura igual que hoy.
2. **Las escrituras de memoria pasan a fail-closed:** si ese path no existe, no es escribible o el disco está lleno, `put`/`put_batch`/`merge`/`supersede` devuelven `Err(AdmissionRejected { code: governance_unavailable })`. Las lecturas siguen funcionando (no se toca `open`).
3. **Backends `:memory:`:** sink en memoria, no durable. Se declara en el doc y no crea ficheros.
4. **Válvulas de escape, en este orden:**
   - `memory_governance.strict = false` — mantiene audit y clasificación, pero un rechazo de política no bloquea la escritura. No es "sin gobernanza".
   - `memory_governance.audit = "best_effort"` — un fallo del sink se registra como `warn!` y la escritura continúa. Es un modo degradado declarado, no silencioso; el evento perdido no se inventa.
5. **Registro obligatorio:** ambas válvulas y el nuevo fichero van en `CHANGELOG.md` bajo `[Unreleased]` → *Migration* con las claves exactas y el síntoma ("unexpectedly fails with governance_unavailable"). Sin esa entrada, T1 no cierra.
6. **Sin migración de datos:** la clasificación vive en metadata; los registros existentes se leen `unclassified` y se admiten. No hay reescritura ni cambio de schema.

---

## 7. Plan de benchmark

### 7.1 Fichero y registro

- `benches/memory_governance.rs`, `harness = false`, registrado en `Cargo.toml` como los otros 24 benches (bloque `[[bench]]`, p. ej. `:266-285`).
- Sin dependencias nuevas: reutiliza `tempfile`/`std::time` como el resto de benches.

### 7.2 Matriz

| Caso | Qué mide |
|---|---|
| `engine_insert_raw` | Línea base del engine crudo (sin gobernanza) |
| `put_plain` | `put` con `strict=false`, audit `off` (comportamiento previo) |
| `put_governed` | `put` con `strict=true`, audit `required` |
| `put_certified` | sha256 + recibo (`attestation.rs`) |
| `put_batch_1000` | Lote gobernado de 1 000 |
| `put_instruction_quarantined` | Coste del camino `policy_match` |

Cada caso: 5 repeticiones, mediana + p95/p99, y el nº de frames WAL al final (para detectar trabajo extra).

### 7.3 Publicación y criterio

- Los números se publican en `docs/user/operations/BENCHMARKS.md` (sección nueva) y se enlazan desde `docs/api/WRITE_RECEIPTS.md`.
- Criterio binario: el bench corre en <10 min y las 6 filas tienen número. El engine crudo no debe mostrar regresión medible (el gate no se ejecuta en ese camino); si la muestra, es un bug de perímetro, no un resultado aceptable.
- No se fija un umbral de regresión para la superficie de memoria en v1: el owner decidió que el coste ahí es aceptable, pero el número debe existir para poder afirmarlo en público.

---

## 8. Ejemplo end-to-end público

### 8.1 `examples/rust/proof_of_write.rs`

Secuencia determinista, sin red y sin LLM:

1. Abrir un DB temporal con `memory_governance` explícito (allowlist `["trusted:seed"]`, `max_payload_bytes = 4096`, audit en `<dir>/audit.jsonl`).
2. `put_certified` de un registro `content` → imprimir `receipt.version` y el `surfaces` (`store`, `wal`).
3. `verify_write_receipt(receipt_json)` → `integrity: ok`, `content: match`.
4. `put_certified` con un vector no finito → `Err(Validation)` (rechazo de entrada inválida, ya implementado en `memory.rs:1443-1445`).
5. `put_certified` con payload > 4096 → `Err(AdmissionRejected { code: payload_too_large })`; comprobar que el registro no existe.
6. `put` de `instruction` con origen `untrusted:web` → registro cuarentenado (`policy_match`, `system:admission`); `search`/`list` por defecto no lo devuelve; `include_quarantined` sí.
7. `quarantine_promote` → activo y visible.
8. Segundo `instruction` no autorizado → `quarantine_reject` → ausente.
9. Leer el audit JSONL y verificar la cadena `prev_entry_hash`/`entry_hash` de las últimas entradas.
10. Imprimir una línea `PASS` por paso y salir con código ≠ 0 al primer fallo.

### 8.2 Criterios

- `cargo run --example proof_of_write` termina en <10 min **incluyendo compilación** en la máquina de referencia; el owner mide con `Measure-Command { cargo build --example proof_of_write }` y lo registra.
- Salida sin rutas absolutas ni timestamps variables en las líneas `PASS` (comparables entre runs); el audit real sí lleva timestamp.
- Si el build en frío supera 10 min, la tarea no se cierra: se reduce el ejemplo a un crate mínimo o se publica el número medido y se revisa el criterio con el owner. No se maquilla con "en caliente".

### 8.3 `tests/proof_of_write_flow.rs`

Un solo test de flujo completo (fila `FIND-976`), con las mismas etapas que el ejemplo más:

- export → import en un DB limpio → `content_kind`/`origin` preservados;
- rechazo → `total_records_written()` sin cambio y sin registro;
- audit: cada `prev_entry_hash` encadena con el `entry_hash` anterior.

Si una etapa deja de citar evidencia (recibo sin `wal`, verify sin `content`, cuarentena sin actor), el test falla.

---

## 9. Tareas y aceptación binaria

> Ninguna tarea se implementa sin re-verificar su premisa contra `HEAD` (regla del repo). Los comandos los corre el owner; esta sesión no ejecuta builds ni tests.

| Tarea | Alcance | Aceptación binaria | Comando |
|---|---|---|---|
| **T1** Contrato documental + migración | `docs/api/WRITE_RECEIPTS.md:76` (frase explícita "non-alteration, not authorship") + nueva sección de gobernanza en `docs/api/` + entrada de migración en `CHANGELOG.md` (`[Unreleased]` → *Migration*: `audit.jsonl` por defecto en `storage_path`, fail-closed, válvulas `strict=false` / `audit=best_effort`) | Existe la frase; el límite de no-detección de prompt injection y el de engine-raw están escritos; el CHANGELOG nombra las dos válvulas y el síntoma; `node scripts/docs/gen-index.mjs --write` sin diff inesperado | `node scripts/docs/gen-index.mjs --write` |
| **T2** Módulo de admisión | `src/admission.rs` puro + config `memory_governance` + `Error::AdmissionRejected` | Tabla de §3.2 cubierta por unit tests; IA-5; allowlist built-in inamovible (§4.2: un override vacío no cuarentena `vanta-memory:skills`/`seed`); sin `use` de storage | `cargo test --lib admission` |
| **T3** Gate de `put` / `put_certified` | `put_one` + `insert_one_internal` + audit pre-commit | IA-1..IA-3, IA-6, IA-7; un rechazo no marca bloom; `put_certified` rechazado no emite recibo | `cargo test --lib admission_put` |
| **T4** Gate de `put_batch` | `put_batch_inner` antes de Stage A | IA-4; lote con un rechazo deja 0 registros; cuarentena parcial sí escribe | `cargo test --lib admission_batch` |
| **T5** Gate del ciclo de vida | `merge_record`, `supersede`, import (`put_record_exact`) con `AdmissionToken` | Compila sin acceso directo a `engine.insert`; cada mutación tiene test de rechazo con WAL sin cambio | `cargo test --lib admission_lifecycle` |
| **T6** Clasificación | metadatos reservados + accesores + declaración del pipeline | `instruction` sin origen → cuarentena `policy_match`; allowlist OK → admitido; export/import preserva; registros viejos → `unclassified` | `cargo test --test quarantine_containment` + `cargo test --test proof_of_write_flow` |
| **T7** Audit required | `init_audit` con estado de fallo, path por defecto, pre-commit | Sin `audit_log_path` escribe en `<storage_path>/audit.jsonl`; path no escribible → `put` `Err(GovernanceUnavailable)` y 0 frames WAL; `search` sigue funcionando | `cargo test --lib audit_required` |
| **T8** Benchmark | `benches/memory_governance.rs` + `Cargo.toml` | 6 filas con número; <10 min; engine crudo sin regresión | `cargo bench --bench memory_governance` |
| **T9** Ejemplo | `examples/rust/proof_of_write.rs` | 10 pasos `PASS`; <10 min con build; salida determinista | `Measure-Command { cargo build --example proof_of_write }; cargo run --example proof_of_write` |
| **T10** Flujo completo | `tests/proof_of_write_flow.rs` | Un test cubre write → recibo → verify → rechazo → cuarentena → promote/reject → audit → export/import | `cargo test --test proof_of_write_flow` |
| **T11** Cierre de filas | Backlog + números publicados | `FIND-972..976` actualizadas con `Medición:` del resultado; `BENCHMARKS.md` con la sección; harness contract verde | `node dev-tools/check-harness-contract.mjs --root .` |

### 9.1 Orden

T1 → T2 → T3 → T4 → T5 → T6 → T7 → T9 → T10 → T11.

- **T8 tiene dos mitades.** La infraestructura del bench (fichero, `[[bench]]`, casos `engine_insert_raw` y `put_plain`) puede empezar **en paralelo a T3**: son la línea base y no dependen de la gobernanza.
- Las filas `put_governed`, `put_certified` y `put_batch_1000` **solo se miden después de T7**: con `strict`/audit `required` activos, medirlas antes sería medir un modo que no es el default. El bench se publica entero (las 6 filas en una corrida) cuando T7 está cerrado.
- Lo que no puede pasar es mover el default antes de que existan las dos mitades del número. T9 depende de T3/T6/T7.

### 9.2 Rollback

- Por tarea: revert del commit correspondiente; el contrato documental (T1) puede quedarse.
- En producción: `memory_governance.strict=false` mantiene audit y clasificación; `audit=best_effort` para una emergencia de I/O, declarado y auditado como modo degradado (no silencioso).
- No hay rollback de datos: la clasificación vive en metadata y los registros viejos son `unclassified`; no se reescribe nada.

---

## 10. Riesgos y límites declarados

| Riesgo | Mitigación |
|---|---|
| El default de audit duplica volumen en cargas masivas de memoria | El engine crudo no lo paga; el bench de `put_batch_1000` publica el número; rotación existente |
| Un `accepted` sin registro si el proceso cae entre audit e insert | Declarado: el audit es journal de admisión; el WAL/recibo prueba el commit |
| Allowlist de orígenes eludible por un escritor local | Declarado: procedencia declarada, no autenticada (D1) |
| Falsos positivos de cuarentena por origen mal declarado | Cuarentena es recuperable (`promote`), no destructiva; `reject` es explícito |
| Coste del sha256 en `put_certified` | El recibo sigue siendo opt-in; el bench lo mide antes de cualquier cambio de default |
| `vantadb::skills` queda fuera | Declarado en el contrato; fila aparte si el owner decide gobernarla |

---

## 11. Comandos de verificación (los ejecuta el owner)

```powershell
# Unidad y flujo
cargo test --lib admission
cargo test --test proof_of_write_flow
cargo test --test write_receipts
cargo test --test quarantine_containment

# Benchmark (publicar números)
cargo bench --bench memory_governance

# Ejemplo público (medir el build en frío)
Measure-Command { cargo build --example proof_of_write }
cargo run --example proof_of_write

# Documentación e índice generado
node scripts/docs/gen-index.mjs --write
pwsh -NoProfile -File scripts/validate-docs-coverage.ps1

# Contrato del harness
node dev-tools/check-harness-contract.mjs --root .
```

Criterio de cierre de la campaña: los cinco comandos de test/bench salen 0, el ejemplo imprime 10 `PASS`, el índice no produce diffs ajenos y el harness contract reporta sus 12 checks.
