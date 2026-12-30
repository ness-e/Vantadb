---
title: "FIND-298: ingestores html/pdf/docx"
kind: task
status: completed
description: "html entra sin dep nueva y pdf/docx tienen decisión (Gate D o FIND) con registry y tests"
---

# FIND-298: ingestores html/pdf/docx

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-18-backlog-codigo-workspace-7.md](../plans/2026-12-18-backlog-codigo-workspace-7.md) (Task 6, wave 1)
- **Fuente:** `docs/dev/Backlog.md` fila `FIND-298` (línea 178) / plan file Task 6
- **Esfuerzo:** 🟠 1-2sem (fila) — corte entregable de 3d: html nativo + decisión pdf/docx
- **Prioridad:** 🟡 Media
- **Tipo:** Rust
- **Turns estimados:** 18
- **Medición:** `rg -ni 'html|pdf|docx' src/wiki/ingestors.rs` → 6 hits (briefing de Paso 0; re-medido por el review en HEAD: 5 líneas / 10 matches), todos doc-comments, 0 impl; `rg -n 'html2text|pdf-extract|docx|quick-xml|flate2' Cargo.lock` → vacío
- **Creado:** 2026-12-18T21:25
- **last-synced:** 2026-12-18T23:30
- **Estado (task status):** ✅ COMPLETED
- **Incógnitas (uphill):** 0 abiertas (Paso 0 medido por el orquestador: registry de 4, dispatch por extensión exacta, descarte silencioso, 0 deps de parser en lock)
- **Pendientes (downhill):** 0 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/wiki/sources.rs` (`scan_local_sources` acepta por `default_ingestors()`), `src/wiki/mod.rs` (re-exports), `vanta-memory/src/ingest/worker.rs:177` y `vanta-memory/src/ingest/auto_sync.rs:164` (consumen `scan_local_sources`), `tests/wiki_ingestors.rs` |
| Callees | `src/wiki/chunker.rs` (`chunk_text`), `src/wiki/sources.rs` (`collect_text_files`, `SOURCE_CHAR_BUDGET`), `src/sdk/types` (`MemoryInput`, `Value`), `src/error.rs` (`Error`, `Result`) |
| Implicaciones | Superficie pública +1 struct (`HtmlIngestor`) y su re-export → `tests/api/public-api.txt` se regenera. `.html`/`.htm` pasan a aceptarse en todo scan local (vanta-memory los ingerirá como **markup crudo**: su path no dispatcha al ingestor — ver `FIND-1109`). Contrato de proveniencia y presupuesto del scan intactos. Sin dependencia nueva (`Cargo.toml` no se toca). pdf/docx siguen fuera: decisión registrada en `FIND-1108`. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/wiki/ingestors.rs` (1126 L), `src/wiki/sources.rs` (547 L), `src/wiki/mod.rs` (39 L), `Cargo.toml` (800 L), `src/wiki/chunker.rs` (260 L), `tests/wiki_ingestors.rs` (225 L), `tests/api/public_api.rs` (331 L)
- **Archivos referenciados hacia dentro (imports/includes/dependencias):** `ingestors.rs` → `chunker::{chunk_text, DEFAULT_*}` · `sources::{collect_text_files, SOURCE_CHAR_BUDGET}` · `sdk::types::{MemoryInput, Value}` · `error::Result`; `sources.rs` → `gitignore` · `ingestors::default_ingestors` · `error::{Error, Result}`; `mod.rs` → re-exports de ambos módulos.
- **Archivos que referencian a los editados (referencias entrantes):** `codegraph_codegraph_explore` (62 símbolos, 5 archivos; `default_ingestors` 11 callers, `scan_ingestable_sources` 10) + `rg` (45 hits): `tests/wiki_ingestors.rs`, `src/wiki/{sources,mod}.rs`, `vanta-memory/src/ingest/{worker.rs:177,auto_sync.rs:164}`.
- **Veredicto impacto:** medio. No se rompe ningún contrato si: (1) `HtmlIngestor` delega en `TxtIngestor.ingest` (proveniencia `source`/`page`/`chunk` + keys `{file}#{chunk}` idénticas), (2) el registro sigue siendo la única fuente de aceptación, (3) el snapshot `public-api.txt` se regenera con el nightly pineado (`nightly-2026-10-01`, `ci-rust.yml:516,641`), (4) el parseo queda acotado (`SOURCE_CHAR_BUDGET` × 8) y sin panic. Riesgo nuevo acotado: todo html del árbol escaneado ahora se lee e ingiere (antes se descartaba en `accept`), incluido el path de vanta-memory.

