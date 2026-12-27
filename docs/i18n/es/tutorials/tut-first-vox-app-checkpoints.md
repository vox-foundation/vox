---
title: "Tutorial: primera aplicación .vox (puntos de control)"
description: "Puntos de control para una ruta mínima de compilación/ejecución"
category: "Tutorials"
status: "current"
sort_order: 3
schema_type: "HowTo"
---

# Primera aplicación `.vox` — puntos de control

Usa esta lista de verificación junto con [Creación de una lista de tareas colaborativa](tut-first-app.md) y los [ejemplos de referencia](../../../examples/golden/hello.vox).

## Punto de control A — análisis sintáctico

- [ ] Crea `app.vox` con una `fn` de nivel superior o usa `examples/golden/hello.vox`.
- [ ] `vox check app.vox` finaliza con **0** (o corrige los diagnósticos de análisis sintáctico).

## Punto de control B — verificación de tipos + HIR

- [ ] `vox check app.vox` no muestra errores de tipo.
- [ ] JSON opcional: `vox check app.vox --json` y confirmar que los diagnósticos incluyan `error_code` y `severity` cuando se emiten desde el pipeline compartido.

## Punto de control C — compilación / ejecución (cuando corresponda)

- [ ] `vox build app.vox` o la entrada de compilación documentada de tu proyecto.
- [ ] `vox run …` para el modo de script (consulta la [referencia de la CLI](../reference/cli.md)).

## Punto de control D — mens (opcional)

- [ ] Con la característica **`populi`**: prueba de humo local de `vox populi serve` (requiere tener `vox-ml-cli` instalado con la característica `populi`; véase [Más allá de la CLI](../reference/installation.md#beyond-the-cli) y [SSOT de Populi](../reference/populi.md)).

Cuando te quedes atascado, captura la salida de diagnóstico **completa** y contrástala con el [inventario del analizador](../reference/parser-ambiguity-inventory.md) y la [referencia de la CLI](../reference/cli.md).


