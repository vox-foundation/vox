---
title: "Parcours : données full-stack en un seul fichier"
description: "Comment livrer un modèle de base de données et un composant UI sans écrire de couche API distincte dans Vox."
category: "Getting Started"
sort_order: 3

schema_type: "HowTo"
---

# Parcours : données full-stack en un seul fichier

## La taxe de duplication du développement web moderne

Pour créer une simple « liste de tâches » ou afficher un enregistrement de base de données dans la plupart des applications modernes, vous devez dupliquer la structure de données dans trois couches distinctes :

1. **La base de données** : une migration SQL ou un schéma Prisma (`table tasks...`).
2. **L'ORM backend** : La logique de structure reliant la base de données à la logique (par ex., une struct Rust).
3. **La couche API** : Un point de terminaison HTTP Express/Axum pour sérialiser la structure en JSON.
4. **Le frontend** : Une `interface Task { id: string, title: string }` TypeScript reflétant la sortie de la requête.

Cela provoque une friction extrême lorsqu'un seul champ change, ce qui casse les API et oblige les développeurs à parcourir cinq fichiers pour le moindre ajustement de données.

## Le paradigme Vox : sans couche API

Vox vous permet de déclarer cela à partir d'une seule et unique source de vérité. Une seule définition `table` se compile en la structure Rust appropriée et les liaisons SQLite. Une seule fonction `server`/`query`/`mutation` crée un gestionnaire Axum *et* le client de sérialisation TypeScript correspondant (`vox-client.ts`). Une déclaration `component` appelle ensuite directement la fonction serveur comme si elle était native du client React.

Vous évitez d'écrire du code répétitif. La synchronisation d'état et la vérification des types s'effectuent en toute sécurité sur l'ensemble de la pile verticale à la compilation.

## Extrait principal : la tranche verticale

Vous trouverez ci-dessous un frontend React et un backend Rust complets et fonctionnels dans un seul fichier `.vox`.

```vox
// 1. DDL & Struct defined once entirely.
table Task {
    title: str
    done: bool
    owner: str
}

// 2. Server query and mutation automatically generated. Typed args enforce contract.
query list_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str, owner: str) to Result[str] {
    db.Task.insert({ title: title, done: false, owner: owner })?
    return Ok("created")
}

// 3. UI logic emitted as a plain React component (TSX) for the external frontend.
component TaskList() {
    state count: int = 0
    view: column(gap=2) {
        text() { "Tasks" }
    }
}

// Server Side Routing mapped directly to the UI elements.
routes {
    "/" to TaskList
}
```

## Exécution du processus

1. Placez le code dans `src/main.vox`.
2. Initialiser et exécuter :

   ```bash
   vox build src/main.vox -o dist
   vox run src/main.vox
   ```

3. Vox compilera instantanément le type `Task` en une structure Rust, créera automatiquement la table SQLite via Codex, lancera le serveur Axum et compilera le bundle React.

## Maturité et limitations

- **Maturité :** `beta` — la pile web et les liaisons Codex sont des surfaces en développement actif ; vérifiez par rapport aux exemples de référence pour votre version du compilateur.
- **Identifiants de limitation :** [L-021](../../../contracts/journeys/limitations.v1.yaml) (les stockages Codex locaux à l'espace de travail et canoniques peuvent diverger si les chemins d'environnement sont mal définis).

## Analyses approfondies

Pour examiner comment le compilateur gère cela de manière transparente :

- **[Détails de l'architecture du compilateur](../explanation/expl-architecture.md)**
- **[ADR 010 — TanStack comme colonne vertébrale web de Vox](../adr/010-tanstack-web-spine.md)** : Pourquoi les composants React générés par Vox utilisent TanStack Query en interne pour maintenir un état réactif sans écrans de chargement.
- **[Plan d'interopérabilité frontend externe 2026](../architecture/external-frontend-interop-plan-2026.md)** : Comment une application React externe importe les composants émis par Vox et appelle les points de terminaison Vox via le fichier `vox-client.ts` généré.
- **[Explication : Architecture web Vox et interopérabilité TypeScript](../reference/vox-web-stack.md)** : SSOT expliquant les frontières de compilation entre l'AST Vox et l'émission de fichiers `.tsx`.