## Contrato

"cargo nextest run -p vantadb wiki pasa y html entra en default_ingestors() sin dep nueva; pdf/docx quedan con decisión registrada (FIND-1108) y test de no-aceptación; public-api.txt regenerado con nightly-2026-10-01."

## Spec (SDD — obligatoria si Phase 1b detectó feature-add/símbolos públicos)

> Phase 1b dispara: se agrega `pub struct HtmlIngestor` + re-export público. Gate D: el plan fija la superficie (`HtmlIngestor{ext:[html,htm]}` → delega en `TxtIngestor.ingest`, re-export en `mod.rs:27-29`) y fue aprobado por el owner → GO por plan, sin ronda nueva. Las decisiones abiertas se resuelven por evidencia:

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Parser html | std state machine (lineal, revisable) / nom 7 (ya dep directa `Cargo.toml:85`) | std | ✅ decidido-por-evidencia: el scan es lineal (texto/tag/comentario/raw-text) y los combinadores serían más máquina que lógica; nom sigue siendo dep usada por `parser/` (ref: `Cargo.toml:85`, `src/parser/lexer.rs:7`) |
| 2 | Decodificación de entidades | dep nueva (`html-escape`) / tabla mínima + numéricas, 1 pasada no recursiva | tabla mínima | ✅ decidido-por-evidencia: sin dep nueva; no-recursiva por construcción (`&amp;lt;` → `&lt;`, nunca `<`) ⇒ sin expansion bomb |
| 3 | Título | ignorarlo / primer `<title>` a metadata plana `title` | metadata `title` | ✅ decidido-por-evidencia: `MdIngestor` ya estampa `title` desde frontmatter (`src/wiki/ingestors.rs:252-256`) |
| 4 | Cota de entrada | confiar en el scan budget / cap antes del parseo | cap | ✅ decidido-por-evidencia: el budget del scan es sobre payload emitido (`sources.rs:16-18`), no sobre el parseo; cap = `SOURCE_CHAR_BUDGET × 8` (markup infla 5-10× sobre el texto) |
| 5 | Panic del parser | dejarlo propagar / `catch_unwind` → `Err` (el scan saltea el archivo) | catch_unwind | ✅ decidido-por-evidencia: risk register del plan (parser panic tumba el proceso); `Err` por archivo es el contrato documentado (`ingestors.rs:67-68`) |
| 6 | pdf/docx | implementarlas / documentar propuesta + `FIND` | FIND | ✅ decidido-por-evidencia: exigen dep nueva (`pdf-extract` / `zip`+`quick-xml`) ⇒ Gate D; `Cargo.lock` sin ellas. Propuesta completa en Notas y fila `FIND-1108` |
| 7 | Orden del registry | intercalar html / append tras md | append | ✅ decidido-por-evidencia: el orden es de costo declarado (`ingestors.rs:595`) y html es el más caro de los soportados |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** proveniencia obligatoria `source`/`page`/`chunk` y keys `{file}#{chunk}` (html delega en `TxtIngestor.ingest`); `default_ingestors()` sigue siendo la única fuente de aceptación del scan (`sources.rs:88-90`); `SOURCE_CHAR_BUDGET` mantiene su semántica post-chunk con truncación declarada; sin dependencias nuevas (`Cargo.toml` intacto); el descarte de pdf/docx sigue siendo un skip (nunca error) pero ya no silencioso.
- **Comandos de verificación:** `cargo nextest run -p vantadb wiki` ✅ · `cargo nextest run -p vantadb --test wiki_ingestors` ✅ · `VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01 cargo nextest run -p vantadb --test public_api --run-ignored ignored-only` ✅ · `cargo clippy -p vantadb --all-targets -- -D warnings` ✅ · `cargo fmt --check` ✅
- **Deuda pendiente:** pdf/docx no soportados (`FIND-1108`, propuesta + Gate D); el parser html es un subset declarado: sin detección de charset, sin DOM/CSS, entidades no recursivas, sin preservar `<pre>`, y el read del archivo sigue sin cota de tamaño propia (el cap aplica al parseo).

## Recitation (canónico — estructura única)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-298: ingestores html/pdf/docx` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ IN PROGRESS · `FAILED` ↔ ❌ FAILED |
| `nextAction` | Próximo step ⬜ PENDING (archivo + comando) |
| `contract` | `## Contrato` + `## Invariantes de dominio` + evidencia/artefactos |
| `nextTask` | siguiente tarea del plan file |

