---
title: "Anexo: los seis informes de la auditoria, integros y sin condensar"
kind: review
status: active
description: "Anexo del informe 2026-12-01-auditoria-completa. Contiene los seis informes de los auditores tal como se entregaron: titulos, evidencia literal, tablas de numeros, observaciones positivas, orden de cierre propuesto y las secciones de no verificado. El informe principal condensa; este anexo no."
tags: [audit, reviews, annex]
---

# Anexo - Los seis informes de la auditoria, integros

Este fichero existe porque el informe principal ([2026-12-01-auditoria-completa.md](./2026-12-01-auditoria-completa.md)) **condensa**: recoge todos los hallazgos con su evidencia, pero comprime las observaciones positivas, las tablas completas y las secciones de "no verificado". Aqui esta todo, tal como cada auditor lo entrego.

**Regla de este anexo:** no se anade nada que un auditor no haya escrito; no se quita nada que un auditor haya aportado. Solo se normaliza el formato.

---

# A1 - Repositorio, ramas, historia y paquetes

## Dictamen

```
[P0] main y develop estan divorciados: 1169 commits de diferencia en ambas direcciones
Evidencia: git rev-list --left-right --count origin/main...origin/develop → "1  1169"
           git log --oneline main..origin/main → c634e5329 fix(deps): bump source-map-js,
             undici and vite in feature-freez/desktop (#287)
           origin/main = c634e5329 (2026-11-17) · origin/develop = 966150e50 (2026-12-01)
Por que importa: main tiene 1 commit (dependabot #287) que develop NO tiene, y develop tiene
  1169 que main no tiene; cualquier merge develop→main en este momento es un revert silencioso
  o un conflicto de arbol completo.
Recomendacion: antes de cualquier merge, `git merge origin/main` en develop (back-merge del
  hotfix #287), resolver, y solo entonces abrir el PR develop→main. Es el prerrequisito de todo
  lo demas en esta auditoria.
```

```
[P0] Las Release PR nacen del arbol equivocado: release-plz propone v0.9.1 (patch) cuando el
     CHANGELOG tiene 2 commits breaking que exigen v0.10.0
Evidencia: gh run list --workflow release.yml → la ultima corrida (2026-11-18, success) fue
             con headSha c634e5329 = main, no develop
           gh pr view 288 → "chore(vantadb): release v0.9.1 | CLOSED | base=main | +62/-47 25 files"
           gh pr view 263 → "chore(vantadb): release v0.9.1 | CLOSED"
           git log v0.9.0..origin/develop → c76dde1bf fix(index)!: ... · de45d5961 fix(embeddings)!: ...
           (ambos con `!`, ambos de 2026-10-20, ambos solo en develop)
Por que importa: release-plz corre sobre main, que unicamente contiene el fix(deps) de
  dependabot → bump patch 0.9.1. Los dos breaking reales viven en develop y nunca entran en el
  calculo. Las dos PR de release que genero (263, 288) fueron CERRADAS sin mergear, asi que hoy
  no hay ninguna Release PR abierta.
Recomendacion: no reabrir 263/288. Cerrar el back-merge (hallazgo anterior), dejar que
  release-plz vuelva a correr sobre un main ya sincronizado, y verificar que la PR resultante
  diga v0.10.0 y no v0.9.1 antes de mergear.
```

```
[P0] Ni main ni develop tienen branch protection; el CI rojo no bloquea nada
Evidencia: gh api repos/ness-e/Vantadb/branches/main/protection → HTTP 404 "Branch not protected"
           gh api repos/ness-e/Vantadb/branches/develop/protection → HTTP 404
           gh run list --branch develop → ultimo run 2026-12-01T18:25:48Z:
             "CI: Rust — Build & Lint + Tests" = failure · "CI: Fleet" = failure
Por que importa: con 0 required status checks, un merge a main con CI rojo es legal. Los 1169
  commits de divergencia se explican por esto: nada impidio acumular trabajo sin integrar.
Recomendacion: activar proteccion en main (required: "CI: Rust", "GATES: Docs", "Main Ancestry
  Gate", review obligatorio) y en develop al menos "CI: Rust". Antes de publicar 0.10.0.
```

> **NOTA DEL ORQUESTADOR (refutado):** este P0 se apoya en el endpoint de la **proteccion clasica**. El repo usa **rulesets**, y ambos estan `active`: `main` (`16844590`) 4 reglas con `pull_request` y **19 required**; `develop` (`23692587`) 3 reglas y **15 required**. El hallazgo, en su forma literal, es **falso**. Lo que si es cierto: `develop` admite push directo con bypass `always`, decision del owner del 2026-11-30 con su razon escrita.

```
[P1] El gate disenado para impedir exactamente esta divergencia no existe en main
Evidencia: .github/workflows/main-ancestry.yml:1-45 existe en develop y documenta
             "FIND-455 / FIND-633: every PR targeting main must already contain every commit on main"
           gh run list --workflow main-ancestry.yml → HTTP 404 "workflow ... not found on the
             default branch"
Por que importa: el mecanismo anti-revert esta commiteado pero inerte — vive en develop, la rama
  que el gate no protege.
Recomendacion: entra en main con el primer PR develop→main; no tocar antes (ya esta bien escrito).
```

```
[P1] CI: Rust rojo en develop por Clippy -D warnings
Evidencia: gh run view 46714624802 --job 142885057465 → step "Clippy per-crate feature combination
             (lib only)" = failure; log: "note: `-D clippy::needless-return` implied by `-D warnings`"
             → "error: could not compile `vantadb` (lib) due to 1 previous error"
           Job "Tests Executed (guard)" = failure → cascada: 14 jobs skipped (Tests Linux/Windows/
             macOS, Miri, TSan, ASan, Semver Checks, Public API Snapshot...)
Por que importa: el arbol que se pretende publicar no compila limpio bajo el gate de lint. Todo el
  bloque de certificacion (semver-checks incluido) queda skipped, no verde.
Recomendacion: arreglar el needless_return en vanta-memory; re-correr hasta que Clippy vuelva a
  verde y los 14 jobs skipped pasen a ejecutarse de verdad.
```

> **NOTA DEL ORQUESTADOR:** el step que falla es el gate **nuevo de `FIND-934`**, anadido hoy. Encontro un `needless_return` real en su primera corrida.

```
[P1] docs/api/COMPATIBILITY.md documenta como "pendientes" deltas que ya se publicaron en 0.9.0
Evidencia: docs/api/COMPATIBILITY.md:52  "## Pre-release deltas (vs published 0.8.0)"
           :54-55 "Accepted breaking changes merged to develop after the v0.8.0 release cut
                   (2026-10-03), to ship in the next MINOR (0.9.0 ...)"
           :29 "against the latest crates.io release (0.8.0)"
           crates.io real: vantadb 0.9.0 publicado 2026-10-20
Por que importa: el documento que fija el contrato de API de cara al release de 0.10.0 describe
  como futuro un release que ya ocurrio hace 6 semanas; no sirve como gate de semver para 0.10.0.
Recomendacion: reescribir la seccion como "deltas vs 0.9.0 → 0.10.0" (los 2 breaking con `!` mas
  el cambio de contrato de MCP snapshot_restore que ya esta en UPGRADE.md:44-70).
```

```
[P1] Los 9 paquetes de integracion pinnean <0.10.0: al publicar 0.10.0 se rompe su instalacion
Evidencia: integrations/{crewai,dspy,haystack,langchain,letta,llamaindex,mem0}/pyproject.toml
             → "vantadb-py>=0.6.1,<0.10.0"
           integrations/{ollama,openai}/pyproject.toml → "vantadb-py>=0.5.0,<0.10.0"
           integrations/test_pins.py:32  VANTADB_CEILING = "<0.10.0"
Por que importa: el techo <0.10.0 excluye exactamente la version que se va a publicar; pip
  resolvera conflicto para cualquiera que instale la integracion junto a vantadb-py 0.10.0.
Recomendacion: subir los 9 techos a <0.11.0 y VANTADB_CEILING en el mismo commit que el bump
  de version; scripts/docs/sync-workspace-version.mjs:492-504 ya tiene la transformacion probada.
```

```
[P1] packaging/homebrew/vantadb.rb apunta a v0.10.0, release que todavia no existe
Evidencia: packaging/homebrew/vantadb.rb:11  version "0.10.0"
           URL construida → releases/download/v0.10.0/vantadb-<triple>.tar.gz
           gh release list → ultimo release es v0.9.0 (2026-10-20)
Por que importa: la formula esta adelantada al release; cualquiera que la instale hoy recibe 404,
  y el livecheck de Homebrew la marcara como stale frente al release real 0.9.0.
Recomendacion: dejarlo asi solo si el release de 0.10.0 sale en esta ventana; si se pausa el
  desarrollo, volver a "0.9.0" para que el repo sea honesto con lo publicado.
```

```
[P1] 26 alertas Dependabot abiertas, 4 high, y 6 PRs de dependencias sin tocar hace 1-2 meses
Evidencia: gh api repos/ness-e/Vantadb/dependabot/alerts?state=open → 26
             severidad: 4 high · 18 medium · 4 low
             high: vite/launch-editor "fs.existsSync() bypass on Windows" en vantadb-ts y vantadb-node;
                   source-map-js "event-loop DoS" en vantadb-ts y vantadb-node
           PRs abiertas: #293 (2026-11-27), #285 (2026-11-03), #281, #277, #274, #273 (2026-10-25)
Por que importa: los 4 high estan en devDependencies de los SDK npm, que si se publican; y una PR
  de rustls para el desktop lleva 4 semanas abierta.
Recomendacion: agrupar los 4 high en un solo commit fix(deps): sobre develop y mergear #293 junto
  al resto antes del release; verificar con cargo-deny que el arbol Rust no tenga advisories.
```

