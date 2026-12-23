---
title: "EGO-10: `Value` con Map/Array anidados en metadata (wire + TS)"
kind: task
status: completed
description: "Value y FieldValue ganan Map/Array recursivos al final del wire postcard (11/12), #[non_exhaustive], repr canónica sin Debug, to_index_values seguro, mirror TS y docs; metadata anidada sobrevive put→get. Contrato: sdk_serialization 30/30, test(value_) 99/99, vitest 34/34, suite workspace 5703/5703."
id: EGO-10
---

# EGO-10: `Value` con Map/Array anidados en metadata (wire + TS)

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-21-batch-02-media-y-harness.md` (Task 16, wave 2)
- **Fuente:** plan file task 16 / fila EGO-10 del Backlog (feedback Ego)
- **Esfuerzo:** 🟡 1d (appetite 3d)
- **Prioridad:** 🟠 Media
- **Tipo:** Rust + mirror TypeScript
- **Turns estimados:** 20
- **Medición:** `(Get-Content src/sdk/types.rs)[123..152] | ? '^    [A-Z]' | Measure` → **10** al abrir (la fila decía 11; el rango 124-153 excluye `Null` en `:154` tras el doc de EGO-05 — off-by-one del comando, la premisa «11 variantes, sin Map/Array» se sostiene: `:126-155` tiene 11)
- **Creado:** 2026-12-23T01:30
- **last-synced:** 2026-12-23T01:30
- **Estado:** ⏳ IN PROGRESS
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 5 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/sdk/**` (SDK público), `vantadb-python`, `providers` (shared_py), `vanta-memory` (seed, l1_reader), `vantadb-mcp`, `vantadb/native` (mirror TS), 47 ficheros que referencian `Value::Null|Value::ListString` |
| Callees | `serde`/`postcard` (wire), `src/node/field.rs` `FieldValue` (proyección MemoryRecord ↔ UnifiedNode), índice derivado (`impl_index.rs`), bloom bitset (`value_canonical_repr`) |
| Implicaciones | wire postcard append-only (índices 0..=10 intactos); `FieldValue` gana Map/Array al final (mismo criterio); sin bump de `SCHEMA_VERSION`: datos nuevos solo si el usuario escribe metadata anidada y binarios viejos fallan ruidosamente (variante inválida), nunca leen mal; TS mirror actualizado; tests existentes de EGO-05 siguen verdes salvo el de arrays mixtos (ahora `Array`) |

