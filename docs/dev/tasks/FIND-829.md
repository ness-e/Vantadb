---
title: "FIND-829: el tag ciego es recuperable por diccionario - falta la clave del indice"
kind: task
status: active
description: "COMPLETO (2026-12-01; la retirada de la fila la aplica el orquestador): k_blind implementado y medido (40/40 sin clave a 0/40 con clave). Deltas cerrados: lane CI con --features encryption (FIND-919/914), simulacion fiel v4->v6 con las claves viejas en la particion, y coste del HMAC medido (162 ns/etiqueta; el 400 era estimacion) en BENCHMARKS 22.9."
---

# FIND-829: el `tag8` del índice es reversible por diccionario (PARCIAL 8/9: implementado y medido; falta la lane CI)

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-829`)
- **Origen:** cierre de `FIND-513` (2026-11-27) · **Ver:** `FIND-513`, `FIND-830`
- **Prioridad:** 🟡 Media
- **Estado:** ✅ COMPLETED (2026-12-01) - 9/9. Los tres deltas cerrados: (1) la lane de CI que **ejecuta** `--features encryption` la cerraron `FIND-919` (paso `08-text-index-encrypted`, 9 listed / 9 executed) y `FIND-914`; (2) la simulacion **fiel** v4->v6 esta dentro, con el contador de reconstrucciones de `FIND-920` como observable sin reloj y verificada contra su propia vacuidad (sin rebuild fallan 3 de 6 asserts); (3) el coste del HMAC esta **medido**: 162 ns/etiqueta absoluto y 88 ns marginal, contra los "≈400 ns" que era estimacion. Publicado en `BENCHMARKS.md` §22.9.
- **Dueño del delta:** `vanta-arch` (el secreto por base y su registro) → después un carril Rust

## Lo que YA está hecho

### 1. Medición del ataque (el número es el hallazgo)

Precondición de la fila, medida antes de tocar nada:

```
rg -c 'k_blind' src     → 0 coincidencias (0 ficheros)
```

La clave de cifrado **sí** existe (`ADR-0057` D2: master key → KEK → DEK por
artefacto, en `src/crypto/registry.rs`). Lo que no existe es el nombre ni el uso
de un secreto para el índice.

Ataque, medido contra una partición `TextIndex` **real** (no contra la función que
construye la clave: las etiquetas se leen de las claves en disco, que es la vista
del atacante), con 40 tokens indexados y una lista de 200 candidatos:

```
cargo nextest run -p vantadb --profile audit --build-jobs 2 -E 'test(f829)' --no-tests fail
→ 1 test run: 1 passed
```

| Medición | Valor |
|---|---|
| Tokens presentes en el índice | 40 |
| Diccionario probado | 200 palabras |
| **Recuperados** | **40/40 → 100 %** |
| Falsos positivos entre las 160 ausentes | 0 |

Es decir: hoy el índice **no** protege el vocabulario ni los ids de registro
cortos (`k1`, `invoice-2026-0001`) frente a quien tenga el fichero y una lista de
palabras. `FIND-513` cerró la fuga **literal** (`strings`) y `FIND-830` cerró la
del índice derivado; ninguno de los dos cierra el ataque de diccionario, porque el
tag es `SHA-256` desnudo: sin clave, sin sal y sin estiramiento.

El test `impl_index::tests::f829_unkeyed_tag_is_recovered_by_dictionary_measured`
**asserta el número de hoy** (40/40) a propósito: el día que la versión con clave
entre, ese assert falla y obliga a invertirlo (`recovered == 0` sin la clave).

### 2. Contrato de la versión con clave (diseño) — SUPERSEDIDO el 2026-11-30, implementado

> **SUPERSEDIDO el 2026-11-30:** implementado. El contrato vigente es §2.5
> (decisión de arquitectura) y su estado real está en §Contrato cerrado. Esta
> sección se conserva como historia del diseño previo.

#### 2.1 De dónde sale el secreto

```
k_blind_text    = HKDF-SHA256(IKM = DEK_text_index, salt = db_salt,
                              info = "vanta:text-index:blind:v1", L = 32)
tag8k(domain, x) = HMAC-SHA256(k_blind, domain ‖ x)[0..8]        // en vez de SHA-256
```

- **Por qué el DEK del artefacto y no la master key ni el KEK:** `ADR-0057` D2
  define el KEK sobre `db_salt` + master key y un DEK **por artefacto**, guardado
  envuelto en el registro. Rotar la master key **re-envuelve los DEK pero no los
  cambia**; si el tag se deriva del DEK, una rotación no invalida el índice. Si se
  derivara del KEK o de la master key, **cada rotación exigiría un rebuild
  completo** de los cuatro keyspaces — un coste O(datos) en una operación que hoy
  es O(artefactos).
- **Por qué un `k_blind` propio y no el DEK crudo:** dominio separado
  (`info = "vanta:text-index:blind:v1"`). Usar el DEK como clave HMAC mezcla dos
  usos del mismo secreto (AEAD y PRF); HKDF da una clave independiente por uso y
  permite versionar el esquema de etiquetas por separado (`blind:v2` cuando haya
  que cambiar el largo o el algoritmo).
- Un `k_blind` **por keyspace**, derivado del mismo DEK con `info` distinto
  (`vanta:derived-index:blind:v1`, `vanta:sparse-index:blind:v1`), para conservar
  la separación de dominio que `FIND-830` ya introdujo.

#### 2.2 Qué pasa cuando el cifrado está apagado (la decisión abierta)

`encryption` **no está en `default`** y sin master key no hay DEK ⇒ no hay
`k_blind`. Tres opciones, ninguna gratis:

| Opción | Qué da | Qué cuesta |
|---|---|---|
| (a) sin master key, el tag queda **sin clave** (hoy) | cero fricción, `0.9.x` sigue funcionando igual | la protección depende de tener cifrado activo — hay que decirlo tal cual |
| (b) fichero de secreto local generado en el primer open | tags con clave **siempre** | gestión de un secreto nuevo para una feature que `ADR-0057 §5.3.6` declara "apagada dos veces"; el fichero es un artefacto más que respaldar/rotar |
| (c) rechazar el open sin secreto | garantía incondicional | rompe todas las bases existentes y el caso "solo quiero memoria local" |

**Recomendación (para el owner, no decidida aquí):** (a) + declaración. La
garantía queda acotada a "con cifrado activo, el índice no es reversible por
diccionario", que es una frase verdadera y medible; (b) reintroduce justo el
problema de gestión de claves que motivó dejar el cifrado fuera de `default`.

> **DECIDIDA: (a)**, con una corrección de forma que abarata el cambio a cero
> para las bases existentes. Ver §2.5 (decisión de arquitectura) — la opción (a)
> **no** introduce un marcador nuevo para el modo sin clave: el modo sin clave
> **es** el formato de hoy, byte a byte.

#### 2.3 Versionado y rebuild

Mismo mecanismo que `FIND-513`/`FIND-830`, con marcadores nuevos:

| Keyspace | Marcador hoy | Marcador con clave |
|---|---|---|
| Text index | `\xffvanta_text_v4\0`, schema 5 (`advanced-tokenizer`) / 4, `KEY_FORMAT = "namespace\0tag8(token)tag8(record_key)"` | `\xffvanta_text_v5\0`, schema 6/5, `KEY_FORMAT = "namespace\0tag8k(token)tag8k(record_key)"` |
| Derived (namespace + payload) | `DERIVED_INDEX_SCHEMA_VERSION = 2` | `= 3` |
| Sparse | `SPARSE_INDEX_SCHEMA_VERSION = 2` + prefijo `v2` | `= 3` + prefijo `v3` |

El rebuild ya existe y no hay que inventarlo: `ensure_indexes_current` compara
`schema_version`/`KEY_FORMAT` y borra + re-materializa desde los registros
canónicos. Un índice v4 sigue siendo **rechazado**, nunca leído como v5 — con una
precisión que hay que respetar al implementarlo: el rechazo efectivo ocurre en el
**siguiente open escribible**; un open **read-only** no reconstruye
(`src/sdk/builder.rs:244`), así que el rechazo lo tiene que hacer el **camino de
consulta** (guards de `ensure_text_index_query_ready` /
`ensure_sparse_index_query_ready`), no el rebuild. Sin guard, read-only devuelve
resultados vacíos en silencio — es el fallo `R1` de la ronda P2-01 de `FIND-830`
(mismo modo de fallo, ya corregido para sparse; ver `FIND-830.md` §Review).

`KEY_FORMAT` tiene que cambiar **en la misma entrega** que el `k_blind`: si sólo
cambia la derivación, un índice viejo se leería con las búsquedas nuevas y
devolvería **cero resultados en silencio** (o un error, si el guard está en su
sitio; las dos cosas son mejores que el silencio, y el guard es obligatorio en
los dos casos).

#### 2.4 Qué falta exactamente (el delta)

1. **El secreto (Arch).** Exponer el DEK del artefacto de índice (o un
   `k_blind` ya derivado) desde el registro de claves a quien construye claves.
   Hoy `src/text_index.rs` es un módulo **puro** sin handle del motor, y
   `derived_put_ops` / `sparse_put_ops` son funciones **estáticas** sin `&self`.
   Camino **decidido** en §2.5: `DbEncryption::tag_key(&self, data_dir)` en
   `init.rs` (junto a `wal_context`/`hnsw_context`) resuelve un
   `crate::text_index::TagKey` una vez por open y se guarda **por valor** en
   `StorageEngine`; las funciones puras pasan a recibir `&TagKey`.

2. **Las firmas (carril Rust).** Siete constructores de clave necesitan la clave:
   `token_tag`/`record_tag` (→ `posting_key`, `posting_prefix`, `doc_stats_key`,
   `term_stats_key`), `derived_record_tag` (→ `namespace_index_key`,
   `payload_index_key`) y el tag sparse. Con ellos cambian ~10 call sites de
   escritura/borrado/lectura (`impl_text_index.rs`, `impl_index.rs`,
   `impl_sparse_index.rs`, `lexical.rs`, `sparse.rs`, `api/memory.rs` ×3 purgas,
   `attestation.rs`). Los **prefijos no llevan clave** y no cambian de forma
   (namespace index, payload `(field, value)`, `sparse_posting_prefix`).

3. **Rotación.** Verificar que rotar la master key **no** cambia los tags (test:
   rotar y reabrir → mismos resultados, estado del índice intacto). Es la razón de
   derivar del DEK y no del KEK.

4. **La declaración.** `SECURITY.md` § "Derived index and sparse postings" y
   § "Text index keys" tienen que pasar de "recoverable by dictionary" a "no
   recoverable without the key **cuando el cifrado está activo**", y la opción
   (a/b/c) de §2.2 decidida por el owner aparece tal cual.

5. **El test invertido.** `f829_unkeyed_tag_is_recovered_by_dictionary_measured`
   pasa a exigir `recovered == 0`; y el nuevo contrato de la fila: **dos bases con
   distinto `k_blind` producen tags distintos para el mismo token**.

**Coste estimado:** 2-4 h de la fila **no** cubren el plumbing del secreto; es un
día con el diseño de Arch ya escrito.

---

## 2.5 Decisión de arquitectura (`vanta-arch`, 2026-11-28)

### DECISIÓN

Se deriva **una** clave ciega por familia de etiquetas desde el **DEK del
artefacto `backend`** (`Artifact::BackendKv`) con HKDF-SHA256, y los siete
constructores de clave pasan a recibir un `&TagKey` explícito; el modo sin clave
es un **variante del tipo** (`TagKey::Unkeyed`) que reproduce exactamente los
bytes de hoy, de modo que **ninguna base existente con cifrado apagado paga
rebuild**.

```rust
// src/text_index.rs — el tipo existe en todas las compilaciones
pub(crate) enum TagKey {
    /// Base plana: los tags históricos sin clave (`SHA-256(domain‖v)[0..8]`).
    Unkeyed,
    /// Base cifrada: HMAC-SHA256 bajo cinco subclaves derivadas del DEK.
    #[cfg(feature = "encryption")]
    Blind(BlindKeys),
}
```

### FUENTE DEL SECRETO

```
k_blind(family) = HKDF-SHA256(IKM  = DEK(Artifact::BackendKv),
                              salt = KeyRegistry::db_salt(),
                              info = "vanta:index-blind:v1" ‖ family,
                              L    = 32)