```
[P2] Historia inflada: 440 MiB de pack y binarios que entraron y luego se borraron
Evidencia: git count-objects -vH → size-pack: 440.51 MiB, in-pack: 125436 objetos
           gh api repos/ness-e/Vantadb --jq .size → 203904 KB (~199 MB)
           git log --all --diff-filter=A --name-only | filtrado → scratch.exe, scratch.pdb,
             vanta-server-rc2.exe, assets/demo.mp4, docs/deepseek_v3_tokenizer.zip,
             docs/.obsidian/icons/*.zip, varios data/vector_index.bin
           git cat-file -e HEAD:scratch.exe → absent (borrados; siguen en el pack)
           commits de 2365 ficheros: 72643d9df, 290df23d0, db6ad7f79, 19f759980
             ("fix(repo): restaurar los 2365 paths que 72643d9df borro")
Por que importa: un clone paga ~440 MiB por blobs que ningun HEAD referencia; y el commit que borro
  el repo entero (72643d9df) demuestra que un git add -A mal filtrado llega a main sin freno.
Recomendacion: no reescribir historia ahora (rompe los 6 tags). Documentar el techo y, si el tamano
  molesta, un git filter-repo planificado con ventana de freeze. Los 4 commits gigantes estan en
  develop, no en main: verificar que el merge a main no los reintroduzca.
```

```
[P2] Ramas huerfanas: 29 ramas locales cuyo PR ya esta cerrado o mergeado, 2 backup sin PR, 6 remotas muertas
Evidencia: cruce git branch x gh pr list --state all:
             locales con PR closed/merged: 29 (26 dependabot + release-plz-2026-10-20 + ...)
             locales sin PR alguno: backup/pre-split-f993, backup/pre-trailer-strip
             remotas con PR closed: dependabot/cargo/develop/rust-patch-94aa0f35c9,
               dependabot/npm_and_yarn/feature-freez/desktop/{undici-8.12.3,vite-7.3.7},
               release-plz-2026-10-20T08-17-56Z, release-plz-2026-11-18T03-12-19Z
           Ademas: 9 commits en develop local sin pushear (git log origin/develop..develop)
           Y el arbol tiene 1 untracked: web/ (2 PNG, 0.2 MB)
Por que importa: 38 ramas locales para un repo de 1 persona + bots es ruido puro; las 9 commits
  sin pushear son trabajo real que se pierde si el disco falla durante la pausa.
Recomendacion: git push origin develop (los 9 commits) antes de pausar; luego borrar las 29
  locales con PR cerrado y las 6 remotas muertas; decidir si web/ se commitea o se borra.
```

```
[P2] HEAVY Certification en main lleva 3 corridas consecutivas en rojo, por causas de infraestructura
Evidencia: gh run list --branch main → 2026-12-01T18:32:46Z failure · 2026-11-30T18:13:05Z failure ·
             2026-11-30T10:58:24Z failure (workflow certification.yml)
           gh run view 46716008043 → jobs en failure: "Certification: mutation_test (cargo-mutants)"
             (step "Set up job"), "Certification: other_heavy" (step "Verify required benchmark
             datasets (TBH-01)"), "High density", "Light benchmarks"
Por que importa: el tier de certificacion que segun el runbook debe preceder a un release esta
  permanentemente rojo, asi que su senal ya no distingue fallo real de fallo conocido.
Recomendacion: no es gate de este release (no es Fast Gate), pero si hay que saber que su rojo es
  esperado: datasets TBH-01 no versionados + setup de cargo-mutants. Documentarlo o arreglarlo, no
  ambos.
```

## Lo que esta bien (no tocar)

- **Tags y releases perfectamente sincronizados.** 6 tags (`v0.5.0`…`v0.9.0`), todos anotados, todos ancestros de `origin/main` (`git merge-base --is-ancestor` = 0 en los 6), y **cero** tags sin release ni releases sin tag. `git_tag_name = "v{{ version }}"` en `release-plz.toml` funciona.
- **Versiones arbol/publicado en sync total**: repo `0.9.0` ↔ crates.io `vantadb 0.9.0` ↔ PyPI `vantadb-py 0.9.0` ↔ npm `vantadb 0.9.0` ↔ npm `vantadb-node 0.9.0`. Ningun drift.
- **Credenciales de registro presentes**: `CARGO_REGISTRY_TOKEN`, `PYPI_TOKEN`, `TEST_PYPI_TOKEN`, `NPM_TOKEN`, `RELEASE_PLZ_TOKEN` los cinco configurados.
- **`vanta-memory` correctamente bloqueado en vez de publicado a medias**: `release = false` con la razon escrita (bootstrap de Trusted Publishing, `docs/dev/tasks/DIST-01.md`), y crates.io confirma que no existe. Es una decision documentada, no un olvido.
- **`.gitignore` maduro**: `**/target/`, `*.pdb`, `vanta-server-rc*.exe`; `git ls-files` confirma que ninguno esta trackeado.
- **`release-plz.toml` con semver_check razonado**, no copiado: explica por que no duplica el job de CI y que pasaria si se desactiva. `git fsck` no reporta corrupcion (solo dangling objects normales).
- **Sin secretos trackeados**: solo `.env.tokens.example`.

## Numeros del repo

| Metrica | Valor |
|---|---|
| Ramas locales / remotas | 38 / 14 (+HEAD) |
| Ramas locales con PR cerrado o mergeado | 29 · sin PR alguno: 2 (`backup/*`) |
| Ramas remotas muertas | 6 |
| Tags | 6 (`v0.5.0`, `v0.6.0`, `v0.6.1`, `v0.7.0`, `v0.8.0`, `v0.9.0`) |
| Releases en GitHub | 6 — 1:1 con los tags |
| Commits alcanzables | 9 175 |
| `develop` por delante de `main` | **1 169** · `main` por delante de `develop`: **1** |
| Commits locales sin pushear | 9 |
| Tamano del repo | pack 440.51 MiB / 125 436 objetos · GitHub ~199 MB |
| Ficheros trackeados | 2 590 · `docs/dev/`: 921 ficheros / 19.5 MB |
| Crates del workspace | 8, todos en `0.9.0` |
| Crates publicables en crates.io | 2 (`vantadb` publicado · `vanta-memory` en hold) |
| Paquetes publicados y al dia | crates.io `vantadb` 0.9.0 · PyPI `vantadb-py` 0.9.0 · npm `vantadb` 0.9.0 · npm `vantadb-node` 0.9.0 |
| PRs abiertas | 6 — todas Dependabot |
| Alertas Dependabot abiertas | 26 (4 high · 18 medium · 4 low) |
| Workflows | 21 |
| Commits por tipo desde `v0.9.0` | docs 592 · fix 284 · chore 80 · feat 73 · ci 51 · test 35 · perf 24 |
| Working tree | limpio salvo `web/` untracked (2 PNG, 0.2 MB) |

**Datos que no pude obtener:** el contenido real de los secrets (solo confirme que existen, no que sean validos); el estado de los 26 advisories mas alla de severidad y paquete; y no ejecute `cargo metadata` con resolucion de features ni `semver-checks` (prohibido compilar), asi que el veredicto de "sin breaking changes no intencionados" queda pendiente de CI.

---

# A2 - README y documentos de entrada

```
[P0] El quickstart MCP del README entrega un comando que la CLI rechaza
Evidencia: README.md:53 claude mcp add vantadb -- vanta-cli mcp --profile brain; README.md:56
  identico para OpenCode; README.md:62-69 el JSON con args: ["mcp","--profile","brain"]. En
  src/cli.rs:410-433 mcp es un grupo de subcomandos cuya unica variante es init; el lanzador real
  es Server { --http | --mcp | --port | --host | --require-auth | --allow-insecure | --dashboard-dir }
  (src/cli.rs:348-378), sin --profile. rg -n "profile" src\cli.rs devuelve solo :423-425 (el flag
  de mcp init). El lanzador canonico esta en docs/api/MCP.md:30: vanta-cli server --mcp --db ~/.vantadb.
Por que importa: es la primera instruccion tras el pitch; en las cuatro filas de IDE el cliente MCP
  arranca un proceso que muere al parsear, y el usuario concluye que VantaDB no funciona.
Recomendacion: reemplazar las 4 filas y el snippet por vanta-cli server --mcp --db <ruta absoluta>
  + VANTADB_MCP_PROFILE=brain (env), o por vanta-cli mcp init --client <x>. Anadir un gate que
  parsee cada linea vanta-cli … de los fenced blocks contra el arbol de clap.
```

```
[P0] vanta-cli mcp init escribe un argv que la propia CLI no puede parsear
Evidencia: src/cli_handlers/mcp_init.rs:272 emite "args": ["server","--mcp","--profile", profile];
  los tests solo afirman la forma del JSON, con el mismo literal (mcp_init.rs:571,595,617,633,649,661),
  nunca que el argv parsee. Server no tiene --profile y Cli (src/cli.rs:13-42) no define
  ignore_errors ni subcomandos externos.
Por que importa: la ruta "GTM-03 / 30 segundos" que el README promete genera una config que no
  arranca; y el snippet manual del README repite el mismo argv invalido, asi que doc y generador se
  equivocan juntos y ningun test lo nota.
Recomendacion: decidir el contrato —o server --profile existe, o mcp init emite solo --mcp +
  env.VANTADB_MCP_PROFILE—, corregir codigo + tests, y alinear README/README_ES/MCP.md en el mismo
  commit. Verificacion hecha estaticamente: no hay binario construido en target/ para confirmarlo
  ejecutando.
```

