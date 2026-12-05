---
title: "FIND-509: read_header reports a decryption failure as 'no header'"
kind: task
status: completed
description: "`read_header` colapsaba a `None` tanto la ausencia de header como un fallo de descifrado o de validacion (INV-024), asi que un fichero corrupto se leia como benigno. `try_read_header` devuelve `Result<Option<_>>` con causa y offset; `read_header` queda como proyeccion laxa documentada. Aditivo, 4 lineas de golden, sin break."
---

# FIND-509: `read_header` republica un fallo de descifrado como "no hay header"

## Metadata
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-509`, core · Media · 1d)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-509` (+ confirmación de la auditoría FFI del 2026-10-21, L3/L4/M9)
- **Esfuerzo:** 🟡 1 d
- **Prioridad:** 🟡 Media
- **Tipo:** bug-fix (formato on-disk / contrato de API, aditivo — sin break)
- **Creado:** 2026-12-05T00:00
- **last-synced:** 2026-12-05T00:00
- **Estado:** ✅ COMPLETED
- **Medición:** `cargo nextest run --profile audit -p vantadb -E 'test(vfile) or test(header)' --build-jobs 4` → **antes 62/62 passed** (el defecto vive en un test que pasa: `test_vfile_read_header_rejects_misaligned_vector_offset`, `src/storage/vfile.rs:2320` en HEAD, afirma `.is_none()` sobre una cabecera corrupta) → **después 66/66** (62 + 4 nuevos) en default features. Con `--features encryption -E 'test(vfile) or test(header) or test(encrypted)'` → **116/116** (115 + `encrypted_zero_length_prefix_is_absent_on_the_cache_path`, que cubre la rama `blob_len == 0`; prueba de mutación: borrar esa rama lo pone rojo). Sin claim numérico de rendimiento: `Medición` del plan = no-aplica.
- **Incógnitas (uphill):** 0
- **Pendientes (downhill):** 1 — los 7 call sites de producción que siguen usando la forma laxa (archive/engine, ver §Deuda).

## Hipótesis (CONFIRMADA — el `None` viene de la firma, no del offset)

`src/storage/vfile.rs:1246` (**en HEAD**, `read_header`):

```rust
return self.read_header_encrypted(offset).ok().flatten();
```

`read_header_encrypted` (`:1734`) **sí** devuelve `Result<Option<DiskNodeHeader>>` y el error está construido con causa y offset (`header_from_blob`, `:1916-1933`: *"node record at offset {offset} decrypts to N bytes …"*; `read_record_bytes`, `:1879-1911`: *"node record at offset {offset} declares an impossible blob length"*; el AEAD falla a `EncryptionKeyRejected`). El `.ok()` lo tira y la firma `Option<DiskNodeHeader>` (`:1237`) no tiene otra salida. **El defecto es la firma**, no el offset — la hipótesis de la fila se sostiene.

Segunda mitad, no cifrada: `:1261-1264` también colapsa a `None` el único guard de validación que tiene una cabecera en claro (`vector_offset` no múltiplo de 4, INV-024 M-1). El test que lo pina hoy (`:2320-2335`) **afirma el defecto**: `assert!(vf.read_header(STORAGE_ALIGNMENT).is_none())` sobre un fichero con cabecera.

Tercera pata (`layer.rs`, `madvise`): `src/index/search/layer.rs:207-212` usa `h.vector_offset` como **dirección de fichero** dentro del mmap. En un segmento cifrado ese campo vale `ENCRYPTED_PAYLOAD_OFFSET` (`= 64`, `vfile.rs:124`) y apunta al bloque de cabecera del fichero, no al payload: el hint se vuelve inútil (sin impacto de correctitud — el finding ya lo declara).

## Blast Radius

`rg -n 'read_header' src/` → **12 ficheros**. Dentro del crate la superficie es `File::read_header` (`pub`, golden `tests/api/public-api.txt:3861,7802,7812`) y el trait `VectorStoreRef::read_header` (`src/index_port.rs:82`, `pub trait`).

