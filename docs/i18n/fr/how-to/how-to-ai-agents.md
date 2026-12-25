---
title: "Guide pratique : créer des agents IA et des outils MCP"
description: "Étendez votre logique Vox en outils réutilisables pour les assistants IA, connectez des agents à la base de connaissances fédérée de Vox et définissez des capacités MCP."
category: "How-To Guides"
status: "current"
topic: "mcp-tools"
domain: "orchestration"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
keywords: ["MCP tools Vox", "AI agents tutorial", "Model Context Protocol programming", "build AI agents Rust"]
---

# Guide pratique : créer des agents IA et des outils MCP

<!-- kb:summary -->
Guide les développeurs pour exposer des fonctions Vox typées en tant qu'outils Model Context Protocol (MCP) à l'aide du mot-clé `tool`, composer l'orchestration d'agents avec des garde-fous `@require`, vérifier les points de terminaison via HTTP/MCP et connecter les agents à la base de connaissances fédérée à 3 couches de Vox (`vox_kb_search`, `vox_kb_cite`, `vox_repo_query_text`) ainsi qu'aux pipelines OpenWiki auto-réparateurs.
<!-- /kb:summary -->

Vox est un langage natif pour l'IA, ce qui signifie qu'il comble le fossé entre la logique métier de haut niveau et le Model Context Protocol (MCP) sans code de liaison. Toute fonction Vox peut devenir un outil MCP avec un seul mot-clé.

## 1. Créer des outils MCP

Toute fonction Vox peut être exportée en tant qu'outil MCP à l'aide du mot-clé `tool`.

```vox
tool "Calculate the sum of two integers" sum(a: int, b: int) to int {
    return a + b
}
```

### Comparaison avec d'autres approches :
- **Sécurité des types** : Si votre fonction renvoie un `Result[T, E]`, Vox gère pour vous le mappage des réponses d'erreur MCP.
- **Zéro configuration** : Aucun manifeste à maintenir. La déclaration `tool` est le manifeste.
- **Découverte automatique** : Les outils sont automatiquement découverts par `vox-orchestrator` pendant le développement.

---

## 2. Définition des rôles des agents

> [!NOTE]
> La déclaration `agent` est retirée (tombstoned) — elle ne fait pas partie de la grammaire active. Définissez plutôt le comportement de l'agent comme une simple fonction et exposez ses capacités via des déclarations `tool`/`resource` pour la découverte MCP.

```vox
fn assistant_greet(name: str) to str {
    return "Hello " + name + ", how can I assist you today?"
}
```

### Composer le comportement d'un agent
Puisqu'il n'existe pas de construction d'agent dédiée, les « transferts » entre fonctions de type agent sont simplement des appels de fonction ordinaires ou des invocations d'outils MCP orchestrés par `vox-orchestrator`.

---

## 3. Découverte et exécution des outils

Pour exposer vos outils à un assistant IA local (comme Claude Desktop ou Cursor) :

1. **Exécuter le serveur MCP** :
   ```bash
   vox run src/main.vox
   ```
2. **Observer les journaux** : L'orchestrateur listera tous les outils et ressources enregistrés.
3. **Connexion** : Ajoutez le point de terminaison généré à votre `claude_desktop_config.json`.

---

## 4. Tester vos outils

Ne devinez jamais si un outil fonctionne. Vérifiez l'enregistrement des outils et la parité de surface par rapport au serveur généré à l'aide de `vox ci mcp-vox-surface-parity`.

```bash
# Test the 'search_docs' endpoint manually using standard tools
curl -X POST http://localhost:8080/api/tools/search_docs -d '{"query": "actors"}'
```

---

## 5. Sécurité et limites

Par défaut, un `tool` a les mêmes permissions que votre binaire Vox compilé. Utilisez le décorateur `@require` pour ajouter des garde-fous au runtime :

```vox
table User {
    name: str
}

tool "Delete user data"
@require(auth.is_admin(caller))
delete_data(id: Id[User]) to Result[str] {
    db.User.delete(id)
    return Ok("deleted")
}
```

Si la précondition échoue, l'outil MCP renvoie une erreur « Tool execution failed » au modèle avec la raison précise de la violation, empêchant le LLM de tenter des actions non autorisées.

---

## 6. Ancrage des agents dans la base de connaissances fédérée de Vox et OpenWiki

Les clients MCP connectés accèdent automatiquement aux outils intégrés de récupération et d'intelligence de dépôt de Vox (`vox_kb_search`, `vox_kb_cite`, `vox_kb_get`, `vox_repo_query_text` et `vox_repo_status`), ce qui permet aux agents d'extraire des citations `#Lstart-Lend` ancrées aux lignes dans la racine de documentation du dépôt (`docs/src/` sur Vox) et dans `~/.vox/library/` avant d'écrire du code.

Consultez les guides pratiques :
- [Tutoriel : Gérer les bases de connaissances, OpenWiki autoréparateur et le Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)
- [Tutoriel : Recherche approfondie, vérification préalable des connaissances et publication Scientia](../tutorials/tut-deep-research-and-scientia.mdx)

---

**Référence connexe** :
- [SSOT du protocole MCP](../reference/secrets-ssot.md)
- [Plan directeur de la boucle agentique](../explanation/why-vox-for-ai.md)
- [Référence CLI : vox mcp](../reference/cli.md)


