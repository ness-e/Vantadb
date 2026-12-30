---
title: "FIND-175: telemetría local del install-loop"
kind: task
status: completed
description: "En src/telemetry.rs: enum cerrado de 3 eventos del install-loop (install_completed/first_recall/fallback_used), campos whitelisted, escritor JSONL local best-effort con cap 1 MiB, sin red y opt-out DO_NOT_TRACK/VANTADB_TELEMETRY=0; install scripts y fallback de embeddings emiten. first_recall sin call site (fuera de zona) y O2/O3 quedan FIND del owner."
---

# FIND-175: telemetría local del install-loop

## Metadata
- **Plan file:** [docs/dev/plans/2026-12-17-backlog-codigo-workspace-5.md](../plans/2026-12-17-backlog-codigo-workspace-5.md)
- **Fuente:** plan file task 10 (FIND-175) · Backlog fila FIND-175 · item 2 del code-follow-up DEF-08
- **Esfuerzo:** 🟡 1d
- **Prioridad:** 🟡 Media
- **Tipo:** Rust
- **Turns estimados:** 15-30
- **Medición:** `rg -c 'install_completed|first_recall|fallback_used' src/` → `0` (no implementado, HEAD); `rg -n 'VANTADB_TELEMETRY' src/telemetry.rs` → HEAD `:5,59,88` (la fila del plan citaba `:5,58-59,87-88`: desactualizado)
- **Creado:** 2026-12-17T00:00
- **last-synced:** 2026-12-17T00:00
- **Estado (task status):** ⏳ IN PROGRESS
- **Incógnitas (uphill):** 0 abiertas (O2/O3 se resuelven como FIND documentado: ver Spec filas 9-10)
- **Pendientes (downhill):** 6 steps

## Blast Radius

| Dirección | Módulos |
|-----------|---------|
| Callers | `src/metrics/diagnostics.rs:101` (único consumidor de `is_telemetry_enabled`) |
| Callees | `src/telemetry.rs` (serde), `src/utils/mod.rs` (`env_chain`/`env_value`), `src/llm.rs` (warn sites `fallback = true`), `scripts/install.{ps1,sh}` |
| Implicaciones | No cambia la semántica existente de opt-in remoto (`is_telemetry_enabled*` intacta); agrega modelo de 3 eventos + escritor JSONL local. Sin red. Sin cambios de wire del motor. Los install scripts agregan un append best-effort a `~/.vantadb/telemetry-events.jsonl`. |

## Impacto mapeado (Regla 0)

- **Archivos leídos (completos):** `src/telemetry.rs` (149 L), `scripts/install.ps1` (203 L), `scripts/install.sh` (249 L), `src/llm.rs` (2209 L, completo en tramos).
- **Archivos referenciados hacia dentro:** `src/metrics/diagnostics.rs:101,109-117` (`is_telemetry_enabled*`); `src/lib.rs:170-171` (`pub mod telemetry`); `src/utils/mod.rs:36-51` (`env_value`/`env_chain`); `src/config.rs:625-633` (`home_data_dir` privado → no reutilizable sin editar fuera de zona).
- **Archivos que referencian a los editados:** grep `crate::telemetry` → solo `src/metrics/diagnostics.rs`; grep `install.ps1`/`install.sh` → docs de instalación (`docs/user/QUICKSTART.md`, `DISTRIBUTION.md`) que citan el one-liner, sin contrato de flags que cambie.
- **Veredicto impacto:** bajo. La API existente no se toca (solo se agrega); los scripts agregan un efecto lateral local best-effort que no puede tumbar la instalación; `src/llm.rs` agrega una llamada al lado de warns existentes.