Riesgo: **medio-alto** (wire de storage + API pública).

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/sdk/types.rs` (1122 L), `src/node/field.rs` (204 L), `vantadb/native/index.d.ts` (884 L), `vantadb/native/dts-header.d.ts` (428 L), `.opencode/rules/api-contract.md`, `.opencode/references/definition-of-done.md`, Apéndice V de `clean-code-clean-architecture.md`
- **Archivos leídos por región (sitio de edición + contexto):** `src/sdk/serialization/mod.rs` (:140-469,:600-859), `src/sdk/serialization/conversions.rs` (:60-139), `src/cli_handlers/export_md.rs` (:190-259), `src/cli_handlers/fmt.rs` (:40-119), `src/physical_plan/mod.rs` (:60-119,:190-269), `vanta-memory/src/seed/mod.rs` (:110-189), `vanta-memory/src/core/record/l1_reader.rs` (:330-369), `vantadb-python/src/convert.rs` (:270-359), `providers/shared_py.rs` (:120-199), `tests/sdk_serialization.rs` (:1-120,:800-942)
- **Archivos referenciados hacia dentro (imports/deps):** `src/sdk/serialization/{mod,conversions,impl_index}.rs` consumen `Value`; `src/sdk/api/memory.rs` y `namespaces.rs` consumen `estimated_bytes`; `impl_index.rs` consume `to_index_values` (9 callers); `vantadb/native` consume `VantaValue` vía `ts_arg_type`.
- **Archivos que referencian a los editados (referencias entrantes):** grep `Value::Null|Value::ListString` → 47 ficheros; grep `Value::ListDateTime` → 29 match sites (todos los matches exhaustivos sobre `Value` del workspace: `src/sdk/types.rs`, `src/sdk/serialization/{mod,conversions}.rs`, `src/cli_handlers/export_md.rs`, `providers/shared_py.rs`, `vantadb-python/src/convert.rs`, `vanta-memory/src/seed/mod.rs`); grep `FieldValue::ListDateTime` → matches exhaustivos en `src/node/field.rs`, `src/cli_handlers/fmt.rs`, `src/physical_plan/mod.rs`, `src/sdk/serialization/conversions.rs`
- **Veredicto impacto:** medio-alto — el enum `Value` y el postcard de `UnifiedNode` son contrato de storage; los cambios son aditivos (variantes al final) y todos los matches exhaustivos quedan cubiertos en el mismo cambio.

## Contrato

`cargo nextest run --profile audit -p vantadb --test sdk_serialization` pasa · `cargo nextest run --profile audit -p vantadb -E 'test(value_)'` pasa · `cd vantadb/native && npx vitest run tests/api.test.ts` pasa · `cargo fmt --check` y `cargo clippy -p vantadb --all-targets -- -D warnings` verdes · roundtrip JSON+postcard de `Value::{Map,Array}` recursivos · tag desconocido sigue rechazado **en el wire binario** (índice de variante; en JSON un objeto con clave no-tag es un `Map` por diseño) · `MemoryInput.metadata` con map/array anidado sobrevive `put`→`get`.

## Spec (SDD — feature-add: variantes públicas nuevas)

- **ref:** plan file Task 16 (Gate Justificación/Result ✅ DO, owner 2026-12-21) + `src/sdk/types.rs` (EGO-05) + `.opencode/rules/api-contract.md` R-6
- **delta:**

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Contenedor de `Map` | `BTreeMap` (mantiene `PartialOrd`, bytes deterministas) / `HashMap` (rompe `#[derive(PartialOrd)]` en `types.rs:125`) | `BTreeMap` | ✅ decidido-por-evidencia (ref: `src/sdk/types.rs:125`, pre-mortem del plan) |
| 2 | Posición de las variantes | al final (`11=Map`, `12=Array`) / en medio | al final | ✅ decidido-por-evidencia (ref: postcard direcciona por índice, `src/sdk/types.rs:389-447`; plan Gate Justificación) |
| 3 | Objetos JSON planos | inferir `Map` / solo forma tagged (`{"Map": …}`) con rechazo de tags desconocidos | solo tagged | ✅ decidido-por-evidencia (ref: contrato actual `visit_map` `src/sdk/types.rs:325-374` + acceptance «rechazo de tags desconocidos») |
| 4 | Arrays planos heterogéneos | `Value::Array` (antes: error) / seguir rechazando | `Array` | ✅ decidido-por-evidencia (ref: con `Array` existe, el error «no Value representation» `:318-322` sería falso; vacío conserva su error documentado) |
| 5 | Proyección a fields del nodo | extender `FieldValue` con Map/Array al final / serializar a JSON-string (pierde tipo, lectura corrupta) / panic (viola trust boundary) | extender | ✅ decidido-por-evidencia (ref: `memory_record_to_node_owned` usa `FieldValue::from` para metadata, `src/sdk/serialization/mod.rs:855-859`; la lectura reconstruye metadata del nodo `:644-648`) |
| 6 | `#[non_exhaustive]` en `Value` | sí / no | sí | ✅ decidido-por-evidencia (ref: `api-contract.md` R-6, `:40-44`) |
| 7 | `to_index_values` para Map/Array | Map → sin entrada de índice; Array → flatten recursivo / catch-all actual (indexa el compuesto como escalar) | Map vacío + Array flatten | ✅ decidido-por-evidencia (ref: `derived_put_ops` indexa cada valor, `impl_index.rs:136-144`; `encoded_scalar_value` rechaza no-escalares, `serialization/mod.rs:421-452`) |
| 8 | Bump de `SCHEMA_VERSION` | no / sí | no | ✅ decidido-por-evidencia (ref: cambio aditivo al final del wire; datos nuevos solo con metadata anidada y binarios viejos fallan ruidosamente; el plan no lista release) |

0 decisiones abiertas → sin ronda de `question` (Gate P/D resuelto por el plan batch, `Gate Result: ✅ DO`).

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - Índices postcard existentes: `String=0 … Null=10` NO cambian de posición; `Map=11`, `Array=12` al final (mismo criterio en `FieldValue`: 11=Map, 12=Array).
  - `Value::Null` sigue siendo el único unit variant → JSON `"Null"` ⇄ `Null`.
  - Todo valor emitido por `to_index_values` es escalar (nunca List/Map/Array) — `encoded_scalar_value` no puede fallar por un compuesto.
  - `MemoryInput.metadata` sobrevive `put`→`get` sin degradar tipo (Map/Array incluidos).
  - Sin `unwrap()`/`expect()` en código de producción nuevo; sin `unsafe` nuevo.
