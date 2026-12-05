---
title: "FIND-210 - OriginCollisionTracker sin callers: deprecación con ventana y gate de superficie"
kind: task
status: completed
description: "`OriginCollisionTracker` tiene cero consumidores in-tree pero es API pública production-ready en el golden, así que borrarlo viola la ventana de 1 MINOR: se deprecia con fecha, se corrigen las tres docs que le atribuían consumidores y se añade un test-gate de superficie al módulo."
---

# FIND-210 — el símbolo muerto que no se puede borrar todavía

> **Plan:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (§ wave 1 — core (`src/`))
> **Ruta:** `vanta-worker` · **Appetite:** 1d · **Dependencias:** ninguna
> **Origen:** auditoría OLD 2026-09-30 (`docs/dev/Backlog.md:272`)

## Metadata

- **Estado:** ✅ COMPLETED — deprecado con ventana (v0.10.0 → v0.11.0) + gate de superficie; 3 rondas de review (changes-required → approve → approve)
- **Medición:** `rg -n 'OriginCollisionTracker' --glob '*.rs' .` → 1 fichero (el que lo define) antes y después; `git diff --stat -- tests/api/` → vacío (deprecar no mueve el golden)

## Contexto

`OriginCollisionTracker` se escribió como utilidad del framework de governance
archivado en 2024-06 y nunca se cableó a nada. Hoy:

- **0 callers** en todo el workspace (`src/`, `vanta-memory/`, `vantadb-python/`,
  `vantadb-ts/`, `vantadb-node/`, `vantadb-wasm/`, `vantadb-server/`,
  `vanta-proxy/`, `tests/`, `benches/`): el único fichero que la nombra es el
  que la define.
- **Es API pública**: `pub mod utils` (`src/lib.rs:168`) → `pub mod
  confidence_metrics` (`src/utils/mod.rs:6`) → `pub struct` (`:25`), y las 23
  líneas de su superficie (struct + 8 métodos + impls derivadas) están en el
  golden `tests/api/public-api.txt:8261-8283`.
- **No está re-exportada shallow**: `src/utils/mod.rs:10` re-exporta solo
  `compute_confidence_friction`. Es alcanzable únicamente por el camino
  profundo — precisamente el smell que la fila reportaba.
- `docs/user/operations/EXPERIMENTAL_FEATURES.md:146-156` la clasifica en
  **«Extracted Utilities (Production-Ready)»**, no en «Experimental or Not MVP»
  (`:137`) → `docs/api/VERSIONING.md:87-95` **no** la exime: la política de
  deprecación (`VERSIONING.md:97-104` + `DEPRECATIONS.md:86-95`) exige que el
  item siga funcional **≥1 MINOR** antes de removerse.

Borrar ahora es breaking **y** viola esa política escrita. La opción de menor
superficie que la respeta es deprecar con ventana + dejar de mentir en las dos
docs que le atribuyen consumidores.

## Impacto mapeado (Regla 0)

**Leídos completos antes de editar**

| Archivo | Qué se leyó | Por qué |
|---|---|---|
| `src/utils/confidence_metrics.rs:1-208` | módulo entero: struct, 8 métodos, `compute_confidence_friction`, 5 tests | es la zona exclusiva de esta tarea |
| `src/utils/mod.rs:1-78` | `pub mod` / `pub use` y los helpers `env_*` de `FIND-738` | decidir si el borrado exigía tocar el re-export (no: solo re-exporta la función) |
| `src/lib.rs:168` | `pub mod utils;` | confirma que el camino profundo es alcanzable desde fuera del crate |
| `tests/api/public_api.rs:1-90` | cómo se genera/compara el golden (nightly + `VANTADB_PUBLIC_API_UPDATE`) | verificar si `#[deprecated]` altera el golden |
| `tests/api/public-api.txt` (golden) | `:8260-8284` y `:8339`, `:11200`; `rg 'deprecated'` → **0 hits** | el golden no marca deprecaciones ⇒ deprecar no lo mueve; y solo la *función* está re-exportada |
| `docs/api/VERSIONING.md:70-116` | «What is NOT covered» + «Deprecation policy» | ¿está exento por experimental? **No** |
| `docs/api/COMPATIBILITY.md` | rails de semver-checks / golden | el registry no puede podrirse en silencio |
| `docs/api/DEPRECATIONS.md:1-95` | entry shape + process (deprecar→registrar→remover ≥1 MINOR después) | formato exacto de la fila nueva |
| `docs/user/operations/EXPERIMENTAL_FEATURES.md:137-165` | sección «Extracted Utilities (Production-Ready)» | la fila 153 cita una ruta que **no existe** y la 154 apunta `:106` cuando la función vive en `:138` |
| `docs/dev/graphrag/README.md:177-195` | §Multi-Agent GraphRAG | sketch stale (falta `slashed`) + 3 capacidades que no existen |
| `docs/dev/tasks/FIND-738.md` | formato canónico del task file | plantilla |

