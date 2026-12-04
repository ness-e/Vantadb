---
title: "FIND-950 - Formula/README remite a un script inexistente (refutada)"
kind: task
status: completed
tags: [vantadb, docs, packaging, homebrew, refuted]
---

# FIND-950: refutada — la referencia colgante nunca existió

## Metadata
- **Plan file:** [2026-12-04-correcciones-lote.md](../plans/2026-12-04-correcciones-lote.md)
- **Creado:** 2026-12-04
- **Estado:** ✅ COMPLETED — refutada: la premisa no se sostiene contra la historia de git

## La fila del Backlog
> `Formula/README.md` referencia un script que ya no existe — `Formula/README.md:40` · `scripts/update-homebrew-formula.sh` (borrado en `4912a2d95`)
> Dice "verify and update the SHA256 checksums" remitiendo al script eliminado

## La medición que la refuta
```
git log --oneline -S'update-homebrew-formula' -- Formula/README.md
  (sin resultados)
```
El string **nunca apareció** en la historia de ese fichero. Y en el commit que borró el script (`4912a2d95`), `Formula/README.md:40` ya decía:

> Before the first install of a new version, verify and update the SHA256 checksums in `vantadb.rb`.

## Dónde vive el procedimiento (verificado)
- `Formula/vantadb.rb:8-11` — el bucle `for plat … curl …*.tar.gz.sha256` con las 4 plataformas.
- `packaging/homebrew/vantadb.rb:8-16` — nombra el script borrado **para decir que ya no existe** y da el bucle equivalente.

Ninguno de los dos remite a un fichero inexistente: el segundo lo nombra en pasado, como explicación.

## Contrato
`rg -n 'update-homebrew-formula' --glob '!target' .` no encuentra **ninguna** instrucción que remita al script: solo el Backlog, un task file histórico (`F0-4-version-bump.md`), la nota de avance y el comentario de `packaging/homebrew/vantadb.rb:14` que lo declara borrado.

## Deuda
Ninguna. La fila se apoyaba en una lectura del fichero que no coincide con su contenido ni con su historia.
