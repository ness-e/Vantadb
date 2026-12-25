---
title: "FIND-498: el AEAD del WAL vive dentro del lock del escritor (desviación del ADR-0057 D5)"
kind: task
status: completed
description: "Premisa CONFIRMADA (el AEAD se sella bajo el mutex del shard: wal_sharded.append -> shards[idx].lock().append -> crypto.frame). Se adopta la opción (a) de la fila: dejarlo y medir. W7: +0,18 us/registro al tamaño del bench (hasta +0,71 con 24 B); el 0,05% frente a 1,36 ms es COTA de orden, no cifra publicada. Medición escrita junto al código."
---

# FIND-498: el AEAD del WAL queda dentro del lock del escritor

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-498`, core · Media · 1d)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-498` (auditoría profunda v0.9.0; "confirmado abierto tras W6")
- **Esfuerzo:** 🟡 1 d · **Prioridad:** 🟡 Media
- **Tipo:** decisión de diseño + medición (la fila admite (a) dejarlo y medir)
- **Creado / cerrado:** 2026-12-05
- **Estado:** ✅ COMPLETED
- **Medición:** `rg -n 'shards\[idx\]\.lock\(\)\.append' src/wal_sharded.rs` → 1 hit (`:533`); `rg -n 'crypto\.frame\(' src/wal.rs` → 2 hits (`:979`, `:1091`), ambos dentro del mutex. Coste medido (W7, `docs/dev/reviews/2026-10-21-w7-cifrado-coste.md` §3.3): frame cifrado completo **+0,18 µs/registro** al tamaño del bench (949 → 1124 ns/registro) y hasta **+0,71 µs** con un registro de 24 B; baseline sin cifrar con fsync **1,3597 ms/registro** (la celda cifrada está marcada **no publicable**). Sin claim nuevo de rendimiento: no se optimizó nada (Regla 9).
- **Dep:** `FIND-586` (mete la identidad del fichero en el AAD y **habilita** sacar el AEAD del lock).

## Premisa (CONFIRMADA)

`src/wal_sharded.rs:531-534`:

```rust
pub fn append(&self, record: &WalRecord) -> Result<()> {
    self.shards[idx].lock().append(record)
}
```

y `WalWriter::append` (`src/wal.rs:961`) construye el frame cifrado con `crypto.frame(...)` (`:979`) — es decir, el AEAD se sella **mientras el shard está bloqueado**, en contra de lo que pedía el ADR-0057 D5 ("cifrar antes del mutex del shard"). La razón está documentada en `src/wal.rs:416-420`: el `slot` del AAD es el ordinal del frame dentro de su fichero, que solo se conoce bajo el lock.

## Decisión adoptada: opción (a) de la fila — dejarlo y medir

La fila ofrecía (a) dejarlo y medir el impacto, o (b) cambiar el `slot` a algo calculable fuera del lock. Se adopta **(a)**, y el motivo es lo medido, no una preferencia:

| Qué | Número | Fuente |
|---|---|---|
| Frame cifrado completo (AEAD + CRC32C + SHA-256 de la cadena sobre el ciphertext) | **+0,18 µs/registro** al tamaño del bench; hasta **+0,71 µs** con un registro de 24 B (peor caso: el AEAD no amortiza) | W7 §3.3 (`docs/dev/reviews/2026-10-21-w7-cifrado-coste.md:291-299`), tabla `:215` (949 → 1124 ns/registro) |
| fsync por registro (`SyncMode::Always`), **variante sin cifrar** | **1,3597 ms/registro** | W7 `:216`; la celda cifrada está marcada **no publicable** por ruido de E/S (`:301-312`) |
| Cota de orden de magnitud del peor AEAD sobre la sección crítica con fsync | **0,71 µs / 1360 µs ≈ 0,05 %** | aritmética sobre las dos filas anteriores — **cota**, no cifra publicada |

Con eso, la afirmación de la fila —*"acota el paralelismo de escritura del WAL (el hot path de la duración)"*— **no se sostiene a la escala del camino de durabilidad**: lo que domina el lock es el `FlushFileBuffers`, y lo que lo engorda es el frame creciendo 32 → 124 B (4x por nonce+tag+CRC+SHA), no el sello. En el camino bufferizado el AEAD sí pesa (+0,18 µs sobre 949 ns), pero ese camino no tiene fsync y su techo lo pone el `BufWriter`. El 0,05 % es una **cota de orden** (el delta cifrado del camino con fsync no es publicable en W7), no un número de referencia.

Se escribió la medición **junto al código** (`src/wal.rs:421-438`) para que la próxima persona que lea la desviación del D5 no tenga que redescubrirla ni volver a discutirla.

## Contrato de verificación

```
cargo fmt --check                                              # 0
cargo clippy -p vantadb --all-targets -- -D warnings            # 0
cargo nextest run --profile audit -p vantadb --features encryption --build-jobs 4 \
  -E 'test(vfile) or test(encrypted) or test(wal)'              # 216/216 (sin regresión)
```

**Invariante que no se puede romper:** el `slot` sigue siendo el ordinal intra-fichero y el frame sigue atado a su sitio (`FIND-586`/`FIND-497`); este cambio es de documentación + decisión, no toca el formato ni el camino de escritura.

## Gate D — evaluado, no disparado

No se cambia el `slot` ni el orden lock/cifrado: el código queda igual. La decisión (a) está explícitamente permitida por la fila.

## Deuda declarada

- **Falta el número que la fila pedía al pie de la letra:** "escrituras concurrentes que se pierde, medido". No existe un bench de concurrencia por shard (N hilos × 1 shard vs N shards); crearlo es un bench nuevo, no una corrección de este lote. Lo medido (µs/frame y su cota sobre el fsync) acota el techo del beneficio: mover el sello fuera del lock no puede recuperar más que esa cota en el camino durable.
- **Opción (b) sigue abierta** y es más barata ahora que `FIND-586` metió la identidad del fichero en el AAD: el `slot` podría pasar a ser el contador del nonce (único por artefacto y calculable fuera del lock) sin perder la ligadura al fichero. Requiere su propio benchmark antes/después (Regla 9) — no se hace a ciegas.
- **No retirar la fila del Backlog con este cierre:** `docs/dev/Backlog.md:403` sigue `🆕 Pendiente` y la fila pide un número que no existe. La decisión (a) está tomada y medida; el número de concurrencia queda como fila propia si el owner lo quiere. `Backlog.md` está congelado para este grupo (un solo escritor: el orquestador).

## Review

### P2-01 (contexto fresco, `vanta-review`) — pendiente de veredicto

Pendiente de veredicto (no registrado en este archivo).
