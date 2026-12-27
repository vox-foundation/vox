---
title: "Anleitungen"
description: "Zielorientierte Anleitungen und praktische Rezepte für die Entwicklung mit Vox, die Verwaltung föderierter Wissensdatenbanken und den Betrieb von Vox Axis."
category: "How-To Guides"
status: "current"
topic: "doc-governance"
domain: "documentation"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
---
# How-to-Anleitungen

<!-- kb:summary -->
Dient als zentrales Verzeichnis für zielorientierte Rezepte und praxisnahe Anleitungen im gesamten Vox-Ökosystem. Katalogisiert zentrale, aufgabenorientierte Walkthroughs, die Full-Stack-Anwendungsentwicklung, KI-Agenten-Integration über MCP, den Betrieb der Federated Knowledge Base und des selbstheilenden OpenWiki, das Staging von Scientia-Publikationen, die Desktop-Workbench Vox Axis, Deployment und MENS-Training abdecken.
<!-- /kb:summary -->

Problemorientierte Rezepte und praktische Anleitungen zum Erstellen von Anwendungen, Verwalten von Wissensdatenbanken und Betreiben der Vox-Infrastruktur.

## Wissensdatenbank, OpenWiki, Recherche & Axis Workbench
- [Vox Axis Desktop-Workbench & Loquela-Steuerung](how-to-axis-workbench.md): Navigieren Sie durch die 32 Axis-Ansichten, das nicht-modale Multi-Format Doc Studio, Memory-/Research-Oberflächen, `VRBS ROMA` und die `Alt+1..4`-Steuerelemente
- [Scientia-Ergebnisse veröffentlichen](how-to-scientia-publication.md): 7-stufige `arXiv.org`- & Zenodo-Publikationspakete vorbereiten, vorab prüfen, doppelt freigeben und bereitstellen
- [Tutorial — Deep Research & Scientia-Publikation](../tutorials/tut-deep-research-and-scientia.mdx): Untersuchungen mit statistischen Archetypen strukturieren, `+1 Wave Refinement` steuern und Ergebnisse veröffentlichen
- [Tutorial — Wissensdatenbanken, selbstheilendes OpenWiki & Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx): Repos föderieren (`vox repo`), 5-Schichten-OpenWiki-Hubs generieren (`vox ci wiki-sync`) und Tier-1-/Tier-2-Selbstheilung ausführen

## Kern-Workflows
- [Erste Full-Stack-App](first-full-stack-app.md): Eine End-to-End-Anwendung mit Vox erstellen
- [KI-Agenten & MCP](how-to-ai-agents.md): MCP-Werkzeuge und KI-Agenten erstellen und verbinden
- [Datenbank & Speicher](how-to-database.md): Vox-Datenbankschema und -Abfragen konfigurieren
- [Vox bereitstellen](how-to-deploy.md): Bereitstellungsmuster für den Produktivbetrieb
- [Testen & Integration](how-to-testing-integration.md): Vox-Komponenten und -Workflows testen

## Sprach- & Entwicklungsrezepte
- [Benutzerdefinierte Typen & Domänenmodelle](how-to-custom-types.md): Benutzerdefinierte Structs, Enums und Domänentypen in Vox definieren
- [Fehlerbehandlung](how-to-error-handling.md): Operationen, die fehlschlagen können, mit Result- und Option-Mustern behandeln
- [Unit-Testing](how-to-unit-test.md): Unit-Tests für Vox-Module schreiben und ausführen
- [Actors & Workflows skalieren](how-to-scale-actors.md): Zustandsbehaftete Actors und Hintergrundaufgaben skalieren
- [Module teilen & veröffentlichen](how-to-share.md): Vox-Code und -Komponenten paketieren und verteilen
- [OpenAPI- & Python-Client-Generierung](python-client-from-vox-openapi.md): Python-Clients aus Vox-API-Verträgen generieren
- [Klinischer Export](clinical-export-from-vox-apps.md): Compliance- und klinische Audit-Logs aus Vox-Anwendungen exportieren
- [Axis Workbench & OpenRouter E2E](how-to-axis-drive-openrouter-e2e.md): End-to-End-Multi-Agenten-Steuerung mit OpenRouter ausführen
- [Axis-Konten, Auth-Relay & Verifizierung pseudonymer Telemetrie](axis-accounts-and-telemetry-live-verification.md): Konfigurieren Sie Google-/GitHub-PKCE, E-Mail-Auth-Relay, verschlüsselte Synchronisierung und die `tsub_*`-Telemetriezuordnung
- [Mens auf macOS Metal trainieren](how-to-train-mens-macos-metal.md): Lokale Mens-Modelle mit Metal-Beschleunigung auf Apple Silicon trainieren
