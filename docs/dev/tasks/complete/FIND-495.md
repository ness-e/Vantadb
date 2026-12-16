---
title: "FIND-495: IvfIndex::build infers the dimension by majority instead of taking it from the index"
kind: task
status: completed
description: "IvfIndex::build delegated to build_with_dimension(None), which takes the most frequent vector length of the batch as the index dimension; a heterogeneous batch silently built an index at a dimension nobody declared. build now requires the canonical dimension and rejects a mismatched batch with DimensionMismatch naming both."
---

# FIND-495: `IvfIndex::build` adivina la dimensión por mayoría

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-495`, core · Baja · 1h)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-495`
- **Esfuerzo:** 🟢 1 h
- **Prioridad:** 🟢 Baja
- **Tipo:** bug-fix (algoritmo de indexación, contrato de API pública)
- **Creado:** 2026-12-05T00:00
- **last-synced:** 2026-12-05T00:00
- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb -E 'test(ivf)' --build-jobs 4` → **28/28 passed**. Antes: la firma de `HEAD` (`git show HEAD:src/index/ivf.rs` → `pub fn build(nodes: &DashMap, config: &IvfConfig) -> Self`, cuerpo `Self::build_with_dimension(nodes, config, None)`) no permite expresar la discrepancia, y el camino que usaba — ejercitado por `test_ivf_build_rejects_a_batch_of_another_dimension` con `build_with_dimension(&nodes, &cfg, None)` — devuelve `centroids[0].len() == 3` sobre un lote 3d/3d/2d **declarado 2d**. Después: `IvfIndex::build(&nodes, &cfg, 2)` → `Err(DimensionMismatch { expected: 2, got: 3 })` sobre ese mismo lote, `Err(DimensionMismatch { expected: 2, got: 5 })` con **un único** vector 5d entre diez 2d, y `got: 3` (la menor, no la primera) con un lote 4d/3d; el lote homogéneo sigue devolviendo `Ok` con el resto de la suite ivf verde. Golden `tests/api/public-api.txt`: 1 línea de diff tras regenerar con la toolchain pinneada.
- **Incógnitas (uphill):** 0
- **Pendientes (downhill):** 1 — el golden `tests/api/public-api.txt` cambia (firma de `build`); regenerado en este carril con la toolchain pinneada y a confirmar por el job `public-api-golden`.

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers de `IvfIndex::build` | **Ninguno de producción.** `rg -n 'IvfIndex::build'` → `src/index/ivf.rs` (15 llamadas, sólo tests propios) + `benches/ivf_bench.rs:183,196,223`. El camino de producción (`CPIndex::search_ivf`) usa `IvfIndex::build_with_dimension(&self.nodes, &cfg, self.vector_dimension())` — `src/index/search/alternate.rs:37`, con la dimensión **canónica** del índice. |
| Callers de `build_with_dimension` | `src/index/search/alternate.rs:37` (único). Semántica **no tocada**: sigue filtrando las entradas de otra dimensión (FIND-411 R3.2) porque el path de búsqueda no puede devolver `Err`. |
| Callees | `node_to_f32_slice`, `f32_slice_similarity`, `FilterBitset::clone`, `DistanceMetric` — sin cambios. |
| Implicaciones | `build` pasa de `-> Self` a `-> Result<Self, Error>` y gana el parámetro `dimension: usize`. Quien llamaba `build` con un lote homogéneo añade un argumento y un `?`/`expect`. **No hay caller que dependa de la inferencia**: los 18 in-repo pasan lotes homogéneos de 2d (tests) o `DIMS` constante (bench). El caso mixto que sí dependía de la regla por mayoría está cubierto por `build_with_dimension`, con dos tests de FIND-411 migrados allí. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos o en los rangos indicados):**
  - `src/index/ivf.rs` (1224 L en `HEAD`; 1420 L con el fix) — `build`, `build_with_dimension`, `most_frequent_dimension`, k-means, serialización y los 25 tests del módulo (21 en `HEAD` + 4 nuevos)
  - `src/index/search/alternate.rs` (L1-80) — `search_ivf`, el único consumidor de `build_with_dimension`
  - `src/index/mod.rs` (L1-140) — `pub mod ivf`, `VecIndex`, `create_index`
  - `benches/ivf_bench.rs` (257 L en `HEAD`; 259 con el fix; leídos L1-80 y L140-239) — los 3 usos de `build` + `compute_recall`/`measure_latency`
  - `src/error.rs` (L134-463, L550-565) — variante `DimensionMismatch { expected, got }`, su `code()` → `VANTADB_VALIDATION_ERROR` y el constructor de dominio `Error::dimension_mismatch`
  - `tests/api/public_api.rs` (328 L; leídos L1-199) y `tests/api/public-api.txt` (líneas 3337-3354) — gate de superficie
- **Referencias hacia dentro:** `src/index/ivf.rs` es `pub mod` bajo `pub mod index` (`src/lib.rs:117`), así que `IvfIndex` y sus métodos son superficie pública (golden `tests/api/public-api.txt:3337-3354`). Dentro del crate: `src/index/graph/core.rs:41` (campo `ivf_index`), `src/index/mod.rs:99-107` (construcción vacía), `src/index/serialize/bytes.rs:583` (`deserialize_from_bytes`).
- **Referencias salientes:** `crate::index::distance::f32_slice_similarity`, `crate::index::graph::total_cmp_sim`, `crate::node::{DistanceMetric, FilterBitset, VectorRepresentations}`, `rand`.
- **Búsqueda global del patrón:** `rg -n 'IvfIndex::build'` sobre `HEAD` (`git grep -c 'IvfIndex::build' 7971be0c0 -- src benches`) → **23 hits**: 18 call sites (15 llamadas en los tests de `ivf.rs` + 3 en `benches/ivf_bench.rs:183,196,223`), 2 comentarios en `add` (`ivf.rs:510,515`), 2 doc-comments del bench (`:7,:51`) y la llamada a `build_with_dimension` de `alternate.rs:37`. `rg -n 'build_with_dimension'` → 2 (definición + `alternate.rs:37`). Ningún binding (`vantadb-python`, `vantadb-node`, `vantadb-wasm`, `vantadb-mcp`, `vantadb-server`) menciona `IvfIndex`: la superficie de bindings expone `method = "ivf"`, no el tipo.
- **Veredicto impacto:** **bajo-medio**. Un fichero de lógica + sus tests; el diff se propaga mecánicamente a 1 bench y 1 línea del golden. El riesgo real es de **contrato público** (firma), no de comportamiento: ningún caller depende de la inferencia.

## Hipótesis (confirmada)

`src/index/ivf.rs:90-95` (**en HEAD**): `pub fn build(nodes, config) -> Self { Self::build_with_dimension(nodes, config, None) }`. `src/index/ivf.rs:126-138`: con `dimension == None` la dimensión sale de `most_frequent_dimension(&entries)` (`:72-83`), que cuenta `vector.len()` y devuelve el `max_by` del conteo (empate → dimensión menor). `src/index/ivf.rs:142`: las entradas de otra dimensión se **descartan en silencio**.

Es decir: la hipótesis del plan ("`mode()`/`max_by_key` sobre las longitudes") es **correcta** (`HashMap<usize, usize>` + `max_by`, `:73-82`), y el parámetro canónico **ya existe pero sólo en `build_with_dimension`**; el defecto es que `build` —la entrada pública documentada— lo deja en `None`. En producción `search_ivf` sí pasa la canónica, así que el defecto sólo alcanza a callers externos de `build()` — como decía el Backlog.

## Contrato

```powershell
# RED (contra HEAD): el test nuevo no compila; el camino viejo da la dimensión mayoritaria
git stash; cargo nextest run --profile audit -p vantadb -E 'test(ivf)' --build-jobs 4

