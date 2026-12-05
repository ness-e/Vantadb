---
title: "FIND-912 — el bench local corre; su artefacto no decía con qué se corrió"
kind: task
status: completed
tags: [vantadb, benchmarks, reproducibility, regla-11]
---

# FIND-912: el script funciona; lo que faltaba era que el artefacto se explique

## Metadata
- **Plan file:** [2026-12-04-correcciones-lote.md](../plans/2026-12-04-correcciones-lote.md)
- **Creado:** 2026-12-04 · **Ejecutado:** 2026-12-05
- **Tipo:** bug / tooling (BENCH-01) · **Prioridad:** Baja
- **Estado:** ✅ COMPLETED
- **Medición:** `python benchmarks/vantadb_local_bench.py --size 300 --dim 32 --queries 30 --db-path <tmp> --output <tmp>` → `EXIT=0`; JSON con `meta` + las 5 claves históricas, dos corridas con esquema idéntico (`SCHEMA_IDENTICAL: True`) y 0 tracebacks en las dos rutas de fallo (exit 2: línea `ERROR` + una línea de hint, sin traceback).
- **Premisa:** **confirmada con corrección de lectura** — el tooling estaba incompleto, pero no estaba *roto*: el script corre en `HEAD`; lo que faltaba era que el reporte se explicara solo y que los fallos de ruta dijeran qué hacer.

## La fila del Backlog
> `FIND-912` · Baja · **el tooling de benches sigue incompleto para `vantadb_local_bench.py`**
> (residual de una fila retirada por citar un fichero inexistente)
> **Verificación:** el bench corre y produce el mismo JSON dos veces seguidas.

## Premisa: re-medida, no heredada
La fila viene de `FIND-203` (retirada: citaba `benchmarks/update_markdown.py`, 0 ficheros en el repo).
Lo que queda es el script, y el script **no está roto**. Medido en `HEAD`:

```
python benchmarks/vantadb_local_bench.py --help            → EXIT=0, 7 flags (incluye --seed)
python benchmarks/vantadb_local_bench.py --size 200 --dim 32 --queries 20
   → EXIT=0 · Ingestion 580.98 rec/sec · rebuild 51.12 ms · JSON 5/5 claves
```

El informe `docs/dev/strategy/VantaDB-Informe-Analisis-Completo.md:288` («ROTO desde el rename
0.5.0, usa `vantadb.VantaDB` / `db.search_memory`») **no se sostiene**: el fuente usa
`vantadb.Client` / `db.put` / `db.search` / `db.rebuild_index` (`vantadb_local_bench.py:68-180`).

### Lo que sí faltaba (el delta, medido antes del cambio)
1. **El JSON no se explicaba.** No registraba `seed`, `size`, `dim`, `top_k`, `queries`, ni
   versión de `vantadb`/Python/OS. Un reporte copiado a otra máquina no era rastreable a su
   corrida: el número existía pero el artefacto no era citable bajo Regla 11.
2. **Dos fallos de ruta sin mensaje accionable** (traceback crudo de `shutil`, `EXIT=1`):
   - `--db-path` apuntando a un fichero → `NotADirectoryError [WinError 267]`.
   - `--db-path` con un lock vivo → `PermissionError [WinError 32]`.
3. **No hay dataset externo que se pueda perder**: el dataset es sintético en proceso. La
   dependencia real es el wheel `vantadb-py`, y su mensaje de error ya era accionable
   (`vantadb_local_bench.py:19-25`). El requisito «falle si falta el dataset» se cumple
   vacío, y ahora está escrito así — no hay fichero que buscar.

## Impacto mapeado (Regla 0)
**Archivos leídos completos:** `benchmarks/vantadb_local_bench.py` (259 L), `benchmarks/README.md` (97 L), `benchmarks/requirements.txt` (41 L), `docs/user/operations/BENCHMARKS.md:55-124`.

**Referencias hacia dentro (quién invoca el script):**

| Invocador | Comando | Efecto del cambio |
|---|---|---|
| `dev-tools/nocturnal_suite.ps1:66` | `--size 10000 --dim 128 --queries 1000 --output metricas/benchmarks/vanta_benchmark_report.json` | ninguno (mismos flags) |
| `README.md:585`, `README_ES.md:587` | `--size 10000 --dim 128 --queries 1000` | ninguno |
| `docs/user/COMPARISON.md:87`, `PERFORMANCE_TUNING.md:454` | mismo comando | ninguno |
| `docs/user/operations/BENCHMARKS.md:88,115` | comando canónico §2/§3 | ninguno (ese doc no se toca: zona ajena) |
| CI | **ninguno** — `perf-bench.yml` retirado 2026-10-29 (`benchmarks/README.md:69-77`); benches no corren en Fast Gate (`CI_POLICY.md`) | — |

