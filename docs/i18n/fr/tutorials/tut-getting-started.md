---
title: "Premiers pas : du bac à sable en 60 secondes au Full-Stack et à l'IDE Axis"
description: "Exécutez votre premier programme .vox en 60 secondes, créez une application full-stack en un seul fichier en 5 minutes et lancez l'Axis Agent Workbench en 15 minutes."
category: "Tutorials"
status: "current"
sort_order: 1
topic: "language-grammar"
domain: "language"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["Vox installation", "getting started Vox", "AI programming language tutorial", "Rust TypeScript compiler"]
code_anchors:
  - "examples/golden/getting_started.vox"
  - "crates/vox-cli/src/main.rs"
---

# Premiers pas : du bac à sable de 60 secondes au full-stack et à l'IDE Axis

<!-- kb:summary -->
Ce guide de démarrage rapide accompagne les développeurs dans la découverte de Vox en trois étapes pratiques : premièrement, exécuter immédiatement `.vox` en 60 secondes dans le playground du compilateur dans le navigateur ou dans l'interpréteur `vox run` en bac à sable, sans aucune attente de compilation ; deuxièmement, écrire en 5 minutes une application full-stack dans un seul fichier combinant des déclarations `table`, `query`, `mutation`, `server`, `component` et `tool` ; et troisièmement, compiler la CLI `vox` à partir des sources en 15 minutes pour exécuter des journaux `workflow`/`activity` durables et lancer l'atelier de bureau Vox Axis.
<!-- /kb:summary -->

Choisissez le niveau de départ qui correspond à ce que vous souhaitez construire dès maintenant :

```vox-diagram
graph {
    direction: right
    node T1: "60 Seconds: Zero-Install Playground & vox run"
    node T2: "5 Minutes: Single-File Full-Stack App"
    node T3: "15 Minutes: Source Build, Workflows & Axis GUI"
    T1 -> T2
    T2 -> T3
}
```

---

## 1. Bac à sable sans installation en 60 secondes

Vous n'avez **pas** besoin de compiler l'espace de travail Rust pour essayer Vox. Vous pouvez exécuter immédiatement des programmes `.vox` dans l'[environnement de test interactif du compilateur `.vox`](../index.mdx#try-it) ou, si `vox` est déjà dans votre `PATH`, exécuter directement n'importe quel script `.vox` dans l'interpréteur isolé par capacités (`vox run --interp`).

Créez un seul fichier `hello_tasks.vox` :

```vox
table Task {
    title: str
    done:  bool
}

query count_tasks() to int {
    return len(db.Task.all())
}

tool "Mark a task complete in the database" complete_task(id: Id[Task]) to Result[str] {
    db.Task.delete(id)?
    return Ok("done")
}

mutation seed_and_complete() to Result[str] {
    let id = db.Task.insert({ title: "Run Vox in 60 seconds", done: false })?
    print("Tasks queued: " + str(count_tasks()))
    let status = complete_task(id)?
    print("Tasks remaining: " + str(count_tasks()))
    return Ok(status)
}
```

Exécutez-le immédiatement dans l'interpréteur sans aucune étape de compilation Rust :

```bash
vox run --interp hello_tasks.vox
```

Ce qui se passe dans ces 22 lignes :
- **`table Task { ... }`** définit une table en mémoire ou Turso/SQLite avec une clé primaire typée (`Id[Task]`).
- **`query count_tasks() to int`** déclare une requête de base de données en lecture seule.
- **`tool "..." complete_task(...) to Result[str]`** expose un outil Model Context Protocol (MCP) appelable par l'IA qui renvoie `Result[str]` (`Ok` ou `Error`) au lieu de lever des exceptions cachées.

---

## 2. Application full-stack monofichier en 5 minutes

