---
title: "FIND-454: el placeholder 0.0.0-stage sigue en npm; la remoción requiere 2FA del owner y quedó documentada"
kind: task
status: in-progress
description: "Medido: npm view vantadb-node time sigue listando 0.0.0-stage junto a 0.9.0; latest apunta a 0.9.0, así que npm install nunca lo elige. La causa raíz (npm stage publish) ya no existe en el repo. Quitar la versión exige npm unpublish con 2FA del owner: OIDC no borra versiones. Queda como acción del owner, con el comando exacto en PUBLISH.md."
---

# FIND-454: placeholder `0.0.0-stage` en el registry de npm

## Metadata

- **Fuente:** fila `FIND-454` de `docs/dev/Backlog.md:433` · plan `docs/dev/plans/2026-12-04-correcciones-lote.md:103` · origen auditoría profunda v0.9.0 (2026-10-20)
- **Esfuerzo:** 🟢 1h
- **Prioridad:** 🟢 Baja (nice-to-have)
- **Tipo:** estado de registry externo + documentación operativa
- **Creado:** 2026-12-06
- **Estado:** ⏳ IN PROGRESS — parte documental cerrada; la remoción es del owner
- **Medición:** `npm view vantadb-node time --json` → `{"created":"2026-10-20T07:18:32.983Z","modified":"2026-10-20T07:20:44.571Z","0.0.0-stage":"2026-10-20T07:18:32.983Z","0.9.0":"2026-10-20T07:20:44.367Z"}` · `npm view vantadb-node dist-tags --json` → `{"latest":"0.9.0"}`. Premisa **confirmada** (sin cambio respecto de la fila).
- **Archivos tocados:** `docs/dev/workflow/PUBLISH.md`, `docs/dev/tasks/FIND-454.md`
- **SDP:** base + pins `ci-cd-and-automation`, `git-workflow-and-versioning`, `security-and-hardening`. Cargadas: `ci-cd-and-automation`, `git-workflow-and-versioning`. `security-and-hardening` aplica al sub-tema credenciales (por qué CI no puede despublicar).

## Premisa re-medida en `HEAD` (H-02)

| Afirmación de la fila | Medición 2026-12-06 | Veredicto |
|---|---|---|
| «el dist-tag `latest` ya apunta a 0.9.0» | `dist-tags` → `{"latest":"0.9.0"}` | **CONFIRMADA** |
| «la version placeholder sigue visible» | `time` lista `0.0.0-stage` con la marca del primer publish (07:18:32Z, dos minutos antes de `0.9.0`) | **CONFIRMADA** |
| «`npm install` no la elige» | `latest` = `0.9.0`; ningún dist-tag selecciona el placeholder | **CONFIRMADA** |

## Por qué no se puede arreglar desde el repo

1. **No hay nada en el repo que la produzca.** `rg -n "0\.0\.0-stage"` solo encuentra ficheros de reporte/runbook (`dev-tools/reports/package-stats.*`, `docs/…`), nunca un comando. El placeholder lo creó un `npm stage publish` manual (post-mortem 0.9.0, §npm): npm crea la entrada de versión con `0.0.0-stage` y después reemplaza el contenido por el del paquete staged.
2. **La recurrencia ya está prevenida.** `release-npm-node.yml:266` publica con `npm publish` a secas (nunca `stage publish`), autenticando con OIDC (`:25` `id-token: write`, `:168` en el job de publish; np. `npm publish --provenance`).
3. **La remoción exige un token de usuario, no el de CI.** npm trusted publishing (OIDC) autoriza *publicar* versiones nuevas; no autoriza `npm unpublish`, que requiere una sesión de usuario con 2FA. Es una mutación de un registry público con credenciales del owner ⇒ no es una acción de agente.

## Fix aplicado (documental)

`docs/dev/workflow/PUBLISH.md` §npm Node → «Measured state of the package» (`:236-262`): el bullet que ya citaba el placeholder ahora incluye

- el comando de remoción con su verificación (`npm unpublish vantadb-node@0.0.0-stage --force` · `npm view vantadb-node time --json` → la clave desaparece, `0.9.0` queda),
- el motivo por el que CI no puede hacerlo (OIDC ≠ unpublish), y
- la evidencia de que la recurrencia está prevenida (`npm publish` + `:266`).

Se descartó la otra opción que ofrecía la fila (un párrafo en `vantadb-node/README.md`): explicarle a un usuario un artefacto interno del registry en la página del paquete es ruido; el runbook es donde el release driver mira.

## Verificación

- `npm view vantadb-node time --json` → confirmado (arriba).
- `rg -n "npm publish" .github/workflows/release-npm-node.yml` → `:266` sin `stage`.
- `rg -n "stage publish|E_STAGE_REQUIRED" .github/workflows/` → sin usos (solo prohibición en el post-mortem).
- La verificación final de la fila («la página del paquete no muestra `0.0.0-stage`») **solo puede pasar después del unpublish del owner**.

## Deuda declarada (owner)

| Acción | Comando | Quién |
|---|---|---|
| Despublicar la versión placeholder | `npm unpublish vantadb-node@0.0.0-stage --force` (sesión npm con 2FA del owner del paquete, `DevpNess`) | owner |

Sin esa acción la fila no puede cerrar: el contrato es el estado del registry, no el texto.