**Consumidores del JSON:**

| Consumidor | Lectura | Tolera `meta` |
|---|---|---|
| `dev-tools/gen_metrics_dashboard.py:131,200-203` | `bench_rep.get("query_vector")` + `.get(...)` por clave | ✅ sí (acceso por clave, no por índice) |
| `metricas/README.md:14` | dice que lo lee `benchmarks/update_markdown.py` — **ese fichero no existe** (0 hits) | doc stale, fuera de zona → deuda |
| `scripts/bench_regression.py` | lee `target/criterion/*/estimates.json` + `criterion_baseline.json`, **no** este JSON | ✅ sí |

**Veredicto de impacto:** cambio aditivo (clave `meta` + dos guardas de ruta + una línea de salida).
No toca la ruta de medición (generación de vectores, PUT, rebuild, search, percentiles):
`git diff` no modifica una sola línea entre `db = vantadb.Client(...)` y `calculate_percentiles`.
Los números publicados en `BENCHMARKS.md` §2 siguen siendo reproducibles con el mismo comando.

## Steps
- [x] 1. Correr el script tal cual (`--help` + corrida mínima) y capturar el modo de fallo real.
- [x] 2. Verificar determinismo del dataset por seed: hash de 50 vectores → seed 42 = seed 42, seed 43 ≠ seed 42.
- [x] 3. Blast radius: invocadores + consumidores del JSON + si alimenta números publicados.
- [x] 4. Emitir `meta` (argv, seed, params, entorno, timestamp UTC) en el JSON.
- [x] 5. Guardas accionables para `--db-path` (es fichero / está en uso) → exit 2, sin traceback.
- [x] 6. Documentar comando exacto + entorno + qué es reproducible en `benchmarks/README.md`.
- [x] 7. Re-correr, comparar antes/después, review.

## Verificación (comandos y salida real)
```
python -m py_compile benchmarks/vantadb_local_bench.py                       → 0
python benchmarks/vantadb_local_bench.py --size 300 --dim 32 --queries 30    → EXIT=0
  Seed: 42 · Ingestion Completed in 0.9211s (325.71 records/sec) · Report exported
dos corridas, misma seed/params:
  top-level keys        ['insert','meta','query_hybrid','query_text','query_vector','rebuild']
  SCHEMA_IDENTICAL      True
  PARAMS+SEED_IDENTICAL True  {'size':300,'dim':32,'top_k':10,'queries':30} seed 42
  RECORD_COUNTS         True (300)
  hybrid p50 12.8047 vs 8.9886 ms  ← latencias NO idénticas (reloj de pared, por naturaleza)
--db-path es un fichero  → "ERROR: --db-path is not a directory: …" + fix · EXIT=2
--db-path con lock vivo  → "ERROR: cannot clean the database directory …" + fix · EXIT=2
node scripts/docs/check-links.mjs  → broken markdown links: 0
node scripts/docs/check-docs.mjs   → exit 0 (FIND-912.md aparece como orphan, igual que FIND-209/FIND-398)
```

**Contrato de la fila ("el mismo JSON dos veces"):** se sostiene en **esquema, parámetros,
semilla y conteos**; no en los valores de latencia, que son reloj de pared. Eso es lo que la
verificación puede significar honestamente — byte-identical es imposible por construcción.

## Review
**Agente:** `doubt-driven-development` en modo **degradado** — este sub-agente corre como rol
leaf (`subagent: deny`), sin tool `task` para invocar `vanta-review`. Se aplicó el fallback
declarado por la skill: revisión adversarial sobre ARTIFACT (diff) + CONTRACT (la fila), con
separador mental, marcada como degradada y escalada al orquestador.
**Tier P2-01:** Fast (`benchmarks/**`, `docs/dev/tasks/**` — ningún glob adversarial).
**Cross-model:** skipped — contexto no interactivo.

### Review P2-01 de contexto fresco (orquestador, 2026-12-05) — SUSTITUYE al pase degradado

El degradado **no** es un waiver válido (exigía waiver del owner), así que el orquestador
forkeó un `vanta-review` real sobre el diff de 3 paths.

**Veredicto: APPROVE**, sin hallazgos bloqueantes. Evidencia que aportó, no heredada:

- **Premisa re-medida contra HEAD:** corrida OK, `HAS_META=False` → el artefacto no se
  explicaba; `--db-path` fichero → `NotADirectoryError [WinError 267]` crudo; `--db-path` con
  lock → `PermissionError [WinError 32]` crudo. Los 3 síntomas se reproducen en HEAD.
