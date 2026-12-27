---
title: "Parcours : flux de travail en arrière-plan fiables"
description: "Comment s'affranchir des files d'attente de tâches externes fragiles grâce à l'exécution durable native de Vox pour la fiabilité des microservices."
category: "Getting Started"
sort_order: 2

schema_type: "HowTo"
---

# Parcours : Flux de travail fiables en arrière-plan

## La réalité fragile des files de tâches

Lorsqu'un utilisateur soumet une commande, votre système peut devoir débiter une carte de crédit, réserver du stock et envoyer un e-mail. Que se passe-t-il lorsque le serveur plante à mi-chemin entre la réservation du stock et l'envoi de l'e-mail ?

Les développeurs de microservices se tournent généralement vers des infrastructures complexes comme Celery, Sidekiq, Temporal, AWS Step Functions ou Kafka. Vous écrivez une logique de compensation alambiquée, des boucles de réessai manuelles et vous séparez de petits blocs de code dans différents services uniquement pour garantir la fiabilité des tâches. Cela fragmente votre logique métier.

## Le paradigme Vox : exécution durable native

Vox vous offre l'**exécution durable** prête à l'emploi grâce à de simples déclarations `fn` — le runtime interprété gère automatiquement la journalisation.

Vous écrivez une seule fonction qui ressemble à du code linéaire et synchrone. En coulisses, Vox enregistre le résultat de chaque `activity` dans un journal persistant ou dans VoxDB. Si votre serveur est arrêté brutalement en plein milieu d'un flux de travail, au redémarrage, Vox rejoue rapidement l'état du flux de travail, ignore nativement les étapes déjà terminées (sans les réexécuter) et reprend l'exécution à la ligne de code exacte où elle s'était arrêtée.

## Extrait essentiel : survivre à un plantage de serveur

```vox
activity charge_payment(amount: int, token: str) to Result[str] {
    if amount <= 0 {
        return Error("Invalid payment amount")
    }
    return Ok("tx_" + token)
}

activity send_email(user: str, message: str) to Result[str] {
    return Ok("sent to " + user + ": " + message)
}

workflow process_order(customer: str, amount: int, card_tok: str) to Result[str] {
    // 1. Charge via retryable activity.
    let payment = charge_payment(amount, card_tok) with { retries: 3, timeout: "30s", initial_backoff: "500ms" }

    // 2. Send email once payment succeeds.
    return match payment {
        Ok(payment_id) => send_email(customer, "Receipt for " + payment_id)
        Error(err) => Error(err)
    }
}
```

## Exécution du processus

1. Enregistrez l'extrait dans votre projet.
2. Le runtime de l'orchestrateur nécessite un magasin d'état local pour persister les états des flux de travail. Exécution :

   ```bash
   vox run server.vox
   ```

Démarrera automatiquement la couche de journalisation mappée sur votre stockage local.

## Maturité et limites

- **Maturité :** `spec_plus_runtime` — le journal durable v1 est orienté contrat ; l'UX opérateur et chaque chemin de mot-clé du langage devraient être vérifiés par rapport au dernier ADR et aux dernières notes de version du compilateur.
- **Identifiants de limitation :** [L-028](../../../contracts/journeys/limitations.v1.yaml) (la politique de complétion et de squelette s'étend sur plusieurs commandes CI, et non sur un seul commutateur).

## Approfondissements

Pour en savoir plus sur les contraintes théoriques et l'organisation architecturale des flux de travail durables de Vox :

- **[Tutoriel : Durabilité des flux de travail](../tutorials/tut-workflow-durability.md)** : Un guide étape par étape du mécanisme de récupération.
- **[Explication : Exécution durable](../explanation/expl-durable-execution.md)** : Exploration approfondie de la manière dont Vox suit la sûreté de rejeu et garantit l'idempotence des effets de bord.
- **[Contrat de journal de flux de travail durable v1](../adr/019-durable-workflow-journal-contract-v1.md)** : l'ADR dictant le format de stockage et les contraintes imposées aux machines à états compilées.
