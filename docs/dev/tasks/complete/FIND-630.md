---
title: "FIND-630 - `vanta-cli support-bundle`: diagnostico sin telemetria y sin datos del usuario"
kind: task
status: completed
description: "Se anade `vanta-cli support-bundle`: un JSON con build, features, plataforma, conteos, huella en disco y un bucket por namespace con prefijo SHA-256. Lista blanca: nunca payloads, vectores, nombres de namespace/clave, rutas absolutas ni ficheros de la base. Funciona con la base rota (`opened:false`)."
tags: [vantadb, cli, diagnostics, privacy]
---

# FIND-630 - no existe `vanta-cli support-bundle`

## Metadata

- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (§ core)
- **Fuente:** `docs/dev/Backlog.md:586` (fila `FIND-630`)
- **Esfuerzo declarado:** 1-2d · **Prioridad:** Media · **Tipo:** feature (comando CLI)
- **Medición:** `rg -n "support_bundle" src/**/*.rs` → **0** ocurrencias (2026-12-06) · tras el cambio: `src/cli_handlers/support_bundle.rs` (2 funciones `pub`, 1 comando).
- **Estado:** ✅ COMPLETED

## Premisa verificada (H-07) — confirmada

| # | Afirmación de la fila | Evidencia en HEAD | Veredicto |
|---|---|---|---|
| 1 | No existe el comando | `rg "support_bundle\|SupportBundle"` sobre `src/` → 0 hits antes del cambio | **confirmada** |
| 2 | `doctor` y los comandos WAL sí existen, así que falta el *empaquetado*, no el diagnóstico básico | `Commands::Doctor` (`src/cli.rs:172`), `Commands::Wal` con `compact`/`vacuum`/`salvage` | **confirmada** (alcance correcto: el pack, no otro doctor) |
| 3 | Con cero telemetría un issue no es diagnosticable sin pedir el `.vanta` | `rg -n "telemetry" docs/` → no hay envío; `CHANGELOG`/`PRIVACY` declaran cero telemetría | **confirmada** |

**Corrección de alcance respecto de la fila:** la fila pide "sanitización
SHA-256 obligatoria de payloads, namespaces y vectores". Los **payloads y
vectores no se sanitizan: no se leen**. Un hash de un payload sigue siendo un
oráculo de baja entropía (el texto del usuario es adivinable), y la única
sanitización segura de un dato que no hace falta es no tenerlo.

## Qué se hizo

`vanta-cli support-bundle --out <file>` escribe **un** JSON. Lista blanca,
repetida dentro del fichero (`excluded`) para que quien lo comparte verifique en
vez de confiar:

| Nunca incluido | Por qué |
|---|---|
| Payloads y texto de records | Dato del usuario; sólo se reporta su **conteo de bytes** |
| Vectores y embeddings | Invertibles hasta reconstruir contenido |
| Nombres de namespace y clave en claro | Nombran tenants y cuentas → prefijo SHA-256 (16 hex) |
| Ruta absoluta de la base, hostname, usuario, entorno | La ruta sola identifica persona y máquina |
| Ficheros de la base, segmentos WAL, snapshots | Copiarlos es un backup, no un diagnóstico |
| API keys, secretos JWT, connection strings | Credenciales, no diagnóstico |
| Timestamps por record, heat, last-access | Metadato de comportamiento |

**Qué sí lleva:** versión del motor, features compiladas (10 relevantes),
`os`/`arch`/`family`/`cpus`, `node_count`/`cache_entries`/`logical_bytes`/
`physical_rss`, records y records-con-vector, bytes de payload, huella en disco
(nº de ficheros + bytes, **sin nombres**), `namespace_count` + un bucket por
namespace con `sha256`/`records`/`vector_records`, backend y `encryption: bool`.

