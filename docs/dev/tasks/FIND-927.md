---
title: "FIND-927: el estado caliente si sobrevive en HEAD - lo que no sobrevivia era el binario instalado"
kind: task
status: active
description: "La fila decia que la cache de embeddings de FIND-706 no acertaba en memory_recall. Medido: en HEAD el segundo embed cuesta 0,0 ms y el segundo recall 0,3-0,9 ms; el servidor vivo tardaba 2716 ms porque corria v0.9.0, un release anterior a FIND-706. El defecto real del handler era construir el proveedor por peticion: ahora es perezoso y sin vectores son 0 construcciones (era 1)."
---

# FIND-927: el estado caliente funcionaba; el binario no lo tenía

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-927`)
- **Origen:** carril de `FIND-121` (2026-12-01) · **Ver:** `FIND-928`, `FIND-706`, `FIND-121`
- **Estado:** ✅ COMPLETED (2026-12-01) — commit `bdb1d272f`

## La premisa, refutada con la causa al lado

La fila decía: *"la caché de embeddings de `FIND-706` no acierta en la ruta de `memory_recall`"*, con el mismo texto tres veces → **3781 / 7566 / 3670 ms**.

Medido ahora, mismo store y misma query:

| | p50 |
|---|---|
Servidor **vivo** (binario instalado) | **2716 ms** constante, una vez por llamada |
Binario **v0.9.0** sobre la misma copia | **2777-2918 ms** |
**HEAD** | **1242-2129 ms una vez**, después **0,3-0,9 ms** |

Y la causa, medida y no deducida:

```
git merge-base --is-ancestor 82077466c v0.9.0   → NO
WARM_LOCAL en v0.9.0:src/llm.rs                 → 0 apariciones
WARM_LOCAL en HEAD:src/llm.rs                   → 7
from_llm_cfg de v0.9.0                          → try_load_tokenizer + commit_from_file en CADA construcción
```

⇒ **el estado caliente sí sobrevive en el servidor de HEAD.** Lo que no sobrevivía era el **binario**: el servidor vivo corría un release anterior a `FIND-706`. Ése es el defecto, y se cierra instalando un build con `FIND-706` — no con código.

## El defecto real, que sí era de código

`query_embed_hook()` ya devolvía un `EmbedFn` — **una closure**. Lo que la hacía no perezosa eran dos líneas que construían el proveedor antes de devolverla (para preguntar `is_synthetic()`). Ahora la construcción ocurre **dentro** de la closure, en su primera y única llamada, que la guarda de `FIND-928` ya filtra.

Consecuencias, y ninguna es cosmética:

- **Cero superficie pública**: no se tocó `perform_auto_recall_governed` ni se añadió predicado; `query_embed_hook` y `resolve_embed_provider` son privadas.
- **No duplica la lectura del pool** en el handler, que habría sido una segunda fuente de verdad sobre qué namespaces escanea el recall.
- El aviso `embedding unavailable` deja de ser ruido para un pool sin vectores: se emite **desde dentro**, cuando el recall necesitaba un vector.

## Medición (contador propio, expuesto por el servidor)

| Pool | Construcciones por recall — antes | después |
|---|---|---|
**Sin** vector usable | **1,00** (5 resolves / 5 recalls, 0 embeds) | **0,00** (0 / 5) |
**Con** vector usable | **2,00** (6 / 3, 1 embed) | **1,00** (3 / 3, 1 embed) |

Y la primera recall con pool sin vectores: **1242,4 ms → 0,7 ms**.

## Verificación

- `cargo test -p vantadb-mcp --features embed-local --test find927_lazy_embed_hook` → **2/2**, y **falla sobre el código viejo** (`left: 2 right: 1`; `left: 3 right: 0`). No es una puerta que no pueda fallar.
- `--test test_query_embed` → 4/4 · `--lib` 64/64 con `--test-threads=1`.
- `clippy --all-targets` sin warnings · `cargo fmt -p vantadb-mcp --check` OK.

## Lo que queda declarado

1. **El binario instalado está viejo.** Mientras el servidor vivo corra `v0.9.0`, **cualquier medición suya de recall mide el release, no `develop`**. Es acción de release (`vanta-lead`), no de código.
2. `memory_scheduler::tests::interval_env…` falla **en paralelo** por una carrera de entorno pre-existente — clase `FIND-930`. Declarado, no tapado.

## Seguimiento: el test que solo pasaba en la configuracion donde se corrio

El gate de este arreglo (`vantadb-mcp/tests/find927_lazy_embed_hook.rs`) paso en el carril con `--features embed-local` y **fallo en el `downstream` del pre-push** (`left: 0, right: 1`) — y el test tenia razon: **sin** `embed-local` / `remote-inference` no hay proveedor que construir, asi que la fila "con vector usable" construye **cero** veces. Un test que pasa solo en la configuracion donde se corrio es la clase que este repo lleva dos dias encontrando; el arreglo es **declarar la configuracion**, no debilitar la asercion:

- el fichero lleva `#![cfg(any(feature = "embed-local", feature = "remote-inference"))]`;
- y CI lo ejecuta en `Tests (embeddings features)`, leg `embed-local`, con `--no-tests=fail` para que un `cfg` apagado no pase como verde vacio.

Sin el segundo, el `cfg` lo dejaria **sin correr en ninguna parte** — que es el defecto de `FIND-914`/`FIND-919` otra vez. Medido: sin features, nextest lista **0 tests** (y falla con `--no-tests=fail`); con la feature, **2/2**.
