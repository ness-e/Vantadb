---
title: "FIND-929: el ensamblado lexico+RRF es el 46 por ciento de la consulta hibrida"
kind: task
status: active
description: "Aislado por el carril de FIND-917 al comprobar que su vara <=2x no se alcanzaba desde vector.rs: a 315 claves la consulta son 1,74 ms y 0,80 de ellos son ensamblado lexico+RRF. Con la ruta del sondeo ya inocua (+0,040 ms), el residuo deja de estar en la recuperacion y pasa a estar en la fusion."
---

# FIND-929: la fusión es casi la mitad de la consulta

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-929`)
- **Origen:** carril de `FIND-917` (2026-12-01) · **Ver:** `FIND-917`, `FIND-906`
- **Estado:** ⬜ PENDING - medido, sin carril

## El reparto que la destapó

`FIND-917` bajó el soak de **15,7× a ~4,5×** (ventana ANN particionada, recall idéntico) y **no llegó a su vara ≤2×**. Al ir a buscar el resto:

| a 315 claves | ms |
|---|---|
consulta completa | **1,74** |
ensamblado **léxico + RRF** | **0,80** → **46 %** |
ruta del sondeo (ya inocua) | +0,040 (antes +5,853) |

⇒ el residuo ya no está en la **recuperación**: está en la **fusión**. Y la fusión es camino caliente de **toda** consulta híbrida, no sólo de las filtradas.

## El contrato

1. **Repartir el ensamblado**, con una sonda que mueva una pieza por vez: cuántas listas entran, cuánto cuesta el RRF **por candidato**, y si el léxico recorre el namespace entero para un prefijo.
2. **Que el reparto sume.** Un reparto que no cuadra no es un reparto (`FIND-906`).
3. **Decidir con el número.** Y si el arreglo toca el orden de fusión, el recall no puede moverse: el observable es **sha256 de `(key, score)` = `09029e78e3467e6d`**.

## Lo que NO se puede hacer

- Bajar el margen 4× del sondeo "para que `FIND-917` pase": ese margen existe porque la puerta se salta el sondeo cuando las stats miden **esa** población. `FIND-917` ya lo respetó y se quedó PARCIAL en vez de forzarlo; esta fila tampoco lo toca.
- Cambiar el orden de fusión sin medir el recall: RRF ordena, y un empate movido cambia resultados.

## Verificación

La consulta a 315 claves baja de 1,74 ms **sin mover el recall**, y el reparto por pieza suma el total con tolerancia declarada.