## Contrato
"existe logging local JSONL (opt-in de red, sin contenido de usuario) para los 3 eventos con campos whitelisted" → verificación (re-ejecutada al cerrar):
`cargo test --lib telemetry` ✅ 18/18 · `cargo nextest run -p vantadb --lib -E 'test(telemetry)'` ✅ 18/18 · `cargo clippy -p vantadb --all-targets -- -D warnings` ✅ · `cargo fmt --check` ✅ · `rg -c 'install_completed|first_recall|fallback_used' src/` → 14 (`src/llm.rs:1` + `src/telemetry.rs:13`; antes 0) · extra: `cargo check --features embed-local` ✅ y `nextest --features embed-local -E 'test(note_fallback)'` ✅.

## Spec (SDD)

> Feature-add detectada (Phase 1b): `pub` enum/fn nuevos en `vantadb::telemetry` (símbolos públicos nuevos).

| # | Decisión | Opciones (+tradeoff) | Default recomendado | Resuelto |
|---|----------|----------------------|--------------------|----------|
| 1 | Hogar del modelo de eventos | A: extender `src/telemetry.rs` / B: módulo nuevo | A | ✅ decidido-por-evidencia: el plan lo fija ("reusar src/telemetry.rs") y `src/lib.rs:171` ya lo expone |
| 2 | Gate del logging local | A: default ON solo-local + opt-out (`DO_NOT_TRACK`, `VANTADB_TELEMETRY=0`) / B: reusar `is_telemetry_enabled` (default OFF) | A | ✅ decidido-por-evidencia: `DISTRIBUTION.md:222-223` (regla 2 "local first") + acceptance "DO_NOT_TRACK/VANTADB_TELEMETRY=0 desactivan"; B contradice la regla 2 |
| 3 | Envío por red | A: ninguno en este slice (sin código de red; O2 correlación y O3 consent sin resolver) / B: upload opt-in | A | ✅ decidido-por-evidencia: `DISTRIBUTION.md:218-221` exige consentimiento explícito y revocable; O3 (consent/revocación/retención) queda FIND documentado |
| 4 | Correlación | A: ninguna (sin nonce) / B: nonce per-run | A | ✅ decidido-por-evidencia: `DISTRIBUTION.md:224-227` regla 3 ata el nonce a cada transmisión; sin transmisión no hay nonce; O2 queda FIND documentado |
| 5 | Crecimiento del JSONL | A: cap duro 1 MiB, deja de escribir al alcanzarlo / B: sin tope | A | ✅ decidido: `.opencode/rules/memory-budget.md` regla 4 (cap declarado) y riesgo #3 del plan |
| 6 | Campo `surface` de `fallback_used` | A: `Option<FallbackSurface>` (el core no sabe si corre en CLI o MCP) / B: default `cli` | A | ✅ decidido-por-evidencia: nunca fabricar un dato; el enum cerrado queda disponible para la superficie que sí lo sepa |
| 7 | Emisión desde install scripts | A: los scripts escriben la línea JSONL (campos constantes + versión sanitizada) / B: invocar la CLI (fuera de zona) | A | ✅ decidido-por-evidencia: zona = scripts; un CLI subcommand no está en la zona de esta tarea |
| 8 | Supresión de duplicados | A: una emisión por variante de `fallback_used` por proceso (bitmask atómico) / B: emitir en cada warn | A | ✅ decidido-por-evidencia: `warm_local` no cachea el estado degradado (`src/llm.rs:425-450`) → sin dedupe el JSONL crece por embed |
| 9 | O2 correlación server-side | A: FIND documentado / B: nonce per-run persistido | A | ✅ decidido: persistir un nonce contradice la regla 3 ("discarded after send"); sin transmisión no hay nonce |
| 10 | O3 semántica local/consent (cuándo se escribe, superficie de consent/revocación, borrado, retención remota) | A: FIND documentado, defaults del spec / B: inventar superficie de consentimiento | A | ✅ decidido: `DISTRIBUTION.md:234-237` exige pin de superficie; sin decisión del owner no se inventa. El comando de borrado sí queda documentado (módulo + aviso del installer) |

## Invariantes de dominio (handoff — MUST)