**Referencias hacia dentro (quién consume el símbolo)**

- Ninguno. `rg -n 'OriginCollisionTracker' src/ vanta-memory/ vantadb-python/
  vantadb-ts/ vantadb-node/ vantadb-wasm/ vantadb-server/ vanta-proxy/ tests/
  benches/` → **1 fichero** (el que lo define). Los 5 tests del módulo lo
  instancian: **es código testeado sin consumidor**, no código muerto sin
  ejercitar.
- Menciones en prosa (no código): `docs/dev/graphrag/README.md:181,184`,
  `docs/user/operations/EXPERIMENTAL_FEATURES.md:153`, y snapshots históricos de
  `docs/dev/avance/historial/**` (congelados, no se tocan).

**Referencias hacia afuera**

- Ninguna: el struct no llama a nada del crate; solo `std::collections`
  (`HashMap`, `HashSet`) y, vía `compute_friction`, a
  `compute_confidence_friction` (mismo fichero).
- `compute_confidence_friction` sí está re-exportada en `src/utils/mod.rs:10` y
  `src/lib.rs` (golden `:8339` y `:11200`) y **tampoco** tiene callers de
  producción: solo los 2 tests del módulo. Queda fuera del borrado (es la parte
  re-exportada y el reemplazo que la deprecación recomienda), pero se documenta.

**Veredicto:** 1 fichero de `src/` + 3 ficheros de `docs/`. Nada en paths
prohibidos de la wave (`src/llm.rs`, `src/embedding_health.rs`,
`docs/dev/Backlog.md`, `docs/dev/plans/**`). El golden **no** se toca.

## Spec — decisiones

