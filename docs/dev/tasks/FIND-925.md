---
title: "FIND-925: el golden de la API publica corre en develop - job public-api-golden, nightly declarado y 100 lineas"
kind: task
status: active
description: "El unico test que detecta una ruptura de superficie publica estaba #[ignore] y su job era main-only: en develop nadie lo ejecutaba. Job nuevo `public-api-golden` con toolchain nightly (el hijo de public_api.rs:134 la fija), la guarda de rust-scope y techo de 20 min. Verificado local: PASS 75,949 s; la verificacion final es el run de develop tras el push."
---

# FIND-925: el golden de la API pública, en `develop`

## Metadata
- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-925`)
- **Origen:** cierre de `FIND-920` (2026-12-01) · **Ver:** `FIND-920`, `FIND-919`, `FIND-914`
- **Estado:** ✅ COMPLETED (2026-12-01) — commit `20c7bfe81`, job `public-api-golden`

## La premisa, medida en el remoto

- `46518397455` (push a `develop`, 2026-11-30): el check-run **`Public API Snapshot` = `skipped`**.
- Ruleset `23692587`: **15** contexts requeridos, `Public API Snapshot` **no** está entre ellos (ni `Semver Checks`).
- La invocación del YAML, verbatim, con el pin `1.95.0` como toolchain exterior: **`PASS [75.949s] 1 test run: 1 passed, 8 skipped`**.

⇒ **0 ejecuciones en `develop`**, y el único test que puede detectar una ruptura de superficie tarda 76 s.

## Las cuatro decisiones, con su razón

### 1. ¿Nightly? Sí — pero no por el harness

El **harness** no lo necesita: la corrida local pasa con `1.95.0` exterior. Lo necesita el **hijo** que lanza el test: `public_api.rs:134` fija `.toolchain("nightly")` → `rustup run nightly cargo rustdoc`, porque el rustdoc JSON es nightly-only. Y `rust-setup` instala **solo** el canal pedido (`action.yml:73-77`), así que un job en `1.95.0` no tendría `nightly` y el hijo fallaría.

⇒ el job declara `toolchain: nightly`: **un** instrumento, un `target/`, el rustdoc reusa lo que el harness acaba de construir. La alternativa (`1.95.0` + `rustup toolchain install nightly`) **sí** son dos instrumentos: rust-cache indexa por toolchain y el rustdoc del hijo recompilaría todas las deps en nightly dentro de un `target/` poblado por stable.

### 2. Guarda por path: la misma que `clippy`

`needs: [rust-scope]` con `rust == 'true' || rust-scope.result != 'success'`. Un push **sólo-docs** se omite por `if:` y reporta `skipped`. **Es correcto**: no hay superficie que el rustdoc pueda ver.

### 3. Required: **no todavía**, y no por prudencia genérica

Faltan **tres** historias, y no tres verdes cualesquiera:

1. un push con Rust, verde y con el test **ejecutado**;
2. superficie cambiada **sin** actualizar el golden → **ROJO**, y el verde siguiente tras actualizarlo (prueba de que falla por la razón correcta);
3. un push sólo-docs → `skipped`.

Añadirlo al ruleset es acto del owner.

### 4. Techo: `timeout-minutes: 20`, presupuesto derivado

| dato | valor | fuente |
|---|---|---|
caliente medido en CI (job / step) | **197 s / 116 s** | run `40592702090`, `main` |
frío **declarado** por el job gemelo | **~6 min** | `ci-rust.yml:384-386` |
peor local medido hoy (contención) | **627 s** | la misma invocación, esta sesión |

20 min = 3× el frío declarado, ~6× el caliente, ~2× el peor local.

## Verificación

- **Local, la invocación del YAML verbatim:** `PASS [75.949s]`, 1 ejecutado y 8 saltados (los 8 son los demás tests del binario).
- **La verificación de cierre es el run de `develop` tras el push** — no existe antes, y por eso la fila la nombra en vez de darla por hecha.
- `actionlint`: verde.

## Residuales declarados

1. `actionlint` local es **1.7.12** y CI pinea **1.7.7**: el hook avisa, "CI is the verdict".
2. El **frío real** del primer run de `develop` es la medición que falta; el `timeout` es presupuesto, no medición.
3. Sin push y sin tocar `Backlog.md`, `tests/api/**`, `src/**` ni `snapshot-certification.yml` (el bloque certificado no se edita: `FIND-907` reproducido).