| Caller | Qué hace hoy con `None` | ¿Depende de que "corrupto" sea indistinguible de "ausente"? |
|--------|-------------------------|------------------------------------------------------------|
| `src/index/search/layer.rs:61,231` (entry points y candidatos) | `kind = None` ⇒ no es FULL (se puntúa desde memoria) y `eligible = false` (`:102,283`) ⇒ **el candidato desaparece de los resultados** | **Sí — el defecto silencioso más caro.** En la zona: se documenta; el canal de error no existe (`search_layer -> BinaryHeap`, sin `Result`) |
| `src/index/search/layer.rs:180` (prefetch) | no prefetchea | No: saltarse el hint es benigno. **Corregido aquí** (skip si el segmento está cifrado) |
| `src/storage/archive.rs:120,194,230,332,367,503` | corta el scan / trata el slot como vacío | **Sí** (una cabecera corrupta truncaría la compactación) — fuera de zona ⇒ §Deuda |
| `src/storage/engine/get.rs:274-281,386,851` | `Ok(None)` ⇒ "nodo ausente" (`NodeNotFound`/skip) | **Sí** — fuera de zona ⇒ §Deuda |
| `src/storage/engine/{init,maintenance,ops,txn}.rs` | `if let Some` ⇒ skip/stop del scan | Mismo caso, fuera de zona |
| `src/storage/vfile.rs:1332` (`set_tombstone`) | `Ok(false)` = "no hay nodo" | **Sí y en zona** ⇒ migrado a la forma estricta |
| `vantadb::storage::vfile::File::read_header` (consumidores externos: `vantadb-pro`, audit FFI L3) | deciden "no nodo" | **Sí**, pero cambiar la firma es breaking ⇒ ver §Spec D1 |

**Veredicto:** el cambio es **aditivo** (método nuevo + un método de trait con default), **no breaking**: ningún caller existente cambia de tipo ni de comportamiento. `read_header` conserva `Option` y su semántica laxa, ahora documentada y con la forma estricta al lado. Por eso **no** se dispara Gate D.

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos o en los rangos indicados):**
  - `src/storage/vfile.rs` (3080 L en HEAD) — `read_header` (1237-1266), `read_header_encrypted` (1734-1739), `read_node_encrypted` (1742-1754), `decrypt_blob` (1810-1871), `read_record_bytes` (1879-1911), `header_from_blob` (1916-1933), `header_from_plaintext` (1961-1972), `build_mirror` (1655-1715), `mirror_plaintext` (1640), `set_tombstone` (1330-1370), `impl VectorStoreRef for File` (1978-2049), y el módulo de tests (2640-3080)
  - `src/index/search/layer.rs` (1-360) — `search_layer`, los dos `read_header`, el bloque `should_prefetch` (172-219)
  - `src/index_port.rs` (1-120) — `pub trait VectorStoreRef`, `read_full_vector`, `read_full_vector_shared`
  - `src/node/disk.rs` (1-77) — `DiskNodeHeader` (`repr(C, align(64))`, 64 B, `FromBytes` infalible para 64 B) — **sólo lectura: es zona de FIND-545**
  - `src/error.rs` (134-463) — `Error` `#[non_exhaustive]`, `EncryptionKeyRejected`/`EncryptionCorrupt`, `Error::storage_corrupted`
  - `src/storage/vfile_crypto.rs` (200-360) — `open_node` y el mapeo `DecryptionFailed → EncryptionKeyRejected`
  - `src/index/flat.rs:546-560` — el otro implementor de `VectorStoreRef` (test store)
  - `tests/api/public_api.rs` (1-40) y `tests/api/public-api.txt` (3861, 7802-7812) — gate de superficie
- **Referencias hacia dentro:** `File` vive en `pub mod vfile` bajo `pub mod storage` (`src/storage/mod.rs:7`, `src/lib.rs:162`) ⇒ `try_read_header` entra al golden. `VectorStoreRef` es `pub trait` (`src/lib.rs:118`) ⇒ `is_encrypted` entra al golden con default.
- **Referencias salientes:** `crate::storage::vfile_crypto::{ARTIFACT, RECORD_PREFIX_LEN, TAG_LEN, segment_identifier}`, `crate::error::Error`, `crate::node::DiskNodeHeader`, `zerocopy::FromBytes`.
- **Búsqueda global del patrón:** `rg -n 'read_header' src/ benches/ vantadb-python/ vantadb-node/ vantadb-wasm/ vantadb-mcp/` → 12 ficheros, todos dentro de `src/`; ningún binding expone `File::read_header` (la superficie de bindings es `Client`, no `File`). `git grep -c 'read_header' HEAD -- src` → 99 hits (tests incluidos).
- **Veredicto impacto:** **bajo**. Un método nuevo + un default de trait + 3 líneas en `layer.rs`; ningún contrato existente cambia. El riesgo es de **semántica** (una cabecera corrupta ahora puede ser `Err` en quien use la forma estricta), no de compilación.