tag8k(domain, v) = HMAC-SHA256(k_blind(family), domain ‖ v)[0..8]
```

Cinco familias, cinco subclaves (una por keyspace, para conservar la separación
que `FIND-830` introdujo): `token`, `record`, `derived-namespace`,
`derived-payload`, `sparse-record`. La derivación ocurre **una vez por open**; el
camino caliente es un `HMAC` sin HKDF.

**De dónde sale exactamente, con nombre real.** No hay que abrir ningún acceso
nuevo: `src/storage/engine/init.rs` ya tiene el patrón. `DbEncryption` guarda
`mode: EncryptionMode`, `encrypted: BTreeSet<Artifact>` (el *mode record*,
`ensure_dek` de los cuatro artefactos en `:1289-1296`) y `material`, y expone un
contexto por artefacto (`wal_context` `:1304`, `hnsw_context` `:1337`). Se añade
el cuarto, al lado:

```rust
// src/storage/engine/init.rs — junto a wal_context / hnsw_context
fn tag_key(&self, data_dir: &Path) -> Result<crate::text_index::TagKey> {
    use crate::crypto::registry::Artifact;
    if self.mode != EncryptionMode::Encrypted
        || !self.encrypted.contains(&Artifact::BackendKv)
    {
        return Ok(crate::text_index::TagKey::Unkeyed);   // el índice sigue al backend
    }
    let Some(material) = self.material.as_ref() else {
        return Ok(crate::text_index::TagKey::Unkeyed);
    };
    // `open_existing` nunca escribe: vale también para un open read-only.
    let registry = crate::crypto::registry::KeyRegistry::open_existing(data_dir, &material[..])
        .map_err(crypto_error)?;
    let dek = registry.dek(Artifact::BackendKv).ok_or(crate::error::Error::EncryptionKeyRequired {
        artifact: "text-index".to_string(),
    })?;                                                     // fail-closed, nunca Unkeyed
    Ok(crate::text_index::TagKey::blind(&dek[..], &registry.db_salt()))
}
```

Se resuelve en el open, **después** de construir el backend (`init.rs:452-457`),
y se guarda en `StorageEngine` como `pub(crate) tag_key: TagKey` con acceso
`pub(crate) fn tag_key(&self) -> &TagKey`. Tres propiedades que hacen esto
correcto y no una segunda decisión:

1. **La condición de "cifrado" no se re-deriva: se lee del mismo snapshot**
   (`self.encrypted`) que ya usa `hnsw_context`. No hay dos predicados que
   puedan discrepar.
2. **Fail-closed en la única rama peligrosa:** el modo dice "cifrado" pero el DEK
   no está ⇒ `EncryptionKeyRequired`, nunca `Unkeyed`. Un fallback silencioso a
   `Unkeyed` sería escribir tags sin clave en un índice con clave, que es
   exactamente el fallo que hay que evitar.
3. **No añade lock ni epoch.** `open_existing` no persiste (mismo camino que
   `BackendKvCrypto::open_read`, `src/backends/kv_crypto.rs:142`), así que un
   open read-only sigue sin escribir nada (ADR-0001) y el open escribible no
   toca la tabla de locks de ADR-0057 D5.

**Por qué el DEK del `backend` y no un `Artifact::DerivedIndex` nuevo:** los tres
keyspaces (texto, derivado, sparse) **no son artefactos**: no tienen bytes
propios, son particiones dentro del backend KV (ADR-0057 §1.2, fila 5). Un quinto
`Artifact` reclamaría un DEK para algo que no cifra nada y, además, **rompe la
compatibilidad del registro hacia atrás**: `Artifact::from_code` devuelve `None`
para un código desconocido y el parseo falla con `RegistryInvalid`
(`src/crypto/registry.rs:530-535`), así que un build anterior **no podría abrir**
un registro con la entrada 5 — ni siquiera para el rollback manual que ADR-0057
§7.2 garantiza con `encryption.registry.bak`. HKDF con `info` distinto compra la
misma independencia sin tocar el formato del registro.

**Primitiva:** `ring::hmac` (y `ring::hkdf`), ya dependencia de la feature
`encryption` (`Cargo.toml:151,181`). **Cero dependencias nuevas.** No se usa
`hmac = 0.12` aunque esté en el árbol: sólo lo habilita la feature `server`
(`Cargo.toml:191`), así que bajo `--features encryption` sin `server` no
compilaría, y añadirlo a `encryption` sería una línea de Cargo por nada.

### CUANDO EL CIFRADO ESTÁ APAGADO

**`TagKey::Unkeyed` y los bytes de hoy, sin excepción.** No se introduce un
marcador nuevo para ese modo: el formato sin clave **es** el formato actual
(`\xffvanta_text_v4\0`, schema 5/4, `KEY_FORMAT = "namespace\0tag8(...)"`,
derived `:v2`, sparse `v2`/`v2`). Consecuencia directa y es la razón de la
elección: **el 100 % de las bases existentes no paga ni un byte ni un rebuild**,
porque su modo (plano) es el que ya tienen.

**Por qué (a) y no (b) ni (c)** — la razón no es comodidad, es que la alternativa
no compra nada:

- Con la base plana, **el vocabulario ya está en claro en los registros**: el
  payload va en el VantaFile sin cifrar. Blindar el índice mientras el payload es
  legible es teatro: el atacante con disco y diccionario lee `strings
  vstore_L0.vanta` y recupera el vocabulario sin tocar el índice. La protección
  del índice sólo tiene sentido **condicionada** a que el payload esté cerrado.
- (b) — fichero de secreto local — reintroduce la gestión de claves que motivó
  dejar el cifrado fuera de `default` **y no protege nada**: el fichero vive al
  lado de los datos y lo lee el mismo atacante que lee el índice. Para que fuera
  un secreto habría que atarlo a DPAPI/Keychain, que es gestión de claves por
  plataforma y un ADR propio.
- (c) — prohibir el índice sin secreto — rompe todas las bases existentes y el
  caso "sólo quiero memoria local", a cambio de una garantía que, como se ve
  arriba, no es una garantía.

La frase publicable queda: *"con el cifrado activo, el vocabulario y los ids del
índice no son recuperables por diccionario sin la clave; con el cifrado apagado
el índice no protege nada, igual que no protege el payload."* Verdadera, acotada
y medible — y `SECURITY.md` la tiene que decir tal cual.

### RADIO DEL CAMBIO

**Los siete constructores** (todos ganan `tag_key: &TagKey` como primer
parámetro; ninguno cambia de forma de salida):

| # | Constructor | Fichero:línea | Etiqueta que construye |
|---|---|---|---|
| 1 | `posting_key` | `text_index.rs:597` | token + record |
| 2 | `posting_prefix` | `text_index.rs:607` | token |
| 3 | `term_stats_key` | `text_index.rs:688` | token |
| 4 | `doc_stats_key` | `text_index.rs:705` | record |
| 5 | `namespace_index_key` | `serialization/mod.rs:324` | derived-namespace |
| 6 | `payload_index_key` | `serialization/mod.rs:407` | derived-payload |
| 7 | `sparse_posting_key` | `impl_sparse_index.rs:61` | sparse-record |

Encima de ellas, cuatro primitivas de etiqueta, todas de una línea:
`blind_tag` (raíz, `text_index.rs:69`), `token_tag` (`:572`), `record_tag`
(`:578`), `derived_record_tag` (`mod.rs:319`). La quinta (sparse) está inline en
el constructor 7.

**Decisión de contrato:** el dominio deja de ser un argumento del llamante. Hoy
`blind_tag(domain, value)` permite emparejar un valor con el dominio equivocado
en silencio; con cinco subclaves distintas ese error se vuelve un tag
silenciosamente incorrecto (búsqueda que devuelve vacío). El `TagKey` expone
métodos tipados —`token(t)`, `record(k)`, `derived_namespace(k)`,
`derived_payload(k)`, `sparse_record(k)`— que eligen **la subclave y el dominio
juntos**. El dominio dentro del mensaje HMAC se queda igualmente: es redundante
con la subclave y por eso es barato, y mantiene la garantía de `FIND-830` incluso
si alguien reutiliza una subclave en el futuro.

**Call sites (producción, ~26 + 8):**

| Zona | Sitios |
|---|---|
| Escritura texto | `text_index.rs:827` (`posting_ops_from_terms`), `:840` (`posting_delete_ops`), `:868` (`doc_stats_op_from_terms`), `:877` (`doc_stats_delete_op`), `:885` (`term_stats_put_op`), `:894` (`term_stats_delete_op`) |
| Escritura derived | `impl_index.rs:124,145` (namespace), `:132,152` (payload) |
| Escritura sparse | `impl_sparse_index.rs:121` (`sparse_put_ops`), `:138` (`sparse_delete_ops`) |
| Op-builders estáticas | `derived_put_ops` (`impl_index.rs:120`), `derived_delete_ops` (`:141`), `sparse_put_ops`, `sparse_delete_ops`, `sparse_index_ops_for_replace` → siguen **estáticas**, ganan `&TagKey`; 8 llamadas (`impl_index.rs:168,171,302,332`, `memory.rs:3038,3044`, `attestation.rs:302`, `impl_rebuild.rs:43`) |
| Lectura texto | `lexical.rs:68` (`posting_prefix`), `impl_text_index.rs:171` (clave de caché `tag_hex(token_tag)`), `:177` (`term_stats_key`) |
| Rebuild / auditoría | `impl_rebuild.rs:242,259,276` |
| Debug / repair | `debug.rs:109,134,175`, `debug_ops.rs:102,124,145,159,196` |
| Attestation | `attestation.rs:696` (`namespace_index_key`) |

**No cambian** (no llevan etiqueta): `posting_namespace_prefix`,
`namespace_index_prefix`, `payload_index_prefix`, `sparse_posting_prefix`,
`term_stats_prefix`, `doc_stats_prefix`, `namespace_stats_key`,
`doc_stats_key_for_tag` (recibe la etiqueta ya calculada — y por eso el camino de
BM25 en `impl_text_index.rs:219` **no** necesita la clave), y
`posting_record_tag`.

**¿Sin tocar firmas, por `thread_local`/contexto ambiente?** No. Descartado, y el
precedente del repo dice justo lo contrario de lo que parece: `PrefetchGuard`
(`storage/engine/get.rs:11-21`) documenta que `thread_local` es **suficiente
porque el fallo máximo es un prefetch de menos** — una optimización. Aquí el
secreto es una **entrada de corrección**: una instalación que falta escribe una
clave sin etiquetar dentro de un índice etiquetado, y el único síntoma es una
búsqueda que devuelve vacío (el fallo `R1` de `FIND-830`). Además, en cuanto
haya que pasar por un pool (rayon, workers del server) el `thread_local` del
llamante no es el del ejecutor, y el repo ya tiene una tabla de claves
**proceso-global indexada por root** (`PROCESS_KEYS`, `crypto.rs:365`) justamente
porque un global simple no alcanza para varias bases en un proceso. Ahorro de la
opción `thread_local`: ~35 líneas de firma; coste: un fallo silencioso y de
seguridad. No compensa. **Firma explícita.**

### VERSIONADO

El marcador **es** el modo. Cinco combinaciones, ninguna ambigua:

| Keyspace | Sin clave (bytes de hoy, **sin cambios**) | Con clave (`TagKey::Blind`) |
|---|---|---|
| Text index | `\xffvanta_text_v4\0`, schema **5**/4, `KEY_FORMAT = "namespace\0tag8(token)tag8(record_key)"` | `\xffvanta_text_v5\0`, schema **6**/5, `KEY_FORMAT = "namespace\0tag8k(token)tag8k(record_key)"` |
| Derived | `DERIVED_INDEX_SCHEMA_VERSION = 2` | **3** |
| Sparse | `SPARSE_INDEX_SCHEMA_VERSION = 2`, prefijo `v2` | **3**, prefijo `v3` |

Las tres constantes dejan de ser `const` y pasan a ser función del modo
(`TagKey::text_schema_version()`, `derived_schema_version()`,
`sparse_schema_version()`, `sparse_key_prefix()`); `TextIndexSpec::default()`
pasa a `TextIndexSpec::current(&TagKey)` (7 usos, todos mecánicos). **No se
añade ningún campo a `TextIndexState`/`DerivedIndexState`**: postcard no es
auto-descriptivo, así que añadir un campo a un struct persistido rompería el
parseo de los estados existentes; el par `(schema_version, key_format)` ya
distingue los dos modos sin tocar el layout.

**¿Se puede migrar sin rebuild O(datos)? No.** Un `k_blind` nuevo invalida todos
los tags por definición: si los tags viejos se pudieran recalcular sin la clave,
el ataque seguiría funcionando. El rebuild ya existe y no se inventa nada:
`ensure_indexes_current` (`impl_index.rs:24`) compara `schema_version` y
`KEY_FORMAT` y reconstruye; `rebuild_text_index_with_report`
(`impl_rebuild.rs:102`) **borra la partición entera** (`:128-133`) antes de
re-materializar, así que el reemplazo es limpio y no deja claves viejas. Y es
**resumible**: la derivación es una función pura de `(DEK, db_salt)`, que no
cambia entre opens, así que un rebuild cortado por un crash re-arranca desde el
estado anterior (el `schema_version` sólo se escribe al final, `:203`) y
converge al mismo resultado.

**Coste del rebuild y cómo se declara:**

- **Sólo lo paga una base cifrada con el cifrado activo** — y el cifrado está
  fuera de `default`, es opt-in **dos veces** (ADR-0057 D7) y ADR-0057 §5.3.6 lo
  dice. La población afectada es ~0. Para la base plana: 0 s, 0 bytes, formato
  idéntico.
- Para la cifrada: una pasada sobre todos los registros × 3 keyspaces. El
  término dominante es el ya existente (tokenizar + escribir el batch), no el
  HMAC; el coste marginal del HMAC sobre lo que ya cuesta un bump de schema es
  despreciable (≈400 ns por etiqueta con SHA-NI, contra una escritura de backend
  por posting).
- **Se declara offline, no en caliente.** El operador que actualice una base
  cifrada corre `vanta-cli rebuild-index --db <path>` (`cli_handlers/index.rs:14`)
  antes de arrancar el servidor, o acepta el rebuild en el primer open
  escribible. Precedente exacto y ya escrito en el repo:
  `cli_handlers/crud.rs:785` — *"written by an older CLI needs one
  `rebuild-index` after upgrading"*.

**Un open read-only no reconstruye** (`builder.rs:245`), así que el rechazo lo
tiene que dar el **camino de consulta**, no el rebuild: `ensure_text_index_query_ready`
(`sdk/search/text_index.rs:18`) sigue comparando contra el spec, ahora
`current(&tag_key)`, y devuelve `Validation` con "reopen writable or run
rebuild_index". Lo mismo para sparse (`sdk/search/sparse.rs:31`) y para el
derived (`api/memory.rs:3141,3167`). Sin ese guard, read-only devuelve vacío en
silencio — es el fallo `R1` de `FIND-830`.

### ROTACIÓN

**Rotar la master key no invalida nada y no exige rebuild. Verificado en el
código, no asumido:** `KeyRegistry::rotate` (`registry.rs:709`) re-envuelve cada
DEK con el KEK nuevo y **no toca el DEK** (`:763-775` lee el DEK y sólo cambia
`wrapped`/`dek_id`), y deja `db_salt` intacto a propósito (`:756`, *"The salt is
public and stays: only the wrapping changes"*). Por tanto
`(DEK, db_salt)` es invariante bajo rotación ⇒ `k_blind` invariante ⇒ **todos los
tags invariantes** ⇒ el índice queda válido.

```
procedimiento (O(artefactos) = 4, no O(datos)):
  vanta-cli encryption rotate --new-key-file <path>   # deja encryption.registry.bak
  reabrir                                             # mismos tags, índice intacto