| # | Decisión | Alternativas y por qué se descartan |
|---|---|---|
| 1 | **Deprecar, no borrar** (`#[deprecated(since = "0.10.0")]`, removal target v0.11.0) | **(a) Borrar ahora**: breaking + viola `VERSIONING.md:97-104` (el item no es experimental; está en la sección «Production-Ready»). Exigiría regenerar el golden de 832 KB con nightly rustdoc y saltarse la ventana de 1 MINOR — decisión de owner, no de una tarea. Fue Gate D, opción C; el owner eligió A. **(b) Dejarlo como está**: no resuelve la fila. **(c) `pub(crate)`**: también cambia la superficie pública (mismo coste que borrar, sin ganancia). |
| 2 | La razón de la deprecación es **de consumo, no de calidad**: no hay consumidor in-tree y las tres supuestas capacidades (weighting por agente, retrieval source-aware, session tracking) no existen | El `note` del atributo debe poder leerse sin el ticket; nombrar el reemplazo real (`compute_confidence_friction`) evita que alguien lo cablee "porque existe". |
| 3 | **Gate = test nextest** en el propio módulo: todo `pub` de primer nivel de `confidence_metrics.rs` debe estar mencionado (palabra completa) fuera del fichero, o en la allowlist con razón | **(a) `dead_code`**: estructuralmente mudo sobre items `pub` de un `pub mod` — es exactamente por qué este símbolo vivió 18 meses. **(b) `cargo +nightly udeps`**: también cuenta los `pub` como usados, y mete toolchain nightly al Fast Gate. **(c) Script en `dev-tools/` + job CI**: nueva maquinaria + toca CI (dominio de `vanta-lead`). **(d) Solo confiar en el golden**: el golden detecta *cambios* de superficie, no la ausencia de callers — un autor lo regenera y sigue. Un test de 30 líneas sin dependencias corre en el Fast Gate y es el único de los cuatro que responde la pregunta. |
| 4 | La allowlist cuenta **re-export como referencia** | Un re-export es una decisión deliberada de superficie (y el golden lo registra); el smell que este ticket persigue es justamente lo que *no* está re-exportado y no se llama. Es lo que separa `compute_confidence_friction` (re-exportada → pasa) de `OriginCollisionTracker` (solo alcanzable por camino profundo → necesita razón escrita). |
| 5 | El gate **lee fuente, no AST**: parser de declaraciones (`pub` + modificadores `async`/`unsafe`/`const`/`extern`/`default`, nombre tras la **última** palabra clave de declaración — `const` es ambiguo entre modificador y declaración) + `mentions` con límites de identificador sobre 11 raíces de crate (`src`, `tests`, `benches`, `examples` y los consumidores del workspace) | Sin `regex` nuevo (no es dev-dependency) y sin `syn`. Un comentario que nombre el símbolo satisface el gate: **techo declarado** (§Techo), aceptable porque también es una decisión humana explícita. El golden (`.txt`) queda fuera a propósito: si contara, todo item público se auto-satisfaría y el gate sería decorativo. |
| 6 | Las dos docs se **corrigen**, no se borran | `docs/dev/graphrag/README.md` describe una capacidad futura que el código no tiene y `EXPERIMENTAL_FEATURES.md` cita una ruta inexistente (`vantadb::utils::OriginCollisionTracker`). Mantener la mención con el estado real (deprecado, sin consumidor) es más útil que el silencio: quien la busque en el golden la encuentra. |

## Invariantes

- **Superficie pública intacta**: `git diff --stat -- tests/api/` debe quedar
  vacío. Deprecar no añade ni quita items del golden (verificado: `rg
  'deprecated' tests/api/public-api.txt` → 0, y los items ya deprecados
  —`VantaHeader`, `EncryptionStream`— aparecen sin marca).
- **`OriginCollisionTracker` sigue funcionando** hasta v0.11.0: mismos métodos,
  misma semántica UT-01 (un agente slasheado no recupera confianza al colisionar
  y solo `rehabilitate_origin` lo levanta) — los 5 tests existentes son el pin.
- `src/utils/mod.rs` **no se toca** (no hace falta: el struct no está
  re-exportado allí).
- Prohibido tocar `src/llm.rs`, `src/embedding_health.rs`,
  `docs/dev/Backlog.md`, `docs/dev/plans/**` (otros carriles / paths cerrados).

## Steps

| # | Step | Estado |
|---|---|---|
| 1 | RED: gate test en el módulo → falla nombrando `OriginCollisionTracker` | ✅ |
| 2 | GREEN: `#[deprecated]` + entrada en allowlist + `#![allow(deprecated)]` de módulo | ✅ |
| 3 | Doc del item: ejemplo con `# #![allow(deprecated)]` + nota de remoción | ✅ |
| 4 | `docs/api/DEPRECATIONS.md`: entrada activa (ventana v0.10.0 → v0.11.0) | ✅ |
| 5 | `EXPERIMENTAL_FEATURES.md` + `graphrag/README.md`: corregir ruta, shape y capacidades | ✅ |
| 6 | Verify: fmt (fichero) + clippy `-D warnings` + nextest scoped + golden intacto | ✅ |
| 7 | Review P2-01 (`vanta-review`, agente distinto) → **changes-required** con 3 hallazgos | ✅ |
| 8 | Fixes del review: R1 (líneas de `Source` en `EXPERIMENTAL_FEATURES.md`, que el propio cambio desplazó), R2 (el parser del gate se colgaba con `pub async fn`/`pub static`/`pub const fn`), R3 (la medición registrada no se reproducía: el glob faltaba) + O1/O2/O3 y nits | ✅ |