## Spec

No es feature-add: el defecto es un colapso de errores. Decisiones por evidencia:

| # | Decisión | Opciones | Resuelto |
|---|----------|----------|----------|
| 1 | ¿Cambiar la firma de `File::read_header` a `Result<Option<_>>`? | (a) sí, breaking; (b) no: añadir la forma estricta al lado | ✅ **(b)**. `read_header` es superficie pública con **7 call sites de producción fuera de la zona** (`archive.rs`, `engine/*`), en una wave de 6 carriles paralelos: el cambio breaking obliga a tocar 10+ ficheros ajenos y a un `fix!` con Gate D. La fila pide *separar* los dos casos, no forzar a cada caller a manejar el error. (a) queda como migración declarada (§Deuda). |
| 2 | Contrato de la forma estricta | (a) `Result<Option<_>>`; (b) `Result<_>` (el vacío también es error) | ✅ **(a)**. "No hay registro en ese offset" es un estado **normal** (segmento preasignado: el prefijo `[u32 blob_len]` en 0 marca el fin de la región escrita, `build_mirror:1681-1693`). Convertirlo en error rompería todo scan por cursor. `Ok(None)` = ausente; `Err` = **hay** registro y no se pudo decodificar/descifrar/validar. |
| 3 | Qué error para cada causa | — | Reutiliza los existentes, cada uno ya nombra el offset: `EncryptionCorrupt{artifact, detail}` (blob imposible/truncado/cabecera inválida), `EncryptionKeyRejected{artifact}` (AEAD no autentica — se le añade ` at node offset N`, el único que no llevaba offset), `Validation{field:"offset"}` (slot no alineado) y `Io(InvalidData)` en claro (sin la feature). Ninguna variante nueva. |
| 4 | ¿Migrar `layer.rs` a la forma estricta? | (a) sí, con lo que el error se pierde igual (no hay canal); (b) sólo corregir el `madvise` | ✅ **(b)**. `search_layer -> BinaryHeap` no puede devolver `Err`; migrar el `read_header` de candidatos movería el mismo `None` una capa más abajo. La pata (c) del finding —el hint `madvise` con `vector_offset` en-blob— sí es corregible y se corrige. La política de "cabecera corrupta oculta el nodo" se declara en §Deuda. |
| 5 | ¿Cómo sabe `layer.rs` que el segmento está cifrado? | (a) comparar `h.vector_offset == ENCRYPTED_PAYLOAD_OFFSET`; (b) `VectorStoreRef::is_encrypted()` con default `false` | ✅ **(b)**. (a) acopla el hint a un valor mágico que FIND-545 va a documentar/renombrar; (b) es la pregunta real y el default deja intactos los demás implementadores (`src/index/flat.rs:546`). Coste: una línea en `index_port.rs` (seam obligado de `layer.rs`) y una línea del golden. |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:**
  1. **Ningún byte del formato on-disk cambia** (`VFILE_VERSION = 2`, `VFILE_ENCRYPTED_VERSION = 4`, `ENCRYPTED_PAYLOAD_OFFSET = 64`, orden `[u32 blob_len][12B nonce][ct‖tag]`): esta tarea no toca el writer.
  2. `read_header` conserva **exactamente** el comportamiento de HEAD (`None` en cualquier fallo) — varios scans dependen de ello mientras no migren.
  3. `Ok(None)` de la forma estricta significa **ausente**, nunca "no pude": un prefijo `blob_len == 0` y un offset fuera del mapping son `Ok(None)`; el resto de fallos son `Err`.
  4. El bloque de descifrado (`decrypt_blob`) sigue corriendo **fuera** del lock de la caché y el `Arc<AlignedBlob>` conserva su `zeroize` en `Drop`.
  5. `read_full_vector` de un segmento cifrado sigue sin usar `vector_offset` como dirección de fichero.
- **Comandos de verificación:** §Contrato.

## Contrato

