---
title: "FIND-945: wheel macOS Intel + sdist en el workflow de wheels; matriz declarada y fechada en el Quickstart"
kind: task
status: completed
description: "Medido contra PyPI: 11 releases, 0 sdists, 0 wheels macos x86_64. Fix: entrada macos-x86_64 en el matrix (cross-compile en runner arm64) y job build-sdist (maturin sdist verificado: exit 0, 2.33 MB, lleva Cargo.toml, src/, vanta-memory/, vantadb-ffi-core/ y manifest-path reescrito). QUICKSTART declara la matriz separando lo que hay hoy de lo que publica el proximo tag."
---

# FIND-945: `pip` sin sdist y sin wheel macOS Intel

## Metadata

- **Fuente:** fila `FIND-945` de `docs/dev/Backlog.md:868` · plan `docs/dev/plans/2026-12-04-correcciones-lote.md:97` · origen revisión de onboarding 2026-12-02 (bloque 3)
- **Esfuerzo:** 🟠 1 día (ejecutado: ~3h, incluida una reversión de diseño)
- **Prioridad:** 🟡 Media
- **Tipo:** CI/CD + packaging (GitHub Actions + doc de usuario) — sin código Rust
- **Creado:** 2026-12-06
- **Estado:** ✅ COMPLETED
- **Medición:** `curl -s https://pypi.org/pypi/vantadb-py/json` → `releases` = 11 (`0.1.2 … 0.9.0`), entradas `"packagetype":"sdist"` = **0**, filenames que matchean `macosx.*x86_64` = **0** (único macOS: `macosx_11_0_arm64`). Premisa **confirmada**. Tras el fix: `maturin sdist --out … --manifest-path ./vantadb-python/Cargo.toml` → **exit 0**, `vantadb_py-0.10.0.tar.gz` **2 332 296 B**, contenido con `Cargo.toml`, `Cargo.lock`, `src/`, `vanta-memory/`, `vantadb-ffi-core/`, `vantadb-python/` y `manifest-path = "vantadb-python/Cargo.toml"` reescrito en su `pyproject.toml`.
- **Archivos tocados:** `.github/workflows/release-wheels.yml`, `docs/user/QUICKSTART.md`, `docs/dev/tasks/FIND-945.md`
- **SDP:** `campaign_discover_skills_v2 phase=BUILD` → base + pins `ci-cd-and-automation`, `git-workflow-and-versioning` + `security-and-hardening`. Cargadas: `ci-cd-and-automation`, `git-workflow-and-versioning`. `documentation-skill` aplica al tocar `docs/user/QUICKSTART.md`.

## Premisa re-medida en `HEAD` (H-02)

| Afirmación de la fila | Medición (2026-12-06) | Veredicto |
|---|---|---|
| «`sdist` en **0 de 11** releases» | 11 releases, 0 con `packagetype: sdist` | **CONFIRMADA** |
| «`macosx*x86_64` en **0 de 11**» | 0 entradas; único macOS = `macosx_11_0_arm64` | **CONFIRMADA** |
| «Son 4 wheels: `macosx_11_0_arm64`, `manylinux_2_28_x86_64`, `manylinux_2_28_aarch64`, `win_amd64`» | la 0.9.0 tiene exactamente esos 4 | **CONFIRMADA** |
| «El Quickstart no declara plataformas» | `docs/user/QUICKSTART.md:109-116` (antes) solo decía `pip install vantadb-py==0.9.0` | **CONFIRMADA** |

**Causa raíz:** `release-wheels.yml` (matriz, `:50-58`) no tenía target macOS x86_64 —los runners macOS estándar son arm64 desde que las imágenes Intel pasaron a *larger runners*, `actions/runner-images` README: `macos-15-intel`, `macos-latest-large`— y ningún job construía un sdist.

## Falso positivo propio, y cómo se midió (dejarlo escrito)

En la primera pasada escribí en el workflow que el sdist estaba «BLOCKED» porque `cargo package -p vantadb_py` falla con

```
all dependencies must have a version requirement specified when packaging.
  dependency `vantadb-ffi-core` does not specify a version
```

**Eso era un non sequitur**: esa regla gobierna la publicación a crates.io, no un sdist de maturin. Medición que lo tumba: `maturin sdist` → exit 0 con el `.tar.gz` de 2.33 MB de la fila de Medición, y ese archivo **lleva el workspace adentro** (`src/`, `vanta-memory/`, `vantadb-ffi-core/`, `Cargo.toml`, `Cargo.lock`), así que las deps path-only resuelven dentro del archivo y el `manifest-path` del `pyproject.toml` ya apunta a `vantadb-python/Cargo.toml`. Un `cargo package` de un crate con deps path-only no publicables y un sdist de maturin son cosas distintas; la lección quedó en `campaign_memory_write(lessons)`.

La reversión (quitar el job) y la contra-reversión (volver a ponerlo) están en el historial de esta sesión, no en git: nada se commiteó.

## Fix aplicado

**1. `.github/workflows/release-wheels.yml:50-58` — matriz**

`{"os":"macos-latest","target":"x86_64-apple-darwin","wheel_id":"macos-x86_64"}` en el matrix de tag/dispatch (el de PR sigue con 1 target). Cross-compile en el runner arm64: el SDK trae ambas slices y `maturin-action` instala el target de rustup. Se descartó `macos-15-intel` (imagen x64) porque exige *larger runner* (entitlement y facturación distintos).

**2. `.github/workflows/release-wheels.yml:152-196` — job `build-sdist`**

