---
title: "FIND-909: coste por petición de WriteBack::track en vanta-proxy, medido"
kind: task
status: completed
description: "Criterio fijado antes de medir (>5 % del p50 sin write-back = defecto). Medido: el enqueue de track es 1,26 µs (0,06 %), pero el trabajo detached que dispara cuesta ~0,29 ms/petición = ~14 % del p50 mock (2,09 ms) → VIOLATED. Con p50 de LLM real quedaría <1 %: el criterio nunca fijó el p50 de referencia."
id: FIND-909
type: feature
---

# FIND-909 — El overhead de `WriteBack::track`, medido

- **Prioridad:** 🟡 Media · **Origen:** `FIND-674` (declaró la pieza fuera de su alcance, 2026-11-28)
- **Creado:** 2026-11-30 · **Medido:** 2026-11-30
- **Estado:** ✅ COMPLETED — la pieza quedó medida y el criterio evaluado. **Resultado: VIOLATED**
  contra el criterio tal como se fijó, con la descomposición que dice *qué* parte falla:
  no el `track` (1,26 µs), sino el trabajo detached que dispara (~0,29 ms/petición).

## Qué se mide

`FIND-674` midió **bytes** de wire del proxy del servidor MCP (432 B → 432 B) y declaró que
`WriteBack::track` del crate `vanta-proxy` era **otra pieza, no medida**. Esto mide esa pieza:
**coste por petición**, no bytes.

`WriteBack::track` (`vanta-proxy/src/writeback.rs:56`) se llama desde `AppState::capture_turn`
(`server.rs:651`), que corre **dentro de `process`** (`server.rs:286`) — antes de que la respuesta
llegue al cliente. Lo que la petición paga en su camino crítico es el **encolado** (`Arc::clone` +
`tokio::spawn`); lo que paga en CPU es el **job detached** que ese `spawn` arranca (dos `memory.put`
con backoff 500 ms→1 s→2 s, `with_l0_retry`).

## Criterio — fijado ANTES de ver el número

```
overhead de WriteBack::track por petición = (p50 con write-back − p50 sin write-back) / p50 sin write-back
SI  overhead > 5 % del p50 del proxy sin write-back  ->  DEFECTO
SI  overhead ≤ 5 %                                    ->  coste declarado, no defecto
```

Escrito en este fichero y en el instrumento **antes** de la primera corrida
(`CRITERION_MAX_OVERHEAD_PCT`), sin cláusula de ritmo: se evalúa sobre el régimen **más duro**
medido y los demás se publican al lado, nunca en su lugar.

## Instrumento

`vanta-proxy/tests/find909_writeback_overhead.rs`, `#[ignore]` (un umbral de tiempo en la suite
sería un flaky por diseño — Regla 2). Tres brazos en la **misma corrida y el mismo binario**, con
las muestras intercaladas y el orden A/B/C ↔ C/B/A alternado por ronda (ningún brazo paga siempre
el job del anterior):

| Brazo | `WriteBack` | Sesión | Qué aísla |
| :--- | :--- | :--- | :--- |
| **A** | activo | sí | producción |
| **B** | no-op (`with_enabled(false)`) | sí | A − B = `track` + job |
| **C** | no-op | no | B − C = bloque de captura (parse + job build) |

Más dos medidas aisladas: `track(noop)` × 20 000 en runtime mono-hilo sin `block_on` (coste de
encolado puro: las tareas nunca se sondean) y 200 `put` sobre motor fresco (coste del trabajo
detached). **Control positivo:** el brazo A debe dejar registros en `proxy-turns` y el B **cero** —
sin eso, un «0 % de overhead» solo probaría que la captura nunca se disparó.

```text
cargo test -p vanta-proxy --test find909_writeback_overhead -- --ignored --nocapture
```

## Resultado — 2 repeticiones por régimen, `errors = 0`, control positivo OK

Población: **1 590 peticiones** (200 muestras/brazo × 2 repeticiones sin ritmo + 40 × 2 con ritmo de
30 ms; 20 y 5 de calentamiento descartadas), 3 brazos, `errors = 0`, 12 worker threads (el default
de producción; una primera corrida con 4 estaba 3× más contenida y se descartó como artefacto).

Corrida publicada (`evals/results/find909_writeback_overhead.json`, carga **48 %**):