```powershell
# RED: el test nuevo no compila (E0599: no method `try_read_header`)
cargo check -p vantadb --tests

# GREEN (features por defecto)
cargo nextest run --profile audit -p vantadb -E 'test(vfile) or test(header)' --build-jobs 4
cargo nextest run --profile audit -p vantadb --features encryption -E 'test(vfile) or test(header) or test(encrypted)' --build-jobs 4
cargo clippy -p vantadb --all-targets -- -D warnings
cargo fmt --check
# superficie pública (gate del golden)
$env:VANTADB_PUBLIC_API_TOOLCHAIN="nightly-2026-10-01"; cargo nextest run -p vantadb --test public_api --run-ignored ignored-only
```

Aceptación (casos):
1. **Cifrado, byte volteado en la cabecera**: segmento v4 escrito con clave, un byte del ciphertext del registro 0 invertido, `try_read_header(off)` → `Err`, y el mensaje nombra el offset (`node offset {off}` / `offset {off}`); **nunca** `Ok(None)`.
2. **Cifrado, slot no escrito**: `try_read_header(ST storage_alignment + N*stride)` sobre región preasignada → `Ok(None)` (ausente, no error).
3. **En claro, cabecera corrupta** (`vector_offset = 2`): `try_read_header(off)` → `Err` que nombra el offset; `read_header(off)` sigue devolviendo `None` (compat).
4. **En claro, fuera del fichero**: `try_read_header(size + 64)` → `Ok(None)`.
5. **En claro, cabecera válida**: `try_read_header(off)` → `Ok(Some(header))` idéntico a `read_header`.
6. `read_header` == `try_read_header().ok().flatten()` en los 5 casos (la forma laxa es exactamente la proyección de la estricta).

## Deuda técnica (Regla 6 — MUST)

**Saldo neto:** negativo (se elimina un colapso de errores en la API; no entra `unsafe`, ni `unwrap` nuevo, ni una variante de error nueva).

- **Nueva, declarada — migración pendiente (fuera de zona):** los 6 call sites de `src/storage/archive.rs` y los 9 de `src/storage/engine/**` siguen sobre la forma laxa. Cada uno debe decidir su política (`Err` en compactación/lectura de nodo conocido, `Ok(None)` en scan por cursor). Es el consumidor natural de `try_read_header` y la razón por la que el método es `pub`. Fila nueva en el Backlog: la registra el orquestador (`Backlog.md` está fuera de la zona de esta tarea).
- **Nueva, declarada (`layer.rs`, política):** un header `Err`/`None` en un candidato lo deja **inelegible** (`layer.rs:102,283`), es decir, el nodo desaparece de los resultados de búsqueda en vez de fallar la query. `search_layer -> BinaryHeap` no tiene canal de error; cerrarlo exige que el search devuelva `Result` (contrato de SDK, otro carril).
- **Nueva, declarada (contrato de `read_node`, review ronda 1):** el `blob_len == 0` como "ausente" **se extendió al path de lectura**: `read_node` (y por tanto `set_tombstone` cifrado) pasa de `Err` a `Ok(None)` para un prefijo en cero o un offset pasado el mapping. Es la semántica que el propio doc de `read_node` ya prometía (`Ok(None) = no node at that offset`, `vfile.rs:1618-1624` en HEAD) y el writer nunca sella un `blob_len` menor que el tag (32 B), así que no hay fichero legítimo afectado; `node_bytes` sigue devolviendo `EncryptionCorrupt` explícito. Se declara porque el límite era de `build_mirror` y ahora también gobierna el path de lectura.
- **Nueva, declarada (asimetría de validación, review ronda 1):** `header_from_blob` (path cifrado **sin** mirror) **no** valida `vector_offset % 4`, mientras `header_from_plaintext` (path **con** mirror) sí. Es preexistente (HEAD tampoco validaba) y se conserva a propósito: validar allí haría que `read_header` cambiara de comportamiento, violando el invariante 2. El doc de `try_read_header` dice "validated" — con esta asimetría declarada; la ventana es inalcanzable con un writer correcto (`node_plaintext` fija `vector_offset = 64`).
- **Nueva, declarada (doc):** un slot **en claro** sin escribir dentro de `size` decodifica como header cero (`id == 0`), no como `Ok(None)` — heredado de HEAD (el segmento en claro no tiene marcador de fin de región).
- **Preexistente, no tocada:** `read_full_vector` (`vfile.rs:2022`) y `node_bytes` (`:1389`) siguen usando `decrypt_blob(...).ok().flatten()`; su contrato `Option` es parte del trait (`index_port.rs:93`) y su migración es la misma tarea de contrato que la deuda anterior.
- **Preexistente, no tocada:** `DiskNodeHeader::vector_offset` sigue con el doc-comment obsoleto — es `FIND-545` (`src/node/disk.rs`, prohibido en esta zona).
- **Preexistente, no tocada:** el prefijo `[u32 blob_len]` es la única señal de "fin de región escrita" (ver la entrada de `read_node` arriba, que es donde ese límite gobierna ahora); no se estrecha aquí porque hacerlo exigiría una marca de fin autenticada, que es un cambio de formato.

