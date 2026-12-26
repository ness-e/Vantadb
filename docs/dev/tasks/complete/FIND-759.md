---
title: "FIND-759: veredicto por sitio de los unsafe de src/** y lint undocumented_unsafe_blocks"
kind: task
status: completed
description: "cada sitio unsafe tiene veredicto registrado y el lint undocumented_unsafe_blocks queda como gate warn"
---

# FIND-759: veredicto por sitio de los unsafe de `src/**` y lint `undocumented_unsafe_blocks`

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-15-backlog-codigo-workspace-3.md` (Task 11, wave 3)
- **Fuente:** plan file Task 11 · Backlog `FIND-759` (heredado de `FIND-152`, origen `FIND-149`)
- **Esfuerzo:** 🟡 4-6h
- **Prioridad:** 🟡 Media
- **Tipo:** Rust
- **Turns estimados:** 8-12
- **Medición:**
  - `rg -n 'unsafe\s*(\{|\fn |impl )' src/ -g '!**/tests/**' -g '!**/*tests.rs'` → **69** (antes) → **68** (al cerrar): la baja es **1 coincidencia de PROSA** (`vfile.rs:881`, «`unsafe impl Send + Sync` above») que se reescribió al corregir un SAFETY stale; los **sitios ejecutables en scope no cambian: 67**.
  - `rg -c '// SAFETY:' src/ -g '!**/tests/**' -g '!**/*tests.rs'` sumado → **57** (antes) → **67** (al cerrar: 10 SAFETY nuevos en scope; el 11.º está en `src/index/search/tests.rs`, fuera del scope por el glob `!**/*tests.rs`; 0 sitios ejecutables sin SAFETY).
  - `cargo clippy -p vantadb --all-targets -- -W clippy::undocumented_unsafe_blocks` → **9 warnings** (6 lib + 3 test) (antes) → **0** (al cerrar).
- **Creado:** 2026-12-15T00:00
- **last-synced:** 2026-12-15T00:00
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `unsafe impl Send/Sync` de `File` (`src/storage/vfile.rs:887,893`) habilita `Arc<File>`/`RwLock<File>` en `storage/engine`; `AlignedBytes` (`vfile_mmap.rs:563,567`) lo consume `mmap_shim` y `File::create_in_memory`; `GraphAccumulator` (`accumulator.rs:125,130`) lo consumen los algoritmos paralelos de grafo. Los kernels `unwrap_unchecked` (`index/distance/kernels.rs`, `mapper.rs`) están en el hot path de búsqueda. |
| Callees | `memmap2` (`Mmap`/`MmapMut`), `windows_sys` (Win32), `libc` (Unix/macOS), `wide` (SIMD), `dashmap`. |
| Implicaciones | Sin cambio de API pública ni de comportamiento: el cambio es configuración de lint + comentarios `// SAFETY:` (cero semántica). `[workspace.lints]` solo afecta a miembros con `[lints] workspace = true` (8 miembros; 0 unsafe en sus `src/`, medido) → el único crate afectado es `vantadb`. Riesgo: **bajo** (si un SAFETY nuevo se escribiera mal, no compila nada distinto; el lint no cambia el binario). |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/storage/vfile_mmap.rs` (667 L), `src/accumulator.rs` (320 L), `src/storage/lock.rs` (163 L), `src/hardware/mod.rs` (851 L), `src/index/serialize/file.rs` (1082 L), `src/storage/ops.rs` (724 L). De `src/index/search/tests.rs` (1429+ L) se leyó el sitio editado (`:765-803`) y su cabecera; de `src/storage/vfile.rs` las regiones de sus 6 sitios (`:270-389`, `:855-914`, `:1985-2024`, `:2115-2154`, `:2195-2248`); de `Cargo.toml` la sección `[workspace.lints.*]` (`:808-825`) y `[lints]` (`:65-66`).
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `memmap2::Mmap/MmapMut/MmapOptions`, `windows_sys::Win32::*`, `libc`, `wide`, `dashmap::DashMap`, `std::alloc`.
- **Archivos que referencian a los editados (referencias entrantes):** `rg 'AlignedBytes' src/` → `vfile_mmap.rs` + re-export en `vfile.rs`; `rg 'GraphAccumulator' src/` → `accumulator.rs` + consumidores de grafo; `rg 'MmapMut::map_mut' src/` → 4 sitios (`index/serialize/file.rs:140,313`, `index/port_impl.rs:181`, `vfile_mmap.rs` shim/test); `[workspace.lints.clippy]` lo consumen los 8 miembros con `[lints] workspace = true`.
- **Veredicto impacto:** bajo. Solo se agrega configuración de lint y comentarios; ningún `unsafe` cambia de forma, alcance ni semántica.

## Contrato

"cada sitio unsafe tiene veredicto registrado y el lint `undocumented_unsafe_blocks` queda como gate warn":
`cargo clippy -p vantadb --all-targets -- -D warnings` pasa con `undocumented_unsafe_blocks = "warn"` activo en `[workspace.lints.clippy]`, y el inventario `rg` de cierre (68 matches = 67 sitios ejecutables en scope + 1 coincidencia de prosa declarada) tiene una fila de veredicto por sitio, con 0 sitios ejecutables sin `// SAFETY:`.

## Spec (decisiones registradas por evidencia)

> No es feature-add: no agrega símbolos públicos (lint de workspace + comentarios). Las decisiones se registran igual, con alternativa y evidencia.

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Forma del gate | A) `undocumented_unsafe_blocks = "warn"` en `[workspace.lints.clippy]` (reproducible, cero código) / B) `deny` (rompe hoy 9 sitios y todo unsafe futuro) / C) script `rg` propio (mantiene el conteo, no el invariante por sitio) | A | ✅ decidido-por-evidencia: warn-first es el contrato de la fila; el lint entiende de sitios, el `rg` no. Con `-D warnings` del verify, warn escala a error: el gate es fuerte donde importa. |
| 2 | ¿Tocar unsafe en esta tarea? | A) No, solo documentar / B) Remover los `unsafe impl` redundantes de `accumulator.rs` (DashMap ya es Send+Sync) | A | ✅ decidido-por-evidencia: `core-engine.md` R-4 exige Miri para cambios de unsafe y **Miri no está disponible** en este toolchain; la fila es de veredicto, no de cambio. La redundancia queda registrada como FIND-contexto. |
| 3 | Dónde vive la tabla | A) Task file (evidencia del cierre, se archiva en `complete/`) / B) Doc nuevo en `docs/dev/references/` (más descubrible, más superficie y un índice generado que mantener) | A | ✅ decidido-por-evidencia: el gate reproducible es el lint; la tabla es evidencia de un punto en el tiempo. Un doc de 69 filas sin gate envejece igual (pre-mortem del plan). |
| 4 | Sitios de test | A) Documentarlos también (`// SAFETY: (test) …`) / B) `#[allow]` en el módulo de test | A | ✅ decidido-por-evidencia: `--all-targets -D warnings` los ve; un `allow` silencia el gate en tests, un comentario lo satisface. |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  - Ningún `unsafe` cambia de código/semántica en esta tarea: los diffs en `src/` son solo comentarios.
  - `unsafe impl Send/Sync` de `File`/`AlignedBytes`/`GraphAccumulator`: el invariante (campos Send+Sync, mutación solo por `&mut self` o locks del engine) no se toca.
  - El lint queda en `warn`, nunca `deny`/`allow`, para no bloquear el build y no silenciar el gate.
  - `[workspace.lints.clippy]` sigue siendo el único punto de configuración (sin `#[allow]` por archivo).
- **Comandos de verificación:** `cargo clippy -p vantadb --all-targets -- -D warnings` (verde con el lint activo) · `cargo nextest run --profile audit -p vantadb -E 'test(storage) or test(distance) or test(accumulator) or test(hardware) or test(serialize)'` · `cargo fmt --check` · `rg -n 'unsafe\s*(\{|\fn |impl )' src/ -g '!**/tests/**' -g '!**/*tests.rs'` → 68 al cierre (67 sitios ejecutables + 1 prosa).
- **Deuda pendiente:** los `unsafe impl Send/Sync` de `accumulator.rs:125,130` son redundantes (su único campo, `DashMap`, ya es Send+Sync): eliminarlos exige Miri/test y paga deuda → FIND-contexto, no se hace acá. Los sitios unix-only (`vfile_mmap.rs`, `lock.rs:104`) no se pueden compilar en Windows: su documentación es textual y la declara la tabla.

