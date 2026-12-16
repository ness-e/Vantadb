---
title: "FIND-254: los tests empaquetados de vanta-memory compilan y pasan desde el .crate (premisa refutada)"
kind: task
status: completed
description: "La fila decía que el dev-dep vantadb se strippea al empaquetar y que los tests usan features no declaradas. En HEAD ninguna es cierta: el manifest empaquetado lleva [dev-dependencies.vantadb] version 0.10.0 con features remote-inference, cli y fjall, y los dos tests que dependen de ellas compilan y pasan desde el .crate extraído (md_git_e2e 2/2, l1_dedup 16/16). Sin cambio de código."
---

# FIND-254: compilación de los tests empaquetados de `vanta-memory`

## Metadata

- **Fuente:** fila `FIND-254` de `docs/dev/Backlog.md:203` · plan `docs/dev/plans/2026-12-04-correcciones-lote.md:100` · origen review P2-01 de DIST-01 (`vanta-review`, commit `53996863`, 2026-10-04)
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟢 Baja (nice-to-have)
- **Tipo:** packaging — verificación de artefacto, **sin cambio de código**
- **Creado:** 2026-12-06
- **Estado:** ✅ COMPLETED (premisa refutada)
- **Medición:** `cargo package -p vanta-memory --no-verify --allow-dirty` → falla antes de armar el manifest: `failed to select a version for the requirement vantadb = "^0.10.0"` (candidates 0.9.0, 0.8.0, …) ⇒ la dependencia **sí viaja con versión**, no se strippea. Con `--config patch.crates-io.vantadb.path=<repo>` (0.10.0 aún no publicado) → `Packaged 177 files, 1.9MiB`; el `Cargo.toml` generado trae `[dev-dependencies.vantadb] version = "0.10.0"` + `features = ["remote-inference","cli","fjall"]` + `default-features = false`. `cargo test --no-run` en el `.crate` extraído → **0 errores**; `md_git_e2e` → `2 passed; 0 failed`; `l1_dedup` → `16 passed; 0 failed`.
- **Archivos tocados:** `docs/dev/tasks/FIND-254.md` (ningún archivo de código)
- **SDP:** base + pins `ci-cd-and-automation`, `git-workflow-and-versioning`. Cargadas: `ci-cd-and-automation`, `git-workflow-and-versioning`. Sin código ⇒ `test-driven-development` no aplica.

## Premisa re-medida en `HEAD` (H-02)

La fila tiene dos afirmaciones y una consecuencia. En `HEAD` las dos primeras **se caen**:

| Afirmación de la fila | Medición | Veredicto |
|---|---|---|
| «el dev-dep `vantadb` **path-only** se strip al empaquetar» | `vanta-memory/Cargo.toml:63` → `vantadb = { workspace = true, features = […] }`; el workspace (`Cargo.toml:847`) declara `vantadb = { path = ".", version = "0.10.0", default-features = false }`. El manifest generado por cargo lo conserva como `[dev-dependencies.vantadb] version = "0.10.0"`, y `cargo package` sin patch **falla pidiendo `^0.10.0`** — una dependencia strippeada no produce un requirement que resolver. | **REFUTADA** |
| «los tests usan features no declaradas (`cli`, `remote-inference`)» | `:59` ya declara `features = ["remote-inference", "cli", "fjall"]`, y el manifest empaquetado las reproduce. | **REFUTADA** |
| «`cargo test --no-run` en la copia del paquete → exit 101 (4 errores)» | `.crate` extraído + `cargo test --no-run` → **exit 0**, 0 errores de resolución de símbolos; los 51 `[[test]]` compilan. | **REFUTADA** |

**Corrección de causa:** el arreglo real ya está en el árbol desde antes de esta tanda. Lo que la fila describe (dev-dep path-only + features sin declarar) era el estado del commit `53996863` (2026-10-04); hoy el crate hereda `version` del workspace, así que la dependencia sobrevive al empaquetado y las features viajan con ella.

## Verificación del contrato (el test pasa desde el `.crate`)

Procedimiento exacto (todo fuera del worktree, en `%TEMP%\opencode\find254-pkgtest`):

```powershell
# 1. Empaquetar. El patch local solo sustituye la versión de vantadb que todavía
#    no está en crates.io (FIND-332); no cambia el manifest del paquete.
cargo package -p vanta-memory --no-verify --allow-dirty `
  --config "patch.crates-io.vantadb.path='C:/Users/Eros/VantaDB Proyect/VantaDB'"

# 2. Extraer el .crate (no el worktree) y compilar desde ahí.
tar -xzf target/package/vanta-memory-0.10.0.crate -C $env:TEMP\opencode\find254-pkgtest
cd $env:TEMP\opencode\find254-pkgtest\vanta-memory-0.10.0
$env:CARGO_TARGET_DIR = "$env:TEMP\opencode\find254-target"
cargo test --no-run --config "patch.crates-io.vantadb.path='<repo>'"   # exit 0
```

Resultados: `md_git_e2e` (`2 passed; 0 failed`, ejercita `vantadb::cli_handlers` ⇒ feature `cli`) y `l1_dedup` (`16 passed; 0 failed`, ejercita `vantadb::llm::EmbeddingProvider` ⇒ feature `remote-inference`).

**Alcance de la evidencia:** el `.crate` se produjo con el patch local porque `vantadb 0.10.0` no existe en el registro todavía (medido: `max_version` = 0.9.0). Sin el patch la resolución falla — eso es el orden del tren de release (`FIND-332`), no un defecto del empaquetado de los tests. El dato que la fila pedía verificar (¿el manifest empaquetado conserva el dev-dep con sus features?) está verificado leyendo el manifest generado por cargo dentro del `.crate`.

## Fuera de zona — deuda declarada (no tocado)

| Tema | Qué queda | Por qué |
|---|---|---|
| Gate automático «el .crate compila sus tests» | No existe en CI: `release-wheels`/`release-verfiy` no empaquetan `vanta-memory`. Un job `cargo package -p vanta-memory && cargo test --no-run` en el `.crate` lo prevendría de reaparecer. | Fuera de zona de esta fila (CI de crates) y bloqueado hasta que 0.10.0 esté publicado (sin patch no resuelve). Fila candidata si el owner la quiere. |
| `vanta-memory/tests/backup_snapshot.rs` modificado en el árbol por otro carril durante la medición | Se empaquetó con `--allow-dirty`; el contenido de ese fichero en el `.crate` puede diferir del `HEAD`. | No es mío; no afecta la conclusión (el fichero no usa `cli`/`remote-inference`). |

## Steps

1. ✅ Re-medir la premisa: manifest empaquetado real (no el del worktree).
2. ✅ Empaquetar y extraer el `.crate` (con el patch de versión justificado y documentado).
3. ✅ `cargo test --no-run` desde el `.crate` → exit 0, 51 targets de test.
4. ✅ Correr los dos tests que dependen de features del core: `md_git_e2e` 2/2, `l1_dedup` 16/16.

## Review (P2-01)

Tier: **Fast** — el único path del diff es `docs/dev/tasks/FIND-254.md` (cero código). Veredicto en §Review del cierre de tanda (`vanta-review`).
