---
title: snapshot_restore ya revierte el backend KV — el límite data/-only solo aplica a snapshots legacy
kind: task
description: "La fila afirmaba que el restore no devuelve el backend KV y que deletes/supersessions post-snapshot sobreviven. Medido contra HEAD: el restore completo (snapshot.format + backend.manifest) restaura data/ y backend/ con staging y rollback; el límite queda solo para snapshots legacy, y se certifica en la capa vanta-memory."
id: FIND-287
status: completed
plan: docs/dev/plans/2026-12-04-correcciones-lote.md
---

# FIND-287 — el restore data/-only ya no es el contrato

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vanta-memory -E 'binary(backup_snapshot)' --build-jobs 4` → **5/5** incluyendo el test nuevo `complete_snapshot_restore_rolls_back_post_snapshot_deletes_and_supersessions` (HEAD ya revertía delete + supersession)
- **Contrato:** mismo comando: 5/5 ✅ (4 pre-existentes + 1 nuevo); la fila pedía «restaurar `<snap>/backend/` o declarar el límite» — se declara y se certifica
- **Origen:** Backlog `FIND-287` (MEMG-13, Task 41 · Step 2 2026-10-05)
- **SDP:** base-only (Rust core/memory) + `systematic-debugging`, `test-driven-development`, `incremental-implementation`

## Premisa verificada contra HEAD

| Afirmación de la fila | Medición en HEAD | Veredicto |
|---|---|---|
| «`snapshot_restore` solo mirror de `<snap>/data`» | `src/storage/engine/mod.rs:1800-1831` → `snapshot_restore_with_backend` → `snapshot_restore_inner`; `validate_snapshot` (`:1359-1443`) lee `snapshot.format` + `backend.manifest` y devuelve `Option<SnapshotBackendKind>` | **refutada** |
| «create captura `<snap>/backend/` pero restore NO lo devuelve» | `restore_locked` restaura `data/` + `backend/` con staging `{data,backend}.pre_restore_*` y rollback (certificado por `tests/core/snapshot_certification.rs:2854-2918` y `:2941`) | **refutada** |
| «un DELETE/Supersession post-snapshot sobrevive» | Canary `restore_does_not_roll_back_post_snapshot_deletes` **borra los dos marcadores** para forzar la rama legacy (`vanta-memory/tests/backup_snapshot.rs:152-200`, con el assert de `superseded_by` en `:194-199`): el límite sobrevive solo ahí | **parcial — solo legacy** |
| «Contrato certificado solo cubre pre-snapshot back + post-snapshot add gone» | El core certifica backend state; la capa `vanta-memory` no tenía pin para delete/supersession → hueco de certificación, no de código | **confirmada (en la capa memory)** |

Conclusión: el defecto de comportamiento murió con el restore backend-aware
(FIND-319/FIND-651). Lo que quedaba vivo era el **enunciado** (el canary seguía
diciendo «intentionally left in place») y la falta de un pin en la capa
`vanta-memory`, que es el consumidor real.

## Spec

| Decisión | Valor | Justificación |
|---|---|---|
| ¿Cambiar el core? | **No** | `src/` es de otro carril y el comportamiento ya es el correcto (verificado) |
| ¿Rama legacy? | se conserva, declarada | Sin marcadores no hay inventario que validar: restaurar `backend/` a ciegas mezclaría backends. El warning `restoring data only` ya lo dice (`src/storage/engine/mod.rs:1394`) |
| Certificación | test nuevo en `vanta-memory/tests/backup_snapshot.rs` | El consumidor es la capa memory; el core ya tiene sus 2 tests de backend state |
| ¿Gate D (durabilidad)? | no disparado | No se toca formato on-disk ni el ADR de snapshot: solo se certifica lo existente |

## Impacto mapeado (Regla 0)

- **Leídos completos:** `vanta-memory/tests/backup_snapshot.rs` (186 L),
  `vanta-memory/src/utils/backup.rs` (122 L), `src/storage/engine/mod.rs:1180-1900`
  (`validate_snapshot`, `snapshot_restore*`, `restore_locked` doc),
  `src/sdk/builder.rs:486-503`.
- **Referencias entrantes:** `restore_snapshot` → `vanta-memory/src/utils/backup.rs`
  (único wrapper); `Embedded::restore_from*` → `vanta-memory`, `vantadb-mcp`,
  `src/bin`. Ninguna usa la rama legacy desde producción.
- **Veredicto:** cambio aditivo en **tests** de `vanta-memory`. Cero código de
  producción, cero API.

## Steps

- [x] DISCOVERY: premisa contra HEAD (`validate_snapshot`/`restore_locked`/builder) — refutada para snapshots completos
- [x] RED-equivalente: el test nuevo documenta el contrato cerrado; **pasa en HEAD** (es la medición de la refutación, no un fix)
- [x] VERIFY: `binary(backup_snapshot)` 5/5 · `cargo check -p vanta-memory` OK
- [x] Review P2-01 (`vanta-review`, contexto fresco)
- [x] Cierre: task file (sin commit: H-03)

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (contexto fresco, P2-01).
- **Enfoque:** re-medición de la premisa, lectura del restore backend-aware
  (`restore_locked`) y red-team del test nuevo (¿pin real o tautología?).
- **Cómo se probó:** `cargo nextest run --profile audit -p vanta-memory -E 'binary(backup_snapshot)' --build-jobs 4` → **5/5**; `nextest list` confirma que el
  test nuevo corre; restore verificado en `src/storage/engine/mod.rs:2104-2151`
  (staging + copia de backend) y la rama legacy como única en
  `validate_snapshot:1382-1441`.
- **Veredicto:** ✅ **APPROVE**. El pin es diferencial, no tautológico: el canary
  legacy del mismo archivo (`:152-200`) corre la misma secuencia de mutaciones y
  asserta lo contrario (`[beta]`, `superseded_by == Some("m3")`); ambos pasan.
- **Premisa (H-07):** refutada con medición propia; la `Medición:` del task file
  reproduce 5/5.
- **Gate D:** no disparado — el changeset es 1 test + el task file; sin formato
  on-disk ni ADR afectado (`ADR-0014` no fija el alcance del restore).
- **Lows aplicados:** línea del warning (`:1394`), rango del canary (`:152-200`,
  assert en `:194-199`),
  builder (`:486-503`), doc del test apunta a `restore_locked` y el nombre ahora
  incluye supersessions, y se declara la salida para snapshots pre-upgrade.
- **Ronda 2 — 🔴 changes-required** (3 citas desactualizadas por el propio fix:
  nombre del test, rango del canary y esta línea pre-escrita) → corregidas;
  veredicto final ✅ **APPROVE** (ronda 3: medición 5/5 reproducida por el
  revisor y citas `:15/:24/:26/:73/:79-81` verificadas contra el árbol).
- **No verificado por el revisor:** suite core `tests/core/snapshot_certification.rs`
  (leyó los tests, no los ejecutó); clippy/fmt (implícito en la compilación del
  binario de test); OCR review no corrido.
- **Backlog:** la fila `FIND-287` sigue en `docs/dev/Backlog.md:215` con el
  enunciado refutado — la remoción es del orquestador al cerrar la wave
  (`docs/dev/Backlog.md` está fuera de esta zona). **No marcarlo como hecho sin
  esa remoción.**

## Deuda / fuera de alcance

- La rama legacy (snapshot sin marcadores) no revierte backend por diseño; está
  declarada en `src/storage/engine/mod.rs:1787` (doc de `snapshot_restore`) y en
  `vanta-memory/src/utils/backup.rs:22-24`. Salida para un usuario con un
  snapshot pre-upgrade: tomar un snapshot nuevo en HEAD escribe ambos marcadores
  y ese sí restaura backend. Si el owner quiere migrar la rama legacy, es
  decisión de durabilidad (Gate D) y de otro carril (`src/`).
- `docs/api/EMBEDDED_SDK.md` ya describe el restore completo; no se tocó (zona docs).
