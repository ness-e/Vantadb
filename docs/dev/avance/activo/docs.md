---
title: "Avance — Documentación de producto y gates de docs"
kind: review
status: active
description: "Registro del trabajo completado sobre la capa de documentación: gates de docs, capa product-first y tooling del corpus"
tags: [vantadb, avance, docs]
---

# Avance — Documentación de producto y gates de docs

> Registro consolidado del trabajo completado sobre `docs/`: gates de CI (links, schema, secretos, índices),
> tooling del corpus (stamper de frontmatter) y la capa de documentación orientada a producto.
> IDs originales conservados.

### Capa product-first: decisión de adopción (`FIND-323`)
- **Fecha:** 2026-11-24
- **Objetivo:** El repo tenía referencia exhaustiva pero ninguna capa de decisión: qué es VantaDB, si sirve para un caso concreto y qué runtime elegir. Curaduría sobre `PYTHON_SDK.md`, `TS_SDK.md`, `NODE_SDK.md`, `BINDINGS_NAMESPACES.md` y `ARCHITECTURE.md`, sin duplicar contenido.
- **Resultado:** ✅ Tres páginas nuevas, cada una con su `kind` derivado de la ruta:
  - `docs/user/concepts/what-is-vantadb.md` (concept): qué es en un párrafo con cada cláusula enlazada, más **9 filas de "qué NO es"**, cada una apuntando al documento que posee esa frontera.
  - `docs/user/IS_IT_FOR_ME.md` (howto): **13 casos de uso** × veredicto (built-for / fit / partial / not-a-fit) × qué obtienes × qué debes aceptar × fuente.
  - `docs/user/WHICH_RUNTIME.md` (howto): **8 runtimes** × cuándo usarlo, persistencia, capa cognitiva y referencia, más instalación por runtime y las trampas native-vs-WASM y de paridad.
  - Regla "una verdad, un fichero": **36 enlaces a `docs/api/**`, 0 firmas copiadas**; cero cifras de performance (solo enlace a `BENCHMARKS.md`, Regla 11). `docs/api/**` no se tocó.
- **Verificación:** `check-docs` 0 · `check-links` 0 · `gen-index --check` 0 · markdownlint 0 issues en las 3 páginas · orphans 0/720 · las 3 aparecen en `docs/index.md`, `docs/user/index.md` y `llms.txt`.
- **Commit:** `0b99ae80b`
- **Notas:** los gates cazaron 5 enlaces rotos (rutas `../` escritas como si el fichero estuviera en `concepts/`) y 3 afirmaciones sin fuente que se borraron antes del commit. **Incógnita para el owner:** el repo no declara un runtime oficialmente recomendado para un proyecto nuevo; la jerarquía de `WHICH_RUNTIME.md` se deriva de las tablas de los SDKs, y declarar un default es decisión de producto.

### `segment()` BOM-safe + self-test del stamper en CI (`FIND-713`)
- **Fecha:** 2026-11-24
- **Objetivo:** Cerrar el segundo lector del mismo fichero que `FIND-707` dejó pendiente: `segment()` probaba `src.startsWith("---\n")` sobre el texto crudo, así que un BOM convertía el bloque de frontmatter en `prose` (`safe:true`) y lo entregaba al único escritor de segmentos (`wikilinks-to-md.mjs`). Y cablear el `--self-test` del stamper, que solo corría a mano.
- **Resultado:** ✅ Un solo normalizador (`bomLength`, `lib.mjs:146`) usado por `parseFrontmatter` y `segment()`; el BOM se emite como segmento propio para no romper `segmentsRoundTrip`. 7.º caso del self-test (RED contra `HEAD` real → exit 1; GREEN 7/7) con 3 mutantes muertos. Step en el job `docs-schema` de `docs-gates.yml` (sin `if:`, required en `main`: bloquea `develop → main`). Gates: `check-links`/`check-docs`/`check-secrets`/`wikilinks-to-md --self-test` en 0, `--write` idempotente (794 unchanged), `actionlint` 0.
- **Commit:** `b319de9fb`
- **Hallazgo derivado (fila `FIND-719`):** **ningún job de `docs-gates` es required en `develop`** (los 10 contexts requeridos son de Rust), así que el gate de docs solo muerde en el PR de release.
- **Deuda:** `segment()` sigue sin la rama "bloque cerrado en EOF sin salto final" que `parseFrontmatter` ganó en `FIND-707` (0/795 exposición; 3 docs con `[[` en frontmatter) · `check-structure.findOrphanProse` es un 7.º lector BOM-ciego.

### El extractor de API contaba `impl` de tipos privados (`FIND-736`)
- **Fecha:** 2026-11-25
- **Objetivo:** El índice de API y el **ADR Gate** emitían `rust impl T` sin consultar si `T` era público, así que cualquier helper interno recién añadido aparecía como item de superficie y **exigía un ADR que no correspondía**. Al cerrar `FIND-733` reportó `+ rust impl llm::EmbedCache` y `+ llm::WarmLocal` sobre `struct` **sin `pub`**.
- **Resultado:** ✅ `extractRust` arma ahora el conjunto de tipos públicos **después** del walk (declaraciones `pub` en módulos recorridos + nombres de `pub use`) y filtra `impl`/`method` contra él. Matching por último segmento: un `Foo` privado puede heredar el veredicto de un `Foo` público — **falso positivo elegido a propósito** sobre el falso negativo que ocultaría un `impl` público real.
- **Delta medido:** `rust impl` **176 → 130** (−46) · `rust method` **490 → 482** (−8) · rust surface **1718 → 1664** · total 3 lenguajes **2716 → 2662** · **added 0** (puramente sustractivo). Los 8 métodos perdidos son todos de tipos `pub(crate)`: `AlignedBlob` ×4, `NodeBytes::as_slice`, `ProcessCryptoGuard::acquire`, `WalVerifyStatus::{as_str,is_ok}`. Familias de los 46: guards (9), dobles de test `Mock*`/`Fake*`/`Passthrough*` (12), servicios E2E de `server::bootstrap` (6), helpers privados del motor (13), artefactos no-tipo (5).
- **Efecto sobre el ADR Gate:** (1) añadir un `impl` a un tipo privado/`pub(crate)` **ya no** cambia el conteo → no exige ADR; `--changed 06485fe8e..HEAD` pasó de **+3 a +1** (`executor::parse_iql`) y los dos fantasmas de `FIND-733` desaparecen. (2) Sin cambios para `impl` de tipos `pub` o nombrados por `pub use`. (3) **Mejora no buscada: ampliar visibilidad ahora sí produce delta** (`struct Foo` → `pub struct Foo` genera `+ rust impl Foo`), así que el gate ve antes lo que no veía. (4) Caso que podría ocultar, declarado con **0 instancias medidas**: un `impl` escrito a mano sobre un `pub struct` generado por macro; el golden del compilador lo cubriría por otra vía.
- **Verificación:** `--self-test` **19/19** · `--api-surface` con el delta pegado · `rg 'impl .*::(EmbedCache|WarmLocal)' docs/api/` = 0 · review P2-01 ronda 1 `changes-required` (F1/F3/F4/F6 corregidos; F2/F5/F8 documentados con evidencia; F7 rechazado por Regla 7) → ronda 2.
- **Commit:** `459ff361a`
- **Nota de aterrizaje:** `docs/index.md` de su commit incluye las filas de `MCP-44` y `MEM-71` (task files de otros carriles, aún sin trackear): en un checkout aislado son enlaces colgantes hasta que aterricen, y `gen-index --write` se corre en el cierre de wave.

