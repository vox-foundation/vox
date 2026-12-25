---
title: "Routage de modèles et cascade de fournisseurs"
description: "Configurer le catalogue OpenRouter dynamique de Vox, les quotas BYOK et la cascade de fournisseurs indépendante du modèle dans la CLI, MCP et vox-orchestrator-d."
category: "How-To Guides"
training_eligible: true

schema_type: "HowTo"
---

<!-- markdownlint-disable MD025 -->

# Routage de modèles et cascade de fournisseurs

Vox utilise un **catalogue OpenRouter dynamique** comme source principale de modèles cloud, avec une **politique de fournisseur** appliquée dans les surfaces livrées via des utilitaires intégrés au dépôt (par exemple `vox doctor` sous `--features codex`) et **MCP / `vox-orchestrator-d`** pour un routage multi-agents complet. La crate **`vox-orchestrator`** est la source unique de vérité (SSOT) pour le routage et fournit à la fois la bibliothèque utilisée par MCP et le binaire démon **`vox-orchestrator-d`** (voir [`crates/vox-orchestrator/Cargo.toml`](../../../crates/vox-orchestrator/Cargo.toml)).

Les statistiques d'utilisation et les limites de type BYOK sont persistées dans **Codex** (Turso via `vox-package` / `vox-db`) là où c'est câblé ; l'ancienne documentation peut mentionner `vox-arca` pour le même plan de stockage.

Pour tous les détails sur l'architecture du runtime et le déploiement opérationnel, lisez également :

- `crates/vox-cli/src/dei_daemon.rs` — SSOT stable pour l'**identifiant de méthode** RPC utilisée par le démon orchestrateur (le nom de fichier conserve le préfixe historique `dei_` ; le binaire du démon est `vox-orchestrator-d`)
- `crates/vox-actor-runtime/src/model_resolution.rs` — résolution de route de chat compatible OpenAI dans le runtime livré
- `crates/vox-orchestrator/src/runtime.rs` — flotte d'agents, répartition et métadonnées de routage dans la bibliothèque en direct

## Catalogue dynamique

L'actualisation et la normalisation du catalogue pour les chemins CLI / MCP sont prises en charge par le **démon `vox-orchestrator-d` + pile MCP**, conjointement avec les utilitaires d'inférence `vox-actor-runtime` / `vox_config`. Conceptuellement, le pipeline est le suivant :

1. **Récupère** les modèles depuis `https://openrouter.ai/api/v1/models` (récupération publique ; clé API facultative mais recommandée pour un comportement cohérent de la politique du fournisseur)
2. **Normalise** chaque entrée en métadonnées de capacité (vision, coût, points forts) dans le consommateur
3. **Caches** sous `~/.vox/cache/` le cas échéant
4. **Se rabat** sur le cache, puis sur les listes d'autorisation statiques lorsqu'elles sont implémentées

```text
API (if key) → Cache (if fresh) → Static fallback
```

## Cascade de fournisseurs

```text
┌─────────────────────────────────────────────────┐
│              Model Selection (catalog-driven)     │
├─────────────────────────────────────────────────┤
│  Layer 1: Google AI Studio (direct)             │
│  └── google/gemini-* from catalog (auto-selected)│
│                                                  │
│  Layer 2: OpenRouter (requires free API key)     │
│  └── :free models from catalog (Devstral, Qwen…)  │
│                                                  │
│  Layer 3: OpenRouter Paid (premium)              │
│  └── SOTA models from catalog                   │
│                                                  │
│  Layer 0: Ollama (always available, zero-auth)   │
│  └── any locally pulled model                   │
└─────────────────────────────────────────────────┘
```

## Comment fonctionne la sélection de modèle

### `vox chat` (CLI)

Le binaire minimal **`vox`** n'embarque pas le sous-arbre interactif historique `vox chat`. Utilisez **Mens / MCP / `vox-orchestrator-d`** pour les flux de type chat, ou branchez délibérément un nouveau module de chat derrière une fonctionnalité explicite. Lorsqu'une pile de chat est activée, la cascade reste conceptuellement :

1. Actualiser ou charger le catalogue / la liste des modèles (démon ou runtime)
2. Vérifier la présence d'une clé Google AI Studio → privilégier les routes de la famille Gemini lorsqu'elles sont configurées
3. Vérifier la présence d'une clé OpenRouter → respecter le routage **`--free` / efficient** vs payant dans l'implémentation active
4. Vérifier la présence d'Ollama → se rabattre sur l'inférence locale (`vox_config::inference::local_ollama_populi_base_url`)
5. Aucune clé → guider l'utilisateur vers la configuration de l'offre gratuite