## Deuda (Regla 6)

Saldo **negativo** (se paga deuda, no se crea):

- Se paga: la fila `FIND-210` deja de ser deuda abierta (deprecación con fecha)
  y las dos docs que afirmaban consumidores inexistentes pasan a decir la verdad.
- Se paga: nuevo gate que impide repetir la clase en este módulo.
- Se **difiere** (con fecha, no "algún día"): el borrado físico de
  `OriginCollisionTracker` + sus 5 tests + su entrada de allowlist, en v0.11.0 —
  registrado en `docs/api/DEPRECATIONS.md` (el rail mecánico lo recuerda:
  `DEPRECATIONS.md` § Process, paso 3).
- **Residual de la misma clase, NO tocado** (`NOTICED BUT NOT TOUCHING`):
  `compute_confidence_friction` tampoco tiene caller de producción (solo tests y
  los dos re-exports). No es un símbolo "sin callers" en el sentido del gate
  (está re-exportado) pero sí un helper que nadie cablea: si el owner decide
  retirarlo, es una fila propia y el mismo procedimiento de deprecación.
  `DuplicatePreventionFilter` (`src/utils/duplicate_prevention.rs:30`) tiene el
  mismo estado y ya lleva su nota de wiring pendiente en
  `EXPERIMENTAL_FEATURES.md:152`. **Además, su `Source` de esa tabla
  (`duplicate_prevention.rs:30`) apunta a una fila de doc-comment: el struct está
  en `:63`** (lo detectó el review de esta tarea). No se toca acá para no mezclar
  carriles; la fila queda anotada ya sin número de línea en las otras dos, así
  que el siguiente que toque la tabla debe borrar ese número también.

## DoD (3 niveles)

1. **Mecánico** — `cargo fmt --check` ✅ · `cargo clippy -p vantadb
   --all-targets -- -D warnings` ✅ · gate test + 5 tests del módulo verdes ·
   `git diff --stat -- tests/api/` vacío.
2. **Contrato** — `rg -n 'OriginCollisionTracker' src/ tests/ vanta-memory/`
   devuelve el fichero que lo define (+ tests) y la allowlist; en ningún caso un
   caller de producción. Deprecación visible con `cargo doc` (atributo) y
   registro en `DEPRECATIONS.md` con ventana explícita.
3. **Semántico** — la fila queda resuelta con el procedimiento que la política
   escrita exige, sin saltarse la ventana, y un `pub` nuevo en el módulo ya no
   puede colarse sin decisión explícita (gate verde ⇒ solo por allowlist).

## SECURITY / PERFORMANCE

- **Security:** N/A — sin input externo, sin FFI, sin red, sin storage. El
  cambio de código es un atributo + un test que lee fuentes del propio repo.
- **Performance:** no-aplica (sin hot path). El único coste es el gate: lee
  ~el árbol `src/` una vez por corrida de tests (milisegundos), sin dependencias
  nuevas.

## Medición

```
rg -n 'OriginCollisionTracker' --glob '*.rs' .     # .rs: el golden no cuenta como caller
  → antes:   1 fichero (src/utils/confidence_metrics.rs)
  → después: 1 fichero (el mismo; el gate lo nombra solo como entrada de allowlist)
```

Sin `--glob '*.rs'` el comando devuelve 2 ficheros **sobre las raíces de código**
(el segundo es `tests/api/public-api.txt:8261-8283`, un snapshot de superficie,
no un consumidor; sobre `.` entero aparecen además los docs que la nombran). La
premisa es "0 callers de producción" y se mide con el glob.

No hay claim numérico de performance ni cobertura: la métrica de la fila es
binaria (0 callers) y **no cambia** con esta resolución — el símbolo sigue sin
consumidor; lo que cambia es que ahora tiene fecha de muerte y no puede
repetirse el patrón.