```
[P0] El perfil recomendado (brain) exige una version que no esta publicada
Evidencia: docs/api/MCP.md:21,351 y src/cli_handlers/mcp_init.rs:153 ("requires vanta-cli >= 0.10.0").
  Registros: PyPI vantadb-py ultima 0.9.0 (wheels cp311-abi3), npm vantadb 0.9.0, crates.io
  vantadb 0.9.0, Cargo.toml:841 version = "0.9.0", ultimo tag v0.9.0.
  git show v0.9.0:vantadb-mcp/src/config.rs | grep Brain → vacio: el perfil no existia en el
  binario publicado.
Por que importa: README vende L0→L3 (capture/dedup/scenes/persona/dream) como disponible hoy, pero
  quien instale con el one-liner obtiene la superficie legacy; la feature diferenciadora es
  inalcanzable hasta 0.10.0.
Recomendacion: hasta el release, mostrar VANTADB_MCP_PROFILE=agent (o full) y una nota
  "brain requires >=0.10.0"; cambiar tras publicar.
```

```
[P1] El unico snippet Python "ejecutable" falla en el paso 5
Evidencia: README.md:152-156 y README_ES.md:153-157: db.search_batch("agent/main", queries=[...], top_k=5).
  La firma real es search_batch(self, vectors: list[Any], top_k: int = 10)
  (vantadb-python/vantadb_py/vantadb_py.pyi:251-253; vantadb-python/src/lib.rs:2129), sin namespace
  y devolviendo list[list[tuple[int,float]]] (ids u128), no hits con key/score.
Por que importa: el "5-Minute Quickstart" es la prueba de que el producto funciona; un TypeError en
  el paso 5 contradice todo el resto del documento.
Recomendacion: db.search_batch(vectors=[[...],[...]], top_k=5) — o eliminar el paso, porque la API
  devuelve node ids y el snippet lo imprime como si fueran resultados.
```

```
[P1] README recomienda GraphRAG en el rango 50k-500k y 14 lineas despues lo declara Frozen
Evidencia: README.md:283 "50,000 – 500,000 fragments → VantaDB with GraphRAG + L2/L3 Consolidation";
  README.md:297 "Lab … GraphRAG exposure … Frozen".
Por que importa: la recomendacion de talla es el criterio con el que un usuario decide adoptar el
  motor, y nombra un mecanismo que el propio documento excluye del producto.
Recomendacion: dejar solo "L2/L3 Consolidation" o anotar "(GraphRAG: Lab, frozen — no disponible
  hasta 1.0)".
```

```
[P1] El CHANGELOG de la release en preparacion trae 3 BREAKING sin seccion de migracion, y el bump
     de version no existe
Evidencia: CHANGELOG.md:14 [Unreleased], :28 dimension de vector validada (Error::DimensionMismatch),
  :29 score Euclidean cambia de -d² a -d bajo flat_threshold, :30 fallo de embedding pasa de 0 hits
  a error; Cargo.toml:841 sigue 0.9.0; docs/api/MCP.md:11 "Current MCP implementation version: 0.9.0"
  mientras el mismo doc documenta comportamiento >=0.10.0 (:21,:298,:350,:473).
Por que importa: el cambio de escala del score reordena resultados en silencio para quien filtre por
  score; sin bloque de migracion el usuario 0.9→0.10 no tiene forma de saberlo, y el header de MCP.md
  ya miente sobre la version.
Recomendacion: ### Migration (0.9 → 0.10) con los tres puntos (incluido "re-medi tus umbrales de
  score"), bump de version por release-plz, y actualizar el header de MCP.md en el mismo PR.
```

```
[P2] El snippet JSON compartido usa la clave equivocada para OpenCode
Evidencia: README.md:59 anuncia el bloque como "Cursor / Windsurf / OpenCode" con "mcpServers";
  src/cli_handlers/mcp_init.rs:253-257 usa "mcp" para opencode y "mcpServers" para el resto.
  opencode mcp add existe y es la via correcta.
Por que importa: pegar mcpServers en opencode.json no produce error: simplemente no registra nada y
  el agente no ve la herramienta.
Recomendacion: partir el bloque en dos (Cursor/Windsurf → mcpServers; OpenCode → mcp), tal como ya
  hace mcp init.
```

```
[P2] .github/SECURITY.md tiene 2 enlaces relativos que dan 404 en GitHub
Evidencia: .github/SECURITY.md:27 enlaza docs/user/operations/SECURITY.md y
  docs/user/operations/security/KEY_RUNBOOK.md. Ambos existen en la raiz (Test-Path → True) pero no
  bajo .github/, y GitHub resuelve relativo a la ubicacion del fichero.
Por que importa: el documento al que el README manda "Report a vulnerability" no puede llegar al
  runbook de claves ni al threat model.
Recomendacion: prefijar ../docs/... (o usar rutas absolutas de repo).
```

```
[P2] "pre-compiled wheels for Windows, macOS, and Linux" omite que macOS es solo arm64
Evidencia: ficheros de la 0.9.0 en PyPI: win_amd64, macosx_11_0_arm64, manylinux_2_28_x86_64,
  manylinux_2_28_aarch64. No hay wheel macosx_*_x86_64.
Por que importa: un Mac Intel sigue el paso 1 y cae a build desde fuente sin que el README lo
  advierta (y sin toolchain C/C++ la build falla).
Recomendacion: "Windows x64, macOS (Apple Silicon), Linux x64/aarch64" + linea "Intel macOS: build
  desde fuente (pip install -e ./vantadb-python + maturin)".
```

## Lo que esta bien (no tocar)

- **Cero enlaces relativos rotos** en `README.md`, `README_ES.md`, `docs/user/QUICKSTART.md`, `FAQ.md`, `CONTRIBUTING.md`, `docs/user/index.md`, `docs/api/index.md`. Todos los assets citados (banner, demo.mp4, poster, gif, transcript, notebook Colab, svg de SIFT) existen.
- **Cifras de benchmarks cuadran** contra la fuente, dos muestras verificadas y una tercera de regalo: `0.65 ms p50 / 243.9 docs/s` → `docs/user/operations/BENCHMARKS.md:1661-1662`; `recall_all@5 = 0.8872` → `evals/results/longmemeval_ablation_all_fixed.json:111`; `1.2 / 6.1 ms`, `4.88x`, `0.9560 / 0.9980` → `BENCHMARKS.md:28-36`. La cabecera de la tabla comparativa ("v0.9.0+") es coherente con lo publicado.
- **Versiones coherentes con los registros**: `vantadb = "0.9"`, `pip install vantadb-py`, badges Rust 1.95.0/Python 3.11+ = `Cargo.toml:843` y `pyproject.toml:13`. Los cuatro nombres canonicos (crate/PyPI/npm/repo) estan explicados sin ambiguedad.
- **`docs/user/QUICKSTART.md` §0-§5 es ejecutable hoy**: no usa `brain`, fija `vantadb-py==0.9.0`, advierte de TestPyPI atrasado (0.6.1) y del code page de PowerShell. Es el mejor documento de entrada del repo.
- **Product Boundary y Freeze List cuadran con el instalador**: el wizard marca `proxy` y `desktop` como `frozen` y lo dice en voz alta (`scripts/setup-embeddings.ps1:423-431`), igual que `README.md:296-297`.
- **Los ejemplos de integraciones son reales**: `mem0_integration.py`, `semantic_kernel_memory.py`, `dspy_retriever.py` existen, tienen `__main__`, y las clases/kwargs del README coinciden.
- **La honestidad del README** (tabla "When to Use / When Not To", disposiciones de skip por competidor, retractacion publica del A/B de prefetch en el CHANGELOG) es el activo del documento. No la suavices.

## Los 3 arreglos de mayor impacto

1. **Cerrar el contrato del lanzador MCP de punta a punta**: corregir `mcp_init.rs:272`, corregir las 4 filas + snippet de ambos READMEs, y meter un gate que parsee los comandos `vanta-cli` de los fenced blocks. Sin esto, el 100 % del onboarding por IDE esta roto y los tests lo certifican como correcto.
2. **Degradar `brain` de "disponible" a "requiere 0.10.0"** en README/README_ES mientras 0.9.0 sea lo publicado.
3. **Arreglar en un solo barrido los dos snippets que un usuario copia tal cual**: `search_batch` y la fila GraphRAG. Son 6 lineas de diff.

## No verificado

- No pude confirmar por ejecucion que clap rechace `--profile` ni que `search_batch` lance `TypeError`: no hay binario en `target/` y no compilo. Ambas conclusiones son estaticas a partir de `src/cli.rs` y del `.pyi`, que son concluyentes.
- `docs/index.md` declara **988 documentos** y `llms.txt` **593 paginas + 395 task files**, pero hay **1 040 `.md`** bajo `docs/`. Esos 52 de diferencia no los pude explicar sin ejecutar `gen-index.mjs` (que escribe), asi que no lo cuento como hallazgo.

---

# A3 - Arbol `docs/` completo

```
[P0] El gate de estructura es verde porque el presupuesto se subio a 40, no porque este limpio
Evidencia: .github/workflows/docs-gates.yml:479  node scripts/docs/check-structure.mjs --budget=40
           ejecucion local con default → files scanned 1040 / empty sections 8 / orphan prose 15 /
           bad headings 15 → OVER BUDGET: 35 damaged files > 0 (38 defects) → EXIT=1
Por que importa: el gate no puede fallar; 38 defectos quedan por debajo del techo y cualquier
           regresion futura entra en verde.
Recomendacion: bajar --budget a 0 tras arreglar los 38. Si se aceptan defectos, cada uno necesita
           entrada explicita, no un numero global.
```