- **Invariantes a preservar:** (a) el logging local NUNCA transmite: sin sockets, sin HTTP, sin URLs en `src/telemetry.rs`; (b) jamás contenido de usuario: solo enums cerrados, `&'static str` de consts y `u64`; (c) el append es best-effort: nunca paniquea ni propaga error al caller; (d) `is_telemetry_enabled_from` (opt-in remoto) conserva su semántica exacta (diagnostics depende de ella); (e) `DO_NOT_TRACK` / `VANTADB_TELEMETRY=0` desactivan el logging local.
- **Comandos de verificación:** `cargo test --lib telemetry` · `cargo nextest run -p vantadb -E 'test(telemetry)'` · `cargo clippy -p vantadb --all-targets -- -D warnings` · `cargo fmt --check` · `powershell -File scripts/install.ps1 -DryRun` · `sh -n scripts/install.sh`.
- **Deuda pendiente:** wiring de `first_recall` (vive en el recall path de `vanta-memory` / `src/metrics/core/mod.rs:717`, fuera de la zona) → FIND; O2 (correlación server-side) y O3 (consent/revocación/retención) del spec → FIND; ver §"FINDs derivados". `DISTRIBUTION.md:204-206` queda con la línea "spec only" de red (sigue siendo cierta: nada transmite) y no se edita fuera de zona.

## Recitation (canónico)

| Campo recitation (MCP) | ← fuente en este task file |
|------------------------|----------------------------|
| `activeGoal` | `# FIND-175: telemetría local del install-loop` |
| `lastAction` | Último step ✅ + Context Save Point |
| `result` | `OK` ↔ ✅ COMPLETED · `PARTIAL` ↔ ⏳ con steps pendientes |
| `nextAction` | Próximo step ⬜ PENDING |
| `contract` | `## Contrato` + `## Invariantes de dominio` |
| `nextTask` | siguiente tarea del plan |

## FINDs derivados (para el orquestador — `docs/dev/Backlog.md` está fuera de zona)

Sin filas propias en el Backlog, la deuda de abajo desaparece al archivar este task file. Filas listas para crear:

| Hallazgo | Archivo:línea | Contrato propuesto |
|----------|---------------|--------------------|
| `first_recall` sin call site: el evento está modelado y testeado en `vantadb::telemetry`, pero el recall path vive en `vanta-memory` (`core/hooks/auto_recall.rs`) y `src/metrics/core/mod.rs:717 record_recall` | `src/telemetry.rs` (modelo) · `vanta-memory` (wiring) | `record_event(FirstRecall{latency_ms,mode})` se emite una vez por sesión en el primer recall exitoso, con test que falla sin el wiring |
| O2 — correlación server-side sin pin: nonce per-run (regla 3 de `DISTRIBUTION.md`) no implementado porque no hay transmisión; metadatos de conexión prohibidos en el receptor | `docs/dev/strategy/DISTRIBUTION.md:224-227,234-237` | decisión del owner registrada: nonce efímero por envío o descarte explícito de la correlación; test de que no se persiste |
| O3 — semántica local/consent sin pin: superficie de consent/revocación, retención del receptor y aviso al usuario; hoy: log local on-from-install, opt-out `DO_NOT_TRACK`/`VANTADB_TELEMETRY=0`, borrado de un comando documentado | `docs/dev/strategy/DISTRIBUTION.md:218-223,234-237` | decisión del owner registrada (superficie de consentimiento + retención); el log local sigue los defaults del spec mientras tanto |
| `install_completed` se emite al exit 0 del installer, pero el spec lo define como "install exits 0 **y** el setup verifica el modelo" — el installer ya no corre el wizard (no es release asset) | `scripts/install.{ps1,sh}` · `DISTRIBUTION.md:212` | decisión del owner: aceptar la semántica actual (instalación completa) o re-definir el evento/condición en el spec |

## Deuda técnica (Regla 6)

**Saldo neto de deuda por PR:** Sin deuda nueva de código (todo lo diferido está documentado con su razón y su destino). El wiring de `first_recall` y O2/O3 quedan como FIND documentado (sin ID asignado: `docs/dev/Backlog.md` está fuera de la zona).

