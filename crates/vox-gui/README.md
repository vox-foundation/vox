<!--
  README-SYNC-MAP (Satellite Maintainer Contract — vox-foundation/vox-axis):
  1. Separation of Concerns:
     - `vox-foundation/vox-axis` (this file) owns ONLY the Tauri 2 desktop operator workbench (`vox-gui`),
       all 33 `SURFACE_REGISTRY` views (7 self-hosted in `.vox` via VUV v2), `VRBS ROMA` 3D/2.5D simulator,
       `AQVAEDUCTUS` sluice cascade, Clutch 3-Stage CV receipts, Classical Roman Polychrome themes, and Local IPC / TOFU TLS transport.
     - Language syntax, compiler internals, and the 60-row status matrix live in `vox-foundation/vox/README.md`.
     - Public docs pipeline, BLAKE3 GUI auto-tour, `<VoxInsideCodex />`, and `/v1/eval` sandbox live in `vox-foundation/voxlang.org/README.md`.
  2. Mirror Parity:
     - Keep `vox-axis/README.md` and `vox/crates/vox-gui/README.md` byte-identical (`./scripts/sync-readme.sh`).
  3. Anti-Rot Rules:
     - Never hardcode machine-local paths (`/Users/...`); use `${VOX_ROOT:-../vox}`.
     - One paced animated `.webp` tour only (`axis_hero_tour.webp`, `6.5s–7.5s` per stop) — never embed secondary strobing animations.
     - Raster graphics (`.webp` / `.png`) only — never `.svg`.
-->
<div align="center">
  <img src="assets/diagrams/axis_hero_banner.webp" alt="Vox Axis: Native Tauri 2 Agent Workbench with Classical Roman Polychrome VRBS ROMA Blast-Radius Map, Multi-Pane Loquela Chat, $0 Stage-1 CV Self-Repair, and 7 .vox Self-Hosted Views" width="100%" />

  <p>
    <strong>Native Tauri 2 desktop workbench and spatial codebase simulator for the Vox ecosystem</strong><br />
    <em>33 catalog-generated views (<strong>7 compiled from <code>.vox</code> via VUV v2</strong>) · <code>VRBS ROMA</code> L0–L5 city · <code>AQVAEDUCTUS</code> verification sluices · Live Pass-1/Pass-2 CV wipe loupe · Local IPC &amp; TOFU SPKI-pinned TLS · 4 enforced WCAG themes</em>
  </p>

  <p>
    <sub>Led by <strong>Bertrand Reyna-Brainerd</strong> · Stewarded by the <strong>Vox Foundation</strong> (in formation) · Apache-2.0 · <strong>Pre-1.0 Research Prototype (<code>v0.6.0</code> Workspace)</strong></sub>
  </p>

  <p>
    <a href="https://voxlang.org/how-to/how-to-axis-workbench/"><strong>Workbench Guide</strong></a> &nbsp;·&nbsp;
    <a href="https://voxlang.org/#vox-axis-workbench"><strong>Interactive Live Tour</strong></a> &nbsp;·&nbsp;
    <a href="https://github.com/vox-foundation/vox"><strong>vox-foundation/vox (Compiler)</strong></a> &nbsp;·&nbsp;
    <a href="https://github.com/vox-foundation/voxlang.org"><strong>vox-foundation/voxlang.org (Docs)</strong></a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/status-research%20prototype-red?style=flat-square" alt="Status: research prototype" />&nbsp;
    <a href="https://github.com/vox-foundation/vox-axis/commits/main"><img src="https://img.shields.io/github/last-commit/vox-foundation/vox-axis?style=flat-square&label=updated" alt="Last Updated" /></a>&nbsp;
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-green?style=flat-square" alt="License" /></a>
  </p>
</div>