## Definition of Done

| Nivel | Gate |
|-------|------|
| **Task** | §Contrato verde (nextest filtrado, también con `--features encryption`; clippy `-D warnings`; fmt) |
| **Commit** | Atómico `fix(storage): FIND-509 — …` (sin `!`: aditivo), sólo `src/storage/vfile.rs`, `src/index/search/layer.rs`, `src/index_port.rs`, `tests/api/public-api.txt` y este task file, por `dev-tools/git-commit-isolated.ps1 -Paths` |
| **Release** | N/A: sin breaking change; el golden de superficie lo recoge release-plz en el próximo minor |

## Herramientas necesarias
- `cargo`, `cargo nextest`, `cargo clippy`, `cargo fmt` (features por defecto; `--features encryption` **justificado**: el caso (a) del finding es exclusivamente el segmento cifrado y su código está tras `#[cfg(feature = "encryption")]`)
- toolchain `nightly-2026-10-01` (regeneración del golden `public-api`, ver §Steps)

**Skills cargadas (SDP):** `test-driven-development` (Prove-It, base) · `systematic-debugging` (base; fase 1→4) · `deprecation-and-migration` (pin del SDP: `read_header` queda como forma laxa documentada mientras migran los callers) · `incremental-implementation` (lifecycle BUILD) · `doubt-driven-development` (invariantes del path cifrado) · `documentation-skill` (crea este `.md`) · `campaign-executor` + `progreso` (base, auto-cargadas). Descartadas: `performance-optimization` (no hay hot path nuevo; el prefetch se **quita** en cifrado, no se optimiza), `source-driven-development` (sin API externa), `frontend-ui-engineering` (irrelevante al stack).

## Steps

### Step 1: Reproducir el defecto (RED)
- **Archivos:** `src/storage/vfile.rs` (módulo de tests)
- **Acción:** escribir los 6 casos de §Contrato contra `try_read_header`; `cargo check -p vantadb --tests` → E0599 (el método no existe). El defecto de comportamiento queda además pinneado por el test que ya existía y **pasa** (`test_vfile_read_header_rejects_misaligned_vector_offset`, `:2320`).
- **Verify:** RED por compilación + la aserción `.is_none()` del test preexistente sobre una cabecera corrupta.
- **Estado:** ✅ COMPLETED

### Step 2: `try_read_header` (forma estricta)
- **Archivos:** `src/storage/vfile.rs`
- **Acción:** `pub fn try_read_header(&self, offset) -> Result<Option<DiskNodeHeader>>`; el path en claro devuelve `Ok(None)` sólo si el offset cae fuera del fichero y `Err` para slot desalineado / `vector_offset` desalineado; el path cifrado delega en `read_header_encrypted` (ya `Result`) tras `header_from_plaintext_checked` (mirror) y `read_record_bytes` distingue "prefijo `blob_len == 0`" (`Ok(None)`) de "truncado/imposible" (`Err`). `read_header` pasa a ser `try_read_header(..).ok().flatten()`; `set_tombstone` migra a la forma estricta con `?`.
- **Verify:** casos 1-6 en verde; `read_header` idéntico a HEAD en los 5 escenarios.
- **Estado:** ✅ COMPLETED

### Step 3: `madvise` del prefetch en segmentos cifrados
- **Archivos:** `src/index_port.rs`, `src/index/search/layer.rs`
- **Acción:** `VectorStoreRef::is_encrypted()` con default `false`; `impl VectorStoreRef for File` lo delega en el método inherente; `layer.rs` no emite el hint cuando el store está cifrado (ahí `vector_offset` es el offset en-blob, `FIND-545`).
- **Verify:** `cargo clippy -p vantadb --all-targets -- -D warnings` y la suite de `src/index/search` sin cambios.
- **Estado:** ✅ COMPLETED