### El gate de docs del workspace vuelve a medir (`FIND-755`)
- **Fecha:** 2026-11-26
- **Objetivo:** `FIND-740` dejó `vanta-memory` en verde pero midió que el workspace seguía rojo en 4 crates. Un paso de docs que siempre falla no se puede exigir: nadie distingue "empeoraste" de "ya estaba", y cada carril que quiera comprobar su documentación hereda el ruido y acaba ignorando el comando. Cerrar los 43 links.
- **Resultado:** `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --keep-going` **exit 0, 0 diagnósticos** (antes: **48 líneas `^error`**, 24 sitios con `-->`, exit **101**). Clasificación por sitio, que es el entregable: **19 resueltos** con la ruta real, **21 aplanados** a code span por apuntar a un ítem privado, **2 a code span** por target inexistente bajo el feature set medido y **1 URL desnuda**. **Cero** `#[allow(rustdoc::*)]` nuevos.
- **El criterio que separa "resolver" de "aplanar":** los 9 links de `crypto.rs` más los de `attestation`, `entity::linking`, `error`, `operator_registry`, `shred` y `scheduler` (vantadb-server) son docs de **módulo** (`//!`) y se resuelven en el scope del **padre** cuando el `pub mod m;` lleva `///` (hallazgo del review de `FIND-740`): `pub struct Cipher` "no está en scope" en la doc de su propio módulo pero sí es alcanzable por ruta. Se resolvieron, no se aplanaron. Los 21 privados traen su propia prueba de irresolubilidad en el diagnóstico (`this link will resolve properly if you pass --document-private-items` = no resuelve en el gate), y el review descartó el caso que el gate no ve: un privado **con re-export público** (`rg 'pub use.*(...)'` → 0).
- **Regresión encontrada en el camino:** `vanta-memory` **ya no estaba en verde**. `note_backfill`, código nuevo de `FIND-745` (`16f22af45`, verificado con `git log -S`), linkeaba `derived_health`, una `fn` privada. La premisa del ticket ("ya está en verde") dejó de ser cierta dos commits antes de esta sesión: **"verde" no es durable sin el gate cableado**, que es justo el argumento de la fila. Se tocó esa línea (y `src/wal.rs:21`) fuera del scope del encargo, 1 línea de doc cada una, declarado en el task file.
- **Hallazgo que mueve la propuesta de CI:** el job `rustdoc` de `docs-gates.yml` **ya existe** pero corre **sin** `-D warnings` — construye el artefacto y **no mide** (el comentario del workflow dice que falla con links rotos y es falso), y su contexto no está en `REQUIRED` de `ci-gate.yml`. Y agregarle `-D warnings` **no alcanza**: el build del artefacto (`--document-private-items`) tiene **33 lints distintos** en 4 crates (15 `vantadb`, 9 `vantadb-python`, 6 `vantadb-mcp`, 3 `vanta-memory`), incluidos dos lints **que no son de links** (`invalid_html_tags` ×6, `redundant explicit link target` ×1). La mitad cableable queda en **`FIND-761`**: step nuevo con el comando medido en verde, sin `continue-on-error` (mismo criterio que clippy) + el context en `REQUIRED`.
- **Verificación:** gate **exit 0 / 0** (re-corrido por el reviewer por su cuenta) · `--document-private-items` **exit 101 / 33** (reproducido por el reviewer) · `git diff -U0` filtrado a líneas no-doc **vacío** (38 inserciones / 38 borrados, todas `///`/`//!`) · `rg 'allow\(rustdoc'` en los 5 crates **0** · `cargo fmt --check` **0** · `cargo check --all-targets` de los 5 crates **0** · clippy subset del `pre-commit` **0** · `check-links`/`check-docs` **0**.
- **Review P2-01:** `vanta-review` (contexto fresco, report-only) → ronda 1 `changes-required` con **0 Blocking, 2 Medium, 3 Low, ninguno en los 24 ficheros de código**: M-1 `status: completed` con la sección de review vacía; M-2 el contrato de la fila tenía dos mitades y sólo se cumplió una (→ esta entrada + `FIND-761`); L-1 contradicción de redacción sobre `src/wal.rs`; L-2 aritmética 18→**19** resueltos; L-3 el aplaneo sí quita hipervínculos del artefacto (aceptado, declarado). Todos cerrados.
- **Commits:** `eefc5e328` (24 ficheros, doc only) · este commit (cierre: Backlog + esta entrada + veredicto de review).
- **Deuda:** `--all-features` sin medir (`--document-private-items` sí, 33 — en `FIND-761`); `FIND-719` sigue abierto: **ningún job de `docs-gates` es required en `develop`**, así que el gate propuesto sólo muerde en el PR de release hasta que se toque esa lista. `gen-index` **no** se corrió (instrucción de la wave): `docs/dev/tasks/FIND-755.md` y `FIND-753-760.md` aparecen como ORPHAN informativos hasta el cierre de wave.

### La vista privada del artefacto de docs vuelve a medir (`FIND-761`)
- **Fecha:** 2026-11-26
- **Objetivo:** `FIND-755` cerró la superficie **pública** (`cargo doc -D warnings` sin `--document-private-items`). La otra —la del **artefacto publicado**, `docs-gates.yml:558` con `--all-features --document-private-items`— seguía sin medir: el job corre `cargo doc` **sin** negar warnings (genera un tarball y no juzga, aunque su comentario diga que falla con links rotos) y su contexto no está en `REQUIRED` (`ci-gate.yml:36-55`). Y negar ahí no alcanza: es **otra superficie**.
- **Resultado:** contrato `cargo doc --no-deps --workspace --all-features --document-private-items -- -D warnings`: **exit 101 / 41 `^error`** (36 diagnósticos + 5 `could not document`) → **exit 0 / 0**. Los **36** lints por crate: **`vantadb` 20 · `vantadb-python` 8 · `vantadb-mcp` 5 · `vanta-memory` 2 · `vantadb-wasm` 1**. Por clase: **14 resueltos** con la ruta real · **1** aplanado por privado real (`worker_loop_batched`) · **11** aplanados por target inexistente bajo la cfg/feature medida (`Self::put` tras `#[cfg(test)]` ×2, `StorageEngine::filter_field` que ya no existe ×2, el par `rayon`/`not(rayon)` de `existing_for_batch`, la `const` local `RECALL_ENVELOPE_META_BYTES`, `SearchHit` ×4 e `int` que son nombres de **Python**) · **10** de otros lints (`invalid_html_tags` ×6, `redundant_explicit_link_target`, `bare_urls`, `invalid_rust_codeblocks`, y un `co_access[A][B]` que Markdown leía como *reference link*). **Cero** `#[allow(rustdoc::*)]`, cero `continue-on-error`.
- **El número del ticket no se reprodujo: era 36 en 5 crates, no 33 en 4.** El 33 se midió **sin** `--all-features` (`FIND-755` §Incógnitas 1 lo dice y su review lo reproduce), y con la pata de features entran dos bloques gateados: `src/llm.rs` (`#[cfg(any(feature = "remote-inference", feature = "embed-local"))]`, `src/lib.rs:120-121`, ninguno en `default`) y `watch_config` (`#[cfg(feature = "hot-reload")]`). El 5.º crate, `vantadb-wasm`, tampoco figuraba en la lista del ticket. El desglose 15/9/6/3 no cuadra con ninguna lectura uniforme (contar `^error` incluye un `could not document` por crate; contar lints no), así que no se usa para reconciliar: quedan los dos totales medidos. Aritmética de las 36: **34 líneas `-->` + 2 diagnósticos sin `-->`** (`lsm.rs:5`, doc de módulo; `worker.rs:7`, code block) y un sitio con 2 lints en la misma línea (`temporal.rs:376`).
- **El crate "nuevo" era el binding PyO3:** `vantadb-python` no estaba en `FIND-755` y rompía por otra razón — sus docstrings son **contratos de Python** (`list[SearchHit]`, `list[int]`) que rustdoc intenta leer como links, sobre un `pub(crate) struct VantaPySearchHit` con `#[pyclass(name = "SearchHit")]`. Aplanar ahí no pierde enlaces: nunca lo fueron, y un `[X](path)` aparecería **literal** en el `help()` de Python.
- **Por qué el repo necesita DOS steps y no uno:** el gate público **no procesa** módulos privados (`src/lsm.rs:5`, `SegmentRegistry`, es invisible ahí) y el privado genera lints que sólo existen con la flag (`private_intra_doc_links`). Unificar deja una superficie sin gate; con el público como `required` y el privado como **step nuevo del mismo job** (árbol caliente, coste = una segunda invocación de `cargo doc`), las dos quedan juzgadas. Además: `rg 'cargo doc' .github/workflows/` → **3 líneas, todas del mismo job**; si este job no mide, nadie mide.
- **Verificación:** contrato **0/0** · gate público de `FIND-755` **exit 0 / 0** (sin regresión) · `git diff -U0` filtrado a no-doc **vacío** (24 ficheros, 46/35, todas `///`/`//!`) · `rg 'allow(rustdoc'` **0** · `cargo fmt --all -- --check` **0** · clippy del `pre-commit` **0** · `check-docs` / `check-links` **0**. La regresión que `FIND-755` cerró (`note_backfill` → `derived_health`) **no** se reintrodujo: el fichero no está en el diff.
- **Desviación declarada:** 1 línea de `vantadb-wasm/src/worker.rs` (fence `ignore` → `text`) fuera de la lista de ficheros del ticket, porque sin ella el contrato es inalcanzable — mismo patrón que la desviación de `FIND-755`.
- **Review P2-01:** `vanta-review` (contexto fresco, report-only) re-corrió las **dos** superficies por su cuenta (`0/0/0` cada una) y re-derivó los 12 aplanados por visibilidad/cfg en vez de aceptar la tabla. Ronda 1 `changes-required`: **0 Blocking en los 24 ficheros de código** (*"la superficie de rustdoc está cerrada de verdad y sin debilitar el bar"*), 1 Blocking de bookkeeping (se borraba la fila con el cableado CI sin heredero → fila **`FIND-763`**, el mismo fallo que la ronda 1 de `FIND-755`), 3 Medium (procedencia del 33; delta +5 nombrado para un +3; "14 lints/13 líneas") y 4 Low, todos cerrados en el commit de cierre.
- **Commits:** `d9bb8f5f9` (24 ficheros de código doc-only + task file + fila del Backlog sustituida por `FIND-763` + esta entrada) · `119adb750` (cierre del review P2-01: R-1/R-2 y veredicto de la ronda 1-bis) · este commit (fija los hashes)
- **Deuda / incógnitas:** el cableado queda **registrado en `FIND-763`** (una incógnita no es un ítem de backlog: B-1 de la review): step nuevo con `RUSTDOCFLAGS: "-D warnings"` + `cargo doc --no-deps --workspace --keep-going` **antes** del step del artefacto (no comparten fingerprint) y el context `Generate API reference (rustdoc)` agregado a `REQUIRED`. **`FIND-719` sigue abierto** (ningún job de `docs-gates` es required en `develop`, así que el gate sólo muerde en el PR de release). Con los 36 cerrados, la superficie del artefacto **también** podría negar (exit 0 medido hoy): una de las dos invocaciones tiene que entrar para que no vuelva a quedar sin juzgar.

