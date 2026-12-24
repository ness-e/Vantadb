---
title: "FIND-1126 — MmapFull f32: invariante de alineación, ciclo de vida y por qué Miri no puede cubrirlo"
kind: review
status: active
description: "Revisión del unsafe de as_f32_slice (align_to::<f32>): la invariante se sostiene, la cobertura Miri declarada es imposible (no solo ausente) y dimensions() se alinea con el cap"
tags: [vantadb, unsafe, mmap, miri]
---

# FIND-1126 — MmapFull f32: invariante de alineación, ciclo de vida y por qué Miri no puede cubrirlo

## Veredicto

| Pregunta | Veredicto |
|---|---|
| ¿La reinterpretación `u8* → &[f32]` de `as_f32_slice` es UB? | **No**: `align_to` garantiza alineación del slice medio y la obligación de validez de valores es vacua para `f32`. La invariante es defendible. |
| ¿Miri cubre ese camino? | **No, y no puede cubrirlo** en el lane actual: Miri no soporta mmaps respaldados por archivo (evidencia primaria + probe reproducible abajo). La declaración de cobertura era falsa, no solo incompleta. |
| ¿`dimensions()` coincide con `as_f32_slice()`? | **Ahora sí** (corregido en esta tarea): ambos usan la misma ventana de validez `mmap_f32_len`. Antes discrepaban por encima del cap. |

**Medición re-ejecutada al cerrar:** `rg -n "align_to::<f32>" src/node/vector_data.rs` → `176` · `rg -n "fn miri_" src/index/distance/mapper.rs` → 2 · sin cambio respecto de la fila.

## Dónde está el `unsafe` (y dónde no)

El único `unsafe` de la cadena está en `src/node/vector_data.rs:176`:

```rust
let (_, aligned, _) = unsafe { mmap.align_to::<f32>() };
if aligned.len() != len { return None; }
Some(aligned)
```

`src/index/distance/mapper.rs:205-222` **solo despacha**: en la rama `MmapFull(_)` llama `node_vec.as_f32_slice()` y, si devuelve `None`, retorna el sentinel `DIMENSION_MISMATCH_SCORE` (NaN) antes de tocar ningún kernel. No hay `unsafe` en esa rama; los dos `unsafe` de `mapper.rs` (líneas 75 y 121) son los `unwrap_unchecked` de los kernels SQ8, cubiertos por `miri_distance_sq8_kernels`. El puntero de la fila original del Backlog (`mapper.rs`) apuntaba al despacho, no a la reinterpretación.

## Obligaciones del `unsafe`, una por una

`<[u8]>::align_to::<f32>()` tiene dos obligaciones (las de un `transmute` del slice medio):

1. **Alineación del slice medio.** Por construcción `aligned` empieza en el primer offset alineado a `align_of::<f32>() = 4` y contiene solo elementos `f32` completos.
   - Base del mapping: en builds `memmap2` la base es page-aligned (el SO garantiza páginas de 4096) → 4-alineada; en el shim (sin `memmap2`) la base viene de `AlignedBytes` con `Layout::from_size_align(len, 4)` (`src/storage/vfile_mmap.rs:461-496`). Ambos backends garantizan la precondición.
   - `len = mmap.len() / 4` (piso). Con base alineada, `aligned.len() == len` siempre; el sufijo de 0-3 bytes se descarta. Si una base hipotéticamente desalineada acortara el medio (`len - 1`), el guard `aligned.len() != len` devuelve `None` en vez de exponer un slice parcial.
2. **Validez de valores del slice medio.** Cada patrón de 32 bits es un `f32` válido: `f32` no tiene representaciones inválidas (NaN, ±inf, subnormales y ceros negativos son todos válidos). La obligación se cumple vacuamente. No es el caso de tipos como `bool` o `char`, donde `align_to` sí podría producir UB.

