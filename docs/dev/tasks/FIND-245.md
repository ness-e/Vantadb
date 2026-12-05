---
title: "FIND-245 - purge_expired sin delete condicional: ventana TOCTOU residual"
kind: task
status: in-progress
description: "`purge_expired` borra por `node_id` los registros que leyó en el escaneo, sin comparar contra el estado actual: un writer que no toma `purge_lock` (las ops state-only) puede re-insertar el nodo entre el escaneo y el delete y el sweep lo borra. Se cierra con un delete condicional por digest del payload, con el interleaving inyectado por un seam `cfg(test)`."
---

# FIND-245 — `purge_expired` sin delete condicional

> **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (§ core (`src/`) — Wave 1)
> **Ruta:** `vanta-worker` · **Appetite:** 1d · **Dependencias:** ninguna
> **Origen:** DUR-03 (2026-10-04), review `6f3990aa` · fila `docs/dev/Backlog.md` (FIND-245)

## Metadata

- **Estado:** ✅ COMPLETED — delete condicional por digest + test determinista del interleaving; 4 rondas de review (`vanta-review`, changes-required → changes-required → changes-required → approve)
- **Medición:** no-aplica (la fila no afirma un número): la premisa es estructural y se mide con `rg -n -B2 'engine\.delete\(record\.node_id' src/sdk/api/memory.rs` → antes: delete por id sin re-lectura ni comparación; después: precedido por el compare-and-delete por digest. Evidencia de comportamiento: test determinista `purge_expired_skips_record_rewritten_between_scan_and_delete` (RED → GREEN).

## Contexto

`purge_expired` (`src/sdk/api/memory.rs:3025`) hace tres cosas en este orden:

1. Toma `purge_lock.write()` y consulta el índice escalar de `__vanta_expires_at_ms`
   (`:3049`), materializando candidatos desde el payload del backend (`:3052-3128`).
2. Borra **por id** cada candidato: `engine.delete(record.node_id, "purge_expired")`
   (`:3145`), sin volver a leer el nodo.
3. Ajusta índices derivados, text stats, sparse y estados con `count = to_delete.len()`
   (`:3131`, `:3268-3300`).

Los writers normales (`put_one` `:1206`, `put_record_exact` `:2421`,
`put_batch_inner` `:1602`, `delete_inner` `:1968`, `purge_expired_record` `:762`)
toman `purge_lock.write()`, así que el sweep los excluye. **Las ops state-only no**:
`supersede` `:2683`, `reinforce` `:2820`, `quarantine_apply` `:2914`,
`quarantine_promote` `:2954`, `quarantine_reject` `:3000` toman solo
`supersede_lock` y hacen `engine.insert(&node)` directo (`:2747`, `:2871`,
`:2932`, `:2977`). Entre el escaneo y el delete, una de ellas puede re-insertar el
mismo `node_id`; el `engine.delete` incondicional se lo lleva.

Hoy la exposición observable es chica (las ops state-only no extienden
`expires_at_ms`, así que el registro re-insertado sigue siendo un registro expirado
que el sweep debía retirar) y no hay caller que combine ambas cosas — la fila lo
declara: *"sin caller hoy"*. Es una ventana residual que se cierra en el punto
donde se decide borrar, sin lock nuevo y sin tocar el engine.

**Hipótesis (verificada, no refutada):** el borrado incondicional por id es la
causa raíz. Evidencia: `memory.rs:3144-3145` (lectura de `to_delete` del escaneo,
delete por id sin re-lectura) + `:2683/:2820/:2914/:2954/:3000` (writers sin
`purge_lock`). No se observó el modo alternativo que la hipótesis de la tarea
admitía (sweep que materializa sin re-stat): el escaneo materializa desde el
payload del backend (`:3052`), no desde un cache.

## Impacto mapeado (Regla 0)

**Leídos completos antes de editar**