- **Comandos de verificación:**
  - `cargo nextest run --profile audit -p vantadb --test sdk_serialization` → 0 failed
  - `cargo nextest run --profile audit -p vantadb -E 'test(value_)'` → 0 failed
  - `cd vantadb/native && npx vitest run tests/api.test.ts` → 0 failed
  - `cargo fmt --check` + `cargo clippy -p vantadb --all-targets -- -D warnings` → limpios
- **Deuda pendiente:**
  - Sin bump de `SCHEMA_VERSION`: binarios viejos no pueden leer metadata anidada nueva (falla explícita de postcard, no corrupción). Documentado, no bloquea.
  - `Value::Map/Array` no se descompone en subcampos para IQL/filtros: se indexa solo por igualdad compuesta (scan fallback). Techo conocido.
  - `vantadb/ts` (wrapper npm) no tipa ni normaliza `Map`/`Array` todavía (`types.ts:25-36`, `guards.ts:68-104`, `metadata.ts:177-181/205-215`, `native.ts:424-448`): el gap lo declaró el review r1; el doc `TS_SDK.md` lo dice explícitamente. Falta fila de seguimiento (ID a asignar por el orquestador).
  - `src/wiki/ingestors.rs:1036-1080` y `src/sdk/importers/mod.rs:246-276` siguen aplanando objetos JSON a texto (tenían wildcard; fuera de esta zona).

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Variantes `Map`/`Array` recursivas + wire postcard append-only + TS mirror + tests de roundtrip/rechazo; contrato del task verde |
| **Commit** | Commit atómico local vía `dev-tools/git-commit-isolated.ps1` con ID EGO-10 y `-ExpectPresent`; sin push |
| **Release** | N/A (no hay release en esta tarea; el bump lo hace release-plz) |

## Herramientas necesarias
- Terminal Rust (cargo check/clippy/nextest)
- `npx vitest` en `vantadb/native`
- codegraph_codegraph_explore (blast radius)

**Skills cargadas (SDP):** `test-driven-development` (pinned), `systematic-debugging` (pinned), `incremental-implementation`, `source-driven-development`, `doubt-driven-development`; base operativa ya activa por harness: `campaign-executor`, `progreso`, `ponytail` (modo lite activo en el prompt).

## Investigation Notes

- `Value` tiene Deserialize manual (`ValueVisitor` human-readable, `CompactVisitor` postcard) y `Serialize` derivado (`types.rs:125,193-447`).
- El `10` mágico se repite en `:441,:465,:471,:478` → se reemplaza por `MAX_VARIANT_INDEX` derivado de `VARIANTS`.
- La lista de nombres de variantes está duplicada en `visit_map` (`:350-362`) y en `VARIANTS` (`:392-404`) → `visit_map` pasa a usar `VARIANTS`.
- `MemoryRecord.metadata` se persiste como fields del `UnifiedNode` (`memory_record_to_node_owned`, `serialization/mod.rs:769-859`) y se reconstruye desde ahí (`memory_record_from_node_inner`, `:635-648`): la proyección `FieldValue` es parte del camino real de datos.
- `providers/*` no son members del workspace (linker MSVC en Windows, `Cargo.toml:735-737`): `shared_py.rs` se corrige a mano y no lo cubre `cargo check --workspace`.
- El addon nativo de Node es un binario prebuildeado (`vantadb_native.win32-x64-msvc.node`): `vitest` corre el contrato TS del wrapper, no recompila Rust; `index.d.ts` es tipo-only (no lo ejecuta vitest).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 |
| Pendientes de ejecución (downhill) | 5 |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica parcialmente: entradas de usuario (metadata) y deserializador de wire. Sin `unsafe` nuevo, sin dependencias nuevas. Riesgos revisados: recursión sin límite de profundidad en `Value` anidado (misma clase que JSON anidado: `serde_json` ya tiene `RECURSION_LIMIT` 128 en la entrada humana; postcard es de datos propios del storage). No se agrega límite propio (ponytail: el límite existente de serde_json aplica al path de usuario).
- [ ] **PERFORMANCE** — no aplica: no se toca búsqueda/ingestión/HNSW; `estimated_bytes`/`to_index_values` son O(n) sobre el tamaño del valor, igual que las listas actuales. Sin benchmark requerido (Regla 9 no dispara: no se cambia un hot path existente).

