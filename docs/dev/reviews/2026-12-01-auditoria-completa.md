---
title: "Auditoria completa del proyecto - 6 agentes en paralelo, 13 P0 y 3 hallazgos refutados"
kind: review
status: active
description: "Auditoria de solo lectura sobre 1 040 documentos, 243 filas de Backlog, 395 task files, 21 workflows y 9 175 commits, con 6 agentes de scope disjunto. Resultado: 13 P0, 18 P1 y 15 P2; once de los P0 son del instrumento, no del producto. Incluye los tres hallazgos refutados y el plan de estabilizacion por orden."
tags: [audit, reviews, ci, docs, backlog, release]
---

# Auditoria completa del proyecto - 2026-12-01

## Metadata

- **Fecha:** 2026-12-01, tras una sesion de **62 commits** en un dia.
- **Estado auditado:** `origin/develop` = `71e0230b8`, arbol limpio, 0 commits sin empujar.
- **Metodo:** 6 subagentes con **scope disjunto** y **solo lectura**. Sin compilar (los builds se verificaron en serie con el pre-push del ultimo commit, que corre `fmt`, `clippy`, `audit`, `deny`, `nextest`, `public_api` y `downstream` uno detras de otro).
- **Regla comun:** cada hallazgo lleva severidad, evidencia (fichero:linea o comando con su salida), por que importa y recomendacion. Cada auditor debia declarar tambien **lo que esta bien** y descartar sus propios falsos positivos.
- **Alcance:** 1 040 documentos en `docs/`, 243 filas de Backlog, 395 task files, 21 workflows, 9 175 commits, 8 crates, 4 registros de publicacion.

---

## 1. Veredicto

**No esta en condiciones de publicar, y no por el codigo.**

El motor esta mejor que en cualquier momento de la semana -`FIND-932` bajo la consulta hibrida un 19,5 %, `FIND-936` resucito la cache (0 a 2 100 aciertos), `FIND-939` dio telemetria al calentador, `FIND-917` quedo medido con recall identico- y **nada de eso desbloquea el release**, porque hay tres cosas fuera del codigo:

| # | Que | Evidencia |
|---|---|---|
| 1 | `main` y `develop` estan **divorciados**: 1 169 commits en una direccion, 1 en la otra | `git rev-list --left-right --count origin/main...origin/develop` → `1 1169` |
| 2 | **El gate del release esta excluido del plan del release** | `FASE-A` es `P0`; el plan filtra por `Critica` |
| 3 | **El onboarding por IDE no funciona, y un test lo certifica** | `mcp --profile brain` no existe; `mcp init` genera el mismo argv invalido |

**Balance:** 13 P0 · 18 P1 · 15 P2 · **3 hallazgos refutados** (uno de un auditor, dos del orquestador).

**Once de los 13 P0 son del instrumento**, no del producto: gates que no corren, gates que no pueden fallar, un test que verifica la forma de lo que produce en vez de que funcione, y un plan que filtra por la columna equivocada. **Solo uno es del producto**: el mojibake de `docs/index.md`.

---

## 2. A1 - Repositorio, ramas, historia y paquetes

### Hallazgos

**[P0] `main` y `develop` estan divorciados: 1 169 commits en ambas direcciones**