`maturin sdist --out dist --manifest-path ./vantadb-python/Cargo.toml` (sin compilar) + upload `sdist` con `if-no-files-found: error` (un sdist que no se generó es un release incompleto, no un warning). Corre también en PR: un cambio en `vantadb-python/**` que rompa el empaquetado se ve antes del tag.

Deliberadamente **no** `maturin build --sdist`: ese también construye un wheel *desde* el sdist para verificarlo (`maturin build --help`) y esa compilación resuelve el core desde crates.io — carrera con el release que produjo el tag.

**3. Cadena de publicación**

- `publish-testpypi` (`:198-222`) y `publish-pypi` (`:232-262`): `needs: [build-wheels, build-sdist]` + step `Download sdist` → el `.tar.gz` llega a `dist/`, que es lo único que `pypa/gh-action-pypi-publish` mira.
- `Attest Build Provenance` (`:267-273`) y `Attach wheel artifacts` (`:275-280`): el `.tar.gz` entra en assets y atestación.

**4. `docs/user/QUICKSTART.md` — matriz declarada y fechada**

Dos bloques separados a propósito: «**From the next release**» (5 wheels + sdist) y «**What PyPI has today**» (`0.9.0`: los 4 wheels viejos, sin sdist ni Intel, y por tanto el `pip install` fijado arriba **sigue fallando en un Intel Mac** hasta el próximo tag). Copiar un conteo sin fecha es cómo nacen las premisas falsas; el doc cita el `setup` job como fuente y dice qué medir.

## Verificación

- `actionlint .github/workflows/release-wheels.yml` → **exit 0**.
- `maturin sdist --out <tmp> --manifest-path ./vantadb-python/Cargo.toml` → **exit 0** (`vantadb_py-0.10.0.tar.gz`, 2 332 296 B); `tar -tzf` → `Cargo.toml`, `Cargo.lock`, `src/`, `vanta-memory/`, `vantadb-ffi-core/`, `vantadb-python/`; `pyproject.toml` del sdist → `manifest-path = "vantadb-python/Cargo.toml"`.
- Los 5 `wheel_id` son únicos (`linux-x86_64`, `macos`, `windows`, `linux-aarch64`, `macos-x86_64`); el smoke test Unix sigue gateado por `!matrix.target`, así que no intenta ejecutar un x86_64 en arm64.
- El wheel Intel y el publish reales no se pueden verificar hasta el próximo release (publicar es del owner): gates disponibles hoy son `actionlint`, el run de PR (1 target + sdist) y el run con tag (5 targets + sdist).

## Matriz resultante

| Plataforma | Tras este cambio |
|---|---|
| Linux x86_64 (glibc ≥ 2.28) | wheel `manylinux_2_28_x86_64` |
| Linux aarch64 | wheel `manylinux_2_28_aarch64` |
| macOS Apple Silicon | wheel `macosx_11_0_arm64` |
| **macOS Intel** | **wheel `macosx_*_x86_64`** (nuevo, cross-compile) |
| Windows x64 | wheel `win_amd64` |
| Cualquier otra | **sdist** (pip compila; requiere Rust en el host) |

## Fuera de zona — deuda declarada

| Qué | Por qué queda abierto |
|---|---|
| Publicación efectiva de los 5 wheels + sdist | Sale con el próximo tag; publicar es decisión del owner (§2b rollout). |
| `release-manifest.json` | Declara 4 plataformas y ninguna entrada de sdist: el check de `verify-release.ps1:135-138` es por **subconjunto** (`foreach ($p in $manifest.github.wheels.platforms)`), así que el wheel Intel y el `.tar.gz` quedan **sin verificar** — no rompen el gate, pero no lo pasan. Fuera de zona (manifiesto compartido) → fila candidata. |
| `.gitleaks.toml`, `.env.tokens.example`, `.lsan_suppressions` dentro del sdist | El sdist empaqueta la raíz del repo entera (~2.33 MB). Cosmético; excluirlos requiere tocar `[tool.maturin] exclude` con patrones de raíz (fuera del contrato de esta fila). |
| `docs/user/QUICKSTART.md:115` | El ejemplo fija `vantadb-py==0.9.0` con el workspace en 0.10.0; ahora está acompañado de lo que ese pin implica, pero el pin lo mueve el tren de release. |

## Steps

1. ✅ Re-medir la premisa contra `pypi.org/pypi/vantadb-py/json` (11 releases, 0 sdist, 0 macos x86_64).
2. ✅ Verificar la viabilidad del sdist: `cargo package` falla (regla de publicación), `maturin sdist` funciona (medido, con contenido y `manifest-path`).
3. ✅ Agregar el target `macos-x86_64` (cross-compile) al matrix de tag/dispatch.
4. ✅ Job `build-sdist` + upload; encadenar `needs` y descarga en ambos publish; assets y atestación cubren el `.tar.gz`.
5. ✅ QUICKSTART: matriz declarada separando «próximo release» de «lo que hay hoy», sin prometer un artefacto que 0.9.0 no tiene.
6. ✅ `actionlint` sobre el workflow tocado.

## Review (P2-01)

Tier: **Fast**. Primera pasada de `vanta-review` (contexto fresco, sesión `ses_db6379…`): **changes-required** con dos hallazgos reales — (a) el «BLOCKED» del sdist era falso (lo midió: `maturin sdist` exit 0, 2.33 MB) y (b) el Quickstart afirmaba una matriz «Published» que 0.9.0 no tiene. Ambos corregidos: sdist restaurado con su medición, doc separado por fecha. Verdicto final al cierre de la tanda.