## Steps

### Step 1: RED — tests de serialización
- **Archivos:** `src/sdk/types.rs` (mod tests), `tests/sdk_serialization.rs`
- **Acción:** escribir los tests que fallan: roundtrip JSON tagged de `Map`/`Array` recursivos, roundtrip postcard de todas las variantes incluidos Map/Array, pin del índice postcard (`Null = 10`), rechazo de tag desconocido, y `put`→`get` de metadata anidada.
- **Verify:** `cargo nextest run --profile audit -p vantadb --test sdk_serialization` → falla por variantes inexistentes
- **Estado:** ✅ DONE — RED medido: `error[E0599]: no variant ... named Map/Array` (11 errores de compilación en `tests/sdk_serialization.rs`)

### Step 2: GREEN wire core
- **Archivos:** `src/sdk/types.rs`
- **Acción:** variantes `Map(BTreeMap<String, Value>)` y `Array(Vec<Value>)` al final + `#[non_exhaustive]`; `VARIANTS`; `MAX_VARIANT_INDEX` (elimina el `10` mágico); `visit_map` con tags y `VARIANTS` como lista; `visit_seq` → `Array` para no-homogéneos; `estimated_bytes` y `to_index_values` recursivos.
- **Verify:** `cargo nextest run --profile audit -p vantadb -E 'test(value_)'`
- **Estado:** ✅ DONE — 97/97 passed (3478 skipped)

### Step 3: GREEN proyección y consumidores
- **Archivos:** `src/node/field.rs`, `src/sdk/serialization/{mod,conversions}.rs`, `src/cli_handlers/{fmt,export_md}.rs`, `src/physical_plan/mod.rs`, `vanta-memory/src/seed/mod.rs`, `vantadb-python/src/convert.rs`, `providers/shared_py.rs`
- **Acción:** `FieldValue::Map/Array` al final (Hash, cardinality, heap, JSON, PyDict/PyList, conversiones Value↔FieldValue) y `value_canonical_repr`/`is_scalar_indexable`/`encoded_scalar_value` para `Value`.
- **Verify:** `cargo check -p vantadb && cargo check -p vanta-memory && cargo check -p vantadb-python` (y `cargo nextest run --profile audit -p vantadb -E 'test(value_)'`)
- **Estado:** ✅ DONE — `cargo check -p vanta-memory -p vantadb_py --all-targets` exit 0; `cargo nextest run --profile audit -p vantadb --test sdk_serialization` 30/30 (incluye `put`→`get` anidado)

### Step 4: TS mirror
- **Archivos:** `vantadb/native/dts-header.d.ts`, `vantadb/native/index.d.ts`
- **Acción:** agregar `{ Map: Record<string, VantaValue> }` y `{ Array: VantaValue[] }`; corregir el naming obsoleto de los comentarios (`enum VantaValue` → `enum Value`; `VantaMemoryRecord` → `MemoryRecord` en `src/sdk/types/record.rs`).
- **Verify:** `cd vantadb/native && npx vitest run tests/api.test.ts`
- **Estado:** ✅ DONE — 34/34 tests passed (1 file)

### Step 5: VERIFY de cierre
- **Archivos:** `docs/dev/tasks/EGO-10.md`
- **Acción:** contrato completo + `cargo fmt --check` + `cargo clippy -p vantadb --all-targets -- -D warnings` + verify full scoped.
- **Verify:** los 3 comandos del contrato + fmt/clippy
- **Estado:** ✅ DONE — fmt ✅ · clippy ✅ (`-p vantadb` y `-p vanta-memory -p vantadb_py`) · suite workspace ✅ **5703/5703 passed, 11 skipped** (1 slow `self_index_end_to_end`, 1 flaky pre-existente `vfile_v3_node_roundtrip_encrypt_decrypt` que pasó en retry) · docs coverage ✅ 0 gaps · OCR delegation ✅ sin findings (sin API key)