### URL de base Mens / Ollama

L'inférence locale utilise un ordre de résolution unique : **`VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` →** valeur par défaut `http://localhost:11434`, exposé via **`vox_config::inference::local_ollama_populi_base_url()`** (SSOT dans `crates/vox-config/src/inference.rs`). Le client Mens (`vox_actor_runtime::mens::MensConfig::from_env`) utilise la même priorité.

### Fournisseurs d'inférence Hugging Face (routeur)

Pour un chat compatible OpenAI avec le routeur HF **Inference Providers**, utilisez :

- **URL :** `https://router.huggingface.co/v1/chat/completions` (constante `vox_actor_runtime::inference_env::HF_ROUTER_CHAT_COMPLETIONS_URL`)
- **Jeton :** `HF_TOKEN` ou `HUGGING_FACE_HUB_TOKEN` via **`vox_config::inference::huggingface_hub_token()`**
- **Descripteur :** `vox_actor_runtime::inference_env::resolve_huggingface_router("org/model")` renvoie l'identifiant du modèle, l'URL et un jeton Bearer facultatif.
- **Point de terminaison dédié :** `vox_actor_runtime::inference_env::resolve_huggingface_dedicated("https://….hf.space/v1/chat/completions", "model-id")` pour les Inference Endpoints épinglés (mêmes variables d'environnement de jeton).
- **Raccourci d'environnement (résolveur de politique) :** `HF_DEDICATED_CHAT_URL` + `HF_DEDICATED_CHAT_MODEL` (voir `vox_config::inference::hf_dedicated_chat_completions_url` / `hf_dedicated_chat_model`) sont lus par [`vox_actor_runtime::model_resolution::RouteResolutionInput::default`] et ont la priorité sur le routeur partagé lorsqu'un jeton HF est présent.

Les épinglages manuels de modèle et les surcharges de tâche l'emportent toujours sur le routage automatique (voir l'ordre de priorité ci-dessous).

### Catalogue Hugging Face Hub (text-generation)

`vox_actor_runtime::inference_env::fetch_hf_hub_text_generation_models(limit)` appelle la liste **`/api/models`** du Hub (`pipeline_tag=text-generation`, triée par nombre de téléchargements) et normalise les lignes avec `parse_hf_hub_models_array`. Utilisez cette fonction pour les adaptateurs et les outils qui ont besoin d'une liste d'autorisation à jour sans coder en dur les identifiants de modèle dans la logique métier.

### Résolveur SSOT du runtime (chat compatible OpenAI)

`vox_actor_runtime::model_resolution::resolve_chat_provider_route` applique un ordre de priorité fixe : **manuel** → **Mens (priorité GPU)** → **HF dédié** (jeton + environnement dédié) → **routeur HF** (jeton + `HF_CHAT_MODEL`) → **OpenRouter** (clé) → **n'importe quel Mens** → **amorçage OpenRouter** (`OPENROUTER_AUTO`). Mappez le résultat avec `chat_route_to_llm_config` avant `vox_actor_runtime::llm::llm_chat`.

### Sémantique backend unifiée à quatre voies (orchestrateur / MCP / chat runtime)

Le travail adossé au registre (`vox-orchestrator` `ModelSpec` + `route_backend_for_model`) et le routage du chat HTTP partagent **quatre** voies backend normalisées pour la télémétrie et les tableaux de bord :

| Voie | Orchestrateur (`ModelRouteBackend`) | Chat runtime (`ChatRouteBackend`) | Télémétrie `(family, choice)` |
| --- | --- | --- | --- |
| Google direct | `GeminiDirect` | `GeminiDirect` lorsque la `base_url` manuelle contient `generativelanguage.googleapis.com` ; `ProviderType::GoogleDirect` du registre est mappé ici dans MCP | `("google", "direct")` |
| OpenRouter | `OpenRouter` | `OpenRouter` pour `ChatProviderRouteKind::OpenRouter` et identifiant de modèle manuel sans base (identifiant OpenRouter) | `("openrouter", "openrouter")` |
| Ollama local / Mens | `Ollama` | `Ollama` pour `PopuliLocal` | `("mens", "populi_local")` |
| Cascade / autre | `CascadeFallback` (et Groq/Mistral/… selon les règles de `route_backend_for_model`) | `CascadeFallback` pour le routeur HF / dédié, les URL manuelles BYOK compatibles OpenAI (non-Google) et d'autres voies HTTP non natives | `("custom", "cascade")` |

**SSOT pour les chaînes de télémétrie :** `vox_actor_runtime::model_resolution::backend_telemetry_labels`. MCP `mcp_provider_telemetry_labels` y délègue afin que les libellés ne puissent pas dériver.

