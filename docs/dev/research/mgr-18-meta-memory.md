---
title: "MGR-18 - Meta-memoria (D8): fiabilidad calibrada, lagunas y revalidación (spec)"
kind: research
status: active
description: "Diagnóstico real de meta-memoria (D8) en VantaDB y spec de diseño Nelson-Narens: reliability_score determinista por defecto vs P(IK)/confianza verbalizada opt-in tras remote-inference, lagunas de cobertura, cola de revalidación proactiva y protocolo de calibración ECE/Brier pendiente de dataset/owner."
tags: [vantadb, meta-memory, reliability, calibration, abstention, governance, d8]
---

# MGR-18 - Meta-memoria (D8): fiabilidad calibrada, lagunas y revalidación

> **Estado:** investigación + especificación de diseño (sin cambios de código Rust/Python en esta tarea).
> **Base medida:** rama `develop`, `HEAD` `c8d9c34e4` (2026-12-26).
> **Contexto previo:** [MGR-03](./mgr-03-governance-dimensions.md) §1.8 (D8 meta), [MGR-06](./mgr-06-conflict-resolution.md), [MGR-08](./mgr-08-consolidation.md), [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md), [ADR-0046](../architecture/adr/ADR-0046-schema-v2-migracion-unica.md).
> **Principio epistémico:** este documento separa estrictamente (a) hechos comprobados en código actual, (b) inferencias de diseño derivadas del código y (c) propuestas futuras pendientes de implementación o dataset. No contiene benchmarks, citas de calibración ni números ECE/Brier fabricados.

## Contenido

