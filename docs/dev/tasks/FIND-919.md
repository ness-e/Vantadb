---
title: "FIND-919: la fase cifrada de CERT no alcanzaba los tests del indice de texto - ahora tiene fase propia"
kind: task
status: active
description: "El selector de la fase 02 de CERT es test(snapshot) or test(pending_restore) y no alcanza ninguna de las familias del indice de texto cifrado: listado medido 45 tests con 0 de f829/f830/f513. Se anadio el paso 08-text-index-encrypted con selector propio (9 listed, 9 executed) y la fase 02 quedo byte-identica, porque editar esa linea hace colgar actionlint."
---

# FIND-919: el índice de texto cifrado tiene fase propia

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-919`)
- **Origen:** cierre de `FIND-829` (2026-11-30) · **Ver:** `FIND-829`, `FIND-830`, `FIND-513`, `FIND-907`
- **Prioridad:** 🟠 Alta · **Origen del cierre:** commit `1851c5dc3`
- **Estado:** ✅ COMPLETED (2026-11-30) — el índice de texto cifrado corre en su propia fase de CERT, con `listed == executed`

## La premisa, medida con el listado y no con una corazonada

`snapshot-certification.yml:258` es **la única lane de CI que corre el `--lib` con `encryption`**, y su selector es `test(snapshot) or test(pending_restore)`:

```
cargo nextest list -p vantadb --lib --features failpoints,encryption -E '<selector>'
  viejo → 45 listed · familias f829/f830/f513 = 0
  nuevo → 9 listed · f829=6, f830=2, f513=1
```

Y sin solape: la fase 02 conserva sus 45 y el paso nuevo suma 9. «No aparecían **ni como `skipped`**» queda explicado por definición: **un test que no se selecciona no se salta**.

## El cambio: un paso propio, no un selector más ancho

`08-text-index-encrypted` escribe `listed.txt`, `junit.xml` y la línea `listed-vs-executed.txt` igual que `run_phase`, y falla si `listed != executed`. **La fase 02 queda byte-idéntica.**

**Por qué no se amplió el selector**, y ésta es la parte que hay que conservar: editar esa línea **cuelga `actionlint`**. Medido por el carril y **reproducido por el orquestador** sobre una copia del fichero:

```
HEAD, sin tocar                                   → exit 0 en 0,20-0,23 s
la misma línea +10 chars (' xxxxxxxxx' al final)  → HANG (>20 s, matado)
la misma línea +50 chars                          → HANG (>30 s, matado)
la misma línea +1 espacio                         → exit 1 en 0,40 s (error, no cuelgue)
un comentario al final                            → exit 1 en 0,30 s (rompe la continuación)
```

No es la longitud exacta ni el paréntesis: es **tocar esa línea del bloque certificado**. Y `pending_restore` no se puede sacrificar para «comprar bytes»: selecciona `storage::engine::tests::encryption::pending_restore_lock_does_not_disable_encryption_for_a_new_database`.

⇒ El bloque certificado no se edita; la familia se certifica **al lado**.

## Verificación

- `cargo nextest list` con el `-E` viejo y el nuevo: **45/0** vs **9/9**.
- Ejecución real con `--features failpoints,encryption`: **9 run, 9 passed**.
- `junit.xml`: `<testcase>` = **9**, `<failure|<error>` = **0** ⇒ `listed == executed`.
- `actionlint` sobre el fichero entregado: **exit 0 en 0,21-0,68 s**.
- `check-cert-lane-paths.mjs`: ok · `--self-test` 4/4.

## Deltas declarados (fuera de la fila)

1. **`FIND-907` deja de ser «sin reproducción»**: hay un caso mínimo reproducible en un workflow del repo, con umbral entre +1 y +10 caracteres. La fila se actualiza con esta medición; el `timeout` de los hooks sigue siendo la mitigación correcta.
2. **`check-cert-lane-paths.mjs` deriva los crates sólo de las llamadas `run_phase`**, así que un `nextest -p <otra-crate>` fuera de `run_phase` es invisible al gate. Hoy no cambia nada (misma crate, mismo `src/**`), pero el agujero queda abierto y es de `vanta-lead`.

## Un error propio del carril, que corrigió

La primera medición del selector viejo imprimió **`0`**. Era un **parse roto** —JSON no encontrado y `$rows.Count` sobre `$null`— no un resultado. Lo detectó porque un `0` ahí implicaba que la fase 02 estaría **siempre** roja, y eso era incompatible con un carril verde. Re-midió validando la fuente (`rust_suites=1`, `total_testcases=2893`) antes de creer el número. Es la clase `FIND-785`: **un contador sin validación de la fuente no es una medición**.
