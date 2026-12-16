---
title: "FIND-911: FIND-908 cambio la firma de handle_initialize y rompio un test del server"
kind: task
status: completed
description: "El cambio de firma de FIND-908 dejo atras vantadb-server/tests/mcp_integration.rs (E0061). Latente: vantadb-server no esta en la suite del camino rapido, asi que ningun gate local lo veia. Cerrado con el call site arreglado y verificado por cargo check -p vantadb-server --tests + rg de los otros 11 sitios."
---

# FIND-911: el call site del server que el cambio de firma dejo atras

## Metadata

- **Fuente:** `docs/dev/Backlog.md` (fila `FIND-911`)
- **Origen:** cierre de `FIND-908` (2026-11-30) — **Ver:** `FIND-908`
- **Esfuerzo:** 10 min · **Prioridad:** 🟠 Alta (bloqueaba el push)
- **Estado:** ✅ COMPLETED - el call site pasa `&full_config()` y los 11 restantes ya tenian dos argumentos

## Premisa

`FIND-908` cambio la firma a `handle_initialize(params, config)` (`vantadb-mcp/src/handlers/initialize.rs:53`) para que `initialize` pudiera anunciar el conteo del perfil activo. El carril de `FIND-904`/`WIRE-19` lo detecto y lo reporto como colateral en vez de arreglarlo (zona ajena):

```
E0061: this function takes 2 arguments but 1 argument was supplied
  --> vantadb-server/tests/mcp_integration.rs:33
```

**Por que nadie lo vio en local:** `vantadb-server` **no esta en la suite del camino rapido** (`verify_changed.ps1` mira el crate tocado). Es la misma clase que `FIND-903`: la fila se verifica en el crate que la implementa y el dano vive en otro.

## Medicion

```
rg -n 'handle_initialize\(' --glob '*.rs'   → 12 sitios; 11 ya con dos argumentos, 1 con uno
cargo check -p vantadb-server --tests       → exit 101 (E0061)   ← RED
cargo check -p vantadb-server --tests       → exit 0 (24 s)      ← GREEN
```

## Contrato

El call site pasa el config que el test ya construye (`full_config()`), sin cambiar el test ni relajar la asercion:

```diff
- let init_res = handle_initialize(None).expect("Initialization failed");
+ let init_res = handle_initialize(None, &full_config()).expect("Initialization failed");
```

## Verificacion

- `cargo check -p vantadb-server --tests` → **exit 0** (24 s).
- `rg 'handle_initialize\('` → los **12** sitios con dos argumentos.
- **Commit:** `15173ac78`.