### El gate de rustdoc no fallaba en local porque en Windows la superficie es otra (`FIND-769`)
- **Fecha:** 2026-11-26
- **Objetivo:** `FIND-763` cableó el gate de rustdoc y **en su primer run real falló** (run `45804272736`, `ab3dae37f`, exit **101**, `private_intra_doc_links` sobre `create_snapshot`) mientras la **misma orden** había sido medida en verde **dos veces** en local (`FIND-755` + reviewer). Había que discriminar la causa antes de tocar un link: si era el toolchain, arreglar links era tratar el síntoma.
- **Resultado — cuál de las tres era:** **ninguna de las dos primeras.** (1) *toolchain*: **descartada**, los dos lados son `1.95.0` (`docs-gates.yml:546` → `rust-setup` exporta `RUSTUP_TOOLCHAIN`, `action.yml:85-92`; el log del run lo imprime; local `rustc 1.95.0 (59807616e 2026-04-14)`). (2) *feature set*: **descartada como causa del fallo** (el `env:` del step sólo añade `RUSTDOCFLAGS`). (3) *árbol/superficie*: **confirmada**, con un discriminador que el ticket no listaba — **la cfg de plataforma**. El único sitio marcado vive en la doc de un `pub fn create_snapshot` **`#[cfg(unix)]`** (`src/storage/engine/mod.rs:1611`); en Windows ese ítem **no existe**, así que rustdoc nunca procesa su doc. **El instrumento local no mide las dos superficies de rustdoc: mide las del host.**
- **No eran ~21 sitios: era 1.** Y no es que `-D warnings` corte en el primero — la cara roja introdujo **dos** links privados deliberados y rustdoc reportó **los dos** en la misma pasada, así que el "1 error" del run es el universo completo de privados de la superficie pública de `vantadb` (los otros **7** crates documentaron sin un solo diagnóstico).
- **Segundo techo del instrumento, medido:** el step corre `--workspace` y `vanta-proxy` declara `features = ["encryption"]`, así que hay **unificación de features**. Un `-p vantadb` deja `encryption` **off** y produce 2 `unresolved link` espurios (`src/wal.rs:2115,2117`) que el gate nunca ve: **`-p` no predice el step**. El cross-doc al target linux desde Windows tampoco es viable (`croaring-sys` exige `x86_64-linux-gnu-gcc`). Conclusión operativa: **el único entorno que vale para la superficie unix es el runner de CI**; en local se duplica el comando exacto (workspace, no `-p`) y no se extrapola su verde a los ítems unix-only. Queda escrito en el propio step (`docs-gates.yml`, 5 líneas de comentario, encima del step).
- **Arreglo:** 1 línea, doc-only — el link entre corchetes a `is_mutable_after_snapshot` pasó a code span (ítem privado, no resoluble en la superficie pública: mismo patrón que `FIND-755`/`FIND-761`). **Cero** `#[allow(rustdoc::*)]`, cero `continue-on-error`, el gate intacto.
- **Prueba de dos caras (comando exacto del step, toolchain del job):** **roja** — 2 links privados deliberados en `snapshot_restore` y `snapshot_restore_with_backend` → `exit 101`, 3 `^error` (2 lints + `could not document`). **Verde** — revertidos → `exit 0`, **0** `^error`, **0** diagnósticos de link. El gate no está apagado: muerde. Ojo con leerla al revés: **la cara verde es la superficie Windows y NO ve el sitio real** (`#[cfg(unix)]`); que la cara unix quedó verde sólo lo dice el próximo run de CI.
- **Verificación:** `git diff -U0 -- src/` filtrado a no-doc **vacío** (1 línea, doc) · `rg 'allow\(rustdoc' src/` **0** · `cargo fmt --all -- --check` **0** · `check-links`/`check-docs` **0** · `actionlint docs-gates.yml` **0**.
- **Deuda:** la superficie **unix** sigue sin medible en Windows (cross-doc bloqueado por `croaring-sys`): el verde de las **7** crates documentadas en host (y el de `vantadb` en la superficie Windows) es todo lo que el instrumento local puede afirmar; la cara unix sólo la mide el run de CI. `FIND-719` sigue abierto (el job `rustdoc` no es required en ningún ruleset).

### El registro de features restateaba el `Cargo.toml` y se desincronizó en tres puntos (`FIND-808`)
- **Fecha:** 2026-11-27
- **Objetivo:** `docs/dev/architecture/FEATURES.md` afirmaba tres cosas medibles y las tres eran falsas contra `HEAD` (`b361c96d4`): `default` con **nueve** flags (`:32`, real **cinco**), el wheel PyPI compilando el core con `default-features=false` (`:51`, `vantadb-python/Cargo.toml:25` no lo hace) y un workflow `ci-rust-10.yml` que **no existe** (`:15`, `:36`, `:62`; el vivo es `ci-rust.yml`). La ruta que citaba la fila (`docs/FEATURES.md`) tampoco existía: el fichero es `docs/dev/architecture/FEATURES.md`.
- **Resultado:** ✅ Tres correcciones con cita real y un reparto de propiedad explícito. (a) Fila `default`: `cli`, `fjall`, `memmap2`, `fs2`, `roaring` — literales de `Cargo.toml:156`; y las cuatro filas que se declaraban `✅ default` sin estarlo (`arrow`, `advanced-tokenizer`, `sysinfo`, `rayon`) pasan a `🟡 opt-in`. (b) Fila `python_sdk`: `vantadb-python/Cargo.toml:25` consume el core **sin** `default-features = false`, así que el efecto neto del wheel es `default + rayon`. (c) Las tres citas del workflow inexistente pasan a `ci-rust.yml` con línea medida (`:1119-1146` para el comentario de Miri sin `roaring`). La tabla agregada de §«Cobertura en CI» —la copia que envejeció— se reemplaza por tres lanes medidas (`:469`/`:512`/`:562` tests, `:280` clippy `--all-features`, `:1128-1129` Miri) y un puntero a [`docs/feature-matrix.md`](../../../feature-matrix.md) §2, que es quien posee combinaciones, cobertura y coste. La tabla **por feature** se conserva: `feature-matrix.md:14-15` la declara su dueña.
- **Drift derivado, corregido en el mismo párrafo (medido, no heredado):** `:70` decía que Miri corre `cli,fjall,memmap2,fs2` — corre `…,encryption` (step `Miri Test (core - unsafe patterns)`); `:74` remataba «11 features ejercidas en runtime», aritmética que sólo cerraba con los nueve defaults falsos; `:45` decía que `remote-inference` no está en ninguna lane de test (sí: job `Tests (embeddings features)`, legs `--lib`); `:46` decía que `chaos_integrity` «no corre en CI» (corre en la certificación pesada, `certification.yml` / `nightly.yml`, no en el Fast Gate).
- **La ronda 1 de la review cazó un error propio, del mismo tipo que el ticket (ronda 2):** el primer intento reemplazó «11 features en runtime» por «la unión es 8», midiendo la string de `--features` e ignorando la **unificación**: las tres lanes de nextest seleccionan cinco `-p` y `vantadb-server`/`vantadb-mcp` piden ocho features cada uno (`vantadb-server/Cargo.toml:21-30`, `vantadb-mcp/Cargo.toml:14-23`), más `remote-inference` por dev-dep de `vanta-memory/Cargo.toml:59` ⇒ la unión es de **13**. Corrección: la página **no publica lista cerrada**; nombra el mecanismo y delega en `feature-matrix.md` §4. La misma ronda obligó a que la leyenda deje de usar `opt-in`/`ci` como conjunción, a citar `ci-rust.yml` por **nombre de step** (los números ya rotan con `FIND-807`) y a comprimir la cabecera a sus 6 líneas originales para que las citas entrantes de `feature-matrix.md:33,35,79` (`FEATURES.md:32/:51/:48`) sigan apuntando a las filas correctas.
- **Reparto de propiedad (por qué no se duplica la matriz):** [`docs/feature-matrix.md`](../../../feature-matrix.md) existe desde `FIND-219` (`5deca8c78`), su §1 ya detectaba estos tres puntos como *stale* y declara explícitamente que el registro por feature vive en `FEATURES.md`. Duplicar la tabla de cobertura era exactamente el mecanismo que produjo el «11». Una lista duplicada es la que se desincroniza.
- **Verificación:** `node scripts/docs/check-docs.mjs` **exit 0** (`GATING: all clear`) · `node scripts/docs/check-links.mjs` **exit 0** (0 broken markdown, 3682 internos) · `rg 'ci-rust-10' docs/dev/architecture/FEATURES.md` → **0** · listas comparadas literalmente: doc `cli, fjall, memmap2, fs2, roaring` ≡ `Cargo.toml:156` `["cli", "fjall", "memmap2", "fs2", "roaring"]` · cero cambios en `Cargo.toml`, `docs/feature-matrix.md`, `src/**` y `.github/**`.
- **Deuda:** (1) `docs/feature-matrix.md:31-37` todavía describe estos dos puntos como *stale* — tras esta corrección ya no lo son, y la matriz es fuente protegida en este carril; necesita una línea, sin número `FIND-*` asignado acá porque el rango 814+ está en disputa con los carriles vivos (`FIND-807`/`FIND-798`). (2) La fila `FIND-808` del Backlog **sigue presente**: `docs/dev/Backlog.md` arrastraba un hunk ajeno sin commitear (`0/1`: la retirada de `FIND-798`), y commitear el fichero hornearía el cierre de un carril cuyo código no está en historia — el incidente que `git-commit-isolated.ps1` rechaza con exit 9 (FIND-792). Se retira cuando ese carril cierre.
- **Pre-mortem evitado:** la lista de flags se copió de `Cargo.toml:156`, no de la fila del Backlog ni de `feature-matrix.md`; el estado del wheel se leyó de `vantadb-python/Cargo.toml:25`; `docs/feature-matrix.md` no se tocó.
- **Ronda 1-bis (sobre la ronda 1):** el revisor cerró B1/B2/B3/M1/M3 y cazó **un Blocking nuevo, del arreglo mismo**: §Cobertura citaba por nombre el step `Run tests (Audit profile, core)`, que existe solo en las lanes de Linux y macOS — Windows corre `Run quick integrity tests (Windows)` con `--profile ci-windows`, así que el identificador "común" no era común. Corregido citando los tres **jobs** (`Tests (Linux)` / `Tests (Windows)` / `Tests (macOS)`) y el perfil de cada uno; la leyenda acota `✅ ci` a lanes de `ci-rust.yml` (los workflows de release no cuentan) y se agrega la única feature declarada sin fila (`embed-local`), al final de la tabla para no mover las anclas `:32`/`:48`/`:51` que cita la matriz.
- **Review P2-01:** `vanta-review` (contexto fresco, 5 rondas, verificación por blob) → **`approve`** con 0 Blocking. Lo que cazaron las rondas, todas propias del arreglo y medidas: la "unión de features" era 8 cuando la unificación da **13** (`-p` de las tres lanes + `vantadb-server`/`vantadb-mcp`/`vanta-memory`); el step citado no existía en la lane de Windows (`Run quick integrity tests (Windows)`, perfil `ci-windows`); acotar `✅ ci` a `ci-rust.yml` dejó `failpoints` sin lane válida; ampliarlo desautorizó la frase pre-existente de `rocksdb`, que **sí** corre tests en la certificación (`certification.yml:271,281`). Cierre: 20 filas con `✅ ci` y lane medida, 7 sin mark y con 0 hits, `wasm` cubierta por `💀 no-op`.
- **Task file:** [`docs/dev/tasks/FIND-808.md`](../../tasks/FIND-808.md)