## Definition of Done (contrato multi-nivel)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato cumplido + `cargo clippy -p vantadb --all-targets -- -D warnings` con el lint activo + nextest acotado verde + tabla por sitio |
| **Commit** | Commit atómico, conventional `docs(unsafe): FIND-759 …`, diff limpio, verificación mecánica |
| **Release** | N/A (sin cambio user-visible ni de API; no toca crate publicable fuera del lint de desarrollo) |

## Herramientas necesarias
- Terminal Rust (`cargo clippy`/`nextest`/`fmt`)
- `codegraph_codegraph_explore` (blast radius)

**Skills cargadas (SDP):** security-and-hardening (policy pin: trust boundary unsafe/FFI) · doubt-driven-development (veredictos Send/Sync) · documentation-skill (task file + docs) · ponytail (activa vía plugin). SDP devolvió además campaign-executor, progreso, source-driven-development, incremental-implementation, test-driven-development: son el workflow que este prompt ya materializa; se cargan solo cuando su fase se ejecuta.

## Investigation Notes

- **Re-medición de la premisa (hoy, mismas órdenes que la fila):** 69 sitios (declarado 70) · 57 `// SAFETY:` (declarado 54) · top `vfile_mmap.rs` 19, `kernels.rs` 12, `vfile.rs` 7. Coincide con el Paso 0 del plan.
- **Desglose real del inventario (el `rg` de la fila no lo dice):**
  - `unsafe impl`: **6 líneas = 3 pares Send/Sync** (`accumulator.rs:125,130`, `vfile_mmap.rs:563,567`, `vfile.rs:887,893`) — la fila dice «4»; el conteo por línea da 6.
  - `unsafe fn`: **4** (`vfile_mmap.rs:93,135` `map`/`map_mut` del shim, `vfile.rs:2226` `release_mmap_vector`, `vfile_mmap.rs:303` `unsafe extern "C" fn sigbus_handler`) + 1 string de test (`utils/confidence_metrics.rs:352`) — la fila dice «8». **El patrón `rg` de la fila no matchea `unsafe extern` ni `unsafe fn` con esta sintaxis de regex** (el `\f` es form-feed): de ahí que el conteo y el desglose no cierren.
  - `unsafe extern "C" fn sigbus_handler` es un sitio ejecutable que **no** aparece en los 69: el inventario del `rg` no es completo por sí mismo.
  - **67 sitios ejecutables** = 69 matches (al discovery) − 2 coincidencias de prosa (`accumulator.rs:37` «No manual unsafe impl needed.», `vfile.rs:881` «`unsafe impl Send + Sync` above»). Al cierre el `rg` da 68: `vfile.rs:881` se reescribió al corregir el SAFETY stale, así que queda 68 − 1 prosa (`accumulator.rs:37`) = **67 sitios ejecutables, sin cambio**. Coincide con los 67 pointers de `FIND-149`.