- Evidencia: `git rev-list --left-right --count origin/main...origin/develop` → `1 1169`. `origin/main` = `c634e5329` (2026-11-17, `fix(deps): bump source-map-js, undici and vite`, #287); `origin/develop` = `966150e50` (2026-12-01).
- Por que importa: `main` tiene 1 commit que `develop` **no** tiene. Cualquier merge `develop → main` hoy es un **revert silencioso** o un conflicto de arbol completo.
- Recomendacion: `git merge origin/main` en `develop` (back-merge del #287), resolver, y solo entonces abrir el PR `develop → main`. Es el prerrequisito de todo lo demas.

**[P0] Las Release PR nacen del arbol equivocado**

- Evidencia: la ultima corrida de `release.yml` (2026-11-18, success) fue con `headSha = c634e5329` = `main`. `gh pr view 288` → *"chore(vantadb): release v0.9.1, base=main, CLOSED"*; `gh pr view 263` idem. `git log v0.9.0..origin/develop` → `c76dde1bf fix(index)!:...` y `de45d5961 fix(embeddings)!:...`, ambos con `!`, ambos solo en `develop`.
- Por que importa: release-plz corre sobre `main`, que solo tiene el `fix(deps)` de dependabot, asi que propone **`v0.9.1` (patch)** cuando hay **dos breaking** en `develop`. Las dos Release PR generadas fueron **cerradas sin mergear**; hoy no hay ninguna abierta.
- Recomendacion: no reabrir 263/288; cerrar el back-merge y dejar que release-plz vuelva a correr sobre un `main` sincronizado; verificar que la PR resultante diga `v0.10.0`.

**[P1] El gate anti-revert existe en `develop` y no en `main`**

- Evidencia: `.github/workflows/main-ancestry.yml` documenta *"FIND-455 / FIND-633: every PR targeting main must already contain every commit on main"*; `gh run list --workflow main-ancestry.yml` → **HTTP 404**, el workflow no existe en la rama por defecto.
- Por que importa: el mecanismo anti-revert vive en la rama que el gate no protege.
- Recomendacion: entra con el primer PR `develop → main`; no tocar antes.

**[P1] `docs/api/COMPATIBILITY.md` documenta como pendientes deltas ya publicados en 0.9.0**

- Evidencia: `COMPATIBILITY.md:52` *"Pre-release deltas (vs published 0.8.0)"*; `:29` *"against the latest crates.io release (0.8.0)"*; crates.io: `vantadb 0.9.0` publicado el 2026-10-20. Lineas citadas muertas: `Query.limit`/`Query.offset` en `src/query.rs:122,126` → reales 141 y 145.
- Recomendacion: reescribir como *"deltas vs 0.9.0 → 0.10.0"* y citar por simbolo, no por numero de linea.

**[P1] Los 9 paquetes de integracion pinnean `<0.10.0`**

- Evidencia: `integrations/{crewai,dspy,haystack,langchain,letta,llamaindex,mem0}/pyproject.toml` → `vantadb-py>=0.6.1,<0.10.0`; `integrations/{ollama,openai}` → `<0.10.0`; `integrations/test_pins.py:32` → `VANTADB_CEILING = "<0.10.0"`.
- Por que importa: el techo excluye **exactamente** la version que se va a publicar.
- Recomendacion: subir los 9 a `<0.11.0` en el mismo commit que el bump de version; `scripts/docs/sync-workspace-version.mjs:492-504` ya tiene la transformacion probada.

**[P1] La formula de Homebrew apunta a un release inexistente**

- Evidencia: `packaging/homebrew/vantadb.rb:11` → `version "0.10.0"`; `gh release list` → ultimo `v0.9.0`.
- Recomendacion: dejarlo solo si `0.10.0` sale en esta ventana; si se pausa, volver a `0.9.0`.

**[P1] 26 alertas Dependabot abiertas (4 high) y 6 PRs sin tocar hace 1-2 meses**

- Evidencia: `gh api repos/ness-e/Vantadb/dependabot/alerts?state=open` → 26 (4 high · 18 medium · 4 low). High: `vite`/`launch-editor` "fs.existsSync() bypass on Windows" y `source-map-js` "event-loop DoS", en `vantadb-ts` y `vantadb-node`.
- Recomendacion: agrupar los 4 high en un `fix(deps):` sobre `develop` antes del release.

**[P2] Historia inflada: pack de 440 MiB**

- Evidencia: `git count-objects -vH` → `size-pack: 440.51 MiB`, 125 436 objetos; GitHub ~199 MB. Entraron y se borraron `scratch.exe`, `demo.mp4`, `.zip` de iconos, `data/vector_index.bin`.
- Recomendacion: no reescribir historia ahora (rompe los 6 tags); documentar el techo; verificar que el merge a `main` no los reintroduzca.

**[P2] 29 ramas locales cuyo PR ya esta cerrado, 2 backup sin PR, 6 remotas muertas**

- Recomendacion: borrarlas tras la pausa; decidir si `web/` (2 PNG, 0,2 MB) se commitea.

**[P2] HEAVY Certification lleva 3 corridas consecutivas en rojo por infraestructura**

- Evidencia: `certification.yml` en `main`, 2026-12-01/11-30/11-30 → failure; jobs `mutation_test`, `other_heavy` (datasets TBH-01), `High density`, `Light benchmarks`.
- Recomendacion: documentar que su rojo es esperado, o desactivar la familia hasta arreglarla.

### Lo que esta bien

- **Tags y releases 1:1**: 6 y 6 (`v0.5.0`…`v0.9.0`), todos anotados y **todos ancestros de `origin/main`**. Cero tags sin release ni releases sin tag.
- **Versiones sincronizadas en los cuatro registros**: repo `0.9.0` ↔ crates.io ↔ PyPI ↔ npm(`vantadb`) ↔ npm(`vantadb-node`). Sin drift.
- **Las cinco credenciales de registro presentes** (`CARGO_REGISTRY_TOKEN`, `PYPI_TOKEN`, `TEST_PYPI_TOKEN`, `NPM_TOKEN`, `RELEASE_PLZ_TOKEN`).
- **`vanta-memory` retenido con la razon escrita** (`release = false`, bootstrap de Trusted Publishing, `DIST-01.md`).
- **`.gitignore` maduro**: `**/target/`, `*.pdb`, `vanta-server-rc*.exe`, ninguno trackeado.
- **Sin secretos trackeados**; `git fsck` sin corrupcion.

### Numeros

| Metrica | Valor |
|---|---|
| Ramas locales / remotas | 38 / 14 |
| Tags / releases | 6 / 6 |
| Commits alcanzables | 9 175 |
| `develop` por delante de `main` | **1 169** · `main` por delante: **1** |
| Tamano del repo | pack 440,51 MiB · 125 436 objetos · GitHub ~199 MB |
| Ficheros trackeados | 2 590 |
| Crates del workspace | 8, todos en `0.9.0` |
| PRs abiertas | 6, todas Dependabot |
| Alertas Dependabot | 26 (4 high) |

---

## 3. A2 - README y documentos de entrada

### Hallazgos

**[P0] El quickstart MCP del README entrega un comando que la CLI rechaza**

- Evidencia: `README.md:53` → `claude mcp add vantadb -- vanta-cli mcp --profile brain`; `:56` idem para OpenCode; `:62-69` el JSON con `args: ["mcp","--profile","brain"]`. En `src/cli.rs:410-433` `mcp` es un **grupo de subcomandos** cuya unica variante es `init`; el lanzador real es `Server` (`src/cli.rs:348-378`), **sin `--profile`**. El canonico esta en `docs/api/MCP.md:30`: `vanta-cli server --mcp --db ~/.vantadb`.
- Por que importa: en las cuatro filas de IDE el cliente MCP arranca un proceso que muere al parsear; el usuario concluye que VantaDB no funciona.
- Recomendacion: reemplazar por `vanta-cli server --mcp --db <ruta>` + `VANTADB_MCP_PROFILE=brain`, y anadir un gate que parsee cada linea `vanta-cli …` de los bloques de codigo contra el arbol de clap.

**[P0] `vanta-cli mcp init` escribe un argv que la propia CLI no puede parsear**

- Evidencia: `src/cli_handlers/mcp_init.rs:272` emite `"args": ["server","--mcp","--profile", profile]`. Los tests (`:571,595,617,633,649,661`) afirman **la forma del JSON con el mismo literal**, nunca que el argv parsee.
- Por que importa: la ruta "GTM-03 / 30 segundos" genera una config que no arranca; **doc y generador se equivocan juntos y ningun test lo nota**.
- Recomendacion: decidir el contrato (`server --profile` existe, o `mcp init` emite `--mcp` + `env.VANTADB_MCP_PROFILE`), corregir codigo y tests, alinear README/README_ES/MCP.md en el mismo commit.

**[P0] El perfil recomendado (`brain`) exige una version no publicada**

- Evidencia: `docs/api/MCP.md:21,351` y `mcp_init.rs:153` → *"requires vanta-cli >= 0.10.0"*; publicado: PyPI 0.9.0, npm 0.9.0, crates.io 0.9.0, `Cargo.toml:841` `0.9.0`. `git show v0.9.0:vantadb-mcp/src/config.rs | grep Brain` → **vacio**.
- Recomendacion: mostrar `VANTADB_MCP_PROFILE=agent` (o `full`) y una nota *"brain requires >= 0.10.0"* hasta el release.

**[P1] El unico snippet Python "ejecutable" falla en el paso 5**

- Evidencia: `README.md:152-156` → `db.search_batch("agent/main", queries=[...], top_k=5)`. Firma real: `search_batch(vectors, top_k=10)` (`vantadb-py.pyi:251-253`, `src/lib.rs:2129`), sin namespace y devolviendo ids u128.

**[P1] Recomienda GraphRAG en 50k-500k y 14 lineas despues lo declara `Frozen`**

- Evidencia: `README.md:283` vs `:297` (*"GraphRAG exposure … Frozen"*).

**[P1] El CHANGELOG trae 3 BREAKING sin seccion de migracion y la version sin subir**

- Evidencia: `CHANGELOG.md:14` `[Unreleased]`, `:28-30`: `DimensionMismatch`, score Euclidean de `-d²` a `-d`, y fallo de embedding de 0 hits a error. `Cargo.toml:841` sigue `0.9.0`; `docs/api/MCP.md:11` dice "0.9.0" mientras documenta comportamiento `>=0.10.0`.

**[P2] El snippet JSON usa la clave equivocada para OpenCode**

- Evidencia: `README.md:59` anuncia el bloque como "Cursor / Windsurf / OpenCode" con `mcpServers`, pero `mcp_init.rs:253-257` usa `mcp` para `opencode`.

**[P2] `.github/SECURITY.md` tiene 2 enlaces relativos que dan 404**

- Evidencia: `.github/SECURITY.md:27` enlaza `docs/user/operations/SECURITY.md` y `…/security/KEY_RUNBOOK.md`; existen en la raiz, no bajo `.github/`.

**[P2] "pre-compiled wheels for Windows, macOS and Linux" omite que macOS es solo arm64**

- Evidencia: la 0.9.0 de PyPI trae `win_amd64`, `macosx_11_0_arm64`, `manylinux_2_28_{x86_64,aarch64}`. No hay `macosx_*_x86_64`.

### Lo que esta bien

- **Cero enlaces relativos rotos** en `README.md`, `README_ES.md`, `QUICKSTART.md`, `FAQ.md`, `CONTRIBUTING.md`; todos los assets existen.
- **Las cifras de benchmarks cuadran** contra la fuente, tres muestras verificadas: `0.65 ms p50 / 243.9 docs/s` → `BENCHMARKS.md:1661-1662`; `recall_all@5 = 0.8872` → `evals/results/longmemeval_ablation_all_fixed.json:111`; `4.88x`, `0.9560/0.9980` → `BENCHMARKS.md:28-36`.
- **`docs/user/QUICKSTART.md` §0-§5 es ejecutable hoy**: no usa `brain`, fija `vantadb-py==0.9.0`, advierte del TestPyPI atrasado y del code page de PowerShell. **Es el mejor documento de entrada del repo.**
- **Los ejemplos de integracion son reales** y sus firmas coinciden con el README.
- **La honestidad del README** (tabla "cuando NO usarlo", rectificacion publica del A/B de prefetch) **es un activo: no suavizarla.**

### Los tres arreglos de mayor impacto

1. Cerrar el contrato del lanzador MCP de punta a punta, **con gate** que parsee los comandos de los bloques de codigo.
2. Degradar `brain` de "disponible" a "requiere 0.10.0".
3. Arreglar los dos snippets que un usuario copia tal cual (`search_batch`, la fila de GraphRAG): 6 lineas de diff.

---

## 4. A3 - Arbol `docs/` completo

### Hallazgos

**[P0] El gate de estructura es verde porque el techo es 40**

- Evidencia: `.github/workflows/docs-gates.yml:479` → `check-structure.mjs --budget=40`. Local con default: `empty sections 8 · orphan prose 15 · bad headings 15` → **`OVER BUDGET: 35 damaged files (38 defects)` → EXIT=1**.
- Por que importa: **el gate no puede fallar**; 38 defectos viven por debajo del techo.

**[P0] La regla `malformed-heading` genera falsos positivos: lee referencias `#N` de issues como headings**

- Evidencia: `docs/dev/extraccion/meilisearch/MEILISEARCH.md:784-787` → `#6665 anade que una tarea...`. Igual en LANCEDB:455, GRAPHRAG:536, DIFY:439, FAISS:529, COGNEE:612, AUTOGEN:513, LANGGRAPH:367, GRAPHIFY:344.
- Por que importa: **15 de 15 "bad headings" son prosa**. Un gate que da 15 falsos positivos entrena al operador a ignorarlo.
- Recomendacion: exigir espacio tras `#` (`/^#{1,6}\s/`).

**[P0] Mojibake en `docs/index.md`, la portada de la documentacion**

- Evidencia: el fichero (526 KB, versionado, **generado**) contiene `WalArchiver::archive_segment ?" colisiA3n de timestamps`, `DISEA\`O, cero cA3digo`. **31 ficheros .md** con U+FFFD o doble codificacion.
- Por que importa: es la entrada al arbol y **se reproduce en cada regeneracion**.
- Recomendacion: corregir la codificacion en la fuente y anadir un assert de U+FFFD a `gen-index.mjs`.

**[P1] 15 ficheros de `docs/dev/tasks/closed/` tienen doble frontmatter, el segundo truncado a `--`**

- Evidencia: `AST-002.md` L1-4 `---`…`---`, L6 `--` (apertura truncada), L7-10 otro bloque. Igual en AST-003/004, AUD-012/013/014/042, AUDREP-03/08/13, BLOG-CTA, C2S6, CI-03, D1b, D4b. Danio del **2026-11-26** (`db6ad7f79`), no legado. `check-docs` dice `GATING: all clear`.

**[P1] El ejemplo de `getting-started.md` no se ejecuta: dos errores, el gate ve uno**

- Evidencia: `docs/user/guide/getting-started.md:42` → `client = vantadb.Client.open(...)`. `Client` es `#[pyclass]` (`lib.rs:104`) **sin `open`**; la entrada real es `open_vantadb(...)` (`:152`) o `Client.new(...)` (`:781`). La linea siguiente usa `put(..., text=...)`: **no existe ese kwarg** y `namespace` es obligatorio. `check-doc-examples` → `DOCUMENTED BUT NOT EXISTENT (1, budget 1)`: captura el `.open`, no el `.put`.

**[P1] El arbol esta en 0.9.0, no en 0.10.0, y `COMPATIBILITY.md` va un MINOR por detras**

- Evidencia: `Cargo.toml:841` `0.9.0`; `git describe --tags` → `v0.9.0-1190-g0ea12c732`; `docs/dev/FASE-A.md:80` afirma un `CHANGELOG` "alineado a v0.10.0" que no existe.

**[P1] 16,5 MB de estado de Obsidian versionados, con `.zip` de iconos**

- Evidencia: `git ls-files docs/.obsidian` → 27 ficheros; `font-awesome-brands.zip`, `icon-brew.zip`, `lucide-icons.zip`; total **16 593 829 bytes**.
- Recomendacion: `git rm -r --cached docs/.obsidian` + `.gitignore`; si se quiere compartir config, solo `app.json` y `community-plugins.json`.

**[P2] `docs/wiki/` es una tercera capa que duplica `docs/api/` y `docs/user/`**

- Evidencia: 38 `.md`; duplicados exactos de basename con `docs/api/MCP.md`, `PROXY.md`; `check-docs` → `duplicateBasenames=20 groups`. Su propio `index.md` admite que *"los ejemplos de codigo no se han ejecutado"*.

**[P2] `docs/CHANGELOG.md` es citado por el runbook pero vive en la raiz**

- Evidencia: `Test-Path docs/CHANGELOG.md` → False; real `./CHANGELOG.md` (`release-plz.toml:49`). Citado en `PUBLISH.md:409`, `FASE-A.md:80`, `backlog-release-v0.10.0.md:63`. `check-links` no lo ve **porque la ruta va entre backticks**.

**[P2] Cuatro secciones existen sin documentacion**

- Evidencia: `docs/_schema` 0 `.md`, `docs/diagrams` 0, `docs/plans` 0, `docs/dev/metrics` 0, `docs/dev/research` 0.

**[P2] El historial de tareas cerradas domina el arbol: 395 de 1 040 documentos (38 %)**

- Evidencia: `docs/dev/tasks` 395 `.md`; `docs/dev/extraccion` 166; `docs/api` 32 + `docs/user` 62 = **94 (9 %)**.
- Recomendacion: archivar `tasks/closed` fuera de `docs/`.

**[P2] 636 ficheros con claves de frontmatter no reconocidas por el schema**

- Evidencia: `check-docs` → `unknownKeys=636 files` (`created`, `verified_by`, `last_reviewed`, `implemented`…). No hay gate de frescura porque nadie lee esas claves.

### Lo que esta bien

- **`check-docs` no falla**: 1 040 docs, `GATING all clear`, **0 huerfanos de 925**.
- **`check-links`**: 3 844 enlaces internos, **0 rotos**. El `FIND-700` historico esta cerrado de verdad.
- **`verify-surface-manifest.mjs`**: `SURFACE_MANIFEST.md is 100% reconciled with public registry releases`.
- **`docs/api/COMPATIBILITY.md`** es de calidad alta en forma (matriz superficie x enforcement, gaps declarados, criterios de salida de 1.0 verificables); su problema es estar **un release atras**.
- **`docs/user/operations/`**: 22 documentos con runbooks reales (BACKUP_RESTORE, DISASTER_RECOVERY, DURABILITY_GUARANTEES, KEY_RUNBOOK).

### Numeros

| Metrica | Valor |
|---|---|
| Documentos `.md` | **1 040** (988 non-archived) |
| `docs/dev/` | 902 (87 %) · `docs/user/` 62 · `docs/wiki/` 38 · `docs/api/` 32 |
| Huerfanos | **0 / 925** · enlaces rotos **0 / 3 844** |
| Basenames duplicados | 20 grupos (`readme.md` x54, `backlog.md` x46) |
| Frontmatter con claves desconocidas | 636 ficheros |
| Ficheros con mojibake | 31 |
| Gates verdes **por techo elevado** | 2 (`check-structure --budget=40`, `check-doc-examples` budget 1) |

---

## 5. A4 - `docs/dev/`: tareas, planes, avances, reviews

### Hallazgos

**[P1] 47 task files dicen `status: active` en frontmatter y `✅ COMPLETED` en el cuerpo**

- Evidencia: `FIND-935.md:4` `status: active` vs `:13` `✅ COMPLETED (2026-12-01) - commit 2df5bbae9` (y el commit existe). Igual en 47 ficheros, casi todos del 2026-12-01.
- Por que importa: la parte **legible por maquina** dice lo contrario que la legible por humano; cualquier router de olas **re-despacha 47 tareas ya cerradas**.
- Recomendacion: voltear el frontmatter y anadir a `check-harness-contract.mjs` una regla que falle si `status:` y `**Estado:**` discrepan.

**[P1] El gate de cierre ve 115 task files fuera de H-04 y aun asi imprime `CLOSURE OK`**

- Evidencia: `check-closure.ps1 -All` → `WARN 19 task files con '**Estado:**' no canonico + 96 sin el campo` seguido de `CLOSURE OK (whole tree)`.
- Por que importa: un gate que detecta el defecto y no puede fallar por el **no es un gate**.

**[P1] 165 de 395 task files no tienen `status:`; 119 no tienen frontmatter**

- Evidencia: parseo de los 395 → 230 con `status:`, 165 sin, 119 sin `---`. El censo de "230 task files" cuenta solo los que lo tienen; el arbol real es **72 % mas grande**.

**[P1] 27 task files en curso no existen en el Backlog ni en ningun plan**

- Evidencia: `DECISIONES-2026-11-27, EGO-07, F0-2-binary-repin, F0-3-publication-hygiene, FIND-343, FIND-496, FIND-507, FIND-730, FIND-822, FIND-829, FIND-910, FIND-920, FIND-922, FIND-923, FIND-924, FIND-925, FIND-927, FIND-928, FIND-930, FIND-931, FIND-934, FIND-935, FIND-936, FIND-939, LOTE-evals, LOTE-gates, LOTE-seguridad`.
- Por que importa: estado de ejecucion sin registro; si el harness se reinicia, esas 27 lane son invisibles a `/pipeline` y `/status`.

**[P2] El Backlog declara 279 filas y sus tablas contienen 244 IDs**

- Recomendacion: re-censar con el patron que el propio fichero documenta.

**[P2] `progreso/SKILL.md` apunta a un arbol que no existe**

- Evidencia: `.opencode/skills/progreso/SKILL.md:10` → *"the canonical tree is `docs/avance`"*; `Test-Path docs/avance` → **False**. El real es `docs/dev/avance/` (67 md).
- Por que importa: **es la skill que cierra tareas**; un agente que la obedezca escribe en una ruta inexistente y el cierre se pierde en silencio.

**[P2] 45 task files cerrados sin ninguna seccion de verificacion**

- Evidencia: de 157 con `status: completed`, 45 sin `Verificacion|Verification|Cierre|Evidence` ni `Medicion:`.

**[P2] 296 de 395 no mencionan la premisa y 178 no mencionan medicion**

- Evidencia: grep case-insensitive sobre el cuerpo. Los ficheros nuevos **si cumplen**; es deuda heredada.

**[P2] Las reviews no tienen veredicto legible por maquina**

- Evidencia: 41 md en `docs/dev/reviews/` con formatos incompatibles (`**Veredicto: …**` inline, seccion, ninguno).
- Recomendacion: campo `veredicto:` en frontmatter (`approve|changes-required|blocked`).

**[P2] Un hash citado como evidencia no resuelve**

- Evidencia: de 47 hashes en backticks bajo `docs/dev/tasks/`, **46 resuelven**; `a840490` no.

**[P2] Dos fichas son cascaras**

- Evidencia: `ERR-047.md` (925 B, 11 lineas) y `ERR-048.md` (425 B, 10 lineas), sin `status:`, sin premisa.

### Lo que esta bien

- **Los tres gates corren y pasan**: `check-harness-contract` 12/12, `check-closure -All` OK, `gen-index --check` exit 0.
- **La cadena de evidencia es real**: 46 de 47 hashes citados existen; los recientes son commits legitimos con mensaje que nombra la fila.
- **No hay trabajo perdido**: `git status` limpio salvo `?? web/`.
- **Los planes estan disciplinados y se autodescalifican por escrito**: `2026-11-23-release-v0.10.0-gates.md:14` dice literalmente *"Los estados de este fichero NO son fiables"*.
- **Ningun WIP supera 30 dias**: 32 de <=2 dias, 36 de 3-7 dias.
- **El incidente de borrado esta cerrado con detector**: `290df23d0` borro 2 365 ficheros; hoy hay 395 y `repo-integrity` es uno de los 12 checks verdes.

### Numeros

| Metrica | Valor |
|---|---|
| Task files | **395** (230 con `status:`, 165 sin, 119 sin frontmatter) |
| Por frontmatter | completed 150 · complete 7 · active 41 · in-progress 26 · stable 4 · proposed 1 · ninguno 165 |
| Cerrados (union) | **204** · en curso **68** |
| Planes vivos | 3 (1 `active`, 2 `superseded`) + 60 archivados |
| Reviews | 41 md · **0 con veredicto en frontmatter** |
| Incoherencias | 47 frontmatter<->cuerpo · 27 WIP sin registro · 115 fuera de H-04 · 45 cerrados sin verificacion · 3 rutas de skill rotas · 1 hash irresoluble · 2 cascaras |

**Falsos positivos que A4 descarto por su cuenta (6):** un `git cat-file` que daba "0 de 50 hashes" por el escape de `^` en `cmd.exe` (real: 46/47); "63 planes" (contaba `archive/`); "192 IDs sin task file" (el regex capturaba `ADR-0057`, `JSON-RPC`); "296 sin premisa" medido dos veces (348 → 296); ".opencode tiene 4 skills" (migracion documentada); y "4 rutas absolutas" (2 eran `<you>`/`me`; 3 son estado generado de un arbol local-only).

---

## 6. A5 - Workflows y CI

### Hallazgos

**[P0] `Tests Executed (guard)` no es required en `main`**

- Evidencia: ruleset `16844590` (main, 19 contexts) **no incluye** `Tests Executed (guard)`; `23692587` (develop, 15) **si**. Medido en el run `46714624802`: `Clippy Lints` = failure → `Tests (Linux/Windows/macOS)` = **skipped**; el guard fue el unico rojo. **`Secret Scan` no esta en ninguno de los dos rulesets.**
- Por que importa: un `secret-scan` rojo apaga las tres suites, `skipped` cuenta **Success**, y los 19 required quedan verdes. **FIND-787** cerrado en develop y **abierto** en la rama de release.

**[P0] MSRV, Experimental Crates y Miri se saltan en todo PR de dependabot**

- Evidencia: run `46647869601` (PR #293, *"bump the rust-patch group… 10 updates"*) → **`success`**, con `MSRV Check (1.95.0)` (`ci-rust.yml:1040`), `Experimental Crates Check` (`:1269`) y `Miri (UB Detection)` (`:1452`) **`skipped`** por `if: github.actor != 'dependabot[bot]'`. El guard (`:892`) solo itera `Tests (Linux|Windows|macOS)`.
- Por que importa: un bump de dependencia es **exactamente** lo que rompe MSRV y lo que introduce UB.

**[P0] HEAVY y NIGHTLY no arrancan en ningun `pull_request`**

- Evidencia: **26 runs `startup_failure` consecutivos** (17-nov → 1-dic) en `certification.yml` y `nightly.yml`, todos `event=pull_request`, incluido un PR humano. `jobs` = **0**. `actionlint` limpio. Unico rasgo compartido: un job con `uses: ./.github/workflows/ci-gate.yml` **y** `if:` (`certification.yml:95-96`, `nightly.yml:100-101`).
- Por que importa: **`fuzz-pr`** (unico fuzzing pre-merge) y **`agent-eval`** (contrato `FIND-151`: *"regression = NO-GO"*) **nunca se ejecutan antes de mergear**.
- Recomendacion: sustituir el `uses:` por un composite `./.github/actions/ci-gate/action.yml`, y validar con un PR de prueba.

**[P1] `Cross-language conformance` required en main puede no reportar nunca**

- Evidencia: `ci-fleet.yml:40-62` tiene `pull_request.paths:`; con `strict_required_status_checks_policy: true` un PR que no toque esas rutas deja el context **Pending para siempre**. Ademas `parity` (`:196`) lleva el guard de dependabot.

**[P1] `cargo semver-checks` no es required en ningun ruleset**

- Evidencia: `ci-rust.yml:314` (*"gate pre-publish obligatorio"* segun el charter) no aparece en ninguno de los dos rulesets; `ci-gate.yml:62` lo excluye explicitamente.

**[P1] `ci-gate.yml` acepta `skipped` como verde**

- Evidencia: `ci-gate.yml:96` → `success|skipped|neutral) ;;`. Compone con el P0 de dependabot: *"Main is green"* se satisface con gates que **nunca corrieron**.

**[P1] Bypass `always` en ambos rulesets y 0 approvals en `main`**

- Evidencia: `23692587` y `16844590` → `bypass_actors: RepositoryRole(5) always`; `16844590` ademas `User(67725241) always`; `required_approving_review_count: 0`. Y **5 de 15** contexts de develop y **16 de 19** de main **no llevan `integration_id`** → aceptan el status de cualquier App.

**[P2] Miri required en `develop` y ausente en `main`**; **[P2] HEAVY `schedule` cronicamente rojo**; **[P2] duplicacion `certification.yml` <-> `nightly.yml`** (5 familias identicas, 27 + 18 jobs, 2 825 + 980 min de timeout); **[P2] fragile por diseno** (`toolchain: nightly` flotante para Miri required, `brew install rocksdb` sin pin); **[P2] el post-publish no se verifica nunca** (`release-verify.yml` solo `workflow_dispatch`).

### Lo que esta bien

- **`tests-guard`** (`ci-rust.yml:762-905`): el diseno correcto contra skipped-success - juzga upstream **antes** de la rama de skip. **Falta extenderlo, no rehacerlo.**
- **Cero `paths:` en `ci-rust` y `docs-gates`** con el filtro movido a un job `*-scope` fail-open. **El patron que `ci-fleet` debe copiar.**
- **261 de 335 `uses:` pinneados por SHA-40**; cero `@vN`, cero `@main`.
- **Cero `pull_request_target` y cero `workflow_run`**; PyPI y npm publican con **OIDC**.
- **`--no-tests=fail`** donde hay filtros: un `-E` que no matchea se vuelve **rojo**.
- **Cero `continue-on-error` sobre un required** (40+ instancias, todas etiquetadas y fuera de required).
- **`main-ancestry-gate`** hace checkout de `head.sha`, no del merge ref: evita el candado tautologico.

### Numeros

| Metrica | Valor |
|---|---|
| Workflows | 21 · **68 jobs** por push a develop |
| Required | develop **15** · main **19** (faltan Miri y el guard) |
| Satisfacibles por `skipped` | **6** |
| Coste por push | **305,6 runner-min** (Rust 147,6 · Fleet 64,1 · Snapshot 25,8 · Docs 25,4 · Platform 18,4 · Demo 18,8) |
| A 2 pushes/dia | **~10 h de runner/dia** |
| `pull_request` roto | **2 workflows, 26 runs consecutivos** |

---

## 7. A6 - Backlog, roadmap, estrategia y planes

### Hallazgos

**[P0] El plan del release excluye el unico P0 por un choque de vocabulario**

- Evidencia: `docs/dev/plans/backlog-release-v0.10.0.md:15` → *"`FASE-A` (Stranger Test) es un gate humano: entra solo si su severidad es **Critica**"*. `Backlog.md:599` → `FASE-A | 🔴 P0`. `rg` de IDs del plan → 49, **FASE-A ausente**. `ROADMAP.md:63` y `:178` anclan el release a ese gate.
- Por que importa: **el unico P0 del fichero fue filtrado fuera del plan del release** por decir `P0` en una columna que el plan lee como `Critica`. Hoy sigue `Pendiente`.

**[P0] El censo del encabezado esta 35 filas por encima de la realidad**

- Evidencia: `Backlog.md:18` → *"279 filas (263 Pendiente, 11 Parcial…)"*; conteo real **244**. `core-engine.md:1809` (2026-11-27) ya lo declaraba como `NOTICED BUT NOT TOUCHING`.

**[P1] El plan del release esta 78 % muerto y no contiene la ultima ola**

- Evidencia: 49 IDs, **38 ya no existen** en el Backlog; los 10 `FIND-9xx` vivos **no aparecen en ningun plan**.

**[P1] 191 de 244 filas (78 %) no tienen `Medicion:`**

- Evidencia: 53 con / 191 sin. De las 53, **48 traen comando + salida** (esto esta bien).

**[P1] Dos documentos de estrategia anuncian una ventana de release que el owner cancelo el 25-nov**

- Evidencia: `ROADMAP.md:63,178` y `GO_TO_MARKET.md:50` → ventana `2026-12-01`; contra `2026-11-23-release-v0.10.0-gates.md:273,282` (decision del owner, 2026-11-25): *"la ventana del 1-dic deja de aplicar: son ~1-2 semanas"*.

**[P1] `DIST-18` tiene tres estados simultaneos**

- Evidencia: `Backlog.md:89` *"DESBLOQUEADA… se publica en v0.10.0"* vs `backlog-release-v0.10.0.md:76` *"post-1.0.0, congelado"* vs gates plan §8 *"Congelado hasta 1.0.0"*.

**[P1] 47 de 104 secciones del Backlog no tienen ni una fila; 25 nacieron esta semana**

- Recomendacion: borrar los encabezados huerfanos (el registro vive en `avance/`) y que el cierre de una fila borre su seccion cuando queda vacia.

**[P1] Cuatro filas abiertas son la misma causa raiz**

- Evidencia: `FIND-823` (✅ RESUELTO, *"el gate de clippy compila el WORKTREE"*), `FIND-926` (*"el helper verifica DESPUES de crear el commit"*), `FIND-941` (*"tercera puerta del mismo defecto"*), `FIND-942` (*"el fmt del pre-commit juzga el arbol entero"*). Re-ejecutado: `.githooks/pre-commit:123` vs `.githooks/pre-push:299`.
- Recomendacion: una fila paraguas con un helper compartido ("¿que conjunto juzga este gate?"); las otras pasan a hijas.

**[P2] La severidad no es consultable**: 43 filas con `—` (el nivel solo existe en el titulo de seccion) y 5 que usan la escala de prioridad (`P0`/`P1`/`P2`) dentro de Severidad. **Es la causa del P0 #1.**

**[P2] Citas a ficheros inexistentes** en `FIND-174` (`gate-docs.yml`), `FIND-212` (`release-sbom.yml`), `JS-01` (`release-npm-61.yml`), `FIND-193` (`campaign-server.mjs`), `MGR-02` (`CONTRIBUTING.md`) — los cinco no existen. Y `FIND-823` sigue en la tabla activa pese a estar `✅ RESUELTO`.

**[P2] 7 de 12 filas Parcial/MEDIDO no tienen dueno**; `FIND-940` dice literalmente *"sin carril"*.

### Lo que esta bien

- **Las Mediciones son de verdad**: 53 filas con `Medicion:`, **48 con comando en backticks + salida observada**.
- **La cultura de refutar filas existe y esta escrita**: `core-engine.md:1799` cuenta `18 = 4 VIVA + 11 PARCIAL-REAL + 2 CAMBIADA + 1 NO-VERIFICABLE · 0 REFUTADAS`.
- **El gates plan es el mejor artefacto del repo**: §10 con historial cerrado commit por fila, §10.b mide la secuencia real del release en los workflows, §8 separa lo no delegable.
- **La ultima ola esta bien trazada**: un task file por fila, con fechas del mismo dia.

### Numeros

| Metrica | Valor |
|---|---|
| Filas con ID | **244** (encabezado dice 279) |
| Con `Medicion:` | **53** (21,7 %) · sin: **191** |
| Heredado (`FIND-<600` + no-FIND) | **203** (83 %) |
| Secciones / vacias | 104 / **47** |
| Por severidad | Media 128 · Baja 61 · **sin severidad 43** · Alta 6 · Crítica 1 · P1 3 · P0 1 · P2 1 |
| **Cola real (con dueno y plan)** | **23 de 244** |

**Muestreo del backlog heredado (es muestreo, no medicion):** 32 filas revisadas mecanicamente → 28 con todas sus rutas existentes, 0 con todas inexistentes. Sobre las 225 con rutas: 11 (4,9 %) solo citan rutas inexistentes. Pero el barrido manual del 2026-11-27 (n=27) encontro **3 refutadas (11 %) y 9 con cita desmentida por HEAD (33 %)**. **Extrapolacion a 191: ~21 muertas y ~63 con cita rota.** El chequeo mecanico de `archivo:linea` **no lo detecta**: 148 citas comprobadas, 0 fuera de rango.

---

## 8. Hallazgos refutados

**[REFUTADO] A1 - "ni `main` ni `develop` tienen branch protection; el CI rojo no bloquea nada"**

- A1 cito `gh api repos/ness-e/Vantadb/branches/main/protection` → HTTP 404. **Ese endpoint es el de la proteccion clasica; el repo usa rulesets.** Verificado por el orquestador:

| Ruleset | enforcement | reglas | required | strict |
|---|---|---|---|---|
| `main` (`16844590`) | **active** | 4 (incl. `pull_request`) | **19** | si |
| `develop` (`23692587`) | **active** | 3 | **15** | si |

- Lo que **si** es cierto detras del hallazgo: `develop` admite push directo con bypass `always`, **decision del owner del 2026-11-30 con su razon escrita** (regla 14 de `docs/dev/workflow/RULES.md`).

**[REFUTADO] El orquestador - `FIND-933`: "el workspace no declara `[profile.dev]`"**

- Evidencia en contra: `Cargo.toml:760-762` → `[profile.dev]` con `opt-level = 1`, **`debug = 0`**, `strip = "none"` desde `db6ad7f79` (**2026-11-26**); `Cargo.toml:772` → `incremental = false` desde `5a614422e3` (**2026-11-28**). Los 47 GB eran `target/debug/incremental`.
- **El contrato de la fila (`debug = "line-tables-only"`) habria SUBIDO `debug` de 0**: peor que el problema.
- Causa del error: `rg '^\[profile\.(dev|test)\]' Cargo.toml` no devolvio nada en la terminal y se interpreto como ausencia **sin abrir el fichero**. La cazo **A6 re-ejecutando la premisa**. **Fila retirada** en `091cd79d9`.

**[REFUTADO] El orquestador - el golden de la API de `FIND-939`**

- El cierre declaro 4 lineas por insercion ordenada y dejo el veredicto a CI. **El pre-push lo adelanto**: `snapshot: record_cache_warmer_prefetch_hits()` vs `current: record_cache_warmer_prefetch_hit()` — **una `s` de mas**. Regenerado con el pin (`VANTADB_PUBLIC_API_TOOLCHAIN=nightly`, `1.101.0 (2026-10-01)`) y `VANTADB_PUBLIC_API_UPDATE=1`: **1 linea cambiada, 1 borrada**. Corregido en `71e0230b8`.

---

## 9. Los 13 P0, ordenados por lo que desbloquean

| # | P0 | Donde |
|---|---|---|
| 1 | `main` ← `develop`: back-merge del #287 | A1 |
| 2 | `FASE-A` al plan del release (filtro `Critica`/`P0`) | A6 |
| 3 | `mcp init` + README + gate que parsee comandos | A2 |
| 4 | `Tests Executed (guard)` required en `main` | A5 |
| 5 | MSRV/Miri/Experimental en PRs de dependabot | A5 |
| 6 | HEAVY y NIGHTLY en `pull_request` (26 `startup_failure`) | A5 |
| 7 | Mojibake de `docs/index.md` (526 KB, generado) | A3 |
| 8 | `check-structure --budget=40` → 0 | A3 |
| 9 | `malformed-heading`: exigir `# ` | A3 |
| 10 | release-plz sobre `develop` (propone patch con 2 breaking) | A1 |
| 11 | Techos `<0.10.0` de las 9 integraciones | A1 |
| 12 | `mcp_init.rs:272` emite argv que la CLI rechaza | A2 |
| 13 | El perfil `brain` exige una version no publicada | A2 |

---

## 10. Plan de estabilizacion recomendado

| Orden | Que | Coste | Por que |
|---|---|---|---|
| **1** | Saneamiento del Backlog (censo generado, 47 secciones vacias, 43 severidades, citas muertas) | 0,5 d | Mientras el encabezado mienta 35 filas, **todo triaje hereda el error** |
| **2** | Las 4 puertas del harness (`926`, `941`, `942`, `940`) con **un helper comun** | ~1 d | **Bloquean commits y pushes ajenos hoy** |
| **3** | `mcp init` + README + gate de comandos | 1 d | Es el 100 % del onboarding |
| **4** | Back-merge `main ← develop` | 1-2 h + conflictos | Prerrequisito de **cualquier** release |
| **5** | `FASE-A` | 2 d | El unico gate humano del release, y vencio el 2026-12-01 |
| **6** | CI: los tres P0 (guard en main, dependabot, HEAVY en PR) | 1 d | Hoy el CI **certifica verde sin medir** |

---

## 11. Lo que NO hay que tocar

- **El motor**: `FIND-932` (hibrida -19,5 %), `FIND-936` (0 → 2 100 aciertos), `FIND-939` (telemetria con 3/3 mutaciones detectadas), `FIND-917` (medido, recall identico).
- **`docs/user/operations/`**: 22 runbooks reales.
- **`SURFACE_MANIFEST.md`** (100 % reconciliado), **`COMPATIBILITY.md`** en su forma, **`QUICKSTART.md`**.
- **`tests-guard`**, **`rust-scope`**, **`main-ancestry-gate`**.
- **Los tags y las versiones**: sincronizados en los cuatro registros, que es lo mas caro de recuperar cuando se rompe.

---

## Anexo - Como se verifico

- **Solo lectura**: ningun auditor modifico, commiteo ni compilo. Los builds se verificaron en serie con el pre-push del commit final (`fmt`, `clippy`, `audit`, `deny`, `nextest`, `public_api`, `downstream`).
- **Scope disjunto** por agente: A1 (repo/ramas/paquetes) · A2 (README/entrada) · A3 (`docs/`) · A4 (`docs/dev/`) · A5 (CI) · A6 (Backlog/estrategia).
- **Regla de refutacion**: cada auditor debia descartar sus propios falsos positivos y declararlos. A4 descarto **6**; A3 y A6 declararon explicitamente lo que no pudieron verificar.
- **Verificacion cruzada**: el orquestador re-ejecuto las premisas de dos hallazgos P0 (la proteccion de ramas y `FIND-933`) y **ambas se refutaron**, una de ellas contra una fila propia.
