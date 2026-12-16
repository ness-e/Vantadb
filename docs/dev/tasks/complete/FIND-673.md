---
title: "FIND-673: los números publicados citan binarios de 0.5 a 0.8 y nadie lo dice en la tabla"
kind: task
status: completed
description: "Las tablas de BENCHMARKS.md §2/§10/§15/§16 publicaban corridas de 0.5.0-0.7.0 sin decirlo y §2 se llamaba 'Latest' con la 0.7.0; además decía 'unseeded' cuando el harness ya siembra (FIND-912). §2 re-medido con el binario instalado (0.9.0, mismo equipo) y las tres tablas 0.5.0 marcadas históricas con versión y fecha."
id: FIND-673
type: docs
---

# FIND-673 — refresco de resultados desactualizados (`0.5.0`/`0.7.0`/`0.8.0`, dummy)

- **Prioridad:** 🟡 Media · **Origen:** auditoría 59 benchmarks 2026-11-22 (#07,#39,#40,#46,#49,#50,#54,#58)
- **Creado:** 2026-11-22 · **Medición:** 2026-12-05 · **Arreglo:** 2026-12-05
- **Estado:** ✅ COMPLETED — el contrato era: cada claim tocado queda (a) re-medido con
  comando + fecha, o (b) marcado histórico con versión y fecha. Cero claims sin fuente.
  **No se inventó ningún número nuevo.**

## El defecto medido

La fila pedía una "campaña de refresco". Lo que se puede verificar sin re-correr los
cinco arneses es más estrecho y más concreto: **la versión del binario no viajaba con
el número**. Un lector de §2 leía "Latest Local Run" sobre una corrida de `0.7.0`
mientras el workspace ya iba por `0.10.0`, y §15/§16 publicaban `0.5.0` en una fila de
tabla de entorno que nadie lee antes de citar el p99.

| Claim | Dónde | Versión | Fecha en el doc | Veredicto |
|---|---|---|---|---|
| "Latest Local Run" (§2) | `BENCHMARKS.md:59` | `vantadb-py` 0.7.0 | 2026-09-30 | **mentía el adjetivo**: 0.7.0 no es "latest" con 0.10.0 en el workspace |
| "generated in-process, **unseeded**" (§2) | `BENCHMARKS.md:63` | — | — | **falso desde `68f15efcf`** (FIND-912): el script siembra (`--seed`, default 42) |
| `vantadb-py` 0.8.0 (§7) | `:204` | 0.8.0 | 2026-10-30 | vigente-como-histórico: versión + fecha + comando presentes |
| `0.5.0` (§10) | `:433` | 0.5.0 | 2026-08-30 | histórico declarado en banner; le faltaba la versión en el banner |
| `0.5.0` (§15) | `:1075` | 0.5.0 | 2026-09-07 | **sin banner**: se leía como actual |
| `0.5.0` (§16) | `:1158` | 0.5.0 | 2026-09-07 | **sin banner**: sólo `search_hybrid` re-medido (2026-11-29, FIND-668) |
| `0.7.0` (§19) | `:1613,1656` | 0.7.0 | 2026-09-30 | histórico declarado (fecha en el título de la subsección) |
| `0.7.0` (§23) | `:3238` | 0.7.0 | 2026-09-30 | histórico declarado |
| `0.8.0` (§21) | `:1902` | 0.8.0 | 2026-10-06 (+re-run 2026-10-30) | vigente-como-histórico con entorno completo |
| dummy (§8) | `:245` | n/a | 2026-08-28 | **ya declarado dummy** en el título de la corrida y en cada nota |

## Impacto mapeado (Regla 0)

**Archivos leídos completos:** `docs/user/operations/BENCHMARKS.md` (§1–§8, §10, §15–§19,
§21, §24, §30), `docs/user/COMPARISON.md` (§2), `benchmarks/vantadb_local_bench.py`,
`docs/dev/Backlog.md:635` (fila), `docs/dev/plans/2026-12-04-correcciones-lote.md:121`.

**Referencias entrantes (blast radius):**

| Consumidor | Qué cita | ¿Se toca? |
|---|---|---|
| `docs/user/COMPARISON.md:74` (§2.2) | la tabla §2 **copia byte a byte** los 4 números | **sí** — es la copia canónica, quedó desincronizada si no se actualiza |
| `docs/user/COMPARISON.md:54` | anchor `#latest-local-run--2026-09-30-regenerated-def-06` | **sí** — el anchor cambió de nombre |
| `README.md:526,534,588` | §2 ("single local run 2026-09-30") y `put p50 13.5 ms` | **no** (fuera de zona de escritura) → deuda `FIND` |
| `docs/api/NODE_SDK.md:27` | §15 como bench citable | **no** (fuera de zona) — la nota nueva no invalida el link |
| blogs `docs/user/blog/*.md` | 0.7.0 text-only (§19) | **no** — ya dicen "historical" |

**Referencias salientes:** `benches/canonical_p99.rs` (§Regla 9, no tocado),
`benchmarks/vantadb_local_bench.py` (leído, no modificado — zona de sólo lectura).

**Veredicto:** el cambio es de **provenance**, no de números nuevos: reescribe un título
que mentía, corrige una afirmación factualmente falsa sobre el seeding, y agrega el
banner de versión+fecha a dos tablas `0.5.0`. Sin API pública, sin código.

## Qué se hizo

1. **§2 re-medido** con el binario instalado más nuevo disponible sin `cargo`
   (`vantadb-py` 0.9.0, wheel en `site-packages`; el workspace va por `0.10.0` y
   construir el binding exige `cargo`, vetado en este carril). Mismo equipo que la
   corrida publicada (i5-1235U, 31.78 GB, Win11), mismo comando + `--seed 42`, tres
   formas que sí terminan (300 × 32d, 2 000 × 128d, 5 000 × 128d). La forma canónica
   de 10 000 no se publica porque no terminó: **una corrida sin terminar no es una
   medición**. La tabla `0.7.0` **no se borra**: baja a "Previous run (historical)"
   con su versión y fecha, y sigue siendo el único registro de 10 000 × 128d.
2. **§2 "unseeded" → seeded**: el harness siembra desde `68f15efcf` (FIND-912);
   el comando publicado ahora lleva `--seed 42`.
3. **§2: la premisa que excluía la fila léxica quedó refutada.** Con control negativo
   (`zzzznotatoken` → 0 hits vs `token_0` → 10 hits con scores BM25 reales), la pata
   léxica se publica por primera vez — y es el costo dominante del `hybrid`.
4. **§15 y §16**: banner de status con versión + fecha de la corrida y qué se
   re-midió después (nada en §15; sólo `search_hybrid` en §16, FIND-668).
5. **§10**: el banner de supersesión ya nombraba fecha; se le agregó `0.5.0` y el
   estado frente al binario actual.
6. **COMPARISON.md §2.2**: actualizada a los números re-medidos, con la corrida
   0.7.0 conservada como referencia y el anchor corregido.

## Medición

Equipo: i5-1235U (10c/12t), 31.78 GB, Windows 11 Pro 10.0.26200 — **el mismo de las
corridas publicadas**. Binario: `vantadb-py` 0.9.0 instalado en `site-packages`
(el workspace va por 0.10.0; construir el wheel exige `cargo`, vetado en este carril).
Carga declarada: **dos carriles Rust compilando durante todas las corridas**.

| Corrida | Comando | Resultado |
|---|---|---|
| 300 × 32d × 30q | `python benchmarks/vantadb_local_bench.py --size 300 --dim 32 --queries 30 --seed 42` | ingest 152.20 rec/s (p50 6.126 ms) · rebuild 411.5 ms · lexical p50 9.399 / p99 21.107 · vector p50 2.033 / p99 15.247 · hybrid p50 18.334 / p99 42.133 |
| 2 000 × 128d × 200q | `… --size 2000 --dim 128 --queries 200 --seed 42` | ingest 153.16 rec/s (p50 6.264 ms) · rebuild 1 506.4 ms · lexical p50 **112.334** / p99 332.975 · vector p50 1.877 / p99 23.691 · hybrid p50 **113.744** / p99 209.991 |
| 5 000 × 128d × 200q | `… --size 5000 --dim 128 --queries 200 --seed 42` | ingest 168.02 rec/s (p50 5.840 ms) · rebuild 5 112.0 ms · lexical p50 **628.332** / p99 1 518.884 · vector p50 2.464 / p99 5.210 · hybrid p50 **585.727** / p99 968.987 |
| 10 000 × 128d × 1000q (la forma publicada) | `… --size 10000 --dim 128 --queries 1000 --seed 42` | **no terminó en 900 s** (killed). No se publica número: una corrida sin terminar no es una medición. |

**Por qué no terminó la forma canónica (aritmética sobre lo medido, no medición):** el
arnés emite `queries` requests por pata, así que el comando canónico lanza 3 000
consultas. A la latencia **medida** de 628 ms p50 por consulta lexical a 5 000
documentos, sólo el loop de consultas excede los 15 minutos. El ingest no es el
cuello: se mantuvo en 168 rec/s hasta 5 000.

**Control de la premisa "0 matches"** (el motivo por el que §2 excluía BM25). Mismo
corpus sintético de 300 docs, consulta lexical pura:

```text
token_0        -> 10 hits  (doc-00000 score 3.5993, doc-00100 score 3.1496, doc-00200 score 3.1496)
keyword_0      -> 10 hits
zzzznotatoken  -> 0 hits   ← control: el "10" no es un default
token_999      -> 10 hits  score 0.0017 (sin match real: scores de ruido)
```

La consulta **sí** matchea en 0.9.0 (devuelve exactamente la familia `i%100==0` con
scores BM25 reales), y el control negativo devuelve 0. La premisa de la exclusión
**quedó refutada** para el binario actual.

**Delta contra lo publicado** (0.7.0, 10 000 × 128d): `PUT` p50 `13.510` → `6.264 ms`
a 2 000 (mismo orden, no mismo n); `vector` p50 `2.372` → `1.877 ms`, p99 `3.329` →
`23.691 ms` (bajo carga, no es señal limpia); `hybrid` p50 `5.593` → `113.744 ms`, pero
la comparación **no es válida**: en 0.7.0 la pata léxica no matcheaba (0.008 ms) y el
`hybrid` era vector-dominado; en 0.9.0 matchea y el `hybrid` pasó a ser
**léxico-dominado**. Ese es el hallazgo, no el ratio.

**Escalado de la pata léxica (medido, mecanismo no atribuido):** p50 `9.399` → `112.334`
→ `628.332 ms` para 300 → 2 000 → 5 000 documentos. Pendiente log-log por tramo:
`300→2k` = **1.31** (×6.67 datos → ×11.95 latencia); `2k→5k` = **1.88** (×2.5 datos →
×5.59 latencia); monomial por los tres puntos = **1.49**. Con tres puntos lo afirmable
es **superlineal, acelerando en el último tramo** — no "cuadrática" (sería pendiente 2
en ese tramo). El término consultado matchea sólo ~`n/100` registros (control:
`token_0` devuelve la familia `i%100==0`), así que no es un match-set grande pagando lo
suyo. **No se atribuye el mecanismo**: este carril no corre profiler sobre el binding
(`py-spy` no instalado) y la corrida fue bajo carga de compilación. Fila propuesta:
`FIND-1012` (ver §Deuda).


## Lo que NO se hizo (declarado, no estimado)

- **`0.10.0`**: inalcanzable en este carril. Construir el wheel exige `cargo`
  (`maturin develop`), vetado por el cupo de dos carriles Rust. El número publicado
  dice `0.9.0`, que es lo que corrió.
- **`embed_bench.py` con pesos ONNX reales para los 10 modelos** (§8): exige
  descargar 10 modelos (>3 GB, HuggingFace). La tabla dummy **ya está declarada
  dummy** con fecha y comando; no hacía falta re-etiquetarla.
- **`head_to_head.py` con el `VantaAdapter` denso** (§19): exige embeddings BGE +
  mem0 instalado y ~40 min de corrida por sistema. §19 ya lleva versión + fecha +
  limitaciones; el claim de derrota text-only es histórico declarado.
- **`vantadb-node`/`vantadb-ts` 0.5.0** (§15/§16): exigen `npm run build` de dos
  paquetes y Node ≥22; quedan marcados históricos en vez de re-medidos.
- **`README.md:313/526/534/588`**: cita `0.7167` (§19, histórico declarado) y
  `put p50 13.5 ms` (§2, que ya cambió). Fuera de la zona de escritura de esta
  tarea → fila `FIND` propuesta en §Deuda.

## El contrato (mecánico)

```text
rg -n '0\.5\.0|0\.7\.0|0\.8\.0' docs/user/operations/BENCHMARKS.md docs/user/COMPARISON.md
→ cada hit cae en una sección cuyo banner/tabla de entorno declara versión + fecha
rg -n 'unseeded' docs/user/operations/BENCHMARKS.md
→ 1 hit, y sólo como calificador histórico ("the script was **unseeded** at that time"):
  la afirmación falsa ("generated in-process, unseeded") desapareció
node scripts/docs/check-links.mjs → 0 broken markdown links
node scripts/docs/check-docs.mjs  → GATING fail -> 1 : all clear
```

## Deuda

- **`FIND-1012` (propuesta, Media) — la pata léxica es superlineal en
  `vantadb-py` 0.9.0.** `p50` 9.399 / 112.334 / **628.332 ms** a 300 / 2 000 / 5 000
  documentos. Pendientes log-log por tramo: `300→2k` = **1.31**, `2k→5k` = **1.88**;
  monomial por los 3 puntos = **1.49**. Con 3 puntos lo afirmable es **superlineal que
  acelera en el último tramo** — "cuadrática" sería sobreinterpretación (el tramo
  2k→5k tiene pendiente 1.88, no 2). El match-set es de sólo ~`n/100` registros.
  Medición: `python benchmarks/vantadb_local_bench.py --size 5000 --dim 128 --queries
  200 --seed 42` → `query_text.p50_ms = 628.332`.
  Mecanismo **no atribuido** (sin profiler en este carril). Consecuencia: el comando
  canónico de §2 (3 000 consultas) no termina en 15 min.
- **`FIND-1013` (propuesta, Baja) — `README.md` cita §2 con los números viejos.**
  `:526` ("single local run 2026-09-30"), `:534` (`put p50 13.5 ms`), `:588`
  (comando sin `--seed`). Fuera de la zona de escritura de esta tarea.
- **`FIND-1014` (propuesta, Baja) — §1 y §6 publican números sin versión ni fecha.**
  `BENCHMARKS.md:26-36` (stress protocol) y `:241-244` (batch search). Observación del
  review P2-01; fuera del alcance de esta fila.
- **ADRs**: ningún ADR cita estos números (§19/§2 viven sólo en docs de usuario y
  blogs). No hubo que redactar nota de supersesión.
- **`docs/api/NODE_SDK.md:27`** sigue apuntando a §15 como bench citable; ahora §15
  lleva banner de histórico, así que el enlace sigue siendo válido pero el lector
  llega a una tabla `0.5.0`. No se tocó (fuera de zona).
- **`0.10.0`**: la tabla publicada dice `0.9.0` porque es lo que corrió. Re-medir
  sobre `0.10.0` exige `maturin develop` (cargo) — queda para un carril Rust libre.
- **Fila propia no bloqueante (§1 y §6 sin versión ni fecha).** `BENCHMARKS.md:26-36`
  (§1 stress protocol) y `:241-244` (§6 batch search) publican números sin versión ni
  fecha de corrida. No se tocaron acá (fuera del alcance de esta fila y §1 es salida
  de certificación por corrida). Fila propuesta: `FIND-1014`.

## Review

**P2-01 — revisor de contexto fresco. Veredicto final: APPROVE tras CHANGES-REQUIRED
(ronda 1) → corregido en ronda 2.**

**Qué verificó el revisor (con medición propia, no auto-reporte):**

1. **Aritmética del escalado léxico.** Recalculó los log-log: `ln(628.332/112.334) /
   ln(5000/2000) = 1.88`, no `2.1`. Detectó la autocontradicción: una pendiente de 2.1
   predeciría 6.85× para ×2.5 datos y se observaron 5.59×. → **CHANGES-REQUIRED.**
2. **Reproducibilidad de §3.** Ejecutó el mismo comando y el mismo binario bajo
   `.venv/Scripts/python` (CPython 3.11.9) y bajo `python` (3.14.7): lexical p50
   **0.221 / 0.223 / 0.325 ms** vs **7.999 / 9.426 / 8.640 ms** — ~40×. §2 declaraba
   3.14.7 y §3 mandaba 3.11.9. → **CHANGES-REQUIRED.**
3. **Estado vs Review.** `status: completed` con `## Review` degradado no cumple P2-01.
4. **Copia canónica de COMPARISON §2.2**: publicaba el `p99 23.691 ms` sin el caveat de
   carga que §2 sí lleva.

**Estado final de cada punto:**

| Punto | Estado |
|---|---|
| B1 — pendiente 2.1 → **1.31 / 1.88 / global 1.49**, y "cuadrática" → "superlineal, acelera en el último tramo" | ✅ corregido en `BENCHMARKS.md` §2 y en `FIND-673.md` §Medición + §Deuda (`FIND-1012`) |
| B2 — intérprete nombrado en §2 `Commands` y en §3, con el gap cp311/cp314 medido y explícito | ✅ corregido (`[!WARNING]` en §3 + `Commands` + `Runtime` + comando de COMPARISON) |
| R3 — `## Review` poblado con dictamen de contexto fresco, sin "DEGRADADO" | ✅ este bloque |
| M4 — caveat del p99 en COMPARISON §2.2 | ✅ corregido |
| O5 — §1/§6 sin versión ni fecha | ✅ como deuda declarada (`FIND-1014` propuesta), no tocado |

**VERIFY del review:** `node scripts/docs/check-links.mjs` → 0 broken markdown links ·
`node scripts/docs/check-docs.mjs` → `GATING (fail -> 1) : all clear`.

**Pendiente declarado:** `vanta-review` (agente) no fue fork-eable desde este carril
hoja; el dictamen lo emitió el revisor de contexto fresco del orquestador, que sí
verificó con medición propia. No queda waiver abierto.

## Metadata

- **Estado:** ✅ COMPLETED
- **Medición:** 2026-12-05 — 3 corridas completas + 1 abortada por budget (ver §Medición)
- **Binario medido:** `vantadb-py` 0.9.0 · workspace `0.10.0`
- **Zona:** `docs/user/operations/BENCHMARKS.md` · `docs/user/COMPARISON.md`
- **Commit:** ninguno (H-03: este carril no commitea)