```
[P0] La regla malformed-heading es un generador de falsos positivos (issue refs #N leidos como headings)
Evidencia: docs/dev/extraccion/meilisearch/MEILISEARCH.md:784-787
           #6665 anade que una tarea de mantenimiento... / #6696/#6717/#6691 refuerzan D:
           check-structure las marca malformed-heading. Igual en LANCEDB.md:455, GRAPHRAG.md:536,
           DIFY.md:439, FAISS.md:529, COGNEE.md:612, AUTOGEN.md:513, LANGGRAPH.md:367, GRAPHIFY.md:344.
Por que importa: 15 de 15 "bad headings" son prosa que cita issues de GitHub, no headings. El gate
           entrena al operador a ignorarlo, que es como muere un gate.
Recomendacion: exigir espacio tras # (/^#{1,6}\s/) antes de clasificar como heading.
```

```
[P0] Mojibake en docs/index.md: la portada de la documentacion (526 KB, versionada, generada) esta corrupta
Evidencia: docs/index.md contiene WalArchiver::archive_segment ?" colisiA3n de timestamps,
           DiseA�o: cadena, DISEA`O, cero cA3digo, EP-13: Dev mode bypassa toda autenticaciA3n
           Deteccion: 31 ficheros .md con U+FFFD o doble-codificacion; peores
           docs/dev/avance/activo/desktop.md (30 chars) y docs/dev/avance/activo/bindings.md (2)
Por que importa: el indice es la entrada al arbol y duele en cada release; ademas es generado, asi
           que la corrupcion es reproducible, no historica.
Recomendacion: corregir la codificacion en la fuente antes de regenerar; anadir un assert de U+FFFD
           a gen-index.mjs para que no vuelva a publicarse.
```

```
[P1] 15 ficheros de docs/dev/tasks/closed/ tienen doble frontmatter, el segundo truncado a --
Evidencia: docs/dev/tasks/closed/AST-002.md
             L1-4  --- title/kind ---
             L6    --            ← apertura truncada, no cierra
             L7-10 status/title/kind/description
           Igual en AST-003, AST-004, AUD-012, AUD-013, AUD-014, AUD-042, AUDREP-03, AUDREP-08,
           AUDREP-13, BLOG-CTA, C2S6, CI-03, D1b, D4b.
           git log -1 -- docs/dev/tasks/closed/AST-002.md → 2026-11-26
           feat(harness): repo-integrity - un commit que borra el repo deja de pasar invisible
Por que importa: check-docs.mjs reporta GATING: all clear — el gate que existe para validar
           frontmatter no ve esto. Dano de hace 5 dias, no legado.
Recomendacion: regenerar esos 15 frontmatter y anadir a check-docs la regla "un solo bloque ---".
```

```
[P1] El ejemplo de inicio de docs/user/guide/getting-started.md no se ejecuta: dos errores, el gate ve uno
Evidencia: docs/user/guide/getting-started.md:42
             client = vantadb.Client.open("./agent_memory.vanta")
           Client es #[pyclass] en vantadb-python/src/lib.rs:104 sin open. No hay open en el
           pyi (vantadb-python/vantadb/__init__.pyi) ni en el wrapper (vantadb/__init__.py).
           La entrada real es open_vantadb(...) (lib.rs:152) o Client.new(db_path, ...) (lib.rs:781).
           El ejemplo sigue: client.memory.put(key=..., text=..., metadata=...) — put
           (lib.rs:1153) es (namespace, key, payload, metadata=None, ...): no hay kwarg text y
           namespace es obligatorio.
           check-doc-examples: DOCUMENTED BUT NOT EXISTENT (1, budget 1) — captura el .open,
           no el .put.
Por que importa: es la primera pagina que copia un usuario nuevo; falla en la linea 1 con
           AttributeError y en la 3 con TypeError.
Recomendacion: reescribir el ejemplo contra la firma real y bajar el budget de 1 a 0.
```

```
[P1] El arbol esta en 0.9.0, no en 0.10.0 — y COMPATIBILITY.md va un MINOR por detras
Evidencia: Cargo.toml:841 version = "0.9.0" (workspace.package) · git tag --sort=-v:refname →
           v0.9.0 · git describe --tags → v0.9.0-1190-g0ea12c732 · HEAD 2026-12-01
           docs/api/COMPATIBILITY.md: "Pre-release deltas (vs published 0.8.0)" y
           "to ship in the next MINOR (0.9.0, under 0.x rules)" — 0.9.0 ya esta taggeado.
           docs/dev/FASE-A.md:80 afirma docs/CHANGELOG.md "alineado a v0.10.0" — no existe tal version.
           Lineas citadas muertas: COMPATIBILITY.md dice Query.limit/Query.offset en
           src/query.rs:122,126 → reales 141 y 145; LogicalOperator::Offset en :490 → L490 es },.
Por que importa: COMPATIBILITY.md es el documento de contrato publico y su propio criterio R-2
           (coherencia de version) esta violado por su propio contenido.
Recomendacion: reescribir la seccion de deltas para 0.9.0→HEAD, corregir las referencias de linea
           a simbolo (nombre, no numero) y regenerar la matriz.
```

```
[P1] 16,5 MB de estado de editor Obsidian versionados en git, incluidos packs de iconos .zip
Evidencia: git ls-files docs/.obsidian → 27 ficheros
           docs/.obsidian/icons/font-awesome-brands.zip, icon-brew.zip, lucide-icons.zip
           Get-ChildItem docs/.obsidian -Recurse -File | Measure Length -Sum → 16 593 829 bytes
Por que importa: basura binaria en el repo que engorda cada clone y que ningun consumidor de la
           documentacion necesita; .obsidian/app.json, workspace.json son preferencias personales.
Recomendacion: git rm -r --cached docs/.obsidian + anadir a .gitignore. Si se quiere la config
           compartida, versionar solo app.json y community-plugins.json.
