---
title: "MGR-06 - Resolución de conflictos entre axiomas: modelo AGM/TMS (spec)"
kind: research
status: active
description: "Modelo formal de conflicto entre axiomas: belief base + TMS (justificaciones IN/OUT, nogoods, retirada) + entrenchment AGM como selection function; mapeo a las piezas existentes (superseded_by, mark_contradiction, dream, merge), slice mínimo y fasing"
tags: [vantadb, memory-governance, agm, tms, conflict-resolution, axioms]
---

# MGR-06 - Resolución de conflictos entre axiomas: modelo AGM/TMS

> **Estado:** spec del modelo. La capacidad `detect_conflicts`/`resolve_conflict`
> sigue `[PROPUESTA]` (`docs/specs/SPEC.md:19`, `docs/dev/strategy/ROADMAP-v0.7.md:28,37`):
> esta spec decide el modelo formal y qué se implementa ahora.
> **Prerequisito:** MGR-01 (`ADR-0070`, placement de gobernanza).
> **Slice implementado en esta tarea:** `entrenchment` (orden total + basis) en
> `src/sdk/merge.rs` (§12). Lo demás queda especificado, no construido.
> **Solape declarado:** MEMG-01 (detección en L1, cerrada) · MGR-12 (confidence) ·
> MEMG-25 (`MemoryRecord`, schema v3).

## 0. Evidencia (comandos reproducidos el 2026-12-22)

| Afirmación | Comando | Salida |
|---|---|---|
| No existe implementación de la capacidad | `rg -n "detect_conflicts\|resolve_conflict" src vanta-memory` | 0 matches (exit 1) |
| La spec inicial existió y se archivó | `git cat-file -e 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` → exit 0; `... HEAD:...` → exit 128 | 0 / 128 |
| El sketch inicial no define modelo | `git show 29d1eefbe^:docs/dev/research/archive/Investigacion-plan.md` §Governance | solo `db.detect_conflicts(namespace=...)` + print |
| Las marcas siguen en PROPUESTA | `rg -n "detect_conflicts\|resolve_conflict" docs/specs/SPEC.md docs/dev/strategy/ROADMAP-v0.7.md` | `SPEC.md:19`, `ROADMAP-v0.7.md:28,37` |
| Contrato del harness L1 | `cargo nextest run --profile audit -p vanta-memory --test l1_contradiction` | **15 passed, 0 failed** (baseline y tras el slice) |
| Lib tests del merge | `cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'` | **26 passed** (22 existentes + 4 del slice), `merge_tests.rs` sin modificar |
| Puntero único de retirada | `rg -n "pub superseded_by" src/sdk/types/record.rs` | `479: pub superseded_by: Option<String>` |
| La segunda contradicción se descarta | `rg -n "already superseded" vanta-memory/src/core/record/l1_writer.rs` | `:424-430` (skip) + test `already_superseded_target_is_not_remarked` |
| Los edges ya soportan múltiples justificaciones | `rg -n "LABEL_SUPERSEDED_BY\|LABEL_SUPERSEDES_EDGE" src/sdk` | `src/sdk/api/graph.rs:26-27`; consumidos en `src/sdk/api/memory.rs:1882,3285,3569` |
| `resolve_axioms` sirve axiomas superseded | `rg -n "exclude_superseded" vantadb-mcp/src/axioms.rs` | `:49` → `exclude_superseded: false` |
| Dos órdenes de entrenchment declarados y divergentes (L1 sin orden) | Dream: `rg -n 'sort_by\|priority' vanta-memory/src/core/dream/mod.rs`; merge: `rg -n 'fn entrenchment\|updated_at_ms\.cmp\|incoming_bytes\.cmp' src/sdk/merge.rs` | dream `:402-408` (priority, created_at) vs merge `:165-186` (`entrenchment`: updated_at_ms `:169`, bytes `:175`); L1 no declara orden (decide el LLM) |

## 1. Qué existe hoy (piezas reutilizables)

