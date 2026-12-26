---
title: "Utilisation de l'atelier de bureau Vox Axis et des commandes Loquela"
description: "Parcourez les 33 surfaces d'interface graphique Vox Axis, explorez la métropole de base de code VRBS ROMA et la cascade AQVAEDUCTUS, pilotez les réglages de posture Loquela et le routage Apple Silicon oMLX, et inspectez en direct la réparation CV Pass-1/Pass-2 ainsi que la provenance du parcours BLAKE3."
category: "How-To Guides"
status: "current"
sort_order: 12
topic: "desktop-app"
domain: "gui"
authorship: "llm-assisted"
authorship_model: "claude-opus-4-6"
code_anchors:
  - "crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/DocReader/DocReader.tsx"
  - "crates/vox-gui/ui/src/components/surfaces/Chat/ChatExecutionRail.tsx"
---

# Utilisation de l'atelier de bureau Vox Axis et des commandes Loquela

<!-- kb:summary -->
L'atelier de bureau Vox Axis (`vox-gui`, publié sur `vox-foundation/vox-axis`) est une console opérateur native Tauri 2 et un simulateur spatial de base de code réunissant le chat multi-agent (`Loquela`), la métropole isométrique d'espace de travail `VRBS ROMA`, la cascade de vérification hydraulique à 4 portes `AQVAEDUCTUS`, un studio de documentation multiformat non modal (`DocReader`), le routage de modèles local `MENS` en pur Rust et `oMLX` sur Apple Silicon, ainsi que l'auto-réparation visuelle en direct Stage-1 sur 33 surfaces générées par catalogue (dont 7 compilées directement depuis `.vox` via VUV v2).
<!-- /kb:summary -->

<div class="vox-media-frame">
  <img src="/assets/axis/axis_hero_tour.webp" alt="Animated WebP tour of Vox Axis: VRBS ROMA Codebase Simulator, Imperium Blast-Radius Inspector, Multi-Dock Chat, AQVAEDUCTUS Verification Cascade, Deep Research & Socrates NLI, Non-Modal Multi-Format Doc Studio, and Classical Roman Polychrome Themes" width="960" height="600" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>Visite guidée de l'atelier phare Vox Axis (<a href="https://github.com/vox-foundation/vox-axis"><code>vox-foundation/vox-axis</code></a>)</strong> : <em>Cinq étapes rythmées couvrant : [1] l'inspection du rayon d'impact de <code>VRBS ROMA</code> &amp; <code>Imperium</code>, [2] le chat multi-dock <code>Loquela</code> + <code>AQVAEDUCTUS</code>, [3] 7 présentations VUV v2 compilées depuis <code>.vox</code>, [4] le Doc Dock non modal à côté de la mémoire HippoRAG à 3 couches, et [5] les 4 thèmes WCAG imposés.</em>
  </div>
</div>

## Architecture et disposition de l'atelier

```vox-diagram
graph {
    direction: right
    node omnibar: "Omnibar (Cmd/Ctrl+K)\nFederated Search & Slash Router"
    node dock: "DockWorkspaceShell\nMulti-Panel Split Docking"
    node loquela: "Loquela Chat & Posture Bar\n(Alt+1..4 Clutch & Risk Knobs)"
    node reader: "DocReader & Scientia\n(Pinned Architecture + RRF Search)"
    node rail: "ChatExecutionRail\n(Turn Receipts & CAS Task Ledger)"
    omnibar -> dock
    dock -> loquela
    dock -> reader
    dock -> rail
}
```

<div class="vox-media-frame">
  <img src="/assets/axis/axis_dual_mode_architecture.webp" alt="Vox Axis Dual-Mode Architecture: Offline Local Tauri 2 IPC and Apple Silicon oMLX vs SHA-256 Key-Pinned Remote TLS Daemon" width="1376" height="660" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
