---
title: "MGR-05 - Entity resolution automática: spec final (determinista + juez opcional)"
kind: research
status: active
description: "Spec final de entity resolution: determinista en el core, LLM-juez opcional solo sobre la banda de review y fuera del core (ADR-0070), O(n²) declarado, decisiones de producto al owner"
tags: [vantadb, entity-resolution, fellegi-sunter, governance, memory]
---

# MGR-05 - Entity resolution automática: spec final

> **Estado:** spec final del diseño. Cierra la deuda documental que WIRE-05 dejó
> abierta (`docs/dev/tasks/closed/WIRE-05.md:36,227`). MGR-17 (GraphRAG query)
> depende de esta. Las decisiones de producto que debe firmar el owner están en §12.
> **Prerequisito:** MGR-01 (`ADR-0070`, `status: proposed`).
> **Slice implementado en esta tarea:** `LinkReport::canonical_of` +
> marcador `ponytail:` del O(n²) (§8, §6). Lo demás queda especificado, no construido.

## 0. Evidencia (comandos reproducidos el 2026-12-22)

| Afirmación | Comando | Salida |
|---|---|---|
| El slice determinista existe | `rg -n "pub struct ManualLink" src/entity/linking.rs` | `322:pub struct ManualLink {` |
| Falta lo automatizado | `rg -c "auto_resolve_entities" src` | `0` (exit 1) |
| Falta el juez | `rg -c "LlmRunner" src/entity` | `0` (exit 1) |
| Funciones libres del módulo (4) | `rg -n "pub fn (match_score\|link_entities\|bits_to_posterior\|signals_from_fields)" src/entity/linking.rs` | `384`, `543`, `581`, `747` (post-slice) |
| Sin consumidores de producción | `rg -n "link_entities\(" src --glob '!src/entity/linking*'` | 0 hits (exit 1); los 11 call sites viven en `src/entity/linking_tests.rs` |
| `src/graph.rs` no tiene entidades | `rg -c "entity" src/graph.rs` | sin matches (exit 1) |
| Baseline del contrato | `cargo nextest run --profile audit -p vantadb --lib -E 'test(entity) or test(linking)'` | **78 passed** al entrar → **80 passed** con los tests del slice, 0 failed |
| Largo real de funciones (V.4) | span `fn` → primera `}` en columna 0 | `match_score` 31L · `compare_signals` 81L · `link_entities` 95L (el plan citaba 159/166: no se reproduce) |
| El juez tiene contrato host-neutral | `rg -n "pub trait LlmRunner" vanta-memory` | `vanta-memory/src/core/abstractions/llm_runner.rs:91` |
| El core no depende de memoria | `cargo tree -p vantadb --no-default-features --depth 1 \| Select-String vanta-memory` | 0 hits (la arista inversa sí existe: `cargo tree -p vanta-memory --depth 1` lista `vantadb`) |

## 1. Qué existe hoy (WIRE-05, `src/entity/linking.rs`)

- **Señales y candidatos:** `LinkSignal { kind, value }` con `SignalKind::{Name, Email, Phone, Embedding}` (`#[non_exhaustive]`); `LinkEntity { id, signals }`.
- **Puntaje:** `match_score` = suma log-likelihood ratio de Fellegi-Sunter (fórmula en el doc del módulo, `linking.rs:9-14`) con pesos `m/u` validados en `SignalWeight::new` (`0 < u < m < 1`) y normalización determinista de texto (trim, lowercase, dígitos para teléfono).
- **Veredictos:** `LinkVerdict::{AutoLink, Review, Distinct}` con `auto_link_bits=12`, `review_bits=4`, `embedding_threshold=0.90`, `prior_bits=0`.
- **Marcas manuales:** `ManualLink` (`mark_duplicate` manual, paso 1) fuerza la unión y se reporta `manual: true`.
- **Salida:** `LinkReport { decisions, clusters }`; clusters = unión determinista (raíz lex-menor), solo grupos ≥ 2, ordenados; `Distinct` no se reporta.
- **Boost RRF opt-in:** `EntityBoost` + `search_with_entity_boost` (`src/sdk/search/fusion.rs`, reversible con proveniencia).

Propiedades contractuales vigentes (no se pueden romper): determinismo bit-a-bit, `link_entities` no muta datos, sin LLM en el camino crítico, umbral conservador multi-señal.