## Deuda técnica (Regla 6 — MUST)

**Saldo neto de deuda por PR:** Deuda registrada (≤0, justificada en Notas)

- **Deuda registrada:** `FIND-1108` (pdf/docx requieren parser deps + Gate D) — moneda de pago: html entra nativo sin dep nueva, con cota de entrada y contención de panic, y el descarte de pdf/docx deja de ser silencioso.

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Contrato verificable + `cargo nextest run -p vantadb wiki` + `--test wiki_ingestors` + public-api regenerado/verificado + fmt/clippy |
| **Commit** | Commit atómico, conventional (`feat:`), `git diff` limpio, verificación mecánica (nunca auto-reporte) |
| **Release** | N/A: sin cambio user-visible de release (justificado en Notas) — el snapshot public-api es el rail |

## Herramientas necesarias
- Terminal Rust (`cargo check`/`clippy`/`nextest`) en Windows/pwsh
- `codegraph_codegraph_explore` (blast radius) y `codebase-memory-mcp` (índice)
- Toolchain `nightly-2026-10-01` (regenerar `tests/api/public-api.txt`)

**Skills cargadas (SDP):** `campaign-executor` (base type Rust core) · `progreso` (base) · `ponytail` (base) · `source-driven-development` (base) · `doubt-driven-development` (base) · `incremental-implementation` (lifecycle BUILD) · `test-driven-development` (lifecycle BUILD) · `context-engineering` (lifecycle BUILD)

## Investigation Notes
- `nom = "7"` ya es dependencia directa (`Cargo.toml:85`) y se usa en `src/parser/` y `src/executor.rs`. Se eligió std puro: una máquina de estados lineal de 5 estados es más corta y revisable que combinadores; el plan acepta std/nom.
- **Seguridad de entidades:** el decode es de una sola pasada y no recursivo (`&amp;lt;` → `&lt;`, no `<`); una referencia numérica produce como máximo 1 char y una nombrada ≤2 → la salida nunca crece sobre la entrada. Sin DTD, sin entidades custom ⇒ sin billion-laughs.
- **Cota de entrada:** `HTML_MAX_INPUT_CHARS = SOURCE_CHAR_BUDGET × 8` (224k chars) se aplica ANTES del parseo; la truncación es declarada, igual que el budget del scan. El read del archivo sigue viniendo de `collect_text_files` (sin cota propia): deuda declarada, no se toca el path compartido.
- **Contención de panic:** `catch_unwind(AssertUnwindSafe(·))` alrededor del parseo; `Err(InvalidInput)` por archivo ⇒ el scan lo saltea con warn. Bajo `panic = "abort"` el guard es no-op (documentado en el código).
- **TDD cazó 2 bugs reales antes del cierre:** (1) la rama de quote del estado `Tag` no avanzaba `pos` → loop infinito con `<div class="x` (el test `malformed_html_never_panics` lo midió: 900s de CPU; corregido avanzando `pos` en ambas ramas de quote); (2) `starts_closing_tag` comparaba desde el índice 1 (incluía `/`) → `</title`/`</script>` nunca cerraban; corregido a `2..2+name.len()` con boundary de tag (`</scriptx>` no cierra `script`).
- **Descarte pdf/docx:** se mantiene el skip (nunca error), pero el walker ahora emite `tracing::warn!` para `.pdf`/`.docx` no aceptados (antes: `debug!` genérico). Sin lógica de formato en el dispatch.
- **vanta-memory (gap declarado, FIND-1109):** `worker.rs:177` y `auto_sync.rs:164` consumen `scan_local_sources`, que devuelve **contenido crudo** (no dispatcha a `Ingestor::ingest`). Con html en el registry, esos paths ahora LEEN `.html` y mandan el markup crudo a `chunk_text` + extracción LLM (script/style/comentarios incluidos) y consumen el budget de 28k compartido. No es un cambio de contrato de este task (el contrato es la ingesta vía `scan_ingestable_sources`) pero es una consecuencia real: fila `FIND-1109` para enrutar ese path por el registry o excluir html hasta entonces.
- **docx = zip + xml:** un zip-bomb de 1 KB puede descomprimir a GB; cualquier implementación futura DEBE chequear el tamaño descomprimido por entrada ANTES de leer. **pdf:** streams comprimidos (flate) ⇒ decompression bomb + parser de terceros sobre input adversarial (panic/OOM histórico en `lopdf`/`pdf-extract`).
- **Sin documentación en `docs/api/` para wiki ingestors** (`glob docs/api/*wiki*` → vacío): el rustdoc del módulo es la doc pública; no hay página que sincronizar (Regla 3 evaluada).

