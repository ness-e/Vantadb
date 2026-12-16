---
title: "FIND-270: el README del WASM prometía un WAL que el navegador no tiene"
kind: task
status: completed
description: "El cliente WASM abre siempre BackendKind::InMemory y el motor no instala WAL writer; el worker solo hace Append/Read/Write sobre OPFS. Sustituido el claim de «durable WAL» por la formulación medida: escritura atómica temp+rename con pie CRC-32 y append serializado por Web Lock."
---

# FIND-270: durabilidad en el navegador, sin WAL

## Metadata

- **Fuente:** `docs/dev/Backlog.md` → `FIND-270` (plan `2026-12-04-correcciones-lote.md`, § core)
- **Esfuerzo:** 🟢 1 h
- **Tipo:** README de crate (doc pública) — sin código
- **Creado:** 2026-12-05
- **Estado:** ✅ COMPLETED
- **Medición:** `rg -n -i 'wal' vantadb-wasm/README.md` → antes 2 claims falsos de WAL en browser (`:18` «persistence (OPFS/WAL/fjall)», `:266` «OPFS worker logs writes through a WAL before flushing»); después **0 claims**: `:19` dice `no WAL` con puntero a §3, `:236-253` declara el mecanismo real. `rg -n -i 'wal' vantadb-wasm/src/worker.rs` → **0** (el worker solo mueve `Init/Read/Write/Append/Delete`).
- **Archivo tocado:** `vantadb-wasm/README.md` (exclusivo de este carril)
- **SDP:** `documentation-skill`. Sin código nuevo, no aplican TDD ni performance.

## Impacto mapeado (Regla 0)

- **Leído completo:** `vantadb-wasm/README.md` (330 líneas), `vantadb-wasm/src/worker.rs` (406), `vantadb-wasm/src/opfs.rs` §`write_file`/`read_file`/`append_file` (403-545), `vantadb-wasm/src/lib.rs` §`build_config`/`connect_persistent`/`connect_worker`, `src/storage/engine/init.rs:117-155` (solo lectura: `src/**` está tomado por dos carriles), `src/storage/engine/maintenance.rs` §`compact_wal` (solo lectura).
- **Referencias hacia dentro:** `pkg/README.md` y el `description` de npm se copian de este fichero en build (`wasm-pack`), y el README raíz enlaza al del crate. Editar el trackeado es la vía; `pkg/` es generado e ignoto.
- **Referencias hacia fuera:** `docs/user/operations/BENCHMARKS.md` (los números de tamaño/bench que el README cita), `docs/user/QUICKSTART.md`.
- **Veredicto:** cambio contenido a un README; ninguna afirmación numérica nueva (los tamaños del fichero no se tocaron).

## Qué decía y qué hay

| Claim previo | Estado real (medido) |
|---|---|
| «VantaDB ships persistence (OPFS/WAL/fjall)» | El bundle WASM no lleva ni WAL ni fjall: `build_config` fija `BackendKind::InMemory` (`vantadb-wasm/src/lib.rs:134`) y el motor deja `wal_writer = None` para ese backend (`src/storage/engine/init.rs:150`) |
| «OPFS worker logs writes through a WAL before flushing» | El worker no tiene WAL (`rg -i wal src/worker.rs` → 0). Escribe por `append_file`, que es read-modify-write bajo Web Lock y reescribe el fichero entero por append (el propio `opfs.rs` marca un «streaming WAL layout» como futuro) |

La durabilidad real son tres mecanismos, y ahora están escritos así en §3:

1. `save()` / `enable_auto_save()` — snapshot completo por `write_file`: fichero temporal, rename atómico y pie CRC-32 que `read_file` verifica.
2. `append_file` — read-modify-write bajo el Web Lock por fichero, mismo pie CRC-32.
3. `export` / `import` — JSONL para backup y PITR.

`compact_wal()` sigue en la superficie (paridad con `vantadb-node`) pero con `self.wal == None` el paso de rotación se salta; el README lo dice en vez de dejarlo como promesa implícita.

## Verificación

```bash
rg -n -i 'wal' vantadb-wasm/README.md          # → 7 hits, todos declarando la AUSENCIA o el no-op
rg -n -i 'wal' vantadb-wasm/src/worker.rs      # → 0
node scripts/docs/check-links.mjs              # → 0 broken
node scripts/docs/check-docs.mjs               # → GATING: all clear
```

## Review

Pass adversarial propio: cada frase nueva se contrastó con `build_config`, `init.rs`, `opfs.rs` y `maintenance.rs`; el único claim que se retiró sin reemplazo fue el del worker (no había nada verdadero que poner en su lugar).

- **Hallazgo propio corregido en la ronda:** la primera versión decía «`compact_wal()` is a no-op»; el código hace `flush` + backend compact y **solo** salta la rotación del WAL, así que la frase se ajustó a `self.wal == None → rotation skipped`. También se corrigió la fila 1 del feature gap, que atribuía el worker a `connect_idb`.
- **Veredicto:** APPROVE (2 fixes aplicados).
- **Review P2-01 externo, ronda 1 — APPROVE.** El claim de durabilidad se verificó contra el código (`build_config` → `InMemory`, `wal_writer = None`, worker sin WAL), no solo contra el texto; 0 Blocking/Required.
- **Deuda de proceso:** `vanta-review` como agente distinto no estaba disponible al escribir el task file; el review P2-01 externo llegó después y aprobó sin fixes.