**Re-medición al cerrar (H-02):** mismo comando (`--glob '*.rs'`) sobre el árbol
final → **1 fichero**, el mismo ⇒ `MEDICION: sin-cambio`. La premisa
(`0 callers`) se sostiene; lo que se resolvió es el procedimiento, no el consumo.

## Verify

| Check | Resultado |
|---|---|
| `cargo nextest run --profile audit -p vantadb -E 'test(confidence)' --build-jobs 2` (**antes**) | ✅ 25 tests run: 25 passed (0 gate) |
| 🔴 RED del gate (misma corrida, solo el test nuevo) | ✅ 26 run: **25 passed, 1 failed** — `every_top_level_pub_item_is_referenced_or_allowlisted` panicked en `src/utils/confidence_metrics.rs:242`: ```OriginCollisionTracker` is a top-level `pub` item of `utils::confidence_metrics` that nothing outside this file mentions``` |
| 🟢 GREEN del gate (misma corrida) | ✅ **26 tests run: 26 passed**, 3086 skipped |
| 🔴→🟢 RED del parser del gate (fix R2 del review) | ✅ el fixture de modificadores falló **contra el gate real** (`dead_async` acusado = el fixture se escaneaba a sí mismo) y contra el parser viejo (`pub const fn …` devolvía `fn`); corregido (fixture construido en runtime + parser que salta modificadores). **27 tests run: 27 passed** |
| `cargo clippy -p vantadb --all-targets -- -D warnings` | ✅ exit 0 (1ª pasada: 16 errores de deprecación sobre `self.origins`/`self.slashed` → `#![allow(deprecated)]` de módulo; 2ª y 3ª: 0) |
| `rustfmt --check --edition 2021 src/utils/confidence_metrics.rs` | ✅ exit 0 |
| `cargo fmt --check` (repo) | ✅ exit 0 (estaba rojo por `src/embedding_health.rs` y `src/llm.rs`, del otro carril; ese carril lo normalizó y ya no lo está) |
| `git diff --stat -- tests/api/` | ✅ **vacío** — superficie pública intacta; `#[deprecated]` no aparece en el golden (`rg 'deprecated' tests/api/public-api.txt` → 0) |
| `rg -n 'OriginCollisionTracker' --glob '*.rs' .` | ✅ 1 fichero: `src/utils/confidence_metrics.rs` (definición, doc, allowlist, tests). El golden queda fuera por el glob — es snapshot de superficie, no caller |
| `cargo test --doc -p vantadb confidence_metrics` (revisor) | ✅ 1 passed — el ejemplo del doc-comment compila con `# #![allow(deprecated)]` |
| `node scripts/docs/check-links.mjs` | ✅ 0 broken markdown links (1 wikilink preexistente en un snapshot histórico, presupuestado) |
| `node scripts/docs/check-docs.mjs` | ✅ schema OK para los 4 ficheros tocados — el único gate rojo es `docs/dev/tasks/FIND-179.md` sin frontmatter, **preexistente** y de otro carril |

## Review (GATE P2-01 — agente distinto)

**Revisor:** `vanta-review`, sesión independiente `ses_dbc916da3ffejAAZo7BYsr0RLv`, sin participación en la implementación y sin editar ningún fichero. Revisado sobre `develop @ f4c6640e8` + working tree.

| Ronda | Veredicto | Qué encontró |
|---|---|---|
| 1 | 🔴 **changes-required** (approach aprobado) | **R1** `EXPERIMENTAL_FEATURES.md` citaba líneas que el propio cambio había desplazado (`:25`/`:138` → 47/160) · **R2** el parser del gate no cubría `pub async fn` / `pub static` / `pub unsafe fn` y con `pub const fn` devolvía `fn` (verde vacuo) · **R3** la medición registrada no se reproducía: sin `--glob '*.rs'` el comando lista también el golden |
| 2 | ✅ **approve** | R1/R2/R3 cerrados con evidencia re-ejecutada por el revisor (27/27, clippy 0, golden vacío). **O-A** (no bloqueante): el `rposition` devolvía `u8`/`N`/`h` si el tipo o los genéricos llevaban un keyword |
| 3 | ✅ **approve** (delta post-approve) | O-A aplicado con el fix exacto prescrito (`position` + saltar keywords/`mut`): `pub type Cb = fn(u8)`→`Cb`, `pub struct Buf<const N: usize>`→`Buf`, `pub const CALLBACK: fn(u8) = handler`→`CALLBACK`, `pub static HANDLER: fn() = handler`→`HANDLER` |

