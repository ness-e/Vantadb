---
title: "FIND-541: el .d.ts del WASM declaraba el metadata como JSON plano; en el cable la forma es la etiquetada"
kind: task
status: completed
description: "La fila tenía dos mitades: (a) 'el metadata es un Map' quedó refutada en HEAD (FIND-532 ya cambió a json_compatible en lib.rs:2775, el contenedor es objeto plano) y (b) 'los valores son la forma etiquetada' sigue viva. El .d.ts del WASM era el único de los tres sitios que declaraba JSON plano. Ahora declara el union etiquetado del core y un tipo de entrada separado."
---

# FIND-541: el `.d.ts` del WASM y la forma real del metadata en el cable

## Metadata

- **Fuente:** fila `FIND-541` de `docs/dev/Backlog.md:449` · plan `docs/dev/plans/2026-12-04-correcciones-lote.md:95` · origen `docs/dev/reviews/audit-ffi-bindings-20261021.md` (M5)
- **Esfuerzo:** 🟡 1d (ejecutado: ~1h — la mitad de la premisa estaba ya resuelta por `FIND-532`)
- **Prioridad:** 🟡 Media
- **Tipo:** contrato de tipos (bindings JS/WASM) — sin código ejecutable
- **Creado:** 2026-12-06
- **Estado:** ✅ COMPLETED
- **Medición:** `rg -n -A8 "fn memory_record_to_js" vantadb-wasm/src/lib.rs` → `:2775` `serde_wasm_bindgen::Serializer::json_compatible()` (comentario `// FIND-532`) · `rg -n -A6 "enum Value" src/sdk/types.rs` → `:123` `#[derive(Debug, Clone, PartialEq, PartialOrd, Serialize)]` (sin `#[serde(tag=…)]` ⇒ externally-tagged `{"String":"en"}`) · `vantadb-wasm/src/lib.rs:2914-2919` (test `test_delete_by_filter_counts`) → metadata de entrada `{ "tier": { "String": "hot" } }` · `tsc --noEmit --skipLibCheck --strict vantadb-wasm/src/vantadb_wasm.d.ts` → exit 0
- **Archivos tocados:** `vantadb-wasm/src/vantadb_wasm.d.ts`, `docs/dev/tasks/FIND-541.md`
- **SDP:** `campaign_discover_skills_v2 phase=BUILD` → base `campaign-executor`/`progreso` + pins `ci-cd-and-automation`, `git-workflow-and-versioning`, `security-and-hardening` + `incremental-implementation`, `test-driven-development`, `source-driven-development`. Cargadas: `ci-cd-and-automation`, `git-workflow-and-versioning`. Sin código Rust ejecutable ⇒ `test-driven-development` no aplica a este diff (la verificación es `tsc`).

## Premisa re-medida en `HEAD` (H-02)

La fila hace dos afirmaciones sobre el cable, y una tercera sobre los tres sitios. En `HEAD` (`develop`, 2026-12-06) **una se cae**:

| Afirmación de la fila | Medición en `HEAD` | Veredicto |
|---|---|---|
| (a) «en el cable es un **`Map`**, no un objeto (ver `FIND-532`)» | `vantadb-wasm/src/lib.rs:2774-2777`: `// FIND-532: use Serializer::json_compatible() for plain JS object parity with Node` + `.serialize(&serde_wasm_bindgen::Serializer::json_compatible())`. El serializador por defecto de serde-wasm-bindgen 0.6 convierte mapas en `Map`; `json_compatible()` no. El mismo serializador se usa en el helper de tests (`lib.rs:2857-2861`). | **REFUTADA** — `FIND-532` ya está aplicado; el contenedor es objeto plano |
| (b) «los valores son la forma **etiquetada** (`{String:"en"}`)» | `src/sdk/types.rs:123` deriva `Serialize` sin atributo `tag` ⇒ externally-tagged. `lib.rs:2914-2919` escribe metadata en el test como `{ "tier": { "String": "hot" } }`. | **CONFIRMADA** |
| (c) «el `.d.ts` del WASM y el SDK TS **no coinciden** sobre el mismo campo» | `vantadb-wasm/src/vantadb_wasm.d.ts:111-118` (antes) declaraba `MetadataValue = string \| number \| boolean \| null \| MetadataValue[] \| {…}`; `vantadb-node/dts-header.d.ts:31-44` ya declaraba el union etiquetado (y `vantadb-ts/src/types.ts:11-22` el mismo, salvo `Null`, ver deuda). | **CONFIRMADA** — el `.d.ts` del WASM era el único que declaraba JSON plano |

**Consecuencia:** el trabajo real es (b)+(c): corregir el `.d.ts`. La premisa (a) se refuta y con ella el bloqueo de la fila — no hay que tocar `lib.rs`.

## Fix

`vantadb-wasm/src/vantadb_wasm.d.ts`:

1. **`MetadataValue`** pasa a ser el union etiquetado del core `Value` (`{String}|{Int}|{Float}|{Bool}|{DateTime}|{List*}|"Null"`), idéntico a `VantaValue` en `vantadb-node/dts-header.d.ts` y a `Value` en `vantadb-ts/src/types.ts`. `"Null"` es el único variant unitario ⇒ viaja como el string `"Null"`, no como `null`.
2. **`MetadataValueInput`** (nuevo) = `MetadataValue | string | number | boolean | null`, para las posiciones de **entrada**. No es una concesión de diseño: el `Deserialize` de `Value` es tolerante en formatos JSON-model (`src/sdk/types.rs:110-119`, EGO-05) y normaliza escalares planos. Declarar solo lo etiquetado en la entrada habría roto escrituras que hoy funcionan.
3. Posiciones de entrada actualizadas: `MemoryRecordInput.metadata`, `MetadataFilterItem.value`, `ListOptionsInput.filters`, `SearchRequestInput.filters`, `NodeInsertInput.fields`, `insert_node(…, fields)`. Posición de salida de memoria (`MemoryRecord.metadata`) queda con `MetadataValue`.
4. **`NodeRecord.fields` pasa a `Map<string, MetadataValue>`** — la otra posición de salida no emitía un objeto plano: `get_node` llama `to_js(&js)` (`vantadb-wasm/src/lib.rs:1978`) y `to_js` es `serde_wasm_bindgen::to_value` (`:2825-2827`), el serializador **por defecto**, que convierte mapas en `Map` (`:2855-2858` lo dice con todas las letras para los tests). Solo el camino de memoria usa `json_compatible`. La entrada (`insert_node(..., fields)`, `NodeInsertInput.fields`) sigue declarada como objeto: es la forma que el deserializador lee (misma nota `:2855-2858`: un `Map` no se lee como campo de struct). La asimetría es del cable.

## Verificación

- `tsc --noEmit --skipLibCheck --strict src/vantadb_wasm.d.ts` → **exit 0** (`vantadb-node/node_modules/.bin/tsc`).
- Todos los caminos de salida de un `MemoryRecord` pasan por `memory_record_to_js` (`vantadb-wasm/src/lib.rs:1183` get, `:1228`/`:1240`/`:1354` list, `:1371` search hit) y ese helper es el único que serializa `metadata` (`:2775`, `json_compatible`) ⇒ el contenedor plano es uniforme en el camino de memoria.
- El camino de grafo NO comparte ese helper: `JsNodeRecord.fields: Fields` (`BTreeMap`) sale por `to_js` (`:294-297`, `:1978`) ⇒ `Map`. Declarado como tal (`:339-345` del `.d.ts`).
- `vantadb-node/dts-header.d.ts:31-44` ya declaraba el mismo variant set, incluido `"Null"`. `vantadb-ts/src/types.ts:17` declara `{ Null: null }` — divergencia **de ese SDK**, no del cable (ver deuda).
- No se tocó `vantadb-wasm/src/lib.rs` (fuera de zona) ni los `pkg*/` generados (build artifacts, git-ignored).

## Fuera de zona — deuda declarada (no tocado)

| Archivo / tema | Qué queda | Por qué no se toca acá |
|---|---|---|
| `vantadb-wasm/src/lib.rs:1978` | El camino de grafo emite `fields` como `Map` por el serializador por defecto (residual de `FIND-532`). Normalizarlo a objeto plano exige tocar `lib.rs`. | `vantadb-wasm/src/**` fuera de zona (el contrato de esta tanda solo admite el `.d.ts`) |
| `vantadb-ts/src/types.ts:17` | `Null` declarado como `{ Null: null }` cuando el wire emite el string `"Null"` (unit variant). | fuera de zona (`vantadb-ts/**`); fila candidata si se quiere alinear el SDK |
| `docs/api/WASM_API.md` | No declara la forma del metadata (ni contenedor ni valores). El `.d.ts` es hoy la única fuente; llevarlo al doc es tarea de documentación, no de este contrato. | fuera de zona / otro carril |
| `vantadb-ts/src/metadata.ts:18-30` | `normalizeMetadata` sigue aceptando ya-etiquetado y plano (correcto), pero no valida que `{DateTime}` lleve RFC 3339. Divergencia menor, no es esta fila. | fuera de zona (`vantadb-ts/**`) |

## Steps

1. ✅ Re-medir la premisa en `HEAD` (`lib.rs` estático + `types.rs` + test del wire): (a) refutada, (b) confirmada.
2. ✅ Reescribir `MetadataValue` como union etiquetado + alta de `MetadataValueInput`.
3. ✅ Reclasificar las 6 posiciones de entrada y la salida de memoria (`MemoryRecord.metadata`).
4. ✅ Tipar la 2ª salida como lo que el cable emite (`NodeRecord.fields: Map<…>`, serializador por defecto) y dejar la entrada como objeto (forma que el deserializador lee).
5. ✅ Verificar con `tsc --noEmit` (exit 0); dejar la divergencia `vantadb-ts` (`{Null:null}`) como deuda, no como "alineado".

## Review (P2-01)

Ver §Review en el cierre de la tanda (agente distinto: `vanta-review`). Tier: **Fast** — paths del diff (`vantadb-wasm/src/vantadb_wasm.d.ts`, `docs/dev/**`) no matchean los globs adversariales del pipeline (`docs/api/**`, `src/sdk/**`, `src/storage/**`, …).
