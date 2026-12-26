---
title: "Parcours : Construire des agents IA résilients"
description: "Comment utiliser l'intégration MCP native, la mémoire vectorielle et la sûreté de typage de Vox pour construire des agents IA fiables et avec état sans couches d'orchestration LLM ductiles."
category: "Getting Started"
sort_order: 1

schema_type: "HowTo"
keywords: ["build resilient AI agents", "durable agentic workflows", "LLM programming guide", "MCP agent tools"]
---

# Parcours : Construire des agents IA résilients

## La réalité défaillante de l'orchestration des LLM

Construire un agent IA intelligent consiste généralement à raccorder à la va-vite des modèles de langage à l'état de votre application. Cela nécessite d'écrire des scripts Python fragiles ou des orchestrateurs TypeScript complexes comme Langchain.

Dès que votre agent doit exécuter un outil de manière fiable, analyser les réponses JSON d'appel d'outil, réessayer en cas d'échec et maintenir une mémoire avec état de l'interaction, la complexité de l'infrastructure explose. Les LLM hallucinent des arguments, omettent des champs imbriqués et cassent votre logique applicative.

## Le paradigme Vox : orchestration intégrée et à typage sûr

Vox a été explicitement conçu comme un langage de programmation natif pour l'IA. Vous n'avez pas besoin d'une bibliothèque d'orchestration externe pour construire un agent, car Vox génère nativement des schémas d'outils Model Context Protocol (MCP) et coordonne nativement les requêtes LLM avec état.

Dans Vox, le chaos des modèles génératifs est encadré par les garanties zéro-null du compilateur (`Result` et `Option`). Vous définissez les limites strictes ; Vox s'occupe de la plomberie.

## Extrait essentiel : créer un outil d'agent

En déclarant un simple `tool`, Vox analyse la docstring, les types et la structure de retour, transformant votre fonction en un schéma prêt à l'exécution pour votre LLM.

```vox
type SearchResult =
    | Found(text: str, score: int)
    | NotFound(query: str)

tool "search_knowledge: Search the knowledge base for documents matching the query" search_knowledge(query: str, max_results: int) to SearchResult {
    if max_results <= 0 {
        return NotFound(query)
    }
    return Found("Document matching " + query, 95)
}

server get_answer(user_question: str) to Result[str] {
    let hit = search_knowledge(user_question, 5)
    return match hit {
        Found(text, _score) => Ok(text)
        NotFound(q) => Error("No documents found for: " + q)
    }
}
```

## Exécution du processus

1. Enregistrez l'extrait ci-dessus dans un point d'entrée comme `src/agent.vox`.
2. Compiler et exécuter :

   ```bash
   vox build src/agent.vox
   vox run src/agent.vox
   ```

3. Vox démarrera le serveur de développement. Les points de terminaison deviennent immédiatement interrogeables et, s'il s'exécute en mode MCP, vos outils d'agent sont automatiquement diffusés pour être découverts.

## Maturité et limites

- **Maturité :** `beta` pour les exemples de type `tool` — les chemins du compilateur et du registre MCP évoluent ; considérez les extraits comme des repères, et non comme une garantie que chaque champ correspond aux schémas livrés.
- **Identifiants de limitation :** [L-001](../../../contracts/journeys/limitations.v1.yaml) (la documentation peut survendre des surfaces MCP partielles), [L-023](../../../contracts/journeys/limitations.v1.yaml) (la parité du registre d'outils MCP relève d'une maintenance continue).

## Approfondissements

Pour véritablement mettre ce modèle à l'échelle, découvrez comment Vox implémente l'orchestration IA sous le capot :

- **[Guide pratique : Créer des agents IA et des outils MCP](../how-to/how-to-ai-agents.md)** : Explorez des boucles d'intégration plus complexes.
- **[Exposition MCP depuis le langage Vox](../archive/research-2026-q1/mcp-vox-language-exposure.md)** : SSOT expliquant comment les décorateurs se traduisent vers la spécification JSON-Schema MCP.
- **[Protocole anti-hallucination Socrates](../adr/005-socrates-anti-hallucination-ssot.md)** : Comment Vox évalue et rejette les sorties d'agent mal formées avant qu'elles n'atteignent votre boucle d'exécution.
