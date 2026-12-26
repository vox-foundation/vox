---
title: "Guides pratiques"
description: "Guides orientés objectifs et recettes pratiques pour développer avec Vox, gérer des bases de connaissances fédérées et exploiter Vox Axis."
category: "How-To Guides"
status: "current"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
---
# Guides pratiques

<!-- kb:summary -->
Sert de répertoire central pour les recettes orientées objectifs et les guides pratiques de l'ensemble de l'écosystème Vox. Répertorie les guides pas à pas essentiels axés sur les tâches, couvrant le développement d'applications full-stack, l'intégration d'agents IA via MCP, les opérations de base de connaissances fédérée et d'OpenWiki auto-réparateur, la préparation des publications Scientia, l'atelier de bureau Vox Axis, le déploiement et l'entraînement MENS.
<!-- /kb:summary -->

Recettes orientées problèmes et guides pratiques pour développer des applications, gérer des bases de connaissances et exploiter l'infrastructure Vox.

## Base de connaissances, OpenWiki, Recherche et Atelier Axis
- [Atelier de bureau Vox Axis et contrôles Loquela](how-to-axis-workbench.md) : naviguer dans les 32 vues Axis, le studio de documentation multiformat non modal, les surfaces Mémoire/Recherche, `VRBS ROMA` et les contrôles `Alt+1..4`
- [Publier des résultats Scientia](how-to-scientia-publication.md) : préparer, pré-vérifier, valider par double approbation et mettre en attente des lots de publication `arXiv.org` et Zenodo en 7 étapes
- [Tutoriel — Recherche approfondie et publication Scientia](../tutorials/tut-deep-research-and-scientia.mdx) : cadrer les investigations avec des archétypes statistiques, piloter `+1 Wave Refinement` et publier les résultats
- [Tutoriel — Bases de connaissances, OpenWiki auto-réparateur et Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx) : Fédérez des dépôts (`vox repo`), générez des hubs OpenWiki à 5 couches (`vox ci wiki-sync`) et exécutez l'auto-réparation de niveau 1/niveau 2

## Flux de travail principaux
- [Première application full-stack](first-full-stack-app.md) : Construire une application Vox de bout en bout
- [Agents IA et MCP](how-to-ai-agents.md) : Créer et connecter des outils MCP et des agents IA
- [Base de données et stockage](how-to-database.md) : configurer le schéma de base de données et les requêtes Vox
- [Déployer Vox](how-to-deploy.md) : Modèles de déploiement en production
- [Tests et intégration](how-to-testing-integration.md) : Tester les composants et les flux de travail Vox

## Recettes de langage et de développement
- [Types personnalisés et modèles de domaine](how-to-custom-types.md) : Définir des structures personnalisées, des énumérations et des types de domaine dans Vox
- [Gestion des erreurs](how-to-error-handling.md) : Gérer les opérations faillibles avec les patterns Result et Option
- [Tests unitaires](how-to-unit-test.md) : Écrire et exécuter des tests unitaires pour les modules Vox
- [Mise à l'échelle des acteurs et des flux de travail](how-to-scale-actors.md) : Mettre à l'échelle des acteurs avec état et des tâches en arrière-plan
- [Partage et publication de modules](how-to-share.md) : Empaqueter et distribuer du code et des composants Vox
- [OpenAPI et génération de clients Python](python-client-from-vox-openapi.md) : Générer des clients Python à partir des contrats d'API Vox
- [Export clinique](clinical-export-from-vox-apps.md) : Exporter les journaux de conformité et d'audit clinique depuis les applications Vox
- [Axis Workbench et OpenRouter E2E](how-to-axis-drive-openrouter-e2e.md) : Exécuter un pilotage multi-agent de bout en bout avec OpenRouter
- [Comptes Axis, relais d'authentification et vérification de la télémétrie pseudonyme](axis-accounts-and-telemetry-live-verification.md) : Configurer PKCE Google/GitHub, le relais d'authentification par e-mail, la synchronisation chiffrée et l'attribution de la télémétrie `tsub_*`
- [Entraîner Mens sur macOS Metal](how-to-train-mens-macos-metal.md) : Entraînez des modèles locaux Mens avec l'accélération Metal d'Apple Silicon
