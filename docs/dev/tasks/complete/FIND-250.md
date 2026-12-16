---
title: "FIND-250: el TTL purga registros en cuarentena y el re-put los resucita sin estado"
kind: task
status: completed
description: "ADR-046 §D5 (I2/I3): la cuarentena es sticky, solo T2/T4 salen. El TTL purgaba registros cuarentenados (`purge_expired`) y el purge-on-write de `put` los borraba antes de reinsertar, creando una version sin cuarentena. Ambos caminos de purga saltan los cuarentenados: el sweep los deja en storage y el re-put reutiliza el registro previo, conservando el estado. Tests de regresion incluidos."
---

# FIND-250: el TTL purga registros en cuarentena y el re-put los resucita sin estado

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-250`, core · Media · 1d)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-250` (detectado por review P2-01 de DUR-03, 2026-10-04)
- **Esfuerzo:** 🟡 1 d
- **Prioridad:** 🟡 Media
- **Tipo:** bug-fix (interacción TTL ↔ cuarentena; sin cambio de API pública)
- **Creado:** 2026-12-05T00:00
- **last-synced:** 2026-12-05T00:00
- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb -E "test(quarantine) or test(ttl) or test(purge)" --build-jobs 4` → **antes del fix 2/67 en rojo** (los dos tests nuevos; 65 verdes: el defecto lo fijaba `tests/quarantine_containment.rs:740`) → **después 72/72 passed** (+5 tests de las rondas 2 y 3 de review) · `campaign_verify_cmd` exit 0 (nextest, fmt `-p vantadb`, clippy `-D warnings`). La fila del plan no afirma ningún número: `Medición` = no-aplica.
- **Incógnitas (uphill):** 0
- **Pendientes (downhill):** 1 — el techo de crecimiento de cuarentenados permanentes (ver §Deuda); no requiere código en esta tarea.

## Hipótesis (CONFIRMADA — el purge no consulta la cuarentena)

- `src/sdk/api/memory.rs:3081-3167` (`purge_expired`): el scan selecciona candidatos por `expires_at_ms <= now` desde el índice escalar (`:3081`) y materializa cada uno con `now > expires` (`:3109`) **sin leer `FIELD_QUARANTINED_AT_MS`** → el sweeper borra el nodo cuarentenado y toda su indexación (`:3215-3259`).
- `src/sdk/api/memory.rs:791-824` (`purge_expired_record_locked`, el purge-on-write que usa `put`/`put_batch`/`put_record_exact`): tras confirmar la key, ejecuta `engine.delete(node_id, "ttl_rewrite")` (`:819`) sin mirar `current.quarantined_at_ms`.
- `src/sdk/api/memory.rs:659-756` (`resolve_existing_for_write*`): un registro expirado se resuelve **purgándolo**, así que el `put` que sigue no recibe `previous` → no hay de dónde transferir el estado sticky y nace una versión 1 sin cuarentena.

**El ADR ya define el comportamiento correcto** (no es una decisión nueva): ADR-0046 §D5 — *"Sticky (I2): un `put` sobre una key cuarentenada conserva el estado. Solo T2 (`quarantine_promote`) o T4 (`quarantine_reject`) salen"*, *"Ortogonal a `superseded_by` y `expires_at_ms` (I3)"*, e *"I1: ni TTL ni deadline promueven"*; D5d fija `keep` como default de expiración y `purge` como opt-in explícito del operador (no implementado). La tarea **alinea el código al ADR** con la opción (a) del Backlog: excluir los cuarentenados de ambos caminos de purga.

## Blast Radius (quién purga / quién entra en cuarentena)

| Camino | Entradas | Efecto del fix |
|---|---|---|
| `purge_expired` (sweeper periódico) | cualquiera con `expires_at_ms` vencido | salta los cuarentenados (`FIELD_QUARANTINED_AT_MS > 0`) |
| `purge_expired_record*` (purge-on-write) | `put` (`insert_one_internal:1228`), `put_batch` (`:1650`), `put_record_exact` (`:2443`), `merge` (`:2633` vía read-guard) | devuelve el registro cuarentenado como `previous`; el write ya transfiere los 4 campos (I2) |
| `quarantine_promote` (T2) / `quarantine_reject` (T4) | operador/SDK | resuelven con `get_including_expired`: son la salida alcanzable de un cuarentenado vencido (T2 lo devuelve al TTL; T4 lo borra) |
| `enter_quarantine` | `quarantine_apply` (`:2946`), export/import | sin cambio: no toca `expires_at_ms` |

`purge_expired_record` solo tiene 1 caller interno (`resolve_existing_for_write`); `purge_expired` es público (`Embedded::purge_expired`). Ningún símbolo nuevo, ninguna firma pública cambia → no dispara Gate D.

## Impacto mapeado (Regla 0)

- **Archivos leídos (rangos completos):**
  - `src/sdk/api/memory.rs` (4790 L) — `enter_quarantine` (263-287), `existing_quarantine_fields` (289-325), `materialize_confidence`/`validate_derivation_chain` (443-620), `resolve_existing_for_write` (636-716), `resolve_existing_for_write_locked` (718-756), `purge_expired_record`/`_locked` (758-824), `insert_one_internal` (1204-1391), `put_batch_inner` Stage A (1560-1720), `put_record_exact` (2400-2521), `merge_record_inner` (2620-2675), `purge_expired` (3043-3330), tests de purge (4226-4478)
  - `src/sdk/serialization/mod.rs` — `record_from_node` (527), `memory_record_from_node_include_expired` (537-542), `memory_record_from_node_inner` (570-699, incluido el lazy-TTL `:647-658` y los 4 campos de cuarentena `:633-636`)
  - `src/sdk/types/record.rs` — `MemoryRecord`/`Default` (324-430, `confidence = D_a`)
  - `docs/dev/architecture/adr/ADR-0046-schema-v2-migracion-unica.md` §D5/D5d (291-327)
  - `.opencode/rules/durability.md`, `.opencode/rules/api-contract.md`, `.opencode/references/clean-code-clean-architecture.md` Apéndice V
- **Referencias hacia dentro (quién usa lo que se toca):** `purge_expired_record` ← `resolve_existing_for_write`; `purge_expired_record_locked` ← `resolve_existing_for_write_locked` (3 writers + batch); `purge_expired` ← API pública/SDK + sweeper. Tests existentes de FIND-245/FIND-251 (4226-4478) ejercitan el sweep y el seam `PURGE_INTERLEAVE`.
- **Referencias hacia fuera:** `engine.scalar_lookup_int_le`, `engine.get_from_partition`, `engine.delete`, `replace_derived_indexes`, `derived_delete_ops`/`sparse_delete_ops`/`text_index::*` (todo dentro del crate; sin cambio).
- **Veredicto:** cambio localizado en 2 funciones de purga + 2 resolvers del mismo fichero. FIND-245 (delete condicional por digest) se preserva: el skip por cuarentena ocurre **antes** de armar `to_delete`, así que el digest/no-drift de stats queda intacto.

## Decisión de diseño

Opción (a) del Backlog — **excluir los cuarentenados del purge**, no limpiar `expires_at_ms` al entrar:
- Limpiar el expiry al entrar destruiría el TTL para siempre (tras T2 el registro quedaría inmortal) y obligaría a tocar 4 caminos de entrada (put, batch, import, quarantine_apply).
- Excluir en la purga conserva el deadline: al hacer T2, el registro vence de nuevo y el siguiente sweep lo purga. Un único punto por mecanismo de purga.

**Cierre del bucle (review r1):** un cuarentenado vencido quedaba retenido sin salida porque T2/T4 resolvían con `get()` (lazy TTL lo ocultaba). `quarantine_promote`/`quarantine_reject` ahora resuelven con `get_including_expired` y T4 borra el vencido con las primitivas de `delete_inner`; el techo de crecimiento es alcanzable y la retención, explícita.

## Steps
1. ✅ RED — 2 tests que fallan hoy: sweep deja al cuarentenado y purga al resto; re-put tras expirar conserva estado y versión.
2. ✅ GREEN — skip por `FIELD_QUARANTINED_AT_MS` en `purge_expired`; `purge_expired_record_locked` devuelve el registro cuarentenado; ambos resolvers lo tratan como `previous`.
3. ✅ Cierre de salidas (review r1/r2) — `get_including_expired` + T2/T4 alcanzan vencidos; T4 re-resuelve **bajo** `purge_lock` (el cleanup usa el registro realmente almacenado); predicado `Some(0)` alineado con el read path; 5 tests nuevos (T2, T4, `Some(0)`, `merge_record`, carrera `put`↔T4).
4. ✅ VERIFY — focused nextest 71/71 + `test(merge)` 31/31 + `cargo check`/`clippy`/`fmt` + `campaign_verify_cmd`.
5. ✅ Review P2-01 (`vanta-review`, adversarial: el diff toca `src/sdk/**`): ronda 1 CHANGES-REQUIRED (5 hallazgos, 1 bloqueante) → corregidos → ronda 2 (ver §Review).

## Verificación

```
cargo nextest run --profile audit -p vantadb -E 'test(quarantine) or test(ttl) or test(purge)' --build-jobs 4
cargo check -p vantadb
cargo clippy -p vantadb --all-targets -- -D warnings
cargo fmt --check
```

Resultados (2026-12-05):
- **nextest focus**: `72 tests run: 72 passed, 3059 skipped` — incluye los 7 tests nuevos y `tests/quarantine_containment.rs` completo (rondas 2 y 3 de review: T2/T4 sobre vencidos, `Some(0)`, `merge_record` y la carrera `put`↔T4 con seam `QUARANTINE_REJECT_INTERLEAVE`).
- **nextest merge**: `-E 'test(merge)'` → 31/31 passed (tras el cambio del resolver read-guard).
- **RED → GREEN (carrera T4)**: el test de la carrera fallaba con `Validation { field: "stats", reason: "text index df would go negative" }` (snapshot viejo) y pasa tras re-resolver bajo `purge_lock`.
- **RED → GREEN**: antes del fix, `purge_expired_keeps_quarantined_record` fallaba con `purged = 2` (purgaba ambos) y `put_after_expiry_keeps_quarantine` con `quarantined_at_ms = None`; tras el fix, ambos verdes.
- **clippy** `-p vantadb --all-targets -- -D warnings`: sin warnings.
- **fmt** `-p vantadb`: limpio (el `cargo fmt --check` del workspace falla por `vanta-memory/**` de otro carril, fuera de esta zona).
- **docs gates**: `check-docs.mjs` sin violaciones para los archivos tocados (la única violación gating del tree es `FIND-509.md`, otro carril); `check-links.mjs` 0 links markdown roto.

Archivos tocados: `src/sdk/api/memory.rs` (2 funciones de purga + 2 resolvers + T2/T4 + helper include-expired + tests), `tests/quarantine_containment.rs` (el test SCH-06 que fijaba el comportamiento viejo), `docs/api/EMBEDDED_SDK.md`, `docs/api/MCP.md`, `docs/api/HTTP_API.md`, `docs/api/TS_SDK.md`, `docs/api/NODE_SDK.md`, `docs/api/PYTHON_SDK.md`, `docs/api/openapi.yaml`, `docs/user/operations/GC_TTL.md`, `docs/dev/tasks/FIND-250.md`.

## Review P2-01
- **Reviewer:** `vanta-review` (contexto distinto al autor; path `src/sdk/**` → tier adversarial).
- **Ronda 1 — CHANGES-REQUIRED** (5 hallazgos): (1) `quarantine_promote`/`_reject` resolvían con `get()` → un cuarentenado vencido quedaba inmortal e irrevisable (bloqueante); (2) sweep usaba `> 0` y el resto `is_some()` → `Some(0)` inconsistente; (3) rama read-guard de `resolve_existing_for_write` sin test; (4)/(5) docs y estado prematuro.
- **Ronda 2 — CHANGES-REQUIRED** (1 required): T4 sobre vencidos resolvía **antes** de tomar `purge_lock` y limpiaba índices con un snapshot que un `put`/`merge` concurrente podía haber reemplazado (drift de text/sparse stats); opcionales: duplicación de `delete_inner`, `delete` sobre vencidos, carrera state-only de T2.
- **Ronda 3 — APPROVE** (re-verificación mecánica del reviewer: 72/72 + 31/31 + fmt + clippy + `cargo check --lib` sin `cfg(test)`): confirmó que la ventana se cierra por completo (incluye version-history), el seam no filtra a release y el test de la carrera es determinista y falla sin el fix.
- **Residuo declarado (no bloqueante):** si el registro pasa de vivo→vencido entre el primer resolve y el guard, T4 toma la rama `else` una vez y devuelve `Ok(false)` (reintentable, sin drift). Unificar ambas ramas bajo un solo guard lo cerraría; no se hace para mantener el diff mínimo.

## Deuda
- **Crecimiento sin techo:** un registro cuarentenado ya no lo purga el TTL por diseño (ADR-046 §D5d: `keep`). El techo es humano y alcanzable incluso con el deadline vencido: T4 `quarantine_reject` (borra) o T2 `quarantine_promote` (vuelve a someterlo al TTL) resuelven con `memory_record_from_node_include_expired` (review r1, hallazgo #1). La señal `quarantine_overdue` (deadline de 30 d, D5d) todavía no se emite como métrica — queda fuera de esta tarea; si el owner quiere un purge automático de cuarentenados vencidos, debe ser el `purge` explícito de D5d con su propia fila `FIND-*`.
- Un registro cuarentenado y vencido sigue oculto en lecturas (`lazy TTL`, `serialization/mod.rs:647-658`) hasta T2/T4 o un re-put: es la semántica del TTL, no del estado de cuarentena.
- **Pre-existente, no introducido:** `quarantine_promote` resuelve bajo `supersede_lock` e inserta sin `purge_lock` — un `put` concurrente puede perder el update (misma clase que documenta FIND-245 para los state-only writers, ahora también alcanzable con un registro vencido). Si se prioriza, va como fila `FIND-*` propia (guard de generación para T2), no en esta tarea.