- **Lint real (medido, no estimado; líneas de ANTES del cambio):** `cargo clippy -p vantadb --all-targets -- -W clippy::undocumented_unsafe_blocks` → **9 warnings**: `accumulator.rs:126`, `hardware/mod.rs:269`, `index/serialize/file.rs:308`, `storage/lock.rs:82,83`, `storage/vfile_mmap.rs:564` (lib) + `index/search/tests.rs:796`, `storage/ops.rs:605,675` (test). La ventana de 10-12 líneas sobrecontaba el hueco (`vfile_mmap.rs:654` no compila con `memmap2` default; `lock.rs:96` es unix-only): el lint es la medida canónica.
- **Inventario previo** (`docs/dev/reviews/2026-12-11-auditoria-completa-9-agentes.md:355-363`): 3 huecos genuinos (`index/serialize/file.rs:304` → hoy `:313`, `hardware/mod.rs:269` → hoy `:272`, `storage/lock.rs:96` → hoy `:104`). El de `file.rs` y `hardware` los confirma el lint; `lock.rs:96` solo existe en builds unix → se documenta igual.
- **Contrato heredado** (`docs/dev/avance/activo/core-engine.md:1708-1721`, `FIND-152`): «un recuento no prueba nada; el contrato es el veredicto por sitio». Esta tabla es ese veredicto.
- **Miri:** NO disponible en este toolchain (declarado, no intentado). No hay cambio de unsafe que lo exija: el diff de `src/` es solo comentarios.
- **Medio-4 previo** (auditoría): el SAFETY de `serialize/file.rs:140` solo afirma cobertura del header. Se conserva (no es hueco del lint) y se registra como `JUSTIFICADO-DÉBIL` en la tabla.

## Veredicto por sitio (entregable)

> Variantes: `align_to`/`align_to_mut` (reinterpretación de slices) · `from_raw_parts` (puntero→slice) · `unchecked-kernel` (`unwrap_unchecked` sobre `chunks_exact(N)`) · `mmap` (`Mmap`/`MmapMut`) · `ffi-win32`/`ffi-libc`/`ffi-mach` (llamadas al SO) · `signal` (handler/layout) · `alloc` (allocación cruda propia) · `send-sync` (`unsafe impl`) · `unsafe-fn` (contrato `# Safety` del caller).
> SAFETY: ✅ documentado antes del cambio · 🆕 faltaba y se añadió en este cambio · n/a test-only/prosa.

### `src/storage/vfile_mmap.rs` (19 matches + 1 `unsafe extern fn` fuera del patrón)

