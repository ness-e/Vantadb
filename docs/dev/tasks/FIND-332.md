---
title: "FIND-332: bootstrap de vanta-memory en crates.io — spec verificada y hold en el lugar correcto, publish es del owner"
kind: task
status: in-progress
description: "Setup cerrado y verificado: vanta-memory es publicable (sin publish=false), su spec empaquetado es vantadb ^0.10.0 heredado del workspace, el hold vive en release-plz.toml (release=false) y la receta quedó re-medida. cargo package confirma que lo único que falta es que vantadb 0.10.0 exista en el registro. Los 4 pasos restantes exigen credenciales del owner: ningún publish se ejecutó."
---

# FIND-332: bootstrap de `vanta-memory` en crates.io (setup, sin publish)

## Metadata

- **Fuente:** fila `FIND-332` de `docs/dev/Backlog.md:241` · plan `docs/dev/plans/2026-12-04-correcciones-lote.md:94` · origen DIST-01
- **Esfuerzo:** 🟡 1d (ejecutado: ~1h de setup + verificación; el publish real es del owner)
- **Prioridad:** 🟠 P1
- **Tipo:** release/packaging — spec + manifiesto + hold (sin publicación)
- **Creado:** 2026-12-06
- **Estado:** ⏳ IN PROGRESS — setup ✅, publish ⛔ (decisión del owner)
- **Medición:** `curl -s https://crates.io/api/v1/crates/vanta-memory` → `{"errors":[{"detail":"crate \`vanta-memory\` does not exist"}]}` · `curl -s https://crates.io/api/v1/crates/vantadb` → `max_version: 0.9.0`, `num_versions: 8` · `rg -n version Cargo.toml` → workspace 0.10.0 (`:841`), `vantadb = { path = ".", version = "0.10.0" }` (`:847`) · `cargo package -p vanta-memory --no-verify --allow-dirty` → **error: failed to select a version for the requirement `vantadb = "^0.10.0"`** (candidates 0.9.0, 0.8.0, …) ⇒ el spec empaquetado es `0.10.0` y está bloqueado solo por la versión sin publicar. Con `--config patch.crates-io.vantadb.path=<repo>` empaqueta: `Packaged 177 files, 1.9MiB`.
- **Archivos tocados:** `release-plz.toml`, `vanta-memory/Cargo.toml` (solo comentarios), `docs/dev/tasks/FIND-332.md`
- **SDP:** base + pins `ci-cd-and-automation`, `git-workflow-and-versioning`, `security-and-hardening`. Cargadas: `ci-cd-and-automation`, `git-workflow-and-versioning`. `security-and-hardening` aplica al modelo de credenciales (token vs OIDC), que es el corazón de esta fila.

## Contrato de esta tarea (lo que sí y lo que no)

`FIND-332` toca una publicación en crates.io. **No se publicó nada** en esta tanda. El contrato acordado es el *setup*:

1. el crate es publicable (no queda `publish = false`),
2. el **spec** que viaja al registro es el correcto y coherente con el workspace,
3. el **hold** vive donde debe (`release-plz.toml`, `release=false`) y no en otro sitio,
4. la receta de desbloqueo describe el orden real y está re-medida.

## Verificación del setup (4 gates)

| Gate | Comando | Resultado |
|---|---|---|
| Publicable | `rg -n "^publish" vanta-memory/Cargo.toml` | **sin resultados** (exit 1) ⇒ `publish = false` no existe; el crate es publicable |
| Spec correcta | `cargo package … --no-verify` | falla pidiendo `vantadb = "^0.10.0"` ⇒ el manifest empaquetado exige 0.10.0, no 0.9.0 (la receta vieja decía «actualizar el spec a 0.9.0», paso que hoy **ya no es manual**) |
| Manifiesto completo | `cargo package … --config patch.crates-io.vantadb.path=<repo>` | `Packaged 177 files, 1.9MiB (490.0KiB compressed)`; el `.crate` extraído trae `[dev-dependencies.vantadb] version = "0.10.0"` y los 51 `[[test]]` |
| Hold en su lugar | `rg -n "release = false" release-plz.toml` | `:58` (vantadb-wasm, por diseño) y `:84` (**vanta-memory**, el hold del bootstrap); el workspace sigue `publish = true` (`:6`) |

