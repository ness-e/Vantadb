---
title: "FIND-505: auditoria de embeddings/ y scripts/setup-embeddings.ps1"
kind: task
status: completed
description: "Auditoria read-only de la zona de descarga de modelos y del wizard de setup: 1 High (path traversal en manifest.lock borra ficheros del usuario, PoC ejecutado), 4 Medium (test de regresion muerto, suite de integridad sin CI, sanity_embed salta el lock, AGENTS.md en CWD) y 5 Low. Informe en docs/dev/reviews/2026-12-05-auditoria-embeddings-y-wizard.md."
---

# FIND-505: `embeddings/` + `scripts/setup-embeddings.ps1` nunca pasaron por auditoria en detalle

## Metadata
- **Estado:** ✅ COMPLETED — auditoría entregada (10 hallazgos, 1 High con PoC)
- **Plan file:** `docs/dev/plans/2026-12-04-correcciones-lote.md` (fila `FIND-505`, otros · Media · 1d)
- **Origen:** `docs/dev/reviews/2026-10-20-auditoria-profunda-v0.9.0.md:390` — "**No cubiertos:** `embeddings/download.py` y `embeddings/models/` en detalle, `setup-embeddings.ps1` (26 KB) mas alla de 1 claim".
- **Esfuerzo:** 🟡 1 d · **Prioridad:** 🟡 Media · **Tipo:** auditoria (read-only, sin fix)
- **Creado:** 2026-12-05 · **Estado:** ✅ COMPLETED
- **Medición:** no-aplica como numero (la fila no afirma cifra): su premisa es cualitativa ("no se auditaron en detalle"). Estado medido de la zona antes de auditar → `python embeddings/download.py --check` **exit 0** (`manifest v1 — 10 modelos, rev pinned, dim ok, grupos ok` + `lock OK — 9 locked, 9/9 ONNX completos`); `python embeddings/verify.py --check` **PASS** (`[integrity] OK` sobre 4 directorios de modelo, 2/2/2/3 ficheros); `python -m pytest embeddings/test_supply_chain.py -q` → **8 passed in 0.32s**; `semgrep … --severity ERROR` → **55 reglas / 4 targets / 0 findings / exit 0**; `ast-grep scan --config .opencode/configs/sgconfig.yml embeddings scripts/setup-embeddings.ps1` → **0 matches**. Al cerrar el estado es el mismo (esta tarea no modifica la zona) → **sin cambio**.
- **Incógnitas (uphill):** 0 · **Pendientes (downhill):** 10 hallazgos → 6 filas `FIND-*` propuestas (§Deuda).
- **Informe:** `docs/dev/reviews/2026-12-05-auditoria-embeddings-y-wizard.md`
- **SDP:** `security-and-hardening` (trust boundaries, supply chain, OWASP LLM06/LLM03), `systematic-debugging` (root cause de M1: el fichero se movio a `scripts/` y las referencias no), `documentation-skill` (informe bajo `docs/`), `code-review-and-quality`, `doubt-driven-development`. Base: ponytail (lite), campaign-executor.

## Premisa — CONFIRMADA, con matiz

La fila decia "no se auditaron en detalle". Se sostiene:

- `download.py` / `verify.py` **si** tienen endurecimiento posterior (`FIND-641` lock SHA-256 fail-closed + 8 tests, `FIND-384` rutas `__file__`, `FIND-71`/`FIND-383` patterns, `FIND-176` ORT_DYLIB_PATH). Es decir: la zona no esta "virgen".
- Lo que **nunca** paso por revision es el **wizard** (765 L / 26 KB) y el **arnes numerico** (`sanity_embed.py`). Ahi, y en los gates que nadie ejecuta, estan 8 de los 10 hallazgos.
- El gap declarado el 2026-10-20 (`:390`) sigue vigente: no existia ningun informe dedicado a esta zona hasta este.

## Blast Radius — quien invoca estos scripts y con que privilegios

