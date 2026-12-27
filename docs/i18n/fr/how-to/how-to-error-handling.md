---
title: "Guide pratique : gérer les erreurs proprement"
description: "Apprenez les bonnes pratiques de gestion des erreurs dans Vox pour créer des applications robustes."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---
# Guide pratique : gérer les erreurs proprement

Apprenez les bonnes pratiques de gestion des erreurs dans Vox pour concevoir des applications robustes et tolérantes aux pannes.

## 1. Le type `Result`

Vox utilise le type fonctionnel `Result[T, E]` pour les opérations qui peuvent échouer, plutôt que des exceptions standard.

```vox
fn find_user(id: str) to Result[str] {
    if id is "" {
        return Error("Invalid ID")
    }
    return Ok(id)
}
```

## 2. Utilisation de l'opérateur `?`

L'opérateur `?` offre une propagation ergonomique des erreurs. Si une expression est évaluée à `Error`, la fonction englobante renvoie immédiatement cette erreur.

```vox
fn process_order(id: str) to Result[bool] {
    let user = find_user(id)?
    // `check_balance` might also return a Result
    // let balance = check_balance(user)?
    return Ok(true)
}
```

## 3. Gestion des erreurs

Vox vous permet de gérer directement les types `Result` à l'aide du filtrage par motif exhaustif. (L'affichage des erreurs dans l'interface utilisateur est abordé dans le tutoriel sur les îlots).

```vox
fn describe_user(id: str) to str {
    let result = find_user(id)

    return match result {
        Ok(user)   => "Found: " + user
        Error(msg) => "Failed: " + msg
    }
}
```

## 4. Conversion des erreurs avec `Result[T, E]`

Vous pouvez transformer les résultats en utilisant un filtrage par motif explicite ou des wrappers utilitaires.

```vox
fn get_user_name(id: str) to Result[str] {
    return match find_user(id) {
        Ok(user) => Ok(user)
        Error(e) => Error("User fetch failed: " + e)
    }
}
```

## 5. Préconditions avec `@require`

Pour assurer la sûreté des invariants (assertions qui doivent être vérifiées avant de construire une valeur), utilisez le décorateur `@require` sur la fonction constructeur.

```vox
type Adult {
    name: str
    age: int
}

@require(age >= 18)
fn create_adult(name: str, age: int) to Adult {
    return { name: name, age: age }
}
```

Si la condition échoue lors de l'instanciation, une panique est déclenchée (ou une erreur est renvoyée en cas d'utilisation dans un contexte de constructeur faillible).

---

## Bonnes pratiques

1. **Faites remonter les résultats tôt** : faites toujours remonter le type `Result` plutôt que de tenter d'appeler `unwrap()` ou de provoquer un panic dans les routes web en production.
2. **Contextualiser les erreurs** : Utilisez `.map_err()` pour ajouter du contexte aux erreurs de bas niveau (par ex. "Erreur de base de données" -> "Échec de l'enregistrement de l'utilisateur").
3. **Utilisez `?` pour le flux** : L'opérateur `?` est la façon privilégiée de conserver un « happy path » tout en gérant la faillibilité.

---

## Résumé
- Utilisez `Result` pour les opérations qui peuvent échouer de manière contrôlée.
- Utilisez `?` pour propager facilement `Error` dans la pile d'appels.
- Utilisez le filtrage par motif avec des blocs `match` pour déballer et inspecter les branches en toute sécurité.

## Voir aussi
- [Syntaxe du langage](../reference/ref-syntax.md) — Syntaxe de `match` et `?`.
- [Flux de travail durables](../tutorials/tut-workflow-durability.md) — Récupération automatique des erreurs dans les tâches de longue durée.