| Línea | Variante | SAFETY | Veredicto | Invariante |
|-------|----------|--------|-----------|------------|
| 225 | mmap | ✅ :218 | JUSTIFICADO | `file` es handle válido de tamaño validado; `File` dueña del mapping y lo reemplaza junto con él. |
| 247 | mmap | ✅ :243 | JUSTIFICADO | Igual que 225 + un solo mapping escribible vivo por región. |
| 271 | signal | ✅ :268 | JUSTIFICADO | `sigaction` una vez (`Once`); handler async-signal-safe; `zeroed` de POD. |
| 303 | unsafe-fn (`extern "C"`) | ✅ `# Safety` :286 | JUSTIFICADO | Handler SIGBUS registrado por `sigaction`; solo stores atómicos y `_exit`; nunca retorna (ERR-002). Fuera del patrón `rg`. |
| 312 | signal | ✅ :310 | JUSTIFICADO | `siginfo` no nulo dentro del handler SIGBUS (garantía de `sigaction`). |
| 319 | ffi-libc | ✅ :315 | JUSTIFICADO | `_exit` es async-signal-safe y no retorna; última sentencia del handler. |
| 348 | ffi-libc | ✅ :345 | JUSTIFICADO | `sysconf(_SC_PAGESIZE)` devuelve positivo; sin heap/locks retenidos. |
| 370 | ffi-libc | ✅ :365 | JUSTIFICADO | `mincore` async-signal-safe; `chunk_addr` alineado, `chunk_len` acotado, buffer válido (macOS). |
| 382 | ffi-libc | ✅ :378 | JUSTIFICADO | Mismo contrato que 370 (otra firma de puntero). |
| 410 | ffi-win32 | ✅ :408 | JUSTIFICADO | `GetCurrentProcess` pseudo-handle, sin fallo ni cleanup. |
| 414 | ffi-win32 | ✅ :411 | JUSTIFICADO | `PSAPI_WORKING_SET_EX_INFORMATION` POD: `zeroed` es válido. |
| 429 | ffi-win32 | ✅ :425 | JUSTIFICADO | `QueryWorkingSetEx` síncrona; pseudo-handle y buffer de tamaño exacto. |
| 434 | ffi-win32 | ✅ :432 | JUSTIFICADO | El kernel inicializó la entrada; leer `Flags` es POD inicializado. |
| 491 | alloc | ✅ :487 | JUSTIFICADO | `layout` válido (len>0, align 4 potencia de 2); `alloc_zeroed` o null (chequeado); Drop libera con el mismo layout. |
| 501 | from_raw_parts | ✅ :499 | JUSTIFICADO | `ptr` es asignación viva de exactamente `len` bytes, prestada por `&self`. |
| 512 | from_raw_parts | ✅ :509 | JUSTIFICADO | `&mut self` ⇒ único préstamo vivo; slice mut sobre toda la asignación. |
| 548 | alloc | ✅ :542 | JUSTIFICADO | `dealloc` con el layout exacto de la asignación de `zeroed`; `len` inmutable. |
| 563 | send-sync | ✅ :558 | JUSTIFICADO | `AlignedBytes` posee en exclusiva su buffer; sin mutación sin `&mut self`; sin interior mutability. |
| 567 | send-sync | 🆕 | JUSTIFICADO | Mismo invariante que 563 (el comentario previo solo cubría `Send`). |
| 660 | mmap | 🆕 n/a test | TEST-ONLY | `#[cfg(not(feature = "memmap2"))]` en `mod tests`: fichero recién creado y dimensionado; el shim documenta su `# Safety`. |

### `src/storage/vfile.rs` (6 sitios)

| Línea | Variante | SAFETY | Veredicto | Invariante |
|-------|----------|--------|-----------|------------|
| 367 | from_raw_parts | ✅ :363 | JUSTIFICADO | `data` tiene ≥ `len.div_ceil(8)` words ⇒ rango dentro de la asignación; todo bit pattern es `u8` válido; préstamo `&self`. |
| ~~881~~ | — | n/a | NO-SITIO (eliminado) | Era prosa: «`unsafe impl Send + Sync` above». El comentario se reescribió en este cambio (era stale: citaba un `AtomicBool` inexistente) y la línea ya no existe; por eso el `rg` de cierre da 68, no 69. |
| 887 | send-sync | ✅ :878 | JUSTIFICADO-DÉBIL | Campos Send verificados contra el struct (`vfile.rs:825-876`): `Option<StdFile>`, `FileMap`, `PathBuf`, escalares, y bajo `encryption` `Arc<VFileCrypto>`, `Mutex<DecryptCache>`, `OnceLock<SegmentMirror>`, `Option<Cipher>`; no verificable por compilador → confianza media (sin Miri). |
| 893 | send-sync | ✅ :888 | JUSTIFICADO-DÉBIL | Igual que 887: `memmap2` declara sus mappings `Sync`, `Mutex`/`OnceLock`/`Arc` sincronizan; el engine serializa el acceso lectura/escritura con `RwLock<File>`. |
| 2013 | align_to | ✅ :2008 | JUSTIFICADO | Transmute del middle slice: todo bit pattern es `f32`; base del mirror 8-alineada y offset 64 ⇒ 4-alineado; guard `words.len() == …`. |
| 2141 | align_to | ✅ :2134 | JUSTIFICADO | Igual que 2013 sobre el blob desencriptado; guard `words.len() != len` → `None`. |
| 2236 | unsafe-fn + ffi-libc | ✅ :2233 + `# Safety` :2224 | JUSTIFICADO | Caller garantiza `mmap_ptr + offset + len` dentro del mapping y sin unmap concurrente; `madvise` no invalida el mapping. |

