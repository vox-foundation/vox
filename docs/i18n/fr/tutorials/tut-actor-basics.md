---
title: "Tutoriel : Acteurs persistants et état"
description: "Maîtrisez la concurrence avec état dans Vox. Apprenez à définir, instancier et persister l'état d'un acteur entre les redémarrages du système."
category: "Tutorials"
status: "current"
sort_order: 4
topic: "actor-runtime"
domain: "runtime"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
schema_type: "HowTo"
---

# Tutoriel : Acteurs persistants et état

<!-- kb:summary -->
Explique la concurrence avec état dans Vox à l'aide d'acteurs isolés adossés à des points de contrôle durables du runtime (`state_load` et `state_save`). Parcourt les gestionnaires de messages d'acteurs isolés, les modèles de messagerie asynchrone non bloquante, les attentes requête-réponse et la manière dont `vox build` abaisse les déclarations d'acteurs en tâches `tokio::spawn` et en structures Rust typées `<Actor>State` reposant sur `vox_actor_runtime`.
<!-- /kb:summary -->

Dans Vox, les **acteurs** sont l'unité principale de concurrence avec état. Contrairement aux fonctions standard, un acteur possède une **identité** et un **état privé**. Ce tutoriel vous guide dans la création d'un compteur persistant qui survit à un plantage système.

## 1. Définir l'acteur

Un acteur est défini avec le mot-clé `actor`. Son état interne est privé et n'est accessible que via des gestionnaires de messages.

```vox
fn Counter_increment(current: int) to int {
    let count = current + 1
    print("Count is " + count)
    return count
}
```

*Source : examples/golden/ref_actors.vox*

## 2. Création et identité

Pour utiliser un acteur, vous devez le **lancer**. Cela renvoie un `ActorRef`, qui agit comme une capacité permettant d'envoyer des messages.

```vox
fn GlobalCounter_Increment(cur: int, amount: int) to int {
    return cur + amount
}

fn GlobalCounter_Get(cur: int) to int {
    return cur
}

fn demo_actors() to int {
    // Increment the counter by 5
    let next = GlobalCounter_Increment(0, 5)

    // Retrieve the current value
    let val = GlobalCounter_Get(next)

    return val
}
```

## 3. Le cycle de vie : la persistance en action

Les acteurs Vox ne sont pas uniquement en mémoire. En utilisant `state_load` et `state_save`, vous liez la vie de l'acteur au **runtime durable**.

1. **Création** : l'acteur est créé dans le registre des boîtes aux lettres du runtime.
2. **Traitement** : Un message arrive, `state_load` récupère la dernière valeur depuis le stockage local SQLite/Codex.
3. **Sauvegarde** : `state_save` garantit que même si vous tuez le processus avec `kill -9`, la valeur est préservée.
4. **Redémarrage** : lorsque le processus reprend son exécution et que l'acteur est relancé ou adressé par son ID stable, il reprend exactement là où il s'était arrêté.

## 4. Modèles : communication entre acteurs

Les acteurs peuvent communiquer entre eux. Comme chaque acteur dispose de sa propre boîte aux lettres, ils traitent les messages **séquentiellement**, mais s'exécutent en **parallèle** avec d'autres acteurs.

```vox
fn LoggerActor_Log(msg: str) {
    print("[LOG]: " + msg)
}

fn WorkerActor_DoWork() {
    // Delegate logging to another actor
    LoggerActor_Log("Starting work...")
}
```

## 5. En coulisses : comment les acteurs sont compilés

Lorsque vous exécutez `vox build`, le compilateur abaisse les déclarations d'acteurs en code backend Rust structuré (`crates/vox-codegen/src/codegen_rust/emit/workflow.rs`). `emit_actor_state_structs` génère une structure d'état privée (`<Actor>State`), et `emit_fn_with_actor_handlers` émet des fonctions gestionnaires prenant `state: &mut <Actor>State`. La coordination du runtime passe par `vox_actor_runtime` :

| Construction Vox | Équivalent Rust compilé |
| :--- | :--- |
| `actor X` | `struct XState` + fonctions de gestion prenant `&mut XState` |
| `state count: int` | Champ de structure dans `XState` |
| `spawn X()` | `tokio::spawn` + enregistrement de la boîte aux lettres de la tâche |
| `ref.send msg()` | `mpsc::Sender::send` / `SubscriptionManager` |
| `await ref.get()` | Requête/réponse via un canal du runtime |
| `state_load(key)` | `Codex::get_actor_state(actor_id, key)` |
| `state_save(key, v)` | `Codex::put_actor_state(actor_id, key, v)` |

## 6. Liste de contrôle récapitulative

- [x] **Isolation** : L'état n'est jamais partagé ; seuls des messages circulent entre les acteurs.
- [x] **Persistance** : Utilisez `state_load`/`state_save` pour un état durable.
- [x] **Concurrence** : Utilisez `spawn` pour créer des unités de travail indépendantes.
- [x] **Non bloquant** : Utilisez `send` pour une notification asynchrone.
- [x] **Requête-réponse** : Utilisez `await ref.handler()` pour les appels synchrones.

---

**Prochaines étapes** :
- [Durabilité des flux de travail](tut-workflow-durability.md) — Orchestrez des processus complexes en plusieurs étapes et de longue durée.
- [Explication des acteurs et des flux de travail](../explanation/expl-actors-workflows.md) — Exploration approfondie de la théorie.
- [Recherche approfondie et publication Scientia](tut-deep-research-and-scientia.mdx) — Appliquez une orchestration durable d'acteurs et de flux de travail à une recherche multi-vagues vérifiable.
- [Gérer les bases de connaissances et OpenWiki auto-réparateur](tut-knowledgebase-and-openwiki.mdx) — Documentez automatiquement les pipelines acteur/flux de travail dans les hubs OpenWiki de la couche 5.
- [Référence CLI : vox run](../reference/cli.md#vox-run-file----args) — Exécutez vos applications basées sur des acteurs.