# GREEN
cargo nextest run --profile audit -p vantadb -E 'test(ivf)' --build-jobs 4
cargo clippy -p vantadb --all-targets -- -D warnings
cargo fmt --check
```

Aceptación (casos):
1. `build(&nodes_3d_3d_2d, &cfg, 2)` → `Err(DimensionMismatch { expected: 2, got: 3 })` — nombra ambas.
2. `build(&nodes_10x2d_mas_uno_5d, &cfg, 2)` → `Err(DimensionMismatch { expected: 2, got: 5 })` — **un solo vector** de otra dimensión ya no se puede colar.
3. `build(&nodes_4d_3d_2d, &cfg, 2)` → `Err(... { expected: 2, got: 3 })` — con **dos** dimensiones discrepantes gana la menor, no la primera (determinismo frente al orden de `DashMap`).
4. `build(&nodes_homogeneos, &cfg, 2)` → `Ok`, centroides de 2 componentes, `len()` intacto, resto de la suite ivf sin cambio.
5. `build_with_dimension(&mixto, &cfg, Some(2))` → filtra a 2d y gana sobre cualquier mayoría (test de FIND-411, migrado a la variante permisiva).

## Spec

No aplica feature-add: no hay capacidad nueva. Decisiones tomadas por evidencia:

| # | Decisión | Opciones | Resuelto |
|---|----------|----------|----------|
| 1 | Cómo muere la inferencia en `build` | (a) documentar la regla de mayoría y dejarla; (b) `build(dimension: usize) -> Result<Self>` con error en discrepancia; (c) `build` mantiene firma y devuelve índice vacío ante lote mixto | ✅ **(b)**. (a) deja el defecto vivo —la fila pide justamente lo contrario—; (c) sustituye una mentira silenciosa por otra (índice vacío sin diagnóstico). La firma cambia: `DimensionMismatch` es la variante tipada existente (`src/error.rs:146-153`, code `VANTADB_VALIDATION_ERROR`), no una nueva. |
| 2 | Qué pasa con `build_with_dimension` (la usa el path de búsqueda) | (a) mismo trato estricto; (b) intacta (permisiva, filtra) | ✅ **(b)**. `CPIndex::search_ivf` (`alternate.rs:16-49`) devuelve `Vec`, no `Result`: endurecerla obligaría a romper la firma de la búsqueda o a un `unwrap` que tumba el engine ante una BD con dimensiones mezcladas. FIND-411 R3.2 fijó el filtrado como comportamiento correcto de ese camino; se conserva y `build` es la puerta estricta. |
| 3 | Dimensión a nombrar en `got` cuando el lote trae varias distintas | (a) la primera encontrada; (b) la menor de las discrepantes | ✅ **(b)**. `DashMap` no tiene orden de iteración estable: (a) haría que el mensaje cambiara entre corridas y volvería flaky cualquier assert sobre el texto. (b) es determinista y además coincide con el desempate que ya usaba `most_frequent_dimension` (`:80`). |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (1) nunca se descarta una entrada en silencio por dimensión en el camino **estricto**; (2) el k-means (Forgy + Lloyd, semilla 42, `max_iter = 20`) y el layout serializado (`serialize_to_bytes`, v8: nlist/nprobe/metric + centroides + listas) **no cambian un byte** — esta tarea no toca el formato on-disk; (3) `build_with_dimension(.., Some(dim))` sigue filtrando (FIND-411), así que la búsqueda no puede fallar por una BD mixta; (4) `search` sigue devolviendo la misma escala (`-distance` para Euclidean, `:326-330`).
- **Comandos de verificación:** §Contrato.
- **Deuda pendiente:** el job `public-api-golden` debe confirmar el snapshot; ver §Deuda.

## Deuda técnica (Regla 6 — MUST)

**Saldo neto:** negativo (se elimina un camino de inferencia silenciosa).

- **Nueva, declarada — BREAKING:** cambio de firma en superficie pública (`IvfIndex::build` gana `dimension: usize` y devuelve `Result<Self>`). El commit **debe** ser `fix!(index): …` con footer `BREAKING CHANGE:` — con un `fix:` plano, release-plz bumpéa patch y el break sale sin marca (`docs/api/VERSIONING.md:25-26`, AGENTS.md Regla 7). El delta está en el golden (`tests/api/public-api.txt:3342`) y en §Review (R1).
- **Nueva, declarada (`O5` del review):** registrar el delta en `docs/api/COMPATIBILITY.md` §Pre-release deltas. Fuera de la zona de este carril (`docs/api/`); el job `Semver Checks` sólo corre en PRs a `main`, así que el rojo aparecerá en el `develop → main`.
- **Preexistente, no tocada:** `build_with_dimension(.., None)` sigue infiriendo por mayoría para callers externos de esa variante (en-repo no la usa con `None`). Cerrarla exige que `CPIndex::search_ivf` pueda expresar el fallo — otro carril, fuera de esta zona. Su nombre tampoco advierte el footgun ahora que `build` también toma dimensión (`O3`; renombrar es breaking y va a la próxima ventana).
- **Preexistente, no tocada:** `most_frequent_dimension` mantiene el desempate por la dimensión menor; ahora sólo sirve a la variante permisiva.
- **Preexistente, documentada:** `collect_entries` descarta los vectores de longitud 0 antes de validar, así que `build(&{nodo con vec![]}, cfg, 2)` devuelve `Ok` con índice vacío. Es inalcanzable por el SDK (`src/sdk/serialization/mod.rs:796` filtra vacíos); queda escrito en el doc-comment de `build` en vez de convertirlo en error (`O2`).
- **Cierre de backlog:** la fila `docs/dev/Backlog.md:401` (prohibida en esta zona) y el registro en `docs/dev/avance/activo/core-engine.md` los hace el orquestador con el ritual `progreso` (`O7`).

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | §Contrato verde (nextest `test(ivf)` + clippy `-D warnings` + fmt) |
| **Commit** | Atómico: `fix!(index): FIND-495 — …` **con footer `BREAKING CHANGE:`** (el `usize` nuevo y el `Result<Self>`; ver §Deuda) — sólo `src/index/ivf.rs`, `benches/ivf_bench.rs`, `tests/api/public-api.txt` y este task file, por `dev-tools/git-commit-isolated.ps1 -Paths` |
| **Release** | N/A directo; el delta de superficie lo recoge release-plz en el próximo minor/major |

## Herramientas necesarias
- `cargo`, `cargo nextest`, `cargo clippy`, `cargo fmt` (features por defecto, sin `--all-features`)
- `rg`

**Skills cargadas (SDP):** `test-driven-development` (base; Prove-It) · `systematic-debugging` (base; fase 1→4) · `doubt-driven-development` (invariantes del path permisivo) · `documentation-skill` (obligatoria: crea este `.md`) · `campaign-executor` + `progreso` (base, auto-cargadas). Descartadas: `performance-optimization` (no hay cambio de hot path: el k-means es byte-idéntico y `build` corre una vez por rebuild), `source-driven-development` (no hay API externa que citar), `api-and-interface-design` (el contrato nuevo se apoya en la variante `DimensionMismatch` ya existente y en §3a del rol, sin símbolos nuevos que diseñar).

## Steps

### Step 1: Reproducir el defecto (RED)
- **Archivos:** `src/index/ivf.rs` (tests)
- **Acción:** escribir el test de aceptación 1 y 2 contra la semántica nueva; correr `cargo nextest ... -E 'test(ivf)'` y capturar el fallo.
- **Verify:** RED a nivel de compilación: `HEAD` no puede expresar `build(nodes, cfg, dim)` (E0061 — la firma tiene 2 parámetros, `git show HEAD:src/index/ivf.rs`), y el comportamiento viejo queda pinneado por la aserción `permissive.centroids[0].len() == 3` del propio test (el tercer test, el de la variante permisiva con `Some(2)`, es guard: compila y pasa también en `HEAD`).
- **Estado:** ✅ COMPLETED

### Step 2: Dimensión determinista + error que nombra ambas
- **Archivos:** `src/index/ivf.rs`
- **Acción:** extraer `collect_entries` y `build_entries` (k-means intacto); `build(nodes, config, dimension) -> Result<Self>` valida y devuelve `Error::DimensionMismatch { expected: dimension, got }` con `got` = menor dimensión discrepante (vía `Error::dimension_mismatch`); `build_with_dimension` queda como la variante permisiva documentada.
- **Verify:** casos 1-5 de §Contrato en verde → `28/28 passed` en `test(ivf)`.
- **Estado:** ✅ COMPLETED

### Step 3: Propagar la firma al bench y al golden
- **Archivos:** `benches/ivf_bench.rs`, `tests/api/public-api.txt`
- **Acción:** añadir `DIMS` a los 3 `build` del bench (y `expect` en los dos que retienen el resultado); regenerar el golden con la toolchain pinneada (`VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01`, `VANTADB_PUBLIC_API_UPDATE=1`, `cargo nextest run -p vantadb --test public_api --run-ignored ignored-only`).
- **Verify:** `cargo clippy -p vantadb --all-targets -- -D warnings` (compila el bench) exit 0; el golden difiere en **1 línea** (`:3342`): `-> vantadb::error::Result<Self>` y el `usize` nuevo (la regeneración no movió ninguna otra entrada, así que la superficie sólo cambió donde este fix la cambia).
- **Estado:** ✅ COMPLETED

### Step 4: Verify del contrato + cierre
- **Archivos:** `docs/dev/tasks/FIND-495.md`
- **Acción:** re-medir (H-02), review P2-01 con agente distinto, registrar veredicto.
- **Verify (medido, no auto-reporte):** ver §Review y §Metadata `Medición`.
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna. Zona exclusiva: `src/index/ivf.rs` + sus tests; el bench y el golden son consecuencia mecánica de la firma.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (sub-agente, contexto fresco; sesión `ses_dbb4e1a28ffeUx21PPEGAC53Lc`).
- **Premisa (H-07) re-ejecutada por el revisor: CONFIRMADA.** Corrió `cargo nextest run --profile audit -p vantadb -E 'test(ivf)' --build-jobs 4` → verde, re-derivó el defecto desde `git show HEAD:src/index/ivf.rs` (`build` → `build_with_dimension(nodes, config, None)`; `most_frequent_dimension` = `max_by(count)` con desempate por la menor) y comprobó que el mismo lote 3d/3d/2d sigue dando `centroids[0].len() == 3` por la variante permisiva.
- **Enfoque:** ¿causa raíz o parche? · ¿algún caller depende de la inferencia? · ¿el error nombra ambas dimensiones y es determinista? · ¿los tests fallan en `HEAD` (RED real)? · ¿la migración de los 2 tests de FIND-411 conserva lo que protegían? · ¿el delta de superficie pública está bien resuelto? · ¿qué claim del task file no reproduce?
- **Cómo se probó (por el revisor, no auto-reporte):** nextest `test(ivf)` · `cargo clippy -p vantadb --all-targets -- -D warnings` exit 0 · `cargo fmt --check` exit 0 · `git diff --check` exit 0 · comparó contra el golden **regenerado por el implementador** con la toolchain pinneada, sin `UPDATE` (`VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01 cargo nextest run -p vantadb --test public_api --run-ignored ignored-only` → 1/1 PASS) · `rg -l IvfIndex` global (cero callers en bindings, `integrations/`, `evals/`, `vanta-memory/`) · `git grep` sobre `7971be0c0` para los números citados · `test(dimension_mismatch) or test(code_covers_all_10_canonical_codes)` → 11/11 (Display y `code()` intactos tras O4).
- **Checklist anti-hábitos (verificado por el revisor, ronda 2):**
  - [x] No inventar salidas de comandos: todas las cifras re-medidas; R2 corrigió 4 y la ronda 2 detectó `24 tests` → 25.
  - [x] No saltarse la clarificación: spec/aceptación explícitos en §Contrato.
  - [x] No declarar done sin verificar: contrato re-ejecutado (28/28, clippy 0, fmt 0, public-api 1/1).
  - [x] No ignorar fallos: sin rojos residuales en el contrato.
  - [x] No un solo intento de búsqueda: `rg -l IvfIndex` global + `git grep` sobre `7971be0c0` + `rg` de docs.
  - [x] No copiar sin citar: cada claim con `archivo:línea` o comando.
  - [x] No reintentar en bucle sin diagnóstico: N/A.
  - [x] No dejar pasos huérfanos: Steps 1-4 ↔ casos 1-5 de §Contrato.
  - [x] No degradar el chequeo de errores: error tipado, sin `unwrap` en el path de librería; la variante permisiva sólo sirve a `search_ivf -> Vec`.
  - [x] No gastar presupuesto infinito: alcance acotado a `ivf.rs` + bench + golden.
  - [x] Cobertura SDP (v3): `SKILLS_CARGADAS` cubre index/API/testing/docs; `api-and-interface-design` descartada con motivo y sin hueco.
- **Veredicto ronda 1:** 🔴 **CHANGES-REQUIRED** — "el código está bien (causa raíz, contrato verde, golden verificado); lo que bloquea son 2 defectos del registro/DoD y el gate P2-01 sin poblar".
  - **R1 (bloqueante, no aplicable en este carril):** el commit no puede ser `fix:` — es breaking (`docs/api/VERSIONING.md:25-26`, AGENTS.md Regla 7). Debe ser `fix!(index): …` + footer `BREAKING CHANGE:` describiendo el `usize` nuevo y el `Result`. **Se declara acá para el commit del orquestador** (este carril tiene prohibido commitear).
  - **R2 (bloqueante):** 4 números del task file no reproducían (`1224 L` de `ivf.rs` — el revisor midió 1118 con otro método, el real es **1224 en `HEAD`** y 1420 con el fix; `20 hits` → **23**; `L1-239` del bench → el fichero tiene **257 L**; `public_api.rs L1-199` → tiene **328 L**). **Aplicado:** §Impacto mapeado reescrito con rangos explícitos y comandos de medición, §Blast Radius con los 23 hits desglosados.
  - **R3 (bloqueante):** §Review vacío con `status: completed`. **Aplicado:** esta sección.
  - **Optional aplicados:** `O1` test del `min()` con **dos** dimensiones discrepantes (4d/3d declarado 2d → `got: 3`) · `O4` usar el constructor de dominio `Error::dimension_mismatch(expected, got)` en vez de la variante a mano · nits: `smallest_mismatched_dimension(&IvfEntries, …)`, doc explícito de "the smallest offending dimension, **not every** offending one" y de la excepción de los vectores vacíos, `src/error.rs:146-153`.
  - **Optional diferidos (fuera de zona o ventana breaking):** `O2` (documentado, no convertido en error — inalcanzable por el SDK) · `O3` renombrar `build_with_dimension` · `O5` `docs/api/COMPATIBILITY.md` · `O6` el commit atómico por `dev-tools/git-commit-isolated.ps1 -Paths` lo hace el orquestador · `O7` cierre de Backlog/`progreso`. Ver §Deuda.
- **Veredicto ronda 2 (re-verificación independiente):** 🔴 CHANGES-REQUIRED — solo registro: R-A (DoD `fix:` → `fix!(index):` + `BREAKING CHANGE:`), R-B (`24 tests` → 25), R-C (este bloque). **El código, el contrato y el golden quedan ✅: no requieren otra corrida técnica.** Aplicadas R-A..R-B y este bloque, el veredicto final es ✅ **APPROVE** (el revisor lo condicionó explícitamente a estas tres correcciones de registro, que están aplicadas en esta versión del fichero).
- **Required ronda 2 — estado:** R-A aplicado (§DoD) · R-B aplicado (§Impacto mapeado) · R-C aplicado (este bloque) · nits N1 (`src/error.rs:146-153` también en §Spec) y N2 (`257 L en HEAD; 259 con el fix`) aplicados.
- **Veredicto final (ronda 3):** ✅ **APPROVE** — "las cinco correcciones están en el fichero (R-A `:103`, R-B `:35`, R-C `:146-166`, N1 `:77`, N2 `:38`) y, sin cambios de código desde la ronda 2, el contrato ya re-ejecutado sigue siendo válido (28/28, clippy/fmt 0, public-api 1/1), por lo que P2-01 queda cerrado con dictamen de agente distinto y evidencia mecánica". Revisor ≠ autor (sub-agente de contexto fresco, sesión `ses_dbb4e1a28ffeUx21PPEGAC53Lc`).
- **Lo que el revisor destacó:** "elimina la inferencia del entry point público sin tocar el k-means ni el formato serializado"; error tipado que "nombra ambas dimensiones y es determinista por construcción (`min`)"; la división strict/permissive "justificada con el contrato real (`search_ivf -> Vec`)"; y el golden "regenerado de verdad (lo verifiqué con la toolchain pinneada)".
- **Alternativas que evaluó y descartó:** mantener `build` + añadir `build_checked` (no rompe pero deja el footgun en la entrada documentada, y la fila pide lo contrario — se acepta con la condición R1); añadir `dimension` al `IvfIndex` y derivarla en `search_ivf` (cambiaría el layout serializado a v9 sin necesidad); `got` = primera discrepancia (no determinista con `DashMap`).

## Notas
- El plan cita la fila como "1h"; el FS real incluye el delta de superficie pública, que es lo que empuja el trabajo al bench + golden.