| Archivo | Qué se leyó | Por qué |
|---|---|---|
| `src/sdk/api/memory.rs` | módulo y cabecera (`:1-120`), `resolve_existing_for_write`/`_locked` + `purge_expired_record(_locked)` (`:636-804`), `put_one`/`put_batch_inner` (zonas de guard `:1196-1215`, `:1540-1710`), `get`/`delete_inner` (`:1848-1990`), `supersede` (`:2657-2771`), `reinforce` (`:2773-2890`), `quarantine_*` (`:2892-3021`), `purge_expired` completo (`:3023-3305`), tests del módulo (`:3545-4500`, incluido `purge_expired_removes_sparse_index_postings` `:4137-4200`) | es la zona exclusiva; el scan/delete y la clase de writers son las dos mitades del bug |
| `src/storage/engine/delete.rs:16-73` | `delete()`: WAL + `apply_delete_inner` bajo `insert_lock`, sin parámetro de versión | no existe CAS a nivel engine ⇒ el compare debe hacerse en el SDK, con lo que el engine ya expone |
| `src/storage/engine/insert.rs:147-262` | `insert()`: `insert_lock` por operación, sin noción de generación | confirma que el gate de concurrencia del SDK es `purge_lock`, no el engine |
| `src/sdk/serialization/mod.rs:124-133, 527-529` | `memory_node_id`, `record_from_node` | el id es determinístico (namespace+key): el nodo es el mismo entre generaciones |
| `src/gc.rs:177-210` | el sweeper de background llama `Embedded::purge_expired` | **sí hay caller periódico** del purge (feature `tokio`) |

**Referencias hacia dentro (quién llama `purge_expired`)**

- `src/gc.rs:201` — sweeper de background (`spawn_blocking(move || db.purge_expired())`).
- Bindings: `vantadb-node/src/lib.rs:936`, `vantadb-wasm/src/lib.rs:1856`,
  `vantadb-python/src/lib.rs:2345` (export `purge_expired`).
- `vantadb-mcp` (handler de tools) y `vantadb-server` (handlers) lo exponen.
- Tests: `src/server/ttl_tests.rs`, `vantadb-wasm/tests/wasm_tests.rs:1015`.
- Benchmark: `benches/purge_expired.rs`.

**Referencias hacia dentro (quién llama `resolve_existing_for_write`)**

- `merge` (`memory.rs:2613`) usa la variante con guard de lectura.
- `put_one` `:1206`, `put_record_exact` `:2423`, `put_batch_inner` `:1630` usan
  `_locked` bajo el `purge_lock.write()` que ya tomaron.

**Veredicto de impacto:** 1 fichero de código (`src/sdk/api/memory.rs`, con sus
tests in-file) + las superficies documentales que prometían "purge all":
docstrings de `vantadb-node/src/lib.rs`, `vantadb-wasm/src/lib.rs`,
`vantadb-python/src/lib.rs`; los `.d.ts` publicados (`vantadb-node/index.d.ts`,
`vantadb-wasm/src/vantadb_wasm.d.ts`); el cliente TS publicado
(`vantadb-ts/src/vantadb.ts`, `vantadb-ts/src/native.ts`); la descripción de la
tool MCP (`vantadb-mcp/src/handlers/tools.rs`, `skills/vantadb-mcp/SKILL.md`); y
las tablas/contratos de `docs/api/EMBEDDED_SDK.md`, `docs/api/HTTP_API.md`,
`docs/api/openapi.yaml`, `docs/api/MCP.md`, `docs/api/TS_SDK.md`,
`docs/api/PYTHON_SDK.md`, `docs/api/NODE_SDK.md`. La firma no cambia; cambia la
descripción de qué devuelve y qué deja sin borrar. Nada en paths prohibidos
(`vanta-memory/**`, `src/wal*`, `src/utils/**`, `src/llm.rs`,
`src/embedding_health.rs`, `docs/dev/Backlog.md`, `docs/dev/plans/**`).

## Spec — decisiones

