---
title: "FIND-941 — el paso downstream no podía fallar"
kind: task
status: completed
tags: [vantadb, harness, gate, attribution]
---

# FIND-941: `downstream` convertía todo roto en verde parcial

## Metadata
- **Plan file:** [2026-12-03-estabilizacion-ci.md](../plans/2026-12-03-estabilizacion-ci.md)
- **Creado:** 2026-12-03
- **Estado:** ✅ COMPLETED (lógica); verificación en el próximo push con `src/**`

## Blast Radius
- **Callers:** `.githooks/pre-push` (`verify.ps1 -IncludeDownstream`).
- **Callees:** `cargo nextest run` y `cargo nextest list` sobre los 6 consumidores.
- **Implicación:** es la **tercera puerta** del defecto que `FIND-938` cerró para `nextest`.

## El defecto, medido
```
downstream ... ok 318s (2/6 consumers; 4 SKIPPED)
downstream ... ok 269s (2/6 consumers; 4 SKIPPED)
```
Y `verify.ps1:629` hacía `if ($skipped -gt 0) { ... exit 0 }`. Es decir: **el paso no podía fallar por un consumidor roto**. Un `E0463` de artefacto inconsistente y un `E0599` porque rompiste una firma eran indistinguibles.

## Contrato
- Infra (`E0463`, `E0460`, `E0462`, `LNK1104`, `LNK2019`, `LNK1120`, `0xc0000409`, `STATUS_STACK_BUFFER_OVERRUN`) → `SKIP` nombrado.
- **Cualquier otro** fallo de compilación de un consumidor → **`throw`** con el fichero y el motivo.

## Steps
### Step 1: clasificar por código de diagnóstico ✅
- **Archivo:** `dev-tools/verify.ps1` (`:553-587`)
- **Acción:** `$realFailures` acumula los consumidores cuyo error **no** es de infra; si hay alguno, el paso lanza con la lista y el motivo.

### Step 2: AST ✅
- `[Parser]::ParseFile` → 0 errores.

## Verificación pendiente
La prueba real necesita un consumidor que **deje de compilar por código**, y eso exige un push con `src/**`. La lógica es determinista (regex sobre el primer `error` del compilador) y el AST está limpio, pero **no se ha ejercitado el camino rojo**.

## Deuda declarada
- `FIND-926`/`FIND-938` tienen el clasificador **por fichero**; aquí sólo se distingue infra vs no-infra. Un WIP ajeno con un error de tipo bloqueará el push. Es **fail-closed** a propósito: preferible a un gate que dice `ok` con 4 de 6 sin ejercitar.