### `src/index/distance/kernels.rs` (12)

| Líneas | Variante | SAFETY | Veredicto | Invariante |
|--------|----------|--------|-----------|------------|
| 68, 72, 105, 109, 138, 142, 177, 181, 212, 216, 246, 250 | unchecked-kernel | ✅ por sitio | JUSTIFICADO | `chunks_exact(8|16)` garantiza `chunk.len() == N` ⇒ `<&[f32; N]>::try_from` no puede fallar; `unwrap_unchecked` solo evita el branch. Clase (a) ya cerrada en `FIND-152`. |

### `src/index/distance/mapper.rs` (2)

| Líneas | Variante | SAFETY | Veredicto | Invariante |
|--------|----------|--------|-----------|------------|
| 75, 121 | unchecked-kernel | ✅ por sitio | JUSTIFICADO | `chunks_exact(8)` ⇒ `q_chunk.len() == 8`; mismo invariante que kernels. |

### `src/index_port.rs` (4)

| Línea | Variante | SAFETY | Veredicto | Invariante |
|-------|----------|--------|-----------|------------|
| 261 | align_to | ✅ :257 | JUSTIFICADO | `u8` sin bit patterns inválidos y align 1 ≤ 8 ⇒ prefix/suffix vacíos; se recorta a `len`. |
| 283 | align_to | ✅ :276 | JUSTIFICADO | `f32` válido para todo bit pattern; `start` múltiplo de 4 sobre base 8-alineada; guard `words.len() != count`. |
| 294 | align_to_mut | ✅ :292 | JUSTIFICADO | Igual que 261 en la variante mutable. |
| 336 | align_to | ✅ :332 | JUSTIFICADO | Base page-aligned + `vector_offset` 4-alineado (guard central de `read_header`); guard `words.len()`. |

### `src/storage/lock.rs` (4)

| Línea | Variante | SAFETY | Veredicto | Invariante |
|-------|----------|--------|-----------|------------|
| 76 | ffi-win32 | ✅ :75 | JUSTIFICADO | `OpenProcess` con permiso de query; handle nulo chequeado. |
| 85 | ffi-win32 | 🆕 | JUSTIFICADO | Handle no nulo con `PROCESS_QUERY_LIMITED_INFORMATION` (lo que pide `GetExitCodeProcess`); `exit_code` out-param `u32` válido. |
| 88 | ffi-win32 | 🆕 | JUSTIFICADO | Handle propio cerrado exactamente una vez en la rama. |
| 104 | ffi-libc | 🆕 | JUSTIFICADO | `kill(pid, 0)` solo sondea existencia (señal 0 nunca se entrega), no desreferencia nada; `EPERM` = existe con otro dueño (manejado). Unix-only: el lint no lo ve en Windows. |

### `src/storage/ops.rs` (4)

| Línea | Variante | SAFETY | Veredicto | Invariante |
|-------|----------|--------|-----------|------------|
| 126 | from_raw_parts | ✅ :124 | JUSTIFICADO-DÉBIL | `&[u64]`→`&[u8]` de `len*8` = tamaño exacto, alineación 8→1, lifetime del préstamo; el comentario no enuncia el pin LE (existe en `vfile.rs:388-389`) ni usa `checked_mul` (BAJO-1 previo, no UB real). |
| 135 | from_raw_parts | ✅ :134 | JUSTIFICADO | `&[i8]`→`&[u8]` bit a bit idéntico, misma longitud, alineación 1. |
| 608 | align_to | 🆕 n/a test | TEST-ONLY | `mod tests`: todo bit pattern es `u64`; `align_to` maneja la alineación; bytes inicializados. |
| 681 | align_to | 🆕 n/a test | TEST-ONLY | `mod tests`: todo bit pattern es `f32`; mismo argumento. |

### `src/accumulator.rs` (3 matches = 2 sitios + 1 prosa)

| Línea | Variante | SAFETY | Veredicto | Invariante |
|-------|----------|--------|-----------|------------|
| 37 | — | n/a | NO-SITIO | Prosa: «No manual unsafe impl needed.» (contradice a 125/130: son redundantes). |
| 125 | send-sync | ✅ :123 | JUSTIFICADO | Único campo `DashMap<u128, AtomicU64>`: ya es Send+Sync; sin estado mutable sin sincronizar. |
| 130 | send-sync | 🆕 | JUSTIFICADO | Igual que 125 (redundante con la auto-derivación; eliminarlo exige Miri → FIND-contexto). |