- **Creencia y claim:** un record `(namespace, key)` con `MemoryRecord` (`src/sdk/types/record.rs:448-523`, 23 campos `pub` medidos, V.4 🟡). Su *claim* es el fingerprint `payload + metadata` (`content_bytes`, `src/sdk/merge.rs:114-117`) — el único campo que el merge compara.
- **Retirada (OUT):** `superseded_by: Option<String>` + `superseded_at_ms` (`record.rs:474-482`; ADR-0028). La marca es suave: el record se conserva (`soft-dead, recoverable`) y se puede ocultar con `exclude_superseded` (default `false`, `record.rs:693`).
- **Ventana de validez (bitemporal):** `valid_at_ms`/`invalid_at_ms` (ADR-046 §D3) con predicados `is_valid_at` (`record.rs:563`) y `validity_overlaps` (`record.rs:570`).
- **Dos caminos de retirada que divergen:** `Embedded::supersede()` setea puntero + `superseded_at_ms` + `invalid_at_ms = now` (`src/sdk/api/memory.rs:3523-3527`); `mark_contradiction()` setea solo el puntero y `updated_at` (`vanta-memory/src/core/record/lifecycle.rs:96-118`) → **el contradicho sigue `is_valid_at(t) == true`**.
- **Detección:** MEMG-01 en L1 con juicio LLM (`contradicts`, `l1_contradiction.rs`), heurística de buckets en dream (`resolve_contradictions`, `dream/mod.rs:382-423`), y detección de conflicto en merge a igual reloj (`merge.rs:150-157,217-229`).
- **Resolución heurística:** `resolve_contradictions` ordena por `(priority desc, created_at desc)` y emite `ContradictionProvenance` sobre clones (`dream/mod.rs:402-419`) — no muta los records del caller.
- **Axiomas (MCP):** namespace reservado `_axioms`, record por axioma con `payload {"id","name","description"}`, Iron Axioms hardcodeadas (`vantadb-mcp/src/axioms.rs:15-29`); `read_axioms` (`tools.rs:3079`), `write_axiom` con TrustGuard (`:3086-3144`), `delete_axiom` duro (`:3146-3159`).
- **Merge multi-escritor:** LWW explícito sobre `(updated_at_ms, content bytes)` con conflicto detectado a igual reloj (ADR-0055, `merge.rs`).

## 2. La brecha (medida)

| Brecha | Evidencia | Dueño propuesto |
|---|---|---|
| Justificación OUT única (no set) | `superseded_by` escalar + skip de re-marca (`l1_writer.rs:424-430`) | core (schema, MEMG-25) |
| Sin registro de nogoods | `rg -n "_nogoods\|struct .*Nogood\|enum .*Nogood" src vanta-memory` → 0 matches (exit 1): no existe namespace ni tipo persistido | core (persistencia) + vanta-memory (policy) |
| Entrenchment no declarado (2 órdenes + LLM sin orden) | §0 | vanta-memory (policy) + core (floor determinista) |
| Retirada y validez desalineadas | `mark_contradiction` no cierra `invalid_at_ms` | vanta-memory |
| Axiomas OUT se sirven como IN | `axioms.rs:49` `exclude_superseded: false` | MCP |
| `write_axiom` no detecta conflicto | `tools.rs:3086-3144` (solo TrustGuard) | MCP + policy |
| `delete_axiom` sin registro de retirada | `tools.rs:3146-3159` (delete duro) | MCP |
| CARE no aplicado al recall | `exclude_superseded` default `false` | SDK/MCP (decisión owner) |

## 3. AGM: creencias, operaciones, postulados

