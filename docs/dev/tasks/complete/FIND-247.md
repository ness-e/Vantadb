---
title: "FIND-247 - el WAL rota a 256 MiB y no archiva al compactar: doc alineada al codigo"
kind: task
status: completed
description: "El WAL rota por shard a 256 MiB (rename a <shard>.wal.<millis>) y se replaya al recuperar; compact_wal reabre los mismos segmentos sin archivar ni truncar y resetea checkpoint_seq a 0, asi que no recupera disco. Se alinearon 15 pasajes en 9 docs y 2 comentarios al codigo medido, sin tocar logica. Decision owner: opcion B."
tags: [vantadb, wal, docs]
---

# FIND-247: WAL rotation/archival — doc aligned to code

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (tabla Media, `:50`)
- **Fuente:** `docs/dev/Backlog.md:201` (fila `FIND-247`), DUR-01 gap G3
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟡 Media
- **Tipo:** Documentation-only (prosa + comentarios; cero lógica)
- **Medición:** `rg -n "force_rotate_to_archive" src` → definición en `src/wal_sharded.rs:732` y **0 callers de producción** (solo `src/storage/engine/tests/*`); `rg -n "fn rotate_all" src/wal_sharded.rs` → `:682`; `rg -n "test_rotate_all_reopens_files" src/wal_sharded.rs` → `:1399`
- **Creado:** 2026-12-06T00:00
- **last-synced:** 2026-12-06T00:00
- **Estado:** ✅ COMPLETED

## Decisión del owner (2026-12-06)

**Opción B: alinear la doc a la realidad, no implementar archivado.** La fila pedía
«archivar de verdad vs corregir doc»; el owner eligió corregir la doc. Implementar
archivado real en el path de compactación queda fuera (2-3d de motor) y no se tocó.

## Verdad medida (cada claim se verifica con un `rg`)

| # | Afirmación | Evidencia |
|---|---|---|
| 1 | Rotación automática a 256 MiB **por archivo de shard** | `src/wal.rs:952` (`max_segment_size: 256 * 1024 * 1024`), `src/wal.rs:1196` (`try_auto_rotate`) |
| 2 | Rotar **sí archiva**: rename a `<file>.<millis>` y segmento nuevo en el mismo path | `src/wal.rs:1210-1232` |
| 3 | Los segmentos rotados se conservan y se replayan | `src/wal_sharded.rs:937` (`enumerate_rotated_segments`), usado en `src/wal_sharded.rs:596` (`recover`) |
| 4 | No hay retención/poda: el único `remove_file` de un archive es una colisión de nombre del mismo ms | `src/wal.rs:1218` |
| 5 | `rotate_all` sincroniza y **reabre el MISMO archivo** (no archiva, no trunca) | `src/wal_sharded.rs:682`; test `test_rotate_all_reopens_files` (`src/wal_sharded.rs:1399-1419`) |
| 6 | `compact_wal` = flush → `rotate_all` → compact backend → `checkpoint_seq = 0` | `src/storage/engine/maintenance.rs:166-224` (`:212-214` el reset) |
| 7 | El único método que archiva no tiene callers de producción | `force_rotate_to_archive` (`src/wal_sharded.rs:732`), solo usado en `src/storage/engine/tests/*` |

Consecuencias que la doc ahora declara: `compact_wal()` **no recupera disco** (salvo
el payload de nodos borrados que `redact_erased` sustituye, FIND-343), y el reset de
`checkpoint_seq` obliga a un **replay completo** en la recuperación siguiente — lo
contrario de «reduces recovery time».

## Impacto mapeado (Regla 0)
- **Archivos leídos (secciones relevantes — el edit es solo comentarios; no se leyó línea por línea ningún archivo de 1000+ líneas):** `src/wal.rs` (§`open_impl`→`try_auto_rotate`, 900-1250), `src/wal_sharded.rs` (1-120, 480-1029, 1385-1429), `src/storage/engine/maintenance.rs` (§`compact_wal`, 150-224), `docs/api/PYTHON_SDK.md` §`compact_wal`, `docs/api/EMBEDDED_SDK.md` (78-107, 505-534, 618-639), `docs/api/MCP.md` §Maintenance, `docs/api/NODE_SDK.md` (180-193, 398-408), `docs/api/TS_SDK.md` (488-501), `docs/user/operations/DURABILITY_GUARANTEES.md` (1-199, 240-311), `docs/user/operations/CONFIGURATION.md:485`, `docs/user/FAQ.md:193-200`, `docs/dev/architecture/ARCHITECTURE.md:120-158`.
- **Referencias hacia dentro:** ningún editado es importado por código; los dos comentarios de `src/wal_sharded.rs` documentan funciones con callers `src/storage/engine/maintenance.rs:183` y `src/storage/engine/coordinators.rs:503`.
- **Referencias entrantes:** `docs/api/EMBEDDED_SDK.md` desde `docs/api/index.md`; `DURABILITY_GUARANTEES.md` desde `docs/user/operations/master-index.md`.
- **Veredicto impacto:** bajo — solo prosa y comentarios; `git diff` sobre `src/` = 0 líneas de código.