### `src/hardware/mod.rs` (3)

| Línea | Variante | SAFETY | Veredicto | Invariante |
|-------|----------|--------|-----------|------------|
| 252 | ffi-libc | ✅ :251 | JUSTIFICADO | `sysctlbyname("hw.memsize")` estable; escribe en un `u64` POD (macOS-only). |
| 272 | ffi-win32 | 🆕 | JUSTIFICADO | `MEMORYSTATUSEX` es POD de enteros: `zeroed` válido; `dwLength` se setea antes de `GlobalMemoryStatusEx`. |
| 275 | ffi-win32 | ✅ :274 | JUSTIFICADO | `GlobalMemoryStatusEx` rellena el POD zeroed con `dwLength` correcto. |

### Resto de ficheros (12 filas)

| Fichero:línea | Variante | SAFETY | Veredicto | Invariante |
|---------------|----------|--------|-----------|------------|
| `index/graph/prefetch.rs:14` | ffi-libc | ✅ :12 | JUSTIFICADO | `madvise` async-signal-safe; puntero+len del mmap propio; rangos inválidos los ignora el kernel. |
| `index/graph/prefetch.rs:30` | ffi-win32 | ✅ :27 | JUSTIFICADO | Pseudo-handle válido; `PrefetchVirtualMemory` best-effort con rango validado. |
| `index/graph/types.rs:124` | mmap | ✅ :122 | JUSTIFICADO | `file` es handle abierto válido; `Mmap::map` valida y devuelve `Err`. |
| `index/port_impl.rs:181` | mmap | ✅ :179 | JUSTIFICADO | `path` contiene la imagen completa (`data.len()`), `map_mut` valida; reemplaza el mapping previo. |
| `index/serialize/file.rs:140` | mmap | ✅ :137 | JUSTIFICADO-DÉBIL | El comentario solo cubre el header (`file_len >= 64`); el invariante real es que el fichero completo está escrito (write_atomic) y `File` mantiene el mapping mientras vive. |
| `index/serialize/file.rs:313` | mmap | 🆕 | JUSTIFICADO | `path` recién escrito atómicamente (`:290`) y reabierto read+write; `map_mut` valida; el mapping nuevo reemplaza al anterior (`:315`). |
| `metrics/core/mod.rs:525` | ffi-mach | ✅ :522 | JUSTIFICADO | `mach_task_self` puerto válido; `task_info` escribe POD zeroed con `count` correcto; fallo por `kr`. (macOS-only) |
| `metrics/core/mod.rs:550` | ffi-win32 | ✅ :547 | JUSTIFICADO | Pseudo-handle; `GetProcessMemoryInfo` escribe POD con tamaño exacto; fallo por retorno. |
| `node/vector_data.rs:176` | align_to | ✅ :172 | JUSTIFICADO | Mmap base 4-alineada (memmap2 page-aligned / shim align 4); `f32` válido; guard `aligned.len() != len` → `None`. |
| `node/vector_data.rs:460` | mmap | ✅ :458 n/a test | TEST-ONLY | Test: `file` abierto válido; `Mmap::map` valida. |
| `storage/engine/maintenance.rs:403` | unsafe-fn | ✅ :400 | JUSTIFICADO | Bounds check previo garantiza el rango del mmap; `release_mmap_vector` documenta el contrato del caller. |
| `index/search/tests.rs:799` | align_to | 🆕 n/a test | TEST-ONLY | Test: rango 4-alineado del mapping, bytes inicializados, `f32` válido. (Fichero fuera del scope del `rg` de la fila: lo excluye `!**/*tests.rs`.) |

**Resumen:** en scope (67 sitios ejecutables del `rg`): **59 JUSTIFICADO · 4 JUSTIFICADO-DÉBIL** (`vfile.rs:887,893`, `ops.rs:126`, `serialize/file.rs:140`) **· 4 TEST-ONLY · 0 GAP · 1 NO-SITIO** (`accumulator.rs:37`). Fuera del scope/patrón: `vfile_mmap.rs:303` (`unsafe extern fn`) JUSTIFICADO con `# Safety` y `index/search/tests.rs:799` TEST-ONLY (glob `!**/*tests.rs`) → **total 69 sitios ejecutables: 60 JUSTIFICADO · 4 DÉBIL · 5 TEST-ONLY**. `unsafe impl Send/Sync`: 3 pares con invariante escrito (2 pares con confianza media: no verificables por compilador; Miri no disponible).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — inventario y lint medidos; desglose real verificado |
| Pendientes de ejecución (downhill) | 0 — Step 4 cerrado (re-review P2-01 ✅ + commit local) |
| % completado | 100% |

