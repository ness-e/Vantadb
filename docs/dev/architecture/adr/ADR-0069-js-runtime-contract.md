---
title: "ADR-0069: One async JS runtime contract for both `vantadb` backends"
kind: adr
status: proposed
description:
  "the unified JS package exposes one Client class with an async factory and async methods; the WASM
  sync API stays as a deprecated alias"
tags: [vantadb, architecture, adr, javascript, api]
created: "2026-12-11"
---

# ADR-0069: One async JS runtime contract for both `vantadb` backends

> **Estado:** `proposed` — el diseño está en `docs/dev/research/js-02-contrato-runtime.md`; el owner
> la firma pasándola a `accepted`. El agente no puede aceptarla por sí mismo.

## Context and problem statement

Tras JS-01 (ADR-0068), el paquete `vantadb` contiene dos backends con dos APIs: `Client` (WASM,
síncrona, `Client.create()`) y `NativeVantaDB` (napi, asíncrona, `NativeVantaDB.connect(path)`). Un
mismo código de usuario no es correcto en ambos: `await` es inocuo sobre el WASM pero obligatorio en
el nativo, así que quien no espera funciona en uno y falla en el otro.

## Considered options

1. `Awaitable<T>` (`T | Promise<T>`) por método.
2. Mantener las dos clases.
3. Un facade async único (`Promise<T>` en todo).
4. Facade sync con worker para el nativo.

## Decision outcome

**Opción 3.** Un solo `Client` con `static open(options?): Promise<Client>`,
`backend: "wasm" | "native"` de solo lectura, métodos asíncronos en ambos backends y errores siempre
como rechazo (`DbError` + código estable).

- `Client.create()` y `NativeVantaDB.connect()` quedan como alias `@deprecated`.
- `path` exige el backend nativo: en WASM es `NOT_SUPPORTED` explícito.
- Las capacidades ausentes en un backend se rechazan con un mensaje accionable, nunca con un no-op.

### Positive consequences

- Un solo código de usuario para browser y servidor; un solo contrato de tipos y de errores.

### Negative consequences

- Es un cambio breaking del uso síncrono de `Client` (mitigado por alias y por no haber usuarios
  activos).
- Una microtask por llamada en el WASM; el trabajo sigue siendo síncrono en el hilo principal (la
  asincronía unifica la forma, no la concurrencia).

## Links

- `docs/dev/research/js-02-contrato-runtime.md` (diseño completo)
- `docs/dev/architecture/adr/ADR-0068-unified-js-package.md` (paquete único)
- `docs/api/BINDINGS_PARITY.md` (matriz de capacidades y gate)