### La matriz daba por stale el documento que ya se había corregido (`FIND-819`)
- **Fecha:** 2026-11-27
- **Objetivo:** `docs/feature-matrix.md:31-37` narraba el estado de `FEATURES.md` en vez de afirmar el suyo: «stale aggregate row in `FEATURES.md:32`», «same class of drift at `FEATURES.md:51`», «it also cites a `ci-rust-10.yml` that no longer exists». Tras `FIND-808` las tres frases eran falsas — la fuente de verdad había envejecido porque el documento que la cita se corrigió.
- **La premisa de la fila era falsa en su forma:** la matriz **no** decía los datos viejos; decía los correctos y le colgaba a `FEATURES.md` los tres defectos que ya no tenía. Se corrige la atribución, no el dato. Ningún valor se copió de la fila: se releyó `Cargo.toml:156` y `vantadb-python/Cargo.toml:25`.
- **Resultado:** párrafo reescrito en **7 líneas — exactamente las que ocupaba**, así que `:55` y `:75-76` (las dos citas por línea que `FIND-215` hace desde el Backlog) y los seis headings (`:20/:42/:65/:88/:98/:114`) no se movieron. Los tres puntos, una línea cada uno: (a) cinco flags con `Cargo.toml:156` como única copia; (b) el wheel no apaga defaults — `vantadb-python/Cargo.toml:25` citado por línea, neto `default + rayon` (§2 fila 7); (c) la cadena del workflow inexistente desaparece y se sustituye por la regla que nombra la causa real: workflows por el **filename que existe**, nunca por un basename renombrado.
- **Ronda 1 de la review (P2-01) cazó dos defectos propios, del mismo tipo que el ticket:** (1) la regla nueva decía «workflows por archivo, **nunca por línea**» y la propia página la falsifica en `:55` (`release-binaries.yml:120-127`) y `:107` (`ci-rust.yml:972,975`) — 19 citas `file:line` en total — y además diagnosticaba mal la causa: lo que falló no fue un número de línea, fue un **basename renombrado**; reescrita a «filename real vs basename renombrado», y con ella la afirmación negativa sobre `arrow`/`advanced-tokenizer`/`sysinfo`/`rayon` se borró (era copia literal de `FEATURES.md:32` y redundante con `:24` y `:57`). (2) el Step 5 se marcaba ✅ incluyendo un commit que no existía: el commit lo hace el orquestador y ahora lo dice. Los dos conteos volátiles (`3689` internos, `102` ocurrencias) se sacaron de la prosa por la misma razón.
- **Duplicación eliminada:** la matriz deja de hablar de `FEATURES.md`. Su `:14-15` ya declara el reparto (registro por feature allá, combinaciones acá), así que el párrafo no necesitaba re-narrar el otro fichero. Mueren dos citas salientes (`FEATURES.md:32`, `:51`); sobreviven `:79`→`48` y `:80`→`60`, re-medidas contra `HEAD`.
- **Anclas verificadas DESPUÉS del edit** (no antes): `:55` = fila `release-binary` · `:75-76` = precedencia jemalloc/mimalloc · headings idénticos a los que `FEATURES.md:32`(§1-2), `:41`(§4), `:66`(§2), `:92`(§4) referencian. UTF-8 sin BOM, `§`/`²` intactos.
- **Verificación:** `node scripts/docs/check-links.mjs` **exit 0** (0 broken markdown) · `node scripts/docs/check-docs.mjs` **exit 0** (`GATING: all clear`) · `rg -c 'ci-rust-10' docs/feature-matrix.md` **exit 1 → 0** · listas comparadas literalmente: matriz `cli, fjall, memmap2, fs2, roaring` ≡ `Cargo.toml:156` `["cli", "fjall", "memmap2", "fs2", "roaring"]` · cero cambios en `Cargo.toml`, `FEATURES.md`, `src/**` y `.github/**`.
- **Deuda:** (1) `.opencode/AGENTS.md:466` **sigue listando nueve defaults** — tercera copia de la misma lista, la primera que lee todo agente; `.opencode/**` estaba prohibido en este carril, necesita fila propia. (2) `rg 'ci-rust-10' docs/` global: más de 100 ocurrencias en 37 ficheros de otros dueños (`Backlog.md` `FIND-399`, `docs/index.md` generado, `TEST_MAP.md`, `master-index.md`, `avance/**`); el contrato se cumple en el fichero que esta tarea posee. (3) `feature-matrix.md:107` (pre-existente, **no tocado**) afirma que el string a cambiar está en `ci-rust.yml:972,975`; `:972` es el `name` del job y `:975` es `timeout-minutes`, el string real está en `:988`. Mismo defecto de clase en un párrafo que no es el de esta tarea: merece fila propia.
- **Pre-mortem evitado:** (a) anclas — 7 líneas por 7, verificadas después; (b) duplicación — la matriz dejó de citar a `FEATURES.md` en ese párrafo; (c) de memoria — los tres datos se midieron contra `Cargo.toml:156` y `vantadb-python/Cargo.toml:25`; (d) Backlog — no se tocó (lo retira el orquestador, `FIND-818` lo está editando).
- **Task file:** [`docs/dev/tasks/FIND-819.md`](../../tasks/complete/FIND-819.md)

### Triaje de la cola Media: seis filas retiradas con evidencia (FIND-203, FIND-265, FIND-331, FIND-391, FIND-397, FIND-453)
- **Fecha:** 2026-11-30
- **Objetivo:** 48 filas Media medidas contra HEAD antes de creer su premisa (ver docs/dev/tasks/TRIAGE-media-2026-11-29.md). La hipotesis de partida no se cumplio en las premisas (40 de 48 se sostienen) pero si en la evidencia: 14 de 48 citas apuntan a linea movida o fichero borrado.
- **Resultado:** se retiran seis filas con veredicto medido: FIND-203 FALSA (cita enchmarks/update_markdown.py, inexistente en todo el repo; residual re-registrado en FIND-912), FIND-265 FALSA (sus cuatro rutas de docs/user/glosario/ no existen; el mojibake CP437 sobrevive en src/, re-registrado en FIND-913), FIND-391 y FIND-397 YA-RESUELTAS (AGENTS.md ya mide en vez de citar cifra; la migracion de skills dejo .opencode/skills/ en 4 dirs), FIND-331 YA-RESUELTA (antadb-node@0.9.0 publicado en npm desde 2026-10-20) y FIND-453 DUPLICADA de FIND-332.
- **Verificacion:** check-docs 0, gen-index 0, check-closure -Diff 0, 252 filas con 0 tablas mal formadas.
- **Notas:** las dos FALSAS se retiran **con re-registro**, no solo con borrado: el defecto de fondo sobrevive en otro sitio. Las 14 citas muertas restantes se corrigen en un commit aparte (estan inventariadas en el triaje).