<strong>Transport bimode (<code>transport.ts</code>)</strong> : <em>Fonctionne hors ligne en mode local via IPC Tauri 2 intra-processus avec SQLite <code>VoxDb v100</code>, les secrets <code>Clavis</code> du trousseau système et la boucle locale Apple Silicon <code>oMLX (:8000/v1)</code> / Rust Candle QLoRA, ou se connecte en mode distant via TLS avec épinglage TOFU SPKI SHA-256.</em>
  </div>
</div>

## 1. Lancement de l'atelier

Exécutez le shell de bureau depuis la racine de l'espace de travail via Cargo :

```bash
cargo run -p vox-cli --features gui -- gui
```

Appuyez sur **`Cmd+K`** (macOS) ou **`Ctrl+K`** (Windows/Linux) pour ouvrir la Palette universelle de capacités (`1,444` opérations du catalogue, `424` outils MCP du runtime) et accéder à toutes les **33 surfaces enregistrées** organisées en 5 domaines :
1. **Exploiter (12 vues) :** `dashboard`, `chat`, `tasks`, `sub-agents`, `flow`, `mesh`, `runs`, `needs-you`, `approvals` (`.vox`), `policies` (`.vox`), `mercatus`, `gsd` (`.vox`)
2. **Développer (8 vues) :** `console` (`0.0061 ms` p50, PTY `OSC 633` à 5 shells + pipelines JSON `!nu`), `catalog` (`.vox`), `skills` (`.vox`), `harness` (`AQVAEDUCTUS`), `harness-health` (`.vox`), `repository`, `browser`, `coderabbit`
3. **Connaissances et porte Socrates (6 vues) :** `vox-search`, `memory`, `activity`, `research`, `scientia`, `publications`
4. **Calcul / MENS (4 vues) :** `mens`, `models` (`.vox`), `populi`, `oratio`
5. **Système et `VRBS ROMA` (3 vues) :** `settings`, `explorer`, `gamify` (simulateur `VRBS ROMA`)

