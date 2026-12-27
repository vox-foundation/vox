---
title: "Using the Vox Axis Desktop Workbench & Loquela Controls"
description: "Navigate the 33 Vox Axis GUI surfaces, explore the VRBS ROMA codebase metropolis and AQVAEDUCTUS cascade, steer Loquela posture knobs and Apple Silicon oMLX routing, and inspect live Pass-1/Pass-2 CV repair and BLAKE3 tour provenance."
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

# Using the Vox Axis Desktop Workbench & Loquela Controls

<!-- kb:summary -->
The Vox Axis Desktop Workbench (`vox-gui`, published at `vox-foundation/vox-axis`) is a native Tauri 2 operator console and spatial codebase simulator uniting multi-agent chat (`Loquela`), the `VRBS ROMA` isometric workspace metropolis, the `AQVAEDUCTUS` 4-gate hydraulic verification cascade, a non-modal multi-format Doc Studio (`DocReader`), local pure-Rust `MENS` and Apple Silicon `oMLX` model routing, and live Stage-1 visual self-repair across 33 catalog-generated surfaces (7 compiled directly from `.vox` via VUV v2).
<!-- /kb:summary -->

<div class="vox-media-frame">
  <img src="/assets/axis/hd/chat-multidock-light-2560.webp" alt="Vox Axis workbench in the light theme: the Loquela chat session on the left with a CV Flywheel receipt and the Run box, the VRBS ROMA city map top right, and the Harness execution pipeline cascade with its three model tiers below it" width="1280" height="800" loading="lazy" decoding="async" />
  <div class="vox-media-caption">
    <strong>Vox Axis Workbench (<a href="https://github.com/vox-foundation/vox-axis"><code>vox-foundation/vox-axis</code></a>)</strong>: <em>One window, several docks: <code>Loquela</code> chat with signed turn receipts, the <code>VRBS ROMA</code> codebase map, and the <code>AQVAEDUCTUS</code> execution cascade side by side. Sections below walk through each surface.</em>
  </div>
</div>

## Architecture & Workbench Layout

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
    <strong>Dual-Mode Transport (<code>transport.ts</code>)</strong>: <em>Runs offline in Local Mode over in-process Tauri 2 IPC with <code>VoxDb v100</code> SQLite, OS-keyring <code>Clavis</code> secrets, and loopback Apple Silicon <code>oMLX (:8000/v1)</code> / Rust Candle QLoRA, or connects in Remote Mode over TOFU SPKI SHA-256 pinned TLS.</em>
  </div>
</div>

## 1. Launching the Workbench

Run the desktop shell from the workspace root via Cargo:

```bash
cargo run -p vox-cli --features gui -- gui
```

Press **`Cmd+K`** (macOS) or **`Ctrl+K`** (Windows/Linux) to open the Universal Capability Palette (`1,444` catalog operations, `424` runtime MCP tools) and jump across all **33 registered surfaces** organized into 5 domains:
1. **Operate (12 views):** `dashboard`, `chat`, `tasks`, `sub-agents`, `flow`, `mesh`, `runs`, `needs-you`, `approvals` (`.vox`), `policies` (`.vox`), `mercatus`, `gsd` (`.vox`)
2. **Develop (8 views):** `console` (`0.0061 ms` p50 5-shell `OSC 633` PTY + `!nu` JSON pipelines), `catalog` (`.vox`), `skills` (`.vox`), `harness` (`AQVAEDUCTUS`), `harness-health` (`.vox`), `repository`, `browser`, `coderabbit`
3. **Knowledge & Socrates Gate (6 views):** `vox-search`, `memory`, `activity`, `research`, `scientia`, `publications`
4. **Compute / MENS (4 views):** `mens`, `models` (`.vox`), `populi`, `oratio`
5. **System & `VRBS ROMA` (3 views):** `settings`, `explorer`, `gamify` (`VRBS ROMA` Simulator)