## Definition of Done (contrato multi-nivel — P2-08)

| Nivel | Gate |
|-------|------|
| **Task** | Tests inline de `telemetry.rs` verdes (`cargo test --lib telemetry`) + clippy + fmt + scripts con syntax check |
| **Commit** | Commit atómico con `git-commit-isolated.ps1`, conventional commit, sin archivos fuera de la zona |
| **Release** | N/A como proceso (sin release en esta tarea). El cambio es API pública **aditiva** de `vantadb::telemetry` (no breaking): el `feat:` del commit alimenta el changelog de release-plz. |

## Herramientas necesarias
- Terminal Rust (`cargo test/clippy/fmt/nextest`) — MCPs de Rust deshabilitados por default
- `codegraph_codegraph_explore` (blast radius) · `campaign_discover_skills_v2` (SDP)

**Skills cargadas (SDP):** campaign-executor · progreso · ponytail · source-driven-development · doubt-driven-development · incremental-implementation · test-driven-development · context-engineering

## Investigation Notes
- `src/telemetry.rs` hoy solo modela un payload de agregados operativos (TEC-09) y es consumido por `src/metrics/diagnostics.rs:101`; no hay ningún evento del install-loop (`rg -c 'install_completed|first_recall|fallback_used' src/` → 0).
- `src/config.rs:625-633` resuelve `~/.vantadb` con `env_chain(HOME, USERPROFILE)` + `env_value`; `home_data_dir` es privado y `config.rs` está fuera de la zona → `telemetry.rs` repite esas 2 llamadas (no la lógica de fallback, que vive en `utils`).
- Los 6 warn sites `fallback = true` de `src/llm.rs` (líneas 751, 764, 783, 799, 858, 915) son el criterio objetivo de "dummy fallback activa"; `warm_local` no memoiza el estado degradado → hace falta dedupe por proceso.
- Install scripts: el paso "setup verifies the model" no existe en el installer (el wizard no es release asset) → `install_completed` se emite al completar la instalación (exit 0), declarado, y NO es gate del SLO (`DISTRIBUTION.md:190-193`).

## Incógnitas (uphill) vs Pendientes (downhill)

| Eje | Contador |
|-----|----------|
| Incógnitas abiertas (uphill) | 0 — O2/O3 se cierran como FIND documentado (Spec 9-10) |
| Pendientes de ejecución (downhill) | 6 steps |
| % completado | 0% |

## Fases explícitas — SECURITY | PERFORMANCE

- [x] **SECURITY** aplica (telemetría = dato del usuario, trust boundary de privacy). Checklist `security-checklist.md` aplicada: no se loguea PII ni contenido; campos allowlisted (enums cerrados); sin red; input de versión sanitizado en scripts; sin secretos. No hay nuevas dependencias.
- [x] **PERFORMANCE** no aplica: una escritura append best-effort por evento raro (install, primer recall, fallback), fuera de hot paths; sin benchmark requerido. Dedupe evita el flood.

## Steps

### Step 1: TDD RED — tests inline del modelo de eventos, escritor y gates
- **Archivos:** `src/telemetry.rs`
- **Acción:** escribir los tests que fallan: `test_local_logging_default_on_network_off`, `test_local_logging_disabled_by_do_not_track`, `test_local_logging_disabled_by_explicit_zero`, `test_event_install_completed_fields`, `test_event_first_recall_fields`, `test_event_fallback_used_fields`, `test_events_never_serialize_free_strings` (deny-list), `test_jsonl_appends_and_parses` (TempDir), `test_jsonl_cap_stops_growth`, `test_append_is_best_effort`, `test_telemetry_module_has_no_network_code`, `test_install_script_line_matches_rust_schema`.
- **Verify:** `cargo test --lib telemetry` (fallan por símbolos inexistentes)
- **Estado:** ✅

