<!--
  README-SYNC-MAP (Satellite Maintainer Contract — vox-foundation/vox-axis):
  1. Separation of Concerns:
     - `vox-foundation/vox-axis` (this file) owns ONLY the Tauri 2 desktop operator workbench (`vox-gui`),
       all 33 `SURFACE_REGISTRY` views (7 self-hosted in `.vox` via VUV v2), `VRBS ROMA` 3D/2.5D simulator,
       `AQVAEDUCTUS` sluice cascade, Clutch 3-Stage CV receipts, 4 WCAG themes, and Local IPC / TOFU TLS transport.
     - Language syntax, compiler internals, and the 60-row status matrix live in `vox-foundation/vox/README.md`.
     - Public docs pipeline, dynamic GUI auto-tour, and `/v1/eval` sandbox live in `vox-foundation/voxlang.org/README.md`.
  2. Mirror Parity:
     - Keep `vox-axis/README.md` and `vox/crates/vox-gui/README.md` byte-identical (`./scripts/sync-readme.sh`).
  3. Anti-Rot Rules:
     - Never hardcode machine-local paths (`/Users/...`); use `${VOX_ROOT:-../vox}`.
     - One paced animated `.webp` tour only (`axis_hero_tour.webp`, `6.5s–7.5s` per stop) — never embed secondary strobing animations.
     - Raster graphics (`.webp` / `.png`) only — never `.svg`.
