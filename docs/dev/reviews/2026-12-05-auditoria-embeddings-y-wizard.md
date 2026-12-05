---
title: "Auditoria de seguridad: embeddings/ (descarga de modelos) y scripts/setup-embeddings.ps1"
kind: review
status: active
description: "Auditoria read-only de la zona de embeddings y del wizard de setup (FIND-505): 1 hallazgo High, 4 Medium, 5 Low. Descarga de modelos, verificacion de integridad, rutas, permisos, idempotencia y que deja una corrida cortada."
tags: [audit, security, embeddings, supply-chain]
---

# Auditoria de seguridad — `embeddings/` + `scripts/setup-embeddings.ps1`

**Alcance:** `embeddings/{download.py,verify.py,sanity_embed.py,test_supply_chain.py,manifest.json,manifest.lock,README.md}`, `embeddings/models/**` (artefactos en disco, no versionados) y `scripts/setup-embeddings.ps1` (765 L) + lo que invocan.
**Modo:** read-only. Este informe **no** propone parches aplicados: cada hallazgo lleva el fix exacto para que lo implemente otro rol.
**Fecha:** 2026-12-05 · **Fila:** `FIND-505`.

---

## Veredicto

**La zona NO esta "sin auditar" en el sentido fuerte**: `download.py`/`verify.py` fueron endurecidos por `FIND-641` (lock SHA-256 fail-closed + 8 tests offline), `FIND-384` (rutas relativas a `__file__`), `FIND-71`/`FIND-383` (recorte de patterns) y `FIND-176` (ORT_DYLIB_PATH = fichero). Lo que **nunca** paso por revision es el **wizard** (`setup-embeddings.ps1`, 26 KB) y el **arnes numerico** (`sanity_embed.py`).

Resultado de auditarlos: **10 hallazgos — 1 High, 4 Medium, 5 Low, 0 Critical**. El patron es el esperado en codigo de onboarding escrito una vez: **los controles existen y son correctos donde alguien los miro; los que nadie mira estan inertes**. Los dos Medium mas caros no son agujeros de seguridad sino **gates muertos**: un test de regresion que apunta a una ruta inexistente y una suite de integridad que ningun workflow ejecuta.

| Severidad | n | Naturaleza |
|---|---|---|
| Critical | 0 | — |
| High | 1 | primitiva real de borrado arbitrario (path traversal en `manifest.lock`) |
| Medium | 4 | gates inertes (×2), contrato de integridad saltado en el arnes numerico, escritura de politica de agentes en CWD |
| Low | 5 | fragilidad, TOFU, rutas obsoletas, higiene de datos |

### Audit Summary (adaptado: la zona no tiene Rust ni FFI)

- **Unsafe blocks / FFI:** no aplica — 0 lineas de Rust en la zona.
- **Puntos de entrada no confiables:** 4 (`snapshot_download` de HF, zip de ORT desde GitHub, `manifest.lock` como dato, CWD del usuario como destino de escritura).
- **Descarga con verificacion:** **si** en ORT (SHA-256 del DLL, 4 caminos) y en los 9 ONNX (`manifest.lock` fail-closed). **No** en los pesos HF (`*.safetensors`) — ver L4/L5.
- **`cargo audit` / `cargo deny`:** no aplica (sin dependencias Rust). Dependencias Python: `huggingface_hub` (import lazy, sin pin de version), `onnxruntime`, `tokenizers`, `numpy`, `pytest`.
- **SAST L7 (semgrep):** `semgrep --config .opencode/configs/semgrep-vanta.yml --config p/python --error --severity ERROR --metrics=off embeddings scripts/setup-embeddings.ps1` → **55 reglas, 4 targets, 0 findings, exit 0**.
- **SAST estructural (ast-grep):** `ast-grep scan --config .opencode/configs/sgconfig.yml embeddings scripts/setup-embeddings.ps1` → **0 matches** (las reglas de `vanta-unchecked-ops` son de Rust; la zona no tiene Rust).
- **Miri / Loom:** no aplica.

---

## High

### H1 — Path traversal en `manifest.lock` → borrado arbitrario de ficheros del usuario

**Ubicacion:** `embeddings/download.py:163` (`p = local_dir / rel`) y `:177-183` (`bad_path.unlink()` / `(local_dir / m["onnx"]).unlink()`).