## Steps

### Step 1: Inventario + tabla de veredicto por sitio
- **Archivos:** `docs/dev/tasks/FIND-759.md`
- **Acción:** poblar la tabla por sitio (hecha en este task file) a partir de la re-medición y la lectura de los 16 ficheros; documentar el desglose real (6 `unsafe impl` = 3 pares, 4 `unsafe fn`, 1 fuera del patrón, 2 prosa al discovery / 1 al cierre).
- **Verify:** `rg -n 'unsafe\s*(\{|\fn |impl )' src/ -g '!**/tests/**' -g '!**/*tests.rs'` → 68 al cerrar (69 antes) y cada línea del output joinea con una fila de la tabla (la única coincidencia de prosa restante, `accumulator.rs:37`, está declarada NO-SITIO).
- **Estado:** ✅ COMPLETED

### Step 2: Activar `undocumented_unsafe_blocks` como warn
- **Archivos:** `Cargo.toml` (`[workspace.lints.clippy]`)
- **Acción:** agregar `undocumented_unsafe_blocks = "warn"` con comentario que cita R-4 y este task file.
- **Verify:** `cargo clippy -p vantadb --lib -- -D warnings` → RED observado (líneas de entonces): 6 warnings promovidos a error (`accumulator.rs:126`, `hardware/mod.rs:269`, `index/serialize/file.rs:308`, `storage/lock.rs:82,83`, `storage/vfile_mmap.rs:564`) hasta el Step 3.
- **Estado:** ✅ COMPLETED

### Step 3: Documentar los sitios sin SAFETY (solo comentarios)
- **Archivos:** `src/accumulator.rs`, `src/hardware/mod.rs`, `src/index/serialize/file.rs`, `src/storage/lock.rs`, `src/storage/vfile_mmap.rs`, `src/storage/ops.rs`, `src/index/search/tests.rs`
- **Acción:** añadir `// SAFETY:` con el invariante de la tabla (sin tocar código). El lint exige el prefijo literal `SAFETY:`: la primera pasada con `SAFETY (test):` seguía en rojo → reescrita a `SAFETY: (test)`.
- **Verify:** `cargo clippy -p vantadb --all-targets -- -D warnings` → GREEN (exit 0, 0 warnings del lint; 50,15 s).
- **Estado:** ✅ COMPLETED

### Step 4: Cierre — verify full acotado, review P2-01, commit
- **Archivos:** `docs/dev/tasks/FIND-759.md`, `Cargo.toml`, `src/**`
- **Acción:** re-medir la premisa, OCR delegation, review por `vanta-review` (agente distinto), actualizar task file y commit local con `dev-tools/git-commit-isolated.ps1`.
- **Verify:** fmt ✅ · clippy all-targets `-D warnings` ✅ · nextest acotado ✅ 184/184 (rojo ajeno `deserialize_truncated_never_panics` atribuido) · OCR ✅ · review P2-01 ✅ approve (ronda 2) · commit local `git-commit-isolated` (sin push).
- **Estado:** ✅ COMPLETED

## Dependencias
- Ninguna (wave 3, sin bloqueantes).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** `vanta-review` (subagente en contexto distinto; implementador `vanta-worker`), tier **adversarial** (el diff toca `src/storage/**`). Dos rondas sobre la misma sesión de review.
- **Premisa (H-07):** confirmada por el revisor, re-ejecutada por él mismo: `rg` del inventario → 68 al cierre (67 sitios ejecutables + 1 prosa; 69 al discovery), `rg -c '// SAFETY:'` → 67, `undocumented_unsafe_blocks = "warn"` en `Cargo.toml:831`, `cargo clippy -p vantadb --all-targets -- -D warnings` → exit 0. H-02: el delta 69→68 es la coincidencia de prosa `vfile.rs:881` reescrita; el inventario ejecutable no cambia → **no es premisa refutada** (dictamen del revisor).
- **Enfoque:** warn-first lint + documentación por sitio, sin tocar código unsafe (Miri no disponible); la tabla es evidencia de cierre, el gate reproducible es el lint. Alternativas evaluadas y descartadas: `deny` (fuera de contrato), script `rg` propio (no entiende invariantes), doc vivo en `references/` (sin gate, envejece igual).
- **Cómo se probó (evidencia real, no auto-reporte):** el revisor re-corrió los 4 comandos de premisa y el join tabla↔`rg` (0 missing en 16 secciones; extras declarados `vfile_mmap.rs:303` fuera del patrón y `vfile.rs:881` tachado). Ronda 1 → ❌ cambios requeridos (2 High: 12 líneas pre-cambio; SAFETY de `File` con un `AtomicBool` inexistente; 2 Medium: conteos, auto-referencia `:310`; 2 Low). Correcciones aplicadas (líneas regeneradas, SAFETY reescrito contra los campos reales del struct, conteos 59/4/4 + 60/4/5, `:315`, glob `!**/*tests.rs`) → Ronda 2 → **✅ approve**, con 4 Low residuales corregidos antes del commit.
- **Checklist anti-hábitos tóxicos:** PASS en la ronda 2. Ronda 1 marcó «declared done without checking acceptance criteria» (Step 1 Verify con la tabla desalineada) y «copied claims without citation» (el `AtomicBool`): ambos corregidos. Sin salidas inventadas (el revisor re-ejecutó todo), falla ajena atribuida (`index::core::tests::deserialize_truncated_never_panics`), límites declarados (Miri, unix-only, `campaign_verify_cmd` -1 por `FIND-173`), sin retry loops ni pasos huérfanos, SDP cubierto.
- **Veredicto:** ✅ **approve** (ronda 2; `VEREDICTO: ✅ approve`).