-->
<div align="center">
  <img src="assets/diagrams/axis_hero_banner.webp" alt="Vox Axis — Native Tauri 2 Agent Workbench: 3D Codebase Blast-Radius Map, Multi-Pane Agent Chat with 4-Speed Cost Dial and $0 Auto UI Self-Fix, and .vox Self-Hosted Views" width="100%" />

  <p>
    <strong>Native Tauri 2 desktop workbench and spatial codebase simulator for the Vox ecosystem</strong><br />
    <em>33 catalog-generated views (<strong>7 compiled from <code>.vox</code> via VUV v2</strong>) · <code>VRBS ROMA</code> L0–L5 city · <code>AQVAEDUCTUS</code> verification sluices · In-chat CV wipe loupe · Local IPC &amp; TOFU SPKI-pinned TLS · 4 enforced WCAG themes</em>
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
> **Last reviewed: 2026-12-08 (`v11.0` / `0.6.0` workspace).** **Vox Axis** (`vox gui` / `vox axis`) is an active pre-1.0 research workbench. All **33 views** derive from [`contracts/operations/catalog.v1.yaml`](https://github.com/vox-foundation/vox/blob/main/contracts/operations/catalog.v1.yaml) (`SURFACE_REGISTRY`), **7 surfaces compile directly from `crates/vox-gui/vox_src/*.vox`** (`vox ci gui-vuv-sync --check`), and every surface passes Playwright Axe + CV gates (`48/48` `v110-vox-axis-vuv` captures passing, `meanVlmOverallScore = 0.9566`, `axeViolations: 0`).

---

## Five-Stop Guided Workbench Tour (33.5s Loop · 6.5s–7.5s per Stop)

<div align="center">
  <img src="assets/tours/axis_hero_tour.webp" alt="Five-stop paced tour of Vox Axis (6.5s per stop): (1) 3D codebase blast-radius map and 1-click impacted tests, (2) Multi-pane agent chat and 4-gate verification pipeline, (3) Seven .vox self-hosted surfaces, (4) Non-modal Doc Dock beside 3-layer memory, and (5) Four enforced WCAG themes and offline/remote modes" width="95%" />
  <p>
    <em>Stops (`6.5s–7.5s` each): (01) <code>VRBS ROMA</code> &amp; Blast-Radius DAG · (02) Multi-Dock <code>Loquela</code> Chat &amp; <code>AQVAEDUCTUS</code> · (03) 7 <code>.vox</code>-Compiled VUV v2 Decks · (04) Non-Modal Doc Dock &amp; HippoRAG Memory · (05) 4 WCAG Themes &amp; Dual Transport.</em>
  </p>
</div>

---

## Why Axis Exists

Terminal transcripts hide four failure modes when supervising parallel coding agents, a local RAG store, and QLoRA training:

1. **Indirect prompt poisoning.** Plain logs blur compiler-checked docs (`SystemVerified`) with raw web scrapes (`Untrusted`)[^1].
2. **File-lock collisions & unverified claims.** Parallel agents overwrite shared files or claim tests passed unless SQLite hopper locks (`ADR-025`) and `BLAKE3/HMAC` receipts (`ADR-029`) are visible live[^2].
3. **Visual regressions shipped blind.** Agents editing `.vox`/`.tsx`/`.svelte` introduce wrapped toolbars or contrast leaks unless an in-chat CV loop (`<ChatCvFlywheelReceipt>`) catches and repairs them before merge.
4. **Spatial blindness across 6 crate layers.** A flat folder tree hides `L0`–`L5` dependency fan-in and blast radius[^3].

---

## Architecture Schematics

### 1. Single Bundle, Dual Transport (`transport.ts`)

<div align="center">
  <img src="assets/diagrams/axis_dual_mode_architecture.webp" alt="One Workbench UI across Offline Local Tauri 2 IPC (Local QLoRA to Apple MLX, SQLite KB, OS Keyring) or SHA-256 Key-Pinned Remote TLS" width="92%" />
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
| **`VRBS ROMA` Metropolis & `Imperium` Blast-Radius Inspector** (`gamify`) | <img src="assets/screens/urbs-civilization.png" alt="VRBS ROMA 3D/2.5D Metropolis" width="420" /><br/><img src="assets/screens/urbs-imperium-inspector.png" alt="Imperium Blast-Radius Inspector" width="420" /> | `workspace_town.rs` computes Kahn layers (`L0`–`L5`) and Tarjan SCCs[^3][^4]. Dirty crates inflate (`1.0×–3.2×`); clicking any monument opens `ImperiumInspector.tsx` with upstream/downstream edges, `+LoC / -LoC` slabs, and 1-click `[TEST IMPACTED]` dispatch. |
| **Multi-Dock `Loquela` Chat, Clutch CV Loupe & `AQVAEDUCTUS`** (`chat`, `harness`) | <img src="assets/screens/chat-multidock.png" alt="Multi-Dock Chat Workbench" width="420" /><br/><img src="assets/screens/harness.png" alt="Aqueduct Hydraulic Verification Cascade" width="420" /> | Tiles `FOCUS`, `SPLIT CODE`, `MULTI-AGENT`, and `TACTICAL MAP ⌘M` above a single-row `Loquela` bar (`Alt+1..4`)[^6]. UI edits emit `$0` `<= 250`-token Stage-1 DOM/Axe digests and inline `<ChatCvFlywheelReceipt>` Before/After `clip-path` wipe loupes (`+1 CV Pass`, `Promote Baseline`). |
| **4 Enforced WCAG Themes** (`arcane`, `slate`, `glacier`, `high-contrast`) | <img src="assets/screens/theme-arcane.png" alt="Imperial Carrara White and Gold" width="420" /><br/><img src="assets/screens/theme-slate.png" alt="Minimalist Slate Dark Theme" width="420" /> | `vox-code-audit` detector `vox/ui/theme-contract-drift` rejects raw hex colors and unapproved fonts as `Severity::Error` across all 22 Style-Dictionary CSS variables (`>= 4.5:1` contrast). Also ships [`theme-glacier.png`](assets/screens/theme-glacier.png) and WCAG AAA [`theme-high-contrast.png`](assets/screens/theme-high-contrast.png). |

---

## Visual Reference: All 33 `SURFACE_REGISTRY` Views

### Shell Chrome (`⌘K` Omnibar & Collapsible Rail)

| Chrome Element | Capture | Role |
|:---|:---|:---|
| **`⌘K` Capability Palette** | <img src="assets/screens/_command-palette.png" alt="Command+K Palette" width="320" /> | Hybrid Tantivy BM25 + RRF search across all CLI, MCP, and 33 GUI views with mutating-command confirmation gates. |
| **Grouped Sidebar & Compact Rail** | <img src="assets/screens/_sidebar-wide.png" alt="Wide Sidebar" width="320" /> | Collapses between 5-domain navigation and full-canvas rail while pinning `ENGINE`, `SPEND`, `MESH`, `ROUTING`, `NEEDS YOU`, and `RESEARCH`. |

### Domain I: Operate (12 Views — Swarm, Multi-Dock Chat & Governance)

| # | `viewKey` & Title | Real Capture | Role & Mechanism | CLI / Backing Crate |
|:---|:---|:---|:---|:---|
| **1** | `dashboard` · **Mission Control** | <img src="assets/screens/dashboard.png" alt="Dashboard" width="310" /> | 4 sparkline KPIs (`Agents`, `Queue`, `Spend`, `Mesh`), embedded `VRBS ROMA` map, and live telemetry alerts. | `vox status` · `vox-orchestrator-d` |
| **2** | `chat` · **Chat (`Loquela` + CV)** | <img src="assets/screens/chat.png" alt="Chat" width="310" /> | Single-row posture controls, BPE compaction receipts, `<ChatCvFlywheelReceipt>` Before/After wipe loupe, HMAC tool receipts, and auto `oMLX (:8000)` probe. | `vox chat` · `vox_actor_runtime::llm` |
| **3** | `tasks` · **Hopper Queue** | <img src="assets/screens/tasks.png" alt="Tasks" width="310" /> | Priority ordering (`Urgent`/`Normal`/`Background`) and per-file `resource_id` lock ownership ([ADR-025](https://voxlang.org/adr/025-multi-agent-lock-coherence/)). | `vox plan` · `vox_orchestrator::hopper` |
| **4** | `sub-agents` · **Sub-Agents Tree** | <img src="assets/screens/sub-agents.png" alt="Sub-Agents" width="310" /> | Parent→child supervision tree with workspace mode (`inherit`/`branch`/`share`), turn state, and kill switches. | `vox-orchestrator` |
| **5** | `flow` · **Durable Workflows** | <img src="assets/screens/flow.png" alt="Flow" width="310" /> | Event-sourced `.vox` `workflow`/`activity` replay journals, ordinals, and signal/timer parking ([ADR-019](https://voxlang.org/adr/019-durable-workflow-journal-contract-v1/)). | `vox workflow` · `vox-workflow-runtime` |
| **6** | `mesh` · **Populi Mesh** | <img src="assets/screens/mesh.png" alt="Mesh" width="310" /> | Iroh QUIC peer topology ([ADR-047](https://voxlang.org/adr/047-iroh-transport/)), ALPN status, and worker quotas. | `vox populi` · `vox-plugin-populi-mesh` |
| **7** | `runs` · **Execution Ledger** | <img src="assets/screens/runs.png" alt="Runs" width="310" /> | Episode, script, and workflow history with duration, token cost, exit code, and commit SHA. | `vox-db` (`v100`) |
| **8** | `needs-you` · **Attention Gate** | <img src="assets/screens/needs-you.png" alt="Needs You" width="310" /> | Expected-information-gain interruption filter (`attention_policy.rs`)[^2] paired with the Live Execution DAG. | `vox attention` |
| **9** | `approvals` · **Approvals** *( `.vox` VUV )* | <img src="assets/screens/approvals.png" alt="Approvals" width="310" /> | HITL sign-off queue with inline diff preview; header/KPI deck compiled from `vox_src/ApprovalsView.vox`. | `vox policy` · `ApprovalsVuvDeck` |
| **10** | `policies` · **Safety Policies** *( `.vox` VUV )* | <img src="assets/screens/policies.png" alt="Policies" width="310" /> | Terminal allowlists, scaling caps, and Socrates thresholds; VUV deck compiled from `vox_src/PoliciesView.vox`. | `vox shell check` · `PoliciesVuvDeck` |
| **11** | `mercatus` · **Token & Cost Market** | <img src="assets/screens/mercatus.png" alt="Mercatus" width="310" /> | Real-time provider spend (`1 BU = $0.001`), cache-hit thrift, and local `oMLX`/MENS savings. | `vox model costs` |
| **12** | `gsd` · **GSD Phase Studio** *( `.vox` VUV )* | <img src="assets/screens/gsd.png" alt="GSD Roadmap and Phase Studio" width="310" /> | Milestone roadmaps, wave dispatch, and Arca CAS planning artifacts; VUV deck compiled from `vox_src/GsdStudioView.vox`. | `vox plan` · `GsdStudioVuvDeck` |

### Domain II: Develop (8 Views — `AQVAEDUCTUS`, PTY Console & Audits)

| # | `viewKey` & Title | Real Capture | Role & Mechanism | CLI / Backing Crate |
|:---|:---|:---|:---|:---|
| **13** | `console` · **Daemon PTY Console** | <img src="assets/screens/console.png" alt="Console" width="310" /> | Persistent 5-shell (`zsh`/`bash`/`fish`/`pwsh`/`nu`) `SessionHost` PTYs with ring-buffer replay across restarts. | `vox term` · `vox-terminal-core` |
| **14** | `catalog` · **Capability Catalog** *( `.vox` VUV )* | <img src="assets/screens/catalog.png" alt="Catalog" width="310" /> | Schema-generated parameter forms for every cataloged operation; VUV deck compiled from `vox_src/CommandCatalogForm.vox`. | `vox commands` · `CommandCatalogVuvDeck` |
| **15** | `skills` · **Agent Skills** *( `.vox` VUV )* | <img src="assets/screens/skills.png" alt="Skills" width="310" /> | Searches [agentskills.io](https://agentskills.io/specification) `SKILL.md` roots via `vox-search`; compiled from `vox_src/SkillsPluginsView.vox`. | `vox skill` · `SkillsPluginsVuvDeck` |
| **16** | `harness` · **`AQVAEDUCTUS` Cascade** | <img src="assets/screens/harness.png" alt="Harness" width="310" /> | 3-tier routing sluices flowing through `AST Parse` → `Typecheck/VUV` → `TOESTUB` → `Test Suite` + Parallel Braid. | `vox harness eval` |
| **17** | `harness-health` · **Audit Health** *( `.vox` VUV )* | <img src="assets/screens/harness-health.png" alt="Harness Health" width="310" /> | Aggregates `vox audit {code, arch, retirement, effort}` inside BentoCards; compiled from `vox_src/HarnessHealthView.vox`. | `vox audit` · `HarnessHealthVuvDeck` |
| **18** | `repository` · **4-Repo Federation** | <img src="assets/screens/repository.png" alt="Repository" width="310" /> | Verifies `.vox/repositories.yaml`, `56` shared `BLAKE3` contracts, and federated symbol-graph health. | `vox repo` · `vox-repository` |
| **19** | `browser` · **App Preview & DOM** | <img src="assets/screens/browser.png" alt="Browser" width="310" /> | Responsive viewport preview and DOM/console inspector for `.vox` web & Svelte apps (`vox dev`). | `vox dev` · `vox-codegen` |
| **20** | `coderabbit` · **Semantic Diff Review** | <img src="assets/screens/coderabbit.png" alt="CodeRabbit" width="310" /> | Pre-merge diff audit grouped by semantic domain and severity (`coderabbit-semantic-groups.v1.yaml`). | `vox review` · `vox-code-audit` |

### Domain III: Knowledge & Socrates Gate (6 Views — HippoRAG KB & Scientia)

| # | `viewKey` & Title | Real Capture | Role & Mechanism | CLI / Backing Crate |
|:---|:---|:---|:---|:---|
| **21** | `vox-search` · **Search Index Health** | <img src="assets/screens/vox-search.png" alt="Search Index" width="310" /> | Tantivy 0.22 BM25 + vector + HippoRAG PageRank shard diagnostics, trust-tier filters, and W3C SKOS facets. | `vox kb search` · `vox-search` |
| **22** | `memory` · **3-Layer Federated Memory** | <img src="assets/screens/memory.png" alt="Memory" width="310" /> | Queries `Repo-Local`, `Global Library`, and `Vox Baseline` shards with provenance badges and 1-click `Open` to Doc Dock. | `vox memory` · `vox-db` |
| **23** | `activity` · **Discovery Chronicle** | <img src="assets/screens/activity.png" alt="Activity" width="310" /> | Passive auto-sync feed triaging incoming research signals before promoting to full investigations. | `vox scientia scout` |
| **24** | `research` · **Deep Research & Socrates** | <img src="assets/screens/research.png" alt="Research" width="310" /> | Live KB Preflight, multi-source scholarly search, 5-stage Socrates NLI stepper, and `+1 Wave` steering. | `vox research` · `vox-scientia` |
| **25** | `scientia` · **Findings Ledger** | <img src="assets/screens/scientia.png" alt="Scientia" width="310" /> | Verifiable vs. abstained claim ledger (`kb_findings`), replay proofs, and nanopublication attestations. | `vox scientia` · `vox-scientia-core` |
| **26** | `publications` · **7-Stage `arXiv` Studio** | <img src="assets/screens/publications.png" alt="Publications" width="310" /> | Drives manuscripts through DOI/ORCID metadata and `ApprovalToken` gates to zero-stub LaTeX `.tar.gz` bundles. | `vox scientia publication-*` |

### Domain IV: Compute / MENS (4 Views — Pure-Rust QLoRA, `oMLX` & Routing)

| # | `viewKey` & Title | Real Capture | Role & Mechanism | CLI / Backing Crate |
|:---|:---|:---|:---|:---|
| **27** | `mens` · **MENS Corpus & QLoRA Studio** | <img src="assets/screens/mens.png" alt="MENS Studio" width="310" /> | Pure-Rust Candle QLoRA (`Qwen3.5/3.8 0.8B–27B`), AST-checked JSONL record inspector, Candle-to-MLX LoRA export (`mlx_export`), and McNemar (`α = 0.05`) gates. | `vox mens` · `vox-populi` |
| **28** | `models` · **Models Router** *( `.vox` VUV )* | <img src="assets/screens/models.png" alt="Models" width="310" /> | Live OpenRouter + local `oMLX (:8000)` scoreboard and `eval-compare` rankings; compiled from `vox_src/ModelsView.vox`. | `vox model` · `ModelsVuvDeck` |
| **29** | `populi` · **Compute Nodes** | <img src="assets/screens/populi.png" alt="Populi" width="310" /> | Apple Silicon Metal (`oMLX` residency preflight) and CUDA VRAM telemetry + backend selector. | `vox populi` |
| **30** | `oratio` · **Oratio (Speech-to-Code)** | <img src="assets/screens/oratio.png" alt="Oratio" width="310" /> | Grammar-aware speech capture (`vox-tauri-stt`), filler stripping, and spoken-operator lowering (`Research`). | `vox speech` · `vox-speech` |

### Domain V: System & `VRBS ROMA` (3 Views — Clavis, Doctor & Simulator)

| # | `viewKey` & Title | Real Capture | Role & Mechanism | CLI / Backing Crate |
|:---|:---|:---|:---|:---|
| **31** | `settings` · **Clavis, TLS & Themes** | <img src="assets/screens/settings.png" alt="Settings" width="310" /> | Manages `Clavis` secrets, Local IPC vs. TOFU SPKI TLS pins, budget caps, and the 4 WCAG theme profiles (`22/22 Verified`). | `vox secrets` · `vox config` |
| **32** | `explorer` · **System Explorer (`doctor`)** | <img src="assets/screens/explorer.png" alt="Explorer" width="310" /> | Toolchain, `vox-build-queue` broker, `VoxDb v100` baseline, and secret-parity diagnostic probes. | `vox doctor` |
| **33** | `gamify` · **`VRBS ROMA` & Ludus Arena** | <img src="assets/screens/gamify.png" alt="VRBS ROMA" width="310" /> | Isometric codebase metropolis, 7-tier `Forma Urbis` radar, live pipeline river, and `Ed25519`-signed leaderboards. | `vox ludus` · `vox-gamify` |

---

## Tradeoffs & Status

| Design Choice | Cost / Constraint |
|:---|:---|
| **33-view catalog surface + 7 `.vox` VUV hybrid decks** | High capability density (navigated via `⌘K` Omnibar); editing `vox_src/*.vox` requires running `vox ci gui-vuv-sync --write`. |
| **Tauri 2 native WebView shell** | Linux builds require `libwebkit2gtk-4.1-dev`, so `vox-gui` stays opt-in (`--features gui`) for headless Cargo builds. |
| **Strict 22-token CSS contract + TOFU SPKI TLS** | Hardcoded hex colors fail `vox audit code`; rotating a remote daemon TLS cert requires re-pinning its SPKI hash in `Settings`. |

| Subsystem | State | Checked | Verification Evidence |
|:---|:---|:---|:---|
| **Shell, `⌘K` Omnibar, 4 WCAG Themes & `VRBS ROMA`** | Working | 2026-12-08 | `themeContract.test.ts` + `v110-vox-axis-vuv-flywheel.spec.ts` (`48/48` captures, `0` Axe/overflow/overlap/emoji violations). |
| **7 `.vox` VUV v2 Self-Hosted Decks (`gui-vuv-sync`)** | Working | 2026-12-08 | `vox ci gui-vuv-sync --check` (`7/7` zero-warning `.vox` → TSX parity) + `v11_axis_self_host_mutation_test` (`2/2`). |
| **Multi-Dock `Loquela` Chat & `<ChatCvFlywheelReceipt>`** | Prototype | 2026-12-08 | Base64 data-URI XSS guard, `clip-path` wipe loupe, `+1 CV Pass`/`Promote Baseline`, and `.no_proxy()` `oMLX` loopback probe (`63/63` Vitest + `21/21` `chat_turn` tests). |
| **Dual Transport (`Local IPC` / `Remote TOFU TLS`) & MENS Studio** | Prototype | 2026-12-08 | `SubmitTaskInput` full knob parity (`144/144` matrix); `oratio` speech dictation remains `Research`. |

---

## Running & Refreshing Captures

```bash
# 1. Verify .vox -> TSX VUV v2 parity, TypeScript types, and Vitest suites
VOX_ROOT="${VOX_ROOT:-../vox}"
VOX_SECRETS_BACKEND=env_only cargo run --manifest-path "$VOX_ROOT/Cargo.toml" -p vox-cli -- ci gui-vuv-sync --check
pnpm --dir crates/vox-gui/ui exec tsc --noEmit
pnpm --dir crates/vox-gui/ui test

# 2. Run the 48-capture VUV CV Flywheel or refresh voxlang.org auto-tour captures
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