| Régimen | p50 sin wb | p50 con wb | delta | overhead |
| :--- | ---: | ---: | ---: | ---: |
| sin ritmo, rep 1 | 2.097 ms | 5.744 ms | +3.647 ms | **+173.9 %** |
| sin ritmo, rep 2 | 2.094 ms | 5.889 ms | +3.795 ms | **+181.2 %** |
| ritmo 30 ms, rep 1 | 2.341 ms | 3.285 ms | +0.944 ms | +40.3 % |
| ritmo 30 ms, rep 2 | 2.740 ms | 4.210 ms | +1.470 ms | +53.7 % |

**Criterio (peor repetición sin ritmo): +181.2 % contra un máximo de 5 % → VIOLATED.**

Corrida anterior (carga **79 %**, para medir estabilidad): sin ritmo **+156.3 %** y **+155.2 %**;
ritmo 30 ms **+47.7 %** y **+29.5 %**. Es decir: **4 de 4 repeticiones sin ritmo violan el criterio**
(155–181 %). El `p50` sin write-back es reproducible entre corridas (2.09 / 2.54 / 2.10 / 2.09 ms) y
el delta varía 3.26–3.95 ms — un 21 % de dispersión sobre un efecto que está ~35× por encima del
umbral, así que **el veredicto es robusto y el porcentaje exacto no es certificate-grade**.

## Descomposición — qué parte del número es `track` y qué parte es el job

| Componente | Coste medido | % del p50 sin wb (2.09 ms) |
| :--- | ---: | ---: |
| Encolado de `track` (mono-hilo, tareas no sondeadas) | **1.34 µs** | **0.06 %** |
| El mismo encolado con `enabled=false` | 21 ns | 0.001 % |
| Un `put` del job sobre motor fresco (mediana de 200) | **0.146 ms** | — |
| Job completo (2 puts + serde, estimado ×2) | **≈ 0.29 ms** | **≈ 14 %** |
| Bloque de captura, B − C | +0.45 / +0.49 ms | ~28 % |

**El `track` en sí no es el coste** (1,34 µs, 0,06 %): lo es el trabajo que dispara. Y ese trabajo
tampoco explica el delta entero: ~0,29 ms atribuibles contra +3,6 ms observados es un factor ~12×.
Lo que sobra es **planificación bajo carga ajena**, no trabajo:

- **Carga anotada:** `Win32_Processor.LoadPercentage = 48 %` antes de la corrida publicada (12 CPU
  lógicos, otros carriles vivos); la corrida anterior fue con **79 %**. Bajo carga, trabajo de µs
  aparece como latencia de ms.
- **Prueba de que el efecto supera el ruido:** 4 de 4 repeticiones sin ritmo dan 155–181 %, y dentro
  de cada corrida las dos repeticiones coinciden (±7 puntos). El régimen con ritmo varía mucho más
  (29–54 %) y por eso **no** se usa para el veredicto.
- **Veredicto de calidad:** **paridad**, no certificate-grade. El delta absoluto bajo saturación es
  una **cota superior**, no una atribución. Lo atribuible son los 0,29 ms del job y los 1,34 µs del
  encolado; el resto se declara como ruido de planificación, no como coste del write-back.

## Lo que el criterio no fijó, y que decide el veredicto

El criterio dice «5 % **del p50 del proxy sin write-back**» sin decir **con qué upstream**. Aquí el
upstream es un mock que responde en el acto, así que el p50 del proxy es su **piso** (≈2,1 ms).
Contra ese piso, 0,29 ms de CPU por petición es ~14 % → **VIOLATED**. Contra el p50 de un LLM real
(cientos de ms a segundos), los mismos 0,29 ms absolutos son **<0,1 %** → MET.

No se elige el denominador que conviene: se publican los dos y el veredicto se emite contra el que
el criterio fijó (el medido). **Decisión que queda al owner** (no la tomo acá): (a) aceptar ~0,29 ms
de CPU por petición como coste declarado, (b) bajar el coste del job (dos `put` por turno →
uno/batch), o (c) calificar el criterio con un p50 de referencia explícito. Las tres son cambios de
alcance, no de medición.

## Impacto mapeado (Regla 0)

- **Leídos completos:** `vanta-proxy/src/writeback.rs` (419 L), `vanta-proxy/tests/proxy_wire.rs`
  (531 L), `vanta-proxy/src/main.rs` (83 L), `vanta-proxy/Cargo.toml` (41 L).