AGM (Alchourrón-Gärdenfors-Makinson 1985; fuente: [SEP Logic of Belief Revision](https://plato.stanford.edu/entries/logic-belief-revision/)) define tres operaciones sobre un belief set `K`:

- **Expansión** `K + φ = Cn(K ∪ {φ})` — agregar sin restaurar consistencia.
- **Contracción** `K ÷ φ` — quitar `φ` con pérdida mínima: subconjunto maximal de `K` que no implica `φ` (partial meet, seleccionado por una selection function).
- **Revisión** `K * φ = (K ÷ ¬φ) + φ` (identidad de Levi) — agregar `φ` restaurando consistencia.

Postulados de contracción: Closure, Success, Inclusion, Vacuity, Extensionality, **Recovery**. Postulados suplementarios (Conjunctive overlap/inclusion) caracterizan la contracción transitively-relational, que equivale a la contracción por **entrenchment epistémico** `≤_E` ([SEP §2.2](https://plato.stanford.edu/entries/logic-belief-revision/)): `q ∈ K÷p` syss `q ∈ K` y (`p < p∨q` o `p` es tautología). `≤_E` debe ser transitivo, conectado (total) y respetar dominancia.

**Lo que VantaDB puede y no puede asumir:**

1. **Belief base, no belief set.** Un record es texto + metadata; no hay `Cn` y la contradicción no es decidible por lógica. El marco aplicable es el de *belief bases* ([SEP §5](https://plato.stanford.edu/entries/logic-belief-revision/)), donde los postulados se piden sobre la *selection function*, no sobre la clausura.
2. **Recovery no vale por diseño.** La retirada de VantaDB conserva el record pero el puntero `superseded_by` es único y no se re-escribe: reinsertar la creencia no recupera la anterior. Eso corresponde a **severe withdrawal** ([SEP §2.3](https://plato.stanford.edu/entries/logic-belief-revision/)), no a contracción AGM completa. La spec lo declara: el operador es retirada severa + revisión no priorizada.
3. **Revisión no priorizada.** El trust gate (`validate_axiom_trust_guard`, `dream/mod.rs:189-198`; cuarentena ADR-046 §D5) puede rechazar el input `φ`: es el caso de *revisión no priorizada* donde Success no vale para todo `φ`.

## 4. TMS: justificaciones IN/OUT, nogoods, backtracking

TMS ([Wikipedia: Reason maintenance](https://en.wikipedia.org/wiki/Reason_maintenance); Doyle 1979; de Kleer ATMS 1986):

- Cada nodo (creencia) está **IN** o **OUT**. Una **justificación** `SL(IN-list, OUT-list)` hace IN al nodo si todos sus IN-list están IN y todos sus OUT-list están OUT.
- Una **premisa** no necesita justificación.
- Un **nogood** es un conjunto de assumptions que no pueden estar todos IN a la vez. Al derivar una contradicción, el sistema registra el nogood y hace **dependency-directed backtracking**: retracta una assumption del nogood, propaga, y elige según una preferencia.
- **ATMS** (de Kleer 1986) generaliza a múltiples contextos: una creencia puede tener varias justificaciones simultáneas (varios entornos), y el conjunto de nogoods define qué combinaciones de assumptions son inconsistentes.

**Mapeo directo a VantaDB:**

| TMS | VantaDB hoy | Evidencia |
|---|---|---|
| Nodo/creencia | record `(namespace, key)` | `record.rs:448` |
| Premisa | record sin `superseded_by` y sin `derived_from` | `record.rs:479,506` |
| IN | `superseded_by=None ∧ is_valid_at(t) ∧ ¬expirado ∧ ¬cuarentenado` | `record.rs:563`; cuarentena `record.rs:510` |
| OUT | `superseded_by=Some(new)` | `record.rs:479` |
| Justificación OUT | "OUT porque `new` está IN" — puntero único + edge `superseded_by`/`supersedes_edge` | `src/sdk/api/graph.rs:26-27`; `src/sdk/api/memory.rs:3560-3575` |
| Nogood | implícito: el par contradicho | `lifecycle.rs:96` |
| Backtracking dirigido por dependencias | `resolve_contradictions` elige ganador por prioridad/fecha | `dream/mod.rs:402-419` |
| Entornos múltiples (ATMS) | ❌ no existe: sola justificación | `l1_writer.rs:424-430` |

## 5. Modelo propuesto para VantaDB

**Decisiones del modelo (por evidencia, no por producto):**

- **M1. Belief base finita** `K` = records vivos de un namespace. El claim de `r` es `⌜r⌝ = content_bytes(r)`.
- **M2. Oráculo de inconsistencia `O`**, no clausura: `O(K)` devuelve los nogoods (pares hoy). Los detectores existentes (MEMG-01 LLM, dream buckets, merge tie-break) son implementaciones parciales de `O` y deben emitir la **misma forma** de nogood.
- **M3. Estado por creencia `IN/OUT/suspendida`** (la cuarentena es "suspendida": ni IN ni OUT; el trust gate decide su admisión).
- **M4. Retirada = marcar OUT con justificación**, nunca borrar (ADR-0028). Multi-justificación: el set de justificaciones vive en los edges del grafo; `superseded_by` queda como puntero primario (wire-compat).
- **M5. Revisión:** `K * φ = (K ÷ N(φ)) + φ`, donde `N(φ)` son los nogoods que `φ` activa. El input `φ` siempre gana: el único rechazo es el trust gate (revisión no priorizada).
- **M6. Entrenchment total determinista** (§7) elige el retirado en cada nogood: se retira el **menos** entrenched.

**Postulados que se verifican sobre el operador:**

| Postulado | ¿Se puede cumplir? | Cómo |
|---|---|---|
| Success (revisión) | sí, salvo trust gate | `write_axiom` admite o cuarentena explícita |
| Consistency | sí por construcción | tras resolver un nogood, no quedan dos miembros IN |
| Inclusion / Vacuity (retirada) | sí | la retirada no agrega creencias |
| Extensionality | sí | claim = fingerprint canónico, no texto crudo |
| Recovery | **no** (por diseño) | severe withdrawal: puntero no recuperable |

## 6. Nogoods: forma canónica y persistencia

**Forma canónica:** `(namespace, {a, b})` con `a < b` por clave de almacenamiento ordenada, más `source` (detector), `at_ms` y `claim_fingerprints` de ambos lados. Dos nogoods con el mismo par son el mismo nogood (dedupe por clave canónica).

**Persistencia propuesta:** record en namespace reservado `_nogoods` (mismo patrón que `_axioms`, MCP-33), `key` = hash del par canónico, `payload` JSON con el nogood. Es contrato de persistencia → core (ADR-0070 criterio 2). El edge set del grafo (`superseded_by`/`supersedes_edge`) materializa la parte IN/OUT; el record de nogood materializa "estos no pueden estar ambos IN" aunque la retirada se revierta.

**Por qué no un campo nuevo en `MemoryRecord` ahora:** `record.rs` es zona de MEMG-25 (schema v3) y el wire postcard cambiaría (breaking). Hasta 1.0, `superseded_by` + edges + `_nogoods` cubren el modelo sin tocar el wire.

## 7. Entrenchment (`≤_E`) propuesto

Orden total, de más fuerte a más débil (se retira el menor):

1. **Clase de proveniencia:** `Asserted` > `Derived` (ADR-046 §D2: lo derivado es consecuencia, no fuente).
2. **Confianza:** mayor `confidence` > menor (ADR-046 §D4; MGR-12 define el score).
3. **Aplicabilidad temporal:** válido en `t` > no válido (ADR-046 §D3).
4. **Recencia del escritor:** mayor `updated_at_ms` > menor (el merge ya lo usa).
5. **Tie-break canónico:** mayores `content bytes` (determinista y convergente; el merge ya lo usa).

**Estado actual:** el merge implementa exactamente (4)+(5) — es el *floor* determinista y total; dream implementa (prioridad, created_at) que no está en la lista; L1 no tiene orden (decide el LLM). La spec pide **unificar** en vanta-memory (policy) reusando el floor del core. Sin orden total no hay selección determinista reproducible.

## 8. Retirada: hallazgos y reglas

- **H1. Dos definiciones de IN divergen:** tras `mark_contradiction`, `superseded_by=Some` (OUT por puntero) pero `is_valid_at` sigue `true` (IN por ventana). `supersede()` sí cierra la ventana. **Regla propuesta:** todo OUT cierra `invalid_at_ms = now` (una sola definición) o se documenta por qué el puntero es la única fuente.
- **H2. Segunda contradicción descartada:** `already_superseded_target_is_not_remarked` preserva la cadena original. **Regla propuesta:** no reescribir el puntero primario, pero **agregar** la justificación al edge set y al nogood log (el ATMS no pierde entornos).
- **H3. `delete_axiom` borra sin retirada:** no queda OUT justification. **Regla propuesta:** delete = retirada + tombstone (o documentar el borrado como expansión negativa irreversible).

## 9. CARE: conflicto en retrieval

El recall puede inyectar creencias OUT como si estuvieran vigentes: `exclude_superseded` default `false` (`record.rs:661,693`). La literatura de conflicto en memoria de agentes lo mide: **CARE** (Conflict-Aware RAG, [arXiv 2508.15253](https://arxiv.org/abs/2508.15253)) separa contexto confiable de no confiable; **CALM** ([arXiv 2610.38573](https://arxiv.org/abs/2610.38573)) decoupla preservación de admisión (preservar registros superseded para reconstruir el pasado sin admitirlos en el presente); **LatticeMind** ([arXiv 2608.08236](https://arxiv.org/abs/2608.08236)) mantiene estado explícito por ítem y reconcilia solo casos semánticos no resueltos; **MemConflict** ([arXiv 2605.20926](https://arxiv.org/abs/2605.20926)) evalúa validez temporal/factual/contextual bajo conflicto. **Regla propuesta:** el default de retrieval excluye OUT (`exclude_superseded: true`) salvo en consultas históricas (`as_of_ms`), y el conflicto se anota (`contested: true`) cuando ambos lados son recuperables. Decisión del owner (§14).

## 10. Caso de uso: axiomas del MCP (`_axioms`)

- `read_axioms` sirve también axiomas con `superseded_by` (H1 al nivel axioma): un axioma retirado sigue gobernando. Fix mínimo: `exclude_superseded: true` (o mostrar el estado).
- `write_axiom` solo pasa TrustGuard: dos axiomas con contenido contradictorio y distinto `name` conviven sin nogood. No puede decidirse sin oráculo semántico: registrar el nogood cuando el caller declare `contradicts` (mismo patrón que MEMG-01) o cuando coincida `name`.
- `delete_axiom` es borrado duro (H3).
- `resolve_axioms` + `MAX_AXIOM_RECORDS` (10 000) es un `list` completo por lectura: aceptable (axiomas son pocos), documentado.

## 11. Placement (ADR-0070)

Criterio verificado en `ADR-0070` (invariantes fijados aunque la decisión final siga `proposed`):

| Capa | Pieza | Por qué |
|---|---|---|
| **Core (`src/`)** | storage de nogoods, edges IN/OUT, `entrenchment` floor (merge), fingerprint de claim | contrato de persistencia y datos (criterio 2) |
| **`vanta-memory`** | detección (LLM), policy de resolución, entrenchment unificado, dream | política/ciclo de vida (criterio 2) |
| **MCP/server** | `detect_conflicts`/`resolve_conflict`, `_axioms`/`_nogoods` tools, CARE en recall | transporte/exposición (criterio 2) |

El core no gana dependencia de `vanta-memory` (invariante 1 de ADR-0070).

## 12. Slice implementado en esta tarea (`src/sdk/merge.rs`)

El merge es el único lugar donde ya existen un **orden total declarado** y un **conflicto detectado**. Se formaliza como la selection function AGM:

- `EntrenchmentBasis::{Clock, ContentTieBreak}`: componente del order key que decidió (`updated_at_ms` o bytes canónicos).
- `Entrenchment { order, basis, same_content }`: resultado de la comparación `incoming vs existing` bajo `≤_E`.
- `Entrenchment::is_conflict()`: `!same_content && basis == ContentTieBreak` — la definición única de "conflicto detectado" (contenido distinto + igual reloj).
- `entrenchment(existing, incoming) -> Result<Entrenchment>`: única fuente del orden; `resolve_merge` delega.
- `resolve_merge` conserva **byte a byte** las decisiones (mismo order key, mismo conflict flag) y sus tests existentes (`merge_tests.rs`) pasan **sin modificarse**.

Lo que el slice **no** hace (y queda para fasing): multi-justificación, nogoods persistidos, entrenchment unificado, CARE, tools.

## 13. Fasing

| Fase | Qué | Gate |
|---|---|---|
| F1 | **esta tarea:** spec + `entrenchment` en merge | contrato L1 verde + lib merge verde |
| F2 | alinear `mark_contradiction` con la ventana de validez (H1) + justification set en edges (H2) | tests `l1_contradiction`/`dreaming` verdes |
| F3 | nogood record en `_nogoods` + dedupe canónico | test de integración con Fjall close/reopen |
| F4 | entrenchment único en vanta-memory consumiendo `confidence` (MGR-12) + policy de resolución | tabla de postulados (§5) con tests |
| F5 | tools `detect_conflicts`/`resolve_conflict` + CARE en recall | tests MCP (`mcp_tests.rs:474,7198`) + decisión owner |

## 14. Preguntas al owner (Cierre MGR)

1. **Retrieval de OUT:** ¿`exclude_superseded: true` por default (con `as_of_ms` para histórico) o mantener visible?
2. **Multi-justificación:** ¿edge set hasta 1.0 o campo `Vec` en schema v3 (breaking, MEMG-25)?
3. **Entrenchment:** ¿la confianza (MGR-12) es componente primario sobre el reloj?
4. **Superficie:** ¿`detect_conflicts`/`resolve_conflict` como tools MCP, API del SDK o ambas?
5. **Retirada:** ¿todo OUT cierra `invalid_at_ms` (una sola definición de IN)?
6. **CARE:** ¿opt-in por query o default?

## 15. Verificación

```powershell
cargo nextest run --profile audit -p vanta-memory --test l1_contradiction            # contrato
cargo nextest run --profile audit -p vantadb --lib -E 'test(merge)'                  # slice
cargo clippy -p vantadb --all-targets -- -D warnings
cargo fmt --check
node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs
pwsh scripts/validate-docs-coverage.ps1
```

## 16. Fuentes

- [SEP: Logic of Belief Revision](https://plato.stanford.edu/entries/logic-belief-revision/) (Hansson; AGM, entrenchment, severe withdrawal) — fetcheada 2026-12-22.
- [Wikipedia: Reason maintenance](https://en.wikipedia.org/wiki/Reason_maintenance) (TMS/ATMS, justificaciones, dependency-directed backtracking) — fetcheada 2026-12-22.
- [arXiv 2508.15253](https://arxiv.org/abs/2508.15253) CARE: Conflict-Aware RAG (EMNLP 2025) — verificado vía API arXiv 2026-12-22.
- [arXiv 2610.38573](https://arxiv.org/abs/2610.38573) CALM: Conflict-Aware Lifecycle Memory Governance — verificado vía API arXiv 2026-12-22.
- [arXiv 2608.08236](https://arxiv.org/abs/2608.08236) LatticeMind: conflict-aware memory primitive — verificado vía API arXiv 2026-12-22.
- [arXiv 2605.20926](https://arxiv.org/abs/2605.20926) MemConflict: evaluating long-term memory under conflicts — verificado vía API arXiv 2026-12-22.
- Código: `src/sdk/merge.rs` · `src/sdk/types/record.rs` · `vanta-memory/src/core/record/lifecycle.rs` · `vanta-memory/src/core/dream/mod.rs` · `vantadb-mcp/src/axioms.rs` · `vantadb-mcp/src/handlers/tools.rs`.
- ADRs: `ADR-0028` (supersession), `ADR-0046` (schema v2), `ADR-0055` (merge LWW), `ADR-0070` (placement).