### Revision completa del onboarding: 4 P0 cerrados y 2 gates nuevos (2026-12-02)
- **Fecha:** 2026-12-02
- **Objetivo:** revisar el onboarding **de principio a fin** (README, README_ES, QUICKSTART, MCP.md, instaladores, empaquetado, primer arranque) porque la auditoria del 2026-12-01 encontro que **el comando mas visible del README no existia**. Tres auditores de scope disjunto verificaron **99 lineas ejecutables y todos los snippets** contra el codigo, con cuatro veredictos separados: existe / no existe / firma distinta / solo con una version no publicada.
- **Resultado:** **4 P0** cerrados en 5 commits. (i) `mcp_init.rs` emitia `["server","--mcp","--profile",...]` - `Commands::Server` no declara `--profile`, asi que clap abortaba **antes de abrir la DB** y el cliente veia 0 tools; ademas no emitia `--db` (la base aterrizaba en el CWD del IDE) y la entrada de `opencode` usaba el esquema de Cursor (`command` string + `args` + `env`), que OpenCode ignora. Ahora emite `--db` absoluto, el perfil solo por entorno, y `opencode` con `type:local` + `command` array + `environment`. (ii) El README y el README_ES ensenaban ese mismo argv inexistente: el camino canonico (`server --mcp --db <abs>`, que **si funciona en 0.9.0**) pasa a ser la primera accion, y `mcp init` queda como conveniencia `0.10.0+` con nota de version y alternativa manual. (iii) `search_batch("agent/main", queries=...)` tenia **firma inventada** (`search_batch(vectors, top_k)`): el snippet del Quickstart lanzaba `TypeError` en el paso 5 de 6. (iv) Homebrew declaraba `version "0.10.0"` con los **sha256 reales de 0.9.0** (404 en `brew install`) y winget llevaba un `InstallerSha256` que **no era de ningun asset publicado**.
- **Test que impide la recaida:** `test_generated_argv_parses_with_the_real_cli` extrae el argv de los 4 clientes y lo pasa por **`Cli::try_parse_from`**. No existia **ni un solo** `try_parse_from` sobre `server` en el repo, y por eso 6 tests congelaban el literal invalido: verificaban la forma de lo que producen, no que funcione.
- **Verificacion:** `cargo test -p vantadb --lib -- cli_handlers::mcp_init` **17 passed**; `cargo test -p vantadb-mcp --lib config` **4 passed**; `clippy -p vantadb -p vantadb-mcp --all-targets -- -D warnings` limpio; `node scripts/docs/check-cli-commands.mjs` **61 comandos, 0 fallos**; `node scripts/docs/check-packaging-versions.mjs` **0.9.0 en los 4 manifiestos**; `gen-index --check` **0**; `check-links` **0**; `check-doc-examples` **dentro de presupuesto**; `sh -n install.sh` y `actionlint` **0**.
- **Los dos gates, probados fallando:** `check-cli-commands` con `vanta-cli mcp --profile brain` (**el comando que se shippeo**) -> **EXIT 1**; con `vanta-cli server --mcp --db X` -> **EXIT 0**. Y una bandera de una **variante hermana** (`rebuild-index --http`) -> **EXIT 1**, que es la prueba de que el gate **no** es un grep global de `long = "` (ese grep habria aprobado `--profile`, porque si existe bajo `init`). `check-packaging-versions` sobre el arbol previo -> **EXIT 1** (`0.9.0` vs `0.10.0`).
- **El script que causaba el drift manual, borrado con razon:** `scripts/update-homebrew-formula.sh` tenia **tres** defectos (ruta que no existe, `sed` sin direccionar que reescribia los 4 digests con el ultimo calculado, `grep -oP` GNU-only) y **sin `set -e` salia 0 tras fallar**: "nunca actualizo nada" era su comportamiento, no una sospecha. El procedimiento real vive en `Formula/vantadb.rb:17-22`.
- **Un carril se equivoco y se corrigio:** el arreglo de la documentacion sustituyo `mcp --profile brain` por `mcp init`, que **tampoco existe en 0.9.0** (`git cat-file -e v0.9.0:src/cli_handlers/mcp_init.rs` -> *path exists on disk, but not in v0.9.0*). Verificado en revision y devuelto: es el patron de toda la auditoria - **el arreglo verifica contra el arbol, no contra lo publicado**. De ahi nace `FIND-946`.
- **Deuda derivada, con dueno:** `FIND-943` (`verify_clean_installs.py` no instala de ningun registro y no corre en CI, pese a un reporte que dice 5/5 PASS), `FIND-944` (`opencode` escribe en `.opencode/` relativo al CWD), `FIND-945` (pip sin sdist en 11 releases y sin wheel macOS Intel), `FIND-946` (el Gate 1 no valida contra el tag), `FIND-947` (dos formulas Homebrew tracked), `FIND-948` (winget nunca publicado y 4 documentos lo venden), `FIND-949` (aritmetica del catalogo MCP +-1), `FIND-950` (`Formula/README.md` remite a un script borrado).
- **Commits:** `e5d222f0c` (docs: onboarding), `53bc00e94` (docs: autocorreccion del fallback silencioso), `4912a2d95` (packaging + 2 gates), `08a3f11b0` (docs: jerarquia 0.9.0/0.10.0), `eae26cc10` (codigo: argv de `mcp init` + test de parseo).
- **Task file:** sin task file individual: el detalle vive en los 5 mensajes de commit y en las filas `FIND-943`..`FIND-950`.

## Lote de correcciones 2026-12-04/05 (piloto)

| ID | Qué se cerró | Commit |
|---|---|---|
| `FIND-202` | COMPARISON sin claims sin fuente | `99258b2b2` |
| `FIND-398` | .opencode es repo separado, no submodule | `7971be0c0` |
| `FIND-474` | el runbook dice el estado real de vantadb-node | `287d56553` |
| `FIND-480` | el manifiesto documenta publish=false | `4c37f0f7a` |
| `FIND-505` | auditoria de embeddings: 10 hallazgos, 1 High con PoC | `e93e38a7a` |
| `FIND-1002` | path traversal en el lock cerrado | `142356d63` |
| `FIND-1003` | id del manifest validado como componente | `57d8bffa1` |
| `FIND-912` | bench local reproducible (meta con seed/params/entorno) | `68f15efcf` |

### Cierres del lote (2026-12-06)

- `FIND-260`
- `FIND-270`
- `FIND-457`
- `FIND-1005`
- `FIND-1008`
- `FIND-1009`
- `FIND-1014`
- `FIND-1015`

### Cierres de la ola C (2026-12-06)

- `FIND-1013`

### FIND-1042: EMBEDDED_SDK.md con la API real de scene
- **Fecha:** 2026-12-15
- **Objetivo:** el ejemplo usa SceneNodeWrite + set/get/delete/list y el campo name (sin simbolos inexistentes).
- **Resultado:** ✅
- **Commit:** fbd72cb22 + 800fe9c66

### FIND-1049: GC_TTL documenta Vec<u128> y las guias separan repo de publicado
- **Fecha:** 2026-12-15
- **Objetivo:** alinear el tipo con src/gc.rs y no prometer artefactos no publicados.
- **Resultado:** ✅
- **Commit:** b32315376 + 2245c0bf7

### FIND-1058: ventanas de deprecacion consistentes y markers reconciliados
- **Fecha:** 2026-12-17
- **Resultado:** ✅
- **Commit:** 7ccff16fe

### FIND-400: README: harness y comando versionados, entorno del runner no
- **Fecha:** 2026-12-17
- **Resultado:** ✅
- **Commit:** 37e5a11ff

### FIND-409: enmienda fechada de ADR-0030 con los nombres reales de workflow
- **Fecha:** 2026-12-17
- **Resultado:** ✅
- **Commit:** fea02422c

### FIND-464: cierre de los hallazgos W8 (tooling y periferia)
- **Fecha:** 2026-12-17
- **Objetivo:** Cerrar los 6 hallazgos W8 del audit profundo v0.9.0 con veredicto medido (stale/verificado/refutado), sin fijar números de inventario que envejecen, y corregir las citas a `benchmarks/update_markdown.py` (borrado en `4b39c1d25`).
- **Resultado:** ✅ W8-05 STALE · W8-06 VERIFICADO (excepción `fuzz/Cargo.lock` arreglada por FIND-404) · W8-07 VERIFICADO · W8-08 STALE PARCIAL (3 pares sh/ps1) · W8-09 VERIFICADO (0 `uses:` externos sin SHA) · W8-10 REFUTADA (`update_markdown.py` no existe). Citas muertas corregidas en `docs/dev/workflow/perf-bench-40.md:23,34` y `metricas/README.md:14`.

### Grafos de ingeniería (UA + Graphify): adopción condicionada y gate de publicación (`FIND-1113`)
- **Fecha:** 2026-12-22
- **Objetivo:** El grafo de Understand Anything se adoptó manualmente (`knowledge-graph.json`) **sin gate**: la corrida cambió de snapshot a mitad de camino y el árbol tenía cambios sin commitear. `docs/.obsidian/` entra al corpus porque no está excluido (`.understandignore:94` comentado), y las cifras del análisis (nodos, líneas, archivos) circulaban sin filtro declarado. Decidir si UA y/o Graphify se adoptan como grafo de ingeniería, con qué gate, y qué se excluye. Re-medido todo el 2026-12-22 sobre `HEAD 19c390c52`.
- **Decisión:** **Graphify se adopta** como índice estructural local (no-actual: commit declarado) y **UA no se adopta** hasta que pase el gate. Ninguno de los dos es gate de CI, artefacto commiteado ni fuente de verdad de una cifra:
  | Grafo | Alcance medido | Se adopta | Uso |
  |---|---|---|---|
  | **Graphify** | código-only: 1.251 archivos fuente distintos en nodos (manifest: 1.360), 28.071 nodos/72.205 aristas | ✅ sí, como **índice estructural no-actual**: su snapshot es viejo (PG-1), así que se cita con commit y toda existencia se re-verifica (PG-6) | estructura de código: god nodes, ciclos, comunidades, blast radius; `graphify update .` lo mantiene sin costo de API |
  | **UA (Understand Anything)** | código + docs + config + CI: 11.865 nodos/17.842 aristas/9 capas/tour 15 | ❌ **no adoptado todavía**: corrida sobre árbol sucio documentada (PG-1) + falla PG-2 → ninguna cifra suya se cita hasta regenerarlo con excludes y árbol limpio | narrativa arquitectónica, capas, onboarding, preguntas cross-artifact (cuando pase el gate) |
  | **CodeGraph / codebase-memory** | símbolos exactos | sin cambio | primera herramienta para navegación precisa (ya lo dice `.opencode/references/understand-anything.md:22`) |