| Invocador | Referencia | Usuario / privilegios |
|---|---|---|
| Onboarding documentado | `README.md:397`, `README_ES.md:398`, `docs/user/QUICKSTART.md:297`, `docs/api/EMBEDDINGS.md:196` | usuario final, **sin elevacion** (escribe `%LOCALAPPDATA%`, `~/.vantadb`, `~/.vanta/bin`) |
| Instaladores | `scripts/install.ps1:152-166`, `scripts/install.sh:191-205` (el wizard **no** se distribuye como asset; se corre desde un clone) | usuario final |
| Mensaje de degradacion del core | `src/embedding_health.rs:52` (lo imprime el binario), `docs/dev/strategy/DISTRIBUTION.md:271,276` | usuario final |
| Test de regresion del wizard | `dev-tools/scripts/test-find176-wizard-ort-dylib.ps1` | CI/dev (hoy **muerto**, M1) |
| Llamadas cruzadas del wizard | `& python embeddings/download.py` (`:135`), `--check` (`:90`), `verify.py --only` (`:98`), junction `$DbPath/embeddings -> repo/embeddings` (`:596-607`) | mismo usuario |
| Tests Rust que dependen del texto del script | `vantadb-mcp/tests/embedding_visibility.rs:68`, `src/embedding_health.rs:589,613` | CI |

**Veredicto de blast radius:** bajo en privilegios (todo usuario, nada elevado), **alto en superficie de escritura** — el wizard escribe en el CWD del usuario (M4), en su DB (L5) y crea un junction dentro de `$DbPath`.

## Hallazgos (10)

| # | Sev | `archivo:linea` | Hallazgo | Explotable |
|---|-----|-----------------|----------|------------|
| H1 | **High** | `embeddings/download.py:163,177-183` | `rel` del `manifest.lock` se usa sin contencion (`local_dir / rel`) y luego se **borra** con `unlink()`: path traversal = borrado arbitrario de ficheros del usuario. **PoC ejecutado** (victima fuera del modelo borrada) | si, con control del lock (PR/fork/mirror) |
| M1 | Medium | `dev-tools/scripts/test-find176-wizard-ort-dylib.ps1:20` | El unico guard del contrato `ORT_DYLIB_PATH` = fichero apunta a `<raiz>/setup-embeddings.ps1`; el fichero vive en `scripts/` → `throw "wizard not found"`, exit 1. Gate inerte | fragilidad |
| M2 | Medium | `embeddings/test_supply_chain.py` (sin referencia en `.github/workflows/`) | La suite fail-closed de `FIND-641` (8 tests, offline, 0.32 s) y el test del wizard no los corre **ningun** workflow (0 coincidencias, salvo un comentario en `docs-gates.yml:33`) | fragilidad |
| M3 | Medium | `embeddings/sanity_embed.py:24-25,76-84` | El arnes numerico abre `sorted(rglob("*.onnx"))[0]` **sin** hash contra `manifest.lock` (el contrato que `verify.py:289-309` si aplica) y usa rutas del CWD (el defecto que `FIND-384` corrigio en los otros dos) | fragilidad |
| M4 | Medium | `scripts/setup-embeddings.ps1:397-417,614` | `Install-AgentRule` escribe `AGENTS.md`/`CLAUDE.md` en el **CWD** (no en la raiz del repo) con Enter = si (`Confirm-YesNo` default `$true`, `:109-114`): inyecta una regla de agente en el proyecto de usuario donde se lo corra | fragilidad / politica |
| L1 | Low | `embeddings/download.py:188-195` | `merge_lock` degrada en silencio (`except Exception: existing = []`): con `--update-lock` y JSON roto, el lock reescrito pierde los pines de los otros modelos; `by_id = {e["id"]…}` → KeyError si falta id | fragilidad |
| L2 | Low | `embeddings/download.py:85-95` | El lock pina solo `onnx`/`model.onnx_data`/`tokenizer.json`: `*.safetensors` (descargado por `ALLOW_PATTERNS:35`) no se verifica, y quedan `pytorch_model.bin` (pickle) sueltos en 3 modelos desde antes de `FIND-71` | fragilidad (docs HF) |
| L3 | Low | `embeddings/download.py:424-438,446-452` | `--update-lock` + rev stale re-pinea a `main` HEAD y reescribe manifest **y** lock sin mostrar el delta de hashes (TOFU a un flag de distancia) | diseno, explicito |
| L4 | Low | `docs/specs/SPEC.md:46`; `docs/dev/strategy/DISTRIBUTION.md:271,276`; `scripts/setup-embeddings.ps1:30,32,34` | Rutas de invocacion sin `scripts/` (misma causa raiz que M1): el comando de la guia no resuelve | fragilidad |
| L5 | Low | `scripts/setup-embeddings.ps1:731-743,585-588` | La prueba viva escribe `wizard/selftest/hello` en la DB **del usuario** y no limpia; una corrida cortada deja `$DbPath` vacio + junction + `mcp-*.json` | higiene |