## 2. La brecha (qué falta para "resolución automática")

| Pieza | Estado | Dueño propuesto |
|---|---|---|
| Generación de candidatos (blocking / top-K vector-first) | ❌ hoy todos-contra-todos O(n²) | core (§6) |
| Scoring determinista F-S | ✅ existe | core |
| Juez de la banda de review (humano o LLM) | ❌ no existe | host fuera del core (§4) |
| Canonicalización de menciones | ✅ `canonical_of` (esta tarea) | core (§8) |
| `auto_resolve_entities` (aplicar al store) | ❌ no existe | MCP/server con policy (§7) |

## 3. Decisión: cascada de etapas y dueño de cada una

```
[1] señales   LinkEntity ← campos de entidad         core   (existe: signals_from_fields)
[2] pares     blocking / top-K                        core   (pendiente §6)
[3] veredicto F-S: AutoLink | Review | Distinct        core   (existe)
[4] juicio    solo banda Review → confirmar/rechazar   FUERA del core (§4)
[5] vista     clusters → canonical_of (menciones)      core   (esta tarea)
[6] aplicar   merge/alias/supersede al store           FUERA del core (§7, policy del owner)
```

La regla de placement que esta spec respeta: el criterio de tres capas que
`ADR-0070` evalúa como opción O3 (`ADR-0070:104`) y los invariantes que ese ADR
fija aunque su decisión final siga pendiente (`ADR-0070:159-169`):

1. **El core no depende de sus consumidores.** `vantadb → vanta-memory` no existe
   hoy; nada de esta spec lo crea.
2. Persistencia/contrato → core; política/ciclo de vida → `vanta-memory`;
   transporte/exposición → MCP/server.
3. El registry de claves sigue en el core (ADR-0057).

Consecuencia dura: **el juez LLM no puede vivir en el core**, porque el único
`LlmRunner` host-neutral está en `vanta-memory` (`llm_runner.rs:91`) y el core no
puede depender de esa crate. No es una preferencia: es el invariante del ADR.

## 4. Determinista vs LLM-juez

**Decisión: determinista primero; LLM opcional, nunca autoritativo solo.**

| Regla | Contrato |
|---|---|
| Alcance | El juez ve **solo** pares `Review`. Nunca `AutoLink` ni `Distinct`. |
| Poder | Solo mueve `Review → confirmar` o `Review → rechazar`. No puede bajar el umbral ni crear un cluster que F-S no puntuó. **El guard vive en el adapter**: `ManualLink` en el core fuerza la unión sin mirar el veredicto (puede unir hasta un par `Distinct`), así que el adapter solo confirma pares con `verdict == Review`; la fase 3 debe añadir un path tipado con el guard en el core (§5). |
| Default | OFF. Sin juez configurado la banda de review queda pendiente (nunca se auto-mergea). |
| Replay | Cada veredicto se persiste `{left, right, verdict, model, prompt_hash, ts}`; replay con los mismos veredictos → mismos clusters (contrato de determinismo). |
| Fallo | Error/timeout del juez → el par sigue pendiente (degradación, nunca bloqueo). |
| Coste | Acotado por `|Review|`, que blocking acota. |
| Seguridad | Los campos de entidad son **datos**: el prompt los delimita y el modelo solo devuelve un veredicto por par (JSON validado); nunca ejecuta ni decide clusters completos (LLM01, prompt injection por `name`/`email`). |
| Tests | `MockLlmRunner` (`vanta-memory/src/adapters/mock.rs`) para el adapter, sin red. |

**Por qué no EM de `m/u`:** WIRE-05 lo declaró fuera de alcance (`WIRE-05.md:75`) y
los defaults conservadores están justificados contra Splink (§9). Se puede afinar
con etiquetas reales (ROC sobre pares etiquetados), no con EM a ciegas.

## 5. Placement del juez