## Verificación ejecutada

| Comando | Resultado |
|---------|-----------|
| `cargo fmt --check` | ✅ exit 0 (re-corrido tras las correcciones del review) |
| `cargo clippy -p vantadb --all-targets -- -D warnings` (con el lint activo) | ✅ exit 0, 50,15 s / 1m37 s tras correcciones, 0 warnings |
| Join `rg` de cierre ↔ tabla (script: cada línea del `rg` debe existir como fila) | ✅ 0 MISSING en los 16 ficheros; EXTRA esperados y declarados: `vfile_mmap.rs:303` (fuera del patrón `rg`) y `vfile.rs:881` (fila tachada: prosa eliminada) |
| `cargo clippy -p vantadb --all-targets -- -W clippy::undocumented_unsafe_blocks` | 9 warnings antes → 0 después |
| `rg -n 'unsafe\s*(\{|\fn |impl )' src/ -g '!**/tests/**' -g '!**/*tests.rs'` | 69 antes → **68** después (delta = 1 coincidencia de prosa reescrita; sitios ejecutables 67 sin cambio) |
| `rg -c '// SAFETY:' …` (suma en el mismo scope) | 57 antes → 67 después |
| `cargo nextest run --profile audit -p vantadb -E 'test(accumulator) or test(serialize) or test(lock) or test(vfile) or test(hardware)' --build-jobs 2` | ❌ 1 falla AJENA: `index::core::tests::deserialize_truncated_never_panics` (`src/index/core.rs:269`, «Expected Err for truncated input at 5164/5173 bytes, got Ok») — rojo pre-existente documentado en `FIND-283.md:142,167` y `FIND-1103.md:159`; `src/index/core.rs` no está modificado por esta tarea |
| Misma corrida excluyendo el rojo ajeno (`… and not test(deserialize_truncated_never_panics)`) | ✅ **184 run: 184 passed**, 3188 skipped (filtro del perfil) |
| `node scripts/docs/check-links.mjs` | ✅ exit 0 (2 wikilinks preexistentes dentro de budget) |
| `node scripts/docs/check-docs.mjs` | ❌ exit 1 por `docs/dev/tasks/complete/FIND-173.md` sin frontmatter (fichero de otro carril, no tocado) |
| `node scripts/docs/gen-index.mjs --check` | ❌ exit 1: `docs/index.md`/`llms.txt` stale por cierres de otros carriles; regenerar tocaría `llms.txt` (prohibido, WIP ajeno) → se declara, no se toca |
| `pwsh scripts/validate-docs-coverage.ps1` | ❌ exit 1 por gaps preexistentes ajenos (`src/config.rs` 4/92, `src/error.rs` `AdmissionRejected`, drift del espejo de skills) en ficheros no modificados |
| `pwsh dev-tools/ocr-review.ps1 -Format json` | ✅ spec generada (grupos 5 y 6 cubren los ficheros tocados; el script delega, no emite findings) |
| `campaign_verify_cmd command="cargo fmt --check"` | ❌ exit `-1` sin salida (bug del server, `FIND-173`) → el verify se corrió por shell |

## Notas
- Zona exclusiva: `src/**` + `Cargo.toml` (lints). Ficheros prohibidos (WIP ajeno) no tocados: `docs/dev/reviews/2026-12-11-auditoria-completa-9-agentes.md` (solo lectura), `docs/pipeline-state.json`, el plan file, `docs/dev/Backlog.md`, `llms.txt`.
- El plan declaró `todas se ejecutan`: la premisa se re-define con evidencia (69/57 confirmado; desglose de unsafe fn/impl corregido), no se descarta.
- Miri: no disponible en el toolchain → declarado, no intentado; el diff no cambia unsafe.
- `campaign_update_task_state` no se usa al cierre: escribe recitation en el plan file, que es WIP de otro carril (mismo criterio que `FIND-1055`).