Cette section n'est que l'esquisse : un fichier, quelques déclarations, puis `vox check` et `vox run`. La construction de la liste de tâches est présentée dans [Première application full-stack](tut-first-app.md). La sortie côte à côte SQL, Axum et React figure dans le [guide pas à pas full-stack](tut-fullstack-walkthrough.mdx).

Lorsque vous êtes prêt à transformer un script en une application web full-stack (schéma de base de données + points de terminaison HTTP Rust Axum + interface utilisateur React/TypeScript), générez la structure d'un projet :

```bash
vox init my-app
cd my-app
```

Ouvrez `src/main.vox`. Un seul fichier `.vox` déclare votre modèle de données, vos points de terminaison de serveur backend, votre composant d'interface utilisateur réactif et vos routes HTTP :

```vox
table Note {
    title: str
    content: str
    created_at: str
}

server add_note(title: str, content: str) to Result[str] {
    return Ok("Added: " + title)
}

server list_notes() to Result[str] {
    return Ok("[]")
}

component App() {
    view: column(raw_class="app") {
        heading(level=1) { "My Vox App" }
        text() { "Edit src/main.vox to get started" }
    }
}

routes {
    "/" to App
}
```

### Comment un seul fichier `.vox` se compile vers 4 cibles

![Un fichier .vox se ramifiant vers une base de données, un serveur et une interface utilisateur de navigateur](../assets/one-file-three-layers.png)

| Déclaration | Rôle | Ce que `vox build` émet |
|---|---|---|
| `table Note { ... }` | Source unique de vérité pour les données | DDL SQLite/Turso + diff de migration + structures de ligne Rust/TS typées |
| `server add_note(...)` | Point de terminaison d'écriture backend | Gestionnaire de route Rust Axum typé avec propagation d'erreurs `Result[T]` |
| `server list_notes()` | Point de terminaison de lecture backend | Gestionnaire de route Rust Axum typé + client fetch TypeScript généré |
| `component App()` | Interface navigateur réactive | Composant TypeScript / React (`.tsx`) |
| `routes { "/" to App }` | Table de routage d'URL | Liaisons de routeur client et serveur |

Vérifiez les types et exécutez votre application :

```bash
vox check src/main.vox
vox run src/main.vox
```

---

## 3. Harnais d'agent en 15 minutes, flux de travail durables et interface graphique Axis