- [§0 Evidencia medida en código](#0-evidencia-medida-en-código)
- [§1 Diagnóstico del estado actual (existe vs falta)](#1-diagnóstico-del-estado-actual-existe-vs-falta)
- [§2 Spec de meta-memoria (Nelson-Narens: monitoring-control)](#2-spec-de-meta-memoria-nelson-narens-monitoring-control)
- [§3 Diseño de `reliability_score`: determinista vs LLM opt-in](#3-diseño-de-reliability_score-determinista-vs-llm-opt-in)
- [§4 Detección de lagunas de cobertura](#4-detección-de-lagunas-de-cobertura)
- [§5 Cola de revalidación proactiva](#5-cola-de-revalidación-proactiva)
- [§6 Protocolo de calibración (ECE / Brier score) — pendiente de dataset/owner](#6-protocolo-de-calibración-ece--brier-score--pendiente-de-datasetowner)
- [§7 Placement arquitectónico (ADR-0070) e invariantes](#7-placement-arquitectónico-adr-0070-e-invariantes)
- [§8 Riesgos y trade-offs](#8-riesgos-y-trade-offs)
- [§9 Cierre MGR](#9-cierre-mgr)

## 0. Evidencia medida en código

Todo fue verificado directamente sobre `HEAD` `c8d9c34e4` en `src/`, `vanta-memory/src/`, `vantadb-python/src/` y `Cargo.toml`.

| Afirmación | Ubicación verificada | Hallazgo exacto |
|---|---|---|
| `SceneMeta.heat` es popularidad/conteo de escrituras, **no** fiabilidad | `vanta-memory/src/core/abstractions/types.rs:245,253` | `pub heat: u32` con comentario `CREATE=1, UPDATE=old+1, MERGE=sum+1`. También aparece en `SceneIndexEntry` (`:264,270`) como orden descendente de navegación. |
| `operational_metrics()` existe en SDK | `src/sdk/api/admin.rs:154` | Retorna `OperationalMetrics` combinando `crate::metrics::operational_metrics_snapshot().into()` y gauges en vivo `quarantined_records`/`quarantine_overdue_records` (`:166-172`). |
| DTO de métricas duplicado 3× con divergencia de campos y docs | `src/sdk/types.rs:544-649` · `src/metrics/core/snapshot.rs:46-190` · `vantadb-python/src/convert.rs:706-749` | `OperationalMetrics` tiene **52** campos `pub` (nota: la cita `:514` del plan está desfasada; allí vive `TagVisitor::visit_str`). `OperationalMetricsSnapshot` tiene **58** campos `pub` (incluyendo `memory: MemoryBreakdownSnapshot`). `operational_metrics_to_pydict` mapea **37** claves (omite L1/L2/L3/recall/offload/quarantine). |
| Drift documental en `OperationalMetrics` | `src/sdk/types.rs:565,573` vs `src/metrics/core/snapshot.rs:79-84,102-107` | `src/sdk/types.rs` aún describe `text_lexical_query_ms` e `hybrid_query_ms` como acumulados ("Cumulative time spent"), mientras `snapshot.rs` los documenta como high-water mark (`fetch_max`, FIND-209). |
| Auditoría estructural de texto existe | `src/sdk/search/audit.rs:11,18,25` | `audit_text_index`, `audit_text_index_deep` y `repair_text_index`; retornan `TextIndexAuditReport` (`src/sdk/types/search.rs:247`). Audita consistencia del índice derivado, **no** veracidad semántica. |
| `ConfidenceClass` y `confidence` declarados existen | `src/sdk/types/record.rs:153,159,194,496,500` | `ConfidenceClass` (`Asserted`, `Derived`, `#[non_exhaustive]`). `default_confidence()` retorna `1.0`. `DERIVATION_DISCOUNT = 0.9`. El comentario en `:497-498` declara explícitamente: *"a range, NOT a calibrated probability"*. |
| `last_validated_at_ms` y `reinforce()` existen | `src/sdk/types/record.rs:242,503` · `src/sdk/api/memory.rs:3620` | `ReinforceOutcome` (`Used` / `Corrected` / `Unused`). `Used` suma `+0.05` (tope `1.0`) y sella `last_validated_at_ms` (rate-limit 5 min). `Corrected` resta `-0.10` (piso `0.0`) y **no** sella `last_validated_at_ms` (success-only, MGR-12 §3.3). Rechaza registros `Derived`. |
| `reinforce_recalled` y `TrustClass` existen en memoria | `vanta-memory/src/core/hooks/auto_recall.rs:126,768` | Clasificación de confianza y refuerzo tras recall en `vanta-memory`. |
| Abstención selectiva SCH-05 existe (opt-in, default OFF) | `src/config.rs:1658,1671` · `src/sdk/search/page.rs:443-452,483-493,523-536` · `src/sdk/serialization/vector_types.rs:225,238` | `confidence_threshold: Option<f32>` (default `None`, OFF via `VANTADB_CONFIDENCE_THRESHOLD`). `MemorySearchPage` emite `abstained: bool` y `abstention_reason: Option<AbstentionReason>` con `NoCandidatesAboveThreshold` y `AllQuarantined`. |
| Contradicciones en consolidación offline existen | `vanta-memory/src/core/dream/mod.rs:189,204,229,383` | `validate_axiom_trust_guard` (exige ≥2 episodios corroborantes o procedencia verificada), `DreamRun.contradicted_ids: Vec<ContradictionProvenance>` y `resolve_contradictions` (heurística sin LLM: prioridad desc, luego `created_at` desc; empates se saltan). |
| `remote-inference` no es default en el core | `Cargo.toml:163,172-173` · `vanta-memory/Cargo.toml:24,73,96` | Default de `vantadb`: `["cli", "fjall", "memmap2", "fs2", "roaring"]`. `remote-inference = ["dep:reqwest"]` y `embed-local = ["dep:ort", "dep:tokenizers"]` son opt-in. En `vanta-memory`, `[dependencies]:24` **omite** `remote-inference` (solo lo activa en `[dev-dependencies]:73` para tests y de forma opt-in mediante el feature `embeddings = ["vantadb/remote-inference"]` en `:96`). |
| Trait LLM vive en `vanta-memory`, no en `vantadb` | `vanta-memory/src/core/abstractions/llm_runner.rs:91` | `pub trait LlmRunner` reside exclusivamente en `vanta-memory`. |
| `reliability_score`, `meta_memory` y cola de revalidación **no existen** | `rg` sobre `src/` y `vanta-memory/src/` | `reliability_score`: **0** hits. `meta_memory`: **0** hits. `reliability`: **1** hit en `src/entity/linking.rs:150` (matching de entidades, no meta-memoria). `revalidat`: **0** hits de API/cola (solo 3 comentarios sobre revalidar outputs LLM en `skill_extractor.rs:44`, `scene_extractor.rs:50,479`). |
| Suites de tests base relacionadas | `tests/operational_metrics.rs` · `tests/text_index_recovery.rs` · `vanta-memory/tests/forgetting_curve.rs` | Verifican métricas operativas, auditoría/reparación del índice de texto y `run_decay_pass` (idempotente, no muta ni borra). |

## 1. Diagnóstico del estado actual (existe vs falta)

| Capacidad | Estado actual | Evidencia / brecha exacta |
|---|---|---|
| **Métricas operativas** | **Existe** (con deuda de DTO) | `operational_metrics()` expone contadores de motor, memoria y gauges de cuarentena. Faltan métricas de calidad epistémica (edad media desde revalidación, ratio de abstención, lagunas, tasa de contradicción). Los 3 DTOs divergen (58 vs 52 vs 37 campos/claves). |
| **Auditoría de índice** | **Existe** (solo estructural) | `audit_text_index` verifica integridad postings ↔ registros (`TextIndexAuditReport`). No evalúa exactitud, frescura ni completitud del conocimiento almacenado. |
| **Popularidad / decay (`heat`)** | **Existe — NO es fiabilidad** | `SceneMeta.heat` (`types.rs:253`) cuenta apariciones/actualizaciones/fusiones. Un mito o dato obsoleto muy consultado acumula `heat` alto. Confundir `heat` con fiabilidad produciría el fallo inverso al deseado (amplificar errores populares). |
| **Confianza declarada (`confidence`)** | **Existe — no calibrada** | `MemoryRecord.confidence` parte de `default_confidence() = 1.0` ("trust the writer") y solo cambia por `reinforce()` (`+0.05` / `-0.10`) o `DERIVATION_DISCOUNT = 0.9` en `Derived`. No tiene calibración empírica ni decay por antigüedad sin revalidación. |
| **Contención y abstención (SCH-05)** | **Existe** (opt-in, default OFF) | `quarantined_at_ms` excluye por defecto en `search/page.rs:443-452`; `confidence_threshold` activa `abstained` + `AbstentionReason` en `MemorySearchPage`. **Falta** razón de abstención por baja cobertura / laguna y por contradicción abierta. |
| **Resolución de contradicciones** | **Parcial** (solo offline en `dream`) | `resolve_contradictions` agrupa por `(scene_name, memory_type)` y desempata por prioridad/fecha en `dream`. No expone un contador de contradicciones abiertas como señal de meta-memoria para `reliability_score`. |
| **`reliability_score` compuesto** | **No existe** | 0 hits en código. No hay función pura que agregue edad, contradicciones, procedencia y revalidación en un score acotado `[0, 1]`. |
| **Verbalized confidence / P(IK)** | **No existe** | 0 hits en código. Requiere LLM, pero `vantadb` no incluye `remote-inference` en sus defaults y no posee `LlmRunner`. |
| **Detección de lagunas de cobertura** | **No existe** | Solo existe abstención por umbral de `confidence` o cuarentena total; no se detecta si el corpus carece de evidencia suficiente para un dominio, entidad o consulta. |
| **Cola de revalidación proactiva** | **No existe** | Existe `last_validated_at_ms` (estampado pasivamente por `reinforce(Used)`), pero ningún scheduler/cola prioriza qué recuerdos revalidar antes de que degraden silenciosamente. |
| **Evaluación calibrada (ECE / Brier)** | **No existe** | No existe dataset etiquetado de memoria ni harness ECE/Brier ni baseline medido. Véase §6. |

> **Corrección de premisa (Paso 0):** la fila `MGR-18` en `Backlog.md:239` cita `SceneMeta.heat` junto a `operational_metrics` y `audit_text_index` como base de fiabilidad. La medición en disco demuestra que `heat` es exclusivamente una heurística de **popularidad/actividad** (`CREATE=1, UPDATE=old+1, MERGE=sum+1`), ortogonal a la **fiabilidad epistémica**. La spec prohíbe usar `heat` como factor positivo de `reliability_score` (solo puede influir en la **prioridad de revalidación** en §5: un registro muy consultado y poco revalidado tiene mayor radio de impacto).

## 2. Spec de meta-memoria (Nelson-Narens: monitoring-control)

El marco conceptual de Nelson y Narens separa dos niveles acoplados mediante dos flujos:

- **Nivel objeto (Object level):** almacenamiento, búsqueda híbrida, `MemoryRecord`, índices y consolidación (`vantadb` + `vanta-memory`).
- **Nivel meta (Meta level):** representación de qué sabe el sistema, con qué grado de fiabilidad, qué contradicciones siguen abiertas y qué zonas carecen de cobertura.
- **Monitoring (Objeto → Meta):** lectura determinista de señales observables del registro y del entorno (edad, `last_validated_at_ms`, `confidence_class`, `derived_from`, `quarantined_at_ms`, `superseded_by`, `ContradictionProvenance`, métricas de recall y cobertura de consulta). Nunca muta registros ni bloquea `put`/`search` por defecto.
- **Control (Meta → Objeto):** decisiones explícitas y auditables derivadas del estado meta:
  1. Emisión de señal de abstención con código estable (`AbstentionReason`) cuando la fiabilidad o la cobertura no alcanzan el umbral configurado.
  2. Encolado en una cola de revalidación proactiva priorizada por riesgo (`impacto × staleness`).
  3. Marcado opcional de cuarentena para revisión humana cuando un registro acumula contradicciones sin resolver o falla revalidación (nunca auto-promoción; respeta ADR-046 §D5 I1).
  4. **Límite estricto:** ningún ciclo de meta-memoria muta `confidence_class::Asserted → Derived`, elimina registros ni auto-promueve axiomas sin pasar por `validate_axiom_trust_guard` y las reglas de `MGR-08`/`ADR-0070`.

## 3. Diseño de `reliability_score`: determinista vs LLM opt-in

### 3.1 Decisión arquitectónica

| Modo | Rol | Feature / dependencia | Justificación |
|---|---|---|---|
| **A. Determinista (Default)** | Camino canónico en runtime y offline | Ninguna (sin LLM, sin red, sin `remote-inference`) | Reproducible, auditable, costo `O(1)` por registro, funciona en builds `--no-default-features`, WASM y entornos air-gapped. Compatible con el invariante de `vantadb` sin `LlmRunner`. |
| **B. P(IK) / Verbalized confidence (Opt-in)** | Señal auxiliar de evaluación o desempate en `vanta-memory` | Detrás de `remote-inference` / `embeddings` + `LlmRunner` inyectado explícitamente | Solo disponible cuando el host provee modelo remoto y presupuesta latencia/costo. Nunca reemplaza ni eleva por sí solo la autoridad de un registro `Derived` o no verificado; debe registrarse como señal separada y calibrarse antes de usarse en gates (§6). |

### 3.2 Contrato propuesto del `reliability_score` determinista (PROPUESTA FUTURA)

> **Estado:** diseño propuesto; **no existe en código**. Los pesos y parámetros iniciales (`λ`, `w_*`, `α`, `β`) son hiperparámetros configurables **sin calibrar** — no deben fijarse como "óptimos" hasta ejecutar el protocolo de §6.

Dado un registro `r` evaluado en el instante `now_ms`, con entradas observables:

| Factor | Señal real en código (hoy) | Normalización propuesta a `[0, 1]` | Comportamiento |
|---|---|---|---|
| **Provenance (`P`)** | `r.confidence_class`, `r.derived_from`, `r.quarantined_at_ms`, `r.superseded_by` | `P ∈ [0, 1]`; `0.0` si `quarantined_at_ms.is_some()` o `superseded_by.is_some()`; penalización acotada por profundidad de cadena `derived_from` (consistente con `MAX_DERIVATION_DEPTH = 16` y `DERIVATION_DISCOUNT = 0.9`). | La procedencia no verificada o derivada no puede superar el techo fijado por sus padres. |
| **Frescura desde revalidación (`F`)** | `anchor_ms = r.last_validated_at_ms.unwrap_or(r.valid_at_ms)` | Decaimiento exponencial acotado: `F = exp(-ln(2) * age_days / half_life_days)`, con `age_days = max(0, now_ms - anchor_ms) / 86_400_000`. | Usa `last_validated_at_ms` cuando existe (MGR-12 §3.3); si nunca fue revalidado, ancla en `valid_at_ms` (o `created_at_ms` si es `0`). **No usa `heat`.** |
| **Revalidación / refuerzo (`V`)** | `r.confidence` + historial de `ReinforceOutcome` (si existe audit log) | `V = clamp(r.confidence, 0.0, 1.0)` en v1 mínima (sin requerir nueva tabla), o proporción suavizada `(used + α) / (used + corrected + α + β)` cuando haya contadores explícitos. | `Unused` es neutral (no penaliza). `Corrected` baja `V` y no renueva `anchor_ms`. |
| **Contradicciones (`C`)** | Hoy solo parcial en `DreamRun.contradicted_ids` (no indexado por clave en `MemoryRecord`) | Factor de penalización `C = 1.0 / (1.0 + k_c * open_contradictions)` donde `open_contradictions` cuenta conflictos abiertos sin resolución explícita. | `0` contradicciones → `C = 1.0`. Cada conflicto abierto reduce la fiabilidad de forma monótona. |

Fórmula compuesta propuesta (monótona, acotada en `[0, 1]`, **pendiente de calibración**):

$$
R(r, t) = \mathbb{I}[\text{activo}(r)] \cdot \big(w_P \cdot P + w_F \cdot F + w_V \cdot V\big) \cdot C
$$

donde:
- `activo(r)` vale `0` si `r` está en cuarentena, superado (`superseded_by.is_some()`) o fuera de vigencia (`invalid_at_ms <= t`), y `1` en caso contrario.
- `w_P + w_F + w_V = 1`, con `w_P, w_F, w_V >= 0`.
- **Diferencia clave frente a `MemoryRecord.confidence`:** `confidence` es un valor persistido declarado/reforzado (v2 schema, ADR-046); `reliability_score` es una **función derivada en lectura** (no requiere migración de esquema on-disk ni altera `MemoryRecord` en disco).
- **Rechazo explícito de `heat` en `R`:** `SceneMeta.heat` **no** entra en `R(r, t)`.

### 3.3 Extensión opt-in P(IK) / verbalized confidence (PROPUESTA FUTURA)

Cuando el host habilita `remote-inference` / `embeddings` e inyecta un `LlmRunner` en `vanta-memory`:

- **Interfaz conceptual:** `estimate_epistemic_confidence(query, candidates, context) -> Option<EpistemicEstimate>` devolviendo `{ p_know: f32, rationale_code: String, model_id: String, prompt_hash: String }` (reutilizando los nombres de procedencia `META_AI_GENERATED`, `META_SYNTHESIZER_MODEL`, `META_CONFIDENCE_SCORE`, `META_PROMPT_HASH` ya declarados en `src/sdk/types/record.rs:166-169`).
- **Dos sabores:**
  1. *P(IK) (Probability I Know):* estimación previa a responder sobre si el conocimiento recuperado basta para responder la consulta sin alucinar.
  2. *Verbalized confidence:* autoevaluación explícita solicitada en un esquema JSON acotado (`[0, 1]`), sujeta a validación de rango y degradación segura (`None` ante timeout o formato inválido).
- **Reglas de contención:**
  - Nunca se usa como sustituto de `R(r, t)` determinista cuando el modelo no está disponible o falla.
  - Nunca sobrescribe `MemoryRecord.confidence` ni sella `last_validated_at_ms`.
  - Toda salida LLM se trata como **input no confiable** (alineado con `skill_extractor.rs:44` y `scene_extractor.rs:50`).
  - La literatura reporta que la confianza verbalizada de LLMs tiende a estar sobreconfiada sin calibración posterior; por ello queda prohibido cablearla en gates de producción antes de completar §6.

## 4. Detección de lagunas de cobertura

Una **laguna de cobertura** ocurre cuando el sistema *no tiene* evidencia suficiente, vigente o consistente para respaldar una consulta o dominio — caso distinto a tener evidencia en cuarentena (`AllQuarantined`) o de baja confianza declarada (`NoCandidatesAboveThreshold`).

### 4.1 Señales observables propuestas (sin LLM)

| Tipo de laguna | Condición determinista | Acción de control propuesta |
|---|---|---|
| **Laguna léxico-vectorial en consulta** | Búsqueda híbrida devuelve `0` hits útiles, o el mejor score normalizado queda bajo un umbral de cobertura `coverage_min_score` (calibrable en §6). | Emitir `abstained: true` con futuro variante de `AbstentionReason` (p.ej. `InsufficientCoverage`, compatible gracias a `#[non_exhaustive]` en `vector_types.rs:235`). |
| **Laguna por obsolescencia** | Existen hits relevantes por similitud, pero todos tienen `F(r, t) < staleness_floor` o `invalid_at_ms <= now`. | Marcar la respuesta como sin cobertura vigente y encolar los registros coincidentes en la cola de revalidación (§5). |
| **Laguna por conflicto abierto** | Existen ≥2 registros relevantes en el mismo `(namespace/scene, entity/type)` con `open_contradictions > 0` y sin resolución explícita. | Exponer señal de conflicto y opcionalmente abstenerse con futuro variante `UnresolvedConflict` (opt-in por política). |
| **Laguna estructural de dominio (offline)** | En auditoría periódica (`dream` / mantenimiento), una escena o entidad referenciada en `derived_from` o en el grafo carece de registros `Asserted` vigentes (solo `Derived` huérfanos o expirados). | Emitir reporte de lagunas en el log de `dream`/diagnóstico para revisión humana o ingesta dirigida. |

### 4.2 Compatibilidad con SCH-05

- El comportamiento por defecto de `search` cuando `confidence_threshold` es `None` se mantiene **byte-idéntico** (no rompe callers existentes).
- `AbstentionReason` ya lleva `#[non_exhaustive]` (`src/sdk/serialization/vector_types.rs:235`), por lo que añadir códigos como `InsufficientCoverage` o `UnresolvedConflict` en un follow-up no rompe exhaustividad externa en Rust (sí requiere actualizar docs de paridad de wire HTTP/MCP).

## 5. Cola de revalidación proactiva

La revalidación actual es exclusivamente **pasiva** (`reinforce(Used)` sella `last_validated_at_ms`). Se propone una **cola de revalidación proactiva** ejecutada offline (fuera del hot path de `put`/`search`, análogo a `run_decay_pass` en `forgetting_curve.rs` y `consolidate_session` en `dream`).

### 5.1 Priorización (aquí sí aplica `heat` como factor de impacto)

Distinción crítica:
- `heat` **no** entra en `reliability_score` (§3.2).
- `heat` (o frecuencia de recall observada) **sí** entra en la **prioridad de revalidación**, porque un registro muy consultado y obsoleto/contradictorio genera más daño esperado que uno nunca consultado:

$$
\text{priority}(r, t) = \big(1 - R(r, t)\big) \cdot \log\big(1 + \text{access\_signal}(r)\big) \cdot \text{class\_weight}(r)
$$

donde:
- `access_signal(r)` usa un contador de acceso/recall o `SceneMeta.heat` asociado a la escena (nunca confunde popularidad con veracidad; la popularidad multiplica el *riesgo de error*).
- `class_weight(r)` permite ponderar más alto axiomas/procedimientos/L3 que notas episódicas transitorias.

### 5.2 Reglas de seguridad y estados de la cola

| Regla | Contrato |
|---|---|
| **No bloqueante y acotada** | Corre en batch/offline con presupuesto máximo (`max_items_per_run`, análogo a `max_quarantined_records` en `src/config.rs:1658`). |
| **Sin mutación destructiva** | La cola solo lee y propone candidatos (`RevalidationCandidate { namespace, key, reliability, reason_codes, due_at_ms }`); nunca borra ni auto-corrige contenido. |
| **Success-only al sellar** | Solo un resultado positivo de revalidación (verificación humana, fuente autoritativa o `ReinforceOutcome::Used`) actualiza `last_validated_at_ms` (invariante MGR-12 §3.3). Un fallo degrada score o mueve a revisión/cuarentena. |
| **Deduplicación / cooldown** | Un registro revalidado o descartado en la ventana `cooldown_ms` no vuelve a entrar a la cola salvo que aparezca una nueva contradicción. |
| **Anti-starvation** | Se reserva una fracción de la cola (política futura configurable) a registros con baja popularidad y `age_days` muy alto, para evitar puntos ciegos crónicos. |
| **Trazabilidad** | Reutiliza el modelo de estados ya probado en cuarentena (`quarantined_at_ms`, `quarantine_review_due_ms`, `quarantine_reason`) si el resultado exige revisión humana. |

## 6. Protocolo de calibración (ECE / Brier score) — pendiente de dataset/owner

> [!IMPORTANT]
> **NO existen resultados de calibración, ECE, Brier score ni comparaciones contra baseline en este documento.** No hay dataset etiquetado de memoria en el repositorio ni owner asignado para construirlo. Toda cifra futura debe provenir de una corrida reproducible del harness especificado abajo.

### 6.1 Estado de prerrequisitos

| Prerrequisito | Estado actual | Dueño requerido |
|---|---|---|
| Dataset etiquetado de consultas + recuerdos con etiqueta binaria de exactitud/vigencia `y ∈ {0, 1}` y casos de "no respondible / laguna" | **Pendiente de dataset/owner** | Owner de producto / evals |
| Split estratificado (calibración vs evaluación hold-out) para evitar sobreajustar pesos `w_*`, `half_life_days` o temperature scaling | **Pendiente de dataset/owner** | Owner de evals |
| Baseline declarado contra el cual medir mejora | **Definido conceptualmente, sin medir** (ver §6.2) | Harness futuro |
| Decisión de incluir o no brazo LLM (`remote-inference`) | **Pendiente de owner** (ver §9 Q2) | Owner |

### 6.2 Baselines de comparación (definición, sin valores medidos)

1. **B0 — Constante / `default_confidence()`:** predice siempre `1.0` (comportamiento actual para registros `Asserted` sin `reinforce`).
2. **B1 — `MemoryRecord.confidence` actual:** usa solo el campo persistido actual (declarado + `reinforce` + `DERIVATION_DISCOUNT`).
3. **B2 — Score heurístico basado en `heat` (control negativo):** demuestra empíricamente si `heat` correlaciona o no con exactitud; se espera que sirva para validar/refutar la hipótesis de §1.
4. **C1 — `reliability_score` determinista (§3.2):** evaluado con pesos fijos documentados y luego opcionalmente post-calibrado (Platt scaling o isotonic regression en el split de calibración).
5. **C2 — Opt-in LLM P(IK) / verbalized confidence (§3.3):** solo si el owner habilita presupuesto y `remote-inference`.

### 6.3 Métricas obligatorias del informe futuro

- **Brier score** (regla de puntuación estrictamente propia; menor es mejor):

$$
\text{Brier} = \frac{1}{N} \sum_{i=1}^{N} (p_i - y_i)^2
$$

- **ECE (Expected Calibration Error)** con `M` bins de igual anchura (reportando siempre `M`, tamaño mínimo por bin y distribución de muestras — `M` nunca se omite):

$$
\text{ECE} = \sum_{m=1}^{M} \frac{|B_m|}{N} \left| \text{acc}(B_m) - \text{conf}(B_m) \right|
$$

- **Diagrama de fiabilidad (reliability diagram):** tabla/curva `conf(B_m)` vs `acc(B_m)` por bin.
- **Selective risk / abstention curve:** tasa de error residual en función de la cobertura retenida (al variar el umbral de `abstained`), además de *false-abstention rate* sobre consultas con respuesta válida.
- **Separación por clase:** reportar métricas por separado para `Asserted`, `Derived` y registros con contradicciones, evitando que una mayoría `Asserted` oculte mala calibración en `Derived`.

### 6.4 Reproducibilidad exigida cuando exista el dataset

- Manifest del dataset con versión, hash SHA-256, fecha, licencia/procedencia y criterio de etiquetado.
- Script determinista (sin RNG no sembrado) ejecutable localmente y reporte versionado con commit SHA exacto.
- Prohibido reportar ECE/Brier como "validado" sin adjuntar tamaño `N`, split hold-out, `M` bins e intervalos o varianza entre folds.

## 7. Placement arquitectónico (ADR-0070) e invariantes

Siguiendo [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md) (`vantadb` no depende de `vanta-memory`):

| Pieza | Casa correcta | Justificación |
|---|---|---|
| Campos persistentes (`confidence`, `confidence_class`, `last_validated_at_ms`, `derived_from`, cuarentena) y abstención wire (`MemorySearchPage`, `AbstentionReason`) | `vantadb` (core) | Ya viven en `src/sdk/types/record.rs` y `src/sdk/serialization/vector_types.rs`. No requieren `LlmRunner`. |
| Unificación/documentación de DTO de métricas (`OperationalMetricsSnapshot` ↔ `OperationalMetrics` ↔ PyDict) | `vantadb` + `vantadb-python` | Deuda existente detectada en §0 (58 vs 52 vs 37). |
| Política de `reliability_score` determinista, detección de lagunas offline, cola de revalidación y priorización con `heat` | `vanta-memory` (`core/`) | Pertenece a política de gobernanza D8 (MGR-03 §1.8). Puede consumir `Embedded` y `DreamRun` sin acoplar el core. |
| Extensión opt-in P(IK) / verbalized confidence | `vanta-memory` (gate `embeddings` / `remote-inference`) | `LlmRunner` solo existe en `vanta-memory/src/core/abstractions/llm_runner.rs:91`. |
| Tools de inspección/operación (listar cola de revalidación, disparar auditoría de lagunas, ver reporte de fiabilidad) | `vantadb-mcp` | Superficie de control para agentes/operadores, paralela a `dreams.rs` y `axioms.rs`. |

**Invariantes no negociables:**
1. `vantadb` nunca depende de `vanta-memory` ni introduce LLM en el default build.
2. `SceneMeta.heat` nunca incrementa `reliability_score`.
3. `reliability_score` es lectura pura por defecto: no muta registros ni rompe paridad cuando la meta-memoria está desactivada.
4. `last_validated_at_ms` solo se actualiza ante validación exitosa (MGR-12 §3.3).
5. Ningún flujo automático promueve registros desde cuarentena ni salta `validate_axiom_trust_guard`.
6. Los DTOs no deben duplicarse con divergencia silenciosa: cualquier métrica nueva de meta-memoria se diseña en un contrato único antes de cablearla a SDK/Python.

## 8. Riesgos y trade-offs

| Prob × Impacto | Riesgo | Trade-off / Mitigación |
|---|---|---|
| Alta × Alto | **Confundir `heat` con fiabilidad** (reforzar errores populares) | Prohibido en la fórmula de §3.2; `heat` solo prioriza revisión en §5.1. Incluir baseline negativo B2 en §6.2. |
| Alta × Alto | **Calibración ilusoria sin dataset** (inventar pesos o umbrales "calibrados") | Mantener los parámetros etiquetados como *no calibrados*; bloquear gates estrictos en producción hasta ejecutar §6 con hold-out real. |
| Media × Alto | **Acoplar el core a LLM / `remote-inference`** | Default determinista en §3.1; extensión P(IK)/verbalized confidence estrictamente opt-in en `vanta-memory`. |
| Media × Media | **Sobre-abstención (loss de recall útil)** | `confidence_threshold` sigue siendo `None` por defecto (SCH-05). §6.3 exige medir *selective risk* **y** *false-abstention rate*. |
| Media × Media | **Drift adicional en DTOs de métricas** (58 vs 52 vs 37 campos/claves) | Tratar la reconciliación/doc de `OperationalMetrics` como tarea independiente o prerrequisito antes de añadir gauges de meta-memoria. |
| Baja × Medio | **Starvation en cola de revalidación** (registros fríos nunca revisados) | Reservar cuota de antigüedad sin depender únicamente de `access_signal` (§5.2). |

## 9. Cierre MGR

### Resumen de alcance

- **Completado en `MGR-18`:** diagnóstico verificado en código (`c8d9c34e4`), separación explícita `heat` ≠ fiabilidad, evidencia de DTOs duplicados/drift de `OperationalMetrics`, verificación de `remote-inference` no default y `0` hits de implementación previa, spec Nelson-Narens (determinista vs LLM opt-in, lagunas, cola de revalidación, protocolo ECE/Brier).
- **Fuera de alcance (deliberadamente no implementado en esta tarea):** cambios en Rust/Python, reconciliación de los 3 DTOs de métricas, dataset de calibración, harness ECE/Brier, nuevas variantes de `AbstentionReason` y extracción/estimación LLM.

### Preguntas al owner (Gate D potencial)

1. **Q1 — Alcance v1 de implementación:** ¿se aprueba implementar primero solo el núcleo **determinista** (`reliability_score` puro + cola de revalidación en lectura/dry-run en `vanta-memory`) dejando fuera todo LLM? *Recomendado: sí* (costo mínimo, cero dependencia de red, respeta ADR-0070).
2. **Q2 — Brazo LLM (P(IK) / verbalized confidence):** ¿existe presupuesto y necesidad de evaluar un brazo opt-in tras `remote-inference`, o se difiere hasta medir el baseline determinista? *Recomendado: diferir hasta tener resultados B0/B1/C1 del protocolo §6.*
3. **Q3 — Dataset y owner de calibración:** ¿qué corpus servirá como dataset etiquetado con `y ∈ {0, 1}` y casos de laguna (p.ej. subset etiquetado de `evals/` o corpus sintético + revisión humana), y quién es su owner? *Recomendado: asignar owner antes de aprobar cualquier umbral por defecto.*
4. **Q4 — Extensión de `AbstentionReason`:** ¿se agregan `InsufficientCoverage` y `UnresolvedConflict` al enum `#[non_exhaustive]` del core (impacta wire HTTP/MCP) o se exponen primero solo en la capa de `vanta-memory`? *Recomendado: prototipar en `vanta-memory` y promover al wire solo tras validar valor en §6.*
5. **Q5 — Deuda de DTOs de métricas:** ¿se abre un `FIND` separado para reconciliar `OperationalMetricsSnapshot` (58), `OperationalMetrics` (52) y `operational_metrics_to_pydict` (37) y corregir el doc drift de `text_lexical_query_ms`/`hybrid_query_ms`? *Recomendado: sí, previo a añadir gauges de meta-memoria.*

### Follow-ups propuestos (no ejecutados en esta tarea)

| # | Follow-up propuesto | Qué entrega | Depende de |
|---|---|---|---|
| 1 | `FIND` (doc/DTO métricas) | Corregir doc drift de `fetch_max` en `src/sdk/types.rs:565,573` y decidir qué campos faltantes exponer en `OperationalMetrics` y `vantadb-python/src/convert.rs`. | Q5 |
| 2 | Slice 1 (`vanta-memory`, determinista) | Función pura `compute_reliability_score` + tests unitarios de propiedades (monotonía en edad/contradicciones, `heat` sin efecto, `0` si cuarentena/superseded). | Q1 |
| 3 | Slice 2 (`vanta-memory`, cola dry-run) | Generador de `RevalidationCandidate` acotado por presupuesto, cooldown y cuota anti-starvation (sin mutación destructiva, paralelo a `run_decay_pass`). | Slice 1 |
| 4 | Slice 3 (calibración) | Dataset versionado con hash + script reproducible de Brier, ECE (`M` bins), diagrama de fiabilidad y curva selective-risk para B0/B1/B2/C1. | Q3 |
| 5 | Slice 4 (abstención wire / LLM opt-in) | Evaluar promoción de `InsufficientCoverage`/`UnresolvedConflict` a `AbstentionReason` y, solo si Q2 es GO, estimador P(IK) tras `remote-inference`. | Q2, Q4, Slice 3 |

## Fuentes

- Código verificado en `HEAD` `c8d9c34e4`: `src/sdk/api/admin.rs:154`, `src/sdk/types.rs:544-649`, `src/metrics/core/snapshot.rs:46-190`, `vantadb-python/src/convert.rs:706-749`, `src/sdk/search/audit.rs:11-25`, `src/sdk/types/search.rs:247`, `src/sdk/types/record.rs:153-270,448-522`, `src/sdk/api/memory.rs:3620`, `src/sdk/search/page.rs:443-452,483-493,523-536`, `src/sdk/serialization/vector_types.rs:217-244`, `src/config.rs:1649,1658,1671`, `src/entity/linking.rs:150`, `vanta-memory/src/core/abstractions/types.rs:245-270`, `vanta-memory/src/core/abstractions/llm_runner.rs:91`, `vanta-memory/src/core/dream/mod.rs:189,204,229,383`, `vanta-memory/src/core/hooks/auto_recall.rs:126,768`, `Cargo.toml:163,172-173`, `vanta-memory/Cargo.toml:73,96`.
- Documentación interna relacionada: [mgr-03-governance-dimensions.md](./mgr-03-governance-dimensions.md), [mgr-06-conflict-resolution.md](./mgr-06-conflict-resolution.md), [mgr-08-consolidation.md](./mgr-08-consolidation.md), [gobernanza-validacion-proyecto.md](./gobernanza-validacion-proyecto.md), [ADR-0070](../architecture/adr/ADR-0070-governance-placement.md), [ADR-0046](../architecture/adr/ADR-0046-schema-v2-migracion-unica.md).
- Marcos conceptuales (sin citar métricas ni resultados empíricos de terceros): monitoreo-control en metamemoria (Nelson y Narens) y abstención selectiva / estimación de conocimiento propio P(IK) / calibración con Brier score y ECE.