## Incógnitas (uphill) vs Pendientes (downhill) — P2-03

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — el Paso 0 midió registry, dispatch, descarte y deps |
| Pendientes de ejecución (downhill) | 0 steps |
| % completado | 100% |

## Fases explícitas — SECURITY | PERFORMANCE (P2-07)

- [x] **SECURITY** — aplica: html es input no confiable. Mitigaciones en el diseño: cap de entrada antes del parseo, decode no recursivo, `catch_unwind`, skip de `script`/`style`/comentarios, sin `unsafe`, sin deps nuevas. Checklist de `security-and-hardening`: validación de entrada ✅ · sin secretos/auth ✅ · sin FFI ✅ · sin red ✅ · sin sinks de ejecución (el texto se persiste, no se interpreta) ✅ · límites de consumo (DoS) ✅ cap + O(n) · errores sin internals expuestos ✅ (`InvalidInput` con el path del archivo).
- [ ] **PERFORMANCE** — no aplica: no es hot path de búsqueda/indexación; el stripper es O(n) lineal con buffers acotados por el cap. HTML se procesa una vez por scan.

## OCR delegation (advisory, input del reviewer)

`pwsh dev-tools/ocr-review.ps1 -Format json` → spec `ocr-delegate/v1`: 4 archivos revisables (`src/wiki/{ingestors,mod,sources}.rs`, `docs/pipeline-state.json` ajeno), 2 rule groups (Rust Review Principles para los `.rs`; JSON para el state ajeno). Revisión contra Rust Review Principles: **sin Critical/High**. Notas: sin `unwrap`/`expect`/`panic!` en path de producción (R-3 core-engine); slices UTF-8 siempre sobre boundaries verificados (`rest.get(..)` antes de indexar, `;`/`<`/`>` ASCII); sin `unsafe`; sin locks ni estado compartido; parseo O(n) y buffers capados; única asignación por entidad (`decode_entity → String`) en un path no caliente (ponytail: `Cow` si alguna vez se perfila).

## Steps

### Step 1: RED — tests unitarios de HtmlIngestor
- **Archivos:** `src/wiki/ingestors.rs`
- **Acción:** escribir los tests del módulo antes de la implementación: strip de tags + decode de entidades + título, entidades no recursivas, html malformado no panickea, solo-markup → 0 chunks, cap de entrada, dispatch del registry (html/htm sí; pdf/docx no).
- **Verify:** `cargo nextest run -p vantadb --lib wiki::ingestors` → falla por compilación (el tipo no existe) = RED
- **Estado:** ✅ COMPLETED (RED: 9 errores de compilación `cannot find value HtmlIngestor` / `HTML_MAX_INPUT_CHARS`)

### Step 2: GREEN — HtmlIngestor (máquina de estados + entidades + cap + panic guard)
- **Archivos:** `src/wiki/ingestors.rs`
- **Acción:** implementar `HtmlIngestor`, `parse_html`, `decode_entity`, `normalize_html_text`, `truncate_chars`; registrar en `default_ingestors()` (append) y actualizar doc-comments.
- **Verify:** `cargo nextest run -p vantadb --lib wiki::ingestors` ✅
- **Estado:** ✅ COMPLETED (22/22 PASS tras los fixes de review: title capado, quote solo tras `=`, `&#+65;` literal; el RED cazó un loop infinito real en la rama quote del `Tag` y el índice de `starts_closing_tag`)

### Step 3: Re-export público + warning de descarte pdf/docx
- **Archivos:** `src/wiki/mod.rs`, `src/wiki/sources.rs`
- **Acción:** re-exportar `HtmlIngestor` en `mod.rs`; en `walk_files` emitir `warn!` para `.pdf`/`.docx` no aceptados (el resto sigue `debug!`).
- **Verify:** `cargo check -p vantadb` ✅ · `cargo nextest run -p vantadb wiki`
- **Estado:** ✅ COMPLETED (código; `cargo check` implícito en el build del test)

### Step 4: Test de integración del registry
- **Archivos:** `tests/wiki_ingestors.rs`
- **Acción:** e2e: `.html`/`.htm` se escanean con proveniencia + título + entidades decodificadas; `.pdf`/`.docx` NO se aceptan.
- **Verify:** `cargo nextest run -p vantadb --test wiki_ingestors` ✅
- **Estado:** ✅ COMPLETED (5/5 PASS, incluye `html_sources_are_scanned_and_pdf_docx_are_not`)

