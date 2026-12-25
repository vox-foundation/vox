---
title: "Écosystème et outillage"
description: "Aperçu du flux de travail du compilateur, du bundler, du gestionnaire de paquets, de l'exécuteur de tests et de l'outillage LSP de la CLI vox."
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---
# Écosystème et outillage

> **Note :** Cette page décrit l'expérience développeur **visée**. Le binaire **`crates/vox-cli`** implémente aujourd'hui un **sous-ensemble** de commandes (`build`, `check`, `test`, `run`, `bundle` ; `fmt` / `install` échouent tant qu'elles ne sont pas branchées ; `lsp`). Options actuelles faisant référence : **[`ref-cli.md`](../reference/cli.md)**.

Vox est livré avec une chaîne d'outils de développement complète : compilateur, bundler, exécuteur de tests, formateur, gestionnaire de paquets et serveur de langage — le tout convergeant vers la CLI **`vox`** comme point d'entrée principal.

---

## Commandes CLI

### `vox build`

Compilez un fichier `.vox` en Rust et en TypeScript :

```bash
# Basic build
vox build app.vox -o dist
```

Le mode surveillance et d'autres options pourraient être ajoutés plus tard ; utilisez `vox build --help` et [`ref-cli.md`](../reference/cli.md) pour voir ce que le binaire expose **actuellement**.

**Structure de sortie typique (CLI minimale)** — les noms de fichiers varient selon le programme ; Rust est placé sous `target/generated/` :
```text
dist/
├── backend/      # Generated Rust (Axum server)
│   ├── src/
│   │   └── main.rs
│   └── Cargo.toml
└── frontend/     # Generated TypeScript (React)
    ├── src/
    │   └── App.tsx
    └── package.json
```

### `vox bundle`

Livrez un seul binaire lié statiquement contenant frontend + backend + SQLite :

```bash
# Release build targeting Linux
vox bundle app.vox --release --target x86_64-unknown-linux-musl

# Debug build (default)
vox bundle app.vox
```

### `vox test`

Exécuter les fonctions décorées avec `@test` :

```bash
vox test tests.vox
```

Cela compile les fonctions de test en blocs Rust `#[test]` et les exécute avec `cargo test`.

### `vox fmt`

**Binaire minimal aujourd'hui :** `vox fmt` **se termine avec une erreur** tant que `vox-fmt` ne correspond pas à l'AST actuel. Le travail de formatage se trouve dans la crate `vox-fmt`.

```bash
vox fmt app.vox
```

Voir [`ref-cli.md`](../reference/cli.md).

### `vox lsp`

Lancer le serveur Language Server Protocol :

```bash
vox lsp
```

Voir [Serveur de langage](#language-server-lsp) ci-dessous pour plus de détails.

### Gestion des paquets (`vox add` / `vox sync` / `vox pm`)

**`vox install` a été supprimé** (aucune sous-commande CLI). Utilisez **`vox add`**, **`vox lock`**, **`vox sync`** et **`vox pm`** selon [`reference/cli.md`](../reference/cli.md) ; consultez la correspondance complète dans [`pm-migration-2026.md`](../reference/pm-migration-2026.md).

### `vox vendor`

Arborescences hors ligne : utilisez **`vox pm vendor`**. Remplissez d'abord `.vox_modules/dl/` avec **`vox sync`**.

---

## Serveur de langage (LSP)

La crate `vox-lsp` fournit la prise en charge des IDE via le [Language Server Protocol](https://microsoft.github.io/language-server-protocol/).

### Fonctionnalités actuelles

| Fonctionnalité | Statut |
|---------|--------|
| Diagnostics d'erreur de syntaxe | ✅ Implémenté |
| Diagnostics d'erreur de type | ✅ Implémenté |
| Atteindre la définition | 🔜 Planifié |
| Complétion | 🔜 Planifié |
| Infos au survol | 🔜 Prévu |

### Configuration

1. Compiler le serveur LSP :
   ```bash
   cargo build --release -p vox-lsp
   ```

2. Configurez votre éditeur :

**VS Code** (avec l'extension `vox-vscode` ou une configuration manuelle) :
   ```json
   "vox.lsp.serverPath": "/path/to/target/release/vox-lsp"
   ```

Le serveur LSP intègre l'ensemble du pipeline du compilateur — lorsque vous enregistrez un fichier, il réexécute l'analyseur lexical, l'analyseur syntaxique et le vérificateur de types pour fournir des diagnostics en temps réel.

---

## Gestionnaire de paquets (`vox-package`)

Le gestionnaire de paquets Vox utilise un **stockage adressable par contenu (CAS)** adossé à libSQL/Turso.

### Fonctionnement

```text
store(data) → SHA3-256 hash
get(hash)   → data
```

Tous les artefacts sont stockés par leur hachage de contenu :
- **Déterministe** — le même contenu produit toujours le même hachage
- **Déduplication** — les artefacts identiques partagent une seule copie stockée
- **Intégrité** — le contenu peut être vérifié par rapport à son hachage à tout moment

### Backends de base de données

| Mode | Cas d'utilisation |
|------|----------|
| Distant (Turso) | Production — base de données hébergée dans le cloud |
| SQLite local | Développement — stockage de fichiers local |
| En mémoire | Tests — base de données éphémère |
| Réplica embarqué | Hybride — cache local avec synchronisation cloud |

### Recherche sémantique de code

Le gestionnaire de paquets inclut un normalisateur d'**indexation de de Bruijn** qui supprime les noms d'identifiants des nœuds AST et remplace les variables liées par des indices positionnels. Cela permet de détecter du code sémantiquement identique, quelles que soient les différences de nommage.

```text
bind_name(namespace, name, hash)    # Map a name to content
lookup_name(namespace, name) → hash # Resolve a name to content
search_code_snippets(query, limit)  # Vector-similarity search
```

### Mémoire de l'agent

Le magasin gère également la mémoire des agents pour les fonctionnalités basées sur l'IA :

```text
recall_async(agent, type, limit, min_importance)  # Query with relevance filtering
```

---

## Installation

Page canonique : [Installer Vox](../reference/installation.md).

### Depuis les sources (fonctionne aujourd'hui)

Prérequis : Rust **1.98.1** (`rust-toolchain.toml`), Node.js >= 18, compilateur C (gcc/clang/MSVC).

```bash
cargo install --locked --path crates/vox-cli
```

### Prévu : voxup

La commande en une ligne de style rustup n'est **pas publiée**. Ne redirigez pas `https://voxlang.org/voxup` vers un shell tant que [Installer Vox](../reference/installation.md) n'indique pas que ce canal fonctionne. Depuis une copie de travail, les scripts ne prennent **aucun argument** :

```bash
sh scripts/install.sh        # Linux / macOS
.\scripts\install.ps1        # Windows (PowerShell)
```

> **Remarque :** Node.js et npm sont requis au runtime pour `vox bundle` et `vox run` (génération de la structure frontend). Copiez `.env.example` vers `.env` pour configurer les clés API facultatives.

---

## Développement

### Compilation

```bash
cargo build --workspace
```

### Tests

```bash
cargo test --workspace
```

### Linting

```bash
cargo fmt --all -- --check    # Format check
cargo clippy --workspace      # Lint check
```

---

## Prochaines étapes

- [Guide du langage](../reference/ref-syntax.md) — Référence complète de la syntaxe et des fonctionnalités
- [Architecture du compilateur](../explanation/expl-architecture.md) — Fonctionnement interne du pipeline
- [Acteurs et flux de travail](../explanation/expl-actors-workflows.md) — Concurrence et exécution durable
- [Exemples](examples-corpus.md) — Programmes d'exemple annotés