| # | Decisión | Alternativas y por qué se descartan |
|---|---|---|
| 1 | **Delete condicional en el punto del borrado**: re-leer el payload del nodo y comparar su **digest** contra el que dejó el escaneo; si difieren, saltar el registro (ni delete, ni limpieza de índices, ni ajuste de contadores) | **(a) Comparar solo `version`**: `reinforce`/`quarantine_*` documentan que *no* bumpan `version` (`:2801`, `:2899`, `:2948`) ⇒ no detectaría la clase que el ticket nombra. **(b) Lock global nuevo**: descartado por el enunciado de la tarea; además no existe hoy y `purge_lock` ya es el guard correcto para los writers normales. **(c) Lock por nodo**: exigiría estructura nueva en el SDK. |
| 2 | Comparar un **digest de 128 bits del payload** (`XxHash3_128`), no los bytes retenidos ni campos seleccionados | Retener `Vec<u8>` por candidato duplica el pico del sweep (`MAX_PERSISTED_NODE_BYTES` = 128 MiB por nodo) en un path de background (`gc.rs:201`). El digest cubre igual toda re-escritura (payload, metadata, cuarentena, confianza, `expires_at_ms`) sin enumerar campos. **Alcance del token**: el payload serializado es `NodeMetadata` (`relational` + `edges` + txn ids) — el vector denso vive en el vstore y no entra en el digest; ninguna op state-only mueve solo el vector, y los `put*` toman `purge_lock`. Una colisión haría el sweep *más* conservador de lo debido (borrar), nunca saltar de más. |
| 3 | Un registro saltado **no** se limpia ni se contabiliza | Los ajustes de índices/stats del sweep se calculan por registro borrado. Limpiar un registro que sobrevive descuadraría `doc_stats`/`df`/`sparse` (el mismo modo de falla que DUR-03 ya cerró para el doble decremento). El siguiente sweep lo retira si sigue expirado. |
| 4 | El contador de retorno pasa de `to_delete.len()` a **borrados efectivos** | `purge_expired` documenta "Returns the number of records purged"; devolver candidatos sería mentir cuando un candidato se saltó. No cambia la firma ⇒ sin Gate D. |
| 5 | Interleaving **inyectado** con un seam `cfg(test)` (`thread_local`, un solo uso) | Un test con dos hilos y `sleep` es flaky por construcción (y el enunciado exige determinismo). El seam no compila fuera de `cfg(test)` ⇒ cero superficie pública y cero coste en release. Failpoints exige activar feature en el test y sirve a `tests/`; el seam cubre el caso in-src. |
| 6 | Las cuatro ops state-only **no** pueden usarse como writer del test | Todas empiezan con `self.get()`, que oculta expirados (`memory.rs:1889` → `serialization/mod.rs:649-655`): con el registro ya expirado devuelven `NotFound`. El orden alcanzable es *op resuelve en vivo → deadline vence → purge escanea → op inserta*; el test lo modela escribiendo el nodo que produce el helper de producción `enter_quarantine` (`:266`), y el techo queda declarado en §Deuda. |
| 7 | No se toca el engine (`delete.rs`) | Fuera de la zona exclusiva y de la propiedad de Engine. El CAS se resuelve con `get_from_partition`, que el scan ya usa. |

## Invariantes

- **Semántica del sweep intacta para los writers normales**: `put`/`delete` siguen
  serializados por `purge_lock.write()`; el CAS es defensa adicional.
- **Ningún registro se borra sin que sus índices/stats se limpien**: el `continue`
  ocurre *antes* de `engine.delete` y de cualquier `*_delete_op`.
- **`purge_expired` sigue devolviendo `u64` y contando solo borrados reales**;
  los bindings (Node/WASM/Python/MCP) no cambian firma ni código — sí sus
  docstrings y los `.d.ts` publicados, que describían "purge all".