### Step 2: GREEN — modelo de eventos + gate + escritor JSONL en `src/telemetry.rs`
- **Archivos:** `src/telemetry.rs`
- **Acción:** `TelemetryEvent` (3 variantes cerradas), sub-enums cerrados (`InstallChannel`, `RecallMode`, `FallbackReason`, `FallbackSurface`), `is_local_logging_enabled_from`, `record_event` (best-effort, resuelve `~/.vantadb`), `append_event_to` (cap 1 MiB), docs con comando de borrado.
- **Verify:** `cargo test --lib telemetry`
- **Estado:** ✅

### Step 3: Wire `fallback_used` en `src/llm.rs`
- **Archivos:** `src/llm.rs`
- **Acción:** `note_fallback(reason)` con dedupe por proceso (bitmask atómico) llamado junto a cada warn `fallback = true` (6 sitios), mapeando dylib/model/api. `surface: None` (el core no lo sabe).
- **Verify:** `cargo check -p vantadb --features embed-local` (o `cargo test --lib llm` si el feature está disponible)
- **Estado:** ✅

### Step 4: Install scripts emiten `install_completed`
- **Archivos:** `scripts/install.ps1`, `scripts/install.sh`
- **Acción:** al final del install exitoso, append best-effort a `~/.vantadb/telemetry-events.jsonl` con la línea del schema cerrado (versión sanitizada, os/arch de un source, channel `one-liner`), opt-out por `DO_NOT_TRACK`/`VANTADB_TELEMETRY=0`, try/catch (PS) y `|| true` (sh). Dry-run no escribe.
- **Verify:** `powershell -File scripts/install.ps1 -DryRun` · `sh -n scripts/install.sh` · (manual) dry-run no crea el archivo
- **Estado:** ✅

### Step 5: Verify full del contrato
- **Archivos:** (ninguno)
- **Acción:** `cargo test --lib telemetry` · `cargo nextest run -p vantadb -E 'test(telemetry)'` · `cargo clippy -p vantadb --all-targets -- -D warnings` · `cargo fmt --check`.
- **Verify:** todos exit 0
- **Estado:** ✅ (todos los gates pasan al cerrar; el ruido de otros carriles en el árbol compartido fue transitorio y desapareció antes del cierre)

### Step 6: Cierre — review P2-01, progreso, commit local
- **Archivos:** `docs/dev/tasks/FIND-175.md`, `src/telemetry.rs`, `src/llm.rs`, `scripts/install.ps1`, `scripts/install.sh`
- **Acción:** review por agente distinto (vanta-review), sync task file, `skill progreso` (avance dominio), commit local con `git-commit-isolated.ps1`.
- **Verify:** review approve registrado + commit con `-ExpectPresent`
- **Estado:** ⏳ IN PROGRESS

## Dependencias
- Ninguna (wave 3, zona exclusiva; el orquestador asignó la tarea porque el contador WIP está inflado por task files archivados).

## Review (GATE — agente distinto, P2-01)

