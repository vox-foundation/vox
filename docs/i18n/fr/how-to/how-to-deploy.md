---
title: "Guide pratique : déployer en production"
description: "Déploiement déclaratif à l'aide du mot-clé environment et de la commande vox deploy pour une conteneurisation compatible OCI."
category: "How-To Guides"
status: "current"
training_eligible: true
 
schema_type: "HowTo"
keywords: ["deploy Vox app", "Vox production deployment", "Docker Vox", "self-host Vox"]
---
# Guide pratique : Déployer en production

Apprenez à empaqueter et déployer votre application Vox à l'aide d'environnements déclaratifs, de la commande `vox deploy` et de Fly.io pour des déploiements sans configuration. Pour connaître la syntaxe complète des commandes et les configurations cibles, consultez la [référence CLI de `vox deploy`](../reference/cli-vox-deploy.md).

## La voie royale : de zéro à la production

L'expérience produit phare de Vox consiste à passer d'un répertoire vide à une application déployée en moins de 10 minutes.

```bash
# 1. Generate the TanStack Start and Rust scaffolding
vox new web my-app

# 2. Change into the directory
cd my-app

# 3. Deploy instantly (requires flyctl installed and authenticated)
vox deploy --target fly
```

Ce parcours idéal garantit le cycle d'itération le plus rapide pour un développeur solo créant des applications web.

## Environnements déclaratifs

Vous pouvez définir votre environnement de déploiement directement dans vos fichiers `.vox` à l'aide de blocs `environment`. Cela vous permet de spécifier une image de base, des paquets système, des variables d'environnement, des ports exposés et plus encore.

```vox
{{#include ../../../examples/golden/ref_orchestrator.vox:orchestrator_config}}
```

> [!NOTE]
> La commande **`npx tsx server.ts`** est une **voie Node héritée / opt-in**. La génération de code TypeScript émet **`server.ts`** uniquement lorsque **`VOX_EMIT_EXPRESS_SERVER=1`** est défini au moment du build ; le chemin produit par défaut est le binaire **Axum généré** ainsi que **`vox-client.ts`** pour les points de terminaison HTTP. Voir [vox-fullstack-artifacts.md](../reference/vox-fullstack-artifacts.md).

### Fournisseur Bare Metal (systemd)

Pour les applications qui s'exécutent directement sur des serveurs Linux sans Docker, définissez `base` sur `"bare-metal"` et Vox générera un fichier `.service` systemd au lieu d'un Dockerfile :

```vox
type BareMetalConfig {
    workdir: str
    port: int
}

fn bare_metal_server_config() to BareMetalConfig {
    return { workdir: "/opt/my-app", port: 8080 }
}
```

L'exécution de `vox build` générera un fichier `server.service` prêt pour le déploiement avec `systemctl enable` et `systemctl start`.

Vox utilisera automatiquement ces blocs pour générer des Dockerfiles compatibles OCI ou des fichiers de service systemd personnalisés.

## 1. Authentification au registre

Avant de pousser des images vers un registre privé, authentifiez-vous avec `vox login` :

```bash
# Log in to the default VoxPM registry
vox login <your-api-token>

# Log in to a private OCI registry (e.g. GitHub Container Registry)
vox login <token-or-password> --registry ghcr.io --username myuser

# Log in to Docker Hub
vox login <password> --registry registry.hub.docker.com --username myuser
```

Les identifiants sont stockés dans `~/.vox/auth.json`. Lorsque vous exécutez `vox deploy`, la CLI s'authentifiera automatiquement auprès du registre configuré avant l'envoi.

> [!TIP]
> Pour les pipelines CI/CD, passez le jeton via stdin :
> ```bash
> echo "$REGISTRY_TOKEN" | vox login token --registry ghcr.io --username $REGISTRY_USER
> ```

## 2. Déploiement avec `vox deploy`

La manière la plus simple de déployer votre application consiste à utiliser la commande `vox deploy`. Elle se charge de construire votre image de conteneur, de vous authentifier auprès du registre et de la pousser.

```toml
# Vox.toml
[deploy]
target = "fly"

[deploy.fly]
app_name = "my-app"
org = "personal"
region = "ams"
```

Puis exécutez :
```bash
vox deploy --target fly
```

`vox deploy --target fly` automatiquement :
1. Détecte votre installation locale de `flyctl` et votre authentification.
2. Empaquette l'application à l'aide du compilateur et de la chaîne d'outils Vox locaux.
3. Déploie automatiquement sur Fly.io en utilisant le nom d'application que vous avez configuré.

Sinon, pour les déploiements traditionnels basés sur des conteneurs :
```toml
# Vox.toml
[deploy]
target = "container"
image_name = "my-registry.io/my-vox-app"
registry   = "my-registry.io"
runtime    = "podman"  # optional: docker or podman (auto-detected if omitted)
```

Ensuite, exécutez :
```bash
vox deploy --target container
```

`vox deploy --target container` automatiquement :
1. Détecte votre runtime de conteneurs (Podman privilégié, Docker en solution de repli)
2. Construit l'image OCI
3. S'authentifie auprès de votre registre à l'aide des identifiants de `vox login`
4. Tague et pousse l'image

## 3. Empaquetage manuel

Si vous préférez effectuer la construction vous-même, Vox peut construire une image de conteneur OCI :

```bash
vox container build --tag my-vox-app
docker run -p 8080:8080 my-vox-app
```

## 4. Stockage persistant

Étant donné que Vox utilise SQLite pour la couche de données et le journal de durabilité, assurez-vous de monter un volume persistant en cas de déploiement sous forme de conteneur.

```yaml
# fly.toml example
[mounts]
  source = "vox_data"
  destination = "/data"
```

---

**Référence connexe** :
- [Artefacts fullstack](../reference/ref-syntax.md) — Conteneurs axés sur Rust vs Express `server.ts`.
- [Référence CLI](../reference/cli.md) — Toutes les options de `vox container` et `vox deploy`.
- [Explication du runtime](../explanation/expl-actors-workflows.md) — Comprendre l'environnement runtime.