**Base rota:** el comando no falla si la base no abre; emite
`opened: false` + `open_error` **redactado** (la ruta se sustituye por
`<db-path>`, en sus dos formas: la que se pasó y la canónica — incluido el
prefijo verbatim `\\?\` de Windows, que el motor puede reportar aunque el caller
haya dado una ruta relativa). Ese es el caso para el que existe.

**Base en marcha:** el motor toma el lock de escritor **incluso en apertura
read-only**, así que contra un proceso vivo la sección `database` sale
`opened: false` con `Database busy` y el bundle sólo lleva build, plataforma y
huella. Está declarado en el runbook ("Stop the server first") y en la cuarta
entrada de `notes`: un bundle que calla eso hace creer que la base está vacía.

**Escaneo fallido:** `scan_ok: false` + `scan_error` (redactado). Sin esa marca,
`records: 0` sería indistinguible de "no hay registros", que es justo la
confusión que este comando debe evitar.

**Techo declarado:** un namespace *adivinable* (un dominio, un nombre de
proyecto) se recupera del prefijo por diccionario. El prefijo protege lo que no
es conocimiento público; no es confidencialidad para `acme-corp`. El bundle lo
dice en `notes`, y el runbook pide revisar el fichero antes de publicarlo.

## Archivos

| Archivo | Cambio |
|---|---|
| `src/cli_handlers/support_bundle.rs` | **nuevo** — `cmd_support_bundle`, `build_bundle`, `hash_name`, `redact` |
| `src/cli_handlers/mod.rs` | `pub mod support_bundle` + `pub use` |
| `src/cli.rs` | variante `Commands::SupportBundle { out }` |
| `src/bin/vanta-cli.rs` | dispatch |
| `tests/support_bundle.rs` | **nuevo** — B1..B5 |
| `tests/api/public-api.txt` | 5 líneas (golden: módulo, fn del módulo, fn re-exportada, variante y su campo) |
| `docs/user/operations/DISASTER_RECOVERY_RUNBOOK.md` | §7 "Before you escalate: the support bundle" |

## TDD (RED → GREEN)

- **RED:** `tests/support_bundle.rs` escrito antes del handler →
  `error[E0432]: unresolved import vantadb::cli_handlers::cmd_support_bundle`.
- **GREEN:** `cargo nextest run -p vantadb --test support_bundle` → **3/3**
  (`support_bundle_never_leaks_user_data`,
  `support_bundle_survives_a_missing_database`,
  `support_bundle_redacts_the_path_in_open_errors`) + 2 unit tests
  (`redact_covers_the_verbatim_and_canonical_spellings`,
  `strip_verbatim_drops_only_the_windows_prefix`).

Las aserciones son el contrato de privacidad, no decoración: un record con
payload `alice@example.com payment card 4111…` en el namespace
`tenant-acme-internal` → el fichero **no contiene** ni el payload, ni el
namespace, ni la clave; contiene el prefijo SHA-256 esperado, ≥4 entradas en
`excluded` y **un único** fichero en el directorio de salida (B4: un bundle que
copia la base es una exportación). El tercer test apunta `--db` a un **fichero**,
fuerza `opened:false` y exige que ni el mensaje del motor ni el resto del
documento contengan el directorio del usuario.

## Contrato (verificación)

```bash
cargo nextest run -p vantadb --test support_bundle                       # 3/3 (integración)
cargo nextest run -p vantadb -E 'test(support_bundle)'                   # 5/5 (3 de integración + 2 unit: redact, strip_verbatim)
cargo nextest run -p vantadb --test cli_tests --ignore-default-filter    # 96/96
cargo clippy -p vantadb --all-targets -- -D warnings                     # 0
cargo check -p vantadb --bins                                            # 0
```

Smoke real: `vanta-cli --db <dir vacío> support-bundle --out out.json` →
`opened: false`, `open_error: "lock_file not found: <db-path>\\.vanta.lock"`
(la ruta sale redactada), `disk` y `platform` presentes.

## Review

- **Tier:** `src/cli.rs`, `src/cli_handlers/**`, `src/bin/**`, `tests/**`,
  `docs/user/**` → no matchea ningún glob adversarial → **Fast tier**; veredicto
  de `vanta-review` en el bloque RESULTADO de la tanda G10 (contexto distinto,
  P2-01).
- **Ronda 1 — `changes-required`**, 2 media + 2 baja sobre esta fila, todas
  cerradas:
  1. `scan_nodes().unwrap_or_default()` convertía un fallo de lectura en un cero
     silencioso → `scan_ok` / `scan_error` redactado.
  2. El runbook prometía conteos, pero con un writer vivo la sección `database`
     sale `opened:false` (`Database busy`, lock exclusivo incluso en read-only) →
     párrafo "Stop the server first" en §7 + cuarta entrada en `notes`.
  3. Sin test de la cadena `open_error → redact` → unit test del `redact` +
     integración con `--db` apuntando a un fichero.
  4. El task file decía "4 líneas" de golden → **5**.
- **Riesgo señalado al revisor:** es un comando cuya razón de ser es **no**
  filtrar; el test lo fija, pero un campo nuevo futuro puede reintroducir una
  fuga.

## Deuda (Regla 6)

- **Sin `--include-namespace-hashes` opt-in**: hoy el hash es el default. Si
  alguien reporta que un namespace adivinable se recuperó del bundle, el paso
  siguiente es un flag que lo omita por completo.
- **`scan_nodes()` completo** para los conteos (mismo coste que `cmd_stats`;
  `ponytail:` en el código). A partir de ~10⁶ nodos conviene un conteo en
  streaming.
- **La redacción del error** cubre la ruta tal como se pasó, su forma canónica y
  el prefijo verbatim `\\?\`, por reemplazo literal. Techo real: (a) una ruta no
  UTF-8 llega ya `lossy`, así que la sustitución puede no coincidir; (b) una
  diferencia de caja en la letra de unidad, `subst:` o un UNC no normalizado no
  matchean; (c) `scan_error` es un **segundo** texto libre y pasa por la misma
  redacción —hoy sólo puede nombrar un path interno o un `node_id` u128, nunca
  una clave ni un payload—, pero un error nuevo del motor heredaría el techo sin
  que nadie lo revise. La red es
  `support_bundle_redacts_the_path_in_open_errors` + el unit de `redact`.
- **`scan_ok` no significa "todo se leyó".** `scan_nodes_page` salta en silencio
  los nodos que no puede decodificar (comportamiento pre-existente del motor,
  `FIND-591`), así que un store parcialmente corrupto da `scan_ok: true` con
  `records < node_count`. La señal está en la pareja `records`/`node_count`; el
  nombre `scan_ok` sólo declara que el escaneo **no falló**.