### Step 5: public-api snapshot
- **Archivos:** `tests/api/public-api.txt`
- **Acción:** regenerar con `VANTADB_PUBLIC_API_UPDATE=1` + `VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01`; verificar sin UPDATE.
- **Verify:** `VANTADB_PUBLIC_API_TOOLCHAIN=nightly-2026-10-01 cargo nextest run -p vantadb --test public_api --run-ignored ignored-only` ✅
- **Estado:** ✅ COMPLETED (+238 líneas: 28 de `HtmlIngestor`, 210 de drift preexistente del golden en HEAD — ver Notas)

### Step 6: Verify full + review + commit
- **Archivos:** `docs/dev/tasks/FIND-298.md`, `docs/dev/Backlog.md` (filas FIND-1108/1109)
- **Acción:** `fmt`/`clippy`/`nextest` scoped, DoD, review por agente distinto (P2-01, 2 rondas), commit local con `git-commit-isolated.ps1`.
- **Verify:** `cargo fmt --check` ✅ · `cargo clippy -p vantadb --all-targets -- -D warnings` ✅ · `cargo nextest run -p vantadb wiki` ✅ (60/60) · `cargo doc -p vantadb --no-deps` → 10 warnings, todos preexistentes (0 propios: ningún `HtmlIngestor`/helper nuevo en la lista)
- **Estado:** ✅ COMPLETED (commit local `9b95b1db7`; review ronda 2 ✅ APPROVE)

## Dependencias
- Ninguna: wave 1, sin prerequisito declarado en el plan.

## Review (GATE — agente distinto, P2-01)

> Lo ejecuta un agente DISTINTO al implementador. Sin esto registrado, la tarea no está COMPLETED.

- **Revisor:** vanta-review (subagente independiente, contexto fresco, sesión `ses_d73d5aff3ffekAtF4D78FNwXiH`)
- **Premisa (H-07):** confirmada en sustancia por el revisor re-ejecutando las mediciones: `git show HEAD:src/wiki/ingestors.rs | rg -ni 'html|pdf|docx'` → 5 líneas / 10 matches, todas doc-comments, 0 impl (el Paso 0 decía "6 hits": corregido en Metadata); `rg -n 'pdf-extract|docx|quick-xml|flate2' Cargo.lock` → vacío; `git diff --stat -- Cargo.toml Cargo.lock` → vacío; `git show HEAD:tests/api/public-api.txt | Select-String ModelLocation` → vacío ⇒ el drift de ~210 líneas es preexistente.
- **Enfoque:** ronda 1 = 🔴 **changes-required** (el approach de html nativo quedó aprobado; los required fueron de la implementación y del task file).
- **Cómo se probó:** verificación sobre el árbol real (rg sobre HEAD, diff del golden, `git show`); no re-ejecutó nextest para evitar rebuild y el veredicto no dependió de eso. Conteos declarados cuadran con el árbol (20 `#[test]` en `ingestors.rs`, 5 en `tests/wiki_ingestors.rs`).
- **Hallazgos ronda 1 y triage:**
  - **R1** `scan_local_sources` devuelve html crudo a vanta-memory (sin stripping) → **FIND-1109** + nota de impacto corregida (decisión registrada: follow-up; el contrato de esta tarea es la ingesta vía `scan_ingestable_sources`).
  - **R2** `title` sin cota y duplicado por chunk → **FIX** `TITLE_MAX_CHARS = 256` en `normalize_title` + test de `<title>` sin cerrar.
  - **R3** task file inconsistente (Step 5 duplicado, % desactualizado) → **FIX**.
  - **R4** cambios ajenos en el árbol → se excluyen del commit (solo rutas de FIND-298).
  - **O5** quote demasiado eager en `Tag` → **FIX** quote solo si `buf.trim_end().ends_with('=')` + test `<div title=it's>`.
  - **Nit** `&#+65;` decodificaba por el `+` de `from_str_radix` → **FIX** guard de `+` + assertion.
  - **Nit** asimetría de case en el warning pdf/docx y "6 hits" → documentados (la aceptación exact-case es contrato existente, `ingestors.rs:52-54`).
