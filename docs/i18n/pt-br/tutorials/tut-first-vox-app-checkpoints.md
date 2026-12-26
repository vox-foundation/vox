---
title: "Tutorial: primeiro app .vox (checkpoints)"
description: "Pontos de verificação para um caminho mínimo de compilação/execução"
category: "Tutorials"
status: "current"
sort_order: 3
schema_type: "HowTo"
---

# Primeiro app `.vox` — pontos de verificação

Use esta lista de verificação ao lado de [Construindo uma lista de tarefas colaborativa](tut-first-app.md) e dos [exemplos de referência](../../../examples/golden/hello.vox).

## Ponto de verificação A — análise sintática

- [ ] Crie `app.vox` com uma `fn` de nível superior ou use `examples/golden/hello.vox`.
- [ ] `vox check app.vox` sai com **0** (ou corrija os diagnósticos de análise sintática).

## Checkpoint B — verificação de tipos + HIR

- [ ] `vox check app.vox` não exibe erros de tipo.
- [ ] JSON opcional: `vox check app.vox --json` e confirme que os diagnósticos contêm `error_code` e `severity` quando emitidos pelo pipeline compartilhado.

## Checkpoint C — build / execução (quando aplicável)

- [ ] `vox build app.vox` ou a entrada de build documentada do seu projeto.
- [ ] `vox run …` para o modo de script (consulte a [referência da CLI](../reference/cli.md)).

## Checkpoint D — mens (opcional)

- [ ] Com o recurso **`populi`**: smoke test local de `vox populi serve` (requer `vox-ml-cli` instalado com o recurso `populi`; consulte [Além da CLI](../reference/installation.md#beyond-the-cli) e [SSOT do Populi](../reference/populi.md)).

Quando ficar travado, capture a saída de diagnóstico **completa** e faça a verificação cruzada com o [inventário do parser](../reference/parser-ambiguity-inventory.md) e a [referência da CLI](../reference/cli.md).


