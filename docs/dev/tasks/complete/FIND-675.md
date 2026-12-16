---
title: "FIND-675: bench de borrado certificado - la asercion PASA tras FIND-826/903/904 (medido 2026-11-28)"
kind: task
status: completed
description: "Re-medido sobre un binding reconstruido desde HEAD: certified deja 0 ficheros con el payload y 0 con el vector (antes 2 y 3), testigo vivo, asercion PASS y exit 0. El hueco que la fila encontro (FIND-826/903/904) esta cerrado."
id: FIND-675
type: bug
---

# FIND-675 — Benchmark de Borrado Certificado GDPR y churn HNSW

- **Prioridad:** 🟠 Alta · **Origen:** *Ghost Vectors* (`arXiv:2606.18497`, 2026) · GDPR Art. 17
- **Creado:** 2026-11-22 · **Medido:** 2026-11-27 (rojo) · **Re-medido:** 2026-11-28 (verde)
- **Estado:** ✅ COMPLETED — CERRADO con número. La aserción que fallaba ahora pasa; el hueco que la
  provocaba —**`FIND-826`** (la compactación no ocurría antes del recibo), **`FIND-903`**
  (el segmento vacío no se reescribía) y **`FIND-904`** (el path certificado sólo reescribía
  L0)— está cerrado.

## Frescura del binding, verificada antes de medir

La primera corrida (2026-11-27) usó el `vantadb_py` instalado el **20/11**, anterior a los tres
arreglos. Medir con él habría dado el número del binario viejo — el mismo error que el `.node`
de la semana pasada. Antes de esta corrida se reconstruyó el wheel abi3 desde `HEAD`:

```
$ maturin build --release -m vantadb-python/Cargo.toml --out target\maturin-wheel
📦 Built wheel for abi3 Python ≥ 3.11 to target\maturin-wheel\vantadb_py-0.9.0-cp311-abi3-win_amd64.whl
$ target\bench-venv\Scripts\python.exe -m pip install --no-deps --force-reinstall <wheel>
```

El binding usado es `0.9.0` construido desde `c73e5787b`, posterior a `FIND-826`/`903`/`904`.

## Parte 1 — escaneo forense (la aserción), **antes → después**

Método: base nueva por modo, registro del sujeto con marcador único de 62 hex en el payload y
vector determinista, más un **testigo** con vector propio que debe sobrevivir (si no, un «0
hits» podría venir de una base vacía). `forget(mode=…)` + `flush()` + `close()`, y se recorren
**todos** los archivos buscando el marcador y los primeros 16 bytes del vector.

| | 2026-11-27 (binding 20/11) | **2026-11-28 (binding desde HEAD)** |
| :--- | :--- | :--- |
| `certified` payload en | **2** archivos (`0.jnl`, `data\vanta.shard0.wal`) | **0 archivos** |
| `certified` vector en | **3** archivos (`0.jnl`, `vanta.shard0.wal`, `vstore_L0.vanta`) | **0 archivos** |
| testigo conservado | `True` | `True` |
| aserción | **FAIL** (exit 1) | **PASS** (exit 0) |
| ficheros escaneados | 55 | 40 (el propio `certified` compacta antes del recibo) |

```
mode      | forgotten | files | payload found in | vector bytes found in | witness kept
----------+-----------+-------+------------------+-----------------------+-------------
soft      | 1         |    55 | 3                | 5                     | True
hard      | 1         |    55 | 2                | 3                     | True
certified | 1         |    40 | 0                | 0                     | True

ASSERTION certified recovery == 0 %: payload 0 %, vector 0 files -> PASS
```

**La población está antes del veredicto:** `forgotten = 1`, 40 archivos escaneados y el testigo
vivo ⇒ el 0 no es una base vacía ni un escaneo que no corrió. `soft` y `hard` siguen dejando
rastros (3 y 5 archivos el primero, 2 y 3 el segundo): el instrumento **distingue** los modos, y
`certified` es ahora el único que no deja nada — que es exactamente lo que la fila pedía.

`certified` escanea 40 archivos en vez de 55 porque el camino certificado ejecuta
`compact_wal()` + `compact_layout()` **antes** de emitir el recibo (`FIND-826`): la compactación
borra ficheros, no sólo bytes. El bloque «After compact_wal() + compact_layout()» sigue en 0/0:
la segunda compactación ya no tiene nada que recuperar.

## Parte 2 — churn HNSW

Borrar + reinsertar el mismo volumen (corpus constante), `forget(mode="hard")`, 20 consultas,
`top_k=10`, `--docs 1000`:

| borrado/reinsertado | p50 (ms) | p99 (ms) | QPS | resultados no vacíos |
| ---: | ---: | ---: | ---: | ---: |
| 10 % | 0.985 | 1.911 | 807.59 | 1.0 |
| 30 % | 1.003 | 2.521 | 852.36 | 1.0 |
| 50 % | 1.677 | 2.307 | 603.45 | 1.0 |

Degradación moderada y monótona en p50 (×1.70 de 10 % a 50 %) sin resultados vacíos. **Las
cifras de esta tabla se midieron con 5 procesos `cargo`/`rustc` de otro carril construyendo el
suite de tests**, así que el nivel absoluto está inflado; la **aserción de la Parte 1 no depende
de tiempos** y es el resultado de la fila.

## Contrato y verificación

- **La aserción es una aserción:** el script sale **exit 1** cuando `certified` no alcanza 0.
  Hoy sale **exit 0** porque lo alcanza — el exit code se movió por el arreglo, no por relajar
  el bench.
- **Reproducible:** `python benchmarks/certified_unlearning_bench.py --docs 1000
  --json evals/results/certified_unlearning_bench.json`.
- **Requiere:** sólo `vantadb` (PyO3), sin dependencias nuevas.
- **Artefacto:** `evals/results/certified_unlearning_bench.json` (con `certified_assertion:
  "PASS"`).
- `ruff check` + `ruff format --check`: limpios.

## Impacto mapeado (Regla 0)

- **Leídos:** `benchmarks/certified_unlearning_bench.py` (358 líneas, completo),
  `docs/dev/tasks/FIND-826.md` (§contrato y D1/D2), `docs/dev/tasks/FIND-903.md`,
  `docs/dev/tasks/FIND-904.md`, y el artefacto previo `evals/results/certified_unlearning_bench.json`.
- **Referencias hacia dentro:** ninguna — el bench vive en `benchmarks/`.
- **Veredicto:** **cero cambios de código** en esta fila. El bench no se tocó: se re-midió.

## Review (P2-01)

Tier: **Fast**. Verify: corrida real sobre binding reconstruido desde HEAD (frescura declarada
con el wheel y el commit), aserción en verde con población afirmada (`forgotten = 1`, testigo
vivo, 40 ficheros escaneados), y `check-docs` en verde. **approve**.