`verify_dir_against_lock()` recorre el mapa `sha256` **que viene del fichero**, hace `local_dir / rel`, y borra todo lo que no coincida. `rel` **no se valida**: ni `..`, ni rutas absolutas, ni contencion dentro de `local_dir`. Con `delete_on_mismatch=True` (`:404` no borra, pero `:450` tras cada descarga **si**), un `rel` con `../..` se convierte en "borra este fichero de mi disco".

**Escenario concreto:** un PR / fork / mirror que solo toque `embeddings/manifest.lock` (un fichero de hashes, que nadie lee como codigo) anade a la entrada de un modelo una clave `"../../../../Users/<u>/Documents/tesis.docx": "<64 ceros>"`. Cuando el usuario corre el comando documentado (`python embeddings/download.py --only multilingual-e5-small`), `sha256_file()` no coincide con el hash fabricado y la linea 180 borra el documento. El atacante elige el hash, asi que el mismatch es **garantizado**, no probabilistico. La misma falta de contencion aplica a `m["onnx"]` en `:181-182` (si el manifest trae `onnx: "../../x"`, tambien se borra).

**PoC ejecutado** (fixtures en `%TEMP%`, sin red, sin tocar el repo):

```
[integrity] FAIL m1 ../../../victim.txt: sha256 b7efb2df… != lock 0000000000…
victim exists before: True
verify returns: False
victim exists after : False
```

**Explotable:** si (con condicion: control de `manifest.lock` en el checkout + correr el comando documentado). No cruza privilegios ni da RCE; el dano es destruccion de datos locales con la identidad del usuario.
**Fix:** antes de hashear/borrar, `res = (local_dir / rel).resolve()`; rechazar si `res` no es `.is_relative_to(local_dir.resolve())`, si `rel` es absoluto o si contiene `..`; mismo guard para `m["onnx"]`. Dos lineas por call-site + un test en `test_supply_chain.py` con el fixture del PoC.

---

## Medium

### M1 — El unico test de regresion del wizard apunta a una ruta que no existe (gate muerto)

**Ubicacion:** `dev-tools/scripts/test-find176-wizard-ort-dylib.ps1:20`.

```powershell
$repoRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent   # -> raiz del repo
$wizard   = Join-Path $repoRoot 'setup-embeddings.ps1'              # -> <raiz>/setup-embeddings.ps1
```

El fichero vive en **`scripts/setup-embeddings.ps1`** (`Test-Path .\setup-embeddings.ps1` → `False`; `Test-Path .\scripts\setup-embeddings.ps1` → `True`). El test muere en la linea 21 antes de ejercitar nada:

```
Exception: …\test-find176-wizard-ort-dylib.ps1:21:33
 | if (-not (Test-Path $wizard)) { throw "wizard not found: $wizard" }
 | wizard not found: C:\Users\Eros\VantaDB Proyect\VantaDB\setup-embeddings.ps1
EXIT=1
```

**Impacto:** el contrato `ORT_DYLIB_PATH` = **fichero** (no directorio) es el que decide si `ort` carga el runtime nativo o degrada a vectores dummy (`src/embedding_health.rs`, `FIND-176`). Ese contrato hoy **no tiene guard ejecutable**. Es fragilidad, no explotable.
**Fix:** `Join-Path $repoRoot 'scripts/setup-embeddings.ps1'` (una palabra).

### M2 — La suite de integridad no la corre ningun workflow

**Ubicacion:** `embeddings/test_supply_chain.py` (8 tests, offline, 0.32 s) y `dev-tools/scripts/test-find176-wizard-ort-dylib.ps1`.

`Select-String -Path .github/workflows/*.yml -Pattern "test_supply_chain|embeddings/|setup-embeddings|find176"` → **una sola coincidencia, y es un comentario** (`docs-gates.yml:33`, un conteo de ficheros). Ningun job ejecuta `pytest embeddings/` ni el test del wizard.

**Impacto:** `FIND-641` construyo un contrato fail-closed (lock obligatorio, paridad repo/rev, 9/9 ONNX, hashes verificados antes de abrir ONNX) y lo dejo sin gate. Una regresion en `download.py` o en `manifest.lock` no la ve nadie hasta que un usuario reporta. Fragilidad.
**Fix:** job en el fast gate: `python -m pytest embeddings/test_supply_chain.py -q` (sin red, sin deps fuera de `pytest`) + `pwsh -NoProfile -File dev-tools/scripts/test-find176-wizard-ort-dylib.ps1` (ya sabe hacer `SKIP` cuando falta semilla/modelo/python).

### M3 — `sanity_embed.py` salta el contrato de integridad y usa rutas del CWD