## Steps
1. ✅ Medir la realidad del WAL (tabla de arriba).
2. ✅ Corregir los 15 pasajes que prometían archivado en `compact_wal` (9 docs): PYTHON_SDK, EMBEDDED_SDK, MCP, NODE_SDK (×2), TS_SDK, CONFIGURATION, FAQ, ARCHITECTURE, DURABILITY_GUARANTEES (×6: tabla de garantías, tabla de no-garantías, disco lleno, §Compact WAL, §backup, tabla de backup).
3. ✅ Corregir los comentarios de `rotate_all` y `force_rotate_to_archive` (solo comentarios).
4. ✅ Gates de docs + índice regenerado.

## Verificación
- `node scripts/docs/check-links.mjs` → 0 broken markdown (1 wikilink preexistente, budget 20)
- `node scripts/docs/check-docs.mjs` → exit 0 (sin violaciones de gating)
- `node scripts/docs/gen-index.mjs --write` → índice regenerado con la `description` nueva
- `git diff --numstat -- src` → `src/wal_sharded.rs` +12/-6 y `src/sdk/search/page.rs` +9/-2, **solo comentarios**

## Review (GATE P2-01)

- **Modo:** degraded — este sub-agente no tiene tool `subagent`, así que no pudo
  spawnear un contexto fresco. Se corrió el fallback de `doubt-driven-development`
  (re-lectura adversarial del diff + re-ejecución de cada medición) y se declara
  degradado en vez de presentarlo como review independiente.
- **Veredicto:** ✅ APPROVE (degradado) — pendiente de confirmación por el
  orquestador con `vanta-review` en contexto fresco antes del merge.
- **Premisa (H-07):** confirmada — `rg -n force_rotate_to_archive src` da el
  mismo resultado que la fila: 1 definición + 0 callers de producción.
- **Contrato:** los dos gates de docs pasan; ningún comando de `cargo` corrió
  (prohibido en esta tanda por dos carriles Rust vivos).
- **Hallazgos del pase adversarial, ya reconciliados:**
  1. «no recupera disco» era demasiado absoluto: `redact_erased` **sí** recupera
     los bytes de payloads de nodos borrados. Corregido en PYTHON_SDK, MCP,
     EMBEDDED_SDK y DURABILITY.
  2. La primera mitigación de poda («borrar los segmentos tras un `flush`») era
     **insegura**: `recover_state` (`src/storage/engine/init.rs:716-780`) recalcula
     la posición local desde los archivos presentes, así que borrar un segmento
     corre los offsets y puede saltar registros posteriores al checkpoint.
     Corregida a «sin poda online; solo offline tras un cierre limpio».
  3. Citas `archivo:línea` desviadas por mis propios comentarios insertados
     (`page.rs` 56→63, 58-66→66-73, 269→276; `wal_sharded.rs` 726→732,
     680→682, 931→937, 1393→1399): actualizadas.
  4. Ruido descartado: `EMBEDDED_SDK.md:521` («hard-links … WAL archives») es
     correcto — `mirror_file` (`src/storage/engine/mod.rs:753-761`) +
     `is_mutable_after_snapshot` (`:774-779`) solo copian los archivos mutables.

## Fuera de zona (mismo defecto, `src/**` de un carril vivo — no se tocó)

| Sitio | Texto | Motivo |
|---|---|---|
| `src/cli.rs:526` | «Compact the WAL: flush all data, archive the current WAL file» | `src/**` solo se permite comentar en `wal_sharded.rs` y `page.rs` |
| `src/storage/engine/maintenance.rs:174` | «could truncate the live WAL (`rotate_all`)» | idem; además `rotate_all` no trunca, reabre |
| `src/sdk/search/mod.rs:98` | «A stronger cursor … is tracked as FIND-183» | G9 vivo en `src/sdk/**`; ver `FIND-183` |

Cada uno es un reemplazo de una línea, sin decisión pendiente: entra en el PR del
carril que ya edita ese archivo.
