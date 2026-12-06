---
title: "FIND-515 - listar/contar descifraban un valor por entrada: el trait no tenia un scan solo-claves"
kind: task
status: completed
description: "El trait `Scannable` solo ofrecia `scan`/`scan_prefix_iter`, que devuelven `(key, value)`: sobre la base cifrada, los caminos que solo miran la clave pagaban un AEAD por entrada. Se anade `scan_keys` (default sobre `scan`, override sin descifrado en `EncryptedBackend`) y se usa en los 9 sitios que descartaban el valor. La fila atribuia el defecto a listar/contar: falso, el id vive en el valor."
tags: [vantadb, backend, encryption, performance, index]
---

# FIND-515: Listar y contar descifran un valor por entrada

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-515`, sección `core (src/)`)
- **Fuente:** `docs/dev/Backlog.md:392` (fila `FIND-515`), origen auditoría profunda v0.9.0
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟡 Media
- **Tipo:** Rust core (backend trait + caminos SDK)
- **Medición:** `rg -n 'fn scan_keys' src/` → 0 hits en HEAD (el trait no tiene un scan solo-claves); `rg -n 'scan_keys' src/sdk` → 0 (HEAD) → 11 (cierre)
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ✅ COMPLETED

## Premisa verificada (H-07)

| # | Afirmación de la fila | Evidencia en HEAD | Veredicto |
|---|---|---|---|
| 1 | El trait no expone un escaneo solo-claves | `src/backend.rs:190-221`: `Scannable` declara `scan` y `scan_prefix_iter`, ambos `(key, value)` | **confirmada** |
| 2 | Sobre cifrado, cada entrada pagaba un descifrado | `src/backends/kv_crypto.rs:392-402`: `EncryptedBackend::scan` hace `open_value` por par; `:404-416` igual en el iterador de prefijo | **confirmada** |
| 3 | «Listar y contar» es el camino afectado | `count` (`src/sdk/api/namespaces.rs:327`) pagina `list`, y `list` obtiene los ids con `decode_node_id(&value)` (`src/sdk/serialization/impl_export.rs:133`) — **el id vive en el valor cifrado**, así que listar/contar **necesitan** descifrar | **refutada** en cuanto a los consumidores |
| 4 | Hay caminos que solo necesitan la clave | 9 sitios con el patrón `for (key, _value)`: `namespaces.rs:26`, `graph.rs:319`, `debug_ops.rs:52,58,83`, `impl_rebuild.rs:23,29`, `impl_text_index.rs:152`, `impl_sparse_index.rs:276,289` | **confirmada** |

**Causa raíz (una):** el trait no distingue «quiero las entradas» de «quiero las claves».
La fila nombró los consumidores equivocados —listar/contar derivan el id del **valor**—, pero
el agujero que describe es real y tiene consumidores: los recuentos y los rebuilds de índice
(`rebuild_derived_indexes`, `current_text_index_counts`, `current_sparse_index_counts`) barren
particiones enteras con `(key, value)` y descartan el valor. En una base cifrada eso es un
AEAD por entrada, y el rebuild corre **al abrir** el motor.

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/backend.rs:187-336` (`Scannable`, `StorageBackend`),
  `src/backends/kv_crypto.rs` (1287 L), `src/sdk/api/namespaces.rs:1-140 · 300-419`,
  `src/sdk/serialization/impl_export.rs:100-209`, `src/sdk/serialization/mod.rs:320-439`.
- **Referencias entrantes:** `Scannable` es implementado por 6 tipos (`in_memory`, `fjall`,
  `rocksdb`, `kv_crypto`, `registry::FakeBackend`, `physical_plan::scan::ProbeBackend`) y por
  2 wrappers de test (`backend.rs:956`, `storage/engine/tests/ops.rs:1755`). Un método nuevo
  **con default** no obliga a tocar ninguno.
- **Referencias salientes:** los 9 sitios consumidores viven en `src/sdk/**` (mi zona);
  `engine.backend` ya se usa directo desde el SDK (`src/sdk/api/graph.rs:321`), así que no
  hace falta un passthrough en `src/storage/engine/partition.rs` (fuera de mi zona).
- **Veredicto impacto:** **bajo** — método aditivo con default + 1 override en el decorador
  de cifrado + 9 conversiones de una línea. Sin cambio de comportamiento, sin API pública
  (`Scannable` es `pub(crate)`).

## Contrato

```
cargo nextest run --profile audit -p vantadb --features encryption -E 'test(find515)' --build-jobs 2
```
pasa, y:
1. `scan_keys` sobre 1000 entradas cifradas devuelve 1000 claves **aunque un valor esté
   corrupto** (si se descifrara, el AEAD fallaría): 0 descifrados en ese camino;
2. `scan` sobre el mismo fixture **falla** (`EncryptionKeyRejected`) — prueba de que el valor
   corrupto sí se detecta cuando se pide;
3. los consumidores de solo-clave usan `scan_keys` — predicados medibles:
   `rg -n 'scan_keys' src/sdk` → **13** llamadas (11 sitios) y
   `rg -n 'for \(key, _value\) in engine\.scan_partition' src/sdk` → **0** (los 3 `for (key, _)`
   que quedan son tests con `.unwrap()`).

## Invariantes de dominio (handoff)