**Ubicacion:** `embeddings/sanity_embed.py:24-25` y `:76-84`.

```python
MODELS = pathlib.Path("embeddings/models")            # relativo al CWD
onnx_files = sorted(d.rglob("*.onnx"))                # CUALQUIER .onnx del arbol
sess = ort.InferenceSession(str(onnx_files[0]), …)    # sin hash, sin mirar el manifest
```

Dos defectos en el **unico script de la zona que ejecuta un modelo de verdad**:

1. **Elige el fichero por orden alfabetico, no por contrato.** `verify.py` verifica SHA-256 contra `manifest.lock` y solo despues abre la sesion (`verify.py:289-309`); `sanity_embed.py` abre el `[0]` de un `rglob`. Hoy cae en `onnx/model.onnx` porque `model.` ordena antes que `model_O1`/`model_qint8`, es decir: **acierta por accidente del alfabeto**. Un `.onnx` extra en el directorio (o el reordenamiento que sea) cambia el fichero que se ejecuta sin que nada lo note.
2. **Rutas relativas al CWD**, exactamente el defecto que `FIND-384` corrigio en `download.py` y `verify.py` (`HERE = pathlib.Path(__file__).resolve().parent`, `download.py:23-28`) y que quedo sin aplicar aqui. Invocado desde `scripts/` lee `scripts/embeddings/models` y escribe el informe en el sitio equivocado, en silencio.

**Impacto:** bypass del contrato fail-closed en el camino que mas lo necesita (carga el artefacto). Dev-only, no esta en la ruta de instalacion. Fragilidad.
**Fix:** `HERE = pathlib.Path(__file__).resolve().parent`; `MODELS = HERE / "models"`; cargar `MODELS / mid / m["onnx"]` validando antes con `verify.verify_locked_hashes(mid, model_dir)`.

### M4 — El wizard escribe `AGENTS.md`/`CLAUDE.md` en el **CWD**, con Enter = si

**Ubicacion:** `scripts/setup-embeddings.ps1:397-417` (`Install-AgentRule`, destino `Join-Path (Get-Location) $name`) y la puerta en `:614` (`Confirm-YesNo …` con `$DefaultYes = $true`, `:109-114`).

El wizard escribe una linea de instruccion para agentes en `./AGENTS.md` y `./CLAUDE.md` **del directorio desde el que se lo invoque**, creando el archivo si no existe y un `.bak` si existe. Corrido desde `$HOME` (o desde un repo ajeno) inyecta la regla en el fichero de politica de ese proyecto; si el usuario commitea, la regla viaja a sus colaboradores. No es explotable: es una escritura no pedida fuera de los directorios propios del producto sobre un fichero que **dirige el comportamiento de agentes de IA**, con default "si" al apretar Enter.

**Escenario:** `cd ~ && pwsh <repo>/scripts/setup-embeddings.ps1` → Enter, Enter → `C:\Users\<u>\AGENTS.md` creado con la regla de VantaDB.
**Fix:** escribir en `Get-RepoRoot` (o pedir confirmacion mostrando la **ruta absoluta resuelta**), y `$DefaultYes = $false` para esta accion. La plantilla ya versionada (`skills/vantadb-mcp/assets/install/agent-rule.md`) es el camino que no toca el proyecto del usuario.

---

## Low

### L1 — `merge_lock` se traga cualquier error y resetea el ancla de integridad

**Ubicacion:** `embeddings/download.py:188-195`.

```python
try:
    prev = json.loads(LOCK.read_text(encoding="utf-8")); existing = prev.get("models", [])
except Exception:
    existing = []          # un lock truncado pasa a "no habia nada"
by_id = {e["id"]: e for e in existing}   # KeyError si una entrada no trae id
```

Todo el resto del fichero es fail-closed (`load_lock_strict`, `:122-129`), pero este unico punto degrada en silencio: con `--update-lock` y un JSON roto, el lock escrito contiene **solo los modelos de esta corrida** y los pines de los otros 8 desaparecen sin un aviso (los detecta despues `--check`, ruidosamente, pero el ancla ya perdio datos). Fragilidad.
**Fix:** reusar la semantica de `load_lock_strict()` y fallar con mensaje; `e.get("id")` + descarte de entradas sin id.

### L2 — El lock no cubre los pesos HF; quedan `pytorch_model.bin` sueltos en `models/`

**Ubicacion:** `embeddings/download.py:85-95` (`model_integrity_files`) — pina solo `onnx`/`model.onnx_data`/`tokenizer.json`.

