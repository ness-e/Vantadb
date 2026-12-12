---
title: "JS-02: contrato único de runtime JS (diseño)"
kind: research
status: active
description:
  "Diseño del contrato único entre el backend WASM (sync) y el nativo (async) del paquete `vantadb`:
  una clase `Client`, factory async, métodos async en ambos, errores siempre como rechazo,
  capacidades declaradas en runtime."
tags: [javascript, typescript, bindings, api, design]
---

# JS-02: contrato único de runtime JS

> **Estado:** diseño para decisión del owner (ADR-0069 `proposed`). Este plan solo entrega el
> diseño; la implementación sería un plan nuevo. **Fuentes medidas:**
> `vantadb-ts/src/{vantadb,native}.ts`, `vantadb-node/index.d.ts`,
> `vantadb-wasm/src/vantadb_wasm.d.ts`, `docs/api/BINDINGS_PARITY.md` (gate
> `dev-tools/check-bindings-parity.mjs`: wasm 68 · native 46 · TS 70).

## §1 Problema

El paquete único `vantadb` (JS-01) expone **dos APIs con la misma promesa de producto**:

|              | `Client` (WASM)                                  | `NativeVantaDB` (nativo)                      |
| ------------ | ------------------------------------------------ | --------------------------------------------- |
| Construcción | `Client.create()` **sync**                       | `await NativeVantaDB.connect(path)` **async** |
| Operaciones  | sync (`put`, `search`, `get` devuelven el valor) | async (`await db.put(...)`)                   |
| Persistencia | OPFS/IDB (browser), memoria en Node              | fjall/WAL (fs real)                           |
| Capacidades  | 68 miembros                                      | 46 miembros                                   |

Un usuario que escribe `await db.put(...)` funciona en el nativo y en WASM devuelve el valor sin
promesa (`await` sobre no-promesa es identidad), pero un usuario que **no** espera funciona en WASM
y se rompe en el nativo. El mismo código no es correcto en ambos backends: eso es la deuda que JS-02
cierra.

## §2 Principios del contrato

1. **Misma forma para el mismo nombre.** Un método público existe una vez, con una firma, en el
   facade; el backend la cumple o la rechaza (`NOT_SUPPORTED`).
2. **La asincronía la determina el backend más lento.** El nativo no puede ser sync sin bloquear el
   event loop en I/O de disco; el WASM sí puede, pero un contrato que solo funciona en el backend
   rápido no es un contrato.
3. **Los errores son rechazos.** Ningún método público lanza de forma síncrona: siempre
   `Promise.reject(DbError)` (un `async` convierte el throw en rechazo, así que el `try/await` del
   usuario funciona igual).
4. **Las capacidades se declaran.** `backend` y `capabilities()` dicen qué se puede hacer; lo que
   no, se rechaza con un mensaje accionable (nunca no-op).
5. **La asincronía no es concurrencia.** En WASM el trabajo sigue corriendo en el hilo actual: la
   promesa unifica la forma, no mueve el cómputo.

## §3 Forma propuesta

```ts
export interface OpenOptions {
  /** "auto" (default): nativo si el loader resuelve, WASM si no. */
  backend?: "auto" | "wasm" | "native";
  /** Persistencia en disco: exige el backend nativo. */
  path?: string;
  /** Campos del connect nativo (read_only, memory_limit, reserve_bytes). */
  native?: NativeConnectOptions;
  /** Configuración del WASM (misma que `Client.create`). */
  wasm?: ConfigInput;
}

export declare class Client {
  static open(options?: OpenOptions): Promise<Client>;
  /** Backend realmente activo (tras `auto`). */
  readonly backend: "wasm" | "native";
  capabilities(): Promise<Capabilities>;

  put(input: MemoryInput): Promise<MemoryRecord>;
  get(input: GetInput): Promise<MemoryRecord | null>;
  search(request: SearchRequest): Promise<SearchHit[]>;
  // ...el resto de la matriz, una firma por nombre

  close(): Promise<void>;
  [Symbol.asyncDispose](): Promise<void>;
}
```

Puntos:

- **Un nombre, `Client`** (ADR-0047: los nombres canónicos son `Client`, `Config`, `DbError`).
  `NativeVantaDB` queda como alias deprecado del backend nativo y no como segunda clase pública.
- **Una factory async, `Client.open`.** `Client.create()` (sync, solo WASM) y
  `NativeVantaDB.connect()` quedan como alias deprecados con `@deprecated`.
- **`path` implica nativo.** El WASM no puede abrir un directorio; pedir `path` con
  `backend: "wasm"` es un `NOT_SUPPORTED` explícito, no un fallback silencioso a memoria.
- **`backend` es de solo lectura** y refleja la resolución de `auto`.

## §4 Opciones consideradas

| #   | Opción                                          | A favor                                                                 | En contra                                                                                                  | Resultado    |
| --- | ----------------------------------------------- | ----------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- | ------------ |
| A   | `Awaitable<T> = T \| Promise<T>` en cada método | el WASM conserva el uso sync                                            | infecta cada tipo derivado; un `await` olvidado funciona en WASM y rompe en nativo (el peor fallo posible) | ❌           |
| B   | Mantener las dos clases (hoy)                   | cero trabajo                                                            | no hay contrato único; el mismo código no sirve en ambos                                                   | ❌           |
| C   | Facade async único (todo `Promise<T>`)          | una firma por nombre; `await` siempre correcto; `try/await` cubre ambos | rompe el uso sync del WASM; microtask por llamada                                                          | ✅ propuesta |
| D   | Facade sync único con worker para el nativo     | un solo modelo sync                                                     | el nativo no puede ser sync sin bloquear el event loop; un worker cambia el modelo de errores y de handles | ❌           |

## §5 Consecuencias

**Positivas**

- Un solo código de usuario para browser (WASM) y servidor (nativo).
- Un solo `.d.ts` público y un solo contrato de errores (`DbError` + código).
- Los gaps de paridad (`FIND-1091..1095`) se vuelven `NOT_SUPPORTED` explícitos en el backend que no
  los tiene, no diferencias de forma.

**Negativas / riesgos**

- **Breaking** para quien use `Client` sync (sin usuarios activos: 90/95/54 descargas/mes con
  espejos y CI, medido 2026-12-10). Mitigación: alias deprecados durante un ciclo.
- El WASM paga una microtask por llamada (despreciable frente al trabajo real).
- `Symbol.asyncDispose` exige un target de TS reciente (hoy `ES2022`; el tipo se declara sin cambiar
  el target).

## §6 Migración (cuando se implemente)

| Hoy                                               | Después                                  | Nota                                     |
| ------------------------------------------------- | ---------------------------------------- | ---------------------------------------- |
| `Client.create()`                                 | `await Client.open({ backend: "wasm" })` | `create()` queda `@deprecated`           |
| `NativeVantaDB.connect(p)`                        | `await Client.open({ path: p })`         | `NativeVantaDB` queda `@deprecated`      |
| `db.put(...)` (sync)                              | `await db.put(...)`                      | el `await` es correcto en ambos backends |
| `import { Client, NativeVantaDB } from "vantadb"` | `import { Client } from "vantadb"`       | el tipo se estrecha por `backend`        |

## §7 Fuera de alcance

- Nuevas capacidades (paridad de métodos): `FIND-1091..1095`.
- La forma de los inputs/outputs por método: `JS-02` solo unifica el contrato de runtime
  (sync/async, nombre, errores, factory).
- El contrato de Python u otros bindings: cada binding sigue su idioma.
