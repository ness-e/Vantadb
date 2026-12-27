# vantadb-node

> **⚠️ Deprecated npm name (JS-01, ADR-0068):** the JS area ships ONE package, `vantadb`, with the
> native backend vendored inside (`vantadb/native`). This directory is still the source of the
> napi-rs binding - install `vantadb`, not `vantadb-node`. The npm name is retired (deprecate +
> notice, owner).

> **Status: active** (core-promise until 1.0 - one of the three active language connectors: native
> Node.js; see the [root README](../../README.md#installation)).

VantaDB native Node.js bindings via [napi-rs](https://napi.rs) — persistent embedded memory & vector
search, with graph traversal and hybrid search. The native backend to [`vantadb`](../ts)
(unified package combining WASM + native).

> **Full reference:** [`docs/api/NODE_SDK.md`](../../docs/api/NODE_SDK.md) is the canonical source
> (quickstart, native-vs-WASM matrix, per-runtime examples, full API incl.
> lifecycle/maintenance/advanced search). This README is a minimal pointer — details live there.
>
> **Estado 2026-12-11 (ADR-0068):** el paquete standalone `vantadb-node` (histórico `0.9.0` en npm)
> está retirado. El único paquete publicado es **`vantadb`** (fat tarball con el backend WASM y los
> 7 binarios `.node` vendoreados — sin `optionalDependencies` por plataforma). La compilación desde
> source en `vantadb/native/` sigue siendo válida para trabajar contra el árbol actual.

## Instalación

```bash
npm install vantadb
```

O desde el código fuente (binding nativo):

```bash
git clone <repo> && cd vantadb/native
npm install          # @napi-rs/cli + vitest
npm run build        # napi build --platform --release (requiere Rust)
```

Requisitos: Node ≥ 18 (este paquete fuente) · Rust stable. Paquete unificado `vantadb`: Node ≥ 22.19
(`vantadb/ts/package.json:engines`).

## Uso

Consumidores (paquete unificado `vantadb`):

```ts
import { VantaDb } from "vantadb/native";
// o: import { Client } from "vantadb"; const db = await Client.open({ path: "./data" });
// (Client.open() sin `path` y con backend "auto" cae a WASM cuando no hay `.node`, p. ej. Windows ARM.)

const db = await VantaDb.connect("./data");   // o ":memory:"
await db.put({ namespace: "agent/main", key: "pref-1", payload: "usa TypeScript" });

const hits = await db.search({
  namespace: "agent/main",
  query_vector: [...],
  text_query: "typescript",
});
console.log(hits[0]?.record.payload, hits[0]?.score);   // search() → MemorySearchHit[]

// IQL (mismo contrato que WASM/Python)
const result = await db.query('FROM agent/main WHERE text ~ "typescript", min = 0.7');

// Grafo dirigido con traversal filtrada
await db.addEdge("1", "2", "depends_on");
const dag = await db.graphIsDag(["1"]);

await db.close();   // drain async: espera a las ops in-flight, flush, cierra
```

## API (`VantaDb` — todos async)

| Área                       | Métodos                                                                                                                                                                                        |
| -------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ciclo de vida              | `connect(path, {read_only?, memory_limit?, reserve_bytes?})` · `flush()` · `close()` (drain async) · `reopen(path?)`                                                                           |
| Memoria                    | `put(record, vector?: Float32Array)` · `putBatch(records, vectors?: Float32Array[])` · `get(ns, key)` · `delete(ns, key)` · `forget(ns, key, mode?)` (`soft`/`hard`/`certified`) · `list(ns, {filters?, limit?, cursor?})` · `listNamespaces()` |
| Búsqueda                   | `search(request, abort?, queryVector?: Float32Array)` (vector+filters+text, hybrid) · `explainSearch(request)` · `similarToKey` · `searchWithMethod` · `searchMulti`                                                       |
| IQL                        | `query(iql, abort?)` → `{Read\|Write\|StaleContext}` (FIND-268)                                                                                                                                |
| Grafo                      | `insertNode` · `getNode` · `deleteNode(id, reason)` · `addEdge` · `removeEdge` · `graphBfs/Dfs/TopologicalSort/IsDag/FilteredTraversal/Degree`                                                 |
| GraphRAG                   | `graphragSearch(ns, query?, queryVector?: number[] \| Float32Array, abort?)`                                                                                                                                             |
| Cognitiva (`vanta-memory`) | `memoryRecall` · `contextAssemble` · `memoryConsolidate` · `memoryReinforce`                                                                                                                   |
| Mantenimiento              | `vacuum` · `rebuildIndex` · `compactLayout` · `compactWal` · `purgeExpired` · `deleteByFilter` · `count` · `versions` · `getVersion` · `supersede`                                             |
| Portabilidad               | `checkpointSave(path)` · `checkpointLoad(path, quarantine?)`                                                                                                                                   |
| Runtime                    | `capabilities()` · `AbortHandle` (cancelación cooperativa — detach, no DOM `AbortSignal`)                                                                                                      |

Los ids de grafo viajan como **decimal strings** (u128 > Number.MAX_SAFE_INTEGER).
Los argumentos opcionales `Float32Array` (`EGO-13`) ejecutan **bulk copy** (un `memcpy` a `Vec<f32>`
owned, requerido por `spawn_blocking` `'static + Send`), no zero-copy; resultados de latencia y presión
de heap en [`docs/user/operations/BENCHMARKS.md`](../../docs/user/operations/BENCHMARKS.md) §33.

## Plataformas nativas soportadas (7 targets, ADR-0068 D7)

Fuente única de verdad: `napi.targets` en `vantadb/native/package.json` (verificado por conjunto
exacto en `.github/workflows/release-npm.yml`, step `Verify all targets present`).

| Rust target (`napi.targets`) | Binario vendoreado |
| ---------------------------- | ------------------ |
| `x86_64-pc-windows-msvc`     | `vantadb_native.win32-x64-msvc.node` |
| `x86_64-unknown-linux-gnu`   | `vantadb_native.linux-x64-gnu.node` |
| `x86_64-unknown-linux-musl`  | `vantadb_native.linux-x64-musl.node` |
| `aarch64-unknown-linux-gnu`  | `vantadb_native.linux-arm64-gnu.node` |
| `aarch64-unknown-linux-musl` | `vantadb_native.linux-arm64-musl.node` |
| `aarch64-apple-darwin`       | `vantadb_native.darwin-arm64.node` |
| `x86_64-apple-darwin`        | `vantadb_native.darwin-x64.node` |

- **Windows ARM (`win32-arm64`):** usa el backend **WASM** (ADR-0068 D7). `vantadb/native/package.json`
  mantiene `os: ["win32", "darwin", "linux"]` y `cpu: ["x64", "arm64"]` porque npm evalúa ambos
  arrays como producto cartesiano (no existe sintaxis de tuplas en `package.json`); el paquete
  publicado `vantadb` (`vantadb/ts/package.json`) omite `os`/`cpu` deliberadamente (ADR-0068 D5).
- **Loader autogenerado:** `index.js` e `index.cjs` son generados por `@napi-rs/cli` (template fijo
  que conserva probes para `vantadb-node-<platform>` inexistentes). En `Client.open({ backend: "auto" })`
  sin `path`, el fallo de carga en plataformas sin binario cae limpiamente al backend WASM.

## Native vs WASM — cuándo usar cada uno

|                                        | `vantadb/native` (nativo)               | `vantadb/wasm` (WASM)    |
| -------------------------------------- | --------------------------------------- | ------------------------ |
| Node.js / Bun (backend, CLIs, agentes) | ✅ **recomendado** (en los 7 targets)   | ✅ funciona (incl. `win32-arm64`) |
| Browser / edge runtime                 | ❌                                      | ✅ único camino          |
| Performance                            | nativa (benchmark A/B pendiente — H-09) | buena, con overhead wasm |

## Tests

```bash
npm test            # vitest run
```

## Licencia

Apache-2.0
