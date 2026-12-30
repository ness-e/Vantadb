---
title: "Plan: JS-02 - contrato async único de runtime JS (implementación)"
kind: plan
status: completed
description:
  "Implementa ADR-0069 en vantadb-ts: un Client con open() async, selección de backend wasm/nativo,
  superficie común delegada y alias deprecados, con tests de contrato en ambos backends."
---

# Plan: JS-02 - contrato async único de runtime JS

> **Campaign:** JS-02 (implementación de ADR-0069, accepted 2026-12-12) · **Inicio:** 2026-12-12
> **Autonomous:** true · **Fuente:** `docs/dev/research/js-02-contrato-runtime.md` +
> `docs/dev/architecture/adr/ADR-0069-js-runtime-contract.md` · **Regla del lote:** todas se
> ejecutan (el usuario pidió "crea un plan nuevo y ejecuta", 2026-12-12).

> **Alcance**: la implementación completa del contrato en un solo plan es un rediseño grande (101
> métodos en la clase WASM actual). Este plan entrega la **fase 1**: factory async, selección de
> backend, ciclo de vida, superficie de memoria común y el mecanismo de rechazo accionable, con el
> contrato verificado por un test que corre el MISMO código en ambos backends. Las fases siguientes
> (grafo, sistema, aliases completos) se registran como filas nuevas al cerrar.

## Resumen

| Estado       | Cantidad |
| ------------ | -------- |
| ✅ DO        | 2        |
| 🟡 DEFER     | 0        |
| ❌ SKIP      | 0        |
| 🔴 BLOQUEADO | 0        |

⬆️ uphill = 2 incógnitas (forma del entry browser, compat de `Client.open(path)` sync) · ⬇️ downhill
= 2 tareas pendientes

## Tasks

| ID      | Wave | Ficheros / zona exclusiva                                              | Prerequisito        | Contrato                                                                        | Task file                   | Appetite | Esfuerzo | Prioridad | Cynefin | Estado       |
| ------- | ---- | ---------------------------------------------------------------------- | ------------------- | ------------------------------------------------------------------------------- | --------------------------- | -------- | -------- | --------- | ------- | ------------ |
| JS-02-1 | 0    | `vantadb-ts/src/` · `vantadb-ts/tests/`                                | ADR-0069 (accepted) | `npx tsc --noEmit` + `npx vitest run` con el test de contrato en ambos backends | `docs/dev/tasks/JS-02-1.md` | 1d       | 🟡       | 🟡        | 🟨      | ✅ COMPLETED |
| JS-02-2 | 1    | `docs/api/` · `docs/api/bindings-parity.json` · `vantadb-ts/README.md` | JS-02-1             | `node dev-tools/check-bindings-parity.mjs` ok + `check-docs` all clear          | `docs/dev/tasks/JS-02-2.md` | 1d       | 🟢       | 🟢        | 🟦      | ✅ COMPLETED |

### Task 1: JS-02-1 - facade async con selección de backend

- **Verificación real:** hoy `Client.create()` es sync (`vantadb-ts/src/vantadb.ts:253`),
  `Client.open(path)` es sync y ya ocupa el nombre (`:279`), y `NativeVantaDB.connect()` es async
  (`vantadb-ts/src/native.ts:510`): el mismo código no es correcto en ambos backends.
- **Medición:** `rg -c '^  [a-z][A-Za-z0-9_]*\(' vantadb-ts/src/vantadb.ts` → 101 métodos de
  instancia · `rg -n 'static (create|connect|open)' vantadb-ts/src/vantadb.ts` → 3 factories sync ·
  `node -e "..."` → `require(esm)` OK en node 26.
- **Gate Justificación:** implementación directa de una ADR aceptada (ADR-0069, decisión del owner
  2026-12-12).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** romper los 490 tests existentes · arrastrar el loader nativo al bundle de
  navegador · dos factories llamadas `open`
- **Pre-mortem:** el entry `browser.ts` termina importando `client.node.ts` por un `export *` y Vite
  mete el `.node`; o el `Client.open(path)` sync existente queda pisado sin aviso.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 2 incógnitas · ⬇️ 3 steps pendientes
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A (el paquete se publica en su tren)
- **Skills (SDP, revisar al ejecutar):** codebase-design, api-and-interface-design,
  incremental-implementation, test-driven-development, doubt-driven-development
- **MCP:** codegraph_codegraph_explore · campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                                           | Respuesta (mitigación)                                                                                   | Trigger / Due |
  | ------------ | ------------------------------------------------ | -------------------------------------------------------------------------------------------------------- | ------------- |
  | 🟡×🔴        | el bundle de navegador arrastra el loader nativo | `client.ts` neutral + `client.node.ts` solo en `index.ts`; smoke de Vite (`smoke-browser.mjs`) como gate | cierre        |
  | 🟡×🟡        | los tests existentes dejan de compilar           | no se toca la clase sync interna; el facade es aditivo y `index.ts` resuelve el nombre                   | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** El facade compone las dos clases existentes (no las reescribe) para que la fase 1 sea
  reversible; los métodos fuera de la superficie común quedan accesibles por `db.wasm` / `db.native`
  y se listan como deuda.