`ALLOW_PATTERNS` (`:35`) descarga `*.safetensors`, que **no tiene hash pinneado**; y `embeddings/models/{all-MiniLM-L6-v2,multilingual-e5-small,paraphrase-multilingual-MiniLM-L12-v2}/pytorch_model.bin` siguen en disco desde antes del recorte de `FIND-71`. El `.bin` es un **pickle**: Hugging Face documenta que cargarlo puede ejecutar codigo arbitrario ([docs de HF sobre pickle](https://huggingface.co/docs/hub/security-pickle), verificado 2026-12-05), y ninguno de los dos formatos pasa por `manifest.lock`.

Solo afecta a la comparacion Python (`README.md:37`), no al motor (`ort` carga ONNX, que si esta pinneado). Fragilidad.
**Fix:** incluir `*.safetensors` en `model_integrity_files`; anadir un deny explicito de `*.bin` en el wizard/verify; borrar los `.bin` huerfanos (o documentarlos como fuera de contrato).

### L3 — `--update-lock` re-pinea a `main` HEAD sin mostrar el delta

**Ubicacion:** `embeddings/download.py:424-438` (fallback 404 → `HfApi().repo_info(repo).sha`), `:446-452`, `:458-476`.

Con `--update-lock`, un rev stale no falla: resuelve el HEAD de `main`, descarga eso, reescribe `manifest.json` **y** el lock con los hashes de lo que bajo. Es la decision de `FIND-641` (explicito, no silencioso) y esta bien que exista, pero un solo flag convierte "pin inmutable" en "lo que sirva el upstream ahora" sin que el operador vea que hashes cambiaron. TOFU por diseno.
**Fix:** imprimir `id: <hash viejo> -> <hash nuevo>` antes de escribir y exigir un segundo flag (`--accept-rev-change`) cuando el rev cambia; el fallback de rev no deberia compartir flag con la regeneracion de hashes.

### L4 — Rutas de invocacion obsoletas (`setup-embeddings.ps1` sin `scripts/`)

**Ubicacion:** `docs/specs/SPEC.md:46` (`pwsh setup-embeddings.ps1 -NonInteractive`), `docs/dev/strategy/DISTRIBUTION.md:271,276` (`pwsh setup-embeddings.ps1`), y los propios `.EXAMPLE` del script (`scripts/setup-embeddings.ps1:30,32,34`) que tambien omiten `scripts/`.

Misma causa raiz que M1: el fichero se movio a `scripts/` y las referencias no. Un usuario que copie el comando desde la guia de troubleshooting obtiene "no such file". El resto de la documentacion (`README.md:397`, `docs/user/QUICKSTART.md:297`, `docs/api/EMBEDDINGS.md:196`) si usa la ruta correcta. Fragilidad/documentacion.
**Fix:** `scripts/setup-embeddings.ps1` en las cuatro lineas (o `$PSScriptRoot`-relativo en los ejemplos).

### L5 — La prueba viva deja datos en la DB real y una corrida cortada deja estado parcial

**Ubicacion:** `scripts/setup-embeddings.ps1:731-743` (put/get/search sobre `wizard/selftest`/`hello`) y `:585-588` (crea `$DbPath` **antes** de los pasos que pueden fallar).

La prueba viva escribe en la base **del usuario**, no en una de scratch, y no limpia: cada corrida deja `wizard/selftest/hello`. Si el proceso muere entre `:588` y el final (p.ej. falla la descarga de ORT), queda un `$DbPath` vacio, eventualmente un junction `$DbPath/embeddings` y los `mcp-*.json` ya escritos. Nada destructivo (los bloques usan `Write-TextIfChanged` con backup `.bak-<stamp>`), pero es estado parcial acumulable. Higiene.
**Fix:** namespace de scratch + borrado al final, o base temporal; mover la creacion de `$DbPath` al primer paso que realmente la necesita.

---

## Observaciones positivas (lo que si esta bien hecho)

- **La verificacion de ORT es real, no decorativa.** Los cuatro caminos (store / `ORT_DYLIB_PATH` preexistente / cache en `%TEMP%` / descarga de GitHub) pasan por `Test-OrtDllUsable`, que exige version **y** SHA-256 (`scripts/setup-embeddings.ps1:189-210`). Medido: el DLL instalado en `%LOCALAPPDATA%\VantaDB\onnxruntime\onnxruntime.dll` tiene hash `7e39e2bdbba836d98071ef28620735ba36a47c554cf794585269aecc50fab0da` **igual** al pin `:164` (FileVersion `1.30.0.20260909.8`). El pin corresponde al artefacto real que se ejecuta.
- **Fail-closed por defecto en la descarga de modelos.** Sin `manifest.lock` no hay red (`:371-388`); hash distinto → borra el artefacto y `exit 1` (`:449-452`); el fallback de rev stale esta **desactivado** sin `--update-lock` (test `test_download_rejects_404_main_fallback_without_update_lock`).
- **La suite offline prueba el contrato con fixtures, sin red** (`embeddings/test_supply_chain.py`, 8 tests, 0.32 s) — incluido que un `.onnx` no declarado **no** se use (`test_verify_model_does_not_fallback_to_arbitrary_rglob_onnx`).
- **`"set -e"` en PowerShell:** `$ErrorActionPreference = 'Stop'` + `Set-StrictMode -Version Latest` + `#Requires -Version 7.0` (`:1,47-48`). Cada `& python …` comprueba `$LASTEXITCODE` y hace `throw` (`:86-100`).
- **Idempotencia meditada:** `Write-TextIfChanged` compara contenido y hace backup fechado solo si cambia (`:300-314`); la regla de agente se busca con regex antes de anadir (`:405`); el junction se guarda con `Test-Path` (`:599`); el lock mergea por `id`.
- **Secretos:** el script **nunca** escribe keys a disco ni las pide por teclado (evita el historial de PSReadLine), solo reporta presencia maskeada (`:25-27,147-153`).
- **Rutas relativas a `__file__`** en los tres scripts de integridad (`download.py:23-28`, `verify.py:30-35`) — el arnes numerico es la excepcion (M3).
- **Recorte de patterns por modelo, lista cerrada** (`download.py:35-60`): `FIND-71`/`FIND-383` evitaron bajar 4-5× lo declarado; el global no se re-amplia.

---

## Lo que se comprobo y no se encontro

- **Ejecucion de codigo remoto desde el wizard:** no. Descarga zip de ORT y verifica hash del DLL antes de copiarlo; `Expand-Archive` va a `$store/pkg` y solo se promueve el DLL verificado.
- **Escritura de secretos:** no. Ni CLI ni archivo; solo variables de entorno de sesion.
- **Elevacion de privilegios:** no. Todo escribe en `%LOCALAPPDATA%`, `$HOME/.vantadb` y `$HOME/.vanta/bin` del propio usuario; no hay `Start-Process -Verb RunAs` ni servicios.
- **Descarga parcial tomada como completa:** no. `snapshot_download` escribe `.cache/huggingface/download/*.incomplete` y renombra; ademas `verify.py` re-verifica hash antes de abrir ONNX.
- **Rev pinneado inoperante:** no. `manifest.json` usa 7 chars y **HF resuelve el prefijo**: `GET https://huggingface.co/api/models/intfloat/multilingual-e5-small/revision/614241f` → `"sha":"614241f622f53c4eeff9890bdc4f31cfecc418b3"` (verificado 2026-12-05). La guia de `huggingface_hub` pide el hash completo, asi que el pin depende de una comodidad no documentada del API: hoy funciona, conviene no romperlo.
- **Sin verificacion de hash en la descarga HF de la primera vez:** cierto por diseno (`manifest.lock` es TOFU: los hashes se generan en la primera descarga legitima). No es un hallazgo nuevo; queda declarado en L3.

## No verificado

- Que los releases de ONNX Runtime en GitHub **no** publiquen checksums (lo afirma el comentario de `scripts/setup-embeddings.ps1:157-162`; el pin por SHA-256 del DLL es una solucion valida igual). `[cita NO VERIFICADA]`.
- El contenido de `embeddings/models/embeddinggemma-2/**`: la descarga trae 30 ficheros bajo `onnx/` y el recorte a 2 es correcto por codigo (`_GEMMA_PATTERNS`), pero no re-descargue para comparar tamanos.

---

## Orden de cierre propuesto

1. **H1** — contencion de rutas en `verify_dir_against_lock` (2 lineas + test). Es el unico con primitiva real.
2. **M1 + L4** — misma causa raiz (ruta `scripts/`): un comando de cada uno.
3. **M2** — conectar la suite existente al fast gate (no hay que escribir tests, ya estan).
4. **M3** — `HERE` + `verify_locked_hashes` en `sanity_embed.py`.
5. **M4** — destino de `Install-AgentRule` + default `No`.
6. **L1/L2/L3/L5** — deuda, filas `FIND-*` separadas.
