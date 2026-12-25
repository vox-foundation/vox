---
title: "Guide pratique : la couche de base de données"
description: "Comment effectuer des opérations CRUD, des requêtes à typage sûr et de l'indexation à l'aide de la couche de base de données intégrée de Vox."
category: "How-To Guides"
status: "current"
training_eligible: true

schema_type: "HowTo"
---

# Guide pratique : utiliser la couche de base de données

Vox utilise un paradigme de stockage unifié connu sous le nom de Codex, qui se compile en schémas de base de données SQLite et en structures Rust à typage sûr. Vous n'avez jamais besoin d'écrire de migrations brutes ; elles sont dérivées de manière déterministe à partir de vos structures de fichiers.

## Définir une table

Tout type struct déclaré avec le mot-clé `table` devient une entité de base de données persistante.

```vox
table Note {
    title: str
    content: str
}
```

### Indexation pour les performances

Pour accélérer les recherches sur de grands jeux de données, utilisez le mot-clé `index`. Vox détermine le moteur de stockage optimal (B-Tree ou Hash) et génère automatiquement le SQL.

```vox
table Team {
    name: str
}

table User {
    email: str
    team_id: Id[Team]
}

// Index: speeds up email lookups
index User.unique_email on (email)

// Composite index: speeds up filtered team lookups
index User.by_team on (team_id, email)
```

> [!TIP]
> Indexez toujours les clés étrangères (comme `Id[T]`) si vous prévoyez de les utiliser fréquemment pour filtrer ou faire des jointures.

## Accesseurs CRUD de base

Le module intégré `db` utilise la génération de code pour injecter des accesseurs typés statiquement pour tous vos types `table`.

- **Créer** :
  ```vox
  table Task {
      title: str
      done: bool
      priority: int
      owner: str
  }

  mutation create_task() to Result[int] {
      let new_id = db.Task.insert({
          title: "Clean desk",
          done: false,
          priority: 1,
          owner: "alice"
      })?
      return Ok(new_id)
  }
  ```
- **Lecture** :
  ```vox
  query read_task(task_id: int) to Result[str] {
      let found = db.Task.find(task_id)?
      return match found {
          Some(t) => Ok(t.title)
          None    => Ok("Not found")
      }
  }
  ```
- **Mise à jour** :
  ```vox
  mutation mark_task_done(task_id: int) to Result[Unit] {
      db.Task.update(task_id, {
          title: "Clean desk",
          done: true,
          priority: 1,
          owner: "alice"
      })?
      return Ok(Unit)
  }
  ```
- **Supprimer** :
  ```vox
  mutation remove_task(task_id: int) to Result[Unit] {
      db.Task.delete(task_id)?
      return Ok(Unit)
  }
  ```

## Filtrage avancé

Au lieu de l'interpolation brute de chaînes, utilisez le requêtage par littéraux exacts de Vox pour éviter les attaques par injection.

// Récupérer les paramètres simples de correspondance exacte
```vox
query tasks_for_alice() to Result[int] {
    let alice_tasks = db.Task.filter({ owner: "alice" })?
    return Ok(len(alice_tasks))
}
```

// Requêtes prédicat-objet avancées
```vox
query urgent_open_tasks() to Result[int] {
    let urgent_tasks = db.Task.where({ priority: 10, done: false })?
    return Ok(len(urgent_tasks))
}
```

### Chaînage de requêtes

Vous pouvez appliquer des limites et un tri multi-champs, et sélectionner des projections de champs spécifiques par chaînage.

```vox
query top_priority_feed() to Result[int] {
    let feed = db.Task.where({ done: false }).order_by("priority", "desc").limit(10)?
    return Ok(len(feed))
}
```

## Protéger les lectures/écritures avec `query` et `mutation`

Pour des raisons de sécurité, vous devriez rarement exposer les appels `db.*` directement aux îlots d'interface utilisateur ou aux agents. À la place, encapsulez vos interactions avec la base de données dans des fonctions `query` (lecture seule) et `mutation` (écriture activée).

Le compilateur vérifie qu'une fonction `query` ne contient pas d'opérations `.insert`, `.update` ou `.delete`.

### Intégrité transactionnelle avec `mutation`

Toute fonction déclarée avec `mutation` est automatiquement encapsulée dans une transaction de base de données. Si la fonction renvoie une `Error` ou déclenche une panique, la transaction est annulée.

```vox
table Account {
    balance: int
}

mutation transfer_funds(from_id: int, to_id: int, amount: int) to Result[Unit] {
    db.Account.update(from_id, { balance: 100 - amount })?
    db.Account.update(to_id, { balance: 100 + amount })?
    return Ok(Unit)
}
```

En interne, cela utilise `Codex::transaction` pour garantir la conformité ACID sur le maillage SQLite local ou Turso distribué.


## Compter et agréger des lignes

Au lieu de recourir à du SQL brut (que le validateur HIR rejette pour prévenir les injections et la dérive du schéma), utilisez des utilitaires de collection typés comme `.count()` ou `.all()` :

```vox
query total_task_count() to Result[int] {
    let total = db.Task.count()?
    return Ok(total)
}
```

## Note sur Codex

Lors de l'exécution de `vox-run`, la source de données sous-jacente est le Local Codex Store (un moteur SQLite embarqué sur disque). Pour l'orchestration d'entreprise et les maillages GPU Populi, la base de données est promue dynamiquement et de manière transparente vers des clusters de synchronisation cloud Turso, sans nécessiter de modification de vos définitions de schéma `.vox` !

---

**Sujets connexes** :
- [Référence : Surface de base de données](../reference/ref-db-surface.md)
- [Tutoriel : Votre première application](../tutorials/tut-first-app.md)