### Task 2: JS-02-2 - docs, snapshot de paridad y gates

- **Verificación real:** `docs/api/TS_SDK.md` y `vantadb-ts/README.md` describen la API sync como
  contrato; el snapshot `docs/api/bindings-parity.json` no conoce el facade nuevo.
- **Medición:** `node dev-tools/check-bindings-parity.mjs` → ok (wasm 68 · native 46 · ts 70) antes
  del cambio.
- **Gate Justificación:** la documentación es parte del contrato público (Regla 3) y el snapshot es
  el gate mecánico de deriva (JS-01L).
- **Gate Result:** ✅ DO
- **Top 3 riesgos:** documentar una API que no existe · snapshot desactualizado · enlaces rotos
- **Pre-mortem:** se documenta el facade como si cubriera los 101 métodos cuando sólo cubre la
  fase 1.
- **Stop conditions:** appetite excedido | rabbit hole | budget agotado | premisa invalidada
- **Uphill/Downhill:** ⬆️ 0 incógnitas · ⬇️ 1 step pendiente
- **DoD multi-nivel:** Task ✅ · Commit ✅ · Release N/A
- **Skills (SDP, revisar al ejecutar):** documentation-skill, humanizer
- **MCP:** campaign_verify_cmd

  **Risk Register:**

  | Prob×Impacto | Riesgo                 | Respuesta (mitigación)                                        | Trigger / Due |
  | ------------ | ---------------------- | ------------------------------------------------------------- | ------------- |
  | 🟡×🟡        | doc que promete de más | la doc lista exactamente lo implementado y la deuda declarada | cierre        |

  **Iteraciones:**

  | #   | Acción | Resultado | Herramienta |
  | --- | ------ | --------- | ----------- |
  | -   | -      | -         | -           |

  **Notas:** `check-docs.mjs` y `check-links.mjs` deben quedar verdes antes del commit.

```text
=== RECITATION JS-02-1 ===
Campaign ID: 9b5236d7-7eef-4f74-be91-d9a3d6c00aee
Objetivo activo: JS-02-1: facade async con seleccion de backend
Estado: completed
Última acción: client.ts neutral (sin loader nativo) + registro del opener en index.ts + superficie comun de memoria + alias deprecados + escape hatches; 10 tests de contrato en ambos backends, suite 500 passed, smokes verdes
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: cd vantadb-ts && npx tsc --noEmit -> 0; npx vitest run -> 500 passed; npx eslint . -> 0; node scripts/smoke-browser.mjs -> PASSED
evidencia:
  - claim: el mismo codigo corre en ambos backends; evidencia: client-contract.test.ts describe.each(wasm, native) 10 passed; confianza: alta
  - claim: el bundle de navegador no lleva el loader nativo; evidencia: smoke-browser PASSED con browser.ts exportando el facade; confianza: alta
artefactos: vantadb-ts/src/{client,index,browser}.ts, vantadb-ts/tsconfig.json, vantadb-ts/src/__tests__/client-contract.test.ts, vantadb-ts/scripts/smoke-browser.mjs
invariantes: errores como rechazo; .node fuera del bundle; path solo nativo; close idempotente
deuda: superficie no comun via db.wasm/db.native (fase 2); review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```

```text
=== RECITATION JS-02-2 ===
Campaign ID: d2c6c57f-f185-4a2f-8bb3-1ae2bf1413e7
Objetivo activo: JS-02-2: docs, snapshot de paridad y gates
Estado: completed
Última acción: TS_SDK y README documentan el contrato async; el gate escanea client.ts y el snapshot pasa a wasm 68 / native 56 / ts 76; check-docs all clear, check-links 0, tsc 0, vitest 500
Resultado: OK
Próxima acción: ninguno
Contrato: verificacion: node dev-tools/check-bindings-parity.mjs -> ok; check-docs -> all clear; check-links -> 0; cd vantadb-ts && npx tsc --noEmit -> 0; npx vitest run -> 500 passed
evidencia:
  - claim: los conteos publicados salen del gate mecanico; evidencia: snapshot 68/56/76 generado por --update tras revisar el drift; confianza: alta
  - claim: la doc no promete mas de lo implementado; evidencia: TS_SDK declara el subconjunto y los escape hatches; confianza: alta
artefactos: docs/api/TS_SDK.md, docs/api/BINDINGS_PARITY.md, docs/api/bindings-parity.json, vantadb-ts/README.md, dev-tools/check-bindings-parity.mjs
invariantes: snapshot = verdad mecanica; doc <= implementado
deuda: ninguna; review P2-01 no ejecutado (limite del proveedor)
Próxima tarea si completa:
=== END RECITATION ===
```