**Hallazgos y disposición**

| # | Sev. | Hallazgo | Disposición |
|---|---|---|---|
| 1 | media | **R2** — el parser se colgaba con `pub async fn`/`pub static`/`pub unsafe fn` y `pub const fn` producía el nombre `fn`, que aparece en todo fichero ⇒ verde vacuo | ✅ aplicado: parser por tokens (nombre tras la **última** keyword de declaración, y luego `position`+salto tras O-A) + `assert!(!DECL_KEYWORDS.contains(name))` + test `gate_parser_skips_modifiers_and_never_returns_a_keyword` (16 formas) |
| 2 | media | **R1** — `Source` con líneas inválidas en la tabla de `EXPERIMENTAL_FEATURES.md` (el propio cambio movió los items) | ✅ aplicado: se quitaron los números, queda el path; la fila hermana con número erróneo queda anotada en §Deuda |
| 3 | media | **R3** — cifra de la medición no reproducible ("1 fichero" incluye el golden sin glob) | ✅ aplicado: `--glob '*.rs'` en el task file y en `DEPRECATIONS.md`, con la explicación de por qué el golden no cuenta |
| 4 | **alta, auto-detectada** | El fixture del test del parser, escrito como literal, ponía `pub …` a columna 0 **del propio fichero** y el gate acusaba a su propio fixture (`dead_async`) | ✅ detectado por el RED y corregido: fixture construido en runtime (`[…].join("\n")`) |
| 5 | baja | O1 la allowlist no exigía razón/fecha mecánicamente | ✅ aplicado: cada entrada debe aparecer en `docs/api/DEPRECATIONS.md` (`assert!`), y la comprobación se salta si el registry no existe (árbol empaquetado) sin abrir bypass |
| 6 | baja | O2/O3: el doc-comment no declaraba qué cuenta como referencia; el corpus omitía `benches`/`examples`/consumidores del workspace | ✅ aplicado: semántica escrita (caller / `pub use` / test cuentan, golden excluido a propósito) y 11 raíces de corpus |
| 7 | nit | "pinned by the gate test" en `DEPRECATIONS.md` (el gate no pina superficie: eso es el golden); `public-api.rs` vs `public_api.rs`; cita `COMPATIBILITY.md:93-95` floja | ✅ aplicado: "checked by", filename corregido, cita → `DEPRECATIONS.md` § Process paso 3 |

**Techo declarado por el revisor:** `pub fn r#async` (raw identifier) devuelve `r` — `#` parte el token. Declarado en el doc-comment del gate; no bloquea y está dentro del techo "escaneo de fuente, no AST".

**Independencia:** `reviewer_context = ses_dbc916da3ffejAAZo7BYsr0RLv` ≠ `author_context` (sesión de esta tarea). Ningún fichero fue escrito por el revisor.

## Techo declarado

- El gate es un **escaneo de fuente**, no un análisis semántico: una mención en
  un comentario del árbol satisface la regla. Es el tradeoff elegido para no
  meter `syn`/`regex` ni un job de CI nuevo; el golden sigue siendo el rail que
  detecta cambios reales de superficie. Upgrade path: leer `rustdoc JSON`
  (mismo nightly que `public_api.rs`) y contar usos reales — caro, solo si la
  clase reaparece.
- El gate cubre **un módulo**. Generalizarlo a todo `src/utils/` (o a todo el
  crate) es el alcance de `DEAD-01` (barrido repo-wide, al cierre de la wave).

## SDP

`SDP: campaign-executor, progreso, documentation-and-adrs (pinned), api-and-interface-design (pinned), writing-guidelines, writing-plans, incremental-implementation, test-driven-development`