- **Sin deadlocks nuevos**: el seam corre con `purge_lock.write()` retenido y sólo
  en tests; llama `engine.insert`, que no conoce `purge_lock`.
- Prohibido tocar `vanta-memory/**`, `src/wal*`, `src/utils/**`, `src/llm.rs`,
  `src/embedding_health.rs`, `docs/dev/Backlog.md`, `docs/dev/plans/**`.

## Steps

| # | Step | Estado |
|---|---|---|
| 1 | RED: test determinista con el interleaving inyectado → el sweep borra el registro re-escrito | ✅ |
| 2 | GREEN: compare-and-delete + contador de borrados efectivos | ✅ |
| 3 | Verify: fmt + clippy `-D warnings` + nextest scoped (`test(memory)` / `test(ttl)`) | ✅ |
| 4 | Review P2-01 r1 (`vanta-review`, sesión `ses_dbbc2f938ffeyyxnmmz5EmM4Vr`) → **changes-required** (F1-F5 required, F6-F10 low) | ✅ |
| 5 | Fixes r1: digest en vez de bytes (F2), test mixto + asserts de índice (F1), helper de producción (F3), techo real (F4), docs públicas (F5), seam sin RefMut (F7), warn de skips (F8), early return único (F9) | ✅ |
| 6 | Review P2-01 r2 → **changes-required** (G1 docs de consumidor; G2-G6 low) | ✅ |
| 7 | Fixes r2: descripción MCP + `index.d.ts` + `vantadb_wasm.d.ts` + `HTTP_API.md` (G1), `None` ≠ skipped (G2), `debug!` en loop periódico (G3), wording de bindings (G4), counters agregados en el test (G5), techo del digest sin clave (G6) | ✅ |
| 8 | Re-review r3 (`vanta-review`) → changes-required (H1 docs por clase, H2 evidencia) | ✅ |
| 9 | Fixes r3: `openapi.yaml`, `MCP.md`, `TS_SDK.md`, `PYTHON_SDK.md`, `vantadb.ts`, `native.ts`, `NODE_SDK.md`, `skills/vantadb-mcp/SKILL.md` (H1) + Review/Verify del task file (H2) | ✅ |
| 10 | Review r4 → **approve** (sin hallazgos; nits N1-N3 non-blocking) | ✅ |
| 11 | Cierre: task file + RESULTADO (sin commit: lo hace el orquestador) | ✅ |

## Deuda (Regla 6)

- Se paga: la fila FIND-245 deja de ser una ventana abierta; el delete del sweep
  deja de ser ciego.
- **Residual declarado (techo, corregido tras el review R1)** — la ventana que
  queda no es "las instrucciones entre la re-lectura y el `engine.delete`": es
  desde el `get_from_partition` del compare hasta el **final del delete loop y el
  `write_backend_batch` diferido** (`memory.rs:3201-3344`). Un writer fuera del
  SDK que re-inserta **después** del delete de su nodo deja el nodo vivo con los
  postings text/sparse ya borrados y `record_count`/`doc_count` decrementados; y
  como las state-only ops no re-stat (`:2874-2877`, `:2939-2941`), ese nodo
  reinsertado queda invisible a search. Es la inversión del invariante "ningún
  índice se limpia sin que el registro siga borrado" — **preexistente**, no
  introducida acá. Cerrarla exige CAS en el engine (o lock por nodo), propiedad
  de Engine y fuera de esta zona.
- **Residual (R1/F6)**: si `get_from_partition` falla en el candidato *k*, ya se
  aplicaron *k-1* `engine.delete` y el `write_backend_batch` no se alcanza ⇒
  nodos borrados con índices intactos y `Err` sin conteo. Misma clase que el
  `engine.delete?` preexistente; la segunda llamada fallible por registro amplía
  la superficie y queda declarada.