**Divergence résiduelle (par conception) :**

- **Priorité vs voie :** La résolution de chat du runtime préfère toujours HF dédié/routeur lorsqu'un jeton HF est présent (voir la priorité ci-dessus) ; ces routes sont étiquetées **cascade** pour la famille de backends, et non comme des variantes d'énumération HF distinctes.
- **Gemini sans URL Generative Language :** Un modèle Gemini épinglé fourni uniquement via OpenRouter (URL/identifiant de modèle au format OpenRouter) est étiqueté **openrouter**, et non **google/direct**, jusqu'à ce que la pile de chat utilise une URL de point de terminaison direct Google.
- **Nuance de `route_backend_for_model` dans l'orchestrateur :** Les `ProviderType` tiers hors OpenRouter sont mappés vers `OpenRouter` ou `CascadeFallback` selon des heuristiques sur l'identifiant du modèle (p. ex. `org/model` → voie OpenRouter) ; le chat du runtime n'a pas d'équivalent tant qu'un `ChatProviderRouteKind` concret n'est pas construit pour cet appel.

Utilitaires : `route_backend_for_chat_route`, `route_telemetry_labels` (dérivés du backend). Les journaux structurés provenant des routeurs peuvent encore utiliser différentes cibles `tracing` ; filtrez `RUST_LOG` selon le binaire que vous exécutez.

### Sonde de capacités Mens (GPU / santé)

`vox_actor_runtime::inference_env::probe_populi_capabilities(base_url)` (et `PopuliClient::probe_capabilities`) appellent **`/api/tags`** et **`/api/version`** compatibles avec Ollama. `gpu_capable` vaut `Some(true)` uniquement lorsque le JSON de version (correspondance de chaîne) suggère CUDA, ROCm ou Metal ; sinon `None` si inconnu.

### Registre multi-agents (démon orchestrateur)

Le comportement complet du **registre de modèles multi-agents** (catégories de tâches, paliers de complexité, économie vs performance, choix d'étape de recherche) réside dans le plan **`vox-orchestrator-d`** / MCP. La crate **`vox-orchestrator`** intégrée à l'arborescence gère l'affinité, les métadonnées de routage, la consultation du registre et l'agencement des sessions pour MCP et le bus de démonstration `vox live`.

### Inférence de tâche (priorité)

Pour les tâches rattachées à l'orchestrateur, considérez que l'ordre de priorité est **surcharge de tâche → configuration par agent → profil de mode / env / `Vox.toml` → surcharge de modèle MCP**, conformément à la sémantique documentée pour MCP `vox_submit_task` / `vox_set_model_override`.

### Surcharge MCP chat / inline / ghost

Les outils `vox_set_active_model` et `vox_get_active_model` épinglent le modèle utilisé par `vox_chat_message`, `vox_inline_edit` et `vox_ghost_text` à un identifiant du **registre** (doit exister dans `vox_list_models`). Passez un `model_id` **vide** à `vox_set_active_model` pour effacer la surcharge et restaurer la résolution automatique `best_for_config` (même chemin que le chat lorsqu'aucune surcharge n'est définie).

### Télémétrie des routes

Les journaux structurés pour la télémétrie des routes sont émis par l'implémentation **démon / MCP** ; utilisez les filtres `RUST_LOG` documentés pour le binaire que vous exécutez (`vox-orchestrator-mcp`, `vox-orchestrator-d`, etc.).

```text
# Pseudocode shape (concrete types live in the orchestrator daemon and MCP)
registry.resolve_for_task(task_category, complexity, cost_preference, inference_config)
```

## Chaîne d'escalade

Si un modèle échoue (limite de débit, erreur), les surfaces de type chat **escaladent** à l'aide de listes de repli pilotées par catalogue dans la couche de routage de l'orchestrateur. La chaîne est **pilotée par catalogue**, et non une courte liste codée en dur dans `vox-cli` :

| Fournisseur | Source |
| --- | --- |
| Google | modèles `google/gemini-*` du catalogue, classés par capacité |
| OpenRouter | Modèles de génération de code gratuits issus du catalogue |
| Ollama | Modèle local (par ex. llama3.2) |

## Actualisation du catalogue

Forcer l'actualisation du catalogue OpenRouter (par ex. après l'ajout de nouveaux modèles) :

```bash
vox status --refresh-catalog   # Refresh before showing provider status
```

Le registre côté orchestrateur effectue également des fusions de rafraîchissement périodiques en utilisant :

