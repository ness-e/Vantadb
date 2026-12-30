# evals/data — datasets versionados para el harness (VER-08)

Sub-muestras commiteadas + procedencia. **Regla:** solo entra a este directorio
lo que se puede redistribuir con licencia compatible con el repo (Apache-2.0
core). Lo demás queda como runner opcional con descarga local (ver tabla).

## `longmemeval_s_subset.json` (commiteado)

| Campo | Valor |
|---|---|
| Dataset origen | `xiaowu0162/longmemeval-cleaned` — reemplaza al LongMemEval original (ICLR 2025, arXiv 2410.10813) |
| Split | `longmemeval_s_cleaned` ("LongMemEval_S": ~115K tokens / ~40 sesiones por pregunta) |
| Licencia | **MIT** (metadata HF `license:mit` + tag `license:mit`) — redistribuible |
| Revisión pinneada | `98d7416c24c778c2fee6e6f3006e7a073259d48f` |
| Archivo fuente | `longmemeval_s_cleaned.json` — 277,383,467 B — sha256 `d6f21ea9d60a0d56f34a05b609c79c88a451d2ae03597821ea3d5a9678c3a442` (LFS oid) |
| Sub-muestra | 4 preguntas no-abstención + 1 abstención (`_abs`), primeras en orden del dataset; objetos **object-identical** (deep-equal, sin edición de campos ni truncado) |
| IDs | `e47becba`, `118b2229`, `51a45a95`, `58bf7951`, `0862e8bf_abs` |
| Artefacto | 2.70 MB, sha256 en `longmemeval_s_subset.json.meta.json` |
| Regenerar | `python evals/data/fetch_longmemeval_subset.py` (descarga con sha256 verificado) |

El sidecar `*.meta.json` es self-describing (fuente, selección, sha256).
Tamaño chico a propósito: es un **smoke reproducible offline**, no un leaderboard.

### LoCoMo — **NO commiteable** (disposición)

`snap-research/LoCoMo` (arXiv 2402.17753) usa **CC BY-NC 4.0**
(`LICENSE.txt`: "Attribution-NonCommercial 4.0 International"; GitHub lo reporta
como `NOASSERTION`). NonCommercial no es compatible con redistribuir datos
dentro de un repo de producto comercial → **no se commitea, no corre en CI**.
Si se necesita el smoke: descarga local del usuario aceptando la licencia,
fuera del repo. Fila `FIND` propuesta para VER-09 (dueño: vanta-tuner).

### BEAM — dataset **CC BY-SA 4.0**; no commiteable (licencia + tamaño)

`mohammadtavakoli78/BEAM` (ICLR 2026, arXiv 2510.27246): el **código** es MIT,
pero el **dataset BEAM** es **CC BY-SA 4.0** (README upstream §License:
"BEAM Benchmark ... Creative Commons Attribution–ShareAlike 4.0";
verificado 2026-12-20). ShareAlike no es compatible con redistribuir los datos
dentro de un repo de producto → **no se commitea**, igual que por tamaño.
Splits: **128K / 500K / 1M / 10M** (20/35/35/10 conversaciones) — la etiqueta
del paper es 128K aunque la carpeta upstream se llame `chats/100K/`. Tamaño
por conversación (track 1M): `chat.json` ≈ 4.6 MB + `chat.pickle` ≈ 4.3 MB
(más `probing_questions.json`) → 1 conversación ya excede el artefacto mayor
del repo (≤2.4 MB); el track 10M son GB. El evaluador upstream usa
pickle/torch (peso y fragilidad).

Disposición: **runner opt-in** `evals/eval_beam.py --data <ruta>`
(`--self-test` funciona sin dataset; `--embed-cache` guarda un `.npz`
gitignoreado). Descarga local del usuario:

- 100K/500K/1M: <https://huggingface.co/datasets/Mohammadta/BEAM> (el paper etiqueta 128K el split `100K`)
- 10M: <https://huggingface.co/datasets/Mohammadta/BEAM-10M>
- copia en el repo upstream: <https://github.com/mohammadtavakoli78/BEAM> (`chats/`)

Nunca en CI ni en `evals/data/` (MGR-19 §3).

## Protocolo pinneado (aplica a todas las corridas del harness)

- **Juez determinista** (sin LLM): corrección = evidencia (`answer_session_ids`)
  dentro del top-k. El juez GPT-4o de LongMemEval (`evaluate_qa.py`) queda para
  el reporte manual (decisión owner Q1) — nunca para el gate.
- Dataset + sha256 + top_k + backend fijos; hardware en el reporte (Regla 11).
- Proxies declarados (token-economy, abstención) en `evals/memory_harness.py`.