For a complete screen-by-screen visual catalog of all 33 views, see the [**`vox-foundation/vox-axis` README**](https://github.com/vox-foundation/vox-axis).

## 2. Exploring `VRBS ROMA` & the `AQVAEDUCTUS` Verification Cascade

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-civilization-light-1280.webp" alt="VRBS ROMA 3D/2.5D Codebase Simulator" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
      <span class="vox-showcase-badge vox-showcase-badge--gold">gamify · VRBS ROMA</span>
      <h3 class="vox-showcase-title">Living Polychrome Rome Metropolis &amp; Forma Urbis Radar</h3>
      <p class="vox-showcase-desc">
        Computes Kahn topological layers (<code>L0</code>–<code>L5</code>) and Tarjan SCCs across <code>134</code> Rust crates and polyglot TypeScript, Python, and Go modules, inflating high-churn districts in travertine ashlar and terracotta relief.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/urbs-imperium-inspector-light-1280.webp" alt="Imperium Prefecture Blast-Radius DAG Inspector" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
      <span class="vox-showcase-badge vox-showcase-badge--gold">ImperiumInspector.tsx</span>
      <h3 class="vox-showcase-title">Imperium Blast-Radius DAG Inspector</h3>
      <p class="vox-showcase-desc">
        Select any monument to inspect upstream providers, downstream blast radius, per-file <code>+LoC / -LoC</code> diff slabs, and 1-click <code>CHECK</code>, <code>TEST</code>, and <code>TEST IMPACTED</code> dispatch.
      </p>
    </div>
  </div>
</div>

## 3. Real-Time Loquela Posture Controls & Keybinds

The **Loquela** control bar (`crates/vox-gui/ui/src/components/surfaces/Loquela/Loquela.tsx`) steers how the agent harness routes models, caches prompt prefixes, compacts context, and verifies UI mutations on every turn:

| Shortcut | Control | Effect on Agent Turn |
|---|---|---|
| `Alt+1` .. `Alt+4` | **Cognitive Clutch** | Switches between `Free` (local `MENS`/`oMLX`), `Efficient`, `Balanced`, and `Genius` multi-turn repair cascades. |
| `Alt+R` | **Risk Posture** | Cycles `Conservative`, `Balanced`, and `Autonomous` tool approval boundaries (`BLAKE3/HMAC` receipts recorded in every mode). |
| `Alt+C` | **Compaction & KV Cache** | Tunes `cl100k_base` BPE token budgets (`2,400` / `4,000` / `8,000` tokens with 20% goal-anchor preservation) alongside 3-breakpoint ephemeral KV prompt caching. |
| `Alt+/` | **Keybind HUD Overlay** | Toggles the live shortcut reference overlay (`loquela-keybind-hud-panel`). |
| **Loquela → CV Flywheel** | `cv_mode` & `cv_max_passes` (`0..=5`) | Controls automatic post-write visual verification (`off \| auto \| dom \| vlm \| deep_audit`); `free` spends zero paid vision tokens while higher clutches escalate viewports, dual themes, and `TaskCategory::Visus` routes. |

## 4. Classical Roman Polychrome & the 4 Enforced WCAG Theme Profiles

Open **`Settings → Theme Contract`** (`settings`) to switch live between the 4 Style-Dictionary theme profiles (policed by `vox-code-audit` detector `vox/ui/theme-contract-drift` and self-hosted `Cinzel`, `EB Garamond`, `Inter`, and `JetBrains Mono` font tokens):

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-light-1280.webp" alt="Imperial Carrara White and Gold Default Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
      <span class="vox-showcase-badge vox-showcase-badge--gold">Light · arcane &amp; glacier</span>
      <h3 class="vox-showcase-title">Imperial Carrara Light &amp; Glacier Profiles</h3>
      <p class="vox-showcase-desc">
        Warm Carrara marble base (<code>#FAF6EE</code> canvas, <code>#1C140C</code> engraved ink, <code>#7D5F20</code> AA antique brass text, <code>#1B6B3A</code> malachite status seals) meeting <code>&gt;= 4.5:1</code> WCAG AA contrast.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/theme-dark-1280.webp" alt="Obsidian Basalt and Slate Dark Theme" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
      <span class="vox-showcase-badge">Dark · slate &amp; high-contrast</span>
      <h3 class="vox-showcase-title">Obsidian Basalt Dark &amp; WCAG AAA Profiles</h3>
      <p class="vox-showcase-desc">
        Obsidian basalt surfaces (<code>#0C0E10</code> / <code>#15191C</code> / <code>#1F262B</code>) accented with burnished brass (<code>#E2BE5B</code>) and tabular monospace telemetry wells.
      </p>
    </div>
  </div>
</div>

## 5. Exposing Project Tools to the Workbench

Any `tool` declared in `.vox` compiles to both a checked in-language function and a `BLAKE3/HMAC`-receipted MCP tool discoverable in the workbench capability catalog:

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

## 6. Federated HippoRAG Knowledge Base, Non-Modal Doc Studio & Deep Research

Vox Axis pairs 3-shard HippoRAG retrieval, passive discovery auto-sync, and multi-format documentation editing without modal focus traps:

- **Non-Modal Multi-Format Doc Dock (`DocViewerDrawer` + `DocReader`):** Opens on the right with `aria-modal="false"` so the adjacent canvas remains interactive. Switch **`Read | Split | Edit`** modes and **`Split | Wide | Full`** widths across Markdown, MDX, AsciiDoc, JSON/JSONL, YAML/TOML, CSV/TSV, and line-numbered source code (`.vox`, `.rs`, `.ts`, `.tsx`, `.sql`), including Tier-2 `kb_heal_proposals` review for AST self-healing OpenWiki fences.
- **3-Layer Federated Memory (`MemoryView`):** Query **`Repo-Local`**, **`Global Library` (`~/.vox/library/`)**, and **`Vox Baseline`** shards across 4 fail-closed trust tiers (`Untrusted < Advisory < Trusted < SystemVerified`) fusing Tantivy 0.22 BM25, dense vectors, 7-language `vox graph` edges, and **HippoRAG Personalized PageRank + Leiden communities**.
- **Deep Research & 7-Stage `Scientia` (`ResearchView`, `PublicationsView`):** Preflights local KB shards before querying `OpenAlex`/`arXiv`/`SearXNG`, scores claims with 3-tier Socrates NLI + Anti-Ouroboros taint tracking, supports **`+1 Wave`** steering, and binds dual-reviewer `ApprovalToken`s to `SHA3-256` content digests for `arXiv.org` `.tar.gz` bundles.

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/doc-reader-light-1280.webp" alt="Non-modal DocViewerDrawer docked on the right beside MemoryView with Read Split Edit modes" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
      <span class="vox-showcase-badge vox-showcase-badge--gold">Doc Dock · Split / Wide / Full</span>
      <h3 class="vox-showcase-title">Non-Modal Multi-Format Doc Studio</h3>
      <p class="vox-showcase-desc">
        Edit Markdown, MDX, AsciiDoc, JSON, YAML, TOML, CSV, and code in <code>Split | Wide | Full</code> widths while <code>Memory</code> or <code>Research</code> stays live.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/memory-light-1280.webp" alt="MemoryView showing 3-layer Federated KB controls, Top-K Depth rotary dial, and provenance tags" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
      <span class="vox-showcase-badge vox-showcase-badge--gold">memory · HippoRAG KB</span>
      <h3 class="vox-showcase-title">3-Layer Retrieval &amp; In-App <code>Open</code></h3>
      <p class="vox-showcase-desc">
        Filter Repo-Local, Global Library, and Baseline canon across 4 fail-closed trust tiers with 1-click <code>Open</code> handoff into the Doc Dock.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/research-light-1280.webp" alt="ResearchView with above-the-fold Synthesis Report, Domain Mode selector, and Edit in Doc Dock button" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
      <span class="vox-showcase-badge vox-showcase-badge--gold">research · Multi-Wave Steer</span>
      <h3 class="vox-showcase-title">Deep Research &amp; Socrates Quarantine</h3>
      <p class="vox-showcase-desc">
        Run Statistical Archetypes + Live KB Preflight, switch <code>General | CodeGen | Scholarly | Shopping</code> modes, and steer <code>+1 Wave</code> refinement.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/discovery-light-1280.webp" alt="Discovery chronicle view with passive Live auto-sync and direct jumps to Research, Memory, and Publications" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
      <span class="vox-showcase-badge">activity · Discovery Flywheel</span>
      <h3 class="vox-showcase-title">Passive Chronicle &amp; Surface Jumps</h3>
      <p class="vox-showcase-desc">
        Tracks candidate syntheses, claims, and publication events via passive <code>Live auto-sync</code> with 1-click cross-surface navigation.
      </p>
    </div>
  </div>
</div>

Step-by-step tutorials and verification guides:
- **[Deep Research, Knowledge Preflight & Scientia Publication](../tutorials/tut-deep-research-and-scientia.mdx)**
- **[Managing Knowledgebases, Self-Healing OpenWiki & the Doc Studio](../tutorials/tut-knowledgebase-and-openwiki.mdx)**
- **[Multi-Account Clavis & Telemetry Live Verification](axis-accounts-and-telemetry-live-verification.md)**

## 7. Live `#view=harness-health` Pass-1 → Pass-2 Stage-1 CV Repair

Whenever a chat turn modifies a UI file (`.vox`, `.tsx`, `.svelte`, `.jsx`), `agent_loop.rs` executes the 3-stage CV Flywheel configured in **Loquela** ([`chat-auto-cv-flywheel-routing-ssot-2026.md`](../architecture/chat-auto-cv-flywheel-routing-ssot-2026.md)):

1. **Stage 0 (VUV v2 Compile Gate):** Runs zero-warning `vox check` and 35-check WebIR validation on `.vox` views at `0` LLM tokens.
2. **Stage 1 (`$0` Live-GUI DOM / Axe / RGBA Repair Digest):** Renders the live `crates/vox-gui/ui` route in headless Chromium and evaluates layout, WCAG contrast, overflow, overlap, and whitespace waste (`audits.ts` + `computeRgbaFrameCvMetrics`). On `#view=harness-health` (`HarnessHealthView.vox`), Pass 1 detects a wrapped toolbar (`4` clipped controls), `1` WCAG AA contrast violation, and `whitespaceWasteRatio = 0.354` (`> 0.300`), emitting a **`221`-token (`<= 250` budget) JSON `cv_digest`** (`cv_digest.rs`) at `$0` vision cost so Pass 2 converges to a `0.936` rubric score (`0.000` whitespace waste, `0` clipped controls, `0` AA violations).
3. **Stage 2 (`BLAKE3`-Cached `Visus` VLM & `<ChatCvFlywheelReceipt>`):** When `cv_mode` enables VLM inspection, routes through `BLAKE3`-cached `TaskCategory::Visus` (`oMLX` local VLM or cloud escalation) and mounts an inline **`<ChatCvFlywheelReceipt>`** with a non-squished `clip-path: inset(...)` Before/After wipe loupe (`+1 CV Pass`, `Promote Baseline`).

<div class="vox-showcase-grid">
  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/cv-flywheel-before-light-1280.webp" alt="Live #view=harness-health Pass 1 Before Stage-1 CV Repair: 4 clipped controls, 1 AA contrast violation, and 0.354 whitespace waste" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
      <span class="vox-showcase-badge">Pass 1 · Live #view=harness-health Defect</span>
      <h3 class="vox-showcase-title">Detected Toolbar Wrap, Clip &amp; Contrast Leak</h3>
      <p class="vox-showcase-desc">
        Live Vox Axis capture flagging <code>4</code> clipped controls, <code>1</code> WCAG AA contrast violation, and <code>whitespaceWasteRatio=0.354</code> (rubric score <code>0.832</code>) in a <code>221</code>-token Stage-1 JSON digest at <code>$0</code> vision cost.
      </p>
    </div>
  </div>

  <div class="vox-showcase-card">
    <img src="/assets/axis/hd/harness-health-light-1280.webp" alt="Live #view=harness-health Pass 2 After Stage-1 CV Repair: converged 0.936 rubric score with 0 clipped controls and 0 AA violations" width="1280" height="800" loading="lazy" decoding="async" />
    <div class="vox-showcase-body">
      <span class="vox-showcase-badge vox-showcase-badge--gold">Pass 2 · Converged Live GUI (0 Violations)</span>
      <h3 class="vox-showcase-title">Converged <code>HarnessHealthView.vox</code> Frame</h3>
      <p class="vox-showcase-desc">
        Pixel-registered live repair inside the identical shell (<code>0.936</code> rubric score, <code>0.000</code> whitespace waste, <code>0</code> clips, <code>0</code> AA violations); scrub Light &amp; Dark frames on the <a href="/#in-chat-visual-self-repair">frontpage wipe loupe</a>.
      </p>
    </div>
  </div>
</div>

## 8. Pure-Rust `MENS` Studio, 13-Spoke Firewall & Apple Silicon `oMLX` Serving

The **`mens`** (`MensTrainingView`) and **`models`** (`ModelsView.vox`) surfaces supervise local adapter training and low-latency loopback inference without Python training wrappers ([`how-to-train-mens-macos-metal.md`](how-to-train-mens-macos-metal.md)):

- **13-Spoke Training Firewall (`spoke-scope-policy.v1.yaml`):** `vox ci spoke-policy-guard` permits QLoRA training on `spoke:vox-lang`, `harness`, `spoke:vox-arch`, and `oratio` (plus experimental `ui-interop`) while blocking 8 deterministic emitters (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`), backed by **64-permutation Tabulation MinHash** AST dedup, **`W-BFD`** packed sequences, and **16-suite `HeldoutFirewall`** decontamination (`0` leaks).
- **Apple Silicon `oMLX` Export & Prefix-KV Speedup:** `export_candle_qlora_to_mlx` transposes Candle QLoRA factors (`Qwen3.5/3.8 0.8B–27B`) into byte-deterministic `mlx-lm` / `oMLX` `adapters.safetensors`, paired with `preflight_omlx_metal_residency` unified-memory mutual exclusion. Loopback `oMLX (:8000/v1)` reuses hybrid Gated-DeltaNet + full-attention prefix KV caches for a **`1.56×` p50 latency speedup (`-35.89%`)** with `100%` greedy parity (`12/12`), while `vox mens serve` enforces a passing `3×32` `collateral_damage_report.json` (`<= 5%` reasoning drop).

```bash
vox ci spoke-policy-guard
vox mens status
vox model list
```

## 9. `.vox` VUV v2 Self-Hosting & `BLAKE3` Live-GUI Auto-Tour Pipeline

Vox Axis dogfoods VUV v2 directly inside `crates/vox-gui/vox_src/` across 7 workbench decks (`ApprovalsView.vox`, `CommandCatalogForm.vox`, `GsdStudioView.vox`, `HarnessHealthView.vox`, `ModelsView.vox`, `PoliciesView.vox`, and `SkillsPluginsView.vox`) and keeps `voxlang.org` visually synchronized via [`voxlang-dynamic-gui-autotour-cv-pipeline-2026.md`](../architecture/voxlang-dynamic-gui-autotour-cv-pipeline-2026.md):

```bash
VOX_SECRETS_BACKEND=env_only cargo run -p vox-cli -- ci gui-vuv-sync --check
```

1. **`vox ci gui-vuv-sync --check`** verifies zero-warning typechecking, 35-check WebIR validation, byte-for-byte parity with `crates/vox-gui/ui/src/generated/vuv/*VuvDeck.tsx`, and live JSX host wiring.
2. **`BLAKE3` Tour & CV Manifest (`tour-manifest.v1.json` & `cv-before-after.v1.json`):** `frontpage-tour-capture.spec.ts` renders every tour slide and the `#view=harness-health` Pass-1/Pass-2 pair at `2880×1800` physical pixels (manifest `capture.dpr` of 2 with `--disable-partial-raster` and canvas `Image.decode()` waits), Sharp-encodes `1280w` and `2560w` Light & Dark `.webp` assets plus `axis_hero_tour.webp` (`<= 480 KiB`), and stamps per-asset `BLAKE3` digests checked in `.github/workflows/docs-deploy.yml`. Every shot is declared once in `tour-manifest.v1.json` `shots[]`; recapture one with `vox run scripts/docs/refresh-axis-tour.vox -- --only <shot-id>`.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-gui" -->
- **Crate:** `vox-gui` · **Layer:** `L5` · **Kind:** `binary` · **Manifest:** [`crates/vox-gui/Cargo.toml`](../../../crates/vox-gui/Cargo.toml) · **API:** [`vox-gui`](../api/vox-gui.generated.md)
- **Description:** Native Tauri GUI for Vox
<!-- openwiki:auto:end -->