- `VOX_OPENROUTER_CATALOG_MIN_REFRESH_INTERVAL_SECS`
- `VOX_OPENROUTER_CATALOG_REFRESH_JITTER_MS`

avec un marqueur de rafraîchissement dans le répertoire de configuration de Vox pour éviter des récupérations excessivement fréquentes.

## Gestion des clés

Les clés sont gérées via le système unifié `vox auth` :

```bash
vox auth login --registry google YOUR_KEY      # Google AI Studio
vox auth login --registry openrouter YOUR_KEY  # OpenRouter

# Keys stored in ~/.vox/auth.json
# Also reads from env vars: GEMINI_API_KEY, OPENROUTER_API_KEY
```

## Suivi des coûts

Lorsque vous utilisez des modèles payants, Vox suit les coûts dans **Codex**. Vous pouvez vérifier votre utilisation actuelle et vos coûts estimés pour la journée :

Les agrégats de quotas qui dépendaient de la crate DeI présente dans l'arborescence mais exclue ne sont **pas** livrés dans le binaire `vox` par défaut ; consultez directement les tableaux de bord des fournisseurs ou les tables Codex jusqu'à ce qu'une API de quotas adossée à un démon soit connectée.

Les données de coût peuvent encore être persistées sous forme de lignes d'utilisation spécifiques au fournisseur dans Codex (schéma Arca sur Turso) là où des intégrations existent.

## Contrôles de contexte du dépôt (déploiement)

Ajoutez ces clés sous `[dei]` dans `Vox.toml` pour un comportement chat/index/A2A tenant compte du dépôt.
(Hérité : `[orchestrator]` est également pris en charge pour la rétrocompatibilité.)

```toml
[dei]
context_window_soft_ratio = 0.80
context_window_hard_ratio = 0.95
repo_index_max_files = 12000
repo_index_max_file_bytes = 262144
provider_tool_calls_enabled = true
provider_tool_calls_max_per_turn = 5
provider_tool_calls_read_only_mode = false
repo_index_incremental = false   # set true for monorepos (vox repo enables it)
context_window_chars_per_token = 4
a2a_context_packet_enabled = true
```

Variables d'environnement équivalentes (privilégiez `vox_orchestrator_*` ; `VOX_DEUS_*` et `VOX_ORCHESTRATOR_*` sont anciennes) :

- `vox_orchestrator_CONTEXT_WINDOW_SOFT_RATIO`
- `vox_orchestrator_CONTEXT_WINDOW_HARD_RATIO`
- `vox_orchestrator_REPO_INDEX_MAX_FILES`
- `vox_orchestrator_REPO_INDEX_MAX_FILE_BYTES`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_ENABLED`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_MAX_PER_TURN`
- `vox_orchestrator_PROVIDER_TOOL_CALLS_READ_ONLY_MODE`
- `vox_orchestrator_A2A_CONTEXT_PACKET_ENABLED`

Outils MCP opérationnels pour la vérification du déploiement :

- `vox_repo_index_status` / `vox_repo_index_refresh`
- `vox_context_sources`
- `vox_context_budget_snapshot` / `vox_compaction_history`

## Migration et compatibilité de l'environnement

| Préoccupation | Recommandation |
| --- | --- |
| **`model:` de l'agent** | Facultatif dans `.vox/agents/*.md`. Utilisez un identifiant du catalogue (`openrouter/...`, `google/gemini-...`). La soumission de tâche MCP actualise l'inférence depuis le fichier à chaque fois, vous n'avez donc pas besoin de relancer les agents après modification. |
| **Efficace / gratuit uniquement** | `vox_orchestrator_MODE_PROFILE=efficient` ou MCP `mode_profile: efficient` conserve le routage `free_only` ; les valeurs par défaut d'OpenRouter restent sur gratuit/auto lorsque le suivi d'utilisation s'exécute avec `free_only`. |
| **URL Ollama locale** | `vox_config::inference::local_ollama_populi_base_url()` — `VOX_POPULI_LOCAL_OLLAMA_URL` → `POPULI_URL` → `OLLAMA_URL` → `http://localhost:11434`. |
| **Clé OpenRouter** | `vox_config::inference::openrouter_api_key()` (variable d'environnement `OPENROUTER_API_KEY`). |
| **Jeton Hugging Face** | `vox_config::inference::huggingface_hub_token()` (`HF_TOKEN` / `HUGGING_FACE_HUB_TOKEN`). |
| **Modèles des étapes de recherche** | Les valeurs par défaut proviennent de `ModelRegistry::best_for_config` par étape (`research::model_select::resolve_research_models`). Des chaînes de repli de dernier recours existent uniquement si le registre ne renvoie aucun candidat. |