- **Gate de publicación de un snapshot (PG-1..PG-6)** — mecánico, se verifica antes de usar el grafo en una decisión o de compartirlo:
  1. **PG-1 snapshot pinneado:** `git status --porcelain` vacío antes y después de la corrida, y el commit registrado por el grafo (UA `project.gitCommitHash`, Graphify `built_at_commit`) es prefijo de `git rev-parse HEAD`. Si el árbol estaba sucio o cambió durante la corrida, el snapshot **se descarta** (se re-corre): no representa ningún árbol único. Si el commit no coincide con HEAD, el snapshot **no es "actual"**: se usa solo como índice estructural citando su commit, y toda afirmación de existencia o de número se re-verifica con la herramienta directa (PG-6). Hoy: UA registra `2e510b04`, Graphify `711b759f`, HEAD `19c390c52` → ninguno es actual; UA además corrió sobre árbol sucio (descartado), Graphify queda como índice no-actual.
  2. **PG-2 corpus declarado y limpio:** 0 nodos bajo los paths excluidos de ese grafo (`graphify-out/`, `.understand-anything/`, `docs/.obsidian/`, `docs/archive/`, `node_modules/`, `target/`), y todo path con nodos está declarado en el corpus declarado (los directorios mixtos como `evals/results/` se declaran con su conteo: UA 95 archivos, Graphify 4 scripts / 20 nodos). Medición por nodo (`filePath`/`source_file` prefijo). Hoy: UA **falla** (1.228 nodos de `graphify-out/` + 24 de `docs/.obsidian/`), Graphify **pasa** (0 + 0).
  3. **PG-3 filtro declarado por cifra:** todo número se cita con su filtro y su fecha ("30 de 795 `*.rs` > 2.000 líneas totales", no "33 archivos"; "1.983 de 11.865", no "50%").
  4. **PG-4 query reproducible:** se cita el comando (`graphify god-nodes --top 20`, `graphify cycles`, script de conteo), nunca la prosa del reporte.
  5. **PG-5 el artefacto sigue siendo scratch local:** `.understand-anything/` está en `.gitignore:222` y `graphify-out/` en `:310` (`git ls-files .understand-anything` = 0). Adoptar un grafo no es commitearlo; si alguna vez se commitea (11,3 MB UA / 30 MB Graphify) es otra decisión.
  6. **PG-6 sin gate no hay adopción:** un grafo que falla PG-1..PG-4 puede usarse como pista, pero el hallazgo se re-mide con la herramienta directa (CodeGraph/`rg`/lectura) antes de cualquier decisión.

  **Quién corre el gate:** el carril que adopta o comparte un snapshot, antes de citarlo, y registra pass/fail por PG en su task file. No hay step de CI porque los artefactos no se commitean (PG-5). Chequeo ejecutable de PG-1 + PG-2 (PowerShell, raíz del repo):

  ```powershell
  @'
  const fs = require('fs'), cp = require('child_process');
  const head = cp.execSync('git rev-parse HEAD').toString().trim();
  const ua = JSON.parse(fs.readFileSync('.understand-anything/knowledge-graph.json'));
  const gf = JSON.parse(fs.readFileSync('graphify-out/graph.json'));
  const ok = (c) => head.startsWith(c) ? '==' : '!=';
  console.log(`HEAD ${head.slice(0,9)} · UA ${ua.project.gitCommitHash.slice(0,9)} ${ok(ua.project.gitCommitHash)} · Graphify ${gf.built_at_commit.slice(0,9)} ${ok(gf.built_at_commit)}`);
  const bad = ['graphify-out/', '.understand-anything/', 'docs/.obsidian/', 'docs/archive/', 'node_modules/', 'target/'];
  const count = (nodes, pathOf) => bad.map(b => `${b}=${nodes.filter(n => (pathOf(n) || '').replace(/\\/g, '/').startsWith(b)).length}`).join(' ');
  console.log('UA excluidos:', count(ua.nodes, n => n.filePath));
  console.log('Graphify excluidos:', count(gf.nodes, n => n.source_file));
  '@ | node -
  # hoy: HEAD 19c390c52 · UA 2e510b046 != · Graphify 711b759fb !=
  # UA excluidos: graphify-out/=1228 .understand-anything/=0 docs/.obsidian/=24 docs/archive/=0 node_modules/=0 target/=0
  # Graphify excluidos: graphify-out/=0 .understand-anything/=0 docs/.obsidian/=0 docs/archive/=0 node_modules/=0 target/=0
  ```

- **Cifras re-medidas (2026-12-22, con filtro):**

  | Dato | Valor | Filtro / comando |
  |---|---|---|
  | UA nodos/aristas/capas/tour | 11.865 / 17.842 / 9 / 15 | JSON completo; commit registrado `2e510b04` (analizado 2026-12-20T12:20Z) |
  | UA tipos de nodo | function 6.844 · document 1.434 · config 1.408 · file 1.116 · class 1.043 · pipeline 20 | idem |
  | UA tipos de arista | contains 7.892 · exports 3.404 · calls 3.060 · imports 1.710 · related 640 · depends_on 519 · documents 502 · **tested_by 80** · configures 21 · implements 8 · triggers 4 · inherits 2 | idem |
  | UA aislados | **1.983 de 11.865 (16,7%)**; **49,8%** solo sobre la capa no-símbolo (1.983 de 3.978 = config 1.408 + document 1.434 + file 1.116 + pipeline 20) | grado 0 sobre aristas |
  | UA aislados por tipo | config 1.274/1.408 (90,5%) · document 626/1.434 (43,7%) · file 83/1.116 (7,4%) | idem |
  | UA contaminación | `graphify-out/` 1.228 (10,3%) · `docs/.obsidian/` 24 | prefijo de `filePath` |
  | UA degree top | `file:src/error.rs` 181 · `src/server/handlers.rs` 161 · `vantadb-mcp/tests/mcp_tests.rs` 130 | grado sobre aristas |
  | Graphify nodos/aristas/comunidades | 28.071 / 72.205 / 911 | `graph.json` + `.graphify_analysis.json`; commit `711b759f`, informe 2026-12-20 |
  | Graphify extracción | 93% EXTRACTED · 7% INFERRED (5.256 aristas, confianza media 0,81) | `GRAPH_REPORT.md` |
  | Graphify god nodes | `Embedded` 706 · `StorageEngine` 611 · `UnifiedNode` 331 · `in_memory_engine()` 272 · `handle_tools_call()` 222 | `graphify god-nodes --top 20` |
  | Graphify ciclos | 20 → **18 de longitud 1** (self-loop) + 2 de longitud 2 (`src/backend.rs` ↔ `src/lib.rs`; `src/node/flags.rs` ↔ `src/node/mod.rs`) | `graphify cycles` |
  | Graphify contaminación | `graphify-out/` 0 · `docs/.obsidian/` 0 · `docs/` 0 · `evals/results/` 20 | prefijo de `source_file` |
  | Repo | 3.054 trackeados · 795 `*.rs` · 1.468 `*.md` · `docs/dev/tasks` 756 (475 `complete/` + 164 `closed/` + 117 raíz) | `git ls-files` |
  | Monolitos | **30 de 795 `*.rs` > 2.000 líneas totales** (23 con líneas no vacías): `mcp_tests.rs` 7.633 · `src/sdk/api/memory.rs` 7.285 · `tools.rs` 6.616 · `vantadb-code/src/lib.rs` 6.548 · `src/wal.rs` 4.910 | `(Get-Content <f>).Count` por archivo trackeado. La fila decía `memory.rs` 7.285 y `tools.rs` 6.616: **reproducidas**; `Measure-Object -Line` da 6.873 / 6.305 porque cuenta líneas **no vacías** (412 / 311 en blanco) |

- **Refutadas (fila/task file → medido):**

  | Afirmación | Medido | Por qué |
  |---|---|---|
  | «ambos grafos sobre `1ff9b8ad`» | UA registra `2e510b04`; Graphify `711b759f` | `1ff9b8ad` es ancestro de `2e510b04` pero **no** de `711b759f`: el commit asumido no es el registrado por ninguno |
  | «33 archivos >2.000 líneas» | **30** (líneas totales) / **23** (no vacías) | ningún filtro declarado da 33; un filtro «todo archivo trackeado» da decenas más y cuenta «líneas» de `Cargo.lock` y de un `.gif` (sin sentido) |
  | «1.355 archivos de código» (task file) | **1.360** (manifest) · 1.251 (archivos con nodos) | el corpus se declara por su manifest; 1.406 es el corpus de **docs** que escanea `check-links`, no el del grafo |
  | «1.228 nodos (31%) bajo `graphify-out/`» | UA: 1.228 de 11.865 (**10,3%**); Graphify: **0** | el 1.228 es del grafo **UA**, no de Graphify; el 31% no se reproduce |
  | «`StorageEngine` → 11 nodos en 11 archivos» | **25 nodos**: 10 archivos con path + 15 sin `source_file` (`Embedded`: 32 nodos en 24 archivos + 8 sin `source_file`) | el conteo no se reproduce; el fenómeno (identidad por nombre) sí |
  | «1.983/3.978 (50%)» | 16,7% del total; 49,8% solo con denominador = capa no-símbolo | denominador sin declarar |

- **`.obsidian`: se excluye del grafo, se queda en git.** `docs/.obsidian/` es configuración del vault Obsidian y está trackeado (27 archivos; entró en la historia con 16,5 MB, `.gitignore:305`). Decisión: no se saca del repo (es el workflow de docs), pero **no es corpus de ingeniería** → se activaron los excludes locales en `.understand-anything/.understandignore` (`graphify-out/`, `.obsidian/`; antes `:94` estaba comentado y `graphify-out/` ni figuraba). Ese archivo vive dentro de `.understand-anything/` (gitignored), así que el exclude es **config local**: por eso PG-2 verifica el **grafo** (0 nodos bajo paths excluidos), no el archivo de config. Evidencia de que la contaminación es real y no teórica: UA tiene 1.228 nodos de `graphify-out/` y 24 de `.obsidian/`; Graphify tiene 0 y 0 (0 también en su manifest de 1.360 archivos escaneados).
- **Relación con `FIND-1159`:** `FIND-1159` (Backlog:210, censo de Backlog/task files) declara `Origen: … | FIND-1113` y depende de esta decisión. Lo decidido acá que lo afecta: (a) el historial de tasks se archiva **en FIND-1159**, no acá; (b) todo move de `docs/dev/tasks/*` o de plans debe correr `node scripts/docs/check-links.mjs` en el mismo cambio — hoy hay **5 links rotos** causados por moves previos (2× `MEMG-26.md`, `MGR-01.md`, `MGR-06.md` a `complete/`, y el plan batch-01 a `plans/archive/`), reparados como colateral de este contrato; (c) el task file `FIND-1113.md` sigue **sin `status` en frontmatter** (uno de los 30 que cuenta `FIND-1159`): no se toca para no cambiarle el censo.
- **Los 8 hallazgos del task file — veredicto con la medición de arriba:**

  | # | Hallazgo | Veredicto | Acción aceptada |
  |---|---|---|---|
  | 1 | God nodes | **real (medida) / intencional (diseño)** | `Embedded` es la fachada del builder del SDK y `StorageEngine` el trait de storage con impl por módulo: documentar límites, **no partir** |
  | 2 | Modularidad débil | **artefacto de la métrica (densidad ∝ 1/n)** | la membresía sí resuelve por `node.community` (332 y 249 nodos) y la densidad interna recomputada da exactamente la cohesión reportada (0,01463 / 0,02202) = grado interno medio 4,8 / 5,5: con 332 nodos la cohesión es baja por tamaño, no por mal corte. Informativa, nunca input de decisión |
  | 3 | Mitad aislada | **real (utilidad), con filtro** | configs y docs son hojas legítimas; no inventar aristas; si se necesita, reglas deterministas (hoy 21 `configures`) |
  | 4 | Tests sin vincular | **real (límite de la herramienta)** | 80 `tested_by`: aceptado; el grafo no se usa para elegir tests (eso lo hacen nextest/CodeGraph) |
  | 5 | Documentación desbordada | **real** | dueño: `FIND-1159`; todo move con gate de links |
  | 6 | Monolitos | **real con filtro** | 30 `*.rs` >2.000 líneas totales (23 no vacías); partir es trabajo de código, fuera de este carril |
  | 7 | Corpus contaminado | **real en UA / limpio en Graphify** | excludes locales + regenerar UA; PG-2 |
  | 8 | Identidad ambigua | **real** | convención: toda query cita `path::Symbol`, nunca el label suelto (medido: `StorageEngine` 25 nodos, `Embedded` 32 nodos en 24 archivos + 8 sin `source_file`) |