- **Residual (R1/F10 + R2/G6)**: el digest cubre `NodeMetadata` (relational +
  edges + txn ids), no el vector denso. Un writer fuera del SDK que re-insertara
  el mismo relational con otro vector pasaría el CAS; ninguna op del SDK lo hace
  y `put*` toma `purge_lock`. El digest es `XxHash3_128` **sin clave**: un atacante
  que controla payloads podría buscar una colisión offline (~2⁻¹²⁸) y re-habilitar
  el delete pre-fix **sobre su propio registro**. Si los payloads no confiables
  entran al threat model, usar hash keyed o BLAKE3-256 (fuera de esta zona).
- **Observabilidad (R1/F8)**: `purge_expired` devuelve `0` tanto para "nada
  expirado" como para "todos contestados". Se añadió `tracing::warn!` con
  `skipped` cuando el sweep no borra nada y `tracing::debug!` cuando borra algo y
  salta el resto. No hay contador exportado en métricas (follow-up si el sweeper
  de background necesita alerta).
- **NOTICED BUT NOT TOUCHING**: las ops state-only siguen sin tomar
  `purge_lock.read()`. Añadirlo sería un segundo cierre (más diffs y bloqueo de
  writers durante el sweep); el delete condicional las cubre y el enunciado pide
  explícitamente no meter un lock nuevo. Si el owner quiere cierre total
  SDK-side, es una fila propia.
- **Residual de test (R1/F3)**: el test usa el helper de producción
  `enter_quarantine` pero no llama `quarantine_apply` (no puede: `get()` oculta el
  registro expirado). Un cambio futuro que saque el estado de cuarentena del
  payload dejaría el test verde; mitigado porque `memory_record_to_node_owned`
  proyecta los cuatro campos y el digest cubre el payload completo.

## DoD (3 niveles)

1. **Mecánico** — `cargo check -p vantadb` ✅ · `cargo clippy -p vantadb
   --all-targets -- -D warnings` ✅ · `cargo fmt --check` ✅ · nextest scoped ✅.
2. **Contrato** — el test determinista falla antes del fix (borra el registro
   re-escrito) y pasa después; el sweep sigue purgando los expirados no tocados
   (`purge_expired_removes_sparse_index_postings` verde) y devolviendo el conteo
   real.
3. **Semántico** — ningún registro re-escrito entre scan y delete se borra sin
   re-lectura; los índices/stats solo se ajustan para registros efectivamente
   borrados.

## Medición

```
rg -n -B2 'engine\.delete\(record\.node_id' src/sdk/api/memory.rs
  → antes:   3144: for record in &to_delete {
             3145:     engine.delete(record.node_id, "purge_expired")?;
             (sin re-lectura ni comparación)
  → después: el mismo `engine.delete`, precedido por el `get_from_partition` +
             comparación de digest + `continue` (memory.rs:3201-3207)
```

La fila no afirma un número: la métrica es binaria (delete condicional
presente/ausente) y la evidencia de comportamiento es el test RED→GREEN +
`MEDICION: no-aplica` (§Metadata).

## Verify