- **Ruta de medición intacta, verificado por bytes:** región `Client()` → `calculate_percentiles`
  = 4460 chars, `REGION_IDENTICAL: True` entre HEAD y el árbol. `meta` se construye después de
  `db.close()` y de los cuatro `calculate_percentiles`, fuera de todo tramo cronometrado.
  `--seed` y `random.seed(args.seed)` ya existían en HEAD.
- `meta.environment` sale del entorno real (`3.14.7` / `0.9.0` / Win11 / AMD64 / 12 cores).
- `git check-ignore` confirma que el reporte está en `.gitignore:171`.

**Nits (non-blocking) y su disposición:**

| # | Nit | Disposición |
|---|---|---|
| 1 | `schema_version: 2` back-afirma un v1 que nunca se emitió | documentado abajo: v1 = reporte legacy sin `meta` |
| 2 | El task file decía "exit 2, mensaje de una línea"; el código emite ERROR + hint (2 líneas) | corregido en este mismo fichero |
| 3 | `meta` no registra commit/HEAD; en build de fuente `vantadb_py` sale "unknown" | deuda 5 |
| 4 | esta §Review aún contenía el pase degradado | sustituida por este bloque |


### Pase adversarial del carril (degradado — SUPERSEDED por el P2-01 de arriba)

**Hallazgos del pase adversarial y clasificación:**

| # | Hallazgo | Clase |
|---|---|---|
| 1 | `meta.argv` puede contener rutas locales (`C:\Users\…`). | Trade-off válido — el `argv` literal es lo que hace reproducible el comando. Mitigado con una línea en el README (fichero machine-local, gitignored). |
| 2 | `platform.platform()` puede ser lento en Windows y contaminar una medición. | **Verificado como no-issue**: `run_metadata()` se evalúa al construir el reporte, después de `db.close()` — fuera de todo tramo cronometrado. |
| 3 | `sys.exit(2)` dentro de `run_benchmark`. | Ruido — precedente `exit(1)` ya existía para `rebuild_index` fallido; es un script, no una librería. |
| 4 | `importlib.metadata.version("vantadb-py")` podría devolver la versión de distribución equivocada. | Verificado: devuelve `0.9.0`, la misma del módulo cargado. |
| 5 | `BENCHMARKS.md` §2 declara el corpus "unseeded" y contradice el `--seed` de `HEAD`. | **Válido, fuera de zona** → deuda (abajo). Verificado por git: en `dda3d221` (estado ≤ 2026-09-30) el script **no tenía** seed; la nota era verdad entonces y es stale ahora. |

**Veredicto del pase degradado: APPROVE (degradado — NO es un waiver válido).** Sin hallazgos
accionables dentro de la zona declarada; el único accionable cae en un doc ajeno y queda como
deuda explícita. Lo sustituye el P2-01 de contexto fresco de arriba.

## Deuda
1. **`docs/user/operations/BENCHMARKS.md:63,87`** — «unseeded» describe la corrida del
   2026-09-30; el script en `HEAD` siembra por defecto (`--seed 42`). Zona ajena: lo decide el
   orquestador. Arreglo de una línea, sin tocar números.
2. **`metricas/README.md:14`** — afirma que `benchmarks/update_markdown.py` lee el JSON; ese
   fichero no existe (0 hits, re-medido hoy). El consumidor real es `dev-tools/gen_metrics_dashboard.py`.
3. **`docs/dev/strategy/VantaDB-Informe-Analisis-Completo.md:288`** y
   **`docs/dev/workflow/perf-bench-40.md:34`** — ambos describen el script como roto / citan
   `update_markdown.py`. Refutado por corrida real; documentos de estrategia, fuera de zona.
4. **`calculate_percentiles` usa `int(n*p)`** (indexación truncada) en vez de nearest-rank
   `ceil(p*n)-1`: con `n=20`, p95 y p99 devuelven ambos el máximo. **No se toca**: cambiarlo
   desplaza los números publicados en `BENCHMARKS.md` §2 y esa decisión no es de esta tarea.
   Deuda de medición, no de tooling.
5. **`FIND-673`** ya cubre el fondo metodológico (queries BM25 que no matchean en el corpus
   sintético). No se duplica.
6. **`meta` no registra el commit/HEAD** (nit 3 del P2-01): en un build de fuente
   (`maturin develop`) `vantadb_py` sale `"unknown"`, así que el reporte no queda anclado a una
   revisión aunque tenga fecha, HW y versión. Arreglo barato (`git rev-parse HEAD`), no bloquea.
7. **`schema_version` arranca en `2`** (nit 1 del P2-01) y no existe un v1 emitido: v1 es el
   reporte **legacy, anterior a `meta`** (HEAD no escribía la clave). Se documenta así en
   `benchmarks/README.md`; renumerar a 1 rompería la única lectura que hoy tolera ambos.