**Por qué el hold no puede salir todavía:** `vanta-memory` no existe en crates.io y Trusted Publishing solo se configura *después* de que el crate existe (la primera publicación exige un API token). Además su spec es `vantadb = "^0.10.0"` y esa versión no está publicada (registro en 0.9.0): publicar ahora fallaría en la resolución, exactamente como falló el dry-run del 2026-10-07.

## Cambios aplicados

1. **`release-plz.toml:60-84`** — la receta de desbloqueo se reescribió con el estado medido hoy: (a) el crate no existe; (b) el spec ya **no** es un paso manual porque `vantadb = { workspace = true }` (`vanta-memory/Cargo.toml:24`) hereda `version` del workspace; (c) el orden real (Release PR 0.10.0 → token → TP → borrar la entrada). Se eliminó la nota del 2026-10-07 que describía el spec como `^0.8.0`, ya obsoleta. **El hold sigue puesto.**
2. **`vanta-memory/Cargo.toml:12-19`** — comentario de cabecera actualizado: estado medido del registro y la aclaración de que el spec publicado es `0.10.0` heredado (no se edita a mano, por release-plz).

## Pasos de desbloqueo (owner) — ninguno ejecutado

| # | Paso | Quién | Bloquea a |
|---|---|---|---|
| 1 | Mergear el Release PR del tren **0.10.0** ⇒ release-plz publica `vantadb 0.10.0` | owner (merge + rama `release-plz-*`) | todo lo demás |
| 2 | Primer publish con token temporal: `cargo publish -p vanta-memory` (TP no crea crates) | owner | TP |
| 3 | Configurar Trusted Publishing en crates.io (repo `ness-e/Vantadb`, workflow `release.yml`) | owner | automatización |
| 4 | Borrar el bloque `[[package]] name = "vanta-memory"` de `release-plz.toml` | owner (o carril release tras OK) | release-plz lo gestiona |

Riesgo declarado para el paso 2: el token temporal debe ser *direct-capable* y el step no debe llevar `CARGO_REGISTRY_TOKEN` vacío junto a OIDC (trampa 1 del post-mortem 0.9.0). El publish del paso 2 se hace **fuera** del workflow, a mano, para que el error sea legible.

## Verificación pendiente (post-owner)

- `curl -s https://crates.io/api/v1/crates/vanta-memory | jq '.crate.max_version'` → `0.10.0`.
- `docs.rs/vanta-memory` responde 200 con docs del crate.
- Un consumidor limpio compila: `cargo new /tmp/vm-consumer && cargo add vanta-memory` → build OK.

## Fuera de zona — deuda declarada (no tocado)

| Tema | Por qué |
|---|---|
| Publicar (pasos 1-4) | Decisión del owner; esta tanda no publica nada. |
| `vanta-memory/tests/backup_snapshot.rs` estaba modificado en el árbol (otro carril) al empaquetar | No es mío; el `--allow-dirty` solo afectó la medición, no el repo. |
| `vantadb` 0.10.0 en el registro | Es el tren de release (release-plz), no esta fila. |

## Steps

1. ✅ Re-medir el estado del registro (`vanta-memory` inexistente; `vantadb` 0.9.0) y el rol del hold.
2. ✅ Verificar publicabilidad (sin `publish = false`) y ubicación del hold.
3. ✅ Probar el spec que realmente viaja: `cargo package` (falla por la versión sin publicar, que es la prueba de que el spec es 0.10.0 y de que el orden de la receta es el correcto).
4. ✅ Empaquetar con patch local para confirmar que el manifiesto es completo (177 files, dev-deps y tests incluidos).
5. ✅ Reescribir la receta en `release-plz.toml` + cabecera de `vanta-memory/Cargo.toml`. **Hold intacto.**
6. ⛔ Pasos 1-4 del desbloqueo: owner.

## Review (P2-01)

Tier: **Fast** (paths: `release-plz.toml`, `vanta-memory/Cargo.toml` — solo comentarios —, `docs/dev/tasks/**`). Veredicto en §Review del cierre de tanda (`vanta-review`).