| Check | Resultado |
|---|---|
| 🔴 RED (guard desactivado temporalmente, test con el interleaving inyectado) | `cargo nextest run --profile audit -p vantadb -E 'test(purge_expired_skips_record_rewritten_between_scan_and_delete)' --build-jobs 2` → **1 run: 0 passed, 1 failed** — `assertion left == right failed: a record rewritten since the scan must not be deleted (nor reported)` · left: 1, right: 0 |
| 🟢 GREEN (guard restaurado) | **1 run: 1 passed**, 3113 skipped |
| `cargo nextest run --profile audit -p vantadb -E 'test(memory) or test(purge) or test(ttl)' --build-jobs 2` (ronda R1 del review incluida) | ✅ **185 run: 185 passed**, 2929 skipped |
| `cargo check -p vantadb` | ✅ exit 0 |
| `cargo clippy -p vantadb --all-targets -- -D warnings` | ✅ exit 0 |
| `cargo fmt -- --check` | ✅ exit 0 (repo completo) |
| `node scripts/docs/check-links.mjs` | ✅ 0 markdown rotos (1 wikilink histórico presupuestado, `docs/dev/avance/historial/…`) |
| `node scripts/docs/check-docs.mjs` | ✅ schema OK (el gating era `description` > 400 chars en este task file; corregido) |
| `cargo check -p vantadb-mcp` (r2) | ✅ exit 0 |
| `cargo clippy -p vantadb --all-targets -- -D warnings` (r2/r3, tras G2/G5) | ✅ exit 0 |
| `cargo fmt -- --check` (r3) | ✅ exit 0 |
| `cargo nextest run --profile audit -p vantadb -E 'test(memory) or test(purge) or test(ttl)' --build-jobs 2` (r3, con asserts agregados) | ✅ **185 run: 185 passed**, 2929 skipped |
| `node scripts/check_openapi_parity.mjs` (r4, descripción de openapi.yaml) | ✅ |
| `node scripts/docs/check-links.mjs` / `check-docs.mjs` (r4) | ✅ 0 markdown rotos · gating all clear |

## Review (GATE P2-01 — agente distinto)

**Revisor:** `vanta-review`, sesión independiente `ses_dbbc2f938ffeyyxnmmz5EmM4Vr`, sin participación en la implementación y sin editar ningún fichero. Revisado sobre `develop` + working tree (los cambios de otros carriles en `vanta-memory/**`, `docs/dev/Backlog.md`, `scripts/` no forman parte del diff de esta tarea).

| Ronda | Veredicto | Qué encontró |
|---|---|---|
| 1 | 🔴 **changes-required** | **F1** el test no cubría el caso mixto (1 borrado + 1 saltado) ni asertaba los índices → un `continue` mal ubicado pasaba verde · **F2** retener `Vec<u8>` por candidato duplica el pico del sweep en un path de background · **F3** el writer inyectado era crudo, no la forma de las cuatro ops · **F4** el techo declarado subestimaba la ventana (compare → fin del loop → batch diferido) · **F5** docs públicas seguían diciendo "purge all". Low: F6 partial-apply, F7 borrow del seam, F8 sin observabilidad, F9 early return duplicado, F10 alcance del digest. Premisa re-ejecutada y **confirmada**, con la salvedad de que las cuatro ops no pueden reescribir un registro **ya** expirado (`get()` los oculta) |
| 2 | 🔴 **changes-required** (código aprobado, F1-F4/F6-F10 cerrados) | **G1** tres superficies de consumidor seguían con la promesa vieja: descripción de la tool MCP, `vantadb-node/index.d.ts` (publicado) y `vantadb-wasm/src/vantadb_wasm.d.ts`; más `docs/api/HTTP_API.md` · **G2** `skipped` contaba también el nodo que desapareció (log mentiroso) · **G3** `warn!` cada tick en un sweeper periódico · **G4** el task file se contradecía sobre "los bindings no cambian" · **G5** los contadores agregados de índice no se asertaban · **G6** el digest es unkeyed (garantía probabilística) |
| 3 | 🔴 **changes-required** (código aprobado, cero hallazgos funcionales; G2-G6 cerrados) | **H1** G1 estaba incompleto: 6 superficies rastreadas seguían con la promesa vieja, incluida la descripción del endpoint en `openapi.yaml` (contrato máquina-legible) y el cliente TS publicado · **H2** el task file daba G1 por cerrado y su tabla Verify estaba stale · **H3** capture de evals histórica (no consumida) |
| 4 | ✅ **approve** | Cero hallazgos funcionales/contractuales/evidencia. Nits non-blocking: N1 `.opencode/skills/vantadb-mcp/SKILL.md` (repo separado, no trackeado por el padre) sigue con la frase vieja — sync de una línea cuando se commitee ese repo; N2 `EMBEDDED_SDK.md:635` y `skills/vantadb-mcp/references/api-reference.md:61` son ciertos pero omiten la deferencia (categoría preventiva); N3 fila de Steps desactualizada (corregida acá) |