- **Verificación:** `graphify god-nodes --top 20` (706/611, igual que la fila) · `graphify cycles` (20, igual) · `(Get-Content src/sdk/api/memory.rs).Count` → 7.285 totales / `Measure-Object -Line` → 6.873 no vacías (filtro declarado) · `node scripts/docs/check-links.mjs` 0 roto tras reparar los 5 colaterales · `node scripts/docs/check-docs.mjs` `GATING: all clear` · `node scripts/docs/gen-index.mjs --check` exit 0 · `pwsh dev-tools/verify_changed.ps1` ALL 4 PASS.
- **Commit:** este commit (`docs(FIND-1113)`).
- **Notas:** cifras siempre "grafo @ commit": el informe de Graphify dice `711b759f` y el JSON de UA `2e510b04`, ninguno es HEAD; un número de grafo sin commit es una foto sin fecha.

### FIND-1135: corpus de mecanismos corregido (cross-encoder, `vantadb-litellm`, `Bm25Index`)
- **Fecha:** 2026-12-24
- **Objetivo:** La fila heredada de U-57 listaba ~20 mecanismos "inexistentes". Medido: 15 de esos nombres ya tienen 0 hits en el corpus de producto y viven solo en research/reviews/planes/historial (propuestas ya calificadas o historia fechada); `recorded_at_ms` y `VantaValue` sí existen con esos nombres (`lifecycle.rs:64`, `native/index.d.ts:26`); SPLADE ya estaba declarado no implementado (ADR-0011:97). El defecto real estaba en 3 puntos: cross-encoder y `vantadb-litellm` vendidos como reranking soportado (`04-hybrid-search-basics.md:191`, `migration-from-lancedb.md:354-356`) y `Bm25Index` como tipo real (`ARCHITECTURE.md:315`).
- **Resultado:** ✅ `04-hybrid-search-basics.md`: el rerank no está en el SDK Python; MMR (diversidad) solo en el SDK embedded/Rust (`mmr` de `MemorySearchRequest`, `src/sdk/search/mmr.rs:76`); cross-encoder del lado del cliente. `migration-from-lancedb.md`: FAQ con el mismo estado, sin parámetro `rerank` inventado, y `vantadb-litellm` definido como lo que es (provider de embeddings, `providers/litellm/pyproject.toml`). `ARCHITECTURE.md`: `Bm25Index` → `TextIndexSpec` (`src/text_index.rs:353`) + `BackendPartition::TextIndex` (`src/backend.rs:48`). Sin reescribir ADRs, historial ni extracción.
- **Verificación:** `check-links` 0 roto · `check-docs` GATING all clear · `gen-index --check` 0 · `check-doc-examples` dentro de presupuesto · `validate-docs-coverage` 0 gaps · `rg -n Bm25Index docs/dev/architecture/ARCHITECTURE.md` → 0 · `rg -n 'rerank` parameter' docs/user` → 0. Tabla mecanismo→`rg` en `docs/dev/tasks/FIND-1135.md`.
- **Commit:** este commit (`docs(FIND-1135)`, local).

### GOV-05: split del Manual Estratégico (negocio → `docs/business/`, técnico → Anexo VI)
- **Fecha:** 2026-12-22
- **Objetivo:** El manual de 164 KB mezclaba negocio y estado técnico (Anexo VI), citaba un research inexistente (`docs/dev/research/manual-estrategico-validacion-2026-09-14.md`) y vivía fuera de `docs/business/`. Separar sin reescribir el análisis (recomendación F2, `Backlog.md` ex GOV-TK5).
- **Resultado:** ✅ `docs/business/manual-estrategico.md` (negocio verbatim + banner snapshot) · `docs/dev/strategy/VantaDB_Estado_Tecnico.md` (Anexo VI verbatim) · stub `status: deprecated` en la ruta original (preserva las referencias entrantes) · el árbol histórico `docs/business/` de `167a8d4c3^` NO se restaura (contenido de la era ConnectomeDB, superseded; recuperable por git) · la cita al research inexistente se marca, no se borra.
- **Verificación:** reconstrucción mecánica byte a byte contra el blob de HEAD (153 302 + 7 659 chars) · `check-links` 0 roto · `check-docs` GATING all clear · `gen-index --check` exit 0 · `validate-docs-coverage` 0 gaps.
- **Commit:** este commit (`docs(GOV-05)`, local).

### FIND-1149: `check-structure` budget 0 y falsos positivos de headings
- **Fecha:** 2026-12-25
- **Objetivo:** alcanzar `--budget=0` sin relajar `MALFORMED_HEADING` (`#Fjall`), filtrando falsos positivos `#<digits>`/hashtags y reparando los defectos reales.
- **Resultado:** ✅ 38 archivos dañados / 39 defectos → **0/0** (`files scanned: 1451`, exit 0); `--budget=0` cableado en `.github/workflows/docs-gates.yml:531` y `docs/dev/workflow/docs-gates.md:32`; P2-01 `APPROVE`.
- **Commit:** d0df857ae (local, sin push)

### FIND-1157: doc drift de contratos core y gate `check-storage-versions.mjs`
- **Fecha:** 2026-12-26
- **Objetivo:** corregir los 11 sub-hallazgos de drift en `docs/api/` y `docs/user/` (versiones WAL/VantaFile, AAD, `rate_limit_rpm`, `VantaConfig`, `COMPATIBILITY.md`, bloque OpenCode `mcp`, `UPGRADE.md`, claims no certificados) y crear el gate doc↔constantes.
- **Resultado:** ✅ `STORAGE_FORMATS.md` actualizado a WAL v5 / VantaFile v4 + orden AAD, `CONFIGURATION.md:83,267` (`WAL v5`/`VantaFile v4`, `rate_limit_rpm: 600`), 4 hits activos de `VantaConfig` limpiados, `COMPATIBILITY.md:29-33`, bloque OpenCode `mcp`, `UPGRADE.md:96` (`ADR-0046:105,114`), claims `5x`/`~50x`/`4x` retirados, nuevo `scripts/docs/check-storage-versions.mjs` (`--self-test` **10/10**, 8 constantes OK). `check-links` 0, `gen-index --check` 0, `check-packaging-versions` OK. Handoff wiring `docs-gates.yml` para `FIND-1169`. Review P2-01 adversarial R2 (waiver A1): **`APPROVE`**.
- **Commit:** `9c9a597ee` (local, sin push)

### FIND-1158: rutas documentales stale corregidas en 7 docs vigentes
- **Fecha:** 2026-12-26
- **Objetivo:** corregir `docs/CHANGELOG.md` (`PUBLISH.md:463`), `src/node.rs` y rutas stale en docs vigentes sin reescribir historia (`ADR-0011` superseded) ni mezclar `.opencode/` en el repo principal.
- **Resultado:** ✅ 7 docs vigentes corregidos (`PUBLISH.md:463`, `FASE-A.md:80`, `ARCHITECTURE.md:317,318,362,413`, `FEATURES.md:36`, `STORAGE_VERSIONING.md:279`, `PQ_FEASIBILITY.md:101`, `PERFORMANCE_TUNING.md:170,291`), `Test-Path` **8/8 `True`** y **5/5** stale `False`; `check-links` 0, `check-docs` `GATING: all clear`, `gen-index --check` 0. `ADR-0011` y árboles históricos intactos; deudas `.opencode/skills/progreso/SKILL.md` y `.opencode/rules/release-ci.md` documentadas en `FIND-1158.md`. Review P2-01 (`fresh`): **`APPROVE`**.
- **Commit:** `77bec09fb` (local, sin push)

### FIND-1159: reconciliación de vocabulario `status:` en schema, normalización de `docs/dev/tasks/**` y censo de `Backlog.md`
- **Fecha:** 2026-12-26
- **Objetivo:** reconciliar `docs/_schema/frontmatter.schema.json` con `kind: task` (`in-progress`, `completed`), normalizar `docs/dev/tasks/**` sin romper `FIND-274` ni `check-links.mjs` y recalcular el censo en `docs/dev/Backlog.md:18`.
- **Resultado:** ✅ `in-progress` y `completed` añadidos a `docs/_schema/frontmatter.schema.json` (`scripts/docs/lib.mjs` intacto); warnings de `status` en `check-docs.mjs` **`665 → 11` (`-98.3%`)** y `unknownKeys` **`1045 → 391`**; `0` doble frontmatter, `0` `in_progress`, `0` sin `status:`, `0` `in-progress` en `complete/`/`closed/`; `FIND-513`, `FIND-753-760` y `FIND-812` movidos a `complete/` (`FIND-830`, `WIRE-19`, `WIRE-20`, `WIRE-21` preservados por links entrantes); 11 task files en raíz normalizados con `**Estado:** ✅ COMPLETED` (hook `H-04`, `status: active` preservado); censo de `Backlog.md:18` actualizado a `44` filas tras retirar `FIND-1159`. Excluidas anomalías heredadas `FASE-A` (`H-08`) y `FIND-1123.md` (`FIND-274`). Review P2-01 (`fresh`): **`APPROVE`**.
- **Commit:** `883b6f38e` (local, sin push)