1. **Ningún camino que necesite el valor usa `scan_keys`** — el id de `NamespaceIndex` y
   `PayloadIndex` vive en el valor (`decode_node_id`): esos dos deben seguir con
   `scan_prefix_iter`.
2. **`scan_keys` no valida la autenticidad de los valores**: es un listado de claves, no una
   lectura. Un valor corrupto no invalida la clave (la clave siempre estuvo en claro, ADR-0057 §5.3).
3. **Ningún backend queda sin implementar el método**: el default garantiza que
   `InMemory`/`Fjall`/`RocksDB`/`ProbeBackend` sigan compilando.

## Steps atómicos

1. ✅ **RED.** `find515_scan_keys_never_decrypts_a_value` (`src/backends/kv_crypto.rs`): 3
   entradas en `NamespaceIndex`, una con el envelope corrupto en el backend crudo;
   `backend.scan_keys(..)` debe devolver 3 y `backend.scan(..)` debe fallar. Rojo por
   compilación: `error[E0599]: no method named 'scan_keys' found for struct Arc<(dyn StorageBackend)>`.
2. ✅ **GREEN.** `Scannable::scan_keys` con default (`scan` + descartar valores);
   override en `EncryptedBackend` → delega en `inner.scan_keys` sin tocar el AEAD.
3. ✅ **Consumidores.** 11 sitios convertidos (todos descartaban el valor):
   `api/namespaces.rs:29` (list_namespaces), `api/graph.rs:324` (collect_graph_nodes),
   `search/debug_ops.rs:54,60,85`, `serialization/impl_rebuild.rs:25,31,134` (derived ×2 +
   text), `serialization/impl_text_index.rs:153`, `serialization/impl_sparse_index.rs:276,289`,
   y — hallazgo del review, el camino que la fila nombraba («contar») —
   `serialization/impl_index.rs:109-120` (`current_derived_index_counts`, dos particiones
   completas en cada apertura del SDK).
4. ✅ **VERIFY + review.** fmt 0 · clippy `--all-targets -D warnings` 0 · nextest acotado 4/4
   + regresión `test(namespace|cursor|page|list|count|rebuild|sparse|derived)` verde ·
   re-medición H-02 registrada · review adversarial `vanta-review` (ver §Review).

## Definition of Done

| Nivel | Criterio | Estado |
|---|---|---|
| 1 · Unit | `find515_scan_keys_never_decrypts_a_value` verde; suite `kv_crypto` completa verde | ✅ |
| 2 · Integración | nextest `-E 'test(find515)'` → 1/1 · regresión acotada de los consumidores → verde | ✅ |
| 3 · Gate | `cargo fmt --check` 0 · `cargo clippy -p vantadb --all-targets -- -D warnings` 0 · review adversarial `approve` | ✅ |

## SECURITY / PERFORMANCE

- **Security:** el método nuevo **no** autentica valores — es un listado de claves, y las
  claves son públicas por diseño (ADR-0057 §5.3). Ningún camino de lectura de datos se
  migró a `scan_keys` (invariante 1). Sin `unsafe`, sin dependencias nuevas.
- **Performance:** −1 AEAD por entrada en los 10 sitios; el rebuild de índices derivados
  (que corre al abrir el motor) deja de descifrar toda la partición. Sin medición de
  latencia (no hay hot path de query afectado): la métrica es «descifrados por entrada»,
  y pasa de 1 a 0 en esos caminos (probado por el test, no estimado).


## Review (P2-01, agente distinto)

- **Tier:** **adversarial** (`src/sdk/**` y `src/backends/**` son paths de wire +
  descifrado). Revisor: `vanta-review`, sesión `ses_db62373f5fferrZhf6w3jYsJ67`
  (contexto fresco ≠ autor).
- **Ronda 1 — `changes-required`.** Premisa re-medida por el revisor (`rg 'fn scan_keys' src/`
  → 2, HEAD 0) y contrato re-ejecutado por él (`nextest -E 'test(find515)'` → 1/1). Confirmó
  también la **refutación** de la fila (listar/contar derivan el id del valor, no se migraron).

| # | Sev | Hallazgo | Disposición |
|---|-----|----------|-------------|
| 1 | required | `current_derived_index_counts` (`impl_index.rs:109-114`) seguía en `scan_partition(..).len()` para NamespaceIndex y PayloadIndex: **el camino «contar» que la fila nombra** pagaba 2 particiones completas de AEAD en cada apertura del SDK, y hacía falsa la justificación de performance del task | ✅ migrado a `scan_keys(..)?.len()` (2 líneas) |
| 5 | required | El predicado del contrato decía «9 hits» y el Step 3 decía 10: un contrato que no reproduce no verifica | ✅ predicados medibles: `scan_keys` en `src/sdk` → 13 llamadas / 11 sitios, y `for (key, _value) in engine.scan_partition` → 0 |
| 8 | nit | Link intra-doc `[EncryptedBackend]` irresoluble (símbolo tras `feature = "encryption"`) | ✅ code span con la ruta |
| 10 | nit | El test de `find515` asumía orden en `keys[0]` sobre una lista sin ordenar | ✅ `keys.sort()` antes del assert |
| 9 | nit | Los sitios migrados materializan un `Vec` de claves donde antes materializaban pares | ⏸️ no aplicado: los sitios que no solo cuentan necesitan las claves; `len()` es otra rama por sitio |