- **Checklist anti-hábitos tóxicos** (verificado por el revisor en ronda 1):
  - [x] No inventar salidas de comandos/herramientas que no se ejecutaron
  - [x] No saltarse la clarificación por "ya sé qué quiere"
  - [x] No declarar done sin verificar contra los acceptance criteria
  - [x] No ignorar fallos ni reportar "todo OK" cuando hubo fallo parcial (el veredicto fue changes-required)
  - [x] No hacer un solo intento de búsqueda y darlo por saturado
  - [x] No copiar sin citar ni presentar supuestos propios como evidencia
  - [x] No reintentar en bucle sin diagnóstico
  - [x] No dejar huérfanos los pasos: cada paso conectado al objetivo
  - [x] No degradar el chequeo de errores en paths de dinero/seguridad
  - [x] No gastar presupuesto infinito; paradas explícitas
  - [x] Verificar cobertura SDP (v3): las 8 skills cargadas cubren el dominio (Rust core + BUILD lifecycle)
- **Veredicto:** ronda 1 ❌ cambios requeridos → **ronda 2 ✅ APPROVE** (condicionado al cierre: commit aislado a rutas de FIND-298 y veredicto registrado; ambos hechos acá).
- **Nits de ronda 2 (no bloqueantes):** counts de Steps refrescados (22/22, 60/60) · Step 6 incluye FIND-1109 · Blast Radius dice "markup crudo" · subset declarado del quote heuristic: las quotes solo se reconocen tras `=` (un `>` dentro de un identificador `PUBLIC "…"` de DOCTYPE ya no queda protegido; caso prácticamente inexistente) · `normalize_title` hace un `join` transitorio ≤224k chars antes de capar (acotado por el cap; sin acción).

## Notas
- **Gate D:** el plan fija la superficie pública (`HtmlIngestor` + re-export) y fue aprobado → GO por plan; no se re-pregunta.
- **Propuesta pdf/docx (Gate D, NO implementadas):**
  - **pdf** → `pdf-extract` (MIT) sobre `lopdf` (MIT): extrae texto por página ⇒ `page` real en proveniencia (el contrato de metadata ya lo contempla: `META_PAGE` "a pdf ingestor will emit real page numbers", `ingestors.rs:39-40`). Riesgo: parser de terceros sobre input adversarial (panic/OOM), streams comprimidos ⇒ decompression bomb; mitigación: cap de bytes descomprimidos, `catch_unwind`, y `spawn` con stack propio si el parser recursa.
  - **docx** → `zip` (MIT) + `quick-xml` (MIT): es un zip con `word/document.xml`. Riesgo principal: **zip-bomb** (tamaño descomprimido declarado ≠ real); mitigación obligatoria: límite por entrada y total ANTES de leer (`ZipFile::size()`), rechazo de entradas con ratio anómalo, y entidades XML sin DTD.
  - Licencias compatibles con `deny.toml` (MIT/Apache-2.0), pero ambas son **dep nueva + superficie wasm** ⇒ Gate D del owner. Registradas en `FIND-1108`.
- **Release N/A:** cambio de librería interna sin comportamiento user-visible fuera de la ingesta; el snapshot public-api es el rail de compatibilidad.
- **WIP del server:** el contador está inflado por task files archivados (bug conocido); el orquestador asignó la tarea y el claim MCP puede rechazar. El cierre documental vive en este task file.
- **NOTICED BUT NOT TOUCHING:** `docs/api/MCP.md:683` describe `wiki_ingest` como "local markdown" aunque el registry ya aceptaba txt/json/csv/md desde MEMG-08 y ahora también html; fuera de la zona, no se toca (candidato a triage del orquestador).
- **Backlog:** se agregó la fila `FIND-1108` (decisión pdf/docx). La fila `FIND-298` NO se eliminó: las tareas ya completadas de esta campaña (`FIND-217`, `FIND-166`, `FIND-280`) conservan la suya, así que la migración la hace el cierre de campaña.
- **public-api drift (medido):** el golden de HEAD estaba stale: `git show HEAD:tests/api/public-api.txt | rg ModelLocation` → 0, `rg HtmlIngestor` → 0; la regeneración agrega 238 líneas, de las cuales 28 son `HtmlIngestor` y 210 son superficie ya commiteada en HEAD (`ModelLocation`, importers `agents_md/aimem/amp`, `verify_wal_chain`, `quarantine_by/reason`, …). No se puede regenerar "solo lo mío": el test compara la superficie completa. El drift preexistente queda absorbido por esta regeneración (el golden ahora coincide con HEAD + FIND-298).
