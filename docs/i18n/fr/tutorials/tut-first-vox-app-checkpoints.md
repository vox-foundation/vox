---
title: "Tutoriel : première application .vox (points de contrôle)"
description: "Points de contrôle pour un chemin de compilation/exécution minimal"
category: "Tutorials"
status: "current"
sort_order: 3
schema_type: "HowTo"
---

# Première application `.vox` — points de contrôle

Utilisez cette liste de contrôle en parallèle de [Construire une liste de tâches collaborative](tut-first-app.md) et des [exemples de référence](../../../examples/golden/hello.vox).

## Point de contrôle A — analyse syntaxique

- [ ] Créer `app.vox` avec une `fn` de niveau supérieur ou utiliser `examples/golden/hello.vox`.
- [ ] `vox check app.vox` se termine avec le code **0** (ou corrigez les diagnostics d'analyse syntaxique).

## Point de contrôle B — vérification de types + HIR

- [ ] `vox check app.vox` n'affiche aucune erreur de type.
- [ ] JSON facultatif : `vox check app.vox --json` et confirmer que les diagnostics comportent `error_code` et `severity` lorsqu'ils sont émis depuis le pipeline partagé.

## Point de contrôle C — compilation / exécution (le cas échéant)

- [ ] `vox build app.vox` ou le point d’entrée de compilation documenté de votre projet.
- [ ] `vox run …` pour le mode script (voir la [référence CLI](../reference/cli.md)).

## Point de contrôle D — mens (facultatif)

- [ ] Avec la fonctionnalité **`populi`** : test de fumée local de `vox populi serve` (nécessite que `vox-ml-cli` soit installé avec la fonctionnalité `populi` ; voir [Au-delà de la CLI](../reference/installation.md#beyond-the-cli) et [SSOT Populi](../reference/populi.md)).

En cas de blocage, capturez la sortie de diagnostic **complète** et recoupez-la avec l'[inventaire de l'analyseur syntaxique](../reference/parser-ambiguity-inventory.md) et la [référence CLI](../reference/cli.md).