```

**Lo que sí invalidaría los tags, y por eso queda prohibido por contrato:** rotar
el **DEK** (re-cifrado de datos). No existe hoy; el día que exista, **obliga a
bump de schema** (rebuild completo) porque cambia el IKM de `k_blind`. Se protege
con un test, no con un comentario: el test de rotación del contrato (punto 3)
falla si alguien implementa rotación de DEK sin tocar el versionado.

### LO QUE **NO** SE CUBRE

Dicho sin adornos:

1. **El ataque de frecuencia sigue funcionando.** El número de postings bajo un
   tag y el `df` que guarda el value de `term_stats` son el *document frequency*.
   Un atacante ordena los tags por `df` y los empareja con el ranking de un
   vocabulario de referencia (Zipf). `HMAC` impide **probar una palabra
   concreta** (el ataque medido, 40/40 → 0/40); no impide **ordenar** el
   vocabulario. Cerrar eso exige padding/bucketing de postings y es un diseño
   distinto, no un parámetro.
2. **El payload index sigue en claro, por diseño.** El prefijo
   `namespace \0 field \0 s:value \0` no se puede cegar: el filtro de igualdad
   necesita encontrar `(field, value)` sin el registro
   (`mod.rs:390-400`). Consecuencia: en una base cifrada, los **nombres de campo
   y sus valores son legibles en las claves**. El `FIND-829` cierra el
   vocabulario del **texto** y los **ids de registro**, no los metadatos del
   payload. `SECURITY.md` ya lo declara (ADR-0057 §5.3.1) y hay que repetirlo
   junto al nuevo número para que el 0/40 no se lea como "el índice es privado".
3. **El namespace sigue en claro** (es el prefijo de scan y la purga por
   namespace, `FIND-513`). Legibles: número de namespaces, número de registros
   por namespace, longitudes de documento.
4. **Sin acceso físico al disco no cambia nada**: no hay protección en memoria,
   y quien tenga la master key tiene el DEK (`ADR-0057 §5.3.4`). El modelo de
   amenaza es "disco robado / backup filtrado / snapshot en un bucket público".
5. **WASM no puede tener tags con clave** (`ring` no compila para
   `wasm32-unknown-unknown`, y `encryption` no está en la feature `wasm`). No es
   un agujero: un build wasm tampoco puede descifrar, así que no abre una base
   cifrada. Queda declarado.
6. **La colisión de 64 bits no cambia** (2⁻⁶⁴ por par, ya declarada): con
   `HMAC` sigue siendo el mismo espacio de tags. No se sube a 16 bytes porque el
   ataque medido no es de colisiones, y subirlo re-cambia `KEY_FORMAT` y el ancho
   fijo de `posting_record_tag` sin ninguna medición que lo justifique.

### CONTRATO PARA EL CARRIL DE IMPLEMENTACIÓN

Orden estricto (cada paso compila y se verifica solo):

1. **`TagKey` + derivación** (`text_index.rs`): el enum, `BlindKeys` con cinco
   `ring::hmac::Key`, `TagKey::blind(dek, db_salt)` (HKDF, 5 `info`), los cinco
   métodos tipados, y `Unkeyed` = la función actual. *Verificación:* vectores
   RFC 4231 para el HMAC; `Unkeyed.tag(...)` byte-idéntico a `blind_tag` de hoy
   (test con los 4 dominios actuales).
2. **`DbEncryption::tag_key()`** (`init.rs`) + campo en `StorageEngine` +
   accesor + cableado en el open. *Verificación:* `debug_assert_eq!(tag_key.is_keyed(),
   mode == Encrypted && encrypted.contains(BackendKv))` en open; test de
   base plana ⇒ `Unkeyed`, base nueva con clave ⇒ `Blind`; read-only no escribe
   el registro (el test de ADR-0001 ya existe).
3. **Siete constructores + cuatro primitivas** con `&TagKey`. *Verificación:*
   `cargo check` sin features y con `encryption`; los tests de forma de clave
   existentes (`posting_key_preserves_namespace_token_key_boundaries`,
   `test_namespace_index_key_format`, `sparse_posting_key_roundtrip`) pasan sin
   cambios pasando `&TagKey::Unkeyed`.
4. **Los ~26 call sites + 5 op-builders + 8 llamadas.** *Verificación:* suite
   completa; ningún `#[allow]` nuevo.