```

```
[P2] docs/wiki/ es una tercera capa de documentacion que duplica docs/api/ y docs/user/
Evidencia: 38 .md (docs/wiki/api/{rust,python,node,typescript,wasm,http,mcp}.md, docs/wiki/modules/*.md)
           Duplicados exactos de basename: mcp.md ↔ docs/api/MCP.md, proxy.md ↔ docs/api/PROXY.md,
           faq.md, troubleshooting.md x3, architecture.md x2 (check-docs: duplicateBasenames=20 groups)
           docs/wiki/index.md lo admite: "capa de navegacion editorial... no sustituye a los documentos
           normativos" y "Los ejemplos de codigo... no se han ejecutado en esta sesion"
Por que importa: tres descripciones del mismo contrato, una de ellas explicitamente no verificada;
           la que se desincronice primero sera la que encuentre el usuario.
Recomendacion: decidir dueno. O wiki es la capa de navegacion y no repite firmas, o se elimina y sus
           enlaces apuntan a api/user.
```

```
[P2] docs/CHANGELOG.md es citado por el runbook de release pero vive en la raiz
Evidencia: Test-Path docs/CHANGELOG.md → False. El changelog real es ./CHANGELOG.md (239 KB,
           release-plz.toml:49 changelog_path = "CHANGELOG.md")
           docs/dev/workflow/PUBLISH.md:409 lo cita como fichero que toca release-plz:
           "docs/CHANGELOG.md (single vantadb changelog)"
           Tambien en docs/dev/FASE-A.md:80 y docs/dev/plans/backlog-release-v0.10.0.md:63
Por que importa: check-links reporta 0 rotos porque la ruta va entre backticks (no es un enlace
           markdown) — el gate es ciego a referencias en code-span, justo donde viven las rutas.
Recomendacion: corregir a CHANGELOG.md y hacer que check-links valide rutas de repo en code-span
           bajo docs/dev/workflow/.
```

```
[P2] docs/user/discord/todo.md: notas operativas personales dentro de la documentacion de producto
Evidencia: docs/user/discord/todo.md:1-25 — title: Pending Tasks - VantaDB Discord,
           description: "URL: https://dash.carl.gg/", checklist de Carl-bot ("Log in with Discord,
           select VantaDB Community"), emojis corruptos (## ?? Critical)
           Versionado: git ls-files docs/user/discord/todo.md → 1
Por que importa: es un TODO de administracion de comunidad, no documentacion de usuario; y su
           description es una URL, no una descripcion.
Recomendacion: mover fuera de docs/ (a docs/dev/ o al tracker) o borrar.
```

```
[P2] Cuatro secciones existen pero no tienen documentacion
Evidencia: docs/_schema → 0 .md (1 .json, 1 .txt) · docs/diagrams → 0 .md (1 .excalidraw)
           docs/plans → 0 .md (2 .json) · docs/dev/metrics → 0 · docs/dev/research → 0
           En contraste: docs/specs → 3 .md, docs/dev/graphrag|references|wasm → 1 .md cada una
Por que importa: directorios de un solo fichero o vacios crean la ilusion de secciones que no
           existen y dispersan la navegacion.
Recomendacion: colapsar los de 1 fichero en su padre; borrar metrics/ y research/ hasta que haya
           contenido.
```

```
[P2] El historial de tareas cerradas domina el arbol: 395 de 1040 documentos (38%)
Evidencia: docs/dev/tasks → 395 .md (closed 159, complete 2, resto en la raiz de tasks)
           docs/dev/extraccion → 166 · architecture → 88 · avance → 67 · plans → 61 · reviews → 55
           159 ficheros de tasks/closed tocados en los ultimos 30 dias
Por que importa: la documentacion de producto (docs/api 32 + docs/user 62 = 94) es el 9% del
           arbol; el 90% es log de ejecucion. Un lector nuevo no distingue la spec del acta.
Recomendacion: archivar tasks/closed fuera de docs/ (o a git history) y dejar en docs/ solo lo
           normativo + lo vivo.
```

```
[P2] 636 ficheros con claves de frontmatter no reconocidas por el schema
Evidencia: check-docs → unknownKeys=636 files; ejemplos: docs/api/STORAGE_FORMATS.md (created),
           docs/dev/Backlog.md (verified_by), docs/dev/architecture/ADVANCED_TOKENIZER.md
           (type, last_reviewed), EXPERIMENTAL_GOVERNANCE_DESIGN.md (implemented, links)
Por que importa: el schema no se aplica; claves como last_reviewed existen pero nadie las lee,
           asi que no hay senal de frescura.
Recomendacion: o se promueven a canonicas en _schema y se usan en un gate de staleness, o se
           renombran a x-* y check-docs pasa a gating.
```

## Lo que esta bien

- **`check-docs.mjs` no falla**: 1040 docs escaneados, GATING all clear, **0 huerfanos** de 925 en scope. El grafo de enlaces esta sano.
- **`check-links.mjs`**: 3844 enlaces internos, **0 rotos** en markdown. El hallazgo historico FIND-700 (42 rotos) esta cerrado de verdad, no silenciado.
- **`verify-surface-manifest.mjs`**: `OK [DOC-10]: SURFACE_MANIFEST.md is 100% reconciled with public registry releases`.
- **`check-encryption-claim.mjs`**: la doc describe la capacidad real (cifrado wired, no aspiracional).
- **`docs/api/COMPATIBILITY.md`** es de calidad alta en forma: matriz superficie x enforcement, gaps declarados en vez de omitidos, criterios de salida de 1.0 verificables. Su problema es estar un release atras, no el diseno.
- **`docs/api/SURFACE_MANIFEST.md` + `VERSIONING.md` + `DEPRECATIONS.md`** dan al contrato publico un mecanismo real, no una promesa.
- **`docs/user/operations/`**: 22 documentos operativos con runbooks (BACKUP_RESTORE, DISASTER_RECOVERY, DURABILITY_GUARANTEES, KEY_RUNBOOK). Cobertura de operacion inusualmente buena.

## Numeros

| Metrica | Valor |
|---|---|
| Documentos `.md` en `docs/` | **1040** (988 non-archived) |
| `docs/dev/` | 902 (87% del arbol) |
| `docs/user/` | 62 |
| `docs/wiki/` | 38 |
| `docs/api/` | 32 |
| `docs/specs/` | 3 |
| raiz `docs/` | 3 (`index.md` 526 KB generado) |
| `_schema` / `diagrams` / `plans` | 0 / 0 / 0 `.md` |
| **Huerfanos** | **0 / 925** |
| **Enlaces rotos (markdown)** | **0** |
| Enlaces internos verificados | 3844 |
| Enlaces externos (skip) | 2295 |
| Wikilinks restantes | 1 (budget 20) |
| Basenames duplicados | 20 grupos (`readme.md` x54, `backlog.md` x46, `index.md` x9) |
| Frontmatter con claves desconocidas | 636 ficheros |
| Descripciones faltantes | 33 |
| Ficheros con mojibake | 31 |
| Gates que fallan | 1 (`check-structure`, exit 1, over budget) |
| Gates verdes por presupuesto elevado | 2 (`check-structure --budget=40`, `check-doc-examples` budget 1) |

**Ratio de senal**: 8 gates mecanicos existen y 6 son verdes legitimamente. Los 2 que importan mas (estructura y ejemplos ejecutables) estan verdes por techo, no por correccion — el mismo patron que tumbo el release 0.9.0 segun el post-mortem.

**No auditado:** `docs/dev/` documento a documento (902 ficheros) y los 2295 enlaces externos.

---

# A4 - `docs/dev/`: tareas, planes, avances, reviews

## Veredicto: CAMBIOS REQUERIDOS

Los tres gates de lectura **pasan** (`harness 12/12`, `CLOSURE OK`, `gen-index exit 0`) mientras el arbol tiene 47 task files que se contradicen a si mismos y 115 que incumplen H-04. **El gate verde no es evidencia de salud aqui.**

```
[P1] 47 task files dicen active en frontmatter y COMPLETED en el cuerpo
Evidencia: docs/dev/tasks/FIND-935.md:4 → status: active; :13 → COMPLETED (2026-12-01) - commit 2df5bbae9.
  El commit existe (git cat-file -e 2df5bbae9 → rc=0). Igual en
  FIND-920,921,924,925,927,928,929,932,934,936,937,938,939,906,914,919,922,923,930,931 (todos
  2026-12-01), FIND-121,290,343,496,507,586,707,713,721,724,739,757,775,777,779,804,806,822,829,
  EGO-07, F0-2-binary-repin, F0-4-version-bump, FIND-152.
Por que importa: la parte legible por maquina dice lo contrario que la legible por humano, asi que
  cualquier router de olas o campaign_get_next_task re-despacha 47 tareas ya cerradas.
Recomendacion: voltear el frontmatter de los 47 a completed; anadir a check-harness-contract.mjs una
  regla que falle si status: y **Estado:** discrepan.
```

```
[P1] El gate de cierre ve 115 task files fuera de H-04 y aun asi imprime CLOSURE OK
Evidencia: pwsh dev-tools/check-closure.ps1 -All →
  WARN  19 task file(s) with non-canonical '**Estado:**' + 96 without the field - inherited from
  before 2026-11-26 (15 distinct forms). seguido de CLOSURE OK (whole tree).
Por que importa: un gate que detecta el defecto y no puede fallar por el no es un gate — 115 ficheros
  incumplen el contrato canonico y el semaforo es verde.
Recomendacion: o se convierte en FAIL con un baseline explicito y congelado (estado-baseline.txt), o
  se borra el WARN porque hoy solo decora.
```

```
[P1] 165 de 395 task files no tienen status: en el frontmatter (119 sin frontmatter alguno)
Evidencia: parseo de los 395 ficheros de docs/dev/tasks/ → 230 con status:, 165 sin; 119 de esos 165
  ni siquiera abren ---. El unico fichero reciente con frontmatter sin status es FIND-233.md.
Por que importa: el censo de "230 task files" que circula cuenta solo los que tienen status:, y el
  arbol real es un 72 % mas grande; 165 fichas son inalcanzables por cualquier consulta de estado.
Recomendacion: normalizar el frontmatter de los 165 antes de cualquier barrido automatizado.
```

```
[P1] 27 task files en curso no existen en el Backlog ni en ningun plan
Evidencia: DECISIONES-2026-11-27, EGO-07, F0-2-binary-repin, F0-3-publication-hygiene, FIND-343,
  FIND-496, FIND-507, FIND-730, FIND-822, FIND-829, FIND-910, FIND-920, FIND-922, FIND-923, FIND-924,
  FIND-925, FIND-927, FIND-928, FIND-930, FIND-931, FIND-934, FIND-935, FIND-936, FIND-939,
  LOTE-evals, LOTE-gates, LOTE-seguridad — ninguna aparece en docs/dev/Backlog.md ni en
  2026-11-26-batch-parciales-y-nuevas.md ni en 2026-11-23-release-v0.10.0-gates.md.
Por que importa: es estado de ejecucion sin registro; si el harness se reinicia, esas 27 lane son
  invisibles a /pipeline y a /status.
Recomendacion: darles fila en el Backlog (o marcarlas cerradas).
```

```
[P2] El Backlog declara 279 filas abiertas y sus tablas contienen 244 IDs distintos
Evidencia: docs/dev/Backlog.md:14 → recalculado el 2026-11-27 contra HEAD: 279 filas; censo de las
  tablas del mismo fichero → 256 filas de datos, 244 IDs unicos.
Recomendacion: re-censar con el patron [A-Z][A-Z0-9]*-[A-Z0-9]+ que el propio fichero documenta.
```

```
[P2] progreso/SKILL.md apunta a un arbol que no existe
Evidencia: .opencode/skills/progreso/SKILL.md:10 → since 2026-08-23 the canonical tree is docs/avance;
  Test-Path docs/avance → False. El arbol real es docs/dev/avance/ (67 md).
Por que importa: es la skill que cierra tareas; un agente que la obedezca escribe en una ruta
  inexistente y el cierre se pierde silenciosamente.
Recomendacion: corregir la linea 10 y las 2 referencias; mismo arreglo en task-system/memory/lessons.md:1
  y decisions.md:1.
```

```
[P2] 45 task files cerrados no tienen ninguna seccion de verificacion
Evidencia: de los 157 con status: completed, 45 carecen de cualquier encabezado
  Verificacion|Verification|Cierre|Evidence y de Medicion:; 14 no tienen ni verificacion ni review.
  Muestra: AUDIT-01..06, DAUD-LIMPI, DESKTOP-24, DESKTOP-42, DESKTOP-45, DOC-SYNC-01, FIND-655.
Recomendacion: o se re-verifican contra HEAD o se degradan a status: unverified.
```

```
[P2] 296 de 395 task files no mencionan la premisa y 178 no mencionan medicion
Evidencia: grep case-insensitive de premisa y de medici[oó]n|medido|medida sobre el cuerpo de los 395.
  Los ficheros nuevos si cumplen (FIND-935 §"La premisa…", FIND-937 §"2. La premisa, re-medida"),
  asi que es deuda heredada, no del contrato §7.
Recomendacion: aplicar H-07/H-02 solo a ficheros nuevos (ya se hace) y declarar el corpus anterior
  como exento por fecha en un fichero de baseline.
```

```
[P2] Las reviews no tienen veredicto legible por maquina
Evidencia: docs/dev/reviews/ → 41 md. Formatos incompatibles: 2026-11-26-harness-hardening.md:11
  **Veredicto: CAMBIOS REQUERIDOS.** (y otra en :751), 2026-10-20-auditoria-profunda-v0.9.0.md con
  Veredicto como seccion, review-full-multiagente-20261126.md, audit-subagent-s*.md (7 ficheros),
  validacion-v0100-20261120.md, PLAN-ACCION-UNIFICADO.md sin ninguno.
Recomendacion: campo veredicto: en el frontmatter (approve|changes-required|blocked) y que INDEX.md
  lo agregue.
```

```
[P2] Commit citado como evidencia que no resuelve
Evidencia: de 47 hashes citados en backticks bajo docs/dev/tasks/, 46 resuelven con git cat-file -e;
  a840490 no.
Recomendacion: localizar el commit real (probablemente truncado a 7 caracteres de otro) y corregir.
```

```
[P2] Dos fichas son cascaras
Evidencia: docs/dev/tasks/ERR-047.md (925 B, 11 lineas) y ERR-048.md (425 B, 10 lineas), ambas sin
  status: ni **Estado:** ni premisa.
Recomendacion: completarlas o borrarlas.
```

## Lo que esta bien

- **Los tres gates corren y pasan**: `check-harness-contract.mjs` 12/12 (`commit-path`, `commit-authority`, `repo-integrity`, `plan-lote`, `medicion`, `reverify`, `premise`, `taskfile`, `wave-quotas`, `nextest-select`, `js-test-laxity`, `js-test-hasAssertions`); `check-closure.ps1 -All` → `CLOSURE OK`; `gen-index.mjs --check` → `exit=0` con 988 documentos.
- **La cadena de evidencia es real**: 46 de 47 hashes citados existen en git, y los recientes son commits legitimos con mensaje que nombra la fila.
- **No hay trabajo perdido sin commitear**: `git status --porcelain` → solo `?? web/`.
- **Los planes estan disciplinados**: 3 md vivos + 60 en `archive/`. Uno es `active`, dos son `superseded` y **se autodescalifican por escrito** — `2026-11-23-release-v0.10.0-gates.md:14` dice literalmente "Los estados de este fichero NO son fiables".
- **Ningun WIP esta abandonado**: de los 68 en curso, 32 son de <=2 dias y 36 de 3-7 dias; **cero superan 30 dias**.
- **El incidente de borrado esta cerrado, no barrido bajo la alfombra**: `290df23d0` borro 2365 ficheros y dejo `docs/dev/tasks` en 0; hoy hay 395 y el gate `repo-integrity` es uno de los 12 que corren.
- **La review de harness si se aplico**: `2026-11-26-harness-hardening.md:589-594` marca H-02..H-07 como aplicado y los 6 checks correspondientes estan verdes hoy.

## Numeros

| Metrica | Valor |
|---|---|
| Task files totales | **395** (230 con `status:`; 165 sin; 119 sin frontmatter) |
| Por frontmatter | completed 150 · complete 7 · active 41 · in-progress 26 · in_progress 1 · stable 4 · proposed 1 · ninguno 165 |
| Por cuerpo `**Estado:**` | 271 presentes (142 canonicos, 129 variantes) · 124 ausentes |
| Cerrados (frontmatter ∪ cuerpo) | **204** (157 + 47 que solo el cuerpo marca COMPLETED) |
| En curso | 68 frontmatter / 50 cuerpo — **0 con mas de 30 dias** |
| Planes | 3 md activos (1 `active`, 2 `superseded`) + 60 archivados |
| Reviews | 41 md + 2 `.json`/`.txt`; 0 con veredicto en frontmatter |
| Backlog | 244 IDs distintos, 256 filas de datos (cabecera declara 279) |
| Arbol de avance | 67 md en `docs/dev/avance/` |
| **Incoherencias** | 47 frontmatter↔cuerpo · 27 WIP sin registro · 115 fuera de H-04 · 45 cerrados sin verificacion · 3 rutas de skill rotas · 1 hash irresoluble · 2 cascaras |

## Falsos positivos que A4 descarto por su cuenta

1. **"`git cat-file` sobre los hashes → 0 de 50 existen".** `execSync` pasaba `${hash}^{commit}` por `cmd.exe`, que trata `^` como escape. Re-verificado con `git cat-file -e <hash>` directo → **46/47 existen**.
2. **"`docs/dev/tasks` tiene 63 planes / `docs/dev` tiene 1040 md".** `Get-ChildItem -Recurse` contaba `archive/` y `artifacts/`; los planes vivos son 3.
3. **"192 IDs de commit sin task file" / "40 WIP sin fila en Backlog".** El regex `[A-Z]+-[A-Z0-9]+` captura no-IDs (`P2-01`, `ADR-0057`, `HKDF-SHA256`, `JSON-RPC`, `B1-B3`, `L1-L5`), y los task files **se borran al cerrar** por diseno. El numero defendible son los **27** verificados uno a uno.
4. **"296 sin premisa"** (primera pasada daba 348): el regex exigia `^#{1,4}\s*Premisa` y los ficheros escriben `## La premisa: …` o `## 2. La premisa, re-medida`. Re-medido con grep amplio.
5. **"`.opencode/skills` tiene 4 skills, no 162"**: migracion documentada del 26-nov al catalogo global (`SKILLS-MANIFEST.md:3`); `~/.agents/skills/` tiene 337 dirs.
6. **"4 rutas absolutas `C:\Users` en `.opencode/`"**: dos eran `<you>`, dos `me` en ejemplos de shell; 3 reales viven en estado generado de un arbol `local-only` (C-01). **No es hallazgo.**

## Orden de ataque recomendado por A4

**P1-1 → P1-4 → P1-2 → P1-3**: los 47 frontmatter contradictorios son la causa raiz de los 27 huerfanos y del censo del Backlog inflado, asi que arreglarlos encoge los otros tres.

---

# A5 - Workflows y CI

`actionlint` 1.7.7 local: **no colgo** (completo <60 s, cero diagnosticos sobre `certification.yml`/`nightly.yml`). Sin cambios en el repo.

```
[P0] Tests Executed (guard) no es required en main — main mergea con cero tests
Evidencia: ruleset 16844590 (main, 19 contexts) no incluye Tests Executed (guard); 23692587
  (develop, 15) si. El mecanismo esta medido en run 46714624802 (develop, 2026-12-01 18:25Z):
  Clippy Lints = failure → Tests (Linux), Tests (Windows), Tests (macOS) = skipped; el guard fue el
  unico rojo. En main no hay guard, y Secret Scan (gitleaks + secretlint) no esta en ninguno de los
  dos rulesets: un secret-scan rojo apaga las tres suites, skipped cuenta Success, y los 19 required
  quedan verdes.
Por que importa: es exactamente el agujero FIND-787, cerrado en develop con ci-rust.yml:762-905 y
  abierto en la rama de release.
Recomendacion: anadir Tests Executed (guard) a 16844590 (el job ya corre en todo evento, if: always()).
```

```
[P0] MSRV, Experimental Crates y Miri son required y se saltan en todo PR de dependabot
Evidencia: run 46647869601 = PR #293 "bump the rust-patch group ... with 10 updates", conclusion success:
  | job                        | linea                | resultado |
  | MSRV Check (1.95.0)        | ci-rust.yml:1040     | skipped   |
  | Experimental Crates Check  | ci-rust.yml:1269     | skipped   |
  | Miri (UB Detection)        | ci-rust.yml:1452     | skipped   |
  por if: github.actor != 'dependabot[bot]'. El guard (:892) solo itera Tests (Linux|Windows|macOS).
Por que importa: un bump de dependencia es precisamente lo que rompe MSRV y lo que introduce UB; los
  tres gates required nunca midieron y el PR es mergeable. test ya perdio su actor-guard por esta
  razon (:618-622); miri, msrv y experimental-check no.
Recomendacion: quitar el guard de los tres (coste medido en ese mismo run: 1.8 + 3.5 + 11.5 min) y
  anadirlos al bucle de tests-guard.
```

```
[P0] HEAVY y NIGHTLY no arrancan en NINGUN pull_request
Evidencia: 26 runs startup_failure consecutivos (17-nov → 1-dic) en certification.yml y nightly.yml,
  todos los event=pull_request, incluido un PR humano (46027615826, rama test/find787-failpath).
  gh run view 46647869785 → "This run likely failed because of a workflow file issue"; jobs = 0.
  actionlint limpio en ambos ficheros. Unico rasgo compartido por los dos workflows: un job con
  uses: ./.github/workflows/ci-gate.yml Y if: (certification.yml:95-96, nightly.yml:100-101) — son
  los 2 unicos workflows del repo que llaman un reusable.
Por que importa: fuzz-pr (unico fuzzing pre-merge, certification.yml:1330) y agent-eval (contrato
  FIND-151: "regression = NO-GO", nightly.yml:105) nunca se ejecutan en un PR.
Recomendacion: sustituir el job uses: por .github/actions/ci-gate/action.yml (composite, soportado
  en pull_request) o inline del script gh api … check-runs; validar con un PR de prueba — no cerrar
  el hallazgo sin ver un pull_request verde.
```

```
[P1] Cross-language conformance (Py/Node/WASM) required en main: puede no reportar nunca
Evidencia: dos agujeros independientes en ci-fleet.yml — (a) pull_request.paths: en :40-62: un PR a
  main que no toque esas rutas no crea el check-run, y con strict_required_status_checks_policy: true
  el context queda Pending para siempre; (b) parity (ci-fleet.yml:196) lleva
  github.actor != 'dependabot[bot]' → skipped.
Por que importa: es la clase FIND-765/FIND-770 que ci-rust.yml y docs-gates.yml ya cerraron moviendo
  el filtro a un job *-scope; ci-fleet quedo atras y es el unico required con paths:.
Recomendacion: quitar paths: de ci-fleet.yml y moverlo a un fleet-scope job con outputs; quitar el
  guard de parity.
```

```
[P1] cargo semver-checks no es required en ningun ruleset
Evidencia: Semver Checks (public API) (ci-rust.yml:314, requerimiento §2 del charter: "gate
  pre-publish obligatorio") no aparece en 23692587 ni en 16844590; ci-gate.yml:62 lo excluye
  explicitamente.
Por que importa: un breaking change de API publica puede mergear a main con el gate en rojo.
Recomendacion: anadirlo a 16844590 (no a develop — alli el baseline pre-release es ruido permanente).
```

```
[P1] ci-gate.yml acepta skipped como verde
Evidencia: ci-gate.yml:96 → success|skipped|neutral) ;;.
Por que importa: compone con el P0 de dependabot: "Main is green" se satisface con un main cuyo MSRV,
  Experimental y Cross-language nunca corrieron.
Recomendacion: tratar skipped como indeterminate (WARN explicito que nombre el check) o exigir
  allowlist de "skip legitimo", igual que tests-guard:865.
```

```
[P1] Bypass always en ambos rulesets y 0 approvals en main
Evidencia: 23692587 y 16844590 → bypass_actors: RepositoryRole(5) always; 16844590 ademas
  User(67725241) always; current_user_can_bypass: always; 16844590 →
  required_approving_review_count: 0. Y 5 de los 15 contexts de develop y 16 de 19 de main no llevan
  integration_id → aceptan el status de cualquier App.
Por que importa: todos los P0 anteriores son invisibles precisamente porque el bypass tapa los
  Pending, y un context sin integration_id es forjable por cualquier App con statuses: write.
Recomendacion: fijar integration_id: 15368 en todos los contexts; restringir o eliminar el bypass
  (al menos en main).
```

```
[P2] Miri required en develop y ausente en main
Evidencia: 23692587 incluye Miri (UB Detection); 16844590 no. ci-gate.yml:61 lo asume.
Recomendacion: anadirlo a 16844590 o documentar la excepcion.
```

```
[P2] HEAVY: Certification en schedule esta cronicamente rojo
Evidencia: run del 2026-12-01 18:32Z (schedule, main) = failure. certification.yml tiene 35
  timeout-minutes (suma 2825 min) y 3 crons (:52-55).
Recomendacion: triage del fallo y, si es estructural, desactivar la familia hasta arreglarla.
```

```
[P2] Duplicacion certification.yml ↔ nightly.yml
Evidencia: 5 familias identicas con dos if: distintos: hnsw_validation, hnsw_recall_certification,
  failpoint_injections, storage_persistence, text_index_recovery. 27 + 18 jobs, 2825 + 980 min de
  timeout sumado.
Recomendacion: una sola definicion via workflow_call con un input depth: subset|full.
```

```
[P2] Fragil por diseno en la lane de UB
Evidencia: ci-rust.yml:1462 toolchain: nightly para Miri (required en develop); ci-rust.yml:730
  brew install rocksdb llvm sin pin de version en macOS; *-latest en 39 refs de ci-rust.yml.
Recomendacion: pinnear el nightly por fecha y brew install rocksdb@<ver>.
```

```
[P2] Post-publish no se verifica nunca automaticamente
Evidencia: release-verify.yml:9-17 → solo workflow_dispatch; el cron semanal esta comentado (:10-11):
  "PRE-PUB dispatch-only: el schedule semanal daba FAIL cronico".
Por que importa: nada comprueba que los artefactos publicados existen e instalan; el post-mortem de
  0.9.0 documenta tres publishes fallidos — este es el gate que los habria cazado.
Recomendacion: re-habilitar con fail: false o un job que verifique solo el ultimo release tras
  release: published.
```

## Lo que esta bien (no tocar)

- **`tests-guard`** (`ci-rust.yml:762-905`): el diseno correcto contra skipped-success — `needs` + `if: always()`, juzga upstream (secret-scan/fmt/clippy) **antes** de la rama de skip, y normaliza el unico skip legitimo. **Falta extenderlo (P0-2), no rehacerlo.**
- **Cero `paths:` en `ci-rust.yml` y `docs-gates.yml`** (FIND-770/807/816) con el filtro movido a `rust-scope`/`docs-scope` fail-open. **El patron que `ci-fleet` debe copiar.**
- **261 de 335 `uses:` pinneados por SHA de 40 hex**; los 74 restantes son composites locales. Cero `@vN`, cero `@main`.
- **Cero `pull_request_target` y cero `workflow_run`.** `permissions:` minimo por job; PyPI y npm publican con OIDC (`id-token: write`), sin token de larga vida.
- **`--no-tests=fail`** donde hay filtros (`ci-rust.yml:956`, `1035`): un `-E` que no matchea se vuelve rojo, no verde vacio.
- **`main-ancestry-gate`** (`main-ancestry.yml:42`): checkout del `head.sha`, no del merge ref — evita el candado tautologico.
- **Ningun `continue-on-error` cubre un required.** Verificado uno por uno: los 40+ estan etiquetados `CATEGORY: INFORMATIONAL|NON-CRITICAL|BEST-EFFORT|EXPERIMENTAL`.

## Numeros

| Metrica | Valor |
|---|---|
| Workflows | **21** |
| Jobs por push a develop | **68** en 6 workflows (Rust 30, Fleet 14, Docs 17, Demo 5, Platform 1, Snapshot 1) + Dependabot 1 |
| Required — develop | **15** — todos existen como job |
| Required — main | **19** — faltan `Miri` y `Tests Executed (guard)` que si exige develop |
| Required satisfacibles por `skipped` | **6**: `Clippy Lints` (legitimo), `MSRV`, `Experimental Crates`, `Miri`, `Cross-language conformance`, `Generate API reference` |
| Coste por push a develop | **305.6 runner-minutos** (Rust 147.6 · Fleet 64.1 · Snapshot 25.8 · Docs 25.4 · Platform 18.4 · Demo 18.8) |
| Jobs mas caros | `Tests (Windows)` 30.5 · `Tests (macOS)` 25.4 · `Clippy` 11.6 · `Miri` 11.5 · `Tests (Linux)` 10.8 |
| `continue-on-error` | 40+ instancias, **0** sobre un required |
| Pinning | 261/335 SHA-40; 74 composites locales |
| Plataformas | Linux todo · Windows `Tests (Windows)` + `Clippy (Windows)` + Fleet + npm-node + Electron · macOS `Tests (macOS)` + `Clippy (macOS)` + Fleet → el `#[cfg(windows)]` **si tiene lane** |
| `pull_request` roto | 2 workflows, 26 runs `startup_failure` consecutivos |
| Suscripcion | 305.6 min x 2 push/dia ≈ **10 h de runner/dia** |

---

# A6 - Backlog, roadmap, estrategia y planes

## Dictamen

- **Veredicto:** REQUEST CHANGES
- **Premisa (H-07):** **NO VERIFICADA en bloque.** Solo 53 de 244 filas (21,7 %) traen `Medicion:` re-ejecutable; re-corri tres y **una es falsa** (FIND-933). El 78 % del catalogo no tiene premisa que re-correr.
- **Contrato:** el fichero declara un censo (encabezado) que no cuadra con su propio cuerpo: **279 vs 244**.
- **DoD:** Task/Commit correctos para la ola 27-nov→1-dic; **Release no** — `Cargo.toml:841 version = "0.9.0"`, ultimo tag `v0.9.0`.

```
[P0] El plan de release excluye el gate que bloquea el release, por un choque de vocabulario
Evidencia: docs/dev/plans/backlog-release-v0.10.0.md:15 — "FASE-A (Stranger Test) es un gate humano:
  entra solo si su severidad es Critica". docs/dev/Backlog.md:599 — FASE-A | P0.
  rg '^\| `(FIND|FASE)' plan → 49 IDs, FASE-A ausente. ROADMAP.md:63 y :178 anclan el release a ese gate.
Por que importa: el unico P0 del fichero fue filtrado fuera del plan del release por decir P0 en una
  columna que el plan lee como Critica.
Recomendacion: filtro severidad ∈ {Critica, P0} (o normalizar FASE-A a Critica) y regenerar el plan.
  Hoy es 2026-12-01 y el gate sigue Pendiente.
```

```
[P0] El censo del encabezado esta 35 filas por encima de la realidad, y ya llevaba dias mal
Evidencia: docs/dev/Backlog.md:18 — "279 filas (263 Pendiente, 11 Parcial, 4 bloqueadas, 1 Futuro)".
  Conteo real: 244 (230 Pendiente, 7 Parcial, 3 Bloqueada, 2 Medido, 1 Futuro, 1 Resuelto).
  docs/dev/avance/activo/core-engine.md:1809 (2026-11-27) ya lo declaraba: "El encabezado de totales
  del Backlog sigue diciendo 294 filas con 281 reales: saneamiento aparte, NOTICED BUT NOT TOUCHING".
Por que importa: todo triage que confie en el encabezado sobre-cuenta 35 items.
Recomendacion: sustituir el censo escrito a mano por uno generado o borrar los numeros.
```

```
[P0] FIND-933 (creada hoy) tiene Medicion pero su premisa es falsa en HEAD, y su remedio empeora el
     estado actual
Evidencia: Backlog.md:849 — "el workspace no declara [profile.dev] ni [profile.test] … Contrato:
  declarar debug = line-tables-only". Cargo.toml:760-763 → [profile.dev] opt-level=1 / debug = 0 /
  strip = "none", desde db6ad7f79 (2026-11-26, git blame); incremental = false desde 5a614422e3
  (2026-11-28). target/ medido hoy: 0,5 GB, no 52,7 GB.
Por que importa: aplicar el contrato sube debug de 0 a line-tables-only — re-infla artefactos para
  arreglar un sintoma que ya apago otra via; el diagnostico es falso desde 5 dias antes de escribir
  la fila.
Recomendacion: retirar la fila o re-diagnosticar. Los 47 GB de debug eran target/debug/incremental,
  ya desactivado el 28-nov; no tocar debug.
```

```
[P1] El plan de release esta 78% muerto y no contiene nada de la ultima ola
Evidencia: docs/dev/plans/backlog-release-v0.10.0.md → 49 IDs; 38 ya no existen en Backlog.md
  (FIND-598, FIND-607, FIND-699, FIND-120, MCP-42, WIRE-19…). Los 10 FIND-9xx vivos (907, 912, 913,
  917, 926, 933, 937, 940, 941, 942) no aparecen en ninguno de los dos planes.
  2026-11-23-release-v0.10.0-gates.md cita 70 IDs, 58 cerrados.
Recomendacion: marcar backlog-release-v0.10.0.md como historico y crear el plan de la ola 2026-12-01.
```

```
[P1] 191 de 244 filas (78%) no tienen Medicion
Evidencia: rg -c "Medicion" docs/dev/Backlog.md → 53 lineas; por fila: 53 con / 191 sin. De las 53
  con Medicion, 48 traen comando + salida. De las 191: 14 llevan "marcado por sweep sin evidencia,
  requiere verificacion"; 9 tienen puntero Verificacion: docs/dev/tasks/…; las otras 168 no tienen
  ni marcador.
Recomendacion: no barrer; cerrar por muestreo medido. Ola dedicada a las 43 sin severidad + las 14
  sin evidencia; el resto se marca explicitamente "sin premisa re-ejecutable".
```

```
[P1] Dos documentos de estrategia anuncian una ventana de release que el owner cancelo el 25-nov
Evidencia: ROADMAP.md:63 y :178 — "release v0.10.0 pendiente del gate humano FASE-A en la ventana
  2026-12-01"; GO_TO_MARKET.md:50 — "v0.10.0 en ventana de lanzamiento 2026-12-01". Contra:
  2026-11-23-release-v0.10.0-gates.md:273 y :282 (decision del owner, 2026-11-25) — "la ventana del
  1-dic deja de aplicar: son ~1-2 semanas" → mediados de diciembre.
Recomendacion: una linea en ROADMAP/GTM con la decision del 25-nov y su fecha.
```

```
[P1] DIST-18: tres documentos, tres estados distintos tras el cambio de decision del 27-nov
Evidencia: Backlog.md:89 — Pendiente (2026-11-27: DESBLOQUEADA por decision del owner - el proxy se
  publica en v0.10.0, no se espera a 1.0.0). backlog-release-v0.10.0.md:76 — post-1.0.0 - congelado
  hasta entonces. Gates plan §8 — Congelado hasta 1.0.0 por decision del owner.
Recomendacion: una decision = un sitio.
```

```
[P1] 47 de 104 secciones no tienen ni una fila; 25 nacieron en la ultima semana
Evidencia: parseo por encabezado → 104 secciones, 47 con 0 filas (3 estructurales). Ejemplos con
  cabecera de tabla y cuerpo vacio: Backlog.md:856 ## Media 2026-12-01 - FIND-935, :861 FIND-936,
  :851 Clippy all-features falla por crate, :882 Un cancelled de infraestructura…
Recomendacion: borrar los encabezados huerfanos y que el cierre de una fila borre su seccion cuando
  queda vacia.
```

```
[P1] Cuatro filas abiertas son la misma causa raiz y se van a parchear por separado
Evidencia: FIND-823 (L630, RESUELTO, "el gate de clippy compila el WORKTREE"), FIND-926 (L818, "el
  helper verifica … DESPUES de crear el commit"), FIND-941 (L892, "es la tercera puerta del mismo
  defecto que FIND-938 cerro"), FIND-942 (L898, "el fmt del pre-commit juzga el arbol entero").
  Re-ejecutado: .githooks/pre-commit:123 → cargo fmt --all -- --check (arbol completo) vs
  .githooks/pre-push:299 → dev-tools/fmt-range.ps1 (acotado).
Recomendacion: una fila paraguas con un helper compartido; las otras pasan a hijas. FIND-942 y
  FIND-940 son las que duelen hoy (bloquean commits ajenos).
```

```
[P2] La severidad no es consultable: 43 filas sin severidad y 5 con P0/P1/P2 en la columna equivocada
Evidencia: 43 filas con celda Severidad = "—" — su nivel solo existe en el titulo de seccion (Track A,
  P1 - Alto, P3 - Estrategico, Phase 59, GOV-TK). Ademas NOT-04 (P2), NOT-06 (P1), GTM-05 (P1),
  GTM-09 (P1), FASE-A (P0) usan la escala de prioridad dentro de Severidad. DEAD-01 (L137):
  Severidad Baja, Prioridad P1.
Recomendacion: 4 valores fijos en Severidad (Critica/Alta/Media/Baja), P0-P3 solo en Prioridad.
```

```
[P2] Citas a ficheros inexistentes, y una fila resuelta que sigue en la tabla activa
Evidencia: FIND-174 → .github/workflows/gate-docs.yml; FIND-212 → .github/workflows/release-sbom.yml;
  JS-01 → .github/workflows/release-npm-61.yml — los tres inexistentes (ls .github/workflows → 21
  ficheros). FIND-193 → campaign-server.mjs; MGR-02 → CONTRIBUTING.md (no existe en raiz). FIND-823
  (L630) esta RESUELTO dentro de la tabla, contra la regla del propio fichero (L22).
```

```
[P2] 7 de 12 filas Parcial/MEDIDO no tienen dueno — una dice literalmente "sin carril"
Evidencia: filas Parcial/MEDIDO = 12; sin Dueno:/owner = 7: FIND-215, FIND-676, FIND-926, FIND-933,
  FIND-937, FIND-940, FIND-942.
Recomendacion: ninguna fila entra a Parcial/MEDIDO sin Dueno:.
```

## Lo que esta bien

- **Las Mediciones son de verdad.** 53 filas con `Medicion:`, **48 con comando en backticks + salida observada** (`MEMG-05`: `rg -n "fn merge_record" src/sdk/api/memory.rs → :2319`; `FIND-607`: `git log -S 'ok().flatten()' -- src/agentic/thread.rs`). Es el formato correcto y nadie lo rompio.
- **La cultura de refutar filas existe y esta escrita.** `core-engine.md:1799` cuenta `18 = 4 VIVA + 11 PARCIAL-REAL + 2 CAMBIADA + 1 NO-VERIFICABLE · 0 REFUTADAS`, y el barrido de las 9 hijas de `FIND-607` retiro 3 por citar codigo borrado.
- **El gates plan es el mejor artefacto del repo.** §10 con historial cerrado con commit por fila, §10.b mide la secuencia real del release en los workflows, §8 separa lo no delegable.
- **`FIND-942` y `FIND-940` estan bien diagnosticadas.** Re-ejecute la primera: `pre-commit:123` si juzga el arbol y `pre-push:299` si lo acota.
- **La ultima ola esta bien trazada.** Un task file por fila, con fechas del mismo dia.

## Numeros

| Metrica | Valor |
|---|---|
| Filas con ID | **244** (encabezado dice 279 → **+35**) |
| Con `Medicion:` | **53** (21,7%) — 48 con comando+salida |
| Sin `Medicion:` | **191** (78,3%) |
| Heredado (`FIND-<600` + no-FIND) | **203** (83%) |
| Secciones / vacias | 104 / **47** (25 del 24-nov→1-dic) |
| Por severidad | Media 128 · Baja 61 · **sin severidad 43** · Alta 6 · P1 3 · Critica 1 · P0 1 · P2 1 |
| Por estado | Pendiente 236 · Parcial 7 · Bloqueada 3 · Medido 2 · Futuro 1 · **Resuelto 1** |
| **Cola real** | **23 accionables de 244**; las otras 221 sin carril ni plan |
| Planes vivos | 2, solapados y desfasados (78% y 83% muertos) |

**Muestreo del backlog heredado (ES MUESTREO):** mecanico sobre 32 filas → 28 con todas sus rutas existentes, 0 con todas inexistentes; global sobre las 225 con rutas: **11 (4,9 %)** solo citan rutas inexistentes. Documentado (barridos del 2026-11-27, **n=27**): **3 refutadas (11 %)** y **9 con cita desmentida por HEAD (33 %)**. **Extrapolacion a 191: ~21 muertas y ~63 con cita rota.** El chequeo mecanico de `archivo:linea` no lo detecta: 148 citas comprobadas, 0 fuera de rango.

## Orden de cierre propuesto por A6

1. **`FASE-A`** (P0, 2 d, owner). El unico gate del release y ya vencio.
2. **`FIND-942` + `FIND-940` + `FIND-926` + `FIND-941`** — un helper "¿que conjunto juzga este gate?" cierra las 4 (≈1 d).
3. **`FIND-917` + `FIND-937`** — misma causa, mismo dueno. Medir una vez, arreglar una vez.
4. **`FIND-676` + `FIND-670`** — motor, con `vanta-engine` nombrado.
5. **`FIND-933`** → **retirar**, no implementar (premisa falsa).
6. **`FIND-215`, `EGO-13`, `FIND-320`, `FIND-122`, `DEAD-01`** — deuda declarada, post-release.
7. **Owner-only: `FIND-689`, `NOT-06`, `GTM-05`, `GTM-09`, `DIST-18`** — decidir o mover a `Backlog-negocio.md`. `DIST-18` primero.
8. **Saneamiento del fichero** (0,5 d, un agente): censo generado, 47 secciones huerfanas borradas, 43 severidades normalizadas, 5 citas muertas, `FIND-823` movida. **Antes** de reanudar el desarrollo.