**Hallazgos y disposición**

| # | Sev. | Hallazgo | Disposición |
|---|---|---|---|
| 1 | media | **F1** caso mixto sin cubrir; ningún assert de índice | ✅ aplicado: 2 expirados (ambos con sparse), sweeps 1/2 contestados y sweep 3 limpio; `df`, `doc_count`, sparse postings y `record_count` de los tres estados de índice |
| 2 | media | **F2** memoria O(bytes) por candidato | ✅ aplicado: `payload_digest` (XxHash3_128) en el scan; 16 B/candidato |
| 3 | media | **F3** writer sintético | ✅ aplicado (parcial, con techo): nodo construido con `enter_quarantine` (helper de producción); Spec #6 + §Deuda explican por qué una op real no puede correr sobre un registro ya expirado |
| 4 | media | **F4** techo subestimado | ✅ aplicado: §Deuda describe la ventana completa y la inversión preexistente |
| 5 | media | **F5** docs mintiendo | ✅ aplicado en dos pasos: rustdoc + 3 docstrings (r1); descripción MCP + 2 `.d.ts` publicados + `HTTP_API.md` (r2) |
| 6 | baja | **F6** partial-apply en error | ✅ declarado en §Deuda |
| 7 | baja | **F7** `RefMut` durante el hook | ✅ aplicado: `take()` a local antes de ejecutar |
| 8 | baja | **F8** sin observabilidad | ✅ aplicado: `skipped` + `tracing::debug!` (nivel corregido en r2/G3); métrica exportada queda como deuda |
| 9 | baja | **F9** early return duplicado | ✅ aplicado: uno solo, tras el loop |
| 10 | baja | **F10** el digest no cubre el vector | ✅ declarado en Spec #2 + §Deuda |
| 11 | baja | **G1** superficies de consumidor | ✅ aplicado en tres pasos (r1 docstrings; r2 MCP/`.d.ts`/HTTP; r3 `openapi.yaml`, `MCP.md`, `TS_SDK.md`, `PYTHON_SDK.md`, `vantadb.ts`, `native.ts`, `NODE_SDK.md`, `skills/vantadb-mcp/SKILL.md`) — barrido por clase, no por enumeración |
| 12 | baja | **G2** `None` contado como skip | ✅ aplicado: `match` con `None => continue` (no es deferral) |
| 13 | baja | **G3** warn en loop periódico | ✅ aplicado: `debug!` único con `skipped`/`purged` |
| 14 | baja | **G4** contradicción del task file | ✅ aplicado |
| 15 | baja | **G5** counters agregados | ✅ aplicado al test (los tres estados) |
| 16 | nit | **G6** digest unkeyed | ✅ declarado en §Deuda con el path de upgrade |
| 17 | baja | **H1** 6 superficies rastreadas + 2 que omitían la deferencia | ✅ aplicado: `openapi.yaml` (contrato del endpoint), `MCP.md`, `TS_SDK.md`, `PYTHON_SDK.md`, `vantadb-ts/src/vantadb.ts` (npm publicado), `skills/vantadb-mcp/SKILL.md`, más `native.ts` y `NODE_SDK.md` preventivos |
| 18 | baja | **H2** task file declaraba G1 cerrado / Verify stale | ✅ aplicado: fila corregida + evidencia r2/r3 en §Verify |
| 19 | nit | **H3** `evals/results/mcp_captures/full.json` embebe la descripción vieja | ✅ aceptado: es un capture histórico generado, sin lector (`rg` solo encuentra la referencia del writer en `evals/results/mcp_profile_bench.json`); se regenera al re-correr el bench |

## SDP

`SDP: campaign-executor, progreso, ponytail, source-driven-development, doubt-driven-development, incremental-implementation, test-driven-development, context-engineering` (v3, `phase=BUILD`, `pinned: []`)