### Step 4: Golden de superficie
- **Archivos:** `tests/api/public-api.txt`
- **Acción:** regenerar con la toolchain pinneada (`VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01`, `VANTADB_PUBLIC_API_UPDATE=1`, `cargo nextest run -p vantadb --test public_api --run-ignored ignored-only`). El diff son **4 líneas añadidas y 0 quitadas**: `File::try_read_header`, `VectorStoreRef::is_encrypted` y la proyección de `File::is_encrypted` en las dos secciones que el golden lista para el trait impl (el inherente `File::is_encrypted` ya estaba en HEAD).
- **Estado:** ✅ COMPLETED

### Step 5: Cerrar la ronda 1 del review
- **Archivos:** `src/storage/vfile.rs` (tests), este task file
- **Acción:** (a) `encrypted_zero_length_prefix_is_absent_on_the_cache_path`, que pinea el mirror vacío (`without_mirror`) para que el path bajo test sea `read_record_bytes` → `blob_len == 0` (el test anterior pasaba por el borde del **mirror** y quedaba verde si se borraba la rama; verificado por mutación: con la rama borrada el test nuevo **falla**); (b) declarar en §Deuda la extensión del límite a `read_node` y la asimetría `header_from_blob`/`header_from_plaintext`; (c) corregir la descripción del golden y la §Medición.
- **Verify:** el test nuevo pasa con la rama presente y falla con la rama ausente (mutación ejecutada y revertida).
- **Estado:** ✅ COMPLETED

## Review
- **Revisor:** vanta-review (P2-01 — segunda opinión, contexto fresco; no participó de la implementación)
- **Enfoque:** adversarial RBI sobre FIND-509 y su delta — equivalencia de `read_header` vs HEAD
  en los 5 escenarios, contrato `Ok(None)`/`Err` (ausente vs presente-corrupto, y "ausente ⇒ nunca Err" para
  los scans), análisis de mutación de los tests cifrados, `blob_len == 0`, `set_tombstone` y sus callers,
  seam `VectorStoreRef::is_encrypted` (golden/semántica), scope de `index_port.rs` y deuda declarada.
- **Cómo se probó:**
  - Ronda 1: `cargo nextest run --profile audit -p vantadb -E 'test(vfile) or test(header)' --build-jobs 4`
    → 66/66; `--features encryption -E 'test(encrypted_corrupt_header) or test(encrypted_unwritten_slot)'`
    → 2/2; `rustfmt --check` de los 3 archivos del carril → 0; golden `public-api.txt` = 4 líneas
    añadidas / 0 quitadas, contrastado contra HEAD.
  - Ronda 2 (delta): nextest default → 66/66; nextest `--features encryption` con los 3 tests cifrados
    → 3/3; `cargo fmt --check` global → exit 0; `cargo clippy -p vantadb --all-targets -- -D warnings`
    → exit 0. Hunks de producción de `vfile.rs` idénticos a la ronda 1 (1223–2013); el delta son sólo
    los hunks de test (`+2736,85`, `+3280,73`).
- **Veredicto:** ✅ APPROVE (ronda 2)
- **Ronda 1 → 2:** ronda 1 = 🔴 changes-required por (1) `encrypted_unwritten_slot_is_absent_not_an_error`
  no ejercitaba la rama `blob_len == 0` (el mirror respondía antes) y (2) §Medición desactualizado
  (65/65 vs 66/66). Resuelto en ronda 2: test nuevo `encrypted_zero_length_prefix_is_absent_on_the_cache_path`
  con `without_mirror` (mirror vacío pinneado, sin env ni estado global) que llega a
  `read_record_bytes → blob_len == 0` (mutación verificada: borrar la rama lo pone rojo, con el test del
  borde del mirror aún verde); §Medición a 66/66 y 116/116; las 3 deudas Low declaradas en §Deuda
  (extensión del límite a `read_node`/`set_tombstone` cifrado, asimetría `header_from_blob` vs
  `header_from_plaintext`, slot en claro en ceros = header id=0); descripción del golden corregida.
- **Deuda aceptada (declarada, no bloqueante):** migración de los 6 call sites de `archive.rs` y los 9 de
  `engine/**` a la forma estricta; política de `layer.rs` (un header corrupto deja el candidato
  inelegible); `header_from_blob` no re-valida `vector_offset % 4` en el path cifrado sin mirror
  (preexistente, conservado por la equivalencia exacta de `read_header`); `read_full_vector`/`node_bytes`
  con `.ok().flatten()`.