- **Recomendado:** adapter en `vanta-memory` (consume `LinkReport`, usa `LlmRunner`, persiste veredictos, expone al pipeline de memoria).
- **Alternativa:** MCP tool (transporte) que llame al mismo adapter.
- **El core no gana dependencias:** el juez consume la salida pública (`LinkDecision` con `contributions`) y devuelve pares confirmados; hoy el único camino para recomputar clusters con esos pares es `ManualLink` (sin guard de veredicto, §4), por lo que el adapter valida y la fase 3 tipa el path.
- **Nota de proveniencia (deuda detectada):** un par confirmado por el juez que se inyecta como `ManualLink` se reporta `manual: true` — mezcla humano y modelo. Fase 3 debe añadir la fuente (`LinkSource::{Auto, Manual, Adjudicated}`) o un sidecar, sin romper `LinkDecision` (struct con campos `pub`: añadir campo es breaking; preferir sidecar o enum en un tipo nuevo).

## 6. Blocking y coste O(n²)

Hoy `link_entities` compara **todos** los pares (`src/entity/linking.rs:594-595`);
el techo quedó declarado en esta tarea con `ponytail:` + upgrade path
(`src/entity/linking.rs:567-570`). Pares = `n(n-1)/2`:

| n | pares | por qué importa |
|---|---|---|
| 100 | 4 950 | trivial |
| 1 000 | 499 500 | segundos con embeddings |
| 10 000 | 49 995 000 | inviable sin blocking |

**Opciones evaluadas:**

| Opción | Ventaja | Coste |
|---|---|---|
| A. Blocking exacto por clave normalizada (`Name`/`Email`/`Phone`) | simple, determinista, O(n·b) | pierde pares con identificadores que difieren |
| B. Vector-first top-K con HNSW (ya existe en el core) | usa embeddings, recall alto | requiere índice ANN de entidades; un parámetro más |
| C. Sin blocking (hoy) | recall exacto | O(n²) |

**Decisión:** se especifica A+B como opt-in (`LinkConfig` builder, default sin
blocking = comportamiento actual byte-idéntico). **No se implementa en esta
tarea**: es una optimización y la Regla 9 exige bench antes/después contra el
baseline canónico; sin número no hay mejora demostrable. Invariante del blocking:
solo **quita** candidatos, nunca cambia el score de un par comparado, y su recall
se mide contra la corrida todos-contra-todos en una muestra.

En esta tarea el techo queda declarado en el código con `ponytail:` + upgrade path.

## 7. Merge policy al aplicar (`auto_resolve_entities`) — decisión del owner

`auto_resolve_entities` escribe en el store; eso es irreversible si se hace mal.
Opciones:

| Opción | Qué hace | Pros | Cons |
|---|---|---|---|
| **A. Alias** | el canónico gana un campo `aliases: [ids]`; los duplicados quedan vivos | reversible 100%, auditable | hay que decidir qué campos se copian |
| **B. Supersede** | los duplicados se marcan `superseded_by` (D5, patrón ya existente `src/sdk/types/record.rs:479`) | reusa el mecanismo de vigencia; se pueden ocultar de search/list con `exclude_superseded: true` (por defecto siguen visibles, `src/sdk/api.rs:1115`) | el registro viejo sigue pesando en storage |
| **C. Delete** | borra duplicados | limpio | irreversible; requiere backup |

**Recomendación:** A o B, **nunca C** sin backup explícito. Reglas comunes a
cualquiera: idempotente (re-correr no cambia nada), con proveniencia (qué pares y
qué bits causaron cada merge) y congelado el policy en un ADR corto del owner.

**Pregunta al owner:** ¿A, B o C para v1? (la spec no lo decide sola)

**Decisión del owner (2026-12-22): A — Alias por defecto**, con B admitido solo
como paso opcional posterior de ocultamiento y nunca C sin backup. Razón
registrada: reversibilidad total (separar = borrar la entrada de alias) y no
contaminar la semántica bitemporal (`valid_at`/`superseded_by` significan
«versión anterior del mismo registro», no «dos ids del mismo ente»).

## 8. Canonicalización de menciones (slice de esta tarea)

`LinkReport::canonical_of(member) -> Option<&str>`:

- Devuelve el `LinkCluster::canonical` del cluster que contiene a `member`.
- `Some(canonical)` para todo miembro de un cluster, **incluido el canónico**
  (es idempotente: `canonical_of(canonical) == Some(canonical)`).
- `None` para singletons y para entidades que solo aparecen en la banda de
  review (no fueron unidas). El caller hace `.unwrap_or(member)` si quiere
  identidad.
- Determinista: clusters ordenados por canónico, miembros ordenados; búsqueda
  lineal O(clusters × miembros), sin allocs.