Pour un catalogue visuel complet écran par écran des 33 vues, consultez le [**README de `vox-foundation/vox-axis`**](https://github.com/vox-foundation/vox-axis).

## 2. Explorer `VRBS ROMA` et la cascade de vérification `AQVAEDUCTUS`

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-civilization-light-1280.webp" alt="VRBS ROMA 3D/2.5D Codebase Simulator" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">gamifier · VRBS ROMA</span>
<h3 class="vox-showcase-title">Métropole polychrome vivante de Rome &amp; Radar Forma Urbis</h3>
      <p class="vox-showcase-desc">
Calcule les couches topologiques de Kahn (<code>L0</code>–<code>L5</code>) et les CFC de Tarjan sur <code>134</code> crates Rust et modules polyglottes TypeScript, Python et Go, en gonflant les quartiers à fort taux de modification en pierre de taille de travertin et en relief de terre cuite.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-imperium-inspector-light-1280.webp" alt="Imperium Prefecture Blast-Radius DAG Inspector" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">ImperiumInspector.tsx</span>
<h3 class="vox-showcase-title">Inspecteur DAG du rayon d'impact Imperium</h3>
      <p class="vox-showcase-desc">
Sélectionnez n'importe quel monument pour inspecter les fournisseurs en amont, le rayon d'impact en aval, les blocs de diff <code>+LoC / -LoC</code> par fichier et le lancement en 1 clic de <code>CHECK</code>, <code>TEST</code> et <code>TEST IMPACTED</code>.
      </p>
    </div>
  </div>
</div>

## 3. Contrôles de posture Loquela et raccourcis clavier en temps réel

La barre de contrôle **Loquela** (`crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx`) pilote la façon dont le harnais d'agent achemine les modèles, met en cache les préfixes de prompt, compacte le contexte et vérifie les mutations de l'interface utilisateur à chaque tour :

| Raccourci | Contrôle | Effet sur le tour de l'agent |
|---|---|---|
| `Alt+1` .. `Alt+4` | **Embrayage cognitif** | Bascule entre les cascades de réparation multi-tours `Free` (`MENS`/`oMLX` local), `Efficient`, `Balanced` et `Genius`. |
| `Alt+R` | **Posture de risque** | Alterne entre les limites d'approbation d'outils `Conservative`, `Balanced` et `Autonomous` (reçus `BLAKE3/HMAC` enregistrés dans chaque mode). |
| `Alt+C` | **Compactage et cache KV** | Ajuste les budgets de jetons BPE `cl100k_base` (`2,400` / `4,000` / `8,000` jetons avec préservation de 20 % des ancres d'objectif) ainsi que la mise en cache KV éphémère des prompts à 3 points de rupture. |
| `Alt+/` | **Superposition HUD des raccourcis clavier** | Affiche ou masque la superposition de référence des raccourcis en direct (`loquela-keybind-hud-panel`). |
| **Loquela → Volant d'inertie CV** | `cv_mode` et `cv_max_passes` (`0..=5`) | Contrôle la vérification visuelle automatique après écriture (`off \| auto \| dom \| vlm \| deep_audit`) ; `free` ne consomme aucun jeton de vision payant tandis que les paliers supérieurs montent en puissance vers les fenêtres d'affichage, les doubles thèmes et les routes `TaskCategory::Visus`. |

## 4. Polychromie romaine classique et les 4 profils de thème WCAG imposés

Ouvrez **`Settings → Theme Contract`** (`settings`) pour basculer en direct entre les 4 profils de thème Style-Dictionary (contrôlés par le détecteur `vox/ui/theme-contract-drift` de `vox-code-audit` et les jetons de police auto-hébergés `Cinzel`, `EB Garamond`, `Inter` et `JetBrains Mono`) :

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-light-1280.webp" alt="Imperial Carrara White and Gold Default Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Clair · arcane &amp; glacier</span>
<h3 class="vox-showcase-title">Profils Carrare impérial clair &amp; Glacier</h3>
      <p class="vox-showcase-desc">
Base en marbre de Carrare chaud (fond <code>#FAF6EE</code>, encre gravée <code>#1C140C</code>, texte en laiton antique AA <code>#7D5F20</code>, sceaux d'état en malachite <code>#1B6B3A</code>) respectant un contraste WCAG AA <code>&gt;= 4.5:1</code>.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-dark-1280.webp" alt="Obsidian Basalt and Slate Dark Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">Sombre · ardoise &amp; contraste élevé</span>
<h3 class="vox-showcase-title">Profils Obsidian Basalt Dark &amp; WCAG AAA</h3>
      <p class="vox-showcase-desc">
Surfaces en basalte obsidienne (<code>#0C0E10</code> / <code>#15191C</code> / <code>#1F262B</code>) rehaussées de laiton bruni (<code>#E2BE5B</code>) et puits de télémétrie à chasse fixe tabulaire.
      </p>
    </div>
  </div>
</div>

## 5. Exposer les outils du projet au Workbench

Tout `tool` déclaré dans `.vox` se compile à la fois en une fonction vérifiée dans le langage et en un outil MCP assorti d'un reçu `BLAKE3/HMAC`, découvrable dans le catalogue de capacités de l'atelier :

```vox
table DeploymentTarget {
    env_name: str
    healthy:  bool
}

query healthy_targets() to int {
    return len(db.DeploymentTarget.all())
}

tool "Check deployment target health from the Axis Workbench" check_target(env_name: str) to Result[str] {
    return Ok("Target verified: " + env_name + " (" + str(healthy_targets()) + " active)")
}
```

## 6. Base de connaissances HippoRAG fédérée, Doc Studio non modal et recherche approfondie

Vox Axis associe la récupération HippoRAG à 3 shards, la synchronisation automatique par découverte passive et l'édition de documentation multiformat sans pièges à focus modaux :

- **Dock de documentation multiformat non modal (`DocViewerDrawer` + `DocReader`) :** S'ouvre à droite avec `aria-modal="false"` afin que le canevas adjacent reste interactif. Basculez entre les modes **`Read | Split | Edit`** et les largeurs **`Split | Wide | Full`** pour Markdown, MDX, AsciiDoc, JSON/JSONL, YAML/TOML, CSV/TSV et le code source avec numérotation des lignes (`.vox`, `.rs`, `.ts`, `.tsx`, `.sql`), y compris la révision de niveau 2 de `kb_heal_proposals` pour les blocs délimités OpenWiki à auto-réparation AST.
- **Mémoire fédérée à 3 couches (`MemoryView`) :** Interrogez les shards **`Repo-Local`**, **`Global Library` (`~/.vox/library/`)** et **`Vox Baseline`** sur 4 niveaux de confiance fail-closed (`Untrusted < Advisory < Trusted < SystemVerified`) en fusionnant Tantivy 0.22 BM25, des vecteurs denses, des arêtes `vox graph` pour 7 langages et **HippoRAG Personalized PageRank + communautés de Leiden**.
- **Recherche approfondie et `Scientia` en 7 étapes (`ResearchView`, `PublicationsView`) :** vérifie au préalable les shards locaux de la base de connaissances avant d'interroger `OpenAlex`/`arXiv`/`SearXNG`, évalue les affirmations avec Socrates NLI à 3 niveaux + suivi de contamination Anti-Ouroboros, prend en charge le pilotage **`+1 Wave`**, et lie des `ApprovalToken` à double révision aux empreintes de contenu `SHA3-256` pour les archives `.tar.gz` d'`arXiv.org`.

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/doc-reader-light-1280.webp" alt="Non-modal DocViewerDrawer docked on the right beside MemoryView with Read Split Edit modes" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Doc Dock · Scindé / Large / Complet</span>
<h3 class="vox-showcase-title">Studio de documentation multiformat non modal</h3>
      <p class="vox-showcase-desc">
Modifiez Markdown, MDX, AsciiDoc, JSON, YAML, TOML, CSV et du code avec les largeurs <code>Split | Wide | Full</code> pendant que <code>Memory</code> ou <code>Research</code> reste actif.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/memory-light-1280.webp" alt="MemoryView showing 3-layer Federated KB controls, Top-K Depth rotary dial, and provenance tags" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">mémoire · KB HippoRAG</span>
<h3 class="vox-showcase-title">Récupération en 3 couches &amp; <code>Open</code> dans l'application</h3>
      <p class="vox-showcase-desc">
Filtrer le canon du dépôt local, de la bibliothèque globale et de référence sur 4 niveaux de confiance à fermeture sécurisée, avec transfert en 1 clic via <code>Open</code> vers le Doc Dock.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/research-light-1280.webp" alt="ResearchView with above-the-fold Synthesis Report, Domain Mode selector, and Edit in Doc Dock button" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">recherche · Pilotage multi-vagues</span>
<h3 class="vox-showcase-title">Recherche approfondie &amp; Quarantaine Socrates</h3>
      <p class="vox-showcase-desc">
Exécutez les archétypes statistiques + le précontrôle KB en direct, basculez entre les modes <code>General | CodeGen | Scholarly | Shopping</code> et pilotez le raffinement <code>+1 Wave</code>.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/discovery-light-1280.webp" alt="Discovery chronicle view with passive Live auto-sync and direct jumps to Research, Memory, and Publications" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">activité · Volant d'inertie de découverte</span>
<h3 class="vox-showcase-title">Chronique passive &amp; sauts de surface</h3>
      <p class="vox-showcase-desc">
Suit les synthèses candidates, les affirmations et les événements de publication via <code>Live auto-sync</code> passif avec une navigation inter-surfaces en 1 clic.
      </p>
    </div>
  </div>
</div>

Tutoriels étape par étape et guides de vérification :
- **[Recherche approfondie, vérification préalable des connaissances et publication Scientia](../tutorials/tut-deep-research-and-scientia.mdx)**
- **[Gérer les bases de connaissances, OpenWiki auto-réparateur et le Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)**
- **[Vérification en direct de Clavis multi-compte et de la télémétrie](axis-accounts-and-telemetry-live-verification.md)**

## 7. `#view=harness-health` en direct : réparation CV de l'étape 1 (passe 1 → passe 2)

Chaque fois qu'un tour de chat modifie un fichier UI (`.vox`, `.tsx`, `.svelte`, `.jsx`), `agent_loop.rs` exécute le CV Flywheel en 3 étapes configuré dans **Loquela** ([`chat-auto-cv-flywheel-routing-ssot-2026.md`](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)) :

1. **Étape 0 (porte de compilation VUV v2) :** Exécute `vox check` sans avertissement et la validation WebIR en 35 vérifications sur les vues `.vox` pour `0` jeton LLM.
2. **Stage 1 (`$0` Live-GUI DOM / Axe / RGBA Repair Digest):** Renders the live `crates/vox-gui/ui` route in headless Chromium and evaluates layout, WCAG contrast, overflow, overlap, and whitespace waste (`audits.ts` + `computeRgbaFrameCvMetrics`). On `#view=harness-health` (`HarnessHealthView.vox`), Pass 1 detects a wrapped toolbar (`4` clipped controls), `1` WCAG AA contrast violation, and `whitespaceWasteRatio = 0.354` (`> 0.300`), emitting a **`221`-token (`<= 250` budget) JSON `cv_digest`** (`cv_digest.rs`) at `$0` vision cost so Pass 2 converges to a `0.936` rubric score (`0.000` whitespace waste, `0` clipped controls, `0` AA violations).
3. **Étape 2 (VLM `Visus` avec cache `BLAKE3` et `<ChatCvFlywheelReceipt>`) :** Lorsque `cv_mode` active l'inspection VLM, le flux passe par `TaskCategory::Visus` mis en cache `BLAKE3` (VLM local `oMLX` ou escalade vers le cloud) et monte en ligne un **`<ChatCvFlywheelReceipt>`** avec une loupe à balayage Avant/Après sans déformation via `clip-path: inset(...)` (`+1 CV Pass`, `Promote Baseline`).

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-before-light-1280.webp" alt="Live #view=harness-health Pass 1 Before Stage-1 CV Repair: 4 clipped controls, 1 AA contrast violation, and 0.354 whitespace waste" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge">Passe 1 · Défaut #view=harness-health en direct</span>
<h3 class="vox-showcase-title">Barre d'outils : retour à la ligne, rognage et fuite de contraste détectés</h3>
      <p class="vox-showcase-desc">
Capture Vox Axis en direct signalant <code>4</code> contrôles tronqués, <code>1</code> violation de contraste WCAG AA et <code>whitespaceWasteRatio=0.354</code> (score de grille d'évaluation <code>0.832</code>) dans un condensé JSON Stage-1 de <code>221</code> tokens pour un coût de vision de <code>$0</code>.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-after-light-1280.webp" alt="Live #view=harness-health Pass 2 After Stage-1 CV Repair: converged 0.936 rubric score with 0 clipped controls and 0 AA violations" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
<span class="vox-showcase-badge vox-showcase-badge--gold">Passe 2 · GUI en direct convergée (0 violation)</span>
<h3 class="vox-showcase-title">Cadre <code>HarnessHealthView.vox</code> convergé</h3>
      <p class="vox-showcase-desc">
Réparation en direct alignée au pixel près dans le shell identique (<code>0.936</code> de score sur la grille d'évaluation, <code>0.000</code> de gaspillage d'espace blanc, <code>0</code> rognage, <code>0</code> violation AA) ; parcourez les vues Clair &amp; Sombre sur la <a href="/#in-chat-visual-self-repair">loupe à balayage de la page d'accueil</a>.
      </p>
    </div>
  </div>
</div>

## 8. Studio `MENS` en Rust pur, pare-feu à 13 branches et service `oMLX` sur Apple Silicon

Les surfaces **`mens`** (`MensTrainingView`) et **`models`** (`ModelsView.vox`) supervisent l'entraînement local d'adaptateurs et l'inférence en boucle locale à faible latence sans wrappers d'entraînement Python ([`how-to-train-mens-macos-metal.md`](how-to-train-mens-macos-metal.md)) :

- **Pare-feu d'entraînement à 13 branches (`spoke-scope-policy.v1.yaml`) :** `vox ci spoke-policy-guard` autorise l'entraînement QLoRA sur `spoke:vox-lang`, `harness`, `spoke:vox-arch` et `oratio` (ainsi que `ui-interop` à titre expérimental), tout en bloquant 8 émetteurs déterministes (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`), reposant sur une déduplication AST **Tabulation MinHash à 64 permutations**, des séquences compactées **`W-BFD`** et une décontamination **`HeldoutFirewall` à 16 suites** (`0` fuite).
- **Apple Silicon `oMLX` Export & Prefix-KV Speedup:** `export_candle_qlora_to_mlx` transposes Candle QLoRA factors (`Qwen3.5/3.8 0.8B–27B`) into byte-deterministic `mlx-lm` / `oMLX` `adapters.safetensors`, paired with `preflight_omlx_metal_residency` unified-memory mutual exclusion. Loopback `oMLX (:8000/v1)` reuses hybrid Gated-DeltaNet + full-attention prefix KV caches for a **`1.56×` p50 latency speedup (`-35.89%`)** with `100%` greedy parity (`12/12`), while `vox mens serve` enforces a passing `3×32` `collateral_damage_report.json` (`<= 5%` reasoning drop).

```bash
vox ci spoke-policy-guard
vox mens status
vox model list
```

## 9. Pipeline d'auto-hébergement `.vox` VUV v2 et de visite automatique GUI en direct `BLAKE3`

Vox Axis pratique le dogfooding de VUV v2 directement dans `crates/vox-gui/vox_src/` à travers 7 panneaux de l'atelier (`ApprovalsView.vox`, `CommandCatalogForm.vox`, `GsdStudioView.vox`, `HarnessHealthView.vox`, `ModelsView.vox`, `PoliciesView.vox` et `SkillsPluginsView.vox`) et maintient `voxlang.org` visuellement synchronisé via [`voxlang-dynamic-gui-autotour-cv-pipeline-2026.md`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md) :

```bash
VOX_SECRETS_BACKEND=env_only cargo run -p vox-cli -- ci gui-vuv-sync --check
```

1. **`vox ci gui-vuv-sync --check`** vérifie le contrôle de types sans avertissement, la validation WebIR en 35 vérifications, la parité octet par octet avec `crates/vox-gui/ui/src/generated/vuv/*VuvDeck.tsx` et le câblage de l'hôte JSX en direct.
2. **Manifeste de visite `BLAKE3` et CV (`tour-manifest.v1.json` & `cv-before-after.v1.json`) :** `frontpage-tour-capture.spec.ts` effectue le rendu de chaque diapositive de la visite et de la paire `#view=harness-health` Passe-1/Passe-2 en `2880×1800` pixels physiques (`VOX_TOUR_DSF=2` avec `--disable-partial-raster` et des attentes `Image.decode()` sur le canvas), encode via Sharp les ressources `.webp` claires et sombres en `1280w` et `2560w` ainsi que `axis_hero_tour.webp` (`<= 480 KiB`), et appose des empreintes `BLAKE3` par ressource vérifiées dans `.github/workflows/docs-deploy.yml`.