> [!NOTE]
> **Compilation de `vox` depuis les sources :** Les compilations pré-1.0 de l'espace de travail compilent le compilateur Rust, l'orchestrateur et les crates de runtime natif depuis les sources (`rust-toolchain.toml` épingle le canal Rust de l'espace de travail). Consultez [Installer Vox](../reference/installation.md) pour les prérequis de plateforme.

### Étape 1 : Installer, puis vérifier

Installez à partir des sources avec [Installer Vox](../reference/installation.md#quick-install-from-source). Les mêmes commandes de clonage et `cargo install` se trouvent dans le [README du dépôt](https://github.com/vox-foundation/vox#trying-it). Ce tutoriel ne les répète pas. Confirmez ensuite la chaîne d'outils :

```bash
vox doctor
```

### Étape 2 : Ajouter un flux de travail durable résistant aux pannes

Contrairement aux fonctions ordinaires qui perdent leur état si un serveur redémarre en cours de requête, les blocs `activity` et `workflow` journalisent chaque ordinal d'étape dans SQLite/Turso afin que les exécutions interrompues soient rejouées de manière déterministe :

```vox
activity charge_card(amount_cents: int) to Result[str] {
    if amount_cents > 50000 {
        return Error("Amount exceeds single-charge limit")
    }
    return Ok("tx_verified_9001")
}

workflow process_subscription(amount_cents: int) to str {
    let res = charge_card(amount_cents)
    match res {
        Ok(tx) => "Charged receipt: " + tx
        Error(reason) => "Declined: " + reason
    }
}
```

### Étape 3 : Lancer l'atelier de bureau Vox Axis

Démarrez le démon orchestrateur et ouvrez l'[Atelier de bureau Vox Axis](../how-to/how-to-axis-workbench.md) (`vox-gui`) pour inspecter les appels d'outils MCP en direct, les commandes de posture risque/embrayage Loquela (`Alt+1..4`), le studio documentaire multiformat non modal (`Read | Split | Edit`) et l'atlas d'architecture 3D `VRBS ROMA` :

```bash
cargo run -p vox-gui
```

![Doc Studio non modal ancré à droite à côté de la vue Base de connaissances mémoire dans Vox Axis](../assets/axis/doc-reader-arcane.webp)

### Étape 4 : Interrogez votre base de connaissances, OpenWiki et la boucle de recherche approfondie

Une fois Vox en cours d'exécution sur votre projet (ou sur tout dépôt Rust, TypeScript, Python ou Go existant intégré via `vox repo init`), vous pouvez effectuer une recherche dans votre base de connaissances fédérée à 3 couches, générer un OpenWiki auto-réparateur à 5 couches ou exécuter une synthèse approfondie auditée par citations :

```bash
vox kb status
vox ci wiki-sync --polyglot --status
vox research run "How do Vox durable workflows journal activity steps?" --lane fast --json
```

## Étapes suivantes

Chaque lien est dédié à une seule tâche. Restez sur cette page pour cette tâche.

- **[Recherche approfondie, vérification préalable et publication Scientia](tut-deep-research-and-scientia.mdx)** — cadrer les investigations avec des archétypes statistiques, piloter `+1 Wave Refinement`, délimiter `Index Now` par rapport à la mise en quarantaine et préparer des paquets `arXiv.org` en 7 étapes.
- **[Bases de connaissances, OpenWiki auto-réparateur et Doc Studio](tut-knowledgebase-and-openwiki.mdx)** — fédérer `vox_baseline` + `~/.vox/library/` + `docs/wiki/`, générer des hubs OpenWiki en 5 couches avec des délimiteurs automatiques protégés, exécuter l'auto-réparation de niveau 1/niveau 2 et rédiger de la documentation multiformat.
- **[Première application full-stack](tut-first-app.md)** — complétez la liste de tâches : mutations, composant et route.
- **[Parcours full-stack interactif](tut-fullstack-walkthrough.mdx)** — comparez un fichier `.vox` avec le code SQL, Axum et React qu'il génère.
- **[Interface utilisateur avec des appels de vue VUV](tut-ui-integration.md)** — composer des arbres `component`, l'itération et les kwargs de style typés.
- **[Utiliser un composant React depuis Vox](use-a-react-component-from-vox.md)** — importer un composant React existant.
- **[Acteurs](tut-actor-basics.md)** — acteurs persistants et identité.
- **[Flux de travail durables](tut-workflow-durability.md)** — activités rejouables, minuteurs et reprise après plantage. Le court flux de travail de la section 3 n'est pas cette leçon.
- **[Atelier de bureau Vox Axis](../how-to/how-to-axis-workbench.md)** — contrôles de posture Loquela, épingles `@kb`, Doc Dock non modal et disposition des panneaux.
- **Adaptateurs publiés** — [Qwen3 0.6B](https://huggingface.co/vox-foundation/vox-mens-qwen3-0.6b), [1.7B](https://huggingface.co/vox-foundation/vox-mens-qwen3-1.7b), [4B](https://huggingface.co/vox-foundation/vox-mens-qwen3-4b) et l'[index](https://huggingface.co/vox-foundation/vox-mens-index). `vox mens hub download --repo vox-foundation/vox-mens-qwen3-4b --output-dir <dir>` récupère une carte lorsque `vox-ml-cli` est compilé avec `mens-hf-hub`. L'adaptateur 8B n'est pas public.
- **[Référence de la syntaxe du langage](../reference/ref-syntax.md)** — types, filtrage par motif et décorateurs.