### FIND-1173: harness reproducible — 17 checks, mapa de gates, doble repo y monolitos
- **Fecha:** 2026-12-26
- **Objetivo:** consolidar en `.opencode/commands/harness.md` el conteo real de 17 checks, el mapa único de gates, la nota de repositorio git separado `.opencode/`, el mapa `vanta-*` vs `vantadb-*` sin renombres breaking y las líneas totales reales de monolitos.
- **Resultado:** ✅ `harness.md` actualizado (`13 → 17 checks`, `dev-tools/` `41` raíz / `59` recursivos, `scripts/docs/` `27`, `vantadb-code/src/lib.rs` `6548`/`6067` L, `tools.rs` `6882`/`6555` L, `HEAD` `c8d9c34e4`), `check-harness-contract.mjs` `16/17 ok` (solo `FASE-A` H-08 histórico dispensado). Review P2-01 Fast R2: **`APPROVE`**.
- **Commit:** `395c2e751` (repo padre) · `e33d388` (repo `.opencode`, sin push)

### FIND-1172: limpieza de repo y docs (`docs/.obsidian/`, `.gitignore`, tracked-ignored)
- **Fecha:** 2026-12-26
- **Objetivo:** sacar `docs/.obsidian/` (27 archivos) y 2 `*.budget.json` del índice git conservándolos en disco (`B6-A2`), corregir reglas accidentales `*db/` y `/todo.md` en `.gitignore` y preservar la junction `.agents/skills`.
- **Resultado:** ✅ añadido `docs/.obsidian/` + negaciones `!docs/dev/extraccion/{lancedb,surrealdb,tidb}/` y ancla `/todo.md` en `.gitignore` (evita romper links en clones limpios y `DISC-01`), `git rm --cached` en 29 paths vía índice privado: `OBSIDIAN_TRACKED=0`, `TRACKED_IGNORED=0`, `OBSIDIAN_ON_DISK=True`, `.agents/skills` junction intacta. `check-structure`, `check-links`, `check-docs` exit `0`. Review P2-01 Fast: **`APPROVE`**.
- **Commit:** `bef5d1002` (local, sin push)

### H3-04: limpieza de drift en `.opencode/rules/` e índice sincronizado
- **Fecha:** 2026-12-26
- **Objetivo:** eliminar citas stale (`0.7.0`, `1.94.1`, `0.1.5`, `0.4.0`, `query_lisp`, `metadata.rs`, `vantadb-wasm/`) en `.opencode/rules/`, resolver solapamiento `mcp-integration.md` vs `server-mcp.md` y sincronizar índice de `README.md` a 14 reglas.
- **Resultado:** ✅ `rg` contractual → `0` hits (`exit 1`), índice `13 → 14` filas, `R-MCP-3` duplicada retirada en R2, `Scope` alineado a `stdio/SSE`, marcas `<!-- Changed 2026-12-26 (H3-04): ... -->` aplicadas. `check-harness-contract.mjs` `16/17 ok` (solo `FASE-A` H-08 histórico). Review P2-01 Fast R2: **`APPROVE`**.
- **Commit:** `d3d3e259e` (repo padre) · `c8f439b` (repo `.opencode`, sin push)

### H3-03: rotación de memoria del harness y fixes en `rotate-memory.ps1`
- **Fecha:** 2026-12-26
- **Objetivo:** corregir reporte falso de `-WhatIf`, precedencia `-join`, corte seguro en `## ` y UTF-8 sin BOM en `rotate-memory.ps1`, ejecutar rotación y actualizar `ROTATION.md`.
- **Resultado:** ✅ `decisions.md` (`402L/77.7 KB → 200L/36.7 KB`), `lessons.md` (`639L/136.5 KB → 200L/44.6 KB`), creados `archive/*-archive-2026-12-26.md` sin duplicados, `B6-A1..A4` / `A1–A4` / `Batch 5` preservados, `enforcement/sessions` `6 → 5`, `verify-log.jsonl` `599L → 200L`. Review P2-01 Fast: **`APPROVE`**.
- **Commit:** `f33d60e51` (repo padre) · `7f72da7` (repo `.opencode`, sin push)

### H3-06: residuales del harness (doble `/pipeline task` y `verify-log.jsonl` untracked)
- **Fecha:** 2026-12-26
- **Objetivo:** consolidar las líneas duplicadas `- /pipeline task` en `vanta-arch.md`, `vanta-engine.md` y `vanta-worker.md`, verificar `verify-log.jsonl` sin trackear en ambos repos y respetar `~/.agents/skills/` global.
- **Resultado:** ✅ `1` entrada `- /pipeline task` por agente sin pérdida semántica, `verify-log.jsonl` untracked en `VantaDB` y `.opencode/`, `PLAN-ACCION-UNIFICADO.md` confirmado borrado en `a92ff22f1`, `check-harness-contract.mjs` `16/17 ok` (solo `FASE-A` H-08 histórico). Review P2-01 Fast: **`APPROVE`**.
- **Commit:** `ebcf068c8` (repo padre) · `7f098ef` (repo `.opencode`, sin push)

### H3-07: migración nativa de config V2 (`permissions:` Ruleset en 11 agentes + checker)
- **Fecha:** 2026-12-26
- **Objetivo:** migrar los 11 `.opencode/agents/vanta-*.md` de `permission:` V1 a `permissions:` V2 Ruleset (`B6-A3`) preservando comentarios `# TSYS11:` y actualizar `dev-tools/check-harness-contract.mjs` en el mismo cambio.
- **Resultado:** ✅ `11/11` agentes migrados (`0` V1 restantes), paridad `11/11` exacta en `opencode debug agents` (`MISMATCH_COUNT=0`), `frontmatterOf`/`v2PermissionRules` + *last-rule-wins* en `subagentOf` sin fallback V1 en archivos V2 + fixture V2 (`141/141 self-test fixtures passed`, `--root .` `16/17 ok`). Review P2-01 Fast R2: **`APPROVE`**.
- **Commit:** `0bae36026` (repo padre) · `f849de5` (repo `.opencode`, sin push)

### FIND-1183: docs `MEMG-22` en `EMBEDDED_SDK.md` + sincronización espejo `skills/vantadb-mcp`
- **Fecha:** 2026-12-27
- **Task file:** [FIND-1183](../../tasks/complete/FIND-1183.md)
- **Objetivo:** dejar `validate-docs-coverage.ps1` en `0 gaps` documentando `property_sources`, `track_property_source`, `with_property_source`, `property_source` (y límites exactos de `validate_property_sources`) en `docs/api/EMBEDDED_SDK.md` y sincronizando los 3 archivos con drift (`SKILL.md`, `references/configuration.md`, `references/mcp-protocol.md`) en `.opencode/skills/vantadb-mcp/`.
- **Resultado:** ✅ `validate-docs-coverage.ps1` exit `0` (`160` items SDK ok, `10/10` pares hash-SAME), `check-links` `0` broken markdown, `check-docs` `GATING: all clear`. Review P2-01 Adversarial R2: **`APPROVE`** (tras corregir referencia de límites de validación en R1).
- **Commit:** repo `.opencode`: `d98789a` (local, sin push) · repo padre: `e71047d81`

### FIND-1119: higiene de cierre (`FIND-1119`, `CORE-03`, `FIND-1126`, `MGR-07`, `FIND-120`, `FASE-A`) y default `--max-missing=0`
- **Fecha:** 2026-12-27
- **Task file:** [FIND-1119](../../tasks/complete/FIND-1119.md)
- **Objetivo:** cerrar el desfase residual tras `bf03310d9`, mover los 4 task files cerrados en raíz (`FIND-1119`, `CORE-03`, `FIND-1126`, `MGR-07`) a `complete/`, cerrar `FIND-120` en `closed/`, crear registro retroactivo `docs/dev/tasks/closed/FASE-A.md` (`H-08`), reparar enlaces vivos y bajar default de `scripts/docs/check-doc-examples.mjs:90` a `0`.
- **Resultado:** ✅ `check-doc-examples.mjs` OK (default `0`), `check-links` `0` broken markdown, `check-docs` `GATING: all clear` (`orphans=0/1360`), `check-harness-contract.mjs` **`17/17 OK`**, `check-closure.ps1 -All` **`CLOSURE OK (whole tree)`**.
- **Commit:** `ea4d3a86a` (local, sin push)

### MKT-19: creada lista curada `docs/user/AWESOME.md` (`awesome-vantadb`)
- **Fecha:** 2026-12-27
- **Task file:** [MKT-19](../../tasks/complete/MKT-19.md)
- **Objetivo:** crear un índice curado de artefactos verificados (SDKs, runtimes, 7 adapters PyPI, 3 providers Rust, 2 skills, demos, benchmarks y guías), omitiendo twins retirados y reflejando `vanta-proxy` como activo para `v0.10.0` (decisión A4).
- **Resultado:** ✅ `docs/user/AWESOME.md` (`kind: howto`, 33 enlaces internos verificados), `check-docs` `GATING: all clear` (`orphans=0/1365`), `check-links` `0` broken markdown, `gen-index --check` exit 0. Review P2-01 Fast: **`APPROVE`**.
