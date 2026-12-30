---
title: "FIND-937: el gate relacional corre después del decode del payload; el bitset del header lo puede adelantar"
kind: task
status: completed
description: "El decode de NodeMetadata en get_many_where se paga para candidatos que el gate relacional tira acto seguido (4410 de 4725 medidos), y el header con el bitset se lee aún más tarde. Se adelanta el header y se rechaza por máscara ANTES del decode: regla superconjunto (bitset == 0 nunca rechaza), máscara una vez por pata, digest de recall como guard."
---

# FIND-937: el gate relacional corre después del decode

## Metadata
- **Plan file:** [2026-12-16-backlog-codigo-workspace-4.md](../plans/2026-12-16-backlog-codigo-workspace-4.md) (Task 13, wave 3)
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-937`), hallazgo 3 de `FIND-932`
- **Origen:** sonda de `FIND-932` (`c28a6c6b`) · **Ver:** `FIND-932`, `FIND-936`, `FIND-935`, `FIND-915`
- **Esfuerzo:** 🟡 1-2 d · **Prioridad:** 🟡 Media
- **Tipo:** Rust
- **Medición:** `VANTA_TEXT_PROFILE=1 cargo run --release --example find929_fusion_breakdown -- --distinct --turns 330 --store <path>` (construir) + `--no-fill --keep` (consultar en proceso frío) → payload del decode y candidatos rechazados por pata (la tabla de §3 del historial; el cierre la re-ejecuta)
- **Estado (task status):** ✅ COMPLETED (2026-12-16) — contrato, tests, medición, digest y review P2-01 **✅ approve** (3 rondas).
  - Campo del task file. NO es el **estado de ejecución C0** de la recitation (`PLAN`/`ACT`/`VERIFY`/…).
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## SDP (Skill Discovery Protocol)

`campaign_discover_skills_v2 archivosClave="get.rs, lexical.rs, serialization/mod.rs" phase="BUILD" contractKeywords=["payload decode","bitset","relational gate","recall digest"] maxSkills=8`
→ `sdpVersion v3` · pinned: `deprecation-and-migration` (policy: storage/schema) · base: `campaign-executor`, `progreso`, `ponytail`, `source-driven-development`, `doubt-driven-development` · lifecycle BUILD: `incremental-implementation`, `test-driven-development`.

**SDP:** `deprecation-and-migration` (pinned, cargada) · base/lifecycle ya activas en la sesión (`source-driven-development`, `doubt-driven-development`, `incremental-implementation`, `test-driven-development`, `ponytail`, `progreso`) · `documentation-skill` cargada por la norma de docs (este task file es un `.md` bajo `docs/`).

## Impacto mapeado (Regla 0)

> Gate previo a la primera edición: todo archivo modificado se lee completo y se mapea su impacto.

- **Archivos leídos (completos):** `src/storage/engine/get.rs` (1040 L) · `src/sdk/search/lexical.rs` (890 L) · `src/node/bitset.rs` (563 L) · `src/storage/engine/probe.rs` (210 L) · `src/storage/engine/tests/find937_bitset_coverage.rs` · `benchmarks/find929_fusion_breakdown.rs` · `evals/find906_equivalence_probe.py` · `src/storage/engine/tests/mod.rs`
- **Archivos referenciados hacia dentro (imports/dependencias):** `get.rs` → `storage/ops.rs` (`NodeMetadata`, `deserialize_node_payload`), `backend`, `lsm::unpack_offset`, `node::{FilterBitset, UnifiedNode, VectorRepresentations}`, `storage/engine/probe`, `storage/engine::{BufferProbe, FLAG_TOMBSTONE}`; `lexical.rs` → `serialization::{record_from_node, relational_passes_memory_gate}`, `storage/engine::probe` como `hydration_probe`, `text_index`, `phrase`.
- **Archivos que referencian a los editados (referencias entrantes):** `get_many_where` → `get_many` (mismo archivo) y `lexical_search` (`lexical.rs:344`, único llamador externo); `bitset_from_filters` → `vector.rs:434` (`InFilter`) y `lexical.rs:448`; `bitset_admits` → nuevo, sólo `get.rs` + el test de cobertura.
- **Veredicto impacto:** **medio**. La firma de `get_many_where` es `pub(crate)` y cambia (parámetro nuevo): sus dos llamadores están en el mismo cambio. El orden de resultados no cambia (`FIND-936`). El riesgo real está en el gate: si rechaza un nodo que el gate relacional habría dejado pasar, se pierde un hit → se cubre con la regla superconjunto (`bitset == 0` nunca rechaza), un test de propiedad y el digest de recall.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `StorageEngine::get_many` (pasa `0`) · `Embedded::lexical_search` (pasa la máscara de filtros) |
| Callees | backend KV (batch), HNSW `storage_offset_of`/`stored_vector`, vstore `read_header`/`node_bytes`, `deserialize_node_payload`, decoders de vector |
| Implicaciones | El orden de batches puede mover el digest de recall (`09029e78e3467e6d` como guard) · almacenes publicados con `bitset == 0` deben seguir devolviendo hits · el contrato de orden de `get_many` (`FIND-936`) no cambia · memoria del cache (`fill_materialized`) intacta |

## Contrato

`cargo nextest run -p vantadb --profile audit -E 'test(find937)'` pasa, `cargo nextest run -p vantadb --lib -E 'test(sdk::search)'` pasa, `cargo clippy -p vantadb --lib --tests -- -D warnings` y `cargo fmt --check` limpios, y el digest de recall `sha256` de `(key, score)` de `evals/find906_equivalence_probe.py --keys 500` sigue siendo **`09029e78e3467e6d`** (no empeora). El gate relacional corre **después** del rechazo por máscara: `get_many_where(ids, mask, gate)` rechaza sólo si `mask != 0 && bitset != 0 && (bitset & mask) != mask`, y la máscara se calcula **una vez** por pata.

## Invariantes de dominio

- **Invariantes a preservar:**
  - Un nodo con `bitset == 0` (almacén publicado por un build previo a la proyección, o escrito por un camino que no pasa por el constructor de memoria) **nunca** se rechaza por máscara.
  - `mask == 0` (sin filtro) **nunca** rechaza.
  - El resultado conserva el orden de `ids` (`FIND-936`).
  - El digest de recall no empeora.
- **Comandos de verificación:** `cargo nextest run -p vantadb --lib -E 'test(find937)'` · `cargo nextest run -p vantadb --lib -E 'test(sdk::search)'` · `python evals/find906_equivalence_probe.py --out after.json --keys 500` → `sha256=09029e78e3467e6d`.
- **Deuda pendiente:** ninguna.

## Historial de medición (2026-12-01) — la corrida que decidió «no paga hoy»

> Se conserva: es la evidencia de la premisa y de la condición de corrección. Su conclusión (✅ COMPLETED «no paga hoy») valía con `src/sdk/search/**` fuera de la zona; el plan del 2026-12-16 re-abre la fila con `lexical.rs` dentro.

### 1. La cobertura, que era el primer entregable

La fila pedía el número antes de tocar nada. Tres hechos, cada uno con su fuente:

| | valor | cómo se sabe |
|---|---|---|
| nodos escritos por **este** build con la proyección | **120 de 120 = 100 %** | `find937_written_nodes_carry_the_projection` (medido) |
| fidelidad bit ↔ campo | **cada `(key, value)` del metadato tiene su bit** | el mismo test, por campo |
| nodos escritos por **v0.9.0** con la proyección | **0 %** | `git grep set_bit v0.9.0 -- src/sdk/serialization` → vacío |

El tercer renglón es el que decide la fila. En `v0.9.0` (2026-10-20) el
enmascarado **ya existía en la consulta** (`src/sdk/search/lexical.rs` tenía sus
`metadata_hash_bit`) y **no existía en la escritura**: `serialization/mod.rs` no
tenía un solo `set_bit`. La proyección entró en `928df0970` (2026-10-31,
`v0.9.0-201`), **201 commits después del tag**. `metadata_hash_bit` y
`value_canonical_repr` están byte a byte iguales entre ese commit y `HEAD`.

Consecuencia, y es la que manda sobre cualquier optimización: **todo almacén
publicado tiene `bitset == 0` en cada nodo**, y todo almacén reabierto y
ampliado desde entonces es **mixto**. Un `matches_mask` estricto contra un nodo
así devuelve `false` aunque el nodo sí cumpla el filtro — el hit perdido que la
fila avisaba. El segundo test lo deja comprobado, no argumentado:
`find937_a_node_without_the_projection_is_indistinguishable_from_a_legacy_one`
inserta un nodo crudo (sin constructor), y el nodo **está en el namespace y no
matchea su propia máscara**.

**Regla que se deriva, y que la fila exige:** `bitset == 0` **no se puede
rechazar**. La puerta tiene que ser superconjunto, y el cero es su escapatoria.

### 2. La premisa, re-medida: el payload ya no está donde la fila decía

Aquí aparece una trampa de banco que costó una corrida entera descubrir. El arnés
`--distinct` **construye y consulta en el mismo proceso**, y la escritura (más el
`count` de vuelta del `fill`) deja el corpus entero en la caché volátil, con el
relleno de `FIND-936` metiendo lo que hidrata. Corre así:

```
ids=11025  cache_hits=2205  backend_ids=0  hydrated=0  payload_us=0   ← 80 patas
```

**Cero decode de payload en 11 025 candidatos.** No porque el gate lo evite: porque
el camino del backend **no se pisa nunca**. Se añadió `--no-fill` al arnés
(benchmarks/, zona de esta fila): consultar en un **proceso distinto** un almacén
que construyó otro. Nótese que la primera versión de ese modo volvía a falsear la
medida — llamaba a `db.count()`, y `count` hidrata todo lo que recorre, calentando
la caché otra vez. Es la lección de `FIND-915`/`FIELD_NAMESPACE` aplicada a mi
propio instrumento: **el fixture no llegaba al código que decía medir.**

### 3. El reparto en frío, que sí es el de la fila

Proceso nuevo, almacén de 330 claves, 80 patas léxicas distintas, sonda encendida:

| pieza | µs/pata | % de la pata (469 µs) |
|---|---|---|
| **decode del payload** | **84,3** | **18,0 %** |
| `get_many` entero (`fetch`) | 266,0 | 56,7 % |
| — caché (búsqueda) | 77,2 | 16,5 % |
| — backend (lectura) | 39,4 | 8,4 % |
| — vector + ensamblado + bookkeeping | 7,3 | 1,6 % |
| hidratación total (`hydrate`) | 367,4 | 78,3 % |
| `record_from_node` | 76,3 | 16,3 % |

Y el número que decide: de **4 725** lecturas de payload, el gate relacional
materializa 315 y **tira 4 410 — el 93,3 % del decode es trabajo perdido**. La
fila decía 90 µs; medido aquí, 84.

### 4. Decisión de esa corrida: no paga hoy, y el motivo era de zona

Si se rechazara antes del decode, el ahorro sería:

- 4 410 de 4 725 payloads evitados (el bitset caza ~63/64 de lo que el gate
  relacional tira: un solo bit de colisión por `session_id`),
- **~78 µs por pata**: **−21 % de la hidratación** (367 µs) y **−16,6 % de la pata**
  (469 µs), a costa de una comparación `u128` por candidato.

Pero la puerta **no se podía cablear desde esa fila**: la máscara tiene que
llegar a `get_many_where` desde `src/sdk/search/lexical.rs`, y `src/sdk/search/**`
estaba excluido por el enunciado. Implementar la mitad (el parámetro en `get.rs`)
sin la otra mitad (el llamador) habría dejado un `#[allow(dead_code)]` y un flag
sin usar. **Se paró y se entregó la especificación**:

1. `get_many_where(ids, mask: u128, gate)`; `get_many` pasa `0` (sin máscara).
2. En el bucle del backend, leer `hnsw.node_view` + `vstore.read_header` **antes**
   del payload.
3. Rechazar sólo si `mask != 0 && header.bitset != 0 && (header.bitset & mask) != mask`.
   El cero **nunca** rechaza.
4. La máscara sale de `bitset_from_filters(namespace, filters).to_u128()`, una vez
   por pata — la misma autoridad que ya usa la pata vectorial en `InFilter`.

Contra un almacén **publicado** esa puerta no rechaza nada (todos los bits están a
cero), así que el ahorro sólo existe para datos escritos desde `928df0970`. **No
es un cambio neutro: es un cambio que hoy vale cero y mañana vale 78 µs**, y sólo
si se respeta el cero.

### 5. Recall de esa corrida

**No se tocó una línea que compile en la librería**: el cambio eran dos tests
(`#[cfg(test)]`) y un modo del arnés. Comprobación mecánica disponible: las cuatro
corridas del arnés de esa jornada devolvieron **2 205 hits** cada una.

### 6. Lo que dejó la fila

- `--no-fill` y `--keep` en `benchmarks/find929_fusion_breakdown.rs`: medir la
  lectura **fría** sin que el propio arnés caliente la caché.
- `src/storage/engine/tests/find937_bitset_coverage.rs`: la cobertura como número
  reproducible y la trampa del nodo sin proyección fijada por test.

## Medición de esta corrida (2026-12-16) — el fix implementado

Mismo arnés y mismo comando que el historial: construir con `--distinct --turns 330 --store <path> --keep` y consultar en frío con `--no-fill --keep`, `VANTA_TEXT_PROFILE=1`. Almacén de **346 claves** (330 turnos + 16 preferencias), 80 patas léxicas distintas, **2 310 hits**, leg p50 **0,832 ms**. Agregado de las 80 líneas `HYDRPROF`:

| pieza (µs/pata, 80 patas) | antes (2026-12-01) | después (2026-12-16) |
|---|---|---|
| **decode del payload** | 84,3 | **12,9** |
| vector (+ ensamblado) | 7,3 | 30,2 (+ 5,0) |
| `get_many` entero (`fetch`) | 266,0 | 276,9 |
| **payloads decodificados (total)** | 4 725 | **330** |
| rechazados por gate (total) | 4 410 | 4 620 |
| nodos materializados (total) | 315 | 330 |

- **El mecanismo, que es el número duro:** 4 725 → **330** payloads decodificados (59,1 → 4,1 por pata): el 93 % del decode que era trabajo perdido ya no se paga, y los 330 son exactamente las claves vivas que el relleno de lectura materializa una vez.
- **El precio, medido y no estimado:** leer el header por candidato (4 950 lecturas de backend) cuesta ~23 µs/pata dentro de la pieza `vector` (7,3 → 30,2). Neto sobre las dos piezas: **−48,5 µs/pata** respecto de las cifras registradas.
- **Una trampa que el reorder destapó:** la primera versión leía el header con `hnsw.node_view(id)`, que **clona el vector del índice**: +52 µs/pata (vector 59,1) por candidatos que la máscara tira acto seguido. Se resolvió con `lookup_index_offset` (offset sin clon) y `stored_vector` sólo para los supervivientes. Misma corrida, mismo almacén: `fetch` 374,7 → **276,9 µs/pata**.
- **Caveat de comparación:** el total por pata de hoy no es el de la corrida registrada (máquina y tamaño de corpus distintos), así que el neto se expresa como diferencia de **piezas del mismo probe**, no como porcentaje del total.

## Steps

### Step 1: RED — tests del gate de máscara
- **Archivos:** `src/storage/engine/tests/find937_bitset_coverage.rs`
- **Acción:** tres tests: (a) tabla de verdad de `bitset_admits` (zero a ambos lados nunca rechaza; sólo rechaza con proyección presente y bit faltante); (b) en el read path real, la máscara decide con un gate que acepta todo, conserva el nodo sin proyección y preserva el orden de `ids`; (c) propiedad superconjunto: todo nodo que el gate relacional deja pasar es admitido por la máscara.
- **Verify:** `cargo nextest run -p vantadb --profile audit -E 'test(find937)'` (RED: no compila, `bitset_admits`/firma nueva no existen)
- **Estado:** ✅ COMPLETED

### Step 2: GREEN — header antes del payload + gate de máscara
- **Archivos:** `src/storage/engine/get.rs`
- **Acción:** `get_many_where(ids, mask: u128, gate)`; `get_many` pasa `0`. En el bucle del backend: `hnsw.node_view` + `vstore.read_header` (guard acotado, sin el lock sobre el decode) **antes** del payload; tombstone y `bitset_admits(header.bitset, mask)` antes de decodificar; el gate relacional queda donde estaba (superconjunto).
- **Verify:** `cargo nextest run -p vantadb --profile audit -E 'test(find937)'` → 5/5
- **Estado:** ✅ COMPLETED

### Step 3: cableado de la máscara en la pata léxica
- **Archivos:** `src/sdk/search/lexical.rs`
- **Acción:** `query_mask = self.bitset_from_filters(namespace, filters)?.to_u128()` una vez por pata, pasada a `get_many_where`.
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(sdk::search)'` → 162/162
- **Estado:** ✅ COMPLETED

### Step 4: medición antes/después con el arnés y digest de recall
- **Archivos:** `benchmarks/find929_fusion_breakdown.rs` (sin cambios: modos `--no-fill`/`--keep` ya existían) · `evals/find906_equivalence_probe.py` (sin cambios)
- **Acción:** construir el almacén y consultarlo en frío con la sonda encendida; agregar payload µs, rechazados y materializados por pata (tabla de «Medición de esta corrida»). Recompilar la extensión Python (`maturin develop`) y re-correr el probe de equivalencia para el digest.
- **Verify:** `python evals/find906_equivalence_probe.py --keys 500` → `sha256=09029e78e3467e6d` (idéntico al de antes del cambio)
- **Estado:** ✅ COMPLETED

### Step 5: cierre
- **Archivos:** este task file · `docs/dev/avance/activo/core-engine.md`
- **Acción:** verify full acotado, review P2-01 por agente distinto, commit local aislado.
- **Verify:** `cargo clippy -p vantadb --lib --tests -- -D warnings` + `cargo fmt --check`
- **Estado:** ⏳ IN PROGRESS — verify y commit ✅; **review independiente pendiente** (subagentes caídos: `Free usage limit reached` y `Account authentication is unavailable`; ver §Review). Clippy canónico rojea por un doc-comment de otro carril → verificado con `-A clippy::doc_lazy_continuation`; `cargo fmt --check` limpio.

## Recall

`evals/find906_equivalence_probe.py --keys 500` (240 casos, `single_ns` + `two_ns`), extensión Python recompilada con el cambio:

| | digest `sha256` de `(key, score)` |
|---|---|
| antes (build previo al cambio) | `09029e78e3467e6d` |
| después (este cambio) | **`09029e78e3467e6d`** |

Idéntico: el gate no pierde un hit en el corpus del probe. El probe cubre `hybrid_all`, `vector_all`, `vector_nofilter` y `hybrid_narrow` (éste con `tag` + `turn`, la máscara más ancha).

### Step 6: review P2-01 → cambios aplicados
- **Archivos:** `src/sdk/serialization/mod.rs` · `src/executor.rs` · `src/sdk/search/tests.rs` · `src/storage/engine/tests/find937_bitset_coverage.rs`
- **Acción:** el revisor probó un hit perdido: `execute_update` (IQL `UPDATE`) mutaba `relational` y re-insertaba con el `bitset` viejo, así que la máscara rechazaba en frío un nodo que el gate relacional aceptaba. Se añade `project_relational_field` (serialización) y se llama en el merge del UPDATE; test de regresión `f937_an_iql_update_reprojects_the_bitset` (RED 0 hits → GREEN) y `find937_mask_still_decides_after_a_reopen`.
- **Verify:** `cargo nextest run -p vantadb --lib -E 'test(f937_an_iql_update_reprojects_the_bitset) or test(find937)'` → 7/7
- **Estado:** ✅ COMPLETED

## Dependencias
- `FIND-917` (wave 1, cerrada): tocó `lexical.rs` antes que este carril.
- `FIND-936`, `FIND-932`, `FIND-935`: la hidratación y el gate que este cambio mueve.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** `vanta-review` (tier adversarial: `src/storage/**` + `src/sdk/**`), sesión `ses_d7f70e609ffeteMvRHksUlkkT8`. Primer lanzamiento: `Free usage limit reached`; retry con el modelo de la sesión (fallback declarado, AGENTS.md §Fallback de modelo) → corrió y entregó dictamen.
- **Premisa (H-07):** **CONFIRMADA** por el revisor, re-ejecutada por él (no mi auto-reporte): almacén existente, 80 líneas `HYDRPROF` → `backend_ids` 4 950, `gated` 4 620, `hydrated` 330, **iguales** a los del task file. Sus tiempos salieron 20-28 % mayores (otros carriles compilando en la misma máquina): el mecanismo se sostiene, los µs no son comparables entre corridas.
- **Enfoque:** el reorder header-antes-del-payload es correcto, pero encontró un **contraejemplo válido**: la máscara es superconjunto del gate relacional **sólo si la proyección está al día**, y `execute_update` (IQL `UPDATE NODE#id SET session_id=...`) mutaba `relational` sobre el nodo leído y lo re-insertaba con el `bitset` viejo (`src/storage/ops.rs:92`). Repro del revisor: mismo query → **0 hits en frío** (máscara) vs **1 en caliente** (cache, sólo gate). **Aceptado y arreglado** (Gate C, pregunta al owner: «arreglar ahora execute_update»): helper `project_relational_field` en `src/sdk/serialization/` (mi zona) + llamada en el merge de `execute_update` (`src/executor.rs`). Tests nuevos: `f937_an_iql_update_reprojects_the_bitset` (RED 0 hits → GREEN 1) y `find937_mask_still_decides_after_a_reopen`.
- **Ronda 2 (re-review del fix):** el revisor reprodujo el caso original ya arreglado (`COLD s2 filter: 1 hits`, antes 0) y encontró un defecto **nuevo** del fix: `project_relational_field` convertía una proyección **vacía** en **parcial** (seteaba sólo el bit del campo mutado, sin el de namespace), y la máscara siempre lleva el de namespace → el nodo `bitset == 0` pasaba a ser rechazado por toda query filtrada, rompiendo la Invariante #1. **Arreglado:** guard `if node.bitset.is_empty() { return; }` (un nodo sin proyección sigue sin ella) + test de regresión `f937_a_legacy_node_stays_unknowable_after_an_update` (RED sin el guard: 0 hits · GREEN: 1).
- **Observaciones del revisor reconciliadas:** (a) doble guard header/payload frente a mantenimiento concurrente → ventana **pre-existente** (el offset de `hnsw` ya se leía fuera del guard antes); el revisor aceptó la justificación. (b) nit de los 64 bits → documentado en `bitset_admits`.
- **Cómo se probó:** `find937` 6/6 · `f937_*` 2/2 · `sdk::search`+`executor` 236/236 · digest de recall `09029e78e3467e6d` re-medido con la extensión recompilada tras el primer fix. Suite completa de la lib: **2965/2966** con `index::core::tests::deserialize_truncated_never_panics` en rojo **pre-existente** (otra zona, ver Notas).
- **Checklist anti-hábitos tóxicos:**
  - [x] No inventar salidas de comandos: cada número de este task file tiene su comando.
  - [x] No saltarse la clarificación: la zona se extendió sólo con la autorización explícita del owner (Gate C).
  - [x] No declarar done sin verificar: el contraejemplo del review se arregló con test RED→GREEN; el re-review queda pendiente y la tarea no se declara COMPLETED.
  - [x] No ignorar fallos: el rojo ajeno de la suite y el de clippy se reportan.
  - [x] No copiar sin citar: el historial de 2026-12-01 se conserva con su origen.
  - [x] No reintentar en bucle: 2 lanzamientos del reviewer, luego fallback declarado.
  - [x] No gastar presupuesto infinito: cierre con lo pendiente declarado.
  - [x] Cobertura SDP: `deprecation-and-migration` (pinned) cargada + base de la sesión.
- **Veredicto:** ronda 1 **❌ cambios requeridos** → aplicados; ronda 2 **❌ cambios requeridos** (proyección parcial) → aplicados; ronda 3 **✅ approve** sobre `5f93106b7` con un residuo Optional documentado (`__ns__`, ver Notas).

## Notas

- **Fuera de mi zona, visto y no tocado:**
  - `src/index/core.rs:269` (`deserialize_truncated_never_panics`): rojo **pre-existente en HEAD** (el test asume 1 byte de cola opcional y hay 9: falla en 5164/5173). Zona de índices (`FIND-671`). Fila `FIND-*` a registrar por el orquestador (el Backlog es del server).
  - `src/sdk/api/memory.rs:1957-1960`: doc-comment de otro carril (`FIND-308`) que rompe `cargo clippy -- -D warnings` con `clippy::doc_lazy_continuation`. No lo toqué; clippy de mi cambio se verificó con `-A clippy::doc_lazy_continuation`.
  - `examples/find937_repro.rs`: lo dejó el subagente de review al caer; su repro se extrajo a §Review y el fichero se borró (rompía `cargo fmt --check`).
- **Proyección stale (RESUELTO en la review):** el contrato de la proyección es de **escritura**; una mutación de `relational` fuera de `memory_record_to_node_owned` dejaba bits viejos. `execute_update` (`src/executor.rs`) re-proyecta ahora cada campo mergeado con `project_relational_field` (`src/sdk/serialization/`), con test de regresión. Queda como nota general: cualquier ruta NUEVA que mute `relational` y persista el nodo debe hacer lo mismo (o poner el bitset a cero) — el invariante no está impuesto por el tipo.
- **Fuera de alcance por zona (los hace el server/orquestador):** retirar la fila del Backlog, actualizar el plan file, y el `campaign_update_task_state` (el contador WIP del server está inflado por task files archivados y no permite claim).
- **Residuo declarado (review final, Optional no bloqueante):** un `UPDATE ... SET __vanta_namespace = ...` por IQL setearía el bit con la repr canónica en vez del string crudo que usan escritor y consulta; sólo pierde un hit si además se reconstruye el índice de texto. Documentado en `project_relational_field`; no se arregla acá.