- **Revisor:** vanta-review (subagente, contexto fresco; mismo modelo por fallback declarado: el pin original agotó su límite de uso) → **review no independiente por modelo**, pendiente segunda revisión con modelo distinto o humana.
- **Premisa (H-07):** confirmada en lo esencial (HEAD `rg -c 'install_completed|first_recall|fallback_used' src/` → 0; working tree → 9 líneas), con el número de la segunda medición corregido (`:5,59,88`).
- **Ronda 1 (veredicto: ❌ cambios requeridos):** el revisor re-ejecutó los 8 comandos (todos ✅ en su árbol) y levantó 2 high + 8 medium + 10 low. Resolución: high 1 (test de schema ahora lee `include_str!` de ambos scripts) ✅; high 2 (FINDs durables) → no puedo escribir `docs/dev/Backlog.md` (fuera de zona): deuda + §"FINDs derivados" + `queda_pendiente` del RESULTADO ✅; medium (append privado, write único, cap estricto + scripts, sanitizador de versión, trim de env, dedupe testeable, deny-list de valores, docs opt-in/opt-out) ✅ aplicados; medium de decisiones de owner (semántica de `install_completed`, consent visible) → documentados y escalados, no decididos por el implementador; low (parsing `off|no`, `VANTADB_HOME`, test best-effort) → documentados o razonados (el tipo `()` de `record_event` es la prueba de no-propagación).
- **Ronda 2 (veredicto: ✅ approve):** el revisor re-ejecutó 10 comandos (todos ✅) y clasificó la ronda 1: 7 medium resueltos, 1 rechazado con razón (semántica de `install_completed` = decisión de owner), 1 high (schema-pin) resuelto, 1 high (FINDs durables) **mitigado al máximo dentro de la zona** con condición explícita: las 4 filas de §"FINDs derivados" deben crearse en el Backlog antes de archivar el task file (el Backlog está fuera de mi zona → va en `queda_pendiente` del RESULTADO). Residuales low aceptados y documentados: (a) `&'static str` no es enforceable por tipo (doc corregido); (b) `VANTADB_TELEMETRY=off|no` no desactiva (solo `0/false`, por contrato); (c) el test de best-effort ejercita el writer interno (la no-propagación de `record_event` la prueba su tipo `()`); (d) `record_event` acepta cualquier `&'static str` en `version`. Tras la ronda 2 se aplicaron sus 3 sugerencias low: lectura runtime de los scripts (skip fuera del checkout publicado), comando de borrado exacto en el aviso del installer, y corrección del conteo `rg -c` a 14.
- **Enfoque:** correcto (extender `telemetry.rs`, sin red, enum cerrado); alternativas evaluadas en el Spec.
- **Cómo se probó:** comandos re-ejecutados por el revisor en ambas rondas (tablas en sus veredictos) + harness de los scripts por el implementador.
- **Veredicto final:** ✅ approve (ronda 2) — **review no independiente por modelo** (fallback al modelo de la sesión): según AGENTS.md requiere segunda revisión con modelo distinto o revisión humana antes de cerrar el gate de release.

## Notas
- Zona exclusiva de la wave: `src/telemetry.rs`, `src/llm.rs`, `scripts/install.ps1`, `scripts/install.sh`. No se toca ningún otro archivo de código.
- `first_recall` se modela y testea en `telemetry.rs` pero su call site (recall path: `vanta-memory/src/core/hooks/auto_recall.rs` / `src/metrics/core/mod.rs:717 record_recall`) vive fuera de la zona → FIND documentado en deuda.
- O2 (correlación server-side) y O3 (semántica local/consent, superficie de consent/revocación, retención remota) quedan como FIND documentado: el spec (`DISTRIBUTION.md:234-237`) exige pin de superficie de consentimiento y retención del receptor, que son decisiones del owner. Este slice entrega solo el logging local con los defaults del spec.
- El writer local usa `HOME`/`USERPROFILE` (misma resolución que `config.rs:625-633`); `VANTADB_HOME` no aplica (el spec fija `~/.vantadb`).
- **NOTICED BUT NOT TOUCHING:** `DISTRIBUTION.md:204-206` sigue diciendo "Status: spec only … nothing transmits today". Sigue siendo cierto para red (nada transmite), pero el logging local ya existe; el doc es "relacionado", no zona, y no se edita en este carril → el orquestador decide su sync.
- **NOTICED BUT NOT TOUCHING:** `scripts/install.ps1` no parsea con Windows PowerShell 5.1 (UTF-8 sin BOM + emoji, pre-existente: el HEAD falla igual en `:47`); con `pwsh` 7 el dry-run pasa. No se arregla fuera de zona.
- **Ruido de árbol compartido (NO es de este carril, transitorio):** durante la ejecución, `cargo fmt --check` falló en `src/sdk/types.rs` y `vantadb-mcp/tests/mcp_tests.rs`, y `cargo clippy --all-targets` en `tests/filter_or.rs:155` (`r1` no definido) — archivos de FIND-180 y otros carriles vivos. Al cerrar, los tres gates pasan en el árbol completo.