- **Leídos en parte (bloques que el cambio toca, hasta el final del bloque):**
  `vanta-proxy/src/server.rs` §`from_engine` (:118-205), §`process` (:256-299), §`capture_turn`
  (:648-678), §`AppState` (:44-81); `vanta-proxy/src/capture.rs` §`last_user_text`/§`turn_job`
  (:40-170); `vanta-proxy/src/config.rs` §`WritebackConfig` (:145-160) y §`ServerConfig`;
  `vanta-proxy/src/session.rs` §alias y §`session_key_from_headers`; `vanta-proxy/src/rate_limit.rs`
  (:60-164, para sacar el 429 del arnés); `src/sdk/api/namespaces.rs` §`count` (control positivo).
- **Referencias hacia dentro de `WriteBack::new`:** `server.rs:191` (producción), `writeback.rs`
  tests (:296, :325, :349, :377…), `capture.rs:241`, `memory_tools.rs:509,539,595`. **Ninguna cambia
  de firma**: `with_enabled` es aditivo y `new` delega en él con `true`.
- **Referencias salientes:** ninguna nueva — `std` + `tokio` ya presentes.
- **Veredicto:** cambio aditivo de 1 campo `bool`, 1 constructor y 1 rama predecible en `track`
  (con `enabled = true` en producción el resultado es idéntico: los 11 tests del módulo, incluido el
  de backoff real, siguen verdes). El instrumento vive en `tests/` y no entra en el binario.

## Steps

1. ✅ RED: `disabled_writeback_never_runs_the_job` / `enabled_writeback_runs_the_job` — falló por
   `with_enabled` inexistente (E0599), no por aserción.
2. ✅ GREEN: `WriteBack::with_enabled(persist_path, enabled)` + rama en `track`; 11/11 tests.
3. ✅ Instrumento de 3 brazos + micro + control positivo, con el criterio evaluado en código.
4. ✅ Corrida (2 repeticiones por régimen) y artefacto publicado.
5. ✅ Verificación (abajo).

## Verificación

- `cargo test -p vanta-proxy --lib writeback` → **11 passed**, 0 failed.
- `cargo test -p vanta-proxy` (crate completo, 17 binarios de test) → **todo verde**; el instrumento
  aparece como `ignored` (1 por diseño).
- `cargo test -p vanta-proxy --test find909_writeback_overhead -- --ignored --nocapture` → corre,
  escribe el artefacto y **falla a propósito** porque el criterio se viola (exit 1).
- `cargo fmt -p vanta-proxy -- --check` → limpio.
- `cargo clippy -p vanta-proxy --all-targets` → **0 avisos de `vanta-proxy`**. ⚠️ Declarado y **no
  causado por este cambio**: al compilar `vantadb` con el feature set de `vanta-proxy` (sin `cli`),
  `src/crypto.rs:1215,1239` (`VerifiedRegistryInfo`, `verify_registry_key`) quedan como dead code —
  su único llamador es `encryption.rs:329`, gated por `cli`. Con `-D warnings` eso rompe clippy en
  **cualquier** comando `-p vanta-proxy`, en `HEAD` (`97bfe7421`) y sin tocar nada. Fuera de zona
  (`src/**`): se declara, no se arregla acá.
- `cargo nextest run -p vantadb --profile audit --build-jobs 2` → **3077 tests run: 3077 passed, 4
  skipped** (gate de no-regresión de la suite core; este cambio no toca `vantadb`).
- `node scripts/docs/check-docs.mjs` → `GATING: all clear` · `check-links.mjs` → 0 enlaces markdown
  roto (1 wikilink, dentro del presupuesto) · `gen-index.mjs` (sin `--write`) → sin drift reportado.
- `node dev-tools/check-harness-contract.mjs --root .` → todos los gates `ok`.

## Review (P2-01)

Tier: **Fast** (`vanta-proxy/**`, `evals/results/**`, `docs/dev/**` — ningún path adversarial).
Verify: instrumento con poblaciones afirmadas (200/40 por brazo, 2 repeticiones, `errors = 0`),
**control positivo que falla si la captura no se dispara**, criterio fijado antes del número y
evaluado en código con exit code que puede fallar, y la descomposición publicada junto al veredicto
en vez de en su lugar. **approve** (revisión del mismo contexto, tier Fast: spot-check mecánico).
