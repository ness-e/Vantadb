---
title: "ADR-0068: One npm package `vantadb` with two internal backends (WASM + native)"
kind: adr
status: accepted
description:
  "unify vantadb/vantadb-wasm/vantadb-node into one fat npm package with vendored runtimes; TS is
  the single public type source; parity is mandatory before unifying"
tags: [vantadb, architecture, adr, packaging, npm, javascript]
created: "2026-12-10"
---

# ADR-0068: One npm package `vantadb` with two internal backends (WASM + native)

> **Estado:** `accepted` (2026-12-11) — el owner aceptó la redacción de las decisiones D1-D7
> (registradas en `docs/dev/research/js-01-unificacion-paquetes.md` §9) el 2026-12-11.

## Context and problem statement

El área web publica hoy **tres paquetes npm**: `vantadb` (la fachada TS en `vantadb-ts/`),
`vantadb-wasm` (binding wasm-bindgen) y `vantadb-node` (binding napi). Los tres están en `0.10.0`.
Las superficies son distintas y divergen: `search_vector` existe en wasm/TS pero no en el nativo; la
capa cognitiva (`memory_recall`, `context_assemble`, `consolidate`, `reinforce`) existe en el nativo
y no está envuelta en TS; `embed_texts`/`verify_export_integrity` no existen en ninguna ruta real.
Además `vantadb` declara `vantadb-node` como dependencia **dura** incluso para quien solo usa el
navegador (`vantadb-ts/package.json:65`).

Medido el 2026-12-10: descargas npm del último mes `vantadb` 90 · `vantadb-wasm` 95 · `vantadb-node`
54 (incluyendo espejos y CI). No hay usuarios activos que justifiquen compatibilidad hacia atrás. El
publish de npm ya falló tres veces en un día por causas del acoplamiento entre paquetes (la carrera
de propagación ETARGET entre ellos).

## Considered options

1. **Mantener los tres paquetes.** Cero riesgo inmediato, pero la deriva entre superficies y
   documentaciones ya es visible y cada API nueva se implementa tres veces.
2. **Un paquete `vantadb`, dos backends internos, fat single package** (wasm + 7 `.node` vendoreados
   dentro). Un solo artefacto, una sola entrada en el manifiesto de release, sin dependencias
   externas en runtime.
3. **Un paquete con `optionalDependencies` por plataforma** (modelo napi-rs por defecto). Recompone
   la «N paquetes» que se quiere eliminar y reintroduce la carrera de versiones entre `vantadb` y
   sus optional deps.
4. **Solo WASM.** Un runtime y un build; se pierde la persistencia en disco desde Node, la capa
   cognitiva y el rendimiento nativo.
5. **Solo nativo.** Un runtime con todo, pero se pierde el navegador, que es el área web del
   proyecto.

## Decision outcome

**Opción 2**, con estas decisiones del owner:

| #   | Decisión                                                                                                                                                                                            |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| D1  | El paquete expone **las dos APIs documentadas** (`Client` síncrona sobre WASM, `NativeVantaDB` asíncrona sobre el nativo). Unificar la forma de la API es `JS-02`, un rediseño aparte.              |
| D2  | **TypeScript es la única fuente pública de tipos**; los `.d.ts` de wasm y nativo quedan internos.                                                                                                   |
| D3  | Subpaths: **top-level + `./native` + `./wasm`** (quien corre en servidor no carga el `.wasm`; quien corre en navegador no toca el `.node`). `./types` se conserva como alias o se declara breaking. |
| D4  | **Paridad obligatoria antes de unificar**: se cierran los gaps declarados en la matriz de paridad (`JS-01L`/`JS-01N`) antes de fusionar los workflows.                                              |
| D5  | El paquete unificado **no hereda** `os`/`cpu` del nativo.                                                                                                                                           |
| D6  | El spike `threads-kernel` **queda documentado**, sin integrar ni publicar.                                                                                                                          |
| D7  | **Windows ARM usa el backend WASM**; la matriz nativa sigue con 7 targets.                                                                                                                          |

Nombre `vantadb` (ya es el de la fachada), versión **alineada al core** (`[workspace.package]`),
estructura del monorepo **sin mover directorios** (los build dirs siguen; un paso copia a
`vendor/`).

### Positive consequences

- Un solo artefacto npm: desaparece la carrera de propagación entre paquetes, la dependencia dura
  del nativo para el navegador y el `optionalDependencies` fallback.
- Una sola entrada en `release-manifest.json` y una sola superficie para `verify-release.ps1`.
- Una sola documentación pública y un solo `exports` que declarar.

### Negative consequences

- Tarball grande: medido el 2026-12-11 con un `.node` (win32-x64): **4,6 MB packed / 13,1 MB
  unpacked** (wasm 1,3 MB packed + 8,5 MB del binario; proyección ~25 MB packed con los 7 targets).
  El número exacto de la matriz completa lo reporta el workflow unificado. No hay usuarios activos,
  pero el registry y la instalación lo pagan.
- Los `.node` dentro de un `.asar` de Electron requieren `asarUnpack` (probado en `JS-01K`).
- El paquete conserva dos contratos de API (sync y async) mientras `JS-02` no unifique la forma.
- `require(esm)` obliga a decidir `engines` y formato (`JS-01J`).

## Links

- `docs/dev/research/js-01-unificacion-paquetes.md` (spec completa, §9 decisiones, §10
  investigaciones, §8 revisión).
- `docs/dev/reviews/2026-12-08-locomo-benchmark-vantadb.md` (precedente de medir antes de decidir).
