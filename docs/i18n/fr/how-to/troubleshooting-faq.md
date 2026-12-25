---
title: "FAQ de dépannage"
description: "Dépannage opérationnel des problèmes liés à la CLI Vox, à MCP, à LSP, au tableau de bord et à l'environnement des contributeurs."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# FAQ de dépannage — Intégration Vox ↔ agents IA

Cette page est destinée aux correctifs opérationnels.

Si vous souhaitez des réponses sur le produit ou l'architecture, consultez la [FAQ Vox](../explanation/faq.md) principale.

## Problèmes courants et solutions

---

### Délai de connexion dépassé pour `vox-orchestrator-mcp`
**Cause** : Le binaire `vox-orchestrator-mcp` est manquant ou ne se trouve pas dans le chemin attendu. L'agent IA lit le chemin du binaire depuis `vox-agent.json`.

**Correction** :
```bash
# Build the binary
cargo build -p vox-mcp

# Check it exists
ls target/debug/vox-mcp*

# Re-run doctor
vox doctor
```

Si vous utilisez un build release, assurez-vous que `vox-agent.json` pointe vers `target/release/vox-mcp`.

---

### `vox-lsp` ne démarre pas ou le LSP plante
**Cause** : Le binaire LSP n'est pas compilé ou il panique au démarrage avec un projet invalide.

**Correction** :
```bash
# Build the LSP binary
cargo build -p vox-lsp

# Run it manually to see errors
target/debug/vox-lsp --stdio 2>&1 | head -20
```

Vérifiez `target/debug/vox-lsp.stderr.log` s'il existe.

---

### Conflit de port sur `vox gui`
**Cause** : Le port `8080` (par défaut) est déjà utilisé.

**Correction** :
```bash
# Check what's using the port
netstat -ano | findstr :8080

# Kill the process by PID (Windows)
taskkill /PID <PID> /F

# Or launch on a different port
VOX_GUI_PORT=8090 vox gui
```

---

### Les complétions du shell ne fonctionnent pas
**Correction** : Générez et sourcez les complétions pour votre shell :

```bash
# Bash
vox completions bash > ~/.local/share/bash-completion/completions/vox

# Zsh
vox completions zsh > ~/.zfunc/_vox

# PowerShell
vox completions powershell >> $PROFILE
```

---

### Échec de `vox_map_agent_session`
**Cause** : L'ID de session est déjà mappé, ou l'agent n'existe pas.

**Correction** : Vérifiez les mappages session-agent actuels dans le runtime de l'orchestrateur, ou redémarrez le serveur MCP : `vox mcp`.

---

### Erreurs de compilation de l'espace de travail après la mise à jour
**Cause** : Une structure AST ou HIR Vox s'est vu ajouter un nouveau champ requis (par ex. `filter_fields`).

**Correction** : Exécutez `cargo check --workspace` et lisez les erreurs spécifiques `E0063` de champ manquant. Il s'agit de modifications structurelles du système de types Vox qui nécessitent d'ajouter le nouveau champ au site de construction.

---

### Agent limité aux mauvais fichiers
**Cause** : La ligne `scope:` dans `.vox/agents/<agent>.md` ne correspond pas au chemin du fichier modifié.

**Correction** : Mettez à jour `.vox/agents/<agent>.md` pour mettre à jour le champ `scope:` de l'agent.

---

### L'interface graphique n'affiche aucun agent
**Cause** : L'orchestrateur n'a aucun agent actif. Les agents ne sont lancés que lorsque des tâches sont soumises.

**Correctif** : Soumettez une tâche via une session d'IA pour lancer un agent, puis rechargez l'interface graphique.
---

## Diagnostics du compilateur et codes d'erreur

Le compilateur Vox fournit des codes de diagnostic structurés pour vous aider (ainsi que les agents IA) à corriger rapidement le code.

### `E0001` : Incompatibilité du nombre d'arguments
**Message** : `Argument count mismatch: expected X arguments, found Y`
**Cause** : Vous avez appelé une fonction avec un nombre incorrect de paramètres.
**Correction** : Respectez la signature de la fonction. Si vous souhaitez des arguments optionnels, utilisez `Option[T]`.

### `E0002` : Incompatibilité de taille de tuple
**Message** : `Tuple size mismatch: expected X, found Y`
**Cause** : Tentative de déstructuration ou d'affectation d'un tuple de longueur différente.

### `E0003`: Incompatibilité d'arité de fonction
**Message** : `Function arity mismatch: expected X, found Y`
**Cause** : Se produit lors du passage de fonctions d'ordre supérieur lorsque la signature de la fonction de rappel ne correspond pas au nombre de paramètres attendu.

### `E0063` : Champs d'enregistrement manquants
**Message** : `Missing record fields: [field_name]`
**Cause** : Vous avez instancié une structure ou une table sans fournir tous les champs non-Option requis.
**Correction** : Fournissez les champs manquants ou mettez à jour la définition de type pour utiliser `Option[T]`.

### `E0101`: Affectation immuable
**Message** : `Cannot assign to immutable variable X`
**Cause** : Tentative de mutation d'une variable non déclarée avec `mut`.
**Correction** : Remplacez `let x = ...` par `let mut x = ...`.

### `E0404` : Échec de la recherche de module
**Message** : `Failed to resolve module X`
**Cause** : Le fichier importé ou la crate importée est introuvable dans le chemin de recherche.
**Correction** : Vérifiez vos chemins `import` et assurez-vous que la dépendance se trouve dans votre projet ou est répertoriée dans `vox.lock`.

---

## Opérations supplémentaires
- [FAQ Vox](../explanation/faq.md) — Questions et réponses architecturales et conceptuelles.
- [`vox doctor`](../reference/cli.md#vox-doctor) — Automatise la vérification de l'environnement.
- [Hub des contributeurs](../contributors/contributor-hub.md) — Si vous avez trouvé un bogue du compilateur.


