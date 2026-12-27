---
title: "Tutoriel : Durabilité des flux de travail"
description: "Apprenez à créer des processus résilients de longue durée à l'aide des flux de travail et des activités Vox adossés au journal durable VoxDb."
category: "Tutorials"
status: "current"
sort_order: 6
topic: "durable-workflows"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---
# Tutoriel : Durabilité des flux de travail

<!-- kb:summary -->
Explique comment créer des processus en arrière-plan résistants aux plantages et rejouables dans Vox à l'aide des déclarations `activity` et `workflow` adossées à `VoxDbTracker`. Couvre les ordinaux d'étape durables, la conception d'activités idempotentes, les options de nouvelle tentative dans les blocs `with { ... }`, le rejeu déterministe après redémarrage et la propagation explicite des erreurs `Result[T]` avec `match`.
<!-- /kb:summary -->

> [!NOTE]
> **Ce qui est vrai à la Phase 6.** Les corps d'activité s'exécutent et journalisent de réels
> résultats. `workflow_wait` se met en veille avec une heure de réveil persistée ;
> `workflow_wait_signal` reste en attente jusqu'à l'arrivée du signal. `with { }` et
> `workflow.version` fonctionne. Les wrappers générés par `vox build` utilisent le même
> moteur `VoxDbTracker` comme `vox mens workflow run`. Interp est Stable pour
> le sous-ensemble body-first. Les flux de travail imbriqués et le maillage / `PopuliActivity` sont
> non pris en charge (erreur explicite). Voir
> [Véritable durabilité des flux de travail](../architecture/true-workflow-durability-design-2026.md).

Apprenez à créer des processus résilients et de longue durée à l'aide des flux de travail Vox. Ce tutoriel explique le modèle de durabilité pris en charge aujourd'hui par Vox : rejeu de flux de travail interprétés, identifiants d'activité stables et activités idempotentes.

> [!NOTE]
> `vox mens workflow ...` et les wrappers Rust générés partagent un même moteur.
> Les appels de flux de travail imbriqués et le mesh / `PopuliActivity` restent hors du sous-ensemble.

## 1. Le défi des tâches de longue durée

Les fonctions asynchrones traditionnelles perdent leur état si le serveur redémarre ou si une erreur réseau se produit. Les flux de travail Vox résolvent ce problème en persistant l'ordinal et la sortie de chaque activité terminée dans `VoxDbTracker`.

## 2. Définir un flux de travail

Utilisez les mots-clés simples `activity` et `workflow` pour décrire une orchestration de longue durée avec une récupération explicite via `Result[T]` :

```vox
{{#include ../../../examples/golden/getting_started.vox:logic}}
```

Ou combinez la validation au niveau du domaine dans un pipeline de vérification rejouable :

```vox
activity verify_citation_hash(slug: str, hash_hex: str) to Result[str] {
    if len(hash_hex) < 8 {
        return Error("Digest too short for immutable journal")
    }
    return Ok("verified:" + slug + "@" + hash_hex)
}

workflow curate_research_entry(slug: str, hash_hex: str) to str {
    let outcome = verify_citation_hash(slug, hash_hex)
    match outcome {
        Ok(receipt) => "Persisted: " + receipt
        Error(reason) => "Quarantined: " + reason
    }
}
```

Le bloc `with` fournit des options d'exécution pour l'activité :
- `retries` : nombre de tentatives avant de faire échouer l'étape du flux de travail
- `timeout`: Durée maximale autorisée pour une seule exécution
- `initial_backoff` : Délai avant la première nouvelle tentative

## 3. Comment ça fonctionne

1. **Suivi des étapes** : Le runtime interprété enregistre la progression de l'activité dans les tables de suivi des flux de travail Codex.
2. **Récupération** : Si le flux de travail est redémarré avec la même identité d'exécution, le runtime ignore les étapes qui se sont terminées avec succès en lisant leur résultat dans le journal.
3. **Idempotence** : Les activités doivent toujours pouvoir être relancées sans risque en cas d'expiration du délai ou d'échec. Le rejeu durable d'étapes n'équivaut pas à une garantie universelle d'exécution exactement une fois.

## 4. Flux de travail vs. tâches

| Fonctionnalité | Tâche classique | Flux de travail Vox |
|---------|--------------|--------------|
| Survie | Meurt au redémarrage | Le runtime de flux de travail interprété reprend les étapes |
| Nouvelle tentative | `try/catch` manuel| Prise en charge de `with { retries }` |
| État | En mémoire | Suivi durable des étapes |

## 5. Bonnes pratiques

- **Idempotence** : les activités devraient être idempotentes, car elles pourraient être réexécutées après un échec.
- **Déterministe** : La logique du flux de travail doit être déterministe. Évitez d'utiliser `rand()` directement dans le corps du flux de travail ; utilisez plutôt une activité.
- **Identifiants d'étape stables** : Utilisez des valeurs `activity_id` explicites pour les étapes que vous prévoyez de reprendre en toute sécurité après des redémarrages. `with { id: "..." }` définit cette valeur.

---

**Étapes suivantes** :
- [Recherche approfondie et publication Scientia](tut-deep-research-and-scientia.mdx) — Orchestrez des pipelines de recherche multi-vagues et de préproduction `arXiv.org`.
- [Bases de connaissances, OpenWiki auto-réparateur et Doc Studio](tut-knowledgebase-and-openwiki.mdx) — Automatisez la synchronisation et la réparation de la documentation en 5 couches dans l'ensemble de votre dépôt.
- [Syntaxe du langage](../reference/ref-syntax.md) — Explorez les expressions avancées de flux de travail.
- [Première application](tut-first-app.md) — Intégrez un flux de travail à votre liste de tâches.