> [!WARNING]
> **Last reviewed: 2026-12-09 (`v11.4` / `0.6.0` workspace).** **Vox Axis** (`vox gui` / `vox axis`) is an active pre-1.0 research workbench across the `134`-crate Vox workspace (`1,444` catalog operations, `424` runtime MCP tools, `VoxDb v100`). All **33 views** derive from [`contracts/operations/catalog.v1.yaml`](https://github.com/vox-foundation/vox/blob/main/contracts/operations/catalog.v1.yaml) (`SURFACE_REGISTRY`), **7 surfaces compile directly from `crates/vox-gui/vox_src/*.vox`** (`vox ci gui-vuv-sync --check`), and `BLAKE3`-manifested Playwright captures (`tour-manifest.v1.json`) gate every surface on `axeViolations: 0` and `outerOverflowPx: 0`.

---

## Five-Stop Guided Workbench Tour (33.5s Loop · 6.5s–7.5s per Stop)

<div align="center">
  <img src="assets/tours/axis_hero_tour.webp" alt="Five-stop paced tour of Vox Axis (6.5s per stop): (1) 3D codebase blast-radius map and 1-click impacted tests, (2) Multi-pane agent chat and 4-gate verification pipeline, (3) Seven .vox self-hosted surfaces, (4) Non-modal Doc Dock beside 3-layer memory, and (5) Four enforced WCAG themes and offline/remote modes" width="95%" />
  <p>
    <em>Stops (<code>6.5s–7.5s</code> each): (01) <code>VRBS ROMA</code> &amp; Blast-Radius DAG · (02) Multi-Dock <code>Loquela</code> Chat &amp; <code>AQVAEDUCTUS</code> · (03) 7 <code>.vox</code>-Compiled VUV v2 Decks · (04) Non-Modal Doc Dock &amp; HippoRAG Memory · (05) 4 WCAG Themes &amp; Dual Transport.</em>
  </p>
</div>

---

## Why Axis Exists

Terminal transcripts hide four failure modes when supervising parallel coding agents, a 3-layer RAG store, and local QLoRA training:

1. **Indirect prompt poisoning.** Plain logs blur compiler-checked docs (`SystemVerified`) with raw web scrapes (`Untrusted`)[^1].
2. **File-lock collisions & unverified claims.** Parallel agents overwrite shared files or claim tests passed unless SQLite hopper TTL leases (`ADR-025`) and `BLAKE3/HMAC` execution receipts (`ADR-029`) are visible live[^2].
3. **Visual regressions shipped blind.** Agents editing `.vox`/`.tsx`/`.svelte` introduce wrapped toolbars or contrast leaks unless an in-chat CV loop (`<ChatCvFlywheelReceipt>`) catches and repairs them before merge.
4. **Spatial blindness across 6 crate layers.** A flat folder tree hides `L0`–`L5` dependency fan-in and blast radius across `134` Rust crates and `8` skill packages[^3].

---

## Architecture Schematics

### 1. Single Bundle, Dual Transport (`transport.ts`)

<div align="center">
  <img src="assets/diagrams/axis_dual_mode_architecture.webp" alt="One Workbench UI across Offline Local Tauri 2 IPC (Local QLoRA to Apple oMLX, VoxDb v100 SQLite KB, Clavis OS Keyring) or SHA-256 Key-Pinned Remote TLS" width="92%" />
</div>

### 2. Five Domains, 33 Catalog Surfaces & 7 `.vox` Self-Hosted VUV v2 Decks

<div align="center">
  <img src="assets/diagrams/axis_five_lanes_diagram.webp" alt="All 33 Vox Axis views across Operate (12), Develop (8), Knowledge (6), Compute (4), and System (3), highlighting the 7 .vox views plus Auto UI Visual Repair and the 4-Speed Cost Dial" width="92%" />
</div>

### 3. Orthogonal Trust Pipelines: Epistemic Quarantine vs. Signed Code/UI Sluices

<div align="center">
  <img src="assets/diagrams/axis_trust_tiers_diagram.webp" alt="Two Trust Pipelines: Pipeline A (4-Tier RAG Prompt-Injection Quarantine) and Pipeline B (4-Gate Code Verification and BLAKE3/HMAC Signed Tool Receipts)" width="92%" />
</div>

---

## Flagship Mechanics

| Surface | Real Playwright Capture (`1440×900`) | What It Does Under the Hood |
|:---|:---|:---|
| **`VRBS ROMA` Metropolis & `Imperium` Blast-Radius Inspector** (`gamify`) | <img src="../../docs/src/assets/axis/hd/urbs-civilization-light-2560.webp" alt="VRBS ROMA 3D/2.5D Metropolis" width="420" /><br/><img src="../../docs/src/assets/axis/hd/urbs-imperium-inspector-light-2560.webp" alt="Imperium Blast-Radius Inspector" width="420" /> | `workspace_town.rs` computes Kahn layers (`L0`–`L5`) and Tarjan SCCs across polyglot workspaces[^3][^4]. Dirty crates inflate (`1.0×–3.2×`); clicking any monument opens `ImperiumInspector.tsx` with upstream/downstream edges, `+LoC / -LoC` slabs, and 1-click `[TEST IMPACTED]` dispatch. |
| **Multi-Dock `Loquela` Chat, Clutch CV Loupe & `AQVAEDUCTUS`** (`chat`, `harness`) | <img src="../../docs/src/assets/axis/hd/chat-multidock-light-2560.webp" alt="Multi-Dock Chat Workbench" width="420" /><br/><img src="../../docs/src/assets/axis/hd/harness-light-2560.webp" alt="Aqueduct Hydraulic Verification Cascade" width="420" /> | Tiles `FOCUS`, `SPLIT CODE`, `MULTI-AGENT`, and `TACTICAL MAP ⌘M` above a single-row `Loquela` bar (`Alt+1..4`)[^6]. UI edits emit `$0` `<= 250`-token Stage-1 DOM/Axe digests and inline `<ChatCvFlywheelReceipt>` Before/After `clip-path` wipe loupes (`+1 CV Pass`, `Promote Baseline`). |
| **Classical Roman Polychrome & 4 Enforced WCAG Themes** (`arcane`, `slate`, `travertine`, `high-contrast`) | <img src="../../docs/src/assets/axis/hd/theme-light-2560.webp" alt="Imperial Carrara White and Gold" width="420" /><br/><img src="../../docs/src/assets/axis/hd/theme-dark-2560.webp" alt="Obsidian Basalt and Slate Dark Theme" width="420" /><br/><img src="../../docs/src/assets/axis/hd/theme-travertine-2560.webp" alt="Travertine Daylight, warm stone light theme" width="420" /><br/><img src="../../docs/src/assets/axis/hd/theme-high-contrast-2560.webp" alt="High Contrast Obsidian and Gold, WCAG AAA dark theme" width="420" /> | Self-hosted `Cinzel` & `EB Garamond` display typography paired with Imperial Carrara (`#FAF6EE` / `#7D5F20` AA brass) and Obsidian Basalt (`#0C0E10` / `#E2BE5B`). `vox-code-audit` detector `vox/ui/theme-contract-drift` rejects raw hex colors across all 22 CSS variables (`>= 4.5:1` contrast). |

---

## Visual Reference: All 33 `SURFACE_REGISTRY` Views

### Shell Chrome (`⌘K` Omnibar & Collapsible Rail)

| Chrome Element | Capture | Role |
|:---|:---|:---|
| **`⌘K` Capability Palette** | Visible in every capture below (left rail and `⌘K` search field) | Hybrid Tantivy BM25 + RRF search across all `1,444` CLI/MCP operations and 33 GUI views with mutating-command confirmation gates. |
| **Grouped Sidebar & Compact Rail** | Visible in every capture below (left rail and `⌘K` search field) | Collapses between 5-domain navigation and full-canvas rail while pinning `ENGINE`, `SPEND`, `MESH`, `ROUTING`, `NEEDS YOU`, and `RESEARCH`. |

### Domain I: Operate (12 Views — Swarm, Multi-Dock Chat & Governance)

| # | `viewKey` & Title | Real Capture | Role & Mechanism | CLI / Backing Crate |
|:---|:---|:---|:---|:---|
| **1** | `dashboard` · **Mission Control** | <img src="../../docs/src/assets/axis/hd/dashboard-light-2560.webp" alt="Dashboard" width="310" /> | 4 sparkline KPIs (`Agents`, `Queue`, `Spend`, `Mesh`), embedded `VRBS ROMA` map, and live telemetry alerts. | `vox status` · `vox-orchestrator-d` |
| **2** | `chat` · **Chat (`Loquela` + CV)** | <img src="../../docs/src/assets/axis/hd/chat-multidock-light-2560.webp" alt="Chat" width="310" /> | Single-row posture controls, 3-breakpoint KV caching, `<ChatCvFlywheelReceipt>` Before/After wipe loupe, `BLAKE3/HMAC` tool receipts, and auto `oMLX (:8000)` probe. | `vox chat` · `vox_actor_runtime::llm` |
| **3** | `tasks` · **Hopper Queue** | <img src="../../docs/src/assets/axis/hd/tasks-light-2560.webp" alt="Tasks" width="310" /> | Priority ordering (`Urgent`/`Normal`/`Background`) and per-file TTL `resource_id` lease ownership ([ADR-025](https://voxlang.org/adr/025-multi-agent-lock-coherence/)). | `vox plan` · `vox-orchestrator-queue` |
| **4** | `sub-agents` · **Sub-Agents Tree** | <img src="../../docs/src/assets/axis/hd/sub-agents-light-2560.webp" alt="Sub-Agents" width="310" /> | Parent→child supervision tree with `#seq` + `traceparent` `CausalSwarmStamp`, workspace mode (`inherit`/`branch`/`share`), and kill switches. | `vox-orchestrator` |
| **5** | `flow` · **Durable Workflows** | <img src="../../docs/src/assets/axis/hd/flow-light-2560.webp" alt="Flow" width="310" /> | Event-sourced `.vox` `workflow`/`activity` replay journals, ordinals, and signal/timer parking ([ADR-019](https://voxlang.org/adr/019-durable-workflow-journal-contract-v1/)). | `vox workflow` · `vox-workflow-runtime` |
| **6** | `mesh` · **Populi Mesh** | <img src="../../docs/src/assets/axis/hd/mesh-light-2560.webp" alt="Mesh" width="310" /> | Iroh QUIC peer topology ([ADR-047](https://voxlang.org/adr/047-iroh-transport/)), EndpointId allowlists, and worker quotas. | `vox populi` · `vox-mesh-transport` |
| **7** | `runs` · **Execution Ledger** | <img src="../../docs/src/assets/axis/hd/runs-light-2560.webp" alt="Runs" width="310" /> | Episode, script, and workflow history with duration, token cost, exit code, and commit SHA. | `vox-db` (`v100`) |
| **8** | `needs-you` · **Attention Gate** | <img src="../../docs/src/assets/axis/hd/needs-you-light-2560.webp" alt="Needs You" width="310" /> | Expected-information-gain interruption filter (`attention_policy.rs`)[^2] paired with the Live Execution DAG. | `vox attention` |
| **9** | `approvals` · **Approvals** *( `.vox` VUV )* | <img src="../../docs/src/assets/axis/hd/approvals-light-2560.webp" alt="Approvals" width="310" /> | HITL sign-off queue with inline diff preview; header/KPI deck compiled from `vox_src/ApprovalsView.vox`. | `vox policy` · `ApprovalsVuvDeck` |
| **10** | `policies` · **Safety Policies** *( `.vox` VUV )* | <img src="../../docs/src/assets/axis/hd/policies-light-2560.webp" alt="Policies" width="310" /> | Terminal allowlists, scaling caps, and 13-spoke `spoke-scope-policy` status (8 deterministic spokes blocked); compiled from `vox_src/PoliciesView.vox`. | `vox shell check` · `PoliciesVuvDeck` |
| **11** | `mercatus` · **Token & Cost Market** | <img src="../../docs/src/assets/axis/hd/mercatus-light-2560.webp" alt="Mercatus" width="310" /> | Real-time provider spend (`1 BU = $0.001`), 3-breakpoint KV cache thrift, and local `oMLX`/MENS savings. | `vox model costs` |
| **12** | `gsd` · **GSD Phase Studio** *( `.vox` VUV )* | <img src="../../docs/src/assets/axis/hd/gsd-light-2560.webp" alt="GSD Roadmap and Phase Studio" width="310" /> | Milestone roadmaps, wave dispatch, and Arca CAS planning artifacts; VUV deck compiled from `vox_src/GsdStudioView.vox`. | `vox plan` · `GsdStudioVuvDeck` |

### Domain II: Develop (8 Views — `AQVAEDUCTUS`, PTY Console & Audits)

| # | `viewKey` & Title | Real Capture | Role & Mechanism | CLI / Backing Crate |
|:---|:---|:---|:---|:---|
| **13** | `console` · **Roman Scriptorium PTY** | <img src="../../docs/src/assets/axis/hd/console-light-2560.webp" alt="Console" width="310" /> | Persistent 5-shell (`zsh`/`bash`/`fish`/`pwsh`/`nu`) `OSC 633` WebGL2 PTY (`0.0061 ms` p50, `!nu` JSON pipelines, persistent `VoxReplSession`). | `vox term` · `vox-terminal-core` |
| **14** | `catalog` · **Capability Catalog** *( `.vox` VUV )* | <img src="../../docs/src/assets/axis/hd/catalog-light-2560.webp" alt="Catalog" width="310" /> | Schema-generated parameter forms for all `1,444` cataloged operations; compiled from `vox_src/CommandCatalogForm.vox`. | `vox commands` · `CommandCatalogVuvDeck` |
| **15** | `skills` · **Agent Skills** *( `.vox` VUV )* | <img src="../../docs/src/assets/axis/hd/skills-light-2560.webp" alt="Skills" width="310" /> | Searches [agentskills.io](https://agentskills.io/specification) `SKILL.md` roots + `8` runtime skill packages via `vox-search`; compiled from `vox_src/SkillsPluginsView.vox`. | `vox skill` · `SkillsPluginsVuvDeck` |
| **16** | `harness` · **`AQVAEDUCTUS` Cascade** | <img src="../../docs/src/assets/axis/hd/harness-light-2560.webp" alt="Harness" width="310" /> | 3-tier routing sluices flowing through `AST Parse` → `Typecheck/VUV` → `TOESTUB` → `Test Suite` + Parallel Braid. | `vox harness eval` |
| **17** | `harness-health` · **Audit Health** *( `.vox` VUV )* | <img src="../../docs/src/assets/axis/hd/harness-health-light-2560.webp" alt="Harness Health" width="310" /> | Aggregates `vox audit {code, arch, retirement, effort}` inside BentoCards (canonical Pass-1/Pass-2 CV repair surface); compiled from `vox_src/HarnessHealthView.vox`. | `vox audit` · `HarnessHealthVuvDeck` |
| **18** | `repository` · **4-Repo Federation** | <img src="../../docs/src/assets/axis/hd/repository-light-2560.webp" alt="Repository" width="310" /> | Verifies `.vox/repositories.yaml`, `56` shared `BLAKE3` contracts, and 7-language federated symbol-graph health (`404` nodes). | `vox repo` · `vox-repository` |
| **19** | `browser` · **App Preview & DOM** | <img src="../../docs/src/assets/axis/hd/browser-light-2560.webp" alt="Browser" width="310" /> | Responsive viewport preview and DOM/console inspector for `.vox` React 19 & Svelte 5 apps (`vox dev`). | `vox dev` · `vox-codegen` |
| **20** | `coderabbit` · **Semantic Diff Review** | <img src="../../docs/src/assets/axis/hd/coderabbit-light-2560.webp" alt="CodeRabbit" width="310" /> | Pre-merge diff audit grouped by semantic domain and severity (`coderabbit-semantic-groups.v1.yaml`). | `vox review` · `vox-code-audit` |

### Domain III: Knowledge & Socrates Gate (6 Views — HippoRAG KB & Scientia)

| # | `viewKey` & Title | Real Capture | Role & Mechanism | CLI / Backing Crate |
|:---|:---|:---|:---|:---|
| **21** | `vox-search` · **Search Index Health** | <img src="../../docs/src/assets/axis/hd/vox-search-light-2560.webp" alt="Search Index" width="310" /> | Tantivy 0.22 BM25 + vector + HippoRAG PageRank & Leiden shard diagnostics, 4 fail-closed trust tiers, and W3C SKOS facets. | `vox kb search` · `vox-search` |
| **22** | `memory` · **3-Layer Federated Memory** | <img src="../../docs/src/assets/axis/hd/memory-light-2560.webp" alt="Memory" width="310" /> | Queries `Repo-Local`, `Global Library`, and `Vox Baseline` shards with provenance badges and 1-click `Open` to Doc Dock. | `vox memory` · `vox-db` |
| **23** | `activity` · **Discovery Chronicle** | <img src="../../docs/src/assets/axis/hd/discovery-light-2560.webp" alt="Activity" width="310" /> | Passive auto-sync feed triaging incoming research signals before promoting to full investigations. | `vox scientia scout` |
| **24** | `research` · **Deep Research & Socrates** | <img src="../../docs/src/assets/axis/hd/research-light-2560.webp" alt="Research" width="310" /> | Live KB Preflight, multi-source scholarly search, 3-tier Socrates NLI stepper, and `+1 Wave` steering. | `vox research` · `vox-scientia` |
| **25** | `scientia` · **Findings Ledger** | <img src="../../docs/src/assets/axis/hd/scientia-light-2560.webp" alt="Scientia" width="310" /> | Verifiable vs. abstained claim ledger (`kb_findings`), Anti-Ouroboros taint badges, and Nanopublication Trusty URIs. | `vox scientia` · `vox-scientia-core` |
| **26** | `publications` · **7-Stage `arXiv` Studio** | <img src="../../docs/src/assets/axis/hd/publications-light-2560.webp" alt="Publications" width="310" /> | Drives manuscripts through DOI/ORCID metadata and `SHA3-256` `ApprovalToken` gates to zero-stub LaTeX `.tar.gz` bundles. | `vox scientia publication-preflight` |

### Domain IV: Compute / MENS (4 Views — Pure-Rust QLoRA, `oMLX` & Routing)

| # | `viewKey` & Title | Real Capture | Role & Mechanism | CLI / Backing Crate |
|:---|:---|:---|:---|:---|
| **27** | `mens` · **MENS Corpus & QLoRA Studio** | <img src="../../docs/src/assets/axis/hd/mens-light-2560.webp" alt="MENS Studio" width="310" /> | Pure-Rust Candle QLoRA (`Qwen3.5/3.8 0.8B–27B`, `W-BFD` packing, 64-perm MinHash AST dedup, 16-suite `HeldoutFirewall`), `oMLX` LoRA export (`mlx_export`), and paired McNemar (`α = 0.05`) gates. | `vox mens` · `vox-populi` |
| **28** | `models` · **Models Router** *( `.vox` VUV )* | <img src="../../docs/src/assets/axis/hd/models-light-2560.webp" alt="Models" width="310" /> | Live OpenRouter + local `oMLX (:8000)` scoreboard (`1.56×` prefix-KV speedup) and `eval-compare` rankings; compiled from `vox_src/ModelsView.vox`. | `vox model` · `ModelsVuvDeck` |
| **29** | `populi` · **Compute Nodes** | <img src="../../docs/src/assets/axis/hd/populi-light-2560.webp" alt="Populi" width="310" /> | Apple Silicon Metal (`preflight_omlx_metal_residency` unified-memory guard) and CUDA VRAM telemetry + backend selector. | `vox populi` |
| **30** | `oratio` · **Oratio (Speech-to-Code)** | <img src="../../docs/src/assets/axis/hd/oratio-light-2560.webp" alt="Oratio" width="310" /> | Grammar-aware speech capture (`vox-tauri-stt`), filler stripping, and spoken-operator lowering (`Research`). | `vox speech` · `vox-speech` |

### Domain V: System & `VRBS ROMA` (3 Views — Clavis, Doctor & Simulator)

| # | `viewKey` & Title | Real Capture | Role & Mechanism | CLI / Backing Crate |
|:---|:---|:---|:---|:---|
| **31** | `settings` · **Clavis, Accounts & Themes** | <img src="../../docs/src/assets/axis/hd/theme-light-2560.webp" alt="Settings" width="310" /> | Manages multi-account `Clavis` secrets + PKCE OAuth, Local IPC vs. TOFU SPKI TLS pins, budget caps, and the 4 WCAG theme profiles (`22/22 Verified`). | `vox secrets` · `vox config` |
| **32** | `explorer` · **System Explorer (`doctor`)** | <img src="../../docs/src/assets/axis/hd/explorer-light-2560.webp" alt="Explorer" width="310" /> | Toolchain, `vox-build-queue` broker, `VoxDb v100` baseline, and secret-parity diagnostic probes. | `vox doctor` |
| **33** | `gamify` · **`VRBS ROMA` & Ludus Arena** | <img src="../../docs/src/assets/axis/hd/urbs-civilization-light-2560.webp" alt="VRBS ROMA" width="310" /> | Living Polychrome Rome codebase metropolis, 7-tier `Forma Urbis` radar, hydraulic river, and `Ed25519`-signed leaderboards. | `vox ludus` · `vox-gamify` |

---

## Tradeoffs & Status

| Design Choice | Cost / Constraint |
|:---|:---|
| **33-view catalog surface + 7 `.vox` VUV hybrid decks** | High capability density (navigated via `⌘K` Omnibar); editing `vox_src/*.vox` requires running `vox ci gui-vuv-sync --write`. |
| **Tauri 2 native WebView shell** | Linux builds require `libwebkit2gtk-4.1-dev`, so `vox-gui` stays opt-in (`--features gui`) for headless Cargo builds. |
| **Strict 22-token CSS contract + TOFU SPKI TLS** | Hardcoded hex colors fail `vox audit code`; rotating a remote daemon TLS cert requires re-pinning its SPKI hash in `Settings`. |

| Subsystem | State | Checked | Verification Evidence |
|:---|:---|:---|:---|
| **Shell, `⌘K` Omnibar, 4 WCAG Themes & `VRBS ROMA`** | Working | 2026-12-09 | `themeContract.test.ts` + `BLAKE3`-manifested Playwright tour & CV captures (`0` Axe/overflow/overlap/emoji violations). |
| **7 `.vox` VUV v2 Self-Hosted Decks (`gui-vuv-sync`)** | Working | 2026-12-09 | `vox ci gui-vuv-sync --check` (`7/7` zero-warning `.vox` → TSX parity) + `v11_axis_self_host_mutation_test` (`2/2`). |
| **Multi-Dock `Loquela` Chat & `<ChatCvFlywheelReceipt>`** | Prototype | 2026-12-09 | Base64 data-URI XSS guard, `clip-path` wipe loupe on seeded `#view=harness-health` Pass-1/Pass-2 frames, `+1 CV Pass`/`Promote Baseline`, and `.no_proxy()` `oMLX` loopback probe. |
| **Dual Transport (`Local IPC` / `Remote TOFU TLS`) & MENS Studio** | Prototype | 2026-12-09 | `SubmitTaskInput` full knob parity (`144/144` matrix) + multi-account `Clavis` session store; `oratio` speech dictation remains `Research`. |

---

## Running & Refreshing Captures

```bash
# 1. Verify .vox -> TSX VUV v2 parity, TypeScript types, and Vitest suites
VOX_ROOT="${VOX_ROOT:-../vox}"
VOX_SECRETS_BACKEND=env_only cargo run --manifest-path "$VOX_ROOT/Cargo.toml" -p vox-cli -- ci gui-vuv-sync --check
pnpm --dir crates/vox-gui/ui exec tsc --noEmit
pnpm --dir crates/vox-gui/ui test

# 2. Run the VUV CV Flywheel or refresh BLAKE3-verified voxlang.org auto-tour captures
pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/v110-vox-axis-vuv-flywheel.spec.ts --project=chromium
VOX_TOUR_CAPTURE=1 pnpm --dir crates/vox-gui/ui exec playwright test e2e/review/frontpage-tour-capture.spec.ts --project=chromium

# 3. Launch native Tauri 2 desktop workbench
cargo run --manifest-path "$VOX_ROOT/Cargo.toml" -p vox-cli --features gui -- gui
```

---

## Prior Art & References

[^1]: **Visual Quarantine for Indirect Prompt Injection:** Kai Greshake et al., *"Not What You've Signed Up For: Compromising Real-World LLM-Integrated Applications with Indirect Prompt Injection"* ([arXiv:2302.12173](https://arxiv.org/abs/2302.12173), 2023).
[^2]: **Mixed-Initiative Attention Gating & Signed Receipts:** Eric Horvitz (*ACM CHI* 1999), paired with SQLite hopper locks ([ADR-025](https://voxlang.org/adr/025-multi-agent-lock-coherence/)) and `BLAKE3/HMAC` receipts ([ADR-029](https://voxlang.org/adr/029-formal-intent/)).
[^3]: **3D Software City (`VRBS ROMA`):** Richard Wettel & Michele Lanza (*CodeCity*, *IEEE VISSOFT* 2007), Arthur B. Kahn (*CACM* 1962), Robert Tarjan (*SIAM J. Comput.* 1972), and *Caesar III* (1998).
[^4]: **Roman Cartography:** Severan *Forma Urbis Romae* (c. 203–211 CE) and Vitruvius, *De Architectura*.
[^5]: **TOFU & SPKI Pinning (`Remote Mode`):** Dan Wendlandt, David G. Andersen, & Adrian Perrig (*Perspectives*, *USENIX ATC* 2008) and RFC 7469 SPKI SHA-256 fingerprinting.
[^6]: **Harness Posture Bars & WCAG 2.1 Tokens:** Adapts UI patterns from [`pingdotgg/t3code`](https://github.com/pingdotgg/t3code) and [`vibheksoni/t3router`](https://github.com/vibheksoni/t3router) under [W3C WCAG 2.1](https://www.w3.org/TR/WCAG21/).
