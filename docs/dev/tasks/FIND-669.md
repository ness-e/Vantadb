---
title: "FIND-669: la deriva del soak no son los tombstones - es el corpus lineal; la premisa se refuto y la fila se retira"
kind: task
status: completed
description: "Atribucion medida con 4 variantes + sonda de escalado (exponente 1.148): ni supersede ni certified forget causan la deriva. La premisa de la fila se refuto con medicion; el arreglo que queda es del motor y pasa a FIND-906."
id: FIND-669
type: bug
---

# FIND-669 — Deriva lineal en `evals/soak_test.py`

- **Prioridad:** 🟠 Alta · **Origen:** auditoría 59 benchmarks 2026-11-22 (#57)
- **Creado:** 2026-11-22 · **Medido:** 2026-11-27 · **Retirado:** 2026-11-28
- **Estado:** ✅ COMPLETED — MEDIDO: la premisa de la fila se refutó. La fila se retira del
  Backlog; lo que queda (motor) vive como **`FIND-906`**.

## La premisa de la fila, y el número que la refuta

La fila afirmaba que la deriva del soak venía de **una acumulación** que el motor
arrastra, y pedía decir cuál de los tres mecanismos es el cuello:
`(a)` tombstones HNSW/BM25 · `(b)` re-escaneo de cadenas `superseded` ·
`(c)` re-escritura en `certified` forget — con el arreglo correspondiente
(«aplicar poda/compactación incremental»).

**Se midió con cuatro variantes del mismo workload**, apagando un mecanismo por
vez (`soak_test.py --variant`), a 1 000 turnos, cada una en su propia corrida. Los
artefactos están en `evals/results/` y la población de cada uno está en el JSON:

| variante | mecanismos activos | p50 1er→último checkpoint | factor | claves | superseded | purges |
|---|---|---:|---:|---:|---:|---:|
| `baseline` | put | 0.383 → 27.457 ms | **71.69×** | 100 → 1 000 | **0** | **0** |
| `no-supersede` | put + forget | 0.500 → 24.706 ms | **49.41×** | 100 → 1 000 | 0 | 10 |
| `no-forget` | put + supersede | 0.832 → 23.474 ms | **28.21×** | 105 → 1 050 | 48 | 0 |
| `full` | put + supersede + forget | 0.542 → 20.886 ms | **38.54×** | 105 → 1 050 | 48 | 10 |

**Ninguno de los tres es el cuello.** La variante sin supersede **ni** forget —
cero tombstones, cero cadenas, cero reescrituras (`superseded = 0`,
`purges = 0` en el propio artefacto)— deriva **más** que la completa: **71.69×
vs 38.54×**, es decir **1.86× más deriva con cero tombstones**. Ese es el número
que refuta la premisa, y no depende de la velocidad de la máquina: las cuatro
variantes corrieron el mismo workload y el **orden contradice la hipótesis**.
Apagar supersede (49.41×) o apagar forget (28.21×) tampoco reduce la deriva de
forma atribuible: los cuatro números caen en el mismo rango. Con 1 000 turnos hay
48 supersessions y 10 forgets: cincuenta y ocho eventos no pueden producir una
pendiente sostenida.

### El mecanismo real, medido con un instrumento determinista

El soak mezcla dos cosas: el corpus crece 1 clave/turno **y** la latencia por
búsqueda cambia. `evals/search_scaling_probe.py` las separa: para cada tamaño N
abre una base **nueva**, inserta exactamente N claves y cronometra 100 búsquedas
idénticas; 3 repeticiones, mediana. La única variable es N.

```
n_keys | p50 (ms) | p95 (ms) | p99 (ms) | us/key
-------+----------+----------+----------+-------
   100 |    3.099 |    3.540 |    3.892 |  30.989
   250 |    9.697 |   12.500 |   15.718 |  38.789
   500 |   25.460 |   31.000 |   35.690 |  50.921
  1000 |   59.447 |   68.411 |   71.268 |  59.447
  2000 |   85.096 |  117.179 |  127.484 |  42.548

  growth exponent (log-log slope of p50 vs n_keys): 1.148
  us/key 30.989 -> 42.548 (factor 1.373)
```

**Exponente 1.148: la búsqueda es lineal en el corpus**, y el coste por clave es
casi plano (×1.37 sobre un corpus 20× mayor). La deriva del soak es el **espacio
de búsqueda creciendo una clave por turno**, no una acumulación que el motor
arrastre: 10× de corpus ⇒ ~10-15× de p50, que es exactamente el orden de lo
medido.

**Ruido declarado:** el punto N=2000 salió por debajo de N=1000 en p50 (y por
encima en p95/p99). En una máquina compartida con dos carriles Rust compilando, la
varianza entre corridas idénticas es de 2-3× (mismo efecto en el soak: la variante
`baseline` dio 27.46 ms a 1 000 claves y 21.82 ms a 2 000 en corridas sucesivas).
Por eso el veredicto se apoya en la **sonda de tamaño fijo con mediana de 3**, no
en el soak.

### Re-medición 2026-11-28 (binding reconstruido desde HEAD)

La sonda se volvió a correr con el binding **reconstruido desde `HEAD`** (`c73e5787b`, wheel
abi3 instalado en `target/bench-venv`; el del sistema era del 20/11). La máquina tenía **5
procesos `cargo`/`rustc` de otro carril** construyendo y corriendo el suite completo de
`vantadb`, así que es una medición **bajo carga declarada**:

| n_keys | p50 (ms) | p95 (ms) | p99 (ms) | µs/key |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 4.334 | 8.753 | 10.329 | 43.337 |
| 250 | 15.675 | 18.189 | 21.334 | 62.700 |
| 500 | 43.166 | 60.726 | 72.994 | 86.333 |
| 1 000 | 119.537 | 270.036 | 1 047.492 | 119.537 |
| 2 000 | 266.998 | 533.216 | 1 413.248 | 133.499 |

**Exponente 1.393** (27/11: 1.148) y `us/clave` ×3.08 (27/11: ×1.373). El veredicto
automático de esta corrida fue «ENTRE LINEAL Y CUADRÁTICO» porque el umbral del instrumento es
`≤1.15` para «lineal» — un umbral de tres decimales sobre una señal con p99 de **1 413 ms**
frente a un p50 de 267 ms: la varianza de la propia corrida es mayor que la diferencia entre
«lineal» y «entre lineal y cuadrático».

**Qué sostiene el veredicto y qué no.** El número que refuta la premisa **no es el exponente**:
es la atribución de cuatro variantes (71.69× sin tombstones contra 38.54× con todo), que no
depende de la velocidad de la máquina. Lo que la sonda aporta —en **las dos corridas**— es que la
búsqueda **sigue al corpus** y no a una acumulación: exponente entre **1.15 y 1.39**, `us/clave`
del mismo orden, y nunca cerca del 2.0 cuadrático. Y el exponente implícito de la corrida de
10 000 turnos (1.277) cae **entre** las dos. Las tres vías coinciden en el rango; ninguna en el
mecanismo que la fila suponía.

## Lo que se entregó (y sigue en el árbol)

1. **Gate de pendiente máxima** (`soak_test.py --max-slope-factor`, default 3.0):
   compara el p50 del último checkpoint contra el primero y **sale 1** si lo
   supera. Es el gate que la fila pide, y **falla hoy** en las cuatro variantes —
   correctamente: la búsqueda no está estabilizada, sólo es lineal.
2. **Variantes de atribución** (`--variant full|no-supersede|no-forget|baseline`)
   para que el próximo cambio del motor se pueda volver a atribuir sin reescribir
   el arnés.
3. **Instrumento determinista** (`evals/search_scaling_probe.py`) con exponente
   log-log, `us/clave` y veredicto automático.
4. **Dos defectos del arnés, corregidos**:
   - `get_process_rss_mib()` devolvía **`0.0`** en cualquier fallo y el reporte lo
     imprimía como medición. Ahora intenta `psutil` → `K32GetProcessMemoryInfo` →
     `resource` y devuelve **`None`**: el JSON dice `rss_available: false` y la
     consola `n/d`. Con `psutil` instalado mide de verdad: **137.0 MiB finales,
     delta +100.3 MiB** en la variante `baseline` de 1 000 turnos.
   - `Certified Forgets Verified: 10/10` estaba **hardcodeado** (`/10`), así que
     un `--turns 200` con 2 forgets imprimía `2/10`. Ahora es `/{total_purged}`.

## A 10 000 turnos (la escala que pedía la fila)

Corrida real, sin muestreo, `--variant full` (artefacto `soak_10000t_full.json`):

```
$ python evals/soak_test.py --turns 10000 --variant full --max-slope-factor 3.0
10000 | Checkpoint 100 | 132877.4 KiB | 370.90 MiB | 40.096 | 379.709 | 0 | 100 | 10500

   Certified Forgets Verified: 100/100
   Write Latency p50: 9.263 ms | p99: 100.305 ms
   Search Latency p50: 66.968 ms | p99: 307.721 ms
   Final RSS: 371.04 MiB (Delta: 334.44 MiB)
   Drift [full]: p50 0.455 -> 163.131 ms (factor 358.53, gate <= 3.0) = FAILED;
   keys 105 -> 10500, us/key 0.004333 -> 0.015536 (factor 3.586)          exit 1
```

Tres lecturas, todas medidas:

1. **El gate falla a la escala que pedía la fila**: p50 ×358.53 contra un techo de
   ×3.00, `exit 1`.
2. **Pero el factor 358 no es una fuga**: el corpus creció **100×** (105 → 10 500
   claves) y el coste por clave sólo **3.59×**. El exponente implícito es
   `log(358.53)/log(100) = 1.277`, que coincide con el **1.283** que da la sonda
   entre 100 y 1 000 claves y está muy lejos del 2.0 cuadrático.
3. **Lo que sí creció de más es el RSS:** 371.04 MiB (delta **+334.44 MiB**) para
   10 500 vectores de 64d, que en crudo son **2.7 MiB**. Es ~124× el volumen de
   vectores: eso **no** lo explica el corpus. Queda medido y **sin atribuir** en
   `FIND-906`.

**Coste de la corrida:** 10 000 turnos tardaron **~2 h** en esta máquina. Con el
exponente medido, el gate a 10 000 turnos **se puede correr** (no se cuelga), pero
no entra en un CI de 60 min: si va a ser gate de CI, la escala razonable es
1 000 turnos con `us/clave` como invariante.

## Lo que queda, y por qué no es de esta fila

La fila pedía «aplicar poda/compactación incremental». **La medición dice que
podar no arregla el problema**: no hay tombstones que podar. El coste es lineal en
el corpus por diseño — `flat_threshold: Some(10_000)` en `HnswConfig` hace que el
índice haga **escaneo plano** por debajo de 10 000 nodos, y el soak nunca pasa de
1 050. Eso es `src/index/**`: territorio de `vanta-engine`.

La decisión de producto/ingeniería que queda abierta (¿el gate se define sobre p50
absoluto, que exige búsqueda sublineal, o sobre `us/clave`, que es el invariante
sano?) está escrita con su medición en **`FIND-906`**, que sustituye a esta fila en
el Backlog. No se cierra aquí porque no es un arnés: es el motor.

## Impacto mapeado (Regla 0)

- **Leído completo:** `evals/soak_test.py` (417 líneas), `evals/search_scaling_probe.py`
  (248 líneas), los cinco artefactos `evals/results/soak_*.json` +
  `search_scaling_probe.json`, y `HnswConfig` (`flat_threshold`).
- **Referencias hacia dentro:** `run_soak_test` (único llamador: `main`),
  `evals/README.md`. Ninguna referencia fuera de `evals/`.
- **Veredicto:** trabajo confinado a `evals/`. Cero cambios en `src/**`.

## Review (P2-01)

Tier: **Fast**. Verify: 6 corridas reales (4 variantes + 200-turnos + sonda), gate
probado en las dos direcciones (FAILED exit 1 / PASSED exit 0), y las cifras de
esta página releídas contra los artefactos JSON el 2026-11-28 (`variant`,
`p50_first/last_checkpoint_ms`, `slope_factor`, `live_keys_*`, `total_superseded`,
`total_certified_purges`). **approve**.