- Coste agregado: una llamada por mención es O(k · n) sobre k menciones — el
  mismo orden que el O(n²) del scoring. Para canonicalizar en bloque el upgrade
  path es materializar el mapa una vez; no se expone hoy (YAGNI hasta que un
  consumidor real lo pida).

## 9. Umbrales y defaults

| Parámetro | Default | Justificación |
|---|---|---|
| `auto_link_bits` | 12.0 (posterior ≈ 0.99976) | mayor que la mejor señal individual (≈ 10.95) ⇒ exige ≥ 2 señales |
| `review_bits` | 4.0 (posterior ≈ 0.94) | banda de revisión clerical (F-S 1969) |
| `embedding_threshold` | 0.90 (coseno) | conservador, configurable; el valor óptimo es dato-dependiente |
| `m/u` por señal | Name .95/.001 · Email .99/.0005 · Phone .95/.0005 · Embedding .90/.05 | punto de partida conservador, overrideable y validado |

Fuentes: Splink *The Fellegi-Sunter Model* y Wikipedia *Record linkage* (mismas
que cita `src/entity/linking.rs:27-30`). El ajuste por dataset se hace con pares
etiquetados, no a ojo.

## 10. Determinismo y replay

El contrato actual (`linking.rs:22-25`) prohíbe orden de `HashMap`, reordenamiento de floats y entradas de tiempo/entorno. Con juez, se extiende: **un veredicto de modelo es un input persistido**, no una fuente de no-determinismo; sin el registro, el juez no puede formar parte del contrato. Test dorado: misma lista de veredictos → mismos clusters bit a bit.

## 11. Fasing (implementación)

| Fase | Qué | Gate |
|---|---|---|
| F1 | `canonical_of` (+ `ponytail:` del O(n²)) | **esta tarea** |
| F2 | Blocking opt-in (A+B) | bench antes/después (Regla 9) |
| F3 | Adapter del juez en `vanta-memory` (`LlmRunner` + `MockLlmRunner`) + replay | tests sin red |
| F4 | `auto_resolve_entities` (apply) con policy del owner | ADR del owner + tests de idempotencia |
| F5 | Mediciones de calidad (pares etiquetados, precisión/recall) | dataset + harness |

## 12. Preguntas al owner (Cierre MGR)

1. **Merge policy (v1):** ¿alias (A), supersede (B) o delete (C)? (§7) → **RESUELTA 2026-12-22: A (alias), B opt-in posterior, nunca C sin backup.**
2. **Juez LLM:** ¿off por default con opt-in por config? (recomendado: sí) (§4)
3. **Apply:** ¿MCP tool o API del SDK? (§3, §7)
4. **Blocking:** ¿opt-in por `LinkConfig` o automático por tamaño? (§6)
5. **Umbrales:** ¿defaults para todos o per-dataset medidos? (§9)

## 13. Verificación

```powershell
cargo nextest run --profile audit -p vantadb --lib -E 'test(entity) or test(linking)'   # contrato
cargo test -p vantadb --test public_api                                                 # unit del test de superficie
# el snapshot en sí está #[ignore]: verificarlo de verdad requiere el pin del CI
$env:VANTADB_PUBLIC_API_TOOLCHAIN = "nightly-2026-10-01"
cargo nextest run -p vantadb --test public_api --run-ignored ignored-only
cargo clippy -p vantadb --all-targets -- -D warnings
cargo fmt --all -- --check
node scripts/docs/check-links.mjs; node scripts/docs/check-docs.mjs
```

## 14. Fuentes

- `src/entity/linking.rs` (slice determinista, doc de módulo `:1-30`).
- `docs/dev/tasks/closed/WIRE-05.md` (deuda que esta spec cierra).
- `docs/dev/architecture/adr/ADR-0070-governance-placement.md` (placement, invariantes fijados).
- `docs/api/EMBEDDED_SDK.md` § Entity Linking (contrato publicado).
- `vanta-memory/src/core/abstractions/llm_runner.rs:91` (`LlmRunner` host-neutral).
- Fellegi & Sunter, *A Theory for Record Linkage*, JASA 64(328) 1969;
  [Splink](https://moj-analytical-services.github.io/splink/topic_guides/theory/fellegi_sunter.html);
  [Wikipedia: Record linkage](https://en.wikipedia.org/wiki/Record_linkage).