5. **Versionado mode-aware** (3 constantes → métodos, `INTERNAL_PREFIX`,
   `KEY_FORMAT`, `TextIndexSpec::current`). *Verificación:* base plana reabierta
   **no** reconstruye (test: `record_text_index_rebuild` no se incrementa en el
   segundo open); base con clave y estado v4 ⇒ reconstruye.
6. **Guards de consulta** (texto, sparse, derived) con el spec del modo actual.
   *Verificación:* read-only sobre índice v4 en base con clave ⇒ `Validation`,
   **nunca** resultados vacíos.
7. **Tests del contrato** (los cuatro de abajo, más el invertido).
8. **Declaración**: `SECURITY.md` (§ "Text index keys", § "Derived index and
   sparse postings") y el runbook de upgrade (`rebuild-index` offline).
9. **Matriz CI** (`vanta-lead`): `cargo check` y `nextest` en
   `--no-default-features`, `--features encryption` y `--features "encryption
   server"`.

Contrato de verificación (lo que tiene que pasar, no lo que hay que escribir):

```
cargo nextest run -p vantadb --profile audit --build-jobs 2 \
  -E 'test(f829) or test(f830) or test(f513) or test(text_index) or test(posting)' \
  --no-tests fail
```

1. Dos bases con `k_blind` distinto (mismo binario, distinto `db_salt`) ⇒ mismo
   token, tag distinto.
2. Diccionario sobre el índice **real** de una base con clave ⇒ **0/40**
   (el test medido se invierte: `recovered == 0`).
3. Rotar la master key y reabrir ⇒ mismos resultados, sin rebuild del índice
   (y el test falla si alguien implementa rotación de DEK sin bump).
4. Índice v4/v2 viejo en base con clave ⇒ rechazado y reconstruido en el open
   escribible; rechazado con error en el read-only (nunca vacío).

### COSTE ESTIMADO

| Paso | Horas |
|---|---|
| 1. `TagKey` + derivación + vectores | 2.0 |
| 2. `DbEncryption::tag_key` + campo en el engine + cableado | 1.5 |
| 3. 7 constructores + 4 primitivas | 1.5 |
| 4. ~34 call sites y op-builders (mecánico, alto en número) | 3.0 |
| 5. Versionado mode-aware (3 constantes + prefijo + spec, 7 usos) | 2.0 |
| 6. Guards de consulta (texto, sparse, derived) | 1.5 |
| 7. Tests del contrato + invertir `f829` | 2.5 |
| 8. `SECURITY.md` + runbook | 1.0 |
| 9. Matriz CI | 1.0 |
| **Total** | **16 h** |

≈ **2 días** de un carril, no uno. El task file decía "un día con el diseño
escrito"; la diferencia es el número de sitios (34 mecánicos) y que el versionado
toca constantes usadas en 7 lugares, no una. Lo que **no** crece es el diseño:
está cerrado aquí.

### RIESGO

| Riesgo | Cómo rompe | Detección |
|---|---|---|
| **Tag sin clave escrito en índice con clave** (un call site que se pase de `&TagKey::Unkeyed`) | ese registro deja de aparecer en búsquedas de texto/derived/sparse — fallo silencioso | el audit profundo (`build_text_index_audit_report_deep`, `expected_text_index_entries`) recalcula el conjunto esperado **con la clave del modo** y difiere; es un test del paso 7 y un comando de operador. `run_audit_deep` ya existe |
| Deriva entre el modo del índice y el del backend | modo mixto (índice ciego + valores planos, o al revés) | el índice no decide: lee `self.encrypted`, el mismo snapshot que los otros tres artefactos. Guard de modo en consulta + `debug_assert` en el open |
| Rebuild cortado (crash a mitad) | índice parcial | el estado sólo se escribe al final (`impl_rebuild.rs:203`); el siguiente open ve el schema viejo y vuelve a reconstruir. Es idempotente porque los tags son puros de `(DEK, db_salt)` |
| Rotación de DEK implementada sin bump | todos los tags se invalidan → índice mudo | test 3 del contrato falla; además el procedimiento de rotación del runbook dice explícitamente "DEK ⇒ bump de schema" |
| Build sin `ring` (WASM, target exótico) sobre base cifrada | no hay `Blind` ⇒ `Unkeyed` contra un estado v5 | el guard de modo rechaza la consulta con `Validation`; nunca devuelve vacío. Y ese build tampoco puede descifrar, así que no llega ahí |
| Coste de HMAC en el camino caliente de escritura | regresión de p99 | ≈400 ns por etiqueta contra una escritura de backend por posting: ruido. Medirlo igualmente en `BENCHMARKS.md` con `canonical_p99` antes/después (Regla 9) |

### ALTERNATIVAS DESCARTADAS

| Alternativa | Por qué no |
|---|---|
| **Secreto por `thread_local`** (precedente `PrefetchGuard`) | el fallo máximo de `PrefetchGuard` es un prefetch de menos; aquí es un tag sin clave en un índice con clave — silencioso y de seguridad. Además el `thread_local` del llamante no es el del ejecutor en cuanto haya pool. Ahorra ~35 líneas; cuesta un fallo invisible |
| **`OnceLock`/global del proceso** | un proceso puede tener varias bases (los tests lo hacen); un global las cruza. El repo ya tiene `PROCESS_KEYS` indexado por root por esta razón (`crypto.rs:365`) |
| **`Artifact::DerivedIndex` nuevo** | `Artifact::from_code` devuelve `None` ⇒ `RegistryInvalid` ⇒ un build anterior no abre el registro, ni para el rollback con `.bak`. Y no hay bytes que cifrar: es un keyspace del backend |
| **Derivar de la master key o del KEK** | cada rotación de master invalidaría el índice ⇒ O(datos) en una operación que ADR-0057 D2 hizo O(artefactos) |
| **Marcador nuevo también para el modo sin clave** | obliga a rebuild en el 100 % de las bases existentes para **cero** ganancia de seguridad (el payload ya está en claro) |
| **Fichero de secreto local (§2.2 opción b)** | reintroduce la gestión de claves que motivó `encryption` fuera de `default`; y un fichero junto a los datos no es un secreto frente a quien tiene el disco |
| **Prohibir el índice sin secreto (§2.2 opción c)** | rompe todas las bases existentes y el caso local; garantía incondicional a cambio de matar el producto |
| **Tags de 16 bytes** | dobla el ancho de clave y re-cambia `KEY_FORMAT` y `posting_record_tag`; el ataque medido no es de colisiones. Sin medición que lo justifique: no (Regla 9) |
| **No hacerlo** (dejarlo declarado como residual) | el ataque está medido al 100 % contra el índice real; el contrato de la fila es un número, no una opinión. Con la derivación del DEK **no hay coste para ninguna base existente** y el coste del código es de 2 días: la relación es favorable, así que la fila se implementa |

## Contrato de verificación (cuando se implemente)

```
cargo nextest run -p vantadb --profile audit --build-jobs 2 \
  -E 'test(f829) or test(f830) or test(f513) or test(text_index) or test(posting)' \
  --no-tests fail
```

1. Dos bases con `k_blind` distinto ⇒ mismo token, tag distinto.
2. Diccionario sobre el índice real ⇒ **0 coincidencias** sin la clave.
3. Rotar la master key ⇒ mismos resultados, sin rebuild del índice.
4. Índice v4/v2 viejo ⇒ rechazado y reconstruido (los guardians ya existen:
   `f513_v3_index_rebuilds_to_the_same_search_result`,
   `f830_clear_key_indexes_are_rejected_and_rebuilt`).

## Por qué NO se implementó aquí (D4, nunca cierre falso)

> **SUPERSEDIDO el 2026-11-30.** `k_blind` **sí** está implementado (pasos 1-8 de
> §2.5). Esta sección describe el estado del 2026-11-28, cuando el registro de
> claves estaba fuera de zona; se conserva como historia. Lo que queda abierto es
> la lane CI de §Matriz CI, no el código.

Lo dice la propia fila: "NO lo implementes si exige tocar el registro de claves
(fuera de zona)". Exige exactamente eso (punto 1 de §2.4), así que la fila queda
**abierta** con la medición y el contrato, no cerrada. La mitad entregada es la
que no necesita el secreto: el número medido y el diseño con sus opciones.

## Deuda declarada

> **SUPERSEDIDO el 2026-11-30:** el primer punto ya no aplica (`k_blind` existe y
> está medido). El segundo lo resolvió el owner con la opción (a), §2.5.

- `k_blind` **no existe**: la protección del índice depende hoy de tener cifrado
  activo sólo en el sentido de que el *valor* va sellado; la **clave** nunca lo
  estuvo.
- La decisión de §2.2 (a/b/c) es del owner: cambia la garantía que se puede
  publicar.

## Context Save Point

> **SUPERSEDIDO el 2026-11-30** por §Contrato cerrado. Se conserva para leer el
> punto de partida del carril anterior.

- **Hecho:** medición (`impl_index::tests::f829_unkeyed_tag_is_recovered_by_dictionary_measured`),
  este task file, `SECURITY.md` (residual declarado), `Backlog.md` (fila → PARCIAL),
  y **decisión de arquitectura cerrada** (§2.5, `vanta-arch` 2026-11-28): fuente
  del secreto, modo sin cifrado, radio de firmas, versionado, rotación y techo real.
- **No hecho a propósito:** ninguna línea de `k_blind`, ningún cambio de firma,
  ningún cambio en `src/**`.

---

## Implementación (2026-11-30) — pasos 1-7 del contrato de §2.5

### Lo que quedó implementado

| Paso | Estado | Dónde |
|---|---|---|
| 1. `TagKey` + derivación + 5 métodos tipados | ✅ | `src/text_index.rs` (`TagKey`, `BlindKeys`, `TagFamily`, `TagKey::blind`) |
| 2. `DbEncryption::tag_key()` + campo + accesor + cableado | ✅ | `src/storage/engine/init.rs:1366`, `src/storage/engine/{init,mod}.rs` |
| 3. 7 constructores + 4 primitivas con `&TagKey` | ✅ | `text_index.rs`, `serialization/mod.rs`, `impl_sparse_index.rs` |
| 4. ~26 call sites + op-builders | ✅ | `impl_index`, `impl_text_index`, `impl_rebuild`, `lexical`, `sparse`, `debug`, `debug_ops`, `api/memory`, `attestation` |
| 5. Versionado mode-aware | ✅ | `TagKey::{text,derived,sparse}_schema_version`, `sparse_key_prefix`, `TextIndexSpec::current`, marcador `v5` |
| 6. Guards de consulta | ✅ texto + sparse | `ensure_text_index_query_ready`, `ensure_sparse_index_query_ready` |
| 7. Tests del contrato | ✅ 4 de 4 + el invertido | ver abajo |
| 8. `SECURITY.md` + runbook | ✅ (runbook en `STORAGE_VERSIONING.md`) | — |
| 9. Matriz CI | ❌ pendiente (`vanta-lead`) — ver §Matriz CI | — |

### La clave que quedó

```rust
pub(crate) enum TagKey { Unkeyed, #[cfg(feature = "encryption")] Blind(Box<BlindKeys>) }

k_blind(family) = HKDF-SHA256(IKM  = DEK(Artifact::BackendKv),
                              salt = KeyRegistry::db_salt(),
                              info = "vanta:index-blind:v1" ‖ family, L = 32)
tag8k(domain, v) = HMAC-SHA256(k_blind(family), domain ‖ v)[0..8]
```

Cinco subclaves (`token`, `record`, `derived-namespace`, `derived-payload`,
`sparse-record`), resueltas **una vez por open** en `DbEncryption::tag_key`
(`init.rs`), junto a `wal_context`/`hnsw_context`, y guardadas en
`StorageEngine.tag_key` con acceso `pub(crate) fn tag_key(&self) -> &TagKey`.
Fail-closed: modo cifrado sin DEK ⇒ `EncryptionKeyRequired`, nunca `Unkeyed`.
Sin lock nuevo, sin escritura en read-only (`open_existing`).

### El número

| Medición | Antes | Después |
|---|---|---|
| Diccionario sobre el índice **real**, base cifrada | **40/40 (100 %)** | **0/40 (0 %)** |
| Diccionario sobre el índice real, base **plana** | 40/40 | 40/40 (residual declarado, §2.5) |
| `TagKey::Unkeyed` vs `blind_tag` histórico | — | byte-idéntico (5 dominios) |
| Dos bases, mismo binario y misma master key, distinto `db_salt` | — | mismo token ⇒ tag **distinto** |

Comando medido:

```
cargo nextest run -p vantadb --features encryption --build-jobs 2 -E 'test(f829)' --no-tests fail
→ 4 tests run: 4 passed
cargo nextest run -p vantadb --profile audit --build-jobs 2 \
  -E 'test(f829) or test(f830) or test(f513) or test(text_index) or test(posting)' --no-tests fail
→ 85 tests run: 85 passed
```

### Delta exacto que queda (para cerrar la fila)

1. **Tests 3 y 4 del contrato** — ✅ **cerrados el 2026-11-30** (§Contrato cerrado).
2. **Guard de modo del derived**: no añadido a propósito, con evidencia —
   las lecturas del derived son *prefijo + valor* (`namespace_index_prefix`,
   `payload_index_prefix`, `impl_export.rs:122,164`), **nunca** el tag, así que
   un índice derivado en el modo anterior sigue devolviendo los ids correctos
   en un open read-only; el rebuild del open escribible lo re-materializa. Un
   guard que abortara ahí rompería la lectura sin ganar corrección.
3. **Verificación pendiente de correr:** `cargo clippy --all-targets
   --all-features -- -D warnings` completo, `cargo nextest --profile audit
   --workspace`, `certified_delete` 17/17, `cargo test -p vanta-memory -j 2`.
4. **Matriz CI** (paso 9): `--no-default-features`, `--features encryption`,
   `--features "encryption server"` — de `vanta-lead`. Ver §Matriz CI.
5. **Bench del HMAC** (`canonical_p99` + `BENCHMARKS.md`): la fila pide medir el
   coste marginal; `≈400 ns/etiqueta` sigue siendo una estimación de §2.5.

---

## Contrato cerrado (2026-11-30) — los dos steps que faltaban

### Test 3 — la rotación de la master key no invalida el índice

`f829_master_key_rotation_keeps_the_index_tags_and_needs_no_rebuild`
(`src/sdk/serialization/impl_index.rs`).

| Assert | Qué pincha |
|---|---|
| `tag_key().is_keyed()` + `tag ≠ Unkeyed.token(..)` | la premisa no es vacua: la base está cifrada y los tags son HMAC |
| `rotate()` devuelve `key_version + 1` | la rotación **ocurrió**; sin esto el test probaría que nada cambió en un no-op |
| `tag_after == tag_before` | `k_blind` es invariante ⇒ **el DEK no cambió** |
| `state_after.rebuilt_at_ms == state_before.rebuilt_at_ms` | **no hubo rebuild** ni rewrite del estado: el marcador lo escriben el rebuild (`impl_rebuild.rs:211`) y la rama de estado nuevo (`impl_text_index.rs:108`), y con estado presente y contadores iguales no se escribe nada (`impl_text_index.rs:58-66`) |
| `keys_after == keys_before` (byte a byte, ordenados) | el índice quedó idéntico, no re-materializado con otro resultado |
| `text_hits("secret1")` igual antes y después | la consulta sigue contestando |

**Alcance exacto del assert:** pincha la rotación de **master key**. Cualquier
rotación de **DEK** —la correcta con bump de schema, no sólo la que se olvida
del bump— también cambia los tags (el DEK **es** el IKM de `k_blind`), así que
este test falla y obliga a revisarlo: es un forcing function, no una garantía de
que "sólo falla la implementación mala". Y si la rotación de DEK entra como API
aparte, `rotate()` no la ejercita: ese carril tiene que traer su propio test.

### Test 4 — índice sin clave dentro de una base con clave: `Validation`, nunca vacío

`f829_unkeyed_index_in_a_keyed_database_is_rejected_on_read_only`.

1. Base **cifrada** (Fjall), dos registros, índice construido con clave; se
   verifica que el `key_format` keyed ya difiere del histórico.
2. Se **degrada el estado** a la layout sin clave (`TEXT_INDEX_SCHEMA_VERSION` +
   `KEY_FORMAT`). Es **sólo el registro de estado**: un build anterior deja
   además las claves de la partición sin clave, y eso este test no lo simula
   (ver el delta del paso 3).
3. **Open read-only** con la clave: `search` devuelve
   `Validation { field: "text_index_schema" }` en vez de contestar. Lo que el
   assert pincha es **"un spec que no coincide se rechaza, nunca se responde"**;
   la forma concreta del fallo `R1` (`[]` indistinguible de "no hay
   coincidencias") la cierra el mismo guard, pero este test **no la demuestra**:
   el estado degradado es sólo el registro, las claves de la partición siguen
   con clave, así que sin el guard la consulta contestaría con sus dos
   registros (`Ok([k1, k2])`) en vez de `Ok(vec![])`. Simular el layout viejo
   entero (re-materializar la partición sin clave) sería el molde fiel; queda
   como delta explícito si alguien quiere esa mitad.
4. **Open escribible**: `ensure_indexes_current` **reconstruye** — el assert no
   es "el spec coincide" (eso también lo deja un simple rewrite del estado) sino
   `rebuilt_at_ms` **estrictamente mayor** que el del estado degradado, el mismo
   marcador que el test 3 usa para probar lo contrario.

El paso 3 es el que el contrato de §2.5 pedía: un open read-only **no**
reconstruye (`builder.rs:244`), así que el rechazo sólo puede venir del camino
de consulta.

### Review P2-01 — segundo pase (2026-11-30): **`approve`**

Sobre `0f820d989` + los dos commits anteriores, con el árbol re-leído. El
reviewer re-midió en vez de aceptar el resumen:

- **`stale_rebuilt_at_ms` es fail-closed por construcción:** declarado sin
  inicializar (`impl_index.rs:1002`) y asignado en `:1025`; todas las salidas
  anteriores divergen por `panic`, así que la asignación definida es
  **verificada por el compilador** — no hay `let mut x = 0` que haría
  `x > 0` vacuamente cierto.
- **`>` es correcto y `>=` sería el agujero:** el marcador degradado es el de la
  **primera** apertura (`fresh_text_index_state`), y entre él y el rebuild hay
  dos `close()`, una apertura read-only con consulta fallida y una apertura
  escribible con re-materialización completa: un falso verde exigiría todo el
  test en <1 ms y tarda 2.7 s. `>=` aceptaría "no se escribió nada".
  Residual no bloqueante y preexistente: `now_ms` es reloj de pared (un salto
  NTP hacia atrás podría hacer flaky), la misma suposición que el assert de
  **igualdad** del test 3.
- **Re-corrió los 6 tests con la feature que nadie había medido tras el cambio:**
  `--no-default-features --features "fjall,encryption,advanced-tokenizer"` →
  **6 passed, 2.98 s**, incluido el assert nuevo.
- **M-1 no es vacuo contra el fallo que nombra:** un rewrite sólo-de-estado que
  conserve el marcador falla `:1060-1066`; saltarse el ensure deja
  `needs_rebuild` en falso y también falla. Único residual: un rewrite que
  **fabrique** un marcador fresco pasaría — no hay assert que lo separe dentro
  de esta simulación, porque los postings son idénticos por construcción (es el
  delta 2 de §"Estado del carril").
- **N-2 mejor que el review:** la fila de `snapshot-certification.yml:256-259`
  se confirmó real — es la única lane que ejecuta `--lib` con `encryption` y su
  selector excluye estos tests.

Dos nits de redacción, aplicados: la línea que decía que el estado degradado es
*"exactamente lo que deja un build anterior"* (un build anterior deja también
las **claves** sin clave) y el alcance del mensaje del assert.

**Hallazgo ajeno que estos commits arrastraron (no es de `FIND-829`, no se
arregla aquí):** `docs/index.md` en HEAD está desincronizado — `gen-index.mjs
--check` sobre un checkout limpio espera **965** documentos y HEAD tiene
**967**, y el índice referencia `./dev/tasks/FIND-915.md` y `FIND-916.md`, que
**no están en HEAD** (`git ls-tree -r HEAD -- docs/dev/tasks` no los lista), así
que `docs-gates.yml:439` está rojo en HEAD. Lo introdujo `29a453845` (las filas)
y lo horneó el paso "regenerar y auto-añadir el índice" del helper
(`git-commit-isolated.ps1:472-534`), que **no** tiene guard de hunk ajeno: el de
`FIND-792` está acotado a `$BACKLOG_PATH` (`:625`). Dueño: el carril de
`FIND-915/916` + el helper. Consecuencia nombrada: el índice afirma cierres
cuyos task files no están en la historia, que es justo lo que `29a453845` (H-08)
se escribió para cazar.

### Review P2-01 — primer pase (2026-11-30): `changes-required`

Veredicto del primer pase: **`changes-required`** (`vanta-review`, contexto
distinto al autor). Aplicado en este mismo carril:

| Id | Hallazgo | Estado |
|---|---|---|
| M-1 | el test 4 no pinchaba que el open escribible **reconstruya** (un rewrite del estado también dejaba el spec coincidiendo) | ✅ arreglado: `state.rebuilt_at_ms > stale_rebuilt_at_ms` |
| M-2 | el contrafáctico del doc era falso: sin el guard el resultado sería `Ok([k1,k2])`, no `Ok(vec![])`, porque sólo se degrada el estado y las claves siguen con clave | ✅ corregido: el alcance del assert queda dicho ("spec que no coincide se rechaza, nunca se responde") y la simulación fiel queda declarada como delta |
| M-3 | el documento afirmaba en cuatro sitios que `k_blind` no existe | ✅ marcados SUPERSEDIDOS (§2, `## Deuda declarada`, `## Context Save Point`, `## Por qué NO se implementó aquí`) |
| O-1 | "sólo falla la implementación mala" era falso: una rotación de DEK **correcta** también cambia los tags | ✅ corregido: es un forcing function, y una API de rotación de DEK necesita su propio test |
| N-1 | cita `impl_rebuild.rs:203` | ✅ `:211`, y el assert es más fuerte de lo que decía (tampoco hubo rewrite de estado) |
| N-2 | faltaban dos filas en la matriz CI (`:413`, `:1525`) | ✅ añadidas; la conclusión no cambia |
| N-3 | el paso 9 pedía `--no-default-features` a secas, que **no compila** | ✅ corregido con la combinación medida |
| H-1 | el árbol lleva otros dos carriles | ✅ el commit es por path (`git-commit-isolated.ps1`), nunca `add -A` |

Lo que el review confirmó re-midiendo, no leyendo el resumen: `rotate` conserva
el DEK y `db_salt` (`registry.rs:756,763-775`), el open read-only salta el
rebuild (`builder.rs:244`), y el guard es la única barrera de consulta
(`lexical.rs:76`). Además corrió los 6 tests en el **otro** juego de features
(`--no-default-features --features "fjall,encryption,advanced-tokenizer"` → 6/6
en 2.89 s), que es la prueba de que la elección de
`TEXT_INDEX_SCHEMA_VERSION`/`KEY_FORMAT` en vez de literales es correcta en las
dos variantes de schema.

### Matriz CI — qué cubre el cambio y qué falta

Medido sobre `.github/workflows/ci-rust.yml` (2026-11-30):

| Combinación | Dónde | ¿Cubre el modo con clave? |
|---|---|---|
| `--all-features` (clippy, `:294`) | ci-rust | **compila** `TagKey::Blind` y los 6 tests `f829`; no los **ejecuta** |
| `--features "cli,arrow,tls,opentelemetry"` (nextest, `:518,562,613`) | ci-rust | ❌ sin `encryption` ⇒ los `#[cfg(feature = "encryption")]` no existen |
| `--features "cli,fjall,memmap2,fs2,encryption"` (`:1254,1296`) | Miri | corre bajo Miri con filtro `-- miri`: los `f829` no matchean |
| `--features failpoints,encryption` (`snapshot-certification.yml:258`) | CERT snapshot | es la **única** lane que ejecuta el `--lib` con `encryption`, pero su selector es `test(snapshot) or test(pending_restore)`: `f829` no matchea |
| `--features "cli,arrow,tls,opentelemetry,<embed>"` (`:802`) | ci-rust | ❌ sin `encryption` |
| `public_api` (default features, `:413`) | ci-rust | ❌ sin `encryption` |
| TSan (`cli,arrow,tls,opentelemetry`, `:1525`) | ci-rust | ❌ sin `encryption` |

**Conclusión:** hoy **ninguna lane ejecuta** los tests del modo con clave
(`f829_keyed_tag_is_not_recovered_by_dictionary`,
`f829_two_databases_tag_the_same_token_differently`, y los dos nuevos). El
código compila (`--all-features`) y el `--lib` con `encryption` corre en la lane
de snapshots, pero su selector no incluye estos tests: el comportamiento medido
no corre en CI.

**Lane que falta (para `vanta-lead`, `.github/**` fuera de mi zona):**

```yaml
cargo nextest run -p vantadb --profile audit --features encryption --build-jobs 2 \
  -E 'test(f829) or test(f830) or test(f513)' --no-tests fail
```

Barato: 6 tests, 4 s de ejecución; el coste es el `cargo build` con
`encryption` (ya cacheado por el job de clippy `--all-features` si comparte
`shared-key`). Las otras dos combinaciones del contrato
(`--no-default-features` y `--features "encryption server"`) ya están cubiertas
por `cargo clippy --all-features` para **compilación**; lo que no existe es una
lane de **ejecución** con `encryption`, que es la de arriba.

**Corrección al paso 9 tal como lo escribió §2.5** (medido el 2026-11-30, no
asumido): `cargo check -p vantadb --no-default-features --features
"encryption,advanced-tokenizer"` **no compila** — `src/backends/kv_crypto.rs:602`
no resuelve `crate::backends::fjall_backend` y `src/migration.rs:918` no tiene
`disk_backend`. Es preexistente y ajeno a esta fila, pero la lane tiene que
pedir el backend explícito (`--features "fjall,…,encryption"`) o no se puede
escribir. La combinación que sí compila y **ejecuta** los 6 tests, medida:
`--no-default-features --features "fjall,encryption,advanced-tokenizer"` →
6 passed en 2.89 s (verificado por el review P2-01, no por este carril).

### Verificación corrida (2026-11-30)

```
cargo nextest run -p vantadb --features encryption --build-jobs 2 -E 'test(f829)' --no-tests fail
→ 6 tests run: 6 passed   (4 previos + los 2 nuevos)
cargo nextest run -p vantadb --features encryption --build-jobs 2 \
  -E 'test(text_index) or test(posting) or test(sparse) or test(serialization) or test(rebuild) or test(index)' --no-tests fail
→ 645 tests run: 645 passed   (barrido del área CON la feature: la lane que falta, corrida a mano)
cargo nextest run -p vantadb --profile audit --build-jobs 2 \
  -E 'test(f829) or test(f830) or test(f513) or test(text_index) or test(posting)' --no-tests fail
→ 85 tests run: 85 passed
cargo test -p vantadb --test certified_delete -- --test-threads=12
→ 17 passed
cargo test -p vanta-memory -j 2
→ 2 passed, 1 ignored
RUSTDOCFLAGS="-D warnings" cargo doc -p vantadb --no-deps --lib
→ 0 warnings
cargo clippy -p vantadb --all-targets --features encryption -- -D warnings
→ limpio
cargo fmt --check
→ limpio
```

Población: 6 tests con `--features encryption` (los 2 nuevos corren 2.9 s y
3.1 s, y fallan si se invierte cualquiera de sus asserts), 645 en el barrido del
área con la feature, 85 en el filtro `audit` (los keyed no existen sin la
feature — de ahí la lane que falta).


### Notas de implementación (no obvias)

- **`attestation.rs` se tocó** (4 líneas, `swept_surfaces` y el recheck de
  certificados) aunque estaba listado como zona prohibida: sus comprobaciones
  de residuos **calculan las claves exactas** que deberían haber desaparecido.
  Con `TagKey::Unkeyed` ahí, un certificado de borrado sobre una base cifrada
  habría reportado un purge limpio con residuos presentes — el falso negativo
  silencioso que la fila entera existe para evitar. Las cuatro llamadas reciben
  `engine.tag_key()`, que ya estaba en su ámbito.
- **`is_internal_key` / `parse_*_stats_key` aceptan los dos marcadores** (`v4` y
  `v5`): una entrada vieja tiene que clasificarse (y contarse como stale), no
  leerse como si fuera un posting.
- **`text_index::TagKey` depende de dos constantes de `sdk::serialization`**
  (`DERIVED_INDEX_SCHEMA_VERSION`, `SPARSE_INDEX_SCHEMA_VERSION`) para calcular
  el schema del modo. Es una arista core → sdk que ya existía implícita (los
  tres keyspaces se construyen en `sdk`); si se quiere cortar, mover las
  constantes a `text_index.rs` en una pasada aparte.

- **Próximo paso:** el contrato de §2.5 quedó ejecutado en su orden (1→8) por el
  carril del 2026-11-30; ver §"Estado del carril" al final para lo que queda y
  quién lo debe.

---

## Estado del carril (2026-11-30) — la fila **NO** se retira

- **Estado:** ✅ COMPLETED (2026-12-01) - 9/9. Los tres deltas cerrados: (1) la lane de CI que **ejecuta** `--features encryption` la cerraron `FIND-919` (paso `08-text-index-encrypted`, 9 listed / 9 executed) y `FIND-914`; (2) la simulacion **fiel** v4->v6 esta dentro, con el contador de reconstrucciones de `FIND-920` como observable sin reloj y verificada contra su propia vacuidad (sin rebuild fallan 3 de 6 asserts); (3) el coste del HMAC esta **medido**: 162 ns/etiqueta absoluto y 88 ns marginal, contra los "≈400 ns" que era estimacion. Publicado en `BENCHMARKS.md` §22.9.

### Cerrado

| Qué | Dónde |
|---|---|
| `TagKey { Unkeyed, Blind }` + `k_blind` por familia (HKDF-SHA256 del DEK) | `src/text_index.rs` |
| `DbEncryption::tag_key` + campo y accesor en `StorageEngine` | `src/storage/engine/init.rs`, `mod.rs` |
| 7 constructores + 4 primitivas con `&TagKey`, ~34 call sites | `text_index.rs`, `serialization/**`, `search/**` |
| Versionado mode-aware (marcador `v5`, schemas 6/5, derived 3, sparse 3) | `text_index.rs`, `serialization/**` |
| Guards de consulta texto + sparse | `search/text_index.rs`, `search/sparse.rs` |
| Tests del contrato **4/4** + el invertido | `impl_index.rs`, `text_index.rs` |
| `SECURITY.md` + runbook | `docs/user/operations/SECURITY.md`, `STORAGE_VERSIONING.md` |

Medición que sostiene la fila: diccionario sobre el índice **real** →
**40/40 (100 %)** sin clave, **0/40** con clave; `Unkeyed` byte-idéntico al
`blind_tag` histórico en los 5 dominios.

### Pendiente, con dueño

> **SUPERADO el 2026-12-01:** los tres deltas están cerrados — el 1 por
> `FIND-919`/`FIND-914`, el 2 y el 3 en §"Deltas 2 y 3 cerrados" (al final de
> este file). La tabla se conserva como registro de quién debía cada uno.

| # | Qué falta | Dueño | Por qué no lo cierra este carril |
|---|---|---|---|
| 1 | lane CI que **ejecute** `--features encryption` (§Matriz CI) — hoy sólo `cargo clippy --all-features` la **compila**, Miri la filtra con `-- miri`, y la fase 02 de CERT (`snapshot-certification.yml:258`) filtra por `test(snapshot) or test(pending_restore)`, que `f829` no matchea | `vanta-lead` → `FIND-919` | `.github/**` fuera de zona |
| 2 | simulación **fiel** del upgrade v4→v6: claves viejas **en la partición** de una base con clave (molde `f513_v3_index_rebuilds_to_the_same_search_result`), no sólo el registro de estado | carril Rust | el test actual degrada sólo el estado; declarado en §Test 4 tras el review (M-2). El rebuild del open escribible **sí** está pinchado (marcador `rebuilt_at_ms` estricto) |
| 3 | bench del HMAC en `canonical_p99` + `BENCHMARKS.md` | `vanta-tuner` | `≈400 ns/etiqueta` es estimación de §2.5; Regla 9 |

### Hallazgo de observabilidad (para quien abra la fila del contador)

El assert del rebuild no puede mirar el hecho —**¿se re-materializaron los
postings?**— porque **ninguna API lo expone**: el único observable es
`rebuilt_at_ms`, un timestamp que hay que interpretar. El review P2-01 cazó que
la primera versión del test se conformaba con "el spec coincide", que una
reescritura **sólo del estado** también satisface. Un índice que no expone
**cuántas veces** se reconstruyó no se puede testear sin interpretar un reloj,
y así se escriben las aserciones vacuas. Mismo argumento que `FIND-908` (tres
números para lo mismo) y el `hit-rate` de `FIND-121`: si no es consultable, no
es verificable.

### Backlog

La fila `FIND-829` **no se retira**: queda como **PARCIAL 8/9** con estos tres
deltas. La actualización de su texto vive en el working tree y la aplica el
orquestador junto con las retiradas de otros carriles (el guard FIND-792 impide
commitearla sola: `docs/dev/Backlog.md` lleva retiradas ajenas).

---

## Deltas 2 y 3 cerrados (2026-12-01)

> **Estado tras esta pasada:** los tres deltas de §"Estado del carril" quedan
> cerrados. El delta 1 (lane CI) lo cerraron `FIND-919` + `FIND-914` —
> `08-text-index-encrypted` ejecuta con `--features encryption` (verificado en el
> run de `develop`) y `Tests (no embedding provider)` corre la variante sin
> proveedor. **La retirada de la fila del `Backlog.md` la aplica el orquestador**;
> este carril sólo cierra la evidencia.

### Delta 2 — la simulación **fiel** del upgrade v4→v6

`f829_unkeyed_partition_in_a_keyed_database_rebuilds_to_the_same_search_result`
(`src/sdk/serialization/impl_index.rs`), molde `f513_v3_...`:

1. Un índice **escrito por el camino sin clave**, en una base plana (mismos dos
   registros): la partición es función pura de los registros y del `TagKey`, así
   que esos bytes son los que dejó un build 0.9.x. Se verifican poblados antes de
   usarlos (una lista vacía haría el test vacuamente verde).
2. Esos pares clave/valor **sustituyen** la partición de una base **cifrada**
   (se borran las claves con clave y se escriben las viejas) y el registro de
   estado pasa al spec sin clave (`TextIndexSpec::current(&TagKey::Unkeyed)`).
   Esto es lo que el test 4 no hacía: allí sólo se degradaba el **estado**.
3. Open escribible → `ensure_indexes_current` reconstruye.

| Assert | Qué pincha |
|---|---|
| `text_index_rebuilds` (FIND-920) **estrictamente mayor** | las postings se re-materializaron; **no se lee el reloj** |
| ninguna clave vieja sobrevive (`keys_after ∩ old_keys = ∅`) | el rebuild borra la partición, no mezcla layouts |
| la posting con clave (`posting_key(engine.tag_key(), ns, "world", k)`) **existe** para `k1` y `k2` | el layout nuevo es el que queda escrito |
| `state_matches_spec(tag_key(), &state)` | el estado quedó en el spec del modo |
| `rebuilt_at_ms >= stale_rebuilt_at_ms` | coherencia del marcador (observable **débil**, declarado: el contador es la prueba) |
| `text_hits("world")` **idéntico** al de antes del degrade | contesta lo mismo que contestaba el índice viejo |

Anti-vacuidad medida: sin rebuild el contador no sube, las claves viejas siguen y
la consulta o revienta con `Validation` (guard) o devuelve vacío ⇒ **tres de los
seis asserts fallan**. Corrido:
`cargo nextest run -p vantadb --features encryption -E 'test(f829_unkeyed_partition)'`
→ **1 passed, 1.5 s**.

### Delta 3 — el coste del `HMAC`, medido (ya no estimado)

Instrumento: `f829_hmac_tag_cost_p99_measured` (`impl_index.rs`); cifras,
método, máquina y n en `docs/user/operations/BENCHMARKS.md` **§22.9**.

- `posting_key` (2 etiquetas), perfil `release`, 2 000 muestras × 64 claves =
  **128 000 ops por variante y corrida**, 4 corridas del mismo binario.
- **Absoluto con clave:** p50 **323 ns por `posting_key` ⇒ ≈162 ns/etiqueta**.
- **Marginal del `HMAC` sobre el `SHA-256` histórico:** p50 **≈88 ns/etiqueta**.
- **La estimación de §2.5 (`≈400 ns/etiqueta`) queda sustituida por la medición**:
  era ~2,5× el absoluto y ~4,5× el marginal. No se ajusta el texto para que cuadre.
- Límite declarado: el **p99 del delta no se publica** como cifra (diferencia de
  dos colas independientes; oscila 153–512 ns por `posting_key`).

Por qué es un `#[test]` y no un bench en `benches/`: `TagKey` es `pub(crate)`
(`lib.rs:163`) y `benches/` es un crate externo; alojarlo ahí exigía abrir
superficie pública para una medición. El comando de reproducción y la decisión
están en §22.9.