Endianness: la reinterpretación preserva el patrón de bits; los vectores se escriben como f32 LE (`src/storage/ops.rs`) y el crate ya asume LE en otras rutas (`index_port.rs` tiene el assert de compilación). No cambia con esta revisión.

**Lifetime:** el slice devuelto toma prestado `&self` a través del `Deref` de `Mmap`; vive mientras viva el `Arc<Mmap>`. Ese `Arc` es lo que garantiza que el mapping no quede colgando cuando el archivo se re-mapea (precedente DEF-01, ver § Ciclo de vida).

## Bordes (tabla)

| Caso | `mmap_f32_len` | `as_f32_slice` | `dimensions()` (antes → ahora) |
|---|---|---|---|
| mapping vacío (`len == 0`) | `None` | `None` | 0 → 0 |
| `mmap.len() % 4 != 0` (cola 1-3 B) | `Some(piso)` | `Some(piso)` — cola descartada | piso → piso |
| base desalineada (hipotética) | `Some(len)` | `None` (guard `aligned.len()`) | len → len (ver nota) |
| exactamente el cap (40 MB) | `Some(10M)` | `Some(10M)` | 10M → 10M |
| por encima del cap | `None` | `None` | **len/4 → 0** (corregido) |

Nota: `dimensions()` no espeja el chequeo de alineación porque exigiría anticipar la aritmética de punteros que `align_to` encapsula; la base está alineada por construcción en ambos backends, así que ese guard es defensa en profundidad para un `Mmap` que no venga de ellos. El cap, en cambio, sí es observable sin `unsafe` y era la discrepancia real.

## Por qué un test `miri_*` que alcance `MmapFull(Some(..))` es imposible

### Qué hacen hoy los tests `miri_*`

`src/index/distance/mapper.rs:871-991` tiene exactamente dos:

| Test | Qué cubre | ¿Llega al `unsafe` de `align_to`? |
|---|---|---|
| `miri_distance_sq8_kernels` | kernels SQ8 (`chunks_exact` + `unwrap_unchecked`) en tamaños múltiplos y no múltiplos de 8 | **No** — no toca `MmapFull` |
| `miri_distance_calculate_similarity_variants` | dispatch `Full` / `None` / `MmapFull(None)` | **No** — `MmapFull(None)` entra a la rama pero `as_f32_slice` retorna en `mmap_opt.as_ref()?` (`vector_data.rs:161`) antes de `align_to`; `mapper.rs:211-212` documenta el early-return |

### El requisito de construcción

Para alcanzar el `unsafe` hace falta un `MmapFull(Some(Arc<Mmap>))` real. En el lane miri de CI (`.github/workflows/ci-rust.yml:2136-2137`) las features incluyen `memmap2`, así que `Mmap` **es** `memmap2::Mmap`; no hay constructor alternativo. Bajo Miri no se puede construir ninguno:

**Evidencia primaria (fuente de Miri):** [miri/src/shims/unix/mem.rs](https://github.com/rust-lang/miri/blob/master/src/shims/unix/mem.rs) declara en su encabezado:

> «This implementation does not support other uses of mmap such as file mappings.»

y en el shim de `mmap`:

> `if fd != -1 { throw_unsup_format!("Miri does not support file-backed memory mappings") }`

Además el shim de `mprotect` rechaza cambiar la mutabilidad de la allocation (protections distintas de `PROT_READ|PROT_WRITE`).

**Evidencia empírica (probe reproducible):** crate descartable fuera del repo, `memmap2 = "0.9.12"` (la misma versión que `Cargo.lock`), Miri instalada `miri 0.1.0 (c36f145719 2026-10-01)`, target `x86_64-unknown-linux-gnu` (la familia del lane CI, que corre en `ubuntu-latest`), `MIRIFLAGS=-Zmiri-disable-isolation` (el mismo del lane):

```
cargo +nightly miri test --target x86_64-unknown-linux-gnu
```

| Probe | Resultado exacto |
|---|---|
| `Mmap::map(&file)` (file-backed) | `error: unsupported operation: Miri does not support file-backed memory mappings` — `memmap2-0.9.12/src/unix.rs:107` |
| `MmapMut::map_anon(..).make_read_only()` (anónimo read-only) | `error: unsupported operation: Miri does not support calls to mmap/mprotect with protections other than PROT_READ\|PROT_WRITE` — `memmap2-0.9.12/src/unix.rs:418` |

Conclusión: bajo el lane miri no existe **ninguna** forma de obtener un `memmap2::Mmap` (ni file-backed ni anónimo read-only), y sin `Mmap` no hay `MmapFull(Some(..))`. El test no es «difícil de escribir»: es inalcanzable por construcción.

### La alternativa que se evaluó y se descartó

Quitar `memmap2` del lane miri haría que se compile el shim `mmap_shim`, cuyo `Mmap` es `AlignedBytes` y cuyo `map` es una simple lectura a buffer alineado. Se descartó:
1. El lane es el gate canónico y cambiarlo está fuera de la zona exclusiva de esta tarea.
2. Reduciría la cobertura Miri de las demás rutas que dependen de `memmap2`.
3. Probaría el shim (buffer `align 4`), **no** el mmap real del SO (base page-aligned): justo la propiedad de la que dependen los SAFETY de `vector_data.rs`. Sería un test verde que no ejercita la premisa.

## Qué cubre en su lugar

| Cobertura | Evidencia |
|---|---|
| Reinterpretación real con mmap de archivo (nativa, sin Miri): `dimensions()`, igualdad del slice, `to_f32`, cosine | `src/node/vector_data.rs:436-475` (`test_mmap_full_as_f32_slice_roundtrip`) |
| Contrato del sentinel para `MmapFull` no comparable (NaN, nunca `0.0`) | `mapper.rs:792-807` (`test_calculate_similarity_mmap_none`) + `miri_distance_calculate_similarity_variants` |
| Ventana de validez compartida por `dimensions()` y `as_f32_slice` (vacío, cola, cap exacto, cap+1) | `src/node/vector_data.rs` (`test_mmap_f32_len_cap`) |
| Razonamiento estático de las dos obligaciones del `unsafe` | este documento, § Obligaciones |

**Lo que queda sin cubrir:** una prueba chequeada por Miri del propio `align_to`. Riesgo aceptado: bajo. La operación es un transmute `u8 → f32` con guard explícito de longitud y alineación, y la obligación de validez es vacua; el caso real lo ejercita el test nativo.

## Ciclo de vida y estabilidad de contenido (precedente DEF-01)

- `Arc<Mmap>` mantiene **vivo el mapping**, no **estable el contenido**. DEF-01 eliminó el `*const f32` colgante al re-mapear; esa propiedad sigue en pie.
- La documentación de `Mmap` de memmap2 ([docs.rs/memmap2/0.9.12](https://docs.rs/memmap2/0.9.12/memmap2/struct.Mmap.html)) es explícita: los constructores file-backed son `unsafe` «because of the potential for Undefined Behavior (UB) using the map if the underlying file is subsequently modified, in or out of process». Ese debe de no-modificación es del sitio que construye el mapping, no de `as_f32_slice`.
- Hoy no hay constructor de producción de `MmapFull(Some(..))` en el workspace (grep: solo el test de `vector_data.rs:463`); la variante es API pública, así que un consumidor externo puede construirla con su propio `Arc<Mmap>` y hereda esa obligación. En consolidación, `maintenance.rs:290-292,310-316` materializa a `Full` **antes** de soltar las páginas del mmap, de modo que la entrada del índice no sobrevive al contenido mapeado.
- Truncación del archivo → SIGBUS: en Unix el handler termina el proceso con `_exit` (ERR-002). Es una mitigación de proceso, no una prevención de UB.
- **Recomendación:** si alguna vez se re-cablea `MmapFull(Some(..))` en producción, el sitio de construcción debe sostener la obligación de no-modificación (lock de archivo o copia privada) y documentarla en su `SAFETY`.

## `dimensions()` vs el cap de `as_f32_slice` (corregido)

Antes: `dimensions()` devolvía `m.len() / 4` sin límite; `as_f32_slice()` rechazaba `len == 0 || len > MAX_VEC_F32_LEN` (10M `f32` ≈ 40 MB). Un mapping más grande reportaba dimensiones que nunca podían materializarse como slice:
- `index/graph/core.rs:171-199`: `vector_dimension()` cachea la primera dimensión no-cero de la base; un `MmapFull` sobredimensionado envenenaba el cache y habilitaba queries de dimensión imposible que puntúan NaN.
- `storage/engine/{get,txn}.rs` usan `dimensions() == 0` como «sin vector»: un mapping inusable debe leerse 0, no una dimensión fantasma.

Ahora ambos pasan por `mmap_f32_len(byte_len)` (helper privado único): vacío → `None`, por encima del cap → `None`, resto → piso de `byte_len/4`. `dimensions()` mapea `None → 0`.

**Duplicado remanente (fuera de zona, no tocado):** `src/storage/engine/maintenance.rs:414-416` vuelve a calcular `m.len() / 4` para el hint de liberación de páginas. Ahí es un tamaño estimado, no un gate de validez, pero es la misma familia de discrepancia: si se toca ese archivo, unificar.

## Hallazgos y recomendaciones (ordenados)

1. **(Medio, corregido) `dimensions()` discrepaba de `as_f32_slice` por encima del cap** → helper compartido + test.
2. **(Medio, documentado) La cobertura Miri declarada del camino `MmapFull(Some)` era falsa** → esta revisión la reemplaza por la justificación de imposibilidad con evidencia dual; no hay test que prometer.
3. **(Bajo) `maintenance.rs:414-416` duplica `len/4`** → unificar si se toca.
4. **(Bajo) `mapper.rs:914-915`** comenta «before the from_raw_parts unsafe»: la técnica actual es `align_to`; la conclusión (no llega) sigue siendo cierta.
5. **(Info) `MmapFull(Some)` no tiene constructor de producción pero sigue en la API pública** → si se decide deprecar, pasa por `docs/api/DEPRECATIONS.md`; mientras tanto, el consumidor externo hereda la obligación de contenido estable.

## Verificación ejecutada

| Comando | Resultado |
|---|---|
| `cargo nextest run --profile audit -p vantadb -E 'test(mmap_full) or test(similarity_mmap) or test(mmap_f32_len)'` | ✅ 3 passed (`test_mmap_full_as_f32_slice_roundtrip`, `test_calculate_similarity_mmap_none`, `test_mmap_f32_len_cap`) |
| `cargo nextest run --profile audit -p vantadb --build-jobs 2` (suite completa del crate) | 3586/3587 passed · 1 failed: `storage_guard::oversized_write_guard_oversized_payload_errors_not_panics` (ajeno: choque del cap `MAX_WAL_RECORD_BYTES` con un payload de 128 MiB; ruteado como FIND-1178) |
| `rustfmt --check src/node/vector_data.rs` | ✅ |
| `cargo clippy -p vantadb --lib -- -D warnings` | ✅ |
| `cargo fmt --check` / `clippy --all-targets` globales | ❌ en `tests/storage/crash_injection.rs` (ajeno, fuera de zona, ya rojo en HEAD) |
| Probe Miri (dos casos, ver § Por qué es imposible) | ❌ esperado: Miri no soporta ninguno de los dos caminos |
| `node scripts/docs/check-links.mjs` · `check-docs.mjs` | ✅ (gating all clear) |
| `pwsh scripts/validate-docs-coverage.ps1` | ✅ 0 gaps |