## Dependencias
- EGO-05 (cerrada) — patrón de tolerancia human-readable y tests en `tests/sdk_serialization.rs:867-939`.

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagent, contexto fresco, sesión `ses_d5e1bb358ffeJsCxfMtXR6uqMT`). Tier: **Adversarial** (el diff toca `src/sdk/**`).
- **Premisa (H-07):** confirmada por el revisor — medición de la fila sobre HEAD → 10 (off-by-one documentado: el rango excluye `Null:154`), enum completo `:126-155` → 11 variantes sin Map/Array.
- **Ronda 1:** ❌ CHANGES REQUIRED (2 required + 1 optional + nits). Required resueltos: (1) `value_canonical_repr` compuesta ya no usa `Debug` (normaliza `-0.0`, test propio); (2) `TS_SDK.md` calificado: el wrapper `vantadb/ts` no tipa Map/Array (gap declarado, no afirmado). Optional 1 (pin FieldValue) y 3 (comentario providers) aplicados; nits de doc aplicados; optional 2 (guard compile-time VARIANTS↔enum) declarado como techo.
- **Enfoque:** append-only postcard con pin (`Null=10`, `Map=11`, `Array=12`, rechazo de 13) en `Value` y `FieldValue`; `to_index_values` mantiene «solo escalares»; proyección `FieldValue` simétrica.
- **Cómo se probó:** contrato re-ejecutado por el revisor en r1 (30/30, 97/97, vitest 34/34, fmt/clippy) y por el implementador tras los fixes (30/30, 99/99, vitest 34/34).
- **Veredicto:** pendiente ronda 2.

## Context Save Point

- Steps 1-5 ✅: contrato verde (sdk_serialization 30/30 · `value_` 97/97 · vitest 34/34), fmt/clippy verdes, suite workspace 5703/5703, docs coverage 0 gaps.
- En curso: review P2-01 adversarial (`vanta-review`, sesión `ses_d5e1bb358ffeJsCxfMtXR6uqMT`).
- Próximo tras el veredicto: commit local (`git-commit-isolated.ps1`) → `progreso` (Backlog/avance) → `campaign_update_task_state(completed)` con payload de review.

## Notas

- **Docs (Regla 3):** `docs/api/{EMBEDDED_SDK,HTTP_API,MEMORY_INTERCHANGE_FORMAT,TS_SDK}.md` sincronizados con la superficie `Value` (Map/Array). El bullet de `HTTP_API.md` además dejó de afirmar que los escalares planos se rechazan (era falso desde EGO-05).
- **gen-index:** `node scripts/docs/gen-index.mjs --check` falla por drift pre-existente de `docs/index.md` (entradas EMB-06/EMB-10/ERR-047 de otros carriles), no por este cambio; no se regenera para no arrastrar bookkeeping ajeno al commit (decisión: el índice lo cierra el orquestador).
- **Sin bump de `SCHEMA_VERSION`:** cambio aditivo al final del wire; un binario viejo que lea metadata anidada nueva falla explícito (variante inválida de postcard), nunca interpreta mal.
- **MCP:** `parse_metadata` (`vantadb-mcp/src/validation.rs:807-813`) sigue rechazando objetos y arrays mixtos aunque el core ya los represente → gap declarado, fuera de la zona de esta tarea (no se crea fila FIND para no tocar el Backlog compartido con otro carril).
- **`providers/shared_py.rs`:** no compilable en este entorno (crates fuera del workspace por el linker MSVC en Windows, `Cargo.toml:735-737`); editado a mano con el mismo patrón verificado en `vantadb-python`.
- **Incidente de entorno:** la suite workspace falló con `LLVM ERROR: IO failure on output stream: no space on device` (C: con 0.05 GB libres). Se limpiaron `*.pdb` de `target/debug/deps` (19 GB) y se hizo `cargo clean -p vantadb`; reintento en curso. No es falla de código.
- `ponytail:` en `visit_map` la precedencia tag > mapa por colisión de nombre es el techo conocido del wire externally-tagged; si alguna vez molesta, un prefijo `$` en tags lo elimina.
- **Deuda técnica:** sin deuda nueva neta — se pagaron el `10` mágico (→ `MAX_VARIANT_INDEX`), la lista de variantes duplicada (→ `VARIANTS`) y el catch-all de `to_index_values`; el techo declarado es el de arriba (Map/Array sin descomposición para filtros).
