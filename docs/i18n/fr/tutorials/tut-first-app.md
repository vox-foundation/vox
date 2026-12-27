---
title: "Tutoriel : Créer une liste de tâches collaborative"
description: "Créez une application Task full-stack de bout en bout avec Vox : tables de schéma, requêtes, mutations, composants réactifs, routage et exécution en direct."
category: "Tutorials"
status: "current"
sort_order: 2
topic: "code-generation"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutoriel : Créer une liste de tâches collaborative

<!-- kb:summary -->
Tutoriel full-stack étape par étape pour créer une application de liste de tâches persistante dans un seul module `.vox`. Couvre l'initialisation d'un espace de travail avec `vox init`, la déclaration d'un schéma `table Task` adossé à SQL, l'ajout de points de terminaison `query` et `mutation` avec propagation d'erreurs `Result[str]`, la création d'un `component` d'interface utilisateur réactif avec des liaisons de routes, et l'exécution de `vox check`, `vox build` et `vox run`.
<!-- /kb:summary -->

Apprenez à créer une liste de tâches full-stack dans un seul fichier `.vox` : une `table`, une `query`, une `mutation`, un `component` et une route.

Commencez ici après l'ébauche de [Prise en main §2](tut-getting-started.md). La sortie côte à côte du compilateur est le [guide pas à pas full-stack](tut-fullstack-walkthrough.mdx). Les étapes d'installation se trouvent dans [Installer Vox](../reference/installation.md).

![Deux ordinateurs portables partageant une même liste de tâches via un serveur et une base de données](../assets/collaborative-task-list.png)

## 1. Initialisation du projet

Créez un nouveau répertoire et initialisez une application Vox :

```bash
mkdir vox-task-list
cd vox-task-list
vox init
```

## 2. Définir le modèle de données

Ouvrez `src/main.vox`. Nous allons commencer par définir ce qu'est une « Tâche ». À l'aide du mot-clé `table`, nous créons une table de base de données persistante.

```vox
table Task {
    title: str
    done: bool
}
```

## 3. Implémenter la logique serveur

Ensuite, nous ajoutons les fonctions `mutation` et `query` pour interagir avec la base de données.

```vox
query get_tasks() to int {
    return len(db.Task.all())
}

mutation create_task(title: str) to Result[str] {
    db.Task.insert({ title: title, done: false })?
    return Ok("created")
}
```

## 4. Construire l'interface utilisateur

Maintenant, nous allons créer le frontend à l'aide d'une déclaration `component`. Les composants Vox utilisent une syntaxe de type JSX et se compilent en simples composants React/TSX consommés par le frontend externe.

```vox
component TaskList() {
    view: text() { "Hello Vox" }
}
```

## 5. Tout assembler

Enfin, nous associons une route à notre composant `TaskList`.

```vox
routes {
    "/" to TaskList
}
```

## 6. Compilation et exécution

Compilez votre application et démarrez le serveur de développement :

```bash
vox check src/main.vox
vox build src/main.vox
vox run src/main.vox
```

Visitez `http://localhost:3000` pour voir votre liste de tâches collaborative en action !

---

**Étapes suivantes** :
- [Parcours interactif full-stack](tut-fullstack-walkthrough.mdx) — Inspectez côte à côte la sortie SQL, Axum et React TSX générée.
- [Liste de vérification des points de contrôle](tut-first-vox-app-checkpoints.md) — Vérifiez votre pipeline minimal de compilation et d'exécution.
- [Principes de base des acteurs](tut-actor-basics.md) — Ajoutez une collaboration en temps réel avec un état partagé.
- [Flux de travail durables](tut-workflow-durability.md) — Automatiser les rappels de tâches.
- [Gérer les bases de connaissances et OpenWiki auto-réparateur](tut-knowledgebase-and-openwiki.mdx) — Générez automatiquement des hubs OpenWiki à 5 couches à partir de votre schéma et de vos routes.
- [Recherche approfondie et publication Scientia](tut-deep-research-and-scientia.mdx) — Connectez des benchmarks empiriques au cycle vertueux de la recherche à la publication.