## §Review

- **Tier (P2-01 risk-tiered):** **Fast** — el diff de esta tarea es `docs/dev/tasks/FIND-505.md` + `docs/dev/reviews/2026-12-05-auditoria-embeddings-y-wizard.md`; ningun path de la tabla Adversarial (`docs/api/**`, `src/**`, …).
- **Reviewer:** **degradado** (no fue posible invocar `vanta-review`: este sub-agente es leaf y no tiene tool `subagent`). Se aplico `doubt-driven-development` como sustituto: cada hallazgo se intento refutar contra el codigo y contra una medicion (PoC de H1, ejecucion real de M1, greps de M2/L4, lectura de las 4 rutas de ORT de M4-positivo). Requiere escalado al orquestador para el veredicto adversarial formal.
- **Verificacion mecanica del informe:**
  - `node scripts/docs/check-links.mjs` → **0 broken markdown links, exit 0** (3912 enlaces internos, 1021 ficheros en scope).
  - `node scripts/docs/check-docs.mjs` → **exit 1, y el rojo NO es de esta fila**: las 2 violaciones gating son `docs/dev/tasks/FIND-250.md` (desc 406 > 400) y `docs/dev/tasks/FIND-509.md` (487 > 400), de otros carriles. Los dos ficheros de FIND-505 pasan el esquema (desc 352 y 223 chars) y aparecen solo como *orphans* (reporting, no gating).
  - `node scripts/docs/gen-index.mjs --check` → **FAILED, pre-existente**: `docs/index.md` esta desactualizado por los ficheros nuevos de varios carriles. Regenerarlo escribe `docs/index.md`, fuera de la zona de escritura de esta tarea → **deuda para el lead**.
  - H1 con PoC reproducible; M1 con salida real (`wizard not found: …\setup-embeddings.ps1`, exit 1); M2 con `Select-String` sobre `.github/workflows` (0 hits funcionales); L4 con `Select-String` sobre `docs/**/*.md`.
- **Veredicto:** **APPROVE (degradado)** — el entregable es un informe sin cambios de codigo; la evidencia de cada hallazgo es un comando o un PoC, y las severidades distinguen explicitamente "explotable" de "fragilidad".

## Impacto mapeado (Regla 0)

- **Archivos leidos completos:** `embeddings/download.py` (483 L), `embeddings/verify.py` (361 L), `embeddings/sanity_embed.py` (162 L), `embeddings/test_supply_chain.py` (423 L), `embeddings/README.md` (140 L), `embeddings/manifest.json` (161 L), `embeddings/manifest.lock` (96 L), `scripts/setup-embeddings.ps1` (765 L), `dev-tools/scripts/test-find176-wizard-ort-dylib.ps1` (120 L).
- **Referencias hacia dentro:** §Blast Radius (7 invocadores).
- **Referencias salientes:** `huggingface_hub` (`HfApi`, `snapshot_download`), GitHub releases de onnxruntime (URL construida en `:223`), `python` del PATH (`:90,98,135`), `vanta-cli` (`:628-636`), `skills/vantadb-mcp/assets/install/*`.
- **Veredicto de impacto:** **ninguno sobre codigo** — la tarea es read-only sobre la zona; solo se escriben los dos `.md` de esta fila.

## Deuda / filas `FIND-*` propuestas

| Propuesta | Sev | Alcance |
|---|---|---|
| `FIND-*` H1 | **High** | contencion de rutas en `verify_dir_against_lock` + test con el fixture del PoC |
| `FIND-*` M1+L4 | Medium | `scripts/setup-embeddings.ps1` en el test y en las 4 referencias documentales (una palabra ×5) |
| `FIND-*` M2 | Medium | job del fast gate: `pytest embeddings/test_supply_chain.py` + test del wizard |
| `FIND-*` M3 | Medium | `HERE` + `verify_locked_hashes` en `sanity_embed.py` |
| `FIND-*` M4 | Medium | destino de `Install-AgentRule` + default `No` |
| `FIND-*` L1..L5 | Low | lock merge fail-closed, `*.safetensors` pinneado, delta de repin, higiene de la prueba viva |

No se arregla nada inline: el mandato de la fila es el informe, y `src/**` esta ocupado por dos carriles Rust vivos.
